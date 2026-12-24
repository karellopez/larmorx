// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! A series' files as one image (`saveDcm2Nii`, `saveDcm2NiiCore`, `nii_dicom_batch.cpp`): its
//! volumes and slices counted, the files put in order, their voxels read, the image turned and
//! handed on, with what belongs beside it.

use std::borrow::Cow;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use larmorx_core::defects::{self, Notice, Notices};
use larmorx_core::math;
use rayon::prelude::*;

use super::name::file_name;
use super::order::{follow_places, scales_vary, slices_first};
use super::output::{Output, Series, with};
use super::place::{TOLERANCE, distance, gantry_tilt, same_place, signed_distance};
use super::times::{Steps, Timing, check_order};
use super::{Gradients, Options, Which, gradients, guess, ortho, protocol, reshape, same_number};
use crate::code::{
    GE_EPI_PEPOLAR_FWD_REV_FLIP, GE_EPI_PEPOLAR_REV, GE_EPI_PEPOLAR_REV_FWD_FLIP, Manufacturer,
    Modality,
};
use crate::matrix::{cross, dot, nearly, same, unit};
use crate::message::{G, Messages, text};
use crate::orient::set_matrix;
use crate::voxels::{flip_image_rows, flip_rows, flip_slices, to_triplets};
use crate::{
    DicomHeader, Image, NiftiHeader, Volumes, image_bytes, nifti, read_image, read_image_into,
};

/// Seconds by which a series' repetition times may differ.
const TOLERANCE_S: f32 = 0.05;

/// How a conversion ended, as the program's exit status says it.
pub(super) const DONE: i32 = 0;
pub(super) const FAILED: i32 = 1;
/// Frames are missing (issue 515).
pub(super) const INCOMPLETE: i32 = 10;

/// What a series of files tells of each volume, for the sidecar. Empty lists: not told.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VolumeTimes {
    /// Ms.
    pub duration: Vec<f32>,
    /// Ms.
    pub reference: Vec<f32>,
    /// Seconds from the first volume's start, where the steps between them differ.
    pub onset: Vec<f32>,
    pub decay: Vec<f32>,
    /// Ms (perfusion).
    pub trigger: Vec<f64>,
    /// The repetition time (s) the files report where the volumes tell another: of the excitation, of
    /// the inversion.
    pub excitation: f32,
    pub inversion: f32,
}

/// Which volumes of a multi-frame file make an image of their own: volumes of part `wanted`.
#[derive(Clone, Copy)]
struct Part<'a> {
    of: &'a [i32],
    wanted: i32,
}

/// The work on a folder's files.
pub(super) struct Work<'a> {
    pub files: &'a [PathBuf],
    pub headers: Vec<DicomHeader>,
    pub options: &'a Options,
    /// The name of the folder the files are in.
    pub parent: &'a [u8],
    pub output: &'a mut dyn Output,
    pub log: Messages,
    pub notices: Notices,
    /// Files of the folders before this one.
    pub before: usize,
    /// What FreeSurfer is told of the image before it from the same files.
    pub told: Told,
}

/// What FreeSurfer's build keeps from one image of a file to the next.
#[derive(Default)]
pub(super) struct Told {
    endings: String,
    gradients: Option<Gradients>,
    /// The first file by its numbers.
    begins: usize,
}

fn g(v: f32) -> G {
    G(f64::from(v))
}

fn shown(path: &Path) -> &[u8] {
    path.as_os_str().as_encoded_bytes()
}

/// The distances of the slices from the first one.
fn places(order: &[usize], headers: &[DicomHeader]) -> Vec<f32> {
    let first = &headers[order[0]];
    let others = order[1..].iter().map(|&i| distance(first, &headers[i]));
    std::iter::once(0.0).chain(others).collect()
}

/// Whether the distances from slice to slice differ from the first one.
fn uneven(order: &[usize], headers: &[DicomHeader], step: f32) -> bool {
    order.windows(2).any(|w| {
        let d = distance(&headers[w[0]], &headers[w[1]]);
        let same = (step - d).abs() <= TOLERANCE;
        !same
    })
}

/// Whether slices come back towards the first one; how often its place comes again.
fn turns_back(places: &[f32]) -> (bool, i32) {
    let mut before = places[1];
    let mut repeats = 1 + i32::from(nearly(before, 0.0));
    let mut back = false;
    for &d in &places[2..] {
        back |= d < before;
        repeats += i32::from(nearly(before, 0.0));
        before = d;
    }
    (back, repeats)
}

impl Work<'_> {
    fn verbose(&self) -> bool {
        self.options.prefs.verbose != 0
    }

    fn path(&self, i: usize) -> &[u8] {
        shown(&self.files[i])
    }

    /// The images of the sorted files `order`: one, or one for every echo, phase or scale of a
    /// multi-frame file.
    pub fn convert(&mut self, order: Vec<usize>, frames: &Volumes) -> i32 {
        let i = order[0];
        self.told = Told {
            begins: i,
            ..Told::default()
        };
        let d = &self.headers[i];
        let n = usize::try_from(d.xyz_dim[4]).unwrap_or(0);
        if !d.is_scale_or_te_varies || n < 2 {
            return self.one_image(order, frames, None);
        }
        if frames.slice_order.first().is_none_or(|&s| s < 0) {
            self.log.error(text![
                "Unexpected error for image with varying echo time or intensity scaling\n"
            ]);
            return FAILED;
        }
        if order.len() == 1 && d.manufacturer == Manufacturer::Philips {
            self.log.warning(text![
                "Philips enhanced DICOMs (hint: export as classic DICOM)\n"
            ]);
        }
        let te = |v: usize| frames.te.get(v).copied().unwrap_or(0.0);
        let echoes = numbered(n, |a, b| te(a) == te(b));
        if echoes.iter().any(|&e| e > 1) {
            self.headers[i].is_multi_echo = true;
        }
        let d = &self.headers[i];
        let slices = usize::try_from(d.xyz_dim[3]).unwrap_or(0);
        let labelled = d.asl_flags != 0;
        let delay = |v: usize| frames.trigger_delay_time.get(v).copied().unwrap_or(0.0);
        let scale = |list: &[f32], v: usize| list.get(v * slices).copied().unwrap_or(0.0);
        let is = |list: &[bool], v: usize| list.get(v).copied().unwrap_or(false);
        let parts = numbered(n, |a, b| {
            (labelled || nearly(delay(a), delay(b)))
                && scale(&frames.inten_intercept, a) == scale(&frames.inten_intercept, b)
                && scale(&frames.inten_scale, a) == scale(&frames.inten_scale, b)
                && is(&frames.is_real, a) == is(&frames.is_real, b)
                && is(&frames.is_imaginary, a) == is(&frames.is_imaginary, b)
                && is(&frames.is_phase, a) == is(&frames.is_phase, b)
                && te(a) == te(b)
        });
        let mut own = frames.clone();
        if d.csa.num_dti > 0 && d.csa.num_dti == d.xyz_dim[4] {
            let first = (0..n).filter(|&v| parts[v] == 1);
            let first: Vec<[f32; 4]> = first
                .map(|v| frames.directions.get(v).copied().unwrap_or([0.0; 4]))
                .collect();
            own.directions.resize(n, [0.0; 4]);
            own.directions[..first.len()].copy_from_slice(&first);
            self.headers[i].csa.num_dti = first.len() as i32;
        }
        let whole = self.headers[i].clone();
        let mut status = DONE;
        for wanted in 1..=parts.iter().copied().max().unwrap_or(1) {
            let d = &mut self.headers[i];
            (d.inten_scale, d.inten_intercept) = (whole.inten_scale, whole.inten_intercept);
            d.inten_scale_philips = whole.inten_scale_philips;
            (d.rwv_intercept, d.rwv_scale) = (whole.rwv_intercept, whole.rwv_scale);
            let its: Vec<usize> = (0..n).filter(|&v| parts[v] == wanted).collect();
            let v = its[0];
            d.te = te(v);
            d.tr = frames.tr.get(v).copied().unwrap_or(0.0);
            d.has_phase = is(&frames.is_phase, v);
            d.has_real = is(&frames.is_real, v);
            d.has_imaginary = is(&frames.is_imaginary, v);
            d.trigger_delay_time = f64::from(delay(v));
            d.has_magnitude = false;
            d.echo_num = echoes[v];
            d.is_scale_varies_enh = false;
            if whole.is_scale_varies_enh {
                self.scales_of_part(i, &its, slices, frames, &mut own);
            }
            if wanted > 1 {
                self.headers[i].csa.num_dti = 0; // the gradients belong to the first part
            }
            let part = Part { of: &parts, wanted };
            let ended = self.one_image(order.clone(), &own, Some(part));
            if ended != DONE {
                status = ended;
            }
        }
        status
    }

    /// The scales of the slices of volumes `its`.
    fn scales_of_part(
        &mut self,
        i: usize,
        its: &[usize],
        slices: usize,
        frames: &Volumes,
        own: &mut Volumes,
    ) {
        let slices_of = |v: usize| (v * slices)..((v + 1) * slices);
        let of = |list: &[f32]| -> Vec<f32> {
            let all = its.iter().flat_map(|&v| slices_of(v));
            all.map(|k| list.get(k).copied().unwrap_or(0.0)).collect()
        };
        let lists = [
            &frames.inten_scale,
            &frames.inten_intercept,
            &frames.inten_scale_philips,
            &frames.rwv_intercept,
            &frames.rwv_scale,
        ]
        .map(|list| of(list));
        let varies = |list: &[f32]| list.iter().any(|&v| v != list[0]);
        let [scale, inter, philips, rwv_inter, rwv_scale] = &lists;
        let d = &mut self.headers[i];
        d.is_scale_varies_enh = [scale, inter, philips].into_iter().any(|l| varies(l));
        if let Some(&first) = scale.first() {
            d.inten_scale = first;
            d.inten_intercept = inter[0];
            d.inten_scale_philips = philips[0];
            d.rwv_intercept = f64::from(rwv_inter[0]);
            d.rwv_scale = f64::from(rwv_scale[0]);
        }
        // The file is read whole and its volumes chosen after; the original puts the part's scales
        // before the others all the same, where other volumes' slices are.
        let moved = its.iter().enumerate().any(|(to, &from)| to != from);
        if d.is_scale_varies_enh && moved {
            self.notices.add(
                &defects::DCM_50,
                "slices of their own scale in the images of one file",
            );
        }
        if self.notices.reproduce() {
            let own = [
                &mut own.inten_scale,
                &mut own.inten_intercept,
                &mut own.inten_scale_philips,
                &mut own.rwv_intercept,
                &mut own.rwv_scale,
            ];
            for (own, list) in own.into_iter().zip(&lists) {
                let n = list.len().min(own.len());
                own[..n].copy_from_slice(&list[..n]);
            }
        }
    }

    /// `-i y`: whether the series is left out, and why.
    fn ignored(&mut self, order: &[usize]) -> bool {
        let i = order[0];
        let d = &self.headers[i];
        if !self.options.ignore_derived {
            return false;
        }
        let kinds = ["tfl2d1", "fl3d1_ns", "fl2d1"];
        let name = d.sequence_name.as_bytes();
        let localizer = d.is_localizer
            || kinds.iter().any(|kind| {
                name.split_first()
                    .is_some_and(|(c, rest)| b"_*".contains(c) && rest == kind.as_bytes())
            });
        let what = if d.is_derived {
            text!["derived image(s)"]
        } else if localizer {
            text!["localizer (sequence '", &d.sequence_name, "')"]
        } else if order.len() < 2 && d.csa.mosaic_slices < 2 && d.xyz_dim[3] < 2 {
            text!["2D image"]
        } else {
            return false;
        };
        let line = text![
            "Ignoring ",
            &what,
            " of series ",
            d.series_num,
            " ",
            self.path(i),
            "\n"
        ];
        self.log.out(line);
        true
    }

    /// The series' number as `-n` knows it.
    fn number(&self, i: usize, part: Option<Part>) -> (f64, Option<i32>) {
        let d = &self.headers[i];
        let mut decimal = part.map_or(-1, |p| p.wanted);
        if d.echo_num > 1 && decimal <= 0 {
            decimal = d.echo_num + 1;
        }
        let mut number = f64::from(d.series_uid_crc);
        if decimal > 0 {
            number += (f64::from(decimal) - 1.0) / 10.0;
        }
        (number, (decimal >= 0).then_some(decimal - 1))
    }

    fn chosen(&self, i: usize, part: Option<Part>) -> bool {
        match &self.options.which {
            Which::These(numbers) if self.options.prefs.freesurfer => {
                let number = f64::from(self.headers[i].series_uid_crc);
                numbers.first().is_some_and(|&n| same_number(n, number))
            }
            Which::These(numbers) => {
                let (number, _) = self.number(i, part);
                numbers.iter().any(|&n| same_number(n, number))
            }
            _ => true,
        }
    }

    /// One image of the files `order` (`saveDcm2NiiCore`).
    fn one_image(&mut self, mut order: Vec<usize>, frames: &Volumes, part: Option<Part>) -> i32 {
        let options = self.options;
        let (verbose, freesurfer) = (self.verbose(), options.prefs.freesurfer);
        let mut varies = order.len() > 1 && scales_vary(&order, &self.headers);
        let i = order[0];
        let last = order[order.len() - 1];
        let d = &self.headers[i];
        if d.patient_orient.len() < 3 {
            self.log.warning(text![
                "Patient Position (0018,5100) not specified (issue 642).\n"
            ]);
        }
        if d.is_quadruped {
            self.log.warning(text![
                "Anatomical Orientation Type (0010,2210) is QUADRUPED: rotate coordinates accordingly (issue 642)\n"
            ]);
        }
        let several = order.len() > 1 || d.xyz_dim[3] > 1;
        if several && (d.modality == Modality::Ct || d.is_x_ray || d.gantry_tilt > 0.0) {
            let mut last = last;
            if self.notices.fix() && same_place(d, &self.headers[last]) {
                // Files in no order: the farthest slice tells more than one at the first one's place.
                let away = |k: usize| signed_distance(d, &self.headers[k]).abs();
                let farther = |a: usize, b: usize| if away(b) > away(a) { b } else { a };
                last = order.iter().copied().fold(last, farther);
            }
            let ends = [d, &self.headers[last]];
            let tilt = gantry_tilt(ends, self.notices.fix(), verbose, &mut self.log);
            self.headers[i].gantry_tilt = tilt;
            if tilt.is_nan() {
                return FAILED;
            }
            // The other files keep what they tell of the tilt (often nothing), so the distances the
            // original measures from them are another kind.
            let other = |&k: &usize| !nearly(self.headers[k].gantry_tilt.abs(), tilt.abs());
            if order.iter().any(other) {
                self.notices.add(
                    &defects::DCM_58,
                    "a gantry's tilt that the files do not tell",
                );
                if self.notices.fix() {
                    for &k in &order {
                        self.headers[k].gantry_tilt = tilt;
                    }
                }
            }
        }
        let d = &self.headers[i];
        if d.is_private_creator_remap {
            self.log.warning(text![
                "PrivateCreator remapping detected. DICOMs are not archival quality (issue 435).\n"
            ]);
        }
        varies |= d.is_scale_varies_enh;
        if d.is_xa10a && d.csa.mosaic_slices < 0 {
            self.log.out(text![
                "Siemens XA10 Mosaics are not primary images and lack vital data.\n"
            ]);
            self.log.out(text![
                " See https://github.com/rordenlab/dcm2niix/issues/236\n"
            ]);
        }
        if self.ignored(&order) {
            return DONE;
        }
        let d = &self.headers[i];
        if d.manufacturer == Manufacturer::Unknown {
            self.log.warning(text![
                "Unable to determine manufacturer (0008,0070), so conversion is not tuned for vendor.\n"
            ]);
        }
        // Philips' precise values: every file has its own scale, which its voxels take as they are read.
        let mut as_told = None;
        if let Some(scales) = self.precise_scales(&order) {
            varies = true;
            as_told = Some((order.clone(), self.exchange_scales(&order, &scales)));
        }
        let precise = as_told.is_some();
        let d = &self.headers[i];
        let read = read_image(&self.files[i], d, Some(frames), varies, &options.prefs);
        let first = (i, read.messages.clone());
        self.log.extend(read.messages);
        self.notices.extend(read.notices);
        if verbose {
            self.log
                .out(text!["Converting ", shown(&self.files[i]), "\n"]);
        }
        let Some(Image { header, voxels }) = read.image else {
            return FAILED;
        };
        let mut h = header;
        if !options.comment.is_empty() {
            h.aux_file = [0; 24];
            let comment = options.comment.as_bytes();
            let n = comment.len().min(23);
            h.aux_file[..n].copy_from_slice(&comment[..n]);
        }
        if freesurfer {
            self.log
                .out(text!["load Image ", shown(&self.files[i]), "\n"]);
        }
        let mut stack = Stacked::default();
        let mut voxels = voxels;
        if order.len() > 1 {
            if let Err(status) = self.arrange(&mut order, &mut h, &mut stack) {
                return status;
            }
            if order.len() > 1 {
                let one = Image {
                    header: h.clone(),
                    voxels,
                };
                let Some(all) = self.stack(&order, one, varies, frames, first) else {
                    return FAILED;
                };
                voxels = all;
            }
            if h.dim[4] > 1 {
                let ends = [order[0], order[order.len() - 1]].map(|i| &self.headers[i]);
                check_order(ends[0], ends[1], &mut self.log);
            }
        }
        if let Some((files, scales)) = as_told {
            self.exchange_scales(&files, &scales);
        }
        let made = Made {
            order,
            image: Image { header: h, voxels },
            varies,
            precise,
            stack,
        };
        self.finish(made, frames, part)
    }
}

impl Work<'_> {
    /// Philips' precise scale of every file, where they differ (the original applies the shown scale
    /// of each file and then, to all, the precise one of the first; DCM-57).
    fn precise_scales(&mut self, order: &[usize]) -> Option<Vec<[f32; 2]>> {
        let its = || order.iter().map(|&i| &self.headers[i]);
        let philips = |d: &DicomHeader| {
            d.manufacturer == Manufacturer::Philips
                && !d.is_scale_varies_enh
                && d.inten_scale_philips != 0.0
        };
        if !self.options.philips_precise || !its().all(philips) {
            return None;
        }
        let scales: Vec<[f32; 2]> = its().map(reshape::precise).collect();
        let shown = |d: &DicomHeader| [d.inten_scale, d.inten_intercept];
        let first = [scales[0], shown(&self.headers[order[0]])];
        let vary = its().zip(&scales).any(|(d, s)| [*s, shown(d)] != first);
        if !vary {
            return None;
        }
        self.notices.add(
            &defects::DCM_57,
            "a Philips series whose files have scales of their own",
        );
        self.notices.fix().then_some(scales)
    }

    /// Gives files other scales; those they had.
    fn exchange_scales(&mut self, files: &[usize], scales: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let exchange = |(&i, to): (&usize, &[f32; 2])| {
            let d = &mut self.headers[i];
            let had = [d.inten_scale, d.inten_intercept];
            [d.inten_scale, d.inten_intercept] = *to;
            had
        };
        files.iter().zip(scales).map(exchange).collect()
    }
}

/// An image whose voxels are read.
struct Made {
    order: Vec<usize>,
    image: Image,
    /// Its values are floats with every file's own scale applied.
    varies: bool,
    /// ... Philips' precise one.
    precise: bool,
    stack: Stacked,
}

/// What the order of a series' files tells beside it.
#[derive(Default)]
struct Stacked {
    times: VolumeTimes,
    /// How many volumes the files' numbers and places tell.
    volumes: i32,
    /// Each slice's distance from the first, where they are not even.
    uneven: Option<Vec<f32>>,
}

/// Numbers from 1 on: a volume has the number of the last one before it that is its like.
fn numbered(n: usize, alike: impl Fn(usize, usize) -> bool) -> Vec<i32> {
    let mut numbers = vec![1; n];
    let mut most = 1;
    for i in 1..n {
        let before = (0..i).rev().find(|&j| alike(i, j));
        numbers[i] = before.map_or_else(
            || {
                most += 1;
                most
            },
            |j| numbers[j],
        );
    }
    numbers
}

impl Work<'_> {
    /// Sets how many slices and volumes the image has.
    fn sizes(&mut self, h: &mut NiftiHeader, sizes: &[(usize, usize)]) -> Result<(), i32> {
        for &(axis, n) in sizes {
            if i16::try_from(n).is_err() {
                self.notices.add(
                    &defects::DCM_36,
                    format!("an image of {n} slices or volumes"),
                );
                if self.notices.fix() {
                    self.log.error(text![
                        "NIfTI holds at most 32767 voxels in a direction: ",
                        n,
                        " slices or volumes cannot be kept\n"
                    ]);
                    return Err(FAILED);
                }
            }
            h.dim[axis] = n as i16;
            if axis > 3 {
                h.dim[0] = axis as i16;
            }
        }
        Ok(())
    }

    /// Finds the order of the files in the image and its sizes.
    fn arrange(
        &mut self,
        order: &mut Vec<usize>,
        h: &mut NiftiHeader,
        stack: &mut Stacked,
    ) -> Result<(), i32> {
        let i = order[0];
        let delay = self.headers[order[order.len() - 1]].trigger_delay_time
            - self.headers[i].trigger_delay_time;
        let d = &mut self.headers[i];
        if delay > 0.0 && d.asl_flags == 0 {
            d.trigger_delay_time = delay;
        }
        if d.gantry_tilt != 0.0 {
            self.log.warning(text![
                "Note these images have gantry tilt of ",
                g(d.gantry_tilt),
                " degrees (manufacturer ID = ",
                d.manufacturer as i32,
                ")\n"
            ]);
        }
        if h.dim[3] >= 2 {
            let axis = if h.dim[4] < 2 { 4 } else { 5 };
            self.sizes(h, &[(axis, order.len())])?;
        } else {
            self.of_slices(order, h, stack)?;
        }
        let d = &self.headers[order[0]];
        let toshiba = [Manufacturer::Toshiba, Manufacturer::Canon].contains(&d.manufacturer);
        if toshiba && d.csa.num_dti < 1 && order.len() > 1 && h.dim[4] > 1 {
            // No b-value in the volumes without weighting, and those come first.
            let told = |&i: &usize| self.headers[i].csa.num_dti > 0;
            if order[1..].iter().any(told) {
                self.headers[order[0]].csa.num_dti = 1;
            }
        }
        Ok(())
    }

    /// Siemens' CT scanners append a slice that someone drew on (`siemensCtKludge`).
    fn without_drawings(&mut self, order: &mut Vec<usize>) {
        let first = &self.headers[order[0]];
        if order.len() < 2 || first.manufacturer != Manufacturer::Siemens || !same(first.tr, 0.0) {
            return;
        }
        let mut before = 0.0;
        for (n, &i) in order.iter().enumerate().skip(1) {
            let d = distance(first, &self.headers[i]);
            if !same(d, 0.0) && d < before {
                // A drawing lies where a slice lies already: some places have more files than others.
                let place = |k: usize| &self.headers[k];
                let at = |k: usize| {
                    order
                        .iter()
                        .filter(|&&e| same_place(place(e), place(k)))
                        .count()
                };
                if order.iter().all(|&k| at(k) == at(order[0])) {
                    self.notices.add(
                        &defects::DCM_60,
                        "a series of a Siemens scanner without repetition time, its slices in no order",
                    );
                    if self.notices.fix() {
                        return;
                    }
                }
                self.log.out(text![
                    "Slices skipped: image position not sequential, admonish your vendor (Siemens OOG?)\n"
                ]);
                order.truncate(n);
                return;
            }
            before = d;
        }
    }

    /// How many volumes the files of one slice each make (`h`'s sizes).
    fn count_volumes(&mut self, order: &[usize], h: &mut NiftiHeader) -> Result<i32, i32> {
        let n = order.len() as i32;
        let i = order[0];
        let first = &self.headers[i];
        let again = order.iter().map(|&k| &self.headers[k]);
        let again = again.filter(|d| same_place(first, d)).count() as i32;
        let mut volumes = 1;
        let conflict = first.locations_in_acquisition_conflict;
        if conflict > 0 && n % conflict == 0 {
            // GE's three counts of slices disagree: the one that fits the places is right.
            volumes = again;
            if volumes == n / conflict {
                self.log.out(text![
                    "Resolved discrepancy between tags (0020,1002; 0021,104F; 0054,0081)\n"
                ]);
                self.headers[i].locations_in_acquisition = conflict;
            }
        }
        let d = &self.headers[i];
        let slices = d.locations_in_acquisition;
        if n > 1 && volumes == 1 && slices > 0 {
            if n % slices == 0 {
                volumes = n / slices;
            } else {
                self.log.out(text![
                    "DICOM images may be missing, expected ",
                    slices,
                    " spatial locations per volume, but found ",
                    n,
                    " slices.\n"
                ]);
            }
        }
        if volumes < 2 && again > 0 {
            volumes = again;
        }
        if volumes > again && d.manufacturer == Manufacturer::Ge && d.z_thick > d.xyz_mm[3] {
            let between = (d.z_thick / d.xyz_mm[3]).round() as i32;
            if between > 1 {
                volumes = again;
                self.headers[i].interp_3d = between;
            }
        }
        let d = &self.headers[i];
        if volumes != again && !d.is_derived {
            self.log.warning(text![
                "Expected ",
                volumes,
                " volumes but found spatial position repeats ",
                again,
                " times.\n"
            ]);
        }
        let size = |n: i32| usize::try_from(n).unwrap_or(0);
        if volumes > 1 && n / volumes > 1 && n % volumes == 0 {
            self.sizes(h, &[(3, size(n / volumes)), (4, size(volumes))])?;
            if slices > 0 && slices != i32::from(h.dim[3]) {
                self.log.out(text![
                    "DICOM images may be missing, expected ",
                    slices,
                    " spatial locations per volume, but found ",
                    i32::from(h.dim[3]),
                    ".\n"
                ]);
            }
        } else if self.headers[i].is_xa10a && n > volumes && volumes > 1 {
            volumes -= 1;
            self.sizes(h, &[(3, size(n / volumes)), (4, size(volumes))])?;
            if volumes > 1 && n != volumes {
                self.log.out(text![
                    "Slice positions repeated, but number of slices (",
                    n,
                    ") not divisible by number of repeats (",
                    volumes,
                    "): converting only complete volumes.\n"
                ]);
            }
        } else {
            self.sizes(h, &[(3, size(n))])?;
            if volumes > 1 && n != volumes {
                self.log.out(text![
                    "Slice positions repeated, but number of slices (",
                    n,
                    ") not divisible by number of repeats (",
                    volumes,
                    "): missing images?\n"
                ]);
                if slices > 0 {
                    self.log
                        .out(text!["Hint: expected ", slices, " locations\n"]);
                }
            }
        }
        Ok(volumes)
    }

    fn follow(&mut self, order: &mut [usize], h: &NiftiHeader) -> bool {
        let sizes = [h.dim[3], h.dim[4]].map(|n| usize::try_from(n).unwrap_or(0));
        let verbose = self.options.prefs.verbose;
        let log = &mut self.log;
        follow_places(order, sizes, &self.headers, verbose, log, &mut self.notices)
    }

    fn step(&self, order: &[usize]) -> f32 {
        distance(&self.headers[order[0]], &self.headers[order[1]])
    }

    /// Files of one slice each: their volumes, places and times.
    fn of_slices(
        &mut self,
        order: &mut Vec<usize>,
        h: &mut NiftiHeader,
        stack: &mut Stacked,
    ) -> Result<(), i32> {
        self.without_drawings(order);
        stack.volumes = self.count_volumes(order, h)?;
        // The first file speaks for all.
        let has = |f: &dyn Fn(&DicomHeader) -> bool| order.iter().any(|&i| f(&self.headers[i]));
        let coil = has(&|d| d.is_coil_varies);
        let echo = has(&|d| d.is_multi_echo);
        let apart = has(&|d| d.is_non_parallel_slices);
        let phase = has(&|d| d.has_phase);
        let real = has(&|d| d.has_real);
        let imaginary = has(&|d| d.has_imaginary);
        let d = &mut self.headers[order[0]];
        d.is_coil_varies |= coil;
        d.is_multi_echo |= echo;
        d.is_non_parallel_slices |= apart;
        d.has_phase |= phase;
        d.has_real |= real;
        d.has_imaginary |= imaginary;
        let pet = d.modality == Modality::Pt;
        if order.len() > 1 && (pet || d.manufacturer != Manufacturer::Ge) {
            self.volume_times(order, h, stack);
        }
        if order.len() < 2 {
            return Ok(());
        }
        let mut step = self.step(order);
        if !same(step, 0.0) && !self.follow(order, h) {
            step = self.step(order);
        }
        let mut varies = uneven(order, &self.headers, step);
        if h.dim[4] < 2 && varies {
            self.uneven_slices(order, h, stack, &mut step, &mut varies)?;
        }
        let maker = self.headers[order[0]].manufacturer;
        let swaps = [
            Manufacturer::Unknown,
            Manufacturer::Ge,
            Manufacturer::Philips,
        ];
        if h.dim[4] > 0 && varies && step == 0.0 && swaps.contains(&maker) {
            let sizes = [h.dim[3], h.dim[4]].map(|n| usize::try_from(n).unwrap_or(0));
            slices_first(order, sizes[0], sizes[1]);
            step = self.step(order);
            if self.verbose() {
                self.log.out(text![
                    "Swizzling 3rd and 4th dimensions (XYTZ -> XYZT), assuming interslice distance is ",
                    crate::message::F(f64::from(step)),
                    "\n"
                ]);
            }
        }
        if self.mend_volumes(order, h) {
            step = self.step(order);
            varies = uneven(order, &self.headers, step);
        }
        if step == 0.0 && !varies {
            self.log.warning(text![
                "All images appear to be a single slice - please check slice/vector orientation\n"
            ]);
            self.sizes(h, &[(3, 1), (4, order.len())])?;
        }
        if step > 0.0 && !nearly(step, h.pixdim[3]) {
            h.pixdim[3] = step;
        }
        self.headers[order[0]].xyz_mm[3] = step;
        Ok(())
    }

    /// Whether every volume has the slices of the first in the same order; where it has not, though
    /// each place has as many files as there are volumes, the files are put so (the original writes the
    /// image with its volumes mixed; DCM-59).
    fn mend_volumes(&mut self, order: &mut [usize], h: &NiftiHeader) -> bool {
        const APART: f32 = 0.1; // mm
        let [slices, volumes] = [h.dim[3], h.dim[4]].map(|n| usize::try_from(n).unwrap_or(0));
        if slices < 2 || volumes < 2 || slices * volumes != order.len() {
            return false;
        }
        let first = &self.headers[order[0]];
        let place = |&i: &usize| signed_distance(first, &self.headers[i]);
        let places: Vec<f32> = order.iter().map(place).collect();
        if places.iter().any(|p| p.is_nan()) {
            return false;
        }
        let mut sorted: Vec<usize> = (0..order.len()).collect();
        sorted.sort_by(|&a, &b| places[a].total_cmp(&places[b]));
        let mut of_place: Vec<Vec<usize>> = Vec::new();
        let mut before = f32::NEG_INFINITY;
        for k in sorted {
            if places[k] - before > APART {
                of_place.push(Vec::new());
            }
            before = places[k];
            if let Some(its) = of_place.last_mut() {
                its.push(k);
            }
        }
        if of_place.len() != slices || of_place.iter().any(|its| its.len() != volumes) {
            return false;
        }
        let whole = |k: usize| k % slices;
        let kept = of_place
            .iter()
            .all(|its| its.iter().all(|&k| whole(k) == whole(its[0])));
        let slice = |z: usize| whole(of_place[z][0]);
        let rises = (0..slices).all(|z| slice(z) == z);
        let falls = (0..slices).all(|z| slice(z) == slices - 1 - z);
        if kept && (rises || falls) {
            return false;
        }
        self.notices.add(
            &defects::DCM_59,
            "volumes whose slices are not told apart by their numbers",
        );
        if self.notices.reproduce() {
            return false;
        }
        let was = order.to_vec();
        for (z, its) in of_place.iter_mut().enumerate() {
            let time = |k: usize| {
                let d = &self.headers[was[k]];
                (d.acquisition_date, d.acquisition_time)
            };
            its.sort_by(|&a, &b| {
                let ((da, ta), (db, tb)) = (time(a), time(b));
                let number = |k: usize| self.headers[was[k]].image_num;
                let by = da.total_cmp(&db).then(ta.total_cmp(&tb));
                by.then(number(a).cmp(&number(b))).then(a.cmp(&b))
            });
            for (v, &k) in its.iter().enumerate() {
                order[v * slices + z] = was[k];
            }
        }
        true
    }

    /// The times between volumes, and the repetition time they tell.
    fn volume_times(&mut self, order: &mut [usize], h: &mut NiftiHeader, stack: &mut Stacked) {
        let d = &self.headers[order[0]];
        let pet = d.modality == Modality::Pt;
        let philips = d.manufacturer == Manufacturer::Philips;
        if (pet && d.frame_reference_time >= 0.0) || philips {
            self.follow(order, h);
        }
        let i = order[0];
        let d = &self.headers[i];
        let first = order.iter().map(|&k| &self.headers[k]);
        let volumes: Vec<&DicomHeader> = first.filter(|v| same_place(d, v)).collect();
        let times = &mut stack.times;
        times.duration = volumes.iter().map(|v| v.frame_duration).collect();
        times.reference = volumes.iter().map(|v| v.frame_reference_time).collect();
        let steps = Steps::of(volumes.iter().copied());
        let mut told = None;
        if steps.volumes > 1 && steps.whole > 0.0 {
            let mut tr = (f64::from(steps.whole) / (steps.volumes as f64 - 1.0)) as f32;
            let other = |tr: f32| (tr - h.pixdim[4]).abs() > TOLERANCE_S;
            if other(tr) {
                if d.number_of_averages > 1.0 {
                    tr /= d.number_of_averages;
                }
                if other(tr) {
                    told = Some(tr);
                }
            }
        }
        if d.asl_flags != 0 {
            times.trigger = volumes.iter().map(|v| v.trigger_delay_time).collect();
        }
        let vary = steps.most - steps.least > TOLERANCE_S;
        let mut onsets = Vec::new();
        if vary {
            let since = volumes.iter().map(|v| super::times::between(d, v) as f32);
            onsets = since.collect();
            times.decay = volumes.iter().map(|v| v.decay_factor).collect();
        }
        if let Some(tr) = told {
            let reported = h.pixdim[4];
            if reported > 0.0 {
                self.log.warning(text![
                    "Discrepancy between reported (",
                    g(reported),
                    "s) and estimated (",
                    g(tr),
                    "s) repetition time (issue 560).\n"
                ]);
            }
            if d.is_ir && !philips {
                times.inversion = reported;
            } else {
                times.excitation = reported;
            }
            h.pixdim[4] = tr;
            self.headers[i].tr = (f64::from(tr) * 1000.0) as f32;
        }
        if vary {
            self.log.warning(text!["Seconds between volumes varies\n"]);
            if pet {
                h.pixdim[4] = 0.0;
            } else {
                times.decay.clear();
            }
            if self.verbose() {
                let mut line = text![" OnsetTime = ["];
                for t in &onsets {
                    line.extend(text![" ", g(*t)]);
                }
                line.extend(b" ]\n");
                self.log.out(line);
            }
            times.onset = onsets;
        }
    }

    /// Slices at uneven distances: another order may help; what NIfTI cannot say is kept for an
    /// image of even slices.
    fn uneven_slices(
        &mut self,
        order: &mut [usize],
        h: &mut NiftiHeader,
        stack: &mut Stacked,
        step: &mut f32,
        varies: &mut bool,
    ) -> Result<(), i32> {
        let mut at = places(order, &self.headers);
        self.log.warning(text![
            "Interslice distance varies in this volume (incompatible with NIfTI format).\n"
        ]);
        if self.verbose() {
            let mut line = text![
                "Dimensions ",
                i32::from(h.dim[1]),
                " ",
                i32::from(h.dim[2]),
                " ",
                i32::from(h.dim[3]),
                " ",
                i32::from(h.dim[4]),
                " nAcq ",
                stack.volumes,
                " nConvert ",
                order.len(),
                "\n Distance from first slice:\ndx=[0"
            ];
            for d in &at[1..] {
                line.extend(text![" ", g(*d)]);
            }
            line.extend(b"]\n");
            self.log.out(line);
        }
        let (mut back, repeats) = if order.len() > 2 {
            turns_back(&at)
        } else {
            (false, 1)
        };
        let mut known = true;
        if back && repeats == 1 {
            self.follow(order, h);
            *step = self.step(order);
            h.pixdim[3] = *step;
            *varies = uneven(order, &self.headers, *step);
            at = places(order, &self.headers);
            back = order.len() > 2 && turns_back(&at).0;
            if !*varies {
                self.log.out(text![
                    "Slice re-ordering resolved inter-slice distance variability.\n"
                ]);
                known = false;
            }
        }
        if back {
            self.log.out(text![
                "Unable to equalize slice distances: slice order not consistently ascending.\n"
            ]);
            self.log.out(text![
                "First spatial position repeated ",
                repeats,
                " times\n"
            ]);
            self.log.error(text![
                " Recompiling with '-DmyInstanceNumberOrderIsNotSpatial' might help.\n"
            ]);
            return Err(FAILED);
        }
        stack.uneven = known.then_some(at);
        let numbers: Vec<i32> = order.iter().map(|&i| self.headers[i].image_num).collect();
        let (first, last) = (numbers[0], numbers[numbers.len() - 1]);
        let n = order.len() as i32;
        let range = first.abs_diff(last) as i32 + 1;
        if range > 1 && range != n {
            let slices = self.headers[order[0]].locations_in_acquisition;
            if slices > 0 && n % slices != 0 {
                self.log.error(text![
                    "Missing images. Found ",
                    n,
                    " images, expected ",
                    slices,
                    " slices per volume and instance number (0020,0013) ranges from ",
                    first,
                    " to ",
                    last,
                    "\n"
                ]);
            } else {
                self.log.warning(text![
                    "Missing images? Expected ",
                    n,
                    " images, but instance number (0020,0013) ranges from ",
                    first,
                    " to ",
                    last,
                    "\n"
                ]);
            }
            if self.verbose() {
                let mut line = text!["instance=["];
                for n in numbers {
                    line.extend(text![" ", n]);
                }
                line.extend(b"]\n");
                self.log.out(line);
            }
        }
        Ok(())
    }
}

/// One file's voxels in their place, or why they are not there.
struct Loaded {
    messages: Messages,
    notices: Vec<Notice>,
    /// `Err`: nothing was read; or what does not fit.
    fits: Result<bool, ()>,
}

impl Work<'_> {
    /// Reads all files into one image: every file once, side by side, straight into its place.
    fn stack(
        &mut self,
        order: &[usize],
        one: Image,
        varies: bool,
        frames: &Volumes,
        first: (usize, Messages),
    ) -> Option<Vec<u8>> {
        let size = one.voxels.len();
        let bytes = size.checked_mul(order.len())?;
        if Vec::<u8>::new().try_reserve_exact(bytes).is_err() {
            self.log.error(text![
                "Not enough memory for an image of ",
                bytes,
                " bytes\n"
            ]);
            return None;
        }
        let mut all = vec![0; bytes]; // pages the system clears when they are first written
        let (headers, files, options) = (&self.headers, self.files, self.options);
        let h = &one.header;
        let alike =
            |d: &NiftiHeader| (d.dim[1], d.dim[2], d.bitpix) == (h.dim[1], h.dim[2], h.bitpix);
        let load = |i: usize, place: &mut [u8]| -> Loaded {
            if i == first.0 {
                place.copy_from_slice(&one.voxels);
                return Loaded {
                    messages: first.1.clone(),
                    notices: Vec::new(),
                    fits: Ok(true),
                };
            }
            let (d, frames, prefs) = (&headers[i], Some(frames), &options.prefs);
            if image_bytes(d, varies, prefs) == Some(size) {
                let (header, messages, notices) =
                    read_image_into(&files[i], d, frames, varies, prefs, place);
                return Loaded {
                    messages,
                    notices,
                    fits: header.map(|h| alike(&h)).ok_or(()),
                };
            }
            let read = read_image(&files[i], d, frames, varies, prefs);
            let mut out = Loaded {
                messages: read.messages,
                notices: read.notices,
                fits: read
                    .image
                    .as_ref()
                    .map(|image| alike(&image.header))
                    .ok_or(()),
            };
            if let (Some(image), Ok(true)) = (read.image, out.fits) {
                // As many voxels in a slice, other slices or volumes.
                let mut notices = Notices::new(prefs.defects);
                notices.add(
                    &defects::DCM_51,
                    format!(
                        "a file of {} bytes among files of {size}",
                        image.voxels.len()
                    ),
                );
                out.fits = Ok(notices.reproduce());
                out.notices.extend(notices.into_vec());
                let n = image.voxels.len().min(size);
                place[..n].copy_from_slice(&image.voxels[..n]);
            }
            out
        };
        let loaded: Vec<Loaded> = all
            .par_chunks_exact_mut(size.max(1))
            .zip(order)
            .map(|(place, &i)| load(i, place))
            .collect();
        for (n, (file, &i)) in loaded.into_iter().zip(order).enumerate() {
            self.log.extend(file.messages);
            self.notices.extend(file.notices);
            match file.fits {
                Ok(true) => {}
                Err(()) => return None,
                Ok(false) => {
                    self.log.error(text![
                        "Image dimensions differ ",
                        shown(&files[order[0]]),
                        " ",
                        shown(&files[i])
                    ]);
                    return None;
                }
            }
            if options.prefs.freesurfer && options.prefs.verbose != 0 {
                self.log
                    .out(text!["load Image #", n, " ", shown(&files[i]), "\n"]);
            }
        }
        (size > 0 || order.is_empty()).then_some(all)
    }
}

impl Work<'_> {
    /// Turns the image, writes it and what belongs beside it.
    fn finish(&mut self, made: Made, frames: &Volumes, part: Option<Part>) -> i32 {
        let options = self.options;
        let prefs = &options.prefs;
        let (verbose, freesurfer) = (self.verbose(), prefs.freesurfer);
        let Made {
            order,
            image,
            varies,
            precise,
            stack,
        } = made;
        let Image {
            header: mut h,
            mut voxels,
        } = image;
        let i = order[0];
        let last = order[order.len() - 1];
        let path = self.files[i].clone();
        let level = prefs.verbose;
        let wanted = guess::guess(
            &mut self.headers[i],
            &path,
            order.len(),
            level,
            &mut self.log,
        );
        if options.ignore_derived && !wanted {
            let line = text![
                "Ignoring derived image(s) of series ",
                self.headers[last].series_num,
                " ",
                self.path(last),
                "\n"
            ];
            self.log.out(line);
            return DONE;
        }
        let mut direction = Timing {
            headers: &mut self.headers,
            files: &order,
            path: &path,
            options,
            log: &mut self.log,
        }
        .find(&mut h);
        if self.headers[i].gantry_tilt != 0.0 {
            self.along_the_bed(&order, &mut h, stack.uneven.is_some());
        }
        let d = &mut self.headers[i];
        let told = d.csa.series_header_offset > 0 && d.csa.series_header_length > 0;
        if d.protocol_name.is_empty() && d.manufacturer == Manufacturer::Siemens && told {
            // A name that was taken out of its element stays in Siemens' own header.
            let mut name = protocol::siemens(&path, d, &mut self.log).protocol_name;
            name.truncate(crate::text::ROOM - 1);
            d.protocol_name = name;
        }
        let chosen = self.chosen(i, part);
        let mut conflict = options.conflict;
        if conflict == super::Conflict::Overwrite && (!chosen || options.which == Which::List) {
            self.notices.add(
                &defects::DCM_52,
                "-n with -w 1: a series that is not converted",
            );
            if self.notices.fix() {
                conflict = super::Conflict::AddLetter;
            }
        }
        let name = file_name(&self.headers[i], options, self.parent, &mut self.log);
        let Some(at) = self.output.place(&name.name, conflict, &mut self.log) else {
            return FAILED;
        };
        if !chosen {
            return DONE;
        }
        if let Some(part) = part.filter(|_| h.dim[4] > 1) {
            let volume = voxels.len() / part.of.len().max(1);
            let its = (0..part.of.len()).filter(|&v| part.of[v] == part.wanted);
            let mut kept = 0;
            for v in its {
                voxels.copy_within(v * volume..(v + 1) * volume, kept * volume);
                kept += 1;
            }
            if kept < 1 {
                self.log
                    .error(text!["Series ", part.wanted, " does not exist\n"]);
                return FAILED;
            }
            voxels.truncate(kept * volume);
            if kept < 2 {
                h.dim[0] = 3;
            }
            h.dim[4] = kept as i16;
        }
        // (Files beyond the last whole volume of an XA scanner's series.)
        voxels.truncate(h.image_bytes());
        for &k in &order {
            self.headers[k].converted_to_nii = 1;
        }
        if options.which == Which::List {
            let decimal = self.number(i, part).1;
            let decimal = decimal.map_or(String::new(), |n| format!(".{n}"));
            self.log.out(text![
                "\t",
                self.headers[i].series_uid_crc,
                decimal,
                "\t",
                shown(&at),
                "\n"
            ]);
            let line = text![" ", self.path(i), "\n"];
            self.log.out(line);
            return DONE;
        }
        let as_read = h.clone();
        let mut turned = Turned::default();
        if direction < 0 {
            if freesurfer {
                self.log.out(text![
                    "***USING_DCM2NIIXFSWRAPPER***: skip nii_flipZ() when sliceDir < 0 (",
                    options.source_place.as_str(),
                    ")\n"
                ]);
            } else {
                turned.slices = true;
                flip_slices(&mut h, &mut voxels, prefs, &mut self.log);
                direction = direction.abs();
            }
        }
        let volumes = i32::from(h.dim[4]);
        let log = &mut self.log;
        let headers = &mut self.headers;
        let found = gradients::find(&order, headers, frames, volumes, direction, options, log);
        let mut failed = false;
        if let Some(gradients) = &found.gradients {
            let separator = if options.sidecar { ' ' } else { '\t' };
            let done = self.output.gradients(&at, gradients, separator);
            failed |= self.written(&at, done).is_err();
        }
        let d = &mut self.headers[i];
        let mut told = (h.scl_slope, h.scl_inter);
        reshape::philips_scale(
            d,
            &mut told,
            options.philips_precise,
            verbose,
            &mut self.log,
        );
        if !precise {
            (h.scl_slope, h.scl_inter) = told;
        }
        if d.bits_stored == 12 && d.bits_allocated == 16 {
            reshape::twelve_bits(&h, &mut voxels, d.is_signed);
        }
        reshape::range(
            &mut h,
            &mut voxels,
            (options.range16, d.is_signed),
            verbose,
            &mut self.log,
            &mut self.notices,
        );
        let d = &self.headers[i];
        let slices = i32::from(h.dim[3]) * i32::from(h.dim[4]);
        if d.is_xa10a && order.len() > 1 && order.len() as i32 == slices {
            self.log.warning(text![
                "Siemens XA exported as classic not enhanced DICOM (issue 236)\n"
            ]);
        }
        let sizes = [h.dim[1], h.dim[2], h.dim[3], h.dim[4]].map(|n| n.to_string());
        self.log.out(text![
            "Convert ",
            order.len(),
            " DICOM",
            if freesurfer { "" } else { " as " },
            if freesurfer { b"" } else { shown(&at) },
            " (",
            sizes.join("x"),
            ")\n"
        ]);
        if h.dim[3] < 2 && !d.patient_position[0].is_nan() {
            self.log
                .warning(text!["Check that 2D images are not mirrored.\n"]);
        }
        let stacked = d.is_3d_acq && !d.is_epi && h.dim[3] > 1 && h.dim[0] < 4;
        if options.turn_3d && stacked {
            if self.even(stack.uneven.as_deref()) {
                ortho::turn(&mut h, &mut voxels, prefs);
                turned.axes = true;
            }
        } else if options.turn_rows {
            flip_rows(&mut h, &mut voxels, prefs, &mut self.log);
            turned.rows = true;
        } else {
            self.log.out(text![
                "DICOM row order preserved: may appear upside down in tools that ignore spatial transforms\n"
            ]);
        }
        let reversed = [
            GE_EPI_PEPOLAR_REV,
            GE_EPI_PEPOLAR_FWD_REV_FLIP,
            GE_EPI_PEPOLAR_REV_FWD_FLIP,
        ];
        let d = &self.headers[i];
        if reversed.contains(&d.epi_version_ge) {
            flip_image_rows(&h, &mut voxels);
        }
        let tilt = d.gantry_tilt;
        let upright = h.sform();
        let angle = (f64::from(tilt) * std::f64::consts::PI / 180.0) as f32;
        if !nearly(tilt, 0.0) && !nearly(math::cosf(angle), 0.0) {
            self.tilted_place(&mut h);
        }
        to_triplets(&h, &mut voxels);
        if let Some(order) = &found.order {
            let volume = h.slice_bytes() * usize::try_from(h.dim[3]).unwrap_or(1).max(1);
            reshape::sort_volumes(&mut voxels, volume, order);
        }
        if found.computed > 0 {
            if options.ignore_derived {
                self.log.out(text![
                    "Ignoring derived diffusion image(s). Better isotropic and ADC maps can be generated later processing.\n"
                ]);
            } else {
                failed |= self
                    .save(&with(&at, "_ADC"), &h, Cow::Borrowed(&voxels))
                    .is_err();
            }
        }
        failed |= self.overlays(&order, &as_read, &turned, &at).is_err();
        if found.computed > 0 {
            h.dim[4] -= found.computed as i16;
            if h.dim[4] < 2 {
                h.dim[0] = 3;
            }
        }
        if varies {
            self.log.out(text![
                "Saving as 32-bit float (slope, intercept or bits allocated varies).\n"
            ]);
        }
        voxels.truncate(h.image_bytes());
        let d = &self.headers[i];
        let places = stack.uneven;
        let uneven = places.as_deref().filter(|_| !turned.axes);
        let head = d.is_3d_acq && !d.is_epi && h.dim[3] > 1 && h.dim[0] < 4;
        let crop = options.turn_3d && options.crop && head;
        let more = tilt != 0.0 || uneven.is_some() || crop || freesurfer;
        let resampled = d.is_resampled;
        let saved = if more {
            self.save(&at, &h, Cow::Borrowed(&voxels))
        } else {
            self.save(&at, &h, Cow::Owned(std::mem::take(&mut voxels)))
        };
        let mut status = if saved.is_err() { FAILED } else { DONE };
        let mut beside = at.clone();
        if tilt != 0.0 {
            let fix = self.notices.fix();
            if !fix {
                set_matrix(&mut h, &upright, true, prefs, &mut self.log);
            }
            let d = &self.headers[i];
            let (log, notices) = (&mut self.log, &mut self.notices);
            let at_places = places.as_deref();
            let straight = reshape::straighten(&mut h, &voxels, d, at_places, prefs, log, notices);
            if straight.is_some() || !fix {
                beside = with(&at, "_Tilt");
            }
            if let Some(straight) = straight {
                voxels = straight;
                if places.is_none() {
                    // (Its failure is no failure of the series, as in the original.)
                    failed |= self.save_apart(&beside, &h, &voxels).is_err();
                }
            }
        }
        if let Some(places) = uneven {
            if resampled {
                self.log.out(text![
                    "Slice thickness correction skipped: 0008,2111 reports RESAMPLED\n"
                ]);
            } else {
                let (log, notices) = (&mut self.log, &mut self.notices);
                let even = reshape::equal_slices(&h, &voxels, places, log, notices);
                status = FAILED;
                if let Some(even) = even {
                    let path = with(&beside, "_Eq");
                    status = DONE;
                    failed |= self.save_apart(&path, &even.header, &even.voxels).is_err();
                }
            }
        }
        if crop {
            status = FAILED;
            if let Some(head) = reshape::crop(&h, &voxels, prefs, &mut self.log) {
                let path = with(&beside, "_Crop");
                if self.save_apart(&path, &head.header, &head.voxels).is_ok() {
                    status = DONE;
                }
            }
        }
        let whole = freesurfer.then(|| {
            h.vox_offset = 352.0;
            Image { header: h, voxels }
        });
        let header = self.headers[i].clone();
        if header.xyz_dim[0] > 1 {
            status = INCOMPLETE;
        }
        if failed && status == DONE {
            status = FAILED;
        }
        let (endings, gradients) = self.apart(name.endings, found.gradients);
        let series = Series {
            path: at,
            endings,
            begins: self.told.begins + self.before,
            files: order.iter().map(|&i| i + self.before).collect(),
            header,
            times: stack.times,
            gradients,
        };
        self.output.series(series, whole);
        status
    }

    /// The endings and gradients of an image. FreeSurfer's build never clears them between the images of
    /// one file: a second echo's ending is `_e1_e2`, a phase image has the magnitude's gradients
    /// (DCM-61).
    fn apart(
        &mut self,
        endings: String,
        gradients: Option<Gradients>,
    ) -> (String, Option<Gradients>) {
        if !self.options.prefs.freesurfer {
            return (endings, gradients);
        }
        let told = &mut self.told;
        if !told.endings.is_empty() || (told.gradients.is_some() && gradients.is_none()) {
            self.notices.add(
                &defects::DCM_61,
                "several images from one file, for FreeSurfer",
            );
        }
        if self.notices.fix() {
            told.endings.clone_from(&endings);
            told.gradients.clone_from(&gradients);
            return (endings, gradients);
        }
        told.endings += &endings;
        if gradients.is_some() {
            told.gradients = gradients;
        }
        (told.endings.clone(), told.gradients.clone())
    }

    /// Whether the slices' distances let a 3D image be turned.
    fn even(&mut self, places: Option<&[f32]>) -> bool {
        let Some(places) = places else {
            return true;
        };
        let step = places[1] - places[0];
        let most = (f64::from(step.abs()) * 0.1) as f32;
        let steps = places[1..].windows(2).map(|w| w[1] - w[0]);
        let other = steps.into_iter().find(|d| (step - d).abs() > most);
        if let Some(d) = other {
            self.log.warning(text![
                "Unable to rotate 3D volume: slices not equidistant: ",
                g(step),
                " != ",
                g(d),
                "\n"
            ]);
        }
        other.is_none()
    }

    /// A tilted gantry's slices follow the bed, not the normal of their plane: the matrix's third
    /// column becomes the step from one slice to the next (the original leaves the normal; DCM-55).
    fn along_the_bed(&mut self, order: &[usize], h: &mut NiftiHeader, uneven: bool) {
        self.notices
            .add(&defects::DCM_55, "an image of a tilted gantry");
        let n = usize::try_from(h.dim[3]).unwrap_or(0);
        if self.notices.reproduce() || n < 2 {
            return;
        }
        let d = &self.headers[order[0]];
        let first = d.patient_position;
        let one_slice = d.xyz_dim[3] < 2;
        let last = match order.get(n - 1) {
            Some(&i) if one_slice => self.headers[i].patient_position,
            _ => d.patient_position_last,
        };
        let whole = [1, 2, 3].map(|k| last[k] - first[k]);
        let o = &d.orient;
        let normal = unit(cross([o[1], o[2], o[3]], [o[4], o[5], o[6]]));
        let apart = dot(whole, normal).abs();
        if !apart.is_finite() || apart <= 0.0 {
            return;
        }
        if !uneven {
            h.pixdim[3] = apart / (n - 1) as f32;
        }
        let share = h.pixdim[3] / apart;
        let step = [-whole[0], -whole[1], whole[2]].map(|v| v * share);
        [h.srow_x[2], h.srow_y[2], h.srow_z[2]] = step;
    }

    /// The matrix of an image of a tilted gantry, as rows and as a quaternion, which cannot tell a
    /// slant: it has the plane's directions.
    fn tilted_place(&mut self, h: &mut NiftiHeader) {
        if self.notices.fix() {
            let m = h.sform();
            let prefs = &self.options.prefs;
            set_matrix(h, &reshape::upright(&m), false, prefs, &mut self.log);
            [h.srow_x, h.srow_y, h.srow_z] = [m[0], m[1], m[2]];
            return;
        }
        h.srow_y[2] = 0.0;
        h.srow_z[2] = h.pixdim[3];
    }

    /// Tells an image that could not be written (the original does not: DCM-54).
    fn written(&mut self, path: &Path, done: std::io::Result<()>) -> Result<(), ()> {
        done.map_err(|e| {
            self.notices
                .add(&defects::DCM_54, "a file that cannot be written");
            if self.notices.fix() {
                self.log.error(text![
                    "Unable to write ",
                    shown(path),
                    ": ",
                    e.to_string(),
                    "\n"
                ]);
            }
        })
    }

    fn save(&mut self, path: &Path, h: &NiftiHeader, voxels: Cow<'_, [u8]>) -> Result<(), ()> {
        if self.options.volumes_apart {
            return self.save_apart(path, h, &voxels);
        }
        self.save_whole(path, h, voxels)
    }

    fn save_whole(
        &mut self,
        path: &Path,
        h: &NiftiHeader,
        voxels: Cow<'_, [u8]>,
    ) -> Result<(), ()> {
        let mut h = h.clone();
        h.vox_offset = 352.0;
        if h.image_bytes() < 1 {
            self.log
                .out(text!["Error: Image size is zero bytes ", shown(path), "\n"]);
            return Err(());
        }
        let done = self.output.image(path, &h, voxels);
        self.written(path, done)
    }

    /// A file for each volume, numbered from 1 on (`nii_saveNII3D`).
    fn save_apart(&mut self, path: &Path, h: &NiftiHeader, voxels: &[u8]) -> Result<(), ()> {
        let volumes = h.volumes().max(1);
        let mut one = h.clone();
        one.dim[0] = 3;
        one.dim[4..].fill(0);
        one.vox_offset = 352.0;
        let bytes = one.image_bytes();
        let width = volumes.to_string().len();
        for v in 0..volumes {
            let path = with(path, &format!("_{:0width$}", v + 1));
            let volume = &voxels[v * bytes..(v + 1) * bytes];
            if bytes < 1 {
                self.log.out(text![
                    "Error: Image size is zero bytes ",
                    shown(&path),
                    "\n"
                ]);
                return Err(());
            }
            let done = self.output.image(&path, &one, Cow::Borrowed(volume));
            self.written(&path, done)?;
        }
        Ok(())
    }

    /// The regions drawn on a series' slices, each plane an image of its own.
    fn overlays(
        &mut self,
        order: &[usize],
        as_read: &NiftiHeader,
        turned: &Turned,
        at: &Path,
    ) -> Result<(), ()> {
        if !order.iter().any(|&i| self.headers[i].has_overlay) {
            return Ok(());
        }
        let prefs = &self.options.prefs;
        let mut done = Ok(());
        for plane in 0..crate::MAX_OVERLAYS {
            let begin = |i: usize| self.headers[i].overlay_start[plane];
            if !order.iter().any(|&i| begin(i) > 0) {
                continue;
            }
            let mut h = as_read.clone();
            h.dim[0] = 3;
            h.dim[1..4].iter_mut().for_each(|n| *n = (*n).max(1));
            h.dim[4] = 1;
            let volumes = order.len() / usize::try_from(h.dim[3]).unwrap_or(1);
            if order.len() > 1 && volumes > 1 && as_read.slices() == order.len() {
                // The original leaves the regions of a series of several volumes empty.
                self.notices
                    .add(&defects::DCM_56, "regions drawn on several volumes");
                if self.notices.fix() {
                    (h.dim[0], h.dim[4]) = (4, volumes as i16);
                }
            }
            (h.bitpix, h.datatype) = (8, nifti::UINT8);
            (h.scl_inter, h.scl_slope) = (0.0, 1.0);
            let slice = h.slice_bytes();
            let slices = h.slices();
            let mut voxels = vec![0; slice * slices];
            if order.len() == 1 {
                let place = &mut voxels[..];
                overlay(&self.files[order[0]], begin(order[0]), place, &mut self.log);
            } else if order.len() == slices {
                for (&i, place) in order.iter().zip(voxels.chunks_exact_mut(slice)) {
                    if self.headers[i].overlay_start[plane] > 0 {
                        let begin = self.headers[i].overlay_start[plane];
                        overlay(&self.files[i], begin, place, &mut self.log);
                    }
                }
            }
            if turned.slices {
                flip_slices(&mut h, &mut voxels, prefs, &mut self.log);
            }
            if turned.axes {
                ortho::turn(&mut h, &mut voxels, prefs);
            }
            if turned.rows {
                flip_rows(&mut h, &mut voxels, prefs, &mut self.log);
            }
            let path = with(at, &format!("_ROI{}", plane + 1));
            if self.save_whole(&path, &h, Cow::Owned(voxels)).is_err() {
                done = Err(());
            }
        }
        done
    }
}

/// How an image was turned after it was read.
#[derive(Default)]
struct Turned {
    slices: bool,
    axes: bool,
    rows: bool,
}

/// One plane of drawn regions, one bit a pixel, the lowest first.
fn overlay(path: &Path, begin: i32, out: &mut [u8], log: &mut Messages) {
    let bytes = out.len().div_ceil(8);
    let Ok(mut file) = File::open(path) else {
        log.error(text!["Unable to open '", shown(path), "'\n"]);
        return;
    };
    let begin = u64::try_from(begin).unwrap_or(0);
    let len = file.metadata().map_or(0, |m| m.len());
    if len < begin + bytes as u64 {
        log.warning(text![
            "File not large enough to store overlay: ",
            shown(path),
            "\n"
        ]);
        return;
    }
    let mut bits = vec![0; bytes];
    let read = file.seek(SeekFrom::Start(begin));
    if read.and_then(|_| file.read_exact(&mut bits)).is_err() {
        log.warning(text!["loadOverlay fread error."]);
    }
    for (k, v) in out.iter_mut().enumerate() {
        *v = bits[k / 8] >> (k % 8) & 1;
    }
}
