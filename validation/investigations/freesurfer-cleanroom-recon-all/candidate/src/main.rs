// SPDX-License-Identifier: Apache-2.0
//! larmorx's `recon-all` over the programs of a folder (`LARMORX_RECON_ALL_PROGRAMS`: the stand-ins of `recon.py`).

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::path_of;
use larmorx_fs_recon::{Call, Ended, Programs, Stream, run};

struct Folder(std::path::PathBuf);

impl Programs for Folder {
    fn has(&self, program: &str) -> bool {
        self.0.join(program).exists()
    }

    fn run(&self, call: &Call, text: &mut dyn FnMut(Stream, &[u8])) -> std::io::Result<Ended> {
        let mut command = Command::new(self.0.join(path_of(&call.argv[0])));
        command.args(call.argv[1..].iter().map(|a| path_of(a))).current_dir(path_of(call.folder)).env_clear();
        command.envs(call.env.iter().map(|(k, v)| (path_of(k), path_of(v)))).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn()?;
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
        let out = pass(Stream::Out, Box::new(child.stdout.take().expect("piped")));
        let _ = out.join();
        pass(Stream::Err, Box::new(child.stderr.take().expect("piped")));
        drop(send);
        for (from, t) in texts {
            text(from, &t);
        }
        let status = child.wait()?;
        Ok(Ended { status: status.code().unwrap_or(139), ..Ended::default() })
    }
}

fn main() {
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| os_bytes(&a)).collect();
    let folder = std::env::var_os("LARMORX_RECON_ALL_PROGRAMS").expect("LARMORX_RECON_ALL_PROGRAMS");
    let mode = UpstreamDefects::from_value(std::env::var_os("LARMORX_UPSTREAM_DEFECTS").as_deref()).expect("LARMORX_UPSTREAM_DEFECTS");
    let env = Environment::from_process();
    let status = run(&args, env, mode, &Folder(folder.into()), Box::new(std::io::stdout()), Box::new(std::io::stderr()));
    std::process::exit(status);
}
