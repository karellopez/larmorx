// SPDX-License-Identifier: Apache-2.0
//! `-metric-resample` and `-surface-resample`: values, or a surface, taken from one mesh to another
//! (`specs/wb-metric-resample.md`, `specs/wb-surface-resample.md`).

use larmorx_core::defects;
use rayon::prelude::*;

use crate::mesh::{areas, mean_edge};
use crate::metadata::{Metadata, STRUCTURE};
use crate::metric::{Column, Metric};
use crate::nearest::{Flat, Nearest, Spot};
use crate::report::{Failure, Report};
use crate::spheres::{NoSphere, check, scaled};
use crate::surface::Surface;

/// How values go to the other mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Every value counts by its vertex's area, also on a coarser mesh.
    AdaptiveArea,
    /// The three vertices of the nearest triangle.
    Barycentric,
}

impl Method {
    /// A method by its name.
    pub fn named(name: &str) -> Result<Method, Failure> {
        match name {
            "ADAP_BARY_AREA" => Ok(Method::AdaptiveArea),
            "BARYCENTRIC" => Ok(Method::Barycentric),
            _ => Err(Failure::new("invalid method name")),
        }
    }
}

/// Where the vertices' areas come from: a surface, or a metric that holds them.
pub enum Areas {
    Surface(Surface),
    Metric(Metric),
}

impl Areas {
    fn values(&self) -> Vec<f32> {
        match self {
            Areas::Surface(s) => areas(s),
            Areas::Metric(m) => m.first().map(<[f32]>::to_vec).unwrap_or_default(),
        }
    }

    fn vertices(&self) -> usize {
        match self {
            Areas::Surface(s) => s.points.len(),
            Areas::Metric(m) => m.vertices,
        }
    }
}

/// For each vertex of the new mesh, the vertices of the current one it gets its value from and their
/// weights, one list behind the other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weights {
    start: Vec<u32>,
    entries: Vec<(u32, f32)>,
}

impl Weights {
    fn of(&self, v: usize) -> &[(u32, f32)] {
        &self.entries[self.start[v] as usize..self.start[v + 1] as usize]
    }

    fn rows(&self) -> usize {
        self.start.len() - 1
    }

    /// Lists made by `row` for each vertex.
    fn made(n: usize, row: impl Fn(usize, &mut Vec<(u32, f32)>) + Sync) -> Weights {
        const SOME: usize = 1 << 12;
        let parts: Vec<(Vec<u32>, Vec<(u32, f32)>)> = (0..n.div_ceil(SOME))
            .into_par_iter()
            .map(|k| {
                let (mut ends, mut entries) =
                    (Vec::with_capacity(SOME), Vec::with_capacity(4 * SOME));
                for v in k * SOME..((k + 1) * SOME).min(n) {
                    row(v, &mut entries);
                    ends.push(entries.len() as u32);
                }
                (ends, entries)
            })
            .collect();
        let mut out = Weights {
            start: Vec::with_capacity(n + 1),
            entries: Vec::with_capacity(parts.iter().map(|p| p.1.len()).sum()),
        };
        out.start.push(0);
        for (ends, entries) in parts {
            let base = out.entries.len() as u32;
            out.start.extend(ends.into_iter().map(|e| base + e));
            out.entries.extend(entries);
        }
        out
    }

    /// The sum of weight times value for each new vertex; `largest`: the value of the vertex with the
    /// largest weight.
    fn values(&self, from: &[f32], largest: bool) -> Vec<f32> {
        (0..self.rows())
            .into_par_iter()
            .with_min_len(1 << 13)
            .map(|v| {
                let row = self.of(v);
                if largest {
                    let first = row.first().copied().unwrap_or((u32::MAX, 0.0));
                    let best = row.iter().fold(first, |a, &b| {
                        if b.1 > a.1 || (b.1 == a.1 && b.0 < a.0) {
                            b
                        } else {
                            a
                        }
                    });
                    from.get(best.0 as usize).copied().unwrap_or(0.0)
                } else {
                    row.iter()
                        .map(|&(i, w)| f64::from(from[i as usize]) * f64::from(w))
                        .sum::<f64>() as f32
                }
            })
            .collect()
    }
}

/// The two meshes and what the options say of them.
pub struct Meshes<'a> {
    pub current: &'a Surface,
    pub new: &'a Surface,
    pub method: Method,
    /// Of the current and the new mesh.
    pub areas: Option<(Areas, Areas)>,
    /// Only current vertices where this is above 0.
    pub region: Option<&'a [f32]>,
    /// The two need not be spheres.
    pub any_surfaces: bool,
}

impl Meshes<'_> {
    /// Checks the meshes, and their weights.
    pub fn weights(&self, report: &mut Report) -> Result<Weights, Failure> {
        let mut shares = None;
        if self.method == Method::AdaptiveArea {
            let Some((current, new)) = &self.areas else {
                return Err(Failure::new(
                    "specified method does area correction, but no vertex area data given",
                ));
            };
            if current.vertices() != self.current.points.len() {
                return Err(Failure::new(
                    "current vertex area data has different number of nodes than current sphere",
                ));
            }
            if new.vertices() != self.new.points.len() {
                return Err(Failure::new(
                    "new vertex area data has different number of nodes than new sphere",
                ));
            }
            shares = Some((current.values(), new.values()));
        }
        let (mut current, mut new) = (None, None);
        if !self.any_surfaces {
            for points in [&self.current.points, &self.new.points] {
                check(points).map_err(|why| {
                    Failure::new(match why {
                        NoSphere::Nan => "found NaN coordinate in an input sphere",
                        NoSphere::Uneven => {
                            "input surfaces to SurfaceResamplingHelper must be spheres"
                        }
                    })
                })?;
            }
            (current, new) = (
                Some(scaled(&self.current.points)),
                Some(scaled(&self.new.points)),
            );
        }
        let current = current.as_deref().unwrap_or(&self.current.points);
        let new = new.as_deref().unwrap_or(&self.new.points);
        let halved = |points: &[[f32; 3]], triangles: &[[i32; 3]]| {
            triangles
                .iter()
                .any(|t| points[t[0] as usize] == points[t[1] as usize])
        };
        // WB-11: triangles that Workbench takes for half-lines
        let back = self.method == Method::AdaptiveArea;
        let different =
            halved(current, &self.current.triangles) || (back && halved(new, &self.new.triangles));
        let fix = report.fix();
        let made = |flat: Flat| {
            let forward = Nearest::new(current, &self.current.triangles, flat);
            let back = back.then(|| Nearest::new(new, &self.new.triangles, flat));
            let crowded = forward.crowded() || back.as_ref().is_some_and(Nearest::crowded);
            let (forward, back) = (forward.all(new), back.map(|b| b.all(current)));
            let made = self.gathered(&forward, back.as_deref(), shares.as_ref(), fix);
            (made, crowded)
        };
        let (mut out, crowded) = made(Flat::Edges);
        if crowded {
            report.defect(
                &defects::WB_19,
                "a surface has 50 or more triangles at one place",
            );
        }
        if different {
            let (other, _) = made(Flat::AsFound);
            let same = |v: &usize| {
                let (a, b) = (out.weights.of(*v), other.weights.of(*v));
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() <= 1e-5)
            };
            let changed = (0..out.weights.rows()).filter(|v| !same(v)).count();
            if changed > 0 {
                report.defect(
                    &defects::WB_11,
                    format!("{changed} new vertices get other weights"),
                );
                if !report.fix() {
                    out = other;
                }
            }
        }
        if out.empty > 0 {
            report.defect(
                &defects::WB_18,
                format!(
                    "{} current vertices go only to new ones without an area",
                    out.empty
                ),
            );
        }
        let limit = 3.0
            * mean_edge(current, &self.current.triangles).max(mean_edge(new, &self.new.triangles));
        for far in out.far {
            if far > limit {
                report.warn(if self.any_surfaces {
                    "current and new resampling surfaces do not follow the same contour very closely everywhere (or have extreme distortion somewhere), resampling output may have artifacts.  please check whether you used the appropriate current and new surfaces"
                } else {
                    "current or new resampling spheres seem to have extremely large distortions, please check them manually"
                });
            }
        }
        Ok(out.weights)
    }

    /// The weights that the places of each mesh's vertices on the other one give.
    fn gathered(
        &self,
        forward: &[Spot],
        back: Option<&[Spot]>,
        shares: Option<&(Vec<f32>, Vec<f32>)>,
        fix: bool,
    ) -> Gathered {
        let keeps = |v: u32| self.region.is_none_or(|r| r[v as usize] > 0.0);
        let corners = |s: &Spot, triangles: &[[i32; 3]]| -> [(u32, f32); 3] {
            let t = triangles[s.triangle as usize];
            std::array::from_fn(|k| (t[k] as u32, s.weights[k]))
        };
        let ahead = |v: usize| {
            corners(&forward[v], &self.current.triangles)
                .into_iter()
                .filter(|c| c.1 != 0.0)
        };
        let (Some(back), Some((current_area, new_area))) = (back, shares) else {
            let weights = Weights::made(forward.len(), |v, row| {
                let from = row.len();
                row.extend(ahead(v).filter(|c| keeps(c.0)));
                if self.region.is_some() {
                    let sum: f32 = row[from..].iter().map(|c| c.1).sum();
                    row[from..].iter_mut().for_each(|c| c.1 /= sum);
                }
            });
            let far = farthest(forward, |v| !weights.of(v).is_empty());
            return Gathered {
                weights,
                empty: 0,
                far: vec![far],
            };
        };
        // the current vertices that have each new one among theirs
        let mut start = vec![0u32; forward.len() + 1];
        let behind = |v: usize| {
            corners(&back[v], &self.new.triangles)
                .into_iter()
                .filter(|c| c.1 != 0.0)
        };
        for v in 0..back.len() {
            behind(v).for_each(|c| start[c.0 as usize + 1] += 1);
        }
        for i in 0..forward.len() {
            start[i + 1] += start[i];
        }
        let mut next = start.clone();
        let mut entries = vec![(0u32, 0.0f32); start[forward.len()] as usize];
        for v in 0..back.len() {
            for (to, w) in behind(v) {
                entries[next[to as usize] as usize] = (v as u32, w);
                next[to as usize] += 1;
            }
        }
        let gathers = Weights { start, entries };
        // the finer mesh's weights: where all that a new vertex gathers is among those around it, these
        let mut weights = Weights::made(forward.len(), |v, row| {
            let gathered = gathers.of(v);
            if gathered.iter().all(|g| ahead(v).any(|a| a.0 == g.0)) {
                row.extend(ahead(v));
            } else {
                row.extend_from_slice(gathered);
            }
        });
        // each current vertex gives its whole area away
        let mut sums = vec![0.0f64; back.len()];
        for v in 0..forward.len() {
            for &(i, w) in weights.of(v) {
                sums[i as usize] += f64::from(w) * f64::from(new_area[v]);
            }
        }
        let used: Vec<bool> = {
            let mut used = vec![false; back.len()];
            weights
                .entries
                .iter()
                .for_each(|e| used[e.0 as usize] = true);
            used
        };
        let empty = (0..back.len())
            .filter(|&i| used[i] && sums[i] == 0.0)
            .count();
        let start = &weights.start;
        let mut rows: Vec<&mut [(u32, f32)]> = Vec::with_capacity(forward.len());
        let mut rest = &mut weights.entries[..];
        for v in 0..forward.len() {
            let (row, more) = rest.split_at_mut((start[v + 1] - start[v]) as usize);
            rows.push(row);
            rest = more;
        }
        rows.par_iter_mut()
            .enumerate()
            .with_min_len(1 << 12)
            .for_each(|(v, row)| {
                for (i, w) in row.iter_mut() {
                    let i = *i as usize;
                    let given = f64::from(*w) * f64::from(new_area[v]) / sums[i]
                        * f64::from(current_area[i]);
                    *w = if fix && sums[i] == 0.0 {
                        0.0
                    } else {
                        given as f32
                    };
                }
            });
        let weights = Weights::made(forward.len(), |v, row| {
            let from = row.len();
            row.extend(weights.of(v).iter().filter(|c| keeps(c.0)));
            let sum: f64 = row[from..].iter().map(|c| f64::from(c.1)).sum();
            if sum != 0.0 {
                row[from..]
                    .iter_mut()
                    .for_each(|c| c.1 = (f64::from(c.1) / sum) as f32);
            }
        });
        let mut used = vec![false; back.len()];
        weights
            .entries
            .iter()
            .for_each(|e| used[e.0 as usize] = true);
        let far = vec![
            farthest(forward, |v| !weights.of(v).is_empty()),
            farthest(back, |v| used[v]),
        ];
        Gathered {
            weights,
            empty,
            far,
        }
    }
}

struct Gathered {
    weights: Weights,
    /// Current vertices whose new ones have no area (WB-18).
    empty: usize,
    /// The greatest distance of a vertex that counts to the other mesh, of the new mesh and the current
    /// one.
    far: Vec<f32>,
}

fn farthest(spots: &[Spot], counts: impl Fn(usize) -> bool) -> f32 {
    spots
        .iter()
        .enumerate()
        .filter(|(v, _)| counts(*v))
        .fold(0.0, |m, (_, s)| if s.distance > m { s.distance } else { m })
}

/// A metric on the new mesh, and where it has data (1, elsewhere 0).
pub fn metric(input: Metric, weights: &Weights, largest: bool) -> (Metric, Metric) {
    let mut out = Metric::new(input.structure, weights.rows());
    let columns = input.columns.into_par_iter().map(|c| {
        let values = weights.values(&c.values, largest);
        Column {
            palette: Some(c.settings()),
            name: c.name,
            values,
        }
    });
    out.columns = columns.collect();
    let mut region = Metric::new(input.structure, weights.rows());
    region.columns.push(Column {
        values: (0..weights.rows())
            .map(|v| f32::from(u8::from(!weights.of(v).is_empty())))
            .collect(),
        ..Column::default()
    });
    (out, region)
}

/// The kinds of a surface that Workbench knows, by the two entries that say them.
const GEOMETRY: &[&str] = &[
    "Reconstruction",
    "Anatomical",
    "Inflated",
    "VeryInflated",
    "Spherical",
    "SemiSpherical",
    "Ellipsoid",
    "Flat",
    "Hull",
];
const SECONDARY: &[&str] = &["GrayWhite", "MidThickness", "Pial", "Inner", "Outer"];

/// A surface on the new sphere's mesh.
pub fn surface(input: &Surface, mut new: Surface, weights: &Weights) -> Surface {
    let axis = |k: usize| -> Vec<f32> {
        let from: Vec<f32> = input.points.iter().map(|p| p[k]).collect();
        weights.values(&from, false)
    };
    let (x, y, z) = (axis(0), axis(1), axis(2));
    new.points = x
        .into_iter()
        .zip(y)
        .zip(z)
        .map(|((x, y), z)| [x, y, z])
        .collect();
    let mut kept = Metadata::default();
    if let Some(id) = new.metadata.get("UniqueID") {
        kept.set("UniqueID", id);
    }
    new.metadata = kept;
    let word = |name: &str, words: &[&'static str], none: &'static str| {
        let given = input.points_metadata.get(name);
        words
            .iter()
            .copied()
            .find(|w| Some(*w) == given)
            .unwrap_or(none)
    };
    new.points_metadata.set(STRUCTURE, input.structure());
    new.points_metadata
        .set("GeometricType", word("GeometricType", GEOMETRY, "Unknown"));
    new.points_metadata.set(
        "AnatomicalStructureSecondary",
        word("AnatomicalStructureSecondary", SECONDARY, "Invalid"),
    );
    new
}
