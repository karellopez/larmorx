// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's intensity steps: the bias taken away (`-nuintensitycor`: `nu.mgz`, `scripts/recon-all`
//! 2044-2116), the white matter brought to 110 (`-normalization`: `T1.mgz`, 2118-2217;
//! `-normalization2`: `brain.mgz`, 3116-3158), and the volume the final surfaces are placed on
//! (`-maskbfs`: `brain.finalsurfs.mgz`, 3160-3252).

use larmorx_core::defects::FS_1828;
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, words};

/// Which of the two normalizations a command is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    First,
    Second,
}

impl Recon<'_, '_> {
    /// `-nuintensitycor`, or `-skip-nu-intensity-cor`: a link instead.
    pub(super) fn bias_correction(&mut self) -> Flow {
        if self.v.on("DoNuIntensityCor") {
            self.title("Nu Intensity Correction");
            self.in_mri()?;
            if self.needs_update("nu.mgz", &["orig.mgz"]) {
                self.bias_corrected()?;
            }
            let date = format!("{}\n", self.sh.date());
            let f = format!("{}/nu.touch", self.v.text("touchdir"));
            crate::common::write_file(self.sh, &f, &date)?;
        }
        if self.v.on("SkipNuIntensityCor") {
            let mri = self.of_subject("mri");
            self.sh.pushd(&mri, true)?;
            self.link("orig.mgz", "nu.mgz");
            self.sh.popd(true)?;
        }
        Ok(())
    }

    fn bias_corrected(&mut self) -> Flow {
        let expert = self.expert("mri_nu_correct.mni");
        let mut c = words("mri_nu_correct.mni --i orig.mgz --o nu.mgz");
        if self.v.on("DoNuMakeUchar") {
            // the Talairach transform finds the ball of white matter that gets the value 110
            let xfm = "transforms/talairach.xfm";
            if !self.sh.exists(xfm) && self.v.on("RunIt") {
                self.log("LF", &format!("WARNING: {xfm} does not exist!"));
                self.log("LF", "It will not be used by mri_nu_correct.mni.");
            } else {
                c.extend(["--uchar".into(), xfm.into()]);
            }
        }
        if self.v.on("ConformMin") {
            c.push("--cm".into());
        }
        if self.v.on("DoNuIntensityCor3T") {
            self.v.one("NuIterations", "1");
            c.extend(words("--proto-iters 1000 --distance 50"));
        }
        c.push("--n".into());
        c.extend_from_slice(self.v.words("NuIterations"));
        self.ants_bias(&mut c);
        c.extend(expert);
        self.step(Timed::Asked, c)?;
        let mut c = words("mri_add_xform_to_header -c");
        c.push(self.of_subject("mri/transforms/talairach.xfm"));
        c.extend(words("nu.mgz nu.mgz"));
        self.step(Timed::Asked, c)
    }

    /// The options of `mri_normalize` that both normalizations take from recon-all's.
    fn normalize_options(&mut self, c: &mut Vec<String>, pass: Pass, points: bool) {
        self.seed(c);
        let (b, n) = match pass {
            Pass::First => ("Norm1_b", "Norm1_n"),
            Pass::Second => ("Norm2_b", "Norm2_n"),
        };
        if points && self.v.on("UseControlPoints") {
            c.push("-f".into());
            c.extend_from_slice(self.v.words("ControlPointsFile"));
        }
        for (name, flag) in [("Norm3dIters", "-n"), (b, "-b"), (n, "-n")] {
            self.with_value(c, flag, name);
        }
        self.sequence(c);
    }

    /// `-seed <number>`, unless `-randomness`.
    pub(super) fn seed(&self, c: &mut Vec<String>) {
        if self.v.on("NoRandomness") {
            c.push("-seed".into());
            c.extend_from_slice(self.v.words("RngSeed"));
        }
    }

    /// `flag $name` when the variable has a word.
    pub(super) fn with_value(&self, c: &mut Vec<String>, flag: &str, name: &str) {
        if !self.v.words(name).is_empty() {
            c.push(flag.into());
            c.extend_from_slice(self.v.words(name));
        }
    }

    /// `-mprage`, `-washu_mprage`.
    pub(super) fn sequence(&self, c: &mut Vec<String>) {
        for (switch, flag) in [("IsMPRAGE", "-mprage"), ("IsWashuMPRAGE", "-washu_mprage")] {
            if self.v.on(switch) {
                c.push(flag.into());
            }
        }
    }

    /// `-normalization`.
    pub(super) fn normalization(&mut self) -> Flow {
        if !self.v.on("DoNormalization") {
            return Ok(());
        }
        self.title("Intensity Normalization");
        self.in_mri()?;
        self.folder();
        let expert = self.expert("mri_normalize");
        let longitudinal = self.v.on("longitudinal");
        if longitudinal && self.v.on("UseLongbaseCtrlVol") {
            self.normalization_of_base()?;
            return self.touched("inorm1.touch");
        }
        if longitudinal {
            // (no Talairach step, so no orig_nu.mgz yet)
            let mut c = words("mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz");
            let distance = if self.v.on("DoNuIntensityCor3T") {
                50
            } else {
                200
            };
            c.extend(words(&format!(
                "--n 1 --proto-iters 1000 --distance {distance}"
            )));
            let expert = self.expert("mri_nu_correct.mni");
            self.ants_bias(&mut c);
            c.extend(expert);
            self.command(c);
            self.go_into("orig_nu.log")?;
        }
        let expert = if longitudinal {
            self.options_of_another(expert)
        } else {
            expert
        };
        let mut c = words("mri_normalize -g");
        c.extend_from_slice(self.v.words("NormMaxGrad"));
        self.normalize_options(&mut c, Pass::First, true);
        if self.v.on("ConformMin") {
            c.push("-noconform".into());
        }
        if self.v.on("DoCreateBaseSubj") {
            // the time points start from the base's control points
            c.extend(words("-W ctrl_vol.mgz bias_vol.mgz"));
        }
        c.extend(expert);
        c.extend(words("nu.mgz T1.mgz"));
        self.step(Timed::Asked, c)?;
        self.touched("inorm1.touch")
    }

    /// In a time point the script gives `mri_normalize` the last list of expert options it made: the bias
    /// correction's.
    fn options_of_another(&mut self, own: Vec<String>) -> Vec<String> {
        let last = self.v.words("xopts").to_vec();
        if last == own {
            return own;
        }
        let list = last.join(" ");
        if self.sh.reproduce() {
            self.sh.notice(
                &FS_1828,
                format!("recon-all: mri_normalize gets mri_nu_correct.mni's expert options ({list}), as in FreeSurfer"),
            );
            last
        } else {
            self.sh.notice(
                &FS_1828,
                format!("recon-all: mri_normalize gets its own expert options (FreeSurfer's script gives it mri_nu_correct.mni's: {list})"),
            );
            own
        }
    }

    /// The normalization of a time point with the control points of its base
    /// (`-uselongbasectrlvol`), made first when the base has none.
    fn normalization_of_base(&mut self) -> Flow {
        let base = format!("{}/mri", self.v.text("longbasedir"));
        let kept = [
            format!("{base}/ctrl_vol.mgz"),
            format!("{base}/bias_vol.mgz"),
        ];
        if kept.iter().any(|f| !self.sh.exists(f)) {
            let id = self.v.text("longbaseid");
            self.log(
                "LF",
                &format!("Recompute intensity norm to create {id} ctrl_vol.mgz"),
            );
            let mut c = words("mri_normalize");
            self.normalize_options(&mut c, Pass::First, false);
            c.extend(["-mask".into(), format!("{base}/brain.mgz"), "-W".into()]);
            c.extend(kept.clone());
            c.extend([format!("{base}/nu.mgz"), format!("{base}/T1_tmp.mgz")]);
            self.step(Timed::Asked, c)?;
            if !self.sh.exists(&kept[0]) {
                self.log(
                    "LF",
                    "ERROR: unable to generate cntl-point volume for longbase",
                );
                return self.error_exit();
            }
            self.sh.rm_f(&format!("{base}/T1_tmp.mgz"));
        }
        let own = self.of_subject("mri");
        let mut c = words("mri_normalize");
        self.seed(&mut c);
        c.push("-w".into());
        c.extend([format!("{own}/ctrl_vol.mgz"), format!("{own}/bias_vol.mgz")]);
        c.push("-l".into());
        c.extend(kept);
        c.extend([format!("{own}/nu.mgz"), format!("{own}/T1.mgz")]);
        self.step(Timed::Asked, c)
    }

    /// `-normalization2`: the brain alone, its white matter known from the segmentation.
    pub(super) fn normalization2(&mut self) -> Flow {
        if !self.v.on("DoNormalization2") {
            return Ok(());
        }
        self.title("Intensity Normalization2");
        self.in_mri()?;
        let points = self.v.text("ControlPointsFile");
        let no_norm = self.v.on("NoNormMGZ");
        let mut sources = vec!["aseg.presurf.mgz", "brainmask.mgz"];
        if self.v.on("UseControlPoints") {
            sources.push(&points);
        }
        if !no_norm {
            sources.push("norm.mgz");
        }
        if !self.needs_update("brain.mgz", &sources) {
            return Ok(());
        }
        let expert = self.expert("mri_normalize");
        let mut c = words("mri_normalize");
        self.normalize_options(&mut c, Pass::Second, true);
        if self.v.on("ConformMin") {
            c.push("-noconform".into());
        }
        if self.v.on("UseAseg") && !self.v.on("NoAsegInorm2") {
            c.extend(words("-aseg aseg.presurf.mgz"));
        }
        if no_norm {
            c.extend(expert);
            c.extend(words("brainmask.mgz brain.mgz"));
        } else {
            c.extend(words("-mask brainmask.mgz"));
            c.extend(expert);
            c.extend(words("norm.mgz brain.mgz"));
        }
        self.folder();
        self.step(Timed::Asked, c)?;
        self.touched("inorm2.touch")
    }

    /// `-maskbfs`: the normalized brain without what is not brain, a person's edits put back.
    pub(super) fn mask_final_volume(&mut self) -> Flow {
        if !self.v.on("DoMaskBFS") {
            return Ok(());
        }
        const TO: &str = "brain.finalsurfs.mgz";
        const EDITED: &str = "brain.finalsurfs.manedit.mgz";
        self.title("Mask BFS");
        self.in_mri()?;
        let mut c = words("mri_mask -T 5");
        c.extend(self.expert("mri_mask"));
        c.extend(["brain.mgz", "brainmask.mgz", TO].map(str::to_owned));
        self.folder();
        self.step(Timed::Asked, c)?;
        if self.v.on("RunIt") {
            for (switch, mask) in [("FixMCADura", "mcadura"), ("FixVSinus", "vsinus")] {
                if self.v.on(switch) {
                    let mut c = words("mri_mask -oval 1 -invert");
                    c.extend([TO.into(), self.v.text(mask), TO.into()]);
                    self.step(Timed::Asked, c)?;
                }
            }
        }
        let transfer = words("mri_mask -transfer 255 -keep_mask_deletion_edits");
        if self.sh.exists(EDITED) {
            let mut c = transfer;
            c.extend([TO, EDITED, TO].map(str::to_owned));
            return self.step(Timed::Asked, c);
        }
        if self.v.on("longitudinal") {
            let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
            let of_base = self.v.on("LongTransferBaseBFS");
            let from = self.v.text(if of_base { "longbaseid" } else { "tpNid" });
            let from = format!("{subjects}/{from}/mri/{EDITED}");
            if self.sh.exists(&from) && !self.v.on("LongSamseg") {
                let mut c = transfer;
                if !of_base {
                    self.with_value(&mut c, "-xform", "tpNtobase_regfile");
                }
                c.extend([TO.into(), from, TO.into()]);
                self.step(Timed::Asked, c)?;
            }
        }
        let level = self.v.text("IntensityBFS");
        for (switch, key, fix) in [
            ("FixEntoWM", "bfsfixentowm", "-sa-fix-ento-wm entowm.mgz 2"),
            ("FixACJ", "bfsfixacj", "-sa-fix-acj aseg.presurf.mgz"),
        ] {
            if self.v.on(switch) {
                let mut c = words(&format!("mri_edit_wm_with_aseg {fix} {level} {level}"));
                c.extend(self.expert(key));
                c.extend([TO, TO].map(str::to_owned));
                self.step(Timed::Asked, c)?;
            }
        }
        self.plain_command("LF", words(&format!("cp {TO} {EDITED}")));
        self.go_unlogged()
    }
}
