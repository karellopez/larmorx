// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! A series' files as one image, or one for every part of a multi-frame file (`saveDcm2Nii`,
//! `saveDcm2NiiCore`, `nii_dicom_batch.cpp`): what is known before the files are put in order
//! ([`super::arrange`]) and the image is turned and written ([`super::finish`]).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use larmorx_core::defects::{self, Notices};

use super::arrange::Stacked;
use super::order::scales_vary;
use super::output::Output;
use super::place::{gantry_tilt, same_place, signed_distance};
use super::times::check_order;
use super::{Gradients, Options, Which, reshape, same_number};
use crate::code::{Manufacturer, Modality};
use crate::matrix::nearly;
use crate::message::{G, Messages, text};
use crate::{DicomHeader, Image, Volumes, read_image};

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
pub(super) struct Part<'a> {
    pub of: &'a [i32],
    pub wanted: i32,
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
    /// The paths given to sidecars that have no image beside them.
    pub placed: &'a mut HashSet<PathBuf>,
    /// One file is converted, not its folder.
    pub alone: bool,
    /// Files of the folders before this one.
    pub before: usize,
    /// What FreeSurfer is told of the image before it from the same files.
    pub told: Told,
    /// Gradients as an image's file told them: the original puts them where it keeps those of the file
    /// read last (reproduced for DCM-88).
    pub kept: Vec<[f32; 4]>,
}

/// What FreeSurfer's build keeps from one image of a file to the next.
#[derive(Default)]
pub(super) struct Told {
    pub endings: String,
    pub gradients: Option<Gradients>,
    /// The first file by its numbers.
    pub begins: usize,
}

pub(super) fn g(v: f32) -> G {
    G(f64::from(v))
}

pub(super) fn shown(path: &Path) -> &[u8] {
    path.as_os_str().as_encoded_bytes()
}

impl Work<'_> {
    /// Puts the gradients an image told where those of the file read last stand.
    pub fn remember(&mut self, frames: &mut Volumes) {
        for (v, direction) in self.kept.drain(..).enumerate() {
            frames.set_direction(v, direction);
        }
    }

    pub(super) fn verbose(&self) -> bool {
        self.options.prefs.verbose != 0
    }

    pub(super) fn path(&self, i: usize) -> &[u8] {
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
        let kind = |v: usize| frames.kind.get(v);
        let parts = numbered(n, |a, b| {
            kind(a) == kind(b)
                && (labelled || nearly(delay(a), delay(b)))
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
    pub(super) fn number(&self, i: usize, part: Option<Part>) -> (f64, Option<i32>) {
        let d = &self.headers[i];
        let mut decimal = part.map_or(-1, |p| p.wanted);
        if d.echo_num > 1 && decimal <= 0 {
            decimal = d.echo_num.wrapping_add(1);
        }
        let mut number = f64::from(d.series_uid_crc);
        if decimal > 0 {
            number += (f64::from(decimal) - 1.0) / 10.0;
        }
        (number, (decimal >= 0).then_some(decimal - 1))
    }

    pub(super) fn chosen(&self, i: usize, part: Option<Part>) -> bool {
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
            let mut far = last;
            if same_place(d, &self.headers[last]) {
                // Files in no order: the farthest slice tells more than one at the first one's place.
                let away = |k: usize| signed_distance(d, &self.headers[k]).abs();
                let farther = |a: usize, b: usize| if away(b) > away(a) { b } else { a };
                far = order.iter().copied().fold(last, farther);
            }
            let fix = self.notices.fix();
            let (ours, theirs) = ([d, &self.headers[far]], [d, &self.headers[last]]);
            let (ends, others) = if fix { (ours, theirs) } else { (theirs, ours) };
            let tilt = gantry_tilt(ends, fix, verbose, &mut self.log);
            let other = gantry_tilt(others, !fix, false, &mut Messages::default());
            if !(nearly(tilt, other) || tilt.is_nan() && other.is_nan()) {
                self.notices.add(
                    &defects::DCM_102,
                    "a gantry's tilt told by files in another order",
                );
            }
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
        let of_frames = self.precise_frames(i, frames);
        let frames = of_frames.as_ref().unwrap_or(frames);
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
        comment(&options.comment, &mut h);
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
            if order.len() > 1 && options.sidecar.images() {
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
                check_order(ends[0], ends[1], &options.prefs, &mut self.log);
            }
        }
        if let Some((files, scales)) = as_told {
            self.exchange_scales(&files, &scales);
        }
        let made = Made {
            begins: i,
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
        let told = |d: &DicomHeader| [d.inten_scale, d.inten_intercept, d.inten_scale_philips];
        let scales: Vec<[f32; 2]> = its().map(|d| reshape::precise(told(d))).collect();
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

    /// A Philips file whose slices have scales of their own, with the precise ones: the original gives
    /// those shown whatever `-p` says (DCM-63).
    fn precise_frames(&mut self, i: usize, frames: &Volumes) -> Option<Volumes> {
        let d = &self.headers[i];
        let philips = d.manufacturer == Manufacturer::Philips && d.is_scale_varies_enh;
        if !self.options.philips_precise || !philips {
            return None;
        }
        let its = frames.inten_scale.iter().zip(&frames.inten_intercept);
        let its = its.zip(&frames.inten_scale_philips);
        let precise = |((&slope, &inter), &scale): ((&f32, &f32), &f32)| {
            reshape::precise([slope, inter, scale])
        };
        let scales: Vec<[f32; 2]> = its.map(precise).collect();
        let shown = frames.inten_scale.iter().zip(&frames.inten_intercept);
        if scales.iter().zip(shown).all(|(p, (&s, &i))| *p == [s, i]) {
            return None;
        }
        self.notices.add(
            &defects::DCM_63,
            "a Philips file whose slices have scales of their own",
        );
        self.notices.fix().then(|| {
            let mut own = frames.clone();
            for ([slope, inter], k) in scales.into_iter().zip(0..) {
                (own.inten_scale[k], own.inten_intercept[k]) = (slope, inter);
            }
            own
        })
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
pub(super) struct Made {
    /// Its first file before the files were put in order.
    pub begins: usize,
    pub order: Vec<usize>,
    pub image: Image,
    /// Its values are floats with every file's own scale applied.
    pub varies: bool,
    /// ... Philips' precise one.
    pub precise: bool,
    pub stack: Stacked,
}

/// `-c`: the comment asked for takes the place of the file's own.
pub(super) fn comment(text: &str, h: &mut crate::NiftiHeader) {
    if text.is_empty() {
        return;
    }
    let n = text.len().min(23);
    h.aux_file = [0; 24];
    h.aux_file[..n].copy_from_slice(&text.as_bytes()[..n]);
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
