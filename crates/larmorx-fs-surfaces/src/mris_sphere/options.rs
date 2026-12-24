// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_sphere.md` §1, `specs/freesurfer-mris-sphere.md` §2).

use larmorx_core::cscan::{sscanf_f32, sscanf_i32};
use larmorx_core::defects::{FS_1531, FS_1532};
use larmorx_fs_core::clib::{atof, atoi, strtol};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::HELP;
use crate::mris_inflate::text;

/// What the options ask for.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// The quick unfolding.
    pub quick: bool,
    /// The averages begun with (`-a`), the steps of an integration (`-n`), the tolerance (`-tol`).
    pub averages: i32,
    pub steps: i32,
    pub tolerance: f64,
    pub distance: f64,
    pub area: f64,
    pub sharp: f64,
    pub passes: i32,
    /// The farthest ring whose distances are kept and how many of each.
    pub rings: i32,
    pub each: i32,
    pub seed: i64,
    pub threads: Option<i32>,
    pub original: Vec<u8>,
    /// The last folds smoothed away.
    pub unfold: bool,
    pub keep_geometry: bool,
    pub radius: f64,
    /// The first option given that this program does not do yet.
    pub missing: Option<String>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            quick: false,
            averages: 1024,
            steps: 25,
            tolerance: 0.5,
            distance: 1.0,
            area: 1.0,
            sharp: 0.0,
            passes: 1,
            rings: 7,
            each: 8,
            seed: 0,
            threads: None,
            original: b"smoothwm".to_vec(),
            unfold: true,
            keep_geometry: true,
            radius: 100.0,
            missing: None,
        }
    }
}

/// The help and the end.
pub(super) fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// The words after the options read so far.
struct Words<'a> {
    rest: &'a [Vec<u8>],
    option: &'a [u8],
}

impl<'a> Words<'a> {
    /// The option's value; FreeSurfer crashes without one.
    fn value(&mut self, p: &mut Process) -> Result<&'a [u8], Stop> {
        if let Some((v, more)) = self.rest.split_first() {
            self.rest = more;
            return Ok(v);
        }
        if p.mode().reproduce() {
            p.note(&FS_1531, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1531, "an error and the help");
        p.put_err(&[b"mris_sphere: option ", self.option, b" needs a value\n"].concat());
        Err(help(p))
    }

    fn float(&mut self, p: &mut Process) -> Result<f64, Stop> {
        Ok(atof(self.value(p)?))
    }

    /// `sscanf("%f")` into a weight.
    fn weight(&mut self, p: &mut Process, had: f64) -> Result<f64, Stop> {
        Ok(sscanf_f32(self.value(p)?).map_or(had, f64::from))
    }

    fn int(&mut self, p: &mut Process) -> Result<i32, Stop> {
        Ok(atoi(self.value(p)?))
    }
}

/// `atof` made an `int` as the processor does.
fn whole(p: &mut Process, v: f64) -> i32 {
    if v.trunc() >= -2_147_483_648.0 && v.trunc() <= 2_147_483_647.0 {
        return v as i32;
    }
    if p.mode().reproduce() {
        p.note(&FS_1532, "a number beyond an int as -2147483648");
        return i32::MIN;
    }
    p.note(&FS_1532, "a number beyond an int taken as the nearest one");
    v as i32
}

/// The options and the names after them.
#[allow(clippy::too_many_lines)]
pub(crate) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut w = Words {
        rest: args,
        option: b"",
    };
    while let Some((arg, after)) = w.rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        (w.rest, w.option) = (after, arg);
        let lower = String::from_utf8_lossy(&name.to_ascii_lowercase()).into_owned();
        let three = |v: f64| text("%2.3f", v);
        let not_yet = |o: &mut Options| {
            let what = String::from_utf8_lossy(arg).into_owned();
            o.missing.get_or_insert(what);
        };
        let mut said = String::new();
        match lower.as_str() {
            "-help" | "-usage" => return Err(help(p)),
            "-version" => {
                p.put_out(&[&Process::version_line(super::PROGRAM.as_bytes())[..], b"\n"].concat());
                return Err(Stop::Exit(0));
            }
            "dist" => {
                o.distance = w.weight(p, o.distance)?;
                said = format!("l_dist = {}", three(o.distance));
            }
            "lm" => {
                not_yet(&mut o);
                said = "integrating using binary search line minimization".into();
            }
            "avgs" => {
                let n = w.int(p)?;
                if n > 0 {
                    not_yet(&mut o);
                }
                said = format!("smoothing original positions {n} times before computing metrics");
            }
            "rotate" => {
                let v = [w.float(p)?, w.float(p)?, w.float(p)?].map(|v| v as f32);
                if v.iter().any(|v| v.abs() >= f32::EPSILON) {
                    not_yet(&mut o);
                }
                let [a, b, c] = v.map(|v| text("%2.1f", v.into()));
                said = format!("rotating brain by ({a}, {b}, {c})");
            }
            "openmp" | "threads" => {
                let n = w.int(p)?;
                o.threads = Some(n);
                said = format!("Setting OMP_NUM_THREADS={n}");
            }
            "rusage" => {
                if let Some((_, more)) = w.rest.split_first() {
                    w.rest = more;
                }
            }
            "talairach" | "notal" => {
                if lower == "talairach" {
                    not_yet(&mut o);
                }
                said = "transforming surface into Talairach space.".into();
            }
            "remove_negative" => {
                o.unfold = w.int(p)? != 0;
                let not = if o.unfold { "" } else { "not " };
                said = format!("{not}removing negative triangles with iterative smoothing");
            }
            "dt" => {
                // (the step of an integration by momentum, which only -m asks for)
                said = format!("momentum with dt = {}", text("%2.2f", w.float(p)?));
            }
            "curv" | "area" | "spring" | "tspring" | "angle" => {
                let had = if lower == "area" { o.area } else { 0.0 };
                let v = w.weight(p, had)?;
                if lower == "area" {
                    o.area = v;
                } else if v != 0.0 {
                    not_yet(&mut o);
                }
                said = format!("using l_{lower} = {}", three(v));
            }
            "iarea" | "itol" | "in" | "idt" | "iavgs" | "inlarea" | "ispring" => {
                not_yet(&mut o);
                let (what, form) = match lower.as_str() {
                    "iarea" => ("l_area", "%2.3f"),
                    "itol" => ("tol", "%2.3f"),
                    "in" => ("iterations", ""),
                    "idt" => ("dt", "%f"),
                    "iavgs" => ("averages", ""),
                    "inlarea" => ("l_nlarea", "%2.3f"),
                    _ => ("l_spring", "%2.3f"),
                };
                let v = if form.is_empty() {
                    w.int(p)?.to_string()
                } else {
                    text(form, w.float(p)?)
                };
                said = format!("inflation {what} = {v}");
            }
            "itspring" | "convex" | "expand" | "spring_norm" | "sphere" => {
                not_yet(&mut o);
                let had = if lower == "convex" || lower == "spring_norm" {
                    1.0
                } else {
                    0.0
                };
                let v = three(w.weight(p, had)?);
                let what = if lower == "itspring" {
                    "inflation l_tspring".into()
                } else {
                    format!("l_{lower}")
                };
                said = format!("using {what} = {v}");
            }
            "adaptive" => {
                not_yet(&mut o);
                said = "using adaptive time step integration".into();
            }
            "nbrs" => {
                let n = w.int(p)?;
                if n != 2 {
                    not_yet(&mut o);
                }
                said = format!("using neighborhood size={n}");
            }
            "name" => {
                // (the snapshots' name, which only -w writes)
                let v = w.value(p)?;
                p.put_err(&[b"using base name = ", v, b"\n"].concat());
            }
            "tol" => {
                let v = w.value(p)?;
                let Some(t) = sscanf_f32(v) else {
                    let t = [b"mris_sphere: could not scan tol from ", v].concat();
                    p.error_exit(codes::BAD_PARM, &t)?;
                    return Err(Stop::Exit(252));
                };
                o.tolerance = t.into();
                said = format!("using tol = {}", text("%2.2e", o.tolerance));
            }
            "error_ratio" | "dt_inc" | "dt_dec" => {
                let what = match lower.as_str() {
                    "error_ratio" => "error_ratio",
                    "dt_inc" => "dt_increase",
                    _ => "dt_decrease",
                };
                said = format!("{what}={}", three(w.float(p)?));
            }
            "nlarea" | "parea" | "nldist" => {
                let v = f64::from(w.float(p)? as f32);
                if lower == "nlarea" {
                    o.sharp = v;
                } else if v != 0.0 {
                    not_yet(&mut o);
                }
                said = format!("{lower} = {}", three(v));
            }
            "radius" => {
                o.radius = w.float(p)?;
                if o.radius != 100.0 {
                    not_yet(&mut o);
                }
                said = format!("target radius = {}", three(o.radius));
            }
            "ra" => {
                not_yet(&mut o);
                said = "computing area-matching target radius".into();
            }
            "debug" => {
                not_yet(&mut o);
                said = "enabling DIAG_SHOW for debug".into();
            }
            "vnum" | "distances" => {
                let (a, b) = (w.float(p)?, w.float(p)?);
                (o.rings, o.each) = (whole(p, a), whole(p, b));
                said = format!("nbr size = {}, max neighbors = {}", o.rings, o.each);
            }
            "seed" => {
                let v = w.value(p)?;
                o.seed = strtol(v);
                said = format!("setting seed for random number genererator to {}", atoi(v));
            }
            "left-right-reverse" => not_yet(&mut o),
            "remove-vol-geom" | "no-vol-geom" => o.keep_geometry = false,
            _ => match name.first().map(u8::to_ascii_uppercase) {
                Some(b'T') => {
                    not_yet(&mut o);
                    (w.value(p)?, w.value(p)?);
                }
                Some(b'O') => {
                    o.original = w.value(p)?.to_vec();
                    p.put_err(&[b"using ", &o.original[..], b" as original surface...\n"].concat());
                }
                Some(b'P') => {
                    o.passes = w.int(p)?;
                    said = format!("limitting unfolding to {} passes", o.passes);
                }
                Some(b'Q') => {
                    o.quick = true;
                    (o.averages, o.tolerance, o.passes) = (32, 0.1, 3);
                    (o.distance, o.area, o.sharp) = (0.0, 0.0, 1.0);
                    o.unfold = false;
                    said = "doing quick spherical unfolding.".into();
                }
                Some(b'B') => {
                    w.float(p)?;
                }
                Some(b'S') => {
                    let v = w.float(p)?;
                    said = format!("scaling brain by = {}", three(v));
                }
                Some(b'D') => {
                    not_yet(&mut o);
                    said = format!("disturbing vertex positions by {}", three(w.float(p)?));
                }
                Some(b'R') => said = "using random placement for projection.".into(),
                Some(b'M') => {
                    not_yet(&mut o);
                    said = format!("momentum = {}", text("%2.2f", w.float(p)?));
                }
                Some(b'V') => p.gdiag_no = w.int(p)?,
                Some(b'L') => not_yet(&mut o),
                Some(b'W') => {
                    not_yet(&mut o);
                    let n = sscanf_i32(w.value(p)?).unwrap_or(0);
                    said = format!("using write iterations = {n}");
                }
                Some(b'I') => {
                    not_yet(&mut o);
                    said = "inflating brain...".into();
                }
                Some(b'A') => {
                    o.averages = sscanf_i32(w.value(p)?).unwrap_or(o.averages);
                    said = format!("using n_averages = {}", o.averages);
                }
                Some(b'N') => {
                    o.steps = sscanf_i32(w.value(p)?).unwrap_or(o.steps);
                    said = format!("using niterations = {}", o.steps);
                }
                Some(b'?' | b'H' | b'U') => return Err(help(p)),
                _ => {
                    p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                    return Err(Stop::Exit(1));
                }
            },
        }
        if !said.is_empty() {
            p.put_err(format!("{said}\n").as_bytes());
        }
    }
    Ok((o, w.rest))
}
