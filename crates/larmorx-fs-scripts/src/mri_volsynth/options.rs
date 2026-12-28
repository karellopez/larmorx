// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mri_volsynth.md` §1).

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1997, FS_1998, FS_1999, FS_2011};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::ControlPoints;
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read::counts;

use super::{HELP, USAGE_ENDS};
use crate::CRASHED;

/// A file and the format its name does not say.
pub(super) type Named = (Vec<u8>, Option<Vec<u8>>);

pub(super) struct Options {
    pub out: Option<Named>,
    pub template: Option<Named>,
    /// `--curv`: a subject, a hemisphere.
    pub curvature: Option<(Vec<u8>, Vec<u8>)>,
    pub size: [i32; 4],
    pub sized: bool,
    pub frames: i32,
    /// Voxel sizes and repetition time.
    pub voxel: [f32; 4],
    pub voxel_given: bool,
    /// Voxel sizes that change the template's size too.
    pub resized: bool,
    /// The repetition time of `--tr`, which FreeSurfer does not use.
    pub repetition: Option<f32>,
    pub cosines: [[f32; 3]; 3],
    pub centre: [f32; 3],
    pub first: Option<[f32; 3]>,
    pub seed: i64,
    pub seed_file: Option<Vec<u8>>,
    pub distribution: Vec<u8>,
    pub mean: f64,
    pub deviation: f64,
    /// The degrees of freedom, an F distribution's denominator's too.
    pub freedom: i32,
    pub numerator: i32,
    pub a: f64,
    pub b: f64,
    pub radius: f64,
    pub radius_mm: Option<f64>,
    /// (whole numbers: `2.9` is 2)
    pub middle: [i32; 3],
    pub middle_given: bool,
    pub at: [i32; 4],
    pub at_given: bool,
    pub delta: f64,
    pub background: f64,
    pub block: [i32; 6],
    pub grid: [i32; 3],
    pub edge: f64,
    pub points: Option<ControlPoints>,
    pub points_named: bool,
    pub squares: Option<Vec<u8>>,
    pub width: f64,
    pub fourier: bool,
    pub normalised: bool,
    pub rescaled: bool,
    pub heteroscedastic: Option<[f64; 2]>,
    pub offset: bool,
    pub middle_offset: bool,
    pub spike: i32,
    pub spike_given: bool,
    pub absolute: bool,
    pub precision: Option<Vec<u8>>,
    pub table: Option<Vec<u8>>,
    pub written: bool,
}

impl Options {
    fn new() -> Options {
        Options {
            out: None,
            template: None,
            curvature: None,
            size: [0; 4],
            sized: false,
            frames: -1,
            voxel: [1.0, 1.0, 1.0, 2.0],
            voxel_given: false,
            resized: false,
            repetition: None,
            cosines: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            centre: [0.0; 3],
            first: None,
            seed: -1,
            seed_file: None,
            distribution: b"gaussian".to_vec(),
            mean: 0.0,
            deviation: 1.0,
            freedom: 20,
            numerator: 2,
            a: 1.0,
            b: 0.0,
            radius: -1.0,
            radius_mm: None,
            middle: [0; 3],
            middle_given: false,
            at: [0; 4],
            at_given: false,
            delta: 1.0,
            background: 0.0,
            block: [0; 6],
            grid: [8, 8, 2],
            edge: -1.0,
            points: None,
            points_named: false,
            squares: None,
            width: 0.0,
            fourier: false,
            normalised: true,
            rescaled: false,
            heteroscedastic: None,
            offset: false,
            middle_offset: false,
            spike: -1,
            spike_given: false,
            absolute: false,
            precision: None,
            table: None,
            written: true,
        }
    }
}

/// How many values an option takes at least.
fn takes(name: &[u8]) -> usize {
    match name {
        b"--o" | b"--vol" | b"--template" | b"--temp" | b"--dim-surf" | b"--nframes" | b"--tr"
        | b"--TR" | b"--seed" | b"--seedfile" | b"--pdf" | b"--gmean" | b"--gstd" | b"--dof"
        | b"--dof-den" | b"--dof-num" | b"--val-a" | b"--val-b" | b"--vox-radius" | b"--radius"
        | b"--mm-radius" | b"--delta-val" | b"--delta-val-off" | b"--cube" | b"--cp"
        | b"--sum2" | b"--fwhm" | b"--spike" | b"--precision" | b"--ctab" => 1,
        b"--curv" | b"--hsc" => 2,
        b"--vox-size" | b"--cdircos" | b"--rdircos" | b"--sdircos" | b"--c_ras" | b"--p0"
        | b"--sphere-center" | b"--grid" | b"--hsynth" => 3,
        b"--dim" | b"--res" | b"--delta-crsf" => 4,
        b"--bb" => 6,
        _ => 0,
    }
}

/// What the command line asks for.
pub(super) enum Asked {
    Volume(Box<Options>),
    /// `--hsynth`: the residuals, their mask, a norm, the output.
    Residuals([Vec<u8>; 4]),
}

pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Asked, Stop> {
    let mut o = Options::new();
    let mut told = false;
    let mut rest = args;
    while let Some((option, after)) = rest.split_first() {
        if told {
            p.put_out(&[format!("{} ", rest.len()).as_bytes(), option, b"\n"].concat());
        }
        let count = takes(option);
        if after.len() < count {
            return Err(missing(p, option, count));
        }
        let given = &after[..count];
        rest = &after[count..];
        let text = |k: usize| given[k].clone();
        let real = |k: usize, to: &mut f64| *to = sscanf_f64(&given[k]).unwrap_or(*to);
        let single = |k: usize, to: &mut f32| {
            *to = sscanf_f64(&given[k]).map_or(*to, |v| v as f32);
        };
        let whole = |k: usize, to: &mut i32| *to = sscanf_i32(&given[k]).unwrap_or(*to);
        match &option[..] {
            b"--o" | b"--vol" => o.out = Some((text(0), format(p, &mut rest)?)),
            b"--template" | b"--temp" => o.template = Some((text(0), format(p, &mut rest)?)),
            b"--curv" => o.curvature = Some((text(0), text(1))),
            b"--dim" => {
                (0..4).for_each(|k| whole(k, &mut o.size[k]));
                o.sized = true;
            }
            b"--dim-surf" => {
                let Some(c) = counts(p, &given[0])? else {
                    return Err(Stop::Exit(1));
                };
                (o.size[0], o.size[1], o.size[2]) = (c.vertices as i32, 1, 1);
                if o.size[3] == 0 {
                    o.size[3] = 1;
                }
                o.sized = true;
            }
            b"--nframes" => {
                // (of the size too, which a later `--dim` changes again)
                whole(0, &mut o.frames);
                whole(0, &mut o.size[3]);
            }
            b"--res" => {
                (0..4).for_each(|k| single(k, &mut o.voxel[k]));
                o.voxel_given = true;
            }
            b"--vox-size" => {
                (0..3).for_each(|k| single(k, &mut o.voxel[k]));
                (o.voxel_given, o.resized) = (true, true);
                rest = sized(p, rest);
            }
            b"--tr" | b"--TR" => {
                let mut tr = 0.0;
                single(0, &mut tr);
                let reproduce = p.mode().reproduce();
                let what = ["the volume's repetition time", "no effect"];
                p.note(&FS_1997, what[usize::from(reproduce)]);
                o.repetition = (!reproduce).then_some(tr);
            }
            b"--cdircos" => (0..3).for_each(|k| single(k, &mut o.cosines[0][k])),
            b"--rdircos" => (0..3).for_each(|k| single(k, &mut o.cosines[1][k])),
            b"--sdircos" => (0..3).for_each(|k| single(k, &mut o.cosines[2][k])),
            b"--c_ras" => (0..3).for_each(|k| single(k, &mut o.centre[k])),
            b"--p0" => {
                let mut first = [0.0; 3];
                (0..3).for_each(|k| single(k, &mut first[k]));
                o.first = Some(first);
            }
            b"--seed" => o.seed = sscanf_i32(&given[0]).map_or(o.seed, i64::from),
            b"--seedfile" => o.seed_file = Some(text(0)),
            b"--pdf" => o.distribution = text(0),
            b"--gmean" => real(0, &mut o.mean),
            b"--gstd" => real(0, &mut o.deviation),
            b"--dof" | b"--dof-den" => whole(0, &mut o.freedom),
            b"--dof-num" => whole(0, &mut o.numerator),
            b"--val-a" => real(0, &mut o.a),
            b"--val-b" => {
                if !matches!(given[0].first(), Some(b'0'..=b'9' | b'-')) {
                    p.put_out(b"ERROR: --val-b must be a number\n");
                    return Err(Stop::Exit(1));
                }
                real(0, &mut o.b);
            }
            b"--vox-radius" | b"--radius" => real(0, &mut o.radius),
            b"--mm-radius" => {
                let mut radius = 0.0;
                real(0, &mut radius);
                o.radius_mm = Some(radius);
            }
            b"--sphere-center" => {
                (0..3).for_each(|k| whole(k, &mut o.middle[k]));
                o.middle_given = true;
            }
            b"--delta-crsf" => {
                (0..4).for_each(|k| whole(k, &mut o.at[k]));
                o.at_given = true;
            }
            b"--delta-val" => real(0, &mut o.delta),
            b"--delta-val-off" => real(0, &mut o.background),
            b"--bb" => {
                (0..6).for_each(|k| whole(k, &mut o.block[k]));
                o.distribution = b"boundingbox".to_vec();
            }
            b"--grid" => {
                (0..3).for_each(|k| whole(k, &mut o.grid[k]));
                o.distribution = b"grid".to_vec();
            }
            b"--cube" => {
                real(0, &mut o.edge);
                o.distribution = b"cube".to_vec();
            }
            b"--cp" => {
                p.put_out(&[b"Reading control points from ", &given[0][..], b"\n"].concat());
                points(p, &mut o, &given[0])?;
            }
            b"--sum2" => {
                o.squares = Some(text(0));
                o.distribution = b"delta".to_vec();
                o.frames = 1;
            }
            b"--fwhm" => real(0, &mut o.width),
            b"--hsc" => {
                let mut ends = [0.0; 2];
                (0..2).for_each(|k| real(k, &mut ends[k]));
                o.heteroscedastic = Some(ends);
            }
            b"--spike" => {
                whole(0, &mut o.spike);
                o.spike_given = true;
            }
            b"--precision" => o.precision = Some(text(0)),
            b"--ctab" => o.table = Some(text(0)),
            b"--hsynth" => {
                let Some(out) = rest.first() else {
                    return Err(lacking(p, "--hsynth needs its output"));
                };
                return Ok(Asked::Residuals([text(0), text(1), text(2), out.clone()]));
            }
            other => match &other.to_ascii_lowercase()[..] {
                b"--help" => {
                    p.put_out(HELP.as_bytes());
                    return Err(Stop::Exit(1));
                }
                b"--version" => {
                    p.put_out(format!("{VERSION}\n").as_bytes());
                    return Err(Stop::Exit(1));
                }
                b"--checker" => o.distribution = b"checker".to_vec(),
                b"--fft" => o.fourier = true,
                b"--nogmnnorm" => o.normalised = false,
                b"--rescale" => o.rescaled = true,
                b"--norescale" => o.rescaled = false,
                b"--offset" => o.offset = true,
                b"--offset-mid" => (o.offset, o.middle_offset) = (true, true),
                b"--abs" => o.absolute = true,
                b"--no-output" => o.written = false,
                b"--debug" => told = true,
                _ => {
                    p.put_err(&[b"ERROR: Option ", &option[..], b" unknown\n"].concat());
                    if option.first() == Some(&b'-') && option.get(1) != Some(&b'-') {
                        let meant = [b"       Did you really mean -", &option[..], b" ?\n"];
                        p.put_err(&meant.concat());
                    }
                    return Err(Stop::Exit(255));
                }
            },
        }
    }
    Ok(Asked::Volume(Box::new(o)))
}

/// The end at an option that lacks values.
fn missing(p: &mut Process, option: &[u8], count: usize) -> Stop {
    let plural = if count == 1 { "" } else { "s" };
    let needs = format!(" flag needs {count} argument{plural}\n");
    p.put_err(&[b"ERROR: ", option, needs.as_bytes()].concat());
    Stop::Exit(255)
}

/// The word after a file's name is its format, unless it is an option.
fn format(p: &mut Process, rest: &mut &[Vec<u8>]) -> Result<Option<Vec<u8>>, Stop> {
    let Some((next, after)) = rest.split_first().filter(|(n, _)| !n.starts_with(b"--")) else {
        return Ok(None);
    };
    *rest = after;
    if p.string_to_type(next) == ftype::UNKNOWN {
        p.put_out(&[b"ERROR: format string ", &next[..], b" unrecognized\n"].concat());
        return Err(Stop::Exit(1));
    }
    Ok(Some(next.clone()))
}

/// What follows the three sizes of `--vox-size`: FreeSurfer drops the next word (FS-1998).
fn sized<'a>(p: &mut Process, rest: &'a [Vec<u8>]) -> &'a [Vec<u8>] {
    let Some((next, after)) = rest.split_first() else {
        return rest;
    };
    let number = sscanf_f64(next).is_some();
    if number {
        return after;
    }
    let reproduce = p.mode().reproduce();
    let told = ["the next option kept", "the next word dropped"];
    p.note(&FS_1998, told[usize::from(reproduce)]);
    if reproduce { after } else { rest }
}

/// `--cp`: the points, and how many there are.
fn points(p: &mut Process, o: &mut Options, name: &[u8]) -> Result<(), Stop> {
    o.points = p.mri_read_control_points(name)?;
    o.distribution = b"cp".to_vec();
    o.points_named = true;
    if o.points.is_none() {
        let reproduce = p.mode().reproduce();
        let told = ["an error, status 1", "a volume of zeros"];
        p.note(&FS_2011, told[usize::from(reproduce)]);
        if !reproduce {
            return Err(Stop::Exit(1));
        }
    }
    let (count, real) = o
        .points
        .as_ref()
        .map_or((0, 0), |c| (c.points.len(), c.use_real_ras));
    p.put_out(format!("nctrpoints = {count}, UseRealRAS={real}\n").as_bytes());
    Ok(())
}

/// The usage, status 1.
pub(super) fn usage(p: &mut Process) -> i32 {
    let end = HELP
        .find(USAGE_ENDS)
        .map_or(HELP.len(), |k| k + USAGE_ENDS.len());
    p.put_out(&HELP.as_bytes()[..end]);
    1
}

/// The end where FreeSurfer reads through nothing (FS-1999).
pub(super) fn lacking(p: &mut Process, what: &str) -> Stop {
    let reproduce = p.mode().reproduce();
    let told = ["an error, status 1", "FreeSurfer's crash"];
    p.note(&FS_1999, told[usize::from(reproduce)]);
    if reproduce {
        return Stop::Exit(CRASHED);
    }
    p.put_err(format!("ERROR: mri_volsynth: {what}\n").as_bytes());
    Stop::Exit(1)
}
