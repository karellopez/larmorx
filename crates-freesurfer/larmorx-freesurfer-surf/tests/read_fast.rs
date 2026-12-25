// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISread`'s two ways (relay 82 of track D): an ordinary triangle file read all at once
//! (`readfast`) against the records' way (`SurfGlobals::read_by_records`), which is FreeSurfer's
//! step by step and is compared with the official library in `fs_surfio_official.rs`. The whole
//! structures, the messages, the notices, `errno` and the globals must be equal, for `MRISread`
//! and `MRISreadOverAlloc`, in both modes, at one and at several threads: on closed, open, torn,
//! crumpled and joined surfaces, on tags and a transform, and on every file that is not ordinary
//! (which must then not be read at once).

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::readwrite;

struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
    /// A multiple of 1/64 within `span` of 0.
    fn part(&mut self, span: u64) -> f32 {
        self.below(128 * span + 1) as f32 / 64.0 - span as f32
    }
}

#[derive(Clone, Default)]
struct Surface {
    pos: Vec<[f32; 3]>,
    tri: Vec<[i32; 3]>,
    tags: Vec<u8>,
}

impl Surface {
    fn bytes(&self) -> Vec<u8> {
        let mut b = vec![0xff, 0xff, 0xfe];
        b.extend_from_slice(b"created by me on Wed Dec 23 23:00:00 2026\n\n");
        b.extend_from_slice(&(self.pos.len() as i32).to_be_bytes());
        b.extend_from_slice(&(self.tri.len() as i32).to_be_bytes());
        for x in self.pos.iter().flatten() {
            b.extend_from_slice(&x.to_be_bytes());
        }
        for x in self.tri.iter().flatten() {
            b.extend_from_slice(&x.to_be_bytes());
        }
        b.extend_from_slice(&self.tags);
        b
    }

    /// A sheet of `n` by `m` points, heights and shifts seeded; `closed`: its two ends joined
    /// into a tube.
    fn sheet(seed: u64, n: i32, m: i32, closed: bool) -> Surface {
        let mut x = Seeded(seed);
        let mut s = Surface::default();
        for j in 0..m {
            for i in 0..n {
                s.pos.push([
                    i as f32 - 20.0 + x.part(1) / 4.0,
                    j as f32 - 11.0 + x.part(1) / 4.0,
                    x.part(2),
                ]);
            }
        }
        let rows = if closed { m } else { m - 1 };
        for j in 0..rows {
            for i in 0..n - 1 {
                let (a, b) = (j * n + i, ((j + 1) % m) * n + i);
                if x.below(2) == 0 {
                    s.tri.extend([[a, a + 1, b + 1], [a, b + 1, b]]);
                } else {
                    s.tri.extend([[a, a + 1, b], [a + 1, b + 1, b]]);
                }
            }
        }
        s
    }

    /// The faces in another order, some of them turned round.
    fn shuffled(mut self, seed: u64) -> Surface {
        let mut x = Seeded(seed);
        for k in (1..self.tri.len()).rev() {
            self.tri.swap(k, x.below(k as u64 + 1) as usize);
        }
        for t in &mut self.tri {
            t.rotate_left(x.below(3) as usize);
            if x.below(9) == 0 {
                t.swap(0, 1);
            }
        }
        self
    }

    /// A fan: one vertex in `k` faces.
    fn fan(k: i32) -> Surface {
        let mut s = Surface::default();
        s.pos.push([0.5, 0.25, 3.0]);
        for i in 0..k {
            // points of a square's edge, in order
            let (q, r) = (i * 4 / k, (i * 4 % k) as f32 / k as f32);
            let p = [[r, 0.0], [1.0, r], [1.0 - r, 1.0], [0.0, 1.0 - r]][q as usize];
            s.pos.push([p[0] * 8.0 - 4.0, p[1] * 8.0 - 4.0, 0.0]);
        }
        for i in 0..k {
            s.tri.push([0, 1 + i, 1 + (i + 1) % k]);
        }
        s
    }
}

type Answer = (String, Vec<u8>, Vec<u8>, String);

/// One read; how many surfaces were read at once.
fn answer(
    dir: &Path,
    mode: UpstreamDefects,
    threads: usize,
    mult: Option<f64>,
    env: &Environment,
    records: bool,
) -> (Option<larmorx_freesurfer_surf::mris::Mris>, Answer, i32) {
    let mut g = Globals::new(mode);
    g.threads = threads;
    let mut sg = SurfGlobals {
        read_by_records: records,
        ..SurfGlobals::default()
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env,
    };
    let name = "surf/lh.s";
    let r = match mult {
        Some(m) => readwrite::read_over_alloc(&mut g, &mut sg, &mut io, Some(dir), name, m),
        None => readwrite::read(&mut g, &mut sg, &mut io, Some(dir), name, true),
    };
    let (m, end) = match r {
        Ok(m) => (m, String::new()),
        Err(e) => (None, format!("{e:?}")),
    };
    let notices: Vec<String> = g
        .notices
        .as_slice()
        .iter()
        .map(|n| format!("{} {}", n.defect.id, n.detail))
        .collect();
    let state = format!(
        "{notices:?} errno {} gerror {} vnum {} mp {} nbrs {} {:?} {:?}",
        g.errno,
        g.gerror,
        sg.max_vnum_seen,
        sg.mp_calls,
        sg.find_nbrs_calls,
        sg.find_nbrs_use,
        sg.complete_topology_new,
    );
    (m, (end, out, err, state), sg.read_at_once)
}

/// Both ways of a file's bytes; `at_once`: whether it must be read at once.
fn both(what: &str, bytes: &[u8], at_once: bool, xfm: Option<&str>, env: &Environment) {
    let modes = [UpstreamDefects::Reproduce, UpstreamDefects::Fix];
    both_in(&modes, what, bytes, at_once, xfm, env);
}

fn both_in(
    modes: &[UpstreamDefects],
    what: &str,
    bytes: &[u8],
    at_once: bool,
    xfm: Option<&str>,
    env: &Environment,
) {
    let td = tempfile::tempdir().expect("a folder");
    let dir = td.path();
    std::fs::create_dir_all(dir.join("surf")).expect("a folder");
    std::fs::write(dir.join("surf/lh.s"), bytes).expect("the file");
    if let Some(x) = xfm {
        let t = dir.join("mri/transforms");
        std::fs::create_dir_all(&t).expect("a folder");
        std::fs::write(t.join("talairach.xfm"), x).expect("the transform");
    }
    for &mode in modes {
        for mult in [None, Some(1.0), Some(1.1)] {
            let (slow, said, n) = answer(dir, mode, 1, mult, env, true);
            assert_eq!(n, 0, "{what}: the records' way");
            for threads in [1, 3] {
                let (fast, says, n) = answer(dir, mode, threads, mult, env, false);
                let at = format!("{what}, {mode:?}, {mult:?}, {threads} threads");
                assert_eq!(n == 1, at_once, "{at}: read at once");
                assert_eq!(says, said, "{at}: what is printed and left");
                // (a NaN is not equal to itself: such structures by their text)
                assert!(
                    slow == fast || format!("{slow:?}") == format!("{fast:?}"),
                    "{at}: the surfaces differ"
                );
            }
        }
    }
}

fn plain(what: &str, s: &Surface) {
    both(what, &s.bytes(), true, None, &Environment::default());
}

fn other(what: &str, s: &Surface) {
    both(what, &s.bytes(), false, None, &Environment::default());
}

#[test]
fn ordinary_surfaces_are_the_same() {
    plain("a sheet", &Surface::sheet(1, 19, 23, false));
    plain("a tube", &Surface::sheet(2, 9, 31, true));
    let s = Surface::sheet(3, 24, 17, true).shuffled(4);
    plain("a tube, its faces shuffled", &s);
    // enough vertices and faces for several threads
    plain("a large tube", &Surface::sheet(5, 45, 100, true));
    plain(
        "a large shuffled sheet",
        &Surface::sheet(6, 90, 50, false).shuffled(7),
    );

    // torn: a third of the faces gone, the vertices without a face with them
    let mut s = Surface::sheet(8, 21, 21, false);
    let mut x = Seeded(9);
    s.tri.retain(|_| x.below(3) != 0);
    let mut used = vec![false; s.pos.len()];
    for &v in s.tri.iter().flatten() {
        used[v as usize] = true;
    }
    let mut number = vec![0i32; s.pos.len()];
    let mut n = 0;
    for (v, &u) in used.iter().enumerate() {
        number[v] = n;
        n += i32::from(u);
    }
    let mut keep = used.iter();
    s.pos.retain(|_| *keep.next().expect("a flag"));
    for v in s.tri.iter_mut().flatten() {
        *v = number[*v as usize];
    }
    plain("a torn sheet", &s);

    // joined: faces between any vertices (edges of many faces, neighbours without order)
    let mut s = Surface::sheet(10, 12, 12, false);
    let n = s.pos.len() as u64;
    let mut x = Seeded(11);
    for _ in 0..90 {
        let v = [x.below(n), x.below(n), x.below(n)].map(|v| v as i32);
        if v[0] != v[1] && v[1] != v[2] && v[0] != v[2] {
            s.tri.push(v);
        }
    }
    plain("a joined sheet", &s);
    plain("a fan of 200 faces", &Surface::fan(200));
    plain(
        "one face",
        &Surface {
            pos: vec![[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]],
            tri: vec![[0, 1, 2]],
            tags: Vec::new(),
        },
    );
    // two vertices at one place: a face without area
    let mut s = Surface::sheet(13, 8, 9, false);
    let v = s.tri[40];
    s.pos[v[1] as usize] = s.pos[v[0] as usize];
    plain("a face without area", &s);
    // a flat sheet on whole numbers: zeros of both signs in its products
    let mut s = Surface::sheet(12, 14, 9, false);
    for p in &mut s.pos {
        *p = [p[0].round(), p[1].round(), 0.0];
    }
    plain("a flat sheet", &s);
}

#[test]
fn tags_and_a_transform_are_the_same() {
    let s = Surface::sheet(21, 11, 13, true);
    let geometry = b"valid = 1  # volume info valid\nfilename = ../mri/filled.mgz\nvolume = 256 256 256\n\
        voxelsize = 1.0 1.0 1.5\nxras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\n\
        cras   = 3.5 -17.25 4.0\n";
    let tag = |n: i32, body: &[u8]| {
        let mut b = n.to_be_bytes().to_vec();
        b.extend_from_slice(body);
        b
    };
    let line = |t: &str| {
        let mut b = (t.len() as i64 + 1).to_be_bytes().to_vec();
        b.extend_from_slice(t.as_bytes());
        b.push(0);
        tag(3, &b)
    };
    let real = |x: i32| tag(2, &x.to_be_bytes());
    let xfm = "MNI Transform File\n% a comment\n\nTransform_Type = Linear;\nLinear_Transform =\n\
        1.05 0.01 -0.02 1.5\n0.02 1.1 0.03 -20.25\n-0.01 0.04 0.98 7.0;\n";
    let env = Environment::default();
    for (what, tags) in [
        ("tkregister space", [real(0), tag(20, geometry)].concat()),
        ("scanner space", [real(1), tag(20, geometry)].concat()),
        ("scanner space without a geometry", real(1)),
        (
            "command lines",
            [
                real(0),
                tag(20, geometry),
                line("mris_smooth -n 3 a b"),
                line("mris_inflate b c"),
            ]
            .concat(),
        ),
        ("an unknown tag", tag(77, &4i64.to_be_bytes())),
    ] {
        let t = Surface { tags, ..s.clone() };
        both(what, &t.bytes(), true, None, &env);
        both(what, &t.bytes(), true, Some(xfm), &env);
        both(what, &t.bytes(), true, Some("not a transform\n"), &env);
    }
}

#[test]
fn other_files_go_the_records_way() {
    let s = Surface::sheet(31, 8, 9, false);
    let with = |f: &dyn Fn(&mut Surface)| {
        let mut t = s.clone();
        f(&mut t);
        t
    };
    other(
        "a face with a vertex twice",
        &with(&|t| t.tri[5][1] = t.tri[5][0]),
    );
    other("a vertex number outside", &with(&|t| t.tri[5][1] = 72));
    other("a negative vertex number", &with(&|t| t.tri[5][1] = -1));
    other(
        "a vertex of no face",
        &with(&|t| t.pos.push([1.0, 2.0, 3.0])),
    );
    other("a vertex too far", &with(&|t| t.pos[7][1] = 10000.5));
    other(
        "a NaN",
        &with(&|t| t.pos[7][2] = f32::from_bits(0x7fc0_1234)),
    );
    other(
        "every x 0",
        &with(&|t| t.pos.iter_mut().for_each(|p| p[0] = 0.0)),
    );
    other("a vertex in 300 faces", &Surface::fan(300));
    other("no face", &with(&|t| t.tri.clear()));
    // two faces back to back: normals without length, which FreeSurfer moves
    let back = Surface {
        pos: vec![[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]],
        tri: vec![[0, 1, 2], [0, 2, 1]],
        tags: Vec::new(),
    };
    other("two faces back to back", &back);
    // a search with more than 1,024 neighbours: two hubs of 254 faces each round a third
    let mut wide = Surface::fan(250);
    let rim = wide.pos.len() as i32;
    for k in 0..8 {
        let base = wide.pos.len() as i32;
        let hub = 1 + k * 30;
        for i in 0..220 {
            let p = wide.pos[hub as usize];
            wide.pos.push([
                p[0] + i as f32 / 16.0,
                p[1] + (i % 7) as f32,
                1.0 + k as f32,
            ]);
        }
        for i in 0..219 {
            wide.tri.push([hub, base + i, base + i + 1]);
        }
    }
    assert!(rim == 251 && wide.pos.len() > 1900);
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        let td = tempfile::tempdir().expect("a folder");
        std::fs::create_dir_all(td.path().join("surf")).expect("a folder");
        std::fs::write(td.path().join("surf/lh.s"), wide.bytes()).expect("the file");
        let env = Environment::default();
        let (a, said, _) = answer(td.path(), mode, 1, None, &env, true);
        let (b, says, n) = answer(td.path(), mode, 2, None, &env, false);
        assert_eq!(n, 0, "too many neighbours: not read at once");
        assert_eq!(said, says);
        assert!(a == b);
    }

    let whole = s.bytes();
    let env = Environment::default();
    assert_eq!(whole[3 + 41..3 + 44], *b"\n\n\0", "the header's end");
    both(
        "a file cut in its faces",
        &whole[..whole.len() - 30],
        false,
        None,
        &env,
    );
    both("a file cut in its header", &whole[..40], false, None, &env);
    // (with `reproduce` the bytes after the line's first 199 are the counts: two thousand million)
    let mut long = vec![0xff, 0xff, 0xfe];
    long.extend_from_slice(&[b'x'; 230]);
    long.extend_from_slice(&whole[3 + 42..]);
    both_in(
        &[UpstreamDefects::Fix],
        "a creator's line of 230 bytes",
        &long,
        true,
        None,
        &env,
    );
    // without the creator's line, as this variable says
    let short = [&whole[..3], &whole[3 + 44..]].concat();
    let noextra = Environment::from_pairs(vec![(
        "TRIANGULARSURFACE_NOEXTRA_READ".to_owned(),
        "1".to_owned(),
    )]);
    both("no creator's line", &short, false, None, &noextra);
    for name in [
        "mrisCompleteTopology_new",
        "MRISfindNeighborsAtVertex_new",
        "FREESURFER_OLD_MRIScomputeMetricProperties",
        "FS_FASTER_MP",
    ] {
        let env = Environment::from_pairs(vec![(name.to_owned(), "1".to_owned())]);
        both(name, &whole, false, None, &env);
    }
}
