// SPDX-License-Identifier: Apache-2.0
//! `mri_edit_wm_with_aseg` (`specs/mri_edit_wm_with_aseg.md`): the white matter's segmentation edited by
//! the labels of the subcortical one: ventricles and deep structures filled, cerebellum taken out,
//! the medial temporal lobe closed towards the cortex.
//!
//! [`program`] reads the command line (§1) and follows FreeSurfer's steps; [`head`] holds the labels,
//! [`white`] the volume being edited, [`paths`] §3.1's search, [`edits`] §3.2's passes and §3.3,
//! [`fixes`] the edits that are also programs of their own.

mod edits;
mod fixes;
mod head;
mod paths;
mod white;

use std::time::Instant;

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_07, FS_1238, FS_1239, FS_1240};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use crate::input::Reader;
use crate::text::doubles;
use edits::{Edits, Rules};
use fixes::Junction;
use head::Labels;
use white::{Bytes, White};

const PROGRAM: &str = "mri_edit_wm_with_aseg";
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

/// The values given for the two hemispheres.
type Sides = [f64; 2];

struct Options {
    rules: Rules,
    /// The edits kept: those of the output's file, or of the input's.
    keep: Option<Kept>,
    /// `-lh`, `-rh`.
    only: [bool; 2],
    /// `-fix-scm-ha`'s dilations.
    subcortical: Option<i32>,
    entorhinal: Option<(Mri, i32, Sides)>,
    junction: Option<(Junction, Sides)>,
    medial_values: Option<Sides>,
    lesions: Option<Vec<u8>>,
}

#[derive(Clone, Copy)]
enum Kept {
    OfOutput,
    OfInput,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let start = Instant::now();
    let (versions, mut words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 {
        if words.len() <= 1 {
            return Ok(0);
        }
        // FreeSurfer goes on with as many arguments as before: the last places keep the last one
        if p.mode().reproduce() {
            let last = argv.last().cloned().unwrap_or_default();
            words.extend(std::iter::repeat_n(last, versions));
            p.note(&FS_07, "the last argument again for each version option");
        } else {
            p.note(&FS_07, "the arguments left after the version options");
        }
    }
    for word in &words {
        p.put_out(&[word, &b" "[..]].concat());
    }
    p.put_out(b"\n");
    p.diag_init();
    // (the line kept in the output has the version options too)
    let command: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&command, PROGRAM.as_bytes());
    let (o, names) = parse(p, words.get(1..).unwrap_or_default())?;
    let [white, t1, labels, out, ..] = names else {
        return Err(help(p, 1));
    };
    run(p, o, [white, t1, labels, out], command, start)
}

fn help(p: &mut Process, status: i32) -> Stop {
    p.put_out(HELP);
    Stop::Exit(status)
}

/// The options that take values: their names and how many.
const VALUES: [(&[u8], usize); 11] = [
    (b"FILLVEN", 1),
    (b"FIX-SCM-HA", 1),
    (b"FIX-SCM-HA-ONLY", 4),
    (b"FIX-ENTO-WM", 4),
    (b"SA-FIX-ENTO-WM", 6),
    (b"LABEL-ACJ", 2),
    (b"FIX-ACJ", 3),
    (b"SA-FIX-ACJ", 5),
    (b"KEEP-HAILVCP", 2),
    (b"DEBUG_VOXEL", 3),
    (b"WMSA", 1),
];

/// An option's values, those of the command line that are there.
struct Given<'a>(&'a [Vec<u8>]);

impl<'a> Given<'a> {
    /// A value; the crash where FreeSurfer goes on without it.
    fn text(&self, k: usize) -> Result<&'a [u8], Stop> {
        self.0.get(k).map(Vec::as_slice).ok_or(CRASHED)
    }

    fn whole(&self, k: usize) -> Result<i32, Stop> {
        self.text(k).map(atoi)
    }

    /// Two numbers by `sscanf`; what is none keeps its value.
    fn sides(&self, k: usize, before: Sides) -> Result<Sides, Stop> {
        let number = |k: usize, v| self.text(k).map(|w| sscanf_f64(w).unwrap_or(v));
        Ok([number(k, before[0])?, number(k + 1, before[1])?])
    }
}

/// `MRIread` of a volume without which the program ends with status 1.
fn needed(p: &mut Process, name: &[u8]) -> Result<Mri, Stop> {
    let read = Reader::default().read_named(p, name)?;
    read.ok_or(Stop::Exit(1))
}

/// §1: the options, done as they are read, and the names after them.
fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options {
        rules: Rules {
            fill_ventricles: true,
            keep_dysplasia: false,
            fill_white: false,
            debug_voxel: None,
        },
        keep: None,
        only: [false; 2],
        subcortical: None,
        entorhinal: None,
        junction: None,
        medial_values: None,
        lesions: None,
    };
    let (mut level, mut sides, mut junction_sides, mut medial) = (0, [0.0; 2], [0.0; 2], [0.0; 2]);
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        // (this one name counts as it is written)
        let upper = match name {
            b"fillven" => b"FILLVEN".to_vec(),
            _ if name.eq_ignore_ascii_case(b"fillven") => Vec::new(),
            _ => name.to_ascii_uppercase(),
        };
        let takes = VALUES.iter().find(|(n, _)| *n == upper);
        let takes = takes.map_or(0, |&(_, n)| n);
        let given = Given(&after[..takes.min(after.len())]);
        if after.len() < takes && upper != b"WMSA" {
            if p.mode().fix() {
                p.note(&FS_1239, "an error and the help");
                let needs = format!(" needs {takes} value(s)\n");
                let text = [
                    b"mri_edit_wm_with_aseg: option ",
                    &arg[..],
                    needs.as_bytes(),
                ];
                p.put_err(&text.concat());
                return Err(help(p, 1));
            }
            p.note(&FS_1239, "FreeSurfer's crash");
        }
        rest = &after[takes.min(after.len())..];
        match &upper[..] {
            b"DILATE" => {}
            b"-HELP" | b"-USAGE" => return Err(help(p, 0)),
            b"FILLVEN" => {
                o.rules.fill_ventricles = given.whole(0)? != 0;
                p.put_out(if o.rules.fill_ventricles {
                    b"filling ventricles\n"
                } else {
                    b"not filling ventricles\n"
                });
            }
            b"KEEP" => {
                p.put_err(b"preserving editing changes in output volume...\n");
                // (the input's stay, once asked for)
                o.keep.get_or_insert(Kept::OfOutput);
            }
            b"KEEP-IN" => {
                p.put_err(b"preserving editing changes in input volume...\n");
                o.keep = Some(Kept::OfInput);
            }
            b"FCD" => {
                p.put_err(b"preserving focal cortical dysplasias - not filling non-wm lesions\n");
                o.rules.keep_dysplasia = true;
            }
            b"LH" => {
                p.put_err(b"assuming input is only lh\n");
                o.only[0] = true;
            }
            b"RH" => {
                p.put_err(b"assuming input is only rh\n");
                o.only[1] = true;
            }
            b"FIX-SCM-HA" => {
                let n = given.whole(0)?;
                p.put_out(format!("FixSCM HA {n}\n").as_bytes());
                o.subcortical = Some(n);
            }
            b"FIX-SCM-HA-ONLY" => {
                let labels = needed(p, given.text(0)?)?;
                let mut mass = needed(p, given.text(1)?)?;
                let n = given.whole(2)?;
                let out = given.text(3)?;
                let labels = Labels::of(p, &labels)?;
                fixes::subcortical_mass(p, &mut mass, &labels, n)?;
                return Err(written(p, &mut mass, out)?);
            }
            b"FIX-ENTO-WM" | b"SA-FIX-ENTO-WM" => {
                let entorhinal = needed(p, given.text(0)?)?;
                level = sscanf_i32(given.text(1)?).unwrap_or(level);
                sides = given.sides(2, sides)?;
                p.put_out(&doubles(&format!("Fixing entowm {level} %g %g\n"), &sides));
                if upper.starts_with(b"SA") {
                    let mut m = needed(p, given.text(4)?)?;
                    let out = given.text(5)?;
                    fixes::entorhinal(p, &mut m, &entorhinal, level, sides)?;
                    return Err(written(p, &mut m, out)?);
                }
                o.entorhinal = Some((entorhinal, level, sides));
            }
            b"LABEL-ACJ" => {
                let labels = needed(p, given.text(0)?)?;
                let junction = Junction::of(p, &labels, true)?;
                let mut m = junction.volume(p, &labels)?;
                return Err(written(p, &mut m, given.text(1)?)?);
            }
            b"FIX-ACJ" | b"SA-FIX-ACJ" => {
                let labels = needed(p, given.text(0)?)?;
                let junction = Junction::of(p, &labels, false)?;
                drop(labels);
                junction_sides = given.sides(1, junction_sides)?;
                p.put_out(&doubles("Fixing ACJ %g %g\n", &junction_sides));
                if upper.starts_with(b"SA") {
                    let mut m = needed(p, given.text(3)?)?;
                    let out = given.text(4)?;
                    junction.fill(p, &mut m, junction_sides)?;
                    return Err(written(p, &mut m, out)?);
                }
                o.junction = Some((junction, junction_sides));
            }
            b"WMSA" => o.lesions = given.0.first().cloned(),
            b"FILL-SEG-WM" => o.rules.fill_white = true,
            b"NO-FILL-SEG-WM" => o.rules.fill_white = false,
            b"KEEP-HAILVCP" => {
                medial = given.sides(0, medial)?;
                o.medial_values = Some(medial);
                if p.mode().reproduce() {
                    p.note(&FS_1238, "the two values are the next arguments too");
                    rest = after;
                } else {
                    p.note(&FS_1238, "the two values are taken");
                }
            }
            b"DEBUG_VOXEL" => {
                let [x, y, z] = [given.whole(0)?, given.whole(1)?, given.whole(2)?];
                p.put_out(format!("debugging voxel ({x}, {y}, {z})\n").as_bytes());
                o.rules.debug_voxel = Some([x, y, z]);
            }
            [b'?' | b'H' | b'U', ..] => return Err(help(p, 0)),
            _ => {
                p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok((o, rest))
}

/// A stand-alone option's volume written: the end of the program with the writer's code.
fn written(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<Stop, Stop> {
    let code = p.mri_write(m, name, -1)?;
    Ok(Stop::Exit(code & 0xff))
}

fn extents(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

/// §2 to §4: the program.
fn run(
    p: &mut Process,
    o: Options,
    [white, t1, labels, out]: [&[u8]; 4],
    command: Vec<u8>,
    start: Instant,
) -> Result<i32, Stop> {
    let mut reader = Reader::default();
    let mut read = |p: &mut Process, what: &str, name: &[u8]| -> Result<Mri, Stop> {
        let read = reader.read_named(p, name)?;
        if read.is_none() {
            let text = format!("mri_edit_wm_with_aseg: could not read {what} volume from ");
            p.error_exit(codes::NO_FILE, &[text.as_bytes(), name].concat())?;
        }
        read.ok_or(Stop::Exit(1))
    };
    p.put_out(&[b"reading wm segmentation from ", white, b"...\n"].concat());
    let mut wm = read(p, "wm", white)?;
    if wm.kind != types::UCHAR {
        let text = [
            b"mri_edit_wm_with_aseg: volume ",
            white,
            b" must be MRI_UCHAR",
        ];
        p.error_exit(codes::UNSUPPORTED, &text.concat())?;
    }
    wm.cmdlines.push(command);
    let mut brain = read(p, "T1/brain", t1)?;
    if brain.kind != types::UCHAR {
        match p.mri_change_type(&brain, types::UCHAR, 0.0, 1.0, 1)? {
            Some(bytes) => brain = bytes,
            None => return Err(CRASHED),
        }
    }
    let segmentation = read(p, "aseg", labels)?;
    let labels = Labels::of(p, &segmentation)?;
    let kind = (segmentation.kind, segmentation.bytes_per_vox as usize);
    drop(segmentation);

    let size = extents(&wm);
    white::check_extents(p, size, labels.size);
    let brain_size = extents(&brain);
    let brain = Bytes::new(
        p,
        brain_size,
        brain.voxels.as_deref_mut().unwrap_or_default(),
    );
    let first = size.iter().map(|&n| n.max(0) as usize).product();
    let voxels = wm.voxels.as_deref_mut().unwrap_or_default();
    let voxels = &mut voxels[..first];
    let mut white_matter = White::new(Bytes::new(p, size, voxels));
    paths::close(p, &labels, kind, &brain, &mut white_matter);
    let mut edits = Edits::new(&labels, &brain, white_matter, o.rules);
    edits.run(p);
    edits.above_medial_temporal_lobe(p);
    drop(edits);

    if let Some(n) = o.subcortical {
        fixes::subcortical_mass(p, &mut wm, &labels, n)?;
    }
    if let Some(kept) = o.keep {
        let name = match kept {
            Kept::OfOutput => out,
            Kept::OfInput => white,
        };
        p.put_out(&[b"propagating editing to output volume from ", name, b"\n"].concat());
        if !fixes::keep_edits(p, &mut wm, name)? {
            return Ok(1);
        }
    }
    fixes::one_hemisphere(p, &mut wm, &labels, o.only);
    if let Some((entorhinal, level, sides)) = &o.entorhinal {
        fixes::entorhinal(p, &mut wm, entorhinal, *level, *sides)?;
    }
    if let Some((junction, sides)) = &o.junction {
        junction.fill(p, &mut wm, *sides)?;
    }
    if let Some(sides) = o.medial_values {
        fixes::medial_structures(p, &mut wm, &labels, sides);
    }
    if let Some(name) = &o.lesions {
        p.put_out(&[b"Applying WMSA edits from ", &name[..], b"\n"].concat());
        let lesions = needed(p, name)?;
        fixes::lesions(p, &mut wm, &lesions)?;
    }
    p.put_out(&[b"writing edited volume to ", out, b"....\n"].concat());
    let failed = p.mri_write(&mut wm, out, -1)? != 0;
    let minutes = start.elapsed().as_secs_f64() / 60.0;
    p.put_err(&doubles("auto filling took %2.2f minutes\n", &[minutes]));
    if failed {
        if p.mode().fix() {
            p.note(&FS_1240, "exit status 1");
            return Ok(1);
        }
        p.note(&FS_1240, "exit status 0");
    }
    Ok(0)
}
