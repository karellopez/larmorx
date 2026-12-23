// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's registration of the cortex to the average subject (`scripts/recon-all` 4169-4395): the
//! inflated surface on a sphere (`-sphere`), its registration (`-surfreg`), how much it stretches
//! (`-jacobian_white`, `-jacobian_dist0`), the average folding on the subject (`-avgcurv`), the
//! parcellation of the cortex (`-cortparc`) and the label of the densely myelinated cortex.

use larmorx_core::defects::FS_1834;
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, Title, words};
use super::hemispheres::Each;

impl Recon<'_, '_> {
    /// `-sphere`: `sphere`.
    pub(super) fn sphere(&mut self) -> Flow {
        if !self.v.on("DoSphere") {
            return Ok(());
        }
        let step = Each {
            title: "Sphere",
            folder: "scripts",
            file: "mris_sphere",
            touch: "sphmorph.touch",
        };
        if self.v.on("longitudinal") {
            // (the base's)
            for hemi in self.hemispheres() {
                self.title(&format!("Sphere {hemi}"));
                let folder = self.of_subject("scripts");
                self.cd(&folder)?;
                self.folder();
            }
            return Ok(());
        }
        self.each_with(&step, Title::Usual, true, |r, hemi| {
            let mut c = words("mris_sphere -threads");
            c.push(r.threads());
            r.seed(&mut c);
            if r.v.on("UseNoNeg") {
                c.extend(words("-remove_negative 1"));
            }
            c.extend(r.expert("mris_sphere"));
            c.push(format!("../surf/{hemi}.inflated"));
            c.push(format!("../surf/{hemi}.sphere"));
            c
        })
    }

    /// `-surfreg`: `sphere.reg`.
    pub(super) fn surface_registration(&mut self) -> Flow {
        if !self.v.on("DoSurfReg") {
            return Ok(());
        }
        let mut c = words("rca-surfreg --s");
        c.extend([self.v.text("subjid"), "--threads".into(), self.threads()]);
        c.extend(["--tif-path".into(), self.v.text("AvgCurvTifPath")]);
        c.extend(["--tif-name".into(), self.v.text("AvgCurvTif")]);
        self.only_hemisphere(&mut c, "");
        if self.v.on("longitudinal") {
            self.with_value(&mut c, "--long", "longbaseid");
        }
        for (switch, flag) in [
            ("UseNoNeg", "--usenoneg"),
            ("JosaReg", "--josa"),
            ("ForceUpdate", "--force"),
        ] {
            if self.v.on(switch) {
                c.push(flag.into());
            }
        }
        if let Some(file) = self.v.words("XOptsFile").first().cloned() {
            // (`if($XOptsFile)`: a file's name is no number)
            if self.sh.reproduce() {
                self.sh.notice(
                    &FS_1834,
                    "recon-all: -surfreg with an expert-options file: ends as in FreeSurfer",
                );
                return self.sh.stop("if: Expression Syntax.");
            }
            self.sh.notice(
                &FS_1834,
                "recon-all: -surfreg with an expert-options file: rca-surfreg gets it (FreeSurfer's script stops there)",
            );
            c.extend(["--expert".into(), file]);
        }
        let line = format!("#@# Surf Reg  {}", self.sh.date());
        self.log("SF LF CF", &line);
        self.v.put("cmd", c.clone());
        if self.v.on("RunIt") {
            self.log("LF", &c.join(" "));
        }
        self.go(Timed::Asked)
    }

    /// `-jacobian_white`, `-jacobian_dist0`, `-avgcurv`.
    pub(super) fn registration_measures(&mut self) -> Flow {
        if self.v.on("DoJacobianWhite") {
            let step = Each {
                title: "Jacobian white",
                folder: "scripts",
                file: "mris_jacobian",
                touch: "jacobian_white.touch",
            };
            self.each(&step, |_, hemi| {
                words(&format!(
                    "mris_jacobian ../surf/{hemi}.white.preaparc ../surf/{hemi}.sphere.reg ../surf/{hemi}.jacobian_white"
                ))
            })?;
        }
        if self.v.on("DoJacobianDist0") {
            let step = Each {
                title: "Jacobian dist0",
                folder: "scripts",
                file: "mris_register",
                touch: "jacobian_dist0.touch",
            };
            self.each(&step, |r, hemi| {
                let mut c = words(&format!(
                    "mris_register -curv -norot -jacobian ../surf/{hemi}.jacobian_dist0 -dist 0"
                ));
                c.extend(r.expert("mris_register"));
                c.push(format!("../surf/{hemi}.sphere.reg"));
                c.push(r.folding_atlas(hemi));
                c.push(format!("../surf/{hemi}.sphere.dist0.jacobian.reg"));
                c
            })?;
        }
        if self.v.on("DoAvgCurv") {
            let step = Each {
                title: "AvgCurv",
                folder: "scripts",
                file: "mrisp_paint",
                touch: "avgcurv.touch",
            };
            self.each(&step, |r, hemi| {
                let mut c = words("mrisp_paint -a 5");
                c.extend(r.expert("mrisp_paint"));
                c.push(format!("{}#6", r.folding_atlas(hemi)));
                c.push(format!("../surf/{hemi}.sphere.reg"));
                c.push(format!("../surf/{hemi}.avg_curv"));
                c
            })?;
        }
        Ok(())
    }

    /// The average folding of a hemisphere.
    fn folding_atlas(&self, hemi: &str) -> String {
        format!(
            "{}/{hemi}.{}",
            self.v.text("AvgCurvTifPath"),
            self.v.text("AvgCurvTif")
        )
    }

    /// `-cortparc`: `aparc.annot`.
    pub(super) fn parcellation(&mut self) -> Flow {
        if !self.v.on("DoCortParc") {
            return Ok(());
        }
        let step = Each {
            title: "Cortical Parc",
            folder: "scripts",
            file: "mris_ca_label",
            touch: "aparc.touch",
        };
        self.each_with(&step, Title::Parcellation, false, |r, hemi| {
            r.parcelling(hemi, "GCS", "aparc")
        })
    }

    /// `mris_ca_label` with the atlas a variable names, into the annotation `name`.
    pub(super) fn parcelling(&mut self, hemi: &str, atlas: &str, name: &str) -> Vec<String> {
        let mut c = words("mris_ca_label");
        if self.v.on("UseAseg") {
            c.push("-l".into());
            c.push(format!("../label/{hemi}.cortex.label"));
            c.push("-aseg".into());
            c.push(format!("../mri/{}", self.v.text("AsegForSurf")));
        }
        self.seed(&mut c);
        c.extend(self.expert("mris_ca_label"));
        if self.v.on("longitudinal") {
            let base = self.v.text("longbasedir");
            c.extend(words("-long -R"));
            c.push(format!("{base}/label/{hemi}.{name}.annot"));
        }
        c.extend([self.v.text("subjid"), hemi.to_owned()]);
        c.push(format!("../surf/{hemi}.sphere.reg"));
        c.push(format!(
            "{}/{hemi}.{}",
            self.v.text("GCSDIR"),
            self.v.text(atlas)
        ));
        c.push(format!("../label/{hemi}.{name}.annot"));
        c
    }

    /// The average subject's label of the densely myelinated cortex on the subject.
    pub(super) fn myelin_label(&mut self) -> Flow {
        if !self.v.on("UseHighMyelin") {
            return Ok(());
        }
        let average = format!("{}/subjects/fsaverage", self.home());
        for hemi in self.hemispheres() {
            let line = format!("#@# HighMyelinLabel {hemi} {}", self.sh.date());
            self.log("LF CF", &line);
            let to = format!("{}/{hemi}.high-myelin.label", self.v.text("ldir"));
            let own = format!("{}/{hemi}.sphere.reg", self.v.text("sdir"));
            let label = format!("{average}/label/{hemi}.high-myelin.label");
            let sphere = format!("{average}/surf/{hemi}.sphere.reg");
            if !self.needs_update(&to, &[&sphere, &label, &own]) {
                self.log(
                    "LF CF",
                    &format!("   {hemi}.high-myelin.label update not needed"),
                );
                continue;
            }
            let c = format!("mris_apply_reg --src-label {label} --streg {sphere} {own} --trg {to}");
            self.v.put("cmd", words(&c));
            self.go(Timed::Asked)?;
        }
        Ok(())
    }
}
