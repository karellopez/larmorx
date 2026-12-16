// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! fs.deform's `extract` (relay 64 of track C): the extraction made in the input's own arrays
//! (`extract_marked_vertices_owned`, `extract_main_component_owned`) gives the surface FreeSurfer's
//! copy gives (`extract_marked_vertices`, `extract_main_component`), field by field, on small
//! surfaces read from binary triangle files: marks that keep vertices in the middle and drop the
//! first and the last, none, all; the main component of several pieces (a lone vertex, two
//! tetrahedra, a strip, an octahedron), with the same messages in both modes. The program's
//! outputs against FreeSurfer's own are `mris_extract_main_component`'s golden test.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_deform::extract::{
    Extracted, extract_main_component, extract_main_component_owned, extract_marked_vertices,
    extract_marked_vertices_owned,
};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::readwrite;

const TETRA: [[i32; 3]; 4] = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
const OCTA: [[i32; 3]; 8] = [
    [0, 2, 1],
    [0, 3, 2],
    [0, 4, 3],
    [0, 1, 4],
    [5, 1, 2],
    [5, 2, 3],
    [5, 3, 4],
    [5, 4, 1],
];

/// A lone vertex, a tetrahedron, a strip of two triangles, an octahedron, another tetrahedron.
fn pieces() -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let mut v = vec![[0, 0, 0]];
    let mut f = Vec::new();
    let mut add = |pts: &[[i32; 3]], tris: &[[i32; 3]], v: &mut Vec<[i32; 3]>| {
        let base = v.len() as i32;
        v.extend_from_slice(pts);
        for t in tris {
            f.push([base + t[0], base + t[1], base + t[2]]);
        }
    };
    add(
        &[[10, 0, 0], [12, 0, 0], [10, 2, 0], [10, 0, 2]],
        &TETRA,
        &mut v,
    );
    add(
        &[[0, 10, 0], [2, 10, 0], [0, 12, 0], [2, 12, 1]],
        &[[0, 1, 2], [1, 3, 2]],
        &mut v,
    );
    add(
        &[
            [20, 20, 22],
            [22, 20, 20],
            [20, 22, 20],
            [18, 20, 20],
            [20, 18, 20],
            [20, 20, 18],
        ],
        &OCTA,
        &mut v,
    );
    add(
        &[[-10, 0, 0], [-8, 0, 0], [-10, 2, 0], [-10, 0, 2]],
        &TETRA,
        &mut v,
    );
    (v, f)
}

fn triangle_file(v: &[[i32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by me on Wed Dec 16 09:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    for p in v {
        for &c in p {
            b.extend_from_slice(&(c as f32).to_be_bytes());
        }
    }
    for q in f {
        for &x in q {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

struct Run {
    g: Globals,
    sg: SurfGlobals,
    env: Environment,
    out: Vec<u8>,
    err: Vec<u8>,
}

impl Run {
    fn new(mode: UpstreamDefects) -> Run {
        Run {
            g: Globals::new(mode),
            sg: SurfGlobals::default(),
            env: Environment::default(),
            out: Vec::new(),
            err: Vec::new(),
        }
    }

    fn read(&mut self, dir: &std::path::Path) -> Mris {
        let mut io = Io {
            out: &mut self.out,
            err: &mut self.err,
            env: &self.env,
        };
        readwrite::read(
            &mut self.g,
            &mut self.sg,
            &mut io,
            Some(dir),
            "lh.pieces",
            true,
        )
        .expect("no fatal error")
        .expect("a surface")
    }
}

fn folder() -> tempfile::TempDir {
    let (v, f) = pieces();
    let td = tempfile::tempdir().expect("a folder");
    std::fs::write(td.path().join("lh.pieces"), triangle_file(&v, &f)).expect("the file");
    td
}

#[test]
fn the_owned_extraction_is_the_copy() {
    let td = folder();
    let n = 19;
    let patterns: [&dyn Fn(usize) -> bool; 4] = [
        &|vno| vno == 0 || vno == n - 1 || vno % 3 == 1,
        &|_| false,
        &|_| true,
        &|vno| (5..9).contains(&vno),
    ];
    for (k, marked) in patterns.iter().enumerate() {
        let mut a = Run::new(UpstreamDefects::Fix);
        let mut ma = a.read(td.path());
        let mut b = Run::new(UpstreamDefects::Fix);
        let mut mb = b.read(td.path());
        assert_eq!(ma.nvertices as usize, n);
        for vno in 0..n {
            ma.vertex_mut(vno).marked = i16::from(marked(vno));
            mb.vertex_mut(vno).marked = i16::from(marked(vno));
        }
        let copy = {
            let mut io = Io {
                out: &mut a.out,
                err: &mut a.err,
                env: &a.env,
            };
            extract_marked_vertices(&mut a.g, &mut a.sg, &mut io, &ma).expect("no fatal error")
        };
        let owned = {
            let mut io = Io {
                out: &mut b.out,
                err: &mut b.err,
                env: &b.env,
            };
            extract_marked_vertices_owned(&mut b.g, &mut b.sg, &mut io, mb).expect("no fatal error")
        };
        assert!(copy == owned, "pattern {k}: the surfaces differ");
        assert_eq!((a.out, a.err), (b.out, b.err), "pattern {k}");
    }
}

#[test]
fn the_owned_main_component_is_the_copy() {
    let td = folder();
    for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
        let mut a = Run::new(mode);
        let mut ma = a.read(td.path());
        let mut b = Run::new(mode);
        let mb = b.read(td.path());
        let copy = {
            let mut io = Io {
                out: &mut a.out,
                err: &mut a.err,
                env: &a.env,
            };
            match extract_main_component(&mut a.g, &mut a.sg, &mut io, &mut ma, false, true, None)
                .expect("no fatal error")
            {
                Extracted::New(m) => *m,
                Extracted::Same => panic!("extracted"),
            }
        };
        let mut count = 0;
        let owned = {
            let mut io = Io {
                out: &mut b.out,
                err: &mut b.err,
                env: &b.env,
            };
            extract_main_component_owned(&mut b.g, &mut b.sg, &mut io, mb, true, Some(&mut count))
                .expect("no fatal error")
        };
        assert!(copy == owned, "{mode:?}: the surfaces differ");
        assert_eq!(count, 5);
        assert_eq!(owned.nvertices, 6, "the octahedron");
        assert_eq!(owned.nfaces, 8);
        let err = String::from_utf8_lossy(&b.err).into_owned();
        assert!(
            err.contains("\n5 components have been found\nkeeping component #4 with 6 vertices")
        );
        assert_eq!((a.out, a.err), (b.out, b.err), "{mode:?}");
    }
}
