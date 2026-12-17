// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's main connected component (`utils/mrisurf_deform.cpp`: `MRISextractMarkedVertices`
//! 2874-3012 and `MRISextractMainComponent` 3014-3156; fs.deform, queue item 3.4-06, taken early by
//! relay 64 of track C for `mris_extract_main_component`, queue item 3.4-14).
//!
//! [`extract_main_component`] numbers the components in the vertices' `marked` field, a `short`:
//! FreeSurfer's numbers from 32,768 on do not fit (FS-1397); the port's numbers are whole by
//! default. The components are found by a search from each first vertex over the vertices that
//! name it as a neighbour, which gives the sets FreeSurfer's repeated sweeps over every vertex
//! give (a vertex joins a component when one of its own 1-hop neighbours is in it).

// the loops index several of FreeSurfer's parallel tables by vertex and face number, as its own do
#![allow(clippy::needless_range_loop)]

use larmorx_core::defects::FS_1397;
use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::aaa::{SurfGlobals, VERTICES_PER_FACE};
use larmorx_freesurfer_surf::alloc;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::discrete::clear_marks;
use larmorx_freesurfer_surf::formats::MRIS_TRIANGULAR_SURFACE;
use larmorx_freesurfer_surf::mris::{Face, Mris, Vertex, VertexTopology};
use larmorx_freesurfer_surf::nbhd::set_nsize_cur;
use larmorx_freesurfer_surf::topology::{add_vnum, clear_vnum};
use larmorx_freesurfer_surf::valmarks::triangle_marked;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

fn nfaces(mris: &Mris) -> usize {
    usize::try_from(mris.nfaces).unwrap_or(0)
}

/// `MRISextractMarkedVertices(mris)`: a new triangle surface (`MRISalloc` with the surface's
/// counts) of the vertices whose `marked` is 0, in their order, and of the faces none of whose
/// vertices is marked, in theirs; `useRealRAS`, the volume geometry, `status` and
/// `origxyz_status` copied. Each kept vertex keeps its current, original (`MRISsetOriginalXYZ`),
/// temporary, normal and canonical coordinates, `val`, `val2`, `valbak`, `val2bak`, `imag_val`,
/// `curv`, `curvbak`, `stat`, `mean`, `mean_imag`, `std_error`, `H`, `K`, `k1`, `k2` (`border` 0);
/// its faces those kept (renumbered, with the vertex's place in each), its neighbours its 1-hop
/// neighbours kept (renumbered), `nsizeMax` and the size in use 1.
pub fn extract_marked_vertices(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
) -> Result<Mris, Fatal> {
    let nv = nverts(mris);
    let nf = nfaces(mris);
    let mut face_trans = vec![-1i32; nf];
    let mut vertex_trans = vec![-1i32; nv];
    let mut out = alloc::alloc(
        g,
        &mut *io.out,
        &mut *io.err,
        sg,
        mris.nvertices,
        mris.nfaces,
    )?;
    out.useRealRAS = mris.useRealRAS;
    out.vg = mris.vg.clone();
    out.r#type = MRIS_TRIANGULAR_SURFACE;
    out.status = mris.status;
    out.origxyz_status = mris.origxyz_status;
    let file = format!("{}/utils/mrisurf_deform.cpp", diag::BUILD_ROOT);

    let mut new_nvertices: i32 = 0;
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.marked != 0 {
            continue;
        }
        let dst = new_nvertices as usize;
        {
            let d = out.vertex_mut(dst);
            (d.x, d.y, d.z) = (v.x, v.y, v.z);
        }
        coords::set_original_xyz(
            g,
            io,
            &mut out,
            new_nvertices,
            v.origx,
            v.origy,
            v.origz,
            &file,
            2912,
        )?;
        let d = out.vertex_mut(dst);
        (d.tx, d.ty, d.tz) = (v.tx, v.ty, v.tz);
        (d.nx, d.ny, d.nz) = (v.nx, v.ny, v.nz);
        (d.cx, d.cy, d.cz) = (v.cx, v.cy, v.cz);
        d.val = v.val;
        d.val2 = v.val2;
        d.valbak = v.valbak;
        d.val2bak = v.val2bak;
        d.imag_val = v.imag_val;
        d.curv = v.curv;
        d.curvbak = v.curvbak;
        d.stat = v.stat;
        d.mean = v.mean;
        d.mean_imag = v.mean_imag;
        d.std_error = v.std_error;
        d.H = v.H;
        d.K = v.K;
        d.k1 = v.k1;
        d.k2 = v.k2;
        d.border = 0;
        out.topology_mut(dst).num = mris.topology(vno).num;
        vertex_trans[vno] = new_nvertices;
        new_nvertices += 1;
    }
    alloc::truncate_nvertices(g, &mut *io.out, &mut *io.err, &mut out, new_nvertices)?;

    let mut new_nfaces: i32 = 0;
    for fno in 0..nf {
        if triangle_marked(mris, fno) {
            continue;
        }
        let f = mris.face(fno).v;
        let fdst = out.face_mut(new_nfaces as usize);
        for n in 0..VERTICES_PER_FACE {
            fdst.v[n] = vertex_trans[f[n] as usize];
        }
        face_trans[fno] = new_nfaces;
        new_nfaces += 1;
    }
    alloc::truncate_nfaces(g, &mut *io.out, &mut *io.err, &mut out, new_nfaces)?;

    for vno in 0..nv {
        if mris.vertex(vno).marked != 0 {
            continue;
        }
        let dst = vertex_trans[vno];
        if dst < 0 || dst >= out.nvertices {
            continue;
        }
        let dst = dst as usize;
        let vt = mris.topology(vno);
        let num = usize::from(vt.num);
        let vf = vt.f.as_deref().unwrap_or(&[]);
        let vn = vt.n.as_deref().unwrap_or(&[]);
        let mut f = Vec::new();
        let mut n = Vec::new();
        for k in 0..num {
            if triangle_marked(mris, vf[k] as usize) {
                continue;
            }
            n.push(vn[k]);
            f.push(face_trans[vf[k] as usize]);
        }
        {
            let d = out.topology_mut(dst);
            d.num = f.len() as u8;
            d.f = Some(ThinList::from_slice(&f));
            d.n = Some(ThinList::from_slice(&n));
        }
        clear_vnum(g, sg, &mut *io.err, &mut out, dst);
        let vnum = usize::try_from(vt.vnum).unwrap_or(0);
        let vv = vt.v.as_deref().unwrap_or(&[]);
        let mut nbrs = Vec::new();
        for &w in &vv[..vnum] {
            if mris.vertex(w as usize).marked == 0 {
                add_vnum(g, sg, &mut *io.err, &mut out, dst, 1);
                nbrs.push(vertex_trans[w as usize]);
            }
        }
        {
            let d = out.topology_mut(dst);
            d.nsizeMax = 1;
            d.v = Some(ThinList::from_slice(&nbrs));
        }
        set_nsize_cur(g, io, &mut out, dst, 1)?;
    }
    Ok(out)
}

/// [`extract_marked_vertices`] of a surface the caller no longer needs: the same new surface (equal
/// field by field), made in the input's own arrays (each kept vertex, its topology and each kept
/// face moved to its new place, everything [`extract_marked_vertices`] does not copy reset to its
/// default, the places past the kept ones reset). No second surface is allocated: the copy's
/// memory and time (relay 64 of track C: `mris_extract_main_component`'s peak and speed); an
/// allocation that fails cannot happen here (FreeSurfer's `MRISalloc` would end the program).
pub fn extract_marked_vertices_owned(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mut mris: Mris,
) -> Result<Mris, Fatal> {
    let nv = nverts(&mris);
    let nf = nfaces(&mris);
    let mut vertex_trans = vec![-1i32; nv];
    let mut new_nvertices: i32 = 0;
    for (vno, t) in vertex_trans.iter_mut().enumerate() {
        if mris.vertex(vno).marked == 0 {
            *t = new_nvertices;
            new_nvertices += 1;
        }
    }
    let mut face_trans = vec![-1i32; nf];
    let mut new_nfaces: i32 = 0;
    for (fno, t) in face_trans.iter_mut().enumerate() {
        if !triangle_marked(&mris, fno) {
            *t = new_nfaces;
            new_nfaces += 1;
        }
    }
    // `MRISalloc(nvertices, nfaces)`'s arrays: exactly the counts
    let mut verts = mris.vertices.take().unwrap_or_default();
    let mut topo = mris.vertices_topology.take().unwrap_or_default();
    let mut faces = mris.faces.take().unwrap_or_default();
    let mut cache = mris.faceNormCacheEntries.take().unwrap_or_default();
    let mut deferred = mris.faceNormDeferredEntries.take().unwrap_or_default();
    let mut dist_storage = mris.dist_storage.take().unwrap_or_default();
    let mut dist_orig_storage = mris.dist_orig_storage.take().unwrap_or_default();
    verts.truncate(nv);
    topo.truncate(nv);
    faces.truncate(nf);
    cache.truncate(nf);
    deferred.truncate(nf);
    dist_storage.truncate(nv);
    dist_orig_storage.truncate(nv);
    verts.resize_with(nv, Default::default);
    topo.resize_with(nv, Default::default);
    faces.resize_with(nf, Default::default);
    cache.resize_with(nf, Default::default);
    deferred.resize_with(nf, Default::default);
    dist_storage.resize_with(nv, Default::default);
    dist_orig_storage.resize_with(nv, Default::default);
    cache.fill(Default::default());
    deferred.fill(Default::default());
    dist_storage.fill(None);
    dist_orig_storage.fill(None);
    // the faces first: a kept face's new place is at or before its own
    for fno in 0..nf {
        let j = face_trans[fno];
        if j < 0 {
            continue;
        }
        let src = faces[fno].v;
        let mut f = Face::default();
        for n in 0..VERTICES_PER_FACE {
            f.v[n] = vertex_trans[src[n] as usize];
        }
        faces[j as usize] = f;
    }
    for f in &mut faces[new_nfaces as usize..] {
        *f = Default::default();
    }
    let mut out = Mris {
        vertices: Some(verts),
        vertices_topology: Some(topo),
        faces: Some(faces),
        faceNormCacheEntries: Some(cache),
        faceNormDeferredEntries: Some(deferred),
        dist_storage: Some(dist_storage),
        dist_orig_storage: Some(dist_orig_storage),
        max_vertices: mris.nvertices,
        nvertices: mris.nvertices,
        max_faces: mris.nfaces,
        nfaces: new_nfaces,
        nsize: 1,
        max_nsize: 1,
        useRealRAS: mris.useRealRAS,
        vg: std::mem::take(&mut mris.vg),
        r#type: MRIS_TRIANGULAR_SURFACE,
        status: mris.status,
        origxyz_status: mris.origxyz_status,
        ..Default::default()
    };
    let file = format!("{}/utils/mrisurf_deform.cpp", diag::BUILD_ROOT);
    // each kept vertex and its topology: a new place at or before its own; the topology's lists
    // filtered in their own buffers (their capacity is no part of the surface)
    for vno in 0..nv {
        let j = vertex_trans[vno];
        if j < 0 {
            continue;
        }
        let dst = j as usize;
        let v = std::mem::take(out.vertex_mut(vno));
        let mut vt = std::mem::take(out.topology_mut(vno));
        *out.vertex_mut(dst) = Vertex {
            x: v.x,
            y: v.y,
            z: v.z,
            tx: v.tx,
            ty: v.ty,
            tz: v.tz,
            nx: v.nx,
            ny: v.ny,
            nz: v.nz,
            cx: v.cx,
            cy: v.cy,
            cz: v.cz,
            val: v.val,
            val2: v.val2,
            valbak: v.valbak,
            val2bak: v.val2bak,
            imag_val: v.imag_val,
            curv: v.curv,
            curvbak: v.curvbak,
            stat: v.stat,
            mean: v.mean,
            mean_imag: v.mean_imag,
            std_error: v.std_error,
            H: v.H,
            K: v.K,
            k1: v.k1,
            k2: v.k2,
            border: 0,
            ..Default::default()
        };
        coords::set_original_xyz(g, io, &mut out, j, v.origx, v.origy, v.origz, &file, 2912)?;
        drop(v);
        let num = usize::from(vt.num);
        let mut f = vt.f.take().unwrap_or_default();
        let mut n = vt.n.take().unwrap_or_default();
        let mut kept = 0;
        for k in 0..num {
            let t = face_trans[f[k] as usize];
            if t >= 0 {
                f[kept] = t;
                n[kept] = n[k];
                kept += 1;
            }
        }
        f.truncate(kept);
        n.truncate(kept);
        *out.topology_mut(dst) = VertexTopology {
            num: kept as u8,
            f: Some(f),
            n: Some(n),
            ..Default::default()
        };
        clear_vnum(g, sg, &mut *io.err, &mut out, dst);
        let vnum = usize::try_from(vt.vnum).unwrap_or(0);
        let mut nbrs = vt.v.take().unwrap_or_default();
        let mut kept = 0;
        for k in 0..vnum {
            let t = vertex_trans[nbrs[k] as usize];
            if t >= 0 {
                add_vnum(g, sg, &mut *io.err, &mut out, dst, 1);
                nbrs[kept] = t;
                kept += 1;
            }
        }
        nbrs.truncate(kept);
        {
            let d = out.topology_mut(dst);
            d.nsizeMax = 1;
            d.v = Some(nbrs);
        }
        set_nsize_cur(g, io, &mut out, dst, 1)?;
    }
    for vno in new_nvertices as usize..nv {
        *out.vertex_mut(vno) = Default::default();
        *out.topology_mut(vno) = Default::default();
    }
    out.nvertices = new_nvertices;
    Ok(out)
}

/// One component's counts as `MRISextractMainComponent` prints them.
struct Component {
    /// `ncpt`: the vertices the search gave it.
    ncpt: i32,
    /// The vertices, edges (half the sum of their 1-hop counts) and faces (by their first
    /// vertex) that carry its number, and the sums of their coordinates in `float`.
    nv: i32,
    ne: i32,
    nf: i32,
    c: [f32; 3],
}

/// `cx /= nv` printed with `%f`: with no vertex, `0.0f / 0` (the x86 default NaN, `-nan`).
fn centre(sum: f32, nv: i32) -> String {
    if nv == 0 {
        return "-nan".to_owned();
    }
    fmt_f(f64::from(sum / nv as f32), 0, 6)
}

/// The outcome of [`extract_main_component`].
pub enum Extracted {
    /// `do_not_extract`: the surface itself, each vertex's mark its component's number (as a
    /// `short`).
    Same,
    /// The main component, a new surface ([`extract_marked_vertices`]).
    New(Box<Mris>),
}

/// `MRISextractMainComponent(mris, do_not_extract, verbose, &ncpts)`: the marks cleared, then the
/// connected components numbered from 1 in the order of their first vertex (a vertex joins a
/// component when one of its own 1-hop neighbours is in it); with `verbose`, on standard error
/// `\ncounting number of connected components...`, for each component `\n   <n> voxel in cpt #<k>:
/// X=<v-e+f> [v=<v>,e=<e>,f=<f>] located at (<x>, <y>, <z>)` (the edges half the sum of the 1-hop
/// counts, the faces those whose first vertex is in it, the centre the mean of the coordinates in
/// `float`, `%f`), `\nFor the whole surface: X=.. [v=..,e=..,f=..]`, then `\nOne single component
/// has been found` and `\nnothing to do` (no more than one) or `\n<k> components have been found`
/// and `\nkeeping component #<k> with <n> vertices` (the first of the largest). `ncpts` gets the
/// count. With `do_not_extract` the surface is given back with each vertex's number as its mark;
/// otherwise the marks set to 0 for the main component's vertices and 1 for the others,
/// [`extract_marked_vertices`], the marks cleared.
///
/// FS-1397: FreeSurfer's numbers are `short` marks: from the 32,768th component on the number
/// stored no longer equals the component's, so no vertex joins it (each later vertex a component
/// of its own, `X=0 [v=0,e=0,f=0]` at `(-nan, -nan, -nan)`), the 65,536th's first vertex keeps the
/// mark 0, and the vertices whose stored number wraps onto the main component's are kept with it.
/// By default the numbers are whole (noted when there are more than 32,767 components);
/// `reproduce` FreeSurfer's.
pub fn extract_main_component(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    do_not_extract: bool,
    verbose: bool,
    ncpts: Option<&mut i32>,
) -> Result<Extracted, Fatal> {
    if !mark_main_component(g, io, mris, do_not_extract, verbose, ncpts) {
        return Ok(Extracted::Same);
    }
    let out = extract_marked_vertices(g, sg, io, mris)?;
    clear_marks(mris);
    Ok(Extracted::New(Box::new(out)))
}

/// [`extract_main_component`] (`do_not_extract` 0) of a surface the caller no longer needs: the
/// same messages and the same new surface, made in the input's arrays
/// ([`extract_marked_vertices_owned`]).
pub fn extract_main_component_owned(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mut mris: Mris,
    verbose: bool,
    ncpts: Option<&mut i32>,
) -> Result<Mris, Fatal> {
    mark_main_component(g, io, &mut mris, false, verbose, ncpts);
    extract_marked_vertices_owned(g, sg, io, mris)
}

/// [`extract_main_component`] up to the extraction: the components numbered and printed, `ncpts`
/// set; then, unless `do_not_extract`, each vertex's mark 0 in the main component and 1 elsewhere.
/// Returns whether to extract.
fn mark_main_component(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    do_not_extract: bool,
    verbose: bool,
    ncpts: Option<&mut i32>,
) -> bool {
    clear_marks(mris);
    let nv = nverts(mris);
    let reproduce = g.notices.reproduce();
    if verbose {
        let _ = write!(io.err, "\ncounting number of connected components...");
    }
    // the vertices that name each vertex among their 1-hop neighbours
    let mut start = vec![0usize; nv + 1];
    for vno in 0..nv {
        let vt = mris.topology(vno);
        let vnum = usize::try_from(vt.vnum).unwrap_or(0);
        for &w in &vt.v.as_deref().unwrap_or(&[])[..vnum] {
            start[w as usize + 1] += 1;
        }
    }
    for k in 0..nv {
        start[k + 1] += start[k];
    }
    let mut fill = start.clone();
    let mut by = vec![0u32; start[nv]];
    for vno in 0..nv {
        let vt = mris.topology(vno);
        let vnum = usize::try_from(vt.vnum).unwrap_or(0);
        for &w in &vt.v.as_deref().unwrap_or(&[])[..vnum] {
            let w = w as usize;
            by[fill[w]] = vno as u32;
            fill[w] += 1;
        }
    }
    // each vertex's component (0: none yet); the marks hold it as FreeSurfer's `short`
    let mut label = vec![0i32; nv];
    let mut comps: Vec<Component> = Vec::new();
    let mut queue: Vec<u32> = Vec::new();
    let mut count: i32 = 0;
    for vn0 in 0..nv {
        let taken = if reproduce {
            mris.vertex(vn0).marked != 0
        } else {
            label[vn0] != 0
        };
        if taken {
            continue;
        }
        count += 1;
        let stored = count as i16;
        mris.vertex_mut(vn0).marked = stored;
        label[vn0] = count;
        let mut ncpt = 1;
        // FreeSurfer's sweeps compare the marks with the number: from 32,768 on nothing joins
        if !reproduce || i32::from(stored) == count {
            queue.clear();
            queue.push(vn0 as u32);
            while let Some(s) = queue.pop() {
                for &u in &by[start[s as usize]..start[s as usize + 1]] {
                    let u = u as usize;
                    let free = if reproduce {
                        mris.vertex(u).marked == 0
                    } else {
                        label[u] == 0
                    };
                    if free {
                        mris.vertex_mut(u).marked = stored;
                        label[u] = count;
                        ncpt += 1;
                        queue.push(u as u32);
                    }
                }
            }
        }
        comps.push(Component {
            ncpt,
            nv: 0,
            ne: 0,
            nf: 0,
            c: [0.0; 3],
        });
    }
    if count > 32_767 {
        g.notices.add(
            &FS_1397,
            format!(
                "{count} connected components: FreeSurfer's component numbers past 32,767 do not \
                 fit its marks{}",
                if reproduce {
                    " (reproduced)"
                } else {
                    "; larmorx's are whole"
                }
            ),
        );
    }
    // the counts of each component, its vertices in their order (as FreeSurfer's pass over all
    // the vertices for each component); with `reproduce` only the vertices whose mark equals the
    // number count (none from 32,768 on)
    let counted = |k: i32| !reproduce || k <= 32_767;
    for vno in 0..nv {
        let k = label[vno];
        if !counted(k) {
            continue;
        }
        let v = mris.vertex(vno);
        let c = &mut comps[(k - 1) as usize];
        c.ne += i32::from(mris.topology(vno).vnum);
        c.nv += 1;
        c.c[0] += v.x;
        c.c[1] += v.y;
        c.c[2] += v.z;
    }
    for fno in 0..nfaces(mris) {
        let k = label[mris.face(fno).v[0] as usize];
        if counted(k) {
            comps[(k - 1) as usize].nf += 1;
        }
    }
    let (mut max_c, mut max_nbr) = (0i32, 0i32);
    let (mut tx, mut tv, mut te, mut tf) = (0i32, 0i32, 0i32, 0i32);
    for (i, c) in comps.iter().enumerate() {
        let k = i as i32 + 1;
        if max_nbr < c.ncpt {
            max_c = k;
            max_nbr = c.ncpt;
        }
        let ne = c.ne / 2;
        let nx = c.nv - ne + c.nf;
        tx += nx;
        tv += c.nv;
        te += ne;
        tf += c.nf;
        if verbose {
            let _ = write!(
                io.err,
                "\n   {} voxel in cpt #{k}: X={nx} [v={},e={ne},f={}] located at ({}, {}, {})",
                c.ncpt,
                c.nv,
                c.nf,
                centre(c.c[0], c.nv),
                centre(c.c[1], c.nv),
                centre(c.c[2], c.nv),
            );
        }
    }
    if verbose {
        let _ = write!(
            io.err,
            "\nFor the whole surface: X={tx} [v={tv},e={te},f={tf}]"
        );
    }
    if count <= 1 {
        if verbose {
            let _ = write!(io.err, "\nOne single component has been found");
        }
        if !do_not_extract && verbose {
            let _ = write!(io.err, "\nnothing to do");
        }
    } else {
        if verbose {
            let _ = write!(io.err, "\n{count} components have been found");
        }
        if !do_not_extract && verbose {
            let _ = write!(
                io.err,
                "\nkeeping component #{max_c} with {max_nbr} vertices"
            );
        }
    }
    if let Some(n) = ncpts {
        *n = count;
    }
    if do_not_extract {
        return false;
    }
    for vno in 0..nv {
        let keep = if reproduce {
            i32::from(mris.vertex(vno).marked) == max_c
        } else {
            label[vno] == max_c
        };
        mris.vertex_mut(vno).marked = i16::from(!keep);
    }
    true
}
