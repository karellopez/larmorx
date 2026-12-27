// SPDX-License-Identifier: Apache-2.0
//! The command line of `mris_curvature_stats` (`specs/mris_curvature_stats.md` §1).

use larmorx_core::defects::{FS_1623, FS_1633};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::{HELP, PROGRAM};

/// What a map's numbers are multiplied or divided by: a vertex's area, or its share of the whole surface's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Weight {
    OverArea,
    TimesArea,
    OverShare,
    TimesShare,
}

/// The filters: a value's or the Gaussian curvature's size, below a limit or not.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Filters {
    pub below: Option<f32>,
    pub from: Option<f32>,
    pub gauss_below: Option<f32>,
    pub gauss_from: Option<f32>,
}

impl Filters {
    pub fn any(&self) -> bool {
        self.below.is_some() || self.from.is_some() || self.gaussian()
    }

    pub fn gaussian(&self) -> bool {
        self.gauss_below.is_some() || self.gauss_from.is_some()
    }

    /// Whether a value and a Gaussian curvature pass.
    pub fn keep(&self, value: f32, gauss: f32) -> bool {
        let below = |limit: Option<f32>, v: f32| limit.is_none_or(|l| v.abs() < l.abs());
        let from = |limit: Option<f32>, v: f32| limit.is_none_or(|l| v.abs() >= l.abs());
        below(self.below, value)
            && from(self.from, value)
            && below(self.gauss_below, gauss)
            && from(self.gauss_from, gauss)
    }
}

/// A histogram of so many bins, of counts or of fractions.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bins {
    pub count: i32,
    pub fraction: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Options {
    pub label: Option<Vec<u8>>,
    pub surface: Vec<u8>,
    pub stem: Option<Vec<u8>>,
    pub averages: i32,
    pub scale: Option<f32>,
    pub low: Option<f32>,
    pub high: Option<f32>,
    /// The surface's own curvatures.
    pub own: bool,
    pub bins: Option<Bins>,
    pub bin_size: Option<f32>,
    pub start: Option<f32>,
    pub end: Option<f32>,
    pub zero: Option<i32>,
    /// How many steps of a float beside a border still count (`-q`; without it a value counts by its double alone).
    pub steps: Option<i32>,
    pub normalize: bool,
    pub extremes: bool,
    pub write: bool,
    pub filters: Filters,
    pub after: f32,
    pub filter_label: Option<Vec<u8>>,
    pub regional: bool,
    pub shape_index: bool,
    pub weights: Vec<Weight>,
    pub discrete: bool,
    pub signed: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            label: None,
            surface: b"smoothwm".to_vec(),
            stem: None,
            averages: 0,
            scale: None,
            low: None,
            high: None,
            own: false,
            bins: None,
            bin_size: None,
            start: None,
            end: None,
            zero: None,
            steps: None,
            normalize: false,
            extremes: false,
            write: false,
            filters: Filters::default(),
            after: 1.0,
            filter_label: None,
            regional: false,
            shape_index: false,
            weights: Vec::new(),
            discrete: true,
            signed: false,
        }
    }
}

/// The left column alone.
pub(super) fn left(p: &mut Process, text: &str) {
    p.put_err(format!("{text:>50}").as_bytes());
}

/// The right column alone.
pub(super) fn right(p: &mut Process, value: &[u8]) {
    let t = [b" [ ", value, b" ]\n"].concat();
    p.put_err(&[&vec![b' '; 30usize.saturating_sub(t.len())][..], &t].concat());
}

/// A line of two columns.
pub(super) fn columns(p: &mut Process, text: &str, value: &[u8]) {
    left(p, text);
    right(p, value);
}

pub(super) fn number(v: f32) -> Vec<u8> {
    sprintf_f64(b"%f", v.into())
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// The rest of the command line, and what an option needs from it.
struct Words<'a> {
    rest: &'a [Vec<u8>],
}

impl<'a> Words<'a> {
    fn value(&mut self, p: &mut Process, option: &[u8], what: &str) -> Result<&'a [u8], Stop> {
        let Some((v, rest)) = self.rest.split_first() else {
            if p.mode().reproduce() {
                p.note(&FS_1623, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_1623, "an error");
            let t = [
                PROGRAM,
                b": option ",
                option,
                b" needs ",
                what.as_bytes(),
                b"\n",
            ]
            .concat();
            p.put_err(&t);
            return Err(Stop::Exit(1));
        };
        self.rest = rest;
        Ok(v)
    }

    fn number(&mut self, p: &mut Process, option: &[u8]) -> Result<f32, Stop> {
        Ok(atof(self.value(p, option, "a number")?) as f32)
    }

    fn whole(&mut self, p: &mut Process, option: &[u8]) -> Result<i32, Stop> {
        Ok(atoi(self.value(p, option, "a whole number")?))
    }
}

/// The options and what follows them.
pub(super) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut w = Words { rest: args };
    while let Some((arg, after)) = w.rest.split_first()
        && arg.starts_with(b"-")
    {
        w.rest = after;
        if !long(p, &mut o, &mut w, arg)? {
            short(p, &mut o, &mut w, arg)?;
        }
    }
    Ok((o, w.rest))
}

/// A long option; whether it is one.
fn long(p: &mut Process, o: &mut Options, w: &mut Words, arg: &[u8]) -> Result<bool, Stop> {
    let ok = b"ok";
    let toggled = |p: &mut Process, what: &str| columns(p, what, ok);
    match &arg.to_ascii_lowercase()[..] {
        b"--lowpassfilter" => {
            let v = w.number(p, arg)?;
            o.filters.below = Some(v);
            columns(p, "Setting rectified low pass filter to", &number(v));
        }
        b"--highpassfilter" => {
            let v = w.number(p, arg)?;
            o.filters.from = Some(v);
            columns(p, "Setting rectified high pass filter", &number(v));
        }
        b"--lowpassfiltergaussian" => {
            let v = w.number(p, arg)?;
            o.filters.gauss_below = Some(v);
            columns(p, "Setting rectified low pass Gaussian filter", &number(v));
        }
        b"--highpassfiltergaussian" => {
            let v = w.number(p, arg)?;
            o.filters.gauss_from = Some(v);
            columns(p, "Setting rectified high pass Gaussian filter", &number(v));
        }
        b"--postscale" => {
            o.after = w.number(p, arg)?;
            columns(p, "Setting post scale factor", &number(o.after));
        }
        b"--filterlabel" => {
            let v = w.value(p, arg, "a file")?;
            o.filter_label = Some(v.to_vec());
            columns(p, "Filter hits saved to ", v);
        }
        b"--regionalpercentages" => {
            o.regional = true;
            toggled(p, "Toggling regional percentages");
        }
        b"--shapeindex" => {
            o.shape_index = true;
            toggled(p, "Toggling shape index map on");
        }
        b"--vertexareanormalize" => {
            o.weights.push(Weight::OverArea);
            toggled(p, "Toggling vertex area normalize on");
        }
        b"--vertexareaweigh" => {
            o.weights.push(Weight::TimesArea);
            toggled(p, "Toggling vertex area weighing on");
        }
        b"--vertexareanormalizefrac" => {
            o.weights.push(Weight::OverShare);
            toggled(p, "Toggling fractional vertex area normalize on");
        }
        b"--vertexareaweighfrac" => {
            o.weights.push(Weight::TimesShare);
            toggled(p, "Toggling fractional vertex area weighing on");
        }
        b"--discrete" => {
            o.discrete = true;
            toggled(p, "Using discrete curvature calculations");
        }
        b"--continuous" => {
            o.discrete = false;
            toggled(p, "Using continuous curvature calculations");
        }
        b"--writecurvaturefiles" => {
            o.write = true;
            toggled(p, "Toggling save flag on curvature files");
        }
        b"--signedprincipals" => {
            o.signed = true;
            toggled(p, "Toggling 'signedPrincipals' flag ON");
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// An option by its first letter.
fn short(p: &mut Process, o: &mut Options, w: &mut Words, arg: &[u8]) -> Result<(), Stop> {
    match arg.get(1).map(u8::to_ascii_uppercase) {
        Some(b'O') => {
            left(p, "Outputting results using filestem");
            let v = w.value(p, arg, "a file")?;
            o.stem = Some(v.to_vec());
            right(p, v);
            o.write = true;
            columns(p, "Toggling save flag on curvature files", b"ok");
        }
        Some(b'F') => {
            let v = w.value(p, arg, "a surface")?;
            o.surface = if v == b"-x" { b"smoothwm" } else { v }.to_vec();
        }
        Some(b'L') => {
            left(p, "Using label");
            let v = w.value(p, arg, "a label")?;
            o.label = Some(v.to_vec());
            right(p, v);
        }
        Some(b'A') => {
            o.averages = w.whole(p, arg)?;
            columns(
                p,
                "Averaging curvature times",
                o.averages.to_string().as_bytes(),
            );
        }
        Some(b'C') => {
            let v = w.number(p, arg)?;
            o.scale = Some(v);
            columns(p, "Setting raw scale factor", &number(v));
        }
        Some(b'D') => {
            let v = w.number(p, arg)?;
            o.low = Some(v);
            columns(p, "Setting scale min factor", &number(v));
        }
        Some(b'E') => {
            let v = w.number(p, arg)?;
            o.high = Some(v);
            columns(p, "Setting scale max factor", &number(v));
        }
        Some(b'G') => o.own = true,
        Some(b'S') => {
            let n = w.whole(p, arg)?;
            columns(
                p,
                "Setting out summary statistics as condition",
                n.to_string().as_bytes(),
            );
        }
        Some(b'H') => {
            if w.rest.is_empty() {
                return Err(help(p));
            }
            let n = w.whole(p, arg)?;
            columns(p, "Setting curvature histogram bins", &number(n as f32));
            refuse_no_bins(p, n)?;
            o.bins = Some(Bins {
                count: n,
                fraction: false,
            });
        }
        Some(b'P') => {
            let n = w.whole(p, arg)?;
            columns(
                p,
                "Creating percentage curvature histogram bins",
                n.to_string().as_bytes(),
            );
            if n < 1 && p.mode().fix() {
                p.note(&FS_1633, "an error");
                refuse_no_bins(p, n)?;
            }
            o.bins = Some(Bins {
                count: n,
                fraction: true,
            });
        }
        Some(b'B') => {
            let v = w.number(p, arg)?;
            o.bin_size = Some(v);
            columns(p, "Setting curvature histogram binSize", &number(v));
        }
        Some(b'I') => {
            let v = w.number(p, arg)?;
            o.start = Some(v);
            columns(p, "Setting histogram start point", &number(v));
        }
        Some(b'J') => {
            let v = w.number(p, arg)?;
            o.end = Some(v);
            columns(p, "Setting histogram end point", &number(v));
        }
        Some(b'Z') => {
            let n = w.whole(p, arg)?;
            o.zero = Some(n);
            columns(p, "Setting zero vertex index", n.to_string().as_bytes());
        }
        Some(b'Q') => {
            let n = w.whole(p, arg)?;
            o.steps = Some(n);
            columns(p, "Setting maxUlps", n.to_string().as_bytes());
        }
        Some(b'N') => {
            o.normalize = true;
            columns(p, "Setting normalisation", b"ON");
        }
        Some(b'M') => o.extremes = true,
        Some(b'V') => {
            let line = Process::version_line(PROGRAM);
            p.put_err(&[&line[..], b"\n"].concat());
            return Err(Stop::Exit(1));
        }
        Some(b'?' | b'U') => return Err(help(p)),
        // (a long option that it does not know)
        Some(b'-') => {}
        _ => {
            let t = [
                b"Unknown option '",
                arg,
                b"'. Looking for help? Use '-u' instead.\n",
            ]
            .concat();
            p.put_err(&t);
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}

fn refuse_no_bins(p: &mut Process, n: i32) -> Result<(), Stop> {
    if n < 1 {
        p.error_exit(
            codes::BAD_PARM,
            &[PROGRAM, b": Invalid bin number.\n"].concat(),
        )?;
        return Err(Stop::Exit(1));
    }
    Ok(())
}
