// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The brain's volumes from its segmentation and surfaces (track F, relay 2; `utils/cma.cpp`:
//! `ComputeBrainVolumeStats2`, 1099-1306, `mri_brainvol_stats`' version, and
//! `ComputeBrainVolumeStats`, 1309-1541, what `ReadCachedBrainVolumeStats` computes when a subject
//! has no `stats/brainvol.stats`).
//!
//! Every voxel sum adds the same voxel volume (a `float` product, so 24 significant bits) once a
//! voxel: each partial sum is exact in `double`, whatever the order. The port counts the voxels, on
//! the run's threads, and multiplies.

use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::FS_1639;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply_d};
use larmorx_freesurfer_core::sse::{add64, div64, mul64, sub64};
use larmorx_freesurfer_io::colortab::ctab_read_ascii;
use larmorx_freesurfer_io::fio::fio_file_exists_readable;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::vol_geom::extract_i_to_r;
use larmorx_freesurfer_mri::voxel::FrameReader;
use larmorx_freesurfer_volume::cma::{
    is_cortex, is_sub_cortical_gray, is_white_class, mri_fix_aseg_with_ribbon,
    supra_tentorial_vol_correction,
};
use larmorx_freesurfer_volume::ltaread::{LtaIo, lta_read_ex};

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::readwrite;
use crate::surfvol::volume_in_surf;

/// A subject's files: its folder, and the program's working folder.
struct Subject<'a> {
    dir: Option<&'a Path>,
    /// `<subjects>/<subject>`.
    folder: String,
}

impl Subject<'_> {
    fn file(&self, name: &str) -> String {
        format!("{}/{name}", self.folder)
    }

    /// `fs::fatal() << "cannot compute vol stats without " << fname`.
    fn missing(&self, g: &mut Globals, io: &mut Io, name: &str) -> Fatal {
        match log::fatal(
            g,
            io.err,
            1,
            &format!("cannot compute vol stats without {name}"),
        ) {
            Err(f) => f,
            Ok(()) => Fatal::Exit(1),
        }
    }

    /// `MRISvolumeInSurf` of one of the subject's surfaces.
    fn surface_volume(
        &self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        name: &str,
    ) -> Result<f64, Fatal> {
        let name = self.file(name);
        match readwrite::read(g, sg, io, self.dir, &name, true)? {
            Some(mris) => volume_in_surf(g, io, &mris),
            None => Err(self.missing(g, io, &name)),
        }
    }

    fn volume(&self, g: &mut Globals, io: &mut Io, name: &str) -> Result<Mri, Fatal> {
        match mri_read_volume(g, io.out, io.err, io.env, self.dir, name)? {
            Some(m) => Ok(m),
            None => Err(self.missing(g, io, name)),
        }
    }
}

/// `aseg->xsize * aseg->ysize * aseg->zsize` (`float` products).
fn voxel_volume(m: &Mri) -> f64 {
    f64::from(m.vg.xsize * m.vg.ysize * m.vg.zsize)
}

/// The number of voxels of `aseg`'s extent for which `classify` sets each of its `N` flags, on the
/// run's threads. `classify` gets the voxel and the values of `volumes` there (0 where a volume
/// ends before `aseg`: FS-1639, noted).
fn tally<const N: usize, const V: usize>(
    g: &mut Globals,
    aseg: &Mri,
    volumes: [&Mri; V],
    classify: impl Fn([i32; 3], [f32; V]) -> [bool; N] + Sync,
) -> [u64; N] {
    let (w, h, d) = (aseg.vg.width, aseg.vg.height, aseg.vg.depth);
    if volumes
        .iter()
        .any(|m| m.vg.width < w || m.vg.height < h || m.vg.depth < d)
    {
        g.notices.add(
            &FS_1639,
            "the brain volume statistics: the subject's volumes have different sizes: FreeSurfer reads outside the smaller ones, taken as 0",
        );
    }
    let readers: [Option<FrameReader>; V] = volumes.map(|m| m.frame_reader(0));
    let slices = |from: i32, to: i32| {
        let mut n = [0u64; N];
        for s in from..to {
            for r in 0..h {
                for c in 0..w {
                    let values = std::array::from_fn(|k| {
                        readers[k]
                            .as_ref()
                            .and_then(|m| m.get(c, r, s))
                            .unwrap_or(0.0)
                    });
                    for (n, yes) in n.iter_mut().zip(classify([c, r, s], values)) {
                        *n += u64::from(yes);
                    }
                }
            }
        }
        n
    };
    let threads = i32::try_from(g.threads.max(1)).unwrap_or(1).min(d.max(1));
    let mut total = [0u64; N];
    let parts: Vec<[u64; N]> = if threads == 1 {
        vec![slices(0, d)]
    } else {
        std::thread::scope(|sc| {
            let slices = &slices;
            let handles: Vec<_> = (0..threads)
                .map(|t| {
                    let at = |t: i32| (i64::from(d) * i64::from(t) / i64::from(threads)) as i32;
                    sc.spawn(move || slices(at(t), at(t + 1)))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a counting thread"))
                .collect()
        })
    };
    for part in parts {
        for (t, n) in total.iter_mut().zip(part) {
            *t += n;
        }
    }
    total
}

/// The ventricles and choroid plexuses.
fn is_ventricle(id: f32) -> bool {
    [4.0, 5.0, 31.0, 43.0, 44.0, 63.0].contains(&id)
}

fn is_callosum(id: f32) -> bool {
    [251.0, 252.0, 253.0, 254.0, 255.0].contains(&id)
}

fn is_cerebellar_cortex(id: f32) -> bool {
    id == 8.0 || id == 47.0
}

fn is_cerebellum(id: f32) -> bool {
    is_cerebellar_cortex(id) || id == 7.0 || id == 46.0
}

/// `ComputeBrainVolumeStats(subject, subjdir)`: the 16 statistics from the surfaces' volumes, the
/// brain mask, the segmentation `mri/aseg.presurf.mgz` (else `aseg.mgz`, else `aseg.long.mgz`) and
/// the ribbon (`mri/ribbon.mgz`; without it a warning and no cortical volumes), with its report on
/// standard output. A file that cannot be read ends the program: `cannot compute vol stats without
/// <file>`, status 1.
pub fn compute_brain_volume_stats(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    subject: &str,
    subjdir: &str,
) -> Result<[f64; 16], Fatal> {
    let s = Subject {
        dir,
        folder: format!("{subjdir}/{subject}"),
    };
    let lh_white = s.surface_volume(g, sg, io, "surf/lh.white")?;
    let rh_white = s.surface_volume(g, sg, io, "surf/rh.white")?;
    let lh_pial = s.surface_volume(g, sg, io, "surf/lh.pial")?;
    let rh_pial = s.surface_volume(g, sg, io, "surf/rh.pial")?;
    let brainmask = s.volume(g, io, &s.file("mri/brainmask.mgz"))?;
    let exists = |name: &str| larmorx_freesurfer_core::utils::file_exists(dir, name);
    let mut name = s.file("mri/aseg.presurf.mgz");
    if !exists(&name) {
        let _ = writeln!(
            io.out,
            "{name} doesn't exist - using old naming conventions"
        );
        let _ = io.out.flush();
        name = s.file("mri/aseg.mgz");
        if !exists(&name) {
            name = s.file("mri/aseg.long.mgz");
        }
    }
    let aseg = s.volume(g, io, &name)?;
    let name = s.file("mri/ribbon.mgz");
    let (ribbon, fixed) = if fio_file_exists_readable(g, dir, &name) != 0 {
        let ribbon = s.volume(g, io, &name)?;
        let fixed = mri_fix_aseg_with_ribbon(g, io.out, io.err, &aseg, &ribbon, None)?.into_new();
        (Some(ribbon), fixed)
    } else {
        log::warning(
            io.err,
            &format!("{name} does not exist - ribbon based measurements will be inaccurate"),
        );
        (None, None)
    };
    let with_ribbon = ribbon.is_some();
    let ribbon = ribbon.as_ref().unwrap_or(&aseg);
    let fixed = fixed.as_ref().unwrap_or(&aseg);
    let voxel = voxel_volume(&aseg);
    let _ = writeln!(
        io.out,
        "ComputeBrainVolumeStats using version with fixed volume (VoxelVol={})",
        cfmt::ostream(voxel)
    );
    let _ = io.out.flush();
    let n: [u64; 18] = tally(
        g,
        &aseg,
        [&aseg, fixed, ribbon, &brainmask],
        |[c, _, _], [id, fix, rib, mask]| {
            let not_white = |white: f32| fix != white && fix != 77.0 && !is_callosum(fix);
            [
                is_callosum(id),
                rib == 3.0 && id != 3.0 && id != 2.0 && id != 0.0,
                rib == 42.0 && id != 42.0 && id != 41.0 && id != 0.0,
                rib == 2.0 && not_white(2.0),
                rib == 41.0 && not_white(41.0),
                is_sub_cortical_gray(fix as i32) != 0,
                is_cerebellar_cortex(id),
                is_cerebellum(id),
                is_ventricle(id),
                id == 14.0 || id == 15.0 || id == 72.0 || id == 24.0,
                id == 30.0 || id == 62.0,
                id == 85.0,
                id == 24.0,
                fix != 0.0 && fix != 16.0,
                mask > 0.0,
                fix == 3.0,
                fix == 42.0,
                // (the hypointensities have no side: by their column)
                fix == 2.0 || fix == 78.0 || (fix == 77.0 && c < 128),
            ]
        },
    );
    let rh_wm_voxels: [u64; 1] = tally(g, &aseg, [fixed], |[c, _, _], [fix]| {
        [fix == 41.0 || fix == 79.0 || (fix == 77.0 && c >= 128)]
    });
    let v = n.map(|n| mul64(n as f64, voxel));
    let [
        cc,
        lh_gm_cor,
        rh_gm_cor,
        lh_wm_cor,
        rh_wm_cor,
        subcortical,
        cerebellum_gm,
        cerebellum,
        ventricles,
        tffc,
        vessels,
        chiasm,
        csf,
        brain,
        mask,
        lh_gm_count,
        rh_gm_count,
        lh_wm_count,
    ] = v;
    let half_cc = div64(cc, 2.0);
    let lh_wm_count = add64(lh_wm_count, half_cc);
    let rh_wm_count = add64(mul64(rh_wm_voxels[0] as f64, voxel), half_cc);
    let mut lh_gm = sub64(sub64(lh_pial, lh_white), lh_gm_cor);
    let mut rh_gm = sub64(sub64(rh_pial, rh_white), rh_gm_cor);
    let lh_wm = sub64(lh_white, lh_wm_cor);
    let rh_wm = sub64(rh_white, rh_wm_cor);
    let correction = supra_tentorial_vol_correction(g, io.err, &aseg, ribbon)?;
    let supra = add64(add64(lh_pial, rh_pial), correction);
    let supra_nv = sub64(supra, ventricles);
    let sum = |x: &[f64]| x[1..].iter().fold(x[0], |a, &b| add64(a, b));
    let counts = sum(&[
        lh_gm_count,
        rh_gm_count,
        lh_wm_count,
        rh_wm_count,
        subcortical,
    ]);
    let estv = sum(&[counts, ventricles, vessels]);
    let estv_nv = sum(&[counts, vessels]);
    let ebsv = sum(&[estv, cerebellum, csf, chiasm]);
    let ebsv_nv = sum(&[lh_gm, rh_gm, lh_wm, rh_wm, subcortical, cerebellum, vessels]);
    let brain_nv = sub64(sub64(brain, ventricles), tffc);
    let gray = sum(&[subcortical, lh_gm, rh_gm, cerebellum_gm]);
    let f = |x: f64, w: usize, p: usize| cfmt::pad(&cfmt::f(x, p), w);
    let mut text = String::new();
    let diff = |name: &str, v: f64, c: f64| {
        let d = sub64(v, c);
        format!(
            "{name}: {} ({})  diff={}  pctdiff={}\n",
            f(v, 9, 3),
            f(c, 9, 3),
            f(d, 7, 1),
            f(div64(mul64(100.0, d), v), 6, 3)
        )
    };
    text += &diff("lhCtxGM", lh_gm, lh_gm_count);
    text += &diff("rhCtxGM", rh_gm, rh_gm_count);
    text += &diff("lhCtxWM", lh_wm, lh_wm_count);
    text += &diff("rhCtxWM", rh_wm, rh_wm_count);
    text += &format!("SubCortGMVol  {}\n", f(subcortical, 9, 3));
    text += &diff("SupraTentVol", supra, estv);
    text += &diff("SupraTentVolNotVent", supra_nv, estv_nv);
    text += &diff("BrainSegVol", brain, ebsv);
    text += &diff("BrainSegVolNotVent", brain_nv, ebsv_nv);
    text += &format!("CerebellumVol {}\n", f(cerebellum, 9, 3));
    text += &format!("VentChorVol   {}\n", f(ventricles, 9, 3));
    text += &format!("3rd4th5thCSF  {}\n", f(tffc, 9, 3));
    text += &format!(
        "CSFVol {}, OptChiasmVol {}\n",
        f(csf, 9, 3),
        f(chiasm, 9, 3)
    );
    text += &format!("MaskVol {}\n", f(mask, 9, 3));
    let _ = io.out.write_all(text.as_bytes());
    if !with_ribbon {
        (lh_gm, rh_gm) = (0.0, 0.0);
    }
    Ok([
        brain,
        brain_nv,
        supra,
        supra_nv,
        subcortical,
        lh_gm,
        rh_gm,
        add64(lh_gm, rh_gm),
        gray,
        lh_wm,
        rh_wm,
        add64(lh_wm, rh_wm),
        mask,
        estv_nv,
        ebsv_nv,
        ventricles,
    ])
}

/// `ComputeBrainVolumeStats2(subject, subjdir, KeepCSF)`: the 16 statistics counted in
/// `mri/aseg.mgz` (corrected with the ribbon before), the cortical gray matter from the surfaces,
/// with its report on standard output. Only the labels of `$FREESURFER_HOME/ASegStatsLUT.txt`, the
/// cortex and the cerebral white matter count (not the brain stem nor the optic chiasm); an
/// unlateralized hypointensity goes to the side of its MNI305 position. A file that cannot be read
/// ends the program: `cannot compute vol stats without <file>` (the table: `ERROR: reading <file>`
/// on standard output), status 1.
#[allow(clippy::too_many_arguments)]
pub fn compute_brain_volume_stats2(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    lta_io: &mut dyn LtaIo,
    dir: Option<&Path>,
    subject: &str,
    subjdir: &str,
    keep_csf: bool,
) -> Result<[f64; 16], Fatal> {
    let s = Subject {
        dir,
        folder: format!("{subjdir}/{subject}"),
    };
    let aseg = s.volume(g, io, &s.file("mri/aseg.mgz"))?;
    let voxel = voxel_volume(&aseg);
    let _ = writeln!(
        io.out,
        "ComputeBrainVolumeStats2 VoxelVol={}, KeepCSF={}",
        cfmt::g(voxel, 6),
        i32::from(keep_csf)
    );
    let lh_white = s.surface_volume(g, sg, io, "surf/lh.white")?;
    let rh_white = s.surface_volume(g, sg, io, "surf/rh.white")?;
    let lh_pial = s.surface_volume(g, sg, io, "surf/lh.pial")?;
    let rh_pial = s.surface_volume(g, sg, io, "surf/rh.pial")?;
    let brainmask = s.volume(g, io, &s.file("mri/brainmask.mgz"))?;
    let name = s.file("mri/transforms/talairach.xfm");
    let Some(tal) = lta_read_ex(g, io.out, io.err, dir, &name, lta_io)? else {
        return Err(s.missing(g, io, &name));
    };
    let home = io
        .env
        .get("FREESURFER_HOME")
        .map_or_else(|| "(null)".to_owned(), |h| h.to_string_lossy().into_owned());
    let name = format!("{home}/ASegStatsLUT.txt");
    let Some(table) = ctab_read_ascii(g, io.out, io.err, dir, &name) else {
        let _ = writeln!(io.out, "ERROR: reading {name}");
        return Err(Fatal::Exit(1));
    };
    // `TransformCRS2MNI305`: `M = XFM Norig`, then `M (c, r, s, 1)`, each `MatrixMultiplyD`
    let norig = extract_i_to_r(g, io.out, io.err, &aseg.vg)?;
    let xfm = tal.xforms.first().and_then(|x| x.m_l.as_ref());
    let m = matrix_multiply_d(g, io.out, io.err, xfm, Some(&norig), None)?.into_new();
    let mni_x = |[c, r, s]: [i32; 3]| {
        m.as_ref().map_or(0.0, |m| {
            let place = [c as f32, r as f32, s as f32, 1.0];
            crate::brainvol::row_times(m, place)
        })
    };
    let known: Vec<bool> = table.entries.iter().map(Option::is_some).collect();
    let n: [u64; 11] = tally(g, &aseg, [&aseg, &brainmask], |at, [id, mask]| {
        let id = id as i32;
        let mut flags = [false; 11];
        flags[0] = mask > 0.0;
        let named = usize::try_from(id).ok().and_then(|k| known.get(k).copied());
        let Some(named) = named else {
            return flags;
        };
        if id == 0 || id == 16 || id == 85 {
            return flags;
        }
        if !named && !is_cortex(id) && !is_white_class(id) {
            return flags;
        }
        let v = id as f32;
        let left = id == 77 && mni_x(at) <= 0.0;
        flags[1] = true;
        flags[2] = is_ventricle(v);
        flags[3] = [14, 15, 72].contains(&id) || (id == 24 && keep_csf);
        flags[4] = is_sub_cortical_gray(id) != 0;
        flags[5] = is_callosum(v);
        flags[6] = id == 2 || id == 78 || left;
        flags[7] = id == 41 || id == 79 || (id == 77 && !left);
        flags[8] = is_cerebellar_cortex(v);
        flags[9] = is_cerebellum(v);
        flags[10] = false;
        flags
    });
    let [
        mask,
        brain,
        ventricles,
        tffc,
        subcortical,
        cc,
        lh_wm,
        rh_wm,
        cerebellum_gm,
        cerebellum,
        _,
    ] = n.map(|n| mul64(n as f64, voxel));
    let lh_gm = sub64(lh_pial, lh_white);
    let rh_gm = sub64(rh_pial, rh_white);
    let half_cc = div64(cc, 2.0);
    let (lh_wm, rh_wm) = (add64(lh_wm, half_cc), add64(rh_wm, half_cc));
    let supra = sub64(brain, cerebellum);
    let supra_nv = sub64(sub64(supra, ventricles), tffc);
    let brain_nv = sub64(sub64(brain, ventricles), tffc);
    let gray = add64(add64(add64(subcortical, lh_gm), rh_gm), cerebellum_gm);
    let mut text = String::new();
    for (name, v) in [
        ("MaskVol", mask),
        ("BrainSegVol", brain),
        ("BrainSegVolNotVent", brain_nv),
        ("SupraTentVol", supra),
        ("SupraTentVolNotVent", supra_nv),
        ("lhWhiteVol", lh_white),
        ("lhPialVol", lh_pial),
        ("lhCtxGM", lh_gm),
        ("rhWhiteVol", rh_white),
        ("rhPialVol", rh_pial),
        ("rhCtxGM", rh_gm),
        ("lhCerebralWM", lh_wm),
        ("rhCerebralWM", rh_wm),
        ("SubCortGMVol", subcortical),
        ("CerebellumVol", cerebellum),
        ("CerebellumGMVol", cerebellum_gm),
        ("VentChorVol", ventricles),
        ("3rd4th5thCSF", tffc),
        ("AllCSF", add64(tffc, ventricles)),
        ("CCVol", cc),
    ] {
        text += &format!("  #CBVS2 {name:<19} {}\n", cfmt::pad(&cfmt::f(v, 1), 10));
    }
    let _ = io.out.write_all(text.as_bytes());
    Ok([
        brain,
        brain_nv,
        supra,
        supra_nv,
        subcortical,
        lh_gm,
        rh_gm,
        add64(lh_gm, rh_gm),
        gray,
        lh_wm,
        rh_wm,
        add64(lh_wm, rh_wm),
        mask,
        div64(supra_nv, voxel),
        brain_nv,
        ventricles,
    ])
}

/// The first element of `MatrixMultiplyD(m, (c, r, s, 1)')`: the products and their sum in
/// `double`, from 0, stored as `float`.
fn row_times(m: &Matrix, v: [f32; 4]) -> f32 {
    let mut sum = 0.0f64;
    for (k, x) in v.into_iter().enumerate() {
        sum = add64(sum, mul64(f64::from(m.relt(1, k as i32 + 1)), f64::from(x)));
    }
    sum as f32
}
