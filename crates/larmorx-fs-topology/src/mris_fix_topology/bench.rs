// SPDX-License-Identifier: Apache-2.0
//! The bench a defect's patches are made on: the defect's kept vertices, its border and what lies next to it, numbered from 0, with the
//! lists of the corrected surface as it is before any patch. It does not change while patches are tried on it.

use std::sync::atomic::AtomicU32;

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::mesh::Corner;
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

use super::arcs::Arc;
use super::corrected::{Corrected, corner};
use super::laid::{Laid, Line};
use super::table::{Edge, Kind};

/// The plane and the grid.
#[derive(Clone, Copy, Debug, Default)]
struct Frame {
    axes: [[f32; 3]; 3],
    /// The first value and the scale of the columns' cells and of the rows'.
    low: [f32; 2],
    scale: [f32; 2],
}

fn dot(a: &[f32; 3], b: &Four) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

/// An axis made unit.
fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = ((a[0] * a[0] + a[1] * a[1]) + a[2] * a[2]).sqrt();
    if l == 0.0 {
        return a;
    }
    // (by the length's inverse: observed)
    let s = 1.0 / l;
    a.map(|c| c * s)
}

const CELLS: i32 = 16;

impl Frame {
    /// In the middle of the edges `list`, given by their ends' places.
    fn new(list: &[[Four; 2]]) -> Frame {
        // (an edge's two ends are added to each other first: observed)
        let mut c = [0f32; 3];
        for [p, q] in list {
            for k in 0..3 {
                c[k] += p[k] + q[k];
            }
        }
        let c = unit(c);
        let [x, y, z] = c.map(f32::abs);
        let a = unit(if x >= z {
            [c[1], -c[0], 0.0]
        } else if x >= y && z >= y {
            [c[2], 0.0, -c[0]]
        } else {
            [0.0, c[2], -c[1]]
        });
        let b = unit([
            a[1] * c[2] - a[2] * c[1],
            a[2] * c[0] - a[0] * c[2],
            a[0] * c[1] - a[1] * c[0],
        ]);
        let mut f = Frame {
            axes: [a, b, c],
            ..Frame::default()
        };
        let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for q in list.iter().flatten() {
            let p = f.lay(q);
            for k in 0..2 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        for k in 0..2 {
            if low[k] >= high[k] {
                (low[k], high[k]) = (low[k] - 0.5, low[k] + 0.5);
            }
            let more = 0.25 * (high[k] - low[k]);
            low[k] -= more;
            high[k] += more;
        }
        // (the columns' cells are cut by the rows' range, and the rows' by the columns': FreeSurfer's)
        f.low = [low[1], low[0]];
        f.scale = [
            CELLS as f32 / (high[1] - low[1]),
            CELLS as f32 / (high[0] - low[0]),
        ];
        f
    }

    /// A point's place on the plane.
    fn lay(&self, q: &Four) -> [f32; 2] {
        let far = dot(&self.axes[2], q);
        [dot(&self.axes[1], q) / far, dot(&self.axes[0], q) / far]
    }

    /// The edge between two vertices of these places on the sphere.
    fn line(&self, ends: [u32; 2], q: [&Four; 2], rises: bool) -> Line {
        let p = q.map(|q| self.lay(q));
        let cell = |k: usize| p.map(|p| ((p[k] - self.low[k]) * self.scale[k]) as i32);
        let cells = [cell(0), cell(1)];
        let out = cells.iter().flatten().any(|c| !(0..CELLS).contains(c));
        let bits = |c: [i32; 2]| {
            let (low, high) = (c[0].min(c[1]), c[0].max(c[1]));
            ((1u32 << (high + 1)) - 1) & !((1u32 << low) - 1)
        };
        Line {
            ends,
            w: [p[0][0], p[1][0]],
            h: [p[0][1], p[1][1]],
            cells: if out {
                u32::MAX
            } else {
                bits(cells[0]) | bits(cells[1]) << 16
            },
            out,
            rises,
        }
    }
}

/// Which of a piece of the possible edges are crossed by those around the defect.
struct Barred<'a> {
    around: &'a Laid,
    sphere: &'a [Four],
    lines: &'a [Line],
    barred: &'a mut [bool],
}

impl Kernel for Barred<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (l, barred) in self.lines.iter().zip(self.barred) {
            *barred |= self.around.crossing(l, self.sphere).is_some();
        }
    }
}

/// The other possible edges that cross one (`-edge_table`), by their places in the table.
#[derive(Clone, Debug, Default)]
pub(crate) struct Crossing {
    pub edges: Vec<u32>,
    /// Whether all of them are there.
    pub whole: bool,
    /// Whether an edge between the defect's surroundings crosses it.
    pub barred: bool,
}

/// How edges are tested for a crossing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Test {
    /// Every pair by the test on the sphere alone, no filter before it (`FREESURFER_intersectDefectEdges_old`).
    pub plain: bool,
    /// Edges taken by the kinds of their ends (`-variable`).
    pub by_kinds: bool,
    /// A list of those that cross it for each possible edge (`-edge_table`).
    pub list: bool,
}

/// How many edges the list of those that cross one holds.
const MOST: usize = 1000;

/// For each possible edge those that cross it, [`MOST`] at most, and whether one of the edges `around` the defect does.
fn crossings(lines: &[Line], around: &[&Line], sphere: &[Four], threads: usize) -> Vec<Crossing> {
    let arc = |l: &Line| Arc::new(&sphere[l.ends[0] as usize], &sphere[l.ends[1] as usize]);
    let arcs: Vec<Arc> = lines.iter().map(arc).collect();
    let around: Vec<(&Line, Arc)> = around.iter().map(|l| (*l, arc(l))).collect();
    let mut all = vec![Crossing::default(); lines.len()];
    each(threads, pieces(&mut all, 64), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            let (own, mine) = (&lines[first + i], &arcs[first + i]);
            let crosses = |o: &Line, arc: &Arc| {
                !o.ends.iter().any(|v| own.ends.contains(v)) && mine.crosses(arc)
            };
            to.whole = true;
            for (j, o) in lines.iter().enumerate() {
                if j != first + i && crosses(o, &arcs[j]) {
                    if to.edges.len() == MOST {
                        to.whole = false;
                        break;
                    }
                    to.edges.push(j as u32);
                }
            }
            to.barred = around.iter().any(|(o, arc)| crosses(o, arc));
        }
    });
    all
}

/// No edge.
pub(super) const NOBODY: u32 = u32::MAX;

/// The bench.
pub(crate) struct Bench {
    /// How many vertices are the defect's own, how many those and the border's, and how many have their lists here.
    pub kept: usize,
    pub patch: usize,
    pub listed: usize,
    /// The vertices' numbers on the corrected surface.
    pub global: Vec<u32>,
    pub at: Vec<Four>,
    pub sphere: Vec<Four>,
    /// Where the vertices were before the surface was smoothed.
    pub before: Vec<Four>,
    /// The normals of the patch's vertices before any patch, and the numbers they were reached by in the patches before.
    pub normal: Vec<Four>,
    pub reached: Vec<u32>,
    pub near: Vec<Vec<u32>>,
    pub corners: Vec<Vec<Corner>>,
    /// The faces around the listed vertices, and their numbers on the corrected surface.
    pub faces: Vec<[u32; 3]>,
    pub face_number: Vec<u32>,
    /// The possible edges, the likeliest first; as lines; those that something on the corrected surface crosses for good, or that are
    /// there already.
    pub edges: Vec<Edge>,
    pub lines: Vec<Line>,
    pub barred: Vec<bool>,
    pub crossing: Option<Vec<Crossing>>,
    /// For each possible edge one that crosses it and was there when it was looked at last, by whatever thread: a place to look first.
    pub witness: Vec<AtomicU32>,
    pub test: Test,
    /// The vertices on the far side of the sphere from the defect's middle, and whether an edge around it reaches one.
    pub far: Vec<bool>,
    pub far_around: bool,
}

impl Bench {
    /// For the defect whose vertices are `list` (the kept ones, then the border) and whose hull is `hull`, both by their numbers on the
    /// corrected surface.
    pub fn new(
        c: &Corrected,
        list: &[u32],
        kept: usize,
        hull: &[u32],
        edges: Vec<Edge>,
        test: Test,
        threads: usize,
    ) -> Bench {
        let mut global = list.to_vec();
        let mut place = std::collections::HashMap::new();
        for (i, &v) in list.iter().enumerate() {
            place.insert(v, i as u32);
        }
        let mut number = |v: u32, global: &mut Vec<u32>| {
            *place.entry(v).or_insert_with(|| {
                global.push(v);
                global.len() as u32 - 1
            })
        };
        for &v in hull {
            number(v, &mut global);
        }
        for &v in &list[kept..] {
            for &w in &c.near[v as usize] {
                number(w, &mut global);
            }
        }
        let listed = global.len();
        let mut near = Vec::with_capacity(listed);
        for i in 0..listed {
            let of = &c.near[global[i] as usize];
            near.push(
                of.iter()
                    .map(|&w| number(w, &mut global))
                    .collect::<Vec<u32>>(),
            );
        }
        let mut faces = Vec::new();
        let mut face_number = Vec::new();
        let mut face_place = std::collections::HashMap::new();
        let mut corners = Vec::with_capacity(listed);
        for i in 0..listed {
            let of = &c.corners[global[i] as usize];
            let own = of.iter().map(|q| {
                let f = *face_place.entry(q.face()).or_insert_with(|| {
                    face_number.push(q.face() as u32);
                    faces.push(c.faces[q.face()].map(|v| number(v, &mut global)));
                    faces.len() - 1
                });
                corner(f, q.place())
            });
            corners.push(own.collect::<Vec<Corner>>());
        }
        let sphere: Vec<Four> = global.iter().map(|&v| c.sphere[v as usize]).collect();
        // the edges around the defect, each once
        let mut done = std::collections::HashSet::new();
        let mut fixed = Vec::new();
        for v in hull {
            let v = number(*v, &mut global);
            for &w in &near[v as usize] {
                if done.insert([v.min(w), v.max(w)]) {
                    fixed.push([v, w]);
                }
            }
        }
        let ends = |e: &[u32; 2]| e.map(|v| sphere[v as usize]);
        let frame = Frame::new(&fixed.iter().map(ends).collect::<Vec<_>>());
        let line = |e: &[u32; 2]| {
            let [a, b] = e.map(|v| &sphere[v as usize]);
            let rises = global[e[0] as usize] < global[e[1] as usize];
            if test.plain {
                return Line {
                    ends: *e,
                    cells: u32::MAX,
                    out: true,
                    rises,
                    ..Line::default()
                };
            }
            frame.line(*e, [a, b], rises)
        };
        let fixed: Vec<Line> = fixed.iter().map(line).collect();
        let mut around = Laid::default();
        for (l, i) in fixed.iter().zip(0..) {
            around.push(l, i, &sphere);
        }
        let mut lines = vec![Line::default(); edges.len()];
        let mut barred = vec![false; edges.len()];
        let jobs = pieces(&mut lines, 1024)
            .into_iter()
            .zip(pieces(&mut barred, 1024));
        each(threads, jobs.collect(), |((first, to), (_, barred))| {
            for (i, (to, barred)) in to.iter_mut().zip(barred.iter_mut()).enumerate() {
                let e = &edges[first + i];
                *to = line(&e.ends);
                *barred = e.kind == Kind::There;
            }
            wide::run(Barred {
                around: &around,
                sphere: &sphere,
                lines: to,
                barred,
            });
        });
        let border = list.len() - kept;
        let crossing = test.list.then(|| {
            let around: std::collections::HashSet<u32> = hull[border.min(hull.len())..]
                .iter()
                .map(|v| place[v])
                .collect();
            let around: Vec<&Line> = fixed
                .iter()
                .filter(|l| l.ends.iter().any(|v| around.contains(v)))
                .collect();
            crossings(&lines, &around, &sphere, threads)
        });
        let mut witness = Vec::new();
        witness.resize_with(edges.len(), || AtomicU32::new(NOBODY));
        // (the bench's vertices on the far side of the plane, where nothing is laid out as it lies)
        let far: Vec<bool> = sphere
            .iter()
            .map(|q| !test.plain && dot(&frame.axes[2], q) <= 0.1)
            .collect();
        let far_around = fixed
            .iter()
            .any(|l| l.ends.iter().any(|&v| far[v as usize]));
        Bench {
            kept,
            patch: list.len(),
            listed,
            at: global.iter().map(|&v| c.original[v as usize]).collect(),
            before: global.iter().map(|&v| c.current[v as usize]).collect(),
            normal: list.iter().map(|&v| c.normal[v as usize]).collect(),
            reached: list.iter().map(|&v| c.reached[v as usize]).collect(),
            global,
            sphere,
            near,
            corners,
            faces,
            face_number,
            edges,
            lines,
            barred,
            crossing,
            witness,
            test,
            far,
            far_around,
        }
    }
}
