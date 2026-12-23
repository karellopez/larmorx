// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface read for its positions, normals and neighbours alone (relay 3 of track F, for speed):
//! `MRISread` computes the distances between neighbours, the areas and angles of every face and
//! vertex and the neighbourhoods of three links with their distances, two thirds of its time,
//! which a program that only looks at where the vertices are never reads. [`read_to_look`] gives
//! `MRISread`'s vertices, normals, faces, neighbours, geometry and names, bit for bit, without the
//! rest.
//!
//! It reads so only what the plain steps read without a word: a binary triangle file in tkregister
//! coordinates, `FS_GII` not `.gii`, no `<file>.avg.area.mgh`, no message, no notice, no vertex
//! without a normal (`MRIScomputeNormals` then moves vertices). Anything else is read by
//! [`readwrite::read`] from the start, with its messages.

use std::io::Read;
use std::path::Path;

use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::chklc::chklc_env;
use larmorx_freesurfer_core::diag;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_io::fio::fio_file_exists_readable;

use crate::aaa::SurfGlobals;
use crate::coords::{self, Io};
use crate::mp_slow;
use crate::mris::Mris;
use crate::names::{MRIS_BINARY_QUADRANGLE_FILE, mris_file_name_type};
use crate::nbhd;
use crate::readwrite::{self, RIGHT_HEMISPHERE};
use crate::sfile::{LEFT_HEMISPHERE, c_str};
use crate::trifile::{TRIANGLE_FILE_MAGIC_NUMBER, read_triangle_file};

/// `MRISread(fname, dotkrRasConvert)` without the distances, the areas, the angles, the larger neighbourhoods, the
/// average radius, the faces' cached normals and the stored positions, for a program that reads none of them: the same
/// vertices, unit normals, faces, neighbours (one link), hemisphere, geometry, command lines and
/// Talairach transform.
pub fn read_to_look(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    fname: &str,
    dotkr_ras_convert: bool,
) -> Result<Option<Mris>, Fatal> {
    if let Some(m) = plain(g, sg, io, dir, c_str(fname)) {
        return Ok(Some(m));
    }
    readwrite::read(g, sg, io, dir, fname, dotkr_ras_convert)
}

/// The first three bytes of a file as a number.
fn magic(dir: Option<&Path>, fname: &str) -> Option<i32> {
    let mut b = [0u8; 3];
    let mut f = std::fs::File::open(resolve(dir, fname)).ok()?;
    f.read_exact(&mut b).ok()?;
    Some(i32::from(b[0]) << 16 | i32::from(b[1]) << 8 | i32::from(b[2]))
}

/// The surface read by the plain steps, when nothing in them speaks.
fn plain(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &Io,
    dir: Option<&Path>,
    fname: &str,
) -> Option<Mris> {
    if fname.len() >= 256
        || diag::verbose_on(g)
        || g.gdiag != 0
        || io.env.get("FS_GII").is_some_and(|v| v == ".gii")
        || magic(dir, fname)? != TRIANGLE_FILE_MAGIC_NUMBER
        // (an average surface: read once, by `MRISread`)
        || resolve(dir, &format!("{fname}.avg.area.mgh")).exists()
    {
        return None;
    }
    let mut own = g.clone();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let m = steps(
        &mut own,
        sg,
        &mut Io {
            out: &mut out,
            err: &mut err,
            env: io.env,
        },
        dir,
        fname,
    )?;
    let quiet = out.is_empty()
        && err.is_empty()
        && own.notices.as_slice().len() == g.notices.as_slice().len();
    quiet.then(|| {
        *g = own;
        m
    })
}

fn steps(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    fname: &str,
) -> Option<Mris> {
    // (`MRISfileNameType`'s type of a name without an extension it knows)
    if mris_file_name_type(g, fname) != MRIS_BINARY_QUADRANGLE_FILE
        || fio_file_exists_readable(g, dir, fname) == 0
        || fio_file_exists_readable(g, dir, &format!("{fname}.gii")) != 0
    {
        return None;
    }
    chklc_env(g, io.env);
    let mut mris = read_triangle_file(g, sg, io, dir, fname, 1.0).ok()??;
    if mris.useRealRAS != 0 {
        return None;
    }
    mris.fname = fname.to_owned();
    let last = pathsep::rfind_sep_str(fname).map_or(fname, |i| &fname[i + 1..]);
    mris.hemisphere = match last.as_bytes().first().map(u8::to_ascii_uppercase) {
        Some(b'L') => LEFT_HEMISPHERE,
        Some(b'R') => RIGHT_HEMISPHERE,
        // (the other names' numbers are `MRISread`'s to give)
        _ => return None,
    };
    let nv = usize::try_from(mris.nvertices).ok()?;
    let nf = usize::try_from(mris.nfaces).ok()?;
    face_lists(&mut mris, nv, nf)?;
    nbhd::complete_topology(g, sg, io, &mut mris).ok()?;
    coords::compute_surface_dimensions(&mut mris);
    let before: Vec<[u32; 3]> = (0..nv).map(|v| bits(&mris, v)).collect();
    mp_slow::compute_normals(g, sg, io, &mut mris);
    if (0..nv).any(|v| bits(&mris, v) != before[v]) {
        return None;
    }
    readwrite::read_transform(g, io, dir, &mut mris, fname).ok()?;
    if fio_file_exists_readable(g, dir, &format!("{fname}.avg.area.mgh")) != 0 {
        return None;
    }
    mris.group_avg_vtxarea_loaded = 0;
    mris.orig_xyzspace = mris.useRealRAS;
    Some(mris)
}

fn bits(mris: &Mris, v: usize) -> [u32; 3] {
    let v = mris.vertex(v);
    [v.x, v.y, v.z].map(f32::to_bits)
}

/// Each vertex's faces, in their order, and its place in each (`MRISreadOverAlloc_new`'s loops);
/// `None` for a face with a vertex outside the surface.
fn face_lists(mris: &mut Mris, nv: usize, nf: usize) -> Option<()> {
    let mut count = vec![0u8; nv];
    for f in 0..nf {
        for &v in &mris.face(f).v {
            let c = count.get_mut(usize::try_from(v).ok()?)?;
            *c = c.checked_add(1)?;
        }
    }
    let lists: Vec<(ThinList<i32>, ThinList<u8>)> = count
        .iter()
        .map(|&c| {
            let n = usize::from(c);
            (ThinList::from_elem(0, n), ThinList::from_elem(0, n))
        })
        .collect();
    for (v, (f, n)) in lists.into_iter().enumerate() {
        let t = mris.topology_mut(v);
        t.num = 0;
        (t.f, t.n) = (Some(f), Some(n));
        let v = mris.vertex_mut(v);
        v.curv = 0.0;
        v.origarea = -1.0;
        v.border = 0;
    }
    for f in 0..nf {
        let vs = mris.face(f).v;
        for (m, &v) in vs.iter().enumerate() {
            if vs[..m].contains(&v) {
                // a face with a vertex twice: `MRISread`'s to list
                return None;
            }
            let t = mris.topology_mut(v as usize);
            let i = usize::from(t.num);
            t.f.as_mut()?[i] = f as i32;
            t.n.as_mut()?[i] = m as u8;
            t.num += 1;
        }
    }
    Some(())
}

/// Whether two surfaces have the same vertices, unit normals, faces, neighbours, names and geometry:
/// what [`read_to_look`] promises of `MRISread`'s; the first difference otherwise.
pub fn differs(a: &Mris, b: &Mris) -> Option<String> {
    if (a.nvertices, a.nfaces, a.hemisphere, &a.fname, a.useRealRAS)
        != (b.nvertices, b.nfaces, b.hemisphere, &b.fname, b.useRealRAS)
    {
        return Some("the counts, the hemisphere or the name".to_owned());
    }
    if format!("{:?} {:?}", a.vg, a.status) != format!("{:?} {:?}", b.vg, b.status) {
        return Some("the geometry".to_owned());
    }
    for v in 0..usize::try_from(a.nvertices).unwrap_or(0) {
        let own = |m: &Mris| {
            let w = m.vertex(v);
            [w.x, w.y, w.z, w.nx, w.ny, w.nz].map(f32::to_bits)
        };
        if own(a) != own(b) {
            return Some(format!("vertex {v}"));
        }
        let near = |m: &Mris| {
            let t = m.topology(v);
            let (n, k) = (usize::from(t.num), usize::try_from(t.vnum).unwrap_or(0));
            (
                t.v.as_deref().map(|x| x[..k].to_vec()),
                t.f.as_deref().map(|x| x[..n].to_vec()),
                t.n.as_deref().map(|x| x[..n].to_vec()),
            )
        };
        if near(a) != near(b) {
            return Some(format!("the neighbours of vertex {v}"));
        }
    }
    (0..usize::try_from(a.nfaces).unwrap_or(0))
        .find(|&f| a.face(f).v != b.face(f).v)
        .map(|f| format!("face {f}"))
}
