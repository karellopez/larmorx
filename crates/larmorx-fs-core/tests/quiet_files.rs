// SPDX-License-Identifier: Apache-2.0
//! Ordinary volumes read and written by default give no notice at all: a notice says that a correction
//! changed something for this file (`.mgz`, `.mgh`, `.nii` and `.nii.gz`, whole, their header, their
//! header alone), with and without scan parameters, command lines and frames.

use larmorx_core::defects::UpstreamDefects::{Fix, Reproduce};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Environment, Process};

fn quiet(p: &mut Process, what: &str) {
    let notes: Vec<String> = p
        .take_notices()
        .as_slice()
        .iter()
        .map(|n| n.line())
        .collect();
    assert!(notes.is_empty(), "{what}: {notes:?}");
}

fn volume(p: &mut Process, kind: i32, extent: [i32; 3], frames: i32, tags: bool) -> Mri {
    let [w, h, d] = extent;
    let mut m = p
        .mri_alloc_sequence(w, h, d, kind, frames)
        .expect("a volume");
    let v = m.voxels.as_mut().expect("voxels");
    for (i, b) in v.iter_mut().enumerate() {
        // small numbers of every type (a float's exponent stays small)
        *b = if i % 4 == 0 { (i / 7 % 100) as u8 } else { 0 };
    }
    m.geom.ras_good_flag = 1;
    m.geom.xsize = 0.8;
    m.geom.c = [1.0, -2.0, 3.5];
    if tags {
        m.tr = 2000.0;
        m.te = 30.0;
        m.flip_angle = 0.17;
        m.cmdlines.push(b"mri_convert a.nii b.mgz ".to_vec());
    }
    p.reinit_cache(&mut m.geom).expect("the matrices");
    m
}

#[test]
fn ordinary_volumes_give_no_notice() {
    let dir = std::env::temp_dir().join(format!("larmorx-quiet-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    for mode in [Fix, Reproduce] {
        for (kind, extent, frames, tags) in [
            // a voxel count that is a multiple of FreeSurfer's 1,024-byte pieces, and ones that are not
            (types::UCHAR, [16, 16, 16], 1, true),
            (types::UCHAR, [7, 5, 3], 1, false),
            (types::SHORT, [16, 16, 8], 2, true),
            (types::FLOAT, [9, 8, 7], 3, true),
            (types::INT, [8, 8, 16], 1, false),
        ] {
            for ext in ["mgz", "mgh", "nii", "nii.gz"] {
                let mut p = Process::silent(Environment::new(), mode);
                let mut m = volume(&mut p, kind, extent, frames, tags);
                let name = dir.join(format!("a.{ext}")).to_string_lossy().into_owned();
                let what = format!("{mode:?} {ext} {kind} {extent:?}");
                let n = name.as_bytes();
                assert_eq!(p.mri_write(&mut m, n, -1), Ok(0), "{what}");
                quiet(&mut p, &format!("{what} written"));
                let got = p.mri_read(n, ftype::UNKNOWN, true).expect("no end");
                let got = got.expect("the volume");
                quiet(&mut p, &format!("{what} read"));
                assert!(got.voxels == m.voxels, "{what}: the voxels");
                let head = p.mri_read_header(n, ftype::UNKNOWN).expect("no end");
                let head = head.expect("the header");
                quiet(&mut p, &format!("{what}'s header read"));
                assert_eq!((head.tr, head.te), (got.tr, got.te), "{what}");
                let alone = p.mri_read_header_alone(n, ftype::UNKNOWN).expect("no end");
                let alone = alone.expect("the header");
                quiet(&mut p, &format!("{what}'s header alone read"));
                assert_eq!(alone.geom, head.geom, "{what}");
                assert_eq!(
                    (alone.kind, alone.nframes, alone.dof),
                    (head.kind, head.nframes, head.dof),
                    "{what}"
                );
                if ext.starts_with("mg") && tags {
                    assert_eq!((head.tr, head.cmdlines.len()), (2000.0, 1), "{what}");
                    assert_eq!((alone.tr, alone.cmdlines.len()), (0.0, 0), "{what}");
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A compressed volume of more than a megabyte: the same file for every thread count, FreeSurfer's own
/// compressed bytes with `reproduce`, the same volume from each.
#[test]
fn a_large_compressed_volume_holds_the_same_volume() {
    let dir = std::env::temp_dir().join(format!("larmorx-large-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    for ext in ["mgz", "nii.gz"] {
        let name = dir.join(format!("a.{ext}")).to_string_lossy().into_owned();
        let n = name.as_bytes();
        let mut files = Vec::new();
        for (mode, threads) in [(Fix, 1), (Fix, 4), (Reproduce, 4)] {
            let mut p = Process::silent(Environment::new(), mode);
            p.set_io_threads(threads);
            let mut m = volume(&mut p, types::SHORT, [96, 80, 90], 1, true);
            assert_eq!(p.mri_write(&mut m, n, -1), Ok(0), "{ext}");
            let got = p.mri_read(n, ftype::UNKNOWN, true).expect("no end");
            assert!(
                got.expect("the volume").voxels == m.voxels,
                "{ext} {mode:?}"
            );
            quiet(&mut p, ext);
            files.push(std::fs::read(&name).expect("the file"));
        }
        assert!(files[0] == files[1], "{ext}: the threads");
        assert!(files[0] != files[2], "{ext}: zlib's own bytes");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
