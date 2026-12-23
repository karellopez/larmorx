// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `quickread::read` against `readwrite::read` (relay 83 of track C): the same surface but for the
//! rings of two and three hops, the same messages and failures; a surface with a vertex of so many
//! neighbours that FreeSurfer's lists could overflow gets every ring, and FreeSurfer's error.

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{quickread, readwrite};

/// A binary triangle file of `points` and `faces`.
fn write(path: &Path, points: &[[f32; 3]], faces: &[[i32; 3]]) {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by me on Thu Dec 24 01:00:00 2026\n\n");
    b.extend_from_slice(&(points.len() as i32).to_be_bytes());
    b.extend_from_slice(&(faces.len() as i32).to_be_bytes());
    points
        .iter()
        .flatten()
        .for_each(|c| b.extend_from_slice(&c.to_be_bytes()));
    faces
        .iter()
        .flatten()
        .for_each(|v| b.extend_from_slice(&v.to_be_bytes()));
    std::fs::write(path, b).expect("the file");
}

/// Two poles and `n` points between them: each pole has `n` neighbours.
fn spindle(n: i32) -> (Vec<[f32; 3]>, Vec<[i32; 3]>) {
    let mut p = vec![[0.0, 0.0, 4.0], [0.0, 0.0, -4.0]];
    let mut f = Vec::new();
    for k in 0..n {
        // (points of a square's sides: plain arithmetic)
        let t = 8.0 * k as f32 / n as f32;
        let (x, y) = match t {
            t if t < 2.0 => (t - 1.0, -1.0),
            t if t < 4.0 => (1.0, t - 3.0),
            t if t < 6.0 => (5.0 - t, 1.0),
            t => (-1.0, 7.0 - t),
        };
        p.push([x, y, 0.125 * (k % 5) as f32]);
        let (a, b) = (2 + k, 2 + (k + 1) % n);
        f.push([0, a, b]);
        f.push([1, b, a]);
    }
    (p, f)
}

type Read = (Result<Option<Mris>, String>, String, String, Vec<String>);

fn read(dir: &Path, name: &str, mode: UpstreamDefects, quick: bool) -> Read {
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let mut g = Globals::new(mode);
    let mut sg = SurfGlobals::default();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let r = if quick {
        quickread::read(&mut g, &mut sg, &mut io, Some(dir), name)
    } else {
        readwrite::read(&mut g, &mut sg, &mut io, Some(dir), name, true)
    };
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let notices = g
        .notices
        .as_slice()
        .iter()
        .map(|n| format!("{n:?}"))
        .collect();
    (
        r.map_err(|e| format!("{e:?}")),
        text(&out),
        text(&err),
        notices,
    )
}

fn same(a: &Mris, b: &Mris) {
    assert_eq!((a.nvertices, a.nfaces), (b.nvertices, b.nfaces));
    assert_eq!(a.total_area.to_bits(), b.total_area.to_bits());
    assert_eq!(a.nsize, b.nsize);
    assert_eq!(a.avg_nbrs.to_bits(), b.avg_nbrs.to_bits());
    for v in 0..a.nvertices as usize {
        let (x, y) = (a.vertex(v), b.vertex(v));
        let bits = |v: &larmorx_freesurfer_surf::mris::Vertex| {
            [v.x, v.y, v.z, v.nx, v.ny, v.nz, v.area].map(f32::to_bits)
        };
        assert_eq!(bits(x), bits(y), "vertex {v}");
        let (s, t) = (a.topology(v), b.topology(v));
        assert_eq!(
            (s.vnum, s.vtotal, s.nsizeCur),
            (t.vnum, t.vtotal, t.nsizeCur)
        );
        let ring = |t: &larmorx_freesurfer_surf::mris::VertexTopology| {
            t.v.as_deref().unwrap_or(&[])[..t.vnum as usize].to_vec()
        };
        assert_eq!(ring(s), ring(t), "vertex {v}");
    }
}

#[test]
fn the_same_surface_without_the_farther_rings() {
    let td = tempfile::tempdir().expect("a folder");
    let (p, f) = spindle(12);
    write(&td.path().join("lh.small"), &p, &f);
    let (p, f) = spindle(200);
    write(&td.path().join("lh.many"), &p, &f);
    let (mut p, f) = spindle(9);
    p.push([5.0, 5.0, 5.0]);
    write(&td.path().join("lh.lone"), &p, &f);
    std::fs::write(td.path().join("lh.cut"), [0xff, 0xff, 0xfe, 1, 2]).expect("the file");
    for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
        for (name, rings) in [("lh.small", 1), ("lh.many", 3), ("lh.lone", 3)] {
            let a = read(td.path(), name, mode, false);
            let b = read(td.path(), name, mode, true);
            assert_eq!((&a.1, &a.2, &a.3), (&b.1, &b.2, &b.3), "{name}");
            let (a, b) = (a.0.unwrap().unwrap(), b.0.unwrap().unwrap());
            same(&a, &b);
            assert_eq!((a.max_nsize, b.max_nsize), (3, rings), "{name}");
        }
        for name in ["lh.absent", "lh.cut", "a.mgz"] {
            let a = read(td.path(), name, mode, false);
            let b = read(td.path(), name, mode, true);
            assert_eq!(a.0.map(|m| m.is_some()), b.0.map(|m| m.is_some()), "{name}");
            assert_eq!((a.1, a.2, a.3), (b.1, b.2, b.3), "{name}");
        }
    }
}
