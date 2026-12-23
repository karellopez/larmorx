// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A map on the sphere ([`MrisP`], [`crate::mrisp`]) sampled in a direction: `MRISPfunctionVal`,
//! from FreeSurfer 8.2.0's `utils/mrisp.cpp` (1261-1394: `MRISPfunctionVal_radiusR`,
//! `MRISPfunctionValTraceable` without its trace; relay 2 of track G, for `mri_watershed`).
//!
//! Unlike `MRISfromParameterization` it takes a position instead of a surface's vertex, its
//! azimuth from `fastApproxAtan2f`, and a column folded back past a pole moves its rows by half a
//! turn. The arithmetic is the official build's (`-O3`, SSE2: every `float` step rounded to
//! `float`; `atan2f` and `sqrtf`, the object code's symbols), the operations plain: a map and a
//! position of finite numbers make no NaN.
//!
//! A frame or a pixel the image does not have is 0 here, without a notice: a caller that takes
//! the same frames through [`crate::mrisp::from_parameterization`] gets FS-1614 to FS-1616 there
//! (`mri_watershed` does, after its alignment).

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::utils::fast_approx_atan2f_value;
use larmorx_freesurfer_io::image::Image;

use crate::mrisp::MrisP;

const PI: f64 = std::f64::consts::PI;

/// `*IMAGEFseq_pix(ip, u, v, fno)`; 0 where the image holds none.
#[inline]
fn pixel(ip: &Image, u: i32, v: i32, fno: i32) -> f32 {
    if u < 0 || v < 0 || fno < 0 || u >= ip.ocols || v >= ip.orows {
        return 0.0;
    }
    let o = (fno as usize * ip.orows as usize + v as usize) * ip.ocols as usize + u as usize;
    ip.image
        .as_ref()
        .and_then(|b| b.get(4 * o..4 * o + 4))
        .map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// `MRISPfunctionVal(mrisp, desired_radius, x, y, z, fno)`: the value of frame `fno` in the
/// direction of `(x, y, z)`, first projected onto the sphere of the desired radius when its
/// distance differs from it by `FLT_EPSILON` or more; the azimuth is `fastApproxAtan2f(y, x)`
/// (`use_atan2f`: its choice, [`larmorx_freesurfer_core::utils::fast_approx_atan2f_choice`], made
/// by the caller, so a loop can run on several threads); past the poles the row moves half a turn.
/// With whether FS-06's notice is due.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn function_val(
    sp: &MrisP,
    libm: &Libm,
    use_atan2f: bool,
    desired_radius: f32,
    mut x: f32,
    mut y: f32,
    mut z: f32,
    fno: i32,
) -> (f64, bool) {
    let ip = &sp.ip;
    let mut r = f64::from((x * x + y * y + z * z).sqrt());
    if (r - f64::from(desired_radius)).abs() >= f64::from(f32::EPSILON) {
        r = f64::from(desired_radius);
        let r2 = r * r;
        let r4 = r2 * r2;
        let r6 = r2 * r4;
        let (x2, y2, z2) = (f64::from(x * x), f64::from(y * y), f64::from(z * z));
        let f = x2 / r6 + y2 / r6 + z2 / r6;
        let g = 2.0 * (x2 / r4 + y2 / r4 + z2 / r4);
        let h = x2 / r2 + y2 / r2 + z2 / r2 - 1.0;
        let d = (-g + f64::from((g * g - 4.0 * f * h).sqrt() as f32)) / (2.0 * f);
        x = (f64::from(x) + d * f64::from(x) / r2) as f32;
        y = (f64::from(y) + d * f64::from(y) / r2) as f32;
        z = (f64::from(z) + d * f64::from(z) / r2) as f32;
    }
    let r = r as f32;
    let mut d = r * r - z * z;
    if f64::from(d) < 0.0 {
        d = 0.0;
    }
    let phi = libm.atan2f(d.sqrt(), z);
    let (base, note) = fast_approx_atan2f_value(use_atan2f, y, x);
    let mut theta = base;
    while theta < 0.0 {
        theta = (f64::from(theta) + 2.0 * PI) as f32;
    }
    while f64::from(theta) >= 2.0 * PI {
        theta = (f64::from(theta) - 2.0 * PI) as f32;
    }
    let uf = (f64::from(ip.cols as f32 * phi) / PI) as f32;
    let vf = (f64::from(ip.rows as f32 * theta) / (2.0 * PI)) as f32;
    let (u0, u1) = (uf.floor() as i32, uf.ceil() as i32);
    let (v0, v1) = (vf.floor() as i32, vf.ceil() as i32);
    let (du, dv) = (uf - u0 as f32, vf - v0 as f32);
    // the column, and whether it was folded back past a pole
    let fold = |u: i32| {
        if u < 0 {
            (u.wrapping_neg(), true)
        } else if u >= ip.cols {
            (ip.cols - (u - ip.cols + 1), true)
        } else {
            (u, false)
        }
    };
    let row = |v: i32, folded: bool| {
        let mut w = if v < 0 { v + ip.rows } else { v };
        if w >= ip.rows {
            w -= ip.rows;
        }
        if folded {
            w += ip.rows / 2;
        }
        while w >= ip.rows && ip.rows > 0 {
            w -= ip.rows;
        }
        w
    };
    let at = |(u, folded): (i32, bool), v: i32| pixel(ip, u, row(v, folded), fno);
    let (c0, c1) = (fold(u0), fold(u1));
    let val = du * dv * at(c1, v1)
        + (1.0 - du) * dv * at(c0, v1)
        + (1.0 - du) * (1.0 - dv) * at(c0, v0)
        + du * (1.0 - dv) * at(c1, v0);
    (f64::from(val), note)
}
