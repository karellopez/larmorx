// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's first steps (`scripts/recon-all` 1238-1610): the input images and the brain mask into
//! `mri/orig`, the runs of one session averaged (`rawavg.mgz`), the volume every later step works on
//! (`orig.mgz`: 1 mm voxels, 256 a side, or the input's smallest voxel with `-cm`), and the transform
//! between the two.

use larmorx_core::defects::FS_1821;
use larmorx_freesurfer_volumes::csh::{basename, dirname};
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, words};

/// A number `mri_info` printed (its messages are several words).
fn one_word(s: &str) -> bool {
    !s.is_empty() && !s.contains(' ')
}

impl Recon<'_, '_> {
    /// `-i`: each image into `mri/orig/001.mgz`, `002.mgz`, ...; all of one size.
    pub(super) fn inputs(&mut self) -> Flow {
        let dir = self.v.text("subjdir");
        let mut first: Option<(String, [String; 3])> = None;
        for (k, image) in self.v.words("InputList").to_vec().into_iter().enumerate() {
            let to = format!("{dir}/mri/orig/{:03}.mgz", k + 1);
            self.folder();
            self.command(vec!["mri_convert".into(), image.clone(), to.clone()]);
            self.go(Timed::Asked)?;
            let size = ["--nrows", "--ncols", "--nslices"]
                .map(|what| self.last_line("mri_info", &[what, &to]));
            let Some((name, other)) = &first else {
                first = Some((to, size));
                continue;
            };
            let known = |s: &[String; 3]| s.iter().all(|n| one_word(n));
            if !known(other) || !known(&size) {
                self.unread(if known(other) { &to } else { name })?;
                continue;
            }
            if *other != size {
                let line = |s: &[String; 3]| format!("{} x {} x {}", s[0], s[1], s[2]);
                let lines = [
                    "ERROR: inputs have mismatched dimensions!".to_owned(),
                    format!("{name} is"),
                    format!("{} while", line(other)),
                    format!("{image} is"),
                    line(&size),
                ];
                for l in &lines {
                    self.log("LF", l);
                }
                return self.error_exit();
            }
        }
        Ok(())
    }

    /// `-T2`, `-FLAIR` and `-xmask`: into `mri/orig/T2raw.mgz`, `FLAIRraw.mgz`, `rawmask.mgz`.
    pub(super) fn other_inputs(&mut self) -> Flow {
        let dir = self.v.text("subjdir");
        if self.v.any(&["DoConvertT2Input", "DoConvertFlairInput"]) {
            self.title("T2/FLAIR Input");
        }
        for (switch, name, file) in [
            ("DoConvertT2Input", "InputT2Vol", "T2raw"),
            ("DoConvertFlairInput", "InputFlairVol", "FLAIRraw"),
        ] {
            if self.v.on(switch) {
                self.convert_unscaled(name, &format!("{dir}/mri/orig/{file}.mgz"))?;
            }
        }
        if !self.v.words("CustomMaskInput").is_empty() {
            self.title("Brain Mask Input");
            self.convert_unscaled("CustomMaskInput", &format!("{dir}/mri/orig/rawmask.mgz"))?;
        }
        Ok(())
    }

    /// `mri_convert --no_scale 1 $<name> <to>`.
    fn convert_unscaled(&mut self, name: &str, to: &str) -> Flow {
        let from = self.v.text(name);
        self.folder();
        self.command(vec![
            "mri_convert".into(),
            "--no_scale".into(),
            "1".into(),
            from,
            to.to_owned(),
        ]);
        self.go(Timed::Asked)
    }

    /// The runs of the session: `mri/orig/001.mgz`, ... (an old subject's: `mri/001.mgz`, ...).
    fn runs(&mut self, dir: &str) -> Vec<String> {
        for below in ["mri/orig", "mri/"] {
            let mut found: Vec<String> = std::fs::read_dir(self.sh.path(&format!("{dir}/{below}")))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| {
                    n.strip_suffix(".mgz")
                        .is_some_and(|d| d.len() == 3 && d.bytes().all(|b| b.is_ascii_digit()))
                })
                .collect();
            if !found.is_empty() {
                found.sort();
                return found.iter().map(|n| format!("{dir}/{below}/{n}")).collect();
            }
        }
        Vec::new()
    }

    /// `-motioncor`: `rawavg.mgz` and `orig.mgz`.
    pub(super) fn motion_correction(&mut self) -> Flow {
        let dir = self.v.text("subjdir");
        let orig = format!("{dir}/mri/orig.mgz");
        self.title("MotionCor");
        if !self.v.any(&["longitudinal", "DoCreateBaseSubj"]) {
            let runs = self.runs(&dir);
            self.check_runs(&dir, &runs)?;
            self.average(&dir, &runs)?;
            self.information("rawavg.mgz", &format!("{dir}/mri/rawavg.mgz"))?;
            self.contrast(&dir)?;
            self.conform(&dir, &orig)?;
            self.information("orig.mgz", &orig)?;
        }
        self.field_of_view(&orig)
    }

    /// There is a run at least, each of one volume.
    fn check_runs(&mut self, dir: &str, runs: &[String]) -> Flow {
        if self.v.on("RunIt") {
            if runs.is_empty() {
                for l in [
                    format!("ERROR: no run data found in {dir}/mri. Make sure to"),
                    format!("have a volume called 001.mgz in  {dir}/mri/orig."),
                    "If you have a second run of data call it 002.mgz, etc.".to_owned(),
                    "See also: http://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Conversion"
                        .to_owned(),
                ] {
                    self.log("LF", &l);
                }
                return self.error_exit();
            }
            self.log("LF", &format!("Found {} runs", runs.len()));
            for r in runs {
                self.log("LF", r);
            }
        }
        for r in runs {
            self.log("LF", "Checking for (invalid) multi-frame inputs...");
            let n = self.last_line("mri_info", &["--nframes", r]);
            if !one_word(&n) {
                self.unread(r)?;
                continue;
            }
            if n != "1" {
                self.log("LF", "ERROR: input(s) cannot have multiple frames!");
                self.log("LF", &format!("{r} has {n} frames"));
                if n == "4" {
                    self.log("LF", "If this is a multi-frame MEMPRAGE image,");
                    self.log("LF", "use mri_concat --rms to combine echo frames.");
                }
                return self.error_exit();
            }
        }
        Ok(())
    }

    /// A volume `mri_info` cannot read, where the script compares its numbers: FreeSurfer's shell ends the
    /// script there, without its error exit (FS-1821). By default the error exit, or, with `-dontrun` (the
    /// volumes are not made), on to the next command.
    fn unread(&mut self, file: &str) -> Flow {
        if self.sh.reproduce() {
            self.sh.notice(
                &FS_1821,
                format!("recon-all: mri_info cannot read {file}: ends as in FreeSurfer"),
            );
            return self.sh.stop("if: Expression Syntax.");
        }
        self.sh.notice(
            &FS_1821,
            format!("recon-all: mri_info cannot read {file} (FreeSurfer's script stops there: if: Expression Syntax.)"),
        );
        if !self.v.on("RunIt") {
            return Ok(());
        }
        self.log("LF", &format!("ERROR: cannot read {file}"));
        self.error_exit()
    }

    /// The average of the runs (one run: its copy).
    fn average(&mut self, dir: &str, runs: &[String]) -> Flow {
        let to = format!("{dir}/mri/rawavg.mgz");
        if runs.is_empty() {
            return Ok(());
        }
        let sources: Vec<&str> = runs.iter().map(String::as_str).collect();
        if !self.needs_update(&to, &sources) {
            self.log("LF", &format!("INFO: {to} does not need updating"));
            return Ok(());
        }
        if let [run] = runs {
            self.log("LF", "Only one run found so motion");
            self.log("LF", "correction will not be performed. I'll");
            self.log("LF", "copy the run to rawavg and continue.");
            self.command(vec!["cp".into(), run.clone(), to.clone()]);
            if self.v.on("RunIt") {
                let run = run.clone();
                let (status, err) = self.aside(|sh| crate::common::cp(sh, &run, &to));
                self.log_text("LF", &err);
                if status != 0 {
                    return self.error_exit();
                }
            }
            return Ok(());
        }
        let beside = |r: &String, end: &str| {
            let name = basename(r);
            let name = name.strip_suffix(".mgz").unwrap_or(&name).to_owned();
            format!("{}/{name}{end}", dirname(r))
        };
        let cmd = if self.v.on("DoRobustMotionCor") {
            let mut c = words("mri_robust_template --mov");
            c.extend_from_slice(runs);
            c.extend(words("--average 1 --template"));
            c.push(to);
            c.extend(words(
                "--satit --inittp 1 --fixtp --noit --iscale --iscaleout",
            ));
            c.extend(runs.iter().map(|r| beside(r, "-iscale.txt")));
            c.extend(words("--subsample 200 --lta"));
            c.extend(runs.iter().map(|r| beside(r, ".lta")));
            c
        } else {
            let mut c = words("mri_motion_correct.fsl -o");
            c.push(to);
            c.push("-wild".into());
            c.extend_from_slice(runs);
            c
        };
        crate::common::raw(
            self.sh,
            "#-----------------------------------------------\n",
        );
        self.folder();
        self.command(cmd);
        self.go(Timed::Asked)?;
        if self.v.on("RunIt") {
            self.touched("motion_correct.touch")?;
        }
        Ok(())
    }

    /// `mri_info <file>` in the log.
    fn information(&mut self, name: &str, file: &str) -> Flow {
        self.command(vec!["mri_info".into(), file.to_owned()]);
        if self.v.on("RunIt") {
            self.log(
                "LF",
                &format!("{name} ========================================"),
            );
        }
        self.go(Timed::No)
    }

    /// `-synthsr`: the average turned into a T1-weighted contrast, used in its place from then on.
    fn contrast(&mut self, dir: &str) -> Flow {
        let average = format!("{dir}/mri/rawavg.mgz");
        let made = format!("{dir}/mri/rawavg.synthsr.mgz");
        if self.v.on("DoSynthSR") && self.needs_update(&made, &[&average]) {
            let threads = self.sh.var("OMP_NUM_THREADS").unwrap_or_default();
            let mut c = words("mri_synthsr --threads");
            c.extend([threads, "--i".into(), average, "--o".into(), made.clone()]);
            self.command(c);
            self.go(Timed::No)?;
        }
        if self.sh.exists(&made) {
            self.log("LF", "Found synthsr, so using that");
            self.v.one("rawavg", made);
        }
        Ok(())
    }

    /// `orig.mgz`: the average on the grid of every later step, with the Talairach transform's name in
    /// its header.
    fn conform(&mut self, dir: &str, orig: &str) -> Flow {
        let average = self.v.text("rawavg");
        if !self.needs_update(orig, &[&average]) {
            self.log("LF", &format!("INFO: {orig} does not need updating"));
            return Ok(());
        }
        let mut c = vec!["mri_convert".to_owned(), average, orig.to_owned()];
        if self.v.on("UseCubic") {
            c.extend(words("-rt cubic"));
        }
        if self.v.on("ConformKeepDC") {
            c.push("--conform-dc".into());
        }
        if self.v.on("ConformMin") {
            c.push("--conform_min".into());
        } else {
            c.push("--conform".into());
            if self.v.on("DoConformWidth256") || self.sh.exists(&format!("{dir}/tmp/cw256")) {
                c.push("--cw256".into());
            }
        }
        self.folder();
        self.command(c);
        self.go(Timed::Asked)?;
        if self.v.on("RunIt") {
            self.touched("conform.touch")?;
        }
        let mut c = words("mri_add_xform_to_header -c");
        c.push(format!("{dir}/mri/transforms/talairach.xfm"));
        c.extend([orig.to_owned(), orig.to_owned()]);
        self.command(c);
        self.go(Timed::Asked)
    }

    /// A field of view of more than 256 mm needs `-cw256`.
    fn field_of_view(&mut self, orig: &str) -> Flow {
        let info = self.information_lines(orig);
        let fov = info
            .lines()
            .filter(|l| l.contains("fov:"))
            .filter_map(|l| l.split_whitespace().nth(1))
            .collect::<Vec<_>>()
            .join(" ");
        let Ok(width) = fov.parse::<f64>() else {
            // (bc's message for a comparison without its first number)
            let _ = writeln!(self.sh.err, "(standard_in) 1: syntax error");
            return Ok(());
        };
        if width <= 256.0 {
            return Ok(());
        }
        self.log_text("LF", "\n****************************************\n");
        self.log("LF", &format!("ERROR! FOV={fov} > 256"));
        self.log("LF", "Include the flag -cw256 with recon-all!");
        self.log(
            "LF",
            "Inspect orig.mgz to ensure the head is fully visible.",
        );
        self.log_text("LF", "****************************************\n\n");
        self.error_exit()
    }

    /// What `mri_info` prints on standard output; its messages on recon-all's standard error.
    fn information_lines(&mut self, file: &str) -> String {
        let prog = crate::registry::find("mri_info").expect("a ported program");
        let settings = self.sh.settings();
        let mut out = Vec::new();
        (prog.run)(&[file.to_owned()], &settings, &mut out, &mut *self.sh.err);
        String::from_utf8_lossy(&out).into_owned()
    }

    /// The transform between the average and `orig.mgz`, whenever there is an average.
    pub(super) fn average_to_orig(&mut self) -> Flow {
        let average = self.v.text("rawavg");
        if !self.sh.exists(&average) {
            return Ok(());
        }
        let orig = self.v.text("origvol");
        let lta = format!("{}/rawavg2orig.lta", self.v.text("mdir"));
        if !self.needs_update(&lta, &[&orig, &average]) {
            return Ok(());
        }
        let mut c = words("lta_convert --inlta identity.nofile --src");
        c.push(average);
        c.extend([
            "--trg".into(),
            orig,
            "--outlta".into(),
            lta,
            "--subject".into(),
        ]);
        c.push(self.v.text("subjid"));
        self.log("LF", &c.join(" "));
        self.v.put("cmd", c);
        self.go(Timed::Always)
    }
}
