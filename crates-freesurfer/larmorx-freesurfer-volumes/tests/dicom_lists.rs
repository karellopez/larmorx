// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What `mri_convert` corrects by default where a user says which DICOM files belong together, or the files say
//! it: a list of any name (FS-2114), `--sdcmlist` with the default reader (FS-2113), and the acquisition times
//! of files without an image number, read by FreeSurfer's older loader (FS-2125). The files are written here
//! from the DICOM standard: slices of 2 x 2 voxels that hold one number each.

use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_volumes::mri_convert;

/// A slice at `z` mm: every voxel is `value`; `time`: when it was acquired; `number`: its image number.
fn slice(z: u32, value: u16, time: &str, number: Option<u32>) -> Vec<u8> {
    let mut out = [vec![0; 128], b"DICM".to_vec()].concat();
    let mut put = |group: u16, element: u16, vr: &[u8; 2], value: &[u8]| {
        let mut value = value.to_vec();
        if value.len() % 2 == 1 {
            value.push(if vr == b"UI" { 0 } else { b' ' });
        }
        out.extend(group.to_le_bytes());
        out.extend(element.to_le_bytes());
        out.extend(vr);
        if vr == b"OW" {
            out.extend([0, 0]);
            out.extend((value.len() as u32).to_le_bytes());
        } else {
            out.extend((value.len() as u16).to_le_bytes());
        }
        out.extend(value);
    };
    put(0x2, 0x10, b"UI", b"1.2.840.10008.1.2.1");
    put(0x8, 0x8, b"CS", b"ORIGINAL\\PRIMARY\\M\\ND");
    put(0x8, 0x20, b"DA", b"20240102");
    put(0x8, 0x30, b"TM", b"101010");
    put(0x8, 0x32, b"TM", time.as_bytes());
    put(0x8, 0x60, b"CS", b"MR");
    put(0x8, 0x70, b"LO", b"TOSHIBA");
    put(0x18, 0x50, b"DS", b"3");
    put(0x18, 0x80, b"DS", b"2000");
    put(0x18, 0x81, b"DS", b"30");
    put(0x18, 0x88, b"DS", b"3");
    put(0x18, 0x5100, b"CS", b"HFS");
    put(0x20, 0xd, b"UI", b"1.2.3");
    put(0x20, 0xe, b"UI", b"1.2.3.4");
    put(0x20, 0x11, b"IS", b"7");
    if let Some(n) = number {
        put(0x20, 0x13, b"IS", n.to_string().as_bytes());
    }
    put(0x20, 0x32, b"DS", format!("0\\0\\{z}").as_bytes());
    put(0x20, 0x37, b"DS", b"1\\0\\0\\0\\1\\0");
    put(0x28, 0x2, b"US", &1u16.to_le_bytes());
    put(0x28, 0x4, b"CS", b"MONOCHROME2");
    put(0x28, 0x10, b"US", &2u16.to_le_bytes());
    put(0x28, 0x11, b"US", &2u16.to_le_bytes());
    put(0x28, 0x30, b"DS", b"1\\1");
    put(0x28, 0x100, b"US", &16u16.to_le_bytes());
    put(0x28, 0x101, b"US", &16u16.to_le_bytes());
    put(0x28, 0x102, b"US", &15u16.to_le_bytes());
    put(0x28, 0x103, b"US", &0u16.to_le_bytes());
    put(0x7fe0, 0x10, b"OW", &value.to_le_bytes().repeat(4));
    out
}

/// `mri_convert <words> o.mgh` in `dir`: its status, the slices (their first voxel, slice by slice and volume
/// by volume), the volumes, the defects noted and what it printed.
fn convert(
    dir: &Path,
    mode: UpstreamDefects,
    words: &str,
) -> (u8, Vec<i32>, i32, Vec<String>, String) {
    let settings = Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs([("USER", "probe")]),
        dir: Some(dir.to_path_buf()),
    };
    let args: Vec<String> = words.split(' ').chain(["o.mgh"]).map(Into::into).collect();
    let _ = std::fs::remove_file(dir.join("o.mgh"));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = mri_convert::main::run(&args, &settings, &mut out, &mut err);
    let text = String::from_utf8_lossy(&err).into_owned();
    let ids = text
        .lines()
        .filter_map(|l| l.strip_prefix("larmorx: upstream defect "));
    let ids = ids.map(|l| l.split(' ').next().unwrap_or_default().to_owned());
    let ids = ids.collect();
    let Ok(data) = std::fs::read(dir.join("o.mgh")) else {
        return (status, Vec::new(), 0, ids, text);
    };
    let int = |k: usize| i32::from_be_bytes(data[4 * k..4 * k + 4].try_into().expect("4 bytes"));
    let [w, h, d, frames, kind] = [1, 2, 3, 4, 5].map(int);
    let size = if matches!(kind, 4 | 10) { 2 } else { 4 };
    let first = |k: i32| {
        let at = 284 + (k * w * h * size) as usize;
        let bytes = &data[at..at + size as usize];
        match kind {
            4 | 10 => i32::from(i16::from_be_bytes(bytes.try_into().expect("2 bytes"))),
            3 => f32::from_be_bytes(bytes.try_into().expect("4 bytes")) as i32,
            _ => i32::from_be_bytes(bytes.try_into().expect("4 bytes")),
        }
    };
    (
        status,
        (0..d * frames).map(first).collect(),
        frames,
        ids,
        text,
    )
}

/// Four slices in `in/`, and lists of the two in the middle, named in the way each option wants.
fn four() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::create_dir(dir.path().join("in")).expect("a folder");
    for k in 0..4 {
        let file = slice(3 * k, 10 + k as u16, "101011", Some(k + 1));
        std::fs::write(dir.path().join(format!("in/{k}.dcm")), file).expect("a file");
    }
    for name in ["l.txt", "l.lst"] {
        std::fs::write(dir.path().join(name), "in/2.dcm\r\nin/1.dcm\n").expect("a file");
    }
    std::fs::write(dir.path().join("older"), "2.dcm elsewhere/1.dcm\n").expect("a file");
    dir
}

#[test]
fn a_list_of_any_name_is_read() {
    let dir = four();
    let own = std::path::absolute(dir.path().join("in")).expect("a path");
    // (dcm2niix's own way takes the names as the process sees them: whole ones)
    std::fs::write(
        dir.path().join("l.txt"),
        format!("{0}/2.dcm\n{0}/1.dcm\n", own.display()),
    )
    .expect("a file");
    let whole = convert(dir.path(), Fix, "--dcm2niix-dicom-flist l.txt in/1.dcm");
    assert_eq!((whole.0, &whole.1[..], whole.2), (0, &[11, 12][..], 1));
    let other = convert(dir.path(), Fix, "--dcm2niix-dicom-flist l.lst in/1.dcm");
    assert_eq!((other.0, &other.1[..], other.2), (0, &[11, 12][..], 1));
    assert_eq!(other.3, ["FS-2114"]);
    let theirs = convert(
        dir.path(),
        Reproduce,
        "--dcm2niix-dicom-flist l.lst in/1.dcm",
    );
    assert_eq!((theirs.0, theirs.1.len()), (1, 0));
    // what is no list says so
    let file = convert(dir.path(), Fix, "--dcm2niix-dicom-flist in/2.dcm in/1.dcm");
    assert_eq!(file.0, 1);
    assert!(
        file.4
            .contains("ERROR: in/2.dcm is a DICOM file, not a list of them")
    );
    std::fs::write(dir.path().join("l.lst"), "").expect("a file");
    let none = convert(dir.path(), Fix, "--dcm2niix-dicom-flist l.lst in/1.dcm");
    assert_eq!(none.0, 1);
    assert!(none.4.contains("ERROR: no files found in l.lst"));
}

#[test]
fn the_older_loaders_list_is_followed() {
    let dir = four();
    // the file asked for is one of them, whatever the list says
    let ours = convert(dir.path(), Fix, "--sdcmlist older in/3.dcm");
    assert_eq!((ours.0, &ours.1[..], ours.2), (0, &[11, 12, 13][..], 1));
    assert_eq!(ours.3, ["FS-2113"]);
    let theirs = convert(dir.path(), Reproduce, "--sdcmlist older in/3.dcm");
    assert_eq!((theirs.0, &theirs.1[..]), (0, &[10, 11, 12, 13][..]));
}

#[test]
fn files_without_a_number_follow_their_times() {
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::create_dir(dir.path().join("in")).expect("a folder");
    // two volumes of two slices; the later one's files come first by name
    for (name, z, value, time) in [
        ("a", 0, 20, "101020"),
        ("b", 3, 21, "101021"),
        ("c", 0, 10, "101011"),
        ("d", 3, 11, "101012"),
    ] {
        let file = slice(z, value, time, None);
        std::fs::write(dir.path().join("in").join(name), file).expect("a file");
    }
    let ours = convert(dir.path(), Fix, "--no-dcm2niix in/a");
    assert_eq!((ours.0, &ours.1[..], ours.2), (0, &[10, 11, 20, 21][..], 2));
    assert!(ours.3.contains(&"FS-2125".to_owned()));
    let theirs = convert(dir.path(), Reproduce, "--no-dcm2niix in/a");
    assert_eq!(
        (theirs.0, &theirs.1[..], theirs.2),
        (0, &[20, 21, 10, 11][..], 2)
    );
}
