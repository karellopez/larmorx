// SPDX-License-Identifier: Apache-2.0
//! fs.io part 19 (`specs/freesurfer-io.md` §104 and §105, COR, bshort and bfloat volumes): each defect in both modes,
//! and what the probe does not reach (§106.5): a volume's slice numbers, a subject's `register.dat`, names in the root
//! folder, a geometry file that is a folder, several threads.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::ftype;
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

/// A folder of the test's own.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("larmorx-io19-{tag}-{}", std::process::id()));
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

fn volume(p: &mut Process, extent: [i32; 3], kind: i32, frames: i32) -> Mri {
    let [w, h, d] = extent;
    let mut m = p
        .mri_alloc_sequence(w, h, d, kind, frames)
        .expect("a volume");
    for (i, b) in m.voxels.iter_mut().flatten().enumerate() {
        *b = (i * 5 % 61) as u8;
    }
    m.imnr0 = 1;
    m.imnr1 = d;
    (m.geom.x, m.geom.y, m.geom.z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    m.geom.c = [3.0, -4.0, 5.5];
    m.geom.ras_good_flag = 1;
    p.reinit_cache(&mut m.geom).expect("the matrices");
    m
}

/// A COR folder written and read back, on one thread and on several.
#[test]
fn a_cor_folder_and_back() {
    let d = Dir::new("cor");
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut m = volume(&mut p, [5, 4, 7], types::UCHAR, 1);
        let name = d.name("c");
        assert_eq!(p.mri_write_type(&mut m, &name, ftype::COR, -1), Ok(0));
        for threads in [1, 3] {
            p.set_io_threads(threads);
            let got = p
                .mri_read(&name, ftype::UNKNOWN, true)
                .expect("no end")
                .expect("a volume");
            assert!(got.voxels == m.voxels);
            assert_eq!((got.geom.x, got.geom.c), (m.geom.x, m.geom.c));
        }
        // a slice missing is told by name, whatever the threads
        std::fs::remove_file(d.0.join("c/COR-004")).expect("removed");
        for threads in [1, 3] {
            let (mut p, _, e) = proc(Fix);
            p.set_io_threads(threads);
            assert!(
                p.mri_read(&name, ftype::UNKNOWN, true)
                    .expect("no end")
                    .is_none()
            );
            assert!(
                e.text().contains("corRead(): can't open file") && e.text().contains("/COR-004")
            );
        }
        std::fs::remove_dir_all(d.0.join("c")).expect("removed");
    }
}

/// FS-659 (a volume that is not of bytes) and FS-660 (more slice numbers than slices).
#[test]
fn fs659_and_fs660_slices() {
    let d = Dir::new("slices");
    for mode in [Fix, Reproduce] {
        let own = mode == Reproduce;
        let (mut p, _, e) = proc(mode);
        let mut m = volume(&mut p, [3, 2, 1], types::FLOAT, 1);
        let r = p.mri_write_type(&mut m, &d.name("f"), ftype::COR, -1);
        assert!(noted(&p, "FS-659"));
        if own {
            assert_eq!(r, Ok(0));
            let v = m.voxels.as_ref().expect("voxels");
            let slice = std::fs::read(d.0.join("f/COR-001")).expect("the slice");
            assert_eq!(slice, [&v[..3], &v[12..15]].concat());
        } else {
            assert_eq!(r, Ok(-4));
            assert!(
                e.text()
                    .contains("COR slices hold bytes; the volume's type is 3")
            );
            assert!(!d.0.join("f").exists());
        }
        let (mut p, _, e) = proc(mode);
        let mut m = volume(&mut p, [3, 2, 2], types::UCHAR, 2);
        m.imnr1 = 4;
        let r = p.mri_write_type(&mut m, &d.name("g"), ftype::COR, -1);
        assert!(noted(&p, "FS-660"));
        if own {
            assert_eq!(r, Ok(0));
            let v = m.voxels.as_ref().expect("voxels");
            assert_eq!(
                std::fs::read(d.0.join("g/COR-004")).expect("the slice"),
                v[18..24]
            );
            m.imnr1 = 5;
            let r = p.mri_write_type(&mut m, &d.name("g"), ftype::COR, -1);
            assert_eq!(r, Err(Stop::Exit(139)));
        } else {
            assert_eq!(r, Ok(-4));
            assert!(
                e.text()
                    .contains("imnr0 1 to imnr1 4 asks for 4 slices; the volume has 2")
            );
        }
    }
}

/// FS-657 and FS-658: header lines without their numbers.
#[test]
fn fs657_and_fs658_header_lines() {
    let d = Dir::new("lines");
    let folder = d.0.join("c");
    std::fs::create_dir_all(&folder).expect("a folder");
    let text = "x_ras 1 0 0  7.5\nflip 9\nimnr0 1\nimnr1 1\nptype \nx 1\ny 1\nthick 0.001\npsiz 0.001\nstrtx 0\nendx 0\nstrty 0\nendy 0\nstrtz 0\nendz 0\n";
    std::fs::write(folder.join("COR-.info"), text).expect("the header");
    std::fs::write(folder.join("COR-001"), [9]).expect("the slice");
    for (mode, degrees) in [(Fix, 0.0), (Reproduce, 7.5)] {
        let (mut p, _, _) = proc(mode);
        let m = p
            .mri_read(&d.name("c"), ftype::COR, true)
            .expect("no end")
            .expect("a volume");
        assert!(noted(&p, "FS-657") && noted(&p, "FS-658"));
        let want = (degrees * 2.0 * std::f64::consts::PI / 360.0) as f32;
        assert_eq!(m.flip_angle as f32, want);
    }
}

/// FS-664: a bvolume's geometry read back; the other types converted.
#[test]
fn fs664_a_bvolume_and_back() {
    for (mode, tag) in [(Fix, "b1"), (Reproduce, "b2")] {
        let d = Dir::new(tag);
        for (kind, ext) in [(types::SHORT, "bshort"), (types::FLOAT, "bfloat")] {
            let (mut p, _, _) = proc(mode);
            let mut m = volume(&mut p, [3, 2, 2], kind, 2);
            let name = d.name(&format!("{ext}_000.{ext}"));
            assert_eq!(p.mri_write(&mut m, &name, -1), Ok(0));
            assert!(noted(&p, "FS-664"));
            let got = p
                .mri_read(&name, ftype::UNKNOWN, true)
                .expect("no end")
                .expect("a volume");
            assert!(got.voxels == m.voxels && got.nframes == 2);
            let (own, coronal) = (m.geom.y, [0.0, 0.0, -1.0]);
            assert_eq!(got.geom.y, if mode == Fix { own } else { coronal });
        }
        let (mut p, _, _) = proc(mode);
        let mut m = volume(&mut p, [3, 2, 2], types::UCHAR, 1);
        assert_eq!(
            p.mri_write_type(&mut m, &d.name("u.bhdr"), ftype::BHDR, -1),
            Ok(0)
        );
        let got = p.mri_read(&d.name("u_000.bfloat"), ftype::UNKNOWN, true);
        let got = got.expect("no end").expect("a volume");
        assert_eq!(got.kind, types::FLOAT);
        let v = got.voxels.as_ref().expect("voxels").as_chunks::<4>().0;
        let bytes = m.voxels.as_ref().expect("voxels");
        assert!(
            v.iter()
                .zip(bytes)
                .all(|(f, b)| f32::from_le_bytes(*f) == f32::from(*b))
        );
    }
}

/// FS-661 (a geometry file that is a folder), FS-666 (a bhdr name without its ending) and FS-670 (the root folder).
#[test]
fn fs661_fs666_and_fs670_names() {
    let d = Dir::new("names");
    std::fs::write(d.0.join("a_000.hdr"), "1 1 1 1\n").expect("the header");
    std::fs::write(d.0.join("a_000.bshort"), [4, 1]).expect("the slice");
    std::fs::create_dir(d.0.join("a.bhdr")).expect("a folder");
    let (mut p, _, e) = proc(Fix);
    let m = p
        .mri_read(&d.name("a_000.bshort"), ftype::UNKNOWN, true)
        .expect("no end");
    assert_eq!(m.expect("a volume").voxels.expect("voxels"), [4, 1]);
    assert!(noted(&p, "FS-661"));
    assert_eq!(
        e.text().matches("read_bhdr(): could not read file").count(),
        1
    );
    let (mut p, _, e) = proc(Fix);
    let mut m = volume(&mut p, [1, 1, 1], types::SHORT, 1);
    assert_eq!(
        p.mri_write_type(&mut m, &d.name("o.x"), ftype::BHDR, -1),
        Ok(-4)
    );
    assert!(noted(&p, "FS-666") && e.text().contains("/o.x is not a .bhdr name"));
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let r = p.mri_read(b"/larmorx-no-such_000.bshort", ftype::BSHORT, true);
        assert!(r.expect("no end").is_none() && noted(&p, "FS-670"));
        let from = if mode == Fix {
            "file /larmorx"
        } else {
            "file ./larmorx"
        };
        assert!(e.text().contains(from), "{}", e.text());
    }
}

/// FS-663, FS-665 and FS-667: a volume that names a subject.
#[test]
fn a_subject_s_registration() {
    let d = Dir::new("subject");
    // without SUBJECTS_DIR
    for mode in [Fix, Reproduce] {
        for kind in [types::SHORT, types::UCHAR] {
            let (mut p, _, e) = proc(mode);
            let mut m = volume(&mut p, [2, 2, 2], kind, 1);
            m.subject_name = b"s1".to_vec();
            let r = p.mri_write_type(&mut m, &d.name("n_000.bshort"), ftype::BSHORT, -1);
            let crash = mode == Reproduce && kind == types::UCHAR;
            assert_eq!(r.is_err(), crash);
            assert_eq!(noted(&p, "FS-665"), kind == types::UCHAR);
            assert!(e.text().contains("environment variable SUBJECTS_DIR unset"));
        }
    }
    // with a subject whose volume has the direction matrices FS-667 leaves singular
    let (mut p, _, _) = proc(Fix);
    let mut head = volume(&mut p, [4, 4, 4], types::UCHAR, 1);
    std::fs::create_dir_all(d.0.join("s1/mri")).expect("folders");
    let t1 = d.name("s1/mri/T1");
    assert_eq!(p.mri_write_type(&mut head, &t1, ftype::COR, -1), Ok(0));
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        p.env.set(b"SUBJECTS_DIR", d.0.to_string_lossy().as_bytes());
        let mut m = volume(&mut p, [2, 2, 2], types::SHORT, 1);
        m.subject_name = b"s1".to_vec();
        let name = d.name("r_000.bshort");
        assert_eq!(p.mri_write_type(&mut m, &name, ftype::BSHORT, -1), Ok(0));
        assert!(
            e.text()
                .contains("aborting register.dat write and writing bhdr instead")
        );
        assert!(!d.0.join("register.dat").exists() && noted(&p, "FS-664"));
    }
    // where rounding hides that they are, the two registration files are written (FS-663)
    let mut written = 0;
    for k in 1..400 {
        let r = [0.012_34, 0.317_21, 0.123_45].map(|v: f64| (v * f64::from(k) * 1e4).round() / 1e4);
        let turn = |m: &mut Mri| {
            (m.geom.x[0], m.geom.y[0], m.geom.z[0]) = (r[0] as f32, r[1] as f32, r[2] as f32);
        };
        turn(&mut head);
        let (mut p, _, _) = proc(Fix);
        assert_eq!(p.mri_write_type(&mut head, &t1, ftype::COR, -1), Ok(0));
        for mode in [Fix, Reproduce] {
            let (mut p, _, e) = proc(mode);
            p.env.set(b"SUBJECTS_DIR", d.0.to_string_lossy().as_bytes());
            let mut m = volume(&mut p, [2, 2, 2], types::SHORT, 1);
            m.subject_name = b"s1".to_vec();
            turn(&mut m);
            let name = d.name("r_000.bshort");
            assert_eq!(p.mri_write_type(&mut m, &name, ftype::BSHORT, -1), Ok(0));
            let file = d.0.join("register.dat");
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            written += 1;
            assert!(text.starts_with("s1\n1\n1\n1\n") && text.lines().count() == 8);
            assert!(noted(&p, "FS-663"));
            let warned =
                e.text().contains("warning: overwriting file") && e.text().contains("register.dat");
            assert_eq!(warned, mode == Reproduce);
            let analyse = std::fs::read_to_string(d.0.join("analyse.dat")).expect("the file");
            assert_eq!(analyse, ".\nr_%03d.bshort\n2 1\n2 2\n");
            std::fs::remove_file(&file).expect("removed");
            std::fs::remove_file(d.0.join("analyse.dat")).expect("removed");
        }
        if written >= 4 {
            break;
        }
    }
    assert!(written > 0);
    // no such subject, and a file in its place
    let (mut p, _, e) = proc(Fix);
    p.env.set(b"SUBJECTS_DIR", b"/larmorx-no-such");
    let mut m = volume(&mut p, [2, 2, 2], types::SHORT, 1);
    m.subject_name = b"s1".to_vec();
    assert_eq!(
        p.mri_write_type(&mut m, &d.name("q_000.bshort"), ftype::BSHORT, -1),
        Ok(0)
    );
    assert!(
        e.text()
            .contains("can't stat /larmorx-no-such/s1; writing to bhdr instead\n")
    );
}
