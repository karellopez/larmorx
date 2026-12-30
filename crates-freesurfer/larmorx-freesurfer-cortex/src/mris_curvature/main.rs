// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature`'s program (`mris_curvature/mris_curvature.cpp` 1-726): the entry point [`run`]
//! (registered as `mris_curvature` in the crate's `PROGRAMS`), [`main`], the options
//! ([`get_option`]) and `MRIScomputeNeighbors` ([`compute_neighbors`], which only this program
//! has).
//!
//! `mris_curvature [options] <surface>`. The version options (`handleVersionOption`; only those:
//! status 0), `ErrorInit`, `DiagInit`; the options while the next argument starts with `-`
//! (compared without case; then by the first letter: `N`, `P`, `A`, `V`, `W`, `?`, `H`, `U`;
//! anything else `unknown option <arg>` on standard error, status 1); no argument left: the help,
//! status 1. The surface (or with `-p` the hemisphere's `orig` and the patch) read, the
//! neighbourhood set (`-nbrs`, 2 by default), `-distances`' sampled neighbourhoods, `-distance`'s
//! neighbours within a distance on the sphere; with `-param` a map on the sphere sampled at the
//! vertices and written ([`paint`]) and nothing else; otherwise the second fundamental form (thresholded with `-thresh`), the integrated curvature's line, the
//! curvature indices and the variation; then each output asked for (`-diff`, `-ratio`,
//! `-contrast`, `-neg`, `-max`, `-min`, `-stretch`, `-w`: the Gaussian and mean curvatures),
//! averaged (`-a`), normalized (`-n`, `-median`) and written beside the input (`<path>/<name>
//! <suffix>.<kind><type>`); `mris_curvature done.`, status 0. `-curvs`, `-H`, `-K`, `-k1`, `-k2`,
//! `-k1k2 <surf> <nbrhdsize> <base>` are a program of their own (the discrete form's curvatures
//! written as volumes, status 0).
//!
//! FreeSurfer's own threads (`OMP_NUM_THREADS`) run the surface read's and the metric properties'
//! loops; the port's run on the settings' threads, one answer for any count.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in
//! `docs/findings/freesurfer-mris-curvature.md`): FS-1604 (`-distance`'s neighbourhood past 5,000
//! vertices), FS-1605 (the hemisphere message's name), FS-1606 (a patch name whose first dot is
//! one of its first two characters), FS-1607 (an output not written: status 0), FS-1608 (an
//! option without its value), FS-1609 (`-curvs` with a neighbourhood size that does not read),
//! FS-1610 (`-curvs` with an output name of 2,000 bytes or more), FS-1622 (`-param` with a file
//! that cannot be read); the map's own FS-1614 to FS-1616 (`larmorx_freesurfer_surf::mrisp`).

use std::io::Write;

use larmorx_core::defects::{
    FS_1605, FS_1606, FS_1607, FS_1608, FS_1609, FS_1610, FS_1622, FS_2260, FS_2261,
};
use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::{atof, atoi, strtol10};
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, diag_init};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::random::set_random_seed;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::{file_name_only, file_name_path, nint, stricmp};
use larmorx_freesurfer_core::version::{get_version, handle_version_option};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::curvfile::write_curvature;
use larmorx_freesurfer_surf::discrete::compute_second_fundamental_form_discrete;
use larmorx_freesurfer_surf::metric::{
    NORM_MEAN, NORM_MEDIAN, normalize_curvature, store_metric_properties,
};
use larmorx_freesurfer_surf::mp::{compute_metric_properties, scale_brain};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp::{
    from_parameterization, mrisp_read, normalize_from_parameterization,
};
use larmorx_freesurfer_surf::nbhd::set_neighborhood_size_and_dist;
use larmorx_freesurfer_surf::patchread::read_patch;
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::props::{count_negative_faces, histo_threshold_curvature};
use larmorx_freesurfer_surf::props2::{use_curvature_contrast, use_curvature_ratio};
use larmorx_freesurfer_surf::props4::{
    total_variation, use_curvature_difference, use_curvature_max, use_curvature_min,
    use_curvature_stretch, use_neg_curvature,
};
use larmorx_freesurfer_surf::props5::{
    compute_curvature_indices, use_gaussian_curvature, use_mean_curvature,
};
use larmorx_freesurfer_surf::props6::compute_second_fundamental_form_thresholded;
use larmorx_freesurfer_surf::props10::mris_average_curvatures;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::sampdist::sample_at_each_distance;
use larmorx_freesurfer_surf::surfmri::copy_mris;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, ORIGINAL_VERTICES};
use larmorx_freesurfer_surf::vpos::{canonical_coordinates_from, read_original_properties};

use super::neighbors::compute_neighbors;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_curvature";

/// `mris_curvature.help.xml`, the text `print_help` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_curvature.help.xml");

/// `STRLEN` (`include/const.h`): the program's buffers of the output names.
const STRLEN: usize = 1024;
/// The `-curvs` branch's `char tmpstr[2000]`.
const TMPSTR_ROOM: usize = 2000;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// The status of a process ended by `SIGABRT`, as a shell reports it.
const ABORT: i32 = 134;

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
    /// A crash (`reproduce`) that loses the standard output not yet written out.
    pub lost: bool,
}

/// `mris_curvature`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; a crash or an abort (`reproduce`) loses what
/// FreeSurfer had not written out (all but its full 4,096-byte buffers).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of(settings);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    g.comm = larmorx_freesurfer_core::random::comm_of(NAME);
    let streams = cstdout::streams(&g, out);
    let (status, lost) = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
            lost: false,
        };
        let status = match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        };
        (
            status,
            r.lost || i32::from(status) == SEGFAULT || i32::from(status) == ABORT,
        )
    };
    streams.finish(lost && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// The options `get_option` sets (its file-scope variables).
struct Options {
    output_type: &'static str,
    suffix: Option<String>,
    write_flag: bool,
    nbrs: i32,
    cthresh: f64,
    navgs: i32,
    param_file: Option<String>,
    /// `-nparam`: the frame after its argument's `#`, and that the map is normalized.
    param_no: i32,
    normalize_param: bool,
    normalize: bool,
    diff_flag: bool,
    max_flag: bool,
    min_flag: bool,
    stretch_flag: bool,
    patch_flag: bool,
    neg_flag: bool,
    ratio_flag: bool,
    contrast_flag: bool,
    nbhd_size: i32,
    nbrs_per_distance: i32,
    max_mm: f32,
    which_norm: i32,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            output_type: "",
            suffix: Some(String::new()),
            write_flag: false,
            nbrs: 2,
            cthresh: -1.0,
            navgs: 0,
            param_file: None,
            param_no: 0,
            normalize_param: false,
            normalize: false,
            diff_flag: false,
            max_flag: false,
            min_flag: false,
            stretch_flag: false,
            patch_flag: false,
            neg_flag: false,
            ratio_flag: false,
            contrast_flag: false,
            nbhd_size: 0,
            nbrs_per_distance: 0,
            max_mm: 0.0,
            which_norm: NORM_MEAN,
        }
    }
}

/// `print_help()`: the help (`outputHelpXml`) on standard output, status 1.
fn print_help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// `argv[k]` of `get_option` (`rest[0]` is `argv[1]`): `None` for `argv[argc]` (`NULL`) and past
/// it (FreeSurfer reads the process's environment strings there; FS-1608 notes it).
fn arg(rest: &[String], k: usize) -> Option<&str> {
    rest.get(k - 1).map(String::as_str)
}

/// FS-1608: an option given fewer values than it reads. FreeSurfer passes a `NULL` (or an
/// environment string past the list's end) on: a number read from it crashes the program (status
/// 139, `reproduce`); by default `mris_curvature: option <opt> needs <what>` on standard error,
/// status 1.
fn missing(g: &mut Globals, r: &mut Run, opt: &str, what: &str) -> Fatal {
    g.notices.add(
        &FS_1608,
        format!("{NAME}: option '{opt}' given fewer values than it reads: FreeSurfer reads a NULL argument and crashes (status 139)"),
    );
    if g.notices.reproduce() {
        r.lost = true;
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs {what}");
    Fatal::Exit(1)
}

/// A number argument (`atoi`, `atof`, `atol` of `argv[k]`): its text, or FS-1608.
fn num<'s>(
    g: &mut Globals,
    r: &mut Run,
    rest: &'s [String],
    k: usize,
    opt: &str,
) -> Result<&'s str, Fatal> {
    arg(rest, k).ok_or_else(|| missing(g, r, opt, "a value"))
}

/// A string argument FreeSurfer keeps (`NULL` when missing: printed as `(null)`; the option then
/// takes the last argument, so the program ends with its help).
fn string_arg(rest: &[String], k: usize) -> Option<String> {
    arg(rest, k).map(str::to_owned)
}

/// `%s` of a name that may be `NULL`.
fn shown(s: Option<&str>) -> &str {
    s.unwrap_or("(null)")
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own. `-curvs` and its kin run to the program's end ([`curvs`]).
fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &mut [String],
) -> Result<usize, Fatal> {
    let option = rest[0][1..].to_owned();
    let is = |g: &mut Globals, n: &str| stricmp(g, &option, n) == 0;
    if is(g, "-help") || is(g, "-usage") {
        return Err(print_help(g, r));
    }
    if is(g, "distances") || is(g, "vnum") {
        let a = num(g, r, rest, 2, &rest[0].clone())?.to_owned();
        o.nbhd_size = atoi(a.as_bytes());
        let b = num(g, r, rest, 3, &rest[0].clone())?;
        o.nbrs_per_distance = atoi(b.as_bytes());
        let _ = writeln!(
            r.err,
            "sampling {} neighbors out to a distance of {} mm",
            o.nbrs_per_distance, o.nbhd_size
        );
        return Ok(2);
    }
    if is(g, "distance") {
        let a = num(g, r, rest, 2, &rest[0].clone())?;
        o.max_mm = atof(a.as_bytes()) as f32;
        let _ = writeln!(
            r.err,
            "sampling neighbors out to {} mm",
            larmorx_core::cfmt::f(f64::from(o.max_mm), 6)
        );
        return Ok(1);
    }
    if is(g, "diff") {
        o.diff_flag = true;
        return Ok(0);
    }
    if is(g, "mgh") || is(g, "-mgh") || is(g, "mgz") || is(g, "-mgz") {
        o.output_type = ".mgz";
        let _ = writeln!(
            r.out,
            "appending {} to output files to change type",
            o.output_type
        );
        return Ok(0);
    }
    if is(g, "ratio") || is(g, "defect") {
        o.ratio_flag = true;
        return Ok(0);
    }
    if is(g, "contrast") {
        o.contrast_flag = true;
        return Ok(0);
    }
    if is(g, "suffix") {
        o.suffix = string_arg(rest, 2);
        let _ = writeln!(
            r.out,
            "appending suffix {} to output names",
            shown(o.suffix.as_deref())
        );
        return Ok(1);
    }
    if is(g, "neg") {
        o.neg_flag = true;
        return Ok(0);
    }
    if is(g, "max") {
        o.max_flag = true;
        return Ok(0);
    }
    if is(g, "min") {
        o.min_flag = true;
        return Ok(0);
    }
    if is(g, "stretch") {
        o.stretch_flag = true;
        return Ok(0);
    }
    if is(g, "median") {
        o.which_norm = NORM_MEDIAN;
        let _ = writeln!(r.out, "using median normalization for curvature");
        return Ok(0);
    }
    if is(g, "thresh") {
        let a = num(g, r, rest, 2, &rest[0].clone())?;
        o.cthresh = atof(a.as_bytes());
        let _ = writeln!(
            r.out,
            "thresholding curvature at {}% level",
            larmorx_core::cfmt::f(o.cthresh * 100.0, 2)
        );
        return Ok(1);
    }
    if is(g, "param") {
        o.param_file = string_arg(rest, 2);
        let _ = writeln!(
            r.err,
            "using parameterization file {}",
            shown(o.param_file.as_deref())
        );
        return Ok(1);
    }
    if is(g, "curvs") || is(g, "H") || is(g, "K") || is(g, "k1") || is(g, "k2") || is(g, "k1k2") {
        return Err(curvs(g, r, &option, rest));
    }
    if is(g, "nparam") {
        // `strchr(argv[2], '#')`: the frame after `#` (`atoi`; 0 without one), the argument cut
        // there; the argument is not taken (`nargs` stays 0: rule C)
        let Some(a) = arg(rest, 2) else {
            return Err(missing(g, r, &rest[0].clone(), "a value"));
        };
        o.param_no = 0;
        if let Some(p) = a.find('#') {
            o.param_no = atoi(&a.as_bytes()[p + 1..]);
            let cut = a[..p].to_owned();
            rest[1] = cut;
        }
        o.normalize_param = true;
        return Ok(0);
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "nbrs") {
        let a = num(g, r, rest, 2, &rest[0].clone())?;
        o.nbrs = atoi(a.as_bytes());
        let _ = writeln!(r.err, "using neighborhood size={}", o.nbrs);
        return Ok(1);
    }
    if is(g, "seed") {
        let a = num(g, r, rest, 2, &rest[0].clone())?.to_owned();
        set_random_seed(g, strtol10(a.as_bytes()));
        let _ = writeln!(
            r.err,
            "setting seed for random number generator to {}",
            atoi(a.as_bytes())
        );
        return Ok(1);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'N') => {
            let _ = writeln!(r.err, "normalizing curvature values.");
            o.normalize = true;
            Ok(0)
        }
        Some(b'P') => {
            o.patch_flag = true;
            Ok(0)
        }
        Some(b'A') => {
            let a = num(g, r, rest, 2, &rest[0].clone())?;
            o.navgs = atoi(a.as_bytes());
            let _ = writeln!(r.err, "averaging curvature patterns {} times.", o.navgs);
            Ok(1)
        }
        Some(b'V') => {
            let a = num(g, r, rest, 2, &rest[0].clone())?;
            g.gdiag_no = atoi(a.as_bytes());
            Ok(1)
        }
        Some(b'W') => {
            o.write_flag = true;
            Ok(0)
        }
        Some(b'?') | Some(b'H') | Some(b'U') => Err(print_help(g, r)),
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// `sscanf(s, "%d", &n)`: the value, or `None` when it assigns none.
fn scan_d(g: &mut Globals, s: &str) -> Option<i32> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.d(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1 {
        v
    } else {
        None
    }
}

/// The `-curvs` branch (and `-H`, `-K`, `-k1`, `-k2`, `-k1k2`): `<surf> <nbrhdsize> <base>`; the
/// surface read (none: status 1), its neighbourhood set, the discrete second fundamental form
/// (unsigned), each curvature asked for written as a volume `<base>.<H|K|k1|k2>.mgz`
/// (`MRIcopyMRIS`, `MRIwrite`; a write that fails ends with its code); status 0.
fn curvs(g: &mut Globals, r: &mut Run, option: &str, rest: &[String]) -> Fatal {
    match curvs_inner(g, r, option, rest) {
        Ok(()) => Fatal::Exit(0),
        Err(f) => f,
    }
}

fn curvs_inner(g: &mut Globals, r: &mut Run, option: &str, rest: &[String]) -> Result<(), Fatal> {
    let opt = rest[0].clone();
    let Some(sname) = arg(rest, 2) else {
        return Err(missing(
            g,
            r,
            &opt,
            "a surface, a neighbourhood size and a base name",
        ));
    };
    let mut sg = SurfGlobals::default();
    let env = r.env.clone();
    let surf = {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: &env,
        };
        readwrite::read(g, &mut sg, &mut io, r.dir, sname, true)?
    };
    let Some(mut surf) = surf else {
        return Err(Fatal::Exit(1));
    };
    let Some(size) = arg(rest, 3) else {
        return Err(missing(g, r, &opt, "a neighbourhood size and a base name"));
    };
    let nbrhdsize = match scan_d(g, size) {
        Some(n) => n,
        None => {
            g.notices.add(
                &FS_1609,
                format!("{NAME}: {opt}'s neighbourhood size '{size}' is not a number: FreeSurfer uses a value its stack held"),
            );
            if !g.notices.reproduce() {
                let _ = writeln!(
                    r.err,
                    "{NAME}: {opt}: the neighbourhood size {size} is not a number"
                );
                return Err(Fatal::Exit(1));
            }
            0
        }
    };
    let _ = writeln!(r.out, "nbrhdsize {nbrhdsize}");
    let base = arg(rest, 4);
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    set_neighborhood_size_and_dist(g, &mut sg, &mut io, &mut surf, nbrhdsize)?;
    compute_second_fundamental_form_discrete(g, &mut sg, &mut io, &mut surf, false)?;
    let mut mri = None;
    let kinds: [(&str, &[&str]); 4] = [
        ("H", &["curvs", "H"]),
        ("K", &["curvs", "K"]),
        ("k1", &["curvs", "k1", "k1k2"]),
        ("k2", &["curvs", "k2", "k1k2"]),
    ];
    for (field, names) in kinds {
        if !names.iter().any(|n| stricmp(g, option, n) == 0) {
            continue;
        }
        let Some(base) = base else {
            // `sprintf(tmpstr, "%s.H.mgz", NULL)`: `(null).H.mgz`
            g.notices.add(
                &FS_1608,
                format!("{NAME}: option '{opt}' without its base name: FreeSurfer writes (null).<kind>.mgz"),
            );
            if !g.notices.reproduce() {
                let _ = writeln!(io.err, "{NAME}: option {opt} needs a base name");
                return Err(Fatal::Exit(1));
            }
            return write_kind(g, &mut io, r.dir, &mut mri, &surf, field, "(null)");
        };
        write_kind(g, &mut io, r.dir, &mut mri, &surf, field, base)?;
    }
    larmorx_freesurfer_core::leave::leave(surf);
    Ok(())
}

/// `sprintf(tmpstr, "%s.<field>.mgz", base)`, `MRIcopyMRIS(mri, surf, 0, field)` and
/// `MRIwrite(mri, tmpstr)` (a write that fails ends with its code). FS-1610: a name of 2,000
/// bytes or more aborts FreeSurfer's checked copy; by default it is used whole.
fn write_kind(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mri: &mut Option<larmorx_freesurfer_mri::mri::Mri>,
    surf: &Mris,
    field: &str,
    base: &str,
) -> Result<(), Fatal> {
    let name = format!("{base}.{field}.mgz");
    if name.len() >= TMPSTR_ROOM {
        g.notices.add(
            &FS_1610,
            format!("{NAME}: an output name of {} bytes, 2,000 or more, is used whole (FreeSurfer aborts)", name.len()),
        );
        if g.notices.reproduce() {
            let _ = io
                .err
                .write_all(b"*** buffer overflow detected ***: terminated\n");
            return Err(Fatal::Exit(ABORT));
        }
    }
    match copy_mris(g, io, mri.as_mut(), surf, 0, field)? {
        Ret::New(m) => *mri = Some(m),
        Ret::Given => {}
        Ret::Null => return Err(Fatal::Exit(1)),
    }
    let env = io.env.clone();
    let m = mri.as_mut().expect("a volume");
    let err = mri_write(g, io.out, io.err, &env, dir, m, &name, None, -1)?;
    if err != 0 {
        return Err(Fatal::Exit(err));
    }
    Ok(())
}

/// `snprintf(fname, STRLEN, ...)`: the name cut at 1,023 bytes with `main: Truncation on line
/// <line>` on standard error (FreeSurfer's behaviour, kept).
fn strlen_name(r: &mut Run, name: String, line: u32) -> String {
    if name.len() >= STRLEN {
        // (`std::cerr`: the standard output flushed first)
        let _ = r.out.flush();
        let _ = writeln!(r.err, "main: Truncation on line {line}");
        let mut cut = STRLEN - 1;
        while !name.is_char_boundary(cut) {
            cut -= 1;
        }
        return name[..cut].to_owned();
    }
    name
}

/// `MRISwriteCurvature(mris, fname[, curv_name])`: FS-1607, FreeSurfer passes over a write that
/// fails (except the mean curvature's, which ends with status 1); by default status 1 after the
/// writer's messages.
#[allow(clippy::too_many_arguments)]
fn write_curv(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    mris: &mut Mris,
    fname: &str,
    curv_name: Option<&str>,
) -> Result<i32, Fatal> {
    let err = write_curvature(g, io, dir, mris, fname, curv_name)?;
    if err != NO_ERROR {
        g.notices.add(
            &FS_1607,
            format!("{NAME}: {fname} was not written: FreeSurfer goes on and ends with status 0"),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(err)
}

/// `mris_curvature`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, left) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    g.progname = left[0].clone();
    diag_init(g, r.env, r.out);
    let mut o = Options::default();
    let mut rest: Vec<String> = left[1..].to_vec();
    while !rest.is_empty() && rest[0].starts_with('-') {
        let n = get_option(g, r, &mut o, &mut rest)?;
        let take = (1 + n).min(rest.len());
        rest.drain(..take);
    }
    if rest.is_empty() {
        return Err(print_help(g, r));
    }
    let in_fname = rest[0].clone();
    let path = file_name_path(&in_fname);
    let name = file_name_only(&in_fname);
    let Some(dot) = name.find('.') else {
        // FS-1605: the message names `fname`, never set at this point
        g.notices.add(
            &FS_1605,
            format!("{NAME}: the message for '{in_fname}' (no dot in its name) names a buffer never set in FreeSurfer: memory contents"),
        );
        let shown = if g.notices.reproduce() {
            ""
        } else {
            in_fname.as_str()
        };
        let msg = format!("{}: could not scan hemisphere from '{shown}'", g.progname);
        log::error_exit(g, r.err, ERROR_BADPARM, &msg)?;
        unreachable!("ErrorExit ends the program")
    };
    let env = r.env.clone();
    let mut sg = SurfGlobals::default();
    let mut mris = if o.patch_flag {
        let hemi = if dot >= 2 {
            name[dot - 2..dot].to_owned()
        } else {
            // FS-1606: `strncpy(hemi, cp - 2, 2)` starts before the name's buffer
            g.notices.add(
                &FS_1606,
                format!("{NAME}: '{name}' has its first dot at byte {dot}: FreeSurfer's hemisphere starts before the name (memory contents; the part before the dot used)"),
            );
            name[..dot].to_owned()
        };
        let fname = strlen_name(r, format!("{path}/{hemi}.orig"), 125);
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: &env,
        };
        let Some(mut mris) = readwrite::fast_read(g, &mut sg, &mut io, r.dir, &fname)? else {
            let m = format!("{}: could not read surface file {in_fname}", g.progname);
            log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        if g.gdiag & DIAG_SHOW != 0 {
            let _ = writeln!(io.err, "reading patch file {in_fname}...");
        }
        if read_patch(g, &mut sg, &mut io, r.dir, &mut mris, &in_fname, true)? != NO_ERROR {
            let m = format!("{}: could not read patch file {in_fname}", g.progname);
            log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            unreachable!("ErrorExit ends the program")
        }
        mris
    } else {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: &env,
        };
        let Some(mris) = readwrite::read(g, &mut sg, &mut io, r.dir, &in_fname, true)? else {
            let m = format!("{}: could not read surface file {in_fname}", g.progname);
            log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            unreachable!("ErrorExit ends the program")
        };
        mris
    };
    let res = body(g, &mut sg, r, &o, &env, &mut mris, &path, &name);
    larmorx_freesurfer_core::leave::leave(mris);
    res?;
    let _ = writeln!(r.out, "mris_curvature done.");
    Ok(())
}

/// `-param <file>`: the map read (`MRISPread`), its frame sampled at the vertices (with
/// `-nparam` over the root of the next frame's sample), normalized with `-n`, written as
/// `<path>/<name><suffix>.param`. FS-1622: a file that cannot be read crashes FreeSurfer.
#[allow(clippy::too_many_arguments)]
fn paint(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    env: &Environment,
    mris: &mut Mris,
    param: &str,
    out: &str,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env,
    };
    let Some(mrisp) = mrisp_read(g, &mut io, dir, param)? else {
        g.notices.add(
            &FS_1622,
            format!("{NAME}: -param {param} could not be read: FreeSurfer goes on without it and crashes (status 139)"),
        );
        if g.notices.reproduce() {
            // the reader's messages (`std::cerr`) flush the standard output
            let _ = io.out.flush();
            return Err(Fatal::Exit(SEGFAULT));
        }
        let _ = writeln!(
            io.err,
            "{NAME}: could not read the parameterization {param}"
        );
        return Err(Fatal::Exit(1));
    };
    if o.normalize_param {
        normalize_from_parameterization(g, &mut io, &mrisp, mris, o.param_no)?;
    } else {
        from_parameterization(g, &mut io, &mrisp, mris, o.param_no)?;
    }
    if o.normalize {
        normalize_curvature(&mut io, mris, o.which_norm);
    }
    let fname = strlen_name(r, out.to_owned(), 197);
    let _ = writeln!(r.err, "writing parameterized curvature to {fname}...");
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env,
    };
    write_curv(g, &mut io, dir, mris, &fname, None)?;
    let _ = writeln!(io.err, "done.");
    Ok(())
}

/// `main` from the neighbourhood on.
#[allow(clippy::too_many_arguments)]
fn body(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    env: &Environment,
    mris: &mut Mris,
    path: &str,
    name: &str,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let suffix = shown(o.suffix.as_deref()).to_owned();
    {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env,
        };
        set_neighborhood_size_and_dist(g, sg, &mut io, mris, o.nbrs)?;
        if o.nbhd_size > 0 {
            sample_at_each_distance(g, &mut io, dir, mris, o.nbhd_size, o.nbrs_per_distance)?;
        }
        if o.max_mm > 0.0 {
            store_metric_properties(mris);
            let sphere = canonical_coordinates_from(g, sg, &mut io, dir, mris, "sphere")?;
            // FS-2261: the reader's failure without an error code goes unseen: every vertex then lies at the origin
            if sphere == Err(NO_ERROR) {
                g.notices.add(
                    &FS_2261,
                    "mris_curvature -distance without the sphere: FreeSurfer goes on with every vertex at one place, and chance decides the neighbours",
                );
            }
            if sphere.is_err_and(|e| e != NO_ERROR || !g.notices.reproduce()) {
                let m = format!(
                    "{}: could not read canonical coordinates from ?h.sphere",
                    g.progname
                );
                log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
            }
            save_vertex_positions(g, &mut io, mris, ORIGINAL_VERTICES)?;
            restore_vertex_positions(g, &mut io, mris, CANONICAL_VERTICES)?;
            compute_metric_properties(g, sg, &mut io, mris)?;
            // `ratio = orig_area / total_area` (float), `MRISscaleBrain(mris, mris, sqrt(ratio))`
            let ratio = larmorx_freesurfer_core::sse::div(mris.orig_area, mris.total_area);
            scale_brain(mris, larmorx_freesurfer_core::sse::sqrt(ratio));
            save_vertex_positions(g, &mut io, mris, CANONICAL_VERTICES)?;
            restore_vertex_positions(g, &mut io, mris, ORIGINAL_VERTICES)?;
            compute_metric_properties(g, sg, &mut io, mris)?;
            compute_neighbors(g, &mut io, mris, o.max_mm)?;
        }
    }
    if let Some(param) = o.param_file.as_deref() {
        return paint(
            g,
            r,
            o,
            env,
            mris,
            param,
            &format!("{path}/{name}{suffix}.param"),
        );
    }
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env,
    };
    compute_second_fundamental_form_thresholded(g, sg, &mut io, dir, mris, o.cthresh)?;
    let four_pi = 4.0 * std::f64::consts::PI;
    let nhandles = nint(g, 1.0 - mris.Ktotal / four_pi);
    let _ = writeln!(
        io.err,
        "total integrated curvature = {}*4pi ({}) --> {nhandles} handles",
        larmorx_core::cfmt::f(f64::from((mris.Ktotal / four_pi) as f32), 3),
        larmorx_core::cfmt::f(f64::from(mris.Ktotal as f32), 3)
    );
    let (ici, fi) = compute_curvature_indices(mris);
    let var = total_variation(g, &mut io, mris);
    let _ = writeln!(
        io.err,
        "ICI = {}, FI = {}, variation={}",
        larmorx_core::cfmt::f(ici, 1),
        larmorx_core::cfmt::f(fi, 1),
        larmorx_core::cfmt::f(var, 3)
    );
    let out_name = |r_err: &mut dyn Write, kind: &str, line: u32| -> String {
        let name = format!("{path}/{name}{suffix}.{kind}");
        if name.len() >= STRLEN {
            let _ = writeln!(r_err, "main: Truncation on line {line}");
            let mut cut = STRLEN - 1;
            while !name.is_char_boundary(cut) {
                cut -= 1;
            }
            return name[..cut].to_owned();
        }
        name
    };
    let averaged = |io: &mut Io, mris: &mut Mris, normal: bool| {
        mris_average_curvatures(mris, o.navgs);
        if normal && o.normalize {
            normalize_curvature(io, mris, o.which_norm);
        }
    };
    if o.diff_flag {
        use_curvature_difference(mris);
        averaged(&mut io, mris, false);
        let fname = out_name(io.err, "diff", 230);
        let _ = writeln!(io.err, "writing curvature difference to {fname}...");
        write_curv(g, &mut io, dir, mris, &fname, None)?;
        let _ = writeln!(io.err, "done.");
    }
    if o.ratio_flag {
        use_curvature_ratio(mris);
        averaged(&mut io, mris, true);
        let fname = out_name(io.err, "ratio", 246);
        let _ = writeln!(io.err, "writing curvature ratio to {fname}...");
        write_curv(g, &mut io, dir, mris, &fname, None)?;
        let _ = writeln!(io.err, "done.");
    }
    if o.contrast_flag {
        use_curvature_contrast(mris);
        averaged(&mut io, mris, true);
        let fname = out_name(io.err, "contrast", 262);
        let _ = writeln!(io.err, "writing curvature contrast to {fname}...");
        write_curv(g, &mut io, dir, mris, &fname, None)?;
        let _ = writeln!(io.err, "done.");
    }
    if o.neg_flag {
        if mris.patch != 0 {
            mris.status = MrisStatus::PLANE;
        }
        compute_metric_properties(g, sg, &mut io, mris)?;
        let neg = count_negative_faces(mris);
        use_neg_curvature(mris);
        averaged(&mut io, mris, false);
        let fname = out_name(io.err, "neg", 281);
        let _ = writeln!(io.err, "writing negative vertex curvature to {fname}...");
        write_curv(g, &mut io, dir, mris, &fname, None)?;
        let _ = writeln!(io.err, "{neg} negative triangles");
        let _ = writeln!(io.err, "done.");
        let nverts = usize::try_from(mris.nvertices).unwrap_or(0);
        let mut list = String::new();
        for vno in 0..nverts {
            if mris.vertex(vno).ripflag != 0 {
                continue;
            }
            let vt = mris.topology(vno);
            let fl = vt.f.as_ref().map(|f| f.as_slice()).unwrap_or(&[]);
            let num = usize::from(vt.num).min(fl.len());
            if fl[..num]
                .iter()
                .any(|&fno| mris.face(fno as usize).area < 0.0)
            {
                list.push_str(&format!("{vno}\n"));
            }
        }
        let _ = io.out.write_all(list.as_bytes());
    }
    if o.max_flag {
        use_curvature_max(&mut io, mris);
        averaged(&mut io, mris, true);
        let fname = out_name(io.err, "max", 325);
        let _ = writeln!(io.err, "writing curvature maxima to {fname}...");
        write_curv(g, &mut io, dir, mris, &fname, None)?;
        let _ = writeln!(io.err, "done.");
    }
    if o.min_flag {
        use_curvature_min(mris);
        averaged(&mut io, mris, true);
        let fname = out_name(io.err, "min", 342);
        let _ = writeln!(io.err, "writing curvature minima to {fname}...");
        write_curv(g, &mut io, dir, mris, &fname, None)?;
        let _ = writeln!(io.err, "done.");
    }
    if o.stretch_flag {
        if read_original_properties(g, sg, &mut io, dir, mris, None)? != NO_ERROR {
            // FS-2260: the distances are gone, and FreeSurfer reads through a null pointer
            g.notices.add(
                &FS_2260,
                "mris_curvature -stretch without the smoothwm surface beside the input: FreeSurfer crashes (status 139)",
            );
            return Err(Fatal::Exit(if g.notices.reproduce() {
                SEGFAULT
            } else {
                1
            }));
        }
        use_curvature_stretch(g, mris);
        averaged(&mut io, mris, true);
        let fname = out_name(io.err, "stretch", 360);
        let _ = writeln!(io.err, "writing curvature stretch to {fname}...");
        write_curv(g, &mut io, dir, mris, &fname, None)?;
        let _ = writeln!(io.err, "done.");
    }
    if o.write_flag {
        use_gaussian_curvature(mris);
        if o.cthresh > 0.0 {
            histo_threshold_curvature(g, &mut io, dir, mris, o.cthresh as f32)?;
        }
        mris_average_curvatures(mris, o.navgs);
        let kind = format!("K{}", o.output_type);
        let fname = out_name(io.err, &kind, 377);
        let _ = writeln!(io.err, "writing Gaussian curvature to {fname}...");
        if o.normalize {
            normalize_curvature(&mut io, mris, o.which_norm);
        }
        let curv_name = format!("{name}{suffix}.K{}", o.output_type);
        write_curv(g, &mut io, dir, mris, &fname, Some(&curv_name))?;
        write_curv(g, &mut io, dir, mris, &fname, None)?;
        use_mean_curvature(mris);
        if o.cthresh > 0.0 {
            histo_threshold_curvature(g, &mut io, dir, mris, o.cthresh as f32)?;
        }
        mris_average_curvatures(mris, o.navgs);
        if o.normalize {
            normalize_curvature(&mut io, mris, o.which_norm);
        }
        let kind = format!("H{}", o.output_type);
        let fname = out_name(io.err, &kind, 401);
        let _ = writeln!(io.err, "done.\nwriting mean curvature to {fname}...");
        let curv_name = format!("{name}{suffix}.H{}", o.output_type);
        let _ = writeln!(io.out, "{curv_name}");
        if write_curvature(g, &mut io, dir, mris, &fname, Some(&curv_name))? != NO_ERROR {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}
