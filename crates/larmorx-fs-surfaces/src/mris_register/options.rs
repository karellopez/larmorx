// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_register.md` §1).

use std::sync::Arc;

use larmorx_core::cscan::{sscanf_f32, sscanf_i32};
use larmorx_core::defects::{FS_1584, FS_1585};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::maths::histo::DIAG_WRITE;
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::energy::Weights;

use super::HELP;
use super::fields::{self, Field, NAMES};
use super::held::{self, Held, Labels};
use crate::mris_inflate::text;
use crate::mris_sphere::options::{Way, too_long, whole};

/// FreeSurfer's buffer for a name.
pub(super) const BUFFER: usize = 1024;
/// The most widths a command line may give.
const MOST_WIDTHS: usize = 10;

/// How a feature is normalized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Norm {
    Mean,
    Median,
    /// Not at all.
    No,
}

/// What the options ask for.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// Curvatures cut to -1, 0 and 1 (`-trinarize`).
    pub threshold: f32,
    pub norm: Norm,
    /// The rings distances are kept to, how many vertices of each (`-vnum`).
    pub rings: i32,
    pub each: i32,
    /// The widths of the maps' blur, pixels.
    pub widths: Vec<f32>,
    pub widths_given: bool,
    pub annotation: Option<Vec<u8>>,
    pub label: Option<Vec<u8>>,
    /// Degrees.
    pub rotate: [f32; 3],
    pub mirror: bool,
    /// The transform whose rotation turns the surface (`-reg`).
    pub transform: Option<Vec<u8>>,
    pub least_angle: f32,
    pub largest_angle: f32,
    pub angles: i32,
    pub jacobian: Option<Vec<u8>>,
    pub weights: Weights,
    /// A weight was given: the program's own stay.
    pub weighted: bool,
    /// Without the first rotation; from the inflated surface on; without the sulcal depth; the last curvature.
    pub stay: bool,
    pub inflated: bool,
    pub no_depth: bool,
    pub bend: bool,
    /// The surfaces used end before this one (0: three).
    pub surfaces: i32,
    /// The curvatures' files; where there is none it is worked out of the original surface.
    pub curvature: [Option<Vec<u8>>; 3],
    pub threads: Option<i32>,
    pub way: Way,
    pub momentum: f64,
    pub dt: f64,
    pub increase: f64,
    pub decrease: f64,
    pub error_ratio: f64,
    pub unfold: bool,
    pub start: Option<Vec<u8>>,
    pub hops: i32,
    pub tolerance: f64,
    pub canonical: Vec<u8>,
    pub original: Vec<u8>,
    pub averages: i32,
    pub steps: i32,
    pub scale: f32,
    pub passes: i32,
    pub external: f64,
    /// Registrations with weaker and weaker distances first (`-multi_scale`).
    pub scales: i32,
    /// Each number replaced by its own map's (`-nonmax`).
    pub nonmax: bool,
    /// The surface's curvature, which nothing reads (`-c`).
    pub source: Option<Vec<u8>>,
    /// The template is a subject's sphere (`-1`), its features those of these surfaces where no curvature file is named.
    pub subject: bool,
    pub others: [Vec<u8>; 3],
    /// No step turns a face over (`-topology`).
    pub careful: bool,
    /// A smoothness that varies from vertex to vertex (`-vsmooth`).
    pub uneven: bool,
    /// The tolerance is the same for every number of averages (the scales' registrations).
    pub flat: bool,
    /// Several fields in place of the three features, the folder of the overlays among them, the registration made twice (`-addframe`,
    /// `-overlay`, `-distance`, `-overlay-dir`, `-init`).
    pub fields: Vec<Field>,
    pub overlays: Option<Vec<u8>>,
    pub again: bool,
    /// Labels held in place (`-L`).
    pub labels: Labels,
    /// The log, the features' files, and a snapshot after so many steps (`-w`).
    pub every: Option<i32>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            threshold: 0.0,
            norm: Norm::Mean,
            rings: -10,
            each: 10,
            widths: vec![4.0, 2.0, 1.0, 0.5],
            widths_given: false,
            annotation: None,
            label: None,
            rotate: [0.0; 3],
            mirror: false,
            transform: None,
            least_angle: 0.5,
            largest_angle: 64.0,
            angles: 8,
            jacobian: None,
            weights: Weights {
                distance: 5.0,
                parea: 0.1,
                nonlinear_area: 1.0,
                correlation: 1.0,
                ..Weights::default()
            },
            weighted: false,
            stay: false,
            inflated: false,
            no_depth: false,
            bend: true,
            surfaces: 0,
            curvature: [Some(b"inflated.H".to_vec()), Some(b"sulc".to_vec()), None],
            threads: None,
            way: Way::Line,
            momentum: 0.95,
            dt: 0.9,
            increase: 1.0,
            decrease: 1.0,
            error_ratio: 1.1,
            unfold: true,
            start: None,
            hops: 1,
            tolerance: 0.5,
            canonical: b"sphere".to_vec(),
            original: b"smoothwm".to_vec(),
            averages: 1024,
            steps: 25,
            scale: 1.0,
            passes: 4,
            external: 10_000.0,
            scales: 0,
            nonmax: false,
            source: None,
            subject: false,
            others: ["inflated", "smoothwm", "smoothwm"].map(|n| n.as_bytes().to_vec()),
            careful: false,
            uneven: false,
            flat: false,
            fields: Vec::new(),
            overlays: None,
            again: false,
            labels: Labels::default(),
            every: None,
        }
    }
}

impl Options {
    /// The settings' bits.
    pub fn flags(&self) -> u32 {
        [
            (self.bend, 16),
            (self.stay, 32),
            (self.no_depth, 256),
            (self.inflated, 512),
            (self.careful, 8192),
            (self.flat, 32_768),
        ]
        .into_iter()
        .map(|(on, bit)| if on { bit } else { 0 })
        .sum()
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
    /// The option's value; FreeSurfer crashes without one, and what it had said is lost.
    fn value(&mut self, p: &mut Process) -> Result<&'a [u8], Stop> {
        if let Some((v, more)) = self.rest.split_first() {
            self.rest = more;
            return Ok(v);
        }
        if p.mode().reproduce() {
            p.note(&FS_1584, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1584, "an error and the help");
        p.put_err(&[b"mris_register: option ", self.option, b" needs a value\n"].concat());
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

    /// A name FreeSurfer copies into `room` bytes (FS-1585).
    fn copied(&mut self, p: &mut Process, room: usize) -> Result<Option<Vec<u8>>, Stop> {
        let name = self.kept(p)?;
        if name.as_ref().is_some_and(|n| n.len() >= room) {
            too_long(p, &FS_1585)?;
        }
        Ok(name)
    }

    fn name(&mut self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        Ok(self.value(p)?.to_vec())
    }

    /// A name FreeSurfer only keeps: without one it goes on with no name at all, and to its help.
    fn kept(&mut self, p: &mut Process) -> Result<Option<Vec<u8>>, Stop> {
        if self.rest.is_empty() && p.mode().reproduce() {
            p.note(
                &FS_1584,
                "a name that is not there taken for none, as FreeSurfer does",
            );
            return Ok(None);
        }
        self.name(p).map(Some)
    }
}

/// The fields `-addframe` knows.
const FIELDS: &[u8] = b"\nMultiframe Mode:\nUse -addframe option to add extra-fields into average atlas\n\t-addframe which_field where_in_atlas l_corr l_pcorr\n\tfield code:\n\
\t      field 0 is '(null)' (type = 0)\n\t      field 1 is 'sulc' (type = 0)\n\t      field 2 is '(null)' (type = 0)\n\t      field 3 is 'graymid' (type = 0)\n\
\t      field 4 is 'T1mid' (type = 0)\n\t      field 5 is 'T2mid' (type = 0)\n\t      field 6 is 'PDmid' (type = 0)\n\t      field 7 is 'amygdala_dist' (type = 1)\n\
\t      field 8 is 'hippocampus_dist' (type = 1)\n\t      field 9 is 'pallidum_dist' (type = 1)\n\t      field 10 is 'putamen_dist' (type = 1)\n\
\t      field 11 is 'caudate_dist' (type = 1)\n\t      field 12 is 'latventricle_dist' (type = 1)\n\t      field 13 is 'inflatventricle_dist' (type = 1)\n";

/// The options and the names after them.
#[allow(clippy::too_many_lines)]
pub(crate) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut overlay_weight = 1f32;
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
        let two = |v: f64| text("%2.2f", v);
        // (what is printed, what is reported)
        let (mut told, mut said) = (String::new(), String::new());
        let named = |before: &str, name: &[u8], after: &str| {
            [before.as_bytes(), name, after.as_bytes()].concat()
        };
        let shown = |before: &str, name: &Option<Vec<u8>>, after: &str| {
            named(before, name.as_deref().unwrap_or(b"(null)"), after)
        };
        match lower.as_str() {
            "-help" | "-usage" => return Err(help(p)),
            "-version" => {
                p.put_err(&[&Process::version_line(super::PROGRAM.as_bytes())[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
            "trinarize" => {
                o.threshold = w.float(p)? as f32;
                told = format!(
                    "binarizing curvatures with threshold = {}",
                    text("%f", o.threshold.into())
                );
            }
            "median" => {
                o.norm = Norm::Median;
                told = "using median normalization".into();
            }
            "nonorm" => {
                o.norm = Norm::No;
                told = "disabling normalization".into();
            }
            "vnum" | "distances" => {
                let (a, b) = (w.float(p)?, w.float(p)?);
                (o.rings, o.each) = (whole(p, a), whole(p, b));
                said = format!("nbr size = {}, max neighbors = {}", o.rings, o.each);
            }
            "sigma" => {
                if !std::mem::replace(&mut o.widths_given, true) {
                    o.widths.clear();
                }
                if o.widths.len() >= MOST_WIDTHS {
                    let t = format!("mris_register: too many sigmas specified ({MOST_WIDTHS})\n");
                    p.error_exit(codes::NO_MEMORY, t.as_bytes())?;
                    return Err(Stop::Exit(254));
                }
                o.widths.push(w.float(p)? as f32);
            }
            "vector" => {
                p.put_err(FIELDS);
                return Err(Stop::Exit(1));
            }
            "annot" => {
                o.annotation = w.kept(p)?;
                p.put_err(&shown("zeroing medial wall in ", &o.annotation, "\n"));
            }
            "keep-label" => {
                o.label = w.kept(p)?;
                p.put_out(&shown("keep_label ", &o.label, "\n"));
            }
            "rotate" => {
                o.rotate = [w.float(p)?, w.float(p)?, w.float(p)?].map(|v| v as f32);
                let [a, b, c] = o.rotate.map(|v| two(v.into()));
                said = format!("rotating brain by ({a}, {b}, {c})");
            }
            "reverse" => {
                o.mirror = true;
                said = "mirror image reversing brain before morphing...".into();
            }
            "min_degrees" | "max_degrees" => {
                let v = w.float(p)? as f32;
                let which = &lower[..3];
                *(if which == "min" {
                    &mut o.least_angle
                } else {
                    &mut o.largest_angle
                }) = v;
                said = format!(
                    "setting {which} angle for search to {} degrees",
                    two(v.into())
                );
            }
            "nangles" => {
                o.angles = w.int(p)?;
                said = format!("setting # of angles/search per scale to {}", o.angles);
            }
            "jacobian" => {
                o.jacobian = w.kept(p)?;
                p.put_out(&shown(
                    "writing out jacobian of mapping to ",
                    &o.jacobian,
                    "\n",
                ));
            }
            "dist" | "area" | "parea" | "nlarea" | "spring" | "corr" => {
                o.weighted = true;
                let k = &mut o.weights;
                let v = match lower.as_str() {
                    "spring" => {
                        let v = w.weight(p, k.spring as f32)?;
                        k.spring = v.into();
                        v
                    }
                    name => {
                        let k = match name {
                            "dist" => &mut k.distance,
                            "area" => &mut k.area,
                            "parea" => &mut k.parea,
                            "nlarea" => &mut k.nonlinear_area,
                            _ => &mut k.correlation,
                        };
                        *k = w.weight(p, *k)?;
                        *k
                    }
                };
                let using = if lower == "dist" { "" } else { "using " };
                said = format!("{using}l_{lower} = {}", three(v.into()));
            }
            "norot" => {
                o.stay = true;
                said = "disabling initial rigid alignment...".into();
            }
            "inflated" | "noinflated" => {
                o.inflated = lower == "inflated";
                said = "using inflated surface for initial alignment".into();
            }
            "multi_scale" => {
                o.scales = w.int(p)?;
                said = format!("using {} scales for morphing", o.scales);
            }
            "nsurfaces" => {
                o.surfaces = w.int(p)?;
                said = format!("using {} surfaces/curvatures for alignment", o.surfaces);
            }
            "infname" => {
                // (its `.H` goes into the same bytes)
                let n = w.copied(p, BUFFER - 2)?;
                let after = " as inflated surface name, and using it for initial alignment\n";
                p.put_out(&shown("using ", &n, after));
                if let Some(n) = n {
                    o.curvature[0] = Some(named("", &n, ".H"));
                }
                o.inflated = true;
            }
            "nosulc" => {
                o.no_depth = true;
                said = "disabling initial sulc alignment...".into();
            }
            "sulc" => {
                let n = w.name(p)?;
                p.put_err(&named("using ", &n, " to replace 'sulc' alignment\n"));
                o.curvature[1] = Some(n);
            }
            "curv0" | "curv1" | "curv2" => {
                let k = usize::from(lower.as_bytes()[4] - b'0');
                let n = w.name(p)?;
                p.put_err(&named(
                    "using ",
                    &n,
                    &format!(" as curvature function for surface {k}.\n"),
                ));
                o.curvature[k] = Some(n);
            }
            // (the surfaces of `-1`'s template)
            "surf0" | "surf1" | "surf2" => {
                let after = format!(" as input surface {}.\n", &lower[4..]);
                let n = w.kept(p)?;
                p.put_err(&shown("using ", &n, &after));
                if let Some(n) = n {
                    o.others[usize::from(lower.as_bytes()[4] - b'0')] = n;
                }
            }
            "threads" => o.threads = Some(w.int(p)?),
            "lm" => {
                o.way = Way::Line;
                said = "integrating with line minimization".into();
            }
            "search" => {
                o.way = Way::Search;
                said = "integrating with binary search line minimization".into();
            }
            "adaptive" => {
                o.way = Way::Adaptive;
                said = "using adaptive time step integration".into();
            }
            "dt" => {
                o.dt = w.float(p)?;
                said = format!("momentum with dt = {}", two(o.dt));
            }
            "dt_inc" | "dt_dec" | "error_ratio" => {
                let v = w.float(p)?;
                let (k, what) = match lower.as_str() {
                    "error_ratio" => (&mut o.error_ratio, "error_ratio"),
                    "dt_inc" => (&mut o.increase, "dt_increase"),
                    _ => (&mut o.decrease, "dt_decrease"),
                };
                *k = v;
                said = format!("{what}={}", three(v));
            }
            "remove_negative" => {
                o.unfold = w.int(p)? != 0;
                let not = if o.unfold { "" } else { "not " };
                said = format!("{not}removing negative triangles with iterative smoothing");
            }
            "curv" | "nocurv" => {
                o.bend = lower == "curv";
                let how = if o.bend { "using" } else { "NOT using" };
                said = format!("{how} smoothwm curvature for final alignment");
            }
            "sreg" => {
                o.start = w.kept(p)?;
                let before = "starting registration with coordinates in  ";
                p.put_err(&shown(before, &o.start, "\n"));
            }
            "nbrs" => {
                o.hops = w.int(p)?;
                said = format!("using neighborhood size={}", o.hops);
            }
            "tol" => {
                let v = w.value(p)?;
                let Some(t) = sscanf_f32(v) else {
                    let t = named("mris_register: could not scan tol from ", v, "");
                    p.error_exit(codes::BAD_PARM, &t)?;
                    return Err(Stop::Exit(252));
                };
                o.tolerance = t.into();
                said = format!("using tol = {}", text("%2.2e", o.tolerance));
            }
            "canon" => {
                let n = w.kept(p)?;
                p.put_err(&shown("using ", &n, " for canonical properties...\n"));
                o.canonical = n.unwrap_or(o.canonical);
            }
            "nonmax" => {
                o.nonmax = true;
                said = "applying nonmax supporession prior to registration".into();
            }
            "ocorr" => {
                let v = w.float(p)?;
                overlay_weight = v as f32;
                told = format!(
                    "setting overlay correlation coefficient to {}",
                    text("%2.1f", v)
                );
                said = format!("dt_decrease={}", three(o.decrease));
            }
            "init" => {
                o.again = true;
                said = "use initial registration".into();
            }
            "rusage" => {
                w.kept(p)?;
            }
            "overlay-dir" => o.overlays = Some(w.name(p)?),
            "topology" => {
                o.careful = true;
                said = "preserving the topology of positive area triangles".into();
            }
            "lap" => {
                // (kept as a float)
                o.weights.laplacian = f64::from(w.float(p)? as f32);
                said = format!("l_laplacian = {}", three(o.weights.laplacian));
            }
            "vsmooth" => {
                o.uneven = true;
                told = "using space/time varying smoothness weighting".into();
            }
            "reg" => o.transform = w.kept(p)?,
            "addframe" => {
                let (f, place) = (w.int(p)?, w.int(p)?);
                let [weight, polar] = [w.float(p)?, w.float(p)?].map(|v| (v as f32).max(0.0));
                let Some(name) = usize::try_from(f).ok().and_then(|f| NAMES.get(f)) else {
                    p.put_err(b"\nERROR: unknown field\n");
                    return Err(Stop::Exit(255));
                };
                said = format!(
                    "adding field {f} ({}) with location {place} in the atlas",
                    name.unwrap_or("(null)")
                );
                let number = f as usize;
                if o.fields.iter().any(|f| f.number == number) {
                    p.put_err(format!("{said}\nERROR: field already exists\n").as_bytes());
                    return Err(Stop::Exit(1));
                }
                let overlay = None;
                fields::add(
                    p,
                    &mut o,
                    Field {
                        number,
                        place,
                        weight,
                        polar,
                        overlay,
                    },
                )?;
            }
            "overlay" | "distance" => {
                let name = w.name(p)?;
                let averages = w.float(p)?;
                let averages = whole(p, averages);
                p.put_out(&named(
                    "reading overlay from ",
                    &name,
                    &format!(" and smoothing it {averages} times\n"),
                ));
                let there = o.fields.iter().filter(|f| f.overlay.is_some()).count();
                let f = Field {
                    number: if lower == "overlay" { 14 } else { 15 },
                    place: there as i32,
                    weight: overlay_weight,
                    polar: 0.0,
                    overlay: Some((name, averages)),
                };
                fields::add(p, &mut o, f)?;
            }
            _ => match name.first().map(u8::to_ascii_uppercase) {
                Some(b'O') => {
                    let n = w.kept(p)?;
                    p.put_err(&shown("using ", &n, " for original properties...\n"));
                    o.original = n.unwrap_or(o.original);
                }
                Some(b'C') => o.source = w.copied(p, BUFFER)?,
                Some(b'P') => {
                    o.passes = w.int(p)?;
                    said = format!("limiting unfolding to {} passes", o.passes);
                }
                Some(b'S') => {
                    o.scale = w.float(p)? as f32;
                    said = format!("scaling distances by {}", two(o.scale.into()));
                }
                Some(b'M') => {
                    o.way = Way::Momentum;
                    o.momentum = w.float(p)?;
                    said = format!("momentum = {}", two(f64::from(o.momentum as f32)));
                }
                Some(b'E') => {
                    o.external = w.float(p)?;
                    told = format!("setting l_external = {}", text("%2.1f", o.external));
                }
                Some(b'V') => p.gdiag_no = w.int(p)?,
                Some(b'W') => {
                    let n = sscanf_i32(w.value(p)?).unwrap_or(0);
                    o.every = Some(n);
                    p.gdiag |= DIAG_SHOW | DIAG_WRITE;
                    said = format!("using write iterations = {n}");
                }
                Some(b'A') => {
                    o.averages = sscanf_i32(w.value(p)?).unwrap_or(o.averages);
                    said = format!("using n_averages = {}", o.averages);
                }
                Some(b'N') => {
                    o.steps = sscanf_i32(w.value(p)?).unwrap_or(o.steps);
                    said = format!("using niterations = {}", o.steps);
                }
                Some(b'1') => {
                    o.subject = true;
                    told = "treating target as a single subject's surface...".into();
                }
                Some(b'L') => {
                    let these = [w.value(p)?, w.value(p)?, w.value(p)?];
                    if o.labels.held.len() >= held::MOST {
                        let t = b"mris_register: too many labels specified (100 max)";
                        p.error_exit(codes::NO_FILE, t)?;
                        return Err(Stop::Exit(255));
                    }
                    let label = Held::read(p, these)?;
                    o.labels.held.push(Arc::new(label));
                }
                Some(b'?' | b'H' | b'U') => return Err(help(p)),
                _ => {
                    p.put_err(&named("unknown option ", arg, "\n"));
                    return Err(Stop::Exit(1));
                }
            },
        }
        if !told.is_empty() {
            p.put_out(format!("{told}\n").as_bytes());
        }
        if !said.is_empty() {
            p.put_err(format!("{said}\n").as_bytes());
        }
    }
    if !o.weighted {
        o.weights.parea = 0.2;
    }
    o.labels.weight = o.external;
    Ok((o, w.rest))
}
