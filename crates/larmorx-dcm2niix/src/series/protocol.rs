// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The protocols two makers keep inside a file: Siemens' text in the series header (0029,1020)
//! (`siemensCsaAscii`), GE's compressed block (0025,101b) (`geProtocolBlock`); and how the original
//! looks a value up in them (`readKey` and its kin, `nii_dicom_batch.cpp`).

use std::path::Path;

use larmorx_core::defects::{self, Notices, UpstreamDefects};
use larmorx_core::miniz::{InflateStream, MZ_DEFAULT_WINDOW_BITS, MZ_STREAM_END, MZ_SYNC_FLUSH};
use larmorx_core::personal::PersonalDetails;

use crate::message::{Messages, text};
use crate::read::{atof, held};
use crate::text::{ROOM_LARGE, Text};
use crate::{DicomHeader, Prefs};

/// A protocol's text.
pub(super) struct Protocol {
    bytes: Vec<u8>,
    /// The part keys are looked for in.
    from: usize,
    len: usize,
}

/// Where `part` first occurs (Horspool's search: a sidecar looks for up to 250 keys in 100 kB).
fn find(bytes: &[u8], part: &[u8]) -> Option<usize> {
    let (&last, before) = part.split_last()?;
    let mut skip = [part.len(); 256];
    for (i, &b) in before.iter().enumerate() {
        skip[usize::from(b)] = before.len() - i;
    }
    let mut at = before.len();
    while let Some(&b) = bytes.get(at) {
        if b == last && bytes[at - before.len()..at] == *before {
            return Some(at - before.len());
        }
        at += skip[usize::from(b)];
    }
    None
}

impl Protocol {
    /// What follows `key` on its line.
    pub fn after(&self, key: &str) -> Option<&[u8]> {
        let part = &self.bytes[self.from..self.from + self.len];
        let at = self.from + find(part, key.as_bytes())?;
        // The line may pass the part's end: the original counts from the key on.
        let end = (at + self.len.max(key.len())).min(self.bytes.len());
        let line = &self.bytes[at + key.len()..end];
        let stop = line.iter().position(|&b| b == b'\n');
        Some(&line[..stop.unwrap_or(line.len())])
    }

    /// All digits of the line as one number (`readKey`).
    pub fn whole(&self, key: &str) -> Option<i32> {
        let digits = self.after(key)?.iter().filter(|b| b.is_ascii_digit());
        let append = |n: i32, b: &u8| n.wrapping_mul(10).wrapping_add(i32::from(b - b'0'));
        Some(digits.fold(0, append))
    }

    /// All digits, points and signs of the line as one number (`readKeyFloat`).
    pub fn number(&self, key: &str) -> Option<f32> {
        let kept = |b: &u8| b.is_ascii_digit() || matches!(b, b'.' | b'-');
        let number: Vec<u8> = self.after(key)?.iter().copied().filter(kept).collect();
        (!number.is_empty()).then(|| atof(&number) as f32)
    }

    /// Whether `key` occurs.
    pub fn has(&self, key: &str) -> bool {
        self.after(key).is_some()
    }

    /// The text between the line's quotes, single or double (`readKeyStr`).
    pub fn text(&self, key: &str) -> Text {
        self.text_of(key, ROOM_LARGE)
    }

    /// ... of at most `room` characters.
    pub fn text_of(&self, key: &str, room: usize) -> Text {
        let mut out = Vec::new();
        let mut quoted = false;
        for &b in self.after(key).unwrap_or_default() {
            if b == b'"' {
                if !out.is_empty() {
                    break;
                }
                quoted = true;
            } else if quoted && out.len() < room {
                out.push(b);
            }
        }
        out.retain(|&b| b != 0);
        let mut text = Text::new();
        text.push(&out);
        text
    }
}

/// What the conversion asks of a Siemens protocol.
#[derive(Clone, Debug, Default)]
pub(super) struct Siemens {
    /// The order the slices are measured in: 1 ascending, 2 descending, 4 interleaved.
    pub slice_mode: i32,
    /// Microseconds without measurement in each repetition.
    pub delay_in_tr: f32,
    /// Echoes.
    pub contrasts: i32,
    /// Inversions of an MP2RAGE (2) or MPRAGE (1); 0: not told.
    pub inversions: i32,
    /// The first two inversion times, microseconds.
    pub inversion_times: [Option<f32>; 2],
    pub sequence_file: Text,
    pub protocol_name: Text,
}

/// Where the text begins in the binary form of the header (`phoenixOffsetCSASeriesHeader`); 0: not
/// found; 1: not that form.
fn phoenix(b: &[u8], log: &mut Messages) -> usize {
    if b.len() < 36 {
        return 0;
    }
    if &b[..4] != b"SV10" {
        return 1;
    }
    let whole = |at: usize| {
        let four = b.get(at..at + 4)?;
        Some(i32::from_le_bytes([four[0], four[1], four[2], four[3]]))
    };
    let tags = whole(8).unwrap_or(0);
    if b[12] != 77 || tags < 1 {
        return 0;
    }
    let mut at = 16;
    for _ in 0..tags {
        let (Some(items), Some(name)) = (whole(at + 76), b.get(at..at + 64)) else {
            return 0;
        };
        if items > 128 {
            log.error(text![
                items,
                " n_tags CSA Series Header corrupted (0029,1020 ) see issue 633.\n"
            ]);
            return 1;
        }
        at += 84;
        if Text::from_c(name) == *"MrPhoenixProtocol" {
            return at;
        }
        for _ in 0..items {
            let Some(len) = whole(at + 4).and_then(|n| usize::try_from(n).ok()) else {
                return 0;
            };
            at += 16 + len.div_ceil(4) * 4;
        }
    }
    0
}

/// The text of a Siemens file's protocol, where it has one.
pub(super) fn siemens_text(path: &Path, d: &DicomHeader, log: &mut Messages) -> Option<Protocol> {
    let [at, len] = [d.csa.series_header_offset, d.csa.series_header_length];
    if at < 0 || len < 8 {
        return None;
    }
    let bytes = held(path, at as u64, len as usize)?;
    let binary = phoenix(&bytes, log);
    let binary = if binary < bytes.len() { binary } else { 0 };
    let from = binary + find(&bytes[binary..], b"### ASCCONV BEGIN")?;
    let len = find(&bytes[from..], b"### ASCCONV END").unwrap_or(bytes.len() - from);
    Some(Protocol { bytes, from, len })
}

/// The protocol of a Siemens file; everything empty where it has none.
pub(super) fn siemens(path: &Path, d: &DicomHeader, log: &mut Messages) -> Siemens {
    let mut out = Siemens {
        slice_mode: -1,
        delay_in_tr: -0.001,
        ..Siemens::default()
    };
    let Some(p) = siemens_text(path, d, log) else {
        return out;
    };
    out.slice_mode = p.whole("sSliceArray.ucMode").unwrap_or(-1);
    out.delay_in_tr = p.number("lDelayTimeInTR").unwrap_or(0.0);
    out.contrasts = p.whole("lContrasts").unwrap_or(0);
    out.inversions = p.whole("lInvContrasts").unwrap_or(0);
    out.inversion_times = ["alTI[0]", "alTI[1]"].map(|key| p.number(key));
    out.sequence_file = p.text("tSequenceFileName");
    out.protocol_name = p.text("tProtocolName");
    out
}

/// What the conversion asks of a GE protocol.
#[derive(Clone, Debug, Default)]
pub(super) struct Ge {
    /// 1 interleaved, 0 one after the other, -1 not told.
    pub slice_order: i32,
    pub view_order: i32,
    pub multi_band: i32,
    pub slices: i32,
    /// Seconds between two groups of slices; -1: not the same each time.
    pub group_delay: f32,
    /// The imaging options.
    pub options: Text,
    /// The sequence's name.
    pub sequence: Text,
}

/// The protocol of a GE file, where it can be read.
pub(super) fn ge(
    path: &Path,
    d: &DicomHeader,
    prefs: &Prefs,
    log: &mut Messages,
    notices: &mut Notices,
) -> Option<Ge> {
    let [at, len] = [d.protocol_block_start_ge, d.protocol_block_length_ge];
    if at < 0 || len < 20 {
        return None;
    }
    let packed = held(path, at as u64, len as usize)?;
    let (packed, tail) = packed.split_at(packed.len() - 8);
    if packed[..3] != [31, 139, 8] {
        return None;
    }
    let mut begin = 10;
    for flag in [0x08, 0x10] {
        if packed[3] & flag != 0 {
            // A file name, a comment.
            let name = packed.get(begin..).unwrap_or_default();
            begin += name.iter().position(|&b| b == 0).unwrap_or(name.len()) + 1;
        }
    }
    let size = u32::from_le_bytes([tail[4], tail[5], tail[6], tail[7]]);
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size as usize).ok()?;
    bytes.resize(size as usize, 0);
    let mut stream = InflateStream::new(UpstreamDefects::Fix);
    stream.init2(-MZ_DEFAULT_WINDOW_BITS);
    let packed = packed.get(begin..).unwrap_or_default();
    if stream.inflate(packed, &mut bytes, MZ_SYNC_FLUSH).ret != MZ_STREAM_END {
        return None;
    }
    if bytes.starts_with(b"<?") {
        log.warning(text![
            "New XML-based GE Protocol Block is not yet supported: please report issue on dcm2niix Github page\n"
        ]);
    }
    let len = bytes.len();
    let p = Protocol {
        bytes,
        from: 0,
        len,
    };
    let mut out = Ge {
        slice_order: p.whole("\nSLICEORDER").unwrap_or(-1),
        view_order: p.whole("VIEWORDER").unwrap_or(0),
        multi_band: p.whole("MBACCEL").unwrap_or(0),
        slices: p.whole("NOSLC").unwrap_or(0),
        group_delay: p.number("DELACQNOAV").unwrap_or(0.0),
        options: p.text("IOPT"),
        sequence: p.text("PSEQ"),
    };
    if out.options.contains("MPh") {
        if p.text("DELACQ") == *"Minimum" {
            out.group_delay = 0.0;
        }
        if out.options.contains("MPhVar") {
            out.group_delay = -1.0;
        }
    }
    if prefs.verbose > 1 {
        // (The original prints up to a zero byte, which the text need not hold.)
        if !p.bytes.contains(&0) {
            notices.add(&defects::DCM_127, "the protocol of a GE scanner, printed");
        }
        log.out(text![
            "GE Protocol Block ",
            path.as_os_str().as_encoded_bytes(),
            " bytes ",
            d.protocol_block_length_ge,
            " compressed, ",
            size as i32,
            " uncompressed @ ",
            at,
            "\n ViewOrder ",
            out.view_order,
            " SliceOrder ",
            out.slice_order,
            "\n",
            // (The protocol is a private element.)
            if prefs.details == PersonalDetails::Remove {
                b"removed".to_vec()
            } else {
                Text::from_c(&p.bytes).as_bytes().to_vec()
            },
            "\n"
        ]);
    }
    Some(out)
}
