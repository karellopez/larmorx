// SPDX-License-Identifier: Apache-2.0
//! fs.io part 16 (`specs/freesurfer-io.md` §101 and §102, ANALYZE): each defect in both modes, and what the probe does
//! not reach (§103.5): the lines of a diagnostic level above 0, long names, several threads.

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
        let d = std::env::temp_dir().join(format!("larmorx-io16-{tag}-{}", std::process::id()));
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

/// A header of these extents, type and orientation code, in either byte order.
fn header(dim: [i16; 5], datatype: i16, orient: i8, big: bool) -> Vec<u8> {
    let mut h = vec![0u8; 348];
    let mut put = |at: usize, b: &[u8]| {
        for (k, x) in b.iter().enumerate() {
            h[at + if big { b.len() - 1 - k } else { k }] = *x;
        }
    };
    put(0, &348i32.to_le_bytes());
    put(32, &16_384i32.to_le_bytes());
    for (i, n) in dim.into_iter().enumerate() {
        put(40 + 2 * i, &n.to_le_bytes());
    }
    put(50, &1i16.to_le_bytes());
    put(70, &datatype.to_le_bytes());
    for i in 1..5 {
        put(76 + 4 * i, &(i as f32 / 2.0).to_le_bytes());
    }
    h[252] = orient as u8;
    h
}

fn pair(d: &Dir, stem: &str, h: &[u8], data: &[u8]) -> Vec<u8> {
    std::fs::write(d.0.join(format!("{stem}.hdr")), h).expect("the header");
    std::fs::write(d.0.join(format!("{stem}.img")), data).expect("the voxels");
    d.name(&format!("{stem}.img"))
}

fn read(p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
    p.mri_read(name, ftype::ANALYZE, true)
}

fn floats(m: &Mri) -> Vec<f32> {
    let v = m.voxels.as_ref().expect("voxels").as_chunks::<4>().0;
    v.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

/// FS-652 and the lines of a diagnostic level above 0: the header's fields, then the range.
#[test]
fn fs652_a_swapped_header_shown() {
    let d = Dir::new("dump");
    let name = pair(&d, "a", &header([4, 2, 1, 1, 1], 4, 0, true), &[0, 3, 0, 9]);
    for (mode, extents, dims) in [
        (Fix, 16_384, "4 2 1 1 1 1 0 0 "),
        (Reproduce, 0, "4 2 1 1 1 256 0 0 "),
    ] {
        let (mut p, o, _) = proc(mode);
        p.gdiag_no = 1;
        read(&mut p, &name).expect("no end").expect("a volume");
        assert!(noted(&p, "FS-652"));
        let t = o.text();
        for line in [
            format!("  extents       {extents}\n"),
            format!("Image Dimension \n  dim {dims}\n  pixdim 0.000000 0.500000 1.000000 "),
            "  regular       \0\n".to_owned(),
            "INFO: analyzeRead(): min = 3, max = 9\n".to_owned(),
        ] {
            assert!(t.contains(&line), "{line:?} in {t}");
        }
    }
    // a header of this machine's order has nothing to tell
    let name = pair(&d, "b", &header([4, 2, 1, 1, 1], 2, 0, false), &[1, 2]);
    let (mut p, _, _) = proc(Reproduce);
    p.gdiag_no = 1;
    read(&mut p, &name).expect("no end").expect("a volume");
    assert!(!noted(&p, "FS-652"));
}

/// FS-649: the doubles of several frames.
#[test]
fn fs649_frames_of_doubles() {
    let d = Dir::new("doubles");
    let data: Vec<u8> = (0..6)
        .flat_map(|k| (k as f64 + 0.5).to_le_bytes())
        .collect();
    let name = pair(&d, "a", &header([4, 3, 1, 1, 2], 64, 3, false), &data);
    for (mode, want) in [
        (Fix, [0.5, 1.5, 2.5, 3.5, 4.5, 5.5]),
        (Reproduce, [3.5, 4.5, 5.5, 0.0, 0.0, 0.0]),
    ] {
        let (mut p, _, _) = proc(mode);
        let m = read(&mut p, &name).expect("no end").expect("a volume");
        assert_eq!(floats(&m), want);
        assert!(noted(&p, "FS-649"));
    }
}

/// FS-648 (an unknown orientation code) and FS-650 (a `.mat` file of another shape).
#[test]
fn fs648_and_fs650_without_a_usable_matrix() {
    let d = Dir::new("matrix");
    let name = pair(&d, "a", &header([4, 1, 1, 1, 1], 2, 9, false), &[7]);
    let (mut p, _, e) = proc(Fix);
    let m = read(&mut p, &name).expect("no end").expect("a volume");
    assert_eq!((m.geom.ras_good_flag, m.geom.x), (0, [-1.0, 0.0, 0.0]));
    assert!(e.text().contains("hdr->hist.orient value = 9, not valid."));
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(read(&mut p, &name).err(), Some(Stop::Exit(139)));
    assert!(noted(&p, "FS-648"));
    let mut mat: Vec<u8> = [0i32, 3, 3, 0, 2]
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .collect();
    mat.extend(b"M\0");
    mat.extend([0u8; 72]);
    std::fs::write(d.0.join("a.mat"), mat).expect("the matrix");
    let (mut p, _, e) = proc(Fix);
    assert!(read(&mut p, &name).expect("no end").is_none());
    assert!(
        e.text()
            .contains("holds a 3 x 3 matrix, not a voxel-to-RAS matrix")
    );
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(read(&mut p, &name).err(), Some(Stop::Exit(139)));
    assert!(noted(&p, "FS-650"));
}

/// The voxels are the same on every count of threads, in either byte order and scaled.
#[test]
fn threads_give_the_same_volume() {
    let d = Dir::new("threads");
    let n = 96usize;
    let data: Vec<u8> = (0..n * n * n)
        .flat_map(|k| ((k * 7 % 65_521) as u16).to_be_bytes())
        .collect();
    let e = n as i16;
    let mut h = header([4, e, e, e, 1], 4, 0, true);
    for scale in [0.0f32, 0.25] {
        h[112..116].copy_from_slice(&scale.to_be_bytes());
        let name = pair(&d, "a", &h, &data);
        let mut first: Option<Mri> = None;
        for threads in [1, 2, 5] {
            let (mut p, _, _) = proc(Fix);
            p.set_io_threads(threads);
            let m = read(&mut p, &name).expect("no end").expect("a volume");
            assert_eq!(
                m.kind,
                if scale == 0.0 {
                    types::SHORT
                } else {
                    types::FLOAT
                }
            );
            let same = first.as_ref().is_none_or(|f| f.voxels == m.voxels);
            assert!(same, "{threads} threads");
            first.get_or_insert(m);
        }
    }
}

/// A volume written and read back: one pair, a series and a 4D pair.
#[test]
fn written_and_read_back() {
    let d = Dir::new("back");
    let (mut p, _, _) = proc(Fix);
    let mut m = p
        .mri_alloc_sequence(3, 2, 2, types::FLOAT, 2)
        .expect("a volume");
    for (i, b) in m.voxels.iter_mut().flatten().enumerate() {
        *b = (i * 5 % 61) as u8;
    }
    m.geom.c = [3.0, -4.0, 5.5];
    p.reinit_cache(&mut m.geom).expect("the matrices");
    let whole = d.name("four.img");
    assert_eq!(
        p.mri_write_type(&mut m, &whole, ftype::ANALYZE4D, -1),
        Ok(0)
    );
    let got = read(&mut p, &whole).expect("no end").expect("a volume");
    assert!(got.voxels == m.voxels && got.nframes == 2);
    assert_eq!((got.geom.c, got.geom.x), (m.geom.c, m.geom.x));
    let stem = d.name("s");
    assert_eq!(p.mri_write_type(&mut m, &stem, ftype::ANALYZE, -1), Ok(0));
    assert_eq!(p.zero_pad_output(), 3);
    p.set_zero_pad_input(3);
    let got = read(&mut p, &stem).expect("no end").expect("a series");
    assert!(got.voxels == m.voxels && got.nframes == 2);
}

/// FS-653 (an extent of 32,768), FS-654 (64-bit voxels) and FS-656 (values past an `int`).
#[test]
fn fs653_fs654_and_fs656_written() {
    let d = Dir::new("written");
    let hdr = |n: &str| std::fs::read(d.0.join(n)).expect("the header");
    for mode in [Fix, Reproduce] {
        let own = mode == Reproduce;
        let (mut p, o, _) = proc(mode);
        let mut m = p
            .mri_alloc_sequence(32_768, 1, 1, types::UCHAR, 1)
            .expect("a volume");
        let r = p.mri_write_type(&mut m, &d.name("w.img"), ftype::ANALYZE, -1);
        assert_eq!(r, if own { Ok(0) } else { Err(Stop::Exit(1)) });
        assert_eq!(
            o.text().contains("ncols 32768 in volume exceeds 32767"),
            !own
        );
        assert!(noted(&p, "FS-653"));

        let (mut p, _, _) = proc(mode);
        let mut m = p
            .mri_alloc_sequence(2, 1, 1, types::LONG, 1)
            .expect("a volume");
        let v: Vec<u8> = [5i64, -6].iter().flat_map(|v| v.to_le_bytes()).collect();
        m.voxels = Some(v);
        assert_eq!(
            p.mri_write_type(&mut m, &d.name("l.img"), ftype::ANALYZE, -1),
            Ok(0)
        );
        let got: Vec<u8> = std::fs::read(d.0.join("l.img")).expect("the voxels");
        let want: [i32; 2] = if own { [5, 0] } else { [5, -6] };
        assert_eq!(
            got,
            want.iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<_>>()
        );
        assert!(noted(&p, "FS-654"));

        let (mut p, _, _) = proc(mode);
        let mut m = p
            .mri_alloc_sequence(2, 1, 1, types::FLOAT, 1)
            .expect("a volume");
        m.voxels = Some(
            [1e10f32, 2.0]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        );
        assert_eq!(
            p.mri_write_type(&mut m, &d.name("f.img"), ftype::ANALYZE, -1),
            Ok(0)
        );
        let most = if own { i32::MIN } else { i32::MAX };
        assert_eq!(hdr("f.hdr")[140..144], most.to_le_bytes());
        assert!(noted(&p, "FS-656"));
    }
}

/// FS-645 (a start frame that is no number) and FS-646 (names past FreeSurfer's buffers).
#[test]
fn fs645_and_fs646_names() {
    let d = Dir::new("names");
    let name = pair(&d, "a", &header([4, 1, 1, 1, 1], 2, 0, false), &[7]);
    for mode in [Fix, Reproduce] {
        let (mut p, o, _) = proc(mode);
        p.env.set(b"SPM_START_FRAME", b"x");
        read(&mut p, &name).expect("no end").expect("a volume");
        assert!(noted(&p, "FS-645"));
        assert!(o.text().starts_with("Using env var SPM_START_FRAME = 1\n"));
        let long = d.name(&"n".repeat(1100));
        let (mut p, o, e) = proc(mode);
        let r = read(&mut p, &long);
        assert!(noted(&p, "FS-646"));
        if mode == Reproduce {
            assert_eq!(r.err(), Some(Stop::Exit(134)));
            assert_eq!(e.text(), "*** buffer overflow detected ***: terminated\n");
        } else {
            assert!(r.expect("no end").is_none());
            assert!(
                o.text()
                    .starts_with("ERROR: analyzeRead(): cannot find any files for ")
            );
        }
    }
}

/// FS-655: a full disk.
#[test]
#[cfg(target_os = "linux")]
fn fs655_a_full_disk() {
    for (mode, want) in [(Fix, -5), (Reproduce, 0)] {
        let d = Dir::new(if mode == Fix { "full" } else { "full2" });
        std::os::unix::fs::symlink("/dev/full", d.0.join("a.img")).expect("a link");
        let (mut p, _, _) = proc(mode);
        let mut m = p
            .mri_alloc_sequence(2, 1, 1, types::UCHAR, 1)
            .expect("a volume");
        let r = p.mri_write_type(&mut m, &d.name("a.img"), ftype::ANALYZE, -1);
        assert_eq!(r, Ok(want));
        assert!(noted(&p, "FS-655"));
    }
}
