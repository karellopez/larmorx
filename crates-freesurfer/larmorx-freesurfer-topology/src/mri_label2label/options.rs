// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_label2label`'s command line (`mri_label2label/mri_label2label.cpp` 908-1250
//! `parse_commandline`, 1252-1324 `usage_exit` and `print_usage`, 1326-1426 `print_help`,
//! 1428-1462 `dump_options`, 1464-1478 `print_version` and `argnerr`, 1480-1503 `isflag` and
//! `nth_is_arg`, 1505-1590 `check_options`, 1592-1601 `singledash`).
//!
//! `--help`, `--version`, `--debug`, `--hash`, `--nohash`, `--norevmap`, `--revmap` and
//! `--usepathfiles` are compared without case, the others exactly. A missing argument ends with
//! `ERROR: <option> flag needs <n> argument(s)` (standard error, status 255; `--direct` says 1
//! though it takes 2); an unknown option with `ERROR: Option <option> unknown` (and `       Did you
//! really mean -<option> ?` for a single dash), status 255. `--help` and `--version` print and end
//! with status 1. A number that does not read leaves the setting as it was (`sscanf`; `atoi` 0).
//! `--to-scanner` and `--to-tkr` read their template's header at once (unreadable: status 1).
//! Four options are programs of their own, run where they stand ([`super::main`]):
//! `--surf-label2mask`, `--label-cortex`, `--baryfill` and `--annot-fill-holes`.

use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::atoi;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::identify::MRI_VOLUME_TYPE_UNKNOWN;
use larmorx_freesurfer_io::mriio::mri_read_header;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volumes::mri_mask::main::Cout;

/// The program's streams, environment and folder; standard output kept as the C library buffers
/// it.
pub struct Run<'a, 'b> {
    pub out: &'a mut Cout,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b Path>,
}

/// `mri_label2label`'s settings (its file-scope variables), FreeSurfer's defaults.
pub struct Options {
    pub label_erode: i32,
    pub label_dilate: i32,
    pub label_open: i32,
    pub label_close: i32,
    pub label_ring: i32,
    pub srclabelfile: Option<String>,
    pub sample_surf_file: Option<String>,
    pub srcsubject: Option<String>,
    pub trglabelfile: Option<String>,
    pub trgsubject: Option<String>,
    pub trgsurface: String,
    pub regmethod: Option<String>,
    pub hemi: Option<String>,
    pub srchemi: Option<String>,
    pub trghemi: Option<String>,
    pub surfreg: String,
    pub srcsurfreg: Option<String>,
    pub trgsurfreg: Option<String>,
    pub srcsurfregfile: Option<String>,
    pub trgsurfregfile: Option<String>,
    pub srcicoorder: i32,
    pub trgicoorder: i32,
    pub paint_surf_name: Option<String>,
    pub ico_radius: f32,
    pub hashres: f32,
    pub usehash: bool,
    pub debug: bool,
    pub subjects_dir: Option<String>,
    pub srcmaskfile: Option<String>,
    pub srcmaskfmt: Option<String>,
    pub srcmasksign: String,
    pub srcmaskframe: i32,
    pub srcmaskthresh: f32,
    pub useprojabs: bool,
    pub useprojfrac: bool,
    pub projabs: f32,
    pub projfrac: f32,
    pub reversemap: bool,
    pub usepathfiles: bool,
    pub xfm_file: Option<String>,
    pub reg_file: Option<String>,
    pub invert_xfm: bool,
    pub out_mask_file: Option<String>,
    pub src_inv: bool,
    pub trg_inv: bool,
    pub do_paint: bool,
    pub paint_max: f64,
    pub do_rescale: bool,
    pub do_out_mask_stat: bool,
    pub do_direct_surface: bool,
    pub src_annot_fname: Option<String>,
    pub trg_annot_fname: Option<String>,
    pub use_scanner_coords: bool,
    /// `ToScannerCoords`: never set by FreeSurfer (FS-1454).
    pub to_scanner_coords: bool,
    pub to_scanner_template: Option<Mri>,
    pub to_tkr_coords: bool,
    pub to_tkr_template: Option<Mri>,
    pub dminmin_file: Option<String>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            label_erode: 0,
            label_dilate: 0,
            label_open: 0,
            label_close: 0,
            label_ring: 0,
            srclabelfile: None,
            sample_surf_file: None,
            srcsubject: None,
            trglabelfile: None,
            trgsubject: None,
            trgsurface: "white".to_owned(),
            regmethod: None,
            hemi: None,
            srchemi: None,
            trghemi: None,
            surfreg: "sphere.reg".to_owned(),
            srcsurfreg: None,
            trgsurfreg: None,
            srcsurfregfile: None,
            trgsurfregfile: None,
            srcicoorder: -1,
            trgicoorder: -1,
            paint_surf_name: None,
            ico_radius: 100.0,
            hashres: 16.0,
            usehash: true,
            debug: false,
            subjects_dir: None,
            srcmaskfile: None,
            srcmaskfmt: None,
            srcmasksign: "abs".to_owned(),
            srcmaskframe: 0,
            srcmaskthresh: 0.0,
            useprojabs: false,
            useprojfrac: false,
            projabs: 0.0,
            projfrac: 0.0,
            reversemap: true,
            usepathfiles: false,
            xfm_file: None,
            reg_file: None,
            invert_xfm: false,
            out_mask_file: None,
            src_inv: false,
            trg_inv: false,
            do_paint: false,
            paint_max: 2.0,
            do_rescale: true,
            do_out_mask_stat: false,
            do_direct_surface: false,
            src_annot_fname: None,
            trg_annot_fname: None,
            use_scanner_coords: false,
            to_scanner_coords: false,
            to_scanner_template: None,
            to_tkr_coords: false,
            to_tkr_template: None,
            dminmin_file: None,
        }
    }
}

/// `sscanf(s, "%d", &v)`: the value, or `None` when it assigns none.
pub fn scan_d(g: &mut Globals, s: &str) -> Option<i32> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.d(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1 {
        v
    } else {
        None
    }
}

/// `sscanf(s, "%f", &v)`, as [`scan_d`].
pub fn scan_f(g: &mut Globals, s: &str) -> Option<f32> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.f(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1 {
        v
    } else {
        None
    }
}

/// `sscanf(s, "%lf", &v)`, as [`scan_d`].
pub fn scan_lf(g: &mut Globals, s: &str) -> Option<f64> {
    let mut b = Bytes::new(s.as_bytes());
    let mut sc = Scanf::new(&mut b);
    let v = sc.lf(&mut g.errno, true);
    if sc.finish(&mut g.errno) == 1 {
        v
    } else {
        None
    }
}

/// `isflag(flag)`: at least two characters, the first two dashes.
fn isflag(flag: &str) -> bool {
    let b = flag.as_bytes();
    b.len() >= 2 && b[0] == b'-' && b[1] == b'-'
}

/// `nth_is_arg(nargc, argv, nth)`: the `nth` (0-based) of the remaining arguments exists and is
/// not a flag.
fn nth_is_arg(rest: &[String], nth: usize) -> bool {
    rest.get(nth).is_some_and(|a| !isflag(a))
}

/// `singledash(flag)`: at least two characters, one dash then another character.
fn singledash(flag: &str) -> bool {
    let b = flag.as_bytes();
    b.len() >= 2 && b[0] == b'-' && b[1] != b'-'
}

/// `argnerr(option, n)`: `ERROR: <option> flag needs <n> argument(s)` (standard error), status 255.
pub fn argnerr(r: &mut Run, option: &str, n: i32) -> Fatal {
    if n == 1 {
        let _ = writeln!(r.err, "ERROR: {option} flag needs {n} argument");
    } else {
        let _ = writeln!(r.err, "ERROR: {option} flag needs {n} arguments");
    }
    Fatal::Exit(-1)
}

/// `USAGE: <Progname> ` and the options (`print_usage`).
pub fn print_usage(r: &mut Run, progname: &str) {
    let _ = writeln!(r.out, "USAGE: {progname} ");
    let _ = r.out.write_all(USAGE.as_bytes());
}

/// `usage_exit()`: the usage, status 1.
pub fn usage_exit(r: &mut Run, progname: &str) -> Fatal {
    print_usage(r, progname);
    Fatal::Exit(1)
}

/// `print_help()`: the usage and the help text, status 1.
pub fn print_help(r: &mut Run, progname: &str) -> Fatal {
    print_usage(r, progname);
    let _ = r.out.write_all(HELP.as_bytes());
    Fatal::Exit(1)
}

/// `print_version()`: the version on standard error, status 1.
pub fn print_version(r: &mut Run) -> Fatal {
    let _ = writeln!(r.err, "{}", get_version());
    Fatal::Exit(1)
}

/// What a stand-alone option asks the program to run, with its arguments.
pub enum StandAlone {
    SurfLabel2Mask([String; 3]),
    LabelCortex {
        surf: String,
        aseg: String,
        keep: String,
        out: String,
        entowm: Option<String>,
    },
    BaryFill([String; 4]),
    AnnotFillHoles([String; 3]),
}

/// `parse_commandline(argc, argv)`: the settings from the arguments (each option in turn), or
/// the first stand-alone option met (its arguments; the options before it are already set, those
/// after it never read).
pub fn parse_commandline(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    args: &[String],
    progname: &str,
) -> Result<Option<StandAlone>, Fatal> {
    if args.is_empty() {
        return Err(usage_exit(r, progname));
    }
    let mut k = 0;
    while k < args.len() {
        let option = args[k].as_str();
        if o.debug {
            let _ = writeln!(r.out, "{} {option}", args.len() - k);
        }
        k += 1;
        let rest = &args[k..];
        let nargc = rest.len();
        let mut used = 0usize;
        let ci = |name: &str| option.eq_ignore_ascii_case(name);
        macro_rules! need {
            ($n:expr, $say:expr) => {
                if nargc < $n {
                    return Err(argnerr(r, option, $say));
                }
            };
        }
        macro_rules! one {
            () => {{
                need!(1, 1);
                used = 1;
                rest[0].clone()
            }};
        }
        if ci("--help") {
            return Err(print_help(r, progname));
        } else if ci("--version") {
            return Err(print_version(r));
        } else if ci("--debug") {
            o.debug = true;
        } else if ci("--hash") {
            o.usehash = true;
        } else if ci("--nohash") {
            o.usehash = false;
        } else if ci("--norevmap") {
            o.reversemap = false;
        } else if ci("--revmap") {
            o.reversemap = true;
        } else if ci("--usepathfiles") {
            o.usepathfiles = true;
        } else {
            match option {
                "--xfm-invert" => o.invert_xfm = true,
                "--src-invert" => o.src_inv = true,
                "--direct" => {
                    need!(2, 1);
                    o.do_direct_surface = true;
                    o.src_annot_fname = Some(rest[0].clone());
                    o.trg_annot_fname = Some(rest[1].clone());
                    used = 2;
                }
                "--trg-invert" => o.trg_inv = true,
                "--scanner" => o.use_scanner_coords = true,
                "--to-scanner" => {
                    let name = one!();
                    let t = mri_read_header(
                        g,
                        r.out,
                        r.err,
                        r.env,
                        r.dir,
                        &name,
                        MRI_VOLUME_TYPE_UNKNOWN,
                    )?;
                    let Some(t) = t else {
                        return Err(Fatal::Exit(1));
                    };
                    o.to_scanner_template = Some(t);
                }
                "--to-tkr" => {
                    let name = one!();
                    o.to_tkr_coords = true;
                    let t = mri_read_header(
                        g,
                        r.out,
                        r.err,
                        r.env,
                        r.dir,
                        &name,
                        MRI_VOLUME_TYPE_UNKNOWN,
                    )?;
                    let Some(t) = t else {
                        return Err(Fatal::Exit(1));
                    };
                    o.to_tkr_template = Some(t);
                }
                "--s" => {
                    let s = one!();
                    o.srcsubject = Some(s.clone());
                    o.trgsubject = Some(s);
                }
                "--sd" => o.subjects_dir = Some(one!()),
                "--dilate" => o.label_dilate = atoi(one!().as_bytes()),
                "--ring" => o.label_ring = atoi(one!().as_bytes()),
                "--erode" => o.label_erode = atoi(one!().as_bytes()),
                "--open" => o.label_open = atoi(one!().as_bytes()),
                "--close" => o.label_close = atoi(one!().as_bytes()),
                "--srcsubject" => o.srcsubject = Some(one!()),
                "--srclabel" => o.srclabelfile = Some(one!()),
                "--sample" => o.sample_surf_file = Some(one!()),
                "--srcicoorder" => {
                    let s = one!();
                    if let Some(v) = scan_d(g, &s) {
                        o.srcicoorder = v;
                    }
                }
                "--srcmask" => {
                    need!(2, 2);
                    o.srcmaskfile = Some(rest[0].clone());
                    if let Some(v) = scan_f(g, &rest[1]) {
                        o.srcmaskthresh = v;
                    }
                    used = 2;
                    if nth_is_arg(rest, 2) {
                        o.srcmaskfmt = Some(rest[2].clone());
                        used += 1;
                    }
                }
                "--srcmaskframe" => {
                    let s = one!();
                    if let Some(v) = scan_d(g, &s) {
                        o.srcmaskframe = v;
                    }
                }
                "--srcmasksign" => {
                    let s = one!();
                    if s != "abs" && s != "pos" && s != "neg" {
                        let _ = writeln!(
                            r.out,
                            "ERROR: srcmasksign = {s}, must be either abs, pos, or neg"
                        );
                        return Err(Fatal::Exit(1));
                    }
                    o.srcmasksign = s;
                }
                "--trgsubject" => o.trgsubject = Some(one!()),
                "--trglabel" => o.trglabelfile = Some(one!()),
                "--trgsurface" | "--trgsurf" => o.trgsurface = one!(),
                "--surfreg" => o.surfreg = one!(),
                "--srcsurfreg" => o.srcsurfreg = Some(one!()),
                "--trgsurfreg" => o.trgsurfreg = Some(one!()),
                "--srcsurfreg-file" => o.srcsurfregfile = Some(one!()),
                "--trgsurfreg-file" => o.trgsurfregfile = Some(one!()),
                "--trgicoorder" => {
                    let s = one!();
                    if let Some(v) = scan_d(g, &s) {
                        o.trgicoorder = v;
                    }
                }
                "--hashres" => {
                    let s = one!();
                    if let Some(v) = scan_f(g, &s) {
                        o.hashres = v;
                    }
                }
                "--projabs" => {
                    let s = one!();
                    if let Some(v) = scan_f(g, &s) {
                        o.projabs = v;
                    }
                    o.useprojabs = true;
                }
                "--projfrac" => {
                    let s = one!();
                    if let Some(v) = scan_f(g, &s) {
                        o.projfrac = v;
                    }
                    o.useprojfrac = true;
                }
                "--hemi" => o.hemi = Some(one!()),
                "--srchemi" => o.srchemi = Some(one!()),
                "--trghemi" => o.trghemi = Some(one!()),
                "--regmethod" => {
                    let s = one!();
                    if s != "surface" && s != "volume" && s != "surf" && s != "vol" {
                        let _ = writeln!(r.err, "ERROR: regmethod must be surface or volume");
                        return Err(Fatal::Exit(1));
                    }
                    o.regmethod = Some(match s.as_str() {
                        "surf" => "surface".to_owned(),
                        "vol" => "volume".to_owned(),
                        _ => s,
                    });
                }
                "--paint" => {
                    need!(2, 2);
                    if let Some(v) = scan_lf(g, &rest[0]) {
                        o.paint_max = v;
                    }
                    o.do_paint = true;
                    o.do_rescale = false;
                    o.reversemap = false;
                    o.regmethod = Some("surface".to_owned());
                    o.paint_surf_name = Some(rest[1].clone());
                    used = 2;
                }
                "--dminmin" => o.dminmin_file = Some(one!()),
                "--xfm" => o.xfm_file = Some(one!()),
                "--reg" => {
                    o.reg_file = Some(one!());
                    o.regmethod = Some("volume".to_owned());
                }
                "--outmask" => o.out_mask_file = Some(one!()),
                "--surf-label2mask" => {
                    if nargc != 3 {
                        let _ = writeln!(r.out, "--surf-label2mask label surf mask");
                        return Err(Fatal::Exit(1));
                    }
                    return Ok(Some(StandAlone::SurfLabel2Mask([
                        rest[0].clone(),
                        rest[1].clone(),
                        rest[2].clone(),
                    ])));
                }
                "--outstat" => {
                    o.out_mask_file = Some(one!());
                    o.do_out_mask_stat = true;
                }
                "--Gdiag_no" => {
                    let s = one!();
                    g.gdiag_no = atoi(s.as_bytes());
                    let _ = writeln!(r.out, "Gdiag_no set to {}", g.gdiag_no);
                }
                "--label-cortex" => {
                    if nargc < 4 {
                        let _ = writeln!(r.out, "ERROR: when using --label-cortex, the usage is:");
                        let _ = writeln!(
                            r.out,
                            "  --label-cortex surf aseg KeepHipAmyg01 outlabel <entowm.mgz>"
                        );
                        return Err(Fatal::Exit(1));
                    }
                    // argv[argc] is NULL: a fifth argument only when one follows
                    let entowm = rest.get(4).filter(|a| !isflag(a)).cloned();
                    return Ok(Some(StandAlone::LabelCortex {
                        surf: rest[0].clone(),
                        aseg: rest[1].clone(),
                        keep: rest[2].clone(),
                        out: rest[3].clone(),
                        entowm,
                    }));
                }
                "--baryfill" => {
                    need!(4, 4);
                    return Ok(Some(StandAlone::BaryFill([
                        rest[0].clone(),
                        rest[1].clone(),
                        rest[2].clone(),
                        rest[3].clone(),
                    ])));
                }
                "--annot-fill-holes" => {
                    need!(3, 3);
                    return Ok(Some(StandAlone::AnnotFillHoles([
                        rest[0].clone(),
                        rest[1].clone(),
                        rest[2].clone(),
                    ])));
                }
                _ => {
                    let _ = writeln!(r.err, "ERROR: Option {option} unknown");
                    if singledash(option) {
                        let _ = writeln!(r.err, "       Did you really mean -{option} ?");
                    }
                    return Err(Fatal::Exit(-1));
                }
            }
        }
        k += used;
    }
    Ok(None)
}

/// An error line on standard error, status 1.
fn fail(r: &mut Run, text: &str) -> Fatal {
    let _ = writeln!(r.err, "{text}");
    Fatal::Exit(1)
}

/// An error line on standard output, status 1.
fn fail_out(r: &mut Run, text: &str) -> Fatal {
    let _ = writeln!(r.out, "{text}");
    Fatal::Exit(1)
}

/// `check_options()`: the subjects, labels and method given; for a surface mapping a hemisphere
/// (`--hemi`, or both `--srchemi` and `--trghemi`), copied into the missing ones; for a volume
/// mapping no `ico` subject, hemisphere, output mask or inversion; the icosahedra's orders; no
/// `talairach` with a surface mapping; one projection, with a surface mapping; the registration
/// names from `--surfreg` where not given; not both `--xfm` and `--reg`.
pub fn check_options(r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    let Some(srcsubject) = o.srcsubject.clone() else {
        return Err(fail(r, "ERROR: no source subject specified"));
    };
    if o.srclabelfile.is_none() {
        return Err(fail(r, "ERROR: A source label path must be supplied"));
    }
    let Some(trgsubject) = o.trgsubject.clone() else {
        return Err(fail(r, "ERROR: no target subject specified"));
    };
    if o.trglabelfile.is_none() {
        return Err(fail(r, "ERROR: A target label path must be supplied"));
    }
    let Some(regmethod) = o.regmethod.clone() else {
        return Err(fail(r, "ERROR: Must specify a registration method"));
    };
    if regmethod == "surface" {
        if o.srchemi.is_none() && o.trghemi.is_none() && o.hemi.is_none() {
            return Err(fail(r, "ERROR: no hemisphere specified"));
        }
        if o.srchemi.is_none() != o.trghemi.is_none() {
            return Err(fail(
                r,
                "ERROR: must specify either --hemi or both --srchemi and --trghemi",
            ));
        }
        if o.srchemi.is_none() {
            o.srchemi = o.hemi.clone();
        }
        if o.trghemi.is_none() {
            o.trghemi = o.hemi.clone();
        }
    } else {
        if srcsubject == "ico" || trgsubject == "ico" {
            return Err(fail(
                r,
                "ERROR: cannot use volume registration method with subject ico",
            ));
        }
        if o.hemi.is_some() {
            return Err(fail(
                r,
                "ERROR: cannot specify hemisphere with vol reg method",
            ));
        }
        if o.out_mask_file.is_some() {
            return Err(fail_out(
                r,
                "ERROR: cannot specify outmask with vol reg method",
            ));
        }
        if o.src_inv {
            return Err(fail_out(
                r,
                "ERROR: cannot specify src-invert with vol reg method",
            ));
        }
        if o.trg_inv {
            return Err(fail_out(
                r,
                "ERROR: cannot specify trg-invert with vol reg method",
            ));
        }
    }
    if srcsubject == "ico" && o.srcicoorder < 0 {
        return Err(fail(
            r,
            "ERROR: must specify src ico order with srcsubject=ico",
        ));
    }
    if trgsubject == "ico" && o.trgicoorder < 0 {
        return Err(fail(
            r,
            "ERROR: must specify trg ico order with trgsubject=ico",
        ));
    }
    if regmethod == "surface" && (srcsubject == "talairach" || trgsubject == "talairach") {
        return Err(fail(r, "ERROR: cannot use talairach with surface mapping"));
    }
    if o.useprojabs && o.useprojfrac {
        return Err(fail(
            r,
            "ERROR: cannot use absolute and fractional projection",
        ));
    }
    if (o.useprojabs || o.useprojfrac) && regmethod != "surface" {
        return Err(fail(
            r,
            "ERROR: must use surface regmethod with absolute or fractional projection",
        ));
    }
    if o.srcsurfreg.is_none() {
        o.srcsurfreg = Some(o.surfreg.clone());
    }
    if o.trgsurfreg.is_none() {
        o.trgsurfreg = Some(o.surfreg.clone());
    }
    if o.xfm_file.is_some() && o.reg_file.is_some() {
        return Err(fail_out(r, "ERROR: cannot --xfm and --reg"));
    }
    Ok(())
}

/// A C string argument of `printf("%s")`: `(null)` for a null pointer.
pub fn cs(s: &Option<String>) -> &str {
    s.as_deref().unwrap_or("(null)")
}

/// `%g` of a `double`.
pub fn fg(x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double("%g", x).unwrap_or_default()
}

/// `dump_options(stdout)`.
pub fn dump_options(r: &mut Run, o: &Options) {
    let out = &mut *r.out;
    let _ = writeln!(out, "srclabel = {}", cs(&o.srclabelfile));
    let _ = writeln!(out, "srcsubject = {}", cs(&o.srcsubject));
    let _ = writeln!(out, "trgsubject = {}", cs(&o.trgsubject));
    let _ = writeln!(out, "trglabel = {}", cs(&o.trglabelfile));
    let _ = writeln!(out, "regmethod = {}", cs(&o.regmethod));
    let _ = writeln!(out);
    if o.regmethod.as_deref() == Some("surface") {
        let _ = writeln!(out, "srchemi = {}", cs(&o.srchemi));
        let _ = writeln!(out, "trghemi = {}", cs(&o.trghemi));
        let _ = writeln!(out, "trgsurface = {}", o.trgsurface);
        match &o.srcsurfregfile {
            None => {
                let _ = writeln!(out, "srcsurfreg = {}", cs(&o.srcsurfreg));
            }
            Some(f) => {
                let _ = writeln!(out, "srcsurfregfile = {f}");
            }
        }
        match &o.trgsurfregfile {
            None => {
                let _ = writeln!(out, "trgsurfreg = {}", cs(&o.trgsurfreg));
            }
            Some(f) => {
                let _ = writeln!(out, "trgsurfregfile = {f}");
            }
        }
    }
    if o.srcsubject.as_deref() == Some("ico") {
        let _ = writeln!(out, "srcicoorder = {}", o.srcicoorder);
    }
    if o.trgsubject.as_deref() == Some("ico") {
        let _ = writeln!(out, "trgicoorder = {}", o.trgicoorder);
    }
    let _ = writeln!(out, "usehash = {}", i32::from(o.usehash));
    if let Some(f) = &o.srcmaskfile {
        let _ = writeln!(out, "srcmask {f}, {} ", cs(&o.srcmaskfmt));
        let _ = writeln!(
            out,
            "srcmaskthresh {} {}",
            fg(f64::from(o.srcmaskthresh)),
            o.srcmasksign
        );
        let _ = writeln!(out, "srcmaskframe {}", o.srcmaskframe);
    }
    let _ = writeln!(
        out,
        "Use ProjAbs  = {}, {}",
        i32::from(o.useprojabs),
        fg(f64::from(o.projabs))
    );
    let _ = writeln!(
        out,
        "Use ProjFrac = {}, {}",
        i32::from(o.useprojfrac),
        fg(f64::from(o.projfrac))
    );
    let _ = writeln!(out, "DoPaint {}", i32::from(o.do_paint));
    if o.do_paint {
        let _ = writeln!(
            out,
            "PaintMax {}",
            larmorx_freesurfer_core::cstd::format_double("%lf", o.paint_max).unwrap_or_default()
        );
    }
    let _ = writeln!(out);
}

/// `print_usage()`'s text after its first line.
pub const USAGE: &str = "\n   --srclabel     input label file \n   --trglabel     output label file \n\n   --erode  N     erode the label N times before writing\n   --open   N     open the label N times before writing\n   --close  N     close the label N times before writing\n   --dilate N    dilate the label N times before writing\n   --ring   N    dilate the label N times then remove the original before writing\n   --srcsubject   source subject\n   --trgsubject   target subject\n   --s subject : use for both target and source\n\n   --outmask      maskfile : save output label as a binary mask (surf only)\n   --outstat      statfile : save output label stat as a mask (surf only)\n   --sample       output subject surface : sample label onto surface \n\n   --regmethod    registration method (surface, volume) \n   --usepathfiles read from and write to a path file\n\n   --hemi        hemisphere (lh or rh) (with surface)\n   --srchemi     hemisphere (lh or rh) (with surface)\n   --trghemi     hemisphere (lh or rh) (with surface)\n   --srcicoorder when srcsubject=ico\n   --trgicoorder when trgsubject=ico\n   --direct <src annot> <trg annot>     use the [xyz] coords for src and trg surfaces to do direct lookup\n   --trgsurf     get xyz from this surface (white)\n   --surfreg     surface registration (sphere.reg)  \n   --srcsurfreg  source surface registration (sphere.reg)\n   --trgsurfreg  target surface registration (sphere.reg)\n   --srcsurfreg-file  specify full path to source reg\n   --trgsurfreg-file  specify full path to source reg\n\n   --paint dmax surfname : map to closest vertex on source surfname if d < dmax\n   --dmindmin overlayfile : bin mask with vertex of closest label point when painting\n   --baryfill surf surflabel delta outlabel\n   --label-cortex surface aseg KeepHipAmyg01 outlabel : create a label like ?h.cortex.label <entowm.mgz>\n   --surf-label2mask label surf mask : stand-alone way to convert a label to a binary mask\n   --annot-fill-holes surf inannot outannot : stand-alone option to fill holes in the annot/parc overlay segmentation\n\n   --srcmask     surfvalfile thresh <format>\n   --srcmasksign sign (<abs>,pos,neg)\n   --srcmaskframe 0-based frame number <0>\n\n   --xfm xfmfile : use xfm instead of computing tal xfm\n   --reg regfile : use register.dat file instead of computing tal xfm\n   --xfm-invert : invert xfm, or reg \n\n   --projabs  dist project dist mm along surf normal\n   --projfrac frac project frac of thickness along surf normal\n\n   --sd subjectsdir : default is to use env SUBJECTS_DIR\n   --nohash : don't use hash table when regmethod is surface\n   --norevmap : don't use reverse mapping regmethod is surface\n   --to-scanner template : convert coords to scanner RAS (if needed) prior \n       to other operations. template is the MRI volume that the label was created on\n   --to-tkr template : convert coords to tkregister RAS (if needed) prior \n       to other operations. template is the MRI volume that the label was created on\n   --scanner : set output coordinate type to scanner\n       NOTE: --scanner does nothing more than change a string in the label file\n\n";

/// `print_help()`'s text after the usage.
pub const HELP: &str = "  Purpose: Converts a label in one subject's space to a label\n  in another subject's space using either talairach or spherical\n  as an intermediate registration space. \n\n  If a source mask is used, then the input label must have been\n  created from a surface (ie, the vertex numbers are valid). The \n  format can be anything supported by mri_convert or curv or paint.\n  Vertices in the source label that do not meet threshold in the\n  mask will be removed from the label. See Example 2.\n\n  Example 1: If you have a label from subject fred called\n    broca-fred.label defined on fred's left hemispherical \n    surface and you want to convert it to sally's surface, then\n\n    mri_label2label --srclabel broca-fred.label  --srcsubject fred \n                    --trglabel broca-sally.label --trgsubject sally\n                    --regmethod surface --hemi lh\n\n    This will map from fred to sally using sphere.reg. The registration\n    surface can be changed with --surfreg.\n\n  Example 2: Same as Example 1 but with a mask\n\n    mri_label2label --srclabel broca-fred.label  --srcsubject fred \n                    --trglabel broca-sally.label --trgsubject sally\n                    --regmethod surface --hemi lh\n                    --srcmask  fred-omnibus-sig 2 bfloat\n\n    This will load the bfloat data from fred-omnibus-sig and create\n    a mask by thresholding the first frame absolute values at 2.\n    To change it to only the positive values of the 3rd frame, add\n         --srcmasksign pos --srcmaskframe 2   \n\n\n  Example 3: You could also do the same mapping using talairach \n    space as an intermediate:\n\n    mri_label2label --srclabel broca-fred.label  --srcsubject fred \n                    --trglabel broca-sally.label --trgsubject sally\n                    --regmethod volume\n\n    Note that no hemisphere is specified with --regmethod volume.\n\n  Example 4: You have a label in the volume and you want to find \n  the closest surface vertices:\n\n   mri_label2label --srclabel your.volume.label --s subject \n     --trglabel lh.your.volume.on-pial.label --hemi lh --paint 30 pial\n     --trgsurf pial\n  This keeps the label on a single subject (but could also map to \n  another subject). The label is mapped to vertices on the pial surface\n  that are within 30mm of the label point. The xyz of the output label\n  takes the coordinates of the pial surface (--trgsurf pial).\n\n  Notes:\n\n  1. A label can be converted to/from talairach space by specifying\n     the target/source subject as 'talairach'.\n  2. A label can be converted to/from the icosahedron by specifying\n     the target/source subject as 'ico'. When the source or target\n     subject is specified as 'ico', then the order of the icosahedron\n     must be specified with --srcicoorder/--trgicoorder.\n  3. When the surface registration method is used, the xyz coordinates\n     in the target label file are derived from the xyz coordinates\n     from the target subject's white surface. This can be changed\n     using the --trgsurf option.\n  4. When the volume registration method is used, the xyz coordinates\n     in the target label file are computed as xyzTrg = inv(Ttrg)*Tsrc*xyzSrc\n     where Tsrc is the talairach transform in \n     srcsubject/mri/transforms/talairach.xfm, and where Ttrg is the talairach \n     transform in trgsubject/mri/transforms/talairach.xfm.\n  5. The registration surfaces are rescaled to a radius of 100 (including \n     the ico)\n  6. Projections along the surface normal can be either negative or\n     positive, but can only be used with surface registration method.\n\nBUGS:\n\nWhen using volume registration method, you cannot specify the SUBJECTS_DIR\non the command-line.\n\n";
