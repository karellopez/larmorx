// SPDX-License-Identifier: Apache-2.0
//! fs.io parts 14 and 15 (`specs/freesurfer-io.md` §93 to §99, NIfTI files and pairs written and read):
//! each defect in both modes, and what the probe does not reach (§94.5, §99.5): the lines of a
//! debugging level above 0, long names, files read back, large volumes.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::io::niiheader::{NiftiHeader, at};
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

/// A folder of the test's own, emptied.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d =
            std::env::temp_dir().join(format!("larmorx-defects-io15-{tag}-{}", std::process::id()));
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

const NII: i32 = ftype::NII;
const PAIR: i32 = ftype::NIFTI1;

/// A header of a volume of the extents, type and bits given, no form, no scaling.
fn header(dim: [i16; 5], dt: i16, pair: bool) -> NiftiHeader {
    let mut h = NiftiHeader::default();
    h.set_int(at::SIZEOF_HDR, 348);
    for i in 0..8 {
        h.set_short(at::DIM + 2 * i, *dim.get(i).unwrap_or(&1));
        h.set_float(at::PIXDIM + 4 * i, 1.0);
    }
    h.set_short(at::DATATYPE, dt);
    h.set_float(at::VOX_OFFSET, 352.0);
    h.0[at::XYZT_UNITS] = 10;
    h.set(at::MAGIC, if pair { b"ni1\0" } else { b"n+1\0" });
    h
}

/// A `.nii` file: the header, the extender and extensions, the voxels.
fn file(d: &Dir, n: &str, h: &NiftiHeader, ext: &[u8], voxels: &[u8]) -> Vec<u8> {
    d.put(n, &[&h.0[..], ext, voxels].concat())
}

fn read(p: &mut Process, n: &[u8], kind: i32) -> Option<Mri> {
    p.mri_read(n, kind, true).expect("read")
}

fn floats(m: &Mri) -> Vec<f32> {
    let v = m.voxels.as_deref().expect("voxels");
    let word = |b: &[u8; 4]| f32::from_le_bytes(*b);
    v.as_chunks::<4>().0.iter().map(word).collect()
}

fn ints(m: &Mri) -> Vec<i32> {
    let v = m.voxels.as_deref().expect("voxels");
    let word = |b: &[u8; 4]| i32::from_le_bytes(*b);
    v.as_chunks::<4>().0.iter().map(word).collect()
}

/// A header of the other byte order: its numbers reversed, the four fields left as they are too.
fn big(mut h: NiftiHeader) -> NiftiHeader {
    h.swap();
    for (at, n) in [
        (at::GLMIN, 4),
        (at::GLMAX, 4),
        (at::EXTENTS, 4),
        (at::SESSION_ERROR, 2),
    ] {
        h.0[at..at + n].reverse();
    }
    h
}

fn volume(p: &mut Process, e: [i32; 4], kind: i32) -> Mri {
    let mut m = p
        .mri_alloc_sequence(e[0], e[1], e[2], kind, e[3])
        .expect("a volume");
    for (i, b) in m.voxels.as_mut().expect("voxels").iter_mut().enumerate() {
        *b = (i % 250 + 1) as u8;
    }
    m
}

#[test]
fn a_volume_read_back_is_the_volume_written() {
    let d = Dir::new("back");
    for mode in [Fix, Reproduce] {
        for (kind, name, format, e) in [
            (types::UCHAR, "a.nii", NII, [3, 4, 2, 2]),
            (types::SHORT, "a.nii.gz", NII, [3, 4, 2, 2]),
            (types::FLOAT_COMPLEX, "b.nii.gz", NII, [3, 4, 2, 1]),
            (types::USHRT, "c.img", PAIR, [3, 4, 2, 3]),
            (types::INT, "d.hdr", PAIR, [3, 4, 2, 1]),
            (types::FLOAT, "e", PAIR, [3, 4, 2, 2]),
            // the ico7 surface, written as 27,307 x 1 x 6; more columns than 16 bits hold
            (types::FLOAT, "f.nii", NII, [163_842, 1, 1, 2]),
            (types::UCHAR, "g.nii.gz", NII, [40_000, 3, 1, 1]),
            (types::UCHAR, "h.nii", NII, [128, 100, 70, 1]),
        ] {
            let (mut p, _, _) = proc(mode);
            let mut m = volume(&mut p, e, kind);
            if kind == types::FLOAT {
                let v = m.voxels.as_mut().expect("voxels");
                for (i, w) in v.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    *w = (i as f32 * 0.5 - 7.0).to_le_bytes();
                }
            }
            m.tr = 2000.0;
            m.te = 30.0;
            m.flip_angle = 0.25;
            m.geom.xsize = 1.5;
            m.geom.c = [1.0, -2.0, 3.5];
            m.pedir = Some(b"COL".to_vec());
            m.cmdlines = vec![b"mri_x a b".to_vec()];
            let n = d.name(name);
            assert_eq!(
                p.mri_write_type(&mut m, &n, format, -1).expect("written"),
                0
            );
            let r = read(&mut p, &n, format).expect("a volume");
            assert!(r.voxels == m.voxels, "{name}");
            assert_eq!([r.geom.width, r.geom.height, r.geom.depth, r.nframes], e);
            assert_eq!(
                (r.geom.x, r.geom.y, r.geom.z),
                (m.geom.x, m.geom.y, m.geom.z)
            );
            assert_eq!(r.geom.xsize, 1.5);
            for k in 0..3 {
                assert!(
                    (r.geom.c[k] - m.geom.c[k]).abs() < 0.02,
                    "{name}: {:?}",
                    r.geom.c
                );
            }
            if format == NII {
                assert_eq!((r.te, r.flip_angle, r.tr), (30.0, 0.25, 2000.0));
                assert_eq!(r.cmdlines, m.cmdlines);
                // (the copy in the ico7 surface's written shape has no direction: `MRIcopyHeader`)
                if e[0] != 163_842 {
                    assert_eq!(r.pedir, m.pedir);
                }
            }
        }
    }
}

#[test]
fn the_lines_of_a_debugging_level() {
    let d = Dir::new("level");
    let mut h = header([3, 1, 1, 1, 1], 2, false);
    h.set(at::DESCRIP, &[b'x'; 80]);
    h.set(at::AUX_FILE, b"aux");
    let n = file(&d, "a.nii", &h, &[0; 4], &[7]);
    let (mut p, o, _) = proc(Fix);
    p.gdiag_no = 1;
    let mut m = read(&mut p, &n, NII).expect("a volume");
    p.flush();
    let t = o.text();
    for line in [
        "niiRead: use_compression = 0\n",
        "niiRead(): hdr.dim 3 1 1 1 1 1\n",
        "nifti header ---------------------------------\nsizeof_hdr 348 \ndata_type   \n",
        "dim[0] 3\n",
        "intent_p1  0.000000 \n",
        "vox_offset    352.000000\n",
        "slice_code    \0\nxyzt_units    \n\n",
        "xxxaux \naux_file       aux \nqform_code     0 \nsform_code     0 \n",
    ] {
        assert!(t.contains(line), "{line:?} in {t}");
    }
    assert!(!noted(&p, "FS-642"));
    let (mut p, o, _) = proc(Fix);
    p.gdiag_no = 1;
    assert_eq!(
        p.nii_write(&mut m, &d.name("b.nii.gz"), -1)
            .expect("written"),
        0
    );
    p.flush();
    assert!(o.text().starts_with("niiWrite: use_compression = 1\n"));
}

#[test]
fn fs642_a_text_to_the_headers_end() {
    let d = Dir::new("642");
    let mut h = header([3, 1, 1, 1, 1], 2, false);
    for b in &mut h.0[at::AUX_FILE..at::MAGIC] {
        *b = b'y';
    }
    h.set_short(at::QFORM_CODE, 0x0101);
    h.set_short(at::SFORM_CODE, 0x0101);
    for k in 0..22 {
        h.set_float(at::QUATERN_B + 4 * k, f32::from_bits(0x3f7f_7f7f));
    }
    // (the magic ends with a NUL: a header read whole never runs past its end)
    let n = file(&d, "a.nii", &h, &[0; 4], &[7]);
    let (mut p, o, _) = proc(Reproduce);
    p.gdiag_no = 1;
    read(&mut p, &n, NII);
    p.flush();
    assert!(o.text().contains("n+1 \n"));
    assert!(!noted(&p, "FS-642"));
}

#[test]
fn fs447_64_bit_voxels() {
    let d = Dir::new("447");
    for (mode, want) in [
        (Fix, [1, i32::MAX, i32::MIN, -4]),
        (Reproduce, [1, 0, 0, 1]),
    ] {
        for (name, format) in [("a.nii", NII), ("a.img", PAIR)] {
            let (mut p, _, _) = proc(mode);
            let mut m = p
                .mri_alloc_sequence(4, 1, 1, types::LONG, 1)
                .expect("a volume");
            let v: [i64; 4] = [1, 1 << 32, i64::MIN, -4];
            m.voxels = Some(v.iter().flat_map(|x| x.to_le_bytes()).collect());
            let n = d.name(name);
            assert_eq!(
                p.mri_write_type(&mut m, &n, format, -1).expect("written"),
                0
            );
            assert!(noted(&p, "FS-447"));
            assert_eq!(ints(&read(&mut p, &n, format).expect("a volume")), want);
        }
    }
}

/// A full disk (Linux's `/dev/full`): the close fails, or a row past 4,096 bytes.
#[cfg(target_os = "linux")]
#[test]
fn fs448_and_fs452_a_full_disk() {
    let d = Dir::new("448");
    for (name, format, id) in [
        ("a.nii", NII, "FS-448"),
        ("b.nii.gz", NII, "FS-448"),
        ("c.img", PAIR, "FS-452"),
        ("d.hdr", PAIR, "FS-452"),
    ] {
        std::os::unix::fs::symlink("/dev/full", d.0.join(name)).expect("a link");
        for (mode, status) in [(Fix, -5), (Reproduce, 0)] {
            let (mut p, _, _) = proc(mode);
            let mut m = volume(&mut p, [2, 1, 1, 1], types::UCHAR);
            let got = p
                .mri_write_type(&mut m, &d.name(name), format, -1)
                .expect("a status");
            assert_eq!(got, status, "{name}");
            assert!(noted(&p, id));
        }
    }
    for (name, format) in [("a.nii", NII), ("c.img", PAIR)] {
        let (mut p, _, e) = proc(Reproduce);
        let mut m = volume(&mut p, [90, 90, 1, 1], types::UCHAR);
        let got = p
            .mri_write_type(&mut m, &d.name(name), format, -1)
            .expect("a status");
        assert_eq!(got, -5);
        assert!(e.text().contains("error writing data to "));
    }
}

#[test]
fn fs449_as_many_rows_as_16_bits_do_not_hold() {
    let d = Dir::new("449");
    for (rows, mode, ends) in [
        (32_767, Fix, false),
        (32_768, Fix, true),
        (32_768, Reproduce, false),
        (32_769, Reproduce, true),
    ] {
        for (name, format) in [("a.nii", NII), ("a.img", PAIR)] {
            let (mut p, o, _) = proc(mode);
            let mut m = volume(&mut p, [1, rows, 1, 1], types::UCHAR);
            let got = p.mri_write_type(&mut m, &d.name(name), format, -1);
            if ends {
                assert!(matches!(got, Err(Stop::Exit(1))));
                assert!(o.text().contains(&format!(
                    "NIFTI FORMAT ERROR: nrows {rows} in volume exceeds "
                )));
            } else {
                assert_eq!(got.expect("written"), 0);
            }
            assert_eq!(noted(&p, "FS-449"), rows == 32_768);
        }
    }
}

/// A pair's names past FreeSurfer's buffers: cut or an abort with `reproduce`, whole by default (the
/// folders are too deep for other systems' names).
#[cfg(target_os = "linux")]
#[test]
fn fs451_and_fs453_long_names_of_a_pair() {
    let d = Dir::new("451");
    let base = d.name("");
    let mut folder = base.clone();
    while folder.len() < 800 {
        folder.extend_from_slice(&[b'd'; 199]);
        folder.push(b'/');
    }
    std::fs::create_dir_all(String::from_utf8_lossy(&folder).as_ref()).expect("the folders");
    let of = |n: usize| {
        let mut s = folder.clone();
        s.resize(n, b'n');
        s
    };
    let exists = |n: &[u8]| std::path::Path::new(String::from_utf8_lossy(n).as_ref()).exists();
    for mode in [Fix, Reproduce] {
        let stem = of(1021);
        let (mut p, _, e) = proc(mode);
        let mut m = volume(&mut p, [2, 1, 1, 1], types::UCHAR);
        assert_eq!(p.nifti1_write(&mut m, &stem).expect("written"), 0);
        assert!(noted(&p, "FS-451"));
        let (hdr, img) = ([&stem[..], b".hdr"].concat(), [&stem[..], b".img"].concat());
        let cut = |b: &[u8]| b[..1023].to_vec();
        let own = mode == Reproduce;
        assert_eq!(exists(&hdr), !own);
        assert_eq!(exists(&cut(&hdr)) && exists(&cut(&img)), own);
        assert_eq!(
            e.text(),
            if own {
                "nifti1Write: Truncation of hdr_fname\nnifti1Write: Truncation of img_fname\n"
            } else {
                ""
            }
        );
        let (mut p, _, e) = proc(mode);
        let r = p.nifti1_read(&stem, true).expect("read").expect("a volume");
        assert_eq!(r.voxels.as_deref(), Some(&[1u8, 2][..]));
        assert!(noted(&p, "FS-453"));
        assert_eq!(
            e.text().contains("nifti1Read: Truncation on line 7708\n"),
            own
        );
        for n in [&hdr, &img, &cut(&hdr), &cut(&img)] {
            let _ = std::fs::remove_file(String::from_utf8_lossy(n).as_ref());
        }
    }
    let (mut p, _, e) = proc(Reproduce);
    let mut m = volume(&mut p, [2, 1, 1, 1], types::UCHAR);
    assert!(matches!(
        p.nifti1_write(&mut m, &of(1024)),
        Err(Stop::Exit(134))
    ));
    assert!(
        e.text()
            .contains("*** buffer overflow detected ***: terminated\n")
    );
}

#[test]
fn fs454_scaled_unsigned_32_bit_data() {
    let d = Dir::new("454");
    let mut h = header([3, 2, 1, 1, 1], 768, false);
    h.set_float(at::SCL_SLOPE, 2.0);
    let v: Vec<u8> = [3u32, 1 << 31]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    let once = file(&d, "a.nii", &h, &[0; 4], &v);
    let twice = file(&d, "b.nii", &h, &[0; 4], &[&v[..], &v[..]].concat());
    let want = [6.0, 4_294_967_296.0];
    let (mut p, _, _) = proc(Fix);
    assert_eq!(floats(&read(&mut p, &once, NII).expect("a volume")), want);
    assert!(noted(&p, "FS-454"));
    let (mut p, _, e) = proc(Reproduce);
    assert!(read(&mut p, &once, NII).is_none());
    assert!(e.text().contains("niiRead(): error reading from "));
    assert_eq!(floats(&read(&mut p, &twice, NII).expect("a volume")), want);
}

#[test]
fn fs455_and_fs456_big_endian_doubles_and_complex_values() {
    let d = Dir::new("455");
    let h = big(header([3, 1, 1, 1, 1], 64, false));
    let n = file(&d, "a.nii", &h, &[0; 4], &1.5f64.to_be_bytes());
    let (mut p, _, _) = proc(Fix);
    assert_eq!(floats(&read(&mut p, &n, NII).expect("a volume")), [1.5]);
    assert!(noted(&p, "FS-455"));
    let (mut p, _, _) = proc(Reproduce);
    // its halves the other way round
    let half = f64::from_bits(1.5f64.to_bits().rotate_left(32)) as f32;
    assert_eq!(floats(&read(&mut p, &n, NII).expect("a volume")), [half]);

    let h = big(header([3, 1, 1, 1, 1], 32, false));
    let v = [1.5f32.to_be_bytes(), (-2.0f32).to_be_bytes()].concat();
    let n = file(&d, "b.nii", &h, &[0; 4], &v);
    let (mut p, _, _) = proc(Fix);
    assert_eq!(
        floats(&read(&mut p, &n, NII).expect("a volume")),
        [1.5, -2.0]
    );
    assert!(noted(&p, "FS-456"));
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(read(&mut p, &n, NII).expect("a volume").voxels, Some(v));
}

#[test]
fn fs457_unsigned_values_above_the_signed_range() {
    let d = Dir::new("457");
    let h = header([3, 1, 1, 1, 1], 768, false);
    let n = file(&d, "a.nii", &h, &[0; 4], &u32::MAX.to_le_bytes());
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        assert_eq!(ints(&read(&mut p, &n, NII).expect("a volume")), [-1]);
        assert!(noted(&p, "FS-457"));
    }
}

#[test]
fn fs458_extents_past_the_dimensions() {
    let d = Dir::new("458");
    let h = header([2, 1, 1, 2, 1], 2, false);
    let n = file(&d, "a.nii", &h, &[0; 4], &[5, 6]);
    for (mode, slices) in [(Fix, 1), (Reproduce, 2)] {
        let (mut p, _, _) = proc(mode);
        assert_eq!(read(&mut p, &n, NII).expect("a volume").geom.depth, slices);
        assert!(noted(&p, "FS-458"));
    }
}

/// An extension of a file: its size and code, its bytes to a multiple of 16.
fn extension(code: i32, swapped: bool, body: &[u8]) -> Vec<u8> {
    let mut b = body.to_vec();
    b.resize((body.len() + 8).div_ceil(16) * 16 - 8, 0);
    let int = |v: i32| {
        if swapped {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    [&int(b.len() as i32 + 8)[..], &int(code), &b].concat()
}

/// FreeSurfer's extension with a command line.
fn own_extension(swapped: bool) -> Vec<u8> {
    let mut b = vec![b'>', 0, 2, 1];
    b.extend(3i32.to_be_bytes());
    b.extend(2i64.to_be_bytes());
    b.extend(b"c\0");
    extension(14, swapped, &b)
}

#[test]
fn fs459_and_fs460_extensions_not_found() {
    let d = Dir::new("459");
    let own = [&[1u8, 0, 0, 0][..], &own_extension(true)].concat();
    let mut h = header([3, 1, 1, 1, 1], 2, false);
    h.set_float(at::VOX_OFFSET, (348 + own.len()) as f32);
    let swapped = file(&d, "a.nii", &big(h.clone()), &own, &[9]);
    let after = [
        &[1u8, 0, 0, 0][..],
        &extension(6, false, b"another program's"),
        &own_extension(false),
    ]
    .concat();
    h.set_float(at::VOX_OFFSET, (348 + after.len()) as f32);
    let second = file(&d, "b.nii", &h, &after, &[9]);
    for (n, id) in [(&swapped, "FS-459"), (&second, "FS-460")] {
        let (mut p, _, _) = proc(Fix);
        let m = read(&mut p, n, NII).expect("a volume");
        assert_eq!(
            (m.cmdlines, m.intent, m.version),
            (vec![b"c".to_vec()], 2, 513),
            "{id}"
        );
        assert!(noted(&p, id));
        assert_eq!(m.voxels, Some(vec![9]));
        let (mut p, o, _) = proc(Reproduce);
        let m = read(&mut p, n, NII).expect("a volume");
        assert_eq!((m.cmdlines.len(), m.intent), (0, 0), "{id}");
        assert!(noted(&p, id));
        p.flush();
        assert!(
            o.text()
                .contains("no valid extension read, rollback bytes read")
        );
    }
}

#[test]
fn fs641_a_file_that_ends_in_the_extender() {
    let d = Dir::new("641");
    let h = header([3, 1, 1, 1, 1], 2, false);
    let n = file(&d, "a.nii", &h, &[], &[1, 0]);
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        assert!(p.mri_read(&n, NII, false).expect("read").is_some());
        assert!(noted(&p, "FS-641"));
    }
}

#[test]
fn fs643_the_columns_of_a_big_endian_header() {
    let d = Dir::new("643");
    let mut h = header([3, -1, 1, 1, 1], 2, false);
    h.set_int(at::GLMIN, 2);
    let n = file(&d, "a.nii", &big(h), &[0; 4], &[5, 6]);
    for (mode, columns) in [(Fix, 2), (Reproduce, 2 << 24)] {
        let (mut p, _, _) = proc(mode);
        let m = p.mri_read(&n, NII, false).expect("read").expect("a header");
        assert_eq!(m.geom.width, columns);
        assert!(noted(&p, "FS-643"));
    }
}

#[test]
fn fs644_an_ico7_pair_without_frames() {
    let d = Dir::new("644");
    let h = header([4, 27_307, 1, 6, 0], 2, true);
    d.put("a.hdr", &h.0);
    let n = d.put("a.img", b"");
    let (mut p, o, _) = proc(Fix);
    assert!(read(&mut p, &n, PAIR).is_none());
    assert!(noted(&p, "FS-644"));
    p.flush();
    assert!(
        o.text()
            .contains("ERROR: mri_reshape: number of elements cannot change")
    );
    let (mut p, _, _) = proc(Reproduce);
    assert!(matches!(p.mri_read(&n, PAIR, true), Err(Stop::Exit(139))));
}

#[test]
fn a_warp_field_of_another_format_is_converted() {
    let d = Dir::new("warp");
    let (mut p, o, _) = proc(Fix);
    let mut m = volume(&mut p, [1, 1, 1, 3], types::FLOAT);
    m.intent = 3;
    m.warp_field_format = 0;
    assert_eq!(p.nii_write(&mut m, &d.name("a.nii"), -1), Ok(0));
    p.flush();
    assert!(
        o.text()
            .contains("niiWrite(): convert displacement from 0 to 3")
    );
    // (its geometries were never given)
    assert_eq!(m.warp_field_format, 3);
    assert!(noted(&p, "FS-929") && d.0.join("a.nii").exists());
}
