// SPDX-License-Identifier: Apache-2.0
//! The filter probe's commands (`specs/freesurfer-filter.md` §41 to §44; the commands and encodings:
//! `validation/investigations/freesurfer-filter-probe/README.md`). `LARMORX_FILTER_THREADS` sets the
//! filters' threads (1 by default): the answers do not depend on it.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use larmorx_fs_core::filter::clusters::{Cluster, Threshold};
use larmorx_fs_core::filter::normalize::NormInfo;
use larmorx_fs_core::filter::segments::Segmentation;
use larmorx_fs_core::labels::label::{Label, LabelPoint, coords};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::args::Line;
use super::{D, dst, getw, putres, putv};

/// The threads the filters run on: `LARMORX_FILTER_THREADS`, or what [`set_threads`] set.
static THREADS: AtomicUsize = AtomicUsize::new(0);

fn threads() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    match THREADS.load(Ordering::Relaxed) {
        0 => *N.get_or_init(|| {
            std::env::var("LARMORX_FILTER_THREADS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1)
        }),
        n => n,
    }
}

/// Sets the filters' threads for the lines that follow.
#[allow(dead_code)]
pub fn set_threads(n: usize) {
    THREADS.store(n, Ordering::Relaxed);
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
        // -- §14
        "mbv" => {
            let mut a = getb(p, l)?;
            let mut d = getd(p, l, false)?;
            p.flush();
            let r = p.mri_mark_border_voxels(&mut a, dst(&mut d), threads())?;
            p.flush();
            putres(l, r, &a, None, &d);
        }
        "bcv" => {
            let (a, b) = (getb(p, l)?, getb(p, l)?);
            let n = l.geti();
            let at = [l.geti(), l.geti(), l.geti()];
            p.flush();
            let r = p.mri_border_classify_voxel(&a, &b, n, at)?;
            p.flush();
            l.puti(r.label.into());
            l.putf(r.pw);
            l.putf(r.pg);
        }
        "rcl" => {
            let (a, mut b) = (getb(p, l)?, getb(p, l)?);
            let mut d = getd(p, l, true)?;
            let (lo, hi, n) = (l.getf(), l.getf(), l.geti());
            p.flush();
            let r = p.mri_reclassify(&a, &mut b, dst(&mut d), lo, hi, n, threads())?;
            p.flush();
            l.puti(r.into());
            match &d {
                D::W(m) => {
                    putv(l, Some(m));
                    putv(l, Some(&b));
                }
                D::Other => putv(l, Some(&b)),
                _ => {
                    putv(l, None);
                    putv(l, Some(&b));
                }
            }
        }
        "ccs" => {
            let (a, mut b) = (getb(p, l)?, getb(p, l)?);
            let (lo, hi) = (l.getf(), l.getf());
            p.flush();
            let r = p.mri_compute_class_statistics(&a, &mut b, lo, hi, threads())?;
            p.flush();
            l.puti(0);
            for v in [r.white_mean, r.white_std, r.gray_mean, r.gray_std] {
                l.putf(v);
            }
        }
        // -- §15
        "rmh" | "lc6" | "l18" => {
            let mut a = getb(p, l)?;
            p.flush();
            match c {
                "rmh" => p.remove_holes(&mut a, threads())?,
                "lc6" => p.largest_component_6(&mut a, threads())?,
                _ => p.largest_component_18(&mut a, threads())?,
            }
            p.flush();
            putv(l, Some(&a));
        }
        // -- §19
        "clu" => clusters(p, l)?,
        "isl" | "hol" => {
            let mut a = getb(p, l)?;
            let (t, k) = (l.getd(), l.geti());
            let fill = if c == "hol" { l.getd() } else { 0.0 };
            let mut d = getd(p, l, false)?;
            p.flush();
            let r = if c == "isl" {
                p.mri_remove_volume_islands(&mut a, t, k, dst(&mut d), threads())?
            } else {
                p.mri_remove_volume_holes(&mut a, t, k, fill, dst(&mut d), threads())?
            };
            p.flush();
            putres(l, r, &a, None, &d);
        }
        "cvr" => {
            let (min, max) = (l.getf(), l.getf());
            let t = Threshold {
                min,
                max,
                sign: l.geti(),
            };
            while l.more() {
                let v = l.getf();
                l.puti(t.takes(v).into());
            }
        }
        // -- §20
        "rwc" => {
            let (a, mut s) = (getb(p, l)?, getb(p, l)?);
            let n = l.geti();
            let mut d = getd(p, l, true)?;
            p.flush();
            let mut other = a.clone();
            let r = if matches!(d, D::Other) {
                p.mri_reclassify_wm_ctx_nonpar(&a, &mut s, n, Dst::Given(&mut other), threads())?
            } else {
                p.mri_reclassify_wm_ctx_nonpar(&a, &mut s, n, dst(&mut d), threads())?
            };
            p.flush();
            let r = if matches!((&d, &r), (D::Other, VolOut::Given)) {
                VolOut::Other
            } else {
                r
            };
            putres(l, r, &s, Some(&other), &d);
        }
        "amb" => {
            let (a, mut s) = (getb(p, l)?, getb(p, l)?);
            let mut t = if l.take("same") {
                None
            } else {
                Some(getb(p, l)?)
            };
            let q = [l.getd(), l.getd()];
            let n = [l.geti(), l.geti()];
            let files = ["wm.pdf.dat", "ctx.pdf.dat"];
            for f in files {
                let _ = std::fs::remove_file(f);
            }
            p.flush();
            let r = p.mri_classify_ambiguous_nonpar(&a, &mut s, t.as_mut(), q, n, threads())?;
            p.flush();
            putv(l, r.as_ref());
            for f in files {
                let b = std::fs::read(f).unwrap_or_default();
                l.out(super::hexbytes(&b));
                let _ = std::fs::remove_file(f);
            }
        }
        "css" => {
            let (a, mut s) = (getb(p, l)?, getb(p, l)?);
            p.flush();
            let r = p.mri_compute_class_statistics_seg(&a, &mut s)?;
            p.flush();
            l.puti(r.0.into());
            for v in r.1 {
                l.putf(v.unwrap_or(7.0));
            }
        }
        // -- §22
        "sgm" | "mxs" => segments(p, l, c == "mxs")?,
        // -- §39
        "plv" | "pmw" => {
            let a = getb(p, l)?;
            let (w, n) = (l.geti(), l.geti());
            for _ in 0..n {
                let at = [l.geti(), l.geti(), l.geti()];
                let k = if c == "plv" {
                    p.mri_plane_of_least_variance(&a, w, at)?
                } else {
                    p.mri_plane_most_white(&a, at, w)?
                };
                l.puti(k.into());
            }
        }
        "pmd" => {
            let a = getb(p, l)?;
            let (w, n) = (l.geti(), l.geti());
            for _ in 0..n {
                let k = l.geti();
                let at = [l.getf(), l.getf(), l.getf()];
                let v = p.mri_plane_median(&a, k, at, w)?;
                l.putf(v);
            }
        }
        "pcv" => {
            let (a, _) = (getb(p, l)?, getb(p, l)?);
            let w = l.geti();
            let (len, hi, lo) = (l.getf(), l.getf(), l.getf());
            for _ in 0..l.geti() {
                let at = [l.geti(), l.geti(), l.geti()];
                let v = p.mri_plane_curve_label(&a, at, w, len, hi, lo)?;
                l.puti(v.into());
            }
        }
        "pcs" => {
            let (a, mut b) = (getb(p, l)?, getb(p, l)?);
            let w = l.geti();
            let (len, hi, lo) = (l.getf(), l.getf(), l.getf());
            let r = p.mri_plane_curve_segment(&a, &mut b, w, len, hi, lo, threads())?;
            putres(l, r, &a, Some(&b), &D::New);
        }
        "paq" => {
            let a = getb(p, l)?;
            let (w, n) = (l.geti(), l.geti());
            for _ in 0..n {
                let at = [l.geti(), l.geti(), l.geti()];
                let k = l.geti();
                let v = p.mri_plane_quadrants_filled(&a, at, k, w)?;
                l.puti(v.into());
            }
        }
        "isg" => {
            let mut a = getb(p, l)?;
            let mut d = if l.take("null") {
                D::New
            } else {
                D::W(Box::new(getb(p, l)?))
            };
            let (lo, wh, gh) = (l.getf(), l.getf(), l.getf());
            let r = p.mri_intensity_segmentation(&mut a, dst(&mut d), lo, wh, gh)?;
            putres(l, r, &a, None, &d);
        }
        "msk" => {
            let (mut a, mut m) = (getb(p, l)?, getb(p, l)?);
            let mut d = getd(p, l, true)?;
            let r = p.mri_mask_labels(&mut a, &mut m, dst(&mut d))?;
            putres(l, r, &a, Some(&m), &d);
        }
        "ris" => {
            let a = getb(p, l)?;
            let (w, t) = (l.geti(), l.geti());
            let r = p.mri_remove_islands(&a, w, t, threads())?;
            putres(l, VolOut::New(r), &a, None, &D::New);
        }
        "thk" => {
            let (t1, mut m) = (getb(p, l)?, getb(p, l)?);
            let (t, n, hi) = (l.geti(), l.geti(), l.getf());
            p.mri_thicken_thin_wm_strands(&t1, &mut m, t, n, hi, threads())?;
            putres(l, VolOut::Src, &m, None, &D::New);
        }
        // -- §10, §11, §13
        "gsm" | "gsn" => {
            let mut a = getb(p, l)?;
            let mut d = getd(p, l, false)?;
            let r = if c == "gsm" {
                let (s, norm) = (l.getd(), l.geti());
                p.mri_gaussian_smooth(&mut a, s, norm, dst(&mut d), threads())?
            } else {
                let s = [l.getd(), l.getd(), l.getd()];
                p.mri_gaussian_smooth_ni(&mut a, s, dst(&mut d), threads())?
            };
            putres(l, r, &a, None, &d);
        }
        "sob" => {
            let mut a = getb(p, l)?;
            let mut g = if l.take("null") {
                None
            } else {
                Some(getb(p, l)?)
            };
            let mut m = if l.take("null") {
                None
            } else {
                Some(getb(p, l)?)
            };
            let r = p.mri_sobel(&mut a, g.as_mut(), m.as_mut(), threads())?;
            match (&r, &g) {
                (Some(r), _) => putv(l, Some(r)),
                (None, Some(g)) => {
                    l.out("self");
                    putv(l, Some(g));
                }
                _ => putv(l, None),
            }
            for v in [&g, &m].into_iter().flatten() {
                putv(l, Some(v));
            }
        }
        "mea" | "std" => {
            let mut a = getb(p, l)?;
            let mut d = getd(p, l, false)?;
            let m = if c == "std" { Some(getb(p, l)?) } else { None };
            let w = l.geti();
            let r = match &m {
                Some(m) => p.mri_std(&mut a, dst(&mut d), m, w, threads())?,
                None => p.mri_mean(&mut a, dst(&mut d), w, threads())?,
            };
            putres(l, r, &a, m.as_ref(), &d);
        }
        // -- §2, §6
        "dtr" | "edm" => {
            let mut a = getb(p, l)?;
            let mut d = getd(p, l, false)?;
            let (label, max, mode) = (l.geti(), l.getf(), l.geti());
            let m = if l.take("null") {
                None
            } else {
                Some(getb(p, l)?)
            };
            let r = if c == "dtr" {
                p.mri_distance_transform(&mut a, dst(&mut d), label, max, mode, m.as_ref())?
            } else {
                p.mri_extract_distance_map(&mut a, dst(&mut d), label, max, mode, m.as_ref())?
            };
            putres(l, r, &a, None, &d);
        }
        // -- §24
        "vor" | "sbb" => {
            let (mut a, mut k) = (getb(p, l)?, getb(p, l)?);
            let mut d = getd(p, l, true)?;
            let r = if c == "vor" {
                p.mri_voronoi_diagram(&mut a, &mut k, dst(&mut d), threads())?
            } else {
                let (n, least) = (l.geti(), l.getf());
                p.mri_soap_bubble(&mut a, &mut k, dst(&mut d), n, least, threads())?
            };
            putres(l, r, &a, Some(&k), &d);
            putv(l, Some(&k));
        }
        // -- §26, §28, §30
        "nin" | "nrm" => {
            let mut a = getb(p, l)?;
            let mut d = if c == "nrm" {
                getd(p, l, false)?
            } else {
                D::New
            };
            let n = [l.geti(), l.geti(), l.geti(), l.geti()];
            let sigma = l.getf();
            let mut m = NormInfo::default();
            let r = p.mri_norm_init(&a, &mut m, n[0], n[1], n[2], n[3], sigma)?;
            l.puti(r.into());
            for v in [m.windows_above, m.windows_below, m.white_matter] {
                l.puti(v.into());
            }
            l.putf(m.sigma);
            l.putf(m.max_gradient);
            for r in &m.regions {
                for v in [r.x, r.y, r.z, r.dx, r.dy, r.dz] {
                    l.puti(v.into());
                }
            }
            if c == "nrm" {
                let r = p.mri_normalize_1d(&mut a, dst(&mut d), Some(&mut m))?;
                putres(l, r, &a, None, &d);
            }
        }
        "fcp" | "gcp" => {
            let mut a = getb(p, l)?;
            getcp(p, l, &mut a)?;
            let (wm, hi, lo) = (l.getf(), l.getf(), l.getf());
            let mut k = null_or_b(p, l)?;
            let which = if c == "fcp" {
                (l.geti(), l.geti()).0
            } else {
                0
            };
            let nk = null_or_b(p, l)?;
            let r = if c == "fcp" {
                p.mri_norm_find_control_points(
                    &mut a,
                    wm,
                    hi,
                    lo,
                    k.as_mut(),
                    which,
                    nk.as_ref(),
                    threads(),
                )?
            } else {
                Some(p.mri_norm_gently_find_points(
                    &mut a,
                    wm,
                    hi,
                    lo,
                    k.as_mut(),
                    nk.as_ref(),
                    threads(),
                )?)
            };
            putmade(l, r, k, &a);
        }
        "afc" => {
            let mut k = getb(p, l)?;
            let mut a = null_or_b(p, l)?;
            match a.as_mut() {
                Some(a) => getcp(p, l, a)?,
                None => getcp(p, l, &mut k)?,
            }
            let (v, n) = (l.geti(), l.geti());
            for _ in 0..n {
                let r = p.mri_norm_add_file_points(&mut k, v, a.as_ref())?;
                l.puti(r.into());
            }
            putv(l, Some(&k));
        }
        "bbi" => {
            let (mut a, mut k) = (getb(p, l)?, getb(p, l)?);
            let s = l.getf();
            let r = p.mri_build_bias_image(&mut a, &mut k, s, threads())?;
            putv(l, r.as_ref());
            putv(l, Some(&k));
        }
        "n3d" => {
            let mut o = getb(p, l)?;
            let mut a = if l.take("orig") {
                None
            } else {
                Some(getb(p, l)?)
            };
            getcp(p, l, a.as_mut().unwrap_or(&mut o))?;
            let wm = l.getf();
            let mut d = getd(p, l, true)?;
            let (hi, lo) = (l.getf(), l.getf());
            let (only, prune) = (l.geti() != 0, l.geti() > 0);
            let sigma = l.getf();
            l.geti();
            let nk = null_or_b(p, l)?;
            let r = match a.as_mut() {
                Some(a) => p.mri_3d_normalize(
                    Some(&mut o),
                    a,
                    wm,
                    dst(&mut d),
                    hi,
                    lo,
                    only,
                    prune,
                    sigma,
                    nk.as_ref(),
                    threads(),
                )?,
                None => p.mri_3d_normalize(
                    None,
                    &mut o,
                    wm,
                    dst(&mut d),
                    hi,
                    lo,
                    only,
                    prune,
                    sigma,
                    nk.as_ref(),
                    threads(),
                )?,
            };
            match &a {
                Some(a) => putres(l, r, a, Some(&o), &d),
                None => putres(l, r, &o, Some(&o), &d),
            }
        }
        "n3g" => {
            let mut a = getb(p, l)?;
            let mut b = null_or_b(p, l)?;
            getcp(p, l, &mut a)?;
            let wm = l.getf();
            let mut d = getd(p, l, false)?;
            let (hi, lo) = (l.getf(), l.getf());
            let only = l.geti() != 0;
            let sigma = l.getf();
            let nk = null_or_b(p, l)?;
            let r = p.mri_3d_gentle_normalize(
                &mut a,
                b.as_mut(),
                wm,
                dst(&mut d),
                hi,
                lo,
                only,
                sigma,
                nk.as_ref(),
                threads(),
            )?;
            putres(l, r, &a, None, &d);
            if !matches!(d, D::Src) {
                putv(l, Some(&a));
            }
        }
        "abc" => {
            let (mut a, mut b) = (getb(p, l)?, getb(p, l)?);
            let mut d = getd(p, l, true)?;
            let t = l.getf();
            let r = p.mri_apply_bias_correction(&mut a, &mut b, dst(&mut d), t)?;
            putres(l, r, &a, Some(&b), &d);
        }
        "hsl" => {
            let mut a = getb(p, l)?;
            let mut d = getd(p, l, false)?;
            let (s, wm) = (l.getf(), l.getf());
            let r = p.mri_normalize_high_signal(&mut a, dst(&mut d), s, wm, threads())?;
            putres(l, r, &a, None, &d);
        }
        "hsc" => {
            let mut a = getb(p, l)?;
            let mut k = null_or_b(p, l)?;
            let r = p.mri_norm_find_high_signal_points(&mut a, k.as_mut(), threads())?;
            putmade(l, Some(r), k, &a);
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// `null` or a B.
fn null_or_b(p: &mut Process, l: &mut Line) -> Result<Option<Mri>, Stop> {
    Ok(if l.take("null") {
        None
    } else {
        Some(getb(p, l)?)
    })
}

/// A control-point search's result: the volume it made, the given one, or none.
fn putmade(l: &mut Line, r: Option<Option<Mri>>, given: Option<Mri>, a: &Mri) {
    let d = given.map_or(D::New, |k| D::W(Box::new(k)));
    let r = match r {
        None => VolOut::Nothing,
        Some(Some(m)) => VolOut::New(m),
        Some(None) => VolOut::Given,
    };
    putres(l, r, a, None, &d);
}

/// CP: none, a file's text or a label's points.
fn getcp(p: &mut Process, l: &mut Line, m: &mut Mri) -> Result<(), Stop> {
    if l.take("none") {
        return Ok(());
    }
    if l.take("f") {
        let text = l.getx();
        std::fs::write("ctrl.dat", text).expect("a file of control points");
        let _ = std::fs::remove_file("control.edited.dat");
        let n = p.mri_3d_use_file_points(m, b"ctrl.dat")?;
        l.puti(n.into());
        let b = std::fs::read("control.edited.dat").unwrap_or_default();
        if b.is_empty() {
            l.out("nofile");
        } else {
            let key = b"written by";
            let end = b
                .windows(key.len())
                .position(|w| w == key)
                .unwrap_or(b.len());
            l.out(super::hexbytes(&b[..end]));
        }
        let _ = std::fs::remove_file("ctrl.dat");
        let _ = std::fs::remove_file("control.edited.dat");
        return Ok(());
    }
    l.take("l");
    let n = l.geti();
    let places = (0..n)
        .map(|_| LabelPoint {
            x: l.getf(),
            y: l.getf(),
            z: l.getf(),
            ..LabelPoint::default()
        })
        .collect();
    let label = Label {
        places,
        n_points: n,
        coords: coords::VOXEL,
        ..Label::default()
    };
    let n = p.mri_3d_use_label_points(m, &label)?;
    l.puti(n.into());
    Ok(())
}

/// A printed list of clusters.
fn putclusters(l: &mut Line, list: Option<&[Cluster]>, xyz: bool) {
    let Some(list) = list else {
        l.out("null");
        return;
    };
    l.puti(list.len() as i64);
    for c in list {
        l.puti(c.members.len() as i64);
        l.puti(c.max_member.into());
        l.putf(c.max_value);
        l.putf(c.voxel_size);
        for k in 0..3 {
            let b: Vec<u8> = c.members.iter().flat_map(|m| m[k].to_le_bytes()).collect();
            l.out(super::hexbytes(&b));
        }
        if xyz {
            for k in 0..3 {
                let b: Vec<u8> = c
                    .xyz
                    .iter()
                    .flatten()
                    .flat_map(|m| m[k].to_le_bytes())
                    .collect();
                l.out(super::hexbytes(&b));
            }
        }
    }
}

fn clusters(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let a = getb(p, l)?;
    let m = if l.take("null") {
        None
    } else {
        Some(getb(p, l)?)
    };
    let frame = l.geti();
    let (min, max) = (l.getf(), l.getf());
    let t = Threshold {
        min,
        max,
        sign: l.geti(),
    };
    let least = l.getf();
    let diagonal = l.geti() != 0;
    let mut x = None;
    if !l.take("null") {
        l.take("m");
        if let Some(mut m) = p.matrix_alloc(4, 4, 1)? {
            for i in 0..16 {
                m.set(i / 4 + 1, i % 4 + 1, l.getf());
            }
            x = Some(m);
        }
    }
    p.flush();
    let mut list = p.clusters(&a, frame, t, least, m.as_ref(), x.as_ref(), diagonal)?;
    p.flush();
    putclusters(l, Some(&list), x.is_some());
    while l.more() {
        let op = l.tok().to_owned();
        match op.as_str() {
            "pds" | "psz" => {
                let v = l.getf();
                let least = if op == "psz" { l.getf() } else { 0.0 };
                p.flush();
                let r = if op == "pds" {
                    p.clusters_prune_by_distance(&list, v)
                } else {
                    Some(p.clusters_prune_by_size(&list, v, least))
                };
                p.flush();
                l.puti(r.as_ref().map_or(0, |r| r.len() as i64));
                putclusters(l, r.as_deref(), x.is_some());
                if let Some(r) = r {
                    list = r;
                }
            }
            _ => {
                let t = if l.take("self") {
                    None
                } else {
                    Some(getb(p, l)?)
                };
                let (f, option) = (l.geti(), l.geti());
                p.flush();
                let r = p.clusters_to_volume(&list, t.as_ref().unwrap_or(&a), f, option)?;
                p.flush();
                putv(l, Some(&r));
            }
        }
    }
    Ok(())
}

/// A printed segmentation.
fn putseg(l: &mut Line, g: &Segmentation) {
    l.puti(g.nsegments.into());
    l.puti(g.max_segments.into());
    for s in g.segments.iter().take(g.nsegments.max(0) as usize) {
        l.putf(s.area);
        l.puti(s.voxels.len() as i64);
        l.puti(s.label.into());
        l.puti(s.found.into());
        for v in s.centroid {
            l.putf(v);
        }
        for v in s.bounds {
            l.puti(v.into());
        }
        l.puti(s.ignore.into());
        let b: Vec<u8> = s
            .voxels
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        l.out(super::hexbytes(&b));
    }
}

/// `self` or a B: the volume of an operation.
fn own_or(p: &mut Process, l: &mut Line) -> Result<Option<Mri>, Stop> {
    Ok(if l.take("self") {
        None
    } else {
        Some(getb(p, l)?)
    })
}

fn segments(p: &mut Process, l: &mut Line, largest: bool) -> Result<(), Stop> {
    let mut a = getb(p, l)?;
    let (lo, hi) = (l.getf(), l.getf());
    p.flush();
    let mut g = if largest {
        p.mri_max_segment(&a, lo, hi)?
    } else {
        p.mri_segment(&a, lo, hi)?
    };
    p.flush();
    while l.more() {
        let op = l.tok().to_owned();
        match op.as_str() {
            "dil" => {
                let b = own_or(p, l)?;
                p.mri_segment_dilate(&mut g, b.as_ref().unwrap_or(&a))?;
                l.puti(0);
            }
            "dth" => {
                let (b, t) = (own_or(p, l)?, own_or(p, l)?);
                let (lo, hi) = (l.geti(), l.geti());
                p.mri_segment_dilate_threshold(
                    &mut g,
                    b.as_ref().unwrap_or(&a),
                    t.as_ref().unwrap_or(&a),
                    lo,
                    hi,
                )?;
                l.puti(0);
            }
            "rms" => {
                let n = l.geti();
                g.remove_small(n);
                l.puti(0);
            }
            "ers" => {
                let mut b = own_or(p, l)?;
                let n = l.geti();
                let r = p.mri_erase_small_segments(&g, b.as_mut().unwrap_or(&mut a), n)?;
                l.puti(r.into());
                putv(l, Some(b.as_ref().unwrap_or(&a)));
            }
            "img" => {
                let s = l.geti();
                let mut d = getd(p, l, false)?;
                let r = p.mri_segment_to_image(&mut a, dst(&mut d), &g, s)?;
                putres(l, r, &a, None, &d);
            }
            "fil" => {
                let s = l.geti();
                let mut d = getd(p, l, false)?;
                let v = l.getf();
                let r = p.mri_segment_fill(&mut a, &g, s, dst(&mut d), v)?;
                putres(l, r, &a, None, &d);
            }
            "val" => {
                let s = l.geti();
                let v = l.getf();
                p.mri_set_segment_value(&mut a, &g, s, v)?;
                l.puti(0);
                putv(l, Some(&a));
            }
            "max" => l.puti(g.max_segment().into()),
            "mxn" => l.puti(g.max_segment_number().into()),
            "ign" => {
                let s = l.geti();
                if !g.ignore(s) {
                    l.out("noslot");
                }
            }
            "clr" => {
                g.clear_ignore_flags();
                l.puti(0);
            }
            "cmp" => {
                g.compact_segments();
                l.puti(0);
            }
            _ => putseg(l, &g),
        }
    }
    putseg(l, &g);
    Ok(())
}
