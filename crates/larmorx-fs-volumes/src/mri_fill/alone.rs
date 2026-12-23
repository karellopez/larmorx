// SPDX-License-Identifier: Apache-2.0
//! The options of `mri_fill` that are programs of their own, and what is written beside the fill.

use larmorx_core::defects::{FS_1298, FS_1302};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::options::{Edits, Options, Seed};
use super::{CRASHED, PROGRAM, fills, inside, written};
use crate::input::Reader;
use crate::text::doubles;

/// The first number of an old 3-D morph's file.
const OLD_MORPH: [u8; 4] = [0xab, 0xcd, 0xef, 0x42];

/// FS-1298: a step that gives no volume.
pub(super) fn no_volume(p: &mut Process, step: &str) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_1298, "FreeSurfer's crash");
        return CRASHED;
    }
    p.note(&FS_1298, "an error");
    let text = format!("{PROGRAM}: {step} gave no volume (FreeSurfer crashes here)\n");
    p.put_err(text.as_bytes());
    Stop::Exit(1)
}

/// `-pointset`: lines between the points of files set to 0 in a volume. The program ends with it.
pub(super) fn points(p: &mut Process, words: &[Vec<u8>]) -> Result<Stop, Stop> {
    let [input, output, files @ ..] = words else {
        p.put_out(b"-pointset invol outvol ps1 <ps2 ...>\n");
        return Ok(Stop::Exit(1));
    };
    p.put_out(&[b"Reading input ", &input[..], b"\n"].concat());
    let read = Reader::default().read_named(p, input)?;
    let mut m = read.ok_or(Stop::Exit(1))?;
    for file in files {
        p.put_out(&[b"Reading control point file ", &file[..], b"\n"].concat());
        let points = p.mri_read_control_points(file)?.ok_or(Stop::Exit(1))?;
        p.mri_fill_points(&mut m, 0, &points.points, points.use_real_ras)?;
    }
    p.put_out(&[b"Writing output ", &output[..], b"\n"].concat());
    let status = p.mri_write(&mut m, output, -1)?;
    Ok(Stop::Exit(status & 0xff))
}

/// `-fillonly`: one side's fill of the volume.
pub(super) fn fill_only(p: &mut Process, o: &Options, m: &Mri, output: &[u8]) -> Result<i32, Stop> {
    let (side, seed) = match o.seeds {
        [Seed::Voxel(at), _] => (0, at),
        [_, Seed::Voxel(at)] => (1, at),
        _ => (1, [0; 3]),
    };
    if !inside(m, seed) || m.geom.depth < 2 {
        if p.mode().reproduce() {
            p.note(&FS_1302, "FreeSurfer's crash");
            return Err(CRASHED);
        }
        p.note(&FS_1302, "an error");
        let [x, y, z] = seed;
        let text = format!("{PROGRAM}: the seed ({x}, {y}, {z}) lies outside the volume\n");
        p.put_err(text.as_bytes());
        return Err(Stop::Exit(1));
    }
    let mut filled = fills::fill_side(p, o, m, seed, o.values[side], false)?;
    let status = p.mri_write(&mut filled, output, -1)?;
    Ok(written(p, status))
}

/// `-auto-man`: the edits made again on the fill, and their list written.
pub(super) fn edit(
    p: &mut Process,
    edits: &Edits,
    apply: bool,
    filled: &mut Mri,
) -> Result<(), Stop> {
    p.put_out(format!("DoAutoMan {}\n", i32::from(apply)).as_bytes());
    if apply && !edits.list.is_empty() {
        p.put_out(b"Applying edits to the output\n");
        let mut n = 0;
        let made = p.mri_apply_diff_vect(filled, None, &edits.list, &mut n, Dst::Src)?;
        match made {
            VolOut::New(m) => *filled = m,
            VolOut::Nothing => return Err(no_volume(p, "-auto-man")),
            _ => {}
        }
        p.put_out(format!("Applied {n} edits\n").as_bytes());
    } else {
        p.put_out(b"No edits to apply\n");
    }
    if !apply || edits.name == b"nofile" {
        return Ok(());
    }
    p.put_out(&[b"Writing edits to ", &edits.name[..], b"\n"].concat());
    let mut text = Vec::new();
    for [c, r, s, a, b] in &edits.list {
        let place = format!("{:3} {:3} {:3} %g %g\n", *c as i32, *r as i32, *s as i32);
        text.extend(doubles(&place, &[*a, *b]));
    }
    if std::fs::write(path_of(&edits.name), text).is_err() {
        p.put_out(&[b"ERROR: opening ", &edits.name[..], b"\n"].concat());
        return Err(Stop::Exit(1));
    }
    Ok(())
}

/// `-atlas`: what FreeSurfer checks before it fills the ventricles, which larmorx does not.
pub(super) fn ventricles(p: &mut Process, names: &[Option<Vec<u8>>; 2]) -> Stop {
    let mut folder = Vec::new();
    for name in ["FREESURFER_HOME", "SUBJECTS_DIR"] {
        match p.env.get(name) {
            Some(value) => folder = value.to_vec(),
            None => {
                let what = format!("could not read {name} from environment");
                return super::failed(p, codes::BAD_PARM, what.as_bytes());
            }
        }
    }
    let [atlas, subject] = names;
    let shown = |n: &Option<Vec<u8>>| n.clone().unwrap_or(b"(null)".to_vec());
    let file = [
        &folder[..],
        b"/",
        &shown(subject),
        b"/mri/transforms/",
        &shown(atlas),
        b".m3d",
    ]
    .concat();
    match std::fs::read(path_of(&file)) {
        Err(e) => {
            p.errno = errno_of(&e);
            let text = [b"MRI3DreadSmall: could not open file ", &file[..]].concat();
            p.error_printf(codes::NO_FILE, &text);
        }
        Ok(b) if !b.starts_with(&OLD_MORPH) => {
            let text = [
                b"file ",
                &file[..],
                b" not an old 3d morph file.\nTry a new 3d morph read routine.\n",
            ]
            .concat();
            p.error_printf(codes::NO_FILE, &text);
        }
        Ok(_) => {
            p.put_err(b"larmorx does not fill ventricles from an atlas (mri_fill -atlas) yet\n");
            return Stop::Exit(1);
        }
    }
    let what = [b"could not open transform file ", &file[..], b"\n"].concat();
    super::failed(p, codes::NO_FILE, &what)
}
