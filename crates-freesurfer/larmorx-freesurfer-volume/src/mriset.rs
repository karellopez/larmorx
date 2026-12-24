// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Morphology of `utils/mriset.cpp` (3.1-38): `MRIdilate` and `MRIdilateUchar` (taken first:
//! fs.filter needs them). (FreeSurfer runs `MRIdilate`'s slices in parallel; each voxel is its
//! own, so the order does not matter.)

use std::io::Write;

use larmorx_core::defects::{FS_493, FS_494, FS_495, FS_496, FS_497};
use larmorx_core::glibc_qsort::qsort;
use larmorx_freesurfer_core::cscan;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_UNSUPPORTED, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse::{add64, div64, mul64, sub64};
use larmorx_freesurfer_core::utils::{most_frequent_int_list, nint};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::ctab::ctab_deep_copy;
use larmorx_freesurfer_mri::mri::{
    MAX_INDEX, MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, mri_alloc_sequence,
    mri_copy_header, mri_copy_pulse_parameters, mri_free,
};
use larmorx_freesurfer_mri::vol_geom::VolGeom;
use larmorx_freesurfer_mri::voxel::{PlainVoxels, mri_get_vox_val, mri_set_vox_val, set_plain};

use crate::arith::{
    Pair, Tri, Vols, check_dims, clone_into, fequal, getv, mri_clone, mri_clone_by_space,
    mri_replace_values_uchar, setv,
};
use crate::bytes;
use crate::combine::mri_dim_mismatch;
use crate::deriv::{Axis, index};
use crate::frames::compare_doubles;
use crate::labels::{WM_MIN_VAL, int_of};
use crate::orient::mri_get_voxel_to_voxel_xform;
use crate::rows::{self, Num, need_voxels};
use crate::sample::{SAMPLE_NEAREST, cvtt, sample_volume_frame, sample_volume_frame_type};
use crate::vgeom::{get_vol_geom, vg_is_not_equal_thresh};
use crate::xform::mri_set_values;

/// The bounding box of the voxels `above_zero` says are above 0 (in any of `nframes` frames),
/// grown by one voxel and clipped to the volume: `[xmin, xmax, ymin, ymax, zmin, zmax]`, starting
/// from `[w - 1, 0, h - 1, 0, d - 1, 0]` as FreeSurfer's does.
fn grown_box(
    w: i32,
    h: i32,
    d: i32,
    nframes: i32,
    mut above_zero: impl FnMut(i32, i32, i32, i32) -> Result<bool, Fatal>,
) -> Result<[i32; 6], Fatal> {
    let (mut xmin, mut xmax, mut ymin, mut ymax, mut zmin, mut zmax) =
        (w - 1, 0, h - 1, 0, d - 1, 0);
    for f in 0..nframes {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if above_zero(x, y, z, f)? {
                        xmin = xmin.min(x - 1);
                        xmax = xmax.max(x + 1);
                        ymin = ymin.min(y - 1);
                        ymax = ymax.max(y + 1);
                        zmin = zmin.min(z - 1);
                        zmax = zmax.max(z + 1);
                    }
                }
            }
        }
    }
    Ok([
        xmin.max(0),
        xmax.min(w - 1),
        ymin.max(0),
        ymax.min(h - 1),
        zmin.max(0),
        zmax.min(d - 1),
    ])
}

/// The destination of a [`Pair`]: `MRIclone` of the source when none is given, then
/// `MRIcheckVolDims`; for the source itself a clone to write into (`same`).
enum Dst<'a> {
    New(Mri),
    Given(&'a mut Mri),
    Same(&'a mut Mri, Mri),
}

fn resolve<'a>(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair<'a>,
) -> Result<(Option<&'a Mri>, Dst<'a>), Fatal> {
    Ok(match p {
        Pair::New(s) => {
            let d = mri_clone(g, out, err, s, None)?
                .into_new()
                .expect("MRIclone without a destination");
            check_dims(g, err, s, &d)?;
            (Some(s), Dst::New(d))
        }
        Pair::Given(s, d) => {
            check_dims(g, err, s, d)?;
            (Some(s), Dst::Given(d))
        }
        Pair::Same(m) => {
            let d = mri_clone(g, out, err, m, None)?
                .into_new()
                .expect("MRIclone without a destination");
            (None, Dst::Same(m, d))
        }
    })
}

/// The source and the volume written of a resolved destination.
fn parts<'b>(src: Option<&'b Mri>, dst: &'b mut Dst) -> (&'b Mri, &'b mut Mri) {
    match dst {
        Dst::New(d) => (src.expect("a source"), d),
        Dst::Given(d) => (src.expect("a source"), d),
        Dst::Same(m, d) => (m, d),
    }
}

/// The end of a dilation: for the source itself, `MRIcopy(dst, src)` (voxels and header).
fn finish(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dst: Dst,
) -> Result<Ret<Mri>, Fatal> {
    Ok(match dst {
        Dst::New(d) => Ret::New(d),
        Dst::Given(_) => Ret::Given,
        Dst::Same(m, d) => {
            mri_copy(g, out, err, &d, Some(m))?;
            Ret::Given
        }
    })
}

/// A byte of frame 0 through FreeSurfer's byte pointer (`MRIvox`).
fn byte(g: &mut Globals, what: &str, m: &Mri, x: i32, y: i32, z: i32) -> u8 {
    match rows::read(
        g,
        what,
        m,
        i64::from(z),
        i64::from(y),
        i64::from(x),
        MRI_UCHAR,
    ) {
        Num::I(i) => i as u8,
        Num::F(f) => f as u8,
    }
}

/// `MRIdilateUchar(mri_src, mri_dst)`: each voxel of frame 0 inside the bounding box of the
/// nonzero bytes, grown by one voxel, becomes the largest byte of its 3 x 3 x 3 neighbourhood
/// (the index tables clamp it at the faces), stored as a byte (into a destination of another
/// type, the byte at the voxel's index in the row, as FreeSurfer's byte pointer writes it);
/// the destination's other voxels are left as they are. Without a destination, a clone of the
/// source (`MRIclone`: zeros); a destination of another extent ends the program
/// (`MRIcheckVolDims`); the source itself is dilated into a clone, copied back (`MRIcopy`).
pub fn mri_dilate_uchar(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIdilateUchar";
    let (src_own, mut dst) = resolve(g, out, err, p)?;
    {
        let (src, d) = parts(src_own, &mut dst);
        if dilate_bytes_inside(src, d) {
            return finish(g, out, err, dst);
        }
        let (w, h, dd) = (src.vg.width, src.vg.height, src.vg.depth);
        let [xmin, xmax, ymin, ymax, zmin, zmax] =
            grown_box(
                w,
                h,
                dd,
                1,
                |x, y, z, _| Ok(byte(g, WHAT, src, x, y, z) > 0),
            )?;
        for z in zmin..=zmax {
            for y in ymin..=ymax {
                for x in xmin..=xmax {
                    let mut max_val = 0u8;
                    for z0 in -1..=1 {
                        let zi = index(g, err, WHAT, src, Axis::Z, z + z0)?;
                        for y0 in -1..=1 {
                            let yi = index(g, err, WHAT, src, Axis::Y, y + y0)?;
                            for x0 in -1..=1 {
                                let xi = index(g, err, WHAT, src, Axis::X, x + x0)?;
                                max_val = max_val.max(byte(g, WHAT, src, xi, yi, zi));
                            }
                        }
                    }
                    let (z, y, x) = (i64::from(z), i64::from(y), i64::from(x));
                    rows::write(g, WHAT, d, z, y, x, MRI_UCHAR, Num::I(i64::from(max_val)));
                }
            }
        }
    }
    finish(g, out, err, dst)
}

/// A nearest sample of frame `f` at a voxel (`MRIsampleVolumeFrameType`, `SAMPLE_NEAREST`).
fn nearest(g: &mut Globals, err: &mut dyn Write, m: &Mri, x: i32, y: i32, z: i32, f: i32) -> f64 {
    let mut val = 0.0f64;
    let (x, y, z) = (f64::from(x), f64::from(y), f64::from(z));
    sample_volume_frame_type(g, err, m, x, y, z, f, SAMPLE_NEAREST, &mut val);
    val
}

/// `MRIdilate(mri_src, mri_dst)`: a byte source goes to [`mri_dilate_uchar`]. Otherwise the
/// bounding box of the voxels above 0 in any frame (nearest samples, `MRIsampleVolumeFrameType`),
/// grown by one voxel; in it, each voxel of each frame becomes the largest of 0 and its
/// 3 x 3 x 3 neighbourhood's samples (the index tables clamp it at the faces; a NaN never
/// wins), written with `MRIsetVoxVal` (the destination's type). The destination as for
/// [`mri_dilate_uchar`].
pub fn mri_dilate(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    let src_type = match &p {
        Pair::New(s) | Pair::Given(s, _) => s.mtype,
        Pair::Same(m) => m.mtype,
    };
    if src_type == MRI_UCHAR {
        return mri_dilate_uchar(g, out, err, p);
    }
    let (src_own, mut dst) = resolve(g, out, err, p)?;
    {
        let (src, d) = parts(src_own, &mut dst);
        if !dilate_plain(g, err, src, d)? {
            dilate_voxels(g, err, src, d)?;
        }
    }
    finish(g, out, err, dst)
}

/// `MRIdilate`'s loops through the samplers and `MRIsetVoxVal` (a source that is not bytes).
fn dilate_voxels(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    d: &mut Mri,
) -> Result<(), Fatal> {
    const WHAT: &str = "MRIdilate";
    let (w, h, dd, nf) = (src.vg.width, src.vg.height, src.vg.depth, src.nframes);
    let [xmin, xmax, ymin, ymax, zmin, zmax] = grown_box(w, h, dd, nf, |x, y, z, f| {
        Ok(nearest(g, err, src, x, y, z, f) > 0.0)
    })?;
    for f in 0..nf {
        for z in zmin..=zmax {
            for y in ymin..=ymax {
                for x in xmin..=xmax {
                    let mut max_val = 0.0f64;
                    for z0 in -1..=1 {
                        let zi = index(g, err, WHAT, src, Axis::Z, z + z0)?;
                        for y0 in -1..=1 {
                            let yi = index(g, err, WHAT, src, Axis::Y, y + y0)?;
                            for x0 in -1..=1 {
                                let xi = index(g, err, WHAT, src, Axis::X, x + x0)?;
                                let val = nearest(g, err, src, xi, yi, zi, f);
                                if val > max_val {
                                    max_val = val;
                                }
                            }
                        }
                    }
                    mri_set_vox_val(g, err, d, x, y, z, f, max_val as f32, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// `MRIdilate` of a source that is not bytes, straight on its buffer (relay 60 of track C): when
/// the source is [`rows::plain_elems`] and its index tables clamp ([`tables_clamp`]), the nearest
/// samples at the voxels are the voxels read as `float`s with no notice, so the grown box and
/// each voxel's largest neighbour (0 and up, a NaN never wins; the largest of a set does not
/// depend on the order) are taken from the buffer, the voxels of each frame's box on the run's
/// threads (FreeSurfer runs the box's slices on OpenMP's), and written in FreeSurfer's order
/// through [`set_plain`] where the destination is plain (the same bytes), else
/// [`mri_set_vox_val`] (its notices in the same order). `false` (nothing done) otherwise.
fn dilate_plain(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    d: &mut Mri,
) -> Result<bool, Fatal> {
    let Some((c, _)) = rows::plain_elems(src) else {
        return Ok(false);
    };
    if !tables_clamp(src) {
        return Ok(false);
    }
    let (w, h, dd, nf) = (src.vg.width, src.vg.height, src.vg.depth, src.nframes);
    let (wu, hu) = (w as usize, h as usize);
    let ty = src.mtype;
    // `(float)` of the voxel, as `MRIsampleVolumeFrameType`'s nearest sample reads it
    let at = move |i: usize| -> f32 { rows::elem_f32(c, i, ty) };
    let idx = |x: i32, y: i32, z: i32, f: i32| {
        ((f as usize * dd as usize + z as usize) * hu + y as usize) * wu + x as usize
    };
    let [xmin, xmax, ymin, ymax, zmin, zmax] = grown_box(w, h, dd, nf, |x, y, z, f| {
        Ok(f64::from(at(idx(x, y, z, f))) > 0.0)
    })?;
    if xmin > xmax || ymin > ymax || zmin > zmax {
        return Ok(true);
    }
    let (bw, bh) = ((xmax - xmin + 1) as usize, (ymax - ymin + 1) as usize);
    let bd = (zmax - zmin + 1) as usize;
    let plain = PlainVoxels::of(d);
    // a few slices of the box at a time (two per thread, at least 8): FreeSurfer writes into the
    // destination and holds no copy, so neither does this beyond those slices (the memory rule)
    let chunk = (2 * g.threads.max(1)).max(8).min(bd);
    let mut vals = vec![0.0f32; bw * bh * chunk];
    for f in 0..nf {
        for c0 in (0..bd).step_by(chunk) {
            let n = chunk.min(bd - c0);
            on_slabs(g.threads, &mut vals[..bw * bh * n], bw * bh, |k0, part| {
                for (k, sl) in part.chunks_mut(bw * bh).enumerate() {
                    let z = zmin + (c0 + k0 + k) as i32;
                    for y in ymin..=ymax {
                        for x in xmin..=xmax {
                            let mut max_val = 0.0f64;
                            for z0 in -1..=1 {
                                let zi = (z + z0).clamp(0, dd - 1);
                                for y0 in -1..=1 {
                                    let yi = (y + y0).clamp(0, h - 1);
                                    for x0 in -1..=1 {
                                        let xi = (x + x0).clamp(0, w - 1);
                                        let val = f64::from(at(idx(xi, yi, zi, f)));
                                        if val > max_val {
                                            max_val = val;
                                        }
                                    }
                                }
                            }
                            sl[(y - ymin) as usize * bw + (x - xmin) as usize] = max_val as f32;
                        }
                    }
                }
            });
            let mut i = 0;
            for z in zmin + c0 as i32..zmin + (c0 + n) as i32 {
                for y in ymin..=ymax {
                    for x in xmin..=xmax {
                        let v = vals[i];
                        i += 1;
                        if !plain.is_some_and(|p| set_plain(g, d, &p, x, y, z, f, v)) {
                            mri_set_vox_val(g, err, d, x, y, z, f, v, 0)?;
                        }
                    }
                }
            }
        }
    }
    Ok(true)
}

// ---- relay 23: the rest of mriset.cpp's reached functions -------------------------------------

/// A byte of frame 0 written through FreeSurfer's byte pointer (`MRIvox(m, x, y, z) = v`).
fn put_byte(g: &mut Globals, what: &str, m: &mut Mri, x: i32, y: i32, z: i32, v: u8) {
    let (z, y, x) = (i64::from(z), i64::from(y), i64::from(x));
    rows::write(g, what, m, z, y, x, MRI_UCHAR, Num::I(i64::from(v)));
}

/// `MRIunion(mri1, mri2, mri_dst)`: frame 0's bytes (FreeSurfer's byte pointers, whatever the
/// type), the larger of the two at each voxel. `MRIcheckVolDims(mri1, mri2)` first; without a
/// destination a clone of `mri1`.
pub fn mri_union(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    t: Tri,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIunion";
    let mut v = Vols::of_tri(t);
    check_dims(g, err, v.a(), v.b())?;
    clone_into(g, out, err, &mut v)?;
    for m in [v.a(), v.b(), v.dref()] {
        need_voxels(g, err, WHAT, m)?;
    }
    let (w, h, d) = (v.a().vg.width, v.a().vg.height, v.a().vg.depth);
    // three byte volumes of one extent and one frame: each byte the larger of the two, the
    // destination read before it is written where it is a source (relay 62 of track C)
    if let Some(n) = dense_bytes(v.a(), w, h, d)
        && dense_bytes(v.b(), w, h, d).is_some()
        && dense_bytes(v.dref(), w, h, d).is_some()
    {
        let (a, b, dst) = v.split();
        let a = a.map(|m| &m.chunk.as_ref().expect("voxels")[..n]);
        let b = b.map(|m| &m.chunk.as_ref().expect("voxels")[..n]);
        let dc = &mut dst.chunk.as_mut().expect("voxels")[..n];
        for i in 0..n {
            let x = a.map_or(dc[i], |a| a[i]);
            let y = b.map_or(dc[i], |b| b[i]);
            dc[i] = x.max(y);
        }
        return Ok(v.done());
    }
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let v1 = byte(g, WHAT, v.a(), x, y, z);
                let v2 = byte(g, WHAT, v.b(), x, y, z);
                put_byte(g, WHAT, v.d(), x, y, z, v1.max(v2));
            }
        }
    }
    Ok(v.done())
}

/// The number of bytes of a `uchar` volume of extent `w` x `h` x `d` and one frame whose rows and
/// slices hold no padding, when `m` is one (track D relay 33: the byte fast paths of
/// `MRIintersect` and `MRIcomplement`, the ribbon's steps).
fn dense_bytes(m: &Mri, w: i32, h: i32, d: i32) -> Option<usize> {
    let n = (w.max(0) as usize) * (h.max(0) as usize) * (d.max(0) as usize);
    (m.mtype == MRI_UCHAR
        && m.nframes == 1
        && (m.vg.width, m.vg.height, m.vg.depth) == (w, h, d)
        && m.vox_per_row == w as u64
        && m.vox_per_slice == (w as u64) * (h as u64)
        && m.chunk.as_ref().is_some_and(|c| c.len() >= n))
    .then_some(n)
}

/// `MRIintersect(mri1, mri2, mri_dst)`: for each frame of the destination, the smaller of the
/// two voxels truncated to `int`s (`MRIgetVoxVal`; FS-12 beyond the range), written with
/// `MRIsetVoxVal`. `MRIcheckVolDims(mri1, mri2)` first; without a destination a clone of `mri1`.
pub fn mri_intersect(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    t: Tri,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIintersect";
    let mut v = Vols::of_tri(t);
    check_dims(g, err, v.a(), v.b())?;
    clone_into(g, out, err, &mut v)?;
    let (w, h, d) = (v.a().vg.width, v.a().vg.height, v.a().vg.depth);
    // three byte volumes of one extent and one frame: each byte the smaller of the two (a byte is
    // its own int), the destination read before it is written where it is a source
    if let Some(n) = dense_bytes(v.a(), w, h, d)
        && dense_bytes(v.b(), w, h, d).is_some()
        && dense_bytes(v.dref(), w, h, d).is_some()
    {
        let (a, b, dst) = v.split();
        let a = a.map(|m| &m.chunk.as_ref().expect("voxels")[..n]);
        let b = b.map(|m| &m.chunk.as_ref().expect("voxels")[..n]);
        let dc = &mut dst.chunk.as_mut().expect("voxels")[..n];
        for i in 0..n {
            let x = a.map_or(dc[i], |a| a[i]);
            let y = b.map_or(dc[i], |b| b[i]);
            dc[i] = if x < y { x } else { y };
        }
        return Ok(v.done());
    }
    for f in 0..v.dref().nframes {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let a = getv(g, err, &v, true, x, y, z, f)?;
                    let v1 = int_of(g, WHAT, f64::from(a));
                    let b = getv(g, err, &v, false, x, y, z, f)?;
                    let v2 = int_of(g, WHAT, f64::from(b));
                    let m = if v1 < v2 { v1 } else { v2 };
                    setv(g, err, &mut v, x, y, z, f, m as f32)?;
                }
            }
        }
    }
    Ok(v.done())
}

/// `MRIcomplement(mri_src, mri_dst)`: `!(int) voxel` (1 for 0, else 0) for every frame of the
/// source. `MRIcheckVolDims` with a destination; without one `MRIalloc` of one frame of the
/// source's extent and type with the source's header (`MRIcopyHeader`).
pub fn mri_complement(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIcomplement";
    let (mut v, _) = Vols::of_pair(p);
    if v.has_dst() {
        check_dims(g, err, v.a(), v.dref())?;
    } else {
        let s = v.a();
        let mut d =
            mri_alloc_sequence(g, out, err, s.vg.width, s.vg.height, s.vg.depth, s.mtype, 1)?;
        mri_copy_header(g, out, err, v.a(), Some(&mut d))?;
        v.fresh = Some(d);
    }
    let (w, h, d, nf) = (
        v.a().vg.width,
        v.a().vg.height,
        v.a().vg.depth,
        v.a().nframes,
    );
    // byte volumes of one extent and one frame: each byte 1 for 0, else 0 (a byte is its own int)
    if let Some(n) = dense_bytes(v.a(), w, h, d)
        && dense_bytes(v.dref(), w, h, d).is_some()
    {
        let (a, _, dst) = v.split();
        let dc = &mut dst.chunk.as_mut().expect("voxels")[..n];
        match a {
            Some(a) => {
                let ac = &a.chunk.as_ref().expect("voxels")[..n];
                for (o, &i) in dc.iter_mut().zip(ac) {
                    *o = u8::from(i == 0);
                }
            }
            None => {
                for o in dc.iter_mut() {
                    *o = u8::from(*o == 0);
                }
            }
        }
        return Ok(v.done());
    }
    for f in 0..nf {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let a = getv(g, err, &v, true, x, y, z, f)?;
                    let val = int_of(g, WHAT, f64::from(a));
                    setv(g, err, &mut v, x, y, z, f, if val == 0 { 1.0 } else { 0.0 })?;
                }
            }
        }
    }
    Ok(v.done())
}

/// A voxel by `MRIsampleVolumeFrame` (at whole coordinates: the nearest sample).
fn sample_at(g: &mut Globals, err: &mut dyn Write, m: &Mri, x: i32, y: i32, z: i32, f: i32) -> f64 {
    let mut val = 0.0f64;
    sample_volume_frame(
        g,
        err,
        m,
        f64::from(x),
        f64::from(y),
        f64::from(z),
        f,
        &mut val,
    );
    val
}

/// `MRIand(mri1, mri2, mri_dst, thresh)`: for each frame of `mri1`, 1 where both voxels
/// (`MRIsampleVolumeFrame`, each taken as 0 below `thresh`) are not 0 (a NaN is not 0), else 0.
/// `MRIcheckVolDims(mri1, mri2)` first; without a destination a clone of `mri1`.
pub fn mri_and(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    t: Tri,
    thresh: i32,
) -> Result<Ret<Mri>, Fatal> {
    let mut v = Vols::of_tri(t);
    check_dims(g, err, v.a(), v.b())?;
    clone_into(g, out, err, &mut v)?;
    let (w, h, d, nf) = (
        v.a().vg.width,
        v.a().vg.height,
        v.a().vg.depth,
        v.a().nframes,
    );
    let th = f64::from(thresh);
    for f in 0..nf {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let mut v1 = sample_at(g, err, v.a(), x, y, z, f);
                    if v1 < th {
                        v1 = 0.0;
                    }
                    let mut v2 = sample_at(g, err, v.b(), x, y, z, f);
                    if v2 < th {
                        v2 = 0.0;
                    }
                    let on = v1 != 0.0 && v2 != 0.0;
                    setv(g, err, &mut v, x, y, z, f, if on { 1.0 } else { 0.0 })?;
                }
            }
        }
    }
    Ok(v.done())
}

/// `MRIxor(mri1, mri2, mri_dst, t1, t2)`: frame 0; each voxel truncated to an `int` is "on" when
/// in `[t1, t2]`; 1 where exactly one of the two is on, else 0. `MRIcheckVolDims(mri1, mri2)`
/// first; without a destination a clone of `mri1`.
pub fn mri_xor(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    t: Tri,
    t1: i32,
    t2: i32,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIxor";
    let mut v = Vols::of_tri(t);
    check_dims(g, err, v.a(), v.b())?;
    clone_into(g, out, err, &mut v)?;
    let (w, h, d) = (v.a().vg.width, v.a().vg.height, v.a().vg.depth);
    // three byte volumes of one extent and one frame: a byte is its own int, the store of 0 or 1
    // the byte itself; the destination read before it is written where it is a source (relay 62
    // of track C)
    if let Some(n) = dense_bytes(v.a(), w, h, d)
        && dense_bytes(v.b(), w, h, d).is_some()
        && dense_bytes(v.dref(), w, h, d).is_some()
    {
        let (a, b, dst) = v.split();
        let a = a.map(|m| &m.chunk.as_ref().expect("voxels")[..n]);
        let b = b.map(|m| &m.chunk.as_ref().expect("voxels")[..n]);
        let dc = &mut dst.chunk.as_mut().expect("voxels")[..n];
        let on = |x: u8| (t1..=t2).contains(&i32::from(x));
        for i in 0..n {
            let x = a.map_or(dc[i], |a| a[i]);
            let y = b.map_or(dc[i], |b| b[i]);
            dc[i] = u8::from(on(x) ^ on(y));
        }
        return Ok(v.done());
    }
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let a = getv(g, err, &v, true, x, y, z, 0)?;
                let v1 = int_of(g, WHAT, f64::from(a));
                let b = getv(g, err, &v, false, x, y, z, 0)?;
                let v2 = int_of(g, WHAT, f64::from(b));
                let (o1, o2) = (v1 >= t1 && v1 <= t2, v2 >= t1 && v2 <= t2);
                setv(g, err, &mut v, x, y, z, 0, f32::from(u8::from(o1 ^ o2)))?;
            }
        }
    }
    Ok(v.done())
}

/// `MRIsetEdges(in, SetVal, out)`: `MRIcopy(in, out)` (`NULL` where it gives none), the pulse
/// parameters and colour table copied, then every voxel of every frame on the six faces set to
/// `SetVal` (as a `float`, `MRIsetVoxVal`).
pub fn mri_set_edges(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    set_val: f64,
) -> Result<Ret<Mri>, Fatal> {
    let mut fresh = None;
    let o: &mut Mri = match p {
        Pair::New(s) => {
            let Some(m) = mri_copy(g, out, err, s, None)?.into_new() else {
                return Ok(Ret::Null);
            };
            let o = fresh.insert(m);
            mri_copy_pulse_parameters(s, o);
            if s.ct.is_some() {
                o.ct = ctab_deep_copy(g, err, s.ct.as_ref());
            }
            o
        }
        Pair::Given(s, d) => {
            if matches!(mri_copy(g, out, err, s, Some(d))?, Ret::Null) {
                return Ok(Ret::Null);
            }
            mri_copy_pulse_parameters(s, d);
            if s.ct.is_some() {
                d.ct = ctab_deep_copy(g, err, s.ct.as_ref());
            }
            d
        }
        // MRIcopy of a volume into itself returns at once; its own pulse parameters and colour
        // table copied into it change nothing
        Pair::Same(m) => {
            if m.ct.is_some() {
                let ct = ctab_deep_copy(g, err, m.ct.as_ref());
                m.ct = ct;
            }
            m
        }
    };
    let val = set_val as f32;
    let (w, h, d, nf) = (o.vg.width, o.vg.height, o.vg.depth, o.nframes);
    for k in 0..2 {
        let c = if k == 0 { 0 } else { w - 1 };
        for r in 0..h {
            for s in 0..d {
                for f in 0..nf {
                    mri_set_vox_val(g, err, o, c, r, s, f, val, 0)?;
                }
            }
        }
        let r = if k == 0 { 0 } else { h - 1 };
        for c in 0..w {
            for s in 0..d {
                for f in 0..nf {
                    mri_set_vox_val(g, err, o, c, r, s, f, val, 0)?;
                }
            }
        }
        let s = if k == 0 { 0 } else { d - 1 };
        for c in 0..w {
            for r in 0..h {
                for f in 0..nf {
                    mri_set_vox_val(g, err, o, c, r, s, f, val, 0)?;
                }
            }
        }
    }
    Ok(match fresh {
        Some(m) => Ret::New(m),
        None => Ret::Given,
    })
}

/// `NEAREST_NEIGHBOR_FACE` (`mri.h`).
pub const NEAREST_NEIGHBOR_FACE: i32 = 1;
/// `NEAREST_NEIGHBOR_EDGE` (`mri.h`).
pub const NEAREST_NEIGHBOR_EDGE: i32 = 2;
/// `NEAREST_NEIGHBOR_CORNER` (`mri.h`).
pub const NEAREST_NEIGHBOR_CORNER: i32 = 3;

/// `MRIerodeNN(in, out, NNDef, ErodeEdges)`: frame 0; each voxel the smallest of itself and its
/// neighbours in the volume (faces, edges or corners by `NNDef`; any other value: all 26), in
/// `double`; with `ErodeEdges` 0 where any neighbour (of the 26, before `NNDef` is applied) is
/// outside the volume (then smaller neighbours inside still win). In place: `ERROR:
/// MRIerodeNN(): cannot be done in-place` on standard output and `NULL`. Without a destination,
/// one frame of the input's extent and type with its header, pulse parameters and colour table;
/// a given one of other dimensions: `ERROR: MRIerodeNN(): seg/out dim mismatch` and `NULL`, else
/// it is cleared first (`MRIsetValues(out, 0)`).
pub fn mri_erode_nn(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    nn_def: i32,
    erode_edges: i32,
) -> Result<Ret<Mri>, Fatal> {
    let mut fresh = None;
    let (src, o): (&Mri, &mut Mri) = match p {
        Pair::Same(_) => {
            let _ = writeln!(out, "ERROR: MRIerodeNN(): cannot be done in-place");
            return Ok(Ret::Null);
        }
        Pair::New(s) => {
            let mut m =
                mri_alloc_sequence(g, out, err, s.vg.width, s.vg.height, s.vg.depth, s.mtype, 1)?;
            mri_copy_header(g, out, err, s, Some(&mut m))?;
            mri_copy_pulse_parameters(s, &mut m);
            if s.ct.is_some() {
                m.ct = ctab_deep_copy(g, err, s.ct.as_ref());
            }
            (s, fresh.insert(m))
        }
        Pair::Given(s, d) => {
            if mri_dim_mismatch(s, d, false) != 0 {
                let _ = writeln!(out, "ERROR: MRIerodeNN(): seg/out dim mismatch");
                return Ok(Ret::Null);
            }
            mri_set_values(g, err, d, 0.0)?;
            (s, d)
        }
    };
    let (w, h, d) = (src.vg.width, src.vg.height, src.vg.depth);
    for c in 0..w {
        for r in 0..h {
            for s in 0..d {
                let mut valmin = f64::from(mri_get_vox_val(g, err, src, c, r, s, 0, 0)?);
                for dc in -1..=1i32 {
                    for dr in -1..=1i32 {
                        for ds in -1..=1i32 {
                            if c + dc < 0
                                || c + dc > w - 1
                                || r + dr < 0
                                || r + dr > h - 1
                                || s + ds < 0
                                || s + ds > d - 1
                            {
                                if erode_edges != 0 {
                                    valmin = 0.0;
                                }
                                continue;
                            }
                            let n = dc.abs() + dr.abs() + ds.abs();
                            if nn_def == NEAREST_NEIGHBOR_FACE && n > 1 {
                                continue;
                            }
                            if nn_def == NEAREST_NEIGHBOR_EDGE && n > 2 {
                                continue;
                            }
                            let val = f64::from(mri_get_vox_val(
                                g,
                                err,
                                src,
                                c + dc,
                                r + dr,
                                s + ds,
                                0,
                                0,
                            )?);
                            if val < valmin {
                                valmin = val;
                            }
                        }
                    }
                }
                mri_set_vox_val(g, err, o, c, r, s, 0, valmin as f32, 0)?;
            }
        }
    }
    Ok(match fresh {
        Some(m) => Ret::New(m),
        None => Ret::Given,
    })
}

/// `MRIerode(mri_src, mri_dst)`: each voxel the smallest of its 3 x 3 x 3 neighbourhood (the
/// index tables clamp it at the faces). Bytes in and out: frame 0 through the byte pointers,
/// starting from 255; otherwise every frame of the source as `float`s from the voxel itself
/// (`MRIgetVoxVal`; a NaN never wins after the first), written with `MRIsetVoxVal`. The
/// destination as for [`mri_dilate_uchar`].
pub fn mri_erode(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIerode";
    let (src_own, mut dst) = resolve(g, out, err, p)?;
    {
        let (src, d) = parts(src_own, &mut dst);
        let (w, h, dd, nf) = (src.vg.width, src.vg.height, src.vg.depth, src.nframes);
        if src.mtype != MRI_UCHAR || d.mtype != MRI_UCHAR {
            for f in 0..nf {
                for z in 0..dd {
                    for y in 0..h {
                        for x in 0..w {
                            let mut fmin = mri_get_vox_val(g, err, src, x, y, z, f, 0)?;
                            for z0 in -1..=1 {
                                let zi = index(g, err, WHAT, src, Axis::Z, z + z0)?;
                                for y0 in -1..=1 {
                                    let yi = index(g, err, WHAT, src, Axis::Y, y + y0)?;
                                    for x0 in -1..=1 {
                                        let xi = index(g, err, WHAT, src, Axis::X, x + x0)?;
                                        let fv = mri_get_vox_val(g, err, src, xi, yi, zi, f, 0)?;
                                        if fv < fmin {
                                            fmin = fv;
                                        }
                                    }
                                }
                            }
                            mri_set_vox_val(g, err, d, x, y, z, f, fmin, 0)?;
                        }
                    }
                }
            }
        } else {
            need_voxels(g, err, WHAT, src)?;
            need_voxels(g, err, WHAT, d)?;
            if erode_bytes_inside(src, d, g.threads) {
                return finish(g, out, err, dst);
            }
            for z in 0..dd {
                for y in 0..h {
                    for x in 0..w {
                        let mut min_val = 255u8;
                        for z0 in -1..=1 {
                            let zi = index(g, err, WHAT, src, Axis::Z, z + z0)?;
                            for y0 in -1..=1 {
                                let yi = index(g, err, WHAT, src, Axis::Y, y + y0)?;
                                for x0 in -1..=1 {
                                    let xi = index(g, err, WHAT, src, Axis::X, x + x0)?;
                                    min_val = min_val.min(byte(g, WHAT, src, xi, yi, zi));
                                }
                            }
                        }
                        put_byte(g, WHAT, d, x, y, z, min_val);
                    }
                }
            }
        }
    }
    finish(g, out, err, dst)
}

/// `MRIerode`'s byte erosion when every access lies inside both volumes (byte volumes of one
/// extent with voxels, index tables that clamp to the nearest voxel): each voxel the smallest
/// byte of its clamped 3 x 3 x 3 box, taken along x and y slice by slice, then along z (the same
/// voxels as the neighbourhood's scan; the smallest of bytes does not depend on the order), on
/// the run's threads (FreeSurfer runs its slices on OpenMP's; relay 60 of track C). `false`
/// (nothing written) otherwise.
fn erode_bytes_inside(src: &Mri, d: &mut Mri, threads: usize) -> bool {
    if !bytes_inside(src, d) {
        return false;
    }
    let (w, h, dd) = (src.vg.width, src.vg.height, src.vg.depth);
    let (wu, hu, du) = (w as usize, h as usize, dd as usize);
    let slab = wu * hu;
    let s = &src.chunk.as_ref().expect("voxels")[..slab * du];
    let min3 = |v: &[u8], i: usize, n: usize, stride: usize| -> u8 {
        let a = if i > 0 { v[(i - 1) * stride] } else { v[0] };
        let c = if i + 1 < n {
            v[(i + 1) * stride]
        } else {
            v[(n - 1) * stride]
        };
        a.min(v[i * stride]).min(c)
    };
    // along x, then y, in each slice
    let mut ay = vec![0u8; s.len()];
    on_slabs(threads, &mut ay, slab, |z0, part| {
        let mut ax = vec![0u8; slab];
        for (k, out) in part.chunks_mut(slab).enumerate() {
            let sl = &s[(z0 + k) * slab..(z0 + k + 1) * slab];
            for y in 0..hu {
                let row = &sl[y * wu..(y + 1) * wu];
                for x in 0..wu {
                    ax[y * wu + x] = min3(row, x, wu, 1);
                }
            }
            for y in 0..hu {
                for x in 0..wu {
                    out[y * wu + x] = min3(&ax[x..], y, hu, wu);
                }
            }
        }
    });
    // along z: the slice and its two neighbours (clamped)
    let out = &mut d.chunk.as_mut().expect("voxels")[..slab * du];
    on_slabs(threads, out, slab, |z0, part| {
        for (k, o) in part.chunks_mut(slab).enumerate() {
            let z = z0 + k;
            let (a, b, c) = (
                &ay[z.saturating_sub(1) * slab..][..slab],
                &ay[z * slab..][..slab],
                &ay[(z + 1).min(du - 1) * slab..][..slab],
            );
            for i in 0..slab {
                o[i] = a[i].min(b[i]).min(c[i]);
            }
        }
    });
    true
}

/// `f(first, part)` for the slabs of `slab` elements of `out` on up to `threads` threads, each
/// thread a run of whole slabs (`first` the index of its first slab); every slab is written by
/// one thread only, so the result does not depend on the thread count.
fn on_slabs<T: Send>(
    threads: usize,
    out: &mut [T],
    slab: usize,
    f: impl Fn(usize, &mut [T]) + Sync,
) {
    let n = out.len().checked_div(slab).unwrap_or(0);
    let t = threads.clamp(1, n.max(1));
    if t == 1 {
        f(0, out);
        return;
    }
    let per = n.div_ceil(t);
    std::thread::scope(|sc| {
        for (k, part) in out.chunks_mut(per * slab).enumerate() {
            let f = &f;
            sc.spawn(move || f(k * per, part));
        }
    });
}

/// Whether a byte morphology step may read and write the voxels directly: byte volumes of one
/// extent with voxels and no row or slice padding, and the source's index tables clamping
/// every index from -1 to the extent to the nearest voxel (so every access of the 3 x 3 x 3
/// neighbourhood lies inside both volumes).
fn bytes_inside(src: &Mri, d: &Mri) -> bool {
    let (w, h, dd) = (src.vg.width, src.vg.height, src.vg.depth);
    let dense = |m: &Mri| {
        m.mtype == MRI_UCHAR
            && m.vox_per_row == w as u64
            && m.vox_per_slice == (w as u64) * (h as u64)
            && m.chunk
                .as_ref()
                .is_some_and(|c| c.len() as u64 >= (w as u64) * (h as u64) * (dd as u64))
    };
    if (d.vg.width, d.vg.height, d.vg.depth) != (w, h, dd)
        || !dense(src)
        || !dense(d)
        || !tables_clamp(src)
    {
        return false;
    }
    true
}

/// Whether `m`'s index tables clamp every index from -1 to the extent to the nearest voxel on the
/// three axes (each access of a 3 x 3 x 3 neighbourhood then lies inside the volume, with no
/// notice).
pub(crate) fn tables_clamp(m: &Mri) -> bool {
    let clamps = |t: &Option<Vec<i32>>, n: i32| {
        let t = t.as_deref().unwrap_or(&[]);
        let k0 = i64::from(MAX_INDEX) - 1;
        n > 0
            && k0 >= 0
            && (k0 + i64::from(n) + 2) as usize <= t.len()
            && (-1..=n).all(|i| Mri::index(t, i) == i.clamp(0, n - 1))
    };
    clamps(&m.xi, m.vg.width) && clamps(&m.yi, m.vg.height) && clamps(&m.zi, m.vg.depth)
}

/// `MRIdilateUchar`'s dilation when [`bytes_inside`] holds: the bounding box of the nonzero bytes
/// of frame 0, grown by one voxel and clipped (as [`grown_box`]), and in it each voxel the
/// largest byte of its clamped 3 x 3 x 3 box, taken along x, then y, then z over the box's rows
/// (the largest of bytes does not depend on the order). `false` (nothing written) otherwise.
fn dilate_bytes_inside(src: &Mri, d: &mut Mri) -> bool {
    if !bytes_inside(src, d) {
        return false;
    }
    let (w, h, dd) = (src.vg.width, src.vg.height, src.vg.depth);
    let (wu, hu, du) = (w as usize, h as usize, dd as usize);
    let s = &src.chunk.as_ref().expect("voxels")[..wu * hu * du];
    // The grown box, as `grown_box` computes it from `byte > 0`.
    let (mut xmin, mut xmax, mut ymin, mut ymax, mut zmin, mut zmax) =
        (w - 1, 0, h - 1, 0, dd - 1, 0);
    for z in 0..du {
        for y in 0..hu {
            let row = &s[(z * hu + y) * wu..(z * hu + y + 1) * wu];
            let (Some(x0), Some(x1)) = (
                row.iter().position(|&b| b > 0),
                row.iter().rposition(|&b| b > 0),
            ) else {
                continue;
            };
            let (x0, x1, y, z) = (x0 as i32, x1 as i32, y as i32, z as i32);
            xmin = xmin.min(x0 - 1);
            xmax = xmax.max(x1 + 1);
            ymin = ymin.min(y - 1);
            ymax = ymax.max(y + 1);
            zmin = zmin.min(z - 1);
            zmax = zmax.max(z + 1);
        }
    }
    let (xmin, xmax) = (xmin.max(0), xmax.min(w - 1));
    let (ymin, ymax) = (ymin.max(0), ymax.min(h - 1));
    let (zmin, zmax) = (zmin.max(0), zmax.min(dd - 1));
    if xmin > xmax || ymin > ymax || zmin > zmax {
        return true;
    }
    let max3 = |v: &[u8], i: usize, n: usize, stride: usize| -> u8 {
        let a = if i > 0 { v[(i - 1) * stride] } else { v[0] };
        let c = if i + 1 < n {
            v[(i + 1) * stride]
        } else {
            v[(n - 1) * stride]
        };
        a.max(v[i * stride]).max(c)
    };
    let (x0, x1) = (xmin as usize, xmax as usize);
    let (y0, y1) = (ymin as usize, ymax as usize);
    let (z0, z1) = (zmin as usize, zmax as usize);
    // Along x for the box's columns, on every row the y and z steps read (the box grown by one
    // row and slice, clamped).
    let (ya, yb) = (y0.saturating_sub(1), (y1 + 1).min(hu - 1));
    let (za, zb) = (z0.saturating_sub(1), (z1 + 1).min(du - 1));
    let mut ax = vec![0u8; s.len()];
    for z in za..=zb {
        for y in ya..=yb {
            let r = z * hu + y;
            let row = &s[r * wu..(r + 1) * wu];
            for x in x0..=x1 {
                ax[r * wu + x] = max3(row, x, wu, 1);
            }
        }
    }
    let mut ay = vec![0u8; s.len()];
    for z in za..=zb {
        for x in x0..=x1 {
            let col = &ax[z * hu * wu + x..];
            for y in y0..=y1 {
                ay[(z * hu + y) * wu + x] = max3(col, y, hu, wu);
            }
        }
    }
    let out = &mut d.chunk.as_mut().expect("voxels")[..wu * hu * du];
    for y in y0..=y1 {
        for x in x0..=x1 {
            let col = &ay[y * wu + x..];
            for z in z0..=z1 {
                out[(z * hu + y) * wu + x] = max3(col, z, du, wu * hu);
            }
        }
    }
    true
}

/// `MRIerode2D(mri_src, mri_dst)`: frame 0; each voxel the smallest of its 3 x 3 neighbourhood
/// in its slice (`double`s of `MRIgetVoxVal`, from the voxel itself; the index tables clamp it),
/// written with `MRIsetVoxVal`. The destination as for [`mri_dilate_uchar`].
pub fn mri_erode_2d(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIerode2D";
    let (src_own, mut dst) = resolve(g, out, err, p)?;
    {
        let (src, d) = parts(src_own, &mut dst);
        let (w, h, dd) = (src.vg.width, src.vg.height, src.vg.depth);
        for z in 0..dd {
            for y in 0..h {
                for x in 0..w {
                    let mut fmin = f64::from(mri_get_vox_val(g, err, src, x, y, z, 0, 0)?);
                    for y0 in -1..=1 {
                        let yi = index(g, err, WHAT, src, Axis::Y, y + y0)?;
                        for x0 in -1..=1 {
                            let xi = index(g, err, WHAT, src, Axis::X, x + x0)?;
                            let fv = f64::from(mri_get_vox_val(g, err, src, xi, yi, z, 0, 0)?);
                            if fv < fmin {
                                fmin = fv;
                            }
                        }
                    }
                    mri_set_vox_val(g, err, d, x, y, z, 0, fmin as f32, 0)?;
                }
            }
        }
    }
    finish(g, out, err, dst)
}

/// A label: frame 0's voxel truncated to an `int` (FS-12).
fn seg_label(
    g: &mut Globals,
    err: &mut dyn Write,
    what: &str,
    m: &Mri,
    c: i32,
    r: i32,
    s: i32,
) -> Result<i32, Fatal> {
    let v = mri_get_vox_val(g, err, m, c, r, s, 0, 0)?;
    Ok(int_of(g, what, f64::from(v)))
}

/// A copy of a volume (`MRIcopy(src, NULL)`).
fn copy_new(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
) -> Result<Mri, Fatal> {
    Ok(mri_copy(g, out, err, src, None)?
        .into_new()
        .expect("MRIcopy without a destination"))
}

/// FS-493: a count that never reaches 1 by lowering (FreeSurfer loops without end): an error in
/// both modes.
fn never_ends(g: &mut Globals, err: &mut dyn Write, what: &str, n: i32) -> Result<(), Fatal> {
    g.notices.add(
        &FS_493,
        format!("{what} with a count of {n} (FreeSurfer never returns)"),
    );
    let msg = format!("{what}: a count of {n} never ends (FreeSurfer loops forever)\n");
    log::error_exit(g, err, ERROR_BADPARM, &msg)?;
    Ok(())
}

/// The volume a [`Pair`] writes into for the segmentation functions that refuse to work in
/// place (`seg == out`: `ERROR: <what>(): cannot be done in-place` and `None`): a given one, or
/// `MRIallocSequence` of one frame of the segmentation's extent and type.
fn seg_out<'a>(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    what: &str,
    p: Pair<'a>,
    fresh: &'a mut Option<Mri>,
) -> Result<Option<(&'a Mri, &'a mut Mri)>, Fatal> {
    Ok(match p {
        Pair::Same(_) => {
            let _ = writeln!(out, "ERROR: {what}(): cannot be done in-place");
            None
        }
        Pair::New(s) => {
            let m =
                mri_alloc_sequence(g, out, err, s.vg.width, s.vg.height, s.vg.depth, s.mtype, 1)?;
            Some((s, fresh.insert(m)))
        }
        Pair::Given(s, d) => Some((s, d)),
    })
}

/// The `Ret` of a segmentation function: the volume made here, or the one given.
fn ret_of(fresh: Option<Mri>) -> Ret<Mri> {
    match fresh {
        Some(m) => Ret::New(m),
        None => Ret::Given,
    }
}

/// `MRIerodeSegmentation(seg, out, nErodes, nDiffThresh)`: `out` gets a copy of the segmentation
/// (`MRIcopy`), then `nErodes - 1` erosions of one step (each of the previous result), then the
/// last step: the voxels on the volume's faces become 0; each other voxel keeps its label
/// (truncated to an `int`, FS-12) unless more than `nDiffThresh` of its 6 face neighbours carry
/// another label, then 0. The segmentation's colour table is deep-copied into `out` when both
/// have one. In place: `ERROR: MRIerodeSegmentation(): cannot be done in-place` and `NULL`; a
/// given `out` of other dimensions: `ERROR: MRIerodeSegmentation(): seg/out dim mismatch` and
/// `NULL` (both on standard output); without one, one frame of the segmentation's extent and type.
/// FS-493 for a count of 0 or below.
pub fn mri_erode_segmentation(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    n_erodes: i32,
    n_diff_thresh: i32,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIerodeSegmentation";
    let mut fresh = None;
    let Some((seg, o)) = seg_out(g, out, err, WHAT, p, &mut fresh)? else {
        return Ok(Ret::Null);
    };
    if !erode_seg_into(g, out, err, seg, o, n_erodes, n_diff_thresh)? {
        return Ok(Ret::Null);
    }
    Ok(ret_of(fresh))
}

fn erode_seg_into(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    seg: &Mri,
    o: &mut Mri,
    n_erodes: i32,
    thr: i32,
) -> Result<bool, Fatal> {
    const WHAT: &str = "MRIerodeSegmentation";
    if mri_dim_mismatch(seg, o, false) != 0 {
        let _ = writeln!(out, "ERROR: MRIerodeSegmentation(): seg/out dim mismatch");
        return Ok(false);
    }
    mri_copy(g, out, err, seg, Some(o))?;
    if n_erodes < 1 {
        never_ends(g, err, WHAT, n_erodes)?;
    }
    let mut seg2 = copy_new(g, out, err, seg)?;
    for _ in 1..n_erodes {
        erode_seg_into(g, out, err, &seg2, o, 1, thr)?;
        mri_copy(g, out, err, o, Some(&mut seg2))?;
    }
    let (w, h, d) = (seg.vg.width, seg.vg.height, seg.vg.depth);
    for c in 0..w {
        for r in 0..h {
            for s in 0..d {
                if c == 0 || c == w - 1 || r == 0 || r == h - 1 || s == 0 || s == d - 1 {
                    mri_set_vox_val(g, err, o, c, r, s, 0, 0.0, 0)?;
                    continue;
                }
                let mut segid0 = seg_label(g, err, WHAT, &seg2, c, r, s)?;
                let mut ndiff = 0;
                for dc in -1..=1 {
                    if seg_label(g, err, WHAT, &seg2, c + dc, r, s)? != segid0 {
                        ndiff += 1;
                    }
                }
                for dr in -1..=1 {
                    if seg_label(g, err, WHAT, &seg2, c, r + dr, s)? != segid0 {
                        ndiff += 1;
                    }
                }
                for ds in -1..=1 {
                    if seg_label(g, err, WHAT, &seg2, c, r, s + ds)? != segid0 {
                        ndiff += 1;
                    }
                }
                if ndiff > thr {
                    segid0 = 0;
                }
                mri_set_vox_val(g, err, o, c, r, s, 0, segid0 as f32, 0)?;
            }
        }
    }
    if o.ct.is_some() && seg.ct.is_some() {
        o.ct = ctab_deep_copy(g, err, seg.ct.as_ref());
    }
    Ok(true)
}

/// `MRIdilateSegmentation(seg, out, nDils, mask, maskframe, maskthresh, &nchanges)`: `out` gets a
/// copy of the segmentation, then dilations of one step: each voxel of label 0 (truncated to an
/// `int`, FS-12) inside the mask (the mask's `maskframe` voxel not below `maskthresh`; every voxel
/// without one) whose 6 face neighbours in the volume carry labels other than 0 takes the most
/// frequent of them (`most_frequent_int_list`: the smallest of a tie). `nDils` steps (each of the
/// previous result; `nchanges` the last step's count of voxels changed), or with `nDils` -1 steps
/// until one changes nothing (`nchanges` the number of steps). In place, of other dimensions and
/// without `out`: as [`mri_erode_segmentation`] (`MRIdilateSegmentation()` in the messages).
/// FS-493 for a count of 0 or below -1.
#[allow(clippy::too_many_arguments)]
pub fn mri_dilate_segmentation(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    n_dils: i32,
    mask: Option<&Mri>,
    maskframe: i32,
    maskthresh: f64,
    nchanges: &mut i32,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIdilateSegmentation";
    let mut fresh = None;
    let Some((seg, o)) = seg_out(g, out, err, WHAT, p, &mut fresh)? else {
        return Ok(Ret::Null);
    };
    let m = DilMask {
        mask,
        frame: maskframe,
        thresh: maskthresh,
    };
    if !dilate_seg_into(g, out, err, seg, o, n_dils, &m, nchanges)? {
        return Ok(Ret::Null);
    }
    Ok(ret_of(fresh))
}

/// FNV-1a (64 bits) of a volume's voxels: whether a step changed the working copy, without a copy.
fn chunk_hash(m: &Mri) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in m.chunk.as_deref().unwrap_or(&[]) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

struct DilMask<'a> {
    mask: Option<&'a Mri>,
    frame: i32,
    thresh: f64,
}

#[allow(clippy::too_many_arguments)]
fn dilate_seg_into(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    seg: &Mri,
    o: &mut Mri,
    n_dils: i32,
    m: &DilMask,
    pnchanges: &mut i32,
) -> Result<bool, Fatal> {
    const WHAT: &str = "MRIdilateSegmentation";
    if mri_dim_mismatch(seg, o, false) != 0 {
        let _ = writeln!(out, "ERROR: MRIdilateSegmentation(): seg/out dim mismatch");
        return Ok(false);
    }
    mri_copy(g, out, err, seg, Some(o))?;
    let mut seg2 = copy_new(g, out, err, seg)?;
    if n_dils == -1 {
        let (mut n, mut nch) = (0, 1);
        while nch != 0 {
            n += 1;
            dilate_seg_into(g, out, err, &seg2, o, 1, m, &mut nch)?;
            let before = chunk_hash(&seg2);
            mri_copy(g, out, err, o, Some(&mut seg2))?;
            if nch != 0 && chunk_hash(&seg2) == before {
                // FS-497: the working copy did not change, so the next step is this one again
                // (FreeSurfer loops forever)
                g.notices.add(
                    &FS_497,
                    format!(
                        "{WHAT}: step {n} changes {nch} voxels that the next step does not see"
                    ),
                );
                let msg = format!(
                    "{WHAT}: step {n} changes {nch} voxels that the next step does not see \
                     (FreeSurfer loops forever)\n"
                );
                log::error_exit(g, err, ERROR_BADPARM, &msg)?;
            }
        }
        *pnchanges = n;
        return Ok(true);
    }
    if n_dils < 1 {
        never_ends(g, err, WHAT, n_dils)?;
    }
    for _ in 1..n_dils {
        dilate_seg_into(g, out, err, &seg2, o, 1, m, pnchanges)?;
        mri_copy(g, out, err, o, Some(&mut seg2))?;
    }
    let (w, h, d) = (seg.vg.width, seg.vg.height, seg.vg.depth);
    let mut nch = 0;
    for c in 0..w {
        for r in 0..h {
            for s in 0..d {
                if seg_label(g, err, WHAT, &seg2, c, r, s)? != 0 {
                    continue;
                }
                if let Some(mk) = m.mask {
                    let mval = f64::from(mri_get_vox_val(g, err, mk, c, r, s, m.frame, 0)?);
                    if mval < m.thresh {
                        continue;
                    }
                }
                let mut nbr = [0i32; 6];
                let mut nn = 0;
                for (dc, dr, ds) in [
                    (-1, 0, 0),
                    (1, 0, 0),
                    (0, -1, 0),
                    (0, 1, 0),
                    (0, 0, -1),
                    (0, 0, 1),
                ] {
                    let (cc, rr, ss) = (c + dc, r + dr, s + ds);
                    if cc < 0 || cc >= w || rr < 0 || rr >= h || ss < 0 || ss >= d {
                        continue;
                    }
                    let id = seg_label(g, err, WHAT, &seg2, cc, rr, ss)?;
                    if id == 0 {
                        continue;
                    }
                    nbr[nn] = id;
                    nn += 1;
                }
                if nn == 0 {
                    continue;
                }
                let (most, _) = most_frequent_int_list(g, &mut nbr[..nn]);
                mri_set_vox_val(g, err, o, c, r, s, 0, most as f32, 0)?;
                nch += 1;
            }
        }
    }
    *pnchanges = nch;
    Ok(true)
}

/// The bounding box of the voxels whose frame-0 byte (FreeSurfer's byte pointer) is `label`,
/// grown by one voxel and clipped to the volume (`[xmin, xmax, ymin, ymax, zmin, zmax]`).
fn label_box(g: &mut Globals, what: &str, m: &Mri, label: i32) -> [i32; 6] {
    let (w, h, d) = (m.vg.width, m.vg.height, m.vg.depth);
    let (mut xmin, mut xmax, mut ymin, mut ymax, mut zmin, mut zmax) =
        (w - 1, 0, h - 1, 0, d - 1, 0);
    let dense = bytes::dense(m, 1);
    if let Some(v) = dense {
        // (the same box from the bytes themselves)
        if let Some(b) = bytes::extent(v, w as usize, h as usize, label) {
            (xmin, xmax) = (b[0] - 1, b[1] + 1);
            (ymin, ymax) = (b[2] - 1, b[3] + 1);
            (zmin, zmax) = (b[4] - 1, b[5] + 1);
        }
    }
    for z in 0..if dense.is_some() { 0 } else { d } {
        for y in 0..h {
            for x in 0..w {
                if i32::from(byte(g, what, m, x, y, z)) == label {
                    xmin = xmin.min(x - 1);
                    xmax = xmax.max(x + 1);
                    ymin = ymin.min(y - 1);
                    ymax = ymax.max(y + 1);
                    zmin = zmin.min(z - 1);
                    zmax = zmax.max(z + 1);
                }
            }
        }
    }
    [
        xmin.max(0),
        xmax.min(w - 1),
        ymin.max(0),
        ymax.min(h - 1),
        zmin.max(0),
        zmax.min(d - 1),
    ]
}

/// `mri_tmp = MRIcopy(mri_dst, mri_tmp)`: allocated the first time.
fn copy_tmp(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    tmp: &mut Option<Mri>,
) -> Result<(), Fatal> {
    match tmp.as_mut() {
        Some(t) => {
            mri_copy(g, out, err, src, Some(t))?;
        }
        None => *tmp = Some(copy_new(g, out, err, src)?),
    }
    Ok(())
}

/// `MRIdilateThreshLabel(mri_src, mri_val, mri_dst, label, niter, thresh)`: see
/// [`mri_dilate_thresh_label_any`] (`mri_val >= thresh`).
#[allow(clippy::too_many_arguments)]
pub fn mri_dilate_thresh_label(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    mri_val: &Mri,
    label: i32,
    niter: i32,
    thresh: i32,
) -> Result<Ret<Mri>, Fatal> {
    mri_dilate_thresh_label_any(g, out, err, p, mri_val, label, niter, thresh, false)
}

/// `MRIdilateInvThreshLabel(mri_src, mri_val, mri_dst, label, niter, thresh)`: see
/// [`mri_dilate_thresh_label_any`] (`mri_val <= thresh`).
#[allow(clippy::too_many_arguments)]
pub fn mri_dilate_inv_thresh_label(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    mri_val: &Mri,
    label: i32,
    niter: i32,
    thresh: i32,
) -> Result<Ret<Mri>, Fatal> {
    mri_dilate_thresh_label_any(g, out, err, p, mri_val, label, niter, thresh, true)
}

/// The two threshold-limited label dilations, on frame 0's bytes (FreeSurfer's byte pointers):
/// `MRIcheckVolDims(mri_src, mri_val)`, the destination a copy of the source (`MRIcopy`); then up
/// to `niter` steps, each on a copy of the destination: in the bounding box of the source's
/// `label` grown by one voxel, each voxel whose `mri_val` byte is at least `thresh` (`inv`: at
/// most) becomes `label` (as a byte) when one of its 27 neighbourhood bytes is `label` (index
/// tables clamp it); for such a voxel the box grows to the last neighbour visited (the box's
/// later rows, columns and slices are visited, its earlier ones only by later rows and slices),
/// and a step that changes no voxel to `label` ends the iterations.
#[allow(clippy::too_many_arguments)]
fn mri_dilate_thresh_label_any(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    mri_val: &Mri,
    label: i32,
    niter: i32,
    thresh: i32,
    inv: bool,
) -> Result<Ret<Mri>, Fatal> {
    let what = if inv {
        "MRIdilateInvThreshLabel"
    } else {
        "MRIdilateThreshLabel"
    };
    let (mut v, _) = Vols::of_pair(p);
    check_dims(g, err, v.a(), mri_val)?;
    v.copy_a(g, out, err)?;
    for m in [v.a(), mri_val, v.dref()] {
        need_voxels(g, err, what, m)?;
    }
    let mut tmp: Option<Mri> = None;
    for _ in 0..niter {
        copy_tmp(g, out, err, v.dref(), &mut tmp)?;
        let t = tmp.as_ref().expect("the copy");
        let [mut xmin, mut xmax, mut ymin, mut ymax, mut zmin, mut zmax] =
            label_box(g, what, v.a(), label);
        let (w, h, d) = (t.vg.width, t.vg.height, t.vg.depth);
        // the copy, the values and the destination byte volumes of one extent and one frame, the
        // copy's index tables clamping: the same steps on their bytes (relay 62 of track C)
        if let Some(n) = dense_bytes(t, w, h, d)
            && dense_bytes(mri_val, w, h, d).is_some()
            && dense_bytes(v.dref(), w, h, d).is_some()
            && tables_clamp(t)
        {
            let tc = &t.chunk.as_ref().expect("voxels")[..n];
            let vc = &mri_val.chunk.as_ref().expect("voxels")[..n];
            let dc = &mut v.d().chunk.as_mut().expect("voxels")[..n];
            let at = |x: i32, y: i32, z: i32| ((z * h + y) * w + x) as usize;
            let mut nadded = 0;
            let mut z = zmin;
            while z <= zmax {
                let mut y = ymin;
                while y <= ymax {
                    let mut x = xmin;
                    while x <= xmax {
                        let mut out_val = tc[at(x, y, z)];
                        let vv = i32::from(vc[at(x, y, z)]);
                        if (!inv && vv >= thresh) || (inv && vv <= thresh) {
                            let (mut xi, mut yi, mut zi) = (0, 0, 0);
                            for z0 in -1..=1 {
                                zi = (z + z0).clamp(0, d - 1);
                                for y0 in -1..=1 {
                                    yi = (y + y0).clamp(0, h - 1);
                                    for x0 in -1..=1 {
                                        xi = (x + x0).clamp(0, w - 1);
                                        if i32::from(tc[at(xi, yi, zi)]) == label {
                                            out_val = label as u8;
                                        }
                                    }
                                }
                            }
                            if i32::from(out_val) == label {
                                xmin = xmin.min(xi);
                                xmax = xmax.max(xi);
                                ymin = ymin.min(yi);
                                ymax = ymax.max(yi);
                                zmin = zmin.min(zi);
                                zmax = zmax.max(zi);
                                if i32::from(dc[at(x, y, z)]) != label {
                                    nadded += 1;
                                }
                            }
                        }
                        dc[at(x, y, z)] = out_val;
                        x += 1;
                    }
                    y += 1;
                }
                z += 1;
            }
            if nadded == 0 {
                break;
            }
            continue;
        }
        let mut nadded = 0;
        let mut z = zmin;
        while z <= zmax {
            let mut y = ymin;
            while y <= ymax {
                let mut x = xmin;
                while x <= xmax {
                    let mut out_val = byte(g, what, t, x, y, z);
                    let vv = i32::from(byte(g, what, mri_val, x, y, z));
                    if (!inv && vv >= thresh) || (inv && vv <= thresh) {
                        let (mut xi, mut yi, mut zi) = (0, 0, 0);
                        for z0 in -1..=1 {
                            zi = index(g, err, what, t, Axis::Z, z + z0)?;
                            for y0 in -1..=1 {
                                yi = index(g, err, what, t, Axis::Y, y + y0)?;
                                for x0 in -1..=1 {
                                    xi = index(g, err, what, t, Axis::X, x + x0)?;
                                    if i32::from(byte(g, what, t, xi, yi, zi)) == label {
                                        out_val = label as u8;
                                    }
                                }
                            }
                        }
                        if i32::from(out_val) == label {
                            xmin = xmin.min(xi);
                            xmax = xmax.max(xi);
                            ymin = ymin.min(yi);
                            ymax = ymax.max(yi);
                            zmin = zmin.min(zi);
                            zmax = zmax.max(zi);
                            if i32::from(byte(g, what, v.dref(), x, y, z)) != label {
                                nadded += 1;
                            }
                        }
                    }
                    put_byte(g, what, v.d(), x, y, z, out_val);
                    x += 1;
                }
                y += 1;
            }
            z += 1;
        }
        if nadded == 0 {
            break;
        }
    }
    // MRIfree(&mri_tmp): an error when no step ran
    mri_free(g, err, &mut tmp);
    Ok(v.done())
}

/// `MRIdilateLabelUchar(mri_src, mri_dst, label, niter)`: on frame 0's bytes; `MRIcheckVolDims`
/// with a destination, the destination a copy of the source; then `niter` steps, each on a copy
/// of the destination: in the bounding box of the source's `label` grown by one voxel, each voxel
/// becomes `label` when it or one of its 27 neighbourhood bytes is `label` (the search stops at
/// the first).
pub fn mri_dilate_label_uchar(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    label: i32,
    niter: i32,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIdilateLabelUchar";
    let (mut v, _) = Vols::of_pair(p);
    if v.has_dst() {
        check_dims(g, err, v.a(), v.dref())?;
    }
    v.copy_a(g, out, err)?;
    need_voxels(g, err, WHAT, v.a())?;
    need_voxels(g, err, WHAT, v.dref())?;
    let mut tmp: Option<Mri> = None;
    for _ in 0..niter {
        copy_tmp(g, out, err, v.dref(), &mut tmp)?;
        let t = tmp.as_ref().expect("the copy");
        let [xmin, xmax, ymin, ymax, zmin, zmax] = label_box(g, WHAT, v.a(), label);
        for z in zmin..=zmax {
            for y in ymin..=ymax {
                for x in xmin..=xmax {
                    let mut out_val = byte(g, WHAT, t, x, y, z);
                    'search: for z0 in -1..=1 {
                        if i32::from(out_val) == label {
                            break;
                        }
                        let zi = index(g, err, WHAT, t, Axis::Z, z + z0)?;
                        for y0 in -1..=1 {
                            if i32::from(out_val) == label {
                                continue 'search;
                            }
                            let yi = index(g, err, WHAT, t, Axis::Y, y + y0)?;
                            for x0 in -1..=1 {
                                if i32::from(out_val) == label {
                                    break;
                                }
                                let xi = index(g, err, WHAT, t, Axis::X, x + x0)?;
                                if i32::from(byte(g, WHAT, t, xi, yi, zi)) == label {
                                    out_val = label as u8;
                                }
                            }
                        }
                    }
                    put_byte(g, WHAT, v.d(), x, y, z, out_val);
                }
            }
        }
    }
    // MRIfree(&mri_tmp): an error when no step ran
    mri_free(g, err, &mut tmp);
    Ok(v.done())
}

/// `MRIdilateLabel(mri_src, mri_dst, label, niter)`: a byte source goes to
/// [`mri_dilate_label_uchar`]. Otherwise as it for every frame, with `float` voxels
/// (`MRIgetVoxVal`, compared with `label` in `double`), the bounding box made from the copy's
/// voxels in any frame, written with `MRIsetVoxVal`.
pub fn mri_dilate_label(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    label: i32,
    niter: i32,
) -> Result<Ret<Mri>, Fatal> {
    let src_type = match &p {
        Pair::New(s) | Pair::Given(s, _) => s.mtype,
        Pair::Same(m) => m.mtype,
    };
    if src_type == MRI_UCHAR {
        if let Pair::Given(s, d) = &p {
            check_dims(g, err, s, d)?;
        }
        return mri_dilate_label_uchar(g, out, err, p, label, niter);
    }
    let (mut v, _) = Vols::of_pair(p);
    if v.has_dst() {
        check_dims(g, err, v.a(), v.dref())?;
    }
    v.copy_a(g, out, err)?;
    let lab = f64::from(label);
    let nf = v.a().nframes;
    let mut tmp: Option<Mri> = None;
    for _ in 0..niter {
        copy_tmp(g, out, err, v.dref(), &mut tmp)?;
        let t = tmp.as_ref().expect("the copy");
        let (w, h, d) = (t.vg.width, t.vg.height, t.vg.depth);
        let (mut xmin, mut xmax, mut ymin, mut ymax, mut zmin, mut zmax) =
            (w - 1, 0, h - 1, 0, d - 1, 0);
        for f in 0..nf {
            for z in 0..d {
                for y in 0..h {
                    for x in 0..w {
                        if f64::from(mri_get_vox_val(g, err, t, x, y, z, f, 0)?) == lab {
                            xmin = xmin.min(x - 1);
                            xmax = xmax.max(x + 1);
                            ymin = ymin.min(y - 1);
                            ymax = ymax.max(y + 1);
                            zmin = zmin.min(z - 1);
                            zmax = zmax.max(z + 1);
                        }
                    }
                }
            }
        }
        let (xmin, xmax, ymin, ymax) = (xmin.max(0), xmax.min(w - 1), ymin.max(0), ymax.min(h - 1));
        let (zmin, zmax) = (zmin.max(0), zmax.min(d - 1));
        for f in 0..nf {
            for z in zmin..=zmax {
                for y in ymin..=ymax {
                    for x in xmin..=xmax {
                        let mut out_val = f64::from(mri_get_vox_val(g, err, t, x, y, z, f, 0)?);
                        'search: for z0 in -1..=1 {
                            if out_val == lab {
                                break;
                            }
                            let zi = index(g, err, "MRIdilateLabel", t, Axis::Z, z + z0)?;
                            for y0 in -1..=1 {
                                if out_val == lab {
                                    continue 'search;
                                }
                                let yi = index(g, err, "MRIdilateLabel", t, Axis::Y, y + y0)?;
                                for x0 in -1..=1 {
                                    if out_val == lab {
                                        break;
                                    }
                                    let xi = index(g, err, "MRIdilateLabel", t, Axis::X, x + x0)?;
                                    let val =
                                        f64::from(mri_get_vox_val(g, err, t, xi, yi, zi, f, 0)?);
                                    if val == lab {
                                        out_val = lab;
                                        break;
                                    }
                                }
                            }
                        }
                        mri_set_vox_val(g, err, v.d(), x, y, z, f, out_val as f32, 0)?;
                    }
                }
            }
        }
    }
    // MRIfree(&mri_tmp): an error when no step ran
    mri_free(g, err, &mut tmp);
    Ok(v.done())
}

/// `MRIopenN(mri_src, mri_dst, order)`: `order` erosions ([`mri_erode`], the first into a new
/// volume, the others in place), then `order` dilations ([`mri_dilate`], the first into the
/// destination, the others in place).
pub fn mri_open_n(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    order: i32,
) -> Result<Ret<Mri>, Fatal> {
    morph2(g, out, err, p, order, true)
}

/// `MRIopen(mri_src, mri_dst)`: [`mri_erode`] into a new volume, then [`mri_dilate`] into the
/// destination.
pub fn mri_open(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    morph2(g, out, err, p, 1, true)
}

/// `MRIclose(mri_src, mri_dst)`: [`mri_dilate`] into a new volume, then [`mri_erode`] into the
/// destination.
pub fn mri_close(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    morph2(g, out, err, p, 1, false)
}

type Morph = fn(&mut Globals, &mut dyn Write, &mut dyn Write, Pair) -> Result<Ret<Mri>, Fatal>;

/// An opening (`open`: erosions then dilations) or closing of `order` steps each.
fn morph2(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    order: i32,
    open: bool,
) -> Result<Ret<Mri>, Fatal> {
    let (first, second): (Morph, Morph) = if open {
        (mri_erode, mri_dilate)
    } else {
        (mri_dilate, mri_erode)
    };
    let (src, dst): (&Mri, Option<&mut Mri>) = match p {
        Pair::New(s) => (s, None),
        Pair::Given(s, d) => (s, Some(d)),
        Pair::Same(m) => {
            // the source is read first (into a new volume), then written as the destination
            let mut tmp = first(g, out, err, Pair::New(m))?
                .into_new()
                .expect("a new volume");
            for _ in 1..order {
                first(g, out, err, Pair::Same(&mut tmp))?;
            }
            second(g, out, err, Pair::Given(&tmp, m))?;
            for _ in 1..order {
                second(g, out, err, Pair::Same(m))?;
            }
            return Ok(Ret::Given);
        }
    };
    let mut tmp = first(g, out, err, Pair::New(src))?
        .into_new()
        .expect("a new volume");
    for _ in 1..order {
        first(g, out, err, Pair::Same(&mut tmp))?;
    }
    match dst {
        Some(d) => {
            second(g, out, err, Pair::Given(&tmp, d))?;
            for _ in 1..order {
                second(g, out, err, Pair::Same(d))?;
            }
            Ok(Ret::Given)
        }
        None => {
            let r = second(g, out, err, Pair::New(&tmp))?;
            let Ret::New(mut d) = r else {
                return Ok(r);
            };
            for _ in 1..order {
                second(g, out, err, Pair::Same(&mut d))?;
            }
            Ok(Ret::New(d))
        }
    }
}

/// `MRIdilate6(mri_src, mri_dst)`: frame 0; each voxel the largest of its 6 face neighbours and
/// itself (from -1e10 as a `float`; the voxel itself read twice, as FreeSurfer's loop does; the
/// index tables clamp at the faces), written with `MRIsetVoxVal`. Without a destination a clone of
/// the source (`MRIclone`); `MRIcheckVolDims`. In place, voxels already written are read as
/// FreeSurfer's single pass reads them.
pub fn mri_dilate6(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIdilate6";
    let (mut v, _) = Vols::of_pair(p);
    clone_into(g, out, err, &mut v)?;
    check_dims(g, err, v.a(), v.dref())?;
    let (w, h, d) = (v.a().vg.width, v.a().vg.height, v.a().vg.depth);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let mut xi = index(g, err, WHAT, v.a(), Axis::X, x)?;
                let mut yi = index(g, err, WHAT, v.a(), Axis::Y, y)?;
                let mut max_val = -1e10f32;
                for z1 in -1..=1 {
                    let zi = index(g, err, WHAT, v.a(), Axis::Z, z + z1)?;
                    let val = getv(g, err, &v, true, xi, yi, zi, 0)?;
                    if val > max_val {
                        max_val = val;
                    }
                }
                let zi = index(g, err, WHAT, v.a(), Axis::Z, z)?;
                for y1 in [-1, 1] {
                    yi = index(g, err, WHAT, v.a(), Axis::Y, y + y1)?;
                    let val = getv(g, err, &v, true, xi, yi, zi, 0)?;
                    if val > max_val {
                        max_val = val;
                    }
                }
                yi = index(g, err, WHAT, v.a(), Axis::Y, y)?;
                // FreeSurfer's test here looks at the finished y loop's counter: x1 = 0 is read too
                for x1 in -1..=1 {
                    xi = index(g, err, WHAT, v.a(), Axis::X, x + x1)?;
                    let val = getv(g, err, &v, true, xi, yi, zi, 0)?;
                    if val > max_val {
                        max_val = val;
                    }
                }
                setv(g, err, &mut v, x, y, z, 0, max_val)?;
            }
        }
    }
    Ok(v.done())
}

/// `MRIreplaceList(seg, srclist, targlist, nlist, mask, out)`: frame 0; each label (truncated to
/// an `int`, FS-12) found in `srclist` becomes the `targlist` entry at the same place (the first
/// match), others stay, and voxels where the mask is below 0.5 keep their label. Without `out`,
/// one frame of `MRI_INT` with the segmentation's header and pulse parameters; `out` of other
/// dimensions: `ERROR: MRIreplaceList(): seg/out dim mismatch`, a byte `out` with a target above
/// 255: `ERROR: MRIreplaceList(): output is UCHAR, but target is > 255` (both on standard output,
/// `NULL`). `nlist` is the shorter list's length.
pub fn mri_replace_list(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    srclist: &[i32],
    targlist: &[i32],
    mask: Option<&Mri>,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIreplaceList";
    let nlist = srclist.len().min(targlist.len());
    let (mut v, _) = Vols::of_pair(p);
    if !v.has_dst() {
        let s = v.a();
        let mut d =
            mri_alloc_sequence(g, out, err, s.vg.width, s.vg.height, s.vg.depth, MRI_INT, 1)?;
        mri_copy_header(g, out, err, v.a(), Some(&mut d))?;
        mri_copy_pulse_parameters(v.a(), &mut d);
        v.fresh = Some(d);
    }
    if mri_dim_mismatch(v.a(), v.dref(), false) != 0 {
        let _ = writeln!(out, "ERROR: MRIreplaceList(): seg/out dim mismatch");
        return Ok(v.null());
    }
    if v.dref().mtype == MRI_UCHAR && targlist[..nlist].iter().any(|&t| t > 255) {
        let _ = writeln!(
            out,
            "ERROR: MRIreplaceList(): output is UCHAR, but target is > 255"
        );
        return Ok(v.null());
    }
    let (w, h, d) = (v.a().vg.width, v.a().vg.height, v.a().vg.depth);
    for c in 0..w {
        for r in 0..h {
            for s in 0..d {
                let segid = seg_label(g, err, WHAT, v.a(), c, r, s)?;
                if let Some(m) = mask
                    && mri_get_vox_val(g, err, m, c, r, s, 0, 0)? < 0.5
                {
                    setv(g, err, &mut v, c, r, s, 0, segid as f32)?;
                    continue;
                }
                let val = match srclist[..nlist].iter().position(|&x| x == segid) {
                    Some(n) => targlist[n],
                    None => segid,
                };
                setv(g, err, &mut v, c, r, s, 0, val as f32)?;
            }
        }
    }
    Ok(v.done())
}

/// `MRIreplaceValuesOnly(mri_src, mri_dst, in_val, out_val)`: `MRIcheckVolDims`; without a
/// destination a clone (zeros). Two byte volumes go to `MRIreplaceValuesUchar` with `in_val` and
/// `out_val` rounded (`nint`) to bytes; otherwise each voxel of each frame `FEQUAL` to `in_val`
/// (the `float` difference below `FLT_EPSILON`) is written as `out_val`, the others left as they
/// are in the destination.
pub fn mri_replace_values_only(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    in_val: f32,
    out_val: f32,
) -> Result<Ret<Mri>, Fatal> {
    let (mut v, _) = Vols::of_pair(p);
    if v.has_dst() {
        check_dims(g, err, v.a(), v.dref())?;
    }
    clone_into(g, out, err, &mut v)?;
    if v.a().mtype == MRI_UCHAR && v.dref().mtype == MRI_UCHAR {
        let iv = nint(g, f64::from(in_val)) as u8;
        let ov = nint(g, f64::from(out_val)) as u8;
        return v.with_pair(|pp| mri_replace_values_uchar(g, out, err, pp, iv, ov));
    }
    let (w, h, d, nf) = (
        v.a().vg.width,
        v.a().vg.height,
        v.a().vg.depth,
        v.a().nframes,
    );
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                for f in 0..nf {
                    let val = getv(g, err, &v, true, x, y, z, f)?;
                    if fequal(val, in_val) {
                        setv(g, err, &mut v, x, y, z, f, out_val)?;
                    }
                }
            }
        }
    }
    Ok(v.done())
}

/// `MRImaskDifferentGeometry(mri_src, mri_mask, mri_dst, mask, out_val)`: each voxel of the
/// source (x outermost) is mapped into the mask by `MRIgetVoxelToVoxelXform(src, mask)` (a
/// `float` product, rounded with `nint`); where the mask's voxel there (frame 0, rounded) is
/// `mask`, or the point is outside the mask (as `mask`), every frame of the destination gets
/// `out_val`, else the source's voxel. Without a destination a clone of the source.
pub fn mri_mask_different_geometry(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    mri_mask: &Mri,
    mask: i32,
    out_val: f32,
) -> Result<Ret<Mri>, Fatal> {
    let (mut v, _) = Vols::of_pair(p);
    let m = mri_get_voxel_to_voxel_xform(g, out, err, v.a(), mri_mask)?;
    clone_into(g, out, err, &mut v)?;
    let mut v1 = Matrix::real(4, 1);
    let mut v2 = Matrix::real(4, 1);
    v1.set_relt(4, 1, 1.0);
    v2.set_relt(4, 1, 1.0);
    let (w, h, d, nf) = (
        v.dref().vg.width,
        v.dref().vg.height,
        v.dref().vg.depth,
        v.dref().nframes,
    );
    for x in 0..w {
        v1.set_relt(1, 1, x as f32);
        for y in 0..h {
            v1.set_relt(2, 1, y as f32);
            for z in 0..d {
                v1.set_relt(3, 1, z as f32);
                matrix_multiply(g, out, err, m.as_ref(), Some(&v1), Some(&mut v2))?;
                let xd = nint(g, f64::from(v2.relt(1, 1)));
                let yd = nint(g, f64::from(v2.relt(2, 1)));
                let zd = nint(g, f64::from(v2.relt(3, 1)));
                let (mw, mh, md) = (mri_mask.vg.width, mri_mask.vg.height, mri_mask.vg.depth);
                let mask_val = if xd < 0 || xd >= mw || yd < 0 || yd >= mh || zd < 0 || zd >= md {
                    mask
                } else {
                    let mv = mri_get_vox_val(g, err, mri_mask, xd, yd, zd, 0, 0)?;
                    nint(g, f64::from(mv))
                };
                for f in 0..nf {
                    let val = if mask_val == mask {
                        out_val
                    } else {
                        getv(g, err, &v, true, x, y, z, f)?
                    };
                    setv(g, err, &mut v, x, y, z, f, val)?;
                }
            }
        }
    }
    Ok(v.done())
}

/// `MRImask(mri_src, mri_mask, mri_dst, mask, out_val)`: the environment's
/// `FS_MRIMASK_ALLOW_DIFF_GEOM` (`sscanf`'s `%d`; 1 without it; `MRImask(): AllowDiffGeom = <n>`
/// on standard output when `Gdiag` is above 0). When the two geometries differ
/// (`vg_isNotEqualThresh` at 1e-4): `INFO: MRImask() using MRImaskDifferentGeometry()` and
/// [`mri_mask_different_geometry`], or with it 0 `INFO: MRImask(): geometries differ but not using
/// MRImaskDifferentGeometry() ` and on. Then `MRIcheckVolDims(src, mask)`, a clone without a
/// destination, a destination of another type: `MRImask: src and dst must be same type`
/// (`ERROR_UNSUPPORTED`, `NULL`); each voxel where the mask (frame 0, truncated to an `int`,
/// FS-12) is `mask` gets `out_val` in every frame, the others the source's voxel.
#[allow(clippy::too_many_arguments)]
pub fn mri_mask(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    p: Pair,
    mri_mask: &Mri,
    mask: i32,
    out_val: f32,
) -> Result<Ret<Mri>, Fatal> {
    let mut allow = 1;
    if let Some(a) = env.get("FS_MRIMASK_ALLOW_DIFF_GEOM") {
        let mut st = cscan::Bytes::new(a.as_encoded_bytes());
        if let Some(n) = cscan::Call::new().i32(&mut st, &mut g.errno) {
            allow = n;
        }
    }
    if g.gdiag > 0 {
        let _ = writeln!(out, "MRImask(): AllowDiffGeom = {allow}");
    }
    let src_vg = match &p {
        Pair::New(s) | Pair::Given(s, _) => &s.vg,
        Pair::Same(m) => &m.vg,
    };
    let mut vg_src = VolGeom::default();
    let mut vg_mask = VolGeom::default();
    get_vol_geom(src_vg, &mut vg_src);
    get_vol_geom(&mri_mask.vg, &mut vg_mask);
    if vg_is_not_equal_thresh(&vg_src, &vg_mask, 1e-4) != 0 {
        if allow != 0 {
            let _ = writeln!(out, "INFO: MRImask() using MRImaskDifferentGeometry()");
            return mri_mask_different_geometry(g, out, err, p, mri_mask, mask, out_val);
        }
        let _ = writeln!(
            out,
            "INFO: MRImask(): geometries differ but not using MRImaskDifferentGeometry() "
        );
        let _ = out.flush();
    }
    let (mut v, _) = Vols::of_pair(p);
    check_dims(g, err, v.a(), mri_mask)?;
    clone_into(g, out, err, &mut v)?;
    if v.a().mtype != v.dref().mtype {
        log::error_printf(
            g,
            err,
            ERROR_UNSUPPORTED,
            "MRImask: src and dst must be same type",
        );
        return Ok(v.null());
    }
    if !mask_plain(g, &mut v, mri_mask, mask, out_val) {
        mask_voxels(g, err, &mut v, mri_mask, mask, out_val)?;
    }
    Ok(v.done())
}

/// `MRImask`'s loop over the voxels, through `MRIgetVoxVal` and `MRIsetVoxVal`.
fn mask_voxels(
    g: &mut Globals,
    err: &mut dyn Write,
    v: &mut Vols,
    mri_mask: &Mri,
    mask: i32,
    out_val: f32,
) -> Result<(), Fatal> {
    const WHAT: &str = "MRImask";
    let (w, h, d, nf) = (
        v.a().vg.width,
        v.a().vg.height,
        v.a().vg.depth,
        v.a().nframes,
    );
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let mv = mri_get_vox_val(g, err, mri_mask, x, y, z, 0, 0)?;
                let mask_val = int_of(g, WHAT, f64::from(mv));
                for f in 0..nf {
                    let val = if mask_val == mask {
                        out_val
                    } else {
                        getv(g, err, v, true, x, y, z, f)?
                    };
                    setv(g, err, v, x, y, z, f, val)?;
                }
            }
        }
    }
    Ok(())
}

/// [`mask_voxels`] straight on the buffers (relay 60 of track C, speed only: about 1.4 s through
/// the voxel functions on a 256^3 volume): when the source and the destination are the same
/// [`PlainVoxels`] layout (bytes, shorts, unsigned shorts or `float`s; the source's value then
/// stored back is its own bytes), the mask a [`PlainVoxels`] volume of their width, height and
/// depth (an integer mask's value is its own `int`; a `float` mask's goes through [`int_of`], its
/// notices in the same order) and `out_val` a value the destination stores without a notice (not
/// NaN for an integer type): the same bytes and notices. `false`, with nothing done, otherwise.
fn mask_plain(g: &mut Globals, v: &mut Vols, mri_mask: &Mri, mask: i32, out_val: f32) -> bool {
    const WHAT: &str = "MRImask";
    let (src, _, dst) = v.split();
    let Some(pd) = PlainVoxels::of(dst) else {
        return false;
    };
    let (w, h, d, nf) = (dst.vg.width, dst.vg.height, dst.vg.depth, dst.nframes);
    let size = match dst.mtype {
        MRI_UCHAR => 1usize,
        MRI_SHORT | MRI_USHRT => 2,
        MRI_FLOAT => 4,
        _ => return false,
    };
    if size != 4 && out_val.is_nan() {
        return false;
    }
    if let Some(s) = src {
        let same = (s.vg.width, s.vg.height, s.vg.depth, s.nframes) == (w, h, d, nf);
        if !same || s.mtype != dst.mtype || PlainVoxels::of(s).is_none() {
            return false;
        }
    }
    let mk = match mri_mask.mtype {
        MRI_UCHAR => 1usize,
        MRI_SHORT | MRI_USHRT => 2,
        MRI_FLOAT => 4,
        _ => return false,
    };
    let same = (mri_mask.vg.width, mri_mask.vg.height, mri_mask.vg.depth) == (w, h, d);
    if !same || PlainVoxels::of(mri_mask).is_none() {
        return false;
    }
    let Some(mc) = mri_mask.chunk.as_deref() else {
        return false;
    };
    let mtype = mri_mask.mtype;
    let nvox = (w as usize) * (h as usize) * (d as usize);
    // the bytes `out_val` is stored as (written by `set_plain` at the first masked voxel)
    let mut out_bytes: Option<[u8; 4]> = None;
    for i in 0..nvox {
        let o = i * mk;
        let mask_val = match mtype {
            MRI_UCHAR => i32::from(mc[o]),
            MRI_SHORT => i32::from(i16::from_le_bytes([mc[o], mc[o + 1]])),
            MRI_USHRT => i32::from(u16::from_le_bytes([mc[o], mc[o + 1]])),
            _ => {
                let b: [u8; 4] = mc[o..o + 4].try_into().expect("four bytes");
                int_of(g, WHAT, f64::from(f32::from_le_bytes(b)))
            }
        };
        if mask_val == mask {
            for f in 0..nf as usize {
                let o = (f * nvox + i) * size;
                match out_bytes {
                    Some(b) => {
                        dst.chunk.as_mut().expect("voxels")[o..o + size].copy_from_slice(&b[..size])
                    }
                    None => {
                        let (x, y, z) = (
                            (i % w as usize) as i32,
                            ((i / w as usize) % h as usize) as i32,
                            (i / (w as usize * h as usize)) as i32,
                        );
                        let done = set_plain(g, dst, &pd, x, y, z, f as i32, out_val);
                        debug_assert!(done, "a value set_plain stores");
                        let mut b = [0u8; 4];
                        b[..size]
                            .copy_from_slice(&dst.chunk.as_ref().expect("voxels")[o..o + size]);
                        out_bytes = Some(b);
                    }
                }
            }
        } else if let Some(s) = src {
            let (sc, dc) = (
                s.chunk.as_deref().expect("voxels"),
                dst.chunk.as_mut().expect("voxels"),
            );
            for f in 0..nf as usize {
                let o = (f * nvox + i) * size;
                dc[o..o + size].copy_from_slice(&sc[o..o + size]);
            }
        }
    }
    true
}

/// `MRInMask(mask)`: the number of voxels of every frame above 0.5 (`double`).
pub fn mri_n_mask(g: &mut Globals, err: &mut dyn Write, mask: &Mri) -> Result<i32, Fatal> {
    let mut n = 0;
    for c in 0..mask.vg.width {
        for r in 0..mask.vg.height {
            for s in 0..mask.vg.depth {
                for f in 0..mask.nframes {
                    if f64::from(mri_get_vox_val(g, err, mask, c, r, s, f, 0)?) > 0.5 {
                        n += 1;
                    }
                }
            }
        }
    }
    Ok(n)
}

/// C's conversion of a `float` to a byte through a 32-bit integer (x86-64's `cvttss2si`, the low
/// byte): FS-494 beyond 0 to 255 or for NaN (clamped by default, NaN to 0).
fn byte_of(g: &mut Globals, what: &str, x: f32) -> u8 {
    if (0.0..256.0).contains(&x) {
        return x as u8;
    }
    g.notices
        .add(&FS_494, format!("{what}: the value {x} stored as a byte"));
    if g.notices.reproduce() {
        let i = if x.is_nan() || x >= 2_147_483_648.0 || x < -2_147_483_648.0 {
            i32::MIN
        } else {
            x as i32
        };
        return i as u8;
    }
    if x.is_nan() || x < 0.0 { 0 } else { 255 }
}

/// `MRIthresholdMask(mri_src, mri_mask, mri_dst, mask_threshold, out_val)`:
/// `MRIcheckVolDims(src, mask)`, a clone without a destination. Two byte volumes: frame 0's bytes
/// (FreeSurfer's byte pointers), the source's byte where the mask's byte is at least the threshold
/// (`float` comparison), else `out_val` as a byte (FS-494). Otherwise frame 0 as `float`s
/// (`MRIgetVoxVal`), `out_val` where the mask is below the threshold, written with
/// `MRIsetVoxVal`.
pub fn mri_threshold_mask(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    mri_mask: &Mri,
    mask_threshold: f32,
    out_val: f32,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIthresholdMask";
    let (mut v, _) = Vols::of_pair(p);
    check_dims(g, err, v.a(), mri_mask)?;
    clone_into(g, out, err, &mut v)?;
    let (w, h, d) = (v.a().vg.width, v.a().vg.height, v.a().vg.depth);
    if v.a().mtype == MRI_UCHAR && mri_mask.mtype == MRI_UCHAR {
        for m in [v.a(), mri_mask, v.dref()] {
            need_voxels(g, err, WHAT, m)?;
        }
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let val = byte(g, WHAT, v.a(), x, y, z);
                    let mval = byte(g, WHAT, mri_mask, x, y, z);
                    let o = if f32::from(mval) >= mask_threshold {
                        val
                    } else {
                        byte_of(g, WHAT, out_val)
                    };
                    put_byte(g, WHAT, v.d(), x, y, z, o);
                }
            }
        }
    } else {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let mut fval = getv(g, err, &v, true, x, y, z, 0)?;
                    let fmask = mri_get_vox_val(g, err, mri_mask, x, y, z, 0, 0)?;
                    if fmask < mask_threshold {
                        fval = out_val;
                    }
                    setv(g, err, &mut v, x, y, z, 0, fval)?;
                }
            }
        }
    }
    Ok(v.done())
}

/// `MRIgrowLabel(mri, mri_filled, in_label, out_label)`: on frame 0's bytes. For `in_label` not
/// 0 the box of its voxels; for 0 the box of the voxels not 0, every voxel on or outside the box's
/// faces filled with `out_label` first. Then passes over the box until one fills nothing: each
/// neighbour (of 27, in the volume) of a filled voxel that is `in_label` in `mri` and not yet
/// filled is filled; after each pass `<n> voxels filled, total = <t>.` on standard error.
/// `MRIcheckVolDims(mri, mri_filled)`. `NO_ERROR`.
pub fn mri_grow_label(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    filled: &mut Mri,
    in_label: i32,
    out_label: i32,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRIgrowLabel";
    check_dims(g, err, mri, filled)?;
    need_voxels(g, err, WHAT, mri)?;
    need_voxels(g, err, WHAT, filled)?;
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let mut total = 0;
    let (mut xmin, mut ymin, mut zmin, mut xmax, mut ymax, mut zmax) = (w, h, d, 0, 0, 0);
    let mut see = |x: i32, y: i32, z: i32| {
        xmax = xmax.max(x);
        ymax = ymax.max(y);
        zmax = zmax.max(z);
        xmin = xmin.min(x);
        ymin = ymin.min(y);
        zmin = zmin.min(z);
    };
    let ob = out_label as u8;
    if in_label != 0 {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if i32::from(byte(g, WHAT, mri, x, y, z)) == in_label {
                        see(x, y, z);
                    }
                }
            }
        }
    } else {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if byte(g, WHAT, mri, x, y, z) != 0 {
                        see(x, y, z);
                    }
                }
            }
        }
    }
    if in_label == 0 {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if z <= zmin || z >= zmax || y <= ymin || y >= ymax || x <= xmin || x >= xmax {
                        total += 1;
                        put_byte(g, WHAT, filled, x, y, z, ob);
                    }
                }
            }
        }
    }
    loop {
        let mut nfilled = 0;
        for z in zmin..=zmax {
            for y in ymin..=ymax {
                for x in xmin..=xmax {
                    if i32::from(byte(g, WHAT, filled, x, y, z)) != out_label {
                        continue;
                    }
                    for zk in -1..=1 {
                        let zi = z + zk;
                        if zi < 0 || zi >= d {
                            continue;
                        }
                        for yk in -1..=1 {
                            let yi = y + yk;
                            if yi < 0 || yi >= h {
                                continue;
                            }
                            for xk in -1..=1 {
                                let xi = x + xk;
                                if xi < 0 || xi >= w {
                                    continue;
                                }
                                if i32::from(byte(g, WHAT, mri, xi, yi, zi)) == in_label
                                    && i32::from(byte(g, WHAT, filled, xi, yi, zi)) != out_label
                                {
                                    nfilled += 1;
                                    put_byte(g, WHAT, filled, xi, yi, zi, ob);
                                }
                            }
                        }
                    }
                }
            }
        }
        total += nfilled;
        let _ = writeln!(err, "{nfilled} voxels filled, total = {total}.");
        if nfilled <= 0 {
            break;
        }
    }
    Ok(NO_ERROR)
}

/// `MRIturnOnFG(mri, mri_fg, mri_bg)`: on frame 0's bytes; each voxel of `mri` where the
/// foreground is above 0 takes the foreground's byte; then each voxel where the foreground is 0
/// and `mri` is above 0 becomes 0 in `mri` and 1 in the background. `MRIcheckVolDims(mri, fg)`.
pub fn mri_turn_on_fg(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    fg: &Mri,
    bg: &mut Mri,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRIturnOnFG";
    check_dims(g, err, mri, fg)?;
    for m in [&*mri, fg, &*bg] {
        need_voxels(g, err, WHAT, m)?;
    }
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let f = byte(g, WHAT, fg, x, y, z);
                if f > 0 {
                    put_byte(g, WHAT, mri, x, y, z, f);
                }
            }
        }
    }
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                if byte(g, WHAT, fg, x, y, z) == 0 && byte(g, WHAT, mri, x, y, z) > 0 {
                    put_byte(g, WHAT, mri, x, y, z, 0);
                    put_byte(g, WHAT, bg, x, y, z, 1);
                }
            }
        }
    }
    Ok(NO_ERROR)
}

/// `findLabel(mri, x, y, z)`: the most frequent byte above `WM_MIN_VAL` (the lowest of a tie) in
/// the cube of half-width 1 around the voxel (in the volume), the half-width grown to 4 while
/// none is found; 0 when none.
fn find_label(g: &mut Globals, m: &Mri, x: i32, y: i32, z: i32) -> u8 {
    const WHAT: &str = "MRIturnOffBG";
    let (w, h, d) = (m.vg.width, m.vg.height, m.vg.depth);
    let mut whalf = 1;
    loop {
        let mut counts = [0i32; 256];
        for zk in -whalf..=whalf {
            let zi = z + zk;
            if zi < 0 || zi >= d {
                continue;
            }
            for yk in -whalf..=whalf {
                let yi = y + yk;
                if yi < 0 || yi >= h {
                    continue;
                }
                for xk in -whalf..=whalf {
                    let xi = x + xk;
                    if xi < 0 || xi >= w {
                        continue;
                    }
                    let label = byte(g, WHAT, m, xi, yi, zi);
                    if i32::from(label) <= WM_MIN_VAL {
                        continue;
                    }
                    counts[usize::from(label)] += 1;
                }
            }
        }
        let (mut max_count, mut max_label) = (0, 0usize);
        for (label, &c) in counts.iter().enumerate() {
            if c > max_count {
                max_count = c;
                max_label = label;
            }
        }
        whalf += 1;
        if !(max_count == 0 && whalf < 5) {
            return max_label as u8;
        }
    }
}

/// `MRIturnOffBG(mri, mri_bg)`: on frame 0's bytes; each voxel where the background is above 0
/// becomes 0; then each voxel 0 in both takes [`find_label`]'s label (voxels already relabelled
/// count for the later ones). `MRIcheckVolDims(mri, bg)`. `NO_ERROR`.
pub fn mri_turn_off_bg(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    bg: &Mri,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRIturnOffBG";
    check_dims(g, err, mri, bg)?;
    need_voxels(g, err, WHAT, mri)?;
    need_voxels(g, err, WHAT, bg)?;
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                if byte(g, WHAT, bg, x, y, z) > 0 {
                    put_byte(g, WHAT, mri, x, y, z, 0);
                }
            }
        }
    }
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                if byte(g, WHAT, bg, x, y, z) == 0 && byte(g, WHAT, mri, x, y, z) == 0 {
                    let l = find_label(g, mri, x, y, z);
                    put_byte(g, WHAT, mri, x, y, z, l);
                }
            }
        }
    }
    Ok(NO_ERROR)
}

/// `MRIcopyLabel(mri_src, mri_dst, label)`: frame 0; each voxel of the source that is `label`
/// set to `label` in the destination; the number of them. Two byte volumes through the byte
/// pointers (`label` stored as a byte); otherwise `MRIgetVoxVal(src) == label` with `label` as a
/// `float`, written with `MRIsetVoxVal`. `MRIcheckVolDims`.
pub fn mri_copy_label(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    dst: &mut Mri,
    label: i32,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRIcopyLabel";
    check_dims(g, err, src, dst)?;
    let (w, h, d) = (src.vg.width, src.vg.height, src.vg.depth);
    let mut nvox = 0;
    if src.mtype == MRI_UCHAR && dst.mtype == MRI_UCHAR {
        need_voxels(g, err, WHAT, src)?;
        need_voxels(g, err, WHAT, dst)?;
        // two byte volumes of one extent and one frame: their bytes straight (relay 62 of track C)
        if let Some(n) = dense_bytes(src, w, h, d)
            && dense_bytes(dst, w, h, d).is_some()
        {
            let sc = &src.chunk.as_ref().expect("voxels")[..n];
            let dc = &mut dst.chunk.as_mut().expect("voxels")[..n];
            for (s, o) in sc.iter().zip(dc.iter_mut()) {
                if i32::from(*s) == label {
                    *o = label as u8;
                    nvox += 1;
                }
            }
            return Ok(nvox);
        }
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if i32::from(byte(g, WHAT, src, x, y, z)) == label {
                        put_byte(g, WHAT, dst, x, y, z, label as u8);
                        nvox += 1;
                    }
                }
            }
        }
    } else {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if mri_get_vox_val(g, err, src, x, y, z, 0, 0)? == label as f32 {
                        mri_set_vox_val(g, err, dst, x, y, z, 0, label as f32, 0)?;
                        nvox += 1;
                    }
                }
            }
        }
    }
    Ok(nvox)
}

/// `MRItotalVoxelsOn(mri, thresh)`: the voxels of every frame at least `thresh` (as a `float`).
pub fn mri_total_voxels_on(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    thresh: i32,
) -> Result<i32, Fatal> {
    let mut n = 0;
    for f in 0..mri.nframes {
        for z in 0..mri.vg.depth {
            for y in 0..mri.vg.height {
                for x in 0..mri.vg.width {
                    if mri_get_vox_val(g, err, mri, x, y, z, f, 0)? >= thresh as f32 {
                        n += 1;
                    }
                }
            }
        }
    }
    Ok(n)
}

/// `MRIvoxelsInLabel(mri, label)`: the voxels of frame 0 whose value rounds (`nint`) to `label`.
pub fn mri_voxels_in_label(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    label: i32,
) -> Result<i32, Fatal> {
    if let Some(v) = bytes::dense(mri, 1) {
        return Ok(bytes::count(v, label));
    }
    let mut n = 0;
    for z in 0..mri.vg.depth {
        for y in 0..mri.vg.height {
            for x in 0..mri.vg.width {
                let v = mri_get_vox_val(g, err, mri, x, y, z, 0, 0)?;
                if nint(g, f64::from(v)) == label {
                    n += 1;
                }
            }
        }
    }
    Ok(n)
}

/// `MRInot(mri_src, mri_dst)`: frame 0 (x outermost); 1 where the voxel rounds (`nint`) to 0,
/// else 0. `MRIcheckVolDims`; a clone without a destination.
pub fn mri_not(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    let (mut v, _) = Vols::of_pair(p);
    if v.has_dst() {
        check_dims(g, err, v.a(), v.dref())?;
    }
    clone_into(g, out, err, &mut v)?;
    let (w, h, d) = (v.a().vg.width, v.a().vg.height, v.a().vg.depth);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let val = getv(g, err, &v, true, x, y, z, 0)?;
                let o = nint(g, f64::from(val)) == 0;
                setv(g, err, &mut v, x, y, z, 0, f32::from(u8::from(o)))?;
            }
        }
    }
    Ok(v.done())
}

/// `MRIcopyLabeledVoxels(mri_src, mri_labeled, mri_dst, label)`: frame 0; where the labelled
/// volume is `label` (as a `float`), the source's voxel written into the destination; the number
/// of them. `MRIcheckVolDims(src, labeled)`.
pub fn mri_copy_labeled_voxels(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    labeled: &Mri,
    dst: &mut Mri,
    label: i32,
) -> Result<i32, Fatal> {
    check_dims(g, err, src, labeled)?;
    let mut n = 0;
    for z in 0..src.vg.depth {
        for y in 0..src.vg.height {
            for x in 0..src.vg.width {
                if mri_get_vox_val(g, err, labeled, x, y, z, 0, 0)? == label as f32 {
                    let val = mri_get_vox_val(g, err, src, x, y, z, 0, 0)?;
                    mri_set_vox_val(g, err, dst, x, y, z, 0, val, 0)?;
                    n += 1;
                }
            }
        }
    }
    Ok(n)
}

/// `MRIsetLabelValues(mri_src, mri_label, mri_dst, label, val)`: `MRIcheckVolDims(src, label)`,
/// the destination a copy of the source (`MRIcopy`); frame 0's voxels (x outermost) where the
/// label volume (truncated to an `int`, FS-12) is `label` set to `val`.
pub fn mri_set_label_values(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    mri_label: &Mri,
    label: i32,
    val: f32,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRIsetLabelValues";
    let (mut v, _) = Vols::of_pair(p);
    check_dims(g, err, v.a(), mri_label)?;
    v.copy_a(g, out, err)?;
    let (w, h, d) = (v.dref().vg.width, v.dref().vg.height, v.dref().vg.depth);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                if seg_label(g, err, WHAT, mri_label, x, y, z)? == label {
                    setv(g, err, &mut v, x, y, z, 0, val)?;
                }
            }
        }
    }
    Ok(v.done())
}

/// `MRIlabelInVolume(mri_src, label)`: 1 when a voxel of frame 0 (x outermost; truncated to an
/// `int`, FS-12) is `label`, else 0.
pub fn mri_label_in_volume(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    label: i32,
) -> Result<i32, Fatal> {
    for x in 0..src.vg.width {
        for y in 0..src.vg.height {
            for z in 0..src.vg.depth {
                if seg_label(g, err, "MRIlabelInVolume", src, x, y, z)? == label {
                    return Ok(1);
                }
            }
        }
    }
    Ok(0)
}

/// `MRIcomputeCentroid(mri)`: the centroid of frame 0 weighted by the voxels' values (x
/// outermost; voxels whose magnitude is below `FLT_EPSILON` skipped; sums in `double`), divided
/// by the sum of weights when it is above 0. `NO_ERROR` and `(xc, yc, zc)`.
pub fn mri_compute_centroid(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
) -> Result<(i32, [f64; 3]), Fatal> {
    let (mut xc, mut yc, mut zc, mut norm) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for x in 0..mri.vg.width {
        for y in 0..mri.vg.height {
            for z in 0..mri.vg.depth {
                let val = f64::from(mri_get_vox_val(g, err, mri, x, y, z, 0, 0)?);
                if val.abs() < f64::from(f32::EPSILON) {
                    continue;
                }
                norm = add64(norm, val);
                xc = add64(mul64(f64::from(x), val), xc);
                yc = add64(mul64(f64::from(y), val), yc);
                zc = add64(mul64(f64::from(z), val), zc);
            }
        }
    }
    if norm > 0.0 {
        xc = div64(xc, norm);
        yc = div64(yc, norm);
        zc = div64(zc, norm);
    }
    Ok((NO_ERROR, [xc, yc, zc]))
}

/// `MRIbinMaskToCol(binmask, bincol)`: frame 0; each voxel's column where the mask is at least
/// 0.5, else 0. Without `bincol`, `MRIcloneBySpace(binmask, MRI_INT, -1)`; one of other
/// dimensions (frames included): `ERROR: MRIbinMaskToCol: input/output dim mismatch` on standard
/// output and `NULL`.
pub fn mri_bin_mask_to_col(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
) -> Result<Ret<Mri>, Fatal> {
    let (mut v, _) = Vols::of_pair(p);
    if v.has_dst() {
        if mri_dim_mismatch(v.a(), v.dref(), true) != 0 {
            let _ = writeln!(out, "ERROR: MRIbinMaskToCol: input/output dim mismatch");
            return Ok(v.null());
        }
    } else {
        let m = mri_clone_by_space(g, out, err, v.a(), MRI_INT, -1)?;
        v.fresh = Some(m);
    }
    let (w, h, d) = (v.a().vg.width, v.a().vg.height, v.a().vg.depth);
    for c in 0..w {
        for r in 0..h {
            for s in 0..d {
                let m = getv(g, err, &v, true, c, r, s, 0)?;
                let val = if m < 0.5 { 0 } else { c };
                setv(g, err, &mut v, c, r, s, 0, val as f32)?;
            }
        }
    }
    Ok(v.done())
}

/// `MRIpercentThresh(mri, mask, frame, pct)`: the voxels of `frame` (x outermost; where the mask
/// is not below 0.5) sorted ascending (the C library's `qsort` with `CompareDoubles`), and the
/// one at `round(n (100 - pct) / 100)` (`double`, truncated to an `int`). FS-495 and FS-496 for
/// an index at or past the list's end or outside it: by default the largest value (0 for an
/// empty list); with `reproduce` FreeSurfer's 0 from the list's unused part, and 0 (noted) where
/// FreeSurfer reads memory it does not own.
pub fn mri_percent_thresh(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    mask: Option<&Mri>,
    frame: i32,
    pct: f64,
) -> Result<f64, Fatal> {
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let ntot = i64::from(w) * i64::from(d) * i64::from(h);
    let mut vlist = Vec::new();
    for c in 0..w {
        for r in 0..h {
            for s in 0..d {
                if let Some(m) = mask
                    && mri_get_vox_val(g, err, m, c, r, s, 0, 0)? < 0.5
                {
                    continue;
                }
                vlist.push(f64::from(mri_get_vox_val(g, err, mri, c, r, s, frame, 0)?));
            }
        }
    }
    qsort(&mut vlist, compare_doubles);
    let nlist = vlist.len() as i64;
    let x = c_round(div64(mul64(nlist as f64, sub64(100.0, pct)), 100.0));
    let npct = cvtt(x);
    if npct >= 0 && i64::from(npct) < nlist {
        return Ok(vlist[npct as usize]);
    }
    let inside = npct >= 0 && i64::from(npct) < ntot;
    let def = if inside { &FS_495 } else { &FS_496 };
    g.notices.add(
        def,
        format!(
            "MRIpercentThresh: the index {npct} of a list of {nlist} values ({ntot} allocated)"
        ),
    );
    if g.notices.reproduce() {
        return Ok(0.0);
    }
    Ok(vlist.last().copied().unwrap_or(0.0))
}

/// C's `round(x)` (glibc: halves away from zero; a NaN passed on quieted).
fn c_round(x: f64) -> f64 {
    if x.is_nan() {
        f64::from_bits(x.to_bits() | 0x0008_0000_0000_0000)
    } else {
        x.round()
    }
}

/// `MRIcountValInNbhd(mri, wsize, x, y, z, val)`: the voxels of frame 0 in the cube of half-width
/// `(wsize - 1) / 2` around `(x, y, z)` (the index tables clamp it; FS-323 past them) whose value
/// truncated to an `int` (FS-12) is `val`.
#[allow(clippy::too_many_arguments)]
pub fn mri_count_val_in_nbhd(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    wsize: i32,
    x: i32,
    y: i32,
    z: i32,
    val: i32,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRIcountValInNbhd";
    let whalf = (wsize - 1) / 2;
    let mut total = 0;
    for zk in -whalf..=whalf {
        let zi = index(g, err, WHAT, mri, Axis::Z, z + zk)?;
        for yk in -whalf..=whalf {
            let yi = index(g, err, WHAT, mri, Axis::Y, y + yk)?;
            for xk in -whalf..=whalf {
                let xi = index(g, err, WHAT, mri, Axis::X, x + xk)?;
                if seg_label(g, err, WHAT, mri, xi, yi, zi)? == val {
                    total += 1;
                }
            }
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::mri::mri_alloc;

    /// The byte erosion's slabs give the same bytes at every thread count, and the smallest byte
    /// of each voxel's clamped 3 x 3 x 3 box (relay 60: on the run's threads).
    #[test]
    fn byte_erosion_is_the_clamped_box_minimum_at_every_thread_count() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        for (w, h, d) in [
            (1, 1, 1),
            (1, 5, 3),
            (7, 1, 4),
            (9, 8, 7),
            (12, 11, 10),
            (33, 5, 17),
        ] {
            let mut g = Globals::new(UpstreamDefects::Fix);
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let mut src = mri_alloc(&mut g, &mut o, &mut e, w, h, d, MRI_UCHAR).unwrap();
            for b in src.chunk.as_mut().unwrap().iter_mut() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                *b = (seed >> 40) as u8 | if seed.is_multiple_of(5) { 0 } else { 0x40 };
            }
            let s = src.chunk.clone().unwrap();
            let at = |x: i32, y: i32, z: i32| ((z * h + y) * w + x) as usize;
            let mut want = vec![0u8; s.len()];
            for z in 0..d {
                for y in 0..h {
                    for x in 0..w {
                        let mut m = 255u8;
                        for zk in -1..=1 {
                            for yk in -1..=1 {
                                for xk in -1..=1 {
                                    m = m.min(
                                        s[at(
                                            (x + xk).clamp(0, w - 1),
                                            (y + yk).clamp(0, h - 1),
                                            (z + zk).clamp(0, d - 1),
                                        )],
                                    );
                                }
                            }
                        }
                        want[at(x, y, z)] = m;
                    }
                }
            }
            for threads in [1, 2, 3, 8, 13] {
                g.threads = threads;
                let got = mri_erode(&mut g, &mut o, &mut e, Pair::New(&src))
                    .unwrap()
                    .into_new()
                    .unwrap();
                assert_eq!(
                    got.chunk.as_ref().unwrap()[..want.len()],
                    want[..],
                    "{w} x {h} x {d}, {threads} threads"
                );
            }
        }
    }

    /// `MRIdilate` of a source that is not bytes, straight on its buffer and on threads
    /// ([`dilate_plain`]), gives the samplers' and `MRIsetVoxVal`'s ([`dilate_voxels`]) bytes,
    /// notices and messages: sources of shorts, unsigned shorts, ints (beyond 2^24) and `float`s
    /// (NaNs of several payloads, a signalling one, built from their bits, infinities, negative
    /// values), one and two frames, destinations of the same type and of others (bytes, shorts,
    /// ints: clipped and rounded), sources with nothing above 0, 1, 3 and 8 threads, both modes.
    #[test]
    fn the_plain_dilation_gives_the_voxel_functions_bytes() {
        let floats = [
            f32::from_bits(0x7fc0_0123),
            f32::from_bits(0xffc0_0042),
            f32::from_bits(0x7f80_0001),
            f32::INFINITY,
            f32::NEG_INFINITY,
            3.0e9,
            -0.0,
            70000.5,
        ];
        let mut seed = 0xd1a7_e000u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 11
        };
        let mut cases = 0;
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for ty in [MRI_SHORT, MRI_USHRT, MRI_INT, MRI_FLOAT] {
                for dty in [None, Some(MRI_UCHAR), Some(MRI_SHORT), Some(MRI_INT)] {
                    for (w, h, d, nf, density) in [
                        (6, 5, 4, 1, 3u64),
                        (9, 7, 5, 2, 9),
                        (1, 4, 3, 1, 2),
                        (5, 6, 7, 1, 0),
                        (11, 3, 9, 2, 40),
                        (4, 3, 37, 2, 5),
                    ] {
                        let mut g = Globals::new(mode);
                        let (mut o, mut e) = (Vec::new(), Vec::new());
                        let mut src =
                            mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, ty, nf).unwrap();
                        let c = src.chunk.as_mut().unwrap();
                        match ty {
                            MRI_FLOAT => {
                                for v in c.as_chunks_mut::<4>().0 {
                                    let r = next();
                                    let x = if density == 0 || r % density != 0 {
                                        -((r % 7) as f32)
                                    } else if r % 3 == 0 {
                                        floats[(r / 3 % floats.len() as u64) as usize]
                                    } else {
                                        ((r >> 8) % 100_000) as f32 / 8.0
                                    };
                                    *v = x.to_le_bytes();
                                }
                            }
                            MRI_INT => {
                                for v in c.as_chunks_mut::<4>().0 {
                                    let r = next();
                                    let x = if density == 0 || r % density != 0 {
                                        -((r % 7) as i32)
                                    } else {
                                        (r >> 20) as i32
                                    };
                                    *v = x.to_le_bytes();
                                }
                            }
                            _ => {
                                for v in c.as_chunks_mut::<2>().0 {
                                    let r = next();
                                    let x = if density == 0 || r % density != 0 {
                                        0u16
                                    } else {
                                        (r >> 30) as u16
                                    };
                                    *v = x.to_le_bytes();
                                }
                            }
                        }
                        let dt = dty.unwrap_or(ty);
                        let mut fill =
                            mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, dt, nf).unwrap();
                        for b in fill.chunk.as_mut().unwrap().iter_mut() {
                            *b = (next() & 0x3f) as u8;
                        }
                        cases += 1;
                        let mut results = Vec::new();
                        for (plain, threads) in [(false, 1), (true, 1), (true, 3), (true, 8)] {
                            let mut g = Globals::new(mode);
                            g.threads = threads;
                            let mut e = Vec::new();
                            let mut dst =
                                mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, dt, nf)
                                    .unwrap();
                            dst.chunk.clone_from(&fill.chunk);
                            if plain {
                                assert!(dilate_plain(&mut g, &mut e, &src, &mut dst).unwrap());
                            } else {
                                dilate_voxels(&mut g, &mut e, &src, &mut dst).unwrap();
                            }
                            results.push((dst.chunk.clone(), e, g.notices.as_slice().to_vec()));
                        }
                        for r in &results[1..] {
                            assert!(
                                *r == results[0],
                                "type {ty} into {dt}, {w} x {h} x {d} x {nf}, density {density}"
                            );
                        }
                    }
                }
            }
        }
        assert!(cases >= 190);
    }

    /// `MRImask`'s loop straight on the buffers ([`mask_plain`]) gives the voxel functions'
    /// ([`mask_voxels`]) bytes and notices: sources of bytes, shorts, unsigned shorts and
    /// `float`s (NaNs of several payloads, a signalling one included, built from their bits,
    /// infinities), masks of those types (`float` masks with NaNs and values beyond `int`: FS-12
    /// in order), one and two frames, a new, a given and the same destination, mask values and
    /// out values of every kind; and it declines what it does not take (an `int` mask, an
    /// integer destination with a NaN out value, a mask of another size), in both modes.
    #[test]
    fn the_plain_mask_gives_the_voxel_functions_bytes() {
        let floats = [
            f32::from_bits(0x7fc0_0123),
            f32::from_bits(0xffc0_0042),
            f32::from_bits(0x7f80_0001),
            f32::INFINITY,
            f32::NEG_INFINITY,
            3.0e9,
            -3.0e9,
            -0.0,
            0.7,
            1.2,
        ];
        let mut seed = 0x5eed_1a5cu64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 11
        };
        let fill = |m: &mut Mri, next: &mut dyn FnMut() -> u64, levels: u64| {
            let ty = m.mtype;
            let c = m.chunk.as_mut().expect("voxels");
            match ty {
                MRI_FLOAT => {
                    for v in c.as_chunks_mut::<4>().0 {
                        let r = next();
                        let x = if r.is_multiple_of(6) {
                            floats[(r / 6 % floats.len() as u64) as usize]
                        } else {
                            ((r >> 8) % levels) as f32
                        };
                        *v = x.to_le_bytes();
                    }
                }
                MRI_SHORT | MRI_USHRT => {
                    for v in c.as_chunks_mut::<2>().0 {
                        let r = next();
                        let x = if r.is_multiple_of(4) {
                            r >> 20
                        } else {
                            r % levels
                        };
                        *v = (x as u16).to_le_bytes();
                    }
                }
                _ => {
                    for b in c.iter_mut() {
                        let r = next();
                        *b = if r.is_multiple_of(4) {
                            (r >> 20) as u8
                        } else {
                            (r % levels) as u8
                        };
                    }
                }
            }
        };
        let (w, h, d) = (5, 4, 3);
        let mut cases = 0;
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for ty in [MRI_UCHAR, MRI_SHORT, MRI_USHRT, MRI_FLOAT, MRI_INT] {
                for mty in [MRI_UCHAR, MRI_SHORT, MRI_USHRT, MRI_FLOAT, MRI_INT] {
                    for nf in [1, 2] {
                        for (mask, out_val) in [
                            (0, 0.0f32),
                            (1, 300.7),
                            (0, -5.5),
                            (2, f32::from_bits(0x7fc0_0077)),
                            (i32::MIN, 1.0),
                            (0, f32::INFINITY),
                        ] {
                            for pair in 0..3 {
                                let mut g = Globals::new(mode);
                                let (mut o, mut e) = (Vec::new(), Vec::new());
                                let mut src =
                                    mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, ty, nf)
                                        .expect("a volume");
                                fill(&mut src, &mut next, 3);
                                let msz = if cases % 17 == 0 { w - 1 } else { w };
                                let mut mk =
                                    mri_alloc_sequence(&mut g, &mut o, &mut e, msz, h, d, mty, 1)
                                        .expect("a mask");
                                fill(&mut mk, &mut next, 3);
                                let dup = |m: &Mri| {
                                    let mut g = Globals::new(mode);
                                    let (mut o, mut e) = (Vec::new(), Vec::new());
                                    let (w, h, d) = (m.vg.width, m.vg.height, m.vg.depth);
                                    let mut c = mri_alloc_sequence(
                                        &mut g, &mut o, &mut e, w, h, d, m.mtype, m.nframes,
                                    )
                                    .expect("a copy");
                                    c.chunk.clone_from(&m.chunk);
                                    c
                                };
                                let mut given = dup(&src);
                                fill(&mut given, &mut next, 9);
                                cases += 1;
                                let run = |plain: bool| {
                                    let mut g = Globals::new(mode);
                                    let (mut o, mut e) = (Vec::new(), Vec::new());
                                    let (mut s2, mut d2) = (dup(&src), dup(&given));
                                    let p = match pair {
                                        0 => Pair::New(&src),
                                        1 => Pair::Given(&src, &mut d2),
                                        _ => Pair::Same(&mut s2),
                                    };
                                    let (mut v, _) = Vols::of_pair(p);
                                    clone_into(&mut g, &mut o, &mut e, &mut v).expect("a clone");
                                    let took =
                                        plain && mask_plain(&mut g, &mut v, &mk, mask, out_val);
                                    if !plain {
                                        mask_voxels(&mut g, &mut e, &mut v, &mk, mask, out_val)
                                            .expect("masked");
                                    }
                                    let bytes = v.dref().chunk.clone();
                                    (took, bytes, e, g.notices.as_slice().to_vec())
                                };
                                let (took, b1, e1, n1) = run(true);
                                let expect = ty != MRI_INT
                                    && mty != MRI_INT
                                    && msz == w
                                    && (ty == MRI_FLOAT || !out_val.is_nan());
                                assert_eq!(took, expect, "type {ty} mask {mty} {mask} {out_val}");
                                if took {
                                    let (_, b2, e2, n2) = run(false);
                                    assert_eq!(
                                        (b1, e1, n1),
                                        (b2, e2, n2),
                                        "type {ty} mask {mty} nf {nf} {mask} {out_val} pair {pair}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(cases > 1000);
    }

    /// The byte dilation's direct path writes, inside the grown bounding box of the nonzero
    /// bytes, the largest byte of each voxel's clamped 3 x 3 x 3 box, and leaves a given
    /// destination's other voxels as they were; sparse, empty and full volumes.
    #[test]
    fn byte_dilation_is_the_clamped_box_maximum_in_the_grown_box() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for (w, h, d) in [
            (1, 1, 1),
            (1, 5, 3),
            (7, 1, 4),
            (6, 5, 4),
            (9, 8, 7),
            (2, 2, 9),
            (12, 11, 10),
        ] {
            for density in [0u64, 1, 8, 64, 256] {
                let mut g = Globals::new(UpstreamDefects::Fix);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let mut src = mri_alloc(&mut g, &mut o, &mut e, w, h, d, MRI_UCHAR).unwrap();
                for b in src.chunk.as_mut().unwrap().iter_mut() {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    *b = if seed % 256 < density {
                        (seed >> 32) as u8
                    } else {
                        0
                    };
                }
                let mut dst = mri_alloc(&mut g, &mut o, &mut e, w, h, d, MRI_UCHAR).unwrap();
                dst.chunk.as_mut().unwrap().fill(7);
                mri_dilate(&mut g, &mut o, &mut e, Pair::Given(&src, &mut dst)).unwrap();
                let at = |x: i32, y: i32, z: i32| ((z * h + y) * w + x) as usize;
                let s = src.chunk.as_ref().unwrap();
                let (mut lo, mut hi) = ([w - 1, h - 1, d - 1], [0, 0, 0]);
                for z in 0..d {
                    for y in 0..h {
                        for x in 0..w {
                            if s[at(x, y, z)] > 0 {
                                for (k, v) in [x, y, z].into_iter().enumerate() {
                                    lo[k] = lo[k].min(v - 1);
                                    hi[k] = hi[k].max(v + 1);
                                }
                            }
                        }
                    }
                }
                let n = [w, h, d];
                for k in 0..3 {
                    lo[k] = lo[k].max(0);
                    hi[k] = hi[k].min(n[k] - 1);
                }
                for z in 0..d {
                    for y in 0..h {
                        for x in 0..w {
                            let inside = [x, y, z]
                                .into_iter()
                                .enumerate()
                                .all(|(k, v)| lo[k] <= v && v <= hi[k]);
                            let mut m = 0u8;
                            for zk in -1..=1 {
                                for yk in -1..=1 {
                                    for xk in -1..=1 {
                                        let p = at(
                                            (x + xk).clamp(0, w - 1),
                                            (y + yk).clamp(0, h - 1),
                                            (z + zk).clamp(0, d - 1),
                                        );
                                        m = m.max(s[p]);
                                    }
                                }
                            }
                            let want = if inside { m } else { 7 };
                            assert_eq!(
                                dst.chunk.as_ref().unwrap()[at(x, y, z)],
                                want,
                                "{w}x{h}x{d} density {density} at {x},{y},{z}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// The byte erosion's direct path gives each voxel the smallest byte of its clamped
    /// 3 x 3 x 3 box, on extents of one voxel and more.
    #[test]
    fn byte_erosion_is_the_clamped_box_minimum() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        for (w, h, d) in [
            (1, 1, 1),
            (1, 5, 3),
            (7, 1, 4),
            (6, 5, 4),
            (9, 8, 7),
            (2, 2, 9),
        ] {
            let mut g = Globals::new(UpstreamDefects::Fix);
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let mut src = mri_alloc(&mut g, &mut o, &mut e, w, h, d, MRI_UCHAR).unwrap();
            for b in src.chunk.as_mut().unwrap().iter_mut() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                *b = (seed % 251) as u8;
            }
            let r = mri_erode(&mut g, &mut o, &mut e, Pair::New(&src))
                .unwrap()
                .unwrap_new();
            let at = |x: i32, y: i32, z: i32| ((z * h + y) * w + x) as usize;
            let s = src.chunk.as_ref().unwrap();
            for z in 0..d {
                for y in 0..h {
                    for x in 0..w {
                        let mut m = 255u8;
                        for zk in -1..=1 {
                            for yk in -1..=1 {
                                for xk in -1..=1 {
                                    let p = at(
                                        (x + xk).clamp(0, w - 1),
                                        (y + yk).clamp(0, h - 1),
                                        (z + zk).clamp(0, d - 1),
                                    );
                                    m = m.min(s[p]);
                                }
                            }
                        }
                        assert_eq!(r.chunk.as_ref().unwrap()[at(x, y, z)], m, "{w}x{h}x{d}");
                    }
                }
            }
        }
    }

    /// `MRIunion`, `MRIxor` and the two threshold-limited label dilations of one-frame byte
    /// volumes (their byte fast paths) give the bytes, messages and notices of the same volumes
    /// in two frames (the general loops, frame 0 compared): seeded sparse labels, every aliasing
    /// of the destination, thresholds inside and at the ends, both modes (relay 62 of track C).
    #[test]
    fn byte_fast_paths_give_the_general_loops_bytes() {
        let mut seed = 0x6279_7465_7331u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 33
        };
        let (w, h, d) = (11, 9, 7);
        let n = (w * h * d) as usize;
        let mut cases = 0;
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for k in 0..12 {
                let a: Vec<u8> = (0..n)
                    .map(|_| match next() % 9 {
                        0 => 130,
                        1 => 100,
                        2 => (next() % 256) as u8,
                        _ => 0,
                    })
                    .collect();
                let b: Vec<u8> = (0..n).map(|_| (next() % 256) as u8).collect();
                let mk = |g: &mut Globals, nf: i32, bytes: &[u8]| {
                    let (mut o, mut e) = (Vec::new(), Vec::new());
                    let mut m =
                        mri_alloc_sequence(g, &mut o, &mut e, w, h, d, MRI_UCHAR, nf).unwrap();
                    m.chunk.as_mut().unwrap()[..n].copy_from_slice(bytes);
                    m
                };
                let (t1, t2) = [(1, 255), (100, 130), (0, 0), (130, 130)][k % 4];
                let (label, thresh, niter, inv) =
                    [(130, 100, 1, false), (130, 0, 3, true), (100, 50, 2, false)][k % 3];
                let run = |nf: i32| {
                    let mut g = Globals::new(mode);
                    let (mut o, mut e) = (Vec::new(), Vec::new());
                    let (ma, mb) = (mk(&mut g, nf, &a), mk(&mut g, nf, &b));
                    let mut res: Vec<Vec<u8>> = Vec::new();
                    let first = |m: &Mri| m.chunk.as_ref().unwrap()[..n].to_vec();
                    // union and xor: new, given, first, second
                    for which in 0..4 {
                        let mut c = mk(&mut g, nf, &a);
                        let mut dd = mk(&mut g, nf, &b);
                        let mut given = mk(&mut g, nf, &vec![7u8; n]);
                        let r = match which {
                            0 => mri_union(&mut g, &mut o, &mut e, Tri::New(&ma, &mb)),
                            1 => {
                                mri_union(&mut g, &mut o, &mut e, Tri::Given(&ma, &mb, &mut given))
                            }
                            2 => mri_union(&mut g, &mut o, &mut e, Tri::First(&mut c, &mb)),
                            _ => mri_union(&mut g, &mut o, &mut e, Tri::Second(&ma, &mut dd)),
                        }
                        .unwrap();
                        res.push(match (which, r) {
                            (0, Ret::New(m)) => first(&m),
                            (1, _) => first(&given),
                            (2, _) => first(&c),
                            _ => first(&dd),
                        });
                        let mut c = mk(&mut g, nf, &a);
                        let mut dd = mk(&mut g, nf, &b);
                        let mut given = mk(&mut g, nf, &vec![7u8; n]);
                        let r = match which {
                            0 => mri_xor(&mut g, &mut o, &mut e, Tri::New(&ma, &mb), t1, t2),
                            1 => mri_xor(
                                &mut g,
                                &mut o,
                                &mut e,
                                Tri::Given(&ma, &mb, &mut given),
                                t1,
                                t2,
                            ),
                            2 => mri_xor(&mut g, &mut o, &mut e, Tri::First(&mut c, &mb), t1, t2),
                            _ => mri_xor(&mut g, &mut o, &mut e, Tri::Second(&ma, &mut dd), t1, t2),
                        }
                        .unwrap();
                        res.push(match (which, r) {
                            (0, Ret::New(m)) => first(&m),
                            (1, _) => first(&given),
                            (2, _) => first(&c),
                            _ => first(&dd),
                        });
                    }
                    // the dilations: new and in place
                    let r = mri_dilate_thresh_label_any(
                        &mut g,
                        &mut o,
                        &mut e,
                        Pair::New(&ma),
                        &mb,
                        label,
                        niter,
                        thresh,
                        inv,
                    )
                    .unwrap();
                    if let Ret::New(m) = r {
                        res.push(first(&m));
                    }
                    let mut c = mk(&mut g, nf, &a);
                    mri_dilate_thresh_label_any(
                        &mut g,
                        &mut o,
                        &mut e,
                        Pair::Same(&mut c),
                        &mb,
                        label,
                        niter,
                        thresh,
                        inv,
                    )
                    .unwrap();
                    res.push(first(&c));
                    (res, o, e, g.notices.as_slice().to_vec())
                };
                assert_eq!(run(1), run(2), "{mode:?}, case {k}");
                cases += 1;
            }
        }
        assert_eq!(cases, 24);
    }
}
