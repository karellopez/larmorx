// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's steps on each hemisphere: how a step runs for one after the other, or for both side by side
//! (`-parallel`), and the first ones (`scripts/recon-all` 3529-3893, 4006-4163): the surface of the
//! filled white matter (`-tessellate`), smoothed, inflated and unfolded (`-smooth1`, `-inflate1`,
//! `-qsphere`), its holes and handles closed (`-fix`), the intensities on both sides of it
//! (`-autodetgwstats`); after the first white surface, the same again (`-smooth2`, `-inflate2`) and the
//! curvatures (`-curvHK`).

use larmorx_core::defects::FS_1833;
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, Title, words};
use crate::common::write_file;

/// A step that does the same for each hemisphere.
pub(super) struct Each<'a> {
    /// Its title, without the hemisphere.
    pub title: &'a str,
    /// The subject's folder it works in.
    pub folder: &'a str,
    /// The name of its command's file with `-parallel` (`<name>_<hemisphere>.cmd`).
    pub file: &'a str,
    /// The end of its file in `touch/`.
    pub touch: &'a str,
}

impl Recon<'_, '_> {
    /// The hemispheres of the call.
    pub(super) fn hemispheres(&self) -> Vec<String> {
        self.v.words("hemilist").to_vec()
    }

    /// Runs a step for each hemisphere; `make` gives its command.
    pub(super) fn each(
        &mut self,
        step: &Each,
        make: impl Fn(&mut Self, &str) -> Vec<String>,
    ) -> Flow {
        self.each_with(step, Title::Usual, false, make)
    }

    /// [`Recon::each`] with a title of another form, or with the command once more in the log before it runs
    /// (`again`).
    pub(super) fn each_with(
        &mut self,
        step: &Each,
        title: Title,
        again: bool,
        make: impl Fn(&mut Self, &str) -> Vec<String>,
    ) -> Flow {
        let mut files = Vec::new();
        for hemi in self.hemispheres() {
            self.title_as(title, &format!("{} {hemi}", step.title));
            let folder = self.of_subject(step.folder);
            self.cd(&folder)?;
            self.folder();
            let c = make(self, &hemi);
            self.command(c);
            if again && !self.v.on("DoParallel") {
                let line = self.v.text("cmd");
                self.log("LF", &line);
            }
            self.run_or_keep(format!("{}_{hemi}.cmd", step.file), &mut files)?;
            self.touched(&format!("{hemi}.{}", step.touch))?;
        }
        self.kept(&files)
    }

    /// A step with a command for each of `kinds` on each hemisphere.
    pub(super) fn each_of(
        &mut self,
        step: &Each,
        title: Title,
        kinds: &[&str],
        make: impl Fn(&mut Self, &str, &str) -> Vec<String>,
    ) -> Flow {
        let mut files = Vec::new();
        for hemi in self.hemispheres() {
            self.title_as(title, &format!("{} {hemi}", step.title));
            let folder = self.of_subject(step.folder);
            self.cd(&folder)?;
            self.folder();
            for kind in kinds {
                let c = make(self, &hemi, kind);
                self.command(c);
                self.run_or_keep(format!("{}_{hemi}_{kind}.cmd", step.file), &mut files)?;
            }
            self.touched(&format!("{hemi}.{}", step.touch))?;
        }
        self.kept(&files)
    }

    /// Runs the command, or with `-parallel` writes it into `file`, to run beside the others at the step's
    /// end ([`Recon::kept`]).
    pub(super) fn run_or_keep(&mut self, file: String, files: &mut Vec<String>) -> Flow {
        if !self.v.on("DoParallel") {
            return self.go(Timed::Asked);
        }
        let line = format!("{}\n", self.v.text("cmd"));
        write_file(self.sh, &file, &line)?;
        files.push(file);
        Ok(())
    }

    /// The commands kept by [`Recon::run_or_keep`], side by side.
    pub(super) fn kept(&mut self, files: &[String]) -> Flow {
        if self.v.on("RunIt") && self.v.on("DoParallel") && self.batch(files, true) != 0 {
            return self.error_exit();
        }
        Ok(())
    }

    /// `-topofit`: the surfaces of a network.
    pub(super) fn fitted_surfaces(&mut self) -> Flow {
        let level = self.v.text("TopoFitLevel").parse::<i64>().unwrap_or(0);
        if level <= 0 {
            return Ok(());
        }
        let mut c = words("topofit --s");
        c.extend([
            self.v.text("subjid"),
            "--threads".into(),
            self.threads(),
            "--ico7".into(),
        ]);
        self.only_hemisphere(&mut c, "");
        if level == 2 {
            c.push("--sphere".into());
        }
        for (switch, flag) in [("UseGPU", "--gpu"), ("ForceUpdate", "--force")] {
            if self.v.on(switch) {
                c.push(flag.into());
            }
        }
        c.extend(self.expert("rca-topofit"));
        self.step(Timed::Asked, c)
    }

    /// `--lh<end>` or `--rh<end>` when the call is for one hemisphere.
    pub(super) fn only_hemisphere(&self, c: &mut Vec<String>, end: &str) {
        if let [hemi] = self.v.words("hemilist") {
            c.push(format!("--{hemi}{end}"));
        }
    }

    /// `-tessellate`: `orig.nofix`.
    pub(super) fn tessellated(&mut self) -> Flow {
        if !self.v.on("DoTessellate") || self.v.on("longitudinal") {
            return Ok(());
        }
        let norm = if self.v.on("NoNormMGZ") {
            "brain.mgz"
        } else {
            "norm.mgz"
        };
        for hemi in self.hemispheres() {
            self.title(&format!("Tessellate {hemi}"));
            let folder = self.of_subject("scripts");
            self.cd(&folder)?;
            self.folder();
            let value = if hemi == "lh" { "255" } else { "127" };
            let filled = format!("../mri/filled-pretess{value}.mgz");
            let mut c = words("mri_pretess");
            c.extend(self.expert("mri_pretess"));
            c.extend([
                "../mri/filled.mgz".into(),
                value.into(),
                format!("../mri/{norm}"),
                filled.clone(),
            ]);
            self.step(Timed::Asked, c)?;
            let last = format!("../surf/{hemi}.orig.nofix");
            let fewer = self.v.on("DoDecimation");
            let to = if fewer {
                format!("{last}.predec")
            } else {
                last.clone()
            };
            let mut c = words("mri_tessellate");
            c.extend(self.expert("mri_tessellate"));
            c.extend([filled.clone(), value.into(), to.clone()]);
            self.step(Timed::Asked, c)?;
            self.command(words(&format!("rm -f {filled}")));
            self.run_step(Timed::No);
            let mut c = words("mris_extract_main_component");
            c.extend(self.expert("mris_extract_main_component"));
            c.extend([to.clone(), to.clone()]);
            self.step(Timed::Asked, c)?;
            if fewer {
                let mut c = words("mris_remesh --desired-face-area");
                c.extend_from_slice(self.v.words("DecimationFaceArea"));
                c.extend(["--input".into(), to, "--output".into(), last]);
                self.step(Timed::Asked, c)?;
            }
            self.touched(&format!("{hemi}.tessellate.touch"))?;
        }
        Ok(())
    }

    /// `-smooth1`, `-inflate1`, `-qsphere`: the surface with its holes, for their search.
    pub(super) fn first_shapes(&mut self) -> Flow {
        if self.v.on("longitudinal") {
            return Ok(());
        }
        if self.v.on("DoSmooth1") {
            let step = Each {
                title: "Smooth1",
                folder: "scripts",
                file: "mris_smooth",
                touch: "smoothwm1.touch",
            };
            self.each(&step, |r, hemi| {
                let mut c = words("mris_smooth -nw");
                r.seed(&mut c);
                c.extend(r.expert("mris_smooth"));
                c.push(format!("../surf/{hemi}.orig.nofix"));
                c.push(format!("../surf/{hemi}.smoothwm.nofix"));
                c
            })?;
        }
        if self.v.on("DoInflate1") {
            let step = Each {
                title: "Inflation1",
                folder: "scripts",
                file: "mris_inflate",
                touch: "inflate1.touch",
            };
            self.each(&step, |r, hemi| {
                let mut c = words("mris_inflate -no-save-sulc");
                c.extend(r.expert("mris_inflate"));
                c.push(format!("../surf/{hemi}.smoothwm.nofix"));
                c.push(format!("../surf/{hemi}.inflated.nofix"));
                c
            })?;
        }
        if self.v.on("DoQSphere") {
            let step = Each {
                title: "QSphere",
                folder: "scripts",
                file: "mris_sphere",
                touch: "qsphere.touch",
            };
            self.each(&step, |r, hemi| {
                let mut c = words("mris_sphere -q -p 6 -a 128");
                r.seed(&mut c);
                c.extend(r.expert("mris_sphere"));
                c.push(format!("../surf/{hemi}.inflated.nofix"));
                c.push(format!("../surf/{hemi}.qsphere.nofix"));
                c
            })?;
        }
        Ok(())
    }

    /// `-fix`: `orig`, a sphere's surface folded: no holes, no handles.
    pub(super) fn topology(&mut self) -> Flow {
        if !self.v.on("DoFix") || self.v.on("longitudinal") {
            return Ok(());
        }
        let folder = self.of_subject("scripts");
        self.cd(&folder)?;
        let remesh = self.v.on("DoRemesh");
        let orig = if remesh { "orig.premesh" } else { "orig" };
        let gii = self.sh.var("FS_GII").unwrap_or_default();
        let mut others = Vec::new();
        if self.v.on("UseOldTopoFix") {
            self.genetic_fix(orig, &gii)?;
            others = self.not_fixed(orig, &gii)?;
            let mut c = words("defect2seg --s");
            c.push(self.v.text("subjid"));
            self.only_hemisphere(&mut c, "-only");
            if self.v.on("DefectsCortex") {
                c.push("--cortex".into());
            }
            self.v.put("cmd", c);
            self.go(Timed::Asked)?;
        }
        if self.v.on("UseNewTopoFix") {
            if others.is_empty() {
                others = self.hemispheres();
            }
            self.other_fix(orig, &others)?;
        }
        let subject = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
        let subject = format!("{subject}/{}/surf", self.v.text("subjid"));
        if remesh {
            for hemi in self.hemispheres() {
                let mut c = words("mris_remesh --remesh --iters 3 --input");
                c.extend([
                    format!("{subject}/{hemi}.{orig}"),
                    "--output".into(),
                    format!("{subject}/{hemi}.orig"),
                ]);
                c.extend(self.expert("mris_remesh-quality"));
                self.step(Timed::Asked, c)?;
            }
        }
        for hemi in self.hemispheres() {
            let mut c = words("mris_remove_intersection");
            c.extend(self.expert("mris_remove_intersection"));
            c.extend(words(&format!("../surf/{hemi}.orig ../surf/{hemi}.orig")));
            self.folder();
            self.step(Timed::Asked, c)?;
            self.command(words(&format!("rm -f ../surf/{hemi}.inflated")));
            self.run_step(Timed::No);
            self.touched(&format!("{hemi}.topofix.touch"))?;
        }
        Ok(())
    }

    /// `mris_fix_topology` on one thread (FreeSurfer's answer changes with more).
    fn genetic_fix(&mut self, orig: &str, gii: &str) -> Flow {
        let mut files = Vec::new();
        for hemi in self.hemispheres() {
            let line = format!("#@# Fix Topology {hemi} {}", self.sh.date());
            self.log("SF LF CF", &line);
            let expert = self.expert("mris_fix_topology");
            let mut c = words(&format!(
                "mris_fix_topology -threads 1 -mgz -sphere qsphere.nofix{gii} -inflated inflated.nofix{gii} \
                 -orig orig.nofix{gii} -out {orig}"
            ));
            for (switch, flag) in [("FixWithGA", "-ga"), ("FixDiagOnly", "-diagonly")] {
                if self.v.on(switch) {
                    c.push(flag.into());
                }
            }
            self.seed(&mut c);
            c.extend(expert);
            c.extend([self.v.text("subjid"), hemi.clone()]);
            self.command(c);
            self.run_or_keep(format!("mris_fix_topology_{hemi}.cmd"), &mut files)?;
        }
        self.kept(&files)
    }

    /// The hemispheres whose surface is still not a sphere's: the other program gets them, from the
    /// surface before.
    fn not_fixed(&mut self, orig: &str, gii: &str) -> Flow<Vec<String>> {
        let mut others = Vec::new();
        for hemi in self.hemispheres() {
            self.command(words(&format!(
                "mris_euler_number ../surf/{hemi}.{orig}{gii}"
            )));
            if !self.v.on("RunIt") {
                continue;
            }
            let cmd = self.v.words("cmd").to_vec();
            let log = format!("mris_euler_number.{hemi}.log");
            let (status, text) = self.run_here(&cmd[0], &cmd[1..]);
            let text = String::from_utf8_lossy(&text).into_owned();
            write_file(self.sh, &log, &text)?;
            if status != 0 {
                // (once more, for what it says)
                let (_, text) = self.run_here(&cmd[0], &cmd[1..]);
                self.log_text("LF CF", &String::from_utf8_lossy(&text));
                return self.error_exit();
            }
            let index: Vec<&str> = text
                .lines()
                .filter(|l| l.contains("total defect index"))
                .filter_map(|l| l.split_whitespace().nth(4))
                .collect();
            if index != ["0"] {
                self.log(
                    "LF",
                    &format!("mris_fix_topology failed on {hemi}! (euler number != 2)"),
                );
                self.log("LF", &format!("Trying new mris_topo_fixer on {hemi}..."));
                self.v.switch("UseNewTopoFix", true);
                self.v.switch("UseOldTopoFix", false);
                self.step(
                    Timed::No,
                    words(&format!(
                        "cp ../surf/{hemi}.orig.nofix{gii} ../surf/{hemi}.{orig}{gii}"
                    )),
                )?;
                others.push(hemi);
            }
            self.log_text("LF", &text);
            self.sh.rm_f(&log);
        }
        Ok(others)
    }

    /// `mris_topo_fixer`.
    fn other_fix(&mut self, orig: &str, hemispheres: &[String]) -> Flow {
        let mut files = Vec::new();
        for hemi in hemispheres {
            for name in ["qsphere", "smoothwm"] {
                let c = format!("cp ../surf/{hemi}.{name}.nofix ../surf/{hemi}.{name}");
                self.step(Timed::No, words(&c))?;
            }
            let expert = self.expert("mris_topo_fixer");
            let mut c = words(&format!(
                "mris_topo_fixer -orig_name orig.nofix -out_name {orig} -mgz -warnings"
            ));
            self.seed(&mut c);
            c.extend(expert);
            c.extend([self.v.text("subjid"), hemi.clone()]);
            self.command(c);
            self.run_or_keep(format!("mris_topo_fixer_{hemi}.cmd"), &mut files)?;
        }
        self.kept(&files)
    }

    /// `-autodetgwstats`: the intensities of the grey and the white matter near the surface.
    pub(super) fn intensity_limits(&mut self) -> Flow {
        if !self.v.on("DoAutoDetGWStats") {
            return Ok(());
        }
        let mri = self.v.text("mdir");
        self.cd(&mri)?;
        let premesh = self.v.on("DoRemesh") && !self.v.on("longitudinal");
        for hemi in self.hemispheres() {
            self.quiet_title(&format!("AutoDetGWStats {hemi}"));
            let to = format!("../surf/autodet.gw.stats.{hemi}.dat");
            let orig = format!(
                "../surf/{hemi}.orig{}",
                if premesh { ".premesh" } else { "" }
            );
            let (volume, white) = ("brain.finalsurfs.mgz", "wm.mgz");
            let mut c = words(&format!(
                "mris_autodet_gwstats --o {to} --i {volume} --wm {white} --surf {orig}"
            ));
            c.extend_from_slice(self.v.words("WMSeg_wlo"));
            c.extend_from_slice(self.v.words("WMSeg_ghi"));
            c.extend(self.expert("mris_autodet_gwstats"));
            self.placed_command(c);
            let needed = self.needs_update(&to, &[volume, white, &orig]);
            self.run_if(
                needed,
                "  Update not needed",
                &format!("{hemi}.autodet.gw.stats.touch"),
            )?;
        }
        Ok(())
    }

    /// The rule and `#@# <what> <date>`, not in the status file.
    pub(super) fn quiet_title(&mut self, what: &str) {
        self.log("LF CF", "#--------------------------------------------");
        let line = format!("#@# {what} {}", self.sh.date());
        self.log("LF CF", &line);
    }

    /// `cd <folder>` and the command, each a line of its own, for who reads the commands.
    pub(super) fn placed_command(&mut self, c: Vec<String>) {
        let line = format!("cd {}", self.sh.pwd());
        self.log("LF CF", &line);
        self.plain_command("LF CF", c);
    }

    /// Runs the command and keeps it in `touch/<touch>` when `needed`, else the line `otherwise`.
    pub(super) fn run_if(&mut self, needed: bool, otherwise: &str, touch: &str) -> Flow {
        if !needed {
            self.log("LF CF", otherwise);
            return Ok(());
        }
        self.go(Timed::Asked)?;
        if self.v.on("RunIt") {
            self.touched(touch)?;
        }
        Ok(())
    }

    /// `-smooth2`, `-inflate2`: the white surface, smoothed and inflated.
    pub(super) fn second_shapes(&mut self) -> Flow {
        if self.v.on("DoSmooth2") {
            let step = Each {
                title: "Smooth2",
                folder: "scripts",
                file: "mris_smooth",
                touch: "smoothwm2.touch",
            };
            self.each(&step, |r, hemi| {
                let mut c = words("mris_smooth -n 3 -nw");
                r.seed(&mut c);
                c.extend(r.expert("mris_smooth"));
                c.push(format!("../surf/{hemi}.white.preaparc"));
                c.push(format!("../surf/{hemi}.smoothwm"));
                c
            })?;
        }
        if self.v.on("DoInflate2") {
            let step = Each {
                title: "Inflation2",
                folder: "scripts",
                file: "mris_inflate",
                touch: "inflate2.touch",
            };
            self.each(&step, |r, hemi| {
                let mut c = words("mris_inflate");
                c.extend(r.expert("mris_inflate"));
                c.push(format!("../surf/{hemi}.smoothwm"));
                c.push(format!("../surf/{hemi}.inflated"));
                c
            })?;
        }
        Ok(())
    }

    /// `-curvHK`: the mean and the Gaussian curvature of the white and the inflated surface.
    pub(super) fn curvatures(&mut self) -> Flow {
        if !self.v.on("DoCurvHK") {
            return Ok(());
        }
        let gii = self.sh.var("FS_GII").unwrap_or_default();
        let folder = self.of_subject("surf");
        let parallel = self.v.on("DoParallel");
        let mut files = Vec::new();
        for hemi in self.hemispheres() {
            self.title(&format!("Curv .H and .K {hemi}"));
            self.cd(&folder)?;
            self.folder();
            let mut c = words("mris_curvature -w");
            self.seed(&mut c);
            c.extend(self.expert("mris_curvature"));
            c.push(format!("{hemi}.white.preaparc"));
            self.command(c.clone());
            self.run_or_keep(format!("mris_curvature_white_{hemi}.cmd"), &mut files)?;
            // the files of white.preaparc under the names of white
            for end in ["H", "K"] {
                let name = format!("{hemi}.white.{end}{gii}");
                let from = format!("{hemi}.white.preaparc.{end}{gii}");
                let both = [format!("rm -f {name}"), format!("ln -s {from} {name}")];
                for line in &both {
                    self.log("LF", line);
                }
                if parallel {
                    for (what, line) in ["rm", "ln"].iter().zip(&both) {
                        let file = format!("{what}_curvature_white_{hemi}.{end}.cmd");
                        write_file(self.sh, &file, &format!("{line}\n"))?;
                        files.push(file);
                    }
                } else if self.v.on("RunIt") {
                    self.link(&from, &name);
                }
            }
            self.v.put("cmd", c);
            self.touched(&format!("{hemi}.white.H.K.touch"))?;
            let mut c = words("mris_curvature");
            self.seed(&mut c);
            c.extend(words("-thresh .999 -n -a 5 -w -distances 10 10"));
            c.extend(self.expert("mris_curvature"));
            c.push(format!("{hemi}.inflated"));
            self.command(c);
            self.run_or_keep(format!("mris_curvature_inflated_{hemi}.cmd"), &mut files)?;
            self.touched(&format!("{hemi}.inflate.H.K.touch"))?;
        }
        if !self.v.on("RunIt") {
            return Ok(());
        }
        if parallel {
            self.sh.notice(
                &FS_1833,
                "recon-all: -parallel: the links of -curvHK are removed before they are made again; FreeSurfer does \
                 both at once and may lose one, which is not reproduced",
            );
            let line = format!("cd {}", self.sh.pwd());
            self.log("LF", &line);
            let line = format!("reconbatchjobs {} {}", self.v.text("LF"), files.join(" "));
            self.plain_command("LF", words(&line));
            self.kept(&files)?;
        }
        for hemi in self.hemispheres() {
            for name in ["white", "inflated"] {
                let file = format!("{hemi}.{name}.H{gii}");
                if !self.sh.exists(&file) {
                    self.folder();
                    self.log("LF", &format!("Cannot find {file}"));
                    return self.error_exit();
                }
            }
        }
        Ok(())
    }
}
