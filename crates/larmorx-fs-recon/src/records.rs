// SPDX-License-Identifier: Apache-2.0
//! The records in `scripts/` (`specs/recon-all.md` §4) and the two ends of a run: without an error, and the error exit (§6).

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop, system as machine};

use crate::options::Options;
use crate::stage::{Stage, To, appended};
use crate::system::{date, file, hours, limits, memory, uname, why};
use crate::words::text;

/// The version that recon-all gives itself, with the build's.
pub(crate) const VERSION: &str = "8.2.0";
/// The build that larmorx follows, where FreeSurfer's folder does not say it.
pub(crate) const BUILD: &str = "freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45";
const HELP: &str = "To report a problem, see http://surfer.nmr.mgh.harvard.edu/fswiki/BugReporting";

/// The build's stamp.
pub(crate) fn build(home: &[u8]) -> Vec<u8> {
    let text = std::fs::read(path_of(&text![home, b"/build-stamp.txt"])).unwrap_or_default();
    let line = text.split(|&c| c == b'\n').next().unwrap_or_default();
    if line.is_empty() {
        BUILD.as_bytes().to_vec()
    } else {
        line.to_vec()
    }
}

/// `8.2.0 (<build>)`.
pub(crate) fn version(home: &[u8]) -> Vec<u8> {
    text![VERSION, b" (", build(home), b")"]
}

/// The error exit before the run's texts are there: its lines on standard output alone; its two files in `subjects`, once the flags are read.
pub(crate) fn early_exit(p: &mut Process, subject: Option<&[u8]>, subjects: Option<&[u8]>) -> Stop {
    let now = p.now();
    let now = date(p, now);
    let subject = subject.unwrap_or_default();
    p.put_out(&text![
        uname(),
        b"\n\nrecon-all -s ",
        subject,
        b" exited with ERRORS at ",
        now,
        b"\n\nFor more details, see the log file \n",
        HELP,
        b"\n\n"
    ]);
    if let Some(folder) = subjects.filter(|_| !subject.is_empty()) {
        let scripts = text![folder, b"/", subject, b"/scripts/"];
        let home = p.env.get("FREESURFER_HOME").unwrap_or_default().to_vec();
        let record = error_record(subject, &now, &home, &crate::system::real(b"."), b"");
        let error = text![scripts, b"recon-all.error"];
        if std::fs::write(path_of(&error), record).is_ok() {
            let _ = std::fs::write(path_of(&text![scripts, b"recon-all.done"]), b"1\n");
        } else if p.mode().reproduce() {
            p.put_err(&text![error, b": No such file or directory.\n"]);
        }
    }
    Stop::Exit(1)
}

/// `scripts/recon-all.error`.
fn error_record(subject: &[u8], now: &[u8], home: &[u8], folder: &[u8], last: &[u8]) -> Vec<u8> {
    let machine = who();
    text![
        b"------------------------------\nSUBJECT ",
        subject,
        b"\nDATE ",
        now,
        b"\nUSER ",
        machine[0],
        b"\nHOST ",
        machine[1],
        b"\nPROCESSOR ",
        machine[2],
        b"\nOS ",
        machine[3],
        b"\n",
        uname(),
        b"\n",
        version(home),
        b"\n",
        home,
        b"/bin/recon-all\nPWD ",
        folder,
        b"\nCMD ",
        last,
        b"\n"
    ]
}

/// The error exit (§6).
pub(crate) fn error_exit(s: &mut Stage) {
    let every = To::BOTH.and(To::STATUS);
    let now = s.now();
    s.say(every, uname());
    s.say(every, "");
    s.say(
        every,
        text![b"recon-all -s ", s.subject, b" exited with ERRORS at ", now],
    );
    s.say(every, "");
    let log = text![b"For more details, see the log file ", s.texts.log_name];
    s.say(To::OUT, log);
    s.say(To::BOTH, HELP);
    s.say(To::OUT, "");
    let record = error_record(&s.subject, &now, &s.home, &s.folder, &s.last);
    let _ = std::fs::write(path_of(&s.at("scripts/recon-all.error")), record);
    let done = s.done_name();
    let _ = std::fs::write(path_of(&done), b"1\n");
    s.not_running();
}

/// The user, the host, the processor and the system.
fn who() -> [Vec<u8>; 4] {
    [
        machine::effective_user().unwrap_or_default(),
        machine::host_name().unwrap_or_default(),
        machine::machine_type(),
        machine::system_name(),
    ]
}

/// The first lines of a new text, or those that part a further run from the one before.
fn parted(name: &[u8], append: bool) -> bool {
    let place = path_of(name);
    if !place.exists() {
        return false;
    }
    if append {
        return true;
    }
    let _ = std::fs::rename(&place, path_of(&text![name, b".old"]));
    false
}

impl Stage<'_> {
    /// `recon-all.done`, or the file of `-done`.
    pub fn done_name(&self) -> Vec<u8> {
        self.o
            .done
            .clone()
            .map_or_else(|| self.at("scripts/recon-all.done"), |d| self.here(&d))
    }

    /// The names of the three texts, and the texts opened (`recon-all-lh.log` ... for `-autorecon-hemi`).
    pub fn open(&mut self) {
        let side = self.o.own_texts.map(|h| format!("-{h}"));
        let side = side.unwrap_or_default();
        let own = |s: &Stage, given: &Option<Vec<u8>>, name: String| {
            given.clone().unwrap_or_else(|| s.at(&name))
        };
        self.texts.log_name = own(
            self,
            &self.o.log.clone(),
            format!("scripts/recon-all{side}.log"),
        );
        self.texts.status_name = own(
            self,
            &self.o.status.clone(),
            format!("scripts/recon-all-status{side}.log"),
        );
        self.texts.commands_name = self.at(&format!("scripts/recon-all{side}.cmd"));
        let append = self.o.append;
        let log = self.here(&self.texts.log_name.clone());
        let again = parted(&log, append);
        self.texts.log = appended(&log).ok();
        if again {
            self.put(To::LOG, b"\n\n\n#New# invocation of recon-all \n\n\n\n");
        }
        self.texts.commands = appended(&self.texts.commands_name.clone()).ok();
    }

    /// The status, once no other run is found.
    pub fn open_status(&mut self) {
        let append = self.o.append;
        let status = self.here(&self.texts.status_name.clone());
        let again = parted(&status, append);
        self.texts.status = appended(&status).ok();
        if self.mode().reproduce() {
            // (such a text is opened again for every line)
            for (name, file) in [
                (&self.texts.log_name, &mut self.texts.log),
                (&self.texts.status_name, &mut self.texts.status),
            ] {
                if !crate::system::whole(name) {
                    self.p.note(
                        &larmorx_core::defects::FS_1818,
                        "a relative name from every folder",
                    );
                    *file = None;
                }
            }
        }
        if again {
            self.put(To::STATUS, b"\n\n\n#New# invocation of recon-all \n\n\n\n");
        }
        let now = self.now();
        self.put(
            To::STATUS,
            &text![b"status file for recon-all\n", now, b"\n"],
        );
    }

    /// The log's first lines, and the environment's record.
    pub fn begin(&mut self, args: &[Vec<u8>]) {
        let (now, words) = (self.now(), args.join(&b' '));
        let [name, release] = [text![uname(), b"\n"], file("/etc/os-release")]
            .map(|t| if self.texts.told { t.repeat(2) } else { t });
        let system = text![name, release];
        let head = text![
            b"\n",
            now,
            b"\ncd ",
            if self.texts.told {
                crate::system::real(b".")
            } else {
                self.own.clone()
            },
            b"\nsetenv SUBJECTS_DIR ",
            self.subjects,
            b"\n",
            self.home,
            b"/bin/recon-all ",
            words,
            b"\n\nsubjid ",
            self.subject,
            b"\nsetenv SUBJECTS_DIR ",
            self.subjects,
            b"\nFREESURFER_HOME ",
            self.home,
            b"\nActual FREESURFER_HOME ",
            self.home,
            b"\nbuild-stamp.txt: ",
            build(&self.home),
            b"\n",
            system,
            limits(),
            memory(),
            b"\n########################################\nprogram versions used\n",
            version(&self.home),
            b"\n"
        ];
        self.put(To::LOG, &head);
        self.versions();
        if self.texts.told {
            return;
        }
        let env = self.at("scripts/recon-all.env");
        if path_of(&env).exists() {
            let _ = std::fs::rename(path_of(&env), path_of(&text![env, b".bak"]));
        }
        let mut record = text![
            now,
            b"\nFREESURFER_HOME ",
            self.home,
            b"\nActual FREESURFER_HOME ",
            self.home,
            b"\n",
            self.own,
            b"\nsetenv SUBJECTS_DIR ",
            self.subjects,
            b"\n",
            words,
            b"\n",
            uname(),
            b"\n\n",
            file("/etc/os-release"),
            b"\n",
            limits()
        ];
        for (name, value) in self.env.iter() {
            record.extend(text![name, b"=", value, b"\n"]);
        }
        let _ = std::fs::write(path_of(&env), record);
    }

    /// What stands in the place of FreeSurfer's lines about its programs (their builds): larmorx's version and which programs are its own here.
    pub fn own_programs(&self) -> Vec<u8> {
        let own: Vec<&str> = crate::files::names()
            .filter(|n| self.programs.has(n))
            .collect();
        text![
            "larmorx ",
            env!("CARGO_PKG_VERSION"),
            ": recon-all and the programs of its steps are larmorx's clean rooms of FreeSurfer 8.2.0's; none of FreeSurfer's runs\nlarmorx's own: ",
            own.join(" "),
            "\n"
        ]
    }

    /// The versions of the programs, and the atlases that the call uses.
    fn versions(&mut self) {
        let name = |whole: Vec<u8>| crate::system::last_part(&whole).to_vec();
        let folder =
            |whole: Vec<u8>| whole[..whole.iter().rposition(|&c| c == b'/').unwrap_or(0)].to_vec();
        let (gca, skull, gcs) = (self.gca(), self.gca_skull(), self.gcs("lh"));
        let rule = "#".repeat(39);
        let gcs_name = name(gcs.clone())
            .get(3..)
            .map(<[u8]>::to_vec)
            .unwrap_or_default();
        self.put(To::LOG, &self.own_programs());
        let text = text![
            rule,
            b"\nGCADIR ",
            folder(gca.clone()),
            b"\nGCA ",
            name(gca),
            b"\nGCASkull ",
            name(skull),
            b"\nAvgCurvTif ",
            crate::surfaces::FOLDS,
            b"\nGCSDIR ",
            folder(gcs),
            b"\nGCS ",
            gcs_name,
            b"\n",
            rule,
            b"\n"
        ];
        self.put(To::LOG, &text);
    }

    /// The end of a run without an error.
    pub fn end(&mut self, args: &[Vec<u8>]) {
        let (begun, over) = (self.begun, self.p.now());
        let (first, last) = (date(self.p, begun), date(self.p, over));
        let long = hours(over - begun);
        self.say(To::BOTH, "");
        self.say(To::BOTH, text![b"Started at ", first, b" "]);
        self.say(To::BOTH, text![b"Ended   at ", last]);
        self.say(To::BOTH, format!("#@#%# recon-all-run-time-hours {long}"));
        let machine = who();
        let record = text![
            b"------------------------------\nSUBJECT ",
            self.subject,
            b"\nSTART_TIME ",
            first,
            b"\nEND_TIME ",
            last,
            b"\nRUNTIME_HOURS ",
            long,
            b"\nUSER ",
            machine[0],
            b"\nHOST ",
            machine[1],
            b"\nPROCESSOR ",
            machine[2],
            b"\nOS ",
            machine[3],
            b"\nUNAME ",
            uname(),
            b"\nVERSION ",
            version(&self.home),
            b"\nCMDPATH ",
            self.home,
            b"/bin/recon-all\nCMDARGS ",
            args.join(&b' '),
            b"\n"
        ];
        let done = self.done_name();
        if let Err(e) = std::fs::write(path_of(&done), record) {
            self.p.put_err(&text![done, b": ", why(&e), b".\n"]);
        }
        if let Some(name) = self.o.notify.clone() {
            self.say(To::BOTH, text![b"INFO: touching notification file ", name]);
            let _ = appended(&self.here(&name));
        }
        self.say(
            To::BOTH.and(To::STATUS),
            text![
                b"recon-all -s ",
                self.subject,
                b" finished without error at ",
                last
            ],
        );
        self.say(To::OUT, "done");
        if self.p.env.is_set("SET_FS_CMD_TIMING") {
            for (name, from) in [
                ("proc.status", "/proc/self/status"),
                ("cpuinfo", "/proc/cpuinfo"),
            ] {
                let _ = std::fs::write(path_of(&self.at(&format!("scripts/{name}"))), file(from));
            }
        }
        self.not_running();
    }

    /// The marks of a run that is on, which others look for.
    fn mark(&self) -> Vec<u8> {
        let sides = self.o.sides.join("+");
        self.at(&format!("scripts/IsRunning.{sides}"))
    }

    pub fn not_running(&mut self) {
        if self.o.is_running {
            let _ = std::fs::remove_file(path_of(&self.mark()));
        }
    }

    /// Marks that the run is on; the end where another run works on the same hemispheres.
    pub fn running(&mut self) -> Result<(), Stop> {
        if !self.o.is_running {
            return Ok(());
        }
        let sides: &[&str] = match self.o.one_side() {
            None => &["lh+rh", "lh", "rh"],
            Some("lh") => &["lh+rh", "lh"],
            Some(_) => &["lh+rh", "rh"],
        };
        let found = sides
            .iter()
            .map(|s| self.at(&format!("scripts/IsRunning.{s}")))
            .find(|n| path_of(n).exists());
        if let Some(name) = found {
            self.p
                .put_out(&crate::texts::is_running(&self.subject, &name));
            return Err(Stop::Exit(1));
        }
        let now = self.now();
        let machine = who();
        let text = text![
            b"------------------------------\nSUBJECT ",
            self.subject,
            b"\nHEMI    ",
            self.o.sides.join(" "),
            b"\nDATE ",
            now,
            b"\nUSER ",
            machine[0],
            b"\nHOST ",
            machine[1],
            b"\nPROCESSID ",
            std::process::id().to_string(),
            b" \nPROCESSOR ",
            machine[2],
            b"\nOS ",
            machine[3],
            b"\n",
            uname(),
            b"\n",
            version(&self.home),
            b"\n"
        ];
        let _ = std::fs::write(path_of(&self.mark()), text);
        Ok(())
    }
}

/// The threads of a call: its own flag, `-parallel`'s four, the environment's, one.
pub(crate) fn threads(o: &Options, env: Option<&[u8]>) -> Vec<u8> {
    let given = o
        .threads
        .clone()
        .or_else(|| o.parallel.then(|| b"4".to_vec()));
    given
        .or_else(|| env.map(<[u8]>::to_vec))
        .unwrap_or_else(|| b"1".to_vec())
}
