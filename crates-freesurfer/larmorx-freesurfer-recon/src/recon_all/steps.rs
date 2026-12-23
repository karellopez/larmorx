// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's steps (`scripts/recon-all` 1190-5896).
//!
//! Ported: the inputs and the motion correction (`first_steps.rs`), the links that stand for
//! `mri_em_register`'s transforms when it does not run (always made).
//! [`WAITING`] lists the switches whose steps are not ported yet.

use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;

/// The switches of steps that are not ported yet, with the flag that asks for each.
const WAITING: &[(&str, &str)] = &[
    ("longitudinal", "-long"),
    ("SynthStrip", "-synthstrip"),
    ("UseSynthSeg", "-synthseg"),
    ("CblumFromSynthSeg", "-cblum-from-synthseg"),
    ("SynthSegForSurf", "-synthseg-for-surf"),
    ("FixVSinus", "-fix-vsinus"),
    ("UseSamseg", "-samseg"),
    ("DoDeface", "-deface"),
    ("DoTalairach", "-talairach"),
    ("DoTalCheck", "-tal-check"),
    ("UseSynthMorph", "-synthmorph"),
    ("DoNuIntensityCor", "-nuintensitycor"),
    ("SkipNuIntensityCor", "-skip-nu-intensity-cor"),
    ("DoNormalization", "-normalization"),
    ("FixMCADura", "-fix-mca-dura"),
    ("DoSkullStrip", "-skullstrip"),
    ("DoGCAReg", "-gcareg"),
    ("DoCANormalize", "-canorm"),
    ("DoCAReg", "-careg"),
    ("DoRemoveNeck", "-rmneck"),
    ("DoSkullLTA", "-skull-lta"),
    ("FixEntoWM", "-fix-ento-wm"),
    ("DoCALabel", "-calabel"),
    ("DoCCSeg", "-ccseg"),
    ("DoASegMerge", "-asegmerge"),
    ("DoNormalization2", "-normalization2"),
    ("DoMaskBFS", "-maskbfs"),
    ("DoSegmentation", "-segmentation"),
    ("DoFill", "-fill"),
    ("DoTessellate", "-tessellate"),
    ("DoSmooth1", "-smooth1"),
    ("DoInflate1", "-inflate1"),
    ("DoQSphere", "-qsphere"),
    ("DoFix", "-fix"),
    ("DoAutoDetGWStats", "-autodetgwstats"),
    ("DoWhitePreAparc", "-white-preaparc"),
    ("DoCortexLabel", "-cortex-label"),
    ("DoSmooth2", "-smooth2"),
    ("DoInflate2", "-inflate2"),
    ("DoCurvHK", "-curvHK"),
    ("DoSphere", "-sphere"),
    ("DoSurfReg", "-surfreg"),
    ("DoJacobianWhite", "-jacobian_white"),
    ("DoJacobianDist0", "-jacobian_dist0"),
    ("DoAvgCurv", "-avgcurv"),
    ("DoCortParc", "-cortparc"),
    ("DoWhiteSurfs", "-white"),
    ("DoPialSurfs", "-pial"),
    ("DoT2pial", "-T2pial"),
    ("DoFLAIRpial", "-FLAIRpial"),
    ("DoConf2Hires", "-conf2hires"),
    ("DoSurfVolume", "-surfvolume"),
    ("DoCurvStats", "-curvstats"),
    ("DoCortRibbonVolMask", "-cortribbon"),
    ("DoCortParc2", "-cortparc2"),
    ("DoCortParc3", "-cortparc3"),
    ("DoPctSurfCon", "-pctsurfcon"),
    ("DoRelabelHypos", "-hyporelabel"),
    ("DoAPas2ASeg", "-apas2aseg"),
    ("DoAParc2ASeg", "-aparc2aseg"),
    ("DoWMParc", "-wmparc"),
    ("DoParcStats", "-parcstats"),
    ("DoParcStats2", "-parcstats2"),
    ("DoParcStats3", "-parcstats3"),
    ("DoAParcASegStats", "-aparc+aseg-stats"),
    ("DoSegStats", "-segstats"),
    ("DoBaLabels", "-balabels"),
    ("DoLabelV1", "-label-v1"),
    ("DoLabelExvivoEC", "-label-exvivo-ec-avg"),
    ("DoLocalGyriIndex", "-lgi"),
    ("DoQdecCache", "-qcache"),
    ("DoVnoMatchCheck", "-vno-check"),
    ("DoSubfields", "-subfields"),
    ("DoRestart", "-restart"),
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
        for (name, flag) in [
            ("EMRegMaskArg", "-emregmask"),
            ("TermScriptList", "-termscript"),
        ] {
            if !self.v.words(name).is_empty() {
                waiting.push(flag);
            }
        }
        if self.v.on("DoCreateBaseInput") && self.v.on("DoCreateBaseSubj") {
            waiting.push("-base");
        }
        if waiting.is_empty() {
            return Ok(());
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
        self.atlas_links()
    }

    /// Without `mri_em_register` (`-no-emreg-strip`, `-no-emreg-aseg`) the Talairach transform stands
    /// for its result: a link of its name.
    fn atlas_links(&mut self) -> Flow {
        let dir = format!("{}/mri/transforms", self.v.text("subjdir"));
        self.sh.pushd(&dir, true)?;
        for (switch, link) in [
            ("EMRegStrip", "talairach_with_skull.lta"),
            ("EMRegAseg", "talairach.lta"),
        ] {
            if self.v.on(switch) {
                continue;
            }
            self.log("LF CF", &format!("ln -sf talairach.xfm.lta {link}"));
            if self.v.on("RunIt") {
                self.sh.rm_f(link);
                self.link("talairach.xfm.lta", link);
            }
        }
        self.sh.popd(true)
    }

    /// `ln -s to name`; where the system has no such links (Windows without the right), a copy.
    fn link(&mut self, to: &str, name: &str) {
        let at = self.sh.path(name);
        #[cfg(unix)]
        let done = std::os::unix::fs::symlink(to, &at);
        #[cfg(windows)]
        let done = std::os::windows::fs::symlink_file(to, &at)
            .or_else(|_| std::fs::copy(self.sh.path(to), &at).map(|_| ()));
        if let Err(e) = done {
            let why = larmorx_freesurfer_volumes::script::reason(&e);
            let line = format!("ln: failed to create symbolic link '{name}': {why}");
            self.log("LF", &line);
        }
    }
}
