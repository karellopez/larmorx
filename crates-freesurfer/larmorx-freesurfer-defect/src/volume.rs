// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The genetic search's defect volumes (`utils/mrisurf_defect.cpp`): `mriDefectVolume`
//! (5291-5444), `defectVolumeWM` (5446-5472) and `defectVolumeLikelihood` (5474-5562), with the
//! volume macros of `include/mrisurf_metricProperties.h` 58-68 (`iVOL`, `xSURF`, ...).
//!
//! FreeSurfer keeps these volumes as `MRI`s it reads and writes through its byte and `float`
//! pointers only; here they are plain arrays with the geometry FreeSurfer sets (`xstart`, `xsize`,
//! ...), in its slice, row, column order.

use larmorx_core::defects::{FS_1529, FS_1530};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::Histogram;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add, div, mul, sqrt, sub};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri, mri_alloc};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;

use crate::stats::{cvtt64, log_f};
use crate::types::{Edge, TopologyParms};

/// `VOLUME_SCALE`: voxels per millimetre without `-volume_resolution`.
pub const VOLUME_SCALE: f32 = 2.0;
/// `VERBOSE_MODE_HIGH`.
pub const VERBOSE_MODE_HIGH: i32 = 4;

/// A defect volume: its extent, FreeSurfer's geometry fields (`xstart` the surface coordinate of
/// voxel 0, `xsize` the voxels per millimetre) and its voxels (`MRIvox`/`MRIFvox` order: column
/// fastest, then row, then slice).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefectVolume<T> {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub xstart: f32,
    pub ystart: f32,
    pub zstart: f32,
    pub xsize: f32,
    pub ysize: f32,
    pub zsize: f32,
    pub data: Vec<T>,
}

impl<T: Copy + Default> DefectVolume<T> {
    /// A volume of `like`'s extent and geometry, every voxel 0 (`MRIalloc`).
    pub fn like<U>(like: &DefectVolume<U>) -> DefectVolume<T> {
        DefectVolume {
            width: like.width,
            height: like.height,
            depth: like.depth,
            xstart: like.xstart,
            ystart: like.ystart,
            zstart: like.zstart,
            xsize: like.xsize,
            ysize: like.ysize,
            zsize: like.zsize,
            data: vec![T::default(); like.data.len()],
        }
    }

    /// The place of voxel (i, j, k) (within the extent).
    #[inline]
    pub fn index(&self, i: i32, j: i32, k: i32) -> usize {
        ((k as usize * self.height as usize) + j as usize) * self.width as usize + i as usize
    }

    /// Voxel (i, j, k) (within the extent).
    #[inline]
    pub fn at(&self, i: i32, j: i32, k: i32) -> T {
        self.data[self.index(i, j, k)]
    }

    /// Voxel (i, j, k) set (within the extent).
    #[inline]
    pub fn set(&mut self, i: i32, j: i32, k: i32, v: T) {
        let n = self.index(i, j, k);
        self.data[n] = v;
    }

    /// Whether (i, j, k) lies within the extent.
    #[inline]
    pub fn inside(&self, i: i32, j: i32, k: i32) -> bool {
        i >= 0 && i < self.width && j >= 0 && j < self.height && k >= 0 && k < self.depth
    }

    /// `iVOL(mri, x)`: `(int)(xsize * (x - xstart) + 0.5)`, the product in `float`, the sum in
    /// `double` (x86-64's conversion: `INT_MIN` out of range).
    #[inline]
    pub fn ivol(&self, x: f32) -> i32 {
        cvtt64(f64::from(mul(self.xsize, sub(x, self.xstart))) + 0.5)
    }

    /// `jVOL(mri, y)`.
    #[inline]
    pub fn jvol(&self, y: f32) -> i32 {
        cvtt64(f64::from(mul(self.ysize, sub(y, self.ystart))) + 0.5)
    }

    /// `kVOL(mri, z)`.
    #[inline]
    pub fn kvol(&self, z: f32) -> i32 {
        cvtt64(f64::from(mul(self.zsize, sub(z, self.zstart))) + 0.5)
    }

    /// `xSURF(mri, i)`: `xstart + (float)i / xsize` in `float`.
    #[inline]
    pub fn xsurf(&self, i: i32) -> f32 {
        add(self.xstart, div(i as f32, self.xsize))
    }

    /// `ySURF(mri, j)`.
    #[inline]
    pub fn ysurf(&self, j: i32) -> f32 {
        add(self.ystart, div(j as f32, self.ysize))
    }

    /// `zSURF(mri, k)`.
    #[inline]
    pub fn zsurf(&self, k: i32) -> f32 {
        add(self.zstart, div(k as f32, self.zsize))
    }
}

/// `mriDefectVolume(mris, etable, parms)`: the box around the original positions of every edge's
/// two vertices widened by 1 mm on each side, sampled at `scale` voxels per millimetre
/// (`VOLUME_SCALE`, or `-volume_resolution`'s value): its extent `ceil(scale * (max - min))` in
/// `float`; with `parms.verbose` at its highest `      defect volume : <w> by <h> by <d> (scale =
/// <s>)` on standard error. Every voxel on an edge set to 1: from the end with the smaller `x`,
/// steps of half a voxel (`(x2 - x1) / (2 * len)`, `len = scale * |p2 - p1|` in `float`) while `x`
/// stays below the other end's and at most `ceil(2 * len + 5)` steps, then the other end; an edge
/// of length 0 (`FZERO`) marks its first end and the other; a point outside the volume is skipped
/// (and outside the volume at an edge of length 0, or at the last end, the edge's remaining
/// marks too, as FreeSurfer's `continue`). A volume of no extent (no edges) is `MRIalloc`'s case
/// (its message and ending).
pub fn mri_defect_volume(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    edges: &[Edge],
    parms: &TopologyParms,
) -> Result<DefectVolume<u8>, Fatal> {
    let scale = if parms.volume_resolution == -1 {
        VOLUME_SCALE
    } else {
        parms.volume_resolution as f32
    };
    let (mut xmin, mut ymin, mut zmin) = (1000.0f32, 1000.0f32, 1000.0f32);
    let (mut xmax, mut ymax, mut zmax) = (-1000.0f32, -1000.0f32, -1000.0f32);
    for e in edges {
        for vno in [e.vno1, e.vno2] {
            let v = mris.vertex(vno as usize);
            if v.origx > xmax {
                xmax = v.origx;
            }
            if v.origy > ymax {
                ymax = v.origy;
            }
            if v.origz > zmax {
                zmax = v.origz;
            }
            if v.origx < xmin {
                xmin = v.origx;
            }
            if v.origy < ymin {
                ymin = v.origy;
            }
            if v.origz < zmin {
                zmin = v.origz;
            }
        }
    }
    xmin = sub(xmin, 1.0);
    ymin = sub(ymin, 1.0);
    zmin = sub(zmin, 1.0);
    xmax = add(xmax, 1.0);
    ymax = add(ymax, 1.0);
    zmax = add(zmax, 1.0);
    let ext = |a: f32, b: f32| cvtt64(f64::from(mul(scale, sub(a, b)).ceil()));
    let (width, height, depth) = (ext(xmax, xmin), ext(ymax, ymin), ext(zmax, zmin));
    let nvox = alloc_count(g, io, width, height, depth)?;
    let mut mri = DefectVolume {
        width,
        height,
        depth,
        xstart: xmin,
        ystart: ymin,
        zstart: zmin,
        xsize: scale,
        ysize: scale,
        zsize: scale,
        data: vec![0u8; nvox],
    };
    if parms.verbose == VERBOSE_MODE_HIGH {
        let _ = writeln!(
            io.err,
            "      defect volume : {width} by {height} by {depth} (scale = {})",
            scale as i32
        );
    }
    for e in edges {
        let v1 = mris.vertex(e.vno1 as usize);
        let (mut x1, mut y1, mut z1) = (v1.origx, v1.origy, v1.origz);
        let v2 = mris.vertex(e.vno2 as usize);
        let (mut x2, mut y2, mut z2) = (v2.origx, v2.origy, v2.origz);
        if x2 < x1 {
            std::mem::swap(&mut x1, &mut x2);
            std::mem::swap(&mut y1, &mut y2);
            std::mem::swap(&mut z1, &mut z2);
        }
        let (ddx, ddy, ddz) = (sub(x2, x1), sub(y2, y1), sub(z2, z1));
        let len = mul(
            scale,
            sqrt(add(add(mul(ddx, ddx), mul(ddy, ddy)), mul(ddz, ddz))),
        );
        if len.abs() >= f32::EPSILON {
            let two = add(len, len);
            let (dx, dy, dz) = (div(ddx, two), div(ddy, two), div(ddz, two));
            let nmax = cvtt64(f64::from(add(two, 5.0).ceil()));
            let (mut x, mut y, mut z) = (x1, y1, z1);
            let mut n = 0i32;
            while x < x2 && n < nmax {
                let (l, p, q) = (mri.ivol(x), mri.jvol(y), mri.kvol(z));
                if mri.inside(l, p, q) {
                    mri.set(l, p, q, 1);
                }
                x = add(x, dx);
                y = add(y, dy);
                z = add(z, dz);
                n += 1;
            }
        } else {
            let (l, p, q) = (mri.ivol(x1), mri.jvol(y1), mri.kvol(z1));
            if !mri.inside(l, p, q) {
                continue;
            }
            mri.set(l, p, q, 1);
        }
        let (l, p, q) = (mri.ivol(x2), mri.jvol(y2), mri.kvol(z2));
        if mri.inside(l, p, q) {
            mri.set(l, p, q, 1);
        }
    }
    Ok(mri)
}

/// The voxel count of a volume `MRIalloc` would make; a volume of no or negative extent, or one
/// too large to hold, goes through FreeSurfer's `MRIalloc` for its message and ending (a volume
/// of no voxels when it returns one).
fn alloc_count(
    g: &mut Globals,
    io: &mut Io,
    width: i32,
    height: i32,
    depth: i32,
) -> Result<usize, Fatal> {
    let n = i64::from(width) * i64::from(height) * i64::from(depth);
    if width > 0 && height > 0 && depth > 0 && n < (1i64 << 34) {
        return Ok(n as usize);
    }
    mri_alloc(g, io.out, io.err, width, height, depth, MRI_UCHAR)?;
    Ok(0)
}

/// `MRIvox(mri, i, j, k) = val` of a `double`: x86-64's conversion to `int` (toward zero) kept to
/// its low byte. A value outside 0 to 255 after truncation (FS-1530: C leaves the conversion
/// undefined) is clamped to that range by default (`reproduce`: the low byte), noted.
fn to_byte(g: &mut Globals, val: f64) -> u8 {
    let t = cvtt64(val);
    if (0..=255).contains(&t) {
        return t as u8;
    }
    g.notices.add(
        &FS_1530,
        format!("mris_fix_topology: an intensity of {val} stored in the byte defect volume"),
    );
    if g.notices.reproduce() {
        t as u8
    } else if val.is_nan() || t < 0 {
        0
    } else {
        255
    }
}

/// The count at `nint(value)` of a 256-bin intensity histogram (FS-1529: a bin outside the
/// histogram is memory FreeSurfer does not own; larmorx reads the nearest bin in both modes, noted).
fn count_at(g: &mut Globals, h: &Histogram, value: f64, what: &str) -> f32 {
    let bin = nint(g, value);
    let n = h.counts.len() as i32;
    if bin >= 0 && bin < n.min(h.nbins.max(0)).max(0) {
        return h.counts[bin as usize];
    }
    g.notices.add(
        &FS_1529,
        format!(
            "mris_fix_topology: the defect volume's {what} likelihood read bin {bin} of a {}-bin histogram",
            h.nbins
        ),
    );
    let last = (n.min(h.nbins).max(1) - 1) as usize;
    h.counts[if bin < 0 { 0 } else { last }]
}

/// `defectVolumeLikelihood(mri, mri_defect, mri_white, mri_gray, h_white, h_gray, white_mean,
/// gray_mean, type, contrast)`: for each voxel of the defect volume (slice, row, column order), the
/// intensity volume sampled at its surface position (`xSURF`, ...; `mriSurfaceRASToVoxel`,
/// `MRIsampleVolume`) and stored in the defect volume as a byte ([`to_byte`]); with `type` 0 the
/// white volume gets `logf` of the white histogram's count at `nint(min(val, white_mean))` and the
/// gray volume of the gray histogram's count at `nint(max(val, gray_mean))` ([`count_at`]);
/// otherwise (the other topology fixer's) the squared distances `((val - mean) / sigma)²` (`sigma`
/// half the means' distance), 0 on the side `contrast` (1 or -1) says is inside.
#[allow(clippy::too_many_arguments)]
pub fn defect_volume_likelihood(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    mri_defect: &mut DefectVolume<u8>,
    mri_white: &mut DefectVolume<f32>,
    mri_gray: &mut DefectVolume<f32>,
    h_white: &Histogram,
    h_gray: &Histogram,
    white_mean: f32,
    gray_mean: f32,
    vtype: i32,
    contrast: i32,
) -> Result<(), Fatal> {
    let sigma = f64::from(sub(white_mean, gray_mean).abs()) / 2.0;
    let (wm, gm) = (f64::from(white_mean), f64::from(gray_mean));
    let sq = |v: f64, m: f64| {
        let t = (v - m) / sigma;
        (t * t) as f32
    };
    for k in 0..mri_defect.depth {
        let z = f64::from(mri_defect.zsurf(k));
        for j in 0..mri_defect.height {
            let y = f64::from(mri_defect.ysurf(j));
            for i in 0..mri_defect.width {
                let x = f64::from(mri_defect.xsurf(i));
                let val = crate::segment::sample_at(g, sg, io, mri, x, y, z)?;
                let b = to_byte(g, val);
                mri_defect.set(i, j, k, b);
                let (w, gr) = if vtype == 0 {
                    let cw = count_at(g, h_white, if val < wm { val } else { wm }, "white");
                    let w = log_f(g, cw);
                    let cg = count_at(g, h_gray, if val > gm { val } else { gm }, "gray");
                    (w, log_f(g, cg))
                } else if contrast == 1 {
                    (
                        if val > wm { 0.0 } else { sq(val, wm) },
                        if val < gm { 0.0 } else { sq(val, gm) },
                    )
                } else if contrast == -1 {
                    (
                        if val < wm { 0.0 } else { sq(val, wm) },
                        if val > gm { 0.0 } else { sq(val, gm) },
                    )
                } else {
                    (sq(val, wm), sq(val, gm))
                };
                mri_white.set(i, j, k, w);
                mri_gray.set(i, j, k, gr);
            }
        }
    }
    Ok(())
}

/// `defectVolumeWM(mri, mri_defect, mri_wm)`: for each voxel of the defect volume, the volume
/// `mri` sampled at its surface position into `mri_wm` (`float`); nothing without a volume.
pub fn defect_volume_wm(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: Option<&Mri>,
    mri_defect: &DefectVolume<u8>,
    mri_wm: &mut DefectVolume<f32>,
) -> Result<(), Fatal> {
    let Some(mri) = mri else {
        return Ok(());
    };
    for k in 0..mri_defect.depth {
        let z = f64::from(mri_defect.zsurf(k));
        for j in 0..mri_defect.height {
            let y = f64::from(mri_defect.ysurf(j));
            for i in 0..mri_defect.width {
                let x = f64::from(mri_defect.xsurf(i));
                let val = crate::segment::sample_at(g, sg, io, mri, x, y, z)?;
                mri_wm.set(i, j, k, val as f32);
            }
        }
    }
    Ok(())
}
