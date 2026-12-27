// SPDX-License-Identifier: Apache-2.0
//! The brain's volumes as the tables of a hemisphere's regions have them (`specs/mri_brainvol_stats.md` §3, §5): what lies inside each
//! surface, and the voxels of every kind.

use larmorx_core::defects::{FS_312, FS_1639};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::cma::is_sub_cortical_gray;
use larmorx_fs_core::{Process, Stop};

use crate::surface::Surface;
use crate::threads::{each, ranges};
use crate::{read, shape};

/// The volume inside a closed surface, mm³ (§3): the double sum of its faces' cones, each made in single precision.
pub fn volume_inside(p: &mut Process, s: &Surface) -> Result<f64, Stop> {
    let at = shape::fours(&s.position);
    let mut sum = 0f64;
    for f in s.mesh.faces() {
        let [a, b, c] = f.map(|v| at[v as usize]);
        let edge = |q: &shape::Four| -> [f32; 3] { std::array::from_fn(|k| q[k] - a[k]) };
        let (u, v) = (edge(&b), edge(&c));
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let unit = if long < 1.2e-7 {
            n
        } else {
            let by = 1.0 / long;
            n.map(|c| c * by)
        };
        let middle: [f32; 3] =
            std::array::from_fn(|k| (f64::from(a[k] + b[k] + c[k]) / 3.0) as f32);
        let out = middle[0] * unit[0] + middle[1] * unit[1] + middle[2] * unit[2];
        sum += f64::from(out) * f64::from(0.5 * long);
    }
    let g = &s.geometry;
    let turned = g.valid != 0 && {
        let m = p.vox2ras_scanner(g, 0, true)?;
        p.matrix_determinant(&m) > 0.0
    };
    Ok(if turned { -sum / 3.0 } else { sum / 3.0 })
}

/// A volume's voxels as labels, column by column.
fn labels(p: &mut Process, m: &Mri) -> Vec<i32> {
    let n = m.geom.width as usize * m.geom.height as usize * m.geom.depth as usize;
    let b = m.voxels.as_deref().unwrap_or_default();
    match m.kind {
        types::UCHAR => b[..n].iter().map(|&v| v.into()).collect(),
        types::SHORT => two(b, n).map(|v| i16::from_le_bytes(v).into()).collect(),
        types::USHRT => two(b, n).map(|v| u16::from_le_bytes(v).into()).collect(),
        // (a whole number beyond a float's digits is seen as one)
        types::INT => four(b, n)
            .map(|v| p.label_of(i32::from_le_bytes(v) as f32))
            .collect(),
        _ => four(b, n)
            .map(|v| p.label_of(f32::from_le_bytes(v)))
            .collect(),
    }
}

fn two(b: &[u8], n: usize) -> impl Iterator<Item = [u8; 2]> + '_ {
    b.as_chunks::<2>().0[..n].iter().copied()
}

fn four(b: &[u8], n: usize) -> impl Iterator<Item = [u8; 4]> + '_ {
    b.as_chunks::<4>().0[..n].iter().copied()
}

/// A kind of voxel that is counted.
#[derive(Clone, Copy)]
enum Kind {
    Callosum,
    LeftGrayLess,
    RightGrayLess,
    LeftWhiteLess,
    RightWhiteLess,
    Deep,
    CerebellarGray,
    Cerebellum,
    Ventricles,
    Middle,
    Vessels,
    Chiasm,
    Fluid,
    Whole,
    Mask,
    /// Outside the ribbon, of a structure under the tentorium's surfaces; the thalamus of those apart.
    Above,
    Thalamus,
    LeftGray,
    RightGray,
    LeftWhite,
    RightWhite,
    Last,
}

type Counts = [u64; Kind::Last as usize];

/// The kinds of the voxels `a` (the segmentation), `f` (with the ribbon's cortex and white matter), `r` (the ribbon) and `inside` (the
/// brain mask) stand for, counted; `left`: before column 128.
fn count(to: &mut Counts, a: i32, f: i32, r: i32, inside: bool, left: bool) {
    let mut add = |k: Kind, is: bool| to[k as usize] += u64::from(is);
    let callosum = |l: i32| matches!(l, 251..=255);
    add(Kind::Callosum, callosum(a));
    add(Kind::LeftGrayLess, r == 3 && !matches!(a, 3 | 2 | 0));
    add(Kind::RightGrayLess, r == 42 && !matches!(a, 42 | 41 | 0));
    add(
        Kind::LeftWhiteLess,
        r == 2 && !matches!(f, 2 | 77) && !callosum(f),
    );
    add(
        Kind::RightWhiteLess,
        r == 41 && !matches!(f, 41 | 77) && !callosum(f),
    );
    add(Kind::Deep, is_sub_cortical_gray(f) != 0);
    add(Kind::CerebellarGray, matches!(a, 8 | 47));
    add(Kind::Cerebellum, matches!(a, 7 | 8 | 46 | 47));
    add(Kind::Ventricles, matches!(a, 4 | 5 | 31 | 43 | 44 | 63));
    add(Kind::Middle, matches!(a, 14 | 15 | 72 | 24));
    add(Kind::Vessels, matches!(a, 30 | 62));
    add(Kind::Chiasm, a == 85);
    add(Kind::Fluid, a == 24);
    add(Kind::Whole, !matches!(f, 0 | 16));
    add(Kind::Mask, inside);
    let deep = matches!(a, 4 | 5 | 11..=13 | 17 | 18 | 26 | 28 | 31 | 43 | 44 | 50..=54 | 58 | 60 | 63 | 77..=79);
    let thalamus = matches!(a, 10 | 49);
    add(Kind::Above, r <= 0 && (deep || thalamus || callosum(a)));
    add(Kind::Thalamus, r <= 0 && thalamus);
    add(Kind::LeftGray, f == 3);
    add(Kind::RightGray, f == 42);
    add(Kind::LeftWhite, matches!(f, 2 | 78) || f == 77 && left);
    add(Kind::RightWhite, matches!(f, 41 | 79) || f == 77 && !left);
}

/// `name: value (count) diff pctdiff`.
fn beside(p: &mut Process, name: &str, v: f64, c: f64) {
    let nine = |v: f64| text("%9.3f", v);
    let t = format!(
        "{name} {} ({})  diff={}  pctdiff={}\n",
        nine(v),
        nine(c),
        text("%7.1f", v - c),
        text("%6.3f", 100.0 * (v - c) / v)
    );
    p.put_out(t.as_bytes());
}

fn text(format: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(format.as_bytes(), v)).into_owned()
}

/// The end when a file is missing.
fn without(p: &mut Process, name: &[u8]) -> Stop {
    let t = [b"cannot compute vol stats without ", name].concat();
    match p.fatal(1, &t) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(1),
    }
}

/// The sixteen volumes of a subject's `stats/brainvol.stats`, worked out as FreeSurfer's older function does (§5); `folder`: the
/// subject's.
pub fn volumes(p: &mut Process, folder: &[u8], threads: usize) -> Result<Vec<f64>, Stop> {
    let named = |name: &str| [folder, b"/", name.as_bytes()].concat();
    let mut inside = [0f64; 4];
    for (to, name) in inside
        .iter_mut()
        .zip(["lh.white", "rh.white", "lh.pial", "rh.pial"])
    {
        let name = named(&format!("surf/{name}"));
        let Some(s) = read::mris_read(p, &name, true)? else {
            return Err(without(p, &name));
        };
        *to = volume_inside(p, &s)?;
    }
    let volume = |p: &mut Process, name: &[u8]| -> Result<Mri, Stop> {
        match p.mri_read(name, larmorx_fs_core::io::ftype::UNKNOWN, true)? {
            Some(m) => Ok(m),
            None => Err(without(p, name)),
        }
    };
    let mask = volume(p, &named("mri/brainmask.mgz"))?;
    let mut name = named("mri/aseg.presurf.mgz");
    if !file_exists(&name) {
        p.put_out(
            &[
                &name[..],
                b" doesn't exist - using old naming conventions\n",
            ]
            .concat(),
        );
        name = named("mri/aseg.mgz");
        if !file_exists(&name) {
            name = named("mri/aseg.long.mgz");
        }
    }
    let aseg = volume(p, &name)?;
    let name = named("mri/ribbon.mgz");
    let mut ribbon = None;
    if file_exists(&name) {
        ribbon = Some(volume(p, &name)?);
    } else {
        p.put_err(
            &[
                b"warning: ",
                &name[..],
                b" does not exist - ribbon based measurements will be inaccurate\n",
            ]
            .concat(),
        );
    }
    let whole = ribbon.is_some();
    let g = &aseg.geom;
    let unit = f64::from(g.xsize * g.ysize * g.zsize);
    let v = text("%g", unit);
    p.put_out(
        format!("ComputeBrainVolumeStats using version with fixed volume (VoxelVol={v})\n")
            .as_bytes(),
    );
    let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize);
    let shape = size(&aseg);
    let a = labels(p, &aseg);
    let r = match &ribbon {
        Some(m) => {
            let l = labels(p, m);
            Some(within(p, l, size(m), shape))
        }
        None => None,
    };
    let r = r.as_deref().unwrap_or(&a);
    let inner = within(p, above(&mask), size(&mask), shape);
    let mut parts: Vec<Counts> = vec![[0; Kind::Last as usize]; ranges(a.len()).count()];
    let jobs: Vec<_> = parts.iter_mut().zip(ranges(a.len())).collect();
    each(
        threads,
        jobs,
        |(to, these): (&mut Counts, std::ops::Range<usize>)| {
            for i in these {
                // (the segmentation's own cortex and white matter give way to the ribbon's)
                let f = if whole && matches!(a[i], 0 | 2 | 3 | 41 | 42) {
                    r[i]
                } else {
                    a[i]
                };
                count(to, a[i], f, r[i], inner[i], i % shape[0] < 128);
            }
        },
    );
    let of = |k: Kind| parts.iter().map(|c| c[k as usize]).sum::<u64>() as f64 * unit;
    let mut correction = of(Kind::Above);
    if of(Kind::Thalamus) > 0.0 {
        if p.mode().reproduce() {
            p.note(&FS_312, "a thalamus voxel counted twice, as FreeSurfer's");
            correction += of(Kind::Thalamus);
        } else {
            p.note(
                &FS_312,
                "a thalamus voxel counted once (FreeSurfer counts it twice)",
            );
        }
    }
    let half = 0.5 * of(Kind::Callosum);
    let [lh_white, rh_white, lh_pial, rh_pial] = inside;
    let (lh_gray, rh_gray) = (
        lh_pial - lh_white - of(Kind::LeftGrayLess),
        rh_pial - rh_white - of(Kind::RightGrayLess),
    );
    let (lh_inner, rh_inner) = (
        lh_white - of(Kind::LeftWhiteLess),
        rh_white - of(Kind::RightWhiteLess),
    );
    let (lh_gray_count, rh_gray_count) = (of(Kind::LeftGray), of(Kind::RightGray));
    let (lh_white_count, rh_white_count) =
        (of(Kind::LeftWhite) + half, of(Kind::RightWhite) + half);
    let (deep, cerebellum, ventricles) =
        (of(Kind::Deep), of(Kind::Cerebellum), of(Kind::Ventricles));
    let (vessels, fluid, chiasm, middle) = (
        of(Kind::Vessels),
        of(Kind::Fluid),
        of(Kind::Chiasm),
        of(Kind::Middle),
    );
    let upper = lh_pial + rh_pial + correction;
    let upper_less = upper - ventricles;
    let counted_less =
        lh_gray_count + rh_gray_count + lh_white_count + rh_white_count + deep + vessels;
    let counted = lh_gray_count
        + rh_gray_count
        + lh_white_count
        + rh_white_count
        + deep
        + ventricles
        + vessels;
    let brain = of(Kind::Whole);
    let brain_counted = counted + cerebellum + fluid + chiasm;
    let brain_surfaces = lh_gray + rh_gray + lh_inner + rh_inner + deep + cerebellum + vessels;
    let brain_less = brain - ventricles - middle;
    let gray = deep + lh_gray + rh_gray + of(Kind::CerebellarGray);
    beside(p, "lhCtxGM:", lh_gray, lh_gray_count);
    beside(p, "rhCtxGM:", rh_gray, rh_gray_count);
    beside(p, "lhCtxWM:", lh_inner, lh_white_count);
    beside(p, "rhCtxWM:", rh_inner, rh_white_count);
    let nine = |v: f64| text("%9.3f", v);
    p.put_out(format!("SubCortGMVol  {}\n", nine(deep)).as_bytes());
    beside(p, "SupraTentVol:", upper, counted);
    beside(p, "SupraTentVolNotVent:", upper_less, counted_less);
    beside(p, "BrainSegVol:", brain, brain_counted);
    beside(p, "BrainSegVolNotVent:", brain_less, brain_surfaces);
    let t = format!(
        "CerebellumVol {}\nVentChorVol   {}\n3rd4th5thCSF  {}\nCSFVol {}, OptChiasmVol {}\nMaskVol {}\n",
        nine(cerebellum),
        nine(ventricles),
        nine(middle),
        nine(fluid),
        nine(chiasm),
        nine(of(Kind::Mask))
    );
    p.put_out(t.as_bytes());
    let cortex = |v: f64| if whole { v } else { 0.0 };
    Ok(vec![
        brain,
        brain_less,
        upper,
        upper_less,
        deep,
        cortex(lh_gray),
        cortex(rh_gray),
        cortex(lh_gray + rh_gray),
        gray,
        lh_inner,
        rh_inner,
        lh_inner + rh_inner,
        of(Kind::Mask),
        counted_less,
        brain_surfaces,
        ventricles,
    ])
}

/// A volume's voxels on another grid, the ones it does not have at rest (FS-1639).
fn within<T: Copy + Default>(
    p: &mut Process,
    v: Vec<T>,
    [w, h, d]: [usize; 3],
    [width, height, depth]: [usize; 3],
) -> Vec<T> {
    if [w, h, d] == [width, height, depth] {
        return v;
    }
    p.note(
        &FS_1639,
        "volumes of different sizes: the voxels outside one of them are 0",
    );
    let mut to = vec![T::default(); width * height * depth];
    for (z, y) in (0..d.min(depth)).flat_map(|z| (0..h.min(height)).map(move |y| (z, y))) {
        let n = w.min(width);
        let (from, at) = ((z * h + y) * w, (z * height + y) * width);
        to[at..at + n].copy_from_slice(&v[from..from + n]);
    }
    to
}

/// Where a volume's first frame is above 0.
fn above(m: &Mri) -> Vec<bool> {
    let n = m.geom.width as usize * m.geom.height as usize * m.geom.depth as usize;
    let b = m.voxels.as_deref().unwrap_or_default();
    match m.kind {
        types::UCHAR => b[..n].iter().map(|&v| v > 0).collect(),
        types::SHORT => two(b, n).map(|v| i16::from_le_bytes(v) > 0).collect(),
        types::USHRT => two(b, n).map(|v| u16::from_le_bytes(v) > 0).collect(),
        types::INT => four(b, n).map(|v| i32::from_le_bytes(v) > 0).collect(),
        _ => four(b, n).map(|v| f32::from_le_bytes(v) > 0.0).collect(),
    }
}
