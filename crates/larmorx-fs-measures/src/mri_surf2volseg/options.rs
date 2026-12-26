// SPDX-License-Identifier: Apache-2.0
//! `mri_surf2volseg`'s command line (`specs/mri_surf2volseg.md` §1).

use larmorx_core::cscan::{sscanf_f32, sscanf_i32};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::{ColorTable, Mri};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::formats::AnyFormat;

use super::HELP;

/// What the voxels get.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Task {
    Ribbon,
    Cortex,
    White,
}

/// One hemisphere's files.
#[derive(Clone, Debug, Default)]
pub(super) struct Files {
    pub white: Option<Vec<u8>>,
    pub pial: Option<Vec<u8>>,
    pub mask: Option<Vec<u8>>,
    pub annotation: Option<Vec<u8>>,
    pub offset: i32,
}

#[derive(Debug)]
pub(super) struct Options {
    pub segmentation: Option<Vec<u8>>,
    pub out: Option<Vec<u8>>,
    pub ribbon: Option<Vec<u8>>,
    pub cortex: bool,
    pub white: bool,
    pub sides: [Files; 2],
    pub use_side: [bool; 2],
    pub hypo_as_white: bool,
    /// `--no-hypo-as-wm` was given.
    pub hypo_left: bool,
    pub rip: bool,
    pub unknown: [i32; 2],
    pub farthest: f32,
    pub hops: i32,
    pub resolution: f32,
    pub onto: Option<Mri>,
    pub table: Option<ColorTable>,
    pub threads: Option<i32>,
    pub debug: bool,
    pub voxel: Option<[i32; 3]>,
}

impl Options {
    pub fn task(&self) -> Task {
        if self.ribbon.is_some() {
            Task::Ribbon
        } else if self.cortex {
            Task::Cortex
        } else {
            Task::White
        }
    }
}

pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        segmentation: None,
        out: None,
        ribbon: None,
        cortex: false,
        white: false,
        sides: [1000, 2000].map(|offset| Files {
            offset,
            ..Files::default()
        }),
        use_side: [true; 2],
        hypo_as_white: false,
        hypo_left: false,
        rip: false,
        unknown: [5001, 5002],
        farthest: 5.0,
        hops: 5,
        resolution: 16.0,
        onto: None,
        table: None,
        threads: None,
        debug: false,
        voxel: None,
    };
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        rest = after;
        let lower = arg.to_ascii_lowercase();
        let either = matches!(
            &lower[..],
            b"--lh"
                | b"--rh"
                | b"--hypo-as-wm"
                | b"--no-hypo-as-wm"
                | b"--rip-unknown"
                | b"--threads"
                | b"--nthreads"
                | b"--debug"
                | b"--help"
                | b"-h"
                | b"--usage"
                | b"-u"
                | b"--version"
        );
        let name = if either { &lower[..] } else { &arg[..] };
        let mut take = |p: &mut Process, n: usize| -> Result<Vec<Vec<u8>>, Stop> {
            if rest.len() < n {
                let s = if n == 1 { "argument" } else { "arguments" };
                let t = format!(" flag needs {n} {s}\n");
                p.put_err(&[b"ERROR: ", &arg[..], t.as_bytes()].concat());
                return Err(Stop::Exit(255));
            }
            let (v, more) = rest.split_at(n);
            rest = more;
            Ok(v.to_vec())
        };
        let whole = |word: &[u8], v: &mut i32| *v = sscanf_i32(word).unwrap_or(*v);
        let side = usize::from(name.starts_with(b"--rh"));
        match name {
            b"--help" | b"-h" | b"--usage" | b"-u" => {
                p.put_out(HELP);
                return Err(Stop::Exit(1));
            }
            b"--version" => {
                p.put_out(b"8.2.0\n");
                return Err(Stop::Exit(1));
            }
            b"--debug" => o.debug = true,
            b"--lh" => o.use_side = [true, false],
            b"--rh" => o.use_side = [false, true],
            b"--hypo-as-wm" => (o.hypo_as_white, o.hypo_left) = (true, false),
            b"--no-hypo-as-wm" => (o.hypo_as_white, o.hypo_left) = (false, true),
            b"--rip-unknown" => o.rip = true,
            b"--label-cortex" => (o.cortex, o.rip) = (true, true),
            b"--label-wm" => {
                (o.white, o.rip, o.hypo_as_white, o.hypo_left) = (true, true, true, false)
            }
            b"--fix-presurf-with-ribbon" => {
                o.ribbon = Some(take(p, 1)?.remove(0));
                o.rip = false;
            }
            b"--i" => o.segmentation = Some(take(p, 1)?.remove(0)),
            b"--o" => o.out = Some(take(p, 1)?.remove(0)),
            b"--lh-white" | b"--rh-white" => o.sides[side].white = Some(take(p, 1)?.remove(0)),
            b"--lh-pial" | b"--rh-pial" => o.sides[side].pial = Some(take(p, 1)?.remove(0)),
            b"--lh-cortex-mask" | b"--rh-cortex-mask" => {
                o.sides[side].mask = Some(take(p, 1)?.remove(0));
            }
            b"--lh-annot" | b"--rh-annot" => {
                let mut v = take(p, 2)?;
                whole(&v[1], &mut o.sides[side].offset);
                o.sides[side].annotation = Some(v.remove(0));
            }
            b"--label-wm-unknown" => {
                let v = take(p, 2)?;
                whole(&v[0], &mut o.unknown[0]);
                whole(&v[1], &mut o.unknown[1]);
            }
            b"--wmparc-dmax" => o.farthest = sscanf_f32(&take(p, 1)?[0]).unwrap_or(o.farthest),
            b"--nhops" => whole(&take(p, 1)?[0], &mut o.hops),
            b"--hashres" => o.resolution = sscanf_f32(&take(p, 1)?[0]).unwrap_or(o.resolution),
            b"--src" => {
                let v = take(p, 1)?;
                let Some(m) = p.read_volume(&v[0], ftype::UNKNOWN, true)? else {
                    return Err(Stop::Exit(1));
                };
                o.onto = Some(m);
            }
            b"--ctab" => {
                let v = take(p, 1)?;
                o.table = Some(p.ctab_read_ascii(&v[0]).ok_or(Stop::Exit(1))?);
            }
            b"--sd" => {
                let v = take(p, 1)?;
                p.fsenv_set_subjects_dir(&v[0]);
            }
            b"--threads" | b"--nthreads" => {
                let mut n = 1;
                whole(&take(p, 1)?[0], &mut n);
                o.threads = Some(n);
            }
            b"--crs-test" => {
                let v = take(p, 3)?;
                let mut at = [0; 3];
                for (at, v) in at.iter_mut().zip(&v) {
                    whole(v, at);
                }
                o.voxel = Some(at);
                o.debug = true;
            }
            _ => {
                p.put_out(&[b"ERROR: Option ", &arg[..], b" unknown\n"].concat());
                if arg.len() > 1 && arg[0] == b'-' && arg[1] != b'-' {
                    p.put_out(&[b"       Did you really mean -", &arg[..], b" ?\n"].concat());
                }
                return Err(Stop::Exit(255));
            }
        }
    }
    check(p, &o)?;
    Ok(o)
}

/// What is asked for goes together, and nothing is lacking.
fn check(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let tasks = usize::from(o.ribbon.is_some()) + usize::from(o.cortex) + usize::from(o.white);
    let lacks = |k: usize, what: fn(&Files) -> bool| o.use_side[k] && what(&o.sides[k]);
    let surfaces = |f: &Files| f.white.is_none() || f.pial.is_none();
    let none = |f: &Files| f.annotation.is_none();
    let any = o.sides.iter().any(|f| f.annotation.is_some());
    let wrong = if o.out.is_none() {
        "must specify an output with --o"
    } else if o.segmentation.is_none() {
        "must specify an input segmentation with --i"
    } else if lacks(0, surfaces) {
        "you must include lh white and pial surfaces"
    } else if lacks(1, surfaces) {
        "you must include rh white and pial surfaces"
    } else if lacks(0, |f| f.mask.is_none()) {
        "you must include an lh cortex mask "
    } else if lacks(1, |f| f.mask.is_none()) {
        "you must include an rh cortex mask "
    } else if tasks == 0 {
        "must select one of --fix-presurf-with-ribbon, --label-cortex, or --label-wm"
    } else if tasks > 1 {
        "can only do one of --fix-presurf-with-ribbon, --label-cortex, or --label-wm"
    } else if o.ribbon.is_some() && any {
        "do not include annotations when fixing presurf with ribbon"
    } else if o.ribbon.is_some() && o.rip {
        "do not use --rip-unknown when fixing presurf with ribbon"
    } else if o.ribbon.is_none() && (lacks(0, none) || lacks(1, none)) {
        "you must include annotations when labeling cortex or WM"
    } else {
        return Ok(());
    };
    p.put_out(format!("ERROR: {wrong}\n").as_bytes());
    Err(Stop::Exit(1))
}
