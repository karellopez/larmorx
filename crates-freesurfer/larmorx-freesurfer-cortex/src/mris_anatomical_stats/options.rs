// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_anatomical_stats`' command line (`get_option`, `print_usage`, `print_help`,
//! `print_version`; `mris_anatomical_stats.cpp` 1087-1319): the options with a name of their own
//! (without case), then the others by their first letter. A text value missing at the end of the
//! arguments is `(null)` in the option's message and the run ends with the help, for want of
//! arguments; a missing number crashes (FS-1635).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1635, FS_1640};
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::label::{Label, label_read};

use super::main::{NAME, STRLEN};
use crate::program::{Run, missing_value};

/// `mris_anatomical_stats.help.xml`, the text `print_help` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_anatomical_stats.help.xml");

/// The program's options (its globals); a text option given without its value is `None` inside.
pub struct Options {
    /// `-i`.
    pub range: Option<(f32, f32)>,
    /// `-l`, `-a`.
    pub label: Option<String>,
    pub annotation: Option<String>,
    /// `-t`: the thickness file.
    pub thickness: String,
    /// `-h`: the histogram's file.
    pub histogram: Option<String>,
    /// `-m`: the volume it is of.
    pub volume: String,
    pub noheader: bool,
    /// `-log`.
    pub log: Option<String>,
    /// `-b`.
    pub tabular: bool,
    /// `-sdir`.
    pub sdir: Option<String>,
    /// `-mgz` (the default) or `-COR`.
    pub mgz: bool,
    /// `-f`, `-c`: the table's file, the colour table's.
    pub table: Option<String>,
    pub ctab: Option<String>,
    pub nsmooth: i32,
    pub white: String,
    pub pial: String,
    /// `-cortex`'s label.
    pub cortex: Option<Label>,
    pub crosscheck: bool,
    /// `-noglobal` unsets it.
    pub global: bool,
    /// `-th3` (the default) or `-no-th3`.
    pub th3: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            range: None,
            label: None,
            annotation: None,
            thickness: "thickness".to_owned(),
            histogram: None,
            volume: "T1".to_owned(),
            noheader: false,
            log: None,
            tabular: false,
            sdir: None,
            mgz: true,
            table: None,
            ctab: None,
            nsmooth: 0,
            white: "white".to_owned(),
            pial: "pial".to_owned(),
            cortex: None,
            crosscheck: false,
            global: true,
            th3: true,
        }
    }
}

/// `print_help()`: the help (`outputHelpXml`) on standard output, status 1.
pub fn print_help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// `strcpy(sdir, s)` into 1,024 bytes: FS-1640, FreeSurfer's checked copy aborts on a longer one;
/// by default the whole name is kept.
pub fn subjects_dir(g: &mut Globals, r: &mut Run, s: &str) -> Result<String, Fatal> {
    if s.len() >= STRLEN {
        g.notices.add(
            &FS_1640,
            format!("{NAME}: a subjects folder of {} bytes, {STRLEN} or more, is kept whole (FreeSurfer aborts)", s.len()),
        );
        if g.notices.reproduce() {
            return Err(r.overflow());
        }
    }
    Ok(s.to_owned())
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
    // a text value, `(null)` when it is missing
    let text = rest.get(1).map_or("(null)", String::as_str);
    let number = |g: &mut Globals, r: &mut Run, k: usize| match rest.get(k) {
        Some(v) => Ok(v.as_bytes()),
        None => Err(missing_value(
            g,
            r,
            &FS_1635,
            NAME,
            &rest[0],
            if k == 1 { "a value" } else { "two values" },
        )),
    };
    if is(g, "-help") || is(g, "-usage") {
        return Err(print_help(g, r));
    }
    if is(g, "-version") {
        let _ = writeln!(r.err, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is(g, "suffix") {
        // (`std::cerr`: the standard output flushed first)
        let _ = r.out.flush();
        log::warning(
            r.err,
            "the --suffix flag has been removed. Brain volume stats will be computed normally",
        );
        return Ok(1);
    }
    if is(g, "log") {
        o.log = rest.get(1).cloned();
        let _ = writeln!(r.err, "outputting results to {text}...");
        return Ok(1);
    }
    if is(g, "nsmooth") {
        o.nsmooth = atoi(number(g, r, 1)?);
        let _ = writeln!(
            r.out,
            "Smooth thickness by {} steps before using it ",
            o.nsmooth
        );
        return Ok(1);
    }
    if is(g, "noheader") {
        o.noheader = true;
        let _ = writeln!(r.out, "suppressing printing of headers to log file");
        return Ok(0);
    }
    if is(g, "white") {
        o.white = text.to_owned();
        let _ = writeln!(r.out, "using {text} as white matter surface name");
        return Ok(1);
    }
    if is(g, "pial") {
        o.pial = text.to_owned();
        let _ = writeln!(r.out, "using {text} as pial matter surface name");
        return Ok(1);
    }
    if is(g, "sdir") {
        number(g, r, 1)?;
        let s = subjects_dir(g, r, text)?;
        let _ = writeln!(r.out, "using  {s} as  SUBJECTS_DIR...");
        if s.len() + "SUBJECTS_DIR=".len() >= STRLEN {
            let _ = r.out.flush();
            let _ = writeln!(r.err, "get_option: Truncation on line 1171");
        }
        o.sdir = Some(s);
        return Ok(1);
    }
    if is(g, "mgz") {
        o.mgz = true;
        let _ = writeln!(r.out, "INFO: assuming MGZ format for volumes.");
        return Ok(0);
    }
    if is(g, "COR") {
        o.mgz = false;
        let _ = writeln!(r.out, "INFO: assuming COR format for volumes.");
        return Ok(0);
    }
    if is(g, "cortex") {
        number(g, r, 1)?;
        o.cortex = label_read(g, r.env, r.out, r.err, r.dir, None, text)?;
        if o.cortex.is_none() {
            log::error_exit(g, r.err, ERROR_NOFILE, "")?;
        }
        let _ = writeln!(
            r.out,
            "INFO: using {text} as mask to calc cortex NumVert, SurfArea and MeanThickness."
        );
        return Ok(1);
    }
    if is(g, "crosscheck") {
        o.crosscheck = true;
        let _ = writeln!(
            r.out,
            "INFO: will cross-check cortex NumVert and SurfArea with sum of all annotation structures."
        );
        return Ok(0);
    }
    if is(g, "noglobal") {
        o.global = false;
        let _ = writeln!(r.out, "INFO: not computing global stats");
        return Ok(0);
    }
    if is(g, "th3") {
        o.th3 = true;
        let _ = writeln!(r.out, "INFO: using TH3 volume calc");
        return Ok(0);
    }
    if is(g, "no-th3") {
        o.th3 = false;
        let _ = writeln!(
            r.out,
            "INFO: NOT using TH3 volume calc (unless you passed it a TH3 volume)"
        );
        return Ok(0);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'T') => {
            o.thickness = text.to_owned();
            let _ = writeln!(r.err, "using thickness file {text}.");
            Ok(1)
        }
        Some(b'L') => {
            o.label = rest.get(1).cloned();
            let _ = writeln!(r.err, "limiting computations to label {text}.");
            Ok(1)
        }
        Some(b'M') => {
            o.volume = text.to_owned();
            let _ = writeln!(
                r.err,
                "computing histograms on intensity values from {text}..."
            );
            Ok(1)
        }
        Some(b'H') => {
            o.histogram = Some(text.to_owned());
            let _ = writeln!(
                r.err,
                "writing histograms of intensity distributions to {text}..."
            );
            Ok(1)
        }
        Some(b'V') => {
            g.gdiag_no = atoi(number(g, r, 1)?);
            Ok(1)
        }
        Some(b'A') => {
            o.annotation = rest.get(1).cloned();
            let _ = writeln!(r.err, "computing statistics for each annotation in {text}.");
            Ok(1)
        }
        Some(b'C') => {
            o.ctab = rest.get(1).cloned();
            Ok(1)
        }
        Some(b'I') => {
            let low = atof(number(g, r, 1)?) as f32;
            let high = atof(number(g, r, 2)?) as f32;
            o.range = Some((low, high));
            let _ = writeln!(
                r.err,
                "only considering thicknesses in the range [{},{}].",
                cfmt::f(f64::from(low), 1),
                cfmt::f(f64::from(high), 1)
            );
            Ok(2)
        }
        Some(b'B') => {
            o.tabular = true;
            Ok(0)
        }
        Some(b'F') => {
            o.table = rest.get(1).cloned();
            Ok(1)
        }
        Some(b'?') | Some(b'U') => {
            // (the run goes on)
            let _ = writeln!(
                r.err,
                "usage: {} [options] <subject name> <hemi> [<surface name>]",
                g.progname
            );
            Ok(0)
        }
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}
