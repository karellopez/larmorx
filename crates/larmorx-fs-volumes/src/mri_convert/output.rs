// SPDX-License-Identifier: Apache-2.0
//! What is written (`specs/mri_convert.md` §4.8).

use std::io::{BufWriter, Write};

use larmorx_core::defects::{FS_1049, FS_1051};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::sse::widen;
use larmorx_fs_core::{Process, Stop};

use super::options::{Ascii, Options};
use super::{Formats, PROGRAM, failed, say, say_all, tables};
use crate::formats::AnyFormat;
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
        if p.write_named(m, name)? != 0 {
            say_all(p, &[b"ERROR: failure writing ", name]);
            return Err(Stop::Exit(1));
        }
        return Ok(());
    };
    if p.write_volume(m, name, kind)? != 0 {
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
        if p.write_named(&mut frame, &one)? != 0 {
            say_all(p, &[b"ERROR: failure writing ", &one]);
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}

/// The voxels as text.
fn ascii(p: &mut Process, m: &Mri, name: &[u8], form: Ascii) -> Result<(), Stop> {
    let g = &m.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let n = m.nframes.max(0) as usize;
    let Ok(file) = std::fs::File::create(larmorx_fs_core::files::path_of(name)) else {
        p.note(&FS_1049, "an error");
        let head = format!("{PROGRAM}: ");
        let end = b" cannot be created (FreeSurfer crashes here)";
        return Err(failed(p, &[head.as_bytes(), name, end]));
    };
    let mut file = BufWriter::with_capacity(1 << 16, file);
    let mut frames = Vec::with_capacity(n);
    for f in 0..n {
        frames.push(Reading::of(p, m, f as i32)?);
    }
    let mut text = Vec::new();
    let mut row = vec![0f32; w];
    // (what cannot be written is lost, as with C's `fprintf`)
    if form == Ascii::Frames {
        let mut rows = vec![0f32; w * n];
        for r in 0..h * d {
            for (rows, from) in rows.chunks_mut(w.max(1)).zip(&frames) {
                from.read(r * w, rows);
            }
            text.clear();
            for x in 0..w {
                for f in 0..n {
                    number(&mut text, rows[f * w + x]);
                    text.push(if f + 1 == n { b'\n' } else { b' ' });
                }
            }
            let _ = file.write_all(&text);
        }
        return Ok(());
    }
    for (f, from) in frames.iter().enumerate() {
        for r in 0..h * d {
            from.read(r * w, &mut row);
            text.clear();
            for (x, v) in row.iter().enumerate() {
                if form == Ascii::Places {
                    let place = format!("{x:3} {:3} {:3} {f:3} ", r % h, r / h);
                    text.extend_from_slice(place.as_bytes());
                }
                number(&mut text, *v);
                text.push(b'\n');
            }
            let _ = file.write_all(&text);
        }
    }
    Ok(())
}

/// `%lf`: whole numbers, most voxels, without the long way.
fn number(text: &mut Vec<u8>, v: f32) {
    if v.abs() >= 1e9 || v != v.trunc() || v == 0.0 && v.is_sign_negative() || v.is_nan() {
        return text.extend(doubles("%f", &[widen(v)]));
    }
    let mut n = v.abs() as u32;
    let mut digits = *b"0000000000.000000";
    let mut at = 10;
    loop {
        at -= 1;
        digits[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if v < 0.0 {
        text.push(b'-');
    }
    text.extend_from_slice(&digits[at..]);
}
