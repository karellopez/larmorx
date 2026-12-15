// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The time each part of `MRISread` takes on a recorded surface (relay 60 of track A, the
//! surface reads' speed; `validation/probes/fs-surfio/README.md`):
//!
//!     fs_read_timing <surface> [rounds] [threads]
//!
//! prints the median seconds over the rounds (default 5) of: the triangle file's read
//! (`mrisReadTriangleFile`); `MRISreadOverAlloc` whole; `MRISread` whole (so the 3-hop
//! neighbourhoods with their distances are the difference); and, on the read surface, the metric
//! properties (`MRIScomputeMetricProperties`), the normals (`MRIScomputeNormals`) and the vertex
//! distances (`mrisComputeVertexDistances`, at the read surface's 3 hops) once more each. Also an
//! FNV-1a of the read surface's positions, normals, areas and distances, to check that a change
//! keeps the answers.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{metric, mp, mp_slow, readwrite, trifile};

fn median(mut t: Vec<f64>) -> f64 {
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

fn fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x100_0000_01b3);
    }
}

fn digest(m: &Mris) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for vno in 0..usize::try_from(m.nvertices).unwrap_or(0) {
        let v = m.vertex(vno);
        for x in [v.x, v.y, v.z, v.nx, v.ny, v.nz, v.area, v.origarea] {
            fnv(&mut h, &x.to_bits().to_le_bytes());
        }
        let t = m.topology(vno);
        for x in [t.vnum, t.v2num, t.v3num, t.vtotal] {
            fnv(&mut h, &x.to_le_bytes());
        }
        for &x in t.v.as_deref().unwrap_or(&[]) {
            fnv(&mut h, &x.to_le_bytes());
        }
        for &x in v.dist.as_deref().unwrap_or(&[]) {
            fnv(&mut h, &x.to_bits().to_le_bytes());
        }
    }
    fnv(&mut h, &m.total_area.to_bits().to_le_bytes());
    h
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        (2..=4).contains(&args.len()),
        "usage: fs_read_timing <surface> [rounds] [threads]"
    );
    let rounds: usize = args.get(2).map_or(5, |r| r.parse().expect("rounds"));
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    // relay 64 of track D: the loops FreeSurfer runs on OpenMP's threads (the normals) on these
    g.threads = args.get(3).map_or(1, |t| t.parse().expect("threads"));
    let mut sg = SurfGlobals::default();
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let (mut out, mut err) = (std::io::sink(), std::io::stderr());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let name = args[1].as_str();
    println!(
        "sizes: Vertex {} B, VertexTopology {} B, Face {} B",
        std::mem::size_of::<larmorx_freesurfer_surf::mris::Vertex>(),
        std::mem::size_of::<larmorx_freesurfer_surf::mris::VertexTopology>(),
        std::mem::size_of::<larmorx_freesurfer_surf::mris::Face>()
    );
    let time = |what: &str, f: &mut dyn FnMut()| {
        let mut t = Vec::new();
        for _ in 0..rounds {
            let s = Instant::now();
            f();
            t.push(s.elapsed().as_secs_f64());
        }
        println!("{what} {:.4} s", median(t));
    };
    time("triangle file", &mut || {
        let m = trifile::read_triangle_file(&mut g, &sg, &mut io, None, name, 1.0)
            .expect("read")
            .expect("a surface");
        drop(m);
    });
    time("MRISreadOverAlloc", &mut || {
        let m = readwrite::read_over_alloc(&mut g, &mut sg, &mut io, None, name, 1.0)
            .expect("read")
            .expect("a surface");
        drop(m);
    });
    let mut keep = None;
    time("MRISread", &mut || {
        keep = Some(
            readwrite::read(&mut g, &mut sg, &mut io, None, name, true)
                .expect("read")
                .expect("a surface"),
        );
    });
    let mut s = keep.expect("a surface");
    println!("digest {:016x}", digest(&s));
    time("MRIScomputeMetricProperties", &mut || {
        mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut s).expect("mp");
    });
    time("MRIScomputeNormals", &mut || {
        mp_slow::compute_normals(&mut g, &sg, &mut io, &mut s);
    });
    time("mrisComputeVertexDistances", &mut || {
        metric::compute_vertex_distances(&mut g, &mut io, &mut s).expect("distances");
    });
    println!("digest after {:016x}", digest(&s));
}
