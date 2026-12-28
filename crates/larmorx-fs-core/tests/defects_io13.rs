// SPDX-License-Identifier: Apache-2.0
//! fs.io parts 11 to 13's writing (`specs/freesurfer-io.md` §84, §88, §90, §91): each defect in both
//! modes, and what the probe does not reach (§89.5, §92.5): the times' line, files read back, volumes
//! of more than 700,000 voxels, an integer frame, the refusal of a format without a writer here.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::{Mri, types};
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

/// A folder of the test's own, emptied.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d =
            std::env::temp_dir().join(format!("larmorx-defects-io13-{tag}-{}", std::process::id()));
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

/// A volume whose bytes count up from 1.
fn volume(p: &mut Process, e: [i32; 4], kind: i32) -> Mri {
    let mut m = p
        .mri_alloc_sequence(e[0], e[1], e[2], kind, e[3])
        .expect("a volume");
    for (i, b) in m.voxels.as_mut().expect("voxels").iter_mut().enumerate() {
        *b = (i + 1) as u8;
    }
    m
}

/// The bytes a gzip or plain file holds.
fn held(name: &[u8]) -> Vec<u8> {
    let b = std::fs::read(String::from_utf8_lossy(name).as_ref()).expect("the file");
    if !b.starts_with(&[0x1f, 0x8b]) {
        return b;
    }
    let mut f = larmorx_fs_core::io::GzFile::open(name, b"rb").expect("the file");
    let mut out = vec![0; 1 << 22];
    let n = f.gzread(&mut out);
    out.truncate(n.max(0) as usize);
    out
}

fn count(b: &[u8]) -> i32 {
    i32::from_be_bytes([b[16], b[17], b[18], b[19]])
}

#[test]
fn a_volume_read_back_is_the_volume_written() {
    let d = Dir::new("back");
    for mode in [Fix, Reproduce] {
        for (kind, name) in [
            (types::UCHAR, "a.mgz"),
            (types::SHORT, "a.mgh"),
            (types::USHRT, "b.mgh.gz"),
            (types::INT, "c.MGZ"),
            (types::FLOAT, "d.mgh"),
            (types::FLOAT_COMPLEX, "e.mgz"),
        ] {
            let (mut p, _, _) = proc(mode);
            let mut m = volume(&mut p, [3, 4, 2, 2], kind);
            m.tr = 2000.0;
            m.flip_angle = 0.5;
            m.te = 30.0;
            m.geom.xsize = 1.5;
            m.geom.c = [1.0, -2.0, 3.5];
            m.pedir = Some(b"ROW".to_vec());
            m.cmdlines = vec![b"mri_x a b".to_vec(), Vec::new()];
            m.field_strength = 3.0;
            let mut a = Matrix::zeros(4, 4, MATRIX_REAL);
            for k in 1..=4 {
                a.set(k, k, k as f32);
            }
            m.auto_align = Some(a);
            m.frames.as_mut().expect("frames")[1].label = 7;
            let n = d.name(name);
            assert_eq!(p.mri_write(&mut m, &n, 2).expect("written"), 0);
            assert_eq!((m.intent, m.version), (2, 513));
            let r = p.mri_read(&n, -1, true).expect("read").expect("a volume");
            assert_eq!(r.voxels, m.voxels, "{name}");
            assert_eq!((r.intent, r.version, r.nframes), (2, 513, 2));
            assert_eq!((r.tr, r.flip_angle, r.te), (2000.0, 0.5, 30.0));
            assert_eq!((r.geom.xsize, r.geom.c), (1.5, [1.0, -2.0, 3.5]));
            assert_eq!((&r.pedir, &r.cmdlines), (&m.pedir, &m.cmdlines));
            assert_eq!((r.field_strength, &r.auto_align), (3.0, &m.auto_align));
            assert_eq!(r.frames.expect("frames")[1].label, 7);
        }
    }
}

#[test]
fn a_large_volume_plain_and_compressed() {
    let d = Dir::new("large");
    for (kind, e) in [
        (types::UCHAR, [128, 100, 70, 1]),
        (types::FLOAT, [100, 90, 40, 2]),
    ] {
        for name in ["a.mgh", "a.mgz"] {
            let (mut p, _, _) = proc(Fix);
            let mut m = volume(&mut p, e, kind);
            let n = d.name(name);
            assert_eq!(p.mgh_write(&mut m, &n, -1, -1).expect("written"), 0);
            let r = p.mgh_read(&n, true, -1).expect("read").expect("a volume");
            assert!(r.voxels == m.voxels, "{name}");
            // one frame alone
            let last = e[3] - 1;
            assert_eq!(p.mgh_write(&mut m, &n, last, -1).expect("written"), 0);
            let r = p.mgh_read(&n, true, -1).expect("read").expect("a volume");
            let whole = m.voxels.as_deref().expect("voxels");
            let frame = whole.len() / e[3] as usize;
            assert!(r.voxels.as_deref() == Some(&whole[whole.len() - frame..]));
        }
    }
}

#[test]
fn the_times_lines() {
    let d = Dir::new("times");
    for (block, how) in [(false, ""), (true, " (USEVOXELBUF)")] {
        let (mut p, o, _) = proc(Fix);
        p.env.set(b"FS_MGZIO_TIMING", b"1");
        if block {
            p.env.set(b"FS_MGZIO_USEVOXELBUFWRITE", b"1");
        }
        let mut m = volume(&mut p, [2, 1, 1, 1], types::SHORT);
        assert_eq!(
            p.mgh_write(&mut m, &d.name("a.mgh"), -1, -1)
                .expect("written"),
            0
        );
        p.flush();
        let t = o.text();
        assert!(
            t.starts_with("INFO: Environment variable FS_MGZIO_TIMING set\n"),
            "{t}"
        );
        let last = t.lines().last().expect("a line");
        let s = last
            .strip_prefix("Total time (mghWrite) = ")
            .and_then(|s| s.strip_suffix(&format!(" seconds{how}")))
            .expect("the time");
        assert_eq!(s.split_once('.').expect("a point").1.len(), 9);
    }
}

#[test]
fn fs58_a_volume_without_voxels_ends_the_program() {
    let d = Dir::new("58");
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let mut m = p
            .mri_alloc_header(2, 2, 1, types::FLOAT, 1)
            .expect("a header");
        let r = p.mgh_write(&mut m, &d.name("a.mgh"), -1, -1);
        assert!(matches!(r, Err(Stop::Exit(252))), "{r:?}");
        p.flush();
        assert!(
            e.text()
                .contains("mghWrite(): the volume has no voxels (FreeSurfer crashes here)")
        );
        assert!(noted(&p, "FS-58"));
        // nothing to write: no end
        let mut m = p
            .mri_alloc_header(2, 2, 0, types::FLOAT, 1)
            .expect("a header");
        assert_eq!(
            p.mgh_write(&mut m, &d.name("b.mgh"), -1, -1)
                .expect("written"),
            0
        );
    }
}

#[test]
fn fs439_a_type_the_writer_does_not_have() {
    let d = Dir::new("439");
    for (mode, plain, gz) in [(Fix, 284, 284), (Reproduce, 284, 0)] {
        for (name, size) in [("a.mgh", plain), ("a.mgz", gz)] {
            let (mut p, _, e) = proc(mode);
            let mut m = volume(&mut p, [2, 1, 1, 1], types::RGB);
            let n = d.name(name);
            assert_eq!(p.mgh_write(&mut m, &n, -1, -1).expect("a status"), -3);
            assert_eq!(p.errno, 0);
            assert!(e.text().contains("mghWrite: unsupported type 9"));
            assert!(noted(&p, "FS-439"));
            let b = std::fs::read(String::from_utf8_lossy(&n).as_ref()).expect("the file");
            assert_eq!(
                if b.is_empty() { 0 } else { held(&n).len() },
                size,
                "{name}"
            );
        }
    }
}

/// A full disk (Linux's `/dev/full`): the bytes a stream keeps before it fails, and the statuses.
#[cfg(target_os = "linux")]
#[test]
fn fs440_a_full_disk() {
    let d = Dir::new("440");
    let link = |n: &str| {
        let to = d.0.join(n);
        std::os::unix::fs::symlink("/dev/full", &to).expect("a link");
        d.name(n)
    };
    let (plain, gz) = (link("a.mgh"), link("a.mgz"));
    for (mode, status) in [(Fix, -5), (Reproduce, 0)] {
        for n in [&plain, &gz] {
            // all of it fits in the stream's memory: the close fails
            let (mut p, _, e) = proc(mode);
            let mut m = volume(&mut p, [2, 1, 1, 1], types::UCHAR);
            p.errno = 0;
            assert_eq!(p.mgh_write(&mut m, n, -1, -1).expect("a status"), status);
            assert!(noted(&p, "FS-440"));
            assert_eq!(e.text().contains("mghWrite: could not write "), mode == Fix);
            assert_eq!(p.errno, 28);
        }
        // a byte row past 4,096 bytes; other numbers never show it
        let (mut p, _, e) = proc(mode);
        let mut m = volume(&mut p, [60, 70, 1, 1], types::UCHAR);
        assert_eq!(p.mgh_write(&mut m, &plain, -1, -1).expect("a status"), -5);
        assert!(e.text().contains("mghWrite: could not write 60 bytes to "));
        assert!(noted(&p, "FS-439") && !noted(&p, "FS-440"));
        let mut m = volume(&mut p, [60, 70, 1, 1], types::FLOAT);
        assert_eq!(
            p.mgh_write(&mut m, &plain, -1, -1).expect("a status"),
            status
        );
        // the voxel block counts what went into the stream's memory
        let (mut p, _, e) = proc(mode);
        p.env.set(b"FS_MGZIO_USEVOXELBUFWRITE", b"1");
        let mut m = volume(&mut p, [60, 70, 1, 1], types::UCHAR);
        assert_eq!(p.mgh_write(&mut m, &plain, -1, -1).expect("a status"), -5);
        assert!(
            e.text()
                .contains("could not write 4200 bytes, wrote only 3812 bytes")
        );
    }
}

#[test]
fn fs441_no_frames() {
    let d = Dir::new("441");
    // (FreeSurfer writes the frames' tag with nothing in it: a number and a length)
    for (mode, tag) in [(Fix, 0), (Reproduce, 12)] {
        let (mut p, _, _) = proc(mode);
        let mut m = p
            .mri_alloc_sequence(2, 1, 1, types::UCHAR, 0)
            .expect("a volume");
        let n = d.name("a.mgh");
        assert_eq!(p.mgh_write(&mut m, &n, -1, -1).expect("written"), 0);
        assert!(noted(&p, "FS-441"));
        // the header, the scan parameters, the direction's and the field strength's tags
        assert_eq!(held(&n).len(), 284 + 20 + 19 + 16 + tag);
    }
}

#[test]
fn fs442_one_frame_of_several() {
    let d = Dir::new("442");
    for (mode, frames) in [(Fix, 1), (Reproduce, 3)] {
        let (mut p, _, _) = proc(mode);
        let mut m = volume(&mut p, [2, 1, 1, 3], types::UCHAR);
        let n = d.name("a.mgh");
        assert_eq!(p.mgh_write(&mut m, &n, 1, -1).expect("written"), 0);
        let b = held(&n);
        assert_eq!((count(&b), &b[284..286]), (frames, &[3u8, 4][..]));
        assert!(noted(&p, "FS-442"));
    }
}

#[test]
fn fs443_the_voxel_block_and_the_volume() {
    let d = Dir::new("443");
    for (mode, after) in [(Fix, [1u8, 2, 3, 4]), (Reproduce, [2, 1, 4, 3])] {
        let (mut p, _, _) = proc(mode);
        p.env.set(b"FS_MGZIO_USEVOXELBUFWRITE", b"1");
        let mut m = volume(&mut p, [2, 1, 1, 1], types::SHORT);
        let n = d.name("a.mgh");
        assert_eq!(p.mgh_write(&mut m, &n, -1, -1).expect("written"), 0);
        assert_eq!(held(&n)[284..288], [2, 1, 4, 3]);
        assert_eq!(m.voxels.as_deref(), Some(&after[..]));
        assert!(noted(&p, "FS-443"));
    }
}

#[test]
fn fs444_a_frame_the_volume_does_not_have() {
    let d = Dir::new("444");
    let n = d.name("a.mgh");
    let (mut p, _, e) = proc(Fix);
    let mut m = volume(&mut p, [2, 1, 1, 2], types::UCHAR);
    assert_eq!(p.mgh_write(&mut m, &n, 5, -1).expect("a status"), -4);
    assert!(e.text().contains(", 5): the volume has 2 frames"));
    assert!(!d.0.join("a.mgh").exists());
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(p.mgh_write(&mut m, &n, 5, -1).expect("written"), 0);
    assert_eq!(held(&n)[284..286], [0, 0]);
    assert!(noted(&p, "FS-444"));
}

#[test]
fn fs445_and_fs446_the_voxel_block_of_odd_volumes() {
    let d = Dir::new("445");
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        p.env.set(b"FS_MGZIO_USEVOXELBUFWRITE", b"1");
        let mut m = p
            .mri_alloc_sequence(2, 1, 0, types::UCHAR, 1)
            .expect("a volume");
        assert_eq!(
            p.mgh_write(&mut m, &d.name("a.mgh"), -1, -1)
                .expect("written"),
            0
        );
        assert!(noted(&p, "FS-445"));
        let mut m = p
            .mri_alloc_header(2, 1, 1, types::UCHAR, 1)
            .expect("a header");
        assert!(p.mgh_write(&mut m, &d.name("b.mgh"), -1, -1).is_err());
        assert!(noted(&p, "FS-446"));
    }
}

#[test]
fn several_volumes_and_the_b_values_beside_them() {
    let d = Dir::new("several");
    let (mut p, o, _) = proc(Fix);
    let mut a = volume(&mut p, [2, 1, 1, 1], types::UCHAR);
    a.bvals = Some(Matrix::zeros(1, 1, MATRIX_REAL));
    a.bvecs = Some(Matrix::zeros(1, 3, MATRIX_REAL));
    a.bvec_space = 2;
    let mut b = volume(&mut p, [1, 1, 1, 1], types::UCHAR);
    b.fname_suffix = Some(b"_e2".to_vec());
    let mut list = [a, b];
    assert_eq!(
        p.mri_write_several(&mut list, &d.name("x.mgh.gz"), -1)
            .expect("written"),
        0
    );
    let mut names: Vec<_> = std::fs::read_dir(&d.0)
        .expect("the folder")
        .flatten()
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    // (the stem of a `.mgh.gz` name: §29 knows no such ending, so no b-values beside it)
    assert_eq!(names, ["x_0.mgh.gz", "x_e2.mgh.gz"]);
    assert_eq!(
        p.mri_write_several(&mut list, &d.name("y.mgz"), -1)
            .expect("written"),
        0
    );
    assert!(d.0.join("y_0.bvals").exists() && d.0.join("y_0.voxel_space.bvecs").exists());
    p.flush();
    assert_eq!(o.text(), "Saving bvals and bvecs\n");
}

#[test]
fn fs432_a_long_name_for_one_of_several() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let mut list = [
            volume(&mut p, [1, 1, 1, 1], 0),
            volume(&mut p, [1, 1, 1, 1], 0),
        ];
        list[0].fname_suffix = Some(vec![b'e'; 1020]);
        assert_eq!(
            p.mri_write_several(&mut list, b"w/a.ima", -1)
                .expect("a status"),
            -4
        );
        assert!(noted(&p, "FS-432"));
        assert_eq!(
            e.text()
                .matches("writing of SIEMENS file type not supported")
                .count(),
            2
        );
    }
}

#[test]
fn a_format_without_a_writer_here_is_refused() {
    let d = Dir::new("later");
    let (mut p, _, e) = proc(Fix);
    let mut m = volume(&mut p, [1, 1, 1, 1], types::UCHAR);
    let n = d.name("a.mnc");
    assert_eq!(
        p.mri_write_type(&mut m, &n, ftype::MINC, -1)
            .expect("a status"),
        -3
    );
    assert!(e.text().contains("MRIwriteType(): larmorx does not write "));
    assert!(
        std::fs::read_dir(&d.0)
            .expect("the folder")
            .next()
            .is_none()
    );
}

#[test]
fn fs438_a_frame_that_cannot_be_written() {
    let d = Dir::new("438");
    for (mode, status) in [(Fix, -4), (Reproduce, 0)] {
        let (mut p, _, _) = proc(mode);
        let m = volume(&mut p, [2, 1, 1, 2], types::UCHAR);
        assert_eq!(
            p.mri_write_frame(&m, &d.name("a.xyz"), 1)
                .expect("a status"),
            status
        );
        assert!(noted(&p, "FS-438"));
        assert!(matches!(
            p.mri_write_frame(&m, &d.name("a.mgh"), 2),
            Err(Stop::Exit(252))
        ));
    }
}

/// An integer frame passes through a float, as `MRIgetVoxVal` gives it.
#[test]
fn a_frame_of_large_integers() {
    let d = Dir::new("frame");
    let (mut p, _, _) = proc(Fix);
    let mut m = volume(&mut p, [2, 1, 1, 2], types::INT);
    let v: Vec<u8> = [1i32, 2, 16_777_217, -5]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    m.voxels = Some(v);
    let n = d.name("a.mgh");
    assert_eq!(p.mri_write_frame(&m, &n, 1).expect("written"), 0);
    let r = p.mri_read(&n, -1, true).expect("read").expect("a volume");
    let got: Vec<i32> = r
        .voxels
        .expect("voxels")
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| i32::from_le_bytes(*b))
        .collect();
    assert_eq!(got, [16_777_216, -5]);
}
