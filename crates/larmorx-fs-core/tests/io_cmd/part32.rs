// SPDX-License-Identifier: Apache-2.0
//! The commands of parts 32 and 40 of the open fs.io probe (`reo`, `ro4`, `lro`), and the volumes of parts 34 to 39.

use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::{Mri, VolGeom};
use larmorx_fs_core::{Process, Stop};

use super::part2::{getvg, splitc};
use super::part6::{putbytes, putf};
use super::part10::{getlab, putlab};
use super::part11::getvol11;
use super::{Line, bad, strtoull};

/// A volume of an operation: part 11's `V...`, or `R<w>/<h>/<d>/<frames>/<type>`, a ramp; `/g<geometry>` after it.
pub(super) fn getvol34(p: &mut Process, t: &str) -> Result<Mri, Stop> {
    let (t, geometry) = match t.find("/g") {
        Some(i) => (&t[..i], Some(t[i + 1..].replace(';', ","))),
        None => (t, None),
    };
    let mut m = if let Some(r) = t.strip_prefix('R') {
        let q: Vec<i32> = splitc(r, '/')
            .iter()
            .map(|x| super::strtoll(x) as i32)
            .collect();
        if q.len() != 5 {
            return Err(bad(p, "a ramp volume has 5 fields"));
        }
        let mut m = p.mri_alloc_sequence(q[0], q[1], q[2], q[4], q[3])?;
        for f in 0..q[3] {
            for z in 0..q[2] {
                for y in 0..q[1] {
                    for x in 0..q[0] {
                        let v = (x + 3 * y + 7 * z + 11 * f) as f32 * 0.5;
                        p.mri_set_vox_val(&mut m, x, y, z, f, v, 0)?;
                    }
                }
            }
        }
        m
    } else {
        getvol11(p, t)?
    };
    if let Some(g) = geometry {
        let g = getvg(p, &g)?;
        let v = VolGeom {
            xsize: g.xsize,
            ysize: g.ysize,
            zsize: g.zsize,
            x: g.x,
            y: g.y,
            z: g.z,
            c: g.c,
            ..VolGeom::default()
        };
        p.copy_vol_geom_to_mri(&mut m, &v);
    }
    Ok(m)
}

/// A volume's extent, type, frames, geometry, RAS flag and voxels.
pub(super) fn putvol34(l: &mut Line, m: Option<&Mri>) {
    let Some(m) = m else {
        l.out("null");
        return;
    };
    let g = &m.geom;
    for v in [g.width, g.height, g.depth, m.kind, m.nframes] {
        l.puti(i64::from(v));
    }
    for v in [g.xsize, g.ysize, g.zsize] {
        putf(l, v);
    }
    for v in [g.x, g.y, g.z, g.c].iter().flatten() {
        putf(l, *v);
    }
    l.puti(i64::from(g.ras_good_flag));
    match &m.voxels {
        Some(v) => putbytes(l, v),
        None => l.out("novox"),
    }
}

/// `reo`: the axes reordered.
fn reo(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    p.gdiag = strtoull(&l.tok(p)?, 16);
    let order = [l.geti(p)? as i32, l.geti(p)? as i32, l.geti(p)? as i32];
    let t = l.tok(p)?;
    let v = getvol34(p, &t)?;
    let t = l.tok(p)?;
    let mut d = if t == "null" {
        None
    } else {
        Some(getvol34(p, &t)?)
    };
    p.errno = 0;
    let r = p.mri_reorder(&v, d.as_mut(), order)?;
    let e = p.errno;
    let given = matches!(r, Returned::Output);
    l.puti(i64::from(given));
    match r {
        Returned::Output => putvol34(l, d.as_ref()),
        r => {
            putvol34(l, r.new_object().as_ref());
            if d.is_some() {
                putvol34(l, d.as_ref());
            }
        }
    }
    l.puti(i64::from(e));
    Ok(())
}

/// `ro4`: the four dimensions reordered.
fn ro4(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut o = [0; 4];
    for o in &mut o {
        *o = l.geti(p)? as i32;
    }
    let t = l.tok(p)?;
    let v = getvol34(p, &t)?;
    p.errno = 0;
    let r = p.mri_reorder4(&v, o)?;
    let e = p.errno;
    putvol34(l, r.as_ref());
    l.puti(i64::from(e));
    Ok(())
}

/// `lro`: a label's overlap with another removed.
fn lro(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut labels = Vec::new();
    for _ in 0..2 {
        let t = l.tok(p)?;
        match getlab(p, &t)? {
            Some(x) => labels.push(x),
            None => return Err(bad(p, "lro: two labels")),
        }
    }
    let other = labels.pop().expect("two labels");
    let mut label = labels.pop().expect("two labels");
    let r = p.label_remove_overlap(&mut label, &other);
    l.puti(i64::from(r));
    putlab(l, Some(&label));
    Ok(())
}

pub(super) fn call32(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    let r = match c {
        "reo" => reo(p, l),
        "ro4" => ro4(p, l),
        "lro" => lro(p, l),
        _ => return None,
    };
    // the probe prints `Gerror` last
    Some(r.map(|()| l.puti(i64::from(p.gerror))))
}
