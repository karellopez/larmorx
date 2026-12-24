// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `rca-base-init -base <base> -tp <time point> ... [options]` (`scripts/rca-base-init`, 472 lines of tcsh): what
//! `recon-all -base` does first: the time points' `norm.mgz` registered to their median, which becomes the base's
//! space (`mri_robust_template`; a single time point is made upright instead, [`super::make_upright`]), their `orig.mgz`
//! averaged there, the transforms both ways, and the union of their brain masks (`brainmask_template.mgz`).
//! `-base-affine` registers the whole heads with an affine transform in between; `-base-invol` averages
//! another volume than `orig.mgz`; `-nobase-init`, `-noskullstrip` leave a part out. A warning when the time points'
//! images differ in their grid (`mri_diff`), and FreeSurfer's pause of ten seconds after it.
//!
//! Defects: FS-1837 (`-sd`), FS-2080 (no subject), FS-1274, FS-1277 to FS-1280 (every script's).

use std::io::Write;

use larmorx_core::defects::FS_2080;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};

use super::{base_name, cd, error_exit, folder, run as run_to, say, show, words};
use crate::common::{asks_for, next_arg, raw, run_script, trace_note};

/// The script's name.
pub const NAME: &str = "rca-base-init";
const VERSION: &str = "rca-base-init 8.2.0";
const USAGE: &str = "\ncommand\n\n\n\n";
const HELP: &str = include_str!("rca-base-init.help.txt");

/// The arguments.
struct Opts {
    subject: Option<String>,
    points: Vec<String>,
    affine: bool,
    base: bool,
    strip: bool,
    volume: String,
    lf: Option<String>,
    cf: Option<String>,
    sf: Option<String>,
}

/// `rca-base-init`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    sh.env.set("FS_LOAD_DWI", "0");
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
        return super::no_subject(sh, "ERROR: must spec subject");
    };
    if o.points.is_empty() {
        sh.say("ERROR: must specify subjects for base subject using -base-tp");
        return Err(1);
    }
    let started = sh.date();
    let sd = super::subjects(sh)?;
    let dir = format!("{sd}/{subject}");
    for d in ["touch", "scripts", "mri/transforms", "surf", "tmp"] {
        sh.mkdir_p(&format!("{dir}/{d}"));
    }
    let named = |given: &Option<String>, other: &str| {
        given
            .clone()
            .unwrap_or_else(|| format!("{dir}/scripts/{other}"))
    };
    let (cf, sf) = (
        named(&o.cf, "recon-all.cmd"),
        named(&o.sf, "recon-all-status.log"),
    );
    let lf = o.lf.clone().unwrap_or_else(|| "/dev/null".to_owned());
    let (cf, sf, lf) = (
        super::log(sh, &cf),
        super::log(sh, &sf),
        super::log(sh, &lf),
    );
    let own = super::log(sh, &format!("{dir}/scripts/rca-base-init.log"));
    sh.rm_f(&own.name);
    super::head(sh, &own, "Log file for rca-base-init", VERSION, args)?;
    let mut b = Base {
        sh,
        o,
        lf,
        cf,
        sf,
        own,
        subjects: sd,
        dir,
        id: subject,
    };
    if b.o.base {
        b.template()?;
    }
    if b.o.strip {
        b.brain_mask()?;
    }
    for line in [
        " ".to_owned(),
        format!("Started at {started} "),
        format!("Ended   at {}", b.sh.date()),
        format!("{NAME} Done"),
    ] {
        say(b.sh, &[&b.lf], &line);
    }
    Ok(())
}

fn parse(sh: &mut Sh, args: &[String]) -> Flow<Opts> {
    let mut o = Opts {
        subject: None,
        points: Vec::new(),
        affine: false,
        base: true,
        strip: true,
        volume: "orig.mgz".to_owned(),
        lf: None,
        cf: None,
        sf: None,
    };
    let mut k = 0;
    while let Some(flag) = args.get(k).cloned() {
        k += 1;
        let mut next = |sh: &mut Sh| next_arg(sh, args, &mut k, &flag);
        match flag.as_str() {
            "-s" => o.subject = Some(next(sh)?),
            "-sd" => {
                let d = next(sh)?;
                super::subjects_dir(sh, &d)?;
            }
            "-base" | "-base-affine" => {
                o.affine |= flag == "-base-affine";
                let s = next(sh)?;
                o.subject = Some(base_name(sh, &s));
            }
            "-base-init" => o.base = true,
            "-nobase-init" => o.base = false,
            "-base-tp" | "-tp" => {
                let tp = next(sh)?;
                let tp = base_name(sh, &tp);
                o.points.push(tp.clone());
                if o.subject.is_none() {
                    if sh.reproduce() {
                        return super::no_subject(sh, "");
                    }
                    sh.notice(
                        &FS_2080,
                        "rca-base-init: -tp before -base taken (FreeSurfer's script stops with the shell's message)",
                    );
                }
                if o.subject.as_ref() == Some(&tp) {
                    raw(
                        sh,
                        "ERROR: you need to specify a new ID for the base/template. \n\
                         It cannot be one of the time points.\nFind more info at:\n\
                         http://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing\n",
                    );
                    return Err(1);
                }
            }
            "-base-invol" => o.volume = next(sh)?,
            "-skullstrip" => o.strip = true,
            "-noskullstrip" => o.strip = false,
            "-log" => o.lf = Some(next(sh)?),
            "-cf" => o.cf = Some(next(sh)?),
            "-sf" => o.sf = Some(next(sh)?),
            "-nolog" | "-no-log" => o.lf = Some("/dev/null".to_owned()),
            "-debug" | "--debug" => trace_note(sh),
            _ => return super::unrecognized(sh, &flag, args),
        }
    }
    Ok(o)
}

/// A run once its arguments are read.
struct Base<'s, 'a> {
    sh: &'s mut Sh<'a>,
    o: Opts,
    lf: Log,
    cf: Log,
    sf: Log,
    own: Log,
    /// `$SUBJECTS_DIR`, the base's folder and name.
    subjects: String,
    dir: String,
    id: String,
}

impl Base<'_, '_> {
    /// The volume `name` of every time point.
    fn of_points(&self, name: &str) -> Vec<String> {
        let volume = |p: &String| format!("{}/{p}/mri/{name}", self.subjects);
        self.o.points.iter().map(volume).collect()
    }

    /// The transform of every time point to the base (`after`: what its name ends with).
    fn transforms(&self, after: &str) -> Vec<String> {
        let lta = |p: &String| format!("{}/mri/transforms/{p}_to_{}{after}.lta", self.dir, self.id);
        self.o.points.iter().map(lta).collect()
    }

    /// The command into the logs, then run; the script's end when it fails.
    fn step(&mut self, cmd: Vec<String>) -> Flow {
        if self.try_step(&cmd) != 0 {
            return error_exit(self.sh);
        }
        Ok(())
    }

    fn try_step(&mut self, cmd: &[String]) -> u8 {
        show(
            self.sh,
            &[&self.lf, &self.cf, &self.own],
            "\n ",
            cmd,
            " \n\n",
        );
        run_to(self.sh, &[&self.lf, &self.own], true, cmd)
    }

    /// `mri_robust_template` on `volumes`.
    fn robust(&mut self, volumes: Vec<String>, rest: Vec<String>) -> Flow {
        let mut cmd = words("mri_robust_template --mov");
        cmd.extend(volumes);
        cmd.extend(rest);
        self.step(cmd)
    }

    /// The base's space and its image.
    fn template(&mut self) -> Flow {
        let dir = self.dir.clone();
        let rule = format!("#{}", "-".repeat(44));
        say(self.sh, &[&self.lf, &self.cf], &rule);
        let title = format!("#@# Longitudinal Base Subject Creation {}", self.sh.date());
        say(self.sh, &[&self.sf, &self.lf, &self.cf, &self.own], &title);
        cd(self.sh, &dir)?;
        folder(self.sh, &[&self.lf, &self.own]);
        self.sh.rm_f("base-tps");
        let points = self.o.points.clone();
        let raw_of = self.of_points("rawavg.mgz");
        let mut differ = false;
        for (k, p) in points.iter().enumerate() {
            let list = self.sh.path("base-tps");
            let line = self.sh.echo_bytes(std::slice::from_ref(p));
            let added = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(list)
                .and_then(|mut f| f.write_all(&line));
            if let Err(e) = added {
                let why = larmorx_freesurfer_volumes::script::reason(&e);
                return self.sh.stop(&format!("base-tps: {why}."));
            }
            if *p != points[0] {
                let mut cmd = words("mri_diff --notallow-pix --notallow-geo");
                cmd.extend([raw_of[k].clone(), raw_of[0].clone()]);
                differ |= self.try_step(&cmd) != 0;
            }
        }
        if differ {
            self.warn();
        }
        let to = |name: &str| vec!["--template".to_owned(), format!("{dir}/mri/{name}")];
        let list = |flag: &str, of: Vec<String>| {
            let mut v = vec![flag.to_owned()];
            v.extend(of);
            v
        };
        let median = words("--average 1");
        let sat = words("--sat 4.685");
        let ltas = self.transforms("");
        let norms = self.of_points("norm.mgz");
        let volumes = self.of_points(&self.o.volume);
        if let ([norm], [lta], [volume]) = (&norms[..], &ltas[..], &volumes[..]) {
            // a single time point: its base is itself, made upright
            let template = format!("{dir}/mri/norm_template.mgz");
            let cmd = ["make_upright", norm, &template, lta];
            self.step(cmd.map(str::to_owned).to_vec())?;
            let mut cmd = words("mri_convert -rt cubic -at");
            cmd.extend([lta.clone(), volume.clone(), format!("{dir}/mri/orig.mgz")]);
            self.step(cmd)?;
        } else if self.o.affine {
            let (rigid, affine) = (self.transforms("_norm"), self.transforms("_affine"));
            self.robust(
                norms.clone(),
                [
                    list("--lta", rigid.clone()),
                    to("norm1_template.mgz"),
                    median.clone(),
                    sat.clone(),
                ]
                .concat(),
            )?;
            // from there the whole heads, affinely, then the brains again
            self.robust(
                self.of_points("T1.mgz"),
                [
                    list("--lta", affine.clone()),
                    median.clone(),
                    to("head_template.mgz"),
                    sat.clone(),
                    list("--ixforms", rigid),
                    words("--affine"),
                ]
                .concat(),
            )?;
            self.robust(
                norms,
                [
                    list("--lta", ltas.clone()),
                    median.clone(),
                    to("norm_template.mgz"),
                    sat,
                    list("--ixforms", affine),
                ]
                .concat(),
            )?;
        } else {
            self.robust(
                norms,
                [
                    list("--lta", ltas.clone()),
                    to("norm_template.mgz"),
                    median.clone(),
                    sat,
                ]
                .concat(),
            )?;
        }
        if points.len() > 1 {
            self.robust(
                volumes,
                [
                    median,
                    list("--ixforms", ltas),
                    words("--noit"),
                    to("orig.mgz"),
                ]
                .concat(),
            )?;
        }
        cd(self.sh, &format!("{dir}/mri/transforms"))?;
        folder(self.sh, &[&self.lf]);
        for p in &points {
            let mut cmd = words("mri_concatenate_lta -invert1");
            cmd.push(format!("{p}_to_{}.lta", self.id));
            cmd.push("identity.nofile".to_owned());
            cmd.push(format!("{}_to_{p}.lta", self.id));
            self.step(cmd)?;
        }
        super::touch(self.sh, &format!("{dir}/touch/base.touch"));
        Ok(())
    }

    /// The time points' images differ in their grid.
    fn warn(&mut self) {
        let stars = "*".repeat(79);
        for line in [
            format!("\n{stars}\n"),
            "WARNING: Image parameters differ across time, maybe due to aquisition changes?\n"
                .to_owned(),
            "         Consistent changes in, e.g., resolution can potentially bias a \n".to_owned(),
            "         longitudinal study! You can check image parameters by running mri_info\n"
                .to_owned(),
            "         on each input image. Will continue in 10 seconds ...\n".to_owned(),
            format!("{stars}\n\n"),
        ] {
            super::tee(self.sh, &[&self.lf, &self.own], line.as_bytes());
        }
        if !crate::runner::stand_in() {
            std::thread::sleep(std::time::Duration::from_secs(10));
        }
    }

    /// The union of the time points' brain masks in the base's space.
    fn brain_mask(&mut self) -> Flow {
        self.sh.tee_say(&self.own, "Preparing for skull stripping");
        let (masks, ltas) = (self.of_points("brainmask.mgz"), self.transforms(""));
        let to = format!("{}/mri/brainmask_template.mgz", self.dir);
        if let ([mask], [lta]) = (&masks[..], &ltas[..]) {
            let cmd = ["mri_convert", "-at", lta, "-rt", "nearest", mask, &to];
            return self.step(cmd.map(str::to_owned).to_vec());
        }
        let mut rest = words("--average 0 --ixforms");
        rest.extend(ltas);
        rest.extend(words("--noit --finalnearest --template"));
        rest.push(to);
        self.robust(masks, rest)
    }
}
