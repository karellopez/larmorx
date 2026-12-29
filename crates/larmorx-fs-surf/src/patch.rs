// SPDX-License-Identifier: Apache-2.0
//! A patch of a surface (`specs/freesurfer-surfio.md` §156): which of its vertices are there, where they are, and which lie on the cut.
//! What a patch leaves out is taken out of the shape, and the vertices beside the cut no longer count it among their neighbours.

use std::sync::Arc;

use larmorx_core::cscan::sscanf_i32;
use larmorx_core::defects::{Defect, FS_986, FS_1006, FS_1007, FS_1008, FS_1010};
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::{Process, Stop, codes};
use larmorx_fs_core::sse;

use crate::forms::Text;
use crate::names::{self, c_str, format, text};
use crate::read;
use crate::rings::{Found, Rings};
use crate::shape::{Four, Shape, form};
use crate::surface::Surface;

/// The room of FreeSurfer's line.
const LINE: usize = 256;
/// The status of a crash.
const CRASH: i32 = 139;

/// An error after its message, and its code.
fn error(p: &mut Process, code: i32, parts: &[&[u8]]) -> i32 {
    p.error_printf(code, &text(parts));
    code
}

/// `MRISreadPatch(surface, name)` (§156.8): `s`, the shape of `surface`, becomes the patch of a file: 0, or an error's code after its
/// message. What the patch leaves out is ripped; every measure is that of the patch. (The original distances are forgotten.)
pub fn read_patch(
    p: &mut Process,
    surface: &Surface,
    s: &mut Shape,
    name: &[u8],
) -> Result<i32, Stop> {
    let file = names::beside(p, surface, c_str(name));
    s.forget_distances();
    let status = match names::file_name_type(p, &file) {
        format::ASCII => from_text(p, s, &file)?,
        format::LABEL => from_label(p, s, &file)?,
        format::VOLUME | format::SURFACE_VOLUME => from_volume(p, s, &file)?,
        format::GIFTI => return from_gifti(p, s, &file),
        _ => from_binary(p, s, &file)?,
    };
    if status != 0 {
        return Ok(status);
    }
    s.rip_alone();
    s.leave_out_ripped(p);
    s.measure_bounds();
    s.patch = true;
    s.kind = form::PATCH;
    s.measure(p)?;
    s.leave_out_ripped(p);
    s.rip_alone();
    s.measure(p)?;
    Ok(0)
}

/// Everything ripped, before the vertices of a patch are put back.
fn rip_all(s: &mut Shape) {
    s.ripped = Some(vec![true; s.vertices()]);
}

/// Vertex `number` of a patch file (from 1; below 0: on the cut), put back.
fn put_back(p: &mut Process, s: &mut Shape, number: i32) -> Result<usize, Stop> {
    let k = if number < 0 {
        number.wrapping_neg().wrapping_sub(1)
    } else {
        number.wrapping_sub(1)
    };
    let v = usize::try_from(k).ok().filter(|&v| v < s.vertices());
    let Some(v) = v else {
        let t = format!("MRISreadPatch: bad vertex # ({k}) found in patch file");
        p.error_exit(codes::BAD_FILE, t.as_bytes())?;
        return Err(Stop::Exit(codes::BAD_FILE & 255));
    };
    s.border[v] = number < 0;
    s.release(v);
    Ok(v)
}

fn no_file(p: &mut Process, errno: i32, file: &[u8]) -> i32 {
    p.errno = errno;
    let who = b"MRISreadPatchNoRemove(";
    error(p, codes::NO_FILE, &[who, file, b"): could not open file"])
}

/// §156.2: the count, then for each point a line with its number and one with its place.
fn from_text(p: &mut Process, s: &mut Shape, file: &[u8]) -> Result<i32, Stop> {
    let fp = match CFile::open_whole(file) {
        Ok(f) => f,
        Err(e) => return Ok(no_file(p, e, file)),
    };
    let mut t = Text(fp.rest());
    let reproduce = p.mode().reproduce();
    let who: &[u8] = b"MRISreadPatchNoRemove(";
    // a value the file does not hold: FreeSurfer goes on with the one it had
    let goes_on = |p: &mut Process, d: &'static Defect, how: &str, what: &str| {
        if reproduce {
            p.note(d, how);
            return None;
        }
        p.note(d, "refused");
        let what = format!("): {what}");
        Some(error(p, codes::BAD_FILE, &[who, file, what.as_bytes()]))
    };
    const BEFORE: &str = "the point before gives it";
    const NEVER: &str = "0 for memory never written";
    let Some(line) = t.line(LINE) else {
        if reproduce {
            p.note(&FS_1007, "FreeSurfer's crash");
            return Err(Stop::Exit(CRASH));
        }
        p.note(&FS_1007, "refused");
        let what = b"): the file holds no line (FreeSurfer reads through a null pointer)";
        return Ok(error(p, codes::BAD_FILE, &[who, file, what]));
    };
    let n = match sscanf_i32(&line) {
        Some(n) => n,
        None => {
            let what = "the first line holds no vertex count";
            if let Some(code) = goes_on(p, &FS_1010, NEVER, what) {
                return Ok(code);
            }
            0
        }
    };
    rip_all(s);
    let mut number = None;
    let mut last: [Option<f64>; 3] = [None; 3];
    for j in 0..n {
        let Some(line) = t.line(LINE) else {
            let what = format!("): could not read line for point {j}\n");
            return Ok(error(p, codes::BAD_PARM, &[who, file, what.as_bytes()]));
        };
        match sscanf_i32(&line) {
            Some(i) => number = Some(i),
            None => {
                let what = format!("point {j} holds no vertex number");
                let (d, how) = match number {
                    Some(_) => (&FS_1008, BEFORE),
                    None => (&FS_1010, NEVER),
                };
                if let Some(code) = goes_on(p, d, how, &what) {
                    return Ok(code);
                }
            }
        }
        let v = put_back(p, s, number.unwrap_or(0))?;
        let Some(line) = t.line(LINE) else {
            let what = format!("): could not read 3 floating values line for point {j}\n");
            let who = b"MRISreadPatch(";
            return Ok(error(p, codes::BAD_PARM, &[who, file, what.as_bytes()]));
        };
        let mut l = Text(&line);
        let missing = last.iter_mut().position(|to| match l.double() {
            Some(x) => {
                *to = Some(x);
                false
            }
            None => true,
        });
        if let Some(from) = missing {
            let what = format!("point {j} holds fewer than 3 coordinates");
            let (d, how) = if last[from..].iter().all(Option::is_some) {
                (&FS_1008, BEFORE)
            } else {
                (&FS_1010, NEVER)
            };
            if let Some(code) = goes_on(p, d, how, &what) {
                return Ok(code);
            }
        }
        let [x, y, z] = last.map(|c| sse::narrow(c.unwrap_or(0.0)));
        s.put(v, [x, y, z, 0.0]);
    }
    Ok(0)
}

/// §156.3: the count, or a version and the count; for each point its number and its place, in hundredths of a millimetre or as floats.
fn from_binary(p: &mut Process, s: &mut Shape, file: &[u8]) -> Result<i32, Stop> {
    let mut fp = match CFile::open(file, b"rb") {
        Ok(f) => f,
        Err(e) => return Ok(no_file(p, e, file)),
    };
    let first = p.fread_int(&mut fp);
    let hundredths = first >= 0;
    let n = if hundredths {
        first
    } else {
        p.fread_int(&mut fp)
    };
    rip_all(s);
    for _ in 0..n {
        let number = p.fread_int(&mut fp);
        let v = put_back(p, s, number)?;
        let mut at = [0f32; 4];
        for to in &mut at[..3] {
            *to = if hundredths {
                let mut c = 0;
                p.fread2(&mut c, &mut fp);
                (f64::from(c) / 100.0) as f32
            } else {
                p.fread_float(&mut fp)
            };
        }
        s.put(v, at);
    }
    Ok(0)
}

/// §156.4: the vertices of a label, where they are.
fn from_label(p: &mut Process, s: &mut Shape, file: &[u8]) -> Result<i32, Stop> {
    p.put_out(&text(&[b"Reading label ", file, b" as a patch\n"]));
    if !file_exists(file) {
        // (FreeSurfer's first line on standard error leaves another number of an error behind)
        const INVALID: i32 = 22;
        p.put_err(b"No such file or directory\n");
        p.errno = INVALID;
        let program = p.progname.clone();
        let t = text(&[&program, b": could not open label file ", file]);
        p.error_printf(codes::NO_FILE, &t);
        return Err(Stop::Exit(1));
    }
    let Some(label) = p.label_read(None, file)? else {
        return Err(Stop::Exit(1));
    };
    rip_all(s);
    let n = s.vertices();
    for l in label.points() {
        let v = l.vno;
        let there = usize::try_from(v).ok();
        let Some(v) = there.filter(|&v| v < n) else {
            let beyond = if v < 0 {
                "< 0".to_owned()
            } else {
                format!("> nvertices={n}")
            };
            p.put_out(format!("ERROR: MRISreadPatch(): vno={v} {beyond}\n").as_bytes());
            return Err(Stop::Exit(1));
        };
        s.release(v);
    }
    Ok(0)
}

/// §156.5: the vertices whose voxel is above a half, where they are.
fn from_volume(p: &mut Process, s: &mut Shape, file: &[u8]) -> Result<i32, Stop> {
    p.put_out(&text(&[
        b"Reading volume ",
        file,
        b" as a patch, thresh=0.5\n",
    ]));
    let Some(m) = p.mri_read_whole(file)? else {
        return Err(Stop::Exit(1));
    };
    let (w, n) = (m.geom.width, s.vertices());
    if w as usize != n {
        p.put_out(
            format!("ERROR: MRISreadPatch(): dimension mismatch, width={w}, nvertices={n}\n")
                .as_bytes(),
        );
        return Err(Stop::Exit(1));
    }
    rip_all(s);
    for v in 0..n {
        if p.mri_get_vox_val(&m, v as i32, 0, 0, 0, 0)? > 0.5 {
            s.release(v);
        }
    }
    Ok(0)
}

/// §156.6: FreeSurfer reads such a file as a surface of its own and gives the caller nothing of it.
fn from_gifti(p: &mut Process, s: &mut Shape, file: &[u8]) -> Result<i32, Stop> {
    if !p.mode().reproduce() {
        p.note(&FS_1006, "refused");
        let what = b"): a GIFTI patch is read into a new surface FreeSurfer does not return (the surface given stays whole): refused";
        let who = b"MRISreadPatchNoRemove(";
        return Ok(error(p, codes::UNSUPPORTED, &[who, file, what]));
    }
    if read::mris_read(p, file, true)?.is_none() {
        p.note(&FS_1006, "FreeSurfer's crash");
        return Err(Stop::Exit(CRASH));
    }
    p.note(&FS_1006, "the surface stays whole");
    s.measure_distances(p)?;
    Ok(0)
}

impl Shape {
    /// A vertex at a place of a patch's file. The normal it had belongs to the surface the patch was cut from: where the patch gives it none
    /// (as many of its faces up as down, all in one plane: FS-121) it has none, and nothing is bent there.
    fn put(&mut self, v: usize, at: Four) {
        (self.at[v], self.normal[v]) = (at, [0.0; 4]);
    }

    /// Every vertex without a face or without a neighbour ripped.
    fn rip_alone(&mut self) {
        for v in 0..self.vertices() {
            let mut faces = self.mesh.corners().of(v).iter();
            let alone = self.rings.within(v, 1).is_empty()
                || !faces.any(|c| !self.is_face_ripped(c.face()));
            if alone {
                self.rip(v);
            }
        }
    }

    /// `MRISremoveRipped` (§144.5): the faces of the ripped vertices ripped, and the vertices that are left no longer have the ripped ones
    /// among their neighbours, nor those they reached through them. FreeSurfer leaves the neighbours as they are (FS-986). The distances
    /// are forgotten. (The faces taken out keep their vertices' numbers here.)
    pub fn leave_out_ripped(&mut self, p: &mut Process) {
        let Some(out) = self.ripped.clone() else {
            return;
        };
        let mesh = self.mesh.clone();
        for (f, face) in mesh.faces().iter().enumerate() {
            if face.iter().any(|&v| out[v as usize]) {
                self.rip_face(f);
            }
        }
        let near = mesh.neighbours();
        let beside = |v: usize| !out[v] && near.of(v).iter().any(|&w| out[w as usize]);
        let kept = |v: usize| {
            let first = self.rings.within(v, 1);
            !out[v] && first.iter().any(|&w| out[w as usize])
        };
        if !(0..out.len()).any(|v| beside(v) && kept(v)) {
            return;
        }
        if p.mode().reproduce() {
            p.note(&FS_986, "the ripped vertices stay among the neighbours");
            return;
        }
        p.note(&FS_986, "the neighbours found again without them");
        self.forget_distances();
        self.forget_original_distances();
        self.rings = Arc::new(self.rings.without(&out));
        self.count_neighbours();
    }
}

impl Rings {
    /// The rings of the vertices that are not out, through such vertices only; those that are out keep theirs.
    fn without(&self, out: &[bool]) -> Rings {
        let n = out.len();
        let mut new = Rings {
            start: Vec::with_capacity(n + 1),
            items: Vec::with_capacity(self.items.len()),
            count: self.count.clone(),
            known: self.known.clone(),
            used: self.used.clone(),
        };
        new.start.push(0);
        let mut found = Found::new(n);
        for v in 0..n {
            let from = new.items.len();
            let own = self.within(v, 3);
            if out[v] || !own.iter().any(|&w| out[w as usize]) {
                new.items.extend_from_slice(own);
            } else {
                found.begin();
                found.first(v as u32);
                let mut ring = [v as u32].to_vec();
                for hop in 0..3 {
                    let mut next = Vec::new();
                    for &u in &ring {
                        for &w in self.within(u as usize, 1) {
                            if !out[w as usize] && found.first(w) {
                                next.push(w);
                            }
                        }
                    }
                    new.items.extend_from_slice(&next);
                    new.count[v][hop] = (new.items.len() - from) as u16;
                    ring = next;
                }
            }
            new.count[v][3] = new.count[v][2];
            new.start.push(new.items.len() as u32);
        }
        new
    }
}
