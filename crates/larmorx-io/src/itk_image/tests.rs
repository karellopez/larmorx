// SPDX-License-Identifier: Apache-2.0
//! The formats against each other and against themselves; ITK's own files are compared in the parity
//! suite `ants-image-formats`.

use larmorx_core::defects::{Notices, UpstreamDefects};
use larmorx_core::personal::PersonalDetails;

use super::*;

const WRITERS: [(&str, Format); 23] = [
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
    (".mnc", Format::Minc),
    (".mnc2", Format::Minc),
    (".jp2", Format::Jpeg2000),
    (".j2k", Format::Jpeg2000),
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
    for ending in [".mha", ".nrrd", ".vtk", ".h5", ".mnc"] {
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
    assert_eq!(writer_of("a.dcm"), Some(Format::Gdcm));
    // The signature alone makes no DICOM file: ITK has GDCM read all of it before it says so.
    std::fs::write(at("b"), [&[0u8; 128][..], b"DICM"].concat()).expect("written");
    assert_eq!(reader_of(&at("b")), None);
    // Files known by their name alone, or by a signature, that hold nothing.
    for (name, bytes, format) in [
        ("b.mnc", b"any".to_vec(), Format::Minc),
        ("b.jp2", b"any".to_vec(), Format::Jpeg2000),
        (
            "I.001",
            [b"IMGF".to_vec(), vec![0; 5000]].concat(),
            Format::Ge5,
        ),
    ] {
        std::fs::write(at(name), bytes).expect("written");
        assert_eq!(reader_of(&at(name)), Some(format), "{name}");
        read(&at(name), format, &mut fix()).expect_err("no image");
        read_header(&at(name), format, &mut fix()).expect_err("no image");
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

/// A MINC file keeps the order and the directions of the file its image came from, its variables, and voxels stored as
/// integers; its time points are the volumes of a series.
#[test]
fn minc_files_keep_what_they_were() {
    let dir = tempfile::tempdir().expect("a folder");
    let p = dir.path().join("a.mnc");
    let name = p.to_str().expect("a path");
    let g = geometry(&[5, 4, 3]);
    let data = values(Component::F32, 60);
    let mut d = Dictionary::new();
    d.text("dimension_order", "-Y+Z-X");
    d.text("storage_data_type", "s");
    d.text("history", "made here");
    d.text("patient:full_name", "Nobody");
    d.set("acquisition:echo_time", Value::Double(0.5));
    d.set(
        "acquisition:angles",
        Value::Array(Samples::F64(vec![1.0, 2.0])),
    );
    let save = |personal_details| {
        let image = Image {
            geometry: &g,
            meta: &ItkMeta::from_dictionary(d.clone()),
            component: Component::F32,
            pixel: Pixel::Scalar,
            components: 1,
            data: &data,
            compress: true,
            personal_details,
        };
        write(name, Format::Minc, &image, &mut fix()).expect("a MINC file");
        read(&p, Format::Minc, &mut fix()).expect("what was written")
    };
    let (h, s) = save(PersonalDetails::Keep);
    assert_eq!((h.component, &h.size), (Component::F32, &g.size));
    assert_eq!(
        h.dictionary.get_text("dimension_order"),
        Some(&b"-Y+Z-X"[..])
    );
    for (key, value) in d.iter() {
        assert_eq!(
            h.dictionary.get(std::str::from_utf8(key).expect("a name")),
            Some(value)
        );
    }
    for k in 0..3 {
        assert!((h.spacing[k] - g.spacing[k]).abs() < 1e-12);
        assert!((h.origin[k] - g.origin[k]).abs() < 1e-12);
    }
    let (Samples::F32(s), Samples::F32(written)) =
        (s, Samples::from_bytes(Component::F32, 60, &data))
    else {
        panic!("floats");
    };
    // 16 bits for a range of 120.
    assert!(s.iter().zip(&written).all(|(a, b)| (a - b).abs() < 0.002));
    let (h, _) = save(PersonalDetails::Remove);
    assert_eq!(h.dictionary.get("patient:full_name"), None);
    assert!(h.dictionary.get("acquisition:echo_time").is_some());
    assert!(
        !std::fs::read(&p)
            .expect("a file")
            .windows(6)
            .any(|w| w == b"Nobody")
    );
}

fn big(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// A volume of GE's slices is found from any of them.
#[test]
fn ge_slices_make_a_volume() {
    let dir = tempfile::tempdir().expect("a folder");
    for (file, place, series) in [
        ("c", 0x41u8, "7"),
        ("a", 0x43, "7"),
        ("b", 0x42, "7"),
        ("x", 0x40, "9"),
    ] {
        let mut b = vec![0u8; 6000];
        let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
        put(3072 + 140, b"SOMEONE");
        put(4096 + 62, series.as_bytes());
        put(4096 + 278, b"AXIAL");
        put(5120 + 88, b"1");
        // Sixteenths, ones and sixteens in Data General's numbers.
        put(5120 + 146, &[place, 0x10, 0, 0]);
        put(5120 + 154, &[0x41, 0x30, 0, 0]);
        put(5120 + 278, &[0x41, 0x18, 0, 0]);
        put(5120 + 274, &big(&[3, 2]));
        b.extend(big(&[i16::from(place); 6]));
        std::fs::write(dir.path().join(file), &b).expect("a file");
    }
    std::fs::write(dir.path().join("notes.txt"), "nothing").expect("a file");
    let p = dir.path().join("b");
    assert_eq!(reader_of(&p), Some(Format::Ge4));
    let (h, s) = read(&p, Format::Ge4, &mut fix()).expect("a volume");
    assert_eq!((h.size, h.spacing), (vec![3, 2, 3], vec![1.5, 1.5, 3.0]));
    assert_eq!(
        h.dictionary.get_text("ITK_PatientID"),
        Some(&b"SOMEONE"[..])
    );
    let expected: Vec<i16> = [0x41, 0x42, 0x43].iter().flat_map(|v| [*v; 6]).collect();
    assert_eq!(s, Samples::I16(expected));
}

/// Bruker's frames get their slopes and offsets, and the slices come before the echoes.
#[test]
fn bruker_frames_are_put_in_order() {
    let dir = tempfile::tempdir().expect("a folder");
    let head = "##TITLE=x\n".repeat(8);
    let text = "##$VisuCoreFrameCount=4\n##$VisuCoreDim=2\n##$VisuCoreSize=( 2 )\n3 2\n\
                ##$VisuCoreExtent=( 2 )\n6 8\n##$VisuCoreOrientation=( 1, 9 )\n1 0 0 0 1 0 0 0 1\n\
                ##$VisuCorePosition=( 2, 3 )\n0 0 0 0 0 5\n##$VisuCoreDataSlope=( 4 )\n1 2 1 1\n\
                ##$VisuCoreDataOffs=( 4 )\n0 0 0 0.5\n##$VisuCoreWordType=_16BIT_SGN_INT\n\
                ##$VisuCoreByteOrder=bigEndian\n\
                ##$VisuFGOrderDesc=( 2 )\n(2, <FG_ECHO>, <>, 0, 1) (2, <FG_SLICE>, <>, 1, 2)\n##END=\n";
    std::fs::write(dir.path().join("visu_pars"), format!("{head}{text}")).expect("a file");
    let frames: Vec<i16> = (1..=4).flat_map(|k| [10 * k; 6]).collect();
    let p = dir.path().join("2dseq");
    std::fs::write(&p, big(&frames)).expect("a file");
    assert_eq!(reader_of(&p), Some(Format::Bruker));
    let (h, s) = read(&p, Format::Bruker, &mut fix()).expect("an image");
    assert_eq!(
        (h.size, h.spacing),
        (vec![3, 2, 2, 2], vec![2.0, 4.0, 5.0, 1.0])
    );
    assert_eq!(h.origin, [1.0, 2.0, 0.0, 0.0]);
    let expected: Vec<f32> = [10.0, 30.0, 40.0, 40.5]
        .iter()
        .flat_map(|v| [*v; 6])
        .collect();
    assert_eq!(s, Samples::F32(expected));

    // ITK reads any other file in the folder as such an image.
    let other = dir.path().join("o.nrrd");
    save(&other, &geometry(&[3, 2, 2]), Component::U8, 1, false).expect("an image");
    let mut fixed = fix();
    assert_eq!(format_of(&other, &mut fixed), Some(Format::Nrrd));
    assert_eq!(fixed.as_slice().len(), 1);
    let mut itk = Notices::new(UpstreamDefects::Reproduce);
    assert_eq!(format_of(&other, &mut itk), Some(Format::Bruker));
}

/// The numbers of [`values`].
fn expected(n: usize) -> Vec<f64> {
    (0..n).map(|i| ((i * 37 + i / 7) % 120) as f64).collect()
}

fn numbers(samples: &Samples) -> Vec<f64> {
    match samples {
        Samples::U8(v) => v.iter().map(|x| f64::from(*x)).collect(),
        Samples::I8(v) => v.iter().map(|x| f64::from(*x)).collect(),
        Samples::U16(v) => v.iter().map(|x| f64::from(*x)).collect(),
        Samples::I16(v) => v.iter().map(|x| f64::from(*x)).collect(),
        Samples::U32(v) => v.iter().map(|x| f64::from(*x)).collect(),
        Samples::I32(v) => v.iter().map(|x| f64::from(*x)).collect(),
        Samples::U64(v) => v.iter().map(|x| *x as f64).collect(),
        Samples::I64(v) => v.iter().map(|x| *x as f64).collect(),
        Samples::F32(v) => v.iter().map(|x| f64::from(*x)).collect(),
        Samples::F64(v) => v.clone(),
    }
}

/// DICOM written and read again: slices of every integer type, volumes of two, the same file every time.
#[test]
fn dicom_is_written() {
    let dir = tempfile::tempdir().expect("a folder");
    let at = |name: &str| dir.path().join(name);
    for (size, types) in [
        (vec![9, 7], &TYPES[..6]),
        (vec![9, 7, 4], &[Component::U8, Component::U16][..]),
    ] {
        let g = geometry(&size);
        for &t in types {
            let p = at("a.dcm");
            save(&p, &g, t, 1, true).expect("written");
            let first = std::fs::read(&p).expect("the file");
            save(&at("b.dcm"), &g, t, 1, true).expect("written");
            assert_eq!(
                first,
                std::fs::read(at("b.dcm")).expect("the file"),
                "{t:?}"
            );
            let mut notices = Notices::new(UpstreamDefects::Fix);
            let (header, samples) = read(&p, Format::Gdcm, &mut notices).expect("read");
            assert_eq!(header.geometry().size[..size.len()], size[..]);
            assert_eq!(header.component.size(), t.size(), "{t:?}");
            assert_eq!(numbers(&samples), expected(size.iter().product()), "{t:?}");
            if size.len() == 3 {
                assert_eq!(header.geometry().spacing, g.spacing);
                assert_eq!(header.geometry().origin, g.origin);
            }
        }
        let refused = if size.len() == 3 {
            Component::I16
        } else {
            Component::F32
        };
        save(&at("c.dcm"), &g, refused, 1, true).expect_err("no such file");
    }
    save(
        &at("d.dcm"),
        &geometry(&[9, 7, 4, 2]),
        Component::U8,
        1,
        true,
    )
    .expect_err("a series");
}

/// ITK-165: the slices of a left-handed volume lie where they were.
#[test]
fn left_handed_dicom_volumes_keep_their_slices_in_place() {
    let dir = tempfile::tempdir().expect("a folder");
    let p = dir.path().join("a.dcm");
    let mut g = geometry(&[9, 7, 4]);
    g.direction[0][0] = -1.0;
    save(&p, &g, Component::U8, 1, true).expect("written");
    let mut notices = Notices::new(UpstreamDefects::Fix);
    let (header, samples) = read(&p, Format::Gdcm, &mut notices).expect("read");
    let (data, truth) = (numbers(&samples), expected(252));
    assert_eq!(
        header.geometry().origin[2],
        g.origin[2] + 3.0 * g.spacing[2]
    );
    assert_eq!(header.geometry().direction[2][2], -1.0);
    for k in 0..4 {
        assert_eq!(data[k * 63..][..63], truth[(3 - k) * 63..][..63]);
    }
}
