// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Several frames of a map on the sphere at once, from FreeSurfer 8.2.0's `utils/mrisp.cpp` (queue
//! items 3.5-13 and 3.5-14; relay 79 of track C, for `mris_register -addframe`, `-overlay` and
//! `-distance`): `MRISPfunctionVectorVals` (lines 2361-2460, [`FieldSampler`]),
//! `MRISfromParameterizations` (2462-2525, [`from_parameterizations`]), `MRIStoParameterizations`
//! (2527-2718, [`to_parameterizations`]), `MRISPblurFrames` (2720-2812, [`blur_frames`]).
//!
//! The fields' values hang on the vertices ([`crate::valrest::ValsVp`]): field `indices[k]` of
//! `vals` goes with frame `frames[k]`. The three functions over a whole map or surface give, frame
//! by frame, what their versions for one frame give ([`from_parameterization`],
//! [`to_parameterization`], [`blur`]: the same operations in the same order), so they are made of
//! them. The sampler has its own arithmetic: the angles through `double`'s `atan2`, the sphere's
//! radius in `double`.
//!
//! FS-1764: a surface whose bounding box's centre lies more than 0.1 from the origin is sampled
//! by FreeSurfer through a copy that has no fields, and the program crashes; the default samples it
//! as the one-frame versions do.

use larmorx_core::defects::FS_1764;
use larmorx_core::math;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;

use crate::coords::Io;
use crate::mris::Mris;
use crate::mrisp::{MrisP, from_parameterization};
use crate::mrisp_make::{
    BlurTables, NoAngle, blur, need_frame, off_centre, onto_sphere, px, to_parameterization,
};
use crate::valrest::vals_vp;

const PI: f64 = std::f64::consts::PI;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

/// Several frames of a map to be sampled at positions (`MRISPfunctionVectorVals`).
pub struct FieldSampler<'a> {
    cols: i32,
    rows: i32,
    radius: f64,
    frames: Vec<&'a [u8]>,
}

/// The four pixels around a position (offsets into a frame) with their weights.
pub struct FieldCell {
    at: [usize; 4],
    w: [f32; 4],
}

impl<'a> FieldSampler<'a> {
    /// The sampler of `frames` of `mrisp` for a sphere of `radius`; FS-1614's error for a frame
    /// the map does not have.
    pub fn new(
        g: &mut Globals,
        io: &mut Io,
        what: &str,
        mrisp: &'a MrisP,
        radius: f64,
        frames: &[i32],
    ) -> Result<FieldSampler<'a>, Fatal> {
        let ranges = frames
            .iter()
            .map(|&f| need_frame(g, io, what, &mrisp.ip, f))
            .collect::<Result<Vec<_>, _>>()?;
        let image: &'a [u8] = mrisp.ip.image.as_deref().unwrap_or(&[]);
        Ok(FieldSampler {
            cols: mrisp.ip.cols,
            rows: mrisp.ip.rows,
            radius,
            frames: ranges.into_iter().map(|r| &image[r]).collect(),
        })
    }

    /// The cell of a position: projected onto the sphere, `theta = atan2(y / r, x / r)` (2 pi
    /// added below 0) and `phi = atan2(sqrt(r r - z z), z)` in `double`, stored as `float`; the
    /// column `cols phi / pi`, the row `rows theta / 2 pi`; a column past a pole folded back with
    /// its rows moved by half a turn.
    #[inline]
    pub fn cell(&self, p: [f32; 3]) -> Result<FieldCell, NoAngle> {
        let (r, [x, y, z]) = onto_sphere(self.radius, p);
        let mut theta = math::atan2(f64::from(y) / r, f64::from(x) / r) as f32;
        if theta < 0.0 {
            theta = (2.0 * PI + f64::from(theta)) as f32;
        }
        let mut d = r * r - f64::from(z * z);
        if d < 0.0 {
            d = 0.0;
        }
        let phi = math::atan2(d.sqrt(), f64::from(z)) as f32;
        let uf = (f64::from(self.cols as f32 * phi) / PI) as f32;
        let vf = (f64::from(self.rows as f32 * theta) / (2.0 * PI)) as f32;
        if !uf.is_finite() || !vf.is_finite() {
            return Err(NoAngle);
        }
        let (u0, u1) = (uf.floor() as i32, uf.ceil() as i32);
        let (v0, v1) = (vf.floor() as i32, vf.ceil() as i32);
        let (du, dv) = (uf - u0 as f32, vf - v0 as f32);
        let fold = |u: i32| {
            if u >= self.cols {
                (self.cols - (u - self.cols + 1), self.rows / 2)
            } else {
                (u, 0)
            }
        };
        let ((u0, off0), (u1, off1)) = (fold(u0), fold(u1));
        let at = |u: i32, v: i32, off: i32| {
            let mut w = if v >= self.rows { v - self.rows } else { v } + off;
            while w >= self.rows {
                w -= self.rows;
            }
            w as usize * self.cols as usize + u as usize
        };
        Ok(FieldCell {
            at: [
                at(u1, v1, off1),
                at(u0, v1, off0),
                at(u0, v0, off0),
                at(u1, v0, off1),
            ],
            w: [
                du * dv,
                (1.0 - du) * dv,
                (1.0 - du) * (1.0 - dv),
                du * (1.0 - dv),
            ],
        })
    }

    /// The value of the sampler's `k`-th frame in a cell.
    #[inline]
    pub fn value(&self, k: usize, c: &FieldCell) -> f64 {
        let f = self.frames[k];
        f64::from(
            c.w[0] * px(f, c.at[0])
                + c.w[1] * px(f, c.at[1])
                + c.w[2] * px(f, c.at[2])
                + c.w[3] * px(f, c.at[3]),
        )
    }
}

/// FS-1764 before a surface is sampled: the crash with `reproduce` when it is off its centre (the
/// warning first); by default noted.
fn centred(g: &mut Globals, io: &mut Io, what: &str, mris: &mut Mris) -> Result<(), Fatal> {
    let Some(distance) = off_centre(mris) else {
        return Ok(());
    };
    g.notices.add(
        &FS_1764,
        format!("{what}: the sphere's centre lies more than 0.1 from the origin: FreeSurfer samples a copy without the fields and crashes (status 139)"),
    );
    if g.notices.reproduce() {
        let _ = io.out.flush();
        larmorx_freesurfer_core::log::warning(
            io.err,
            &format!(
                "Sphere is not centered (distance = {}). Moving center to origin - this might be unstable.",
                larmorx_core::cfmt::g(f64::from(distance), 6)
            ),
        );
        return Err(Fatal::Exit(SEGFAULT));
    }
    Ok(())
}

/// Runs `f` for each frame, its messages those of the first only (FreeSurfer's one pass over all
/// the frames).
fn each_frame(
    io: &mut Io,
    n: usize,
    mut f: impl FnMut(&mut Io, usize) -> Result<(), Fatal>,
) -> Result<(), Fatal> {
    for k in 0..n {
        if k == 0 {
            f(io, 0)?;
        } else {
            let (mut out, mut err) = (std::io::sink(), std::io::sink());
            let mut quiet = Io {
                out: &mut out,
                err: &mut err,
                env: io.env,
            };
            f(&mut quiet, k)?;
        }
    }
    Ok(())
}

/// Every vertex's curvature, to be put back.
fn curvatures(mris: &Mris) -> Vec<f32> {
    (0..usize::try_from(mris.nvertices).unwrap_or(0))
        .map(|vno| mris.vertex(vno).curv)
        .collect()
}

fn put_curvatures(mris: &mut Mris, curv: Vec<f32>) {
    for (vno, c) in curv.into_iter().enumerate() {
        mris.vertex_mut(vno).curv = c;
    }
}

/// `MRISfromParameterizations(mrisp, mris, frames, indices, nframes)`: every vertex's field
/// `indices[k]` (`vals`) the bilinear sample of the map's frame `frames[k]` in its direction
/// ([`from_parameterization`]). FS-1764.
pub fn from_parameterizations(
    g: &mut Globals,
    io: &mut Io,
    mrisp: &MrisP,
    mris: &mut Mris,
    frames: &[i32],
    indices: &[usize],
) -> Result<(), Fatal> {
    centred(g, io, "MRISfromParameterizations", mris)?;
    let kept = curvatures(mris);
    each_frame(io, frames.len(), |io, k| {
        from_parameterization(g, io, mrisp, mris, frames[k])?;
        for vno in 0..kept.len() {
            let v = mris.vertex(vno);
            if let Some(m) = vals_vp(v) {
                let mut vp = m.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(x) = vp.vals.get_mut(indices[k]) {
                    *x = v.curv;
                }
            }
        }
        Ok(())
    })?;
    put_curvatures(mris, kept);
    Ok(())
}

/// `MRIStoParameterizations(mris, mrisp, 1, frames, indices, nframes)`: the map's frame
/// `frames[k]` made from the vertices' field `indices[k]` (`vals`; [`to_parameterization`]).
/// FS-1764.
pub fn to_parameterizations(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    mrisp: &mut MrisP,
    frames: &[i32],
    indices: &[usize],
) -> Result<(), Fatal> {
    centred(g, io, "MRIStoParameterizations", mris)?;
    let kept = curvatures(mris);
    // (the line of the vertex -v names is the one-frame version's)
    let gdiag_no = std::mem::replace(&mut g.gdiag_no, -1);
    let r = each_frame(io, frames.len(), |io, k| {
        for vno in 0..kept.len() {
            let x = vals_vp(mris.vertex(vno)).and_then(|m| {
                let vp = m.lock().unwrap_or_else(|e| e.into_inner());
                vp.vals.get(indices[k]).copied()
            });
            mris.vertex_mut(vno).curv = x.unwrap_or(0.0);
        }
        to_parameterization(g, io, mris, mrisp, frames[k])
    });
    g.gdiag_no = gdiag_no;
    r?;
    put_curvatures(mris, kept);
    Ok(())
}

/// `MRISPblurFrames(mrisp_src, mrisp_dst, sigma, frames, nframes)`: the frames `frames` of `src`
/// blurred into `dst` ([`blur`]; the weights made for the width at every call, so FS-1582 does not
/// arise).
pub fn blur_frames(
    g: &mut Globals,
    io: &mut Io,
    src: &MrisP,
    dst: MrisP,
    sigma: f32,
    frames: &[i32],
) -> Result<MrisP, Fatal> {
    let mut tables = BlurTables::default();
    let mut dst = Some(dst);
    each_frame(io, frames.len(), |io, k| {
        dst = Some(blur(g, io, &mut tables, src, dst.take(), sigma, frames[k])?);
        Ok(())
    })?;
    Ok(dst.expect("the map given"))
}
