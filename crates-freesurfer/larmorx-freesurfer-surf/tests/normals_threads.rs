// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The surface normals on threads (relay 64 of track D): `MRISread` (whose `MRIScomputeNormals`
//! and `MRIScomputeMetricProperties` FreeSurfer runs on OpenMP's threads), then both again on a
//! surface with ripped faces and vertices and degenerate vertices (retried with their moves), on
//! 1, 2, 3, 5 and 8 threads: every vertex's position, normal, areas and border flag, every face's
//! area, angles and cached normal, the total area, bit for bit the one thread's.
//!
//! Relay 65 of track D: the other loops FreeSurfer runs on OpenMP's threads on the read's path
//! (the triangle properties' face and vertex loops of the surface and of its copy, the vertex
//! distances' loops with both formulas, current and original, the mean inter-vertex distance's
//! sums), checked the same way with every vertex's distances in the digest.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{metric, mp, mp_slow, nbhd, readwrite};

/// Whether grid vertex (`r`, `c`) is in a 3 x 3 block collapsed onto its centre (centres every 9
/// rows and columns), and the centre's coordinates if so.
fn block(r: usize, c: usize) -> Option<(usize, usize)> {
    let (cr, cc) = (r / 9 * 9 + 4, c / 9 * 9 + 4);
    (r.abs_diff(cr) <= 1 && c.abs_diff(cc) <= 1).then_some((cr, cc))
}

/// A folded grid of `n` x `n` vertices (two faces per cell, coordinates from integer arithmetic),
/// with 3 x 3 blocks of vertices collapsed onto their centres, so every face around a centre has
/// no area (a degenerate normal, retried in later rounds with the vertex and its neighbours
/// moved), as a binary triangle file.
fn grid_file(n: usize) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by me on Sun Nov 15 06:10:00 2026\n\n");
    let nf = 2 * (n - 1) * (n - 1);
    b.extend_from_slice(&((n * n) as i32).to_be_bytes());
    b.extend_from_slice(&(nf as i32).to_be_bytes());
    for r in 0..n {
        for c in 0..n {
            let (r, c) = block(r, c)
                .filter(|&(a, b)| a < n && b < n)
                .unwrap_or((r, c));
            let z = ((r * 7 + c * 13) % 11) as f32 * 0.25 - ((r * c) % 5) as f32 * 0.125;
            for x in [c as f32 * 1.5, r as f32 * 1.25, z] {
                b.extend_from_slice(&x.to_be_bytes());
            }
        }
    }
    for r in 0..n - 1 {
        for c in 0..n - 1 {
            let (a, d) = ((r * n + c) as i32, (r * n + c + 1) as i32);
            let (e, f) = (((r + 1) * n + c) as i32, ((r + 1) * n + c + 1) as i32);
            for x in [a, d, f, a, f, e] {
                b.extend_from_slice(&x.to_be_bytes());
            }
        }
    }
    b
}

fn fnv(h: &mut u64, x: u32) {
    for b in x.to_le_bytes() {
        *h = (*h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn digest(m: &Mris) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for vno in 0..m.nvertices as usize {
        let v = m.vertex(vno);
        for x in [v.x, v.y, v.z, v.nx, v.ny, v.nz, v.area, v.origarea] {
            fnv(&mut h, x.to_bits());
        }
        fnv(&mut h, v.border as u32);
    }
    for fno in 0..m.nfaces as usize {
        let f = m.face(fno);
        fnv(&mut h, f.area.to_bits());
        for a in f.angle {
            fnv(&mut h, a.to_bits());
        }
    }
    for e in m.faceNormCacheEntries.as_deref().unwrap_or(&[]) {
        for x in [e.nx, e.ny, e.nz, e.orig_area] {
            fnv(&mut h, x.to_bits());
        }
    }
    for e in m.faceNormDeferredEntries.as_deref().unwrap_or(&[]) {
        fnv(&mut h, e.deferred as u32);
    }
    fnv(&mut h, m.total_area.to_bits());
    h
}

/// The digests after the read, after `MRIScomputeNormals` with rips, and after
/// `MRIScomputeMetricProperties` with rips, on `threads` threads, and how many collapsed vertices
/// the normals' retries moved apart from the vertex they sat on.
fn run(file: &std::path::Path, threads: usize) -> [u64; 4] {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let mut sg = SurfGlobals::default();
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let name = file.to_str().expect("a UTF-8 path");
    let mut m = readwrite::read(&mut g, &mut sg, &mut io, None, name, true)
        .expect("read")
        .expect("a surface");
    let read = digest(&m);
    // rip every 13th face and every 29th vertex, and collapse the blocks again (the read's retries
    // moved them apart): degenerate normals again
    for fno in (3..m.nfaces as usize).step_by(13) {
        m.face_mut(fno).ripflag = 1;
    }
    for vno in (7..m.nvertices as usize).step_by(29) {
        m.vertex_mut(vno).ripflag = 1;
    }
    let n = (m.nvertices as f64).sqrt() as usize;
    let centre = |vno: usize| block(vno / n, vno % n).map(|(r, c)| r * n + c);
    for vno in 0..m.nvertices as usize {
        if let Some(k) = centre(vno).filter(|&k| k < n * n) {
            let (x, y, z) = {
                let p = m.vertex(k);
                (p.x, p.y, p.z)
            };
            let v = m.vertex_mut(vno);
            (v.x, v.y, v.z) = (x, y, z);
        }
    }
    mp_slow::compute_normals(&mut g, &sg, &mut io, &mut m);
    let normals = digest(&m);
    // the centres whose position no longer equals their left neighbour's: moved by a retry
    let moved = (0..m.nvertices as usize)
        .filter(|&vno| centre(vno) == Some(vno) && vno % n > 0)
        .filter(|&vno| {
            let (a, b) = (m.vertex(vno), m.vertex(vno - 1));
            (a.x, a.y, a.z) != (b.x, b.y, b.z)
        })
        .count();
    mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut m).expect("metric properties");
    [read, normals, digest(&m), moved as u64]
}

/// The digest with every vertex's current and original distances (their first `vtotal`), the
/// surface's mean distance and its deviation.
fn digest_dists(m: &Mris, std: f64) -> u64 {
    let mut h = digest(m);
    for vno in 0..m.nvertices as usize {
        let n = m.topology(vno).vtotal.max(0) as usize;
        let v = m.vertex(vno);
        for d in [&v.dist, &v.dist_orig] {
            for &x in d.as_deref().map_or(&[][..], |d| &d[..n.min(d.len())]) {
                fnv(&mut h, x.to_bits());
            }
        }
    }
    for x in [m.avg_vertex_dist, std] {
        let b = x.to_bits();
        fnv(&mut h, b as u32);
        fnv(&mut h, (b >> 32) as u32);
    }
    h
}

/// The digests after each step on `threads` threads: the read, the surface's triangle properties
/// with rips, the 3-hop neighbourhoods with their current and original distances, the mean
/// distance, the distances again on a sphere (the sphere's formula), the metric properties.
fn run_metric(file: &std::path::Path, threads: usize) -> Vec<u64> {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let mut sg = SurfGlobals::default();
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let name = file.to_str().expect("a UTF-8 path");
    let mut m = readwrite::read(&mut g, &mut sg, &mut io, None, name, true)
        .expect("read")
        .expect("a surface");
    let mut d = vec![digest_dists(&m, 0.0)];
    for fno in (5..m.nfaces as usize).step_by(17) {
        m.face_mut(fno).ripflag = 1;
    }
    for vno in (11..m.nvertices as usize).step_by(31) {
        m.vertex_mut(vno).ripflag = 1;
    }
    mp_slow::compute_triangle_properties(&mut g, &sg, &mut io, &mut m);
    d.push(digest_dists(&m, 0.0));
    // the original positions: the current ones moved by integer steps
    for vno in 0..m.nvertices as usize {
        let v = m.vertex_mut(vno);
        (v.origx, v.origy, v.origz) = (v.x + (vno % 7) as f32 * 0.5, v.y - 1.0, v.z * 0.5);
    }
    metric::compute_original_vertex_distances(&mut g, &mut io, &mut m).expect("orig distances");
    nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut m, 3).expect("3 hops");
    metric::compute_original_vertex_distances(&mut g, &mut io, &mut m).expect("orig distances");
    let std = mp_slow::compute_avg_inter_vertex_dist(&mut g, &mut m);
    d.push(digest_dists(&m, std));
    m.status = MrisStatus::SPHERE;
    m.origxyz_status = MrisStatus::SPHERE;
    metric::compute_vertex_distances(&mut g, &mut io, &mut m).expect("sphere distances");
    metric::compute_original_vertex_distances(&mut g, &mut io, &mut m).expect("orig distances");
    d.push(digest_dists(&m, 0.0));
    m.status = MrisStatus::SURFACE;
    m.origxyz_status = MrisStatus::SURFACE;
    mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut m).expect("metric properties");
    d.push(digest_dists(&m, 0.0));
    d
}

#[test]
fn metric_same_on_any_thread_count() {
    let dir = std::env::temp_dir().join(format!("lx-metric-threads-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let file = dir.join("lh.grid");
    // 72 x 72 vertices, as above (above the threads' threshold)
    std::fs::write(&file, grid_file(72)).expect("the surface file");
    let one = run_metric(&file, 1);
    for threads in [2, 3, 5, 8] {
        assert_eq!(run_metric(&file, threads), one, "{threads} threads");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn normals_same_on_any_thread_count() {
    let dir = std::env::temp_dir().join(format!("lx-normals-threads-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let file = dir.join("lh.grid");
    // 72 x 72 vertices: 5,184 vertices and 10,082 faces, above the threads' threshold
    std::fs::write(&file, grid_file(72)).expect("the surface file");
    let one = run(&file, 1);
    assert!(one[3] > 0, "no degenerate vertex was retried");
    for threads in [2, 3, 5, 8] {
        assert_eq!(run(&file, threads), one, "{threads} threads");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
