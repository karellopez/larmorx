// SPDX-License-Identifier: Apache-2.0
//! The outlines that CMA's drawing tool writes, a text file a slice (`.otl`), read as a volume of labels
//! (`specs/mri_convert.md` §4.2).

use larmorx_core::cscan::{sscanf_i32, strtol10};
use larmorx_core::defects::{
    FS_1054, FS_1055, FS_1056, FS_1057, FS_1060, FS_1141, FS_1142, FS_1143, FS_1144, FS_1145,
};
use larmorx_fs_core::clib::is_c_space;
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::mri::ctab::ColorTable;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::c_str;
use larmorx_fs_core::{Process, Stop};

use super::say_all;

/// The space that the outlines are drawn in.
const SPACE: i32 = 512;
/// The most labels that claim a place, and that are listed as unknown.
const CLAIMS: usize = 10;
const UNKNOWN: usize = 100;
/// The largest label.
const LARGEST: i32 = 5307;
/// FreeSurfer's room for a line, and the files it may have open.
const LINE: usize = 1024;
const OPEN_FILES: i32 = 1020;
/// The places FreeSurfer's fill can go through before it is out of stack: 48 bytes each.
const DEEPEST: usize = (8 * 1024 * 1024 - 32 * 1024) / 48;

/// What the command line asks of the series.
pub(super) struct Asked<'a> {
    pub name: &'a [u8],
    pub width: i32,
    pub height: i32,
    pub slices: i32,
    pub colours: &'a [u8],
    pub voxels: bool,
    pub translate: bool,
    pub zero: bool,
}

/// `MRIreadOtl`: the volume of labels; none after an error.
pub(super) fn read(p: &mut Process, asked: &Asked) -> Result<Option<Mri>, Stop> {
    let or_space = |n: i32| if n <= 0 { SPACE } else { n };
    let (w, h, k) = (or_space(asked.width), or_space(asked.height), asked.slices);
    let name = c_str(asked.name);
    let dot = name.iter().rposition(|&c| c == b'.');
    let end = dot.and_then(|d| name[..d].iter().rposition(|c| !c.is_ascii_digit()));
    let Some(end) = end else {
        error(p, &[b"MRIreadOtl(): bad file name: ", name]);
        return Ok(None);
    };
    let file = |n: i32| [&name[..=end], format!("{n}.otl").as_bytes()].concat();
    let before = p.errno;
    let there = (1..=k).any(|n| CFile::open(&file(n), b"r").is_ok());
    p.errno = before;
    if !there {
        let (first, last) = if k < 1 {
            p.note(&FS_1142, "an empty name");
            (Vec::new(), name.to_vec())
        } else {
            (file(1), file(k))
        };
        let head = b"MRIreadOtl(): couldn't find any file between ";
        error(p, &[head, &first, b" and ", &last]);
        return Ok(None);
    }
    if !asked.voxels {
        return p.mri_alloc_header(w, h, k, types::SHORT, 1).map(Some);
    }
    let mut m = p.mri_alloc_sequence(w, h, k, types::SHORT, 1)?;
    let Some(table) = p.ctab_read_ascii(asked.colours) else {
        let head = b"MRIreadOtl(): error reading color file ";
        error(p, &[head, asked.colours]);
        return Ok(None);
    };
    let mut series = Series {
        asked,
        table,
        unknown: Vec::new(),
        with_exterior: false,
        without: false,
    };
    let mut opened = 0;
    for n in 1..=k {
        let Ok(stream) = CFile::open(&file(n), b"r") else {
            p.errno = 2;
            continue;
        };
        opened += 1;
        if opened > OPEN_FILES {
            p.note(&FS_1143, "every slice read");
        }
        let mut lines = Lines {
            file: stream,
            line: Vec::new(),
        };
        let slice = m.vox_per_slice as usize * 2;
        let Some(voxels) = m.voxels.as_deref_mut() else {
            return Ok(None);
        };
        let voxels = &mut voxels[(n - 1) as usize * slice..][..slice];
        if !series.slice(p, &mut lines, n, [w, h], voxels)? {
            return Ok(None);
        }
    }
    if opened == 0 {
        let head = b"MRIreadOtl(): found at least one file between ";
        error(
            p,
            &[
                head,
                &file(1),
                b" and ",
                &file(k),
                b" but couldn't open it!",
            ],
        );
        return Ok(None);
    }
    if series.unknown.is_empty() {
        say_all(p, &[b"no unknown labels"]);
    } else {
        say_all(p, &[b"unknown labels:"]);
        for label in series.unknown.iter().take(UNKNOWN) {
            say_all(p, &[b"  ", label]);
        }
    }
    let g = &mut m.geom;
    (g.x, g.y, g.z) = ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
    g.c = [0.0; 3];
    Ok(Some(m))
}

/// FreeSurfer's error line, `errno` cleared first.
fn error(p: &mut Process, parts: &[&[u8]]) {
    p.errno = 0;
    p.error_printf(codes::BAD_FILE, &parts.concat());
}

/// A file's lines as `fgets` gives them: at the end the last one stays.
struct Lines {
    file: CFile,
    line: Vec<u8>,
}

impl Lines {
    fn next(&mut self, p: &mut Process) {
        match self.file.fgets(LINE) {
            Ok(Some(line)) => self.line = c_str(&line).to_vec(),
            Ok(None) => {}
            Err(e) => {
                p.errno = e;
                p.error_printf(codes::BAD_FILE, b"read_otl_file(): could not read file");
            }
        }
    }

    fn is(&self, word: &str) -> bool {
        self.line.starts_with(word.as_bytes())
    }

    /// Reads on to a line that starts so; false at the end of the file.
    fn until(&mut self, p: &mut Process, word: &str, mut each: impl FnMut(&[u8])) -> bool {
        loop {
            if self.file.feof() {
                return false;
            }
            self.next(p);
            each(&self.line);
            if self.is(word) {
                return true;
            }
        }
    }
}

/// The numbers after a line's first word, as `sscanf` reads them; those it does not find stay.
fn numbers(line: &[u8], to: &mut [i32]) {
    let start = line
        .iter()
        .position(|&c| !is_c_space(c))
        .unwrap_or(line.len());
    let word = line[start..].iter().position(|&c| is_c_space(c));
    let mut rest = &line[word.map_or(line.len(), |n| start + n)..];
    for to in to {
        let (v, used) = strtol10(rest);
        if used == 0 {
            return;
        }
        *to = v as i32;
        rest = &rest[used..];
    }
}

/// A line's text from a place on, without its new line.
fn text(line: &[u8], from: usize) -> Vec<u8> {
    let text = line.get(from..).unwrap_or_default();
    let end = text.iter().rposition(|&c| c == b'\n').unwrap_or(text.len());
    text[..end].to_vec()
}

fn find(text: &[u8], word: &[u8]) -> Option<usize> {
    text.windows(word.len()).position(|w| w == word)
}

/// What is said of an outline before its points.
#[derive(Default)]
struct Header {
    points: i32,
    columns: i32,
    kind: Vec<u8>,
    seed: [i32; 2],
    label: Vec<u8>,
}

struct Series<'a> {
    asked: &'a Asked<'a>,
    table: ColorTable,
    unknown: Vec<Vec<u8>>,
    /// Whether the label before had one of FS-1060's words, all of them, or none.
    with_exterior: bool,
    without: bool,
}

impl Series<'_> {
    /// A slice's file; false after an error.
    fn slice(
        &mut self,
        p: &mut Process,
        lines: &mut Lines,
        n: i32,
        [w, h]: [i32; 2],
        voxels: &mut [u8],
    ) -> Result<bool, Stop> {
        let fail = |p: &mut Process, what: &str| {
            error(p, &[format!("{what} in otl file {n}").as_bytes()]);
            Ok(false)
        };
        lines.next(p);
        if !lines.is("GDF FILE VERSIO") {
            p.note(&FS_1054, "the message");
            let what = format!("otl slice {n} does not appear to be a GDF file");
            error(p, &[what.as_bytes()]);
            return Ok(false);
        }
        if !lines.until(p, "START MAIN HEADER", |_| {}) {
            return fail(p, "premature EOF ()");
        }
        let (mut count, mut columns, mut general) = ([-1], [-1], Vec::new());
        let whole = lines.until(p, "END MAIN HEADER", |line| {
            if line.starts_with(b"ONUM ") {
                numbers(line, &mut count);
            } else if line.starts_with(b"COL_NUM") {
                numbers(line, &mut columns);
            } else if line.starts_with(b"TYPE") {
                general = text(line, 5);
            }
        });
        if !whole {
            return fail(p, "premature EOF (in main header)");
        }
        if count[0] == -1 {
            return fail(p, "bad or undefined ONUM");
        }
        let Some(mut field) = Field::new(p, [w, h])? else {
            return Ok(false);
        };
        (self.with_exterior, self.without) = (false, false);
        let mut columns = columns[0];
        for i in 0..count[0] {
            if lines.file.feof() {
                return fail(p, "premature EOF (ready for next outline)");
            }
            if !lines.until(p, "START GDF HEADER", |_| {}) {
                return fail(p, "premature EOF (searching for gdf header)");
            }
            let mut o = Header {
                points: -1,
                columns,
                seed: [-1; 2],
                ..Header::default()
            };
            let translate = self.asked.translate;
            let whole = lines.until(p, "END GDF HEADER", |line| o.take(line, translate));
            if !whole {
                return fail(p, "premature EOF (in gdf header)");
            }
            columns = o.columns;
            self.warn(p, &o.label, n);
            if o.points < 0 {
                return fail(p, "bad or undefined ROW_NUM");
            }
            if o.columns != 2 {
                return fail(p, "bad or undefined COL_NUM");
            }
            let used = !o.label.is_empty();
            if !used {
                let what = format!("empty LABEL in otl file {n} (outline {i})");
                error(p, &[what.as_bytes()]);
            }
            if o.seed.iter().any(|v| !(0..SPACE).contains(v)) {
                return fail(p, "bad or undefined SEED");
            }
            let kind = if o.kind.is_empty() { &general } else { &o.kind };
            let words = match &kind[..] {
                b"ascii short" => true,
                b"short" => false,
                b"" => return fail(p, "undefined TYPE"),
                other => {
                    let end = format!("\" in otl file {n}");
                    error(p, &[b"unsupported TYPE \"", other, end.as_bytes()]);
                    return Ok(false);
                }
            };
            loop {
                lines.next(p);
                if lines.file.feof() {
                    return fail(p, "premature EOF (searching for points)");
                }
                if lines.is("START POINTS") {
                    break;
                }
            }
            if o.points >= 1 << 30 {
                return fail(p, "error allocating memory for points");
            }
            let points = if words {
                match lines.words(p, o.points) {
                    Some(points) => points,
                    None => {
                        let what = "premature end of file while reading points from";
                        error(p, &[format!("{what} otl file {n}").as_bytes()]);
                        return Ok(false);
                    }
                }
            } else {
                match lines.pairs(o.points) {
                    Some(points) => points,
                    None => {
                        error(
                            p,
                            &[format!("error reading points from otl file {n}").as_bytes()],
                        );
                        return Ok(false);
                    }
                }
            };
            lines.next(p);
            if !lines.is("END POINTS") {
                return fail(
                    p,
                    "error after points (\"END POINTS\" expected but not found)",
                );
            }
            if used {
                self.claim(p, &mut field, &o, &points);
            }
        }
        let labels = field.labels(p, self.asked.zero);
        field.sample(p, &labels, [w, h], voxels);
        Ok(true)
    }

    /// FS-1060: the warning of a label of the brain's outside after others.
    fn warn(&mut self, p: &mut Process, label: &[u8], n: i32) {
        if !self.asked.translate {
            return;
        }
        const WORDS: [&[u8]; 4] = [b"Exterior", b"exterior", b"Cortex", b"cortex"];
        let held = WORDS.iter().filter(|w| find(label, w).is_some()).count();
        // FreeSurfer warns of a label that lacks one after one that holds all four
        let theirs = held < 4 && self.with_exterior;
        let ours = held > 0 && self.without;
        if theirs != ours {
            let reproduce = p.mode().reproduce();
            p.note(
                &FS_1060,
                if reproduce {
                    "FreeSurfer's"
                } else {
                    "after a label of the inside"
                },
            );
        }
        if if p.mode().reproduce() { theirs } else { ours } {
            let end = format!("\" following non-exterior labels in slice {n}");
            say_all(p, &[b"WARNING: label \"", label, end.as_bytes()]);
        }
        self.with_exterior = held == 4;
        self.without = held == 0;
    }

    /// The outline's claims on the field, under the number that the colour table gives its label.
    fn claim(&mut self, p: &mut Process, field: &mut Field, o: &Header, points: &[[i32; 2]]) {
        let Some(label) = self.number(&o.label) else {
            if !self.unknown.contains(&o.label) {
                self.unknown.push(o.label.clone());
            }
            return;
        };
        if points.iter().flatten().any(|v| !(0..SPACE).contains(v)) {
            p.note(&FS_1056, "nothing written outside");
        }
        field.claim(p, label, o.seed, points);
    }

    /// The largest index whose name is the label's, or its name without its side.
    fn number(&self, label: &[u8]) -> Option<i32> {
        let mut name = label.to_vec();
        name.iter_mut()
            .filter(|c| **c == b' ')
            .for_each(|c| *c = b'-');
        let lower = name.to_ascii_lowercase();
        let sides: [&[u8]; 2] = [b"left-", b"right-"];
        let side = sides.iter().find(|s| lower.starts_with(s));
        let second = side.map_or(lower.clone(), |s| name[s.len()..].to_vec());
        let first = name.iter().position(|&c| c != b'-').unwrap_or(0);
        let first = &name[first..];
        let last = first.iter().rposition(|&c| c != b'-').map_or(0, |n| n + 1);
        let first = &first[..last];
        let mut entries = self.table.entries.iter();
        let found = entries.rposition(|e| {
            let name = e.as_ref().map(|e| c_str(&e.name));
            name.is_some_and(|n| n == first || n == second)
        });
        found.map(|k| i32::from(k as i16)).filter(|k| *k != -1)
    }
}

impl Header {
    fn take(&mut self, line: &[u8], translate: bool) {
        if line.starts_with(b"ROW_NUM") {
            numbers(line, std::slice::from_mut(&mut self.points));
        } else if line.starts_with(b"COL_NUM") {
            numbers(line, std::slice::from_mut(&mut self.columns));
        } else if line.starts_with(b"TYPE") {
            self.kind = text(line, 5);
        } else if line.starts_with(b"SEED") {
            numbers(line, &mut self.seed);
        } else if line.starts_with(b"LABEL") {
            self.label = text(line, 6);
            if translate {
                let words: [(&[u8], &[u8]); 2] =
                    [(b"Exterior", b"Cortex"), (b"exterior", b"cortex")];
                let found = words
                    .iter()
                    .find_map(|(w, to)| Some((find(&self.label, w)?, to)));
                if let Some((at, to)) = found {
                    self.label.truncate(at);
                    self.label.extend_from_slice(to);
                }
            }
        }
    }
}

impl Lines {
    /// `ascii short`: a point a line.
    fn words(&mut self, p: &mut Process, count: i32) -> Option<Vec<[i32; 2]>> {
        let mut out = Vec::new();
        for _ in 0..count {
            self.next(p);
            if self.file.feof() {
                return None;
            }
            let (x, used) = strtol10(&self.line);
            let y = sscanf_i32(&self.line[used..]).filter(|_| used > 0);
            if used == 0 || y.is_none() {
                p.note(&FS_1141, "0");
            }
            let y = y.map_or(0, |_| strtol10(&self.line[used..]).0);
            out.push([x, y].map(|v| i32::from(v as i16)));
        }
        Some(out)
    }

    /// `short`: the points as pairs of bytes.
    fn pairs(&mut self, count: i32) -> Option<Vec<[i32; 2]>> {
        let mut bytes = vec![0u8; count as usize * 4];
        let (read, _) = self.file.fread(&mut bytes, 1, count as usize * 4);
        (read == bytes.len()).then(|| {
            let pairs = bytes.as_chunks::<4>().0.iter();
            let value = |a: u8, b: u8| i32::from(i16::from_be_bytes([a, b]));
            pairs
                .map(|&[a, b, c, d]| [value(a, b), value(c, d)])
                .collect()
        })
    }
}

/// A place of the field: the labels that claim it.
#[derive(Clone, Copy, Default)]
struct Place {
    claims: [i16; CLAIMS],
    count: u8,
    interior: bool,
    on_outline: bool,
}

/// The outlines' space over the volume: two places a voxel along each axis.
struct Field {
    size: [i32; 2],
    places: Vec<Place>,
}

impl Field {
    /// The bytes that a place takes in FreeSurfer.
    const BYTES: u64 = 75;

    fn new(p: &mut Process, [w, h]: [i32; 2]) -> Result<Option<Field>, Stop> {
        let count = 4 * w as u64 * h as u64;
        if w > 1 << 28 || h > 1 << 28 || count * Field::BYTES > 16 << 30 {
            p.note(&FS_1145, "refused");
            p.errno = 12;
            let what = b"CMAoutlineFieldAlloc(): error allocating claim field";
            p.error_printf(codes::NO_MEMORY, what);
            return Ok(None);
        }
        Ok(Some(Field {
            size: [2 * w, 2 * h],
            places: vec![Place::default(); count as usize],
        }))
    }

    fn at(&self, [x, y]: [i32; 2]) -> Option<usize> {
        let [w, h] = self.size;
        let inside = (0..w).contains(&x) && (0..h).contains(&y);
        inside.then(|| y as usize * w as usize + x as usize)
    }

    fn claim(&mut self, p: &mut Process, label: i32, seed: [i32; 2], points: &[[i32; 2]]) {
        let said = |p: &mut Process, what: &str| {
            let text = format!("CMAclaimPoints(): {what}");
            p.error_printf(codes::BAD_PARM, text.as_bytes());
        };
        if !(0..=LARGEST).contains(&label) {
            let what = format!("label out of range (label is {label}, MAX_CMA_LABEL is {LARGEST})");
            return said(p, &what);
        }
        for (k, (axis, side)) in [("x", "width"), ("y", "height")].into_iter().enumerate() {
            let (v, n) = (seed[k], self.size[k]);
            if !(0..n).contains(&v) {
                let what =
                    format!("seed point out of range (seed_{axis} = {v}, field {side} = {n})");
                return said(p, &what);
            }
        }
        let mut marks = vec![false; self.places.len()];
        let mut outline = Vec::new();
        for point in points {
            let Some(at) = self.at(*point) else {
                let axis = if (0..self.size[0]).contains(&point[0]) {
                    "y"
                } else {
                    "x"
                };
                return said(p, &format!("outline point out of range ({axis})"));
            };
            self.places[at].on_outline = true;
            if !std::mem::replace(&mut marks[at], true) {
                outline.push(at);
            }
        }
        let interior = self.fill(&mut marks, seed);
        if interior.len() > DEEPEST {
            p.note(&FS_1144, "the whole region");
        }
        for at in interior {
            let place = &mut self.places[at];
            place.claims[0] = label as i16;
            (place.count, place.interior) = (1, true);
        }
        for at in outline {
            let place = &mut self.places[at];
            if usize::from(place.count) < CLAIMS {
                place.claims[usize::from(place.count)] = label as i16;
                place.count += 1;
            }
            place.interior = false;
        }
    }

    /// The places that the seed reaches side by side through places without a mark.
    fn fill(&self, marks: &mut [bool], seed: [i32; 2]) -> Vec<usize> {
        let [w, _] = self.size.map(|n| n as usize);
        let start = seed[1] as usize * w + seed[0] as usize;
        if std::mem::replace(&mut marks[start], true) {
            return Vec::new();
        }
        let mut reached = vec![start];
        let mut next = 0;
        while next < reached.len() {
            let at = reached[next];
            next += 1;
            let x = at % w;
            let near = [
                (x > 0).then(|| at - 1),
                (x + 1 < w).then(|| at + 1),
                at.checked_sub(w),
                (at + w < marks.len()).then(|| at + w),
            ];
            for at in near.into_iter().flatten() {
                if !std::mem::replace(&mut marks[at], true) {
                    reached.push(at);
                }
            }
        }
        reached
    }

    /// Each place's label: the one with the largest score among its own claims and its neighbours'.
    fn labels(&self, p: &mut Process, zero: bool) -> Vec<i16> {
        const NEAR: [[i32; 2]; 9] = [
            [0, 0],
            [-1, 0],
            [1, 0],
            [0, -1],
            [0, 1],
            [-1, -1],
            [-1, 1],
            [1, -1],
            [1, 1],
        ];
        let reproduce = p.mode().reproduce();
        let mut out = vec![0i16; self.places.len()];
        let mut scores = vec![0f32; LARGEST as usize + 1];
        // FS-1055: FreeSurfer's score of the last label goes on from place to place
        let (mut last, mut met) = (0f32, false);
        let mut touched: Vec<i16> = Vec::new();
        for x in 0..self.size[0] {
            for y in 0..self.size[1] {
                for (k, [dx, dy]) in NEAR.into_iter().enumerate() {
                    let Some(at) = self.at([x + dx, y + dy]) else {
                        continue;
                    };
                    let place = &self.places[at];
                    let weight = if k == 0 { 1.0f32 } else { 0.5 };
                    let n = usize::from(place.count);
                    let (each, nothing) = match n {
                        0 => (0.0, 0.5),
                        1 if place.interior => (1.0, 0.0),
                        1 => (0.5, 0.5),
                        _ => ((1.0 / n as f64) as f32, 0.0),
                    };
                    for &label in &place.claims[..n] {
                        if reproduce && i32::from(label) == LARGEST {
                            met = true;
                            last += weight * each;
                            continue;
                        }
                        scores[label as usize] += weight * each;
                        touched.push(label);
                    }
                    scores[0] += weight * nothing;
                }
                touched.sort_unstable();
                let mut best = (scores[0], 0i16);
                for &label in &touched {
                    let score = scores[label as usize];
                    if score > best.0 {
                        best = (score, label);
                    }
                }
                if met && last > best.0 {
                    best = (last, LARGEST as i16);
                }
                scores[0] = 0.0;
                touched.drain(..).for_each(|l| scores[l as usize] = 0.0);
                if let Some(at) = self.at([x, y]) {
                    let none = zero && self.places[at].on_outline;
                    out[at] = if none { 0 } else { best.1 };
                }
            }
        }
        let holds = |p: &Place| p.claims[..usize::from(p.count)].contains(&(LARGEST as i16));
        if self.places.iter().any(holds) {
            let what = if reproduce {
                "the score goes on"
            } else {
                "each place's own score"
            };
            p.note(&FS_1055, what);
        }
        out
    }

    /// The voxels of the slice.
    fn sample(&self, p: &mut Process, labels: &[i16], [w, h]: [i32; 2], voxels: &mut [u8]) {
        let [sx, sy] = [SPACE / w, SPACE / h];
        let mut past = false;
        let voxels = voxels.as_chunks_mut::<2>().0;
        for (k, v) in (0i64..).zip(voxels) {
            let (i, j) = ((k % i64::from(w)) as i32, (k / i64::from(w)) as i32);
            let place = [(sx * i).min(SPACE - 1), (sy * j).min(SPACE - 1)];
            let label = self.at(place).map(|at| labels[at]);
            past |= label.is_none();
            *v = label.unwrap_or(0).to_le_bytes();
        }
        if past {
            p.note(&FS_1057, "0");
        }
    }
}
