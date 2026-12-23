// SPDX-License-Identifier: Apache-2.0
//! The filter probe's commands (`specs/freesurfer-filter.md` §41 to §44; the commands and encodings:
//! `validation/investigations/freesurfer-filter-probe/README.md`). `LARMORX_FILTER_THREADS` sets the
//! filters' threads (1 by default): the answers do not depend on it.

use std::sync::OnceLock;

use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use super::args::Line;
use super::{D, dst, getw, putres, putv};

/// The threads the filters run on.
fn threads() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("LARMORX_FILTER_THREADS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1)
    })
}

/// B: a W, or `b S W`, the W's buffer beginning with the bytes S.
fn getb(p: &mut Process, l: &mut Line) -> Result<Mri, Stop> {
    let bytes = if l.take("b") { Some(l.getx()) } else { None };
    let mut m = getw(p, l)?;
    if let (Some(b), Some(v)) = (bytes, m.voxels.as_mut()) {
        let n = b.len().min(v.len());
        v[..n].copy_from_slice(&b[..n]);
    }
    Ok(m)
}

/// D with a B: `new`, `self`, `other` or a B.
fn getd(p: &mut Process, l: &mut Line, two: bool) -> Result<D, Stop> {
    if l.take("new") {
        return Ok(D::New);
    }
    if l.take("self") {
        return Ok(D::Src);
    }
    if l.take("other") {
        return Ok(if two { D::Other } else { D::New });
    }
    Ok(D::W(Box::new(getb(p, l)?)))
}

/// K: n, then n weights.
fn getk(l: &mut Line) -> Vec<f32> {
    let n = l.geti();
    (0..n).map(|_| l.getf()).collect()
}

/// One of the filter probe's commands, or `false` when `c` is none.
pub(super) fn call(p: &mut Process, l: &mut Line, c: &str) -> Result<bool, Stop> {
    match c {
        // -- §9
        "g1d" => {
            let (s, n) = (l.getf(), l.geti());
            p.flush();
            let m = p.mri_gaussian_1d(s, n)?;
            p.flush();
            putv(l, Some(&m));
        }
        "cv1" | "cvb" | "cvs" | "cvi" => {
            let mut a = getb(p, l)?;
            let mut d = getd(p, l, false)?;
            let k = getk(l);
            let (axis, sf, df) = (l.geti(), l.geti(), l.geti());
            p.flush();
            let kind = match c {
                "cvb" => types::UCHAR,
                "cvs" => types::SHORT,
                _ => types::INT,
            };
            let r = if c == "cv1" {
                p.mri_convolve_1d(&mut a, dst(&mut d), &k, axis, sf, df, threads())?
            } else {
                p.mri_convolve_1d_whole(kind, &mut a, dst(&mut d), &k, axis, sf, df, threads())?
            };
            p.flush();
            putres(l, r, &a, None, &d);
        }
        "cvg" => {
            let mut a = getb(p, l)?;
            let mut d = getd(p, l, false)?;
            let k = if l.take("g") {
                let (s, n) = (l.getf(), l.geti());
                p.mri_gaussian_1d(s, n)?
            } else {
                getb(p, l)?
            };
            p.flush();
            let r = p.mri_convolve_gaussian(&mut a, dst(&mut d), &k, threads())?;
            p.flush();
            putres(l, r, &a, None, &d);
        }
        _ => return Ok(false),
    }
    Ok(true)
}
