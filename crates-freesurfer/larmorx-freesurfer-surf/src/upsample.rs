// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface with more triangles (`MRISupsampleSplit`, `utils/mrisutils.cpp`; `MRISedgeSort` and
//! `MRISedgeCompare`, `utils/surfgrad.cpp`), a surface moved by its volume's centre
//! (`MRISshiftCRAS`, `utils/mrisutils.cpp`) and another's coordinates taken (`MRIScopyCoords`,
//! `utils/mrisurf.cpp`): relay 3 of track F, for `mris_convert`.

use std::cmp::Ordering;
use std::path::Path;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::sse::add;
use larmorx_freesurfer_core::utils::resolve;

use crate::aaa::{MriEdge, SurfGlobals};
use crate::alloc::realloc_vertices_and_faces;
use crate::coords::{Io, translate};
use crate::mris::Mris;
use crate::props8;
use crate::props10::{mris_edge_metric, mris_edges, mris_face_metric};
use crate::readwrite;

/// `MRISedgeCompare(a, b, &sort)`: by length then larger area of the two faces, longest first (1) or
/// shortest first (2), or by area then length, largest first (3) or smallest first (4); any other
/// number says so at each comparison and keeps the order.
fn compare(io: &mut Io, sort: i32, a: &MriEdge, b: &MriEdge) -> Ordering {
    let by = |x: f64, y: f64| x.partial_cmp(&y).unwrap_or(Ordering::Equal);
    let (len, area) = (by(a.len, b.len), by(a.maxarea, b.maxarea));
    match sort {
        1 => len.then(area).reverse(),
        2 => len.then(area),
        3 => area.then(len).reverse(),
        4 => area.then(len),
        _ => {
            let _ = writeln!(io.out, "ERROR: MRISEdgeCompare() SorType = {sort}");
            let _ = io.out.flush();
            Ordering::Equal
        }
    }
}

/// `MRISupsampleSplit(srcsurf, nupsamples, SortType)`, `nupsamples` times: the edges in their order,
/// or sorted (`compare`), each one whose two faces are still whole cut at its middle, which makes
/// each of its faces two; the surface written to a temporary file
/// (`FREESURFER_TMP_DIR`, `/tmp` by default; larmorx: the system's folder when there is no
/// `/tmp`) and read again. `None` when that fails.
pub fn upsample_split(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    src: &mut Mris,
    times: i32,
    sort: i32,
) -> Result<Option<Mris>, Fatal> {
    let edges = sorted_edges(g, sg, io, src, sort)?;
    if times <= 1 {
        return split(g, sg, io, dir, src, &edges);
    }
    let mut up: Option<Mris> = None;
    for n in 0..times {
        let _ = writeln!(
            io.out,
            "MRISupsampleSplit() upsample level = {n} SortType={sort} ======================"
        );
        let from = up.as_mut().unwrap_or(src);
        let Some(m) = upsample_split(g, sg, io, dir, from, 1, sort)? else {
            let _ = writeln!(io.out, "ERROR: MRISupsampleSplit() return is NULL");
            return Ok(None);
        };
        up = Some(m);
    }
    Ok(up)
}

fn sorted_edges(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    src: &mut Mris,
    sort: i32,
) -> Result<Vec<MriEdge>, Fatal> {
    mris_edges(io, src);
    mris_face_metric(sg, io, src);
    mris_edge_metric(g, sg, io, src)?;
    let mut edges = src.edges.clone().unwrap_or_default();
    if sort != 0 {
        // (glibc's `qsort_r` of records this large is a merge sort: stable)
        edges.sort_by(|a, b| compare(io, sort, a, b));
    }
    Ok(edges)
}

fn split(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    src: &Mris,
    edges: &[MriEdge],
) -> Result<Option<Mris>, Fatal> {
    let (nv, nf, ne) = (src.nvertices, src.nfaces, edges.len() as i32);
    let mut up = props8::clone(g, sg, io, src)?;
    realloc_vertices_and_faces(g, io.out, io.err, sg, &mut up, nv + ne, 2 * nf)?;
    let _ = writeln!(
        io.out,
        "MRISupsampleSplit(): source nvertices = {nv} nfaces = {nf}, nedges={ne} new nv = {} nf = {}",
        up.nvertices, up.nfaces
    );
    let _ = io.out.flush();
    let mut whole = vec![true; usize::try_from(nf).unwrap_or(0)];
    let (mut vertex, mut face) = (nv, nf);
    for e in edges {
        let f = e.faceno.map(|f| usize::try_from(f).unwrap_or(0));
        if !whole[f[0]] || !whole[f[1]] {
            continue;
        }
        let (a, b) = (
            src.vertex(e.vtxno[0] as usize),
            src.vertex(e.vtxno[1] as usize),
        );
        let middle = |x: f32, y: f32| (f64::from(add(x, y)) / 2.0) as f32;
        let p = [middle(a.x, b.x), middle(a.y, b.y), middle(a.z, b.z)];
        let v = up.vertex_mut(vertex as usize);
        [v.x, v.y, v.z] = p;
        for k in f {
            let [v0, v1, v2] = src.face(k).v;
            let on = |x: i32, y: i32| {
                (x, y) == (e.vtxno[0], e.vtxno[1]) || (x, y) == (e.vtxno[1], e.vtxno[0])
            };
            let (old, new) = if on(v0, v1) {
                ([v0, vertex, v2], [vertex, v1, v2])
            } else if on(v1, v2) {
                ([v0, v1, vertex], [vertex, v2, v0])
            } else {
                ([v0, v1, vertex], [v1, v2, vertex])
            };
            up.face_mut(k).v = old;
            up.face_mut(face as usize).v = new;
            face += 1;
            whole[k] = false;
        }
        vertex += 1;
    }
    (up.nvertices, up.nfaces) = (vertex, face);
    let _ = writeln!(io.out, "new surf nv = {vertex} nf = {face}");
    let folder = match io.env.get("FREESURFER_TMP_DIR") {
        Some(d) => d.to_string_lossy().into_owned(),
        None if Path::new("/tmp").is_dir() => "/tmp".to_owned(),
        None => std::env::temp_dir().to_string_lossy().into_owned(),
    };
    let name = temporary(dir, &folder);
    let _ = writeln!(
        io.out,
        "MRISupsampleSplit(): writing/reading temporary surf to {name}"
    );
    if readwrite::write(g, io, dir, &mut up, &name)? != NO_ERROR {
        let _ = writeln!(
            io.out,
            "MRISupsampleSplit(): could not save temp surf to {name}"
        );
        return Ok(None);
    }
    drop(up);
    let read = readwrite::read(g, sg, io, dir, &name, true);
    if read.as_ref().is_ok_and(Option::is_none) {
        let _ = writeln!(
            io.out,
            "MRISupsampleSplit(): could not read temp surf from {name}"
        );
        return read;
    }
    let _ = std::fs::remove_file(resolve(dir, &name));
    read
}

/// `mkstemp("<folder>/MRISupsample.tmpsurf.XXXXXX")`: a new empty file's name (the last one tried when
/// none can be made: writing to it then says so).
fn temporary(dir: Option<&Path>, folder: &str) -> String {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
        ^ (u64::from(std::process::id()) << 32);
    let mut name = String::new();
    for k in 0..1000u64 {
        let mut x = seed.wrapping_add(k.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let letters: String = (0..6)
            .map(|_| {
                let c = b"abcdefghijklmnopqrstuvwxyz0123456789"[(x % 36) as usize];
                x /= 36;
                char::from(c)
            })
            .collect();
        name = format!("{folder}/MRISupsample.tmpsurf.{letters}");
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(resolve(dir, &name));
        match made {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            _ => break,
        }
    }
    name
}

/// `MRISshiftCRAS(mris, shift)`: the vertices moved by their volume's centre (`vg`'s `c_r`, `c_a`,
/// `c_s`; `add`, `shift` 1: the surface is then in scanner coordinates, `useRealRAS` 1 and its
/// centre the volume's) or back (0, the centre 0).
pub fn shift_cras(mris: &mut Mris, add: bool) {
    let c = [mris.vg.c_r, mris.vg.c_a, mris.vg.c_s];
    mris.useRealRAS = i32::from(add);
    let to = if add { c } else { [0.0; 3] };
    (mris.xctr, mris.yctr, mris.zctr) = (to[0], to[1], to[2]);
    let by = if add { c } else { c.map(|x| -x) };
    translate(mris, by[0], by[1], by[2]);
}

/// `MRIScopyCoords(surf, surfcoords)`: `from`'s coordinates, space and valid geometry; 1 after a line
/// on standard output when the numbers of vertices differ.
pub fn copy_coords(io: &mut Io, surf: &mut Mris, from: &Mris) -> i32 {
    if surf.nvertices != from.nvertices {
        let _ = writeln!(
            io.out,
            "ERROR: MRIScopyCoordsCoords(): surf and surfcoords have diff no of vetices"
        );
        return 1;
    }
    for k in 0..usize::try_from(surf.nvertices).unwrap_or(0) {
        let w = from.vertex(k);
        let p = [w.x, w.y, w.z];
        let v = surf.vertex_mut(k);
        [v.x, v.y, v.z] = p;
    }
    surf.useRealRAS = from.useRealRAS;
    if from.vg.valid != 0 {
        surf.vg = from.vg.clone();
    }
    0
}
