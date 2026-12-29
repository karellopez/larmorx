// SPDX-License-Identifier: Apache-2.0
//! A sphere that is fitted to a head in small steps (`specs/mri_watershed.md` §5.1 to §5.3): its vertices, where they lie
//! in the volume, the passes that move them, and the voxels it holds.

use larmorx_core::wide::Kernel;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, filled, pieces};
use larmorx_fs_surf::{Shape, Surface, read};

use super::guide::Rows;
use super::{Size, error};
use crate::bits::{Bits, share};

/// A point or a direction.
pub type V3 = [f32; 3];

pub fn dot(a: V3, b: V3) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

pub fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// `v` divided by its length where that is above 1.
pub fn held(v: V3) -> V3 {
    let l = length(v);
    if l > 1.0 { v.map(|c| c / l) } else { v }
}

/// Where a surface's points lie in the volume.
#[derive(Clone)]
pub struct Grid {
    to_voxel: Rows,
    pub to_surface: Rows,
    pub size: [i32; 3],
}

impl Grid {
    /// In scanner coordinates, or in tkregister's.
    pub fn of(p: &mut Process, g: &VolGeom, tkregister: bool) -> Result<Grid, Stop> {
        let to_surface = if tkregister {
            p.vox2ras_tkreg(g)?
        } else {
            p.extract_i_to_r(g)?
        };
        let to_voxel = p.inverse_of(&to_surface)?.ok_or(Stop::Exit(1))?;
        let rows = |m: &larmorx_fs_core::maths::matrix::Matrix| {
            [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)))
        };
        Ok(Grid {
            to_voxel: rows(&to_voxel),
            to_surface: rows(&to_surface),
            size: [g.width, g.height, g.depth],
        })
    }

    pub fn inverse(&self) -> &Rows {
        &self.to_voxel
    }

    #[inline(always)]
    pub fn at(&self, [x, y, z]: V3) -> V3 {
        self.to_voxel
            .map(|r| ((r[0] * x + r[1] * y) + r[2] * z) + r[3])
    }

    /// The voxel of a point; none outside the volume.
    #[inline(always)]
    pub fn voxel(&self, at: V3) -> Option<[i32; 3]> {
        let v = self.at(at).map(|v| (f64::from(v) + 0.5) as i32);
        let inside = (0..3).all(|a| v[a] >= 0 && v[a] < self.size[a]);
        inside.then_some(v)
    }

    #[inline(always)]
    pub fn place(&self, [x, y, z]: [i32; 3]) -> usize {
        x as usize + self.size[0] as usize * (y as usize + self.size[1] as usize * z as usize)
    }

    /// The value of a volume of bytes at a point, 0 outside.
    #[inline(always)]
    pub fn value(&self, v: &[u8], at: V3) -> u8 {
        self.voxel(at).map_or(0, |k| v[self.place(k)])
    }
}

/// The nine places of a layer around a vertex, in the plane across its normal.
pub const NINE: [[f32; 2]; 9] = {
    let mut to = [[0.0; 2]; 9];
    let mut k = 0;
    while k < 9 {
        to[k] = [(k / 3) as f32 - 1.0, (k % 3) as f32 - 1.0];
        k += 1;
    }
    to
};

/// Four such layers from a depth on, as FreeSurfer's fits read them: how far in, and the two steps across.
const LAYERS: [[f32; 36]; 3] = {
    let mut to = [[0.0; 36]; 3];
    let mut k = 0;
    while k < 36 {
        to[0][k] = (k / 9) as f32;
        to[1][k] = NINE[k % 9][0];
        to[2][k] = NINE[k % 9][1];
        k += 1;
    }
    to
};

/// The 36 values of four layers around a vertex: `x - h n + a u + b w`. `ONCE`: each place worked out in double precision and
/// rounded once (the second fit's), else a float at every step.
pub struct Layers<'a, const ONCE: bool> {
    pub volume: &'a [u8],
    pub grid: &'a Grid,
    pub at: V3,
    pub normal: V3,
    pub plane: [V3; 2],
    /// The first layer's depth.
    pub depth: f32,
}

impl<const ONCE: bool> Kernel for Layers<'_, ONCE> {
    type Out = [f32; 36];

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [f32; 36] {
        let mut at = [[0f32; 36]; 3];
        let [u, w] = self.plane;
        for (k, at) in at.iter_mut().enumerate() {
            let (x, n, u, w) = (self.at[k], self.normal[k], u[k], w[k]);
            for (i, at) in at.iter_mut().enumerate() {
                let [h, a, b] = [LAYERS[0][i] + self.depth, LAYERS[1][i], LAYERS[2][i]];
                *at = if ONCE {
                    let d = |v: f32| f64::from(v);
                    (d(x) - d(h) * d(n) + d(a) * d(u) + d(b) * d(w)) as f32
                } else {
                    ((x - h * n) + a * u) + b * w
                };
            }
        }
        // the voxels: a place outside the volume gets a number beyond it
        let mut place = [[0i32; 36]; 3];
        for (to, r) in place.iter_mut().zip(&self.grid.to_voxel) {
            for (i, to) in to.iter_mut().enumerate() {
                let t = ((r[0] * at[0][i] + r[1] * at[1][i]) + r[2] * at[2][i]) + r[3];
                *to = (f64::from(t) + 0.5) as i32;
            }
        }
        let [w, h, d] = self.grid.size.map(|n| n as u32);
        let mut one = [0u32; 36];
        for (i, one) in one.iter_mut().enumerate() {
            let [x, y, z] = [0, 1, 2].map(|k| place[k][i] as u32);
            let inside = (x < w) & (y < h) & (z < d);
            let k = x.wrapping_add(w.wrapping_mul(y.wrapping_add(h.wrapping_mul(z))));
            *one = if inside { k } else { u32::MAX };
        }
        one.map(|k| f32::from(self.volume.get(k as usize).copied().unwrap_or(0)))
    }
}

/// `x + h n`.
#[inline(always)]
pub fn along(x: V3, h: f32, n: V3) -> V3 {
    [0, 1, 2].map(|a| h * n[a] + x[a])
}

/// A sphere on its way.
#[derive(Clone)]
pub struct Balloon {
    pub shape: Shape,
    pub surface: Surface,
    pub grid: Grid,
    pub threads: usize,
}

/// A vertex on its way.
#[derive(Clone, Copy, Default)]
struct Walk {
    /// The step of the last pass.
    step: V3,
    /// Its last four places.
    places: [V3; 4],
    /// How far its neighbours are, how far its last places lie from each other.
    far: f32,
    error: f64,
}

/// The vertices of one job.
const PIECE: usize = 512;

/// What a vertex's neighbours say.
pub struct Around {
    /// The mean step to them, the mean distance.
    pub to: V3,
    pub far: f32,
    /// The step along the normal: its size, and itself; the rest of it.
    pub bend: f32,
    pub normal: V3,
    pub tangent: V3,
}

/// How long a fit goes on.
pub struct Until {
    /// Under this (ten thousand times the measure) it ends, after this many passes at least and at most.
    pub measure: f64,
    pub least: i32,
    pub most: i32,
    /// The passes that follow.
    pub more: i32,
}

pub fn three(v: &Four) -> V3 {
    [v[0], v[1], v[2]]
}

impl Balloon {
    /// One of the spheres that FreeSurfer has.
    pub fn read(p: &mut Process, name: &str, grid: Grid, threads: usize) -> Result<Balloon, Stop> {
        let Some(home) = p.env.get("FREESURFER_HOME") else {
            let text = "\n\nCannot find the environment variable FREESURFER_HOME\n";
            return Err(error(p, text));
        };
        let file = [home, b"/lib/bem/", name.as_bytes()].concat();
        if !larmorx_fs_core::files::file_exists(&file) {
            p.put_out(b"Could not open the file (null)\n");
            return Err(Stop::Exit(codes::NO_FILE & 0xff));
        }
        let read = read::read_shape(p, &file, true, threads)?;
        let (surface, shape) = read.ok_or(Stop::Exit(1))?;
        Ok(Balloon {
            shape,
            surface,
            grid,
            threads,
        })
    }

    /// Scaled along each axis and moved.
    pub fn place(&mut self, scale: [f64; 3], to: [f64; 3]) {
        for at in &mut self.shape.at {
            for a in 0..3 {
                at[a] = (scale[a] * f64::from(at[a]) + to[a]) as f32;
            }
        }
    }

    pub fn vertices(&self) -> usize {
        self.shape.at.len()
    }

    /// The normals of the vertices as they lie now.
    pub fn normals(&mut self, p: &mut Process) {
        self.shape.measure_normals_alone(p);
    }

    pub fn around(&self, v: usize) -> Around {
        let (x, n) = (three(&self.shape.at[v]), three(&self.shape.normal[v]));
        let near = self.shape.rings.within(v, 1);
        let (mut to, mut far) = ([0f32; 3], 0f32);
        for &j in near {
            let y = self.shape.at[j as usize];
            let d = [y[0] - x[0], y[1] - x[1], y[2] - x[2]];
            for a in 0..3 {
                to[a] += d[a];
            }
            far += length(d);
        }
        let k = near.len() as f32;
        let to = to.map(|v| v / k);
        let bend = dot(to, n);
        let normal = n.map(|n| bend * n);
        Around {
            to,
            far: far / k,
            bend,
            normal,
            tangent: [0, 1, 2].map(|a| to[a] - normal[a]),
        }
    }

    /// A number a vertex as the mean of it and its neighbours', so many times.
    pub fn averaged(&self, v: &mut Vec<f32>, times: usize) {
        for _ in 0..times {
            let now = &*v;
            *v = filled(self.threads, now.len(), |i| {
                let near = self.shape.rings.within(i, 1);
                let sum = near.iter().fold(now[i], |s, &j| s + now[j as usize]);
                sum / (near.len() + 1) as f32
            });
        }
    }

    /// Passes of `pull`, each moving every vertex at once, until the surface stands; their count. `before` looks at the surface
    /// before a pass, `after` when it has moved; both may change what `pull` reads.
    pub fn fit<S: Sync>(
        &mut self,
        p: &mut Process,
        until: &Until,
        state: &mut S,
        mut before: impl FnMut(&mut S, &Balloon, &mut Process) -> Result<(), Stop>,
        pull: impl Fn(&S, &Balloon, usize, &Around) -> V3 + Sync,
        mut after: impl FnMut(&mut S, &Balloon, &mut Process, i32) -> Result<(), Stop>,
    ) -> Result<i32, Stop> {
        let n = self.vertices();
        let mut walks = vec![Walk::default(); n];
        // the last ten numbers of the surface
        let (mut lengths, mut errors) = ([0f64; 10], [0f64; 10]);
        let mut last = 0f64;
        let mut end = None;
        self.normals(p);
        for i in 0.. {
            before(state, self, p)?;
            let (b, state_now) = (&*self, &*state);
            each(b.threads, pieces(&mut walks, PIECE), |(first, walks)| {
                for (v, w) in (first..).zip(walks) {
                    let around = b.around(v);
                    let d = pull(state_now, b, v, &around);
                    w.step = held([0, 1, 2].map(|a| 0.8 * w.step[a] + 0.9 * d[a]));
                    w.far = around.far;
                    w.places[i as usize % 4] = three(&b.shape.at[v]);
                    let places = &w.places;
                    let mean = [0, 1, 2]
                        .map(|a| places.iter().fold(0f64, |s, p| s + f64::from(p[a])) / 4.0);
                    w.error = places.iter().fold(0f64, |s, q| {
                        let d = [0, 1, 2].map(|a| f64::from(q[a]) - mean[a]);
                        s + (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) / 4.0
                    });
                }
            });
            let (mut far, mut error) = (0f64, 0f64);
            for (at, w) in self.shape.at.iter_mut().zip(&walks) {
                (0..3).for_each(|a| at[a] += w.step[a]);
                far += f64::from(w.far);
                error += w.error;
            }
            self.normals(p);
            after(state, self, p, i)?;
            lengths[i as usize % 10] = far / n as f64;
            errors[i as usize % 10] = error / n as f64;
            let spread = |t: &[f64; 10]| {
                let mean = t.iter().fold(0.0, |s, v| s + v / 10.0);
                t.iter().fold(0.0, |s, v| s + (v - mean) * (v - mean))
            };
            let now = spread(&lengths) + 10.0 * spread(&errors);
            let measure = (last + now) / 2.0;
            last = now;
            if end.is_none()
                && ((i > until.least && 10_000.0 * measure < until.measure) || i > until.most)
            {
                end = Some(i + until.more);
            }
            if end == Some(i) {
                return Ok(i + 1);
            }
        }
        Ok(0)
    }

    /// The voxels that the triangles go through, the surface moved by `h` along its normals.
    pub fn drawn(&self, h: f32) -> Bits {
        let at: Vec<V3> = (0..self.vertices())
            .map(|v| {
                let x = three(&self.shape.at[v]);
                if h == 0.0 {
                    x
                } else {
                    along(x, h, three(&self.shape.normal[v]))
                }
            })
            .collect();
        let draw = |bits: &mut Bits, f: [u32; 3]| {
            let [a, b, c] = f.map(|v| at[v as usize]);
            let less = |p: V3, q: V3| [0, 1, 2].map(|k| p[k] - q[k]);
            let sides = [length(less(b, a)), length(less(c, b)), length(less(a, c))];
            let most = sides[0].max(sides[1]).max(sides[2]);
            let nu = (2.0 * sides[0]).ceil() as i32;
            let nv = (2.0 * most).ceil() as i32;
            for v in 0..=nv {
                let on =
                    |from: V3| [0, 1, 2].map(|k| from[k] + (c[k] - from[k]) * v as f32 / nv as f32);
                let (from, to) = (on(a), on(b));
                for u in 0..=nu {
                    let at = [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * u as f32 / nu as f32);
                    if let Some(at) = self.grid.voxel(at) {
                        bits.set(at);
                    }
                }
            }
        };
        let faces = self.shape.mesh.faces();
        let mut of = vec![Bits::none(self.grid.size); self.threads.max(1)];
        let some = faces.chunks(faces.len().div_ceil(of.len()).max(1));
        let parts = of.iter_mut().zip(some).collect();
        share(
            self.threads,
            parts,
            |(bits, faces): (&mut Bits, &[[u32; 3]])| {
                faces.iter().for_each(|&f| draw(bits, f));
            },
        );
        let (first, others) = of.split_at_mut(1);
        others.iter().for_each(|bits| first[0].join(bits));
        of.swap_remove(0)
    }

    /// The surface drawn into a volume of bytes (`-surf_debug`): its triangles, then its vertices.
    pub fn draw(&self, on: &mut [u8]) {
        const TRIANGLES: u8 = 255;
        const VERTICES: u8 = 80;
        self.drawn(0.0).places().for_each(|k| on[k] = TRIANGLES);
        for at in &self.shape.at {
            if let Some(at) = self.grid.voxel(three(at)) {
                on[self.grid.place(at)] = VERTICES;
            }
        }
    }

    /// The voxels outside the surface (§5.2), drawn `h` further out.
    pub fn outside(&self, h: f32) -> Bits {
        let free = self.drawn(h).others();
        let size = self.grid.size;
        let mut out = Bits::none(size);
        out.set([1; 3]);
        out.reach(&free);
        // (the volume's six faces are outside whatever is there)
        let last = size.map(|n| n - 1);
        for z in 0..size[2] {
            for y in 0..size[1] {
                if z == 0 || y == 0 || z == last[2] || y == last[1] {
                    (0..size[0]).for_each(|x| out.set([x, y, z]));
                } else {
                    out.set([0, y, z]);
                    out.set([last[0], y, z]);
                }
            }
        }
        out
    }
}

/// §5.1: where the brain's basins lie: their middle and how far they reach.
pub fn reach(p: &mut Process, brain: &[u8], [w, h, _]: Size) -> Result<([f64; 3], i32), Stop> {
    let (mut sum, mut n) = ([0f64; 3], 0u64);
    let mut low = [f64::MAX; 3];
    let mut high = [0f64; 3];
    for (k, _) in brain.iter().enumerate().filter(|(_, v)| **v != 0) {
        let at = [k % w, k / w % h, k / w / h].map(|v| v as f64);
        n += 1;
        for a in 0..3 {
            sum[a] += at[a];
            low[a] = low[a].min(at[a]);
            high[a] = high[a].max(at[a]);
        }
    }
    if n == 0 {
        return Err(error(p, "\n Problem of COG calculation"));
    }
    let centre = sum.map(|v| v / n as f64);
    let far = [
        (centre[0] - low[0]).max(high[0] - centre[0]),
        centre[1] - low[1],
        high[2] - centre[2],
    ];
    Ok((centre, far.iter().map(|v| *v as i32).max().unwrap_or(0)))
}

/// A pass's displacement: the pull to the neighbours along the surface and, by `q`, along the normal, and the force
/// `f` along the normal.
#[inline(always)]
pub fn displaced(t: V3, s: V3, q: f64, n: V3, f: f64) -> V3 {
    [0, 1, 2].map(|k| (0.8 * f64::from(t[k]) + q * f64::from(s[k]) + f * f64::from(n[k])) as f32)
}

/// The same with half the bend's pull and a force in single precision.
#[inline(always)]
pub fn pulled(t: V3, s: V3, n: V3, f: f32) -> V3 {
    [0, 1, 2].map(|k| (0.8 * f64::from(t[k]) + 0.5 * f64::from(s[k]) + f64::from(f * n[k])) as f32)
}

#[cfg(test)]
mod tests {
    use larmorx_core::wide;

    use super::*;

    /// The 36 values are those of the places worked out one by one, in every width of the processor's vectors, outside the
    /// volume too.
    #[test]
    fn layers_at_every_width() {
        let size = [19i32, 23, 17];
        let count = size.iter().product::<i32>();
        let volume: Vec<u8> = (0..count).map(|k| (k * 37 % 251) as u8 + 1).collect();
        let grid = Grid {
            to_voxel: [
                [-1.0, 0.0, 0.0, 9.3],
                [0.0, 0.1, -0.97, 11.2],
                [0.02, 1.0, 0.0, 8.1],
            ],
            to_surface: [[0.0; 4]; 3],
            size,
        };
        let normal = [0.48f32, -0.6, 0.64];
        let plane = super::super::tissues::plane(normal);
        for k in 0..400 {
            let at = [0, 1, 2].map(|a| ((k * (7 + 4 * a) + a) % 31) as f32 * 0.9 - 13.0);
            let one = |once: bool, i: usize| {
                let (h, [a, b]) = ((i / 9) as f32, NINE[i % 9]);
                let place = [0, 1, 2].map(|j| {
                    let (x, n, u, w) = (at[j], normal[j], plane[0][j], plane[1][j]);
                    if once {
                        let d = |v: f32| f64::from(v);
                        (d(x) - d(h) * d(n) + d(a) * d(u) + d(b) * d(w)) as f32
                    } else {
                        ((x - h * n) + a * u) + b * w
                    }
                });
                f32::from(grid.value(&volume, place))
            };
            for width in wide::widths() {
                macro_rules! same {
                    ($once:literal) => {
                        let layers = Layers::<$once> {
                            volume: &volume,
                            grid: &grid,
                            at,
                            normal,
                            plane,
                            depth: 0.0,
                        };
                        let all: [f32; 36] = std::array::from_fn(|i| one($once, i));
                        assert_eq!(wide::run_at(width, layers), all);
                    };
                }
                same!(true);
                same!(false);
            }
        }
    }
}
