// SPDX-License-Identifier: Apache-2.0
//! A closed surface spread over a sphere, and what a program lowers while its vertices move there: how far the distances along the
//! sphere are from those wanted, and the area of the faces that are turned over (`specs/freesurfer-mris-sphere.md` §4.4).
//!
//! **Positions are unit vectors**, four floats a vertex, by the numbers of the averaging's arrangement ([`Arrangement`]); a program's
//! millimetres are a factor. The surface is cut into patches of a block of vertices with everything their neighbours need around them;
//! a patch is one job of a thread, works on its own copy of the positions, and every sum runs patch by patch in one order: the results
//! are the same for any number of threads.
//!
//! **One pass, two answers.** The offset to a neighbour gives the distance (the energy) and, with one division, the direction of the
//! pull: [`Globe::look`] makes both at the positions it is given, or the energy alone.

mod chart;
mod faces;
pub mod flat;
mod pairs;
mod reach;

use larmorx_core::wide::{self, Kernel};

use crate::average::{Arrangement, BLOCK};
use crate::lanes::LANES;
use crate::mesh::Mesh;
use crate::patches::{Pack, Places};
use crate::shape::Four;
use crate::threads::{each, pieces};

pub use chart::{Chart, Turning};
pub use reach::{Kept, Reach, Rings7};

/// The vertices a patch can name: every 16-bit place is inside, so that no loop asks.
const ROOM: usize = 1 << 16;
type Near = [Four; ROOM];

/// A number per vertex or face, sixteen side by side.
type Row = [f32; LANES];

/// The faces around a patch's vertices, sixteen side by side.
#[derive(Debug, Default)]
struct Faces {
    corners: Vec<[Places; 3]>,
    /// The faces' numbers in the file, and 1 for those counted here (0: another patch's).
    number: Vec<u32>,
    counted: Vec<Row>,
    /// Their areas on the original surface.
    original: Vec<Row>,
}

/// The neighbours whose distances are kept, by rows of sixteen vertices.
#[derive(Debug, Default)]
struct Pairs {
    packs: Vec<Pack>,
    near: Vec<Places>,
    /// The distances wanted, as angles on the sphere.
    wanted: Vec<Row>,
    /// The most rows of a pack.
    most: usize,
}

#[derive(Debug)]
struct Patch {
    /// The vertices it holds, by the arrangement's numbers: its own first.
    all: Vec<u32>,
    faces: Faces,
    pairs: Pairs,
    /// Their positions, as of the last look.
    at: Box<Near>,
}

/// What is lowered, and how much of each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weights {
    pub distance: f64,
    /// The folded faces' area.
    pub area: f64,
    /// Every face's area.
    pub parallel: f64,
    /// The penalty that grows sharper, and how sharp it is (`K`).
    pub sharp: f64,
    pub sharpness: f32,
    /// The squares of the distances themselves, and a map's fit ([`Chart`]).
    pub spring: f64,
    pub correlation: f64,
}

/// The sums a look gives, each without its weight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Energy {
    /// The squares of the distances' differences, and their sizes, mm² and mm of the original surface.
    pub distance: f64,
    pub off: f64,
    /// Of the differences by the distances, and of the distances' squares: for the scale, which the folded area changes.
    by: f64,
    far: f64,
    /// The folded faces' `(area - original area)²`, mm⁴; the sharp penalty.
    pub area: f64,
    pub sharp: f64,
    /// The same squares of every face, mm⁴; the distances' squares, mm²; the differences from a map, over its deviations.
    pub parallel: f64,
    pub spring: f64,
    pub correlation: f64,
    /// The folded faces and their area, mm² of the sphere.
    pub folded: usize,
    pub folded_area: f64,
}

impl Energy {
    pub fn total(&self, w: &Weights) -> f64 {
        let term = |w: f64, e: f64| if w == 0.0 { 0.0 } else { w * e };
        term(w.distance, self.distance)
            + term(w.area, self.area)
            + term(w.sharp, self.sharp)
            + term(w.parallel, self.parallel)
            + term(w.spring, self.spring)
            + term(w.correlation, self.correlation)
    }
}

/// How the sphere's numbers become the original surface's.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    /// The sphere's radius, mm.
    pub radius: f64,
    /// `sqrt(A0 / (4 pi radius²))`: the original surface's millimetres in one of the sphere's.
    pub by: f64,
}

impl Scale {
    /// For an original surface of `area` mm².
    pub fn new(radius: f64, area: f64) -> Scale {
        Scale {
            radius,
            by: (area / (4.0 * std::f64::consts::PI * radius * radius)).sqrt(),
        }
    }

    /// The original millimetres of an angle of 1.
    pub fn length(&self) -> f64 {
        self.radius * self.by
    }

    /// The original square millimetres of an area of 1 on the unit sphere.
    pub fn area(&self) -> f64 {
        self.length() * self.length()
    }
}

/// A surface on the sphere.
pub struct Globe {
    pub arrangement: Arrangement,
    pub scale: Scale,
    patches: Vec<Patch>,
    /// The mean number of neighbours whose distances are kept (`q`).
    pub mean_neighbours: f64,
    pub threads: usize,
    /// A map the vertices' numbers are to fit, and how far to either side its slope is taken, in radii.
    pub chart: Option<Chart>,
    pub chart_step: f64,
    /// The energy compares with the whole sphere, folded or not.
    pub whole: bool,
    /// The positions being looked at.
    moved: Vec<Four>,
}

/// The parts of a globe a look reads.
macro_rules! about {
    ($g:expr, $all:expr) => {
        About {
            scale: $g.scale,
            mean_neighbours: $g.mean_neighbours,
            threads: $g.threads,
            all: $all,
            whole: $g.whole,
            chart: $g.chart.as_ref().map(|c| (c, $g.chart_step as f32)),
        }
    };
}

/// A vector made as long as 1.
#[inline(always)]
pub fn unit(p: Four) -> Four {
    let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    let by = 1.0 / l;
    [p[0] * by, p[1] * by, p[2] * by, 0.0]
}

/// Positions moved by `t` times a way and put back on the sphere.
struct Along<'a> {
    at: &'a [Four],
    way: &'a [Four],
    t: f32,
    to: &'a mut [Four],
}

impl Kernel for Along<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for ((to, p), w) in self.to.iter_mut().zip(self.at).zip(self.way) {
            *to = unit([
                p[0] + self.t * w[0],
                p[1] + self.t * w[1],
                p[2] + self.t * w[2],
                0.0,
            ]);
        }
    }
}

/// `at` moved by `t` times `way`, on the unit sphere, into `to`.
pub fn along(at: &[Four], way: &[Four], t: f32, to: &mut [Four], threads: usize) {
    each(threads, pieces(to, BLOCK), |(first, to)| {
        let r = first..first + to.len();
        wide::run(Along {
            at: &at[r.clone()],
            way: &way[r],
            t,
            to,
        });
    });
}

/// One patch's look at the positions `at`.
struct Look<'a> {
    patch: &'a mut Patch,
    at: &'a [Four],
    weights: Weights,
    scale: Scale,
    /// One over the mean number of neighbours.
    share: f32,
    /// The pull of the patch's own vertices, when it is wanted.
    pull: Option<&'a mut [Four]>,
    all: bool,
    chart: Option<(&'a Chart, f32)>,
}

impl Kernel for Look<'_> {
    type Out = Energy;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Energy {
        let Look {
            patch,
            at,
            weights,
            scale,
            share,
            pull,
            all,
            chart,
        } = self;
        for (p, &v) in patch.at.iter_mut().zip(&patch.all) {
            *p = at[v as usize];
        }
        let mut e = Energy::default();
        let distances = weights.distance != 0.0 || weights.spring != 0.0;
        // (the folded area is part of the distances' scale)
        let faces = all
            || distances
            || weights.area != 0.0
            || weights.sharp != 0.0
            || weights.parallel != 0.0;
        let chart = chart.filter(|_| weights.correlation != 0.0);
        let first = patch.all.first().map_or(0, |&v| v as usize);
        let own = BLOCK.min(at.len() - first);
        match pull {
            Some(to) => {
                to.fill([0.0; 4]);
                if distances {
                    faces::normals(&patch.faces, &patch.at, to);
                    let by = (weights.distance * f64::from(share)) as f32;
                    pairs::look::<true>(&patch.pairs, &patch.at, by, to, &mut e);
                }
                if faces {
                    faces::look::<true>(&patch.faces, &patch.at, &weights, scale, to, &mut e);
                }
                if let Some((c, step)) = chart {
                    let w = (weights.correlation / (scale.radius * scale.radius)) as f32;
                    c.look::<true>(first, &patch.at[..own], w, step, to, &mut e);
                }
            }
            None => {
                if distances {
                    pairs::look::<false>(&patch.pairs, &patch.at, 0.0, &mut [], &mut e);
                }
                if faces {
                    faces::look::<false>(&patch.faces, &patch.at, &weights, scale, &mut [], &mut e);
                }
                if let Some((c, step)) = chart {
                    c.look::<false>(first, &patch.at[..own], 0.0, step, &mut [], &mut e);
                }
            }
        }
        e
    }
}

impl Globe {
    /// The surface `mesh`, its vertices arranged by the positions `at` (in the file's order), with the faces' areas `original` on the
    /// original surface (mm², in the file's order). No distances yet ([`Globe::keep`]). `None` for a vertex without a neighbour.
    pub fn new(
        mesh: &Mesh,
        at: &[Four],
        original: &[f32],
        scale: Scale,
        threads: usize,
    ) -> Option<Globe> {
        let n = mesh.vertices();
        let near = mesh.neighbours();
        if n == 0 || (0..n).any(|v| near.of(v).is_empty()) {
            return None;
        }
        let arrangement = Arrangement::new(mesh, at);
        let new = arrangement.order.new_of();
        let mut faces_of: Vec<Vec<(u32, [u32; 3])>> = vec![Vec::new(); n.div_ceil(BLOCK)];
        for (f, corners) in mesh.faces().iter().enumerate() {
            let c = corners.map(|v| new[v as usize]);
            let [i, j, k] = c.map(|v| v as usize / BLOCK);
            faces_of[i].push((f as u32, c));
            if j != i {
                faces_of[j].push((f as u32, c));
            }
            if k != i && k != j {
                faces_of[k].push((f as u32, c));
            }
        }
        let mut patches: Vec<Option<Patch>> = faces_of.iter().map(|_| None).collect();
        let jobs: Vec<_> = patches.iter_mut().zip(&faces_of).enumerate().collect();
        type Job<'a> = (usize, (&'a mut Option<Patch>, &'a Vec<(u32, [u32; 3])>));
        each(threads, jobs, |(k, (made, faces)): Job| {
            *made = Patch::new(k, n, faces, original);
        });
        Some(Globe {
            arrangement,
            scale,
            patches: patches.into_iter().collect::<Option<_>>()?,
            mean_neighbours: 1.0,
            threads,
            chart: None,
            chart_step: 0.001,
            whole: false,
            moved: vec![[0.0; 4]; n],
        })
    }

    pub fn vertices(&self) -> usize {
        self.moved.len()
    }

    /// The energy of the surface at the unit positions `at`, and, into `pull`, the way that lowers it (`specs/freesurfer-mris-sphere.md`
    /// §4.4, `specs/freesurfer-mris-register.md` §4.4, in radii of the sphere; the springs' is [`Globe::spring_back`]'s).
    pub fn look(&mut self, at: &[Four], w: &Weights, pull: Option<&mut [Four]>) -> Energy {
        look(&mut self.patches, at, w, &about!(self, false), pull)
    }

    /// The energy at `at` with the folded faces counted, whatever the weights.
    pub fn look_at_all(&mut self, at: &[Four], w: &Weights) -> Energy {
        look(&mut self.patches, at, w, &about!(self, true), None)
    }

    /// The energy at the positions `at` moved by `t` times `way`.
    pub fn look_along(&mut self, at: &[Four], way: &[Four], t: f64, w: &Weights) -> Energy {
        along(at, way, t as f32, &mut self.moved, self.threads);
        look(
            &mut self.patches,
            &self.moved,
            w,
            &about!(self, false),
            None,
        )
    }

    /// The mean distance between neighbours, in radii.
    pub fn spacing(&self, at: &[Four]) -> f64 {
        let (start, near) = self.arrangement.lists();
        let mut sums = vec![0f64; at.len().div_ceil(BLOCK)];
        each(self.threads, pieces(&mut sums, 1), |(k, to)| {
            for v in k * BLOCK..((k + 1) * BLOCK).min(at.len()) {
                let p = at[v];
                for &w in &near[start[v] as usize..start[v + 1] as usize] {
                    let q = at[w as usize];
                    let y = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                    to[0] += f64::from((y[0] * y[0] + y[1] * y[1] + y[2] * y[2]).sqrt());
                }
            }
        });
        sums.iter().sum::<f64>() / near.len().max(1) as f64
    }

    /// `weight` times the way from every vertex to the middle of its first ring, added to `way`.
    pub fn spring_back(&self, at: &[Four], weight: f64, way: &mut [Four]) {
        let (start, near) = self.arrangement.lists();
        each(self.threads, pieces(way, BLOCK), |(first, way)| {
            for (k, to) in way.iter_mut().enumerate() {
                let v = first + k;
                let near = &near[start[v] as usize..start[v + 1] as usize];
                let mut sum = [0f32; 4];
                for &w in near {
                    let q = at[w as usize];
                    sum = std::array::from_fn(|k| sum[k] + q[k]);
                }
                let (by, w) = (1.0 / near.len() as f32, weight as f32);
                for k in 0..3 {
                    to[k] += w * (sum[k] * by - at[v][k]);
                }
            }
        });
    }

    /// The mean of a vector per vertex over the first ring, `passes` times ([`Arrangement::blur`]).
    pub fn average(&self, way: &mut Vec<Four>, passes: usize) {
        self.arrangement.blur(way, passes, self.threads);
    }
}

/// What a look needs to know beside the positions and the weights.
struct About<'a> {
    scale: Scale,
    mean_neighbours: f64,
    threads: usize,
    all: bool,
    whole: bool,
    chart: Option<(&'a Chart, f32)>,
}

fn look(
    patches: &mut [Patch],
    at: &[Four],
    w: &Weights,
    about: &About,
    pull: Option<&mut [Four]>,
) -> Energy {
    let (scale, threads) = (about.scale, about.threads);
    let mut energies = vec![Energy::default(); patches.len()];
    let mut pulls: Vec<Option<&mut [Four]>> = match pull {
        Some(p) => p.chunks_mut(BLOCK).map(Some).collect(),
        None => patches.iter().map(|_| None).collect(),
    };
    let jobs: Vec<_> = patches
        .iter_mut()
        .zip(&mut pulls)
        .zip(&mut energies)
        .collect();
    type Job<'a, 'b> = (
        (&'a mut Patch, &'a mut Option<&'b mut [Four]>),
        &'a mut Energy,
    );
    each(threads, jobs, |((patch, pull), e): Job| {
        *e = wide::run(Look {
            patch,
            at,
            weights: *w,
            scale,
            share: (1.0 / about.mean_neighbours) as f32,
            pull: pull.as_deref_mut(),
            all: about.all,
            chart: about.chart,
        });
    });
    let mut sum = Energy::default();
    for e in energies {
        sum.distance += e.distance;
        sum.off += e.off;
        sum.by += e.by;
        sum.far += e.far;
        sum.area += e.area;
        sum.sharp += e.sharp;
        sum.parallel += e.parallel;
        sum.correlation += e.correlation;
        sum.folded += e.folded;
        sum.folded_area += e.folded_area;
    }
    // FreeSurfer's energy compares with a sphere less its folded area, though its pull does not: folding costs a little of every
    // distance (observed: `validation/investigations/freesurfer-cleanroom-surfaces/README.md`)
    let sphere = 4.0 * std::f64::consts::PI;
    if sum.folded_area < sphere && !about.whole {
        let more = (sphere / (sphere - sum.folded_area)).sqrt() - 1.0;
        sum.distance += more * (2.0 * sum.by + more * sum.far);
    }
    sum.distance *= scale.area();
    // (the squares along the sphere itself)
    sum.spring = sum.far * scale.radius * scale.radius;
    sum.off *= scale.length();
    sum.folded_area *= scale.radius * scale.radius;
    sum
}

impl Patch {
    /// Block `k` of `n` vertices with the faces around them.
    fn new(k: usize, n: usize, faces: &[(u32, [u32; 3])], original: &[f32]) -> Option<Patch> {
        let first = k * BLOCK;
        let own = BLOCK.min(n - first);
        let mut p = Patch {
            all: (first as u32..(first + own) as u32).collect(),
            faces: Faces::default(),
            pairs: Pairs::default(),
            at: vec![[0f32; 4]; ROOM].into_boxed_slice().try_into().ok()?,
        };
        let mut places = Places16::of(&p.all, n);
        let rows = faces.len().div_ceil(LANES);
        let to = &mut p.faces;
        to.corners = vec![[[0; LANES]; 3]; rows];
        to.counted = vec![[0.0; LANES]; rows];
        to.original = vec![[0.0; LANES]; rows];
        for (i, (f, corners)) in faces.iter().enumerate() {
            let (r, l) = (i / LANES, i % LANES);
            for (to, &v) in to.corners[r].iter_mut().zip(corners) {
                to[l] = places.of_vertex(v, &mut p.all)?;
            }
            to.counted[r][l] = f32::from(u8::from(corners[0] as usize / BLOCK == k));
            to.original[r][l] = original[*f as usize];
            to.number.push(*f);
        }
        Some(p)
    }
}

/// The places of a patch's vertices.
struct Places16(Vec<u32>);

impl Places16 {
    fn of(all: &[u32], n: usize) -> Places16 {
        let mut places = vec![u32::MAX; n];
        for (i, &v) in all.iter().enumerate() {
            places[v as usize] = i as u32;
        }
        Places16(places)
    }

    /// The place of vertex `v`, a new one at the end when it has none; `None` when the patch is full.
    fn of_vertex(&mut self, v: u32, all: &mut Vec<u32>) -> Option<u16> {
        let p = &mut self.0[v as usize];
        if *p == u32::MAX {
            *p = all.len() as u32;
            all.push(v);
        }
        u16::try_from(*p).ok()
    }
}
