// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! ECAT 7 files, the emission images of CTI's and Siemens' scanners (`readEcat7`, `nii_foreign.cpp`):
//! a header, lists of the frames, and each frame behind a header of its own, in blocks of 512 bytes.
//!
//! The file tells no place in the scanner that dcm2niix trusts: the image is centred, as SPM begins.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notice, Notices};

use crate::code::Manufacturer;
use crate::message::{G, Messages, text};
use crate::orient::{file_header, set_matrix};
use crate::{DicomHeader, Image, Prefs, Text, tags};

const BLOCK: i64 = 512;
/// The file's own header, and what the original adds to it: a number no ECAT file has.
const MAIN: usize = 512;
const ADDED: usize = 16;
/// Frames a file may have.
const MOST: usize = 16000;
/// Frames of a list.
const LISTED: usize = 31;

const BYTES: i16 = 1;
const SHORTS: i16 = 6;
const LONGS: i16 = 7;

/// What reading a file gives. No image: it is no ECAT file (no message), or why not.
#[derive(Clone, Debug, Default)]
pub struct EcatRead {
    /// Whether the file is ECAT.
    pub is_ecat: bool,
    pub image: Option<(DicomHeader, Image)>,
    /// When each frame begins and how long it lasts, ms.
    pub times: Vec<[f32; 2]>,
    pub messages: Messages,
    pub notices: Vec<Notice>,
}

/// A piece of the file.
struct Bytes {
    data: Vec<u8>,
    /// The highest byte of a number comes first.
    big: bool,
}

impl Bytes {
    fn four(&self, at: usize) -> [u8; 4] {
        let d = &self.data;
        let mut b = [d[at], d[at + 1], d[at + 2], d[at + 3]];
        if self.big {
            b.reverse();
        }
        b
    }

    fn short(&self, at: usize) -> i16 {
        let b = [self.data[at], self.data[at + 1]];
        if self.big {
            i16::from_be_bytes(b)
        } else {
            i16::from_le_bytes(b)
        }
    }

    fn int(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.four(at))
    }

    fn float(&self, at: usize) -> f32 {
        f32::from_le_bytes(self.four(at))
    }
}

/// A text of the header (`strClean`): it ends at the first byte that is no letter of ASCII.
fn words(data: &[u8]) -> Text {
    let its = data.iter().take_while(|b| (32..127).contains(*b));
    let its = its.map(|&b| if b" ,^/\\%*".contains(&b) { b'_' } else { b });
    Text::from_c(&its.collect::<Vec<u8>>())
}

/// A frame's own header.
#[derive(Clone, Copy, Debug)]
struct Frame {
    kind: i16,
    /// Columns, rows, slices.
    size: [i16; 3],
    scale: f32,
    /// Cm.
    mm: [f32; 3],
    /// Ms.
    duration: i32,
    begins: i32,
    turned: bool,
}

impl Frame {
    fn new(b: &Bytes) -> Frame {
        Frame {
            kind: b.short(0),
            size: [4, 6, 8].map(|at| b.short(at)),
            scale: b.float(26),
            mm: [34, 38, 42].map(|at| b.float(at)),
            duration: b.int(46),
            begins: b.int(50),
            turned: (0..9).any(|i| b.float(162 + 4 * i) != 0.0),
        }
    }
}

/// A frame's entry in the file's lists.
#[derive(Clone, Copy, Debug)]
struct Entry {
    id: i32,
    /// The block of its header.
    at: i32,
    status: i32,
    frame: Frame,
}

struct Reader<'a> {
    file: File,
    name: &'a [u8],
    fix: bool,
    log: Messages,
    notices: Notices,
}

/// Reads an ECAT 7 file.
pub fn read_ecat(path: &Path, prefs: &Prefs) -> EcatRead {
    let mut out = EcatRead::default();
    let notices = Notices::new(prefs.defects);
    let Ok(file) = File::open(path) else {
        out.messages.out(text!["Problem reading ECAT7 file!\n"]);
        return out;
    };
    let mut reader = Reader {
        file,
        name: path.as_os_str().as_encoded_bytes(),
        fix: notices.fix(),
        log: Messages::default(),
        notices,
    };
    out.image = reader.read(&mut out, prefs);
    out.messages = reader.log;
    out.notices = reader.notices.into_vec();
    out
}

impl Reader<'_> {
    /// `n` bytes from the start of block `block`, counted from 1; a block before the first is where the
    /// file was read last, as the original's failed step leaves it.
    fn block(&mut self, at: i64, n: usize) -> Option<Vec<u8>> {
        if at >= 0 {
            self.file.seek(SeekFrom::Start(at as u64)).ok()?;
        } else if self.fix {
            return None;
        }
        let mut out = vec![0; n];
        self.file.read_exact(&mut out).ok()?;
        Some(out)
    }

    /// Where the block before block `at` begins, `at` counted from 0. The original reckons with 32 bits:
    /// `theirs`, another place from 2 GiB on.
    fn place(&mut self, at: i32, theirs: i64) -> i64 {
        let own = (i64::from(at) - 1) * BLOCK;
        if own == theirs {
            return own;
        }
        self.notices.add(
            &defects::DCM_129,
            "an ECAT file with a frame behind its first 2 GiB",
        );
        if self.fix { own } else { theirs }
    }

    fn say(&mut self, what: &str) {
        self.log.out(text![what, "\n"]);
    }

    fn read(&mut self, out: &mut EcatRead, prefs: &Prefs) -> Option<(DicomHeader, Image)> {
        let more = if self.fix { 0 } else { ADDED };
        let Some(head) = self.block(0, MAIN + more) else {
            self.say("Problem reading ECAT7 file!");
            return None;
        };
        if !head.starts_with(b"MATRIX") {
            return None;
        }
        out.is_ecat = true;
        let kind = u16::from_le_bytes([head[50], head[51]]);
        let big = kind > 255;
        let main = Bytes { data: head, big };
        let kind = main.short(50) as u16;
        if !(1..=14).contains(&kind) {
            self.log
                .out(text!["Unknown ECAT file type ", i32::from(kind), "\n"]);
            return None;
        }
        let Some(list) = self.block(BLOCK, 512) else {
            self.say("Error reading ECAT file (list header)");
            return None;
        };
        let list = Bytes { data: list, big };
        let at = list.int(20);
        let at = self.place(at, i64::from(at.wrapping_mul(512)) - BLOCK);
        let Some(first) = self.block(at, 512) else {
            self.say("Error reading ECAT file (image header)");
            return None;
        };
        let first = Frame::new(&Bytes { data: first, big });
        let bytes = match first.kind {
            BYTES => 1,
            SHORTS => 2,
            LONGS => 4,
            other => {
                self.log.out(text![
                    "Unknown or unsupported ECAT data type ",
                    i32::from(other),
                    "\n"
                ]);
                return None;
            }
        };
        let mut frames = self.frames(list, &first, big)?;
        self.sort(&mut frames);
        let first = if self.fix { frames[0].frame } else { first };
        let varies = frames.iter().any(|f| f.frame.scale != first.scale);
        if varies && bytes != 2 {
            self.log.error(text![
                "ECAT scale factor varies between volumes (check for updates) '",
                self.name,
                "'\n"
            ]);
            return None;
        }
        let times = frames.iter().map(|f| [f.frame.begins, f.frame.duration]);
        out.times = times.map(|its| its.map(|ms| ms as f32)).collect();
        let calibration = main.float(144);
        let voxels = self.voxels(&frames, bytes, varies.then_some(calibration), big)?;
        self.log.warning(text![
            "ECAT support VERY experimental (Spatial transforms unknown)\n"
        ]);
        let scales = if varies {
            [1.0, 1.0]
        } else {
            [first.scale, calibration]
        };
        self.describe(
            &main,
            &first,
            &frames,
            (scales, varies, bytes),
            voxels,
            prefs,
        )
    }

    /// The frames of all lists, in their order.
    fn frames(&mut self, mut list: Bytes, first: &Frame, big: bool) -> Option<Vec<Entry>> {
        let mut out: Vec<Entry> = Vec::new();
        let mut unlike = false;
        let mut been = HashSet::from([2]);
        while list.int(0).wrapping_add(list.int(12)) == LISTED as i32 {
            if !out.is_empty() {
                let next = list.int(4);
                if !been.insert(next) {
                    // The last full list points to the first: the original goes round for ever.
                    self.notices.add(
                        &defects::DCM_117,
                        "an ECAT file whose last list of frames is full",
                    );
                    break;
                }
                let at = self.place(next, i64::from(next.wrapping_sub(1).wrapping_mul(512)));
                let Some(read) = self.block(at, 512) else {
                    self.say("Error reading ECAT file (yet another list header)");
                    return None;
                };
                list = Bytes { data: read, big };
            }
            let used = list.int(12);
            if list.int(0).wrapping_add(used) != LISTED as i32 || used < 1 {
                break;
            }
            for k in 0..(used as usize).min(LISTED) {
                let [id, at, _, status] = [0, 4, 8, 12].map(|i| list.int(16 + k * 16 + i));
                let place = self.place(at, i64::from(at.wrapping_sub(1).wrapping_mul(512)));
                let Some(read) = self.block(place, 512) else {
                    self.say("Error reading ECAT file (yet another image header)");
                    return None;
                };
                let frame = Frame::new(&Bytes { data: read, big });
                if (frame.kind, frame.size) != (first.kind, first.size) {
                    self.log
                        .error(text!["Error: ECAT volumes have varying image dimensions\n"]);
                    unlike = true;
                }
                let entry = Entry {
                    id,
                    at,
                    status,
                    frame,
                };
                out.push(entry);
            }
            if list.int(0) > 0 || unlike {
                break;
            }
        }
        if out.is_empty() || unlike || out.len() >= MOST {
            self.say("Failure to extract ECAT7 images");
            if out.len() >= MOST {
                self.log.out(text!["Increase kMaxVols"]);
            }
            return None;
        }
        Some(out)
    }

    /// Frames in the order of their numbers, without those that were deleted (the original takes every
    /// entry as it comes).
    fn sort(&mut self, frames: &mut Vec<Entry>) {
        let mut sorted = frames.clone();
        sorted.retain(|f| f.status >= 0);
        if sorted.is_empty() {
            return;
        }
        sorted.sort_by_key(|f| f.id as u32);
        if sorted.iter().map(|f| f.at).eq(frames.iter().map(|f| f.at)) {
            return;
        }
        self.notices.add(
            &defects::DCM_118,
            "an ECAT file whose frames stand in another order, or were deleted",
        );
        if self.fix {
            *frames = sorted;
        }
    }

    /// Every frame's voxels; floats where each has a scale of its own (`calibration`: the file's).
    fn voxels(
        &mut self,
        frames: &[Entry],
        bytes: usize,
        calibration: Option<f32>,
        big: bool,
    ) -> Option<Vec<u8>> {
        let size = frames[0]
            .frame
            .size
            .map(|n| usize::try_from(n).unwrap_or(0));
        let n: usize = size.iter().product();
        let to = if calibration.is_some() { 4 } else { bytes };
        let there = self.file.metadata().map_or(0, |m| m.len()) as usize;
        let mut out = Vec::new();
        if n * bytes <= there {
            out.reserve_exact(n * to * frames.len());
        }
        for entry in frames {
            let at = i64::from(entry.at) * BLOCK;
            let read = if n * bytes > there {
                None
            } else {
                self.block(at, n * bytes)
            };
            let Some(mut read) = read else {
                if calibration.is_some() {
                    let left = there.saturating_sub(at.max(0) as usize).min(n * bytes);
                    self.log.out(text![
                        left,
                        " Error reading ECAT file (offset ",
                        at as u64,
                        " bytes ",
                        n * bytes,
                        ")\n"
                    ]);
                } else {
                    self.notices
                        .add(&defects::DCM_119, "an ECAT file that ends too soon");
                    if self.fix {
                        self.log.error(text![
                            "The ECAT file ends before its last frame: ",
                            self.name,
                            "\n"
                        ]);
                    }
                }
                return None;
            };
            if big {
                crate::voxels::swap(&mut read, bytes);
            }
            match calibration {
                None => out.extend_from_slice(&read),
                Some(calibration) => {
                    let scale = entry.frame.scale * calibration;
                    let values = read.as_chunks::<2>().0.iter();
                    out.extend(
                        values.flat_map(|&b| {
                            (f32::from(i16::from_le_bytes(b)) * scale).to_le_bytes()
                        }),
                    );
                }
            }
        }
        Some(out)
    }

    /// The image's headers.
    fn describe(
        &mut self,
        main: &Bytes,
        first: &Frame,
        frames: &[Entry],
        (scales, varies, bytes): ([f32; 2], bool, usize),
        voxels: Vec<u8>,
        prefs: &Prefs,
    ) -> Option<(DicomHeader, Image)> {
        let n = frames.len();
        let last = &frames[n - 1].frame;
        let mut step = first.duration as f32;
        if n > 1 {
            step = last.begins.wrapping_sub(first.begins) as f32 / (n - 1) as f32;
        }
        let part = |from: usize, n: usize| words(&main.data[from..from + n]);
        // What stands behind the patient's number.
        let put = if self.fix { 0 } else { ADDED };
        if (182..MAIN).any(|i| main.data[i] != 0) {
            self.notices.add(
                &defects::DCM_123,
                "the patient's name, the study's description and the dose of an ECAT file",
            );
        }
        let mut d = DicomHeader {
            patient_name: part(182 + put, 32),
            patient_id: part(166, 16),
            accession_number: part(182, put),
            series_description: part(296 + put, 32),
            protocol_name: part(154, 12),
            image_comments: part(66, 8),
            procedure_step_description: part(78, 32),
            ecat_dosage: main.float(458 + put),
            ecat_isotope_halflife: main.float(74),
            ..DicomHeader::default()
        };
        let system = i32::from(main.short(48) as u16);
        let slope = scales[0] * scales[1];
        if prefs.verbose != 0 {
            let (version, name) = (i32::from(main.short(46) as u16), self.name);
            let g = |v: f32| G(f64::from(v));
            let told = |tag, text: &Text| prefs.told(tag, text.as_bytes());
            let long = |v: f32, width: usize| cfmt::pad(&cfmt::g(f64::from(v), 12), width);
            for line in [
                text!["ECAT7 details for '", name, "'"],
                text![" Software version ", version],
                text![" System Type ", system],
                text![" Frame duration ", first.duration, "ms"],
                text![" Time between volumes ", g(step), "ms"],
                text![
                    " Patient name '",
                    told(tags::PATIENT_NAME, &d.patient_name),
                    "'"
                ],
                text![" Patient ID '", told(tags::PATIENT_ID, &d.patient_id), "'"],
                text![
                    " Accession number '",
                    told(tags::ACCESSION_NUMBER, &d.accession_number),
                    "'"
                ],
                text![
                    " Study description '",
                    told(tags::SERIES_DESCRIPTION, &d.series_description),
                    "'"
                ],
                text![
                    " Study type '",
                    told(tags::PROTOCOL_NAME, &d.protocol_name),
                    "'"
                ],
                text![" Isotope name '", &d.image_comments, "'"],
                text![" Isotope halflife ", g(d.ecat_isotope_halflife), "s"],
                text![" Radiopharmaceutical '", &d.procedure_step_description, "'"],
                text![" Dosage ", g(d.ecat_dosage), "bequerels/cc"],
            ] {
                self.log.out(text![&line, "\n"]);
            }
            if !varies {
                self.log
                    .out(text![" Scale factor ", long(scales[0], 12), "\n"]);
                self.log
                    .out(text![" ECAT calibration factor ", long(scales[1], 8), "\n"]);
            }
            self.log
                .out(text![" NIfTI scale slope ", long(slope, 12), "\n"]);
        }
        d.manufacturer = Manufacturer::Siemens;
        d.manufacturers_model_name = Text::from(system.to_string().as_str());
        d.bits_allocated = if varies { 32 } else { bytes as i32 * 8 };
        d.is_float = varies;
        d.bits_stored = 15; // (16 bits with a sign)
        let mm = first.mm.map(|cm| (f64::from(cm) * 10.0) as f32);
        d.xyz_mm[1..].copy_from_slice(&mm);
        d.tr = step;
        let [x, y, z] = first.size.map(i32::from);
        d.xyz_dim = [d.xyz_dim[0], x, y, z, n as i32];
        let mut h = file_header(&d, &mut self.log, &mut self.notices)?;
        let origin = |i: usize| {
            let n = f64::from(d.xyz_dim[i] as f32);
            ((n - 2.0) / 2.0 * f64::from(d.xyz_mm[i])) as f32
        };
        let p = h.pixdim;
        let m = [
            [-p[1], 0.0, 0.0, origin(1)],
            [0.0, -p[2], 0.0, origin(2)],
            [0.0, 0.0, -p[3], origin(3)],
            [0.0, 0.0, 0.0, 1.0],
        ];
        set_matrix(&mut h, &m, false, prefs, &mut self.log);
        if first.turned {
            self.log.warning(text![
                "ECAT volume appears to store spatial transformation matrix (please check for updates)\n"
            ]);
        }
        h.scl_slope = slope;
        self.tilt(main);
        Some((d, Image { header: h, voxels }))
    }

    /// The gantry's tilt, of which the original forgets the order of its bytes.
    fn tilt(&mut self, main: &Bytes) {
        let d = &main.data;
        let theirs = f32::from_le_bytes([d[110], d[111], d[112], d[113]]);
        let ours = main.float(110);
        if theirs == 0.0 && ours == 0.0 {
            return;
        }
        if ours.to_bits() != theirs.to_bits() {
            self.notices
                .add(&defects::DCM_120, "an ECAT file with a tilted gantry");
        }
        let shown = if self.fix { ours } else { theirs };
        self.log.out(text![
            "Warning: ECAT gantry tilt not supported ",
            G(f64::from(shown)),
            "\n"
        ]);
    }
}
