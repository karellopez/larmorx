// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The spherical parameterizations (`MRI_SP`; relay 2 of track G, taken early from fs.surf's
//! queue item 3.4-01 for `mri_watershed`), from FreeSurfer 8.2.0's `utils/mrisp.cpp`: `MRISPread`
//! (2126-2172), `MRISfromParameterization` (755-816, with `makeCenteredSphere` and
//! `resetCenteredSphere`, 61-85), `MRISPfunctionVal` (1261-1394: `MRISPfunctionVal_radiusR`,
//! `MRISPfunctionValTraceable` without its trace).
//!
//! A parameterization is a stack of float images over the sphere: the column (`u`) the polar
//! angle `phi` from the +z axis in `[0, pi]`, the row (`v`) the azimuth `theta` in `[0, 2 pi)`
//! (`include/mrisurf.h`: `PHI_DIM` is the columns, `THETA_DIM` the rows). A value is bilinear
//! between the four pixels around `u = columns phi / pi`, `v = rows theta / (2 pi)`: past the
//! last column the column folds back; a row past the last wraps.
//!
//! The arithmetic is the official build's (`-O3`, SSE2: every `float` step rounded to `float`;
//! `atan2f` and `sqrtf`, the object code's symbols), the operations plain: a template and a
//! sphere of finite numbers make no NaN.

use std::io::Write;
use std::path::Path;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::utils::fast_approx_atan2f_value;
use larmorx_freesurfer_io::identify::{MRI_MGH_FILE, NII_FILE, mri_identify};
use larmorx_freesurfer_io::imageio::{Read, image_read};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;

use crate::aaa::SurfGlobals;
use crate::coords::{self, Io};
use crate::metric;
use crate::mris::Mris;
use crate::props8;

/// `DEFAULT_UDIM`.
pub const DEFAULT_UDIM: i32 = 256;

const PI: f64 = std::f64::consts::PI;

/// `MRI_SP`: the images' floats (`*IMAGEFseq_pix(Ip, u, v, frame)` at `(frame rows + v) cols +
/// u`), their dimensions and the scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mrisp {
    pub pix: Vec<f32>,
    /// `Ip->cols`: `U_DIM`, `PHI_DIM`.
    pub cols: i32,
    /// `Ip->rows`: `V_DIM`, `THETA_DIM`.
    pub rows: i32,
    pub nframes: i32,
    pub scale: f32,
}

impl Mrisp {
    /// `*IMAGEFseq_pix(Ip, u, v, fno)`; 0 for a pixel the images do not have (a point that is not
    /// a number: FreeSurfer reads memory it does not own).
    #[inline]
    fn at(&self, u: i32, v: i32, fno: i32) -> f32 {
        if u < 0 || v < 0 || fno < 0 || u >= self.cols || v >= self.rows {
            return 0.0;
        }
        let o = (fno as usize * self.rows as usize + v as usize) * self.cols as usize + u as usize;
        self.pix.get(o).copied().unwrap_or(0.0)
    }
}

/// `MRISPread(fname)`: an MGH or NIfTI volume (`reading MRISP from mgh file`: its slices the
/// frames, its rows the azimuths; a value that is not finite is 0; the scale its columns over
/// 256), any other name an image file (`ImageRead`, every page; a float image, the scale 0).
/// `None` after its message (`MRISPread(<file>): could not read MGH file`, `MRISPread(<file>):
/// could not open file`).
pub fn read(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    fname: &str,
) -> Result<Option<Mrisp>, Fatal> {
    let ty = mri_identify(g, dir, env, out, err, fname)?;
    if ty == MRI_MGH_FILE || ty == NII_FILE {
        let _ = writeln!(out, "reading MRISP from mgh file");
        let Some(mri) = mri_read_volume(g, out, err, env, dir, fname)? else {
            let m = format!("MRISPread({fname}): could not read MGH file");
            log::error_printf(g, err, ERROR_NOFILE, &m);
            return Ok(None);
        };
        let (cols, rows, nframes) = (mri.vg.width, mri.vg.height, mri.vg.depth);
        let mut pix = Vec::with_capacity(cols as usize * rows as usize * nframes as usize);
        for f in 0..nframes {
            for r in 0..rows {
                for c in 0..cols {
                    let v = mri_get_vox_val(g, err, &mri, c, r, f, 0, 0)?;
                    pix.push(if v.is_finite() { v } else { 0.0 });
                }
            }
        }
        return Ok(Some(Mrisp {
            pix,
            cols,
            rows,
            nframes,
            scale: cols as f32 / DEFAULT_UDIM as f32,
        }));
    }
    let im = match image_read(g, out, err, env, dir, fname, 0, -1)? {
        Read::Image(im) if im.image.is_some() => im,
        _ => {
            let m = format!("MRISPread({fname}): could not open file");
            log::error_printf(g, err, ERROR_NOFILE, &m);
            return Ok(None);
        }
    };
    let bytes = im.image.as_deref().unwrap_or(&[]);
    let (words, _) = bytes.as_chunks::<4>();
    let pix = words.iter().map(|b| f32::from_le_bytes(*b)).collect();
    Ok(Some(Mrisp {
        pix,
        cols: im.ocols,
        rows: im.orows,
        nframes: im.num_frame,
        scale: 0.0,
    }))
}

/// The folded columns, the wrapped rows and the weights of a point: `(u0, u1, v0, v1, du, dv)`,
/// and whether each column was folded.
#[inline]
fn cell(sp: &Mrisp, phi: f32, theta: f32) -> ([i32; 4], [bool; 2], f32, f32) {
    let uf = (f64::from(sp.cols as f32 * phi) / PI) as f32;
    let vf = (f64::from(sp.rows as f32 * theta) / (2.0 * PI)) as f32;
    let (mut u0, mut u1) = (uf.floor() as i32, uf.ceil() as i32);
    let (mut v0, mut v1) = (vf.floor() as i32, vf.ceil() as i32);
    let (du, dv) = (uf - u0 as f32, vf - v0 as f32);
    let fold = |u: &mut i32| {
        if *u < 0 {
            *u = u.wrapping_neg();
            true
        } else if *u >= sp.cols {
            *u = sp.cols - (*u - sp.cols + 1);
            true
        } else {
            false
        }
    };
    let folded = [fold(&mut u0), fold(&mut u1)];
    for v in [&mut v0, &mut v1] {
        if *v < 0 {
            *v += sp.rows;
        }
        if *v >= sp.rows {
            *v -= sp.rows;
        }
    }
    ([u0, u1, v0, v1], folded, du, dv)
}

/// `makeCenteredSphere(surf)`'s copy, when the surface's box is not centred: a warning and the
/// surface moved so that it is (`None`: the surface itself serves).
fn centered(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
) -> Result<Option<Mris>, Fatal> {
    coords::compute_surface_dimensions(mris);
    let d = (mris.xctr * mris.xctr + mris.yctr * mris.yctr + mris.zctr * mris.zctr).sqrt();
    if f64::from(d) <= 0.1 || d.is_nan() {
        return Ok(None);
    }
    let m = format!(
        "Sphere is not centered (distance = {}). Moving center to origin - this might be unstable.",
        larmorx_core::cfmt::g(f64::from(d), 6)
    );
    log::warning(io.err, &m);
    let mut c = props8::clone(g, sg, io, mris)?;
    coords::move_origin(&mut c, 0.0, 0.0, 0.0);
    Ok(Some(c))
}

/// The values `MRISfromParameterization(mrisp, mris, fno)` gives a surface's vertices: frame
/// `fno` at each vertex's direction (`theta = atan2f(y / r, x / r)` in `[0, 2 pi)`, `phi =
/// atan2f(sqrtf(max(r r - z z, 0)), z)`, `r` the surface's average radius); a sphere whose
/// bounding box is more than 0.1 mm off the origin is read through a centred copy, with a
/// warning.
pub fn values(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    sp: &Mrisp,
    mris: &mut Mris,
    fno: i32,
) -> Result<Vec<f32>, Fatal> {
    let copy = centered(g, sg, io, mris)?;
    let from = copy.as_ref().unwrap_or(mris);
    let libm = Libm::quiet(g.mode());
    let r = metric::average_radius(from) as f32;
    let n = usize::try_from(from.nvertices).unwrap_or(0);
    Ok((0..n)
        .map(|vno| {
            let v = from.vertex(vno);
            let mut theta = libm.atan2f(v.y / r, v.x / r);
            if theta < 0.0 {
                theta = (2.0 * PI + f64::from(theta)) as f32;
            }
            let mut d = r * r - v.z * v.z;
            if d < 0.0 {
                d = 0.0;
            }
            let phi = libm.atan2f(d.sqrt(), v.z);
            let ([u0, u1, v0, v1], _, du, dv) = cell(sp, phi, theta);
            du * dv * sp.at(u1, v1, fno)
                + (1.0 - du) * dv * sp.at(u0, v1, fno)
                + (1.0 - du) * (1.0 - dv) * sp.at(u0, v0, fno)
                + du * (1.0 - dv) * sp.at(u1, v0, fno)
        })
        .collect())
}

/// `MRISfromParameterization(mrisp, mris, fno)` for a given surface: each vertex's curvature set
/// to its value ([`values`]).
pub fn from_parameterization(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    sp: &Mrisp,
    mris: &mut Mris,
    fno: i32,
) -> Result<(), Fatal> {
    for (vno, c) in values(g, sg, io, sp, mris, fno)?.into_iter().enumerate() {
        mris.vertex_mut(vno).curv = c;
    }
    Ok(())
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
    sp: &Mrisp,
    libm: &Libm,
    use_atan2f: bool,
    desired_radius: f32,
    mut x: f32,
    mut y: f32,
    mut z: f32,
    fno: i32,
) -> (f64, bool) {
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
    let ([u0, u1, v0, v1], folded, du, dv) = cell(sp, phi, theta);
    let turn = |v: i32, f: bool| {
        let mut w = v + if f { sp.rows / 2 } else { 0 };
        while w >= sp.rows && sp.rows > 0 {
            w -= sp.rows;
        }
        w
    };
    let val = du * dv * sp.at(u1, turn(v1, folded[1]), fno)
        + (1.0 - du) * dv * sp.at(u0, turn(v1, folded[0]), fno)
        + (1.0 - du) * (1.0 - dv) * sp.at(u0, turn(v0, folded[0]), fno)
        + du * (1.0 - dv) * sp.at(u1, turn(v0, folded[1]), fno);
    (f64::from(val), note)
}
