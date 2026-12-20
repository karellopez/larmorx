// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `GCA_MORPH_PARMS` (`include/gcamorph.h` 193-277; track A's relay 64): the registration's
//! parameters, the scalar fields (the volumes and tables it points to are added with the code that
//! reads them).

/// `GCAM_INTEGRATE_OPTIMAL`, `GCAM_INTEGRATE_FIXED`, `GCAM_INTEGRATE_BOTH` (`include/gcamorph.h`).
pub const GCAM_INTEGRATE_OPTIMAL: i32 = 0;
pub const GCAM_INTEGRATE_FIXED: i32 = 1;
pub const GCAM_INTEGRATE_BOTH: i32 = 2;

/// `GCA_MORPH_PARMS`'s scalar fields; [`Default`] gives a zeroed structure (a static's), as C.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GcamParms {
    pub write_iterations: i32,
    pub dt: f64,
    pub orig_dt: f64,
    pub momentum: f32,
    pub niterations: i32,
    pub base_name: String,
    pub l_log_likelihood: f64,
    pub l_likelihood: f64,
    pub l_area: f64,
    pub l_jacobian: f64,
    pub l_smoothness: f64,
    pub l_lsmoothness: f64,
    pub l_distance: f64,
    pub l_expansion: f64,
    pub l_elastic: f64,
    pub l_label: f64,
    pub l_binary: f64,
    pub l_map: f64,
    pub l_area_intensity: f64,
    pub l_spring: f64,
    pub l_area_smoothness: f64,
    pub l_dtrans: f64,
    pub l_multiscale: f64,
    pub l_subcortical: f64,
    pub tol: f64,
    pub levels: i32,
    pub start_t: i32,
    pub max_grad: f32,
    pub exp_k: f64,
    pub sigma: f64,
    pub navgs: i32,
    pub label_dist: f64,
    pub noneg: i32,
    pub ratio_thresh: f64,
    pub integration_type: i32,
    pub nsmall: i32,
    pub relabel: i32,
    pub relabel_avgs: i32,
    pub reset_avgs: i32,
    pub start_rms: f64,
    pub end_rms: f64,
    pub regrid: i32,
    pub uncompress: i32,
    pub diag_morph_from_atlas: i32,
    pub diag_mode_filter: i32,
    pub diag_volume: i32,
    pub npasses: i32,
    pub constrain_jacobian: i32,
    pub diag_write_snapshots: i32,
    pub scale_smoothness: i32,
    pub target_label: i32,
    pub min_avgs: i32,
    pub diag_sample_type: i32,
    pub ndtrans: i32,
    pub last_sse: f64,
    pub min_sigma: f64,
    pub lame_mu: f64,
    pub lame_lambda: f64,
    pub enable_zero_passes: i32,
    /// `mri_twm` (`mri_ca_register -twm`, relay 74): the temporal white matter control points'
    /// volume the label term reads, with what writing its morphed copy needs.
    pub twm: Option<TwmVolume>,
    /// The snapshots' folder and image-view writer (`mri_ca_register -W`, relay 75; FreeSurfer's
    /// `write_snapshot` writes into the working folder and calls `MRIwriteImageViews` directly).
    pub diag: Option<crate::gcam_snapshot::DiagWrite>,
}

/// The `-twm` volume (`parms.mri_twm`, bytes: 1 at each control point) and the run's folder and
/// environment its morphed copy `twm.morphed.mgz` is written with (relay 74). Copies of the
/// parameters share the volume; two are equal when they share it.
#[derive(Clone, Debug)]
pub struct TwmVolume {
    pub mri: std::sync::Arc<larmorx_freesurfer_mri::mri::Mri>,
    pub dir: Option<std::path::PathBuf>,
    pub env: larmorx_freesurfer_core::run::Environment,
}

impl PartialEq for TwmVolume {
    fn eq(&self, o: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.mri, &o.mri) && self.dir == o.dir && self.env == o.env
    }
}
