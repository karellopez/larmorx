// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature_stats`' command line (`get_option`, `print_usage`, `print_help`,
//! `print_version`; `mris_curvature_stats.cpp` 2433-2612, 2797-3372): the long options by their
//! whole name (without case), then the others by their first letter (`-help` is `-h`); a long
//! option FreeSurfer does not know is passed over in silence. Each option prints what it sets on
//! standard error in two columns (`cprints`, `cprintd`, `cprintf`).

use std::io::Write;

use larmorx_core::defects::{FS_1623, FS_1632, FS_1633};
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_surf::basemisc::{cprintd, cprintf, cprints};

use super::main::{NAME, STRBUF};
use crate::program::{Run, missing_value};

/// `print_help`'s text (standard output, status 1).
const HELP: &str = include_str!("help.txt");

/// The program's options (its globals).
#[derive(Default)]
pub struct Options {
    /// `--lowPassFilter`, `--highPassFilter`: bounds on the curvature's magnitude.
    pub low: Option<f32>,
    pub high: Option<f32>,
    /// `--lowPassFilterGaussian`, `--highPassFilterGaussian`: bounds on the Gaussian curvature's.
    pub low_k: Option<f32>,
    pub high_k: Option<f32>,
    /// `--regionalPercentages`.
    pub regional: bool,
    pub shape_index: bool,
    pub area_normalize: bool,
    pub area_weigh: bool,
    pub area_normalize_frac: bool,
    pub area_weigh_frac: bool,
    /// `--postScale`.
    pub post_scale: Option<f32>,
    /// `--filterLabel`: the label file of the vertices counted first.
    pub filter_label: Option<String>,
    /// `--continuous` (FreeSurfer's second fundamental form instead of the discrete curvatures).
    pub continuous: bool,
    pub write_curvatures: bool,
    pub signed_principals: bool,
    /// `-o`: the output files' stem.
    pub output: Option<String>,
    /// `-F`: the surface (`smoothwm` when never given).
    pub surface: Option<String>,
    /// `-l`.
    pub label: Option<String>,
    /// `-a`.
    pub navgs: i32,
    /// `-c`, `-d`, `-e`.
    pub scale: Option<f64>,
    pub scale_min: Option<f64>,
    pub scale_max: Option<f64>,
    /// `-G`.
    pub gaussian: bool,
    /// `-h` or `-p`: the number of bins and whether the counts are fractions.
    pub histogram: Option<i32>,
    pub percent: bool,
    /// `-m` (and with `-h`, `-p`).
    pub min_max: bool,
    /// `-b`, `-i`, `-j`.
    pub bin_size: Option<f64>,
    pub hist_start: Option<f32>,
    pub hist_end: Option<f32>,
    /// `-z`.
    pub zero_vertex: Option<i32>,
    /// `-q`.
    pub max_ulps: Option<i32>,
    /// `-n`.
    pub normalize: bool,
}

impl Options {
    /// `Gb_filter`: any of the four filters.
    pub fn filter(&self) -> bool {
        self.low.is_some() || self.high.is_some() || self.low_k.is_some() || self.high_k.is_some()
    }

    /// The surface's name.
    pub fn surf_name(&self) -> &str {
        match self.surface.as_deref() {
            None | Some("-x") => "smoothwm",
            Some(s) => s,
        }
    }

    /// `Gpch_calc`: how the principal curvatures are computed.
    pub fn calculation(&self) -> &'static str {
        if self.continuous {
            "2nd order form"
        } else {
            "discrete"
        }
    }
}

/// `print_help`: the help on standard output, status 1.
pub fn print_usage(r: &mut Run) -> Fatal {
    let _ = r.out.write_all(HELP.as_bytes());
    Fatal::Exit(1)
}

/// A name FreeSurfer copies into a buffer of 65,536 bytes (`checked`: with glibc's check).
/// FS-1632: a longer one is kept whole by default; `reproduce` ends as the copy does.
pub fn name_fits(g: &mut Globals, r: &mut Run, what: &str, len: usize) -> Result<(), Fatal> {
    if len < STRBUF {
        return Ok(());
    }
    g.notices.add(
        &FS_1632,
        format!("{NAME}: {what} of {len} bytes, {STRBUF} or more, is kept whole (FreeSurfer writes past its buffer)"),
    );
    if g.notices.reproduce() {
        return Err(r.overflow());
    }
    Ok(())
}

/// The value of the option `rest[0]`, or FS-1623's end; `left` is what FreeSurfer has printed of
/// its column before it crashes.
fn value<'s>(
    g: &mut Globals,
    r: &mut Run,
    rest: &'s [String],
    what: &str,
    left: &str,
) -> Result<&'s str, Fatal> {
    if let Some(v) = rest.get(1) {
        return Ok(v);
    }
    if g.notices.reproduce() && !left.is_empty() {
        let _ = write!(r.err, "{left:>50}");
    }
    Err(missing_value(g, r, &FS_1623, NAME, &rest[0], what))
}

/// `get_option(argc, argv)` on `rest` (`argv[1]` and what follows): the arguments it takes after
/// its own.
pub fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = rest[0][1..].to_owned();
    let is = |g: &mut Globals, n: &str| stricmp(g, &option, n) == 0;
    // the filters' bounds and the later scale: a number, printed as it is kept
    type Field = fn(&mut Options) -> &mut Option<f32>;
    let numbers: [(&str, &str, Field); 5] = [
        (
            "-lowPassFilter",
            "Setting rectified low pass filter to",
            |o| &mut o.low,
        ),
        (
            "-lowPassFilterGaussian",
            "Setting rectified low pass Gaussian filter",
            |o| &mut o.low_k,
        ),
        (
            "-highPassFilterGaussian",
            "Setting rectified high pass Gaussian filter",
            |o| &mut o.high_k,
        ),
        (
            "-highPassFilter",
            "Setting rectified high pass filter",
            |o| &mut o.high,
        ),
        ("-postScale", "Setting post scale factor", |o| {
            &mut o.post_scale
        }),
    ];
    for (name, text, field) in numbers {
        if is(g, name) {
            let v = atof(value(g, r, rest, "a number", "")?.as_bytes()) as f32;
            *field(o) = Some(v);
            cprintf(r.err, text.as_bytes(), v);
            return Ok(1);
        }
    }
    if is(g, "-filterLabel") {
        let v = value(g, r, rest, "a label file", "")?;
        name_fits(g, r, "a label file's name", v.len())?;
        o.filter_label = Some(v.to_owned());
        cprints(g, r.err, b"Filter hits saved to ", v.as_bytes())?;
        return Ok(1);
    }
    type Flag = fn(&mut Options);
    let flags: [(&str, &str, Flag); 10] = [
        (
            "-regionalPercentages",
            "Toggling regional percentages",
            |o| o.regional = true,
        ),
        ("-shapeIndex", "Toggling shape index map on", |o| {
            o.shape_index = true
        }),
        (
            "-vertexAreaNormalize",
            "Toggling vertex area normalize on",
            |o| o.area_normalize = true,
        ),
        (
            "-vertexAreaWeigh",
            "Toggling vertex area weighing on",
            |o| o.area_weigh = true,
        ),
        (
            "-vertexAreaNormalizeFrac",
            "Toggling fractional vertex area normalize on",
            |o| o.area_normalize_frac = true,
        ),
        (
            "-vertexAreaWeighFrac",
            "Toggling fractional vertex area weighing on",
            |o| o.area_weigh_frac = true,
        ),
        ("-discrete", "Using discrete curvature calculations", |o| {
            o.continuous = false
        }),
        (
            "-continuous",
            "Using continuous curvature calculations",
            |o| o.continuous = true,
        ),
        (
            "-writeCurvatureFiles",
            "Toggling save flag on curvature files",
            |o| o.write_curvatures = true,
        ),
        (
            "-signedPrincipals",
            "Toggling 'signedPrincipals' flag ON",
            |o| o.signed_principals = true,
        ),
    ];
    for (name, text, set) in flags {
        if is(g, name) {
            set(o);
            cprints(g, r.err, text.as_bytes(), b"ok")?;
            return Ok(0);
        }
    }
    letter(g, r, o, rest, option.bytes().next().unwrap_or(0))
}

/// `get_option`'s `switch (toupper(*option))`.
fn letter(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
    c: u8,
) -> Result<usize, Fatal> {
    let number = "a number";
    match c.to_ascii_uppercase() {
        b'O' => {
            let left = "Outputting results using filestem";
            let v = value(g, r, rest, "a file stem", left)?;
            o.output = Some(v.to_owned());
            o.write_curvatures = true;
            cprints(g, r.err, left.as_bytes(), v.as_bytes())?;
            cprints(g, r.err, b"Toggling save flag on curvature files", b"ok")?;
            Ok(1)
        }
        b'F' => {
            let v = value(g, r, rest, "a surface", "")?;
            name_fits(g, r, "a surface's name", v.len())?;
            o.surface = Some(v.to_owned());
            Ok(1)
        }
        b'L' => {
            let v = value(g, r, rest, "a label", "Using label")?;
            o.label = Some(v.to_owned());
            cprints(g, r.err, b"Using label", v.as_bytes())?;
            Ok(1)
        }
        b'A' => {
            o.navgs = atoi(value(g, r, rest, number, "")?.as_bytes());
            cprintd(r.err, b"Averaging curvature times", o.navgs);
            Ok(1)
        }
        b'C' => {
            let v = atof(value(g, r, rest, number, "")?.as_bytes());
            o.scale = Some(v);
            cprintf(r.err, b"Setting raw scale factor", v as f32);
            Ok(1)
        }
        b'D' => {
            let v = atof(value(g, r, rest, number, "")?.as_bytes());
            o.scale_min = Some(v);
            cprintf(r.err, b"Setting scale min factor", v as f32);
            Ok(1)
        }
        b'E' => {
            let v = atof(value(g, r, rest, number, "")?.as_bytes());
            o.scale_max = Some(v);
            cprintf(r.err, b"Setting scale max factor", v as f32);
            Ok(1)
        }
        b'G' => {
            o.gaussian = true;
            Ok(0)
        }
        b'S' => {
            // (`-s`'s condition is printed and never used)
            let n = atoi(value(g, r, rest, number, "")?.as_bytes());
            cprintd(r.err, b"Setting out summary statistics as condition", n);
            Ok(1)
        }
        b'H' => {
            if rest.len() == 1 {
                return Err(print_usage(r));
            }
            let n = atoi(rest[1].as_bytes());
            o.histogram = Some(n);
            o.percent = false;
            o.min_max = true;
            cprintf(r.err, b"Setting curvature histogram bins", n as f32);
            if n <= 0 {
                invalid_bins(g, r)?;
            }
            Ok(1)
        }
        b'P' => {
            let n = atoi(value(g, r, rest, "a number of bins", "")?.as_bytes());
            o.histogram = Some(n);
            o.percent = true;
            o.min_max = true;
            cprintd(r.err, b"Creating percentage curvature histogram bins", n);
            if n <= 0 {
                // FS-1633: `-h` refuses such a number, `-p` goes on to a histogram without bins
                g.notices.add(
                    &FS_1633,
                    format!("{NAME}: -p {n}: FreeSurfer reports a histogram without bins"),
                );
                if !g.notices.reproduce() {
                    invalid_bins(g, r)?;
                }
            }
            Ok(1)
        }
        b'B' => {
            let v = atof(value(g, r, rest, number, "")?.as_bytes());
            o.bin_size = Some(v);
            cprintf(r.err, b"Setting curvature histogram binSize", v as f32);
            Ok(1)
        }
        b'I' => {
            let v = atof(value(g, r, rest, number, "")?.as_bytes()) as f32;
            o.hist_start = Some(v);
            cprintf(r.err, b"Setting histogram start point", v);
            Ok(1)
        }
        b'J' => {
            let v = atof(value(g, r, rest, number, "")?.as_bytes()) as f32;
            o.hist_end = Some(v);
            cprintf(r.err, b"Setting histogram end point", v);
            Ok(1)
        }
        b'Z' => {
            let v = atoi(value(g, r, rest, "a vertex number", "")?.as_bytes());
            o.zero_vertex = Some(v);
            cprintd(r.err, b"Setting zero vertex index", v);
            Ok(1)
        }
        b'Q' => {
            let v = atoi(value(g, r, rest, number, "")?.as_bytes());
            o.max_ulps = Some(v);
            cprintd(r.err, b"Setting maxUlps", v);
            Ok(1)
        }
        b'N' => {
            o.normalize = true;
            cprints(g, r.err, b"Setting normalisation", b"ON")?;
            Ok(0)
        }
        b'M' => {
            o.min_max = true;
            Ok(0)
        }
        b'V' => {
            let _ = writeln!(r.err, "{}", get_version());
            Err(Fatal::Exit(1))
        }
        b'?' | b'U' => Err(print_usage(r)),
        b'-' => Ok(0),
        _ => {
            let _ = writeln!(
                r.err,
                "Unknown option '{}'. Looking for help? Use '-u' instead.",
                rest[0]
            );
            Err(Fatal::Exit(1))
        }
    }
}

/// `ErrorExit(ERROR_BADPARM, "%s: Invalid bin number.\n")`.
pub fn invalid_bins(g: &mut Globals, r: &mut Run) -> Result<(), Fatal> {
    let m = format!("{}: Invalid bin number.\n", g.progname);
    log::error_exit(g, r.err, ERROR_BADPARM, &m)
}
