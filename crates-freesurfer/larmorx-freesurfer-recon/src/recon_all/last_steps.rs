// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's last steps (`scripts/recon-all` 5384-5915): the average subject's labels of the Brodmann
//! areas and of the ventral visual cortex on the subject, with their tables (`-balabels`); the visual
//! and the entorhinal cortex of other averages (`-label-v1`, `-label-exvivo-ec-avg`), the folding index
//! (`-lgi`), the measures smoothed on the average subject (`-qcache`), the check of the
//! surfaces' vertices (`-vno-check`), the scripts of the substructures (`-subfields`) and the user's own
//! (`-termscript`).

use larmorx_freesurfer_volumes::csh::basename;
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, Title, words};
use super::hemispheres::Each;

/// The labels, in the three groups that run side by side with `-parallel`.
const AREAS: [&[&str]; 3] = [
    &[
        "BA1_exvivo",
        "BA2_exvivo",
        "BA3a_exvivo",
        "BA3b_exvivo",
        "BA4a_exvivo",
    ],
    &["BA4p_exvivo", "BA6_exvivo", "BA44_exvivo", "BA45_exvivo"],
    &[
        "V1_exvivo",
        "V2_exvivo",
        "MT_exvivo",
        "entorhinal_exvivo",
        "perirhinal_exvivo",
    ],
];
/// The labels of the ventral visual cortex (vpnl.stanford.edu/vcAtlas).
const VISUAL: &[&str] = &[
    "FG1.mpm.vpnl",
    "FG2.mpm.vpnl",
    "FG3.mpm.vpnl",
    "FG4.mpm.vpnl",
    "hOc1.mpm.vpnl",
    "hOc2.mpm.vpnl",
    "hOc3v.mpm.vpnl",
    "hOc4v.mpm.vpnl",
];
/// The labels in the order of the annotation.
const ANNOTATED: &[&str] = &[
    "BA1_exvivo",
    "BA2_exvivo",
    "BA3a_exvivo",
    "BA3b_exvivo",
    "BA4a_exvivo",
    "BA4p_exvivo",
    "BA6_exvivo",
    "BA44_exvivo",
    "BA45_exvivo",
    "V1_exvivo",
    "V2_exvivo",
    "MT_exvivo",
    "perirhinal_exvivo",
    "entorhinal_exvivo",
];

impl Recon<'_, '_> {
    fn subjects(&self) -> String {
        self.sh.var("SUBJECTS_DIR").unwrap_or_default()
    }

    /// A command in the subjects folder, printed as such; run there when `run`.
    fn beside_subjects(&mut self, timed: Timed, c: Vec<String>, run: bool) -> Flow {
        let (subjects, here) = (self.subjects(), self.sh.pwd());
        self.log_command("LF CF", &format!("cd {subjects}; {}; cd -", c.join(" ")));
        self.v.put("cmd", c);
        self.cd(&subjects)?;
        if run {
            self.run_step(timed);
        }
        self.cd(&here)
    }

    /// A link to a subject of FreeSurfer's own beside the subject.
    fn linked_subject(&mut self, name: &str) -> Flow {
        let c = words(&format!("ln -s {}/subjects/{name}", self.home()));
        let there = self.sh.exists(&format!("{}/{name}", self.subjects()));
        self.beside_subjects(Timed::No, c, !there)
    }

    /// `-balabels`.
    pub(super) fn brodmann_areas(&mut self) -> Flow {
        if !self.v.on("DoBaLabels") {
            return Ok(());
        }
        let folder = self.of_subject("label");
        self.cd(&folder)?;
        self.folder();
        self.average_subject()?;
        for hemi in self.hemispheres() {
            self.title(&format!("BA_exvivo Labels {hemi}"));
            for labels in AREAS.iter().copied().chain([VISUAL]) {
                self.average_labels(&hemi, labels, "")?;
            }
            self.visual_areas(&hemi)?;
            for labels in AREAS {
                self.average_labels(&hemi, labels, ".thresh")?;
            }
            for end in ["", ".thresh"] {
                let table = end.replace('.', "_");
                let mut c = words("mris_label2annot --s");
                c.push(self.v.text("subjid"));
                c.extend(["--hemi".into(), hemi.clone(), "--ctab".into()]);
                c.push(format!("{}/average/colortable_BA{table}.txt", self.home()));
                for l in ANNOTATED {
                    c.extend(["--l".into(), format!("{hemi}.{l}{end}.label")]);
                }
                c.extend(words(&format!(
                    "--a BA_exvivo{end} --maxstatwinner --noverbose"
                )));
                let old = format!("./{hemi}.BA_exvivo{end}.annot");
                if self.v.on("RunIt") && self.sh.exists(&old) {
                    self.sh.rm_f(&old);
                    self.sh.say(&format!("removed '{old}'"));
                }
                self.step(Timed::Asked, c)?;
            }
            for end in ["", ".thresh"] {
                let expert = self.expert("mris_anatomical_stats");
                let mut c = words("mris_anatomical_stats");
                c.extend_from_slice(self.v.words("TH3Opt"));
                c.push("-mgz".into());
                let stats = format!("../stats/{hemi}.BA_exvivo{end}.stats");
                // (the two commands give the same options in another order)
                if end.is_empty() {
                    self.no_global(&mut c, "-noglobal");
                    c.extend(["-f".into(), stats]);
                } else {
                    c.extend(["-f".into(), stats]);
                    self.no_global(&mut c, "-noglobal");
                }
                c.extend(words(&format!(
                    "-b -a ./{hemi}.BA_exvivo{end}.annot -c ./BA_exvivo{end}.ctab"
                )));
                c.extend(expert);
                c.extend([self.v.text("subjid"), hemi.clone(), "white".into()]);
                self.step(Timed::Asked, c)?;
            }
        }
        Ok(())
    }

    /// `fsaverage` in the subjects folder, with the labels this version has.
    fn average_subject(&mut self) -> Flow {
        let subjects = self.subjects();
        let there = self.sh.exists(&format!("{subjects}/fsaverage"));
        let label = format!("{subjects}/fsaverage/label/lh.entorhinal_exvivo.thresh.label");
        if there && self.sh.exists(&label) {
            return Ok(());
        }
        if there {
            self.log(
                "LF CF",
                "INFO: fsaverage subject does not have uptodate *rhinal labels!",
            );
            self.beside_subjects(Timed::Asked, words("rm -Rf fsaverage"), true)?;
        } else {
            self.log(
                "LF CF",
                "INFO: fsaverage subject does not exist in SUBJECTS_DIR",
            );
        }
        self.log("LF CF", "INFO: Creating symlink to fsaverage subject...");
        self.linked_subject("fsaverage")
    }

    /// Labels of the average subject on the subject's surface.
    fn average_labels(&mut self, hemi: &str, labels: &[&str], end: &str) -> Flow {
        let average = format!("{}/fsaverage/label", self.subjects());
        let subject = self.v.text("subjid");
        let mut files = Vec::new();
        for l in labels {
            let from = format!("{average}/{hemi}.{l}{end}.label");
            if end.is_empty() && !self.sh.exists(&from) {
                let rule = "-".repeat(73);
                for line in [
                    rule.as_str(),
                    &format!("ERROR: Label {l} does not exist in SUBJECTS_DIR fsaverage!"),
                    "       The fsaverage link probably points to an older freesurfer version",
                    &format!(" {from}"),
                    &rule,
                ] {
                    self.log("LF CF", line);
                }
                return self.error_exit();
            }
            self.command(words(&format!(
                "mri_label2label --srcsubject fsaverage --srclabel {from} --trgsubject {subject} --trglabel \
                 ./{hemi}.{l}{end}.label --hemi {hemi} --regmethod surface"
            )));
            self.run_or_keep(format!("mri_label2label_{l}_{hemi}.cmd"), &mut files)?;
        }
        self.kept(&files)
    }

    /// The labels of the ventral visual cortex in one annotation.
    fn visual_areas(&mut self, hemi: &str) -> Flow {
        if self.v.on("RunIt") {
            self.sh.rm_f(&format!("./{hemi}.mpm.vpnl.annot"));
        }
        let mut c = words("mris_label2annot --s");
        c.push(self.v.text("subjid"));
        c.push("--ctab".into());
        c.push(format!("{}/average/colortable_vpnl.txt", self.home()));
        c.extend(words(&format!(
            "--hemi {hemi} --a mpm.vpnl --maxstatwinner --noverbose"
        )));
        for l in VISUAL {
            c.extend(["--l".into(), format!("{hemi}.{l}.label")]);
        }
        self.step(Timed::Asked, c)
    }

    /// `-label-v1`: the primary visual cortex, from its own average.
    pub(super) fn visual_cortex(&mut self) -> Flow {
        if !self.v.on("DoLabelV1") {
            return Ok(());
        }
        let folder = self.of_subject("label");
        let mut files = Vec::new();
        for hemi in self.hemispheres() {
            self.title_as(Title::Parcellation, &format!("Label V1 {hemi}"));
            if !self.sh.exists(&format!("{}/V1_average", self.subjects())) {
                self.sh
                    .say("ERROR: V1_average subject does not exist in SUBJECTS_DIR!");
                return self.error_exit();
            }
            self.cd(&folder)?;
            self.folder();
            let mut c = words("predict_v1.sh");
            if !self.v.on("RunIt") {
                c.push("-p".into());
            }
            c.extend(["-h".into(), hemi.clone(), self.v.text("subjid")]);
            self.command(c);
            self.run_or_keep(format!("predicit_v1_{hemi}.cmd"), &mut files)?;
            self.touched(&format!("{hemi}.label_v1.touch"))?;
        }
        self.kept(&files)
    }

    /// `-label-exvivo-ec-avg`: the entorhinal cortex, from subjects measured after death.
    pub(super) fn entorhinal_cortex(&mut self) -> Flow {
        if !self.v.on("DoLabelExvivoEC") {
            return Ok(());
        }
        let folder = self.of_subject("label");
        self.cd(&folder)?;
        self.folder();
        let subject = self.v.text("subjid");
        for hemi in self.hemispheres() {
            self.title(&format!("Ex-vivo Entorhinal Cortex Label {hemi}"));
            let average = format!("{hemi}.EC_average");
            if !self.sh.exists(&format!("{}/{average}", self.subjects())) {
                self.log(
                    "LF CF",
                    &format!("INFO: {average} subject does not exist in SUBJECTS_DIR"),
                );
                self.log(
                    "LF CF",
                    &format!("INFO: Creating symlink to {average} subject..."),
                );
                self.linked_subject(&average)?;
            }
            self.step(
                Timed::Asked,
                words(&format!(
                    "mris_spherical_average -erode 1 -orig white -t 0.4 -o {subject} label {hemi}.entorhinal \
                     {hemi} sphere.reg {average} {hemi}.EC_exvivo_average.label"
                )),
            )?;
            let expert = self.expert("mris_anatomical_stats");
            let mut c = words("mris_anatomical_stats");
            c.extend_from_slice(self.v.words("TH3Opt"));
            c.push("-mgz".into());
            self.no_global(&mut c, "-noglobal");
            c.extend(words(&format!(
                "-f ../stats/{hemi}.EC_exvivo_average.stats -b -l ./{hemi}.EC_exvivo_average.label"
            )));
            c.extend(expert);
            c.extend([subject.clone(), hemi, "white".into()]);
            self.step(Timed::Asked, c)?;
        }
        Ok(())
    }

    /// `-lgi`: how folded the cortex is around each vertex.
    pub(super) fn folding_index(&mut self) -> Flow {
        if !self.v.on("DoLocalGyriIndex") {
            return Ok(());
        }
        let folder = self.of_subject("surf");
        self.cd(&folder)?;
        self.folder();
        let mut files = Vec::new();
        for hemi in self.hemispheres() {
            self.title(&format!("Local Gyrification Index {hemi}"));
            self.command(words(&format!("mris_compute_lgi --i {hemi}.pial")));
            self.run_or_keep(format!("mris_compute_lgi_{hemi}.cmd"), &mut files)?;
        }
        self.kept(&files)
    }

    /// `-qcache`: each measure on the average subject, smoothed by each width.
    pub(super) fn smoothed_measures(&mut self) -> Flow {
        if !self.v.on("DoQdecCache") {
            return Ok(());
        }
        let target = self.v.text("target");
        if target == "fsaverage" && !self.sh.exists(&format!("{}/fsaverage", self.subjects())) {
            self.log(
                "LF CF",
                "INFO: fsaverage subject does not exist in SUBJECTS_DIR",
            );
            self.log("LF CF", "INFO: Creating symlink to fsaverage subject...");
            self.linked_subject("fsaverage")?;
        }
        let own = self.v.text("measuredir");
        let folder = if own.is_empty() {
            self.of_subject("surf")
        } else {
            own.clone()
        };
        let measures: Vec<(String, String, String)> = self
            .hemispheres()
            .iter()
            .flat_map(|h| {
                self.v.words("measurelist").iter().map(move |m| {
                    let name = format!("{h}.{m}");
                    let name = basename(&name);
                    let name = name.strip_suffix(".mgz").unwrap_or(&name).to_owned();
                    (h.clone(), m.clone(), name)
                })
            })
            .collect();
        let widths = self.v.words("fwhmlist").to_vec();
        let mut files = Vec::new();
        for (hemi, measure, name) in &measures {
            self.title(&format!("Qdec Cache preproc {hemi} {measure} {target}"));
            self.cd(&folder)?;
            self.folder();
            let mut c = words("mris_preproc --s");
            c.push(self.v.text("subjid"));
            c.extend(words(&format!(
                "--hemi {hemi} --meas {measure} --target {target} --out {name}.{target}.mgh"
            )));
            if !own.is_empty() {
                c.extend(["--surfdir".into(), own.clone()]);
            }
            self.command(c);
            self.run_or_keep(
                format!("mris_preproc_{hemi}_{measure}_{target}.cmd"),
                &mut files,
            )?;
        }
        self.kept(&files)?;
        let mut files = Vec::new();
        for (hemi, measure, name) in &measures {
            for width in &widths {
                self.title(&format!(
                    "Qdec Cache surf2surf {hemi} {measure} fwhm{width} {target}"
                ));
                let mut c = words(&format!(
                    "mri_surf2surf --prune --s {target} --hemi {hemi} --fwhm {width} --sval {name}.{target}.mgh --tval \
                     {name}.fwhm{width}.{target}.mgh"
                ));
                c.push(if self.v.on("SmoothCortexOnly") {
                    "--cortex".into()
                } else {
                    "--no-cortex".into()
                });
                self.command(c);
                self.run_or_keep(
                    format!("mris_surf2surf_{hemi}_{measure}_{width}_{target}.cmd"),
                    &mut files,
                )?;
                self.touched(&format!("{hemi}.{measure}.{width}.qcache.touch"))?;
            }
        }
        self.kept(&files)?;
        for (hemi, measure, name) in &measures {
            for width in &widths {
                if self.v.on("RunIt") && !own.is_empty() {
                    let to = self.of_subject("surf");
                    self.command(words(&format!(
                        "mv -f -v {name}.fwhm{width}.{target}.mgh {to}"
                    )));
                    self.run_step(Timed::No);
                }
                self.touched(&format!("{hemi}.{measure}.{width}.qcache.touch"))?;
            }
        }
        if self.v.on("RunIt") {
            self.remove_preparations();
        }
        Ok(())
    }

    /// `rm -Rf tmp.mris_preproc.*`.
    fn remove_preparations(&mut self) {
        let mut any = false;
        for e in std::fs::read_dir(self.sh.path("."))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("tmp.mris_preproc.") {
                self.sh.rm_rf(&name);
                any = true;
            }
        }
        if !any {
            let _ = writeln!(self.sh.err, "rm: No match.");
        }
    }

    /// `-vno-check`.
    pub(super) fn vertex_check(&mut self) -> Flow {
        if !self.v.on("DoVnoMatchCheck") {
            return Ok(());
        }
        let step = Each {
            title: "Vno Match Check",
            folder: "scripts",
            file: "vno_match_check",
            touch: "vnomatchcheck.touch",
        };
        self.each_with(&step, Title::Parcellation, false, |r, hemi| {
            vec![
                "vno_match_check".into(),
                r.v.text("subjid"),
                hemi.to_owned(),
            ]
        })
    }

    /// `-subfields`, then `-termscript`'s scripts.
    pub(super) fn other_scripts(&mut self) -> Flow {
        if self.v.on("DoSubfields") {
            self.log(
                "LF",
                "Running subfield segmentation scripts ---------------",
            );
            for script in [
                "segmentHA_T1.sh",
                "segmentThalamicNuclei.sh",
                "segmentBS.sh",
            ] {
                let line = format!("#@# {script} {} --------------", self.sh.date());
                self.log("LF", &line);
                self.script_of_subject(script)?;
            }
            self.log("LF", "---------------------------------");
            self.log("LF", "Done with subfield scripts ");
        }
        let scripts = self.v.words("TermScriptList").to_vec();
        if scripts.is_empty() {
            return Ok(());
        }
        self.log("LF", "Running termination scripts ---------------");
        let subjects = self.subjects();
        self.cd(&subjects)?;
        for script in scripts {
            self.log("LF", &format!("Termination script {script} --------------"));
            self.script_of_subject(&script)?;
        }
        self.log("LF", "---------------------------------");
        self.log("LF", "Done with termination scripts ");
        Ok(())
    }

    /// A script with the subject as its argument, the date and the folder before it.
    fn script_of_subject(&mut self, script: &str) -> Flow {
        let date = self.sh.date();
        self.log("LF", &date);
        let place = format!("cd {}", self.sh.pwd());
        self.log("LF", &place);
        self.plain_command("LF", vec![script.to_owned(), self.v.text("subjid")]);
        self.go(Timed::Asked)
    }
}
