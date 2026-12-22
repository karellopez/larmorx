// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fs_topo_unit <surface>` (relay 74 of track D): the port's `mris_topo_fixer` classes run
//! through the sequence of `validation/probes/fs-topo-fixer/topo_unit.cpp` (FreeSurfer's classes
//! built from the tag), printing the same digest lines, so the two outputs compare line by line.
//! `fs_topo_unit --identify <surface> <sphere>` (relay 75): the defects' identification
//! (`MRISidentifyDefects`) after the harness's own steps, every defect and the vertices' state.
//! `fs_topo_unit --cut <surface>` (relay 75): `CutPatch`'s loop cuts on the whole and half surface.
//! `fs_topo_unit --patch <surface> <sphere>` (relay 75): every defect's patch cut and put
//! back (`mris_topology.cpp`'s helpers).

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_defect::topofix;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::formats::MRIS_TRIANGULAR_SURFACE;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, INFLATED_VERTICES, ORIGINAL_VERTICES};
use larmorx_freesurfer_surf::{discrete, metric, mp, mp_slow, positions, readwrite, valcopy, vpos};
use larmorx_freesurfer_topology::mris_topo_fixer::classes::{Loop, random};
use larmorx_freesurfer_topology::mris_topo_fixer::fastloop::FastLoop;
use larmorx_freesurfer_topology::mris_topo_fixer::patchdisk::PatchDisk;
use larmorx_freesurfer_topology::mris_topo_fixer::surface::{Surface, surface_from_mris};
use larmorx_freesurfer_topology::mris_topo_fixer::topology as mt;

struct Fnv(u64);

impl Fnv {
    fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.0 ^= u64::from(x);
            self.0 = self.0.wrapping_mul(0x100_0000_01b3);
        }
    }
    fn d(&mut self, x: f64) {
        self.bytes(&x.to_bits().to_le_bytes());
    }
    fn i(&mut self, x: i32) {
        self.bytes(&x.to_le_bytes());
    }
}

fn u(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// C's `%a` of a double (normal, subnormal, zero; FreeSurfer's lengths are finite).
fn hexf(x: f64) -> String {
    if x == 0.0 {
        return if x.is_sign_negative() {
            "-0x0p+0".into()
        } else {
            "0x0p+0".into()
        };
    }
    let b = x.to_bits();
    let sign = if b >> 63 != 0 { "-" } else { "" };
    let e = ((b >> 52) & 0x7ff) as i64;
    let m = b & ((1u64 << 52) - 1);
    let (lead, exp) = if e == 0 { (0, -1022) } else { (1, e - 1023) };
    let mut hex = format!("{m:013x}");
    while hex.ends_with('0') {
        hex.pop();
    }
    let frac = if hex.is_empty() {
        String::new()
    } else {
        format!(".{hex}")
    };
    format!("{sign}0x{lead}{frac}p{exp:+}")
}

/// `topo_digest(s)` of the harness: the connectivity alone.
fn topo_digest(s: &Surface) -> u64 {
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    h.i(s.nvertices);
    h.i(s.nfaces);
    h.i(s.type_of_surface);
    for v in &s.vertices[..u(s.nvertices)] {
        h.i(v.marked);
        h.i(v.fnum);
        for k in 0..u(v.fnum) {
            h.i(v.f[k]);
            h.i(v.n[k]);
        }
        h.i(v.vnum);
        for k in 0..u(v.vnum) {
            h.i(v.v[k]);
        }
    }
    for f in &s.faces[..u(s.nfaces)] {
        for k in 0..3 {
            h.i(f.v[k]);
            h.i(f.f[k]);
        }
        h.i(f.marked);
    }
    h.0
}

/// `loop_digest(l)` of the harness.
fn loop_digest(l: &Loop) -> u64 {
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    h.i(l.npoints);
    for k in 0..u(l.npoints) {
        h.i(l.points[k]);
    }
    h.0
}

/// `digest(s, edges, curv)` of the harness.
fn digest(s: &Surface, edges: bool, curv: bool) -> u64 {
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    h.i(s.nvertices);
    h.i(s.nfaces);
    h.i(s.type_of_surface);
    for v in &s.vertices[..u(s.nvertices)] {
        h.d(v.x);
        h.d(v.y);
        h.d(v.z);
        h.i(v.marked);
        h.i(v.fnum);
        for k in 0..u(v.fnum) {
            h.i(v.f[k]);
            h.i(v.n[k]);
        }
        h.i(v.vnum);
        for k in 0..u(v.vnum) {
            h.i(v.v[k]);
        }
        if edges && v.marked == 1 {
            for k in 0..u(v.vnum) {
                h.i(v.e[k]);
            }
        }
        if curv {
            h.d(v.curv);
        }
    }
    for f in &s.faces[..u(s.nfaces)] {
        for k in 0..3 {
            h.i(f.v[k]);
            h.i(f.f[k]);
        }
        h.d(f.x);
        h.d(f.y);
        h.d(f.z);
        h.i(f.marked);
    }
    h.0
}

fn list_digest(p: &[i32]) -> u64 {
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    h.i(p.len() as i32);
    for &x in p {
        h.i(x);
    }
    h.0
}

/// `fs_topo_unit --identify <surface> <sphere>`: the sequence of the harness's `identify()`.
fn identify(surf: &str, sphere: &str) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut sg = SurfGlobals::default();
    let env = Environment::of_process();
    let (mut sink, mut err) = (std::io::sink(), std::io::stderr());
    let mut io = Io {
        out: &mut sink,
        err: &mut err,
        env: &env,
    };
    let mut mris = readwrite::read_over_alloc(&mut g, &mut sg, &mut io, None, surf, 1.1)
        .expect("read")
        .expect("a surface");
    positions::save_vertex_positions(&mut g, &mut io, &mut mris, ORIGINAL_VERTICES).expect("save");
    let r = vpos::read_vertex_positions(&mut g, &mut sg, &mut io, None, &mut mris, sphere);
    assert_eq!(r.expect("sphere"), 0, "the sphere's positions");
    metric::center_sphere(&mut g, &mut io, &mut mris).expect("centre");
    positions::save_vertex_positions(&mut g, &mut io, &mut mris, CANONICAL_VERTICES).expect("save");
    let dl = topofix::identify_defects(&mut g, &mut io, None, &mut mris).expect("identify");
    println!("defects {}", dl.ndefects());
    for (i, d) in dl.defects.iter().enumerate() {
        let mut he = Fnv(0xcbf2_9ce4_8422_2325);
        he.i(d.edges.len() as i32);
        for e in &d.edges {
            he.i(e.vno1);
            he.i(e.vno2);
        }
        let mut hs = Fnv(0xcbf2_9ce4_8422_2325);
        for &x in &d.status {
            hs.i(i32::from(x));
        }
        println!(
            "defect {i} number {} v {} {:016x} b {} {:016x} e {} {:016x} s {:016x} c {:08x} {:08x} {:08x} a {:08x} n {:08x} {:08x} {:08x}",
            d.defect_number,
            d.nvertices(),
            list_digest(&d.vertices),
            d.nborder(),
            list_digest(&d.border),
            d.edges.len(),
            he.0,
            hs.0,
            d.cx.to_bits(),
            d.cy.to_bits(),
            d.cz.to_bits(),
            d.area.to_bits(),
            d.nx.to_bits(),
            d.ny.to_bits(),
            d.nz.to_bits()
        );
    }
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    for n in 0..u(mris.nvertices) {
        let v = mris.vertex(n);
        h.d(f64::from(v.x));
        h.d(f64::from(v.y));
        h.d(f64::from(v.z));
        h.i(i32::from(v.marked));
        h.i(i32::from(v.ripflag));
        h.i(v.fixedval);
        h.i(v.undefval);
        h.i(v.old_undefval);
        h.d(f64::from(v.val));
        h.d(f64::from(v.curv));
    }
    println!("vertices {:016x}", h.0);
}

/// `fs_topo_unit --cut <surface>`: the sequence of the harness's `cut()`.
fn cut(surf: &str) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut sg = SurfGlobals::default();
    let env = Environment::of_process();
    let (mut sink, mut err) = (std::io::sink(), std::io::stderr());
    let mut io = Io {
        out: &mut sink,
        err: &mut err,
        env: &env,
    };
    let mris = readwrite::read(&mut g, &mut sg, &mut io, None, surf, true)
        .expect("read")
        .expect("a surface");
    let mut disks: Vec<PatchDisk> = (0..4).map(PatchDisk::new).collect();
    larmorx_freesurfer_core::random::set_random_seed(&mut g, 1234);
    let mut out = std::io::stdout();
    let (mut rout, mut rerr) = (std::io::sink(), std::io::stderr());
    let mut rng = |n: i32| random(&mut g, &env, &mut rout, &mut rerr, n);
    for half in [false, true] {
        let mut s = surface_from_mris(&mris);
        if half {
            s.nfaces /= 2;
            s.init_surface();
        }
        s.get_euler(-1);
        println!(
            "{} euler {} {:016x}",
            if half { "half" } else { "whole" },
            s.euler,
            digest(&s, false, false)
        );
        for k in 0..5 {
            let _ = out.flush();
            let r = if k < 4 {
                s.cut_patch(&mut out, &mut rng, -1, -1, 10, k % 2, &mut disks)
            } else {
                let nf = s.nfaces;
                s.cut_patch(&mut out, &mut rng, -2, nf, 3, 1, &mut disks)
            }
            .expect("cut_patch");
            let _ = out.flush();
            println!(
                "cut {k} {r} euler {} {} {} {:016x}",
                s.euler,
                s.nvertices,
                s.nfaces,
                digest(&s, false, false)
            );
        }
    }
}

/// The harness's `mris_digest`.
fn mris_digest(m: &Mris) -> u64 {
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    h.i(m.nvertices);
    h.i(m.nfaces);
    h.i(m.max_vertices);
    h.i(m.max_faces);
    h.i(m.r#type);
    h.d(f64::from(m.total_area));
    for n in 0..u(m.nvertices) {
        let v = m.vertex(n);
        let t = m.topology(n);
        for x in [
            v.x, v.y, v.z, v.origx, v.origy, v.origz, v.nx, v.ny, v.nz, v.area, v.infx,
        ] {
            h.d(f64::from(x));
        }
        h.i(i32::from(v.marked));
        h.i(i32::from(v.marked2));
        h.i(i32::from(v.ripflag));
        h.i(i32::from(t.vnum));
        h.i(i32::from(t.v2num));
        h.i(i32::from(t.v3num));
        h.i(i32::from(t.vtotal));
        h.i(i32::from(t.num));
        let vl = t.v.as_deref().unwrap_or(&[]);
        for &x in &vl[..usize::try_from(t.vtotal).unwrap_or(0)] {
            h.i(x);
        }
        let (fl, nl) = (t.f.as_deref().unwrap_or(&[]), t.n.as_deref().unwrap_or(&[]));
        for k in 0..usize::from(t.num) {
            h.i(fl[k]);
            h.i(i32::from(nl[k]));
        }
    }
    for n in 0..u(m.nfaces) {
        let f = m.face(n);
        for k in 0..3 {
            h.i(f.v[k]);
            h.d(f64::from(f.angle[k]));
        }
        h.d(f64::from(f.area));
        h.i(f.marked);
        h.i(i32::from(f.ripflag));
    }
    h.0
}

/// `fs_topo_unit --patch <surface> <sphere>`: the sequence of the harness's `patch()`.
fn patch(surf: &str, sphere: &str) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut sg = SurfGlobals::default();
    let env = Environment::of_process();
    let (mut sink, mut err) = (std::io::sink(), std::io::stderr());
    let mut io = Io {
        out: &mut sink,
        err: &mut err,
        env: &env,
    };
    let mut mris = readwrite::read_over_alloc(&mut g, &mut sg, &mut io, None, surf, 1.1)
        .expect("read")
        .expect("a surface");
    positions::save_vertex_positions(&mut g, &mut io, &mut mris, ORIGINAL_VERTICES).expect("save");
    let r = vpos::read_vertex_positions(&mut g, &mut sg, &mut io, None, &mut mris, sphere);
    assert_eq!(r.expect("sphere"), 0, "the sphere's positions");
    metric::center_sphere(&mut g, &mut io, &mut mris).expect("centre");
    positions::save_vertex_positions(&mut g, &mut io, &mut mris, CANONICAL_VERTICES).expect("save");
    let dl = topofix::identify_defects(&mut g, &mut io, None, &mut mris).expect("identify");
    positions::restore_vertex_positions(&mut g, &mut io, &mut mris, ORIGINAL_VERTICES)
        .expect("restore");
    positions::save_vertex_positions(&mut g, &mut io, &mut mris, CANONICAL_VERTICES).expect("save");
    let mark = |m: &mut Mris, i: usize| {
        for n in 0..u(m.nvertices) {
            m.vertex_mut(n).marked2 = 0;
        }
        for (k, d) in dl.defects.iter().enumerate() {
            if i != usize::MAX && k != i {
                continue;
            }
            for &v in d.vertices.iter().chain(&d.border) {
                m.vertex_mut(v as usize).marked2 = (k + 1) as i16;
            }
        }
    };
    mark(&mut mris, usize::MAX);
    let mut mc = mt::duplicate_over(&mut g, &mut sg, &mut io, &mris).expect("duplicate");
    mc.r#type = MRIS_TRIANGULAR_SURFACE;
    drop(mris);
    positions::save_vertex_positions(&mut g, &mut io, &mut mc, ORIGINAL_VERTICES).expect("save");
    mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut mc).expect("metric");
    let mut disks: Vec<PatchDisk> = (0..4).map(PatchDisk::new).collect();
    larmorx_freesurfer_core::random::set_random_seed(&mut g, 1234);
    let mut out = std::io::stdout();
    println!("corrected {} {:016x}", dl.ndefects(), mris_digest(&mc));
    for i in 0..dl.ndefects() {
        mark(&mut mc, i);
        let num = (i + 1) as i32;
        let euler = mt::get_euler(&mut mc, num);
        let _ = out.flush();
        let mrip = mt::extract_mrip(&mut g, &mut sg, &mut io, &mut mc, num).expect("extract");
        let Some(mut mrip) = mrip else {
            println!("defect {num} euler {euler} none");
            continue;
        };
        println!(
            "defect {num} euler {euler} patch {} {} {:016x}",
            mrip.n_vertices,
            mrip.n_faces,
            mris_digest(&mrip.mris)
        );
        valcopy::clear_face_marks(&mut mc);
        discrete::clear_marks(&mut mc);
        mp_slow::compute_triangle_properties(&mut g, &sg, &mut io, &mut mc);
        let nloops = (1 - mt::get_euler(&mut mrip.mris, -1)) / 2;
        for l in 0..nloops {
            let mut s = surface_from_mris(&mrip.mris);
            s.get_euler(-1);
            let _ = out.flush();
            let nf = mrip.mris.nfaces;
            let (mut rout, mut rerr) = (std::io::sink(), std::io::stderr());
            let mut rng = |n: i32| random(&mut g, &env, &mut rout, &mut rerr, n);
            let r = s
                .cut_patch(
                    &mut out,
                    &mut rng,
                    if l == 0 { -2 } else { -1 },
                    nf,
                    10,
                    1,
                    &mut disks,
                )
                .expect("cut_patch");
            let _ = out.flush();
            println!("  cut {l} {r} euler {}", s.euler);
            if r < 0 {
                break;
            }
            let mut w = mt::surface_to_mris(&mut g, &mut sg, &mut io, &s).expect("to mris");
            mt::copy_header(&mut g, &mut io, &mrip.mris, &mut w).expect("header");
            positions::save_vertex_positions(&mut g, &mut io, &mut w, INFLATED_VERTICES)
                .expect("save");
            println!(
                "  work euler {} {:016x}",
                mt::get_euler(&mut w, -1),
                mris_digest(&w)
            );
            mrip.mris = mt::duplicate_over(&mut g, &mut sg, &mut io, &w).expect("duplicate");
        }
        mt::add_mrip(&mut g, &mut sg, &mut io, &mut mc, &mut mrip).expect("add");
        println!(
            "added {num} euler {} {:016x}",
            mt::get_euler(&mut mc, -1),
            mris_digest(&mc)
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "--patch" {
        patch(&args[2], &args[3]);
        return;
    }
    if args.len() == 4 && args[1] == "--identify" {
        identify(&args[2], &args[3]);
        return;
    }
    if args.len() == 3 && args[1] == "--cut" {
        cut(&args[2]);
        return;
    }
    assert_eq!(args.len(), 2, "usage: fs_topo_unit <surface>");
    for k in 0..5 {
        let mut pd = PatchDisk::new(k);
        pd.init();
        println!(
            "disk {k} {:016x} ring {} {:016x}",
            topo_digest(&pd.disk),
            pd.ring.npoints,
            loop_digest(&pd.ring)
        );
    }
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut sg = SurfGlobals::default();
    let env = Environment::of_process();
    let (mut sink, mut err) = (std::io::sink(), std::io::stderr());
    let mut io = Io {
        out: &mut sink,
        err: &mut err,
        env: &env,
    };
    let mris = readwrite::read(&mut g, &mut sg, &mut io, None, &args[1], true)
        .expect("read")
        .expect("a surface");
    let mut s = surface_from_mris(&mris);
    let mut out = std::io::stdout();
    let (e0, nv, ne, nf) = s.euler_counts(-1);
    println!(
        "init {:016x} euler {e0} {nv} {ne} {nf}",
        digest(&s, false, false)
    );
    let _ = out.flush();
    let valid = s.is_surface_valid(&mut out, true);
    let _ = out.flush();
    println!(
        "valid {} {:016x}",
        i32::from(valid),
        digest(&s, false, false)
    );
    for n in 0..u(s.nvertices) {
        s.vertices[n].marked = i32::from(n % 7 == 0);
    }
    s.expand_marks(2, 1);
    let (e1, nv, ne, nf) = s.euler_counts(1);
    println!(
        "marks {:016x} euler {e1} {nv} {ne} {nf}",
        digest(&s, true, true)
    );
    let nfs = s.nfaces.min(5000);
    let list: Vec<i32> = (0..nfs)
        .map(|i| ((i64::from(i) * 7919) % i64::from(s.nfaces)) as i32)
        .collect();
    let e2 = s.euler_of_faces(&list);
    println!("faces {:016x} euler {e2}", digest(&s, true, false));
    s.smooth_marked(3, 1);
    println!("smoothmarked {:016x}", digest(&s, false, false));
    let tab: Vec<i32> = (0..s.nvertices.min(3000)).step_by(3).collect();
    s.smooth_list(2, &tab);
    println!("smoothlist {:016x}", digest(&s, false, false));
    s.smooth(1);
    s.center();
    s.scale(100.0);
    println!("smooth {:016x}", digest(&s, false, false));
    let mut c = s.clone_surface();
    println!(
        "clone {:016x} {} {}",
        digest(&c, false, false),
        c.maxvertices,
        c.maxfaces
    );
    c.expand(10, 20);
    println!(
        "expand {:016x} {} {}",
        digest(&c, false, false),
        c.maxvertices,
        c.maxfaces
    );
    for n in 0..u(s.nvertices) {
        s.vertices[n].marked = 1 + (n % 3) as i32;
    }
    let _ = out.flush();
    s.print_defect_info(&mut out, -1);
    let _ = out.flush();
    s.nfaces /= 2;
    s.init_surface();
    let (e3, nv, ne, nf) = s.euler_counts(-1);
    println!(
        "half {:016x} euler {e3} {nv} {ne} {nf}",
        digest(&s, false, false)
    );
    let _ = out.flush();
    let hvalid = s.is_surface_valid(&mut out, true);
    let _ = out.flush();
    println!(
        "halfvalid {} {:016x}",
        i32::from(hvalid),
        digest(&s, false, false)
    );
    // the loop finder on a fresh surface, every face in the defect
    let mut t = surface_from_mris(&mris);
    let nfaces = t.nfaces;
    let mut fl = FastLoop::new(&mut t);
    let all: Vec<i32> = (0..nfaces).collect();
    fl.set_defect_list(&all);
    let mut rerr = std::io::stderr();
    let mut rout = std::io::sink();
    let mut rng = |n: i32| random(&mut g, &env, &mut rout, &mut rerr, n);
    for seed in [0, nfaces / 3, nfaces / 2] {
        let _ = out.flush();
        let l = fl.find_loop(&mut out, &mut rng, seed).expect("find_loop");
        let _ = out.flush();
        match l {
            None => println!("loop {seed} none"),
            Some([l0, l1]) => {
                let len0 = fl.surface.loop_length(&l0);
                let ok0 = i32::from(fl.surface.loop_valid(&l0));
                println!(
                    "loop {seed} {} {:016x} {} {:016x} {} {ok0}",
                    l0.npoints,
                    loop_digest(&l0),
                    l1.npoints,
                    loop_digest(&l1),
                    hexf(len0)
                );
            }
        }
    }
    drop(rng);
    larmorx_freesurfer_core::random::set_random_seed(&mut g, 1234);
    let mut rng = |n: i32| random(&mut g, &env, &mut rout, &mut rerr, n);
    let mut m = Loop::default();
    let _ = out.flush();
    fl.find_minimal_loop(&mut out, &mut rng, &mut m, -1, 3)
        .expect("find_minimal_loop");
    let _ = out.flush();
    println!("minimal {} {:016x}", m.npoints, loop_digest(&m));
}
