// SPDX-License-Identifier: Apache-2.0
//! fs.io parts 34, 36, 38 and 39 (`specs/freesurfer-io.md` §144 to §158, transforms and GCA morphs): the defects in both
//! modes, and what the probe does not reach (§159.5): several threads, every vector width, a morph larger than a piece of
//! its file, files that cannot be written.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::morphs::GcaMorph;
use larmorx_fs_core::io::transform::{Map, Sample, Transform};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Environment, Process, Stop};

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("buffer").extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Buf {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("buffer")).into_owned()
    }
}

fn proc(mode: UpstreamDefects) -> (Process, Buf, Buf) {
    let (o, e) = (Buf::default(), Buf::default());
    let p = Process::new(
        Environment::new(),
        mode,
        Box::new(o.clone()),
        Box::new(e.clone()),
    );
    (p, o, e)
}

fn noted(p: &Process, id: &str) -> bool {
    p.notices().as_slice().iter().any(|n| n.defect.id == id)
}

/// A folder of the test's own.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("larmorx-io34-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn name(&self, n: &str) -> Vec<u8> {
        format!("{}/{n}", self.0.to_string_lossy()).into_bytes()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A morph's file: `size` nodes, `spacing` voxels apart in the atlas, over an image of `image` voxels of 1 mm; each node's
/// place in the image from its place in the atlas by a rule.
fn morph(
    d: &Dir,
    size: [i32; 3],
    spacing: i32,
    image: [i32; 3],
    moved: impl Fn([i32; 3]) -> [f32; 3],
) -> Vec<u8> {
    let mut b = 1.0f32.to_be_bytes().to_vec();
    for n in [size[0], size[1], size[2], spacing] {
        b.extend(n.to_be_bytes());
    }
    b.extend(20.0f32.to_be_bytes());
    for x in 0..size[0] {
        for y in 0..size[1] {
            for z in 0..size[2] {
                let own = [x, y, z].map(|n| n * spacing);
                for v in own.map(|v| v as f32).into_iter().chain(moved(own)) {
                    b.extend(v.to_be_bytes());
                }
                for n in [x, y, z] {
                    b.extend(n.to_be_bytes());
                }
            }
        }
    }
    b.extend(10i32.to_be_bytes());
    for e in [image, size.map(|n| n * spacing)] {
        b.extend([1, e[0], e[1], e[2]].into_iter().flat_map(i32::to_be_bytes));
        let g = [
            1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        ];
        b.extend(g.into_iter().flat_map(f32::to_be_bytes));
        b.extend([0u8; 512]);
    }
    std::fs::write(d.0.join("a.m3d"), b).expect("the morph");
    d.name("a.m3d")
}

/// A volume of small whole numbers.
fn volume(p: &mut Process, n: [i32; 3], kind: i32, frames: i32) -> Mri {
    let mut m = p
        .mri_alloc_sequence(n[0], n[1], n[2], kind, frames)
        .expect("a volume");
    for f in 0..frames {
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let v = ((x * 7 + y * 13 + z * 29 + f * 5) % 97) as f32;
                    p.mri_set_vox_val(&mut m, x, y, z, f, v, 0)
                        .expect("a voxel");
                }
            }
        }
    }
    m
}

fn new(v: Result<VolOut, Stop>) -> Mri {
    match v.expect("no end") {
        VolOut::New(m) => m,
        _ => panic!("a new volume"),
    }
}

fn read(p: &mut Process, name: &[u8]) -> Transform {
    p.transform_read(name)
        .expect("no end")
        .expect("a transform")
}

fn morph_of(t: &Transform) -> &GcaMorph {
    match &t.map {
        Map::Morph(g) => g,
        Map::Array(_) => panic!("a morph"),
    }
}

/// A smooth warp with a node lost here and there.
fn warp([x, y, z]: [i32; 3]) -> [f32; 3] {
    [
        x as f32 * 0.9 + (y * z % 7) as f32 / 16.0,
        y as f32 * 1.1 - (x % 5) as f32 / 8.0,
        z as f32 + (x + y) as f32 / 32.0,
    ]
}

/// Every resampling through a morph, its inverse and its files: the same on every count of threads and every width of
/// vectors.
#[test]
fn any_threads_any_width() {
    use larmorx_core::wide::{Width, limit};
    let d = Dir::new("threads");
    let n = [24, 26, 22];
    let name = morph(&d, [13, 12, 11], 2, n, warp);
    let mut first: Option<Vec<Vec<u8>>> = None;
    for (threads, width) in [
        (1, Width::Avx512),
        (3, Width::Avx512),
        (2, Width::Avx2),
        (4, Width::Ordinary),
    ] {
        limit(width);
        let (mut p, _, _) = proc(Reproduce);
        p.set_io_threads(threads);
        let mut t = read(&mut p, &name);
        let mut all = Vec::new();
        for kind in [types::UCHAR, types::SHORT, types::FLOAT] {
            let mut src = volume(&mut p, n, kind, 2);
            for v in [
                p.transform_apply(&mut t, &mut src),
                p.transform_apply_type(&mut t, &mut src, None, 0),
                p.transform_density_map(&mut t, &mut src),
                p.transform_apply_inverse_type(&mut t, &mut src, None, 1),
                p.transform_apply_inverse(&mut t, &mut src),
            ] {
                let m = new(v);
                assert!(m.voxels.as_ref().is_some_and(|v| v.iter().any(|&b| b != 0)));
                all.push(m.voxels.unwrap_or_default());
            }
        }
        for file in ["o.m3z", "o.m3d", "o.mgz"] {
            let to = d.name(file);
            assert_eq!(p.transform_write(&mut t, &to), Ok(0));
            let again = read(&mut p, &to);
            let (a, b) = (morph_of(&t), morph_of(&again));
            assert_eq!(a.len(), b.len());
            for i in 0..a.len() {
                let (a, b) = (a.node(i), b.node(i));
                assert_eq!(
                    (a.now, a.coordinates),
                    (b.now, b.coordinates),
                    "{file} node {i}"
                );
            }
        }
        all.push(std::fs::read(d.0.join("o.m3d")).expect("the morph written"));
        assert!(
            first.as_ref().is_none_or(|f| *f == all),
            "{threads} threads, {width:?}"
        );
        first.get_or_insert(all);
    }
    limit(Width::Avx512);
}

/// A compressed morph of more than a megabyte, written quickly by default: the same data as FreeSurfer's.
#[test]
fn a_large_morph_written() {
    let d = Dir::new("large");
    let name = morph(&d, [34, 33, 32], 1, [34, 33, 32], warp);
    let mut kept: Option<Vec<u8>> = None;
    for (mode, threads) in [(Fix, 1), (Fix, 3), (Reproduce, 2)] {
        let (mut p, o, _) = proc(mode);
        p.set_io_threads(threads);
        let mut t = read(&mut p, &name);
        let to = d.name("o.m3z");
        assert_eq!(p.transform_write(&mut t, &to), Ok(0));
        assert!(o.text().contains("GCAMwrite("));
        let packed = std::fs::read(d.0.join("o.m3z")).expect("the morph written");
        let mut data = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::MultiGzDecoder::new(&packed[..]),
            &mut data,
        )
        .expect("compressed data");
        assert_eq!(data.len(), 24 + 34 * 33 * 32 * 40 + 4 + 2 * 588 + 8 + 4);
        assert!(kept.as_ref().is_none_or(|k| *k == data));
        kept.get_or_insert(data);
    }
}

/// FS-856: a morph's writer that fails; the status 0 with `reproduce`.
#[test]
fn fs856_a_writer_that_fails() {
    let d = Dir::new("fails");
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let mut m = volume(&mut p, [4, 4, 4], types::FLOAT, 3);
        let nowhere = d.name("none/o.m3z");
        let r = p.mri_write_type(&mut m, &nowhere, 29, -1).expect("no end");
        assert_eq!(r, if mode == Fix { -4 } else { 0 });
        assert!(noted(&p, "FS-856") && e.text().contains("could not open file"));
        let other = d.name("o.txt");
        let r = p.mri_write_type(&mut m, &other, 29, -1).expect("no end");
        assert_eq!(r, if mode == Fix { -4 } else { 0 });
        assert_eq!(e.text().contains("wrote nothing"), mode == Fix);
        assert!(!d.0.join("o.txt").exists());
    }
}

/// FS-932: the source's first slice, lost by FreeSurfer.
#[test]
fn fs932_the_first_slice() {
    let d = Dir::new("slice");
    let n = [6, 6, 6];
    let name = morph(&d, n, 1, n, |p| p.map(|v| v as f32));
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut src = volume(&mut p, n, types::UCHAR, 1);
        let mut t = read(&mut p, &name);
        let m = new(p.transform_apply(&mut t, &mut src));
        let (a, b) = (m.voxels.expect("voxels"), src.voxels.expect("voxels"));
        assert_eq!(a[36..], b[36..]);
        assert_eq!(a[..36] == b[..36], mode == Fix);
        assert!(noted(&p, "FS-932"));
    }
}

/// FS-857, FS-861 and FS-862: a spacing of 0, a morph without nodes, a nearest index sample past the last voxel.
#[test]
fn fs857_fs861_fs862_the_samplers() {
    let d = Dir::new("samplers");
    for (size, spacing, id) in [([3, 3, 3], 0, "FS-857"), ([0, 3, 3], 1, "FS-861")] {
        let name = morph(&d, size, spacing, [3; 3], |p| p.map(|v| v as f32 + 1.0));
        for mode in [Fix, Reproduce] {
            let (mut p, _, _) = proc(mode);
            let mut t = read(&mut p, &name);
            let r = p.transform_sample_inverse(&mut t, [1, 1, 1]);
            assert_eq!(r.err(), Some(Stop::Exit(252)));
            assert!(noted(&p, id));
        }
    }
    let name = morph(&d, [5, 5, 5], 1, [5; 3], |p| p.map(|v| v as f32));
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut t = read(&mut p, &name);
        let like = p
            .mri_alloc_header(5, 5, 5, types::UCHAR, 1)
            .expect("a header");
        assert_eq!(p.transform_invert(&mut t, Some(&like)), Ok(0));
        let near = p.transform_sample(&mut t, [4.75, 1.0, 1.0], Sample::Nearest);
        // the last voxel, or the next row's first
        let want = if mode == Fix {
            [4.0, 1.0, 1.0]
        } else {
            [0.0, 2.0, 1.0]
        };
        assert_eq!(near, Ok((0, Some(want))));
        assert!(noted(&p, "FS-862"));
    }
}

/// FS-875: a morph's copy holds its inverse and its affine by default.
#[test]
fn fs875_a_copy() {
    let d = Dir::new("copy");
    let name = morph(&d, [5, 5, 5], 1, [5; 3], |p| p.map(|v| v as f32));
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut t = read(&mut p, &name);
        let like = p
            .mri_alloc_header(5, 5, 5, types::UCHAR, 1)
            .expect("a header");
        assert_eq!(p.transform_invert(&mut t, Some(&like)), Ok(0));
        let c = p.transform_copy(&t).expect("no end").expect("a copy");
        assert_eq!(morph_of(&c).index().is_some(), mode == Fix);
        assert!(noted(&p, "FS-875"));
    }
}

/// An identity morph inverted in place maps each voxel to itself, and twice composed with another gives that one.
#[test]
fn inverted_and_composed() {
    let d = Dir::new("composed");
    let n = [5, 6, 7];
    let name = morph(&d, n, 1, n, |p| p.map(|v| v as f32));
    let (mut p, _, _) = proc(Reproduce);
    let mut t = read(&mut p, &name);
    let like = p.transform_src_geometry(&t).expect("a geometry");
    let mut m = p
        .mri_alloc_header(n[0], n[1], n[2], types::UCHAR, 1)
        .expect("a header");
    p.copy_vol_geom_to_mri(&mut m, &like);
    assert_eq!(p.transform_invert(&mut t, Some(&m)), Ok(0));
    p.transform_invert_replace(&mut t, None).expect("no end");
    let g = morph_of(&t);
    assert_eq!((g.len(), g.spacing), (210, 1));
    for i in 0..g.len() {
        let v = g.node(i);
        // (a node without a position, the first, is filled from those around it)
        if i > 0 {
            assert_eq!(v.now, v.orig, "node {i}");
        }
    }
    let one = read(&mut p, &name);
    let all = p
        .transform_concat(&mut [one.clone(), one])
        .expect("no end")
        .expect("a composition");
    let g = morph_of(&all);
    for i in 1..g.len() {
        let v = g.node(i);
        assert!(
            v.invalid == 2 || v.now == v.coordinates.map(f64::from),
            "node {i}"
        );
    }
}
