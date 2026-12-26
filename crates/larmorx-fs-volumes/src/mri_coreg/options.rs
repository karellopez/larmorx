// SPDX-License-Identifier: Apache-2.0
//! `mri_coreg`'s command line (`specs/mri_coreg.md` §1).

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1313, FS_1314};
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::{Process, Stop};

use super::{HELP, USAGE, VERSION, alone, failed, say};
use crate::text::doubles;

/// Which of a transform's twelve parameters are fitted, in the order of the search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schema {
    /// The first ones.
    First = 1,
    /// For slices of one plane: two shifts and a turn.
    ColumnsAndSlices = 2,
    /// Shifts, turns and the third scale.
    ThirdScale = 3,
    ColumnsAndRows = 4,
    /// ... with two scales and a shear.
    ColumnsAndRowsAffine = 5,
}

impl Schema {
    /// The places of its parameters among the twelve.
    pub fn places(self, count: i32) -> Vec<usize> {
        match self {
            Schema::First => (0..count.clamp(0, 12) as usize).collect(),
            Schema::ColumnsAndSlices => vec![0, 2, 4],
            Schema::ThirdScale => vec![0, 1, 2, 3, 4, 5, 8],
            Schema::ColumnsAndRows => vec![0, 1, 5],
            Schema::ColumnsAndRowsAffine => vec![0, 1, 5, 6, 7, 9],
        }
    }

    /// The third coordinate of a sample is not looked at.
    pub fn flat(self) -> bool {
        !matches!(self, Schema::First | Schema::ThirdScale)
    }
}

pub struct Options {
    pub moving: Option<Vec<u8>>,
    pub reference: Option<Vec<u8>>,
    pub output: Option<Vec<u8>>,
    pub register_file: Option<Vec<u8>>,
    pub subject: Option<Vec<u8>>,
    pub reference_mask: Option<Vec<u8>>,
    pub moving_mask: Option<Vec<u8>>,
    pub count: i32,
    pub schema: Schema,
    pub separations: Vec<i32>,
    pub tolerance: f64,
    pub line_tolerance: f64,
    pub most_iterations: i32,
    pub brute_force: bool,
    pub limit: f64,
    pub samples: i32,
    pub percent: f64,
    pub seed: i32,
    pub move_samples: bool,
    pub move_values: bool,
    pub moving_dither: Option<Vec<u8>>,
    pub smooth: bool,
    pub reference_width: Option<f64>,
    pub outside: bool,
    pub centres: bool,
    pub centroids: bool,
    pub parameters: [f64; 12],
    pub initial: Option<Vec<u8>>,
    pub initial_only: bool,
    pub scanner: bool,
    pub conform: bool,
    pub parameter_file: Option<Vec<u8>>,
    pub cost_file: Option<Vec<u8>>,
    pub log_file: Option<Vec<u8>>,
    pub initial_cost_file: Option<Vec<u8>>,
    pub moving_output: Option<Vec<u8>>,
    pub threads: Option<i32>,
    pub check_only: bool,
    pub debug: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            moving: None,
            reference: None,
            output: None,
            register_file: None,
            subject: None,
            reference_mask: None,
            moving_mask: None,
            count: 6,
            schema: Schema::First,
            separations: Vec::new(),
            tolerance: 1e-7,
            line_tolerance: 1e-3,
            most_iterations: 4,
            brute_force: true,
            limit: 30.0,
            samples: 30,
            percent: 99.99,
            seed: 53,
            move_samples: true,
            move_values: true,
            moving_dither: None,
            smooth: true,
            reference_width: None,
            outside: false,
            centres: true,
            centroids: false,
            parameters: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
            initial: None,
            initial_only: false,
            scanner: false,
            conform: false,
            parameter_file: None,
            cost_file: None,
            log_file: None,
            initial_cost_file: None,
            moving_output: None,
            threads: None,
            check_only: false,
            debug: false,
        }
    }
}

/// The options with the values each needs; [`EXACT`]'s are compared as they stand.
const OPTIONS: &[(&str, usize)] = &[
    ("--help", 0),
    ("--version", 0),
    ("--debug", 0),
    ("--checkopts", 0),
    ("--nocheckopts", 0),
    ("--mov", 1),
    ("--ref", 1),
    ("--targ", 1),
    ("--reg", 1),
    ("--lta", 1),
    ("--regdat", 1),
    ("--s", 1),
    ("--sd", 1),
    ("-SDIR", 1),
    ("--ref-mask", 1),
    ("--no-ref-mask", 0),
    ("--mov-mask", 1),
    ("--dof", 1),
    ("--6", 0),
    ("--9", 0),
    ("--12", 0),
    ("--zscale", 0),
    ("--xztrans+yrot", 0),
    ("--2dz", 0),
    ("--xytrans+zrot", 0),
    ("--xytrans+zrot+xyscale+xyshear", 0),
    ("--sep", 1),
    ("--ftol", 1),
    ("--linmintol", 1),
    ("--nitersmax", 1),
    ("--bf", 0),
    ("--no-bf", 0),
    ("--bf-lim", 1),
    ("--bf-nsamp", 1),
    ("--sat", 1),
    ("--seed", 1),
    ("--no-coord-dither", 0),
    ("--no-intensity-dither", 0),
    ("--no-dither", 0),
    ("--mov-idither", 1),
    ("--no-smooth", 0),
    ("--ref-fwhm", 1),
    ("--mov-oob", 0),
    ("--no-mov-oob", 0),
    ("--cras0", 0),
    ("--centroid", 0),
    ("--no-cras0", 0),
    ("--regheader", 0),
    ("--trans", 3),
    ("--rot", 3),
    ("--scale", 3),
    ("--shear", 3),
    ("--init-reg", 1),
    ("--init-reg-save", 1),
    ("--init-reg-save-only", 1),
    ("--ras2ras", 0),
    ("--conf-ref", 0),
    ("--params", 1),
    ("--final-cost", 1),
    ("--log-cost", 1),
    ("--init-cost-only", 1),
    ("--movout", 1),
    ("--threads", 1),
    ("--nthreads", 1),
    ("--rusage", 1),
    ("--diag", 1),
    ("--diag-show", 0),
    ("--diag-verbose", 0),
    ("--mat2par", 1),
    ("--mat2par-vox", 1),
    ("--mat2rot", 2),
    ("--par2mat", 15),
    ("--lrrev", 2),
    ("--rms", 2),
    ("--landmarks", 6),
    ("--landmarks-2d", 6),
];
const EXACT: [&str; 5] = [
    "--sd",
    "-SDIR",
    "--no-coord-dither",
    "--no-intensity-dither",
    "--no-dither",
];

fn known(word: &[u8]) -> Option<(&'static str, usize)> {
    let is = |&&(name, _): &&(&'static str, usize)| {
        word == name.as_bytes()
            || !EXACT.contains(&name) && word.eq_ignore_ascii_case(name.as_bytes())
    };
    OPTIONS.iter().find(is).copied()
}

/// The usage, with the settings read so far.
pub fn usage(p: &mut Process, o: &Options) {
    let values = [
        o.count.into(),
        o.most_iterations.into(),
        o.tolerance,
        o.line_tolerance,
        o.percent,
        o.limit,
    ];
    // (whole numbers: `%d` is `%.0f`)
    let text = USAGE.replace("%d", "%.0f");
    p.put_out(&doubles(&text, &values));
}

/// The options, or the end of the program that one of them is.
pub fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((word, after)) = rest.split_first() {
        if o.debug {
            p.put_out(&[format!("{} ", rest.len()).as_bytes(), word, b"\n"].concat());
        }
        let Some((name, count)) = known(word) else {
            let mut text = [b"ERROR: Option ", &word[..], b" unknown\n"].concat();
            if word.len() > 1 && word[0] == b'-' && word[1] != b'-' {
                text.extend([b"       Did you really mean -", &word[..], b" ?\n"].concat());
            }
            p.put_err(&text);
            return Err(Stop::Exit(255));
        };
        if after.len() < count {
            let asked = if name == "--rms" { 4 } else { count };
            return Err(p.cmd_arg_n_err(word, asked as i32));
        }
        let (values, left) = after.split_at(count);
        if name.starts_with("--landmarks") {
            // (the seventh word is the points' file: an option that follows would be taken for it)
            return Err(Stop::Exit(alone::landmarks(
                p,
                &o,
                after,
                name.ends_with("2d"),
            )?));
        }
        if name == "--rms" {
            return Err(Stop::Exit(alone::difference(p, after)?));
        }
        option(p, &mut o, name, values)?;
        rest = left;
    }
    Ok(o)
}

/// `sscanf("%d")` and `sscanf("%lf")`: a word that is no number changes nothing.
fn whole(word: &[u8], to: &mut i32) {
    if let Some(v) = sscanf_i32(word) {
        *to = v;
    }
}

fn number(word: &[u8], to: &mut f64) {
    if let Some(v) = sscanf_f64(word) {
        *to = v;
    }
}

fn option(p: &mut Process, o: &mut Options, name: &str, values: &[Vec<u8>]) -> Result<(), Stop> {
    let value = || Some(values[0].clone());
    let mut three = |from: usize| {
        for (word, to) in values.iter().zip(&mut o.parameters[from..]) {
            number(word, to);
        }
    };
    match name {
        "--help" => {
            usage(p, o);
            p.put_out(HELP);
            return Err(Stop::Exit(1));
        }
        "--version" => {
            say(p, VERSION);
            return Err(Stop::Exit(1));
        }
        "--debug" => o.debug = true,
        "--checkopts" => o.check_only = true,
        "--nocheckopts" => o.check_only = false,
        "--mov" => o.moving = value(),
        "--ref" | "--targ" => o.reference = value(),
        "--reg" | "--lta" => o.output = value(),
        "--regdat" => o.register_file = value(),
        "--s" => {
            o.subject = value();
            o.reference_mask = Some(b"aparc+aseg.mgz".to_vec());
        }
        "--sd" | "-SDIR" => p.fsenv_set_subjects_dir(&values[0]),
        "--ref-mask" => o.reference_mask = value(),
        "--no-ref-mask" => o.reference_mask = None,
        "--mov-mask" => o.moving_mask = value(),
        "--dof" => {
            whole(&values[0], &mut o.count);
            o.schema = Schema::First;
        }
        "--6" => o.count = 6,
        "--9" => o.count = 9,
        "--12" => o.count = 12,
        "--zscale" => (o.schema, o.count) = (Schema::ThirdScale, 7),
        "--xztrans+yrot" | "--2dz" => (o.schema, o.count) = (Schema::ColumnsAndSlices, 3),
        "--xytrans+zrot" => (o.schema, o.count) = (Schema::ColumnsAndRows, 3),
        "--xytrans+zrot+xyscale+xyshear" => {
            (o.schema, o.count) = (Schema::ColumnsAndRowsAffine, 6);
        }
        "--sep" => {
            if o.separations.len() == 10 {
                p.note(&FS_1313, "an error");
                return Err(failed(p, "ERROR: more than 10 --sep options"));
            }
            let mut sep = 0;
            whole(&values[0], &mut sep);
            o.separations.push(sep);
        }
        "--ftol" => number(&values[0], &mut o.tolerance),
        "--linmintol" => number(&values[0], &mut o.line_tolerance),
        "--nitersmax" => whole(&values[0], &mut o.most_iterations),
        "--bf" => o.brute_force = true,
        "--no-bf" => o.brute_force = false,
        "--bf-lim" => {
            number(&values[0], &mut o.limit);
            o.brute_force = true;
        }
        "--bf-nsamp" => {
            whole(&values[0], &mut o.samples);
            o.brute_force = true;
        }
        "--sat" => number(&values[0], &mut o.percent),
        "--seed" => whole(&values[0], &mut o.seed),
        "--no-coord-dither" => o.move_samples = false,
        "--no-intensity-dither" => o.move_values = false,
        "--no-dither" => (o.move_samples, o.move_values) = (false, false),
        "--mov-idither" => o.moving_dither = value(),
        "--no-smooth" => o.smooth = false,
        "--ref-fwhm" => {
            let mut width = o.reference_width.unwrap_or(0.0);
            number(&values[0], &mut width);
            o.reference_width = Some(width);
            // (the rest stays as it is)
            o.smooth = false;
        }
        "--mov-oob" => o.outside = true,
        "--no-mov-oob" => o.outside = false,
        "--cras0" => (o.centres, o.centroids) = (true, false),
        "--centroid" => (o.centroids, o.centres) = (true, false),
        "--no-cras0" | "--regheader" => o.centres = false,
        "--trans" => {
            three(0);
            o.centres = false;
        }
        "--rot" => three(3),
        "--scale" => three(6),
        "--shear" => three(9),
        "--init-reg" => {
            let mut lta = alone::array(p, &values[0], alone::Between::Scanner)?;
            p.lta_invert(&mut lta, LtaInto::Itself)?;
            let m = lta.xforms.first().and_then(|t| t.m_l.as_ref());
            p.tranform_extract_affine_params(m, &mut o.parameters)?;
            o.centres = false;
        }
        "--init-reg-save" => o.initial = value(),
        "--init-reg-save-only" => (o.initial, o.initial_only) = (value(), true),
        "--ras2ras" => o.scanner = true,
        "--conf-ref" => o.conform = true,
        "--params" => o.parameter_file = value(),
        "--final-cost" => o.cost_file = value(),
        "--log-cost" => o.log_file = value(),
        "--init-cost-only" => o.initial_cost_file = value(),
        "--movout" => o.moving_output = value(),
        "--threads" | "--nthreads" => {
            let count = sscanf_i32(&values[0]);
            if count.is_none() {
                p.note(&FS_1314, "the count left as it was");
            }
            o.threads = count.or(o.threads);
        }
        "--diag" => {
            let mut level = p.gdiag_no;
            whole(&values[0], &mut level);
            p.gdiag_no = level;
        }
        "--mat2par" => return Err(alone::parameters(p, &values[0], alone::Between::Scanner)),
        "--mat2par-vox" => return Err(alone::parameters(p, &values[0], alone::Between::Voxels)),
        "--mat2rot" => return Err(alone::rotation(p, &values[0], &values[1])),
        "--par2mat" => return Err(alone::from_parameters(p, o, values)),
        "--lrrev" => return Err(alone::reversed(p, &values[0], &values[1])),
        // (`--rusage`'s file is not written; `--diag-show` and `--diag-verbose` show nothing)
        _ => {}
    }
    Ok(())
}
