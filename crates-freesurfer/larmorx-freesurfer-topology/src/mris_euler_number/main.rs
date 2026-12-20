// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_euler_number`'s program (`mris_euler_number/mris_euler_number.cpp` 1-222): the entry
//! point [`run`] (registered as `mris_euler_number` in the crate's `PROGRAMS`), [`main`] and the
//! options ([`get_option`]).
//!
//! `mris_euler_number [options] <surface>`. The version options (`handleVersionOption`; only
//! those: status 0), `ErrorInit`, `DiagInit`; then the options while the next argument starts with
//! `-`, compared without case: `--help` and `--usage` (the help on standard output, status 1),
//! `--version` (the version on standard error, status 1); then by the first letter: `P` (the
//! patch), `T <thresh>` (`atof`, into a `float`), `O <file>`, `?`, `H`, `U` (the help, status 1);
//! anything else `unknown option <ARG>` on standard error, status 1. No argument left: the help,
//! status 1.
//!
//! The surface read (`MRISread`; none: `<prog>: could not read surface file <name>`,
//! `ERROR_NOFILE`), its Euler counts (`MRIScomputeEulerNumber`) printed as `euler # = v-e+f =
//! 2g-2: <v> - <e> + <f> = <euler> --> <1 - euler / 2> holes` (C's truncating division), the two
//! checks `F =2V-4` and `2E=3F` (a `!` before `=` where they fail, the difference in brackets),
//! an empty line and `total defect index = <n>` (`MRIStopologicalDefectIndex`); with `-o` and no
//! `-p` the holes into the file (`%5d` and a new line). With `-p`: the steep links removed
//! ([`super::remove_defects`], `-t`'s threshold, 2 by default), `after editing:` after an empty
//! line, the counts again with `2 - euler` holes (the boundary loops of a sphere cut open), the
//! index, `writing out patched surface to <surface>.edit` and the patch written there
//! (`MRISwritePatch`; its answer not read: FS-1518); with `-o` the `2 - euler` holes into the
//! file. Status 0.
//!
//! FreeSurfer has no threads of its own here; the surface read's loops and the tangent planes run
//! on the settings' threads (fs.surf), with one answer for any count.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mris-euler-number.md`): FS-1516 (`-t` without its value: FreeSurfer
//! reads a `NULL` argument and crashes), FS-1517 (`-o`'s file that cannot be opened: FreeSurfer
//! writes through a `NULL` file and crashes), FS-1518 (`-p`'s patch not written: status 0),
//! FS-1519 (`-p` with a surface name of 1,019 bytes or more: FreeSurfer aborts on its 1,024-byte
//! buffer of the patch's name).

use std::io::Write;

use larmorx_core::defects::{FS_1516, FS_1517, FS_1518, FS_1519};
use larmorx_freesurfer_core::cstd::atof;
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::{resolve, stricmp};
use larmorx_freesurfer_core::version::{get_version, handle_version_option};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::toprest::{
    EulerCounts, compute_euler_number, topological_defect_index,
};
use larmorx_freesurfer_surf::valfile::write_patch;

use super::remove_defects::remove_topological_defects;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_euler_number";

/// `mris_euler_number.help.xml`, the text `print_usage` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_euler_number.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// The status of a process ended by `SIGABRT` (glibc's checked `sprintf`), as a shell reports it.
const ABORT: i32 = 134;
/// glibc's buffer of a standard output that is a pipe or a file: what a crash loses.
const STDOUT_BUFFER: usize = 4096;
/// `STRLEN` (`include/const.h`): the program's buffer of the patch's name.
const STRLEN: usize = 1024;

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut Vec<u8>,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
    /// A crash (`reproduce`) that loses the standard output not yet written out.
    pub lost: bool,
}

/// `mris_euler_number`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is written when the run ends; a crash (`reproduce`) loses what FreeSurfer had
/// not written out (all but its full 4,096-byte buffers).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    g.comm = larmorx_freesurfer_core::random::comm_of(NAME);
    let mut cout: Vec<u8> = Vec::new();
    let (status, lost) = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
            lost: false,
        };
        let status = match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        };
        (status, r.lost)
    };
    let keep = if lost && g.notices.reproduce() {
        cout.len() / STDOUT_BUFFER * STDOUT_BUFFER
    } else {
        cout.len()
    };
    let _ = out.write_all(&cout[..keep]);
    let _ = out.flush();
    g.notices.print(err);
    status
}

/// `print_usage()`: the help (`outputHelpXml`) on standard output.
fn print_usage(g: &mut Globals, r: &mut Run) {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
}

/// The options `get_option` sets.
struct Options {
    curv_thresh: f32,
    patch_flag: bool,
    outfile: Option<String>,
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows; `argv[2]` past the list is
/// `NULL`, never further): the arguments it takes after its own.
fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = &rest[0][1..];
    let is = |g: &mut Globals, n: &str| stricmp(g, option, n) == 0;
    if is(g, "-help") || is(g, "-usage") {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'P') => {
            o.patch_flag = true;
            Ok(0)
        }
        Some(b'?') | Some(b'H') | Some(b'U') => {
            print_usage(g, r);
            Err(Fatal::Exit(1))
        }
        Some(b'T') => {
            let Some(s) = rest.get(1) else {
                // atof(NULL)
                g.notices.add(
                    &FS_1516,
                    format!(
                        "{NAME}: option '{}' without its value: FreeSurfer reads a NULL argument and crashes (status 139)",
                        rest[0]
                    ),
                );
                if g.notices.reproduce() {
                    r.lost = true;
                    return Err(Fatal::Exit(SEGFAULT));
                }
                let _ = writeln!(r.err, "{NAME}: option {} needs a threshold", rest[0]);
                return Err(Fatal::Exit(1));
            };
            o.curv_thresh = atof(s.as_bytes()) as f32;
            Ok(1)
        }
        Some(b'O') => {
            // argv[2]: NULL at the list's end (then no file is written)
            o.outfile = rest.get(1).cloned();
            Ok(1)
        }
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// The three lines of the counts (`euler # = ...`, `F =2V-4`, `2E=3F`) with `holes` holes.
fn print_counts(out: &mut dyn Write, c: &EulerCounts, holes: i32) {
    let (nv, nf, ne, eno) = (c.nvertices, c.nfaces, c.nedges, c.euler);
    let _ = writeln!(
        out,
        "euler # = v-e+f = 2g-2: {nv} - {ne} + {nf} = {eno} --> {holes} holes"
    );
    let v2 = nv.wrapping_mul(2);
    let _ = writeln!(
        out,
        "      F =2V-4:          {nf} {}= {v2}-4 ({})",
        if nf == v2.wrapping_sub(4) { "" } else { "!" },
        v2.wrapping_sub(4).wrapping_sub(nf)
    );
    let (e2, f3) = (ne.wrapping_mul(2), nf.wrapping_mul(3));
    let _ = writeln!(
        out,
        "      2E=3F:            {e2} {}= {f3} ({})",
        if e2 == f3 { "" } else { "!" },
        e2.wrapping_sub(f3)
    );
}

/// `fp = fopen(outfile, "w"); fprintf(fp, "%5d\n", holes); fclose(fp)`. A file that cannot be
/// opened crashes FreeSurfer (FS-1517): by default `<NAME>: could not open <file> for writing`
/// (with the system's reason) and status 1.
fn write_holes(g: &mut Globals, r: &mut Run, outfile: &str, holes: i32) -> Result<(), Fatal> {
    let opened = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(resolve(r.dir, outfile));
    match opened {
        Ok(mut f) => {
            let _ = writeln!(f, "{holes:5}");
            Ok(())
        }
        Err(e) => {
            g.notices.add(
                &FS_1517,
                format!(
                    "{NAME}: the holes' file {outfile} cannot be opened: FreeSurfer writes through a NULL file and crashes (status 139)"
                ),
            );
            if g.notices.reproduce() {
                r.lost = true;
                return Err(Fatal::Exit(SEGFAULT));
            }
            let why = log::errno_of(&e).map_or_else(|| e.to_string(), log::strerror);
            let _ = writeln!(r.err, "{NAME}: could not open {outfile} for writing: {why}");
            Err(Fatal::Exit(1))
        }
    }
}

/// The surface at the program's end: FreeSurfer ends with `exit(0)` without freeing it, and the
/// port leaves its release to the process's end as well. A recon-all surface's million small
/// allocations take about 12 ms to release (3 % of the run, measured: relay 70's
/// `docs/findings/freesurfer-mris-euler-number.md` §4); a run inside another process (the golden
/// tests' small surfaces) keeps that memory until the process ends.
fn leave(mris: larmorx_freesurfer_surf::mris::Mris) {
    std::mem::forget(mris);
}

/// `mris_euler_number`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv0: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let env = r.env.clone();
    let (nargs, argv) = handle_version_option(g, &env, r.out, &argv0, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let mut o = Options {
        curv_thresh: 2.0,
        patch_flag: false,
        outfile: None,
    };
    let mut at = 1usize;
    while at < argv.len() && argv[at].starts_with('-') {
        let nargs = get_option(g, r, &mut o, &argv[at..])?;
        at += nargs + 1;
    }
    let rest = &argv[at.min(argv.len())..];
    if rest.is_empty() {
        print_usage(g, r);
        return Err(Fatal::Exit(1));
    }
    let in_fname = rest[0].clone();
    let mut sg = SurfGlobals::default();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    let Some(mut mris) = readwrite::read(g, &mut sg, &mut io, r.dir, &in_fname, true)? else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOFILE,
            &format!("{NAME}: could not read surface file {in_fname}"),
        )?;
        unreachable!("ErrorExit ends the program");
    };
    let c = compute_euler_number(&mris);
    print_counts(io.out, &c, 1 - c.euler / 2);
    let dno = topological_defect_index(&mris);
    let _ = writeln!(io.out, "\ntotal defect index = {dno}");
    if !o.patch_flag {
        leave(mris);
        if let Some(outfile) = o.outfile.clone() {
            write_holes(g, r, &outfile, 1 - c.euler / 2)?;
        }
        return Ok(());
    }
    remove_topological_defects(g, &mut sg, &mut io, &mut mris, o.curv_thresh);
    let _ = writeln!(io.out, "\nafter editing:");
    let c = compute_euler_number(&mris);
    print_counts(io.out, &c, 2i32.wrapping_sub(c.euler));
    let dno = topological_defect_index(&mris);
    let _ = writeln!(io.out, "total defect index = {dno}");
    let fname = format!("{in_fname}.edit");
    if fname.len() >= STRLEN {
        // sprintf(fname, "%s.edit", in_fname) into char[STRLEN], checked by the official build
        g.notices.add(
            &FS_1519,
            format!(
                "{NAME}: a surface name of {} bytes: its patch's name {} bytes, more than FreeSurfer's {STRLEN}-byte buffer holds (FreeSurfer aborts); taken whole",
                in_fname.len(),
                fname.len() + 1
            ),
        );
        if g.notices.reproduce() {
            let _ = io
                .err
                .write_all(b"*** buffer overflow detected ***: terminated\n");
            r.lost = true;
            return Err(Fatal::Exit(ABORT));
        }
    }
    let _ = writeln!(io.out, "writing out patched surface to {fname}");
    let answer = write_patch(g, &mut io, r.dir, &mut mris, &fname);
    leave(mris);
    if answer != 0 {
        g.notices.add(
            &FS_1518,
            format!("{NAME}: the patch {fname} was not written: FreeSurfer ends with status 0"),
        );
    }
    if let Some(outfile) = o.outfile.clone() {
        write_holes(g, r, &outfile, 2i32.wrapping_sub(c.euler))?;
    }
    if answer != 0 && !g.notices.reproduce() {
        return Err(Fatal::Exit(1));
    }
    Ok(())
}
