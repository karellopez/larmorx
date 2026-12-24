// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The metric properties (`fs.surfio`, queue items 3.1-51 and 3.1-52): FreeSurfer 8.2.0's
//! `MRIScomputeMetricProperties(MRIS *)` (`utils/mrisurf_metricProperties.cpp` lines 1839-1881)
//! and what its default runs, `utils/mrisurf_metricProperties_fast.h`: the `MRIS_MP` copy's life
//! (`MRISMP_ctr`, `MRISMP_dtr`, `MRISMP_copy`, `MRISMP_load`, `MRISMP_unload` with its
//! comparison lines) and `MRIScomputeMetricProperties(MRIS_MP *)`: the vertex normals and areas
//! (with the random moves of degenerate vertices), the bounding box, the neighbour distances
//! (`utils/mrisComputeVertexDistancesWkr_extracted.h` on the copy), the faces' areas, normals and
//! angles (`utils/MRIScomputeTriangleProperties_extracted.h` on the copy), the mean distance
//! between neighbours and its deviation, the orientation of a sphere's or a plane's faces.
//!
//! `MRIScomputeMetricProperties(mris)` takes one of three routes by the environment, as
//! FreeSurfer reads it at every call: `FS_FASTER_MP` set, the `MetricPropertiesCalculator` of
//! [`crate::mp_faster`]; else the copy's route above unless only
//! `FREESURFER_OLD_MRIScomputeMetricProperties` is set, which runs `MRIScomputeMetricPropertiesWkr`
//! on the surface itself ([`crate::mp_slow`]); with both that and
//! `FREESURFER_NEW_MRIScomputeMetricProperties` set, both run and `MRISMP_unload` compares them
//! instead of copying back.
//!
//! The loops that FreeSurfer runs in parallel give results that do not depend on the thread count
//! (the faces and vertices are independent, the vertices to retry are sorted, the sums are the
//! 128 partial sums of `ROMP_Distributor`, [`romp_partials`]); here they run in order.
//!
//! What the copy never writes C leaves as the allocator's memory: the copy's normal of a vertex
//! whose normal cannot be computed in five tries, which `MRISMP_unload` copies into the surface
//! (FS-121). Here the copy starts with the surface's own normals, which such a vertex keeps.

// The loops index as FreeSurfer's C does (one vertex number for several arrays).
#![allow(clippy::needless_range_loop)]

use std::sync::Arc;

use larmorx_core::defects::{FS_120, FS_121, FS_122};
use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::{Xyz, xyz_normalized_load};
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sqrt, sqrt64, sub, sub64};
use larmorx_freesurfer_core::utils::{
    cope_with_logic_problem2, fast_approx_atan2f_choice, fast_approx_atan2f_note,
    fast_approx_atan2f_value,
};

use crate::aaa::{
    self, AnglesPerTriangle, DistanceFormula, FloatXyz, MrisStatus, SurfGlobals, VerticesPerFace,
    copy_angles_per_triangle,
};
use crate::base::mris_normalize;
use crate::coords::{Io, centre};
use crate::dist;
use crate::facenorm;
use crate::metricfast;
use crate::mp_faster;
use crate::mp_slow;
use crate::mris::{Mris, Vertex, VertexTopology};
use crate::mris_mp::{In, MrisMp};

/// `ROMP_DISTRIBUTOR_PARTIAL_CAPACITY` (`include/romp_support.h`).
pub const ROMP_PARTIAL_CAPACITY: usize = 128;

/// `ROMP_Distributor_begin(lo, hi)`'s ranges (`utils/romp_support.cpp` lines 459-488): at most
/// 128 consecutive ranges covering `lo..hi`, the `i`-th of `(remaining) / (ranges left)` indices.
/// A reproducible sum adds its terms range by range from 0, then the ranges' sums in order to the
/// variable's starting value (`ROMP_Distributor_end`, [`romp_total`]).
pub fn romp_partials(lo: i32, hi: i32) -> Vec<(i32, i32)> {
    let size = hi - lo;
    if size <= 0 {
        return Vec::new();
    }
    let size = size.min(ROMP_PARTIAL_CAPACITY as i32);
    let mut lo = lo;
    let mut out = Vec::with_capacity(size as usize);
    for i in 0..size {
        let step = (hi - lo) / (size - i);
        out.push((lo, lo + step));
        lo += step;
    }
    out
}

/// A reproducible sum's total: `start` plus the ranges' sums in order.
pub fn romp_total(start: f64, partials: &[f64]) -> f64 {
    partials.iter().fold(start, |s, &p| add64(s, p))
}

/// `fnv_hash(i, k, &random_counter, lo, hi)` (`include/fnv_hash.h`): fs.core's
/// ([`larmorx_freesurfer_core::fnv::fnv_hash`]).
pub use larmorx_freesurfer_core::fnv::fnv_hash;

/// `RAN` (`MRIScomputeNormals`): the random moves' range, a thousandth of a millimetre.
pub const RAN: f64 = 0.001;

fn fast_h() -> String {
    format!("{}/utils/mrisurf_metricProperties_fast.h", diag::BUILD_ROOT)
}

pub(crate) fn extracted_h() -> String {
    format!(
        "{}/utils/mrisComputeVertexDistancesWkr_extracted.h",
        diag::BUILD_ROOT
    )
}

fn usz(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn arr<'a, T>(a: &'a Option<Vec<T>>, what: &str) -> &'a [T] {
    a.as_deref()
        .unwrap_or_else(|| panic!("MRIS_MP::{what} is NULL"))
}

fn arr_mut<'a, T>(a: &'a mut Option<Vec<T>>, what: &str) -> &'a mut [T] {
    a.as_deref_mut()
        .unwrap_or_else(|| panic!("MRIS_MP::{what} is NULL"))
}

fn shared<'a, T>(a: &'a Option<Arc<Vec<T>>>, what: &str) -> &'a [T] {
    a.as_deref()
        .map(Vec::as_slice)
        .unwrap_or_else(|| panic!("MRIS_MP::{what} is NULL"))
}

/// A face's vertex number as an index (FreeSurfer reads it unchecked).
#[inline]
pub(crate) fn vix(v: i32) -> usize {
    usize::try_from(v).expect("a vertex number outside the surface")
}

/// The `n`-th face of a vertex.
pub(crate) fn vface(mris: &Mris, vno: usize, n: usize) -> usize {
    let f = mris
        .topology(vno)
        .f
        .as_ref()
        .expect("VERTEX_TOPOLOGY::f is NULL")[n];
    usize::try_from(f).expect("a face number outside the surface")
}

/// A vertex's first `count` neighbours, read in place ([`nbrs`] without the list's copy; speed,
/// relay 60 of track A).
pub(crate) fn nbrs_iter(mris: &Mris, vno: usize, count: i32) -> impl Iterator<Item = usize> + '_ {
    let n = usz(count);
    let list: &[i32] = if n == 0 {
        &[]
    } else {
        &mris
            .topology(vno)
            .v
            .as_ref()
            .expect("VERTEX_TOPOLOGY::v is NULL")[..n]
    };
    list.iter().map(|&x| vix(x))
}

/// A vertex's first `count` neighbours.
pub(crate) fn nbrs(mris: &Mris, vno: usize, count: i32) -> Vec<usize> {
    let n = usz(count);
    if n == 0 {
        return Vec::new();
    }
    mris.topology(vno)
        .v
        .as_ref()
        .expect("VERTEX_TOPOLOGY::v is NULL")[..n]
        .iter()
        .map(|&x| vix(x))
        .collect()
}

// ---- the copy's life ---------------------------------------------------------------------------

/// `MRISMP_ctr(mp)`: an empty copy (every array `NULL`, every number 0).
pub fn mp_ctr() -> MrisMp {
    MrisMp::default()
}

/// `MRISMP_dtr(mp)`: frees the copy's arrays and empties it.
pub fn mp_dtr(mp: &mut MrisMp) {
    *mp = MrisMp::default();
}

/// `MRISMP_makeDist2(mp, vno, neededCapacity)`: the vertex's distances in the copy, room for
/// the larger of `needed` and its size in use: the buffer it has when large enough; else that
/// buffer grown (its values kept), or the surface's stored buffer taken (`mrisStealDistStore`).
///
/// The buffer is in `v_dist[vno]` while the copy's distances point at it and in
/// `v_dist_buffer[vno]` while they do not (C keeps it in `v_dist_buffer` and points `v_dist` at
/// it). Where C would read the buffers' array before making it (only `MRISMP_load` with its
/// outputs and a vertex of size 0, a route no FreeSurfer 8.2.0 program takes), the vertex has none.
fn make_dist2(mp: &mut MrisMp, mris: &mut Mris, vno: usize, needed: i32) {
    let vsize = shared(&mp.v_vsize, "v_VSize")[vno];
    let needed = needed.max(vsize);
    let cap = arr(&mp.v_dist_capacity, "v_dist_capacity")[vno];
    if needed <= cap {
        if arr(&mp.v_dist, "v_dist")[vno].is_none() {
            let buf = mp
                .v_dist_buffer
                .as_mut()
                .and_then(|b| b.get_mut(vno))
                .and_then(Option::take);
            arr_mut(&mut mp.v_dist, "v_dist")[vno] = buf;
        }
        return;
    }
    // the buffers' array holds parked buffers only (relay 66 of track D: made only when one is
    // parked, 24 bytes a vertex that FreeSurfer's array of pointers holds in 8)
    let parked = mp
        .v_dist_buffer
        .as_mut()
        .and_then(|b| b.get_mut(vno))
        .and_then(Option::take);
    let existing = arr_mut(&mut mp.v_dist, "v_dist")[vno].take().or(parked);
    let buf = match existing {
        Some(mut b) => {
            b.resize(usz(needed), 0.0);
            b
        }
        None => dist::steal_dist_store(mris, vno, needed),
    };
    arr_mut(&mut mp.v_dist, "v_dist")[vno] = Some(buf);
    arr_mut(&mut mp.v_dist_capacity, "v_dist_capacity")[vno] = needed;
}

/// `MRISMP_makeDist(mp, vno)`: [`make_dist2`] with the vertex's present capacity.
fn make_dist(mp: &mut MrisMp, mris: &mut Mris, vno: usize) {
    let cap = arr(&mp.v_dist_capacity, "v_dist_capacity")[vno];
    make_dist2(mp, mris, vno, cap);
}

fn resized<T: Clone>(a: &mut Option<Vec<T>>, n: usize, fill: T) {
    a.get_or_insert_with(Vec::new).resize(n, fill);
}

/// `MRISMP_copy(dst, src, only_inputs, no_need_to_copy_xyz)`: `dst` shares `src`'s input arrays
/// and takes copies of the rest: the surface's numbers (its outputs too unless `only_inputs`), the
/// vertices' coordinates (unless `no_need_to_copy_xyz`), borders, canonical coordinates,
/// curvatures, original areas and face numbers; unless `only_inputs`, their signs (a plane's),
/// distances (as many as `src` has room for) and outputs, the faces' normals, angles and areas.
/// `dst`'s distances start empty; `dst`'s `v_neg` exists only for a plane.
///
/// Its only caller in FreeSurfer 8.2.0 (`MRIScomputeSSE_asThoughGradientApplied`) never takes the
/// route that calls it. Where C leaves memory as it was (the capacities and outputs of a copy
/// never loaded), they are 0 here. `mris` is the surface whose stored buffers a new distance
/// buffer takes.
pub fn mp_copy(
    dst: &mut MrisMp,
    src: &MrisMp,
    mris: &mut Mris,
    only_inputs: bool,
    no_need_to_copy_xyz: bool,
) {
    let nv = usz(src.nvertices);
    dst.status = src.status;
    dst.origxyz_status = src.origxyz_status;
    dst.nvertices = src.nvertices;
    dst.nfaces = src.nfaces;
    dst.nsize = src.nsize;
    dst.radius = src.radius;
    dst.faces_topology = src.faces_topology.clone();
    dst.dist_nsize = src.dist_nsize;
    if !only_inputs {
        (dst.xlo, dst.xhi, dst.ylo, dst.yhi, dst.zlo, dst.zhi) =
            (src.xlo, src.xhi, src.ylo, src.yhi, src.zlo, src.zhi);
        (dst.xctr, dst.yctr, dst.zctr) = (src.xctr, src.yctr, src.zctr);
        dst.total_area = src.total_area;
        dst.avg_vertex_area = src.avg_vertex_area;
        dst.avg_vertex_dist = src.avg_vertex_dist;
        dst.std_vertex_dist = src.std_vertex_dist;
        dst.neg_orig_area = src.neg_orig_area;
        dst.neg_area = src.neg_area;
    }
    dst.v_ripflag = src.v_ripflag.clone();
    dst.v_vsize = src.v_vsize.clone();
    dst.v_whitex = src.v_whitex.clone();
    dst.v_whitey = src.v_whitey.clone();
    dst.v_whitez = src.v_whitez.clone();
    dst.v_pialx = src.v_pialx.clone();
    dst.v_pialy = src.v_pialy.clone();
    dst.v_pialz = src.v_pialz.clone();
    dst.v_wnx = src.v_wnx.clone();
    dst.v_wny = src.v_wny.clone();
    dst.v_wnz = src.v_wnz.clone();
    for a in [
        &mut dst.v_x,
        &mut dst.v_y,
        &mut dst.v_z,
        &mut dst.v_cx,
        &mut dst.v_cy,
        &mut dst.v_cz,
        &mut dst.v_curv,
        &mut dst.v_origarea,
        &mut dst.v_area,
        &mut dst.v_nx,
        &mut dst.v_ny,
        &mut dst.v_nz,
    ] {
        resized(a, nv, 0.0);
    }
    resized(&mut dst.v_dist_capacity, nv, 0);
    resized(&mut dst.v_border, nv, 0);
    resized(&mut dst.v_fno, nv, 0);
    resized(&mut dst.v_dist, nv, None);
    if dst.status != MrisStatus::PLANE {
        dst.v_neg = None;
    } else {
        resized(&mut dst.v_neg, nv, 0);
    }
    for vno in 0..nv {
        // the buffer the distances pointed at stays in the buffers
        if let Some(b) = arr_mut(&mut dst.v_dist, "v_dist")[vno].take() {
            dst.v_dist_buffer.get_or_insert_with(|| vec![None; nv])[vno] = Some(b);
        }
        if !no_need_to_copy_xyz {
            arr_mut(&mut dst.v_x, "v_x")[vno] = arr(&src.v_x, "v_x")[vno];
            arr_mut(&mut dst.v_y, "v_y")[vno] = arr(&src.v_y, "v_y")[vno];
            arr_mut(&mut dst.v_z, "v_z")[vno] = arr(&src.v_z, "v_z")[vno];
        }
        arr_mut(&mut dst.v_border, "v_border")[vno] = arr(&src.v_border, "v_border")[vno];
        arr_mut(&mut dst.v_cx, "v_cx")[vno] = arr(&src.v_cx, "v_cx")[vno];
        arr_mut(&mut dst.v_cy, "v_cy")[vno] = arr(&src.v_cy, "v_cy")[vno];
        arr_mut(&mut dst.v_cz, "v_cz")[vno] = arr(&src.v_cz, "v_cz")[vno];
        arr_mut(&mut dst.v_curv, "v_curv")[vno] = arr(&src.v_curv, "v_curv")[vno];
        arr_mut(&mut dst.v_origarea, "v_origarea")[vno] = arr(&src.v_origarea, "v_origarea")[vno];
        arr_mut(&mut dst.v_fno, "v_fno")[vno] = arr(&src.v_fno, "v_fno")[vno];
        if !only_inputs {
            if let Some(neg) = dst.v_neg.as_mut() {
                neg[vno] = arr(&src.v_neg, "v_neg")[vno];
            }
            if let Some(sd) = arr(&src.v_dist, "v_dist")[vno].as_ref() {
                let scap = arr(&src.v_dist_capacity, "v_dist_capacity")[vno];
                make_dist2(dst, mris, vno, scap);
                let d = arr_mut(&mut dst.v_dist, "v_dist")[vno]
                    .as_mut()
                    .expect("made");
                d[..usz(scap)].copy_from_slice(&sd[..usz(scap)]);
            }
            arr_mut(&mut dst.v_area, "v_area")[vno] = arr(&src.v_area, "v_area")[vno];
            arr_mut(&mut dst.v_nx, "v_nx")[vno] = arr(&src.v_nx, "v_nx")[vno];
            arr_mut(&mut dst.v_ny, "v_ny")[vno] = arr(&src.v_ny, "v_ny")[vno];
            arr_mut(&mut dst.v_nz, "v_nz")[vno] = arr(&src.v_nz, "v_nz")[vno];
        }
    }
    let nf = usz(dst.nfaces);
    resized(&mut dst.f_area, nf, 0.0);
    resized(&mut dst.f_norm_set, nf, 0);
    resized(&mut dst.f_norm, nf, FloatXyz::default());
    resized(&mut dst.f_angle, nf, [0.0; 3]);
    dst.f_ripflag = src.f_ripflag.clone();
    dst.f_norm_orig_area = src.f_norm_orig_area.clone();
    dst.f_orig_angle = src.f_orig_angle.clone();
    if !only_inputs {
        for fno in 0..nf {
            arr_mut(&mut dst.f_norm_set, "f_normSet")[fno] = arr(&src.f_norm_set, "f_normSet")[fno];
            arr_mut(&mut dst.f_norm, "f_norm")[fno] = arr(&src.f_norm, "f_norm")[fno];
            let a = arr(&src.f_angle, "f_angle")[fno];
            copy_angles_per_triangle(&mut arr_mut(&mut dst.f_angle, "f_angle")[fno], &a);
            arr_mut(&mut dst.f_area, "f_area")[fno] = arr(&src.f_area, "f_area")[fno];
        }
    }
}

/// A column of `n` values for the load to overwrite: the given array's memory when it has that
/// length already (its values stale: every one is written), else made at that length.
fn column<T: Copy>(mut v: Vec<T>, n: usize, fill: T) -> Vec<T> {
    if v.len() != n {
        v.clear();
        v.resize(n, fill);
    }
    v
}

/// `c` cut at the parts' bounds when it holds `n` values, else (a lean copy's left-out column) an
/// empty view for each part.
fn cut_or_empty<'a, T>(c: &'a mut [T], n: usize, ps: &[(usize, usize)]) -> Vec<&'a mut [T]> {
    if c.len() == n {
        crate::par::cut(c, ps)
    } else {
        ps.iter().map(|_| <&mut [T]>::default()).collect()
    }
}

/// An input column's array taken back from a copy for reuse (empty when shared or absent).
fn reclaim<T: Clone>(a: Option<Arc<Vec<T>>>) -> Vec<T> {
    a.and_then(|a| Arc::try_unwrap(a).ok()).unwrap_or_default()
}

/// One part's views of the copy's vertex columns (relay 70 of track D): the 21 `float` columns
/// in [`VCOLS`]'s order, then the flags and numbers.
struct VertexViews<'a> {
    f: Vec<&'a mut [f32]>,
    rip: &'a mut [i8],
    border: &'a mut [i8],
    vsize: &'a mut [i32],
    fno: &'a mut [i32],
    neg: Option<&'a mut [i8]>,
}

/// The copy's `float` vertex columns as [`mp_load`] fills them, in order.
const VCOLS: usize = 21;

/// One part's views of the copy's face arrays (relay 70 of track D).
struct FaceViews<'a> {
    topo: &'a mut [VerticesPerFace],
    orig_area: &'a mut [f32],
    orig_angle: &'a mut [AnglesPerTriangle],
    rip: &'a mut [i8],
    area: &'a mut [f32],
    norm: &'a mut [FloatXyz],
    angle: &'a mut [AnglesPerTriangle],
    set: &'a mut [i8],
}

/// `MRISMP_load(mp, mris, loadOutputs, dx, dy, dz)`: the copy emptied (`MRISMP_dtr`) and filled
/// from the surface: its numbers (`status`, `origxyz_status`, the counts, `nsize`, `radius`,
/// `dist_nsize`; with `load_outputs` also `avg_vertex_dist` and the outputs), the faces' vertex
/// numbers, each vertex's rip flag, size in use, white and pial coordinates and white normal
/// (shared inputs), coordinates, border flag, canonical coordinates, curvature, original area and
/// face number, its distances empty (capacity 0); each face's rip flag, original area (through
/// the face-normal cache, which computes what is deferred) and original angles, its normal not
/// set. With `load_outputs` the vertices' areas, normals, signs (a plane's) and distances (as
/// many as their size in use, into room for the surface's capacity) and the faces' areas, normals
/// (`f->norm`, 0 without one) and angles. With `dxyz`, each vertex's `dx, dy, dz` into the three
/// arrays (0 for a ripped vertex). The copy's `v_neg` exists only for a plane.
///
/// C leaves the outputs it does not load as the allocator's memory; here the vertices' normals
/// and the faces' areas are the surface's (FS-121), the vertices' areas and signs and the faces'
/// normals and angles 0.
/// The route that loads the outputs (`MRIScomputeSSE_asThoughGradientApplied`'s) is never taken
/// in FreeSurfer 8.2.0.
///
/// Relay 70 of track D (speed): the arrays a copy already holds are filled again in place (no
/// new memory when the surface's counts are the same: [`compute_metric_properties`] hands back
/// the copy of its previous call while [`SurfGlobals::mp_keep`] is set), and the vertices and
/// faces are copied in contiguous parts on up to `threads` threads; the faces whose normal or
/// original area is still deferred are computed first, in order. Each value is the one the
/// surface holds, so the copy is the same at any thread count.
pub fn mp_load(
    mp: &mut MrisMp,
    mris: &mut Mris,
    load_outputs: bool,
    dxyz: Option<(&mut [f32], &mut [f32], &mut [f32])>,
    threads: usize,
) {
    mp_load_with(mp, mris, load_outputs, dxyz, threads, false);
}

/// [`mp_load`], with `lean` (relay 70 of track D, speed and memory; the default computation's
/// copy, [`compute_metric_properties`] without the comparison) leaving out the columns the
/// computation never reads or writes: the white and pial coordinates and white normals (inputs
/// the unload only compares with the surface's own, which nothing changes in between) and the
/// canonical coordinates, curvatures and face numbers (copied back unchanged). The unload then
/// takes the surface's own values for them, so the surface ends the same.
pub fn mp_load_with(
    mp: &mut MrisMp,
    mris: &mut Mris,
    load_outputs: bool,
    mut dxyz: Option<(&mut [f32], &mut [f32], &mut [f32])>,
    threads: usize,
    lean: bool,
) {
    let old = std::mem::take(mp);
    let nv = usz(mris.nvertices);
    let nf = usz(mris.nfaces);
    // the deferred faces' normals and original areas, as the face loop's cache reads computed
    // them (each from its own corners' original coordinates: their order changes no value)
    if nf > 0
        && mris
            .faceNormDeferredEntries
            .as_ref()
            .expect("MRIS::faceNormDeferredEntries is NULL")[..nf]
            .iter()
            .any(|d| d.deferred != 0)
    {
        for fno in 0..nf {
            facenorm::get_face_norm(mris, fno);
        }
    }
    let MrisMp {
        faces_topology,
        v_vsize,
        f_norm_orig_area,
        f_norm_set,
        f_area,
        f_angle,
        f_orig_angle,
        f_ripflag,
        f_norm,
        v_dist,
        v_dist_capacity,
        v_x,
        v_y,
        v_z,
        v_nx,
        v_ny,
        v_nz,
        v_wnx,
        v_wny,
        v_wnz,
        v_curv,
        v_cx,
        v_cy,
        v_cz,
        v_pialx,
        v_pialy,
        v_pialz,
        v_whitex,
        v_whitey,
        v_whitez,
        v_area,
        v_origarea,
        v_fno,
        v_neg,
        v_border,
        v_ripflag,
        ..
    } = old;
    mp.status = mris.status;
    mp.origxyz_status = mris.origxyz_status;
    mp.nvertices = mris.nvertices;
    mp.nfaces = mris.nfaces;
    mp.nsize = mris.nsize;
    mp.radius = mris.radius;
    mp.dist_nsize = mris.dist_nsize;
    if load_outputs {
        mp.avg_vertex_dist = mris.avg_vertex_dist;
        (mp.xlo, mp.xhi, mp.ylo, mp.yhi, mp.zlo, mp.zhi) =
            (mris.xlo, mris.xhi, mris.ylo, mris.yhi, mris.zlo, mris.zhi);
        (mp.xctr, mp.yctr, mp.zctr) = (mris.xctr, mris.yctr, mris.zctr);
        mp.total_area = mris.total_area;
        mp.avg_vertex_area = mris.avg_vertex_area;
        mp.std_vertex_dist = mris.std_vertex_dist;
        mp.neg_orig_area = mris.neg_orig_area;
        mp.neg_area = mris.neg_area;
    }
    {
        let m: &Mris = mris;
        let plane = m.status == MrisStatus::PLANE;
        let verts: &[Vertex] = if nv == 0 {
            &[]
        } else {
            &m.vertices.as_deref().expect("MRIS::vertices is NULL")[..nv]
        };
        let tops: &[VertexTopology] = if nv == 0 {
            &[]
        } else {
            &m.vertices_topology
                .as_deref()
                .expect("MRIS::vertices_topology is NULL")[..nv]
        };
        // a lean copy's left-out columns are empty (none of their values is written)
        let nl = if lean { 0 } else { nv };
        let own = |v: Option<Vec<f32>>, n: usize| column(v.unwrap_or_default(), n, 0.0);
        let shared_own = |v: In<f32>| column(reclaim(v), nl, 0.0);
        let mut fcols: [Vec<f32>; VCOLS] = [
            own(v_x, nv),
            own(v_y, nv),
            own(v_z, nv),
            own(v_cx, nl),
            own(v_cy, nl),
            own(v_cz, nl),
            own(v_curv, nl),
            own(v_origarea, nv),
            own(v_area, nv),
            own(v_nx, nv),
            own(v_ny, nv),
            own(v_nz, nv),
            shared_own(v_whitex),
            shared_own(v_whitey),
            shared_own(v_whitez),
            shared_own(v_pialx),
            shared_own(v_pialy),
            shared_own(v_pialz),
            shared_own(v_wnx),
            shared_own(v_wny),
            shared_own(v_wnz),
        ];
        let mut ripflag = column(reclaim(v_ripflag), nv, 0i8);
        let mut border = column(v_border.unwrap_or_default(), nv, 0i8);
        let mut vsize = column(reclaim(v_vsize), nv, 0i32);
        let mut fno = column(v_fno.unwrap_or_default(), nl, 0i32);
        let mut neg = plane.then(|| column(v_neg.unwrap_or_default(), nv, 0i8));
        {
            let ps = crate::par::parts(threads, nv);
            let mut fc: Vec<_> = fcols
                .iter_mut()
                .map(|c| cut_or_empty(c, nv, &ps).into_iter())
                .collect();
            let mut rc = crate::par::cut(&mut ripflag, &ps).into_iter();
            let mut bc = crate::par::cut(&mut border, &ps).into_iter();
            let mut sc = crate::par::cut(&mut vsize, &ps).into_iter();
            let mut oc = cut_or_empty(&mut fno, nv, &ps).into_iter();
            let mut nc = neg.as_mut().map(|n| crate::par::cut(n, &ps).into_iter());
            let views: Vec<VertexViews> = ps
                .iter()
                .map(|_| VertexViews {
                    f: fc.iter_mut().map(|it| it.next().expect("a part")).collect(),
                    rip: rc.next().expect("a part"),
                    border: bc.next().expect("a part"),
                    vsize: sc.next().expect("a part"),
                    fno: oc.next().expect("a part"),
                    neg: nc.as_mut().map(|it| it.next().expect("a part")),
                })
                .collect();
            crate::par::run_parts(&ps, views, |lo, hi, w| {
                let Ok(f) = <[&mut [f32]; VCOLS]>::try_from(w.f) else {
                    unreachable!("the float columns")
                };
                let [
                    x,
                    y,
                    z,
                    cx,
                    cy,
                    cz,
                    curv,
                    oa,
                    ar,
                    nx,
                    ny,
                    nz,
                    wx,
                    wy,
                    wz,
                    px,
                    py,
                    pz,
                    wnx,
                    wny,
                    wnz,
                ] = f;
                let (r, bo, vs, fo) = (w.rip, w.border, w.vsize, w.fno);
                for (k, (v, t)) in verts[lo..hi].iter().zip(&tops[lo..hi]).enumerate() {
                    r[k] = v.ripflag;
                    vs[k] = crate::topology::vsize_of(t);
                    if !lean {
                        (wx[k], wy[k], wz[k]) = (v.whitex, v.whitey, v.whitez);
                        (px[k], py[k], pz[k]) = (v.pialx, v.pialy, v.pialz);
                        (wnx[k], wny[k], wnz[k]) = (v.wnx, v.wny, v.wnz);
                        (cx[k], cy[k], cz[k]) = (v.cx, v.cy, v.cz);
                        curv[k] = v.curv;
                        fo[k] = v.fno;
                    }
                    (x[k], y[k], z[k]) = (v.x, v.y, v.z);
                    bo[k] = v.border;
                    oa[k] = v.origarea;
                    ar[k] = if load_outputs { v.area } else { 0.0 };
                    // FS-121: the normals start as the surface's
                    (nx[k], ny[k], nz[k]) = (v.nx, v.ny, v.nz);
                }
                if let Some(n) = w.neg {
                    for (o, v) in n.iter_mut().zip(&verts[lo..hi]) {
                        *o = if load_outputs { v.neg } else { 0 };
                    }
                }
            });
        }
        let [
            x,
            y,
            z,
            cx,
            cy,
            cz,
            curv,
            origarea,
            area,
            nx,
            ny,
            nz,
            wx,
            wy,
            wz,
            px,
            py,
            pz,
            wnx,
            wny,
            wnz,
        ] = fcols;
        mp.v_ripflag = Some(Arc::new(ripflag));
        mp.v_vsize = Some(Arc::new(vsize));
        let input = |c: Vec<f32>| (!lean).then(|| Arc::new(c));
        mp.v_whitex = input(wx);
        mp.v_whitey = input(wy);
        mp.v_whitez = input(wz);
        mp.v_pialx = input(px);
        mp.v_pialy = input(py);
        mp.v_pialz = input(pz);
        mp.v_wnx = input(wnx);
        mp.v_wny = input(wny);
        mp.v_wnz = input(wnz);
        mp.v_x = Some(x);
        mp.v_y = Some(y);
        mp.v_z = Some(z);
        let mut cap = v_dist_capacity.unwrap_or_default();
        cap.clear();
        cap.resize(nv, 0);
        mp.v_dist_capacity = Some(cap);
        mp.v_border = Some(border);
        let passed = |c: Vec<f32>| (!lean).then_some(c);
        mp.v_cx = passed(cx);
        mp.v_cy = passed(cy);
        mp.v_cz = passed(cz);
        mp.v_curv = passed(curv);
        mp.v_origarea = Some(origarea);
        mp.v_fno = (!lean).then_some(fno);
        mp.v_area = Some(area);
        mp.v_nx = Some(nx);
        mp.v_ny = Some(ny);
        mp.v_nz = Some(nz);
        mp.v_neg = neg;
    }
    let mut dist = v_dist.unwrap_or_default();
    dist.clear();
    dist.resize(nv, None);
    mp.v_dist = Some(dist);
    if load_outputs || dxyz.is_some() {
        for vno in 0..nv {
            if load_outputs {
                let cap = mris.vertex(vno).dist_capacity;
                make_dist2(mp, mris, vno, cap);
                let vsize = usz(shared(&mp.v_vsize, "v_VSize")[vno]);
                if vsize > 0 {
                    let src = mris
                        .vertex(vno)
                        .dist
                        .as_ref()
                        .expect("VERTEX::dist is NULL")[..vsize]
                        .to_vec();
                    let d = arr_mut(&mut mp.v_dist, "v_dist")[vno]
                        .as_mut()
                        .expect("made");
                    d[..vsize].copy_from_slice(&src);
                }
            }
            if let Some((dx, dy, dz)) = dxyz.as_mut() {
                let v = mris.vertex(vno);
                if v.ripflag != 0 {
                    (dx[vno], dy[vno], dz[vno]) = (0.0, 0.0, 0.0);
                } else {
                    (dx[vno], dy[vno], dz[vno]) = (v.dx, v.dy, v.dz);
                }
            }
        }
    }
    let mut topo = column(faces_topology.unwrap_or_default(), nf, [0; 3]);
    let mut f_oa = column(reclaim(f_norm_orig_area), nf, 0.0f32);
    let mut f_oang = column(reclaim(f_orig_angle), nf, [0.0f32; 3]);
    let mut f_rip = column(reclaim(f_ripflag), nf, 0i8);
    let mut f_ar = column(f_area.unwrap_or_default(), nf, 0.0f32);
    let mut f_nrm = column(f_norm.unwrap_or_default(), nf, FloatXyz::default());
    let mut f_ang = column(f_angle.unwrap_or_default(), nf, [0.0f32; 3]);
    let mut f_set = column(f_norm_set.unwrap_or_default(), nf, 0i8);
    {
        let m: &Mris = mris;
        let faces: &[crate::mris::Face] = if nf == 0 {
            &[]
        } else {
            &m.faces.as_deref().expect("MRIS::faces is NULL")[..nf]
        };
        let entries: &[crate::aaa::FaceNormCacheEntry] = if nf == 0 {
            &[]
        } else {
            &m.faceNormCacheEntries
                .as_deref()
                .expect("MRIS::faceNormCacheEntries is NULL")[..nf]
        };
        let ps = crate::par::parts(threads, nf);
        let mut it = (
            crate::par::cut(&mut topo, &ps).into_iter(),
            crate::par::cut(&mut f_oa, &ps).into_iter(),
            crate::par::cut(&mut f_oang, &ps).into_iter(),
            crate::par::cut(&mut f_rip, &ps).into_iter(),
            crate::par::cut(&mut f_ar, &ps).into_iter(),
            crate::par::cut(&mut f_nrm, &ps).into_iter(),
            crate::par::cut(&mut f_ang, &ps).into_iter(),
            crate::par::cut(&mut f_set, &ps).into_iter(),
        );
        let views: Vec<FaceViews> = ps
            .iter()
            .map(|_| FaceViews {
                topo: it.0.next().expect("a part"),
                orig_area: it.1.next().expect("a part"),
                orig_angle: it.2.next().expect("a part"),
                rip: it.3.next().expect("a part"),
                area: it.4.next().expect("a part"),
                norm: it.5.next().expect("a part"),
                angle: it.6.next().expect("a part"),
                set: it.7.next().expect("a part"),
            })
            .collect();
        crate::par::run_parts(&ps, views, |lo, hi, w| {
            for (k, (f, e)) in faces[lo..hi].iter().zip(&entries[lo..hi]).enumerate() {
                w.topo[k] = f.v;
                w.orig_area[k] = e.orig_area;
                w.orig_angle[k] = f.orig_angle;
                w.rip[k] = f.ripflag;
                // FS-121: the copy's face areas start as the surface's (C leaves them as memory
                // contents where the copy computes none: a ripped face's, which a plane's
                // vertices add)
                w.area[k] = f.area;
                w.set[k] = 0;
                if load_outputs {
                    w.norm[k] = match &f.norm {
                        None => FloatXyz::default(),
                        Some(d) => FloatXyz {
                            x: d.get(1, 1) as f32,
                            y: d.get(2, 1) as f32,
                            z: d.get(3, 1) as f32,
                        },
                    };
                    w.angle[k] = f.angle;
                } else {
                    w.norm[k] = FloatXyz::default();
                    w.angle[k] = [0.0; 3];
                }
            }
        });
    }
    mp.faces_topology = Some(topo);
    mp.f_ripflag = Some(Arc::new(f_rip));
    mp.f_norm_orig_area = Some(Arc::new(f_oa));
    mp.f_orig_angle = Some(Arc::new(f_oang));
    mp.f_area = Some(f_ar);
    mp.f_norm_set = Some(f_set);
    mp.f_norm = Some(f_nrm);
    mp.f_angle = Some(f_ang);
}

/// [`mp_unload`]'s vertices without the comparison, on up to `threads` threads in contiguous
/// parts (relay 70 of track D): each part's vertices in order, as the serial loop does them,
/// until one would print, warn or fail (a distance capacity below the vertex's, an input that
/// differs from the copy's or is a NaN: the comparison's lines, FS-122's notice, FS-03's
/// assertion); the remaining range of each part (from that vertex, or empty) for the serial loop.
/// The vertices done here print nothing and change only their own record, distance buffers and
/// slots, so the result is the serial loop's at any thread count. With no surface storage of
/// distances (where the serial loop stops), or a vertex count unlike the copy's, nothing is done.
fn unload_vertices_fast(threads: usize, mris: &mut Mris, mp: &mut MrisMp) -> Vec<(usize, usize)> {
    let nv = usz(mris.nvertices);
    let nothing = vec![(0, nv)];
    if nv == 0
        || usz(mp.nvertices) != nv
        || mris.dist_storage.is_none()
        || mp.v_dist.as_ref().is_none_or(|d| d.len() < nv)
        || mp.v_dist_capacity.as_ref().is_none_or(|d| d.len() < nv)
    {
        return nothing;
    }
    let ps = crate::par::parts(threads, nv);
    let Mris {
        vertices,
        dist_storage,
        ..
    } = mris;
    let verts = &mut vertices.as_mut().expect("MRIS::vertices is NULL")[..nv];
    let storage = &mut dist_storage.as_mut().expect("checked")[..nv];
    let MrisMp {
        v_dist,
        v_dist_capacity,
        v_dist_buffer,
        v_ripflag,
        v_whitex,
        v_whitey,
        v_whitez,
        v_pialx,
        v_pialy,
        v_pialz,
        v_wnx,
        v_wny,
        v_wnz,
        v_x,
        v_y,
        v_z,
        v_border,
        v_cx,
        v_cy,
        v_cz,
        v_curv,
        v_origarea,
        v_fno,
        v_area,
        v_nx,
        v_ny,
        v_nz,
        v_neg,
        ..
    } = mp;
    let vrip = shared(v_ripflag, "v_ripflag");
    // the inputs and the columns passed through: all there (a full copy) or none (a lean one)
    let in_cols = [
        v_whitex, v_whitey, v_whitez, v_pialx, v_pialy, v_pialz, v_wnx, v_wny, v_wnz,
    ]
    .map(|c| c.as_deref().map(Vec::as_slice));
    let ins: Option<[&[f32]; 9]> = if in_cols.iter().all(Option::is_some) {
        Some(in_cols.map(|c| c.expect("present")))
    } else if in_cols.iter().all(Option::is_none) {
        None
    } else {
        return nothing;
    };
    let pass_cols = [v_cx, v_cy, v_cz, v_curv].map(|c| c.as_deref());
    let passed: Option<([&[f32]; 4], &[i32])> =
        match (pass_cols.iter().all(Option::is_some), v_fno.as_deref()) {
            (true, Some(f)) => Some((pass_cols.map(|c| c.expect("present")), f)),
            (false, None) if pass_cols.iter().all(Option::is_none) => None,
            _ => return nothing,
        };
    let outs = [
        arr(v_x, "v_x"),
        arr(v_y, "v_y"),
        arr(v_z, "v_z"),
        arr(v_origarea, "v_origarea"),
        arr(v_area, "v_area"),
        arr(v_nx, "v_nx"),
        arr(v_ny, "v_ny"),
        arr(v_nz, "v_nz"),
    ];
    let border = arr(v_border, "v_border");
    let neg = v_neg.as_deref();
    type Views<'a> = (
        &'a mut [Vertex],
        &'a mut [Option<ThinList<f32>>],
        &'a mut [Option<ThinList<f32>>],
        &'a mut [i32],
        Option<&'a mut [Option<ThinList<f32>>]>,
    );
    if v_dist_buffer.as_ref().is_some_and(|b| b.len() < nv) {
        return nothing;
    }
    let mut vc = crate::par::cut(verts, &ps).into_iter();
    let mut sc = crate::par::cut(storage, &ps).into_iter();
    let mut dc = crate::par::cut(&mut v_dist.as_mut().expect("checked")[..nv], &ps).into_iter();
    let mut cc =
        crate::par::cut(&mut v_dist_capacity.as_mut().expect("checked")[..nv], &ps).into_iter();
    let mut bc = v_dist_buffer
        .as_mut()
        .filter(|b| b.len() >= nv)
        .map(|b| crate::par::cut(&mut b[..nv], &ps).into_iter());
    let views: Vec<Views> = ps
        .iter()
        .map(|_| {
            (
                vc.next().expect("a part"),
                sc.next().expect("a part"),
                dc.next().expect("a part"),
                cc.next().expect("a part"),
                bc.as_mut().map(|it| it.next().expect("a part")),
            )
        })
        .collect();
    let done = crate::par::run_parts(&ps, views, |lo, hi, (vs, st, ds, caps, mut bufs)| {
        let mut moved = false;
        for k in 0..hi - lo {
            let vno = lo + k;
            let v = &mut vs[k];
            if vrip[vno] != 0 && v.ripflag != 0 {
                continue;
            }
            // what the serial loop would print, warn about or fail on: left to it
            let mine = [
                v.whitex, v.whitey, v.whitez, v.pialx, v.pialy, v.pialz, v.wnx, v.wny, v.wnz,
            ];
            let quiet = v.ripflag == vrip[vno]
                && match &ins {
                    Some(ins) => mine
                        .iter()
                        .zip(ins)
                        .all(|(a, b)| *a == b[vno] && !a.is_nan()),
                    // a lean copy's inputs are the surface's own
                    None => mine.iter().all(|a| !a.is_nan()),
                };
            if !quiet || (ds[k].is_some() && caps[k] < v.dist_capacity) {
                return (vno, moved);
            }
            if let Some(n) = neg {
                v.neg = n[vno];
            }
            if let Some(d) = ds[k].take() {
                if let Some(b) = bufs.as_mut() {
                    b[k] = None;
                }
                let cap = caps[k];
                caps[k] = 0;
                // `mrisSetDist`
                moved = true;
                st[k] = None;
                v.dist = Some(d);
                v.dist_capacity = cap;
            }
            (v.x, v.y, v.z) = (outs[0][vno], outs[1][vno], outs[2][vno]);
            v.border = border[vno];
            if let Some((p, fno)) = &passed {
                (v.cx, v.cy, v.cz) = (p[0][vno], p[1][vno], p[2][vno]);
                v.curv = p[3][vno];
                v.fno = fno[vno];
            }
            (v.origarea, v.area) = (outs[3][vno], outs[4][vno]);
            (v.nx, v.ny, v.nz) = (outs[5][vno], outs[6][vno], outs[7][vno]);
        }
        (hi, moved)
    });
    if done.iter().any(|&(_, moved)| moved) {
        // `mrisSetDist`'s flag
        mris.dist_alloced_flags |= 1;
    }
    ps.iter()
        .zip(done)
        .map(|(&(_, hi), (stop, _))| (stop, hi))
        .collect()
}

/// [`mp_unload`]'s faces without the comparison and FS-120's correction, on up to `threads`
/// threads in contiguous parts (relay 70 of track D): each part's faces in order until one whose
/// normal or original area is still deferred (the serial loop computes it first); the remaining
/// range of each part for the serial loop. The faces done here change only their own record and
/// cache entries, so the result is the serial loop's at any thread count.
#[allow(clippy::too_many_arguments)]
fn unload_faces_fast(
    threads: usize,
    mris: &mut Mris,
    frip: &[i8],
    foa: &[f32],
    fang: &[AnglesPerTriangle],
    fset: &[i8],
    fnorm: &[FloatXyz],
    farea: &[f32],
) -> Vec<(usize, usize)> {
    let nf = usz(mris.nfaces);
    let nothing = vec![(0, nf)];
    if nf == 0
        || [
            frip.len(),
            foa.len(),
            fang.len(),
            fset.len(),
            fnorm.len(),
            farea.len(),
        ]
        .iter()
        .any(|&l| l < nf)
        || mris
            .faceNormCacheEntries
            .as_ref()
            .is_none_or(|e| e.len() < nf)
        || mris
            .faceNormDeferredEntries
            .as_ref()
            .is_none_or(|e| e.len() < nf)
    {
        return nothing;
    }
    let ps = crate::par::parts(threads, nf);
    let Mris {
        faces,
        faceNormCacheEntries,
        faceNormDeferredEntries,
        ..
    } = mris;
    let faces = &mut faces.as_mut().expect("MRIS::faces is NULL")[..nf];
    let entries = &mut faceNormCacheEntries.as_mut().expect("checked")[..nf];
    let deferred = &mut faceNormDeferredEntries.as_mut().expect("checked")[..nf];
    let mut fc = crate::par::cut(faces, &ps).into_iter();
    let mut ec = crate::par::cut(entries, &ps).into_iter();
    let mut dc = crate::par::cut(deferred, &ps).into_iter();
    let views: Vec<_> = ps
        .iter()
        .map(|_| {
            (
                fc.next().expect("a part"),
                ec.next().expect("a part"),
                dc.next().expect("a part"),
            )
        })
        .collect();
    let stops = crate::par::run_parts(&ps, views, |lo, hi, (fs, es, dfs)| {
        for k in 0..hi - lo {
            let fno = lo + k;
            let f = &mut fs[k];
            if frip[fno] != 0 && f.ripflag != 0 {
                continue;
            }
            if dfs[k].deferred != 0 {
                return fno;
            }
            // `setFaceOrigArea`
            es[k].orig_area = foa[fno];
            copy_angles_per_triangle(&mut f.orig_angle, &fang[fno]);
            if fset[fno] != 0 {
                // `setFaceNorm`
                let n = fnorm[fno];
                (es[k].nx, es[k].ny, es[k].nz) = (n.x, n.y, n.z);
            }
            f.area = farea[fno];
        }
        hi
    });
    ps.iter()
        .zip(stops)
        .map(|(&(_, hi), stop)| (stop, hi))
        .collect()
}

/// `comparisonWkr(no, lhs, rhs, expr, line, &errorCount)`: when `lhs != rhs` and fewer than 12
/// differences were counted in this part, `no:<no>  <expr>  <lhs> != <rhs>  during
/// count_MRIScomputeMetricProperties_calls:<calls>` (`%f`) on standard output, and the first time
/// in the run `b <fast.h>:335  needed`.
///
/// FS-122 (corrected by default, rule A): FreeSurfer compares with `==`, so a NaN, never equal to
/// itself, is reported as a difference where both sides hold the same value (a NaN white or pial
/// coordinate or white normal, a NaN radius: at every computation of the metric properties).
/// larmorx takes two equal bit patterns as equal and prints nothing for them; `reproduce` prints
/// FreeSurfer's lines.
struct Compare<'a, 'b, 'c> {
    g: &'a mut Globals,
    sg: &'a mut SurfGlobals,
    io: &'a mut Io<'b>,
    errors: i32,
    _c: std::marker::PhantomData<&'c ()>,
}

impl Compare<'_, '_, '_> {
    fn cmp(&mut self, no: i32, lhs: f64, rhs: f64, expr: &str) {
        if lhs == rhs {
            return;
        }
        if lhs.to_bits() == rhs.to_bits() {
            self.g.notices.add(
                &FS_122,
                "two equal NaNs of the metric properties' copy are not reported as a difference",
            );
            if self.g.notices.fix() {
                return;
            }
        }
        let e = self.errors;
        self.errors += 1;
        if e > 10 {
            return;
        }
        let _ = writeln!(
            self.io.out,
            "no:{no}  {expr}  {} != {}  during count_MRIScomputeMetricProperties_calls:{}",
            fmt_f(lhs, 0, 6),
            fmt_f(rhs, 0, 6),
            self.sg.mp_calls
        );
        self.sg.mp_comparisons += 1;
        if self.sg.mp_comparisons == 1 {
            let _ = writeln!(self.io.out, "b {}:335  needed", fast_h());
        }
    }
}

/// `memcmp` of two faces' 12 bytes of vertex numbers, as glibc 2.35's x86-64 `memcmp` answers
/// (0, or the difference of the first differing bytes as unsigned values).
fn memcmp_ints(a: &[i32; 3], b: &[i32; 3]) -> i32 {
    let ab: Vec<u8> = a.iter().flat_map(|x| x.to_le_bytes()).collect();
    let bb: Vec<u8> = b.iter().flat_map(|x| x.to_le_bytes()).collect();
    for (x, y) in ab.iter().zip(bb.iter()) {
        if x != y {
            return i32::from(*x) - i32::from(*y);
        }
    }
    0
}

/// `MRISMP_unload(mris, mp, check)`: the copy's results into the surface (`check` false) or
/// compared with the surface's (`check` true, [`Compare`]'s lines). In order: `avg_vertex_dist`
/// set (compared, after the faces' vertex numbers, when checking); the copy's inputs compared with
/// the surface's (`status`, `origxyz_status`, `nvertices`, `nfaces`, `nsize`, `radius`, the
/// topology: `1` against whether they are equal); `dist_nsize` and the outputs (`xlo` ... `zctr`,
/// `total_area`, `avg_vertex_area`, `std_vertex_dist`, `neg_orig_area`, `neg_area`) copied or
/// compared. Each vertex not ripped in both: its sign (a plane's), its distances (moved into the
/// surface with their capacity, `mrisSetDist`: a capacity below the surface's fails an assertion,
/// FS-03; or the first `vtotal` compared, after `cheapAssert(vtotal <= v->dist_capacity)`), its
/// inputs compared (rip flag, white and pial coordinates, white normal), its coordinates, border
/// flag, canonical coordinates, curvature, original area, face number, area and normal copied or
/// compared. Each face not ripped in both: its original area (the face-normal cache's, computed
/// when deferred) and original angles set (or compared), its normal when the copy set one, its rip
/// flag compared (checking), its area copied or compared.
///
/// FS-120 (kept by default, rule D): FreeSurfer 8.2.0 never copies the faces' angles back, so
/// after the default computation of the metric properties a surface's face angles are those it
/// had before (0 for a new surface), where its two other computations (the old one, the faster
/// one) set them. larmorx keeps that until its effect on `mris_sphere` and `mris_register` is
/// measured with their ports; the correction is on request
/// ([`SurfGlobals::fs120_write_face_angles`] with `fix`: the angles copied, with a notice when
/// they change); `reproduce` always leaves them.
pub fn mp_unload(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    mp: &mut MrisMp,
    check: bool,
) -> Result<(), Fatal> {
    let mut c = Compare {
        g,
        sg,
        io,
        errors: 0,
        _c: std::marker::PhantomData,
    };
    if check {
        let ft = arr(&mp.faces_topology, "faces_topology");
        for fno in 0..usz(mris.nfaces) {
            let d = memcmp_ints(&ft[fno], &mris.face(fno).v);
            c.cmp(fno as i32, 0.0, f64::from(d), "0");
        }
        c.cmp(
            -1,
            mris.avg_vertex_dist,
            mp.avg_vertex_dist,
            "mris->avg_vertex_dist",
        );
    } else {
        mris.avg_vertex_dist = mp.avg_vertex_dist;
    }
    // MRIS_MP__LIST_MRIS_IN: 1 against whether equal
    let same = |a: bool| f64::from(i32::from(a));
    c.cmp(-1, 1.0, same(mris.status == mp.status), "1");
    c.cmp(-1, 1.0, same(mris.origxyz_status == mp.origxyz_status), "1");
    c.cmp(-1, 1.0, same(mris.nvertices == mp.nvertices), "1");
    c.cmp(-1, 1.0, same(mris.nfaces == mp.nfaces), "1");
    c.cmp(-1, 1.0, same(mris.nsize == mp.nsize), "1");
    if mris.radius != mp.radius && mris.radius.to_bits() == mp.radius.to_bits() {
        // a NaN radius: FS-122
        c.g.notices.add(
            &FS_122,
            "a NaN radius of the metric properties' copy is not reported as a difference",
        );
        if c.g.notices.reproduce() {
            c.cmp(-1, 1.0, 0.0, "1");
        }
    } else {
        c.cmp(-1, 1.0, same(mris.radius == mp.radius), "1");
    }
    c.cmp(-1, 1.0, 1.0, "1");
    macro_rules! surface_field {
        ($f:ident, $name:literal) => {
            if check {
                c.cmp(-1, f64::from(mris.$f), f64::from(mp.$f), $name);
            } else {
                mris.$f = mp.$f;
            }
        };
    }
    surface_field!(dist_nsize, "mris->dist_nsize");
    surface_field!(xlo, "mris->xlo");
    surface_field!(xhi, "mris->xhi");
    surface_field!(ylo, "mris->ylo");
    surface_field!(yhi, "mris->yhi");
    surface_field!(zlo, "mris->zlo");
    surface_field!(zhi, "mris->zhi");
    surface_field!(xctr, "mris->xctr");
    surface_field!(yctr, "mris->yctr");
    surface_field!(zctr, "mris->zctr");
    surface_field!(total_area, "mris->total_area");
    surface_field!(avg_vertex_area, "mris->avg_vertex_area");
    surface_field!(std_vertex_dist, "mris->std_vertex_dist");
    surface_field!(neg_orig_area, "mris->neg_orig_area");
    surface_field!(neg_area, "mris->neg_area");

    c.errors = 0;
    // relay 70 of track D (speed): without the comparison, each part's vertices first on its own
    // thread until one would print, warn or fail; that vertex and the rest of its part then here,
    // in order (the vertices before it print nothing and change only their own records)
    let nv = usz(mris.nvertices);
    let rest: Vec<(usize, usize)> = if check {
        vec![(0, nv)]
    } else {
        unload_vertices_fast(c.g.threads, mris, mp)
    };
    // the copy's columns read once, before the vertices (speed, relay 66 of track D; the copy
    // made by [`mp_load`] holds every one)
    let vrip = shared(&mp.v_ripflag, "v_ripflag");
    // a lean copy (relay 70 of track D) has no inputs: the surface's own values stand for them
    let ins: [Option<&[f32]>; 9] = [
        &mp.v_whitex,
        &mp.v_whitey,
        &mp.v_whitez,
        &mp.v_pialx,
        &mp.v_pialy,
        &mp.v_pialz,
        &mp.v_wnx,
        &mp.v_wny,
        &mp.v_wnz,
    ]
    .map(|c| c.as_deref().map(Vec::as_slice));
    let (mx, my, mz) = (
        arr(&mp.v_x, "v_x"),
        arr(&mp.v_y, "v_y"),
        arr(&mp.v_z, "v_z"),
    );
    let mborder = arr(&mp.v_border, "v_border");
    // absent in a lean copy (relay 70 of track D): the surface keeps its own
    let (ocx, ocy, ocz, ocurv, ofno) = (
        mp.v_cx.as_deref(),
        mp.v_cy.as_deref(),
        mp.v_cz.as_deref(),
        mp.v_curv.as_deref(),
        mp.v_fno.as_deref(),
    );
    let morigarea = arr(&mp.v_origarea, "v_origarea");
    let marea = arr(&mp.v_area, "v_area");
    let (mnx, mny, mnz) = (
        arr(&mp.v_nx, "v_nx"),
        arr(&mp.v_ny, "v_ny"),
        arr(&mp.v_nz, "v_nz"),
    );
    for vno in rest.into_iter().flat_map(|(a, b)| a..b) {
        if vrip[vno] != 0 && mris.vertex(vno).ripflag != 0 {
            continue;
        }
        if let Some(neg) = mp.v_neg.as_ref() {
            if check {
                let a = f64::from(mris.vertex(vno).neg);
                c.cmp(vno as i32, a, f64::from(neg[vno]), "v->neg");
            } else {
                mris.vertex_mut(vno).neg = neg[vno];
            }
        }
        if arr(&mp.v_dist, "v_dist")[vno].is_some() {
            if !check {
                let d = arr_mut(&mut mp.v_dist, "v_dist")[vno]
                    .take()
                    .expect("present");
                if let Some(slot) = mp.v_dist_buffer.as_mut().and_then(|b| b.get_mut(vno)) {
                    *slot = None;
                }
                let cap = arr(&mp.v_dist_capacity, "v_dist_capacity")[vno];
                arr_mut(&mut mp.v_dist_capacity, "v_dist_capacity")[vno] = 0;
                dist::set_dist(c.g, c.io.out, c.io.err, mris, vno, d, cap)?;
            } else {
                let vtotal = i32::from(mris.topology(vno).vtotal);
                if vtotal > mris.vertex(vno).dist_capacity {
                    return Err(diag::assert_failed(
                        c.g,
                        c.io.out,
                        c.io.err,
                        &fast_h(),
                        390,
                        "vtotal <= v->dist_capacity",
                    ));
                }
                let md = arr(&mp.v_dist, "v_dist")[vno].as_ref().expect("present");
                let sd = mris
                    .vertex(vno)
                    .dist
                    .as_ref()
                    .expect("VERTEX::dist is NULL");
                for n in 0..usz(vtotal) {
                    c.cmp(
                        vno as i32,
                        f64::from(sd[n]),
                        f64::from(md[n]),
                        "mris_dist[n]",
                    );
                }
            }
        }
        {
            let v = mris.vertex(vno);
            let mine = [
                v.whitex, v.whitey, v.whitez, v.pialx, v.pialy, v.pialz, v.wnx, v.wny, v.wnz,
            ];
            let theirs: [f32; 9] = std::array::from_fn(|k| ins[k].map_or(mine[k], |c| c[vno]));
            // the fast answer first: every input equal (bits or `==`), nothing to report
            let same = v.ripflag == vrip[vno]
                && mine
                    .iter()
                    .zip(&theirs)
                    .all(|(a, b)| *a == *b || a.to_bits() == b.to_bits());
            const NAMES: [&str; 9] = [
                "v->whitex",
                "v->whitey",
                "v->whitez",
                "v->pialx",
                "v->pialy",
                "v->pialz",
                "v->wnx",
                "v->wny",
                "v->wnz",
            ];
            if !same {
                let (a, b) = (f64::from(v.ripflag as f32), f64::from(vrip[vno] as f32));
                c.cmp(vno as i32, a, b, "v->ripflag");
                for k in 0..9 {
                    let (a, b) = (f64::from(mine[k]), f64::from(theirs[k]));
                    c.cmp(vno as i32, a, b, NAMES[k]);
                }
            } else {
                // equal values compare as nothing; equal NaNs still meet FS-122's rule, in order
                for k in 0..9 {
                    if mine[k].is_nan() {
                        let (a, b) = (f64::from(mine[k]), f64::from(theirs[k]));
                        c.cmp(vno as i32, a, b, NAMES[k]);
                    }
                }
            }
        }
        if check {
            macro_rules! vertex_field {
                ($f:ident, $m:ident, $name:literal) => {
                    let a = f64::from(mris.vertex(vno).$f);
                    c.cmp(vno as i32, a, f64::from($m[vno]), $name);
                };
            }
            let full = "the comparison's copy is a full one";
            let (mcx, mcy, mcz) = (ocx.expect(full), ocy.expect(full), ocz.expect(full));
            let (mcurv, mfno) = (ocurv.expect(full), ofno.expect(full));
            vertex_field!(x, mx, "v->x");
            vertex_field!(y, my, "v->y");
            vertex_field!(z, mz, "v->z");
            vertex_field!(border, mborder, "v->border");
            vertex_field!(cx, mcx, "v->cx");
            vertex_field!(cy, mcy, "v->cy");
            vertex_field!(cz, mcz, "v->cz");
            vertex_field!(curv, mcurv, "v->curv");
            vertex_field!(origarea, morigarea, "v->origarea");
            vertex_field!(fno, mfno, "v->fno");
            vertex_field!(area, marea, "v->area");
            vertex_field!(nx, mnx, "v->nx");
            vertex_field!(ny, mny, "v->ny");
            vertex_field!(nz, mnz, "v->nz");
        } else {
            let v = mris.vertex_mut(vno);
            (v.x, v.y, v.z) = (mx[vno], my[vno], mz[vno]);
            v.border = mborder[vno];
            if let (Some(cx), Some(cy), Some(cz)) = (ocx, ocy, ocz) {
                (v.cx, v.cy, v.cz) = (cx[vno], cy[vno], cz[vno]);
            }
            if let Some(curv) = ocurv {
                v.curv = curv[vno];
            }
            v.origarea = morigarea[vno];
            if let Some(fno) = ofno {
                v.fno = fno[vno];
            }
            v.area = marea[vno];
            (v.nx, v.ny, v.nz) = (mnx[vno], mny[vno], mnz[vno]);
        }
    }

    c.errors = 0;
    // the copy's face columns read once (speed, relay 66 of track D)
    let frip = shared(&mp.f_ripflag, "f_ripflag");
    let foa = shared(&mp.f_norm_orig_area, "f_norm_orig_area");
    let fang = shared(&mp.f_orig_angle, "f_orig_angle");
    let (fset, fnorm) = (arr(&mp.f_norm_set, "f_normSet"), arr(&mp.f_norm, "f_norm"));
    let farea = arr(&mp.f_area, "f_area");
    // relay 70 of track D (speed): as the vertices' (FS-120's correction keeps the serial loop)
    let nf = usz(mris.nfaces);
    let rest: Vec<(usize, usize)> = if check || (c.sg.fs120_write_face_angles && c.g.notices.fix())
    {
        vec![(0, nf)]
    } else {
        unload_faces_fast(c.g.threads, mris, frip, foa, fang, fset, fnorm, farea)
    };
    for fno in rest.into_iter().flat_map(|(a, b)| a..b) {
        if frip[fno] != 0 && mris.face(fno).ripflag != 0 {
            continue;
        }
        let e = facenorm::get_face_norm(mris, fno);
        let oa = foa[fno];
        let oang = fang[fno];
        if check {
            c.cmp(
                fno as i32,
                f64::from(e.orig_area),
                f64::from(oa),
                "fNorm->orig_area",
            );
            let d = aaa::cmp_angles_per_triangle(&mris.face(fno).orig_angle, &oang);
            c.cmp(
                fno as i32,
                f64::from(d),
                0.0,
                "cmpAnglesPerTriangle(f->orig_angle,mp->f_orig_angle[fno])",
            );
        } else {
            facenorm::set_face_orig_area(mris, fno, oa);
            copy_angles_per_triangle(&mut mris.face_mut(fno).orig_angle, &oang);
        }
        if fset[fno] != 0 {
            let n = fnorm[fno];
            if !check {
                facenorm::set_face_norm(mris, fno, n.x, n.y, n.z);
            } else {
                c.cmp(fno as i32, f64::from(e.nx), f64::from(n.x), "fNorm->nx");
                c.cmp(fno as i32, f64::from(e.ny), f64::from(n.y), "fNorm->ny");
                c.cmp(fno as i32, f64::from(e.nz), f64::from(n.z), "fNorm->nz");
            }
        }
        let fa = farea[fno];
        if check {
            let rf = frip[fno];
            let r = f64::from(mris.face(fno).ripflag);
            c.cmp(fno as i32, r, f64::from(rf), "f->ripflag");
            let a = f64::from(mris.face(fno).area);
            c.cmp(fno as i32, a, f64::from(fa), "f->area");
        } else {
            mris.face_mut(fno).area = fa;
            // FS-120: the angles stay as they were unless the correction is asked for
            if c.sg.fs120_write_face_angles && c.g.notices.fix() {
                let ang = arr(&mp.f_angle, "f_angle")[fno];
                if mris.face(fno).angle.map(f32::to_bits) != ang.map(f32::to_bits) {
                    c.g.notices.add(
                        const { &FS_120.on_request() },
                        "the faces' angles computed with the metric properties are kept in the surface",
                    );
                    mris.face_mut(fno).angle = ang;
                }
            }
        }
    }
    Ok(())
}

// ---- MRIScomputeMetricProperties(MRIS_MP *) --------------------------------------------------

#[inline]
fn mp_xyz(mp: &MrisMp, vno: usize) -> [f32; 3] {
    [
        arr(&mp.v_x, "v_x")[vno],
        arr(&mp.v_y, "v_y")[vno],
        arr(&mp.v_z, "v_z")[vno],
    ]
}

fn mp_face(mp: &MrisMp, fno: usize) -> [i32; 3] {
    arr(&mp.faces_topology, "faces_topology")[fno]
}

/// The three corners' coordinates of a face of the copy.
fn mp_face_xyz(mp: &MrisMp, fno: usize) -> [[f32; 3]; 3] {
    let v = mp_face(mp, fno);
    [
        mp_xyz(mp, vix(v[0])),
        mp_xyz(mp, vix(v[1])),
        mp_xyz(mp, vix(v[2])),
    ]
}

/// The bounding box of points, from 10000 and -10000 (each coordinate above the high end or below
/// the low end replacing it), and its centre: `MRISMP_computeSurfaceDimensions`.
pub(crate) fn bounding_box(points: impl Iterator<Item = [f32; 3]>) -> ([f32; 3], [f32; 3]) {
    let (mut lo, mut hi) = ([10000.0f32; 3], [-10000.0f32; 3]);
    for p in points {
        for k in 0..3 {
            if p[k] > hi[k] {
                hi[k] = p[k];
            }
            if p[k] < lo[k] {
                lo[k] = p[k];
            }
        }
    }
    (lo, hi)
}

fn mp_surface_dimensions(mp: &mut MrisMp) {
    let (lo, hi) = bounding_box((0..usz(mp.nvertices)).map(|v| mp_xyz(mp, v)));
    (mp.xlo, mp.ylo, mp.zlo) = (lo[0], lo[1], lo[2]);
    (mp.xhi, mp.yhi, mp.zhi) = (hi[0], hi[1], hi[2]);
    mp.xctr = centre(lo[0], hi[0]);
    mp.yctr = centre(lo[1], hi[1]);
    mp.zctr = centre(lo[2], hi[2]);
}

/// The corners `n - 1`, `n + 1` and `n` (cyclically) of a face: the vertices `mrisNormalFace` and
/// `mrisTriangleArea` call `vno0`, `vno1`, `vno2`.
#[inline(always)]
pub(crate) fn corners(v: &[i32; 3], n: usize) -> (usize, usize, usize) {
    let n0 = if n == 0 { 2 } else { n - 1 };
    let n1 = if n == 2 { 0 } else { n + 1 };
    (vix(v[n0]), vix(v[n1]), vix(v[n]))
}

pub(crate) fn diff3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [sub(a[0], b[0]), sub(a[1], b[1]), sub(a[2], b[2])]
}

/// The cross product as `mrisTriangleArea`, `mrisFaceAreaNormal` and `mrisNormalFace` write it, of
/// the edges `a = p2 - p0` and `b = p1 - p2`: `-b[1] a[2] + a[1] b[2]`, `b[0] a[2] - a[0] b[2]`,
/// `-b[0] a[1] + a[0] b[1]`, which the official build computes as `a[1] b[2] - b[1] a[2]`,
/// `b[0] a[2] - a[0] b[2]`, `a[0] b[1] - b[0] a[1]` (no negation: the NaNs keep their signs).
pub(crate) fn edges_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        sub(mul(a[1], b[2]), mul(b[1], a[2])),
        sub(mul(b[0], a[2]), mul(a[0], b[2])),
        sub(mul(a[0], b[1]), mul(b[0], a[1])),
    ]
}

/// `mrismp_TriangleArea` (and `mrisTriangleArea`) of the corners `p0 = vno0`, `p1 = vno1`, `p2 =
/// vno2`: half the length of [`edges_cross`], in `float`.
pub(crate) fn triangle_area(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3]) -> f32 {
    let d = edges_cross(diff3(p2, p0), diff3(p1, p2));
    let s = add(add(mul(d[0], d[0]), mul(d[1], d[1])), mul(d[2], d[2]));
    div(sqrt(s), 2.0)
}

/// `mrismp_NormalFace` (and `mrisNormalFace`): [`edges_cross`] of the two edges made unit length
/// first (`mrisNormalize`), the product too when `UnitizeNormalFace` is set.
pub(crate) fn normal_face(sg: &SurfGlobals, p0: [f32; 3], p1: [f32; 3], p2: [f32; 3]) -> [f32; 3] {
    let mut a = diff3(p2, p0);
    let mut b = diff3(p1, p2);
    mris_normalize(&mut a);
    mris_normalize(&mut b);
    let mut n = edges_cross(a, b);
    if sg.unitize_normal_face != 0 {
        mris_normalize(&mut n);
    }
    n
}

/// `mrismp_setFaceAreaNormal` (and `mrisFaceAreaNormal`): [`edges_cross`] of `p2 - p0` and
/// `p1 - p2`, the corners in the face's order.
pub(crate) fn face_area_normal(p: [[f32; 3]; 3]) -> [f32; 3] {
    edges_cross(diff3(p[2], p[0]), diff3(p[1], p[2]))
}

fn mp_set_face_norm(mp: &mut MrisMp, fno: usize, n: [f32; 3]) {
    arr_mut(&mut mp.f_norm_set, "f_normSet")[fno] = 1;
    arr_mut(&mut mp.f_norm, "f_norm")[fno] = FloatXyz {
        x: n[0],
        y: n[1],
        z: n[2],
    };
}

fn mp_set_face_area_normal(mp: &mut MrisMp, fno: usize) {
    let n = face_area_normal(mp_face_xyz(mp, fno));
    mp_set_face_norm(mp, fno, n);
}

/// `area / 3.0` (with `fix_vertex_area`) or `area / 2.0`, in double, rounded to `float`.
pub(crate) fn vertex_area_share(sg: &SurfGlobals, area: f32) -> f32 {
    let d = if sg.fix_vertex_area != 0 { 3.0 } else { 2.0 };
    div64(f64::from(area), d) as f32
}

/// The statuses whose degenerate vertices `MRIScomputeNormals` reports under `DIAG_VERBOSE`.
pub(crate) fn reports_degenerate(s: MrisStatus) -> bool {
    s == MrisStatus::SPHERICAL_PATCH
        || s == MrisStatus::PARAMETERIZED_SPHERE
        || s == MrisStatus::SPHERE
}

/// One vertex's normal and area of `MRIScomputeNormals`: over its unripped faces (`ripped` by
/// face number), the sum of the unit-edge cross products at its corner ([`normal_face`]) and of
/// the corner's triangle areas ([`triangle_area`]); `None` when it has such faces and the sum has
/// no length (or is not a number), else the sum made unit length and the area.
#[inline]
pub(crate) fn vertex_normal(
    sg: &SurfGlobals,
    vt: &VertexTopology,
    ripped: &impl Fn(usize) -> bool,
    face: &impl Fn(usize) -> [i32; 3],
    xyz: &impl Fn(usize) -> [f32; 3],
) -> Option<([f32; 3], f32)> {
    if let Some(r) = vertex_normal_plain(sg, vt, ripped, face, xyz) {
        return r;
    }
    vertex_normal_sse(sg, vt, ripped, face, xyz)
}

/// [`vertex_normal`] with SSE's NaN rules ([`add`], [`mul`], ...), for a vertex where a NaN arose.
#[inline(never)]
fn vertex_normal_sse(
    sg: &SurfGlobals,
    vt: &VertexTopology,
    ripped: &impl Fn(usize) -> bool,
    face: &impl Fn(usize) -> [i32; 3],
    xyz: &impl Fn(usize) -> [f32; 3],
) -> Option<([f32; 3], f32)> {
    let mut snorm = [0.0f32; 3];
    let mut area = 0.0f32;
    let mut count = 0;
    for n in 0..usize::from(vt.num) {
        let f = vt.f.as_deref().expect("VERTEX_TOPOLOGY::f is NULL")[n];
        let fno = usize::try_from(f).expect("a face number outside the surface");
        if ripped(fno) {
            continue;
        }
        count += 1;
        let corner = usize::from(vt.n.as_deref().expect("VERTEX_TOPOLOGY::n is NULL")[n]);
        let (a, b, c) = corners(&face(fno), corner);
        let (p0, p1, p2) = (xyz(a), xyz(b), xyz(c));
        let norm = normal_face(sg, p0, p1, p2);
        snorm[0] = add(snorm[0], norm[0]);
        snorm[1] = add(snorm[1], norm[1]);
        snorm[2] = add(snorm[2], norm[2]);
        area = add(area, triangle_area(p0, p1, p2));
    }
    if count == 0 || f64::from(mris_normalize(&mut snorm)) > 0.0 {
        Some((snorm, area))
    } else {
        None
    }
}

/// [`vertex_normal`] in plain IEEE arithmetic (relay 61 of track A, speed): `None` when a NaN
/// arose anywhere, the caller then computes it again with SSE's NaN rules ([`add`], [`mul`], ...).
/// Without a NaN both give the same bits: each operation is the same correctly rounded one in the
/// same order (no fused multiply-add), and SSE's rules differ only in which NaN a NaN operand
/// gives. Relay 66 of track D (speed): on scalars, as `mrismp_NormalFace` and `mrismp_TriangleArea`
/// write them, the accessors' checks out of the face loop where the caller can (the array form
/// left a loop of 200 instructions per face, a third of them moves and calls); a NaN in a face's
/// edges, normal or area flows into the vertex's sums (a product or sum with a NaN operand is a
/// NaN; a length that is a NaN leaves its vector, NaN included, as it is), so the sums and the
/// final length are tested once, at the end.
#[inline]
fn vertex_normal_plain(
    sg: &SurfGlobals,
    vt: &VertexTopology,
    ripped: &impl Fn(usize) -> bool,
    face: &impl Fn(usize) -> [i32; 3],
    xyz: &impl Fn(usize) -> [f32; 3],
) -> Option<Option<([f32; 3], f32)>> {
    #[inline(always)]
    fn normalize(x: &mut f32, y: &mut f32, z: &mut f32) -> f32 {
        let d = (*x * *x + *y * *y + *z * *z).sqrt();
        if d > 0.0 {
            *x /= d;
            *y /= d;
            *z /= d;
        }
        d
    }
    let (mut sx, mut sy, mut sz) = (0.0f32, 0.0f32, 0.0f32);
    let mut area = 0.0f32;
    let mut count = 0;
    let (fl, nl) = (vt.f.as_deref(), vt.n.as_deref());
    for n in 0..usize::from(vt.num) {
        let f = fl.expect("VERTEX_TOPOLOGY::f is NULL")[n];
        let fno = usize::try_from(f).expect("a face number outside the surface");
        if ripped(fno) {
            continue;
        }
        count += 1;
        let corner = usize::from(nl.expect("VERTEX_TOPOLOGY::n is NULL")[n]);
        let (a, b, c) = corners(&face(fno), corner);
        let [x0, y0, z0] = xyz(a);
        let [x1, y1, z1] = xyz(b);
        let [x2, y2, z2] = xyz(c);
        // mrismp_NormalFace: the edges vno2 - vno0 and vno1 - vno2, made unit length
        let (e0x, e0y, e0z) = (x2 - x0, y2 - y0, z2 - z0);
        let (e1x, e1y, e1z) = (x1 - x2, y1 - y2, z1 - z2);
        let (mut ax, mut ay, mut az) = (e0x, e0y, e0z);
        let (mut bx, mut by, mut bz) = (e1x, e1y, e1z);
        normalize(&mut ax, &mut ay, &mut az);
        normalize(&mut bx, &mut by, &mut bz);
        let mut nx = ay * bz - by * az;
        let mut ny = bx * az - ax * bz;
        let mut nz = ax * by - bx * ay;
        if sg.unitize_normal_face != 0 {
            normalize(&mut nx, &mut ny, &mut nz);
        }
        // mrismp_TriangleArea: the same edges' cross product, half its length
        let d1 = e0y * e1z - e1y * e0z;
        let d2 = e1x * e0z - e0x * e1z;
        let d3 = e0x * e1y - e1x * e0y;
        let tri = (d1 * d1 + d2 * d2 + d3 * d3).sqrt() / 2.0;
        sx += nx;
        sy += ny;
        sz += nz;
        area += tri;
    }
    if sx.is_nan() || sy.is_nan() || sz.is_nan() || area.is_nan() {
        return None;
    }
    let d = if count == 0 {
        1.0
    } else {
        normalize(&mut sx, &mut sy, &mut sz)
    };
    if d.is_nan() || sx.is_nan() || sy.is_nan() || sz.is_nan() {
        return None;
    }
    Some((count == 0 || f64::from(d) > 0.0).then_some(([sx, sy, sz], area)))
}

/// `MRISMP_computeNormals(mp, false)`: each ripped face makes its vertices border vertices; each
/// other face with an unripped vertex gets the cross product of two edges as its normal
/// ([`face_area_normal`]). Then each unripped vertex, in up to five rounds: its normal and area
/// ([`vertex_normal`]), the area divided by 3 (2 without `fix_vertex_area`), the original area
/// set to it too when negative; a vertex whose normal has no length is retried in the next round
/// after it and its 1-hop neighbours move by up to a thousandth of a millimetre ([`fnv_hash`] of
/// the round and the vertex number: the vertex's x and y, then for a surface other than a plane
/// or a cut its z and each neighbour's x, y and z, and its unripped faces' normals again), in
/// vertex order, with `vertex <vno>: degenerate normal` on standard error for a sphere's under
/// `DIAG_VERBOSE` and `   k=<vno> <n> nbr = <nbr> / <vnum>` on standard output for each neighbour
/// under `DIAG_SHOW` and `DIAG_VERBOSE`. Returns the vertices still without a normal after the
/// fifth round.
fn mp_compute_normals(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    mp: &mut MrisMp,
    mris: &Mris,
) -> Vec<usize> {
    let nv = usz(mp.nvertices);
    // relay 64 of track D: FreeSurfer runs the face loop and each round's vertex loop on OpenMP's
    // threads (their iterations never meet); relay 70: each part of the faces, and of the
    // vertices, computed and stored on its own thread ([`normals_faces_par`],
    // [`normals_round_par`]), the one thread's result at any count
    normals_faces_par(g.threads, mp);
    let mut pending: Vec<usize> = (0..nv)
        .filter(|&k| shared(&mp.v_ripflag, "v_ripflag")[k] == 0)
        .collect();
    let mut trial = 0;
    while trial < 5 && !pending.is_empty() {
        let mut next = normals_round_par(g.threads, sg, mris, mp, &pending);
        if next.is_empty() {
            pending.clear();
            break;
        }
        next.sort_unstable();
        for &k in &next {
            if reports_degenerate(mp.status) && diag::verbose_on(g) {
                let _ = writeln!(io.err, "vertex {k}: degenerate normal");
            }
            let mut counter = 0;
            let kk = k as i32;
            let r = |c: &mut i32| fnv_hash(trial, kk, c, -RAN, RAN);
            let d = r(&mut counter);
            arr_mut(&mut mp.v_x, "v_x")[k] = add(arr(&mp.v_x, "v_x")[k], d);
            let d = r(&mut counter);
            arr_mut(&mut mp.v_y, "v_y")[k] = add(arr(&mp.v_y, "v_y")[k], d);
            if mp.status == MrisStatus::PLANE || mp.status == MrisStatus::CUT {
                continue;
            }
            let d = r(&mut counter);
            arr_mut(&mut mp.v_z, "v_z")[k] = add(arr(&mp.v_z, "v_z")[k], d);
            let vt = mris.topology(k);
            for (n, vn) in nbrs(mris, k, i32::from(vt.vnum)).into_iter().enumerate() {
                if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
                    let _ = writeln!(io.out, "   k={k:5} {n} nbr = {vn:5} / {}", vt.vnum);
                }
                for a in [&mut mp.v_x, &mut mp.v_y, &mut mp.v_z] {
                    let d = r(&mut counter);
                    let a = arr_mut(a, "v_xyz");
                    a[vn] = add(a[vn], d);
                }
            }
            for n in 0..usize::from(vt.num) {
                let fno = vface(mris, k, n);
                if shared(&mp.f_ripflag, "f_ripflag")[fno] != 0 {
                    continue;
                }
                mp_set_face_area_normal(mp, fno);
            }
        }
        pending = next;
        trial += 1;
    }
    pending
}

/// [`mp_compute_normals`]' face loop on up to `threads` threads in contiguous parts of the faces
/// (relay 70 of track D): each face with an unripped corner gets its normal (`f_norm`, set),
/// written by its part's thread; each ripped face makes its corners border vertices, after the
/// parts, in order (a flag set to 1: the order changes nothing); the rest keep theirs.
fn normals_faces_par(threads: usize, mp: &mut MrisMp) {
    let nf = usz(mp.nfaces);
    let ps = crate::par::parts(threads, nf);
    let MrisMp {
        f_norm_set,
        f_norm,
        f_ripflag,
        v_ripflag,
        faces_topology,
        v_x,
        v_y,
        v_z,
        ..
    } = &mut *mp;
    let frip = shared(f_ripflag, "f_ripflag");
    let rip = shared(v_ripflag, "v_ripflag");
    let faces = arr(faces_topology, "faces_topology");
    let vx = arr(v_x, "v_x");
    let n = vx.len();
    let (vy, vz) = (&arr(v_y, "v_y")[..n], &arr(v_z, "v_z")[..n]);
    let mut sc = crate::par::cut(&mut arr_mut(f_norm_set, "f_normSet")[..nf], &ps).into_iter();
    let mut nc = crate::par::cut(&mut arr_mut(f_norm, "f_norm")[..nf], &ps).into_iter();
    let views: Vec<_> = ps
        .iter()
        .map(|_| (sc.next().expect("a part"), nc.next().expect("a part")))
        .collect();
    let borders = crate::par::run_parts(&ps, views, |lo, hi, (set, norm)| {
        let mut border = Vec::new();
        for k in 0..hi - lo {
            let fno = lo + k;
            let v = faces[fno];
            if frip[fno] != 0 {
                border.push(fno);
            } else if (0..3).any(|vi| rip[vix(v[vi])] == 0) {
                let p = |i: usize| {
                    let q = vix(v[i]);
                    [vx[q], vy[q], vz[q]]
                };
                let nn = face_area_normal([p(0), p(1), p(2)]);
                set[k] = 1;
                norm[k] = FloatXyz {
                    x: nn[0],
                    y: nn[1],
                    z: nn[2],
                };
            }
        }
        border
    });
    for fno in borders.into_iter().flatten() {
        let v = mp_face(mp, fno);
        for n in 0..3 {
            arr_mut(&mut mp.v_border, "v_border")[vix(v[n])] = 1;
        }
    }
}

/// One round of [`mp_compute_normals`]' vertex loop on up to `threads` threads (relay 70 of track
/// D): the pending vertices (in increasing order) in contiguous parts of the vertex numbers, each
/// vertex's normal and area share computed and stored (`v_area`, `v_origarea` when below 0,
/// `v_nx` ...) by its part's thread; those whose normal could not be computed returned in
/// increasing order. Each vertex writes only its own values and reads none that a vertex writes,
/// so the result is the one thread's at any count.
fn normals_round_par(
    threads: usize,
    sg: &SurfGlobals,
    mris: &Mris,
    mp: &mut MrisMp,
    pending: &[usize],
) -> Vec<usize> {
    let nv = usz(mp.nvertices);
    let ps = if pending.len() < crate::par::MIN_PARALLEL {
        vec![(0, nv)]
    } else {
        crate::par::parts(threads, nv)
    };
    let MrisMp {
        v_area,
        v_origarea,
        v_nx,
        v_ny,
        v_nz,
        f_ripflag,
        faces_topology,
        v_x,
        v_y,
        v_z,
        ..
    } = &mut *mp;
    let frip = shared(f_ripflag, "f_ripflag");
    let faces = arr(faces_topology, "faces_topology");
    let vx = arr(v_x, "v_x");
    let n = vx.len();
    let (vy, vz) = (&arr(v_y, "v_y")[..n], &arr(v_z, "v_z")[..n]);
    let mut cols: Vec<std::vec::IntoIter<&mut [f32]>> = [v_area, v_origarea, v_nx, v_ny, v_nz]
        .into_iter()
        .map(|c| crate::par::cut(&mut arr_mut(c, "v_area")[..nv], &ps).into_iter())
        .collect();
    let views: Vec<(&[usize], Vec<&mut [f32]>)> = ps
        .iter()
        .map(|&(lo, hi)| {
            let a = pending.partition_point(|&k| k < lo);
            let b = pending.partition_point(|&k| k < hi);
            (
                &pending[a..b],
                cols.iter_mut()
                    .map(|it| it.next().expect("a part"))
                    .collect(),
            )
        })
        .collect();
    let next = crate::par::run_parts(&ps, views, |lo, _, (mine, c)| {
        let Ok([area, origarea, nx, ny, nz]) = <[&mut [f32]; 5]>::try_from(c) else {
            unreachable!("five columns")
        };
        let mut next = Vec::new();
        for &k in mine {
            match vertex_normal(
                sg,
                mris.topology(k),
                &|f| frip[f] != 0,
                &|f| faces[f],
                &|v| [vx[v], vy[v], vz[v]],
            ) {
                Some((snorm, a)) => {
                    let a = vertex_area_share(sg, a);
                    let i = k - lo;
                    area[i] = a;
                    if origarea[i] < 0.0 {
                        origarea[i] = a;
                    }
                    nx[i] = snorm[0];
                    ny[i] = snorm[1];
                    nz[i] = snorm[2];
                }
                None => next.push(k),
            }
        }
        next
    });
    next.into_iter().flatten().collect()
}

/// The per-vertex values of the sphere's distance formula (`PerVertexInfo`).
#[derive(Clone, Copy, Default)]
pub(crate) struct SphereInfo {
    pub ripped: bool,
    pub ripped_or_zero_length: bool,
    pub unnormalized: [f32; 3],
    pub length: f32,
    pub normalized: Xyz,
}

/// A vertex's [`SphereInfo`].
pub(crate) fn sphere_info(ripped: bool, p: [f32; 3]) -> SphereInfo {
    let mut i = SphereInfo {
        ripped,
        ripped_or_zero_length: ripped,
        ..SphereInfo::default()
    };
    if ripped {
        return i;
    }
    i.unnormalized = p;
    let (nrm, len) = xyz_normalized_load(p[0], p[1], p[2]);
    i.normalized = nrm;
    i.length = len;
    if len.abs() < f32::EPSILON {
        i.ripped_or_zero_length = true;
    }
    i
}

/// The sphere's distance from `vi` to `vi2`: 0 when `vi2` is ripped or at the origin, else the
/// angle between them (`|XYZApproxAngle_knownLength|`) times `vi`'s radius.
pub(crate) fn sphere_distance(vi: &SphereInfo, vi2: &SphereInfo) -> f32 {
    if vi2.ripped_or_zero_length {
        return 0.0;
    }
    let [x2, y2, z2] = vi2.unnormalized;
    // relay 73 of track D (speed): `XYZApproxAngle_knownLength` in plain arithmetic first (the
    // same operations in the same order: the same bits unless a NaN arises, and a NaN anywhere
    // reaches the result), the SSE-rule computation only for a NaN result
    {
        let n = &vi.normalized;
        let dot = ((f64::from(n.x) * f64::from(x2) + f64::from(n.y) * f64::from(y2))
            + f64::from(z2) * f64::from(n.z)) as f32;
        let mut norm = vi2.length;
        if dot.abs() > norm {
            norm = dot.abs();
        }
        let acos_input = f64::from(dot / norm);
        let angle = if acos_input < f64::from(0.99f32) {
            larmorx_core::math::acos(acos_input) as f32
        } else {
            (2.0 * (1.0 - acos_input)).sqrt() as f32
        };
        let d = angle.abs() * vi.length;
        if !d.is_nan() {
            return d;
        }
    }
    let angle = larmorx_freesurfer_core::matrix_ops::xyz_approx_angle_known_length(
        &vi.normalized,
        x2,
        y2,
        z2,
        vi2.length,
    )
    .abs();
    mul(angle, vi.length)
}

/// The plane formula's distance: `sqrt(xd² + yd² + zd²)` in `float`, summed as the copy's worker
/// is compiled: `zd² + (yd² + xd²)`.
pub(crate) fn plane_distance(p: [f32; 3], q: [f32; 3]) -> f32 {
    let (xd, yd, zd) = (sub(p[0], q[0]), sub(p[1], q[1]), sub(p[2], q[2]));
    sqrt(add(mul(zd, zd), add(mul(yd, yd), mul(xd, xd))))
}

/// [`plane_distance`] in plain arithmetic first (speed, relay 66 of track D): the same operations
/// in the same order give the same bits unless a NaN arises, and a NaN anywhere reaches the root
/// (a difference, product, sum or root of a NaN is a NaN; a sum of squares is never negative), so
/// only a NaN root is computed again with SSE's NaN rules.
#[inline(always)]
fn plane_distance_plain_first(p: [f32; 3], q: [f32; 3]) -> f32 {
    let (xd, yd, zd) = (p[0] - q[0], p[1] - q[1], p[2] - q[2]);
    let r = (zd * zd + (yd * yd + xd * xd)).sqrt();
    if !r.is_nan() {
        return r;
    }
    // the coordinates by value (registers): arrays by reference made the loop store them
    plane_distance_cold(p[0], p[1], p[2], q[0], q[1], q[2])
}

#[cold]
#[inline(never)]
fn plane_distance_cold(px: f32, py: f32, pz: f32, qx: f32, qy: f32, qz: f32) -> f32 {
    plane_distance([px, py, pz], [qx, qy, qz])
}

/// How [`distances_par`] computes a vertex's distances.
enum DistOf<'a> {
    /// The plane formula from the copy's coordinates.
    Plane,
    /// The sphere's formula from each vertex's values.
    Sphere(&'a [SphereInfo]),
}

/// The copy's distances made ([`make_dist`]) and computed straight into them on up to `threads`
/// threads, in contiguous parts of the vertices (relay 70 of track D: no list waits for one
/// thread to store it): each vertex's buffer, capacity, parked buffer and the surface's stored
/// buffer it may take are its own, and its distances read only the copy's coordinates (or the
/// sphere's values) and the surface's neighbour lists, so the result is the serial loop's at any
/// thread count. The plane formula's count of unripped vertices whose `x` is not 0 is returned.
/// `None` when the parts cannot be cut (no stored buffers, arrays shorter than the surface): the
/// caller's serial loop then runs.
fn distances_par(threads: usize, mp: &mut MrisMp, mris: &mut Mris, how: &DistOf) -> Option<i32> {
    let nv = usz(mp.nvertices);
    if usz(mris.nvertices) != nv
        || mris.dist_storage.as_ref().is_none_or(|s| s.len() < nv)
        || mp.v_dist.as_ref().is_none_or(|d| d.len() < nv)
        || mp.v_dist_capacity.as_ref().is_none_or(|d| d.len() < nv)
        || mp.v_dist_buffer.as_ref().is_some_and(|b| b.len() < nv)
        || mp.v_x.as_ref().is_none_or(|d| d.len() < nv)
        || mp.v_y.as_ref().is_none_or(|d| d.len() < nv)
        || mp.v_z.as_ref().is_none_or(|d| d.len() < nv)
    {
        return None;
    }
    let ps = crate::par::parts(threads, nv);
    let Mris {
        vertices,
        vertices_topology,
        dist_storage,
        ..
    } = mris;
    let verts: &[Vertex] = if nv == 0 {
        &[]
    } else {
        &vertices.as_deref().expect("MRIS::vertices is NULL")[..nv]
    };
    let tops: &[VertexTopology] = if nv == 0 {
        &[]
    } else {
        &vertices_topology
            .as_deref()
            .expect("MRIS::vertices_topology is NULL")[..nv]
    };
    let storage = &mut dist_storage.as_mut().expect("checked")[..nv];
    let MrisMp {
        v_dist,
        v_dist_capacity,
        v_dist_buffer,
        v_ripflag,
        v_vsize,
        v_x,
        v_y,
        v_z,
        ..
    } = mp;
    let rip = shared(v_ripflag, "v_ripflag");
    let vsizes = shared(v_vsize, "v_VSize");
    let (vx, vy, vz) = (
        &v_x.as_deref().expect("checked")[..nv],
        &v_y.as_deref().expect("checked")[..nv],
        &v_z.as_deref().expect("checked")[..nv],
    );
    type Views<'a> = (
        &'a mut [Option<ThinList<f32>>],
        &'a mut [Option<ThinList<f32>>],
        &'a mut [i32],
        Option<&'a mut [Option<ThinList<f32>>]>,
    );
    let mut sc = crate::par::cut(storage, &ps).into_iter();
    let mut dc = crate::par::cut(&mut v_dist.as_mut().expect("checked")[..nv], &ps).into_iter();
    let mut cc =
        crate::par::cut(&mut v_dist_capacity.as_mut().expect("checked")[..nv], &ps).into_iter();
    let mut bc = v_dist_buffer
        .as_mut()
        .map(|b| crate::par::cut(&mut b[..nv], &ps).into_iter());
    let views: Vec<Views> = ps
        .iter()
        .map(|_| {
            (
                sc.next().expect("a part"),
                dc.next().expect("a part"),
                cc.next().expect("a part"),
                bc.as_mut().map(|it| it.next().expect("a part")),
            )
        })
        .collect();
    let counts = crate::par::run_parts(&ps, views, |lo, hi, (st, ds, caps, mut parked)| {
        let mut nonzero_x = 0i32;
        for k in 0..hi - lo {
            let vno = lo + k;
            let ripped = match how {
                DistOf::Plane => rip[vno] != 0,
                DistOf::Sphere(info) => info[vno].ripped,
            };
            if ripped {
                continue;
            }
            if matches!(how, DistOf::Plane) && vx[vno] != 0.0 {
                nonzero_x += 1;
            }
            // `MRISMP_makeDist(mp, vno)`
            let cap = caps[k];
            let needed = cap.max(vsizes[vno]);
            if needed <= cap {
                if ds[k].is_none() {
                    ds[k] = parked.as_mut().and_then(|b| b[k].take());
                }
            } else {
                let p = parked.as_mut().and_then(|b| b[k].take());
                let buf = match ds[k].take().or(p) {
                    Some(mut b) => {
                        b.resize(usz(needed), 0.0);
                        b
                    }
                    None => {
                        // `mrisStealDistStore`
                        let mut b = if verts[vno].dist.is_none() {
                            st[k].take().unwrap_or_default()
                        } else {
                            ThinList::new()
                        };
                        b.resize(usz(needed), 0.0);
                        b
                    }
                };
                ds[k] = Some(buf);
                caps[k] = needed;
            }
            let t = &tops[vno];
            let vtotal = usz(i32::from(t.vtotal));
            if vtotal == 0 {
                continue;
            }
            let list = &t.v.as_ref().expect("VERTEX_TOPOLOGY::v is NULL")[..vtotal];
            let d = &mut ds[k].as_mut().expect("the copy's distances are NULL")[..vtotal];
            match how {
                DistOf::Plane => {
                    let p = [vx[vno], vy[vno], vz[vno]];
                    for (o, &n) in d.iter_mut().zip(list) {
                        let n = vix(n);
                        *o = plane_distance_plain_first(p, [vx[n], vy[n], vz[n]]);
                    }
                }
                DistOf::Sphere(info) => {
                    for (o, &n) in d.iter_mut().zip(list) {
                        *o = sphere_distance(&info[vno], &info[vix(n)]);
                    }
                }
            }
        }
        nonzero_x
    });
    Some(counts.iter().sum())
}

/// `MRISMP_computeVertexDistancesWkr(mp, new_dist_nsize, false)`: as
/// [`crate::metric::compute_vertex_distances_wkr`] on the copy (its coordinates and `status`, its
/// distances made by [`make_dist`], the buffers' array first): `new_dist_nsize` outside `1..=3`
/// fails an assertion (lines 15, 16; FS-03). The copy's only caller never checks.
fn mp_compute_vertex_distances_wkr(
    g: &mut Globals,
    io: &mut Io,
    mp: &mut MrisMp,
    mris: &mut Mris,
    new_dist_nsize: i32,
) -> Result<(), Fatal> {
    for (ok, line, tst) in [
        (0 < new_dist_nsize, 15, "0 < new_dist_nsize"),
        (new_dist_nsize <= 3, 16, "new_dist_nsize <= 3"),
    ] {
        if !ok {
            return Err(diag::assert_failed(
                g,
                io.out,
                io.err,
                &extracted_h(),
                line,
                tst,
            ));
        }
    }
    let nv = usz(mp.nvertices);
    // FreeSurfer makes the buffers' array here (`calloc`); the copy's is made when a buffer is
    // parked (relay 66 of track D: its memory at the metric properties' peak)
    let formula = aaa::status_distance_formula(g, io.out, io.err, mp.status)?;
    let mut nonzero_x = 0i32;
    // relay 65 of track D: FreeSurfer runs these loops on OpenMP's threads (integer reductions);
    // here each vertex's distances are computed on the run's threads into one buffer per thread
    // (relay 60 of track A: no allocation per vertex) and stored in order
    // ([`crate::par::map_store_lists`]): the one thread's result at any count
    let threads = g.threads;
    let mut state = (mp, mris);
    match formula {
        DistanceFormula::Formula0 => {
            if let Some(n) = distances_par(threads, state.0, state.1, &DistOf::Plane) {
                return nonzero_x_check(g, io, n);
            }
            crate::par::map_store_lists(
                threads,
                nv,
                &mut state,
                |(mp, mris), vno, ds: &mut Vec<f32>| {
                    if shared(&mp.v_ripflag, "v_ripflag")[vno] != 0 {
                        return None;
                    }
                    // the columns cut to one length: one bounds check covers a neighbour's three
                    // (speed, relay 66 of track D)
                    let vx = arr(&mp.v_x, "v_x");
                    let nvx = vx.len();
                    let (vy, vz) = (&arr(&mp.v_y, "v_y")[..nvx], &arr(&mp.v_z, "v_z")[..nvx]);
                    let p = [vx[vno], vy[vno], vz[vno]];
                    let vtotal = i32::from(mris.topology(vno).vtotal);
                    ds.extend(
                        nbrs_iter(mris, vno, vtotal)
                            .map(|n| plane_distance_plain_first(p, [vx[n], vy[n], vz[n]])),
                    );
                    Some(p[0] != 0.0)
                },
                |(mp, mris), vno, step, ds| {
                    let Some(nz) = step else { return };
                    make_dist(mp, mris, vno);
                    if nz {
                        nonzero_x += 1;
                    }
                    store(mp, vno, ds);
                },
            );
        }
        DistanceFormula::Formula1 => {
            let info: Vec<SphereInfo> = {
                let mp: &MrisMp = state.0;
                let mut info = Vec::new();
                crate::par::map_store(
                    threads,
                    nv,
                    &mut info,
                    |_, v| sphere_info(shared(&mp.v_ripflag, "v_ripflag")[v] != 0, mp_xyz(mp, v)),
                    |info, _, i| info.push(i),
                );
                info
            };
            nonzero_x = info
                .iter()
                .filter(|i| !i.ripped && i.unnormalized[0] != 0.0)
                .count() as i32;
            let info = &info;
            if distances_par(threads, state.0, state.1, &DistOf::Sphere(info)).is_some() {
                return nonzero_x_check(g, io, nonzero_x);
            }
            crate::par::map_store_lists(
                threads,
                nv,
                &mut state,
                |(_, mris), vno, ds: &mut Vec<f32>| {
                    if info[vno].ripped {
                        return None;
                    }
                    let vtotal = i32::from(mris.topology(vno).vtotal);
                    ds.extend(
                        nbrs_iter(mris, vno, vtotal).map(|n| sphere_distance(&info[vno], &info[n])),
                    );
                    Some(())
                },
                |(mp, mris), vno, step, ds| {
                    if step.is_none() {
                        return;
                    }
                    make_dist(mp, mris, vno);
                    store(mp, vno, ds);
                },
            );
        }
    }
    nonzero_x_check(g, io, nonzero_x)
}

/// The distances' end: no unripped vertex with an `x` other than 0 is a logic problem (`all xyz
/// inputs zero - cant fix`, line 232).
fn nonzero_x_check(g: &mut Globals, io: &mut Io, nonzero_x: i32) -> Result<(), Fatal> {
    if nonzero_x == 0 {
        cope_with_logic_problem2(
            g,
            io.env,
            io.out,
            io.err,
            None,
            "all xyz inputs zero - cant fix",
            &extracted_h(),
            232,
            "MRISMP_computeVertexDistancesWkr",
        )?;
    }
    Ok(())
}

fn store(mp: &mut MrisMp, vno: usize, ds: &[f32]) {
    if ds.is_empty() {
        return;
    }
    let d = arr_mut(&mut mp.v_dist, "v_dist")[vno]
        .as_mut()
        .expect("the copy's distances are NULL");
    d[..ds.len()].copy_from_slice(ds);
}

/// A face's values of `MRIScomputeTriangleProperties`.
pub(crate) struct TriangleProps {
    pub area: f32,
    pub norm: [f32; 3],
    pub angle: AnglesPerTriangle,
}

/// `V3_CROSS_PRODUCT(a, b, c)` (`include/matrix.h`): `a.y b.z - a.z b.y`, `a.z b.x - a.x b.z`,
/// `a.x b.y - a.y b.x`, the first product compiled as `b.z a.y` (both instances).
fn v3_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        sub(mul(b[2], a[1]), mul(a[2], b[1])),
        sub(mul(a[2], b[0]), mul(a[0], b[2])),
        sub(mul(a[0], b[1]), mul(a[1], b[0])),
    ]
}

/// `VectorTripleProduct(v1, v2, v3)` (`utils/matrix.cpp`, out of line; fs.core's
/// `matrix_ops::vector_triple_product` on three 3-vectors): `x3 (y1 z2 - z1 y2)`, then `+ y3 (z1
/// x2 - x1 z2)`, then `+ z3 (x1 y2 - y1 x2)`.
fn triple_product(v1: [f32; 3], v2: [f32; 3], v3: [f32; 3]) -> f32 {
    let [x1, y1, z1] = v1;
    let [x2, y2, z2] = v2;
    let [x3, y3, z3] = v3;
    let cross = |a: f32, b: f32, c: f32, d: f32| sub(mul(a, b), mul(c, d));
    let mut total = mul(x3, cross(y1, z2, z1, y2));
    total = add(total, mul(y3, cross(z1, x2, x1, z2)));
    add(total, mul(z3, cross(x1, y2, y1, x2)))
}

/// Which instance of `MRIScomputeTriangleProperties_extracted.h`: the surface's
/// (`MRIScomputeTriangleProperties`) or the copy's (`MRISMP_computeTriangleProperties`), whose
/// compiled code differ in one product.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Instance {
    Surface,
    Copy,
}

/// A face's area, unit normal and corner angles as `MRIScomputeTriangleProperties` computes them
/// from its corners: `n = (p1 - p0) x (p2 - p0)` (`V3_CROSS_PRODUCT`), the area half its length
/// (`V3_LEN`, compiled as `sqrt(z² + (x² + y²))`), the normal `n` times `s = 1 / |n|`
/// (`V3_NORMALIZE`: `s` 1 when the length, compiled as `sqrt((y² + x²) + z²)`, is below
/// `FLT_EPSILON`; the third product `n.z s` for the surface's instance, `s n.z` for the copy's); at
/// corner `k` with the edges `a` and `b` to `(p2, p1)`, `(p0, p2)`, `(p1, p0)` for `k` 0, 1, 2,
/// the angle `fastApproxAtan2f((b x a) . normal, a . b)`, the dot product compiled as `a.z b.z +
/// (a.x b.x + a.y b.y)`.
///
/// For the arctangent's choice already made ([`fast_approx_atan2f_choice`]); with whether FS-06's
/// notice is due ([`fast_approx_atan2f_note`]). Touches no state (relay 65 of track D: a face
/// loop's values computed on the run's threads).
pub(crate) fn triangle_props_value(
    use_atan2f: bool,
    p: [[f32; 3]; 3],
    instance: Instance,
) -> (TriangleProps, bool) {
    let [p0, p1, p2] = p;
    let n = v3_cross(diff3(p1, p0), diff3(p2, p0));
    let sq = |x: f32| mul(x, x);
    let area = mul(sqrt(add(sq(n[2]), add(sq(n[0]), sq(n[1])))), 0.5);
    let len = sqrt(add(add(sq(n[1]), sq(n[0])), sq(n[2])));
    let s = if len.abs() < f32::EPSILON {
        1.0
    } else {
        div(1.0, len)
    };
    let nz = match instance {
        Instance::Surface => mul(n[2], s),
        Instance::Copy => mul(s, n[2]),
    };
    let norm = [mul(n[0], s), mul(n[1], s), nz];
    let mut angle = [0.0f32; 3];
    let mut note = false;
    for ano in 0..3 {
        let (vo, va, vb) = match ano {
            0 => (p0, p2, p1),
            1 => (p1, p0, p2),
            _ => (p2, p1, p0),
        };
        let ea = diff3(va, vo);
        let eb = diff3(vb, vo);
        let cross = triple_product(eb, ea, norm);
        let dot = add(mul(ea[2], eb[2]), add(mul(ea[0], eb[0]), mul(ea[1], eb[1])));
        let (a, n) = fast_approx_atan2f_value(use_atan2f, cross, dot);
        angle[ano] = a;
        note |= n;
    }
    (TriangleProps { area, norm, angle }, note)
}

/// A vertex's area of `MRIScomputeTriangleProperties`: the `float` sum of its unripped faces'
/// areas, divided by 3 (2 without `fix_vertex_area`).
pub(crate) fn vertex_face_area(
    sg: &SurfGlobals,
    mris: &Mris,
    vno: usize,
    ripped: &impl Fn(usize) -> bool,
    area: &impl Fn(usize) -> f32,
) -> f32 {
    let mut a = 0.0f32;
    for n in 0..usize::from(mris.topology(vno).num) {
        let fno = vface(mris, vno, n);
        if !ripped(fno) {
            a = add(a, area(fno));
        }
    }
    vertex_area_share(sg, a)
}

/// `MRISMP_computeTriangleProperties(mp)`: each unripped face's area, unit normal and angles
/// ([`triangle_props_value`]); `total_area` the reproducible sum of the areas ([`romp_partials`]) in
/// double, rounded to `float`; each unripped vertex's area ([`vertex_face_area`]).
fn mp_compute_triangle_properties(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    mp: &mut MrisMp,
    mris: &Mris,
) {
    // relay 65 of track D: FreeSurfer runs the face loop (its reproducible ranges) and the vertex
    // loop on OpenMP's threads; here each range's values and partial sum are computed on the
    // run's threads and stored in order, the vertex areas as [`crate::par::map_store`] does, the
    // one thread's result at any count. The arctangent's choice is made first, as the first face
    // computed makes it (its line printed then).
    let ranges = romp_partials(0, mp.nfaces);
    let nf = usz(mp.nfaces);
    let any = mp
        .f_ripflag
        .as_deref()
        .is_some_and(|r| r.iter().take(nf).any(|&x| x == 0));
    let use_atan2f = any && fast_approx_atan2f_choice(g, io.env, io.out);
    if let Some(partial) = mp_triangle_faces_in_place(g, mp, &ranges, use_atan2f) {
        mp.total_area = romp_total(0.0, &partial) as f32;
    } else {
        mp_triangle_faces_stored(g, mp, &ranges, use_atan2f);
    }
    mp_vertex_areas(g, sg, mp, mris);
}

/// `mrismp_ComputeTriangleProperties`' face loop with each range writing its faces' area, normal
/// and angles into its own part of the copy's columns on its thread (relay 68 of track D: the
/// memory and the one-thread store of a full-length array of values, 32 bytes a face, saved):
/// the ranges' partial sums in order, after the arctangent's notes in the ranges' order. `None`
/// (nothing done) when a column is missing or shorter than the faces: [`mp_triangle_faces_stored`]
/// then fails where FreeSurfer's would.
fn mp_triangle_faces_in_place(
    g: &mut Globals,
    mp: &mut MrisMp,
    ranges: &[(i32, i32)],
    use_atan2f: bool,
) -> Option<Vec<f64>> {
    let end = ranges.last().map_or(0, |&(_, hi)| usz(hi));
    let fits = |len: Option<usize>| len.is_some_and(|l| l >= end);
    if !(fits(mp.f_area.as_ref().map(Vec::len))
        && fits(mp.f_norm_set.as_ref().map(Vec::len))
        && fits(mp.f_norm.as_ref().map(Vec::len))
        && fits(mp.f_angle.as_ref().map(Vec::len)))
    {
        return None;
    }
    let mut area = mp.f_area.take().expect("checked");
    let mut norm_set = mp.f_norm_set.take().expect("checked");
    let mut norm = mp.f_norm.take().expect("checked");
    let mut angle = mp.f_angle.take().expect("checked");
    let parts = {
        let mut views = Vec::with_capacity(ranges.len());
        let (mut a, mut b, mut c, mut d) = (
            &mut area[..],
            &mut norm_set[..],
            &mut norm[..],
            &mut angle[..],
        );
        let mut pos = 0;
        for &(lo, hi) in ranges {
            let (lo, hi) = (usz(lo), usz(hi));
            let (skip, len) = (lo - pos, hi - lo);
            let (va, ra) = std::mem::take(&mut a)[skip..].split_at_mut(len);
            let (vb, rb) = std::mem::take(&mut b)[skip..].split_at_mut(len);
            let (vc, rc) = std::mem::take(&mut c)[skip..].split_at_mut(len);
            let (vd, rd) = std::mem::take(&mut d)[skip..].split_at_mut(len);
            views.push((va, vb, vc, vd));
            (a, b, c, d, pos) = (ra, rb, rc, rd, hi);
        }
        crate::par::map_ranges_with(
            g.threads,
            ranges,
            &*mp,
            views,
            |mp, lo, hi, (va, vb, vc, vd)| {
                let rip = shared(&mp.f_ripflag, "f_ripflag");
                let (mut s, mut note) = (0.0f64, false);
                for fno in lo..hi {
                    if rip[fno] != 0 {
                        continue;
                    }
                    let (t, n) =
                        triangle_props_value(use_atan2f, mp_face_xyz(mp, fno), Instance::Copy);
                    // `reduction_total_area += area` compiled as `area + partial`
                    s = add64(f64::from(t.area), s);
                    note |= n;
                    let k = fno - lo;
                    va[k] = t.area;
                    // mp_set_face_norm
                    vb[k] = 1;
                    vc[k] = FloatXyz {
                        x: t.norm[0],
                        y: t.norm[1],
                        z: t.norm[2],
                    };
                    vd[k] = t.angle;
                }
                (s, note)
            },
        )
    };
    mp.f_area = Some(area);
    mp.f_norm_set = Some(norm_set);
    mp.f_norm = Some(norm);
    mp.f_angle = Some(angle);
    let mut partial = Vec::with_capacity(parts.len());
    for (s, note) in parts {
        if note {
            fast_approx_atan2f_note(g);
        }
        partial.push(s);
    }
    Some(partial)
}

/// The face loop as relay 65 of track D wrote it (each range's values computed on the threads,
/// then stored in order on one thread): kept for a copy whose face columns are missing or short,
/// where the store fails as FreeSurfer's would.
fn mp_triangle_faces_stored(
    g: &mut Globals,
    mp: &mut MrisMp,
    ranges: &[(i32, i32)],
    use_atan2f: bool,
) {
    let parts = crate::par::map_ranges(g.threads, ranges, &*mp, |mp, lo, hi| {
        let rip = shared(&mp.f_ripflag, "f_ripflag");
        let mut faces = Vec::with_capacity(hi - lo);
        let (mut s, mut note) = (0.0f64, false);
        for fno in lo..hi {
            if rip[fno] != 0 {
                faces.push(None);
                continue;
            }
            let (t, n) = triangle_props_value(use_atan2f, mp_face_xyz(mp, fno), Instance::Copy);
            // `reduction_total_area += area` compiled as `area + partial`
            s = add64(f64::from(t.area), s);
            note |= n;
            faces.push(Some(t));
        }
        (faces, s, note)
    });
    let mut partial = Vec::with_capacity(parts.len());
    for (&(lo, _), (faces, s, note)) in ranges.iter().zip(parts) {
        if note {
            fast_approx_atan2f_note(g);
        }
        for (k, t) in faces.into_iter().enumerate() {
            let Some(t) = t else { continue };
            let fno = usz(lo) + k;
            arr_mut(&mut mp.f_area, "f_area")[fno] = t.area;
            mp_set_face_norm(mp, fno, t.norm);
            arr_mut(&mut mp.f_angle, "f_angle")[fno] = t.angle;
        }
        partial.push(s);
    }
    mp.total_area = romp_total(0.0, &partial) as f32;
}

/// `mrismp_ComputeTriangleProperties`' vertex loop: each unripped vertex's area from its faces'
/// (relay 70 of track D: computed and stored by each part's thread, in contiguous parts of the
/// vertices; a vertex reads only the faces' areas, so the result is the one thread's at any
/// count).
fn mp_vertex_areas(g: &Globals, sg: &SurfGlobals, mp: &mut MrisMp, mris: &Mris) {
    let nv = usz(mp.nvertices);
    let MrisMp {
        v_area,
        v_ripflag,
        f_ripflag,
        f_area,
        ..
    } = mp;
    let rip = shared(v_ripflag, "v_ripflag");
    let (frip, fa) = (shared(f_ripflag, "f_ripflag"), arr(f_area, "f_area"));
    let va = v_area.as_mut().expect("MRIS_MP::v_area is NULL");
    let ps = crate::par::parts(g.threads, nv);
    let views = crate::par::cut(&mut va[..nv], &ps);
    crate::par::run_parts(&ps, views, |lo, hi, out| {
        for vno in lo..hi {
            if rip[vno] != 0 {
                continue;
            }
            out[vno - lo] = vertex_face_area(sg, mris, vno, &|f| frip[f] != 0, &|f| fa[f]);
        }
    });
}

/// The mean and the standard deviation of the 1-hop distances between unripped neighbours, as
/// `MRIScomputeAvgInterVertexDist` sums them (reproducible sums of `d`, `d²` and the count, in
/// double) and computes them: `Sum / N`, `sqrt(N (Sum2 / N - Avg²) / (N - 1))`.
pub(crate) fn avg_dist(
    errno: &mut i32,
    threads: usize,
    mris: &Mris,
    ripped: &(impl Fn(usize) -> bool + Sync),
    dist: &(impl Fn(usize, usize) -> f32 + Sync),
) -> (f64, f64) {
    // relay 65 of track D: the ranges' sums on the run's threads (FreeSurfer's OpenMP loop),
    // added in the ranges' order: the one thread's sums at any count
    let ranges = romp_partials(0, mris.nvertices);
    let parts = crate::par::map_ranges(threads, &ranges, mris, |mris, lo, hi| {
        // relay 73 of track D (speed): plain arithmetic first (the same operations in the same
        // order: the same bits unless a NaN arises, and a NaN in a sum stays there), the range
        // again with SSE's NaN rules only when a sum came out NaN
        let (mut sum, mut sum2, mut n) = (0.0f64, 0.0f64, 0.0f64);
        for vno in lo..hi {
            if ripped(vno) {
                continue;
            }
            let vnum = i32::from(mris.topology(vno).vnum);
            for (m, vno2) in nbrs_iter(mris, vno, vnum).enumerate() {
                if ripped(vno2) {
                    continue;
                }
                let d = f64::from(dist(vno, m));
                sum += d;
                // `Sum2 += d*d` (compiled as `d*d + Sum2`: the operands' order matters only for
                // a NaN, which the second pass gives)
                sum2 += d * d;
                n += 1.0;
            }
        }
        if !(sum.is_nan() || sum2.is_nan()) {
            return (sum, sum2, n);
        }
        let (mut sum, mut sum2, mut n) = (0.0f64, 0.0f64, 0.0f64);
        for vno in lo..hi {
            if ripped(vno) {
                continue;
            }
            let vnum = i32::from(mris.topology(vno).vnum);
            for (m, vno2) in nbrs_iter(mris, vno, vnum).enumerate() {
                if ripped(vno2) {
                    continue;
                }
                let d = f64::from(dist(vno, m));
                sum = add64(sum, d);
                sum2 = add64(mul64(d, d), sum2);
                n = add64(n, 1.0);
            }
        }
        (sum, sum2, n)
    });
    let s: Vec<f64> = parts.iter().map(|p| p.0).collect();
    let s2: Vec<f64> = parts.iter().map(|p| p.1).collect();
    let c: Vec<f64> = parts.iter().map(|p| p.2).collect();
    let sum = romp_total(0.0, &s);
    let sum2 = romp_total(0.0, &s2);
    let n = romp_total(0.0, &c);
    let avg = div64(sum, n);
    let arg = div64(
        mul64(n, sub64(div64(sum2, n), mul64(avg, avg))),
        sub64(n, 1.0),
    );
    (avg, sqrt64_errno(errno, arg))
}

/// glibc's `sqrt` of a `double` (the compiled `sqrtsd` falls back on it for a NaN result): `errno`
/// `EDOM` for an argument below 0 (a variance that rounding made negative, or one divided by 0).
pub(crate) fn sqrt64_errno(errno: &mut i32, x: f64) -> f64 {
    if x < 0.0 {
        *errno = 33;
    }
    sqrt64(x)
}

/// `MRISMP_computeAvgInterVertexDist(mp, &mp->std_vertex_dist)`.
fn mp_compute_avg_inter_vertex_dist(errno: &mut i32, threads: usize, mp: &mut MrisMp, mris: &Mris) {
    let (avg, std) = {
        let rip = shared(&mp.v_ripflag, "v_ripflag");
        let d = arr(&mp.v_dist, "v_dist");
        avg_dist(errno, threads, mris, &|v| rip[v] != 0, &|v, m| {
            d[v].as_ref().expect("the copy's distances are NULL")[m]
        })
    };
    mp.std_vertex_dist = std;
    mp.avg_vertex_dist = avg;
}

/// The orientation test of `mrisOrientEllipsoid`: `(x0 + x1 + x2) nx + (y0 + y1 + y2) ny + (z0 +
/// z1 + z2) nz < 0` in `float`.
pub(crate) fn points_inwards(p: [[f32; 3]; 3], n: [f32; 3]) -> bool {
    let c = |k: usize| add(add(p[0][k], p[1][k]), p[2][k]);
    let dot = add(add(mul(c(0), n[0]), mul(c(1), n[1])), mul(c(2), n[2]));
    dot < 0.0
}

/// `mrismp_OrientEllipsoid(mp)`: each unripped face whose normal points inwards
/// ([`points_inwards`]) gets its area, normal and angles negated (times -1); `total_area` the
/// reproducible sum of the non-negative areas, `neg_area` of the negated negative ones,
/// `neg_orig_area` of their faces' original areas, each rounded to `float`.
fn mp_orient_ellipsoid(mp: &mut MrisMp) {
    let (mut ta, mut na, mut noa) = (Vec::new(), Vec::new(), Vec::new());
    for (lo, hi) in romp_partials(0, mp.nfaces) {
        let (mut t, mut n, mut o) = (0.0f64, 0.0f64, 0.0f64);
        for fno in lo as usize..hi as usize {
            if shared(&mp.f_ripflag, "f_ripflag")[fno] != 0 {
                continue;
            }
            let fnorm = arr(&mp.f_norm, "f_norm")[fno];
            if points_inwards(mp_face_xyz(mp, fno), [fnorm.x, fnorm.y, fnorm.z]) {
                // `*= -1.0f` compiled as a sign flip
                let a = &mut arr_mut(&mut mp.f_area, "f_area")[fno];
                *a = -*a;
                let nn = &mut arr_mut(&mut mp.f_norm, "f_norm")[fno];
                (nn.x, nn.y, nn.z) = (-nn.x, -nn.y, -nn.z);
                for x in arr_mut(&mut mp.f_angle, "f_angle")[fno].iter_mut() {
                    *x = -*x;
                }
            }
            let a = arr(&mp.f_area, "f_area")[fno];
            // each term first (`term + partial`)
            if a >= 0.0 {
                t = add64(f64::from(a), t);
            } else {
                n = add64(f64::from(-a), n);
                o = add64(f64::from(shared(&mp.f_norm_orig_area, "")[fno]), o);
            }
        }
        ta.push(t);
        na.push(n);
        noa.push(o);
    }
    mp.total_area = romp_total(0.0, &ta) as f32;
    mp.neg_area = romp_total(0.0, &na) as f32;
    mp.neg_orig_area = romp_total(0.0, &noa) as f32;
}

/// `mrismp_OrientPlane(mp)`: each unripped face whose normal's z is negative gets its area and
/// angles negated (times -1) and its normal negated; `total_area`, `neg_area` and
/// `neg_orig_area` the `float` sums of the non-negative areas, the negated negative ones and their
/// faces' original areas. Each unripped vertex: a negative normal z negated (times -1) with `neg`
/// 1, else `neg` 0; its area the `float` sum of all its faces' areas (ripped ones too) divided by
/// 3 (2 without `fix_vertex_area`): a ripped face's area is the copy's never computed one, memory
/// contents in C, the surface's here (FS-121).
fn mp_orient_plane(g: &mut Globals, sg: &SurfGlobals, mp: &mut MrisMp, mris: &Mris) {
    let mut notes: Vec<()> = Vec::new();
    mp.total_area = 0.0;
    mp.neg_orig_area = 0.0;
    mp.neg_area = 0.0;
    for fno in 0..usz(mp.nfaces) {
        if shared(&mp.f_ripflag, "f_ripflag")[fno] != 0 {
            continue;
        }
        let n = arr(&mp.f_norm, "f_norm")[fno];
        if n.z < 0.0 {
            // `*= -1.0f` compiled as a sign flip
            let a = &mut arr_mut(&mut mp.f_area, "f_area")[fno];
            *a = -*a;
            arr_mut(&mut mp.f_norm, "f_norm")[fno] = FloatXyz {
                x: -n.x,
                y: -n.y,
                z: -n.z,
            };
            for x in arr_mut(&mut mp.f_angle, "f_angle")[fno].iter_mut() {
                *x = -*x;
            }
        }
        let a = arr(&mp.f_area, "f_area")[fno];
        // `total += area` as `area + total`; `neg += -area` as `neg - area`
        if a >= 0.0 {
            mp.total_area = add(a, mp.total_area);
        } else {
            mp.neg_area = sub(mp.neg_area, a);
            let oa = shared(&mp.f_norm_orig_area, "f_norm_orig_area")[fno];
            mp.neg_orig_area = add(mp.neg_orig_area, oa);
        }
    }
    for vno in 0..usz(mp.nvertices) {
        if shared(&mp.v_ripflag, "v_ripflag")[vno] != 0 {
            continue;
        }
        let nz = arr(&mp.v_nz, "v_nz")[vno];
        let neg = if nz < 0.0 {
            arr_mut(&mut mp.v_nz, "v_nz")[vno] = -nz;
            1
        } else {
            0
        };
        arr_mut(&mut mp.v_neg, "v_neg")[vno] = neg;
        let mut area = 0.0f32;
        for n in 0..usize::from(mris.topology(vno).num) {
            let fno = vface(mris, vno, n);
            if shared(&mp.f_ripflag, "f_ripflag")[fno] != 0 {
                notes.push(());
            }
            area = add(area, arr(&mp.f_area, "f_area")[fno]);
        }
        arr_mut(&mut mp.v_area, "v_area")[vno] = vertex_area_share(sg, area);
    }
    if !notes.is_empty() {
        g.notices.add(
            &FS_121,
            "a plane's vertex adds its ripped face's area as the surface holds it, not memory contents",
        );
    }
}

/// Whether a status is oriented as an ellipsoid (`mrisOrientSurface`'s list).
pub(crate) fn orients_as_ellipsoid(s: MrisStatus) -> bool {
    s == MrisStatus::RIGID_BODY
        || s == MrisStatus::PARAMETERIZED_SPHERE
        || s == MrisStatus::SPHERE
        || s == MrisStatus::ELLIPSOID
        || s == MrisStatus::SPHERICAL_PATCH
}

/// `mrismp_OrientSurface(mp)`: a rigid body, sphere (parameterized or not), ellipsoid or
/// spherical patch oriented as an ellipsoid (`MRISMP_updateEllipsoidSurface`), a plane as a plane,
/// any other surface left alone.
fn mp_orient_surface(g: &mut Globals, sg: &SurfGlobals, mp: &mut MrisMp, mris: &Mris) {
    if orients_as_ellipsoid(mp.status) {
        if mp.status != MrisStatus::UNORIENTED_SPHERE {
            mp_orient_ellipsoid(mp);
        }
    } else if mp.status == MrisStatus::PLANE {
        mp_orient_plane(g, sg, mp, mris);
    }
}

/// `M_PI * radius * radius * 4.0`, in double, rounded to `float`.
pub(crate) fn sphere_area(radius: f64) -> f32 {
    mul64(mul64(mul64(std::f64::consts::PI, radius), radius), 4.0) as f32
}

/// Whether a status's `total_area` becomes the sphere's area at the end.
pub(crate) fn takes_sphere_area(s: MrisStatus) -> bool {
    s == MrisStatus::PARAMETERIZED_SPHERE || s == MrisStatus::RIGID_BODY || s == MrisStatus::SPHERE
}

/// `MRIScomputeMetricProperties(MRIS_MP *mp)`: the normals ([`mp_compute_normals`], which may move
/// degenerate vertices), the bounding box, the distances at `nsize` hops (`dist_nsize` becomes
/// `nsize`), the faces' areas, normals and angles, `avg_vertex_area` (`total_area / nvertices` in
/// `float`), the mean distance and its deviation, the orientation; a parameterized sphere's, rigid
/// body's or sphere's `total_area` then `4 pi radius²` ([`sphere_area`]). `mris` is the surface the
/// copy was loaded from (its topology; its stored distance buffers are taken). A vertex whose
/// normal could not be computed keeps the normal the copy had (FS-121).
pub fn compute_metric_properties_mp(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    mp: &mut MrisMp,
    mris: &mut Mris,
) -> Result<(), Fatal> {
    let left = mp_compute_normals(g, sg, io, mp, mris);
    if !left.is_empty() {
        g.notices.add(
            &FS_121,
            "a vertex whose normal could not be computed keeps its normal, not memory contents",
        );
    }
    mp_surface_dimensions(mp);
    let nsize = i32::from(mp.nsize);
    mp_compute_vertex_distances_wkr(g, io, mp, mris, nsize)?;
    mp.dist_nsize = mp.nsize;
    mp_compute_triangle_properties(g, sg, io, mp, mris);
    mp.avg_vertex_area = f64::from(div(mp.total_area, mp.nvertices as f32));
    mp_compute_avg_inter_vertex_dist(&mut g.errno, g.threads, mp, mris);
    mp_orient_surface(g, sg, mp, mris);
    if takes_sphere_area(mp.status) {
        mp.total_area = sphere_area(mp.radius);
    }
    Ok(())
}

/// `MRIScomputeMetricProperties(mris)` (`utils/mrisurf_metricProperties.cpp` lines 1844-1881):
/// with `FS_FASTER_MP` set, [`mp_faster::compute_metric_properties_faster`]. Otherwise the call is
/// counted ([`SurfGlobals::mp_calls`]) and, unless only
/// `FREESURFER_OLD_MRIScomputeMetricProperties` is set, the distances freed
/// (`MRISfreeDistsButNotOrig`), the copy loaded ([`mp_load`]) and computed
/// ([`compute_metric_properties_mp`]); with `FREESURFER_OLD_MRIScomputeMetricProperties` set the
/// surface's own computation ([`mp_slow::compute_metric_properties_wkr`]); then the copy unloaded
/// into the surface, or compared with it when both ran ([`mp_unload`]). Returns `NO_ERROR`.
pub fn compute_metric_properties(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
) -> Result<i32, Fatal> {
    if io.env.get("FS_FASTER_MP").is_some() {
        mp_faster::compute_metric_properties_faster(g, sg, io, mris);
        return Ok(0);
    }
    sg.mp_calls = sg.mp_calls.wrapping_add(1);
    let use_old = io
        .env
        .get("FREESURFER_OLD_MRIScomputeMetricProperties")
        .is_some();
    let use_new = io
        .env
        .get("FREESURFER_NEW_MRIScomputeMetricProperties")
        .is_some()
        || !use_old;
    // relay 82 of track D (speed): an ordinary surface's properties without a copy, the same bits
    if !use_old && metricfast::run(g, sg, io, mris)? {
        return Ok(0);
    }
    // the copy of the previous call when it was kept (relay 70 of track D: its arrays filled
    // again in place)
    let mut mp = match sg.mp_spare.take() {
        Some(m) if sg.mp_keep => *m,
        _ => mp_ctr(),
    };
    if use_new {
        dist::free_dists_but_not_orig(mris);
        mp_load_with(&mut mp, mris, false, None, g.threads, !use_old);
        compute_metric_properties_mp(g, sg, io, &mut mp, mris)?;
    }
    if use_old {
        mp_slow::compute_metric_properties_wkr(g, sg, io, mris)?;
    }
    if use_new {
        mp_unload(g, sg, io, mris, &mut mp, use_old)?;
    }
    if sg.mp_keep {
        sg.mp_spare = Some(Box::new(mp));
    } else {
        mp_dtr(&mut mp);
    }
    Ok(0)
}

// ---- the callers that compute the metric properties (3.1-49's and 3.1-51's lines) -------------

/// `MRISsmoothSurface(mris, niter, step)`: [`crate::metric::smooth_surface_positions`], then the
/// metric properties ([`compute_metric_properties`]).
pub fn smooth_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    niter: i32,
    step: f32,
) -> Result<(), Fatal> {
    crate::metric::smooth_surface_positions(g, io, mris, niter, step)?;
    compute_metric_properties(g, sg, io, mris)?;
    Ok(())
}

/// `mrisDisturbVertices(mris, amount)`: the distances freed; each vertex's x, then y, moved by
/// `randomNumber(-amount, amount)` (in double, rounded to `float`); the metric properties.
pub fn disturb_vertices(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    amount: f64,
) -> Result<(), Fatal> {
    dist::free_dists_but_not_orig(mris);
    for vno in 0..usz(mris.nvertices) {
        for k in 0..2 {
            let r = larmorx_freesurfer_core::random::random_number(
                g, io.env, io.out, io.err, -amount, amount,
            )?;
            let v = mris.vertex_mut(vno);
            let c = if k == 0 { &mut v.x } else { &mut v.y };
            *c = add64(f64::from(*c), r) as f32;
        }
    }
    compute_metric_properties(g, sg, io, mris)?;
    Ok(())
}

/// `MRISrecenter(mris, which_move, which_target)`: the metric properties; the radius
/// `sqrt(total_area / 4 pi)`; the `which_move` coordinates saved and the `which_target` ones
/// restored into the current ones; `MRIScenterSphere`; `rescaling canonical coordinates to use
/// r=<radius %2.1f>`; each unripped vertex's current coordinates scaled to the radius by its
/// `which_target` coordinates' length (`radius (x / r)` in double); the mean of `target - move`
/// over the unripped vertices added to their canonical coordinates (a target other than the
/// canonical coordinates: `ErrorExit(ERROR_UNSUPPORTED, "MRISrecenter: movable vertices
/// <which_move> not supported")` at the first unripped vertex); the `which_move` coordinates
/// restored; the metric properties.
pub fn recenter(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    which_move: i32,
    which_target: i32,
) -> Result<(), Fatal> {
    use crate::views::{CANONICAL_VERTICES, vertex_coord2xyz_double};
    compute_metric_properties(g, sg, io, mris)?;
    let radius = sqrt64(div64(
        f64::from(mris.total_area),
        4.0 * std::f64::consts::PI,
    ));
    crate::positions::save_vertex_positions(g, io, mris, which_move)?;
    crate::positions::restore_vertex_positions(g, io, mris, which_target)?;
    crate::metric::center_sphere(g, io, mris)?;
    let _ = writeln!(
        io.out,
        "rescaling canonical coordinates to use r={}",
        fmt_f(radius, 2, 1)
    );
    for vno in 0..usz(mris.nvertices) {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let (xt, yt, zt) = vertex_coord2xyz_double(g, io.err, mris.vertex(vno), which_target)?;
        let r = sqrt64(add64(add64(mul64(xt, xt), mul64(yt, yt)), mul64(zt, zt)));
        let v = mris.vertex_mut(vno);
        v.x = mul64(radius, div64(f64::from(v.x), r)) as f32;
        v.y = mul64(radius, div64(f64::from(v.y), r)) as f32;
        v.z = mul64(radius, div64(f64::from(v.z), r)) as f32;
    }
    let (mut tx, mut ty, mut tz) = (0.0f64, 0.0f64, 0.0f64);
    let mut n = 0i32;
    for vno in 0..usz(mris.nvertices) {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let (xm, ym, zm) = vertex_coord2xyz_double(g, io.err, mris.vertex(vno), which_move)?;
        let (xt, yt, zt) = vertex_coord2xyz_double(g, io.err, mris.vertex(vno), which_target)?;
        n += 1;
        tx = add64(tx, sub64(xt, xm));
        ty = add64(ty, sub64(yt, ym));
        tz = add64(tz, sub64(zt, zm));
    }
    let nf = f64::from(n);
    (tx, ty, tz) = (div64(tx, nf), div64(ty, nf), div64(tz, nf));
    for vno in 0..usz(mris.nvertices) {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        if which_target != CANONICAL_VERTICES {
            larmorx_freesurfer_core::log::error_exit(
                g,
                io.err,
                larmorx_freesurfer_core::log::ERROR_UNSUPPORTED,
                &format!("MRISrecenter: movable vertices {which_move} not supported"),
            )?;
        }
        let v = mris.vertex_mut(vno);
        v.cx = add64(f64::from(v.cx), tx) as f32;
        v.cy = add64(f64::from(v.cy), ty) as f32;
        v.cz = add64(f64::from(v.cz), tz) as f32;
    }
    crate::positions::restore_vertex_positions(g, io, mris, which_move)?;
    compute_metric_properties(g, sg, io, mris)?;
    Ok(())
}

/// `MRISscaleVertexCoordinates(mris, scale)`: `MRISscale`.
pub fn scale_vertex_coordinates(g: &mut Globals, mris: &mut Mris, scale: f64) -> i32 {
    crate::coords::scale(g, mris, scale)
}

/// `MRISscaleBrain(mris, mris, scale)` (the source and destination one surface, as FreeSurfer
/// asserts): `MRISanisotropicScale` by `scale` on each axis.
pub fn scale_brain(mris: &mut Mris, scale: f32) {
    crate::coords::anisotropic_scale(mris, scale, scale, scale);
}

/// `MRISscaleBrainArea(mris)`: the surface scaled by `sqrt(orig_area / (total_area + neg_area))`
/// (in `float`; [`scale_brain`]), then the metric properties. Returns `NO_ERROR`.
pub fn scale_brain_area(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
) -> Result<i32, Fatal> {
    let scale = sqrt(div(mris.orig_area, add(mris.total_area, mris.neg_area)));
    scale_brain(mris, scale);
    compute_metric_properties(g, sg, io, mris)?;
    Ok(0)
}
