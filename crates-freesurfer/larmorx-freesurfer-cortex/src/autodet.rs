// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The gray/white statistics that place the white and pial surfaces: `utils/mrisurf_mri.cpp`'s
//! `MRIScomputeClassModes` (6703-6861) and the class `AutoDetGWStats` (`include/mrisurf.h`
//! 2554-2612; `AutoDetectStats` 7833-7969, `Print` 7999-8043, `Write` 8048-8054), which
//! `mris_autodet_gwstats` runs and writes and `mris_place_surface` reads.
//!
//! The arithmetic keeps the C expressions' types: the class's limits and means are `float`, the
//! placement values `double`; an expression with a `double` constant (`2.0`, `1.0 *`, `MAX(.5,
//! ...)`, `max_scale_down * ...`) is computed in `double` and stored back as `float`
//! (`docs/findings/freesurfer-mris-autodet-gwstats.md`).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_22, FS_1600};
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_freesurfer_core::diag::diag_break;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_alloc, histo_clear_zero_bin, histo_compute_fwhm,
    histo_find_highest_peak_in_region,
};
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sub, sub64};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::classify::{MRI_NOT_WHITE, MRI_WHITE, mri_compute_class_statistics};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::sras::mris_surface_ras_to_voxel_cached;
use larmorx_freesurfer_surf::views::{PIAL_VERTICES, TMP_VERTICES, WHITE_VERTICES};
use larmorx_freesurfer_volume::arith::{Pair, mri_binarize, mri_val_range};
use larmorx_freesurfer_volume::coords::index_not_in_volume;
use larmorx_freesurfer_volume::labels::{WM_MIN_VAL, mri_clip_bright_wm};
use larmorx_freesurfer_volume::sample::sample_volume;

/// `printf`'s `%f`.
fn f6(v: f64) -> String {
    cfmt::f(v, 6)
}

/// `printf`'s `%2.1f`.
fn f21(v: f64) -> String {
    cfmt::pad(&cfmt::f(v, 1), 2)
}

/// `printf`'s `%g`.
fn g6(v: f64) -> String {
    cfmt::g(v, 6)
}

/// `MRIScomputeClassModes`' results (the standard deviations only where FreeSurfer's caller asks
/// for them; the modes always).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClassModes {
    pub white_mode: f32,
    pub gray_mode: f32,
    pub csf_mode: f32,
    pub white_std: f32,
    pub gray_std: f32,
    pub csf_std: f32,
}

/// A histogram of `nbins` bins of width 1 from `min_val` (`HISTOalloc`, then the bins' values
/// `min_val + b` in `float`, `min`, `max`, `bin_size` 1).
fn class_histogram(
    g: &mut Globals,
    err: &mut dyn Write,
    nbins: i32,
    min_val: f32,
    max_val: f32,
) -> Result<Histogram, Fatal> {
    let mut h = histo_alloc(g, err, nbins)?;
    for b in 0..nbins {
        h.bins[b as usize] = add(min_val, b as f32);
    }
    h.min = min_val;
    h.max = max_val;
    h.bin_size = 1.0;
    Ok(h)
}

/// `h->counts[bin]++`. FS-1600: a bin outside the histogram (a sample below the volume's
/// minimum as `MRIvalRange` gives it, which is at most 10000: a volume whose voxels are all above
/// 10000 has its white matter clipped to 110 by `MRIclipBrightWM`; or a NaN sample, whose bin is
/// `INT_MIN` in `reproduce`) is written outside the histogram's memory by FreeSurfer; larmorx
/// leaves the sample out, in both modes, noted.
fn count(g: &mut Globals, h: &mut Histogram, bin: i32, what: &str) {
    if bin < 0 || bin >= h.nbins {
        diag_break();
        g.notices.add(
            &FS_1600,
            format!(
                "MRIScomputeClassModes: a {what} sample in bin {bin} of a histogram of {} bins (FreeSurfer writes outside the histogram; the sample is left out)",
                h.nbins
            ),
        );
        return;
    }
    h.counts[bin as usize] += 1.0;
}

/// `h->bins[peak]` where `peak` may be -1 (`HISTOfindHighestPeakInRegion` found no count above
/// 0): FS-22, 0.
fn peak_value(g: &mut Globals, h: &Histogram, peak: i32) -> f32 {
    if peak >= 0
        && let Some(&v) = h.bins.get(peak as usize)
    {
        return v;
    }
    g.notices.add(
        &FS_22,
        format!("MRIScomputeClassModes: bin {peak} read outside the histogram's arrays (0 used)"),
    );
    0.0
}

/// The sample of `mri` at the surface point (`MRISsurfaceRASToVoxelCached`, `MRIsampleVolume`)
/// and its bin, `nint(val - min_val)` in `double`.
#[allow(clippy::too_many_arguments)]
fn sample_bin(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    mri: &Mri,
    p: [f64; 3],
    min_val: f32,
    check_inside: bool,
) -> Result<Option<i32>, Fatal> {
    let [xw, yw, zw] = mris_surface_ras_to_voxel_cached(g, sg, io, mris, mri, p[0], p[1], p[2])?;
    if check_inside && index_not_in_volume(mri, xw, yw, zw) != 0 {
        return Ok(None);
    }
    let mut val = 0.0f64;
    sample_volume(g, io.err, mri, xw, yw, zw, &mut val);
    Ok(Some(nint(g, sub64(val, f64::from(min_val)))))
}

/// The point `d` millimetres along the vertex's normal from its position (`v->x + d * v->nx` in
/// `double`; GCC folds `1.0 * n` to `n`).
fn along(x: f32, n: f32, d: f64) -> f64 {
    if d == 1.0 {
        add64(f64::from(x), f64::from(n))
    } else if d == -1.0 {
        sub64(f64::from(x), f64::from(n))
    } else {
        add64(f64::from(x), mul64(d, f64::from(n)))
    }
}

/// `MRIScomputeClassModes(mris, mri, &white_mode, &gray_mode, pcsf_mode, ...)`: the volume's
/// range (`MRIvalRange`), `nbins = ceil(max - min) + 1` (in `float`), the line
/// `MRIScomputeClassModes(): min=<min> max=<max> nbins=<n>`; three histograms of bins of 1 from
/// the minimum; the current positions saved (`TMP_VERTICES`), the white ones restored and the
/// metric properties computed; for each vertex not ripped the volume sampled 1 mm inside along
/// the normal (white) and 1 mm outside (gray); with `csf` the pial positions restored, the
/// properties computed, and the samples 0.5 mm inside (gray) and outside (CSF) of each vertex
/// that fall inside the volume (`MRIindexNotInVolume`); each histogram's zero bin cleared, its
/// highest peak's value the mode and its full width at half maximum over 2.3 the deviation;
/// `intensity peaks found at WM=<w>+-<s>,    GM=<g>+-<s>` (with CSF `...,   GM=...,  CSF=...`);
/// the saved positions restored and the properties computed again.
pub fn compute_class_modes(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    mri: &Mri,
    csf: bool,
) -> Result<ClassModes, Fatal> {
    const WM_SAMPLE_DIST: f64 = 1.0;
    let (_, min_val, max_val) = mri_val_range(g, io.err, mri)?;
    // `ceil(float)` is C++'s float overload; `+ 1` in float; the conversion to `int` truncates
    let nbins = float_to_int(
        g,
        f64::from(add(sub(max_val, min_val).ceil(), 1.0)),
        "MRIScomputeClassModes",
    );
    let _ = writeln!(
        io.out,
        "MRIScomputeClassModes(): min={} max={} nbins={nbins}",
        g6(f64::from(min_val)),
        g6(f64::from(max_val))
    );
    let mut h_white = class_histogram(g, io.err, nbins, min_val, max_val)?;
    let mut h_csf = class_histogram(g, io.err, nbins, min_val, max_val)?;
    let mut h_gray = class_histogram(g, io.err, nbins, min_val, max_val)?;

    save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    restore_vertex_positions(g, io, mris, WHITE_VERTICES)?;
    compute_metric_properties(g, sg, io, mris)?;
    let nverts = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..nverts {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        if vno as i32 == g.gdiag_no {
            diag_break();
        }
        let (x, y, z, nx, ny, nz) = (v.x, v.y, v.z, v.nx, v.ny, v.nz);
        let d = WM_SAMPLE_DIST;
        let p = [along(x, nx, -d), along(y, ny, -d), along(z, nz, -d)];
        if let Some(bin) = sample_bin(g, sg, io, mris, mri, p, min_val, false)? {
            count(g, &mut h_white, bin, "white");
        }
        let p = [along(x, nx, 1.0), along(y, ny, 1.0), along(z, nz, 1.0)];
        if let Some(bin) = sample_bin(g, sg, io, mris, mri, p, min_val, false)? {
            count(g, &mut h_gray, bin, "gray");
        }
    }

    let mut modes = ClassModes::default();
    if csf {
        restore_vertex_positions(g, io, mris, PIAL_VERTICES)?;
        compute_metric_properties(g, sg, io, mris)?;
        for vno in 0..nverts {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            if vno as i32 == g.gdiag_no {
                diag_break();
            }
            let (x, y, z, nx, ny, nz) = (v.x, v.y, v.z, v.nx, v.ny, v.nz);
            let p = [along(x, nx, -0.5), along(y, ny, -0.5), along(z, nz, -0.5)];
            if let Some(bin) = sample_bin(g, sg, io, mris, mri, p, min_val, true)? {
                count(g, &mut h_gray, bin, "gray");
            }
            let p = [along(x, nx, 0.5), along(y, ny, 0.5), along(z, nz, 0.5)];
            if let Some(bin) = sample_bin(g, sg, io, mris, mri, p, min_val, true)? {
                count(g, &mut h_csf, bin, "csf");
            }
        }
        histo_clear_zero_bin(g, &mut h_csf);
        let csf_peak = histo_find_highest_peak_in_region(&h_csf, 0, h_csf.nbins);
        modes.csf_mode = peak_value(g, &h_csf, csf_peak);
        // `HISTOcomputeFWHM(...) / 2.3`: the float divided in double, stored as float
        modes.csf_std = div64(f64::from(histo_compute_fwhm(g, &h_csf, csf_peak)), 2.3) as f32;
    }

    histo_clear_zero_bin(g, &mut h_white);
    histo_clear_zero_bin(g, &mut h_gray);
    let white_peak = histo_find_highest_peak_in_region(&h_white, 0, h_white.nbins);
    let gray_peak = histo_find_highest_peak_in_region(&h_gray, 0, h_gray.nbins);
    modes.white_mode = peak_value(g, &h_white, white_peak);
    modes.gray_mode = peak_value(g, &h_gray, gray_peak);
    modes.white_std = div64(f64::from(histo_compute_fwhm(g, &h_white, white_peak)), 2.3) as f32;
    modes.gray_std = div64(f64::from(histo_compute_fwhm(g, &h_gray, gray_peak)), 2.3) as f32;
    let wm = nint(g, f64::from(modes.white_mode));
    let gm = nint(g, f64::from(modes.gray_mode));
    if csf {
        let cm = nint(g, f64::from(modes.csf_mode));
        let _ = writeln!(
            io.out,
            "intensity peaks found at WM={wm}+-{},   GM={gm}+-{},  CSF={cm}+-{}",
            f21(f64::from(modes.white_std)),
            f21(f64::from(modes.gray_std)),
            f21(f64::from(modes.csf_std))
        );
    } else {
        let _ = writeln!(
            io.out,
            "intensity peaks found at WM={wm}+-{},    GM={gm}+-{}",
            f21(f64::from(modes.white_std)),
            f21(f64::from(modes.gray_std))
        );
    }
    drop((h_white, h_csf, h_gray));

    restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    compute_metric_properties(g, sg, io, mris)?;
    Ok(modes)
}

/// `class AutoDetGWStats` (`include/mrisurf.h` 2554-2612): its members and their initial values.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoDetGwStats {
    pub hemicode: i32,
    pub use_mode: i32,
    pub variablesigma: f32,
    pub std_scale: f64,
    pub ad_white_matter_mean: f32,
    pub max_white_const: f32,
    pub max_border_white_const: f32,
    pub min_border_white_const: f32,
    pub min_gray_at_white_border_const: f32,
    pub max_gray_const: f32,
    pub mid_gray: f32,
    pub min_gray_at_csf_border_const: f32,
    pub max_gray_at_csf_border_const: f32,
    pub min_csf_const: f32,
    pub ad_max_csf: f32,
    pub white_mean: f32,
    pub white_std: f32,
    pub gray_mean: f32,
    pub gray_std: f32,
    pub white_mode: f32,
    pub gray_mode: f32,
    pub lh_white_mode: f32,
    pub lh_gray_mode: f32,
    pub rh_white_mode: f32,
    pub rh_gray_mode: f32,
    pub max_border_white: f32,
    pub min_border_white: f32,
    pub min_gray_at_white_border: f32,
    pub max_gray: f32,
    pub max_gray_at_csf_border: f32,
    pub min_gray_at_csf_border: f32,
    pub min_csf: f32,
    pub max_csf: f32,
    pub max_gray_scale: f64,
    pub max_scale_down: f64,
    pub white_inside_hi: f64,
    pub white_border_hi: f64,
    pub white_border_low: f64,
    pub white_border_low_factor: f64,
    pub white_outside_low: f64,
    pub white_outside_hi: f64,
    pub pial_inside_hi: f64,
    pub pial_border_hi: f64,
    pub pial_border_low: f64,
    pub pial_outside_low: f64,
    pub pial_outside_hi: f64,
    pub max_border_white_set: bool,
    pub min_border_white_set: bool,
    pub min_gray_at_white_border_set: bool,
    pub max_gray_set: bool,
    pub max_gray_at_csf_border_set: bool,
    pub min_gray_at_csf_border_set: bool,
    pub min_csf_set: bool,
    pub max_csf_set: bool,
}

impl Default for AutoDetGwStats {
    /// The members' initial values; those FreeSurfer leaves without one (the means, deviations,
    /// modes, `MID_GRAY` and the placement values of a global object) are 0, as a global's are.
    fn default() -> Self {
        AutoDetGwStats {
            hemicode: 0,
            use_mode: 1,
            variablesigma: 3.0,
            std_scale: 1.0,
            ad_white_matter_mean: 110.0,
            max_white_const: 120.0,
            max_border_white_const: 105.0,
            min_border_white_const: 85.0,
            min_gray_at_white_border_const: 70.0,
            max_gray_const: 95.0,
            mid_gray: 0.0,
            min_gray_at_csf_border_const: 40.0,
            max_gray_at_csf_border_const: 75.0,
            min_csf_const: 10.0,
            ad_max_csf: 40.0,
            white_mean: 0.0,
            white_std: 0.0,
            gray_mean: 0.0,
            gray_std: 0.0,
            white_mode: 0.0,
            gray_mode: 0.0,
            lh_white_mode: 0.0,
            lh_gray_mode: 0.0,
            rh_white_mode: 0.0,
            rh_gray_mode: 0.0,
            max_border_white: 105.0,
            min_border_white: 85.0,
            min_gray_at_white_border: 70.0,
            max_gray: 95.0,
            max_gray_at_csf_border: 75.0,
            min_gray_at_csf_border: 40.0,
            min_csf: 10.0,
            max_csf: 40.0,
            max_gray_scale: 0.0,
            max_scale_down: 0.2,
            white_inside_hi: 0.0,
            white_border_hi: 0.0,
            white_border_low: 0.0,
            white_border_low_factor: 1.0,
            white_outside_low: 0.0,
            white_outside_hi: 0.0,
            pial_inside_hi: 0.0,
            pial_border_hi: 0.0,
            pial_border_low: 0.0,
            pial_outside_low: 0.0,
            pial_outside_hi: 0.0,
            max_border_white_set: false,
            min_border_white_set: false,
            min_gray_at_white_border_set: false,
            max_gray_set: false,
            max_gray_at_csf_border_set: false,
            min_gray_at_csf_border_set: false,
            min_csf_set: false,
            max_csf_set: false,
        }
    }
}

/// The surfaces `AutoDetectStats` samples: one (`mrisAD`), or the left and right ones.
pub enum AdSurfaces<'a> {
    One(&'a mut Mris),
    Hemis(Option<&'a mut Mris>, Option<&'a mut Mris>),
}

/// `nint(max_scale_down * c)` as the `float` FreeSurfer stores.
fn floor_value(g: &mut Globals, scale: f64, c: f32) -> f32 {
    nint(g, mul64(scale, f64::from(c))) as f32
}

impl AutoDetGwStats {
    /// `AutoDetGWStats::AutoDetectStats()`: `Auto detecting stats`; the T1 volume's bright white
    /// matter clipped (`MRIclipBrightWM`); the white-matter volume binarized at `WM_MIN_VAL` (5)
    /// to 1 and 255; the class statistics between 30 and the white-matter mean (110,
    /// `MRIcomputeClassStatistics`); the modes from the surfaces (`MRIScomputeClassModes`; both
    /// hemispheres' averaged, `hemicode` 3); the limits from the modes and deviations unless set,
    /// raised to `nint(max_scale_down * <default>)` (`max_csf` to `max_scale_down * <default>`)
    /// when below it; the placement values of the white and pial surfaces; each step's lines on
    /// standard output. Returns 0.
    pub fn auto_detect_stats(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        t1: &mut Mri,
        wm: &Mri,
        surfaces: AdSurfaces,
    ) -> Result<i32, Fatal> {
        let _ = writeln!(io.out, "Auto detecting stats");
        mri_clip_bright_wm(g, io.out, io.err, t1, wm)?;
        let _ = writeln!(io.out, "Binarizing thresholding at {WM_MIN_VAL}");
        let tmp = match mri_binarize(
            g,
            io.out,
            io.err,
            Pair::New(wm),
            WM_MIN_VAL as f32,
            MRI_NOT_WHITE as f32,
            MRI_WHITE as f32,
        )? {
            Ret::New(m) => m,
            _ => unreachable!("MRIbinarize with no destination makes one"),
        };
        let _ = writeln!(
            io.out,
            "computing class statistics... low=30, hi={}",
            f6(f64::from(self.ad_white_matter_mean))
        );
        let cs = mri_compute_class_statistics(
            g,
            io.out,
            io.err,
            t1,
            &tmp,
            30.0,
            self.ad_white_matter_mean,
        )?;
        self.white_mean = cs.mean_wm;
        self.white_std = cs.sigma_wm;
        self.gray_mean = cs.mean_gm;
        self.gray_std = cs.sigma_gm;
        let _ = writeln!(
            io.out,
            "white_mean = {} +/- {}, gray_mean = {} +/- {}",
            g6(f64::from(self.white_mean)),
            g6(f64::from(self.white_std)),
            g6(f64::from(self.gray_mean)),
            g6(f64::from(self.gray_std))
        );

        if self.use_mode != 0 {
            let _ = writeln!(
                io.out,
                "using class modes intead of means, discounting robust sigmas...."
            );
            match surfaces {
                AdSurfaces::One(mris) => {
                    save_vertex_positions(g, io, mris, WHITE_VERTICES)?;
                    let m = compute_class_modes(g, sg, io, mris, t1, false)?;
                    self.white_mode = m.white_mode;
                    self.gray_mode = m.gray_mode;
                }
                AdSurfaces::Hemis(lh, rh) => {
                    let both = lh.is_some() && rh.is_some();
                    if let Some(mris) = lh {
                        save_vertex_positions(g, io, mris, WHITE_VERTICES)?;
                        let m = compute_class_modes(g, sg, io, mris, t1, false)?;
                        self.lh_white_mode = m.white_mode;
                        self.lh_gray_mode = m.gray_mode;
                        let _ = writeln!(
                            io.out,
                            "lh_white_mode = {}, lh_gray_mode = {}",
                            g6(f64::from(self.lh_white_mode)),
                            g6(f64::from(self.lh_gray_mode))
                        );
                        self.white_mode = self.lh_white_mode;
                        self.gray_mode = self.lh_gray_mode;
                    }
                    if let Some(mris) = rh {
                        save_vertex_positions(g, io, mris, WHITE_VERTICES)?;
                        let m = compute_class_modes(g, sg, io, mris, t1, false)?;
                        self.rh_white_mode = m.white_mode;
                        self.rh_gray_mode = m.gray_mode;
                        let _ = writeln!(
                            io.out,
                            "rh_white_mode = {}, rh_gray_mode = {}",
                            g6(f64::from(self.rh_white_mode)),
                            g6(f64::from(self.rh_gray_mode))
                        );
                        self.white_mode = self.rh_white_mode;
                        self.gray_mode = self.rh_gray_mode;
                    }
                    if both {
                        // `(lh + rh) / 2.0`: the float sum halved in double
                        self.white_mode =
                            div64(f64::from(add(self.lh_white_mode, self.rh_white_mode)), 2.0)
                                as f32;
                        self.gray_mode =
                            div64(f64::from(add(self.lh_gray_mode, self.rh_gray_mode)), 2.0) as f32;
                        self.hemicode = 3;
                    }
                }
            }
        }
        let _ = writeln!(
            io.out,
            "white_mode = {}, gray_mode = {}",
            g6(f64::from(self.white_mode)),
            g6(f64::from(self.gray_mode))
        );
        self.white_mean = self.white_mode;
        self.gray_mean = self.gray_mode;
        let _ = writeln!(io.out, "std_scale = {}", g6(self.std_scale));

        self.white_std = div64(f64::from(self.white_std), self.std_scale) as f32;
        self.gray_std = div64(f64::from(self.gray_std), self.std_scale) as f32;

        if !self.min_gray_at_white_border_set {
            self.min_gray_at_white_border = sub(self.gray_mean, self.gray_std);
        }
        if !self.max_border_white_set {
            self.max_border_white = add(self.white_mean, self.white_std);
        }
        if !self.max_csf_set {
            // `gray_mean - MAX(.5, (variablesigma - 1.0)) * gray_std` in double
            let s = sub64(f64::from(self.variablesigma), 1.0);
            let s = if 0.5 > s { 0.5 } else { s };
            self.max_csf = sub64(
                f64::from(self.gray_mean),
                mul64(s, f64::from(self.gray_std)),
            ) as f32;
        }
        if !self.min_border_white_set {
            self.min_border_white = self.gray_mean;
        }

        let _ = writeln!(
            io.out,
            "Applying sanity checks, max_scale_down = {}",
            g6(self.max_scale_down)
        );
        let sd = self.max_scale_down;
        let below = |v: f32, c: f32| f64::from(v) < mul64(sd, f64::from(c));
        if below(
            self.min_gray_at_white_border,
            self.min_gray_at_white_border_const,
        ) {
            self.min_gray_at_white_border = floor_value(g, sd, self.min_gray_at_white_border_const);
        }
        if below(self.max_border_white, self.max_border_white_const) {
            self.max_border_white = floor_value(g, sd, self.max_border_white_const);
        }
        if below(self.min_border_white, self.min_border_white_const) {
            self.min_border_white = floor_value(g, sd, self.min_border_white_const);
        }
        if below(self.max_csf, self.ad_max_csf) {
            self.max_csf = mul64(sd, f64::from(self.ad_max_csf)) as f32;
        }

        let line = |name: &str, v: f32, was: f32| {
            format!(
                "setting {name} to {} (was {})\n",
                f21(f64::from(v)),
                f6(f64::from(was))
            )
        };
        let mut text = String::new();
        text += &line(
            "MIN_GRAY_AT_WHITE_BORDER",
            self.min_gray_at_white_border,
            self.min_gray_at_white_border_const,
        );
        text += &line(
            "MAX_BORDER_WHITE",
            self.max_border_white,
            self.max_border_white_const,
        );
        text += &line(
            "MIN_BORDER_WHITE",
            self.min_border_white,
            self.min_border_white_const,
        );
        text += &line("MAX_CSF", self.max_csf, self.ad_max_csf);
        let _ = io.out.write_all(text.as_bytes());

        if !self.max_gray_set {
            self.max_gray = sub(self.white_mean, self.white_std);
        }
        if !self.max_gray_at_csf_border_set {
            // `gray_mean - 1.0 * gray_std` in double
            self.max_gray_at_csf_border =
                sub64(f64::from(self.gray_mean), f64::from(self.gray_std)) as f32;
        }
        if !self.min_gray_at_csf_border_set {
            self.min_gray_at_csf_border =
                sub(self.gray_mean, mul(self.variablesigma, self.gray_std));
        }
        if below(self.max_gray, self.max_gray_const) {
            self.max_gray = floor_value(g, sd, self.max_gray_const);
        }
        if below(
            self.max_gray_at_csf_border,
            self.max_gray_at_csf_border_const,
        ) {
            self.max_gray_at_csf_border = floor_value(g, sd, self.max_gray_at_csf_border_const);
        }
        if below(
            self.min_gray_at_csf_border,
            self.min_gray_at_csf_border_const,
        ) {
            self.min_gray_at_csf_border = floor_value(g, sd, self.min_gray_at_csf_border_const);
        }
        let mut text = String::new();
        text += &line("MAX_GRAY", self.max_gray, self.max_gray_const);
        text += &line(
            "MAX_GRAY_AT_CSF_BORDER",
            self.max_gray_at_csf_border,
            self.max_gray_at_csf_border_const,
        );
        text += &line(
            "MIN_GRAY_AT_CSF_BORDER",
            self.min_gray_at_csf_border,
            self.min_gray_at_csf_border_const,
        );
        let _ = io.out.write_all(text.as_bytes());
        drop(tmp);

        // `(max_gray + min_gray_at_csf_border) / 2.0`
        self.mid_gray = div64(
            f64::from(add(self.max_gray, self.min_gray_at_csf_border)),
            2.0,
        ) as f32;

        let _ = writeln!(io.out, "When placing the white surface");
        self.white_inside_hi = f64::from(self.max_white_const);
        self.white_border_hi = f64::from(self.max_border_white);
        self.white_border_low = f64::from(self.min_border_white);
        self.white_outside_low = f64::from(self.min_gray_at_white_border);
        self.white_outside_hi = div64(
            add64(
                f64::from(self.max_border_white),
                mul64(self.max_gray_scale, f64::from(self.max_gray)),
            ),
            add64(self.max_gray_scale, 1.0),
        );
        let mut text = String::new();
        for (name, v) in [
            ("white_border_hi  ", self.white_border_hi),
            ("white_border_low ", self.white_border_low),
            ("white_outside_low", self.white_outside_low),
            ("white_inside_hi  ", self.white_inside_hi),
            ("white_outside_hi ", self.white_outside_hi),
        ] {
            text += &format!("  {name} = {};\n", g6(v));
        }
        let _ = io.out.write_all(text.as_bytes());

        let _ = writeln!(io.out, "When placing the pial surface");
        self.pial_inside_hi = f64::from(self.max_gray);
        self.pial_border_hi = f64::from(self.max_gray_at_csf_border);
        self.pial_border_low = f64::from(self.min_gray_at_csf_border);
        self.pial_outside_low = f64::from(self.min_csf);
        // `(max_csf + max_gray_at_csf_border) / 2`: in float
        self.pial_outside_hi = f64::from(div(add(self.max_csf, self.max_gray_at_csf_border), 2.0));
        let mut text = String::new();
        for (name, v) in [
            ("pial_border_hi  ", self.pial_border_hi),
            ("pial_border_low ", self.pial_border_low),
            ("pial_outside_low", self.pial_outside_low),
            ("pial_inside_hi  ", self.pial_inside_hi),
            ("pial_outside_hi ", self.pial_outside_hi),
        ] {
            text += &format!("  {name} = {};\n", g6(v));
        }
        let _ = io.out.write_all(text.as_bytes());
        Ok(0)
    }

    /// `AutoDetGWStats::Print(fp)`: the statistics as `mris_place_surface` reads them back, one
    /// name and value per line (`%d`, `%lf` and `%f`: six decimals).
    pub fn print(&self) -> String {
        let mut s = String::new();
        let mut l = |name: &str, v: String| {
            s.push_str(name);
            s.push_str(&v);
            s.push('\n');
        };
        let f = |v: f32| f6(f64::from(v));
        l("hemicode           ", self.hemicode.to_string());
        l("white_border_hi    ", f6(self.white_border_hi));
        l("white_border_low   ", f6(self.white_border_low));
        l("white_outside_low  ", f6(self.white_outside_low));
        l("white_inside_hi    ", f6(self.white_inside_hi));
        l("white_outside_hi   ", f6(self.white_outside_hi));
        l("pial_border_hi    ", f6(self.pial_border_hi));
        l("pial_border_low   ", f6(self.pial_border_low));
        l("pial_outside_low  ", f6(self.pial_outside_low));
        l("pial_inside_hi    ", f6(self.pial_inside_hi));
        l("pial_outside_hi   ", f6(self.pial_outside_hi));
        l("use_mode ", self.use_mode.to_string());
        l("variablesigma ", f(self.variablesigma));
        l("std_scale ", f6(self.std_scale));
        l("adWHITE_MATTER_MEAN ", f(self.ad_white_matter_mean));
        l("MAX_WHITE ", f(self.max_white_const));
        l("MIN_BORDER_WHITE ", f(self.min_border_white_const));
        l("MAX_BORDER_WHITE ", f(self.max_border_white_const));
        l("MAX_GRAY ", f(self.max_gray_const));
        l("MID_GRAY ", f(self.mid_gray));
        l(
            "MIN_GRAY_AT_CSF_BORDER ",
            f(self.min_gray_at_csf_border_const),
        );
        l(
            "MAX_GRAY_AT_CSF_BORDER ",
            f(self.max_gray_at_csf_border_const),
        );
        l("MIN_CSF ", f(self.min_csf_const));
        l("adMAX_CSF ", f(self.ad_max_csf));
        l("white_mean ", f(self.white_mean));
        l("white_mode ", f(self.white_mode));
        l("white_std ", f(self.white_std));
        l("gray_mean ", f(self.gray_mean));
        l("gray_mode ", f(self.gray_mode));
        l("gray_std ", f(self.gray_std));
        l("min_border_white ", f(self.min_border_white));
        l("max_border_white ", f(self.max_border_white));
        l(
            "min_gray_at_white_border ",
            f(self.min_gray_at_white_border),
        );
        l("max_gray ", f(self.max_gray));
        l("min_gray_at_csf_border ", f(self.min_gray_at_csf_border));
        l("max_gray_at_csf_border ", f(self.max_gray_at_csf_border));
        l("min_csf ", f(self.min_csf));
        l("max_csf ", f(self.max_csf));
        l("max_gray_scale ", f6(self.max_gray_scale));
        l("max_scale_down ", f6(self.max_scale_down));
        s
    }
}
