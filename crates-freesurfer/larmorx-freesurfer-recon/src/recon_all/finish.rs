// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's end (`scripts/recon-all` 5897-6028): the run's times, the notification file, the done
//! file, the mail, the usage record; and its error exit.

use std::io::Write;
use std::process::{Command, Stdio};

use larmorx_freesurfer_core::ctime;
use larmorx_freesurfer_volumes::script::{Flow, run_time_hours};

use super::Recon;
use crate::common::{raw, words_of, write_file};

impl Recon<'_, '_> {
    /// `echo text | mail -s subject user`.
    fn mail(&mut self, subject: &str, text: &str) {
        for user in self.v.words("mailuser").to_vec() {
            let sent = Command::new("mail")
                .args(["-s", subject, &user])
                .stdin(Stdio::piped())
                .spawn();
            match sent {
                Ok(mut c) => {
                    if let Some(i) = c.stdin.as_mut() {
                        let _ = writeln!(i, "{text}");
                    }
                    drop(c.stdin.take());
                    let _ = c.wait();
                }
                Err(_) => {
                    let _ = writeln!(self.sh.err, "mail: Command not found.");
                }
            }
        }
    }

    /// The end of a run without an error.
    pub(super) fn end(&mut self) -> Flow {
        let subject = self.v.text("subjid");
        self.log("LF", "");
        let end = self.sh.date();
        self.v.one("EndTime", end.as_str());
        let hours = run_time_hours(ctime::now() - self.started);
        let hours = hours.trim().to_owned();
        self.v.one("tRunHours", hours.as_str());
        let start = self.v.text("StartTime");
        self.log("LF", &format!("Started at {start} "));
        self.log("LF", &format!("Ended   at {end}"));
        self.log("LF", &format!("#@#%# recon-all-run-time-hours {hours}"));
        if !self.v.words("NotifyFile").is_empty() {
            let f = self.v.text("NotifyFile");
            self.log("LF", &format!("INFO: touching notification file {f}"));
            self.touch(&f);
        }
        self.stopped_running();
        let f = self.v.text("DoneFile");
        let (host, machine, os) = super::system::names(self.sh);
        let t = format!(
            "------------------------------\nSUBJECT {subject}\nSTART_TIME {start}\nEND_TIME \
             {end}\nRUNTIME_HOURS {hours}\nUSER {}\nHOST {host}\nPROCESSOR {machine}\nOS {os}\n\
             UNAME {}\nVERSION {}\nCMDPATH {}\nCMDARGS {}\n",
            super::system::user(self.sh),
            self.sh.uname_a(),
            self.sh.var("FS_RECON_VERSION").unwrap_or_default(),
            self.own_name(),
            self.input.join(" ")
        );
        write_file(self.sh, &f, &t)?;
        let line = format!(
            "recon-all -s {subject} finished without error at {}",
            self.sh.date()
        );
        self.log("LF SF", &line);
        let title = format!("{subject} DONE {}", self.sh.date());
        self.mail(&title, &line);
        raw(self.sh, "done\n");
        self.usage_record();
        Ok(())
    }

    /// `$0`: where FreeSurfer has the script.
    pub(super) fn own_name(&self) -> String {
        let home = self.sh.var("FREESURFER_HOME").unwrap_or_default();
        format!("{home}/bin/recon-all")
    }

    fn stopped_running(&mut self) {
        if self.v.on("DoIsRunning") && self.v.has("IsRunningFile") {
            let f = self.v.text("IsRunningFile");
            if !f.is_empty() {
                self.sh.rm_f(&f);
            }
        }
    }

    /// `RECONALL_USAGE_FILE`: a site's list of every run.
    fn usage_record(&mut self) {
        let Some(f) = self.sh.var("RECONALL_USAGE_FILE") else {
            return;
        };
        if !self.v.on("RunIt") || !self.sh.exists(&f) {
            return;
        }
        let home = self.sh.var("FREESURFER_HOME").unwrap_or_default();
        let stamp = words_of(self.sh, &format!("{home}/build-stamp.txt")).join(" ");
        let line = format!("{} {stamp}\n", self.sh.date());
        let done = std::fs::OpenOptions::new()
            .append(true)
            .open(self.sh.path(&f));
        if let Ok(mut o) = done {
            let _ = o.write_all(line.as_bytes());
        }
    }

    /// The script's error exit: its lines, the mail, the error file, `1` in the done file; status 1.
    pub(super) fn error_exit<T>(&mut self) -> Flow<T> {
        let subject = self.v.text("subjid");
        let uname = self.sh.uname_a();
        self.log("LF SF", &uname);
        self.log("LF SF", "");
        let line = format!(
            "recon-all -s {subject} exited with ERRORS at {}",
            self.sh.date()
        );
        self.log("LF SF", &line);
        self.log("LF SF", "");
        let lf = self.v.text("LF");
        self.sh
            .say(&format!("For more details, see the log file {lf}"));
        self.log(
            "LF",
            "To report a problem, see http://surfer.nmr.mgh.harvard.edu/fswiki/BugReporting",
        );
        raw(self.sh, "\n");
        self.stopped_running();
        if !self.v.words("mailuser").is_empty() {
            let date = self.sh.date();
            let text = format!("recon-all -s {subject} finished with errors at {date}");
            self.mail(&format!("{subject} ERROR {date}"), &text);
        }
        let f = self.v.text("ErrorFile");
        if f != "/dev/null" {
            let mut t = format!(
                "------------------------------\nSUBJECT {subject}\nDATE {}\n",
                self.sh.date()
            );
            t.push_str(&self.who(false));
            t.push_str(&format!(
                "{}\nPWD {}\nCMD {}\n",
                self.own_name(),
                self.sh.pwd(),
                self.v.text("cmd")
            ));
            write_file(self.sh, &f, &t)?;
        }
        if !self.v.words("DoneFile").is_empty() {
            let f = self.v.text("DoneFile");
            write_file(self.sh, &f, "1\n")?;
        }
        Err(1)
    }
}
