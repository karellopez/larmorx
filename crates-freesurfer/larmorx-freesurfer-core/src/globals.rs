// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! FreeSurfer's process-wide state, one value per program run (`fs.core`, queue item 3.1-22).
//!
//! FreeSurfer keeps it in C globals: `Progname` (`utils/Progname.cpp`), `Gdiag`, `Gdiag_no`,
//! `Gx` ... `Gvz`, `IMAGE_SIZE` and `Gprofile` (`utils/diag.cpp` 47-68), `Gerror` and the error
//! log's settings (`utils/log.cpp` 55-58), `hips_cplxtor` and `hips_rtocplx`
//! (`utils/hips.cpp` 4-5), the C library's `errno`, and the static variables of the functions
//! that remember earlier calls (`DiagHeartbeat`, `DiagShowPctDone`, the random numbers of
//! `utils.cpp` and `OpenRan1`, `fastApproxAtan2f`, `GetVmPeak`, the logic-problem reports, the
//! debugging stack of `xDebug.cpp`, `ROMP_main_started`). The replica keeps them in
//! [`Globals`], which every translated function that reads or writes them takes, so that
//! programs run one after the other in one process (`recon-all`'s replica) or side by side in
//! tests each start from FreeSurfer's initial values.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use larmorx_core::defects::{Notices, UpstreamDefects};
use larmorx_core::drand48::Drand48;
use larmorx_core::math::{Libm, Rounding, rounding};
use larmorx_core::personal::{self, PersonalDetails};

use crate::random::Random;
use crate::run::Settings;
use crate::utils::LogicReports;
use crate::xdebug::XDebug;

/// FreeSurfer's process-wide state at a program's start, with D13's choice and its notices.
#[derive(Clone, Debug)]
pub struct Globals {
    /// `Progname`: the program's name as messages print it; `"no name"` until the program sets
    /// it (`utils/Progname.cpp`).
    pub progname: String,
    /// `Gdiag`: the diagnostic bits (`unsigned long`, 64 bits on x86-64 Linux), [`crate::diag`].
    pub gdiag: u64,
    /// `Gdiag_no`, `Gdiag_no2`: an index the diagnostics print (-1: none).
    pub gdiag_no: i32,
    pub gdiag_no2: i32,
    /// `Gx`, `Gy`, `Gz` (and `Gx2` ... `Gz2`): the voxel the diagnostics follow (-1: none).
    pub gx: i32,
    pub gy: i32,
    pub gz: i32,
    pub gx2: i32,
    pub gy2: i32,
    pub gz2: i32,
    /// gca.cpp's `Ggca_x`, `Ggca_y`, `Ggca_z`, `Ggca_label` (`mri_ca_label -debug_voxel`, -1: none), which
    /// its renormalizations compare with a node.
    pub ggca: [i32; 4],
    /// `Gsx`, `Gsy`, `Gsz`: a second diagnostic point (-1: none).
    pub gsx: i32,
    pub gsy: i32,
    pub gsz: i32,
    /// `Gvx`, `Gvy`, `Gvz`: a diagnostic vertex or voxel (-1: none).
    pub gvx: i32,
    pub gvy: i32,
    pub gvz: i32,
    /// `IMAGE_SIZE` (512).
    pub image_size: i32,
    /// `Gprofile` (0).
    pub gprofile: i32,
    /// `Gerror`: the code of the last `ErrorPrintf` or `ErrorExit` ([`crate::log`]).
    pub gerror: i32,
    /// The C library's `errno` as FreeSurfer's code would find it: the translated I/O sets it
    /// where the C library would, and `ErrorPrintf` prints its message when it is not 0.
    pub errno: i32,
    /// `setErrorLog`: the file every `fs::fatal` and `fs::error` message is appended to.
    pub error_log: Option<PathBuf>,
    /// `throwExceptions`: `fs::fatal` and `ErrorExit` throw their code instead of exiting.
    pub exceptions: bool,
    /// `hips_cplxtor`, `hips_rtocplx` (0; the HIPS library is gone, `utils/hips.cpp`).
    pub hips_cplxtor: i32,
    pub hips_rtocplx: i32,
    /// `DiagHeartbeat`'s `static float old_pct` (-10).
    pub(crate) heartbeat_old_pct: f32,
    /// `DiagShowPctDone`'s `static float old_pct` (-10).
    pub(crate) pct_done_old_pct: f32,
    /// The name the kernel gives the process (`/proc/self/comm`: the program file's first 15
    /// bytes, [`crate::random::comm_of`]), which `randomNumber` prints; empty until the program
    /// sets it (as on a system without `/proc`).
    pub comm: String,
    /// The random numbers' state (`utils.cpp`'s `idum`, `nrgcalls`, ...; `OpenRan1`'s).
    pub random: Random,
    /// `fastApproxAtan2f`'s `static` choice of `atan2f`, read at its first call.
    pub(crate) atan2f_choice: Option<bool>,
    /// `GetVmPeak`'s `static int u[5]`.
    pub(crate) vm_peak_usage: [i32; 5],
    /// The logic-problem reports' table (`reportEntry`, `copeWithLogicProblem2`).
    pub(crate) logic_reports: LogicReports,
    /// The debugging stack (`xDebug.cpp`).
    pub xdebug: XDebug,
    /// `ROMP_main_started`'s file and line.
    pub romp_main: Option<(String, i32)>,
    /// `use_new_MatricAlloc()`'s answer inverted: the variable `FREESURFER_MatrixAlloc_old` is
    /// set ([`crate::matrix`]; FreeSurfer reads it at the first allocation, no program sets it,
    /// so the program's start sets this from its environment).
    pub matrix_alloc_old: bool,
    /// The C library's 48-bit random numbers' process-wide state (`srand48`, `drand48`:
    /// `larmorx_core::drand48`, POSIX's definition; `PDFgaussian` draws from it).
    pub drand48: Drand48,
    /// `vg_isEqual_Threshold` (`transform.h`): the tolerance of `VOL_GEOM::operator==` and
    /// `vg_isEqual`, `FLT_EPSILON` until a program sets it (several set 1e-3).
    pub vg_is_equal_threshold: f64,
    /// `chklc`'s `chklc_done`: whether the licence check ran in this run (its first call clears
    /// `errno`).
    pub chklc_done: bool,
    /// Whether the C library has read the process's time zone (its first `localtime`,
    /// `localtime_r`, `gmtime`, `gmtime_r`, `ctime`, `mktime`, `strftime` with `%Z` or `tzset`;
    /// [`crate::ctime::read_zone`]): that first read sets `errno` when the zone's file cannot be
    /// read (glibc 2.35, observed: `TZ=UTC0` gives ENOENT); later ones leave it alone.
    pub zone_read: bool,
    /// `MRIIO_Strip_Pound` (`mri.h`: 1): `MRIgetVolumeName` also removes what follows a name's
    /// last `#`.
    pub mriio_strip_pound: i32,
    /// `N_Zero_Pad_Input` (`mri.h`: -1): the zero padding of the frame numbers in the names of an
    /// SPM series of ANALYZE files `analyzeRead` reads (`mri_convert --in_nspmzeropad`); below 0 a
    /// single file.
    pub n_zero_pad_input: i32,
    /// `N_Zero_Pad_Output` (`mri.h`: -1): the zero padding of the frame numbers in the names of the
    /// series `analyzeWriteSeries` writes (`mri_convert --out_nspmzeropad`); below 0 it becomes 3.
    pub n_zero_pad_output: i32,
    /// `gdf_crop_flag` (`mriio.cpp`, set by `mriio_set_gdf_crop_flag`: `mri_convert
    /// --gdf_crop`): whether `gdfRead` zeroes the voxels outside the file's crop box.
    pub gdf_crop_flag: bool,
    /// The DICOM format probe's process-wide state: CTN's condition stack and `IsDICOM`'s
    /// `static` answer for the last name it was asked (fs.io's `identify`).
    pub dicom: DicomState,
    /// gifticlib's settings and persistent state (its globals `G` and `GXD`, `larmorx_io::gifti`),
    /// one per process as in FreeSurfer: the GIFTI volume functions (fs.io's `gifti_vol`) and the
    /// GIFTI surface readers and writers (`utils/gifti.cpp`) share it.
    pub gifti: larmorx_io::gifti::Gifti,
    /// `MRIsampleVolumeDerivativeSign` (`mri.cpp`): the sign the volume derivatives' magnitudes
    /// are multiplied by, 1 until `MRIsetSampleVolumeDerivativeSign` changes it.
    pub sample_volume_derivative_sign: f64,
    /// `mincFindVolume`'s static `count` (`transform.cpp`): 1 after a `minctracc` line named one
    /// `.mnc` volume, until a later line names another.
    pub minc_find_volume_count: i32,
    /// `MRIremoveNaNs`'s `static int first` (`mriio.cpp`), inverted: true once its `NaN found at
    /// voxel` line has been printed (once per process).
    pub remove_nans_shown: bool,
    /// `gcamComputeMetricProperties`' `static bool reported` (`gcamorph.cpp`): true once its
    /// `width:<w> too small for parallelism` line has been printed (once per process).
    pub gcam_metric_width_reported: bool,
    /// The same message of `gcamJacobianTerm` (its own `static bool reported`).
    pub gcam_jacterm_width_reported: bool,
    /// The same message of `gcamSmoothnessEnergy_new` (its own `static bool reported`).
    pub gcam_smooth_width_reported: bool,
    /// gcamorph.cpp's `int gcam_write_grad` (`mri_ca_register -write_grad` sets it to 1; above 1
    /// the time-step search lists the first ten folded nodes).
    pub gcam_write_grad: i32,
    /// `GCAMcomputeVentricleExpansionGradient`'s `static int i`: its calls so far (relay 75;
    /// `-write_grad` writes its gradients while it is below 20).
    pub vent_grad_calls: i32,
    /// gcamorph.cpp's `static int Gxneg, Gyneg, Gzneg` (-1 at start): the last node
    /// `gcamComputeMetricProperties` counted as negative (`GCAMremoveNegativeNodes` prints it).
    pub gcam_neg_node: (i32, i32, i32),
    /// gcamorph.h's call counters and times of ten GCA-morph functions (`gcamLogLikelihoodEnergy_nCalls`,
    /// `..._tsec` and the others; [`GcamCalls`]): `mri_ca_register` prints them at its end. Shared
    /// by the copies of the globals that threads take (as FreeSurfer's globals are).
    pub gcam_calls: Arc<GcamCalls>,
    /// `imageio.cpp`'s `static bool FS_TIFF_DEBUG`: true once a TIFF image was read with
    /// `FS_TIFF_DEBUG` in the environment (for the rest of the process).
    pub fs_tiff_debug: bool,
    /// The standard error stream's state that the C library's `perror` depends on
    /// ([`StderrState`]).
    pub stderr: StderrState,
    /// The threads the replica's loops that FreeSurfer runs on OpenMP's threads use
    /// (`omp_get_max_threads()` of the run; relay 60 of track D): 1 unless the program sets it
    /// from its settings. The results never depend on it.
    pub threads: usize,
    /// D13's choice and the notices of the defects that changed this run's results.
    pub notices: Notices,
    /// `--rounding`'s choice for this run ([`Globals::of`]); `Auto` for a run without settings.
    pub rounding: Rounding,
    /// What `Rounding::Auto` means with `fix` in this program: the C library's own functions
    /// ([`Globals::of_original_rounding`]) instead of the exactly rounded ones.
    pub original_rounding_by_default: bool,
    /// `--personal-details` for this run: whether what a DICOM file tells of a person is printed and
    /// written ([`Globals::of`]).
    pub personal_details: PersonalDetails,
}

/// The functions whose calls gcamorph.h counts, in the order `mri_ca_register` prints them.
pub mod gcam_call {
    /// `gcamLogLikelihoodEnergy`.
    pub const LL_ENERGY: usize = 0;
    /// `gcamLabelEnergy`.
    pub const LABEL_ENERGY: usize = 1;
    /// `gcamJacobianEnergy`.
    pub const JACOBIAN_ENERGY: usize = 2;
    /// `gcamSmoothnessEnergy`.
    pub const SMOOTHNESS_ENERGY: usize = 3;
    /// `gcamLogLikelihoodTerm`.
    pub const LL_TERM: usize = 4;
    /// `gcamLabelTerm`.
    pub const LABEL_TERM: usize = 5;
    /// `gcamJacobianTerm`.
    pub const JACOBIAN_TERM: usize = 6;
    /// `gcamSmoothnessTerm`.
    pub const SMOOTHNESS_TERM: usize = 7;
    /// `gcamComputeGradient`.
    pub const GRADIENT: usize = 8;
    /// `gcamComputeMetricProperties`.
    pub const METRIC: usize = 9;
}

/// gcamorph.h's `int gcam*_nCalls` and `double gcam*_tsec` (0 at start): each counted function
/// adds one call and its time when it finishes its work (not on its early returns), indexed by
/// [`gcam_call`]. Atomic, so that a function that reads the globals without changing them counts
/// too; the times are microseconds (FreeSurfer's `Timer` gives milliseconds; the program prints
/// minutes with `%g`).
#[derive(Debug, Default)]
pub struct GcamCalls {
    n: [AtomicU64; 10],
    usec: [AtomicU64; 10],
}

impl GcamCalls {
    /// One call of function `which` that started at `since`.
    pub fn add(&self, which: usize, since: Instant) {
        self.n[which].fetch_add(1, Ordering::Relaxed);
        let us = u64::try_from(since.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.usec[which].fetch_add(us, Ordering::Relaxed);
    }

    /// One call of function `which`, its time added later by [`GcamCalls::add_time`]
    /// (`gcamSmoothnessTerm` counts before its work, times after it).
    pub fn add_call(&self, which: usize) {
        self.n[which].fetch_add(1, Ordering::Relaxed);
    }

    /// The time of a call [`GcamCalls::add_call`] counted.
    pub fn add_time(&self, which: usize, since: Instant) {
        let us = u64::try_from(since.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.usec[which].fetch_add(us, Ordering::Relaxed);
    }

    /// Function `which`'s calls (as C's `int`) and seconds so far.
    pub fn get(&self, which: usize) -> (i32, f64) {
        let n = self.n[which].load(Ordering::Relaxed);
        let us = self.usec[which].load(Ordering::Relaxed);
        (n as i32, us as f64 / 1e6)
    }
}

/// The state of the C library's standard error that decides what `perror` leaves in `errno`
/// (observed with glibc 2.35, black box): the first `perror` on a stream nothing has written to
/// yet goes through a second stream it opens for reading and writing on the same descriptor, which
/// fails with `EINVAL` when standard error is open for writing only (a file or a pipe: a log, a
/// probe's child), and `perror` leaves that `EINVAL` in `errno`; once anything was written to
/// standard error (by `perror` too), `errno` stays as it was.
#[derive(Clone, Debug, Default)]
pub struct StderrState {
    /// Standard error is open for reading too (a terminal); false: for writing only.
    pub read_write: bool,
    /// Something was written to standard error ([`crate::log::TrackedErr`] and `perror` set it).
    pub written: Arc<AtomicBool>,
    /// The messages written through the C++ error stream (`fs::error()`, so `ErrorPrintf` and
    /// `ErrorExit` too: [`crate::log::error`]): `std::cerr` is tied to `std::cout`, which writes
    /// through the C library's standard output, so each one flushes standard output's buffer
    /// first (what a later crash keeps of it).
    pub cxx_messages: Arc<AtomicUsize>,
}

impl StderrState {
    /// Whether something was written to standard error.
    pub fn was_written(&self) -> bool {
        self.written.load(Ordering::Relaxed)
    }

    /// Marks standard error as written to.
    pub fn mark_written(&self) {
        self.written.store(true, Ordering::Relaxed);
    }

    /// The number of messages written through the C++ error stream so far.
    pub fn cxx_messages(&self) -> usize {
        self.cxx_messages.load(Ordering::Relaxed)
    }

    /// Counts a message written through the C++ error stream.
    pub fn mark_cxx_message(&self) {
        self.cxx_messages.fetch_add(1, Ordering::Relaxed);
    }
}

/// The DICOM format probe's process-wide state (`utils/DICOMRead.cpp`'s `IsDICOM` and the CTN
/// library it calls).
#[derive(Clone, Debug, Default)]
pub struct DicomState {
    /// CTN's condition stack (and the C library's state its messages use).
    pub stack: larmorx_io::dicom::CondStack,
    /// `IsDICOM`'s `static char file[1024]` (empty at the start) and `static int yes`.
    pub is_dicom_file: Vec<u8>,
    pub is_dicom_yes: i32,
    /// The DICOM loaders' settings (`include/DICOMRead.h`'s globals).
    pub reader: DicomReader,
}

/// `include/DICOMRead.h`'s globals that choose and steer the DICOM loaders, with their initial
/// values (`mri_convert`'s options set them; queue item 3.7-14, track F).
#[derive(Clone, Debug)]
pub struct DicomReader {
    /// `UseDCM2NIIX` (1): `mri_read` reads DICOM with dcm2niix, not with `DICOMRead.cpp`'s loaders.
    pub use_dcm2niix: bool,
    /// `UseDICOMRead2` (1): `DICOMRead2`, not `DICOMRead`, for a file that is not Siemens'.
    pub use_dicom_read2: bool,
    /// `SDCMListFile`: the list of a Siemens series' files.
    pub list_file: Option<String>,
    /// `SliceResElTag1` (0x88), `SliceResElTag2` (0x50): the elements of group 0x18 that give the
    /// slices' distance, in the order asked.
    pub slice_tags: [u16; 2],
    /// `AutoSliceResElTag` (0): the first of them from the acquisition's type (0018,0023).
    pub auto_slice_tag: bool,
    /// `DICOMReadFirstDicomFile`: the first file of the last series read.
    pub first_file: String,
    /// `sdfiSameSlicePos`' `static float eps` (0: not set yet).
    pub same_slice_eps: f32,
    /// What steers FreeSurfer's copy of dcm2niix.
    pub niix: Dcm2niix,
}

/// The `DCM2NIIX_*` globals of `include/DICOMRead.h`, unset at the start (`mri_convert`'s options set
/// them), and what one conversion leaves for the next.
#[derive(Clone, Debug, Default)]
pub struct Dcm2niix {
    /// `DCM2NIIX_outdir`: the folder of the sidecars.
    pub outdir: Option<String>,
    /// `DCM2NIIX_createBIDS`.
    pub create_bids: bool,
    /// `DCM2NIIX_no_ForceStackSameSeries`: files of one series that differ in echo, coil or phase
    /// become images of their own.
    pub apart: bool,
    /// `DCM2NIIX_INFO_DUMP`: the file that takes what the series tells.
    pub info_dump: Option<String>,
    /// `DCM2NIIX_DICOM_FLIST`: the list of the files to look at in the folder's place.
    pub list: Option<String>,
    /// `DCM2NIIX_OnlySingleFile`.
    pub single_file: bool,
    /// `DCM2NIIX_OPTS`: dcm2niix's own options (`m=n,b=y`).
    pub options: Option<String>,
    /// `DoSiemensAsciiDump`, `DoSiemensAsciiAltDump`: Siemens' text protocol goes to the information
    /// too, and its other form.
    pub protocol: bool,
    pub protocol_alt: bool,
    /// Options of `DICOMRead.cpp`'s own loaders that were given (dcm2niix does not know them).
    pub loader_options: Vec<String>,
    /// Images were converted before in this run: FreeSurfer keeps them in its list, their voxels
    /// freed.
    pub converted: bool,
    /// The last series gave no image, though dcm2niix ended well (files only looked at, derived ones left out).
    pub no_image: bool,
}

impl Default for DicomReader {
    fn default() -> Self {
        DicomReader {
            use_dcm2niix: true,
            use_dicom_read2: true,
            list_file: None,
            slice_tags: [0x88, 0x50],
            auto_slice_tag: false,
            first_file: String::new(),
            same_slice_eps: 0.0,
            niix: Dcm2niix::default(),
        }
    }
}

impl Globals {
    /// FreeSurfer's initial values, with D13's `mode`.
    pub fn new(mode: UpstreamDefects) -> Self {
        Globals {
            progname: "no name".to_owned(),
            gdiag: 0,
            gdiag_no: -1,
            gdiag_no2: -1,
            gx: -1,
            gy: -1,
            gz: -1,
            gx2: -1,
            gy2: -1,
            gz2: -1,
            ggca: [-1; 4],
            gsx: -1,
            gsy: -1,
            gsz: -1,
            gvx: -1,
            gvy: -1,
            gvz: -1,
            image_size: 512,
            gprofile: 0,
            gerror: 0,
            errno: 0,
            error_log: None,
            exceptions: false,
            hips_cplxtor: 0,
            hips_rtocplx: 0,
            heartbeat_old_pct: -10.0,
            pct_done_old_pct: -10.0,
            comm: String::new(),
            random: Random::new(),
            atan2f_choice: None,
            vm_peak_usage: [0; 5],
            logic_reports: LogicReports::default(),
            xdebug: XDebug::default(),
            romp_main: None,
            matrix_alloc_old: false,
            drand48: Drand48::default(),
            vg_is_equal_threshold: f64::from(f32::EPSILON),
            chklc_done: false,
            zone_read: false,
            mriio_strip_pound: 1,
            n_zero_pad_input: -1,
            n_zero_pad_output: -1,
            gdf_crop_flag: false,
            dicom: DicomState::default(),
            gifti: larmorx_io::gifti::Gifti::default(),
            sample_volume_derivative_sign: 1.0,
            minc_find_volume_count: 0,
            remove_nans_shown: false,
            gcam_metric_width_reported: false,
            gcam_jacterm_width_reported: false,
            gcam_smooth_width_reported: false,
            gcam_write_grad: 0,
            vent_grad_calls: 0,
            gcam_neg_node: (-1, -1, -1),
            gcam_calls: Arc::new(GcamCalls::default()),
            fs_tiff_debug: false,
            stderr: StderrState::default(),
            threads: 1,
            notices: Notices::new(mode),
            rounding: Rounding::Auto,
            original_rounding_by_default: false,
            personal_details: PersonalDetails::Keep,
        }
    }

    /// The globals of a program run with `settings`: D13's mode, and larmorx's `--rounding`,
    /// which the settings' environment holds (`larmorx_core::math::rounding::ENV`; the command
    /// line refuses another value before the program starts, here it counts as `auto`).
    pub fn of(settings: &Settings) -> Self {
        let rounding = settings.env.get(rounding::ENV).map(OsString::as_os_str);
        let details = settings.env.get(personal::ENV).map(OsString::as_os_str);
        Globals {
            personal_details: PersonalDetails::from_value(details).unwrap_or_default(),
            rounding: Rounding::from_value(rounding).unwrap_or_default(),
            ..Globals::new(settings.mode)
        }
    }

    /// [`Globals::of`] for a program that computes with the C library's own functions unless
    /// `--rounding exact` is asked for (the user's decision of 2026-12-23: `mri_watershed`,
    /// `mris_fix_topology` and `mris_register`, whose searches end elsewhere for a last bit).
    pub fn of_original_rounding(settings: &Settings) -> Self {
        Globals {
            original_rounding_by_default: true,
            ..Globals::of(settings)
        }
    }

    /// New globals for a part of this run: FreeSurfer's initial values, this run's mode and
    /// rounding.
    pub fn renewed(&self) -> Self {
        Globals {
            rounding: self.rounding,
            original_rounding_by_default: self.original_rounding_by_default,
            personal_details: self.personal_details,
            ..Globals::new(self.mode())
        }
    }

    /// Whether this run's exponentials, logarithms, powers and the like are the C library's own
    /// (glibc 2.35's, as FreeSurfer's build calls them) instead of the exactly rounded ones: what
    /// `--rounding` says, else `reproduce` or the program's own default.
    pub fn original_rounding(&self) -> bool {
        self.rounding
            .is_original(self.notices.reproduce() || self.original_rounding_by_default)
    }

    /// The C library's functions of this run. The witness of GLIBC-07 looks only where the
    /// choice of the functions is D13's (exactly rounded with `fix`, the C library's with
    /// `reproduce`): a run asked for the other combination corrects and reproduces nothing by it.
    pub fn libm(&self) -> Libm {
        let original = self.original_rounding();
        Libm::of(original, original == self.notices.reproduce())
    }

    /// [`Globals::libm`] without the witness.
    pub fn libm_quiet(&self) -> Libm {
        Libm::of(self.original_rounding(), false)
    }

    /// The C library's own functions in both modes, exactly rounded only for `--rounding exact`:
    /// for the sites where larmorx takes FreeSurfer's with `fix` too. Without the witness.
    pub fn libm_original(&self) -> Libm {
        Libm::of(self.rounding.is_original(true), false)
    }

    /// D13's choice.
    pub fn mode(&self) -> UpstreamDefects {
        self.notices.mode()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Environment;

    #[test]
    fn freesurfer_initial_values() {
        let g = Globals::new(UpstreamDefects::Fix);
        assert_eq!(g.progname, "no name");
        assert_eq!((g.gdiag, g.gdiag_no, g.gx, g.gvz), (0, -1, -1, -1));
        assert_eq!(
            (g.image_size, g.gprofile, g.gerror, g.errno),
            (512, 0, 0, 0)
        );
        assert!(!g.exceptions && g.error_log.is_none());
        assert_eq!(g.mode(), UpstreamDefects::Fix);
    }

    /// Which functions a run computes with, for every mode, `--rounding` and kind of program; the
    /// witness only where the choice is D13's.
    #[test]
    fn the_rounding_of_a_run() {
        use UpstreamDefects::{Fix, Reproduce};
        for (value, mode, by_default, original, watch, always) in [
            (None, Fix, false, false, true, true),
            (None, Reproduce, false, true, true, true),
            (None, Fix, true, true, false, true),
            (None, Reproduce, true, true, true, true),
            (Some("auto"), Fix, true, true, false, true),
            (Some("exact"), Fix, false, false, true, false),
            (Some("exact"), Fix, true, false, true, false),
            (Some("exact"), Reproduce, true, false, false, false),
            (Some("original"), Fix, false, true, false, true),
            (Some("original"), Reproduce, false, true, true, true),
        ] {
            let settings = Settings {
                mode,
                env: Environment::from_pairs(value.map(|v| (rounding::ENV, v))),
                ..Settings::default()
            };
            let g = if by_default {
                Globals::of_original_rounding(&settings)
            } else {
                Globals::of(&settings)
            };
            for g in [&g, &g.renewed()] {
                let case = (value, mode, by_default);
                assert_eq!(g.mode(), mode, "{case:?}");
                assert_eq!(g.original_rounding(), original, "{case:?}");
                let l = g.libm();
                assert_eq!((l.is_glibc(), l.watching()), (original, watch), "{case:?}");
                let l = g.libm_quiet();
                assert_eq!((l.is_glibc(), l.watching()), (original, false), "{case:?}");
                let l = g.libm_original();
                assert_eq!((l.is_glibc(), l.watching()), (always, false), "{case:?}");
            }
        }
    }
}
