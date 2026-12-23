// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What the wave's programs with double-dash options share (larmorx's own code): an option's
//! numbers as `sscanf` reads them, and the run's description that opens their `dump_options`.

use std::io::Write;

use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::version::{argv2cmdline, get_version, ver_user};

use crate::program::Run;

/// `sscanf(s, "%d", &v)`: the value, or `None` when it assigns none.
pub fn scan_d(g: &mut Globals, s: &str) -> Option<i32> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.d(&mut g.errno, true);
    (sc.finish(&mut g.errno) == 1).then_some(v).flatten()
}

/// `sscanf(s, "%lf", &v)`, as [`scan_d`].
pub fn scan_lf(g: &mut Globals, s: &str) -> Option<f64> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.lf(&mut g.errno, true);
    (sc.finish(&mut g.errno) == 1).then_some(v).flatten()
}

/// `sscanf(s, "%f", &v)`, as [`scan_d`].
pub fn scan_f(g: &mut Globals, s: &str) -> Option<f32> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.f(&mut g.errno, true);
    (sc.finish(&mut g.errno) == 1).then_some(v).flatten()
}

/// The program's command line (`argv2cmdline`): its name and its arguments, a blank after each.
pub fn command_line(g: &Globals, args: &[String]) -> String {
    let argv: Vec<String> = std::iter::once(g.progname.clone())
        .chain(args.iter().cloned())
        .collect();
    argv2cmdline(&argv)
}

/// The first lines of a `dump_options`: a blank line, the version, `cwd <folder>`, `cmdline
/// <command line>`, `sysname  <system>`, `hostname <host>`, `machine  <machine>`, `user     <user>`.
pub fn dump_run(g: &mut Globals, r: &mut Run, cwd: &str, cmdline: &str) {
    let uts = system::uname(r.env);
    let (sysname, hostname, machine) =
        uts.map_or_else(Default::default, |u| (u.sysname, u.nodename, u.machine));
    let user = ver_user(g, r.env);
    let _ = write!(
        r.out,
        "\n{}\ncwd {cwd}\ncmdline {cmdline}\nsysname  {sysname}\nhostname {hostname}\nmachine  {machine}\nuser     {user}\n",
        get_version()
    );
}
