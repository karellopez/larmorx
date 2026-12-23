// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The target intensities of the surface placement (`utils/mrisurf_mri.cpp` 1576-2582,
//! `utils/mrisurf_metricProperties.cpp` 5206-5236 and 13652-13720; queue items 3.5-08 and 3.5-09,
//! relay 78 of track D): `MRIScomputeBorderValues` (`MRIScomputeBorderValues_new`, the one it
//! runs), the class `CBV_OPTIONS`, `MRISfindExpansionRegions` and `mrisRmsValError`.
//!
//! FreeSurfer runs the border values' loop on OpenMP's threads and so does the port, one answer
//! for any count: a vertex's search reads the surface and the volumes and stores into its own
//! vertex only. The printed means are sums FreeSurfer takes in a thread-dependent order; the port
//! takes them in vertex order.
//!
//! Speed (the same numbers): the directional derivative is fs.volume's [`LineDerivative`], which
//! makes a scale's weights once and reads a volume of bytes straight; the values at a step's
//! points are kept for the next step, whose points they mostly are bit for bit ([`Memo`]); a
//! volume that is not of bytes is not copied (FreeSurfer's copy equals it).
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mris-place-surface.md`): FS-1551 (more than 1,000 samples along a
//! normal), FS-1552 (the first-peak search reads one sample past the last).

use std::cell::{Cell, RefCell};
use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1551, FS_1552};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, diag_break};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{mul_rows4, rows4x4};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::{get_vm_peak, nint};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::discrete::clear_marks;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::props11::vertex_to_voxel;
use larmorx_freesurfer_surf::ripmidline::{GRAY_CSF, GRAY_WHITE};
use larmorx_freesurfer_surf::sras::{mris_load_ras2voxel_map, mris_make_ras2voxel_map};
use larmorx_freesurfer_volume::arith::{Pair, mri_clone, mri_replace_values};
use larmorx_freesurfer_volume::cma::{is_lh_class, is_rh_class};
use larmorx_freesurfer_volume::coords::index_not_in_volume;
use larmorx_freesurfer_volume::deriv::sample_volume_derivative_scale;
use larmorx_freesurfer_volume::linederiv::LineDerivative;
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume};

/// `STEP_SIZE` (`utils/mrisurf_mri.cpp`): the step of the search along the normal, in mm.
const STEP_SIZE: f64 = 0.1;
/// `MAX_SAMPLES`: the samples FreeSurfer's arrays hold.
const MAX_SAMPLES: usize = 1000;
/// `LEFT_HEMISPHERE`, `RIGHT_HEMISPHERE` (`include/mrisurf_aaa.h`).
const LEFT_HEMISPHERE: i32 = 0;
const RIGHT_HEMISPHERE: i32 = 1;

fn g6(v: f64) -> String {
    cfmt::g(v, 6)
}

/// `printf`'s `%<width>.<prec>f`.
fn wf(v: f64, width: usize, prec: usize) -> String {
    cfmt::pad(&cfmt::f(v, prec), width)
}

/// The global options of the border values: the class `CBV_OPTIONS` and the variables
/// `CBVfindFirstPeakD1` and `CBVfindFirstPeakD2`.
#[derive(Debug, Default)]
pub struct CbvOptions {
    pub find_first_peak_d1: bool,
    pub find_first_peak_d2: bool,
    pub alt_border_low_label_file: Option<String>,
    pub alt_border_low_factor: f64,
    pub alt_border_low: f64,
    /// `AltBorderLowMask` (1 at the label's vertices), made with `LocalMaxFound` by
    /// [`CbvOptions::alloc`].
    pub alt_border_low_mask: Option<Vec<i32>>,
    /// `sample_mri` of the last call as one thread leaves it (`reproduce` with the second-difference
    /// search, FS-1552: the next call starts with it).
    pub samples_left: Vec<f32>,
    /// `LocalMaxFound`: 1 where the target is a local maximum of the gradient.
    pub local_max_found: Option<Vec<i32>>,
}

impl CbvOptions {
    /// `CBV_OPTIONS::Alloc()`: the two maps of zeros, announced.
    pub fn alloc(&mut self, out: &mut dyn Write, mris: &Mris) {
        let _ = writeln!(out, "CBVO Creating mask {}", mris.nvertices);
        let n = usize::try_from(mris.nvertices).unwrap_or(0);
        self.alt_border_low_mask = Some(vec![0; n]);
        self.local_max_found = Some(vec![0; n]);
    }
}

/// `MRIScomputeBorderValues`' arguments after the surface and the volumes.
#[derive(Clone, Copy, Debug)]
pub struct BorderArgs {
    pub inside_hi: f64,
    pub border_hi: f64,
    pub border_low: f64,
    pub outside_low: f64,
    pub outside_hi: f64,
    pub sigma: f64,
    pub max_thickness: f32,
    pub which: i32,
    pub thresh: f64,
    pub flags: i32,
    pub vno_start: i32,
    pub vno_stop: i32,
    pub verbose: bool,
}

/// How the search reads the volumes: straight ([`Fast`]) or through the general functions with
/// the program's state ([`General`]).
trait Sampling {
    /// `MRIsampleVolume(mri_brain, x, y, z, &val)`.
    fn brain(&self, p: [f64; 3]) -> f64;
    /// `MRIsampleVolume(mri_mask, x, y, z, &val)`; `None` without a mask.
    fn mask(&self, p: [f64; 3]) -> Option<f64>;
    /// `MRIsampleVolumeDerivativeScale(mri_tmp, x, y, z, n[0], n[1], n[2], &mag, sigma)`.
    fn deriv(&self, p: [f64; 3], n: [f32; 3], sigma: f64) -> f64;
    /// The segmentation's label at a voxel inside it (`MRIindexNotInVolume` 0): `None` without a
    /// segmentation or outside.
    fn seg(&self, p: [f64; 3]) -> Option<i32>;
}

/// The straight reads; `failed` is set where the general function must decide (the vertex is
/// then searched again through it).
struct Fast<'a> {
    brain: (&'a Mri, VolumeSampler<'a>),
    mask: Option<(&'a Mri, VolumeSampler<'a>)>,
    seg: Option<(&'a Mri, VolumeSampler<'a>)>,
    scales: &'a [LineDerivative<'a>],
    sign: f64,
    failed: Cell<bool>,
}

impl Fast<'_> {
    #[inline]
    fn read(&self, v: &(&Mri, VolumeSampler), x: f64, y: f64, z: f64) -> f64 {
        v.1.try_sample(v.0, x, y, z, 0).unwrap_or_else(|| {
            self.failed.set(true);
            0.0
        })
    }
}

impl Sampling for Fast<'_> {
    #[inline]
    fn brain(&self, p: [f64; 3]) -> f64 {
        self.read(&self.brain, p[0], p[1], p[2])
    }

    fn mask(&self, p: [f64; 3]) -> Option<f64> {
        self.mask.as_ref().map(|m| self.read(m, p[0], p[1], p[2]))
    }

    #[inline]
    fn deriv(&self, p: [f64; 3], n: [f32; 3], sigma: f64) -> f64 {
        let n = n.map(f64::from);
        match self
            .scales
            .iter()
            .find(|l| l.sigma() == sigma)
            .and_then(|l| l.at(p, n))
        {
            Some(v) => v * self.sign,
            None => {
                self.failed.set(true);
                0.0
            }
        }
    }

    fn seg(&self, p: [f64; 3]) -> Option<i32> {
        let (mri, s) = self.seg.as_ref()?;
        if index_not_in_volume(mri, p[0], p[1], p[2]) != 0 {
            return None;
        }
        // `MRIgetVoxVal(mri_aseg, nint(x), nint(y), nint(z), 0)` into an `int`
        let near = |v: f64| f64::from((v + 0.5) as i32);
        match s.try_sample(mri, near(p[0]), near(p[1]), near(p[2]), 0) {
            Some(v) if v.abs() < 2.0e9 => Some(v as i32),
            _ => {
                self.failed.set(true);
                None
            }
        }
    }
}

/// The general functions, with the program's state and streams (one vertex at a time).
struct General<'a, 'b> {
    st: RefCell<(&'a mut Globals, &'b mut dyn Write)>,
    brain: &'a Mri,
    tmp: &'a Mri,
    mask: Option<&'a Mri>,
    seg: Option<&'a Mri>,
    fatal: RefCell<Option<Fatal>>,
}

impl Sampling for General<'_, '_> {
    fn brain(&self, p: [f64; 3]) -> f64 {
        let (g, err) = &mut *self.st.borrow_mut();
        let mut v = 0.0;
        sample_volume(g, &mut **err, self.brain, p[0], p[1], p[2], &mut v);
        v
    }

    fn mask(&self, p: [f64; 3]) -> Option<f64> {
        let mri = self.mask?;
        let (g, err) = &mut *self.st.borrow_mut();
        let mut v = 0.0;
        sample_volume(g, &mut **err, mri, p[0], p[1], p[2], &mut v);
        Some(v)
    }

    fn deriv(&self, p: [f64; 3], n: [f32; 3], sigma: f64) -> f64 {
        let (g, err) = &mut *self.st.borrow_mut();
        let mut v = 0.0;
        if let Err(f) = sample_volume_derivative_scale(
            g,
            &mut **err,
            self.tmp,
            p[0],
            p[1],
            p[2],
            f64::from(n[0]),
            f64::from(n[1]),
            f64::from(n[2]),
            &mut v,
            sigma,
        ) {
            self.fatal.borrow_mut().get_or_insert(f);
        }
        v
    }

    fn seg(&self, p: [f64; 3]) -> Option<i32> {
        let mri = self.seg?;
        if index_not_in_volume(mri, p[0], p[1], p[2]) != 0 {
            return None;
        }
        let (g, err) = &mut *self.st.borrow_mut();
        let (x, y, z) = (nint(g, p[0]), nint(g, p[1]), nint(g, p[2]));
        match mri_get_vox_val(g, &mut **err, mri, x, y, z, 0, 0) {
            Ok(v) => Some(v as i32),
            Err(f) => {
                self.fatal.borrow_mut().get_or_insert(f);
                None
            }
        }
    }
}

/// What a vertex's search ends with.
#[derive(Clone, Copy, Debug, Default)]
struct Found {
    /// The rip flag was set: the target is the position itself.
    ripped: bool,
    /// The normal has no length in voxels: nothing is stored.
    no_normal: bool,
    /// `v->val2`: the scale the bracket was found at.
    val2: f32,
    sigma_increased: bool,
    /// The target's value and its distance; `None`: no border value.
    target: Option<(f64, f64)>,
    /// The gradient's magnitude there.
    mag: f64,
    /// The smallest intensity met and its distance (used when there is no target).
    min_val: Option<(f64, f64)>,
    local_max: bool,
    first_peak: bool,
    /// The largest gradient given up for lying before uniform gray matter.
    changed: bool,
    /// More samples than FreeSurfer's arrays hold (FS-1551); a sample past the last read
    /// (FS-1552).
    many: bool,
    past: bool,
    /// Where the samples along the normal start and how many there are.
    first: f32,
    count: usize,
}

/// The diagnostic vertex's lines (`Gdiag_no`), empty for every other vertex.
type Log = Option<String>;

macro_rules! tell {
    ($log:expr, $($a:tt)*) => {
        if let Some(l) = $log.as_mut() {
            l.push_str(&format!($($a)*));
            l.push('\n');
        }
    };
}

/// The search's fixed values.
struct Search<'a> {
    a: BorderArgs,
    step_size: f32,
    /// The surface-to-voxel matrix's rows.
    rows: [[f32; 4]; 4],
    peaks: (bool, bool),
    alt: Option<(&'a [i32], f64)>,
    hemisphere: i32,
    name: fn(i32) -> &'static str,
}

/// The step from one sample along the normal to the next.
#[inline]
fn next_dist(dist: f32) -> f32 {
    (f64::from(dist) + STEP_SIZE) as f32
}

/// macros.h's `MAX` and `MIN` of `int`s.
fn mx(a: i64, b: i64) -> i64 {
    a.max(b)
}

impl Search<'_> {
    /// `MRIS_useRAS2VoxelMap(map, mri_brain, x, y, z, ...)`.
    #[inline]
    fn vox(&self, p: [f64; 3]) -> [f64; 3] {
        let v = mul_rows4(&self.rows, [p[0] as f32, p[1] as f32, p[2] as f32, 1.0]);
        [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]
    }

    /// `v->x + v->nx * dist` with a `float` distance: computed in `float`.
    #[inline]
    fn at(&self, v: &Vertex, dist: f32) -> [f64; 3] {
        self.vox([
            f64::from(v.x + v.nx * dist),
            f64::from(v.y + v.ny * dist),
            f64::from(v.z + v.nz * dist),
        ])
    }

    /// `v->x + v->nx * (dist + STEP_SIZE)`: computed in `double`.
    #[inline]
    fn at64(&self, v: &Vertex, dist: f64) -> [f64; 3] {
        self.vox([
            f64::from(v.x) + f64::from(v.nx) * dist,
            f64::from(v.y) + f64::from(v.ny) * dist,
            f64::from(v.z) + f64::from(v.nz) * dist,
        ])
    }

    /// One direction's search for the bracket: the distance at which it stops.
    #[allow(clippy::too_many_arguments)]
    fn bracket<S: Sampling>(
        &self,
        s: &S,
        v: &Vertex,
        n: [f32; 3],
        orig_dist: f64,
        sigma: f64,
        border_low: f64,
        inward: bool,
        log: &mut Log,
        vno: usize,
    ) -> f32 {
        let max = self.a.max_thickness;
        let dir = if inward { "inward" } else { "outward" };
        let mut dist = 0.0f32;
        while if inward { dist > -max } else { dist < max } {
            if f64::from(dist.abs()) + orig_dist > f64::from(max) {
                if inward {
                    tell!(
                        log,
                        "vno={vno} Breaking inner loop, too far from orig. dist={}, orig_dist={}",
                        g6(f64::from(dist)),
                        g6(orig_dist)
                    );
                } else {
                    tell!(
                        log,
                        "vno={vno} breaking outward loop, dist={} too far",
                        g6(f64::from(dist))
                    );
                }
                break;
            }
            let p = self.at(v, dist);
            let mag = s.deriv(p, n, sigma);
            if log.is_some() {
                let val = s.brain(p);
                tell!(
                    log,
                    "vno={vno} #SB# {}  {} {} {}",
                    wf(sigma, 6, 4),
                    wf(f64::from(dist), 6, 4),
                    wf(val, 7, 4),
                    wf(mag, 7, 4)
                );
            }
            if mag >= 0.0 {
                tell!(
                    log,
                    "vno={vno} Gradient mag = {} > 0, breaking {dir} loop",
                    g6(mag)
                );
                break;
            }
            let val = s.brain(p);
            if inward && val > self.a.border_hi {
                tell!(
                    log,
                    "vno={vno} more intense than expected, val = {} > border_hi={}, breaking inward loop",
                    g6(val),
                    g6(self.a.border_hi)
                );
                break;
            }
            if !inward && val < border_low {
                tell!(
                    log,
                    "vno={vno} Less intense than expected, val = {} < border_low={}, breaking outward loop",
                    g6(val),
                    g6(border_low)
                );
                break;
            }
            if let Some(m) = s.mask(p)
                && m > self.a.thresh
            {
                if inward {
                    tell!(
                        log,
                        "vno={vno}  outside of mask, breaking inward loop {}",
                        g6(mag)
                    );
                } else {
                    tell!(
                        log,
                        "vno={vno} Outside of mask, breaking outward loop {}",
                        g6(mag)
                    );
                }
                break;
            }
            if inward {
                dist -= self.step_size;
            } else {
                dist += self.step_size;
            }
        }
        dist
    }

    /// The loop's body for the vertex `vno`; `after` is the sample FreeSurfer's array holds past
    /// the last one (FS-1552; `None`: taken for one that is not 0).
    fn vertex<S: Sampling>(
        &self,
        s: &S,
        v: &Vertex,
        vno: usize,
        after: Option<f32>,
        log: &mut Log,
    ) -> Found {
        let a = &self.a;
        let mut r = Found::default();
        tell!(log, "Starting vno={vno}");
        if v.ripflag != 0 {
            tell!(log, "vno={vno} is ripped, ignoring ");
            r.ripped = true;
            return r;
        }
        let mut border_low = a.border_low;
        if let Some((mask, low)) = self.alt
            && mask[vno] != 0
        {
            border_low = low;
            tell!(log, "vno={vno} setting border_low to {} ", g6(border_low));
        }
        // the unit normal in voxels
        let w0 = self.vox([f64::from(v.x), f64::from(v.y), f64::from(v.z)]);
        let w1 = self.vox([
            f64::from(v.x + v.nx),
            f64::from(v.y + v.ny),
            f64::from(v.z + v.nz),
        ]);
        let mut n = [
            (w1[0] - w0[0]) as f32,
            (w1[1] - w0[1]) as f32,
            (w1[2] - w0[2]) as f32,
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len.abs() < f32::EPSILON {
            r.no_normal = true;
            return r;
        }
        for c in &mut n {
            *c /= len;
        }

        let orig_dist = (f64::from(v.x - v.origx) * f64::from(v.nx)
            + f64::from(v.y - v.origy) * f64::from(v.ny)
            + f64::from(v.z - v.origz) * f64::from(v.nz))
        .abs();
        let (mut inward_dist, mut outward_dist) = (1.0f64, -1.0f64);
        let mut sigma = a.sigma;
        let half = self.step_size / 2.0;
        while sigma <= 10.0 * a.sigma {
            tell!(log, "vno={vno} Starting inward loop");
            let d = self.bracket(s, v, n, orig_dist, sigma, border_low, true, log, vno);
            inward_dist = f64::from(d + half);
            tell!(
                log,
                "vno={vno} Starting outward loop (maxdist={},step={})",
                g6(f64::from(a.max_thickness)),
                g6(f64::from(self.step_size))
            );
            let d = self.bracket(s, v, n, orig_dist, sigma, border_low, false, log, vno);
            outward_dist = f64::from(d - half);
            if inward_dist <= 0.0 || outward_dist >= 0.0 {
                tell!(
                    log,
                    "vno={vno} depth bracket defined ({},{})",
                    wf(inward_dist, 6, 4),
                    wf(outward_dist, 6, 4)
                );
                break;
            }
            tell!(log, "vno={vno} depth bracket not defined, increasing sigma");
            sigma *= 2.0;
        }
        if inward_dist > 0.0 && outward_dist < 0.0 {
            tell!(log, "vno={vno} resetting sigma");
            sigma = a.sigma;
        }
        tell!(
            log,
            "vno={vno} Searching bracket inward dist {}, outward dist {}, sigma {}",
            wf(inward_dist, 6, 4),
            wf(outward_dist, 6, 4),
            wf(sigma, 6, 4)
        );
        r.val2 = sigma as f32;
        r.sigma_increased = sigma > a.sigma;
        tell!(
            log,
            "vno={vno} sigma={}, bracket = ({},{})",
            g6(sigma),
            g6(inward_dist),
            g6(outward_dist)
        );

        let mut t = Target {
            val: -10.0,
            mag: 0.0,
            dist: 0.0,
            local: false,
        };
        let (mut min_val, mut min_val_dist) = (10000.0f64, 0.0f64);
        let mut samples: Vec<(f32, f32)> = Vec::new();
        let keep = self.peaks.0 || self.peaks.1;
        let mut count = 0usize;
        let mut next_val = 0.0f64;
        let mut dist = inward_dist as f32;
        let (mut vals, mut mags) = (Memo::new(), Memo::new());
        while f64::from(dist) <= outward_dist {
            let d64 = f64::from(dist);
            let p0 = self.at(v, dist);
            let val = vals.get(p0, || s.brain(p0));
            count += 1;
            if keep {
                samples.push((dist, val as f32));
            }
            let pm = self.at64(v, d64 - STEP_SIZE);
            let previous_val = vals.get(pm, || s.brain(pm));
            if previous_val < a.inside_hi && previous_val >= border_low {
                tell!(
                    log,
                    "vno={vno} prev_val={} is in range ({},{})",
                    g6(previous_val),
                    g6(border_low),
                    g6(a.inside_hi)
                );
                if val < min_val {
                    min_val = val;
                    min_val_dist = d64;
                }
                let pp = self.at64(v, d64 + STEP_SIZE);
                let mut next_mag = mags.get(pp, || s.deriv(pp, n, a.sigma));
                let previous_mag = mags.get(pm, || s.deriv(pm, n, a.sigma));
                let mag = mags.get(p0, || s.deriv(p0, n, a.sigma));
                tell!(
                    log,
                    "vno={vno}  val = {}   prev = {}   next ={}",
                    g6(val),
                    g6(previous_val),
                    g6(next_val)
                );
                if a.which == GRAY_WHITE && keep && val > previous_val && next_val > val {
                    tell!(log, "vno={vno} breaking because val > prev && next > val");
                    break;
                }
                if let Some(label) = s.seg(p0) {
                    if log.is_some() {
                        let near = |v: f64| (v + 0.5) as i32;
                        tell!(
                            log,
                            "vno={vno} label distance {} = {} @ ({} {} {})",
                            wf(d64, 2, 2),
                            (self.name)(label),
                            near(p0[0]),
                            near(p0[1]),
                            near(p0[2])
                        );
                    }
                    if (self.hemisphere == LEFT_HEMISPHERE && is_rh_class(label))
                        || (self.hemisphere == RIGHT_HEMISPHERE && is_lh_class(label))
                    {
                        tell!(
                            log,
                            "vno={vno} terminating search at distance {} due to presence of contra tissue ({})",
                            wf(d64, 2, 2),
                            (self.name)(label)
                        );
                        break;
                    }
                }
                if a.which == GRAY_CSF {
                    next_val = vals.get(pp, || s.brain(pp));
                    if next_val < border_low {
                        next_mag = 0.0;
                        tell!(
                            log,
                            "vno={vno} next_val={} < border_low={}",
                            g6(next_val),
                            g6(border_low)
                        );
                    }
                }
                tell!(
                    log,
                    "vno={vno} #D# {}  {}  {}  {}  {}",
                    wf(d64, 2, 3),
                    wf(val, 2, 3),
                    wf(mag, 2, 3),
                    wf(previous_mag, 2, 3),
                    wf(next_mag, 2, 3)
                );
                let m = mag.abs();
                let in_border = val <= a.border_hi && val >= border_low;
                if m > previous_mag.abs() && m > next_mag.abs() && in_border {
                    tell!(
                        log,
                        "vno={vno} Might have a local grad max at  distance={} (maxmag={})",
                        g6(d64),
                        g6(t.mag)
                    );
                    next_val = s.brain(self.at(v, dist + 1.0));
                    if next_val >= a.outside_low
                        && next_val <= a.border_hi
                        && next_val <= a.outside_hi
                        && (!t.local || t.mag < m)
                    {
                        tell!(
                            log,
                            "vno={vno} Local grad max FOUND at distance={}",
                            g6(d64)
                        );
                        t = Target {
                            val,
                            mag: m,
                            dist: d64,
                            local: true,
                        };
                    } else if log.is_some() {
                        tell!(
                            log,
                            "vno={vno} dist={} Rejecting this point because:",
                            g6(d64)
                        );
                        if next_val < a.outside_low
                            && next_val <= a.border_hi
                            && next_val <= a.outside_hi
                        {
                            tell!(
                                log,
                                " next_val={} is out of range:\n   >= outside_low={}\n   <= border_hi={}\n   <= outside_hi={}",
                                g6(next_val),
                                g6(a.outside_low),
                                g6(a.border_hi),
                                g6(a.outside_hi)
                            );
                        }
                        if t.mag > m {
                            tell!(log, " max_mag={} > mag={}", g6(t.mag), g6(m));
                        }
                    }
                } else {
                    if log.is_some() {
                        tell!(
                            log,
                            "vno={vno} Local grad max NOT found at distance={} because",
                            g6(d64)
                        );
                        if m < previous_mag.abs() {
                            tell!(
                                log,
                                "  abs(mag={}) < abs(prev_mag={})",
                                g6(mag),
                                g6(previous_mag)
                            );
                        }
                        if m < next_mag.abs() {
                            tell!(
                                log,
                                "  abs(mag={}) < abs(next_mag={})",
                                g6(mag),
                                g6(next_mag)
                            );
                        }
                        if val > a.border_hi {
                            tell!(log, "  val={} > border_hi={}", g6(val), g6(a.border_hi));
                        }
                        if val < border_low {
                            tell!(log, "  val={} < border_low={}", g6(val), g6(border_low));
                        }
                    }
                    if !t.local && m > t.mag && in_border {
                        tell!(log, "  ... but mag>max and val is within border");
                        next_val = s.brain(self.at(v, dist + 1.0));
                        if next_val >= a.outside_low
                            && next_val <= a.border_hi
                            && next_val < a.outside_hi
                        {
                            tell!(
                                log,
                                "  ... and next_val @ 1mm is in range, so keeping this distance as a candidate"
                            );
                            t.dist = d64;
                            t.mag = m;
                            t.val = val;
                        } else {
                            tell!(
                                log,
                                "  ... but next_val={} @ 1mm is NOT in range, so NOT keeping this distance as a candidate",
                                g6(next_val)
                            );
                        }
                    }
                }
            }
            dist = next_dist(dist);
        }
        r.many = count > MAX_SAMPLES;
        (r.first, r.count) = (inward_dist as f32, count);
        tell!(log, "max_mag_dist {}, max_mag = {}", g6(t.dist), g6(t.mag));
        if keep {
            self.first_peak(&samples, after, &mut t, &mut r, border_low, log, vno);
        }

        if a.which == GRAY_CSF && !t.local && t.dist > 0.0 {
            // uniform gray matter in the 2 mm outside: the gradient found is not the pial one
            let mut allgray = true;
            let mut outlen = t.dist as f32;
            while f64::from(outlen) < t.dist + 2.0 {
                let val = s.brain(self.at(v, outlen));
                if val < a.outside_hi || val > a.border_hi {
                    allgray = false;
                    break;
                }
                outlen = next_dist(outlen);
            }
            if allgray {
                tell!(
                    log,
                    "vno={vno}: exterior gray matter detected, ignoring large gradient at {} (I={})",
                    wf(t.dist, 2, 3),
                    wf(t.val, 2, 1)
                );
                t.val = -10.0;
                t.dist = 0.0;
                r.changed = true;
            }
        }
        r.local_max = t.local;
        r.mag = t.mag;
        if t.val > 0.0 {
            tell!(
                log,
                "vno={vno}, local max {}",
                if t.local { "found" } else { "NOT found" }
            );
            let val = if t.val < border_low {
                border_low
            } else {
                t.val
            };
            r.target = Some((val, t.dist));
        } else {
            tell!(log, "vno={vno}, could not find border value");
            if min_val < 1000.0 {
                let val = if min_val < border_low {
                    border_low
                } else {
                    min_val
                };
                r.min_val = Some((val, min_val_dist));
            } else {
                tell!(
                    log,
                    "vno={vno}, Could NOT find some points within the acceptible intensity range"
                );
            }
        }
        r
    }

    /// `CBVfindFirstPeakD1` and `D2`: the first negative peak of the samples' first difference
    /// (then of their second), where the brightest sample is over 1.15 times the target's value.
    #[allow(clippy::too_many_arguments)]
    fn first_peak(
        &self,
        samples: &[(f32, f32)],
        after: Option<f32>,
        t: &mut Target,
        r: &mut Found,
        border_low: f64,
        log: &mut Log,
        vno: usize,
    ) {
        const WHALF: i64 = 7;
        let n = samples.len();
        let ni = n as i64;
        let mri = |i: usize| samples[i].1;
        let mut max_mri = 0.0f32;
        for &(_, v) in samples {
            if v > max_mri {
                max_mri = v;
            }
        }
        // the central differences, 0 at both ends
        let differences = |v: &dyn Fn(usize) -> f32| -> Vec<f32> {
            (0..n)
                .map(|i| {
                    if i > 0 && i + 1 < n {
                        v(i + 1) - v(i - 1)
                    } else {
                        0.0
                    }
                })
                .collect()
        };
        let dm = differences(&mri);
        let dm2 = if self.peaks.1 {
            differences(&|i| dm[i])
        } else {
            Vec::new()
        };
        if !(t.val > 0.0 && f64::from(max_mri) / 1.15 > t.val) {
            return;
        }
        // the mean of `d` over the window around `i`, ended by the first value below `d[i]`, and
        // where it ended
        let window = |d: &[f32], i: i64| -> (f32, i64) {
            let (lo, hi) = (mx(0, i - WHALF), (i + WHALF + 1).min(ni));
            let mut outside = 0.0f32;
            let mut num = 0i32;
            let mut i1 = lo;
            while i1 < hi {
                outside += d[i1 as usize];
                num += 1;
                if d[i1 as usize] < d[i as usize] {
                    break;
                }
                i1 += 1;
            }
            (outside / num as f32, i1)
        };
        let (mut peak, mut outside) = (0.0f32, 1.0f32);
        let mut i = 0i64;
        while i < ni {
            let d = dm[i as usize];
            // (a NaN difference is not above 0: FreeSurfer's test lets it through)
            if d > 0.0 {
                i += 1;
                continue;
            }
            peak = d;
            let (o, i1) = window(&dm, i);
            outside = o;
            if peak < 0.0 && i1 > i + WHALF {
                break;
            }
            i += 1;
        }
        if i < ni - WHALF && f64::from(peak / outside) > 1.5 {
            let k = i as usize;
            tell!(
                log,
                "v {vno}: resetting target to local max at {}: I={}, peak={}, outside={}, ratio={}",
                wf(f64::from(samples[k].0), 2, 2),
                mri(k) as i32,
                wf(f64::from(peak), 2, 2),
                wf(f64::from(outside), 2, 2),
                wf(f64::from(peak / outside), 2, 2)
            );
            *t = Target {
                val: f64::from(mri(k)),
                mag: f64::from(dm[k].abs()),
                dist: f64::from(samples[k].0),
                local: true,
            };
            r.first_peak = true;
            return;
        }
        if !self.peaks.1 {
            return;
        }
        let a = &self.a;
        i = 0;
        while i < ni {
            let k = i as usize;
            if dm2[k] >= 0.0 {
                i += 1;
                continue;
            }
            peak = dm2[k];
            let (o, i1) = window(&dm2, i);
            outside = o;
            let (val, next, prev) = (
                f64::from(mri(k)),
                f64::from(mri(k + 1)),
                f64::from(mri(k - 1)),
            );
            if prev > a.inside_hi
                || prev < border_low
                || next > a.outside_hi
                || next < a.outside_low
                || val > a.border_hi
                || val < border_low
            {
                i += 1;
                continue;
            }
            if peak < 0.0 && i1 > i + WHALF {
                // `&& sample_mri[i1]`: a sample of 0 there is not taken for a peak
                let s = samples.get(i1 as usize);
                r.past |= s.is_none();
                if s.map(|s| s.1).or(after) != Some(0.0) {
                    break;
                }
            }
            i += 1;
        }
        if i < ni - WHALF && f64::from(peak / outside) > 1.5 {
            let k = i as usize;
            tell!(
                log,
                "! v {vno}: resetting target to local max at in second derivative {}: I={}, peak={}, outside={}, ratio={}",
                wf(f64::from(samples[k].0), 2, 2),
                mri(k) as i32,
                wf(f64::from(peak), 2, 2),
                wf(f64::from(outside), 2, 2),
                wf(f64::from(peak / outside), 2, 2)
            );
            let max_mag = f64::from(dm[k]);
            let k = (k + 1..n)
                .find(|&i1| max_mag > f64::from(dm[i1]))
                .map_or(k, |i1| i1 - 1);
            *t = Target {
                val: f64::from(mri(k)),
                mag: f64::from(dm[k].abs()),
                dist: f64::from(samples[k].0),
                local: true,
            };
        }
    }
}

/// The last values read at the search's points, by the point's voxel: a step's points are most
/// often the next step's, bit for bit (the ring keeps the last four).
struct Memo {
    keys: [[u64; 3]; 4],
    vals: [f64; 4],
    next: usize,
}

impl Memo {
    fn new() -> Memo {
        Memo {
            // (no voxel has these bits: a NaN no arithmetic makes)
            keys: [[0x7ff4_dead_beef_0002; 3]; 4],
            vals: [0.0; 4],
            next: 0,
        }
    }

    #[inline]
    fn get(&mut self, p: [f64; 3], read: impl FnOnce() -> f64) -> f64 {
        let key = p.map(f64::to_bits);
        if let Some(i) = self.keys.iter().position(|k| *k == key) {
            return self.vals[i];
        }
        let v = read();
        self.keys[self.next] = key;
        self.vals[self.next] = v;
        self.next = (self.next + 1) % 4;
        v
    }
}

/// The target of a vertex's search so far.
#[derive(Clone, Copy)]
struct Target {
    val: f64,
    mag: f64,
    dist: f64,
    local: bool,
}

/// `MRIScomputeBorderValues(mris, mri_brain, mri_smooth, inside_hi, ..., mri_aseg, vno_start,
/// vno_stop, verbose)` (`mri_smooth` is not read): for each unripped vertex the point along its
/// normal where the intensity's gradient is steepest within the allowed intensities. Inward and
/// outward from the vertex, in steps of half a voxel, the smoothed derivative along the normal
/// brackets the range in which the intensity falls (the smoothing doubled up to 10 times the
/// given one until a range is found); within it, every 0.1 mm, the largest magnitude that is a
/// local maximum (else the largest at all) between `border_low` and `border_hi` whose intensity 1
/// mm further out lies between `outside_low` and `outside_hi` gives the target: its intensity in
/// `val`, its distance in `d`, the magnitude in `mean`, the smoothing in `val2`, `marked` 1 and
/// the target's position in `targx`, `targy`, `targz`. Without one, the smallest intensity met;
/// without any, `d` 0 (`marked` 0 where `val` is negative). `log_fp` gets the two closing lines
/// too. `name` is `cma_label_to_name` (for the diagnostic vertex's lines).
#[allow(clippy::too_many_arguments)]
pub fn compute_border_values(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    cbvo: &mut CbvOptions,
    mri_brain: &Mri,
    args: &BorderArgs,
    log_fp: Option<&mut dyn Write>,
    mri_mask: Option<&Mri>,
    mri_aseg: Option<&Mri>,
    name: fn(i32) -> &'static str,
) -> Result<i32, Fatal> {
    let start = std::time::Instant::now();
    let mut a = *args;
    let step_size = mri_brain.xsize / 2.0;
    let verbose = a.verbose;
    if verbose || g.gdiag_no > -1 {
        let mut s = String::from("Entering MRIScomputeBorderValues_new(): \n");
        for (name, v) in [
            ("inside_hi  ", a.inside_hi),
            ("border_hi  ", a.border_hi),
            ("border_low ", a.border_low),
            ("outside_low", a.outside_low),
            ("outside_hi ", a.outside_hi),
        ] {
            s += &format!("  {name} = {};\n", wf(v, 11, 7));
        }
        let (gdiag_no, peak) = (g.gdiag_no, get_vm_peak(g));
        // (`fscanf` at the end of /proc/self/status leaves `errno` at 0: a later message names no
        // file)
        g.errno = 0;
        s += &format!(
            "  sigma = {};\n  max_thickness = {};\n  step_size={};\n  STEP_SIZE={};\n  which = {}\n  thresh = {}\n  flags = {}\n  CBVfindFirstPeakD1={}\n  CBVfindFirstPeakD2={}\n  nvertices={}\n  Gdiag_no={}\n  VMPeak = {}\n",
            g6(a.sigma),
            g6(f64::from(a.max_thickness)),
            g6(f64::from(step_size)),
            g6(STEP_SIZE),
            a.which,
            g6(a.thresh),
            a.flags,
            i32::from(cbvo.find_first_peak_d1),
            i32::from(cbvo.find_first_peak_d2),
            mris.nvertices,
            gdiag_no,
            peak
        );
        let _ = io.out.write_all(s.as_bytes());
    }
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    if a.vno_start < 0 {
        a.vno_start = 0;
    }
    if a.vno_stop < 0 {
        a.vno_stop = mris.nvertices;
    }
    if verbose {
        let _ = writeln!(io.out, "  vno start={}, stop={}", a.vno_start, a.vno_stop);
    }
    let gv = usize::try_from(g.gdiag_no)
        .ok()
        .filter(|&n| n > 0 && n < nv);
    if let Some(n) = gv {
        let v = mris.vertex(n);
        let f = |x: f32| g6(f64::from(x));
        let _ = writeln!(
            io.out,
            "vno={n}  v->val={} v->d={} v->marked={}, v->ripflag={}, xyz=[{},{},{}]; nxyz=[{},{},{}];",
            f(v.val),
            f(v.d),
            v.marked,
            v.ripflag,
            f(v.x),
            f(v.y),
            f(v.z),
            f(v.nx),
            f(v.ny),
            f(v.nz)
        );
    }
    let replaced = if mri_brain.mtype == MRI_UCHAR {
        if verbose {
            let _ = io.out.write_all(b"Replacing 255s with 0s\n");
        }
        no_255(g, io, mri_brain)?
    } else if mri_brain.outside_val != 0.0 {
        // (a distance map of `--cover-seg`: FreeSurfer's copy forgets the value outside it)
        let copy = mri_copy(g, io.out, io.err, mri_brain, None)?.into_new();
        copy.map(|mut c| {
            c.outside_val = 0.0;
            c
        })
    } else {
        None
    };
    // (a volume of another type: FreeSurfer's copy equals it)
    let mri_tmp = replaced.as_ref().unwrap_or(mri_brain);
    clear_marks(mris);
    let map = mris_make_ras2voxel_map(g, io, mri_brain, mris)?;
    let Some(rows) = map.sras2vox.as_ref().and_then(rows4x4) else {
        // no matrix: the product ends the program with its own message at the first vertex
        larmorx_freesurfer_surf::sras::mris_use_ras2voxel_map(g, io, &mut { map }, 0.0, 0.0, 0.0)?;
        return Ok(NO_ERROR);
    };

    let (lo, hi) = (
        usize::try_from(a.vno_start).unwrap_or(0).min(nv),
        usize::try_from(a.vno_stop).unwrap_or(0).min(nv),
    );
    let search = Search {
        a,
        step_size,
        rows,
        peaks: (cbvo.find_first_peak_d1, cbvo.find_first_peak_d2),
        alt: cbvo
            .alt_border_low_mask
            .as_deref()
            .map(|m| (m, cbvo.alt_border_low)),
        hemisphere: mris.hemisphere,
        name,
    };
    let libm = Libm::quiet(g.mode());
    let mut scales = Vec::new();
    let mut s = a.sigma;
    while s <= 10.0 * a.sigma && scales.len() < 8 {
        match LineDerivative::new(&libm, mri_tmp, s) {
            Some(l) => scales.push(l),
            None => break,
        }
        if s == 0.0 {
            break;
        }
        s *= 2.0;
    }
    let sampler = |m| VolumeSampler::new(m);
    let straight = match (
        sampler(mri_brain),
        mri_mask.map(sampler),
        mri_aseg.map(sampler),
    ) {
        (Some(b), m, s) if !matches!(m, Some(None)) && !matches!(s, Some(None)) => {
            Some((b, m.flatten(), s.flatten()))
        }
        _ => None,
    };
    let sign = g.sample_volume_derivative_sign;
    let diag_vno = usize::try_from(g.gdiag_no).ok();

    // the counts and the printed means
    let mut c = Counts::default();
    let mut late: Vec<usize> = Vec::new();
    let mut local = cbvo.local_max_found.take();
    let value = |mris: &Mris, i: usize| -> Option<Found> {
        let vno = lo + i;
        if Some(vno) == diag_vno {
            return None;
        }
        let (b, m, s) = straight?;
        let fast = Fast {
            brain: (mri_brain, b),
            mask: mri_mask.zip(m),
            seg: mri_aseg.zip(s),
            scales: &scales,
            sign,
            failed: Cell::new(false),
        };
        let r = search.vertex(&fast, mris.vertex(vno), vno, None, &mut None);
        (!fast.failed.get()).then_some(r)
    };
    // FS-1552 in `reproduce`: each vertex's samples as FreeSurfer's one array has them, one thread
    let array = search.peaks.1 && g.notices.reproduce();
    let mut runs: Vec<(f32, usize)> = vec![(0.0, 0); if array { nv } else { 0 }];
    par::map_store(
        g.threads,
        hi.saturating_sub(lo),
        mris,
        value,
        |mris, i, r| {
            let vno = lo + i;
            if let (true, Some(r)) = (array, &r) {
                runs[vno] = (r.first, r.count);
            }
            match r {
                Some(r) if !(array && r.past) => {
                    store(mris, vno, &r, local.as_deref_mut(), &mut c);
                }
                _ => late.push(vno),
            }
        },
    );
    for vno in late {
        let mut log: Log = (Some(vno) == diag_vno).then(String::new);
        if log.is_some() {
            diag_break();
        }
        let general = General {
            st: RefCell::new((&mut *g, &mut *io.err)),
            brain: mri_brain,
            tmp: mri_tmp,
            mask: mri_mask,
            seg: mri_aseg,
            fatal: RefCell::new(None),
        };
        let mut r = search.vertex(&general, mris.vertex(vno), vno, None, &mut log);
        if array {
            runs[vno] = (r.first, r.count);
        }
        if array && r.past {
            // what the array holds past this vertex's samples: the last earlier vertex's with
            // more of them, else the last call's (0 where none has: memory never written)
            let from = (lo..vno).rev().find(|&u| runs[u].1 > r.count);
            let after = match from {
                Some(u) => {
                    let dist = (0..r.count).fold(runs[u].0, |d, _| next_dist(d));
                    general.brain(search.at(mris.vertex(u), dist)) as f32
                }
                None => cbvo.samples_left.get(r.count).copied().unwrap_or(0.0),
            };
            log = log.map(|_| String::new());
            r = search.vertex(&general, mris.vertex(vno), vno, Some(after), &mut log);
        }
        if let Some(f) = general.fatal.into_inner() {
            return Err(f);
        }
        store(mris, vno, &r, local.as_deref_mut(), &mut c);
        if let Some(mut l) = log {
            let v = mris.vertex(vno);
            if v.ripflag == 0 && !r.no_normal {
                l += &format!(
                    "vno={vno} finished: target value = {}, mag = {}, dist = {}, {}\n",
                    wf(f64::from(v.val), 2, 1),
                    wf(f64::from(v.mean), 2, 1),
                    wf(f64::from(v.d), 2, 2),
                    if r.local_max {
                        "local max"
                    } else if r.target.is_some() {
                        "grad"
                    } else {
                        "min"
                    }
                );
            }
            let _ = io.out.write_all(l.as_bytes());
        }
    }
    if array {
        // the array as the last vertices left it, each place by the last one that reached it
        let mut left: Vec<f32> = Vec::new();
        for u in (lo..hi).rev() {
            let (first, count) = runs[u];
            if count <= left.len() {
                continue;
            }
            let mut dist = first;
            for n in 0..count {
                if n >= left.len() {
                    let mut v = 0.0;
                    let p = search.at(mris.vertex(u), dist);
                    sample_volume(g, io.err, mri_brain, p[0], p[1], p[2], &mut v);
                    left.push(v as f32);
                }
                dist = next_dist(dist);
            }
        }
        let n = left.len();
        if n < cbvo.samples_left.len() {
            left.extend_from_slice(&cbvo.samples_left[n..]);
        }
        cbvo.samples_left = left;
    }
    cbvo.local_max_found = local;
    if c.many > 0 {
        g.notices.add(
            &FS_1551,
            format!(
                "MRIScomputeBorderValues: {} vertices with more than {MAX_SAMPLES} samples along the normal (FreeSurfer writes past its arrays)",
                c.many
            ),
        );
    }
    if c.past > 0 {
        g.notices.add(
            &FS_1552,
            format!(
                "MRIScomputeBorderValues: {} vertices whose second-difference peak is compared with a sample past the last (what an earlier vertex left there; FreeSurfer's answer changes with its thread count)",
                c.past
            ),
        );
    }

    if verbose {
        let _ = writeln!(
            io.out,
            "#SI# sigma={} had to be increased for {} vertices, nripped={}",
            g6(a.sigma),
            c.sigma_increases,
            c.ripped
        );
        let f = |n: i32| f64::from(n as f32);
        // `x /= (float)n`, in double
        let mean_dist = sse::div64(c.dist, f64::from((c.total - c.missing) as f32));
        let mean_border = sse::div64(c.border, f(c.total));
        let mean_in = if c.nin > 0 {
            c.inward / f(c.nin)
        } else {
            c.inward
        };
        let mean_out = if c.nout > 0 {
            c.outward / f(c.nout)
        } else {
            c.outward
        };
        let pct = |n: i32, d: i32| f64::from(sse::div(100.0f32 * n as f32, d as f32));
        let line = format!(
            "mean border={}, {} ({}) missing vertices, mean dist {} [{} (%{})->{} (%{}))]\n%{} local maxima, %{} large gradients and %{} min vals, {} gradients ignored\n",
            wf(mean_border, 2, 1),
            c.missing,
            c.always_missing,
            wf(mean_dist, 2, 1),
            wf(mean_in, 2, 1),
            wf(pct(c.nin, c.found), 2, 1),
            wf(mean_out, 2, 1),
            wf(pct(c.nout, c.found), 2, 1),
            wf(pct(c.grad_max, mris.nvertices), 2, 0),
            wf(pct(c.grad, mris.nvertices), 2, 0),
            wf(pct(c.min, mris.nvertices), 2, 0),
            c.changed
        );
        let _ = io.out.write_all(line.as_bytes());
        let _ = io.out.flush();
        if let Some(fp) = log_fp {
            let _ = fp.write_all(line.as_bytes());
        }
        let _ = writeln!(io.out, "nFirstPeakD1 {}", c.first_peak);
    }
    if let Some(n) = gv {
        let v = mris.vertex(n);
        let _ = writeln!(
            io.out,
            "#CBV# vno={n}  v->val={} v->d={} v->marked={}, v->ripflag={}",
            g6(f64::from(v.val)),
            g6(f64::from(v.d)),
            v.marked,
            v.ripflag
        );
    }
    if verbose {
        let msec = start.elapsed().as_millis() as i32;
        let _ = write!(
            io.out,
            "MRIScomputeBorderValues_new() finished in {} min\n\n\n",
            wf(f64::from(msec as f32 / (60.0 * 1000.0f32)), 6, 4)
        );
        let _ = io.out.flush();
    }
    Ok(NO_ERROR)
}

/// `MRIreplaceValues(mri_brain, NULL, 255, 0)` of a volume of bytes: one frame's buffer at once,
/// several frames through the general function.
fn no_255(g: &mut Globals, io: &mut Io, mri: &Mri) -> Result<Option<Mri>, Fatal> {
    if mri.nframes == 1
        && let Some(mut m) = mri_clone(g, io.out, io.err, mri, None)?.into_new()
        && let (Some(from), Some(to)) = (mri.chunk.as_deref(), m.chunk.as_deref_mut())
        && from.len() == to.len()
        && mri.vox_per_row == m.vox_per_row
        && VolumeSampler::new(mri).is_some()
    {
        for (t, &f) in to.iter_mut().zip(from) {
            *t = if f == 255 { 0 } else { f };
        }
        return Ok(Some(m));
    }
    let r = mri_replace_values(g, io.out, io.err, Pair::New(mri), 255.0, 0.0)?;
    Ok(r.into_new())
}

/// The loop's counts and sums.
#[derive(Default)]
struct Counts {
    total: i32,
    grad_max: i32,
    grad: i32,
    min: i32,
    missing: i32,
    always_missing: i32,
    nin: i32,
    nout: i32,
    found: i32,
    changed: i32,
    sigma_increases: i32,
    ripped: i32,
    first_peak: i32,
    many: i32,
    past: i32,
    dist: f64,
    inward: f64,
    outward: f64,
    border: f64,
}

/// A vertex's result stored and counted.
fn store(mris: &mut Mris, vno: usize, r: &Found, local: Option<&mut [i32]>, c: &mut Counts) {
    let v = mris.vertex_mut(vno);
    if r.ripped {
        (v.targx, v.targy, v.targz) = (v.x, v.y, v.z);
        c.ripped += 1;
        return;
    }
    if r.no_normal {
        return;
    }
    v.val2 = r.val2;
    c.sigma_increases += i32::from(r.sigma_increased);
    c.first_peak += i32::from(r.first_peak);
    c.changed += i32::from(r.changed);
    c.many += i32::from(r.many);
    c.past += i32::from(r.past);
    if let Some((val, dist)) = r.target {
        if r.local_max {
            c.grad_max += 1;
        } else {
            c.grad += 1;
        }
        c.found += 1;
        if dist > 0.0 {
            c.nout += 1;
            c.outward += dist;
        } else {
            c.nin += 1;
            c.inward += -dist;
        }
        c.dist += dist;
        c.border += val;
        c.total += 1;
        v.val = val as f32;
        v.d = dist as f32;
        v.mean = r.mag as f32;
        v.marked = 1;
    } else if let Some((val, dist)) = r.min_val {
        c.min += 1;
        v.d = dist as f32;
        v.val = val as f32;
        v.marked = 1;
        c.border += val;
        c.total += 1;
    } else {
        v.d = 0.0;
        if v.val < 0.0 {
            c.always_missing += 1;
            v.marked = 0;
        } else {
            v.marked = 1;
        }
        c.missing += 1;
    }
    v.targx = v.x + v.nx * v.d;
    v.targy = v.y + v.ny * v.d;
    v.targz = v.z + v.nz * v.d;
    if let Some(l) = local {
        l[vno] = i32::from(r.local_max);
    }
}

/// `MRISfindExpansionRegions(mris)`: the unripped vertices with a positive `val` whose distance
/// `d` is at least the mean of its magnitudes and two standard deviations, and with more than a
/// quarter of such neighbours, get it as their curvature (every other vertex 0); the mean's line
/// on standard output and, with `DIAG_SHOW`, the count on standard error.
pub fn find_expansion_regions(g: &mut Globals, io: &mut Io, mris: &mut Mris) -> i32 {
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    let (mut d, mut dsq, mut num) = (0.0f32, 0.0f32, 0i32);
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.val <= 0.0 {
            continue;
        }
        num += 1;
        let dist = v.d.abs();
        d += dist;
        dsq += dist * dist;
    }
    let mean = sse::div(d, num as f32);
    let std = sse::sqrt(sse::sub(sse::div(dsq, num as f32), sse::mul(mean, mean)));
    let _ = writeln!(
        io.out,
        "mean absolute distance = {} +- {}",
        wf(f64::from(mean), 2, 2),
        wf(f64::from(std), 2, 2)
    );
    let _ = io.out.flush();
    let far = mean + 2.0 * std;
    let mut total = 0;
    for vno in 0..nv {
        let v = mris.vertex(vno);
        let mut curv = 0.0;
        // (as FreeSurfer's tests: a NaN passes them)
        let near = v.ripflag != 0 || v.val <= 0.0 || v.d.abs() < far;
        if !near {
            let vt = mris.topology(vno);
            let nb = vt.v.as_deref().unwrap_or(&[]);
            let nb = &nb[..usize::try_from(vt.vnum).unwrap_or(0).min(nb.len())];
            let (mut num_long, mut num) = (1i32, 1i32);
            for &n in nb {
                let vn = mris.vertex(n as usize);
                if vn.val <= 0.0 {
                    continue;
                }
                if vn.d.abs() >= far {
                    num_long += 1;
                }
                num += 1;
            }
            if f64::from(num_long as f32 / num as f32) > 0.25 {
                curv = v.d.abs();
                total += 1;
            }
        }
        mris.vertex_mut(vno).curv = curv;
    }
    if g.gdiag & DIAG_SHOW != 0 {
        let _ = writeln!(io.err, "{total} vertices more than 2 sigmas from mean.");
    }
    NO_ERROR
}

/// `mrisRmsValError(mris, mri)`: the root mean square of the differences between the volume at the
/// unripped vertices whose `val` is not negative and that `val` (summed in vertex order; NaN
/// without a vertex). `RmsValErrorRecord` stays 0 here (no caller sets it).
pub fn rms_val_error(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    mri: &Mri,
) -> Result<f64, Fatal> {
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    mris_load_ras2voxel_map(g, io, &mut sg.sras_map, mri, mris)?;
    let rows = sg.sras_map.sras2vox.as_ref().and_then(rows4x4);
    let sampler = VolumeSampler::new(mri);
    let delta = |vno: usize| -> Option<Option<f64>> {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.val < 0.0 {
            return Some(None);
        }
        let (rows, s) = (rows.as_ref()?, sampler.as_ref()?);
        let p = mul_rows4(rows, [v.x, v.y, v.z, 1.0]);
        let val = s.try_sample(mri, f64::from(p[0]), f64::from(p[1]), f64::from(p[2]), 0)?;
        let d = val - f64::from(v.val);
        Some(Some(d * d))
    };
    const B: usize = 1024;
    let (mut total, mut n) = (0.0f64, 0i32);
    let mut general = false;
    par::map_blocks_ordered(
        g.threads,
        nv.div_ceil(B),
        |b| -> Vec<Option<Option<f64>>> { (b * B..nv.min((b + 1) * B)).map(delta).collect() },
        |ds| {
            for d in ds {
                match d {
                    Some(Some(d)) => {
                        n += 1;
                        total += d;
                    }
                    Some(None) => {}
                    None => general = true,
                }
            }
        },
    );
    if general {
        (total, n) = (0.0, 0);
        for vno in 0..nv {
            let v = mris.vertex(vno);
            if v.ripflag != 0 || v.val < 0.0 {
                continue;
            }
            n += 1;
            let [x, y, z] = vertex_to_voxel(g, sg, io, mris, v, mri)?;
            let mut val = 0.0;
            sample_volume(g, io.err, mri, x, y, z, &mut val);
            let d = sse::sub64(val, f64::from(v.val));
            total = sse::add64(total, sse::mul64(d, d));
        }
    }
    Ok(sse::sqrt64(sse::div64(total, f64::from(n))))
}
