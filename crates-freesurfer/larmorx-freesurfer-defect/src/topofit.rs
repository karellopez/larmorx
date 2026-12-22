// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's fitness (`utils/mrisurf_defect.cpp`, for `mris_topo_fixer`; track D's file
//! in track C's crate, relay 76 of track D): `MRISinitTopoFixParameters` (3589-3636),
//! `mriInitDefectVolume` (3638-3702), `mrisInitDefectMRIParameters` (3775-3815),
//! `MRISinitDefectParameters` (3817-3904), `TOPOFIXfreeDP` (3906-3939, dropping a [`Dp`]),
//! `MRISmarkPatchVertices` and `MRISmarkBorderVertices` (3941-3969), `MRISinitDefectPatch`
//! (3971-4013), `MRIScomputeInitialFitness` (4015-4025), `MRISdefectMatch` (4029-4035) with the
//! static `MRISdefectMaximizeLikelihood`'s mode 1 (6160-6276), `MRISprintInfo` and `TPprint`
//! (4037-4065), `computeSurfaceLikelihood` (1070-1091), `computeVolumeLikelihood` (1093-1194),
//! `MRIScomputeFitness` (1196-1257), `MRIScomputeDistanceVolume` (9948-10530) with the static
//! `vertexPseudoNormal` (708-829) and `utils/mrisurf_vals.cpp`'s `findNonMarkedFace` (1766).
//! `MRISsaveLocal` (debugging output no caller reaches) is not translated.
//!
//! Track C's pieces are reused: the gray/white means and distributions ([`crate::segment`],
//! [`crate::stats`]), the defect volumes' likelihoods ([`crate::volume`]), the patch's normals and
//! second fundamental form ([`crate::fitness`]).
//!
//! Arithmetic in the C expressions' types and order (the stored statistics through fs.core's `sse`
//! operations, a NaN's bits as x86-64's). FreeSurfer runs none of these functions on threads; the
//! surface library's loops they call (normals, triangle and metric properties) run on the run's
//! threads with one answer for any count.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_1546;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{Histogram, histo_alloc};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sqrt, sub, sub64};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::binarize::find_other_edge_face;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::discrete::{acosf, clear_marks, compute_vertex_pseudo_normal};
use larmorx_freesurfer_surf::facenorm::get_face_norm;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::ORIGINAL_VERTICES;
use larmorx_freesurfer_surf::{mp, mp_slow, nbhd, positions, props5, props11, valcopy, valmarks};
use larmorx_freesurfer_volume::coords::get_surface_ras_to_voxel_matrix;
use larmorx_freesurfer_volume::sample::sample_volume;

use crate::fitness::{
    compute_defect_face_normals, compute_defect_vertex_normals, defect_second_fundamental_form,
};
use crate::segment::{find_gray_white_border_mean, mark_all_defects, mark_defect, rip_all_defects};
use crate::stats::{
    compute_defect_statistics, compute_gray_white_border_distributions,
    compute_joint_gray_white_border_distributions, compute_surface_statistics, to_voxel,
};
use crate::types::{Defect, DefectList, Tp};
use crate::volume::{
    DefectVolume, VERBOSE_MODE_HIGH, VOLUME_SCALE, defect_volume_likelihood, defect_volume_wm,
};

/// `NOT_PROCESSED_YET` (`NPY`): a voxel no face has reached.
const NPY: f32 = 1000.0;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// `FZERO` of a `double`.
fn fzero64(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// The `num` faces around vertex `vno` and the vertex's place in each (`f`, `n`).
fn faces_and_places(mris: &Mris, vno: usize) -> (Vec<i32>, Vec<u8>) {
    let vt = mris.topology(vno);
    let num = usize::from(vt.num);
    let f =
        vt.f.as_deref()
            .map_or_else(Vec::new, |f| f[..num.min(f.len())].to_vec());
    let n =
        vt.n.as_deref()
            .map_or_else(Vec::new, |n| n[..f.len().min(n.len())].to_vec());
    (f, n)
}

/// The settings of `TOPOFIX_PARMS` the fitness reads (the program's options).
#[derive(Clone, Copy, Debug)]
pub struct FitParms {
    /// `verbose` (1 the program's default, `VERBOSE_MODE_HIGH` 4).
    pub verbose: i32,
    /// `l_curv`: the surface term's weight.
    pub l_curv: f64,
    /// `l_unmri`: the volume term's weight (0: no defect volumes).
    pub l_unmri: f64,
    /// `volume_resolution`: voxels per millimetre of the defect volumes (-1: `VOLUME_SCALE`).
    pub volume_resolution: i32,
    /// `contrast`: 1 white brighter than gray, -1 inverted, -2 found from the surface.
    pub contrast: i32,
}

/// The surface statistics `MRISinitTopoFixParameters` computes into `TOPOFIX_PARMS`: the
/// principal curvatures' histograms (100 bins) and joint image (100 x 100), the normals' dot
/// histogram, the gray, white, border and gradient histograms (256 bins, filled per defect), the
/// joint gray/white histogram (256 x 256).
#[derive(Debug)]
pub struct TopoFixStats {
    pub h_k1: Histogram,
    pub h_k2: Histogram,
    pub mri_k1_k2: Mri,
    pub h_dot: Histogram,
    pub h_gray: Histogram,
    pub h_white: Histogram,
    pub h_border: Histogram,
    pub h_grad: Histogram,
    pub mri_gray_white: Mri,
}

/// A defect's patch (`DEFECT_PATCH`, `DP`, as the topology fixer uses it): the defect's
/// statistics (its vertex lists emptied again), the patch's vertex and face lists and terms
/// ([`Tp`]), and the defect volumes (the intensities as bytes, the white and gray likelihoods,
/// the signed distance of the current patch and of the uncorrected one, the wm volume): `None`
/// with `l_unmri` 0.
#[derive(Clone, Debug, Default)]
pub struct Dp {
    pub defect: Defect,
    pub tp: Tp,
    pub mri_defect: Option<DefectVolume<u8>>,
    pub mri_defect_white: Option<DefectVolume<f32>>,
    pub mri_defect_gray: Option<DefectVolume<f32>>,
    pub mri_defect_sign: Option<DefectVolume<f32>>,
    pub mri_defect_initial_sign: Option<DefectVolume<f32>>,
    pub mri_defect_wm: Option<DefectVolume<f32>>,
    /// What the source surface outside the patch gives every distance volume of the defect
    /// ([`compute_distance_volume`]), computed with the first.
    pub around: Option<Around>,
}

/// The source surface's faces near the defect volume that no patch changes, taken into the
/// distance volume once: while a defect's patches are tried, only the patch and the source's faces
/// with a corner on the patch's border change (FreeSurfer goes through every face of the source
/// surface for every patch).
#[derive(Clone, Debug, Default)]
pub struct Around {
    /// The faces with a corner in the patch, in order; every face near the volume when `dist` is
    /// empty.
    pub border: Vec<i32>,
    /// The other faces' signed distance at each voxel (`NPY` without one), the first face's where
    /// two are as near.
    pub dist: Vec<f32>,
    /// The face it comes from.
    pub face: Vec<i32>,
    /// For the current patch: the face where `dist` was the nearest, else -1.
    pub from: Vec<i32>,
}

/// `MRIScomputeFitness`' process statics: `first_time` and the file's weights `l_vol`, `l_surf`,
/// `l_wm` (1 until the first call sets them from the parameters, for the rest of the process).
#[derive(Clone, Copy, Debug)]
pub struct FitnessStatics {
    pub first_time: bool,
    pub l_vol: f64,
    pub l_surf: f64,
    pub l_wm: f64,
}

impl Default for FitnessStatics {
    fn default() -> Self {
        FitnessStatics {
            first_time: true,
            l_vol: 1.0,
            l_surf: 1.0,
            l_wm: 1.0,
        }
    }
}

/// A patch's maps to the surface it came from (`MRIP`'s `n_vertices`, `n_faces`, `vtrans_to`,
/// `ftrans_to`, `vtrans_from`).
#[derive(Clone, Copy, Debug)]
pub struct PatchMaps<'a> {
    pub n_vertices: i32,
    pub n_faces: i32,
    pub vtrans_to: &'a [i32],
    pub ftrans_to: &'a [i32],
    pub vtrans_from: &'a [i32],
}

/// `MRISinitTopoFixParameters(mris, parms)`: the surface-RAS-to-voxel matrix of `mri` made the
/// current one; with the defects ripped, the gray/white border means ([`find_gray_white_border_mean`])
/// and, with `contrast` -2, the contrast found ([`valmarks::detect_contrast`]); the defects
/// unripped; with the 2-neighbourhoods and their distances, the principal curvatures' and the
/// normals' distributions; the 1-neighbourhoods again; the metric properties and the normals
/// smoothed 10 times; with the defects marked, the joint gray/white histogram and the surface
/// statistics (`Computing Initial Surface Statistics` and its terms); the defects unmarked.
#[allow(clippy::too_many_arguments)]
pub fn init_topo_fix_parameters(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    dl: &DefectList,
    mri: &Mri,
    contrast: &mut i32,
) -> Result<TopoFixStats, Fatal> {
    let mut vg = mri.vg.clone();
    sg.voxel_from_sras = get_surface_ras_to_voxel_matrix(g, io.out, io.err, &mut vg)?;
    rip_all_defects(mris, dl, 1);
    find_gray_white_border_mean(g, sg, io, mris, mri)?;
    if *contrast == -2 {
        *contrast = valmarks::detect_contrast(io.err, mris);
    }
    rip_all_defects(mris, dl, 0);

    nbhd::set_neighborhood_size_and_dist(g, sg, io, mris, 2)?;
    let mut h_k1 = histo_alloc(g, io.err, 100)?;
    let mut h_k2 = histo_alloc(g, io.err, 100)?;
    let mut mri_k1_k2 = mri_alloc(g, io.out, io.err, 100, 100, 1, MRI_FLOAT)?;
    let mut h_dot = histo_alloc(g, io.err, 100)?;
    props11::compute_principal_curvature_distributions(
        g,
        sg,
        io,
        dir,
        mris,
        &mut h_k1,
        &mut h_k2,
        &mut mri_k1_k2,
    )?;
    props11::compute_normal_dot_distribution(g, sg, io, dir, mris, &mut h_dot)?;
    nbhd::set_neighborhood_size_and_dist(g, sg, io, mris, 1)?;

    mp::compute_metric_properties(g, sg, io, mris)?;
    props5::smooth_surface_normals(mris, 10);

    let h_gray = histo_alloc(g, io.err, 256)?;
    let h_white = histo_alloc(g, io.err, 256)?;
    let h_border = histo_alloc(g, io.err, 256)?;
    let h_grad = histo_alloc(g, io.err, 256)?;
    let mut mri_gray_white = mri_alloc(g, io.out, io.err, 256, 256, 1, MRI_FLOAT)?;

    mark_all_defects(mris, dl, 1);
    compute_joint_gray_white_border_distributions(g, sg, io, dir, mris, mri, &mut mri_gray_white)?;
    let _ = compute_surface_statistics(
        g,
        sg,
        io,
        dir,
        mris,
        mri,
        &h_k1,
        &h_k2,
        &mri_k1_k2,
        &mri_gray_white,
        &h_dot,
    )?;
    mark_all_defects(mris, dl, 0);
    Ok(TopoFixStats {
        h_k1,
        h_k2,
        mri_k1_k2,
        h_dot,
        h_gray,
        h_white,
        h_border,
        h_grad,
        mri_gray_white,
    })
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

/// C's `(int)` of a `float` (`cvttss2si`): truncated, `INT_MIN` for a NaN and beyond `int`.
fn int32(v: f32) -> i32 {
    if v.is_nan() || v >= 2_147_483_648.0 || v < -2_147_483_648.0 {
        i32::MIN
    } else {
        v as i32
    }
}

/// `mriInitDefectVolume(mris, parms)`: the box around the original positions of the vertices
/// whose `marked2` is the defect's number, widened by 1 mm on each side, at `scale` voxels per
/// millimetre (`VOLUME_SCALE` with `volume_resolution` -1, else `volume_resolution`): its extent
/// `ceil(scale (max - min))` in `float`; with `verbose` at its highest `      defect volume : <w>
/// by <h> by <d> (scale = <s>)` on standard error; every voxel 1.
pub fn init_defect_volume(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    parms: &FitParms,
    defect_number: i32,
) -> Result<DefectVolume<u8>, Fatal> {
    let scale = if parms.volume_resolution == -1 {
        VOLUME_SCALE
    } else {
        parms.volume_resolution as f32
    };
    let (mut xmin, mut ymin, mut zmin) = (1000.0f32, 1000.0f32, 1000.0f32);
    let (mut xmax, mut ymax, mut zmax) = (-1000.0f32, -1000.0f32, -1000.0f32);
    for k in 0..nverts(mris) {
        let v = mris.vertex(k);
        if i32::from(v.marked2) != defect_number {
            continue;
        }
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
    xmin = sub(xmin, 1.0);
    ymin = sub(ymin, 1.0);
    zmin = sub(zmin, 1.0);
    xmax = add(xmax, 1.0);
    ymax = add(ymax, 1.0);
    zmax = add(zmax, 1.0);
    let ext = |a: f32, b: f32| int32(mul(scale, sub(a, b)).ceil());
    let (width, height, depth) = (ext(xmax, xmin), ext(ymax, ymin), ext(zmax, zmin));
    let nvox = alloc_count(g, io, width, height, depth)?;
    if parms.verbose == VERBOSE_MODE_HIGH {
        let _ = writeln!(
            io.err,
            "      defect volume : {width} by {height} by {depth} (scale = {})",
            int32(scale)
        );
    }
    Ok(DefectVolume {
        width,
        height,
        depth,
        xstart: xmin,
        ystart: ymin,
        zstart: zmin,
        xsize: scale,
        ysize: scale,
        zsize: scale,
        data: vec![1u8; nvox],
    })
}

/// `mrisInitDefectMRIParameters(mris, parms)`: with `l_unmri` not 0, the defect volume
/// ([`init_defect_volume`]) and five `float` volumes of its extent (all 0): the white and gray
/// likelihoods of the defect's means ([`defect_volume_likelihood`], type 1 with the contrast) and
/// the wm volume sampled ([`defect_volume_wm`]); the signed distances stay 0 until the fitness.
#[allow(clippy::too_many_arguments)]
pub fn init_defect_mri_parameters(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    mri: &Mri,
    mri_wm: Option<&Mri>,
    stats: &TopoFixStats,
    parms: &FitParms,
    defect_number: i32,
    dp: &mut Dp,
) -> Result<(), Fatal> {
    if fzero64(parms.l_unmri) {
        return Ok(());
    }
    let mut mri_defect = init_defect_volume(g, io, mris, parms, defect_number)?;
    let mut white = DefectVolume::<f32>::like(&mri_defect);
    let mut gray = DefectVolume::<f32>::like(&mri_defect);
    let sign = DefectVolume::<f32>::like(&mri_defect);
    let initial = DefectVolume::<f32>::like(&mri_defect);
    let mut wm = DefectVolume::<f32>::like(&mri_defect);
    defect_volume_likelihood(
        g,
        sg,
        io,
        mri,
        &mut mri_defect,
        &mut white,
        &mut gray,
        &stats.h_white,
        &stats.h_gray,
        dp.defect.white_mean,
        dp.defect.gray_mean,
        1,
        parms.contrast,
    )?;
    defect_volume_wm(g, sg, io, mri_wm, &mri_defect, &mut wm)?;
    dp.mri_defect = Some(mri_defect);
    dp.mri_defect_white = Some(white);
    dp.mri_defect_gray = Some(gray);
    dp.mri_defect_sign = Some(sign);
    dp.mri_defect_initial_sign = Some(initial);
    dp.mri_defect_wm = Some(wm);
    Ok(())
}

/// `MRISinitDefectParameters(mris, parms)`: the marks cleared and the vertices whose `marked2` is
/// `defect_number` marked; none: nothing more (FreeSurfer keeps no patch: `None`). Otherwise the
/// defect's vertices (in vertex order), the marks expanded 3 times, the defect's own vertices
/// marked 2 and the vertices still marked 1 its convex hull; the marks cleared; with every defect
/// of the list marked, the defect's gray/white distributions
/// ([`compute_gray_white_border_distributions`]) and statistics ([`compute_defect_statistics`],
/// printed with `verbose`); the defects unmarked; the defect's vertex lists emptied; its patch's
/// volumes ([`init_defect_mri_parameters`]).
#[allow(clippy::too_many_arguments)]
pub fn init_defect_parameters(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    dl: &DefectList,
    mri: &Mri,
    mri_wm: Option<&Mri>,
    stats: &mut TopoFixStats,
    parms: &FitParms,
    defect_number: i32,
) -> Result<Option<Dp>, Fatal> {
    let mut defect = Defect {
        defect_number,
        ..Defect::default()
    };
    clear_marks(mris);
    let mut nvertices = 0usize;
    for n in 0..nverts(mris) {
        if i32::from(mris.vertex(n).marked2) == defect_number {
            nvertices += 1;
            mris.vertex_mut(n).marked = 1;
        }
    }
    if nvertices == 0 {
        return Ok(None);
    }
    for n in 0..nverts(mris) {
        if mris.vertex(n).marked != 0 {
            defect.vertices.push(n as i32);
        }
    }
    for _ in 0..3 {
        valmarks::expand_marked(mris);
    }
    mark_defect(mris, &defect, 2);
    for n in 0..nverts(mris) {
        if mris.vertex(n).marked == 1 {
            defect.chull.push(n as i32);
        }
    }
    clear_marks(mris);

    mark_all_defects(mris, dl, 1);
    compute_gray_white_border_distributions(
        g,
        dir,
        mris,
        &defect,
        &mut stats.h_white,
        &mut stats.h_gray,
        &mut stats.h_border,
        &mut stats.h_grad,
    );
    compute_defect_statistics(
        g,
        sg,
        io,
        mri,
        mris,
        &mut defect,
        &stats.h_white,
        &stats.h_gray,
        &stats.mri_gray_white,
        &stats.h_k1,
        &stats.h_k2,
        &stats.mri_k1_k2,
        parms.verbose != 0,
    )?;
    mark_all_defects(mris, dl, 0);

    defect.chull = Vec::new();
    defect.vertices = Vec::new();
    let mut dp = Dp {
        defect,
        ..Dp::default()
    };
    init_defect_mri_parameters(
        g,
        sg,
        io,
        mris,
        mri,
        mri_wm,
        stats,
        parms,
        defect_number,
        &mut dp,
    )?;
    Ok(Some(dp))
}

/// `MRISmarkPatchVertices(mris, parms, ninitvertices)`: the marks cleared, then every vertex from
/// `ninitvertices` on (the ones a cut added) marked 1.
pub fn mark_patch_vertices(mris: &mut Mris, ninitvertices: i32) {
    clear_marks(mris);
    for n in usize::try_from(ninitvertices).unwrap_or(0)..nverts(mris) {
        mris.vertex_mut(n).marked = 1;
    }
}

/// `MRISmarkBorderVertices(mris, parms, mark)`: the patch's border vertices (its list's entries
/// from `ninside` to `nvertices`) marked `mark`.
pub fn mark_border_vertices(mris: &mut Mris, tp: &Tp, mark: i32) {
    let (a, b) = (
        usize::try_from(tp.ninside).unwrap_or(0),
        usize::try_from(tp.nvertices).unwrap_or(0),
    );
    for &vno in &tp.vertices[a..b] {
        mris.vertex_mut(vno as usize).marked = mark as i16;
    }
}

/// `MRISinitDefectPatch(mris, parms)`: the patch's lists made anew (its terms kept): the vertices
/// whose 1-hop count equals their face count (inside vertices) first, in vertex order, then the
/// others (border vertices), every face in order, no edges; the marks cleared.
pub fn init_defect_patch(mris: &mut Mris, tp: &mut Tp) {
    let nv = nverts(mris);
    let mut vertices = Vec::with_capacity(nv);
    clear_marks(mris);
    for n in 0..nv {
        let t = mris.topology(n);
        if i32::from(t.vnum) == i32::from(t.num) {
            mris.vertex_mut(n).marked = 1;
            vertices.push(n as i32);
        }
    }
    let ninside = vertices.len() as i32;
    for n in 0..nv {
        if mris.vertex(n).marked == 1 {
            continue;
        }
        vertices.push(n as i32);
    }
    clear_marks(mris);
    tp.nvertices = vertices.len() as i32;
    tp.ninside = ninside;
    tp.vertices = vertices;
    tp.nfaces = mris.nfaces;
    tp.faces = (0..mris.nfaces).collect();
    tp.edges = Vec::new();
    tp.nedges = 0;
}

/// `computeSurfaceLikelihood(mris, dp, 0)`: the patch's second fundamental form
/// ([`defect_second_fundamental_form`]), then the mean over its inside vertices of `H²` (each
/// square in `float`, summed in `double`): returns `-mean`.
pub fn compute_surface_likelihood(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    tp: &Tp,
) -> Result<f64, Fatal> {
    defect_second_fundamental_form(g, io, mris, tp)?;
    let (mut km, mut hm) = (0f64, 0f64);
    let ninside = usize::try_from(tp.ninside).unwrap_or(0);
    for &vno in &tp.vertices[..ninside] {
        let v = mris.vertex(vno as usize);
        km = add64(km, f64::from(mul(v.K, v.K)));
        hm = add64(hm, f64::from(mul(v.H, v.H)));
    }
    let n = f64::from(tp.ninside);
    let _ = div64(km, n);
    hm = div64(hm, n);
    Ok(-hm)
}

/// `computeVolumeLikelihood(dp, contrast, 0)`: over the defect volume's inner voxels (its outer
/// layer left out) whose new and initial signed distances are not both 1 or more nor both -1 or
/// less, the change `(initial - new) / 2` times the voxel's white less gray likelihood summed, and
/// the changed volume counted (from 0.0001 on each side: toward white when the initial distance is
/// the larger, else gray); the sum times the voxel volume (`1 / xsize³`) is the energy: the
/// patch's `unmri_ll` the energy over the changed volume; returns minus the energy.
pub fn compute_volume_likelihood(dp: &mut Dp) -> f64 {
    let (Some(md), Some(sign), Some(init), Some(white), Some(gray)) = (
        dp.mri_defect.as_ref(),
        dp.mri_defect_sign.as_ref(),
        dp.mri_defect_initial_sign.as_ref(),
        dp.mri_defect_white.as_ref(),
        dp.mri_defect_gray.as_ref(),
    ) else {
        return 0.0;
    };
    let mut scale = f64::from(md.xsize);
    scale = div64(1.0, mul64(mul64(scale, scale), scale));
    let mut white_vol = 0.0001f64;
    let mut gray_vol = 0.0001f64;
    let mut delta_nrg = 0f64;
    for k in 1..sign.depth - 1 {
        for j in 1..sign.height - 1 {
            for i in 1..sign.width - 1 {
                let val = f64::from(sign.at(i, j, k));
                let val2 = f64::from(init.at(i, j, k));
                if (val >= 1.0 && val2 >= 1.0) || (val <= -1.0 && val2 <= -1.0) {
                    continue;
                }
                let d = sub64(val2, val);
                let dval = div64(d.abs(), 2.0);
                let wg = f64::from(sub(white.at(i, j, k), gray.at(i, j, k)));
                delta_nrg = add64(delta_nrg, mul64(div64(d, 2.0), wg));
                if val2 > val {
                    white_vol = add64(white_vol, dval);
                } else {
                    gray_vol = add64(gray_vol, dval);
                }
            }
        }
    }
    delta_nrg = mul64(delta_nrg, scale);
    let delta_ll = div64(delta_nrg, add64(white_vol, gray_vol));
    dp.tp.unmri_ll = delta_ll as f32;
    -delta_nrg
}

/// `MRIScomputeFitness(mris, parms, verbose)`: the normals and triangle properties computed and
/// the positions saved as the original ones; the patch's face, vertex, curvature and volume terms
/// 0; the first call of the process sets the weights (`l_vol` the parameters' `l_unmri`, `l_surf`
/// their `l_curv`, `l_wm` 0) for good. With a volume weight and a defect volume of at least 5
/// voxels each way, the signed distance volume ([`compute_distance_volume`]) and `l_vol` times its
/// likelihood ([`compute_volume_likelihood`]); with a surface weight, `l_surf` times the surface
/// likelihood ([`compute_surface_likelihood`]). The patch's `unmri_ll`, `curv_ll`, `cll` the
/// likelihoods negated, `qcurv_ll` and `qcll` twice the curvature one. Returns the fitness. `mris`
/// is also the surface of the distance volume (FreeSurfer's `parms->mris_defect`: the same in
/// every call).
#[allow(clippy::too_many_arguments)]
pub fn compute_fitness(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    source: &mut Mris,
    maps: &PatchMaps,
    dp: &mut Dp,
    statics: &mut FitnessStatics,
    parms: &FitParms,
) -> Result<f64, Fatal> {
    let mut fitness = 0f64;
    let mut unmri_ll = 0f64;
    let mut curv_ll = 0f64;
    mp_slow::compute_normals(g, sg, io, mris);
    mp_slow::compute_triangle_properties(g, sg, io, mris);
    positions::save_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    dp.tp.face_ll = 0.0;
    dp.tp.vertex_ll = 0.0;
    dp.tp.curv_ll = 0.0;
    dp.tp.qcurv_ll = 0.0;
    dp.tp.unmri_ll = 0.0;
    if statics.first_time {
        statics.l_vol = parms.l_unmri;
        statics.l_surf = parms.l_curv;
        statics.l_wm = 0.0;
        statics.first_time = false;
    }
    let big_enough = dp
        .mri_defect
        .as_ref()
        .is_some_and(|m| m.width >= 5 && m.height >= 5 && m.depth >= 5);
    if !fzero64(statics.l_vol) && big_enough {
        compute_distance_volume(g, io, mris, source, maps, dp)?;
        unmri_ll = compute_volume_likelihood(dp);
        fitness = add64(fitness, mul64(statics.l_vol, unmri_ll));
    }
    if !fzero64(statics.l_surf) {
        curv_ll = compute_surface_likelihood(g, io, mris, &dp.tp)?;
        fitness = add64(fitness, mul64(statics.l_surf, curv_ll));
    }
    let unmri_ll = -unmri_ll;
    let curv_ll = -curv_ll;
    dp.tp.unmri_ll = unmri_ll as f32;
    dp.tp.curv_ll = curv_ll as f32;
    dp.tp.qcurv_ll = mul64(2.0, curv_ll) as f32;
    dp.tp.cll = curv_ll as f32;
    dp.tp.qcll = mul64(2.0, curv_ll) as f32;
    Ok(fitness)
}

/// `MRIScomputeInitialFitness(mris, parms)`: [`compute_fitness`] of the uncorrected patch (its
/// value unused), then its signed distance volume kept as the initial one.
#[allow(clippy::too_many_arguments)]
pub fn compute_initial_fitness(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    source: &mut Mris,
    maps: &PatchMaps,
    dp: &mut Dp,
    statics: &mut FitnessStatics,
    parms: &FitParms,
) -> Result<(), Fatal> {
    let _ = compute_fitness(g, sg, io, mris, source, maps, dp, statics, parms)?;
    if let (Some(s), Some(i)) = (
        dp.mri_defect_sign.as_ref(),
        dp.mri_defect_initial_sign.as_mut(),
    ) {
        i.data.copy_from_slice(&s.data);
    }
    Ok(())
}

/// `MRISdefectMatch(mris, parms)`: the static `MRISdefectMaximizeLikelihood(mri, mris, dp, 40,
/// 0.5, 1)`, then the original positions current. Its mode 1 moves the marked vertices (all of the
/// surface's, in vertex order; none: nothing) 40 rounds: each to `v + alpha d` (`double`), `d =
/// (m - v) / 2 + g n`, `m` its 1-hop neighbours' mean original position (a `double` sum divided by
/// the count), `n` its normal, `g = (white - gray) (mid - mean)` with the volume sampled
/// (`MRIsampleVolume`) half a millimetre inside, at and outside the vertex and `mean` the defect's
/// white and gray means' average (`float`); a `|g|` above 0.1 becomes `0.1 g / |g|`. After each
/// round the new original positions set and the patch's face normals (every face of its vertices)
/// and vertex normals computed.
#[allow(clippy::too_many_arguments)]
pub fn defect_match(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    mris: &mut Mris,
    dp: &Dp,
) -> Result<(), Fatal> {
    maximize_likelihood_marked(g, sg, io, mri, mris, dp, 40, 0.5)?;
    positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    Ok(())
}

/// The file's name as FreeSurfer's build gives it to `MRISsetOriginalXYZ`.
fn defect_file() -> String {
    format!(
        "{}/utils/mrisurf_defect.cpp",
        larmorx_freesurfer_core::diag::BUILD_ROOT
    )
}

/// `MRISdefectMaximizeLikelihood(mri, mris, dp, niter, alpha, 1)` ([`defect_match`]).
#[allow(clippy::too_many_arguments)]
fn maximize_likelihood_marked(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    mris: &mut Mris,
    dp: &Dp,
    mut niter: i32,
    alpha: f64,
) -> Result<(), Fatal> {
    let wm = dp.defect.white_mean;
    let gm = dp.defect.gray_mean;
    let mean = f64::from((f64::from(add(wm, gm)) / 2.0) as f32);
    let vertices: Vec<usize> = (0..nverts(mris))
        .filter(|&n| mris.vertex(n).marked != 0)
        .collect();
    if vertices.is_empty() {
        return Ok(());
    }
    let file = defect_file();
    while niter > 0 {
        niter -= 1;
        for &vno in &vertices {
            let v = mris.vertex(vno);
            let (x, y, z) = (f64::from(v.origx), f64::from(v.origy), f64::from(v.origz));
            let (nx, ny, nz) = (f64::from(v.nx), f64::from(v.ny), f64::from(v.nz));
            let t = mris.topology(vno);
            let vnum = usize::try_from(t.vnum).unwrap_or(0);
            let nb: Vec<i32> =
                t.v.as_deref()
                    .map_or_else(Vec::new, |l| l[..vnum.min(l.len())].to_vec());
            let (mut xm, mut ym, mut zm) = (0f64, 0f64, 0f64);
            for &m in &nb {
                let vn = mris.vertex(m as usize);
                xm = add64(xm, f64::from(vn.origx));
                ym = add64(ym, f64::from(vn.origy));
                zm = add64(zm, f64::from(vn.origz));
            }
            if vnum != 0 {
                let n = vnum as f64;
                xm = div64(xm, n);
                ym = div64(ym, n);
                zm = div64(zm, n);
            }
            let lo = to_voxel(
                g,
                sg,
                io,
                sub64(x, mul64(0.5, nx)),
                sub64(y, mul64(0.5, ny)),
                sub64(z, mul64(0.5, nz)),
            )?;
            let mut white_val = 0f64;
            sample_volume(g, io.err, mri, lo.0, lo.1, lo.2, &mut white_val);
            let mid = to_voxel(g, sg, io, x, y, z)?;
            let mut val = 0f64;
            sample_volume(g, io.err, mri, mid.0, mid.1, mid.2, &mut val);
            let hi = to_voxel(
                g,
                sg,
                io,
                add64(x, mul64(0.5, nx)),
                add64(y, mul64(0.5, ny)),
                add64(z, mul64(0.5, nz)),
            )?;
            let mut gray_val = 0f64;
            sample_volume(g, io.err, mri, hi.0, hi.1, hi.2, &mut gray_val);
            let mut gg = mul64(sub64(white_val, gray_val), sub64(val, mean));
            if gg.abs() > 0.1 {
                gg = div64(mul64(0.1, gg), gg.abs());
            }
            let dx = add64(mul64(0.5, sub64(xm, x)), mul64(gg, nx));
            let dy = add64(mul64(0.5, sub64(ym, y)), mul64(gg, ny));
            let dz = add64(mul64(0.5, sub64(zm, z)), mul64(gg, nz));
            let v = mris.vertex_mut(vno);
            v.tx = add64(x, mul64(alpha, dx)) as f32;
            v.ty = add64(y, mul64(alpha, dy)) as f32;
            v.tz = add64(z, mul64(alpha, dz)) as f32;
        }
        for &vno in &vertices {
            let v = mris.vertex(vno);
            let (x, y, z) = (v.tx, v.ty, v.tz);
            coords::set_original_xyz(g, io, mris, vno as i32, x, y, z, &file, 6262)?;
        }
        compute_defect_face_normals(mris, &dp.tp, None);
        compute_defect_vertex_normals(io, mris, &dp.tp);
    }
    Ok(())
}

/// `MRISprintInfo(parms)` (`TPprint` of the patch): on standard error `         mri =<(fll +
/// vll) / 4> curv = <(qcll + cll) / 3> unmri = <unmri_ll>` (`%3.3f`), then the face, vertex,
/// curvature and quadratic-curvature terms twice (`( f=..., v=..., c=..., q= ...  ) ` with two
/// spaces before the closing parenthesis, then the short terms with one; `%2.2f`).
pub fn print_info(err: &mut dyn Write, tp: &Tp) {
    let mri = f64::from(add(tp.fll, tp.vll)) / 4.0;
    let curv = f64::from(add(tp.qcll, tp.cll)) / 3.0;
    let f = |x: f64, w: usize, p: usize| fmt_f(x, w, p);
    let _ = writeln!(
        err,
        "         mri ={}   curv = {} unmri = {}",
        f(mri, 3, 3),
        f(curv, 3, 3),
        f(f64::from(tp.unmri_ll), 3, 3)
    );
    let _ = writeln!(
        err,
        "         ( f={} , v={} , c={} , q= {}  ) ",
        f(f64::from(tp.face_ll), 2, 2),
        f(f64::from(tp.vertex_ll), 2, 2),
        f(f64::from(tp.curv_ll), 2, 2),
        f(f64::from(tp.qcurv_ll), 2, 2)
    );
    let _ = writeln!(
        err,
        "         ( f={} , v={} , c={} , q= {} ) ",
        f(f64::from(tp.fll), 2, 2),
        f(f64::from(tp.vll), 2, 2),
        f(f64::from(tp.cll), 2, 2),
        f(f64::from(tp.qcll), 2, 2)
    );
}

/// `findNonMarkedFace(mris, vno, vn1)`: the first face of `vno`'s list, not marked, that holds
/// `vn1`; -1 for none.
pub fn find_non_marked_face(mris: &Mris, vno: i32, vn1: i32) -> i32 {
    let vt = mris.topology(vno as usize);
    let num = usize::from(vt.num);
    let f = vt.f.as_deref().unwrap_or(&[]);
    for &fno in &f[..num.min(f.len())] {
        let face = mris.face(fno as usize);
        if face.marked != 0 {
            continue;
        }
        if face.v.contains(&vn1) {
            return fno;
        }
    }
    -1
}

/// `MIN(a, b)` (`macros.h`): `a < b ? a : b`.
fn min(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// `MAX(a, b)` (`macros.h`): `a >= b ? a : b`.
fn max(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn dot(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sqr3(a: &[f32; 3]) -> f32 {
    a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}

/// `F_CROSS(a, b, d)`: `d0 = a1 b2 - b1 a2`, `d1 = a2 b0 - b2 a0`, `d2 = a0 b1 - b0 a1`.
fn cross(a: &[f32; 3], b: &[f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - b[1] * a[2],
        a[2] * b[0] - b[2] * a[0],
        a[0] * b[1] - b[0] * a[1],
    ]
}

/// `SIGN(x) * m` (`x > 0 ? 1.0 : -1.0`; the product in `double`, exact).
fn signed(sign: f32, m: f32) -> f32 {
    if sign > 0.0 { m } else { -m }
}

/// One surface's part of `vertexPseudoNormal`: over the vertex's faces (the marked ones left out
/// when `skip_marked`), the face's cached normal times its angle at the vertex in the original
/// positions (`acosf` of the cosine limited to [0, 1], a NaN kept) added to `norm`. A face whose
/// places do not match ends the program (`error for vno in face <f>` etc. and `face <f>
/// (<a>,<b>,<c>) != (<v>)`, `vertexPseudoNormal: SHOULD NOT HAPPEN`, then the same through
/// `ErrorExit`, `ERROR_BADPARM`).
// the limits as FreeSurfer compares (the lower one makes -0 into +0)
#[allow(clippy::manual_clamp)]
fn pseudo_normal_part(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    vno: usize,
    skip_marked: bool,
    norm: &mut [f32; 3],
) -> Result<(), Fatal> {
    let (f, places) = faces_and_places(mris, vno);
    let vnoi = vno as i32;
    for (k, &fno) in f.iter().enumerate() {
        let face = mris.face(fno as usize);
        if skip_marked && face.marked != 0 {
            continue;
        }
        let fv = face.v;
        let n0 = usize::from(places.get(k).copied().unwrap_or(0));
        let n1 = if n0 == 2 { 0 } else { n0 + 1 };
        let n2 = if n0 == 0 { 2 } else { n0 - 1 };
        let at = |i: usize| fv.get(i).copied().unwrap_or(-1);
        let (a0, a1, a2) = (at(n0), at(n1), at(n2));
        if a0 != vnoi || a1 == vnoi || a2 == vnoi || a2 == a1 {
            if a0 != vnoi {
                let _ = write!(io.err, "error for vno in face {fno}");
            }
            if a1 == vnoi {
                let _ = write!(io.err, "error for vn1 in face {fno}");
            }
            if a2 == vnoi {
                let _ = write!(io.err, "error for vn2 in face {fno}");
            }
            if a2 == a1 {
                let _ = write!(io.err, "error for vn in face {fno}");
            }
            let _ = writeln!(io.err, "face {fno} ({a0},{a1},{a2}) != ({vno})");
            let _ = io.err.write_all(b"vertexPseudoNormal: SHOULD NOT HAPPEN\n");
            log::error_exit(
                g,
                io.err,
                ERROR_BADPARM,
                "vertexPseudoNormal: SHOULD NOT HAPPEN\n",
            )?;
        }
        let v = mris.vertex(vno);
        let (b1, b2) = (mris.vertex(a1 as usize), mris.vertex(a2 as usize));
        let v1 = [
            sub(b1.origx, v.origx),
            sub(b1.origy, v.origy),
            sub(b1.origz, v.origz),
        ];
        let v2 = [
            sub(b2.origx, v.origx),
            sub(b2.origy, v.origy),
            sub(b2.origz, v.origz),
        ];
        let d = add(add(mul(v1[0], v2[0]), mul(v1[1], v2[1])), mul(v1[2], v2[2]));
        let len = |w: [f32; 3]| sqrt(add(add(mul(w[0], w[0]), mul(w[1], w[1])), mul(w[2], w[2])));
        let r = div(div(d, len(v1)), len(v2));
        let alpha = if r > 1.0 {
            1.0
        } else if 0.0 >= r {
            0.0
        } else {
            r
        };
        let alpha = acosf(g, alpha);
        let n = get_face_norm(mris, fno as usize);
        norm[0] = add(norm[0], mul(alpha, n.nx));
        norm[1] = add(norm[1], mul(alpha, n.ny));
        norm[2] = add(norm[2], mul(alpha, n.nz));
    }
    Ok(())
}

/// `vertexPseudoNormal(mris1, vn1, mris2, vn2, norm)`: a vertex of the patch's border seen from
/// both surfaces: the angle-weighted face normals of its unmarked faces on the source surface
/// (`source`, vertex `vs`), then of all its faces on the patch (`patch`, vertex `vp`).
fn vertex_pseudo_normal_two(
    g: &mut Globals,
    io: &mut Io,
    source: &mut Mris,
    vs: usize,
    patch: &mut Mris,
    vp: usize,
) -> Result<[f32; 3], Fatal> {
    let mut norm = [0f32; 3];
    pseudo_normal_part(g, io, source, vs, true, &mut norm)?;
    pseudo_normal_part(g, io, patch, vp, false, &mut norm)?;
    Ok(norm)
}

/// The face across an edge for the edge's pseudo-normal (`MRIScomputeDistanceVolume` 10080-10241):
/// the other face of the edge on the face's own surface; on the source surface, when that face
/// lies in the defect (marked), the patch's unmarked face holding the edge's two vertices; on the
/// patch, when the edge has no other face, the source's unmarked face holding them. When that
/// face is not found (`fn1=-1 in defect- should not happen` or `... in source- ...`), FreeSurfer
/// reads the other surface's face of the same number as the face itself (FS-1546): larmorx takes
/// the face itself by default (rule A), FreeSurfer's when the other surface has such a face with
/// `reproduce`. Returns the face's normal.
#[allow(clippy::too_many_arguments)]
fn across_normal(
    g: &mut Globals,
    io: &mut Io,
    wsurf: bool,
    own: &mut Mris,
    other: &mut Mris,
    fno: i32,
    va: i32,
    vb: i32,
    maps: &PatchMaps,
) -> [f32; 3] {
    let fn1 = find_other_edge_face(own, fno, va, vb);
    let lookup = if wsurf {
        own.face(fn1 as usize).marked != 0
    } else {
        fn1 == fno
    };
    if !lookup {
        let n = get_face_norm(own, fn1 as usize);
        return [n.nx, n.ny, n.nz];
    }
    let map = |m: &[i32], v: i32| m.get(v as usize).copied().unwrap_or(-1);
    let (a, b) = if wsurf {
        (map(maps.vtrans_from, va), map(maps.vtrans_from, vb))
    } else {
        (map(maps.vtrans_to, va), map(maps.vtrans_to, vb))
    };
    let found = if a >= 0 && a < other.nvertices {
        find_non_marked_face(other, a, b)
    } else {
        -1
    };
    if found >= 0 {
        let n = get_face_norm(other, found as usize);
        return [n.nx, n.ny, n.nz];
    }
    let which = if wsurf { "defect" } else { "source" };
    let _ = writeln!(io.err, "fn1=-1 in {which}- should not happen");
    g.notices.add(
        &FS_1546,
        format!(
            "mris_topo_fixer: no face across an edge of face {fno} of the {} surface",
            if wsurf { "source" } else { "defect" }
        ),
    );
    if g.notices.reproduce() && fno < other.nfaces {
        let n = get_face_norm(other, fno as usize);
        return [n.nx, n.ny, n.nz];
    }
    let n = get_face_norm(own, fno as usize);
    [n.nx, n.ny, n.nz]
}

/// One corner's pseudo-normal (`MRIScomputeDistanceVolume` 10242-10319): on the source surface a
/// patch vertex (marked) is a border vertex, seen from both surfaces
/// ([`vertex_pseudo_normal_two`]); on the patch a vertex whose 1-hop count differs from its face
/// count likewise; any other vertex its own surface's ([`compute_vertex_pseudo_normal`]). A map
/// entry out of range prints `problem with vfrom vn<k>` (`... vto ...`), which the patch's maps
/// never give.
#[allow(clippy::too_many_arguments)]
fn corner_normal(
    g: &mut Globals,
    io: &mut Io,
    wsurf: bool,
    source: &mut Mris,
    patch: &mut Mris,
    vn: i32,
    k: usize,
    maps: &PatchMaps,
) -> Result<[f32; 3], Fatal> {
    let vnu = vn as usize;
    if wsurf {
        if source.vertex(vnu).marked != 0 {
            let to = maps.vtrans_from.get(vnu).copied().unwrap_or(-1);
            if to < 0 || to >= maps.n_vertices {
                let _ = writeln!(io.err, "problem with vfrom vn{k}");
                return compute_vertex_pseudo_normal(g, io, source, vnu, 0);
            }
            return vertex_pseudo_normal_two(g, io, source, vnu, patch, to as usize);
        }
        return compute_vertex_pseudo_normal(g, io, source, vnu, 0);
    }
    let t = patch.topology(vnu);
    if i32::from(t.vnum) != i32::from(t.num) {
        if vn >= maps.n_vertices {
            let _ = writeln!(io.err, "problem with vto vn{k}");
            return compute_vertex_pseudo_normal(g, io, patch, vnu, 0);
        }
        let to = maps.vtrans_to.get(vnu).copied().unwrap_or(-1);
        return vertex_pseudo_normal_two(g, io, source, to as usize, patch, vnu);
    }
    compute_vertex_pseudo_normal(g, io, patch, vnu, 0)
}

/// The per-face geometry of the distance: an edge's vector, its in-plane normal (`n_f x e`) and
/// its pseudo-normal.
struct EdgeParts {
    e: [f32; 3],
    n: [f32; 3],
    ne: [f32; 3],
}

/// The distance from `vec_a` (the point less the edge's first corner) to an edge, for a point on
/// the edge's outer side: the first corner when the projection falls before it, the edge when
/// within, the second corner (`vec_b`) after it; each signed by the matching pseudo-normal and the
/// smaller magnitude kept with `distance`'s.
fn edge_distance(
    distance: f32,
    vec_a: &[f32; 3],
    vec_b: &[f32; 3],
    p: &EdgeParts,
    nv_a: &[f32; 3],
    nv_b: &[f32; 3],
) -> f32 {
    let val = dot(vec_a, &p.e);
    if val < 0.0 {
        let sign = dot(nv_a, vec_a);
        signed(sign, min(distance.abs(), sqr3(vec_a).sqrt()))
    } else if val < sqr3(&p.e) {
        let sign = dot(&p.ne, vec_a);
        let d = sqr3(vec_a) - val * val / sqr3(&p.e);
        signed(sign, min(distance.abs(), max(0.0, d).sqrt()))
    } else {
        let sign = dot(nv_b, vec_b);
        signed(sign, min(distance.abs(), sqr3(vec_b).sqrt()))
    }
}

/// How near a face a voxel must be for its distance to matter, in voxels: a distance above 1.5
/// ends as `NPY` whatever its value, so with this margin over the rounding the farther voxels of a
/// plain face ([`is_plain`]) need no distance at all.
const NEAR: f32 = 1.75;

/// A face's box in voxels (its corners' positions, widened by 3): `[imin, imax, jmin, jmax, kmin,
/// kmax]`, or `None` when it lies wholly outside the volume.
fn face_box(md: &DefectVolume<u8>, c: &[[f32; 3]; 3]) -> Option<[i32; 6]> {
    let delta = 3i32;
    let lo = |k: usize| min(c[0][k], min(c[1][k], c[2][k]));
    let hi = |k: usize| max(c[0][k], max(c[1][k], c[2][k]));
    let imin = md.ivol(lo(0)).wrapping_sub(delta);
    let imax = md.ivol(hi(0)).wrapping_add(delta);
    let jmin = md.jvol(lo(1)).wrapping_sub(delta);
    let jmax = md.jvol(hi(1)).wrapping_add(delta);
    let kmin = md.kvol(lo(2)).wrapping_sub(delta);
    let kmax = md.kvol(hi(2)).wrapping_add(delta);
    let (w, h, d) = (md.width, md.height, md.depth);
    if imin > w - 1 || jmin > h - 1 || kmin > d - 1 || imax < 0 || jmax < 0 || kmax < 0 {
        return None;
    }
    Some([imin, imax, jmin, jmax, kmin, kmax])
}

/// A face's corners' original positions.
fn corners(m: &Mris, fno: i32) -> [[f32; 3]; 3] {
    m.face(fno as usize).v.map(|vno| {
        let v = m.vertex(vno as usize);
        [v.origx, v.origy, v.origz]
    })
}

/// Whether a face's computed distances are its true ones but for rounding: a finite unit normal
/// at right angles to its edges, counter-clockwise corners, no height below a fiftieth of its
/// longest edge, no edge above 100 voxels. For such a face a voxel farther than [`NEAR`] voxels
/// (from its box or its plane) gets a distance above 1.5 voxels, or none; any other face (a needle,
/// a face without area, whose "distance" is 0 everywhere) takes every voxel of its box.
fn is_plain(n_f: &[f32; 3], parts: [&EdgeParts; 3], scale: f32) -> bool {
    let unit = sqr3(n_f);
    // comparisons a NaN fails
    let normal = unit > 0.98 && unit < 1.02;
    let longest = parts.iter().map(|p| sqr3(&p.e)).fold(0.0f32, max).sqrt();
    // twice the area from each corner: an edge's in-plane normal against the edge after it
    let double_area = (0..3)
        .map(|k| -dot(&parts[k].n, &parts[(k + 2) % 3].e))
        .fold(f32::INFINITY, min);
    normal
        && longest * scale < 100.0
        && double_area > 0.02 * longest * longest
        && parts.iter().all(|p| dot(n_f, &p.e).abs() <= 1e-3 * longest)
}

/// One face's part in the distance volume: its corners, normal, edges, corner normals and the
/// voxels it is measured at.
struct FaceParts {
    c: [[f32; 3]; 3],
    n_f: [f32; 3],
    p: [EdgeParts; 3],
    nv: [[f32; 3]; 3],
    /// `[imin, imax, jmin, jmax, kmin, kmax]`.
    b: [i32; 6],
    plain: bool,
}

/// A face's parts (`MRIScomputeDistanceVolume` 10011-10340): `None` when its box lies outside the
/// volume; a NaN in a corner's normal ends the program (status 255).
#[allow(clippy::too_many_arguments)]
fn face_parts(
    g: &mut Globals,
    io: &mut Io,
    wsurf: bool,
    fno: i32,
    source: &mut Mris,
    patch: &mut Mris,
    maps: &PatchMaps,
    md: &DefectVolume<u8>,
) -> Result<Option<FaceParts>, Fatal> {
    let m: &Mris = if wsurf { source } else { patch };
    let fv = m.face(fno as usize).v;
    let c = corners(m, fno);
    let Some(b) = face_box(md, &c) else {
        return Ok(None);
    };
    let (own, other): (&mut Mris, &mut Mris) = if wsurf {
        (&mut *source, &mut *patch)
    } else {
        (&mut *patch, &mut *source)
    };
    let nfn = get_face_norm(own, fno as usize);
    let n_f = [nfn.nx, nfn.ny, nfn.nz];
    let mut edge = |k: usize| {
        let (a, b, va, vb) = (&c[k], &c[(k + 1) % 3], fv[k], fv[(k + 1) % 3]);
        let e = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = cross(&n_f, &e);
        let o = across_normal(g, io, wsurf, own, other, fno, va, vb, maps);
        let ne = [n_f[0] + o[0], n_f[1] + o[1], n_f[2] + o[2]];
        EdgeParts { e, n, ne }
    };
    let p = [edge(0), edge(1), edge(2)];
    let nv0 = corner_normal(g, io, wsurf, source, patch, fv[0], 0, maps)?;
    let nv1 = corner_normal(g, io, wsurf, source, patch, fv[1], 1, maps)?;
    let nv2 = corner_normal(g, io, wsurf, source, patch, fv[2], 2, maps)?;
    if nv0[0].is_nan() || nv1[0].is_nan() || nv2[0].is_nan() {
        let m: &Mris = if wsurf { source } else { patch };
        let mk = |k: usize| m.vertex(fv[k] as usize).marked;
        let _ = writeln!(
            io.err,
            ".{} & {fno}[{}({}) {}({}) {}({})][{} {} {}]",
            i32::from(wsurf),
            fv[0],
            mk(0),
            fv[1],
            mk(1),
            fv[2],
            mk(2),
            fmt_f(f64::from(nv0[0]), 0, 6),
            fmt_f(f64::from(nv1[0]), 0, 6),
            fmt_f(f64::from(nv2[0]), 0, 6)
        );
        return Err(Fatal::Exit(255));
    }
    // the voxels that can matter: the volume's, and for a plain face its box widened by `NEAR`
    // instead of 3 voxels (every other one would end as `NPY`)
    let scale = md.xsize;
    let plain = is_plain(&n_f, [&p[0], &p[1], &p[2]], scale);
    let start = [md.xstart, md.ystart, md.zstart];
    let top = [md.width - 1, md.height - 1, md.depth - 1];
    let mut near = [0i32; 6];
    for a in 0..3 {
        let (mut first, mut last) = (b[2 * a].max(0), b[2 * a + 1].min(top[a]));
        if plain {
            let lo = min(c[0][a], min(c[1][a], c[2][a]));
            let hi = max(c[0][a], max(c[1][a], c[2][a]));
            first = first.max(((lo - start[a]) * scale - NEAR).ceil() as i32);
            last = last.min(((hi - start[a]) * scale + NEAR).floor() as i32);
        }
        (near[2 * a], near[2 * a + 1]) = (first, last);
    }
    Ok(Some(FaceParts {
        c,
        n_f,
        p,
        nv: [nv0, nv1, nv2],
        b: near,
        plain,
    }))
}

/// A face's signed distance at each of its voxels (`MRIScomputeDistanceVolume` 10342-10440, as
/// `MRISbinarizeVolume` takes it), given to `take` with the voxel's place; a plain face's voxels
/// farther than [`NEAR`] voxels from its plane left out.
fn face_distances(md: &DefectVolume<u8>, f: &FaceParts, mut take: impl FnMut(usize, f32)) {
    let [c0, c1, c2] = &f.c;
    let [p0, p1, p2] = &f.p;
    let [nv0, nv1, nv2] = &f.nv;
    let [imin, imax, jmin, jmax, kmin, kmax] = f.b;
    let scale = md.xsize;
    for k in kmin..=kmax {
        let z = md.zsurf(k);
        for j in jmin..=jmax {
            let y = md.ysurf(j);
            for i in imin..=imax {
                let x = md.xsurf(i);
                let vec0 = [x - c0[0], y - c0[1], z - c0[2]];
                if f.plain && dot(&f.n_f, &vec0).abs() * scale > NEAR {
                    continue;
                }
                let vec1 = [x - c1[0], y - c1[1], z - c1[2]];
                let vec2 = [x - c2[0], y - c2[1], z - c2[2]];
                let val0 = dot(&vec0, &p0.n);
                let val1 = dot(&vec1, &p1.n);
                let val2 = dot(&vec2, &p2.n);
                let distance = if val0 >= 0.0 && val1 >= 0.0 && val2 >= 0.0 {
                    let vec = [0, 1, 2].map(|c| (vec0[c] + vec1[c] + vec2[c]) / 3.0);
                    dot(&f.n_f, &vec)
                } else {
                    let mut distance = NPY;
                    if val0 <= 0.0 {
                        distance = edge_distance(distance, &vec0, &vec1, p0, nv0, nv1);
                    }
                    if val1 <= 0.0 {
                        distance = edge_distance(distance, &vec1, &vec2, p1, nv1, nv2);
                    }
                    if val2 <= 0.0 {
                        distance = edge_distance(distance, &vec2, &vec0, p2, nv2, nv0);
                    }
                    distance
                };
                take(md.index(i, j, k), distance);
            }
        }
    }
}

/// [`Around`] of a defect (the source's patch faces and vertices marked): the source's unmarked
/// faces near the volume, those without a marked corner taken into `dist` in order. A NaN among
/// their corner normals, which ends the program at that face's turn: every face left to `border`.
fn source_around(
    g: &mut Globals,
    io: &mut Io,
    source: &mut Mris,
    patch: &mut Mris,
    maps: &PatchMaps,
    md: &DefectVolume<u8>,
) -> Around {
    let near: Vec<i32> = (0..source.nfaces)
        .filter(|&f| source.face(f as usize).marked == 0)
        .filter(|&f| face_box(md, &corners(source, f)).is_some())
        .collect();
    let mut a = Around {
        border: Vec::new(),
        dist: vec![NPY; md.data.len()],
        face: vec![-1; md.data.len()],
        from: vec![-1; md.data.len()],
    };
    let mut quiet = std::io::sink();
    let mut quiet = Io {
        out: &mut *io.out,
        err: &mut quiet,
        env: io.env,
    };
    for &fno in &near {
        let fv = source.face(fno as usize).v;
        if fv.iter().any(|&v| source.vertex(v as usize).marked != 0) {
            a.border.push(fno);
            continue;
        }
        match face_parts(g, &mut quiet, true, fno, source, patch, maps, md) {
            Ok(Some(f)) => face_distances(md, &f, |at, distance| {
                if distance.abs() < a.dist[at].abs() {
                    a.dist[at] = distance;
                    a.face[at] = fno;
                }
            }),
            Ok(None) => {}
            Err(_) => {
                return Around {
                    border: near,
                    ..Around::default()
                };
            }
        }
    }
    a
}

/// `MRIScomputeDistanceVolume(parms, 2.0)`: the signed distance volume of the corrected patch
/// (`patch`, FreeSurfer's `mris_defect`) joined to the rest of the source surface, at the defect
/// volume's voxels, into the patch's sign volume. The source's faces and vertices of the patch
/// marked, the patch's faces unmarked; every voxel `NPY` (1000); then each patch face and each
/// unmarked source face (patch faces first, in order): its corners' original positions' box
/// widened by 3 voxels (a box wholly outside the volume skipped; else clamped), the edges' and
/// corners' pseudo-normals ([`across_normal`], [`corner_normal`]; a NaN in a corner's ends the
/// program with `.<wsurf> & <fno>[<v0>(<marked>) <v1>(...) <v2>(...)][<n0x> <n1x> <n2x>]` and
/// status 255), then each voxel of the box (`xSURF`, ...) its signed distance to the face (as
/// `MRISbinarizeVolume` takes it), kept when its magnitude is below the voxel's. The marks
/// removed. Then the outer layer `NPY`; inside, a distance whose magnitude times `xsize` passes
/// 1.5 becomes `NPY`, the others times `xsize` limited to [-1, 1]; then, until a sweep changes
/// nothing, each inner `NPY` voxel (slice, row, column order, in place) next to a voxel with a
/// value below `NPY` (in the order -x, +x, -y, +y, -z, +z) takes that voxel's sign (1 or -1);
/// finally every value limited to [-1, 1].
///
/// The same values with less work (relay 77): the source's faces that no patch changes are
/// measured once per defect ([`Around`]), a face of ordinary shape only where its distance can
/// matter ([`is_plain`]), and the sweeps go through the voxels still `NPY` alone.
pub fn compute_distance_volume(
    g: &mut Globals,
    io: &mut Io,
    patch: &mut Mris,
    source: &mut Mris,
    maps: &PatchMaps,
    dp: &mut Dp,
) -> Result<(), Fatal> {
    let Some(md) = dp.mri_defect.as_ref() else {
        return Ok(());
    };
    let Some(dist) = dp.mri_defect_sign.as_mut() else {
        return Ok(());
    };
    let nf = usize::try_from(maps.n_faces).unwrap_or(0);
    let nv = usize::try_from(maps.n_vertices).unwrap_or(0);
    for &f in &maps.ftrans_to[..nf] {
        source.face_mut(f as usize).marked = 1;
    }
    for &v in &maps.vtrans_to[..nv] {
        source.vertex_mut(v as usize).marked = 1;
    }
    valcopy::clear_face_marks(patch);

    let scale = md.xsize;
    let (w, h, d) = (md.width, md.height, md.depth);
    dist.data.fill(NPY);
    let data = &mut dist.data;
    for fno in 0..patch.nfaces {
        if let Some(f) = face_parts(g, io, false, fno, source, patch, maps, md)? {
            face_distances(md, &f, |at, distance| {
                if distance.abs() < data[at].abs() {
                    data[at] = distance;
                }
            });
        }
    }
    // the source's faces in order, the ones no patch changes from their own volume: where two
    // are as near, the one with the lower number keeps the voxel (the patch's before both)
    if dp.around.is_none() {
        dp.around = Some(source_around(g, io, source, patch, maps, md));
    }
    if let Some(a) = dp.around.as_mut() {
        a.from.fill(-1);
        for ((v, from), (&s, &face)) in data
            .iter_mut()
            .zip(&mut a.from)
            .zip(a.dist.iter().zip(&a.face))
        {
            if s.abs() < v.abs() {
                *v = s;
                *from = face;
            }
        }
        let from = &mut a.from;
        for &fno in &a.border {
            if let Some(f) = face_parts(g, io, true, fno, source, patch, maps, md)? {
                face_distances(md, &f, |at, distance| {
                    let (near, now) = (distance.abs(), data[at].abs());
                    if near < now || (near == now && from.get(at).is_some_and(|&f| f > fno)) {
                        data[at] = distance;
                        if let Some(f) = from.get_mut(at) {
                            *f = -1;
                        }
                    }
                });
            }
        }
    }
    for &f in &maps.ftrans_to[..nf] {
        source.face_mut(f as usize).marked = 0;
    }
    for &v in &maps.vtrans_to[..nv] {
        source.vertex_mut(v as usize).marked = 0;
    }

    let inner = |a: i32, n: i32| a > 0 && a < n - 1;
    for k in 0..d {
        for j in 0..h {
            let at = dist.index(0, j, k);
            let row = &mut dist.data[at..at + w as usize];
            if !(inner(k, d) && inner(j, h) && w > 2) {
                row.fill(NPY);
                continue;
            }
            row[0] = NPY;
            row[w as usize - 1] = NPY;
            for v in &mut row[1..w as usize - 1] {
                let distance = *v;
                *v = if distance == NPY || f64::from(distance.abs() * scale) > 1.5 {
                    NPY
                } else if distance > 0.0 {
                    min(distance * scale, 1.0)
                } else {
                    max(distance * scale, -1.0)
                };
            }
        }
    }
    // the inner voxels still `NPY`, in order: each sweep goes through them alone
    let mut left: Vec<usize> = Vec::new();
    for k in 1..d - 1 {
        for j in 1..h - 1 {
            let row = dist.index(0, j, k);
            let inner = &dist.data[row + 1..row + (w as usize - 1).max(1)];
            left.extend(
                (row + 1..)
                    .zip(inner)
                    .filter(|&(_, &v)| v >= NPY)
                    .map(|(at, _)| at),
            );
        }
    }
    let (wu, slice) = (w as usize, w as usize * h as usize);
    let mut found = true;
    while found {
        found = false;
        let data = &mut dist.data;
        left.retain(|&at| {
            for near in [at - 1, at + 1, at - wu, at + wu, at - slice, at + slice] {
                let s = data[near];
                if s.abs() < NPY {
                    data[at] = if s > 0.0 { 1.0 } else { -1.0 };
                    found = true;
                    return false;
                }
            }
            true
        });
    }
    for s in &mut dist.data {
        let v = *s;
        *s = if v > 0.0 { min(1.0, v) } else { max(-1.0, v) };
    }
    Ok(())
}
