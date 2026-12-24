// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! How a series' files lie in the image: its volumes and slices counted, the files put in order, uneven
//! slices and times between volumes told, and every file's voxels read into their place
//! (`saveDcm2NiiCore`, `siemensCtKludge`, `nii_dicom_batch.cpp`).

use larmorx_core::defects::{self, Notice, Notices};
use rayon::prelude::*;

use super::image::{FAILED, VolumeTimes, Work, g, shown};
use super::order::{follow_places, slices_first};
use super::place::{TOLERANCE, distance, same_place, signed_distance};
use super::times::{Steps, between};
use crate::code::{Manufacturer, Modality};
use crate::matrix::{nearly, same};
use crate::message::{F, Messages, text};
use crate::{DicomHeader, Image, NiftiHeader, Volumes, image_bytes, read_image, read_image_into};

/// Seconds by which a series' repetition times may differ.
const TOLERANCE_S: f32 = 0.05;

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

/// What the order of a series' files tells beside it.
#[derive(Default)]
pub(super) struct Stacked {
    pub times: VolumeTimes,
    /// How many volumes the files' numbers and places tell.
    pub volumes: i32,
    /// Each slice's distance from the first, where they are not even.
    pub uneven: Option<Vec<f32>>,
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
    pub(super) fn arrange(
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
            // (A distance of 0 tells nothing; the original's whole number is negative then.)
            let between = (d.z_thick / d.xyz_mm[3]).round();
            if between > 1.0 && between < i32::MAX as f32 {
                volumes = again;
                self.headers[i].interp_3d = between as i32;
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
                    F(f64::from(step)),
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
            let since = volumes.iter().map(|v| between(d, v) as f32);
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
        let range = (first.abs_diff(last) as i32).wrapping_add(1);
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
    pub(super) fn stack(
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
