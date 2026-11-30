// SPDX-License-Identifier: Apache-2.0
//! fs.io part 1's defects (`specs/freesurfer-io.md` §9.4) in both modes, and what the probe does
//! not reach (§9.5): the clean room's own ends of FS-169, FS-172 and FS-175, an allocation the
//! probe's 1 GiB limit refuses, the compressed writer's own bytes (zlib's), a long read of a
//! damaged compressed file, a stream that fails other than at its end, `errno` on any platform.
//! Files in a temporary folder of each test's own.

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::{CFile, GzFile, Tsv, ZnzFile, errno_of};
use larmorx_fs_core::{Environment, Process, Stop};

fn proc(mode: UpstreamDefects) -> Process {
    Process::silent(Environment::new(), mode)
}

fn noted(p: &Process, id: &str) -> bool {
    p.notices().as_slice().iter().any(|n| n.defect.id == id)
}

/// A folder of the test's own, emptied, and a name in it as bytes.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d =
            std::env::temp_dir().join(format!("larmorx-defects-io-{tag}-{}", std::process::id()));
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

#[test]
fn fs49_fs167_a_number_cut_by_the_end_of_the_file() {
    let d = Dir::new("cut");
    let f = d.name("d.bin");
    std::fs::write(&*String::from_utf8_lossy(&f), [1u8, 2]).expect("data");
    for mode in [Fix, Reproduce] {
        let mut p = proc(mode);
        let mut fp = CFile::open(&f, b"rb").expect("opens");
        assert_eq!(p.fread_int(&mut fp), 0x0102_0000);
        assert!(noted(&p, "FS-49"));
        let mut p = proc(mode);
        let mut fp = CFile::open(&f, b"rb").expect("opens");
        assert_eq!(p.fread_float(&mut fp).to_bits(), 0x0102_0000);
        assert!(noted(&p, "FS-167"));
        // fread3's missing byte is defined: no notice
        let mut p = proc(mode);
        let mut fp = CFile::open(&f, b"rb").expect("opens");
        let mut v = 0x7e7e_7e7e;
        assert_eq!(p.fread3(&mut v, &mut fp), 0);
        assert_eq!(v, 0x0001_0200);
        assert!(p.notices().as_slice().is_empty());
        // an Ex reader keeps its variable's bytes, in memory order, reversed
        let mut p = proc(mode);
        let mut fp = CFile::open(&f, b"rb").expect("opens");
        let mut x = 0x1122_3344;
        assert_eq!(p.fread_int_ex(&mut x, &mut fp), 0);
        assert_eq!(x as u32, 0x0102_2211);
        assert_eq!(p.fread_int_ex(&mut x, &mut fp), 0);
        assert_eq!(x as u32, 0x1122_0201);
    }
}

#[test]
fn fs176_the_64_bit_numbers_both_ways() {
    let d = Dir::new("long");
    let f = d.name("o.bin");
    let w: i64 = 0x0102_0304_0506_0708;
    let v: i64 = (1 << 53) + 1;
    for mode in [Fix, Reproduce] {
        let mut p = proc(mode);
        let mut fp = CFile::open(&f, b"wb").expect("opens");
        assert_eq!(p.fwrite_long(w, &mut fp), 1);
        fp.close().expect("closes");
        let b = std::fs::read(&*String::from_utf8_lossy(&f)).expect("written");
        assert!(noted(&p, "FS-176"));
        if mode.reproduce() {
            // the byte-reversed number rounded through a double: wrong low bits in the first bytes
            assert_eq!(b, [0, 2, 3, 4, 5, 6, 7, 8]);
        } else {
            assert_eq!(b, w.to_be_bytes());
        }
        std::fs::write(&*String::from_utf8_lossy(&f), v.to_be_bytes()).expect("data");
        let mut p = proc(mode);
        let mut fp = CFile::open(&f, b"rb").expect("opens");
        let r = p.fread_long(&mut fp);
        assert!(noted(&p, "FS-176"));
        assert_eq!(r, if mode.reproduce() { 1 << 53 } else { v });
    }
    // small non-negative numbers are unchanged, no notice
    let mut p = proc(Reproduce);
    let mut fp = CFile::open(&f, b"wb").expect("opens");
    assert_eq!(p.fwrite_long(255, &mut fp), 1);
    assert!(!noted(&p, "FS-176"));
}

#[test]
fn fs168_fs169_names() {
    for mode in [Fix, Reproduce] {
        let mut p = proc(mode);
        assert_eq!(p.fio_dirname(Some(b"a/")), Some(b".".to_vec()));
        assert!(noted(&p, "FS-168"));
        assert_eq!(p.fio_dirname(Some(b"a//b")), Some(b"a/".to_vec()));
        assert_eq!(p.fio_dirname(Some(b"//")), Some(b"/".to_vec()));
        assert_eq!(p.fio_dirname(None), None);
        assert_eq!(
            p.fio_basename(Some(b"x.mgz"), Some(b".mgz")),
            Some(b"x".to_vec())
        );
        assert_eq!(
            p.fio_basename(Some(b".mgz"), Some(b".mgz")),
            Some(b".mgz".to_vec())
        );
        assert_eq!(p.fio_extension(Some(b"a.b/c")), Some(b"b/c".to_vec()));
        assert_eq!(p.fio_extension(Some(b"a.")), None);
    }
    // FS-169: a name of 2,000 bytes or more used whole (FreeSurfer aborts)
    let d = Dir::new("long-name");
    let mut base = d.name("d");
    std::fs::create_dir(&*String::from_utf8_lossy(&base)).expect("a folder");
    let short = base.len();
    while base.len() + 18 < 2000 {
        base.extend_from_slice(b"/.");
    }
    let fits = base.len() + 18 < 4096;
    for mode in [Fix, Reproduce] {
        let mut p = proc(mode);
        let r = p.fio_dir_is_writable(&base, 0);
        assert!(noted(&p, "FS-169"));
        if fits && cfg!(target_os = "linux") {
            assert_eq!(r, 1);
        }
        let mut p = proc(mode);
        assert_eq!(p.fio_dir_is_writable(&base[..short], 0), 1);
        assert!(!noted(&p, "FS-169"));
    }
}

fn read_table(mode: UpstreamDefects, d: &Dir, text: &[u8], debug: bool) -> (i32, Tsv, Process) {
    let f = d.name("t.tsv");
    std::fs::write(&*String::from_utf8_lossy(&f), text).expect("a table");
    let mut p = proc(mode);
    let mut t = Tsv {
        debug,
        ..Tsv::default()
    };
    let r = p.tsv_read(&mut t, &f);
    (r, t, p)
}

#[test]
fn fs170_fs171_fs172_tables() {
    let d = Dir::new("tsv");
    for mode in [Fix, Reproduce] {
        // FS-170: an empty file has no name
        let (r, t, p) = read_table(mode, &d, b"", false);
        assert_eq!(r, 1);
        assert!(t.headers.is_empty());
        assert!(noted(&p, "FS-170"));
        // FS-171: a bare newline is one empty name
        let (r, t, p) = read_table(mode, &d, b"\n1\n", false);
        assert_eq!(r, 0);
        assert_eq!(t.headers, vec![Vec::<u8>::new()]);
        assert_eq!(t.data, vec![vec![1.0]]);
        assert!(noted(&p, "FS-171"));
        // FS-172 where FreeSurfer moves on: its previous number with reproduce, else the error
        let (r, t, p) = read_table(mode, &d, b"a\n5\n-\n", false);
        assert!(noted(&p, "FS-172"));
        if mode.reproduce() {
            assert_eq!(r, 0);
            assert_eq!(t.data, vec![vec![5.0], vec![5.0]]);
        } else {
            assert_eq!(r, 1);
            assert_eq!(t.data, vec![vec![5.0]]);
        }
        // FS-172 where FreeSurfer reads for ever: the error in both modes
        let (r, t, p) = read_table(mode, &d, b"a\n1\nx\n", false);
        assert_eq!(r, 1);
        assert_eq!(t.data, vec![vec![1.0]]);
        assert!(noted(&p, "FS-172"));
        // before any number FreeSurfer's previous number is memory contents: 0 here
        let (r, t, _) = read_table(mode, &d, b"a\n-\n", false);
        if mode.reproduce() {
            assert_eq!((r, t.data), (0, vec![vec![0.0]]));
        } else {
            assert_eq!(r, 1);
        }
    }
    // the numbers' errno: ERANGE, then 0 at the end of the file
    let (r, t, p) = read_table(Fix, &d, b"a\n1e999", false);
    assert_eq!((r, t.data.len()), (0, 1));
    assert_eq!(p.errno, 34);
    let (_, _, p) = read_table(Fix, &d, b"a\n1e999\n", false);
    assert_eq!(p.errno, 0);
}

#[test]
fn fs173_formats_refused_in_both_modes() {
    let d = Dir::new("fmt");
    let t = Tsv {
        headers: vec![b"a".to_vec()],
        data: vec![vec![1.5]],
        debug: false,
    };
    for mode in [Fix, Reproduce] {
        for f in [
            &b"%d"[..],
            b"%s",
            b"%g %g",
            b"%Lf",
            b"%*g",
            b"%a",
            b"%n",
            &[b'x'; 999],
        ] {
            let mut p = proc(mode);
            assert_eq!(p.tsv_print(&t, f), 1, "{}", String::from_utf8_lossy(f));
            assert!(noted(&p, "FS-173"));
        }
        // a refused format leaves the file created and empty
        let o = d.name("o.tsv");
        let mut p = proc(mode);
        assert_eq!(p.tsv_write(&t, &o, b"%d"), 1);
        assert_eq!(
            std::fs::read(&*String::from_utf8_lossy(&o)).expect("made"),
            b""
        );
        let mut p = proc(mode);
        assert_eq!(p.tsv_write(&t, &o, b"%#.1g"), 0);
        assert_eq!(
            std::fs::read(&*String::from_utf8_lossy(&o)).expect("made"),
            b"a\n2.\n"
        );
        // no number to print: nothing refused
        let mut p = proc(mode);
        let names = Tsv {
            headers: vec![b"a".to_vec()],
            ..Tsv::default()
        };
        assert_eq!(p.tsv_print(&names, b"%d"), 0);
        assert!(!noted(&p, "FS-173"));
    }
}

#[test]
fn fs174_fs175_allocations_and_swaps() {
    for mode in [Fix, Reproduce] {
        let mut p = proc(mode);
        let status = if mode.reproduce() { 0 } else { 1 };
        assert_eq!(p.lcalloc(1 << 63, 2), Err(Stop::Exit(status)));
        assert!(noted(&p, "FS-174"));
        assert_eq!(p.lcalloc(u64::MAX, 1), Err(Stop::Exit(status)));
        assert_eq!(p.lcalloc(3, 4).expect("12 bytes"), vec![0u8; 12]);
        // past the probe's 1 GiB of address space, granted by a machine (not touched here)
        let mut p = proc(mode);
        let v = p.lcalloc((1 << 30) + 1, 1).expect("a GiB and a byte");
        assert_eq!(v.len(), (1 << 30) + 1);
        drop(v);
        // FS-175: the group past the buffer left as it is, its own bytes too
        let mut p = proc(mode);
        let mut b = vec![1u8, 2, 3, 4, 5, 6];
        assert_eq!(p.byteswapbuffloat(&mut b, 8), 0);
        assert_eq!(b, vec![4, 3, 2, 1, 5, 6]);
        assert!(noted(&p, "FS-175"));
        let mut p = proc(mode);
        let mut b = vec![1u8, 2, 3];
        assert_eq!(p.byteswapbufshort(&mut b, 1), 0);
        assert_eq!(b, vec![2, 1, 3]);
        assert_eq!(p.byteswapbufshort(&mut b, 0), 0);
        assert_eq!(p.byteswapbufdouble(&mut b, -3), 0);
        assert_eq!(b, vec![2, 1, 3]);
        assert!(!noted(&p, "FS-175"));
    }
}

#[test]
fn fs01_the_readers_error_lines() {
    let d = Dir::new("fs01");
    let f = d.name("d.bin");
    std::fs::write(&*String::from_utf8_lossy(&f), b"").expect("data");
    let mut p = proc(Reproduce);
    let mut fp = CFile::open(&f, b"rb").expect("opens");
    p.fread_double(&mut fp);
    assert!(noted(&p, "FS-01") && noted(&p, "FS-49"));
    let mut p = proc(Fix);
    let mut fp = CFile::open(&f, b"rb").expect("opens");
    p.fread_long(&mut fp);
    assert!(noted(&p, "FS-01"));
}

#[test]
fn compressed_bytes_are_zlibs() {
    let d = Dir::new("gz");
    let f = d.name("o.bin");
    let mut z = ZnzFile::open(&f, b"wb", true).expect("opens");
    let mut p = proc(Fix);
    for c in *b"abc" {
        assert_eq!(p.znzwrite1(i32::from(c), &mut z), 1);
    }
    z.close().expect("closes");
    // zlib 1.2.11's gzip stream of "abc" at its default level (header with OS 3, a fixed block,
    // the CRC-32 and the length)
    let want = [
        0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3, 0x4b, 0x4c, 0x4a, 0x06, 0x00, 0xc2, 0x41, 0x24, 0x35,
        3, 0, 0, 0,
    ];
    assert_eq!(
        std::fs::read(&*String::from_utf8_lossy(&f)).expect("written"),
        want
    );
}

#[test]
fn long_reads_of_a_damaged_compressed_file() {
    let d = Dir::new("damaged");
    let f = d.name("d.bin");
    let data: Vec<u8> = (0..40_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let mut w = GzFile::open(&f, b"wb6").expect("opens");
    assert_eq!(w.gzwrite(&data), 40_000);
    w.close().expect("closes");
    let path = String::from_utf8_lossy(&f).into_owned();
    let mut c = std::fs::read(&path).expect("written");
    let n = c.len();
    c[n - 6] ^= 0xff; // the CRC-32's third byte
    std::fs::write(&path, &c).expect("damaged");
    // once the buffer is empty, reads of 16,384 bytes or more decode straight into the caller's
    // memory: the read that reaches the damage returns -1, and every later one
    let mut g = GzFile::open(&f, b"rb").expect("opens");
    let mut buf = vec![0u8; 20_000];
    assert_eq!(g.gzread(&mut buf[..16_384]), 16_384);
    assert_eq!(g.gzread(&mut buf), 20_000);
    assert_eq!(buf, data[16_384..36_384]);
    assert_eq!(g.gzread(&mut buf), -1);
    assert_eq!(g.gzread(&mut buf[..1]), -1);
    // small reads: the 16,384-byte piece that holds the damage returns -1, none of its bytes
    let mut g = GzFile::open(&f, b"rb").expect("opens");
    let mut got = 0usize;
    let mut one = [0u8; 4096];
    loop {
        let k = g.gzread(&mut one);
        if k <= 0 {
            assert_eq!(k, -1);
            break;
        }
        got += k as usize;
    }
    assert_eq!(got, 2 * 16_384);
    // the same file whole: every byte, then the end
    std::fs::write(&path, {
        c[n - 6] ^= 0xff;
        &c
    })
    .expect("mended");
    let mut g = GzFile::open(&f, b"rb").expect("opens");
    let mut all = vec![0u8; 50_000];
    assert_eq!(g.gzread(&mut all), 40_000);
    assert!(g.gzeof());
}

#[test]
fn streams_that_fail_other_than_at_their_end() {
    let d = Dir::new("ebadf");
    let f = d.name("o.bin");
    let mut fp = CFile::open(&f, b"wb").expect("opens");
    let mut b = [0u8; 4];
    assert_eq!(fp.read_bytes(&mut b), (0, Some(9)));
    assert!(fp.ferror() && !fp.feof());
    let mut fp = CFile::open(&f, b"rb").expect("opens");
    assert_eq!(fp.write_bytes(b"x"), (0, Some(9)));
    assert!(fp.ferror());
    // a folder opens for reading on every platform, its reads fail with EISDIR
    let dn = d.name("");
    let mut fp = CFile::open(&dn, b"r").expect("a folder opens");
    assert_eq!(fp.read_bytes(&mut b), (0, Some(21)));
    let mut z = ZnzFile::open(&dn, b"rb", true).expect("a folder opens compressed");
    let mut p = proc(Fix);
    let mut v = 0;
    assert_eq!(p.znzread3(&mut v, &mut z), 1_431_655_765);
    assert_eq!(p.errno, 21);
    assert_eq!(CFile::open(b"", b"r").err(), Some(2));
}

#[test]
fn errno_numbers_are_linuxs() {
    use std::io::{Error, ErrorKind};
    for (k, n) in [
        (ErrorKind::NotFound, 2),
        (ErrorKind::PermissionDenied, 13),
        (ErrorKind::NotADirectory, 20),
        (ErrorKind::IsADirectory, 21),
        (ErrorKind::InvalidFilename, 36),
        (ErrorKind::AlreadyExists, 17),
    ] {
        assert_eq!(errno_of(&Error::from(k)), n, "{k:?}");
    }
}
