// SPDX-License-Identifier: Apache-2.0
//! A part cut out of a surface (`mris_convert -p`, `specs/mris_convert.md` §2, step 2; `specs/freesurfer-surfio.md` §83, §124.1, §156).

use std::sync::Arc;

use larmorx_core::cscan::{is_c_space, sscanf_i32};
use larmorx_core::defects::{FS_986, FS_1968, FS_2445, FS_2446};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::names::{self, format};
use larmorx_fs_surf::patch::read_patch;
use larmorx_fs_surf::positions::read_vertex_positions;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::{Shape, columns};
use larmorx_fs_surf::surface::Ripped;
use larmorx_fs_surf::{Columns, Mesh, Surface};

use super::earlier::{Earlier, Normals};
use super::{PROGRAM, mris_written, written};

/// What belongs to a patch beside its surface.
pub(super) struct Patch {
    /// The vertices that lie on the cut.
    border: Vec<bool>,
    /// The positions of the surface it was cut from; its own, where `-o` gave it others.
    before: Columns,
    own: Option<Columns>,
}

impl Patch {
    /// Where the patch's normals were measured: at its own positions, whatever other surface gave it its places since.
    pub fn measured_at(&self, s: &Surface) -> Earlier {
        let mut e = Earlier::default();
        if let Some(own) = &self.own {
            let mut q = s.clone();
            q.position = own.clone();
            e.moves(&q, false);
        }
        e
    }
}

/// FreeSurfer's room for a patch's name.
const ROOM: usize = 100;

fn no_file(p: &mut Process, what: &[u8], name: &[u8]) -> Stop {
    let t = [PROGRAM, b": could not read ", what, b" file ", name].concat();
    match p.error_exit(codes::NO_FILE, &t) {
        Err(stop) => stop,
        Ok(_) => Stop::Exit(255),
    }
}

/// The hemisphere a patch's name says: the two letters before its first dot, `lh` without a dot.
fn hemisphere(p: &mut Process, name: &[u8]) -> Vec<u8> {
    let last = names::last_part(name);
    if name.len() >= ROOM {
        p.note(&FS_1968, "a long name taken whole");
    }
    match last.iter().position(|&b| b == b'.') {
        None => b"lh".to_vec(),
        Some(dot) if dot >= 2 => last[dot - 2..dot].to_vec(),
        Some(dot) => {
            p.note(&FS_1968, "the letters there are");
            // (what stands before the name in FreeSurfer's memory is mostly a zero, which ends the text)
            let there = if p.mode().reproduce() { 0 } else { dot };
            last[..there].to_vec()
        }
    }
}

/// A patch file on the surface it was cut from: the surface with the patch's positions (or `original`'s) and what is not of the patch marked,
/// and what else belongs to the patch; nothing for a file that FreeSurfer reads and leaves unused (FS-1006).
pub(super) fn read(
    p: &mut Process,
    name: &[u8],
    original: Option<&[u8]>,
) -> Result<(Surface, Option<Patch>), Stop> {
    let hemi = hemisphere(p, name);
    let whole = [names::folder(name), b"/", &hemi, b".orig"].concat();
    let Some(mut s) = mris_read(p, &whole, false)? else {
        return Err(no_file(p, b"surface", &whole));
    };
    let mut other = None;
    if let Some(file) = original {
        let mut o = s.clone();
        if read_vertex_positions(p, &mut o, file)? != 0 {
            return Err(no_file(p, b"surface", file));
        }
        other = Some(o.position);
    }
    let mut shape = Shape::of(&s, p.io_threads());
    shape.measure_bounds();
    // (FS-986 is about the neighbours of a patch's vertices, which no file of this program tells)
    let earlier = p.take_notices();
    let read = read_patch(p, &s, &mut shape, name);
    let later = p.take_notices();
    for n in earlier.into_vec().into_iter().chain(later.into_vec()) {
        if n.defect.id != FS_986.id {
            p.note(n.defect, n.detail);
        }
    }
    if read? != 0 {
        return Err(no_file(p, b"patch", name));
    }
    let patch = shape.patch.then(|| {
        let flags =
            |n: usize, of: &dyn Fn(usize) -> bool| (0..n).map(|k| i8::from(of(k))).collect();
        s.ripped = Some(Ripped {
            vertices: flags(shape.vertices(), &|v| shape.is_ripped(v)),
            faces: flags(s.mesh.faces().len(), &|f| shape.is_face_ripped(f)),
        });
        let border = on_the_cut(p, &s, name, shape.vertices());
        let before = s.position.clone();
        Patch {
            border,
            before,
            own: other.is_some().then(|| columns(&shape.at)),
        }
    });
    if patch.is_some() {
        s.position = columns(&shape.at);
        s.centre = shape.bounds.centre;
    }
    if let Some(o) = other {
        s.position = o;
    }
    Ok((s, patch))
}

/// The vertices of a patch file that lie on the cut: those whose number is below 0 (a label and a volume say of none that it does).
fn on_the_cut(p: &mut Process, s: &Surface, name: &[u8], n: usize) -> Vec<bool> {
    let file = names::beside(p, s, name);
    let kind = names::file_name_type(p, &file);
    let mut border = vec![false; n];
    let mut mark = |number: i32| {
        let v = number.unsigned_abs().wrapping_sub(1) as usize;
        if let Some(b) = border.get_mut(v) {
            *b = number < 0;
        }
    };
    let Ok(b) = std::fs::read(path_of(&file)) else {
        return border;
    };
    if kind == format::ASCII {
        let words = |l: &&[u8]| {
            let first = l.iter().find(|&&c| !is_c_space(c));
            first.is_some_and(|&c| c != b'#')
        };
        let lines = b.split(|&c| c == b'\n').filter(words);
        // (the count; then a vertex's number and its place in turn)
        for l in lines.skip(1).step_by(2) {
            mark(sscanf_i32(l).unwrap_or(0));
        }
    } else if !matches!(
        kind,
        format::LABEL | format::VOLUME | format::SURFACE_VOLUME
    ) {
        let int = |at: usize| {
            b.get(at..at + 4)
                .and_then(|b| b.first_chunk())
                .map(|b| i32::from_be_bytes(*b))
        };
        let old = int(0).is_some_and(|n| n >= 0);
        let (from, step) = if old { (4, 10) } else { (8, 16) };
        let count = int(from - 4).unwrap_or(0).max(0) as usize;
        for k in 0..count {
            let Some(number) = int(from + step * k) else {
                break;
            };
            mark(number);
        }
    }
    border
}

/// The patch in the format its name says (§124.1): 0, or the error's code after a message.
pub(super) fn write(
    p: &mut Process,
    s: &Surface,
    earlier: &Earlier,
    patch: &Patch,
    name: &[u8],
) -> Result<i32, Stop> {
    let low = name.to_ascii_lowercase();
    if [&b".gii"[..], b".geo", b".stl"]
        .iter()
        .any(|e| low.ends_with(e))
    {
        return whole(p, s, earlier, patch, name);
    }
    let ripped = s.ripped.clone().unwrap_or_default();
    let mut border = patch.border.clone();
    if ripped.vertices[0] == 0 && !border[0] && ripped.faces.iter().any(|&f| f != 0) {
        // (FreeSurfer takes the faces out by giving them vertex 0 three times, and marks the vertices of such faces)
        border[0] = p.mode().reproduce();
        let how = if border[0] {
            "marked"
        } else {
            "as its file says"
        };
        p.note(&FS_2446, how);
    }
    let kept: Vec<usize> = (0..s.mesh.vertices())
        .filter(|&v| ripped.vertices[v] == 0)
        .collect();
    let number = |v: usize| {
        let k = v as i32 + 1;
        if border[v] { -k } else { k }
    };
    let text = low.ends_with(b".asc");
    let mut b = Vec::with_capacity(16 * kept.len() + 8);
    if text {
        let faces = || {
            s.mesh
                .faces()
                .iter()
                .enumerate()
                .filter(|(f, _)| ripped.faces[*f] == 0)
        };
        b.extend_from_slice(b"#!ascii version of patch ");
        b.extend_from_slice(&s.name);
        b.extend_from_slice(b". The 1st index is not a vertex number\n");
        let (n, m) = (kept.len(), faces().count());
        b.extend(format!("{n} {m}\n").as_bytes());
        for &v in &kept {
            b.extend(format!("{} vno={v}\n", number(v)).as_bytes());
            let [x, y, z] = s.position.at(v).map(|c| sprintf_f64(b"%f", c.into()));
            b.extend([&x[..], b"  ", &y, b"  ", &z, b"\n"].concat());
        }
        for (f, [i, j, k]) in faces() {
            b.extend(format!("{f}\n{i} {j} {k} \n").as_bytes());
        }
        put(
            p,
            name,
            &b,
            b"MRISwritePatchAscii: could not open file ",
            b"",
        )
        .map_or_else(Ok, |()| {
            p.put_out(format!("nvertices={n} (valid={n}) nfaces={m}\n").as_bytes());
            Ok(0)
        })
    } else {
        b.extend((-1i32).to_be_bytes());
        b.extend((kept.len() as i32).to_be_bytes());
        for &v in &kept {
            b.extend(number(v).to_be_bytes());
            b.extend(s.position.at(v).into_iter().flat_map(f32::to_be_bytes));
        }
        put(p, name, &b, b"MRISwritePatch: can't create file ", b"\n").map_or_else(Ok, |()| Ok(0))
    }
}

/// The patch in a surface's format, with every vertex of the surface it was cut from.
fn whole(
    p: &mut Process,
    s: &Surface,
    earlier: &Earlier,
    patch: &Patch,
    name: &[u8],
) -> Result<i32, Stop> {
    let ripped = s.ripped.as_ref();
    let out = |f: usize| ripped.is_some_and(|r| r.faces[f] != 0);
    let n = s.mesh.faces().len();
    let kind = names::file_name_type(p, name);
    if kind == format::GIFTI && !s.ripped.as_ref().is_some_and(Ripped::cuts) {
        // (a patch is a cut surface whatever it leaves out: said by one more place than there are vertices)
        let mut s = s.clone();
        if let Some(r) = &mut s.ripped {
            r.vertices.push(1);
        }
        return mris_written(p, &s, name);
    }
    if kind == format::GEO || !(0..n).any(out) {
        return written(p, s, earlier, name);
    }
    let faces = s.mesh.faces().iter().enumerate();
    let whole = s;
    let mut s = whole.clone();
    let mut normal = Vec::new();
    if kind == format::STL {
        // (a face that is taken out keeps the normal it had on the surface before)
        let before = Surface::new(whole.mesh.clone(), patch.before.clone()).face_normals();
        if let Normals::Of(q) = earlier.normals(p, whole) {
            let now = q.face_normals().into_iter().zip(before).enumerate();
            normal = now.map(|(f, (q, b))| if out(f) { b } else { q }).collect();
        }
    }
    let faces: Vec<[u32; 3]> = if p.mode().reproduce() {
        p.note(&FS_2445, "a triangle of vertex 0 for each");
        faces
            .map(|(f, &q)| if out(f) { [0; 3] } else { q })
            .collect()
    } else {
        p.note(&FS_2445, "left out");
        let there = normal.into_iter().enumerate().filter(|q| !out(q.0));
        normal = there.map(|q| q.1).collect();
        faces.filter(|(f, _)| !out(*f)).map(|(_, &q)| q).collect()
    };
    if !normal.is_empty() {
        s.face_normal = Some(normal);
    }
    let flags = vec![0; faces.len()];
    s.mesh = Arc::new(Mesh::new(s.mesh.vertices(), faces));
    if let Some(r) = &mut s.ripped {
        r.faces = flags;
    }
    mris_written(p, &s, name)
}

/// A file made at once; its error's code after a message.
fn put(p: &mut Process, name: &[u8], b: &[u8], what: &[u8], end: &[u8]) -> Result<(), i32> {
    let mut fp = match CFile::open(name, b"wb") {
        Ok(f) => f,
        Err(e) => {
            p.errno = e;
            p.error_printf(codes::NO_FILE, &[what, name, end].concat());
            return Err(codes::NO_FILE);
        }
    };
    fp.write_bytes(b);
    if let Err(e) = fp.close() {
        p.errno = e;
    }
    Ok(())
}
