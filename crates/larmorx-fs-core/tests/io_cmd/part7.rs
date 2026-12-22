// SPDX-License-Identifier: Apache-2.0
//! Part 7's commands of the open fs.io probe (`bsp`, `bd3`, `brc`, `bacq`, `bvx`, `bkr`, `brv`) and
//! their print forms (the probe's README, "Commands of part 7").

use larmorx_fs_core::io::bruker::split_parameter;
use larmorx_fs_core::io::{AcqpTimes, BrukerTransform, D3proc};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::{Process, Stop};

use super::part4::make_case;
use super::part6::putmri;
use super::{Line, bad, hexbytes};

/// A string to its first zero byte.
fn cut(s: &[u8]) -> &[u8] {
    s.split(|&b| b == 0).next().unwrap_or(s)
}

/// A record with every field at its mark: integers -7, doubles -7.0.
fn marked() -> BrukerTransform {
    let mut t = BrukerTransform::default();
    t.transposition = -7;
    t.fov = [-7.0; 3];
    t.size = [-7; 3];
    t.ft_size = [-7; 3];
    t.vox_size = [-7.0; 3];
    t.offset = [-7.0; 3];
    (t.read_offset, t.phase1_offset, t.slice_offset) = (-7.0, -7.0, -7.0);
    t.grad_matrix = [-7.0; 9];
    t.kind = -7;
    t.dim = -7;
    t
}

fn putd(l: &mut Line, v: f64) {
    l.putbits(&v.to_bits().to_le_bytes());
}

fn putrecord(l: &mut Line, t: &BrukerTransform) {
    l.puti(i64::from(t.transposition));
    for v in t.fov {
        putd(l, v);
    }
    for v in t.size.into_iter().chain(t.ft_size) {
        l.puti(i64::from(v));
    }
    let offsets = [t.read_offset, t.phase1_offset, t.slice_offset];
    for v in t
        .vox_size
        .into_iter()
        .chain(t.offset)
        .chain(offsets)
        .chain(t.grad_matrix)
    {
        putd(l, v);
    }
    l.puti(i64::from(t.kind));
    l.puti(i64::from(t.dim));
}

fn bsp(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut line = l.getx(p)?;
    let r = split_parameter(&mut line);
    l.puti(i64::from(r.is_some()));
    let (name, value) = r.unwrap_or_else(|| (b"?".to_vec(), b"?".to_vec()));
    for s in [&name, &value, &line] {
        l.out(&hexbytes(cut(s)));
    }
    Ok(())
}

fn readers(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    let s = l.getx(p)?;
    let f = l.tok(p)?;
    make_case(p, &f)?;
    p.errno = 0;
    let mut t = marked();
    match c {
        "bd3" => {
            let mut d = D3proc::new(-7, -7, -7, -7);
            let r = p.read_bruker_d3proc(&s, &mut d);
            for v in [r, d.width, d.height, d.depth, d.kind, -7] {
                l.puti(i64::from(v));
            }
        }
        "brc" => {
            let r = p.read_bruker_reco(&s, &mut t);
            l.puti(i64::from(r));
            putrecord(l, &t);
        }
        _ => {
            let mut a = AcqpTimes {
                tr: -7.0,
                te: -7.0,
                ti: -7.0,
                flip_angle: -7.0,
            };
            let r = p.read_bruker_acqp(&s, &mut a, &mut t);
            l.puti(i64::from(r));
            for v in [a.tr, a.te, a.ti, a.flip_angle] {
                putd(l, v);
            }
            putrecord(l, &t);
        }
    }
    l.puti(i64::from(p.errno));
    Ok(())
}

fn bvx(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut e = [0i32; 3];
    for v in &mut e {
        *v = l.geti(p)? as i32;
    }
    let tok = l.tok(p)?;
    let v: Vec<&str> = tok.split(',').collect();
    if v.len() != 20 {
        return Err(bad(p, "a reconstruction record needs 20 fields"));
    }
    let bits = |s: &str| f64::from_bits(u64::from_str_radix(s, 16).unwrap_or(0));
    let mut t = marked();
    t.transposition = v[0].parse().unwrap_or(0);
    t.dim = v[1].parse().unwrap_or(0);
    for k in 0..3 {
        t.vox_size[k] = bits(v[2 + k]);
        t.offset[k] = bits(v[5 + k]);
    }
    t.read_offset = bits(v[8]);
    t.phase1_offset = bits(v[9]);
    t.slice_offset = bits(v[10]);
    for k in 0..9 {
        t.grad_matrix[k] = bits(v[11 + k]);
    }
    let mut m = p.mri_alloc_header(e[0], e[1], e[2], types::UCHAR, 1)?;
    p.errno = 0;
    let r = p.bruker_vox_to_ras(&mut m, &t)?;
    l.puti(i64::from(r));
    let g = &m.geom;
    for x in
        g.c.into_iter()
            .chain(g.x)
            .chain(g.y)
            .chain(g.z)
            .chain([g.xsize, g.ysize, g.zsize])
    {
        l.putbits(&x.to_bits().to_le_bytes());
    }
    l.puti(i64::from(g.ras_good_flag));
    Ok(())
}

fn bkr(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let v = l.geti(p)?;
    let s = l.getx(p)?;
    let f = l.tok(p)?;
    make_case(p, &f)?;
    p.errno = 0;
    let m = p.bruker_read(&s, v != 0)?;
    putmri(l, m.as_ref());
    l.puti(i64::from(p.errno));
    Ok(())
}

fn brv(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut m = None;
    if !l.take("null") {
        let mut a = [0i32; 4];
        for v in &mut a {
            *v = l.geti(p)? as i32;
        }
        m = Some(p.mri_alloc_sequence(a[1], a[2], a[3], a[0], 1)?);
    }
    let s = l.getx(p)?;
    let f = l.tok(p)?;
    make_case(p, &f)?;
    p.errno = 0;
    let r = p.read_bruker_volume(&mut m, &s);
    l.puti(i64::from(r));
    if r == 1 {
        putmri(l, m.as_ref());
    } else {
        l.out("-");
    }
    l.puti(i64::from(p.errno));
    Ok(())
}

pub(super) fn call7(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    Some(match c {
        "bsp" => bsp(p, l),
        "bd3" | "brc" | "bacq" => readers(p, l, c),
        "bvx" => bvx(p, l),
        "bkr" => bkr(p, l),
        "brv" => brv(p, l),
        _ => return None,
    })
}
