// SPDX-License-Identifier: Apache-2.0
//! tksurfer's path files (`specs/mri_label2label.md` §7.3).

use larmorx_core::cscan::{sscanf_f32, sscanf_i32};
use larmorx_core::defects::{FS_1491, FS_1492, FS_1493, FS_1494, FS_1499};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::{CFile, errno_of};
use larmorx_fs_core::labels::{Label, LabelPoint};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

/// The lines of a file as `getline` gives them: each with its newline, and whether it is there at all; at the end the line before stays.
struct Lines<'a> {
    left: &'a [u8],
    line: &'a [u8],
    count: i32,
}

impl<'a> Lines<'a> {
    fn new(text: &'a [u8]) -> Lines<'a> {
        Lines {
            left: text,
            line: b"",
            count: 0,
        }
    }

    /// The next line; `false` when the file ends in it or before it.
    fn next(&mut self) -> bool {
        self.count += 1;
        if self.left.is_empty() {
            return false;
        }
        let n = self.left.iter().position(|&b| b == b'\n');
        let (line, rest) = self.left.split_at(n.map_or(self.left.len(), |n| n + 1));
        (self.line, self.left) = (line, rest);
        n.is_some()
    }
}

/// An error of the path files' library: its text ends with a newline of its own.
fn tell(p: &mut Process, t: &[u8]) {
    p.error_printf(codes::BAD_FILE, &[t, b"\n"].concat());
}

/// The next line, told when there is none.
fn next(p: &mut Process, lines: &mut Lines) -> bool {
    let left = !lines.left.is_empty();
    let more = lines.next();
    if !left {
        tell(p, b"Couldn't read file");
    }
    more
}

/// The numbers of `%f %f %f`, or `%f %f %f %d`: none when one does not read.
fn numbers(line: &[u8], whole: bool) -> Option<([f32; 3], i32)> {
    let mut words = line
        .split(|b| b.is_ascii_whitespace())
        .filter(|w| !w.is_empty());
    let mut at = [0.0; 3];
    for v in &mut at {
        *v = sscanf_f32(words.next()?)?;
    }
    let vno = if whole {
        sscanf_i32(words.next()?)?
    } else {
        -1
    };
    Some((at, vno))
}

/// The label of a path file's first path.
pub(super) fn read_label(p: &mut Process, file: &[u8]) -> Result<Label, Stop> {
    p.put_out(b"INFO: Attempting to read a path file.\n");
    let not_one = |p: &mut Process| {
        p.put_err(&[b"ERROR: ", file, b" is not a path file\n"].concat());
        Stop::Exit(1)
    };
    let failed = |p: &mut Process| {
        p.put_err(&[b"ERROR reading ", file, b"\n"].concat());
        Stop::Exit(1)
    };
    let path = path_of(file);
    if path.is_dir() {
        p.note(&FS_1494, "a folder is no path file");
        p.put_err(
            &[
                b"ERROR: ",
                file,
                b" cannot be read (FreeSurfer reads it forever)\n",
            ]
            .concat(),
        );
        return Err(Stop::Exit(1));
    }
    let content = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            p.errno = errno_of(&e);
            return Err(not_one(p));
        }
    };
    if content.is_empty() {
        p.note(&FS_1494, "an empty file is no path file");
    }
    if !is_path_file(p, &content) {
        return Err(not_one(p));
    }
    let paths = read_paths(p, file, &content)?;
    let Some(paths) = paths else {
        return Err(failed(p));
    };
    if paths.is_empty() {
        if p.mode().reproduce() {
            p.note(&FS_1499, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1499, "an error");
        p.put_err(&[b"ERROR: ", file, b" holds no path\n"].concat());
        return Err(Stop::Exit(1));
    }
    if paths.len() == 1 {
        if p.mode().reproduce() {
            p.note(&FS_1499, "the warning for one path too");
        } else {
            p.note(&FS_1499, "no warning for one path");
        }
    }
    if paths.len() > 1 || p.mode().reproduce() {
        p.put_out(b"WARNING: Multiple paths read, only using first one.\n");
    }
    let first = &paths[0];
    let mut label = p.label_alloc(first.len() as i32, None, None)?;
    label.n_points = first.len() as i32;
    label.places.clone_from(first);
    Ok(label)
}

/// Whether a line that starts with `#` and holds `Path` comes before the file's end.
fn is_path_file(p: &mut Process, content: &[u8]) -> bool {
    let mut lines = Lines::new(content);
    loop {
        let more = lines.next();
        if !more {
            tell(p, b"Couldn't read file");
            return false;
        }
        if lines.line.starts_with(b"#") && lines.line.windows(4).any(|w| w == b"Path") {
            return true;
        }
    }
}

type Paths = Vec<Vec<LabelPoint>>;

fn read_paths(p: &mut Process, file: &[u8], content: &[u8]) -> Result<Option<Paths>, Stop> {
    let mut lines = Lines::new(content);
    let mut version: Option<i32> = None;
    let mut paths = Vec::new();
    let wrong = |p: &mut Process, line: Option<i32>, what: &str| {
        let mut t = [b"Error reading file ", file, b"\n"].concat();
        if let Some(n) = line {
            t.extend_from_slice(format!("     line number {n}\n").as_bytes());
        }
        t.extend_from_slice(format!("     {what}").as_bytes());
        tell(p, &t);
    };
    while next(p, &mut lines) {
        let line = lines.line;
        if line.starts_with(b"#") {
            continue;
        }
        if line.starts_with(b"VERSION") {
            match sscanf_i32(&line[7..]) {
                None => {
                    wrong(p, Some(lines.count), "couldn't read version number");
                    return Ok(None);
                }
                Some(v) if v != 1 && v != 2 => {
                    wrong(p, None, &format!("wrong version {v}"));
                    return Ok(None);
                }
                v => version = v,
            }
            continue;
        }
        if !line.starts_with(b"BEGINPATH") {
            wrong(p, Some(lines.count), "no expected keyword found");
            return Ok(None);
        }
        let more = next(p, &mut lines);
        let count = [b"NUMVERTICES".as_slice(), b"NUMPOINTS"]
            .iter()
            .find_map(|w| lines.line.strip_prefix(*w));
        let Some(count) = count else {
            wrong(p, Some(lines.count), "expected NUMVERTICES");
            return Ok(None);
        };
        let Some(n) = sscanf_i32(count).filter(|_| more) else {
            wrong(p, Some(lines.count), "couldn't read NUMPOINTS number");
            return Ok(None);
        };
        if n < 0 {
            p.note(&FS_1492, "the line's number");
            let t = format!(
                "Error creating path of\n     size {n}\n     line number {}\n     couldn't read NUMPOINTS number",
                lines.count
            );
            tell(p, t.as_bytes());
            return Ok(None);
        }
        if version.is_none() {
            if !p.mode().reproduce() {
                p.note(&FS_1493, "an error");
                wrong(p, Some(lines.count), "no VERSION line before the path");
                return Ok(None);
            }
            p.note(&FS_1493, "points of no number");
        }
        let mut points = Vec::with_capacity(n.min(1 << 20) as usize);
        for _ in 0..n {
            let there = next(p, &mut lines);
            let read = match version {
                Some(v) => numbers(lines.line, v == 2).filter(|_| there),
                None => Some(([f32::NAN; 3], -1)),
            };
            let Some(([x, y, z], vno)) = read else {
                if p.mode().reproduce() {
                    p.note(&FS_1491, "FreeSurfer's abort");
                    p.put_err(b"free(): double free detected in tcache 2\n");
                    return Err(Stop::Exit(134));
                }
                p.note(&FS_1491, "a message");
                let what = if version == Some(2) {
                    "couldn't read three floats and an int"
                } else {
                    "couldn't read three floats"
                };
                wrong(p, Some(lines.count), what);
                return Ok(None);
            };
            points.push(LabelPoint {
                vno,
                x,
                y,
                z,
                ..LabelPoint::default()
            });
        }
        next(p, &mut lines);
        if !lines.line.starts_with(b"ENDPATH") {
            wrong(p, Some(lines.count), "expected ENDPATH");
            return Ok(None);
        }
        paths.push(points);
    }
    Ok(Some(paths))
}

/// One path of these points written; whether it could be.
pub(super) fn write(p: &mut Process, file: &[u8], points: &[LabelPoint]) -> bool {
    let mut fp = match CFile::open(file, b"w") {
        Ok(fp) => fp,
        Err(e) => {
            p.errno = e;
            tell(p, &[b"Couldn't open ", file].concat());
            return false;
        }
    };
    let mut b = format!(
        "# Path file\nVERSION 2\nBEGINPATH\nNUMPOINTS {}\n",
        points.len()
    )
    .into_bytes();
    for v in points {
        for c in [v.x, v.y, v.z] {
            b.extend_from_slice(&sprintf_f64(b"%f", c.into()));
            b.push(b' ');
        }
        b.extend_from_slice(format!("{}\n", v.vno).as_bytes());
    }
    b.extend_from_slice(b"ENDPATH\n");
    if let (_, Some(e)) = fp.write_bytes(&b) {
        p.errno = e;
    }
    if let Err(e) = fp.close() {
        p.errno = e;
    }
    true
}
