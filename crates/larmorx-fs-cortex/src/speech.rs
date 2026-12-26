// SPDX-License-Identifier: Apache-2.0
//! What a program says: lines, refusals, notices of defects.

use larmorx_core::defects::Defect;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::{Process, Stop};

/// The end of FreeSurfer's program by a crash.
pub(crate) const CRASHED: Stop = Stop::Exit(crate::CRASHED);

/// A line on standard output.
pub(crate) fn say(p: &mut Process, parts: &[&[u8]]) {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_out(&line);
}

/// A line on standard output and the end of the program, status 1.
pub(crate) fn refuse(p: &mut Process, parts: &[&[u8]]) -> Stop {
    say(p, parts);
    Stop::Exit(1)
}

/// The same on standard error.
pub(crate) fn fail(p: &mut Process, parts: &[&[u8]]) -> Stop {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_err(&line);
    Stop::Exit(1)
}

/// The notice of a defect: whether FreeSurfer's behaviour is reproduced.
pub(crate) fn told(
    p: &mut Process,
    defect: &'static Defect,
    reproduced: &str,
    corrected: &str,
) -> bool {
    let reproduce = p.mode().reproduce();
    p.note(defect, if reproduce { reproduced } else { corrected });
    reproduce
}

/// A number as `%g` writes it.
pub(crate) fn number(v: f64) -> Vec<u8> {
    sprintf_f64(b"%g", v)
}

/// The last words of a program whose surface was not read (its library's error): status 255.
pub(crate) fn no_surface(p: &mut Process, code: i32, file: &[u8]) -> Result<Stop, Stop> {
    let program = p.progname.clone();
    let text = [&program[..], b": could not read surface ", file].concat();
    p.error_exit(code, &text)?;
    Ok(Stop::Exit(255))
}
