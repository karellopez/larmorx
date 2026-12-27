// SPDX-License-Identifier: Apache-2.0
//! A patch's vertices moved: smoothed, then drawn to the edge between gray and white (`specs/mris_fix_topology.md` §4c steps 2 to 5).

use larmorx_core::math;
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
    /// The vertices whose faces' directions cancelled, and how many faces each has.
    pub flat: Vec<(u32, u32)>,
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
            normal: vec![[0.0; 4]; b.patch],
            next: Vec::new(),
            given: b.faces.len(),
            flat: Vec::new(),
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
                self.flat.push((v as u32, p.corners[v].len() as u32));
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
        self.at[..b.kept].copy_from_slice(&b.at[..b.kept]);
        self.soften(b, p, pull);
        self.sharpen(b, p, pull, image);
    }

    pub fn soften(&mut self, b: &Bench, p: &Patch, pull: &Pull) {
        if pull.smooth != 0 && !p.inside.is_empty() {
            self.smooth(b, p, pull);
        } else {
            self.measure(b, p);
        }
    }

    pub fn sharpen(&mut self, b: &Bench, p: &Patch, pull: &Pull, image: &Image) {
        if pull.fit {
            self.fit(b, p, pull, image);
        }
    }

    fn step(&mut self, p: &Patch, to: impl Fn(&Lay, usize) -> Four) {
        let mut next = std::mem::take(&mut self.next);
        next.clear();
        next.extend(p.inside.iter().map(|&v| to(self, v as usize)));
        for (&v, q) in p.inside.iter().zip(&next) {
            self.at[v as usize] = *q;
        }
        self.next = next;
    }

    fn smooth(&mut self, b: &Bench, p: &Patch, pull: &Pull) {
        const ROUNDS: usize = 25;
        const STEP: f64 = 0.1;
        // the mean curvatures as radii, and what lies between them
        let [least, most] = pull.curvatures.map(|k| -1.0 / k);
        let e = (1.0 / least + 1.0 / most) / 2.0;
        let f = 6.0 / (1.0 / least - 1.0 / most);
        for _ in 0..ROUNDS {
            if pull.smooth == 1 {
                self.step(p, |s, v| {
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
                        (f64::from(q[k]) + STEP * f64::from(m - q[k])) as f32
                    };
                    [to(0), to(1), to(2), 0.0]
                });
                continue;
            }
            self.measure(b, p);
            self.step(p, |s, v| {
                let (q, n) = (s.at[v], s.normal[v]);
                let mut way = [0f32; 3];
                let mut far = 0f32;
                let near = &p.near[v];
                for &w in near.iter().step_by(2) {
                    let o = s.at[w as usize];
                    let d = [o[0] - q[0], o[1] - q[1], o[2] - q[2]];
                    for k in 0..3 {
                        way[k] += d[k];
                    }
                    far += ((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt();
                }
                // (by the number of neighbours, made even: twice those looked at, FS-1563)
                let count = near.len().next_multiple_of(2) as f32;
                let way = way.map(|c| c / count);
                let far = far / count;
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
        self.measure(b, p);
    }

    fn fit(&mut self, b: &Bench, p: &Patch, pull: &Pull, image: &Image) {
        const ROUNDS: usize = 40;
        let middle = f64::from(pull.middle);
        for _ in 0..ROUNDS {
            self.step(p, |s, v| {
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
