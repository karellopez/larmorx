// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The time each part of `MRISread` takes on a recorded surface (relay 60 of track A, the
//! surface reads' speed; `validation/probes/fs-surfio/README.md`):
//!
//!     fs_read_timing <surface> [rounds] [threads] [stages]
//!
//! prints the median seconds over the rounds (default 5) of: the triangle file's read
//! (`mrisReadTriangleFile`); `MRISreadOverAlloc` whole; `MRISread` whole (so the 3-hop
//! neighbourhoods with their distances are the difference); and, on the read surface, the metric
//! properties (`MRIScomputeMetricProperties`), the normals (`MRIScomputeNormals`) and the vertex
//! distances (`mrisComputeVertexDistances`, at the read surface's 3 hops) once more each. Also an
//! FNV-1a of the read surface's positions, normals, areas and distances, to check that a change
//! keeps the answers. `stages` (relay 65 of track D, for a sampling profile of one stage): a
//! comma-separated list of the stages to time after the read (`mp`, `normals`, `dist`; relay 66:
//! `load`, the metric properties' copy loaded, and `nbhd`, `MRISsetNeighborhoodSizeAndDist(3)` and
//! `MRISresetNeighborhoodSize(1)` on a surface read by `MRISreadOverAlloc` outside the clock; `sff`,
//! `mris_smooth`'s calls: the second fundamental form at 2 hops, the mean curvature averaged 10
//! times, the positions averaged 10 times; all by default; `mem`, only when named, relay 67:
//! `mris_smooth`'s sequence with the resident memory after each step); the first three stages are
//! then timed once.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{
    metric, mp, mp_slow, nbhd, props5, props6, props7, props10, readwrite, toprest, trifile,
};

fn median(mut t: Vec<f64>) -> f64 {
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

/// The median seconds of `rounds` calls of `f`, printed; the last call's value, dropped by the
/// caller after the clock stopped.
fn time<T>(what: &str, rounds: usize, f: &mut dyn FnMut() -> T) -> Option<T> {
    if rounds == 0 {
        return None;
    }
    let mut t = Vec::new();
    let mut last = None;
    for _ in 0..rounds {
        // the previous round's value dropped before the clock starts
        drop(last.take());
        let s = Instant::now();
        let r = f();
        t.push(s.elapsed().as_secs_f64());
        last = Some(r);
    }
    println!("{what} {:.6} s", median(t));
    last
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
        // vtotal entries of each list, as read_bench walks them (relay 66 of track D: the whole
        // lists before, which made the two digests differ after a reset to 1 hop)
        let vtotal = usize::try_from(t.vtotal).unwrap_or(0);
        for &x in t.v.as_deref().unwrap_or(&[]).iter().take(vtotal) {
            fnv(&mut h, &x.to_le_bytes());
        }
        for &x in v.dist.as_deref().unwrap_or(&[]).iter().take(vtotal) {
            fnv(&mut h, &x.to_bits().to_le_bytes());
        }
    }
    fnv(&mut h, &m.total_area.to_bits().to_le_bytes());
    h
}

/// read_bench's `digest_grad`: the positions, gradients, steps and curvatures (relay 73 of track D).
fn digest_grad(m: &Mris) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for v in m.vertices.as_deref().unwrap_or(&[]) {
        for x in [v.x, v.y, v.z, v.dx, v.dy, v.dz, v.odx, v.ody, v.odz, v.curv] {
            fnv(&mut h, &x.to_bits().to_le_bytes());
        }
    }
    h
}

/// Where the vertices' lists lie in memory (relay 65 of track D): for the face list, the corner
/// list, the neighbour list and the distances, the share of vertices whose list starts within 256
/// bytes after the previous vertex's (the lists laid out in vertex order).
fn locality(m: &Mris) -> String {
    let n = usize::try_from(m.nvertices).unwrap_or(0);
    let near = |addr: &dyn Fn(usize) -> Option<usize>| -> f64 {
        let mut c = 0usize;
        for k in 1..n {
            if let (Some(a), Some(b)) = (addr(k - 1), addr(k))
                && b > a
                && b - a <= 256
            {
                c += 1;
            }
        }
        c as f64 / n.max(1) as f64
    };
    let vtotal: i64 = (0..n).map(|k| i64::from(m.topology(k).vtotal)).sum();
    format!(
        "locality: f {:.3} n {:.3} v {:.3} dist {:.3} vtotal {vtotal} nsize {}",
        near(&|k| m.topology(k).f.as_ref().map(|x| x.as_ptr() as usize)),
        near(&|k| m.topology(k).n.as_ref().map(|x| x.as_ptr() as usize)),
        near(&|k| m.topology(k).v.as_ref().map(|x| x.as_ptr() as usize)),
        near(&|k| m.vertex(k).dist.as_ref().map(|x| x.as_ptr() as usize)),
        m.nsize,
    )
}

/// The process's resident memory now and at its peak, and its anonymous part (the program's data),
/// in kB, from `/proc` (0 where there is none), as read_bench's (relay 67 of track D).
fn vm(tag: &str) {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let get = |k: &str| -> u64 {
        s.lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    let r = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let anon: u64 = r
        .lines()
        .find(|l| l.starts_with("Anonymous:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    println!(
        "mem {tag:<26} rss {:8} hwm {:8} anon {anon:8} kB",
        get("VmRSS:"),
        get("VmHWM:")
    );
}

/// The per-vertex lists' sizes: their lengths and capacities in bytes, and how many there are
/// (relay 67 of track D: where the surface's memory goes).
fn lists(s: &Mris) {
    let (mut used, mut cap, mut count) = ([0usize; 6], [0usize; 6], [0usize; 6]);
    // a list's allocation: its values and, when it has any, the 4-byte length before them
    // (larmorx-core's ThinList, relay 68 of track D; before it, a Vec's capacity)
    let mut add = |k: usize, len: usize, c: usize, size: usize| {
        used[k] += len * size;
        cap[k] += c * size + if c > 0 { 4 } else { 0 };
        count[k] += 1;
    };
    for vt in s.vertices_topology.as_deref().unwrap_or(&[]) {
        if let Some(x) = &vt.f {
            add(0, x.len(), x.len(), 4);
        }
        if let Some(x) = &vt.n {
            add(1, x.len(), x.len(), 1);
        }
        if let Some(x) = &vt.e {
            add(2, x.len(), x.len(), 4);
        }
        if let Some(x) = &vt.v {
            add(3, x.len(), x.len(), 4);
        }
    }
    for v in s.vertices.as_deref().unwrap_or(&[]) {
        if let Some(x) = &v.dist {
            add(4, x.len(), x.len(), 4);
        }
        if let Some(x) = &v.dist_orig {
            add(5, x.len(), x.len(), 4);
        }
    }
    for (k, name) in ["f", "n", "e", "v", "dist", "dist_orig"].iter().enumerate() {
        println!(
            "lists {name:<9} {:8} allocations, {:10} B used, {:10} B allocated",
            count[k], used[k], cap[k]
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        (2..=5).contains(&args.len()),
        "usage: fs_read_timing <surface> [rounds] [threads] [stages]"
    );
    let rounds: usize = args.get(2).map_or(5, |r| r.parse().expect("rounds"));
    let only: Option<Vec<String>> = args
        .get(4)
        .map(|s| s.split(',').map(str::to_owned).collect());
    let want = |what: &str| only.as_ref().is_none_or(|o| o.iter().any(|x| x == what));
    let read_rounds = if only.is_some() { 1 } else { rounds };
    if only.as_ref().is_some_and(|o| o.iter().any(|x| x == "mem")) {
        vm("start");
    }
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
    // a surface a stage returns is dropped after the clock stops, as read_bench frees FreeSurfer's
    // (relay 65 of track D: the comparison times the reads only)
    // the memory stage reads the surface once, alone (relay 67 of track D)
    let mem = only.as_ref().is_some_and(|o| o.iter().any(|x| x == "mem"));
    let first_rounds = if mem { 0 } else { read_rounds };
    let _ = time("triangle file", first_rounds, &mut || {
        trifile::read_triangle_file(&mut g, &sg, &mut io, None, name, 1.0).expect("read")
    });
    let _ = time("MRISreadOverAlloc", first_rounds, &mut || {
        readwrite::read_over_alloc(&mut g, &mut sg, &mut io, None, name, 1.0).expect("read")
    });
    let keep = time("MRISread", read_rounds, &mut || {
        readwrite::read(&mut g, &mut sg, &mut io, None, name, true).expect("read")
    })
    .flatten();
    let mut s = keep.expect("a surface");
    println!("digest {:016x}", digest(&s));
    println!("{}", locality(&s));
    if want("mp") {
        let _ = time("MRIScomputeMetricProperties", rounds, &mut || {
            mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut s).expect("mp");
        });
    }
    if want("normals") {
        let _ = time("MRIScomputeNormals", rounds, &mut || {
            mp_slow::compute_normals(&mut g, &sg, &mut io, &mut s);
        });
    }
    if want("dist") {
        let _ = time("mrisComputeVertexDistances", rounds, &mut || {
            metric::compute_vertex_distances(&mut g, &mut io, &mut s).expect("distances");
        });
    }
    if only.is_some() && want("avg") {
        // relay 73 of track D: `MRISaverageGradients` alone, as read_bench's `avg` stage
        for count in [16, 1024] {
            let mut t = Vec::new();
            for _ in 0..rounds {
                for v in s.vertices.as_deref_mut().unwrap_or(&mut []) {
                    (v.dx, v.dy, v.dz) = (v.x / 64.0, v.y / 64.0, v.z / 64.0);
                }
                let st = Instant::now();
                props7::average_gradients(&mut g, &mut sg, &mut io, &mut s, count);
                t.push(st.elapsed().as_secs_f64());
            }
            println!("MRISaverageGradients({count}) {:.6} s", median(t));
            println!("digest avg{count} {:016x}", digest_grad(&s));
        }
    }
    if want("load") {
        // relay 66 of track D: the metric properties' copy loaded and freed
        let mut t = Vec::new();
        for _ in 0..rounds {
            let mut mp = mp::mp_ctr();
            let st = Instant::now();
            mp::mp_load(&mut mp, &mut s, false, None, g.threads);
            t.push(st.elapsed().as_secs_f64());
            mp::mp_dtr(&mut mp);
        }
        println!("MRISMP_load {:.6} s", median(t));
    }
    println!("digest after {:016x}", digest(&s));
    if want("sff") {
        // relay 66 of track D: mris_smooth's calls on the read surface, as read_bench's
        nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut s, 2).expect("nbhd");
        let _ = time("MRIScomputeSecondFundamentalForm", rounds, &mut || {
            props6::compute_second_fundamental_form(&mut g, &mut sg, &mut io, None, &mut s)
                .expect("sff");
        });
        let mut t = Vec::new();
        for _ in 0..rounds {
            props5::use_mean_curvature(&mut s);
            let st = Instant::now();
            props10::mris_average_curvatures(&mut s, 10);
            t.push(st.elapsed().as_secs_f64());
        }
        println!("MRISaverageCurvatures(10) {:.6} s", median(t));
        let _ = time("MRISaverageVertexPositions(10)", rounds, &mut || {
            metric::average_vertex_positions(&mut g, &mut io, &mut s, 10).expect("avg");
        });
        println!("digest sff {:016x}", digest(&s));
    }
    if only.as_ref().is_some_and(|o| o.iter().any(|x| x == "mem")) {
        // relay 67 of track D: mris_smooth's sequence on the read surface (recon-all's first call:
        // 2 hops, 10 position averages, 10 curvature averages), the resident memory after each
        // step, as read_bench's
        vm("read");
        lists(&s);
        toprest::remove_triangle_links(&mut g, &mut sg, &mut io, &mut s).expect("links");
        mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut s).expect("mp");
        vm("metric properties");
        lists(&s);
        metric::store_metric_properties(&mut s);
        vm("stored");
        nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut s, 2).expect("nbhd");
        vm("2 hops and distances");
        props6::compute_second_fundamental_form(&mut g, &mut sg, &mut io, None, &mut s)
            .expect("sff");
        vm("second fundamental form");
        metric::average_vertex_positions(&mut g, &mut io, &mut s, 10).expect("avg");
        vm("positions averaged");
        mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut s).expect("mp");
        vm("metric properties");
        props6::compute_second_fundamental_form(&mut g, &mut sg, &mut io, None, &mut s)
            .expect("sff");
        vm("second fundamental form");
        props5::use_mean_curvature(&mut s);
        props10::mris_average_curvatures(&mut s, 10);
        vm("curvature averaged");
        println!("digest mem {:016x}", digest(&s));
    }
    if want("nbhd") {
        // relay 66 of track D: MRISread's last two calls on a surface read by MRISreadOverAlloc
        // (the read outside the clock), as read_bench's
        let mut t = Vec::new();
        for r in 0..rounds {
            let mut m = readwrite::read_over_alloc(&mut g, &mut sg, &mut io, None, name, 1.0)
                .expect("read")
                .expect("a surface");
            let st = Instant::now();
            nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut m, 3)
                .expect("nbhd");
            nbhd::reset_neighborhood_size(&mut g, &mut io, &mut m, 1).expect("reset");
            t.push(st.elapsed().as_secs_f64());
            if r + 1 == rounds {
                println!("digest nbhd {:016x}", digest(&m));
            }
            drop(m);
        }
        println!("MRISsetNeighborhoodSizeAndDist(3) {:.6} s", median(t));
    }
}
