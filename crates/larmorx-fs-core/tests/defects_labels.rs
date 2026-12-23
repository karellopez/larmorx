// SPDX-License-Identifier: Apache-2.0
//! fs.labels' defects of the text colour tables (`specs/freesurfer-io.md` §74.4) in both modes, and what
//! the probe does not reach (§74.5): long lines, long `FREESURFER_HOME` names.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::labels::ctabops::{find_annotation, valid_entries};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::{ColorTable, ColorTableEntry};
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
        let d = std::env::temp_dir().join(format!(
            "larmorx-defects-labels-{tag}-{}",
            std::process::id()
        ));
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

fn full(n: usize) -> ColorTable {
    ColorTable {
        entries: (0..n)
            .map(|i| {
                Some(ColorTableEntry {
                    name: format!("e{i}").into_bytes(),
                    rgbai: [i as i32, 2, 3, 255],
                    ..ColorTableEntry::default()
                })
            })
            .collect(),
        ..ColorTable::default()
    }
}

/// FS-413: a negative structure number is an error, a larger one grows the table; with `reproduce`
/// both lines are left out.
#[test]
fn structures_outside_the_table() {
    let d = Dir::new("outside");
    let low = d.put("low", b"0 a 1 2 3 0\n-2 b 1 2 3 0\n3 c 1 2 3 0\n");
    let high = d.put("high", b"0 a 1 2 3 0\n2 b 1 2 3 0\n5 c#d 1 2 3 0\n");
    let (mut p, _, e) = proc(Fix);
    assert!(p.ctab_read_ascii(&low).is_none());
    assert!(e.text().contains("Line 2: negative structure index -2"));
    assert_eq!(p.gerror, -5);
    assert!(noted(&p, "FS-413"));
    let (mut p, _, _) = proc(Fix);
    let ct = p.ctab_read_ascii(&high).expect("a table");
    assert_eq!(ct.entries.len(), 6);
    assert_eq!(ct.entries[5].as_ref().expect("kept").name, b"c#d");
    assert!(noted(&p, "FS-413"));
    for f in [&low, &high] {
        let (mut p, _, _) = proc(Reproduce);
        let ct = p.ctab_read_ascii(f).expect("a table");
        assert_eq!(valid_entries(&ct), 2);
        assert!(noted(&p, "FS-413"));
    }
}

/// FS-414: a broken tissue-type line gives no tissue-type table by default, the earlier lines' values
/// with `reproduce`; a line of vertical tabs is skipped.
#[test]
fn broken_tissue_lines() {
    let d = Dir::new("tissue");
    let f = d.put("a", b"#ctTType 1 c 1 2 3 0\n#ctTType 2 x\n");
    let (mut p, o, _) = proc(Fix);
    assert!(p.ctab_read_ascii_tt_header(&f).is_none());
    assert!(o.text().ends_with(": #ctTType 2 x\n"));
    assert!(noted(&p, "FS-414"));
    let (mut p, _, _) = proc(Reproduce);
    let t = p.ctab_read_ascii_tt_header(&f).expect("a table");
    let e = t.entries[2].as_ref().expect("an entry");
    assert_eq!((e.name.as_slice(), e.rgbai), (&b"x"[..], [1, 2, 3, 255]));
    assert!(noted(&p, "FS-414"));
    let f = d.put("b", b"\x0b\x0c\n#ctTType 0 u 0 0 0 0\n");
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let t = p.ctab_read_ascii_tt_header(&f).expect("a table");
        assert_eq!(valid_entries(&t), 1);
        assert_eq!(e.text().is_empty(), mode == Fix);
        assert!(noted(&p, "FS-414"));
    }
    let f = d.put("c", b"#ctTType\n");
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        assert!(p.ctab_read_ascii_tt_header(&f).is_none());
        assert!(noted(&p, "FS-414"));
    }
}

/// FS-416: no default table after the messages of the environment that lacks it.
#[test]
fn no_default_table() {
    for mode in [Fix, Reproduce] {
        let (mut p, o, _) = proc(mode);
        assert!(p.ctab_read_default().is_none());
        assert_eq!(o.text(), "FREESURFER_HOME not defined\n");
        assert!(noted(&p, "FS-416"));
        let (mut p, _, _) = proc(mode);
        let r = p.tissue_type_schema(None, b"default-jan-2014");
        assert_eq!(r, Ok(Returned::Nothing));
        assert!(noted(&p, "FS-416"));
    }
}

/// §68: the default table read from a long `FREESURFER_HOME`, its messages twice.
#[test]
fn the_default_table() {
    let d = Dir::new("home");
    let text = b"0 a 1 2 3 0\n1 b 1 2 3 0\n1 c 4 5 6 0\n";
    d.put("FreeSurferColorLUT.txt", text);
    let mut home = d.name("");
    // macOS refuses a path of more than 1,024 bytes (its PATH_MAX), so no table can be read by a longer
    // name there
    let long = !cfg!(target_os = "macos");
    for _ in 0..if long { 700 } else { 0 } {
        home.extend_from_slice(b"./");
    }
    let (mut p, o, _) = proc(Fix);
    p.env.set(b"FREESURFER_HOME", &home);
    p.env.set(b"SUBJECTS_DIR", b"/none");
    let ct = p.ctab_read_default().expect("the table");
    assert_eq!(valid_entries(&ct), 2);
    assert_eq!(p.ctab_duplicates, 1);
    assert_eq!(o.text().matches("Duplicate structure index 1").count(), 2);
    let whole = home.len() + "/FreeSurferColorLUT.txt".len();
    assert_eq!(ct.fname.len(), whole.min(1023));
}

/// FS-417: empty places skipped, no `unknown` entry without place 0.
#[test]
fn empty_places() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        p.set_random_seed(7);
        let mut ct = full(4);
        ct.entries[0] = None;
        assert_eq!(p.ctab_unique(&mut ct, 100), Ok(0));
        assert!(ct.entries[0].is_none());
        assert_eq!(p.ctab_count_repeats(&ct, false), 0);
        assert!(noted(&p, "FS-417"));
        let (mut p, _, _) = proc(mode);
        p.set_random_seed(7);
        let none = p.ctab_alloc(0).expect("goes on").expect("a table");
        assert!(none.entries.is_empty() && noted(&p, "FS-417"));
    }
}

/// FS-418: a merge of more places grows the table by default; `reproduce` leaves them out.
#[test]
fn a_larger_merge() {
    for (mode, places) in [(Fix, 4), (Reproduce, 2)] {
        let (mut p, _, _) = proc(mode);
        let mut ct = full(2);
        assert_eq!(p.ctab_merge(&mut ct, &full(4)), 0);
        assert_eq!(ct.entries.len(), places);
        assert!(noted(&p, "FS-418"));
        // more places, but empty: nothing to write
        let (mut p, _, _) = proc(mode);
        let mut more = full(1);
        more.entries.resize(9, None);
        assert_eq!(p.ctab_merge(&mut ct, &more), 0);
        assert_eq!(ct.entries.len(), places);
        assert!(!noted(&p, "FS-418"));
    }
}

/// FS-420: sizes refused as a failed allocation.
#[test]
fn sizes_beyond_the_memory() {
    let d = Dir::new("size");
    let f = d.put("a", b"0 a 1 2 3 0\n16777216 b 1 2 3 0\n");
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        assert!(p.ctab_read_ascii(&f).is_none());
        assert!(e.text().contains("could not allocate 16777217 entries"));
        assert_eq!((p.errno, p.gerror), (12, -2));
        assert!(noted(&p, "FS-420"));
        let (mut p, _, e) = proc(mode);
        assert_eq!(p.ctab_alloc((1 << 20) + 1), Ok(None));
        assert!(
            e.text()
                .contains("CTABalloc: could not allocate 1048577 entries")
        );
        assert!(noted(&p, "FS-420"));
    }
}

/// FS-11: a lookup name of 1,024 bytes compared whole.
#[test]
fn long_lookup_names() {
    let mut ct = full(2);
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.ctab_name_to_index(&ct, &[b'n'; 1023]), -1);
    assert!(!noted(&p, "FS-11"));
    ct.entries[1].as_mut().expect("an entry").name = vec![b'n'; 1100];
    assert_eq!(p.ctab_name_to_index(&ct, &[b'N'; 1100]), 1);
    assert!(noted(&p, "FS-11"));
}

/// The lines of 1,024 bytes and more are taken in pieces, a comment's end included: a very long
/// comment's pieces are lines of their own.
#[test]
fn a_long_comment() {
    let d = Dir::new("long");
    let mut b = b"# ".to_vec();
    b.resize(1023, b'x');
    b.extend_from_slice(b"4 hidden 9 9 9 0\n1 b 1 2 3 0\n");
    let (mut p, _, _) = proc(Fix);
    let ct = p.ctab_read_ascii(&d.put("a", &b)).expect("a table");
    assert_eq!(ct.entries.len(), 5);
    assert_eq!(find_annotation(&ct, 0x09_0909), 4);
}

/// §71: a written table reads back as it was.
#[test]
fn written_and_read() {
    let d = Dir::new("write");
    let ct = full(40);
    let (mut p, _, _) = proc(Fix);
    let f = d.name("o.ctab");
    assert_eq!(p.ctab_write_file_ascii(&ct, &f), 0);
    let back = p.ctab_read_ascii(&f).expect("a table");
    for (a, b) in ct.entries.iter().zip(&back.entries) {
        let (a, b) = (a.as_ref().expect("full"), b.as_ref().expect("full"));
        assert_eq!((&a.name, a.rgbai), (&b.name, b.rgbai));
    }
    let (mut p, _, e) = proc(Fix);
    assert_eq!(p.ctab_write_file_ascii(&ct, b"no/such/file"), -1);
    assert_eq!(
        e.text(),
        "error: No such file or directory\nerror: CTABwriteFileASCII(no/such/file): could not open for writing\n\n"
    );
}
