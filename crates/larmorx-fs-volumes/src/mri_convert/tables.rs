// SPDX-License-Identifier: Apache-2.0
//! The tables of statistics that `asegstats2table` and `aparcstats2table` write, read as volumes and
//! written from them (`specs/mri_convert.md` §1).

use larmorx_core::cscan::{strtod, strtof};
use larmorx_core::defects::{
    FS_949, FS_950, FS_1031, FS_1032, FS_1033, FS_1034, FS_1035, FS_1036, FS_1037, FS_1050,
};
use larmorx_fs_core::clib::is_c_space;
use larmorx_fs_core::io::format::extension;
use larmorx_fs_core::io::tsv::Tsv;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::{narrow, widen};
use larmorx_fs_core::strings::c_str;
use larmorx_fs_core::{Process, Stop};

use super::{PROGRAM, failed, say, say_all};
use crate::input::contents;
use crate::text::doubles;

/// The longest piece of a line that FreeSurfer reads at once.
const PIECE: usize = 99_999;

struct Table {
    columns: usize,
    /// The rows' numbers.
    rows: Vec<Vec<f64>>,
}

/// `--in_stats_table`: the table as a volume, a voxel a column and a frame a row.
pub(super) fn read(p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
    let end = extension(name).map(<[u8]>::to_ascii_lowercase);
    let shown = extension(name).unwrap_or(b"(null)");
    say_all(p, &[b"LoadStatTable(): ext ", shown]);
    let table = match end.as_deref() {
        Some(b"csv") => {
            say(p, "Loading table as CSV");
            let table = match commas(p, name) {
                Ok(table) => table,
                Err(Ended) => return Ok(None),
            };
            if p.mode().reproduce() {
                p.note(&FS_949, "read again in FreeSurfer's own format");
                say(p, "Loading table as FS Table");
                own(p, name)
            } else {
                p.note(&FS_949, "the CSV table");
                table
            }
        }
        Some(b"tsv" | b"tac") => {
            say(p, "Loading table as TSV or TAC");
            tabs(p, name, end.as_deref() == Some(b"tac"))?
        }
        _ => {
            if end.is_none() {
                p.note(&FS_1031, "read in FreeSurfer's own format");
            }
            say(p, "Loading table as FS Table");
            own(p, name)
        }
    };
    let Some(table) = table else {
        return Ok(None);
    };
    let mut m = volume(p, &table)?;
    if matches!(end.as_deref(), Some(b"tsv" | b"tac")) {
        let reproduce = p.mode().reproduce();
        p.note(&FS_950, if reproduce { "written" } else { "not written" });
        if reproduce {
            p.mri_write(&mut m, b"junk.mgz", -1)?;
        }
    }
    Ok(Some(m))
}

fn volume(p: &mut Process, t: &Table) -> Result<Mri, Stop> {
    let mut m = p.mri_alloc_sequence(t.columns as i32, 1, 1, types::FLOAT, t.rows.len() as i32)?;
    let g = &mut m.geom;
    (g.x, g.y, g.z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    if let Some(voxels) = m.voxels.as_deref_mut() {
        let numbers = t.rows.iter().flatten();
        for (to, v) in voxels.as_chunks_mut::<4>().0.iter_mut().zip(numbers) {
            *to = narrow(*v).to_le_bytes();
        }
    }
    Ok(m)
}

/// The text of a table's file, or nothing after its error.
fn open(p: &mut Process, name: &[u8]) -> Option<Vec<u8>> {
    match contents(name) {
        Ok(text) => Some(text),
        Err(e) => {
            p.errno = e;
            say_all(p, &[b"ERROR: could not open ", name]);
            None
        }
    }
}

/// How many items a line holds.
fn items(line: &[u8]) -> usize {
    let line = c_str(line);
    let end = |c: &u8| matches!(c, b' ' | b'\t');
    let mut n = 0;
    let mut rest = line;
    loop {
        let Some(start) = rest.iter().position(|c| !end(c)) else {
            return n;
        };
        if matches!(rest[start], b'\n' | b'\r') {
            return n;
        }
        n += 1;
        rest = &rest[start..];
        rest = &rest[rest.iter().position(end).unwrap_or(rest.len())..];
    }
}

/// What FreeSurfer counts of a table: its columns by the first line, and its rows.
fn counts(p: &mut Process, text: &[u8]) -> (usize, usize) {
    if text.is_empty() {
        p.note(&FS_1032, "no column");
        return (0, 0);
    }
    let mut lines = text.split_inclusive(|&c| c == b'\n');
    let first = lines.next().unwrap_or_default();
    let rest: Vec<&[u8]> = lines.collect();
    let pieces = |line: &[u8]| line.len().div_ceil(PIECE);
    let theirs = pieces(first) - 1 + rest.iter().map(|l| pieces(l)).sum::<usize>();
    let own = rest.iter().filter(|l| items(l) > 0).count();
    let (cut, whole) = (items(&first[..first.len().min(PIECE)]), items(first));
    if p.mode().reproduce() {
        if (cut, theirs) != (whole, own) {
            p.note(&FS_1033, "FreeSurfer's count");
        }
        return (cut.saturating_sub(1), theirs);
    }
    if (cut, theirs) != (whole, own) {
        p.note(&FS_1033, "a row a line that holds an item");
    }
    (whole.saturating_sub(1), own)
}

/// Words and numbers as `fscanf` reads them, over the lines' ends.
struct Scan<'a> {
    rest: &'a [u8],
    word: Vec<u8>,
}

impl Scan<'_> {
    fn skip(&mut self) {
        let start = self.rest.iter().position(|&c| !is_c_space(c));
        self.rest = &self.rest[start.unwrap_or(self.rest.len())..];
    }

    /// `%s`: the last word stays at the end of the file.
    fn word(&mut self, p: &mut Process) -> &[u8] {
        self.skip();
        let end = self.rest.iter().position(|&c| is_c_space(c));
        let (word, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        if !word.is_empty() {
            if word.len() > PIECE {
                p.note(&FS_1034, "the whole word");
            }
            self.word = word.to_vec();
        }
        self.rest = rest;
        c_str(&self.word)
    }

    /// `%lf`.
    fn number(&mut self) -> Option<f64> {
        self.skip();
        let (v, used) = strtod(self.rest);
        let after = &self.rest[used..];
        self.rest = after;
        // (`fscanf` reads on where a number could go on, and then finds none: `1e`, `0x`, `infi`)
        let more: &[u8] = if v.is_infinite() || v.is_nan() {
            b"iI("
        } else {
            b"eEpPxX"
        };
        let cut = after.first().is_some_and(|c| more.contains(c));
        (used > 0 && !cut).then_some(v)
    }
}

fn bad_format(p: &mut Process, name: &[u8], place: Option<(usize, usize)>) {
    match place {
        None => say_all(p, &[b"ERROR: format:  ", name]),
        Some((r, c)) => {
            let place = format!(" at row {r}, col {c}");
            say_all(p, &[b"ERROR: format: ", name, place.as_bytes()]);
        }
    }
}

fn found(p: &mut Process, columns: i64, rows: usize) {
    say(p, &format!("Found {columns} data colums"));
    say(p, &format!("Found {rows} data rows"));
}

/// FreeSurfer's own format.
fn own(p: &mut Process, name: &[u8]) -> Option<Table> {
    let text = open(p, name)?;
    let (columns, rows) = counts(p, &text);
    if columns < 1 {
        bad_format(p, name, None);
        return None;
    }
    found(p, columns as i64, rows);
    let mut scan = Scan {
        rest: &text,
        word: Vec::new(),
    };
    for _ in 0..=columns {
        scan.word(p);
    }
    let mut t = Table {
        columns,
        rows: Vec::with_capacity(rows),
    };
    for r in 0..rows {
        scan.word(p);
        let mut row = Vec::with_capacity(columns);
        for c in 0..columns {
            let Some(v) = scan.number() else {
                bad_format(p, name, Some((r, c)));
                return None;
            };
            row.push(v);
        }
        t.rows.push(row);
    }
    Some(t)
}

/// The end of the reading of a CSV table that FreeSurfer crashes on.
struct Ended;

/// The fields of a line of a CSV table.
fn fields(line: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![Vec::new()];
    let mut quoted = false;
    let mut k = 0;
    while let Some(&c) = line.get(k) {
        k += 1;
        let field = out.last_mut().expect("a field");
        match (quoted, c) {
            (false, b',') => out.push(Vec::new()),
            (false, b'"') => quoted = true,
            (true, b'"') => match line.get(k) {
                Some(b'"') => {
                    field.push(b'"');
                    k += 1;
                }
                Some(b',') | None => quoted = false,
                Some(_) => {
                    quoted = false;
                    k += 1;
                }
            },
            _ => field.push(c),
        }
    }
    out
}

/// C++'s `std::stof`: none where it throws.
fn stof(field: &[u8]) -> Option<f32> {
    let s = c_str(field);
    let (v, used) = strtof(s);
    if used == 0 {
        return None;
    }
    let (wide, _) = strtod(s);
    // `ERANGE`: beyond the largest number, or below the smallest normal one and not exact
    let over = v.is_infinite() && wide.is_finite() || wide.is_infinite() && !names_infinity(s);
    let under = widen(v).abs() < f64::from(f32::MIN_POSITIVE) && widen(v) != wide;
    (!over && !under).then_some(v)
}

fn names_infinity(s: &[u8]) -> bool {
    let start = s.iter().position(|&c| !is_c_space(c)).unwrap_or(0);
    let s = s[start..].strip_prefix(b"-").unwrap_or(&s[start..]);
    let s = s.strip_prefix(b"+").unwrap_or(s);
    s.first().is_some_and(|c| c.eq_ignore_ascii_case(&b'i'))
}

/// A `.csv` table; [`Ended`] where FreeSurfer reads nothing more.
fn commas(p: &mut Process, name: &[u8]) -> Result<Option<Table>, Ended> {
    let Some(text) = open(p, name) else {
        return Ok(None);
    };
    let text = text.strip_suffix(b"\n").unwrap_or(&text);
    let lines = text.split(|&c| c == b'\n').filter(|l| !l.is_empty());
    let mut lines = lines.map(fields);
    let Some(first) = lines.next() else {
        p.note(&FS_1035, "an error");
        bad_format(p, name, None);
        return Err(Ended);
    };
    let columns = first.len() - 1;
    let lines: Vec<_> = lines.collect();
    found(p, columns as i64, lines.len());
    let mut t = Table {
        columns,
        rows: Vec::new(),
    };
    for (r, line) in lines.iter().enumerate() {
        let mut row = Vec::with_capacity(columns);
        for c in 0..columns {
            let Some(field) = line.get(c + 1) else {
                p.note(&FS_1036, "an error");
                bad_format(p, name, Some((r, c)));
                return Err(Ended);
            };
            let Some(v) = stof(field) else {
                bad_format(p, name, Some((r, c)));
                return Ok(None);
            };
            row.push(widen(v));
        }
        t.rows.push(row);
    }
    Ok(Some(t))
}

/// A `.tsv` or `.tac` table.
fn tabs(p: &mut Process, name: &[u8], tac: bool) -> Result<Option<Table>, Stop> {
    let mut t = Tsv::default();
    if p.tsv_read(&mut t, name) != 0 {
        return Ok(None);
    }
    let left = if tac { 2 } else { 0 };
    let columns = t.headers.len() as i64 - left as i64;
    found(p, columns, t.data.len());
    if tac && t.headers.len() == 1 {
        p.note(&FS_1037, "an error");
        bad_format(p, name, None);
        return Ok(None);
    }
    Ok(Some(Table {
        columns: columns.max(0) as usize,
        rows: t
            .data
            .iter()
            .map(|r| r[left.min(r.len())..].to_vec())
            .collect(),
    }))
}

/// The names of `--out_stats_table`'s template.
struct Names {
    measure: Vec<u8>,
    columns: Vec<Vec<u8>>,
    rows: Vec<Vec<u8>>,
}

fn names(p: &mut Process, name: &[u8], columns: usize, rows: usize) -> Option<Names> {
    let text = open(p, name)?;
    let (n, found_rows) = counts(p, &text);
    say(p, &format!("Found {n} data colums"));
    if n != columns {
        say_all(p, &[b"ERROR: Col numbers do not agree in MRI and:  ", name]);
        return None;
    }
    say(p, &format!("Found {found_rows} data rows"));
    if found_rows < rows {
        say_all(p, &[b"ERROR: Not enough row headers for MRI in:  ", name]);
        return None;
    }
    if found_rows > rows {
        let head = b"WARNING: Too many row headers for MRI in:  ";
        say_all(p, &[head, name, b", will crop ..."]);
    }
    let mut scan = Scan {
        rest: &text,
        word: Vec::new(),
    };
    let measure = scan.word(p).to_vec();
    let columns = (0..columns).map(|_| scan.word(p).to_vec()).collect();
    let rows = (0..rows)
        .map(|_| {
            let word = scan.word(p).to_vec();
            let end = scan.rest.iter().position(|&c| c == b'\n');
            let end = end.map_or(scan.rest.len(), |e| e + 1);
            scan.rest = &scan.rest[end..];
            word
        })
        .collect();
    Some(Names {
        measure,
        columns,
        rows,
    })
}

/// `--out_stats_table`: the volume's frames as rows.
pub(super) fn write(p: &mut Process, m: &Mri, name: &[u8], like: &[u8]) -> Result<(), Stop> {
    let (columns, rows) = (m.geom.width.max(0) as usize, m.nframes.max(0) as usize);
    let unset = || b"(null)".to_vec();
    let made = if like.is_empty() {
        Some(Names {
            measure: unset(),
            columns: vec![unset(); columns],
            rows: vec![unset(); rows],
        })
    } else {
        names(p, like, columns, rows)
    };
    let mut text = Vec::new();
    if let Some(names) = &made {
        let padded = |text: &mut Vec<u8>, name: &[u8]| {
            text.extend_from_slice(name);
            text.resize(text.len() + 33usize.saturating_sub(name.len()) + 1, b' ');
        };
        padded(&mut text, &names.measure);
        for c in &names.columns {
            text.extend_from_slice(c);
            text.push(b' ');
        }
        text.push(b'\n');
        for (f, row) in names.rows.iter().enumerate() {
            padded(&mut text, row);
            for c in 0..columns {
                let v = p.mri_get_vox_val(m, c as i32, 0, 0, f as i32, 0)?;
                text.extend(doubles("%7.3f ", &[widen(v)]));
            }
            text.push(b'\n');
        }
    }
    if std::fs::write(larmorx_fs_core::files::path_of(name), text).is_err() {
        say_all(p, &[b"ERROR: cannot open ", name]);
        return Err(Stop::Exit(1));
    }
    if made.is_none() {
        p.note(&FS_1050, "an error");
        let text = format!(
            "{PROGRAM}: --out_stats_table: no table could be made from the volume (FreeSurfer crashes here)"
        );
        return Err(failed(p, &[text.as_bytes()]));
    }
    Ok(())
}
