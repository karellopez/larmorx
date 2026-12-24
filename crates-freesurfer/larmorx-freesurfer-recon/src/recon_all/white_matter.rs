// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's white matter (`scripts/recon-all` 3254-3560): the segmentation with a person's edits
//! (`-segmentation`: `wm.mgz`), and the two hemispheres filled, each with a value of its own
//! (`-fill`: `filled.mgz`).

use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, words};
use crate::common::truth;

const WHITE: &str = "wm.mgz";
const FOUND: &str = "wm.seg.mgz";

impl Recon<'_, '_> {
    /// `-segmentation`.
    pub(super) fn white_matter(&mut self) -> Flow {
        if !self.v.on("DoSegmentation") {
            return Ok(());
        }
        self.title("WM Segmentation");
        self.in_mri()?;
        let clean = self.v.on("DoCleanWM");
        let edited = !clean && self.sh.exists(WHITE) && self.white_edits()?;
        if self.v.on("WMSegFromASeg") {
            self.white_of_labels()?;
        } else {
            self.white_of_intensities(clean)?;
        }
        let labels = self.v.words("AsegForSurf").to_vec();
        if self.v.on("UseAseg") {
            let expert = self.expert("mri_edit_wm_with_aseg");
            let mut c = words("mri_edit_wm_with_aseg");
            if !clean {
                c.push("-keep-in".into());
            }
            if self.v.on("FixEntoWM") {
                c.extend(words("-fix-ento-wm entowm.mgz 3 255 255"));
            }
            if self.v.on("FixACJ") {
                c.push("-fix-acj".into());
                c.extend_from_slice(&labels);
                c.extend(words("255 255"));
            }
            if self.v.on("SynthSegForSurf") {
                c.extend(words("-wmsa aseg.presurf.mgz"));
            }
            if self.v.on("UseSynthSeg") {
                c.push("-fill-seg-wm".into());
            }
            c.extend(expert);
            c.extend([FOUND, "brain.mgz"].map(str::to_owned));
            c.extend_from_slice(&labels);
            c.push("wm.asegedit.mgz".into());
            self.step(Timed::Asked, c)?;
        }
        self.pretessellated(clean)?;
        for (switch, what, fix) in [
            (
                "FixEntoWM",
                "entowm",
                "-sa-fix-ento-wm entowm.mgz 3 255 255".to_owned(),
            ),
            (
                "FixACJ",
                "ACJ",
                format!("-sa-fix-acj {} 255 255", labels.join(" ")),
            ),
        ] {
            if self.v.on(switch) {
                // (mri_pretess changed it)
                self.log("LF CF", &format!("Fixing {what} in wm.mgz"));
                let c = format!("mri_edit_wm_with_aseg {fix} {WHITE} {WHITE}");
                self.step(Timed::Asked, words(&c))?;
            }
        }
        if self.v.on("longitudinal") && !edited && !self.v.on("LongSamseg") {
            self.edits_of_another()?;
        }
        self.touched("wmsegment.touch")
    }

    /// Whether a person edited the white matter of an earlier run: voxels of 255 (filled) or 1 (taken
    /// away). It is kept then, for the segmentation to take the edits from.
    fn white_edits(&mut self) -> Flow<bool> {
        for value in ["255", "1"] {
            let c = format!(
                "mri_binarize --i {WHITE} --min {value} --max {value} --o wm{value}.mgz --count wm{value}.txt"
            );
            self.step(Timed::No, words(&c))?;
        }
        self.step(Timed::No, words("rm wm1.mgz wm255.mgz"))?;
        let [filled, taken] = ["wm255.txt", "wm1.txt"].map(|f| {
            if !self.sh.exists(f) {
                return String::new();
            }
            let text = std::fs::read_to_string(self.sh.path(f)).unwrap_or_default();
            let first = text.lines().map(|l| l.split_whitespace().next());
            first.flatten().collect::<Vec<_>>().join(" ")
        });
        if filled == "0" && taken == "0" {
            return Ok(false);
        }
        self.log(
            "LF",
            &format!("Found wm edits: {taken} deletes, {filled} fills"),
        );
        self.step(Timed::No, words(&format!("cp {WHITE} {FOUND}")))?;
        Ok(true)
    }

    /// The white matter from the intensities (`mri_segment`).
    fn white_of_intensities(&mut self, clean: bool) -> Flow {
        let mut from = "brain.mgz";
        if self.v.on("DoAntsDenoising") {
            let to = "antsdn.brain.mgz";
            if self.needs_update(to, &[from]) {
                let c = format!("AntsDenoiseImageFs -i {from} -o {to}");
                self.step(Timed::Asked, words(&c))?;
            }
            from = to;
        }
        if !self.needs_update(FOUND, &[from]) {
            return Ok(());
        }
        let expert = self.expert("mri_segment");
        let mut c = words("mri_segment");
        c.push("-wsizemm".into());
        c.extend_from_slice(self.v.words("MriSegWsizemm"));
        if self.v.on("NoThicken") {
            c.extend(words("-thicken 0"));
        }
        if !clean && self.sh.exists(WHITE) && self.sh.exists(FOUND) {
            c.push("-keep".into());
        }
        self.sequence(&mut c);
        c.extend_from_slice(self.v.words("WMSeg_wlo"));
        c.extend_from_slice(self.v.words("WMSeg_ghi"));
        c.extend(expert);
        c.extend([from, FOUND].map(str::to_owned));
        self.step(Timed::Asked, c)?;
        let told = self.of_subject("scripts/wmseg-from-aseg");
        self.sh.rm_f(&told);
        Ok(())
    }

    /// `-wmseg-from-aseg`: the white matter of the labels.
    fn white_of_labels(&mut self) -> Flow {
        let mask = "wm.mask-from-aseg.presurf.mgz";
        for c in [
            format!("mri_binarize --i aseg.presurf.mgz --match 2 41 --o {mask}"),
            format!("mri_mask brain.mgz {mask} {FOUND}"),
            // (mri_edit_wm_with_aseg needs whole numbers of one byte)
            format!("mri_convert {FOUND} -odt uchar --no_scale 1 {FOUND}"),
        ] {
            self.step(Timed::Asked, words(&c))?;
        }
        let told = self.of_subject("scripts/wmseg-from-aseg");
        self.touch(&told);
        Ok(())
    }

    /// `mri_pretess`: no two voxels of white matter that touch at an edge or a corner only.
    fn pretessellated(&mut self, clean: bool) -> Flow {
        let expert = self.expert("mri_pretess");
        let mut c = words("mri_pretess");
        if !clean && self.sh.exists(WHITE) {
            c.push("-keep".into());
        }
        c.extend(expert);
        let from = if self.v.on("UseAseg") {
            "wm.asegedit.mgz"
        } else {
            FOUND
        };
        let norm = if self.v.on("NoNormMGZ") {
            "brain.mgz"
        } else {
            "norm.mgz"
        };
        c.extend([from, "wm", norm, WHITE].map(str::to_owned));
        self.step(Timed::Asked, c)
    }

    /// A time point gets the white matter edits of its base (`-uselongbasewmedits`) or of its own
    /// cross-sectional run.
    fn edits_of_another(&mut self) -> Flow {
        let mut c = words("mri_mask -transfer 255 -keep_mask_deletion_edits");
        let from = if self.v.on("UseLongbaseWMedits") {
            format!("{}/mri/{WHITE}", self.v.text("longbasedir"))
        } else {
            let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
            let from = format!("{subjects}/{}/mri/{WHITE}", self.v.text("tpNid"));
            if !self.sh.exists(&from) {
                return Ok(());
            }
            self.with_value(&mut c, "-xform", "tpNtobase_regfile");
            from
        };
        c.extend([WHITE.into(), from, WHITE.into()]);
        self.step(Timed::Asked, c)
    }

    /// `-fill`.
    pub(super) fn fill(&mut self) -> Flow {
        if self.v.on("longitudinal") {
            return self.filled_of_base();
        }
        if !self.v.on("DoFill") {
            return Ok(());
        }
        self.title("Fill");
        self.in_mri()?;
        let expert = self.expert("mri_fill");
        let mut c = words("mri_fill -a ../scripts/ponscc.cut.log");
        for (flag, name) in [
            ("-Pv", "PonsSeedCRS"),
            ("-Cv", "CCSeedCRS"),
            ("-lhv", "LHSeedCRS"),
            ("-rhv", "RHSeedCRS"),
        ] {
            self.with_value(&mut c, flag, name);
        }
        let lta = "transforms/talairach.lta";
        if self.sh.exists(lta) {
            c.extend(["-xform", lta].map(str::to_owned));
        }
        self.hemisphere_flags(&mut c, "-lhonly", "-rhonly");
        if self.v.on("UseAseg") {
            c.push("-segmentation".into());
            c.extend_from_slice(self.v.words("AsegForSurf"));
        }
        if !self.v.any(&["UseOldTopoFix", "NoNormMGZ"]) {
            c.extend(words("-topofix norm.mgz"));
        }
        let (to, auto) = ("filled.mgz", "filled.auto.mgz");
        let allowed = self.sh.var("FS_ALLOW_FILLED_EDIT").unwrap_or_default();
        let edits = truth(self.sh, &allowed)?;
        if edits {
            c.push("-ctab".into());
            c.push(format!("{}/SubCorticalMassLUT.txt", self.home()));
            if self.sh.exists(auto) && self.sh.exists(to) {
                c.extend(["-auto-man", auto, to, "../tmp/filled.edits.txt"].map(str::to_owned));
            }
        }
        c.extend(expert);
        c.extend([WHITE, to].map(str::to_owned));
        self.folder();
        self.step(Timed::Asked, c)?;
        if self.v.on("RunIt") && !self.sh.exists(auto) && edits {
            let c = words(&format!("cp {to} {auto}"));
            self.log("LF CF", &format!(" {}", c.join(" ")));
            self.v.put("cmd", c);
            self.go(Timed::No)?;
        }
        self.touched("fill.touch")
    }

    /// A time point starts from its base's filled hemispheres, and a person's edits of them.
    fn filled_of_base(&mut self) -> Flow {
        let own = format!("{}/filled.mgz", self.v.text("mdir"));
        if self.sh.exists(&own) {
            return Ok(());
        }
        let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
        let base = format!("{subjects}/{}/mri/filled.mgz", self.v.text("longbaseid"));
        let cmd = words(&format!("cp -p {base} {own}"));
        if !self.v.on("RunIt") {
            self.v.put("cmd", cmd);
            return Ok(());
        }
        self.plain_command("LF", cmd);
        self.go(Timed::No)
    }
}
