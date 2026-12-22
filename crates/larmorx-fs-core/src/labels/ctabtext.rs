// SPDX-License-Identifier: Apache-2.0
//! Text colour tables (§66 to §68, §71): `CTABreadASCII`, its tissue-type lines
//! (`CTABreadASCIIttHeader`), the default table (`CTABreadDefault`), `CTABprintASCII` and
//! `CTABwriteFileASCII`. FS-413 (a structure number outside the table), FS-414 (broken tissue-type
//! lines), FS-416 (no default table), FS-420 (sizes beyond the memory); FS-415 (a file left open)
//! shows in nothing a caller sees: the file is closed here.

use larmorx_core::defects::{FS_413, FS_414, FS_416, FS_420};

use crate::fsenv::{ColorTableReader, FsEnv};
use crate::io::CFile;
use crate::io::errno::ENOMEM;
use crate::maths::mfiles::{CStream, Call};
use crate::mri::geom::DIAG_INFO;
use crate::mri::{ColorTable, ColorTableEntry};
use crate::process::{Process, codes};
use crate::sse;
use crate::strings::{c_str, count_items_in_string, deblank, fgetl};

/// The readers' line buffer (§65).
const LINE_BUFFER: usize = 1024;
/// The largest table a text gives (§66, FS-420).
const MAX_SIZE: i64 = 1 << 24;
/// The word of a tissue-type line (§67).
const TISSUE_WORD: &[u8] = b"#ctTType";
/// The default table's name in `FREESURFER_HOME`.
const DEFAULT_TABLE: &[u8] = b"/FreeSurferColorLUT.txt";

/// A colour as FreeSurfer keeps it in float: over 255 in double, rounded (§65).
pub(super) fn float_colours(c: [i32; 4]) -> [f32; 4] {
    c.map(|v| sse::narrow(f64::from(v as f32) / 255.0))
}

/// The lines `fgets` gives, each to its first zero byte.
fn pieces(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let room = rest.len().min(LINE_BUFFER - 1);
        let n = rest[..room]
            .iter()
            .position(|&c| c == b'\n')
            .map_or(room, |i| i + 1);
        let (line, after) = rest.split_at(n);
        rest = after;
        Some(c_str(line))
    })
}

/// `$FREESURFER_HOME/FreeSurferColorLUT.txt`.
fn default_name(home: &[u8]) -> Vec<u8> {
    [home, DEFAULT_TABLE].concat()
}

/// [`Process::fsenv_getenv`]'s reader of the default colour table (§66).
#[derive(Clone, Copy, Debug, Default)]
pub struct TextTableReader;

impl ColorTableReader for TextTableReader {
    type Table = ColorTable;

    fn read(&mut self, p: &mut Process, path: &[u8]) -> Option<ColorTable> {
        p.ctab_read_ascii(path)
    }
}

/// What a tissue-type line's reading keeps from line to line (FS-414's `reproduce`).
#[derive(Default)]
struct TissueLine {
    numbers: [i32; 5],
    name: Vec<u8>,
}

impl Process {
    /// A text file whole, or `None` with `errno` set when it does not open. A failed read leaves its
    /// `errno` and the bytes before it.
    fn text_file(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        match CFile::open(name, b"r") {
            Ok(mut fp) => {
                let (text, e) = fp.read_rest();
                if let Some(e) = e {
                    self.errno = e;
                }
                Some(text)
            }
            Err(e) => {
                self.errno = e;
                None
            }
        }
    }

    /// An error of `CTABreadASCII(<name>)` that gives no table.
    fn table_error(&mut self, name: &[u8], code: i32, text: &str) -> Option<ColorTable> {
        let mut m = b"CTABreadASCII(".to_vec();
        m.extend_from_slice(name);
        m.extend_from_slice(b"): ");
        m.extend_from_slice(text.as_bytes());
        self.error_printf(code, &m);
        None
    }

    /// FS-420's refusal of a size, or `None`.
    fn too_large(&mut self, name: &[u8], size: i64) -> Option<Option<ColorTable>> {
        if size <= MAX_SIZE {
            return None;
        }
        self.note(
            &FS_420,
            "a table of more than 2^24 places refused as a failed allocation (FreeSurfer's outcome depends on the machine's memory)",
        );
        self.errno = ENOMEM;
        let shown = size as i32;
        Some(self.table_error(
            name,
            codes::NO_MEMORY,
            &format!("could not allocate {shown} entries"),
        ))
    }

    /// `CTABreadASCII(name)` (§66): the table with its duplicate names reported.
    pub fn ctab_read_ascii(&mut self, name: &[u8]) -> Option<ColorTable> {
        self.ctab_read_ascii2(name, true)
    }

    /// `CTABreadASCII2(name, check)` (§66); [`Process::ctab_duplicates`] the count of structure
    /// numbers met twice.
    pub fn ctab_read_ascii2(&mut self, name: &[u8], check: bool) -> Option<ColorTable> {
        let name = c_str(name);
        let Some(text) = self.text_file(name) else {
            return self.table_error(name, codes::NO_FILE, "could not open file");
        };
        // the first pass: the largest structure number
        let mut largest = 0i32;
        let mut rest: &[u8] = &text;
        while let Some(line) = fgetl(&mut rest, LINE_BUFFER) {
            if let (Some(v), _, 6) = self.entry_line(line, 4) {
                largest = largest.max(v[0]);
            }
        }
        if largest <= 0 {
            return self.table_error(name, codes::NO_FILE, "badly formed file");
        }
        let size = i64::from(largest) + 1;
        if let Some(refused) = self.too_large(name, size) {
            return refused;
        }
        let reproduce = self.mode().reproduce();
        let mut ct = ColorTable {
            entries: vec![None; size as usize],
            fname: name[..name.len().min(LINE_BUFFER - 1)].to_vec(),
            version: 2,
            ..ColorTable::default()
        };
        // the second pass: the entries
        self.ctab_duplicates = 0;
        for (k, line) in pieces(&text).enumerate() {
            let (Some(v), word, got) = self.entry_line(line.to_vec(), 5) else {
                continue;
            };
            let place = v[0];
            let outside = place < 0 || place as usize >= ct.entries.len();
            if outside {
                self.note(
                    &FS_413,
                    match (reproduce, place < 0) {
                        (true, _) => {
                            "an entry line whose structure number is outside the table left out (FreeSurfer stores it outside its table)"
                        }
                        (false, true) => {
                            "a negative structure number refused (FreeSurfer stores the entry outside its table)"
                        }
                        (false, false) => {
                            "the table grown to hold its largest structure number, whose name holds a # (FreeSurfer stores the entry outside its table)"
                        }
                    },
                );
                if reproduce {
                    continue;
                }
                if place < 0 {
                    return self.table_error(
                        name,
                        codes::BAD_FILE,
                        &format!("Line {}: negative structure index {place}", k + 1),
                    );
                }
                let size = i64::from(place) + 1;
                if let Some(refused) = self.too_large(name, size) {
                    return refused;
                }
                ct.entries.resize(size as usize, None);
            }
            if let Some(e) = &ct.entries[place as usize] {
                let mut m = b"CTABreadASCII(".to_vec();
                m.extend_from_slice(name);
                m.extend_from_slice(
                    format!("): Line {}: Duplicate structure index {place}, was ", k + 1)
                        .as_bytes(),
                );
                m.extend_from_slice(&e.name);
                let [r, g, b, a] = e.rgbai;
                m.extend_from_slice(format!(" {r} {g} {b} {a}\n").as_bytes());
                self.put_out(&m);
                self.ctab_duplicates = self.ctab_duplicates.wrapping_add(1);
                continue;
            }
            let rgbai = [v[1], v[2], v[3], 255i32.wrapping_sub(v[4])];
            ct.entries[place as usize] = Some(ColorTableEntry {
                name: word,
                rgbai,
                rgbaf: float_colours(rgbai),
                tissue_type: if got == 7 { v[5] } else { -1 },
                count: 0,
            });
        }
        if check {
            self.ctab_find_duplicate_names(&ct);
        }
        ct.tissue = self.tissue_lines(name, &text).map(Box::new);
        Some(ct)
    }

    /// An entry line's `sscanf`: `%d %s` and `after` more `%d`: the numbers, the name and how many
    /// values it assigned (none below six).
    fn entry_line(&mut self, line: Vec<u8>, after: usize) -> (Option<[i32; 6]>, Vec<u8>, usize) {
        let mut s = CStream::new(line);
        let mut call = Call::new();
        let mut v = [0i32; 6];
        let mut word = Vec::new();
        let mut got = 0;
        for k in 0..after + 2 {
            if k == 1 {
                match call.s(self, &mut s, None) {
                    Some(w) => word = w,
                    None => break,
                }
            } else {
                match call.d(self, &mut s) {
                    Some(x) => v[k.saturating_sub(1)] = x,
                    None => break,
                }
            }
            got += 1;
        }
        ((got >= 6).then_some(v), word, got)
    }

    /// `CTABreadASCIIttHeader(name)` (§67): the tissue classes' table of a text table.
    pub fn ctab_read_ascii_tt_header(&mut self, name: &[u8]) -> Option<ColorTable> {
        let name = c_str(name);
        let Some(text) = self.text_file(name) else {
            let mut m = b"ERROR: CTABreadASCIItt(): cannot open ".to_vec();
            m.extend_from_slice(name);
            m.push(b'\n');
            self.put_out(&m);
            return None;
        };
        self.tissue_lines(name, &text)
    }

    /// §67's two passes over a text.
    fn tissue_lines(&mut self, name: &[u8], text: &[u8]) -> Option<ColorTable> {
        let reproduce = self.mode().reproduce();
        let mut lines: Vec<&[u8]> = Vec::new();
        for line in pieces(text) {
            if count_items_in_string(line) == 0 {
                continue;
            }
            let first = line
                .split(|&c| larmorx_core::cscan::is_c_space(c))
                .find(|w| !w.is_empty());
            let Some(first) = first else {
                self.note(
                    &FS_414,
                    "a line of vertical tabs, form feeds or carriage returns skipped (FreeSurfer crashes)",
                );
                if reproduce {
                    self.nth_item(line, 0);
                }
                continue;
            };
            if first == TISSUE_WORD {
                lines.push(line);
            }
        }
        if reproduce {
            return self.tissue_reproduced(&lines);
        }
        // the default: every line whole
        let mut found: Vec<TissueLine> = Vec::with_capacity(lines.len());
        for line in &lines {
            let mut t = TissueLine::default();
            if self.tissue_line(line, &mut t) == 6 && t.numbers[0] >= 0 {
                found.push(t);
                continue;
            }
            self.note(
                &FS_414,
                "a broken tissue-type line refused (FreeSurfer crashes, or takes values from an earlier line or from memory contents)",
            );
            let mut m = b"ERROR: CTABreadASCIItt(): bad tissue type line in ".to_vec();
            m.extend_from_slice(name);
            m.extend_from_slice(b": ");
            m.extend_from_slice(line.strip_suffix(b"\n").unwrap_or(line));
            m.push(b'\n');
            self.put_out(&m);
            return None;
        }
        let largest = found.iter().map(|t| t.numbers[0]).max()?;
        let mut ct = self.tissue_table(largest)?;
        for t in found {
            put_class(&mut ct, &t);
        }
        Some(ct)
    }

    /// The tissue classes' empty table; `None` beyond FS-420's size.
    fn tissue_table(&mut self, largest: i32) -> Option<ColorTable> {
        let size = i64::from(largest) + 1;
        if size > MAX_SIZE {
            self.note(
                &FS_420,
                "a tissue-type number above 2^24: no tissue-type table (FreeSurfer's outcome depends on the machine's memory)",
            );
            self.errno = ENOMEM;
            self.error_printf(
                codes::NO_MEMORY,
                format!("CTABreadASCIItt(): could not allocate {size} entries").as_bytes(),
            );
            return None;
        }
        Some(ColorTable {
            entries: vec![None; size as usize],
            ..ColorTable::default()
        })
    }

    /// FreeSurfer's reading of the tissue-type lines: values that do not read are the last line's
    /// that did (0 before any).
    fn tissue_reproduced(&mut self, lines: &[&[u8]]) -> Option<ColorTable> {
        let kept = "a tissue-type value that does not read taken from the last line that read it (0 and an empty name before any: FreeSurfer's memory contents), a structure number outside the table left out";
        let mut largest = -1i32;
        let mut last = 0i32;
        for line in lines {
            let Some(item) = self.nth_item(line, 1) else {
                self.note(
                    &FS_414,
                    "a tissue-type line without a structure number: no tissue-type table (FreeSurfer crashes)",
                );
                return None;
            };
            match Call::new().d(self, &mut CStream::new(item)) {
                Some(v) => last = v,
                None => self.note(&FS_414, kept),
            }
            largest = largest.max(last);
        }
        if lines.is_empty() {
            return None;
        }
        let mut ct = self.tissue_table(largest)?;
        let mut t = TissueLine::default();
        for line in lines {
            if self.tissue_line(line, &mut t) < 6 {
                self.note(&FS_414, kept);
            }
            if !put_class(&mut ct, &t) {
                self.note(&FS_414, kept);
            }
        }
        Some(ct)
    }

    /// A tissue-type line's `sscanf("%*s %d %s  %d %d %d  %d")`: the values that read, into `t`; how
    /// many.
    fn tissue_line(&mut self, line: &[u8], t: &mut TissueLine) -> usize {
        let mut s = CStream::new(line.to_vec());
        let mut call = Call::new();
        if call.s(self, &mut s, None).is_none() {
            return 0;
        }
        let mut got = 0;
        for k in 0..6 {
            if k == 1 {
                match call.s(self, &mut s, None) {
                    Some(w) => t.name = w,
                    None => return got,
                }
            } else {
                match call.d(self, &mut s) {
                    Some(v) => t.numbers[k - usize::from(k > 1)] = v,
                    None => return got,
                }
            }
            got += 1;
        }
        got
    }

    /// The environment record with the default colour table, and the table's name; `None` (FS-416
    /// noted) when FreeSurfer has none.
    pub(super) fn default_environment(&mut self) -> Option<(FsEnv<ColorTable>, Vec<u8>)> {
        let Some(env) = self.fsenv_getenv(&mut TextTableReader) else {
            self.no_default_table();
            return None;
        };
        let name = default_name(&env.freesurfer_home);
        Some((env, name))
    }

    fn no_default_table(&mut self) {
        self.note(
            &FS_416,
            "no default colour table: none given (FreeSurfer crashes)",
        );
    }

    /// `CTABreadDefault()` (§68): `$FREESURFER_HOME/FreeSurferColorLUT.txt`, read twice as FreeSurfer
    /// does (its messages twice); none without it.
    pub fn ctab_read_default(&mut self) -> Option<ColorTable> {
        let (_, name) = self.default_environment()?;
        let ct = self.ctab_read_ascii(&name);
        if ct.is_none() {
            self.no_default_table();
        }
        ct
    }

    // ---- §71 -----------------------------------------------------------------------------------

    /// `CTABprintASCII(table, stdout)` (§71): `ERROR_NONE`.
    pub fn ctab_print_ascii(&mut self, ct: &ColorTable) -> i32 {
        self.print_note(ct);
        let text = table_text(ct);
        self.put_out(&text);
        codes::NONE
    }

    /// `DIAG_INFO`'s line of the table's file name.
    fn print_note(&mut self, ct: &ColorTable) {
        if self.gdiag & DIAG_INFO == 0 {
            return;
        }
        let name = c_str(&ct.fname);
        let mut m = b"[DEBUG] CTABprintASCII(): fname = '".to_vec();
        m.extend_from_slice(name);
        m.extend_from_slice(format!("' ({} bytes)\n", name.len()).as_bytes());
        self.put_out(&m);
    }

    /// `CTABwriteFileASCII(table, name)` (§71): `ERROR_NONE`, or `ERROR_NOFILE` after its error.
    pub fn ctab_write_file_ascii(&mut self, ct: &ColorTable, name: &[u8]) -> i32 {
        let name = c_str(name);
        let mut fp = match CFile::open(name, b"w") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let mut m = b"CTABwriteFileASCII(".to_vec();
                m.extend_from_slice(name);
                m.extend_from_slice(b"): could not open for writing\n");
                self.error_printf(codes::NO_FILE, &m);
                return codes::NO_FILE;
            }
        };
        self.print_note(ct);
        if let (_, Some(e)) = fp.write_bytes(&table_text(ct)) {
            self.errno = e;
        }
        if let Err(e) = fp.close() {
            self.errno = e;
        }
        codes::NONE
    }
}

/// A class's entry at its structure's place; false when it is outside the table.
fn put_class(ct: &mut ColorTable, t: &TissueLine) -> bool {
    let [n, r, g, b, transparency] = t.numbers;
    let place = usize::try_from(n).ok();
    let Some(e) = place.and_then(|n| ct.entries.get_mut(n)) else {
        return false;
    };
    *e = Some(ColorTableEntry {
        name: t.name.clone(),
        rgbai: [r, g, b, 255i32.wrapping_sub(transparency)],
        rgbaf: [0.0; 4],
        tissue_type: n,
        count: 0,
    });
    true
}

/// A table's lines (§71): `%3d  %-30s  %3d %3d %3d  %3d`.
pub fn table_text(ct: &ColorTable) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::with_capacity(56 * ct.entries.len());
    for (i, e) in ct.entries.iter().enumerate() {
        let Some(e) = e else {
            continue;
        };
        let number = (i as i32).wrapping_add(ct.idbase);
        let name = deblank(c_str(&e.name));
        let _ = write!(out, "{number:3}  ");
        out.extend_from_slice(&name);
        out.resize(out.len() + 30usize.saturating_sub(name.len()), b' ');
        let [r, g, b, a] = e.rgbai;
        let a = 255i32.wrapping_sub(a);
        let _ = writeln!(out, "  {r:3} {g:3} {b:3}  {a:3}");
    }
    out
}
