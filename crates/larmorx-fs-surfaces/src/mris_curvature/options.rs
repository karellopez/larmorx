// SPDX-License-Identifier: Apache-2.0
//! The command line of `mris_curvature` (`specs/mris_curvature.md` §1).

use larmorx_core::defects::FS_1608;
use larmorx_fs_core::clib::{Stol, atof, atoi, stol};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::family::Family;
use super::text;

pub(crate) const HELP: &[u8] = include_bytes!("help.txt");

/// What is written beside the Gaussian and the mean curvature, in FreeSurfer's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Difference,
    Ratio,
    Contrast,
    Negative,
    Most,
    Least,
    Stretch,
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub kinds: Vec<Kind>,
    /// The Gaussian and the mean curvature are written.
    pub write: bool,
    pub normalize: bool,
    pub median: bool,
    pub averages: i32,
    /// The neighbourhood, edges.
    pub hops: i32,
    /// So many vertices of each ring up to a ring.
    pub sampled: Option<[i32; 2]>,
    /// The neighbours within so many millimetres on the sphere.
    pub within: f32,
    /// The share of the curvatures left at their size.
    pub share: f64,
    pub suffix: Vec<u8>,
    pub volumes: bool,
    pub patch: bool,
    /// A map on the sphere whose numbers are written in the curvatures' place.
    pub map: Option<Vec<u8>>,
    /// Its frame, over the root of the next one's.
    pub frame: Option<i32>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            kinds: Vec::new(),
            write: false,
            normalize: false,
            median: false,
            averages: 0,
            hops: 2,
            sampled: None,
            within: 0.0,
            share: -1.0,
            suffix: Vec::new(),
            volumes: false,
            patch: false,
            map: None,
            frame: None,
        }
    }
}

/// C's `atol`.
pub(crate) fn atol(word: &[u8]) -> i64 {
    match stol(word) {
        Stol::Value(n) => n,
        Stol::OutOfRange if word.trim_ascii_start().starts_with(b"-") => i64::MIN,
        Stol::OutOfRange => i64::MAX,
        _ => 0,
    }
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// The end of a call whose last option has no value.
fn missing(p: &mut Process, option: &[u8], needs: &str) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_1608, "FreeSurfer's crash");
        return Stop::Exit(139);
    }
    p.note(&FS_1608, "an error");
    let shown = String::from_utf8_lossy(option);
    p.put_err(format!("mris_curvature: option {shown} needs {needs}\n").as_bytes());
    Stop::Exit(1)
}

/// What a command line asks for.
pub(crate) enum Call<'a> {
    /// The options, and the surface after them.
    Surface(Box<Options>, &'a [u8]),
    /// `-curvs` and its kin.
    Family(Family<'a>),
}

/// The command line.
pub(crate) fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<Call<'a>, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    // (`-nparam`'s value, cut at its first `#`, is looked at next)
    let mut cut: Option<Vec<u8>> = None;
    loop {
        let arg: Vec<u8> = match (&cut, rest.first()) {
            (Some(c), Some(_)) => c.clone(),
            (None, Some(a)) => a.clone(),
            _ => return Err(help(p)),
        };
        let Some(name) = arg.strip_prefix(b"-") else {
            // (a cut name is shorter than the argument)
            let n = arg.len();
            return Ok(Call::Surface(Box::new(o), &rest[0][..n]));
        };
        rest = &rest[1..];
        cut = None;
        let lower = name.to_ascii_lowercase();
        if let (b"nparam", Some(map)) = (&lower[..], rest.first()) {
            // (its value is not taken: the next argument looked at)
            let end = map.iter().position(|&b| b == b'#');
            o.frame = Some(end.map_or(0, |i| atoi(&map[i + 1..])));
            cut = end.map(|i| map[..i].to_vec());
            continue;
        }
        let mut value = |p: &mut Process, needs: &str| -> Result<&'a [u8], Stop> {
            if let Some((v, more)) = rest.split_first() {
                rest = more;
                return Ok(v);
            }
            Err(missing(p, &arg, needs))
        };
        let say = |p: &mut Process, t: String| p.put_err(format!("{t}\n").as_bytes());
        match &lower[..] {
            b"help" | b"-help" | b"usage" | b"-usage" => return Err(help(p)),
            b"distances" | b"vnum" => {
                let what = "a distance and a count";
                let far = atoi(value(p, what)?);
                let count = atoi(value(p, what)?);
                say(
                    p,
                    format!("sampling {count} neighbors out to a distance of {far} mm"),
                );
                o.sampled = Some([far, count]);
            }
            b"distance" => {
                o.within = atof(value(p, "a distance")?) as f32;
                let far = text("%f", o.within.into());
                say(p, format!("sampling neighbors out to {far} mm"));
            }
            b"diff" => o.kinds.push(Kind::Difference),
            b"ratio" | b"defect" => o.kinds.push(Kind::Ratio),
            b"contrast" => o.kinds.push(Kind::Contrast),
            b"neg" => o.kinds.push(Kind::Negative),
            b"max" => o.kinds.push(Kind::Most),
            b"min" => o.kinds.push(Kind::Least),
            b"stretch" => o.kinds.push(Kind::Stretch),
            b"mgh" | b"-mgh" | b"mgz" | b"-mgz" => {
                o.volumes = true;
                p.put_out(b"appending .mgz to output files to change type\n");
            }
            b"suffix" => {
                let given = rest.split_first();
                let shown = given.map_or(&b"(null)"[..], |(v, _)| v);
                p.put_out(&[b"appending suffix ", shown, b" to output names\n"].concat());
                if let Some((v, more)) = given {
                    o.suffix.clone_from(v);
                    rest = more;
                }
            }
            b"median" => {
                o.median = true;
                p.put_out(b"using median normalization for curvature\n");
            }
            b"thresh" => {
                o.share = atof(value(p, "a share")?);
                let shown = text("%2.2f", 100.0 * o.share);
                p.put_out(format!("thresholding curvature at {shown}% level\n").as_bytes());
            }
            b"param" => {
                let given = rest.split_first();
                let shown = given.map_or(&b"(null)"[..], |(v, _)| v);
                p.put_err(&[b"using parameterization file ", shown, b"\n"].concat());
                if let Some((v, more)) = given {
                    o.map = Some(v.clone());
                    rest = more;
                }
            }
            b"curvs" | b"h" | b"k" | b"k1" | b"k2" | b"k1k2" => {
                let surface = value(p, "a surface")?;
                let hops = value(p, "a neighbourhood size")?;
                let base = match rest.first() {
                    Some(base) => base,
                    None if p.mode().reproduce() => {
                        p.note(&FS_1608, "FreeSurfer's (null)");
                        &b"(null)"[..]
                    }
                    None => return Err(missing(p, &arg, "the outputs' name")),
                };
                return Ok(Call::Family(Family {
                    kind: lower,
                    surface,
                    hops,
                    base,
                }));
            }
            b"nparam" => {
                value(p, "a map's name")?;
            }
            b"-version" => {
                p.put_out(format!("{}\n", larmorx_fs_core::version::VERSION).as_bytes());
                return Err(Stop::Exit(1));
            }
            b"nbrs" => {
                o.hops = atoi(value(p, "a size")?);
                say(p, format!("using neighborhood size={}", o.hops));
            }
            b"seed" => {
                let v = value(p, "a number")?;
                p.set_random_seed(atol(v));
                let shown = atoi(v);
                say(
                    p,
                    format!("setting seed for random number generator to {shown}"),
                );
            }
            _ => match lower.first() {
                Some(b'n') => {
                    o.normalize = true;
                    say(p, "normalizing curvature values.".into());
                }
                Some(b'p') => o.patch = true,
                Some(b'a') => {
                    o.averages = atoi(value(p, "a count")?);
                    let n = o.averages;
                    say(p, format!("averaging curvature patterns {n} times."));
                }
                Some(b'v') => {
                    value(p, "a vertex")?;
                }
                Some(b'w') => o.write = true,
                Some(b'?' | b'h' | b'u') => return Err(help(p)),
                _ => {
                    p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                    return Err(Stop::Exit(1));
                }
            },
        }
    }
}

/// The end of a call by one of FreeSurfer's errors, after its message.
pub(crate) fn failed(p: &mut Process, code: i32, parts: &[&[u8]]) -> Stop {
    let t = [&[&b"mris_curvature: "[..]], parts].concat().concat();
    ended(p, code, &t)
}

/// The end of a call by an error of FreeSurfer's library, after its message.
pub(crate) fn ended(p: &mut Process, code: i32, message: &[u8]) -> Stop {
    match p.error_exit(code, message) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(codes::BAD_PARM & 255),
    }
}
