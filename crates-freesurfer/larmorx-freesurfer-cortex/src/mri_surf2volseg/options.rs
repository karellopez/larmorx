// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_surf2volseg`'s command line (`parse_commandline`, `check_options`, `print_usage`,
//! `print_help`, `print_version`): its options in order (`--src`'s volume and `--ctab`'s table read
//! as they come), then what a run needs.

use std::io::Write;

use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_single_dash};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::romp::MAX_FS_THREADS;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::colortab::ctab_read_ascii;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::ctab::ColorTable;
use larmorx_freesurfer_mri::mri::Mri;

use crate::cmdline::{scan_d, scan_f, scan_lf};
use crate::program::Run;

/// `mri_surf2volseg.help.xml`, the text `outputHelpXml` renders.
pub const HELP_XML: &[u8] = include_bytes!("mri_surf2volseg.help.xml");

/// A hemisphere's files and numbers.
pub struct Side {
    /// `DoLH`, `DoRH`.
    pub wanted: bool,
    pub white: String,
    pub pial: String,
    pub cortex: String,
    pub annot: String,
    /// `lhbaseoffset`, `rhbaseoffset`.
    pub offset: i32,
    /// `lhwmunlabeled`, `rhwmunlabeled`.
    pub unlabeled: i32,
}

/// The call's settings.
pub struct Options {
    /// The left hemisphere, the right one.
    pub sides: [Side; 2],
    pub input: String,
    pub output: Option<String>,
    pub ribbon: String,
    /// `--src`'s volume (`outvolseg`, `SrcSpecified`).
    pub src: Option<Mri>,
    pub ctab: Option<ColorTable>,
    pub fix_presurf: bool,
    pub label_cortex: bool,
    pub label_wm: bool,
    pub rip_unknown: bool,
    pub hypo_as_wm: bool,
    /// `nHopsMax`.
    pub hops: i32,
    /// `wmparc_dist_thresh`.
    pub wm_distance: f64,
    pub hashres: f32,
    /// `--crs-test`.
    pub test: Option<[i32; 3]>,
    pub sdir: String,
    pub debug: bool,
}

/// An option's `N` values, or the end of a call that lacks them.
fn values<const N: usize>(
    r: &mut Run,
    option: &str,
    args: &[String],
    k: &mut usize,
) -> Result<[String; N], Fatal> {
    if args.len() < *k + N {
        return Err(cmd_arg_n_err(r.err, option, N as i32));
    }
    let v = std::array::from_fn(|i| args[*k + i].clone());
    *k += N;
    Ok(v)
}

/// A line on standard output, then status 1.
pub fn fail(r: &mut Run, text: &str) -> Fatal {
    let _ = writeln!(r.out, "{text}");
    Fatal::Exit(1)
}

/// `usage_exit()`, `print_help()`: the help, status 1.
pub fn help(g: &mut Globals, r: &mut Run) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(1)
}

/// `parse_commandline(argc, argv)`: every option in turn; a number that cannot be read leaves its
/// setting as it was (`sscanf`).
pub fn parse(
    g: &mut Globals,
    r: &mut Run,
    env: &mut Environment,
    args: &[String],
    sdir: String,
) -> Result<Options, Fatal> {
    let side = |offset, unlabeled| Side {
        wanted: true,
        white: String::new(),
        pial: String::new(),
        cortex: String::new(),
        annot: String::new(),
        offset,
        unlabeled,
    };
    let mut o = Options {
        sides: [side(1000, 5001), side(2000, 5002)],
        input: String::new(),
        output: None,
        ribbon: String::new(),
        src: None,
        ctab: None,
        fix_presurf: false,
        label_cortex: false,
        label_wm: false,
        rip_unknown: false,
        hypo_as_wm: false,
        hops: 5,
        wm_distance: 5.0,
        hashres: 16.0,
        test: None,
        sdir,
        debug: false,
    };
    let dir = r.dir;
    let mut k = 0;
    while k < args.len() {
        let option = args[k].as_str();
        if o.debug {
            let _ = writeln!(r.out, "{} {option}", args.len() - k);
        }
        k += 1;
        let one = |r: &mut Run, k: &mut usize| values::<1>(r, option, args, k).map(|[v]| v);
        // (the options `strcasecmp` compares)
        match option.to_ascii_lowercase().as_str() {
            "--help" | "-h" | "--usage" | "-u" => return Err(help(g, r)),
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                return Err(Fatal::Exit(1));
            }
            "--debug" => {
                o.debug = true;
                continue;
            }
            "--lh" | "--rh" => {
                let left = option.eq_ignore_ascii_case("--lh");
                (o.sides[0].wanted, o.sides[1].wanted) = (left, !left);
                continue;
            }
            "--hypo-as-wm" => {
                o.hypo_as_wm = true;
                continue;
            }
            "--no-hypo-as-wm" => {
                o.hypo_as_wm = false;
                continue;
            }
            "--rip-unknown" => {
                o.rip_unknown = true;
                continue;
            }
            "--threads" | "--nthreads" => {
                let text = one(r, &mut k)?;
                // `omp_set_num_threads(nthreads)`: 1 when it is not read (`nthreads`' own value)
                // and for 0 or less; at most 128; the answer never depends on it
                let n = scan_d(g, &text).unwrap_or(1);
                g.threads = usize::try_from(n).unwrap_or(1).clamp(1, MAX_FS_THREADS);
                continue;
            }
            _ => {}
        }
        match option {
            "--i" => o.input = one(r, &mut k)?,
            "--fix-presurf-with-ribbon" => {
                o.ribbon = one(r, &mut k)?;
                o.fix_presurf = true;
                o.rip_unknown = false;
            }
            "--label-cortex" => {
                o.label_cortex = true;
                o.rip_unknown = true;
            }
            "--label-wm" => {
                o.label_wm = true;
                o.rip_unknown = true;
                o.hypo_as_wm = true;
            }
            "--label-wm-unknown" => {
                let v = values::<2>(r, option, args, &mut k)?;
                for (side, text) in o.sides.iter_mut().zip(v) {
                    side.unlabeled = scan_d(g, &text).unwrap_or(side.unlabeled);
                }
            }
            "--lh-white" => o.sides[0].white = one(r, &mut k)?,
            "--lh-pial" => o.sides[0].pial = one(r, &mut k)?,
            "--rh-white" => o.sides[1].white = one(r, &mut k)?,
            "--rh-pial" => o.sides[1].pial = one(r, &mut k)?,
            "--lh-cortex-mask" => o.sides[0].cortex = one(r, &mut k)?,
            "--rh-cortex-mask" => o.sides[1].cortex = one(r, &mut k)?,
            "--lh-annot" | "--rh-annot" => {
                let [name, text] = values::<2>(r, option, args, &mut k)?;
                let side = &mut o.sides[usize::from(option == "--rh-annot")];
                side.annot = name;
                side.offset = scan_d(g, &text).unwrap_or(side.offset);
            }
            "--o" => o.output = Some(one(r, &mut k)?),
            "--src" => {
                let name = one(r, &mut k)?;
                let m = mri_read_volume(g, r.out, r.err, env, dir, &name)?;
                o.src = Some(m.ok_or(Fatal::Exit(1))?);
            }
            "--ctab" => {
                let name = one(r, &mut k)?;
                let ct = ctab_read_ascii(g, r.out, r.err, dir, &name);
                o.ctab = Some(ct.ok_or(Fatal::Exit(1))?);
            }
            "--sd" => {
                o.sdir = one(r, &mut k)?;
                env.set("SUBJECTS_DIR", o.sdir.clone());
            }
            "--hashres" => {
                let text = one(r, &mut k)?;
                o.hashres = scan_f(g, &text).unwrap_or(o.hashres);
            }
            "--wmparc-dmax" => {
                let text = one(r, &mut k)?;
                o.wm_distance = scan_lf(g, &text).unwrap_or(o.wm_distance);
            }
            "--nhops" => {
                let text = one(r, &mut k)?;
                o.hops = scan_d(g, &text).unwrap_or(o.hops);
            }
            "--crs-test" => {
                let v = values::<3>(r, option, args, &mut k)?;
                let old = o.test.unwrap_or_default();
                let mut at = old;
                for (c, text) in at.iter_mut().zip(&v) {
                    *c = scan_d(g, text).unwrap_or(*c);
                }
                o.test = Some(at);
                o.debug = true;
            }
            _ => {
                let _ = writeln!(r.out, "ERROR: Option {option} unknown");
                if cmd_single_dash(option) {
                    let _ = writeln!(r.out, "       Did you really mean -{option} ?");
                }
                return Err(Fatal::Exit(255));
            }
        }
    }
    Ok(o)
}

/// `check_options()`.
pub fn check(r: &mut Run, o: &Options) -> Result<(), Fatal> {
    if o.output.is_none() {
        return Err(fail(r, "ERROR: must specify an output with --o"));
    }
    if o.input.is_empty() {
        return Err(fail(
            r,
            "ERROR: must specify an input segmentation with --i",
        ));
    }
    for (side, hemi) in o.sides.iter().zip(["lh", "rh"]) {
        if side.wanted && (side.white.is_empty() || side.pial.is_empty()) {
            return Err(fail(
                r,
                &format!("ERROR: you must include {hemi} white and pial surfaces"),
            ));
        }
    }
    for (side, hemi) in o.sides.iter().zip(["lh", "rh"]) {
        if side.wanted && side.cortex.is_empty() {
            return Err(fail(
                r,
                &format!("ERROR: you must include an {hemi} cortex mask "),
            ));
        }
    }
    let one_of = "one of --fix-presurf-with-ribbon, --label-cortex, or --label-wm";
    match [o.fix_presurf, o.label_cortex, o.label_wm]
        .iter()
        .filter(|&&x| x)
        .count()
    {
        1 => {}
        0 => return Err(fail(r, &format!("ERROR: must select {one_of}"))),
        _ => return Err(fail(r, &format!("ERROR: can only do {one_of}"))),
    }
    if o.fix_presurf {
        if o.sides.iter().any(|s| !s.annot.is_empty()) {
            return Err(fail(
                r,
                "ERROR: do not include annotations when fixing presurf with ribbon",
            ));
        }
        if o.rip_unknown {
            return Err(fail(
                r,
                "ERROR: do not use --rip-unknown when fixing presurf with ribbon",
            ));
        }
    } else if o.sides.iter().any(|s| s.wanted && s.annot.is_empty()) {
        return Err(fail(
            r,
            "ERROR: you must include annotations when labeling cortex or WM",
        ));
    }
    Ok(())
}
