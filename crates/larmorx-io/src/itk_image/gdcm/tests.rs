// SPDX-License-Identifier: Apache-2.0
//! Files made here, element by element. What ANTs reads from such files is compared in the parity
//! suite `ants-image-formats` (`d_*.dcm`); here are the ways larmorx differs from it, and files no
//! reader should fall over.

use std::path::PathBuf;

use larmorx_core::defects::{Notices, UpstreamDefects};
use larmorx_core::personal::PersonalDetails;

use super::super::{Component, Format, Image, Samples, read, reader_of, write, writer_of};
use super::*;

const MR: &[u8] = b"1.2.840.10008.5.1.4.1.1.4\0";

fn element(tag: u32, vr: &[u8; 2], value: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&((tag >> 16) as u16).to_le_bytes());
    out.extend_from_slice(&(tag as u16).to_le_bytes());
    out.extend_from_slice(vr);
    let value = if value.len() % 2 == 1 {
        [value, b" "].concat()
    } else {
        value.to_vec()
    };
    if vr == b"OW" || vr == b"OB" {
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&(value.len() as u32).to_le_bytes());
    } else {
        out.extend_from_slice(&(value.len() as u16).to_le_bytes());
    }
    out.extend(value);
    out
}

fn short(tag: u32, v: u16) -> Vec<u8> {
    element(tag, b"US", &v.to_le_bytes())
}

/// The file's own information before `elements`.
fn file(syntax: &[u8], elements: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0; 128];
    out.extend_from_slice(b"DICM");
    let info = [
        element(0x0002_0002, b"UI", MR),
        element(0x0002_0010, b"UI", syntax),
    ]
    .concat();
    out.extend(element(
        0x0002_0000,
        b"UL",
        &(info.len() as u32).to_le_bytes(),
    ));
    out.extend(info);
    out.extend(elements.concat());
    out
}

/// The elements of a 4 × 2 image of the bits (allocated, stored, sign), without its pixels.
fn head(colour: &[u8], [allocated, stored, sign]: [u16; 3], more: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut e = vec![
        element(0x0008_0016, b"UI", MR),
        element(0x0008_0020, b"DA", b"20200102"),
        element(0x0008_0060, b"CS", b"MR"),
        element(0x0010_0010, b"PN", b"Phantom^Made"),
        element(0x0020_0032, b"DS", b"1\\2\\3"),
        short(0x0028_0002, 1),
        element(0x0028_0004, b"CS", colour),
        short(0x0028_0010, 2),
        short(0x0028_0011, 4),
        element(0x0028_0030, b"DS", b"1.5\\0.5"),
        short(0x0028_0100, allocated),
        short(0x0028_0101, stored),
        short(0x0028_0102, stored - 1),
        short(0x0028_0103, sign),
    ];
    e.extend_from_slice(more);
    e
}

const EXPLICIT: &[u8] = b"1.2.840.10008.1.2.1\0";

fn plain(colour: &[u8], bits: [u16; 3], more: &[Vec<u8>], pixels: &[u8]) -> Vec<u8> {
    let mut e = head(colour, bits, more);
    e.push(element(0x7fe0_0010, b"OW", pixels));
    file(EXPLICIT, &e)
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("lx-gdcm-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&p).expect("a folder");
        Folder(p)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, bytes).expect("a file");
        p
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The image of a file, or its error, and the defects named.
fn load(bytes: &[u8], mode: UpstreamDefects) -> (Result<(Header, Samples)>, Vec<String>) {
    let folder = Folder::new(
        &format!("{}-{:?}", bytes.len(), std::thread::current().id())
            .replace(|c: char| !c.is_ascii_alphanumeric(), ""),
    );
    let p = folder.file("a.dcm", bytes);
    assert_eq!(reader_of(&p), Some(Format::Gdcm));
    let mut notices = Notices::new(mode);
    let found = read(&p, Format::Gdcm, &mut notices);
    let ids = notices.into_vec();
    (found, ids.iter().map(|n| n.defect.id.to_owned()).collect())
}

const FIX: UpstreamDefects = UpstreamDefects::Fix;
const AS_ITK: UpstreamDefects = UpstreamDefects::Reproduce;

fn words(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|x| (*x as u16).to_le_bytes()).collect()
}

#[test]
fn a_plain_slice() {
    let v = [0, 1, 2, 3, 4, 5, 6, 0xf007];
    let bytes = plain(b"MONOCHROME2", [16, 12, 0], &[], &words(&v));
    for mode in [FIX, AS_ITK] {
        let (found, defects) = load(&bytes, mode);
        let (h, s) = found.expect("an image");
        assert_eq!((h.size, h.component), (vec![4, 2, 1], Component::U16));
        assert_eq!(
            (h.spacing, h.origin),
            (vec![0.5, 1.5, 1.0], vec![1.0, 2.0, 3.0])
        );
        // The bits no pixel uses are cleared.
        assert_eq!(s, Samples::U16(vec![0, 1, 2, 3, 4, 5, 6, 7]));
        assert_eq!(
            h.dictionary.get_text("0010|0010"),
            Some(&b"Phantom^Made"[..])
        );
        assert!(defects.is_empty());
    }
}

/// ITK-149: signed values that an intercept makes positive.
#[test]
fn an_intercept_that_leaves_no_negative_value() {
    let more = [
        element(0x0028_1052, b"DS", b"2048"),
        element(0x0028_1053, b"DS", b"1"),
    ];
    let v = [-2048, -1, 0, 1, 2, 3, 4, 2047];
    let bytes = plain(b"MONOCHROME2", [16, 12, 1], &more, &words(&v));
    let (found, defects) = load(&bytes, FIX);
    let expected = v.map(|x| (x + 2048) as u16).to_vec();
    assert_eq!(found.expect("an image").1, Samples::U16(expected));
    assert_eq!(defects, ["ITK-149"]);
    let (found, defects) = load(&bytes, AS_ITK);
    assert_eq!(
        found.unwrap_err().to_string(),
        "ITK ERROR: Pixel type larger than output type"
    );
    assert_eq!(defects, ["ITK-149"]);
}

/// ITK-148: pixels beyond the file's end.
#[test]
fn a_file_cut_short() {
    let bytes = plain(b"MONOCHROME2", [16, 16, 0], &[], &words(&[9; 8]));
    let cut = &bytes[..bytes.len() - 5];
    let (found, defects) = load(cut, FIX);
    assert!(
        found
            .unwrap_err()
            .to_string()
            .ends_with("ends before its last voxel")
    );
    assert_eq!(defects, ["ITK-148"]);
    let (found, defects) = load(cut, AS_ITK);
    let expected = [9, 9, 9, 9, 9, 9 - 9, 0, 0];
    let Samples::U16(v) = found.expect("an image").1 else {
        panic!("16 bits");
    };
    assert_eq!(
        (v[..5].to_vec(), v[6..].to_vec()),
        (expected[..5].to_vec(), vec![0, 0])
    );
    assert_eq!(defects, ["ITK-148"]);
}

/// ITK-150: from dark to bright in 32 bits.
#[test]
fn an_inverted_image_of_32_bits() {
    let v = [0u32, 1, 2, 3, 4, 5, 6, u32::MAX];
    let pixels: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    let bytes = plain(b"MONOCHROME1", [32, 32, 0], &[], &pixels);
    let (found, defects) = load(&bytes, FIX);
    let expected = v.map(|x| u32::MAX - x).to_vec();
    assert_eq!(found.expect("an image").1, Samples::U32(expected));
    assert_eq!(defects, ["ITK-150"]);
    let (found, defects) = load(&bytes, AS_ITK);
    assert_eq!(found.expect("an image").1, Samples::U32(vec![0; 8]));
    assert_eq!(defects, ["ITK-150"]);
}

/// ITK-151 and ITK-153: 12-bit pixels with a sign, and 24 bits in 32.
#[test]
fn pixels_of_odd_widths() {
    let v = [-2048, -1, 0, 1, 2, 3, 4, 2047];
    let mut packed = Vec::new();
    for p in v.as_chunks::<2>().0.iter() {
        let (a, b) = ((p[0] & 0xfff) as u32, (p[1] & 0xfff) as u32);
        packed.extend_from_slice(&(a | b << 12).to_le_bytes()[..3]);
    }
    let bytes = plain(b"MONOCHROME2", [12, 12, 1], &[], &packed);
    let (found, defects) = load(&bytes, FIX);
    let expected = v.map(|x| x as i16).to_vec();
    assert_eq!(found.expect("an image").1, Samples::I16(expected));
    assert_eq!(defects, ["ITK-151"]);
    let (found, defects) = load(&bytes, AS_ITK);
    let expected = v.map(|x| (x & 0xfff) as i16).to_vec();
    assert_eq!(found.expect("an image").1, Samples::I16(expected));
    assert_eq!(defects, ["ITK-151"]);

    let v = [-8_388_608i32, -1, 0, 1, 2, 3, 4, 8_388_607];
    let pixels: Vec<u8> = (v.iter())
        .flat_map(|x| (x & 0xff_ffff).to_le_bytes())
        .collect();
    let bytes = plain(b"MONOCHROME2", [32, 24, 1], &[], &pixels);
    let (found, defects) = load(&bytes, FIX);
    assert_eq!(found.expect("an image").1, Samples::I32(v.to_vec()));
    assert_eq!(defects, ["ITK-153"]);
    let (found, defects) = load(&bytes, AS_ITK);
    assert!(
        found
            .unwrap_err()
            .to_string()
            .ends_with("Failed to get the buffer!")
    );
    assert_eq!(defects, ["ITK-153"]);
}

/// Personal details go into a NRRD, MetaImage or HDF5 file as ITK writes them, and are left out of
/// it when that is asked for; neither is a defect.
#[test]
fn personal_details_stay_unless_asked() {
    let folder = Folder::new("person");
    let p = folder.file(
        "a.dcm",
        &plain(b"MONOCHROME2", [16, 12, 0], &[], &words(&[7; 8])),
    );
    for mode in [FIX, AS_ITK] {
        let mut notices = Notices::new(mode);
        let (h, s) = read(&p, Format::Gdcm, &mut notices).expect("an image");
        for ending in ["nrrd", "mha", "h5"] {
            for personal_details in [PersonalDetails::Keep, PersonalDetails::Remove] {
                let name = folder.0.join(format!("o.{ending}"));
                let name = name.to_str().expect("a path");
                let image = Image {
                    geometry: &h.geometry(),
                    meta: &h.meta(),
                    component: h.component,
                    pixel: h.pixel,
                    components: 1,
                    data: s.bytes(),
                    compress: false,
                    personal_details,
                };
                let format = writer_of(name).expect("a writer");
                write(name, format, &image, &mut notices).expect("a file");
                let bytes = std::fs::read(name).expect("the file");
                let has = |w: &[u8]| bytes.windows(w.len()).any(|b| b == w);
                let kept = personal_details == PersonalDetails::Keep;
                let what = format!("{ending} {personal_details}");
                assert_eq!(
                    (has(b"Phantom^Made"), has(b"20200102")),
                    (kept, kept),
                    "{what}"
                );
                assert!(has(b"0008|0060") && has(b"0028|0030"), "{what}");
            }
        }
        assert!(notices.is_empty());
    }
}

/// Files cut anywhere, or with one byte changed, end in an image or an error, never in a panic.
#[test]
fn broken_files_do_no_harm() {
    let sequence = [
        element(0x0008_1140, b"SQ", &[]),
        element(0x0028_0008, b"IS", b"1"),
    ];
    let whole = plain(b"MONOCHROME2", [16, 12, 0], &sequence, &words(&[7; 8]));
    let of = |bytes: Vec<u8>| {
        let bytes = Bytes::of(bytes);
        if let Some(mut image) = bytes.image() {
            let name = "a";
            let mut notices = Notices::new(FIX);
            if header_of(&image, name, &mut notices).is_ok() {
                let plan = plan(&image, name, &mut notices).expect("planned before");
                let _ = values_of(&mut image, &plan, name, &mut notices);
            }
        }
    };
    for n in 0..whole.len() {
        of(whole[..n].to_vec());
        for v in [0, 1, 0x7f, 0xff] {
            let mut b = whole.clone();
            b[n] = v;
            // An image of 65,535 rows is allowed, but is not what this test is about.
            of(b);
        }
    }
}
