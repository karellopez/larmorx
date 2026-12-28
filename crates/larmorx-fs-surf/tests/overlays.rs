// SPDX-License-Identifier: Apache-2.0
//! A number a vertex out of a GIFTI file read as a volume (`specs/freesurfer-surfio.md` §110.1, §124.5), and what is said of a map that is no
//! TIFF file (`specs/freesurfer-io.md` §122). Every message is FreeSurfer's own for files like these (`mris_register`'s `-overlay` and its
//! template: `validation/investigations/freesurfer-cleanroom-surfaces/one_log.py`), but for the defects' defaults.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::process::Stop;
use larmorx_fs_core::{Environment, Process};
use larmorx_fs_surf::map::Map;
use larmorx_fs_surf::{Surface, read, values};

#[derive(Clone, Default)]
struct Text(Arc<Mutex<Vec<u8>>>);

impl Write for Text {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the text").extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A process, and what it writes on both streams in the order written.
fn process(mode: UpstreamDefects) -> (Process, Text) {
    let t = Text::default();
    let (a, b) = (Box::new(t.clone()), Box::new(t.clone()));
    (Process::new(Environment::new(), mode, a, b), t)
}

/// The words, without the folder and the bytes 0.
fn said(t: &Text, dir: &Path) -> String {
    let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
    let t = t.replace(
        &format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR),
        "",
    );
    t.replace(&format!("{}/", dir.display()), "")
        .replace('\0', "")
}

fn noted(p: &Process) -> Vec<&'static str> {
    // (FS-01 is the byte 0 after a message)
    let ids = p.notices().as_slice().iter().map(|n| n.defect.id);
    ids.filter(|&id| id != "FS-01").collect()
}

/// An octahedron as a surface.
fn surface(dir: &Path) -> Surface {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    let at = [
        [9.0f32, 0.0, 0.0],
        [0.0, 9.0, 0.0],
        [0.0, 0.0, 9.0],
        [-9.0, 0.0, 0.0],
        [0.0, -9.0, 0.0],
        [0.0, 0.0, -9.0],
    ];
    let faces: [[i32; 3]; 8] = [
        [0, 1, 2],
        [1, 3, 2],
        [3, 4, 2],
        [4, 0, 2],
        [1, 0, 5],
        [3, 1, 5],
        [4, 3, 5],
        [0, 4, 5],
    ];
    for n in [6i32, 8] {
        b.extend(n.to_be_bytes());
    }
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    std::fs::write(dir.join("lh.s"), b).expect("a surface");
    let (mut p, _) = process(Fix);
    let name = dir.join("lh.s").display().to_string();
    read::mris_read(&mut p, name.as_bytes(), true)
        .expect("not the end")
        .expect("the surface")
}

/// A GIFTI file whose arrays (kind, type, numbers) are written as text.
fn gifti(arrays: &[(&str, &str, &[i32])], labels: &str) -> String {
    let mut t = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<GIFTI Version=\"1.0\" NumberOfDataArrays=\"{}\">\n<MetaData/>\n{labels}\n",
        arrays.len()
    );
    for (kind, number, v) in arrays {
        let all: Vec<_> = v.iter().map(i32::to_string).collect();
        t += &format!(
            "<DataArray Intent=\"NIFTI_INTENT_{kind}\" DataType=\"NIFTI_TYPE_{number}\" ArrayIndexingOrder=\"RowMajorOrder\" Dimensionality=\"1\" Dim0=\"{}\" Encoding=\"ASCII\" Endian=\"LittleEndian\" ExternalFileName=\"\" ExternalFileOffset=\"\">\n<MetaData/>\n<Data>{}</Data>\n</DataArray>\n",
            v.len(),
            all.join(" ")
        );
    }
    t + "</GIFTI>\n"
}

const FLOAT: &str = "FLOAT32";
const A: &[i32] = &[3, -1, 4, 0, 5, -9];
const B: &[i32] = &[2, 7, 1, 8, -2, 8];

/// A file's numbers, or the error's code; or the program's end.
type Answer = Result<Result<Vec<f32>, i32>, Stop>;

/// Reads a file's numbers: they or the error's code, the words, the defects.
fn read_one(
    dir: &Path,
    name: &str,
    text: Option<&str>,
    mode: UpstreamDefects,
    frame: &str,
) -> (Answer, String, Vec<&'static str>) {
    let s = surface(dir);
    if let Some(t) = text {
        std::fs::write(dir.join(name), t).expect("a file");
    }
    let (mut p, t) = process(mode);
    p.env.set(b"MRIS_READVAL_FRAME", frame.as_bytes());
    let at = dir.join(name).display().to_string();
    let r = values::read_array(&mut p, &s, at.as_bytes());
    (r, said(&t, dir), noted(&p))
}

fn floats(v: &[i32]) -> Vec<f32> {
    v.iter().map(|&x| x as f32).collect()
}

#[test]
fn numbers_of_a_gifti_file() {
    let dir = tempfile::tempdir().expect("a folder");
    let dir = dir.path();
    let one = |text: &str, mode, frame: &str| {
        let (r, t, ids) = read_one(dir, "a.gii", Some(text), mode, frame);
        let r = match r {
            Ok(r) => r,
            Err(_) => Err(139),
        };
        (r, t, ids)
    };
    // (the header is read first, then the file again)
    let twice = |line: &str| line.repeat(2);
    let found =
        |n: usize, kind: &str| twice(&format!("INFO: Found {n} NIFTI_INTENT_{kind} DataArray\n"));
    let none: Vec<&str> = Vec::new();

    let shape = gifti(&[("SHAPE", FLOAT, A)], "");
    for mode in [Fix, Reproduce] {
        let r = one(&shape, mode, "0");
        assert_eq!(r, (Ok(floats(A)), found(1, "SHAPE"), none.clone()));
    }
    let series = gifti(&[("TIME_SERIES", FLOAT, A), ("TIME_SERIES", FLOAT, B)], "");
    let r = one(&series, Fix, "1");
    assert_eq!(r, (Ok(floats(B)), found(2, "TIME_SERIES"), none.clone()));
    // a frame that is not there
    let line = "INFO: Found 2 NIFTI_INTENT_TIME_SERIES DataArray\n";
    let r = one(&series, Fix, "2");
    let t = format!(
        "{line}error: ERROR: attempted to read frame 2 from a.gii\nbut this file only has 2 frames.\n\n"
    );
    assert_eq!(r, (Err(-5), t, vec!["FS-620"]));
    let r = one(&series, Reproduce, "2");
    assert_eq!(r, (Err(139), line.to_owned(), vec!["FS-620"]));
    // labels: -1 is no label
    let table = "<LabelTable>\n<Label Key=\"0\" Red=\"0\" Green=\"0\" Blue=\"0\" Alpha=\"1\"><![CDATA[none]]></Label>\n<Label Key=\"4\" Red=\"1\" Green=\"0\" Blue=\"0\" Alpha=\"1\"><![CDATA[four]]></Label>\n</LabelTable>";
    let (r, t, _) = one(
        &gifti(&[("LABEL", "INT32", &[4, 0, -1, 4, -1, 0])], table),
        Fix,
        "0",
    );
    assert_eq!((r, t), (Ok(floats(&[4, 0, 0, 4, 0, 0])), found(1, "LABEL")));
    // several kinds: the first of FreeSurfer's list, whatever stands first in the file
    let mixed = gifti(&[("NONE", FLOAT, A), ("SHAPE", FLOAT, B)], "");
    let r = one(&mixed, Fix, "0");
    assert_eq!(r, (Ok(floats(B)), found(1, "SHAPE"), vec!["FS-521"]));
    let r = one(&mixed, Reproduce, "1");
    assert_eq!(r, (Ok(vec![0.0; 6]), found(2, "NONE"), vec!["FS-521"]));
    // what is refused
    let r = one(
        &gifti(&[("SHAPE", FLOAT, A), ("SHAPE", FLOAT, &A[..4])], ""),
        Fix,
        "0",
    );
    let t = "MRISreadGiftiAsMRI: malformed time-series data array in file a.gii: nvertices=4 ncols=1 expected num_vertices=6\n";
    assert_eq!(r, (Err(-5), t.to_owned(), none.clone()));
    let r = one(&gifti(&[("VECTOR", FLOAT, A)], ""), Fix, "0");
    let t = "MRISreadGiftiAsMRI: no overlay data found in file a.gii\n";
    assert_eq!(r, (Err(-5), t.to_owned(), none.clone()));
    let r = one(&gifti(&[("SHAPE", FLOAT, &A[..4])], ""), Fix, "0");
    let t = "INFO: Found 1 NIFTI_INTENT_SHAPE DataArray\nerror: ERROR: Reading a.gii as volume encoded scalar file, but size doesn't match expected size of 6\n\n";
    assert_eq!(r, (Err(-5), t.to_owned(), none.clone()));
    let r = one("no gifti", Fix, "0");
    let t = "** syntax error at line 1\nMRISreadGiftiAsMRI: gifti_read_image() returned NULL\n";
    assert_eq!(r, (Err(-5), t.to_owned(), none.clone()));
    let r = one(&shape.replace(" Version=\"1.0\"", ""), Reproduce, "0");
    assert_eq!((r.0, r.2), (Err(139), vec!["FS-395"]));
    let (r, t, _) = read_one(dir, "b.gii", None, Fix, "0");
    assert_eq!(r.expect("not the end"), Err(-5));
    let own = "** failed to open GIFTI XML file 'b.gii'\nMRISreadGiftiAsMRI: gifti_read_image() returned NULL\n";
    assert_eq!(t, own);
}

/// A map's name decides what its file is taken for: the words when it is not there.
#[test]
fn a_map_that_is_not_there() {
    let dir = tempfile::tempdir().expect("a folder");
    let dir = dir.path();
    let why = "error: No such file or directory\n";
    let read = |name: &str, mode| {
        let (mut p, t) = process(mode);
        let at = dir.join(name).display().to_string();
        let r = Map::read(&mut p, at.as_bytes()).map(|m| m.is_some());
        (r.map_err(Stop::status), said(&t, dir))
    };
    let last = |name: &str| format!("{why}error: MRISPread({name}): could not open file\n");
    for (name, own) in [
        ("m", format!("{why}error: ImageRead(m, -1) failed\n\n")),
        (
            "m.xyz",
            format!("{why}error: ImageRead(m.xyz, -1) failed\n\n"),
        ),
        (
            "m.xyz#3",
            format!("{why}error: ImageRead(m.xyz, 3) failed\n\n"),
        ),
        ("m.mat", format!("{why}error: ImageRead(m.mat) failed\n\n")),
        ("m.PGM", format!("{why}error: pgm not supported\n")),
        ("m.tif", "TIFFOpen: m.tif: Cannot open.\n".to_owned()),
        // (FreeSurfer crashes: FS-718)
        ("m.rgb", String::new()),
    ] {
        assert_eq!(read(name, Fix), (Ok(false), own + &last(name)), "{name}");
    }
    // files that are there: one that only HIPS's reader could read is a map without pixels, or none when a page of it is asked for
    std::fs::write(dir.join("h.xyz"), "no picture").expect("written");
    let twice = "error: hips is not supported\n".repeat(2);
    assert_eq!(read("h.xyz", Fix), (Ok(true), twice.clone()));
    let own = twice + "error: ImageFRead(h.xyz, 1) - frame out of bounds\n";
    let own = own + "error: MRISPread(h.xyz#1): could not open file\n";
    assert_eq!(read("h.xyz#1", Fix), (Ok(false), own));
    let own = format!("{why}error: JPEGReadImage:  Input file does not exist\n\n");
    assert_eq!(read("m.jpg", Fix), (Err(255), own));
    assert_eq!(read("m.rgb", Reproduce), (Err(139), String::new()));
}

/// A TIFF file of three pages of 2 columns and 3 rows, FreeSurfer's way up: page `n` holds `10 n` to `10 n + 5`.
fn pages() -> Vec<u8> {
    let mut b = b"II*\0\0\0\0\0".to_vec();
    let mut link = 4;
    for page in 0..3u32 {
        let at = b.len() as u32;
        for k in 0..6u32 {
            b.extend(((10 * page + k) as f32).to_le_bytes());
        }
        let next = (b.len() as u32).to_le_bytes();
        b[link..link + 4].copy_from_slice(&next);
        let tags = [
            (256u16, 2u32),
            (257, 3),
            (258, 32),
            (259, 1),
            (262, 1),
            (273, at),
            (274, 4),
            (277, 1),
            (278, 3),
            (279, 24),
            (284, 1),
            (339, 3),
        ];
        b.extend((tags.len() as u16).to_le_bytes());
        for (tag, value) in tags {
            let long = matches!(tag, 256 | 257 | 273 | 278 | 279);
            b.extend(tag.to_le_bytes());
            b.extend(if long { 4u16 } else { 3 }.to_le_bytes());
            b.extend(1u32.to_le_bytes());
            b.extend(value.to_le_bytes());
        }
        link = b.len();
        b.extend([0; 4]);
    }
    b
}

/// A `#n` at the end of a TIFF file's name: the map from page `n` on (`specs/mris_curvature.md` §6, `specs/freesurfer-io.md` §122, §148).
#[test]
fn a_map_from_a_page_on() {
    let dir = tempfile::tempdir().expect("a folder");
    let dir = dir.path();
    for name in ["m.tif", "m", "m.xyz"] {
        std::fs::write(dir.join(name), pages()).expect("a map");
    }
    let read = |name: &str, mode| {
        let (mut p, t) = process(mode);
        // (the mark is no part of a folder's name here)
        let at = format!("{}/{name}", dir.display());
        let r = Map::read(&mut p, at.as_bytes());
        let r = r.map(|m| m.map(|m| (m.cols, m.rows, m.frames.iter().map(|f| f[0]).collect())));
        (r.map_err(Stop::status), said(&t, dir), noted(&p))
    };
    type Frames = Option<(usize, usize, Vec<f32>)>;
    let whole: Frames = Some((2, 3, vec![0.0, 10.0, 20.0]));
    let line =
        "TiffReadStrippedImage(): read strip image 2 x 3, nsamples = 1, bits_per_sample = 32\n";
    let none: Vec<&str> = Vec::new();
    for mode in [Fix, Reproduce] {
        for name in ["m.tif", "m.tif#0", "m.tif#-2", "m.tif#x"] {
            let r = read(name, mode);
            assert_eq!(r, (Ok(whole.clone()), line.repeat(3), none.clone()));
        }
        // (the ending counts wherever the last point is)
        for name in ["m.tif#1", "m#1.tif"] {
            let two = Some((2, 3, vec![10.0, 20.0]));
            assert_eq!(read(name, mode), (Ok(two), line.repeat(2), none.clone()));
        }
        // no file, and a TIFF under another ending
        let last = |name: &str| format!("error: MRISPread({name}): could not open file\n");
        let (r, t, _) = read("none.tif#2", mode);
        let own = "TIFFOpen: none.tif: Cannot open.\nerror: No such file or directory\n";
        assert_eq!((r, t), (Ok(None), own.to_owned() + &last("none.tif#2")));
        // (what is left for the last is HIPS's reader, which FreeSurfer no longer has)
        let (r, t, _) = read("m.xyz#1", mode);
        let own = "error: hips is not supported\n".repeat(2);
        let own = own + "error: ImageFRead(m.xyz, 1) - frame out of bounds\n";
        assert_eq!((r, t), (Ok(None), own + &last("m.xyz#1")));
    }
    // a page that is not there (FS-864)
    for n in [3, 5] {
        let (r, t, ids) = read(&format!("m.tif#{n}"), Fix);
        let own = format!(
            "error: TiffReadImage(m.tif): frames {n} to 2 asked of a file of 3 pages\nerror: MRISPread(m.tif#{n}): could not open file\n"
        );
        assert_eq!((r, t, ids), (Ok(None), own, vec!["FS-864"]));
    }
    let (r, t, ids) = read("m.tif#3", Reproduce);
    let empty = Some((2, 3, Vec::new()));
    assert_eq!((r, t, ids), (Ok(empty), String::new(), vec!["FS-864"]));
    let (r, t, ids) = read("m.tif#5", Reproduce);
    let own = "error: Cannot allocate memory\nerror: ImageAlloc: could not allocate 3x2 buffer\n\n";
    assert_eq!((r, t, ids), (Err(0), own.to_owned(), vec!["FS-864"]));
}
