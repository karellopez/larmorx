// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Which files make one image (`isSameSet` and the loops around it, `nii_dicom_batch.cpp`).
//!
//! The files are sorted by the checksum of their series' UID. The first one that has no image yet
//! takes every file of its series that agrees with it; the next one that has none begins the next
//! image, and so on.

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notices};

use super::{Options, Stack};
use crate::code::Manufacturer;
use crate::matrix::{nearly, same};
use crate::message::{G, Gs, Messages, text};
use crate::{DicomHeader, Prefs, tags};

/// What was told already: each message comes once per call of the program.
#[derive(Clone, Debug, Default)]
struct Told {
    manufacturer: bool,
    modality: bool,
    derived: bool,
    acquisition: bool,
    dimensions: bool,
    date: bool,
    study: bool,
    echo: bool,
    trigger: bool,
    phase: bool,
    coil: bool,
    series: bool,
    uid: bool,
    name: bool,
    no_name: bool,
    orientation: bool,
}

/// What differs within a series and must show in the names of its images.
#[derive(Clone, Copy, Debug, Default)]
struct Varies {
    echo: bool,
    orientation: bool,
    coil: bool,
}

/// Files that belong together.
#[derive(Clone, Debug, Default)]
pub(super) struct Group {
    /// As they were found.
    pub files: Vec<usize>,
    /// Mosaics whose slices are not parallel: every file is an image of its own.
    pub apart: bool,
}

/// The search for the series of a folder's files.
pub(super) struct Grouping<'a> {
    options: &'a Options,
    /// The files by their series' checksum.
    sorted: Vec<usize>,
    next: usize,
    told: Told,
}

fn say(told: &mut bool, log: &mut Messages, message: impl FnOnce() -> Vec<u8>) {
    if !*told {
        log.out(message());
    }
    *told = true;
}

fn name(d: &DicomHeader, prefs: &Prefs) -> Vec<u8> {
    prefs.told(tags::PROTOCOL_NAME, d.protocol_name.as_bytes())
}

fn date(d: &DicomHeader, prefs: &Prefs) -> Vec<u8> {
    let v = cfmt::pad(&cfmt::f(d.date_time, 12), 12);
    prefs.told(tags::STUDY_DATE, v)
}

impl<'a> Grouping<'a> {
    pub fn new(headers: &[DicomHeader], options: &'a Options) -> Grouping<'a> {
        let mut sorted: Vec<usize> = (0..headers.len()).collect();
        sorted.sort_by_key(|&i| headers[i].series_uid_crc);
        Grouping {
            options,
            sorted,
            next: 0,
            told: Told::default(),
        }
    }

    /// The next series. The headers take what differs within it.
    pub fn next(
        &mut self,
        headers: &mut [DicomHeader],
        log: &mut Messages,
        notices: &mut Notices,
    ) -> Option<Group> {
        let first = loop {
            let &i = self.sorted.get(self.next)?;
            let d = &headers[i];
            if d.converted_to_nii == 0 && d.is_valid && self.options.wants(d) {
                break i;
            }
            self.next += 1;
        };
        let uid = headers[first].series_uid_crc;
        let rest = &self.sorted[self.next..];
        let same_uid = rest
            .iter()
            .take_while(|&&i| headers[i].series_uid_crc == uid);
        let candidates: Vec<usize> = same_uid.copied().collect();
        let mut group = Group::default();
        let mut varies = Varies::default();
        for &i in &candidates {
            let (a, b) = (&headers[first], &headers[i]);
            if !self.together(a, b, &mut varies, log) {
                continue;
            }
            if b.converted_to_nii != 0 {
                notices.add(&defects::DCM_42, "a file that already is in an image");
                if notices.fix() {
                    continue;
                }
            }
            headers[i].converted_to_nii = 1;
            group.files.push(i);
        }
        if group.files.is_empty() {
            // Not even like itself: a date or time that is no number.
            notices.add(
                &defects::DCM_62,
                "a study's date and time that are no number",
            );
            headers[first].converted_to_nii = 1;
            group.files.push(first);
        }
        let mosaic = headers[first].csa.mosaic_slices > 1;
        if varies.orientation && mosaic {
            log.warning(text![
                "Saving mosaics with non-parallel slices as 3D (issue 481)\n"
            ]);
            group.files.clone_from(&candidates);
            group.apart = true;
        }
        for &i in &candidates {
            let d = &mut headers[i];
            d.is_multi_echo |= varies.echo;
            d.is_non_parallel_slices |= varies.orientation;
            d.is_coil_varies |= varies.coil;
            if group.apart {
                d.converted_to_nii = 1;
            }
        }
        self.next += 1;
        Some(group)
    }

    /// Whether `b` belongs in the image `a` begins.
    fn together(
        &mut self,
        a: &DicomHeader,
        b: &DicomHeader,
        varies: &mut Varies,
        log: &mut Messages,
    ) -> bool {
        let options = self.options;
        let verbose = options.prefs.verbose != 0;
        let date = |d: &DicomHeader| date(d, &options.prefs);
        let told = &mut self.told;
        if !a.is_valid || !b.is_valid {
            return false;
        }
        for (differs, told, what) in [
            (
                a.manufacturer != b.manufacturer,
                &mut told.manufacturer,
                "manufacturer",
            ),
            (a.modality != b.modality, &mut told.modality, "modality"),
            (a.is_derived != b.is_derived, &mut told.derived, "derived"),
        ] {
            if verbose && a.series_num == b.series_num && differs {
                say(told, log, || {
                    text!["Volumes not stacked: ", what, " varies.\n"]
                });
            }
        }
        if a.manufacturer != b.manufacturer
            || a.modality != b.modality
            || a.is_derived != b.is_derived
        {
            return false;
        }
        let mut joined = false;
        if options.stack_varying
            && a.is_stackable_series
            && b.is_stackable_series
            && a.series_num != b.series_num
        {
            say(&mut told.series, log, || {
                text![
                    "Volumes stacked despite varying series number (use '-m o' to turn off merging).\n"
                ]
            });
            joined = true;
        }
        if a.manufacturer == Manufacturer::Siemens
            && a.protocol_name == b.protocol_name
            && a.software_versions.len() > 4
            && a.sequence_name.contains("_ep_b")
            && b.sequence_name.contains("_ep_b")
            && ["VB13", "VB12"]
                .iter()
                .any(|v| a.software_versions.contains(v))
        {
            // A diffusion licence without tensors made a series of every gradient.
            say(&mut told.series, log, || {
                text![
                    "Diffusion images stacked despite varying series number (early Siemens DTI).\n"
                ]
            });
            joined = true;
        }
        if !joined {
            let xa = a.is_xa10a && b.is_xa10a && a.series_num > 1000 && b.series_num > 1000;
            let number = |d: &DicomHeader| d.series_num / if xa { 1000 } else { 1 };
            if number(a) != number(b) {
                return false;
            }
        }
        let same_study = a.study_instance_uid.len() > 1
            && b.study_instance_uid.len() > 1
            && a.study_instance_uid == b.study_instance_uid;
        let same_time =
            (a.date_time - b.date_time).abs() <= 0.0001 || (same_study && a.is_xa10a && b.is_xa10a);
        if !same_study && !same_time {
            say(&mut told.study, log, || {
                text![
                    if options.stack_varying {
                        "Slices stacked despite Study Date/Time (0008,0020;0008,0030) and Study UID (0020,000E) variation "
                    } else {
                        "Slices not stacked: Study Date/Time (0008,0020;0008,0030) and Study UID (0020,000E) varies "
                    },
                    date(a),
                    " ~= ",
                    date(b),
                    "\n"
                ]
            });
            if !options.stack_varying {
                return false;
            }
        }
        if a.xyz_dim[1..4] != b.xyz_dim[1..4] {
            say(&mut told.dimensions, log, || {
                text!["Slices not stacked: dimensions vary across slices\n"]
            });
            return false;
        }
        if !same_time {
            say(&mut told.date, log, || {
                text![
                    "Slices not stacked: Study Date/Time (0008,0020;0008,0030) varies ",
                    date(a),
                    " ~= ",
                    date(b),
                    "\n"
                ]
            });
            return false;
        }
        if options.stack == Stack::Always || (options.stack == Stack::XRay && a.is_x_ray) {
            return true;
        }
        self.alike(a, b, joined, varies, log)
    }

    /// The finer differences, which `-m y` does not look at.
    fn alike(
        &mut self,
        a: &DicomHeader,
        b: &DicomHeader,
        joined: bool,
        varies: &mut Varies,
        log: &mut Messages,
    ) -> bool {
        let told = &mut self.told;
        let g = |v: f32| G(f64::from(v));
        if a.has_imaginary != b.has_imaginary
            || a.has_phase != b.has_phase
            || a.has_real != b.has_real
        {
            say(&mut told.phase, log, || {
                text![
                    "Slices not stacked: some are phase/real/imaginary/phase maps, others are not. Instances ",
                    a.image_num,
                    " ",
                    b.image_num,
                    "\n"
                ]
            });
            return false;
        }
        if !same(a.tr, b.tr) {
            if a.number_of_tr > 1 {
                return false;
            }
            say(&mut told.echo, log, || {
                text![
                    "Slices not stacked: TR varies (",
                    g(a.tr),
                    ", ",
                    g(b.tr),
                    ", issue 641). Use 'merge 2D slices' option to force stacking\n"
                ]
            });
            varies.echo = true;
            return false;
        }
        if !same(a.flip_angle, b.flip_angle) {
            // (The repetition times, as in the original.)
            say(&mut told.echo, log, || {
                text![
                    "Slices not stacked: flip angle varies (",
                    g(a.tr),
                    ", ",
                    g(b.tr),
                    ", issue 646).\n"
                ]
            });
            varies.echo = true;
            return false;
        }
        if !same(a.te, b.te) || a.echo_num != b.echo_num {
            say(&mut told.echo, log, || {
                let (what, mid) = if a.is_x_ray {
                    ("X-Ray Exposure varies (exposure ", "; number ")
                } else {
                    ("echo varies (TE ", "; echo ")
                };
                text![
                    "Slices not stacked: ",
                    what,
                    g(a.te),
                    ", ",
                    g(b.te),
                    mid,
                    a.echo_num,
                    ", ",
                    b.echo_num,
                    "). Use 'merge 2D slices' option to force stacking\n"
                ]
            });
            varies.echo = true;
            return false;
        }
        if a.trigger_delay_time != b.trigger_delay_time
            && a.manufacturer == Manufacturer::Philips
            && a.asl_flags == 0
        {
            say(&mut told.trigger, log, || {
                text!["Slices not stacked: trigger time varies\n"]
            });
            return false;
        }
        if a.coil_crc != b.coil_crc {
            varies.coil = true;
            let stacked = self.options.stack_varying;
            say(&mut told.coil, log, || {
                text![
                    if stacked {
                        "Slices stacked despite coil variation '"
                    } else {
                        "Slices not stacked: coil varies '"
                    },
                    &a.coil_name,
                    "' vs '",
                    &b.coil_name,
                    if stacked {
                        "' (use '-m o' to turn off merging)\n"
                    } else {
                        "'\n"
                    }
                ]
            });
            if !stacked {
                return false;
            }
        }
        if a.protocol_name.is_empty() && b.protocol_name.is_empty() {
            if !told.no_name {
                log.warning(text!["Empty protocol name(s) (0018,1030)\n"]);
            }
            told.no_name = true;
        } else if a.protocol_name != b.protocol_name {
            say(&mut told.name, log, || {
                text![
                    "Slices not stacked: protocol name varies '",
                    name(a, &self.options.prefs),
                    "' != '",
                    name(b, &self.options.prefs),
                    "'\n"
                ]
            });
            return false;
        }
        if varies.orientation && a.csa.mosaic_slices > 1 {
            return false;
        }
        let pairs = a.orient[1..].iter().zip(&b.orient[1..]);
        if !pairs.into_iter().all(|(&x, &y)| nearly(x, y)) {
            if !told.orientation && !a.is_non_parallel_slices && !a.is_localizer {
                log.out(text![
                    "Slices not stacked: orientation varies (vNav or localizer?) [",
                    Gs(&a.orient[1..], " "),
                    "] != [",
                    Gs(&b.orient[1..], " "),
                    "]\n"
                ]);
            }
            told.orientation = true;
            varies.orientation = true;
            return false;
        }
        if a.acquisition_num != b.acquisition_num {
            if self.options.prefs.verbose != 0 {
                say(&mut told.acquisition, log, || {
                    text![
                        "Slices stacked despite varying acquisition numbers (if this is not desired recompile with 'mySegmentByAcq')\n"
                    ]
                });
            }
            told.acquisition = true;
        }
        if !joined && a.series_uid_crc != b.series_uid_crc {
            say(&mut told.uid, log, || {
                text![
                    "Slices not stacked: series instance UID varies (duplicates all other properties)\n"
                ]
            });
            return false;
        }
        true
    }
}
