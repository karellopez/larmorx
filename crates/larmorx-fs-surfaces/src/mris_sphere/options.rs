// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_sphere.md` §1, `specs/freesurfer-mris-sphere.md` §2).

use larmorx_core::cscan::{sscanf_f32, sscanf_i32};
use larmorx_core::defects::{Defect, FS_1531, FS_1532, FS_1533, FS_1538, FS_1539, FS_1540};
use larmorx_fs_core::clib::{atof, atoi, strtol};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::energy::Weights;

use super::HELP;
use crate::mris_inflate::text;

/// FreeSurfer's buffer for a name.
const BUFFER: usize = 1024;

/// How the unfolding makes a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// The lowest point of a parabola.
    Line,
    /// `-lm`: powers of ten, then doubling.
    Search,
    /// `-m`.
    Momentum,
    /// `-adaptive`: by momentum, undone when the energy grows.
    Adaptive,
}

/// The inflation's own settings.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Inflating {
    pub weights: Weights,
    pub expansion: f64,
    pub steps: i32,
    pub averages: i32,
    pub tolerance: f64,
    pub dt: f64,
}

/// What the options ask for.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// The quick unfolding.
    pub quick: bool,
    /// The averages begun with (`-a`), the steps of an integration (`-n`), the tolerance (`-tol`).
    pub averages: i32,
    pub steps: i32,
    pub tolerance: f64,
    /// The unfolding's weights (`-dist`, `-area`, `-nlarea`, `-parea`, `-nldist`, `-spring`, `-tspring`, `-curv`, `-angle`).
    pub weights: Weights,
    pub way: Way,
    /// A step by momentum (`-dt`, times the base step `-b`), how it changes (`-adaptive`).
    pub dt: f64,
    /// The step an adaptive one starts from again (`-b` times `-dt`).
    pub base_dt: f64,
    /// Only told (`-s`).
    pub scale: f64,
    pub momentum: f64,
    pub increase: f64,
    pub decrease: f64,
    pub error_ratio: f64,
    /// Inflate first, and how.
    pub inflate: bool,
    pub inflating: Inflating,
    /// The neighbours in use, in hops (`-nbrs`); the original positions averaged so many times (`-avgs`).
    pub hops: i32,
    pub smooth: i32,
    /// Degrees (`-rotate`), what else happens before the unfolding.
    pub rotate: [f32; 3],
    pub talairach: bool,
    pub mirror: bool,
    pub disturb: f64,
    pub transform: Option<[Vec<u8>; 2]>,
    /// The radius that gives the sphere the surface's area.
    pub own_radius: bool,
    /// The first option given that this program does not do yet.
    pub missing: Option<String>,
    /// Nothing written, nothing inflated.
    pub load: bool,
    /// The base of the log's and the snapshots' names.
    pub base: Option<Vec<u8>>,
    pub passes: i32,
    /// The farthest ring whose distances are kept and how many of each.
    pub rings: i32,
    pub each: i32,
    pub threads: Option<i32>,
    pub original: Vec<u8>,
    /// The last folds smoothed away.
    pub unfold: bool,
    pub keep_geometry: bool,
    pub radius: f64,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            quick: false,
            averages: 1024,
            steps: 25,
            tolerance: 0.5,
            weights: Options::weights(false),
            way: Way::Line,
            dt: f64::from(0.05f32),
            base_dt: f64::from(0.05f32),
            scale: 1.0,
            momentum: f64::from(0.9f32),
            increase: f64::from(1.01f32),
            decrease: f64::from(0.99f32),
            error_ratio: f64::from(1.03f32),
            inflate: false,
            inflating: Options::inflating(false),
            hops: 2,
            smooth: 0,
            rotate: [0.0; 3],
            talairach: false,
            mirror: false,
            disturb: 0.0,
            transform: None,
            own_radius: false,
            missing: None,
            load: false,
            base: None,
            passes: 1,
            rings: 7,
            each: 8,
            threads: None,
            original: b"smoothwm".to_vec(),
            unfold: true,
            keep_geometry: true,
            radius: 100.0,
        }
    }
}

impl Options {
    /// The unfolding's weights before any option of their own.
    pub fn weights(quick: bool) -> Weights {
        let (whole, sharp) = if quick { (0.0, 1.0) } else { (1.0, 0.0) };
        Weights {
            distance: whole,
            area: whole,
            nonlinear_area: sharp,
            ..Weights::default()
        }
    }

    /// The inflation's settings before any option of its own.
    pub fn inflating(quick: bool) -> Inflating {
        Inflating {
            weights: Weights {
                convexity: 1.0,
                normalized_spring: 1.0,
                sphere: f64::from(0.025f32),
                ..Weights::default()
            },
            expansion: 0.0,
            steps: if quick { 300 } else { 1000 },
            averages: 0,
            tolerance: 1.0,
            dt: f64::from(0.9f32),
        }
    }
}

/// A name longer than FreeSurfer's buffer: its abort, or the name taken whole.
fn too_long(p: &mut Process, defect: &'static Defect) -> Result<(), Stop> {
    if p.mode().reproduce() {
        p.note(defect, "FreeSurfer's abort");
        p.put_err(b"*** buffer overflow detected ***: terminated\n");
        return Err(Stop::Exit(134));
    }
    p.note(defect, "a base name of 1,024 bytes or more taken whole");
    Ok(())
}

/// The base of the log's and the snapshots' names: `-name`'s, or what follows the first dot of the output's name.
pub(super) fn base(p: &mut Process, o: &Options, output: &[u8]) -> Result<Vec<u8>, Stop> {
    if let Some(base) = &o.base {
        return Ok(base.clone());
    }
    let last = output.rsplit(|&c| c == b'/').next().unwrap_or_default();
    if last.len() >= BUFFER {
        p.note(
            &FS_1540,
            "an output's name of 1,024 bytes or more taken whole (FreeSurfer's copy of it overruns)",
        );
    }
    let until = |s: &[u8], c: u8| s.iter().rposition(|&x| x == c).unwrap_or(s.len());
    let last = &last[..until(last, b'#')];
    let last = &last[..until(last, b'@')];
    let base = match last.iter().position(|&c| c == b'.') {
        Some(dot) => last[dot + 1..].to_vec(),
        None => b"sphere".to_vec(),
    };
    if base.len() >= BUFFER {
        too_long(p, &FS_1539)?;
    }
    Ok(base)
}

/// FS-1538: the rings beyond FreeSurfer's table, which end its program from some sizes on.
pub(super) fn check_rings(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let far = o.weights.distance != 0.0 || o.weights.nonlinear_distance != 0.0;
    let crash = match (o.quick, far) {
        (true, false) => 2110,
        (true, true) => 2118,
        (false, _) => 2112,
    };
    if o.rings >= crash {
        if p.mode().reproduce() {
            p.note(&FS_1538, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1538, "the sphere computed (FreeSurfer crashes)");
    }
    Ok(())
}

/// FS-1538 again: from 458 rings on the quick sphere is computed, and FreeSurfer's program aborts before it is written.
pub(super) fn end_of_rings(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let far = o.weights.distance != 0.0 || o.weights.nonlinear_distance != 0.0;
    if !(458..2110).contains(&o.rings) || !o.quick || far {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1538, "FreeSurfer's abort");
        p.put_err(b"*** stack smashing detected ***: terminated\n");
        return Err(Stop::Exit(134));
    }
    p.note(&FS_1538, "the sphere written (FreeSurfer aborts before)");
    Ok(())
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
    fn weight(&mut self, p: &mut Process, had: f32) -> Result<f32, Stop> {
        Ok(sscanf_f32(self.value(p)?).unwrap_or(had))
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
    let mut scale_b = 1.0;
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
        let mut said = String::new();
        match lower.as_str() {
            "-help" | "-usage" => return Err(help(p)),
            "-version" => {
                p.put_out(&[&Process::version_line(super::PROGRAM.as_bytes())[..], b"\n"].concat());
                return Err(Stop::Exit(0));
            }
            "dist" => {
                o.weights.distance = w.weight(p, o.weights.distance)?;
                said = format!("l_dist = {}", three(o.weights.distance.into()));
            }
            "lm" => {
                o.way = Way::Search;
                said = "integrating using binary search line minimization".into();
            }
            "avgs" => {
                o.smooth = w.int(p)?;
                let n = o.smooth;
                said = format!("smoothing original positions {n} times before computing metrics");
            }
            "rotate" => {
                o.rotate = [w.float(p)?, w.float(p)?, w.float(p)?].map(|v| v as f32);
                let [a, b, c] = o.rotate.map(|v| text("%2.1f", v.into()));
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
                o.talairach = lower == "talairach";
                said = "transforming surface into Talairach space.".into();
            }
            "remove_negative" => {
                o.unfold = w.int(p)? != 0;
                let not = if o.unfold { "" } else { "not " };
                said = format!("{not}removing negative triangles with iterative smoothing");
            }
            "dt" => {
                let v = w.float(p)?;
                o.dt = f64::from(v as f32);
                said = format!("momentum with dt = {}", text("%2.2f", v));
            }
            "curv" | "area" | "spring" | "tspring" | "angle" => {
                let k = &mut o.weights;
                let v = match lower.as_str() {
                    "area" => {
                        k.area = w.weight(p, k.area)?;
                        k.area
                    }
                    "angle" => {
                        k.angle = w.weight(p, k.angle)?;
                        k.angle
                    }
                    _ => {
                        let k = match lower.as_str() {
                            "curv" => &mut k.curvature,
                            "spring" => &mut k.spring,
                            _ => &mut k.tangential_spring,
                        };
                        let v = w.weight(p, *k as f32)?;
                        *k = v.into();
                        v
                    }
                };
                said = format!("using l_{lower} = {}", three(v.into()));
            }
            "iarea" | "itol" | "in" | "idt" | "iavgs" | "inlarea" | "ispring" => {
                let v = w.value(p)?;
                let (i, x, n) = (&mut o.inflating, atof(v), atoi(v));
                said = match lower.as_str() {
                    "iarea" => {
                        i.weights.area = x as f32;
                        format!("inflation l_area = {}", three(x as f32 as f64))
                    }
                    "itol" => {
                        i.tolerance = x;
                        format!("inflation tol = {}", three(x))
                    }
                    "in" => {
                        i.steps = n;
                        format!("inflation iterations = {n}")
                    }
                    "idt" => {
                        i.dt = f64::from(x as f32);
                        format!("inflation dt = {}", text("%f", x))
                    }
                    "iavgs" => {
                        i.averages = n;
                        format!("inflation averages = {n}")
                    }
                    "inlarea" => {
                        i.weights.nonlinear_area = x as f32;
                        format!("inflation l_nlarea = {}", three(x as f32 as f64))
                    }
                    _ => {
                        i.weights.spring = f64::from(x as f32);
                        format!("inflation l_spring = {}", three(x))
                    }
                };
            }
            "itspring" | "convex" | "expand" | "spring_norm" | "sphere" => {
                let i = &mut o.inflating;
                let (k, what) = match lower.as_str() {
                    "itspring" => (&mut i.weights.tangential_spring, "inflation l_tspring"),
                    "convex" => (&mut i.weights.convexity, "l_convex"),
                    "expand" => (&mut i.expansion, "l_expand"),
                    "spring_norm" => (&mut i.weights.normalized_spring, "l_spring_norm"),
                    _ => (&mut i.weights.sphere, "l_sphere"),
                };
                let v = w.weight(p, *k as f32)?;
                *k = v.into();
                said = format!("using {what} = {}", three(v.into()));
            }
            "adaptive" => {
                o.way = Way::Adaptive;
                said = "using adaptive time step integration".into();
            }
            "nbrs" => {
                o.hops = w.int(p)?;
                said = format!("using neighborhood size={}", o.hops);
            }
            "name" => {
                let v = w.value(p)?;
                if v.len() >= BUFFER {
                    too_long(p, &FS_1533)?;
                }
                o.base = Some(v.to_vec());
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
                let v = w.float(p)?;
                let (k, what) = match lower.as_str() {
                    "error_ratio" => (&mut o.error_ratio, "error_ratio"),
                    "dt_inc" => (&mut o.increase, "dt_increase"),
                    _ => (&mut o.decrease, "dt_decrease"),
                };
                *k = f64::from(v as f32);
                said = format!("{what}={}", three(v));
            }
            "nlarea" | "parea" | "nldist" => {
                let v = w.float(p)? as f32;
                let k = &mut o.weights;
                *(match lower.as_str() {
                    "nlarea" => &mut k.nonlinear_area,
                    "parea" => &mut k.parea,
                    _ => &mut k.nonlinear_distance,
                }) = v;
                said = format!("{lower} = {}", three(v.into()));
            }
            "radius" => {
                (o.radius, o.own_radius) = (w.float(p)?, false);
                said = format!("target radius = {}", three(o.radius));
            }
            "ra" => {
                o.own_radius = true;
                said = "computing area-matching target radius".into();
            }
            "debug" => {
                o.missing.get_or_insert("-debug".into());
                said = "enabling DIAG_SHOW for debug".into();
            }
            "vnum" | "distances" => {
                let (a, b) = (w.float(p)?, w.float(p)?);
                (o.rings, o.each) = (whole(p, a), whole(p, b));
                said = format!("nbr size = {}, max neighbors = {}", o.rings, o.each);
            }
            "seed" => {
                let v = w.value(p)?;
                p.set_random_seed(strtol(v));
                said = format!("setting seed for random number genererator to {}", atoi(v));
            }
            "left-right-reverse" => o.mirror = true,
            "remove-vol-geom" | "no-vol-geom" => o.keep_geometry = false,
            _ => match name.first().map(u8::to_ascii_uppercase) {
                Some(b'T') => {
                    let [a, b, ..] = w.rest else {
                        return Err(help(p));
                    };
                    o.transform = Some([a.clone(), b.clone()]);
                    w.rest = &w.rest[2..];
                }
                Some(b'O') => {
                    if w.rest.is_empty() {
                        p.put_err(b"using (null) as original surface...\n");
                        return Err(help(p));
                    }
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
                    let k = &mut o.weights;
                    (k.distance, k.area, k.nonlinear_area) = (0.0, 0.0, 1.0);
                    (k.parea, k.spring) = (0.0, 0.0);
                    (o.unfold, o.inflate, o.hops) = (false, true, 1);
                    o.inflating.steps = 300;
                    said = "doing quick spherical unfolding.".into();
                }
                Some(b'B') => scale_b = w.float(p)?,
                Some(b'S') => {
                    o.scale = w.float(p)?;
                    said = format!("scaling brain by = {}", three(o.scale));
                }
                Some(b'D') => {
                    o.disturb = w.float(p)?;
                    said = format!("disturbing vertex positions by {}", three(o.disturb));
                }
                Some(b'R') => said = "using random placement for projection.".into(),
                Some(b'M') => {
                    o.way = Way::Momentum;
                    o.momentum = f64::from(w.float(p)? as f32);
                    said = format!("momentum = {}", text("%2.2f", o.momentum));
                }
                Some(b'V') => p.gdiag_no = w.int(p)?,
                Some(b'L') => o.load = true,
                Some(b'W') => {
                    o.missing.get_or_insert("-w".into());
                    let n = sscanf_i32(w.value(p)?).unwrap_or(1000);
                    said = format!("using write iterations = {n}");
                }
                Some(b'I') => {
                    o.inflate = true;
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
    o.base_dt = f64::from((scale_b * o.dt) as f32);
    Ok((o, w.rest))
}
