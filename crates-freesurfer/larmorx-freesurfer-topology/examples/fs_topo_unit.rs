// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fs_topo_unit <surface>` (relay 74 of track D): the port's `mris_topo_fixer` classes run
//! through the sequence of `validation/probes/fs-topo-fixer/topo_unit.cpp` (FreeSurfer's classes
//! built from the tag), printing the same digest lines, so the two outputs compare line by line.

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_topology::mris_topo_fixer::surface::{Surface, surface_from_mris};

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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert_eq!(args.len(), 2, "usage: fs_topo_unit <surface>");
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
}
