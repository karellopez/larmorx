// SPDX-License-Identifier: Apache-2.0
//! The formats against each other and against themselves; ITK's own files are compared in the parity
//! suite `ants-image-formats`.

use larmorx_core::defects::{Notices, UpstreamDefects};
use larmorx_core::personal::PersonalDetails;

use super::*;

const WRITERS: [(&str, Format); 19] = [
    (".mha", Format::Meta),
    (".mhd", Format::Meta),
    (".nrrd", Format::Nrrd),
    (".nhdr", Format::Nrrd),
    (".vtk", Format::Vtk),
    (".gipl", Format::Gipl),
    (".gipl.gz", Format::Gipl),
    (".mgh", Format::Mgh),
    (".mgz", Format::Mgh),
    (".mrc", Format::Mrc),
    (".rec", Format::Mrc),
    (".spr", Format::Stimulate),
    (".h5", Format::Hdf5),
    (".hdf4", Format::Hdf5),
    (".tif", Format::Tiff),
    (".png", Format::Png),
    (".bmp", Format::Bmp),
    (".pic", Format::BioRad),
    (".lsm", Format::Lsm),
];

const TYPES: [Component; 8] = [
    Component::U8,
    Component::I8,
    Component::U16,
    Component::I16,
    Component::U32,
    Component::I32,
    Component::F32,
    Component::F64,
];

fn geometry(size: &[usize]) -> ItkGeometry {
    let n = size.len();
    ItkGeometry {
        ndim: n,
        size: size.to_vec(),
        spacing: (0..n).map(|i| 1.0 + 0.5 * i as f64).collect(),
        origin: (0..n).map(|i| 4.0 - 2.5 * i as f64).collect(),
        direction: (0..n)
            .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
            .collect(),
        source: GeometrySource::Default,
        flipped: vec![false; n],
    }
}

/// Values every type holds, as the bytes of `component`.
fn values(component: Component, n: usize) -> Vec<u8> {
    let v: Vec<u8> = (0..n).map(|i| ((i * 37 + i / 7) % 120) as u8).collect();
    macro_rules! of {
        ($t:ty) => {
            v.iter()
                .flat_map(|x| <$t>::from(*x).to_le_bytes())
                .collect()
        };
    }
    match component {
        Component::U8 => v,
        Component::I8 => v,
        Component::U16 => of!(u16),
        Component::I16 => of!(i16),
        Component::U32 => of!(u32),
        Component::I32 => of!(i32),
        Component::U64 => of!(u64),
        Component::I64 => of!(i64),
        Component::F32 => of!(f32),
        Component::F64 => of!(f64),
    }
}

fn fix() -> Notices {
    Notices::new(UpstreamDefects::Fix)
}

fn save(
    path: &Path,
    g: &ItkGeometry,
    component: Component,
    components: usize,
    compress: bool,
) -> Result<()> {
    let name = path.to_str().expect("a path");
    let count: usize = g.size.iter().product::<usize>() * components;
    let data = values(component, count);
    let image = Image {
        geometry: g,
        meta: &ItkMeta::default(),
        component,
        pixel: if components == 1 {
            Pixel::Scalar
        } else {
            Pixel::Vector
        },
        components,
        data: &data,
        compress,
        personal_details: PersonalDetails::Keep,
    };
    write(name, writer_of(name).expect("a writer"), &image, &mut fix())
}

/// Every type and dimension a writer takes comes back: the size, the spacing and the values
/// (which types a format refuses, ITK decides; at least one is taken).
#[test]
fn what_is_written_is_read() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut taken = Vec::new();
    for (ending, format) in WRITERS {
        let mut n = 0;
        for size in [vec![7, 5], vec![5, 4, 3], vec![4, 3, 2, 3]] {
            for component in TYPES {
                for compress in [false, true] {
                    let g = geometry(&size);
                    let p = dir
                        .path()
                        .join(format!("i{}{component:?}{compress}{ending}", size.len()));
                    assert_eq!(
                        writer_of(p.to_str().expect("a path")),
                        Some(format),
                        "{ending}"
                    );
                    if save(&p, &g, component, 1, compress).is_err() {
                        continue;
                    }
                    let mut notices = fix();
                    assert_eq!(reader_of(&p), Some(format), "{}", p.display());
                    let (h, s) = read(&p, format, &mut notices).expect("what was written");
                    let what = format!("{ending} {size:?} {component:?}");
                    let voxels: usize = size.iter().product();
                    // (An MGH file's frames are its values per voxel; a BMP file's gray values
                    // come back through its palette, as three equal colours.)
                    let colours = if format == Format::Bmp { 3 } else { 1 };
                    assert_eq!(h.values(), voxels * colours, "{what}");
                    let as_f64 = |s: Samples, k: usize| match s.into_voxels(k) {
                        ItkVoxels::F32(v) => v.into_iter().map(f64::from).collect(),
                        ItkVoxels::F64(v) => v,
                    };
                    let want = Samples::from_bytes(component, voxels, &values(component, voxels));
                    assert_eq!(as_f64(s, h.components)[..voxels], as_f64(want, 1), "{what}");
                    let head = read_header(&p, format, &mut notices).expect("the header");
                    assert_eq!(head.size, h.size, "{what}");
                    n += 1;
                }
            }
        }
        taken.push((ending, n));
    }
    assert!(taken.iter().all(|(_, n)| *n > 0), "{taken:?}");
}

/// The formats that hold vectors hold them voxel by voxel.
#[test]
fn vectors_come_back() {
    let dir = tempfile::tempdir().expect("a folder");
    for ending in [".mha", ".nrrd", ".vtk", ".h5"] {
        let p = dir.path().join(format!("v{ending}"));
        let g = geometry(&[4, 3, 2]);
        save(&p, &g, Component::F32, 3, true).expect("vectors");
        let (h, s) = read(&p, reader_of(&p).expect("a reader"), &mut fix()).expect("vectors");
        assert_eq!(
            (h.components, h.size.as_slice()),
            (3, [4, 3, 2].as_slice()),
            "{ending}"
        );
        let ItkVoxels::F32(planar) = s.into_voxels(3) else {
            panic!("floats")
        };
        let bytes = values(Component::F32, 72);
        let first: Vec<f32> = bytes
            .as_chunks::<12>()
            .0
            .iter()
            .map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
            .collect();
        assert_eq!(planar[..24], first, "{ending}");
    }
}

/// A file cut short: refused by default, its missing voxels 0 with `reproduce` where ITK goes on
/// (ITK-136).
#[test]
fn files_cut_short() {
    let dir = tempfile::tempdir().expect("a folder");
    for ending in [".vtk", ".gipl", ".mrc", ".mgh"] {
        let p = dir.path().join(format!("c{ending}"));
        save(&p, &geometry(&[5, 4, 3]), Component::F32, 1, false).expect("written");
        let whole = std::fs::read(&p).expect("the file");
        let data = 60 * 4;
        let head = whole.len() - data;
        std::fs::write(&p, &whole[..head + 40]).expect("cut");
        let format = reader_of(&p).expect("a reader");
        assert!(read(&p, format, &mut fix()).is_err(), "{ending}");
        let mut notices = Notices::new(UpstreamDefects::Reproduce);
        let (_, s) = read(&p, format, &mut notices).expect("as ITK reads it");
        assert!(notices.contains(&defects::ITK_136), "{ending}");
        let ItkVoxels::F32(v) = s.into_voxels(1) else {
            panic!("floats")
        };
        assert_ne!(v[1], 0.0, "{ending}");
        assert!(v[10..].iter().all(|x| *x == 0.0), "{ending}");
    }
}

/// A volume does not fit into a PNG file (ITK-146); one slice does.
#[test]
fn png_holds_one_slice() {
    let dir = tempfile::tempdir().expect("a folder");
    let p = dir.path().join("a.png");
    assert!(save(&p, &geometry(&[5, 4, 3]), Component::U8, 1, true).is_err());
    assert!(!p.exists());
    save(&p, &geometry(&[5, 4, 1]), Component::U8, 1, true).expect("one slice");
}

/// Which reader takes a file: by what it holds for most, by its name for a few.
#[test]
fn readers_are_asked_in_itks_order() {
    let dir = tempfile::tempdir().expect("a folder");
    let g = geometry(&[5, 4]);
    let at = |name: &str| dir.path().join(name);
    save(&at("a.png"), &g, Component::U8, 1, true).expect("written");
    std::fs::rename(at("a.png"), at("a.dat")).expect("renamed");
    assert_eq!(reader_of(&at("a.dat")), Some(Format::Png));
    save(&at("a.mha"), &g, Component::U8, 1, true).expect("written");
    std::fs::rename(at("a.mha"), at("b.dat")).expect("renamed");
    assert_eq!(reader_of(&at("b.dat")), None, "MetaImage goes by the name");
    std::fs::write(at("c.dat"), b"neither").expect("written");
    assert_eq!(reader_of(&at("c.dat")), None);
    assert_eq!(writer_of("c.dat"), None);
    // Formats ITK has and larmorx has not yet: their names are known, and refused by name.
    assert_eq!(writer_of("a.mnc"), Some(Format::Minc));
    let e = save(&at("a.mnc"), &g, Component::U8, 1, true).expect_err("not yet");
    assert!(e.to_string().contains("not supported yet"), "{e}");
    // The signature alone makes no DICOM file: ITK has GDCM read all of it before it says so.
    std::fs::write(at("b"), [&[0u8; 128][..], b"DICM"].concat()).expect("written");
    assert_eq!(reader_of(&at("b")), None);
    for (name, bytes, format) in [
        ("b.mnc", b"any".as_slice(), Format::Minc),
        ("b.jp2", b"any", Format::Jpeg2000),
        ("I.001", b"IMGF", Format::Ge5),
    ] {
        std::fs::write(at(name), bytes).expect("written");
        assert_eq!(reader_of(&at(name)), Some(format), "{name}");
        let e = read(&at(name), format, &mut fix()).expect_err("not yet");
        assert!(e.to_string().contains("not supported yet"), "{e}");
    }
}

/// An NRRD header's own entries go into the dictionary.
#[test]
fn text_headers_keep_their_entries() {
    let dir = tempfile::tempdir().expect("a folder");
    let p = dir.path().join("n.nrrd");
    let head = "NRRD0004\ntype: short\ndimension: 2\nsizes: 2 2\nendian: little\nencoding: raw\nmy key:=a value\n\n";
    let mut b = head.as_bytes().to_vec();
    b.extend_from_slice(&[1, 0, 2, 0, 3, 0, 4, 0]);
    std::fs::write(&p, b).expect("written");
    let (h, s) = read(&p, Format::Nrrd, &mut fix()).expect("read");
    assert_eq!(s, Samples::I16(vec![1, 2, 3, 4]));
    assert_eq!(
        h.dictionary.get("my key"),
        Some(&Value::Text(b"a value".to_vec()))
    );
}
