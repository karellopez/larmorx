// SPDX-License-Identifier: Apache-2.0
//! What is written (`specs/mri_convert.md` §4.8).

use larmorx_core::defects::{FS_1049, FS_1051};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::sse::widen;
use larmorx_fs_core::{Process, Stop};

use super::options::{Ascii, Options};
use super::{Formats, PROGRAM, failed, say, say_all, tables};
use crate::text::doubles;
use crate::voxels::{self, Reading};

pub(super) fn write(
    p: &mut Process,
    o: &Options,
    f: &Formats,
    m: &mut Mri,
    original: Option<Matrix>,
) -> Result<i32, Stop> {
    let name = &o.output;
    if o.out_table {
        let like = o.like.as_deref().unwrap_or_default();
        say_all(
            p,
            &[
                b"Writing as Stats-Table to ",
                name,
                b" using template ",
                like,
            ],
        );
        tables::write(p, m, name, like)?;
        say(p, "done");
        return Ok(0);
    }
    if let Some(form) = o.ascii {
        say_all(p, &[b"Writing as ASCII to ", name]);
        ascii(p, m, name, form)?;
        say(p, "done");
        return Ok(0);
    }
    if !o.no_write {
        if let Some(matrix) = &original {
            say(p, "orig ras2vox:");
            p.matrix_print(Some(false), Some(matrix), 5);
        }
        m.orig_ras2vox = original;
        if o.split {
            split(p, m, name)?;
        } else {
            say_all(p, &[b"writing to ", name, b"..."]);
            whole(p, m, name, f)?;
        }
    }
    if let Some(name) = &o.first_dicom {
        let _ = name;
        say(p, "ERROR: there is no first dicom file");
        return Err(Stop::Exit(1));
    }
    Ok(0)
}

fn whole(p: &mut Process, m: &mut Mri, name: &[u8], f: &Formats) -> Result<(), Stop> {
    let Some(kind) = f.forced else {
        if p.mri_write(m, name, -1)? != 0 {
            say_all(p, &[b"ERROR: failure writing ", name]);
            return Err(Stop::Exit(1));
        }
        return Ok(());
    };
    if p.mri_write_type(m, name, kind, -1)? != 0 {
        let end = format!(" as volume type {kind}");
        say_all(p, &[b"ERROR: failure writing ", name, end.as_bytes()]);
        return Err(Stop::Exit(1));
    }
    Ok(())
}

/// `--split`: a file a frame.
fn split(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<(), Stop> {
    let stem = p.id_stem_from_name(name).unwrap_or(b"(null)".to_vec());
    let end = p.id_extension_from_name(name).unwrap_or(b"(null)".to_vec());
    say_all(p, &[b"Splitting frames, stem = ", &stem, b", ext = ", &end]);
    for f in 0..m.nframes {
        let number = format!("{f:04}.");
        let one = [&stem, number.as_bytes(), &end].concat();
        if one.len() >= 1024 {
            p.note(&FS_1051, "the whole name");
        }
        say_all(p, &[format!("{f:2} ").as_bytes(), &one]);
        let mut frame = voxels::like(p, m, m.kind, 1)?;
        let from = Reading::of(p, m, f)?;
        voxels::change(p, &mut frame, 0, 1, |k, values| from.read(k, values))?;
        if p.mri_write(&mut frame, &one, -1)? != 0 {
            say_all(p, &[b"ERROR: failure writing ", &one]);
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}

/// The voxels as text.
fn ascii(p: &mut Process, m: &Mri, name: &[u8], form: Ascii) -> Result<(), Stop> {
    let mut text = Vec::new();
    let g = &m.geom;
    let (w, h, d, n) = (g.width, g.height, g.depth, m.nframes);
    if form == Ascii::Frames {
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    for f in 0..n {
                        let v = p.mri_get_vox_val(m, x, y, z, f, 0)?;
                        text.extend(doubles("%f", &[widen(v)]));
                        text.push(if f + 1 == n { b'\n' } else { b' ' });
                    }
                }
            }
        }
    } else {
        for f in 0..n {
            for z in 0..d {
                for y in 0..h {
                    for x in 0..w {
                        let v = p.mri_get_vox_val(m, x, y, z, f, 0)?;
                        if form == Ascii::Places {
                            text.extend(format!("{x:3} {y:3} {z:3} {f:3} ").bytes());
                        }
                        text.extend(doubles("%f\n", &[widen(v)]));
                    }
                }
            }
        }
    }
    if std::fs::write(larmorx_fs_core::files::path_of(name), text).is_err() {
        p.note(&FS_1049, "an error");
        let head = format!("{PROGRAM}: ");
        let end = b" cannot be created (FreeSurfer crashes here)";
        return Err(failed(p, &[head.as_bytes(), name, end]));
    }
    Ok(())
}
