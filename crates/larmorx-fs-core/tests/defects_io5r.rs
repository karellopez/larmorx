// SPDX-License-Identifier: Apache-2.0
//! fs.io part 5's readers (`specs/freesurfer-io.md` §37, §38): every defect of §39.4 they hold in
//! both modes, on `.mat` files the test builds (version 4 and 5, plain and compressed, both byte
//! orders, every number type), and what the probe does not reach: columns longer than a block,
//! many files read in one program (FS-242).

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::zlib::compress_vec;
use larmorx_fs_core::io::{MatData, matread::MAT_BYTE, matread::MAT_FLOAT};
use larmorx_fs_core::maths::matrix::Matrix;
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

/// A file of the test's own, removed at its end.
struct Mat(std::path::PathBuf);

impl Mat {
    fn new(tag: &str, bytes: &[u8]) -> Mat {
        let f = std::env::temp_dir().join(format!(
            "larmorx-defects-io5r-{tag}-{}.mat",
            std::process::id()
        ));
        std::fs::write(&f, bytes).expect("the test's file");
        Mat(f)
    }
    fn name(&self) -> Vec<u8> {
        self.0.to_string_lossy().into_owned().into_bytes()
    }
}

impl Drop for Mat {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn w32(big: bool, v: i64) -> [u8; 4] {
    let v = v as u32;
    if big {
        v.to_be_bytes()
    } else {
        v.to_le_bytes()
    }
}

/// One number of kind d, f, i, u, h, H, b, B in a byte order.
fn number(big: bool, kind: char, v: f64) -> Vec<u8> {
    let mut b = match kind {
        'd' => v.to_be_bytes().to_vec(),
        'f' => (v as f32).to_be_bytes().to_vec(),
        'i' => (v as i32).to_be_bytes().to_vec(),
        'u' => (v as u32).to_be_bytes().to_vec(),
        'h' => (v as i16).to_be_bytes().to_vec(),
        'H' => (v as u16).to_be_bytes().to_vec(),
        'b' => (v as i8).to_be_bytes().to_vec(),
        _ => vec![v as u8],
    };
    if !big {
        b.reverse();
    }
    b
}

/// Numbers that a kind holds and FreeSurfer's readings change.
fn values(kind: char, n: usize) -> Vec<f64> {
    let some: &[f64] = match kind {
        'd' | 'f' => &[1.5, -2.25, 1000.0, 0.0, -0.5, 77.0],
        'i' => &[1.0, -1.0, 2147483584.0, -2147483648.0, 65536.0, 7.0],
        'u' => &[1.0, 4294967040.0, 2147483648.0, 0.0, 65536.0, 7.0],
        'h' => &[1.0, -1.0, 32767.0, -32768.0, 256.0, 7.0],
        'H' => &[1.0, 65535.0, 32768.0, 0.0, 256.0, 7.0],
        'b' => &[1.0, -1.0, 127.0, -128.0, 0.0, 7.0],
        _ => &[1.0, 255.0, 128.0, 0.0, 200.0, 7.0],
    };
    (0..n).map(|i| some[i % 6]).collect()
}

/// A version 4 variable: `vals` column by column (twice as many when complex).
#[allow(clippy::too_many_arguments)]
fn v4(
    big: bool,
    code: i64,
    rows: i64,
    cols: i64,
    cplx: bool,
    name: &[u8],
    kind: char,
    vals: &[f64],
) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [
        code + if big { 1000 } else { 0 },
        rows,
        cols,
        i64::from(cplx),
        name.len() as i64 + 1,
    ] {
        b.extend_from_slice(&w32(big, v));
    }
    b.extend_from_slice(name);
    b.push(0);
    for v in vals {
        b.extend_from_slice(&number(big, kind, *v));
    }
    b
}

fn element(big: bool, typ: i64, data: &[u8], small: bool) -> Vec<u8> {
    let mut b = Vec::new();
    if small && !data.is_empty() && data.len() <= 4 {
        b.extend_from_slice(&w32(big, ((data.len() as i64) << 16) | typ));
        b.extend_from_slice(data);
        b.resize(8, 0);
    } else {
        b.extend_from_slice(&w32(big, typ));
        b.extend_from_slice(&w32(big, data.len() as i64));
        b.extend_from_slice(data);
        b.resize(b.len().next_multiple_of(8), 0);
    }
    b
}

/// A version 5 file of one matrix; `zip`: compressed.
#[allow(clippy::too_many_arguments)]
fn v5(
    big: bool,
    typ: i64,
    kind: char,
    dims: &[i64],
    cplx: bool,
    name: &[u8],
    vals: &[f64],
    zip: bool,
) -> Vec<u8> {
    let mut e = Vec::new();
    let mut flags = w32(big, 6 | if cplx { 0x0800 } else { 0 }).to_vec();
    flags.extend_from_slice(&[0; 4]);
    e.extend(element(big, 6, &flags, false));
    let d: Vec<u8> = dims.iter().flat_map(|v| w32(big, *v)).collect();
    e.extend(element(big, 5, &d, false));
    e.extend(element(big, 1, name, true));
    let n = dims.iter().product::<i64>().max(0) as usize;
    for part in vals.chunks(n.max(1)) {
        let b: Vec<u8> = part.iter().flat_map(|v| number(big, kind, *v)).collect();
        e.extend(element(big, typ, &b, true));
    }
    let mut m = w32(big, 14).to_vec();
    m.extend_from_slice(&w32(big, e.len() as i64));
    m.extend(e);
    if zip {
        let z = compress_vec(&m, 6).expect("a stream");
        m = w32(big, 15).to_vec();
        m.extend_from_slice(&w32(big, z.len() as i64));
        m.extend(z);
    }
    let mut b = b"MATLAB 5.0 MAT-file, a test's".to_vec();
    b.resize(124, b' ');
    b.extend_from_slice(if big { b"\x01\x00MI" } else { b"\x00\x01IM" });
    b.extend(m);
    b
}

const V4_KINDS: [(i64, char); 6] = [
    (0, 'd'),
    (10, 'f'),
    (20, 'i'),
    (30, 'h'),
    (40, 'H'),
    (50, 'B'),
];
const V5_KINDS: [(i64, char); 8] = [
    (1, 'b'),
    (2, 'B'),
    (3, 'h'),
    (4, 'H'),
    (5, 'i'),
    (6, 'u'),
    (7, 'f'),
    (9, 'd'),
];

/// Whether `m` is the matrix of `vals` (column by column, the imaginary part after the real).
fn holds(m: &Matrix, rows: i32, cols: i32, cplx: bool, vals: &[f64]) -> bool {
    let n = (rows * cols) as usize;
    m.rows == rows
        && m.cols == cols
        && m.is_complex() == cplx
        && (0..n).all(|k| {
            let (r, c) = ((k as i32) % rows + 1, (k as i32) / rows + 1);
            if cplx {
                m.pair(r, c) == (vals[k] as f32, vals[n + k] as f32)
            } else {
                m.at(r, c) == vals[k] as f32
            }
        })
}

#[test]
fn every_version_4_type_reads_its_numbers_by_default() {
    for big in [false, true] {
        for (code, kind) in V4_KINDS {
            for cplx in [false, true] {
                let vals = values(kind, if cplx { 12 } else { 6 });
                let f = Mat::new("v4", &v4(big, code, 2, 3, cplx, b"v", kind, &vals));
                let (mut p, _, e) = proc(Fix);
                let m = p
                    .matlab_read2(&f.name())
                    .expect("no end")
                    .expect("a matrix");
                assert!(holds(&m, 2, 3, cplx, &vals), "{big} {kind} {cplx}");
                assert_eq!(e.text(), "");
                for (id, yes) in [
                    ("FS-230", !big && code != 0),
                    ("FS-231", kind == 'h' || kind == 'H'),
                    ("FS-232", kind == 'i'),
                    ("FS-233", kind == 'B'),
                    ("FS-234", kind == 'f' && big),
                    ("FS-235", cplx && kind != 'd'),
                    ("FS-245", false),
                ] {
                    assert_eq!(noted(&p, id), yes, "{id} {big} {kind} {cplx}");
                }
                let (mut p, _, _) = proc(Fix);
                let m = p
                    .read_matlab_file_variable(&f.name(), b"v")
                    .expect("no end");
                assert!(cplx || holds(&m.expect("v"), 2, 3, false, &vals));
            }
        }
    }
}

#[test]
fn every_version_5_file_reads_its_numbers_by_default() {
    for zip in [false, true] {
        for big in [false, true] {
            for (typ, kind) in V5_KINDS {
                for name in [
                    b"".as_slice(),
                    b"a",
                    b"abcd",
                    b"abcde",
                    b"abcdefgh",
                    b"abcdefghi",
                ] {
                    for (rows, cols) in [(2, 3), (1, 1), (1, 3)] {
                        for cplx in [false, true] {
                            let n = (rows * cols) as usize;
                            let vals = values(kind, if cplx { 2 * n } else { n });
                            let dims = [i64::from(rows), i64::from(cols)];
                            let f =
                                Mat::new("v5", &v5(big, typ, kind, &dims, cplx, name, &vals, zip));
                            let (mut p, o, e) = proc(Fix);
                            let m = p
                                .matlab_read2(&f.name())
                                .expect("no end")
                                .expect("a matrix");
                            let what = format!("{zip} {big} {kind} {name:?} {rows}x{cols} {cplx}");
                            assert!(holds(&m, rows, cols, cplx, &vals), "{what}");
                            assert_eq!(o.text(), "", "{what}");
                            assert_eq!(e.text().is_empty(), !zip, "{what}: {}", e.text());
                            assert_eq!(noted(&p, "FS-240"), zip, "{what}");
                            assert_eq!(noted(&p, "FS-236"), cplx, "{what}");
                            assert_eq!(noted(&p, "FS-238"), name.len() % 8 == 0, "{what}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn freesurfer_s_readings_come_back_with_reproduce() {
    // FS-230: a little-endian matrix of singles taken for the other order: its name's length
    let f = Mat::new(
        "fs230",
        &v4(false, 10, 2, 3, false, b"v", 'f', &values('f', 6)),
    );
    let (mut p, _, e) = proc(Reproduce);
    assert!(p.matlab_read2(&f.name()).expect("no end").is_none());
    assert!(noted(&p, "FS-230"));
    assert!(
        e.text()
            .starts_with("error: matfile: only read 26 bytes of name (33554432 specified)")
    );
    // FS-231: 16-bit numbers never read
    let f = Mat::new(
        "fs231",
        &v4(true, 30, 2, 3, false, b"v", 'h', &values('h', 6)),
    );
    let (mut p, _, e) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert!(holds(&m, 2, 3, false, &[0.0; 6]));
    assert!(
        e.text()
            .starts_with("error: matfile: could not read val[0, 0] from .mat file\n")
    );
    assert!(noted(&p, "FS-231") && !noted(&p, "FS-245"));
    // ... and one whose file ends one byte into it takes that byte (its other byte 0)
    let one = v4(true, 30, 1, 1, false, b"v", 'h', &[258.0]);
    let f = Mat::new("fs231b", &one[..one.len() - 1]);
    let (mut p, _, _) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert_eq!(m.at(1, 1), 256.0);
    assert!(noted(&p, "FS-245"));
    // FS-232: 8 bytes an integer, the read failing half-way
    let f = Mat::new(
        "fs232",
        &v4(true, 20, 2, 2, false, b"v", 'i', &[1.0, 2.0, 3.0, 4.0]),
    );
    let (mut p, _, e) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert!(holds(&m, 2, 2, false, &[1.0, 3.0, 0.0, 0.0]));
    assert!(
        e.text()
            .starts_with("error: matfile: could not read val[0, 1] from .mat file\n")
    );
    // FS-233, FS-234
    let f = Mat::new(
        "fs233",
        &v4(true, 50, 1, 2, false, b"v", 'B', &[200.0, 3.0]),
    );
    let (mut p, _, _) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert!(holds(&m, 1, 2, false, &[-56.0, 3.0]));
    let f = Mat::new(
        "fs234",
        &v4(true, 10, 1, 1, false, b"v", 'f', &[217.21978759765625]),
    );
    let (mut p, _, _) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert_eq!(m.at(1, 1).to_bits(), 0xcdf7_f000);
    // FS-235: the imaginary part of other types: memory contents, here 0
    let f = Mat::new("fs235", &v4(true, 50, 1, 1, true, b"v", 'B', &[5.0, 6.0]));
    let (mut p, _, _) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert_eq!(m.pair(1, 1), (5.0, 0.0));
    assert!(noted(&p, "FS-235") && noted(&p, "FS-245"));
}

#[test]
fn version_5_s_fixed_places_come_back_with_reproduce() {
    // FS-236: a complex matrix read as a real one
    let f = Mat::new(
        "fs236",
        &v5(
            false,
            9,
            'd',
            &[1, 2],
            true,
            b"abc",
            &[1.0, 2.0, 3.0, 4.0],
            false,
        ),
    );
    let (mut p, _, _) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert!(holds(&m, 1, 2, false, &[1.0, 2.0]));
    // FS-237: a small numbers element
    let f = Mat::new(
        "fs237",
        &v5(false, 7, 'f', &[1, 1], false, b"q", &[2.5], false),
    );
    let (mut p, _, e) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert_eq!(m.at(1, 1), 0.0);
    assert!(
        e.text()
            .starts_with("error: unsupported matlab format 262151 (unknown)\n")
    );
    // FS-238: 8 bytes too many after a name of 8 characters: the type is the numbers' first bytes
    let f = Mat::new(
        "fs238",
        &v5(false, 9, 'd', &[1, 1], false, b"abcdefgh", &[1.0], false),
    );
    let (mut p, _, e) = proc(Reproduce);
    p.matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert!(e.text().contains("unsupported matlab format 0 (unknown)"));
    // FS-239: a short name's first character only; the whole name by default
    for (mode, want) in [(Reproduce, "'a'"), (Fix, "'abc'")] {
        let f = Mat::new(
            "fs239",
            &v5(false, 9, 'd', &[1, 1], false, b"abc", &[1.0], false),
        );
        let (mut p, o, _) = proc(mode);
        p.gdiag = 0x1000_0000;
        p.matlab_read2(&f.name())
            .expect("no end")
            .expect("a matrix");
        assert_eq!(o.text(), format!("MATFILE5: 1 x 1, imag 0, name {want}\n"));
        assert_eq!(noted(&p, "FS-239"), mode == Fix);
    }
    // FS-240: a compressed variable: the rows from the numbers' byte count, the values 0 and 1
    let f = Mat::new(
        "fs240",
        &v5(false, 9, 'd', &[1, 2], false, b"abc", &[1.0, 2.0], true),
    );
    let (mut p, _, e) = proc(Reproduce);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert_eq!((m.rows, m.cols, m.is_complex()), (16, 2, true));
    assert_eq!((m.pair(1, 1), m.pair(2, 1)), ((0.0, 0.0), (0.0, 1.0)));
    assert!(
        e.text()
            .starts_with("error: MATFILE5: 16 x 2, type 150994944, imagf 196609, name 'abc'\n")
    );
    assert!(noted(&p, "FS-240") && noted(&p, "FS-245"));
    // a stream that does not decode
    let mut bad = v5(false, 9, 'd', &[1, 2], false, b"abc", &[1.0, 2.0], true);
    for b in &mut bad[136..] {
        *b = 0xaa;
    }
    let f = Mat::new("fs240b", &bad);
    let (mut p, o, _) = proc(Fix);
    assert!(p.matlab_read2(&f.name()).expect("no end").is_none());
    assert_eq!(o.text(), "ERROR: in uncompressing\n");
}

#[test]
fn a_version_5_header_that_ends_or_has_three_dimensions_is_refused() {
    let whole = v5(false, 9, 'd', &[1, 1], false, b"abcde", &[1.0], false);
    let header = whole.len() - 8;
    for cut in [4, 127, 130, 140, 160, 170, 174, 178, header - 1] {
        let f = Mat::new("fs241", &whole[..cut]);
        let (mut p, _, e) = proc(Fix);
        assert!(
            p.matlab_read2(&f.name()).expect("no end").is_none(),
            "{cut}"
        );
        assert_eq!(
            e.text(),
            "error: matfile: the file ends in the variable's header\n\nerror: MatlabRead: readHeader returned NULL\n\n",
            "{cut}"
        );
        assert!(noted(&p, "FS-241"));
        let (mut p, _, _) = proc(Reproduce);
        p.matlab_read2(&f.name()).expect("no end");
        assert_eq!(noted(&p, "FS-245"), cut < header - 4, "{cut}");
    }
    let f = Mat::new(
        "fs246",
        &v5(false, 9, 'd', &[1, 1, 1], false, b"abcde", &[1.0], false),
    );
    let (mut p, _, e) = proc(Fix);
    assert!(p.matlab_read2(&f.name()).expect("no end").is_none());
    assert!(
        e.text()
            .starts_with("error: matfile: an array of 3 dimensions is not a matrix\n")
    );
    assert!(noted(&p, "FS-246"));
}

#[test]
fn sizes_and_names_beyond_the_machine_are_refused() {
    for (rows, cols, id) in [
        (-1, 4, "FS-13"),
        (4, -1, "FS-13"),
        (100_000, 100_000, "FS-243"),
    ] {
        for mode in [Fix, Reproduce] {
            let f = Mat::new(
                "sizes",
                &v4(false, 0, rows, cols, false, b"h", 'd', &[0.0; 8]),
            );
            let (mut p, _, e) = proc(mode);
            assert!(p.matlab_read2(&f.name()).expect("no end").is_none());
            assert_eq!(p.errno, 12);
            assert!(noted(&p, id));
            assert!(
                e.text()
                    .contains(&format!("could not allocate {rows} x {cols} matrix"))
            );
            let (mut p, _, _) = proc(mode);
            let m = p
                .mat_file_read(&f.name(), MAT_FLOAT)
                .expect("no end")
                .expect("opened");
            assert_eq!((m.mrows, m.ncols), (rows as i32, cols as i32));
            assert_eq!(m.data, MatData::None);
            let (mut p, o, _) = proc(mode);
            assert!(
                p.read_matlab_file_contents(&f.name())
                    .expect("no end")
                    .is_none()
            );
            assert!(o.text().starts_with("ERROR: did not find any variable in "));
        }
    }
    // a name length that cannot be allocated ends the program
    let mut b = v4(false, 0, 1, 1, false, b"h", 'd', &[0.0]);
    b[16..20].copy_from_slice(&(-3i32).to_le_bytes());
    let f = Mat::new("name", &b);
    let (mut p, _, e) = proc(Fix);
    assert_eq!(p.matlab_read2(&f.name()), Err(Stop::Exit(254)));
    assert_eq!(
        e.text(),
        "error: Cannot allocate memory\nerror: matReadHeader: couldn't allocate -2 bytes for name\n"
    );
}

#[test]
fn matfileread_s_bytes_saturate_by_default() {
    let vals = [
        0.0,
        127.0,
        128.0,
        255.0,
        256.0,
        -1.0,
        -129.0,
        3e9,
        f64::NAN,
        0.6,
    ];
    let f = Mat::new("fs244", &v4(false, 0, 1, 10, false, b"b", 'd', &vals));
    for (mode, want) in [
        (Fix, [0i8, 127, 127, 127, 127, -1, -128, 127, 0, 0]),
        (Reproduce, [0, 127, -128, -1, 0, -1, 127, 0, 0, 0]),
    ] {
        let (mut p, _, _) = proc(mode);
        let m = p
            .mat_file_read(&f.name(), MAT_BYTE)
            .expect("no end")
            .expect("opened");
        assert_eq!(
            m.data,
            MatData::Bytes(want.iter().map(|v| *v as u8).collect())
        );
        assert!(noted(&p, "FS-244"));
    }
    // FS-250: the fields a cut header held
    let whole = v4(false, 0, 2, 2, false, b"abc", 'd', &[1.0; 4]);
    let f = Mat::new("fs250", &whole[..10]);
    let (mut p, _, e) = proc(Fix);
    let m = p
        .mat_file_read(&f.name(), MAT_FLOAT)
        .expect("no end")
        .expect("opened");
    assert_eq!((m.mrows, m.ncols, m.namlen), (2, 2, 0));
    assert_eq!(m.data, MatData::Floats(vec![0.0; 4]));
    assert!(
        e.text()
            .starts_with("error: matfile: only read 10 bytes of header\n")
    );
}

#[test]
fn many_variables_and_many_files_are_all_read() {
    let one = v4(false, 0, 1, 1, false, b"x", 'd', &[1.0]);
    let f = Mat::new("fs248", &one.repeat(1003));
    let (mut p, o, _) = proc(Fix);
    let all = p.read_matlab_file_contents(&f.name()).expect("no end");
    assert_eq!(all.as_ref().map(|a| a.vars.len()), Some(1003));
    assert!(noted(&p, "FS-248"));
    assert_eq!(p.mlfc_print(all.as_ref().expect("read")), 0);
    assert!(
        o.text()
            .ends_with("n = 1002 ---------------------\nx\n 1.00000;\n")
    );
    // FS-251: a byte 0xff ends the reading; FS-242: the files are closed
    let mut two = one.clone();
    two.push(0xff);
    two.extend_from_slice(&one);
    let f = Mat::new("fs251", &two);
    for _ in 0..3000 {
        let (mut p, _, _) = proc(Fix);
        let all = p.read_matlab_file_contents(&f.name()).expect("no end");
        assert_eq!(all.map(|a| a.vars.len()), Some(1));
        assert!(
            p.mat_file_read(&f.name(), MAT_FLOAT)
                .expect("no end")
                .is_some()
        );
    }
}

#[test]
fn long_columns_and_cut_numbers_land_in_their_places() {
    // 300,000 rows: a column is read in several pieces
    let (rows, cols) = (300_000, 2);
    let vals: Vec<f64> = (0..rows * cols).map(|i| (i % 65_521) as f64).collect();
    let mut b = v4(true, 0, rows, cols, false, b"long", 'd', &vals);
    let f = Mat::new("long", &b);
    let (mut p, _, _) = proc(Fix);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert!(holds(&m, rows as i32, cols as i32, false, &vals));
    // cut inside number 450,123: row 150,123 of column 1
    b.truncate(20 + 5 + 8 * 450_123 + 3);
    let f = Mat::new("longcut", &b);
    let (mut p, _, e) = proc(Fix);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert_eq!(
        e.text(),
        "error: matfile: could not read val[150123, 1] from .mat file\n\n"
    );
    let held = |k: usize| if k < 450_123 { vals[k] as f32 } else { 0.0 };
    assert!(
        (0..600_000)
            .step_by(997)
            .chain([450_122, 450_123])
            .all(|k| { m.at((k % 300_000) as i32 + 1, (k / 300_000) as i32 + 1) == held(k) })
    );
    // many short columns: blocks of columns, one of them cut
    let vals: Vec<f64> = (0..7 * 5_000).map(f64::from).collect();
    let b = v4(false, 0, 7, 5_000, false, b"wide", 'd', &vals);
    let f = Mat::new("wide", &b[..b.len() - 8 * 9]);
    let (mut p, _, e) = proc(Fix);
    let m = p
        .matlab_read2(&f.name())
        .expect("no end")
        .expect("a matrix");
    assert!(e.text().contains("could not read val[5, 4998]"));
    let mut want = vals.clone();
    want[7 * 5_000 - 9..].fill(0.0);
    assert!(holds(&m, 7, 5_000, false, &want));
}
