// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The skull strip's driver (`mri_watershed/mri_watershed.cpp`): `MRIstripSkull` (1681-1928)
//! and `Watershed` (1942-1975).
//!
//! State of the port (track G, relay 1): the watershed (`Watershed`, with `PostAnalyze`) and,
//! with `-wat`, the whole skull strip (`Save`); the template deformation and the surfaces end with FreeSurfer's context and
//! "is not ported yet" (`docs/freesurfer/queue.md` 3.6-03 to 3.6-06).

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};

use super::analyze::{analyze, char_sorting};
use super::atlas::mri_weight_atlas;
use super::main::{Run, copy_new, error};
use super::postanalyze::{post_analyze, save};
use super::presort::{allocation, analyze_t1_volume, pre_char_sorting};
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
    let _ = r.out.flush();
    log::error_exit(
        g,
        r.err,
        ERROR_BADPARM,
        "mri_watershed: the template deformation (Template_Deformation) and the steps after it \
         are not ported yet (larmorx)",
    )?;
    Ok(None)
}
