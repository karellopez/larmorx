// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's steps (`scripts/recon-all` 1190-5896), in the script's order.
//!
//! Ported: every step but the longitudinal stream's start and `-restart`. [`WAITING`] lists the switches whose
//! steps are not ported yet, [`WANTED`] the programs a switch needs that have no port yet.

use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;

/// The switches of steps that are not ported yet, with the flag that asks for each.
const WAITING: &[(&str, &str)] = &[("longitudinal", "-long"), ("DoRestart", "-restart")];

/// The programs that the steps of a switch run and that had no port when this was written, with the flag
/// that asks for them (a run needs each of them ported or on the user's `PATH`).
const WANTED: &[(&str, &str, &[&str])] = &[
    ("DoSynthSR", "-synthsr", &["mri_synthsr"]),
    ("SynthStrip", "-synthstrip", &["mri_synthstrip"]),
    ("UseSynthSeg", "-synthseg", &["mri_synthseg"]),
    (
        "CblumFromSynthSeg",
        "-cblum-from-synthseg",
        &["mri_synthseg"],
    ),
    ("SynthSegForSurf", "-synthseg-for-surf", &["mri_synthseg"]),
    (
        "FixVSinus",
        "-fix-vsinus",
        &["mri_synthseg", "mri_vsinus_seg"],
    ),
    ("UseSamseg", "-samseg", &["samseg", "samseg2recon"]),
    ("DoDeface", "-deface", &["mri_deface"]),
    ("DoSamsegReg", "-samseg-reg", &["run_samseg"]),
    ("UseMincMritotal", "-use-mritotal", &["talairach"]),
    (
        "UseSynthMorph",
        "-synthmorph",
        &["rca-talairach", "fs-synthmorph-reg"],
    ),
    ("FixMCADura", "-fix-mca-dura", &["mri_mcadura_seg"]),
    ("DoMultiStrip", "-multistrip", &["mri_log_likelihood"]),
    ("DoGcut", "-gcut", &["mri_gcut"]),
    ("DoRemoveNeck", "-rmneck", &["mri_remove_neck"]),
    ("FixEntoWM", "-fix-ento-wm", &["mri_entowm_seg"]),
    ("TopoFitLevel", "-topofit", &["topofit"]),
    ("DoCortexLabel", "-cortex-label", &["label-cortex"]),
    ("DoSurfReg", "-surfreg", &["rca-surfreg"]),
    ("UseHighMyelin", "-highmyelin", &["mris_apply_reg"]),
    ("DoConf2Hires", "-conf2hires", &["conf2hires"]),
    ("DoT2pial", "-T2pial", &["bbregister"]),
    ("DoFLAIRpial", "-FLAIRpial", &["bbregister"]),
    ("DoPctSurfCon", "-pctsurfcon", &["pctsurfcon"]),
    ("DoLabelV1", "-label-v1", &["predict_v1.sh"]),
    (
        "DoLabelExvivoEC",
        "-label-exvivo-ec-avg",
        &["mris_spherical_average"],
    ),
    ("DoLocalGyriIndex", "-lgi", &["mris_compute_lgi"]),
    ("DoQdecCache", "-qcache", &["mris_preproc"]),
    ("DoVnoMatchCheck", "-vno-check", &["vno_match_check"]),
    (
        "DoSubfields",
        "-subfields",
        &[
            "segmentHA_T1.sh",
            "segmentThalamicNuclei.sh",
            "segmentBS.sh",
        ],
    ),
];

/// The switches of [`WANTED`] that say how a step works: they count when the step runs.
const HOW: &[(&str, &str)] = &[
    ("DoSynthSR", "DoMotionCor"),
    ("DoSamsegReg", "DoTalairach"),
    ("UseMincMritotal", "DoTalairach"),
    ("DoMultiStrip", "DoSkullStrip"),
    ("DoGcut", "DoSkullStrip"),
];

impl Recon<'_, '_> {
    /// Stops a run that asks for a step that is not ported yet, before it writes into the subject's
    /// folder; with `-dontrun`, only a note.
    pub(super) fn not_ported(&mut self) -> Flow {
        let mut waiting: Vec<&str> = WAITING
            .iter()
            .filter(|(switch, _)| self.v.on(switch))
            .map(|(_, flag)| *flag)
            .collect();
        if self.v.on("DoCreateBaseInput") && self.v.on("DoCreateBaseSubj") {
            waiting.push("-base");
        }
        if waiting.is_empty() {
            return self.no_program();
        }
        let list = waiting.join(" ");
        if self.v.on("RunIt") {
            let _ = writeln!(
                self.sh.err,
                "larmorx: recon-all: these steps are not ported yet: {list}"
            );
            return Err(1);
        }
        let _ = writeln!(
            self.sh.err,
            "larmorx: recon-all: -dontrun: the lines of these steps are not reproduced yet: {list}"
        );
        Ok(())
    }

    /// Stops a run that needs a program there is no way to run, before it writes into the subject's folder.
    fn no_program(&mut self) -> Flow {
        if !self.v.on("RunIt") {
            return Ok(());
        }
        let mut missing: Vec<String> = Vec::new();
        for (switch, flag, programs) in WANTED {
            let step = HOW.iter().find(|(how, _)| how == switch);
            if !self.v.on(switch) || step.is_some_and(|(_, step)| !self.v.on(step)) {
                continue;
            }
            for p in *programs {
                if !crate::runner::there_is(self.sh, p) {
                    missing.push(format!("{p} ({flag})"));
                }
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        let list = missing.join(", ");
        let _ = writeln!(
            self.sh.err,
            "larmorx: recon-all: these programs are not ported yet, nor on the PATH: {list}"
        );
        Err(1)
    }

    /// The steps, in the script's order.
    pub(super) fn steps(&mut self) -> Flow {
        let dir = self.v.text("subjdir");
        self.inputs()?;
        self.other_inputs()?;
        self.v.one("origvol", format!("{dir}/mri/orig.mgz"));
        self.v.one("rawavg", format!("{dir}/mri/rawavg.mgz"));
        if self.v.on("DoMotionCor") {
            self.motion_correction()?;
        }
        self.average_to_orig()?;
        self.synthstrip()?;
        self.synthseg()?;
        self.samseg()?;
        self.atlas_mask()?;
        self.deface()?;
        self.talairach_steps()?;
        self.bias_correction()?;
        self.normalization()?;
        self.vessels()?;
        self.skull_strip()?;
        self.atlas_registration()?;
        self.atlas_normalization()?;
        self.atlas_warp()?;
        self.neck()?;
        self.entorhinal()?;
        self.atlas_labels()?;
        self.corpus_callosum()?;
        self.merged_labels()?;
        self.normalization2()?;
        self.mask_final_volume()?;
        self.white_matter()?;
        self.fill()?;
        self.fitted_surfaces()?;
        self.tessellated()?;
        self.first_shapes()?;
        self.topology()?;
        self.intensity_limits()?;
        self.stop_mask()?;
        self.first_white()?;
        self.cortex_labels()?;
        self.second_shapes()?;
        self.curvatures()?;
        self.sphere()?;
        self.surface_registration()?;
        self.registration_measures()?;
        self.parcellation()?;
        self.myelin_label()?;
        self.own_voxels()?;
        self.white_and_pial()?;
        self.second_image()?;
        self.surface_measures()?;
        self.curvature_table()?;
        self.ribbon()?;
        self.more_parcellations()?;
        self.contrast_table()?;
        self.dark_voxels()?;
        self.last_segmentation()?;
        self.brain_volumes()?;
        self.segmentation_of_cortex()?;
        self.segmentation_of_white()?;
        self.parcel_tables()?;
        self.segmentation_table()?;
        self.cortex_segmentation_table()?;
        self.brodmann_areas()?;
        self.visual_cortex()?;
        self.entorhinal_cortex()?;
        self.folding_index()?;
        self.smoothed_measures()?;
        self.vertex_check()?;
        self.other_scripts()
    }
}
