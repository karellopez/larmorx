// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mri_cor2label.md` §1).

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1955, FS_1956, FS_1957, FS_2515};
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};

use super::HELP;
use crate::CRASHED;

/// The surface a volume's values belong to.
pub(super) enum Named {
    /// A subject, a hemisphere, a surface.
    Subject(Vec<u8>, Vec<u8>, Vec<u8>),
    /// A file, and the subject the label names (none but where FreeSurfer keeps one, FS-1956).
    File(Vec<u8>, Vec<u8>),
}

/// `--opt`: the sum looked for, the step, the map that is summed up.
pub(super) struct Best {
    pub target: f64,
    pub step: f64,
    pub map: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Options {
    pub input: Option<Vec<u8>>,
    pub id: Option<i32>,
    pub threshold: Option<f64>,
    pub statistic: bool,
    pub label: Option<Vec<u8>>,
    pub volume: Option<Vec<u8>>,
    pub mask: Option<(Vec<u8>, i32)>,
    pub surface: Option<Named>,
    pub best: Option<Best>,
    pub clean: bool,
    pub dilations: i32,
    pub erosions: i32,
    pub ring: i32,
    pub verbose: bool,
}

/// The options that take values, and how many.
fn takes(name: &[u8]) -> usize {
    match name {
        b"--i" | b"--c" | b"--id" | b"--thresh" | b"--l" | b"--v" | b"--sd" | b"--surf-path"
        | b"--dilate" | b"--erode" | b"--ring" => 1,
        b"--m" => 2,
        b"--opt" => 3,
        _ => 0,
    }
}

pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    // (FreeSurfer's `--surf-path` moves on by as many words as the option before it: FS-1955)
    let mut before = None;
    let mut rest = args;
    while let Some((option, after)) = rest.split_first() {
        let mut used = takes(option);
        if option == b"--surf" {
            // (the surface's own name is taken when it is no option)
            let given = after.len().min(3);
            used = match given {
                3 if after[2].starts_with(b"--") => 2,
                n => n,
            };
            if given == 0 || (given == 1 && p.mode().fix()) {
                if given == 1 {
                    p.note(&FS_1956, "the message of a missing value");
                }
                return Err(missing(p, option, 3));
            }
            if given == 1 {
                p.note(&FS_1956, "a surface without a name");
            }
        } else if option == b"--surf-path" && after.is_empty() {
            if p.mode().reproduce() {
                p.note(&FS_1956, "FreeSurfer's crash");
                return Err(Stop::Exit(CRASHED));
            }
            p.note(&FS_1956, "the message of a missing value");
            return Err(missing(p, option, 1));
        } else if after.len() < used {
            return Err(missing(p, option, used));
        }
        let given = &after[..used];
        rest = &after[used..];
        let text = |k: usize| given[k].clone();
        match &option[..] {
            b"--i" | b"--c" => o.input = Some(text(0)),
            b"--id" => o.id = sscanf_i32(&given[0]).or(o.id),
            b"--thresh" => {
                o.threshold = sscanf_f64(&given[0]).or(o.threshold.or(Some(0.0)));
                o.id = Some(1);
            }
            b"--stat" => o.statistic = true,
            b"--l" => o.label = Some(text(0)),
            b"--v" => o.volume = Some(text(0)),
            b"--m" => {
                let value = sscanf_i32(&given[1]).unwrap_or(1);
                p.put_out(&[&given[0][..], format!(" {value}\n").as_bytes()].concat());
                o.mask = Some((text(0), value));
            }
            b"--surf" => {
                let name = given.get(2).map_or(&b"white"[..], Vec::as_slice);
                o.surface = Some(match (given.get(1), o.surface.take()) {
                    (Some(hemi), _) => Named::Subject(text(0), hemi.clone(), name.to_vec()),
                    (None, Some(Named::File(file, _))) => Named::File(file, text(0)),
                    (None, _) => Named::File(Vec::new(), text(0)),
                });
            }
            b"--surf-path" => {
                if p.mode().reproduce() {
                    // (the name is copied here, one with a subject when it is put together)
                    super::fits(p, &given[0])?;
                }
                o.surface = Some(match o.surface.take() {
                    Some(Named::Subject(_, hemi, name)) => {
                        let reproduce = p.mode().reproduce();
                        let told = ["the file", "a name without the subject"];
                        p.note(&FS_2515, told[usize::from(reproduce)]);
                        if reproduce {
                            Named::Subject(Vec::new(), hemi, name)
                        } else {
                            Named::File(text(0), Vec::new())
                        }
                    }
                    _ => Named::File(text(0), Vec::new()),
                });
                if before != Some(1) {
                    rest = moved(p, before, after)?;
                }
                used = before.unwrap_or(1);
            }
            b"--sd" => p.env.set(b"SUBJECTS_DIR", &given[0]),
            b"--opt" => {
                let number = |k: usize| sscanf_f64(&given[k]).unwrap_or(0.0);
                o.best = Some(Best {
                    target: number(0),
                    step: number(1),
                    map: text(2),
                });
                o.id = Some(1);
            }
            b"--remove-holes-islands" => o.clean = true,
            b"--dilate" => o.dilations = sscanf_i32(&given[0]).unwrap_or(o.dilations),
            b"--erode" => o.erosions = sscanf_i32(&given[0]).unwrap_or(o.erosions),
            b"--ring" => o.ring = sscanf_i32(&given[0]).unwrap_or(o.ring),
            b"--verbose" => o.verbose = true,
            // (used by nothing)
            b"--synthlabel" => {}
            other if other.eq_ignore_ascii_case(b"--help") => {
                p.put_out(HELP.as_bytes());
                return Err(Stop::Exit(1));
            }
            other if other.eq_ignore_ascii_case(b"--version") => {
                p.put_err(format!("{VERSION}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            _ => {
                p.put_err(&[b"ERROR: Option ", &option[..], b" unknown\n"].concat());
                return Err(Stop::Exit(255));
            }
        }
        before = Some(used);
    }
    check(p, &o)?;
    Ok(o)
}

/// The end at an option that lacks values.
fn missing(p: &mut Process, option: &[u8], count: usize) -> Stop {
    let plural = if count == 1 { "" } else { "s" };
    let needs = format!(" flag needs {count} argument{plural}\n");
    p.put_err(&[b"ERROR: ", option, needs.as_bytes()].concat());
    Stop::Exit(255)
}

/// Where the command line goes on after `--surf-path` and its surface (FS-1955). `before`: how many values the option before it took.
fn moved<'a>(
    p: &mut Process,
    before: Option<usize>,
    after: &'a [Vec<u8>],
) -> Result<&'a [Vec<u8>], Stop> {
    if p.mode().fix() {
        p.note(&FS_1955, "one value taken");
        return Ok(&after[1..]);
    }
    let Some(count) = before else {
        // (FreeSurfer reads the option for ever)
        p.note(&FS_1955, "the end, where FreeSurfer never ends");
        return Err(Stop::Exit(1));
    };
    p.note(&FS_1955, format!("{count} words passed over"));
    Ok(after.get(count..).unwrap_or_default())
}

/// The checks, in FreeSurfer's order.
fn check(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let id = o.id.filter(|&id| id != -1);
    let reported = [
        (o.input.is_none(), "must supply an input"),
        (
            o.label.is_none() && o.volume.is_none(),
            "must supply a label or volume file",
        ),
        (
            id.is_none() && !o.statistic,
            "must supply a label id or --stat or --thresh",
        ),
        (
            id.is_some() && o.statistic,
            "cannot supply both label id and --stat",
        ),
    ];
    if let Some((_, what)) = reported.iter().find(|(wrong, _)| *wrong) {
        p.put_err(format!("ERROR: {what}\n").as_bytes());
        return Err(Stop::Exit(1));
    }
    if o.surface.is_some() {
        return Ok(());
    }
    let needing = [
        (o.dilations != 0, "--dilate", true),
        (o.erosions != 0, "--erode", true),
        (o.clean, "--remove-holes-islands", true),
        (o.ring != 0, "--ring", false),
        (o.mask.is_some(), "--m", false),
    ];
    let Some((_, option, theirs)) = needing.iter().find(|(asked, ..)| *asked) else {
        return Ok(());
    };
    if !theirs {
        let reproduce = p.mode().reproduce();
        let told = ["an error", "the option left out"];
        p.note(&FS_1957, told[usize::from(reproduce)]);
        if reproduce {
            return Ok(());
        }
    }
    p.put_out(format!("ERROR: {option} requires a surface\n").as_bytes());
    Err(Stop::Exit(1))
}
