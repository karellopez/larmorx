// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's longitudinal stream (`scripts/recon-all` 1190-1233 and 1335-1356): `-long <time point> <base>` starts the
//! time point from its base (`rca-long-tp-init`, after `mri_add_new_tp` with `-addtp`), `-long-samseg <base>
//! <subject>`, and `-base <base> -tp <time point> ...` makes the base (`rca-base-init`). What these scripts are:
//! [`crate::longitudinal`]. The later steps' own branches are in their files. And `-restart <file>` (916-920,
//! 3042-3064), a developer's flag of FreeSurfer's: the folder the script stands in kept in a `tar` file after the
//! labels of the segmentation, or, when the file is there, taken from it with every step before left out.

use larmorx_core::defects::{FS_1838, FS_1839};
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::words;
use crate::common::{external, raw};
use crate::longitudinal::{mri_add_new_tp, rca_base_init, rca_long_tp_init};
use crate::runner;

impl Recon<'_, '_> {
    /// The logs, for a script that adds to them.
    fn logs(&self) -> Vec<String> {
        let mut v = Vec::new();
        for (flag, name) in [("-log", "LF"), ("-cf", "CF"), ("-sf", "SF")] {
            v.push(flag.to_owned());
            v.extend(self.v.words(name).iter().cloned());
        }
        v
    }

    /// `echo $cmd; $cmd`: a script that writes into the logs by itself.
    fn script(&mut self, cmd: Vec<String>) -> Flow {
        self.sh.echo(&cmd);
        self.v.put("cmd", cmd.clone());
        if runner::straight(self.sh, &cmd[0], &cmd[1..]) == 0 {
            return Ok(());
        }
        self.error_exit()
    }

    /// The options FreeSurfer's recon-all takes and does not give on: they are, unless `reproduce`.
    fn given_on(&mut self, script: &str, lost: Vec<String>) -> Vec<String> {
        if lost.is_empty() {
            return lost;
        }
        let list = lost.join(" ");
        if self.sh.reproduce() {
            self.sh.notice(
                &FS_1838,
                format!("recon-all: {script} does not get {list}, as in FreeSurfer"),
            );
            return Vec::new();
        }
        self.sh.notice(
            &FS_1838,
            format!("recon-all: {script} gets {list} (FreeSurfer's recon-all leaves it out)"),
        );
        lost
    }

    /// `-long`, `-long-samseg`.
    pub(super) fn time_point(&mut self) -> Flow {
        if !self.v.on("longitudinal") {
            return Ok(());
        }
        let (tp, base, subject) = (
            self.v.text("tpNid"),
            self.v.text("longbaseid"),
            self.v.text("subjid"),
        );
        if self.v.on("LongSamseg") {
            let mut cmd = words(rca_long_tp_init::NAME);
            cmd.extend(["-long-samseg".to_owned(), base, subject]);
            cmd.extend(self.logs());
            return self.script(cmd);
        }
        if self.v.on("DoAddTp") {
            self.log("LF", &format!("Adding {tp} as timepoint to base {base}"));
            self.v.put(
                "cmd",
                vec![mri_add_new_tp::NAME.to_owned(), base.clone(), tp.clone()],
            );
            self.go(super::engine::Timed::No)?;
        }
        let mut cmd = words(rca_long_tp_init::NAME);
        cmd.extend(["-long", &tp, &base, "-s", &subject].map(str::to_owned));
        cmd.extend(self.logs());
        if self.v.on("UseLongbaseCtrlVol") {
            cmd.push("-uselongbasectrlvol".to_owned());
        }
        if let [hemi] = self.v.words("hemilist") {
            cmd.extend(["-hemi".to_owned(), hemi.clone()]);
        }
        if self.v.on("DoConf2Hires") {
            cmd.extend(self.given_on(rca_long_tp_init::NAME, words("-conf2hires")));
        }
        cmd.extend(self.long_options());
        if !self.v.on("RunIt") {
            cmd.push("-dontrun".to_owned());
        }
        self.script(cmd)?;
        let to_base = format!(
            "{}/mri/transforms/{tp}_to_{base}.lta",
            self.v.text("longbasedir")
        );
        self.v.one("tpNtobase_regfile", to_base);
        // the time point's control points count, unless the subject has its own already
        let points = format!(
            "{}/{tp}/tmp/control.dat",
            self.sh.var("SUBJECTS_DIR").unwrap_or_default()
        );
        if self.sh.exists(&points)
            && !self.v.on("UseLongbaseCtrlVol")
            && !self.sh.exists(&self.of_subject("tmp/control.dat"))
        {
            self.v.one("UseControlPoints", "1".to_owned());
        }
        Ok(())
    }

    /// The expert options of the time point's start: FreeSurfer reads the base's.
    fn long_options(&mut self) -> Vec<String> {
        let own = self.expert(rca_long_tp_init::NAME);
        let images = self.expert("longmc");
        let of_base = self.expert(rca_base_init::NAME);
        if own == of_base && images.is_empty() {
            return of_base;
        }
        if self.sh.reproduce() {
            self.sh.notice(
                &FS_1839,
                "recon-all: rca-long-tp-init gets the expert options of rca-base-init, longmc none, as in FreeSurfer",
            );
            return of_base;
        }
        self.sh.notice(
            &FS_1839,
            "recon-all: rca-long-tp-init and longmc get their own expert options (FreeSurfer gives rca-long-tp-init those of rca-base-init, longmc none)",
        );
        self.v.put("xopts", own.clone());
        let mut all = own;
        if let (false, [file]) = (images.is_empty(), self.v.words("XOptsFile")) {
            all.extend(["-expert".to_owned(), file.clone()]);
        }
        all
    }

    /// `-base`: the base made from its time points.
    pub(super) fn base_of_points(&mut self) -> Flow {
        if !(self.v.on("DoCreateBaseInput") && self.v.on("DoCreateBaseSubj")) {
            return Ok(());
        }
        self.title("Longitudinal Base Subject Creation");
        let d = self.v.text("subjdir");
        self.cd(&d)?;
        self.folder();
        let affine = if self.v.on("DoAffineBase") {
            self.given_on(rca_base_init::NAME, words("-base-affine"))
        } else {
            Vec::new()
        };
        let mut cmd = words(rca_base_init::NAME);
        cmd.push(
            if affine.is_empty() {
                "-base"
            } else {
                "-base-affine"
            }
            .to_owned(),
        );
        cmd.push(self.v.text("subjid"));
        for tp in self.v.words("BaseSubjsList") {
            cmd.extend(["-tp".to_owned(), tp.clone()]);
        }
        let volume = self.v.text("BaseSubjInvol");
        if volume != "orig.mgz" {
            cmd.extend(self.given_on(rca_base_init::NAME, vec!["-base-invol".to_owned(), volume]));
        }
        cmd.extend(self.logs());
        cmd.extend(self.expert(rca_base_init::NAME));
        self.v.put("cmd", cmd.clone());
        if self.v.on("RunIt") {
            self.script(cmd)?;
        }
        Ok(())
    }

    /// Whether `-restart` names a file that is there: the run goes on after the segmentation's labels.
    pub(super) fn restarts(&mut self) -> bool {
        if !self.v.on("DoRestart") {
            return false;
        }
        let file = self.v.text("RestartFile");
        let there = self.sh.exists(&file);
        if there {
            self.sh
                .say(&format!("Restart file {file} exists {}", "<".repeat(58)));
        }
        there
    }

    /// `-restart`'s step.
    pub(super) fn restart(&mut self) -> Flow {
        if !self.v.on("DoRestart") {
            return Ok(());
        }
        let file = self.v.text("RestartFile");
        if self.sh.exists(&file) {
            if self.v.on("DoCALabel") {
                self.v.switch("DoCCSeg", true);
            }
            self.sh.mkdir_p("mri");
            self.cd("mri")?;
        }
        let here = self.sh.pwd();
        self.sh
            .say(&format!("Restart: Label  {here} {}", "<".repeat(51)));
        // (asked again: the name may be read from another folder now)
        let how = if self.sh.exists(&file) {
            self.sh
                .say(&format!("Restart using {file}  {}", "<".repeat(43)));
            "xvf"
        } else {
            self.sh
                .say(&format!("Create Restart File {file} {}", "<".repeat(38)));
            "cvf"
        };
        let done = external(self.sh, "tar")
            .args([how, &file, "."])
            .stdin(std::process::Stdio::null())
            .output();
        match done {
            Ok(o) => {
                let _ = self.sh.out.write_all(&o.stdout);
                let _ = self.sh.err.write_all(&o.stderr);
            }
            Err(_) => {
                let _ = writeln!(self.sh.err, "tar: Command not found.");
            }
        }
        // the environment and every variable, as `printenv` and tcsh's `set` print them
        let mut text = String::new();
        for (k, v) in self.sh.env.iter() {
            text.push_str(&format!(
                "{}={}\n",
                k.to_string_lossy(),
                v.to_string_lossy()
            ));
        }
        for (k, w) in self.v.iter() {
            let w = match &w[..] {
                [one] => one.clone(),
                all => format!("({})", all.join(" ")),
            };
            text.push_str(&format!("{k}\t{w}\n"));
        }
        raw(self.sh, &text);
        Ok(())
    }

    /// The programs these scripts run for this call that have no port yet, with the flag that asks for them.
    pub(super) fn longitudinal_programs(&self) -> Vec<(&'static str, &'static str)> {
        let mut v = Vec::new();
        let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
        let tp = self.v.text("tpNid");
        if self.v.on("longitudinal") && !self.v.on("LongSamseg") {
            let of_tp = |name: &str| self.sh.exists(&format!("{subjects}/{tp}/{name}"));
            if of_tp("tmp/control.dat") && !self.v.on("UseLongbaseCtrlVol") {
                v.push(("mri_map_cpdat", "-long"));
            }
            if of_tp("mri/orig/002.mgz") || self.v.on("DoConf2Hires") {
                v.push(("mri_concatenate_lta", "-long"));
            }
            if self.v.on("DoCALabel") && self.v.on("UseAsegFusion") {
                v.push(("mri_fuse_segmentations", "-long"));
            }
            if self.v.on("DoAddTp") {
                v.extend([("mri_concatenate_lta", "-addtp"), ("mri_diff", "-addtp")]);
            }
        }
        if self.v.on("DoCreateBaseInput") && self.v.on("DoCreateBaseSubj") {
            v.push(("mri_concatenate_lta", "-base"));
            if self.v.words("BaseSubjsList").len() > 1 {
                v.push(("mri_diff", "-base"));
            }
        }
        v
    }
}
