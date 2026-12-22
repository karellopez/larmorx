// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The skull strip's driver (`mri_watershed/mri_watershed.cpp`): `MRIstripSkull` (1681-1928)
//! and `Watershed` (1942-1975).
//!
//! With `-wat` the watershed alone masks the input (`Save`); otherwise the template deformation
//! ([`super::template`]) makes the brain's surface, which masks it, and the other surfaces and
//! labels asked for ([`label_voxels`], 7336-7415).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1665, FS_1666};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};
use larmorx_freesurfer_surf::aaa::SurfGlobals;

use super::analyze::{analyze, char_sorting};
use super::atlas::mri_weight_atlas;
use super::fit::{shrink_outer_skin, shrink_surface, smooth_surface};
use super::geom::{ToVox, cvt};
use super::main::{ABORT, Run, copy_new, error};
use super::postanalyze::{post_analyze, save};
use super::presort::{allocation, analyze_t1_volume, pre_char_sorting};
use super::template::{
    init_surf_to_image, peel_brain, peel_src, read_geometry, template_deformation, write_image,
    write_surface,
};
use super::types::{MriVariables, StripParms};

/// What the steps after `Pre_CharSorting` would need: the state at that point, for the unit
/// checks (`examples/fs_watershed_unit.rs`) and the next relays.
pub struct Stage {
    pub v: MriVariables,
}

/// `MRIstripSkull(mri_with_skull, NULL, parms)` up to the end of `Pre_CharSorting`: `Ok(None)`
/// where FreeSurfer's `MRIstripSkull` returns `NULL` (the watershed's -1).
pub fn strip_skull_prelude(
    g: &mut Globals,
    r: &mut Run,
    mri_with_skull: &Mri,
    parms: &mut StripParms,
) -> Result<Option<Stage>, Fatal> {
    if mri_with_skull.mtype != MRI_UCHAR {
        return Err(error(
            r.out,
            "\nThe type of the input file is not 0 : UCHAR\n",
        ));
    }
    let mut mri_tp = copy_new(g, r, mri_with_skull)?;
    if parms.preweight != 0.0 {
        let _ = writeln!(
            r.out,
            "Weighting the input with atlas information before watershed"
        );
        mri_weight_atlas(g, r.err, &mut mri_tp, parms)?;
    }
    let mut v = MriVariables::new(mri_with_skull);
    v.verbose_mode = parms.surf_dbg;
    v.mri_src = Some(mri_tp);
    if watershed_prelude(g, r, parms, &mut v, mri_with_skull)? == -1 {
        return Ok(None);
    }
    Ok(Some(Stage { v }))
}

/// `Watershed(parms, MRI_var)` up to `Pre_CharSorting`: -1 when it fails.
pub fn watershed_prelude(
    g: &mut Globals,
    r: &mut Run,
    parms: &mut StripParms,
    v: &mut MriVariables,
    mri_orig: &Mri,
) -> Result<i32, Fatal> {
    hook(r, "start", 0, parms, v, mri_orig);
    let _ = r.out.flush();
    let _ = write!(
        r.out,
        "\n*************************WATERSHED**************************"
    );
    let _ = write!(r.out, "\nSorting...");
    if parms.no_t1_analysis == 0 && parms.preweight == 0.0 {
        analyze_t1_volume(g, r.out, r.err, parms, v, mri_orig)?;
    }
    hook(r, "t1", 0, parms, v, mri_orig);
    allocation(v);
    hook(r, "alloc", 0, parms, v, mri_orig);
    let ret = pre_char_sorting(g, r.out, r.err, parms, v)?;
    hook(r, "presort", ret, parms, v, mri_orig);
    if ret == -1 {
        return Ok(-1);
    }
    let _ = write!(
        r.out,
        "\n      preflooding height equal to {} percent",
        parms.hpf
    );
    let sorted = char_sorting(v);
    let _ = write!(r.out, "\ndone.");
    let _ = write!(r.out, "\nAnalyze...\n");
    analyze(g, r.out, parms, v, &sorted);
    drop(sorted);
    let _ = write!(r.out, "\ndone.");
    hook(r, "analyze", 0, parms, v, mri_orig);
    let _ = write!(r.out, "\nPostAnalyze...");
    post_analyze(g, r.out, r.err, parms, v)?;
    let _ = writeln!(r.out, "done.");
    let _ = r.out.flush();
    hook(r, "post", 0, parms, v, mri_orig);
    Ok(0)
}

/// The unit checks' hook at point `stage`, when one is set.
fn hook(r: &mut Run, stage: &str, ret: i32, parms: &StripParms, v: &MriVariables, orig: &Mri) {
    if let Some(h) = r.hook {
        h(r.out, stage, ret, parms, v, orig);
    }
}

/// `MRIstripSkull(mri_with_skull, NULL, parms)`: the skull-stripped volume, or `None` where
/// FreeSurfer's returns `NULL`.
pub fn mri_strip_skull(
    g: &mut Globals,
    r: &mut Run,
    mri_with_skull: &Mri,
    parms: &mut StripParms,
) -> Result<Option<Mri>, Fatal> {
    let Some(mut stage) = strip_skull_prelude(g, r, mri_with_skull, parms)? else {
        return Ok(None);
    };
    let v = &mut stage.v;
    if parms.template_deformation == 0 {
        // the watershed alone: the input's copy masked by the basins
        v.mri_src = Some(copy_new(g, r, mri_with_skull)?);
        save(v);
        v.basin = Vec::new();
        v.basins = Vec::new();
        return Ok(v.mri_src.take());
    }
    let brain = deform(g, r, parms, v, mri_with_skull)?;
    Ok(Some(brain))
}

/// `MRIstripSkull`'s template deformation: the source without the atlas's first weighting (scaled
/// again where the watershed scaled it; weighted by the template with the atlas), the template
/// deformation, the input masked by the surface, the surfaces asked for (`-brainsurf`, `-surf`,
/// `-shk_br_surf`, `-LABEL`) and, with `-surf_debug`, the input with the surfaces drawn in it.
fn deform(
    g: &mut Globals,
    r: &mut Run,
    parms: &mut StripParms,
    v: &mut MriVariables,
    orig: &Mri,
) -> Result<Mri, Fatal> {
    let mut sg = SurfGlobals::default();
    let sg = &mut sg;
    if parms.surf_dbg != 0 {
        v.mri_dst = Some(copy_new(g, r, orig)?);
    }
    let mut src = v.mri_src.take().expect("the source volume");
    source_again(&mut src, orig, v.decision, v.scale);
    if parms.preweightemp != 0.0 {
        let _ = writeln!(r.out, "Weighting the input with prior template ");
        mri_weight_atlas(g, r.err, &mut src, parms)?;
    }
    v.mri_src = Some(src);
    template_deformation(g, sg, r, parms, v, orig)?;

    let sras = parms.use_sras != 0;
    v.mri_src = Some(copy_new(g, r, orig)?);
    let map = ToVox::new(g, r, orig, sras)?;
    v.brain_size = peel_src(g, sg, r, v, &map)?;
    let vg = &v.src().vg;
    let vol_elt = f64::from(vg.xsize * vg.ysize * vg.zsize);
    size_lines(r, "\n\nBrain Size", v.brain_size, vol_elt, 0, 3);

    if parms.brainsurf != 0 {
        if parms.surf != 0 || parms.h_shk != 0 {
            smooth_surface(g, sg, r, v.mris_mut(), 5)?;
        }
        if parms.h_shk != 0 {
            shrink_surface(g, sg, r, v.mris_mut(), parms.h_shk)?;
        }
        save_surface(g, r, v, parms, "_brain_surface")?;
    }
    if parms.surf != 0 {
        shrink_surface(g, sg, r, v.mris_mut(), -3)?;
        smooth_surface(g, sg, r, v.mris_mut(), 5)?;
        if parms.surf_dbg != 0 {
            write_image(v, &map);
        }
        save_surface(g, r, v, parms, "_inner_skull_surface")?;

        v.mris = Some(read_geometry(g, sg, r, 1, None)?);
        let rad = (1.8 * v.rad_brain) as f32;
        init_surf_to_image(g, sg, r, v, sras, rad, rad, rad)?;
        let _ = write!(r.out, "\n      outer skin surface matching...");
        let input = orig.chunk.as_deref().expect("voxels");
        shrink_outer_skin(g, sg, r, v, &map, input)?;
        smooth_surface(g, sg, r, v.mris_mut(), 3)?;
        if parms.surf_dbg != 0 {
            write_image(v, &map);
        }
        save_surface(g, r, v, parms, "_outer_skin_surface")?;

        smooth_surface(g, sg, r, v.mris_mut(), 3)?;
        shrink_surface(g, sg, r, v.mris_mut(), 3)?;
        smooth_surface(g, sg, r, v.mris_mut(), 5)?;
        if parms.surf_dbg != 0 {
            write_image(v, &map);
        }
        save_surface(g, r, v, parms, "_outer_skull_surface")?;
        if parms.label != 0 {
            label_voxels(g, sg, r, v, parms, &map, orig)?;
        }
    }
    Ok(if parms.surf_dbg != 0 {
        v.mri_dst.take().expect("the output volume")
    } else {
        v.mri_src.take().expect("the source volume")
    })
}

/// The source's voxels from the input again: times `scale` (in `float`, at most 255, truncated)
/// where the watershed's analysis had scaled them.
fn source_again(src: &mut Mri, orig: &Mri, decision: i32, scale: f32) {
    let input = orig.chunk.as_deref().expect("voxels");
    let data = src.chunk.as_mut().expect("voxels");
    if decision == 0 {
        data.copy_from_slice(input);
        return;
    }
    for (s, &o) in data.iter_mut().zip(input) {
        let x = scale * f32::from(o);
        let x = if 255.0 < x { 255.0 } else { x };
        // `(unsigned short)` of an `int`-sized conversion, then the low byte
        *s = cvt(f64::from(x)) as u16 as u8;
    }
}

/// The two lines of a size: `<name> = <n> voxels, voxel volume = <v> mm3` and its volume in mm3
/// (`p1` decimals wide or none) and cm3.
fn size_lines(r: &mut Run, name: &str, n: u64, vol_elt: f64, w: usize, p: usize) {
    let mm3 = cfmt::f(n as i64 as f64 * vol_elt, 0);
    let cm3 = cfmt::f(f64::from(n as f32) / 1000.0 * vol_elt, p);
    let _ = write!(
        r.out,
        "{name} = {} voxels, voxel volume = {} mm3\n           = {mm3:>w$} mmm3 = {cm3} cm3\n",
        n as i64,
        cfmt::f(f64::from(vol_elt as f32), 3)
    );
}

/// `<surfname><suffix>` as FreeSurfer builds it in 512 bytes (FS-1666).
fn surface_name(
    g: &mut Globals,
    r: &mut Run,
    parms: &StripParms,
    suffix: &str,
) -> Result<String, Fatal> {
    let name = format!("{}{suffix}", parms.surfname.as_deref().unwrap_or(""));
    if name.len() >= 512 {
        g.notices.add(
            &FS_1666,
            "mri_watershed: a surface's name of 512 bytes or more: FreeSurfer builds it in 512 \
             bytes and stops (buffer overflow detected)",
        );
        if g.notices.reproduce() {
            let _ = writeln!(r.err, "*** buffer overflow detected ***: terminated");
            return Err(Fatal::Exit(ABORT));
        }
    }
    Ok(name)
}

/// The surface written as `<surfname><suffix>` (`writeSurface`).
fn save_surface(
    g: &mut Globals,
    r: &mut Run,
    v: &mut MriVariables,
    parms: &StripParms,
    suffix: &str,
) -> Result<(), Fatal> {
    let name = surface_name(g, r, parms, suffix)?;
    write_surface(g, r, v, parms, &name)
}

/// `label_voxels(parms, MRI_var, mri_with_skull)` (`-LABEL`): the four surfaces read again, each
/// moved in by 1 mm and filled with its label (the head 1, the skull 2, the inside of the skull 3,
/// the brain 4), the skull's size printed; then the brain's voxels under the fluid's bound become
/// 3 and those above the white matter's 5, and the skull's bright ones 6.
///
/// FS-1665 (a wrong result): the surfaces are written in scanner coordinates (without
/// `-useSRAS`), and reading them turns them into the tkregister coordinates; their voxels are then
/// looked up as if they were in scanner coordinates: every label is off by the volume's centre. By
/// default the read positions are looked up as what they are; `reproduce`: FreeSurfer's labels.
fn label_voxels(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    parms: &StripParms,
    map: &ToVox,
    orig: &Mri,
) -> Result<(), Fatal> {
    let a = (2 * v.csf_max[0] + v.transition_intensity[0]) / 3;
    let b = (v.gm_intensity[0] + v.wm_min) / 2;
    let _ = write!(r.out, "\n      tissue label process");
    v.src_mut().chunk.as_mut().expect("voxels").fill(0);
    let mut map = *map;
    if parms.use_sras == 0 {
        let own = ToVox::new(g, r, orig, true)?;
        if own.differs(&map) {
            g.notices.add(
                &FS_1665,
                "mri_watershed -LABEL: FreeSurfer reads the surfaces back in another coordinate \
                 system than it uses them in: its labels are off by the volume's centre (use \
                 -useSRAS with FreeSurfer)",
            );
            if !g.notices.reproduce() {
                map = own;
            }
        }
    }
    for (label, suffix) in [
        (1u8, "_outer_skin_surface"),
        (2, "_outer_skull_surface"),
        (3, "_inner_skull_surface"),
        (4, "_brain_surface"),
    ] {
        let name = surface_name(g, r, parms, suffix)?;
        let mut mris = read_geometry(g, sg, r, 2, Some(&name))?;
        let mut src = v.mri_src.take().expect("the source volume");
        let outside = peel_brain(g, sg, r, &map, -1.0, &mut src, &mut mris, label)?;
        v.mri_src = Some(src);
        v.mris = Some(mris);
        if label == 2 {
            let all = i64::from(v.depth.wrapping_mul(v.width).wrapping_mul(v.height)) as u64;
            let vg = &v.src().vg;
            let vol_elt = f64::from(vg.xsize * vg.ysize * vg.zsize);
            size_lines(
                r,
                "\n\nSkull Size",
                all.wrapping_sub(outside),
                vol_elt,
                2,
                3,
            );
        }
    }
    let input = orig.chunk.as_deref().expect("voxels");
    let data = v.src_mut().chunk.as_mut().expect("voxels");
    for (s, &o) in data.iter_mut().zip(input) {
        let o = i32::from(o);
        match *s {
            4 if o < a => *s = 3,
            4 if o > b => *s = 5,
            2 if o > b => *s = 6,
            _ => {}
        }
    }
    let _ = r.out.flush();
    Ok(())
}
