// SPDX-License-Identifier: Apache-2.0
//! The expanded ventricles' own start (`-bigventricles -align` with a linear transform; `specs/mri_ca_label.md`
//! §5.18): a lateral ventricle's core is grown over what is as dark as it, the atlas's ventricle is laid on that
//! shape by their distances (Powell's method), then on the image by the nine-parameter candidates.
//!
//! **What is this program's own.** Each voxel's part of a cost is made on every thread and added in the voxels'
//! order; a candidate of the search is given up as soon as its sum is above the best one's.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use larmorx_core::defects::FS_1804;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::em::affine::single;
use crate::em::align::Shared;
use crate::em::cli::Rows;
use crate::em::program::file_name;
use crate::em::search::{Candidates, Ranges, halved};
use crate::image::Image;
use crate::mgh::Place;

/// A round of Powell's method is repeated while it gains this share of the cost.
const TOLERANCE: f32 = 1e-5;
/// How many of the 343 voxels around one the ventricle must hold, and may be brighter than its core.
const HELD: u32 = 49;
const BRIGHT: u32 = 2;

/// Where the volumes go that FreeSurfer leaves in the folder of the run, and their header.
#[derive(Clone, Copy)]
pub struct Shapes<'a> {
    pub like: &'a Mri,
    pub place: &'a Place,
    pub command: Option<&'a [u8]>,
    /// The second renormalisation starts from the same two shapes as the first.
    pub laid: &'a Mutex<Vec<Laid>>,
}

/// One ventricle laid on the other by their distances: the voxels of the two, the transform found, what the
/// minimiser told.
pub struct Laid {
    shapes: [Vec<usize>; 2],
    from: Rows,
    transform: Rows,
    told: Vec<u8>,
}

/// The voxels of `s` at or above 1, `times` times without those that have another beside them (of the 27).
fn core(s: &[f32], dims: [usize; 3], times: usize) -> Vec<bool> {
    let mut is: Vec<bool> = s.par_iter().map(|&v| v >= 1.0).collect();
    for _ in 0..times {
        is = (0..is.len())
            .into_par_iter()
            .with_min_len(4096)
            .map(|o| is[o] && super::gibbs::around(dims, o).all(|q| is[q]))
            .collect();
    }
    is
}

fn at(o: usize, [w, h, _]: [usize; 3]) -> [usize; 3] {
    [o % w, o / w % h, o / (w * h)]
}

/// The core `v` grown in rounds into what is not brighter, towards larger x for the left ventricle.
fn grow(v: &mut [bool], image: &Image, left: bool) {
    let dims = image.dims;
    let [w, h, _] = dims;
    let brightest = (v.iter().zip(&image.data))
        .filter(|(is, _)| **is)
        .fold(f32::NEG_INFINITY, |a, (_, &i)| a.max(i));
    let Some(first) = v.iter().position(|&is| is) else {
        return;
    };
    let (mut lo, mut hi) = (at(first, dims), at(first, dims));
    for (o, _) in v.iter().enumerate().filter(|(_, is)| **is) {
        let q = at(o, dims);
        lo = [0, 1, 2].map(|a| lo[a].min(q[a]));
        hi = [0, 1, 2].map(|a| hi[a].max(q[a]));
    }
    let mut before = 0;
    loop {
        let from = [0, 1, 2].map(|a| lo[a].saturating_sub(usize::from(a > 0 || !left)));
        let to = [0, 1, 2].map(|a| (hi[a] + usize::from(a > 0 || left)).min(dims[a] - 1));
        let joins: Vec<usize> = (from[2]..=to[2])
            .into_par_iter()
            .flat_map_iter(|z| {
                let is = &*v;
                (from[1]..=to[1]).flat_map(move |y| {
                    (from[0]..=to[0]).filter_map(move |x| {
                        let o = (z * h + y) * w + x;
                        if is[o] {
                            return None;
                        }
                        let near = |a: usize, c: usize| {
                            (0..7usize).map(move |k| (c + k).saturating_sub(3).min(dims[a] - 1))
                        };
                        let (mut held, mut bright) = (0, 0);
                        for zz in near(2, z) {
                            for yy in near(1, y) {
                                for xx in near(0, x) {
                                    let q = (zz * h + yy) * w + xx;
                                    held += u32::from(is[q]);
                                    bright += u32::from(image.data[q] > brightest);
                                }
                            }
                        }
                        (held >= HELD && bright <= BRIGHT).then_some(o)
                    })
                })
            })
            .collect();
        for &o in &joins {
            v[o] = true;
            let q = at(o, dims);
            lo = [0, 1, 2].map(|a| lo[a].min(q[a]));
            hi = [0, 1, 2].map(|a| hi[a].max(q[a]));
        }
        if joins.is_empty() || joins.len() < before {
            break;
        }
        before = joins.len();
    }
}

/// The twelve numbers of Powell's method (from place 1) as a transform: the shifts, then the three rows.
fn transform(x: &[f32]) -> Rows {
    let row = |r: usize| [x[4 + 3 * r], x[5 + 3 * r], x[6 + 3 * r], x[1 + r]];
    [row(0), row(1), row(2), [0.0, 0.0, 0.0, 1.0]]
}

/// How many voxels are worked on side by side, and in one piece.
const LANES: usize = 16;
const PIECE: usize = 256;

/// Voxels and what is held against a volume there.
struct Points {
    at: [Vec<f32>; 3],
    own: Vec<f32>,
}

impl Points {
    fn new(voxels: &[usize], dims: [usize; 3], own: impl Fn(usize) -> f32) -> Points {
        let coordinate = |a: usize| voxels.iter().map(|&o| at(o, dims)[a] as f32).collect();
        Points {
            at: [0, 1, 2].map(coordinate),
            own: voxels.iter().map(|&o| own(o)).collect(),
        }
    }

    fn len(&self) -> usize {
        self.own.len()
    }

    /// The voxels from `first` on, a piece of them.
    fn squares(&self, first: usize, m: &Rows, volume: &[f32], dims: [usize; 3]) -> [f64; PIECE] {
        let last = (first + PIECE).min(self.len());
        wide::run(Squares {
            at: [0, 1, 2].map(|a| &self.at[a][first..last]),
            own: &self.own[first..last],
            m,
            volume,
            dims,
        })
    }
}

/// The squared differences between voxels' own values and a volume sampled where `m` puts them (between its
/// voxels, the point held inside the volume): places in single precision, all else in double.
struct Squares<'a> {
    at: [&'a [f32]; 3],
    own: &'a [f32],
    m: &'a Rows,
    volume: &'a [f32],
    dims: [usize; 3],
}

impl Kernel for Squares<'_> {
    type Out = [f64; PIECE];

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [f64; PIECE] {
        let mut out = [0f64; PIECE];
        let step = [1, self.dims[0], self.dims[0] * self.dims[1]];
        for (first, out) in out.as_chunks_mut::<LANES>().0.iter_mut().enumerate() {
            let first = first * LANES;
            if first >= self.own.len() {
                break;
            }
            let lanes = |v: &[f32]| {
                let mut l = [0f32; LANES];
                let n = LANES.min(v.len() - first);
                l[..n].copy_from_slice(&v[first..first + n]);
                l
            };
            let (x, y, z) = (lanes(self.at[0]), lanes(self.at[1]), lanes(self.at[2]));
            let own = lanes(self.own);
            let mut near = [[[0f64; LANES]; 2]; 3];
            let mut place = [[[0usize; LANES]; 2]; 3];
            for a in 0..3 {
                let (r, most) = (self.m[a], (self.dims[a] - 1) as i32);
                for k in 0..LANES {
                    let q = r[0] * x[k] + r[1] * y[k] + r[2] * z[k] + r[3];
                    let q = q.clamp(0.0, most as f32);
                    let lo = q as i32;
                    let part = f64::from(q) - f64::from(lo);
                    near[a][0][k] = 1.0 - part;
                    near[a][1][k] = part;
                    place[a][0][k] = lo as usize * step[a];
                    place[a][1][k] = (lo + 1).min(most) as usize * step[a];
                }
            }
            let mut sum = [0f64; LANES];
            for i in 0..2 {
                for j in 0..2 {
                    for n in 0..2 {
                        let mut v = [0f32; LANES];
                        for k in 0..LANES {
                            v[k] = self.volume[place[0][i][k] + place[1][j][k] + place[2][n][k]];
                        }
                        for k in 0..LANES {
                            let weight = near[0][i][k] * near[1][j][k] * near[2][n][k];
                            sum[k] += weight * f64::from(v[k]);
                        }
                    }
                }
            }
            for k in 0..LANES {
                let d = f64::from(own[k]) - sum[k];
                out[k] = d * d;
            }
        }
        for v in out.iter_mut().skip(self.own.len()) {
            *v = 0.0;
        }
        out
    }
}

/// The squared differences of all of `points`, in their order.
fn all_squares(points: &Points, m: &Rows, volume: &[f32], dims: [usize; 3], out: &mut [f64]) {
    out.par_chunks_mut(16 * PIECE)
        .enumerate()
        .for_each(|(i, out)| {
            for (k, out) in out.chunks_mut(PIECE).enumerate() {
                let squares = points.squares((16 * i + k) * PIECE, m, volume, dims);
                let n = out.len();
                out.copy_from_slice(&squares[..n]);
            }
        });
}

impl Shapes<'_> {
    /// A volume of `is` (1 where it holds) with the image's header.
    fn volume(&self, p: &mut Process, is: &[bool]) -> Result<Mri, Stop> {
        let g = &self.like.geom;
        let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, types::UCHAR, 1)?;
        p.mri_copy_header(self.like, Some(&mut m))?;
        m.nframes = 1;
        m.voxels = Some(is.iter().map(|&b| u8::from(b)).collect());
        Ok(m)
    }

    /// The signed distances from `is`, both volumes written.
    fn distances(
        &self,
        p: &mut Process,
        is: &[bool],
        [shape, far]: [&str; 2],
    ) -> Result<Vec<f32>, Stop> {
        let mut m = self.volume(p, is)?;
        let width = m.geom.width as f32;
        let VolOut::New(mut d) = p.mri_distance_transform(&mut m, Dst::New, 1, width, 1, None)?
        else {
            return Ok(vec![0.0; is.len()]);
        };
        if let Some(line) = self.command {
            p.mri_add_command_line(&mut m, line);
            p.mri_add_command_line(&mut d, line);
        }
        p.mri_write(&mut m, &file_name(shape.as_bytes(), self.place), 0)?;
        p.mri_write(&mut d, &file_name(far.as_bytes(), self.place), 0)?;
        Ok(d.voxels
            .unwrap_or_default()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&b| f32::from_le_bytes(b))
            .collect())
    }

    /// The start of the lateral ventricle `label`, whose voxels under the atlas are `s`, from the transform
    /// `m` (an image's voxels to themselves): §5.18.
    pub fn start(
        &self,
        p: &mut Process,
        label: u16,
        s: &[f32],
        image: &Image,
        m: &Rows,
    ) -> Result<Rows, Stop> {
        let dims = image.dims;
        p.put_out(b"Handling expanded ventricles... (gca::initialize_ventricle_alignment)\n");
        let g = core(s, dims, 2);
        let mut v = core(s, dims, 1);
        grow(&mut v, image, label == 4);
        let far_g = self.distances(p, &g, ["gv.mgz", "gvd.mgz"])?;
        let far_v = self.distances(p, &v, ["v.mgz", "vd.mgz"])?;
        p.note(
            &FS_1804,
            "-bigventricles: the distance inside the atlas's own ventricle counts",
        );
        let own = f32::from(u8::from(!p.mode().reproduce()));
        let of = |is: &[bool]| -> Vec<usize> { (0..is.len()).filter(|&o| is[o]).collect() };
        let (g, v) = (of(&g), of(&v));
        let shapes = [g, v];
        let mut laid = self.laid.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = laid.iter().find(|l| l.shapes == shapes && l.from == *m) {
            p.put_out(&l.told);
            return Ok(self.on_the_image(p, s, image, l.transform));
        }
        let told = Shared::default();
        let mut inner = Process::new(
            p.env.clone(),
            p.mode(),
            Box::new(told.clone()),
            Box::new(std::io::sink()),
        );
        let transform = lay(&mut inner, &shapes, [&far_g, &far_v], own, dims, m)?;
        inner.flush();
        let told = told.take();
        p.put_out(&told);
        laid.push(Laid {
            shapes,
            from: *m,
            transform,
            told,
        });
        Ok(self.on_the_image(p, s, image, transform))
    }

    /// The transform `m` made better on the image: a coarse search, then a finer one.
    fn on_the_image(&self, p: &mut Process, s: &[f32], image: &Image, mut m: Rows) -> Rows {
        let wide = |by: f64| (-by, by);
        for (angle, scale, shift, scale_steps, times) in [
            (20.0, (0.75, 1.5), 10.0, 4, 4),
            (5.0, (0.8, 1.2), 5.0, 3, 3),
        ] {
            let ranges = Ranges {
                scale,
                angle: wide(f64::from(angle as f32).to_radians()),
                shift: wide(shift),
                scale_steps,
                angle_steps: 3,
                shift_steps: 3,
            };
            m = search(p, s, image, &m, ranges, times);
        }
        m
    }
}

/// The atlas's ventricle (`shapes[0]`, `far[0]` the distances from it) laid on the image's by Powell's method,
/// from the transform `m`. `own`: what the distances inside the atlas's own count (FS-1804).
fn lay(
    p: &mut Process,
    shapes: &[Vec<usize>; 2],
    [far_g, far_v]: [&[f32]; 2],
    own: f32,
    dims: [usize; 3],
    m: &Rows,
) -> Result<Rows, Stop> {
    let g = Points::new(&shapes[0], dims, |o| own * far_g[o]);
    let v = Points::new(&shapes[1], dims, |o| far_v[o]);
    let count = (g.len() + v.len()) as f64;
    let mut parts = vec![0f64; g.len() + v.len()];
    let mut cost = |x: &[f32]| -> f32 {
        let m = transform(x);
        let Some(back) = single::inverse(&m) else {
            return f32::MAX;
        };
        let (of_g, of_v) = parts.split_at_mut(g.len());
        all_squares(&g, &m, far_v, dims, of_g);
        all_squares(&v, &back, far_g, dims, of_v);
        (parts.iter().sum::<f64>() / count).sqrt() as f32
    };
    let mut x = [0f32; 13];
    for r in 0..3 {
        x[1 + r] = m[r][3];
        x[4 + 3 * r..7 + 3 * r].copy_from_slice(&m[r][..3]);
    }
    let mut round = |p: &mut Process, value: &mut f32| {
        let mut directions = vec![0f32; 144];
        for k in 0..12 {
            directions[13 * k] = 1.0;
        }
        let (all, mut steps) = (Some(&mut directions[..]), 0);
        let mut cost = |x: &[f32]| cost(x);
        p.open_powell(
            &mut x, all, 12, TOLERANCE, &mut steps, value, &mut cost, None,
        )
    };
    let mut value = 0f32;
    round(p, &mut value)?;
    loop {
        let old = value;
        round(p, &mut value)?;
        if (old - value) / old < TOLERANCE || value.is_nan() {
            break;
        }
    }
    Ok(transform(&x))
}

/// How far the image under a moved ventricle is from it.
struct Cost<'a> {
    points: Points,
    image: &'a Image,
    count: f64,
}

impl Cost<'_> {
    /// The sum of the squared differences under `m`; `None` as soon as it is above `most`.
    fn sum(&self, m: &Rows, most: &AtomicU64) -> Option<f64> {
        let mut sum = 0f64;
        for first in (0..self.points.len()).step_by(PIECE) {
            let squares = (self.points).squares(first, m, &self.image.data, self.image.dims);
            for v in squares.iter().take(self.points.len() - first) {
                sum += v;
            }
            if sum > f64::from_bits(most.load(Ordering::Relaxed)) {
                return None;
            }
        }
        Some(sum)
    }
}

/// The nine-parameter candidates about the ventricle's centre, each scan's best taken while it is better, the
/// ranges halved `times` times.
fn search(
    p: &mut Process,
    s: &[f32],
    image: &Image,
    from: &Rows,
    mut r: Ranges,
    times: usize,
) -> Rows {
    let dims = image.dims;
    let voxels: Vec<usize> = (0..s.len()).filter(|&o| s[o] >= 1.0).collect();
    let bright = image.data.par_iter().filter(|&&v| v >= 1.0).count();
    let (mut weight, mut centre) = (0f64, [0f64; 3]);
    for (o, &v) in s.iter().enumerate().filter(|(_, v)| **v != 0.0) {
        weight += f64::from(v);
        for (c, q) in centre.iter_mut().zip(at(o, dims)) {
            *c += f64::from(v) * q as f64;
        }
    }
    let origin = centre.map(|c| c / weight);
    let cost = Cost {
        count: (voxels.len() + bright) as f64,
        points: Points::new(&voxels, dims, |o| s[o]),
        image,
    };
    let of_sum = |sum: f64| (sum / cost.count).sqrt();
    let mut m = *from;
    let most = AtomicU64::new(f64::INFINITY.to_bits());
    let mut best = cost.sum(&m, &most).map_or(f64::INFINITY, of_sum);
    let mut reduced = 0;
    loop {
        let c = Candidates::new(&r, origin);
        // (a sum a little above the best one's can still round to its cost)
        let limit = |b: f64| (b * b * cost.count * (1.0 + 1e-9)).to_bits();
        let most = AtomicU64::new(limit(best));
        let found = (0..c.len())
            .into_par_iter()
            .with_max_len(16)
            .filter_map(|o| {
                let v = of_sum(cost.sum(&c.transform(o, &m), &most)?);
                if v < best {
                    most.fetch_min(limit(v), Ordering::Relaxed);
                }
                (v < best).then_some((v, o))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        if let Some((v, o)) = found {
            (best, m) = (v, c.transform(o, &m));
            continue;
        }
        if reduced == times {
            p.put_out(b"terminating search\n");
            return m;
        }
        reduced += 1;
        p.put_out(format!("no new mimimum found, reduction {reduced} of {times}\n").as_bytes());
        r.angle = halved(r.angle);
        r.shift = halved(r.shift);
        let (lo, hi) = halved(r.scale);
        r.scale = (
            if lo < 1.0 { lo } else { r.scale.0 },
            if hi > 1.0 { hi } else { r.scale.1 },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;
    use sha2::{Digest, Sha256};

    const N: usize = 10;

    /// A dark box in tissue, and the atlas's ventricle, smaller and beside it: what was told and the transform.
    fn once(threads: usize, mode: UpstreamDefects) -> String {
        let dims = [N; 3];
        let inside = |o: usize, lo: [usize; 3], hi: [usize; 3]| {
            let q = at(o, dims);
            (0..3).all(|a| lo[a] <= q[a] && q[a] < hi[a])
        };
        let count = N * N * N;
        let data = (0..count)
            .map(|o| {
                let noise = (o * 7 + o / 5) % 9;
                let dark = inside(o, [2, 3, 2], [7, 8, 8]);
                (if dark { 20 + noise } else { 90 + noise }) as f32
            })
            .collect();
        let s: Vec<f32> = (0..count)
            .map(|o| {
                if inside(o, [2, 2, 3], [7, 7, 8]) {
                    24.0
                } else {
                    0.0
                }
            })
            .collect();
        let image = Image::new(dims, [1.0; 3], data);
        let folder = std::env::temp_dir().join(format!(
            "larmorx-ventricles-{}-{threads}-{}",
            std::process::id(),
            mode.reproduce()
        ));
        std::fs::create_dir_all(&folder).expect("a folder");
        let told = Shared::default();
        let mut p = Process::new(
            Environment::default(),
            mode,
            Box::new(told.clone()),
            Box::new(std::io::sink()),
        );
        let n = N as i32;
        let like = (p.mri_alloc_sequence(n, n, n, types::UCHAR, 1)).expect("a volume");
        let (place, laid) = (Place(Some(folder.clone())), Mutex::default());
        let shapes = Shapes {
            like: &like,
            place: &place,
            command: None,
            laid: &laid,
        };
        let m = larmorx_core::parallel::with_threads(threads, || {
            let g = core(&s, dims, 2);
            let mut v = core(&s, dims, 1);
            grow(&mut v, &image, true);
            let far_g = (shapes.distances(&mut p, &g, ["gv.mgz", "gvd.mgz"])).expect("distances");
            let far_v = (shapes.distances(&mut p, &v, ["v.mgz", "vd.mgz"])).expect("distances");
            let of = |is: &[bool]| -> Vec<usize> { (0..is.len()).filter(|&o| is[o]).collect() };
            let own = f32::from(u8::from(!mode.reproduce()));
            let both = [of(&g), of(&v)];
            let m = lay(
                &mut p,
                &both,
                [&far_g, &far_v],
                own,
                dims,
                &single::IDENTITY,
            );
            // (the program's own ranges hold eight times as many transforms)
            let ranges = Ranges {
                scale: (0.8, 1.2),
                angle: (-0.2, 0.2),
                shift: (-2.0, 2.0),
                scale_steps: 2,
                angle_steps: 3,
                shift_steps: 3,
            };
            search(&mut p, &s, &image, &m.expect("a transform"), ranges, 1)
        })
        .expect("threads");
        p.flush();
        assert!(folder.join("vd.mgz").is_file());
        let _ = std::fs::remove_dir_all(&folder);
        let mut h = Sha256::new();
        h.update(told.take());
        for v in m.iter().flatten() {
            h.update(v.to_bits().to_le_bytes());
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn the_start_is_the_same_everywhere() {
        let want = [
            "f54d78fdbebe9a1aa411bdbc9b730a4286f7caba60c8476e84e5fba5b84f201b",
            "5cb1cbdb70521b47a74c9f7cdd06c75f3998061966a587f76e72094b0efa998f",
        ];
        for (mode, want) in [UpstreamDefects::Fix, UpstreamDefects::Reproduce]
            .into_iter()
            .zip(want)
        {
            for threads in [1, 3] {
                assert_eq!(once(threads, mode), want, "{threads} threads, {mode:?}");
            }
        }
    }
}
