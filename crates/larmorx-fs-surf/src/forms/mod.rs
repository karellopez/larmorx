// SPDX-License-Identifier: Apache-2.0
//! The other formats a surface's name can ask for (`specs/freesurfer-surfio.md` §79): text (`.asc`), movie.byu (`.geo`),
//! icosahedra (`.tri`, `.ico`), VTK, STL and GIFTI.

pub(crate) mod ascii;
pub(crate) mod byu;
pub(crate) mod gifti;
pub(crate) mod ico;
pub(crate) mod stl;
pub(crate) mod vtk;

use larmorx_core::cscan::{is_c_space, strtod, strtof, strtol10};
use larmorx_core::defects::{Defect, FS_147, FS_150};
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop, codes};
use larmorx_fs_core::strings::fgetl;

use crate::names::{format, text};
use crate::shape::failed;
use crate::surface::Surface;

/// A file of one of these formats read: its own contents.
pub(crate) fn read(p: &mut Process, name: &[u8], kind: i32) -> Result<Option<Surface>, Stop> {
    match kind {
        format::ASCII => ascii::read(p, name),
        format::GEO => byu::read(p, name),
        format::ICO => ico::read(p, name),
        format::VTK => vtk::read(p, name),
        format::STL => stl::read(p, name),
        _ => gifti::read(p, name),
    }
}

/// A surface written in one of these formats: 0, or the error's code after a message.
pub(crate) fn write(p: &mut Process, s: &Surface, name: &[u8], kind: i32) -> Result<i32, Stop> {
    match kind {
        format::ASCII => ascii::write(p, s, name),
        format::GEO => byu::write(p, s, name),
        format::ICO => ico::write(p, s, name),
        format::VTK => vtk::write(p, s, name),
        format::STL => stl::write(p, s, name),
        _ => gifti::write_surface(p, s, name),
    }
}

/// A text whose numbers are taken one after the other as C's `fscanf` takes them (§56).
pub(crate) struct Text<'a>(pub &'a [u8]);

impl Text<'_> {
    /// The next line that holds something (`fgetl` with a buffer of `n` bytes).
    pub fn line(&mut self, n: usize) -> Option<Vec<u8>> {
        fgetl(&mut self.0, n)
    }

    /// The next line that holds something, with the white space it begins with.
    pub fn whole_line(&mut self, n: usize) -> Option<Vec<u8>> {
        let before = self.0;
        let line = self.line(n)?;
        let mut taken = &before[..before.len() - self.0.len()];
        taken = taken.strip_suffix(b"\n").unwrap_or(taken);
        let start = taken.iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
        let blanks = taken[start..]
            .iter()
            .take_while(|&&c| is_c_space(c))
            .copied();
        Some(blanks.chain(line).collect())
    }

    pub fn blanks(&mut self) {
        let n = self.0.iter().position(|&c| !is_c_space(c));
        self.0 = &self.0[n.unwrap_or(self.0.len())..];
    }

    /// `%d`.
    pub fn int(&mut self) -> Option<i32> {
        self.blanks();
        let (v, n) = strtol10(self.0);
        self.0 = &self.0[n..];
        (n > 0).then_some(v as i32)
    }

    /// `%f`.
    pub fn float(&mut self) -> Option<f32> {
        self.blanks();
        let (v, n) = strtof(self.0);
        self.0 = &self.0[n..];
        (n > 0).then_some(v)
    }

    /// `%lf`.
    pub fn double(&mut self) -> Option<f64> {
        self.blanks();
        let (v, n) = strtod(self.0);
        self.0 = &self.0[n..];
        (n > 0).then_some(v)
    }

    /// Three `%f` in one call: those it could read before it stopped.
    pub fn triple(&mut self, last: &mut [f32; 3]) -> bool {
        for v in last {
            match self.float() {
                Some(x) => *v = x,
                None => return false,
            }
        }
        true
    }

    /// A character that must come next.
    pub fn mark(&mut self, c: u8) -> bool {
        let there = self.0.first() == Some(&c);
        if there {
            self.0 = &self.0[1..];
        }
        there
    }

    /// `<word> %d %d ...` of up to `n` numbers scanned from a line: what `sscanf` returns (-1: the line ended before a
    /// number), and the numbers.
    pub fn after(line: &[u8], word: &[u8], n: usize) -> (i32, Vec<i32>) {
        let k = line.iter().zip(word).take_while(|(a, b)| a == b).count();
        if k < word.len() {
            return (if k == line.len() { -1 } else { 0 }, Vec::new());
        }
        let mut t = Text(&line[k..]);
        let mut v = Vec::new();
        while v.len() < n {
            match t.int() {
                Some(x) => v.push(x),
                None => break,
            }
        }
        let got = if v.is_empty() && t.0.is_empty() {
            -1
        } else {
            v.len() as i32
        };
        (got, v)
    }
}

/// A file that could not be read as `who` reads it: the message, nothing returned.
pub(crate) fn refused(p: &mut Process, who: &str, name: &[u8], what: &str) -> Option<Surface> {
    let msg = text(&[who.as_bytes(), b"(", name, b"): ", what.as_bytes()]);
    p.error_printf(codes::BAD_FILE, &msg);
    None
}

/// A defect met: with `reproduce` nothing but its notice; else the message and `false`.
pub(crate) fn goes_on(
    p: &mut Process,
    defect: &'static Defect,
    who: &str,
    name: &[u8],
    what: &str,
) -> bool {
    if p.mode().reproduce() {
        p.note(defect, format!("{what}: read on as FreeSurfer does"));
        return true;
    }
    p.note(defect, format!("{what}: refused (FreeSurfer reads on)"));
    refused(p, who, name, what);
    false
}

/// FS-150: a file without a line ends FreeSurfer in a crash.
pub(crate) fn no_line(p: &mut Process, who: &str, name: &[u8]) -> Result<Option<Surface>, Stop> {
    if p.mode().reproduce() {
        p.note(&FS_150, "FreeSurfer's crash on a file without a line");
        return Err(Stop::Exit(139));
    }
    p.note(
        &FS_150,
        "a file without a line refused (FreeSurfer crashes)",
    );
    Ok(refused(p, who, name, "the file holds no line"))
}

/// The vertices given a face's corner one by one: the first with more than 255 faces refused (FS-147), or counted on.
pub(crate) fn too_many_faces(p: &mut Process, vertices: usize, faces: &[[u32; 3]]) -> Option<u32> {
    let mut count = vec![0u32; vertices];
    let v = faces.as_flattened().iter().copied().find(|&v| {
        count[v as usize] += 1;
        count[v as usize] > 255
    })?;
    if p.mode().reproduce() {
        p.note(
            &FS_147,
            "a vertex of more than 255 faces: every face kept in its list (FreeSurfer counts them modulo 256)",
        );
        return None;
    }
    p.note(
        &FS_147,
        "a surface with a vertex of more than 255 faces refused (FreeSurfer counts them modulo 256)",
    );
    Some(v)
}

/// A surface's counts as `MRISalloc` takes them: a negative one is a failed assertion.
pub(crate) fn counts_fit(p: &mut Process, vertices: i32, faces: i32) -> Result<(), Stop> {
    if vertices < 0 {
        return Err(failed(p, "mrisurf_base.cpp", 634, "nvertices >= 0"));
    }
    if faces < 0 {
        return Err(failed(p, "mrisurf_base.cpp", 635, "nfaces >= 0"));
    }
    Ok(())
}

/// A file made for writing as text; its message and code when it cannot be.
pub(crate) fn create(p: &mut Process, name: &[u8], who: &str) -> Result<CFile, i32> {
    CFile::open(name, b"w").map_err(|e| {
        p.errno = e;
        let msg = text(&[who.as_bytes(), b": could not open file ", name]);
        p.error_printf(codes::NO_FILE, &msg);
        codes::NO_FILE
    })
}
