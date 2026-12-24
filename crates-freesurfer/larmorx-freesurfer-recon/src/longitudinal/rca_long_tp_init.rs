// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `rca-long-tp-init -long <time point> <base> [options]` (`scripts/rca-long-tp-init`, 521 lines of tcsh): what
//! `recon-all -long` does first, in the subject `<time point>.long.<base>`: the names of the base and of its time
//! points kept, the time point's control points mapped into the base's space (`mri_map_cpdat`), its images there
//! ([`super::longmc`]), then the base's brain mask, Talairach transform, segmentation, white and pial surfaces and
//! spheres copied, each when it is missing or older than the base's. Its lines go to standard output, the
//! log given with `-log` and the list of commands (`-cf`); its own log is `scripts/rca-base-init.log` (the
//! name of its sister script, as in FreeSurfer).
//!
//! Defects: FS-1837 (`-sd`), FS-2080 (no subject), FS-1274, FS-1277 to FS-1280 (every script's), FS-1835 (`-n`).

use std::io::Write;

use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};

use super::{base_name, cd, error_exit, folder, run as run_to, say, show, words};
use crate::common::{asks_for, cp, next_arg, raw, run_script, trace_note, truth, write_file};

/// The script's name.
pub const NAME: &str = "rca-long-tp-init";
const VERSION: &str = "rca-long-tp-init 8.2.0";
const USAGE: &str = "\nrca-long-tp-init -long tp base\n  -uselongbasectrlvol\n  -hemi lh|rh\n  \
                     -expert expertoptsfile\n  -s subject : good for testing; put after -long\n\n";
const HELP: &str = include_str!("rca-long-tp-init.help.txt");
/// Always copy; and with `cp -f -p`.
const FORCE: &str = "FS_RCA_LONG_TP_INIT_CP_FORCE";
const KEEP: &str = "FS_RCA_LONG_TP_INIT_CP_FP";

/// The arguments.
struct Opts {
    tp: String,
    base: String,
    subject: Option<String>,
    samseg: bool,
    conf2hires: bool,
    pial: bool,
    base_control: bool,
    force: bool,
    run: bool,
    hemis: Vec<String>,
    expert: Option<String>,
    lf: Option<String>,
    cf: Option<String>,
}

/// `rca-long-tp-init`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    sh.env.set("FS_LOAD_DWI", "0");
    for v in [FORCE, KEEP] {
        if sh.var(v).is_none() {
            sh.env.set(v, "0");
        }
    }
    let _ = sh.var_or_stop("FREESURFER_HOME")?;
    if args.is_empty() {
        raw(sh, USAGE);
        return Err(1);
    }
    if asks_for(sh, args, "-help") {
        raw(sh, &format!("{USAGE}{VERSION}\n{HELP}"));
        return Err(1);
    }
    if asks_for(sh, args, "-version") {
        raw(sh, &format!("{VERSION}\n"));
        return Err(0);
    }
    for a in args {
        sh.check_name("the argument", a);
    }
    let o = parse(sh, args)?;
    let Some(subject) = o.subject.clone() else {
        return super::no_subject(sh, "ERROR: must spec -long");
    };
    let mut r = Start::new(sh, o, &subject, args)?;
    r.steps()
}

fn parse(sh: &mut Sh, args: &[String]) -> Flow<Opts> {
    let mut o = Opts {
        tp: String::new(),
        base: String::new(),
        subject: None,
        samseg: false,
        conf2hires: false,
        pial: true,
        base_control: false,
        force: false,
        run: true,
        hemis: words("lh rh"),
        expert: None,
        lf: None,
        cf: None,
    };
    let mut k = 0;
    while let Some(flag) = args.get(k).cloned() {
        k += 1;
        let mut next = |sh: &mut Sh| next_arg(sh, args, &mut k, &flag);
        match flag.as_str() {
            "-sd" => {
                let d = next(sh)?;
                super::subjects_dir(sh, &d)?;
            }
            "-long" | "-longitudinal" | "-long-samseg" => {
                let a = next(sh)?;
                let b = next(sh)?;
                if flag == "-long-samseg" {
                    o.samseg = true;
                    o.base = base_name(sh, &a);
                    o.subject = Some(b);
                } else {
                    (o.tp, o.base) = (base_name(sh, &a), base_name(sh, &b));
                    o.subject = Some(format!("{}.long.{}", o.tp, o.base));
                }
            }
            "-subject" | "-subjid" | "-sid" | "-s" => {
                let s = next(sh)?;
                o.subject = Some(base_name(sh, &s));
            }
            "-sb" => o.subject = Some(next(sh)?),
            "-uselongbasectrlvol" => o.base_control = true,
            "-hemi" => {
                let h = next(sh)?;
                if h != "lh" && h != "rh" {
                    sh.say(&format!("ERROR: hemi = {h}, must be either lh or rh"));
                    return error_exit(sh);
                }
                o.hemis = vec![h];
            }
            "-expert" => {
                let f = next(sh)?;
                if crate::fsr_checkxopts::check(sh, &f).is_err() {
                    return error_exit(sh);
                }
                o.expert = Some(full_path(sh, &f));
            }
            "-conf2hires" => {
                o.conf2hires = true;
                o.pial = false;
            }
            "-dontrun" => o.run = false,
            "--force-update" => o.force = true,
            "-log" => o.lf = Some(next(sh)?),
            "-cf" => o.cf = Some(next(sh)?),
            // (the status file: named, never written)
            "-sf" => {
                next(sh)?;
            }
            "-cp-fp" => sh.env.set(KEEP, "1"),
            "-no-cp-fp" => sh.env.set(KEEP, "0"),
            "-cp-force" => sh.env.set(FORCE, "1"),
            "-no-cp-force" => sh.env.set(FORCE, "0"),
            "-nolog" | "-no-log" => o.lf = Some("/dev/null".to_owned()),
            "-debug" | "--debug" => trace_note(sh),
            _ => return super::unrecognized(sh, &flag, args),
        }
    }
    Ok(o)
}

/// `` `getfullpath file` ``.
pub(super) fn full_path(sh: &mut Sh, file: &str) -> String {
    let (_, b) = sh.run("getfullpath", &[file.to_owned()]);
    larmorx_freesurfer_volumes::csh::split_output(&String::from_utf8_lossy(&b)).join(" ")
}

/// A run once its arguments are read.
struct Start<'s, 'a> {
    sh: &'s mut Sh<'a>,
    o: Opts,
    lf: Log,
    cf: Log,
    /// `$SUBJECTS_DIR`, the subject's folder, its base's.
    subjects: String,
    dir: String,
    base: String,
    /// `cp`'s flags.
    keep: Vec<String>,
    /// Copy whatever the files' ages.
    force: bool,
    started: String,
}

impl<'s, 'a> Start<'s, 'a> {
    fn new(sh: &'s mut Sh<'a>, o: Opts, subject: &str, args: &[String]) -> Flow<Self> {
        let keep = sh.var(KEEP).unwrap_or_default();
        let keep = if truth(sh, &keep)? {
            words("-f -p")
        } else {
            Vec::new()
        };
        let started = sh.date();
        let sd = super::subjects(sh)?;
        let dir = format!("{sd}/{subject}");
        for d in ["touch", "scripts", "mri/transforms", "surf", "tmp"] {
            sh.mkdir_p(&format!("{dir}/{d}"));
        }
        let cf = o.cf.clone();
        let cf = cf.unwrap_or_else(|| format!("{dir}/scripts/recon-all.cmd"));
        let lf = o.lf.clone().unwrap_or_else(|| "/dev/null".to_owned());
        let (cf, lf) = (super::log(sh, &cf), super::log(sh, &lf));
        let own = super::log(sh, &format!("{dir}/scripts/rca-base-init.log"));
        sh.rm_f(&own.name);
        super::head(sh, &own, "Log file for rca-base-init", VERSION, args)?;
        let force = sh.var(FORCE).unwrap_or_default();
        Ok(Start {
            base: format!("{sd}/{}", o.base),
            force: force != "0" && truth(sh, &force)?,
            sh,
            o,
            lf,
            cf,
            subjects: sd,
            dir,
            keep,
            started,
        })
    }

    fn steps(&mut self) -> Flow {
        if !self.o.samseg {
            self.names()?;
            self.images()?;
            self.volumes()?;
        }
        self.surfaces()?;
        for line in [
            " ".to_owned(),
            format!("Started at {} ", self.started),
            format!("Ended   at {}", self.sh.date()),
            format!("{NAME} Done"),
        ] {
            say(self.sh, &[&self.lf], &line);
        }
        Ok(())
    }

    /// The names of the base and its time points, the control points.
    fn names(&mut self) -> Flow {
        let (dir, base) = (self.dir.clone(), self.base.clone());
        cp(
            self.sh,
            &format!("{base}/base-tps"),
            &format!("{dir}/scripts/long.base-tps"),
        );
        for (name, word) in [
            ("long.base", self.o.base.clone()),
            ("long.cross", self.o.tp.clone()),
        ] {
            write_file(
                self.sh,
                &format!("{dir}/scripts/{name}"),
                &format!("{word}\n"),
            )?;
        }
        let tp = self.o.tp.clone();
        let to_base = format!("{base}/mri/transforms/{tp}_to_{}.lta", self.o.base);
        let cross = format!("{}/{tp}/tmp/control.dat", self.subjects);
        if !self.sh.exists(&cross) || self.o.base_control {
            return Ok(());
        }
        let to = format!("{dir}/tmp/control.dat");
        let old = self
            .sh
            .update_needed(&to, &[cross.clone(), to_base.clone()])
            .0;
        if old == "0" && !self.o.force {
            say(self.sh, &[&self.lf], "Long control.dat update not needed");
            return Ok(());
        }
        let cmd = [
            "mri_map_cpdat",
            "-in",
            &cross,
            "-lta",
            &to_base,
            "-out",
            &to,
        ];
        let cmd = cmd.map(str::to_owned);
        show(self.sh, &[&self.lf, &self.cf], " ", &cmd, " \n\n");
        self.go(false, &cmd)
    }

    /// The time point's images in the base's space.
    fn images(&mut self) -> Flow {
        let mut cmd = words("longmc -long");
        cmd.extend([self.o.tp.clone(), self.o.base.clone(), "-s".to_owned()]);
        cmd.push(self.subject());
        // (without -long there is neither time point nor base)
        cmd.retain(|w| !w.is_empty());
        if self.o.conf2hires {
            cmd.push("-conf2hires".to_owned());
        }
        let file = self.o.expert.clone();
        cmd.extend(super::expert(self.sh, "longmc", file.as_deref()));
        let b = self.sh.echo_bytes(&cmd);
        super::tee(self.sh, &[&self.lf], &b);
        if self.o.run {
            self.go(true, &cmd)?;
            self.touched("longmc", &cmd)?;
        }
        Ok(())
    }

    /// The subject's name as the arguments gave it.
    fn subject(&self) -> String {
        self.o.subject.clone().unwrap_or_default()
    }

    /// The base's brain mask, Talairach transform and segmentation.
    fn volumes(&mut self) -> Flow {
        let (base, id) = (self.base.clone(), self.o.base.clone());
        let mri = format!("{}/mri", self.dir);
        cd(self.sh, &mri)?;
        folder(self.sh, &[&self.lf]);
        self.copy(
            &format!("{base}/mri/brainmask.mgz"),
            &format!("./brainmask_{id}.mgz"),
            true,
            true,
        )?;
        cd(self.sh, &mri)?;
        folder(self.sh, &[&self.lf]);
        let lta = "transforms/talairach.lta";
        if let Some(cmd) = self.copy(&format!("{base}/mri/{lta}"), lta, true, true)? {
            self.touched("em_register", &cmd)?;
        }
        cd(self.sh, &mri)?;
        self.copy(
            &format!("{base}/mri/aseg.mgz"),
            &format!("aseg_{id}.mgz"),
            true,
            true,
        )?;
        Ok(())
    }

    /// The base's surfaces and spheres.
    fn surfaces(&mut self) -> Flow {
        let (base, dir) = (self.base.clone(), self.dir.clone());
        let hemis = self.o.hemis.clone();
        let of_base = |h: &str, name: &str| format!("{base}/surf/{h}.{name}");
        let own = |h: &str, name: &str| format!("{dir}/surf/{h}.{name}");
        for h in &hemis {
            self.in_scripts()?;
            for (from, to) in [
                ("white", "orig"),
                ("white", "orig_white"),
                ("pial", "orig_pial"),
            ] {
                self.copy(&of_base(h, from), &own(h, to), true, true)?;
            }
        }
        for h in &hemis {
            self.in_scripts()?;
            if let Some(cmd) = self.copy(&of_base(h, "sphere"), &own(h, "sphere"), false, true)? {
                self.touched(&format!("{h}.sphmorph"), &cmd)?;
            }
        }
        if self.o.pial {
            for h in &hemis {
                self.in_scripts()?;
                // (rare: it was copied above)
                if !self.sh.exists(&own(h, "orig_pial")) {
                    self.copy(&of_base(h, "pial"), &own(h, "orig_pial"), true, false)?;
                }
            }
        }
        Ok(())
    }

    fn in_scripts(&mut self) -> Flow {
        let d = format!("{}/scripts", self.dir);
        cd(self.sh, &d)?;
        folder(self.sh, &[&self.lf]);
        Ok(())
    }

    /// Copies a file of the base when the subject's is missing or older: the command it was.
    fn copy(
        &mut self,
        from: &str,
        to: &str,
        shown: bool,
        timed: bool,
    ) -> Flow<Option<Vec<String>>> {
        let old = self.sh.update_needed(to, &[from.to_owned()]).0;
        if old == "0" && !self.force {
            return Ok(None);
        }
        let mut cmd = vec!["cp".to_owned()];
        cmd.extend(self.keep.iter().cloned());
        cmd.extend([from.to_owned(), to.to_owned()]);
        if shown {
            show(self.sh, &[&self.lf, &self.cf], "\n ", &cmd, " \n\n");
        }
        if self.o.run {
            self.go(timed, &cmd)?;
        }
        Ok(Some(cmd))
    }

    /// Runs a command, its output into the log; the script's end when it fails.
    fn go(&mut self, timed: bool, cmd: &[String]) -> Flow {
        if self.o.run && run_to(self.sh, &[&self.lf], timed, cmd) != 0 {
            return error_exit(self.sh);
        }
        Ok(())
    }

    /// `echo $cmd > touch/<name>.touch`.
    fn touched(&mut self, name: &str, cmd: &[String]) -> Flow {
        let b = self.sh.echo_bytes(cmd);
        let f = format!("{}/touch/{name}.touch", self.dir);
        write_file(self.sh, &f, &String::from_utf8_lossy(&b))
    }
}
