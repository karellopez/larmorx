// SPDX-License-Identifier: Apache-2.0
//! The volume-writing commands of parts 11 to 13 of the open fs.io probe (`mwr`, `mwt`, `mwf`,
//! `mgw`, `mtw`, `mwx`): the volumes given and the case folder's listing (the probe's README).

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::ZnzFile;
use larmorx_fs_core::io::mgh::frame_from;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::part2::{dbits, fbits, getct, getframe, getmat, getvg, ival, splitc, xstr};
use super::part4::make_case;
use super::part6::putbytes;
use super::{Line, bad, gzslurp, hexbytes, slurp};

/// The bytes `(seed + 101 i) mod 256`.
pub(super) fn fill(m: &mut Mri, seed: i32) {
    if let Some(v) = &mut m.voxels {
        let mut b = seed as u8;
        for x in v {
            *x = b;
            b = b.wrapping_add(101);
        }
    }
}

/// The b-values `<space>:<n>` of a volume given.
fn bvalues(p: &mut Process, m: &mut Mri, t: &str, seed: i32) -> Result<(), Stop> {
    let b = splitc(t, ':');
    let n = b.get(1).map_or(0, |n| ival(n));
    if b.len() != 2 || !(1..=64).contains(&n) {
        return Err(bad(p, "b-values: <space>:<n>"));
    }
    m.bvec_space = ival(b[0]);
    let mut v = Matrix::zeros(n, 1, MATRIX_REAL);
    let mut g = Matrix::zeros(n, 3, MATRIX_REAL);
    for i in 0..n {
        v.set(i + 1, 1, (((seed + i) % 4) * 500) as f32);
        for j in 0..3 {
            g.set(i + 1, j + 1, (((seed + 3 * i + j) % 9) - 4) as f32 / 8.0);
        }
    }
    m.bvals = Some(v);
    m.bvecs = Some(g);
    Ok(())
}

/// A volume given (part 11): `V<w>/<h>/<d>/<frames>/<type>/<seed>/<suffix>/<b-values>`.
pub(super) fn getvol11(p: &mut Process, t: &str) -> Result<Mri, Stop> {
    let q = splitc(t.strip_prefix('V').unwrap_or_default(), '/');
    if q.len() != 8 {
        return Err(bad(p, "a volume has 8 fields"));
    }
    let e: Vec<i32> = q[..6].iter().map(|x| ival(x)).collect();
    let mut m = p.mri_alloc_sequence(e[0], e[1], e[2], e[4], e[3])?;
    fill(&mut m, e[5]);
    if q[6] != "-" {
        m.fname_suffix = Some(xstr(p, q[6])?);
    }
    if q[7] != "-" {
        bvalues(p, &mut m, q[7], e[5])?;
    }
    Ok(m)
}

/// A volume given with its fields (part 13).
pub(super) fn getvol13(p: &mut Process, l: &mut Line) -> Result<Mri, Stop> {
    let t = l.tok(p)?;
    let with = t.starts_with('V');
    let q = splitc(t.get(1..).unwrap_or_default(), '/');
    if q.len() != 8 {
        return Err(bad(p, "a volume has 8 fields"));
    }
    let e: Vec<i32> = q[..6].iter().map(|x| ival(x)).collect();
    let mut m = p.mri_alloc(e[0], e[1], e[2], e[4], e[3], with)?;
    fill(&mut m, e[5]);
    if q[7] != "-" {
        bvalues(p, &mut m, q[7], e[5])?;
    }
    while l.more() {
        let f = l.tok(p)?;
        let Some((k, v)) = f.split_once(':') else {
            return Err(bad(p, "a field is <name>:<value>"));
        };
        let q = splitc(v, ',');
        match k {
            "geo" => {
                let x: Vec<f32> = q.iter().map(|b| fbits(b)).collect();
                let g = &mut m.geom;
                (g.xsize, g.ysize, g.zsize) = (x[0], x[1], x[2]);
                g.x.copy_from_slice(&x[3..6]);
                g.y.copy_from_slice(&x[6..9]);
                g.z.copy_from_slice(&x[9..12]);
                g.c.copy_from_slice(&x[12..15]);
                p.reinit_cache(&mut m.geom)?;
            }
            "ras" => m.geom.ras_good_flag = ival(v),
            "scn" => {
                m.tr = fbits(q[0]);
                m.flip_angle = dbits(q[1]);
                m.te = fbits(q[2]);
                m.ti = fbits(q[3]);
                m.fov = fbits(q[4]);
            }
            "dof" => m.dof = ival(v),
            "fld" => m.field_strength = fbits(v),
            "xfm" => m.transform_fname = xstr(p, v)?,
            "ped" => m.pedir = Some(xstr(p, v)?),
            "cmd" => {
                let c = xstr(p, v)?;
                m.cmdlines.push(c);
            }
            "ver" => m.version = ival(v),
            "itn" => m.intent = ival(v),
            "frm" => {
                let (i, f) = v.split_once(':').unwrap_or_default();
                let f = getframe(p, f)?;
                if let Some(to) = m.frames.as_mut().and_then(|x| x.get_mut(ival(i) as usize)) {
                    *to = frame_from(f);
                }
            }
            "aal" => m.auto_align = getmat(p, v)?,
            "orv" => m.orig_ras2vox = getmat(p, v)?,
            "ctb" => m.ct = getct(p, v)?,
            "wrp" => {
                m.warp_field_format = ival(q[0]);
                m.gcamorph_spacing = ival(q[1]);
                m.gcamorph_exp_k = dbits(q[2]);
            }
            "ivg" => m.morph_mut().image = getvg(p, v)?,
            "avg" => m.morph_mut().atlas = getvg(p, v)?,
            "aff" => m.morph_mut().affine = getmat(p, v)?,
            "lbl" => {
                let n = e[0] * e[1] * e[2];
                let s = ival(v);
                m.morph_mut().labels = Some((0..n).map(|i| (s + 7 * i) % 1000 - 500).collect());
            }
            "vox" => {
                let (o, b) = v.split_once(':').unwrap_or_default();
                let (o, b) = (ival(o) as usize, xstr(p, b)?);
                if let Some(to) = &mut m.voxels {
                    to[o..o + b.len()].copy_from_slice(&b);
                }
            }
            "typ" => m.kind = ival(v),
            "nam" => m.geom.fname = xstr(p, v)?,
            _ => return Err(bad(p, "an unknown field")),
        }
    }
    Ok(m)
}

fn putdir11(l: &mut Line, dir: &str) {
    putdir(l, dir, true);
}

/// Every entry under `dir` in name order; with `gz` (part 11's form) a gzip file as `gz` and what it holds.
pub(super) fn putdir(l: &mut Line, dir: &str, gz: bool) {
    let Ok(d) = std::fs::read_dir(dir) else {
        l.out("nodir");
        return;
    };
    #[cfg(unix)]
    let bytes = |n: std::ffi::OsString| std::os::unix::ffi::OsStringExt::into_vec(n);
    #[cfg(not(unix))]
    let bytes = |n: std::ffi::OsString| n.to_string_lossy().into_owned().into_bytes();
    let mut names: Vec<Vec<u8>> = d.flatten().map(|e| bytes(e.file_name())).collect();
    names.sort();
    for n in names {
        let p = [dir.as_bytes(), b"/", &n].concat();
        let Ok(md) = std::fs::symlink_metadata(path_of(&p)) else {
            continue;
        };
        if md.is_symlink() {
            l.out(&format!("{}@", hexbytes(&p)));
            let to = std::fs::read_link(path_of(&p)).unwrap_or_default();
            l.out(&hexbytes(to.to_string_lossy().as_bytes()));
        } else if md.is_dir() {
            l.out(&format!("{}/", hexbytes(&p)));
            putdir(l, &String::from_utf8_lossy(&p), gz);
        } else {
            l.out(&hexbytes(&p));
            let Some(mut b) = slurp(&p) else {
                if gz {
                    l.out("unreadable");
                } else {
                    putbytes(l, b"unreadable");
                }
                continue;
            };
            if gz && b.starts_with(&[0x1f, 0x8b]) {
                b = gzslurp(&p).unwrap_or_default();
                l.out("gz");
            }
            putbytes(l, &b);
        }
    }
    l.out(".");
}

/// `mwr`, `mwt` and `mwf`: a volume (or several) written by its name, by a type, one frame of it.
fn write11(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    let k = l.geti(p)? as i32;
    let intent = if c == "mwf" { 0 } else { l.geti(p)? as i32 };
    let name = l.getx(p)?;
    let f = l.tok(p)?;
    make_case(p, &f)?;
    let mut v = Vec::new();
    while l.more() {
        let t = l.tok(p)?;
        v.push(getvol11(p, &t)?);
    }
    let Some(first) = v.first_mut() else {
        return Err(bad(p, "at least one volume"));
    };
    p.errno = 0;
    let r = match c {
        "mwt" => p.mri_write_type(first, &name, k, intent)?,
        "mwf" => p.mri_write_frame(first, &name, k)?,
        _ if k != 0 => p.mri_write_several(&mut v, &name, intent)?,
        _ => p.mri_write(first, &name, intent)?,
    };
    l.puti(i64::from(r));
    l.puti(i64::from(p.errno));
    putdir11(l, "w");
    Ok(())
}

/// `mgw` and `mwx`: a volume with its fields written by the MGH writer or by a type.
fn write13(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    let k = l.geti(p)? as i32;
    let intent = l.geti(p)? as i32;
    let name = l.getx(p)?;
    let f = l.tok(p)?;
    make_case(p, &f)?;
    let mut m = getvol13(p, l)?;
    p.errno = 0;
    let r = if c == "mgw" {
        p.mgh_write(&mut m, &name, k, intent)?
    } else {
        p.mri_write_type(&mut m, &name, k, intent)?
    };
    l.puti(i64::from(r));
    l.puti(i64::from(p.errno));
    l.puti(i64::from(m.intent));
    l.puti(i64::from(m.version));
    match &m.voxels {
        None => l.out("novox"),
        Some(v) => putbytes(l, v),
    }
    putdir11(l, "w");
    Ok(())
}

/// `mtw`: a volume's tags alone.
fn mtw(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let gz = l.geti(p)? != 0;
    let nifti = l.geti(p)? != 0;
    let m = getvol13(p, l)?;
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    let Ok(mut fp) = ZnzFile::open(b"o.bin", b"wb", gz) else {
        return Err(bad(p, "cannot open o.bin"));
    };
    p.errno = 0;
    p.mri_tag_write(&m, &mut fp, nifti)?;
    l.puti(i64::from(p.errno));
    let _ = fp.close();
    let b = if gz {
        gzslurp(b"o.bin")
    } else {
        slurp(b"o.bin")
    };
    putbytes(l, &b.unwrap_or_default());
    let _ = std::fs::remove_file(path_of(b"o.bin"));
    Ok(())
}

pub(super) fn call11(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    let r = match c {
        "mwr" | "mwt" | "mwf" => write11(p, l, c),
        "mgw" | "mwx" => write13(p, l, c),
        "mtw" => mtw(p, l),
        _ => return None,
    };
    // the probe prints `Gerror` last
    Some(r.map(|()| l.puti(i64::from(p.gerror))))
}
