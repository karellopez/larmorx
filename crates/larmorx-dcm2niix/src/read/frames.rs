// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The frames of a multi-frame file: what was read of each, their order by the dimension index
//! (0020,9157) and what differs between the volumes they make.

use larmorx_core::defects;

use super::Reader;
use super::remap::Remap;
use crate::code::{ASL_PHILIPS_CONTROL, ASL_PHILIPS_LABEL, Manufacturer};
use crate::header::{MAX_DIMENSIONS, MAX_FRAMES};
use crate::message::{G, text};
use crate::tags;

/// One frame.
#[derive(Clone, Debug, Default)]
pub(super) struct Frame {
    /// The dimension index the frames are sorted by.
    index: [u32; MAX_DIMENSIONS],
    /// Its place in the file.
    disk: usize,
    trigger_delay_time: f32,
    te: f32,
    tr: f32,
    inten_scale: f32,
    inten_intercept: f32,
    inten_scale_philips: f32,
    rwv_scale: f32,
    rwv_intercept: f32,
    direction: [f32; 4],
    is_phase: bool,
    is_real: bool,
    is_imaginary: bool,
}

/// The frames read, and what the reader keeps between them.
#[derive(Default)]
pub(super) struct Frames {
    pub list: Vec<Frame>,
    /// Each frame's position, for files whose dimension index is wrong.
    positions: Vec<[f32; 3]>,
    /// The current frame's number of dimension indices (-1: none read).
    pub indices: Option<usize>,
    /// The dimensions' elements (0020,9165).
    pub pointers: Vec<u32>,
    /// The current frame's place in its stack (0020,9057).
    pub in_stack: i32,
    pub max_in_stack: i32,
    /// The current position, the same from Philips' private group, and the first and last slice's.
    pub position: Position,
    pub position_private: Position,
    pub first: Position,
    pub last: Position,
    /// The first slices of the volumes lie apart.
    moved_stacks: bool,
    /// The volumes' order was guessed (Philips ASL).
    guessed: bool,
    /// The slices' places along their normal, with the outermost positions (files without a
    /// dimension index).
    pub normal: [f32; 3],
    places: Vec<f32>,
    lowest: (f32, Position),
    highest: (f32, Position),
    /// The private groups the file moved.
    pub remap: Remap,
}

/// A position as the reader keeps it: entries 1 to 3 (NaN: not read).
#[derive(Clone, Copy, Debug)]
pub(super) struct Position(pub [f32; 4]);

impl Default for Position {
    fn default() -> Position {
        Position([f32::NAN; 4])
    }
}

impl Position {
    pub fn known(&self) -> bool {
        !self.0[1].is_nan()
    }

    fn distance(&self, other: &Position) -> f64 {
        let square = |i: usize| {
            let d = f64::from(self.0[i] - other.0[i]);
            d * d
        };
        (square(1) + square(2) + square(3)).sqrt()
    }
}

/// GE's tolerance for equal numbers.
pub(super) fn nearly(a: f32, b: f32) -> bool {
    f64::from((a - b).abs()) <= 0.0001
}

impl Reader<'_> {
    /// An item has ended: if it was a frame's, its values are kept. `false`: too many frames.
    pub(super) fn end_frame(&mut self) -> bool {
        let Some(mut n) = self.frames.indices.filter(|&n| n > 0) else {
            return true;
        };
        let maker = self.maker();
        let known = matches!(
            maker,
            Manufacturer::Unknown
                | Manufacturer::Mediso
                | Manufacturer::Canon
                | Manufacturer::Bruker
                | Manufacturer::Philips
        );
        if !known || self.echo_sequence_depth < self.depth {
            return true;
        }
        self.echo_sequence_depth = -1;
        let labelled = [ASL_PHILIPS_LABEL, ASL_PHILIPS_CONTROL].contains(&self.d.asl_flags);
        let f = &mut self.frames;
        if n > 1 && self.volume_number > 0 && f.in_stack > 0 && labelled {
            // Slice, then phase, then control or label, then repeat.
            f.guessed = true;
            self.d.dimension_index_values[..n].fill(0);
            self.d.dimension_index_values[..4].copy_from_slice(&[
                f.in_stack as u32,
                self.d.phase_number.max(0) as u32,
                u32::from(self.d.asl_flags == ASL_PHILIPS_LABEL),
                self.volume_number as u32,
            ]);
            n = 4;
        }
        let Position([_, x, y, z]) = f.position;
        f.positions.push([x, y, z]);
        if f.in_stack > 0 {
            if !f.moved_stacks && f.in_stack == 1 && f.first.known() {
                let dx = f.first.distance(&f.position) as f32;
                if !nearly(dx, 0.0) {
                    f.moved_stacks = true;
                    self.log.warning(text![
                        "repeats of first inStackPositionNumber are at different locations (dx = ",
                        G(f64::from(dx)),
                        "mm; issue 839)\n"
                    ]);
                }
            }
            let at = [f.position, f.position_private]
                .into_iter()
                .find(Position::known);
            if let Some(at) = at {
                if f.in_stack == 1 {
                    f.first = at;
                }
                if f.in_stack == f.max_in_stack {
                    f.last = at;
                }
            }
            f.position.0[1] = f32::NAN;
            f.position_private.0[1] = f32::NAN;
        }
        f.in_stack = 0;
        if f.list.len() >= MAX_FRAMES {
            self.log.error(text![
                "Too many slices to track dimensions. Only up to ",
                MAX_FRAMES,
                " are supported\n"
            ]);
            return false;
        }
        let mut frame = Frame {
            disk: f.list.len(),
            te: self.d.te,
            tr: self.d.tr,
            inten_scale: self.d.inten_scale,
            inten_intercept: self.d.inten_intercept,
            inten_scale_philips: self.d.inten_scale_philips,
            rwv_scale: self.d.rwv_scale as f32,
            rwv_intercept: self.d.rwv_intercept as f32,
            is_phase: self.is_phase,
            is_real: self.is_real,
            is_imaginary: self.is_imaginary,
            direction: [-1.0, 0.0, 0.0, 0.0],
            ..Frame::default()
        };
        if self.philips_volume_number > 0 && self.slice_number_philips > 0 {
            // (2005,1596) tells the order in time.
            frame.index[..3].copy_from_slice(&[
                1,
                self.slice_number_philips as u32,
                self.philips_volume_number as u32,
            ]);
        } else {
            frame.index[..n].copy_from_slice(&self.d.dimension_index_values[..n]);
        }
        if !self.dynamic_scan_trigger() {
            frame.trigger_delay_time = self.d.trigger_delay_time as f32;
        }
        if self.b0_philips >= 0.0 {
            if self.philips_derived {
                self.b0_philips = 2000.0; // a map from the diffusion images
            }
            if self.philips_derived || self.b0_philips == 0.0 {
                self.gradient_philips = [0.0; 3];
            }
            let [x, y, z] = self.gradient_philips;
            frame.direction = [self.b0_philips, x, y, z];
            self.philips_derived = false;
            self.b0_philips = -1.0; // volumes at b = 0 may leave it out
            self.gradient_philips = [0.0; 3];
        }
        self.frames.list.push(frame);
        self.frames.indices = None;
        true
    }

    /// The trigger delay is only the dynamic scan's start again.
    pub(super) fn dynamic_scan_trigger(&self) -> bool {
        let start = (f64::from(self.dynamic_scan_begin) * 1000.0) as f32;
        (start - self.d.trigger_delay_time as f32).abs() <= f32::EPSILON
    }

    /// A slice's position (0020,0032) of a file whose orientation is known: its place along the
    /// normal.
    pub(super) fn place(&mut self) {
        let f = &mut self.frames;
        if !self.is_orient || f.places.len() >= MAX_FRAMES {
            return;
        }
        let [_, x, y, z] = f.position.0;
        let v = f.normal;
        let at = x * v[0] + v[1] * y + v[2] * z;
        if f.places.is_empty() {
            f.lowest.0 = f32::INFINITY;
            f.highest.0 = f32::NEG_INFINITY;
        }
        if at < f.lowest.0 {
            f.lowest = (at, f.position);
        }
        if at > f.highest.0 {
            f.highest = (at, f.position);
        }
        f.places.push(at);
    }

    /// Orders the frames and finds what differs between the volumes.
    pub(super) fn order_frames(&mut self) {
        let count = self.number_of_frames;
        self.order_by_place();
        self.dynamic_scan_tr();
        if self.frames.list.len() > 1 {
            // The first frame's type, not the last one's.
            self.d.image_type = self.first_image_type.clone();
        }
        if self.d.is_valid && self.frames.moved_stacks && self.frames.list.len() > 2 {
            self.order_by_distance();
        }
        if self.frames.list.len() < 2 || self.frames.list.len() as i64 != i64::from(count) {
            return;
        }
        self.sort();
        let list = std::mem::take(&mut self.frames.list);
        let v = &mut self.volumes;
        for f in &list {
            v.slice_order.push(f.disk as i32);
            v.inten_scale.push(f.inten_scale);
            v.inten_intercept.push(f.inten_intercept);
            v.inten_scale_philips.push(f.inten_scale_philips);
            v.rwv_intercept.push(f.rwv_intercept);
            v.rwv_scale.push(f.rwv_scale);
            if f.inten_intercept != list[0].inten_intercept
                || f.inten_scale != list[0].inten_scale
                || f.inten_scale_philips != list[0].inten_scale_philips
            {
                self.d.is_scale_varies_enh = true;
            }
        }
        self.volume_values(&list);
        self.frames.list = list;
        let [_, _, _, slices, _] = self.d.xyz_dim;
        if slices == self.frames.max_in_stack && slices > 1 && self.d.z_spacing <= 0.0 {
            // Bruker does not give the spacing between slices.
            let first = Position(self.d.patient_position);
            let mut dx = first.distance(&Position(self.d.patient_position_last)) as f32;
            dx /= (slices - 1) as f32;
            if dx > 0.0 && !nearly(dx, self.d.xyz_mm[3]) {
                self.d.xyz_mm[3] = dx;
            }
        }
    }

    /// Frames without a dimension index are ordered by their place along the normal.
    fn order_by_place(&mut self) {
        let f = &mut self.frames;
        let count = f.places.len();
        if count < 2 || !f.list.is_empty() || self.number_of_frames as usize != count {
            return;
        }
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&a, &b| compare(f.places[a], f.places[b]));
        // The original leaves every other value of these frames as it finds the memory (DCM-18);
        // here they are 0.
        f.list = (0..count)
            .map(|disk| Frame {
                disk,
                ..Frame::default()
            })
            .collect();
        for (i, &at) in order.iter().enumerate() {
            f.list[at].index[0] = i as u32;
        }
        self.d.patient_position = f.lowest.1.0;
        self.d.patient_position_last = f.highest.1.0;
        self.notices.add(
            &defects::DCM_18,
            format!("{count} frames without a dimension index"),
        );
    }

    /// Philips 3D EPI: the repetition time from the dynamic scans' starts.
    fn dynamic_scan_tr(&mut self) {
        let volumes = self.d.xyz_dim[4];
        let (first, last) = (self.min_dynamic_scan_begin, self.max_dynamic_scan_begin);
        if self.maker() != Manufacturer::Philips
            || volumes < 2
            || !self.d.is_3d_acq
            || self.d.echo_train_length < 2
            || first.partial_cmp(&last) != Some(std::cmp::Ordering::Less)
        {
            return;
        }
        let tr = (1000.0 * f64::from((last - first) / (volumes - 1) as f32)) as f32;
        if f64::from((tr - self.d.tr).abs()) > 0.001 {
            self.log.warning(text![
                "Assuming TR = ",
                G(f64::from(tr)),
                "ms, not 0018,0080 = ",
                G(f64::from(self.d.tr)),
                "ms (see issue 369)\n"
            ]);
            self.d.tr = tr;
        }
    }

    /// The dimension index is wrong: the frames are ordered by their distance from the one farthest
    /// from the isocentre, and are one volume.
    fn order_by_distance(&mut self) {
        let f = &mut self.frames;
        let verbose = self.prefs.verbose > 1;
        for frame in &mut f.list {
            frame.index = [0; MAX_DIMENSIONS];
        }
        let length = |v: [f32; 3]| {
            let square = v.map(|x| f64::from(x) * f64::from(x));
            (square[0] + square[1] + square[2]).sqrt() as f32
        };
        let (mut farthest, mut at) = (0.0f32, 0);
        for (i, &p) in f.positions.iter().take(f.list.len()).enumerate() {
            let dx = length(p);
            if dx > farthest {
                (farthest, at) = (dx, i);
            }
            if verbose {
                self.log.out(text![
                    "slice ",
                    i,
                    " is ",
                    G(f64::from(dx)),
                    "mm from isocenter\n"
                ]);
            }
        }
        if verbose {
            self.log.out(text![
                "slice ",
                at,
                " is furthest (",
                G(f64::from(farthest)),
                "mm) from isocenter\n"
            ]);
        }
        let from = f.positions[at];
        let mut same = false;
        let mut distances = Vec::with_capacity(f.list.len());
        for (i, p) in f.positions.iter().take(f.list.len()).enumerate() {
            let dx = length([p[0] - from[0], p[1] - from[1], p[2] - from[2]]);
            if verbose {
                self.log.out(text![
                    "slice ",
                    i,
                    " is ",
                    G(f64::from(dx)),
                    "mm from furthest slice\n"
                ]);
            }
            same |= i != at && nearly(dx, 0.0);
            distances.push((dx, i));
        }
        if same {
            self.log.error(text![
                "Multivolume file with invalid DimensionIndexValues (issue839)\n"
            ]);
            self.d.is_valid = false;
        }
        let count = usize::try_from(self.number_of_frames).unwrap_or(0);
        let sorted = count.min(distances.len());
        distances[..sorted].sort_by(|a, b| compare(a.0, b.0));
        let held = f.list.len();
        f.list.resize_with(count, Frame::default);
        for (disk, frame) in f.list.iter_mut().enumerate().skip(held) {
            frame.disk = disk;
        }
        for (i, &(_, at)) in distances[..sorted].iter().enumerate() {
            if let Some(frame) = f.list.get_mut(at) {
                frame.index[0] = i as u32;
            }
        }
        self.d.xyz_dim[4] = 1;
        self.d.xyz_dim[3] = count as i32;
    }

    /// Sorts the frames by their dimension index: the makers put space and time in either order.
    fn sort(&mut self) {
        let f = &mut self.frames;
        let range = |j: usize| {
            let of = f.list.iter().map(|frame| frame.index[j] as i32);
            (of.clone().min().unwrap_or(0), of.max().unwrap_or(0))
        };
        let ranges: [(i32, i32); MAX_DIMENSIONS] = std::array::from_fn(range);
        let varying: Vec<usize> = (0..MAX_DIMENSIONS)
            .filter(|&j| ranges[j].0 != ranges[j].1)
            .collect();
        let mut last_varying = varying.last().copied().unwrap_or(0);
        if self.prefs.verbose > 1 {
            self.log.out(text![
                " DimensionIndexValues (0020,9157), dimensions with variability:\n"
            ]);
            for &j in &varying {
                let (low, high) = ranges[j];
                self.log
                    .out(text![" Dimension ", j, " Range: ", low, "..", high, "\n"]);
            }
        }
        let space = f.pointers.iter().rposition(|&p| {
            p == tags::IN_STACK_POSITION_NUMBER || p == tags::IMAGE_POSITION_PATIENT
        });
        let space = space.unwrap_or(0);
        if self.d.manufacturer == Manufacturer::Canon && varying.len() == 1 && self.d.xyz_dim[4] > 1
        {
            // Canon V6.0SP2001 gives every volume the same place in time.
            self.log.out(text![
                "Invalid enhanced DICOM created by Canon: Only single dimension in DimensionIndexValues (0020,9157) varies, for 4D file (e.g. BOTH space and time should vary)\n"
            ]);
            self.log.out(text![space, " ", last_varying, "\n"]);
            let time = usize::from(space == 0);
            last_varying += time;
            let mut volume = 0;
            for frame in &mut f.list {
                volume += u32::from(frame.index[space] == 1);
                frame.index[time] = volume;
            }
        }
        if f.guessed {
            self.log.warning(text![
                "Guessing temporal order for Philips enhanced DICOM ASL (issue 532).\n"
            ]);
        }
        if space < last_varying {
            f.list
                .sort_by(|a, b| a.index.iter().rev().cmp(b.index.iter().rev()));
        } else {
            f.list.sort_by_key(|frame| frame.index);
        }
    }

    /// Each volume's echo time, phase, trigger delay and gradient.
    fn volume_values(&mut self, list: &[Frame]) {
        let [_, _, _, slices, volumes] = self.d.xyz_dim;
        if volumes < 2 || volumes as usize >= MAX_FRAMES {
            return;
        }
        self.d.is_scale_or_te_varies = false;
        let mut te_varies = false;
        let missing = Frame::default();
        let v = &mut self.volumes;
        for i in 0..volumes as usize {
            let f = list.get(i * slices.max(0) as usize).unwrap_or(&missing);
            v.te.push(f.te);
            v.tr.push(f.tr);
            v.is_phase.push(f.is_phase);
            v.is_real.push(f.is_real);
            v.is_imaginary.push(f.is_imaginary);
            v.trigger_delay_time.push(f.trigger_delay_time);
            v.set_direction(i, f.direction);
            te_varies |= !nearly(f.te, 0.0) && f.te != self.d.te;
            if f.is_phase != self.is_phase
                || f.is_real != self.is_real
                || f.is_imaginary != self.is_imaginary
                || f64::from(f.trigger_delay_time) != self.d.trigger_delay_time
            {
                self.d.is_scale_or_te_varies = true;
            }
        }
        if te_varies {
            self.d.is_scale_or_te_varies = true;
            self.d.is_multi_echo = true;
        }
        if self.prefs.verbose == 0 || !self.d.is_scale_or_te_varies {
            return;
        }
        self.log.out(text![
            "Parameters vary across 3D volumes packed in single DICOM file:\n"
        ]);
        for i in 0..volumes as usize {
            let at = i * slices.max(0) as usize;
            let of = |values: &[f32]| G(f64::from(values.get(at).copied().unwrap_or(0.0)));
            self.log.out(text![
                " ",
                i,
                " TE=",
                G(f64::from(v.te[i])),
                " Slope=",
                of(&v.inten_scale),
                " Inter=",
                of(&v.inten_intercept),
                " PhilipsScale=",
                of(&v.inten_scale_philips),
                " Phase=",
                v.is_phase[i],
                "\n"
            ]);
        }
    }
}

/// `qsort`'s order of two numbers; a NaN equals everything.
fn compare(a: f32, b: f32) -> std::cmp::Ordering {
    a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
}
