// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISsampleDistances`' two ways (relay 82 of track D): the walks on arrays and the draws made
//! ahead (`sampfast`) against the loop over the vertex records (`sample_distances_by_records`),
//! which is FreeSurfer's step by step and is compared with the official library in
//! `fs_surfio_official.rs` (`vls`). The whole surface, the messages and the random numbers' state
//! must be equal, at one and at several threads, for neighbourhoods of 1 to 3 hops, for counts of all
//! kinds, for a surface sampled twice, for one whose walk FreeSurfer ends the program at, and for
//! surfaces that take the loop from the start.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::random::{random_number, set_random_seed};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::sampdist::{sample_distances, sample_distances_by_records};
use larmorx_freesurfer_surf::{nbhd, readwrite};

struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

type Faces = Vec<[i32; 3]>;

/// A tube of `n` by `m` points, `rough` times 1/64 mm away from an even one.
fn tube(seed: u64, n: i32, m: i32, rough: u64) -> (Vec<[f32; 3]>, Faces) {
    let mut x = Seeded(seed);
    let mut jitter = || (x.below(2 * rough + 1) as f32 - rough as f32) / 64.0;
    let mut pos = Vec::new();
    for j in 0..m {
        // around a square, so that no sine is needed
        let (side, t) = (j * 4 / m, (j * 4 % m) as f32 / m as f32);
        let c = [[t, 0.0], [1.0, t], [1.0 - t, 1.0], [0.0, 1.0 - t]][side as usize];
        let r = m as f32 / 4.0;
        for i in 0..n {
            pos.push([
                i as f32 + jitter(),
                c[0] * r + jitter(),
                c[1] * r + 1.0 + jitter(),
            ]);
        }
    }
    let mut tri = Vec::new();
    for j in 0..m {
        for i in 0..n - 1 {
            let (a, b) = (j * n + i, ((j + 1) % m) * n + i);
            tri.extend([[a, a + 1, b + 1], [a, b + 1, b]]);
        }
    }
    (pos, tri)
}

fn surface(pos: &[[f32; 3]], tri: &[[i32; 3]], nsize: i32) -> Mris {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by me on Thu Dec 24 00:20:00 2026\n\n");
    b.extend_from_slice(&(pos.len() as i32).to_be_bytes());
    b.extend_from_slice(&(tri.len() as i32).to_be_bytes());
    for x in pos.iter().flatten() {
        b.extend_from_slice(&x.to_be_bytes());
    }
    for x in tri.iter().flatten() {
        b.extend_from_slice(&x.to_be_bytes());
    }
    let td = tempfile::tempdir().expect("a folder");
    std::fs::write(td.path().join("lh.s"), b).expect("the file");
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut sg = SurfGlobals::default();
    let env = Environment::default();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let mut m = readwrite::read_over_alloc(&mut g, &mut sg, &mut io, Some(td.path()), "lh.s", 1.0)
        .expect("no exit")
        .expect("a surface");
    nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut m, nsize).expect("rings");
    m
}

/// A call's end, what it printed, its notices, the numbers drawn and the next one's bits.
type Said = (String, Vec<u8>, Vec<u8>, String, i64, u64);

/// `times` samplings one after another.
fn sampled(m: &mut Mris, nbrs: &[i32], threads: usize, records: bool, times: usize) -> Said {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    set_random_seed(&mut g, 1234);
    let env = Environment::default();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut end = String::new();
    for _ in 0..times {
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            env: &env,
        };
        let f = if records {
            sample_distances_by_records
        } else {
            sample_distances
        };
        let r = f(&mut g, &mut io, None, m, nbrs, nbrs.len() as i32 - 1);
        end += &format!("{r:?} ");
    }
    let notices: Vec<String> = g
        .notices
        .as_slice()
        .iter()
        .map(|n| format!("{} {}", n.defect.id, n.detail))
        .collect();
    let calls = g.random.nrgcalls;
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let next = random_number(&mut g, &env, &mut o, &mut e, 0.0, 1.0).expect("a number");
    (end, out, err, format!("{notices:?}"), calls, next.to_bits())
}

fn same(what: &str, make: &dyn Fn() -> Mris, nbrs: &[i32], times: usize) -> i64 {
    let mut slow = make();
    let said = sampled(&mut slow, nbrs, 1, true, times);
    for threads in [1, 2, 5] {
        let mut fast = make();
        let says = sampled(&mut fast, nbrs, threads, false, times);
        assert_eq!(
            says, said,
            "{what}, {threads} threads: what is said and drawn"
        );
        assert!(
            slow == fast || format!("{slow:?}") == format!("{fast:?}"),
            "{what}, {threads} threads: the surfaces differ"
        );
    }
    said.4
}

#[test]
fn both_ways_give_the_same_samples() {
    let (pos, tri) = tube(1, 17, 24, 20);
    for nsize in 1..=3 {
        let make = || surface(&pos, &tri, nsize);
        // recon-all's own counts (mris_curvature: 10 at each of 10 distances)
        let drawn = same("a tube", &make, &[10; 11], 1);
        assert!(drawn > 10_000, "{drawn} numbers");
        same("a tube twice", &make, &[10; 7], 2);
        same("far rings only", &make, &[0, 0, 0, 0, 0, 0, 8, 8], 1);
        same("mixed counts", &make, &[3, 1, 2, 0, 30, -1, 5, 12], 1);
        same("one of each", &make, &[1; 6], 1);
    }
    // more vertices than one thread's share, faces of very different sizes, and an even tube,
    // whose directions repeat (cosines at the smallest angles themselves)
    // (and more than two windows of vertices stored at a time, the lists of which are made on one
    // thread and on several)
    let (pos, tri) = tube(2, 190, 48, 30);
    same(
        "a long tube",
        &|| surface(&pos, &tri, 2),
        &[0, 0, 0, 6, 6, 6],
        1,
    );
    let (pos, tri) = tube(3, 20, 32, 0);
    same("an even tube", &|| surface(&pos, &tri, 1), &[10; 9], 1);
    // vertices of 60 neighbours and more
    let (mut pos, mut tri) = tube(4, 12, 20, 9);
    let n = pos.len() as i32;
    let mut x = Seeded(5);
    pos.push([6.0, 3.0, 9.0]);
    for k in 0..60 {
        let (a, b) = (k * 4, k * 4 + 1);
        tri.push([n, a, b]);
        let c = x.below(n as u64) as i32;
        if c != a && c != b {
            tri.push([a, c, b]);
        }
    }
    same("a hub", &|| surface(&pos, &tri, 1), &[10; 5], 1);
    same("a hub, 3 hops", &|| surface(&pos, &tri, 3), &[5; 5], 1);
    // vertices at one place: rays without length, distances of zero
    let (mut pos, tri) = tube(6, 14, 16, 12);
    for k in 0..30 {
        pos[k * 5 + 1] = pos[k * 5];
    }
    same(
        "vertices at one place",
        &|| surface(&pos, &tri, 2),
        &[7; 7],
        1,
    );
}

#[test]
fn a_walk_too_long_ends_where_freesurfers_does() {
    // some 400 or 5,000 vertices are sampled, then a tree of hubs: 24,000 vertices within three hops
    // (the walk ends within the first window of vertices stored at a time, and within the second)
    for n in [20, 250] {
        tree_of_hubs(n);
    }
}

fn tree_of_hubs(n: i32) {
    let (mut pos, mut tri) = tube(7, n, 20, 9);
    let hub = pos.len() as i32;
    pos.push([0.0, 0.0, 50.0]);
    for k in 0..100i32 {
        pos.push([k as f32 / 8.0, 1.0 + (k % 7) as f32, 50.0]);
    }
    for k in 0..99 {
        tri.push([hub, hub + 1 + k, hub + 2 + k]);
    }
    for k in 0..100i32 {
        let base = pos.len() as i32;
        for i in 0..240i32 {
            pos.push([k as f32 / 8.0, i as f32 / 16.0, 60.0 + (i % 5) as f32]);
        }
        for i in 0..239 {
            tri.push([hub + 1 + k, base + i, base + i + 1]);
        }
    }
    let make = || surface(&pos, &tri, 1);
    let mut m = make();
    let said = sampled(&mut m, &[2; 5], 2, false, 1);
    assert!(
        String::from_utf8_lossy(&said.2).contains("too many neighbors"),
        "{said:?}"
    );
    same("a tree of hubs", &make, &[2; 5], 1);
}

#[test]
fn other_surfaces_take_the_loop() {
    let (pos, tri) = tube(8, 9, 12, 16);
    let with = |f: &dyn Fn(&mut Mris)| {
        let mut m = surface(&pos, &tri, 2);
        f(&mut m);
        m
    };
    let nbrs = [4; 6];
    same(
        "a ripped vertex",
        &|| with(&|m| m.vertex_mut(30).ripflag = 1),
        &nbrs,
        1,
    );
    same(
        "a marked vertex",
        &|| with(&|m| m.vertex_mut(30).marked = 2),
        &nbrs,
        1,
    );
    same(
        "a vertex with a distance",
        &|| with(&|m| m.vertex_mut(30).d = 0.5),
        &nbrs,
        1,
    );
    same(
        "a far vertex",
        &|| with(&|m| m.vertex_mut(30).x = 5000.0),
        &nbrs,
        1,
    );
    let nan = f32::from_bits(0x7fc0_0001);
    same("a NaN", &|| with(&|m| m.vertex_mut(30).y = nan), &nbrs, 1);
    same("no hop", &|| with(&|_| ()), &[4], 1);
    same("no sample", &|| with(&|_| ()), &[0; 4], 1);
}
