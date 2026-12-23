// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_tessellate`'s program (`mri_tessellate/mri_tessellate.cpp` 117-254 and 625-720): the
//! entry point [`run`] (registered as `mri_tessellate` in the crate's `PROGRAMS`), [`main`] and
//! the options ([`get_option`]).
//!
//! `mri_tessellate [options] <invol> [<labelvalue>] <outsurf>`. The command line kept for the
//! surface's tag (`getAllInfo`), then the version options (their count taken from `argc`);
//! `FS_GII=.gii` chooses the library's tessellation; the options while the next argument starts
//! with `-`, compared without case: `--help` and `--usage` (the help, status 0), `--version`
//! (`Version: ##version##` on standard error, status 0), `seed <n>`, `maxv <n>` or
//! `max_vertices <n>` (the vertex limit and twice it for the quadrangles), `new`, `no-new`; then
//! by the first letter: `H` the hippocampus (every voxel not of a hippocampal label set to 0 first,
//! then `-a` and the scanner's RAS), `A` (every change of value), `N` (the scanner's RAS), `?` and
//! `U` the help with status 1, anything else `unknown option <ARG>` on standard error, status 1.
//! Fewer than two arguments left: the help, status 1. With two, the label from the output's file
//! name (`lh.` 255, `rh.` 127); with three or more, the second (`%d`).
//!
//! The volume read and changed to bytes when it is not; the version twice; the library's
//! tessellation written by `MRISwrite` (with `-new` or `FS_GII`), else the program's own
//! ([`super::surface`]): the lists' allocations, the corners and quadrangles, the quadrangle file.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mri-tessellate.md`):
//! FS-1337 (an option's value missing: a crash), FS-1338 (an output name starting with `h.` and no
//! label: a read before the name), FS-1339 (a label that is not a number: 0), FS-1340 (a slice of
//! more than 3,579,139 or 2,684,354 voxels: the tables' sizes past `int`), FS-1395 (a name of 1,024
//! bytes or more: an abort), FS-174 (a failed allocation: status 0).

use std::io::Write;

use larmorx_core::defects::{FS_174, FS_1337, FS_1338, FS_1339, FS_1340, FS_1395};
use larmorx_freesurfer_core::cstd::{atoi, is_space, strtol10};
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::utils::{file_name_only, nint, stricmp};
use larmorx_freesurfer_core::version::{get_all_info, get_version, handle_version_option};
use larmorx_freesurfer_deform::tess::mris_tessellate;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_io::streams::Io;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_volume::resize::mri_change_type;

use super::surface::{Limits, make_surface, write_binary_surface};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_tessellate";

/// `mri_tessellate.help.xml`, the text `usage_exit` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mri_tessellate.help.xml");

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// `MAXV`: the default vertex limit.
const MAXV: i64 = 10_000_000;
/// `STRLEN`: the program's name buffers (`char[STRLEN]`, checked by the official build).
const STRLEN: usize = 1024;
/// `MRI_LEFT_HEMISPHERE`, `MRI_RIGHT_HEMISPHERE` (`include/mri.h`).
const MRI_LEFT_HEMISPHERE: i32 = 255;
const MRI_RIGHT_HEMISPHERE: i32 = 127;
/// `sizeof(tface_type)` and `sizeof(tvertex_type)` (`include/mrisurf.h`): 9 and 13 `int`s.
const TFACE_SIZE: u64 = 36;
const TVERTEX_SIZE: u64 = 52;
/// The hippocampal labels of `is_hippo` that a byte volume can hold (`Left_Hippocampus`,
/// `Right_Hippocampus`; the others, 500 to 557, cannot be bytes).
const HIPPO_BYTES: [i32; 2] = [17, 53];
/// The other labels `is_hippo` names (`include/cma.h`).
const HIPPO_OTHER: [i32; 16] = [
    553, 557, 550, 552, 556, 554, 555, 551, 501, 505, 504, 503, 507, 500, 502, 506,
];

/// The settings the options give (the file-scope variables of `mri_tessellate.cpp`).
#[derive(Debug)]
pub struct Options {
    pub all_flag: bool,
    pub hippo_flag: bool,
    /// `compatibility`: the conformed surface RAS (`-n` and `-h` turn it off: the scanner's).
    pub compatibility: bool,
    /// `UseMRIStessellate`.
    pub use_mris_tessellate: bool,
    pub max_vertices: i64,
    pub max_faces: i64,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            all_flag: false,
            hippo_flag: false,
            compatibility: true,
            use_mris_tessellate: false,
            max_vertices: MAXV,
            max_faces: 2 * MAXV,
        }
    }
}

/// The streams and the environment of a run.
pub struct Run<'a, 'b> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b std::path::Path>,
}

/// `mri_tessellate`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
/// Standard output is passed on as the C library would write it; a crash (`reproduce`) loses what FreeSurfer had
/// not flushed (its crashes come before its first flush).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::new(settings.mode);
    g.threads = larmorx_freesurfer_core::romp::run_threads(settings.threads);
    g.stderr.read_write = system::stderr_read_write();
    let streams = cstdout::streams(&g, out);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    streams.finish(i32::from(status) == SEGFAULT && g.notices.reproduce());
    g.notices.print(err);
    status
}

/// `usage_exit(code)`: the help (`outputHelpXml`) on standard output, then the end with `code`.
fn usage_exit(g: &mut Globals, r: &mut Run, code: i32) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(code)
}

/// An option's value `argv[2]` that is missing: FreeSurfer reads the `NULL` after the last
/// argument and crashes (FS-1337); by default the option's name and the help, status 1.
fn missing_value(g: &mut Globals, r: &mut Run, opt: &str) -> Fatal {
    g.notices.add(
        &FS_1337,
        format!("{NAME}: option '{opt}' without its value: FreeSurfer reads past its arguments and crashes"),
    );
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(r.err, "{NAME}: option {opt} needs a value");
    usage_exit(g, r, 1)
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = &rest[0][1..];
    let is = |g: &mut Globals, n: &str| stricmp(g, option, n) == 0;
    if is(g, "-help") || is(g, "-usage") {
        return Err(usage_exit(g, r, 0));
    }
    if option.eq_ignore_ascii_case("-version") {
        let _ = writeln!(r.err, "Version: ##version##");
        return Err(Fatal::Exit(0));
    }
    if is(g, "seed") {
        let Some(v) = rest.get(1) else {
            return Err(missing_value(g, r, &rest[0]));
        };
        larmorx_freesurfer_core::random::set_random_seed(g, strtol10(v.as_bytes()));
        let _ = writeln!(
            r.err,
            "setting seed for random number generator to {}",
            atoi(v.as_bytes())
        );
        return Ok(1);
    }
    if is(g, "maxv") || is(g, "max_vertices") {
        let Some(v) = rest.get(1) else {
            return Err(missing_value(g, r, &rest[0]));
        };
        o.max_vertices = strtol10(v.as_bytes());
        o.max_faces = o.max_vertices.wrapping_mul(2);
        let _ = writeln!(
            r.err,
            "setting max vertices = {}, and max faces = {}",
            o.max_vertices, o.max_faces
        );
        return Ok(1);
    }
    if is(g, "new") {
        o.use_mris_tessellate = true;
        return Ok(0);
    }
    if is(g, "no-new") {
        o.use_mris_tessellate = false;
        return Ok(0);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'H') => {
            o.hippo_flag = true;
            o.compatibility = false;
            let _ = writeln!(
                r.out,
                "tessellating the surface of all hippocampal voxels with different labels"
            );
            Ok(0)
        }
        Some(b'A') => {
            o.all_flag = true;
            let _ = writeln!(
                r.out,
                "tessellating the surface of all voxels with different labels"
            );
            Ok(0)
        }
        Some(b'N') => {
            o.compatibility = false;
            let _ = writeln!(
                r.out,
                "surface saved uses coordinates in the real RAS where c_(r,a,s) != 0"
            );
            Ok(0)
        }
        Some(b'?') | Some(b'U') => Err(usage_exit(g, r, 1)),
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// `sprintf(ofpref, "%s", name)` into `char ofpref[STRLEN]`, which the official build checks
/// (`_FORTIFY_SOURCE`): a name of 1,024 bytes or more aborts it (FS-1395, rule A: taken whole by
/// default; `reproduce` `*** buffer overflow detected ***: terminated`, status 134).
fn copy_name(g: &mut Globals, r: &mut Run, name: &str) -> Result<String, Fatal> {
    if name.len() >= STRLEN {
        g.notices.add(
            &FS_1395,
            format!(
                "{NAME}: a file name of {} bytes, 1,024 or more, is taken whole (FreeSurfer aborts)",
                name.len()
            ),
        );
        if g.notices.reproduce() {
            let _ = r
                .err
                .write_all(b"*** buffer overflow detected ***: terminated\n");
            return Err(Fatal::Exit(134));
        }
    }
    Ok(name.to_owned())
}

/// `sscanf(arg, "%d", &value)`: white space, a sign and at least one digit give the number (as
/// `atoi`); otherwise `value` keeps what it held, 0 (FS-1339, rule B: by default the error that
/// the label is not a number, status 1).
fn scan_label(g: &mut Globals, r: &mut Run, arg: &str) -> Result<i32, Fatal> {
    let b = arg.as_bytes();
    let mut k = 0;
    while k < b.len() && is_space(b[k]) {
        k += 1;
    }
    if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
        k += 1;
    }
    if k < b.len() && b[k].is_ascii_digit() {
        return Ok(atoi(b));
    }
    g.notices.add(
        &FS_1339,
        format!("{NAME}: the label '{arg}' is not a number: FreeSurfer tessellates the label 0 (the background)"),
    );
    if g.notices.reproduce() {
        return Ok(0);
    }
    let _ = writeln!(r.err, "{NAME}: the label '{arg}' is not a number");
    Err(Fatal::Exit(1))
}

/// The label from the output's file name when none is given: the letter before its first `h.`
/// (`r` 127, `l` 255); else `ERROR_UNSUPPORTED`. A name starting with `h.` makes FreeSurfer read
/// the byte before its buffer (FS-1338): taken as neither letter in both modes.
fn label_from_name(g: &mut Globals, r: &mut Run, ofpref: &str) -> Result<i32, Fatal> {
    let fname = file_name_only(ofpref);
    let unsupported = |g: &mut Globals, r: &mut Run| -> Result<i32, Fatal> {
        log::error_exit(
            g,
            r.err,
            ERROR_UNSUPPORTED,
            &format!("{NAME}: if no fillval is specified, then output hemi must be"),
        )?;
        unreachable!("ErrorExit ends the program")
    };
    let Some(cp) = fname.find("h.") else {
        return unsupported(g, r);
    };
    if cp == 0 {
        g.notices.add(
            &FS_1338,
            format!("{NAME}: the output name '{fname}' starts with 'h.': FreeSurfer reads the byte before the name for its hemisphere letter (taken as neither)"),
        );
        return unsupported(g, r);
    }
    match fname.as_bytes()[cp - 1] {
        b'r' => Ok(MRI_RIGHT_HEMISPHERE),
        b'l' => Ok(MRI_LEFT_HEMISPHERE),
        _ => unsupported(g, r),
    }
}

/// `read_images(fpref)`: `MRIread`; a volume not of bytes changed to bytes (`MRIchangeType`,
/// 0 to 0.999 of its range, no scaling).
fn read_images(g: &mut Globals, r: &mut Run, fpref: &str) -> Result<Mri, Fatal> {
    let Some(mri) = mri_read_volume(g, r.out, r.err, r.env, r.dir, fpref)? else {
        log::error_exit(g, r.err, ERROR_NOFILE, &format!("could not open {fpref}\n"))?;
        unreachable!("ErrorExit ends the program")
    };
    if mri.mtype == MRI_UCHAR {
        return Ok(mri);
    }
    let _ = writeln!(r.out, "changing type of input volume to 8 bits/voxel...");
    let env = r.env.clone();
    match mri_change_type(g, r.out, r.err, &env, &mri, MRI_UCHAR, 0.0, 0.999, 1)? {
        Some(m) => Ok(m),
        None => Err(Fatal::Exit(SEGFAULT)),
    }
}

/// `remove_non_hippo_voxels(mri)`: every voxel whose label (`nint` of its value) is not
/// hippocampal set to 0. FreeSurfer replaces each such label present in turn
/// (`MRIreplaceValues`); in a byte volume that is one pass: a voxel becomes 0 exactly when its
/// label is not 17 or 53.
fn remove_non_hippo_voxels(g: &mut Globals, r: &mut Run, mri: &mut Mri) -> Result<(), Fatal> {
    let n = (mri.vg.width.max(0) as usize)
        * (mri.vg.height.max(0) as usize)
        * (mri.vg.depth.max(0) as usize);
    debug_assert!(HIPPO_OTHER.iter().all(|&l| l > 255));
    if let Some(c) = mri.chunk.as_mut()
        && mri.mtype == MRI_UCHAR
        && c.len() >= n
    {
        for v in &mut c[..n] {
            if !HIPPO_BYTES.contains(&i32::from(*v)) {
                *v = 0;
            }
        }
        return Ok(());
    }
    // a byte volume always has its voxels in one block; kept for completeness
    for z in 0..mri.vg.depth {
        for y in 0..mri.vg.height {
            for x in 0..mri.vg.width {
                let v = mri_get_vox_val(g, r.err, mri, x, y, z, 0, 0)?;
                let l = nint(g, f64::from(v));
                if !HIPPO_BYTES.contains(&l) && !HIPPO_OTHER.contains(&l) {
                    larmorx_freesurfer_mri::voxel::mri_set_vox_val(
                        g, r.err, mri, x, y, z, 0, 0.0, 0,
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// `lcalloc(nmemb, size)` of the program's lists (never touched beyond what it holds): whether
/// the system gives `nmemb * size` bytes (`calloc`: no overflow, at most `PTRDIFF_MAX`, and the
/// machine's answer for an allocation of that size, asked and released at once); otherwise
/// `Cannot calloc()` on standard output and the end (FS-174: status 0, by default 1).
fn lcalloc(g: &mut Globals, r: &mut Run, nmemb: u64, size: u64) -> Result<(), Fatal> {
    let ok = nmemb
        .checked_mul(size)
        .filter(|&b| b <= isize::MAX as u64)
        .is_some_and(|b| {
            let mut probe: Vec<u8> = Vec::new();
            probe.try_reserve_exact(b as usize).is_ok()
        });
    if ok {
        return Ok(());
    }
    let _ = r.out.write_all(b"Cannot calloc()\n");
    if g.notices.reproduce() {
        g.notices.add(
            &FS_174,
            "a failed allocation ends the program with exit status 0",
        );
        Err(Fatal::Exit(0))
    } else {
        g.notices.add(
            &FS_174,
            "a failed allocation ends the program with exit status 1 (FreeSurfer's: 0)",
        );
        Err(Fatal::Exit(1))
    }
}

/// The five allocations of `main` before `make_surface`, in their order: the quadrangles
/// (`MAXFACES`), the two face tables (`600 * height * width` `int`s), the vertices
/// (`MAXVERTICES`), the vertex table (`800 * height * width`). The tables' counts are `int`
/// products: past `INT_MAX` they wrap, and a negative count asks for more than any machine has
/// (`Cannot calloc()`), a positive one too small for the planes the program writes makes it write
/// past them (FS-1340: by default the tables are what the program needs, noted).
fn allocate(g: &mut Globals, r: &mut Run, o: &Options, mri: &Mri) -> Result<(), Fatal> {
    let (xnum, ynum) = (mri.vg.width, mri.vg.height);
    let count = |k: i32| k.wrapping_mul(ynum).wrapping_mul(xnum);
    let (faces, verts) = (count(600), count(800));
    let wraps = i64::from(600) * i64::from(ynum) * i64::from(xnum) != i64::from(faces)
        || i64::from(800) * i64::from(ynum) * i64::from(xnum) != i64::from(verts);
    if wraps {
        g.notices.add(
            &FS_1340,
            format!("{NAME}: slices of {xnum} x {ynum} voxels: FreeSurfer's table sizes (600 and 800 times a slice) pass the int range"),
        );
    }
    // by default the tables are what the program uses (FS-1340)
    let tables = !wraps || g.notices.reproduce();
    lcalloc(g, r, o.max_faces as u64, TFACE_SIZE)?;
    if tables {
        for _ in 0..2 {
            lcalloc(g, r, faces as i64 as u64, 4)?;
        }
    }
    lcalloc(g, r, o.max_vertices as u64, TVERTEX_SIZE)?;
    if tables {
        lcalloc(g, r, verts as i64 as u64, 4)?;
    }
    if wraps && g.notices.reproduce() {
        // the tables were given but are smaller than the planes the program writes: FreeSurfer
        // writes past them
        let plane = i64::from(ynum) * i64::from(xnum);
        if i64::from(faces) < 6 * plane
            || i64::from(verts) < (i64::from(ynum) + 1) * (i64::from(xnum) + 1)
        {
            return Err(Fatal::Exit(SEGFAULT));
        }
    }
    Ok(())
}

/// `main(argc, argv)` on the arguments after the program's name.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv0: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let env = r.env.clone();
    let cmdline = get_all_info(g, &env, &argv0, NAME);
    let (nargs, argv) = handle_version_option(g, &env, r.out, &argv0, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    diag_init(g, r.env, r.out);
    g.progname = NAME.to_owned();
    let mut o = Options::default();
    let gii = env
        .get("FS_GII")
        .is_some_and(|v| v.as_encoded_bytes() == b".gii");
    if gii {
        o.use_mris_tessellate = true;
    }
    let mut at = 1usize;
    while at < argv.len() && argv[at].starts_with('-') {
        let nargs = get_option(g, r, &mut o, &argv[at..])?;
        at += nargs + 1;
    }
    let rest = &argv[at.min(argv.len())..];
    if rest.len() < 2 {
        return Err(usage_exit(g, r, 1));
    }
    let (value, ofpref) = if rest.len() == 2 {
        let ofpref = copy_name(g, r, &rest[1])?;
        let value = label_from_name(g, r, &ofpref)?;
        let _ = writeln!(
            r.out,
            "input fill value assumed to be {value} based on output name"
        );
        (value, ofpref)
    } else {
        let value = scan_label(g, r, &rest[1])?;
        (value, copy_name(g, r, &rest[2])?)
    };
    if o.use_mris_tessellate {
        let _ = writeln!(r.out, "Using MRIStessellate()");
        if gii {
            let _ = writeln!(r.out, "FS_GII set to .gii");
        }
    }
    let mut mri = read_images(g, r, &rest[0])?;
    if o.hippo_flag {
        remove_non_hippo_voxels(g, r, &mut mri)?;
        o.all_flag = true;
    }
    let version = get_version();
    let _ = writeln!(r.out, "{version}");
    let _ = writeln!(r.out, "  {version}");
    let _ = r.out.flush();

    if o.use_mris_tessellate {
        let _ = writeln!(r.out, "Using MRIStessellate())");
        let mut sg = SurfGlobals::default();
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: r.env,
        };
        let mut surf = mris_tessellate(g, &mut sg, &mut io, &mut mri, value, o.all_flag)?;
        if readwrite::write(g, &mut io, r.dir, &mut surf, &ofpref)? != 0 {
            return Err(Fatal::Exit(1));
        }
        let _ = writeln!(r.out, "mri_tessellate done");
        return Ok(());
    }

    allocate(g, r, &o, &mri)?;
    let lim = Limits {
        value,
        all_flag: o.all_flag,
        max_vertices: o.max_vertices,
        max_faces: o.max_faces,
    };
    let t = make_surface(g, r.out, r.err, &mri, lim)?;
    write_binary_surface(
        g,
        r.out,
        r.err,
        r.dir,
        &ofpref,
        &mut mri,
        &t,
        !o.compatibility,
        &cmdline,
    )
}
