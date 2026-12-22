// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The registration of a sphere to a template by its folding (queue items 3.5-13 and 3.5-14;
//! relay 78 of track C, for `mris_register`): `utils/mrisurf_integrate.cpp`'s `MRISregister`
//! (lines 780-1252, [`register`]).
//!
//! Relay 79: `MRISvectorRegister` (lines 1255-1679, [`vector_register`]), the registration by
//! several fields, and `mrisWriteSnapshot`'s map ([`write_map_snapshot`]).
//!
//! The pieces are the library's: the maps on the sphere (fs.surf's `mrisp` and `mrisp_make`), the
//! rigid alignment ([`crate::rigid`]), the correlation terms ([`crate::corr`]) and the
//! integration ([`crate::integrate`]).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{
    FS_1581, FS_1587, FS_1588, FS_1590, FS_1760, FS_1763, FS_1765, FS_1766,
};
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::file_name_path;
use larmorx_freesurfer_io::colortab::{ctab_find_annotation, ctab_find_name};
use larmorx_freesurfer_io::imageio::image_write;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::basemisc::set_registration_sigmas;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::field_code::return_field_name;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp::{MrisP, from_parameterization};
use larmorx_freesurfer_surf::mrisp_fields::{
    blur_frames, from_parameterizations, to_parameterizations,
};
use larmorx_freesurfer_surf::mrisp_make::{
    BlurTables, Map, blur, mrisp_alloc, mrisp_clone, nonmax_suppress, to_parameterization,
};
use larmorx_freesurfer_surf::names::MRIS_BINARY_QUADRANGLE_FILE;
use larmorx_freesurfer_surf::views::{
    CANONICAL_VERTICES, ORIGINAL_VERTICES, TMP_VERTICES, TMP2_VERTICES,
};
use larmorx_freesurfer_surf::{
    curvfile, metric, mp, nbhd, positions, props, props5, props6, props10, readwrite, sampdist,
    toprest, valcopy, valfile, valmarks, valrest, vpos,
};

use crate::inflate::{bounded, open_log};
use crate::integrate::integration_epoch;
use crate::parms::{
    IP_NO_RIGID_ALIGN, IP_NO_SULC, IP_USE_CURVATURE, IntegrationParms, SURFACES,
    log_integration_parms,
};
use crate::rigid::{rigid_body_align_global, rigid_body_align_vector_global};

/// `IP_USE_INFLATED` (`parms->flags`).
pub const IP_USE_INFLATED: i32 = 0x0200;
/// `IMAGES_PER_SURFACE`: a template's frames for one surface (mean, variance, degrees of freedom).
pub const IMAGES_PER_SURFACE: i32 = 3;
/// `RIGHT_HEMISPHERE`, `LEFT_HEMISPHERE`.
const LEFT_HEMISPHERE: i32 = 0;
const RIGHT_HEMISPHERE: i32 = 1;

/// `mrisLogIntegrationParms(stdout, ...)`.
fn log_out(g: &Globals, io: &mut Io, mris: &Mris, p: &mut IntegrationParms) {
    let first = !p.log_first_done;
    p.log_first_done = true;
    log_integration_parms(g, io.env, &mut *io.out, mris, p, first);
}

/// `mrisLogIntegrationParms(stderr, ...)`.
fn log_err(g: &Globals, io: &mut Io, mris: &Mris, p: &mut IntegrationParms) {
    let first = !p.log_first_done;
    p.log_first_done = true;
    log_integration_parms(g, io.env, &mut *io.err, mris, p, first);
}

/// `mrisLogIntegrationParms(parms->fp, ...)`.
fn log_file(g: &Globals, io: &mut Io, mris: &Mris, p: &mut IntegrationParms) {
    let first = !p.log_first_done;
    p.log_first_done = true;
    if let Some(mut fp) = p.fp.take() {
        log_integration_parms(g, io.env, &mut fp, mris, p, first);
        p.fp = Some(fp);
    }
}

/// `fprintf(parms->fp, ...)`.
fn to_file(p: &mut IntegrationParms, line: &str) {
    if let Some(fp) = p.fp.as_mut() {
        let _ = fp.write_all(line.as_bytes());
    }
}

/// The parameters `MRISregister` puts back at its end (`INTEGRATION_PARMS_copy` of all of them but
/// `start_t`; the ones a registration changes).
struct Saved {
    f: [f32; 6],
    d: [f64; 5],
    i: [i32; 6],
}

impl Saved {
    fn of(p: &IntegrationParms) -> Saved {
        Saved {
            f: [
                p.l_corr, p.l_spring, p.l_nlarea, p.l_parea, p.l_dist, p.sigma,
            ],
            d: [p.tol, p.dt, p.scale, p.starting_sse, p.ending_sse],
            i: [
                p.n_averages,
                p.min_averages,
                p.frame_no,
                p.t,
                p.integration_type,
                p.niterations,
            ],
        }
    }

    fn put_back(self, p: &mut IntegrationParms) {
        [
            p.l_corr, p.l_spring, p.l_nlarea, p.l_parea, p.l_dist, p.sigma,
        ] = self.f;
        [p.tol, p.dt, p.scale, p.starting_sse, p.ending_sse] = self.d;
        [
            p.n_averages,
            p.min_averages,
            p.frame_no,
            p.t,
            p.integration_type,
            p.niterations,
        ] = self.i;
        (p.mrisp, p.mrisp_template) = (None, None);
    }
}

/// The angles of the rigid alignment's search.
#[derive(Clone, Copy, Debug)]
pub struct Angles {
    pub max_passes: i32,
    pub min_degrees: f32,
    pub max_degrees: f32,
    pub nangles: i32,
}

/// The surface's curvatures as they are now, put on the map's frame through its own positions:
/// `MRISfromParameterization`, `MRISnormalizeCurvature`, `MRIStoParameterization` (the map's
/// values normalized over the surface).
fn normalize_frame(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    map: &mut MrisP,
    fno: i32,
    which_norm: i32,
) -> Result<(), Fatal> {
    from_parameterization(g, io, map, mris, fno)?;
    metric::normalize_curvature(io, mris, which_norm);
    to_parameterization(g, io, mris, map, fno)
}

/// The surface at its canonical positions while `f` runs, then where it was
/// (`MRISsaveVertexPositions(TMP)`, `MRISrestoreVertexPositions(CANONICAL)`, ... of the
/// `DIAG_WRITE` files).
fn at_canonical(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    f: impl FnOnce(&mut Globals, &mut Io, &mut Mris) -> Result<(), Fatal>,
    write: impl FnOnce(&mut Globals, &mut Io, &mut Mris) -> Result<(), Fatal>,
) -> Result<(), Fatal> {
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    f(g, io, mris)?;
    write(g, io, mris)?;
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    Ok(())
}

/// `mrisIntegrationEpoch(mris, parms, base)`. FS-1590: its rounds take a quarter of the averages of
/// the one before and end at exactly `min_averages`; from a count that never meets it (with the
/// inflated surface's 256: any but 256, 1,024, 4,096, ...) FreeSurfer's rounds never end. Here,
/// in both modes, the last round is then the last with at least `min_averages`, or the first.
fn epoch(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    base: i32,
) -> Result<(), Fatal> {
    let min = parms.min_averages;
    let (mut n, mut last) = (base, base);
    while n != min && n != 0 {
        n /= 4;
        if n >= min {
            last = n;
        }
    }
    if n == min {
        last = min;
    } else {
        g.notices.add(
            &FS_1590,
            format!("MRISregister: {base} averages never come down to {min} by quarters: FreeSurfer's rounds never end; the last one here has {last}"),
        );
    }
    parms.min_averages = last;
    // (speed: the metric properties' copy kept from step to step, as `mris_sphere`'s unfolding does)
    sg.mp_retain();
    let r = integration_epoch(g, sg, io, dir, mris, parms, base);
    sg.mp_release();
    parms.min_averages = min;
    r.map(|_| ())
}

/// `MAX_NBHD_SIZE`: the entries of the list of neighbours per ring.
const MAX_NBHD_SIZE: usize = 200;

/// The long-range distances of `MRISregister`: with `sampling long-range distances` on standard
/// output, `max_nbrs` neighbours of each ring from the one after the neighbourhood's to
/// `nbhd_size` sampled on the original surface (`MRISsampleDistances`), the surface put back.
/// FS-1587: from 200 rings FreeSurfer writes past its list of rings (memory it does not own); an
/// error names it, in both modes. FS-1760: FreeSurfer then
/// writes the current distances past their lists, over other vertices'; noted.
fn long_range_distances(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &IntegrationParms,
) -> Result<(), Fatal> {
    let _ = writeln!(io.out, "sampling long-range distances");
    g.notices.add(
        &FS_1760,
        "MRISregister: long-range distances: FreeSurfer writes them over other vertices' (it crashes on small surfaces, and its result depends on its memory on others)",
    );
    let mut nbrs = vec![0i32; MAX_NBHD_SIZE];
    for i in i32::from(mris.nsize) + 1..=parms.nbhd_size {
        match usize::try_from(i).ok().and_then(|i| nbrs.get_mut(i)) {
            Some(n) => *n = parms.max_nbrs,
            None => {
                g.notices.add(
                    &FS_1587,
                    format!(
                        "MRISregister: {} rings: FreeSurfer writes past its list of 200",
                        parms.nbhd_size
                    ),
                );
                let msg = format!(
                    "MRISregister: distances over {} rings (199 at most: -vnum)",
                    parms.nbhd_size
                );
                log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
            }
        }
    }
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    sampdist::sample_distances(g, io, dir, mris, &nbrs, parms.nbhd_size)?;
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    Ok(())
}

/// `MRISripMedialWall(mris)` (`utils/mrisurf_deform.cpp` lines 4207-4226): with `ripping medial
/// wall...` on standard output, every vertex whose annotation's entry in the surface's colour
/// table is `Unknown` or `Medial_wall` ripped (an annotation the table does not have counts as
/// one of them when the table lacks one of the two names), then the faces with a ripped vertex.
/// A surface without a table: an error (FreeSurfer goes on with entries never set, FS-1588).
pub fn rip_medial_wall(g: &mut Globals, io: &mut Io, mris: &mut Mris) -> Result<(), Fatal> {
    let _ = writeln!(io.out, "ripping medial wall...");
    let Some(ct) = mris.ct.take() else {
        g.notices.add(
            &FS_1588,
            "MRISripMedialWall: an annotation without a colour table: FreeSurfer compares with entries never set",
        );
        let msg =
            "MRISripMedialWall: the annotation has no colour table to find the medial wall in";
        log::error_exit(g, io.err, ERROR_BADPARM, msg)?;
        return Err(Fatal::Exit(1));
    };
    let unknown = ctab_find_name(g, &ct, b"Unknown");
    let medial = ctab_find_name(g, &ct, b"Medial_wall");
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let v = mris.vertex_mut(vno);
        let structure = ctab_find_annotation(&ct, v.annotation);
        if structure == unknown || structure == medial {
            v.ripflag = 1;
        }
    }
    mris.ct = Some(ct);
    valrest::set_rip_in_faces_with_ripped_vertices(mris);
    Ok(())
}

/// `MRISregister(mris, mrisp_template, parms, max_passes, min_degrees, max_degrees, nangles)`.
///
/// On standard output the search's settings and the parameters; the neighbourhood of 3 taken and
/// left again, its mean count of neighbours kept as the surface's from then on (`avg_nbrs`:
/// FreeSurfer keeps the older weight of its distance term so, unless
/// `MRIS_REGISTER_NEW_BEHAVIOR` is set); the original distances; with `nbhd_size` above 3 the
/// long-range distances.
///
/// For each surface from the inflated one (`IP_USE_INFLATED`), the sulcal depth (the usual start)
/// or the smoothed white one (`IP_NO_SULC`: no rigid alignment then): its curvature read
/// (`<hemi>.<name>`) or computed from the surface of that name, normalized, kept as `H`. The first
/// surface aligns; the smoothed white one follows with twice the tolerance, a twentieth of the
/// correlation weight and a spring of 0.5 (`IP_USE_CURVATURE`); the inflated one goes with 256
/// averages at least and a third of the weight. For each width of the registration's list (4, 2,
/// 1, 0.5): the surface's map and the template's two frames blurred, each mean frame normalized
/// over the surface; the first time the rigid alignment ([`rigid_body_align_global`], then only it
/// with `niterations` 0); the first epoch of a registration begins with `first_pass_averages`
/// averages; then an epoch from `n_averages` down. Faces still negative at the end get one more
/// epoch: a tenth of the tolerance, 100 times the nonlinear area's weight, 64 averages, the other
/// weights over 100. The parameters are put back, `start_t` excepted.
///
/// With `DIAG_WRITE` the log `<hemi>.<base name>.out` and the curvature files of the targets, the
/// blurred maps and the rotated surface beside the surface's own file.
///
/// FS-1581: the widths set by the caller are lost after the first epoch (FreeSurfer puts its own
/// list back); the default keeps them, `reproduce` does as FreeSurfer.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn register(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    tables: &mut BlurTables,
    mris: &mut Mris,
    template: &MrisP,
    parms: &mut IntegrationParms,
    angles: Angles,
) -> Result<(), Fatal> {
    const F: &str = "MRISregister";
    let f6 = |x: f32| fmt_f(f64::from(x), 0, 6);
    let _ = write!(
        io.out,
        "MRISregister() -------\nmax_passes = {} \nmin_degrees = {} \nmax_degrees = {} \nnangles = {} \n",
        angles.max_passes,
        f6(angles.min_degrees),
        f6(angles.max_degrees),
        angles.nangles
    );
    log_out(g, io, mris, parms);
    let _ = writeln!(io.out, "--------------------");
    nbhd::reset_neighborhood_size(g, io, mris, 3)?;
    let incorrect_avg_nbrs = mris.avg_nbrs;
    nbhd::reset_neighborhood_size(g, io, mris, 1)?;
    let saved = Saved::of(parms);
    if mris.r#type == MRIS_BINARY_QUADRANGLE_FILE {
        toprest::remove_triangle_links(g, sg, io, mris)?;
    }
    let timer = Timer::new();
    let path = file_name_path(&mris.fname);
    // (the base name's buffer: only its length is checked)
    let h = if mris.hemisphere == LEFT_HEMISPHERE {
        "lh"
    } else {
        "rh"
    };
    let _ = bounded(io.err, format!("{path}/{h}.{}", parms.base_name), F, 811);
    metric::compute_original_vertex_distances(g, io, mris)?;
    if parms.nbhd_size > 3 {
        long_range_distances(g, sg, io, dir, mris, parms)?;
    }
    let base_dt = parms.dt;
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let show = g.gdiag & DIAG_SHOW != 0;
    if dwrite {
        let name = bounded(
            io.err,
            format!("{}.{}.out", hemi(mris), parms.base_name),
            F,
            839,
        );
        open_log(io, dir, parms, &name, parms.start_t != 0)?;
        log_file(g, io, mris, parms);
    }
    log_err(g, io, mris, parms);
    let mut first = true;
    let mut sno = if parms.flags & IP_NO_SULC != 0 {
        let _ = writeln!(io.err, "will not use the sulcal depth map");
        let _ = writeln!(io.err, "will not rigidly align the surface");
        first = false;
        2
    } else if parms.flags & IP_USE_INFLATED != 0 {
        0
    } else {
        1
    };
    let nsurfaces = if parms.nsurfaces > 0 {
        parms.nsurfaces
    } else {
        SURFACES
    };
    let mut big_averages = parms.start_t == 0 && parms.first_pass_averages > 0;
    let mut min_averages = 0;
    let widths = (sg.sigmas.clone(), sg.nsigmas);
    while sno < nsurfaces {
        if !first && parms.flags & IP_USE_CURVATURE == 0 {
            break;
        }
        let ino = sno * IMAGES_PER_SURFACE;
        parms.frame_no = ino;
        let Some(k) = usize::try_from(sno).ok().filter(|&k| k < 3) else {
            // FreeSurfer reads its lists of names past their three entries
            let msg = format!("{F}: there is no surface {sno} (three at most: -nsurfaces)");
            log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
            return Err(Fatal::Exit(1));
        };
        let text =
            |b: &Option<Vec<u8>>| b.as_ref().map(|b| String::from_utf8_lossy(b).into_owned());
        let mut fname;
        let precomputed = text(&sg.curvature_names[k]);
        if let Some(name) = &precomputed {
            fname = bounded(io.err, format!("{}.{name}", hemi(mris)), F, 888);
            let _ = writeln!(io.out, "{sno} Reading {fname}");
            // (what FreeSurfer has printed is written out while it identifies the file)
            let _ = io.out.flush();
            if curvfile::read_curvature_file(g, sg, io, dir, mris, &fname, None, None)? != 0 {
                let msg = format!("{F}: could not read curvature file '{fname}'\n");
                log::error_exit(g, io.err, g.gerror, &msg)?;
            }
            metric::normalize_curvature(io, mris, parms.which_norm);
            if parms.nonmax != 0 {
                nonmax_suppress(g, io, tables, mris)?;
            }
            if parms.trinarize_thresh > 0.0 {
                props::trinarize_curvature(mris, parms.trinarize_thresh);
            }
        } else {
            fname = text(&sg.surface_names[k]).unwrap_or_default();
            fname = bounded(io.err, fname, F, 908);
            positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
            let _ = writeln!(io.out, "{sno} Reading {fname}");
            if vpos::read_vertex_positions(g, sg, io, dir, mris, &fname)? != 0 {
                let msg = format!("{F}: could not read surface file {fname}");
                log::error_exit(g, io.err, ERROR_NOFILE, &msg)?;
            }
            nbhd::reset_neighborhood_size(g, io, mris, -1)?;
            mp::compute_metric_properties(g, sg, io, mris)?;
            props6::compute_second_fundamental_form(g, sg, io, dir, mris)?;
            props5::use_mean_curvature(mris);
            metric::normalize_curvature(io, mris, parms.which_norm);
            if parms.nonmax != 0 {
                nonmax_suppress(g, io, tables, mris)?;
            }
            nbhd::reset_neighborhood_size(g, io, mris, 1)?;
            positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
            mp::compute_metric_properties(g, sg, io, mris)?;
        }
        metric::store_mean_curvature(mris);
        if io.env.get("MRIS_REGISTER_NEW_BEHAVIOR").is_none() {
            mris.avg_nbrs = incorrect_avg_nbrs;
        }
        if show {
            let _ = if precomputed.is_some() {
                writeln!(io.out, "reading precomputed curvature from {fname}")
            } else {
                writeln!(io.out, "calculating curvature of {fname} surface")
            };
        }
        if dwrite {
            let line = if precomputed.is_some() {
                format!("using precomputed curvature from {fname}\n")
            } else {
                format!("calculating curvature of {fname} surface\n")
            };
            to_file(parms, &line);
        }
        if sno == 2 && parms.flags & IP_USE_CURVATURE != 0 {
            parms.tol *= 2.0;
            parms.l_corr /= 20.0;
            parms.l_spring = 0.5;
            if dwrite {
                log_file(g, io, mris, parms);
            }
            log_err(g, io, mris, parms);
        } else if !first {
            break;
        }
        if sno == 0 {
            min_averages = parms.min_averages;
            parms.min_averages = 256;
            parms.l_corr /= 3.0;
            if dwrite {
                log_file(g, io, mris, parms);
            }
            log_err(g, io, mris, parms);
        }
        let mut i = 0usize;
        while (i as f64) < sg.nsigmas {
            let sigma = sg.sigmas.get(i).copied().unwrap_or(0.0);
            parms.sigma = sigma;
            parms.dt = base_dt;
            let s22 = fmt_f(f64::from(sigma), 2, 2);
            if show {
                let _ = writeln!(io.out, "\nblurring surfaces with sigma={s22}...");
            }
            if dwrite {
                to_file(
                    parms,
                    &format!("\ncorrelating surfaces with with sigma={s22}\n"),
                );
            }
            if dwrite && i == 0 && (parms.start_t == 0 || sno <= 1) {
                let v = mris.vertex(0);
                let f1 = |x: f32| fmt_f(f64::from(x), 2, 1);
                let line = format!(
                    "writing target curvature, i={i}, start_t={}, sno={sno}, v0=({}, {}, {})\n",
                    parms.start_t,
                    f1(v.cx),
                    f1(v.cy),
                    f1(v.cz)
                );
                to_file(parms, &line);
                let name = format!("{path}/{}.{}.target{sno}", hemi(mris), parms.base_name);
                let norm = parms.which_norm;
                at_canonical(
                    g,
                    sg,
                    io,
                    mris,
                    |g, io, mris| {
                        from_parameterization(g, io, template, mris, ino)?;
                        metric::normalize_curvature(io, mris, norm);
                        Ok(())
                    },
                    |g, io, mris| {
                        let name = bounded(io.err, name, F, 1007);
                        curvfile::write_curvature(g, io, dir, mris, &name, None).map(|_| ())
                    },
                )?;
            }
            props5::use_mean_curvature(mris);
            let mut map = mrisp_alloc(g, io, 1.0, 1)?;
            to_parameterization(g, io, mris, &mut map, 0)?;
            let mut source = blur(g, io, tables, &map, None, sigma, 0)?;
            let target = blur(g, io, tables, template, None, sigma, ino)?;
            let mut target = blur(g, io, tables, template, Some(target), sigma, ino + 1)?;
            drop(map);
            if show {
                let _ = writeln!(io.out, "done.");
            }
            normalize_frame(g, io, mris, &mut target, ino, parms.which_norm)?;
            if dwrite {
                let name = format!(
                    "{path}/{}.{}.sno{sno}_target_blur{s22}",
                    hemi(mris),
                    parms.base_name
                );
                at_canonical(
                    g,
                    sg,
                    io,
                    mris,
                    |g, io, mris| from_parameterization(g, io, template, mris, ino),
                    |g, io, mris| {
                        let name = bounded(io.err, name, F, 1064);
                        curvfile::write_curvature(g, io, dir, mris, &name, None).map(|_| ())
                    },
                )?;
            }
            normalize_frame(g, io, mris, &mut source, 0, parms.which_norm)?;
            parms.mrisp = Some(Map(source));
            parms.mrisp_template = Some(Map(target));
            if dwrite {
                let name = format!(
                    "{path}/{}.{}.sno{sno}_blur{s22}",
                    hemi(mris),
                    parms.base_name
                );
                let name = bounded(io.err, name, F, 1091);
                curvfile::write_curvature(g, io, dir, mris, &name, None)?;
                if diag::verbose_on(g) {
                    let name = format!(
                        "{path}/{}.{}.{:04}blur{s22}",
                        hemi(mris),
                        parms.base_name,
                        parms.start_t
                    );
                    let name = bounded(io.err, name, F, 1107);
                    if show {
                        let _ = write!(io.out, "writing curvature file {name}...");
                    }
                    curvfile::write_curvature(g, io, dir, mris, &name, None)?;
                    if show {
                        let _ = writeln!(io.out, "done.");
                    }
                }
            }
            if first && i == 0 {
                if sno >= 1 {
                    first = false;
                }
                if parms.flags & IP_NO_RIGID_ALIGN == 0 {
                    if show {
                        let _ = writeln!(io.out, "finding optimal rigid alignment");
                    }
                    if dwrite {
                        to_file(parms, "finding optimal rigid alignment\n");
                    }
                    rigid_body_align_global(
                        g,
                        sg,
                        io,
                        dir,
                        mris,
                        parms,
                        angles.min_degrees,
                        angles.max_degrees,
                        angles.nangles,
                    )?;
                    if dwrite && parms.write_iterations != 0 {
                        let name = format!(
                            "{}/{}.{}.sno{sno}.rotated",
                            file_name_path(&mris.fname),
                            hemi(mris),
                            parms.base_name
                        );
                        let name = bounded(io.err, name, F, 1164);
                        let _ = writeln!(io.out, "writing rigid aligned surface to {name}");
                        readwrite::write(g, io, dir, mris, &name)?;
                    }
                    positions::save_vertex_positions(g, io, mris, TMP2_VERTICES)?;
                    if parms.niterations == 0 {
                        break;
                    }
                }
            }
            valmarks::clear_momentum(mris);
            if big_averages {
                set_registration_sigmas(sg, Some(&[4.0]), 1);
                epoch(g, sg, io, dir, mris, parms, parms.first_pass_averages)?;
                set_registration_sigmas(sg, None, 0);
                if (&sg.sigmas, sg.nsigmas) != (&widths.0, widths.1) {
                    g.notices.add(
                        &FS_1581,
                        format!("{F}: the widths given are lost after the first epoch (FreeSurfer goes on with 4, 2, 1 and 0.5)"),
                    );
                    if !g.notices.reproduce() {
                        (sg.sigmas, sg.nsigmas) = widths.clone();
                    }
                }
                big_averages = false;
            }
            epoch(g, sg, io, dir, mris, parms, parms.n_averages)?;
            i += 1;
        }
        if parms.niterations == 0 {
            break;
        }
        if sno == 0 {
            parms.min_averages = min_averages;
            parms.l_corr *= 3.0;
            if dwrite {
                log_file(g, io, mris, parms);
            }
            if show {
                log_err(g, io, mris, parms);
            }
        }
        sno += 1;
    }
    if mris.neg_area > 0.0 {
        parms.tol /= 10.0;
        if show {
            let _ = writeln!(io.out, "\nRemoving remaining folds...");
        }
        if dwrite {
            to_file(parms, "removing remaining folds...\n");
        }
        parms.l_nlarea *= 100.0;
        parms.n_averages = 64;
        parms.l_parea /= 100.0;
        parms.l_spring /= 100.0;
        parms.l_corr /= 100.0;
        parms.l_dist /= 100.0;
        epoch(g, sg, io, dir, mris, parms, parms.n_averages)?;
    }
    let hours = f64::from(timer.milliseconds() as f32 / (1000.0 * 60.0 * 60.0));
    let line = format!("registration took {} hours\n", fmt_f(hours, 2, 2));
    if show {
        let _ = io.out.write_all(line.as_bytes());
    }
    if dwrite {
        to_file(parms, &line);
        parms.fp = None;
    }
    saved.put_back(parms);
    let _ = writeln!(
        io.out,
        "MRISregister() return, current seed {}",
        larmorx_freesurfer_core::random::get_random_seed(g)
    );
    let _ = io.out.flush();
    Ok(())
}

/// `mrisWriteSnapshot`'s map of a parameterized sphere, with verbose diagnostics
/// (`utils/mrisurf_io.cpp` lines 2321-2334): `writing <base name><t %04d>.hipl` on standard output
/// with `DIAG_SHOW`, frame 0 of the registration's map of the surface (a new one when there is
/// none) made from the curvatures as they are, and the image written (`MRISPwrite`, `ImageWrite`:
/// the HIPS library is gone, so only its messages and an empty file).
pub fn write_map_snapshot(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    t: i32,
) -> Result<(), Fatal> {
    let name = format!("{}{t:04}.hipl", parms.base_name);
    let name = bounded(io.err, name, "mrisWriteSnapshot", 2324);
    if g.gdiag & DIAG_SHOW != 0 {
        let _ = writeln!(io.out, "writing {name}");
    }
    let mut map = match parms.mrisp.take() {
        Some(m) => m.0,
        None => mrisp_alloc(g, io, 1.0, 1)?,
    };
    to_parameterization(g, io, mris, &mut map, 0)?;
    image_write(g, io.out, io.err, dir, Some(&map.ip), &name)?;
    parms.mrisp = Some(Map(map));
    Ok(())
}

/// The registration's own memory between two calls of [`vector_register`] (its `static int
/// first`): whether a rigid alignment is still to come.
#[derive(Clone, Copy, Debug)]
pub struct FirstPass(pub bool);

/// One field's values read into the surface's curvature, normalized, and kept as its original
/// values; `false` for a field that could not be read (its weights are then 0).
#[allow(clippy::too_many_arguments)]
fn load_field(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    n: usize,
    path: &str,
) -> Result<(), Fatal> {
    const F: &str = "MRISvectorRegister";
    let field = parms.fields[n].clone();
    let h = hemi(mris);
    let f1 = |x: f32| fmt_f(f64::from(x), 2, 1);
    let _ = writeln!(
        io.err,
        "  -loading field {n} with correlation coefficients ( {} , {} )...",
        f1(field.l_corr),
        f1(field.l_pcorr)
    );
    let give_up = |io: &mut Io, parms: &mut IntegrationParms| {
        let _ = writeln!(io.err, "setting up correlation coefficient to zero");
        (parms.fields[n].l_corr, parms.fields[n].l_pcorr) = (0.0, 0.0);
    };
    if let Some(name) = &field.name {
        let name = String::from_utf8_lossy(name).into_owned();
        let folder = parms.overlay_dir.as_ref().map_or_else(
            || "label".to_owned(),
            |d| String::from_utf8_lossy(d).into_owned(),
        );
        let line = if parms.overlay_dir.is_some() {
            1361
        } else {
            1348
        };
        let fname = bounded(io.err, format!("{path}/../{folder}/{h}.{name}"), F, line);
        let _ = writeln!(io.out, "reading overlay file {fname}...");
        if valfile::read_values(g, sg, io, dir, mris, &fname)? != 0 {
            let msg = format!("{}: could not read overlay file {fname}", g.progname);
            log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        }
        if mris.ct.is_some() {
            rip_medial_wall(g, io, mris)?;
        }
        valcopy::copy_values_to_curvature(mris);
    } else if let Some(name) = return_field_name(io, field.field)? {
        let fname = format!("{h}.{name}");
        if curvfile::read_curvature_file(g, sg, io, dir, mris, &fname, None, None)? != 0 {
            let _ = writeln!(io.err, "{F}: could not read curvature file '{fname}'");
            give_up(io, parms);
            return Ok(());
        }
    } else {
        // (0 and 2, the fields computed from a surface: the names have three places)
        let k = usize::try_from(field.field).unwrap_or(0).min(2);
        let fname = sg.surface_names[k]
            .as_ref()
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default();
        let fname = bounded(io.err, fname, F, 1395);
        positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
        if vpos::read_vertex_positions(g, sg, io, dir, mris, &fname)? != 0 {
            let msg = format!("{F}: could not read surface file {fname}");
            log::error_printf(g, io.err, ERROR_NOFILE, &msg);
            give_up(io, parms);
            return Ok(());
        }
        g.notices.add(
            &FS_1766,
            format!(
                "{F}: the computed field {}: FreeSurfer stops with a failed assertion",
                field.field
            ),
        );
        if g.notices.reproduce() {
            let r = nbhd::set_neighborhood_size_and_dist(g, sg, io, mris, -1);
            // (the failed assertion's message is flushed)
            let _ = io.out.flush();
            r?;
        } else {
            nbhd::reset_neighborhood_size(g, io, mris, 3)?;
        }
        mp::compute_metric_properties(g, sg, io, mris)?;
        props6::compute_second_fundamental_form(g, sg, io, dir, mris)?;
        props5::use_mean_curvature(mris);
        nbhd::reset_neighborhood_size(g, io, mris, 1)?;
        positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
        if !g.notices.reproduce() {
            mp::compute_metric_properties(g, sg, io, mris)?;
        }
    }
    if field.navgs > 0 {
        g.notices.add(
            &FS_1765,
            format!("{F}: the averages asked for an overlay are never made (FreeSurfer reads another field's count)"),
        );
        if !g.notices.reproduce() {
            props10::mris_average_curvatures(mris, field.navgs);
        }
    }
    props::normalize_field(io, mris, field.r#type != 0, field.which_norm);
    valrest::set_curvatures_to_orig_values(g, mris, n as i32)
}

/// `MRISvectorRegister(mris, mrisp_template, parms, max_passes, min_degrees, max_degrees,
/// nangles)`: the surface registered by its fields (`parms.fields`), each with a place in the
/// atlas and its weights.
///
/// The fields with a weight: an overlay's file (`<folder>/../label/<hemi>.<name>`, or
/// `overlay_dir` for `label`), a curvature file (`<hemi>.<field's name>`; one that cannot be read
/// loses its weight), or the mean curvature of a surface; each normalized (a distance field: by
/// its largest value) and kept. For each width of the list: the template's frames in use blurred
/// (the variances only when the atlas was made of more than one subject), each mean normalized
/// over the surface; the surface's fields mapped, blurred and normalized likewise; the first time
/// the rigid alignment ([`rigid_body_align_vector_global`]) unless `IP_NO_RIGID_ALIGN`; an epoch
/// from `n_averages` down. At the end the tolerance a tenth and the nonlinear area's weight five
/// times larger, for one more epoch; these stay so for a second call.
///
/// Defects: FS-1763 (FreeSurfer takes the sphere itself for the original surface: every original
/// distance is 0, and with a distance weight the program ends with `Too many errors!`; the default
/// keeps the original surface read before and its distances, as [`register`] does), FS-1764 (the
/// maps of a sphere off its centre), FS-1765 (an overlay's averages), FS-1766 (the computed
/// fields), FS-1767 (the polar weight).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn vector_register(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    template: &MrisP,
    parms: &mut IntegrationParms,
    angles: Angles,
    first: &mut FirstPass,
) -> Result<(), Fatal> {
    const F: &str = "MRISvectorRegister";
    if mris.r#type == MRIS_BINARY_QUADRANGLE_FILE {
        toprest::remove_triangle_links(g, sg, io, mris)?;
    }
    let timer = Timer::new();
    if f64::from(parms.l_dist).abs() >= 1e-15 {
        g.notices.add(
            &FS_1763,
            format!("{F}: FreeSurfer takes the sphere for the original surface: its distances are lost, and the program ends with an error"),
        );
    }
    if g.notices.reproduce() {
        positions::save_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    } else {
        metric::compute_original_vertex_distances(g, io, mris)?;
    }
    let path = file_name_path(&mris.fname);
    let h = if mris.hemisphere == LEFT_HEMISPHERE {
        "lh"
    } else {
        "rh"
    };
    let _ = bounded(io.err, format!("{path}/{h}.{}", parms.base_name), F, 1281);
    let base_dt = parms.dt;
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let show = g.gdiag & DIAG_SHOW != 0;
    let h = hemi(mris);
    if dwrite {
        let name = bounded(io.err, format!("{h}.{}.out", parms.base_name), F, 1290);
        if parms.start_t == 0 {
            open_log(io, dir, parms, &name, false)?;
        }
        log_file(g, io, mris, parms);
    }
    if show {
        log_err(g, io, mris, parms);
    }
    let weight = |f: &crate::corr::FieldLabel| f64::from(f.l_corr + f.l_pcorr);
    let indices: Vec<usize> = (0..parms.fields.len())
        .filter(|&n| !fzero(weight(&parms.fields[n])))
        .collect();
    let nframes = indices.len();
    if nframes == 0 {
        return Ok(());
    }
    let _ = writeln!(io.err, "MRISvectorRegister will use {nframes} fields");
    let means: Vec<i32> = indices
        .iter()
        .map(|&n| parms.fields[n].frame.wrapping_mul(IMAGES_PER_SURFACE))
        .collect();
    let all: Vec<i32> = means
        .iter()
        .copied()
        .chain(means.iter().map(|f| f.wrapping_add(1)))
        .collect();
    let ncorrs = parms.fields.len();
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let vp = valrest::ValsVp {
            vals: vec![0.0; ncorrs],
            orig_vals: vec![0.0; ncorrs],
            nvals: ncorrs as i32,
        };
        valrest::set_vals_vp(mris.vertex_mut(vno), vp);
    }
    for n in 0..ncorrs {
        if !fzero(weight(&parms.fields[n])) {
            load_field(g, sg, io, dir, mris, parms, n, &path)?;
        }
    }
    // (the averages of the field after the last: none)
    props10::mris_average_curvatures(mris, 0);
    parms.mrisp_template = Some(Map(mrisp_clone(template)));
    parms.mrisp = Some(Map(mrisp_clone(template)));
    // the number of the last field looked at, which names the files of `DIAG_WRITE`
    let mut last = ncorrs;
    let mut i = 0usize;
    while (i as f64) < sg.nsigmas {
        if dwrite && i == 0 && parms.start_t == 0 {
            let map = parms.mrisp_template.take().expect("the template's map");
            from_parameterizations(g, io, &map.0, mris, &means, &indices)?;
            parms.mrisp_template = Some(map);
            let name = format!("{path}/{h}.{}.target", parms.base_name);
            let name = bounded(io.err, name, F, 1462);
            write_curvature_said(g, io, dir, mris, &name, "...\n")?;
        }
        if parms.flags & IP_NO_RIGID_ALIGN != 0 {
            first.0 = false;
        }
        let sigma = sg.sigmas.get(i).copied().unwrap_or(0.0);
        parms.sigma = sigma;
        parms.dt = base_dt;
        let s22 = fmt_f(f64::from(sigma), 2, 2);
        if show {
            let _ = writeln!(io.out, "\nblurring surfaces with sigma={s22}...");
        }
        if dwrite {
            to_file(
                parms,
                &format!("\ncorrelating surfaces with with sigma={s22}\n"),
            );
            if diag::verbose_on(g) {
                let name = format!(
                    "{path}/{h}.{}.{:04}target{s22}",
                    parms.base_name, parms.start_t
                );
                let name = bounded(io.err, name, F, 1493);
                write_curvature_said(g, io, dir, mris, &name, "...")?;
            }
        }
        let tenth = (2.0 * sigma) as i32;
        let _ = writeln!(
            io.err,
            "blurring {nframes} target fields (means and variances)..."
        );
        let subjects = first_count(template);
        let used = if subjects <= 1.0 { &means } else { &all };
        let map = parms.mrisp_template.take().expect("the template's map");
        let mut map = blur_frames(g, io, template, map.0, sigma, used)?;
        from_parameterizations(g, io, &map, mris, &means, &indices)?;
        if dwrite {
            let _ = writeln!(io.err, "writing target curvature for field {last}");
            let name = format!("{h}.target_{last}_{tenth}");
            curvfile::write_curvature(g, io, dir, mris, &name, None)?;
        }
        let verbose = dwrite && diag::verbose_on(g);
        normalize_fields(g, io, dir, mris, parms, &indices, "target", tenth, verbose)?;
        to_parameterizations(g, io, mris, &mut map, &means, &indices)?;
        parms.mrisp_template = Some(Map(map));
        for &n in &indices {
            valrest::set_orig_values_to_values(g, mris, n as i32)?;
        }
        let mut source = mrisp_clone(template);
        to_parameterizations(g, io, mris, &mut source, &means, &indices)?;
        let _ = writeln!(io.err, "blurring {nframes} source field (means only)...");
        let map = parms.mrisp.take().expect("the surface's map");
        let mut map = blur_frames(g, io, &source, map.0, sigma, &means)?;
        drop(source);
        from_parameterizations(g, io, &map, mris, &means, &indices)?;
        normalize_fields(g, io, dir, mris, parms, &indices, "source", tenth, dwrite)?;
        last = nframes;
        valrest::set_values_to_curvatures(g, mris, indices[0] as i32)?;
        if mris.ct.is_some() {
            rip_medial_wall(g, io, mris)?;
        }
        to_parameterization(g, io, mris, &mut map, 0)?;
        parms.mrisp = Some(Map(map));
        if show {
            let _ = writeln!(io.out, "done.");
        }
        if std::mem::replace(&mut first.0, false) && parms.flags & IP_NO_RIGID_ALIGN == 0 {
            if show {
                let _ = writeln!(io.out, "finding optimal rigid alignment");
            }
            if dwrite {
                to_file(parms, "finding optimal rigid alignment\n");
            }
            rigid_body_align_vector_global(
                g,
                sg,
                io,
                dir,
                mris,
                parms,
                angles.min_degrees,
                angles.max_degrees,
                angles.nangles,
            )?;
            positions::save_vertex_positions(g, io, mris, TMP2_VERTICES)?;
            if dwrite && parms.write_iterations != 0 {
                readwrite::write(g, io, dir, mris, "rotated")?;
            }
        }
        valmarks::clear_momentum(mris);
        epoch(g, sg, io, dir, mris, parms, parms.n_averages)?;
        i += 1;
    }
    parms.tol /= 10.0;
    if show {
        let _ = writeln!(io.out, "\nRemoving remaining folds...");
    }
    if dwrite {
        to_file(parms, "\nRemoving remaining folds...\n");
    }
    parms.l_nlarea *= 5.0;
    epoch(g, sg, io, dir, mris, parms, parms.n_averages)?;
    let hours = f64::from(timer.milliseconds() as f32 / (1000.0 * 60.0 * 60.0));
    let line = format!("registration took {} hours\n", fmt_f(hours, 2, 2));
    if show {
        let _ = io.out.write_all(line.as_bytes());
    }
    if dwrite {
        to_file(parms, &line);
    }
    Ok(())
}

/// The hemisphere of the registration's file names.
fn hemi(mris: &Mris) -> &'static str {
    if mris.hemisphere == RIGHT_HEMISPHERE {
        "rh"
    } else {
        "lh"
    }
}

/// The first pixel of the map's third frame: how many subjects the atlas was made of (0 when the
/// map has no such frame).
fn first_count(map: &MrisP) -> f32 {
    let ip = &map.ip;
    let at = usize::try_from(2 * i64::from(ip.orows) * i64::from(ip.ocols) * 4).unwrap_or(0);
    ip.image
        .as_ref()
        .and_then(|b| b.get(at..at + 4))
        .map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The surface's curvature written, with `writing curvature file <name>` and `done.` around it
/// on standard output with `DIAG_SHOW`.
fn write_curvature_said(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    name: &str,
    end: &str,
) -> Result<(), Fatal> {
    let show = g.gdiag & DIAG_SHOW != 0;
    if show {
        let _ = write!(io.out, "writing curvature file {name}{end}");
    }
    curvfile::write_curvature(g, io, dir, mris, name, None)?;
    if show {
        let _ = writeln!(io.out, "done.");
    }
    Ok(())
}

/// Each field in use normalized over the surface (its values through the curvature): `normalized
/// <which> field ...` on standard error; with `write` its curvature as `<hemi>.<which>_<k>_<2
/// sigma>`.
#[allow(clippy::too_many_arguments)]
fn normalize_fields(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &IntegrationParms,
    indices: &[usize],
    which: &str,
    tenth: i32,
    write: bool,
) -> Result<(), Fatal> {
    for (k, &n) in indices.iter().enumerate() {
        let f = &parms.fields[n];
        let _ = writeln!(
            io.err,
            "normalized {which} field {n} (frame = {}({}) - field = {})...",
            f.frame,
            f.frame.wrapping_mul(IMAGES_PER_SURFACE),
            f.field
        );
        valrest::set_values_to_curvatures(g, mris, n as i32)?;
        props::normalize_field(io, mris, f.r#type != 0, f.which_norm);
        valrest::set_curvatures_to_values(g, mris, n as i32)?;
        if write {
            let name = format!("{}.{which}_{k}_{tenth}", hemi(mris));
            let _ = writeln!(io.err, "writing {which} curvature for field {k}");
            curvfile::write_curvature(g, io, dir, mris, &name, None)?;
        }
    }
    Ok(())
}
