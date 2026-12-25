// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! A PAR file's lines: `#` comments, of which one tells the version, `.` lines that tell the scan,
//! and a row of numbers for each slice.

use larmorx_core::cscan::{is_c_space, strtof};
use larmorx_core::defects;

use super::Reader;
use crate::DicomHeader;
use crate::csa::whole;
use crate::header::MAX_FRAMES;
use crate::message::text;
use crate::read::{atof, atoi};
use crate::series::letters::{letters, plain};
use crate::text::{ROOM, Text};

/// The bytes the original reads of a line at a time.
const LINE: usize = 2047;
/// Its room for a word.
const WORD: usize = 50;
/// The numbers of a row it keeps.
const COLUMNS: usize = 50;

/// The header's texts one behind the other, as the original's structure keeps them: what is written past
/// one's room stands in those behind it.
#[derive(Clone, Debug)]
struct Texts(Vec<u8>);

/// Their places.
#[derive(Clone, Copy, Debug)]
enum Of {
    PatientId,
    PatientOrient,
    PatientName,
    AccessionNumber,
    SeriesDescription,
    StudyId,
    SequenceName,
    ProtocolName,
    SequenceVariant,
    ScanningSequence,
    PatientBirthDate,
    PatientAge,
    StudyDate,
    StudyTime,
}

impl Texts {
    fn new() -> Texts {
        Texts(vec![0; ROOM * (Of::StudyTime as usize + 1)])
    }

    fn put(&mut self, of: Of, text: &[u8]) {
        let room = &mut self.0[of as usize * ROOM..];
        for (to, &b) in room.iter_mut().zip(text.iter().chain(b"\0")) {
            *to = b;
        }
    }

    fn get(&self, of: Of) -> Text {
        Text::from_c(&self.0[of as usize * ROOM..])
    }

    fn into_header(self, d: &mut DicomHeader) {
        d.patient_id = self.get(Of::PatientId);
        d.patient_orient = self.get(Of::PatientOrient);
        d.patient_name = self.get(Of::PatientName);
        d.accession_number = self.get(Of::AccessionNumber);
        d.series_description = self.get(Of::SeriesDescription);
        d.study_id = self.get(Of::StudyId);
        d.sequence_name = self.get(Of::SequenceName);
        d.protocol_name = self.get(Of::ProtocolName);
        d.sequence_variant = self.get(Of::SequenceVariant);
        d.scanning_sequence = self.get(Of::ScanningSequence);
        d.patient_birth_date = self.get(Of::PatientBirthDate);
        d.patient_age = self.get(Of::PatientAge);
        d.study_date = self.get(Of::StudyDate);
        d.study_time = self.get(Of::StudyTime);
    }
}

/// How many of everything a scan has, as the file's top tells.
#[derive(Clone, Copy, Debug)]
pub(super) struct Counts {
    pub b_values: i32,
    pub gradients: i32,
    pub cardiac: i32,
    pub echoes: i32,
    pub dynamics: i32,
    pub mixes: i32,
    pub labels: i32,
}

impl Counts {
    /// Volumes, of one image type.
    pub fn volumes(&self) -> i32 {
        [
            self.b_values,
            self.labels,
            self.cardiac,
            self.echoes,
            self.dynamics,
            self.mixes,
        ]
        .into_iter()
        .fold(self.gradients, i32::wrapping_mul)
    }

    /// `a*b*c` of a message.
    pub fn shown(&self, slices: i32) -> String {
        [
            slices,
            self.gradients,
            self.b_values,
            self.cardiac,
            self.echoes,
            self.dynamics,
            self.mixes,
            self.labels,
        ]
        .map(|n| n.to_string())
        .join("*")
    }
}

/// What the top of the file tells.
#[derive(Clone, Debug)]
pub(super) struct Scan {
    pub header: DicomHeader,
    /// Ten times the version (42); 0: not told.
    pub version: i32,
    pub counts: Counts,
    /// Volumes the file should have (0: no heading before the rows).
    pub volumes: i32,
    /// Version 3 tells for the whole scan what the others tell for each slice: columns, rows, bits,
    /// thickness and gap.
    columns: i32,
    lines: i32,
    bits: i32,
    thick: f32,
    gap: f32,
}

/// A slice's line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    pub slice: f32,
    pub echo: f32,
    pub dynamic: f32,
    pub cardiac: f32,
    /// 0 magnitude, 1 real, 2 imaginary, 3 phase, 18 a field map in Hz, others for what was computed.
    pub kind: f32,
    pub sequence: f32,
    pub bits: f32,
    pub columns: f32,
    pub lines: f32,
    pub intercept: f32,
    pub slope: f32,
    /// Philips' scale slope.
    pub scale: f32,
    /// Degrees about AP, FH and RL.
    pub angulation: [f32; 3],
    /// Mm along RL, AP and FH.
    pub position: [f32; 3],
    /// Between slices.
    pub step: f32,
    pub orient: i32,
    pub size: [f32; 2],
    pub te: f32,
    /// When its dynamic scan began, s.
    pub begins: f32,
    pub trigger: f32,
    pub b: f32,
    /// ms.
    pub inversion: f32,
    pub b_number: f32,
    pub gradient: f32,
    /// Along RL, AP and FH.
    pub direction: [f32; 3],
    pub label: f32,
    /// What the file had told of the scan's shape by then.
    pub shape: Shape,
}

/// The counts of the file's top.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    pub counts: Counts,
    pub slices: i32,
    /// Volumes of one kind; 0 before the rows' heading.
    pub volumes: i32,
}

impl Scan {
    pub fn shape(&self) -> Shape {
        Shape {
            counts: self.counts,
            slices: self.header.xyz_dim[3],
            volumes: self.volumes,
        }
    }
}

/// A line's words.
fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|&b| is_c_space(b)).filter(|w| !w.is_empty())
}

/// The first nine words of a line as the original keeps them, in rooms of fifty bytes one behind the
/// other: a longer word goes on into the next room, whose own word then ends it.
fn nine(line: &[u8]) -> [Vec<u8>; 9] {
    let mut memory = [0u8; WORD * 9];
    for (i, word) in words(line).take(9).enumerate() {
        let room = &mut memory[i * WORD..];
        let n = word.len().min(room.len() - 1);
        room[..n].copy_from_slice(&word[..n]);
        room[n] = 0;
    }
    std::array::from_fn(|i| {
        let room = memory[i * WORD..].split(|&b| b == 0);
        room.into_iter().next().unwrap_or_default().to_vec()
    })
}

/// A text without letters that trouble a file's name (`cleanStr`): marked letters without their marks,
/// `_` for blanks and signs, one for several.
fn clean(text: &[u8]) -> Text {
    let mut out: Vec<u8> = Vec::with_capacity(text.len());
    for &b in text {
        let b = plain(b);
        let b = if !b.is_ascii() || b" ,/\\%*\t\n\x0b\r\0".contains(&b) {
            b'_'
        } else {
            b
        };
        if b != b'_' || out.last() != Some(&b'_') {
            out.push(b);
        }
    }
    if out.last() == Some(&b'_') {
        out.pop();
    }
    out.truncate(ROOM - 1);
    if out.len() == ROOM - 1 && out[ROOM - 2] == b'_' {
        out.truncate(ROOM - 3);
    }
    Text::from_c(&out)
}

impl Row {
    /// The numbers of a line; those of version 3 stand elsewhere.
    fn read(line: &[u8], scan: &Scan) -> Row {
        let last = match scan.version {
            v if v < 40 => 29,
            40 => 47,
            41 => 48,
            _ => 49,
        };
        let mut n = [0f32; COLUMNS];
        let mut rest = line;
        for n in &mut n[..=last] {
            let (value, used) = strtof(rest);
            *n = value;
            rest = &rest[used..];
        }
        let old = scan.version < 40;
        let at = |i: usize| match i {
            _ if !old => n[i],
            11..=13 | 16..=21 => n[i - 4],
            25 | 28..=33 => n[i - 6],
            _ => 0.0, // (not told, or for the whole scan)
        };
        Row {
            slice: n[0],
            echo: n[1],
            dynamic: n[2],
            cardiac: n[3],
            kind: n[4],
            sequence: n[5],
            bits: if old { scan.bits as f32 } else { at(7) },
            columns: if old { scan.columns as f32 } else { at(9) },
            lines: if old { scan.lines as f32 } else { at(10) },
            intercept: at(11),
            slope: at(12),
            scale: at(13),
            angulation: [at(16), at(17), at(18)],
            position: [at(21), at(19), at(20)],
            step: if old {
                scan.thick + scan.gap
            } else {
                at(22) + at(23)
            },
            orient: whole(f64::from(at(25))),
            size: [at(28), at(29)],
            te: at(30),
            begins: at(31),
            trigger: at(32),
            b: at(33),
            inversion: at(40),
            b_number: at(41),
            gradient: at(42),
            direction: [at(47), at(45), at(46)],
            label: at(48),
            shape: scan.shape(),
        }
    }
}

impl Reader<'_> {
    /// Reads the lines; `None`: the file cannot be used.
    pub(super) fn lines(&mut self, bytes: &[u8]) -> Option<(Scan, Vec<Row>)> {
        let mut scan = Scan {
            header: DicomHeader::default(),
            version: 0,
            counts: Counts {
                b_values: 1,
                gradients: 1,
                cardiac: 1,
                echoes: 1,
                dynamics: 1,
                mixes: 1,
                labels: 1,
            },
            volumes: 0,
            columns: 128,
            lines: 128,
            bits: 16,
            thick: 2.0,
            gap: 0.0,
        };
        let (mut rows, mut texts) = (Vec::new(), Texts::new());
        let mut rest = bytes;
        while !rest.is_empty() {
            let most = rest.len().min(LINE);
            let n = rest[..most].iter().position(|&b| b == b'\n');
            let (line, after) = rest.split_at(n.map_or(most, |n| n + 1));
            rest = after;
            let line = line.split(|&b| b == 0).next().unwrap_or_default();
            match line.first() {
                None => {
                    // (The original asks for the same line again, for ever.)
                    self.notices
                        .add(&defects::DCM_113, "a line without letters in a PAR file");
                }
                Some(b'#') => {
                    let begun = scan.volumes != 0;
                    self.comment(&line[1..], &mut scan)?;
                    if !begun && scan.volumes != 0 && !rows.is_empty() {
                        // A damaged line of the top, which has lost its point.
                        self.notices.add(
                            &defects::DCM_113,
                            "a line of a PAR file's top that reads as a slice",
                        );
                        if self.notices.fix() {
                            rows.clear();
                        }
                    }
                }
                Some(b'.') => self.told(&line[1..], &mut scan, &mut texts),
                Some(_) if line.len() < 24 => {}
                Some(_) => {
                    if scan.version < 20 {
                        self.log.error(text![
                            "PAR files should have 'CLINICAL TRYOUT' line with a version from 2.0-4.2: ",
                            self.name,
                            "\n"
                        ]);
                        return None;
                    }
                    let row = Row::read(line, &scan);
                    if whole(f64::from(row.slice)) != 0 {
                        rows.push(row);
                    }
                }
            }
        }
        texts.into_header(&mut scan.header);
        Some((scan, rows))
    }

    /// A comment: the version, or the heading of the rows.
    fn comment(&mut self, line: &[u8], scan: &mut Scan) -> Option<()> {
        let its: Vec<&[u8]> = words(line).take(8).collect();
        let is = |i: usize, word: &[u8]| its.get(i) == Some(&word);
        if is(0, b"sl") && is(1, b"ec") {
            let slices = scan.header.xyz_dim[3];
            scan.volumes = scan.counts.volumes();
            let all = slices.wrapping_mul(scan.volumes);
            if all >= MAX_FRAMES as i32 {
                self.log.error(text![
                    "Use dicm2nii or increase kMaxSlice2D to be more than ",
                    all,
                    "\n"
                ]);
                self.shape("label", &scan.counts, slices);
                return None;
            }
        }
        if is(1, b"TRYOUT") {
            let word = its.get(6).copied().unwrap_or_default();
            let mut version = word.strip_prefix(b"V");
            if version.is_none() {
                // The original takes the number of the PAR file before this one, or what memory holds.
                self.notices
                    .add(&defects::DCM_113, "a PAR file whose version has no `V`");
                version = self.notices.fix().then_some(word);
            }
            if version == Some(b"") {
                version = its.get(7).copied();
            }
            scan.version = whole((atof(version.unwrap_or_default()) * 10.0).round());
            if scan.version <= 29 {
                self.log.out(text![
                    "Unsupported old PAR version ",
                    larmorx_core::cfmt::f(f64::from(scan.version) / 10.0, 2),
                    " (use dicm2nii)\n"
                ]);
                return None;
            }
        }
        Some(())
    }

    /// The line that tells how many of everything there should be.
    pub(super) fn shape(&mut self, last: &str, counts: &Counts, slices: i32) {
        self.log.out(text![
            "  slices*grad*bval*cardiac*echo*dynamic*mix*",
            last,
            " = ",
            counts.shown(slices),
            "\n"
        ]);
    }

    /// A line's words from `from` on, joined without the blanks between them, as a text of the header.
    /// The original takes the first eight words of a line, doubles the end of a long one, and writes past
    /// the text's room.
    fn joined(&mut self, line: &[u8], from: usize, mut raw: impl FnMut(&[u8])) -> Text {
        let theirs = nine(line)[from..8].concat();
        let ours: Vec<u8> = words(line).skip(from).flatten().copied().collect();
        if theirs != ours || ours.len() >= ROOM {
            self.notices.add(
                &defects::DCM_106,
                "a text of more than five words, or a long one, in a PAR file",
            );
        }
        let reproduce = self.notices.reproduce();
        if reproduce {
            raw(&theirs);
        }
        let text = if reproduce { &theirs } else { &ours };
        let mut kept = Vec::with_capacity(text.len());
        letters(text, &mut self.notices, &mut |b| {
            kept.push(b.unwrap_or(b'_'));
        });
        clean(&kept)
    }

    /// ... at its place among the others.
    fn name(&mut self, texts: &mut Texts, of: Of, line: &[u8], from: usize) {
        let text = self.joined(line, from, |raw| texts.put(of, raw));
        texts.put(of, text.as_bytes());
    }

    /// A line about the scan.
    fn told(&mut self, line: &[u8], scan: &mut Scan, texts: &mut Texts) {
        let w = if self.notices.fix() {
            let mut its = words(line).map(<[u8]>::to_vec);
            std::array::from_fn(|_| its.next().unwrap_or_default())
        } else {
            nine(line)
        };
        let is = |i: usize, word: &str| w[i] == word.as_bytes();
        let number = |i: usize| atof(&w[i]) as f32;
        let d = &mut scan.header;
        let begins = |a: &str, b: &str| is(0, a) && is(1, b);
        if begins("Acquisition", "nr") {
            d.acquisition_num = atoi(&w[3]);
            d.series_num = d.acquisition_num.into();
        } else if begins("Recon", "resolution") {
            (scan.columns, scan.lines) = (atoi(&w[5]), atoi(&w[6]));
        } else if begins("Slice", "gap") {
            scan.gap = number(4);
        } else if begins("Slice", "thickness") {
            scan.thick = number(4);
        } else if begins("Repetition", "time") {
            d.tr = number(4);
        } else if begins("Patient", "name") {
            self.name(texts, Of::PatientName, line, 3);
        } else if begins("Technique", ":") {
            // The original keeps the scan's technique as the patient's number.
            self.notices
                .add(&defects::DCM_105, "a PAR file, which tells no patient ID");
            if self.notices.reproduce() {
                self.name(texts, Of::PatientId, line, 2);
            }
        } else if begins("Protocol", "name") {
            self.name(texts, Of::ProtocolName, line, 3);
        } else if begins("Examination", "name") {
            d.image_comments = self.joined(line, 3, |_| {});
        } else if begins("Series", "Type") {
            self.name(texts, Of::SeriesDescription, line, 3);
        } else if begins("Examination", "date/time") {
            if let (
                [y0, y1, y2, y3, _, m0, m1, _, d0, d1, ..],
                [h0, h1, _, n0, n1, _, s0, s1, ..],
            ) = (w[3].as_slice(), w[5].as_slice())
            {
                let date = [*y0, *y1, *y2, *y3, *m0, *m1, *d0, *d1];
                let time = [*h0, *h1, *n0, *n1, *s0, *s1];
                texts.put(Of::StudyDate, &date);
                texts.put(Of::StudyTime, &time);
                d.date_time = atof(&date) * 1_000_000.0 + atof(&time);
            }
        } else if begins("Off", "Centre") {
            d.stack_offcentre[2] = number(5);
            d.stack_offcentre[3] = number(6);
            d.stack_offcentre[1] = number(7);
        } else if begins("Patient", "position") {
            let first = |i: usize| w[i].first().copied().unwrap_or(0).to_ascii_uppercase();
            texts.put(Of::PatientOrient, &[first(3), first(4), first(5)]);
        }
        if is(1, "pixel") && is(2, "size") {
            scan.bits = atoi(&w[8]);
        }
        if is(0, "Number") && is(2, "label") {
            scan.counts.labels = atoi(&w[7]).max(1);
        }
        if is(0, "Max.") {
            self.most(&w, scan);
        }
    }

    /// `Max. number of ...`.
    fn most(&mut self, w: &[Vec<u8>; 9], scan: &mut Scan) {
        let counts = &mut scan.counts;
        let mut of = w[3].clone();
        if of == b"Diffusion" {
            // (Release 11's spelling.)
            if atoi(&w[6]) != counts.b_values {
                self.notices.add(
                    &defects::DCM_107,
                    "a PAR file with a capital letter in `Diffusion values`",
                );
            }
            if self.notices.fix() {
                of.make_ascii_lowercase();
            }
        }
        match of.as_slice() {
            b"slices/locations" => scan.header.xyz_dim[3] = atoi(&w[5]),
            b"diffusion" => counts.b_values = atoi(&w[6]),
            b"gradient" => counts.gradients = atoi(&w[6]),
            b"cardiac" => counts.cardiac = atoi(&w[6]),
            b"echoes" => {
                counts.echoes = atoi(&w[5]);
                scan.header.is_multi_echo |= counts.echoes > 1;
            }
            b"dynamics" => counts.dynamics = atoi(&w[5]),
            b"mixes" => {
                counts.mixes = atoi(&w[5]);
                if counts.mixes > 1 {
                    self.log.error(text![
                        "maxNumberOfMixes > 1. Please update this software to support these images\n"
                    ]);
                }
            }
            _ => {}
        }
    }
}
