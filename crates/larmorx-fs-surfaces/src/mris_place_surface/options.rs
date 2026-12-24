// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_place_surface.md` §1).
//!
//! What recon-all gives for its three placements is here, and what is as simple; every other option of FreeSurfer's program is known by
//! name and ends the program with a clear error until it is written ([`later`]).

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_fs_core::cmdargs::is_single_dash;
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::{Process, Stop};

use super::stats::{self, Stats};
use super::{HELP, later, text};

/// Which surface is placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    White,
    Pial,
}

/// The weights of the terms that move a vertex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Weights {
    pub intensity: f32,
    pub curvature: f32,
    pub tangential_spring: f32,
    pub normal_spring: f32,
    /// Between the surface's own vertices, and from the other surface; the surface's kind decides when not given.
    pub repulsion: Option<f32>,
    pub other_repulsion: Option<f32>,
}

/// The maps of finished surfaces, each a call of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Map {
    Curvature,
    Area,
    Thickness,
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// A map asked for, and the arguments after it.
    pub map: Option<(Map, Vec<Vec<u8>>)>,
    pub kind: Option<Kind>,
    /// 0 left, 1 right.
    pub side: Option<i32>,
    pub stats: Option<Stats>,
    pub input: Option<Vec<u8>>,
    pub output: Option<Vec<u8>>,
    pub volume: Option<Vec<u8>>,
    pub white_matter: Option<Vec<u8>>,
    pub segmentation: Option<Vec<u8>>,
    pub parcellation: Option<Vec<u8>>,
    pub smooth: i32,
    /// The vertices that may move, a label's file.
    pub movable: Option<Vec<u8>>,
    pub midline: bool,
    pub basal_ganglia: bool,
    pub frozen: bool,
    pub still: bool,
    pub still_surface: Option<Vec<u8>>,
    pub other_surface: Option<Vec<u8>>,
    pub white_surface: Option<Vec<u8>>,
    pub pinned: Option<Label>,
    pub still_out: Option<Vec<u8>>,
    pub peaks_out: Option<Vec<u8>>,
    pub targets_out: Option<Vec<u8>>,
    pub volume_out: Option<Vec<u8>>,
    pub volume_only: bool,
    pub threads: i32,
    pub weights: Weights,
    pub averages: Option<i32>,
    /// The farthest a target may lie, mm (`--max-cbv-dist`).
    pub farthest: f64,
    pub check_only: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            map: None,
            kind: None,
            side: None,
            stats: None,
            input: None,
            output: None,
            volume: None,
            white_matter: None,
            segmentation: None,
            parcellation: None,
            smooth: 0,
            movable: None,
            midline: true,
            basal_ganglia: false,
            frozen: true,
            still: true,
            still_surface: None,
            other_surface: None,
            white_surface: None,
            pinned: None,
            still_out: None,
            peaks_out: None,
            targets_out: None,
            volume_out: None,
            volume_only: false,
            threads: 1,
            weights: Weights {
                intensity: 0.2,
                curvature: 1.0,
                tangential_spring: 1.0,
                normal_spring: 0.5,
                repulsion: None,
                other_repulsion: None,
            },
            averages: None,
            farthest: 5.0,
            check_only: false,
        }
    }
}

/// The options whose names are compared without case; the others exactly as written.
const ANY_CASE: &[&str] = &[
    "--help",
    "--version",
    "--debug",
    "--checkopts",
    "--nocheckopts",
    "--seg",
    "--no-seg",
    "--wm",
    "--invol",
    "--stopmask",
    "--mmvol",
    "--cover-seg",
    "--rip-surf",
    "--rip-label",
    "--rip-overlay",
    "--max-cbv-dist",
    "--adgws",
    "--adgws-in",
    "--adgws-out",
    "--intensity",
    "--location",
    "--spring",
    "--tspring",
    "--nspring",
    "--curv",
    "--hinge",
    "--spring_nzr",
    "--repulse",
    "--surf-repulse",
    "--location-mov-len",
    "--n_averages",
    "--subiters",
    "--shrink",
    "--segvolname",
    "--involname",
    "--thickness",
    "--curv-map",
    "--area-map",
    "--fit",
    "--threads",
    "--nthreads",
    "--max-threads",
    "--max-threads-1",
    "--alt-border-low",
    "--local-max",
    "--target",
]; // (one list a line would be forty)

/// The options of FreeSurfer's program that are not written yet, by the letters they begin with.
const LATER: &[&str] = &[
    "--mm",
    "--cover",
    "--stop",
    "--rip-overlay",
    "--rip-wmsa",
    "--rip-lesion",
    "--rip-bg-lof",
    "--rip-bg-no-annot",
    "--rip-projection",
    "--smooth-after-rip",
    "--blend-surf",
    "--restore-255",
    "--no-intensity-proc",
    "--fill-lat-vents",
    "--first-peak-",
    "--white_border_low_factor",
    "--supiters",
    "--subiters",
    "--max_reductions",
    "--location",
    "--spring",
    "--hinge",
    "--shrink",
    "--tps",
    "--fit",
    "--adgws-out",
    "--s",
    "--segvolname",
    "--involname",
    "--alt-border-low",
    "--neg-sign",
    "--cbv-zero",
    "--debug-vertex",
    "--no-seg",
];

/// The end of a command line that cannot be read.
const REFUSED: Stop = Stop::Exit(255);

pub(crate) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        rest = after;
        let mut name = String::from_utf8_lossy(arg).into_owned();
        let lower = name.to_ascii_lowercase();
        if ANY_CASE.contains(&lower.as_str()) {
            name = lower;
        }
        // an option's one value
        let mut value = |p: &mut Process| match rest.split_first() {
            Some((v, more)) => {
                rest = more;
                Ok(v.clone())
            }
            _ => {
                p.put_err(b"ERROR: ");
                p.put_err(arg);
                p.put_err(b" flag needs 1 argument(s)\n");
                Err(REFUSED)
            }
        };
        let weight = |p: &mut Process, what: &str, v: &[u8], w: &mut f32| {
            if let Some(n) = sscanf_f64(v) {
                *w = n as f32;
            }
            p.put_out(format!("l_{what} = {}\n", text("%2.3f", (*w).into())).as_bytes());
        };
        match name.as_str() {
            "--help" => {
                p.put_out(HELP);
                return Err(Stop::Exit(1));
            }
            "--version" => {
                p.put_out(format!("{}\n", larmorx_fs_core::version::VERSION).as_bytes());
                return Err(Stop::Exit(0));
            }
            "--checkopts" => o.check_only = true,
            "--nocheckopts" => o.check_only = false,
            "--debug" => {}
            "--curv-map" | "--area-map" | "--thickness" => {
                let map = match name.as_str() {
                    "--curv-map" => Map::Curvature,
                    "--area-map" => Map::Area,
                    _ => Map::Thickness,
                };
                o.map = Some((map, rest.to_vec()));
                return Ok(o);
            }
            "--white" => o.kind = Some(Kind::White),
            "--pial" => o.kind = Some(Kind::Pial),
            "--lh" => o.side = Some(0),
            "--rh" => o.side = Some(1),
            "--i" => {
                o.input = Some(value(p)?);
                o.weights.tangential_spring = 0.3;
                o.weights.normal_spring = 0.3;
            }
            "--o" => o.output = Some(value(p)?),
            "--invol" => o.volume = Some(value(p)?),
            "--wm" => o.white_matter = Some(value(p)?),
            "--seg" => o.segmentation = Some(value(p)?),
            "--aparc" => o.parcellation = Some(value(p)?),
            "--adgws" | "--adgws-in" => {
                let v = value(p)?;
                o.stats = stats::read(&v);
                if o.stats.is_none() {
                    p.put_out(&[b"ERROR: reading ", &v[..], b"\n"].concat());
                    return Err(Stop::Exit(1));
                }
            }
            "--nsmooth" => o.smooth = sscanf_i32(&value(p)?).unwrap_or(o.smooth),
            "--rip-label" => {
                o.movable = Some(value(p)?);
                o.midline = false;
            }
            "--rip-midline" => o.midline = true,
            "--no-rip-midline" => o.midline = false,
            "--rip-bg" => o.basal_ganglia = true,
            "--no-rip-bg" => o.basal_ganglia = false,
            "--no-rip-freeze" => o.frozen = false,
            "--no-rip" => o.still = false,
            "--rip-surf" | "--ripsurface" => o.still_surface = Some(value(p)?),
            "--repulse-surf" => o.other_surface = Some(value(p)?),
            "--white-surf" => o.white_surface = Some(value(p)?),
            "--pin-medial-wall" => {
                let v = value(p)?;
                o.pinned = p.label_read(None, &v)?;
                if o.pinned.is_none() {
                    return Err(Stop::Exit(1));
                }
            }
            "--ripflag-out" => o.still_out = Some(value(p)?),
            "--local-max" => o.peaks_out = Some(value(p)?),
            "--target" => o.targets_out = Some(value(p)?),
            "--outvol" => o.volume_out = Some(value(p)?),
            "--outvol-only" => {
                o.volume_out = Some(value(p)?);
                o.volume_only = true;
            }
            "--threads" | "--nthreads" => o.threads = sscanf_i32(&value(p)?).unwrap_or(o.threads),
            "--max-threads" | "--max-threads-1" => {
                let all = std::thread::available_parallelism().map_or(1, |n| n.get() as i32);
                o.threads = (all - i32::from(name.ends_with("-1"))).max(1);
            }
            "--n_averages" => o.averages = sscanf_i32(&value(p)?).or(o.averages),
            "--max-cbv-dist" => o.farthest = sscanf_f64(&value(p)?).unwrap_or(o.farthest),
            "--intensity" => {
                let v = value(p)?;
                weight(p, "intensity", &v, &mut o.weights.intensity);
            }
            "--curv" => {
                let v = value(p)?;
                weight(p, "curv", &v, &mut o.weights.curvature);
            }
            "--tspring" => {
                let v = value(p)?;
                weight(p, "tspring", &v, &mut o.weights.tangential_spring);
            }
            "--nspring" => {
                let v = value(p)?;
                weight(p, "nspring", &v, &mut o.weights.normal_spring);
            }
            "--repulse" => {
                let v = value(p)?;
                weight(p, "repulse", &v, o.weights.repulsion.insert(0.0));
            }
            "--surf-repulse" => {
                let v = value(p)?;
                weight(p, "surf_repulse", &v, o.weights.other_repulsion.insert(0.0));
            }
            _ if LATER.iter().any(|l| name.starts_with(l)) => {
                return Err(later(p, &format!("the option {name}")));
            }
            _ => {
                p.put_err(&[b"ERROR: Option ", &arg[..], b" unknown\n"].concat());
                if is_single_dash(arg) {
                    p.put_err(&[b"       Did you really mean -", &arg[..], b" ?\n"].concat());
                }
                return Err(REFUSED);
            }
        }
    }
    Ok(o)
}
