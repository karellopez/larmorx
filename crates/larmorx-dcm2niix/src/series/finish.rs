// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! What is done once an image's voxels are read: its kind guessed, its slices' times found, its name
//! made; it is turned, scaled and written, with its gradients and the images made of it
//! (`saveDcm2NiiCore`, `loadOverlay`, `nii_saveNII*`, `nii_dicom_batch.cpp`).

use std::borrow::Cow;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use larmorx_core::defects::{self, Notices};
use larmorx_core::math;

use super::files;
use super::image::{DONE, FAILED, INCOMPLETE, Made, Part, VolumeTimes, Work, g, shown};
use super::name::file_name;
use super::output::{Series, with};
use super::place::same_place;
use super::sidecar::{Sidecar, dataset};
use super::times::{Steps, Timing};
use super::{
    Conflict, Format, Gradients, Picture, Which, gradients, guess, ortho, protocol, reshape,
};
use crate::code::{
    GE_EPI_PEPOLAR_FWD_REV_FLIP, GE_EPI_PEPOLAR_REV, GE_EPI_PEPOLAR_REV_FWD_FLIP, Manufacturer,
    Modality,
};
use crate::matrix::{Mat44, cross, dot, nearly, same, unit};
use crate::message::{Messages, text};
use crate::orient::set_matrix;
use crate::voxels::{flip_image_rows, flip_rows, flip_slices, to_triplets};
use crate::{DicomHeader, Image, NiftiHeader, Volumes, nifti};

/// An image on its way to the disk.
struct Shaped {
    h: NiftiHeader,
    voxels: Vec<u8>,
    turned: Turned,
    /// Its matrix before the bed's slant was told.
    upright: Mat44,
    /// Whether an image made of this one could not be written.
    failed: bool,
}

impl Work<'_> {
    /// Turns the image, writes it and what belongs beside it.
    pub(super) fn finish(&mut self, made: Made, frames: &Volumes, part: Option<Part>) -> i32 {
        let options = self.options;
        let freesurfer = options.prefs.freesurfer;
        let Made {
            begins,
            order,
            image,
            varies,
            precise,
            mut stack,
        } = made;
        let Image {
            header: mut h,
            mut voxels,
        } = image;
        let i = order[0];
        let direction = match self.describe(&order, begins, &mut h, stack.uneven.is_some()) {
            Ok(direction) => direction,
            Err(status) => return status,
        };
        self.step_of_3d(&order, &mut h, &mut stack.times);
        let (at, endings) = match self.name(i, part) {
            Ok(name) => name,
            Err(status) => return status,
        };
        let beside = self.sidecar(i, &h, &stack.times, &at);
        if !options.sidecar.images() {
            return if beside.is_err() { FAILED } else { DONE };
        }
        if let Some(part) = part.filter(|_| h.dim[4] > 1)
            && let Err(status) = self.only_part(part, &mut h, &mut voxels)
        {
            return status;
        }
        // (Files beyond the last whole volume of an XA scanner's series.)
        voxels.truncate(h.image_bytes());
        for &k in &order {
            self.headers[k].converted_to_nii = 1;
        }
        if options.which == Which::List {
            self.list(i, part, &at);
            return DONE;
        }
        let as_read = h.clone();
        let mut image = Shaped {
            upright: h.sform(),
            h,
            voxels,
            turned: Turned::default(),
            failed: beside.is_err(),
        };
        let direction = self.turn_slices(&mut image, direction);
        if options.text {
            let sidecar = self.beside(i, &image.h, &stack.times);
            let line = sidecar.line(&at, &self.files[order[order.len() - 1]]);
            let done = self.output.text(&at, &line);
            image.failed |= self.written(&at, done).is_err();
        }
        let volumes = i32::from(image.h.dim[4]);
        let (headers, log) = (&mut self.headers, &mut self.log);
        let found = gradients::find(&order, headers, frames, volumes, direction, options, log);
        if found.unset {
            self.notices.add(
                &defects::DCM_130,
                "a diffusion series whose first file lies nowhere: no gradients",
            );
        }
        let mut tables = found.gradients.as_ref();
        if let Some(gradients) = tables
            && !self.beside_image(&image.h, gradients)
        {
            // (Beside NIfTI those found take the empty ones' place.)
            tables = found.empty.as_ref().filter(|_| self.notices.reproduce());
        }
        if let Some(gradients) = tables {
            let separator = if options.sidecar.written() { ' ' } else { '\t' };
            let done = self.output.gradients(&at, gradients, separator);
            image.failed |= self.written(&at, done).is_err();
        }
        let directions = self.directions(i, &image.h, &found.gradients, frames);
        if options.format != Format::Nifti
            && self.notices.reproduce()
            && part.is_none()
            && let Some(gradients) = found.gradients.as_ref().filter(|g| !g.assumed)
        {
            self.kept.clone_from(&gradients.volumes);
        }
        self.scale(i, &mut image, precise);
        self.tell(&order, &image.h, &at);
        self.turn(i, &mut image, stack.uneven.as_deref());
        self.without_scale(&mut image);
        let Shaped { h, voxels, .. } = &mut image;
        to_triplets(h, voxels);
        if let Some(order) = &found.order {
            let volume = h.slice_bytes() * usize::try_from(h.dim[3]).unwrap_or(1).max(1);
            reshape::sort_volumes(voxels, volume, order);
        }
        if found.computed > 0 {
            if options.ignore_derived {
                self.log.out(text![
                    "Ignoring derived diffusion image(s). Better isotropic and ADC maps can be generated later processing.\n"
                ]);
            } else {
                let voxels = Cow::Borrowed(voxels.as_slice());
                let path = with(&at, "_ADC");
                image.failed |= self.save(i, &path, h, voxels).is_err();
            }
        }
        let regions = self.overlays(&order, &as_read, &image.turned, &at);
        image.failed |= regions.is_err();
        if found.computed > 0 {
            image.h.dim[4] -= found.computed as i16;
            if image.h.dim[4] < 2 {
                image.h.dim[0] = 3;
            }
        }
        if varies {
            self.log.out(text![
                "Saving as 32-bit float (slope, intercept or bits allocated varies).\n"
            ]);
        }
        image.voxels.truncate(image.h.image_bytes());
        let places = stack.uneven.as_deref();
        let mut status = self.write(i, &mut image, &at, (places, &directions));
        let header = self.headers[i].clone();
        if header.xyz_dim[0] > 1 {
            status = INCOMPLETE;
        }
        if image.failed && status == DONE && self.notices.fix() {
            status = FAILED;
        }
        let (endings, gradients) = self.apart(endings, found.gradients);
        let series = Series {
            path: at,
            endings,
            begins: self.told.begins + self.before,
            files: order.iter().map(|&i| i + self.before).collect(),
            header,
            times: stack.times,
            gradients,
        };
        let whole = freesurfer.then(|| {
            image.h.vox_offset = 352.0;
            Image {
                header: image.h,
                voxels: image.voxels,
            }
        });
        self.output.series(series, whole);
        status
    }

    fn beside<'b>(
        &'b self,
        i: usize,
        image: &'b NiftiHeader,
        times: &'b VolumeTimes,
    ) -> Sidecar<'b> {
        Sidecar {
            header: &self.headers[i],
            image,
            times,
            path: &self.files[i],
            options: self.options,
        }
    }

    /// The sidecar, where one is wanted. (A list of the series writes none.)
    fn sidecar(
        &mut self,
        i: usize,
        h: &NiftiHeader,
        times: &VolumeTimes,
        at: &Path,
    ) -> Result<(), ()> {
        if self.options.which == Which::List {
            return Ok(());
        }
        self.write_sidecar(i, h, times, at)
    }

    pub(super) fn write_sidecar(
        &mut self,
        i: usize,
        h: &NiftiHeader,
        times: &VolumeTimes,
        at: &Path,
    ) -> Result<(), ()> {
        let options = self.options;
        if options.sidecar == super::Sidecar::Nothing {
            self.log.out(text![
                "Input-only mode: no BIDS/NIfTI output generated for '",
                shown(at),
                "'\n"
            ]);
        }
        if !options.sidecar.written() {
            return Ok(());
        }
        let mut log = Messages::default();
        let mut notices = std::mem::replace(&mut self.notices, Notices::new(options.prefs.defects));
        let text = self.beside(i, h, times).text(&mut log, &mut notices);
        self.notices = notices;
        self.log.extend(log);
        let done = self.output.sidecar(at, &text);
        self.written(at, done)
    }

    /// What the image shows, its slices' direction and times, its protocol's name. `Err`: it is left
    /// out.
    fn describe(
        &mut self,
        order: &[usize],
        begins: usize,
        h: &mut NiftiHeader,
        uneven: bool,
    ) -> Result<i32, i32> {
        let (i, last) = (order[0], order[order.len() - 1]);
        let options = self.options;
        let path = self.files[i].clone();
        let (d, log) = (&mut self.headers[i], &mut self.log);
        let prefs = &options.prefs;
        let wanted = guess::guess(d, &path, order.len(), prefs, log, &mut self.notices);
        if options.ignore_derived && !wanted {
            // (The last file whose voxels were loaded.)
            let last = if options.sidecar.images() {
                last
            } else {
                begins
            };
            let line = text![
                "Ignoring derived image(s) of series ",
                self.headers[last].series_num,
                " ",
                self.path(last),
                "\n"
            ];
            self.log.out(line);
            return Err(DONE);
        }
        let direction = Timing {
            headers: &mut self.headers,
            files: order,
            path: &path,
            options,
            log: &mut self.log,
            notices: &mut self.notices,
            emptied: false,
        }
        .find(h);
        if self.headers[i].gantry_tilt != 0.0 {
            self.along_the_bed(order, h, uneven);
        }
        let d = &mut self.headers[i];
        let told = d.csa.series_header_offset > 0 && d.csa.series_header_length > 0;
        if d.protocol_name.is_empty() && d.manufacturer == Manufacturer::Siemens && told {
            // A name that was taken out of its element stays in Siemens' own header.
            let mut name = protocol::siemens(&path, d, &mut self.log).protocol_name;
            name.truncate(crate::text::ROOM - 1);
            d.protocol_name = name;
        }
        Ok(direction)
    }

    /// The time between the volumes of a 3D series, from their times of measurement: its files tell the
    /// time between two excitations (0018,0080). The original measures it only where every file
    /// is a slice.
    fn step_of_3d(&mut self, order: &[usize], h: &mut NiftiHeader, times: &mut VolumeTimes) {
        let i = order[0];
        let d = &self.headers[i];
        let own = d.is_3d_acq && d.xyz_dim[3] > 1 && d.modality == Modality::Mr && d.tr > 0.0;
        // (The delays of a perfusion series differ by design.)
        if !own || h.dim[4] < 2 || d.csa.bids_data_type.contains("perf") {
            return;
        }
        let volumes = order.iter().map(|&k| &self.headers[k]);
        let steps = Steps::of(volumes.filter(|v| same_place(d, v)));
        let step = steps.whole / (steps.volumes as f32 - 1.0);
        let told = d.tr / 1000.0;
        let even = steps.most - steps.least <= (0.05 * step).max(0.05);
        if steps.volumes < 2 || steps.whole <= 0.0 || !even || step - told <= 0.05 {
            return;
        }
        self.notices.add(
            &defects::DCM_75,
            "the repetition time of a series of 3D volumes",
        );
        if self.notices.fix() {
            times.excitation = told;
            h.pixdim[4] = step;
            self.headers[i].tr = (f64::from(step) * 1000.0) as f32;
        }
    }

    /// The path of the image and its name's endings. `Err`: it is not to be converted, or its name is
    /// taken.
    fn name(&mut self, i: usize, part: Option<Part>) -> Result<(PathBuf, String), i32> {
        let options = self.options;
        let chosen = self.chosen(i, part);
        let mut conflict = options.conflict;
        if conflict == Conflict::Overwrite && (!chosen || options.which == Which::List) {
            self.notices.add(
                &defects::DCM_52,
                "-n with -w 1: a series that is not converted",
            );
            if self.notices.fix() {
                conflict = Conflict::AddLetter;
            }
        }
        let (mut at, endings) = self.path_of(i, conflict, self.alone)?;
        if chosen && options.sidecar == super::Sidecar::Only {
            at = self.own_place(at);
        }
        if chosen { Ok((at, endings)) } else { Err(DONE) }
    }

    /// The path of an image named by the header `i`, and its name's endings.
    pub(super) fn path_of(
        &mut self,
        i: usize,
        conflict: Conflict,
        alone: bool,
    ) -> Result<(PathBuf, String), i32> {
        let options = self.options;
        let (log, notices) = (&mut self.log, &mut self.notices);
        let d = &self.headers[i];
        let name = file_name(d, options, self.parent, alone, log, notices);
        if let Some((folder, functional)) = &name.dataset {
            let files = dataset(*functional, notices.fix());
            let done = self.output.dataset(Path::new(folder), &files);
            let _ = self.written(Path::new(folder), done);
        }
        let (log, notices) = (&mut self.log, &mut self.notices);
        let at = self
            .output
            .reserve(&name.name, conflict, options, log, notices);
        Ok((at.ok_or(FAILED)?, name.endings))
    }

    /// Without images beside them, sidecars of one name follow one another in one file: the original
    /// looks for images only.
    fn own_place(&mut self, at: PathBuf) -> PathBuf {
        if self.placed.insert(at.clone()) {
            return at;
        }
        self.notices.add(
            &defects::DCM_79,
            "-b o and a name that two images of the run have",
        );
        let mut letters = ('a'..='z').map(|letter| with(&at, &letter.to_string()));
        match letters.find(|p| !self.placed.contains(p)) {
            Some(free) if self.notices.fix() => {
                self.placed.insert(free.clone());
                free
            }
            _ => at,
        }
    }

    /// Leaves one part's volumes of a multi-frame file.
    fn only_part(
        &mut self,
        part: Part,
        h: &mut NiftiHeader,
        voxels: &mut Vec<u8>,
    ) -> Result<(), i32> {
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
            return Err(FAILED);
        }
        voxels.truncate(kept * volume);
        if kept < 2 {
            h.dim[0] = 3;
        }
        h.dim[4] = kept as i16;
        Ok(())
    }

    /// `-n -1`: the series' number and name.
    pub(super) fn list(&mut self, i: usize, part: Option<Part>, at: &Path) {
        let decimal = self.number(i, part).1;
        let decimal = decimal.map_or(String::new(), |n| format!(".{n}"));
        self.log.out(text![
            "\t",
            self.headers[i].series_uid_crc,
            decimal,
            "\t",
            shown(at),
            "\n"
        ]);
        let line = text![" ", self.path(i), "\n"];
        self.log.out(line);
    }

    /// Slices that run against the third axis are turned, but for FreeSurfer; the direction since.
    fn turn_slices(&mut self, image: &mut Shaped, direction: i32) -> i32 {
        let prefs = &self.options.prefs;
        if direction >= 0 {
            return direction;
        }
        if prefs.freesurfer {
            self.log.out(text![
                "***USING_DCM2NIIXFSWRAPPER***: skip nii_flipZ() when sliceDir < 0 (",
                self.options.source_place.as_str(),
                ")\n"
            ]);
            return direction;
        }
        image.turned.slices = true;
        flip_slices(&mut image.h, &mut image.voxels, prefs, &mut self.log);
        direction.abs()
    }

    /// Philips' scale (`precise`: every file's was applied already), 12 bits, `-l`.
    fn scale(&mut self, i: usize, image: &mut Shaped, precise: bool) {
        let options = self.options;
        let verbose = self.verbose();
        let (d, log) = (&mut self.headers[i], &mut self.log);
        let Shaped { h, voxels, .. } = image;
        let mut told = (h.scl_slope, h.scl_inter);
        reshape::philips_scale(d, &mut told, options.philips_precise, verbose, log);
        if !precise {
            (h.scl_slope, h.scl_inter) = told;
        }
        if d.bits_stored == 12 && d.bits_allocated == 16 {
            reshape::twelve_bits(h, voxels, d.is_signed);
        }
        if options.format == Format::Mgh && h.datatype == nifti::UINT16 {
            // FreeSurfer's older programs know no unsigned numbers of 16 bits.
            reshape::to_floats(h, voxels);
            if verbose {
                log.out(text!["Converted uint16 to float32\n"]);
            }
        }
        let range = (options.range16, d.is_signed);
        reshape::range(h, voxels, range, verbose, log, &mut self.notices);
    }

    /// Slope and intercept go into the voxels where a format has no place for them: NRRD keeps
    /// what is no whole number as the values' range, MGH cannot (the original leaves it out).
    fn without_scale(&mut self, image: &mut Shaped) {
        self.without_scale_of(&mut image.h, &mut image.voxels);
    }

    pub(super) fn without_scale_of(&mut self, h: &mut NiftiHeader, voxels: &mut Vec<u8>) {
        let format = self.options.format;
        if format == Format::Nifti {
            return;
        }
        reshape::whole_scale(h, voxels);
        let scaled = !same(h.scl_slope, 1.0) || !same(h.scl_inter, 0.0);
        if format == Format::Mgh && scaled && format.refuses(h.datatype).is_none() {
            self.notices
                .add(&defects::DCM_83, "values with a scale in an MGH file");
            if self.notices.fix() {
                reshape::to_floats(h, voxels);
            }
        }
    }

    /// Whether an image's gradients go into files of their own.
    fn beside_image(&mut self, h: &NiftiHeader, gradients: &Gradients) -> bool {
        match self.options.format {
            Format::Nifti => true,
            // (The original writes the empty ones before it looks at the format.)
            _ if gradients.assumed => true,
            Format::Nrrd if h.dim[0] > 3 => false,
            _ => {
                self.notices.add(
                    &defects::DCM_84,
                    "a diffusion series whose image file holds no gradients",
                );
                self.notices.fix()
            }
        }
    }

    /// The gradients an NRRD file tells. Where an image has none, the original tells those of the file
    /// read last.
    fn directions(
        &mut self,
        i: usize,
        h: &NiftiHeader,
        gradients: &Option<Gradients>,
        frames: &Volumes,
    ) -> Vec<[f32; 4]> {
        if self.options.format != Format::Nrrd || h.dim[0] < 4 {
            return Vec::new();
        }
        if let Some(gradients) = gradients
            && !gradients.assumed
        {
            return gradients.volumes.clone();
        }
        let n = usize::try_from(self.headers[i].csa.num_dti).unwrap_or(0);
        if n == 0 {
            return Vec::new();
        }
        self.notices.add(
            &defects::DCM_88,
            "an NRRD file of a series without gradients",
        );
        let of_frame = |v: usize| frames.directions.get(v).copied();
        let of_frame = |v: usize| of_frame(v).unwrap_or([-1.0, 0.0, 0.0, 0.0]);
        if self.notices.fix() {
            return Vec::new();
        }
        (0..n).map(of_frame).collect()
    }

    fn tell(&mut self, order: &[usize], h: &NiftiHeader, at: &Path) {
        let freesurfer = self.options.prefs.freesurfer;
        let d = &self.headers[order[0]];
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
            if freesurfer { b"" } else { shown(at) },
            " (",
            sizes.join("x"),
            ")\n"
        ]);
        if h.dim[3] < 2 && !d.patient_position[0].is_nan() {
            self.log
                .warning(text!["Check that 2D images are not mirrored.\n"]);
        }
    }

    /// Turns a 3D image along the scanner's axes, every other one's rows.
    fn turn(&mut self, i: usize, image: &mut Shaped, uneven: Option<&[f32]>) {
        let options = self.options;
        let prefs = &options.prefs;
        let d = &self.headers[i];
        let (reversed, tilt) = (d.epi_version_ge, d.gantry_tilt);
        if options.turn_3d && is_stack(d, &image.h) {
            if self.even(uneven) {
                ortho::turn(&mut image.h, &mut image.voxels, prefs);
                image.turned.axes = true;
            }
        } else if options.turn_rows {
            flip_rows(&mut image.h, &mut image.voxels, prefs, &mut self.log);
            image.turned.rows = true;
        } else {
            self.log.out(text![
                "DICOM row order preserved: may appear upside down in tools that ignore spatial transforms\n"
            ]);
        }
        let turned = [
            GE_EPI_PEPOLAR_REV,
            GE_EPI_PEPOLAR_FWD_REV_FLIP,
            GE_EPI_PEPOLAR_REV_FWD_FLIP,
        ];
        if turned.contains(&reversed) {
            flip_image_rows(&image.h, &mut image.voxels);
        }
        image.upright = image.h.sform();
        let angle = (f64::from(tilt) * std::f64::consts::PI / 180.0) as f32;
        if !nearly(tilt, 0.0) && !nearly(math::cosf(angle), 0.0) {
            self.tilted_place(&mut image.h);
        }
    }

    /// Writes the image and those made of it: set straight after a tilt, with even slices, without
    /// the neck. `image` is the last but one or two of them then.
    fn write(
        &mut self,
        i: usize,
        image: &mut Shaped,
        at: &Path,
        (places, directions): (Option<&[f32]>, &[[f32; 4]]),
    ) -> i32 {
        let options = self.options;
        let prefs = &options.prefs;
        let d = &self.headers[i];
        let (tilt, resampled) = (d.gantry_tilt, d.is_resampled);
        let uneven = places.filter(|_| !image.turned.axes);
        let crop = options.turn_3d && options.crop && is_stack(d, &image.h);
        let more = tilt != 0.0 || uneven.is_some() || crop || prefs.freesurfer;
        let voxels = if more {
            Cow::Borrowed(image.voxels.as_slice())
        } else {
            Cow::Owned(std::mem::take(&mut image.voxels))
        };
        // (Only a NIfTI image is written volume by volume here.)
        let saved = if options.format == Format::Nifti {
            self.save(i, at, &image.h, voxels)
        } else {
            self.save_whole(i, at, &image.h, voxels, directions)
        };
        let mut status = if saved.is_err() { FAILED } else { DONE };
        let mut beside = at.to_path_buf();
        let Shaped {
            h, voxels, failed, ..
        } = image;
        if tilt != 0.0 {
            let fix = self.notices.fix();
            let places = if fix { uneven } else { places };
            if !fix {
                set_matrix(h, &image.upright, true, prefs, &mut self.log);
            }
            let (d, log, notices) = (&self.headers[i], &mut self.log, &mut self.notices);
            let straight = reshape::straighten(h, voxels, d, places, prefs, log, notices);
            if straight.is_some() || !fix {
                beside = with(at, "_Tilt");
            }
            if let Some(straight) = straight {
                *voxels = straight;
                if places.is_none() {
                    *failed |= self.save_apart(i, &beside, h, voxels).is_err();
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
                let even = reshape::equal_slices(h, voxels, places, log, notices);
                status = FAILED;
                if let Some(even) = even {
                    let path = with(&beside, "_Eq");
                    status = DONE;
                    let done = self.save_apart(i, &path, &even.header, &even.voxels);
                    *failed |= done.is_err();
                }
            }
        }
        if crop {
            status = FAILED;
            if let Some(head) = reshape::crop(h, voxels, prefs, &mut self.log) {
                let path = with(&beside, "_Crop");
                let done = self.save_apart(i, &path, &head.header, &head.voxels);
                if done.is_ok() {
                    status = DONE;
                }
            }
        }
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
        let n = usize::try_from(h.dim[3]).unwrap_or(0);
        if n < 2 {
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
        self.notices
            .add(&defects::DCM_55, "an image of a tilted gantry");
        if self.notices.reproduce() {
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
            let upright = reshape::upright(&m);
            // (A slice without an end has no plane to set straight: its place stays.)
            if upright.iter().flatten().all(|v| v.is_finite()) {
                let prefs = &self.options.prefs;
                set_matrix(h, &upright, false, prefs, &mut self.log);
                [h.srow_x, h.srow_y, h.srow_z] = [m[0], m[1], m[2]];
            }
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

    pub(super) fn save(
        &mut self,
        i: usize,
        path: &Path,
        h: &NiftiHeader,
        voxels: Cow<'_, [u8]>,
    ) -> Result<(), ()> {
        if self.options.volumes_apart {
            return self.save_apart(i, path, h, &voxels);
        }
        self.save_whole(i, path, h, voxels, &[])
    }

    /// Hands an image to the output. `i`: the file its header is of.
    pub(super) fn save_whole(
        &mut self,
        i: usize,
        path: &Path,
        h: &NiftiHeader,
        voxels: Cow<'_, [u8]>,
        directions: &[[f32; 4]],
    ) -> Result<(), ()> {
        let options = self.options;
        let mut h = h.clone();
        if options.format == Format::Nifti {
            h.vox_offset = 352.0;
            if h.image_bytes() < 1 {
                self.log
                    .out(text!["Error: Image size is zero bytes ", shown(path), "\n"]);
                return Err(());
            }
        } else if let Some(refused) = options.format.refuses(h.datatype) {
            self.log.error(refused.into());
            return Err(());
        }
        self.note_format(i, &h, directions);
        let as_is = self.too_large(&h).then(|| {
            let mut options = options.clone();
            options.gzip = None;
            options
        });
        let picture = Picture {
            header: &h,
            voxels,
            dicom: &self.headers[i],
            directions,
            options: as_is.as_ref().unwrap_or(options),
        };
        let done = self.output.picture(path, picture);
        self.written(path, done)
    }

    /// The defects of the original's other formats that this image meets.
    fn note_format(&mut self, i: usize, h: &NiftiHeader, directions: &[[f32; 4]]) {
        let d = &self.headers[i];
        let colour = h.datatype == nifti::RGB24;
        let meets = match self.options.format {
            Format::Nifti => return,
            Format::Mgh => vec![
                (true, &defects::DCM_99, "an MGH file"),
                (
                    self.options.gzip.is_some(),
                    &defects::DCM_81,
                    "an .mgz file",
                ),
                (d.flip_angle != 0.0, &defects::DCM_82, "an MGH file"),
            ],
            Format::Nrrd => vec![
                (
                    colour && d.z_thick > 0.0,
                    &defects::DCM_86,
                    "an NRRD file in colour",
                ),
                (
                    !directions.is_empty() && !files::frame_holds(h),
                    &defects::DCM_87,
                    "an NRRD file of a diffusion series",
                ),
            ],
            Format::Jnifti | Format::Bjnifti => vec![
                (colour, &defects::DCM_89, "a JNIfTI file in colour"),
                (
                    self.options.format == Format::Bjnifti && self.options.gzip.is_none(),
                    &defects::DCM_95,
                    "a .bnii file that is not compressed",
                ),
                (true, &defects::DCM_90, "a JNIfTI file"),
            ],
        };
        for (_, defect, what) in meets.into_iter().filter(|m| m.0) {
            self.notices.add(defect, what);
        }
    }

    /// Whether an image is too large to be compressed, which is said then.
    fn too_large(&mut self, h: &NiftiHeader) -> bool {
        let bytes = h.image_bytes() as u64;
        if self.options.gzip.is_none() {
            return false;
        }
        match self.options.format {
            Format::Nrrd | Format::Mgh => {
                let large = bytes >= 2_147_483_647;
                if large {
                    self.log.warning(text![
                        "Saving huge image uncompressed (many GZip tools have 2 Gb limit).\n"
                    ]);
                }
                large
            }
            Format::Nifti if bytes + 352 >= 4_294_967_264 => {
                self.notices
                    .add(&defects::DCM_91, "an image of 4 GB and more");
                if self.notices.reproduce() {
                    self.log.warning(text![
                        "Saving uncompressed data: internal compressor unable to process such large files.\n"
                    ]);
                }
                self.notices.reproduce()
            }
            Format::Jnifti | Format::Bjnifti if bytes >= 1 << 32 => {
                self.notices
                    .add(&defects::DCM_91, "an image of 4 GB and more");
                false
            }
            _ => false,
        }
    }

    /// A file for each volume, numbered from 1 on (`nii_saveNII3D`).
    fn save_apart(
        &mut self,
        i: usize,
        path: &Path,
        h: &NiftiHeader,
        voxels: &[u8],
    ) -> Result<(), ()> {
        let volumes = h.volumes().max(1);
        let mut one = h.clone();
        one.dim[0] = 3;
        one.dim[4..].fill(0);
        let bytes = one.image_bytes();
        let width = volumes.to_string().len();
        for v in 0..volumes {
            let path = with(path, &format!("_{:0width$}", v + 1));
            let volume = Cow::Borrowed(&voxels[v * bytes..(v + 1) * bytes]);
            self.save_whole(i, &path, &one, volume, &[])?;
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
            let voxels = Cow::Owned(voxels);
            if self.save_whole(order[0], &path, &h, voxels, &[]).is_err() {
                done = Err(());
            }
        }
        done
    }
}

/// Whether an image is a 3D one that is turned as a whole.
fn is_stack(d: &DicomHeader, h: &NiftiHeader) -> bool {
    d.is_3d_acq && !d.is_epi && h.dim[3] > 1 && h.dim[0] < 4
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
