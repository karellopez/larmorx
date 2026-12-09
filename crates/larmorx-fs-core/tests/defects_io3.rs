// SPDX-License-Identifier: Apache-2.0
//! fs.io part 3's defects (`specs/freesurfer-io.md` §24.4) in both modes, and what the probe does
//! not reach (§24.5): FS-201's headers of 7 MiB and more, FS-211's slices of 2 GiB and FS-216's
//! elements past 2^31 (their counts), gifticlib's addition that fails for want of memory, the
//! clean room's own ends of FreeSurfer's crashes (FS-199, FS-200, FS-203 to FS-205, FS-217,
//! FS-219), FS-206's and FS-207's values where FreeSurfer's are memory contents. Files in a
//! temporary folder of each test's own.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::gii::gii_element_index;
use larmorx_fs_core::io::npy::{NPY_BIG_HEADER, c_pointer, npy_slice_bytes};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_io::gifti::{DataArray, Gifti, GiftiImage};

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
            std::env::temp_dir().join(format!("larmorx-defects-io3-{tag}-{}", std::process::id()));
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
    fn read(&self, n: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(n)).ok()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A `.npy` file from its dictionary's text: NumPy's padding to `align` bytes, the newline (or
/// none), the header length (or `hl`), then the data.
fn npy_bytes(
    dict: &str,
    major: u8,
    minor: u8,
    align: usize,
    newline: bool,
    data: &[u8],
) -> Vec<u8> {
    let lb = if major == 1 { 2 } else { 4 };
    let mut body = dict.as_bytes().to_vec();
    let base = 6 + 2 + lb + body.len() + usize::from(newline);
    body.extend(std::iter::repeat_n(b' ', (align - base % align) % align));
    if newline {
        body.push(b'\n');
    }
    let mut f = b"\x93NUMPY".to_vec();
    f.extend_from_slice(&[major, minor]);
    f.extend_from_slice(&(body.len() as u64).to_le_bytes()[..lb]);
    f.extend_from_slice(&body);
    f.extend_from_slice(data);
    f
}

fn dict(descr: &str, fo: &str, shape: &str) -> String {
    format!("{{'descr': '{descr}', 'fortran_order': {fo}, 'shape': {shape}, }}")
}

/// Distinct bytes for `n` bytes of data.
fn data(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 7 + 1) as u8).collect()
}

fn dims(m: &Mri) -> [i32; 4] {
    [m.geom.width, m.geom.height, m.geom.depth, m.nframes]
}

/// Reads `bytes` as a `.npy` file in `mode`: the result, standard output and the process.
fn read_npy(
    mode: UpstreamDefects,
    tag: &str,
    bytes: &[u8],
    verbose: bool,
) -> (Result<Option<Mri>, Stop>, String, Process) {
    let d = Dir::new(tag);
    let name = d.file("a.npy", bytes);
    let (mut p, o, _) = proc(mode);
    let r = p.npy2mri(&name, verbose);
    (r, o.text(), p)
}

#[test]
fn npy_standard_file_both_orders() {
    for mode in [Fix, Reproduce] {
        let d24 = data(96);
        let f = npy_bytes(&dict("<f4", "True", "(2, 3, 4)"), 1, 0, 64, true, &d24);
        let (r, out, p) = read_npy(mode, "std", &f, false);
        let m = r.expect("read").expect("a volume");
        assert_eq!(dims(&m), [2, 3, 4, 1]);
        assert_eq!(m.kind, types::FLOAT);
        assert_eq!(m.voxels.as_deref(), Some(&d24[..]));
        assert!(out.is_empty());
        assert!(p.notices().as_slice().is_empty());
        // C order: voxel (i, j, k) from item k + 4 (j + 3 i)
        let f = npy_bytes(&dict("<f4", "False", "(2, 3, 4)"), 1, 0, 64, true, &d24);
        let (r, out, _) = read_npy(mode, "stdc", &f, false);
        let m = r.expect("read").expect("a volume");
        let v = m.voxels.expect("voxels");
        for (i, j, k) in
            (0..4).flat_map(|k| (0..3).flat_map(move |j| (0..2).map(move |i| (i, j, k))))
        {
            let item = k + 4 * (j + 3 * i);
            let at = i + 2 * (j + 3 * k);
            assert_eq!(v[4 * at..4 * at + 4], d24[4 * item..4 * item + 4]);
        }
        assert_eq!(out, "array contiguous reordering ...\n");
    }
}

#[test]
fn fs199_version_3() {
    let f = npy_bytes(&dict("<f4", "True", "(2, 3, 4)"), 3, 0, 64, true, &data(96));
    let (r, _, p) = read_npy(Fix, "v30f", &f, false);
    assert_eq!(dims(&r.expect("read").expect("a volume")), [2, 3, 4, 1]);
    assert!(noted(&p, "FS-199"));
    // reproduce: 3 bytes; the text starts a byte early and lacks its newline: no shape found
    let (r, out, p) = read_npy(Reproduce, "v30r", &f, false);
    assert!(matches!(r, Err(Stop::Exit(1))));
    assert!(out.ends_with(": npy header has no shape\n"));
    assert!(
        detail(&p, "FS-199")
            .expect("FS-199")
            .contains("as in FreeSurfer")
    );
    // 3.1: NumPy's 4 bytes in both modes (FreeSurfer crashes)
    let f = npy_bytes(&dict("<f4", "True", "(2, 3, 4)"), 3, 1, 64, true, &data(96));
    for mode in [Fix, Reproduce] {
        let (r, _, p) = read_npy(mode, "v31", &f, false);
        assert_eq!(dims(&r.expect("read").expect("a volume")), [2, 3, 4, 1]);
        assert!(noted(&p, "FS-199"));
    }
}

#[test]
fn fs200_other_versions_refused() {
    for (major, minor) in [(0u8, 0u8), (4, 0), (7, 0), (255, 255)] {
        for mode in [Fix, Reproduce] {
            let f = npy_bytes(
                &dict("<f4", "True", "(2, 3, 4)"),
                major,
                minor,
                64,
                true,
                &[],
            );
            let (r, out, p) = read_npy(mode, "v0", &f, false);
            assert!(matches!(r, Err(Stop::Exit(1))));
            assert!(out.ends_with(&format!(
                ": npy format version {major}.{minor} is not supported\n"
            )));
            assert!(noted(&p, "FS-200"));
        }
    }
}

#[test]
fn fs201_big_header_read_whole() {
    // a header of 7 MiB and 4 bytes (its data then at a multiple of 16)
    let text = dict("<i2", "True", "(2, 3, 4)");
    let hl = NPY_BIG_HEADER as usize + 4;
    let mut body = text.into_bytes();
    body.resize(hl - 1, b' ');
    body.push(b'\n');
    let mut f = b"\x93NUMPY\x02\x00".to_vec();
    f.extend_from_slice(&(hl as u32).to_le_bytes());
    f.extend_from_slice(&body);
    f.extend_from_slice(&data(48));
    for mode in [Fix, Reproduce] {
        let (r, _, p) = read_npy(mode, "big", &f, false);
        let m = r.expect("read").expect("a volume");
        assert_eq!(m.voxels.as_deref(), Some(&data(48)[..]));
        assert!(noted(&p, "FS-201"));
        assert!(!noted(&p, "FS-213"));
    }
}

#[test]
fn fs202_fs203_header_cut_or_open() {
    let f = npy_bytes(&dict("<f4", "True", "(2, 3, 4)"), 1, 0, 64, true, &data(96));
    for mode in [Fix, Reproduce] {
        // the file ends inside the header: its missing bytes are zeros, the parse runs off
        let (r, out, p) = read_npy(mode, "cut", &f[..50], false);
        assert!(matches!(r, Err(Stop::Exit(1))));
        assert!(out.ends_with("npy header has no shape\n"));
        assert!(noted(&p, "FS-202") && noted(&p, "FS-203"));
        // a header without its newline: the items read are kept
        let g = npy_bytes(&dict("<f4", "True", "(2, 3, 4)"), 1, 0, 1, false, &data(96));
        let (r, _, p) = read_npy(mode, "open", &g, false);
        assert_eq!(dims(&r.expect("read").expect("a volume")), [2, 3, 4, 1]);
        assert!(noted(&p, "FS-203") && !noted(&p, "FS-202"));
    }
}

#[test]
fn fs204_fs205_fs206_shapes() {
    // (3,): the empty element skipped in both modes; the missing extents 1 by default, the list's
    // places (never written: 0) with reproduce
    let f = npy_bytes(&dict("<f4", "True", "(3,)"), 1, 0, 64, true, &data(12));
    let (r, out, p) = read_npy(Fix, "s3", &f, false);
    let m = r.expect("read").expect("a volume");
    assert_eq!(dims(&m), [3, 1, 1, 1]);
    assert_eq!(m.voxels.as_deref(), Some(&data(12)[..]));
    assert!(noted(&p, "FS-204") && noted(&p, "FS-206"));
    assert!(out.starts_with(
        "MRI::Shape::Shape(): volume must be 3D or 4D (provided shape has 1 dimensions)\n"
    ));
    let (r, _, p) = read_npy(Reproduce, "s3r", &f, false);
    assert_eq!(dims(&r.expect("read").expect("a volume")), [3, 0, 0, 1]);
    assert!(detail(&p, "FS-206").expect("FS-206").contains("memory"));
    // extents of 1 dropped: FreeSurfer's list keeps them in its places
    for (shape, fix, rep) in [
        ("(1, 3, 4, 1)", [3, 4, 1, 1], [3, 4, 4, 1]),
        ("(1, 1, 2)", [2, 1, 1, 1], [2, 2, 2, 1]),
        ("(1, 4, 1, 1)", [4, 1, 1, 1], [4, 4, 1, 1]),
        ("(1, 1, 1, 3)", [3, 1, 1, 1], [3, 3, 3, 1]),
        ("(2, 3)", [2, 3, 1, 1], [2, 3, 0, 1]),
    ] {
        let f = npy_bytes(&dict("<f4", "True", shape), 1, 0, 64, true, &data(48));
        let (r, _, _) = read_npy(Fix, "sq", &f, false);
        assert_eq!(dims(&r.expect("read").expect("a volume")), fix, "{shape}");
        let (r, _, _) = read_npy(Reproduce, "sqr", &f, false);
        assert_eq!(dims(&r.expect("read").expect("a volume")), rep, "{shape}");
    }
    // extents all 1: one kept (FreeSurfer crashes); no shape: refused
    for mode in [Fix, Reproduce] {
        let f = npy_bytes(&dict("<f4", "True", "(1, 1, 1)"), 1, 0, 64, true, &data(4));
        let (r, _, p) = read_npy(mode, "ones", &f, false);
        assert!(r.expect("read").is_some());
        assert!(noted(&p, "FS-205"));
        let f = npy_bytes(
            "{'descr': '<f4', 'fortran_order': False, }",
            1,
            0,
            64,
            true,
            &[],
        );
        let (r, out, p) = read_npy(mode, "noshape", &f, false);
        assert!(matches!(r, Err(Stop::Exit(1))));
        assert!(out.ends_with(": npy header has no shape\n"));
        assert!(noted(&p, "FS-205") && noted(&p, "FS-207"));
    }
}

#[test]
fn fs207_missing_entries() {
    let no_descr = npy_bytes(
        "{'fortran_order': False, 'shape': (2, 3, 4), }",
        1,
        0,
        64,
        true,
        &data(96),
    );
    let (r, out, _) = read_npy(Fix, "nd", &no_descr, false);
    assert!(matches!(r, Err(Stop::Exit(1))));
    assert!(out.ends_with(": npy header has no descr\n"));
    // reproduce: the byte order, kind and size 0: a type it cannot read (FS-55's allocation)
    let (r, out, p) = read_npy(Reproduce, "ndr", &no_descr, false);
    assert!(matches!(r, Err(Stop::Exit(1))));
    assert!(out.starts_with("WARN: !!! unsupported __dtype_char=\0!!!\n"));
    assert!(noted(&p, "FS-207") && noted(&p, "FS-55"));
    let no_order = npy_bytes(
        "{'descr': '<f4', 'shape': (2, 3, 4), }",
        1,
        0,
        64,
        true,
        &data(96),
    );
    let (r, out, _) = read_npy(Fix, "no", &no_order, false);
    assert!(matches!(r, Err(Stop::Exit(1))));
    assert!(out.ends_with(": npy header has no fortran_order\n"));
    let (r, out, p) = read_npy(Reproduce, "nor", &no_order, false);
    assert!(r.expect("read").is_some());
    assert_eq!(out, "array contiguous reordering ...\n");
    assert!(noted(&p, "FS-207"));
}

#[test]
fn fs208_big_endian_8_bytes() {
    let mut d = Vec::new();
    for v in [1i64, -2, 0x0102_0304_0506_0708] {
        d.extend_from_slice(&v.to_be_bytes());
    }
    let f = npy_bytes(&dict(">i8", "True", "(3, 1, 1)"), 1, 0, 64, true, &d);
    let (r, _, p) = read_npy(Fix, "be8", &f, false);
    let v = r.expect("read").expect("a volume").voxels.expect("voxels");
    let got: Vec<i64> = v
        .chunks(8)
        .map(|c| i64::from_le_bytes(c.try_into().expect("8")))
        .collect();
    assert_eq!(got, [1, -2, 0x0102_0304_0506_0708]);
    assert!(noted(&p, "FS-208"));
    let (r, _, _) = read_npy(Reproduce, "be8r", &f, false);
    let v = r.expect("read").expect("a volume").voxels.expect("voxels");
    // each 4-byte half reversed in place
    let mut want = d.clone();
    for h in want.chunks_mut(4) {
        h.reverse();
    }
    assert_eq!(v, want);
}

#[test]
fn fs209_reorder_offsets() {
    assert_eq!(c_pointer(0), "(nil)");
    assert_eq!(c_pointer(48), "0x30");
    let f = npy_bytes(&dict("<i2", "False", "(2, 1, 2)"), 1, 0, 64, true, &data(8));
    for mode in [Fix, Reproduce] {
        let (r, out, p) = read_npy(mode, "p", &f, true);
        let v = r.expect("read").expect("a volume").voxels.expect("voxels");
        assert_eq!(v, [1, 8, 29, 36, 15, 22, 43, 50]);
        assert!(out.ends_with(
            "array contiguous reordering ...\nmemcpy((nil), (nil), 2)\n      offset_voxel = 0, offset_bytes = 0\nmemcpy(0x4, 0x2, 2)\n      offset_voxel = 2, offset_bytes = 4\nmemcpy(0x2, 0x4, 2)\n      offset_voxel = 1, offset_bytes = 2\nmemcpy(0x6, 0x6, 2)\n      offset_voxel = 3, offset_bytes = 6\n"
        ));
        assert!(noted(&p, "FS-209"));
    }
}

#[test]
fn fs210_fortran_order_values() {
    let f = npy_bytes(&dict("<f4", "0", "(2, 3, 4)"), 1, 0, 64, true, &data(96));
    let (r, out, _) = read_npy(Fix, "fo", &f, false);
    assert!(matches!(r, Err(Stop::Exit(1))));
    assert!(out.ends_with(": npy header's fortran_order is 0, not True or False\n"));
    let (r, out, p) = read_npy(Reproduce, "for", &f, false);
    let m = r.expect("read").expect("a volume");
    assert_eq!(m.voxels.as_deref(), Some(&data(96)[..]));
    assert!(out.is_empty());
    assert!(noted(&p, "FS-210"));
}

#[test]
fn fs211_slice_count_in_64_bits() {
    // 8 x 65,536 x 65,536 bytes: 2^35 (FreeSurfer's 32-bit count is 0)
    assert_eq!(npy_slice_bytes(8, 65536, 65536), 1 << 35);
    assert_eq!(npy_slice_bytes(4, 32768, 16384), 1 << 31);
    assert_eq!(npy_slice_bytes(-1, 3, 3), 0);
    assert_eq!(npy_slice_bytes(4, 0, 9), 0);
}

#[test]
fn fs212_fs213_data_short_and_alignment() {
    let short = npy_bytes(&dict("<f4", "True", "(2, 3, 4)"), 1, 0, 64, true, &data(90));
    let (r, out, _) = read_npy(Fix, "short", &short, true);
    assert!(matches!(r, Err(Stop::Exit(1))));
    assert!(out.contains("90 bytes read\nError "));
    assert!(out.ends_with(": 90 bytes of data read, 96 expected\n"));
    let (r, _, p) = read_npy(Reproduce, "shortr", &short, false);
    let v = r.expect("read").expect("a volume").voxels.expect("voxels");
    assert_eq!(v[..90], data(90)[..]);
    assert_eq!(v[90..], [0u8; 6]);
    assert!(noted(&p, "FS-212"));
    // a header ending at byte 72: the data right after it by default, at byte 80 with reproduce
    let odd = npy_bytes(&dict("<i2", "True", "(2, 2, 1)"), 1, 0, 1, true, &data(16));
    let at = odd.len() - 16;
    assert_eq!(at, 72);
    let (r, _, p) = read_npy(Fix, "al", &odd, false);
    let v = r.expect("read").expect("a volume").voxels.expect("voxels");
    assert_eq!(v, odd[at..at + 8]);
    assert!(noted(&p, "FS-213"));
    let (r, _, _) = read_npy(Reproduce, "alr", &odd, false);
    let v = r.expect("read").expect("a volume").voxels.expect("voxels");
    let skip = 16 - at % 16;
    assert_eq!(v, odd[at + skip..at + skip + 8]);
}

#[test]
fn npy_names_that_cannot_be_read() {
    let d = Dir::new("names");
    std::fs::create_dir_all(d.0.join("sub")).expect("a folder");
    let short = d.file("short", b"\x93NU");
    for (name, want) in [
        (d.name("missing"), "Error reading numpy file "),
        (d.name("sub"), " is not npy file\n"),
        (short, " is not npy file\n"),
    ] {
        let (mut p, o, _) = proc(Fix);
        assert!(matches!(p.npy2mri(&name, false), Err(Stop::Exit(1))));
        assert!(o.text().contains(want), "{}", o.text());
    }
}

#[test]
fn npy_types_refused_and_too_many_extents() {
    for mode in [Fix, Reproduce] {
        let f = npy_bytes(
            &dict("<f8", "True", "(2, 3, 4)"),
            1,
            0,
            64,
            true,
            &data(192),
        );
        let (r, out, p) = read_npy(mode, "f8", &f, false);
        assert!(matches!(r, Err(Stop::Exit(1))));
        assert!(out.starts_with("WARN: !!! unsupported __dtype_char=f, __dtype_len=8\n"));
        assert!(noted(&p, "FS-55"));
        let f = npy_bytes(&dict("|b1", "True", "(2, 3, 0)"), 1, 0, 64, true, &[]);
        let (r, out, _) = read_npy(mode, "b1", &f, false);
        if mode == Reproduce {
            // no voxels: the volume of type -1 is made
            let m = r.expect("read").expect("a volume");
            assert_eq!((m.kind, m.bytes_per_vox), (-1, u64::MAX));
        } else {
            assert!(matches!(r, Err(Stop::Exit(1))));
        }
        assert!(out.starts_with("WARN: !!! unsupported __dtype_char=b!!!\n"));
        let f = npy_bytes(&dict("<f4", "False", "(2, 3, 0)"), 1, 0, 64, true, &[]);
        let (r, _, _) = read_npy(mode, "c0", &f, false);
        assert!(r.expect("read").is_some());
        let f = npy_bytes(
            &dict("<f4", "True", "(2, 2, 2, 2, 2)"),
            1,
            0,
            64,
            true,
            &data(128),
        );
        let (r, out, _) = read_npy(mode, "5d", &f, false);
        assert!(matches!(r, Err(Stop::Exit(1))));
        assert_eq!(
            out,
            "numpy file contains 5D data. Cannot fit them in MRI structure.\n"
        );
    }
    // a C-order array of a type it cannot reorder (no voxels, reproduce)
    let f = npy_bytes(&dict("|b1", "False", "(2, 3, 0)"), 1, 0, 64, true, &[]);
    let (r, out, _) = read_npy(Reproduce, "b1c", &f, false);
    assert!(r.expect("read").is_none());
    assert!(out.ends_with("Unsupported datatype, no array contiguous reordering\n"));
}

#[test]
fn npy_verbose_report() {
    let f = npy_bytes(
        &dict("<i2", "True", "(2, 3, 2, 1)"),
        1,
        0,
        64,
        true,
        &data(24),
    );
    let (r, out, _) = read_npy(Fix, "verb", &f, true);
    assert!(r.expect("read").is_some());
    assert_eq!(
        out,
        "archendian : < (little endian)\nNPY version: 1.0\nNPY header_len: 118\nNPY dict.descr : <i2\nNPY dict.fortran_order: True\nNPY dict.shape: { 2,  3,  2,  1, }\nNPY shape dimension: 3 (squeezed) ( 2, 3, 2, )\nData is in same endian\nMRI dimensions: 2 x 3 x 2 x 1\n          type: SHORT (4)\n24 bytes read\n"
    );
}

fn gii_array(ord: i32, ndim: i32, d0: i32, d1: i32, kind: i32, data: Option<Vec<u8>>) -> DataArray {
    let mut d = DataArray {
        ind_ord: ord,
        num_dim: ndim,
        datatype: kind,
        data,
        ..DataArray::default()
    };
    d.dims[0] = d0;
    d.dims[1] = d1;
    d
}

#[test]
fn gifti_add_darray() {
    let g = Gifti::new();
    let (mut p, _, e) = proc(Fix);
    assert!(p.gifti_alloc_and_add_darray(&g, None).is_none());
    assert_eq!(e.text(), "** gifti_alloc_and_add_darray: NULL image\n");
    let mut im = GiftiImage::default();
    let da = p
        .gifti_alloc_and_add_darray(&g, Some(&mut im))
        .expect("an array")
        .clone();
    assert_eq!(da, DataArray::default());
    assert_eq!(im.num_da, 1);
    // an addition that fails for want of memory
    let (mut p, _, e) = proc(Fix);
    let r = p.gifti_alloc_and_add_darray_by(&g, Some(&mut im), |_, _, _| 1);
    assert!(r.is_none());
    assert_eq!(
        e.text(),
        "** gifti_alloc_and_add_darray: gifti_add_empty_darray failed\n"
    );
    assert_eq!(im.num_da, 1);
}

#[test]
fn gifti_values_and_failures() {
    let dbl: Vec<u8> = [1.5f64, -2.25]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let a = gii_array(1, 2, 2, 1, 64, Some(dbl.clone()));
        assert_eq!(
            p.gifti_get_da_value_2d(Some(&a), 1, 0).expect("a value"),
            -2.25
        );
        // a signalling NaN float widened as x86-64 does (quieted, its payload kept)
        let a = gii_array(1, 1, 1, 0, 16, Some(0x7f80_0001u32.to_le_bytes().to_vec()));
        assert_eq!(
            p.gifti_get_da_value_2d(Some(&a), 0, 0)
                .expect("a value")
                .to_bits(),
            0x7ff8_0000_2000_0000
        );
        // FS-214: an array without data
        let (mut p, _, e) = proc(mode);
        let a = gii_array(1, 2, 2, 1, 16, None);
        assert!(matches!(
            p.gifti_get_da_value_2d(Some(&a), 0, 0),
            Err(Stop::Exit(1))
        ));
        assert_eq!(
            e.text(),
            "** gifti_get_DA_value_2D, invalid params: data=(nil)\n"
        );
        assert!(noted(&p, "FS-214"));
        // the checks' order: dimensions, index order, bounds, type
        let (mut p, _, e) = proc(mode);
        let a = gii_array(0, 3, 2, 2, 16, Some(vec![0; 16]));
        assert!(p.gifti_get_da_value_2d(Some(&a), 0, 0).is_err());
        assert_eq!(e.text(), "** gifti_get_DA_value_2D, array dim is 3\n");
        let (mut p, _, e) = proc(mode);
        let a = gii_array(1, 2, 2, 2, 7, Some(vec![0; 16]));
        assert!(p.gifti_get_da_value_2d(Some(&a), 0, 2).is_err());
        assert_eq!(
            e.text(),
            "** gifti_get_DA_value_2D, invalid params: dim0_index=0 (max=2), dim1_index=2 (max=2)\n"
        );
    }
    // FS-215: COMPLEX64
    let a = gii_array(2, 1, 2, 0, 32, Some(dbl));
    let (mut p, _, e) = proc(Fix);
    assert!(p.gifti_get_da_value_2d(Some(&a), 1, 0).is_err());
    assert!(e.text().contains("unsupported type 32-unknown"));
    assert!(noted(&p, "FS-215"));
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(
        p.gifti_get_da_value_2d(Some(&a), 1, 0).expect("a value"),
        -2.25
    );
}

#[test]
fn fs216_element_index_in_64_bits() {
    assert_eq!(
        gii_element_index(1, 70000, 3, 70001, 70000),
        70000 * 70000 + 3
    );
    assert_eq!(
        gii_element_index(2, 3, 70000, 70000, 70001),
        3 + 70000 * 70000
    );
}

fn mat(rows: i32, cols: i32, v: &[f32]) -> Matrix {
    let mut m = Matrix::zeros(rows, cols, MATRIX_REAL);
    for r in 0..rows {
        for c in 0..cols {
            m.set(r + 1, c + 1, v[(r * cols + c) as usize]);
        }
    }
    m
}

#[test]
fn dti_files() {
    let d = Dir::new("dti");
    let m = mat(2, 3, &[1.0, -0.5, 0.25, f32::NAN, f32::INFINITY, -0.0]);
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.dti_write_bvalues(Some(&m), &d.name("v.txt")), 0);
        assert_eq!(d.read("v.txt").expect("a file"), b"1.000000\nnan\n");
        assert_eq!(p.dti_write_bvectors(Some(&m), &d.name("g.txt")), 0);
        assert_eq!(
            d.read("g.txt").expect("a file"),
            b"1.00000000000000 -0.50000000000000 0.25000000000000\n             nan              inf -0.00000000000000\n"
        );
        // FS-217: no matrix
        let (mut p, o, _) = proc(mode);
        assert_eq!(p.dti_write_bvalues(None, &d.name("n.txt")), 1);
        assert_eq!(d.read("n.txt").expect("an empty file"), b"");
        assert_eq!(o.text(), "ERROR: DTIwriteBValues(): no matrix\n");
        assert!(noted(&p, "FS-217"));
        // a name that cannot be written
        let (mut p, o, _) = proc(mode);
        assert_eq!(p.dti_write_bvectors(Some(&m), &d.name("none/x")), 1);
        assert!(
            o.text()
                .starts_with("ERROR: DTIwriteBVectors(): could not open ")
        );
    }
    // FS-218: too few columns
    let narrow = mat(2, 2, &[1.0, 2.0, 3.0, 4.0]);
    let (mut p, o, _) = proc(Fix);
    assert_eq!(p.dti_write_bvectors(Some(&narrow), &d.name("w.txt")), 1);
    assert!(d.read("w.txt").is_none());
    assert_eq!(
        o.text(),
        "ERROR: DTIwriteBVectors(): the matrix has 2 columns, 3 needed\n"
    );
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(p.dti_write_bvectors(Some(&narrow), &d.name("w.txt")), 0);
    assert_eq!(
        d.read("w.txt").expect("a file"),
        b"1.00000000000000 2.00000000000000 3.00000000000000\n3.00000000000000 4.00000000000000 0.00000000000000\n"
    );
    assert!(noted(&p, "FS-218"));
}

#[test]
fn dti_pulse_sequence_names() {
    let mut p = proc(Fix).0;
    let (mut b, mut n) = (f64::NAN, -1);
    assert_eq!(p.dti_parse_pulse_seq_name(b"ep_b1#", &mut b, &mut n), 1);
    assert_eq!(
        p.dti_parse_pulse_seq_name(b"ep_b1000#30", &mut b, &mut n),
        0
    );
    assert_eq!((b, n), (1000.0, 30));
    assert_eq!(
        p.dti_parse_pulse_seq_name(b"ep_b5#99999999999", &mut b, &mut n),
        0
    );
    assert_eq!((b, n), (5.0, 1_215_752_191));
    // FS-219: parts of 100 bytes and more read whole in both modes
    for mode in [Fix, Reproduce] {
        let mut p = proc(mode).0;
        let mut name = b"ep_b".to_vec();
        name.extend(std::iter::repeat_n(b'5', 150));
        name.extend_from_slice(b"#7");
        assert_eq!(p.dti_parse_pulse_seq_name(&name, &mut b, &mut n), 0);
        assert_eq!(n, 7);
        assert!(b > 5.5e149 && b < 5.6e149);
        assert!(noted(&p, "FS-219"));
    }
}

fn gradient_volume(p: &mut Process, cos: [f32; 9], space: i32, g: Option<Matrix>) -> Mri {
    let mut m = p
        .mri_alloc_header(1, 1, 1, types::UCHAR, 1)
        .expect("a volume");
    m.geom.x = [cos[0], cos[1], cos[2]];
    m.geom.y = [cos[3], cos[4], cos[5]];
    m.geom.z = [cos[6], cos[7], cos[8]];
    m.bvec_space = space;
    m.bvecs = g;
    m
}

#[test]
fn dti_gradient_spaces() {
    let rot = [0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.5];
    for mode in [Fix, Reproduce] {
        let (mut p, o, _) = proc(mode);
        let mut m = gradient_volume(&mut p, rot, 1, Some(mat(1, 3, &[1.0, 2.0, 4.0])));
        assert_eq!(p.dti_bvec_change_space(&mut m, 2).expect("no end"), 0);
        let g = m.bvecs.as_ref().expect("gradients");
        assert_eq!([g.at(1, 1), g.at(1, 2), g.at(1, 3)], [2.0, -1.0, 8.0]);
        assert_eq!(m.bvec_space, 2);
        assert_eq!(o.text(), "DTIbvecChangeSpace(): 1 2\n");
        // infinities: NaN in the fourth number from the first row on
        let (mut p, _, _) = proc(mode);
        let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let g = mat(
            3,
            3,
            &[f32::INFINITY, 0.0, 0.0, 1.0, 0.5, 0.0, 0.0, 0.0, 1.0],
        );
        let mut m = gradient_volume(&mut p, id, 2, Some(g));
        assert_eq!(p.dti_bvec_change_space(&mut m, 1).expect("no end"), 0);
        let g = m.bvecs.as_ref().expect("gradients");
        assert_eq!(g.at(1, 1), f32::INFINITY);
        assert!(g.at(1, 2).is_nan() && g.at(3, 3).is_nan());
        // cosines without an inverse: the product's error ends the program
        let (mut p, _, e) = proc(mode);
        let mut m = gradient_volume(&mut p, [0.0; 9], 1, Some(mat(1, 3, &[1.0, 0.0, 0.0])));
        assert!(matches!(
            p.dti_bvec_change_space(&mut m, 2),
            Err(Stop::Exit(252))
        ));
        assert!(
            e.text()
                .starts_with("error: MatrixMultiplyD(): m1 is null\n")
        );
    }
    // FS-220: gradients of fewer than 3 columns
    let (mut p, o, _) = proc(Fix);
    let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let mut m = gradient_volume(&mut p, id, 1, Some(mat(3, 1, &[1.0, 2.0, 3.0])));
    assert_eq!(p.dti_bvec_change_space(&mut m, 2).expect("no end"), 1);
    assert!(
        o.text()
            .ends_with("ERROR: DTIbvecChangeSpace(): bvecs have 1 columns, 3 needed\n")
    );
    assert_eq!(m.bvec_space, 1);
    // reproduce: across the rows; a row's writes past the matrix read back by the next rows
    let (mut p, _, _) = proc(Reproduce);
    let twice = [2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 2.0];
    let mut m = gradient_volume(&mut p, twice, 2, Some(mat(3, 1, &[1.0, 2.0, 3.0])));
    assert_eq!(p.dti_bvec_change_space(&mut m, 1).expect("no end"), 0);
    let g = m.bvecs.as_ref().expect("gradients");
    // row 1 (1, 2, 3) -> (2, 4, 6); row 2 (4, 6, 0) -> (8, 12, past 0); row 3 (12, 0, 0) -> 24
    assert_eq!([g.at(1, 1), g.at(2, 1), g.at(3, 1)], [2.0, 8.0, 24.0]);
    assert!(noted(&p, "FS-220"));
    // Gdiag_no above 0: the matrix printed
    let (mut p, o, _) = proc(Fix);
    p.gdiag_no = 1;
    let mut m = gradient_volume(&mut p, twice, 2, Some(mat(0, 3, &[])));
    assert_eq!(p.dti_bvec_change_space(&mut m, 1).expect("no end"), 0);
    assert!(o.text().contains(
        "transforming gradient directions from 2 to 1\nM------------------------------\n 2.00000"
    ));
}
