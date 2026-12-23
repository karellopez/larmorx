// SPDX-License-Identifier: Apache-2.0
//! fs.io part 33 (`specs/freesurfer-io.md` §142, GCA morphs read as volumes): the defects in both modes, and what the
//! probe does not reach (§143.5): several threads, a grid no memory holds, damaged compressed data.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::Mri;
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
        let d = std::env::temp_dir().join(format!("larmorx-io33-{tag}-{}", std::process::id()));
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

/// A morph's file: its sizes, spacing, each node's original and current position (`(x, y, z)` moved by a rule), then
/// the tags' bytes.
fn morph(
    size: [i32; 3],
    spacing: i32,
    moved: impl Fn([i32; 3]) -> [f32; 3],
    tags: &[u8],
) -> Vec<u8> {
    let mut b = 1.0f32.to_be_bytes().to_vec();
    for n in [size[0], size[1], size[2], spacing] {
        b.extend(n.to_be_bytes());
    }
    b.extend(20.0f32.to_be_bytes());
    for x in 0..size[0] {
        for y in 0..size[1] {
            for z in 0..size[2] {
                let own = [x, y, z].map(|n| (n * 2 + 1) as f32);
                for v in own.into_iter().chain(moved([x, y, z])) {
                    b.extend(v.to_be_bytes());
                }
                for n in [x, y, z] {
                    b.extend(n.to_be_bytes());
                }
            }
        }
    }
    b.extend_from_slice(tags);
    b
}

fn put(d: &Dir, name: &str, b: &[u8]) -> Vec<u8> {
    std::fs::write(d.0.join(name), b).expect("the morph");
    d.name(name)
}

fn read(p: &mut Process, name: &[u8], frame: &str) -> Result<Option<Mri>, Stop> {
    p.mri_read(&[name, frame.as_bytes()].concat(), ftype::UNKNOWN, true)
}

fn values(m: &Mri) -> Vec<f32> {
    let v = m.voxels.as_ref().expect("voxels").as_chunks::<4>().0;
    v.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

/// A smooth warp with a fold in one corner.
fn warp([x, y, z]: [i32; 3]) -> [f32; 3] {
    let fold = if x == 2 && y == 3 { -3.5 } else { 0.0 };
    [
        (2 * x + 1) as f32 + (y * z % 7) as f32 / 16.0 + fold,
        (2 * y + 1) as f32 - (x * x % 5) as f32 / 8.0,
        (2 * z + 1) as f32 + (x + y) as f32 / 32.0,
    ]
}

/// The displacements, then every field but the node coordinates' three: the same on every count of threads, plain and
/// compressed.
#[test]
fn every_field_on_any_threads() {
    let d = Dir::new("threads");
    let b = morph([9, 8, 21], 2, warp, &[]);
    let plain = put(&d, "a.m3d", &b);
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
    z.write_all(&b).expect("compressed");
    let packed = put(&d, "a.m3z", &z.finish().expect("compressed"));
    for f in (-1..=24).filter(|f| !(7..=9).contains(f) && !(11..=12).contains(f)) {
        let frame = if f < 0 {
            String::new()
        } else {
            format!("#{f}")
        };
        let mut first: Option<Vec<f32>> = None;
        for (name, threads) in [(&plain, 1), (&plain, 3), (&packed, 1), (&packed, 4)] {
            let (mut p, _, e) = proc(Fix);
            p.set_io_threads(threads);
            let Some(m) = read(&mut p, name, &frame).expect("no end") else {
                // the logarithm of a volume of 0 (a corner's, a fold's) is not finite: refused
                assert!((21..=22).contains(&f));
                assert!(e.text().contains("nan_inf_check(): Inf at voxel"));
                continue;
            };
            assert_eq!((m.nframes, m.geom.depth), (if f < 0 { 3 } else { 1 }, 21));
            assert_eq!(e.text(), "");
            // (the logarithms' last bits are glibc's or not: GLIBC-07)
            let odd = p
                .notices()
                .as_slice()
                .iter()
                .any(|n| n.defect.id != "GLIBC-07");
            assert!(!odd, "frame {f}");
            let v = values(&m);
            assert!(
                first.as_ref().is_none_or(|w| *w == v),
                "frame {f}, {threads} threads"
            );
            first.get_or_insert(v);
        }
        if f < 0 {
            let v = first.expect("a volume");
            // x fastest: node (2, 3, 1)'s displacement
            let at = (8 + 3) * 9 + 2;
            assert_eq!(v[at], 3.0 / 16.0 - 3.5);
        }
    }
}

/// The node coordinates' frames are not read yet; 11, 12 and those past 24 end the program.
#[test]
fn frames_without_a_field() {
    let d = Dir::new("frames");
    let name = put(&d, "a.m3d", &morph([4, 4, 4], 2, warp, &[]));
    for f in [11, 12, 25] {
        let (mut p, _, e) = proc(Fix);
        let r = read(&mut p, &name, &format!("#{f}"));
        assert_eq!(r.err(), Some(Stop::Exit(252)));
        assert!(
            e.text()
                .contains(&format!("GCAMwriteMRI({f}): unknown which parameter"))
        );
    }
}

/// The node coordinates (frames 7, 8 and 9) of a grid laid over its image voxel by voxel, one node moved outside: each image voxel its own
/// node, that node's voxel the mean of those around it.
#[test]
fn node_coordinates() {
    let d = Dir::new("coordinates");
    // the image's and the atlas's geometries: 4 x 4 x 4 voxels of 1 mm
    let mut tags = 10i32.to_be_bytes().to_vec();
    for _ in 0..2 {
        tags.extend([1i32, 4, 4, 4].into_iter().flat_map(i32::to_be_bytes));
        let g = [
            1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        ];
        tags.extend(g.into_iter().flat_map(f32::to_be_bytes));
        tags.extend([0u8; 512]);
    }
    let own = |p: [i32; 3]| {
        if p == [2, 2, 2] {
            [3.75, 2.0, 2.0]
        } else {
            p.map(|c| c as f32)
        }
    };
    let name = put(&d, "a.m3d", &morph([4, 4, 4], 1, own, &tags));
    let mut kept = Vec::new();
    for f in [7, 8, 9] {
        for threads in [1, 3] {
            let (mut p, _, _) = proc(Reproduce);
            p.set_io_threads(threads);
            let m = read(&mut p, &name, &format!("#{f}"))
                .expect("no end")
                .expect("a volume");
            assert_eq!([m.geom.width, m.geom.height, m.geom.depth], [4, 4, 4]);
            let v = values(&m);
            for (i, v) in v
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != 2 * 21 && *i != 2 * 21 + 1)
            {
                let at = [i % 4, i / 4 % 4, i / 16];
                // (the file's integer coordinates are the nodes' places)
                assert_eq!(*v, at[f - 7] as f32, "frame {f} at {at:?}");
            }
            if threads == 1 {
                kept = v;
            } else {
                assert_eq!(kept, v);
            }
        }
    }
}

/// FS-851: a grid whose nodes no memory holds.
#[test]
fn fs851_a_grid_past_the_memory() {
    let d = Dir::new("large");
    for (size, what) in [
        ([1000, 1000, 1000], "65,71th *"),
        ([2_000_000_000, 1, 1], "61356675th **"),
        ([i32::MAX, 0, 0], "nodes"),
    ] {
        let mut b = 1.0f32.to_be_bytes().to_vec();
        b.extend(size.into_iter().flat_map(i32::to_be_bytes));
        let name = put(&d, "a.m3d", &b);
        for mode in [Fix, Reproduce] {
            let (mut p, _, e) = proc(mode);
            let r = read(&mut p, &name, "");
            if what == "nodes" {
                // the table alone fits: no node, and a volume without rows
                assert!(!noted(&p, "FS-851"));
                continue;
            }
            assert_eq!(r.err(), Some(Stop::Exit(254)));
            assert!(noted(&p, "FS-851"));
            assert!(
                e.text().contains("GCAMalloc: could not allocate "),
                "{}",
                e.text()
            );
        }
    }
}

/// FS-852 (the lines of `SHOW_NEG`, in the nodes' order) and FS-853 (the spacing's cube).
#[test]
fn fs852_and_fs853() {
    let d = Dir::new("negative");
    let name = put(&d, "a.m3d", &morph([5, 5, 5], 2, warp, &[]));
    let (mut p, o, _) = proc(Fix);
    p.env.set(b"SHOW_NEG", b"1");
    p.set_io_threads(4);
    read(&mut p, &name, "").expect("no end").expect("a volume");
    let t = o.text();
    let mut nodes: Vec<&str> = t.lines().filter(|l| l.ends_with("NEGATIVE!")).collect();
    assert!(!nodes.is_empty() && nodes.len().is_multiple_of(2) && noted(&p, "FS-852"));
    // the current positions' two computations name the same nodes, each time in order
    nodes.truncate(nodes.len() / 2);
    assert!(nodes.is_sorted());
    let name = put(&d, "b.m3d", &morph([4, 4, 4], 2000, warp, &[]));
    for (mode, want) in [(Fix, 8e9f32), (Reproduce, 2_000i32.wrapping_pow(3) as f32)] {
        let (mut p, _, _) = proc(mode);
        let m = read(&mut p, &name, "#18").expect("no end");
        assert!(noted(&p, "FS-853"));
        // FreeSurfer's cube wraps to -589,934,592: no original volume is stored then
        assert_eq!(values(&m.expect("a volume"))[21], want);
    }
}

/// FS-854: compressed data damaged after the nodes.
#[test]
fn fs854_damaged_after_the_nodes() {
    let d = Dir::new("damaged");
    let mut labels = 12i32.to_be_bytes().to_vec();
    labels.extend((0..1728).flat_map(|k: i32| k.wrapping_mul(1_640_531_527).to_be_bytes()));
    let b = morph([12, 12, 12], 2, warp, &labels);
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
    z.write_all(&b).expect("compressed");
    let mut z = z.finish().expect("compressed");
    // among the labels, past what zlib decodes at once
    let at = z.len() - 3000;
    z[at] ^= 0xff;
    let name = put(&d, "a.m3z", &z);
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let m = read(&mut p, &name, "").expect("no end");
        assert!(noted(&p, "FS-854"));
        assert_eq!(m.is_some(), mode == Reproduce);
        assert_eq!(
            e.text().contains("the compressed data is damaged"),
            mode == Fix
        );
    }
}
