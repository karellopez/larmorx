// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What recon-all's records say about the system: the limits of the process (tcsh's `limit`), the
//! memory (`free --human`), the user and the machine's names.

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_freesurfer_core::system;
use larmorx_freesurfer_volumes::script::Sh;

use crate::common::external;

/// Whether the process is recon-all's own ([`super::own_process`]).
pub static OWN_PROCESS: AtomicBool = AtomicBool::new(false);

/// `umask`: the mask of the files made from now on, in recon-all's own process only (it belongs to the
/// whole process); whether it was set (Windows has none).
pub fn umask(mask: u32) -> bool {
    let own = OWN_PROCESS.load(Ordering::Relaxed);
    #[cfg(unix)]
    if own {
        rustix::process::umask(rustix::fs::Mode::from_bits_truncate(mask as _));
    }
    #[cfg(not(unix))]
    let _ = mask;
    own && cfg!(unix)
}

/// tcsh's names of the limits, the kernel's (`/proc/self/limits`), and their units.
const LIMITS: &[(&str, &str, u64)] = &[
    ("cputime", "Max cpu time", 0),
    ("filesize", "Max file size", 1024),
    ("datasize", "Max data size", 1024),
    ("stacksize", "Max stack size", 1024),
    ("coredumpsize", "Max core file size", 1024),
    ("memoryuse", "Max resident set", 1024),
    ("vmemoryuse", "Max address space", 1024),
    ("descriptors", "Max open files", 1),
    ("memorylocked", "Max locked memory", 1024),
    ("maxproc", "Max processes", 1),
    ("maxlocks", "Max file locks", 1),
    ("maxsignal", "Max pending signals", 1),
    ("maxmessage", "Max msgqueue size", 1),
    ("maxnice", "Max nice priority", 1),
    ("maxrtprio", "Max realtime priority", 1),
    ("maxrttime", "Max realtime timeout", 1),
];

/// tcsh's `limit` (nothing where the system does not tell its limits).
pub fn limits() -> String {
    let Ok(text) = std::fs::read_to_string("/proc/self/limits") else {
        return String::new();
    };
    let mut o = String::new();
    for (name, kernel, unit) in LIMITS {
        let Some(rest) = text.lines().find_map(|l| l.strip_prefix(kernel)) else {
            continue;
        };
        let soft = rest.split_whitespace().next().unwrap_or("");
        let shown = match soft.parse::<u64>() {
            Err(_) => soft.to_owned(),
            Ok(n) => match unit {
                0 => format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60),
                1 => format!("{n} "),
                u => format!("{} kbytes", n / u),
            },
        };
        o.push_str(&format!("{name:<13}{shown}\n"));
    }
    o
}

/// `/usr/bin/free --human`, where the system has it.
pub fn memory(sh: &Sh) -> Option<String> {
    let free = "/usr/bin/free";
    if !std::path::Path::new(free).exists() {
        return None;
    }
    let out = external(sh, free).arg("--human").output();
    out.ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// `nu_correct -version`, MNI's program on the user's `PATH` (a run with `-no-ants-n4` uses it).
pub fn nu_correct_version(sh: &mut Sh) -> String {
    let (found, line) = sh.which_line("nu_correct");
    if !found {
        let _ = writeln!(sh.err, "{line}");
        return String::new();
    }
    let out = external(sh, &line).arg("-version").output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// `ls -l file` on standard output (the system's own program).
pub fn list(sh: &mut Sh, file: &str) {
    if !cfg!(unix) {
        return;
    }
    let out = external(sh, "ls").arg("-l").arg(sh.path(file)).output();
    if let Ok(o) = out {
        let _ = sh.out.write_all(&o.stdout);
    }
}

/// tcsh's `$user`.
pub fn user(sh: &Sh) -> String {
    match sh.var("USER").or_else(|| sh.var("LOGNAME")) {
        Some(u) => u,
        None => system::user_name(&sh.env),
    }
}

/// `hostname`, `uname -m`, `uname -s`.
pub fn names(sh: &Sh) -> (String, String, String) {
    system::uname(&sh.env).map_or_else(
        || (String::new(), String::new(), String::new()),
        |u| (u.nodename, u.machine, u.sysname),
    )
}
