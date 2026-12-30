// SPDX-License-Identifier: Apache-2.0
//! Runs one of the crate's programs as `larmorx freesurfer <program> ...` does, without the rest of larmorx: the comparison tools'
//! candidate while a program is being written (`LARMORX_UPSTREAM_DEFECTS`, `OMP_NUM_THREADS` as there).
//!
//! With `STAND_IN_FOLDER` (the open probe's variable, `validation/investigations/freesurfer-small-scripts-probe/`) a script's steps are the
//! stand-ins in that folder's `bin`, started as the programs that they stand for: FreeSurfer's script and this one are then compared by the
//! commands that they give.
//!
//! With `AS_A_STEP` the program (any that a script can start) runs as a step does, its two streams together on standard output in the order that
//! a script's log has them (`validation/investigations/freesurfer-cleanroom-scripts/order.py`).

use std::io::Read;
use std::process::{Command, Stdio};

use larmorx_core::defects::{ENV, UpstreamDefects};
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::{Here, as_path, path_of};
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_scripts::Body;

/// The stand-in of a program, where there is one.
fn stand_in(name: &[u8]) -> Option<Body> {
    path_of(&place(name)?).is_file().then_some(started as Body)
}

fn place(name: &[u8]) -> Option<Vec<u8>> {
    let folder = os_bytes(&std::env::var_os("STAND_IN_FOLDER")?);
    Some([&folder[..], b"/bin/", name].concat())
}

/// Starts it in the folder that the script is in, both its streams given on; as one stream with `STAND_IN_ONE_PIPE`, where their order counts.
fn started(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let program = place(&argv[0]).unwrap_or_default();
    let mut command = Command::new(path_of(&program));
    command
        .args(argv[1..].iter().map(|a| as_path(a)))
        .stdin(Stdio::null());
    if let Some(folder) = Here::now().folder() {
        command.current_dir(folder);
    }
    // (a program may say its own name)
    #[cfg(unix)]
    std::os::unix::process::CommandExt::arg0(&mut command, as_path(&argv[0]));
    if std::env::var_os("STAND_IN_ONE_PIPE").is_some() {
        return Ok(together(p, command).unwrap_or(127));
    }
    let Ok(ended) = command.output() else {
        return Ok(127);
    };
    p.put_out(&ended.stdout);
    p.flush();
    p.put_err(&ended.stderr);
    Ok(ended.status.code().unwrap_or(1))
}

fn together(p: &mut Process, mut command: Command) -> std::io::Result<i32> {
    let (mut said, pipe) = std::io::pipe()?;
    command.stdout(pipe.try_clone()?).stderr(pipe);
    let mut program = command.spawn()?;
    drop(command);
    let mut text = Vec::new();
    said.read_to_end(&mut text)?;
    p.put_out(&text);
    p.flush();
    Ok(program.wait()?.code().unwrap_or(1))
}

fn main() {
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| os_bytes(&a)).collect();
    let env = Environment::from_process();
    let mode = UpstreamDefects::from_value(std::env::var_os(ENV).as_deref()).unwrap_or_default();
    let name = args
        .first()
        .map(|n| String::from_utf8_lossy(n).into_owned());
    let out = Box::new(std::io::BufWriter::new(std::io::stdout()));
    let err = Box::new(std::io::stderr());
    let rest = args.get(1..).unwrap_or_default();
    if std::env::var_os("STAND_IN_FOLDER").is_some() {
        larmorx_fs_scripts::stand_in(stand_in);
    }
    if std::env::var_os("AS_A_STEP").is_some() {
        let status = larmorx_fs_scripts::as_step(&args, &env, mode, &mut std::io::stdout());
        std::process::exit(status.unwrap_or(2));
    }
    let status = larmorx_fs_scripts::run(&name.unwrap_or_default(), rest, env, mode, out, err);
    std::process::exit(status.unwrap_or(2));
}
