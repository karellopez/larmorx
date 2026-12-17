// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! FS-1485 (track E's relay 33, rule A; the replica's relay 71 of track A): `mghRead` asked for
//! one frame, or for the first frames, of a volume of more frames. FreeSurfer reads TR, the flip
//! angle, TE, TI, the field of view and the tags from the bytes of the frames it did not read; by
//! default the port passes over those frames first, so they are the file's own; `reproduce`
//! reads on from the voxels' end as FreeSurfer does. A notice in both modes when frames were
//! left; none for the last frame, all frames, or a count of every frame. Plain and compressed
//! files. Against FreeSurfer's own `mghRead`: `validation/probes/fs-io/mgh_frame_tail_cases.py`.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1485, UpstreamDefects};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_io::mriio;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;

/// Each voxel's value (frame `f`, voxel `i`): exact in a float.
fn vox(f: usize, i: usize) -> f32 {
    100.0 * (f as f32 + 1.0) + i as f32
}

/// A float volume of 2 x 1 x 1 voxels and `nf` frames, big-endian: the header (no RAS fields),
/// the voxels, TR 2000, flip angle 0.5, TE 30, TI 900, field of view 256, then a command-line tag
/// ("hello").
fn file(nf: usize) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1i32, 2, 1, 1, nf as i32, 3, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&0i16.to_be_bytes());
    b.resize(b.len() + 254, 0);
    for f in 0..nf {
        for i in 0..2 {
            b.extend_from_slice(&vox(f, i).to_be_bytes());
        }
    }
    for v in [2000.0f32, 0.5, 30.0, 900.0, 256.0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&3i32.to_be_bytes());
    b.extend_from_slice(&5i64.to_be_bytes());
    b.extend_from_slice(b"hello");
    b
}

fn gz(raw: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(raw).unwrap();
    e.finish().unwrap()
}

struct Read {
    m: Option<Mri>,
    ids: Vec<&'static str>,
    text: String,
}

fn read(mode: UpstreamDefects, d: &Path, name: &str, frame: i32) -> Read {
    let mut g = Globals::new(mode);
    let env = Environment::default();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let r = mriio::mgh_read(&mut g, &mut out, &mut err, &env, Some(d), name, true, frame);
    out.extend_from_slice(&err);
    Read {
        m: r.expect("no fatal error"),
        ids: g.notices.as_slice().iter().map(|n| n.defect.id).collect(),
        text: String::from_utf8_lossy(&out).into_owned(),
    }
}

/// The voxels of every frame read, in order.
fn voxels(m: &Mri) -> Vec<f32> {
    let mut g = Globals::new(UpstreamDefects::Fix);
    let mut err = Vec::new();
    let mut v = Vec::new();
    for f in 0..m.nframes {
        for i in 0..2 {
            v.push(mri_get_vox_val(&mut g, &mut err, m, i, 0, 0, f, 0).unwrap());
        }
    }
    v
}

#[test]
fn the_frames_not_read_are_passed_over_by_default() {
    let d = tempfile::Builder::new()
        .prefix("fs mgh frames ~")
        .tempdir()
        .unwrap();
    let raw = file(3);
    std::fs::write(d.path().join("v.mgh"), &raw).unwrap();
    std::fs::write(d.path().join("v.mgz"), gz(&raw)).unwrap();
    for name in ["v.mgh", "v.mgz"] {
        // (frame, the frames read, whether frames are left after them)
        for (frame, first, count, left) in [
            (0, 0, 1, true),
            (1, 1, 1, true),
            (2, 2, 1, false),
            (-2, 0, 2, true),
            (-3, 0, 3, false),
            (-1, 0, 3, false),
        ] {
            let want: Vec<f32> = (first..first + count)
                .flat_map(|f| [vox(f, 0), vox(f, 1)])
                .collect();
            let fix = read(UpstreamDefects::Fix, d.path(), name, frame);
            let m = fix.m.as_ref().expect("a volume");
            assert_eq!(voxels(m), want, "{name} {frame}");
            // the file's own parameters and tag
            assert_eq!(
                (m.tr, m.flip_angle, m.te, m.ti),
                (2000.0, 0.5, 30.0, 900.0),
                "{name} {frame}"
            );
            assert_eq!(m.cmdlines, vec![b"hello".to_vec()], "{name} {frame}");
            let rep = read(UpstreamDefects::Reproduce, d.path(), name, frame);
            let r = rep.m.as_ref().expect("a volume");
            assert_eq!(voxels(r), want, "{name} {frame}");
            if left {
                assert_eq!(
                    fix.ids,
                    vec![FS_1485.id],
                    "{name} {frame}: {:?} {}",
                    fix.ids,
                    fix.text
                );
                // (the tags read from the voxels' bytes may bring other notices: FS-178)
                assert_eq!(
                    rep.ids.first(),
                    Some(&FS_1485.id),
                    "{name} {frame}: {:?} {}",
                    rep.ids,
                    rep.text
                );
                // FreeSurfer's: TR and the flip angle are the next frame's two voxels
                let next = first + count;
                assert_eq!(
                    (r.tr, r.flip_angle),
                    (vox(next, 0), f64::from(vox(next, 1))),
                    "{name} {frame}"
                );
                assert!(r.cmdlines.is_empty(), "{name} {frame}");
            } else {
                assert!(fix.ids.is_empty() && rep.ids.is_empty(), "{name} {frame}");
                assert_eq!((r.tr, r.te, r.cmdlines.len()), (2000.0, 30.0, 1));
            }
        }
    }
}
