// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The header reader: [`read_header`] walks a file's elements once, in order, and keeps what the
//! conversion needs (`readDICOMx` and what it calls).
//!
//! - this file: the walk: where each element begins and ends, sequences and their items, the
//!   transfer syntax, icons and other parts to pass over;
//! - [`window`], [`value`]: the file and an element's value;
//! - [`remap`]: private groups an archive has moved;
//! - [`public`], [`siemens`], [`ge`], [`philips`], [`uih`]: what each element means;
//! - [`frames`]: the frames of a multi-frame file, their order and what differs between them;
//! - [`finish`]: what follows once every element is read.

mod finish;
mod frames;
mod ge;
mod philips;
mod public;
mod remap;
mod siemens;
mod uih;
mod value;
mod window;

use std::path::Path;

use larmorx_core::defects::{self, Notice, Notices, UpstreamDefects};
use larmorx_core::personal::PersonalDetails;
use larmorx_io::itk_image::identifies_person;

use crate::code::{Compression, Manufacturer};
use crate::diffusion::Diffusion;
use crate::header::{DicomHeader, MAX_DIMENSIONS, Volumes};
use crate::message::{Messages, text};
use crate::tags::{self, tag};
use crate::text::Text;
use frames::Frames;
use remap::Remap;
use value::Value;
pub(crate) use value::{atof, atoi};
use window::Window;
pub(crate) use window::held;

/// How a header is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    /// 0: quiet; 1: what was found; 2: every element.
    pub verbose: i32,
    /// JPEG 2000 and JPEG-LS are refused, as a build of dcm2niix without their decoders does; its own
    /// releases have them. (FreeSurfer's build
    /// has neither, whatever this says.)
    pub refuse_newer: bool,
    /// Trigger delays and times are not used.
    pub ignore_trigger_times: bool,
    /// The reader as FreeSurfer builds it: an unknown inversion time is -1, the transfer syntax is
    /// kept and the series description loses its blanks and brackets.
    pub freesurfer: bool,
    /// Whether dcm2niix's defects (`DCM-01` and on) are corrected or reproduced.
    pub defects: UpstreamDefects,
    /// Whether what the files tell of a person is printed and written
    /// ([`larmorx_core::personal`]): by the ANTs programs' list, [`identifies_person`].
    pub details: PersonalDetails,
}

/// What a message shows in the place of a detail that is not to be told.
const REMOVED: &[u8] = b"removed";

impl Prefs {
    /// Whether the element `tag` is one of those that are not to be told.
    pub(crate) fn removes(&self, tag: u32) -> bool {
        self.details == PersonalDetails::Remove && identifies_person(tag as u16, (tag >> 16) as u16)
    }

    /// The value of the element `tag` as a message tells it.
    pub(crate) fn told(&self, tag: u32, value: impl AsRef<[u8]>) -> Vec<u8> {
        if self.removes(tag) {
            REMOVED.into()
        } else {
            value.as_ref().into()
        }
    }

    /// Whether JPEG 2000 and JPEG-LS are decoded.
    pub(crate) fn newer_codecs(&self) -> bool {
        !(self.refuse_newer || self.freesurfer)
    }

    /// How the original's own build names itself behind its version: its decoders, compiler and processor.
    pub(crate) fn build(&self) -> &'static str {
        if self.newer_codecs() {
            "  (JP2:OpenJPEG) (JP-LS:CharLS) GCC14.3.0 x86-64"
        } else {
            "  GCC14.3.0 x86-64"
        }
    }
}

/// What reading one file gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeaderRead {
    pub header: DicomHeader,
    pub volumes: Volumes,
    pub messages: Messages,
    pub notices: Vec<Notice>,
}

/// Whether a file is DICOM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    No,
    /// A part 10 file.
    Dicom,
    /// Perhaps a data set without the preamble.
    Bare,
}

/// `isDICOMfile` of a file's first 256 bytes.
fn kind(window: &mut Window) -> Kind {
    if window.len() < 256 {
        return Kind::No;
    }
    let b = window.at(0, 256);
    if &b[128..132] == b"DICM" {
        Kind::Dicom
    } else if b[0] == 8 && b[1] == 0 && b[3] == 0 {
        Kind::Bare
    } else {
        Kind::No
    }
}

/// Whether the file at `path` is DICOM.
pub fn is_dicom(path: &Path) -> Kind {
    Window::open(path).map_or(Kind::No, |mut w| kind(&mut w))
}

/// The bytes dcm2niix holds of a file at a time.
const SEGMENT: u64 = 1_000_000;
/// Open items whose length is known.
const MOST_NESTED: usize = 128;

/// The element being read.
#[derive(Clone, Copy, Debug)]
struct Element {
    tag: u32,
    /// Its value representation; an item keeps the one read before it.
    vr: [u8; 2],
    len: u32,
}

/// The file's header while it is read: the original's local variables.
struct Reader<'p> {
    name: &'p [u8],
    prefs: Prefs,
    d: DicomHeader,
    volumes: Volumes,
    log: Messages,
    notices: Notices,
    diffusion: Diffusion,
    frames: Frames,
    /// The private groups the file moved.
    remap: Remap,

    /// Where the original's piece of the file begins, and its length.
    segment: (u64, u64),
    depth: i32,
    /// Where the open items of known length end; the first entry is not used.
    nested: Vec<u64>,
    encapsulated: bool,
    fragments: i32,
    first_fragment: i32,
    encapsulated_at: i32,
    switch_to_implicit: bool,
    switch_to_big_endian: bool,
    icon: bool,
    icon_depth: i32,
    /// The depth of a sequence that is not to be shown; -1: in none.
    hidden_depth: i32,
    deid_sequence: bool,
    original_attributes_depth: i32,
    referenced_evidence: bool,
    /// Inside Philips' private per-frame sequence (2005,140f).
    private_frame: bool,
    /// The original takes it for that sequence since its deep-learning element (DCM-16).
    as_if_private: bool,
    /// A percent sampling without a percent phase field of view behind it (DCM-04).
    sampling_alone: bool,
    echo_sequence_depth: i32,
    series_uid_depth: i32,

    max_sar: f64,
    temporal_resolution: f32,
    dynamic_scan_begin: f32,
    min_dynamic_scan_begin: f32,
    max_dynamic_scan_begin: f32,
    has_bmatrix: bool,
    has_bvec: bool,
    orient_varies: bool,
    overlay_ok: bool,
    overlay_rows: i32,
    overlay_cols: i32,
    user_data_11: i32,
    user_data_12: i32,
    user_data_15: f32,
    accel_in_plane: f32,
    table_delta: f32,
    table_delta_alone: bool,
    neologica: bool,
    dicomanon: bool,
    matlab: bool,
    uih_dwi: bool,
    has_instance_number: bool,
    echo_train_length_philips: i32,
    philips_b_value_number: i32,
    philips_volume_number: i32,
    slice_times_read: usize,
    has_directionality: bool,
    locations_ge: i32,
    pet_image_index: i32,
    min_temporal_index: i32,
    max_temporal_index: i32,
    min_segment: i32,
    max_segment: i32,
    locations_philips: i32,
    images_in_acquisition: i32,
    high_bit: i32,
    slice_number_philips: i32,
    volume_number: i32,
    gradient_orientation_number: i32,
    number_of_frames: i32,
    frames_ice_dims: i32,
    frame_number_in_series: i32,
    dynamic_scans: i32,
    philips_derived: bool,
    scan_options_siemens: Text,
    series_time: Text,
    acquisition_date_time: Text,
    scanning_sequence_siemens: Text,
    first_image_type: Text,
    diffusion_type_ge: i32,
    series_diffusion_type_ge: i32,
    multi_band_factor: i32,
    frequency_rows: i32,
    images_in_mosaic: i32,
    is_orient: bool,
    moco: bool,
    palette: bool,
    interpolated: bool,
    mosaic: bool,
    ge_field_map: bool,
    positions: i32,
    b0_philips: f32,
    gradient_philips: [f32; 3],
    is_phase: bool,
    is_real: bool,
    is_imaginary: bool,
    is_magnitude: bool,
    siemens_xa: bool,
}

/// Reads the header of the file `path`. A file that is not DICOM gives a header that is not valid.
pub fn read_header(path: &Path, prefs: &Prefs) -> HeaderRead {
    let name = path.as_os_str().as_encoded_bytes();
    let mut r = Reader::new(name, *prefs);
    if path.metadata().is_ok_and(|m| !m.is_file()) {
        r.log.out(text![
            "DICOM read fail: not a valid file (perhaps a directory) ",
            name,
            "\n"
        ]);
    } else if let Ok(mut window) = Window::open(path) {
        match kind(&mut window) {
            Kind::No => {}
            kind => r.read(&mut window, kind == Kind::Dicom),
        }
    }
    HeaderRead {
        header: r.d,
        volumes: r.volumes,
        messages: r.log,
        notices: r.notices.into_vec(),
    }
}

impl<'p> Reader<'p> {
    fn new(name: &'p [u8], prefs: Prefs) -> Reader<'p> {
        let mut d = DicomHeader {
            image_num: 0,
            ..DicomHeader::default()
        };
        if prefs.freesurfer {
            d.ti = -1.0;
        }
        Reader {
            name,
            prefs,
            d,
            volumes: Volumes::default(),
            log: Messages::default(),
            notices: Notices::new(prefs.defects),
            diffusion: Diffusion::default(),
            frames: Frames::default(),
            remap: Remap::default(),
            segment: (0, 0),
            depth: 0,
            nested: vec![0],
            encapsulated: false,
            fragments: 0,
            first_fragment: 0,
            encapsulated_at: 0,
            switch_to_implicit: false,
            switch_to_big_endian: false,
            icon: false,
            icon_depth: -1,
            hidden_depth: -1,
            deid_sequence: false,
            original_attributes_depth: -1,
            referenced_evidence: false,
            private_frame: false,
            as_if_private: false,
            sampling_alone: false,
            echo_sequence_depth: -1,
            series_uid_depth: 65535,
            max_sar: f64::NEG_INFINITY,
            temporal_resolution: 0.0,
            dynamic_scan_begin: 0.0,
            min_dynamic_scan_begin: f32::INFINITY,
            max_dynamic_scan_begin: f32::NEG_INFINITY,
            has_bmatrix: false,
            has_bvec: false,
            orient_varies: false,
            overlay_ok: true,
            overlay_rows: 0,
            overlay_cols: 0,
            user_data_11: 0,
            user_data_12: 0,
            user_data_15: 0.0,
            accel_in_plane: 0.0,
            table_delta: 0.0,
            table_delta_alone: false,
            neologica: false,
            dicomanon: false,
            matlab: false,
            uih_dwi: false,
            has_instance_number: false,
            echo_train_length_philips: 0,
            philips_b_value_number: 0,
            philips_volume_number: -1,
            slice_times_read: 0,
            has_directionality: false,
            locations_ge: 0,
            pet_image_index: 0,
            min_temporal_index: 65535,
            max_temporal_index: 0,
            min_segment: 65535,
            max_segment: 0,
            locations_philips: 0,
            images_in_acquisition: 0,
            high_bit: 0,
            slice_number_philips: 0,
            volume_number: -1,
            gradient_orientation_number: -1,
            number_of_frames: 0,
            frames_ice_dims: 0,
            frame_number_in_series: -1,
            dynamic_scans: 0,
            philips_derived: false,
            scan_options_siemens: Text::new(),
            series_time: Text::new(),
            acquisition_date_time: Text::new(),
            scanning_sequence_siemens: Text::new(),
            first_image_type: Text::new(),
            diffusion_type_ge: 0,
            series_diffusion_type_ge: 0,
            multi_band_factor: 0,
            frequency_rows: 0,
            images_in_mosaic: 0,
            is_orient: false,
            moco: false,
            palette: false,
            interpolated: false,
            mosaic: false,
            ge_field_map: false,
            positions: 0,
            b0_philips: -1.0,
            gradient_philips: [0.0; 3],
            is_phase: false,
            is_real: false,
            is_imaginary: false,
            is_magnitude: false,
            siemens_xa: false,
        }
    }

    fn fix(&self) -> bool {
        self.notices.fix()
    }

    /// An element that the private per-frame sequence would have changed.
    fn deep_learning_frame(&mut self) {
        if self.as_if_private {
            self.notices.add(
                &defects::DCM_16,
                "the frames behind a deep-learning element (2005,1110)",
            );
        }
    }

    fn maker(&self) -> Manufacturer {
        self.d.manufacturer
    }

    fn read(&mut self, window: &mut Window, part10: bool) {
        let len = window.len();
        let first = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let mut at = 0;
        if part10 {
            at = 132;
            if first(window.at(at, 4)) != tags::START {
                self.log.out(text![
                    "DICOM appears corrupt: first group:element should be 0x0002:0x0000 '",
                    self.name,
                    "'\n"
                ]);
            }
        } else {
            self.d.is_explicit_vr = false;
            if self.prefs.verbose > 1 {
                self.log.out(text![
                    "DICOM preamble and prefix missing: this is not a valid DICOM image.\n"
                ]);
            }
            if u64::from(first(window.at(4, 4))) > len {
                if self.prefs.verbose > 1 {
                    self.log
                        .out(text!["Guessing this is an explicit VR image.\n"]);
                }
                self.d.is_explicit_vr = true;
            }
        }
        self.d.series_num = -1;
        self.segment = (0, SEGMENT.min(len));
        let mut e = Element {
            tag: 0,
            vr: [0; 2],
            len: 0,
        };
        while self.d.image_start == 0 && at + 8 < len {
            if at - self.segment.0 + 128 > self.segment.1 {
                self.segment.0 = at;
                self.segment.1 = self.segment.1.min(len - at);
            }
            window.edge = self.segment.0 + self.segment.1;
            if !self.element(window, &mut at, &mut e) {
                break;
            }
            at += u64::from(e.len);
        }
        if window.crossed {
            self.notices.add(
                &defects::DCM_13,
                "a value of the header lies across the end of a piece of 1,000,000 bytes, or of the file",
            );
        }
        if window.misread {
            self.notices.add(
                &defects::DCM_23,
                "a blank before a separator of a list of numbers",
            );
        }
        if window.error.is_some() {
            self.log
                .error(text!["Unable to read all of ", self.name, "\n"]);
            return;
        }
        self.finish(at, e.len);
    }

    /// One element: `at` moves to its value, `e` tells its length. `false` ends the reading.
    fn element(&mut self, window: &mut Window, at: &mut u64, e: &mut Element) -> bool {
        let b = window.at(*at, 4);
        let four = [b[0], b[1], b[2], b[3]];
        let big = || {
            (u32::from(u16::from_be_bytes([four[2], four[3]])) << 16)
                | u32::from(u16::from_be_bytes([four[0], four[1]]))
        };
        e.tag = if self.d.is_little_endian {
            u32::from_le_bytes(four)
        } else {
            big()
        };
        // The transfer syntax holds from the first element after group 0002.
        if self.switch_to_big_endian && e.tag & 0xffff != 2 {
            self.switch_to_big_endian = false;
            self.d.is_little_endian = false;
            e.tag = big();
        }
        if self.switch_to_implicit && e.tag & 0xffff != 2 {
            self.switch_to_implicit = false;
            self.d.is_explicit_vr = false;
        }
        *at += 4;
        let real = e.tag;
        if !self.leave_items(e.tag, *at) {
            return false;
        }
        let empty = self.length(window, at, e);
        if e.tag == tags::ITEM_TAG && self.encapsulated {
            // A fragment of a compressed image.
            let mut v = Value {
                window,
                at: *at,
                len: 4,
                little: self.d.is_little_endian,
                fix: self.notices.fix(),
            };
            self.d.image_bytes = v.int();
            *at += 4;
            e.len = self.d.image_bytes as u32;
            if self.d.image_bytes > 24 {
                self.fragments += 1;
                if self.first_fragment == 0 {
                    self.first_fragment = *at as i32;
                }
            }
        }
        let fragment_end = e.tag == tags::ITEM_TAG && self.encapsulated && self.d.image_bytes <= 0;
        if !fragment_end {
            if self.original_attributes_depth >= 0 || self.referenced_evidence {
                e.tag = tags::UNUSED;
            }
            if self.icon && e.tag & 0x0028 == 0x0028 {
                e.tag = tags::UNUSED; // an icon's dimensions
            }
            if e.tag & 1 == 1 {
                let mut v = Value {
                    window,
                    at: *at,
                    len: e.len,
                    little: self.d.is_little_endian,
                    fix: self.notices.fix(),
                };
                let (verbose, log) = (self.prefs.verbose, &mut self.log);
                e.tag = self
                    .remap
                    .apply(e.tag, &mut v, verbose, log, &mut self.notices);
            }
        }
        if !e.len.is_multiple_of(2) {
            self.log.out(text![
                format!(
                    "Illegal DICOM tag {:04x},{:04x} (odd element length {}): ",
                    e.tag & 0xffff,
                    e.tag >> 16,
                    e.len as i32
                ),
                self.name,
                "\n"
            ]);
        }
        if e.len > 0
            && self.depth < 1
            && self.deid_sequence
            && e.tag != tags::ITEM_DELIMITATION_TAG
            && e.tag != tags::ITEM_TAG
        {
            self.deid_sequence = false;
        }
        let mut v = Value {
            window,
            at: *at,
            len: e.len,
            little: self.d.is_little_endian,
            fix: self.notices.fix(),
        };
        if !(empty && self.pass_over_empty(e.tag, &mut v)) {
            self.take(e, &mut v);
            self.overlay(e, &mut v);
        }
        if self.prefs.verbose > 1 {
            self.show_element(e, real, *at, window);
        }
        true
    }

    /// Whether the empty element `tag` is passed over. The original means to, but goes on and takes
    /// the first bytes of the element that follows for its value, or 0 where it is text (DCM-03).
    fn pass_over_empty(&mut self, tag: u32, v: &mut Value) -> bool {
        if matches!(
            tag,
            tags::TRANSFER_SYNTAX
                | tags::IMAGE_START
                | tags::IMAGE_START_FLOAT
                | tags::IMAGE_START_DOUBLE
        ) {
            return false; // the reader asks for their length itself
        }
        if public::empty_matters(tag, v) {
            self.notices.add(
                &defects::DCM_03,
                format!(
                    "the element ({:04x},{:04x}) is empty",
                    tag & 0xffff,
                    tag >> 16
                ),
            );
        }
        self.fix()
    }

    /// Closes the items that end here. `false`: too many frames, the reading ends.
    fn leave_items(&mut self, tag: u32, at: u64) -> bool {
        let mut left = false;
        while self.nested.len() > 1 && self.nested[self.nested.len() - 1] <= at {
            self.nested.pop();
            self.leave_item();
            left = true;
        }
        if tag == tags::ITEM_DELIMITATION_TAG {
            self.leave_item();
            left = true;
        }
        if !left {
            return true;
        }
        if tag != tags::ITEM_TAG && self.depth <= self.original_attributes_depth {
            self.original_attributes_depth = -1;
        }
        self.private_frame = false;
        self.as_if_private = false;
        self.referenced_evidence = false;
        self.depth = self.depth.max(0); // a faulty anonymisation
        self.end_frame()
    }

    fn leave_item(&mut self) {
        self.depth -= 1;
        if self.icon_depth >= 0 && self.depth <= self.icon_depth {
            self.icon_depth = -1;
            self.icon = false;
        }
    }

    /// The element's length and representation; `at` moves past them. Whether the file says that
    /// the element is empty.
    fn length(&mut self, window: &mut Window, at: &mut u64, e: &mut Element) -> bool {
        const UNDEFINED: u32 = 0xffff_ffff;
        let little = self.d.is_little_endian;
        let mut item = 0;
        let mut b = [0; 8];
        b.copy_from_slice(window.at(*at, 8));
        let long = |b: &[u8]| {
            let four = [b[0], b[1], b[2], b[3]];
            if little {
                u32::from_le_bytes(four)
            } else {
                u32::from_be_bytes(four)
            }
        };
        let mut empty = false;
        if e.tag == tags::ITEM_TAG {
            item = long(&b);
            if item != UNDEFINED {
                let end = u64::from(item) + *at;
                if self.nested.len() < MOST_NESTED {
                    self.nested.push(end);
                } else {
                    self.nested[MOST_NESTED - 1] = end;
                }
            }
            e.len = 4;
            self.depth += 1;
        } else if matches!(
            e.tag,
            tags::ITEM_DELIMITATION_TAG | tags::SEQUENCE_DELIMITATION_ITEM_TAG
        ) && !self.encapsulated
        {
            e.vr = *b"NA";
            e.len = 4;
        } else if self.d.is_explicit_vr {
            e.vr = [b[0], b[1]];
            if b[1] < b'A' {
                e.len = long(&b); // an implicit element after all
                *at += 4;
                empty = e.len == 0;
            } else if matches!(
                &e.vr,
                b"UN"
                    | b"UC"
                    | b"UR"
                    | b"UT"
                    | b"UV"
                    | b"OB"
                    | b"OD"
                    | b"OF"
                    | b"OL"
                    | b"OV"
                    | b"OW"
                    | b"SV"
            ) {
                e.len = long(&b[4..]);
                *at += 8;
                empty = e.len == 0;
            } else if &e.vr == b"SQ" {
                e.len = 8;
            } else {
                let two = [b[2], b[3]];
                let n = if little {
                    u16::from_le_bytes(two)
                } else {
                    u16::from_be_bytes(two)
                };
                e.len = u32::from(n);
                *at += 4;
                empty = e.len == 0;
            }
        } else {
            e.vr = *b"UN";
            e.len = long(&b);
            *at += 4;
            empty = e.len == 0;
            if is_sequence(e.tag, self.maker() == Manufacturer::Philips)
                || e.tag == tags::DIFFUSION_GRADIENT_DIRECTION_SQ
            {
                e.vr = *b"SQ";
                e.len = 0; // its items are read one by one
                empty = false;
            }
        }
        window.crossed |= *at > window.len(); // the file ends within the length
        if e.len == UNDEFINED && &e.vr == b"OB" && self.icon {
            e.len = 0;
        }
        if e.len == UNDEFINED {
            e.len = 8;
            e.vr = *b"SQ";
        }
        if e.tag == tags::ITEM_TAG && &e.vr == b"OB" && self.icon {
            e.len = e.len.wrapping_add(item);
        }
        empty
    }

    /// What the element means.
    fn take(&mut self, e: &mut Element, v: &mut Value) {
        let _known = self.public(e, v)
            || self.siemens(e, v)
            || self.ge(e, v)
            || self.philips(e, v)
            || self.uih(e, v);
    }

    /// The overlay planes (groups 6000 to 601c).
    fn overlay(&mut self, e: &Element, v: &mut Value) {
        let group = e.tag & 0xffff;
        if group & 0xff00 != 0x6000 || !group.is_multiple_of(2) || group & 0xff >= 0x1e {
            return;
        }
        match e.tag >> 16 {
            0x0010 => self.overlay_rows = v.int(),
            0x0011 => self.overlay_cols = v.int(),
            0x0050 if e.len == 4 => {
                let row = v.int_of(2);
                v.at += 2;
                let col = v.int_of(2);
                v.at -= 2;
                if (row, col) != (1, 1) {
                    self.log
                        .out(text!["Unsupported overlay origin ", row, "/", col, "\n"]);
                    self.overlay_ok = false;
                }
            }
            0x0100 => {
                let bits = v.int();
                if bits != 1 {
                    self.log.out(text![
                        "Illegal/Obsolete DICOM (",
                        self.name,
                        "): Overlay Bits Allocated must be 1, not ",
                        bits,
                        "\n"
                    ]);
                    self.overlay_ok = false;
                }
            }
            0x0102 => {
                let bit = v.int();
                if bit != 0 {
                    self.log.out(text![
                        "Illegal/Obsolete DICOM (",
                        self.name,
                        "): Overlay Bit Position shall be 0, not ",
                        bit,
                        "\n"
                    ]);
                    self.overlay_ok = false;
                }
            }
            0x3000 => {
                self.d.overlay_start[(group & 0xff) as usize >> 1] = v.at as i32;
                self.d.has_overlay = true;
            }
            _ => {}
        }
    }

    /// Whether an element's value is not to be shown (`--personal-details remove`): those of the list, by
    /// the dictionary's representation or the file's own, private ones, whose makers alone know what is in
    /// them, and all that lies in a sequence of these.
    fn hides(&mut self, e: &Element, real: u32) -> bool {
        if self.prefs.details == PersonalDetails::Keep {
            return false;
        }
        if self.hidden_depth >= 0 && self.depth > self.hidden_depth {
            return true;
        }
        self.hidden_depth = -1;
        if (real & 0xffff) == tags::ITEM_TAG & 0xffff {
            return false; // (an item's own marks)
        }
        let vr = self.d.is_explicit_vr && [b"PN", b"DA", b"TM", b"DT", b"LT"].contains(&&e.vr);
        let hides = vr || real & 1 == 1 || self.prefs.removes(real);
        if hides {
            self.hidden_depth = self.depth;
        }
        hides
    }

    /// The line that shows an element with `--verbose 2`.
    fn show_element(&mut self, e: &Element, real: u32, at: u64, window: &mut Window) {
        const ROOM: usize = crate::text::ROOM - 1;
        let hidden = self.hides(e, real);
        let passed = if real == e.tag { ' ' } else { '~' };
        let width = (self.depth + 1).max(1) as usize;
        let mut line = format!(
            "{:>width$}{:04x},{:04x}{passed} {}@{at} ",
            ' ',
            real & 0xffff,
            real >> 16,
            e.len
        )
        .into_bytes();
        line.truncate(ROOM);
        let mut v = Value {
            window,
            at,
            len: e.len,
            little: self.d.is_little_endian,
            fix: self.notices.fix(),
        };
        let is_text;
        if self.d.is_explicit_vr && real != tags::ITEM_TAG {
            for c in e.vr {
                if c != 0 {
                    line.push(c);
                }
                line.truncate(ROOM);
            }
            line.push(b' ');
            let value = match &e.vr {
                _ if hidden => Vec::new(),
                b"FD" => text![crate::message::G(v.f64()), " "],
                b"FL" => text![crate::message::G(f64::from(v.f32())), " "],
                b"SS" | b"SL" | b"US" | b"UL" => text![v.int(), " "],
                _ => Vec::new(),
            };
            is_text = matches!(
                &e.vr,
                b"AE"
                    | b"AS"
                    | b"CS"
                    | b"DA"
                    | b"DS"
                    | b"DT"
                    | b"IS"
                    | b"LO"
                    | b"LT"
                    | b"PN"
                    | b"SH"
                    | b"ST"
                    | b"TM"
                    | b"UI"
                    | b"UT"
            );
            line.extend_from_slice(&value);
            line.truncate(ROOM);
        } else {
            is_text = e.len > 12;
        }
        if e.len > 128 {
            self.log.out(text![&line, "<", e.len as i32, " bytes>\n"]);
        } else if hidden {
            self.log.out(text![&line, " ", REMOVED, "\n"]);
        } else if is_text {
            let mut t = v.text();
            if t.len() > 1 {
                t.map(|c| match c {
                    b'<' | b'>' | b':' | b'"' | b'\\' | b'/' | b'*' | b'|' | b'?' => b'_',
                    0..32 | 128..=255 => b'_',
                    _ => c,
                });
            }
            self.log.out(text![&line, " ", &t, "\n"]);
        } else {
            self.log.out(text![&line, "\n"]);
        }
    }

    /// The voxels are compressed: their fragments follow.
    fn compressed(&self) -> bool {
        self.d.compression_scheme != Compression::None
    }
}

/// The sequences an implicit file may hold whose items matter.
const SEQUENCES: [u32; 34] = [
    tag(0x0008, 0x1111),
    tag(0x0008, 0x1115),
    tag(0x0008, 0x1140),
    tag(0x0008, 0x1199),
    tag(0x0008, 0x2218),
    tag(0x0008, 0x9092),
    tag(0x0018, 0x9006),
    tag(0x0018, 0x9042),
    tag(0x0018, 0x9045),
    tag(0x0018, 0x9049),
    tag(0x0018, 0x9112),
    tag(0x0018, 0x9114),
    tag(0x0018, 0x9115),
    tag(0x0018, 0x9117),
    tag(0x0018, 0x9119),
    tag(0x0018, 0x9125),
    tag(0x0018, 0x9152),
    tag(0x0018, 0x9176),
    tag(0x0018, 0x9226),
    tag(0x0018, 0x9239),
    tag(0x0020, 0x9071),
    tag(0x0020, 0x9111),
    tag(0x0020, 0x9113),
    tag(0x0020, 0x9116),
    tag(0x0020, 0x9221),
    tag(0x0020, 0x9222),
    tag(0x0028, 0x9110),
    tag(0x0028, 0x9132),
    tag(0x0028, 0x9145),
    tag(0x0040, 0x0260),
    tag(0x0040, 0x0555),
    tag(0x0040, 0xa170),
    tag(0x5200, 0x9229),
    tag(0x5200, 0x9230),
];

/// Whether an implicit element is a sequence.
fn is_sequence(element: u32, philips: bool) -> bool {
    // The original's table has one entry more than it fills: element 0 counts too.
    element == 0
        || SEQUENCES.contains(&element)
        || (philips && element == tags::PRIVATE_PER_FRAME_SQ)
}

/// The dimension index has `MAX_DIMENSIONS` entries at most.
const _: () = assert!(MAX_DIMENSIONS == 8);
