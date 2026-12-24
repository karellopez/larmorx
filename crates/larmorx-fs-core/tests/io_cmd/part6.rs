// SPDX-License-Identifier: Apache-2.0
//! Part 6's commands of the open fs.io probe (`mrh`, `mri`, `mrd`, `mgr`, `xfm`, `rrr`) and their
//! print forms (the probe's README, "Commands of part 6").

use larmorx_fs_core::io::fstags::StoredGeom;
use larmorx_fs_core::io::mgh::{MorphParts, stored_frame};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::volume::ltaread::RegisterRead;
use larmorx_fs_core::{Process, Stop};
use larmorx_io::xfm::{GeneralTransform, TransformData};

use super::part2::{frame_fields, putct, putmat};
use super::part4::make_case;
use super::part5::{FNV, fnv};
use super::{Line, hexbytes};

/// The bytes with the working folder (the fixture) printed as `<fx>`.
pub(super) fn maskfx(b: &[u8]) -> Vec<u8> {
    let Ok(d) = std::env::current_dir() else {
        return b.to_vec();
    };
    let d = d.to_string_lossy().into_owned().into_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(&d) {
            out.extend_from_slice(b"<fx>");
            i += d.len();
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

pub(super) fn putname(l: &mut Line, s: Option<&[u8]>) {
    match s {
        Some(s) => l.out(&hexbytes(&maskfx(s))),
        None => l.out("null"),
    }
}

pub(super) fn putxf(l: &mut Line, t: Option<&[f64; 16]>) {
    match t {
        None => l.out("null"),
        // in volume_io's memory order: column by column
        Some(t) => {
            for i in 0..16 {
                l.putbits(&t[i % 4 * 4 + i / 4].to_bits().to_le_bytes());
            }
        }
    }
}

pub(super) fn putf(l: &mut Line, v: f32) {
    l.putbits(&v.to_bits().to_le_bytes());
}

pub(super) fn putbytes(l: &mut Line, b: &[u8]) {
    if b.len() > 65536 {
        l.out(&format!("fnv{:016x}", fnv(b, FNV)));
    } else {
        l.out(&hexbytes(b));
    }
}

/// A morph's geometry without its four integers.
fn putmorph(l: &mut Line, g: &StoredGeom) {
    for v in [g.xsize, g.ysize, g.zsize] {
        putf(l, v);
    }
    for t in [g.x, g.y, g.z, g.c, g.s] {
        for v in t {
            putf(l, v);
        }
    }
    l.putfield(&g.name.0);
}

/// A volume printed (`putmri6`).
pub(super) fn putmri(l: &mut Line, m: Option<&Mri>) {
    let Some(m) = m else {
        l.out("null");
        return;
    };
    let g = &m.geom;
    for v in [
        g.width, g.height, g.depth, m.nframes, m.kind, m.imnr0, m.imnr1,
    ] {
        l.puti(i64::from(v));
    }
    for v in [g.xsize, g.ysize, g.zsize] {
        putf(l, v);
    }
    for t in [g.x, g.y, g.z, g.c] {
        for v in t {
            putf(l, v);
        }
    }
    l.puti(i64::from(g.ras_good_flag));
    for v in [
        m.xstart, m.xend, m.ystart, m.yend, m.zstart, m.zend, m.fov, m.thick, m.ps, m.tr, m.te,
        m.ti,
    ] {
        putf(l, v);
    }
    l.putbits(&m.flip_angle.to_bits().to_le_bytes());
    putf(l, m.field_strength);
    for v in [m.dof, m.version, m.intent, m.cmdlines.len() as i32] {
        l.puti(i64::from(v));
    }
    for c in &m.cmdlines {
        putname(l, Some(c));
    }
    putname(l, Some(&m.transform_fname));
    l.puti(i64::from(m.free_transform));
    putxf(l, m.transform.as_ref().map(|t| t.effective()));
    putxf(l, m.transform.as_ref().map(|t| t.effective_inverse()));
    putname(l, m.pedir.as_deref());
    putmat(l, m.auto_align.as_ref());
    putmat(l, m.orig_ras2vox.as_ref());
    l.puti(i64::from(m.warp_field_format));
    l.puti(i64::from(m.gcamorph_spacing));
    l.putbits(&m.gcamorph_exp_k.to_bits().to_le_bytes());
    let none = MorphParts::default();
    let parts = m.morph.as_deref().unwrap_or(&none);
    putmorph(l, &parts.image);
    putmorph(l, &parts.atlas);
    putmat(l, parts.affine.as_ref());
    match &parts.labels {
        None => l.out("null"),
        Some(v) => {
            let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            putbytes(l, &b);
        }
    }
    match &m.frames {
        None => l.out("null"),
        Some(f) => {
            for x in f {
                for t in frame_fields(&stored_frame(x)) {
                    l.out(&t);
                }
            }
        }
    }
    putct(l, m.ct.as_ref());
    putname(l, Some(&g.fname));
    match &g.i_to_r {
        None => l.out("null"),
        Some(c) => {
            for v in c {
                putf(l, *v);
            }
        }
    }
    putmat(l, g.r_to_i.as_ref());
    match &m.voxels {
        None => l.out("novox"),
        Some(v) => putbytes(l, v),
    }
}

/// A general transform printed (`putgt`).
fn putgt(l: &mut Line, g: &GeneralTransform, depth: i32) {
    let kind = g.transform_type() as i64;
    l.puti(kind);
    l.puti(i64::from(g.inverse_flag));
    match &g.data {
        TransformData::Linear { forward, inverse } => {
            for t in [forward, inverse] {
                for i in 0..16 {
                    l.putbits(&t[i % 4][i / 4].to_bits().to_le_bytes());
                }
            }
        }
        TransformData::Concatenated(parts) => {
            l.puti(parts.len() as i64);
            if depth < 2 {
                for p in parts.iter().take(8) {
                    putgt(l, p, depth + 1);
                }
            }
        }
        _ => {}
    }
}

fn read(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    let mut args = [0i64; 2];
    let n = if c == "mri" { 1 } else { 2 };
    for v in &mut args[..n] {
        *v = l.geti(p)?;
    }
    let s = l.getx(p)?;
    let f = l.tok(p)?;
    make_case(p, &f)?;
    p.errno = 0;
    let m = match c {
        "mgr" => p.mgh_read(&s, args[0] == 1, args[1] as i32)?,
        "mri" => {
            p.set_strip_pound(args[0] != 0);
            p.mri_read_info(&s)?
        }
        _ => {
            p.set_strip_pound(args[1] != 0);
            if c == "mrh" {
                p.mri_read_header(&s, args[0] as i32)?
            } else {
                p.mri_read(&s, args[0] as i32, true)?
            }
        }
    };
    putmri(l, m.as_ref());
    l.puti(i64::from(p.errno));
    Ok(())
}

fn xfm(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let s = l.getx(p)?;
    let f = l.tok(p)?;
    make_case(p, &f)?;
    p.errno = 0;
    let r = p.input_transform_file(&s);
    l.puti(i64::from(r.status.is_err()));
    match &r.transform {
        None => {
            l.puti(7);
            l.puti(0);
        }
        Some(g) => putgt(l, g, 0),
    }
    l.puti(i64::from(p.errno));
    Ok(())
}

fn rrr(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let s = l.getx(p)?;
    let f = l.tok(p)?;
    make_case(p, &f)?;
    p.errno = 0;
    let mut got = RegisterRead::default();
    let r = p.read_register(&s, &mut got)?;
    l.puti(i64::from(r));
    putname(l, got.subject.as_deref());
    for v in [got.inplane, got.betplane, got.intensity] {
        putf(l, v.unwrap_or(-7.0));
    }
    let matrix: Option<&Matrix> = got.matrix.as_ref();
    putmat(l, matrix);
    l.puti(i64::from(got.method.unwrap_or(-7)));
    l.puti(i64::from(p.errno));
    Ok(())
}

pub(super) fn call6(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    Some(match c {
        "mrh" | "mri" | "mrd" | "mgr" => read(p, l, c),
        "xfm" => xfm(p, l),
        "rrr" => rrr(p, l),
        _ => return None,
    })
}

/// Whether a command's streams print the fixture's folder as `<fx>`.
pub(super) fn masked(c: &str) -> bool {
    matches!(
        c,
        "mrh"
            | "mri"
            | "mrd"
            | "mgr"
            | "xfm"
            | "rrr"
            | "bd3"
            | "brc"
            | "bacq"
            | "bkr"
            | "brv"
            | "ctd"
            | "cts"
            | "mwx"
            | "rwr"
            | "mrr"
            | "mrx"
            | "rrx"
            | "rwx"
            | "rrm"
            | "lrd"
            | "lwr"
            | "lal"
            | "lcp"
            | "crd"
            | "cwr"
            | "atr"
    )
}
