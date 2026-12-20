// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The defects found and segmented (`utils/mrisurf_defect.cpp`): `MRISmarkAmbiguousVertices`
//! (9005-9132), `MRISsegmentDefects` (9134-9214), `mrisSegmentDefect` (9216-9366),
//! `mrisMergeNeighboringDefects` (7514-7705), `mrisMarkRetainedPartOfDefect` (9853-9879) with
//! `mrisDefectRemoveNegativeVertices`, `mrisDefectRemoveDegenerateVertices` and
//! `mrisDefectRemoveProximalVertices` (14948-15065), `mrisFindDefectConvexHull` (14831-14946, the
//! `SMALL_CONVEX_HULL` branch FreeSurfer compiles), the marks and rips (8974-9003, 9881-9947) and
//! `mrisFindGrayWhiteBorderMean` (3539-3588). `ADD_EXTRA_VERTICES` and `FIND_ENCLOSING_LOOP` are 0
//! in FreeSurfer's build: their code is not compiled and not translated.

use std::io::Write;

use larmorx_core::defects::FS_1524;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_VERBOSE, DIAG_WRITE, diag_break};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOMEMORY, Fatal, NO_ERROR};
use larmorx_freesurfer_core::sse::{add, div, mul, sqrt};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{discrete, metric, mp_slow, overlap, props9, valfilter, valmarks};
use larmorx_freesurfer_volume::sample::sample_volume;

use crate::types::{
    DISCARD_VERTEX, Defect, DefectList, FaceDefectList, KEEP_VERTEX, MAX_DEFECT_VERTICES,
    MAX_DEFECTS, MIN_ORIG_DIST, MIN_SPHERE_DIST,
};

/// `FLT_EPSILON`.
const FLT_EPSILON: f32 = f32::EPSILON;
/// `LEFT_HEMISPHERE`.
const LEFT_HEMISPHERE: i32 = 0;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// The first `vnum` neighbours of vertex `vno`.
pub(crate) fn neighbours(mris: &Mris, vno: usize) -> &[i32] {
    let vt = mris.topology(vno);
    let v = vt.v.as_deref().unwrap_or(&[]);
    &v[..usize::try_from(vt.vnum).unwrap_or(0).min(v.len())]
}

/// `FZERO(f)` of a `float`: `fabs(f) < FLT_EPSILON` in `float`.
fn fzero(f: f32) -> bool {
    f.abs() < FLT_EPSILON
}

/// Whether `Gdiag & DIAG_WRITE && DIAG_VERBOSE_ON`.
fn diag_write_verbose(g: &Globals) -> bool {
    g.gdiag & DIAG_WRITE != 0 && g.gdiag & DIAG_VERBOSE != 0
}

/// `<lh|rh>.<subject>.topology.log`: the topology fixer's diagnostic log's name.
fn topology_log(mris: &Mris) -> String {
    let hemi = if mris.hemisphere == LEFT_HEMISPHERE {
        "lh"
    } else {
        "rh"
    };
    format!("{hemi}.{}.topology.log", mris.subject_name)
}

/// A diagnostic file FreeSurfer opens in the working directory (`fopen(name, mode)`): `None`
/// where it cannot be opened.
fn open_diag(dir: Option<&std::path::Path>, name: &str, append: bool) -> Option<std::fs::File> {
    let path = match dir {
        Some(d) => d.join(name),
        None => std::path::PathBuf::from(name),
    };
    let mut o = std::fs::OpenOptions::new();
    if append {
        o.append(true).create(true);
    } else {
        o.write(true).create(true).truncate(true);
    }
    o.open(path).ok()
}

/// `MRISmarkAmbiguousVertices(mris, mark)`: the marks and the curvature cleared, the vertices of
/// edges that are not in two faces marked `mark` (`mrisMarkBadEdgeVertices`), a face table of the
/// current positions (`MHTcreateFaceTable`), `marking ambiguous vertices...` on standard error; then
/// for each unripped face the faces whose edges cross it (`mrisFindAllOverlappingFaces`, the face
/// itself added when missing: `Too many faces` and `ERROR_BADPARM` when the list then holds 1,000);
/// a face with others is ambiguous: its list kept and the vertices of every face in it marked
/// `mark`. With `DIAG_SHOW`, every 25,000 faces `<fno> of <nfaces - 1> faces processed, <n>
/// ambiguous` and an empty line at the end; with `DIAG_SHOW` and verbose each ambiguous face's
/// list; with `DIAG_WRITE` and verbose the lists also into `<hemi>.<subject>.topology.log`.
/// `<n> ambiguous faces found in tessellation` on standard error. The face lists are returned.
pub fn mark_ambiguous_vertices(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mris: &mut Mris,
    mark: i32,
) -> Result<FaceDefectList, Fatal> {
    let nf = usize::try_from(mris.nfaces).unwrap_or(0);
    let mut fdl = FaceDefectList {
        faces: vec![Vec::new(); nf],
    };
    let mut fp = if diag_write_verbose(g) {
        open_diag(dir, &topology_log(mris), false)
    } else {
        None
    };
    discrete::clear_marks(mris);
    metric::clear_curvature(mris);
    valmarks::mark_bad_edge_vertices(mris, mark);
    let mht = Mht::create_face_table(g, io.err, mris)?;
    let _ = writeln!(io.err, "marking ambiguous vertices...");
    let show = g.gdiag & DIAG_SHOW != 0;
    let show_verbose = show && g.gdiag & DIAG_VERBOSE != 0;
    let mut nmarked = 0i32;
    for fno in 0..nf {
        if show && fno % 25000 == 0 && fno != 0 {
            let _ = writeln!(
                io.err,
                "{fno} of {} faces processed, {nmarked} ambiguous",
                mris.nfaces - 1
            );
        }
        if fno as i32 == g.gdiag_no {
            diag_break();
        }
        if mris.face(fno).ripflag != 0 {
            continue;
        }
        let mut flist = overlap::find_all_overlapping_faces(g, io, mris, &mht, fno)?;
        if !flist.contains(&(fno as i32)) {
            if flist.len() == 1000 {
                log::error_exit(g, io.err, ERROR_BADPARM, "Too many faces")?;
            }
            flist.push(fno as i32);
        }
        if flist.len() > 1 {
            nmarked += 1;
            let list = |mris: &Mris| {
                let mut s = format!("{} faces @ fno {fno}\n", flist.len());
                for &f in &flist {
                    let face = mris.face(f as usize);
                    s += &format!(
                        "\tface {f} area {} ({}, {}, {})\n",
                        fmt_f(f64::from(face.area), 2, 4),
                        face.v[0],
                        face.v[1],
                        face.v[2]
                    );
                }
                s + "\n"
            };
            if show_verbose {
                let _ = io.err.write_all(list(mris).as_bytes());
            }
            if diag_write_verbose(g)
                && let Some(f) = fp.as_mut()
            {
                let _ = f.write_all(list(mris).as_bytes());
                let _ = f.flush();
            }
            for &f in &flist {
                let v = mris.face(f as usize).v;
                for vno in v {
                    if vno == g.gdiag_no {
                        diag_break();
                    }
                    mris.vertex_mut(vno as usize).marked = mark as i16;
                }
            }
            fdl.faces[fno] = flist;
        }
    }
    if show {
        let _ = writeln!(io.err);
    }
    drop(fp);
    let _ = writeln!(io.err, "{nmarked} ambiguous faces found in tessellation");
    Ok(fdl)
}

/// `MRISsegmentDefects(mris, mark_ambiguous, mark_segmented)`: each vertex marked
/// `mark_ambiguous`, in vertex order, starts a new defect (`defect_number` its index) segmented by
/// [`segment_defect`]. With `DIAG_WRITE`, each defect's count, area, centroid and vertices appended
/// to `<hemi>.<subject>.topology.log`. A 25,001st defect passes FreeSurfer's list (FS-1524).
pub fn segment_defects(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mris: &mut Mris,
    mark_ambiguous: i32,
    mark_segmented: i32,
) -> Result<DefectList, Fatal> {
    let mut dl = DefectList::default();
    let mut fp = if g.gdiag & DIAG_WRITE != 0 {
        open_diag(dir, &topology_log(mris), true)
    } else {
        None
    };
    let mut warned = false;
    for vno in 0..nverts(mris) {
        if i32::from(mris.vertex(vno).marked) != mark_ambiguous {
            continue;
        }
        if dl.ndefects() as i32 == g.gdiag_no {
            diag_break();
        }
        if dl.ndefects() == MAX_DEFECTS && !warned {
            warned = true;
            g.notices.add(
                &FS_1524,
                format!(
                    "mris_fix_topology: more than {MAX_DEFECTS} defects: FreeSurfer writes the next ones past its defect list (memory it does not own); all kept here"
                ),
            );
        }
        let mut defect = Defect {
            defect_number: dl.ndefects() as i32,
            ..Defect::default()
        };
        segment_defect(
            g,
            io,
            mris,
            vno,
            &mut defect,
            mark_ambiguous,
            mark_segmented,
        )?;
        if let Some(f) = fp.as_mut() {
            let mut s = format!(
                "defect {} found with {} vertices, area {}\n\tcentroid ({},{},{})\n",
                dl.ndefects() + 1,
                defect.nvertices(),
                fmt_f(f64::from(defect.area), 2, 2),
                fmt_f(f64::from(defect.cx), 2, 1),
                fmt_f(f64::from(defect.cy), 2, 1),
                fmt_f(f64::from(defect.cz), 2, 1)
            );
            for &v in &defect.vertices {
                s += &format!("\t{v}\n");
            }
            let _ = f.write_all(s.as_bytes());
        }
        dl.defects.push(defect);
    }
    Ok(dl)
}

/// `mrisSegmentDefect(mris, vno, defect, mark_ambiguous, mark_segmented)`: the region of vertices
/// marked `mark_ambiguous` connected to `vno` (breadth first, each pass over the list as it grows,
/// until a pass adds none), each marked `mark_segmented`; its centroid (the mean of the current
/// positions, `float` sums) and area (the sum of the original vertex areas); every vertex's `val`
/// the area and status `KEEP_VERTEX`; the border (the unmarked 1-hop neighbours, in the order
/// met, marked 2 while collected, then 0); the normal: the border's summed normals normalized (a
/// length below `FLT_EPSILON` taken as 1). A region reaching `MAX_DEFECT_VERTICES - 1` vertices
/// ends the program (`mrisSegmentDefect: max number of defective vertices 900000 exceeded`,
/// `ERROR_NOMEMORY`). Returns 0 (the vertices added, an `ADD_EXTRA_VERTICES` feature not compiled).
pub fn segment_defect(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    vno: usize,
    defect: &mut Defect,
    mark_ambiguous: i32,
    mark_segmented: i32,
) -> Result<i32, Fatal> {
    let too_many = |g: &mut Globals, io: &mut Io| {
        log::error_exit(
            g,
            io.err,
            ERROR_NOMEMORY,
            &format!(
                "mrisSegmentDefect: max number of defective vertices {MAX_DEFECT_VERTICES} exceeded\n"
            ),
        )
    };
    let mut vlist: Vec<i32> = Vec::new();
    if vlist.len() + 1 >= MAX_DEFECT_VERTICES {
        too_many(g, io)?;
    }
    vlist.push(vno as i32);
    {
        let v = mris.vertex_mut(vno);
        v.marked = mark_segmented as i16;
        defect.cx = v.x;
        defect.cy = v.y;
        defect.cz = v.z;
        defect.area = v.origarea;
    }
    loop {
        let mut nfilled = 0;
        let mut i = 0;
        while i < vlist.len() {
            let vi = vlist[i] as usize;
            let vnum = usize::try_from(mris.topology(vi).vnum).unwrap_or(0);
            for n in 0..vnum {
                let vn_no = neighbours(mris, vi)[n];
                if vn_no == g.gdiag_no {
                    diag_break();
                }
                if i32::from(mris.vertex(vn_no as usize).marked) == mark_ambiguous {
                    if vlist.len() + 1 >= MAX_DEFECT_VERTICES {
                        too_many(g, io)?;
                    }
                    vlist.push(vn_no);
                    let vn = mris.vertex_mut(vn_no as usize);
                    vn.marked = mark_segmented as i16;
                    defect.cx = add(defect.cx, vn.x);
                    defect.cy = add(defect.cy, vn.y);
                    defect.cz = add(defect.cz, vn.z);
                    defect.area = add(defect.area, vn.origarea);
                    nfilled += 1;
                }
            }
            i += 1;
        }
        if nfilled == 0 {
            break;
        }
    }
    let n = vlist.len() as f32;
    defect.cx = div(defect.cx, n);
    defect.cy = div(defect.cy, n);
    defect.cz = div(defect.cz, n);
    defect.vertices = vlist;
    defect.status = vec![KEEP_VERTEX; defect.vertices.len()];
    let mut border: Vec<i32> = Vec::new();
    for i in 0..defect.vertices.len() {
        let dv = defect.vertices[i] as usize;
        if defect.vertices[i] == g.gdiag_no {
            diag_break();
        }
        mris.vertex_mut(dv).val = defect.area;
        defect.status[i] = KEEP_VERTEX;
        let vnum = usize::try_from(mris.topology(dv).vnum).unwrap_or(0);
        for n in 0..vnum {
            let vn_no = neighbours(mris, dv)[n];
            if vn_no == g.gdiag_no {
                diag_break();
            }
            let vn = mris.vertex_mut(vn_no as usize);
            if vn.marked == 0 {
                vn.marked = 2;
                border.push(vn_no);
            }
        }
    }
    defect.border = border;
    mark_defect_border(mris, defect, 0);
    let (mut nx, mut ny, mut nz) = (0.0f32, 0.0f32, 0.0f32);
    for &b in &defect.border {
        let v = mris.vertex(b as usize);
        nx = add(nx, v.nx);
        ny = add(ny, v.ny);
        nz = add(nz, v.nz);
    }
    let mut len = sqrt(add(add(mul(nx, nx), mul(ny, ny)), mul(nz, nz)));
    if fzero(len) {
        len = 1.0;
    }
    defect.nx = div(nx, len);
    defect.ny = div(ny, len);
    defect.nz = div(nz, len);
    Ok(0)
}

/// `mrisMergeNeighboringDefects(mris, dl)`: `analyzing neighboring defects...` on standard error;
/// each defect's vertices marked with its number plus 1; then for each defect `i` in order, the
/// marks of other defects among its border's 1-hop neighbours counted per defect (a vertex counted
/// once per border neighbour); every defect counted twice or more (in defect order) is merged into
/// `i` (`      -merging segment <j> into <i>`): its vertices appended, every status
/// `KEEP_VERTEX`, the other defect emptied, the merged normal, centroid and area the means over the
/// vertices of their normals, positions and original areas (not normalized); after merges the
/// vertices re-marked, the border rebuilt (the unmarked 1-hop neighbours, in order) and defect `i`
/// examined again. The empty defects are dropped (the others keep their order); a defect whose
/// area is negative gets its centroid, area and border normal computed again. `<n> defects to be
/// corrected ` on standard error. Marks are left set.
pub fn merge_neighboring_defects(io: &mut Io, mris: &mut Mris, mut dl: DefectList) -> DefectList {
    let _ = writeln!(io.err, "analyzing neighboring defects...");
    let ndefects = dl.ndefects();
    let mut nd = vec![0i32; ndefects + 1];
    for (i, defect) in dl.defects.iter().enumerate() {
        for &v in &defect.vertices {
            mris.vertex_mut(v as usize).marked = (i + 1) as i16;
        }
    }
    let mut i = 0usize;
    while i < ndefects {
        nd.iter_mut().for_each(|c| *c = 0);
        for &b in &dl.defects[i].border {
            for &m in neighbours(mris, b as usize) {
                let marked = i32::from(mris.vertex(m as usize).marked);
                if marked != 0 && marked != (i + 1) as i32 {
                    nd[marked as usize] += 1;
                }
            }
        }
        let mut merged = false;
        for (j, &count) in nd.iter().enumerate().skip(1) {
            if count < 2 {
                continue;
            }
            merged = true;
            let _ = writeln!(io.err, "      -merging segment {} into {i}", j - 1);
            let other = std::mem::take(&mut dl.defects[j - 1].vertices);
            dl.defects[j - 1].status = Vec::new();
            dl.defects[j - 1].border = Vec::new();
            let defect = &mut dl.defects[i];
            defect.area = -1.0;
            defect.vertices.extend_from_slice(&other);
            defect.status = vec![KEEP_VERTEX; defect.vertices.len()];
            let (mut nx, mut ny, mut nz) = (0.0f32, 0.0f32, 0.0f32);
            let (mut cx, mut cy, mut cz, mut area) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for &vno in &defect.vertices {
                let v = mris.vertex(vno as usize);
                nx = add(nx, v.nx);
                ny = add(ny, v.ny);
                nz = add(nz, v.nz);
                cx = add(cx, v.x);
                cy = add(cy, v.y);
                cz = add(cz, v.z);
                area = add(area, v.origarea);
            }
            let n = defect.vertices.len() as f32;
            defect.nx = div(nx, n);
            defect.ny = div(ny, n);
            defect.nz = div(nz, n);
            defect.cx = div(cx, n);
            defect.cy = div(cy, n);
            defect.cz = div(cz, n);
            defect.area = div(area, n);
        }
        if merged {
            let mark = (i + 1) as i16;
            for &vno in &dl.defects[i].vertices {
                mris.vertex_mut(vno as usize).marked = mark;
            }
            let mut border = Vec::new();
            for k in 0..dl.defects[i].vertices.len() {
                let vno = dl.defects[i].vertices[k] as usize;
                let vnum = usize::try_from(mris.topology(vno).vnum).unwrap_or(0);
                for m in 0..vnum {
                    let nb = neighbours(mris, vno)[m];
                    let nv = mris.vertex_mut(nb as usize);
                    if nv.marked != 0 {
                        continue;
                    }
                    nv.marked = -1;
                    border.push(nb);
                }
            }
            for &b in &border {
                mris.vertex_mut(b as usize).marked = 0;
            }
            dl.defects[i].border = border;
            // examined again
            continue;
        }
        i += 1;
    }
    let mut new_dl = DefectList {
        defects: dl
            .defects
            .into_iter()
            .filter(|d| !d.vertices.is_empty())
            .collect(),
    };
    for defect in new_dl.defects.iter_mut() {
        if defect.area >= 0.0 {
            continue;
        }
        let (mut cx, mut cy, mut cz, mut area) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for &vno in &defect.vertices {
            let v = mris.vertex(vno as usize);
            cx = add(cx, v.x);
            cy = add(cy, v.y);
            cz = add(cz, v.z);
            area = add(area, v.origarea);
        }
        let n = defect.vertices.len() as f32;
        defect.area = area;
        defect.cx = div(cx, n);
        defect.cy = div(cy, n);
        defect.cz = div(cz, n);
        let (mut nx, mut ny, mut nz) = (0.0f32, 0.0f32, 0.0f32);
        for &b in &defect.border {
            let v = mris.vertex(b as usize);
            nx = add(nx, v.nx);
            ny = add(ny, v.ny);
            nz = add(nz, v.nz);
        }
        let mut len = sqrt(add(add(mul(nx, nx), mul(ny, ny)), mul(nz, nz)));
        if fzero(len) {
            len = 1.0;
        }
        defect.nx = div(nx, len);
        defect.ny = div(ny, len);
        defect.nz = div(nz, len);
    }
    let _ = writeln!(io.err, "{} defects to be corrected ", new_dl.ndefects());
    new_dl
}

/// `mrisMarkAllDefects(mris, dl, flag)`: every defect's vertices marked `flag`.
pub fn mark_all_defects(mris: &mut Mris, dl: &DefectList, flag: i32) {
    for d in &dl.defects {
        mark_defect(mris, d, flag);
    }
}

/// `mrisRipAllDefects(mris, dl, flag)`: every defect's vertices' rip flag set to `flag`.
pub fn rip_all_defects(mris: &mut Mris, dl: &DefectList, flag: i32) {
    for d in &dl.defects {
        for &v in &d.vertices {
            mris.vertex_mut(v as usize).ripflag = flag as i8;
        }
    }
}

/// `mrisMarkDefect(mris, defect, mark)`: the defect's vertices marked.
pub fn mark_defect(mris: &mut Mris, defect: &Defect, mark: i32) {
    for &v in &defect.vertices {
        mris.vertex_mut(v as usize).marked = mark as i16;
    }
}

/// `mrisMarkDefectConvexHull(mris, defect, mark)`: the convex hull's vertices marked.
pub fn mark_defect_convex_hull(mris: &mut Mris, defect: &Defect, mark: i32) {
    for &v in &defect.chull {
        mris.vertex_mut(v as usize).marked = mark as i16;
    }
}

/// `mrisMarkDefectBorder(mris, defect, mark)`: the border's vertices marked.
pub fn mark_defect_border(mris: &mut Mris, defect: &Defect, mark: i32) {
    for &v in &defect.border {
        mris.vertex_mut(v as usize).marked = mark as i16;
    }
}

/// `mrisMarkRetainedPartOfDefect(mris, defect, fdl, area_threshold, mark_retain, mark_discard,
/// mht, mode)`: the defect's marks cleared; with `mode` 0 the degenerate, proximal and negative
/// vertices discarded ([`remove_degenerate_vertices`], [`remove_proximal_vertices`],
/// [`remove_negative_vertices`]); otherwise every status `KEEP_VERTEX` and the degenerate ones
/// discarded. The face lists, the threshold, the two marks and the table are not used.
pub fn mark_retained_part_of_defect(g: &Globals, mris: &mut Mris, defect: &mut Defect, mode: i32) {
    mark_defect(mris, defect, 0);
    if mode == 0 {
        remove_degenerate_vertices(g, mris, MIN_SPHERE_DIST, defect);
        remove_proximal_vertices(g, mris, MIN_ORIG_DIST, defect);
        remove_negative_vertices(mris, defect);
    } else {
        defect.status.iter_mut().for_each(|s| *s = KEEP_VERTEX);
        remove_degenerate_vertices(g, mris, MIN_SPHERE_DIST, defect);
    }
}

/// `mrisDefectRemoveNegativeVertices(mris, defect)`: a kept vertex in a face of negative area is
/// discarded.
pub fn remove_negative_vertices(mris: &Mris, defect: &mut Defect) {
    for i in 0..defect.vertices.len() {
        if defect.status[i] == DISCARD_VERTEX {
            continue;
        }
        let vt = mris.topology(defect.vertices[i] as usize);
        let num = usize::from(vt.num);
        let f = vt.f.as_deref().unwrap_or(&[]);
        for &fno in &f[..num.min(f.len())] {
            if f64::from(mris.face(fno as usize).area) < 0.0 {
                defect.status[i] = DISCARD_VERTEX;
            }
        }
    }
}

/// The pairwise check of [`remove_degenerate_vertices`] and [`remove_proximal_vertices`]: for
/// each kept vertex `i` of the defect, then each border vertex, every later kept defect vertex `j`
/// whose squared distance (in `float`, the coordinates `pos` gives) is below `min_dist` is
/// discarded (with `DIAG_SHOW` and verbose `discarding proximal vertex <vno>` on standard output,
/// which FreeSurfer prints with `printf`; not a program's path here: no output stream).
fn remove_close(
    g: &Globals,
    mris: &Mris,
    min_dist: f32,
    defect: &mut Defect,
    pos: impl Fn(&larmorx_freesurfer_surf::mris::Vertex) -> (f32, f32, f32),
) -> Vec<i32> {
    let nv = defect.vertices.len();
    let nb = defect.border.len();
    let mut shown = Vec::new();
    for i in 0..nv + nb {
        if i < nv && defect.status[i] == DISCARD_VERTEX {
            continue;
        }
        let vi = defect.vertex_or_border(i);
        if vi == g.gdiag_no {
            diag_break();
        }
        let (vx, vy, vz) = pos(mris.vertex(vi as usize));
        for j in i + 1..nv {
            if defect.status[j] == DISCARD_VERTEX {
                continue;
            }
            let (nx, ny, nz) = pos(mris.vertex(defect.vertices[j] as usize));
            let (dx, dy, dz) = (nx - vx, ny - vy, nz - vz);
            let dist = dx * dx + dy * dy + dz * dz;
            if dist < min_dist {
                if g.gdiag & DIAG_SHOW != 0 && g.gdiag & DIAG_VERBOSE != 0 {
                    shown.push(defect.vertices[j]);
                }
                defect.status[j] = DISCARD_VERTEX;
            }
        }
    }
    shown
}

/// `mrisDefectRemoveDegenerateVertices(mris, min_sphere_dist, defect)`: [`remove_close`] on the
/// canonical (spherical) positions.
pub fn remove_degenerate_vertices(
    g: &Globals,
    mris: &Mris,
    min_sphere_dist: f32,
    defect: &mut Defect,
) -> Vec<i32> {
    remove_close(g, mris, min_sphere_dist, defect, |v| (v.cx, v.cy, v.cz))
}

/// `mrisDefectRemoveProximalVertices(mris, min_orig_dist, defect)`: [`remove_close`] on the
/// original positions.
pub fn remove_proximal_vertices(
    g: &Globals,
    mris: &Mris,
    min_orig_dist: f32,
    defect: &mut Defect,
) -> Vec<i32> {
    remove_close(g, mris, min_orig_dist, defect, |v| {
        (v.origx, v.origy, v.origz)
    })
}

/// `mrisFindDefectConvexHull(mris, defect)` (`SMALL_CONVEX_HULL`): the border, then the border's
/// 1-hop neighbours that are neither in the defect nor in the border (each once, in the order
/// met). The marks are cleared before and after.
pub fn find_defect_convex_hull(g: &Globals, mris: &mut Mris, defect: &mut Defect) {
    defect.chull = defect.border.clone();
    discrete::clear_marks(mris);
    mark_defect_convex_hull(mris, defect, 1);
    mark_defect(mris, defect, 1);
    let mut found = Vec::new();
    for i in 0..defect.border.len() {
        let vno = defect.border[i] as usize;
        if vno as i32 == g.gdiag_no {
            diag_break();
        }
        let vnum = usize::try_from(mris.topology(vno).vnum).unwrap_or(0);
        for n in 0..vnum {
            let nb = neighbours(mris, vno)[n];
            let vn = mris.vertex_mut(nb as usize);
            if vn.marked != 0 {
                continue;
            }
            found.push(nb);
            vn.marked = 1;
        }
    }
    defect.chull.extend_from_slice(&found);
    discrete::clear_marks(mris);
}

/// `mrisFindGrayWhiteBorderMean(mris, mri)`: the normals computed (`MRIScomputeNormals`); for each
/// vertex neither ripped nor marked, `mri` sampled (`MRIsampleVolume`) half a millimetre outside
/// (gray) and inside (white) along its normal, the points in `double` taken to voxels by the
/// surface-RAS-to-voxel matrix ([`props9::mri_surface_ras_to_voxel`]); `val2` the white value,
/// `val2bak` the gray one, `val` their mean (each made `float`); then each of the three fields
/// median filtered twice (`MRISmedianFilterVals`, `...Val2s`, `...Val2baks`).
pub fn find_gray_white_border_mean(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    mri: &Mri,
) -> Result<i32, Fatal> {
    mp_slow::compute_normals(g, sg, io, mris);
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.marked != 0 {
            continue;
        }
        if vno as i32 == g.gdiag_no {
            diag_break();
        }
        let (nx, ny, nz) = (f64::from(v.nx), f64::from(v.ny), f64::from(v.nz));
        let (x, y, z) = (f64::from(v.x), f64::from(v.y), f64::from(v.z));
        let gray = sample_at(g, sg, io, mri, x + 0.5 * nx, y + 0.5 * ny, z + 0.5 * nz)?;
        let white = sample_at(g, sg, io, mri, x - 0.5 * nx, y - 0.5 * ny, z - 0.5 * nz)?;
        let v = mris.vertex_mut(vno);
        v.val2 = white as f32;
        v.val2bak = gray as f32;
        v.val = ((white + gray) / 2.0) as f32;
    }
    valfilter::median_filter_vals(g, mris, 2);
    valfilter::median_filter_val2s(g, mris, 2);
    valfilter::median_filter_val2baks(g, mris, 2);
    Ok(NO_ERROR)
}

/// `mriSurfaceRASToVoxel(x, y, z, &xv, &yv, &zv)` then `MRIsampleVolume(mri, xv, yv, zv, &val)`
/// into a value FreeSurfer's stack held (0 here) when the conversion gave nothing.
pub(crate) fn sample_at(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    x: f64,
    y: f64,
    z: f64,
) -> Result<f64, Fatal> {
    let (_, vox) = props9::mri_surface_ras_to_voxel(g, sg, io, x, y, z)?;
    let (xv, yv, zv) = vox.unwrap_or((0.0, 0.0, 0.0));
    let mut val = 0.0f64;
    sample_volume(g, io.err, mri, xv, yv, zv, &mut val);
    Ok(val)
}
