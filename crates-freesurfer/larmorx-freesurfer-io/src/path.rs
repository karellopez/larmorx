// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! tksurfer's path files (FreeSurfer 8.2.0's `utils/path.cpp`, `include/path.h`; track C relay
//! 67, for `mri_label2label --usepathfiles`, queue item 3.4-29): `PathReadMany`,
//! `PathWriteMany`, `PathAlloc`, `PathFree` (Rust's ownership), `PathIsPathFile`,
//! `PathIsPathFileStream`, `PathConvertToLabel`, `PathCreateFromLabel`.
//!
//! A path file is text: comment lines (`#` first), a `VERSION <1|2>` line, and paths, each
//! `BEGINPATH`, `NUMVERTICES <n>` (or `NUMPOINTS <n>`), `n` lines of `x y z` (version 1) or `x y z
//! vno` (version 2), `ENDPATH`. The lines are read with C's `getline` (glibc's: a line with its
//! newline; at the end of the file or after a read error -1 and the line buffer left as it was).
//!
//! D13 (larmorx_core::defects): FS-1491 (a point line that does not read: FreeSurfer frees the
//! path twice and glibc aborts the program, status 134), FS-1492 (a negative point count: the
//! error message prints a pointer's low bits as the line number), FS-1493 (a path before any
//! `VERSION` line: the version is never set), FS-1494 (a file that is empty or cannot be read:
//! the check reads a line buffer never written; a directory is read forever).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1491, FS_1492, FS_1493, FS_1494};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BAD_FILE, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::run::Environment;

use crate::cfile::CFile;
use crate::label::{Label, label_alloc};

/// The status of a process glibc aborts (`SIGABRT`), as a shell reports it.
pub const ABORTED: i32 = 134;

/// glibc 2.35's message when a small block is freed twice (measured: the official program).
pub const DOUBLE_FREE: &str = "free(): double free detected in tcache 2\n";

/// One point of a path (`PATH_POINT`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PathPoint {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vno: i32,
}

/// A path (`PATH`): its point count, its name (the first 99 bytes of the file it was read from)
/// and its points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FsPath {
    pub n_points: i32,
    pub name: Vec<u8>,
    pub points: Vec<PathPoint>,
}

/// `PathAlloc(n_points, name)`: a path of `n_points` zeroed points; `None` for a negative count.
pub fn path_alloc(n_points: i32, name: Option<&[u8]>) -> Option<FsPath> {
    if n_points < 0 {
        return None;
    }
    let name = name.map(|n| c_str(n)[..c_str(n).len().min(99)].to_vec());
    Some(FsPath {
        n_points,
        name: name.unwrap_or_default(),
        // the points of a path being read are added as they are read (FreeSurfer's zeroed block
        // is only touched there): no block of an absurd count is made up front
        points: Vec::new(),
    })
}

fn c_str(s: &[u8]) -> &[u8] {
    match s.iter().position(|&b| b == 0) {
        Some(n) => &s[..n],
        None => s,
    }
}

/// A line buffer as C's `getline` keeps it: what the last successful call read (`None` before
/// any: a buffer never written, read as zeros, FS-1494).
struct Line {
    bytes: Option<Vec<u8>>,
}

impl Line {
    /// The buffer as a C string.
    fn s(&self) -> &[u8] {
        self.bytes.as_deref().map(c_str).unwrap_or(b"")
    }
    fn starts(&self, p: &[u8]) -> bool {
        self.s().starts_with(p)
    }
}

/// `getline(&line, &size, fp)`: false (-1) when no byte could be read (the buffer kept; a read
/// error's `errno` set).
fn getline(g: &mut Globals, fp: &mut CFile, line: &mut Line) -> bool {
    match fp.fgets(usize::MAX) {
        Some(b) => {
            line.bytes = Some(b);
            true
        }
        None => {
            if let Some(e) = fp.read_errno() {
                g.errno = e;
            }
            false
        }
    }
}

/// `getline` with its failure reported as `PathReadMany` and `PathIsPathFileStream` do
/// (`ErrorPrintf(ERROR_BAD_FILE, "Couldn't read file\n")`).
fn next_line(g: &mut Globals, err: &mut dyn Write, fp: &mut CFile, line: &mut Line) -> bool {
    let ok = getline(g, fp, line);
    if !ok {
        log::error_printf(g, err, ERROR_BAD_FILE, "Couldn't read file\n");
    }
    ok
}

/// FS-1494: a stream whose reads fail without reaching its end (a directory) is read forever by
/// FreeSurfer; larmorx stops after the first failure in both modes.
fn read_forever(g: &mut Globals, err: &mut dyn Write, fp: &CFile, fname: &str) -> bool {
    if fp.ferror() && !fp.feof() {
        g.notices.add(
            &FS_1494,
            format!("{fname}: a path file that cannot be read: FreeSurfer reads it forever"),
        );
        let _ = writeln!(
            err,
            "ERROR: {fname} cannot be read (FreeSurfer reads it forever)"
        );
        return true;
    }
    false
}

/// `PathIsPathFile(fname)`: whether the file opens and a comment line (`#` first) holding `Path`
/// comes before its end (`PathIsPathFileStream`: each line that cannot be read reported).
/// `Err(Fatal::Exit(1))` for a file whose reads fail without end (FS-1494).
pub fn path_is_path_file(
    g: &mut Globals,
    err: &mut dyn Write,
    dir: Option<&Path>,
    fname: &str,
) -> Result<bool, Fatal> {
    let Ok(mut fp) = CFile::open(dir, fname, "r") else {
        return Ok(false);
    };
    let mut line = Line { bytes: None };
    let mut found = false;
    while !fp.feof() && !found {
        let ok = next_line(g, err, &mut fp, &mut line);
        if !ok {
            if read_forever(g, err, &fp, fname) {
                return Err(Fatal::Exit(1));
            }
            if line.bytes.is_none() {
                g.notices.add(
                    &FS_1494,
                    format!(
                        "{fname}: an empty path file: FreeSurfer reads a line buffer it never wrote (taken as empty)"
                    ),
                );
            }
        }
        let s = line.s();
        if s.first() == Some(&b'#') && s.windows(4).any(|w| w == b"Path") {
            found = true;
        }
    }
    let _ = fp.close();
    Ok(found)
}

/// `ErrorReturn(ERROR_BADPARM, ...)`'s message (its status is the caller's).
fn bad(g: &mut Globals, err: &mut dyn Write, msg: &str) -> i32 {
    log::error_printf(g, err, ERROR_BADPARM, msg);
    ERROR_BADPARM
}

/// What a path read ended with: its status, or glibc's abort (FS-1491, `reproduce`).
pub enum ReadMany {
    /// `ERROR_NONE` with the paths read, or an error status (its message printed).
    Done(i32, Vec<FsPath>),
    /// FreeSurfer frees a path twice and glibc aborts the program: its message printed, status
    /// [`ABORTED`].
    Aborted,
}

/// `PathReadMany(fname, &num_read, &paths)`: the paths of a path file (see the module's text).
/// Errors (each `ErrorReturn(ERROR_BADPARM, ...)`, the file's name and line number in the
/// message): a file that does not open (`Couldn't open <f>`), a version line that does not read or
/// names another version than 1 or 2, a `BEGINPATH` not followed by its count line or a count that
/// does not read, a negative count, a point line that does not read (or ends the file), a path not
/// closed by `ENDPATH`, any other line (`no expected keyword found`; blank lines included). A line
/// read at the end of the file (no newline) is skipped unless it is a point or a count. FS-1491,
/// FS-1492, FS-1493, FS-1494.
pub fn path_read_many(
    g: &mut Globals,
    err: &mut dyn Write,
    dir: Option<&Path>,
    fname: &str,
) -> Result<ReadMany, Fatal> {
    let Ok(mut fp) = CFile::open(dir, fname, "r").map_err(|e| g.errno = e) else {
        let code = bad(g, err, &format!("Couldn't open {fname}\n"));
        return Ok(ReadMany::Done(code, Vec::new()));
    };
    let mut line_number = 0;
    let mut line = Line { bytes: None };
    let mut version: Option<i32> = None;
    let mut paths: Vec<FsPath> = Vec::new();
    // the last point read (FreeSurfer's locals keep their values from point to point)
    let mut last = PathPoint::default();
    let mut e = 0;
    let head = |what: &str, n: i32| {
        format!("Error reading file {fname}\n     line number {n}\n     {what}\n")
    };
    while !fp.feof() {
        if !next_line(g, err, &mut fp, &mut line) && read_forever(g, err, &fp, fname) {
            return Err(Fatal::Exit(1));
        }
        line_number += 1;
        if line.s().first() == Some(&b'#') {
            continue;
        }
        if fp.feof() {
            continue;
        }
        if line.starts(b"VERSION") {
            let s = line.s().to_vec();
            let mut b = Bytes::new(&s);
            let mut sc = Scanf::new(&mut b);
            sc.text(&mut e, b"VERSION ");
            let v = sc.d(&mut e, true);
            if sc.finish(&mut e) != 1 {
                let code = bad(g, err, &head("couldn't read version number", line_number));
                return Ok(ReadMany::Done(code, Vec::new()));
            }
            let v = v.unwrap_or(0);
            if v != 1 && v != 2 {
                let msg = format!("Error reading file {fname}\n     wrong version {v}\n");
                let code = bad(g, err, &msg);
                return Ok(ReadMany::Done(code, Vec::new()));
            }
            version = Some(v);
        } else if line.starts(b"BEGINPATH") {
            next_line(g, err, &mut fp, &mut line);
            line_number += 1;
            if !line.starts(b"NUMVERTICES") && !line.starts(b"NUMPOINTS") {
                let code = bad(g, err, &head("expected NUMVERTICES", line_number));
                return Ok(ReadMany::Done(code, Vec::new()));
            }
            let s = line.s().to_vec();
            let count = |key: &[u8], e: &mut i32| {
                let mut b = Bytes::new(&s);
                let mut sc = Scanf::new(&mut b);
                sc.text(e, key);
                let n = sc.d(e, true);
                (sc.finish(e), n.unwrap_or(0))
            };
            let (mut ns, mut num_points) = count(b"NUMVERTICES ", &mut e);
            if ns != 1 {
                (ns, num_points) = count(b"NUMPOINTS ", &mut e);
            }
            if ns != 1 || fp.feof() {
                let code = bad(g, err, &head("couldn't read NUMPOINTS number", line_number));
                return Ok(ReadMany::Done(code, Vec::new()));
            }
            let Some(mut path) = path_alloc(num_points, Some(fname.as_bytes())) else {
                // FS-1492: FreeSurfer's message reads the file's name where the line number goes
                g.notices.add(
                    &FS_1492,
                    format!(
                        "{fname}: a path of {num_points} points: FreeSurfer's message prints the low bits of a pointer as its line number (larmorx prints the line number)"
                    ),
                );
                let msg = format!(
                    "Error creating path of\n     size {num_points}\n     line number {line_number}\n     couldn't read NUMPOINTS number\n"
                );
                let code = bad(g, err, &msg);
                return Ok(ReadMany::Done(code, Vec::new()));
            };
            let v = match version {
                Some(v) => v,
                None => {
                    // FS-1493: the version is never set before this path
                    g.notices.add(
                        &FS_1493,
                        format!(
                            "{fname}: a path before any VERSION line: FreeSurfer reads it with a version it never set (its points' positions are memory never written: not numbers here, vertex -1)"
                        ),
                    );
                    if !g.notices.reproduce() {
                        let code = bad(
                            g,
                            err,
                            &head("no VERSION line before the path", line_number),
                        );
                        return Ok(ReadMany::Done(code, Vec::new()));
                    }
                    // what the official build does (measured on the golden case): no point line is
                    // read; the points keep values never set (vertex -1 and positions that match no
                    // vertex there: here not numbers, from their bits)
                    last = PathPoint {
                        x: f32::from_bits(0x7fc0_0000),
                        y: f32::from_bits(0x7fc0_0000),
                        z: f32::from_bits(0x7fc0_0000),
                        vno: -1,
                    };
                    0
                }
            };
            for _ in 0..num_points {
                next_line(g, err, &mut fp, &mut line);
                line_number += 1;
                let s = line.s().to_vec();
                let mut b = Bytes::new(&s);
                let mut sc = Scanf::new(&mut b);
                let (want, what) = match v {
                    1 => (3, "couldn't read three floats"),
                    2 => (4, "couldn't read three floats and an int"),
                    _ => (0, ""),
                };
                if want > 0 {
                    let x = sc.f(&mut e, true);
                    sc.text(&mut e, b" ");
                    let y = sc.f(&mut e, true);
                    sc.text(&mut e, b" ");
                    let z = sc.f(&mut e, true);
                    let vno = if want == 4 {
                        sc.text(&mut e, b" ");
                        sc.d(&mut e, true)
                    } else {
                        Some(-1)
                    };
                    let n = sc.finish(&mut e);
                    last.x = x.unwrap_or(last.x);
                    last.y = y.unwrap_or(last.y);
                    last.z = z.unwrap_or(last.z);
                    last.vno = vno.unwrap_or(last.vno);
                    if n != want || fp.feof() {
                        // FS-1491: FreeSurfer frees the path twice before its message
                        g.notices.add(
                            &FS_1491,
                            format!(
                                "{fname}: a path's point line {line_number} does not read: FreeSurfer frees the path twice and glibc aborts the program (status 134)"
                            ),
                        );
                        if g.notices.reproduce() {
                            let _ = err.write_all(DOUBLE_FREE.as_bytes());
                            return Ok(ReadMany::Aborted);
                        }
                        let code = bad(g, err, &head(what, line_number));
                        return Ok(ReadMany::Done(code, Vec::new()));
                    }
                }
                path.points.push(last);
            }
            next_line(g, err, &mut fp, &mut line);
            line_number += 1;
            if !line.starts(b"ENDPATH") {
                let code = bad(g, err, &head("expected ENDPATH", line_number));
                return Ok(ReadMany::Done(code, Vec::new()));
            }
            paths.push(path);
        } else {
            let code = bad(g, err, &head("no expected keyword found", line_number));
            return Ok(ReadMany::Done(code, Vec::new()));
        }
    }
    let _ = fp.close();
    Ok(ReadMany::Done(NO_ERROR, paths))
}

/// `PathWriteMany(fname, num_paths, paths)`: `# Path file`, `VERSION 2`, then each path
/// (`BEGINPATH`, `NUMPOINTS <n>`, its points `%f %f %f %d`, `ENDPATH`). A file that does not open:
/// `Couldn't open <f>` (`ErrorReturn(ERROR_BADPARM, ...)`).
pub fn path_write_many(
    g: &mut Globals,
    err: &mut dyn Write,
    dir: Option<&Path>,
    fname: &str,
    paths: &[FsPath],
) -> Result<i32, Fatal> {
    let Ok(mut fp) = CFile::open(dir, fname, "w").map_err(|e| g.errno = e) else {
        return Ok(bad(g, err, &format!("Couldn't open {fname}\n")));
    };
    let mut s = String::from("# Path file\nVERSION 2\n");
    for p in paths {
        s.push_str("BEGINPATH\n");
        s.push_str(&format!("NUMPOINTS {}\n", p.n_points));
        for q in p.points.iter().take(p.n_points.max(0) as usize) {
            s.push_str(&format!(
                "{} {} {} {}\n",
                fmt_f(f64::from(q.x), 0, 6),
                fmt_f(f64::from(q.y), 0, 6),
                fmt_f(f64::from(q.z), 0, 6),
                q.vno
            ));
        }
        s.push_str("ENDPATH\n");
    }
    fp.put_bytes(s.as_bytes());
    let _ = fp.close();
    Ok(NO_ERROR)
}

/// `PathConvertToLabel(path, &label)`: a label (`LabelAlloc` without names: tkregister
/// coordinates, `stat` 0) of the path's points, their positions and vertex numbers.
pub fn path_convert_to_label(
    g: &mut Globals,
    env: &Environment,
    err: &mut dyn Write,
    path: &FsPath,
) -> Result<Label, Fatal> {
    let mut l = label_alloc(g, env, err, path.n_points, None, None)?;
    l.n_points = path.n_points;
    for (lv, p) in l.lv.iter_mut().zip(&path.points) {
        lv.x = p.x;
        lv.y = p.y;
        lv.z = p.z;
        lv.vno = p.vno;
    }
    Ok(l)
}

/// `PathCreateFromLabel(label, &path)`: a path (no name) of the label's points, their positions
/// and vertex numbers.
pub fn path_create_from_label(label: &Label) -> FsPath {
    let n = label.n_points.max(0);
    FsPath {
        n_points: n,
        name: Vec::new(),
        points: label
            .lv
            .iter()
            .take(n as usize)
            .map(|lv| PathPoint {
                x: lv.x,
                y: lv.y,
                z: lv.z,
                vno: lv.vno,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;

    fn read(mode: UpstreamDefects, text: &[u8]) -> (Option<(i32, Vec<FsPath>)>, String) {
        let d = tempfile::tempdir().expect("a folder");
        std::fs::write(d.path().join("p.path"), text).expect("written");
        let mut g = Globals::new(mode);
        let mut err = Vec::new();
        let r = path_read_many(&mut g, &mut err, Some(d.path()), "p.path").expect("no exit");
        let r = match r {
            ReadMany::Done(c, p) => Some((c, p)),
            ReadMany::Aborted => None,
        };
        (r, String::from_utf8_lossy(&err).into_owned())
    }

    #[test]
    fn a_path_of_each_version_reads_and_writes_back() {
        let t = b"# Path file\nVERSION 1\nBEGINPATH\nNUMVERTICES 2\n1 2 3\n-0.5 4.25 1e1\nENDPATH\nBEGINPATH\nNUMPOINTS 1\n7 8 9\nENDPATH\n";
        let (r, _) = read(UpstreamDefects::Fix, t);
        let (code, paths) = r.expect("read");
        assert_eq!((code, paths.len()), (NO_ERROR, 2));
        assert_eq!(
            paths[0].points[1],
            PathPoint {
                x: -0.5,
                y: 4.25,
                z: 10.0,
                vno: -1
            }
        );
        assert_eq!(paths[0].name, b"p.path");
        let d = tempfile::tempdir().expect("a folder");
        let mut g = Globals::new(UpstreamDefects::Fix);
        let mut err = Vec::new();
        let st = path_write_many(&mut g, &mut err, Some(d.path()), "o.path", &paths[..1]);
        assert_eq!(st.expect("no exit"), NO_ERROR);
        let back = std::fs::read_to_string(d.path().join("o.path")).expect("written");
        assert_eq!(
            back,
            "# Path file\nVERSION 2\nBEGINPATH\nNUMPOINTS 2\n1.000000 2.000000 3.000000 -1\n-0.500000 4.250000 10.000000 -1\nENDPATH\n"
        );
    }

    #[test]
    fn a_path_before_its_version_is_an_error_or_memory_never_written() {
        let t = b"# Path\nBEGINPATH\nNUMPOINTS 2\n1 2 3 4\n5 6 7 8\nENDPATH\n";
        let (r, e) = read(UpstreamDefects::Fix, t);
        assert_eq!(r.expect("read").0, ERROR_BADPARM);
        assert!(e.contains("no VERSION line before the path"));
        let (r, _) = read(UpstreamDefects::Reproduce, t);
        let (code, paths) = r.expect("read");
        assert_eq!(code, NO_ERROR);
        assert!(paths[0].points.iter().all(|p| p.vno == -1 && p.x.is_nan()));
    }

    #[test]
    fn a_point_line_that_does_not_read_aborts_in_reproduce() {
        let t = b"# Path\nVERSION 2\nBEGINPATH\nNUMPOINTS 1\n1 2 3\nENDPATH\n";
        let (r, e) = read(UpstreamDefects::Reproduce, t);
        assert!(r.is_none());
        assert_eq!(e, DOUBLE_FREE);
        let (r, e) = read(UpstreamDefects::Fix, t);
        assert_eq!(r.expect("read").0, ERROR_BADPARM);
        assert!(e.contains("couldn't read three floats and an int"));
    }

    #[test]
    fn the_check_wants_a_comment_naming_path() {
        let d = tempfile::tempdir().expect("a folder");
        let mut g = Globals::new(UpstreamDefects::Fix);
        let mut err = Vec::new();
        for (name, text, want) in [
            ("a", &b"# a Path file\nx\n"[..], true),
            ("b", b"x\n# Path\n", true),
            ("c", b"Path\n#path\n", false),
            ("d", b"", false),
        ] {
            std::fs::write(d.path().join(name), text).expect("written");
            let got = path_is_path_file(&mut g, &mut err, Some(d.path()), name).expect("no exit");
            assert_eq!(got, want, "{name}");
        }
        // a folder is read forever by FreeSurfer: an error here
        std::fs::create_dir(d.path().join("dir")).expect("a folder");
        let r = path_is_path_file(&mut g, &mut err, Some(d.path()), "dir");
        assert_eq!(r, Err(Fatal::Exit(1)));
    }
}
