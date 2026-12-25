// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_inflate.md` §1).

use larmorx_core::cscan::{sscanf_f32, sscanf_i32};
use larmorx_core::defects::{FS_1305, FS_1310};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::energy::Weights;

use super::HELP;

/// The radius of the sphere of `-sphere`, mm.
pub(crate) const RADIUS: f32 = 128.0;
/// FreeSurfer's buffer for the base name.
const BUFFER: usize = 1024;

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub weights: Weights,
    pub steps: i32,
    pub averages: i32,
    pub target: f64,
    pub tolerance: f64,
    pub dt: f64,
    pub momentum: f64,
    pub line: bool,
    /// Positions averaged that many times before.
    pub smooth: i32,
    pub hops: i32,
    pub explode: Option<f64>,
    pub talairach: bool,
    /// 0 left, 1 right.
    pub side: Option<i32>,
    pub threads: Option<i32>,
    pub sulc: Vec<u8>,
    pub save_sulc: bool,
    pub millimetres: bool,
    pub rescale: bool,
    pub usage: Option<Vec<u8>>,
    /// The base of the log's and the snapshots' names (`-name`).
    pub base: Option<Vec<u8>>,
    /// `-hvariable`, which only the log tells.
    pub variable: bool,
    /// A log, and a snapshot after so many steps.
    pub every: Option<i32>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            weights: Weights {
                distance: 0.1,
                normalized_spring: 1.0,
                ..Weights::default()
            },
            steps: 10,
            averages: 16,
            target: 0.015,
            tolerance: 1e-4,
            dt: 0.9,
            momentum: 0.9,
            line: false,
            smooth: 0,
            hops: 2,
            explode: None,
            talairach: false,
            side: None,
            threads: None,
            sulc: b"sulc".to_vec(),
            save_sulc: true,
            millimetres: false,
            rescale: true,
            usage: None,
            base: None,
            variable: false,
            every: None,
        }
    }
}

pub(crate) fn text(format: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(format.as_bytes(), v)).into_owned()
}

/// C's `sscanf(word, "%f", &v)`: unchanged when there is no number.
fn scan_float(word: &[u8], v: &mut f32) {
    *v = sscanf_f32(word).unwrap_or(*v);
}

/// C's `sscanf(word, "%d", &v)`.
fn scan_int(word: &[u8], v: &mut i32) {
    *v = sscanf_i32(word).unwrap_or(*v);
}

/// A term's weight: FreeSurfer keeps it in single precision (observed: `-spring 0.3`).
fn weight(word: &[u8]) -> f64 {
    f64::from(atof(word) as f32)
}

/// The help and the end.
fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// The options and the names after them.
pub(crate) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let lower = name.to_ascii_lowercase();
        // an option's value
        let mut value = |p: &mut Process| -> Result<&'a [u8], Stop> {
            match rest.split_first() {
                Some((v, more)) => {
                    rest = more;
                    Ok(v)
                }
                None => {
                    if p.mode().reproduce() {
                        p.note(&FS_1305, "FreeSurfer's crash");
                        return Err(Stop::Exit(139));
                    }
                    p.note(&FS_1305, "an error and the help");
                    p.put_err(&[b"mris_inflate: option ", &arg[..], b" needs a value\n"].concat());
                    Err(help(p))
                }
            }
        };
        let say = |p: &mut Process, t: String| p.put_err(format!("{t}\n").as_bytes());
        let three = |v: f64| text("%2.3f", v);
        match &lower[..] {
            b"-help" | b"-usage" => return Err(help(p)),
            b"-version" => {
                let line = Process::version_line(super::PROGRAM.as_bytes());
                p.put_err(&[&line[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
            b"name" => {
                let v = value(p)?;
                if v.len() >= BUFFER {
                    if p.mode().reproduce() {
                        p.note(&FS_1310, "FreeSurfer's abort");
                        p.put_err(b"*** buffer overflow detected ***: terminated\n");
                        return Err(Stop::Exit(134));
                    }
                    p.note(&FS_1310, "a base name of 1,024 bytes or more taken whole");
                }
                p.put_err(&[b"base name = ", v, b"\n"].concat());
                o.base = Some(v.to_vec());
            }
            b"rusage" => {
                if let Some((v, more)) = rest.split_first() {
                    rest = more;
                    o.usage = Some(v.clone());
                }
            }
            b"explode" => {
                let v = atof(value(p)?);
                o.explode = Some(v);
                p.put_out(format!("exploding with stress threshold {}\n", three(v)).as_bytes());
            }
            b"sulc" => {
                if after.is_empty() && p.mode().reproduce() {
                    // (printed by the C library; the names after the options are missing then too)
                    p.note(&FS_1305, "FreeSurfer's name of none");
                    p.put_err(b"sulc name = (null)\n");
                    break;
                }
                o.sulc = value(p)?.to_vec();
                p.put_err(&[b"sulc name = ", &o.sulc[..], b"\n"].concat());
            }
            b"angle" | b"area" | b"dist" => {
                let v = value(p)?;
                let (w, what) = match &lower[..] {
                    b"angle" => (&mut o.weights.angle, "angle"),
                    b"area" => (&mut o.weights.area, "area"),
                    _ => (&mut o.weights.distance, "dist"),
                };
                scan_float(v, w);
                say(p, format!("l_{what} = {}", three((*w).into())));
            }
            b"sphere" => {
                o.weights.sphere = weight(value(p)?);
                say(p, format!("l_sphere = {}", three(o.weights.sphere)));
            }
            b"curv" => {
                o.weights.curvature = weight(value(p)?);
                say(p, format!("l_curv = {}", three(o.weights.curvature)));
            }
            b"lh" => o.side = Some(0),
            b"rh" => o.side = Some(1),
            b"threads" => {
                let mut n = 1;
                scan_int(value(p)?, &mut n);
                o.threads = Some(n);
            }
            b"save-sulc" => o.save_sulc = true,
            b"mm" => {
                o.millimetres = true;
                p.put_out(b"computing sulc as mm between inflated and white surfaces projected onto white normal\n");
            }
            b"scale_brain" | b"scale" => {
                o.rescale = atoi(value(p)?) != 0;
                let not = if o.rescale { "" } else { "not " };
                p.put_out(format!("{not}scaling brain after inflation\n").as_bytes());
            }
            b"no-save-sulc" => o.save_sulc = false,
            b"spring" | b"nspring" | b"tspring" | b"spring_norm" => {
                let v = weight(value(p)?);
                let w = &mut o.weights;
                *match &lower[..] {
                    b"spring" => &mut w.spring,
                    b"nspring" => &mut w.normal_spring,
                    b"tspring" => &mut w.tangential_spring,
                    _ => &mut w.normalized_spring,
                } = v;
                let what = String::from_utf8_lossy(&lower);
                say(p, format!("l_{what} = {}", three(v)));
            }
            b"tol" => {
                o.tolerance = atof(value(p)?);
                say(p, format!("tol = {}", text("%2.2e", o.tolerance)));
            }
            b"hvariable" => {
                o.variable = true;
                say(p, "variable Hdesired to drive integration".into());
            }
            b"lm" => {
                o.line = true;
                say(p, "integrating with line minimization".into());
            }
            b"dt" => {
                o.dt = atof(value(p)?);
                o.line = false;
                say(p, format!("momentum with dt = {}", text("%2.2f", o.dt)));
            }
            b"avgs" => {
                o.smooth = atoi(value(p)?);
                say(
                    p,
                    format!(
                        "smoothing surface for {} iterations before inflating",
                        o.smooth
                    ),
                );
            }
            b"nbrs" => {
                o.hops = atoi(value(p)?);
                say(p, format!("setting neighborhood size to {}", o.hops));
            }
            b"error_ratio" | b"dt_inc" | b"dt_dec" => {
                let v = atof(value(p)?);
                let what = match &lower[..] {
                    b"error_ratio" => "error_ratio",
                    b"dt_inc" => "dt_increase",
                    _ => "dt_decrease",
                };
                say(p, format!("{what}={}", three(v)));
            }
            b"seed" => {
                let v = value(p)?;
                p.set_random_seed(larmorx_fs_core::clib::strtol(v));
                say(
                    p,
                    format!("setting seed for random number generator to {}", atoi(v)),
                );
            }
            _ => match name.first().map(u8::to_ascii_uppercase) {
                Some(b'T') => {
                    o.talairach = true;
                    say(
                        p,
                        "applying talairach transform to brain before inflation".into(),
                    );
                }
                Some(b'S') => {
                    o.weights.spring = weight(value(p)?);
                    say(p, format!("l_spring = {}", three(o.weights.spring)));
                }
                Some(b'M') => {
                    o.momentum = atof(value(p)?);
                    o.line = false;
                    say(p, format!("momentum = {}", text("%2.2f", o.momentum)));
                }
                Some(b'F') => {
                    o.target = atof(value(p)?);
                    say(
                        p,
                        format!("desired rms height = {}", text("%2.9f", o.target)),
                    );
                }
                // (a step's base size, which the integration never reads)
                Some(b'B') => {
                    value(p)?;
                }
                Some(b'V') => p.gdiag_no = atoi(value(p)?),
                Some(b'E') => {
                    let v = atof(value(p)?);
                    say(p, format!("using epsilon={}", text("%2.4f", v)));
                }
                Some(b'W') => {
                    let mut n = o.every.unwrap_or(0);
                    scan_int(value(p)?, &mut n);
                    o.every = Some(n);
                    p.gdiag |= larmorx_fs_core::maths::histo::DIAG_WRITE;
                    say(p, format!("write iterations = {n}"));
                }
                Some(b'A') => {
                    scan_int(value(p)?, &mut o.averages);
                    say(p, format!("n_averages = {}", o.averages));
                }
                Some(b'N') => {
                    scan_int(value(p)?, &mut o.steps);
                    say(p, format!("niterations = {}", o.steps));
                }
                _ => return Err(help(p)),
            },
        }
    }
    Ok((o, rest))
}
