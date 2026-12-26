// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_segreg`'s program (`mri_segreg/mri_segreg.cpp` 353-1025, 1806-1877, 2323-2357: `main`,
//! `compute_powell_cost`, `MinPowell`): the entry point [`run`] (registered as `mri_segreg` in the
//! crate's `PROGRAMS`) and [`main`]; the command line is [`super::options`], the surfaces [`super::surfs`], the
//! cost [`super::cost`].
//!
//! The volume's registration is changed first by what the command line asks (`--trans`, `--rot`, ...); its
//! cost, and the cost far from it, are printed; then a search of one parameter or of a grid of all six,
//! then Powell's minimisation from the best of them; the registration, the costs and the parameters are written,
//! with a summary (`<out-reg>.sum`).
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-mri-segreg.md`): FS-1925 to FS-1939, FS-2050 to
//! FS-2053.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::io::Write;

use larmorx_core::defects::{
    FS_1929, FS_1930, FS_1931, FS_1932, FS_1933, FS_1934, FS_1938, FS_1939, FS_2024, FS_2050,
    FS_2051, FS_2052,
};
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::fs_vnl::FsFunctions;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply, mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_ops::{matrix_print, matrix_subtract};
use larmorx_freesurfer_core::numerics::{NrMatrix, open_powell2};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::{add, add64, div64, mul, mul64, sqrt64, sub64};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_core::version::handle_version_option;
use larmorx_freesurfer_filter::conv::mri_masked_gaussian_smooth;
use larmorx_freesurfer_filter::fmri::fmri_frame;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_io::registerio::regio_write_register;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::lta::{REGISTER_DAT, TRANSFORM_ARRAY_TYPE, lta_alloc};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, Mri, SAMPLE_TRILINEAR, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::tkreg::tkreg_mtx;
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_volume::arith::{Pair, Tri, mri_abs, mri_add};
use larmorx_freesurfer_volume::frames::mri_randn;
use larmorx_freesurfer_volume::ltaread::transform_file_name_type;
use larmorx_freesurfer_volume::ltawrite::lta_write_ex;
use larmorx_freesurfer_volume::vgeom::get_vol_geom;
use larmorx_freesurfer_volume::vol2vol::mri_vol2vol_tkreg_vsm;
use larmorx_freesurfer_volume::voxops::mri_const_op;

use super::cost::{Costs, Evaluator, PerVertex, Rule, relative};
use super::options::{self, Options, read_volume, text};
use super::surfs::{self, HEMIS, Side};
use crate::program::{self, OutFile, Run};

/// The program's name as `argv[0]` gives it (`bbregister` runs it by name).
pub const NAME: &str = "mri_segreg";

/// `FLT2INT_ROUND`.
const ROUND: i32 = 0;

/// `mri_segreg`'s entry point: its original arguments (without the program's name), the settings, the
/// two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// A message on standard output and status 1.
pub fn stop(r: &mut Run, message: &str) -> Fatal {
    let _ = writeln!(r.out, "{message}");
    Fatal::Exit(1)
}

fn six(x: f64) -> String {
    fmt_f(x, 0, 6)
}

fn gf(x: f64) -> String {
    format_double("%g", x).unwrap_or_default()
}

/// A text file opened, written and closed. FS-1929: when it cannot be opened FreeSurfer writes through a `NULL`
/// and crashes.
pub fn crashed_file(g: &mut Globals, r: &mut Run, name: &str, text: &str) -> Result<(), Fatal> {
    let mut f = open(g, r, name)?;
    let _ = f.text.write_all(text.as_bytes());
    f.close(false);
    Ok(())
}

/// `fopen(name, "w")`; FS-1929.
fn open(g: &mut Globals, r: &mut Run, name: &str) -> Result<OutFile, Fatal> {
    if let Some(f) = OutFile::open(g, r.dir, name, false) {
        return Ok(f);
    }
    g.notices.add(
        &FS_1929,
        format!("{NAME}: {name} cannot be written: FreeSurfer crashes"),
    );
    if g.notices.reproduce() {
        return Err(r.crash());
    }
    Err(stop(
        r,
        &format!("ERROR: could not open {name} for writing"),
    ))
}

/// The file of a search's values (`--preopt-file`), opened when the search begins. FS-1929: FreeSurfer crashes when
/// it first writes to a file that did not open, after what it prints before.
struct Late(Option<OutFile>);

impl Late {
    fn open(g: &mut Globals, r: &mut Run, name: Option<&String>) -> Result<Option<Late>, Fatal> {
        let Some(name) = name else {
            return Ok(None);
        };
        let lost = r.lost;
        match open(g, r, name) {
            Ok(f) => Ok(Some(Late(Some(f)))),
            Err(_) if g.notices.reproduce() => {
                r.lost = lost;
                Ok(Some(Late(None)))
            }
            Err(f) => Err(f),
        }
    }

    fn write(&mut self, r: &mut Run, line: &str) -> Result<(), Fatal> {
        match &mut self.0 {
            Some(f) => {
                let _ = f.text.write_all(line.as_bytes());
                Ok(())
            }
            None => Err(r.crash()),
        }
    }

    fn close(self, r: &mut Run) -> Result<(), Fatal> {
        match self.0 {
            Some(f) => {
                f.close(false);
                Ok(())
            }
            None => Err(r.crash()),
        }
    }
}

/// FS-1930: a result that could not be written, which FreeSurfer does not look at; by default an error.
fn written(g: &mut Globals, r: &mut Run, status: i32, name: &str) -> Result<(), Fatal> {
    if status == NO_ERROR {
        return Ok(());
    }
    g.notices.add(
        &FS_1930,
        format!("{NAME}: {name} could not be written (FreeSurfer ends with status 0)"),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    Err(stop(r, &format!("ERROR: writing {name}")))
}

/// `MatrixMultiply(a, b, NULL)`.
pub fn product(g: &mut Globals, io: &mut Io, a: &Matrix, b: &Matrix) -> Result<Matrix, Fatal> {
    matrix_multiply(g, io.out, io.err, Some(a), Some(b), None)?
        .into_new()
        .ok_or(Fatal::Exit(1))
}

/// `MatrixPrint(stdout, m)`.
fn print_matrix(g: &mut Globals, r: &mut Run, m: &Matrix) {
    let mut t: Vec<u8> = Vec::new();
    matrix_print(g, Some(&mut t), &mut std::io::sink(), r.err, Some(m), 5);
    let _ = r.out.write_all(&t);
    let _ = r.out.flush();
}

/// `MatrixPrint(fp, m)`: standard output is written out too.
fn file_matrix(g: &mut Globals, r: &mut Run, fp: &mut dyn Write, m: &Matrix) {
    let mut t: Vec<u8> = Vec::new();
    matrix_print(g, Some(&mut t), &mut std::io::sink(), r.err, Some(m), 5);
    let _ = fp.write_all(&t);
    let _ = r.out.flush();
}

/// `MRIwrite`.
fn write_volume(g: &mut Globals, r: &mut Run, m: &mut Mri, name: &str) -> Result<(), Fatal> {
    let intent = MGZ_INTENT_UNKNOWN;
    let status = mri_write(g, r.out, r.err, r.env, r.dir, m, name, None, intent)?;
    written(g, r, status, name)
}

/// `mri_segreg.cpp`'s `main`: `args` are the original arguments.
fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, left) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let args = options::arguments(g, &argv, &left, nargs as usize);
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    g.progname.clone_from(&argv[0]);
    diag_init(g, r.env, r.out);
    if args.is_empty() {
        return Err(options::usage_exit(r));
    }
    let seed = options::seed(g, &args);
    let mut o = options::parse(g, r, &args, seed)?;
    options::check(r, &mut o)?;
    sensible(g, r, &mut o)?;
    let mut t: Vec<u8> = Vec::new();
    options::dump(g, r, &o, &argv, &mut t);
    let _ = r.out.write_all(&t);
    // (`MatrixPrint` writes standard output out)
    let _ = r.out.flush();
    let _ = r.out.write_all(b"\n");
    let name = text(&o.sumfile).to_owned();
    let mut fp = open(g, r, &name)?;
    options::dump(g, r, &o, &argv, &mut fp.text);
    let _ = fp.text.write_all(b"\n");
    let _ = fp.text.flush();
    let _ = r.out.flush();
    let done = rest(g, r, &mut o, &mut fp);
    fp.close(r.lost && g.notices.reproduce());
    done
}

/// By default an error for settings that FreeSurfer takes and then never ends with, crashes on or reads
/// memory for (FS-2050, FS-1938, FS-2052, FS-1933).
fn sensible(g: &mut Globals, r: &mut Run, o: &mut Options) -> Result<(), Fatal> {
    let bad = |g: &mut Globals, r: &mut Run, d, what: &str, does: &str, says: &str| {
        g.notices
            .add(d, format!("{NAME}: {what}: FreeSurfer {does}"));
        if g.notices.reproduce() {
            Ok(())
        } else {
            Err(stop(r, says))
        }
    };
    let never = "never ends";
    for (option, n) in [("--nsub", o.nsub), ("--subsamp-brute", o.nsub_brute)] {
        if n < 1 && (option == "--nsub" || o.brute) {
            let does = if n == 0 { never } else { "crashes" };
            bad(
                g,
                r,
                &FS_2050,
                &format!("{option} {n}"),
                does,
                &format!("ERROR: {option} must be at least 1"),
            )?;
            if n == 0 {
                // (a loop that never ends is not run)
                return Err(stop(r, &format!("ERROR: {option} 0")));
            }
            o.crash = true;
        }
    }
    let endless = |(lo, hi, step): (f64, f64, f64)| {
        let goes_on = lo + step > lo;
        lo <= hi && !goes_on
    };
    let mut loops = Vec::new();
    if o.preopt_1d {
        loops.push(("--1dpreopt", o.preopt));
    }
    if o.brute {
        if o.brute_angles || o.preopt_1d {
            loops.push(("--brute", o.preopt));
        } else {
            // FreeSurfer turns by 0 degrees in steps of 0
            g.notices.add(
                &FS_2050,
                format!("{NAME}: --brute_trans without --brute: FreeSurfer never ends"),
            );
            if g.notices.reproduce() {
                return Err(stop(r, "ERROR: --brute_trans without --brute"));
            }
            o.preopt = (0.0, 0.0, 1.0);
        }
        if let Some(t) = o.preopt_trans.filter(|t| t.2 >= 0.0) {
            loops.push(("--brute_trans", t));
        }
    }
    for (option, l) in loops {
        if endless(l) {
            let says = format!(
                "ERROR: {option}: a step of {} from {} to {}",
                gf(l.2),
                gf(l.0),
                gf(l.1)
            );
            bad(
                g,
                r,
                &FS_2050,
                &format!("{option} with a step of {}", gf(l.2)),
                never,
                &says,
            )?;
            return Err(stop(r, &says));
        }
    }
    if ![3, 6, 9, 12].contains(&o.dof) {
        let what = format!("--dof {}", o.dof);
        if !(0..=12).contains(&o.dof) {
            let does = "reads or writes outside its tables";
            bad(
                g,
                r,
                &FS_1938,
                &what,
                does,
                "ERROR: --dof must be 0 to 12 (3, 6, 9 or 12)",
            )?;
        } else if o.dof != 0 {
            g.notices.add(
                &FS_1938,
                format!("{NAME}: {what}: FreeSurfer gives the parameters left of a group of three what its memory held; here they keep their starting values"),
            );
        }
    }
    if o.preopt_1d && !(0..o.dof.clamp(0, 12)).contains(&o.preopt_dim) {
        let what = format!("--preopt-dim {}", o.preopt_dim);
        let does = "searches nothing, or writes outside its table";
        let says = format!("ERROR: --preopt-dim must be 0 to {}", o.dof - 1);
        bad(g, r, &FS_2052, &what, does, &says)?;
    }
    if o.surfcostdiff.is_some() {
        if o.surfcost0.is_none() {
            let says = "ERROR: --surf-cost-diff needs --init-surf-cost";
            bad(
                g,
                r,
                &FS_1933,
                "--surf-cost-diff without --init-surf-cost",
                "crashes",
                says,
            )?;
        } else if o.surfcost.is_none() {
            g.notices.add(
                &FS_1933,
                format!("{NAME}: --surf-cost-diff without --surf-cost: FreeSurfer writes 0 everywhere (the initial costs less themselves)"),
            );
        }
    }
    Ok(())
}

/// The run's parts that every stage uses.
struct State<'a, 'b> {
    e: Evaluator<'a>,
    r0: &'b Matrix,
    p: [f64; 12],
    dof: i32,
    /// `nsubsamp`.
    step: i32,
    keep: Vec<PerVertex>,
}

impl State<'_, '_> {
    /// `GetSurfCosts(mov, NULL, R0, R, p, dof, costs)` of the parameters now.
    fn costs(&mut self, g: &mut Globals, r: &mut Run) -> Result<(Matrix, Costs), Fatal> {
        let keep = Some(self.keep.as_mut_slice());
        self.e
            .costs(g, &mut r.io(), self.r0, &self.p, self.dof, self.step, keep)
    }
}

/// The program after its settings.
fn rest(g: &mut Globals, r: &mut Run, o: &mut Options, fp: &mut OutFile) -> Result<(), Fatal> {
    let vsm = shift_map(g, r, o)?;
    let _ = writeln!(r.out, "Loading mov");
    let mut mov = read_volume(g, r, text(&o.movvol).to_owned().as_str())?;
    if o.abs {
        let _ = writeln!(r.out, "Computing abs");
        mri_abs(g, r.out, r.err, Pair::Same(&mut mov))?;
    }
    let _ = writeln!(r.out, "ExcludeZeroVoxels {}", i32::from(o.exclude_zeros));
    let anat = match &o.targvol {
        None => format!("{}/{}/mri/orig.mgz", text(&o.sd), text(&o.subject)),
        Some(name) => name.clone(),
    };
    let _ = writeln!(r.out, "Reading in targ vol {anat}");
    let anat = {
        // (only its header is used)
        let mut m = read_volume(g, r, &anat)?;
        m.chunk = None;
        m
    };
    if o.regheader {
        let _ = writeln!(r.out, "Computing registration based on scanner-to-scanner");
        o.r0 = Some(tkreg_mtx(g, r.out, r.err, &anat.vg, &mov.vg, None)?);
    }
    let r00 = o.r0.clone().ok_or(Fatal::Exit(1))?;
    let r0 = changed(g, r, o, fp, &r00)?;
    mov = one_frame(g, r, o, mov)?;
    if let Some((fwhm, gstd)) = o.smooth {
        let _ = writeln!(
            r.out,
            "Smoothing input by fwhm={}, gstd={}",
            six(fwhm),
            six(gstd)
        );
        if o.crash {
            return Err(r.crash());
        }
        mri_masked_gaussian_smooth(g, r.out, r.err, Pair::Same(&mut mov), None, gstd)?;
    }
    let mut sg = SurfGlobals::default();
    let mut sides = surfs::load(g, r, &mut sg, o)?;
    if o.use_cortex_label {
        surfs::cortex_labels(g, r, o, &mut sides)?;
    }
    if o.crash {
        return Err(r.crash());
    }
    if o.noise.is_some() {
        let line = format!(
            "Adding noise, Seed = {}, stddev = {}",
            o.seed,
            six(o.noise_std)
        );
        let _ = writeln!(r.out, "{line}");
        let _ = writeln!(fp.text, "{line}");
        let dims = [mov.vg.width, mov.vg.height, mov.vg.depth, mov.nframes];
        let noise = mri_randn(g, r.out, r.err, dims, 0.0, o.noise_std as f32, None)?;
        let noise = noise.into_new().ok_or(Fatal::Exit(1))?;
        mri_add(g, r.out, r.err, Tri::First(&mut mov, &noise))?;
    }
    let mut targets = [None, None];
    for s in &sides {
        if let Some(m) = o.targ_con[s.hemi].take() {
            let v = surfs::per_vertex(g, r, &m, s.keep.len(), "--targ-con")?;
            targets[s.hemi] = Some(v);
        }
    }
    let rule = Rule {
        interp: o.interp,
        penalty: o.penalty,
        exclude_zeros: o.exclude_zeros,
        vsm,
        vsm_lta: o.vsm_lta.take(),
        pedir: o.pedir,
    };
    let e = Evaluator::new(g, &mut r.io(), &mov, &sides, targets, rule)?;
    let mut st = State {
        e,
        r0: &r0,
        p: [0., 0., 0., 0., 0., 0., 1., 1., 1., 0., 0., 0.],
        dof: o.dof,
        step: o.nsub,
        keep: vec![PerVertex::default(); sides.len()],
    };
    let cost0 = initial_per_vertex(g, r, o, &mut st, &sides, &mov)?;
    if o.profile {
        let _ = writeln!(
            r.out,
            "Profiling over 100 iterations, nsubsamp = {}",
            st.step
        );
        let t = std::time::Instant::now();
        for _ in 0..100 {
            st.costs(g, r)?;
        }
        let t = t.elapsed().as_secs_f64();
        let _ = writeln!(r.out, "ttot = {}\ntper = {}", gf(t), gf(t / 100.0));
        return Err(Fatal::Exit(0));
    }
    let rcost0 = relative(&mut st.e, g, &mut r.io(), &r0, st.step)?;
    if let Some(name) = o.relcost.clone() {
        crashed_file(g, r, &name, &format!("{}\n", six(rcost0)))?;
        return Err(Fatal::Exit(0));
    }
    let (mut start, warning) = initial_costs(g, r, o, fp, &mut st, rcost0)?;
    if o.preopt_1d {
        one_search(g, r, o, fp, &mut st)?;
        start.clone_from(&r0);
    }
    if o.brute {
        grid_search(g, r, o, fp, &mut st)?;
        start.clone_from(&r0);
    }
    let begun = std::time::Instant::now();
    let _ = writeln!(r.out, "Starting Powell Minimization");
    let (reg, iterations, calls) = powell(g, r, o, &mut st, &start, &mov)?;
    let seconds = begun.elapsed().as_secs_f64();
    let rcost = relative(&mut st.e, g, &mut r.io(), &reg, st.step)?;
    let last = Last {
        rcost0,
        rcost,
        iterations,
        calls,
        seconds,
        warning,
        r00: &r00,
        anat: &anat,
        mov: &mov,
        sides: &sides,
        cost0,
    };
    finish(g, r, o, fp, &mut st, &last)
}

/// `--vsm`: the shift map, multiplied by `--vsm-scale`.
fn shift_map(g: &mut Globals, r: &mut Run, o: &Options) -> Result<Option<Mri>, Fatal> {
    let Some(name) = &o.vsm else {
        return Ok(None);
    };
    let _ = writeln!(r.out, "Loading vsm");
    let mut vsm = read_volume(g, r, name)?;
    if let Some(k) = o.vsm_scale {
        let _ = writeln!(r.out, "Multiplying VSM by scale {}", gf(k));
        let src = mri_copy(g, r.out, r.err, &vsm, None)?.unwrap_new();
        mri_const_op(g, r.out, r.err, &src, k, true, Some(&mut vsm))?;
    }
    Ok(Some(vsm))
}

/// The registration changed by `--rot`, `--trans`, `--scale` and `--shear` (or their random kin), in that order.
fn changed(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    fp: &mut OutFile,
    r00: &Matrix,
) -> Result<Matrix, Fatal> {
    let mut m = r00.clone();
    if o.rot.is_none() && o.trans.is_none() && o.scale.is_none() && o.shear.is_none() {
        return Ok(m);
    }
    let _ = writeln!(r.out, "Applying Pre Transform to input reg");
    for (by, name, file) in [
        (&o.rot, "Rot:", "Rot:"),
        (&o.trans, "Trans Mtx:", "After Trans:"),
        (&o.scale, "Scale Mtx:", "After Scale:"),
        (&o.shear, "Shear Mtx:", "After Shear:"),
    ] {
        let Some(by) = by else { continue };
        let _ = writeln!(r.out, "{name}");
        print_matrix(g, r, by);
        let _ = writeln!(fp.text, "{file}");
        file_matrix(g, r, &mut fp.text, by);
        m = product(g, &mut r.io(), by, &m)?;
    }
    let _ = writeln!(r.out, "New input reg:");
    print_matrix(g, r, &m);
    Ok(m)
}

/// The frame asked for of a volume of several. FS-1939: a frame the volume does not have.
fn one_frame(g: &mut Globals, r: &mut Run, o: &mut Options, mov: Mri) -> Result<Mri, Fatal> {
    if o.mid_frame {
        o.frame = nint(g, f64::from(mov.nframes / 2));
    }
    if mov.nframes <= 1 {
        return Ok(mov);
    }
    let _ = writeln!(r.out, "Extracting frame {}", o.frame);
    if o.frame < 0 || o.frame >= mov.nframes {
        g.notices.add(
            &FS_1939,
            format!(
                "{NAME}: frame {} of a volume of {}: FreeSurfer crashes, or reads before the volume",
                o.frame, mov.nframes
            ),
        );
        if o.frame < 0 {
            if g.notices.reproduce() {
                return Err(r.crash());
            }
            return Err(stop(r, &format!("ERROR: frame {}", o.frame)));
        }
    }
    match fmri_frame(g, r.out, r.err, &mov, o.frame, None)?.into_new() {
        Some(m) => Ok(m),
        None if g.notices.reproduce() => {
            // (`mov` is NULL: the first function that looks at it crashes)
            o.crash = true;
            Ok(mov)
        }
        None => Err(Fatal::Exit(1)),
    }
}

/// A volume of a value per vertex, with the functional volume's header (`MRIvol2surfVSM`'s, `MRIclone`'s).
fn vertex_volume(g: &mut Globals, r: &mut Run, mov: &Mri, v: &[f32]) -> Result<Mri, Fatal> {
    let n = v.len() as i32;
    let mut m = mri_alloc_sequence(g, r.out, r.err, n, 1, 1, MRI_FLOAT, 1)?;
    mri_copy_header(g, r.out, r.err, mov, Some(&mut m))?;
    (m.vg.xsize, m.vg.ysize, m.vg.zsize) = (1.0, 1.0, 1.0);
    for (c, v) in v.iter().enumerate() {
        mri_set_vox_val(g, r.err, &mut m, c as i32, 0, 0, 0, *v, 0)?;
    }
    Ok(m)
}

/// `--init-surf-cost`: the costs at every vertex before the search, written twice (once by the evaluation,
/// once more when nothing else is asked); the program ends with `--init-surf-cost-only`.
fn initial_per_vertex(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    st: &mut State,
    sides: &[Side],
    mov: &Mri,
) -> Result<Vec<Vec<f32>>, Fatal> {
    let Some(base) = &o.surfcost0 else {
        return Ok(Vec::new());
    };
    for (k, s) in st.keep.iter_mut().zip(sides) {
        k.cost = Some(vec![0.0; s.keep.len()]);
    }
    let step = std::mem::replace(&mut st.step, 1);
    st.costs(g, r)?;
    st.step = step;
    let mut kept = Vec::new();
    for (k, s) in st.keep.iter_mut().zip(sides) {
        let h = HEMIS[s.hemi];
        let name = format!("{base}.{h}.mgh");
        let v = k.cost.take().unwrap_or_default();
        let _ = writeln!(r.out, "Writing {h} init cost to {name}");
        let mut m = vertex_volume(g, r, mov, &v)?;
        write_volume(g, r, &mut m, &name)?;
        kept.push(v);
    }
    if o.init_surf_cost_only {
        if g.notices.reproduce() {
            // the same files once more (their messages, when they cannot be written)
            for (v, s) in kept.iter().zip(sides) {
                let mut m = vertex_volume(g, r, mov, v)?;
                write_volume(g, r, &mut m, &format!("{base}.{}.mgh", HEMIS[s.hemi]))?;
            }
        }
        let _ = writeln!(
            r.out,
            "Init surf cost only requested, so exiting now\nmri_segreg done"
        );
        return Err(Fatal::Exit(0));
    }
    Ok(kept)
}

/// The costs' lines, in the summary's words (`Intensity0`) or standard output's.
fn cost_lines(c: &Costs, zero: &str, contrast: &str, rel: f64) -> String {
    let w = |x: f64, y: f64| format!("{} +/- {}", fmt_f(x, 10, 4), fmt_f(y, 8, 4));
    format!(
        "Number of surface hits {}\nWM  Intensity{zero} {}\nCtx Intensity{zero} {}\nPct Contrast{contrast} {}\nCost {}\nRelCost {}\n",
        c.nhits,
        w(c.wm_mean, c.wm_std),
        w(c.ctx_mean, c.ctx_std),
        w(c.con_mean, c.con_std),
        fmt_f(c.cost, 8, 4),
        fmt_f(rel, 8, 4)
    )
}

/// The words of the warning about the contrast's sign: what it is, what was expected, the contrast that has
/// it, its option.
type Warning = Option<[&'static str; 4]>;

/// The initial costs, printed and written; the registration they are of, and the warning when the contrast's
/// sign is not the expected one.
fn initial_costs(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    fp: &mut OutFile,
    st: &mut State,
    rcost0: f64,
) -> Result<(Matrix, Warning), Fatal> {
    let (m, c) = st.costs(g, r)?;
    let title = "Initial costs ----------------\n";
    let _ = write!(fp.text, "{title}{}", cost_lines(&c, "0", "0 ", rcost0));
    let _ = fp.text.flush();
    let _ = write!(r.out, "{title}{}", cost_lines(&c, "", " ", rcost0));
    if let Some(name) = o.initcost.clone() {
        crashed_file(g, r, &name, &format!("{} \n", four(&c)))?;
    }
    let sign = o.penalty.0;
    let warning = if c.con_mean < 0.0 && sign < 0 {
        Some(["negative", "positive", "T1", "--T1"])
    } else if c.con_mean > 0.0 && sign > 0 {
        Some(["positive", "negative", "T2", "--T2"])
    } else {
        None
    };
    warn(r, fp, warning, "is", "expecting");
    Ok((m, warning))
}

/// `MinCost WMMean CtxMean PctContrast`.
fn four(c: &Costs) -> String {
    [c.cost, c.wm_mean, c.ctx_mean, c.con_mean]
        .map(six)
        .join(" ")
}

fn warn(r: &mut Run, fp: &mut OutFile, w: Option<[&str; 4]>, is: &str, expects: &str) {
    let Some([sign, other, kind, option]) = w else {
        return;
    };
    let t = format!(
        "\n\nWARNING: initial G-W contrast {is} {sign}, but {expects} {other}.\nIf the mov data has a {kind} contrast, re-run with {option}\n\n\n"
    );
    let _ = fp.text.write_all(t.as_bytes());
    let _ = r.out.write_all(t.as_bytes());
}

/// A line on standard output and in the summary.
fn both(r: &mut Run, fp: &mut OutFile, line: &str) {
    let _ = r.out.write_all(line.as_bytes());
    let _ = fp.text.write_all(line.as_bytes());
}

/// `--preopt-only`.
fn only_search(r: &mut Run) -> Fatal {
    let _ = writeln!(r.out, "PreOptOnly specified, so exiting now");
    Fatal::Exit(0)
}

/// `--1dpreopt`: the costs along one parameter; the best value kept.
fn one_search(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    fp: &mut OutFile,
    st: &mut State,
) -> Result<(), Fatal> {
    let (lo, hi, step) = o.preopt;
    let line = format!(
        "\nPerforming 1D preopt {} {} {}\n",
        gf(lo),
        gf(hi),
        gf(step)
    );
    both(r, fp, &line);
    let mut file = Late::open(g, r, o.preopt_file.as_ref())?;
    // (a parameter the table does not have: FS-2052)
    let dim = usize::try_from(o.preopt_dim).ok().filter(|&d| d < 12);
    let (mut least, mut best) = (10e10, 0.0);
    let mut x = lo;
    while x <= hi {
        if let Some(d) = dim {
            st.p[d] = x;
        }
        let c = st.costs(g, r)?.1.cost;
        if c < least {
            (least, best) = (c, x);
        }
        let f = |x| fmt_f(x, 8, 4);
        both(r, fp, &format!("{} {} {} \n", f(x), f(c), f(least)));
        if let Some(file) = &mut file {
            file.write(r, &format!("{} {} \n", fmt_f(x, 8, 8), fmt_f(c, 8, 8)))?;
        }
        x += step;
    }
    if let Some(f) = file {
        f.close(r)?;
    }
    if o.preopt_only {
        return Err(only_search(r));
    }
    if let Some(d) = dim {
        st.p[d] = best;
    }
    st.costs(g, r)?;
    both(r, fp, "\n");
    Ok(())
}

/// `--brute`, `--brute_trans`: the costs over a grid of the six parameters, every `--subsamp-brute`-th vertex;
/// the best place kept. FS-1931: FreeSurfer goes on with the trilinear interpolation, whatever `--interp` said.
fn grid_search(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    fp: &mut OutFile,
    st: &mut State,
) -> Result<(), Fatal> {
    let (lo, hi, step) = o.preopt;
    let libm = g.libm_quiet();
    let all = libm.pow((hi - lo) / step + 1.0, 6.0);
    // (int): beyond the type's range and for a NaN, x86-64's INT_MIN
    let all = if all.is_nan() || all.abs() >= 2_147_483_648.0 {
        i32::MIN
    } else {
        all as i32
    };
    let _ = writeln!(r.out, "\n------------------------------------");
    st.step = o.nsub_brute;
    let line = format!(
        "Brute force preopt {} {} {}, n = {all}\n",
        gf(lo),
        gf(hi),
        gf(step)
    );
    let _ = r.out.write_all(line.as_bytes());
    let _ = write!(fp.text, "\n{line}");
    let _ = r.out.flush();
    let _ = fp.text.flush();
    let trans = match o.preopt_trans {
        Some(t) if t.2 < 0.0 => o.preopt,
        Some(t) => t,
        None => o.preopt,
    };
    let mut file = Late::open(g, r, o.preopt_file.as_ref())?;
    let begun = std::time::Instant::now();
    let steps = |(lo, hi, step): (f64, f64, f64)| {
        let mut v = Vec::new();
        let mut x = lo;
        while x <= hi {
            v.push(x);
            x += step;
        }
        v
    };
    let (ts, angles) = (steps(trans), steps(o.preopt));
    let (mut least, mut best, mut nth) = (10e10, [0.0; 6], 0i32);
    for &tx in &ts {
        for &ty in &ts {
            for &tz in &ts {
                for &ax in &angles {
                    for &ay in &angles {
                        for &az in &angles {
                            let at = [tx, ty, tz, ax, ay, az];
                            st.p[..6].copy_from_slice(&at);
                            let c = st.costs(g, r)?.1.cost;
                            let better = c < least;
                            if better {
                                (least, best) = (c, at);
                            }
                            if better || nth % 1000 == 0 || o.debug {
                                let min = begun.elapsed().as_secs_f64() / 60.0;
                                let f = |x: f64| fmt_f(x, 8, 4);
                                let line = format!(
                                    "{nth:6} {}    {} {} {}\n",
                                    at.map(f).join(" "),
                                    f(c),
                                    f(least),
                                    fmt_f(min, 4, 1)
                                );
                                both(r, fp, &line);
                                let _ = r.out.flush();
                                let _ = fp.text.flush();
                            }
                            if let Some(file) = &mut file {
                                let f = |x: f64| fmt_f(x, 8, 8);
                                let line = format!("{}    {}\n", at.map(f).join(" "), f(c));
                                file.write(r, &line)?;
                            }
                            nth = nth.wrapping_add(1);
                        }
                    }
                }
            }
        }
    }
    st.p[..6].copy_from_slice(&best);
    st.costs(g, r)?;
    let line = "Brute Force --------------------------";
    let p = |k: usize, w: usize| fmt_f(best[k], w, 3);
    let _ = write!(
        r.out,
        "{line}\nMin cost was {}\nNumber of iterations {nth:5}\nSearch time {} sec\nParameters at best (transmm, rotdeg)\n\
         {} {} {} {} {} {} \n--------------------------------------------\n",
        six(least),
        six(begun.elapsed().as_secs_f64()),
        p(0, 7),
        p(1, 7),
        p(2, 7),
        p(3, 6),
        p(4, 6),
        p(5, 6)
    );
    if let Some(f) = file {
        f.close(r)?;
    }
    if o.preopt_only {
        return Err(only_search(r));
    }
    both(r, fp, "\n");
    if o.interp != SAMPLE_TRILINEAR {
        let how = if g.notices.reproduce() {
            "the trilinear interpolation from here on, as in FreeSurfer"
        } else {
            "kept (FreeSurfer goes on with the trilinear one)"
        };
        g.notices.add(
            &FS_1931,
            format!("{NAME}: --interp {} after --brute: {how}", o.interpmethod),
        );
        if g.notices.reproduce() {
            st.e.rule.interp = SAMPLE_TRILINEAR;
        }
    }
    st.step = o.nsub;
    Ok(())
}

/// The parameters as `compute_powell_cost` prints them (`%6.3lf` each, `sc:`, `sh:`).
fn at_parameters(p: &[f64; 12], dof: i32) -> String {
    let three = |k: usize, w: usize| {
        (k..k + 3)
            .map(|k| fmt_f(p[k], w, 3) + " ")
            .collect::<String>()
    };
    let mut t = three(0, 6) + &three(3, 6);
    if dof > 6 {
        t += &format!("sc: {}", three(6, 4));
    }
    if dof > 9 {
        t += &format!("sh: {}", three(9, 6));
    }
    t
}

/// A stream shared by the minimiser and the cost it calls.
struct Shared<'c, 'w>(&'c RefCell<&'w mut dyn Write>);

impl Write for Shared<'_, '_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().write(b)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.borrow_mut().flush()
    }
}

/// `compute_powell_cost` and what it remembers between calls.
struct Cost<'s, 'a, 'b, 'r, 'c, 'w> {
    st: &'s mut State<'a, 'b>,
    g: Globals,
    out: Shared<'c, 'w>,
    err: Shared<'c, 'w>,
    env: &'r larmorx_freesurfer_core::run::Environment,
    dir: Option<&'r std::path::Path>,
    o: &'r Options,
    /// The functional volume's voxel sizes in its plane and between them.
    size: (f32, f32),
    start: [f64; 12],
    best: Option<f64>,
    calls: i32,
    file: Option<OutFile>,
    fatal: Option<Fatal>,
    /// The end is FreeSurfer's crash.
    lost: bool,
}

impl Cost<'_, '_, '_, '_, '_, '_> {
    fn stop(&mut self, message: &str) -> Fatal {
        let _ = writeln!(self.out, "{message}");
        Fatal::Exit(1)
    }

    fn evaluate(&mut self, p: &[f32]) -> Result<f32, Fatal> {
        let mut at = self.start;
        for (to, p) in at.iter_mut().zip(&p[1..]).take(self.st.dof.max(0) as usize) {
            *to = f64::from(*p);
        }
        let (dof, step) = (self.st.dof, self.st.step);
        let mut io = Io {
            out: &mut self.out,
            err: &mut self.err,
            env: self.env,
        };
        let st = &mut *self.st;
        let keep = Some(st.keep.as_mut_slice());
        let (m, c) =
            st.e.costs(&mut self.g, &mut io, st.r0, &at, dof, step, keep)?;
        let better = self.best.is_some_and(|b| b > c.cost);
        // (`copt == -1`: the first value)
        if better || self.best.is_none() || self.best == Some(-1.0) {
            self.best = Some(c.cost);
        }
        let calls = self.calls;
        if let Some(name) = &self.o.cost_eval {
            if self.file.is_none() {
                self.file = OutFile::open(&mut self.g, self.dir, name, false);
            }
            let Some(f) = &mut self.file else {
                self.g.notices.add(
                    &FS_1929,
                    format!("{NAME}: {name} cannot be written: FreeSurfer crashes"),
                );
                if self.g.notices.reproduce() {
                    self.lost = true;
                    return Err(Fatal::Exit(program::SEGFAULT));
                }
                let m = format!("ERROR: could not open {name} for writing");
                return Err(self.stop(&m));
            };
            let _ = writeln!(
                f.text,
                "{calls:4} {}  {} {} {:7}",
                at_parameters(&at, dof),
                fmt_f(c.cost, 8, 5),
                fmt_f(self.best.unwrap_or(0.0), 8, 5),
                c.nhits
            );
        }
        if better {
            let _ = writeln!(
                self.out,
                "{calls:4} {}  {}",
                at_parameters(&at, dof),
                fmt_f(c.cost, 12, 10)
            );
            let _ = self.out.flush();
            if let Some(name) = &self.o.curreg {
                let subject = self.o.subject.as_deref().map(str::as_bytes);
                let status = regio_write_register(
                    &mut self.g,
                    &mut self.out,
                    &mut self.err,
                    self.dir,
                    name,
                    subject,
                    self.size.0,
                    self.size.1,
                    self.o.intensity,
                    &m,
                    ROUND,
                );
                if status != 0 {
                    self.g.notices.add(
                        &FS_1930,
                        format!(
                            "{NAME}: {name} could not be written (FreeSurfer ends with status 0)"
                        ),
                    );
                    if !self.g.notices.reproduce() {
                        let m = format!("ERROR: writing {name}");
                        return Err(self.stop(&m));
                    }
                }
            }
        }
        self.calls += 1;
        Ok(c.cost as f32)
    }
}

impl FsFunctions for Cost<'_, '_, '_, '_, '_, '_> {
    fn function(&mut self, p: &[f32]) -> f32 {
        if self.fatal.is_some() {
            return 0.0;
        }
        self.evaluate(p).unwrap_or_else(|f| {
            self.fatal = Some(f);
            0.0
        })
    }

    fn ended(&self) -> bool {
        self.fatal.is_some()
    }
}

/// `MinPowell(mov, NULL, R, params, dof, ftol, linmintol, nmaxiters, ...)`: Powell's minimisation from the
/// parameters now; the registration at its end (of `start`, the registration before it), the iterations and
/// the evaluations.
fn powell(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    st: &mut State,
    start: &Matrix,
    mov: &Mri,
) -> Result<(Matrix, i32, i32), Fatal> {
    let dof = st.dof;
    let _ = writeln!(r.out, "Init Powel Params dof = {dof}");
    if dof == -1 {
        // `matrix(1, -1, 1, -1)` holds nothing and the minimiser's own tables have a size below 0
        r.lost = true;
        let _ = r.err.write_all(
            b"terminate called after throwing an instance of 'std::bad_alloc'\n  what():  std::bad_alloc\n",
        );
        return Err(Fatal::Exit(program::ABORT));
    }
    if dof < 0 {
        // `vector(1, dof)`: the size becomes more than there is memory
        let m = format!("could not allocate vector(1, {dof})");
        g.errno = larmorx_freesurfer_core::alloc::ENOMEM;
        let code = larmorx_freesurfer_core::log::ERROR_NOMEMORY;
        larmorx_freesurfer_core::log::error_exit(g, r.err, code, &m)?;
        return Err(Fatal::Exit(1));
    }
    let n = dof as usize;
    let mut p = vec![0f32; n + 1];
    for (k, to) in p[1..].iter_mut().enumerate() {
        let x = st.p.get(k).copied().unwrap_or(0.0);
        *to = x as f32;
        let _ = writeln!(r.out, "{k} {}", gf(x));
    }
    let mut xi = NrMatrix::new(1, i64::from(dof), 1, i64::from(dof));
    for k in 1..=i64::from(dof) {
        xi[(k, k)] = 1.0;
    }
    let (mut iterations, mut fret) = (0, 0f32);
    let (tol, tol1d) = (o.tol as f32, o.tol1d as f32);
    let known = g.notices.as_slice().len();
    let start_at = st.p;
    let (calls, fatal, file, lost, more) = {
        let out: RefCell<&mut dyn Write> = RefCell::new(&mut *r.out);
        let err: RefCell<&mut dyn Write> = RefCell::new(&mut *r.err);
        let mut cost = Cost {
            st: &mut *st,
            g: g.clone(),
            out: Shared(&out),
            err: Shared(&err),
            env: r.env,
            dir: r.dir,
            o,
            size: (mov.vg.xsize, mov.vg.zsize),
            start: start_at,
            best: None,
            calls: 0,
            file: None,
            fatal: None,
            lost: false,
        };
        open_powell2(
            g,
            &mut Shared(&out),
            &mut Shared(&err),
            &mut p,
            Some(&mut xi),
            dof,
            tol,
            tol1d,
            o.nmax,
            &mut iterations,
            &mut fret,
            &mut cost,
        );
        let more = cost.g.notices.as_slice()[known..].to_vec();
        g.errno = cost.g.errno;
        (cost.calls, cost.fatal, cost.file, cost.lost, more)
    };
    g.notices.extend(more);
    r.lost |= lost;
    if let Some(f) = file {
        f.close(false);
    }
    if let Some(f) = fatal {
        return Err(f);
    }
    let _ = writeln!(r.out, "Powell done niters = {iterations}");
    for (to, p) in st.p.iter_mut().zip(&p[1..]) {
        *to = f64::from(*p);
    }
    let keep = Some(st.keep.as_mut_slice());
    let (m, _) =
        st.e.costs(g, &mut r.io(), start, &st.p, dof, st.step, keep)?;
    Ok((m, iterations, calls))
}

/// What the end of the program needs of the stages before it.
struct Last<'a> {
    rcost0: f64,
    rcost: f64,
    iterations: i32,
    calls: i32,
    seconds: f64,
    warning: Warning,
    r00: &'a Matrix,
    anat: &'a Mri,
    mov: &'a Mri,
    sides: &'a [Side],
    cost0: Vec<Vec<f32>>,
}

/// How far the registration moved the white-matter side of the surfaces, in millimetres.
#[derive(Default)]
struct Moved {
    /// The mean over the left hemisphere, when it is used.
    left: Option<f64>,
    mean: f64,
    std: f64,
    max: f64,
}

/// `main`'s "Compute the RMS difference": each vertex times the difference of the two registrations. FS-1932:
/// FreeSurfer leaves the standard deviation 0 for the left hemisphere alone.
fn displacement(sides: &[Side], diff: &Matrix, fixed: bool) -> Moved {
    let mut m = Moved::default();
    let Some(rows) = rows4x4(diff) else {
        return m;
    };
    let (mut sum, mut sum2, mut n) = (0.0, 0.0, 0usize);
    for s in sides {
        for &[x, y, z] in &s.wm {
            let [x, y, z, _] = mul_rows4(&rows, [x, y, z, 1.0]);
            let d = add(add(mul(x, x), mul(y, y)), mul(z, z));
            let d = f64::from(larmorx_freesurfer_core::sse::sqrt(d));
            sum = add64(sum, d);
            sum2 = add64(sum2, mul64(d, d));
            if m.max < d {
                m.max = d;
            }
        }
        n += s.wm.len();
        let k = n as f64;
        m.mean = div64(sum, k);
        if s.hemi == 0 {
            m.left = Some(m.mean);
        }
        if s.hemi == 1 || fixed {
            let v = sub64(sum2, mul64(mul64(k, m.mean), m.mean));
            m.std = sqrt64(div64(v, k - 1.0));
        }
    }
    m
}

/// The program's end: the costs at the best registration, everything that is written.
fn finish(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    fp: &mut OutFile,
    st: &mut State,
    l: &Last,
) -> Result<(), Fatal> {
    let fixed = !g.notices.reproduce();
    let wanted = o.surfcost.is_some() || (fixed && o.surfcostdiff.is_some());
    for (k, (per, s)) in st.keep.iter_mut().zip(l.sides).enumerate() {
        // FS-1934: FreeSurfer keeps the initial cost at the vertices it leaves out
        per.cost = wanted.then(|| match l.cost0.get(k) {
            Some(v) if !fixed => v.clone(),
            _ => vec![0.0; s.keep.len()],
        });
        per.con = o.surfcon.is_some().then(|| vec![0.0; s.keep.len()]);
    }
    if o.surfcost.is_some() && !l.cost0.is_empty() && st.step > 1 {
        g.notices.add(
            &FS_1934,
            format!("{NAME}: --surf-cost with --nsub {}: FreeSurfer leaves the initial cost at the vertices between", st.step),
        );
    }
    let (_, c) = st.costs(g, r)?;
    per_vertex_files(g, r, o, st, l)?;
    difference_files(g, r, o, st, l)?;
    if let Some(name) = o.mincost.clone() {
        crashed_file(g, r, &name, &format!("{} \n", four(&c)))?;
    }
    let p = st.p;
    let dof = st.dof;
    let five =
        |k: std::ops::Range<usize>| k.map(|k| fmt_f(p[k], 8, 5)).collect::<Vec<_>>().join(" ");
    let _ = write!(
        r.out,
        "Number of iterations {:5}\nMin cost was {}\nNumber of FunctionCalls {:5}\nTolPowell {}\nnMaxItersPowell {}\n\
         OptimizationTime {} sec\nParameters at optimum (transmm) {}\nParameters at optimum (rotdeg) {} \n",
        l.iterations,
        six(c.cost),
        l.calls,
        six(o.tol),
        o.nmax,
        six(l.seconds),
        five(0..3),
        five(3..6)
    );
    if dof > 6 {
        let _ = writeln!(r.out, "Parameters at optimum (scale) {}", five(6..9));
    }
    if dof > 9 {
        let _ = writeln!(r.out, "Parameters at optimum (shear) {}", five(9..12));
    }
    if let Some(name) = o.param.clone() {
        let all = |k: std::ops::Range<usize>| k.map(|k| six(p[k]) + " ").collect::<String>();
        let mut t = all(0..6) + " ";
        t += &if dof > 6 {
            all(6..9)
        } else {
            "1.000000 1.000000 1.000000 ".to_owned()
        };
        t += &if dof > 9 {
            all(9..12)
        } else {
            "0.000000 0.000000 0.000000 ".to_owned()
        };
        crashed_file(g, r, &name, &(t + "\n"))?;
    }
    let (reg, c) = st.costs(g, r)?;
    per_vertex_files(g, r, o, st, l)?;
    let diff = matrix_subtract(g, r.out, r.err, l.r00, &reg, None)?;
    let diff = diff.into_new().ok_or(Fatal::Exit(1))?;
    let moved = displacement(l.sides, &diff, fixed);
    if !o.use_rh {
        g.notices.add(
            &FS_1932,
            format!("{NAME}: the displacement's standard deviation over the left hemisphere alone: FreeSurfer gives 0"),
        );
    }
    // (FreeSurfer's final costs show the initial relative cost, and the summary's `#C#` line has zeros for the
    // displacement, not computed yet: kept, both are printed elsewhere)
    let rel = l.rcost0;
    let title = "Final costs ----------------\n";
    let _ = write!(fp.text, "{title}{}", cost_lines(&c, "0", "0 ", rel));
    let _ = fp.text.flush();
    let _ = write!(r.out, "{title}{}", cost_lines(&c, "", " ", rel));
    let _ = writeln!(r.out, "Reg at min cost was ");
    print_matrix(g, r, &reg);
    let _ = writeln!(r.out);
    summary(o, fp, st, l, &c);
    file_matrix(g, r, &mut fp.text, &reg);
    let _ = writeln!(fp.text);
    if c.nhits == 0 {
        // FS-2051: a registration from no value at all
        g.notices.add(
            &FS_2051,
            format!(
                "{NAME}: no vertex has a value: FreeSurfer writes the registration it began with"
            ),
        );
        if fixed {
            return Err(stop(
                r,
                "ERROR: no vertex of the surfaces has a value in the volume",
            ));
        }
    }
    write_registration(g, r, o, &reg, l)?;
    if let Some(name) = o.outfile.clone() {
        let a = &l.anat.vg;
        let mut m = mri_alloc_sequence(g, r.out, r.err, a.width, a.height, a.depth, MRI_FLOAT, 1)?;
        mri_copy_header(g, r.out, r.err, l.anat, Some(&mut m))?;
        let rule = &st.e.rule;
        mri_vol2vol_tkreg_vsm(
            g,
            r.out,
            r.err,
            l.mov,
            &mut m,
            Some(&reg),
            SAMPLE_TRILINEAR,
            o.sinchw as f32,
            rule.vsm.as_ref(),
            rule.vsm_lta.as_ref(),
            rule.pedir,
        )?;
        let _ = writeln!(r.out, "Writing output volume to {name} ");
        write_volume(g, r, &mut m, &name)?;
    }
    let _ = writeln!(r.out, "Original Reg ");
    let _ = r.out.flush();
    print_matrix(g, r, l.r00);
    let _ = writeln!(r.out, "\nOriginal Reg - Optimal Reg");
    print_matrix(g, r, &diff);
    let _ = writeln!(r.out);
    let _ = writeln!(fp.text, "Original Reg - Optimal Reg");
    file_matrix(g, r, &mut fp.text, &diff);
    let _ = writeln!(fp.text);
    if let Some(m) = moved.left {
        let _ = writeln!(
            r.out,
            "Computing change in lh position\nLH rmsDiffMean {}",
            six(m)
        );
    }
    if o.use_rh {
        let _ = writeln!(r.out, "Computing change in rh position");
    }
    let line = [moved.mean, moved.std, moved.max].map(six).join(" ");
    both(r, fp, &format!("Surface-RMS-Diff-mm {line}\n"));
    if let Some(name) = o.rms.clone() {
        let nine = |x: f64| fmt_f(x, 12, 9);
        let q = |k: usize, w: usize| fmt_f(p[k], w, 3);
        let t = format!(
            "{} {} {}   {} {:4}  {} {} {} {} {} {}  {} {} {} \n",
            nine(moved.mean),
            nine(moved.std),
            nine(moved.max),
            nine(c.cost),
            l.calls,
            q(0, 7),
            q(1, 7),
            q(2, 7),
            q(3, 6),
            q(4, 6),
            q(5, 6),
            six(c.wm_mean),
            six(c.ctx_mean),
            six(c.con_mean)
        );
        crashed_file(g, r, &name, &t)?;
    }
    warn(r, fp, l.warning, "was", "expected");
    let _ = writeln!(r.out, "mri_segreg done");
    Ok(())
}

/// The summary's lines after the final costs, down to the registration's title.
fn summary(o: &Options, fp: &mut OutFile, st: &State, l: &Last, c: &Costs) {
    let p = &st.p;
    let five =
        |k: std::ops::Range<usize>| k.map(|k| fmt_f(p[k], 8, 5)).collect::<Vec<_>>().join(" ");
    let (ten, eight) = (|x: f64| fmt_f(x, 10, 4), |x: f64| fmt_f(x, 8, 4));
    let mut t = String::new();
    let _ = write!(
        t,
        "Number of iterations {:5}\nMin cost was {}\nRelMinCost {}\nNumber of FunctionCalls {:5}\nOptimizationTime {} sec\n\
         Parameters at optimum (transmm, rotdeg)\n{} \n",
        l.iterations,
        six(c.cost),
        eight(l.rcost),
        l.calls,
        six(l.seconds),
        five(0..6)
    );
    if st.dof > 6 {
        let _ = writeln!(t, "Parameters at optimum (scale)  {}", five(6..9));
    }
    if st.dof > 9 {
        let _ = writeln!(t, "Parameters at optimum (shear)  {}", five(9..12));
    }
    let _ = write!(
        t,
        "Number of surface hits {}\nWM  Intensity {} +/- {}\nCtx Intensity {} +/- {}\nPct Contrast  {} +/- {}\nCost at optimum {}\n\
         RelCostOptimum {}\nnhits={:7} wmmn={} wmstd={} constd={} ctxmn={} ctxstd={} conmn = {} costmn = {} \n",
        c.nhits,
        ten(c.wm_mean),
        eight(c.wm_std),
        ten(c.ctx_mean),
        eight(c.ctx_std),
        ten(c.con_mean),
        eight(c.con_std),
        eight(c.cost),
        eight(l.rcost),
        c.nhits,
        ten(c.wm_mean),
        eight(c.wm_std),
        ten(c.con_std),
        ten(c.ctx_mean),
        eight(c.ctx_std),
        eight(c.con_mean),
        eight(c.cost)
    );
    let q = |k: usize, w: usize| fmt_f(p[k], w, 3);
    let _ = write!(
        t,
        "#C# {} {} {} {} {} {} {} {} {} {} {} {} {} {} {:5} {}\nReg at min cost was \n",
        q(0, 7),
        q(1, 7),
        q(2, 7),
        q(3, 6),
        q(4, 6),
        q(5, 6),
        six(0.0),
        six(0.0),
        six(c.cost),
        six(c.wm_mean),
        six(c.ctx_mean),
        six(c.con_mean),
        six(o.penalty.2),
        six(o.penalty.1),
        o.nsub,
        i32::from(o.use_mask)
    );
    let _ = fp.text.write_all(t.as_bytes());
}

/// `--surf-cost` and `--surf-con`: written by each of the two last evaluations.
fn per_vertex_files(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    st: &State,
    l: &Last,
) -> Result<(), Fatal> {
    for (per, s) in st.keep.iter().zip(l.sides) {
        let h = HEMIS[s.hemi];
        for (base, v, what) in [
            (&o.surfcost, &per.cost, "cost"),
            (&o.surfcon, &per.con, "con"),
        ] {
            let (Some(base), Some(v)) = (base, v) else {
                continue;
            };
            let name = format!("{base}.{h}.mgh");
            let _ = writeln!(r.out, "Writing {h} {what} to {name}");
            let mut m = vertex_volume(g, r, l.mov, v)?;
            write_volume(g, r, &mut m, &name)?;
        }
    }
    Ok(())
}

/// `--surf-cost-diff`: the final cost less the initial one. FS-1933: without `--surf-cost` FreeSurfer takes the
/// initial cost for the final one; without `--init-surf-cost` it crashes.
fn difference_files(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    st: &State,
    l: &Last,
) -> Result<(), Fatal> {
    let Some(base) = &o.surfcostdiff else {
        return Ok(());
    };
    for (k, (per, s)) in st.keep.iter().zip(l.sides).enumerate() {
        let h = HEMIS[s.hemi];
        let name = format!("{base}.{h}.mgh");
        let _ = writeln!(r.out, "Writing {h} diff to {name}");
        let Some(first) = l.cost0.get(k) else {
            return Err(r.crash());
        };
        let step = st.step.max(1) as usize;
        let mut v = vec![0f32; first.len()];
        for (n, v) in v.iter_mut().enumerate() {
            *v = match &per.cost {
                // (a vertex left out: no difference; FreeSurfer's final cost there is the initial one)
                Some(_) if n % step != 0 => 0.0,
                Some(c) => larmorx_freesurfer_core::sse::sub(c[n], first[n]),
                // the final costs were not kept: the initial evaluation's stay
                None => 0.0,
            };
        }
        let mut m = vertex_volume(g, r, l.mov, &v)?;
        write_volume(g, r, &mut m, &name)?;
    }
    Ok(())
}

/// `--out-reg`: an LTA by its name (FS-2024: its two volumes), else a `register.dat`.
fn write_registration(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    reg: &Matrix,
    l: &Last,
) -> Result<(), Fatal> {
    let name = text(&o.outreg).to_owned();
    let kind = transform_file_name_type(g, name.as_bytes());
    let _ = writeln!(r.out, "Writing optimal reg to {name}, type = {kind} ");
    let _ = r.out.flush();
    let subject = o.subject.as_deref().unwrap_or("");
    let status = if kind == TRANSFORM_ARRAY_TYPE {
        let _ = writeln!(r.out, "saving transform to LTA file");
        let mut lta = lta_alloc(g, r.out, r.err, 1, None)?;
        lta.subject.strcpy_bytes(subject.as_bytes());
        lta.fscale = o.intensity;
        let x = &mut lta.xforms[0];
        x.m_l = Some(reg.clone());
        get_vol_geom(&l.anat.vg, &mut x.src);
        get_vol_geom(&l.mov.vg, &mut x.dst);
        x.dst.fname.strcpy_bytes(text(&o.movvol).as_bytes());
        lta.ltype = REGISTER_DAT;
        // FS-2024: the matrix is a `register.dat`'s, whose readers take the source for the volume that was moved
        g.notices.add(
            &FS_2024,
            format!("{NAME}: {name}: FreeSurfer names the two volumes the wrong way round"),
        );
        if !g.notices.reproduce() {
            std::mem::swap(&mut x.src, &mut x.dst);
        }
        lta_write_ex(g, r.out, r.err, r.env, r.dir, &lta, &name)?
    } else {
        let v = &l.mov.vg;
        regio_write_register(
            g,
            r.out,
            r.err,
            r.dir,
            &name,
            Some(subject.as_bytes()),
            v.xsize,
            v.zsize,
            o.intensity,
            reg,
            ROUND,
        )
    };
    written(g, r, status, &name)
}
