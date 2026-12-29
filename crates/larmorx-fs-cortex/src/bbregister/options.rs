// SPDX-License-Identifier: Apache-2.0
//! `bbregister`'s command line (`specs/bbregister.md` §1). Values stay the words given: the script passes them on as they are.

use larmorx_core::defects::FS_2054;
use larmorx_fs_core::files::{file_exists, path_of};
use larmorx_fs_core::io::format::extension;
use larmorx_fs_core::volume::ltaread::RegisterRead;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::transform;

use super::{Name, line, refuse};
use crate::steps::known;

/// The ways to a first registration, by the names their options have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum First {
    Fsl,
    Spm,
    Header,
    Rr,
    Coreg,
}

/// Each way's name, in the order they are tried by `--init-best`.
pub(crate) const FIRST: [(First, &str); 5] = [
    (First::Fsl, "fsl"),
    (First::Spm, "spm"),
    (First::Coreg, "coreg"),
    (First::Rr, "rr"),
    (First::Header, "header"),
];

/// Where the volume is read in the cortex: the option given last and its value.
#[derive(Clone, Debug)]
pub(crate) enum Reach {
    Part(Vec<u8>),
    Distance(Vec<u8>),
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// `SUBJECTS_DIR`, or `--sd`'s folder.
    pub subjects: Vec<u8>,
    pub subjects_set: bool,
    pub subject: Name,
    pub mov: Name,
    pub reg: Name,
    pub lta: Name,
    pub fslmat: Name,
    /// White matter brighter than the cortex, or darker.
    pub white_brighter: Option<bool>,
    pub abs: bool,
    pub first: First,
    /// The way was asked for, not the default.
    pub first_given: bool,
    pub start: Name,
    pub best: bool,
    pub best_of: Vec<First>,
    pub first_out: Name,
    pub between: Name,
    pub coreg_parameters: Name,
    pub coreg_mask: bool,
    pub fsl_parameters: Vec<u8>,
    pub fsl_bet: bool,
    pub fsl_swap: bool,
    pub spm_nii: bool,
    pub first_target: Vec<u8>,
    pub parameters: Vec<u8>,
    pub frame: Name,
    pub middle: bool,
    pub template: Name,
    pub fwhm: Name,
    pub cortex: Reach,
    pub white: Vec<u8>,
    pub surface: Vec<u8>,
    pub side: Name,
    pub label: Name,
    pub masks: Option<[Vec<u8>; 2]>,
    pub epi_mask: bool,
    pub cortex_label: bool,
    pub vsm: Name,
    pub vsm_axis: Vec<u8>,
    pub vsm_reg: Name,
    pub vsm_factor: Name,
    pub zeros: bool,
    pub target: Name,
    pub interpolation: Vec<u8>,
    pub slopes: [Vec<u8>; 2],
    pub offset: Vec<u8>,
    pub grid: [Vec<u8>; 2],
    pub first_every: Vec<u8>,
    pub second_grid: bool,
    pub first_pass: bool,
    pub every: Vec<u8>,
    pub most: Vec<u8>,
    pub tolerance: Vec<u8>,
    pub line_tolerance: Vec<u8>,
    pub random: Name,
    pub keep_current: bool,
    pub first_cost: Name,
    pub distances: Name,
    pub distances_of_first: Name,
    pub first_surface_cost: Name,
    pub first_surface_cost_only: bool,
    pub surface_cost: Name,
    pub surface_contrast: Name,
    pub out: Name,
    pub limit: Name,
    pub feat: Name,
    pub threads: Name,
    pub tmp: Name,
    pub cleanup: bool,
    pub log: bool,
}

impl Options {
    fn new(subjects: Vec<u8>) -> Options {
        let w = |t: &str| t.as_bytes().to_vec();
        Options {
            subjects,
            subjects_set: true,
            subject: None,
            mov: None,
            reg: None,
            lta: None,
            fslmat: None,
            white_brighter: None,
            abs: false,
            first: First::Coreg,
            first_given: false,
            start: None,
            best: false,
            best_of: Vec::new(),
            first_out: None,
            between: None,
            coreg_parameters: None,
            coreg_mask: true,
            fsl_parameters: w("6"),
            fsl_bet: false,
            fsl_swap: false,
            spm_nii: false,
            first_target: w("brainmask"),
            parameters: w("6"),
            frame: None,
            middle: false,
            template: None,
            fwhm: None,
            cortex: Reach::Part(w("0.5")),
            white: w("2"),
            surface: w("white"),
            side: None,
            label: None,
            masks: None,
            epi_mask: false,
            cortex_label: true,
            vsm: None,
            vsm_axis: w("2"),
            vsm_reg: None,
            vsm_factor: None,
            zeros: false,
            target: None,
            interpolation: w("trilinear"),
            slopes: [w("0.5"), w("0.5")],
            offset: w("0"),
            grid: [w("4"), w("4")],
            first_every: w("100"),
            second_grid: true,
            first_pass: true,
            every: w("1"),
            most: w("36"),
            tolerance: w("1e-8"),
            line_tolerance: w("1e-3"),
            random: None,
            keep_current: true,
            first_cost: None,
            distances: None,
            distances_of_first: None,
            first_surface_cost: None,
            first_surface_cost_only: false,
            surface_cost: None,
            surface_contrast: None,
            out: None,
            limit: None,
            feat: None,
            threads: None,
            tmp: None,
            cleanup: true,
            log: true,
        }
    }
}

/// The command line's options, or the end of the script.
pub(crate) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    let mut o = Options::new(subjects);
    o.subjects_set = p.env.is_set("SUBJECTS_DIR");
    let mut rest = args;
    while let Some((flag, after)) = rest.split_first() {
        let taken = option(p, &mut o, flag, after, args)?;
        rest = &after[taken.min(after.len())..];
    }
    Ok(o)
}

/// A file that must be there.
fn found(p: &mut Process, name: &[u8]) -> Result<Name, Stop> {
    if path_of(name).exists() {
        return Ok(Some(name.to_vec()));
    }
    Err(refuse(p, &[b"ERROR: cannot find ", name]))
}

/// The subject a registration file names.
fn subject_of(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, Stop> {
    let is_lta = extension(name).is_some_and(|e| e.eq_ignore_ascii_case(b"lta"));
    let (subject, _, _) = transform::apart(p, |p| {
        if is_lta {
            let lta = transform::read(p, name, transform::Kind::Named, true)?;
            return Ok(lta.map(|l| l.subject));
        }
        let mut got = RegisterRead::default();
        let read = p.read_register(name, &mut got)?;
        Ok(got.subject.filter(|_| read == 0))
    });
    Ok(subject?.unwrap_or_default())
}

/// One option: how many of the words after it it takes.
fn option(
    p: &mut Process,
    o: &mut Options,
    flag: &[u8],
    after: &[Vec<u8>],
    args: &[Vec<u8>],
) -> Result<usize, Stop> {
    let text = std::str::from_utf8(flag).unwrap_or_default();
    // the options that take nothing
    // (the last way asked for wins, a registration given among them)
    let first = |o: &mut Options, way: First| (o.first, o.first_given, o.start) = (way, true, None);
    match text {
        "--T1" | "--t1" => o.white_brighter = Some(true),
        "--T2" | "--t2" | "--bold" | "--dti" => o.white_brighter = Some(false),
        "--abs" => (o.white_brighter, o.abs) = (Some(false), true),
        "--init-coreg" => first(o, First::Coreg),
        "--init-header" | "--regheader" | "--reg-header" => first(o, First::Header),
        "--init-rr" => first(o, First::Rr),
        "--init-fsl" => first(o, First::Fsl),
        "--init-spm" => first(o, First::Spm),
        "--init-best" => o.best = true,
        "--no-init-best" => o.best = false,
        "--no-coreg-ref-mask" => o.coreg_mask = false,
        "--coreg-ref-mask" => o.coreg_mask = true,
        "--fsl-bet-mov" => o.fsl_bet = true,
        "--no-fsl-bet-mov" => o.fsl_bet = false,
        "--fsl-swap-trans" => o.fsl_swap = true,
        "--spm-nii" => o.spm_nii = true,
        "--6" | "--9" | "--12" => o.parameters = flag[2..].to_vec(),
        "--mid-frame" => o.middle = true,
        "--lh-only" | "--rh-only" => o.side = Some(flag[2..4].to_vec()),
        "--epi-mask" => o.epi_mask = true,
        "--no-epi-mask" => o.epi_mask = false,
        "--no-cortex-label" => o.cortex_label = false,
        "--include-zero-voxels" => o.zeros = true,
        "--no-include-zero-voxels" => {
            let reproduce = p.mode().reproduce();
            p.note(
                &FS_2054,
                if reproduce {
                    "zeros used"
                } else {
                    "zeros left out"
                },
            );
            o.zeros = reproduce;
        }
        "--nearest" => o.interpolation = b"nearest".to_vec(),
        "--trilin" | "--trilinear" => o.interpolation = b"trilinear".to_vec(),
        "--no-brute2" => o.second_grid = false,
        "--no-pass1" => o.first_pass = false,
        "--no-save-cur-reg" => o.keep_current = false,
        "--init-surf-cost-only" => (o.first_surface_cost_only, o.log) = (true, false),
        "--nocleanup" | "--no-cleanup" => o.cleanup = false,
        "--cleanup" | "--clean-up" => o.cleanup = true,
        "--nolog" => o.log = false,
        // (tcsh's own echo of every line: not the script's behaviour)
        "--debug" => {}
        _ => return valued(p, o, flag, text, after, args),
    }
    Ok(0)
}

/// The options with values.
fn valued(
    p: &mut Process,
    o: &mut Options,
    flag: &[u8],
    text: &str,
    after: &[Vec<u8>],
    args: &[Vec<u8>],
) -> Result<usize, Stop> {
    if let Some(name) = text.strip_prefix("--init-best-")
        && let Some((way, _)) = FIRST.iter().find(|(_, n)| *n == name)
    {
        o.best_of.push(*way);
        return Ok(0);
    }
    let place = || PLACES.iter().find(|(names, _)| names.contains(&text));
    let special = [
        "--s-from-reg",
        "--mov",
        "--reg",
        "--init-reg",
        "--int",
        "--label",
        "--mask",
        "--vsm",
        "--vsm-reg",
        "--target-volume",
        "--feat",
        "--proj-abs",
        "--gm-proj-frac",
        "--gm-proj-abs",
        "--tmp",
        "--tmpdir",
    ];
    if place().is_none() && !special.contains(&text) {
        line(p, &[b"ERROR: Flag ", flag, b" unrecognized."]);
        let all = args.join(&b' ');
        return Err(refuse(p, &[&all]));
    }
    let Some(value) = after.first() else {
        if text == "--target-volume" {
            p.put_err(b"argv: Subscript out of range.\n");
            return Err(Stop::Exit(1));
        }
        let n: &[u8] = if text == "--mask" {
            b" requires two arguments"
        } else {
            b" requires one argument"
        };
        return Err(refuse(p, &[b"ERROR: flag ", flag, n]));
    };
    if let Some((_, to)) = place() {
        to(o, value.clone());
        return Ok(1);
    }
    let v = || value.clone();
    match text {
        "--mov" => o.mov = found(p, value)?,
        "--reg" => {
            if extension(value).is_some_and(|e| e == b"lta") {
                o.lta = Some(v());
            } else {
                o.reg = Some(v());
            }
        }
        "--s-from-reg" => {
            found(p, value)?;
            o.subject = Some(subject_of(p, value)?);
        }
        "--init-reg" => {
            o.start = found(p, value)?;
            o.subject = Some(subject_of(p, value)?);
        }
        "--int" => o.between = found(p, value)?,
        "--label" => o.label = found(p, value)?,
        "--vsm-reg" => o.vsm_reg = found(p, value)?,
        "--vsm" => (o.vsm, o.epi_mask) = (found(p, value)?, true),
        "--mask" => {
            let Some(second) = after.get(1) else {
                return Err(refuse(
                    p,
                    &[b"ERROR: flag ", flag, b" requires two arguments"],
                ));
            };
            found(p, value)?;
            found(p, second)?;
            o.masks = Some([v(), second.clone()]);
            return Ok(2);
        }
        "--target-volume" => o.target = Some(v()),
        "--gm-proj-frac" => o.cortex = Reach::Part(v()),
        "--gm-proj-abs" => o.cortex = Reach::Distance(v()),
        "--proj-abs" => (o.cortex, o.white) = (Reach::Distance(v()), v()),
        "--tmp" | "--tmpdir" => (o.tmp, o.cleanup) = (Some(v()), false),
        "--feat" => feat(p, o, value)?,
        _ => {}
    }
    Ok(1)
}

/// Where a word goes.
type Place = fn(&mut Options, Vec<u8>);

/// The options whose word is kept as it is.
const PLACES: &[(&[&str], Place)] = &[
    (&["--s", "--subject"], |o, v| o.subject = Some(v)),
    (&["--lta"], |o, v| o.lta = Some(v)),
    (&["--fslmat"], |o, v| o.fslmat = Some(v)),
    (&["--init-reg-out"], |o, v| o.first_out = Some(v)),
    (&["--coreg-dof"], |o, v| o.coreg_parameters = Some(v)),
    (&["--fsl-dof"], |o, v| o.fsl_parameters = v),
    (&["--fsvol"], |o, v| o.first_target = v),
    (&["--frame"], |o, v| o.frame = Some(v)),
    (&["--template-out"], |o, v| o.template = Some(v)),
    (&["--fwhm"], |o, v| o.fwhm = Some(v)),
    (&["--wm-proj-abs"], |o, v| o.white = v),
    (&["--surf"], |o, v| o.surface = v),
    (&["--vsm-pedir"], |o, v| o.vsm_axis = v),
    (&["--vsm-mul"], |o, v| o.vsm_factor = Some(v)),
    (&["--slope1"], |o, v| o.slopes[0] = v),
    (&["--slope2"], |o, v| o.slopes[1] = v),
    (&["--offset2"], |o, v| o.offset = v),
    (&["--brute1max"], |o, v| o.grid[0] = v),
    (&["--brute1delta"], |o, v| o.grid[1] = v),
    (&["--subsamp1"], |o, v| o.first_every = v),
    (&["--nsub", "--subsamp"], |o, v| o.every = v),
    (&["--nmax"], |o, v| o.most = v),
    (&["--tol", "--tolf"], |o, v| o.tolerance = v),
    (&["--tol1d"], |o, v| o.line_tolerance = v),
    (&["--rand-init"], |o, v| o.random = Some(v)),
    (&["--initcost"], |o, v| o.first_cost = Some(v)),
    (&["--rms"], |o, v| o.distances = Some(v)),
    (&["--rms0"], |o, v| o.distances_of_first = Some(v)),
    (&["--init-surf-cost"], |o, v| o.first_surface_cost = Some(v)),
    (&["--surf-cost"], |o, v| o.surface_cost = Some(v)),
    (&["--surf-con"], |o, v| o.surface_contrast = Some(v)),
    (&["--o"], |o, v| o.out = Some(v)),
    (&["--cost-fail"], |o, v| o.limit = Some(v)),
    (&["--sd"], |o, v| (o.subjects, o.subjects_set) = (v, true)),
    (&["--threads", "--nthreads"], |o, v| o.threads = Some(v)),
];

/// `--feat`: an FSL folder's functional volume and the place of its registration.
fn feat(p: &mut Process, o: &mut Options, folder: &[u8]) -> Result<(), Stop> {
    found(p, folder)?;
    let stem = [folder, b"/example_func"].concat();
    let ends = ["mgh", "mgz", "nii", "nii.gz", "bhdr", "img", "w"];
    let volume = ends
        .iter()
        .map(|e| [&stem[..], b".", e.as_bytes()].concat())
        .find(|n| file_exists(n));
    let Some(volume) = volume else {
        return Err(refuse(p, &[b"ERROR: could not determine file for ", &stem]));
    };
    o.mov = Some(volume);
    o.reg = Some([folder, b"/reg/freesurfer/anat2exf.register.dat"].concat());
    o.white_brighter = Some(false);
    o.feat = Some(folder.to_vec());
    Ok(())
}

/// §1's checks after all options.
pub(crate) fn checked(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let subject = o.subject.clone().unwrap_or_default();
    if subject.is_empty() {
        return Err(refuse(p, &[b"ERROR: must spec a subject id"]));
    }
    if !o.subjects_set {
        p.put_err(b"SUBJECTS_DIR: Undefined variable.\n");
        return Err(Stop::Exit(1));
    }
    let folder = [&o.subjects[..], b"/", &subject].concat();
    if o.target.is_none() && !path_of(&folder).exists() {
        return Err(refuse(
            p,
            &[b"ERROR: cannot find ", &subject, b" in ", &o.subjects],
        ));
    }
    if o.mov.is_none() {
        return Err(refuse(p, &[b"ERROR: must spec an movput vol"]));
    }
    if o.white_brighter.is_none() {
        line(p, &[b"ERROR: you must specify a contrast."]);
        line(p, &[b" use --bold, --dti, --t2, or --t1,"]);
        return Err(refuse(p, &[b" which ever is most appropriate"]));
    }
    if o.first_surface_cost_only && o.first_surface_cost.is_none() {
        let text = b"ERROR: must supply --init-surf-cost with --init-surf-cost-only";
        return Err(refuse(p, &[text]));
    }
    if o.reg.is_none() && o.lta.is_none() && !o.first_surface_cost_only {
        let text = b"ERROR: must spec an output reg file (using either --reg or --lta)";
        return Err(refuse(p, &[text]));
    }
    if o.frame.is_some() && o.middle {
        return Err(refuse(p, &[b"ERROR: cannot --frame AND --mid-frame"]));
    }
    if o.best && o.first_given {
        return Err(refuse(
            p,
            &[b"ERROR: cannot spec an init method with --init-best"],
        ));
    }
    if o.best && o.best_of.len() == 1 {
        let text = b"ERROR: must use more than one init method with --init-best";
        return Err(refuse(p, &[text]));
    }
    // the programs larmorx has no clean room of
    let ways: Vec<First> = match (&o.start, o.best) {
        (_, true) if o.best_of.is_empty() => FIRST.map(|(w, _)| w).to_vec(),
        (_, true) => o.best_of.clone(),
        (Some(_), _) => Vec::new(),
        (None, _) => vec![o.first],
    };
    for (way, program, option) in [
        (First::Fsl, "fslregister", "--init-fsl"),
        (First::Spm, "spmregister", "--init-spm"),
        (First::Rr, "mri_robust_register", "--init-rr"),
    ] {
        if ways.contains(&way) && !known(program) {
            let what = format!(
                "larmorx does not have a clean room of {program} yet, which {option} runs: use --init-coreg, --init-header or --init-reg\n"
            );
            p.put_err(what.as_bytes());
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}
