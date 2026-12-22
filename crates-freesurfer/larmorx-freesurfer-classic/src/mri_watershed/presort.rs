// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The watershed's first steps (`mri_watershed/mri_watershed.cpp`): `AnalyzeT1Volume`
//! (1981-2041), `FindMainWmComponent` (2043-2108), `Allocation` (2115-2150), `calCSFIntensity`
//! (2156-2203), `calCOGMAX` (2206-2302), `calBrainRadius` (2305-2347), `Pre_CharSorting`
//! (2360-2932), `analyseWM` (2939-3102), `Decision` (3390-3430) and the histogram helpers
//! `findMaxIndex`, `findHalfMin`, `findHalfMax` (11353-11400). `DebugCurve` prints nothing in
//! the official build (`DEBUG_CURVE` and `OUTPUT_CURVES` are 0).
//!
//! The defects (`larmorx_core::defects`; `docs/findings/freesurfer-mri-watershed.md`):
//! - **FS-1650** (out of bounds): a brain radius estimate larger than the volume allows puts the
//!   cube of `Pre_CharSorting`'s white matter statistics partly outside the volume; FreeSurfer
//!   reads outside it. By default a clear error (status 1); `reproduce` the same, noted.
//! - **FS-1652** (out of bounds): a `-s` seed beyond the volume's size: FreeSurfer writes outside
//!   the volume and its basin table. By default a clear error (status 1); `reproduce` the same,
//!   noted.
//! - **FS-1653** (out of bounds): `analyseWM`'s low-side fit starting below the histogram reads
//!   before it; those bins are taken as 0 in both modes, noted.

use std::io::Write;

use larmorx_core::defects::{FS_1650, FS_1652, FS_1653};
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::{double_to_int_x86, note_glibc07};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::utils::get_memory_used;
use larmorx_freesurfer_filter::segment::mri_max_segment;
use larmorx_freesurfer_mri::mri::Mri;

use super::atlas::find_seed_prior;
use super::main::error;
use super::types::{Cell, MAX_INT, MriVariables, Next, StripParms, WM_CONST, create_basin_cell};
use super::vox::{idx, set_vox, vox};

/// `findMaxIndex(tab)`: the first index of the largest value above 0 (0 when none is).
pub fn find_max_index(tab: &[f64; 256]) -> i32 {
    let mut tmp = 0.0f64;
    let mut max_index = 0;
    for (k, &buff) in tab.iter().enumerate() {
        if buff > tmp {
            tmp = buff;
            max_index = k as i32;
        }
    }
    max_index
}

/// `findHalfMin(tab, maxIndex)`: going down from `maxIndex` (to 1), the last index whose value is
/// at least half the peak's.
pub fn find_half_min(tab: &[f64; 256], max_index: i32) -> i32 {
    let mut half_min = 0;
    let peak = tab[max_index as usize] / 2.0;
    let mut n = max_index;
    while n > 0 {
        if tab[n as usize] >= peak {
            half_min = n;
        } else {
            break;
        }
        n -= 1;
    }
    half_min
}

/// `findHalfMax(tab, maxIndex)`: going up from `maxIndex` (to 254), the last index whose value is
/// at least half the peak's.
pub fn find_half_max(tab: &[f64; 256], max_index: i32) -> i32 {
    let mut half_max = 0;
    let peak = tab[max_index as usize] / 2.0;
    let mut n = max_index;
    while n < 255 {
        if tab[n as usize] >= peak {
            half_max = n;
        } else {
            break;
        }
        n += 1;
    }
    half_max
}

/// `AnalyzeT1Volume(parms, MRI_var)`: a volume whose voxels of 110 (among those of 100 to 119,
/// two voxels in from the borders) are more than five times the others' mean count is a T1
/// volume; for a T1 volume the preflooding height 25 becomes 15 and `FindMainWmComponent` runs.
pub fn analyze_t1_volume(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    parms: &mut StripParms,
    v: &mut MriVariables,
    mri_orig: &Mri,
) -> Result<(), Fatal> {
    let mut t1number = [0i64; 20];
    {
        let src = v.src();
        let c = src.chunk.as_ref().expect("voxels");
        for k in 2..v.depth - 2 {
            for j in 2..v.height - 2 {
                for i in 2..v.width - 2 {
                    let b = c[idx(src, i, j, k)];
                    if b > 99 && b < 120 {
                        t1number[(b - 100) as usize] += 1;
                    }
                }
            }
        }
    }
    let mut average = 0.0f64;
    for (k, &n) in t1number.iter().enumerate() {
        if k != 10 {
            average += n as f64;
        }
    }
    average /= 19.0;
    if t1number[10] as f64 > 5.0 * average {
        parms.t1 = 1;
    }
    if parms.t1 != 0 {
        let _ = write!(out, "\n      T1-weighted MRI image");
        if parms.hpf == 25 {
            parms.hpf = 15;
            let _ = write!(
                out,
                "\n      modification of the preflooding height to {} percent",
                parms.hpf
            );
        }
        find_main_wm_component(g, out, err, v, mri_orig)?;
    }
    let _ = out.flush();
    Ok(())
}

/// `FindMainWmComponent(MRI_var)`: the count of the input's voxels of 110, then the largest
/// connected component of them (`MRImaxsegment`), kept as `T1Table`.
pub fn find_main_wm_component(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    v: &mut MriVariables,
    mri_orig: &Mri,
) -> Result<(), Fatal> {
    let _ = write!(out, "\n      Count how many 110 voxels are present : ");
    let mut wmcount = 0i32;
    {
        let c = mri_orig.chunk.as_ref().expect("voxels");
        for k in 0..mri_orig.vg.depth {
            for j in 0..mri_orig.vg.height {
                for i in 0..mri_orig.vg.width {
                    if i32::from(c[idx(mri_orig, i, j, k)]) == WM_CONST {
                        wmcount += 1;
                    }
                }
            }
        }
    }
    let _ = writeln!(out, " {wmcount}");
    let _ = out.flush();
    let _ = write!(out, "\n      Find the largest 110-component...");
    let mut heap = |e: &mut dyn Write| get_memory_used(e);
    let seg = mri_max_segment(
        g,
        out,
        err,
        mri_orig,
        WM_CONST as f32,
        WM_CONST as f32,
        &mut heap,
    )?;
    let _ = write!(
        out,
        "done\n      And identify it as the main brain basin..."
    );
    let mut maxarea: i64 = -1;
    let mut max: i32 = -1;
    for (k, s) in seg.segments.iter().enumerate() {
        if i64::from(s.nvoxels()) > maxarea {
            max = k as i32;
            maxarea = i64::from(s.nvoxels());
        }
    }
    let table: Vec<[u16; 3]> = if max >= 0 {
        seg.segments[max as usize]
            .voxels
            .iter()
            .take(maxarea.max(0) as usize)
            .map(|m| [m.x as u16, m.y as u16, m.z as u16])
            .collect()
    } else {
        Vec::new()
    };
    v.t1_table = Some(table);
    v.t1nbr = maxarea;
    let _ = write!(out, "done");
    let _ = write!(out, "\n      Main component: {maxarea} voxels");
    let _ = out.flush();
    Ok(())
}

/// `Allocation(MRI_var)`: the basin table (every cell type 0, `next` NULL) and the tables of 256
/// (`intbasin[k] = k`).
pub fn allocation(v: &mut MriVariables) {
    let n = v.width.max(0) as usize * v.height.max(0) as usize * v.depth.max(0) as usize;
    v.basin = vec![Cell::default(); n];
    for k in 0..256 {
        v.tabdim[k] = 0;
        v.sqrdim[k] = 0;
        v.count[k] = 0;
        v.intbasin[k] = k as u8;
        v.gmnumber[k] = 0;
    }
}

/// `calCSFIntensity(MRI_var)`: a tenth of the value below which 99.8 % of the non-zero voxels
/// (two in from the borders) lie, plus 1.
pub fn cal_csf_intensity(v: &mut MriVariables) {
    let mut intensity_percent = [0.0f64; 256];
    let mut n = 0i32;
    {
        let src = v.src();
        let c = src.chunk.as_ref().expect("voxels");
        for k in 2..v.depth - 2 {
            for j in 2..v.height - 2 {
                for i in 2..v.width - 2 {
                    let b = c[idx(src, i, j, k)];
                    if b != 0 {
                        n += 1;
                        intensity_percent[b as usize] += 1.0;
                    }
                }
            }
        }
    }
    for k in 1..256 {
        intensity_percent[k] += intensity_percent[k - 1];
        if intensity_percent[k] * 100.0 <= 99.8 * f64::from(n) {
            v.csf_intensity = k as i32 / 10 + 1;
        }
    }
}

/// `calCOGMAX(MRI_var, parms, &x, &y, &z)`: the centre of gravity of the voxels above the CSF
/// value (of the voxels of 110 for a T1 volume), its rounded voxel, and `Imax`.
pub fn cal_cog_max(
    out: &mut dyn Write,
    v: &mut MriVariables,
    parms: &StripParms,
) -> Result<(i32, i32, i32), Fatal> {
    let mut intensity_percent = [0.0f64; 256];
    let t1 = parms.t1;
    let mut n = 0i32;
    let mut m = 0i32;
    let (mut xc, mut yc, mut zc) = (0.0f64, 0.0f64, 0.0f64);
    {
        let src = v.src();
        let c = src.chunk.as_ref().expect("voxels");
        for k in 2..v.depth - 2 {
            for j in 2..v.height - 2 {
                for i in 2..v.width - 2 {
                    let b = c[idx(src, i, j, k)];
                    if i32::from(b) > v.csf_intensity {
                        n += 1;
                        intensity_percent[b as usize] += 1.0;
                        if t1 == 0 || b == 110 {
                            xc += f64::from(i);
                            yc += f64::from(j);
                            zc += f64::from(k);
                            m += 1;
                        }
                    }
                }
            }
        }
    }
    if m <= 100 {
        if t1 == 0 {
            return Err(error(out, "\n Problem in the COG calculation "));
        }
        return Err(error(
            out,
            "\nProblem in the COG calculation:\nT1.mgz may not contain properly normalized \
             white-matter.\nConfirm that T1.mgz has enough white-matter voxels of value 110.\nIf \
             white-matter contains few if any voxels of value 110,\ntry adding wm control-points \
             to nu.mgz, and re-run recon-all.\n",
        ));
    }
    v.x_cog = xc / f64::from(m);
    v.y_cog = yc / f64::from(m);
    v.z_cog = zc / f64::from(m);
    let x = (v.x_cog + 0.5) as i32;
    let y = (v.y_cog + 0.5) as i32;
    let z = (v.z_cog + 0.5) as i32;
    v.imax = 0;
    // `n * MAX_INT` is an `int` product
    let limit = f64::from(n.wrapping_mul(MAX_INT as i32));
    for k in 1..256 {
        intensity_percent[k] += intensity_percent[k - 1];
        if intensity_percent[k] * 100.0 <= limit {
            v.imax = k as u8;
        }
    }
    Ok((x, y, z))
}

/// `calBrainRadius(MRI_var)`: the voxels at `Imax` or above lowered to `Imax - 1` (as a byte),
/// the histogram of the non-zero voxels (`tabdim`), and the root mean square distance to the
/// centre of the voxels above the CSF value.
pub fn cal_brain_radius(out: &mut dyn Write, v: &mut MriVariables) -> Result<(), Fatal> {
    let mut m = 0i32;
    let mut rad = 0.0f64;
    let imax = v.imax;
    let csf = v.csf_intensity;
    let (xc, yc, zc) = (v.x_cog, v.y_cog, v.z_cog);
    let (w, h, d) = (v.width, v.height, v.depth);
    let mut tabdim = std::mem::take(&mut v.tabdim);
    {
        let src = v.mri_src.as_mut().expect("mri_src is set");
        for k in 2..d - 2 {
            for j in 2..h - 2 {
                for i in 2..w - 2 {
                    let o = idx(src, i, j, k);
                    let c = src.chunk.as_mut().expect("voxels");
                    if c[o] >= imax {
                        c[o] = (i32::from(imax) - 1) as u8;
                    }
                    let b = c[o];
                    if b != 0 {
                        tabdim[b as usize] = tabdim[b as usize].wrapping_add(1);
                    }
                    if i32::from(b) > csf {
                        m += 1;
                        let di = f64::from(i) - xc;
                        let dj = f64::from(j) - yc;
                        let dk = f64::from(k) - zc;
                        rad += di * di + dj * dj + dk * dk;
                    }
                }
            }
        }
    }
    v.tabdim = tabdim;
    if m == 0 {
        return Err(error(out, "\n Problem with the radius calculation "));
    }
    v.rad_brain = (rad / f64::from(m)).sqrt();
    Ok(())
}

/// `int(x)` of a `double` (x86-64's `cvttsd2si`, FS-17 beyond `int`).
fn int_of(g: &mut Globals, x: f64, what: &str) -> i32 {
    if x.is_finite() && x > -2147483649.0 && x < 2147483648.0 {
        x as i32
    } else {
        float_to_int(g, x, what)
    }
}

/// `analyseWM(tab, MRI_var)`: the white matter's peak, half-height bounds and the least-squares
/// line fits that give `WM_MAX` and `WM_MIN`.
pub fn analyse_wm(
    g: &mut Globals,
    out: &mut dyn Write,
    tab: &mut [f64; 256],
    v: &mut MriVariables,
) -> Result<(), Fatal> {
    if v.decision != 0 {
        // (int) MIN(WM_MAX * scale, 256): a `float` product compared with 256
        let p = v.wm_max as f32 * v.scale;
        let start = if p < 256.0 {
            int_of(g, f64::from(p), "analyseWM")
        } else {
            256
        };
        for k in start.max(0)..256 {
            tab[k as usize] = 0.0;
        }
    }
    v.wm_intensity = find_max_index(tab);
    if v.wm_intensity > 240 {
        return Err(error(
            out,
            "\nw=White Matter =Intensity too high (>240)...valid input ?",
        ));
    }
    v.wm_half_min = find_half_min(tab, v.wm_intensity);
    if v.wm_half_min == 1 {
        return Err(error(out, "\n WM_HALF_MIN was too low.(1)"));
    }
    let mut mean = 0.0f64;
    for &t in tab.iter().take(v.wm_half_min.max(0) as usize) {
        mean += t;
    }
    mean /= f64::from(v.wm_half_min);
    for t in tab.iter_mut() {
        let d = *t - mean;
        *t = if 0.0 >= d { 0.0 } else { d };
    }
    v.wm_half_max = find_half_max(tab, v.wm_intensity);
    if v.wm_half_max == 254 {
        return Err(error(out, "\n WM_HALF_MAX was too high (254)"));
    }
    let k = v.wm_half_max;
    let third = tab[k as usize] / 3.0;
    let mut n = k;
    while n < 255 {
        if tab[n as usize] >= third {
            v.wm_max = n;
        } else {
            break;
        }
        n += 1;
    }
    if v.wm_max == 254 {
        return Err(error(out, "\n WM_MAX was too high (254)"));
    }
    if v.wm_intensity < v.wm_max {
        v.wm_max += 1;
        let (a, b) = fit(g, tab, v.wm_intensity, v.wm_max);
        if a.abs() < 1e-15 || !a.is_finite() {
            return Err(error(
                out,
                "\n Interpolation problem in the white matter curve analysis\n",
            ));
        }
        v.wm_max = int_of(g, -b / a, "analyseWM");
    }
    let k = v.wm_intensity;
    let half = tab[k as usize] / 2.0;
    let mut n = k;
    while n > 1 {
        if tab[n as usize] >= half {
            v.wm_half_min = n;
        } else {
            break;
        }
        n -= 1;
    }
    if v.wm_half_min == 2 {
        return Err(error(out, "\n Problem with WM_HALF_MIN too small"));
    }
    let k = v.wm_half_min;
    let half = bin(g, tab, k) / 2.0;
    let mut n = k;
    while n >= 1 {
        if bin(g, tab, n) >= half {
            v.wm_min = n - 1;
        } else {
            break;
        }
        n -= 1;
    }
    if v.wm_min == 2 {
        return Err(error(out, "\n Problem with WM_MIN too small"));
    }
    if v.wm_intensity > v.wm_min {
        v.wm_min = 3 * v.wm_min / 2 - v.wm_intensity / 2;
        let (a, b) = fit(g, tab, v.wm_min, v.wm_intensity);
        if a.abs() < 1e-15 || !a.is_finite() {
            return Err(error(
                out,
                "\n Interpolation problem in the white matter analysis",
            ));
        }
        let x = -b / a;
        v.wm_min = int_of(g, if 0.0 >= x { 0.0 } else { x }, "analyseWM");
    }
    let _ = out.flush();
    Ok(())
}

/// `tab[k]`, 0 outside the 256 bins (FS-1653: FreeSurfer reads past the table).
fn bin(g: &mut Globals, tab: &[f64; 256], k: i32) -> f64 {
    if (0..256).contains(&k) {
        return tab[k as usize];
    }
    g.notices.add(
        &FS_1653,
        format!(
            "mri_watershed: the white matter histogram's fit reads its bin {k}, outside the 256 \
             bins: FreeSurfer reads the memory beside the table (taken as 0)"
        ),
    );
    0.0
}

/// The least-squares line through `(k, tab[k])` for `k` in `[lo, hi]`: its slope `a` and
/// intercept `b`, in FreeSurfer's order of operations.
fn fit(g: &mut Globals, tab: &[f64; 256], lo: i32, hi: i32) -> (f64, f64) {
    let n = hi - lo + 1;
    let (mut sxy, mut sx, mut sy, mut sxx) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for k in lo..=hi {
        let t = bin(g, tab, k);
        sxy += f64::from(k as f32) * t;
        sx += f64::from(k);
        sy += t;
        sxx += f64::from(k.wrapping_mul(k));
    }
    let nf = f64::from(n);
    let a = (nf * sxy - sy * sx) / (nf * sxx - sx * sx);
    let b = -(a * sx - sy) / nf;
    (a, b)
}

/// `Decision(parms, MRI_var)`: 1 when the white matter is bright enough (`WM_intensity +
/// WM_VARIANCE >= 80`); else the volume scaled so that `WM_MAX` becomes 160 and
/// `Pre_CharSorting` again (its result), or -1 when the scale is already 1 (within 0.1 %).
pub fn decision(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    parms: &mut StripParms,
    v: &mut MriVariables,
) -> Result<i32, Fatal> {
    if v.wm_intensity + v.wm_variance >= 80 {
        return Ok(1);
    }
    let scale = 160.0 / f64::from(v.wm_max);
    if (scale - 1.0).abs() < 0.001 {
        return Ok(-1);
    }
    v.decision = 1;
    v.scale = scale as f32;
    {
        let src = v.src_mut();
        let c = src.chunk.as_mut().expect("voxels");
        // every voxel of frame 0 (the loops of FreeSurfer, in its order)
        let n = (src.vg.width as usize) * (src.vg.height as usize) * (src.vg.depth as usize);
        let row = src.vox_per_row as usize;
        let w = src.vg.width as usize;
        for (r, chunk_row) in c[..n / w.max(1) * row].chunks_mut(row).enumerate() {
            let _ = r;
            for b in chunk_row[..w].iter_mut() {
                let p = scale * f64::from(*b);
                let m = if 255.0 < p { 255.0 } else { p };
                *b = double_to_int_x86(m) as u16 as u8;
            }
        }
    }
    let _ = write!(out, "\nmean intensity too low !");
    let _ = write!(
        out,
        "\nModification of the image: intensity*{}",
        larmorx_core::cfmt::f(scale, 2)
    );
    for k in 0..256 {
        v.tabdim[k] = 0;
        v.sqrdim[k] = 0;
        v.count[k] = 0;
        v.intbasin[k] = k as u8;
        v.gmnumber[k] = 0;
    }
    pre_char_sorting(g, out, err, parms, v)
}

/// `Pre_CharSorting(parms, MRI_var)`: the CSF value, the centre, `Imax`, the radius, the white
/// matter's statistics in a cube around the centre, the global minimum (the white matter voxel of
/// least local variance, set to `Imax` as basin type 3) and the seeds (the atlas's and `-s`'s,
/// joined to it). 0, or -1 when the white matter is darker than the CSF or cannot be scaled.
pub fn pre_char_sorting(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    parms: &mut StripParms,
    v: &mut MriVariables,
) -> Result<i32, Fatal> {
    cal_csf_intensity(v);
    let (mut x, mut y, mut z) = cal_cog_max(out, v, parms)?;
    cal_brain_radius(out, v)?;
    let mut r = (v.rad_brain / 2.0) as i32;
    let _ = write!(
        out,
        "\n      first estimation of the COG coord: x={} y={} z={} r={}",
        v.x_cog as i32, v.y_cog as i32, v.z_cog as i32, v.rad_brain as i32
    );
    if parms.cx != -1 {
        v.x_cog = f64::from(parms.cx);
        v.y_cog = f64::from(parms.cy);
        v.z_cog = f64::from(parms.cz);
        let _ = write!(
            out,
            "\n      modification of the brain COG: x={} y={} z={}",
            v.x_cog as i32, v.y_cog as i32, v.z_cog as i32
        );
        x = (v.x_cog + 0.5) as i32;
        y = (v.y_cog + 0.5) as i32;
        z = (v.z_cog + 0.5) as i32;
    }
    if parms.rb != -1 {
        v.rad_brain = f64::from(parms.rb);
        r = (v.rad_brain / 2.0) as i32;
        let _ = write!(
            out,
            "\n      modification of the brain radius to {}",
            v.rad_brain as i32
        );
    }
    let libm = Libm::new(g.mode());
    v.estimated_size = (4.19 * libm.pow(v.rad_brain, 3.0)) as u64;
    note_glibc07(g, &libm, "pow");
    let _ = write!(
        out,
        "\n      first estimation of the main basin volume: {} voxels",
        v.estimated_size as i64
    );
    let mint = v.width.min(v.height.min(v.width));
    if 20 * r >= mint * 9 {
        let _ = write!(out, "\n main radius too high");
    }
    let _ = out.flush();

    // the cube: side 2r (r half the radius), placed around the centre (shifted up for the neck)
    let side = (2 * r).max(0) as usize;
    let mut xmin = 2.max(x - r - 1);
    let xmax = (v.width - 2).min(xmin + 2 * r);
    xmin = xmax - 2 * r;
    let mut ymin = 2.max(y - 2 * r - 1);
    let ymax = (v.height - 2).min(ymin + 2 * r);
    ymin = ymax - 2 * r;
    let mut zmin = 2.max(z - r - 1);
    let zmax = (v.depth - 2).min(zmin + 2 * r);
    zmin = zmax - 2 * r;
    if xmin < 0 || ymin < 0 || zmin < 0 {
        g.notices.add(
            &FS_1650,
            format!(
                "mri_watershed: the white matter cube of side {side} (from the brain radius {}) \
                 starts outside the volume ({xmin}, {ymin}, {zmin}): FreeSurfer reads outside it",
                v.rad_brain as i32
            ),
        );
        return Err(error(
            out,
            "\n the brain radius is too large for the volume's size (use -r)",
        ));
    }
    let at = |k: usize, j: usize, i: usize| (k * side + j) * side + i;
    let mut mean_val = vec![0.0f32; side * side * side];
    let mut var_val = vec![0.0f32; side * side * side];
    let mut mean_var = vec![0.0f32; side * side * side];
    let mut number = [0u64; 256];
    let mut intensity_percent = [0.0f64; 256];
    let csf2 = 2 * v.csf_intensity;
    let imax1 = i32::from(v.imax) - 1;
    {
        let src = v.src();
        let c = src.chunk.as_ref().expect("voxels");
        for k in zmin..zmax {
            for j in ymin..ymax {
                let mut rows = [[0usize; 3]; 3];
                for (u, ru) in rows.iter_mut().enumerate() {
                    for (w, rv) in ru.iter_mut().enumerate() {
                        *rv = idx(src, xmin, j + u as i32, k + w as i32);
                    }
                }
                for i in xmin..xmax {
                    let off = (i - xmin) as usize;
                    let mut mean = 0.0f32;
                    for ru in &rows {
                        for &rv in ru {
                            for n in 0..3 {
                                mean += f32::from(c[rv + off + n]);
                            }
                        }
                    }
                    mean /= 27.0;
                    let p = at((k - zmin) as usize, (j - ymin) as usize, off);
                    mean_val[p] = mean;
                    if mean > csf2 as f32 && mean < imax1 as f32 {
                        let mut var = 0.0f32;
                        for ru in &rows {
                            for &rv in ru {
                                for n in 0..3 {
                                    let d = f32::from(c[rv + off + n]) - mean;
                                    var += d * d;
                                }
                            }
                        }
                        var /= 27.0;
                        var_val[p] = var;
                    } else {
                        var_val[p] = 1000.0;
                    }
                }
            }
        }
    }
    let r2 = side as i32;
    let mut min = 1000.0f32;
    let mut max = 0.0f32;
    let mut wmint: u64 = 0;
    let mut wmnb: u64 = 0;
    for k in 0..r2 {
        for j in 0..r2 {
            for i in 0..r2 {
                let mean;
                let border = i == 0 || j == 0 || k == 0 || i == r2 - 1 || j == r2 - 1 || k == r2 - 1;
                if border {
                    mean = 1000.0f32;
                } else {
                    let mut m = 0.0f32;
                    for u in -1..2 {
                        for w in -1..2 {
                            for n in -1..2 {
                                m += var_val[at(
                                    (k + u) as usize,
                                    (j + w) as usize,
                                    (i + n) as usize,
                                )];
                            }
                        }
                    }
                    m /= 27.0;
                    mean = m;
                    let mv = mean_val[at(k as usize, j as usize, i as usize)];
                    let bin = (f64::from(mv) + 0.5) as i32;
                    if min >= mean {
                        min = mean;
                        if mean == 0.0 {
                            wmint = wmint.wrapping_add(bin as i64 as u64);
                            wmnb += 1;
                        }
                    }
                    if max < mean {
                        max = mean;
                    }
                    number[bin as usize] += 1;
                    intensity_percent[bin as usize] +=
                        f64::from(var_val[at(k as usize, j as usize, i as usize)]);
                }
                mean_var[at(k as usize, j as usize, i as usize)] = mean;
            }
        }
    }
    if wmnb != 0 {
        wmint /= wmnb;
    }
    for k in 0..256 {
        if number[k] < 100 {
            intensity_percent[k] = 0.0;
        } else {
            intensity_percent[k] = (number[k].wrapping_mul(number[k])) as f64 / intensity_percent[k];
        }
    }

    let set_t1 = |v: &mut MriVariables| {
        v.wm_intensity = WM_CONST;
        v.wm_half_max = WM_CONST;
        v.wm_half_min = WM_CONST;
        v.wm_variance = 5;
        v.wm_max = WM_CONST;
        v.wm_min = WM_CONST;
    };
    if parms.t1 != 0 {
        set_t1(v);
    } else {
        analyse_wm(g, out, &mut intensity_percent, v)?;
    }
    if v.wm_intensity < v.csf_intensity {
        let stars = "***********************************************\n";
        let _ = write!(
            out,
            "\n\n\n\n*******************************************\n{stars}{stars}White matter \
             intensity {} is lower than CSF intensity {}.\nPlease examine input images.  Will \
             terminate ...\n{stars}{stars}{stars}",
            v.wm_intensity, v.csf_intensity
        );
        return Ok(-1);
    }
    let mut m = 0i32;
    v.wm_variance = 0;
    let mut n = v.wm_half_min;
    while n <= v.wm_half_max {
        m += 1;
        let q = number[n as usize] as f64 / intensity_percent[n as usize];
        v.wm_variance = v.wm_variance.wrapping_add(int_of(g, q, "Pre_CharSorting"));
        n += 1;
    }
    if m == 0 {
        return Err(error(out, "\n Problem with the variance calculation "));
    }
    v.wm_variance = int_of(
        g,
        f64::from(v.wm_variance.wrapping_div(m)).sqrt(),
        "Pre_CharSorting",
    );
    v.wm_min = (v.wm_min + v.wm_variance) / 2;
    if v.wm_min <= v.wm_half_min - 3 * v.wm_variance / 2 {
        v.wm_min = v.wm_half_min - 3 * v.wm_variance / 2;
    }
    if parms.t1 != 0 {
        set_t1(v);
    }
    if f64::from(v.wm_intensity - WM_CONST).abs() <= 2.0
        && v.wm_variance < 3
        && f64::from(v.wm_half_max - WM_CONST).abs() <= 2.0
    {
        v.wm_min = v.wm_min.min(WM_CONST);
        v.wm_half_min = v.wm_half_min.min(WM_CONST);
        v.wm_intensity = WM_CONST;
        v.wm_half_max = WM_CONST;
        v.wm_max = if v.wm_min >= WM_CONST {
            v.wm_min
        } else {
            WM_CONST
        };
    }

    let ret_val = decision(g, out, err, parms, v)?;
    if ret_val > 0 {
        // the white matter voxel of least mean variance (the cube's own coordinates)
        let mut tmp = max;
        for k in 1..r2 - 1 {
            for j in 1..r2 - 1 {
                for i in 1..r2 - 1 {
                    let p = at(k as usize, j as usize, i as usize);
                    if mean_val[p] == v.wm_half_max as f32 && mean_var[p] < tmp {
                        tmp = mean_var[p];
                        x = i;
                        y = j;
                        z = k;
                    }
                }
            }
        }
        let mut i = xmin + 1 + x;
        let mut j = ymin + 1 + y;
        let mut k = zmin + 1 + z;
        if v.i_global_min != 0 {
            i = v.i_global_min;
            j = v.j_global_min;
            k = v.k_global_min;
        }
        if i < 0 || i >= v.width || j < 0 || j >= v.height || k < 0 || k >= v.depth {
            let _ = write!(
                out,
                "\nWM coord ({i}, {j}, {k}) out of bounds ({}, {}, {}), normalization failed?\n",
                v.width, v.height, v.depth
            );
            return Err(error(out, "indices out of bounds\n"));
        }
        let imax = v.imax;
        let b = vox(v.src(), i, j, k);
        v.tabdim[b as usize] = v.tabdim[b as usize].wrapping_sub(1);
        v.int_global_min = i32::from(b);
        set_vox(v.src_mut(), i, j, k, imax);
        v.i_global_min = i;
        v.j_global_min = j;
        v.k_global_min = k;
        v.tabdim[imax as usize] = v.tabdim[imax as usize].wrapping_add(1);
        let gi = v.cell_index(i, j, k);
        v.basins.push(create_basin_cell(i32::from(imax), 1, 0));
        let basin_id = (v.basins.len() - 1) as u32;
        v.basin[gi] = Cell {
            typ: 3,
            next: Next::Basin(basin_id),
        };
        if parms.seedprior != 0.0 {
            find_seed_prior(g, out, err, parms, v)?;
        }
        let mut n = parms.nb_seed_points;
        while n > 0 {
            let s = parms.seed_coord[(n - 1) as usize];
            let (i, j, k) = (s[0], s[1], s[2]);
            if i >= v.width || j >= v.height || k >= v.depth {
                g.notices.add(
                    &FS_1652,
                    format!(
                        "mri_watershed: the seed ({i}, {j}, {k}) is outside the volume of \
                         {} x {} x {}: FreeSurfer writes outside the volume",
                        v.width, v.height, v.depth
                    ),
                );
                return Err(error(out, "\nseed point outside the volume\n"));
            }
            let b = vox(v.src(), i, j, k);
            parms.seed_coord[(n - 1) as usize][3] = i32::from(b);
            v.tabdim[b as usize] = v.tabdim[b as usize].wrapping_sub(1);
            set_vox(v.src_mut(), i, j, k, imax);
            v.tabdim[imax as usize] = v.tabdim[imax as usize].wrapping_add(1);
            join_global(v, i, j, k, gi);
            n -= 1;
        }
        if parms.t1 != 0 {
            // the voxels of the main 110 component whose 3x3x3 neighbourhood is all in it
            let (w, h, d) = (v.width, v.height, v.depth);
            let mut mask = vec![0u8; (w as usize) * (h as usize) * (d as usize)];
            let mi = |i: i32, j: i32, k: i32| (i + w * (j + h * k)) as usize;
            if let Some(table) = v.t1_table.take() {
                for t in table.iter().take(v.t1nbr.max(0) as usize) {
                    mask[mi(i32::from(t[0]), i32::from(t[1]), i32::from(t[2]))] = 1;
                }
            }
            v.t1nbr = 0;
            for k in 3..d - 3 {
                for j in 3..h - 3 {
                    for i in 3..w - 3 {
                        let mut all = true;
                        'n: for u in -1..2 {
                            for vv in -1..2 {
                                for m in -1..2 {
                                    if mask[mi(i + u, j + vv, k + m)] == 0 {
                                        all = false;
                                        break 'n;
                                    }
                                }
                            }
                        }
                        if all {
                            let b = vox(v.src(), i, j, k);
                            v.tabdim[b as usize] = v.tabdim[b as usize].wrapping_sub(1);
                            set_vox(v.src_mut(), i, j, k, imax);
                            v.tabdim[imax as usize] = v.tabdim[imax as usize].wrapping_add(1);
                            join_global(v, i, j, k, gi);
                        }
                    }
                }
            }
        }
        if min == 0.0 && wmint == 110 && v.wm_max == 110 {
            v.wm_intensity = 110;
            v.wm_variance = 5;
            v.wm_max = 110;
        }
        let _ = write!(
            out,
            "\n      global maximum in x={}, y={}, z={}, Imax={}",
            v.i_global_min, v.j_global_min, v.k_global_min, v.imax
        );
        let _ = write!(
            out,
            "\n      CSF={}, WM_intensity={}, WM_VARIANCE={}",
            v.csf_intensity, v.wm_intensity, v.wm_variance
        );
        let _ = write!(
            out,
            "\n      WM_MIN={}, WM_HALF_MIN={}, WM_HALF_MAX={}, WM_MAX={} ",
            v.wm_min, v.wm_half_min, v.wm_half_max, v.wm_max
        );
        if v.wm_variance > 20 {
            let _ = write!(out, "\n Possible problem with the variance too big");
            v.wm_variance = 15;
        }
        if v.wm_min <= 2 * v.csf_intensity {
            let _ = write!(out, "\n Possible problem with WM_MIN too small");
            let a = f64::from(v.wm_intensity / 2);
            let b = f64::from(v.wm_intensity) - 1.5 * f64::from(v.wm_variance);
            v.wm_min = int_of(g, if a >= b { a } else { b }, "Pre_CharSorting");
            let c = v.wm_intensity - v.wm_variance;
            v.wm_half_min = if v.wm_half_min >= c { v.wm_half_min } else { c };
        }
    }
    let _ = out.flush();
    Ok(if ret_val == -1 { -1 } else { 0 })
}

/// A seed (or a voxel of the main white matter component) joined to the global minimum's basin
/// (type 1, `next` the global minimum's cell, the basin's size counted), unless it is that cell.
fn join_global(v: &mut MriVariables, i: i32, j: i32, k: i32, gi: usize) {
    let ci = v.cell_index(i, j, k);
    if v.basin[ci].typ != 3 {
        v.basin[ci] = Cell {
            typ: 1,
            next: Next::Cell(gi as u32),
        };
        if let Next::Basin(b) = v.basin[gi].next {
            let bc = &mut v.basins[b as usize];
            bc.size = bc.size.wrapping_add(1);
        }
    }
}
