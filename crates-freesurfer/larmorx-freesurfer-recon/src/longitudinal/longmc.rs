// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `longmc -long <time point> <base> [options]` (`scripts/longmc`, 414 lines of tcsh): the images of a time point in
//! the space of its base: `orig.mgz` and `rawavg.mgz` of `<time point>.long.<base>` from the time point's own
//! `mri/orig/001.mgz` (one run: `mri_convert -at`, cubic) or from all its runs (`mri_robust_template`, each run's own
//! transform followed by the time point's to the base). `-conf2hires`: `rawavg.mgz` keeps the time point's voxels, only
//! its header moved (`tkregister2_cmdl`, `mri_vol2vol --no-resample`).
//!
//! Defects: FS-1837 (`-sd`), FS-2081 (the runs in the folder's own order), FS-2084 (runs named `001.MGZ`), FS-1504 (the minutes),
//! FS-2200 (what `rawavg.mgz` of `-conf2hires` is compared with), FS-1274, FS-1277 to FS-1280 (every script's). Kept as it is: with several runs the transforms to the base
//! (`001-to-base.lta`) go into the time point's own `mri/orig`, the same names for every base, made anew by
//! each run (`RCA_LONGMC_FORCE_UPDATE`).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1504, FS_2081, FS_2200};
use larmorx_freesurfer_core::ctime;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh::{basename, split_output};
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh, reason, run_time_hours, run_time_in};

use super::fname2stem::stem;
use super::{base_name, error_exit, run as run_to, say, show, words};
use crate::common::{asks_for, next_arg, raw, run_script, trace_note, truth};

/// The script's name.
pub const NAME: &str = "longmc";
const VERSION: &str = "longmc 8.2.0";
const USAGE: &str = "\nlongmc \n -long CrossTPname Basename\n -conf2hires, -no-conf2hires\n \
                     -sd SUBJECTS_DIR\n -s subjectname : override, must be after -long\n \
                     -no-force-update : or setenv RCA_LONGMC_FORCE_UPDATE 0\n\n";
const HELP: &str = include_str!("longmc.help.txt");
const FORCE: &str = "RCA_LONGMC_FORCE_UPDATE";

/// The arguments.
struct Opts {
    tp: String,
    base: String,
    subject: Option<String>,
    conf2hires: bool,
    force: String,
    lf: Option<String>,
}

/// `longmc`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    sh.home(false)?;
    if sh.var(FORCE).is_none() {
        sh.env.set(FORCE, "1");
    }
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
        sh.say("ERROR: must spec subject with -long");
        return Err(1);
    };
    let given = sh.var("SUBJECTS_DIR");
    for s in [&o.tp, &o.base] {
        let d = format!("{}/{s}", given.clone().unwrap_or_default());
        if !s.is_empty() && !sh.exists(&d) {
            let _ = sh.var_or_stop("SUBJECTS_DIR")?;
            sh.say(&format!("ERROR: cannot find {s}"));
            return Err(1);
        }
    }
    let sd = super::subjects(sh)?;
    let lf = o.lf.clone().map(|f| super::log(sh, &f));
    let runs = runs(sh, &format!("{sd}/{}/mri/orig", o.tp));
    if runs.is_empty() {
        let to: Vec<&Log> = lf.iter().collect();
        for line in [
            format!(
                "ERROR: no CROSS run data found in {sd}/{}/mri/orig. Make sure to",
                o.tp
            ),
            "have a volume called 001.mgz there.".to_owned(),
            "If you have a second run of data call it 002.mgz, etc.".to_owned(),
            "See also: http://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Conversion".to_owned(),
        ] {
            say(sh, &to, &line);
        }
        return Err(1);
    }
    if runs.len() > 1 {
        for r in &runs {
            if stem(r).is_none() {
                super::fname2stem::unread(sh, r)?;
            }
            for end in [".lta", "-iscale.txt"] {
                let f = format!("{}{end}", stem_of(r));
                if !sh.exists(&f) {
                    sh.say(&format!("ERROR: cannot find {f}"));
                    return Err(1);
                }
            }
        }
    }
    let to_base = format!("{sd}/{0}/mri/transforms/{1}_to_{0}.lta", o.base, o.tp);
    if !sh.exists(&to_base) {
        sh.say(&format!("ERROR: cannot find {to_base}"));
        return Err(1);
    }
    let started = (sh.date(), ctime::now());
    let dir = format!("{sd}/{subject}");
    for d in ["mri/orig", "mri/transforms", "scripts"] {
        sh.mkdir_p(&format!("{dir}/{d}"));
    }
    let lf = match lf {
        Some(l) => l,
        None => super::log(sh, &format!("{dir}/scripts/longmc.log")),
    };
    if lf.name != "/dev/null" {
        let name = lf.fixed.clone();
        sh.rm_f(
            name.map_or(lf.name.clone(), |p| p.to_string_lossy().into_owned())
                .as_str(),
        );
    }
    super::head(sh, &lf, "Log file for longmc", VERSION, args)?;
    let force = truth(sh, &o.force)?;
    let mut m = Images {
        sh,
        lf,
        force,
        cross: format!("{sd}/{}/mri", o.tp),
        base: format!("{sd}/{}/mri", o.base),
        dir,
        to_base,
    };
    match &runs[..] {
        [one] if o.conf2hires => m.one_with_its_voxels(one)?,
        [one] => m.one(one)?,
        all => m.several(all)?,
    }
    m.ended(&started)
}

fn parse(sh: &mut Sh, args: &[String]) -> Flow<Opts> {
    let mut o = Opts {
        tp: String::new(),
        base: String::new(),
        subject: None,
        conf2hires: false,
        force: sh.var(FORCE).unwrap_or_default(),
        lf: None,
    };
    let mut k = 0;
    while let Some(flag) = args.get(k).cloned() {
        k += 1;
        let mut next = |sh: &mut Sh| next_arg(sh, args, &mut k, &flag);
        match flag.as_str() {
            "-long" | "-longitudinal" => {
                let (a, b) = (next(sh)?, next(sh)?);
                (o.tp, o.base) = (base_name(sh, &a), base_name(sh, &b));
                o.subject = Some(format!("{}.long.{}", o.tp, o.base));
            }
            "-s" | "--s" => o.subject = Some(next(sh)?),
            "-sd" | "--sd" => {
                let d = next(sh)?;
                super::subjects_dir(sh, &d)?;
            }
            "--conf2hires" | "-conf2hires" => o.conf2hires = true,
            "--no-conf2hires" | "-no-conf2hires" => o.conf2hires = false,
            "--force-update" | "-force-update" => o.force = "1".to_owned(),
            "--no-force-update" | "-no-force-update" => o.force = "0".to_owned(),
            "--log" => o.lf = Some(next(sh)?),
            "--nolog" | "--no-log" => o.lf = Some("/dev/null".to_owned()),
            // (a folder the script never uses)
            "--tmp" | "--tmpdir" => {
                next(sh)?;
            }
            "--nocleanup" | "--cleanup" => {}
            "-debug" | "--debug" => trace_note(sh),
            _ => return super::unrecognized(sh, &flag, args),
        }
    }
    Ok(o)
}

/// A run's name without its extension (the runs' names end with `.mgz`, in any case of its letters).
fn stem_of(run: &str) -> String {
    stem(run).unwrap_or_else(|| run[..run.len() - 4].to_owned())
}

/// `find folder -iname "[0-9][0-9][0-9].mgz" -print`: by default in the names' order, with `reproduce` as the
/// folder gives them.
fn runs(sh: &mut Sh, folder: &str) -> Vec<String> {
    fn below(at: &Path, name: &str, all: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(at) else {
            return;
        };
        for e in entries.flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            let full = format!("{name}/{file}");
            let b = file.as_bytes();
            if b.len() == 7
                && b[..3].iter().all(u8::is_ascii_digit)
                && file[3..].eq_ignore_ascii_case(".mgz")
            {
                all.push(full.clone());
            }
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                below(&e.path(), &full, all);
            }
        }
    }
    let at = sh.path(folder);
    if let Err(e) = std::fs::metadata(&at) {
        let _ = writeln!(sh.err, "find: '{folder}': {}", reason(&e));
        return Vec::new();
    }
    let mut found = Vec::new();
    below(&at, folder, &mut found);
    let mut sorted = found.clone();
    sorted.sort_unstable();
    if sorted == found {
        return found;
    }
    if sh.reproduce() {
        sh.notice(
            &FS_2081,
            "longmc: the runs in the order the folder gives them, as in FreeSurfer",
        );
        return found;
    }
    sh.notice(
        &FS_2081,
        "longmc: the runs in the order of their names (FreeSurfer takes them as the folder gives them)",
    );
    sorted
}

/// A run once its arguments are checked.
struct Images<'s, 'a> {
    sh: &'s mut Sh<'a>,
    lf: Log,
    /// Make everything anew, whatever the files' ages.
    force: bool,
    /// The time point's `mri`, the base's, the subject's folder, the transform of one to the other.
    cross: String,
    base: String,
    dir: String,
    to_base: String,
}

impl Images<'_, '_> {
    /// Whether `target` must be made; else a line says that it need not (`logged`: in the log too).
    fn needed(&mut self, target: &str, sources: &[String], logged: bool) -> bool {
        if self.force || self.sh.update_needed(target, sources).0 != "0" {
            return true;
        }
        let line = format!("Update not needed for {target}");
        let to = [&self.lf];
        say(self.sh, if logged { &to } else { &[] }, &line);
        false
    }

    /// The command into the log, then run; the script's end when it fails.
    fn step(&mut self, cmd: &[String]) -> Flow {
        show(self.sh, &[&self.lf], "\n ", cmd, " \n\n");
        if run_to(self.sh, &[&self.lf], false, cmd) != 0 {
            return error_exit(self.sh);
        }
        Ok(())
    }

    fn mri(&self, name: &str) -> String {
        format!("{}/mri/{name}", self.dir)
    }

    /// `orig.mgz` of a time point with one run.
    fn one_orig(&mut self, run: &str) -> Flow {
        let orig = self.mri("orig.mgz");
        if self.needed(&orig, &[self.to_base.clone(), run.to_owned()], true) {
            let mut cmd = words("mri_convert -at");
            cmd.push(self.to_base.clone());
            cmd.extend(words("-odt uchar -rt cubic"));
            cmd.extend([run.to_owned(), orig]);
            self.step(&cmd)?;
        }
        Ok(())
    }

    fn one(&mut self, run: &str) -> Flow {
        self.one_orig(run)?;
        let average = self.mri("rawavg.mgz");
        if self.needed(&average, &[self.to_base.clone(), run.to_owned()], true) {
            let mut cmd = words("mri_convert -at");
            cmd.push(self.to_base.clone());
            cmd.extend(words("-rt cubic"));
            cmd.extend([run.to_owned(), average]);
            self.step(&cmd)?;
        }
        Ok(())
    }

    /// The same with `rawavg.mgz` in the time point's own voxels.
    fn one_with_its_voxels(&mut self, run: &str) -> Flow {
        self.one_orig(run)?;
        let average = self.mri("rawavg.mgz");
        let to_orig = self.mri("transforms/rawavgcross2conf.lta");
        let mut sources = vec![to_orig.clone(), run.to_owned()];
        let old = |sh: &Sh, sources: &[String]| sh.update_needed(&average, sources).0 != "0";
        let base = std::slice::from_ref(&self.to_base);
        if !self.force && !old(self.sh, &sources) && old(self.sh, base) {
            let reproduce = self.sh.reproduce();
            self.sh.notice(
                &FS_2200,
                if reproduce {
                    "longmc: rawavg.mgz is older than the base's transform and stays, as in FreeSurfer"
                } else {
                    "longmc: rawavg.mgz made again, as the base's transform is newer (FreeSurfer's script leaves it in the old place)"
                },
            );
            if !reproduce {
                sources.push(self.to_base.clone());
            }
        }
        if !self.needed(&average, &sources, true) {
            return Ok(());
        }
        let (_, b) = self.sh.run("fs_temp_file", &words("--suffix .dat"));
        let _ = self.sh.err.flush();
        let register = split_output(&String::from_utf8_lossy(&b)).join(" ");
        let own = format!("{}/rawavg.mgz", self.cross);
        let mut cmd = words("tkregister2_cmdl --noedit --mov");
        cmd.extend([
            own.clone(),
            "--targ".to_owned(),
            format!("{}/orig.mgz", self.cross),
        ]);
        cmd.extend(words("--regheader --reg"));
        cmd.extend([register.clone(), "--ltaout".to_owned(), to_orig.clone()]);
        self.step(&cmd)?;
        self.sh.rm_f(&register);
        let whole = self.mri("transforms/rawavgcross2base.lta");
        let cmd = ["mri_concatenate_lta", &to_orig, &self.to_base, &whole].map(str::to_owned);
        self.step(&cmd)?;
        let mut cmd = words("mri_vol2vol --mov");
        cmd.extend([own, "--targ".to_owned(), format!("{}/orig.mgz", self.base)]);
        cmd.extend(["--reg".to_owned(), whole]);
        cmd.extend(words("--no-resample --o"));
        cmd.push(average);
        self.step(&cmd)
    }

    /// The images of a time point with several runs.
    fn several(&mut self, runs: &[String]) -> Flow {
        let (mut scales, mut ltas) = (Vec::new(), Vec::new());
        for run in runs {
            let stem = stem_of(run);
            let (lta, scale) = (format!("{stem}.lta"), format!("{stem}-iscale.txt"));
            let to = format!("{}/mri", self.dir);
            self.step(&["cp".to_owned(), lta.clone(), scale, to])?;
            scales.push(format!(
                "{}/orig/{}-iscale.txt",
                self.cross,
                basename(&stem)
            ));
            let whole = format!("{stem}-to-base.lta");
            if self.needed(&whole, &[lta.clone(), self.to_base.clone()], true) {
                let cmd = ["mri_concatenate_lta", &lta, &self.to_base, &whole];
                self.step(&cmd.map(str::to_owned))?;
            }
            ltas.push(whole);
        }
        let (orig, average) = (self.mri("orig.mgz"), self.mri("rawavg.mgz"));
        let sources = [runs, &ltas].concat();
        if !self.needed(&orig, &sources, false) {
            return Ok(());
        }
        let mut cmd = words("mri_robust_template --mov");
        cmd.extend(runs.iter().cloned());
        cmd.push("--ixforms".to_owned());
        cmd.extend(ltas);
        cmd.extend(words("--average 1 --noit --template"));
        cmd.extend([average.clone(), "--iscalein".to_owned()]);
        cmd.extend(scales);
        self.step(&cmd)?;
        let mut cmd = words("mri_convert -odt uchar");
        cmd.extend([average, orig]);
        self.step(&cmd)
    }

    /// The last lines: when it ended and how long it took.
    fn ended(&mut self, started: &(String, i64)) -> Flow {
        let seconds = ctime::now() - started.1;
        let reproduce = self.sh.reproduce();
        // FreeSurfer divides the seconds by 50 for the minutes
        let minutes = run_time_in(seconds, if reproduce { 50 } else { 60 });
        if run_time_in(seconds, 50) != run_time_in(seconds, 60) {
            self.sh.notice(
                &FS_1504,
                if reproduce {
                    "longmc: Longmc-Run-Time-Min is the seconds divided by 50, as in FreeSurfer"
                } else {
                    "longmc: Longmc-Run-Time-Min is the seconds divided by 60 (FreeSurfer's by 50)"
                },
            );
        }
        let to = [&self.lf];
        for line in [
            " ".to_owned(),
            format!("Started at {} ", started.0),
            format!("Ended   at {}", self.sh.date()),
            format!("Longmc-Run-Time-Sec {seconds}"),
            format!("Longmc-Run-Time-Min {minutes}"),
            format!("Longmc-Run-Time-Hours {}", run_time_hours(seconds)),
            " ".to_owned(),
            "longmc Done".to_owned(),
        ] {
            say(self.sh, &to, &line);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::run::Environment;

    /// The runs come in their names' order by default, whatever the folder's own is.
    #[test]
    fn the_runs_in_the_order_of_their_names() {
        let dir = tempfile::tempdir().expect("a folder");
        std::fs::create_dir(dir.path().join("more")).expect("a folder");
        for f in [
            "003.mgz",
            "001.mgz",
            "more/004.mgz",
            "002.MGZ",
            "01.mgz",
            "0011.mgz",
            "001.nii",
        ] {
            std::fs::write(dir.path().join(f), "").expect("a file");
        }
        let settings = Settings {
            threads: 1,
            mode: UpstreamDefects::Fix,
            env: Environment::default(),
            dir: Some(dir.path().to_path_buf()),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut sh = Sh::new(NAME, &settings, &mut out, &mut err);
        let folder = dir.path().to_string_lossy().into_owned();
        let found: Vec<String> = runs(&mut sh, &folder)
            .iter()
            .map(|r| r[folder.len() + 1..].to_owned())
            .collect();
        assert_eq!(found, ["001.mgz", "002.MGZ", "003.mgz", "more/004.mgz"]);
        assert_eq!(stem_of("a/002.MGZ"), "a/002");
    }
}
