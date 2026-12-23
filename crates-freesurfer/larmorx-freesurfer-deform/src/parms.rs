// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The integration parameters of a surface's deformation (`include/mrisurf.h`'s
//! `INTEGRATION_PARMS`, its constructor: every field 0) and their log
//! (`utils/mrisurf_integrate.cpp`'s `mrisLogIntegrationParms`, lines 31-230; queue item 3.4-07;
//! relay 69 of track D, for `mris_inflate`): [`IntegrationParms`], [`log_integration_parms`].
//!
//! Only the fields the ported callers read or print are kept; each has the C type of
//! `INTEGRATION_PARMS`'s field (`float` weights, `double` steps and tolerances).

use std::io::Write;

use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp_make::Map;

use crate::corr::FieldLabel;

/// `INTEGRATE_LINE_MINIMIZE`: a quadratic fit along the gradient.
pub const INTEGRATE_LINE_MINIMIZE: i32 = 0;
/// `INTEGRATE_MOMENTUM`.
pub const INTEGRATE_MOMENTUM: i32 = 1;
/// `INTEGRATE_ADAPTIVE`.
pub const INTEGRATE_ADAPTIVE: i32 = 2;
/// `INTEGRATE_LM_SEARCH`: a binary search along the gradient.
pub const INTEGRATE_LM_SEARCH: i32 = 3;
/// `NO_PROJECTION`.
pub const NO_PROJECTION: i32 = 0;
/// `EPSILON` (`include/mrisurf.h`): Sethian's inflation constant.
pub const EPSILON: f64 = 0.25;
/// `IPFLAG_HVARIABLE` (`parms->flags`).
pub const IPFLAG_HVARIABLE: i32 = 0x0001;
/// `IP_USE_CURVATURE`.
pub const IP_USE_CURVATURE: i32 = 0x0010;
/// `IP_NO_RIGID_ALIGN`.
pub const IP_NO_RIGID_ALIGN: i32 = 0x0020;
/// `IP_NO_SULC`.
pub const IP_NO_SULC: i32 = 0x0100;
/// `SURFACES` (`include/mrisurf_base.h`): the entries of `curvature_names` (3).
pub const SURFACES: i32 = 3;

/// `INTEGRATION_PARMS`, the fields the ported deformations use. `Default` is the C++
/// constructor's: every number 0, `base_name` empty, no log file.
#[derive(Debug, Default)]
pub struct IntegrationParms {
    pub tol: f64,
    pub l_angle: f32,
    pub l_area: f32,
    pub l_parea: f32,
    pub l_nlarea: f32,
    pub l_nldist: f32,
    pub l_thick_normal: f32,
    pub l_thick_spring: f32,
    pub l_ashburner_triangle: f32,
    pub l_corr: f32,
    pub l_pcorr: f32,
    pub l_curv: f32,
    pub l_lap: f32,
    pub l_spring: f32,
    pub l_nlspring: f32,
    pub l_spring_norm: f32,
    pub l_tspring: f32,
    pub l_nltspring: f32,
    pub l_nspring: f32,
    pub l_repulse: f32,
    pub l_repulse_ratio: f32,
    pub l_boundary: f32,
    pub l_dist: f32,
    pub l_location: f32,
    pub l_targetpointset: f32,
    pub l_neg: f32,
    pub l_intensity: f32,
    pub l_sphere: f32,
    pub l_expand: f32,
    pub l_grad: f32,
    pub l_convex: f32,
    pub l_tsmooth: f32,
    pub l_surf_repulse: f32,
    pub l_external: f32,
    pub l_thick_parallel: f32,
    pub l_thick_min: f32,
    pub l_shrinkwrap: f32,
    pub l_expandwrap: f32,
    pub l_dura: f32,
    pub l_histo: f32,
    pub l_map: f64,
    pub l_map2d: f64,
    pub n_averages: i32,
    /// `min_averages`: the last count of averages an integration epoch takes.
    pub min_averages: i32,
    /// `starting_sse`, `ending_sse`: an integration's SSE at its start and its end.
    pub starting_sse: f64,
    pub ending_sse: f64,
    pub nbhd_size: i32,
    pub max_nbrs: i32,
    pub write_iterations: i32,
    /// `char base_name[STRLEN]`.
    pub base_name: String,
    pub projection: i32,
    pub niterations: i32,
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub start_t: i32,
    pub t: i32,
    pub integration_type: i32,
    pub momentum: f64,
    pub dt: f64,
    pub base_dt: f64,
    pub flags: i32,
    pub dt_increase: f64,
    pub dt_decrease: f64,
    pub error_ratio: f64,
    pub epsilon: f64,
    pub desired_rms_height: f64,
    pub scale: f64,
    pub sigma: f32,
    pub nfields: i32,
    pub target_radius: f32,
    pub nsurfaces: i32,
    pub rms: f64,
    pub complete_dist_mat: i32,
    pub smooth_averages: i32,
    pub ico_order: i32,
    pub remove_neg: i32,
    pub which_surface: i32,
    pub min_dist: f64,
    pub stressthresh: f64,
    pub explode_flag: i32,
    /// `mrisTearStressedRegions`' static count of its calls (one run, one count).
    pub tear_calls: i32,
    /// `parms->fp`: the log file (`INTEGRATION_PARMS_openFp`), written unbuffered.
    pub fp: Option<std::fs::File>,
    /// `mrisLogIntegrationParms`' `static int first` (the run's: its first log adds the long
    /// list).
    pub log_first_done: bool,
    /// `mrisComputeDistanceTerm`'s `static int iter`: the calls that wrote the vertex
    /// `Gdiag_no`'s log.
    pub dist_log_iter: i32,
    /// `MRIScomputeSSE`'s `static int logSSECount`: its calls so far.
    pub log_sse_count: i32,
    /// `MRIScomputeSSE`'s `static int logSSE`: `FREESURFER_logSSE` set at its first call.
    pub log_sse: bool,
    // The registration's (relay 78 of track C, `mris_register`): the correlation of the surface's
    // curvature with a template on the sphere ([`crate::corr`]). No other caller sets them.
    /// `mrisp`, `mrisp_template`: the surface's and the template's maps, blurred.
    pub mrisp: Option<Map>,
    pub mrisp_template: Option<Map>,
    /// `frame_no`: the template's frame of means in use (the variances follow it).
    pub frame_no: i32,
    /// `abs_norm`: the correlation error sums magnitudes instead of squares.
    pub abs_norm: i32,
    /// `fields[0..nfields]`: the fields of a registration of several.
    pub fields: Vec<FieldLabel>,
    /// `var_smoothness` and its arrays, one value per vertex.
    pub var_smoothness: i32,
    pub vsmoothness: Option<Vec<f32>>,
    pub dist_error: Option<Vec<f32>>,
    pub area_error: Option<Vec<f32>>,
    pub geometry_error: Option<Vec<f32>>,
    pub which_norm: i32,
    /// `first_pass_averages`: the averages of the registration's first epoch.
    pub first_pass_averages: i32,
    pub nonmax: i32,
    pub trinarize_thresh: f32,
    pub overlay_dir: Option<Vec<u8>>,
    /// `gMRISexternalSSE`: an error of the caller's own, the first of `MRIScomputeSSE`'s terms
    /// (relay 79 of track C).
    pub external_sse: Option<crate::external::ExternalSse>,
    /// An integration's compact copy of the surface, from which the errors along a line are
    /// computed (not FreeSurfer's: speed, relay 79 of track C).
    pub mesh: Option<Box<crate::trial::Mesh>>,
    /// An integration's numbering of the vertices for the gradient's averaging (as `mesh`).
    pub averager: Option<Box<crate::averages::Averager>>,
    /// The two stay from one integration to the next (the rounds of an epoch).
    pub keep_mesh: bool,
}

/// `mrisLogIntegrationParms(fp, mris, parms)` into `fp`: `tol=<%2.1e>, sigma=<%2.1f>,
/// host=<$HOST or unknown, %5.5s>, nav=<n_averages>, nbrs=<nsize>`, then `, l_<name>=<%2.3f>` for
/// each non-zero weight in FreeSurfer's order, a line end; the integration (`using binary search
/// line minimization`, `using quadratic fit line minimization`, the adaptive steps' six numbers,
/// or `mom=<%2.2f>, dt=<%2.2f>`); `desired rms height=<%2.3f>` (no line end) when positive; the
/// first log of the run then lists 23 more values, one per line, and an empty line.
pub fn log_integration_parms(
    g: &Globals,
    env: &Environment,
    fp: &mut dyn Write,
    mris: &Mris,
    p: &IntegrationParms,
    first: bool,
) {
    // `%5.5s` of `$HOST` (or `unknown`): its first 5 bytes, right-aligned in 5
    let host = env
        .get("HOST")
        .map_or_else(|| b"unknown".to_vec(), |h| h.as_encoded_bytes().to_vec());
    let host5 = String::from_utf8_lossy(&host[..host.len().min(5)]).into_owned();
    let tol = format_double("%2.1e", f64::from(p.tol as f32)).unwrap_or_default();
    let mut s = format!(
        "tol={tol}, sigma={}, host={host5:>5}, nav={}, nbrs={}",
        fmt_f(f64::from(p.sigma), 2, 1),
        p.n_averages,
        mris.nsize
    );
    let weights: &[(&str, f64)] = &[
        ("l_area", f64::from(p.l_area)),
        ("l_map", p.l_map),
        ("l_map2d", p.l_map2d),
        ("l_dura", f64::from(p.l_dura)),
        ("l_expandwrap", f64::from(p.l_expandwrap)),
        ("l_shrinkwrap", f64::from(p.l_shrinkwrap)),
        ("l_extern", f64::from(p.l_external)),
        ("l_parea", f64::from(p.l_parea)),
        ("l_nlarea", f64::from(p.l_nlarea)),
        ("l_nldist", f64::from(p.l_nldist)),
        ("l_angle", f64::from(p.l_angle)),
        ("l_repulse", f64::from(p.l_repulse)),
        ("l_repulse_ratio", f64::from(p.l_repulse_ratio)),
        ("l_surf_repulse", f64::from(p.l_surf_repulse)),
        ("l_corr", f64::from(p.l_corr)),
        ("l_spring", f64::from(p.l_spring)),
        ("l_spring_norm", f64::from(p.l_spring_norm)),
        ("l_tspring", f64::from(p.l_tspring)),
        ("l_nltspring", f64::from(p.l_nltspring)),
        ("l_histo", f64::from(p.l_histo)),
        ("l_nlspring", f64::from(p.l_nlspring)),
        ("l_nspring", f64::from(p.l_nspring)),
        ("l_dist", f64::from(p.l_dist)),
        ("l_intensity", f64::from(p.l_intensity)),
        ("l_location", f64::from(p.l_location)),
        ("l_grad", f64::from(p.l_grad)),
        ("l_sphere", f64::from(p.l_sphere)),
        ("l_expand", f64::from(p.l_expand)),
        ("l_curv", f64::from(p.l_curv)),
        ("l_convex", f64::from(p.l_convex)),
        ("l_boundary", f64::from(p.l_boundary)),
        ("l_neg", f64::from(p.l_neg)),
        ("l_tsmooth", f64::from(p.l_tsmooth)),
        ("l_thick_min", f64::from(p.l_thick_min)),
        ("l_thick_parallel", f64::from(p.l_thick_parallel)),
        ("l_ashburner_triangle", f64::from(p.l_ashburner_triangle)),
        ("l_thick_normal", f64::from(p.l_thick_normal)),
        ("l_thick_spring", f64::from(p.l_thick_spring)),
        ("l_targetpointset", f64::from(p.l_targetpointset)),
    ];
    for &(name, w) in weights {
        if !fzero(w) {
            s.push_str(&format!(", {name}={}", fmt_f(w, 2, 3)));
        }
    }
    s.push('\n');
    let f2 = |x: f64| fmt_f(f64::from(x as f32), 2, 2);
    match p.integration_type {
        INTEGRATE_LM_SEARCH => s.push_str("using binary search line minimization\n"),
        INTEGRATE_LINE_MINIMIZE => s.push_str("using quadratic fit line minimization\n"),
        INTEGRATE_ADAPTIVE => s.push_str(&format!(
            "mom={}, dt={}, base_dt={}, dt_inc={}, dt_dec={}, err_rat={}\n",
            f2(p.momentum),
            f2(p.dt),
            fmt_f(f64::from(p.base_dt as f32), 2, 3),
            f2(p.dt_increase),
            f2(p.dt_decrease),
            f2(p.error_ratio)
        )),
        _ => s.push_str(&format!("mom={}, dt={}\n", f2(p.momentum), f2(p.dt))),
    }
    if p.desired_rms_height > 0.0 {
        s.push_str(&format!(
            "desired rms height={}",
            fmt_f(p.desired_rms_height, 2, 3)
        ));
    }
    if first {
        let lf = |x: f64| format_double("%lf", x).unwrap_or_default();
        let gf = |x: f64| format_double("%g", x).unwrap_or_default();
        let ff = |x: f64| format_double("%f", x).unwrap_or_default();
        s.push_str(&format!("complete_dist_mat {}\n", p.complete_dist_mat));
        s.push_str(&format!("rms {}\n", gf(p.rms)));
        s.push_str(&format!("smooth_averages {}\n", p.smooth_averages));
        s.push_str(&format!("remove_neg {}\n", p.remove_neg));
        s.push_str(&format!("ico_order {}\n", p.ico_order));
        s.push_str(&format!("which_surface {}\n", p.which_surface));
        s.push_str(&format!(
            "target_radius {}\n",
            ff(f64::from(p.target_radius))
        ));
        s.push_str(&format!("nfields {}\n", p.nfields));
        s.push_str(&format!("scale {}\n", lf(p.scale)));
        s.push_str(&format!(
            "desired_rms_height {}\n",
            lf(p.desired_rms_height)
        ));
        s.push_str(&format!("momentum {}\n", lf(p.momentum)));
        s.push_str(&format!("nbhd_size {}\n", p.nbhd_size));
        s.push_str(&format!("max_nbrs {}\n", p.max_nbrs));
        s.push_str(&format!("niterations {}\n", p.niterations));
        s.push_str(&format!("nsurfaces {}\n", p.nsurfaces));
        s.push_str(&format!("SURFACES {SURFACES}\n"));
        s.push_str(&format!("flags {} ({:x})\n", p.flags, p.flags));
        s.push_str(&format!("use curv {}\n", p.flags & IP_USE_CURVATURE));
        s.push_str(&format!("no sulc {}\n", p.flags & IP_NO_SULC));
        s.push_str(&format!("no rigid align {}\n", p.flags & IP_NO_RIGID_ALIGN));
        s.push_str(&format!("mris->nsize {}\n", mris.nsize));
        s.push_str(&format!("mris->hemisphere {}\n", mris.hemisphere));
        s.push_str(&format!(
            "randomSeed {}\n",
            larmorx_freesurfer_core::random::get_random_seed(g)
        ));
        s.push('\n');
    }
    let _ = fp.write_all(s.as_bytes());
    let _ = fp.flush();
}
