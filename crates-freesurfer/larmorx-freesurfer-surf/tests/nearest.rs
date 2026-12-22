// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The closest vertices found by small cells (`nearest::VertexGrid`; relay 3 of track F, for
//! `mri_surf2volseg`) against FreeSurfer's two searches: the surface hash table's
//! (`Mht::find_closest_vertex_no_xyz`) and every vertex in turn with the side of the surface
//! checked (`MRISfindMinDistanceVertexWithDotCheckXYZ`, written out here): the same vertex and the
//! same distance's bits, for tables of 1 to 100 mm buckets, on a seeded grid of points whose
//! coordinates and probes lie on eighths and quarters of a millimetre (so that many distances are
//! equal), with ripped vertices, a vertex whose coordinate is a NaN (built from its bits), and
//! probes far away.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nearest::VertexGrid;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::views::CURRENT_VERTICES;

/// A seeded generator of whole numbers below `n`.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// An `n` by `n` grid of 1.5 mm (heights in eighths, up to 4 mm) and its triangles, read through
/// `MRISread` from a binary triangle file.
fn surface(g: &mut Globals, n: i32) -> Mris {
    let mut x = Seeded(7);
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by me on Tue Dec 22 18:00:00 2026\n\n");
    b.extend_from_slice(&(n * n).to_be_bytes());
    b.extend_from_slice(&(2 * (n - 1) * (n - 1)).to_be_bytes());
    for j in 0..n {
        for i in 0..n {
            let h = x.below(33) as f32 / 8.0;
            for c in [i as f32 * 1.5 - 20.0, j as f32 * 1.5 - 20.0, h] {
                b.extend_from_slice(&c.to_be_bytes());
            }
        }
    }
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = j * n + i;
            for x in [a, a + 1, a + n + 1, a, a + n + 1, a + n] {
                b.extend_from_slice(&x.to_be_bytes());
            }
        }
    }
    let td = tempfile::tempdir().expect("a folder");
    std::fs::write(td.path().join("lh.s0"), b).expect("the file");
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let mut sg = SurfGlobals::default();
    readwrite::read(g, &mut sg, &mut io, Some(td.path()), "lh.s0", true)
        .unwrap()
        .expect("a surface")
}

/// Probes in quarters of a millimetre around the surface, some between quarters, some far.
fn probes(k: usize) -> Vec<[f32; 3]> {
    let mut x = Seeded(11);
    (0..k)
        .map(|i| {
            let far = if i % 17 == 0 { 12.0 } else { 1.0 };
            let off = if i % 3 == 0 { 0.1 } else { 0.0 };
            std::array::from_fn(|a| {
                let span = if a == 2 { 81 } else { 201 };
                let v = x.below(span) as f32 / 4.0 - if a == 2 { 8.0 } else { 25.0 };
                v * far + off
            })
        })
        .collect()
}

/// `MRISfindMinDistanceVertexWithDotCheckXYZ`, every vertex in turn.
fn every_vertex(s: &Mris, p: [f64; 3], dir: f64) -> (i32, f64) {
    let (mut best, mut least) = (-1, 1e10);
    for vno in 0..s.nvertices {
        let v = s.vertex(vno as usize);
        if v.ripflag != 0 {
            continue;
        }
        let d = [
            p[0] - f64::from(v.x),
            p[1] - f64::from(v.y),
            p[2] - f64::from(v.z),
        ];
        let dot = f64::from(v.nx) * d[0] + f64::from(v.ny) * d[1] + f64::from(v.nz) * d[2];
        if dot * dir < 0.0 {
            continue;
        }
        let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if dist < least {
            (best, least) = (vno, dist);
        }
    }
    (best, least)
}

/// Both searches both ways for every probe; the number of probes whose table's search found one.
fn compare(s: &Mris, res: f32, points: &[[f32; 3]]) -> usize {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut err = Vec::new();
    let table = Mht::create_vertex_table_resolution(&mut g, &mut err, s, CURRENT_VERTICES, res)
        .expect("a table");
    let at = table.vertex_positions(s).expect("positions");
    let grid = VertexGrid::new(s);
    let mut found = 0;
    for &p in points {
        let theirs = table
            .find_closest_vertex_no_xyz(&mut g, &mut err, s, p)
            .expect("an answer");
        let ours = grid
            .closest_in_table(&mut g, &mut err, s, (&table, &at), f64::from(res), p)
            .expect("an answer");
        assert_eq!(
            (theirs.0, theirs.1.to_bits()),
            (ours.0, ours.1.to_bits()),
            "{res} mm, {p:?}"
        );
        found += usize::from(theirs.0 >= 0);
        let q = p.map(f64::from);
        for dir in [1.0, -1.0, 0.0] {
            let (a, b) = (every_vertex(s, q, dir), grid.closest_with_dot_check(q, dir));
            assert_eq!((a.0, a.1.to_bits()), (b.0, b.1.to_bits()), "{dir}, {p:?}");
        }
    }
    found
}

#[test]
fn the_grid_gives_freesurfers_vertices_and_distances() {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut s = surface(&mut g, 28);
    let points = probes(600);
    for res in [1.0, 2.5, 4.0, 16.0, 100.0] {
        let found = compare(&s, res, &points);
        assert!(found > 20, "{res} mm: {found}");
    }
    // a patch left out, and every seventh vertex
    for v in 0..s.nvertices as usize {
        if v % 7 == 0 || (200..380).contains(&v) {
            s.vertex_mut(v).ripflag = 1;
        }
    }
    for res in [2.5, 16.0] {
        assert!(compare(&s, res, &points) > 20);
    }
    // a vertex that is not a number: the table's own search for the first (which keeps it), never
    // the closest of the second
    s.vertex_mut(401).x = f32::from_bits(0x7fc0_0000);
    s.vertex_mut(402).nz = f32::from_bits(0x7fc0_0000);
    let grid = VertexGrid::new(&s);
    for &p in &points {
        let q = p.map(f64::from);
        for dir in [1.0, -1.0] {
            let (a, b) = (
                every_vertex(&s, q, dir),
                grid.closest_with_dot_check(q, dir),
            );
            assert_eq!((a.0, a.1.to_bits()), (b.0, b.1.to_bits()), "{dir}, {p:?}");
        }
    }
    // no vertex at all
    for v in 0..s.nvertices as usize {
        s.vertex_mut(v).ripflag = 1;
    }
    assert_eq!(compare(&s, 16.0, &points[..5]), 0);
}
