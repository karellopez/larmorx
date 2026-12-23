// SPDX-License-Identifier: Apache-2.0
//! The commands of parts 30 and 31 of the open fs.io probe (`mrr`, `mrx`, `rnn`, `cnf`, `acl`) and the labels'
//! names (`cma`).

use larmorx_fs_core::mri::{VolGeom, types};
use larmorx_fs_core::volume::cma_names::cma_label_to_name;
use larmorx_fs_core::{Process, Stop};

use super::part2::fbits;
use super::part4::make_case;
use super::part6::{putbytes, putmri};
use super::part11::getvol13;
use super::{Line, bad, hexbytes};

/// `mrr` and `mrx`: names read whole one after the other, or one frame of one.
fn read30(p: &mut Process, l: &mut Line, ex: bool) -> Result<(), Stop> {
    let strip = l.geti(p)? != 0;
    p.set_strip_pound(strip);
    let n = l.geti(p)? as i32;
    let mut names = Vec::new();
    for _ in 0..if ex { 1 } else { n } {
        names.push(l.getx(p)?);
    }
    let case = l.tok(p)?;
    make_case(p, &case)?;
    for name in names {
        p.errno = 0;
        let m = p.mri_read_whole_frame(&name, if ex { n } else { -1 })?;
        let e = p.errno;
        putmri(l, m.as_ref());
        l.puti(i64::from(e));
    }
    Ok(())
}

/// `rnn`: a volume's non-finite voxels removed, in place or into a new one.
fn rnn(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let new = l.geti(p)? != 0;
    let mut m = getvol13(p, l)?;
    p.errno = 0;
    let out = if new {
        p.mri_without_nans(&m)?
    } else {
        p.mri_remove_nans(&mut m);
        None
    };
    let e = p.errno;
    l.puti(i64::from(!new));
    putmri(l, if new { out.as_ref() } else { Some(&m) });
    putbytes(l, m.voxels.as_deref().unwrap_or_default());
    l.puti(i64::from(e));
    Ok(())
}

/// `cnf`: the conformed-size checks of a geometry.
fn cnf(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut g = VolGeom {
        valid: 1,
        width: l.geti(p)? as i32,
        height: l.geti(p)? as i32,
        depth: l.geti(p)? as i32,
        ras_good_flag: l.geti(p)? as i32,
        ..VolGeom::default()
    };
    let mut f = [0f32; 13];
    for f in &mut f {
        *f = fbits(&l.tok(p)?);
    }
    (g.xsize, g.ysize, g.zsize) = (f[0], f[1], f[2]);
    g.x.copy_from_slice(&f[3..6]);
    g.y.copy_from_slice(&f[6..9]);
    g.z.copy_from_slice(&f[9..12]);
    p.errno = 0;
    let conformed = p.mri_conformed(&g);
    l.puti(i64::from(conformed));
    let (least, width) = p.mri_find_min_size(&g);
    l.putbits(&least.to_le_bytes());
    l.puti(i64::from(width));
    let right = p.mri_find_right_size(&g, f[12]);
    l.puti(i64::from(right));
    l.puti(i64::from(p.errno));
    Ok(())
}

/// `acl`: command lines recorded, many times.
fn acl(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let n = l.geti(p)?;
    let a = l.getx(p)?;
    let b = if l.more() { l.getx(p)? } else { Vec::new() };
    let mut m = p.mri_alloc(1, 1, 1, types::UCHAR, 1, true)?;
    p.errno = 0;
    for i in 0..n {
        let line = [&a[..], i.to_string().as_bytes(), &b].concat();
        p.mri_add_command_line(&mut m, &line);
    }
    // each call's answer is 0
    l.puti(0);
    l.puti(m.cmdlines.len() as i64);
    if (1..=1000).contains(&m.cmdlines.len()) {
        for c in [m.cmdlines.first(), m.cmdlines.last()]
            .into_iter()
            .flatten()
        {
            l.out(&hexbytes(c));
        }
    }
    l.puti(i64::from(p.errno));
    Ok(())
}

/// `cma`: the names of a range of labels.
fn cma(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let (a, b) = (l.geti(p)?, l.geti(p)?);
    if b < a || b - a > 4095 {
        return Err(bad(p, "cma: 1 to 4096 labels"));
    }
    for i in a..=b {
        l.out(&hexbytes(cma_label_to_name(i as i32).as_bytes()));
    }
    Ok(())
}

pub(super) fn call30(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    let r = match c {
        "mrr" => read30(p, l, false),
        "mrx" => read30(p, l, true),
        "rnn" => rnn(p, l),
        "cnf" => cnf(p, l),
        "acl" => acl(p, l),
        "cma" => cma(p, l),
        _ => return None,
    };
    // the probe prints `Gerror` last
    Some(r.map(|()| l.puti(i64::from(p.gerror))))
}
