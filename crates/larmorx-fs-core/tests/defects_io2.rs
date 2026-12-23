// SPDX-License-Identifier: Apache-2.0
//! fs.io part 2's defects (`specs/freesurfer-io.md` §18.4) in both modes, and what the probe does
//! not reach (§18.5): §17.1's rules where the probe's lines are memory lines (the frames' matrix
//! tags, the second geometry), the clean room's own ends of FS-178, FS-183 and FS-185 (lengths
//! beyond the probe's 1 GiB), a negative length given to a writer, streams that fail other than at
//! their end, round trips of every writer through its reader. Files in a temporary folder of each
//! test's own.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::ctabbin::Stream;
use larmorx_fs_core::io::fstags::double_to_float;
use larmorx_fs_core::io::{CFile, FsTags, NameField, ScanParams, StoredFrame, StoredGeom, ZnzFile};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::ctab::{ColorTable, ColorTableEntry};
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
    fn text(&self) -> Vec<u8> {
        self.0.lock().expect("buffer").clone()
    }
}

/// A process whose two streams are kept.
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

fn detail(p: &Process, id: &str) -> Option<String> {
    p.notices()
        .as_slice()
        .iter()
        .find(|n| n.defect.id == id)
        .map(|n| n.detail.clone())
}

fn noted(p: &Process, id: &str) -> bool {
    detail(p, id).is_some()
}

/// A folder of the test's own, emptied.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d =
            std::env::temp_dir().join(format!("larmorx-defects-io2-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn name(&self, n: &str) -> Vec<u8> {
        self.0.join(n).to_string_lossy().into_owned().into_bytes()
    }
    /// A file holding `bytes`: its name.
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

fn be32(v: i32) -> [u8; 4] {
    v.to_be_bytes()
}

fn be64(v: i64) -> [u8; 8] {
    v.to_be_bytes()
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

#[test]
fn a_number_cut_by_the_end_of_the_file_in_the_tag_starts() {
    let d = Dir::new("starts");
    // tag 31, then a length cut after 6 bytes: its last two bytes are the tag number's
    let f = d.file("a.bin", &cat(&[&be32(31), &[0, 0, 0, 0, 1, 2]]));
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&f, b"rb", false).expect("opens");
        let mut len = -7777;
        assert_eq!(p.znz_tag_read_start(&mut z, &mut len, 0), 31);
        let n = detail(&p, "FS-167").expect("noted");
        if mode.reproduce() {
            assert_eq!(len, 0x0000_0000_0102_001f);
            assert!(n.contains("as in FreeSurfer"), "{n}");
        } else {
            assert_eq!(len, 0x0000_0000_0102_0000);
            assert!(!n.contains("as in FreeSurfer"), "{n}");
        }
        // tag 30 at the very end of a C stream: the 32-bit length is the tag number's bytes
        let g = d.file("b.bin", &be32(30));
        let (mut p, _, _) = proc(mode);
        let mut fp = CFile::open(&g, b"rb").expect("opens");
        let mut len = -7777;
        assert_eq!(p.tag_read_start(&mut fp, &mut len), 30);
        assert_eq!(len, if mode.reproduce() { 29 } else { -1 });
        assert!(noted(&p, "FS-49"));
        // the end of the file met in the tag's number: no tag, and nothing that a correction changed
        let h = d.file("c.bin", &[0, 0]);
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&h, b"rb", false).expect("opens");
        let mut fp = CFile::open(&h, b"rb").expect("opens");
        let mut len = -7777;
        assert_eq!(p.znz_tag_read_start(&mut z, &mut len, 0), 0);
        assert_eq!(p.tag_read_start(&mut fp, &mut len), 0);
        assert_eq!(len, -7777);
        assert!(p.notices().as_slice().is_empty());
        // a number cut at a call's start is memory contents: 0 and the notice says so
        let mut z = ZnzFile::open(&h, b"rb", false).expect("opens");
        assert_eq!(p.znzread_int(&mut z), 0);
        let n = detail(&p, "FS-167").expect("noted");
        assert!(n.contains("memory contents"), "{n}");
        // a tag's data to the end of the file by a negative length: the system refuses the read
        let mut fp = CFile::open(&h, b"rb").expect("opens");
        let mut b = [9u8; 4];
        assert_eq!(p.tag_read(&mut fp, &mut b, -1), 0);
        assert_eq!((b, fp.ferror(), p.errno), ([0, 0, 9, 9], true, 14));
    }
}

/// An `.mgz` frame of type 0 (its stored form, §16) with the matrix tag's text.
fn frame0() -> Vec<u8> {
    let mut b = cat(&[
        &be32(0),
        &[0u8; 24],
        &be32(2),
        &[0u8; 8],
        &[0u8; 36],
        &be32(4),
    ]);
    b.extend_from_slice(&NameField::of(b"frame").0);
    b.extend_from_slice(&be32(3));
    b
}

#[test]
fn the_frames_matrix_tags_and_the_second_geometry() {
    let d = Dir::new("runs");
    // the frame's matrix tag (tag 0x7f00 for the test) cut 5 bytes into its length: the length's
    // last three bytes are the tag number's (its own call, read_tagid_len; FS-176's rounding keeps
    // them)
    let b = cat(&[&frame0(), &be32(0x7f00), &[1, 2, 3, 4, 5]]);
    let f = d.file("f.bin", &cat(&[&be32(42), &be64(12_880), &b]));
    for mode in [Fix, Reproduce] {
        let (mut p, out, _) = proc(mode);
        p.gdiag = 0x1_0000;
        let mut z = ZnzFile::open(&f, b"rb", false).expect("opens");
        let mut io = FsTags {
            fp: &mut z,
            nifti: false,
        };
        let mut len = 0;
        assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 42);
        let mut frames = vec![StoredFrame::default()];
        assert_eq!(p.fst_read_mri_frames(&mut io, &mut frames, len), 0);
        let text = String::from_utf8_lossy(&out.text()).into_owned();
        let want = if mode.reproduce() {
            0x0102_0304_0500_7f00i64
        } else {
            0x0102_0304_0500_0000
        };
        assert!(
            text.contains(&format!("read_mri_frame() TAG = 32512, len = {want:<6}")),
            "{text}"
        );
        assert_eq!(frames[0].label, 4);
        assert_eq!(frames[0].dof, 3);
        assert_eq!(frames[0].name.cstr(), b"frame");
        assert!(noted(&p, "FS-180"));
    }
    // the second geometry: its validity starts a run (memory contents), its width cut at 0 bytes
    // is the validity's bytes
    let one = cat(&[&be32(1), &be32(3), &be32(4), &be32(5), &[0u8; 60], &be32(0)]);
    let f = d.file("g.bin", &cat(&[&one, &be32(9)]));
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&f, b"rb", false).expect("opens");
        let mut io = FsTags {
            fp: &mut z,
            nifti: true,
        };
        let (mut a, mut b) = (StoredGeom::default(), StoredGeom::default());
        assert_eq!(p.fst_read_gcamorph_geom(&mut io, &mut a, &mut b, true), 0);
        assert_eq!((a.valid, a.width, a.height, a.depth), (1, 3, 4, 5));
        assert_eq!(b.valid, 9);
        assert_eq!(b.width, if mode.reproduce() { 9 } else { 0 });
        // the floats after the integers: the depth's bytes in file order, then reversed
        if mode.reproduce() {
            assert_eq!(b.xsize.to_bits(), 0x0000_0009);
            assert_eq!(b.ysize.to_bits(), 0x0900_0000);
        }
    }
}

#[test]
fn fs177_fs178_skips() {
    let d = Dir::new("skips");
    let f = d.file("s.bin", b"abc");
    for mode in [Fix, Reproduce] {
        let (mut p, _, err) = proc(mode);
        let mut fp = CFile::open(&f, b"rb").expect("opens");
        assert_eq!(p.tag_skip(&mut fp, 40, -1), Err(Stop::Exit(254)));
        let e = String::from_utf8_lossy(&err.text()).into_owned();
        assert!(e.starts_with("error: Cannot allocate memory\n"), "{e}");
        let shown = if mode.reproduce() { "4294967295" } else { "-1" };
        assert!(
            e.contains(&format!(
                "TAGskip: tag=40, failed to calloc {shown} bytes!\n"
            )),
            "{e}"
        );
        assert!(noted(&p, "FS-177"));
        // a length no machine holds ends the program too (both modes)
        for len in [1 << 40, i64::MAX] {
            let (mut p, _, err) = proc(mode);
            let mut fp = CFile::open(&f, b"rb").expect("opens");
            assert_eq!(p.tag_skip(&mut fp, 40, len), Err(Stop::Exit(254)));
            let e = String::from_utf8_lossy(&err.text()).into_owned();
            let shown = if mode.reproduce() {
                (len as u32).to_string()
            } else {
                len.to_string()
            };
            assert!(
                e.contains(&format!("tag=40, failed to calloc {shown} bytes!\n")),
                "{e}"
            );
        }
        // one that a large machine may hold reads what the file holds (both modes)
        let (mut p, _, _) = proc(mode);
        let mut fp = CFile::open(&f, b"rb").expect("opens");
        assert_eq!(p.tag_skip(&mut fp, 40, (1 << 40) - 1), Ok(3));
        assert!(noted(&p, "FS-178"));
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&f, b"rb", true).expect("opens");
        assert_eq!(p.znz_tag_skip(&mut z, 40, (1 << 33) + 5), Ok(3));
        assert!(noted(&p, "FS-178"));
        let (mut p, _, err) = proc(mode);
        let mut z = ZnzFile::open(&f, b"rb", false).expect("opens");
        let mut io = FsTags {
            fp: &mut z,
            nifti: false,
        };
        assert_eq!(p.fst_skip_tag(&mut io, 40, -3), Err(Stop::Exit(254)));
        let e = String::from_utf8_lossy(&err.text()).into_owned();
        assert!(
            e.contains("FStagsIO::skip_tag(): tag=40  , failed to calloc"),
            "{e}"
        );
        // the frames' rest beyond the machine's memory
        let g = d.file("f.bin", &frame0());
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&g, b"rb", false).expect("opens");
        let mut io = FsTags {
            fp: &mut z,
            nifti: false,
        };
        let mut frames = vec![StoredFrame::default()];
        assert_eq!(p.fst_read_mri_frames(&mut io, &mut frames, 1 << 40), 0);
        assert!(noted(&p, "FS-178"));
    }
}

#[test]
fn fs179_fs180_fs181_matrix_texts() {
    let d = Dir::new("mat");
    for mode in [Fix, Reproduce] {
        // FS-179: a first word of 1,700 bytes read whole (TAGreadMatrix)
        let mut t = vec![b'q'; 1700];
        t.extend_from_slice(b" 1 2 3");
        let f = d.file("t.bin", &t);
        let (mut p, _, _) = proc(mode);
        let mut fp = CFile::open(&f, b"rb").expect("opens");
        let m = p.tag_read_matrix(&mut fp);
        assert_eq!(
            (m.at(1, 1), m.at(1, 2), m.at(1, 3), m.at(1, 4)),
            (1.0, 2.0, 3.0, 0.0)
        );
        assert!(noted(&p, "FS-179"));
        assert!(fp.feof());
        assert_eq!(fp.ftell(), t.len() as i64);
        // FS-179 (znzReadMatrix: 100 bytes or more) and FS-180 (no NUL: the text ends there)
        let mut body = vec![b'q'; 150];
        body.extend_from_slice(b" 1.5 2.5");
        body.resize(1600, b' ');
        let mut s = cat(&[&be32(31), &be64(1600)]);
        s.extend_from_slice(&body);
        let g = d.file("z.bin", &s);
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&g, b"rb", false).expect("opens");
        let m = p.znz_read_matrix(&mut z);
        assert_eq!((m.at(1, 1), m.at(1, 2), m.at(1, 3)), (1.5, 2.5, 0.0));
        assert!(noted(&p, "FS-179") && noted(&p, "FS-180"));
        // FS-181: a smaller matrix written with 0 outside it, in both modes
        let mut small = Matrix::zeros(2, 2, MATRIX_REAL);
        small.set(1, 1, 1.0);
        small.set(2, 2, 2.0);
        let (mut p, _, _) = proc(mode);
        let text = p.matrix_tag_text(&small);
        let want = format!(
            "Matrix{}",
            [
                1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0
            ]
            .iter()
            .map(|v| format!(" {v:10.6}"))
            .collect::<String>()
        );
        assert_eq!(String::from_utf8_lossy(&text), want);
        assert!(noted(&p, "FS-181"));
    }
}

#[test]
fn fs182_fs184_fs193_lengths_and_the_command_line() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let args: Vec<Vec<u8>> = (0..5).map(|_| vec![b'a'; 1000]).collect();
        let (r, line) = p.tag_make_command_line_string(&args, 4096);
        assert_eq!((r, line.len()), (0, 5005));
        assert!(noted(&p, "FS-182"));
        let (mut p, _, _) = proc(mode);
        let l = p.getlen_gcamorph_labels(1024, 1024, 512, 4, true, true);
        assert_eq!(
            l,
            if mode.reproduce() {
                -2_147_483_648 + 12
            } else {
                2_147_483_660
            }
        );
        assert!(noted(&p, "FS-184"));
        let (mut p, _, _) = proc(mode);
        let g = p.getlen_gcamorph_geom(&[b'q'; 600], &[b'r'; 513], true, false, true);
        assert_eq!(
            g,
            if mode.reproduce() {
                160 + 1113
            } else {
                160 + 1024
            }
        );
        assert!(noted(&p, "FS-193"));
        // the other lengths (§14)
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.getlen_gcamorph_geom(b"a", b"", false, true, false), 1204);
        assert_eq!(p.getlen_mri_frames(3, false, true), 38_652);
        assert_eq!(p.getlen_mri_frames(3, true, false), 3096);
        assert_eq!(p.getlen_scan_parameters(None, true), 39);
        assert_eq!(p.getlen_scan_parameters(Some(b"ROW"), false), 24);
        assert_eq!(p.getlen_tag(12, 7, false, true), 11);
        assert_eq!(p.getlen_tag(12, 7, true, true), 19);
        assert!(p.notices().is_empty());
    }
}

#[test]
fn fs183_scan_parameter_lengths() {
    let d = Dir::new("scan");
    let sp = cat(&[
        &2.5f32.to_bits().to_be_bytes(),
        &900f32.to_bits().to_be_bytes(),
        &0.25f64.to_bits().to_be_bytes(),
        &3f32.to_bits().to_be_bytes(),
        b"COLxyz",
    ]);
    let f = d.file("s.bin", &sp);
    for mode in [Fix, Reproduce] {
        for (dlen, want, defect) in [
            (10i64, &b""[..], true),
            (20, &b""[..], false),
            (23, &b"COL"[..], false),
            (1 << 40, &b"COLxyz"[..], true),
        ] {
            let (mut p, _, _) = proc(mode);
            let mut z = ZnzFile::open(&f, b"rb", false).expect("opens");
            let mut io = FsTags {
                fp: &mut z,
                nifti: false,
            };
            let mut s = ScanParams::default();
            assert_eq!(p.fst_read_scan_parameters(&mut io, &mut s, dlen), 0);
            assert_eq!(
                (s.te, s.ti, s.flip_angle, s.field_strength),
                (2.5, 900.0, 0.25, 3.0)
            );
            assert_eq!(s.pedir.as_deref(), Some(want), "{dlen}");
            assert_eq!(noted(&p, "FS-183"), defect, "{dlen}");
        }
    }
}

/// An extension geometry without shears whose name length is `len`, followed by `tail`.
fn ext_geom(len: i32, tail: &[u8]) -> Vec<u8> {
    cat(&[
        &be32(1),
        &be32(3),
        &be32(4),
        &be32(5),
        &[0u8; 60],
        &be32(len),
        tail,
    ])
}

#[test]
fn fs185_fs186_names() {
    let d = Dir::new("names");
    let earlier = StoredGeom {
        name: NameField::of(&[b'q'; 900]),
        ..StoredGeom::default()
    };
    for mode in [Fix, Reproduce] {
        for (len, tail, want_fix, want_rep) in [
            (3, &b"abc"[..], 3usize, 900usize),
            (0, &b""[..], 0, 900),
            (-1, &b""[..], 0, 900),
            (600, &[b'n'; 600][..], 512, 900),
        ] {
            let f = d.file("g.bin", &ext_geom(len, tail));
            let (mut p, _, _) = proc(mode);
            let mut z = ZnzFile::open(&f, b"rb", false).expect("opens");
            let mut g = earlier.clone();
            p.vg_read(&mut z, &mut g, true, true);
            let n = g.name.cstr().len();
            assert_eq!(
                n,
                if mode.reproduce() { want_rep } else { want_fix },
                "{len}"
            );
            assert!(noted(&p, "FS-186"), "{len}");
        }
        // FS-185: a name length of 9,000,000 skipped (the file ends long before)
        let f = d.file("h.bin", &ext_geom(9_000_000, b"ab"));
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&f, b"rb", false).expect("opens");
        let mut g = StoredGeom::default();
        p.vg_read(&mut z, &mut g, true, true);
        assert_eq!(g.name.cstr(), b"ab");
        assert!(noted(&p, "FS-185"));
        // an .mgz name of 512 bytes over a longer one runs on (reproduce) or ends (fix)
        let mut b = cat(&[&be32(1), &be32(3), &be32(4), &be32(5), &[0u8; 60]]);
        b.extend_from_slice(&[b'm'; 512]);
        let f = d.file("m.bin", &b);
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&f, b"rb", false).expect("opens");
        let mut g = earlier.clone();
        p.vg_read(&mut z, &mut g, false, true);
        assert_eq!(
            g.name.cstr().len(),
            if mode.reproduce() { 900 } else { 512 }
        );
    }
}

/// A second-version table's bytes.
fn v2(n: i32, fname: &[u8], ents: &[(i32, &[u8], [i32; 4])]) -> Vec<u8> {
    let mut b = cat(&[
        &be32(-2),
        &be32(n),
        &be32(fname.len() as i32 + 1),
        fname,
        &[0],
    ]);
    b.extend_from_slice(&be32(ents.len() as i32));
    for (s, nm, c) in ents {
        b.extend_from_slice(&cat(&[&be32(*s), &be32(nm.len() as i32 + 1), nm, &[0]]));
        for v in c {
            b.extend_from_slice(&be32(*v));
        }
    }
    b
}

fn read_ct(p: &mut Process, f: &[u8], znz: bool) -> Option<ColorTable> {
    if znz {
        let mut z = ZnzFile::open(f, b"rb", false).expect("opens");
        p.ctab_read_from_binary(Some(Stream::Znz(&mut z)))
    } else {
        let mut fp = CFile::open(f, b"rb").expect("opens");
        p.ctab_read_from_binary(Some(Stream::C(&mut fp)))
    }
}

#[test]
fn fs187_to_fs192_fs194_colour_tables() {
    let d = Dir::new("ctab");
    for mode in [Fix, Reproduce] {
        for znz in [false, true] {
            // a whole table: the entries' floats are (float)i / 255.0
            let f = d.file("a.bin", &v2(3, b"lut", &[(2, b"b", [1, 2, 3, 0])]));
            let (mut p, _, _) = proc(mode);
            let ct = read_ct(&mut p, &f, znz).expect("a table");
            let e = ct.entries[2].as_ref().expect("entry 2");
            assert_eq!((e.name.as_slice(), e.rgbai), (&b"b"[..], [1, 2, 3, 255]));
            assert_eq!(e.rgbaf[0], (1.0f64 / 255.0) as f32);
            assert_eq!(e.rgbaf[3], 1.0);
            // FS-189: a structure number at the count: the error in both modes
            let f = d.file("b.bin", &v2(3, b"lut", &[(3, b"a", [1, 2, 3, 4])]));
            let (mut p, _, _) = proc(mode);
            assert!(read_ct(&mut p, &f, znz).is_none());
            assert!(noted(&p, "FS-189"));
            // FS-191: counts refused
            let f = d.file("c.bin", &v2((1 << 24) + 1, b"lut", &[]));
            let (mut p, _, _) = proc(mode);
            assert!(read_ct(&mut p, &f, znz).is_none());
            assert!(noted(&p, "FS-191"));
            let f = d.file("d.bin", &cat(&[&be32((1 << 20) + 1), &be32(4), b"lut\0"]));
            let (mut p, _, _) = proc(mode);
            assert!(read_ct(&mut p, &f, znz).is_none());
            assert!(noted(&p, "FS-191"));
            // FS-192: a table the file ends inside
            let whole = v2(3, b"lut", &[(0, b"a", [10, 20, 30, 0])]);
            let f = d.file("e.bin", &whole[..whole.len() - 2]);
            let (mut p, _, _) = proc(mode);
            let ct = read_ct(&mut p, &f, znz);
            assert!(noted(&p, "FS-192"));
            if mode.reproduce() {
                let e = ct.expect("returned").entries[0].clone().expect("entry 0");
                // the transparency's last two bytes are the blue's (a run of §17.1)
                assert_eq!(e.rgbai[3], 255 - 0x1e);
            } else {
                assert!(ct.is_none());
            }
            // FS-188: a first-version name length of 1,100: kept to 1,023 bytes
            let mut b = cat(&[&be32(1), &be32(4), b"lut\0", &be32(1100)]);
            b.extend_from_slice(&[b'n'; 1100]);
            for v in [1, 2, 3, 4] {
                b.extend_from_slice(&be32(v));
            }
            let f = d.file("f.bin", &b);
            let (mut p, _, _) = proc(mode);
            let ct = read_ct(&mut p, &f, znz).expect("a table");
            let e = ct.entries[0].as_ref().expect("entry 0");
            assert_eq!((e.name.len(), e.rgbai), (1023, [1, 2, 3, 251]));
            assert!(noted(&p, "FS-188"));
            // FS-187: a name length of 0 on a C stream or in a znz second version's entry
            let mut b = cat(&[
                &be32(-2),
                &be32(3),
                &be32(4),
                b"lut\0",
                &be32(1),
                &be32(0),
                &be32(0),
            ]);
            for v in [1, 2, 3, 4] {
                b.extend_from_slice(&be32(v));
            }
            let f = d.file("g.bin", &b);
            let (mut p, _, _) = proc(mode);
            let ct = read_ct(&mut p, &f, znz).expect("a table");
            assert_eq!(ct.entries[0].as_ref().expect("entry 0").name, b"");
            assert!(noted(&p, "FS-187"));
        }
        // FS-190: a znz second version's name of 1,100 bytes
        let mut b = cat(&[
            &be32(-2),
            &be32(3),
            &be32(4),
            b"lut\0",
            &be32(1),
            &be32(0),
            &be32(1100),
        ]);
        b.extend_from_slice(&[0x01; 1100]);
        for v in [1, 2, 3, 4] {
            b.extend_from_slice(&be32(v));
        }
        let f = d.file("h.bin", &b);
        let (mut p, _, _) = proc(mode);
        let ct = read_ct(&mut p, &f, true).expect("a table");
        let e = ct.entries[0].as_ref().expect("entry 0");
        if mode.reproduce() {
            assert_eq!(e.rgbai[0], 0x0101_0101);
        } else {
            assert_eq!(e.rgbai, [1, 2, 3, 251]);
        }
        assert!(noted(&p, "FS-190"));
        // FS-194 (kept): a first-version table with empty places counts them
        let ct = ColorTable {
            version: 1,
            fname: b"lut".to_vec(),
            entries: vec![
                Some(ColorTableEntry {
                    name: b"a".to_vec(),
                    rgbai: [1, 2, 3, 0],
                    ..ColorTableEntry::default()
                }),
                None,
            ],
            ..ColorTable::default()
        };
        let o = d.name("o.bin");
        let (mut p, _, _) = proc(mode);
        let mut fp = CFile::open(&o, b"wb").expect("opens");
        assert_eq!(
            p.ctab_write_into_binary(Some(&ct), Some(Stream::C(&mut fp))),
            0
        );
        fp.close().expect("closes");
        let b = std::fs::read(&*String::from_utf8_lossy(&o)).expect("written");
        assert_eq!(&b[..4], &be32(2));
        assert!(noted(&p, "FS-194"));
    }
}

#[test]
fn a_double_stored_as_a_float() {
    for (d, f) in [
        (0x7ff8_0000_0001_2345u64, 0x7fc0_0000u32),
        (0x7ff4_0000_2000_0001, 0x7fe0_0001),
        (0xfff8_0000_0000_0000, 0xffc0_0000),
        (0x7ff0_0000_0000_0001, 0x7fc0_0000),
        (0x47ef_ffff_efff_ffff, 0x7f7f_ffff),
        (0x47ef_ffff_f000_0000, 0x7f80_0000),
        (0x3ff0_0000_1000_0000, 0x3f80_0000),
        (0x3ff0_0000_3000_0000, 0x3f80_0002),
        (0x36a0_0000_0000_0000, 0x0000_0001),
        (0x8000_0000_0000_0000, 0x8000_0000),
    ] {
        assert_eq!(double_to_float(f64::from_bits(d)).to_bits(), f, "{d:016x}");
    }
}

#[test]
fn a_negative_length_given_to_a_writer() {
    let d = Dir::new("neg");
    let o = d.name("o.bin");
    let (mut p, _, _) = proc(Fix);
    let mut fp = CFile::open(&o, b"wb").expect("opens");
    assert_eq!(p.tag_write(&mut fp, 40, b"abc", -5), 0);
    fp.close().expect("closes");
    let b = std::fs::read(&*String::from_utf8_lossy(&o)).expect("written");
    assert_eq!(b, cat(&[&be32(40), &be64(-5)]));
}

#[test]
fn streams_that_fail_other_than_at_their_end() {
    let d = Dir::new("dir");
    let dn = d.name("");
    for mode in [Fix, Reproduce] {
        // a folder: every read fails with EISDIR (the error flag, not the end)
        let (mut p, _, _) = proc(mode);
        let mut fp = CFile::open(&dn, b"r").expect("a folder opens");
        assert!(p.ctab_read_from_binary(Some(Stream::C(&mut fp))).is_none());
        assert_eq!(p.errno, 21);
        assert!(fp.ferror() && !fp.feof());
        let (mut p, _, _) = proc(mode);
        let mut fp = CFile::open(&dn, b"r").expect("a folder opens");
        let m = p.tag_read_matrix(&mut fp);
        assert_eq!(m.numbers(), 16);
        assert_eq!(p.errno, 21);
        let (mut p, _, _) = proc(mode);
        let mut z = ZnzFile::open(&dn, b"rb", true).expect("a folder opens compressed");
        let mut io = FsTags {
            fp: &mut z,
            nifti: false,
        };
        let mut g = StoredGeom::default();
        p.fst_read_ras_xform(&mut io, &mut g);
        assert_eq!(p.errno, 21);
        // a stream opened for writing: its reads fail with EBADF
        let o = d.name("w.bin");
        let (mut p, _, _) = proc(mode);
        let mut fp = CFile::open(&o, b"wb").expect("opens");
        let mut len = -7777;
        assert_eq!(p.tag_read_start(&mut fp, &mut len), 0);
        assert_eq!(p.errno, 9);
    }
}

#[test]
fn every_writer_read_back() {
    let d = Dir::new("trip");
    for nifti in [false, true] {
        for gz in [false, true] {
            let o = d.name("o.bin");
            let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
            for k in 0..16 {
                m.set(k / 4 + 1, k % 4 + 1, k as f32 * 0.5 - 3.0);
            }
            let ct = ColorTable {
                version: 2,
                fname: b"lut.txt".to_vec(),
                entries: vec![
                    None,
                    Some(ColorTableEntry {
                        name: b"Left".to_vec(),
                        rgbai: [10, 20, 30, 255],
                        ..ColorTableEntry::default()
                    }),
                ],
                ..ColorTable::default()
            };
            let mut g = StoredGeom::default();
            (g.width, g.height, g.depth, g.valid) = (3, 4, 5, 1);
            g.c = [10.0, 20.0, 30.0];
            g.name = NameField::of(b"orig.mgz");
            let mut fr = StoredFrame {
                kind: 1,
                te: 2.0,
                tm: 7.5,
                label: 4,
                name: NameField::of(b"frame"),
                thresh: 0.5,
                units: 1,
                d: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 1000.0],
                ramp: [10, 12, 14, 16],
                flat: [11, 13, 15, 17],
                amp: [1.5, 2.5, 3.5, 4.5],
                ..StoredFrame::default()
            };
            fr.m_ras2vox = Some(m.clone());
            let sp = ScanParams {
                te: 2.0,
                ti: 8.0,
                flip_angle: 0.25,
                field_strength: 3.0,
                pedir: Some(b"ROW".to_vec()),
            };
            let (mut p, _, _) = proc(Reproduce);
            {
                let mut z = ZnzFile::open(&o, b"wb", gz).expect("opens");
                let mut io = FsTags { fp: &mut z, nifti };
                assert_eq!(p.fst_write_matrix(&mut io, &m, 31), 0);
                assert_eq!(p.fst_write_old_colortable(&mut io, Some(&ct)), 0);
                assert_eq!(
                    p.fst_write_mri_frames(&mut io, std::slice::from_ref(&fr)),
                    0
                );
                assert_eq!(p.fst_write_gcamorph_geom(&mut io, &g, &g, false), Ok(0));
                assert_eq!(p.fst_write_gcamorph_meta(&mut io, 1, 2, 0.5), 0);
                assert_eq!(
                    p.fst_write_gcamorph_labels(&mut io, 1, 2, 2, &[1, -1, 41, 7]),
                    0
                );
                assert_eq!(p.fst_write_dof(&mut io, 9), 0);
                assert_eq!(p.fst_write_scan_parameters(&mut io, &sp), 0);
                assert_eq!(p.fst_write_ras_xform(&mut io, &g), 0);
                assert_eq!(p.fst_write_ras_xform_extra(&mut io, &g), 0);
                assert_eq!(p.fst_write_endtag(&mut io), 0);
                z.close().expect("closes");
            }
            let mut z = ZnzFile::open(&o, b"rb", gz).expect("opens");
            let mut io = FsTags { fp: &mut z, nifti };
            let mut len = 0;
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 31);
            assert_eq!(p.fst_read_matrix(&mut io), m);
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 1);
            let back = p.fst_read_old_colortable(&mut io).expect("a table");
            assert_eq!(
                back.entries[1].as_ref().expect("entry").rgbai,
                [10, 20, 30, 255]
            );
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 42);
            let mut frames = vec![StoredFrame::default()];
            p.fst_read_mri_frames(&mut io, &mut frames, len);
            if nifti {
                assert_eq!((frames[0].label, frames[0].thresh), (4, 0.5));
                assert_eq!(frames[0].name, fr.name);
            } else {
                assert_eq!(frames[0], fr);
            }
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 15);
            let (mut a, mut b) = (StoredGeom::default(), StoredGeom::default());
            p.fst_read_gcamorph_geom(&mut io, &mut a, &mut b, false);
            assert_eq!((a.clone(), b), (g.copy(), g.copy()));
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 13);
            assert_eq!(p.fst_read_gcamorph_meta(&mut io), (0, 1, 2, 0.5));
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 12);
            let mut labels = vec![0; 4];
            p.fst_read_gcamorph_labels(&mut io, &mut labels);
            assert_eq!(labels, [1, -1, 41, 7]);
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 7);
            assert_eq!(p.fst_read_dof(&mut io), (0, 9));
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 45);
            let mut s = ScanParams::default();
            p.fst_read_scan_parameters(&mut io, &mut s, len);
            assert_eq!(s, sp);
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 8);
            let mut h = StoredGeom::default();
            p.fst_read_ras_xform(&mut io, &mut h);
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), 9);
            p.fst_read_ras_xform_extra(&mut io, &mut h);
            assert_eq!((h.c, h.width, h.depth), (g.c, 3, 5));
            assert_eq!(p.fst_read_tagid_len(&mut io, &mut len, 0), -1);
            assert_eq!(len, 1);
            assert!(p.notices().is_empty(), "{:?}", p.notices());
        }
    }
}
