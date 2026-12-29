// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_place_surface.md` §1).
//!

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1235, FS_1553, FS_1554, FS_1863, FS_1877};
use larmorx_fs_core::cmdargs::is_single_dash;
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::romp::{MAX_THREADS, thread_count};
use larmorx_fs_core::{Process, Stop};

use super::contrast::{Contrast, Range};
use super::points::Wanted;
use super::stats::{GIVEN, Stats, at};
use super::{HELP, SEGMENTATION_FAULT, read_label, refuse, text};

/// Which surface is placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    White,
    Pial,
}

/// The weights of the terms that move a vertex, as options gave them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Weights {
    pub intensity: Option<f32>,
    pub location: Option<f32>,
    pub curvature: Option<f32>,
    pub spring: Option<f32>,
    pub stretch: Option<f32>,
    pub hinge: Option<f32>,
    pub tangential_spring: Option<f32>,
    pub normal_spring: Option<f32>,
    /// Between the surface's own vertices, and from the other surface.
    pub repulsion: Option<f32>,
    pub other_repulsion: Option<f32>,
}

/// What is a call of its own: the maps of finished surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Map {
    Curvature,
    Area,
    Thickness,
    /// Not a map: a surface moved by its edges' forces alone.
    Fit,
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// A map asked for, and the arguments after it.
    pub map: Option<(Map, Vec<Vec<u8>>)>,
    pub kind: Option<Kind>,
    /// 0 left, 1 right; and as the names of files say it.
    pub side: Option<i32>,
    pub side_name: Option<Vec<u8>>,
    /// The intensities' statistics, as a file and options set them.
    pub stats: Stats,
    /// The limits given one by one since a file of them was read, by their places.
    pub limits_given: Vec<(usize, f64)>,
    /// `--white_border_low` was given.
    pub border_low_given: bool,
    pub stats_out: Option<Vec<u8>>,
    pub input: Option<Vec<u8>>,
    pub output: Option<Vec<u8>>,
    pub volume: Option<Vec<u8>>,
    pub white_matter: Option<Vec<u8>>,
    pub segmentation: Option<Vec<u8>>,
    pub parcellation: Option<Vec<u8>>,
    /// The one of the surface the still vertices are looked for on.
    pub still_parcellation: Option<Vec<u8>>,
    pub smooth: i32,
    /// The smoothing after the vertices that stay are found, not before.
    pub smooth_late: bool,
    /// Another surface to begin nearer to, and how much of it.
    pub blend: Option<(f64, Vec<u8>)>,
    /// The vertices that may move, a label's file.
    pub movable: Option<Vec<u8>>,
    /// The vertices that may not, values beyond a half.
    pub overlay: Option<Vec<u8>>,
    pub midline: bool,
    pub basal_ganglia: bool,
    /// The lateral orbitofrontal region among those beside the basal ganglia.
    pub lateral_frontal: bool,
    /// Beside the basal ganglia wherever, not in some regions alone.
    pub any_region: bool,
    pub frozen: bool,
    pub hypointensities: bool,
    pub lesions: bool,
    /// Where along a normal labels are looked for: from, to, a step, mm.
    pub depths: [f64; 3],
    pub still_surface: Option<Vec<u8>>,
    pub other_surface: Option<Vec<u8>>,
    pub white_surface: Option<Vec<u8>>,
    pub pinned: Option<Label>,
    pub still_out: Option<Vec<u8>>,
    pub peaks_out: Option<Vec<u8>>,
    pub targets_out: Option<Vec<u8>>,
    pub volume_out: Option<Vec<u8>>,
    pub volume_only: bool,
    /// Voxels that begin as 255 are white matter.
    pub restore: bool,
    /// The lateral ventricles filled: how far, mm, the neighbourhood and the neighbours it takes.
    pub ventricles: Option<(f64, i32, i32)>,
    /// Without one the environment's `OMP_NUM_THREADS` (larmorx's `--n-threads`).
    pub threads: Option<i32>,
    pub weights: Weights,
    /// `--i` was given: weaker springs.
    pub mild_springs: bool,
    /// A second volume for the pial surface's targets, and its intensities' limits.
    pub second: Option<(Vec<u8>, Contrast)>,
    pub range: Range,
    pub averages: Option<i32>,
    /// How often a scale's surface is moved towards the same targets.
    pub times: i32,
    /// How much of the gray mean is in the white surface's lowest border intensity; the rest is of the white mean.
    pub border_factor: Option<f64>,
    /// The farthest a target may lie, mm (`--max-cbv-dist`).
    pub farthest: f64,
    /// A volume that ends the way in, by its file.
    pub stop: Option<Mri>,
    /// Vertices whose lowest border intensity is another, a label, and its factor.
    pub myelin: Option<(Vec<u8>, f64)>,
    pub first_peak: [bool; 2],
    pub turned: bool,
    /// The weights a second volume's targets bring, without one.
    pub modal: bool,
    /// Several volumes for the pial surface's targets: a T1, a T2, a FLAIR; and how unlikely cortex may be, a power of ten.
    pub refine: Option<[Option<Mri>; 3]>,
    pub least_gray: f64,
    /// A segmentation the surface shall lie around, and the targets at the volume's darkest places.
    pub cover: Option<Vec<u8>>,
    pub darkest: bool,
    /// The large triangles drawn together, those above so many deviations.
    pub shrink: f64,
    /// The longest way a step takes towards a place, mm.
    pub longest: f64,
    /// Points the surface shall pass through.
    pub points: Option<Wanted>,
    pub points_out: PointFiles,
    /// A subject, a hemisphere and the names of its surfaces.
    pub subject: Option<Vec<Vec<u8>>>,
    /// The names of the subject's segmentation and intensity volume, and whether its parcellation is wanted.
    pub names: [Vec<u8>; 2],
    pub with_regions: bool,
    /// FreeSurfer's own number of the vertex it tells about.
    pub watched: i32,
    pub check_only: bool,
}

/// What the points' last mapping is written to.
#[derive(Clone, Debug, Default)]
pub(crate) struct PointFiles {
    pub told: bool,
    pub targets: Option<Vec<u8>>,
    pub vertices: Option<Vec<u8>>,
    pub mask: Option<Vec<u8>>,
    pub ways: Option<Vec<u8>>,
    pub patch: Option<Vec<u8>>,
}

/// The longest way towards a target's place, mm, when nobody asks for another.
pub(crate) const LONGEST: f64 = 0.25;

impl Default for Options {
    fn default() -> Options {
        Options {
            map: None,
            kind: None,
            side: None,
            side_name: None,
            stats: Stats::default(),
            limits_given: Vec::new(),
            border_low_given: false,
            stats_out: None,
            input: None,
            output: None,
            volume: None,
            white_matter: None,
            segmentation: None,
            parcellation: None,
            still_parcellation: None,
            smooth: 0,
            smooth_late: false,
            blend: None,
            movable: None,
            overlay: None,
            midline: true,
            basal_ganglia: false,
            lateral_frontal: false,
            any_region: false,
            frozen: true,
            hypointensities: false,
            lesions: false,
            depths: [-2.0, 2.0, 0.5],
            still_surface: None,
            other_surface: None,
            white_surface: None,
            pinned: None,
            still_out: None,
            peaks_out: None,
            targets_out: None,
            volume_out: None,
            volume_only: false,
            restore: false,
            ventricles: None,
            threads: None,
            weights: Weights::default(),
            mild_springs: false,
            second: None,
            range: Contrast::T2.range(),
            averages: None,
            times: 1,
            border_factor: None,
            farthest: 5.0,
            stop: None,
            myelin: None,
            first_peak: [false; 2],
            turned: false,
            modal: false,
            refine: None,
            least_gray: 20.0,
            cover: None,
            darkest: false,
            shrink: -1.0,
            longest: LONGEST,
            points: None,
            points_out: PointFiles::default(),
            subject: None,
            names: [
                b"aseg.presurf.mgz".to_vec(),
                b"brain.finalsurfs.mgz".to_vec(),
            ],
            with_regions: false,
            watched: -1,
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
    "--mm-weights",
    "--mm-refine",
    "--mm-min-p-grey",
    "--tps",
    "--tps-debug",
    "--tps-targetpointset",
    "--tps-vertexpointset",
    "--tps-mask",
    "--tps-vector",
    "--tps-patch",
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
]; // (one list a line would be fifty)

impl Options {
    /// Whether the weights are those of a second volume's targets.
    pub fn is_modal(&self) -> bool {
        self.modal || self.second.is_some() || self.refine.is_some()
    }

    /// The threads to work on.
    pub fn threads(&self, p: &Process) -> usize {
        self.threads.map_or_else(
            || thread_count(p.env.get("OMP_NUM_THREADS")),
            |n| (n.max(1) as usize).min(MAX_THREADS),
        )
    }
}

/// The options whose value FreeSurfer reads without a look at whether one was given (FS-1553).
const UNCHECKED: &[&str] = &[
    "--mm-min-p-grey",
    "--mm-refine",
    "--location-mov-len",
    "--n_averages",
    "--subiters",
    "--shrink",
];

/// The end of a command line that cannot be read.
const REFUSED: Stop = Stop::Exit(255);

pub(crate) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    let mut told = false;
    while let Some((arg, after)) = rest.split_first() {
        if told {
            p.put_out(&[format!("{} ", rest.len()).as_bytes(), arg, b"\n"].concat());
        }
        rest = after;
        let mut name = String::from_utf8_lossy(arg).into_owned();
        let lower = name.to_ascii_lowercase();
        if ANY_CASE.contains(&lower.as_str()) {
            name = lower;
        }
        // an option's values
        let several = |p: &mut Process, n: usize, rest: &mut &[Vec<u8>]| {
            if rest.len() < n {
                let many = if n == 1 { "" } else { "s" };
                let need = format!(" flag needs {n} argument{many}\n");
                p.put_err(&[b"ERROR: ", &arg[..], need.as_bytes()].concat());
                return Err(REFUSED);
            }
            let (values, more) = rest.split_at(n);
            *rest = more;
            Ok(values.to_vec())
        };
        let weight = |p: &mut Process, what: &str, v: &[u8], w: &mut Option<f32>| {
            // (what is no number is 0; three of them keep what they had, and count as given all the same: observed)
            let keeps = matches!(what, "repulse" | "surf_repulse" | "location");
            let kept = if keeps { w.unwrap_or(0.0) } else { 0.0 };
            let v = sscanf_f64(v).map_or(kept, |v| v as f32);
            *w = Some(v);
            p.put_out(format!("l_{what} = {}\n", text("%2.3f", v.into())).as_bytes());
        };
        let limit = |v: &[u8]| sscanf_f64(v).unwrap_or(0.0);
        // the options FreeSurfer reads a value of without a look at whether there is one
        if UNCHECKED.contains(&name.as_str()) && rest.is_empty() {
            p.note(
                &FS_1553,
                if p.mode().reproduce() {
                    "status 139"
                } else {
                    "refused"
                },
            );
            if p.mode().reproduce() {
                return Err(Stop::Exit(SEGMENTATION_FAULT));
            }
            return Err(refuse(p, &format!("{name} flag needs 1 argument")));
        }
        let mut value = |p: &mut Process| several(p, 1, &mut rest).map(|mut v| v.remove(0));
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
            "--debug" => told = true,
            "--curv-map" | "--area-map" | "--thickness" | "--fit" => {
                let map = match name.as_str() {
                    "--curv-map" => Map::Curvature,
                    "--area-map" => Map::Area,
                    "--fit" => Map::Fit,
                    _ => Map::Thickness,
                };
                o.map = Some((map, rest.to_vec()));
                return Ok(o);
            }
            "--white" => o.kind = Some(Kind::White),
            "--pial" => o.kind = Some(Kind::Pial),
            "--lh" => (o.side, o.side_name) = (Some(0), Some(b"lh".to_vec())),
            "--rh" => (o.side, o.side_name) = (Some(1), Some(b"rh".to_vec())),
            "--i" => {
                o.input = Some(value(p)?);
                o.mild_springs = true;
            }
            "--o" => o.output = Some(value(p)?),
            "--invol" => o.volume = Some(value(p)?),
            "--wm" => o.white_matter = Some(value(p)?),
            "--seg" => o.segmentation = Some(value(p)?),
            "--aparc" => o.parcellation = Some(value(p)?),
            "--adgws" | "--adgws-in" => {
                let v = value(p)?;
                if !o.stats.read(p, &v) {
                    return Err(Stop::Exit(1));
                }
                o.border_low_given = false;
                o.limits_given.clear();
            }
            "--nsmooth" => o.smooth = sscanf_i32(&value(p)?).unwrap_or(o.smooth),
            "--no-seg" => o.segmentation = None,
            "--no-intensity-proc" => o.white_matter = None,
            "--adgws-out" => o.stats_out = Some(value(p)?),
            "--smooth-after-rip" => o.smooth_late = true,
            "--restore-255" => o.restore = true,
            "--white_border_low_factor" => {
                o.border_factor = sscanf_f64(&value(p)?).or(o.border_factor);
            }
            "--subiters" => o.times = sscanf_i32(&value(p)?).unwrap_or(o.times),
            "--rip-overlay" => o.overlay = Some(value(p)?),
            "--rip-bg-lof" => o.lateral_frontal = true,
            "--no-rip-bg-lof" => o.lateral_frontal = false,
            "--rip-bg-no-annot" => o.any_region = true,
            "--rip-freeze" => o.frozen = true,
            "--rip-wmsa" => o.hypointensities = true,
            "--no-rip-wmsa" => o.hypointensities = false,
            "--rip-lesion" => o.lesions = true,
            "--no-rip-lesion" => o.lesions = false,
            "--rip-label" => {
                o.movable = Some(value(p)?);
                o.midline = false;
            }
            "--rip-midline" => o.midline = true,
            "--no-rip-midline" => o.midline = false,
            "--rip-bg" => o.basal_ganglia = true,
            "--no-rip-bg" => o.basal_ganglia = false,
            "--no-rip-freeze" => o.frozen = false,
            "--no-rip" => {
                (o.midline, o.basal_ganglia, o.frozen) = (false, false, false);
                (o.hypointensities, o.lesions) = (false, false);
            }
            "--rip-projection" => {
                for (d, v) in o.depths.iter_mut().zip(several(p, 3, &mut rest)?) {
                    *d = sscanf_f64(&v).unwrap_or(*d);
                }
                // (FreeSurfer's search along a normal then never ends)
                if o.depths[2].is_nan() || o.depths[2] <= 0.0 {
                    p.note(&FS_1235, "refused, in both modes");
                    return Err(refuse(p, "--rip-projection needs a step above 0"));
                }
            }
            "--stopmask" => {
                let v = value(p)?;
                o.stop = Some(crate::volumes::read_whole(p, &v)?.ok_or(Stop::Exit(1))?);
            }
            "--alt-border-low" => {
                let v = several(p, 2, &mut rest)?;
                o.myelin = Some((v[0].clone(), sscanf_f64(&v[1]).unwrap_or(0.0)));
            }
            "--first-peak-d1" => o.first_peak[0] = true,
            "--first-peak-d2" => o.first_peak[1] = true,
            "--neg-sign" => {
                p.put_out(b"Settting MRIsampleVolumeDerivativeSign to -1\n");
                o.turned = true;
            }
            "--blend-surf" => {
                let v = several(p, 2, &mut rest)?;
                let of = sscanf_f64(&v[0]).unwrap_or(0.0);
                o.blend = Some((of, v[1].clone()));
            }
            "--fill-lat-vents" => {
                let v = several(p, 3, &mut rest)?;
                let whole = |k: usize| sscanf_i32(&v[k]).unwrap_or(0);
                o.ventricles = Some((sscanf_f64(&v[0]).unwrap_or(0.0), whole(1), whole(2)));
            }
            "--rip-surf" | "--ripsurface" => o.still_surface = Some(value(p)?),
            "--repulse-surf" => o.other_surface = Some(value(p)?),
            "--white-surf" => o.white_surface = Some(value(p)?),
            "--pin-medial-wall" => {
                let v = value(p)?;
                o.pinned = read_label(p, &v, true)?;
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
            "--threads" | "--nthreads" => o.threads = sscanf_i32(&value(p)?).or(o.threads),
            "--max-threads" | "--max-threads-1" => {
                let all = std::thread::available_parallelism().map_or(1, |n| n.get() as i32);
                o.threads = Some((all - i32::from(name.ends_with("-1"))).max(1));
            }
            "--n_averages" => o.averages = sscanf_i32(&value(p)?).or(o.averages),
            "--max-cbv-dist" => o.farthest = sscanf_f64(&value(p)?).unwrap_or(o.farthest),
            "--intensity" => {
                let v = value(p)?;
                weight(p, "intensity", &v, &mut o.weights.intensity);
            }
            "--location" => {
                let v = value(p)?;
                weight(p, "location", &v, &mut o.weights.location);
            }
            "--spring" => {
                let v = value(p)?;
                weight(p, "spring", &v, &mut o.weights.spring);
            }
            "--spring_nzr" => {
                let v = value(p)?;
                weight(p, "spring_nzr", &v, &mut o.weights.stretch);
            }
            "--hinge" => {
                let v = value(p)?;
                weight(p, "hinge", &v, &mut o.weights.hinge);
            }
            "--mmvol" => {
                let v = several(p, 2, &mut rest)?;
                let kind = match v[1].to_ascii_lowercase().as_slice() {
                    b"t2" => Contrast::T2,
                    b"flair" => Contrast::Flair,
                    _ => return Err(refuse(p, "mmvol must be either t2 or flair weighted")),
                };
                o.kind = Some(Kind::Pial);
                o.range = kind.range();
                o.second = Some((v[0].clone(), kind));
            }
            "--mm_min_inside" => o.range.inside[0] = limit(&value(p)?),
            "--mm_max_inside" => o.range.inside[1] = limit(&value(p)?),
            "--mm_min_outside" => o.range.outside[0] = limit(&value(p)?),
            "--mm_max_outside" => o.range.outside[1] = limit(&value(p)?),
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
                weight(p, "repulse", &v, &mut o.weights.repulsion);
            }
            "--surf-repulse" => {
                let v = value(p)?;
                weight(p, "surf_repulse", &v, &mut o.weights.other_repulsion);
            }
            "--no-pin-medial-wall" => o.pinned = None,
            "--sd" => {
                let v = value(p)?;
                p.put_out(&[b"using ", &v[..], b" as SUBJECTS_DIR...\n"].concat());
                p.env.set(b"SUBJECTS_DIR", &v);
            }
            limit if GIVEN.contains(&limit) => {
                let v = sscanf_f64(&value(p)?).unwrap_or(0.0);
                let k = GIVEN.iter().position(|g| *g == limit).unwrap_or(0);
                o.stats.numbers[at::WHITE + k] = v;
                o.limits_given.push((at::WHITE + k, v));
                o.border_low_given |= limit == "--white_border_low";
            }
            "--cbv-zero" => o.darkest = true,
            "--no-cbv-zero" => o.darkest = false,
            "--cover-seg" | "--cover_seg" => o.cover = Some(value(p)?),
            "--shrink" => o.shrink = sscanf_f64(&value(p)?).unwrap_or(o.shrink),
            "--location-mov-len" => {
                let v = value(p)?;
                let long = match sscanf_f64(&v) {
                    Some(v) => v,
                    None if p.mode().reproduce() => {
                        p.note(&FS_1554, "0");
                        0.0
                    }
                    None => {
                        p.note(&FS_1554, "refused");
                        return Err(refuse(p, "--location-mov-len needs a number"));
                    }
                };
                p.put_out(
                    format!("Setting LOCATION_MOVE_LEN to {}\n", text("%g", long)).as_bytes(),
                );
                if long != LONGEST {
                    if p.mode().reproduce() {
                        p.note(&FS_1863, "0.25 mm all the same");
                    } else {
                        p.note(&FS_1863, "the length given is used");
                        o.longest = long;
                    }
                }
            }
            "--mm-weights" => o.modal = true,
            "--mm-min-p-grey" => o.least_gray = limit(&value(p)?),
            "--mm-refine" => {
                let count = limit(&value(p)?) as i32;
                let mut volumes = [None, None, None];
                let mut lost = false;
                for _ in 0..count {
                    if rest.len() < 2 {
                        // (FreeSurfer reads on where there is nothing)
                        let how = if p.mode().reproduce() {
                            "status 139"
                        } else {
                            "refused"
                        };
                        p.note(&FS_1553, how);
                        if p.mode().reproduce() {
                            return Err(Stop::Exit(SEGMENTATION_FAULT));
                        }
                        return Err(refuse(p, "--mm-refine needs a kind and a volume for each"));
                    }
                    let v = several(p, 2, &mut rest)?;
                    let kind = match v[0].to_ascii_lowercase().as_slice() {
                        b"t1" => 0,
                        b"t2" => 1,
                        b"flair" => 2,
                        _ => return Err(refuse(p, "mmvol must be either t2 or flair weighted")),
                    };
                    let shown = ["T1", "T2", "FLAIR"][kind];
                    p.put_out(&[format!("{kind} {shown} ").as_bytes(), &v[1], b"\n"].concat());
                    let read = crate::volumes::read_whole(p, &v[1])?;
                    if read.is_none() && !p.mode().reproduce() {
                        p.note(&FS_1877, "refused");
                        return Err(Stop::Exit(1));
                    }
                    lost |= read.is_none();
                    volumes[kind] = read;
                }
                o.kind = Some(Kind::Pial);
                o.refine = Some(if lost { [None, None, None] } else { volumes });
            }
            "--tps" => {
                if rest.len() < 8 {
                    p.put_out(b"--tps weight pointset nhops fill01 angleprune01 AngleDegThresh distprune01 DistMmThresh\n  also --tps-debug --tps-targetpoinset --tps-vertexpointset --tps-mask --tps-vector --tps-patch\n");
                }
                let v = several(p, 8, &mut rest)?;
                o.points = Some(Wanted::read(p, &v)?);
            }
            "--tps-debug" => o.points_out.told = true,
            "--tps-targetpointset" => o.points_out.targets = Some(value(p)?),
            "--tps-vertexpointset" => o.points_out.vertices = Some(value(p)?),
            "--tps-mask" => o.points_out.mask = Some(value(p)?),
            "--tps-vector" => o.points_out.ways = Some(value(p)?),
            "--tps-patch" => o.points_out.patch = Some(value(p)?),
            "--s" => {
                let v = several(p, 4, &mut rest)?;
                o.side = match &v[1][..] {
                    b"lh" => Some(0),
                    b"rh" => Some(1),
                    _ => None,
                };
                o.side_name = Some(v[1].clone());
                o.subject = Some(v);
            }
            "--segvolname" => o.names[0] = value(p)?,
            "--involname" => o.names[1] = value(p)?,
            "--use-aparc" => o.with_regions = true,
            // (FreeSurfer then tells of the vertex at every step and prints its licence file: larmorx says that it does not)
            "--debug-vertex" => {
                o.watched = limit(&value(p)?) as i32;
                p.put_out(format!("Gdiag_no set to {}\n", o.watched).as_bytes());
                p.put_err(b"larmorx tells nothing about a single vertex: --debug-vertex changes only the lines that name it\n");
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
