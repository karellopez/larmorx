// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_volmask.md` §1).

use larmorx_core::defects::{FS_1902, FS_1903, FS_1904};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::{Process, Stop};

use super::{HELP, PROGRAM};

/// What the masks hold outside, and for the left and the right hemisphere inside the white surface and in the ribbon.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Labels {
    pub background: u8,
    pub white: [u8; 2],
    pub ribbon: [u8; 2],
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub white: Vec<u8>,
    pub pial: Vec<u8>,
    pub aseg: Vec<u8>,
    pub root: Vec<u8>,
    pub labels: Labels,
    pub limit: f64,
    pub save_distance: bool,
    pub save_ribbon: bool,
    pub edit: bool,
    /// `--lh-only`, `--rh-only`.
    pub only: [bool; 2],
    pub parallel: bool,
    pub folder: Vec<u8>,
    pub verbose: bool,
}

/// A label as FreeSurfer keeps it, and the word it cannot be.
fn label(word: &[u8], bad: &mut Option<Vec<u8>>, option: &[u8]) -> u8 {
    let v = atoi(word);
    let digits = word.trim_ascii_start();
    let digits = match digits {
        [b'+' | b'-', more @ ..] => more,
        _ => digits,
    };
    let whole = !digits.is_empty() && digits.iter().all(u8::is_ascii_digit);
    if !(whole && (0..=255).contains(&v)) && bad.is_none() {
        *bad = Some([option, b" ", word].concat());
    }
    v as u8
}

/// The options and the subject.
pub(crate) fn parse(
    p: &mut Process,
    folder: Vec<u8>,
    args: &[Vec<u8>],
) -> Result<(Options, Option<Vec<u8>>), Stop> {
    let mut o = Options {
        white: b"white".to_vec(),
        pial: b"pial".to_vec(),
        aseg: b"aseg".to_vec(),
        root: b"ribbon".to_vec(),
        labels: Labels {
            background: 0,
            white: [20, 120],
            ribbon: [10, 110],
        },
        limit: 3.0,
        save_distance: false,
        save_ribbon: false,
        edit: false,
        only: [false; 2],
        parallel: false,
        folder,
        verbose: false,
    };
    let mut rest = args;
    let mut help = false;
    let mut bad_label = None;
    let mut bad_limit = None;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"--") else {
            break;
        };
        rest = after;
        let number = name.starts_with(b"label_") || name == b"cap_distance";
        let value = |p: &mut Process| -> Result<Vec<u8>, Stop> {
            if let Some(v) = after.first() {
                return Ok(v.clone());
            }
            if p.mode().reproduce() {
                p.note(&FS_1904, "FreeSurfer's end");
                if number {
                    return Err(Stop::Exit(139));
                }
                p.put_err(b" Exception caught while parsing the command-line\nbasic_string::_M_construct null not valid\n");
                return Err(Stop::Exit(1));
            }
            p.note(&FS_1904, "an error");
            p.put_err(&[PROGRAM, b": option ", &arg[..], b" needs a value\n"].concat());
            Err(Stop::Exit(1))
        };
        let mut taken = true;
        match name {
            b"surf_white" => o.white = value(p)?,
            b"surf_pial" => o.pial = value(p)?,
            b"aseg_name" => o.aseg = value(p)?,
            b"out_root" => o.root = value(p)?,
            b"sd" => o.folder = value(p)?,
            b"label_background" => o.labels.background = label(&value(p)?, &mut bad_label, arg),
            b"label_left_white" => o.labels.white[0] = label(&value(p)?, &mut bad_label, arg),
            b"label_right_white" => o.labels.white[1] = label(&value(p)?, &mut bad_label, arg),
            b"label_left_ribbon" => o.labels.ribbon[0] = label(&value(p)?, &mut bad_label, arg),
            b"label_right_ribbon" => o.labels.ribbon[1] = label(&value(p)?, &mut bad_label, arg),
            b"cap_distance" => {
                let v = value(p)?;
                o.limit = atof(&v);
                bad_limit = (o.limit <= 0.0 || o.limit.is_nan()).then_some(v);
            }
            _ => {
                taken = false;
                match name {
                    b"save_distance" => o.save_distance = true,
                    b"save_ribbon" => o.save_ribbon = true,
                    b"edit_aseg" => o.edit = true,
                    b"lh-only" => o.only[0] = true,
                    b"rh-only" => o.only[1] = true,
                    b"parallel" => o.parallel = true,
                    b"verbose" => o.verbose = true,
                    b"help" | b"usage" => {
                        help = true;
                        p.put_out(HELP);
                    }
                    _ => {
                        p.put_out(&[b" !!! unknown option ", name, b" \n\n"].concat());
                        p.put_out(b" currently available command-line arguments are \n");
                        p.put_out(HELP);
                        p.put_out(b" \n ---- \n this application will now exit\n");
                        return Err(Stop::Exit(1));
                    }
                }
            }
        }
        if taken {
            rest = &rest[1..];
        }
    }
    if help {
        return Err(Stop::Exit(0));
    }
    if let Some(word) = bad_label {
        if p.mode().reproduce() {
            p.note(&FS_1902, "FreeSurfer's label");
        } else {
            p.note(&FS_1902, "an error");
            p.put_err(
                &[
                    PROGRAM,
                    b": ",
                    &word[..],
                    b": a label is a whole number from 0 to 255\n",
                ]
                .concat(),
            );
            return Err(Stop::Exit(1));
        }
    }
    if let Some(word) = bad_limit {
        if p.mode().reproduce() {
            p.note(&FS_1903, "FreeSurfer's mask");
        } else {
            p.note(&FS_1903, "an error");
            p.put_err(
                &[
                    PROGRAM,
                    b": --cap_distance ",
                    &word[..],
                    b": the largest distance is a number above 0\n",
                ]
                .concat(),
            );
            return Err(Stop::Exit(1));
        }
    }
    Ok((o, rest.first().cloned()))
}
