// SPDX-License-Identifier: Apache-2.0
//! The vertices that keep their places: outside a label, beside the midline or the basal ganglia, at frozen voxels
//! (`specs/freesurfer-mris-place-surface.md` §8.2, `specs/mris_place_surface.md` §4).

use larmorx_fs_core::Process;
use larmorx_fs_surf::shape::Shape;

use super::annotation::Annotation;
use super::grid::{Grid, Voxel, Way};
use super::targets::Target;

/// The labels FreeSurfer's segmentations number, by what the placement asks of them.
pub(crate) mod tissue {
    /// This side's own number of two: `side` 0 left, 1 right.
    const fn of(side: i32, left: i32, right: i32) -> i32 {
        if side == 0 { left } else { right }
    }

    pub fn is_cortex(l: i32, side: i32) -> bool {
        l == of(side, 3, 42)
    }

    pub fn is_white_matter(l: i32, side: i32) -> bool {
        l == of(side, 2, 41)
    }

    pub fn is_putamen(l: i32) -> bool {
        matches!(l, 12 | 51)
    }

    pub fn is_accumbens(l: i32) -> bool {
        matches!(l, 26 | 58)
    }

    pub fn is_claustrum(l: i32) -> bool {
        matches!(l, 138 | 139)
    }

    pub fn is_lateral_ventricle(l: i32) -> bool {
        matches!(l, 4 | 43)
    }

    /// The basal ganglia a surface must keep off: putamen, caudate, claustrum, accumbens.
    pub fn is_basal_ganglia(l: i32) -> bool {
        is_putamen(l) || is_claustrum(l) || is_accumbens(l) || matches!(l, 11 | 50)
    }

    /// A lesion or a hypointensity, looked for outside (and inside: `deep`).
    pub fn is_lesion(l: i32, deep: bool) -> bool {
        matches!(l, 25 | 57 | 77..=79) || (deep && matches!(l, 87..=89))
    }

    /// What lies beside the midline: a vertex there has no cortex. `white`: for the white surface, the accumbens too.
    pub fn is_midline(l: i32, side: i32, white: bool) -> bool {
        is_white_matter(l, 1 - side)
            || is_lateral_ventricle(l)
            // third ventricle, vessels, optic chiasm, choroid plexus, caudate, pallidum, thalamus, ventral diencephalon, brain stem
            || matches!(l, 14 | 30 | 62 | 85 | 31 | 63 | 11 | 50 | 13 | 52 | 10 | 49 | 28 | 60 | 16)
            || matches!(l, 251..=255)
            || (white && is_accumbens(l))
    }

    /// The other hemisphere's tissue, where the search for a target ends.
    pub fn is_other_side(l: i32, side: i32) -> bool {
        // white matter, cortex, lateral and inferior lateral ventricle, cerebellum's white matter and cortex, thalamus, caudate, putamen,
        // pallidum, hippocampus, amygdala, accumbens, ventral diencephalon, vessel, choroid plexus
        if side == 0 {
            matches!(
                l,
                41 | 42 | 43 | 44 | 46 | 47 | 49 | 50 | 51 | 52 | 53 | 54 | 58 | 60 | 62 | 63
            )
        } else {
            matches!(
                l,
                2 | 3 | 4 | 5 | 7 | 8 | 10 | 11 | 12 | 13 | 17 | 18 | 26 | 28 | 30 | 31
            )
        }
    }
}

/// The segmentation beside a surface.
pub(crate) struct Segmentation {
    pub grid: Grid<f32>,
    pub way: Way,
    /// For each block of voxels, whether the other hemisphere's tissue may be met from there.
    near_other_side: Grid<u8>,
}

/// The side of a block, voxels.
const BLOCK: usize = 8;

impl Segmentation {
    /// `reach`: how far from a vertex the other hemisphere is looked for, voxels.
    pub fn new(grid: Grid<f32>, way: Way, side: i32, reach: f64) -> Segmentation {
        let size = grid.size.map(|n| n.div_ceil(BLOCK));
        let mut found = Grid {
            size,
            voxels: vec![0u8; size.iter().product()],
        };
        let (nx, ny) = (grid.size[0], grid.size[1]);
        // (few labels, long runs of each: the last one's answer is kept)
        let mut last = (f32::NAN, false);
        for (i, row) in grid.voxels.chunks(nx.max(1)).enumerate() {
            let (y, z) = (i % ny, i / ny);
            for (x, row) in row.chunks(BLOCK).enumerate() {
                let any = row.iter().any(|&l| {
                    if l != last.0 {
                        last = (l, tissue::is_other_side(l as i32, side));
                    }
                    last.1
                });
                if any {
                    found.voxels[(z / BLOCK * size[1] + y / BLOCK) * size[0] + x] = 1;
                }
            }
        }
        // widened by as many blocks as the reach touches, one axis after the other
        let by = (reach / BLOCK as f64).ceil() as usize;
        let mut near = found;
        let mut step = 1;
        for n in size {
            let from = near.voxels.clone();
            for (i, to) in near.voxels.iter_mut().enumerate() {
                let at = i / step % n;
                let first = i - at * step;
                let side = at.saturating_sub(by)..=(at + by).min(n - 1);
                *to = u8::from(side.into_iter().any(|c| from[first + c * step] != 0));
            }
            step *= n;
        }
        Segmentation {
            grid,
            way,
            near_other_side: near,
        }
    }

    /// Whether the other hemisphere's tissue may be met from a vertex.
    pub fn is_near_other_side(&self, p: &[f32; 3]) -> bool {
        let q = self
            .way
            .single(*p)
            .map(|c| f64::from(c) / BLOCK as f64 - 0.5);
        self.near_other_side.nearest(q) != 0
    }

    /// The label nearest to a point.
    fn at(&self, q: [f64; 3]) -> i32 {
        self.grid.nearest(self.way.of(q)) as i32
    }

    /// The axis a label's border faces around a point, when it faces one more than the others.
    fn border(&self, q: [f64; 3], label: i32) -> Option<usize> {
        let c = self.way.of(q).map(|c| c as i64);
        let size = self.grid.size.map(|s| s as i64);
        let range = |k: usize| (c[k] - 3).max(0)..=(c[k] + 3).min(size[k] - 1);
        let label = label as f32;
        let holds = |v: [i64; 3]| {
            let [x, y, z] = std::array::from_fn(|k| v[k].clamp(0, size[k] - 1) as usize);
            self.grid.voxels[(z * self.grid.size[1] + y) * self.grid.size[0] + x] == label
        };
        let mut faces = [0u32; 3];
        for z in range(2) {
            for y in range(1) {
                for x in range(0) {
                    if !holds([x, y, z]) {
                        continue;
                    }
                    for (k, n) in faces.iter_mut().enumerate() {
                        for step in [-1, 1] {
                            let mut v = [x, y, z];
                            v[k] += step;
                            *n += u32::from(!holds(v));
                        }
                    }
                }
            }
        }
        (0..3).find(|&k| (0..3).all(|m| m == k || faces[k] > faces[m]))
    }
}

/// A vertex's place and normal in double precision.
fn line(s: &Shape, v: usize) -> impl Fn(f64) -> [f64; 3] {
    let (p, n) = (s.at[v], s.normal[v]);
    move |d| std::array::from_fn(|k| f64::from(p[k]) + d * f64::from(n[k]))
}

/// The vertices of the shape that may still move.
fn free(s: &Shape) -> impl Iterator<Item = usize> + '_ {
    (0..s.vertices()).filter(|&v| !s.is_ripped(v))
}

/// Where the line through a vertex along its normal is looked at, mm.
fn depths() -> impl Iterator<Item = f64> {
    (0..=8).map(|i| -2.0 + 0.5 * f64::from(i))
}

/// The vertices within 2 mm of the basal ganglia in the regions of the cortex that lie there.
pub(crate) fn beside_basal_ganglia(
    p: &mut Process,
    s: &Shape,
    regions: &Annotation,
    seg: &Segmentation,
) -> Vec<usize> {
    p.put_out(b"MRISripBasalGanglia(): 1 -2 2 0.5\n");
    let near = regions.named(&[
        b"medialorbitofrontal",
        b"rostralanteriorcingulate",
        b"insula",
    ]);
    // (those that stay already are counted too: observed)
    let found: Vec<usize> = (0..s.vertices())
        .filter(|&v| near.contains(&regions.of[v]))
        .filter(|&v| {
            let along = line(s, v);
            depths().any(|d| tissue::is_basal_ganglia(seg.at(along(d))))
        })
        .collect();
    p.put_out(format!("MRISripBasalGanglia(): 1 -2 2 0.5 ripped {}\n", found.len()).as_bytes());
    found
}

/// The vertices within 2 mm of the voxels numbered `labels`, each looked for in turn.
pub(crate) fn at_labels(
    p: &mut Process,
    s: &Shape,
    labels: &[i32],
    seg: &Segmentation,
) -> Vec<usize> {
    let names: String = labels.iter().map(|l| format!("{l} ")).collect();
    p.put_out(format!("Starting MRISripSegs() d = (-2 2 0.5) segnos: {names}\n").as_bytes());
    let found: Vec<usize> = free(s)
        .filter(|&v| {
            let along = line(s, v);
            depths().any(|d| labels.contains(&seg.at(along(d))))
        })
        .collect();
    p.put_out(format!("MRISripSegs(): -2 2 0.5 ripped {}\n", found.len()).as_bytes());
    found
}

/// What the search along the midline leaves beside the still vertices.
#[derive(Clone, Debug, Default)]
pub(crate) struct Midline {
    /// The vertices that met a lesion, kept from one search to the next for those that are still.
    lesion: Vec<bool>,
}

impl Midline {
    /// The vertices beside the midline, which have no cortex to follow; `targets`: a vertex taken gets the volume's own intensity there as
    /// its target, though it may be let go again. `volume` is the targets' one.
    pub fn search<T: Voxel>(
        &mut self,
        p: &mut Process,
        s: &Shape,
        side: i32,
        seg: &Segmentation,
        volume: (&Grid<T>, &Way),
        targets: &mut [Target],
    ) -> Vec<usize> {
        let n = s.vertices();
        self.lesion.resize(n, false);
        p.put_out(b"Entering: MRISripMidline(): inhibiting deformation at non-cortical midline structures...\n");
        p.put_out(b"  which=1, fix_mtl=0, using annot = 0\n");
        let before = n - free(s).count();
        p.put_out(format!("#FML0# MRISripMidline(): nripped={before}\n").as_bytes());
        let mut marked: Vec<bool> = (0..n).map(|v| s.is_ripped(v)).collect();
        for v in 0..n {
            if marked[v] {
                continue;
            }
            let (taken, seen, lesion) = beside(s, v, side, seg);
            marked[v] = taken || seen;
            self.lesion[v] = lesion;
            if marked[v] {
                targets[v].distance = 0.0;
            }
            if taken {
                let q = volume.1.single([s.at[v][0], s.at[v][1], s.at[v][2]]);
                targets[v].value = volume.0.at(q.map(f64::from)) as f32;
            }
        }
        // small gaps closed: three times wider, three times narrower
        for grow in [true, true, true, false, false, false] {
            let was = marked.clone();
            for v in 0..n {
                if !s.is_ripped(v) {
                    let mut all = s.rings.within(v, 1).iter().map(|&w| was[w as usize]);
                    marked[v] = if grow {
                        was[v] || all.any(|m| m)
                    } else {
                        was[v] && all.all(|m| m)
                    };
                }
            }
        }
        // small groups let go
        let mut seen = vec![false; n];
        for first in 0..n {
            if !marked[first] || seen[first] || s.is_ripped(first) {
                continue;
            }
            seen[first] = true;
            let mut group = vec![first as u32];
            let mut at = 0;
            while at < group.len() {
                for &w in s.rings.within(group[at] as usize, 1) {
                    let u = w as usize;
                    if marked[u] && !seen[u] && !s.is_ripped(u) {
                        seen[u] = true;
                        group.push(w);
                    }
                }
                at += 1;
            }
            group.sort_unstable();
            let area: f64 = group.iter().map(|&v| f64::from(s.area[v as usize])).sum();
            if area >= 1.0 && group.len() < 5 {
                p.put_out(
                    format!(
                        "removing {} vertices from ripped group in thread:0\n",
                        group.len()
                    )
                    .as_bytes(),
                );
                for v in group {
                    marked[v as usize] = false;
                }
            }
        }
        let marks = marked.iter().filter(|m| **m).count();
        let lesions = self.lesion.iter().filter(|m| **m).count();
        p.put_out(
            format!(
                "#FML# MRISripMidline(): nmarked={marks}, nmarked2={lesions}, nripped={marks}\n"
            )
            .as_bytes(),
        );
        let found: Vec<usize> = (0..n).filter(|&v| marked[v] && !s.is_ripped(v)).collect();
        for &v in &found {
            targets[v].distance = 0.0;
        }
        found
    }
}

/// Whether a vertex of the white surface lies beside the midline (taken), or has a lesion just below it (marked), and whether it met one.
fn beside(s: &Shape, v: usize, side: i32, seg: &Segmentation) -> (bool, bool, bool) {
    let along = line(s, v);
    let steps = || (0..=4).map(|i| 0.5 * f64::from(i));
    let (mut taken, mut marked, mut lesion) = (false, false, false);
    // outwards
    for d in steps() {
        let l = seg.at(along(d));
        if d > 0.0 && tissue::is_cortex(l, side) {
            break;
        }
        // (81 and 82: hypointensities that do not count as lesions)
        if tissue::is_midline(l, side, true) || tissue::is_lesion(l, false) || matches!(l, 81 | 82)
        {
            taken = true;
        }
        lesion |= tissue::is_lesion(l, false);
    }
    // inwards: a lesion, or the side of the basal ganglia
    for d in steps() {
        let q = along(-d);
        let l = seg.at(q);
        if d < 1.0 && tissue::is_lesion(l, true) {
            marked = true;
            lesion = true;
        }
        if (tissue::is_putamen(l) || tissue::is_accumbens(l) || tissue::is_claustrum(l))
            && seg.border(q, l) == Some(0)
        {
            if tissue::is_accumbens(l) {
                marked = true;
            } else {
                taken = true;
            }
            break;
        }
    }
    // inwards: the midline
    for d in steps() {
        let l = seg.at(along(-d));
        if d < 1.1 && (tissue::is_white_matter(l, side) || tissue::is_cortex(l, side)) {
            break;
        }
        if d > 1.0 && tissue::is_lateral_ventricle(l) {
            break;
        }
        if tissue::is_midline(l, side, true) || (d < 1.1 && tissue::is_putamen(l)) {
            taken = true;
        }
    }
    // the putamen above
    let p = s.at[v];
    let above = |d: f64| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2]) + d];
    let (mut putamen, mut near) = (0, false);
    for i in 0..=20 {
        let d = 0.5 * f64::from(i);
        if tissue::is_putamen(seg.at(above(d))) {
            putamen += 1;
            near |= d < 1.5;
        }
    }
    if near && 2 * putamen > 21 {
        let q = above(0.0);
        taken |= seg.border(q, seg.at(q)) == Some(1);
    }
    (taken, marked, lesion)
}
