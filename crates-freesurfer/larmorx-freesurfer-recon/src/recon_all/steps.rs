// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's steps (`scripts/recon-all` 1190-5896), in the script's order.
//!
//! [`WANTED`] lists the programs a switch needs that had no port when it was written.

use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;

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
    /// Stops a run that needs a program there is no way to run, before it writes into the subject's folder.
    pub(super) fn no_program(&mut self) -> Flow {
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
        // (another package's program, in the place of the two flags' above)
        let others = ["UseMincMritotal", "DoSamsegReg"];
        let own = self.v.on("DoTalairach") && !self.v.any(&others) && !self.v.on("longitudinal");
        let avi = own.then_some(("talairach_avi", "-talairach"));
        for (p, flag) in self.longitudinal_programs().into_iter().chain(avi) {
            if !crate::runner::there_is(self.sh, p) {
                missing.push(format!("{p} ({flag})"));
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        // (the checks made `-long`'s folder: an empty one goes again)
        if self.v.on("longitudinal") {
            let _ = std::fs::remove_dir(self.sh.path(&self.v.text("subjdir")));
        }
        let list = missing.join(", ");
        let _ = writeln!(
            self.sh.err,
            "larmorx: recon-all: there is no way to run these programs: {list}: neither a port nor your own FreeSurfer's on the PATH"
        );
        for a in crate::runner::APART {
            if missing.iter().any(|m| m.starts_with(a.prog)) {
                let _ = writeln!(
                    self.sh.err,
                    "larmorx: recon-all: {} is in larmorx's program {} ({} names its file)",
                    a.prog, a.ours, a.var
                );
            }
        }
        Err(1)
    }

    /// The steps, in the script's order.
    pub(super) fn steps(&mut self) -> Flow {
        self.steps_to_labels()?;
        self.restart()?;
        self.steps_after_labels()
    }

    /// The steps before `-restart`'s place; none when the run starts again there.
    fn steps_to_labels(&mut self) -> Flow {
        if self.again {
            return Ok(());
        }
        let dir = self.v.text("subjdir");
        self.time_point()?;
        self.inputs()?;
        self.other_inputs()?;
        self.base_of_points()?;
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
        self.atlas_labels()
    }

    fn steps_after_labels(&mut self) -> Flow {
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
