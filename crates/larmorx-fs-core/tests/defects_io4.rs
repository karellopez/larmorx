// SPDX-License-Identifier: Apache-2.0
//! fs.io part 4's defects (`specs/freesurfer-io.md` §33.4) in both modes, and what the probe does
//! not reach (§33.5): FS-224's many short Signa files in one process, names of 1,024 bytes and
//! more (FS-221) in every helper, a case folder whose own name holds a dot, the DICOM probe's kept
//! answer and its debugging lines, FS-227's and FS-228's Manufacturers. Files in a temporary folder
//! of each test's own, named by absolute paths.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::format::{extension, ftype, signa_float, type_to_string};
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
            std::env::temp_dir().join(format!("larmorx-defects-io4-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn name(&self, n: &str) -> Vec<u8> {
        self.0.join(n).to_string_lossy().into_owned().into_bytes()
    }
    fn file(&self, n: &str, bytes: &[u8]) -> Vec<u8> {
        std::fs::write(self.0.join(n), bytes).expect("data");
        self.name(n)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A Data General float holding `v` (§31), big-endian.
fn dg(v: f64) -> [u8; 4] {
    if v == 0.0 {
        return [0; 4];
    }
    let s = if v < 0.0 { 0x8000_0000u32 } else { 0 };
    let mut a = v.abs();
    let mut e = 64u32;
    while a >= 1.0 {
        a /= 16.0;
        e += 1;
    }
    while a < 1.0 / 16.0 {
        a *= 16.0;
        e -= 1;
    }
    let f = ((a * f64::from(1u32 << 24) + 0.5) as u32).min((1 << 24) - 1);
    (s | ((e & 0x7f) << 24) | f).to_be_bytes()
}

/// A plausible GE Signa header (§31) with the image width's two bytes given.
fn signa_header(x: [u8; 2]) -> Vec<u8> {
    let mut h = vec![0u8; 14336];
    let mut put = |w: usize, b: &[u8]| h[2 * w..2 * w + b.len()].copy_from_slice(b);
    put(2697, &x);
    put(2698, &256i16.to_be_bytes());
    put(2250, &10i16.to_be_bytes());
    for (w, v) in [
        (2642, 2000e3),
        (2646, 30e3),
        (2648, 900e3),
        (2699, 0.9375e3),
        (2199, 240e3),
        (2612, -120e3),
        (2614, 95.5e3),
        (2616, -120e3),
        (2618, 95.5e3),
        (2620, -120e3),
        (2622, 95.5e3),
    ] {
        put(w, &dg(v));
    }
    h
}

/// One explicit little-endian data element.
fn el(g: u16, e: u16, vr: &str, val: &[u8], len: Option<u32>) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&g.to_le_bytes());
    b.extend_from_slice(&e.to_le_bytes());
    b.extend_from_slice(vr.as_bytes());
    let n = len.unwrap_or(val.len() as u32);
    if matches!(vr, "OB" | "OW" | "SQ" | "UT" | "UN") {
        b.extend_from_slice(&[0, 0]);
        b.extend_from_slice(&n.to_le_bytes());
    } else {
        b.extend_from_slice(&(n as u16).to_le_bytes());
    }
    b.extend_from_slice(val);
    b
}

/// A part-10 DICOM file in explicit little endian with the Manufacturer `manuf` (none: `None`).
fn dicom(manuf: Option<(&str, &[u8], Option<u32>)>) -> Vec<u8> {
    let mut ds = el(0x0008, 0x0016, "UI", b"1.2.840.10008.5.1.4.1.1.4\0", None);
    ds.extend(el(0x0008, 0x0060, "CS", b"MR", None));
    if let Some((vr, val, len)) = manuf {
        ds.extend(el(0x0008, 0x0070, vr, val, len));
    }
    ds.extend(el(0x0010, 0x0010, "PN", b"A^B ", None));
    let mut meta = el(0x0002, 0x0001, "OB", b"\0\x01", None);
    meta.extend(el(
        0x0002,
        0x0002,
        "UI",
        b"1.2.840.10008.5.1.4.1.1.4\0",
        None,
    ));
    meta.extend(el(0x0002, 0x0003, "UI", b"1.2.3.4\0", None));
    meta.extend(el(0x0002, 0x0010, "UI", b"1.2.840.10008.1.2.1\0", None));
    let glen = el(
        0x0002,
        0x0000,
        "UL",
        &(meta.len() as u32).to_le_bytes(),
        None,
    );
    let mut b = vec![0u8; 128];
    b.extend_from_slice(b"DICM");
    b.extend(glen);
    b.extend(meta);
    b.extend(ds);
    b
}

#[test]
fn words_and_names() {
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.string_to_type(b"MGZ"), ftype::MGH);
    assert_eq!(p.string_to_type(b"nii.gz"), ftype::UNKNOWN);
    assert_eq!(p.string_to_type(b""), ftype::UNKNOWN);
    assert_eq!(type_to_string(ftype::SIGNA), b"unknown");
    assert_eq!(type_to_string(ftype::SDT), b"varian");
    assert_eq!(p.mri_get_volume_name(b"a.mgz@1#2"), b"a.mgz".to_vec());
    assert_eq!(p.mri_get_volume_name(b"a#b@c#d"), b"a".to_vec());
    p.set_strip_pound(false);
    assert_eq!(p.mri_get_volume_name(b"a#b@c#d"), b"a#b".to_vec());
    assert_eq!(extension(b"a.b/c"), Some(&b"b/c"[..]));
    assert!(!noted(&p, "FS-221"));
}

#[test]
fn fs221_long_names_used_whole() {
    let d = Dir::new("221");
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.string_to_type(&[b'n'; 1030]), -1);
        assert!(noted(&p, "FS-221"));
        let (mut p, _, _) = proc(mode);
        let mut long = d.name(&"a".repeat(300));
        long.extend_from_slice(&[b'b'; 800]);
        long.extend_from_slice(b".nii");
        assert_eq!(p.mri_identify(&long), ftype::NII);
        assert!(noted(&p, "FS-221"));
        let (mut p, _, _) = proc(mode);
        let stem = vec![b'n'; 2000];
        assert_eq!(p.id_name_from_stem(&stem), None);
        assert!(noted(&p, "FS-221"));
        // Bruker's full names from 512 bytes: the folder's name is long, its files absent
        let (mut p, _, _) = proc(mode);
        let base = d.0.join("b".repeat(200));
        std::fs::create_dir_all(base.join("x".repeat(200)).join("y".repeat(100))).expect("folders");
        let full = base.join("x".repeat(200)).join("y".repeat(100));
        let name = full.to_string_lossy().into_owned().into_bytes();
        let (r, names) = p.check_bruker_files(&name, false);
        assert_eq!(r, 0);
        assert!(names[0].ends_with(b"/method"));
        assert!(noted(&p, "FS-221"));
    }
}

#[test]
fn fs222_mnc_gz_name_alone() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.is_mnc(b".gz"), 0);
        assert!(noted(&p, "FS-222"));
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.is_mnc(b"w/a.MNC.GZ"), 1);
        assert_eq!(p.is_mnc(b"mnc.gz"), 0);
        assert!(!noted(&p, "FS-222"));
    }
}

#[test]
fn fs223_mgh_test() {
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.is_mgh(b"a.mgz"), 1);
    assert_eq!(p.is_mgh(b"a.mgh.gz"), 1);
    assert_eq!(p.is_mgh(b".mgh"), 1);
    assert_eq!(p.is_mgh(b"mgh"), 0);
    assert!(noted(&p, "FS-223"));
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(p.is_mgh(b"a.mgz"), 0);
    assert_eq!(p.is_mgh(b".mgz"), 1);
    assert!(noted(&p, "FS-223"));
}

#[test]
fn fs224_many_short_signa_files() {
    let d = Dir::new("224");
    let n = d.file("s", &[0u8; 100]);
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        // more files than a process's usual 1,024 descriptors: each is closed
        for _ in 0..3000 {
            assert_eq!(p.is_signa(&n), 0);
        }
        assert_eq!(p.errno, 0);
        // no answer changes: nothing to tell
        assert!(!noted(&p, "FS-224"));
    }
}

#[test]
fn fs225_signa_integers() {
    let d = Dir::new("225");
    let ok = d.file("ok", &signa_header(256i16.to_be_bytes()));
    // 384 = 0x0180: FreeSurfer reads -128
    let odd = d.file("odd", &signa_header([0x01, 0x80]));
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.is_signa(&ok), 1);
    assert!(!noted(&p, "FS-225"));
    assert_eq!(p.is_signa(&odd), 1);
    assert!(noted(&p, "FS-225"));
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(p.is_signa(&ok), 1);
    assert_eq!(p.is_signa(&odd), 0);
    assert!(noted(&p, "FS-225"));
    // a folder leaves 21, a short file 0
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.is_signa(&d.name("")), 0);
    assert_eq!(p.errno, 21);
    assert_eq!(signa_float([0x40, 0, 0, 0]), 0.0005);
}

#[test]
fn fs226_extension_without_dot() {
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.id_extension_from_name(b"brainnii"), None);
    assert_eq!(
        p.id_extension_from_name(b"brain.nii"),
        Some(b"nii".to_vec())
    );
    assert_eq!(
        p.id_extension_from_name(b"xx.nii.gz"),
        Some(b"nii.gz".to_vec())
    );
    assert_eq!(
        p.id_extension_from_name(b"a_000.bfloat"),
        Some(b"bfloat".to_vec())
    );
    assert!(noted(&p, "FS-226"));
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(p.id_extension_from_name(b"brainnii"), Some(b"nii".to_vec()));
    assert_eq!(p.id_extension_from_name(b"xbhdr"), None);
    assert_eq!(p.id_extension_from_name(b"xxbhdr"), Some(b"bhdr".to_vec()));
    assert!(noted(&p, "FS-226"));
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.id_stem_from_name(b"a.w"), Some(b"a".to_vec()));
    assert_eq!(p.id_stem_from_name(b"ab"), None);
    assert_eq!(p.id_stem_from_name(b"x.nii.gz"), Some(b"x".to_vec()));
}

#[test]
fn dicom_probe_kept_answer_and_debugging() {
    let d = Dir::new("dcm");
    let f = d.file("i.dcm", &dicom(Some(("LO", b"SIEMENS ", None))));
    let (mut p, o, _) = proc(Fix);
    assert_eq!(p.is_dicom(&f), 1);
    assert_eq!(p.is_siemens_dicom_checked(&f).expect("no exit"), 1);
    // kept: the file removed, the same name answers 1 without opening it
    std::fs::remove_file(d.0.join("i.dcm")).expect("removed");
    assert_eq!(p.is_dicom(&f), 1);
    assert!(o.text().is_empty());
    // with debugging the steps run (and the missing file answers 0)
    p.env.set(b"FS_DICOM_DEBUG", b"1");
    assert_eq!(p.is_dicom(&f), 0);
    assert!(o.text().starts_with("Entering IsDICOM ("));
    // a text file: every attempt fails, the stack emptied at the end
    let t = d.file("t", b"hello world, no dicom here at all.");
    let (mut p, o, _) = proc(Fix);
    p.env.set(b"FS_DICOM_DEBUG", b"1");
    assert_eq!(p.is_dicom(&t), 0);
    let out = o.text();
    assert!(out.contains("Opening as littleendian\n"));
    assert!(out.contains("Opening as format conversion\nDCM_ILLEGALOPTION\nLeaving IsDICOM"));
    assert!(p.ctn_stack().entries().is_empty());
}

#[test]
fn dicom_manufacturers() {
    let d = Dir::new("man");
    for mode in [Fix, Reproduce] {
        // missing: the warnings, 0, the condition left on the stack
        let f = d.file("none", &dicom(None));
        let (mut p, o, _) = proc(mode);
        assert_eq!(p.is_siemens_dicom_checked(&f).expect("no exit"), 0);
        assert!(o.text().contains("WARNING: the result could be a mess.\n"));
        assert_eq!(p.ctn_stack().entries().len(), 1);
        // FS-227: a numeric Manufacturer of 8 bytes read as text
        let f = d.file("us", &dicom(Some(("US", b"SIEMENS ", None))));
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.is_siemens_dicom_checked(&f).expect("no exit"), 1);
        assert!(noted(&p, "FS-227"));
        // FS-228: OT, FreeSurfer's crash: 0
        let f = d.file("ot", &dicom(Some(("OT", b"SIEMENS ", None))));
        let (mut p, _, e) = proc(mode);
        assert_eq!(p.is_siemens_dicom_checked(&f).expect("no exit"), 0);
        assert!(noted(&p, "FS-228"));
        assert!(e.text().starts_with("AllocElementData: "));
        // UN: FreeSurfer's late message
        let f = d.file("un", &dicom(Some(("UN", b"SIEMENS ", None))));
        let (mut p, _, e) = proc(mode);
        assert_eq!(p.is_siemens_dicom_checked(&f).expect("no exit"), 1);
        assert_eq!(e.text(), "FreeElementData: 21 unrecognized");
        // a name that is not SIEMENS
        // (an even length: CTN refuses an odd one)
        let f = d.file("ge", &dicom(Some(("LO", b"GE MEDICAL SYSTEMS", None))));
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.is_dicom(&f), 1);
        assert_eq!(p.is_siemens_dicom_checked(&f).expect("no exit"), 0);
        assert_eq!(p.mri_identify(&f), ftype::DICOM);
    }
}

#[test]
fn identify_in_a_folder_with_a_dot() {
    // §33.5: a case folder whose own name holds a dot: the extension runs from it
    let d = Dir::new("dot.d");
    std::fs::create_dir_all(d.0.join("s.x")).expect("folder");
    let (mut p, _, _) = proc(Fix);
    let n = d.name("s.x/a");
    // no file: the extension "x/a" names no format, every test says no
    assert_eq!(p.mri_identify(&n), ftype::UNKNOWN);
    // a folder: COR
    assert_eq!(p.mri_identify(&d.name("s.x")), ftype::COR);
    // a gzip name of neither kind
    let (mut p, o, _) = proc(Fix);
    assert_eq!(p.mri_identify(b"w/a.img.gz"), -1);
    assert!(o.text().starts_with("INFO: Currently supports gzipped mgh"));
    assert_eq!(p.mri_identify(b"w/a.nii.gz"), ftype::NII);
    // IDisCurv: the open's errno kept
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.id_is_curv(&d.name("missing")), 0);
    assert_eq!(p.errno, 2);
    let c = d.file("c", &[0xff, 0xff, 0xff, 0]);
    assert_eq!(p.id_is_curv(&c), 1);
    assert_eq!(p.mri_identify(&c), ftype::CURV);
}

#[test]
fn bruker_messages() {
    let d = Dir::new("bruker");
    let b = d.0.join("b");
    std::fs::create_dir_all(b.join("pdata/1")).expect("folders");
    for f in [
        "method",
        "acqp",
        "pdata/1/2dseq",
        "pdata/1/d3proc",
        "pdata/1/reco",
    ] {
        std::fs::write(b.join(f), b"x").expect("file");
    }
    let n = d.name("b");
    let (mut p, o, e) = proc(Fix);
    let (r, names) = p.check_bruker_files(&n, true);
    assert_eq!(r, 1);
    assert!(names[4].ends_with(b"/pdata/1/reco"));
    let out = o.text();
    assert!(out.contains("INFO:      acqp "));
    assert_eq!(out.matches("INFO:    d3proc ").count(), 2);
    assert!(e.text().is_empty());
    assert_eq!(p.is_bruker(&n), 1);
    assert_eq!(p.mri_identify(&n), ftype::BRUKER);
    std::fs::remove_file(b.join("acqp")).expect("removed");
    let (mut p, _, e) = proc(Fix);
    assert_eq!(p.check_bruker_files(&n, true).0, 0);
    assert!(e.text().starts_with("ERROR: could not stat "));
    assert_eq!(p.errno, 2);
}
