// SPDX-License-Identifier: Apache-2.0
//! A sphere that is fitted to a head in small steps (`specs/mri_watershed.md` §5.1 to §5.3): its vertices, where they lie
//! in the volume, the passes that move them, and the voxels it holds.

use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::{Shape, Surface, read};

use super::guide::Rows;
use super::{Size, error};
use crate::bits::Bits;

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
    if mode() == 70 {
        let l = v
            .iter()
            .map(|c| f64::from(*c) * f64::from(*c))
            .sum::<f64>()
            .sqrt();
        return if l > 1.0 {
            v.map(|c| (f64::from(c) / l) as f32)
        } else {
            v
        };
    }
    if mode() == 72 {
        let i = 1.0 / l;
        return if l > 1.0 { v.map(|c| c * i) } else { v };
    }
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
        let v = if mode() == 56 {
            self.at(at).map(|v| (v + 0.5f32) as i32)
        } else if mode() == 61 {
            self.at(at).map(|v| (f64::from(v) + 0.5).floor() as i32)
        } else {
            self.at(at).map(|v| (f64::from(v) + 0.5) as i32)
        };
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

/// `x + h n`.
#[inline(always)]
pub fn along(x: V3, h: f32, n: V3) -> V3 {
    [0, 1, 2].map(|a| h * n[a] + x[a])
}

pub fn bitw(k: u32) -> bool {
    static V: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
        std::env::var("LX_W")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    });
    *V >> k & 1 != 0
}

pub fn bit(k: u32) -> bool {
    static V: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
        std::env::var("LX_V")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    });
    *V >> k & 1 != 0
}

/// A sphere on its way.
pub struct Balloon {
    pub shape: Shape,
    pub surface: Surface,
    pub grid: Grid,
}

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
    pub fn read(p: &mut Process, name: &str, grid: Grid) -> Result<Balloon, Stop> {
        let Some(home) = p.env.get("FREESURFER_HOME") else {
            let text = "\n\nCannot find the environment variable FREESURFER_HOME\n";
            return Err(error(p, text));
        };
        let file = [home, b"/lib/bem/", name.as_bytes()].concat();
        if !larmorx_fs_core::files::file_exists(&file) {
            p.put_out(b"Could not open the file (null)\n");
            return Err(Stop::Exit(codes::NO_FILE & 0xff));
        }
        let read = read::read_shape(p, &file, true, 1)?;
        let (surface, shape) = read.ok_or(Stop::Exit(1))?;
        if let Ok(to) = std::env::var("LX_NB") {
            let t: String = (0..shape.at.len())
                .map(|v| {
                    shape
                        .rings
                        .within(v, 1)
                        .iter()
                        .map(|j| format!("{j} "))
                        .collect::<String>()
                        + "\n"
                })
                .collect();
            std::fs::write(format!("{to}.{}", shape.at.len()), t).unwrap();
        }
        Ok(Balloon {
            shape,
            surface,
            grid,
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
        if mode() == 71 {
            let _ = self.shape.measure(p);
            return;
        }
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
        let to = if mode() == 92 {
            let i = 1.0 / k;
            to.map(|v| v * i)
        } else {
            to.map(|v| v / k)
        };
        let bend = if mode() == 93 {
            (0..3)
                .map(|a| f64::from(to[a]) * f64::from(n[a]))
                .sum::<f64>() as f32
        } else if mode() == 94 {
            to[2] * n[2] + to[1] * n[1] + to[0] * n[0]
        } else {
            dot(to, n)
        };
        let normal = n.map(|n| bend * n);
        Around {
            to,
            far: far / k,
            bend,
            normal,
            tangent: [0, 1, 2].map(|a| to[a] - normal[a]),
        }
    }

    /// Passes of `pull`, each moving every vertex at once, until the surface stands; their count. `each` looks at the surface
    /// before a pass.
    pub fn fit(
        &mut self,
        p: &mut Process,
        until: &Until,
        mut pull: impl FnMut(&Balloon, usize, &Around, V3) -> V3,
        mut each: impl FnMut(&mut Balloon, &mut Process, i32) -> Result<(), Stop>,
    ) -> Result<i32, Stop> {
        let n = self.vertices();
        let mut last = vec![[0f32; 3]; n];
        // the last four places of each vertex, the last ten numbers of the surface
        let mut places = vec![[[0f32; 3]; 4]; n];
        let (mut lengths, mut errors) = ([0f64; 10], [0f64; 10]);
        let mut before = 0f64;
        let mut end = None;
        self.normals(p);
        let mut i = 0;
        loop {
            each(self, p, i)?;
            let mut steps = Vec::with_capacity(n);
            let (mut far, mut error) = (0f32, 0f64);
            for v in 0..n {
                let around = self.around(v);
                far += around.far;
                let d = pull(self, v, &around, last[v]);
                let step = if mode() == 91 {
                    held(
                        [0, 1, 2]
                            .map(|a| (0.8 * f64::from(last[v][a]) + 0.9 * f64::from(d[a])) as f32),
                    )
                } else {
                    held([0, 1, 2].map(|a| 0.8 * last[v][a] + 0.9 * d[a]))
                };
                steps.push(step);
                let place = &mut places[v];
                place[i as usize % 4] = three(&self.shape.at[v]);
                let mean =
                    [0, 1, 2].map(|a| place.iter().fold(0f64, |s, p| s + f64::from(p[a])) / 4.0);
                for q in place.iter() {
                    let d = [0, 1, 2].map(|a| f64::from(q[a]) - mean[a]);
                    error += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) / 4.0;
                }
            }
            for (at, step) in self.shape.at.iter_mut().zip(&steps) {
                for a in 0..3 {
                    at[a] += step[a];
                }
            }
            last = steps;
            self.normals(p);
            lengths[i as usize % 10] = f64::from(far / n as f32);
            errors[i as usize % 10] = error / n as f64;
            let spread = |t: &[f64; 10]| {
                let mean = t.iter().fold(0.0, |s, v| s + v / 10.0);
                t.iter().fold(0.0, |s, v| s + (v - mean) * (v - mean))
            };
            let now = spread(&lengths) + 10.0 * spread(&errors);
            let measure = (before + now) / 2.0;
            before = now;
            if std::env::var("LX_D").is_ok() {
                eprintln!(
                    "  pass {i} {measure} {} {}",
                    lengths[i as usize % 10],
                    errors[i as usize % 10]
                );
            }
            if end.is_none()
                && ((i > until.least && 10_000.0 * measure < until.measure) || i > until.most)
            {
                end = Some(i + until.more);
            }
            if end == Some(i) {
                return Ok(i + 1);
            }
            i += 1;
        }
    }

    /// The voxels that the triangles go through, the surface moved by `h` along its normals.
    pub fn drawn(&self, h: f32) -> Bits {
        let mut bits = Bits::none(self.grid.size);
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
        for f in self.shape.mesh.faces() {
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
        }
        bits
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

pub fn mode() -> u32 {
    static V: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
        std::env::var("LX_K")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    });
    *V
}

/// A pass's displacement: the tangent's share in double precision, the bend's and the force's summed in single.
#[inline(always)]
pub fn displaced(t: V3, s: V3, q: f32, n: V3, f: f32) -> V3 {
    match mode() {
        90 => [0, 1, 2].map(|k| 0.8 * t[k] + (q * s[k] + f * n[k])),
        95 => [0, 1, 2]
            .map(|k| (f64::from(0.8f32) * f64::from(t[k]) + f64::from(q * s[k] + f * n[k])) as f32),
        96 => [0, 1, 2].map(|k| (0.8 * f64::from(t[k])) as f32 + (q * s[k] + f * n[k])),
        99 => [0, 1, 2].map(|k| (0.8 * f64::from(t[k]) + f64::from(f * n[k] + q * s[k])) as f32),
        _ => [0, 1, 2].map(|k| (0.8 * f64::from(t[k]) + f64::from(q * s[k] + f * n[k])) as f32),
    }
}
