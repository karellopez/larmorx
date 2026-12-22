// SPDX-License-Identifier: Apache-2.0
//! Volumes of more than a megabyte read and written on several threads: the volume, the messages, `errno`,
//! the notices and the files' bytes are those of one thread, for every type, byte order and scale, for whole
//! files and for damaged ones, in both modes.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Environment, Process};

/// The counts of threads compared with one (a debug build, ten times slower, takes one of them).
const COUNTS: &[usize] = if cfg!(debug_assertions) {
    &[3]
} else {
    &[2, 5]
};

/// The program's own streams, both in one.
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

struct Draw(u64);

impl Draw {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
}

/// A folder of the test's own.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("larmorx-threads-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn name(&self, n: &str) -> Vec<u8> {
        self.0.join(n).to_string_lossy().into_owned().into_bytes()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a call left: its answer, and everything it said.
fn call<T: std::fmt::Debug>(
    mode: UpstreamDefects,
    threads: usize,
    run: impl Fn(&mut Process) -> T,
) -> (T, String) {
    let out = Buf::default();
    let mut p = Process::new(
        Environment::new(),
        mode,
        Box::new(out.clone()),
        Box::new(out.clone()),
    );
    p.set_io_threads(threads);
    let r = run(&mut p);
    let notes = p.take_notices();
    let said = String::from_utf8_lossy(&out.0.lock().expect("buffer")).into_owned();
    (r, format!("{said}|{}|{notes:?}", p.errno))
}

/// A volume read on one thread and on [`COUNTS`], and its header: the same; the volume of one.
fn read_alike(mode: UpstreamDefects, name: &[u8], frame: Option<i32>, what: &str) -> Option<Mri> {
    if frame.is_none() {
        let head = |threads| {
            let (m, said) = call(mode, threads, |p| p.mri_read_header(name, ftype::UNKNOWN));
            format!("{m:?} {said}")
        };
        let one = head(1);
        for &threads in COUNTS {
            assert_eq!(head(threads), one, "{what}: the header");
        }
    }
    let read = |threads| {
        call(mode, threads, |p| match frame {
            None => p.mri_read(name, ftype::UNKNOWN, true),
            Some(f) => p.mgh_read(name, true, f),
        })
    };
    let (one, said) = read(1);
    for &threads in COUNTS {
        let (many, says) = read(threads);
        // a NaN is not equal to itself: the bytes are compared
        let voxels = |m: &Result<Option<Mri>, _>| {
            m.as_ref()
                .ok()
                .and_then(|m| m.as_ref().map(|m| m.voxels.clone()))
        };
        assert!(voxels(&many) == voxels(&one), "{what}: the voxels");
        assert_eq!(says, said, "{what}");
        let rest = |m: Result<Option<Mri>, _>| {
            m.map(|m| m.map(|m| format!("{:?}", Mri { voxels: None, ..m })))
        };
        assert_eq!(
            format!("{:?}", rest(many)),
            format!("{:?}", rest(one.clone()))
        );
    }
    one.expect("no end")
}

fn volume(r: &mut Draw, kind: i32, extent: [i32; 3], frames: i32) -> Mri {
    let mut p = Process::silent(Environment::new(), Fix);
    let [w, h, d] = extent;
    let mut m = p
        .mri_alloc_sequence(w, h, d, kind, frames)
        .expect("a volume");
    let v = m.voxels.as_mut().expect("voxels");
    let n = v.len();
    let mut i = 0;
    while i < n {
        let end = (i + 1 + r.below(30_000)).min(n);
        let most = [1, 7, 256][r.below(3)];
        for b in &mut v[i..end] {
            *b = r.below(most) as u8;
        }
        i = end;
    }
    m.geom.ras_good_flag = 1;
    m.geom.xsize = 0.8;
    m.geom.c = [1.0, -2.0, 3.5];
    m.tr = 2000.0;
    m.te = 30.0;
    m.cmdlines.push(b"mri_convert a.nii b.mgz ".to_vec());
    p.reinit_cache(&mut m.geom).expect("the matrices");
    m
}

#[test]
fn every_type_and_format() {
    let d = Dir::new("types");
    let mut r = Draw(0x0bad_cafe_1234_5678);
    for (kind, extent, frames) in [
        (types::UCHAR, [128, 96, 90], 1),
        (types::SHORT, [61, 53, 60], 4),
        (types::USHRT, [101, 80, 70], 1),
        (types::INT, [64, 64, 65], 1),
        (types::FLOAT, [47, 91, 33], 3),
        (types::FLOAT_COMPLEX, [50, 51, 52], 1),
        (types::LONG, [40, 41, 42], 2),
    ] {
        let m = volume(&mut r, kind, extent, frames);
        for ext in ["mgz", "mgh", "nii", "nii.gz"] {
            for mode in [Fix, Reproduce] {
                // FreeSurfer's own compressed bytes are slow to make, and no thread's matter
                if mode == Reproduce && (kind != types::SHORT || ext == "nii.gz") {
                    continue;
                }
                let name = d.name(&format!("a.{ext}"));
                let what = format!("{mode:?} {ext} {kind}");
                let mut first = None;
                for &threads in [1].iter().chain(COUNTS) {
                    // a name that is there or not leaves another `errno`
                    let _ = std::fs::remove_file(d.0.join(format!("a.{ext}")));
                    let written = call(mode, threads, |p| p.mri_write(&mut m.clone(), &name, -1));
                    let written = (written, std::fs::read(d.0.join(format!("a.{ext}"))).ok());
                    let first = first.get_or_insert_with(|| written.clone());
                    assert!(*first == written, "{what} on {threads} threads");
                }
                let status = first.expect("a call").0.0;
                if status != Ok(0) {
                    continue;
                }
                let got = read_alike(mode, &name, None, &what).expect("the volume");
                if kind != types::LONG {
                    assert!(got.voxels == m.voxels, "{what}: read back");
                }
                if ext.starts_with("mg") && frames > 1 {
                    for frame in [0, 1, frames - 1, -2] {
                        read_alike(mode, &name, Some(frame), &format!("{what} frame {frame}"));
                    }
                }
            }
        }
    }
}

/// A NIfTI file of any data type, byte order and scale.
fn nifti(r: &mut Draw, dt: i16, bytes: usize, big: bool, scale: Option<(f32, f32)>) -> Vec<u8> {
    let dims: [i16; 8] = [4, 67, 71, 60, (4 / bytes).max(1) as i16, 1, 1, 1];
    let mut h = vec![0u8; 352];
    let mut put = |at: usize, b: &[u8]| {
        let mut b = b.to_vec();
        if big {
            b.reverse();
        }
        h[at..at + b.len()].copy_from_slice(&b);
    };
    put(0, &348i32.to_le_bytes());
    for (k, v) in dims.iter().enumerate() {
        put(40 + 2 * k, &v.to_le_bytes());
        put(76 + 4 * k, &(1.0 + k as f32 / 8.0).to_le_bytes());
    }
    put(70, &dt.to_le_bytes());
    put(72, &(8 * bytes as i16).to_le_bytes());
    put(108, &352f32.to_le_bytes());
    let (slope, inter) = scale.unwrap_or((0.0, 0.0));
    put(112, &slope.to_le_bytes());
    put(116, &inter.to_le_bytes());
    put(254, &1i16.to_le_bytes());
    for (row, at) in [280, 296, 312].into_iter().enumerate() {
        put(at + 4 * row, &(1.5 + row as f32).to_le_bytes());
    }
    h[123] = 10;
    h[344..348].copy_from_slice(b"n+1\0");
    let n = dims[1..5].iter().map(|&v| v as usize).product::<usize>() * bytes;
    let from = h.len();
    while h.len() < from + n {
        let most = [2, 100, 256][r.below(3)];
        for _ in 0..1 + r.below(20_000) {
            h.push(r.below(most) as u8);
        }
    }
    h.truncate(from + n);
    h
}

fn gzip(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
    e.write_all(b).expect("compressed");
    e.finish().expect("compressed")
}

#[test]
fn nifti_data_of_every_type_order_and_scale() {
    let d = Dir::new("nifti");
    let mut r = Draw(0x7777_1111_9999_3333);
    for (dt, bytes) in [
        (2, 1),
        (4, 2),
        (8, 4),
        (16, 4),
        (32, 8),
        (64, 8),
        (256, 1),
        (512, 2),
        (768, 4),
    ] {
        for (big, scale) in [
            (false, None),
            (true, None),
            (false, Some((0.5, -3.25))),
            (true, Some((1.7, 0.1))),
        ] {
            let b = nifti(&mut r, dt, bytes, big, scale);
            std::fs::write(d.0.join("a.nii"), &b).expect("the file");
            std::fs::write(d.0.join("a.nii.gz"), gzip(&b)).expect("the file");
            for mode in [Fix, Reproduce] {
                // the types whose defects make the two modes differ
                if mode == Reproduce && !matches!(dt, 32 | 64 | 768) {
                    continue;
                }
                let [plain, packed] = ["a.nii", "a.nii.gz"].map(|n| {
                    let what = format!("{mode:?} {n} type {dt} big-endian {big} {scale:?}");
                    read_alike(mode, &d.name(n), None, &what)
                });
                assert_eq!(plain.is_some(), packed.is_some());
                assert!(plain.and_then(|m| m.voxels) == packed.and_then(|m| m.voxels));
            }
        }
    }
}

/// Files cut short, damaged, continued or empty: what zlib's reads give and say, on every count of threads.
#[test]
fn files_that_are_not_whole() {
    let d = Dir::new("odd");
    let mut r = Draw(0x2468_1357_8642_7531);
    let m = volume(&mut r, types::SHORT, [90, 80, 85], 1);
    for ext in ["mgz", "nii.gz", "mgh", "nii"] {
        let name = d.name(&format!("a.{ext}"));
        let path = d.0.join(format!("a.{ext}"));
        let written = call(Fix, 1, |p| p.mri_write(&mut m.clone(), &name, -1));
        assert_eq!(written.0, Ok(0));
        let whole = std::fs::read(&path).expect("the file");
        for case in 0..10 {
            let mut b = whole.clone();
            match case {
                0..=2 => {
                    let at = 400 + r.below(b.len() - 400);
                    b[at] ^= 1 << r.below(8);
                }
                3 => b.truncate(b.len() - 5),
                4 => b.truncate(500 + r.below(whole.len() - 500)),
                5 => b.truncate(whole.len() / 3),
                6 => b.extend_from_slice(b"more"),
                7 => b.extend_from_slice(&whole),
                8 => {
                    // the length written at the end
                    let at = b.len() - 3;
                    b[at] ^= 1;
                }
                _ => {
                    // the CRC-32
                    let at = b.len() - 7;
                    b[at] ^= 1;
                }
            }
            std::fs::write(&path, &b).expect("the file");
            for mode in [Fix, Reproduce] {
                read_alike(mode, &name, None, &format!("{mode:?} {ext} case {case}"));
            }
        }
    }
}

/// A full disk (Linux's `/dev/full`): the statuses and messages of the writes that fail.
#[cfg(target_os = "linux")]
#[test]
fn a_full_disk() {
    let d = Dir::new("full");
    let mut r = Draw(0x1212_3434_5656_7878);
    for (kind, extent) in [(types::UCHAR, [128, 96, 90]), (types::FLOAT, [70, 60, 80])] {
        let m = volume(&mut r, kind, extent, 1);
        for ext in ["mgz", "nii.gz", "mgh", "nii"] {
            let name = d.name(&format!("{kind}.{ext}"));
            std::os::unix::fs::symlink("/dev/full", d.0.join(format!("{kind}.{ext}")))
                .expect("a link");
            for mode in [Fix, Reproduce] {
                let one = call(mode, 1, |p| p.mri_write(&mut m.clone(), &name, -1));
                for &threads in COUNTS {
                    let many = call(mode, threads, |p| p.mri_write(&mut m.clone(), &name, -1));
                    assert_eq!(many, one, "{mode:?} {ext} {kind}");
                }
                if mode == Fix {
                    assert_ne!(one.0, Ok(0), "{ext} {kind}");
                }
            }
        }
    }
}
