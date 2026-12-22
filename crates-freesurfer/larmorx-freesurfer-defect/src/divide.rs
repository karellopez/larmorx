// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The division of long edges `mris_fix_topology` makes after the correction without `-ga` or
//! `-noadd` (`MRISdivideLongEdges`, `utils/mrisurf_defect.cpp` 125-165; `mrisDivideEdge` 30-67),
//! with the topology's edits it needs (`utils/mrisurf_topology.cpp`: `mrisDivideEdgeTopologically`
//! 2260-2418, `mrisDivideFace` 2421-2520, `mrisInitializeNeighborhood` 1492-1596; fs.surf leaves
//! these three to this crate).

use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{self, BUILD_ROOT, DIAG_SHOW, diag_break};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::alloc;
use larmorx_freesurfer_surf::coords::{Io, set_original_xyz};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::topology::{add_vnum, clear_vnum, mod_vnum, vnum_add};

/// `MAX_VERTEX_NEIGHBORS` and `MAX_FACES` of `mrisurf_topology.cpp` (the division's limits).
const MAX_VERTEX_NEIGHBORS: i32 = 50;
const MAX_FACES: i32 = 50;
/// `MAX_NEIGHBORS` (`include/mrisurf_aaa.h`).
const MAX_NEIGHBORS: usize = 1024;

fn topology_cpp() -> String {
    format!("{BUILD_ROOT}/utils/mrisurf_topology.cpp")
}

fn defect_cpp() -> String {
    format!("{BUILD_ROOT}/utils/mrisurf_defect.cpp")
}

fn assert_at(g: &mut Globals, io: &mut Io, line: i32, tst: &str) -> Fatal {
    diag::assert_failed(g, io.out, io.err, &topology_cpp(), line, tst)
}

fn v_list(mris: &Mris, vno: usize) -> &[i32] {
    mris.topology(vno).v.as_deref().unwrap_or(&[])
}

/// `MRISdivideLongEdges(mris, thresh)`: every vertex not ripped, the vertices added on the way
/// included, in turn: each of its neighbours in turn farther than `thresh` (the distance in
/// `float`: the squared differences summed and its square root, `sqrtss`) has the edge to it
/// divided ([`divide_edge`]; the neighbour's place then holds the new vertex). With `DIAG_SHOW`
/// and vertices added `<thresh %2.2f> mm: <n> vertices added: # of vertices=<n>, # of
/// faces=<n>.` on standard output. Returns the number of vertices added.
pub fn divide_long_edges(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    thresh: f64,
) -> Result<i32, Fatal> {
    let mut nadded = 0i32;
    let mut vno = 0usize;
    while (vno as i32) < mris.nvertices {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            vno += 1;
            continue;
        }
        if vno as i32 == g.gdiag_no {
            diag_break();
        }
        let (x, y, z) = (v.x, v.y, v.z);
        let mut n = 0usize;
        while n < usize::try_from(mris.topology(vno).vnum).unwrap_or(0) {
            let vn_no = v_list(mris, vno)[n];
            let vn = mris.vertex(vn_no as usize);
            let (dx, dy, dz) = (vn.x - x, vn.y - y, vn.z - z);
            let dist = f64::from((dx * dx + dy * dy + dz * dz).sqrt());
            if dist > thresh {
                divide_edge(g, sg, io, mris, vno as i32, vn_no)?;
                nadded += 1;
            }
            n += 1;
        }
        vno += 1;
    }
    if g.gdiag & DIAG_SHOW != 0 && nadded > 0 {
        let _ = writeln!(
            io.out,
            "{} mm: {nadded} vertices added: # of vertices={}, # of faces={}.",
            fmt_f(thresh, 2, 2),
            mris.nvertices,
            mris.nfaces
        );
    }
    Ok(nadded)
}

/// `mrisDivideEdge(mris, vno1, vno2)`: the edge divided in the topology
/// ([`divide_edge_topologically`]), then the new vertex placed half way in every position set
/// (current, temporary, inflated, pial, canonical, `od`), its `val` the mean, its original
/// position the mean of the two (`MRISsetOriginalXYZ`). Every other field of the new vertex keeps
/// what the surface's allocation gave it.
pub fn divide_edge(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    vno1: i32,
    vno2: i32,
) -> Result<(), Fatal> {
    let vnew_no = divide_edge_topologically(g, sg, io, mris, vno1, vno2)?;
    let v1 = mris.vertex(vno1 as usize).clone();
    let v2 = mris.vertex(vno2 as usize).clone();
    let h = |a: f32, b: f32| (a + b) / 2.0;
    let vnew = mris.vertex_mut(vnew_no as usize);
    vnew.x = h(v1.x, v2.x);
    vnew.y = h(v1.y, v2.y);
    vnew.z = h(v1.z, v2.z);
    vnew.tx = h(v1.tx, v2.tx);
    vnew.ty = h(v1.ty, v2.ty);
    vnew.tz = h(v1.tz, v2.tz);
    vnew.infx = h(v1.infx, v2.infx);
    vnew.infy = h(v1.infy, v2.infy);
    vnew.infz = h(v1.infz, v2.infz);
    vnew.pialx = h(v1.pialx, v2.pialx);
    vnew.pialy = h(v1.pialy, v2.pialy);
    vnew.pialz = h(v1.pialz, v2.pialz);
    vnew.cx = h(v1.cx, v2.cx);
    vnew.cy = h(v1.cy, v2.cy);
    vnew.cz = h(v1.cz, v2.cz);
    vnew.odx = h(v1.odx, v2.odx);
    vnew.ody = h(v1.ody, v2.ody);
    vnew.odz = h(v1.odz, v2.odz);
    vnew.val = h(v1.val, v2.val);
    set_original_xyz(
        g,
        io,
        mris,
        vnew_no,
        h(v1.origx, v2.origx),
        h(v1.origy, v2.origy),
        h(v1.origz, v2.origz),
        &defect_cpp(),
        67,
    )
}

/// `mrisDivideEdgeTopologically(mris, vno1, vno2)`: with `DIAG_SHOW` and verbose `dividing edge
/// <vno1> --> <vno2>` (standard output; with the diagnostic vertex one of the two or the new one
/// `dividing edge <vno1> --> <vno2>, adding vertex number <n>`). Fails `cheapAssert` (line 2277)
/// when a vertex is ripped or the surface has no room for a vertex and two faces, and (line 2285)
/// when either vertex has 50 neighbours or faces. One vertex appended (`MRISgrowNVertices`); each
/// face of `vno1` holding `vno2`, in `vno1`'s face order, divided in two ([`divide_face`], the new
/// faces appended in that order); the new vertex's faces those faces and then the new ones, each
/// with its place; in `vno1`'s neighbours `vno2` replaced by the new vertex and in `vno2`'s
/// `vno1`; the new vertex's neighbours the corners before and after it in each of its faces in
/// turn, each once; `empty vertex (<vno1> <-- <new> --> <vno2>!` on standard error when one of
/// the three has no neighbour; its neighbourhood set up ([`initialize_neighborhood`]). Returns
/// the new vertex.
pub fn divide_edge_topologically(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    vno1: i32,
    vno2: i32,
) -> Result<i32, Fatal> {
    if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        let _ = writeln!(io.out, "dividing edge {vno1} --> {vno2}");
    }
    if vno1 == g.gdiag_no || vno2 == g.gdiag_no || mris.nvertices == g.gdiag_no {
        let _ = writeln!(
            io.out,
            "dividing edge {vno1} --> {vno2}, adding vertex number {}",
            mris.nvertices
        );
        diag_break();
    }
    let (u1, u2) = (vno1 as usize, vno2 as usize);
    if mris.nfaces >= mris.max_faces - 1 {
        diag_break();
    }
    if mris.vertex(u1).ripflag != 0
        || mris.vertex(u2).ripflag != 0
        || mris.nvertices >= mris.max_vertices
        || mris.nfaces >= mris.max_faces - 1
    {
        return Err(assert_at(
            g,
            io,
            2277,
            "!(v1->ripflag || v2->ripflag || mris->nvertices >= mris->max_vertices || mris->nfaces >= (mris->max_faces - 1))",
        ));
    }
    {
        let (t1, t2) = (mris.topology(u1), mris.topology(u2));
        if i32::from(t1.vnum) >= MAX_VERTEX_NEIGHBORS
            || i32::from(t2.vnum) >= MAX_VERTEX_NEIGHBORS
            || i32::from(t1.num) >= MAX_FACES
            || i32::from(t2.num) >= MAX_FACES
        {
            return Err(assert_at(
                g,
                io,
                2285,
                "!( v1t->vnum >= MAX_VERTEX_NEIGHBORS || v2t->vnum >= MAX_VERTEX_NEIGHBORS || v1t->num >= MAX_FACES || v2t->num >= MAX_FACES )",
            ));
        }
    }
    let vnew_no = mris.nvertices;
    let unew = vnew_no as usize;
    alloc::grow_nvertices(g, io.out, io.err, mris, vnew_no + 1)?;
    mod_vnum(g, sg, io.err, mris, unew, 2, true);
    // the faces both vertices are part of
    let mut flist: Vec<i32> = Vec::new();
    let num1 = usize::from(mris.topology(u1).num);
    for n in 0..num1 {
        let fno = mris.topology(u1).f.as_deref().unwrap_or(&[])[n];
        for m in 0..3 {
            if mris.face(fno as usize).v[m] == vno2 {
                if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
                    let _ = writeln!(io.out, " face {fno} shared.");
                }
                flist.push(fno);
                let t = mris.topology_mut(unew);
                t.num = t.num.wrapping_add(1);
                if t.num == 100 {
                    log::error_exit(g, io.err, ERROR_BADPARM, "Too many faces to divide edge")?;
                }
                add_vnum(g, sg, io.err, mris, unew, 1);
                let t = mris.topology_mut(unew);
                t.vtotal = t.vnum;
            }
        }
    }
    let shared = usize::from(mris.topology(unew).num);
    if shared >= 50 {
        log::error_exit(g, io.err, ERROR_BADPARM, "Too many faces to divide edge")?;
    }
    let nfaces0 = mris.nfaces;
    for n in 0..shared {
        flist.push(nfaces0 + n as i32);
    }
    {
        let t = mris.topology_mut(unew);
        let num = shared * 2;
        t.num = num as u8;
        t.f = Some(ThinList::from_elem(0, num));
        t.n = Some(ThinList::from_elem(0, num));
        let vnum = usize::try_from(t.vnum).unwrap_or(0);
        t.v = Some(ThinList::from_elem(0, vnum));
        t.num = 0;
    }
    clear_vnum(g, sg, io.err, mris, unew);
    // every face both vertices are part of divided in two
    for n in 0..num1 {
        let fno = mris.topology(u1).f.as_deref().unwrap_or(&[])[n];
        for m in 0..3 {
            if mris.face(fno as usize).v[m] == vno2 {
                if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
                    let _ = writeln!(io.out, "dividing face {fno} along edge {vno1}-->{vno2}.");
                }
                if vno2 == g.gdiag_no {
                    diag_break();
                }
                divide_face(g, sg, io, mris, fno, vno1, vno2, vnew_no)?;
            }
        }
    }
    // the new vertex's faces and its places in them
    let num = usize::from(mris.topology(unew).num);
    for (k, &fno) in flist.iter().enumerate().take(num) {
        let fv = mris.face(fno as usize).v;
        let t = mris.topology_mut(unew);
        t.f.as_mut().expect("VERTEX_TOPOLOGY::f is NULL")[k] = fno;
        for (c, &vv) in fv.iter().enumerate() {
            if vv == vnew_no {
                t.n.as_mut().expect("VERTEX_TOPOLOGY::n is NULL")[k] = c as u8;
            }
        }
    }
    // vno2 replaced by the new vertex among vno1's neighbours, and the other way round
    for (a, b) in [(u1, vno2), (u2, vno1)] {
        let t = mris.topology_mut(a);
        let vnum = usize::try_from(t.vnum).unwrap_or(0);
        if let Some(v) = t.v.as_mut()
            && let Some(i) = (0..vnum).find(|&i| v[i] == b)
        {
            v[i] = vnew_no;
        }
    }
    // the new vertex's neighbours from its faces, each once
    for k in 0..num {
        let t = mris.topology(unew);
        let fno = t.f.as_deref().unwrap_or(&[])[k];
        let place = t.n.as_deref().unwrap_or(&[])[k] as usize;
        let fv = mris.face(fno as usize).v;
        let n1 = if place == 0 { 2 } else { place - 1 };
        let n2 = if place == 2 { 0 } else { place + 1 };
        let (mut a, mut b) = (fv[n1], fv[n2]);
        let vnum = usize::try_from(t.vnum).unwrap_or(0);
        for &x in &v_list(mris, unew)[..vnum] {
            if x == a {
                a = -1;
            }
            if x == b {
                b = -1;
            }
        }
        for w in [a, b] {
            if w >= 0 {
                let i = vnum_add(g, sg, io.err, mris, unew, 1);
                mris.topology_mut(unew)
                    .v
                    .as_mut()
                    .expect("VERTEX_TOPOLOGY::v is NULL")[i as usize] = w;
            }
        }
        let t = mris.topology_mut(unew);
        t.vtotal = t.vnum;
    }
    if mris.topology(unew).vnum == 0 || mris.topology(u1).vnum == 0 || mris.topology(u2).vnum == 0 {
        let _ = writeln!(io.err, "empty vertex ({vno1} <-- {vnew_no} --> {vno2}!");
        diag_break();
    }
    initialize_neighborhood(g, io, mris, vnew_no)?;
    Ok(vnew_no)
}

/// `mrisDivideFace(mris, fno, vno1, vno2, vnew_no)`: fails `cheapAssert` (line 2432) when the
/// surface has no room for a face. A face appended (`MRISgrowNFaces`) with the corners of `fno`;
/// in `fno` `vno2` becomes the new vertex, in the new face `vno1` does (each recorded in the new
/// vertex's faces with its place); `vno2`'s face `fno` becomes the new face; the third corner
/// gets the new vertex appended to its neighbours (those beyond its 1-hop ring dropped) and the
/// new face to its faces with its place there (`could not find v3 (<vno>) in new face <fno>!` on
/// standard error when it is not a corner); with `DIAG_SHOW` and verbose both faces' corners on
/// standard output (`face <fno>: (<a>, <b>, <c>)`); the third corner's neighbourhood set up again
/// ([`initialize_neighborhood`]).
#[allow(clippy::too_many_arguments)]
pub fn divide_face(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    fno: i32,
    vno1: i32,
    vno2: i32,
    vnew_no: i32,
) -> Result<(), Fatal> {
    if vno1 == g.gdiag_no || vno2 == g.gdiag_no || vnew_no == g.gdiag_no {
        diag_break();
    }
    if mris.nfaces >= mris.max_faces {
        return Err(assert_at(g, io, 2432, "mris->nfaces < mris->max_faces"));
    }
    let fnew_no = mris.nfaces;
    alloc::grow_nfaces(g, io.out, io.err, mris, fnew_no + 1)?;
    let (uf, unf, unew) = (fno as usize, fnew_no as usize, vnew_no as usize);
    let orig = mris.face(uf).v;
    mris.face_mut(unf).v = orig;
    let mut vno3 = -1;
    let push = |mris: &mut Mris, f: i32, place: usize| {
        let t = mris.topology_mut(unew);
        let k = usize::from(t.num);
        t.f.as_mut().expect("VERTEX_TOPOLOGY::f is NULL")[k] = f;
        t.n.as_mut().expect("VERTEX_TOPOLOGY::n is NULL")[k] = place as u8;
        t.num += 1;
    };
    for n in 0..3 {
        let c = mris.face(uf).v[n];
        if c == vno2 {
            mris.face_mut(uf).v[n] = vnew_no;
            push(mris, fno, n);
        } else if c != vno1 {
            vno3 = c;
        }
    }
    if vno1 == g.gdiag_no || vno2 == g.gdiag_no || vno3 == g.gdiag_no {
        diag_break();
    }
    for n in 0..3 {
        if mris.face(unf).v[n] == vno1 {
            mris.face_mut(unf).v[n] = vnew_no;
            push(mris, fnew_no, n);
        }
    }
    {
        let t = mris.topology_mut(vno2 as usize);
        let num = usize::from(t.num);
        if let Some(f) = t.f.as_mut() {
            for x in f[..num].iter_mut() {
                if *x == fno {
                    *x = fnew_no;
                }
            }
        }
    }
    let u3 = vno3 as usize;
    {
        let t = mris.topology_mut(u3);
        let (num, vnum) = (usize::from(t.num), usize::try_from(t.vnum).unwrap_or(0));
        let mut f = ThinList::from_elem(0i32, num + 1);
        let mut nn = ThinList::from_elem(0u8, num + 1);
        let mut v = ThinList::from_elem(0i32, vnum + 1);
        f[..num].copy_from_slice(&t.f.as_deref().unwrap_or(&[])[..num]);
        nn[..num].copy_from_slice(&t.n.as_deref().unwrap_or(&[])[..num]);
        v[..vnum].copy_from_slice(&t.v.as_deref().unwrap_or(&[])[..vnum]);
        t.f = Some(f);
        t.n = Some(nn);
        t.v = Some(v);
    }
    let i = vnum_add(g, sg, io.err, mris, u3, 1);
    let fv2 = mris.face(unf).v;
    let t = mris.topology_mut(u3);
    t.v.as_mut().expect("VERTEX_TOPOLOGY::v is NULL")[i as usize] = vnew_no;
    t.vtotal = t.vnum;
    let num = usize::from(t.num);
    t.f.as_mut().expect("VERTEX_TOPOLOGY::f is NULL")[num] = fnew_no;
    match fv2.iter().position(|&x| x == vno3) {
        Some(n) => t.n.as_mut().expect("VERTEX_TOPOLOGY::n is NULL")[num] = n as u8,
        None => {
            let _ = writeln!(io.err, "could not find v3 ({vno3}) in new face {fnew_no}!");
        }
    }
    t.num += 1;
    if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        for f in [uf, unf] {
            let c = mris.face(f).v;
            let _ = writeln!(io.out, "face {f}: ({}, {}, {})", c[0], c[1], c[2]);
        }
    }
    initialize_neighborhood(g, io, mris, vno3)?;
    Ok(())
}

/// `mrisInitializeNeighborhood(mris, vno)`: the vertex's neighbourhood size 1 and its neighbours
/// in use its 1-hop ring; nothing more for a ripped vertex or one with no neighbour
/// (`ERROR_BADPARM`). Fails `cheapAssert` with 1,024 neighbours or more (line 1510) or a surface
/// neighbourhood size below 1 (line 1519). For each size from 2 to the surface's the next ring
/// (each not ripped neighbour's not ripped and not yet seen neighbours, in order, up to 1,024 in
/// all: `vertex <vno> has too many neighbors!` on standard output when reached) appended and its
/// count kept as `v2num` or `v3num` (a size above 3 fails `cheapAssert`, line 1559). The
/// neighbour list then holds exactly those; the marks of the vertex and of every neighbour listed
/// end at 0; `warning: vertex <vno> has duplicate neighbors <i> and <n>!` (standard output) for a
/// neighbour listed twice; for the diagnostic vertex with `DIAG_SHOW` and verbose its counts and
/// list.
pub fn initialize_neighborhood(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    vno: i32,
) -> Result<i32, Fatal> {
    let u = vno as usize;
    if vno == g.gdiag_no {
        diag_break();
    }
    {
        let t = mris.topology_mut(u);
        t.nsizeCur = 1;
        t.nsizeMax = 1;
        t.vtotal = t.vnum;
    }
    if mris.vertex(u).ripflag != 0 || mris.topology(u).vnum == 0 {
        return Ok(ERROR_BADPARM);
    }
    let vnum0 = usize::try_from(mris.topology(u).vnum).unwrap_or(0);
    if vnum0 >= MAX_NEIGHBORS {
        return Err(assert_at(g, io, 1510, "vt->vnum < MAX_NEIGHBORS"));
    }
    let mut vtmp: Vec<i32> = v_list(mris, u)[..vnum0].to_vec();
    mris.vertex_mut(u).marked = 1;
    let mut neighbors = vnum0;
    if mris.nsize <= 0 {
        return Err(assert_at(g, io, 1519, "mris->nsize > 0"));
    }
    let mut nsize = 2i32;
    while nsize <= i32::from(mris.nsize) {
        let vnum = neighbors;
        for &x in &vtmp[..neighbors] {
            mris.vertex_mut(x as usize).marked = 1;
        }
        let mut i = 0usize;
        while neighbors < MAX_NEIGHBORS && i < vnum {
            let n = vtmp[i] as usize;
            i += 1;
            if mris.vertex(n).ripflag != 0 {
                continue;
            }
            let nv = usize::try_from(mris.topology(n).vnum).unwrap_or(0);
            for j in 0..nv {
                let w = v_list(mris, n)[j];
                let vw = mris.vertex(w as usize);
                if vw.ripflag != 0 || vw.marked != 0 {
                    continue;
                }
                vtmp.push(w);
                mris.vertex_mut(w as usize).marked = 1;
                neighbors += 1;
                if neighbors >= MAX_NEIGHBORS {
                    let _ = writeln!(io.out, "vertex {vno} has too many neighbors!");
                    break;
                }
            }
        }
        let t = mris.topology_mut(u);
        match nsize {
            2 => t.v2num = neighbors as i16,
            3 => t.v3num = neighbors as i16,
            _ => return Err(assert_at(g, io, 1559, "false")),
        }
        t.nsizeMax = nsize as u8;
        t.nsizeCur = nsize as u8;
        t.vtotal = neighbors as i16;
        nsize += 1;
    }
    mris.topology_mut(u).v = Some(ThinList::from_slice(&vtmp[..neighbors]));
    mris.vertex_mut(u).marked = 0;
    for &x in &vtmp[..neighbors] {
        mris.vertex_mut(x as usize).marked = 0;
    }
    for n in 0..neighbors {
        for i in 0..neighbors {
            if i != n && vtmp[i] == vtmp[n] {
                let _ = writeln!(
                    io.out,
                    "warning: vertex {vno} has duplicate neighbors {i} and {n}!"
                );
            }
        }
    }
    if vno == g.gdiag_no && g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        let t = mris.topology(u);
        let _ = writeln!(
            io.out,
            "v {vno}: vnum={}, v2num={}, vtotal={}",
            t.vnum, t.v2num, t.vtotal
        );
        for (n, x) in vtmp[..neighbors].iter().enumerate() {
            let _ = writeln!(io.out, "v[{n}] = {x}");
        }
    }
    Ok(log::NO_ERROR)
}
