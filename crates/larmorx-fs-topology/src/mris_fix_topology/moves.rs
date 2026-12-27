// SPDX-License-Identifier: Apache-2.0
//! A patch's vertices moved: smoothed, then drawn to the edge between gray and white (`specs/mris_fix_topology.md` §4c steps 2 to 5).

use larmorx_core::math;
use larmorx_fs_core::Process;
use larmorx_fs_surf::shape::Four;

use super::bench::Bench;
use super::grid::Image;
use super::patch::Patch;

/// What the vertices of a defect's patches are moved by.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pull {
    /// The kind of smoothing (`-smooth`: 0 none, 1 towards the neighbours' mean, 2 by how curved the surface is), and whether the vertices
    /// are drawn to the image's edge (`-match`).
    pub smooth: i32,
    pub fit: bool,
    /// The surface's mean curvatures, and the mean intensity between white and gray at the defect.
    pub curvatures: [f32; 2],
    pub middle: f32,
    /// The C library's `tanhf`, or the correctly rounded one.
    pub glibc: bool,
}

/// A patch's places and directions.
pub(crate) struct Lay {
    pub at: Vec<Four>,
    /// The unit normals of the bench's faces, then the patch's.
    pub face: Vec<Four>,
    /// Those of the patch's vertices.
    pub normal: Vec<Four>,
    next: Vec<Four>,
    given: usize,
    /// The vertices without a direction, as they were met.
    pub flat: Vec<(u32, Flat)>,
    /// The vertices the third kind of smoothing chose last.
    pub chosen: Vec<u32>,
    pub memory: Memory,
}

/// What a vertex has no length for: its normal, whose faces' directions cancel (of so many faces), or one of the two directions across it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Flat {
    Normal(usize),
    Across(&'static str),
}

/// The lines about vertices without a direction.
pub(crate) fn tell_flat(p: &mut Process, b: &Bench, list: &[(u32, Flat)]) {
    if list.is_empty() {
        return;
    }
    let mut t = String::new();
    for &(v, what) in list {
        let v = b.global[v as usize];
        t += &match what {
            Flat::Normal(n) => {
                format!("normal vector of length zero at vertex {v} with {n} faces\n")
            }
            Flat::Across(which) => {
                format!("{which} tangent vector of length zero at vertex {v}\n")
            }
        };
    }
    p.put_err(t.as_bytes());
}

/// What a patch leaves that those after it may look at: by which number each vertex was reached, and where each of the defect's own
/// vertices was moved to last.
#[derive(Clone, Debug, Default)]
pub(crate) struct Memory {
    pub reached: Vec<u32>,
    pub moved: Vec<Option<Four>>,
}

impl Pull {
    /// Whether a patch hangs on those before it: the third kind of smoothing chooses by numbers they left, and the kinds after it leave
    /// some vertices where another patch moved them (in the positions `-wi` writes). Such patches are made one at a time.
    pub fn remembers(&self) -> bool {
        !(0..=2).contains(&self.smooth)
    }
}

/// The vertices the third kind of smoothing moves first: in passes, each one that was reached no later than its neighbours that are not
/// chosen yet. `reached` holds the numbers the vertices were reached by; the border's are those of the first patch that reached them.
fn chosen(b: &Bench, p: &Patch, reached: &mut [u32]) -> Vec<u32> {
    reached[..b.kept].fill(0);
    let mut next = 0;
    // (an edge that reaches two new vertices gives both one number: observed)
    for ends in p.taken.iter().map(|&e| b.edges[e as usize].ends) {
        let new = ends.map(|v| reached[v as usize] == 0);
        if new == [false; 2] {
            continue;
        }
        next += 1;
        for (v, new) in ends.into_iter().zip(new) {
            if new {
                reached[v as usize] = next;
            }
        }
    }
    let mut is_chosen = vec![false; b.patch];
    loop {
        let mut more = false;
        for &v in &p.inside {
            if is_chosen[v as usize] {
                continue;
            }
            let mut near = p.near[v as usize].iter();
            if near.all(|&w| is_chosen[w as usize] || reached[w as usize] >= reached[v as usize]) {
                is_chosen[v as usize] = true;
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    let list = p.inside.iter().copied();
    list.filter(|&v| is_chosen[v as usize]).collect()
}

/// A face's unit normal; a face of nearly no area is looked at again a hundred times as large from its second corner.
#[inline(always)]
pub(crate) fn face_normal(q: [&Four; 3]) -> Four {
    #[inline(always)]
    fn cross(a: [f32; 3], b: [f32; 3]) -> ([f32; 3], f32) {
        let n = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        (n, ((n[0] * n[0] + n[1] * n[1]) + n[2] * n[2]).sqrt())
    }
    let less = |a: &Four, b: &Four| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let (mut n, mut l) = cross(less(q[1], q[0]), less(q[2], q[0]));
    if l < f32::EPSILON {
        let far = |a: [f32; 3]| a.map(|c| c * 100.0);
        (n, l) = cross(far(less(q[2], q[1])), far(less(q[0], q[1])));
        if l < f32::EPSILON {
            l = 1.0;
        }
    }
    [n[0] / l, n[1] / l, n[2] / l, 0.0]
}

impl Lay {
    pub fn new(b: &Bench) -> Lay {
        let face = b
            .faces
            .iter()
            .map(|t| face_normal(t.map(|v| &b.at[v as usize])));
        Lay {
            at: b.at.clone(),
            face: face.collect(),
            normal: b.normal.clone(),
            next: Vec::new(),
            given: b.faces.len(),
            flat: Vec::new(),
            chosen: Vec::new(),
            memory: Memory {
                reached: b.reached.clone(),
                moved: vec![None; b.kept],
            },
        }
    }

    /// The patch's faces' normals and its vertices'.
    pub fn measure(&mut self, b: &Bench, p: &Patch) {
        self.measure_faces(p);
        for v in p.vertices(b) {
            let v = v as usize;
            let mut n = [0f32; 3];
            for c in &p.corners[v] {
                let f = self.face[c.face()];
                for k in 0..3 {
                    n[k] += f[k];
                }
            }
            let mut l = ((n[0] * n[0] + n[1] * n[1]) + n[2] * n[2]).sqrt();
            if l < f32::EPSILON {
                l = 1.0;
                if !p.corners[v].is_empty() {
                    self.flat.push((v as u32, Flat::Normal(p.corners[v].len())));
                }
            }
            self.normal[v] = [n[0] / l, n[1] / l, n[2] / l, 0.0];
        }
    }

    pub fn measure_faces(&mut self, p: &Patch) {
        self.face.truncate(self.given);
        let at = &self.at;
        self.face.extend(
            p.faces
                .iter()
                .map(|t| face_normal(t.map(|v| &at[v as usize]))),
        );
    }

    /// The patch's own vertices put back where the bench has them, smoothed and fitted.
    pub fn settle(&mut self, b: &Bench, p: &Patch, pull: &Pull, image: &Image) {
        self.start(b, pull);
        self.soften(b, p, pull);
        self.sharpen(b, p, pull, image);
    }

    /// Everything as it is before a patch: a vertex has the normal it came with until its patch is looked at.
    pub fn start(&mut self, b: &Bench, pull: &Pull) {
        self.at[..b.kept].copy_from_slice(&b.at[..b.kept]);
        self.normal.copy_from_slice(&b.normal);
        if !pull.remembers() {
            self.memory.moved.fill(None);
        }
    }

    pub fn soften(&mut self, b: &Bench, p: &Patch, pull: &Pull) {
        if pull.smooth != 0 && !p.inside.is_empty() {
            self.smooth(b, p, pull);
        }
    }

    pub fn sharpen(&mut self, b: &Bench, p: &Patch, pull: &Pull, image: &Image) {
        if pull.fit {
            self.fit(b, p, pull, image);
        }
    }

    fn step(&mut self, list: &[u32], to: impl Fn(&Lay, usize) -> Four) {
        let mut next = std::mem::take(&mut self.next);
        next.clear();
        next.extend(list.iter().map(|&v| to(self, v as usize)));
        for (&v, q) in list.iter().zip(&next) {
            self.at[v as usize] = *q;
            self.memory.moved[v as usize] = Some(*q);
        }
        self.next = next;
    }

    /// The patch's vertices smoothed (`specs/mris_fix_topology.md` §4c step 2).
    fn smooth(&mut self, b: &Bench, p: &Patch, pull: &Pull) {
        const ROUNDS: usize = 25;
        const STEP: f64 = 0.1;
        match pull.smooth {
            1 => (0..ROUNDS).for_each(|_| self.even(p, &p.inside, STEP)),
            2 => self.bend(b, p, pull, ROUNDS),
            3 => {
                self.chosen = chosen(b, p, &mut self.memory.reached);
                let part = self.chosen.len() as f32 * 100.0 / p.inside.len() as f32;
                if part > 50.0 {
                    self.bend(b, p, pull, ROUNDS);
                } else {
                    let list = self.chosen.clone();
                    (0..20).for_each(|_| self.even(p, &list, 0.5));
                    self.bend(b, p, pull, 20);
                }
            }
            _ => {
                self.measure(b, p);
                let list = self.unusual(b, p);
                (0..ROUNDS).for_each(|_| self.even(p, &list, STEP));
            }
        }
        self.measure(b, p);
    }

    /// Vertices moved a part of the way to the mean of their neighbours, all at once.
    fn even(&mut self, p: &Patch, list: &[u32], part: f64) {
        self.step(list, |s, v| {
            let near = &p.near[v];
            let mut m = [0f32; 3];
            for &w in near {
                for (m, c) in m.iter_mut().zip(s.at[w as usize]) {
                    *m += c;
                }
            }
            let q = s.at[v];
            let to = |k: usize| {
                let m = m[k] / near.len() as f32;
                (f64::from(q[k]) + part * f64::from(m - q[k])) as f32
            };
            [to(0), to(1), to(2), 0.0]
        });
    }

    /// The mean way from a vertex to every other one of its neighbours, and those ways' mean length: both by the number of all of them made
    /// even, twice those looked at (FS-1563).
    #[inline(always)]
    fn ways(&self, p: &Patch, v: usize) -> ([f32; 3], f32) {
        let q = self.at[v];
        let mut way = [0f32; 3];
        let mut far = 0f32;
        let near = &p.near[v];
        for &w in near.iter().step_by(2) {
            let o = self.at[w as usize];
            let d = [o[0] - q[0], o[1] - q[1], o[2] - q[2]];
            for k in 0..3 {
                way[k] += d[k];
            }
            far += ((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt();
        }
        let count = near.len().next_multiple_of(2) as f32;
        (way.map(|c| c / count), far / count)
    }

    /// Rounds of moves along the surface, and across it where it is more curved than the cortex is.
    fn bend(&mut self, b: &Bench, p: &Patch, pull: &Pull, rounds: usize) {
        const STEP: f64 = 0.1;
        // the mean curvatures as radii, and what lies between them
        let [least, most] = pull.curvatures.map(|k| -1.0 / k);
        let e = (1.0 / least + 1.0 / most) / 2.0;
        let f = 6.0 / (1.0 / least - 1.0 / most);
        for _ in 0..rounds {
            self.measure(b, p);
            self.step(&p.inside, |s, v| {
                let (q, n) = (s.at[v], s.normal[v]);
                let (way, far) = s.ways(p, v);
                let up = (way[0] * n[0] + way[1] * n[1]) + way[2] * n[2];
                let radius = (far * far) / (2.0 * up.abs());
                let x = f * (1.0 / radius - e);
                let t = if pull.glibc {
                    math::tanhf_glibc(x)
                } else {
                    math::tanhf(x)
                };
                let part = (1.0 + t) / 2.0;
                let to = |k: usize| {
                    let up = up * n[k];
                    let along = way[k] - up;
                    (f64::from(q[k]) + STEP * f64::from(along + part * up)) as f32
                };
                [to(0), to(1), to(2), 0.0]
            });
        }
    }

    /// The patch's own vertices whose curvature lies more than its spread from the mean (both over the whole patch's number of vertices).
    fn unusual(&self, b: &Bench, p: &Patch) -> Vec<u32> {
        let bends: Vec<f32> = p
            .inside
            .iter()
            .map(|&v| {
                let n = self.normal[v as usize];
                let (way, far) = self.ways(p, v as usize);
                let up = (way[0] * n[0] + way[1] * n[1]) + way[2] * n[2];
                2.0 * up / (far * far)
            })
            .collect();
        let count = p.count(b) as f32;
        let mean = bends.iter().sum::<f32>() / count;
        let square = bends.iter().map(|c| c * c).sum::<f32>() / count;
        let spread = (square - mean * mean).sqrt();
        let far = bends.iter().map(|c| (c - mean).abs() > spread);
        let own = p.inside.iter().zip(far);
        own.filter(|(_, f)| *f).map(|(v, _)| *v).collect()
    }

    fn fit(&mut self, b: &Bench, p: &Patch, pull: &Pull, image: &Image) {
        const ROUNDS: usize = 40;
        let middle = f64::from(pull.middle);
        for _ in 0..ROUNDS {
            self.step(&p.inside, |s, v| {
                let (q, n) = (s.at[v].map(f64::from), s.normal[v].map(f64::from));
                let near = &p.near[v];
                let mut m = [0f64; 3];
                for &w in near {
                    for (m, c) in m.iter_mut().zip(s.at[w as usize]) {
                        *m += f64::from(c);
                    }
                }
                let by = 1.0 / near.len() as f64;
                let to = |by: f64| std::array::from_fn(|k| q[k] + by * n[k]);
                let (white, mid, gray) = (image.at(to(-0.5)), image.at(to(0.0)), image.at(to(0.5)));
                let g = ((white - gray) * (mid - middle)).clamp(-0.2, 0.2);
                let to = |k: usize| (q[k] + 0.5 * (0.5 * (m[k] * by - q[k]) + g * n[k])) as f32;
                [to(0), to(1), to(2), 0.0]
            });
            self.measure(b, p);
        }
    }
}
