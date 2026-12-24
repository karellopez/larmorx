// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all from its checks to its first step (`scripts/recon-all` 473-1189): the subject's folders,
//! its records (`scripts/recon-all.cmd`, `.env`, `.log`, `-status.log`, `IsRunning.*`,
//! `recon-config.yaml`), `-superclean` and the `-clean-*` flags, the seed and control points, `-cw256`,
//! `-show-edits`.

use larmorx_core::defects::{FS_1818, FS_1819, FS_1823};
use larmorx_freesurfer_core::ctime;
use larmorx_freesurfer_core::version::get_all_info;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh, reason};

use super::Recon;
use crate::common::{cp, raw, words_of, write_file};

/// The programs whose version goes into the log, in the script's order.
const VERSIONS: &str = "lta_convert mri_and mri_annotation2label mri_aparc2aseg mri_surf2volseg \
     mri_binarize mri_ca_label mri_ca_normalize mri_ca_register mri_cc mri_compute_overlap \
     mri_compute_seg_overlap mri_concat mri_concatenate_lta mri_convert mri_diff \
     mri_edit_wm_with_aseg mri_em_register mri_fill mri_fuse_segmentations mri_fwhm mri_gcut \
     mri_info mri_label2label mri_label2vol mri_log_likelihood mri_mask mri_matrix_multiply \
     mri_normalize mri_normalize_tp2 mri_or mri_relabel_hypointensities mri_relabel_nonwm_hypos \
     mri_remove_neck mri_robust_register mri_robust_template mris_anatomical_stats mris_ca_label \
     mris_calc mris_convert mris_curvature mris_curvature_stats mris_diff mris_divide_parcellation \
     mri_segment mri_segstats mris_euler_number mris_fix_topology mris_topo_fixer mris_jacobian \
     mris_label2annot mris_left_right_register mris_place_surface mrisp_paint mris_register \
     mris_smooth mris_sphere mris_surface_stats mri_stats2seg mris_thickness mris_thickness_diff \
     mris_topo_fixer mri_surf2surf mri_surf2vol mri_surfcluster mris_volmask mri_tessellate \
     mri_vol2surf mri_vol2vol mri_voldiff mri_watershed tkregister2_cmdl";

/// The names a flag gives that later steps read from other folders.
const RELATIVE: &[&str] = &[
    "LF",
    "SF",
    "DoneFile",
    "RestartFile",
    "TWMControlPointsFile",
    "GCADIR",
    "GCSDIR",
    "AvgCurvTifPath",
    "PatchDir",
    "measuredir",
];

impl Recon<'_, '_> {
    /// The names given relative to the folder recon-all starts in, made full names: FreeSurfer reads
    /// them from whatever folder a step is in (FS-1818).
    pub(super) fn full_names(&mut self) {
        let here = self.sh.cwd.to_string_lossy().into_owned();
        let relative = |w: &str| {
            !w.is_empty() && !w.starts_with('/') && !std::path::Path::new(w).is_absolute()
        };
        let mut found = Vec::new();
        for name in RELATIVE {
            if !self.v.has(name) {
                continue;
            }
            if let [w] = self.v.words(name)
                && relative(w)
            {
                let w = w.clone();
                self.v.one(name, format!("{here}/{w}"));
                found.push((*name, w));
            }
        }
        if let Some(l) = self.sh.var("FS_LICENSE").filter(|l| relative(l)) {
            self.sh.env.set("FS_LICENSE", format!("{here}/{l}"));
            found.push(("FS_LICENSE", l));
        }
        if found.is_empty() {
            return;
        }
        let names: Vec<&str> = found.iter().map(|(_, w)| w.as_str()).collect();
        let how = if self.sh.reproduce() {
            for (name, w) in &found {
                if *name == "FS_LICENSE" {
                    self.sh.env.set("FS_LICENSE", w.as_str());
                } else {
                    self.v.one(name, w.as_str());
                }
            }
            "read from the folder of each step, as in FreeSurfer"
        } else {
            "read from the folder recon-all started in (FreeSurfer: from the folder of each step)"
        };
        self.sh.notice(
            &FS_1818,
            format!("recon-all: relative names {}: {how}", names.join(", ")),
        );
    }

    /// `cd dir`.
    pub(super) fn cd(&mut self, dir: &str) -> Flow {
        self.sh.pushd(dir, false)?;
        self.sh.stack.pop();
        Ok(())
    }

    /// `touch name`.
    pub(super) fn touch(&mut self, name: &str) {
        crate::longitudinal::touch(self.sh, name);
    }

    /// The subject's folders and records, up to the first step.
    pub(super) fn begin(&mut self) -> Flow {
        self.v.one("StartTime", self.sh.date());
        self.started = ctime::now();
        if self.sh.var("FS_RCA_T2_MASK_71").is_none() {
            self.sh.env.set("FS_RCA_T2_MASK_71", "1");
        }
        let home = self.sh.var_or_stop("FREESURFER_HOME")?;
        let stamp = format!("{home}/build-stamp.txt");
        if self.v.on("DoVersionsOnly") && !self.sh.reproduce() {
            return self.versions_only(&stamp);
        }
        let dir = self.v.text("subjdir");
        let scripts = match self.sh.var("SUBJECTS_DIR") {
            Some(s) => format!("{s}/{}/scripts", self.v.text("subjid")),
            None => return self.sh.stop("SUBJECTS_DIR: Undefined variable."),
        };
        cp(
            self.sh,
            &stamp,
            &format!("{scripts}/lastcall.build-stamp.txt"),
        );
        self.sh.rm_f(&format!("{scripts}/patchdir.txt"));
        let patch = format!("{}\n", self.v.text("PatchDir"));
        write_file(self.sh, &format!("{scripts}/patchdir.txt"), &patch)?;
        let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
        self.sh.say(&format!("INFO: SUBJECTS_DIR is {subjects}"));
        self.sh.pushd(&home, false)?;
        let true_home = self.sh.pwd();
        self.sh.popd(false)?;
        self.v.one("freesurfer_home_true", true_home.as_str());
        self.sh.say(&format!("Actual FREESURFER_HOME {true_home}"));
        if self.v.on("DoSuperClean") {
            self.super_clean(&dir)?;
        }
        self.cd(&dir)?;
        for d in [
            "mri",
            "scripts",
            "surf",
            "tmp",
            "label",
            "touch",
            "stats",
            "trash",
            "mri/transforms",
            "mri/transforms/bak",
            "mri/orig",
        ] {
            self.sh.mkdir_p(d);
        }
        // (an edited talairach.xfm is kept under this date)
        let tm = ctime::localtime(&self.sh.env, self.started);
        self.v.one(
            "DateString",
            format!(
                "{:02}{:02}{:02}{:02}{:02}",
                tm.year % 100,
                tm.mon + 1,
                tm.mday,
                tm.hour,
                tm.min
            ),
        );
        self.v.one("touchdir", format!("{dir}/touch"));
        let (config, unknown) = (self.config_text.clone(), self.unknown_text.clone());
        for (f, t) in [("recon-config.yaml", config), ("unknown-args.txt", unknown)] {
            self.sh.rm_f(&format!("scripts/{f}"));
            write_file(self.sh, &format!("scripts/{f}"), &t)?;
        }
        if !self.v.on("DoVersionsOnly") {
            self.command_and_environment(&dir, &home, &true_home)?;
        } else {
            // (reproduce) FreeSurfer's log and status are its standard output
            self.v.one("LF", "/dev/stdout");
            self.v.one("SF", "/dev/stdout");
        }
        self.open_log(&dir)?;
        self.log_header(&home, &true_home, &stamp)?;
        if self.v.on("DoVersionsOnly") {
            return Err(0);
        }
        for name in ["DoneFile", "ErrorFile"] {
            let f = self.v.text(name);
            self.sh.rm_f(&f);
        }
        self.is_running(&dir)?;
        self.home_of_before(&dir, &home);
        self.open_status(&dir)?;
        self.wait_for_file()?;
        if !self.v.on("RunIt") {
            self.log(
                "LF",
                "INFO: -dontrun flag is in effect, so subsequent commands",
            );
            self.log("LF", "may not have accurate arguments!");
        }
        self.again = self.restarts();
        if self.again {
            return Ok(());
        }
        self.clean(&dir)?;
        self.seeds(&dir)?;
        self.control_points(&dir)?;
        if self.v.on("DoConformWidth256") {
            self.log(
                "LF",
                "-cw256 option is now persistent (remove with -clean-cw256)",
            );
            self.touch(&format!("{dir}/tmp/cw256"));
        }
        if self.v.on("DoShowEdits") {
            self.show_edits(&dir)?;
        }
        Ok(())
    }

    /// `-onlyversions` (FS-1815 corrected): the versions on standard output, nothing written.
    fn versions_only(&mut self, stamp: &str) -> Flow {
        self.v.one("LF", "/dev/stdout");
        let home = self.sh.var_or_stop("FREESURFER_HOME")?;
        self.log_header(&home, &home, stamp)?;
        Err(0)
    }

    /// `-superclean`: everything of the subject but `mri/orig`.
    fn super_clean(&mut self, dir: &str) -> Flow {
        raw(self.sh, "super-cleaning...\n");
        let mut cmd = vec!["rm".to_owned(), "-Rfv".to_owned()];
        for d in [
            "label",
            "scripts",
            "stats",
            "surf",
            "tmp",
            "touch",
            "trash",
            "mri/transforms",
        ] {
            cmd.push(format!("{dir}/{d}"));
        }
        self.sh.say(&cmd.join(" "));
        let run = self.v.on("RunIt");
        if run {
            for d in &cmd[2..] {
                let p = self.sh.path(d);
                self.remove_loudly(&p, d);
            }
        }
        // `mri/*` and `mri/.xdebug*`, as the shell finds them now
        let mut files: Vec<String> = Vec::new();
        for hidden in [false, true] {
            let mut some: Vec<String> = std::fs::read_dir(self.sh.path(&format!("{dir}/mri")))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| {
                    if hidden {
                        n.starts_with(".xdebug")
                    } else {
                        !n.starts_with('.')
                    }
                })
                .map(|n| format!("{dir}/mri/{n}"))
                .collect();
            some.sort();
            files.extend(some);
        }
        if files.is_empty() {
            if self.sh.reproduce() {
                self.sh.notice(
                    &FS_1819,
                    "recon-all: -superclean of a subject whose mri folder is empty: ends as in FreeSurfer",
                );
                return self.sh.stop("set: No match.");
            }
            self.sh.notice(
                &FS_1819,
                "recon-all: -superclean of a subject whose mri folder is empty: nothing to remove there (FreeSurfer stops: set: No match.)",
            );
            return Ok(());
        }
        self.sh.say(&format!("rm -v {}", files.join(" ")));
        if run {
            for f in files {
                let p = self.sh.path(&f);
                if p.is_dir() {
                    let _ = writeln!(self.sh.err, "rm: cannot remove '{f}': Is a directory");
                } else {
                    self.remove_loudly(&p, &f);
                }
            }
        }
        Ok(())
    }

    /// `rm -Rfv name`: each file, then each folder, with its line.
    fn remove_loudly(&mut self, p: &std::path::Path, name: &str) {
        let Ok(m) = std::fs::symlink_metadata(p) else {
            return;
        };
        let done = if m.is_dir() {
            let mut inside: Vec<_> = std::fs::read_dir(p)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .collect();
            inside.sort();
            for f in inside {
                let n = f.file_name().unwrap_or_default().to_string_lossy();
                self.remove_loudly(&f, &format!("{name}/{n}"));
            }
            std::fs::remove_dir(p)
        } else {
            std::fs::remove_file(p)
        };
        match done {
            Ok(()) => {
                let what = if m.is_dir() {
                    "removed directory"
                } else {
                    "removed"
                };
                let _ = writeln!(self.sh.out, "{what} '{name}'");
            }
            Err(e) => {
                let _ = writeln!(self.sh.err, "rm: cannot remove '{name}': {}", reason(&e));
            }
        }
    }

    /// `scripts/recon-all.cmd` (every command, over all runs) and `scripts/recon-all.env`.
    fn command_and_environment(&mut self, dir: &str, home: &str, true_home: &str) -> Flow {
        let cf = format!("{dir}/scripts/{}", self.v.text("CF_DEFAULT_NAME"));
        self.v.one("CF", cf);
        self.append("CF", "\n\n#---------------------------------\n")?;
        let line = format!("# New invocation of recon-all {} \n", self.sh.date());
        self.append("CF", &line)?;
        let f = format!("{dir}/scripts/recon-all.env");
        self.v.one("ENVF", f.as_str());
        if self.sh.exists(&f) {
            self.sh.mv(&f, &format!("{f}.bak"));
        }
        let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
        let mut t = format!(
            "{}\nFREESURFER_HOME {home}\nActual FREESURFER_HOME {true_home}\n{}\nsetenv \
             SUBJECTS_DIR {subjects}\n{}\n{}\n\n",
            self.sh.date(),
            self.sh.pwd(),
            self.input.join(" "),
            self.sh.uname_a()
        );
        if let Ok(r) = std::fs::read_to_string("/etc/os-release") {
            t.push_str(&r);
        }
        t.push('\n');
        t.push_str(&super::system::limits());
        t.push('\n');
        for (k, v) in self.sh.env.iter() {
            t.push_str(&format!(
                "{}={}\n",
                k.to_string_lossy(),
                v.to_string_lossy()
            ));
        }
        write_file(self.sh, &f, &t)
    }

    /// The log's name, and its lines of a new run when it is there already.
    fn open_log(&mut self, dir: &str) -> Flow {
        let given = !self.v.words("LF").is_empty();
        if !given {
            let lf = format!("{dir}/scripts/{}", self.v.text("LF_DEFAULT_NAME"));
            self.v.one("LF", lf);
        }
        let lf = self.v.text("LF");
        if !self.sh.exists(&lf) && lf != "/dev/null" {
            return Ok(());
        }
        if !given {
            super::system::list(self.sh, &lf);
            if !self.v.on("AppendLog") {
                self.sh.mv(&lf, &format!("{lf}.old"));
                return Ok(());
            }
        }
        self.append("LF", "\n\n\n#New# invocation of recon-all \n\n\n\n")
    }

    /// The log's first lines: the call, the system, every program's version, the atlases.
    fn log_header(&mut self, home: &str, true_home: &str, stamp: &str) -> Flow {
        let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
        let subject = self.v.text("subjid");
        let text = format!(
            "\n{}\ncd {}\nsetenv SUBJECTS_DIR {subjects}\n{home}/bin/recon-all {}\n\nsubjid \
             {subject}\nsetenv SUBJECTS_DIR {subjects}\nFREESURFER_HOME {home}\nActual \
             FREESURFER_HOME {true_home}\n",
            self.sh.date(),
            self.sh.pwd(),
            self.input.join(" ")
        );
        self.append("LF", &text)?;
        if self.sh.exists(stamp) {
            let line = format!("build-stamp.txt: {}\n", words_of(self.sh, stamp).join(" "));
            self.append("LF", &line)?;
        }
        let uname = self.sh.uname_a();
        self.log("LF", &uname);
        if let Ok(r) = std::fs::read_to_string("/etc/os-release") {
            self.log_text("LF", &r);
        }
        self.append("LF", &super::system::limits())?;
        if let Some(free) = super::system::memory(self.sh) {
            self.append("LF", &format!("\n{free}\n"))?;
        }
        for (name, before) in [("PBS_JOBID", "pbsjob"), ("SLURM_JOB_ID", "SLURM_JOB_ID")] {
            if let Some(j) = self.sh.var(name) {
                self.append("LF", &format!("{before} {j}\n"))?;
            }
        }
        let version = self.sh.var("FS_RECON_VERSION").unwrap_or_default();
        let mut t =
            format!("########################################\nprogram versions used\n{version}\n");
        for prog in VERSIONS.split_whitespace() {
            t.push_str(&self.version_lines(prog));
        }
        t.push_str("mri_motion_correct.fsl 8.2.0\n");
        t.push_str(&self.version_lines("mri_convert"));
        if !self.v.on("DoAntsN3") && !self.v.on("DoAntsN4") {
            t.push_str(&super::system::nu_correct_version(self.sh));
        }
        self.append("LF", &t)?;
        // (the script's loop variable: what a step without a command of its own keeps in its touch file)
        self.v
            .one("cmd", VERSIONS.split_whitespace().last().unwrap_or(""));
        for f in [".xdebug_mris_curvature_stats", ".xdebug_mris_calc"] {
            self.sh.rm_f(f);
        }
        let hashes = "#######################################";
        let mut t = format!("{hashes}\n");
        for name in ["GCADIR", "GCA", "GCASkull", "AvgCurvTif", "GCSDIR", "GCS"] {
            t.push_str(&format!("{name} {}\n", self.v.text(name)));
        }
        t.push_str(&format!("{hashes}\n"));
        self.append("LF", &t)
    }

    /// What `<program> -all-info` prints.
    fn version_lines(&mut self, prog: &str) -> String {
        let shown = if prog == "tkregister2_cmdl" {
            "tkregister2"
        } else {
            prog
        };
        let argv = [prog.to_owned(), "-all-info".to_owned()];
        let env = self.sh.env.clone();
        let line = get_all_info(&mut self.sh.g, &env, &argv, shown);
        let before = match prog {
            "mri_convert" | "mris_convert" => format!("{prog} -all-info \n"),
            "lta_convert" | "mri_robust_register" | "mri_robust_template" => "8.2.0\n\n".to_owned(),
            _ => String::new(),
        };
        format!("{before}{line}\n")
    }

    /// `scripts/IsRunning.*`: the script's guard against a second run of the same subject.
    fn is_running(&mut self, dir: &str) -> Flow {
        self.v.clear("IsRunningFile");
        if !self.v.on("DoIsRunning") {
            return Ok(());
        }
        let name = |h: &str| format!("{dir}/scripts/IsRunning.{h}");
        let mut found = None;
        let own = if let [hemi] = self.v.words("hemilist") {
            let own = name(hemi);
            if self.sh.exists(&name("lh+rh")) {
                found = Some(name("lh+rh"));
            }
            own
        } else {
            for h in ["lh", "rh"] {
                if self.sh.exists(&name(h)) {
                    found = Some(name(h));
                }
            }
            name("lh+rh")
        };
        self.v.one("IsRunningFile", own.as_str());
        if self.sh.exists(&own) {
            found = Some(own.clone());
        }
        let subject = self.v.text("subjid");
        if let Some(f) = found {
            raw(
                self.sh,
                "\nERROR: it appears that recon-all is already running\n",
            );
            self.sh.say(&format!(
                "for {subject} based on the presence of {f}. It could"
            ));
            raw(
                self.sh,
                "also be that recon-all was running at one point but\ndied in an unexpected way. \
                 If it is the case that there\nis a process running, you can kill it and start \
                 over or\njust let it run. If the process has died, you should type:\n\n",
            );
            self.sh.say(&format!(" rm {f}"));
            raw(
                self.sh,
                "\nand re-run. Or you can add -no-isrunning to the recon-all\ncommand-line. The \
                 contents of this file are:\n\
                 ----------------------------------------------------------\n",
            );
            let (_, text) = self.sh.cat(&f);
            let _ = self.sh.out.write_all(&text);
            raw(
                self.sh,
                "----------------------------------------------------------\n",
            );
            return Err(1);
        }
        let mut t = format!(
            "------------------------------\nSUBJECT {subject}\nHEMI    {}\nDATE {}\n",
            self.v.text("hemilist"),
            self.sh.date()
        );
        t.push_str(&self.who(true));
        if let Some(j) = self.sh.var("PBS_JOBID") {
            t.push_str(&format!("pbsjob {j}\n"));
        }
        write_file(self.sh, &own, &t)
    }

    /// The user, the machine and the version, as the records of a run name them.
    pub(super) fn who(&mut self, process: bool) -> String {
        let user = super::system::user(self.sh);
        let u = super::system::names(self.sh);
        let id = if process {
            format!("PROCESSID {} \n", std::process::id())
        } else {
            String::new()
        };
        let version = self.sh.var("FS_RECON_VERSION").unwrap_or_default();
        format!(
            "USER {user}\nHOST {}\n{id}PROCESSOR {}\nOS {}\n{}\n{version}\n",
            u.0,
            u.1,
            u.2,
            self.sh.uname_a()
        )
    }

    /// `scripts/csurfdir`: the installation an old version recorded.
    fn home_of_before(&mut self, dir: &str, home: &str) {
        let f = format!("{dir}/scripts/csurfdir");
        if self.v.on("DoCleanCSDF") && self.sh.exists(&f) {
            self.sh.rm_f(&f);
            self.sh.say(&format!("removed '{f}'"));
        }
        if !self.sh.exists(&f) {
            return;
        }
        let before = words_of(self.sh, &f).join(" ");
        if before != home {
            self.log(
                "LF",
                "INFO: current FREESURFER_HOME does not match that of previous processing.",
            );
            self.log("LF", &format!("    Current: {home}"));
            self.log("LF", &format!("    Previous: {before}"));
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    /// The status file, and the record of the script itself.
    fn open_status(&mut self, dir: &str) -> Flow {
        let given = !self.v.words("SF").is_empty();
        if !given {
            let sf = format!("{dir}/scripts/{}", self.v.text("SF_DEFAULT_NAME"));
            self.v.one("SF", sf);
        }
        let sf = self.v.text("SF");
        if self.sh.exists(&sf) {
            if !given && !self.v.on("AppendStatus") {
                self.sh.mv(&sf, &format!("{sf}.old"));
            } else {
                self.append("SF", "\n\n\n#New# invocation of recon-all \n\n\n\n")?;
            }
        }
        let t = format!("status file for recon-all\n{}\n", self.sh.date());
        self.append("SF", &t)?;
        write_file(
            self.sh,
            &format!("{dir}/scripts/recon-all.local-copy"),
            "# recon-all of larmorx-freesurfer (FreeSurfer 8.2.0's replica in Rust): there is no script to copy\n",
        )
    }

    /// `-waitfor`: until the file is there, a minute between looks.
    fn wait_for_file(&mut self) -> Flow {
        if self.v.words("WaitForFile").is_empty() {
            return Ok(());
        }
        let f = self.v.text("WaitForFile");
        for l in [
            format!("Waiting for {f}"),
            format!("  WaitSleep {}", self.v.text("WaitSleep")),
            format!("  nWaitsMax {}", self.v.text("nWaitsMax")),
        ] {
            self.log("SF LF", &l);
        }
        let mut n = 1;
        while !self.sh.exists(&f) && n < 1000 {
            std::thread::sleep(std::time::Duration::from_secs(60));
            n += 1;
        }
        if !self.sh.exists(&f) {
            self.sh.say(&format!("ERROR: timed out waiting for {f}"));
            return self.error_exit();
        }
        let line = format!("Finished Waiting {}", self.sh.date());
        self.log("SF LF", &line);
        Ok(())
    }

    /// Runs `f` in the script's shell with its messages kept apart: its status and them.
    pub(super) fn aside(&mut self, f: impl FnOnce(&mut Sh) -> u8) -> (u8, String) {
        let (status, err) = crate::runner::aside(self.sh, f);
        (status, String::from_utf8_lossy(&err).into_owned())
    }

    /// `mv -f <files> <trash>` with its line and messages in the log.
    fn trash(&mut self, from: &str, dir: &str) -> Flow {
        let line = format!("mv -f {from} {dir}/trash");
        self.v.put(
            "cmd",
            line.split(' ').map(str::to_owned).collect::<Vec<_>>(),
        );
        self.log_command("LF CF", &line);
        if !self.v.on("RunIt") {
            return Ok(());
        }
        let files = if from.contains('*') {
            let shell = larmorx_freesurfer_volumes::csh::Shell {
                env: &self.sh.env,
                cwd: self.sh.cwd.clone(),
                stack: Vec::new(),
            };
            match shell.args("mv", &[from.to_owned()]) {
                Ok(f) => f,
                Err(f) => {
                    self.log_text("LF", &f.stderr);
                    return Ok(());
                }
            }
        } else {
            vec![from.to_owned()]
        };
        for f in files {
            let to = format!("{dir}/trash");
            let (status, err) = self.aside(|sh| sh.mv(&f, &to));
            if status != 0 {
                self.log_text("LF", &err);
            }
        }
        Ok(())
    }

    /// The `-clean-*` flags: files a person edited, moved to `trash`.
    fn clean(&mut self, dir: &str) -> Flow {
        for (switch, files) in [
            ("DoCleanSeed", &["scripts/seed-*.crs.man.dat"][..]),
            ("DoCleanCW256", &["tmp/cw256"]),
            (
                "DoCleanTal",
                &["mri/transforms/talairach.xfm", "mri/orig_nu.mgz"],
            ),
            ("DoCleanLta", &["mri/transforms/*.lta"]),
            (
                "DoCleanPFH",
                &[
                    "mri/optimal_preflood_height",
                    "mri/optimal_skullstrip_invol",
                ],
            ),
            ("DoCleanBM", &["mri/brainmask.mgz"]),
            (
                "DoCleanASeg",
                &[
                    "mri/aseg.mgz",
                    "mri/aseg.presurf.mgz",
                    "mri/aseg.manedit.mgz",
                ],
            ),
            ("DoCleanWM", &["mri/wm.mgz", "mri/wm.seg.mgz"]),
            ("DoCleanFilled", &["mri/filled.mgz"]),
            ("DoCleanCP", &["tmp/control.dat"]),
            ("DoCleanTWM", &["tmp/twm.dat"]),
            ("DoCleanBFSE", &["mri/brain.finalsurfs.manedit.mgz"]),
            ("DoCleanXopts", &["scripts/expert-options"]),
        ] {
            if self.v.on(switch) {
                for f in files {
                    self.trash(&format!("{dir}/{f}"), dir)?;
                }
            }
        }
        for (switch, name) in [("DoCleanT2", "T2"), ("DoCleanFLAIR", "FLAIR")] {
            if !self.v.on(switch) {
                continue;
            }
            for f in [
                format!("{dir}/mri/{name}.mgz"),
                format!("{dir}/mri/transforms/{name}raw.lta"),
                format!("{dir}/mri/transforms/{name}raw.auto.lta"),
            ] {
                if self.sh.exists(&f) {
                    self.trash(&f, dir)?;
                }
            }
        }
        Ok(())
    }

    /// The points a person placed: those of the command line are kept in the subject's folder, and
    /// a kept one counts in every later run.
    fn seeds(&mut self, dir: &str) -> Flow {
        for (name, file, what) in [
            ("PonsSeedCRS", "pons", "Pons"),
            ("CCSeedCRS", "cc", "CC"),
            ("LHSeedCRS", "lh", "LH"),
            ("RHSeedCRS", "rh", "RH"),
            ("WSSeedPoint", "ws", "watershed"),
        ] {
            let f = format!("{dir}/scripts/seed-{file}.crs.man.dat");
            if !self.v.words(name).is_empty() {
                let t = format!(
                    "# Manually specified seed CRS for {what}\n{}\n",
                    self.v.text(name)
                );
                write_file(self.sh, &f, &t)?;
            }
            if self.sh.exists(&f) {
                let (_, text) = self.sh.cat(&f);
                let words = String::from_utf8_lossy(&text)
                    .lines()
                    .filter(|l| !l.contains('#'))
                    .flat_map(|l| l.split_whitespace().map(str::to_owned).collect::<Vec<_>>())
                    .collect();
                self.v.put(name, words);
            }
        }
        Ok(())
    }

    /// The control points: the subject's `tmp/control.dat` for the intensities, `tmp/twm.dat` (or
    /// `-twm`'s file, copied there) for the white matter.
    fn control_points(&mut self, dir: &str) -> Flow {
        let f = format!("{dir}/tmp/control.dat");
        self.v.one("ControlPointsFile", f.as_str());
        if self.sh.exists(&f) {
            self.v.switch("UseControlPoints", true);
        }
        let own = format!("{dir}/tmp/twm.dat");
        self.v.one("DefaultTWMControlPointsFile", own.as_str());
        if self.v.on("UseTWMControlPoints") {
            let given = self.v.text("TWMControlPointsFile");
            let run = self.v.on("RunIt");
            self.log_text("LF CF", &format!("\n mkdir -p {dir}/tmp\n"));
            if run {
                self.sh.mkdir_p(&format!("{dir}/tmp"));
            }
            self.log_command("LF CF", &format!("cp -vf {given} {own}"));
            let cmd = ["cp", "-vf", &given, &own].map(str::to_owned);
            self.v.put("cmd", cmd.to_vec());
            if run {
                let (status, err) = self.aside(|sh| cp(sh, &given, &own));
                self.log_text("LF", &err);
                if status != 0 {
                    return self.error_exit();
                }
                self.log("LF", &format!("'{given}' -> '{own}'"));
            }
            self.v.one("TWMControlPointsFile", own);
        } else if self.sh.exists(&own) {
            self.v.switch("UseControlPoints", true);
            self.v.one("TWMControlPointsFile", own);
        }
        Ok(())
    }

    /// `` `grep mri_compile_edits_found <log> | awk '{print $1}'` ``: FS-1823: the message of a volume that is not
    /// there ends in a zero byte in FreeSurfer, `grep` then takes the log for a binary file, and the edits of the
    /// volumes that are there are not counted.
    fn counted(&mut self, log: &str, found: Option<i32>, text: &str) -> i32 {
        let n = found.unwrap_or(0);
        if self.sh.reproduce() {
            if found.is_none() || !text.contains('\0') {
                return n;
            }
            let _ = writeln!(self.sh.err, "grep: {log}: binary file matches");
            self.sh.notice(
                &FS_1823,
                format!("recon-all: -show-edits: the {n} edits of the volumes are not counted, as in FreeSurfer (one of its volumes is not there)"),
            );
            return 0;
        }
        if n != 0 && text.lines().any(|l| l.starts_with("error: ")) {
            self.sh.notice(
                &FS_1823,
                format!("recon-all: -show-edits: the {n} edits of the volumes are counted (FreeSurfer loses them where one of its volumes is not there)"),
            );
        }
        n
    }

    /// `-show-edits`: what a person changed. The volumes' edits are `mri_compile_edits`' to find.
    fn show_edits(&mut self, dir: &str) -> Flow {
        let mut n = 0;
        let subject = self.v.text("subjid");
        self.log("LF", "-----------------------------------------------");
        self.log(
            "LF",
            &format!("Subject {subject} has the following edits..."),
        );
        let f = self.v.text("ControlPointsFile");
        if self.sh.exists(&f) {
            n += 1;
            let (_, text) = self.sh.cat(&f);
            let points: Vec<String> = String::from_utf8_lossy(&text)
                .lines()
                .filter(|l| l.contains("numpoints"))
                .filter_map(|l| l.split_whitespace().nth(1).map(str::to_owned))
                .collect();
            let line = format!("{} control points declared in file {f}", points.join(" "));
            self.log("LF", &line);
        }
        let pons = format!("{dir}/scripts/seed-pons.crs.man.dat");
        if self.sh.exists(&pons) {
            n += 1;
            self.log(
                "LF",
                &format!("Manually specified seed CRS for Pons in file {pons}"),
            );
        }
        for (name, file, what) in [
            ("CCSeedCRS", "cc", "CC"),
            ("LHSeedCRS", "lh", "LH"),
            ("RHSeedCRS", "rh", "RH"),
            ("WSSeedPoint", "ws", "watershed"),
        ] {
            if !self.v.words(name).is_empty() {
                n += 1;
                let line = format!(
                    "Manually specified seed CRS for {what} in file {dir}/scripts/seed-{file}.crs.man.dat"
                );
                self.log("LF", &line);
            }
        }
        for (name, what) in [("XOptsFile", "Expert"), ("GlobXOptsFile", "Global expert")] {
            let f = self.v.text(name);
            if !f.is_empty() && self.sh.exists(&f) {
                n += 1;
                self.log("LF", &format!("{what} options declared in file {f}"));
            }
        }
        let read = |r: &Self, f: &str| std::fs::read(r.sh.path(&format!("{dir}/{f}"))).ok();
        let xfm = read(self, "mri/transforms/talairach.xfm");
        let auto = read(self, "mri/transforms/talairach.auto.xfm");
        if xfm.is_some() && auto.is_some() && xfm != auto {
            n += 1;
            self.log("LF", "The talairach.xfm file appears to have been edited");
        }
        if self.sh.exists(&format!("{dir}/tmp/cw256")) {
            n += 1;
            self.log("LF", "Conform-width (reduce FOV) to 256 is enabled");
        }
        self.v.put(
            "cmd",
            vec![
                "mri_compile_edits".to_owned(),
                subject.clone(),
                format!("{dir}/mri/edits.mgz"),
            ],
        );
        if self.v.on("RunIt") {
            let own = format!("{dir}/tmp/compile_edits");
            self.sh.rm_f(&own);
            let [log, own] = [self.v.text("LF"), own].map(|name| Log { name, fixed: None });
            let cmd = self.v.words("cmd").to_vec();
            crate::longitudinal::run(self.sh, &[&log, &own], false, &cmd);
            let (_, text) = self.sh.cat(&own.name);
            let shown = String::from_utf8_lossy(&text);
            let found = shown
                .lines()
                .find(|l| l.contains("mri_compile_edits_found"))
                .and_then(|l| l.split_whitespace().next())
                .map(|k| k.parse::<i32>().unwrap_or(0));
            n += self.counted(&own.name, found, &shown);
        }
        self.log("LF", &format!("{n} edits were found for subject {subject}"));
        Ok(())
    }
}
