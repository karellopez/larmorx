// SPDX-License-Identifier: Apache-2.0
//! `mri_info --otags`: the tags of a volume saved and printed (`specs/mri_info.md` §3.3).

use larmorx_core::defects::FS_1151;
use larmorx_fs_core::io::mgh::stored_frame;
use larmorx_fs_core::io::tags::tag;
use larmorx_fs_core::io::{FsTags, ZnzFile};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::mri::geom::DIAG_INFO;
use larmorx_fs_core::mri::volume::Frame;
use larmorx_fs_core::{Process, Stop};

use super::answers::stored;
use super::{Answers, could_not_open, needs_argument};
use crate::text::{doubles, floats};

/// The tag report; `file` is the name after `--otags`.
pub(super) fn report(
    p: &mut Process,
    m: &Mri,
    file: Option<&[u8]>,
    to: &mut Answers,
) -> Result<(), Stop> {
    let Some(file) = file else {
        return Err(needs_argument(p, "--otags"));
    };
    let compressed = file.last() == Some(&b'z');
    let mut text = format!("\n{}\nsave TAG data as ", "=".repeat(62)).into_bytes();
    text.extend_from_slice(file);
    text.extend(format!("\nuse_compression = {}\n", i32::from(compressed)).bytes());
    p.put_out(&text);
    save(p, m, file, compressed)?;
    let named = |tag: &str| format!("TAG <TAG_{tag}>:");
    if m.warp_field_format != -1 {
        let none = Default::default();
        let parts = m.morph.as_deref().unwrap_or(&none);
        p.put_out(format!("{}\n", named("GCAMORPH_GEOM")).as_bytes());
        for (which, g) in [("source", &parts.image), ("target", &parts.atlas)] {
            let state = if g.valid == 1 { "valid" } else { "invalid" };
            p.put_out(format!("{which} volume geometry ({state}):\n").as_bytes());
            p.vg_print(&g.to_vol_geom(), true);
        }
        let mut text = format!(
            "{}\n  warpFieldFormat: {}\n  gcamorphSpacing: {}\n",
            named("GCAMORPH_META"),
            m.warp_field_format,
            m.gcamorph_spacing
        )
        .into_bytes();
        text.extend(doubles("  gcamorphExp_k:   %.6f\n", &[m.gcamorph_exp_k]));
        text.extend(format!("{}\n", named("GCAMORPH_AFFINE")).bytes());
        p.put_out(&text);
        matrix(p, to, parts.affine.as_ref(), "gcamorphAffine");
        let labels = if parts.labels.is_some() {
            "gcamorphLabel"
        } else {
            "No gcamorphLabel"
        };
        let text = format!("{}\n  {labels} info present\n", named("GCAMORPH_LABELS"));
        p.put_out(text.as_bytes());
        return Ok(());
    }
    let mut text = [
        named("MGH_XFORM").as_bytes(),
        b" ",
        &m.transform_fname,
        b"\n",
    ]
    .concat();
    text.extend(format!("{}\n", named("AUTO_ALIGN")).bytes());
    p.put_out(&text);
    matrix(p, to, m.auto_align.as_ref(), "auto align");
    if let Some(direction) = &m.pedir {
        p.put_out(&[named("PEDIR").as_bytes(), b" ", direction, b"\n"].concat());
    }
    p.put_out(format!("{}\n", named("ORIG_RAS2VOX")).as_bytes());
    matrix(p, to, m.orig_ras2vox.as_ref(), "orig ras2vox");
    let mut text = named("FIELDSTRENGTH").into_bytes();
    text.extend(floats(" %.6f\n", &[m.field_strength]));
    text.extend(format!("{}\n", named("CMDLINE")).bytes());
    for line in &m.cmdlines {
        text.extend([b"  ", &line[..], b"\n\n"].concat());
    }
    text.extend(format!("{}\n", named("MRI_FRAME")).bytes());
    for f in m.frames.iter().flatten() {
        text.extend(format!("  label: {}\n  name:  ", f.label).bytes());
        text.extend(f.name.iter().take_while(|&&b| b != 0));
        text.extend(floats("\n  thresh: %.6f\n", &[f.thresh]));
    }
    p.put_out(&text);
    Ok(())
}

/// A matrix with the answers, or the line for none on standard output.
fn matrix(
    p: &mut Process,
    to: &mut Answers,
    m: Option<&larmorx_fs_core::maths::matrix::Matrix>,
    what: &str,
) {
    match m {
        Some(_) => to.put(p, &stored(m, "")),
        None => p.put_out(format!("  No {what} matrix present\n").as_bytes()),
    }
}

/// `MRITAGwrite` in an `.mgz`'s form (`specs/freesurfer-io.md` §91), until the library has it with
/// its MGH writer.
fn write_tags(p: &mut Process, m: &Mri, file: &mut ZnzFile) -> Result<(), Stop> {
    let info = p.gdiag & DIAG_INFO != 0;
    let mut io = FsTags {
        fp: file,
        nifti: false,
    };
    if m.warp_field_format != -1 {
        let none = Default::default();
        let parts = m.morph.as_deref().unwrap_or(&none);
        for shearless in [true, false] {
            p.fst_write_gcamorph_geom(&mut io, &parts.image, &parts.atlas, shearless)?;
        }
        let (field, spacing) = (m.warp_field_format, m.gcamorph_spacing);
        if info {
            let mut line = format!(
                "[DEBUG] MRITAGwrite() TAG_GCAMORPH_META dlen = 12, warpFieldFormat = {field}, gcamorphSpacing = {spacing}, "
            )
            .into_bytes();
            line.extend(doubles("gcamorphExp_k = %.6f\n", &[m.gcamorph_exp_k]));
            p.put_out(&line);
        }
        p.fst_write_gcamorph_meta(&mut io, field, spacing, m.gcamorph_exp_k);
        if let Some(affine) = &parts.affine {
            if info {
                p.put_out(b"[DEBUG] MRITAGwrite() TAG_GCAMORPH_AFFINE\n");
                p.matrix_print(Some(false), Some(affine), 5);
            }
            p.fst_write_matrix(&mut io, affine, tag::GCAMORPH_AFFINE);
        }
        if let Some(labels) = &parts.labels {
            if info {
                p.put_out(b"[DEBUG] MRITAGwrite() TAG_GCAMORPH_LABELS\n");
            }
            let g = &m.geom;
            p.fst_write_gcamorph_labels(&mut io, g.width, g.height, g.depth, labels);
        }
        return Ok(());
    }
    let text = |p: &mut Process, io: &mut FsTags<'_>, tag: i32, s: &[u8]| {
        p.fst_write_tag(io, tag, s, s.len() as i64);
    };
    let ended = |s: &[u8]| [s, b"\0"].concat();
    if !m.transform_fname.is_empty() {
        text(p, &mut io, tag::MGH_XFORM, &ended(&m.transform_fname));
    }
    if let Some(a) = &m.auto_align {
        p.fst_write_matrix(&mut io, a, tag::AUTO_ALIGN);
    }
    match &m.pedir {
        Some(direction) => text(p, &mut io, tag::PEDIR, &ended(direction)),
        None => text(p, &mut io, tag::PEDIR, b"UNKNOWN"),
    }
    if let Some(a) = &m.orig_ras2vox {
        p.put_out(b"saving original ras2vox\n");
        p.fst_write_matrix(&mut io, a, tag::ORIG_RAS2VOX);
    }
    let strength = m.field_strength.to_le_bytes();
    text(p, &mut io, tag::FIELDSTRENGTH, &strength);
    let frames = m.frames.as_deref().unwrap_or_default();
    let counts = |f: &Frame| f.label != 0 || f.thresh.is_nan() || f.thresh.abs() >= f32::EPSILON;
    if m.nframes > 1 || frames.first().is_some_and(counts) {
        let frames: Vec<_> = frames.iter().map(stored_frame).collect();
        p.fst_write_mri_frames(&mut io, &frames);
    }
    if m.ct.is_some() {
        p.fst_write_old_colortable(&mut io, m.ct.as_ref());
    }
    for line in &m.cmdlines {
        text(p, &mut io, tag::CMDLINE, &ended(line));
    }
    Ok(())
}

/// The volume's tags written to a new file. One that cannot be made is an error (FS-1151:
/// FreeSurfer goes on, its writers saying what they say of a file that is not there).
fn save(p: &mut Process, m: &Mri, name: &[u8], compressed: bool) -> Result<(), Stop> {
    let mut file = match ZnzFile::open(name, b"w", compressed) {
        Ok(f) => f,
        Err(errno) => {
            p.errno = errno;
            if p.mode().fix() {
                p.note(&FS_1151, "an error");
                could_not_open(p, name);
                return Err(Stop::Exit(1));
            }
            p.note(&FS_1151, "the tags not saved");
            if m.warp_field_format == -1 {
                if m.orig_ras2vox.is_some() {
                    p.put_out(b"saving original ras2vox\n");
                }
                if m.ct.is_some() {
                    p.ctab_write_into_binary(m.ct.as_ref(), None);
                }
            }
            return Ok(());
        }
    };
    write_tags(p, m, &mut file)?;
    if let Err(errno) = file.close() {
        p.errno = errno;
    }
    Ok(())
}
