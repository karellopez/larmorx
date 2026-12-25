// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! When a series' volumes and slices were measured (`sliceTimingCore` and what it calls,
//! `checkDateTimeOrder`, `acquisitionTimeDifference`, `nii_dicom_batch.cpp`).
//!
//! Slice times are milliseconds from the volume's start; -1 at the first place: not known.

use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notices};

use super::{Options, protocol};
use crate::code::{
    GE_CYCLING_2TR, GE_CYCLING_3TR, GE_CYCLING_ALLTR, GE_CYCLING_OFF, GE_CYCLING_SPOFF, GE_EPI_EPI,
    GE_EPI_EPI2, GE_EPI_EPIRT, GE_EPI_PEPOLAR_FWD, Manufacturer, Modality,
};
use crate::header::MAX_EPI_3D;
use crate::matrix::nearly;
use crate::message::{G, Messages, text};
use crate::orient::complete_header;
use crate::read::atof;
use crate::{DicomHeader, NiftiHeader, Prefs, tags};

fn g(v: f32) -> G {
    G(f64::from(v))
}

/// Seconds since midnight of a time written HHMMSS.FFFFFF, read back from its text as the original
/// does (`dicomTimeToSec`): the sign belongs to the hours.
pub(super) fn seconds(time: f64) -> f64 {
    if !time.is_finite() {
        return -1.0;
    }
    let digits = format!("{:0>12}", cfmt::f(time.abs(), 5));
    let (hours, rest) = digits.split_at(2);
    let (minutes, seconds) = rest.split_at(2);
    let whole = |s: &str| s.parse::<i32>().unwrap_or(0);
    let hours = whole(hours) * if time.is_sign_negative() { -1 } else { 1 };
    f64::from(hours * 3600) + f64::from(whole(minutes) * 60) + atof(seconds.as_bytes())
}

/// Seconds from file `a` to file `b`; -1 where they were not measured on the same day.
pub(super) fn between(a: &DicomHeader, b: &DicomHeader) -> f64 {
    if a.acquisition_date != b.acquisition_date {
        return -1.0;
    }
    let (from, to) = (seconds(a.acquisition_time), seconds(b.acquisition_time));
    if from < 0.0 || to < 0.0 {
        return -1.0;
    }
    to - from
}

/// Half a day, s.
const NOON: f64 = 43200.0;

/// Ms from the first of some times of day (HHMMSS). A volume that passes midnight goes on.
fn from_times_of_day(times: &[f64]) -> Vec<f32> {
    let mut times: Vec<f64> = times.iter().map(|&t| seconds(t)).collect();
    let least = |times: &[f64]| times.iter().copied().fold(f64::INFINITY, f64::min);
    let most = times.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if most - least(&times) > NOON {
        let next_day = times.iter_mut().filter(|t| **t < NOON);
        next_day.for_each(|t| *t += 2.0 * NOON);
    }
    let first = least(&times);
    // (Microseconds are all a file tells.)
    let us = times.iter().map(|t| ((t - first) * 1e6).round());
    us.map(|us| (us / 1000.0) as f32).collect()
}

/// The same as the original does it: from numbers of seven digits, a volume that passes midnight a
/// day long, and once more through its reading of a time of day.
fn from_times_of_day_as_told(times: &[f64]) -> Vec<f32> {
    let told = times.iter().map(|&t| seconds(f64::from(t as f32)) as f32);
    let mut times: Vec<f32> = told.collect();
    let first = range(&times).0;
    for t in &mut times {
        *t = (seconds(f64::from(*t - first)) * 1000.0) as f32;
    }
    times
}

/// Says when the last volume was measured before the first.
pub(super) fn check_order(
    first: &DicomHeader,
    last: &DicomHeader,
    prefs: &Prefs,
    log: &mut Messages,
) {
    let time = |d: &DicomHeader| {
        let v = text![G(d.acquisition_time)];
        prefs.told(tags::ACQUISITION_TIME, v)
    };
    if first.acquisition_date < last.acquisition_date
        || first.acquisition_time <= last.acquisition_time
    {
        return;
    }
    log.warning(if first.image_num > last.image_num {
        text!["Images not sorted in ascending instance number (0020,0013)\n"]
    } else {
        text![
            "Images sorted by instance number [0020,0013](",
            first.image_num,
            "..",
            last.image_num,
            "), but AcquisitionTime [0008,0032] suggests a different order (",
            time(first),
            "..",
            time(last),
            ") \n"
        ]
    });
}

fn range(times: &[f32]) -> (f32, f32) {
    let mut found = (times[0], times[0]);
    for &t in times {
        if t < found.0 {
            found.0 = t;
        }
        if t > found.1 {
            found.1 = t;
        }
    }
    found
}

/// Times from the first slice on; how many slices are measured at once.
fn from_first(d: &mut DicomHeader, slices: usize) {
    let times = &mut d.csa.slice_timing[..slices];
    let first = times.iter().fold(times[0], |a, &b| b.min(a));
    let mut together = 0;
    for t in times {
        *t -= first;
        together += i32::from(nearly(*t, 0.0));
    }
    if d.csa.multi_band_factor < 2 && together > 1 && together < slices as i32 {
        d.csa.multi_band_factor = together;
    }
}

/// A series whose slices' times are asked for.
pub(super) struct Timing<'a> {
    pub headers: &'a mut [DicomHeader],
    pub files: &'a [usize],
    pub path: &'a Path,
    pub options: &'a Options,
    pub log: &'a mut Messages,
    pub notices: &'a mut Notices,
    /// Times that are told but of no use were taken away.
    pub emptied: bool,
}

impl Timing<'_> {
    fn first(&mut self) -> &mut DicomHeader {
        &mut self.headers[self.files[0]]
    }

    /// Completes the image's header and finds the slices' times; the direction of the slices.
    pub fn find(&mut self, h: &mut NiftiHeader) -> i32 {
        let slices = usize::try_from(h.dim[3]).unwrap_or(0);
        if slices < 2 {
            return 0;
        }
        let volumes = usize::try_from(h.dim[4]).unwrap_or(0);
        let one_each = self.files.len() == slices * volumes;
        let maker = self.first().manufacturer;
        if maker == Manufacturer::Uih && one_each && slices < MAX_EPI_3D && volumes > 1 {
            self.times_of_files(slices);
        }
        let of_files = self.siemens_2d(slices, one_each);
        let mut of_day = of_files || maker == Manufacturer::Uih;
        if of_day {
            of_day = !self.times_of_day(slices, of_files || (one_each && volumes > 1));
        }
        // (The original takes the XA scanners' own times over those of the files, told or not.)
        if !of_files || of_day {
            self.siemens_xa(slices, volumes, one_each);
        }
        self.check(of_day, one_each);
        self.siemens_order(slices);
        let second = self.files[usize::from(self.files.len() > 1)];
        let mut direction = complete_header(
            &self.headers[self.files[0]],
            &self.headers[second],
            h,
            true,
            &self.options.prefs,
            self.log,
        );
        let d = &mut self.headers[self.files[0]];
        if d.csa.protocol_slice_number_1 > 1 {
            self.log.warning(text![
                "Weird CSA 'ProtocolSliceNumber' (System/Miscellaneous/ImageNumbering reversed): VALIDATE SLICETIMING AND BVECS\n"
            ]);
            direction = -1;
        }
        let turned = match maker {
            Manufacturer::Siemens => d.csa.mosaic_slices < 2,
            Manufacturer::Uih | Manufacturer::Ge => true,
            _ => false,
        };
        if direction < 0 && turned {
            d.csa.protocol_slice_number_1 = -1;
        }
        self.ge(slices, volumes);
        self.turn(slices);
        let times = &mut self.first().csa.slice_timing;
        if times[..slices.min(MAX_EPI_3D)]
            .iter()
            .all(|&t| nearly(t, times[0]))
        {
            times[0] = -1.0;
        }
        direction
    }

    /// Each slice's time of day, HHMMSS.
    fn times_of_files(&mut self, slices: usize) {
        for v in 0..slices {
            let time = self.headers[self.files[v]].acquisition_time;
            self.first().csa.slice_timing[v] = time as f32;
        }
    }

    /// The slices' times in ms from their times of day, all digits of them; whether that was done
    /// (the original does it later, with fewer digits).
    fn times_of_day(&mut self, slices: usize, of_files: bool) -> bool {
        // (Where a file holds a volume its times are compared with the second one's.)
        let second = self.files[usize::from(self.files.len() > 1)];
        let (times, next): (Vec<f64>, Vec<f64>) = if of_files {
            let its = self.files.iter().take(slices);
            let its = its.map(|&i| self.headers[i].acquisition_time).collect();
            (its, Vec::new())
        } else {
            let its = [self.files[0], second].map(|i| self.headers[i].csa.times_of_day.clone());
            its.into()
        };
        let missing = |&t: &f64| t < 0.0 || t.is_nan();
        let known = |times: &[f64]| times.len() < MAX_EPI_3D && !times.iter().any(missing);
        if times.len() < 2 || !known(&times) || !known(&next) {
            return false;
        }
        let ours = from_times_of_day(&times);
        let xa = of_files && self.first().is_xa10a;
        // (The original compares seconds with a repetition time in ms: they never seem too long.)
        let (least, most) = range(&ours);
        let long = most - least > self.first().tr;
        if xa || long || ours != from_times_of_day_as_told(&times) {
            self.notices
                .add(&defects::DCM_78, "slice times from the files' times of day");
        }
        if self.notices.reproduce() {
            return false;
        }
        self.first().csa.slice_timing[..ours.len()].copy_from_slice(&ours);
        let next = from_times_of_day(&next);
        self.headers[second].csa.slice_timing[..next.len()].copy_from_slice(&next);
        true
    }

    /// Siemens' files of one slice; whether their times of day were taken.
    fn siemens_2d(&mut self, slices: usize, one_each: bool) -> bool {
        let d = self.first();
        if d.manufacturer != Manufacturer::Siemens
            || d.is_3d_acq
            || d.csa.slice_timing[0] >= 0.0
            || d.csa.mosaic_slices > 1
            || !one_each
            || slices >= MAX_EPI_3D
        {
            return false;
        }
        self.times_of_files(slices);
        let d = self.first();
        let times = &d.csa.slice_timing[..slices];
        let together = times.iter().filter(|&&t| t == times[0]).count() as i32;
        if d.csa.multi_band_factor < 2 && together > 1 {
            d.csa.multi_band_factor = together;
        }
        true
    }

    /// Siemens' XA scanners: the second volume's times, as the first one's may be wrong.
    fn siemens_xa(&mut self, slices: usize, volumes: usize, one_each: bool) {
        if !self.first().is_xa10a || volumes < 1 {
            return;
        }
        if slices > MAX_EPI_3D {
            self.log.warning(text![
                "Unable to set Siemens XA sliceTiming due to excessive slices per volume (",
                slices,
                ").\n"
            ]);
            return;
        }
        if one_each && slices < MAX_EPI_3D - 1 {
            let second = if volumes > 1 { slices } else { 0 };
            for v in 0..slices {
                let time = self.headers[self.files[v + second]].csa.slice_timing[0];
                self.first().csa.slice_timing[v] = time;
            }
            from_first(self.first(), slices);
        } else if self.files.len() == volumes && slices < MAX_EPI_3D - 1 && volumes > 1 {
            let times = self.headers[self.files[1]].csa.slice_timing;
            self.first().csa.slice_timing[..slices].copy_from_slice(&times[..slices]);
            from_first(self.first(), slices);
            return;
        }
        let times = &mut self.first().csa.slice_timing[..slices];
        let first = times
            .iter()
            .fold(times[0], |a, &b| if a < b { a } else { b });
        if !nearly(first, 0.0) {
            times.iter_mut().for_each(|t| *t -= first);
        }
    }

    /// Looks for times that cannot be (`checkSliceTiming`): the second volume's take their place.
    fn check(&mut self, of_day: bool, one_each: bool) {
        let (i, j) = (self.files[0], self.files[usize::from(self.files.len() > 1)]);
        let log = &mut *self.log;
        let verbose = self.options.prefs.verbose;
        let d = &mut self.headers[i];
        let times = &mut d.csa.slice_timing;
        let elsewhere = [Manufacturer::Philips, Manufacturer::Ge].contains(&d.manufacturer);
        let n = times
            .iter()
            .position(|&t| t < 0.0 || t.is_nan())
            .unwrap_or(MAX_EPI_3D);
        if d.tr < 0.0 || elsewhere || d.modality == Modality::Pt || n < 2 {
            return;
        }
        if times[MAX_EPI_3D - 1] < -1.0 {
            log.warning(text![
                "Adjusting for negative MosaicRefAcqTimes (issue 271).\n"
            ]);
        }
        if of_day {
            // (A volume that passes midnight: the original compares with the wrong end and never
            // finds one.)
            for t in &mut times[..n] {
                *t = seconds(f64::from(*t)) as f32;
            }
            let first = range(&times[..n]).0;
            times[..n].iter_mut().for_each(|t| *t -= first);
        }
        let known = times.iter().position(|&t| t < 0.0).unwrap_or(MAX_EPI_3D);
        let (min, max) = range(&times[..known.max(1)]);
        let (mut min2, mut max2) = range(&self.headers[j].csa.slice_timing[..n]);
        let d = &mut self.headers[i];
        let times = &mut d.csa.slice_timing;
        let mut differs = !nearly(max - min, max2 - min2);
        if max2 < 0.0 && min2 < 0.0 {
            if max - min > d.tr {
                log.warning(text![
                    "Issue797: Check slice timing range ",
                    g(min),
                    "..",
                    g(max),
                    ", TA= ",
                    g(max - min),
                    ", TR=",
                    g(d.tr),
                    " ms)\n"
                ]);
            }
            differs = false;
        }
        if of_day {
            for t in times.iter_mut() {
                *t = (seconds(f64::from(*t)) * 1000.0) as f32;
            }
        }
        let tr = d.tr;
        if min != max && max <= tr {
            if verbose != 0 {
                log.out(text![
                    "Slice timing range appears reasonable (range ",
                    g(min),
                    "..",
                    g(max),
                    ", TR=",
                    g(tr),
                    " ms)\n"
                ]);
            }
            if !differs {
                return;
            }
        }
        if (min == max && (d.is_3d_acq || d.csa.multi_band_factor == d.csa.mosaic_slices))
            || d.series_description.contains("SBRef")
            || (one_each && max - min <= tr && max - min > 0.0)
        {
            return;
        }
        for (volume, min, max) in [("first volume", min, max), ("2nd volume", min2, max2)] {
            if differs {
                log.warning(text![
                    "Issue870: Slice timing range of ",
                    volume,
                    ": range ",
                    g(min),
                    "..",
                    g(max),
                    ", TA= ",
                    g(max - min),
                    ", TR=",
                    g(tr),
                    " ms)\n"
                ]);
            } else if verbose > 1 {
                log.out(text![
                    "Slice timing range of ",
                    volume,
                    ": range ",
                    g(min),
                    "..",
                    g(max),
                    ", TR=",
                    g(tr),
                    " ms)\n"
                ]);
            }
        }
        let mut together = 0;
        if min2 < max2 && min2 > 0.0 && max2 - min2 <= tr {
            for t in &mut self.headers[j].csa.slice_timing[..n] {
                *t -= min2;
                together += i32::from(nearly(*t, 0.0));
            }
            max2 -= min2;
            min2 = 0.0;
        }
        let d = &mut self.headers[i];
        let no_use = min2 == max2 || max2 >= tr;
        if min2 < 0.0 {
            if d.rtia_timer_ge >= 0.0 {
                return;
            }
            if d.is_derived {
                d.csa.slice_timing[0] = -1.0;
            } else if d.modality == Modality::Mr {
                log.warning(text![
                    "Siemens MoCo? Bogus slice timing (range ",
                    g(min2),
                    "..",
                    g(max2),
                    ", TR=",
                    g(tr),
                    " seconds)\n"
                ]);
                self.no_use(min, max);
            }
            return;
        }
        if no_use {
            if d.is_localizer || d.is_derived {
                d.csa.slice_timing[0] = -1.0;
            } else {
                log.warning(text![
                    "Slice timing appears corrupted (range ",
                    g(min2),
                    "..",
                    g(max2),
                    ", TR=",
                    g(tr),
                    " ms)\n"
                ]);
                self.no_use(min, max);
            }
            return;
        }
        let times = self.headers[j].csa.slice_timing;
        let end = times.iter().position(|&t| t < 0.0).unwrap_or(MAX_EPI_3D);
        let end = (end + 1).min(MAX_EPI_3D);
        self.headers[i].csa.slice_timing[..end].copy_from_slice(&times[..end]);
        let second = &mut self.headers[j];
        if together > 1 && together > second.csa.multi_band_factor {
            log.warning(text![
                "Issue870 ParallelReductionFactorOutOfPlane estimated as ",
                together,
                " but DICOM reports ",
                second.csa.multi_band_factor,
                "\n"
            ]);
            second.csa.multi_band_factor = together;
        }
        self.headers[i].csa.multi_band_factor = self.headers[j].csa.multi_band_factor;
    }

    /// Times that were just said to be no use are not told (the original writes them all the same).
    fn no_use(&mut self, min: f32, max: f32) {
        let d = &mut self.headers[self.files[0]];
        if max - min <= d.tr && min != max {
            return;
        }
        if min != max {
            self.notices.add(
                &defects::DCM_77,
                "slice times longer than the repetition time",
            );
        }
        if self.notices.fix() {
            self.emptied = d.csa.slice_timing[0] >= 0.0;
            d.csa.slice_timing[0] = -1.0;
        }
    }

    /// Siemens' mosaics without times: from the order their protocol tells.
    fn siemens_order(&mut self, slices: usize) {
        let path = self.path;
        let d = &mut self.headers[self.files[0]];
        if d.is_3d_acq
            || d.csa.multi_band_factor > 1
            || d.csa.slice_timing[0] >= 0.0
            || d.csa.mosaic_slices < 2
            || d.manufacturer != Manufacturer::Siemens
            || d.csa.series_header_offset < 1
            || d.csa.series_header_length < 1
        {
            return;
        }
        let p = protocol::siemens(path, d, self.log);
        let n = slices.min(MAX_EPI_3D);
        let tr = (f64::from(d.tr) / 1000.0) as f32;
        let delay = (f64::from(p.delay_in_tr) / 1_000_000.0) as f32;
        let measured = tr - delay;
        let time = |i: usize| (f64::from(i as f32 * measured / slices as f32) * 1000.0) as f32;
        let times = &mut d.csa.slice_timing;
        // The place of each slice in the order.
        let place: &dyn Fn(usize) -> usize = match p.slice_mode {
            1 => &|i| i,
            2 => &|i| n - 1 - i,
            4 => &|i| {
                // An odd number of slices begins with the first one, an even number with the second.
                let half = n.div_ceil(2);
                let begins = (i % 2 == 0) == (n % 2 == 1);
                i / 2 + if begins { 0 } else { half }
            },
            _ => return,
        };
        for (i, t) in times.iter_mut().enumerate().take(n) {
            *t = time(place(i));
        }
        if self.emptied {
            self.notices.add(
                &defects::DCM_77,
                "slice times of no use in the place of those the protocol's order tells",
            );
        }
    }

    /// GE's times, computed from what its protocol tells (`sliceTimingGE`).
    fn ge(&mut self, slices: usize, volumes: usize) {
        let (path, options) = (self.path, self.options);
        let d = &mut self.headers[self.files[0]];
        let log = &mut *self.log;
        if d.manufacturer != Manufacturer::Ge || d.is_3d_acq || d.is_localizer || volumes < 2 {
            return;
        }
        let name = path.as_os_str().as_encoded_bytes();
        if d.protocol_block_start_ge < 128 || d.protocol_block_length_ge < 10 {
            d.csa.slice_timing[0] = -1.0;
            log.warning(text![
                "Unable to determine GE Slice timing, no Protocol Data Block GE (0025,101B): ",
                name,
                "\n"
            ]);
            return;
        }
        if d.software_versions.len() < 10 {
            d.csa.slice_timing[0] = -1.0;
            log.warning(text![
                "Unable to determine GE Slice timing, invalid SoftwareVersions (0018,1020): ",
                name,
                "\n"
            ]);
            return;
        }
        let release = Release::of(d.software_versions.as_bytes());
        if options.prefs.verbose > 1 {
            release.tell(d, log);
        }
        let mut corrected = release.is_27r3();
        if d.max_echo_num_ge > 0 && d.internal_epi_version_ge != 2 {
            log.warning(text![
                "GE sequence with ",
                d.max_echo_num_ge,
                " echoes. See issue 359\n"
            ]);
        }
        if d.protocol_block_length_ge < 19 {
            return;
        }
        let quiet = Prefs {
            verbose: 0,
            ..options.prefs
        };
        let Some(p) = protocol::ge(path, d, &quiet, log, self.notices) else {
            d.csa.slice_timing[0] = -1.0;
            log.warning(text![
                "Unable to estimate slice times: issue decoding GE protocol block.\n"
            ]);
            return;
        };
        if p.slices != slices as i32 {
            log.warning(text![
                "Missing DICOMs, number of slices estimated (",
                slices,
                ") differs from Protocol Block (0025,101B) report (",
                p.slices,
                ").\n"
            ]);
        }
        d.csa.multi_band_factor = d.csa.multi_band_factor.max(p.multi_band.max(1));
        let mut interleaved = true;
        let delay = (f64::from(p.group_delay) * 1000.0) as f32;
        let asks = |s: &str| p.options.contains(s);
        if d.epi_version_ge >= GE_EPI_PEPOLAR_FWD {
            log.warning(text![
                "GE ABCD pepolar research sequence handling is experimental\n"
            ]);
        } else if d.epi_version_ge == GE_EPI_EPIRT || asks("FMRI") {
            interleaved = p.slice_order != 0;
            d.epi_version_ge = GE_EPI_EPIRT;
            d.internal_epi_version_ge = 1;
            if !nearly(delay, d.group_delay) {
                log.warning(text![
                    "With epiRT (i.e. FMRI option), Group delay reported in private tag (0043,107C = ",
                    g(d.group_delay),
                    ") and Protocol Block (0025,101B = ",
                    g(delay),
                    ") differ.\n"
                ]);
            }
        } else if d.epi_version_ge == GE_EPI_EPI || asks("MPh") {
            d.epi_version_ge = GE_EPI_EPI;
            d.internal_epi_version_ge = 1;
            if delay > 0.0 {
                d.tr += delay;
                d.group_delay = delay;
            }
            if f64::from(delay) < -0.5 {
                log.warning(text![
                    "SliceTiming Unsupported: GE Multi-Phase EPI with Variable Delays\n"
                ]);
                d.csa.slice_timing[0] = -1.0;
                return;
            }
        } else if d.epi_version_ge == GE_EPI_EPI2 || d.internal_epi_version_ge == 2 || asks("DIFF")
        {
            if options.diffusion_cycling >= 0 {
                d.diff_cycling_mode_ge = options.diffusion_cycling;
            }
            let why = match d.diff_cycling_mode_ge {
                GE_CYCLING_SPOFF | GE_CYCLING_OFF => None,
                GE_CYCLING_ALLTR => Some(":Cycling\n"),
                GE_CYCLING_2TR => Some(":2TR-Cycling\n"),
                GE_CYCLING_3TR => Some(":3TR-Cyclin\n"),
                _ => Some("\n"),
            };
            corrected = false;
            if let Some(why) = why {
                log.warning(text!["Unable to compute slice times for GE Diffusion", why]);
                d.csa.slice_timing[0] = -1.0;
                return;
            }
        } else {
            log.warning(text!["Unable to compute slice times for this GE dataset\n"]);
            d.csa.slice_timing[0] = -1.0;
            return;
        }
        if options.prefs.verbose > 1 {
            log.out(text![
                "GEiopt: ",
                &p.options,
                ", groupDelay (",
                g(delay),
                "), internalepiVersionGE (",
                d.internal_epi_version_ge,
                "), epiVersionGE(",
                d.epi_version_ge,
                ")\n"
            ]);
            log.out(text![
                "GEversion ",
                &release.prefix[..],
                cfmt::f(f64::from(release.number), 1),
                "_R0",
                release.revision,
                ", TRms ",
                g(d.tr),
                ", interleaved ",
                interleaved,
                ", multiband ",
                d.csa.multi_band_factor,
                ", groupdelayms ",
                g(d.group_delay),
                "\n"
            ]);
        }
        ge_times(d, slices, interleaved, release.number, corrected, log);
        if options.compare_ge_times {
            self.compare_ge(slices);
        }
    }

    /// Our times beside those of the images' own clock (0021,105e).
    fn compare_ge(&mut self, slices: usize) {
        let d = &self.headers[self.files[0]];
        let log = &mut *self.log;
        if d.rtia_timer_ge <= 0.0 {
            log.out(text!["DICOM images do not report RTIA timer(0021,105E)\n"]);
            return;
        }
        let second = self.files.iter().skip(slices).take(slices);
        let clock: Vec<f32> = second.map(|&i| self.headers[i].rtia_timer_ge).collect();
        let first = clock
            .iter()
            .fold(f32::INFINITY, |a, &b| if a < b { a } else { b });
        if first < 0.0 {
            return;
        }
        let ours = &d.csa.slice_timing;
        let theirs = clock.iter().map(|t| (f64::from(t - first) * 1000.0) as f32);
        let pairs: Vec<(f32, f32)> = ours.iter().copied().zip(theirs).collect();
        let most = pairs.iter().map(|(a, b)| (b - a).abs());
        let most = most.fold(0.0f32, |a, b| if a > b { a } else { b });
        log.out(text![
            "Slice Timing Error between calculated and RTIA timer(0021,105E): ",
            g(most),
            "ms\n"
        ]);
        if most < 1.0 && self.options.prefs.verbose < 1 {
            return;
        }
        for (ours, theirs) in pairs {
            log.out(text!["\t", g(ours), "\t", g(theirs), "\n"]);
        }
    }

    /// The times of slices whose order was turned.
    fn turn(&mut self, slices: usize) {
        let verbose = self.options.prefs.verbose;
        let d = &mut self.headers[self.files[0]];
        if [0, 1].contains(&d.csa.protocol_slice_number_1) || d.is_3d_acq || slices > MAX_EPI_3D {
            return;
        }
        if d.csa.slice_timing[0] < 0.0 {
            if self.emptied && verbose != 0 {
                // (The original says that it turns them.)
                self.notices.add(
                    &defects::DCM_77,
                    "slice times of no use, of slices that are turned",
                );
            }
            return;
        }
        if verbose != 0 {
            self.log.out(text![
                "Slices were spatially flipped, so slice times are flipped\n"
            ]);
        }
        d.csa.protocol_slice_number_1 = 0;
        d.csa.slice_timing[..slices].reverse();
    }
}

/// GE's software release (`readSoftwareVersionsGE`): `MR29.1_EA_2039.g` is MR, 29.1, revision 0.
struct Release {
    prefix: Vec<u8>,
    major: i32,
    minor: i32,
    revision: i32,
    number: f32,
}

impl Release {
    fn of(versions: &[u8]) -> Release {
        let find = |s: &[u8]| versions.windows(s.len()).position(|w| w == s);
        let marks: [&[u8]; 2] = [b"SIGNA_LX1", b"MR Software release"];
        let after = marks
            .into_iter()
            .find_map(|m| find(m).map(|at| at + m.len() + 1));
        let after = after.or_else(|| Some(versions.iter().rposition(|&b| b == b'\\')? + 1));
        let text = versions.get(after.unwrap_or(0)..).unwrap_or_default();
        // `%c%c%d.%d_%c%c%d` of the first eleven characters.
        let text = &text[..text.len().min(11)];
        let mut out = Release {
            prefix: text[..text.len().min(2)].to_vec(),
            major: 0,
            minor: 0,
            revision: 0,
            number: 0.0,
        };
        let mut rest = text.get(2..).unwrap_or_default();
        let whole = |to: &mut i32, rest: &mut &[u8]| {
            let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
            let number = std::str::from_utf8(&rest[..digits]).unwrap_or("");
            *rest = &rest[digits..];
            number.parse().map(|n| *to = n).is_ok()
        };
        let read = whole(&mut out.major, &mut rest)
            && rest.first() == Some(&b'.')
            && {
                rest = &rest[1..];
                whole(&mut out.minor, &mut rest)
            }
            && rest.first() == Some(&b'_');
        if read && rest.len() >= 3 && &rest[1..3] != b"EA" {
            rest = &rest[3..];
            whole(&mut out.revision, &mut rest);
        }
        out.number = out.major as f32 + 0.1f32 * out.minor as f32;
        out
    }

    /// From 27.0 revision 3 on several slices at once are measured in another order.
    fn is_27r3(&self) -> bool {
        f64::from(self.number) >= 27.1 || (self.major == 27 && self.revision >= 3)
    }

    fn tell(&self, d: &DicomHeader, log: &mut Messages) {
        log.out(text![
            "GE Software VersionSting: ",
            &d.software_versions,
            "\nGE Software VersionPrefix: ",
            &self.prefix[..],
            "\nGE Software MajorVersion: ",
            self.major,
            "\nGE Software MinorVersion: ",
            self.minor,
            "\nGE Software ReleaseVersion: ",
            self.revision,
            "\nGE Software is27r3: ",
            self.is_27r3(),
            "\n"
        ]);
    }
}

/// The slices' times of a GE volume (`sliceTimeGE`).
fn ge_times(
    d: &mut DicomHeader,
    slices: usize,
    interleaved: bool,
    release: f32,
    corrected: bool,
    log: &mut Messages,
) {
    let together = d.csa.multi_band_factor;
    let times = &mut d.csa.slice_timing;
    if together > 1 && release < 26.0 {
        log.warning(text![
            "Unable to determine slice times for early GE HyperBand.\n"
        ]);
        times[0] = -1.0;
        return;
    }
    let mut moments = (slices as f32 / together as f32).ceil() as usize;
    if together > 1 && !corrected && moments.is_multiple_of(2) {
        moments += 1;
    }
    let each = (d.tr - d.group_delay) / moments as f32;
    // The moment each slice is measured in.
    let mut order: Vec<usize> = (0..moments).collect();
    if interleaved {
        let half = (moments - 1) / 2;
        for (i, at) in order.iter_mut().enumerate() {
            *at = if i % 2 == 0 {
                i / 2
            } else {
                half + i.div_ceil(2)
            };
        }
        if together > 1 && corrected && moments > 2 && moments.is_multiple_of(2) {
            order.swap(moments - 1, moments - 3);
        }
    }
    for (i, t) in times.iter_mut().enumerate().take(slices) {
        *t = order[i % moments] as f32 * each;
    }
}

/// Whether the times between a series' volumes agree, and the repetition time they tell.
#[derive(Clone, Copy, Debug)]
pub(super) struct Steps {
    pub least: f32,
    pub most: f32,
    /// From the first volume's start to the last one's; negative: not known.
    pub whole: f32,
    pub volumes: usize,
}

impl Steps {
    /// From the first files of the volumes.
    pub fn of<'a>(volumes: impl Iterator<Item = &'a DicomHeader>) -> Steps {
        let mut out = Steps {
            least: 1_000_000.0,
            most: -1.0,
            whole: -1.0,
            volumes: 0,
        };
        let mut ends: Option<(&DicomHeader, &DicomHeader)> = None;
        for d in volumes {
            let (first, before) = ends.unwrap_or((d, d));
            ends = Some((first, d));
            out.volumes += 1;
            let step = between(before, d) as f32;
            if step <= 0.0 {
                continue;
            }
            if step < out.least {
                out.least = step;
            }
            if step > out.most {
                out.most = step;
            }
            let whole = between(first, d) as f32;
            if whole > out.whole {
                out.whole = whole;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix::same;

    #[test]
    fn times_of_day() {
        assert_eq!(seconds(135300.024), 13.0 * 3600.0 + 53.0 * 60.0 + 0.024);
        assert_eq!(seconds(0.0), 0.0);
        assert_eq!(seconds(-1.0), 1.0); // the sign belongs to the hours
        assert_eq!(seconds(f64::NAN), -1.0);
    }

    #[test]
    fn times_of_files() {
        let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
        // Over a minute's end, over midnight.
        for times in [[100_059.95, 100_100.02, 100_100.1], [235_959.95, 0.02, 0.1]] {
            assert!(near(&from_times_of_day(&times), &[0.0, 70.0, 150.0]));
        }
        // The original: to 1/128 s, and a day.
        let told = from_times_of_day_as_told(&[100_059.95, 100_100.02, 100_100.1]);
        assert_eq!(told, [0.0, 70.31, 148.44]);
        assert!(from_times_of_day_as_told(&[235_959.95, 0.02])[0] > 1e6);
    }

    #[test]
    fn releases() {
        for (text, prefix, number, revision) in [
            (
                "27\\LX\\MR Software release:RX27.0_R02_1831.a",
                "RX",
                27.0,
                2,
            ),
            ("28\\LX\\MR29.1_EA_2039.g", "MR", 29.1, 0),
            ("30\\LX\\SIGNA_LX1.MR30.0_R01_2236.d", "MR", 30.0, 1),
        ] {
            let r = Release::of(text.as_bytes());
            assert_eq!(r.prefix, prefix.as_bytes());
            assert!(same(r.number, number), "{text}: {}", r.number);
            assert_eq!(r.revision, revision);
        }
    }
}
