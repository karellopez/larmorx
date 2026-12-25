// SPDX-License-Identifier: Apache-2.0
//! `tkregister2_cmdl`'s command line (`specs/tkregister2_cmdl.md` §1): the options, what they set, the registrations some of them read
//! at once.

use larmorx_core::cscan::{is_c_space, sscanf_f32, sscanf_f64, sscanf_i32, strtof};
use larmorx_core::defects::{FS_1770, FS_1777, FS_1778, FS_1780, FS_1781, FS_1784, FS_1787};
use larmorx_fs_core::files::{file_exists, path_of};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::Lta;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::volume::aseg::float2int_code;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::transform::{self, Kind, inverse};

use super::{CRASHED, HELP, Name, PROGRAM, USAGE, VERSION, fits, print, refuse, say, told};

/// What a subject's or a target's name may be long in FreeSurfer.
const NAME: usize = 1000;

/// A volume by its name, and its format when it was given.
#[derive(Clone, Debug)]
pub(crate) struct Volume {
    pub name: Name,
    pub format: i32,
}

impl Volume {
    fn new() -> Volume {
        Volume {
            name: None,
            format: ftype::UNKNOWN,
        }
    }

    fn named(name: Vec<u8>) -> Volume {
        Volume {
            name: Some(name),
            ..Volume::new()
        }
    }
}

/// FSL's matrix or the one between voxels.
#[derive(Clone, Debug, Default)]
pub(crate) struct Given {
    pub fsl: Option<Matrix>,
    pub voxels: Option<Matrix>,
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub subjects: Vec<u8>,
    pub home: Name,
    pub target: Volume,
    pub moving: Volume,
    /// The talairach mode's movable volume.
    pub atlas: Volume,
    /// The target is one of the subject's volumes.
    pub of_subject: bool,
    pub reg: Name,
    pub subject: Name,
    /// An option gave the subject, which wins over the registration file's.
    pub subject_given: bool,
    pub from_headers: bool,
    pub centred: bool,
    pub identity: bool,
    /// The movable's scanner coordinates to the target's.
    pub change: Option<Matrix>,
    /// Which option gave it: `--xfm` and its like, or an array.
    pub given: Given,
    pub between: Option<[Vec<u8>; 2]>,
    pub fix: bool,
    pub talairach: bool,
    pub talairach_file: Vec<u8>,
    pub centre_at_zero: bool,
    pub tkregister_matrices: bool,
    pub turn: Option<[f64; 3]>,
    pub shift: Option<[f64; 3]>,
    pub conformed: bool,
    pub orientation: [Name; 2],
    pub brightness: f32,
    pub segmentation: Name,
    pub segmentation_volume: Name,
    pub fsl_out: Name,
    pub freeview: Name,
    pub lta_out: Name,
    pub lta_out_inverted: bool,
    pub xfm_out: Name,
    pub determinant: Name,
    pub diagnostic: i32,
    pub debug: bool,
}

impl Options {
    fn new(subjects: Vec<u8>, home: Name) -> Options {
        Options {
            subjects,
            home,
            target: Volume::new(),
            moving: Volume::new(),
            atlas: Volume::new(),
            of_subject: false,
            reg: None,
            subject: Some(b"subject-unknown".to_vec()),
            subject_given: false,
            from_headers: false,
            centred: false,
            identity: false,
            change: None,
            given: Given::default(),
            between: None,
            fix: true,
            talairach: false,
            talairach_file: b"talairach.xfm".to_vec(),
            centre_at_zero: false,
            tkregister_matrices: false,
            turn: None,
            shift: None,
            conformed: false,
            orientation: [None, None],
            brightness: 0.0,
            segmentation: None,
            segmentation_volume: None,
            fsl_out: None,
            freeview: None,
            lta_out: None,
            lta_out_inverted: false,
            xfm_out: None,
            determinant: None,
            diagnostic: -1,
            debug: false,
        }
    }

    /// `<SUBJECTS_DIR>/<subject>`.
    pub fn folder(&self) -> Vec<u8> {
        let subject = self.subject.as_deref().unwrap_or(b"(null)");
        [&self.subjects, &b"/"[..], subject].concat()
    }

    /// `$FREESURFER_HOME/<end>`, for a file of the package.
    fn package(&self, p: &mut Process, end: &[u8]) -> Result<Vec<u8>, Stop> {
        match &self.home {
            Some(h) => Ok([&h[..], end].concat()),
            None => Err(refuse(p, b"ERROR: FREESURFER_HOME undefined. ")),
        }
    }
}

/// The options that take values, and how many; those of the first list count in any case.
const ANY_CASE: &[(&[u8], usize)] = &[
    (b"--help", 0),
    (b"--version", 0),
    (b"--debug", 0),
    (b"--fstarg", 0),
    (b"--nofstarg", 0),
    (b"--regheader", 0),
    (b"--regheader-center", 0),
    (b"--identity", 0),
    (b"--nofix", 0),
    (b"--fstal", 0),
    (b"--fstal-targ", 1),
    (b"--fstal-avi", 0),
    (b"--zero-cras", 0),
    (b"--no-zero-cras", 0),
    (b"--fixxfm", 0),
    (b"--nofixxfm", 0),
    (b"--check-reg", 0),
    (b"--check", 0),
    (b"--junk", 0),
    (b"--conf-targ", 0),
    (b"--rot", 3),
    (b"--trans", 3),
    (b"--size", 0),
    (b"--noedit", 0),
    (b"--fixonly", 0),
    (b"--inorm", 0),
    (b"--no-inorm", 0),
    (b"--fmov-targ", 0),
    (b"--tag", 0),
    (b"--notag", 0),
    (b"--mgz", 0),
    (b"--lh-only", 0),
    (b"--rh-only", 0),
    (b"--2", 0),
];

const AS_WRITTEN: &[(&[u8], usize)] = &[
    (b"--targ", 1),
    (b"--mov", 1),
    (b"--reg", 1),
    (b"--s", 1),
    (b"--subject", 1),
    (b"--sd", 1),
    (b"--xfm", 1),
    (b"--ixfm", 1),
    (b"--lta", 1),
    (b"--lta-inv", 1),
    (b"--fsl", 1),
    (b"--fslreg", 1),
    (b"--vox2vox", 1),
    (b"--int", 2),
    (b"--gca", 1),
    (b"--gca-skull", 1),
    (b"--fsl-targ", 0),
    (b"--fsl-targ-lr", 0),
    (b"--feat", 1),
    (b"--fsfeat", 1),
    (b"--targ-orientation", 1),
    (b"--mov-orientation", 1),
    (b"--fmov", 1),
    (b"--movbright", 1),
    (b"--talxfmname", 1),
    (b"--seg", 1),
    (b"--aseg", 0),
    (b"--aparc+aseg", 0),
    (b"--wmparc", 0),
    (b"--fslregout", 1),
    (b"--freeview", 1),
    (b"--ltaout", 1),
    (b"--ltaout-inv", 0),
    (b"--xfmout", 1),
    (b"--det", 1),
    (b"--gdiagno", 1),
    (b"--surf", 0),
    (b"--surfs", 0),
    (b"--plane", 1),
    (b"--volview", 1),
    (b"--float2int", 1),
    (b"--surf-rgb", 3),
    (b"--slice", 1),
    (b"--fov", 1),
    (b"--movscale", 1),
    (b"--movframe", 1),
    (b"--contrast", 1),
    (b"--midpoint", 1),
    (b"--title", 1),
    (b"--tcl", 1),
];

/// The command line's options, or the end of the program.
pub(crate) fn parse(p: &mut Process, argv: &[Vec<u8>]) -> Result<Options, Stop> {
    // (the version options answer under the program's other name)
    let (versions, words) = p.handle_version_option(argv, b"tkregister2");
    let words = words.get(1..).unwrap_or_default().to_vec();
    if versions > 0 && words.is_empty() {
        return Err(Stop::Exit(0));
    }
    if words.is_empty() {
        usage(p);
        return Err(Stop::Exit(1));
    }
    let home = p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec);
    let subjects = match p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) {
        Some(s) => s,
        None => {
            let sd = words.iter().any(|w| w == b"--sd");
            if !sd || told(p, &FS_1770, "FreeSurfer's end", "the folder of --sd") {
                let text = b"ERROR: SUBJECTS_DIR undefined. Use setenv or -sd";
                return Err(refuse(p, text));
            }
            Vec::new()
        }
    };
    if home.is_none() && p.mode().reproduce() {
        // (by default only where a file of the package is read)
        return Err(refuse(p, b"ERROR: FREESURFER_HOME undefined. "));
    }
    let mut o = Options::new(subjects, home);
    let mut rest = &words[..];
    while let Some((word, after)) = rest.split_first() {
        if o.debug {
            p.put_out(&[format!("{} ", rest.len()).as_bytes(), word, b"\n"].concat());
        }
        let taken = option(p, &mut o, word, after)?;
        rest = &after[taken.min(after.len())..];
    }
    Ok(o)
}

fn usage(p: &mut Process) {
    p.put_out(&[b"\nUSAGE: ", PROGRAM.as_bytes(), b" ", USAGE].concat());
}

/// `ERROR: <option> flag needs <n> argument(s)`.
fn missing(p: &mut Process, option: &[u8], n: usize) -> Stop {
    let s = if n == 1 { "" } else { "s" };
    let text = format!(" flag needs {n} argument{s}\n");
    p.put_err(&[b"ERROR: ", option, text.as_bytes()].concat());
    Stop::Exit(255)
}

fn unknown(p: &mut Process, word: &[u8]) -> Stop {
    p.put_err(&[b"ERROR: Option ", word, b" unknown\n"].concat());
    if word.len() > 1 && word[0] == b'-' && word[1] != b'-' {
        p.put_err(&[b"       Did you really mean -", word, b" ?\n"].concat());
    }
    Stop::Exit(255)
}

fn number(to: &mut f32, word: &[u8]) {
    if let Some(v) = sscanf_f32(word) {
        *to = v;
    }
}

fn three(words: &[Vec<u8>]) -> [f64; 3] {
    std::array::from_fn(|k| sscanf_f64(&words[k]).unwrap_or(0.0))
}

/// Whether a word after an option belongs to it.
fn belongs(after: &[Vec<u8>]) -> bool {
    after.first().is_some_and(|w| !w.starts_with(b"--"))
}

/// One option: how many of the words after it it takes.
fn option(p: &mut Process, o: &mut Options, word: &[u8], after: &[Vec<u8>]) -> Result<usize, Stop> {
    let lower = word.to_ascii_lowercase();
    let known =
        |list: &[(&'static [u8], usize)], w: &[u8]| list.iter().copied().find(|(n, _)| *n == w);
    let Some((name, takes)) = known(ANY_CASE, &lower).or_else(|| known(AS_WRITTEN, word)) else {
        return Err(unknown(p, word));
    };
    if after.len() < takes {
        return Err(missing(p, word, takes));
    }
    let v = &after[..takes];
    let first = || Some(v[0].clone());
    match name {
        b"--help" => {
            usage(p);
            p.put_out(&[b"\n", VERSION, HELP].concat());
            return Err(Stop::Exit(1));
        }
        b"--version" => {
            p.put_out(VERSION);
            return Err(Stop::Exit(1));
        }
        b"--debug" => o.debug = true,
        b"--fstarg" => o.of_subject = true,
        b"--nofstarg" => o.of_subject = false,
        b"--regheader" => o.from_headers = true,
        b"--regheader-center" => (o.from_headers, o.centred) = (true, true),
        b"--identity" => o.identity = true,
        b"--nofix" => o.fix = false,
        b"--fstal" => atlas(p, o, b"/average/mni305.cor.mgz")?,
        b"--fstal-targ" => atlas(p, o, &[b"/average/", &v[0][..]].concat())?,
        b"--fstal-avi" => atlas(p, o, b"/average/711-2C_as_mni_average_305.4dfp.img")?,
        b"--zero-cras" => o.centre_at_zero = true,
        b"--no-zero-cras" => o.centre_at_zero = false,
        b"--fixxfm" => o.tkregister_matrices = false,
        b"--nofixxfm" => o.tkregister_matrices = true,
        b"--check-reg" | b"--check" | b"--junk" => o.reg = Some(p.make_temp_file(b".dat")?),
        b"--conf-targ" => o.conformed = true,
        b"--rot" => o.turn = Some(three(v)),
        b"--trans" => o.shift = Some(three(v)),
        b"--size" => {
            if after.is_empty() {
                if told(p, &FS_1781, "FreeSurfer's crash", "an error") {
                    return Err(CRASHED);
                }
                return Err(missing(p, word, 1));
            }
            return Ok(1);
        }
        b"--noedit" | b"--fixonly" | b"--inorm" | b"--no-inorm" | b"--fmov-targ" | b"--tag"
        | b"--notag" | b"--mgz" | b"--lh-only" | b"--rh-only" | b"--2" => {}
        b"--targ" | b"--mov" => {
            if name == b"--targ" {
                fits(p, &v[0], NAME)?;
            }
            let mut volume = Volume::named(v[0].clone());
            let more = belongs(&after[1..]);
            if more {
                volume.format = p.string_to_type(&after[1]);
                if volume.format == ftype::UNKNOWN {
                    let text = [b"ERROR: format string ", &after[1][..], b" unrecognized"];
                    return Err(refuse(p, &text.concat()));
                }
            }
            if name == b"--targ" {
                o.target = volume;
            } else {
                o.moving = volume;
            }
            return Ok(1 + usize::from(more));
        }
        b"--reg" => o.reg = first(),
        b"--s" | b"--subject" => {
            fits(p, &v[0], NAME)?;
            named(o, &v[0]);
        }
        b"--sd" => {
            if v[0] != o.subjects && !told(p, &FS_1770, "the environment's folder", "--sd's folder")
            {
                o.subjects.clone_from(&v[0]);
            }
        }
        b"--xfm" | b"--ixfm" => {
            say(
                p,
                &[b"INFO: reading xfm file ", &v[0], b", trying as MINC xfm "],
            );
            let read = p.regio_read_mincxfm(&v[0], false);
            if read.status != 0 {
                return Err(Stop::Exit(1));
            }
            o.change = read.matrix;
            if name == b"--ixfm" {
                say(p, &[b"inverting registration"]);
                o.change = turned_round(p, o.change.take(), &v[0])?;
            }
            o.from_headers = true;
        }
        b"--lta" | b"--lta-inv" => {
            let mut lta = array(p, &v[0])?;
            between_scanners(p, &mut lta)?;
            say(p, &[b"lta->subject ", &lta.subject]);
            if !lta.subject.is_empty() {
                named(o, &lta.subject);
            }
            o.change = lta.xforms.first().and_then(|t| t.m_l.clone());
            if name == b"--lta-inv" {
                say(p, &[b"Inverting LTA"]);
                o.change = turned_round(p, o.change.take(), &v[0])?;
            }
            o.from_headers = true;
        }
        b"--fsl" | b"--fslreg" => o.given.fsl = Some(fsl_matrix(p, &v[0])?),
        b"--vox2vox" => {
            o.given.voxels = Some(voxel_matrix(p, &v[0])?);
            o.from_headers = true;
        }
        b"--int" => o.between = Some([v[0].clone(), v[1].clone()]),
        b"--gca" => {
            named(o, &v[0]);
            by_atlas(p, o, b"talairach.lta", b"T1.mgz")?;
        }
        b"--gca-skull" => {
            named(o, &v[0]);
            let file = by_atlas(p, o, b"talairach_with_skull.lta", b"nu.mgz")?;
            if o.reg.is_none() {
                o.reg = Some(p.make_temp_file(b"")?);
            }
            o.lta_out = Some(file);
            if !told(
                p,
                &FS_1777,
                "the array reversed",
                "the array's own direction",
            ) {
                o.lta_out_inverted = true;
            }
        }
        b"--fsl-targ" => o.target.name = Some(template(p, b"avg152T1", true)?.unwrap_or_default()),
        b"--fsl-targ-lr" => {
            let name = template(p, b"avg152T1_LR-marked", true)?;
            o.target.name = Some(name.unwrap_or_default());
        }
        b"--feat" => {
            o.target.name = template(p, b"avg152T1", false)?;
            o.moving = functional(p, &v[0]);
            let matrix = [&v[0][..], b"/reg/example_func2standard.mat"].concat();
            o.given.fsl = Some(fsl_matrix(p, &matrix)?);
            o.fsl_out = Some(matrix);
            o.reg = Some(p.make_temp_file(b"")?);
        }
        b"--fsfeat" => {
            let reg = [&v[0][..], b"/reg/freesurfer/register.dat"].concat();
            if !file_exists(&reg) {
                return Err(refuse(p, &[b"ERROR: cannot find ", &reg[..]].concat()));
            }
            o.reg = Some(reg);
            o.moving = functional(p, &v[0]);
        }
        b"--targ-orientation" | b"--mov-orientation" => {
            let which = usize::from(name == b"--mov-orientation");
            if let Some(why) = p.mri_check_orientation_string(&v[0]) {
                let side: &[u8] = [&b"target"[..], b"mov"][which];
                let text = [b"ERROR: with ", side, b" orientation string ", &v[0]];
                say(p, &text);
                return Err(refuse(p, &why));
            }
            o.orientation[which] = first();
        }
        b"--fmov" | b"--movbright" => number(&mut o.brightness, &v[0]),
        b"--talxfmname" => {
            (o.talairach, o.talairach_file) = (true, v[0].clone());
            if o.atlas.name.is_none() {
                o.atlas = Volume::named(o.package(p, b"/average/mni305.cor.mgz")?);
            }
        }
        b"--seg" => o.segmentation_volume = first(),
        b"--aseg" => o.segmentation = Some(b"aseg".to_vec()),
        b"--aparc+aseg" => o.segmentation = Some(b"aparc+aseg".to_vec()),
        b"--wmparc" => o.segmentation = Some(b"wmparc".to_vec()),
        b"--fslregout" => o.fsl_out = first(),
        b"--freeview" => o.freeview = first(),
        b"--ltaout" => o.lta_out = first(),
        b"--ltaout-inv" => o.lta_out_inverted = true,
        b"--xfmout" => o.xfm_out = first(),
        b"--det" => o.determinant = first(),
        b"--gdiagno" => {
            if let Some(n) = sscanf_i32(&v[0]) {
                o.diagnostic = n;
            }
        }
        b"--surf" | b"--surfs" => {
            if belongs(after) {
                say(p, &[b"surfname set to ", &after[0]]);
                return Ok(1);
            }
        }
        b"--plane" => one_of(p, &v[0], b"orientation", &[b"cor", b"sag", b"ax", b"hor"])?,
        b"--volview" => one_of(p, &v[0], b"volview", &[b"mov", b"targ"])?,
        b"--float2int" if float2int_code(&v[0]) < 0 => {
            let text = [b"ERROR: float2int method ", &v[0][..], b" unrecognized"];
            return Err(refuse(p, &text.concat()));
        }
        // (the window's: nothing)
        _ => {}
    }
    Ok(takes)
}

fn named(o: &mut Options, subject: &[u8]) {
    (o.subject, o.subject_given) = (Some(subject.to_vec()), true);
}

/// FEAT's functional volume, by the first image there is.
fn functional(p: &mut Process, folder: &[u8]) -> Volume {
    let stem = [folder, b"/example_func"].concat();
    Volume {
        name: p.id_name_from_stem(&stem),
        ..Volume::new()
    }
}

fn one_of(p: &mut Process, word: &[u8], what: &[u8], names: &[&[u8]]) -> Result<(), Stop> {
    if names.contains(&word) {
        return Ok(());
    }
    Err(refuse(
        p,
        &[b"ERROR: ", what, b" ", word, b" unrecognized"].concat(),
    ))
}

/// The talairach mode with a volume of the package as the movable one.
fn atlas(p: &mut Process, o: &mut Options, end: &[u8]) -> Result<(), Stop> {
    o.talairach = true;
    o.brightness = 1.0;
    o.centre_at_zero = true;
    o.atlas = Volume::named(o.package(p, end)?);
    Ok(())
}

/// A transform array (FS-1787: a morph, or an array without a transform).
fn array(p: &mut Process, name: &[u8]) -> Result<Lta, Stop> {
    let Some(lta) = transform::read(p, name, Kind::Named, true)? else {
        return Err(Stop::Exit(1));
    };
    if lta.xforms.first().is_none_or(|t| t.m_l.is_none()) {
        p.note(&FS_1787, "an error");
        let text = [b"ERROR: ", name, b" holds no linear transform"];
        return Err(refuse(p, &text.concat()));
    }
    Ok(lta)
}

fn between_scanners(p: &mut Process, lta: &mut Lta) -> Result<(), Stop> {
    if lta.kind != lta_type::LINEAR_RAS_TO_RAS {
        say(p, &[b"INFO: LTA input is not RAS to RAS...converting..."]);
        p.lta_change_type(lta, lta_type::LINEAR_RAS_TO_RAS)?;
    }
    Ok(())
}

/// The inverse of a file's matrix (FS-1780: of one without, FreeSurfer uses none).
fn turned_round(p: &mut Process, m: Option<Matrix>, name: &[u8]) -> Result<Option<Matrix>, Stop> {
    let back = inverse(p, m.as_ref())?;
    if back.is_none() && !told(p, &FS_1780, "the headers' registration alone", "an error") {
        let text = [b"ERROR: the matrix of ", name, b" has no inverse"];
        return Err(refuse(p, &text.concat()));
    }
    Ok(back)
}

/// `--gca`, `--gca-skull`: the subject registered to its atlas; the array's file.
fn by_atlas(p: &mut Process, o: &mut Options, file: &[u8], target: &[u8]) -> Result<Vec<u8>, Stop> {
    let name = [&o.folder()[..], b"/mri/transforms/", file].concat();
    let mut lta = array(p, &name)?;
    between_scanners(p, &mut lta)?;
    o.change = lta.xforms.first().and_then(|t| t.m_l.clone());
    o.change = turned_round(p, o.change.take(), &name)?;
    o.from_headers = true;
    let mut atlas = lta
        .xforms
        .first()
        .map(|t| t.dst.fname.clone())
        .unwrap_or_default();
    if file == b"talairach_with_skull.lta" && !file_exists(&atlas) {
        // (the atlas of the package: 8.2.0's has another name)
        let old = o.package(p, b"/average/RB_all_withskull_2008-03-26.gca")?;
        let new = o.package(p, b"/average/RB_all_withskull_2020_01_02.gca")?;
        let use_old = file_exists(&old)
            || told(
                p,
                &FS_1778,
                "a file that is not there",
                "the atlas 8.2.0 has",
            );
        atlas = if use_old { old } else { new };
    }
    o.target = Volume::named(target.to_vec());
    o.target.name = Some([&o.folder()[..], b"/mri/", target].concat());
    o.moving = Volume::named(atlas);
    Ok(name)
}

/// FSL's template: the first of its two places that has an image.
fn template(p: &mut Process, stem: &[u8], alone: bool) -> Result<Name, Stop> {
    let fsl = p.env.get("FSLDIR").unwrap_or(b"(null)").to_vec();
    for place in ["/etc/standard/", "/data/standard/"] {
        let stem = [&fsl[..], place.as_bytes(), stem].concat();
        if alone {
            say(p, &[b"Trying ", &stem]);
        }
        if let Some(found) = p.id_name_from_stem(&stem) {
            return Ok(Some(found));
        }
    }
    let wrong = if alone {
        "status 1 without a word"
    } else {
        "the subject's orig"
    };
    if told(p, &FS_1784, wrong, "an error") {
        return if alone { Err(Stop::Exit(1)) } else { Ok(None) };
    }
    let text = [
        b"ERROR: cannot find FSL's ",
        stem,
        b" (FSLDIR is ",
        &fsl,
        b")",
    ];
    Err(refuse(p, &text.concat()))
}

/// The bytes of a text file, or `errno`.
fn contents(name: &[u8]) -> Result<Vec<u8>, i32> {
    std::fs::read(path_of(name)).map_err(|e| larmorx_fs_core::io::errno_of(&e))
}

/// The next number of a text.
fn next(rest: &mut &[u8]) -> Option<f32> {
    let start = rest.iter().position(|&c| !is_c_space(c))?;
    *rest = &rest[start..];
    let (v, used) = strtof(rest);
    *rest = &rest[used..];
    (used > 0).then_some(v)
}

/// `--fsl`: sixteen numbers, row by row.
fn fsl_matrix(p: &mut Process, name: &[u8]) -> Result<Matrix, Stop> {
    let text = contents(name).map_err(|e| {
        p.errno = e;
        refuse(p, &[b"ERROR: cannot open ", name].concat())
    })?;
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    let mut rest = &text[..];
    for k in 0..16 {
        let Some(v) = next(&mut rest) else {
            let place = format!(", row {}, col {}", k / 4, k % 4);
            return Err(refuse(
                p,
                &[b"ERROR: reading ", name, place.as_bytes()].concat(),
            ));
        };
        m.set(k / 4 + 1, k % 4 + 1, v);
    }
    say(p, &[b"---- FSL registration matrix --------"]);
    print(p, Some(&m));
    say(p, &[super::RULE]);
    Ok(m)
}

/// `--vox2vox`: sixteen numbers, `#` lines passed over.
fn voxel_matrix(p: &mut Process, name: &[u8]) -> Result<Matrix, Stop> {
    let text = contents(name).map_err(|e| {
        p.errno = e;
        refuse(p, &[b"ERROR: cannot open ", name, b" for reading"].concat())
    })?;
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    let mut rest = &text[..];
    for k in 0..16 {
        let (r, c) = (k / 4 + 1, k % 4 + 1);
        while let Some(start) = rest.iter().position(|&c| !is_c_space(c)) {
            rest = &rest[start..];
            if rest[0] != b'#' {
                break;
            }
            let end = rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
            rest = &rest[end..];
        }
        if rest.iter().all(|&c| is_c_space(c)) {
            let place = format!(": EOF at r={r} c={c} ");
            return Err(refuse(
                p,
                &[b"ERROR: reading ", name, place.as_bytes()].concat(),
            ));
        }
        let Some(v) = next(&mut rest) else {
            let place = format!(": item r={r} c={c} ");
            return Err(refuse(
                p,
                &[b"ERROR: reading ", name, place.as_bytes()].concat(),
            ));
        };
        m.set(r, c, v);
    }
    say(p, &[b"Vox2Vox Matrix "]);
    print(p, Some(&m));
    Ok(m)
}
