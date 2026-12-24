// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIScomputeMetricProperties`' two ways (relay 82 of track D): without a copy (`metricfast`)
//! against the copy's (`SurfGlobals::metric_by_copy`), which is FreeSurfer's step by step and is
//! compared with the official library in `fs_surfio_official.rs`. The whole surfaces, the messages,
//! the notices and the globals must be equal at one and at several threads: for every status, for
//! neighbourhoods of 1 to 3 hops and for one reset to fewer than it knows, call after call with the
//! vertices moved in between, and for the surfaces that take the copy's way.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{mp, nbhd, readwrite};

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

/// A tube around the origin's axis of `n` by `m` points, crumpled, as a triangle file's bytes.
fn tube(seed: u64, n: i32, m: i32) -> Vec<u8> {
    let mut x = Seeded(seed);
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by me on Thu Dec 24 01:30:00 2026\n\n");
    b.extend_from_slice(&(n * m).to_be_bytes());
    b.extend_from_slice(&(2 * (n - 1) * m).to_be_bytes());
    for j in 0..m {
        let (side, t) = (j * 4 / m, (j * 4 % m) as f32 / m as f32);
        let c = [[t, 0.0], [1.0, t], [1.0 - t, 1.0], [0.0, 1.0 - t]][side as usize];
        let r = m as f32 / 3.0;
        for i in 0..n {
            for v in [
                i as f32 - n as f32 / 2.0 + x.part(1) / 3.0,
                (c[0] - 0.5) * r + x.part(1) / 2.0,
                (c[1] - 0.5) * r + x.part(1) / 2.0,
            ] {
                b.extend_from_slice(&v.to_be_bytes());
            }
        }
    }
    for j in 0..m {
        for i in 0..n - 1 {
            let (a, d) = (j * n + i, ((j + 1) % m) * n + i);
            for v in [a, a + 1, d + 1, a, d + 1, d] {
                b.extend_from_slice(&v.to_be_bytes());
            }
        }
    }
    b
}

/// What a case does to its surface before the calls.
type Change<'a> = &'a dyn Fn(&mut Mris);

struct Case<'a> {
    what: &'a str,
    file: &'a [u8],
    status: MrisStatus,
    /// The hops the neighbourhood is grown to, then reset to.
    hops: (i32, i32),
    change: Change<'a>,
    at_once: bool,
}

/// Three calls, the vertices moved between them; what was said and left, how many were at once.
fn calls(c: &Case, threads: usize, copy: bool, mode: UpstreamDefects) -> (Mris, String, i32) {
    let td = tempfile::tempdir().expect("a folder");
    std::fs::write(td.path().join("lh.s"), c.file).expect("the file");
    let mut g = Globals::new(mode);
    g.threads = threads;
    let env = Environment::default();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let mut sg = SurfGlobals::default();
    let mut m = readwrite::read_over_alloc(&mut g, &mut sg, &mut io, Some(td.path()), "lh.s", 1.0)
        .expect("no exit")
        .expect("a surface");
    nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut m, c.hops.0)
        .expect("grown");
    nbhd::reset_neighborhood_size(&mut g, &mut io, &mut m, c.hops.1).expect("reset");
    m.status = c.status;
    m.radius = 7.25;
    (c.change)(&mut m);
    sg.metric_by_copy = copy;
    let before = sg.metric_at_once;
    let mut x = Seeded(5);
    for k in 0..3 {
        if let Err(e) = mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut m) {
            out.extend_from_slice(format!("{e:?}").as_bytes());
            break;
        }
        for v in m.vertices.as_mut().expect("made") {
            v.x += x.part(1) / 8.0;
            v.y += x.part(1) / 8.0;
            v.z += x.part(1) / 8.0;
            if k == 1 && x.below(3) == 0 {
                v.origarea = -1.0;
            }
        }
    }
    let notices: Vec<String> = g
        .notices
        .as_slice()
        .iter()
        .map(|n| format!("{} {}", n.defect.id, n.detail))
        .collect();
    let said = format!(
        "{} {} {notices:?} errno {} mp {}",
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&err),
        g.errno,
        sg.mp_calls,
    );
    (m, said, sg.metric_at_once - before)
}

fn same(c: &Case) {
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        let (slow, said, n) = calls(c, 1, true, mode);
        assert_eq!(n, 0);
        for threads in [1, 3] {
            let (fast, says, n) = calls(c, threads, false, mode);
            let at = format!("{}, {:?}, {threads} threads, {mode:?}", c.what, c.status);
            assert_eq!(n, if c.at_once { 3 } else { 0 }, "{at}: at once");
            assert_eq!(says, said, "{at}: what is said and left");
            assert!(
                slow == fast || format!("{slow:?}") == format!("{fast:?}"),
                "{at}: the surfaces differ"
            );
        }
    }
}

#[test]
fn both_ways_give_the_same_properties() {
    let small = tube(1, 15, 22);
    for s in 0..10 {
        let status = MrisStatus(s);
        for hops in [(1, 1), (3, 3), (3, 1), (2, 2)] {
            same(&Case {
                what: "a tube",
                file: &small,
                status,
                hops,
                change: &|_| (),
                at_once: status != MrisStatus::PLANE,
            });
        }
    }
    // several threads' share of vertices and of faces
    let large = tube(2, 70, 64);
    for s in [MrisStatus::SURFACE, MrisStatus::SPHERE] {
        same(&Case {
            what: "a large tube",
            file: &large,
            status: s,
            hops: (3, 2),
            change: &|_| (),
            at_once: true,
        });
    }
    // original areas still to be computed, distances freed or never made
    same(&Case {
        what: "deferred areas",
        file: &small,
        status: MrisStatus::ELLIPSOID,
        hops: (2, 2),
        change: &|m| {
            larmorx_freesurfer_surf::facenorm::defer_set_face_norms(m);
            larmorx_freesurfer_surf::dist::free_dists_but_not_orig(m);
            m.dist_storage.as_mut().expect("made")[3] = None;
        },
        at_once: true,
    });
}

#[test]
fn other_surfaces_take_the_copy() {
    let file = tube(3, 11, 14);
    let nan = f32::from_bits(0x7fc0_0021);
    let changes: [(&str, Change); 8] = [
        ("a ripped vertex", &|m| m.vertex_mut(30).ripflag = 1),
        ("a ripped face", &|m| m.face_mut(12).ripflag = 1),
        ("a NaN white coordinate", &|m| m.vertex_mut(9).whitey = nan),
        ("a NaN radius", &|m| m.radius = f64::NAN),
        ("a far vertex", &|m| m.vertex_mut(9).x = 3e7),
        ("faces out of order", &|m| {
            let t = m.topology_mut(40);
            t.f.as_mut().expect("faces").swap(0, 1);
            t.n.as_mut().expect("corners").swap(0, 1);
        }),
        ("every x 0", &|m| {
            for v in m.vertices.as_mut().expect("made") {
                v.x = 0.0;
            }
        }),
        ("every vertex at one place", &|m| {
            for v in m.vertices.as_mut().expect("made") {
                (v.x, v.y, v.z) = (1.0, 2.0, 3.0);
            }
        }),
    ];
    for (what, change) in changes {
        for status in [MrisStatus::SURFACE, MrisStatus::SPHERE] {
            let c = Case {
                what,
                file: &file,
                status,
                hops: (2, 1),
                change,
                at_once: false,
            };
            // (those the first call's moves heal are served from the second call on)
            let heals = what == "every x 0" || what.starts_with("every vertex");
            for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
                let (slow, said, _) = calls(&c, 1, true, mode);
                let (fast, says, n) = calls(&c, 3, false, mode);
                assert_eq!(n, if heals { 2 } else { 0 }, "{what}");
                assert_eq!(says, said, "{what}");
                assert!(
                    slow == fast || format!("{slow:?}") == format!("{fast:?}"),
                    "{what}"
                );
            }
        }
    }
}
