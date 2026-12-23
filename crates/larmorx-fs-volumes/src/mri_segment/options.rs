// SPDX-License-Identifier: Apache-2.0
//! `mri_segment`'s command line (`specs/mri_segment.md` §1): the options, done and told as they are
//! read.

use larmorx_core::cscan::{sscanf_f32, sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1219, FS_1220, FS_1229};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::maths::histo::DIAG_WRITE;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::{DIAG_VERBOSE, codes};
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::{Process, Stop};

use super::PROGRAM;
use crate::input::Reader;
use crate::text::{doubles, floats};

/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

/// `-seg`'s segmentation and how its statistics are taken.
#[derive(Clone)]
pub(super) struct Labels {
    pub file: Vec<u8>,
    pub quantiles: [f64; 2],
    pub dilations: [i32; 2],
}

/// The command line's settings.
pub(super) struct Options {
    /// The scan is MGH's MP-RAGE.
    pub mprage: bool,
    pub gray_hi: Option<f32>,
    pub gray_low: f32,
    pub wm_low: Option<f32>,
    /// `gray_hi` and `wm_low` come from their own options (not from a scan type's).
    pub gray_hi_given: bool,
    pub wm_low_given: bool,
    pub wm_hi: f32,
    pub low_factor: f32,
    pub statistics: bool,
    pub log: bool,
    pub log_file: Vec<u8>,
    pub keep: bool,
    pub strands: i32,
    pub thicken: i32,
    pub thickness: i32,
    pub remove_strands: bool,
    pub ganglia: bool,
    pub ventricles: bool,
    pub labels: Option<Labels>,
    pub plane: i32,
    pub length: f32,
    pub mask: Option<Mri>,
    pub window: i32,
    pub window_mm: f64,
    pub blur: f32,
    pub passes: i32,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            mprage: false,
            gray_hi: None,
            gray_low: 30.0,
            wm_low: None,
            gray_hi_given: false,
            wm_low_given: false,
            wm_hi: 125.0,
            low_factor: 0.0,
            statistics: true,
            log: true,
            log_file: b"segment.dat".to_vec(),
            keep: false,
            strands: 20,
            thicken: 1,
            thickness: 4,
            remove_strands: true,
            ganglia: false,
            ventricles: false,
            labels: None,
            plane: 5,
            length: 3.0,
            mask: None,
            window: 11,
            window_mm: 0.0,
            blur: 0.25,
            passes: 1,
        }
    }
}

#[derive(Clone, Copy)]
enum Act {
    Version,
    Help,
    Mprage,
    DarkGrey,
    KeepStrands,
    /// A slope that nothing uses, by its name.
    Slope(&'static str),
    DebugVoxel,
    Statistics,
    NoStatistics,
    Log,
    Keep,
    GrayHi,
    GrayLow,
    WhiteLow,
    WhiteHi,
    LowFactor,
    Strands,
    Thicken,
    ThickenOnly,
    Ganglia,
    Ventricles,
    LogFile,
    Labels,
    Plane,
    Mask,
    Length,
    WindowMm,
    Diagnosed,
    Write,
    Verbose,
    Blur,
    Passes,
    Thickness,
    Nothing,
    Threshold,
    Number,
    Window,
}

/// The options known in any case, in FreeSurfer's order, and how many values each takes.
const NAMES: &[(&str, Act, usize)] = &[
    ("-version", Act::Version, 0),
    ("-help", Act::Help, 0),
    ("-usage", Act::Help, 0),
    ("MGH_MPRAGE", Act::Mprage, 0),
    ("MPRAGE", Act::Mprage, 0),
    ("WASHU_MPRAGE", Act::DarkGrey, 0),
    ("no1d_remove", Act::KeepStrands, 0),
    ("slope", Act::Slope("slope"), 1),
    ("pslope", Act::Slope("pslope"), 1),
    ("nslope", Act::Slope("nslope"), 1),
    ("debug_voxel", Act::DebugVoxel, 3),
    ("auto", Act::Statistics, 0),
    ("noauto", Act::NoStatistics, 0),
    ("log", Act::Log, 0),
    ("keep", Act::Keep, 0),
    ("ghi", Act::GrayHi, 1),
    ("gray_hi", Act::GrayHi, 1),
    ("glo", Act::GrayLow, 1),
    ("gray_low", Act::GrayLow, 1),
    ("wlo", Act::WhiteLow, 1),
    ("wm_low", Act::WhiteLow, 1),
    ("whi", Act::WhiteHi, 1),
    ("wm_hi", Act::WhiteHi, 1),
    ("wm_low_factor", Act::LowFactor, 1),
    ("nseg", Act::Strands, 1),
    ("thicken", Act::Thicken, 1),
    ("thickenonly", Act::ThickenOnly, 0),
    ("fillbg", Act::Ganglia, 0),
    ("fill_bg", Act::Ganglia, 0),
    ("fillv", Act::Ventricles, 0),
    ("fill_ventricles", Act::Ventricles, 0),
    ("dat", Act::LogFile, 1),
    ("seg", Act::Labels, 5),
];

/// Those known as they are written.
const EXACT: &[(&str, Act, usize)] = &[
    ("polvwsize", Act::Plane, 1),
    ("min-wm-mask", Act::Mask, 1),
    ("polvlen", Act::Length, 1),
    ("wsizemm", Act::WindowMm, 1),
    ("diagno", Act::Diagnosed, 1),
    ("diag_no", Act::Diagnosed, 1),
    ("diag-write", Act::Write, 0),
    ("diag-verbose", Act::Verbose, 0),
];

/// Those known by their first letter.
const LETTERS: &[(u8, Act, usize)] = &[
    (b'B', Act::Blur, 1),
    (b'N', Act::Passes, 1),
    (b'T', Act::Thickness, 1),
    (b'V', Act::Nothing, 0),
    (b'P', Act::Threshold, 1),
    (b'X', Act::Number, 1),
    (b'W', Act::Window, 1),
    (b'?', Act::Help, 0),
    (b'H', Act::Help, 0),
    (b'U', Act::Help, 0),
];

/// The help, and the end of the program.
fn help(p: &mut Process, status: i32) -> Stop {
    p.put_out(include_bytes!("help.txt"));
    Stop::Exit(status)
}

/// §1: the options, done as they are read, and the arguments after them.
pub(super) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        let letter = name.first().map(u8::to_ascii_uppercase);
        let found = (NAMES.iter())
            .find(|(known, ..)| stricmp(name, known.as_bytes()) == 0)
            .or_else(|| EXACT.iter().find(|(known, ..)| name == known.as_bytes()))
            .map(|&(_, act, n)| (act, n));
        let by_letter = || LETTERS.iter().find(|&&(l, ..)| Some(l) == letter);
        let Some((act, n)) = found.or_else(|| by_letter().map(|&(_, act, n)| (act, n))) else {
            p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
            return Err(help(p, 1));
        };
        let values = &after[..n.min(after.len())];
        rest = &after[values.len()..];
        if values.len() < n && !kept_without(act, values.len()) {
            if p.mode().reproduce() {
                p.note(&FS_1219, "FreeSurfer's crash");
                return Err(CRASHED);
            }
            p.note(&FS_1219, "an error and the help");
            let needs = format!(" needs {n} value(s)\n");
            let text = [PROGRAM.as_bytes(), b": option ", arg, needs.as_bytes()];
            p.put_err(&text.concat());
            return Err(help(p, 1));
        }
        option(p, &mut o, act, name, values)?;
    }
    Ok((o, rest))
}

/// Whether FreeSurfer goes on from an option with so few of its values.
fn kept_without(act: Act, given: usize) -> bool {
    matches!(act, Act::LogFile | Act::Blur) || matches!(act, Act::Labels) && given == 0
}

fn option(
    p: &mut Process,
    o: &mut Options,
    act: Act,
    name: &[u8],
    values: &[Vec<u8>],
) -> Result<(), Stop> {
    let whole = |k: usize| atoi(&values[k]);
    let single = |k: usize| narrow(atof(&values[k]));
    match act {
        Act::Version => {
            p.note(&FS_1229, "the text without a version, as FreeSurfer's");
            p.put_err(b"Version: ##version## \n");
            return Err(Stop::Exit(0));
        }
        Act::Help => return Err(help(p, 0)),
        Act::Mprage => {
            o.mprage = true;
            if !o.gray_hi_given {
                o.gray_hi = Some(99.0);
            }
            if !o.wm_low_given {
                o.wm_low = Some(89.0);
            }
        }
        Act::DarkGrey => {
            p.put_out(b"assuming input volume is WashU MP-RAGE (dark GM)\n");
            (o.gray_hi, o.wm_low) = (Some(85.0), Some(80.0));
        }
        Act::KeepStrands => {
            o.remove_strands = false;
            p.put_err(b"disabling removal of 1D strands\n");
        }
        Act::Slope(what) => {
            let line = format!("using curvature {what} = %2.2f\n");
            p.put_err(&floats(&line, &[single(0)]));
        }
        Act::DebugVoxel => {
            p.gvoxel = [0, 1, 2].map(whole);
            let [x, y, z] = p.gvoxel;
            p.put_err(format!("debugging voxel ({x}, {y}, {z})\n").as_bytes());
        }
        Act::Statistics | Act::NoStatistics => {
            o.statistics = matches!(act, Act::Statistics) && !o.statistics;
            let not = if o.statistics { "" } else { "not " };
            let line = format!("{not}automatically detecting class statistics...\n");
            p.put_err(line.as_bytes());
        }
        Act::Log => {
            o.log = true;
            p.put_err(b"logging class statistics and thresholds...\n");
        }
        Act::Keep => {
            o.keep = true;
            p.put_err(b"preserving editing changes in output volume...\n");
        }
        Act::GrayHi => {
            (o.gray_hi, o.gray_hi_given) = (Some(single(0)), true);
            p.put_err(&floats("using gray hilim = %2.1f\n", &[single(0)]));
        }
        Act::GrayLow => {
            o.gray_low = single(0);
            p.put_err(&floats("using gray low limit = %2.1f\n", &[single(0)]));
        }
        Act::WhiteLow => {
            (o.wm_low, o.wm_low_given) = (Some(single(0)), true);
            p.put_err(&floats("using white lolim = %2.1f\n", &[single(0)]));
        }
        Act::WhiteHi => {
            o.wm_hi = single(0);
            p.put_err(&floats("using white hilim = %2.1f\n", &[single(0)]));
        }
        Act::LowFactor => {
            o.low_factor = single(0);
            p.put_out(&floats("wm_low_factor set to %2.1f\n", &[single(0)]));
        }
        Act::Strands => {
            o.strands = whole(0);
            let line = format!("thickening the {} largest thin strands\n", o.strands);
            p.put_err(line.as_bytes());
        }
        Act::Thicken | Act::ThickenOnly => {
            o.thicken = values.first().map_or(2, |v| atoi(v));
            let not = if o.thicken != 0 { "" } else { "not " };
            p.put_err(format!("{not}thickening thin strands\n").as_bytes());
        }
        Act::Ganglia => {
            o.ganglia = !o.ganglia;
            let not = if o.ganglia { "" } else { "not " };
            p.put_err(format!("{not}filling basal ganglia\n").as_bytes());
        }
        Act::Ventricles => {
            o.ventricles = !o.ventricles;
            let not = if o.ventricles { "" } else { "not " };
            p.put_err(format!("{not}filling ventricles\n").as_bytes());
        }
        Act::LogFile => {
            o.log_file = values.first().cloned().unwrap_or_default();
        }
        Act::Labels => {
            let real = |k: usize, v: f64| values.get(k).and_then(|w| sscanf_f64(w)).unwrap_or(v);
            let int = |k: usize, v: i32| values.get(k).and_then(|w| sscanf_i32(w)).unwrap_or(v);
            let none = b"(null)".to_vec();
            let of = Labels {
                file: values.first().cloned().unwrap_or(none),
                quantiles: [real(1, 3.0), real(2, 3.0)],
                dilations: [int(3, 2), int(4, 2)],
            };
            p.put_out(&[b"Using aseg ", &of.file[..], b"\n"].concat());
            let [a, b] = of.dilations;
            let line = format!("  params %f %f {a} {b}\n");
            p.put_out(&doubles(&line, &of.quantiles));
            o.labels = Some(of);
        }
        Act::Plane => o.plane = sscanf_i32(&values[0]).unwrap_or(o.plane),
        Act::Length => o.length = sscanf_f32(&values[0]).unwrap_or(o.length),
        Act::WindowMm => o.window_mm = sscanf_f64(&values[0]).unwrap_or(o.window_mm),
        Act::Mask => {
            let mask = Reader::default().read_named(p, &values[0])?;
            o.mask = Some(mask.ok_or(Stop::Exit(1))?);
        }
        Act::Diagnosed => p.gdiag_no = sscanf_i32(&values[0]).unwrap_or(p.gdiag_no),
        Act::Write => p.gdiag |= DIAG_WRITE,
        Act::Verbose => p.gdiag |= DIAG_VERBOSE,
        Act::Blur => {
            // (FreeSurfer reads the number from the option's own name)
            let own = narrow(atof(name));
            let given = narrow(values.first().map_or(0.0, |v| atof(v)));
            o.blur = if p.mode().reproduce() { own } else { given };
            if own.to_bits() != given.to_bits() {
                let how = if p.mode().reproduce() {
                    "read from the option's name: 0"
                } else {
                    "the option's value"
                };
                p.note(&FS_1220, how);
            }
        }
        Act::Passes => {
            o.passes = whole(0);
            let n = o.passes;
            p.put_err(format!("running border classification {n} times\n").as_bytes());
        }
        Act::Thickness => {
            o.thickness = whole(0);
            let n = o.thickness;
            let line = format!("finding signicant strands thinner than {n} mm\n");
            p.put_err(line.as_bytes());
        }
        Act::Nothing => {}
        Act::Threshold => {
            let percent = f64::from(single(0)) * 100.0;
            p.put_err(&doubles("using %2.0f%% threshold\n", &[percent]));
        }
        Act::Number => {
            if sscanf_i32(&values[0]).is_none() {
                let text = [
                    PROGRAM.as_bytes(),
                    b": could not scan option from '",
                    &values[0],
                    b"'",
                ];
                p.error_exit(codes::BAD_PARM, &text.concat())?;
            }
        }
        Act::Window => {
            o.window = whole(0);
            p.put_err(format!("using wsize = {}\n", o.window).as_bytes());
        }
    }
    Ok(())
}
