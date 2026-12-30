// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `bbregister`'s command line (`scripts/bbregister` 498-1205, `parse_args` and `check_params`): the options
//! in the order they are given, each one's checks at once; the settings' checks after them.

use larmorx_core::defects::{FS_2054, FS_2055};
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_volumes::csh;
use larmorx_freesurfer_volumes::script::{Flow, Sh};
use larmorx_freesurfer_volumes::seg2cc::main::debug_line;

use super::main::{NAME, reg2subject, stem2fname, usage, words};

/// The ways to the first registration (`InitFSL` ... `InitHeader`: more than one may be on).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Init {
    pub fsl: bool,
    pub spm: bool,
    pub coreg: bool,
    pub rr: bool,
    pub header: bool,
}

/// The script's settings (its variables; an empty list is `None`).
#[derive(Clone, Debug)]
pub struct Options {
    pub subject: Option<String>,
    pub mov: Option<String>,
    pub intvol: Option<String>,
    pub frame: Option<String>,
    pub mid_frame: bool,
    pub outreg: Option<String>,
    pub outfsl: Option<String>,
    pub outlta: Option<String>,
    pub init: Init,
    pub spm_nii: bool,
    pub init_reg: Option<String>,
    pub init_reg_out: Option<String>,
    pub vsm: Option<String>,
    pub vsm_reg: Option<String>,
    pub pedir: String,
    pub vsm_mul: Option<String>,
    pub brute1max: String,
    pub brute1delta: String,
    pub brute2: bool,
    pub subsamp1: String,
    pub abs: bool,
    pub save_cur_reg: bool,
    pub featdir: Option<String>,
    pub initcost: Option<String>,
    pub cost_fail: Option<String>,
    pub fwhm: Option<String>,
    pub coreg_ref_mask: bool,
    pub lh_only: bool,
    pub rh_only: bool,
    pub slope1: String,
    pub slope2: String,
    pub offset2: String,
    /// `-1` (`--T1`), `+1` (`--T2`).
    pub contrast: Option<i32>,
    pub tolf: String,
    pub tol1d: String,
    pub nmax: String,
    pub dof: u32,
    pub coreg_dof: String,
    pub fsl_dof: String,
    pub fsl_swap_trans: bool,
    pub fsl_bet_mov: bool,
    pub pass1: bool,
    pub init_surf_cost_only: bool,
    pub wm_abs: String,
    pub gm_frac: Option<String>,
    pub gm_abs: Option<String>,
    pub include_zeros: bool,
    pub nsub: String,
    pub interp: &'static str,
    pub epi_mask: bool,
    pub cortex_label: bool,
    pub rms: Option<String>,
    pub rms0: Option<String>,
    pub template_out: Option<String>,
    pub outvol: Option<String>,
    pub fsvol: String,
    pub initsurfcost: Option<String>,
    pub surfcost: Option<String>,
    pub surfcon: Option<String>,
    pub surf: String,
    pub label: Option<String>,
    pub masks: Option<(String, String)>,
    pub targetvol: Option<String>,
    pub rand_init: Option<String>,
    pub tmpdir: Option<String>,
    pub cleanup: bool,
    pub nolog: bool,
    pub init_best: bool,
    pub init_best_list: Vec<String>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            subject: None,
            mov: None,
            intvol: None,
            frame: None,
            mid_frame: false,
            outreg: None,
            outfsl: None,
            outlta: None,
            init: Init {
                coreg: true,
                ..Init::default()
            },
            spm_nii: false,
            init_reg: None,
            init_reg_out: None,
            vsm: None,
            vsm_reg: None,
            pedir: "2".into(),
            vsm_mul: None,
            brute1max: "4".into(),
            brute1delta: "4".into(),
            brute2: true,
            subsamp1: "100".into(),
            abs: false,
            save_cur_reg: true,
            featdir: None,
            initcost: None,
            cost_fail: None,
            fwhm: None,
            coreg_ref_mask: true,
            lh_only: false,
            rh_only: false,
            slope1: "0.5".into(),
            slope2: "0.5".into(),
            offset2: "0".into(),
            contrast: None,
            tolf: "1e-8".into(),
            tol1d: "1e-3".into(),
            nmax: "36".into(),
            dof: 6,
            coreg_dof: "6".into(),
            fsl_dof: "6".into(),
            fsl_swap_trans: false,
            fsl_bet_mov: false,
            pass1: true,
            init_surf_cost_only: false,
            wm_abs: "2".into(),
            gm_frac: Some("0.5".into()),
            gm_abs: None,
            include_zeros: false,
            nsub: "1".into(),
            interp: "trilinear",
            epi_mask: false,
            cortex_label: true,
            rms: None,
            rms0: None,
            template_out: None,
            outvol: None,
            fsvol: "brainmask".into(),
            initsurfcost: None,
            surfcost: None,
            surfcon: None,
            surf: "white".into(),
            label: None,
            masks: None,
            targetvol: None,
            rand_init: None,
            tmpdir: None,
            cleanup: true,
            nolog: false,
            init_best: false,
            init_best_list: Vec::new(),
        }
    }
}

/// `if($#argv < 1) goto arg1err; set <name> = $argv[1]; shift;`
fn value(sh: &mut Sh, args: &[String], at: &mut usize, flag: &str) -> Flow<String> {
    if let Some(v) = args.get(*at) {
        *at += 1;
        return Ok(v.clone());
    }
    sh.say(&format!("ERROR: flag {flag} requires one argument"));
    Err(1)
}

/// `if(! -e <name>)`: `ERROR: cannot find <name>` and status 1.
fn found(sh: &mut Sh, name: &str) -> Flow {
    if sh.exists(name) {
        return Ok(());
    }
    sh.say(&format!("ERROR: cannot find {name}"));
    Err(1)
}

/// `parse_args`.
#[allow(clippy::too_many_lines)]
pub fn parse(sh: &mut Sh, args: &[String]) -> Flow<Options> {
    let mut o = Options::default();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        let mut one = |sh: &mut Sh| value(sh, args, &mut i, &flag);
        match flag.as_str() {
            "-h" | "-u" | "-usage" | "--usage" | "-help" | "--help" => {
                return Err(usage(sh, true));
            }
            "--subject" | "--s" => o.subject = Some(one(sh)?),
            "--feat" => {
                let d = one(sh)?;
                found(sh, &d)?;
                let (status, name) = stem2fname(sh, &format!("{d}/example_func"));
                if status != 0 {
                    sh.say(&name);
                    return Err(1);
                }
                o.mov = Some(name);
                if sh.mkdir_p(&format!("{d}/reg/freesurfer")) != 0 {
                    return Err(1);
                }
                o.outreg = Some(format!("{d}/reg/freesurfer/anat2exf.register.dat"));
                (o.init.fsl, o.init.spm, o.init.header) = (true, false, false);
                o.init_reg = None;
                o.contrast = Some(1);
                o.featdir = Some(d);
            }
            "--s-from-reg" => {
                let f = one(sh)?;
                found(sh, &f)?;
                o.subject = reg2subject(sh, &f);
            }
            "--mov" => {
                let v = one(sh)?;
                found(sh, &v)?;
                o.mov = Some(v);
            }
            "--fwhm" => o.fwhm = Some(one(sh)?),
            "--int" => {
                let v = one(sh)?;
                found(sh, &v)?;
                o.intvol = Some(v);
            }
            "--vsm" => {
                let v = one(sh)?;
                found(sh, &v)?;
                o.vsm = Some(v);
                o.epi_mask = true;
            }
            "--vsm-reg" => {
                let v = one(sh)?;
                found(sh, &v)?;
                o.vsm_reg = Some(v);
            }
            "--vsm-pedir" => {
                let v = one(sh)?;
                let known =
                    ["1", "2", "3", "+1", "+2", "+3", "-1", "-2", "-3"].contains(&v.as_str());
                if !known {
                    sh.say(&format!("ERROR: pedir = {v}, must be +/-1, +/-2, or +/-3"));
                    return Err(1);
                }
                o.pedir = v;
            }
            "--vsm-mul" => o.vsm_mul = Some(one(sh)?),
            "--reg" => o.outreg = Some(one(sh)?),
            "--fslmat" => o.outfsl = Some(one(sh)?),
            "--lta" => o.outlta = Some(one(sh)?),
            "--fsl-swap-trans" => o.fsl_swap_trans = true,
            "--init-coreg" | "--init-rr" | "--init-fsl" | "--init-spm" => {
                o.init = Init {
                    coreg: flag == "--init-coreg",
                    rr: flag == "--init-rr",
                    fsl: flag == "--init-fsl",
                    spm: flag == "--init-spm",
                    header: false,
                };
                o.init_reg = None;
            }
            "--spm-nii" => o.spm_nii = true,
            "--regheader" | "--reg-header" | "--init-header" => {
                // (`InitRR` stays as it was)
                o.init = Init {
                    rr: o.init.rr,
                    header: true,
                    ..Init::default()
                };
                o.init_reg = None;
            }
            "--init-reg" => {
                let f = one(sh)?;
                found(sh, &f)?;
                o.subject = reg2subject(sh, &f);
                o.init = Init {
                    rr: o.init.rr,
                    ..Init::default()
                };
                o.init_reg = Some(f);
            }
            "--no-coreg-ref-mask" => o.coreg_ref_mask = false,
            "--coreg-ref-mask" => o.coreg_ref_mask = true,
            "--init-reg-out" => o.init_reg_out = Some(one(sh)?),
            "--slope1" => o.slope1 = one(sh)?,
            "--slope2" => o.slope2 = one(sh)?,
            "--offset2" => o.offset2 = one(sh)?,
            "--initcost" => o.initcost = Some(one(sh)?),
            "--abs" => {
                o.contrast = Some(1);
                o.abs = true;
            }
            "--bold" | "--dti" | "--T2" | "--t2" => o.contrast = Some(1),
            "--T1" | "--t1" => o.contrast = Some(-1),
            "--fsvol" => o.fsvol = one(sh)?,
            "--template-out" => o.template_out = Some(one(sh)?),
            "--frame" => o.frame = Some(one(sh)?),
            "--mid-frame" => o.mid_frame = true,
            "--target-volume" => {
                // (no check of its own)
                if args.get(i).is_none() {
                    return sh.stop("argv: Subscript out of range.");
                }
                o.targetvol = Some(value(sh, args, &mut i, &flag)?);
            }
            "--lh-only" => (o.lh_only, o.rh_only) = (true, false),
            "--rh-only" => (o.lh_only, o.rh_only) = (false, true),
            "--o" => o.outvol = Some(one(sh)?),
            "--cost-fail" => o.cost_fail = Some(one(sh)?),
            "--brute1max" => o.brute1max = one(sh)?,
            "--brute1delta" => o.brute1delta = one(sh)?,
            "--no-brute2" => o.brute2 = false,
            "--subsamp1" => o.subsamp1 = one(sh)?,
            "--surf" => o.surf = one(sh)?,
            "--init-surf-cost" => o.initsurfcost = Some(one(sh)?),
            "--init-surf-cost-only" => (o.init_surf_cost_only, o.nolog) = (true, true),
            "--surf-cost" => o.surfcost = Some(one(sh)?),
            "--surf-con" => o.surfcon = Some(one(sh)?),
            "--include-zero-voxels" => o.include_zeros = true,
            "--no-include-zero-voxels" => {
                sh.notice(
                    &FS_2054,
                    format!("{NAME}: --no-include-zero-voxels: FreeSurfer includes them"),
                );
                o.include_zeros = sh.reproduce();
            }
            "--tol" | "--tolf" => o.tolf = one(sh)?,
            "--tol1d" => o.tol1d = one(sh)?,
            "--nmax" => o.nmax = one(sh)?,
            "--gm-proj-frac" => (o.gm_frac, o.gm_abs) = (Some(one(sh)?), None),
            "--gm-proj-abs" => (o.gm_abs, o.gm_frac) = (Some(one(sh)?), None),
            "--wm-proj-abs" => o.wm_abs = one(sh)?,
            "--proj-abs" => {
                let v = one(sh)?;
                o.wm_abs.clone_from(&v);
                (o.gm_abs, o.gm_frac) = (Some(v), None);
            }
            "--nsub" | "--subsamp" => o.nsub = one(sh)?,
            "--6" | "--9" | "--12" => {
                o.dof = flag[2..].parse().unwrap_or(6);
                o.coreg_dof = flag[2..].to_owned();
            }
            "--coreg-dof" => o.coreg_dof = one(sh)?,
            "--no-pass1" => o.pass1 = false,
            "--fsl-dof" => o.fsl_dof = one(sh)?,
            "--fsl-bet-mov" => o.fsl_bet_mov = true,
            "--no-fsl-bet-mov" => o.fsl_bet_mov = false,
            "--rms" => o.rms = Some(one(sh)?),
            "--rms0" => o.rms0 = Some(one(sh)?),
            "--rand-init" => o.rand_init = Some(one(sh)?),
            "--sd" => {
                let d = one(sh)?;
                sh.env.set("SUBJECTS_DIR", d);
            }
            "--nearest" => o.interp = "nearest",
            "--trilin" | "--trilinear" => o.interp = "trilinear",
            "--label" => {
                let v = one(sh)?;
                found(sh, &v)?;
                o.label = Some(v);
            }
            "--mask" => {
                if args.len() < i + 2 {
                    sh.say(&format!("ERROR: flag {flag} requires two arguments"));
                    return Err(1);
                }
                let (l, r) = (args[i].clone(), args[i + 1].clone());
                i += 2;
                found(sh, &l)?;
                found(sh, &r)?;
                o.masks = Some((l, r));
            }
            "--epi-mask" => o.epi_mask = true,
            "--no-epi-mask" => o.epi_mask = false,
            "--no-cortex-label" => o.cortex_label = false,
            "--no-save-cur-reg" => o.save_cur_reg = false,
            "--init-best" => {
                o.init_best = true;
                o.init = Init::default();
                o.init_reg = None;
            }
            "--no-init-best" => o.init_best = false,
            "--init-best-fsl" | "--init-best-spm" | "--init-best-header" | "--init-best-rr"
            | "--init-best-coreg" => o.init_best_list.push(flag[12..].to_owned()),
            "--threads" | "--nthreads" => {
                let n = one(sh)?;
                sh.env.set("OMP_NUM_THREADS", &n);
                sh.env.set("FS_OMP_NUM_THREADS", &n);
            }
            "--tmp" | "--tmpdir" => {
                o.tmpdir = Some(one(sh)?);
                o.cleanup = false;
            }
            "--nocleanup" | "--no-cleanup" => o.cleanup = false,
            "--cleanup" | "--clean-up" => o.cleanup = true,
            "--debug" => debug_line(sh),
            "--nolog" => o.nolog = true,
            _ => {
                sh.echo(&words(&format!("ERROR: Flag {flag} unrecognized.")));
                sh.echo(args);
                return Err(1);
            }
        }
    }
    Ok(o)
}

/// `check_params`.
pub fn check(sh: &mut Sh, o: &mut Options) -> Flow {
    let error = |sh: &mut Sh, lines: &[&str]| {
        for l in lines {
            sh.say(l);
        }
        Err(1)
    };
    let Some(subject) = o.subject.clone() else {
        return error(sh, &["ERROR: must spec a subject id"]);
    };
    let sd = sh.var_or_stop("SUBJECTS_DIR")?;
    sh.check_name("SUBJECTS_DIR", &sd);
    if !sh.exists(&format!("{sd}/{subject}")) && o.targetvol.is_none() {
        return error(sh, &[&format!("ERROR: cannot find {subject} in {sd}")]);
    }
    if o.mov.is_none() {
        return error(sh, &["ERROR: must spec an movput vol"]);
    }
    if o.contrast.is_none() {
        let lines = [
            "ERROR: you must specify a contrast.",
            " use --bold, --dti, --t2, or --t1,",
            " which ever is most appropriate",
        ];
        return error(sh, &lines);
    }
    if o.init_surf_cost_only && o.initsurfcost.is_none() {
        let line = "ERROR: must supply --init-surf-cost with --init-surf-cost-only";
        return error(sh, &[line]);
    }
    // an output registration that is an LTA by its name
    if o.outlta.is_none()
        && o.outreg.as_ref().is_some_and(|r| {
            let base = csh::basename(r);
            base.ends_with(".lta") && base != ".lta"
        })
    {
        o.outlta = o.outreg.take();
    }
    if o.outreg.is_none() && !o.init_surf_cost_only {
        let Some(lta) = &o.outlta else {
            let line = "ERROR: must spec an output reg file (using either --reg or --lta)";
            return error(sh, &[line]);
        };
        o.outreg = Some(format!("{}.dat", root(lta)));
    }
    if o.frame.is_some() && o.mid_frame {
        return error(sh, &["ERROR: cannot --frame AND --mid-frame"]);
    }
    let some = o.init != Init::default() || o.init_reg.is_some();
    if !o.init_best {
        if !some {
            return error(sh, &["ERROR: must spec an init method"]);
        }
    } else {
        if some {
            let line = "ERROR: cannot spec an init method with --init-best";
            return error(sh, &[line]);
        }
        if o.init_best_list.is_empty() {
            o.init_best_list = words("fsl spm coreg rr header");
        }
        if o.init_best_list.len() == 1 {
            let line = "ERROR: must use more than one init method with --init-best";
            return error(sh, &[line]);
        }
    }
    if let Some(t) = sh.var("BBR_TEST_TOLERANCE") {
        o.tolf.clone_from(&t);
        o.tol1d.clone_from(&t);
        sh.say("");
        sh.say(&format!("WARNING: using BBR_TEST_TOLERANCE {t}"));
        sh.say("");
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    if o.cost_fail.is_some() && o.init_best {
        sh.notice(
            &FS_2055,
            format!("{NAME}: --cost-fail with --init-best: FreeSurfer says 'MinCostFile: Undefined variable.' and never fails"),
        );
    }
    Ok(())
}

/// `${name:r}`: the name without its extension (tcsh: the last `.` after the last `/`, not the name's first
/// character).
fn root(name: &str) -> &str {
    let from = pathsep::rfind_sep_str(name).map_or(0, |p| p + 1);
    match name[from..].rfind('.') {
        Some(p) => &name[..from + p],
        None => name,
    }
}
