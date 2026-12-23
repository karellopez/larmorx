// SPDX-License-Identifier: Apache-2.0
//! The commands of parts 34, 36, 38 and 39 of the open fs.io probe: `trn` (a transform read and used), `tal` and `gcw`
//! (a morph read and written).

use larmorx_fs_core::io::StoredGeom;
use larmorx_fs_core::io::morphs::GcaMorph;
use larmorx_fs_core::io::transform::{Map, Sample, Transform};
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Process, Stop};

use super::part2::{fbits, getmat, ival, putmat, putvg, splitc, xstr};
use super::part4::make_case;
use super::part5::{FNV, fnv};
use super::part6::putf;
use super::part11::putdir;
use super::part32::{getvol34, putvol34};
use super::{Line, bad, hexbytes, split_op};

fn putgeo(l: &mut Line, g: &VolGeom) {
    putvg(l, &StoredGeom::from_vol_geom(g));
}

/// A header volume of a geometry.
fn header(p: &mut Process, g: &VolGeom) -> Result<Mri, Stop> {
    let mut m = p.mri_alloc_header(g.width, g.height, g.depth, types::UCHAR, 1)?;
    p.copy_vol_geom_to_mri(&mut m, g);
    Ok(m)
}

/// H: `-`, `s`, `d` or `<w>/<h>/<d>`.
fn gethead(p: &mut Process, t: &Transform, a: &str) -> Result<Option<Mri>, Stop> {
    Ok(Some(match a {
        "-" => return Ok(None),
        "s" => {
            let g = p.transform_src_geometry(t)?;
            header(p, &g)?
        }
        "d" => {
            let g = p.transform_dst_geometry(t)?;
            header(p, &g)?
        }
        _ => {
            let e: Vec<i32> = splitc(a, '/').iter().map(|x| ival(x)).collect();
            if e.len() != 3 {
                return Err(bad(p, "a header: -, s, d or w/h/d"));
            }
            p.mri_alloc_header(e[0], e[1], e[2], types::UCHAR, 1)?
        }
    }))
}

fn putd(l: &mut Line, v: f64) {
    l.putbits(&v.to_le_bytes());
}

/// A morph printed: more than 200 nodes as the FNV-1a 64 of their texts.
fn putmorph(l: &mut Line, g: &GcaMorph) {
    for v in g.grid().into_iter().chain([g.spacing, g.kind]) {
        l.puti(i64::from(v));
    }
    putd(l, g.exp_k);
    putd(l, g.det);
    let keep = std::mem::take(&mut l.r);
    let many = g.len() > 200;
    let mut h = FNV;
    for i in 0..g.len() {
        let n = g.node(i);
        for v in n.now.into_iter().chain(n.orig) {
            putd(l, v);
        }
        for v in n
            .coordinates
            .into_iter()
            .chain([n.label, i32::from(n.invalid)])
        {
            l.puti(i64::from(v));
        }
        if many {
            h = fnv(l.r.as_bytes(), h);
            l.r.clear();
        }
    }
    if many {
        l.r = keep;
        l.out(&format!("fnv{h:016x}"));
    } else {
        l.r.insert_str(0, &keep);
    }
    match g.index() {
        Some(index) => index.iter().for_each(|m| putvol34(l, Some(m))),
        None => (0..3).for_each(|_| putvol34(l, None)),
    }
    putmat(l, g.affine.as_ref());
    putvg(l, &g.image);
    putvg(l, &g.atlas);
}

/// A transform printed.
fn puttrans(l: &mut Line, t: Option<&Transform>) {
    let Some(t) = t else {
        l.out("null");
        return;
    };
    l.puti(i64::from(t.kind));
    l.puti(0);
    let a = match &t.map {
        Map::Array(a) => a,
        Map::Morph(g) => return putmorph(l, g),
    };
    l.puti(i64::from(a.kind));
    l.puti(a.xforms.len() as i64);
    for (x, i) in a.xforms.iter().zip(&a.inv_xforms) {
        putmat(l, x.m_l.as_ref());
        putmat(l, i.m_l.as_ref());
        for v in [x.x0, x.y0, x.z0, x.sigma] {
            putf(l, v);
        }
        putgeo(l, &x.src);
        putgeo(l, &x.dst);
    }
    let end = a.subject.iter().position(|&b| b == 0);
    l.out(&hexbytes(&a.subject[..end.unwrap_or(a.subject.len())]));
    putf(l, a.fscale);
}

fn numbers<const N: usize>(p: &mut Process, a: &str) -> Result<[f32; N], Stop> {
    let v: Vec<f32> = splitc(a, ',').iter().map(|x| fbits(x)).collect();
    v.try_into()
        .map_err(|_| bad(p, "an operation's count of numbers"))
}

fn integers<const N: usize>(p: &mut Process, a: &str) -> Result<[i32; N], Stop> {
    let v: Vec<i32> = splitc(a, ',').iter().map(|x| ival(x)).collect();
    v.try_into()
        .map_err(|_| bad(p, "an operation's count of numbers"))
}

fn putpoint(l: &mut Line, r: (i32, Option<[f32; 3]>)) {
    l.puti(i64::from(r.0));
    for v in r.1.unwrap_or([-7.0; 3]) {
        putf(l, v);
    }
}

fn putout(l: &mut Line, r: VolOut, given: Option<&Mri>) {
    match r {
        VolOut::New(m) => putvol34(l, Some(&m)),
        VolOut::Given => putvol34(l, given),
        _ => putvol34(l, None),
    }
}

/// `trn`: transforms read, then operations on the first.
fn trn(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let n = l.geti(p)?;
    let mut names = Vec::new();
    for _ in 0..n {
        names.push(l.getx(p)?);
    }
    let case = l.tok(p)?;
    make_case(p, &case)?;
    p.env.set(b"USER", b"u");
    p.env.set(
        b"FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING",
        b"Tue Dec 22 12:00:00 2026",
    );
    let mut all = Vec::new();
    for name in &names {
        p.errno = 0;
        let t = p.transform_read(name)?;
        let e = p.errno;
        match &t {
            Some(t) => l.puti(i64::from(t.kind)),
            None => l.out("null"),
        }
        l.puti(i64::from(e));
        l.puti(i64::from(p.gerror));
        all.push(t);
    }
    if all.iter().any(Option::is_none) {
        while l.more() {
            l.tok(p)?;
        }
        return Ok(());
    }
    let mut all: Vec<Transform> = all.into_iter().flatten().collect();
    while l.more() {
        let t = l.tok(p)?;
        let (k, a) = split_op(&t);
        l.out(&k);
        p.errno = 0;
        operation(p, l, &mut all, &k, &a)?;
    }
    // `TransformFree`: 0, and nothing left
    l.puti(0);
    l.out("null");
    Ok(())
}

fn operation(
    p: &mut Process,
    l: &mut Line,
    all: &mut [Transform],
    k: &str,
    a: &str,
) -> Result<(), Stop> {
    if k == "cct" {
        let at: Vec<usize> = splitc(a, ',').iter().map(|x| ival(x) as usize).collect();
        let mut v: Vec<Transform> = at.iter().map(|&i| all[i].clone()).collect();
        let r = p.transform_concat(&mut v)?;
        // (of one transform given twice the earlier copy holds the changes: the last is only read)
        for (i, t) in at.iter().zip(v).rev() {
            all[*i] = t;
        }
        puttrans(l, r.as_ref());
        for i in at {
            puttrans(l, Some(&all[i]));
        }
        return Ok(());
    }
    let t = &mut all[0];
    match k {
        "inv" => {
            let h = gethead(p, t, a)?;
            let r = p.transform_invert(t, h.as_ref())?;
            l.puti(i64::from(r));
        }
        "swp" => {
            let r = p.transform_swap_inverse(t);
            l.puti(i64::from(r));
        }
        "smp" | "smr" | "sm2" | "smf" => {
            let v = numbers::<3>(p, a)?;
            let r = match k {
                "smp" => p.transform_sample(t, v, Sample::Linear)?,
                "smr" => p.transform_sample(t, v, Sample::Nearest)?,
                "sm2" => p.transform_sample(t, v, Sample::Double)?,
                _ => p.transform_sample_inverse_float(t, v)?,
            };
            putpoint(l, r);
        }
        "smi" => {
            let v = integers::<3>(p, a)?;
            let r = p.transform_sample_inverse(t, v)?;
            putpoint(l, r);
        }
        "smv" => {
            let [w, h, d, x, y, z] = integers::<6>(p, a)?;
            let (s, v) = p.transform_sample_inverse_voxel(t, [w, h, d], [x, y, z])?;
            l.puti(i64::from(s));
            for v in v {
                l.puti(i64::from(v));
            }
        }
        "dir" => {
            let [x, y, z, a, b, c] = numbers::<6>(p, a)?;
            let r = p.transform_sample_direction(t, [x, y, z], [a, b, c])?;
            putpoint(l, r);
        }
        "s2a" => {
            let v = integers::<3>(p, a)?;
            let (s, v) = p.transform_source_voxel_to_atlas(t, v)?;
            l.puti(i64::from(s));
            for v in v.unwrap_or([-7.0; 3]) {
                l.putbits(&v.to_le_bytes());
            }
        }
        "geo" => {
            let s = p.transform_src_geometry(t)?;
            let d = p.transform_dst_geometry(t)?;
            l.puti(0);
            l.puti(0);
            putgeo(l, &s);
            putgeo(l, &d);
        }
        "mgs" | "mgd" | "mgc" => {
            let mut m = p.mri_alloc_header(2, 2, 2, types::UCHAR, 1)?;
            if k == "mgc" {
                p.transform_copy_geometry(t, &mut m)?;
            } else {
                let g = if k == "mgs" {
                    p.transform_src_geometry(t)?
                } else {
                    p.transform_dst_geometry(t)?
                };
                p.copy_vol_geom_to_mri(&mut m, &g);
            }
            l.puti(0);
            putvol34(l, Some(&m));
        }
        "wrt" => {
            let name = xstr(p, a)?;
            let r = p.transform_write(t, &name)?;
            let e = p.errno;
            l.puti(i64::from(r));
            l.puti(i64::from(e));
            putdir(l, "w", true);
        }
        "cpy" => {
            if let Some(c) = p.transform_copy(t)? {
                *t = c;
            }
            puttrans(l, Some(t));
        }
        "apl" | "den" | "apb" => {
            let mut m = getvol34(p, a)?;
            let r = match k {
                "apl" => p.transform_apply(t, &mut m)?,
                "den" => p.transform_density_map(t, &mut m)?,
                _ => p.transform_apply_inverse(t, &mut m)?,
            };
            putout(l, r, None);
        }
        "apt" | "api" => {
            let q = splitc(a, ':');
            let mut m = getvol34(p, q[1])?;
            let mut d = match q.get(2) {
                Some(d) => Some(getvol34(p, d)?),
                None => None,
            };
            let i = ival(q[0]);
            let r = if k == "apt" {
                p.transform_apply_type(t, &mut m, d.as_mut(), i)?
            } else {
                p.transform_apply_inverse_type(t, &mut m, d.as_mut(), i)?
            };
            l.puti(i64::from(matches!(r, VolOut::Given)));
            putout(l, r, d.as_ref());
        }
        "v2r" | "r2v" => {
            let q = splitc(a, ':');
            let s = gethead(p, t, q[0])?;
            let d = gethead(p, t, q[1])?;
            let r = if k == "v2r" {
                p.transform_vox_to_ras(t, s.as_ref(), d.as_ref())?
            } else {
                p.transform_ras_to_vox(t, s.as_ref(), d.as_ref())?
            };
            l.puti(i64::from(r));
            puttrans(l, Some(t));
        }
        "cmp" => {
            let q = splitc(a, ':');
            let left = getmat(p, q[1])?;
            let right = getmat(p, q[2])?;
            if ival(q[0]) != 0 {
                let done = p.transform_compose_in_place(t, left.as_ref(), right.as_ref())?;
                puttrans(l, done.then_some(&*t));
            } else {
                let r = p.transform_compose(t, left.as_ref(), right.as_ref())?;
                puttrans(l, r.as_ref());
            }
            puttrans(l, Some(t));
        }
        "ivr" => {
            let h = gethead(p, t, a)?;
            p.transform_invert_replace(t, h.as_ref())?;
            puttrans(l, Some(t));
        }
        "prt" => puttrans(l, Some(t)),
        "gxy" => p.gvoxel = integers::<3>(p, a)?,
        _ => return Err(bad(p, "trn: unknown operation")),
    }
    Ok(())
}

/// `tal`: a transform made.
fn tal(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let kind = l.geti(p)? as i32;
    let v = l.tok(p)?;
    let m = if v == "null" {
        None
    } else {
        Some(getvol34(p, &v)?)
    };
    let t = p.transform_alloc(kind, m.as_ref())?;
    puttrans(l, t.as_ref());
    Ok(())
}

/// `gcw`: a morph read and written.
fn gcw(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let format = l.geti(p)? as i32;
    let from = l.getx(p)?;
    let to = l.getx(p)?;
    let case = l.tok(p)?;
    make_case(p, &case)?;
    p.errno = 0;
    let Some(mut g) = p.gcam_read(&from)? else {
        l.out("null");
        l.puti(i64::from(p.errno));
        return Ok(());
    };
    p.errno = 0;
    let r = p.gcam_write(&mut g, &to, format)?;
    let e = p.errno;
    l.puti(i64::from(r));
    l.puti(i64::from(e));
    putdir(l, "w", true);
    Ok(())
}

pub(super) fn call34(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    let r = match c {
        "trn" => trn(p, l),
        "tal" => tal(p, l),
        "gcw" => gcw(p, l),
        _ => return None,
    };
    // the probe prints `Gerror` last
    Some(r.map(|()| l.puti(i64::from(p.gerror))))
}
