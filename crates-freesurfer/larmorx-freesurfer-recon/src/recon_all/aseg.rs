// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's segmentation of the subcortical structures (`scripts/recon-all` 2656-3114): the
//! registration to the atlas (`-gcareg`), the intensities brought to the atlas's (`-canorm`), the
//! nonlinear registration (`-careg`), the head without its neck and its registration (`-rmneck`,
//! `-skull-lta`), the entorhinal white matter (`-fix-ento-wm`), the labels (`-calabel`) with a person's edits
//! of an earlier run, the corpus callosum (`-ccseg`), the edits merged in (`-asegmerge`).

use larmorx_core::defects::{FS_1826, FS_1827};
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, Title, words};
use crate::common::words_of;

const LTA: &str = "transforms/talairach.lta";
/// The labels before recon-all changes them, and as a person may have edited them.
const AUTO: &str = "aseg.auto.mgz";
const PRESURF: &str = "aseg.presurf.mgz";
const EDITS: &str = "aseg.manedit.mgz";

impl Recon<'_, '_> {
    /// `$GCADIR/$GCA`: the atlas.
    fn atlas(&self) -> String {
        format!("{}/{}", self.v.text("GCADIR"), self.v.text("GCA"))
    }

    /// `name.ext`, or `name.<-gca-output-name>.ext`.
    fn named(&self, name: &str, ext: &str) -> String {
        if self.v.words("GCAOutputName").is_empty() {
            format!("{name}.{ext}")
        } else {
            format!("{name}.{}.{ext}", self.v.text("GCAOutputName"))
        }
    }

    /// `-gcareg`: `talairach.lta`.
    pub(super) fn atlas_registration(&mut self) -> Flow {
        if !self.v.on("DoGCAReg") {
            return Ok(());
        }
        self.title_as(Title::Shorter, "EM Registration");
        self.in_mri()?;
        self.folder();
        let expert = self.expert("mri_em_register");
        if self.v.on("longitudinal") {
            return Ok(());
        }
        let f = format!("{}/em_register.touch", self.v.text("touchdir"));
        if !self.v.on("EMRegAseg") {
            if self.v.on("RunIt") {
                self.sh.pushd("transforms", true)?;
                let name = self.named("talairach", "lta");
                self.link("talairach.xfm.lta", &name);
                self.sh.popd(true)?;
            }
            self.touch(&f);
            return Ok(());
        }
        let mut c = words("mri_em_register");
        c.extend_from_slice(self.v.words("nocerebellum"));
        self.hemisphere_flags(&mut c, "-lh -spacing 4 -s 7", "-rh -spacing 4 -s 7");
        let (image, lta) = if self.v.on("DoCreateBaseSubj") {
            c.extend(words("-mask brainmask.mgz"));
            ("norm_template.mgz", LTA.to_owned())
        } else {
            c.extend(words("-uns 3 -mask"));
            c.extend_from_slice(self.v.words("EMRegMask"));
            ("nu.mgz", self.named("transforms/talairach", "lta"))
        };
        c.extend(expert);
        c.extend([image.into(), self.atlas(), lta]);
        self.step(Timed::Asked, c)?;
        self.touched("em_register.touch")
    }

    /// `-canorm`: `norm.mgz`.
    pub(super) fn atlas_normalization(&mut self) -> Flow {
        if !self.v.on("DoCANormalize") {
            return Ok(());
        }
        self.title_as(Title::Short, "CA Normalize");
        self.in_mri()?;
        self.folder();
        let expert = self.expert("mri_ca_normalize");
        let mut c = words("mri_ca_normalize");
        if self.v.on("UseCPsWithCaNorm") {
            self.with_value(&mut c, "-f", "ControlPointsFile");
        }
        c.extend_from_slice(self.v.words("nocerebellum"));
        self.hemisphere_flags(&mut c, "-lh", "-rh");
        if self.v.on("longitudinal") {
            c.extend([
                "-long".into(),
                format!("aseg_{}.mgz", self.v.text("longbaseid")),
            ]);
        } else {
            c.extend(["-c".into(), self.named("ctrl_pts", "mgz")]);
        }
        c.extend(words("-mask brainmask.mgz"));
        c.extend(expert);
        let image = if self.v.on("DoCreateBaseSubj") {
            "norm_template.mgz"
        } else {
            "nu.mgz"
        };
        c.extend([image.into(), self.atlas()]);
        c.extend([
            self.named("transforms/talairach", "lta"),
            self.named("norm", "mgz"),
        ]);
        self.step(Timed::Asked, c)?;
        self.touched("ca_normalize.touch")
    }

    /// `-careg`: `talairach.m3z`.
    pub(super) fn atlas_warp(&mut self) -> Flow {
        let of_network = self.v.on("UseSynthSeg") && !self.v.on("UseSynthMorph");
        if !self.v.on("DoCAReg") || of_network {
            return Ok(());
        }
        self.title_as(Title::Short, "CA Reg");
        self.in_mri()?;
        self.folder();
        let expert = self.expert("mri_ca_register");
        let mut c = words("mri_ca_register");
        c.extend_from_slice(self.v.words("nocerebellum"));
        self.hemisphere_flags(&mut c, "-lh", "-rh");
        self.with_value(&mut c, "-n", "GCARegIterations");
        self.with_value(&mut c, "-tol", "GCARegTol");
        if self.v.on("UnCompress") {
            c.push("-uncompress".into());
        }
        c.extend(words(if self.v.on("BigVentricles") {
            "-bigventricles -smoothness 0.5"
        } else {
            "-nobigventricles"
        }));
        if self.v.on("DoSecondPassRenorm") {
            c.push("-secondpassrenorm".into());
        }
        let longitudinal = self.v.on("longitudinal");
        if !longitudinal {
            c.extend(["-T".into(), self.named("transforms/talairach", "lta")]);
        }
        if self.v.on("UseTWMControlPoints") {
            self.with_value(&mut c, "-twm", "TWMControlPointsFile");
        }
        if longitudinal {
            // from the base's warp: the time point is in its space
            let base = self.v.text("longbasedir");
            c.extend(words("-levels 2 -A 1 -l"));
            c.push(format!("{base}/mri/transforms/talairach.m3z"));
            c.push("identity.nofile".into());
        }
        c.extend_from_slice(self.v.words("UseCAAlignAfter"));
        c.extend(words("-mask brainmask.mgz"));
        c.extend(expert);
        c.extend([self.named("norm", "mgz"), self.atlas()]);
        c.push(self.named("transforms/talairach", "m3z"));
        self.command(c);
        let status = self.run_step(Timed::Asked);
        if status != 0 {
            self.log(
                "LF",
                &format!("ERROR: mri_ca_register with non-zero status {status}"),
            );
            return self.error_exit();
        }
        self.touched("ca_register.touch")
    }

    /// `-rmneck` and `-skull-lta`.
    pub(super) fn neck(&mut self) -> Flow {
        if self.v.on("DoRemoveNeck") {
            self.title_as(Title::Short, "Remove Neck");
            self.in_mri()?;
            let expert = self.expert("mri_remove_neck");
            let mut warp = "transforms/talairach.m3z";
            if !self.sh.exists(warp) {
                self.log(
                    "LF CF",
                    &format!("INFO: {warp} not found, using talairach.lta instead"),
                );
                warp = LTA;
            }
            let mut c = words("mri_remove_neck -radius");
            c.extend_from_slice(self.v.words("RmNeckRadius"));
            c.extend(expert);
            c.extend(["nu.mgz".into(), warp.into(), self.atlas()]);
            c.push("nu_noneck.mgz".into());
            self.step(Timed::Asked, c)?;
            self.touched("mri_remove_neck.touch")?;
        }
        if self.v.on("DoSkullLTA") {
            self.title_as(Title::Short, "SkullLTA");
            self.in_mri()?;
            let expert = self.expert("mri_em_register");
            let mut c = words("mri_em_register");
            c.extend_from_slice(self.v.words("nocerebellum"));
            self.hemisphere_flags(&mut c, "-lh", "-rh");
            c.extend(["-skull", "-t", LTA].map(str::to_owned));
            c.extend(expert);
            c.push("nu_noneck.mgz".into());
            c.push(format!(
                "{}/{}",
                self.v.text("GCADIR"),
                self.v.text("GCASkull")
            ));
            c.push("transforms/talairach_with_skull_2.lta".into());
            self.step(Timed::Asked, c)?;
            self.touched("skull_2.lta.touch")?;
        }
        Ok(())
    }

    /// `-fix-ento-wm`: the white matter of the entorhinal cortex and the gyrus ambiens, by a network;
    /// one that found too little of them does not change the label of the cortex later.
    pub(super) fn entorhinal(&mut self) -> Flow {
        if !self.v.on("FixEntoWM") {
            return Ok(());
        }
        self.title_as(Title::Apart, "EntoWM Segmentation");
        let mri = self.v.text("mdir");
        let table = self.of_subject("stats/entowm.stats");
        if self.needs_update(&format!("{mri}/entowm.mgz"), &[&format!("{mri}/nu.mgz")]) {
            let expert = self.expert("mri_entowm_seg");
            let mut c = words("mri_entowm_seg --s");
            c.push(self.v.text("subjid"));
            c.extend(words("--conform --threads"));
            c.push(self.threads());
            c.extend(expert);
            self.plain_command("LF", c);
            self.go(Timed::No)?;
        } else {
            self.log(
                "SF LF CF",
                "EntoWM Segmentation does not need to be updated",
            );
        }
        let text = std::fs::read_to_string(self.sh.path(&table));
        if let Err(e) = &text {
            let why = larmorx_freesurfer_volumes::script::reason(e);
            let _ = writeln!(self.sh.err, "grep: {table}: {why}");
        }
        let text = text.unwrap_or_default();
        let rows: Vec<&str> = text.lines().filter(|l| !l.contains('#')).collect();
        let shown: String = rows.iter().map(|l| format!("{l}\n")).collect();
        self.log_text("LF", &shown);
        let mut enough = true;
        for hemi in self.v.words("hemilist").to_vec() {
            let key = format!("wm-{hemi}");
            let volumes: Vec<Option<f64>> = text
                .lines()
                .filter(|l| l.contains(&key))
                .filter_map(|l| l.split_whitespace().nth(2))
                .map(|w| w.parse().ok())
                .collect();
            match volumes[..] {
                [Some(white), Some(ambiens), ..] => enough &= white >= 200.0 && ambiens >= 50.0,
                _ => {
                    self.no_volumes(&table)?;
                    return Ok(());
                }
            }
        }
        if !enough {
            self.log(
                "LF",
                "WARNING: entowm has very low volumes so not using it to edit GA of cortex label",
            );
            self.v.switch("FixGA", false);
        }
        Ok(())
    }

    /// The network's table is not there (always so with `-dontrun` on a new subject): the script ends at its
    /// first number.
    fn no_volumes(&mut self, table: &str) -> Flow {
        let line = format!("recon-all: no volumes in {table}");
        if self.sh.reproduce() {
            if !self.sh.exists(table) {
                let _ = writeln!(self.sh.err, "grep: {table}: No such file or directory");
            }
            self.sh
                .notice(&FS_1826, format!("{line}: ends as in FreeSurfer"));
            return self.sh.stop("vols: Subscript out of range.");
        }
        self.sh.notice(
            &FS_1826,
            format!("{line} (FreeSurfer's script stops there: vols: Subscript out of range.)"),
        );
        if self.v.on("RunIt") {
            self.log("LF", &format!("ERROR: no volumes in {table}"));
            return self.error_exit();
        }
        Ok(())
    }

    /// `-calabel`: `aseg.auto_noCCseg.mgz`.
    pub(super) fn atlas_labels(&mut self) -> Flow {
        if !self.v.on("DoCALabel") || self.v.on("UseSynthSeg") {
            return Ok(());
        }
        self.title_as(Title::Short, "SubCort Seg");
        self.in_mri()?;
        self.v.switch("DoCCSeg", true);
        if self.v.on("DoCleanASeg") {
            self.step(Timed::No, words(&format!("rm -f {PRESURF} {EDITS}")))?;
        }
        if self.sh.exists(PRESURF) && self.sh.exists(AUTO) {
            self.keep_label_edits()?;
        }
        let longitudinal = self.v.on("longitudinal");
        if longitudinal && self.v.on("UseAsegFusion") {
            self.fused_labels()?;
        }
        let expert = self.expert("mri_ca_label");
        let mut c = words("mri_ca_label -relabel_unlikely 9 .3 -prior 0.5");
        c.extend_from_slice(self.v.words("UseCAAlign"));
        c.extend_from_slice(self.v.words("nocerebellum"));
        self.hemisphere_flags(&mut c, "-lh", "-rh");
        if self.v.on("NoWMSA") {
            c.push("-nowmsa".into());
        }
        let cerebellum = self.v.on("CblumFromSynthSeg");
        if cerebellum {
            c.extend(["-cblum-from-seg".into(), self.v.text("synthseg")]);
        }
        let name = "aseg.auto_noCCseg";
        if longitudinal {
            let base = format!("{}/mri", self.v.text("longbasedir"));
            if self.v.on("UseAsegFusion") {
                c.extend(["-r".into(), self.of_subject("mri/aseg.fused.mgz")]);
            }
            if self.v.on("UseAsegBase") {
                c.extend(["-r".into(), format!("{base}/{name}.mgz")]);
            }
            c.extend(["-ri".into(), format!("{base}/{name}.label_intensities.txt")]);
        }
        c.extend(expert);
        c.extend(words("norm.mgz transforms/talairach.m3z"));
        c.extend([self.atlas(), format!("{name}.mgz")]);
        self.command(c);
        if !self.v.on("RunIt") {
            return Ok(());
        }
        let status = self.run_step(Timed::Asked);
        // whether the cerebellum is the network's, for the steps and the runs to come
        let told = self.of_subject("scripts/CblumFromSynthSeg.txt");
        if cerebellum {
            self.touch(&told);
        } else {
            self.sh.rm_f(&told);
        }
        if status == 0 {
            return Ok(());
        }
        // (the script looks at the status of the command after it)
        let line = format!("recon-all: mri_ca_label ended with status {status}");
        if self.sh.reproduce() {
            self.sh
                .notice(&FS_1827, format!("{line}: goes on, as in FreeSurfer"));
            return Ok(());
        }
        self.sh.notice(
            &FS_1827,
            format!("{line}: recon-all stops (FreeSurfer goes on)"),
        );
        self.error_exit()
    }

    /// A person's edits of the labels of an earlier run, kept before the labels are made again.
    fn keep_label_edits(&mut self) -> Flow {
        let first = !self.sh.exists(EDITS);
        let new = "aseg.manedit.tmp.mgz";
        let to = if first { EDITS } else { new };
        self.command(words(&format!(
            "mri_seg_diff --seg1 {AUTO} --seg2 {PRESURF} --diff {to}"
        )));
        self.not_run();
        self.go(Timed::No)?;
        if !first && self.sh.exists(new) {
            self.step(
                Timed::No,
                words(&format!(
                    "mri_seg_diff --seg {EDITS} --diff-in {new} --merged {EDITS}"
                )),
            )?;
            self.sh.rm(new);
        }
        Ok(())
    }

    /// The script's note after an `mri_seg_diff` that `-dontrun` left out.
    fn not_run(&mut self) {
        if !self.v.on("RunIt") {
            self.log_text(
                "LF",
                "INFO: mri_seg_diff was not actually executed,\nso subsequent commands (shown with \
                 -dontrun)\nmay not have accurate arguments!\n",
            );
        }
    }

    /// The labels of all time points brought into one, for a time point's start.
    fn fused_labels(&mut self) -> Flow {
        self.in_mri()?;
        self.folder();
        let base = self.v.text("longbasedir");
        let id = self.v.text("longbaseid");
        let list = format!("{base}/{}", self.v.text("BaseSubjsListFname"));
        let points = words_of(self.sh, &list);
        let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
        let of = |name: &str| -> Vec<String> {
            points
                .iter()
                .map(|p| format!("{subjects}/{p}/mri/{name}"))
                .collect()
        };
        let mut labels = of(PRESURF);
        if labels.iter().any(|f| !self.sh.exists(f)) {
            // (made by FreeSurfer 5.3 or older)
            labels = of("aseg.mgz");
        }
        let mut c = words("mri_fuse_segmentations -a");
        c.extend(labels);
        c.push("-c".into());
        c.extend(of("aseg.auto_noCCseg.mgz"));
        c.push("-n".into());
        c.extend(of("norm.mgz"));
        c.push("-t".into());
        c.extend(
            points
                .iter()
                .map(|p| format!("{base}/mri/transforms/{p}_to_{id}.lta")),
        );
        c.extend(words("norm.mgz aseg.fused.mgz"));
        self.step(Timed::Asked, c)
    }

    /// `-ccseg`: `aseg.auto.mgz`.
    pub(super) fn corpus_callosum(&mut self) -> Flow {
        if !self.v.on("DoCCSeg") {
            return Ok(());
        }
        self.title_as(Title::Short, "CC Seg");
        self.v.switch("DoASegMerge", true);
        let mut c = words("seg2cc --s");
        c.push(self.v.text("subjid"));
        self.hemisphere_flags(&mut c, "-lh", "-rh");
        self.step(Timed::Asked, c)
    }

    /// `-asegmerge`: `aseg.presurf.mgz`, the labels with a person's edits.
    pub(super) fn merged_labels(&mut self) -> Flow {
        if !self.v.on("DoASegMerge") {
            return Ok(());
        }
        self.title_as(Title::Short, "Merge ASeg");
        self.in_mri()?;
        if self.sh.exists(EDITS) {
            self.command(words(&format!(
                "mri_seg_diff --seg {AUTO} --diff-in {EDITS} --merged {PRESURF}"
            )));
            self.not_run();
            self.go(Timed::No)?;
        } else if self.needs_update(PRESURF, &[AUTO]) {
            self.step(Timed::No, words(&format!("cp {AUTO} {PRESURF}")))?;
        }
        self.touched("asegmerge.touch")
    }
}
