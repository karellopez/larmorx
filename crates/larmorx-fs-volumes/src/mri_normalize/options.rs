// SPDX-License-Identifier: Apache-2.0
//! `mri_normalize`'s command line (`specs/mri_normalize.md` §1): the options, done and told as they
//! are read.

use larmorx_core::cscan::strtol10;
use larmorx_core::defects::FS_1016;
use larmorx_fs_core::clib::{atof, atoi, strerror};
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::{Process, Stop};

use super::atlas::Brain;
use super::{PROGRAM, failed, within};
use crate::text::{doubles, floats};
use crate::transform::apart;

/// The most surfaces of a command line.
const SURFACES: usize = 10;
/// What stands for a name that is not there.
const NONE: &[u8] = b"(null)";

/// The volumes `-r`, `-l`, `-w` name: the control points' and the bias field's.
pub(super) type Pair = [Option<Vec<u8>>; 2];

/// The command line's settings.
pub(super) struct Options {
    pub no_1d: bool,
    pub t2: bool,
    pub suppress: bool,
    pub erosions: i32,
    pub renorm: Option<Option<Vec<u8>>>,
    pub check: Option<(Option<Vec<u8>>, [f32; 2])>,
    pub control_out: Option<Option<Vec<u8>>>,
    pub mask: Option<Option<Vec<u8>>>,
    /// `-atlas`.
    pub brain: Option<Brain>,
    pub gradient: f32,
    pub passes: i32,
    pub snr: bool,
    pub sigma: f32,
    pub gentle_with_points: bool,
    pub conform: bool,
    pub labels: Option<Option<Vec<u8>>>,
    pub gentle: bool,
    pub label: Option<Label>,
    pub only_points: bool,
    pub points: Option<Option<Vec<u8>>>,
    pub prune: i32,
    pub read: Option<Pair>,
    /// The volumes read are those of a longitudinal stream (`-l`).
    pub longitudinal: bool,
    pub written: Pair,
    /// What `-surface` writes its control points and bias field to: the names of the last `-r`, `-l` or `-w`.
    pub beside: Pair,
    pub above: f32,
    pub below: f32,
    pub steepest: f32,
    pub surfaces: Vec<within::Given>,
    /// `-interior`: two white surfaces.
    pub interior: Option<[Vec<u8>; 2]>,
    /// How deep inside a surface a control point lies, mm.
    pub least_distance: f64,
    /// `-mask_sigma`: the smoothing, and the gradient a control point stays below.
    pub mask_sigma: [f32; 2],
    /// `-mask_orig`: a volume, and the value a control point needs there.
    pub mask_original: Option<(Option<Vec<u8>>, f32)>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            no_1d: false,
            t2: false,
            suppress: true,
            erosions: 0,
            renorm: None,
            check: None,
            control_out: None,
            mask: None,
            brain: None,
            gradient: -1.0,
            passes: 2,
            snr: false,
            sigma: 8.0,
            gentle_with_points: true,
            conform: false,
            labels: None,
            gentle: false,
            label: None,
            only_points: false,
            points: None,
            prune: 0,
            read: None,
            longitudinal: false,
            written: [None, None],
            beside: [None, None],
            above: 25.0,
            below: 10.0,
            steepest: 1.0,
            surfaces: Vec::new(),
            interior: None,
            least_distance: 2.5,
            mask_sigma: [0.0; 2],
            mask_original: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    No1d,
    T1,
    T2,
    Suppress,
    Erode,
    Renorm,
    Check,
    Atlas,
    ControlOut,
    Mask,
    NoSkull,
    Gradient,
    MaskSigma,
    MaskOriginal,
    Surface,
    Distance,
    Interior,
    Mprage,
    DarkGrey,
    Monkey,
    Snr(bool),
    Sigma,
    GentleWithPoints(bool),
    Conform(bool),
    Labels,
    Gentle,
    Label { only: bool },
    Points { only: bool },
    Seed,
    Voxel,
    OtherVoxel,
    Prune,
    Read { longitudinal: bool },
    Write,
    Above,
    Below,
    Steepest,
    Passes,
    Help,
}

/// What an option's argument is.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    /// A name kept for later.
    Name,
    /// A number, or a file read at once.
    Needed,
}
use Is::{Name, Needed};

/// The options' names after their dash, in FreeSurfer's order.
const NAMES: &[(&str, Act, &[Is])] = &[
    ("no1d", Act::No1d, &[]),
    ("T1", Act::T1, &[]),
    ("T2", Act::T2, &[]),
    ("PD", Act::T2, &[]),
    ("nonmax_suppress", Act::Suppress, &[Needed]),
    ("erode", Act::Erode, &[Needed]),
    ("renorm", Act::Renorm, &[Name]),
    ("checknorm", Act::Check, &[Name, Needed, Needed]),
    ("atlas", Act::Atlas, &[Needed, Needed, Needed]),
    ("C", Act::ControlOut, &[Name]),
    ("mask", Act::Mask, &[Name]),
    ("noskull", Act::NoSkull, &[]),
    ("grad", Act::Gradient, &[Needed]),
    ("mask_sigma", Act::MaskSigma, &[Needed, Needed]),
    ("mask_orig", Act::MaskOriginal, &[Name, Needed]),
    ("surface", Act::Surface, &[Name, Needed]),
    ("min_dist", Act::Distance, &[Needed]),
    ("interior", Act::Interior, &[Name, Name]),
    ("mgh_mprage", Act::Mprage, &[]),
    ("mprage", Act::Mprage, &[]),
    ("washu_mprage", Act::DarkGrey, &[]),
    ("monkey", Act::Monkey, &[]),
    ("nosnr", Act::Snr(false), &[]),
    ("snr", Act::Snr(true), &[]),
    ("sigma", Act::Sigma, &[Needed]),
    ("no-gentle-cp", Act::GentleWithPoints(false), &[]),
    ("gentle-cp", Act::GentleWithPoints(true), &[]),
    ("conform", Act::Conform(true), &[]),
    ("noconform", Act::Conform(false), &[]),
    ("aseg", Act::Labels, &[Name]),
    ("segmentation", Act::Labels, &[Name]),
    ("gentle", Act::Gentle, &[]),
    ("label", Act::Label { only: false }, &[Needed]),
    ("lonly", Act::Label { only: true }, &[Needed]),
    ("label_only", Act::Label { only: true }, &[Needed]),
    ("labelonly", Act::Label { only: true }, &[Needed]),
    ("file_only", Act::Points { only: true }, &[Name]),
    ("fonly", Act::Points { only: true }, &[Name]),
    ("fileonly", Act::Points { only: true }, &[Name]),
    ("seed", Act::Seed, &[Needed]),
    ("-help", Act::Help, &[]),
    ("-usage", Act::Help, &[]),
];

/// The options known by their first letter alone.
const LETTERS: &[(u8, Act, &[Is])] = &[
    (b'D', Act::Voxel, &[Needed, Needed, Needed]),
    (b'V', Act::OtherVoxel, &[Needed, Needed, Needed]),
    (b'P', Act::Prune, &[Needed]),
    (
        b'R',
        Act::Read {
            longitudinal: false,
        },
        &[Name, Name],
    ),
    (b'L', Act::Read { longitudinal: true }, &[Name, Name]),
    (b'W', Act::Write, &[Name, Name]),
    (b'F', Act::Points { only: false }, &[Name]),
    (b'A', Act::Above, &[Needed]),
    (b'B', Act::Below, &[Needed]),
    (b'G', Act::Steepest, &[Needed]),
    (b'N', Act::Passes, &[Needed]),
    (b'U', Act::Help, &[]),
    (b'H', Act::Help, &[]),
    (b'?', Act::Help, &[]),
];

/// An option's arguments, those that are there.
struct Given<'a>(&'a [Vec<u8>]);

impl Given<'_> {
    fn name(&self, k: usize) -> Option<Vec<u8>> {
        self.0.get(k).cloned()
    }

    fn shown(&self, k: usize) -> &[u8] {
        self.0.get(k).map_or(NONE, Vec::as_slice)
    }

    fn whole(&self, k: usize) -> i32 {
        self.0.get(k).map_or(0, |w| atoi(w))
    }

    fn number(&self, k: usize) -> f64 {
        self.0.get(k).map_or(0.0, |w| atof(w))
    }

    fn single(&self, k: usize) -> f32 {
        narrow(self.number(k))
    }
}

/// The help, and the end of the program with status 0.
pub(super) fn help(p: &mut Process) -> Stop {
    p.put_out(include_bytes!("help.txt"));
    Stop::Exit(0)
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
        let named = NAMES
            .iter()
            .find(|(known, ..)| stricmp(name, known.as_bytes()) == 0)
            .map(|&(_, act, takes)| (act, takes));
        let letter = name.first().map(u8::to_ascii_uppercase);
        let by_letter = || LETTERS.iter().find(|&&(l, ..)| Some(l) == letter);
        let Some((act, takes)) = named.or_else(|| by_letter().map(|&(_, act, takes)| (act, takes)))
        else {
            p.put_out(&[b"unknown option ", &arg[..], b"\n"].concat());
            return Err(Stop::Exit(1));
        };
        let given = &after[..takes.len().min(after.len())];
        rest = &after[given.len()..];
        if given.len() < takes.len() {
            if takes[given.len()] == Needed {
                p.note(&FS_1016, "an error (FreeSurfer's program crashes)");
                let text = [
                    PROGRAM.as_bytes(),
                    b": option ",
                    arg,
                    b" needs more arguments\n",
                ];
                p.put_err(&text.concat());
                return Err(Stop::Exit(1));
            }
            let how =
                "an argument that is not there: no name, 0 (FreeSurfer's: from its environment)";
            p.note(&FS_1016, how);
        }
        option(p, &mut o, act, &Given(given))?;
    }
    Ok((o, rest))
}

/// One option with its arguments.
fn option(p: &mut Process, o: &mut Options, act: Act, g: &Given) -> Result<(), Stop> {
    let mut say = |text: &str| p.put_out(format!("{text}\n").as_bytes());
    match act {
        Act::Help => return Err(help(p)),
        Act::No1d => {
            o.no_1d = true;
            say("disabling 1d normalization...");
        }
        Act::T1 => {
            o.t2 = false;
            say("assuming in vivo T1 contrast");
        }
        Act::T2 => {
            o.t2 = true;
            say("assuming T2/PD contrast");
        }
        Act::Suppress => {
            o.suppress = g.whole(0) != 0;
            let what = if o.suppress { "using" } else { "disabling" };
            say(&format!("{what} nonmaximum suppression"));
        }
        Act::Erode => {
            o.erosions = g.whole(0);
            let n = o.erosions;
            say(&format!("eroding interior of surface {n} times"));
        }
        Act::Renorm => {
            o.renorm = Some(g.name(0));
            told(
                p,
                b"renormalizing using voxels that are 110 in ",
                g.shown(0),
                b"\n",
            );
        }
        Act::Check => {
            let range = [g.single(1), g.single(2)];
            o.check = Some((g.name(0), range));
            let what = "removing control points that are not in [%2.0f %2.f] in ";
            told(p, &floats(what, &range), g.shown(0), b"\n");
        }
        Act::Atlas => {
            let [atlas, transform] = [0, 1].map(|k| g.shown(k).to_vec());
            let distance = g.whole(2);
            let first = [b"reading gca and atlas transform from ", &atlas[..]].concat();
            told(p, &first, b" and ", &[&transform[..], b"\n"].concat());
            let read = crate::atlas::read(p, &atlas);
            let moved = p.transform_read(&transform)?;
            let to = format!(" and setting brain distance to {distance} voxels\n");
            let first = [b"reading gca from ", &atlas[..], b", xform from "].concat();
            told(p, &first, &transform, to.as_bytes());
            let (Some(read), Some(moved)) = (read, moved) else {
                let what = [
                    &b"could not read gca ("[..],
                    &atlas,
                    b") or transform (",
                    &transform,
                    b")\n",
                ]
                .concat();
                return Err(failed(p, codes::NO_FILE, &what));
            };
            o.brain = Some(Brain {
                atlas: read,
                transform: moved,
                distance,
            });
        }
        Act::ControlOut => {
            o.control_out = Some(g.name(0));
            let what = b"Writing output control points volume to ";
            told(p, what, g.shown(0), b"\n");
        }
        Act::Mask => {
            o.mask = Some(g.name(0));
            let after = b" to mask input volume...\n";
            told(p, b"using MR volume ", g.shown(0), after);
        }
        Act::NoSkull => say("assuming input volume has been skull stripped"),
        Act::Gradient => {
            o.gradient = g.single(0);
            let what = "using gradient volume thresholded at %2.1f to prevent control points from crossing edges...\n";
            p.put_out(&floats(what, &[o.gradient]));
        }
        Act::MaskSigma => {
            let what =
                "smoothing input volume with sigma = %2.3f mm and thresholding at %2.0f for mask\n";
            o.mask_sigma = [g.single(0), g.single(1)];
            p.put_out(&floats(what, &o.mask_sigma));
        }
        Act::MaskOriginal => {
            o.mask_original = Some((g.name(0), g.single(1)));
            let what = "removing control points that are below %2.3f in ";
            told(p, &floats(what, &[g.single(1)]), g.shown(0), b"\n");
        }
        Act::Distance => {
            let kind = if o.suppress {
                " nonmaximum suppressed"
            } else {
                ""
            };
            let what =
                format!("retaining {kind} points that are at least %2.3fmm from the boundary\n");
            o.least_distance = g.number(0);
            p.put_out(&doubles(&what, &[o.least_distance]));
        }
        Act::Surface => {
            if o.surfaces.len() == SURFACES {
                let text = format!("too many surfaces ({SURFACES}) specified");
                p.error_exit(codes::NO_MEMORY, text.as_bytes())?;
            }
            let to = g.shown(1);
            let Some(read) = p.transform_read(to)? else {
                let what = [PROGRAM.as_bytes(), b":could not load xform from ", to].concat();
                p.error_exit(codes::NO_FILE, &what)?;
                return Err(Stop::Exit(codes::NO_FILE & 0xff));
            };
            let moved = to != b"identity.nofile";
            o.surfaces.push(within::Given {
                name: g.shown(0).to_vec(),
                transform: moved.then_some(read),
            });
        }
        Act::Interior => {
            let names = [g.shown(0), b" and ", g.shown(1)].concat();
            told(p, b"using surfaces ", &names, b" to compute wm interior\n");
            o.interior = Some([0, 1].map(|k| g.shown(k).to_vec()));
        }
        Act::Mprage => {
            o.below = 15.0;
            say("assuming input volume is MGH (Van der Kouwe) MP-RAGE");
        }
        Act::DarkGrey => {
            o.below = 22.0;
            say("assuming input volume is WashU MP-RAGE (dark GM)");
        }
        Act::Monkey => {
            (o.no_1d, o.passes) = (true, 1);
            say(
                "disabling 1D normalization and setting niter=1, make sure to use -f to specify control points",
            );
        }
        Act::Snr(on) => {
            o.snr = on;
            let what = if on { "enabling" } else { "disabling" };
            say(&format!("{what} SNR normalization"));
        }
        Act::Sigma => {
            o.sigma = g.single(0);
            let what = "using Gaussian smoothing of bias field, sigma=%2.3f\n";
            p.put_out(&floats(what, &[o.sigma]));
        }
        Act::GentleWithPoints(on) => o.gentle_with_points = on,
        Act::Conform(on) => {
            o.conform = on;
            let not = if on { "" } else { "not " };
            say(&format!(
                "{not}interpolating and embedding volume to be 256^3..."
            ));
        }
        Act::Labels => {
            o.labels = Some(g.name(0));
            say("using segmentation for initial intensity normalization");
        }
        Act::Gentle => {
            o.gentle = true;
            say("performing kinder gentler normalization...");
        }
        Act::Label { only } => {
            let name = g.shown(0);
            let what: &[u8] = if only {
                b"only applying control points from label file "
            } else {
                b"reading control points from label file "
            };
            told(p, what, name, b"\n");
            if only {
                (o.only_points, o.no_1d) = (true, true);
            }
            o.label = label(p, name)?;
            if o.label.is_none() {
                let text = [PROGRAM.as_bytes(), b": could not read label from ", name];
                p.error_exit(codes::NO_FILE, &text.concat())?;
            }
        }
        Act::Points { only } => {
            o.points = Some(g.name(0));
            told(p, b"using control points from file ", g.shown(0), b"...\n");
            if only {
                (o.only_points, o.no_1d) = (true, true);
                p.put_out(b"only using file control points...\n");
            }
        }
        Act::Seed => {
            p.set_random_seed(g.0.first().map_or(0, |w| strtol10(w).0));
            let n = g.whole(0);
            p.put_out(format!("setting seed for random number genererator to {n}\n").as_bytes());
        }
        Act::Voxel => {
            p.gvoxel = [0, 1, 2].map(|k| g.whole(k));
            let [x, y, z] = p.gvoxel;
            p.put_out(format!("debugging voxel ({x}, {y}, {z})\n").as_bytes());
        }
        Act::OtherVoxel => {
            p.gvertex = [0, 1, 2].map(|k| g.whole(k));
            let [x, y, z] = p.gvertex;
            p.put_out(format!("debugging alternative voxel ({x}, {y}, {z})\n").as_bytes());
        }
        Act::Prune => {
            let n = g.whole(0);
            o.prune = if n == 0 { -1 } else { n };
            let how = if n > 0 { "on" } else { "off" };
            p.put_out(format!("turning control point pruning {how}\n").as_bytes());
        }
        Act::Read { longitudinal } => {
            (o.read, o.longitudinal) = (Some([g.name(0), g.name(1)]), longitudinal);
            if longitudinal {
                o.no_1d = true;
            } else {
                o.beside = [g.name(0), g.name(1)];
            }
            let names = [g.shown(1), b" and ctrl points from ", g.shown(0)].concat();
            told(p, b"reading bias field from ", &names, b"\n");
        }
        Act::Write => {
            o.written = [g.name(0), g.name(1)];
            o.beside = o.written.clone();
            told(p, b"writing ctrl pts to   ", g.shown(0), b"\n");
            told(p, b"writing bias field to ", g.shown(1), b"\n");
        }
        Act::Above | Act::Below => {
            let v = g.single(0);
            let side = if act == Act::Above { "above" } else { "below" };
            if act == Act::Above {
                o.above = v;
            } else {
                o.below = v;
            }
            let what = format!("using control point with intensity %2.1f {side} target.\n");
            p.put_out(&floats(&what, &[v]));
        }
        Act::Steepest => {
            o.steepest = g.single(0);
            p.put_out(&floats("using max gradient = %2.3f\n", &[o.steepest]));
        }
        Act::Passes => {
            o.passes = g.whole(0);
            let n = o.passes;
            p.put_out(format!("performing 3d normalization {n} times\n").as_bytes());
        }
    }
    Ok(())
}

fn told(p: &mut Process, before: &[u8], name: &[u8], after: &[u8]) {
    p.put_out(&[before, name, after].concat());
}

/// A label's file.
fn label(p: &mut Process, name: &[u8]) -> Result<Option<Label>, Stop> {
    const INVALID: i32 = 22;
    let (read, out, err) = apart(p, |p| p.label_read(None, name));
    p.put_out(&out);
    let perror = format!("{}\n", strerror(p.errno)).into_bytes();
    if !matches!(read, Ok(None)) || !err.starts_with(&perror) {
        p.put_err(&err);
        return read;
    }
    // the C library's `perror`, the first to write on standard error, leaves another `errno`
    // (observed), which the messages after it show
    let shown = |e: i32| format!("error: {}\n", strerror(e)).into_bytes();
    let (from, to) = (shown(p.errno), shown(INVALID));
    let at = err.windows(from.len()).position(|w| w == from);
    let at = at.unwrap_or(err.len());
    p.put_err(&err[..at]);
    if let Some(rest) = err.get(at + from.len()..) {
        p.put_err(&[&to[..], rest].concat());
    }
    p.errno = INVALID;
    read
}
