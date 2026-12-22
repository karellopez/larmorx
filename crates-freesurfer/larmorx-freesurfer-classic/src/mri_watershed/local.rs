// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The values of the tissues around the first surface (`mri_watershed/mri_watershed.cpp`):
//! `local_params` (5175-5699), `MRIScomputeCloserLabel` (5084-5144), `region_to_name` (5147-5171),
//! `AtlasToRegion` (5701-5757), `analyseCSF` (5761-5996), `analyseGM` (5998-6183), `lisse`
//! (6187-6217), `FindWM` (6219-6256), `findMaxIndex` and `findHalfMin` (11397-11435).
//!
//! Around every vertex the darkest value near the surface and its eight neighbours across the
//! normal are counted (the cerebrospinal fluid), then the values between the white matter and the
//! fluid along the normal (the grey matter); for the whole brain and, with the atlas, for each of
//! five regions (the cerebellum's and the cerebrum's halves, the rest). Lines fitted to the
//! histograms' flanks give the bounds.
//!
//! What FreeSurfer reads or writes beyond its tables:
//! - **FS-1660** (memory never written): the counts printed as `nb` start from what the stack
//!   held (`int n[6]`); 0 here in both modes (0 in the recorded runs too), not noted.
//! - **FS-1661** (outside the tables): `MRIScomputeCloserLabel` keeps `AtlasToRegion`'s -1 (a
//!   voxel outside the atlas's prior grid or without a label) as the vertex's region. Its counts
//!   go below the fluid's table (below the stack's end: no effect), its grey matter counts into
//!   the last region's fluid table, its bounds are the entries before each table, and each count
//!   adds one unit in the last place to the `z` of the vertex's second axis (`n[-1]` is `n2[2]`
//!   in the official build). By default a voxel without a region is passed over, as one in no
//!   named region is; `reproduce` does what the official build does.
//! - **FS-1662** (outside the tables): with a fluid value of 0 or 1 the five values around it
//!   start below the tables: in `reproduce` the entries FreeSurfer reads (the table before, or 0
//!   for memory whose contents are not defined); by default they count as 0.
//! - **FS-1663** (0/0): a region without fluid counts around the fluid's value makes the fluid's
//!   share of the grey matter's histogram 0/0, and every count becomes 2^63. By default nothing
//!   is subtracted then.

use std::io::Write;

use larmorx_core::defects::{FS_1661, FS_1662, FS_1663};
use larmorx_freesurfer_core::affine::AffineMatrix;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_gca::gca::{Gca, gca_source_voxel_to_prior, voxel_to_prior_matrix};
use larmorx_freesurfer_gca::transform::Transform;
use larmorx_freesurfer_volume::cma::{is_brain, is_cerebellar_gm, is_cerebellar_wm};

use super::geom::{NORMAL_PROBLEM, ToVox, cvt, cvt_ulong, find_normal, nverts};
use super::main::{Run, error};
use super::types::{MriVariables, StripParms};

/// The regions: the whole brain, the cerebellum's right and left halves, the cerebrum's, the
/// rest.
pub const GLOBAL: usize = 0;
pub const RIGHT_CER: i32 = 1;
pub const LEFT_CER: i32 = 2;
pub const RIGHT_BRAIN: i32 = 3;
pub const LEFT_BRAIN: i32 = 4;
pub const OTHER: i32 = 5;

/// `ninside - 4`: how far inside the white matter is looked for.
const DEEP: i32 = 26;

/// `region_to_name(label)`.
pub fn region_to_name(label: usize) -> &'static str {
    match label {
        0 => "  GLOBAL   ",
        1 => " RIGHT_CER ",
        2 => " LEFT_CER  ",
        3 => "RIGHT_BRAIN",
        4 => "LEFT_BRAIN ",
        5 => "   OTHER   ",
        _ => "  UNKNOWN  ",
    }
}

/// The region of an atlas label (`IS_CER`, `IS_RIGHT`, `IS_LEFT` of `mri_watershed.cpp`).
fn region_of(lab: i32) -> i32 {
    let middle =
        is_brain(lab) && matches!(lab, 14 | 15 | 16 | 21 | 22 | 23 | 24 | 72 | 77 | 80 | 85);
    let left = is_brain(lab) && !middle && (lab < 40 || matches!(lab, 73 | 75 | 78 | 81 | 83 | 96));
    let right = is_brain(lab) && !left && !middle;
    if is_cerebellar_wm(lab) || is_cerebellar_gm(lab) {
        if right { RIGHT_CER } else { LEFT_CER }
    } else if right {
        RIGHT_BRAIN
    } else if left {
        LEFT_BRAIN
    } else {
        OTHER
    }
}

/// `AtlasToRegion(i, j, k, parms, MRI_var)`: the region of the most probable label of the
/// voxel's prior (the first of the largest); -1 outside the prior grid or without a label.
fn atlas_to_region(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    tal: &AffineMatrix,
    transform: &mut Transform,
    p: [i32; 3],
) -> Result<i32, Fatal> {
    let (code, at) = gca_source_voxel_to_prior(g, r.out, r.err, r.env, gca, tal, transform, p)?;
    if code != 0 {
        return Ok(-1);
    }
    let Some(gcap) = gca.prior(at[0], at[1], at[2]) else {
        return Ok(-1);
    };
    if gcap.nlabels <= 0 {
        return Ok(-1);
    }
    let mut label = i32::from(gcap.labels[0]);
    let mut best = f64::from(gcap.priors[0]);
    for n in 1..gcap.nlabels as usize {
        let p = f64::from(gcap.priors[n]);
        if p > best {
            best = p;
            label = i32::from(gcap.labels[n]);
        }
    }
    Ok(region_of(label))
}

/// `MRIScomputeCloserLabel(parms, MRI_var)`: each vertex's region (`annotation`): the first named
/// one met going inside along the normal (blocks of four layers of three by three points, one
/// deeper each time, 26 of them), else [`OTHER`]. FS-1661: a point without a region.
pub fn compute_closer_label(
    g: &mut Globals,
    r: &mut Run,
    parms: &mut StripParms,
    v: &mut MriVariables,
    map: &ToVox,
    direction: &[[f32; 3]; 26],
) -> Result<(), Fatal> {
    let gca = parms.gca.as_ref().expect("the atlas");
    let transform = parms.transform.as_mut().expect("the atlas's transform");
    let tal = voxel_to_prior_matrix(gca, gca.mri_tal.as_ref().expect("GCAsetup made it"));
    let mut mris = v.mris.take().expect("the surface");
    let mut without = 0usize;
    for kv in 0..nverts(&mris) {
        let vx = mris.vertex(kv);
        let (p, n) = ([vx.x, vx.y, vx.z], [vx.nx, vx.ny, vx.nz]);
        let (n1, n2) =
            find_normal(n[0], n[1], n[2], direction).ok_or_else(|| error(r.out, NORMAL_PROBLEM))?;
        let mut annotation = 0;
        'inside: for h in 0..DEEP {
            for c in 0..4 {
                for a in -1i32..2 {
                    for b in -1i32..2 {
                        let q: [f32; 3] = std::array::from_fn(|i| {
                            p[i] - (h + c) as f32 * n[i] + a as f32 * n1[i] + b as f32 * n2[i]
                        });
                        let Some(at) = map.voxel(q[0], q[1], q[2]) else {
                            continue;
                        };
                        let label = atlas_to_region(g, r, gca, &tal, transform, at)?;
                        if label == -1 {
                            without += 1;
                            if r.corrects(g, "FS-1661") {
                                continue;
                            }
                        }
                        if label < OTHER {
                            annotation = label;
                            break 'inside;
                        }
                    }
                }
            }
        }
        mris.vertex_mut(kv).annotation = if annotation == 0 { OTHER } else { annotation };
    }
    v.mris = Some(mris);
    if without != 0 {
        g.notices.add(
            &FS_1661,
            "mri_watershed: points around the surface fall outside the atlas (the registration may \
             be wrong there): FreeSurfer gives their vertices the region -1 and reads and writes \
             beyond its tables",
        );
    }
    Ok(())
}

/// The histograms: the fluid's six tables of 256 counts, then the grey matter's six, one after
/// the other as the official build's stack holds them (`CSF_percent[6][256]`,
/// `int_percent[6][256]`), and the entry two places before the first: the official build keeps
/// `tab[4][9]` just before them, so its low four bytes are the last four values of the last
/// four layers tested for white matter (`tab[3][5..9]`), its high four never written (0 here); the
/// entry between is never written (0).
struct Hists(Vec<u64>, u64);

/// The first grey matter table in [`Hists`].
const GM: usize = 6;

impl Hists {
    fn table(&self, t: usize) -> &[u64] {
        &self.0[256 * t..256 * (t + 1)]
    }

    fn table_mut(&mut self, t: usize) -> &mut [u64] {
        &mut self.0[256 * t..256 * (t + 1)]
    }

    /// Entry `k` of table `t`; below 0 the entry before it in memory with `reproduce`, else 0
    /// (FS-1662).
    fn below(&self, g: &mut Globals, t: usize, k: i32) -> u64 {
        if (0..256).contains(&k) {
            return self.0[256 * t + k as usize];
        }
        low_values(g);
        if !g.notices.reproduce() {
            return 0;
        }
        match 256 * t as i64 + i64::from(k) {
            -2 => self.1,
            i => usize::try_from(i)
                .ok()
                .and_then(|i| self.0.get(i).copied())
                .unwrap_or(0),
        }
    }
}

/// FS-1662's notice.
fn low_values(g: &mut Globals) {
    g.notices.add(
        &FS_1662,
        "mri_watershed: the cerebrospinal fluid's value is 0 or 1: FreeSurfer reads the values \
         around it from before its tables",
    );
}

/// `lisse(tab)`: each count replaced by the mean of the five around it (each divided by 5 first,
/// whole numbers), written two places behind as the loop goes; the last two set to 0.
fn lisse(tab: &mut [u64]) {
    let mut p = 2usize;
    let mut tmp = [0u64; 3];
    for k in 2..254 {
        let mut buff = 0u64;
        for n in 0..5 {
            buff = buff.wrapping_add(tab[k - 2 + n] / 5);
        }
        tmp[p] = buff;
        p = (p + 1) % 3;
        tab[k - 2] = tmp[p];
    }
    p = (p + 1) % 3;
    tab[252] = tmp[p];
    p = (p + 1) % 3;
    tab[253] = tmp[p];
    tab[254] = 0;
    tab[255] = 0;
}

/// `findMaxIndex(tab)`: the first place of the largest count (0 when all are 0).
fn find_max_index(tab: &[u64]) -> i32 {
    let (mut best, mut at) = (0u64, 0);
    for (k, &b) in tab.iter().enumerate() {
        if b > best {
            best = b;
            at = k as i32;
        }
    }
    at
}

/// `findHalfMin(tab, maxIndex)`: how far below `max` the counts stay at half its count or more
/// (0 when `max` is 0).
fn find_half_min(tab: &[u64], max: i32) -> i32 {
    let mut half = 0;
    let mut n = max;
    while n > 0 {
        if tab[n as usize] >= tab[max as usize] / 2 {
            half = n;
        } else {
            break;
        }
        n -= 1;
    }
    half
}

/// The least-squares line through `(k, y(k))` for `k` in `lo..=hi` as FreeSurfer sums it, `n` its
/// number of points: `(a, b)` of `y = a k + b`, in `float`.
fn line(lo: i32, hi: i32, n: i32, mut add: impl FnMut(&mut f32, &mut f32, i32)) -> (f32, f32) {
    let (mut sxy, mut sx, mut sy, mut sxx) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for k in lo..=hi {
        add(&mut sxy, &mut sy, k);
        sx += k as f32;
        sxx += (k.wrapping_mul(k)) as f32;
    }
    let n = n as f32;
    let a = (n * sxy - sy * sx) / (n * sxx - sx * sx);
    let b = -(a * sx - sy) / n;
    (a, b)
}

/// Whether a slope serves (`!(DZERO(a) || !isfinite(a))`).
fn slope_ok(a: f32) -> bool {
    !(f64::from(a.abs()) < 1e-15 || !a.is_finite())
}

/// `ERROR<n>: mri_watershed::analyseCSF - <k> outside array bounds`, status 1.
fn outside(r: &mut Run, n: i32, name: &str, extra: &str) -> Fatal {
    let _ = writeln!(
        r.err,
        "ERROR{n}: mri_watershed::analyseCSF - {name} outside array bounds{extra}"
    );
    Fatal::Exit(1)
}

/// `analyseCSF(CSF_percent, MRI_var, i)`: region `i`'s fluid: its value (the largest count under
/// three times the current value), its half maximum, its least and largest values (each from a
/// line through the flank), then the counts past the largest cleared.
fn analyse_csf(
    r: &mut Run,
    csf_percent: &mut [u64],
    v: &mut MriVariables,
    i: usize,
) -> Result<(), Fatal> {
    let tp = v.csf_intensity;
    let end = tp.wrapping_mul(3);
    lisse(csf_percent);
    let t = csf_percent;
    let mut csf = 0;
    let mut tmp = 0.0f32;
    for k in 0..end {
        if k >= 256 {
            return Err(outside(r, 2, "k", ""));
        }
        let buff = t[k as usize] as f32;
        if tmp < buff {
            tmp = buff;
            csf = k;
        }
    }
    for n in csf..end {
        if n >= 256 {
            return Err(outside(r, 3, "n", ""));
        }
        if t[n as usize] >= t[csf as usize] / 2 {
            v.csf_half_max[i] = n;
        } else {
            break;
        }
    }
    let k = v.csf_half_max[i];
    for n in k..end {
        if n >= 256 {
            return Err(outside(r, 5, "n", ""));
        }
        if t[n as usize] >= t[k as usize] / 2 {
            if n + 2 >= 256 {
                let _ = write!(r.out, "\n Problem with CSF_MAX\n");
            } else {
                v.csf_max[i] = n + 2;
            }
        } else {
            break;
        }
    }
    v.csf_intens[i] = csf;
    let (lo, hi) = (csf, v.csf_max[i]);
    let (a, b) = line(lo, hi, hi - lo + 1, |sxy, sy, k| {
        *sxy += k as f32 * t[k as usize] as f32;
        *sy += t[k as usize] as f32;
    });
    if slope_ok(a) {
        let new_max = cvt(f64::from(-b / a));
        if (0..256).contains(&new_max) {
            v.csf_max[i] = new_max;
        } else {
            let _ = write!(
                r.out,
                "\n (2) Problem with the least square interpolation for CSF_MAX"
            );
        }
    } else {
        let _ = write!(
            r.out,
            "\n Problem with the least square interpolation for CSF_MAX"
        );
    }
    for n in (0..=csf).rev() {
        if t[n as usize] >= t[csf as usize] / 10 {
            v.csf_min[i] = n - 1;
        } else {
            break;
        }
    }
    v.csf_min[i] = v.csf_min[i].max(0);
    let (lo, hi) = (v.csf_min[i], csf);
    let (a, b) = line(lo, hi, hi - lo + 1, |sxy, sy, k| {
        *sxy += k as f32 * t[k as usize] as f32;
        *sy += t[k as usize] as f32;
    });
    if slope_ok(a) {
        let q = -b / a;
        let m = if 0.0 >= q { 0.0 } else { q };
        v.csf_min[i] = cvt(f64::from(m + v.csf_min[i] as f32) / 2.0);
    } else {
        let _ = write!(
            r.out,
            "\n Problem with the least square interpolation for CSF_MIN"
        );
    }
    v.csf_min[i] = v.csf_min[i].max(0);
    let max = v.csf_max[i];
    let a = 1.0 / (max as f32 - end as f32);
    let b = 3.0 * tp as f32 / (end - max) as f32;
    for k in max..=end {
        if k >= 256 {
            return Err(outside(r, 11, "k", &format!(" (k={k})")));
        }
        let w = cvt_ulong(f64::from(a * k as f32 + b));
        t[k as usize] = t[k as usize].wrapping_mul(w);
    }
    for c in t.iter_mut().skip(max.max(end + 1).max(0) as usize) {
        *c = 0;
    }
    let _ = r.out.flush();
    Ok(())
}

/// The grey matter's counts `tab` without the fluid's share: 0 under the fluid's value; from it
/// on, less the fluid's count times `tmp / buff` (the two histograms' counts around the fluid's
/// value), at least 0. FS-1663: `buff` 0.
/// `corrected`: whether it is.
fn subtract_csf(
    g: &mut Globals,
    corrected: bool,
    tab: &mut [u64],
    csf: &[u64],
    at: i32,
    tmp: f32,
    buff: f32,
) {
    let from = at.clamp(0, 256) as usize;
    tab[..from].fill(0);
    if buff == 0.0 {
        g.notices.add(
            &FS_1663,
            "mri_watershed: a region without counts around the cerebrospinal fluid's value: \
             FreeSurfer divides 0 by 0 and every count of its grey matter becomes 2^63",
        );
        if corrected {
            return;
        }
    }
    for (t, &c) in tab.iter_mut().zip(csf).skip(from) {
        let e = *t as f32 - tmp * c as f32 / buff;
        *t = cvt_ulong(f64::from(if 0.0 >= e { 0.0 } else { e }));
    }
}

/// `analyseGM(CSF_percent, int_percent, MRI_var, i)`: region `i`'s grey matter: its value and its
/// least one, first from the basins' histogram (`gmnumber`, which each region's call smooths and
/// clears again), then from its product with the region's own histogram. A line that does not
/// serve leaves the first's value, after its message.
fn analyse_gm(g: &mut Globals, r: &mut Run, hists: &mut Hists, v: &mut MriVariables, i: usize) {
    let at = v.csf_intensity;
    lisse(hists.table_mut(GM + i));
    let (mut tmp, mut buff) = (0.0f32, 0.0f32);
    for k in -2..3 {
        tmp += hists.below(g, GM + i, at + k) as f32;
    }
    for k in -2..3 {
        buff += hists.below(g, i, at + k) as f32;
    }
    let csf = hists.table(i).to_vec();
    let corrected = r.corrects(g, "FS-1663");
    subtract_csf(g, corrected, hists.table_mut(GM + i), &csf, at, tmp, buff);

    lisse(&mut v.gmnumber);
    let mut tmp = 0.0f32;
    for k in -2..3 {
        let k = at + k;
        tmp += if k >= 0 {
            v.gmnumber[k as usize] as f32
        } else {
            low_values(g);
            if g.notices.reproduce() && k == -1 {
                // the eight bytes before `gmnumber` in `MRI_variables`: `CSF_intensity` and four
                // bytes of padding (0)
                at as f32
            } else if g.notices.reproduce() {
                // the eight before them: `TRANSITION_intensity[4]` and `[5]`
                let w = (u64::from(v.transition_intensity[5] as u32) << 32)
                    | u64::from(v.transition_intensity[4] as u32);
                w as f32
            } else {
                0.0
            }
        };
    }
    // the fluid's counts around its value, summed again
    subtract_csf(g, corrected, &mut v.gmnumber, &csf, at, tmp, buff);

    let gmn = &mut v.gmnumber;
    let peak = find_max_index(gmn);
    v.gm_intensity[i] = peak;
    let half = find_half_min(gmn, peak);
    let (a, b) = line(half, peak, peak - half + 1, |sxy, sy, k| {
        *sxy += k as f32 * gmn[k as usize] as f32;
        *sy += gmn[k as usize] as f32;
    });
    let lower = |a: f32, b: f32| {
        let q = -b / a;
        cvt(f64::from(if 0.0 >= q { 0.0 } else { q }))
    };
    if slope_ok(a) {
        v.gm_min[i] = lower(a, b);
    } else {
        let _ = write!(
            r.out,
            "\n Problem with the least square interpolation in GM_MIN calculation."
        );
    }

    let mut tmp = 0.0f32;
    for &c in gmn.iter() {
        tmp += c as f32;
    }
    if tmp < 100_000.0 {
        gmn.fill(1);
    }
    let own = hists.table(GM + i);
    let tab: Vec<f64> = gmn
        .iter()
        .zip(own)
        .map(|(&a, &b)| a.wrapping_mul(b) as f64)
        .collect();
    let mut tmp = 0.0f32;
    for (k, &c) in tab.iter().enumerate().take(v.wm_min.max(0) as usize) {
        if c > f64::from(tmp) {
            v.gm_intensity[i] = k as i32;
            tmp = c as f32;
        }
    }
    let peak = v.gm_intensity[i];
    let mut gm_int = peak - 1;
    for k in (0..=peak).rev() {
        if tab[k as usize] >= tab[peak as usize] / 4.0 {
            gm_int = k - 1;
        } else {
            break;
        }
    }
    let gm_int = (3 * gm_int / 2 - peak / 2).max(0);
    let (a, b) = line(gm_int, peak, peak - gm_int + 1, |sxy, sy, k| {
        let y = tab[k as usize];
        *sxy = (f64::from(*sxy) + f64::from(k as f32) * y) as f32;
        *sy = (f64::from(*sy) + y) as f32;
    });
    if slope_ok(a) {
        v.gm_min[i] = lower(a, b);
    } else {
        let _ = write!(
            r.out,
            "\n (2) Problem with the least square interpolation in GM_MIN calculation."
        );
    }
    let _ = r.out.flush();
}

/// `FindWM(tab, MRI_var)`: whether four layers of nine values are white matter: their mean within
/// its bounds and their standard deviation at most its own.
fn find_wm(tab: &[[u8; 9]; 4], v: &MriVariables) -> bool {
    let mut mean = 0.0f32;
    for &x in tab.iter().flatten() {
        mean += f32::from(x);
    }
    mean /= 36.0;
    if mean < v.wm_min as f32 || mean > v.wm_max as f32 {
        return false;
    }
    let mut var = 0.0f32;
    for &x in tab.iter().flatten() {
        let d = f32::from(x) - mean;
        var += d * d;
    }
    (var / 36.0).sqrt() <= v.wm_variance as f32
}

/// `local_params(parms, MRI_var)`: the fluid's, the transition's and the grey matter's bounds,
/// for the whole brain and each region, from the values around the surface; printed as they are
/// first and after their adjustment for the surface's place (`-less`, `-more`).
///
/// The white matter's bounds are always widened by 10 and the fluid counted twice
/// (`couldn't find WM with original limits - expanding`): FreeSurfer tests for the white matter
/// before it looks for it (docs/findings/freesurfer-mri-watershed.md, kept: rule C).
pub fn local_params(
    g: &mut Globals,
    r: &mut Run,
    parms: &mut StripParms,
    v: &mut MriVariables,
    map: &ToVox,
    direction: &[[f32; 3]; 26],
) -> Result<(), Fatal> {
    let regions = parms.tregion == 1;
    let mut hists = Hists(vec![0; 256 * 12], 0);
    if regions {
        compute_closer_label(g, r, parms, v, map, direction)?;
    }
    let mris = v.mris.take().expect("the surface");
    let nv = nverts(&mris);
    let mut n = [0i32; 6];
    let mut axes: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(nv);
    let src = v.mri_src.take().expect("the source volume");
    let data = src.chunk.as_deref().expect("voxels");
    for pass in 0..2 {
        if pass == 1 {
            let _ = write!(
                r.out,
                "\n^^^^^^^^ couldn't find WM with original limits - expanding ^^^^^^\n"
            );
            v.wm_min -= 10;
            v.wm_max += 10;
        }
        for kv in 0..nv {
            let vx = mris.vertex(kv);
            let (p, nm, label) = ([vx.x, vx.y, vx.z], [vx.nx, vx.ny, vx.nz], vx.annotation);
            let (n1, mut n2) = if pass == 0 {
                let e = find_normal(nm[0], nm[1], nm[2], direction)
                    .ok_or_else(|| error(r.out, NORMAL_PROBLEM))?;
                axes.push(e);
                e
            } else {
                axes[kv]
            };
            let mut val = i32::from(v.imax);
            let mut rp = 0;
            for h in -2i32..2 {
                let q: [f32; 3] = std::array::from_fn(|i| p[i] - h as f32 * nm[i]);
                if let Some(b) = map.byte(data, q[0], q[1], q[2])
                    && val > i32::from(b)
                {
                    rp = h;
                    val = i32::from(b);
                }
            }
            if val >= v.csf_intensity.wrapping_mul(3) {
                continue;
            }
            for a in -1i32..2 {
                for b in -1i32..2 {
                    let q: [f32; 3] = std::array::from_fn(|i| {
                        p[i] - rp as f32 * nm[i] + a as f32 * n1[i] + b as f32 * n2[i]
                    });
                    let Some(x) = map.byte(data, q[0], q[1], q[2]) else {
                        continue;
                    };
                    let x = usize::from(x);
                    hists.0[x] += 1;
                    n[GLOBAL] += 1;
                    if regions {
                        if let Ok(t) = usize::try_from(label) {
                            hists.0[256 * t + x] += 1;
                            n[t] += 1;
                        } else {
                            // FS-1661, `reproduce`: the count is lost below the stack's end; the
                            // number of counts is the second axis' z
                            n2[2] = f32::from_bits(n2[2].to_bits().wrapping_add(1));
                        }
                    }
                }
            }
        }
    }
    if regions {
        for j in 0..6 {
            let sum = hists.table(j)[1..]
                .iter()
                .fold(0i32, |s, &c| s.wrapping_add(c as i32));
            if j == 0 && sum < 10 {
                return Err(error(r.out, "\n GLOBAL region of the brain empty !"));
            }
            if sum > 10 {
                analyse_csf(r, hists.table_mut(j), v, j)?;
            } else {
                v.csf_half_max[j] = v.csf_half_max[0];
                v.csf_max[j] = v.csf_max[0];
                v.csf_intens[j] = v.csf_intens[0];
                v.csf_min[j] = v.csf_min[0];
            }
        }
    } else {
        analyse_csf(r, hists.table_mut(GLOBAL), v, GLOBAL)?;
    }
    v.csf_intensity = v.csf_intens[GLOBAL];
    let printed = if regions { 6 } else { 1 };
    for (j, nb) in n.iter().enumerate().take(printed) {
        let _ = write!(
            r.out,
            "\n {}   CSF_MIN={}, CSF_intensity={}, CSF_MAX={} , nb = {nb}",
            region_to_name(j),
            v.csf_min[j],
            v.csf_intens[j],
            v.csf_max[j],
        );
    }
    // the member before each table, for the region -1 (FS-1661)
    let half_max = |v: &MriVariables, label: i32| {
        usize::try_from(label).map_or(v.csf_intens[5], |t| v.csf_half_max[t])
    };
    for (kv, &(n1, n2)) in axes.iter().enumerate() {
        let vx = mris.vertex(kv);
        let (p, nm, label) = ([vx.x, vx.y, vx.z], [vx.nx, vx.ny, vx.nz], vx.annotation);
        let point = |h: i32, a: i32, b: i32| -> [f32; 3] {
            std::array::from_fn(|i| p[i] - h as f32 * nm[i] + a as f32 * n1[i] + b as f32 * n2[i])
        };
        let line_at = |h: i32| -> Option<u8> {
            let q: [f32; 3] = std::array::from_fn(|i| p[i] - h as f32 * nm[i]);
            map.byte(data, q[0], q[1], q[2])
        };
        // the layers at depth d = h + c, read once each
        let mut layer = [[0u8; 9]; 30];
        let mut have = 0;
        let mut found = None;
        let mut deepest = 0;
        for h in 0..DEEP {
            deepest = h as usize;
            while have < h + 4 {
                for a in -1i32..2 {
                    for b in -1i32..2 {
                        let q = point(have, a, b);
                        layer[have as usize][(4 + 3 * a + b) as usize] =
                            map.byte(data, q[0], q[1], q[2]).unwrap_or(0);
                    }
                }
                have += 1;
            }
            let h0 = h as usize;
            let tab = [layer[h0], layer[h0 + 1], layer[h0 + 2], layer[h0 + 3]];
            if find_wm(&tab, v) {
                found = Some(h);
                break;
            }
        }
        let last = &layer[deepest + 3];
        hists.1 = u64::from(u32::from_le_bytes([last[5], last[6], last[7], last[8]]));
        let Some(mut h) = found else { continue };
        while h >= 0 {
            if line_at(h).is_some_and(|b| i32::from(b) < v.wm_min - v.wm_variance / 2) {
                break;
            }
            h -= 1;
        }
        let bound = if regions {
            half_max(v, label)
        } else {
            v.csf_half_max[0]
        };
        let mut c = h;
        while c >= 0 {
            if line_at(c).is_some_and(|b| i32::from(b) < bound) {
                break;
            }
            c -= 1;
        }
        while c < h {
            for a in -1i32..2 {
                for b in -1i32..2 {
                    let q = point(c, a, b);
                    let Some(x) = map.byte(data, q[0], q[1], q[2]) else {
                        continue;
                    };
                    let x = i32::from(x);
                    if x < v.wm_min - v.wm_variance / 2 && x > v.wm_min / 4 {
                        let x = x as usize;
                        hists.0[256 * GM + x] += 1;
                        if regions {
                            // the region -1: the last fluid table (FS-1661)
                            let t = usize::try_from(GM as i32 + label).unwrap_or(0);
                            hists.0[256 * t + x] += 1;
                        }
                    }
                }
            }
            c += 1;
        }
    }
    v.mris = Some(mris);
    v.mri_src = Some(src);

    if regions {
        for j in 0..6 {
            let sum = hists.table(GM + j)[1..]
                .iter()
                .fold(0i32, |s, &c| s.wrapping_add(c as i32));
            if j == 0 && sum < 10 {
                return Err(error(r.out, "\n GLOBAL region of the brain empty !"));
            }
            if sum > 10 {
                analyse_gm(g, r, &mut hists, v, j);
            } else {
                v.gm_intensity[j] = v.gm_intensity[0];
                v.gm_min[j] = v.gm_min[0];
            }
        }
    } else {
        analyse_gm(g, r, &mut hists, v, 0);
    }
    drop(hists);
    let _ = write!(
        r.out,
        "\n   \n                     CSF_MAX  TRANSITION  GM_MIN  GM"
    );
    for j in 0..6 {
        if parms.tregion == 0 && j == 1 {
            break;
        }
        settle(r, parms, v, j);
    }
    let _ = r.out.flush();
    Ok(())
}

/// The end of `local_params` for one region: the transition's value between the fluid's and the
/// grey matter's, then the bounds moved for the surface asked (the default, `-less`, `-more`) and
/// `-manual`'s values.
fn settle(r: &mut Run, parms: &StripParms, v: &mut MriVariables, j: usize) {
    let denom = v.csf_max[j] + v.gm_intensity[j] - v.gm_min[j] - v.csf_intens[j];
    if denom == 0 {
        let _ = write!(r.out, "\n Problem with MRI_var->TRANSITION_intensity\n");
        v.transition_intensity[j] = 0;
    } else {
        v.transition_intensity[j] = v.csf_intens[j]
            + (v.gm_intensity[j] - v.csf_intens[j])
                .wrapping_mul(v.csf_max[j] - v.csf_intens[j])
                .wrapping_div(denom);
    }
    let _ = write!(
        r.out,
        "\n  {}  \n  before analyzing :    {},      {},        {},   {}",
        region_to_name(j),
        v.csf_max[j],
        v.transition_intensity[j],
        v.gm_min[j],
        v.gm_intensity[j]
    );
    let (csf, wm_min) = (v.csf_intens[j], v.wm_min);
    let (mut csf_max, mut trans) = (v.csf_max[j], v.transition_intensity[j]);
    let (mut gm_min, mut gm, mut half) = (v.gm_min[j], v.gm_intensity[j], v.csf_half_max[j]);
    csf_max = trans.min(csf_max);
    gm_min = trans.max(gm_min).max(wm_min / 4);
    gm = gm.max(gm_min);
    match parms.skull_type {
        0 => {
            trans = (2 * gm_min + trans) / 3;
            half = (csf / 2 + csf_max.min(trans) / 2).min(half);
            if csf_max == trans {
                csf_max = (half + trans) / 2;
            }
            gm = (gm + 3 * trans) / 4;
        }
        -1 => {
            if gm_min == trans {
                trans = (3 * gm_min + gm) / 4;
                gm = (gm + gm_min) / 2;
            } else {
                trans = gm_min;
                gm = (gm + 2 * gm_min) / 3;
            }
            half = (csf / 2 + csf_max.min(trans) / 2).min(half);
            csf_max = (half + trans) / 2;
        }
        _ => {
            if gm_min == trans {
                trans = (csf + 3 * trans) / 4;
                gm = gm_min.min((gm + 3 * trans) / 4);
            } else {
                trans = (gm_min + trans) / 2;
                gm = (gm + 3 * trans) / 4;
            }
            half = ((csf + csf_max.min(trans)) / 2).min(half);
            if csf_max >= trans {
                csf_max = (half + trans) / 2;
            }
        }
    }
    (v.csf_max[j], v.transition_intensity[j]) = (csf_max, trans);
    (v.gm_min[j], v.gm_intensity[j], v.csf_half_max[j]) = (gm_min, gm, half);
    let _ = write!(
        r.out,
        "\n  after  analyzing :    {csf_max},      {trans},        {gm_min},   {gm}"
    );
    if parms.manual_params == 1 {
        let _ = write!(r.out, "\n      Modification of the parameters manually");
        v.csf_max[j] = parms.manual_csf_max;
        v.transition_intensity[j] = parms.manual_transition_intensity;
        v.gm_intensity[j] = parms.manual_gm_intensity;
        let _ = write!(
            r.out,
            "\n    after  analyzing :    {},      {},        {},   {}",
            v.csf_max[j], v.transition_intensity[j], v.gm_intensity[j], v.gm_min[j]
        );
    }
}
