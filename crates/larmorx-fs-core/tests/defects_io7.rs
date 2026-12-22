// SPDX-License-Identifier: Apache-2.0
//! fs.io part 7's defects (`specs/freesurfer-io.md` §55.4) in both modes, and what the probe does
//! not reach (§55.5): long parameter names and values inside the readers, long study names, a
//! volume far larger than its file.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::{AcqpTimes, BrukerTransform, D3proc};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Environment, Process};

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
            std::env::temp_dir().join(format!("larmorx-defects-io7-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn put(&self, n: &str, b: &[u8]) -> Vec<u8> {
        let path = self.0.join(n);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the file's folder");
        std::fs::write(&path, b).expect("the test's file");
        format!("{}/{n}", self.0.to_string_lossy()).into_bytes()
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

const ACQP: &str = "##$ACQ_dim=3\n##$ACQ_flip_angle=90\n##$ACQ_repetition_time=1\n2000\n##$ACQ_echo_time=1\n10\n##$ACQ_inversion_time=1\n900\n##$ACQ_read_offset=1\n0\n##$ACQ_phase1_offset=1\n0\n##$ACQ_slice_offset=1\n0\n##$ACQ_grad_matrix=9\n1 0 0 0 1 0 0 0 1\n";

/// A study of 2 x 2 x 1 voxels.
fn study(d: &Dir, at: &str, word: &str, order: &str, voxels: &[u8], acqp: &str) -> Vec<u8> {
    d.put(&format!("{at}/method"), b"");
    d.put(&format!("{at}/acqp"), acqp.as_bytes());
    d.put(&format!("{at}/pdata/1/2dseq"), voxels);
    d.put(
        &format!("{at}/pdata/1/d3proc"),
        b"##$IM_SIX=2\n##$IM_SIY=2\n##$IM_SIZ=1\n",
    );
    d.put(
        &format!("{at}/pdata/1/reco"),
        format!(
            "##$RECO_transposition=1\n0\n##$RECO_fov=3\n2 2 1\n##$RECO_size=3\n2 2 1\n##$RECO_ft_size=3\n2 2 1\n##$RECO_wordtype={word}\n##$RECO_byte_order={order}\n"
        )
        .as_bytes(),
    );
    d.name(at)
}

fn read(p: &mut Process, name: &[u8]) -> Option<Mri> {
    p.bruker_read(name, true).expect("no end")
}

/// FS-402: a 32-bit study's voxels at their own size by default, FreeSurfer's 2 bytes a voxel with
/// `reproduce`; FS-403: a file of 2 bytes a voxel is then too short for the default.
#[test]
fn two_bytes_a_voxel() {
    let d = Dir::new("size");
    let bytes: Vec<u8> = (1..=16).collect();
    let s = study(&d, "s", "_32BIT_SGN_INT", "littleEndian", &bytes, ACQP);
    let (mut p, _, _) = proc(Fix);
    let m = read(&mut p, &s).expect("a volume");
    assert_eq!(m.kind, types::INT);
    assert_eq!(m.voxels.as_deref(), Some(&bytes[..]));
    assert!(noted(&p, "FS-402") && !noted(&p, "FS-403") && !noted(&p, "FS-401"));
    let (mut p, _, _) = proc(Reproduce);
    let m = read(&mut p, &s).expect("a volume");
    assert_eq!(
        m.voxels.as_deref(),
        Some(&[1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0][..])
    );
    assert!(noted(&p, "FS-402"));
    let s = study(&d, "t", "_32BIT_SGN_INT", "littleEndian", &bytes[..8], ACQP);
    let (mut p, _, _) = proc(Fix);
    assert!(read(&mut p, &s).is_none());
    assert!(noted(&p, "FS-403"));
    let (mut p, _, _) = proc(Reproduce);
    assert!(read(&mut p, &s).is_some());
}

/// A byte volume with FreeSurfer's reads: overlapping rows, the last past the volume dropped.
#[test]
fn a_byte_volume_overlaps() {
    let d = Dir::new("bytes");
    let f = d.put("v", &(1..=16).collect::<Vec<u8>>());
    for (mode, want) in [(Reproduce, [1, 2, 5, 6]), (Fix, [1, 2, 3, 4])] {
        let (mut p, _, _) = proc(mode);
        let mut m = Some(
            p.mri_alloc_sequence(2, 2, 1, types::UCHAR, 1)
                .expect("a volume"),
        );
        assert_eq!(p.read_bruker_volume(&mut m, &f), 1);
        assert_eq!(m.expect("kept").voxels.as_deref(), Some(&want[..]));
    }
}

/// FS-404: big-endian voxels swapped by default, as they are with `reproduce`.
#[test]
fn big_endian_voxels() {
    let d = Dir::new("order");
    let bytes: Vec<u8> = (1..=8).collect();
    let s = study(&d, "s", "_16BIT_SGN_INT", "bigEndian", &bytes, ACQP);
    let (mut p, _, _) = proc(Fix);
    let m = read(&mut p, &s).expect("a volume");
    assert_eq!(m.voxels.as_deref(), Some(&[2, 1, 4, 3, 6, 5, 8, 7][..]));
    assert!(noted(&p, "FS-404") && !noted(&p, "FS-402"));
    let (mut p, _, _) = proc(Reproduce);
    let m = read(&mut p, &s).expect("a volume");
    assert_eq!(m.voxels.as_deref(), Some(&bytes[..]));
    assert!(noted(&p, "FS-404"));
}

/// FS-401: a value the files do not give is 0 and noted, in both modes.
#[test]
fn a_missing_value_is_0() {
    let d = Dir::new("missing");
    let acqp = ACQP.replace("##$ACQ_echo_time=1\n10\n", "");
    let s = study(&d, "s", "_16BIT_SGN_INT", "littleEndian", &[0; 8], &acqp);
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let m = read(&mut p, &s).expect("a volume");
        assert_eq!((m.tr, m.te, m.ti), (2000.0, 0.0, 900.0));
        assert!(noted(&p, "FS-401"));
    }
}

/// FS-259: a long name and a long value inside a reader used whole.
#[test]
fn long_names_and_values() {
    let d = Dir::new("long");
    let name = "n".repeat(300);
    let f = d.put("a", format!("##{name}=1\n##$IM_SIX=4\n").as_bytes());
    // 127 bytes with the newline fit FreeSurfer's value buffer, 128 do not
    let fits = d.put("b", format!("##$IM_SIX={:>126}\n", 5).as_bytes());
    let long = d.put("c", format!("##$IM_SIX={:>127}\n", 6).as_bytes());
    for mode in [Fix, Reproduce] {
        for (f, width, note) in [(&f, 4, true), (&fits, 5, false), (&long, 6, true)] {
            let (mut p, _, _) = proc(mode);
            let mut r = D3proc::default();
            assert_eq!(p.read_bruker_d3proc(f, &mut r), 1);
            assert_eq!(r.width, width);
            assert_eq!(noted(&p, "FS-259"), note, "{width}");
        }
    }
    // the value of a word type, past FreeSurfer's buffer: its first 13 characters
    let f = d.put(
        "d",
        format!("##$RECO_wordtype=_32BIT_SGN_IN{}\n", "x".repeat(200)).as_bytes(),
    );
    let (mut p, _, _) = proc(Fix);
    let mut t = BrukerTransform::default();
    assert_eq!(p.read_bruker_reco(&f, &mut t), 1);
    assert_eq!(t.kind, types::INT);
}

/// FS-221: a study's file name of 1,024 bytes or more is used whole.
#[test]
fn a_long_study_name() {
    let d = Dir::new("name");
    let s = study(&d, "s", "_16BIT_SGN_INT", "littleEndian", &[0; 8], ACQP);
    for (dots, note) in [(0, false), (520, true)] {
        // macOS refuses a path of more than 1,024 bytes (its PATH_MAX), so no study can have such a
        // name there
        if note && cfg!(target_os = "macos") {
            continue;
        }
        let mut long = s.clone();
        for _ in 0..dots {
            long.extend_from_slice(b"/.");
        }
        let (mut p, _, _) = proc(Fix);
        assert!(read(&mut p, &long).is_some());
        assert_eq!(noted(&p, "FS-221"), note);
    }
}

/// The owner's lines and the messages that end without a newline.
#[test]
fn messages() {
    let d = Dir::new("messages");
    let f = d.put("a", b"ab##OWNER=x\none\n");
    let (mut p, o, e) = proc(Fix);
    let (mut a, mut t) = (AcqpTimes::default(), BrukerTransform::default());
    assert_eq!(p.read_bruker_acqp(&f, &mut a, &mut t), 1);
    assert_eq!(o.text(), "INFO: one\nINFO: one\n");
    assert_eq!(e.text(), "warning, no lines read by fgets\n");
    let (mut p, _, e) = proc(Fix);
    assert_eq!(p.read_bruker_acqp(b"no/such", &mut a, &mut t), 0);
    assert_eq!(e.text(), "ERROR: could not open acqpFile no/such");
    assert_eq!(p.errno, 2);
}

/// A damaged `d3proc` that asks for a volume far beyond its file: no volume, and no memory taken.
#[test]
#[cfg(target_pointer_width = "64")]
fn a_huge_volume_for_a_short_file() {
    let d = Dir::new("huge");
    let s = study(&d, "s", "_16BIT_SGN_INT", "littleEndian", &[0; 8], ACQP);
    d.put(
        "s/pdata/1/d3proc",
        b"##$IM_SIX=1000\n##$IM_SIY=500\n##$IM_SIZ=500\n",
    );
    let (mut p, _, _) = proc(Fix);
    assert!(read(&mut p, &s).is_none());
    assert!(noted(&p, "FS-403"));
}
