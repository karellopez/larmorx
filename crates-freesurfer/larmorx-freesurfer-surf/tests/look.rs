// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface read to look at (`look::read_to_look`; relay 3 of track F) against `MRISread`'s port: the
//! same vertices, unit normals, faces, neighbours, names and geometry, the same `errno`, messages and
//! notices, on a seeded grid of triangles, on surfaces the plain steps leave to `MRISread` (a face
//! with a vertex twice, points without an area, an `.avg.area.mgh` beside the file, a name of no hemisphere) and on files
//! that are not surfaces. Real surfaces: the example `fs_look_check`.

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{look, readwrite};

/// An `n` by `n` grid of 1.25 mm, its heights in eighths (`flat`: 0), and its triangles.
fn grid(n: i32, flat: bool) -> (Vec<[f32; 3]>, Vec<[i32; 3]>) {
    let mut x = 5u64;
    let mut v = Vec::new();
    let mut f = Vec::new();
    for j in 0..n {
        for i in 0..n {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let h = if flat {
                0.0
            } else {
                ((x >> 33) % 17) as f32 / 8.0
            };
            v.push([i as f32 * 1.25, j as f32 * 1.25, h]);
        }
    }
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = j * n + i;
            f.push([a, a + 1, a + n + 1]);
            f.push([a, a + n + 1, a + n]);
        }
    }
    (v, f)
}

fn file(v: &[[f32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by me on Tue Dec 22 21:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    b.extend(v.iter().flatten().flat_map(|c| c.to_be_bytes()));
    b.extend(f.iter().flatten().flat_map(|c| c.to_be_bytes()));
    b
}

type Read = (Result<Option<Mris>, u8>, i32, String, String, usize);

fn read(dir: &Path, name: &str, light: bool, mode: UpstreamDefects) -> Read {
    let mut g = Globals::new(mode);
    let mut sg = SurfGlobals::default();
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let m = if light {
        look::read_to_look(&mut g, &mut sg, &mut io, Some(dir), name, true)
    } else {
        readwrite::read(&mut g, &mut sg, &mut io, Some(dir), name, true)
    };
    (
        m.map_err(|f| f.status()),
        g.errno,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
        g.notices.as_slice().len(),
    )
}

#[test]
fn a_surface_read_to_look_at_is_mrisreads() {
    let td = tempfile::tempdir().expect("a folder");
    let dir = td.path();
    let (v, f) = grid(12, false);
    let mut twice = f.clone();
    twice.push([3, 3, 4]);
    let mut points = v.clone();
    // (a triangle and its neighbours at one point: no normal)
    for k in [0, 1, 12, 13] {
        points[k] = points[0];
    }
    let surfaces = [
        ("lh.plain", file(&v, &f)),
        ("rh.flat", file(&grid(9, true).0, &grid(9, true).1)),
        ("plain", file(&v, &f)),
        ("bh.both", file(&v, &f)),
        ("lh.average", file(&v, &f)),
        ("lh.twice", file(&v, &twice)),
        ("lh.points", file(&points, &f)),
        ("lh.short", file(&v, &f)[..300].to_vec()),
        // (the old format's start, without its vertices: a text's first bytes would be millions)
        ("lh.old", vec![0, 0, 3, 0, 0, 1]),
    ];
    for (name, b) in &surfaces {
        std::fs::write(dir.join(name), b).expect("the file");
    }
    std::fs::write(dir.join("lh.average.avg.area.mgh"), b"nothing").expect("the file");
    for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
        for name in surfaces.iter().map(|s| s.0).chain(["lh.missing"]) {
            let (full, light) = (read(dir, name, false, mode), read(dir, name, true, mode));
            let same = match (&full.0, &light.0) {
                (Ok(Some(a)), Ok(Some(b))) => look::differs(a, b),
                (Ok(None), Ok(None)) => None,
                (Err(a), Err(b)) if a == b => None,
                _ => Some("the answer".to_owned()),
            };
            assert_eq!(same, None, "{name}");
            assert_eq!(
                (full.1, &full.2, &full.3, full.4),
                (light.1, &light.2, &light.3, light.4),
                "{name}"
            );
        }
    }
    // (and the plain one is read without the metric properties)
    let m = read(dir, "lh.plain", true, UpstreamDefects::Fix).0;
    let m = m.expect("read").expect("a surface");
    assert_eq!(m.total_area, 0.0);
}
