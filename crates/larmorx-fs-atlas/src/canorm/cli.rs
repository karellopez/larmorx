// SPDX-License-Identifier: Apache-2.0
//! `mri_ca_normalize`'s command line (`specs/mri_ca_normalize.md` §1): the options, their messages,
//! and what a run takes from them.

use larmorx_core::defects::{FS_1465, FS_1474};
use larmorx_fs_core::Process;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;

use crate::em::cli::f;
use crate::em::program::{End, fatal, file_name};
use crate::mgh::Place;

/// What a structure's control points should have: the white matter's intensity.
pub const WHITE: f64 = 110.0;

/// A name from the command line; `None` where FreeSurfer reads past its arguments' end (`reproduce`).
pub type Name = Option<Vec<u8>>;

/// How a name is printed.
pub fn shown(name: &Name) -> &[u8] {
    name.as_deref().unwrap_or(b"(null)")
}

/// What the options ask for.
#[derive(Clone, Debug)]
pub struct Settings {
    pub names: Vec<Vec<u8>>,
    pub all_samples: Option<Name>,
    pub used_samples: Option<Name>,
    /// `-t2mask`, `-amask`: the T2 volume, the aparc+aseg, the threshold.
    pub t2: Option<(Name, Option<Name>, f64)>,
    pub wider: f64,
    pub mask: Option<Name>,
    /// `-aseg`'s segmentation.
    pub aseg: Option<Box<Mri>>,
    pub seg: Option<Name>,
    pub long: Option<Name>,
    pub keep_edits: bool,
    pub no_right: bool,
    pub no_left: bool,
    pub no_cerebellum: bool,
    pub points: Option<Name>,
    pub only_points: bool,
    pub sigma: f64,
    pub dilations: i32,
    pub voxel: Option<[i32; 3]>,
    pub tr: Option<f64>,
    pub te: Option<f64>,
    /// In radians.
    pub alpha: Option<f64>,
    pub example: Option<[Name; 2]>,
    pub renorm: Option<Name>,
    pub tissue_file: Option<Name>,
    pub prior: f32,
    pub novar: bool,
    pub read_control: Option<Name>,
    pub write_control: Option<Name>,
    pub write_passes: bool,
    pub passes: i32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            names: Vec::new(),
            all_samples: None,
            used_samples: None,
            t2: None,
            wider: 0.0,
            mask: None,
            aseg: None,
            seg: None,
            long: None,
            keep_edits: false,
            no_right: false,
            no_left: false,
            no_cerebellum: false,
            points: None,
            only_points: false,
            sigma: 4.0,
            dilations: 0,
            voxel: None,
            tr: None,
            te: None,
            alpha: None,
            example: None,
            renorm: None,
            tissue_file: None,
            prior: 0.6,
            novar: false,
            read_control: None,
            write_control: None,
            write_passes: false,
            passes: 3,
        }
    }
}

/// What reading the command line came to.
pub enum Parsed {
    Help,
    Done(Box<Settings>),
}

/// The options by name, and how many values each takes.
const NAMES: &[(&str, usize)] = &[
    ("FSAMPLES", 1),
    ("-HELP", 0),
    ("-USAGE", 0),
    ("T2MASK", 2),
    ("EXTRA_NORM", 1),
    ("AMASK", 3),
    ("MASK", 1),
    ("ASEG", 2),
    ("SEG", 1),
    ("LONG", 1),
    ("NOEDIT", 1),
    ("LH", 0),
    ("RH", 0),
    ("NOCEREBELLUM", 0),
    ("FONLY", 1),
    ("SIGMA", 1),
    ("DILATE", 1),
    ("DILATE_MASK", 1),
    ("DIAG", 1),
    ("DEBUG_VOXEL", 3),
    ("DEBUG_NODE", 3),
    ("TR", 1),
    ("EXAMPLE", 2),
    ("TE", 1),
    ("ALPHA", 1),
    ("NSAMPLES", 1),
    ("RENORM", 1),
    ("RENORMALIZE", 1),
    ("FLASH", 1),
    ("PRIOR", 1),
    ("NOVAR", 0),
];
/// The options by first letter.
const LETTERS: &[(&str, usize)] = &[
    ("R", 1),
    ("C", 1),
    ("W", 0),
    ("N", 1),
    ("F", 1),
    ("V", 1),
    ("?", 0),
    ("H", 0),
    ("U", 0),
    ("P", 1),
];

/// The status of a crash.
pub const CRASHED: i32 = 139;

/// A crash of FreeSurfer's: what its output still held is lost.
pub fn crash() -> End {
    End::Status(CRASHED)
}

/// An option's values, some past the arguments' end.
struct Values(Vec<Name>);

impl Values {
    fn name(&self, k: usize) -> Name {
        self.0[k].clone()
    }

    fn number(&self, k: usize) -> Result<f64, End> {
        match &self.0[k] {
            Some(v) => Ok(atof(v)),
            None => Err(crash()),
        }
    }

    fn whole(&self, k: usize) -> Result<i32, End> {
        match &self.0[k] {
            Some(v) => Ok(atoi(v)),
            None => Err(crash()),
        }
    }
}

/// A volume read by a name of the command line (`None`: it does not read).
pub fn read_volume(p: &mut Process, name: &Name, place: &Place) -> Result<Option<Mri>, End> {
    match name {
        Some(name) => Ok(p.mri_read(&file_name(name, place), ftype::UNKNOWN, true)?),
        None => Err(crash()),
    }
}

/// `<before><name><after>` as bytes.
pub fn with_name(before: &str, name: &Name, after: &str) -> Vec<u8> {
    [before.as_bytes(), shown(name), after.as_bytes()].concat()
}

/// Reads the options of `argv` (`argv[0]` the program), printing their messages.
pub fn parse(p: &mut Process, argv: &[Vec<u8>], place: &Place) -> Result<Parsed, End> {
    let mut s = Settings::default();
    let mut i = 1;
    while i < argv.len() && argv[i].first() == Some(&b'-') {
        let upper = argv[i].to_ascii_uppercase();
        let named = |of: &[(&'static str, usize)], what: &[u8]| {
            of.iter().find(|(n, _)| n.as_bytes() == what).copied()
        };
        let found = named(NAMES, &upper[1..])
            .or_else(|| upper.get(1..2).and_then(|first| named(LETTERS, first)));
        let Some((name, count)) = found else {
            p.flush();
            p.put_err(&[b"unknown option ".as_slice(), &upper, b"\n"].concat());
            return Err(End::Status(1));
        };
        if matches!(name, "-HELP" | "-USAGE" | "?" | "H" | "U") {
            return Ok(Parsed::Help);
        }
        let given = argv.len().saturating_sub(i + 1).min(count);
        let mut values: Vec<Name> = argv[i + 1..i + 1 + given]
            .iter()
            .cloned()
            .map(Some)
            .collect();
        if given < count {
            let defect = if count - given > 1 {
                &FS_1474
            } else {
                &FS_1465
            };
            p.note(
                defect,
                "an option without its values (FreeSurfer reads past its arguments)",
            );
            if !p.mode().reproduce() {
                p.flush();
                let text = [
                    p.progname.as_slice(),
                    b": option ",
                    &upper,
                    format!(" needs {count} value(s)\n").as_bytes(),
                ]
                .concat();
                p.put_err(&text);
                return Err(End::Status(1));
            }
            // the end marker, then the environment's strings
            values.push(None);
            values.resize(count, Some(Vec::new()));
        }
        i += 1 + count;
        let text = option(p, &mut s, name, &Values(values), place)?;
        if let Some(text) = text {
            p.put_out(&text);
            p.put_out(b"\n");
        }
    }
    s.names = argv.get(i..).unwrap_or(&[]).to_vec();
    Ok(Parsed::Done(Box::new(s)))
}

/// One option's effect; its message.
fn option(
    p: &mut Process,
    s: &mut Settings,
    name: &str,
    v: &Values,
    place: &Place,
) -> Result<Option<Vec<u8>>, End> {
    let text: Vec<u8> = match name {
        "FSAMPLES" => {
            s.all_samples = Some(v.name(0));
            with_name("writing control points to ", &v.name(0), "...")
        }
        "T2MASK" => {
            let least = v.number(1)?;
            s.t2 = Some((v.name(0), None, least));
            let after = format!(" thresholded at {} to mask input volume...", f("%f", least));
            with_name("using T2 volume ", &v.name(0), &after)
        }
        "AMASK" => {
            let least = v.number(2)?;
            s.t2 = Some((v.name(1), Some(v.name(0)), least));
            let after = format!(" thresholded at {} to mask input volume...", f("%f", least));
            let first = with_name("using aparc+aseg vol ", &v.name(0), " and T2 volume ");
            [first, with_name("", &v.name(1), &after)].concat()
        }
        "EXTRA_NORM" => {
            s.wider = v.number(0)?;
            let (lo, hi) = s.limits();
            format!(
                "expanding norm range to [{} --> {}]",
                f("%2.1f", lo),
                f("%2.1f", hi)
            )
            .into()
        }
        "MASK" => {
            s.mask = Some(v.name(0));
            with_name("using MR volume ", &v.name(0), " to mask input volume...")
        }
        "ASEG" => {
            let read = read_volume(p, &v.name(0), place)?;
            let Some(m) = read else {
                let text = with_name(": could not read aseg volume from ", &v.name(0), "");
                return Err(stop(p, codes::NO_FILE, &text));
            };
            s.aseg = Some(Box::new(m));
            let share = v.number(1)?;
            let before = format!(
                "using top {}% of white matter aseg volume ",
                f("%2.2f", 100.0 * share)
            );
            with_name(&before, &v.name(0), " to do first pass normalization...")
        }
        "SEG" => {
            s.seg = Some(v.name(0));
            with_name(
                "using segmentation volume ",
                &v.name(0),
                " to generate control points...",
            )
        }
        "LONG" => {
            s.long = Some(v.name(0));
            with_name(
                "using longitudinal segmentation volume ",
                &v.name(0),
                " to generate control points...",
            )
        }
        "NOEDIT" => {
            s.keep_edits = v.whole(0)? != 0;
            let not = if s.keep_edits { "not " } else { "" };
            format!("{not}removing edited off voxels in the mask").into()
        }
        "LH" => {
            s.no_right = true;
            "removing right hemisphere labels".into()
        }
        "RH" => {
            s.no_left = true;
            "removing left hemisphere labels".into()
        }
        "NOCEREBELLUM" => {
            s.no_cerebellum = true;
            "removing cerebellum from atlas".into()
        }
        "FONLY" => {
            (s.points, s.only_points) = (Some(v.name(0)), true);
            with_name("only using control points from file ", &v.name(0), "")
        }
        "F" => {
            s.points = Some(v.name(0));
            with_name(
                "reading manually defined control points from ",
                &v.name(0),
                "",
            )
        }
        "SIGMA" => {
            s.sigma = v.number(0)?;
            format!("smoothing bias field with sigma = {}", f("%2.1f", s.sigma)).into()
        }
        "DILATE" | "DILATE_MASK" => {
            s.dilations = v.number(0)? as i32;
            format!("dilating brain mask {} times", s.dilations).into()
        }
        "DIAG" => {
            let Some(name) = v.name(0) else {
                return Err(crash());
            };
            let text = with_name("opening diag file ", &v.name(0), " for writing");
            p.put_out(&text);
            p.put_out(b"\n");
            if let Err(e) = std::fs::write(place.path(&name), b"") {
                p.errno = e.raw_os_error().unwrap_or(2);
                let text = with_name(": could not open diag file ", &v.name(0), " for writing");
                return Err(stop(p, codes::NO_FILE, &text));
            }
            return Ok(None);
        }
        "DEBUG_VOXEL" | "DEBUG_NODE" => {
            let at = [v.whole(0)?, v.whole(1)?, v.whole(2)?];
            let what = if name == "DEBUG_VOXEL" {
                s.voxel = Some(at);
                "voxel"
            } else {
                "node"
            };
            format!("debugging {what} ({}, {}, {})", at[0], at[1], at[2]).into()
        }
        "TR" => {
            let tr = v.number(0)?;
            s.tr = Some(tr);
            format!("using TR={} msec", f("%2.1f", tr)).into()
        }
        "TE" => {
            let te = v.number(0)?;
            s.te = Some(te);
            format!("using TE={} msec", f("%2.1f", te)).into()
        }
        "ALPHA" => {
            let alpha = v.number(0)? * std::f64::consts::PI / 180.0;
            s.alpha = Some(alpha);
            let degrees = alpha * 180.0 / std::f64::consts::PI;
            format!("using alpha={} degrees", f("%2.0f", degrees)).into()
        }
        "EXAMPLE" => {
            s.example = Some([v.name(0), v.name(1)]);
            let first = with_name("using ", &v.name(0), " and ");
            let second = with_name(
                "",
                &v.name(1),
                " as example T1 and segmentations respectively.",
            );
            [first, second].concat()
        }
        "NSAMPLES" => {
            s.used_samples = Some(v.name(0));
            with_name(
                "writing  transformed normalization control points to ",
                &v.name(0),
                "...",
            )
        }
        "RENORM" | "RENORMALIZE" => {
            s.renorm = Some(v.name(0));
            with_name(
                "renormalizing using predicted intensity values in ",
                &v.name(0),
                "...",
            )
        }
        "FLASH" => {
            s.tissue_file = Some(v.name(0));
            with_name(
                "using FLASH forward model and tissue parms in ",
                &v.name(0),
                " to predict intensity values...",
            )
        }
        "PRIOR" => {
            s.prior = v.number(0)? as f32;
            let shown = f("%2.2f", f64::from(s.prior));
            format!("using prior threshold {shown}").into()
        }
        "NOVAR" => {
            s.novar = true;
            "not using variance estimates".into()
        }
        "R" => {
            s.read_control = Some(v.name(0));
            with_name("reading control point volume from ", &v.name(0), "")
        }
        "C" => {
            s.write_control = Some(v.name(0));
            with_name("writing control point volume to ", &v.name(0), "")
        }
        "W" => {
            s.write_passes = true;
            return Ok(None);
        }
        "N" => {
            s.passes = v.whole(0)?;
            format!("using {} regions/struct for normalization", s.passes).into()
        }
        "V" => {
            v.whole(0)?;
            return Ok(None);
        }
        // ("P", which is only printed)
        _ => {
            let share = v.number(0)?;
            format!(
                "using top {}% wm points as control points....",
                f("%2.1f", 100.0 * share)
            )
            .into()
        }
    };
    Ok(Some(text))
}

impl Settings {
    /// The intensities a control point may have (§9).
    pub fn limits(&self) -> (f64, f64) {
        (
            (1.0 - self.wider) * 0.8 * WHITE,
            (1.0 + self.wider) * 1.2 * WHITE,
        )
    }
}

/// `<program><text>`, a C-style fatal error.
pub fn stop(p: &mut Process, code: i32, text: &[u8]) -> End {
    let text = [p.progname.as_slice(), text].concat();
    fatal(p, code, &text)
}
