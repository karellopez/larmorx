// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_vol2surf`'s program (`mri_vol2surf/mri_vol2surf.cpp`): the entry point [`run`] (registered as
//! `mri_vol2surf` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mri_vol2surf --mov <volume> (--reg <registration> | --regheader <subject>) --hemi <lh|rh> --o
//! <output> [options]`: the volume read as `float` (or made up: `--srcsynth`, `--srcsynth-index`), the
//! registration read or taken from the two headers, the subject's surface read (with its thickness
//! when the sampling points need it), the volume's value at each vertex, moved along its normal by a
//! distance or a part of the thickness, or the average or the largest over several points of the
//! normal; the values then taken to another subject (`surf2surf`) or an icosahedron, smoothed,
//! scaled, one frame kept, masked with a label, and written.
//!
//! FreeSurfer keeps a volume of the values of each step beside their sum, and a volume as large as the
//! source for the voxels it hit; the port adds each step in place and counts the voxels from their
//! places. The vertices (or the frames) are sampled on the run's threads (FreeSurfer: one).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{
    Defect, FS_1980, FS_1981, FS_1982, FS_1983, FS_1984, FS_1985, FS_1987, FS_1993,
};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::note_glibc07;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_core::prime::get_closest_prime_factor;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::{add, div, mul64, sub};
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_filter::conv::mri_gaussian_smooth;
use larmorx_freesurfer_filter::fmri::fmri_frame;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::identify::{
    MRI_ANALYZE_FILE, MRI_ANALYZE4D_FILE, MRI_VOLUME_TYPE_UNKNOWN, NIFTI1_FILE, NII_FILE,
};
use larmorx_freesurfer_io::label::{Label, label_read};
use larmorx_freesurfer_io::mriio::{
    mri_read_header, mri_read_type, mri_read_volume, mri_write_type,
};

use larmorx_freesurfer_mri::ctab::ctab_deep_copy;
use larmorx_freesurfer_mri::lta::{Lta, REGISTER_DAT};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, Mri, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::tkreg::{fix_tkreg, tkreg_mtx};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::curvfile::read_curvature_file;
use larmorx_freesurfer_surf::labelmap::read_ico_by_order;
use larmorx_freesurfer_surf::labelsurf::label_mark_surface;
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::resample::{Mapped, store, surf2surf_nnfr, values_of};
use larmorx_freesurfer_surf::surfsmooth::{fwhm2niters_subj, smooth_mri};
use larmorx_freesurfer_surf::valfile::write_values;
use larmorx_freesurfer_surf::vol2surf::{
    Along, Into, Place, ROUND, Sampler, Shift, TKREG, compute_qfwd, linear_places, sample,
    vsm_places,
};
use larmorx_freesurfer_volume::arith::Pair;
use larmorx_freesurfer_volume::combine::mri_dim_mismatch;
use larmorx_freesurfer_volume::frames::mri_randn;
use larmorx_freesurfer_volume::ltaops::{
    InvertInto, lta_change_type, lta_invert, lta_mri_is_source, lta_mri_is_target, lta_print,
};
use larmorx_freesurfer_volume::ltawrite::lta_read;
use larmorx_freesurfer_volume::mri2ops::mri_index_no;
use larmorx_freesurfer_volume::resize::mri_seq_change_type;
use larmorx_freesurfer_volume::voxops::mri_reshape;

use super::optimal::sample_array;
use super::options::{Options, check, dump, fail, parse, usage_exit};
use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mri_vol2surf";
/// `fname[2000]`, `tmpstr[2000]`.
const ROOM: usize = 2000;

/// `mri_vol2surf`'s entry point: its original arguments (without the program's name), the settings,
/// the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `mri_vol2surf`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = program::start(g, r, NAME, args)?;
    g.vg_is_equal_threshold = 10e-4;
    if args.is_empty() {
        return Err(usage_exit(r));
    }
    let mut env = r.env.clone();
    let mut o = parse(g, r, &mut env, &args)?;
    let mut own = Run {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
        dir: r.dir,
        lost: false,
    };
    let done = check(g, &mut own, &mut o).and_then(|()| {
        dump(&mut own, &o);
        whole(g, &mut own, &o)
    });
    let lost = own.lost;
    r.lost |= lost;
    done
}

fn six(x: f32) -> String {
    cfmt::g(f64::from(x), 6)
}

fn print_matrix(g: &mut Globals, r: &mut Run, m: &Matrix) {
    let mut text: Vec<u8> = Vec::new();
    matrix_print(g, Some(&mut text), &mut std::io::sink(), r.err, Some(m), 5);
    let _ = r.out.write_all(&text);
    let _ = r.out.flush();
}

/// A notice with the words of the run's mode.
fn note(g: &mut Globals, defect: &'static Defect, reproduced: &str, corrected: &str) {
    let text = if g.notices.reproduce() {
        reproduced
    } else {
        corrected
    };
    g.notices.add(defect, format!("{NAME}: {text}"));
}

/// `sprintf(fname, ...)`: FS-1987, a name of 2,000 bytes or more ends FreeSurfer (its checked
/// buffer); larmorx keeps the whole name by default.
fn fits(g: &mut Globals, r: &mut Run, name: String) -> Result<String, Fatal> {
    if name.len() < ROOM {
        return Ok(name);
    }
    g.notices.add(
        &FS_1987,
        format!(
            "{NAME}: a name of {} bytes, {ROOM} or more, does not fit FreeSurfer's buffer",
            name.len()
        ),
    );
    if g.notices.reproduce() {
        return Err(r.overflow());
    }
    Ok(name)
}

/// The subject's folder, the hemisphere and the target of the run.
struct Subject {
    dir: String,
    name: String,
    hemi: String,
    target: String,
}

/// The run after its options.
fn whole(g: &mut Globals, r: &mut Run, o: &Options) -> Result<(), Fatal> {
    let Some(sdir) = r.env.get("SUBJECTS_DIR") else {
        let _ = writeln!(r.err, "ERROR: SUBJECTS_DIR not defined in environment");
        return Err(Fatal::Exit(1));
    };
    let sdir = sdir.to_string_lossy().into_owned();
    let mut float2int = ROUND;
    if o.float2int >= 0 {
        if o.float2int != float2int {
            let _ = write!(
                r.out,
                "INFO: float2int on the command line ({}) overrides that \n      in the registration file ({float2int}).\n",
                o.float2int
            );
        }
        float2int = o.float2int;
    }
    let _ = writeln!(r.out, "INFO: float2int code = {float2int}");
    let mut src = source(g, r, o)?;
    let (mut reg, name) = registration(g, r, o, &sdir, &src)?;
    reg = moved(g, r, o, reg)?;
    if o.frame >= src.nframes {
        return Err(fail(
            r,
            &format!(
                "ERROR: frame = {}, input volume limits to < {}",
                o.frame, src.nframes
            ),
        ));
    }
    if o.fix_tkreg && float2int == TKREG {
        let _ = writeln!(r.out, "INFO: fixing tkregister matrix");
        let fixed = fix_tkreg(g, r.out, r.err, &src.vg, Some(&reg))?;
        let _ = writeln!(r.out, "-------- original matrix -----------");
        print_matrix(g, r, &reg);
        let _ = writeln!(r.out, "-------- fixed matrix -----------");
        if let Some(m) = fixed {
            print_matrix(g, r, &m);
            reg = m;
        }
        float2int = ROUND;
    }
    let _ = writeln!(r.out, "-------- original matrix -----------");
    print_matrix(g, r, &reg);
    let _ = writeln!(r.out, "-------- original matrix -----------");
    let vsm = match &o.vsm {
        None => None,
        Some(file) => {
            let _ = writeln!(r.out, "Reading vsm {file}");
            let Some(m) = mri_read_volume(g, r.out, r.err, r.env, r.dir, file)? else {
                return Err(fail(r, &format!("ERROR: could not read {file}")));
            };
            let bad = mri_dim_mismatch(&m, &src, false);
            if bad != 0 {
                return Err(fail(r, &format!("ERROR: vsm dimension mismatch {bad}")));
            }
            Some(m)
        }
    };
    if o.fwhm > 0.0 {
        let std = std_of(g, o.fwhm);
        let _ = writeln!(
            r.out,
            "INFO: smoothing volume at fwhm = {} mm (std = {})",
            six(o.fwhm),
            six(std)
        );
        mri_gaussian_smooth(g, r.out, r.err, Pair::Same(&mut src), f64::from(std), 1)?;
    }
    let s = Subject {
        dir: sdir,
        target: o.trg_subject.clone().unwrap_or_else(|| name.clone()),
        name,
        hemi: o.hemi.clone().unwrap_or_default(),
    };
    let mask = mask_label(g, r, o, &s)?;
    let mut sg = SurfGlobals::default();
    let mut surf = surface(g, r, &mut sg, o, &s)?;
    let _ = writeln!(r.out, "Mapping Source Volume onto Source Subject Surface");
    let _ = r.out.flush();
    let mut hits = Hits::default();
    let vals = if o.fractions.is_some() {
        optimal(g, r, o, &src, &reg, &surf)?
    } else {
        projected(
            g,
            r,
            o,
            &src,
            &reg,
            &surf,
            float2int,
            vsm.as_ref(),
            &mut hits,
        )?
    };
    drop(vsm);
    let _ = writeln!(r.out, "Done mapping volume to surface");
    let _ = r.out.flush();
    say_hits(g, r, o, &src, &hits)?;
    // (the volume itself is not needed any more: its colour table and its header are)
    src.chunk = None;
    let (mut vals, mut on) = if s.target != s.name {
        let (v, t) = to_target(g, r, &mut sg, o, &s, &vals, &mut surf)?;
        (v, Some(t))
    } else {
        (vals, None)
    };
    if o.surf_fwhm > 0.0 {
        let dir = r.dir;
        let n = fwhm2niters_subj(
            g,
            &mut sg,
            &mut r.io(),
            dir,
            f64::from(o.surf_fwhm),
            &s.target,
            &s.hemi,
            &o.surf,
        )?;
        if n == -1 {
            return Err(Fatal::Exit(1));
        }
        let _ = writeln!(
            r.out,
            "Surface smoothing by fwhm = {} (n={n})",
            six(o.surf_fwhm)
        );
        let _ = r.out.flush();
        smooth_mri(
            g,
            &mut r.io(),
            on.as_ref().unwrap_or(&surf),
            &mut vals,
            n,
            None,
        );
    }
    if o.scale != 0.0 {
        let _ = writeln!(r.out, "Rescaling output by {}", cfmt::g(o.scale, 6));
        times(&mut vals, o.scale);
    }
    if one_frame(g, o, vals.nframes) {
        match fmri_frame(g, r.out, r.err, &vals, o.frame, None)?.into_new() {
            Some(m) => vals = m,
            None => return Err(Fatal::Exit(1)),
        }
    }
    if let Some((file, area)) = &mask {
        let _ = writeln!(r.out, "Masking with {file}");
        let t = on.as_mut().unwrap_or(&mut surf);
        masked(g, r, file, area, t, &mut vals)?;
    }
    write(g, r, o, &src, vals, &mut surf, on, mask.as_ref())
}

/// `fwhm / sqrt(log(256.0))`.
fn std_of(g: &mut Globals, fwhm: f32) -> f32 {
    let libm = Libm::new(g.notices.mode());
    let std = (f64::from(fwhm) / libm.log(256.0).sqrt()) as f32;
    note_glibc07(g, &libm, "log");
    std
}

/// The source volume, as `float`: read, or noise or the voxels' numbers in its shape.
fn source(g: &mut Globals, r: &mut Run, o: &Options) -> Result<Mri, Fatal> {
    let name = o.src.as_deref().unwrap_or("");
    let code = o.src_type.code;
    if o.synth {
        let _ = writeln!(r.out, "Synthesizing, seed = {}", o.seed);
        g.drand48.srand48(o.seed);
    } else if o.synth_index {
        let _ = writeln!(r.out, "Synthesizing with index");
    }
    let read = |g: &mut Globals, r: &mut Run| -> Result<Mri, Fatal> {
        match mri_read_type(g, r.out, r.err, r.env, r.dir, name, code)? {
            Some(m) => Ok(m),
            None => Err(fail(
                r,
                &format!("ERROR: could not read {name} as type {code}"),
            )),
        }
    };
    let mut m = read(g, r)?;
    let mut done = None;
    if o.synth {
        let dims = [m.vg.width, m.vg.height, m.vg.depth, m.nframes];
        let Some(mut n) = mri_randn(g, r.out, r.err, dims, 0.0, 1.0, None)?.into_new() else {
            return Err(Fatal::Exit(1));
        };
        mri_copy_header(g, r.out, r.err, &m, Some(&mut n))?;
        n.mtype = MRI_FLOAT;
        done = Some(n);
    }
    if o.synth_index {
        if o.synth {
            let _ = writeln!(r.out, "Synthesizing with index");
        }
        done = mri_index_no(g, r.out, r.err, &m, None)?.into_new();
    }
    if let Some(m) = done {
        return Ok(m);
    }
    if m.mtype != MRI_FLOAT {
        let _ = writeln!(r.out, "INFO: changing type to float");
        match mri_seq_change_type(g, r.out, r.err, r.env, &mut m, MRI_FLOAT, 0.0, 0.0, 0)? {
            Some(f) => m = f,
            None => return Err(Fatal::Exit(1)),
        }
    }
    let _ = writeln!(r.out, "Done loading volume");
    Ok(m)
}

fn read_lta(g: &mut Globals, r: &mut Run, name: &str) -> Result<Lta, Fatal> {
    let mut io = GcaLtaIo { env: r.env };
    lta_read(g, r.out, r.err, r.dir, name, &mut io)?.ok_or(Fatal::Exit(1))
}

/// The registration (tkregister's, the surface's coordinates to the volume's) and the subject.
fn registration(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    sdir: &str,
    src: &Mri,
) -> Result<(Matrix, String), Fatal> {
    if let Some(subject) = &o.header_subject {
        let name = fits(g, r, format!("{sdir}/{subject}/mri/{}", o.ref_vol))?;
        let _ = write!(
            r.out,
            "Computing registration from header.\n  Using {name} as target reference.\n"
        );
        let header = mri_read_header(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &name,
            MRI_VOLUME_TYPE_UNKNOWN,
        )?
        .ok_or(Fatal::Exit(1))?;
        let m = tkreg_mtx(g, r.out, r.err, &header.vg, &src.vg, None)?;
        return Ok((m, subject.clone()));
    }
    let mut lta = read_lta(g, r, o.reg.as_deref().unwrap_or(""))?;
    let print = |g: &mut Globals, r: &mut Run, lta: &Lta| -> Result<(), Fatal> {
        let mut text = Vec::new();
        lta_print(g, r.err, &mut text, lta)?;
        let _ = r.out.write_all(&text);
        let _ = r.out.flush();
        Ok(())
    };
    if o.debug {
        print(g, r, &lta)?;
    }
    let mut subject = lta.subject.to_string_lossy();
    if let Some(u) = &o.subject_use {
        if *u != subject {
            let _ = writeln!(r.out, "INFO: overriding regsubject {subject} with {u}");
        }
        subject.clone_from(u);
    }
    if lta.xforms[0].src.valid != 0 && lta.xforms[0].dst.valid != 0 {
        let _ = writeln!(r.out, "Input reg is LTA");
        if lta_mri_is_target(g, r.err, &lta, src)? != 0 {
            let _ = writeln!(r.out, "Inverting LTA");
            lta_invert(g, r.out, r.err, InvertInto::Same(&mut lta))?;
        } else if lta_mri_is_source(g, r.err, &lta, src)? == 0 {
            let _ = write!(r.out, "\n\n");
            print(g, r, &lta)?;
            let _ = write!(r.out, "\n\n");
            return Err(fail(
                r,
                "ERROR: source volume is neither source nor target of the registration",
            ));
        }
        lta_change_type(g, r.out, r.err, r.env, &mut lta, REGISTER_DAT)?;
    } else {
        let _ = writeln!(r.out, "Input reg is register.dat");
        let s = &lta.xforms[0].src;
        let far = |a: f32, b: f32| f64::from(sub(a, b)).abs() > 0.001;
        if far(s.xsize, src.xsize) || far(s.zsize, src.zsize) {
            let _ = write!(
                r.out,
                "WARNING: the voxel resolution in the source volume ({},{},{}) differs \n         from that listed in the registration file ({},{},{})\n",
                six(src.xsize),
                six(src.ysize),
                six(src.zsize),
                six(s.xsize),
                six(s.ysize),
                six(s.zsize)
            );
            if o.fix_tkreg {
                return Err(fail(
                    r,
                    "ERROR: cannot fix tkreg matrix with resolution inconsistency",
                ));
            }
        }
    }
    match lta.xforms.into_iter().next().and_then(|x| x.m_l) {
        Some(m) => Ok((m, subject)),
        None => Err(Fatal::Exit(1)),
    }
}

/// `--rot` and `--trans`: the registration turned and moved.
fn moved(g: &mut Globals, r: &mut Run, o: &Options, mut reg: Matrix) -> Result<Matrix, Fatal> {
    let three = |v: [f64; 3]| v.map(|x| cfmt::f(x, 6)).join(" ");
    let first = |g: &mut Globals, r: &mut Run, what: &str, reg: &Matrix| {
        let _ = write!(
            r.out,
            "Applying {what} matrix (R=M*R)\nCurrent Reg Matrix is:\n"
        );
        print_matrix(g, r, reg);
    };
    if let Some((a, m)) = &o.rot {
        first(g, r, "rotation", &reg);
        let _ = write!(
            r.out,
            "  Angles (deg): {}\n  Angles (rad): {}\n  Rotation matrix:\n",
            three(a.map(|x| mul64(x, 180.0) / std::f64::consts::PI)),
            three(*a)
        );
        print_matrix(g, r, m);
        if let Some(x) = matrix_multiply(g, r.out, r.err, Some(m), Some(&reg), None)?.into_new() {
            reg = x;
        }
    }
    if let Some((t, m)) = &o.trans {
        first(g, r, "translation", &reg);
        let _ = write!(
            r.out,
            "  Trans (mm): {}\n  Translation matrix:\n",
            three(*t)
        );
        print_matrix(g, r, m);
        if let Some(x) = matrix_multiply(g, r.out, r.err, Some(m), Some(&reg), None)?.into_new() {
            reg = x;
        }
    }
    Ok(reg)
}

/// `--cortex` and `--mask`: the label of the vertices kept.
fn mask_label(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    s: &Subject,
) -> Result<Option<(String, Label)>, Fatal> {
    let name = if o.cortex {
        let n = format!("{}/{}/label/{}.cortex.label", s.dir, s.target, s.hemi);
        Some(fits(g, r, n)?)
    } else {
        o.mask.clone()
    };
    let Some(name) = name else {
        return Ok(None);
    };
    let _ = writeln!(r.out, "Loading label {name}");
    match label_read(g, r.env, r.out, r.err, r.dir, None, &name)? {
        Some(l) => Ok(Some((name, l))),
        None => {
            let m = format!("{}: could not load label file {name}", g.progname);
            log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
            Err(Fatal::Exit(1))
        }
    }
}

/// The subject's surface, with its thickness as `curv` when the sampling needs it.
fn surface(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    o: &Options,
    s: &Subject,
) -> Result<Mris, Fatal> {
    let dir = r.dir;
    let of = |what: &str| format!("{}/{}/surf/{}.{what}", s.dir, s.name, s.hemi);
    let name = fits(g, r, of(&o.surf))?;
    let _ = writeln!(r.out, "Reading surface {name}");
    // (`--projopt` looks at the neighbours of two and three links)
    let read = if o.fractions.is_some() {
        readwrite::read(g, sg, &mut r.io(), dir, &name, true)?
    } else {
        read_to_look(g, sg, &mut r.io(), dir, &name, true)?
    };
    let Some(mut surf) = read else {
        let m = format!("{}: could not read surface {name}", g.progname);
        log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        return Err(Fatal::Exit(1));
    };
    let _ = writeln!(r.out, "Done reading source surface");
    let _ = r.out.flush();
    if (o.proj_frac != 0.0 && !o.proj_dist) || o.fractions.is_some() {
        let name = fits(g, r, of(&o.thickness))?;
        let _ = writeln!(r.out, "Reading thickness {name}");
        let e = read_curvature_file(g, sg, &mut r.io(), dir, &mut surf, &name, None, None)?;
        if e != NO_ERROR {
            return Err(Fatal::Exit(1));
        }
        let _ = writeln!(r.out, "Done");
    }
    Ok(surf)
}

/// The voxels the vertices fell in (`SrcHitVol`), a place in the volume per vertex.
#[derive(Default)]
struct Hits(Vec<u32>);

impl Hits {
    fn take(&mut self, src: &Mri, places: &[Place]) {
        let (w, h) = (src.vg.width as u32, src.vg.height as u32);
        self.0.extend(places.iter().flatten().map(|(_, v)| {
            let [c, r, s] = v.map(|x| x as u32);
            (s * h + r) * w + c
        }));
    }
}

/// `--projopt`: the volume fractions read, the grey matter's intensity at each vertex.
fn optimal(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    src: &Mri,
    reg: &Matrix,
    surf: &Mris,
) -> Result<Mri, Fatal> {
    let stem = o.fractions.as_deref().unwrap_or("");
    let mut part = |g: &mut Globals, what: &str| -> Result<Mri, Fatal> {
        let name = format!("{stem}.{what}.mgz");
        let _ = writeln!(r.out, "reading {what} volume fraction from {name}");
        match mri_read_volume(g, r.out, r.err, r.env, r.dir, &name)? {
            Some(m) => Ok(m),
            None => {
                let m = format!("could not read {what} volume fraction from {name}");
                log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
                Err(Fatal::Exit(1))
            }
        }
    };
    let gm = part(g, "gm")?;
    let wm = part(g, "wm")?;
    let csf = part(g, "csf")?;
    let m = compute_qfwd(g, &mut r.io(), src, reg)?.ok_or(Fatal::Exit(1))?;
    sample_array(g, r, surf, src, &m, [&wm, &gm, &csf])
}

/// The volume's values at the points of the normals, averaged or the largest.
#[allow(clippy::too_many_arguments)]
fn projected(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    src: &Mri,
    reg: &Matrix,
    surf: &Mris,
    float2int: i32,
    vsm: Option<&Mri>,
    hits: &mut Hits,
) -> Result<Mri, Fatal> {
    let [lo, hi, step] = o.proj;
    let _ = writeln!(r.out, "Projecting {} {} {}", six(lo), six(hi), six(step));
    let points = points(g, r, o)?;
    // FS-1981: `MRIvol2surfVSM` takes 0 for a distance, 1 for a part of the thickness; the program
    // gives it the opposite
    let swap = o.use_new && points.iter().any(|&p| p != 0.0);
    if swap {
        note(
            g,
            &FS_1981,
            "with --use-new or --vsm --projfrac taken as millimetres and --projdist as a part of the thickness (0 where it is not read), as in FreeSurfer",
            "with --use-new or --vsm --projfrac and --projdist as without them (FreeSurfer takes each for the other)",
        );
    }
    let distance = o.proj_dist != (swap && g.notices.reproduce());
    let every = o.nvox.is_some() || o.hit_vol.is_some();
    let all_hits = every && points.len() > 1;
    if all_hits {
        note(
            g,
            &FS_1982,
            "--nvox and --srchit count the voxels of the last point of the normals only, as in FreeSurfer",
            "--nvox and --srchit count the voxels of every point of the normals (FreeSurfer: of the last one)",
        );
    }
    let mut sum = vec![0f32; surf.nvertices as usize * src.nframes.max(0) as usize];
    for (k, &p) in points.iter().enumerate() {
        let _ = writeln!(r.out, "{:2} {} {} {}", k + 1, six(p), six(lo), six(hi));
        let along = if distance {
            Along::Distance(p)
        } else {
            Along::Thickness(p)
        };
        let (places, sampler) = if o.use_new {
            let _ = writeln!(r.out, "using new");
            if o.vsm_lta.is_some() {
                let _ = writeln!(r.out, "using vsmreg");
            }
            let shift = vsm.map(|map| Shift {
                map,
                lta: o.vsm_lta.as_ref(),
                pedir: o.pedir,
            });
            let mut io = r.io();
            (
                vsm_places(g, &mut io, src, Some(reg), surf, along, shift.as_ref())?,
                Sampler::Vsm,
            )
        } else {
            let _ = writeln!(r.out, "using old");
            let mut io = r.io();
            (
                linear_places(g, &mut io, src, reg, surf, along, float2int)?,
                Sampler::Linear,
            )
        };
        let Some(places) = places else {
            return Err(fail(r, "ERROR: mapping volume to source"));
        };
        if !(all_hits && !g.notices.reproduce()) {
            hits.0.clear();
        }
        hits.take(src, &places);
        let how = match (k, o.proj_max) {
            (0, _) => Into::First,
            (_, false) => Into::Sum,
            (_, true) => Into::Largest,
        };
        sample(
            g,
            &mut r.io(),
            src,
            &places,
            o.interp,
            sampler,
            how,
            &mut sum,
        )?;
        if g.gdiag_no > 0 {
            watched(g, r, o, src, &places, sampler, &sum)?;
        }
        let _ = r.out.flush();
    }
    let mut m = mri_alloc_sequence(
        g,
        r.out,
        r.err,
        surf.nvertices,
        1,
        1,
        MRI_FLOAT,
        src.nframes,
    )?;
    mri_copy_header(g, r.out, r.err, src, Some(&mut m))?;
    (m.vg.xsize, m.vg.ysize, m.vg.zsize) = (1.0, 1.0, 1.0);
    if !o.proj_max {
        let by = 1.0 / points.len() as f64;
        for v in &mut sum {
            *v = mul64(f64::from(*v), by) as f32;
        }
    }
    store(&mut m, &sum);
    Ok(m)
}

/// The diagnostic vertex's value at this point and its sum (`P#@#`, `S#@#`).
fn watched(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    src: &Mri,
    places: &[Place],
    sampler: Sampler,
    sum: &[f32],
) -> Result<(), Fatal> {
    let v = g.gdiag_no;
    let Some(place) = places.get(v as usize..v as usize + 1) else {
        return Ok(());
    };
    let mut one = vec![0f32; src.nframes.max(0) as usize];
    g.gdiag_no = -1;
    let done = sample(
        g,
        &mut r.io(),
        src,
        place,
        o.interp,
        sampler,
        Into::First,
        &mut one,
    );
    g.gdiag_no = v;
    done?;
    let f = |x: f32| cfmt::f(f64::from(x), 6);
    if !o.use_new {
        let _ = writeln!(r.out, "P#@# {v} {}", f(one[0]));
    }
    let _ = writeln!(r.out, "S#@# {v} {}", f(sum[v as usize]));
    Ok(())
}

/// The points along the normal, `min`, `min + delta`, ... to `max`, in `float`. FS-1985: a step that
/// does not lead on (0, below 0) never ends in FreeSurfer: an error in both modes; no point (`min`
/// above `max`) crashes it.
fn points(g: &mut Globals, r: &mut Run, o: &Options) -> Result<Vec<f32>, Fatal> {
    let [lo, hi, step] = o.proj;
    let mut v = Vec::new();
    let mut p = lo;
    while p <= hi {
        v.push(p);
        let next = add(p, step);
        if next <= p {
            g.notices.add(
                &FS_1985,
                format!(
                    "{NAME}: a step of {} along the normal: FreeSurfer never ends",
                    six(step)
                ),
            );
            let _ = writeln!(
                r.err,
                "{NAME}: the step along the normal must be above 0, not {}",
                six(step)
            );
            return Err(Fatal::Exit(1));
        }
        p = next;
    }
    if v.is_empty() {
        g.notices.add(
            &FS_1985,
            format!(
                "{NAME}: no point along the normal from {} to {}: FreeSurfer crashes (status 139)",
                six(lo),
                six(hi)
            ),
        );
        if g.notices.reproduce() {
            return Err(r.crash());
        }
        let _ = writeln!(
            r.err,
            "{NAME}: no point along the normal from {} to {}",
            six(lo),
            six(hi)
        );
        return Err(Fatal::Exit(1));
    }
    Ok(v)
}

/// The number of voxels hit, on standard output and in `--nvox`'s file; `--srchit`'s volume.
fn say_hits(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    src: &Mri,
    hits: &Hits,
) -> Result<(), Fatal> {
    let mut at = hits.0.clone();
    at.sort_unstable();
    at.dedup();
    let _ = writeln!(r.out, "Number of source voxels hit = {}", at.len());
    if let Some(name) = &o.nvox
        && std::fs::write(resolve(r.dir, name), format!("{}\n", at.len())).is_err()
    {
        let _ = writeln!(r.out, "ERROR: could not open nvox file {name}");
    }
    if let Some(name) = &o.hit_vol {
        let _ = writeln!(r.out, "Saving src hit volume.");
        let (w, h, d) = (src.vg.width, src.vg.height, src.vg.depth);
        let mut m = mri_alloc_sequence(g, r.out, r.err, w, h, d, MRI_FLOAT, 1)?;
        mri_copy_header(g, r.out, r.err, src, Some(&mut m))?;
        let mut n = vec![0f32; w as usize * h as usize * d as usize];
        for &k in &hits.0 {
            n[k as usize] += 1.0;
        }
        store(&mut m, &n);
        write_type(g, r, &mut m, name, o.hit_type.code)?;
    }
    Ok(())
}

fn write_type(
    g: &mut Globals,
    r: &mut Run,
    m: &mut Mri,
    name: &str,
    code: i32,
) -> Result<i32, Fatal> {
    mri_write_type(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        m,
        name,
        code,
        MGZ_INTENT_UNKNOWN,
    )
}

/// The values taken to the target subject's (or the icosahedron's) vertices: the values there and the
/// target's surface.
fn to_target(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    o: &Options,
    s: &Subject,
    vals: &Mri,
    surf: &mut Mris,
) -> Result<(Mri, Mris), Fatal> {
    let dir = r.dir;
    let of = |who: &str| format!("{}/{who}/surf/{}.{}", s.dir, s.hemi, o.surf_reg);
    let name = fits(g, r, of(&s.name))?;
    let _ = writeln!(r.out, "Reading source surface registration \n  {name}");
    let Some(from) = read_to_look(g, sg, &mut r.io(), dir, &name, true)? else {
        return Err(fail(r, &format!("ERROR: reading {name}")));
    };
    let _ = writeln!(r.out, "Done loading source registration surface");
    let _ = r.out.flush();
    let to = if s.target == "ico" {
        let _ = r.out.flush();
        let _ = writeln!(
            r.out,
            "Reading icosahedron, order = {}, radius = 100",
            o.ico_order
        );
        match read_ico_by_order(g, sg, &mut r.io(), dir, o.ico_order, 100.0)? {
            Some(m) => m,
            None => return Err(fail(r, "ERROR reading icosahedron")),
        }
    } else {
        let name = fits(g, r, of(&s.target))?;
        let _ = writeln!(r.out, "Reading target registration \n   {name}");
        match read_to_look(g, sg, &mut r.io(), dir, &name, true)? {
            Some(m) => m,
            None => return Err(fail(r, &format!("ERROR: could not read {name}"))),
        }
    };
    let _ = write!(
        r.out,
        "Done loading target registration surface\nMapping Surfaces ({} -> {})\n",
        s.name, s.target
    );
    let _ = r.out.flush();
    let back = o.map_method == "nnfr";
    let mapped = surf2surf_nnfr(
        g,
        &mut r.io(),
        dir,
        vals,
        &from,
        &to,
        back,
        o.use_hash,
        false,
        None,
    )?;
    let Some(m) = mapped else {
        return Err(fail(r, "ERROR: mapping surfaces"));
    };
    let _ = writeln!(r.out, "Done mapping surfaces");
    let _ = r.out.flush();
    say_mapping(r, &m, from.nvertices, to.nvertices);
    if let Some(name) = &o.src_hits {
        save_hits(g, r, surf, &m.src_hits, name)?;
    }
    let mut to = to;
    if let Some(name) = &o.trg_hits {
        note(
            g,
            &FS_1983,
            "--trghits: FreeSurfer reads a surface it does not have yet and crashes (status 139)",
            "--trghits written (FreeSurfer crashes)",
        );
        if g.notices.reproduce() {
            return Err(r.crash());
        }
        save_hits(g, r, &mut to, &m.trg_hits, name)?;
    }
    Ok((m.values, to))
}

/// How many vertices were mapped once, never, more than once.
fn say_mapping(r: &mut Run, m: &Mapped, n_src: i32, n_trg: i32) {
    let count = |hits: &Mri| {
        let (mut once, mut lost, mut more) = (0i32, 0i32, 0f32);
        for v in values_of(hits) {
            match v as i32 {
                1 => once += 1,
                0 => lost += 1,
                n => more = add(more, n as f32),
            }
        }
        (once, lost, more)
    };
    let mean = |more: f32, n: i32| if n > 0 { div(more, n as f32) } else { 0.0 };
    let (once, lost, more) = count(&m.src_hits);
    let multi = n_src - once;
    let _ = writeln!(
        r.out,
        "nSrc121 = {once:5}, nSrcLost = {lost:5}, nSrcMulti = {multi:5}, MnSrcMultiHits = {}",
        six(mean(more, multi))
    );
    let (once, _, more) = count(&m.trg_hits);
    let multi = n_trg - once;
    let _ = writeln!(
        r.out,
        "nTrg121 = {once:5}, nTrgMulti = {multi:5}, MnTrgMultiHits = {}",
        six(mean(more, multi))
    );
}

/// A count per vertex as a paint file (`MRISwriteValues`).
fn save_hits(
    g: &mut Globals,
    r: &mut Run,
    surf: &mut Mris,
    hits: &Mri,
    name: &str,
) -> Result<(), Fatal> {
    for (k, v) in values_of(hits).into_iter().enumerate() {
        surf.vertex_mut(k).val = v;
    }
    let dir = r.dir;
    write_values(g, &mut r.io(), dir, surf, name)?;
    Ok(())
}

/// `MRImultiplyConst(m, by, m)` of the values.
fn times(m: &mut Mri, by: f64) {
    let v: Vec<f32> = values_of(m)
        .into_iter()
        .map(|v| mul64(f64::from(v), by) as f32)
        .collect();
    store(m, &v);
}

/// Whether one frame is kept: FS-1980, `--frame 0` keeps every frame in FreeSurfer.
fn one_frame(g: &mut Globals, o: &Options, frames: i32) -> bool {
    if o.frame > 0 {
        return true;
    }
    if o.frame < 0 || frames <= 1 || o.out_type.is_paint() {
        return false;
    }
    note(
        g,
        &FS_1980,
        "--frame 0 keeps every frame, as in FreeSurfer",
        "--frame 0 keeps the first frame (FreeSurfer: every frame)",
    );
    !g.notices.reproduce()
}

/// The values outside the label set to 0. FS-1993: FreeSurfer stops at the label's first vertex the
/// surface does not have, and takes the rest of the label for outside.
fn masked(
    g: &mut Globals,
    r: &mut Run,
    file: &str,
    area: &Label,
    surf: &mut Mris,
    vals: &mut Mri,
) -> Result<(), Fatal> {
    let n = surf.nvertices as usize;
    for k in 0..n {
        surf.vertex_mut(k).marked = 0;
    }
    if label_mark_surface(&mut r.io(), area, surf) != NO_ERROR {
        note(
            g,
            &FS_1993,
            "the mask's label has a vertex the surface does not have: the rest of the label taken for outside, as in FreeSurfer",
            "the mask's label has a vertex the surface does not have: an error (FreeSurfer takes the rest of the label for outside)",
        );
        if !g.notices.reproduce() {
            let _ = writeln!(
                r.err,
                "{NAME}: the label {file} is not of this surface of {n} vertices"
            );
            return Err(Fatal::Exit(1));
        }
    }
    let mut v = values_of(vals);
    for frame in v.chunks_exact_mut(n) {
        for (k, v) in frame.iter_mut().enumerate() {
            if surf.vertex(k).marked == 0 {
                *v = 0.0;
            }
        }
    }
    store(vals, &v);
    Ok(())
}

/// The output: a paint file of the first frame, or the values in the output's format, reshaped when
/// asked.
#[allow(clippy::too_many_arguments)]
fn write(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    src: &Mri,
    mut vals: Mri,
    surf: &mut Mris,
    mut on: Option<Mris>,
    mask: Option<&(String, Label)>,
) -> Result<(), Fatal> {
    let name = o.out.as_deref().unwrap_or("");
    let done = |r: &mut Run| {
        let _ = writeln!(r.out, "mri_vol2surf done");
    };
    if o.out_type.is_paint() {
        let v = values_of(&vals);
        let t = on.as_mut().unwrap_or(&mut *surf);
        for (k, v) in v.iter().take(t.nvertices as usize).enumerate() {
            t.vertex_mut(k).val = *v;
        }
        if let Some((_, area)) = mask {
            // (`LabelMaskSurface` on the source's surface: only its messages matter)
            let _ = label_mark_surface(&mut r.io(), area, surf);
        }
        let t = on.as_ref().unwrap_or(surf);
        let dir = r.dir;
        write_values(g, &mut r.io(), dir, t, name)?;
        done(r);
        return Ok(());
    }
    let width = vals.vg.width;
    if o.reshape {
        let mut factor = o.reshape_factor;
        if factor == 0 && on.is_some() && o.trg_subject.as_deref() == Some("ico") {
            factor = 6;
        }
        if factor == 0 {
            let flat = [MRI_ANALYZE4D_FILE, MRI_ANALYZE_FILE, NIFTI1_FILE, NII_FILE]
                .contains(&o.out_type.code);
            let (near, less) = if flat {
                (32768, true)
            } else {
                (o.reshape_target, false)
            };
            factor = get_closest_prime_factor(g, r.out, width, near, less).unwrap_or(width);
        }
        if factor != width {
            let _ = writeln!(r.out, "Reshaping {factor} (nvertices = {width})");
            let shape = [width.wrapping_div(factor), 1, factor, vals.nframes];
            match mri_reshape(g, r.out, r.err, &mut vals, shape)? {
                Some(m) => vals = m,
                None => return Err(fail(r, "ERROR: mri_reshape could not alloc")),
            }
        } else {
            let _ = writeln!(r.out, "INFO: nvertices is prime, cannot reshape");
        }
    }
    if o.reshape3d {
        let n = match &on {
            Some(t) => t.nvertices,
            None => {
                note(
                    g,
                    &FS_1984,
                    "--reshape3d without another target subject: FreeSurfer reads a surface it does not have and crashes (status 139)",
                    "--reshape3d of the subject's own vertices (FreeSurfer crashes without another target subject)",
                );
                if g.notices.reproduce() {
                    return Err(r.crash());
                }
                surf.nvertices
            }
        };
        if n != 163_842 {
            return Err(fail(
                r,
                "ERROR: subject must have 163842 vertices to 3d reshape",
            ));
        }
        let _ = writeln!(r.out, "Reshape 3d");
        let shape = [42, 47, 83, vals.nframes];
        match mri_reshape(g, r.out, r.err, &mut vals, shape)? {
            Some(m) => vals = m,
            None => return Err(fail(r, "ERROR: mri_reshape could not alloc")),
        }
    }
    let _ = write!(
        r.out,
        "Writing to {name}\nDim: {} {} {}\n",
        vals.vg.width, vals.vg.height, vals.vg.depth
    );
    if let Some(ct) = &src.ct {
        let _ = writeln!(r.out, "Copying color table to the output");
        vals.ct = ctab_deep_copy(g, r.err, Some(ct));
    }
    if write_type(g, r, &mut vals, name, o.out_type.code)? != 0 {
        return Err(fail(r, &format!("ERROR: saving {name}")));
    }
    done(r);
    Ok(())
}
