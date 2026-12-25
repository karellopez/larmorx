// SPDX-License-Identifier: Apache-2.0
//! `tkregister2_cmdl` (`specs/tkregister2_cmdl.md`): the registration between a target volume and a movable one, read or computed, and
//! written in FreeSurfer's, FSL's and MNI's forms.
//!
//! [`options`] reads the command line and the registrations it names, [`outputs`] writes the results. The program reads headers only.
//! Between the two the registration is kept as FreeSurfer keeps it, on the grid of the conformed target ([`Pair`]).

mod options;
mod outputs;

use larmorx_core::defects::{
    Defect, FS_1771, FS_1773, FS_1774, FS_1775, FS_1776, FS_1779, FS_1782, FS_1785, FS_2354,
};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{div64, mul64};
use larmorx_fs_core::volume::ltaread::RegisterRead;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::formats::AnyFormat;
use larmorx_fs_volumes::transform::inverse;

use options::{Options, Volume, parse};

/// A name, or none: FreeSurfer prints the ones never given as `(null)`.
pub(crate) type Name = Option<Vec<u8>>;

const PROGRAM: &str = "tkregister2_cmdl";
const VERSION: &[u8] = b"8.2.0\n";
/// The usage after the program's name, and what `--help` says after it.
const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");
const RULE: &[u8] = b"---------------------------------------";
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

/// A line of several parts on standard output.
fn say(p: &mut Process, parts: &[&[u8]]) {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_out(&line);
}

/// A line on standard output and exit status 1.
fn refuse(p: &mut Process, text: &[u8]) -> Stop {
    say(p, &[text]);
    Stop::Exit(1)
}

/// The library's error and the end of the program.
fn fail(p: &mut Process, code: i32, parts: &[&[u8]]) -> Stop {
    match p.error_exit(code, &parts.concat()) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(1),
    }
}

fn print(p: &mut Process, m: Option<&Matrix>) {
    p.matrix_print(Some(false), m, 5);
    p.flush();
}

/// A defect met: whether it is reproduced.
fn told(p: &mut Process, defect: &'static Defect, reproduced: &str, corrected: &str) -> bool {
    let reproduce = p.mode().reproduce();
    p.note(defect, if reproduce { reproduced } else { corrected });
    reproduce
}

/// A name longer than FreeSurfer has room for (FS-1782): its end by the C library's check, or the whole name.
fn fits(p: &mut Process, name: &[u8], room: usize) -> Result<(), Stop> {
    if name.len() <= room || !told(p, &FS_1782, "FreeSurfer's end", "the whole name") {
        return Ok(());
    }
    p.put_err(b"*** buffer overflow detected ***: terminated\n");
    Err(Stop::Exit(134))
}

/// FSL's kind of files, which decides how its matrices count voxels; without FSL's variable, FSL's own default (FS-2354).
fn fsl_files(p: &mut Process) {
    let name = "FSLOUTPUTTYPE";
    if !p.env.is_set(name) && !told(p, &FS_2354, "an error", "NIFTI_GZ, FSL's default") {
        p.env.set(name.as_bytes(), b"NIFTI_GZ");
    }
}

/// The product of matrices in single precision, from the left.
fn chain(p: &mut Process, ms: &[Option<&Matrix>]) -> Result<Option<Matrix>, Stop> {
    let mut it = ms.iter();
    let mut out = it.next().copied().flatten().cloned();
    for m in it {
        out = match p.matrix_multiply(out.as_ref(), *m, None)? {
            Returned::New(m) => Some(m),
            _ => None,
        };
    }
    Ok(out)
}

/// The conformed grid at a volume's centre.
fn conformed(g: &VolGeom) -> VolGeom {
    VolGeom {
        valid: 1,
        ras_good_flag: 1,
        width: 256,
        height: 256,
        depth: 256,
        x: [-1.0, 0.0, 0.0],
        y: [0.0, 0.0, -1.0],
        z: [0.0, 1.0, 0.0],
        c: g.c,
        ..VolGeom::default()
    }
}

/// Whether the target is such a grid already.
fn is_conformed(g: &VolGeom) -> bool {
    let k = conformed(g);
    let near = |a: f32, b: f32| f64::from((a - b).abs()) <= 0.001;
    let axes = |g: &VolGeom| [g.x, g.y, g.z].concat();
    [g.width, g.height, g.depth] == [256; 3]
        && [g.xsize, g.ysize, g.zsize].iter().all(|&s| near(s, 1.0))
        && axes(g).iter().zip(axes(&k)).all(|(&a, b)| near(a, b))
}

/// The two volumes, and what takes tkregister's coordinates of the target to those of the conformed grid.
struct Pair {
    target: VolGeom,
    /// The grid whose matrices are printed: the target's own when it is conformed.
    grid: VolGeom,
    moving: VolGeom,
    /// `None` for a conformed target.
    to_grid: Option<Matrix>,
}

impl Pair {
    /// A registration from the target as one from the grid.
    fn on_grid(&self, p: &mut Process, r: Option<Matrix>) -> Result<Option<Matrix>, Stop> {
        let Some(c) = &self.to_grid else {
            return Ok(r);
        };
        let back = inverse(p, Some(c))?;
        chain(p, &[r.as_ref(), back.as_ref()])
    }

    /// The reverse.
    fn of_target(&self, p: &mut Process, r: &Matrix) -> Result<Matrix, Stop> {
        match &self.to_grid {
            None => Ok(r.clone()),
            Some(c) => chain(p, &[Some(r), Some(c)])?.ok_or(Stop::Exit(1)),
        }
    }
}

/// What is known of the registration besides its matrix.
#[derive(Clone, Debug, Default)]
struct Facts {
    /// The movable's sizes in the plane and between planes.
    sizes: [f32; 2],
    brightness: f32,
    /// How FreeSurfer turned coordinates into whole voxels: 0 round, 1 floor, 2 tkregister.
    method: i32,
    /// `--int`: FreeSurfer knows no sizes.
    no_sizes: bool,
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut o = parse(p, argv)?;
    checked(p, &mut o)?;
    p.gdiag_no = o.diagnostic;
    settings(p, &o);
    let mut facts = Facts {
        brightness: o.brightness,
        ..Facts::default()
    };
    let file = !(o.from_headers
        || o.talairach
        || o.identity
        || o.given.fsl.is_some()
        || o.between.is_some());
    let mut start = None;
    if file {
        start = from_file(p, &mut o, &mut facts)?;
    } else if o.identity {
        start = identity(p)?;
    }
    let mut later = false;
    if o.turn.is_some() || o.shift.is_some() {
        if file || (o.identity && sources(&o) == 0) {
            start = moved(p, &o, start)?;
        } else if told(
            p,
            &FS_1771,
            "applied to no matrix",
            "applied to the registration once it is computed",
        ) {
            moved(p, &o, start.take())?;
        } else {
            later = true;
        }
    }
    let mut talairach = None;
    if o.talairach {
        talairach = Some(talairach_file(p, &o)?);
    }
    if o.segmentation.is_some() || o.segmentation_volume.is_some() {
        segmentation(p, &o)?;
        facts.brightness = 1.0;
    }
    let run = Run { o: &o, facts, file };
    run.go(p, start, talairach, later)
}

/// How many sources of a registration other than the identity there are.
fn sources(o: &Options) -> usize {
    [
        o.from_headers,
        o.given.fsl.is_some(),
        o.between.is_some(),
        o.talairach,
    ]
    .iter()
    .filter(|&&s| s)
    .count()
}

/// The checks after all options (§1.5).
fn checked(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    if o.target.name.is_none() {
        say(
            p,
            &[b"INFO: no target volume specified, assuming FreeSurfer orig volume."],
        );
        o.target.name = Some(b"orig".to_vec());
        o.of_subject = true;
    }
    let from_xfm = o.change.is_some();
    let fsl = o.given.fsl.is_some();
    let checks: [(bool, &[u8]); 7] = [
        (
            o.moving.name.is_none() && !o.talairach,
            b"ERROR: no movable volume specified",
        ),
        (
            o.reg.is_none() && !o.talairach,
            b"ERROR: no registration file specified",
        ),
        (
            o.talairach && o.subject.as_ref().is_some_and(Vec::is_empty),
            b"ERROR: must spec subjectid with --fstal",
        ),
        (
            o.from_headers && o.talairach,
            b"ERROR: cannot spec both --regheader and --fstal",
        ),
        (
            from_xfm && fsl,
            b"ERROR: cannot make reg from xfm AND fslreg ",
        ),
        (
            o.from_headers && fsl,
            b"ERROR: cannot make reg from header and fslreg ",
        ),
        (
            o.from_headers && o.between.is_some(),
            b"ERROR: cannot make reg from header and use an intermediate volume",
        ),
    ];
    for (wrong, text) in checks {
        if wrong {
            return Err(refuse(p, text));
        }
    }
    Ok(())
}

fn settings(p: &mut Process, o: &Options) {
    let null = |n: &Name| n.clone().unwrap_or(b"(null)".to_vec());
    say(p, &[b"target  volume ", &null(&o.target.name)]);
    say(p, &[b"movable volume ", &null(&o.moving.name)]);
    say(p, &[b"reg file       ", &null(&o.reg)]);
    say(p, &[b"LoadVol        0"]);
    let zero = i32::from(o.centre_at_zero);
    say(p, &[format!("ZeroCRAS       {zero}").as_bytes()]);
    p.put_out(VERSION);
    say(
        p,
        &[format!("Diagnostic Level {}", o.diagnostic).as_bytes()],
    );
}

fn identity(p: &mut Process) -> Result<Option<Matrix>, Stop> {
    Ok(match p.matrix_identity(4, None)? {
        Returned::New(m) => Some(m),
        _ => None,
    })
}

/// The registration's file (§2.2).
fn from_file(p: &mut Process, o: &mut Options, facts: &mut Facts) -> Result<Option<Matrix>, Stop> {
    let name = o.reg.clone().unwrap_or_default();
    let mut got = RegisterRead::default();
    if p.read_register(&name, &mut got)? != 0 {
        return Err(refuse(p, &[b"ERROR: reading ", &name[..]].concat()));
    }
    facts.sizes = [got.inplane, got.betplane].map(Option::unwrap_or_default);
    if facts.brightness == 0.0 {
        facts.brightness = got.intensity.unwrap_or_default();
    }
    if !o.subject_given {
        o.subject = got.subject;
    }
    facts.method = got.method.unwrap_or_default();
    say(p, &[b"---- Input registration matrix --------"]);
    print(p, got.matrix.as_ref());
    say(p, &[format!("float2int = {}", facts.method).as_bytes()]);
    say(p, &[RULE]);
    Ok(got.matrix)
}

fn numbers(title: &str, v: [f64; 3]) -> Vec<u8> {
    let v = v.map(|x| sprintf_f64(b"%f", x));
    [title.as_bytes(), &v.join(&b' '), b"\n"].concat()
}

/// `--rot` and `--trans` (§2.3): on the left of the registration.
fn moved(p: &mut Process, o: &Options, mut r: Option<Matrix>) -> Result<Option<Matrix>, Stop> {
    let begin = |p: &mut Process, what: &str, r: Option<&Matrix>| {
        say(p, &[format!("Applying {what} matrix (R=M*R)").as_bytes()]);
        say(p, &[b"Current Reg Matrix is:"]);
        print(p, r);
    };
    if let Some(degrees) = o.turn {
        begin(p, "rotation", r.as_ref());
        p.put_out(&numbers("  Angles (deg): ", degrees));
        let radians = degrees.map(|d| div64(mul64(d, std::f64::consts::PI), 180.0));
        p.put_out(&numbers("  Angles (rad): ", radians));
        let m = p.mri_angles2_rot_mat(radians)?;
        say(p, &[b"  Rotation matrix:"]);
        print(p, Some(&m));
        r = chain(p, &[Some(&m), r.as_ref()])?;
    }
    if let Some(v) = o.shift {
        begin(p, "translation", r.as_ref());
        p.put_out(&numbers("  Trans (mm): ", v));
        let mut m = identity(p)?.ok_or(Stop::Exit(1))?;
        (1..).zip(v).for_each(|(row, x)| m.set(row, 4, x as f32));
        say(p, &[b"  Translation matrix:"]);
        print(p, Some(&m));
        r = chain(p, &[Some(&m), r.as_ref()])?;
    }
    Ok(r)
}

/// The talairach mode's transform: its file, its matrix, its information line.
struct Talairach {
    file: Vec<u8>,
    matrix: Matrix,
    info: Vec<u8>,
    /// What takes the target's centre back from 0.
    unzero: Option<Matrix>,
}

fn talairach_file(p: &mut Process, o: &Options) -> Result<Talairach, Stop> {
    let folder = [&o.folder()[..], b"/mri/transforms"].concat();
    if p.fio_dir_is_writable(&folder, 0) == 0 {
        p.put_out(b"\n\n");
        say(p, &[b"WARNING: cannot write to ", &folder, b"."]);
        say(p, &[b"You will not be able to save any edits."]);
        p.put_out(b"Hit Enter to continue: ");
        p.flush();
        if told(
            p,
            &FS_1785,
            "FreeSurfer waits for a character",
            "larmorx does not wait",
        ) {
            use std::io::Read;
            let _ = std::io::stdin().read(&mut [0]);
        }
        p.put_out(b" ... continuing\n\n");
    }
    let file = [&folder[..], b"/", &o.talairach_file].concat();
    let read = p.regio_read_mincxfm(&file, true);
    let (0, Some(matrix)) = (read.status, read.matrix) else {
        return Err(Stop::Exit(1));
    };
    say(p, &[&o.talairach_file, b" ---------------------"]);
    print(p, Some(&matrix));
    Ok(Talairach {
        file,
        matrix,
        info: read.info.unwrap_or_default(),
        unzero: None,
    })
}

/// `--seg` and its like (§2.4): read, and used by nothing.
fn segmentation(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let home = o
        .home
        .clone()
        .ok_or_else(|| refuse(p, b"ERROR: FREESURFER_HOME undefined. "))?;
    let table = [&home[..], b"/FreeSurferColorLUT.txt"].concat();
    let _ = p.ctab_read_ascii(&table);
    let name = match (&o.segmentation, &o.segmentation_volume) {
        (Some(s), _) => [&o.folder()[..], b"/mri/", s, b".mgz"].concat(),
        (None, v) => v.clone().unwrap_or_default(),
    };
    if p.read_volume(&name, ftype::UNKNOWN, true)?.is_none() {
        return Err(Stop::Exit(1));
    }
    p.put_out(b" \n \n \nComputing seg boundary  ...  done\n \n \n \n");
    Ok(())
}

struct Run<'a> {
    o: &'a Options,
    facts: Facts,
    file: bool,
}

impl Run<'_> {
    fn go(
        mut self,
        p: &mut Process,
        start: Option<Matrix>,
        mut talairach: Option<Talairach>,
        later: bool,
    ) -> Result<i32, Stop> {
        let o = self.o;
        let names = self.names(p)?;
        let mut target = loaded(p, &names[0], "target")?;
        // the talairach mode: the target's centre taken as 0
        let mut atlas = None;
        let own = target.clone();
        if let Some(t) = &mut talairach {
            let mut m = t.matrix.clone();
            if o.centre_at_zero {
                say(p, &[b"Zeroing CRAS of target"]);
                let scanner = p.vox2ras_scanner(&target, 0, false)?;
                target.c = [0.0; 3];
                (target.i_to_r, target.r_to_i) = (None, None);
                let zeroed = p.vox2ras_scanner(&target, 0, false)?;
                let back = inverse(p, Some(&zeroed))?;
                let moved = chain(p, &[Some(&scanner), back.as_ref()])?;
                m = chain(p, &[Some(&m), moved.as_ref()])?.ok_or(Stop::Exit(1))?;
                t.unzero = inverse(p, moved.as_ref())?;
                say(p, &[b"new xfm -----------------"]);
                print(p, Some(&m));
                say(p, &[b"---------------------"]);
            }
            atlas = Some(m);
        }
        if let Some(letters) = &o.orientation[0] {
            say(p, &[b"Setting targ orientation to ", letters]);
            oriented(p, &mut target, letters)?;
        }
        let name = (names[0].name.clone().unwrap_or_default(), names[0].format);
        let mut pair = self.pair(p, target, name)?;
        if pair.to_grid.is_some() {
            // (FreeSurfer reads such a target's header again, its own centre and orientation with it)
            pair.target.c = own.c;
            let turned = o.orientation[0].is_some() && self.shows_target();
            if turned
                && told(
                    p,
                    &FS_1775,
                    "the file's own orientation",
                    "the orientation given",
                )
            {
                pair.target = own.clone();
            }
        }
        let shown = |p: &mut Process, g: &VolGeom| {
            if atlas.is_some() && !o.tkregister_matrices {
                p.vox2ras_scanner(g, 0, false)
            } else {
                p.vox2ras_tkreg(g)
            }
        };
        say(p, &[b"Ttarg: --------------------"]);
        let m = shown(p, &pair.grid)?;
        print(p, Some(&m));
        pair.moving = loaded(p, &names[1], "movable")?;
        if let Some(letters) = &o.orientation[1] {
            say(p, &[b"Setting mov orientation to ", letters]);
            oriented(p, &mut pair.moving, letters)?;
        }
        say(p, &[b"Tmov: --------------------"]);
        let m = shown(p, &pair.moving)?;
        print(p, Some(&m));
        let (made, method) = (i32::from(o.from_headers), self.facts.method);
        say(
            p,
            &[format!("mkheaderreg = {made}, float2int = {method}").as_bytes()],
        );
        let mut r = match &atlas {
            Some(m) => pair.on_grid(p, Some(m.clone()))?,
            None => self.registration(p, &pair, start)?,
        };
        if later {
            r = moved(p, o, r)?;
        }
        let r = r.ok_or(Stop::Exit(1))?;
        self.report(p, &r)?;
        // the registration of the target itself
        let mut whole = pair.of_target(p, &r)?;
        if atlas.is_some() && self.wants_files() {
            let kept = "the atlas's transform as a tkregister one";
            if !told(
                p,
                &FS_1776,
                kept,
                "the registration between the two volumes",
            ) {
                pair.target = own.clone();
                let back = inverse(p, talairach.as_ref().map(|t| &t.matrix))?;
                let v = p.tkreg_from_native(&own, &pair.moving, back.as_ref())?;
                whole = v.ok_or(Stop::Exit(1))?;
            }
        }
        self.write(p, &pair, &whole, talairach.as_ref())
    }

    fn wants_files(&self) -> bool {
        let o = self.o;
        [&o.reg, &o.fsl_out, &o.freeview, &o.lta_out, &o.xfm_out]
            .iter()
            .any(|n| n.is_some())
    }

    /// Whether the target's orientation is seen in the results.
    fn shows_target(&self) -> bool {
        let o = self.o;
        let files = [&o.fsl_out, &o.freeview, &o.lta_out, &o.xfm_out];
        let array = |n: &[u8]| outputs::ends(n, b"lta") || outputs::ends(n, b"xfm");
        o.given.fsl.is_some()
            || files.iter().any(|n| n.is_some())
            || o.reg.as_deref().is_some_and(array)
    }

    /// The volumes' names and formats (§3), each header read once to see that it reads.
    fn names(&self, p: &mut Process) -> Result<[Volume; 2], Stop> {
        let o = self.o;
        let mut target = o.target.clone();
        let given = target.name.clone().unwrap_or_default();
        let path = if o.of_subject {
            let plain = [&o.folder()[..], b"/mri/", &given].concat();
            let ended = [&plain[..], b".mgz"].concat();
            if file_exists(&ended) {
                ended
            } else if file_exists(&plain) {
                plain
            } else {
                say(
                    p,
                    &[b"ERROR: could not find ", &given, b" as either mgz or COR"],
                );
                return Err(refuse(p, &plain));
            }
        } else if file_exists(&given) {
            given
        } else {
            return Err(refuse(p, &[b"ERROR: could not find ", &given[..]].concat()));
        };
        target.name = Some(path);
        let moving = if o.talairach { &o.atlas } else { &o.moving };
        let mut out = [target, moving.clone()];
        for v in &mut out {
            let name = v.name.clone().unwrap_or_default();
            if v.format == ftype::UNKNOWN {
                v.format = p.mri_identify(&name);
                if v.format == ftype::UNKNOWN {
                    return Err(refuse(
                        p,
                        &[b"ERROR: cannot determine type of ", &name[..]].concat(),
                    ));
                }
            }
        }
        for v in &out {
            let name = v.name.clone().unwrap_or_default();
            if p.read_header(&name, v.format)?.is_none() {
                let kind = format!(" as {}", v.format);
                return Err(refuse(
                    p,
                    &[b"ERROR: could not read ", &name[..], kind.as_bytes()].concat(),
                ));
            }
        }
        Ok(out)
    }

    fn pair(&self, p: &mut Process, target: VolGeom, name: (Vec<u8>, i32)) -> Result<Pair, Stop> {
        let mut pair = Pair {
            grid: target.clone(),
            moving: VolGeom::default(),
            to_grid: None,
            target,
        };
        let same = is_conformed(&pair.target);
        if self.o.conformed
            && !same
            && !told(
                p,
                &FS_1779,
                "the option does nothing",
                "the target conformed",
            )
        {
            say(p, &[b"Conforming target"]);
            let name = std::mem::take(&mut pair.target.fname);
            pair.target = conformed(&pair.target);
            pair.target.fname = name;
            pair.grid = pair.target.clone();
            return Ok(pair);
        }
        if !same {
            say(
                p,
                &[b"INFO: target does not conform to COR format, so I'm going to"],
            );
            say(
                p,
                &[b"reslice to COR. This will not affect the final registration."],
            );
            let _ = p.read_header(&name.0, name.1)?; // (once more, for the messages of its reader)
            pair.grid = conformed(&pair.target);
            pair.to_grid = p.tkreg_from_native(&pair.target, &pair.grid, None)?;
        }
        Ok(pair)
    }

    /// §4: the registration on the grid.
    fn registration(
        &mut self,
        p: &mut Process,
        pair: &Pair,
        start: Option<Matrix>,
    ) -> Result<Option<Matrix>, Stop> {
        let o = self.o;
        if o.from_headers {
            say(
                p,
                &[b"Computing reg from header (and possibly input matrix)"],
            );
            let mut r = if let Some(v) = &o.given.voxels {
                let own = pair.to_grid.is_none()
                    || !told(
                        p,
                        &FS_1774,
                        "from the conformed grid's voxels",
                        "from the target's voxels",
                    );
                if own {
                    let r = p.tkreg_from_vox2vox(&pair.target, &pair.moving, Some(v))?;
                    pair.on_grid(p, r)?
                } else {
                    p.tkreg_from_vox2vox(&pair.grid, &pair.moving, Some(v))?
                }
            } else {
                p.tkreg_from_native(&pair.grid, &pair.moving, o.change.as_ref())?
            };
            if let Some(m) = r.as_mut().filter(|_| o.centred) {
                (1..=3).for_each(|row| m.set(row, 4, 0.0));
            }
            return Ok(r);
        }
        if let Some(f) = &o.given.fsl {
            fsl_files(p);
            let r = p.fsl_to_tkreg(&pair.target, &pair.moving, Some(f))?;
            return pair.on_grid(p, r);
        }
        if let Some([volume, registration]) = &o.between {
            say(p, &[b"Creating reg from intermediate"]);
            let Some(between) = p.read_header(volume, ftype::UNKNOWN)? else {
                let text = [b"ERROR: reading intermediate volume ", &volume[..]];
                return Err(refuse(p, &text.concat()));
            };
            let mut got = RegisterRead::default();
            if p.read_register(registration, &mut got)? != 0 {
                let text = [
                    b"ERROR: reading intermediate registration ",
                    &registration[..],
                ];
                return Err(refuse(p, &text.concat()));
            }
            if self.facts.brightness == 0.0 {
                self.facts.brightness = got.intensity.unwrap_or_default();
            }
            self.facts.no_sizes = true;
            // the intermediate volume's coordinates to the movable's, then the target's to the intermediate's
            let r = p.tkreg_from_native(&between.geom, &pair.moving, None)?;
            let r = chain(p, &[r.as_ref(), got.matrix.as_ref()])?;
            if pair.to_grid.is_some()
                && told(
                    p,
                    &FS_1773,
                    "taken as the conformed grid's",
                    "from the target",
                )
            {
                return Ok(r);
            }
            return pair.on_grid(p, r);
        }
        let mut r = pair.on_grid(p, start)?;
        if self.facts.method == 2 && self.file {
            if o.fix {
                say(p, &[b"INFO: making tkreg matrix compatible with round"]);
                r = p.fix_tkreg(&pair.moving, r.as_ref())?;
                say(p, &[b"---- New registration matrix --------"]);
                print(p, r.as_ref());
                say(p, &[RULE]);
            } else {
                for line in [
                    "INFO: this registration matrix was created using",
                    "      the old float2int truncation method and you",
                    "      have chosen not to fix it (--nofix), so",
                    "      the registration may be shifted.",
                ] {
                    say(p, &[line.as_bytes()]);
                }
            }
        }
        Ok(r)
    }

    /// The registration as it is used from here on.
    fn report(&mut self, p: &mut Process, r: &Matrix) -> Result<(), Stop> {
        let o = self.o;
        let computed = o.from_headers || o.given.fsl.is_some() || o.identity;
        if o.talairach {
            self.facts.sizes = [1.0; 2];
            self.facts.brightness = 1.0;
        } else if computed {
            say(p, &[b"---- Input registration matrix (computed) --------"]);
            print(p, Some(r));
            say(p, &[RULE]);
            self.facts.sizes = [-1.0; 2]; // (the movable's, set where they are written)
            if self.facts.brightness == 0.0 {
                self.facts.brightness = 0.15;
            }
        }
        say(p, &[b"---- Input registration matrix --------"]);
        print(p, Some(r));
        let d = f64::from(p.matrix_determinant(r));
        say(p, &[b"Determinant ", &sprintf_f64(b"%g", d)]);
        if let Some(name) = &o.determinant {
            outputs::determinant(p, name, d)?;
        }
        say(
            p,
            &[b"subject = ", o.subject.as_deref().unwrap_or(b"(null)")],
        );
        Ok(())
    }
}

/// `INFO: loading target <path>` and the header.
fn loaded(p: &mut Process, v: &Volume, what: &str) -> Result<VolGeom, Stop> {
    let name = v.name.clone().unwrap_or_default();
    say(p, &[format!("INFO: loading {what} ").as_bytes(), &name]);
    let m = p.read_header(&name, v.format)?;
    m.map(|m| m.geom).ok_or(Stop::Exit(1))
}

/// A volume's orientation replaced by three letters.
fn oriented(p: &mut Process, g: &mut VolGeom, letters: &[u8]) -> Result<(), Stop> {
    let mut m = p.mri_from_vol_geom(g, larmorx_fs_core::mri::types::UCHAR, 1, true)?;
    if p.mri_orientation_string_to_dircos(&mut m, letters) != 0 {
        return Err(fail(
            p,
            codes::BAD_PARM,
            &[b"ERROR: the orientation ", letters],
        ));
    }
    let name = std::mem::take(&mut g.fname);
    *g = m.geom;
    g.fname = name;
    Ok(())
}
