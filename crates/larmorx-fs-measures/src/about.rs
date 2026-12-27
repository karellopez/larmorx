// SPDX-License-Identifier: Apache-2.0
//! What FreeSurfer's programs say of a run: the folder, the command, the machine.

use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, system};

/// The options that end a message about a missing or an unknown one.
pub(crate) fn unknown_option(arg: &[u8]) -> Vec<u8> {
    let mut t = [b"ERROR: Option ", arg, b" unknown\n"].concat();
    if arg.len() > 1 && arg[0] == b'-' && arg[1] != b'-' {
        t.extend_from_slice(&[b"       Did you really mean -", arg, b" ?\n"].concat());
    }
    t
}

/// `ERROR: <option> flag needs <n> argument(s)`.
pub(crate) fn lacking(arg: &[u8], n: usize) -> Vec<u8> {
    let s = if n == 1 { "argument" } else { "arguments" };
    [b"ERROR: ", arg, format!(" flag needs {n} {s}\n").as_bytes()].concat()
}

/// The version, the working folder, the command, the machine and its user, a line each.
pub(crate) fn run(p: &mut Process, argv: &[Vec<u8>]) {
    let mut t = [b"\n", VERSION.as_bytes(), b"\ncwd "].concat();
    t.extend(system::working_directory().unwrap_or_default());
    t.extend(b"\ncmdline ");
    for a in argv {
        t.extend_from_slice(a);
        t.push(b' ');
    }
    let user = p.user_name();
    for (name, v) in [
        ("sysname  ", system::system_name()),
        ("hostname ", system::host_name().unwrap_or_default()),
        ("machine  ", system::machine_type()),
        ("user     ", user),
    ] {
        t.push(b'\n');
        t.extend(name.as_bytes());
        t.extend(v);
    }
    t.extend(b"\n");
    p.put_out(&t);
}
