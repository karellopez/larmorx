// SPDX-License-Identifier: Apache-2.0
//! How likely a patch is (`specs/mris_fix_topology.md` §4c step 6): by the intensities at its vertices and faces, by the image to either
//! side of it, by how it is curved and how its faces bend.

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::crossing::{corners, is_tiny, share_a_corner, triangles_meet};

use super::bench::Bench;
use super::bend::{Sums, across};
use super::distance::Volume;
use super::grid::Image;
use super::learn::middle;
use super::moves::{Flat, Lay, Pull};
use super::patch::Patch;
use super::statistics::{Spread, sides};

/// A patch's terms: of its faces, its vertices, its normals' dots, its curvatures, and of the volume; and their weighted sum.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Fitness {
    pub face: f64,
    pub vertex: f64,
    pub dots: f64,
    pub curvature: f64,
    pub volume: f64,
    pub whole: f64,
}

/// What every patch of a defect is judged with.
pub(crate) struct Judge<'a> {
    pub image: &'a Image,
    pub spread: &'a Spread,
    pub pull: Pull,
    /// The weights of the intensities, the dots, the curvatures and the volume.
    pub weights: [f64; 4],
    pub volume: Option<&'a Volume>,
}

/// The room one thread judges patches in.
pub(crate) struct Room {
    pub patch: Patch,
    pub lay: Lay,
    pub field: super::distance::Field,
    process: Process,
    /// How far each of the defect's vertices moved, less where it lies near the surface.
    pub moved: Vec<f32>,
}

impl Room {
    pub fn new(p: &Process, b: &Bench, volume: Option<&Volume>) -> Room {
        Room {
            patch: Patch::new(b),
            lay: Lay::new(b),
            field: super::distance::Field::new(volume),
            process: Process::silent(larmorx_fs_core::Environment::default(), p.mode()),
            moved: vec![0.0; b.kept],
        }
    }
}

impl Room {
    /// How many of the patch's faces cross a later one of them that shares no corner with it.
    pub fn crossing_faces(&self) -> usize {
        let faces = &self.patch.faces;
        let at: Vec<_> = faces.iter().map(|t| corners(&self.lay.at, t)).collect();
        let whole: Vec<bool> = at.iter().map(|t| !is_tiny(t)).collect();
        (0..faces.len())
            .filter(|&i| {
                whole[i]
                    && (i + 1..faces.len()).any(|j| {
                        whole[j]
                            && !share_a_corner(&faces[i], &faces[j])
                            && triangles_meet(&at[i], &at[j])
                    })
            })
            .count()
    }
}

/// A number as a single-precision one holds it (each term is kept as one: observed).
fn single(x: f64) -> f64 {
    f64::from(x as f32)
}

const NEARLY_NOTHING: f64 = f32::EPSILON as f64;

impl Judge<'_> {
    /// Makes the patch of an order and judges it.
    pub fn score(
        &self,
        room: &mut Room,
        b: &Bench,
        order: &[u32],
        gone: &[bool],
    ) -> Result<Fitness, Stop> {
        room.patch.make(b, order, gone);
        self.score_made(room, b)
    }

    /// Judges the patch that was made in a room.
    pub fn score_made(&self, room: &mut Room, b: &Bench) -> Result<Fitness, Stop> {
        if room.patch.trouble.failed {
            return Ok(Fitness::default());
        }
        room.lay.settle(b, &room.patch, &self.pull, self.image);
        for v in 0..b.kept {
            let (a, o) = (room.lay.at[v], b.at[v]);
            let d = [a[0] - o[0], a[1] - o[1], a[2] - o[2]];
            room.moved[v] = ((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt();
        }
        room.lay.measure_faces(&room.patch);
        self.judge(room, b)
    }

    fn judge(&self, room: &mut Room, b: &Bench) -> Result<Fitness, Stop> {
        let (patch, lay) = (&room.patch, &room.lay);
        let mut flat = Vec::new();
        let mut f = Fitness::default();
        let count = patch.count(b) as f64;
        let on = |k: usize| self.weights[k] > NEARLY_NOTHING;
        if on(0) {
            let mut sum = 0f64;
            for v in patch.vertices(b) {
                let v = v as usize;
                sum += self
                    .spread
                    .of_intensities(sides(self.image, &lay.at[v], &lay.normal[v]));
            }
            f.vertex = single(sum / count);
            let mut sum = 0f64;
            for (t, n) in patch.faces.iter().zip(&lay.face[patch.first_face()..]) {
                let c = middle(t.map(|v| lay.at[v as usize]));
                sum += self.spread.of_intensities(sides(self.image, &c, n));
            }
            f.face = f64::from(sum as f32 / patch.faces.len() as f32);
        }
        if let Some(volume) = self.volume
            && on(3)
        {
            f.volume = volume.judge(&mut room.field, b, patch, lay, &mut room.moved);
        }
        if on(2) {
            let mut sum = 0f64;
            for v in patch.vertices(b) {
                let k = curvatures(&mut room.process, patch, lay, v as usize, &mut flat)?;
                sum += f64::from(self.spread.of_curvatures(k));
            }
            f.curvature = single(sum / count);
        }
        if on(1) {
            let mut sum = 0f64;
            for v in patch.vertices(b) {
                let v = v as usize;
                let near = patch.near[v].iter().map(|&w| lay.at[w as usize]);
                sum += self.spread.of_dots(&lay.at[v], &lay.normal[v], near);
            }
            f.dots = single(sum / count);
        }
        f.whole = self.weights[0] * (f.vertex + f.face)
            + self.weights[3] * f.volume
            + self.weights[2] * f.curvature
            + self.weights[1] * f.dots;
        let odd = patch.vertices(b).any(|v| {
            let near = &patch.near[v as usize];
            near.iter().any(|&w| patch.faces_at(b, v, w) != 2)
        });
        if odd {
            f.whole -= 10_000_000.0;
        }
        room.lay.flat.append(&mut flat);
        Ok(f)
    }
}

/// The curvatures of the patch at one of its vertices.
fn curvatures(
    p: &mut Process,
    patch: &Patch,
    lay: &Lay,
    v: usize,
    flat: &mut Vec<(u32, Flat)>,
) -> Result<[f32; 2], Stop> {
    let (q, n) = (lay.at[v], lay.normal[v]);
    let ([e1, e2], has_length) = across(&n);
    for (which, _) in ["first", "second"]
        .into_iter()
        .zip(has_length)
        .filter(|(_, l)| !l)
    {
        flat.push((v as u32, Flat::Across(which)));
    }
    let mut sums = Sums::default();
    let (mut low, mut high) = (10_000f32, -10_000f32);
    for &w in &patch.near[v] {
        let o = lay.at[w as usize];
        let y = [o[0] - q[0], o[1] - q[1], o[2] - q[2]];
        let along = |e: &[f32; 3]| f64::from((e[0] * y[0] + e[1] * y[1]) + e[2] * y[2]);
        let (u, v) = (along(&e1), along(&e2));
        let height = (n[0] * y[0] + n[1] * y[1]) + n[2] * y[2];
        let square = (u * u + v * v) as f32;
        if square >= f32::EPSILON {
            let k = height / square;
            low = low.min(k);
            high = high.max(k);
        }
        sums.add(
            [(u * u) as f32, (2.0 * u * v) as f32, (v * v) as f32],
            height,
        );
    }
    sums.solve(p, high, low)
}
