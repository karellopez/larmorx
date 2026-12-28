// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's reading of its arguments (`scripts/recon-all` 402-471, 6033-8198): the settings
//! (`defaults.rs`), the options FreeSurfer 8's own stream adds (`-v8`, the default;
//! `etc/global-expert-options.v8.txt`) and those of `$SUBJECTS_DIR/global-expert-options.txt`, the
//! parameters `rca-config` takes, then every other argument through the table of flags (`flags.rs`).

use larmorx_core::defects::{FS_1812, FS_1813, FS_1814};
use larmorx_freesurfer_volumes::script::Flow;

use super::defaults::SETTINGS;
use super::flags::FLAGS;
use super::{CONFIG, Recon, V8_OPTIONS};
use crate::common::raw;
use crate::{rca_config, rca_config2csh, yaml};

/// A flag: its names, how many arguments it asks for, what it does.
pub struct Flag {
    pub names: &'static [&'static str],
    pub needs: usize,
    pub does: &'static [Step],
}

/// One thing a flag does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Switches on (1).
    On(&'static [&'static str]),
    /// Switches off (0).
    Off(&'static [&'static str]),
    /// A setting's words.
    Set(&'static str, &'static [&'static str]),
    /// The next argument as the setting, after a word of its own when there is one.
    Take(&'static str, &'static str),
    /// The next three arguments.
    Take3(&'static str),
    /// A variable of the environment.
    Env(&'static str, &'static str),
    /// The next argument as a variable of the environment.
    TakeEnv(&'static str),
    /// A variable taken from the environment.
    Unset(&'static str),
    /// A line on standard output.
    Say(&'static str),
    /// A function of its own (`special.rs`).
    Call(Special),
}

/// The flags with a function of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    Allowcoredump,
    AutoreconHemi,
    Base,
    BaseAffine,
    BaseTp,
    Conf2hires,
    Csurfdir,
    Done,
    Emregmask,
    Expert,
    Flair,
    GcatrainIter,
    Grp,
    Hemi,
    HippoSubfields,
    I,
    License,
    Long,
    LongSamseg,
    Make,
    Measure,
    Openmp,
    Parallel,
    Patch,
    Subject,
    T2,
    Termscript,
    Twm,
    Umask,
    Watershed,
    Xmask,
}

impl Recon<'_, '_> {
    /// The settings before the arguments.
    pub(super) fn defaults(&mut self) -> Flow {
        let home = self.sh.var_or_stop("FREESURFER_HOME")?;
        let v8 = self.sh.var("FS_V8_XOPTS").unwrap_or_else(|| "1".to_owned());
        self.sh.env.set("FS_V8_XOPTS", v8.as_str());
        for (name, words) in SETTINGS {
            let words = words
                .iter()
                .map(|w| w.replace("$FREESURFER_HOME", &home))
                .collect();
            self.v.put(name, words);
        }
        self.v.one("UseV8", v8);
        self.v.put("inputargs", self.input.clone());
        self.v.put("argv0", self.input.clone());
        self.sh.env.set("FS_LOAD_DWI", "0");
        if self.sh.var("FS_GII").is_none() {
            self.sh.env.set("FS_GII", "");
        }
        let threads = self.sh.var("FS_OMP_NUM_THREADS");
        let threads = threads.unwrap_or_else(|| "1".to_owned());
        self.sh.env.set("OMP_NUM_THREADS", threads);
        self.sh.env.set("ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS", "1");
        self.sh.env.set("LANG", "C");
        Ok(())
    }

    /// The options a file gives recon-all itself (`fsr-getxopts recon-all <file>`); the text of the
    /// file when it is not there but is known (`known`).
    fn own_options(&mut self, file: &str, known: Option<&str>) -> Vec<String> {
        let text = match std::fs::read_to_string(self.sh.path(file)) {
            Ok(t) => t,
            Err(_) => known.unwrap_or_default().to_owned(),
        };
        super::getxopts::options(&text, "recon-all")
    }

    /// The options that go before the command line's: FreeSurfer 8's stream's and those of the
    /// subjects folder (`$SUBJECTS_DIR/global-expert-options.txt`).
    fn added_options(&mut self) -> Flow<Vec<String>> {
        for a in self.input.clone() {
            match a.as_str() {
                "-v8" | "--v8" => self.v8(true),
                "-no-v8" | "--no-v8" => self.v8(false),
                _ => {}
            }
        }
        self.v.clear("V8XoptsFile");
        self.v.clear("rcav8xopts");
        self.v.clear("xopts");
        let mut added = Vec::new();
        if self.v.on("UseV8") {
            // the folder's name FreeSurfer's own set-up gives it, `FREESURFER`
            let home = match self.sh.var("FREESURFER") {
                Some(h) => h,
                None => {
                    let detail = "recon-all: FREESURFER is not set";
                    if self.sh.reproduce() {
                        self.sh
                            .notice(&FS_1814, format!("{detail}: ends as in FreeSurfer"));
                        return self.sh.stop("FREESURFER: Undefined variable.");
                    }
                    self.sh.notice(
                        &FS_1814,
                        format!("{detail}: FREESURFER_HOME is used (FreeSurfer stops)"),
                    );
                    self.sh.var_or_stop("FREESURFER_HOME")?
                }
            };
            let file = format!("{home}/etc/global-expert-options.v8.txt");
            let words = self.own_options(&file, Some(V8_OPTIONS));
            self.v.one("V8XoptsFile", file);
            self.v.put("rcav8xopts", words.clone());
            added.extend(words);
        }
        let dir = self.options_folder()?;
        if let Some(dir) = dir {
            let file = format!("{dir}/global-expert-options.txt");
            if self.sh.exists(&file) {
                let words = self.own_options(&file, None);
                self.v.put("xopts", words.clone());
                added.extend(words);
            }
        }
        Ok(added)
    }

    /// The subjects folder whose options file counts: `SUBJECTS_DIR`'s as the script starts (its
    /// `-sd` is read later); by default `-sd`'s when it is given.
    fn options_folder(&mut self) -> Flow<Option<String>> {
        let env = self.sh.var("SUBJECTS_DIR");
        let given = self
            .input
            .iter()
            .rposition(|a| a == "-sd")
            .and_then(|k| self.input.get(k + 1).cloned());
        if env.is_none() {
            let detail = "recon-all: SUBJECTS_DIR is not set";
            if self.sh.reproduce() {
                self.sh
                    .notice(&FS_1812, format!("{detail}: ends as in FreeSurfer"));
                return self.sh.stop("SUBJECTS_DIR: Undefined variable.");
            }
            self.sh.notice(
                &FS_1812,
                format!("{detail}: recon-all goes on with -sd's folder (FreeSurfer stops)"),
            );
            return Ok(given);
        }
        let holds = |sh: &larmorx_freesurfer_volumes::script::Sh, d: &Option<String>| {
            d.as_ref()
                .is_some_and(|d| sh.exists(&format!("{d}/global-expert-options.txt")))
        };
        if given.is_some() && given != env && (holds(self.sh, &given) || holds(self.sh, &env)) {
            let how = if self.sh.reproduce() {
                "SUBJECTS_DIR's, as in FreeSurfer"
            } else {
                "-sd's (FreeSurfer takes SUBJECTS_DIR's)"
            };
            self.sh.notice(
                &FS_1813,
                format!("recon-all: the recon-all line of global-expert-options.txt is {how}"),
            );
            if !self.sh.reproduce() {
                return Ok(given);
            }
        }
        Ok(env)
    }

    pub(super) fn v8(&mut self, on: bool) {
        self.v.switch("UseV8", on);
        self.sh.env.set("FS_V8_XOPTS", if on { "1" } else { "0" });
    }

    /// `rca-config`'s and `rca-config2csh`'s part: the parameters' settings, the arguments left.
    fn configure(&mut self, args: &[String]) -> Flow<Vec<String>> {
        let home = self.sh.var_or_stop("FREESURFER_HOME")?;
        let file = format!("{home}/etc/recon-config.yaml");
        // (an installation of another version has no such file)
        let known = if self.sh.exists(&file) {
            None
        } else {
            yaml::read(CONFIG).ok()
        };
        let mut config = match known {
            Some(c) => c,
            None => rca_config::read_config(self.sh, &file)?,
        };
        let unknown = match rca_config::apply(self.sh, &mut config, args) {
            Ok(u) => u,
            Err(_) => {
                self.sh
                    .say("ERROR: could not configure recon-all parameters");
                return Err(1);
            }
        };
        let version = self.sh.var("FS_RECON_VERSION");
        let (text, whole) = rca_config::updated_text(&config, version.as_deref());
        if !whole && rca_config::no_descr(self.sh).is_err() {
            self.sh
                .say("ERROR: could not configure recon-all parameters");
            return Err(1);
        }
        self.config_text = text;
        for (name, words) in rca_config2csh::shell_variables(&config) {
            self.v.put(&name, words);
        }
        self.unknown_text = unknown.iter().map(|a| format!("{a}\n")).collect();
        if self.v.on("NoFixACJ") {
            self.v.switch("FixACJ", false);
        }
        // (an empty argument has no line of its own)
        Ok(unknown.into_iter().filter(|a| !a.is_empty()).collect())
    }

    /// Every argument.
    pub(super) fn parse(&mut self) -> Flow {
        let mut args = self.added_options()?;
        if !args.is_empty() {
            let line = format!(
                "Adding options {} {}",
                self.v.text("rcav8xopts"),
                self.v.text("xopts")
            );
            self.sh.say(&line);
        }
        args.extend(self.input.iter().cloned());
        self.args = self.configure(&args)?;
        self.at = 0;
        self.v.put("cmdline", self.args.clone());
        self.v.switch("DoRestart", false);
        while self.at < self.args.len() {
            let flag = self.args[self.at].clone();
            self.at += 1;
            self.v.one("flag", flag.as_str());
            let Some(row) = FLAGS.iter().find(|f| f.names.contains(&flag.as_str())) else {
                self.sh.say(&format!("ERROR: Flag {flag} unrecognized."));
                let line = self.args.clone();
                self.sh.echo(&line);
                return self.error_exit();
            };
            if !matches!(row.does, [Step::Call(_)]) && self.args.len() - self.at < row.needs {
                return self.too_few(row.needs);
            }
            for step in row.does {
                self.setting(*step)?;
            }
        }
        Ok(())
    }

    /// The script's message for a flag without its arguments (`n`: 1, 2 or 3 asked for).
    pub(super) fn too_few<T>(&mut self, n: usize) -> Flow<T> {
        let what = ["one argument", "two argument", "three arguments"][n - 1];
        let line = format!("ERROR: flag {} requires {what}", self.v.text("flag"));
        self.sh.say(&line);
        Err(1)
    }

    /// `$argv[1]; shift`.
    pub(super) fn take(&mut self) -> Flow<String> {
        match self.args.get(self.at) {
            Some(a) => {
                self.at += 1;
                Ok(a.clone())
            }
            None => self.too_few(1),
        }
    }

    fn setting(&mut self, step: Step) -> Flow {
        match step {
            Step::On(names) => {
                if names.contains(&"verbose") || names.contains(&"echo") {
                    crate::common::trace_note(self.sh);
                }
                self.v.switches(names, true);
            }
            Step::Off(names) => self.v.switches(names, false),
            Step::Set(name, words) => {
                let words = words.iter().map(|w| (*w).to_owned()).collect();
                self.v.put(name, words);
            }
            Step::Take(name, before) => {
                let a = self.take()?;
                let words = [before.to_owned(), a];
                let words = words.into_iter().skip(usize::from(before.is_empty()));
                self.v.put(name, words.collect());
            }
            Step::Take3(name) => {
                let three = [self.take()?, self.take()?, self.take()?];
                self.v.put(name, three.to_vec());
            }
            Step::Env(name, value) => self.sh.env.set(name, value),
            Step::TakeEnv(name) => {
                let a = self.take()?;
                self.sh.env.set(name, a);
            }
            Step::Unset(name) => self.sh.env.remove(name),
            Step::Say(line) => raw(self.sh, &format!("{line}\n")),
            Step::Call(what) => self.special(what)?,
        }
        Ok(())
    }
}
