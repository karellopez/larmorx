// SPDX-License-Identifier: Apache-2.0
//! The command line of `mris_expand` (`specs/mris_expand.md` §1).

use larmorx_core::cscan::sscanf_f32;
use larmorx_core::defects::{FS_2061, FS_2062, FS_2065};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use crate::mris_curvature::text;

pub(crate) const USAGE: &[u8] = include_bytes!("usage.txt");
/// The status of a crash.
pub(super) const CRASH: i32 = 139;

/// Each vertex's own share of the thickness, drawn.
#[derive(Clone, Copy, Debug)]
pub(super) struct Drawn {
    /// Their deviation (0: none are drawn), the least and the largest.
    pub deviation: f32,
    pub limits: [f32; 2],
    pub averages: i32,
}

/// A vertex stops where a volume falls to a value.
pub(super) struct Intensity {
    pub value: f64,
    pub volume: Mri,
}

/// The weights of a step's terms.
#[derive(Clone, Copy, Debug)]
pub(super) struct Weights {
    pub location: f32,
    pub spring: f32,
    pub convexity: f32,
    pub normalized_spring: f32,
    pub normal_spring: f32,
    pub push: f32,
    pub curvature: f32,
    pub longest_spring: f32,
    pub tangential_spring: f32,
    pub angle: f32,
}

impl Weights {
    /// No weight but the pull's to the targets and the plain spring's.
    pub fn only_location(&self) -> bool {
        let others = [
            self.convexity,
            self.normalized_spring,
            self.normal_spring,
            self.push,
            self.curvature,
            self.longest_spring,
            self.tangential_spring,
            self.angle,
        ];
        others == [0.0; 8]
    }
}

pub(super) struct Options {
    /// `<mm>` is a share of the thickness.
    pub share: bool,
    /// Each vertex has a share of its own (`-tmap`), and not `<mm>` (a later `-thickness`; the shares are read or drawn all the same).
    pub own: bool,
    /// The volume of the shares; it is taken rather than drawn ones.
    pub map: Option<Vec<u8>>,
    pub drawn: Option<Drawn>,
    /// Where drawn shares are written.
    pub shares_to: Option<Vec<u8>>,
    pub thickness: Vec<u8>,
    pub pial: Vec<u8>,
    pub label: Option<Label>,
    /// The averages of the first round and of the last.
    pub averages: [i32; 2],
    pub surfaces: i32,
    pub smoothing: i32,
    pub dt: f64,
    pub hops: i32,
    pub original: Option<Vec<u8>>,
    pub intensity: Option<Intensity>,
    pub weights: Weights,
    /// The targets, how far they are, and the surface after every so many steps are written.
    pub snapshots: Option<i32>,
}

impl Options {
    /// The shares to be drawn, if any are.
    pub fn drawn(&self) -> Option<&Drawn> {
        self.drawn.as_ref().filter(|d| d.deviation != 0.0)
    }
}

impl Default for Options {
    fn default() -> Options {
        Options {
            share: false,
            own: false,
            map: None,
            drawn: None,
            shares_to: None,
            thickness: b"thickness".to_vec(),
            pial: b"pial".to_vec(),
            label: None,
            averages: [16, 0],
            surfaces: 1,
            smoothing: 0,
            dt: 0.25,
            hops: 2,
            original: None,
            intensity: None,
            weights: Weights {
                location: 1.0,
                spring: 0.05,
                convexity: 0.0,
                normalized_spring: 0.0,
                normal_spring: 0.0,
                push: 0.0,
                curvature: 0.0,
                longest_spring: 0.0,
                tangential_spring: 0.0,
                angle: 0.0,
            },
            snapshots: None,
        }
    }
}

/// What the program is called with after its options.
pub(super) struct Call<'a> {
    pub options: Options,
    pub surface: &'a [u8],
    pub distance: f32,
    pub output: &'a [u8],
}

/// An error of FreeSurfer's, after its message.
pub(super) fn failed(p: &mut Process, code: i32, parts: &[&[u8]]) -> Stop {
    let t = [&[&b"mris_expand: "[..]], parts].concat().concat();
    match p.error_exit(code, &t) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(codes::BAD_PARM & 255),
    }
}

/// An error of larmorx's own.
pub(super) fn refused(p: &mut Process, t: &str) -> Stop {
    p.put_err(format!("mris_expand: {t}\n").as_bytes());
    Stop::Exit(1)
}

fn usage(p: &mut Process, status: i32) -> Stop {
    p.put_out(USAGE);
    Stop::Exit(status)
}

/// The words that are options by themselves; any other one is taken by its first letter.
const WORDS: &[&str] = &[
    "thickness",
    "tmap",
    "wd",
    "thickness_name",
    "pial",
    "label",
    "navgs",
    "nbrs",
    "intensity",
    "location",
    "curv",
    "nspring",
    "tspring",
    "spring_norm",
    "angle",
    "pangle",
    "nltspring",
    "surf_repulse",
    "convex",
    "norm",
    "max_spring",
];

/// The values after an option, as FreeSurfer takes them.
struct Values<'a> {
    rest: &'a [Vec<u8>],
    option: &'a [u8],
}

impl<'a> Values<'a> {
    /// `n` words, or the crash of a program that reads one that is not there.
    fn take(&mut self, p: &mut Process, n: usize, what: &str) -> Result<&'a [Vec<u8>], Stop> {
        if self.rest.len() < n {
            if p.mode().reproduce() {
                p.note(&FS_2062, "FreeSurfer's crash");
                return Err(Stop::Exit(CRASH));
            }
            p.note(&FS_2062, "refused");
            let shown = String::from_utf8_lossy(self.option);
            return Err(refused(p, &format!("option {shown} needs {what}")));
        }
        let (own, more) = self.rest.split_at(n);
        self.rest = more;
        Ok(own)
    }

    fn whole(&mut self, p: &mut Process) -> Result<i32, Stop> {
        Ok(atoi(&self.take(p, 1, "a number")?[0]))
    }

    fn number(&mut self, p: &mut Process) -> Result<f32, Stop> {
        Ok(atof(&self.take(p, 1, "a number")?[0]) as f32)
    }

    /// A number as `sscanf` reads it: a text that is none leaves what was there.
    fn scanned(&mut self, p: &mut Process, had: f32) -> Result<f32, Stop> {
        Ok(sscanf_f32(&self.take(p, 1, "a number")?[0]).unwrap_or(had))
    }

    /// A name; one that is not given is FreeSurfer's `(null)`, and the usage follows then.
    fn name(&mut self) -> &'a [u8] {
        let Some((name, more)) = self.rest.split_first() else {
            return b"(null)";
        };
        self.rest = more;
        name
    }
}

pub(super) fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<Call<'a>, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some(name) = rest.first().and_then(|a| a.strip_prefix(b"-")) {
        let mut values = Values {
            rest: &rest[1..],
            option: &rest[0],
        };
        let lower = String::from_utf8_lossy(name).to_ascii_lowercase();
        let word = WORDS.iter().find(|w| **w == lower);
        let word = word.map_or_else(|| lower.chars().take(1).collect(), |w| (*w).to_owned());
        option(p, &mut o, &word, &mut values)?;
        rest = values.rest;
    }
    let [surface, distance, output] = rest else {
        return Err(usage(p, 1));
    };
    Ok(Call {
        options: o,
        surface,
        distance: atof(distance) as f32,
        output,
    })
}

fn option(p: &mut Process, o: &mut Options, word: &str, v: &mut Values) -> Result<(), Stop> {
    let two = |x: f32| text("%2.2f", x.into());
    let three = |x: f32| text("%2.3f", x.into());
    let say = |p: &mut Process, t: String| p.put_out(format!("{t}\n").as_bytes());
    let tell = |p: &mut Process, t: String| p.put_err(format!("{t}\n").as_bytes());
    let w = &mut o.weights;
    // a weight, and how FreeSurfer calls it
    let mut weight =
        |p: &mut Process, v: &mut Values, to: Option<fn(&mut Weights) -> &mut f32>, name: &str| {
            let x = v.number(p)?;
            tell(p, format!("l_{name} = {}", three(x)));
            match to {
                Some(to) => *to(w) = x,
                None => p.note(
                    &FS_2061,
                    format!("kept: l_{name} changes nothing [as the original]"),
                ),
            }
            Ok::<(), Stop>(())
        };
    match word {
        "location" => return weight(p, v, Some(|w| &mut w.location), "location"),
        "curv" => return weight(p, v, Some(|w| &mut w.curvature), "curv"),
        "nspring" => return weight(p, v, Some(|w| &mut w.normal_spring), "nspring"),
        "tspring" => return weight(p, v, Some(|w| &mut w.tangential_spring), "tspring"),
        "spring_norm" => return weight(p, v, Some(|w| &mut w.normalized_spring), "spring_norm"),
        "angle" => return weight(p, v, Some(|w| &mut w.angle), "angle"),
        "pangle" => return weight(p, v, None, "angle"),
        "nltspring" => return weight(p, v, None, "nltspring"),
        "surf_repulse" => return weight(p, v, None, "surf_repulse"),
        "r" => return weight(p, v, None, "repulse"),
        _ => {}
    }
    match word {
        "thickness" => {
            (o.share, o.own) = (true, false);
            say(p, "using distance as a % of thickness".into());
        }
        "tmap" => {
            let map = &v.take(p, 1, "a map")?[0];
            (o.share, o.own) = (true, true);
            if map.eq_ignore_ascii_case(b"random") {
                let d = v.take(p, 4, "a deviation, two limits and a count of averages")?;
                let [sd, low, high] = [0, 1, 2].map(|k| atof(&d[k]) as f32);
                let n = atoi(&d[3]);
                say(
                    p,
                    format!(
                        "creating random tmap in [{}, {}] with std {} and {n} averages",
                        two(low),
                        two(high),
                        two(sd)
                    ),
                );
                o.drawn = Some(Drawn {
                    deviation: sd,
                    limits: [low, high],
                    averages: n,
                });
            } else {
                p.put_out(
                    &[
                        b"reading thickness target percent map from ",
                        &map[..],
                        b"\n",
                    ]
                    .concat(),
                );
                o.map = Some(map.clone());
            }
        }
        "wd" => {
            let name = v.name();
            p.put_err(&[b"writing random tmap to ", name, b"\n"].concat());
            o.shares_to = Some(name.to_vec());
        }
        "thickness_name" => {
            o.thickness = v.name().to_vec();
            p.put_out(&[b"using thickness file ", &o.thickness[..], b"\n"].concat());
        }
        "pial" => {
            o.pial = v.name().to_vec();
            p.put_out(&[b"reading pial surface from ", &o.pial[..], b"\n"].concat());
        }
        "o" => {
            let name = v.name().to_vec();
            p.put_out(
                &[
                    b"reading original metric properties from ",
                    &name[..],
                    b"\n",
                ]
                .concat(),
            );
            o.original = Some(name);
        }
        "label" => {
            let name = &v.take(p, 1, "a label")?[0];
            let Some(label) = crate::mris_place_surface::read_label(p, name, false)? else {
                return Err(Stop::Exit(1));
            };
            p.put_out(&[b"Ripping vertices outside of label ", &name[..], b"\n"].concat());
            o.label = Some(label);
        }
        "navgs" => {
            let n = v.take(p, 2, "the most and the least averages")?;
            o.averages = [atoi(&n[0]), atoi(&n[1])];
            say(
                p,
                format!("using n_averages {} --> {}", o.averages[0], o.averages[1]),
            );
        }
        "nbrs" => {
            o.hops = v.whole(p)?;
            tell(p, format!("using neighborhood size = {}", o.hops));
        }
        "intensity" => {
            let of = v.take(p, 2, "a value and a volume")?;
            let (value, name) = (atof(&of[0]), &of[1][..]);
            let Some(volume) = crate::volumes::read_whole(p, name)? else {
                // (FreeSurfer's own message is made of one argument too few)
                p.note(&FS_2065, "the program and the volume named");
                let t = b"could not load target intensity volume ";
                return Err(failed(p, codes::NO_FILE, &[t, name]));
            };
            let t = format!(
                "cropping target locations to at intensity {} in ",
                text("%2.0f", value)
            );
            p.put_out(&[t.as_bytes(), name, b"\n"].concat());
            o.intensity = Some(Intensity { value, volume });
        }
        "convex" => {
            w.convexity = v.scanned(p, w.convexity)?;
            tell(p, format!("using l_convex = {}", three(w.convexity)));
        }
        "norm" => {
            w.push = v.scanned(p, w.push)?;
            tell(p, format!("using l_norm = {}", three(w.push)));
        }
        "max_spring" => {
            w.longest_spring = v.scanned(p, w.longest_spring)?;
            tell(
                p,
                format!("using l_max_spring = {}", three(w.longest_spring)),
            );
        }
        "n" => {
            o.surfaces = v.whole(p)?;
            say(
                p,
                format!("writing {} surfaces during expansion", o.surfaces),
            );
        }
        "a" => {
            o.smoothing = v.whole(p)?;
            say(
                p,
                format!(
                    "smoothing surface with {} iterations after expansion",
                    o.smoothing
                ),
            );
        }
        "t" => {
            o.dt = atof(&v.take(p, 1, "a number")?[0]);
            say(p, format!("setting dt = {}", text("%2.2f", o.dt)));
        }
        "s" => {
            w.spring = v.number(p)?;
            say(p, format!("setting spring term to {}", two(w.spring)));
        }
        "v" => {
            let n = v.whole(p)?;
            say(p, format!("debugging vertex {n}"));
            p.put_err(b"larmorx tells nothing about a single vertex: -v changes nothing else\n");
        }
        "w" => {
            let n = v.whole(p)?;
            say(
                p,
                format!("writing snapshots of expansion every {n} iterations"),
            );
            o.snapshots = Some(n);
        }
        "u" | "?" => return Err(usage(p, 0)),
        _ => {
            p.put_err(&[b"unknown option ", v.option, b"\n"].concat());
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}
