// SPDX-License-Identifier: Apache-2.0
//! `mri_cc`'s command line (`specs/mri_cc.md` §1).

use larmorx_core::defects::{FS_1203, FS_1211, FS_1212, FS_1213};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::{ABORTED, CRASHED, HELP, failed};
use crate::text::doubles;

/// The most divisions of the corpus callosum.
const MOST: i32 = 50;
/// The names' buffers.
const LONGEST: usize = 1024;

pub struct Options {
    /// The subjects' folder.
    pub folder: Option<Vec<u8>>,
    pub labels: Vec<u8>,
    pub intensities: Vec<u8>,
    pub transform: Option<Vec<u8>>,
    pub output: Vec<u8>,
    /// A segmentation that holds the corpus callosum already is taken.
    pub force: bool,
    /// Only one hemisphere: the segmentation is copied.
    pub one_side: bool,
    /// How far the plane is turned at most, each way, in radians.
    pub half_width: f64,
    pub fornix: bool,
    pub divisions: i32,
    pub skip: i32,
    /// The corpus callosum is found by the segmentation, not by the white matter alone.
    pub by_labels: bool,
    /// The slab's half thickness.
    pub thickness: i32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            folder: None,
            labels: b"aseg.mgz".to_vec(),
            intensities: b"norm.mgz".to_vec(),
            transform: None,
            output: b"aseg_with_cc.mgz".to_vec(),
            force: false,
            one_side: false,
            half_width: radians(7.0),
            fornix: false,
            divisions: 5,
            skip: 0,
            by_labels: true,
            thickness: 2,
        }
    }
}

pub fn radians(degrees: f64) -> f64 {
    2.0 * std::f64::consts::PI * degrees / 360.0
}

pub fn degrees(radians: f64) -> f64 {
    360.0 * radians / (2.0 * std::f64::consts::PI)
}

/// The bytes that FreeSurfer's standard output holds back.
const BUFFER: usize = 4096;

/// The help, and the end.
fn help(said: &mut Vec<u8>) -> Stop {
    said.extend(HELP);
    Stop::Exit(1)
}

/// A name as FreeSurfer copies it: one that its buffer does not hold ends it (FS-1212).
pub fn copied(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, Stop> {
    if name.len() < LONGEST {
        return Ok(name.to_vec());
    }
    if p.mode().reproduce() {
        p.note(&FS_1212, "FreeSurfer's end");
        p.put_err(b"*** buffer overflow detected ***: terminated\n");
        return Err(ABORTED);
    }
    p.note(&FS_1212, "the name kept whole");
    Ok(name.to_vec())
}

/// An option's values, or the end where FreeSurfer crashes for want of them (FS-1203).
fn values<'a>(
    p: &mut Process,
    said: &mut Vec<u8>,
    option: &[u8],
    words: &'a [Vec<u8>],
    n: usize,
) -> Result<&'a [Vec<u8>], Stop> {
    if let Some(values) = words.get(..n) {
        return Ok(values);
    }
    if p.mode().reproduce() {
        p.note(&FS_1203, "FreeSurfer's crash");
        return Err(CRASHED);
    }
    p.note(&FS_1203, "an error");
    let needs = format!(" needs {n} value(s)\n");
    p.put_err(&[b"mri_cc: option ", option, needs.as_bytes()].concat());
    Err(help(said))
}

/// The options, and the arguments after them.
pub fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut said = Vec::new();
    let read = read(p, args, &mut o, &mut said);
    // (what waits in FreeSurfer's buffer is lost where it crashes)
    if matches!(read, Err(CRASHED | ABORTED)) {
        said.truncate(said.len() / BUFFER * BUFFER);
    }
    p.put_out(&said);
    Ok((o, read?))
}

fn read<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
    o: &mut Options,
    said: &mut Vec<u8>,
) -> Result<&'a [Vec<u8>], Stop> {
    let mut rest = args;
    while let Some((option, words)) = rest.split_first() {
        let Some(name) = option.strip_prefix(b"-") else {
            break;
        };
        let taken = one(p, o, said, [option, &name.to_ascii_lowercase()], words)?;
        rest = &words[taken..];
    }
    Ok(rest)
}

/// One option: how many words it took.
fn one(
    p: &mut Process,
    o: &mut Options,
    said: &mut Vec<u8>,
    [option, name]: [&[u8]; 2],
    words: &[Vec<u8>],
) -> Result<usize, Stop> {
    let named = |p: &mut Process, said: &mut Vec<u8>, before: &str, after: &str| {
        let name = values(p, said, option, words, 1)?[0].as_slice();
        let name = copied(p, name)?;
        said.extend_from_slice(&[before.as_bytes(), &name, after.as_bytes()].concat());
        Ok::<_, Stop>(name)
    };
    let word = |p: &mut Process, said: &mut Vec<u8>| {
        values(p, said, option, words, 1).map(|v| v[0].as_slice())
    };
    match name {
        b"sdir" => o.folder = Some(named(p, said, "using ", " as SUBJECTS_DIR...\n")?),
        b"-help" | b"-usage" => return Err(help(said)),
        b"debug_voxel" => {
            let v = values(p, said, option, words, 3)?;
            p.gvoxel = [0, 1, 2].map(|k| atoi(&v[k]));
            let [x, y, z] = p.gvoxel;
            said.extend_from_slice(format!("debugging voxel ({x}, {y}, {z})\n").as_bytes());
            return Ok(3);
        }
        b"aseg" => {
            o.labels = named(p, said, "will read input aseg from ", "\n")?;
            o.by_labels = true;
        }
        b"norm" => o.intensities = named(p, said, "will read norm from ", "\n")?,
        b"lta" => o.transform = Some(named(p, said, "will write lta as ", "\n")?),
        b"force" => {
            o.force = true;
            said.extend(b"processing regardless of existence of cc in input volume\n");
            return Ok(0);
        }
        b"lh" | b"rh" => {
            o.one_side = true;
            let side: &[u8] = if name == b"lh" { b"left" } else { b"right" };
            said.extend_from_slice(&[b"assuming only ", side, b" hemisphere image\n"].concat());
            return Ok(0);
        }
        _ => match name.first().copied().unwrap_or(0) {
            b'm' => {
                o.half_width = radians(atof(word(p, said)?));
                said.extend_from_slice(&doubles(
                    "setting maximum rotation search to %2.1f deg\n",
                    &[degrees(o.half_width)],
                ));
            }
            b'?' | b'h' | b'u' => return Err(help(said)),
            b'f' => {
                o.fornix = true;
                said.extend(b"including fornix in segmentation\n");
                return Ok(0);
            }
            b'd' => {
                o.divisions = atoi(word(p, said)?);
                divisions(p, said, o.divisions)?;
            }
            b's' => {
                o.skip = atoi(word(p, said)?);
                let text = format!("skipping {} voxels in rotational alignment\n", o.skip);
                said.extend_from_slice(text.as_bytes());
            }
            b'a' => {
                o.by_labels = atoi(word(p, said)?) != 0;
                let not: &[u8] = if o.by_labels { b"" } else { b"not " };
                let text = b"using aseg as input instead of wm volume\n";
                said.extend_from_slice(&[not, text, b""].concat());
            }
            b'o' => o.output = named(p, said, "writing aseg with cc labels to ", "\n")?,
            b't' => {
                o.thickness = atoi(word(p, said)?);
                let whole = o.thickness.wrapping_mul(2).wrapping_add(1);
                said.extend_from_slice(
                    format!("setting callosum thickness to {whole} mm\n").as_bytes(),
                );
            }
            _ => {
                said.extend_from_slice(&[b"unknown option ", option, b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        },
    }
    Ok(1)
}

/// The count of divisions, checked.
fn divisions(p: &mut Process, said: &mut Vec<u8>, n: i32) -> Result<(), Stop> {
    if n > MOST {
        if p.mode().reproduce() {
            p.note(&FS_1211, "FreeSurfer's crash");
            return Err(CRASHED);
        }
        p.note(&FS_1211, "the error it means");
        let text = format!("too many CC divisions specified (max = {MOST})\n");
        return Err(failed(p, codes::UNSUPPORTED, text.as_bytes()));
    }
    if n < 1 {
        if p.mode().fix() {
            p.note(&FS_1213, "an error");
            let text = format!("the number of CC divisions must be at least 1 (-d {n})\n");
            return Err(failed(p, codes::BAD_PARM, text.as_bytes()));
        }
        p.note(&FS_1213, "one label, or none");
    }
    said.extend_from_slice(format!("subdividing the cc into {n} compartments\n").as_bytes());
    Ok(())
}
