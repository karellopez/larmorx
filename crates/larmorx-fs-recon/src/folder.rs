// SPDX-License-Identifier: Apache-2.0
//! The programs of a folder in the place of larmorx's own, for tests of recon-all's own work: small stand-ins that write down how they were called
//! (`larmorx_validation.recon_all`), and then a whole run takes seconds.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{OnceLock, mpsc};

use larmorx_fs_core::Process;
use larmorx_fs_core::files::{Here, as_path, path_of};

use crate::programs::{Call, Ended, Programs, Stream, outside};

/// The variable that names the folder.
pub const PROGRAMS: &str = "LARMORX_RECON_ALL_PROGRAMS";

/// The scripts that recon-all's own steps are written in: larmorx's clean rooms of them, over the same folder.
const SCRIPTS: [&str; 2] = ["rca-base-init", "rca-long-tp-init"];

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// The programs of a folder.
pub struct Folder(PathBuf);

impl Folder {
    /// The folder of a process, once.
    pub fn new(folder: &Path) -> Folder {
        let folder = FOLDER.get_or_init(|| folder.to_path_buf()).clone();
        larmorx_fs_scripts::stand_in(standing);
        Folder(folder)
    }
}

/// A program of the folder as a step of such a script.
fn standing(name: &[u8]) -> Option<larmorx_fs_scripts::Body> {
    let there = FOLDER.get()?.join(as_path(name)).exists();
    there.then_some(|p: &mut Process, argv: &[Vec<u8>]| {
        let program = FOLDER
            .get()
            .map(|f| f.join(as_path(&argv[0])))
            .unwrap_or_default();
        let mut command = Command::new(program);
        command.args(argv[1..].iter().map(|a| as_path(a)));
        command
            .env_clear()
            .envs(p.env.iter().map(|(k, v)| (as_path(k), as_path(v))));
        // (the script's own folder, where it is not the process's)
        if let Some(folder) = Here::now().folder() {
            command.current_dir(folder);
        }
        let Ok(out) = command.stdin(Stdio::null()).output() else {
            return Ok(127);
        };
        p.put_out(&out.stdout);
        p.flush();
        p.put_err(&out.stderr);
        Ok(out.status.code().unwrap_or(139))
    })
}

impl Programs for Folder {
    fn has(&self, program: &str) -> bool {
        self.0.join(program).exists() || SCRIPTS.contains(&program)
    }

    fn run(&self, call: &Call, text: &mut dyn FnMut(Stream, &[u8])) -> io::Result<Ended> {
        if SCRIPTS.iter().any(|s| s.as_bytes() == call.argv[0]) {
            let mut said = Vec::new();
            // (such a step runs alone)
            std::env::set_current_dir(path_of(call.folder))?;
            let status =
                larmorx_fs_scripts::as_step(call.argv, call.env, call.mode, &mut said).unwrap_or(1);
            text(Stream::Out, &said);
            return Ok(Ended {
                status,
                ..Ended::default()
            });
        }
        let program = self.0.join(path_of(&call.argv[0]));
        if !program.exists() {
            return outside(call, text);
        }
        let mut command = Command::new(program);
        command
            .args(call.argv[1..].iter().map(|a| path_of(a)))
            .current_dir(path_of(call.folder));
        command
            .env_clear()
            .envs(call.env.iter().map(|(k, v)| (path_of(k), path_of(v))));
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let missing = || io::Error::other("a program without its pipes");
        let (out, err) = (
            child.stdout.take().ok_or_else(missing)?,
            child.stderr.take().ok_or_else(missing)?,
        );
        let (send, texts) = mpsc::channel();
        let pass = |from: Stream, mut pipe: Box<dyn Read + Send>| {
            let send = send.clone();
            std::thread::spawn(move || {
                let mut buffer = [0; 65536];
                while let Ok(n @ 1..) = pipe.read(&mut buffer) {
                    let _ = send.send((from, buffer[..n].to_vec()));
                }
            })
        };
        // (one stream after the other, so that the order of their lines is always the same)
        let _ = pass(Stream::Out, Box::new(out)).join();
        pass(Stream::Err, Box::new(err));
        drop(send);
        for (from, t) in texts {
            text(from, &t);
        }
        let status = child.wait()?;
        Ok(Ended {
            status: status.code().unwrap_or(139),
            ..Ended::default()
        })
    }
}
