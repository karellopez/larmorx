// SPDX-License-Identifier: Apache-2.0
//! The entropy images (`specs/mri_robust_register.md` §2.1): each voxel the entropy of the bytes around it,
//! the near ones weighing more, by which images of different contrasts can be registered.

use larmorx_core::defects::FS_1074;
use larmorx_core::math::{Libm, log};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::functions;
use super::images::kept_header;
use super::matrices::{IDENTITY, end, say, short, to_matrix};
use crate::regrid;
use crate::voxels::Reading;

/// The boxes whose entropy is taken.
#[derive(Clone, Copy, Debug)]
pub struct Boxes {
    pub radius: i32,
    /// Only what lies within the radius.
    pub ball: bool,
    /// The densities between the voxels instead of the voxels' own values.
    pub correction: bool,
}

/// Everything that a voxel's entropy is made of.
struct Around<'a> {
    bytes: &'a [u8],
    n: [usize; 3],
    radius: usize,
    flat: bool,
    correction: bool,
    /// The box's voxels by their distance in memory, with their weights.
    near: Vec<(isize, f64)>,
    libm: Libm,
}

/// `entropyImage(m, mask, radius, ball, correction)`.
pub fn image(
    p: &mut Process,
    m: &Mri,
    mask: Option<&mut Mri>,
    b: Boxes,
    threads: usize,
) -> Result<Mri, Stop> {
    let g = &m.geom;
    let r = b.radius;
    if b.correction && r > 1 {
        say(
            p,
            "WARNING: using correction mode with radius > 1 may take a very long time !",
        );
        say(
            p,
            "         Correction usually allows small radis (e.g. 1 in 3D).",
        );
    }
    let mut inside = None;
    if let Some(mask) = mask {
        let by = super::registration::between(p, mask, m)?;
        let mut on = p.mri_alloc_sequence(g.width, g.height, g.depth, mask.kind, 1)?;
        p.mri_copy_header(m, Some(&mut on))?;
        regrid::moved(
            p,
            mask,
            &mut on,
            Some(&to_matrix(&by)),
            sample_type::NEAREST,
            threads,
        )?;
        inside = Some(on);
    }
    let mut own = None;
    if m.kind != types::UCHAR {
        say(
            p,
            &format!(
                "  - changing data type from {} to 0 (noscale = 0)...",
                m.kind
            ),
        );
        let mut from = m.clone();
        own = p.mri_seq_change_type(&mut from, types::UCHAR, 0.0, 0.999, 0)?;
        if own.is_none() {
            say(p, "ERROR: MRISeqchangeType");
            return Err(Stop::Exit(1));
        }
    }
    let flat = g.depth == 1;
    let side = r.wrapping_mul(2).wrapping_add(1);
    let sigma = f64::from(side) / (4.0 * (2.0 * log(2.0)).sqrt());
    say(
        p,
        &format!(
            "  - compute Gaussian cube( size: {side} )  sigma: {}",
            short(sigma)
        ),
    );
    let count = if flat {
        i64::from(side) * i64::from(side)
    } else {
        i64::from(side).pow(3)
    };
    let mut to = p.mri_alloc_sequence(g.width, g.height, g.depth, types::FLOAT, 1)?;
    p.mri_copy_header(m, Some(&mut to))?;
    let reproduce = p.mode().reproduce();
    if r < 0 || count >= 1 << 31 {
        let zeros = reproduce && r < 0 && flat;
        // (the count as an `int`: below 0 no memory can be asked for, above it too little is)
        let aborts = reproduce && !zeros && (count as i32) < 0;
        let crashes = reproduce && !zeros && !aborts;
        p.note(
            &FS_1074,
            match (zeros, aborts) {
                (true, _) => "FreeSurfer's image of zeros",
                (_, true) => "FreeSurfer's abort",
                _ if crashes => "FreeSurfer's crash",
                _ => "an error",
            },
        );
        if aborts {
            p.put_err(b"terminate called after throwing an instance of 'std::bad_array_new_length'\n  what():  std::bad_array_new_length\n");
            return Err(Stop::Exit(134));
        }
        if crashes {
            return Err(Stop::Exit(139));
        }
        if !zeros {
            let what = format!(
                "MyMRI::entropyImage: the entropy radius {r} gives no box of voxels (FreeSurfer fails here)"
            );
            return Err(end(p, &what));
        }
    }
    let how = if b.correction { "with correction " } else { "" };
    let told = threads.max(1);
    say(
        p,
        &format!("  - compute entropy image now {how}(threads={told})... "),
    );
    if r < 0 {
        return Ok(to);
    }
    let from = own.as_ref().unwrap_or(m);
    let bytes = from.voxels.as_deref().unwrap_or_default();
    let n = [g.width, g.height, g.depth].map(|n| n as usize);
    let libm = functions();
    let radius = r as usize;
    let around = Around {
        bytes,
        n,
        radius,
        flat,
        correction: b.correction,
        near: weights(n, r, flat, b, sigma, &libm),
        libm,
    };
    let mask = match &inside {
        Some(m) => Some(Reading::of(p, m, 0)?),
        None => None,
    };
    // (the voxels too near the border have no box of their own; a correction reaches one further)
    let last = n.map(|n| (n as i64) - radius as i64 - 1 - i64::from(b.correction));
    let within = |v: usize, k: usize| v >= radius && v as i64 <= last[k];
    if let Some(voxels) = to.voxels.as_deref_mut() {
        let rows = voxels.par_chunks_mut(4 * n[0]).enumerate();
        crate::segmentation::parallel(threads, || {
            rows.for_each_init(Work::new, |work, (k, row)| {
                let (y, z) = (k % n[1], k / n[1]);
                if !within(y, 1) || !(flat || within(z, 2)) {
                    return;
                }
                for (x, to) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let at = k * n[0] + x;
                    let masked = mask.as_ref().is_some_and(|m| {
                        let v = m.at(at);
                        !(1.0..2_147_483_648.0).contains(&v)
                    });
                    if within(x, 0) && !masked {
                        *to = around.entropy(at, work).to_le_bytes();
                    }
                }
            });
        });
    }
    if b.correction {
        let mut by = IDENTITY;
        (0..3).for_each(|k| by[k][3] = 0.5);
        let mut moved = kept_like(p, &to)?;
        regrid::moved(
            p,
            &mut to,
            &mut moved,
            Some(&to_matrix(&by)),
            sample_type::CUBIC_BSPLINE,
            threads,
        )?;
        return Ok(moved);
    }
    Ok(to)
}

fn kept_like(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    let header = kept_header(p, m)?;
    let g = &m.geom;
    let mut to = p.mri_alloc_sequence(g.width, g.height, g.depth, m.kind, 1)?;
    p.mri_copy_header(&header, Some(&mut to))?;
    Ok(to)
}

/// The weights of a box's voxels, in the order their terms are summed.
fn weights(n: [usize; 3], r: i32, flat: bool, b: Boxes, sigma: f64, m: &Libm) -> Vec<(isize, f64)> {
    let square = 2.0 * sigma * sigma;
    let far = |v: i32| f64::from(v) * f64::from(v) / square;
    let deep = if flat { 0 } else { r };
    let mut all = Vec::new();
    let mut sum = 0f64;
    for z in -deep..=deep {
        for y in -r..=r {
            for x in -r..=r {
                let z_term = if flat { 0.0 } else { far(z) };
                let g = m.exp(-far(x) - far(y) - z_term);
                sum += g;
                let at = (z as isize * n[1] as isize + y as isize) * n[0] as isize + x as isize;
                let out = b.ball && z * z - r * r + y * y + x * x > 0;
                all.push((at, g, out));
            }
        }
    }
    all.into_iter()
        .filter(|(_, _, out)| !out)
        .map(|(at, g, _)| (at, g / sum))
        .collect()
}

/// The room of one thread.
struct Work {
    bins: [f64; 256],
    density: [f64; 256],
}

impl Work {
    fn new() -> Self {
        Work {
            bins: [0.0; 256],
            density: [0.0; 256],
        }
    }
}

impl Around<'_> {
    /// The entropy of the box around a voxel.
    fn entropy(&self, at: usize, work: &mut Work) -> f32 {
        debug_assert!(self.radius < self.n[0]);
        let Work { bins, density } = work;
        bins.fill(0.0);
        for &(far, weight) in &self.near {
            let k = at.wrapping_add_signed(far);
            if self.correction {
                self.densities(k, bins, density);
            } else {
                bins[usize::from(self.bytes[k])] += weight;
            }
        }
        let sum = bins.iter().fold(0.0, |a, b| a + b);
        let mut entropy = 0f64;
        for v in bins.iter().filter(|v| **v > 0.0) {
            let part = v / sum;
            entropy -= part * self.libm.log(part);
        }
        entropy as f32
    }

    /// The densities of the values between the eight voxels (four in a plane) from one on.
    fn densities(&self, k: usize, bins: &mut [f64; 256], t: &mut [f64; 256]) {
        let [w, h, _] = self.n;
        let (y, z) = (w, w * h);
        let v = |far: usize| self.bytes[k + far];
        if self.flat {
            return tetrahedron([v(0), v(1), v(y), v(1 + y)], bins, t);
        }
        let c = [
            v(0),
            v(1),
            v(y),
            v(z),
            v(1 + y),
            v(1 + z),
            v(y + z),
            v(1 + y + z),
        ];
        for i in [
            [0, 1, 2, 3],
            [4, 1, 2, 7],
            [6, 7, 2, 3],
            [5, 1, 7, 3],
            [7, 1, 2, 3],
        ] {
            tetrahedron(i.map(|i: usize| c[i]), bins, t);
        }
    }
}

/// The density of the values in a tetrahedron with these at its corners, added to a histogram.
fn tetrahedron(mut v: [u8; 4], bins: &mut [f64; 256], t: &mut [f64; 256]) {
    v.sort_unstable();
    let [i3, i2, i1, i0] = v;
    if i3 == i0 {
        bins[usize::from(i3)] += 1.0;
        return;
    }
    let [c, b, a] = [i2, i1, i0].map(|v| f64::from(v - i3));
    let [i0, i1, i2, i3] = [i0, i1, i2, i3].map(usize::from);
    let top = f64::from(3.0 / a as f32);
    t[i3..=i0].fill(0.0);
    // (the ends of a piece are looked at a quarter inside it, and count half)
    let mut piece = |from: usize, to: usize, of: &dyn Fn(f64) -> f64| {
        if from == to {
            return;
        }
        for (i, t) in t.iter_mut().enumerate().take(to + 1).skip(from) {
            let mut s = i as f64;
            if i == from {
                s += 0.25;
            }
            if i == to {
                s -= 0.25;
            }
            let v = of(s);
            *t = if i == from || i == to { v / 2.0 } else { v };
        }
    };
    let [n0, n1, n2, n3] = [i0, i1, i2, i3].map(|v| v as f64);
    piece(i3, i2, &|s| top * (s - n3) / b * (s - n3) / c);
    piece(i2, i1, &|s| {
        top * ((n1 - s) / (b - c) * ((s - n3) / b) + (n0 - s) / (a - c) * ((s - n2) / (b - c)))
    });
    piece(i1, i0, &|s| {
        top * ((n0 - s) / (a - c) * ((n0 - s) / (a - b)))
    });
    let sum = t[i3..=i0].iter().fold(0.0, |a, b| a + b);
    for (bin, t) in bins[i3..=i0].iter_mut().zip(&t[i3..=i0]) {
        *bin += t / sum;
    }
}
