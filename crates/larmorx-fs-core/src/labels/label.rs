// SPDX-License-Identifier: Apache-2.0
//! Labels (`LABEL`, §76 to §78): read ([`Process::label_read`], [`Process::label_read_from`]), written
//! ([`Process::label_write`], [`Process::label_write_into`]), made, enlarged and copied, their duplicates
//! marked, and a vertex looked up; and a label's coordinates converted between tkregister RAS, scanner RAS
//! and a volume's voxels (§87). FS-423 to FS-429 and FS-437; FS-426's bound is larmorx's own (2^26
//! places).
//!
//! The files are read and written in one pass over their text (a point's five plain numbers without a
//! copy, everything else through the C library's conversions), duplicates are found by vertex and by place in
//! one pass over the points, and a conversion's matrices are made once.

use larmorx_core::cscan::is_c_space;
use larmorx_core::defects::{
    FS_423, FS_424, FS_425, FS_426, FS_427, FS_428, FS_429, FS_437, FS_850,
};

use super::lines::Lines;
use crate::clib::fast;
use crate::clib::printf::sprintf_f64;
use crate::clib::strerror;
use crate::files::has_folder;
use crate::io::CFile;
use crate::io::errno::ENOMEM;
use crate::io::xfmfile::minc_transform;
use crate::maths::Returned;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::maths::mfiles::{CStream, Call};
use crate::mri::Mri;
use crate::mri::geom::{DIAG_SHOW, VolGeom};
use crate::process::{Process, Stop, codes};
use crate::sse;
use crate::strings::c_str;

/// FreeSurfer's name and line buffers (`STRLEN`).
const STRLEN: usize = 1024;
/// The bytes of a label's space field.
const SPACE: usize = 100;
/// The most places a label is given (FS-426).
const MAX_PLACES: i32 = 1 << 26;
/// The bytes of one place in FreeSurfer (its message on a failed allocation counts them).
const PLACE_BYTES: i64 = 36;

/// A label's coordinate systems (§76).
pub mod coords {
    pub const UNKNOWN: i32 = 0;
    pub const TKREG_RAS: i32 = 1;
    pub const SCANNER_RAS: i32 = 2;
    pub const VOXEL: i32 = 3;
}

/// One place of a label (`LABEL_VERTEX`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LabelPoint {
    /// The vertex number (-1: none).
    pub vno: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// The voxel (`xv`, `yv`, `zv`).
    pub voxel: [i32; 3],
    /// Not 0: the point is deleted.
    pub deleted: u8,
    pub stat: f32,
}

/// A label (`LABEL`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Label {
    /// The allocated places (`max_points` of them).
    pub places: Vec<LabelPoint>,
    /// How many of them are points.
    pub n_points: i32,
    /// The coordinate system ([`coords`]).
    pub coords: i32,
    pub name: Vec<u8>,
    pub subject: Vec<u8>,
    /// The coordinate space's text.
    pub space: Vec<u8>,
    pub avg_stat: f64,
    /// The table of vertex indices (`vertex_label_ind`).
    pub vertex_index: Option<Vec<i32>>,
    /// The subject's Talairach transform and its inverse, row by row.
    pub linear: Option<[f64; 16]>,
    pub inverse: Option<[f64; 16]>,
    /// The volume geometry of the surface the label belongs to, when it belongs to one.
    pub surface: Option<Box<VolGeom>>,
}

impl Label {
    /// The points: the first `n_points` places.
    pub fn points(&self) -> &[LabelPoint] {
        &self.places[..self.count()]
    }

    fn points_mut(&mut self) -> &mut [LabelPoint] {
        let n = self.count();
        &mut self.places[..n]
    }

    fn count(&self) -> usize {
        (self.n_points.max(0) as usize).min(self.places.len())
    }

    /// `LabelHasVertex(v, label)`: the first point of vertex `v`, or -1.
    pub fn has_vertex(&self, v: i32) -> i32 {
        let at = self.points().iter().position(|p| p.vno == v);
        at.map_or(-1, |i| i as i32)
    }
}

/// A C string field of `size` bytes: at most `size - 1` of the text's.
fn field(text: &[u8], size: usize) -> Vec<u8> {
    let t = c_str(text);
    t[..t.len().min(size - 1)].to_vec()
}

/// A point line's `%d %f %f %f %f` when its five numbers are plain and the line is one piece of
/// `fgetl`'s: the place, and the text after the line. Blank lines before it are skipped (as `fgetl`
/// does).
#[inline]
fn plain_point(b: &[u8]) -> Option<(LabelPoint, &[u8])> {
    let (mut i, mut line) = (0, 0);
    while let Some(&c) = b.get(i)
        && is_c_space(c)
    {
        i += 1;
        if c == b'\n' {
            line = i;
        }
    }
    let (vno, mut i) = fast::plain_int(b, i)?;
    let mut v = [0.0f32; 4];
    for v in &mut v {
        while let Some(&c) = b.get(i)
            && c != b'\n'
            && is_c_space(c)
        {
            i += 1;
        }
        (*v, i) = fast::plain_f32(b, i)?;
    }
    while let Some(&c) = b.get(i) {
        i += 1;
        if c == b'\n' {
            break;
        }
        if !is_c_space(c) {
            return None;
        }
    }
    if i - line >= STRLEN {
        return None;
    }
    let p = LabelPoint {
        vno,
        x: v[0],
        y: v[1],
        z: v[2],
        stat: v[3],
        ..LabelPoint::default()
    };
    Some((p, &b[i..]))
}

/// The same through the C library's conversions, or `None`.
fn scanned_point(p: &mut Process, line: &[u8]) -> Option<LabelPoint> {
    let mut s = CStream::new(line.to_vec());
    let mut call = Call::new();
    let vno = call.d(p, &mut s)?;
    let mut v = [0.0f32; 4];
    for v in &mut v {
        *v = call.f(p, &mut s)?;
    }
    Some(LabelPoint {
        vno,
        x: v[0],
        y: v[1],
        z: v[2],
        stat: v[3],
        ..LabelPoint::default()
    })
}

/// Cells of 2^-10 for the search of nearly equal places: far larger than `FLT_EPSILON`.
const CELLS: f64 = 1024.0;

fn cell(v: f64) -> i64 {
    (v * CELLS).floor() as i64
}

/// Whether two coordinates are within `FLT_EPSILON` in `float` (never with a NaN).
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < f32::EPSILON
}

impl Process {
    /// `<Progname>: <text>`.
    fn label_message(&self, text: &[u8]) -> Vec<u8> {
        [self.progname.as_slice(), b": ", text].concat()
    }

    /// `SUBJECTS_DIR`, or the end of the program without it.
    fn label_subjects_dir(&mut self) -> Result<Vec<u8>, Stop> {
        if let Some(d) = self.env.get("SUBJECTS_DIR") {
            return Ok(d.to_vec());
        }
        let m =
            self.label_message(b"no subject's directory specified in environment (SUBJECTS_DIR)");
        self.error_exit(codes::BAD_PARM, &m)?;
        Ok(Vec::new())
    }

    /// FS-427's notice when a name is longer than FreeSurfer's buffers.
    fn label_long_names(&mut self, names: &[&[u8]]) {
        if names.iter().any(|n| n.len() >= STRLEN) {
            self.note(
                &FS_427,
                "a label's file name, subject or SUBJECTS_DIR of 1,024 bytes or more used whole (FreeSurfer writes past its buffers)",
            );
        }
    }

    /// FS-426's refusal of `n` places (a negative count is refused without a notice).
    fn label_places(&mut self, n: i32) -> Option<usize> {
        if n > MAX_PLACES {
            self.note(
                &FS_426,
                "a label of more than 2^26 places refused as a failed allocation (FreeSurfer's outcome depends on the machine's memory)",
            );
        }
        if !(0..=MAX_PLACES).contains(&n) {
            self.errno = ENOMEM;
            return None;
        }
        Some(n as usize)
    }

    // ---- §77: reading

    /// `LabelReadFrom(subject, stream)` (§77).
    pub fn label_read_from(
        &mut self,
        subject: Option<&[u8]>,
        fp: &mut CFile,
    ) -> Result<Option<Label>, Stop> {
        let (text, e) = fp.read_rest();
        if let Some(e) = e {
            self.errno = e;
        }
        self.label_from_text(subject, &text)
    }

    fn label_from_text(
        &mut self,
        subject: Option<&[u8]>,
        text: &[u8],
    ) -> Result<Option<Label>, Stop> {
        let mut lines = Lines::new(text);
        // the first line: the coordinate space
        let Some(first) = lines.fgets(STRLEN) else {
            return Ok(None);
        };
        let mut label = Label::default();
        if let Some(at) = find(first, b"vox2ras=") {
            let space = &first[at + 8..];
            label.space = space.strip_suffix(b"\n").unwrap_or(space).to_vec();
            if label.space.len() >= SPACE {
                self.note(
                    &FS_423,
                    "a label's space text of 100 bytes or more kept whole (FreeSurfer writes past its field)",
                );
            }
        }
        label.coords = if find(&label.space, b"voxel").is_some() {
            coords::VOXEL
        } else if find(first, b"scanner").is_some() {
            coords::SCANNER_RAS
        } else {
            coords::TKREG_RAS
        };
        // the count
        let Some(line) = lines.fgetl(STRLEN) else {
            let m = self.label_message(b"empty label");
            self.error_printf(codes::BAD_FILE, &m);
            return Ok(None);
        };
        let count = Call::new().d(self, &mut CStream::new(line.to_vec()));
        let Some(count) = count else {
            self.put_out(&[b"\n", line, b"\n"].concat());
            let m = self.label_message(b"could not scan # of lines from label file");
            self.error_printf(codes::BAD_FILE, &m);
            return Ok(None);
        };
        let Some(places) = self.label_places(count) else {
            let bytes = (PLACE_BYTES * i64::from(count)) as i32;
            let m = self.label_message(
                format!("LabelReadFrom could not allocate {bytes}-sized vector").as_bytes(),
            );
            self.error_exit(codes::NO_MEMORY, &m)?;
            return Ok(None);
        };
        // the points: a line takes 10 bytes at least, so a wrong count takes no memory here
        label
            .places
            .reserve_exact(places.min(lines.rest().len() / 10 + 1));
        let mut read = 0usize;
        while count == 0 || read < places {
            let p = if let Some((p, rest)) = plain_point(lines.rest()) {
                lines = Lines::new(rest);
                p
            } else {
                let Some(line) = lines.fgetl(STRLEN) else {
                    break;
                };
                let Some(p) = scanned_point(self, line) else {
                    let mut m = format!("could not parse {}th line '", read + 1).into_bytes();
                    m.extend_from_slice(line);
                    m.extend_from_slice(b"' in label file");
                    let m = self.label_message(&m);
                    self.error_printf(codes::BAD_FILE, &m);
                    return Ok(None);
                };
                p
            };
            read += 1;
            if count > 0 {
                label.places.push(p);
            }
        }
        if read == 0 {
            let m = self.label_message(b"no data in label file");
            self.error_printf(codes::BAD_FILE, &m);
            return Ok(None);
        }
        label.places.resize(places, LabelPoint::default());
        label.n_points = count;
        if count == 0 {
            self.note(
                &FS_424,
                "a label file's points left out: its count is 0 (FreeSurfer stores them outside the label)",
            );
        } else if read < places {
            if self.mode().reproduce() {
                self.note(
                    &FS_425,
                    "a label file with fewer points than its count: the missing ones vertex 0 at (0, 0, 0)",
                );
            } else {
                self.note(
                    &FS_425,
                    "a label file with fewer points than its count: only the points read are kept",
                );
                label.n_points = read as i32;
            }
        }
        if let Some(subject) = subject {
            self.label_talairach(&mut label, subject)?;
        }
        Ok(Some(label))
    }

    /// §77 step 5: the subject and its Talairach transform.
    fn label_talairach(&mut self, label: &mut Label, subject: &[u8]) -> Result<(), Stop> {
        let subject = c_str(subject);
        let dir = self.label_subjects_dir()?;
        label.subject = field(subject, STRLEN);
        let name = [&dir[..], b"/", subject, b"/mri/transforms/talairach.xfm"].concat();
        self.label_long_names(&[&dir, subject, &name]);
        if !crate::files::file_exists(&name) {
            return Ok(());
        }
        let read = self.input_transform_file(&name);
        let t = read.transform.as_ref().and_then(minc_transform);
        label.inverse = t.as_ref().map(|t| *t.effective_inverse());
        if read.status.is_err() {
            let mut m = b"could not load transform file '".to_vec();
            m.extend_from_slice(&name);
            m.push(b'\'');
            let m = self.label_message(&m);
            self.error_printf(codes::NO_FILE, &m);
            return Ok(());
        }
        label.linear = t.as_ref().map(|t| *t.effective());
        Ok(())
    }

    /// `LabelRead(subject, name)` (§77): the label, or none after its message.
    pub fn label_read(
        &mut self,
        subject: Option<&[u8]>,
        name: &[u8],
    ) -> Result<Option<Label>, Stop> {
        let name = c_str(name);
        let mut file = if let Some(subject) = subject.filter(|_| !has_folder(name)) {
            let dir = self.label_subjects_dir()?;
            let stem = &name[..find(name, b".label").unwrap_or(name.len())];
            let f = [&dir[..], b"/", c_str(subject), b"/label/", stem, b".label"].concat();
            self.label_long_names(&[&dir, &f]);
            f
        } else if find(name, b".label").is_some() {
            name.to_vec()
        } else {
            [name, b".label"].concat()
        };
        self.label_long_names(&[name, &file]);
        if !crate::files::file_exists(&file) && crate::files::file_exists(name) {
            file = name.to_vec();
        }
        self.errno = 0;
        let mut fp = match CFile::open(&file, b"r") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let mut m = strerror(e).into_bytes();
                m.push(b'\n');
                self.errno_after_perror();
                self.put_err(&m);
                let m = self.label_message(&[b"could not open label file ", &file[..]].concat());
                self.error_printf(codes::NO_FILE, &m);
                return Ok(None);
            }
        };
        let mut label = self.label_read_from(subject, &mut fp)?;
        if let Some(label) = &mut label {
            label.name = field(&file, STRLEN);
        }
        Ok(label)
    }

    // ---- §78: writing

    /// `LabelWriteInto(label, stream)` (§78): 0, or 1 after its message.
    pub fn label_write_into(&mut self, label: &Label, fp: &mut CFile) -> i32 {
        let mut line = Vec::with_capacity(256);
        for part in [
            b"#!ascii label ".as_slice(),
            c_str(&label.name),
            b" , from subject ",
            c_str(&label.subject),
            b" vox2ras=",
            c_str(&label.space),
            b"\n",
        ] {
            line.extend_from_slice(part);
        }
        let points = label.points();
        let kept = points.iter().filter(|p| p.deleted == 0);
        let failed = 'write: {
            if self.label_put(fp, &line) {
                break 'write 1;
            }
            line.clear();
            fast::put_u64(&mut line, kept.clone().count() as u64);
            line.push(b'\n');
            if self.label_put(fp, &line) {
                break 'write 2;
            }
            for p in kept {
                line.clear();
                put_point(&mut line, p);
                if self.label_put(fp, &line) {
                    break 'write 3;
                }
            }
            return 0;
        };
        self.note(
            &FS_428,
            "a label's file closed once after its write failed (FreeSurfer closes it twice)",
        );
        self.put_out(format!("ERROR: writing to label file {failed}").as_bytes());
        1
    }

    /// Whether a line did not write.
    fn label_put(&mut self, fp: &mut CFile, line: &[u8]) -> bool {
        let (_, e) = fp.write_bytes(line);
        if let Some(e) = e {
            self.errno = e;
        }
        e.is_some()
    }

    /// `LabelWrite(label, name)` (§78).
    pub fn label_write(&mut self, label: &Label, name: &[u8]) -> Result<i32, Stop> {
        let name = c_str(name);
        let is_label = |n: &[u8]| {
            n.len() >= 6
                && n[n.len() - 6] == b'.'
                && n[n.len() - 5..].eq_ignore_ascii_case(b"label")
        };
        let stem = if is_label(name) {
            &name[..name.len() - 6]
        } else {
            name
        };
        let subject = c_str(&label.subject);
        let file = if !has_folder(stem) && !subject.is_empty() {
            let dir = self.label_subjects_dir()?;
            self.label_long_names(&[&dir]);
            [&dir[..], b"/", subject, b"/label/", stem, b".label"].concat()
        } else if is_label(stem) {
            stem.to_vec()
        } else {
            [stem, b".label"].concat()
        };
        self.label_long_names(&[name, &file]);
        let mut fp = match CFile::open(&file, b"w") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                let m = self.label_message(&[b"could not open label file ", &file[..]].concat());
                return Ok(self.error_return(codes::NO_FILE, codes::NO_FILE, &m));
            }
        };
        let r = self.label_write_into(label, &mut fp);
        if let Err(e) = fp.close() {
            self.errno = e;
        }
        Ok(r)
    }

    // ---- §78: making and copying

    /// `LabelAlloc(n, subject, name)` (§78).
    pub fn label_alloc(
        &mut self,
        n: i32,
        subject: Option<&[u8]>,
        name: Option<&[u8]>,
    ) -> Result<Label, Stop> {
        let mut label = Label {
            space: b"TkReg".to_vec(),
            coords: coords::TKREG_RAS,
            ..Label::default()
        };
        if let Some(s) = subject {
            self.label_subjects_dir()?;
            self.label_long_names(&[c_str(s)]);
            label.subject = field(s, STRLEN);
        } else if let Some(n) = name {
            self.label_long_names(&[c_str(n)]);
            label.name = field(n, STRLEN);
        }
        let Some(places) = self.label_places(n) else {
            let mut m = b"LabelAlloc(".to_vec();
            m.extend_from_slice(name.map_or(b"", c_str));
            m.extend_from_slice(b") could not allocate 0-sized vector");
            let m = self.label_message(&m);
            self.error_exit(codes::NO_MEMORY, &m)?;
            return Ok(label);
        };
        label.places = vec![
            LabelPoint {
                vno: -1,
                ..LabelPoint::default()
            };
            places
        ];
        Ok(label)
    }

    /// `LabelRealloc(label, n)` (§78): the label with `n` places at least; without a label, a new one.
    pub fn label_realloc(&mut self, label: Option<Label>, n: i32) -> Result<Label, Stop> {
        let Some(mut label) = label else {
            return self.label_alloc(n, None, None);
        };
        if n > label.places.len() as i32
            && let Some(places) = self.label_places(n)
        {
            label.places.resize(places, LabelPoint::default());
        }
        Ok(label)
    }

    /// `LabelCopy(src, NULL)` (§78): a new label.
    pub fn label_copy(&mut self, src: &Label) -> Result<Label, Stop> {
        let mut dst =
            self.label_alloc(src.places.len() as i32, Some(&src.subject), Some(&src.name))?;
        self.label_copy_into(src, &mut dst);
        Ok(dst)
    }

    /// `LabelCopy(src, dst)` (§78) of a given label.
    pub fn label_copy_into(&mut self, src: &Label, dst: &mut Label) {
        let points = src.points();
        if dst.places.len() < points.len() {
            self.note(
                &FS_429,
                "a label copied into one with fewer places: made larger (FreeSurfer writes past its places)",
            );
            dst.places.resize(points.len(), LabelPoint::default());
        }
        dst.places[..points.len()].copy_from_slice(points);
        dst.surface.clone_from(&src.surface);
        dst.coords = src.coords;
        dst.space.clone_from(&src.space);
        if src.vertex_index.is_some() {
            dst.vertex_index.clone_from(&src.vertex_index);
        }
        dst.n_points = src.n_points;
        dst.name.clone_from(&src.name);
        dst.subject.clone_from(&src.subject);
    }

    /// `LabelRemoveOverlap(area1, area2)` (`specs/freesurfer-io.md` §140): every point of `label` whose vertex number a
    /// point of `other` has (deleted ones of both included) marked deleted; 0.
    pub fn label_remove_overlap(&mut self, label: &mut Label, other: &Label) -> i32 {
        let taken: std::collections::HashSet<i32> = other.points().iter().map(|p| p.vno).collect();
        let n = label.points().len();
        let mut none = false;
        for p in &mut label.places[..n] {
            if taken.contains(&p.vno) {
                none |= p.vno == -1;
                p.deleted = 1;
            }
        }
        if none {
            self.note(
                &FS_850,
                "points without a vertex match one another: such points removed from a label (as in FreeSurfer)",
            );
        }
        codes::NONE
    }

    /// `LabelRemoveDuplicates(label)` (§78): later points of a vertex met before (without vertices, of a
    /// place within `FLT_EPSILON` in x, y and z) marked deleted; 0.
    pub fn label_remove_duplicates(&mut self, label: &mut Label) -> i32 {
        let removed = mark_duplicates(label.points_mut());
        if self.gdiag & DIAG_SHOW != 0 {
            let mut m =
                format!("{} duplicate vertices removed from label ", removed as i32).into_bytes();
            m.extend_from_slice(c_str(&label.name));
            m.extend_from_slice(b".\n");
            self.put_err(&m);
        }
        0
    }

    // ---- §87: a label's coordinates converted

    /// The destination of a conversion: the source copied into `dst`, or a new label.
    fn label_destination(&mut self, src: &Label, dst: Option<Label>) -> Result<Label, Stop> {
        match dst {
            None => self.label_copy(src),
            Some(mut d) => {
                self.label_copy_into(src, &mut d);
                Ok(d)
            }
        }
    }

    /// Every point through a matrix (none ends the program in the first point's product).
    fn label_transform(&mut self, label: &mut Label, m: Option<&Matrix>) -> Result<(), Stop> {
        if label.count() == 0 {
            return Ok(());
        }
        let Some(m) = m else {
            self.matrix_multiply(None, Some(&Matrix::zeros(4, 1, MATRIX_REAL)), None)?;
            return Ok(());
        };
        let row = |r: i32| [m.at(r, 1), m.at(r, 2), m.at(r, 3), m.at(r, 4)];
        let (rx, ry, rz) = (row(1), row(2), row(3));
        for p in label.points_mut() {
            let v = [p.x, p.y, p.z, 1.0];
            let dot = |r: [f32; 4]| {
                let s = 0.0 + v[0] * r[0] + v[1] * r[1] + v[2] * r[2] + v[3] * r[3];
                if s.is_nan() { nan_dot(r, v) } else { s }
            };
            (p.x, p.y, p.z) = (dot(rx), dot(ry), dot(rz));
        }
        Ok(())
    }

    /// The tkregister-to-scanner matrix of a volume (one without an inverse ends the program).
    fn label_tkreg_to_scanner(&mut self, g: &VolGeom) -> Result<Option<Matrix>, Stop> {
        Ok(match self.tkreg_to_scanner(g, None)? {
            Returned::New(m) => Some(m),
            _ => None,
        })
    }

    /// `LabelToScannerRAS(label, volume, dst)` (§87).
    pub fn label_to_scanner_ras(
        &mut self,
        src: &Label,
        volume: &mut Mri,
        dst: Option<Label>,
    ) -> Result<Label, Stop> {
        let m = self.label_tkreg_to_scanner(&volume.geom)?;
        let mut d = self.label_destination(src, dst)?;
        match d.coords {
            coords::SCANNER_RAS => return Ok(d),
            coords::VOXEL => {
                self.label_from_voxels(&mut d, volume)?;
                self.label_tkreg_to_scanner(&volume.geom)?;
            }
            _ => {}
        }
        self.label_transform(&mut d, m.as_ref())?;
        d.space = b"scanner".to_vec();
        d.coords = coords::SCANNER_RAS;
        Ok(d)
    }

    /// `LabelToSurfaceRAS(label, volume, dst)` and `LabelFromScannerRAS` (§87).
    pub fn label_to_surface_ras(
        &mut self,
        src: &Label,
        volume: &mut Mri,
        dst: Option<Label>,
    ) -> Result<Label, Stop> {
        let m = self.label_tkreg_to_scanner(&volume.geom)?;
        let mut d = self.label_destination(src, dst)?;
        match d.coords {
            coords::TKREG_RAS => return Ok(d),
            coords::VOXEL => {
                self.label_from_voxels(&mut d, volume)?;
                return Ok(d);
            }
            coords::SCANNER_RAS => {
                let back = match &m {
                    Some(m) => self.inverse_of(m)?,
                    None => None,
                };
                self.label_transform(&mut d, back.as_ref())?;
            }
            c => {
                self.error_exit(
                    codes::UNSUPPORTED,
                    format!("LabelToSurfaceRAS: unsupported coords (was {c})").as_bytes(),
                )?;
                return Ok(d);
            }
        }
        d.space = b"TkReg".to_vec();
        d.coords = coords::TKREG_RAS;
        Ok(d)
    }

    /// `LabelToVoxel(label, volume, dst)` (§87).
    pub fn label_to_voxel(
        &mut self,
        src: &Label,
        volume: &mut Mri,
        dst: Option<Label>,
    ) -> Result<Label, Stop> {
        let mut d = self.label_destination(src, dst)?;
        match d.coords {
            coords::VOXEL => return Ok(d),
            coords::SCANNER_RAS => {
                let from = d.clone();
                d = self.label_to_surface_ras(&from, volume, Some(d))?;
            }
            _ => {}
        }
        let m = self.voxel_from_surface_ras(&mut volume.geom)?;
        self.label_transform(&mut d, m.as_ref())?;
        for i in 0..d.count() {
            let p = d.places[i];
            d.places[i].voxel = [p.x, p.y, p.z].map(|v| self.nint(sse::widen(v)));
        }
        d.space = b"voxel".to_vec();
        d.coords = coords::VOXEL;
        Ok(d)
    }

    /// `LabelVoxelToSurfaceRAS(label, volume, dst)` (§87).
    pub fn label_voxel_to_surface_ras(
        &mut self,
        src: &Label,
        volume: &mut Mri,
        dst: Option<Label>,
    ) -> Result<Label, Stop> {
        let mut d = self.label_destination(src, dst)?;
        self.label_from_voxels(&mut d, volume)?;
        Ok(d)
    }

    /// The points taken as voxels of the volume, in place.
    fn label_from_voxels(&mut self, d: &mut Label, volume: &mut Mri) -> Result<(), Stop> {
        let n = d.count();
        if n > 0 {
            let m = match d.surface.take() {
                None => Some(self.surface_ras_from_voxel(&mut volume.geom)?),
                Some(s) => {
                    let m = self.label_surface_matrix(&s, volume, n)?;
                    d.surface = Some(s);
                    m
                }
            };
            // FreeSurfer makes its matrix again for each point: the diagnostic lines once per point
            if d.surface.is_none() {
                for _ in 1..n {
                    if !self.surface_ras_prints() {
                        break;
                    }
                    self.surface_ras_from_voxel(&mut volume.geom)?;
                }
            }
            self.label_transform(d, m.as_ref())?;
        }
        d.space = b"TkReg".to_vec();
        d.coords = coords::TKREG_RAS;
        Ok(())
    }

    /// FS-437: the matrix a surface's label is converted with: the surface's voxels to surface RAS, or with
    /// `reproduce` FreeSurfer's surface RAS to voxels. The messages are repeated for each of `n` points.
    fn label_surface_matrix(
        &mut self,
        s: &VolGeom,
        volume: &mut Mri,
        n: usize,
    ) -> Result<Option<Matrix>, Stop> {
        let reproduce = self.mode().reproduce();
        self.note(
            &FS_437,
            if reproduce {
                "a surface's label in voxels converted with the surface RAS to voxel matrix, as FreeSurfer"
            } else {
                "a surface's label in voxels converted with the voxel to surface RAS matrix (FreeSurfer's is the opposite)"
            },
        );
        let mut to_voxel = None;
        for k in 0..n {
            let tk = if s.valid != 0 {
                self.vg_tkreg_to_ras(s)?
            } else {
                self.label_tkreg_to_scanner(&volume.geom)?
            };
            let back = self.extract_r_to_i(&volume.geom)?;
            to_voxel = match self.matrix_multiply(back.as_ref(), tk.as_ref(), None)? {
                Returned::New(m) => Some(m),
                _ => None,
            };
            // only a geometry of a wrong extent prints anything: once more for each point
            if k == 0 && [s.width, s.height, s.depth].iter().all(|&e| e > 0) {
                break;
            }
        }
        if reproduce {
            return Ok(to_voxel);
        }
        match to_voxel {
            Some(m) => self.inverse_of(&m),
            None => Ok(None),
        }
    }
}

/// The product's row in the official build's order, for a NaN's bits (`specs/freesurfer-maths.md` §8.1).
#[cold]
fn nan_dot(r: [f32; 4], v: [f32; 4]) -> f32 {
    let p = |i: usize| sse::mul32(v[i], r[i]);
    let s = sse::add32(0.0, p(0));
    let s = sse::add32(p(1), s);
    let s = sse::add32(p(2), s);
    sse::add32(s, p(3))
}

/// Where `what` begins in `text` (`strstr`).
fn find(text: &[u8], what: &[u8]) -> Option<usize> {
    text.windows(what.len()).position(|w| w == what)
}

/// A point's line: `%d  %2.3f  %2.3f  %2.3f %10.10f`.
fn put_point(line: &mut Vec<u8>, p: &LabelPoint) {
    fast::put_i32(line, p.vno);
    for (v, gap) in [(p.x, b"  ".as_slice()), (p.y, b"  "), (p.z, b"  ")] {
        line.extend_from_slice(gap);
        if !fast::put_fixed(line, v, 3) {
            line.extend_from_slice(&sprintf_f64(b"%2.3f", sse::widen(v)));
        }
    }
    line.push(b' ');
    if !fast::put_fixed(line, p.stat, 10) {
        line.extend_from_slice(&sprintf_f64(b"%10.10f", sse::widen(p.stat)));
    }
    line.push(b'\n');
}

/// A set of vertex numbers (0 or more): a bit for each up to a bound, the others in a tree.
struct Vertices {
    bits: Vec<u64>,
    others: std::collections::BTreeSet<i32>,
}

impl Vertices {
    fn new(points: &[LabelPoint]) -> Vertices {
        // the bits take less memory than the points
        let most = points.iter().map(|p| p.vno).max().unwrap_or(-1).max(-1);
        let bound = ((i64::from(most) + 1) as usize).min(points.len() * 64 + 4096);
        Vertices {
            bits: vec![0; bound.div_ceil(64)],
            others: Default::default(),
        }
    }

    fn holds(&self, v: i32) -> bool {
        match self.bits.get(v as usize / 64) {
            Some(b) => b >> (v % 64) & 1 == 1,
            None => self.others.contains(&v),
        }
    }

    fn add(&mut self, v: i32) {
        match self.bits.get_mut(v as usize / 64) {
            Some(b) => *b |= 1 << (v % 64),
            None => {
                self.others.insert(v);
            }
        }
    }
}

/// Points without a vertex by their cell: each cell's chain of points in a table of heads.
struct Cells {
    heads: Vec<u32>,
    next: Vec<u32>,
    cell: Vec<[i64; 3]>,
    point: Vec<u32>,
}

impl Cells {
    fn new(points: &[LabelPoint]) -> Cells {
        let n = points.iter().filter(|p| p.vno < 0).count();
        Cells {
            heads: vec![
                u32::MAX;
                if n == 0 {
                    0
                } else {
                    (2 * n).next_power_of_two()
                }
            ],
            next: Vec::new(),
            cell: Vec::new(),
            point: Vec::new(),
        }
    }

    fn head(&self, c: &[i64; 3]) -> usize {
        let mut h = 0u64;
        for v in c {
            h = (h.rotate_left(23) ^ *v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
        (h >> 32) as usize & (self.heads.len() - 1)
    }

    fn add(&mut self, c: [i64; 3], point: u32) {
        let h = self.head(&c);
        self.next.push(self.heads[h]);
        self.heads[h] = self.cell.len() as u32;
        self.cell.push(c);
        self.point.push(point);
    }

    /// The points of a cell.
    fn of<'a>(&'a self, c: &'a [i64; 3]) -> impl Iterator<Item = usize> + 'a {
        let mut at = self.heads[self.head(c)];
        std::iter::from_fn(move || {
            while at != u32::MAX {
                let i = at as usize;
                at = self.next[i];
                if self.cell[i] == *c {
                    return Some(self.point[i] as usize);
                }
            }
            None
        })
    }
}

/// §78's marks: for each point not deleted, in order, every later point of the same vertex (both 0 or
/// more), or (both below 0) of a place within `FLT_EPSILON`; how many marks were made.
fn mark_duplicates(points: &mut [LabelPoint]) -> usize {
    let mut marks = 0;
    // the vertices, and the places without one, of the points not deleted when their turn came
    let mut met = Vertices::new(points);
    let mut cells = Cells::new(points);
    let place = |p: &LabelPoint| [p.x, p.y, p.z];
    for i in 0..points.len() {
        let p = points[i];
        if p.vno >= 0 {
            if met.holds(p.vno) {
                points[i].deleted = 1;
                marks += 1;
            } else if p.deleted == 0 {
                met.add(p.vno);
            }
            continue;
        }
        // a NaN or an infinity is near nothing
        let at = place(&p);
        if !at.iter().all(|v| v.is_finite()) {
            continue;
        }
        let at64 = at.map(f64::from);
        let eps = f64::from(f32::EPSILON) * 2.0;
        let lo = at64.map(|v| cell(v - eps));
        let hi = at64.map(|v| cell(v + eps));
        let mut hits = 0;
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    for j in cells.of(&[x, y, z]) {
                        let q = place(&points[j]);
                        hits += usize::from((0..3).all(|k| near(q[k], at[k])));
                    }
                }
            }
        }
        marks += hits;
        if hits > 0 {
            points[i].deleted = 1;
        } else if p.deleted == 0 {
            cells.add(at64.map(cell), i as u32);
        }
    }
    marks
}
