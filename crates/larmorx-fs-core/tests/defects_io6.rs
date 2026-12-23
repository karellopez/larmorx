// SPDX-License-Identifier: Apache-2.0
//! fs.io part 6's defects (`specs/freesurfer-io.md` §47.4) in both modes, and what the probe does
//! not reach (§47.5): names and folders of FreeSurfer's limits, `FS_MGZIO_TIMING`, `.lta`
//! registrations, a volume of more than 1,000 command lines, formats not built yet.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::GzFile;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::volume::ltaread::RegisterRead;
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
            std::env::temp_dir().join(format!("larmorx-defects-io6-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn name(&self, n: &str) -> Vec<u8> {
        format!("{}/{n}", self.0.to_string_lossy()).into_bytes()
    }
    /// A file, compressed when its name ends in `z`.
    fn put(&self, n: &str, b: &[u8]) -> Vec<u8> {
        let name = self.name(n);
        if n.ends_with('z') {
            let mut g = GzFile::open(&name, b"wb").expect("the test's file");
            g.gzwrite(b);
            g.close().expect("written");
        } else {
            std::fs::write(self.0.join(n), b).expect("the test's file");
        }
        name
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An MGH file: the extent and frames, the type, the voxels' bytes, TR to the field of view, then
/// `tags`.
fn mgh(size: [i32; 4], kind: i32, voxels: &[u8], tags: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, size[0], size[1], size[2], size[3], kind, 0] {
        b.extend_from_slice(&i32::to_be_bytes(v));
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0f32, 2.0, 3.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 5.0, 6.0, 7.0,
    ] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.resize(284, 0);
    b.extend_from_slice(voxels);
    for v in [2000.0f32, 0.5, 30.0, 900.0, 256.0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(tags);
    b
}

fn tag(t: i32, len: i64, data: &[u8]) -> Vec<u8> {
    [&t.to_be_bytes()[..], &len.to_be_bytes(), data].concat()
}

fn read(p: &mut Process, name: &[u8], volume: bool, frame: i32) -> Option<Mri> {
    p.mgh_read(name, volume, frame).expect("no end")
}

#[test]
fn frames_not_read_are_passed_over_by_default() {
    let d = Dir::new("fs1485");
    let voxels: Vec<u8> = (1..=24).collect();
    let b = mgh([2, 2, 2, 3], 0, &voxels, &tag(3, 4, b"cmd\0"));
    for n in ["a.mgh", "a.mgz"] {
        let f = d.put(n, &b);
        for frame in [0, 1, 2, -2] {
            let (mut p, _, _) = proc(Fix);
            let m = read(&mut p, &f, true, frame).expect("a volume");
            assert_eq!((m.tr, m.te, m.ti, m.flip_angle), (2000.0, 30.0, 900.0, 0.5));
            assert_eq!(m.cmdlines, [b"cmd".to_vec()]);
            let from = frame.max(0) as usize * 8;
            let n = if frame < 0 { 16 } else { 8 };
            assert_eq!(m.voxels.as_deref(), Some(&voxels[from..from + n]));
            assert_eq!(noted(&p, "FS-1485"), frame != 2);
        }
        // the next frame's bytes, then the scan parameters', are a tag of a length no memory holds: FreeSurfer
        // ends there
        let (mut p, _, e) = proc(Reproduce);
        assert_eq!(p.mgh_read(&f, true, 1), Err(Stop::Exit(254)));
        assert!(noted(&p, "FS-1485"));
        assert!(
            e.text()
                .contains("skip_tag(): tag=1147207680, failed to calloc 0 bytes!\n"),
            "{}",
            e.text()
        );
    }
}

#[test]
fn a_header_cut_in_its_sizes_is_refused_by_default() {
    let d = Dir::new("fs167");
    let b = mgh([1, 1, 1, 1], 0, &[7], &[]);
    for cut in [4, 13, 23] {
        let f = d.put("c.mgz", &b[..cut]);
        let (mut p, _, e) = proc(Fix);
        assert!(read(&mut p, &f, true, -1).is_none());
        assert!(noted(&p, "FS-167"));
        assert!(e.text().ends_with(", -1): read error\n"), "{}", e.text());
    }
    // cut after the type: read as before
    let f = d.put("c.mgh", &b[..24]);
    let (mut p, _, _) = proc(Fix);
    assert!(read(&mut p, &f, false, -1).is_some());
}

#[test]
fn a_header_s_data_of_whole_pieces_is_passed_over() {
    let d = Dir::new("fs76");
    let f = d.put("a.mgz", &mgh([32, 32, 1, 1], 0, &[1; 1024], &[]));
    let (mut p, _, _) = proc(Fix);
    let m = read(&mut p, &f, false, -1).expect("a volume");
    assert_eq!(m.tr, 2000.0);
    // FreeSurfer reads it too: the last piece is the whole 1,024 bytes
    assert!(p.notices().as_slice().is_empty());
    // a volume without voxels is where FreeSurfer divides by 0
    let f = d.put("b.mgz", &mgh([0, 4, 4, 1], 0, &[], &[]));
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let m = read(&mut p, &f, false, -1).expect("a volume");
        assert_eq!(m.tr, 2000.0);
        assert!(noted(&p, "FS-76"));
        assert!(read(&mut p, &f, true, -1).is_some());
    }
}

#[test]
fn odd_tags_are_skipped_or_read_as_far_as_the_file_goes() {
    let d = Dir::new("tags");
    let t = [
        tag(9, 3, b"abc"),
        tag(3, 6, b"one\0xx"),
        tag(41, 4, b"ROW\0"),
        tag(3, -5, b"last"),
    ]
    .concat();
    let f = d.put("a.mgh", &mgh([1, 1, 1, 1], 0, &[7], &t));
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let m = read(&mut p, &f, true, -1).expect("a volume");
        assert_eq!(m.cmdlines, [b"one".to_vec(), b"last".to_vec()]);
        assert_eq!(m.pedir.as_deref(), Some(&b"ROW"[..]));
        assert!(noted(&p, "FS-253") && noted(&p, "FS-257"));
    }
    // more than 1,000 command lines end the program
    let f = d.put(
        "b.mgh",
        &mgh([1, 1, 1, 1], 0, &[7], &tag(3, 2, b"c\0").repeat(1001)),
    );
    let (mut p, _, e) = proc(Fix);
    assert_eq!(p.mgh_read(&f, true, -1), Err(Stop::Exit(254)));
    assert!(e.text().contains("too many commands (1000) in file"));
}

const XFM: &[u8] = b"MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n 1 0 0 2\n 0 1 0 3\n 0 0 2 4;\n";

#[test]
fn a_talairach_transform_is_found_and_read() {
    let d = Dir::new("tal");
    let named = d.put("t.xfm", XFM);
    let long = [b"x".repeat(1100), b"\0".to_vec()].concat();
    let t = [
        tag(31, long.len() as i64, &long),
        tag(31, named.len() as i64 + 1, &[&named[..], b"\0"].concat()),
    ]
    .concat();
    let f = d.put("a.mgh", &mgh([1, 1, 1, 1], 0, &[7], &t));
    let (mut p, _, _) = proc(Fix);
    let m = read(&mut p, &f, true, -1).expect("a volume");
    assert!(noted(&p, "FS-254"));
    assert_eq!(m.transform_fname, named);
    let x = m.transform.expect("a transform");
    assert_eq!((x.linear[3], x.linear[11], x.inverse[10]), (2.0, 4.0, 0.5));
    // the folder's own transform first; one that does not read leaves none, and no name
    std::fs::create_dir(d.0.join("transforms")).expect("a folder");
    let own = d.put("transforms/talairach.xfm", b"MNI Transform\n");
    let (mut p, _, e) = proc(Fix);
    let m = read(&mut p, &f, true, -1).expect("a volume");
    assert!(m.transform.is_none() && m.transform_fname.is_empty());
    let own = String::from_utf8_lossy(&own).into_owned();
    assert!(
        e.text()
            .contains(&format!("error loading transform from {own}"))
    );
}

#[test]
#[cfg(target_os = "linux")]
fn long_names_are_used_whole() {
    let d = Dir::new("long");
    let mut folder = d.0.clone();
    for _ in 0..5 {
        folder.push("n".repeat(240));
    }
    std::fs::create_dir_all(folder.join("transforms")).expect("a deep folder");
    std::fs::write(folder.join("transforms/talairach.xfm"), XFM).expect("the test's file");
    let b = mgh([1, 1, 1, 1], 0, &[7], &tag(31, 2, b"x\0"));
    std::fs::write(folder.join("a.mgh"), b).expect("the test's file");
    let name = folder.join("a.mgh").to_string_lossy().into_owned();
    let (mut p, _, _) = proc(Fix);
    let m = p
        .mri_read(name.as_bytes(), -1, true)
        .expect("no end")
        .expect("a volume");
    assert!(noted(&p, "FS-249") && noted(&p, "FS-254"));
    assert_eq!(m.geom.fname, name.as_bytes());
    assert!(m.transform.is_some());
}

#[test]
fn frames_after_the_name_are_taken_from_the_volume() {
    let d = Dir::new("frames");
    let floats: Vec<u8> = [1.0f32, 2.0, 3.0, 4.0]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    d.put("a.mgh", &mgh([2, 1, 1, 2], 3, &floats, &[]));
    let ask = |mode, what: &str, volume| {
        let (mut p, _, e) = proc(mode);
        let m = p.mri_read(&d.name(what), -1, volume).expect("no end");
        (m, noted(&p, "FS-255"), e.text())
    };
    let (m, _, _) = ask(Fix, "a.mgh#1", true);
    let m = m.expect("a volume");
    let want: Vec<u8> = [3.0f32, 4.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!((m.nframes, m.voxels.as_deref()), (1, Some(&want[..])));
    let (m, crash, _) = ask(Reproduce, "a.mgh#0:1", false);
    assert_eq!((m.expect("a header").nframes, crash), (2, true));
    // the first voxel that is not finite in FreeSurfer's order: x outermost, the frame innermost
    let bad = [1.0f32, 2.0, f32::NAN, f32::INFINITY];
    let bad: Vec<u8> = bad.iter().flat_map(|v| v.to_be_bytes()).collect();
    d.put("b.mgh", &mgh([2, 1, 1, 2], 3, &bad, &[]));
    let (m, _, e) = ask(Fix, "b.mgh#0", true);
    assert!(m.is_none());
    assert!(
        e.ends_with("nan_inf_check(): NaN at voxel 0, 0, 0, 1\n"),
        "{e}"
    );
    // a format whose reader is not built yet
    d.put("c.mnc", &[0; 400]);
    let (m, _, e) = ask(Fix, "c.mnc@mnc", true);
    assert!(
        m.is_none() && e.contains("larmorx does not read MINC files yet"),
        "{e}"
    );
}

#[test]
fn the_voxel_buffer_s_reading_and_its_time() {
    let d = Dir::new("fs256");
    let f = d.put(
        "a.mgz",
        &mgh([2, 1, 2, 2], 4, &(0..16).collect::<Vec<u8>>(), &[]),
    );
    let (mut p, o, _) = proc(Fix);
    p.env.set(b"FS_MGZIO_USEVOXELBUFREAD", b"1");
    p.env.set(b"FS_MGZIO_TIMING", b"1");
    let m = read(&mut p, &f, true, 1).expect("a volume");
    assert_eq!(
        m.voxels.as_deref(),
        Some(&[9, 8, 11, 10, 13, 12, 15, 14][..])
    );
    assert!(noted(&p, "FS-256"));
    let t = o.text();
    assert!(t.starts_with("INFO: Environment variable FS_MGZIO_TIMING set\nINFO: Environment variable FS_MGZIO_USEVOXELBUFREAD set\nmghRead(): read voxel buffer ...\nTotal time (mghRead) = 0."), "{t}");
    assert!(t.ends_with(" seconds (USEVOXELBUF)\n"), "{t}");
}

#[test]
fn registrations_of_long_words_and_of_transform_arrays() {
    let d = Dir::new("reg");
    let long = "s".repeat(1200);
    let numbers = "1 0 0 0  0 1 0 0  0 0 1 0  0 0 0 1";
    let f = d.put(
        "r.dat",
        format!("{long}\n1.5\n2.5\n0.1\n{numbers}\nFLOOR\n").as_bytes(),
    );
    let (mut p, _, _) = proc(Fix);
    let mut got = RegisterRead::default();
    assert_eq!(p.read_register(&f, &mut got), Ok(0));
    assert_eq!(got.subject.as_deref(), Some(long.as_bytes()));
    assert_eq!(
        (got.inplane, got.betplane, got.method),
        (Some(1.5), Some(2.5), Some(1))
    );
    assert!(noted(&p, "FS-258"));
    let f = d.put("e.lta", b"type = 1\nnxforms = 0\n");
    let (mut p, o, _) = proc(Fix);
    let mut got = RegisterRead::default();
    assert_eq!(p.read_register(&f, &mut got), Ok(0));
    assert_eq!(got.subject.as_deref(), Some(&b"subject-unknown"[..]));
    assert_eq!(
        (got.inplane, got.matrix, got.method),
        (Some(0.0), None, Some(0))
    );
    assert!(noted(&p, "FS-258"));
    assert_eq!(o.text(), "regio_read_register: loading lta\n");
}
