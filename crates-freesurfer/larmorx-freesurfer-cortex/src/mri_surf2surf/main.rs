// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_surf2surf`'s program (`mri_surf2surf/mri_surf2surf.cpp` 466-1204, 2357-2450, 2921-3035): the entry
//! point [`run`] (registered as `mri_surf2surf` in the crate's `PROGRAMS`), [`main`], the source's values,
//! the mapping, the smoothing and the output; the command line is [`super::options`].
//!
//! The source's registration surface (`sphere.reg`, or an icosahedron for the subject `ico`) is read, then
//! the values: a curvature file, a `.w` file, any volume `mri_convert` reads (one value per vertex and
//! frame), or what a surface of the source subject holds (positions, moved by a registration or the
//! Talairach transform or projected along the normals; normals; areas; an annotation; a patch's rip
//! flags). They are multiplied, replaced by noise or ones, smoothed or masked; taken to the target's
//! registration surface when it is another one (fs.surf's `resample`); smoothed or masked again; and
//! written as a volume, a curvature or `.w` file, a surface with those positions, an annotation or a
//! patch. With `--reg` and `--rms` (`bbregister`'s call) only the root mean square of the moved positions
//! is written.
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-mri-surf2surf.md`): FS-1911 to FS-1924.

use std::fmt::Write as _;
use std::io::Write;

use larmorx_core::defects::{
    FS_1912, FS_1916, FS_1917, FS_1918, FS_1919, FS_1920, FS_1921, FS_1922, FS_1923, FS_1924,
};
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::matrix_ops::{matrix_determinant, matrix_print, matrix_subtract};
use larmorx_freesurfer_core::pdf::pdf_tod_seed;
use larmorx_freesurfer_core::prime::get_closest_prime_factor;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_core::version::handle_version_option;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::identify::{
    MRI_VOLUME_TYPE_UNKNOWN, id_extension_from_name, id_stem_from_name, string_to_type,
};
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_io::mriio::{
    mri_read_header, mri_read_type, mri_read_volume, mri_write, mri_write_type,
};
use larmorx_freesurfer_io::selxavgio::{
    SxaDat, is_sxa_volume, ld_sxadat_from_stem, sv_sxadat_by_stem, sxa_framepower,
};
use larmorx_freesurfer_mri::ctab::{ColorTable, ctab_deep_copy};
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_FLOAT, Mri, mri_alloc_header};
use larmorx_freesurfer_mri::vol_geom::VolGeom;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::annot::{read_annotation, seg2annot, write_annotation};
use larmorx_freesurfer_surf::coords::{matrix_multiply, reverse_face_order, set_xyz};
use larmorx_freesurfer_surf::curvfile::{read_curvature_file, write_curvature};
use larmorx_freesurfer_surf::dist::free_dists_but_not_orig;
use larmorx_freesurfer_surf::labelmap::read_ico_by_order;
use larmorx_freesurfer_surf::labelsurf::mris_label2mask;
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::patchread::read_patch;
use larmorx_freesurfer_surf::props8::update_surface;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::resample::{
    Mapped, annot_index2seg, apply_reg, ico_order_from_nvtxs, surf2surf_nnfr,
};
use larmorx_freesurfer_surf::surfmri::{copy_mri, copy_mris};
use larmorx_freesurfer_surf::surfsmooth::{
    fwhm_per_std, fwhm2niters_subj, gaussian_smooth, smooth_mri,
};
use larmorx_freesurfer_surf::valfile::{read_values, write_patch, write_values};
use larmorx_freesurfer_surf::valrest::{dilate_ripped, set_rip_in_faces_with_ripped_vertices};
use larmorx_freesurfer_volume::arith::{Pair, mri_copy_frame, mri_scalar_mul};
use larmorx_freesurfer_volume::frames::{mri_const, mri_randn};
use larmorx_freesurfer_volume::ltaapply::devolve_xfm;
use larmorx_freesurfer_volume::mriset::mri_mask;
use larmorx_freesurfer_volume::resize::mri_seq_change_type;
use larmorx_freesurfer_volume::vgeom::get_vol_geom;
use larmorx_freesurfer_volume::voxops::{mri_frame_binarize, mri_framepower, mri_reshape};
use larmorx_freesurfer_volumes::mri_label2vol::surface::{proj_norm_dist, proj_norm_frac_thick};

use super::options::{self, Options, SurfSrc};
use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it (`bbregister` runs it by name).
pub const NAME: &str = "mri_surf2surf";

/// `IcoRadius`.
const ICO_RADIUS: f32 = 100.0;
/// The vertices of the icosahedron of order 7.
const ICO7: i32 = 163_842;
/// `MRISgaussianSmooth`'s truncation, in standard deviations.
const TRUNC: f64 = 3.5;

/// `mri_surf2surf`'s entry point: its original arguments (without the program's name), the settings, the
/// two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// A message on standard output and status 1.
pub fn stop(r: &mut Run, message: &str) -> Fatal {
    let _ = writeln!(r.out, "{message}");
    Fatal::Exit(1)
}

/// `MRISread`.
pub fn read_surface(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    name: &str,
) -> Result<Option<Mris>, Fatal> {
    let dir = r.dir;
    readwrite::read(g, sg, &mut r.io(), dir, name, true)
}

/// `MRISread` for a surface whose positions, normals, faces and neighbours alone are used (fs.surf's `look`),
/// or with `whole` everything, its metric properties computed again as FreeSurfer does (the same values).
fn read_registration(
    g: &mut Globals,
    r: &mut Run,
    sg: &mut SurfGlobals,
    name: &str,
    whole: bool,
) -> Result<Option<Mris>, Fatal> {
    if whole {
        return read_surface(g, r, sg, name);
    }
    let dir = r.dir;
    read_to_look(g, sg, &mut r.io(), dir, name, true)
}

/// A writer's answer that FreeSurfer does not look at (FS-1917): by default an error.
pub fn written(g: &mut Globals, r: &mut Run, status: i32, name: &str) -> Result<(), Fatal> {
    if status == NO_ERROR {
        return Ok(());
    }
    g.notices.add(
        &FS_1917,
        format!("{NAME}: {name} could not be written (FreeSurfer ends with status 0)"),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    Err(stop(r, &format!("ERROR: writing {name}")))
}

/// `MatrixPrint(stdout, m)`.
fn print_matrix(g: &mut Globals, r: &mut Run, m: Option<&Matrix>) {
    let mut text: Vec<u8> = Vec::new();
    let mut none: Vec<u8> = Vec::new();
    matrix_print(g, Some(&mut text), &mut none, r.err, m, 5);
    let _ = r.out.write_all(&text);
    let _ = r.out.flush();
}

/// The program's state: the settings, its environment (`--sd` changes it) and the surface library's
/// globals.
struct Program {
    o: Options,
    env: Environment,
    sg: SurfGlobals,
    /// `SUBJECTS_DIR` and `FREESURFER_HOME`.
    sd: String,
    home: String,
    /// The registration surfaces read with everything `MRISread` computes: `--conv` needs the vertices'
    /// distances, the pairs' file (`FS_MRISAPPLYREG_STVPAIR`) the positions it keeps beside.
    whole: bool,
}

/// The source's values and what comes with them.
struct Source {
    vals: Mri,
    /// The annotation's colour table (`ctab`).
    ctab: Option<ColorTable>,
    /// The volume's own (`srcctab`).
    srcctab: Option<ColorTable>,
    /// `selxavg`'s header and the frames' powers.
    sxa: Option<(SxaDat, Vec<f32>)>,
    /// `RevFaceOrder`.
    reverse_faces: bool,
}

fn text(o: &Option<String>) -> &str {
    o.as_deref().unwrap_or("(null)")
}

/// `mri_surf2surf.cpp`'s `main`: `args` are the original arguments.
fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, left) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && left.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    let mut env = r.env.clone();
    env.set("FS_MRIMASK_ALLOW_DIFF_GEOM", "0");
    g.progname = left[0].clone();
    diag_init(g, r.env, r.out);
    if left.len() == 1 {
        options::print_usage(r);
        return Err(Fatal::Exit(1));
    }
    let var = |r: &mut Run, name: &str| match r.env.get(name) {
        Some(v) => Ok(v.to_string_lossy().into_owned()),
        None => {
            let _ = writeln!(r.err, "ERROR: {name} not defined in environment");
            Err(Fatal::Exit(1))
        }
    };
    var(r, "SUBJECTS_DIR")?;
    // (by default FreeSurfer's folder is asked for only where one of its icosahedra is read: FS-2023)
    let home = match r.env.get("FREESURFER_HOME") {
        None if !g.notices.reproduce() => String::new(),
        _ => var(r, "FREESURFER_HOME")?,
    };
    let mut sg = SurfGlobals::default();
    let mut o = options::parse(g, r, &mut env, &mut sg, &left[1..])?;
    options::check(g, r, &env, &mut o)?;
    options::dump(g, r, &env, &o, &left);
    let sd = env
        .get("SUBJECTS_DIR")
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_default();
    let whole = o.conv || (o.new_method && env.get("FS_MRISAPPLYREG_STVPAIR").is_some());
    let mut p = Program {
        o,
        env,
        sg,
        sd,
        home,
        whole,
    };
    // (the rest of the run sees `--sd`'s folder)
    let env = p.env.clone();
    let mut inner = Run {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
        dir: r.dir,
        lost: false,
    };
    let done = rest(g, &mut inner, &mut p);
    r.lost = inner.lost;
    done
}

/// The program after its settings.
fn rest(g: &mut Globals, r: &mut Run, p: &mut Program) -> Result<(), Fatal> {
    let mut trg_vol = None;
    if let Some(name) = p.o.trg_surf_vol.clone() {
        let m = mri_read_header(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            &name,
            MRI_VOLUME_TYPE_UNKNOWN,
        )?;
        trg_vol = Some(m.ok_or(Fatal::Exit(1))?.vg.clone());
    }
    let mut src_reg = source_registration(g, r, p)?;
    if p.whole {
        compute_metric_properties(g, &mut p.sg, &mut r.io(), &mut src_reg)?;
    }
    let _ = writeln!(r.out, "Loading source data");
    let mut s = source_values(g, r, p, &mut src_reg)?;
    prepare(g, r, p, &src_reg, &mut s)?;
    let subject = text(&p.o.srcsubject).to_owned();
    let hemi = text(&p.o.srchemi).to_owned();
    let steps = smoothing_steps(g, r, p, true, &subject, &hemi)?;
    let mut mask = source_mask(g, r, p, &src_reg)?;
    if p.o.prune && steps > 0 {
        mask = prune(g, r, p, "input", mask, &s.vals)?;
    }
    smooth(g, r, p, &mut src_reg, &mut s.vals, steps, mask, true)?;

    let o = &p.o;
    if o.trghemi.is_none() {
        // FS-1913: strcmp(srchemi, NULL)
        return Err(r.crash());
    }
    let other = o.srcsubject != o.trgsubject
        || o.srchemi != o.trghemi
        || o.srcsurfreg != o.trgsurfreg
        || (text(&o.srcsubject) == "ico" && o.src_ico_order != o.trg_ico_order);
    // (the source's values, when they are the target's too, stay in `vals` alone)
    let (mut vals, src_vals) = if other {
        (None, Some(s.vals))
    } else {
        let _ = writeln!(r.out, "INFO: trgsubject = srcsubject");
        (Some(s.vals), None)
    };
    let mut trg_reg = None;
    if let Some(v) = &src_vals {
        let (t, m) = map(g, r, p, v, &mut src_reg)?;
        trg_reg = Some(t);
        vals = Some(m);
    }
    let mut vals = vals.expect("the target's values");
    let trg = trg_reg.as_mut().unwrap_or(&mut src_reg);

    let subject = text(&p.o.trgsubject).to_owned();
    let hemi = text(&p.o.trghemi).to_owned();
    let steps = smoothing_steps(g, r, p, false, &subject, &hemi)?;
    let mut mask = target_mask(g, r, p, trg)?;
    if p.o.prune && steps > 0 {
        // FS-1921: FreeSurfer prunes with the source's values
        let mut by = &vals;
        if let Some(v) = &src_vals {
            g.notices.add(
                &FS_1921,
                format!("{NAME}: --prune before the output's smoothing: FreeSurfer takes the source's values for the target's vertices"),
            );
            if g.notices.reproduce() {
                by = v;
            }
        }
        mask = prune(g, r, p, "output", mask, by)?;
    }
    smooth(g, r, p, trg, &mut vals, steps, mask, false)?;
    drop(src_vals);
    if let Some((_, power)) = &s.sxa {
        let _ = writeln!(r.out, "INFO: Readjusting Frame Power");
        let _ = r.out.flush();
        let back: Vec<f32> = power.iter().map(|&x| (1.0 / f64::from(x)) as f32).collect();
        mri_framepower(g, r.err, &mut vals, &back)?;
    }
    if let Some((sxa, _)) = &mut s.sxa {
        sxa.nrows = 1;
        sxa.ncols = vals.vg.width;
    }
    if let Some(name) = p.o.trg_dump.clone() {
        let _ = writeln!(r.out, "Dumping output to {name}");
        dump_surf(g, r, &name, trg, &vals)?;
    }
    save(
        g,
        r,
        p,
        trg,
        vals,
        &s.ctab,
        &s.srcctab,
        &s.sxa,
        s.reverse_faces,
        trg_vol,
        other,
    )
}

/// The icosahedron `order` with a radius of 100; its file's name.
fn icosahedron(
    g: &mut Globals,
    r: &mut Run,
    p: &mut Program,
    order: i32,
) -> Result<(Option<Mris>, String), Fatal> {
    let dir = r.dir;
    let s = read_ico_by_order(g, &mut p.sg, &mut r.io(), dir, order, ICO_RADIUS)?;
    Ok((s, format!("{}/lib/bem/ic{order}.tri", p.home)))
}

/// A registration surface that could not be read: `ErrorExit`.
fn no_surface(g: &mut Globals, r: &mut Run, name: &str) -> Fatal {
    let m = format!("{}: could not read surface {name}", g.progname);
    match log::error_exit(g, r.err, ERROR_NOFILE, &m) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// The source's registration surface.
fn source_registration(g: &mut Globals, r: &mut Run, p: &mut Program) -> Result<Mris, Fatal> {
    if text(&p.o.srcsubject) == "ico" {
        if p.o.src_ico_order == -1 {
            p.o.src_ico_order = ico_order_of(g, r, p)?;
        }
        let (s, name) = icosahedron(g, r, p, p.o.src_ico_order)?;
        let _ = writeln!(r.out, "Source Ico Order = {}", p.o.src_ico_order);
        return s.ok_or_else(|| no_surface(g, r, &name));
    }
    let o = &p.o;
    let (subject, hemi) = (text(&o.srcsubject), text(&o.srchemi));
    let reg = text(&o.srcsurfreg);
    let name = if o.dual_hemi {
        format!("{}/{subject}/surf/{hemi}.{}.{reg}", p.sd, text(&o.trghemi))
    } else {
        format!("{}/{subject}/surf/{hemi}.{reg}", p.sd)
    };
    if o.trghemi.is_none() {
        // FS-1913: strcmp(srchemi, NULL)
        return Err(r.crash());
    }
    let _ = writeln!(r.out, "Reading source surface reg {name}");
    let s = read_registration(g, r, &mut p.sg, &name, p.whole)?;
    let s = s.ok_or_else(|| no_surface(g, r, &name))?;
    let k = p.o.cavtx;
    if k > 0 && k < s.nvertices {
        let v = s.vertex(k as usize);
        let gf = |x: f32| format_double("%g", f64::from(x)).unwrap_or_default();
        let _ = writeln!(
            r.out,
            "cavtx = {k}, srcsurfregfile: {}, {}, {}",
            gf(v.x),
            gf(v.y),
            gf(v.z)
        );
    }
    Ok(s)
}

/// `GetICOOrderFromValFile` and `GetNVtxsFromValFile`: the icosahedron whose vertex count the source's
/// file has.
fn ico_order_of(g: &mut Globals, r: &mut Run, p: &Program) -> Result<i32, Fatal> {
    let Some(name) = p.o.srcval.clone() else {
        g.notices.add(
            &FS_1918,
            format!("{NAME}: the source subject ico without a values file: FreeSurfer crashes looking for its order"),
        );
        if g.notices.reproduce() {
            return Err(r.crash());
        }
        return Err(stop(
            r,
            "ERROR: the source subject ico needs --srcicoorder without --sval",
        ));
    };
    let kind = p.o.srctypestring.clone();
    let _ = writeln!(r.out, "GetNVtxs: {name} {kind}");
    let n = match kind.as_str() {
        "curv" => return Err(stop(r, "ERROR: cannot get nvertices from curv format")),
        "paint" | "w" => nvtxs_of_w_file(g, r, &name)?,
        _ => {
            let t = string_to_type(g, &kind);
            let m = mri_read_header(g, r.out, r.err, r.env, r.dir, &name, t)?;
            let m = m.ok_or(Fatal::Exit(1))?;
            m.vg.width
                .wrapping_mul(m.vg.height)
                .wrapping_mul(m.vg.depth)
        }
    };
    let order = ico_order_from_nvtxs(r.err, n);
    if order < 0 {
        return Err(stop(
            r,
            &format!("ERROR: number of vertices = {n}, does not mach ico"),
        ));
    }
    Ok(order)
}

/// `GetNVtxsFromWFile`: one more than the last vertex a `.w` file names.
fn nvtxs_of_w_file(g: &mut Globals, r: &mut Run, name: &str) -> Result<i32, Fatal> {
    let Ok(b) = std::fs::read(resolve(r.dir, name)) else {
        let _ = writeln!(
            r.out,
            "ERROR: Progname: GetNVtxsFromWFile():\nCould not open {name}\n({}/mri_surf2surf/mri_surf2surf.cpp,2367,Mar 14 2026)",
            larmorx_freesurfer_core::diag::BUILD_ROOT
        );
        return Err(Fatal::Exit(1));
    };
    let int3 = |at: usize| {
        b.get(at..at + 3)
            .map(|x| i32::from(x[0]) << 16 | i32::from(x[1]) << 8 | i32::from(x[2]))
    };
    let last = int3(2)
        .filter(|&n| n > 0)
        .and_then(|n| int3(5 + 7 * (n as usize - 1)));
    match last {
        Some(v) => Ok(v + 1),
        None => {
            g.notices.add(
                &FS_1918,
                format!("{NAME}: {name} holds no vertex, or fewer than it says (FreeSurfer reads before its table or past the file's end)"),
            );
            if g.notices.reproduce() && int3(2) == Some(0) {
                // (the memory before an empty table, 0 where it was seen)
                return Ok(1);
            }
            Err(stop(r, &format!("ERROR: {name} is not a whole .w file")))
        }
    }
}

/// The volume, or an error when the library gave none.
fn need<T>(r: &mut Run, m: Option<T>, name: &str) -> Result<T, Fatal> {
    m.ok_or_else(|| {
        let _ = writeln!(r.err, "ERROR loading source values from {name}");
        Fatal::Exit(1)
    })
}

/// The source's values (the first half of `main`'s "load the source data").
fn source_values(
    g: &mut Globals,
    r: &mut Run,
    p: &mut Program,
    reg: &mut Mris,
) -> Result<Source, Fatal> {
    let o = p.o.clone();
    let mut s = Source {
        // (replaced below)
        vals: mri_alloc_header(g, r.out, r.err, 1, 1, 1, MRI_FLOAT, 1)?,
        ctab: None,
        srcctab: None,
        sxa: None,
        reverse_faces: false,
    };
    let dir = r.dir;
    let val = text(&o.srcval).to_owned();
    if o.srctypestring == "curv" {
        let name = if resolve(dir, &val).is_file() {
            val
        } else {
            format!(
                "{}/{}/surf/{}.{val}",
                p.sd,
                text(&o.srcsubject),
                text(&o.srchemi)
            )
        };
        let _ = writeln!(r.out, "Reading curvature file {name}");
        if read_curvature_file(g, &mut p.sg, &mut r.io(), dir, reg, &name, None, None)? != 0 {
            return Err(stop(r, "ERROR: reading curvature file"));
        }
        s.vals = copy_mris(g, &mut r.io(), None, reg, 0, "curv")?.unwrap_new();
    } else if o.srctypestring == "paint" || o.srctypestring == "w" {
        let status = read_values(g, &p.sg, &mut r.io(), dir, reg, &val)?;
        if status != NO_ERROR {
            g.notices.add(
                &FS_1916,
                format!("{NAME}: {val} could not be read: FreeSurfer goes on with zeros"),
            );
            if !g.notices.reproduce() {
                return Err(stop(r, &format!("ERROR: could not read {val}")));
            }
        }
        s.vals = copy_mris(g, &mut r.io(), None, reg, 0, "val")?.unwrap_new();
    } else if o.use_surf_src != SurfSrc::File {
        surface_values(g, r, p, &o, &mut s)?;
    } else {
        volume_values(g, r, p, &o, &val, reg, &mut s)?;
    }
    Ok(s)
}

/// What a surface of the source subject holds.
fn surface_values(
    g: &mut Globals,
    r: &mut Run,
    p: &mut Program,
    o: &Options,
    s: &mut Source,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let (subject, hemi) = (text(&o.srcsubject), text(&o.srchemi));
    let in_surf = |name: &str| format!("{}/{subject}/surf/{hemi}.{name}", p.sd);
    let name = in_surf(text(if o.patch_file.is_some() {
        &o.srcsurfreg
    } else {
        &o.surf_src_name
    }));
    let patch = o.patch_file.as_ref().map(|f| {
        if resolve(dir, f).is_file() {
            f.clone()
        } else {
            in_surf(f)
        }
    });
    let thickness = in_surf("thickness");
    let _ = writeln!(r.out, "Reading surface file {name}");
    let whole = o.use_surf_src == SurfSrc::Area || patch.is_some();
    let surf = read_registration(g, r, &mut p.sg, &name, whole)?;
    let mut surf = surf.ok_or(Fatal::Exit(1))?;
    if let Some(name) = patch {
        let _ = writeln!(r.out, "Reading source patch file {name}");
        if read_patch(g, &mut p.sg, &mut r.io(), dir, &mut surf, &name, true)? != 0 {
            return Err(Fatal::Exit(1));
        }
    }
    if whole {
        compute_metric_properties(g, &mut p.sg, &mut r.io(), &mut surf)?;
    }
    free_dists_but_not_orig(&mut surf);
    let columns = |g: &mut Globals, r: &mut Run, surf: &Mris, names: &[&str]| {
        // the last one first, to make the frames
        let mut io = r.io();
        let last = names.len() - 1;
        let mut m = copy_mris(g, &mut io, None, surf, last as i32, names[last])?.unwrap_new();
        for (f, name) in names[..last].iter().enumerate() {
            copy_mris(g, &mut io, Some(&mut m), surf, f as i32, name)?;
        }
        Ok::<Mri, Fatal>(m)
    };
    match o.use_surf_src {
        SurfSrc::Xyz | SurfSrc::TalXyz => {
            if let Some((kind, depth)) = o.proj {
                if kind == 2 {
                    let _ = writeln!(r.out, "Loading thickness {thickness}");
                    let sg = &mut p.sg;
                    let err = read_curvature_file(
                        g,
                        sg,
                        &mut r.io(),
                        dir,
                        &mut surf,
                        &thickness,
                        None,
                        None,
                    )?;
                    if err != 0 {
                        return Err(Fatal::Exit(1));
                    }
                }
                let _ = writeln!(
                    r.out,
                    "Projecting surface {} along the normal ({kind})",
                    format_double("%g", depth).unwrap_or_default()
                );
                for vno in 0..surf.nvertices {
                    let v = vno as usize;
                    let [x, y, z] = if kind == 1 {
                        proj_norm_dist(&surf, v, depth as f32)
                    } else {
                        proj_norm_frac_thick(&surf, v, depth as f32)
                    };
                    set_xyz(g, &mut r.io(), &mut surf, vno, x, y, z, file!(), 0)?;
                }
            }
            let mut xfm = o.xfm.clone();
            if o.use_surf_src == SurfSrc::TalXyz {
                let env = r.env.clone();
                let mut io = GcaLtaIo { env: &env };
                xfm = devolve_xfm(g, r.out, r.err, dir, subject, None, None, &mut io)?.into_new();
                if xfm.is_none() {
                    return Err(Fatal::Exit(1));
                }
                let _ = writeln!(r.out, "Applying MNI305 talairach transform");
                print_matrix(g, r, xfm.as_ref());
                matrix_multiply(g, &mut r.io(), &mut surf, xfm.as_ref())?;
            }
            if o.apply_reg {
                if let (Some(a), Some(b)) = (&xfm, &o.xfm_subtract) {
                    let _ = writeln!(r.out, "Computing diff in registration matrices");
                    xfm = matrix_subtract(g, r.out, r.err, a, b, None)?.into_new();
                }
                let _ = writeln!(r.out, "Applying linear registration transform");
                print_matrix(g, r, xfm.as_ref());
                matrix_multiply(g, &mut r.io(), &mut surf, xfm.as_ref())?;
                let negative = match xfm.as_ref() {
                    Some(m) => matrix_determinant(g, r.err, m) < 0.0,
                    None => false,
                };
                if negative && !o.no_rev_face_order {
                    let _ = writeln!(
                        r.out,
                        "Determinant of linear transform is negative, so reversing face order"
                    );
                    s.reverse_faces = true;
                }
                if let Some(name) = &o.rms_dat {
                    return Err(rms(g, r, o, &surf, name)?);
                }
            }
            s.vals = columns(g, r, &surf, &["x", "y", "z"])?;
        }
        SurfSrc::Nxyz => {
            let _ = writeln!(r.out, "Extracting surface normals");
            s.vals = columns(g, r, &surf, &["nx", "ny", "nz"])?;
        }
        SurfSrc::Area => {
            s.vals = columns(g, r, &surf, &["area"])?;
            if surf.group_avg_surface_area > 0.0 {
                let val = surf.group_avg_surface_area / surf.total_area;
                mri_scalar_mul(g, r.out, r.err, Pair::Same(&mut s.vals), val)?;
            }
        }
        SurfSrc::Annot => {
            let name = text(&o.annot_file).to_owned();
            let sg = &mut p.sg;
            if read_annotation(g, sg, &mut r.io(), dir, &mut surf, &name, -1, None)? != 0 {
                return Err(Fatal::Exit(1));
            }
            s.vals = annot_index2seg(g, sg, &mut r.io(), dir, &surf)?;
            s.ctab = ctab_deep_copy(g, r.err, surf.ct.as_ref());
        }
        SurfSrc::Rip => s.vals = columns(g, r, &surf, &["ripflag"])?,
        SurfSrc::File => {}
    }
    Ok(())
}

/// `--rms`: the length of every vertex's position after the registration (with `--reg-diff`, how far the
/// two registrations take it apart): its mean, smallest and largest and the count, printed and written;
/// the program ends with status 0.
fn rms(g: &mut Globals, r: &mut Run, o: &Options, surf: &Mris, name: &str) -> Result<Fatal, Fatal> {
    let _ = writeln!(r.out, "Computing RMS");
    let mut mask = None;
    if let Some(f) = &o.rms_mask {
        let _ = writeln!(r.out, "Loading RMS Mask {f}");
        let m = mri_read_volume(g, r.out, r.err, r.env, r.dir, f)?.ok_or(Fatal::Exit(1))?;
        if m.vg.width != surf.nvertices {
            return Err(stop(
                r,
                &format!("Dimension Mismatch: {} {}", m.vg.width, surf.nvertices),
            ));
        }
        mask = Some(m);
    }
    let (mut dmin, mut dmax, mut dsum, mut n) = (10e10f64, 0.0f64, 0.0f64, 0i32);
    for (vno, v) in surf.vertices.iter().flatten().enumerate() {
        if let Some(m) = &mask {
            let x = mri_get_vox_val(g, r.err, m, vno as i32, 0, 0, 0, 0)?;
            if f64::from(x).abs() < 1e-6 {
                continue;
            }
        }
        n += 1;
        // (the sum and its root in float: C++'s sqrt of a float)
        let d = f64::from((v.x * v.x + v.y * v.y + v.z * v.z).sqrt());
        dsum += d;
        if d > dmax {
            dmax = d;
        }
        if d < dmin {
            dmin = d;
        }
    }
    if n == 0 {
        g.notices.add(
            &FS_1919,
            format!(
                "{NAME}: no vertex in the RMS mask: FreeSurfer writes a value that is not a number"
            ),
        );
        if !g.notices.reproduce() {
            return Err(stop(r, "ERROR: no vertex in the RMS mask"));
        }
    }
    let f = |x: f64| {
        if x.is_nan() {
            format!("{:>13}", "-nan")
        } else {
            fmt_f(x, 13, 10)
        }
    };
    let line = format!("{} {} {} {n}\n", f(dsum / f64::from(n)), f(dmin), f(dmax));
    let _ = write!(r.out, "RMS {line}");
    if std::fs::write(resolve(r.dir, name), &line).is_err() {
        g.notices.add(
            &FS_1917,
            format!("{NAME}: {name} could not be opened (FreeSurfer crashes)"),
        );
        if g.notices.reproduce() {
            return Err(r.crash());
        }
        return Err(stop(r, &format!("ERROR: writing {name}")));
    }
    Ok(Fatal::Exit(0))
}

/// A volume of values: one per vertex and frame, as `float`; `selxavg`'s frames powered.
fn volume_values(
    g: &mut Globals,
    r: &mut Run,
    p: &Program,
    o: &Options,
    name: &str,
    reg: &Mris,
    s: &mut Source,
) -> Result<(), Fatal> {
    let _ = p;
    let m = mri_read_type(g, r.out, r.err, r.env, r.dir, name, o.srctype)?;
    let Some(mut m) = m else {
        // FS-1912: SrcVals->ct is read before SrcVals is tested
        g.notices.add(
            &FS_1912,
            format!("{NAME}: {name} could not be read (FreeSurfer crashes before its message)"),
        );
        if g.notices.reproduce() {
            // (the reader's message has written the standard output out)
            let _ = r.out.flush();
            return Err(r.crash());
        }
        return Err(stop(
            r,
            &format!("ERROR: could not read {name} as type {}", o.srctype),
        ));
    };
    if m.ct.is_some() {
        s.srcctab = ctab_deep_copy(g, r.err, m.ct.as_ref());
    }
    if m.vg.height != 1 || m.vg.depth != 1 {
        let factor = m.vg.height * m.vg.depth;
        let _ = writeln!(r.out, "Reshaping {factor}");
        let shape = [factor * m.vg.width, 1, 1, m.nframes];
        let reshaped = mri_reshape(g, r.out, r.err, &mut m, shape)?;
        m = need(r, reshaped, name)?;
    }
    if m.vg.width != reg.nvertices {
        let _ = write!(
            r.err,
            "ERROR: dimension inconsistency in source data\n       Number of surface vertices = {}\n       Number of value vertices = {}\n",
            reg.nvertices, m.vg.width
        );
        return Err(Fatal::Exit(1));
    }
    if m.mtype != MRI_FLOAT {
        let _ = writeln!(r.out, "Converting source to float");
        let c = mri_seq_change_type(g, r.out, r.err, r.env, &mut m, MRI_FLOAT, 0.0, 0.0, 0)?;
        m = c.ok_or_else(|| stop(r, "ERROR: could change type"))?;
    }
    if is_sxa_volume(g, r.dir, Some(name)) != 0 {
        let _ = writeln!(r.out, "INFO: Source volume detected as selxavg format");
        let sxa = ld_sxadat_from_stem(g, r.err, r.dir, name)?.ok_or(Fatal::Exit(1))?;
        let (power, frames) = sxa_framepower(g, r.err, &sxa)?;
        if frames != m.nframes {
            let _ = writeln!(
                r.err,
                " number of frames is incorrect ({frames},{})",
                m.nframes
            );
            return Err(Fatal::Exit(1));
        }
        let _ = writeln!(r.out, "INFO: Adjusting Frame Power");
        let _ = r.out.flush();
        let power = power.unwrap_or_default();
        mri_framepower(g, r.err, &mut m, &power)?;
        s.sxa = Some((sxa, power));
    }
    s.vals = m;
    Ok(())
}

/// What the options do to the values before anything else: a factor, noise, ones; the source surface's dump.
fn prepare(
    g: &mut Globals,
    r: &mut Run,
    p: &Program,
    reg: &Mris,
    s: &mut Source,
) -> Result<(), Fatal> {
    let o = &p.o;
    if let Some(x) = o.multiply {
        let _ = writeln!(r.out, "Multiplying by {}", fmt_f(x, 0, 6));
        for_each_value(g, r, &mut s.vals, |v| (f64::from(v) * x) as f32)?;
    }
    let v = &s.vals;
    let n =
        v.vg.width
            .wrapping_mul(v.vg.height)
            .wrapping_mul(v.vg.depth);
    if reg.nvertices != n {
        let _ = write!(
            r.out,
            "ERROR: dimension mismatch between surface reg ({})\nand source data ({n})\n",
            reg.nvertices
        );
        return Err(Fatal::Exit(1));
    }
    let dims = [v.vg.width, v.vg.height, v.vg.depth, v.nframes];
    if o.synth {
        let seed = if o.seed < 0 {
            pdf_tod_seed(g) as i32
        } else {
            o.seed
        };
        let _ = writeln!(r.out, "INFO: synthesizing, pdf = 1, seed = {seed}");
        g.drand48 = larmorx_core::drand48::Drand48::seeded(i64::from(seed));
        mri_randn(g, r.out, r.err, dims, 0.0, 1.0, Some(&mut s.vals))?;
    }
    if o.ones {
        let _ = writeln!(r.out, "INFO: filling input with all 1s");
        mri_const(g, r.out, r.err, dims, 1.0, Some(&mut s.vals))?;
    }
    if let Some(name) = &o.src_dump {
        let _ = writeln!(r.out, "Dumping input to {name}");
        dump_surface(r, reg, name);
    }
    Ok(())
}

/// `f` over every voxel, columns slowest and frames fastest.
fn for_each_value(
    g: &mut Globals,
    r: &mut Run,
    m: &mut Mri,
    f: impl Fn(f32) -> f32,
) -> Result<(), Fatal> {
    for c in 0..m.vg.width {
        for row in 0..m.vg.height {
            for s in 0..m.vg.depth {
                for k in 0..m.nframes {
                    let v = mri_get_vox_val(g, r.err, m, c, row, s, k, 0)?;
                    mri_set_vox_val(g, r.err, m, c, row, s, k, f(v), 0)?;
                }
            }
        }
    }
    Ok(())
}

/// The averages a width stands for (`--fwhm-src`, `--fwhm-trg`), else those given.
fn smoothing_steps(
    g: &mut Globals,
    r: &mut Run,
    p: &mut Program,
    source: bool,
    subject: &str,
    hemi: &str,
) -> Result<i32, Fatal> {
    let (fwhm, given) = if source {
        (p.o.fwhm_input, p.o.n_smooth_input)
    } else {
        (p.o.fwhm, p.o.n_smooth)
    };
    if fwhm.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return Ok(given);
    }
    let dir = r.dir;
    let sg = &mut p.sg;
    let n = fwhm2niters_subj(g, sg, &mut r.io(), dir, fwhm, subject, hemi, "white")?;
    if n == -1 {
        return Err(Fatal::Exit(1));
    }
    let std = fwhm / fwhm_per_std(g);
    let (what, pad) = if source {
        ("source", "")
    } else {
        ("target", " ")
    };
    let _ = write!(
        r.out,
        "Approximating gaussian smoothing of {what} with fwhm = {},\n{pad}std = {}, with {n} iterations of nearest-neighbor smoothing\n",
        fmt_f(fwhm, 0, 6),
        fmt_f(std, 0, 6)
    );
    Ok(n)
}

/// `LabelRead` and `MRISlabel2Mask`.
fn label_mask(
    g: &mut Globals,
    r: &mut Run,
    subject: &str,
    name: &str,
    surf: &Mris,
) -> Result<Option<Mri>, Fatal> {
    let l = label_read(
        g,
        r.env,
        r.out,
        r.err,
        r.dir,
        Some(subject.as_bytes()),
        name,
    )?;
    let l = l.ok_or(Fatal::Exit(1))?;
    let m = mris_label2mask(g, &mut r.io(), surf, &l, None, 0, false)?.into_new();
    if m.is_none() {
        // FS-1920: the mask is NULL and the program goes on without one
        g.notices.add(
            &FS_1920,
            format!("{NAME}: {name} holds vertices the surface does not have: FreeSurfer goes on without the mask"),
        );
        if !g.notices.reproduce() {
            return Err(stop(r, &format!("ERROR: {name} does not fit the surface")));
        }
    }
    Ok(m)
}

/// `--label-src`'s mask (`--cortex`'s), inverted by `--label-invert`.
fn source_mask(
    g: &mut Globals,
    r: &mut Run,
    p: &Program,
    reg: &Mris,
) -> Result<Option<Mri>, Fatal> {
    let Some(name) = &p.o.label_file_input else {
        return Ok(None);
    };
    let _ = writeln!(r.out, "Reading source subject label mask {name}");
    let mut m = label_mask(g, r, text(&p.o.srcsubject), name, reg)?;
    if p.o.label_invert {
        let _ = writeln!(r.out, "Inverting label");
        let Some(m) = m.as_mut() else {
            return Err(r.crash());
        };
        for vno in 0..m.vg.width {
            let v = mri_get_vox_val(g, r.err, m, vno, 0, 0, 0, 0)?;
            let new = if v as i32 == 0 { 1.0 } else { 0.0 };
            mri_set_vox_val(g, r.err, m, vno, 0, 0, 0, new, 0)?;
        }
    }
    Ok(m)
}

/// `--label-trg`'s mask (`--cortex`'s).
fn target_mask(
    g: &mut Globals,
    r: &mut Run,
    p: &Program,
    reg: &Mris,
) -> Result<Option<Mri>, Fatal> {
    let Some(name) = &p.o.label_file else {
        return Ok(None);
    };
    let _ = writeln!(r.out, "Reading target space mask label {name}");
    label_mask(g, r, text(&p.o.trgsubject), name, reg)
}

/// `MRIframeBinarize(vals, FLT_MIN, mask)`: only the vertices whose value is not 0 in any frame stay in the
/// mask. FS-1922: FreeSurfer prints `--prune_thr`'s threshold and does not use it.
fn prune(
    g: &mut Globals,
    r: &mut Run,
    p: &Program,
    what: &str,
    mut mask: Option<Mri>,
    vals: &Mri,
) -> Result<Option<Mri>, Fatal> {
    let thr = f64::from(p.o.prune_thr);
    let _ = writeln!(
        r.out,
        "Pruning {what} smoothing mask by thr: {}",
        format_double("%e", thr).unwrap_or_default()
    );
    let mut used = f64::from(f32::MIN_POSITIVE);
    if thr != used {
        g.notices.add(
            &FS_1922,
            format!("{NAME}: --prune_thr {thr}: FreeSurfer prunes the values of 0 only"),
        );
        if !g.notices.reproduce() {
            used = thr;
        }
    }
    let new = mri_frame_binarize(g, r.out, r.err, vals, used, mask.as_mut())?;
    Ok(match new.into_new() {
        Some(m) => Some(m),
        None => mask,
    })
}

/// The values smoothed (averages with the neighbours, or with `--conv` a Gaussian on the sphere), or
/// without smoothing masked.
#[allow(clippy::too_many_arguments)]
fn smooth(
    g: &mut Globals,
    r: &mut Run,
    p: &mut Program,
    surf: &mut Mris,
    vals: &mut Mri,
    steps: i32,
    mask: Option<Mri>,
    source: bool,
) -> Result<(), Fatal> {
    if steps <= 0 {
        if let Some(m) = &mask {
            let _ = writeln!(r.out, "masking the input");
            mri_mask(g, r.out, r.err, r.env, Pair::Same(vals), m, 0, 0.0)?;
        }
        return Ok(());
    }
    if !p.o.conv {
        let what = if source { "input" } else { "output" };
        let _ = writeln!(r.out, "NN smoothing {what} with n = {steps}");
        if !smooth_mri(g, &mut r.io(), surf, vals, steps, mask.as_ref()) {
            // (only FS-1921's mask of another surface comes here)
            let _ = r.out.flush();
        }
        return Ok(());
    }
    let _ = writeln!(
        r.out,
        "Convolving with gaussian{}",
        if source { "" } else { " (assuming sphere)" }
    );
    let fwhm = if source { p.o.fwhm_input } else { p.o.fwhm };
    if fwhm == 0.0 {
        g.notices.add(
            &FS_1923,
            format!("{NAME}: --conv with a number of averages and no width: FreeSurfer's values are not numbers"),
        );
        if !g.notices.reproduce() {
            return Err(stop(r, "ERROR: --conv needs --fwhm-src or --fwhm-trg"));
        }
    }
    let std = fwhm / fwhm_per_std(g);
    gaussian_smooth(g, &mut p.sg, &mut r.io(), surf, vals, std, TRUNC)?;
    Ok(())
}

/// The target's registration surface and the source's values on it, with what the options ask of the
/// mapping itself.
fn map(
    g: &mut Globals,
    r: &mut Run,
    p: &mut Program,
    vals: &Mri,
    src: &mut Mris,
) -> Result<(Mris, Mri), Fatal> {
    let o = p.o.clone();
    let dir = r.dir;
    let subject = text(&o.trgsubject);
    let (surf, name) = if subject == "ico" {
        icosahedron(g, r, p, o.trg_ico_order)?
    } else {
        let name = format!(
            "{}/{subject}/surf/{}.{}",
            p.sd,
            text(&o.trghemi),
            text(&o.trgsurfreg)
        );
        let _ = writeln!(r.out, "Reading target surface reg {name}");
        (read_registration(g, r, &mut p.sg, &name, p.whole)?, name)
    };
    let Some(mut trg) = surf else {
        return Err(no_surface(g, r, &name));
    };
    let _ = writeln!(r.out, "Done");
    let reverse = !o.forward_only;
    if o.new_method {
        let _ = writeln!(r.out, "Using MRISapplyReg()");
        let regs = [&*src, &trg];
        let m = apply_reg(g, &mut r.io(), dir, vals, &regs, reverse, o.jac, o.use_hash)?;
        return Ok((trg, m.ok_or(Fatal::Exit(1))?));
    }
    let _ = write!(
        r.out,
        "Using surf2surf_nnfr()\nMapping Source Volume onto Source Subject Surface{}\n",
        if o.jac {
            " with Jacobian Correction"
        } else {
            ""
        }
    );
    let map_file = o.vtx_map.as_deref();
    let m = surf2surf_nnfr(
        g,
        &mut r.io(),
        dir,
        vals,
        src,
        &trg,
        reverse,
        o.use_hash,
        o.jac,
        map_file,
    )?;
    let m = m.ok_or(Fatal::Exit(1))?;
    report_hits(g, r, &m)?;
    for (file, hits, what, vals) in [
        (&o.src_hit_file, true, "source hits", &m.src_hits),
        (&o.src_dist_file, true, "source distance", &m.src_dist),
        (&o.trg_hit_file, false, "target hits", &m.trg_hits),
    ] {
        let Some(name) = file else { continue };
        let _ = writeln!(r.out, "INFO: saving {what} to {name}");
        let surf = if hits { &mut *src } else { &mut trg };
        copy_mri(g, &mut r.io(), surf, vals, 0, "val")?;
        let status = write_values(g, &mut r.io(), dir, surf, name)?;
        written(g, r, status, name)?;
    }
    let mut m = m;
    if let Some(name) = &o.trg_dist_file {
        let _ = writeln!(r.out, "INFO: saving target distance to {name}");
        let d = &mut m.trg_dist;
        let e = mri_write(
            g,
            r.out,
            r.err,
            r.env,
            dir,
            d,
            name,
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
        if e != NO_ERROR {
            return Err(stop(r, &format!("ERROR: writing {name}")));
        }
    }
    Ok((trg, m.values))
}

/// How many vertices were mapped once, never, and how often the others on average.
fn report_hits(g: &mut Globals, r: &mut Run, m: &Mapped) -> Result<(), Fatal> {
    let mut count =
        |r: &mut Run, h: &Mri, lost_apart: bool| -> Result<(i32, i32, i32, f32), Fatal> {
            let (mut once, mut lost, mut sum) = (0, 0, 0.0f32);
            for v in 0..h.vg.width {
                let n = mri_get_vox_val(g, r.err, h, v, 0, 0, 0, 0)? as i32;
                if n == 1 {
                    once += 1;
                } else if n == 0 && lost_apart {
                    lost += 1;
                } else {
                    sum += n as f32;
                }
            }
            let multi = h.vg.width - once;
            let mean = if multi > 0 { sum / multi as f32 } else { 0.0 };
            Ok((once, lost, multi, mean))
        };
    let gf = |x: f32| format_double("%g", f64::from(x)).unwrap_or_default();
    let (once, _, multi, mean) = count(r, &m.trg_hits, false)?;
    let _ = writeln!(
        r.out,
        "nTrg121 = {once:5}, nTrgMulti = {multi:5}, MnTrgMultiHits = {}",
        gf(mean)
    );
    let (once, lost, multi, mean) = count(r, &m.src_hits, true)?;
    let _ = writeln!(
        r.out,
        "nSrc121 = {once:5}, nSrcLost = {lost:5}, nSrcMulti = {multi:5}, MnSrcMultiHits = {}",
        gf(mean)
    );
    Ok(())
}

/// `dump_surf(fname, surf, mri)`: a line per vertex whose value (frame 0) is not 0.
fn dump_surf(
    g: &mut Globals,
    r: &mut Run,
    name: &str,
    surf: &Mris,
    vals: &Mri,
) -> Result<(), Fatal> {
    let mut t = String::new();
    for (vno, v) in surf.vertices.iter().flatten().enumerate() {
        let x = mri_get_vox_val(g, r.err, vals, vno as i32, 0, 0, 0, 0)?;
        if x == 0.0 {
            continue;
        }
        let f = |x: f32| fmt_f(f64::from(x), 8, 4);
        let _ = writeln!(
            t,
            "{vno:5}  {:2}  {} {} {}   {}",
            surf.topology(vno).vnum,
            f(v.x),
            f(v.y),
            f(v.z),
            format_double("%g", f64::from(x)).unwrap_or_default()
        );
    }
    std::fs::write(resolve(r.dir, name), t)
        .map_err(|_| stop(r, &format!("ERROR: could not open {name}")))
}

/// `DumpSurface(surf, outfile)`: a line per vertex: its number from 1, position, neighbour count and
/// neighbours (from 1; 0 up to the largest count).
fn dump_surface(r: &mut Run, surf: &Mris, name: &str) {
    let _ = writeln!(r.out, "Dumping surface to {name}");
    let n = surf.nvertices as usize;
    let most = (0..n)
        .map(|v| surf.topology(v).vnum)
        .max()
        .unwrap_or(0)
        .max(0);
    let mut t = String::new();
    for (vno, v) in surf.vertices.iter().flatten().enumerate() {
        let top = surf.topology(vno);
        let f = |x: f32| fmt_f(f64::from(x), 8, 3);
        let _ = write!(
            t,
            "{:6}   {} {} {}   {:2}   ",
            vno + 1,
            f(v.x),
            f(v.y),
            f(v.z),
            top.vnum
        );
        let nb = top.v.as_deref().unwrap_or(&[]);
        for k in 0..most {
            let x = if k < top.vnum { nb[k as usize] + 1 } else { 0 };
            let _ = write!(t, "{x:6} ");
        }
        t.push('\n');
    }
    if std::fs::write(resolve(r.dir, name), t).is_err() {
        let _ = writeln!(r.out, "ERROR: cannot open {name} for writing");
        return;
    }
    let _ = writeln!(r.out, "Done dumping surface");
}

/// The output ("save the target data").
#[allow(clippy::too_many_arguments)]
fn save(
    g: &mut Globals,
    r: &mut Run,
    p: &mut Program,
    trg: &mut Mris,
    mut vals: Mri,
    ctab: &Option<ColorTable>,
    srcctab: &Option<ColorTable>,
    sxa: &Option<(SxaDat, Vec<f32>)>,
    reverse_faces: bool,
    trg_vol: Option<VolGeom>,
    mapped: bool,
) -> Result<(), Fatal> {
    let o = p.o.clone();
    let dir = r.dir;
    if o.trgval.is_none() {
        g.notices.add(
            &FS_1924,
            format!("{NAME}: --rms without --reg, --reg-inv and the positions of a surface: FreeSurfer computes no RMS and fails to write the values without a name"),
        );
        if !g.notices.reproduce() {
            return Err(stop(
                r,
                "ERROR: --rms needs --sval-xyz and a registration, or --tval",
            ));
        }
    }
    let name = text(&o.trgval).to_owned();
    let _ = writeln!(r.out, "Saving target data");
    let per_vertex = |g: &mut Globals, r: &mut Run, trg: &mut Mris, field: &str| {
        // FS-1920's sibling: a frame the values do not have is told and nothing copied
        let e = copy_mri(g, &mut r.io(), trg, &vals, o.framesave, field)?;
        if e != 0 {
            g.notices.add(
                &FS_1920,
                format!("{NAME}: frame {} does not exist: FreeSurfer writes the registration surface's own values", o.framesave),
            );
            if !g.notices.reproduce() {
                return Err(Fatal::Exit(1));
            }
        }
        Ok::<(), Fatal>(())
    };
    match o.trgtypestring.as_str() {
        "paint" | "w" => {
            let _ = writeln!(r.out, "Saving as paint format");
            per_vertex(g, r, trg, "val")?;
            let status = write_values(g, &mut r.io(), dir, trg, &name)?;
            return written(g, r, status, &name);
        }
        "curv" => {
            per_vertex(g, r, trg, "curv")?;
            let status = write_curvature(g, &mut r.io(), dir, trg, &name, None)?;
            return written(g, r, status, &name);
        }
        _ => {}
    }
    if o.use_surf_targ {
        for (k, field) in ["x", "y", "z"].iter().enumerate() {
            copy_mri(g, &mut r.io(), trg, &vals, k as i32, field)?;
        }
        if reverse_faces {
            let _ = writeln!(r.out, "Reversing Face Order");
            reverse_face_order(g, &mut r.io(), trg)?;
        }
        if let Some(vg) = o.reg_targ.as_ref().or(trg_vol.as_ref()) {
            get_vol_geom(vg, &mut trg.vg);
        }
        let status = options::write_surface(g, r, trg, &name)?;
        return written(g, r, status, &name);
    }
    if o.use_surf_src == SurfSrc::Annot {
        let _ = writeln!(r.out, "Converting to target annot");
        let sg = &mut p.sg;
        if seg2annot(g, sg, &mut r.io(), dir, trg, &vals, ctab.as_ref())? != 0 {
            return Err(Fatal::Exit(1));
        }
        let _ = writeln!(r.out, "Saving to target annot {name}");
        let status = write_annotation(g, sg, &mut r.io(), dir, trg, &name, true)?;
        return written(g, r, status, &name);
    }
    if o.patch_file.is_some() {
        return save_patch(g, r, p, &o, &vals, &name);
    }
    if o.reshape {
        let n = vals.vg.width;
        let factor = if trg.nvertices == ICO7 || (mapped && text(&o.trgsubject) == "ico") {
            6
        } else {
            get_closest_prime_factor(g, r.out, n, o.reshape_factor_target, false).unwrap_or(1)
        };
        let _ = writeln!(r.out, "Reshaping {factor} (nvertices = {n})");
        vals = reshaped(g, r, vals, |v| [n / factor, 1, factor, v.nframes])?;
    }
    if o.reshape3d {
        if trg.nvertices != ICO7 {
            return Err(stop(
                r,
                "ERROR: subject must have 163842 vertices to 3d reshape",
            ));
        }
        let _ = writeln!(r.out, "Reshape 3d");
        vals = reshaped(g, r, vals, |v| [42, 47, 83, v.nframes])?;
    }
    if o.norm_var {
        norm_var(g, r, &mut vals)?;
    }
    if let Some(ct) = srcctab {
        let _ = writeln!(r.out, "Copying ctab from source");
        vals.ct = ctab_deep_copy(g, r.err, Some(ct));
    }
    let _ = writeln!(r.out, "NOT Copying ctab from source");
    if !o.split_frames {
        let _ = writeln!(r.out, "Saving to {name}");
        let e = mri_write_type(
            g,
            r.out,
            r.err,
            r.env,
            dir,
            &mut vals,
            &name,
            o.trgtype,
            MGZ_INTENT_UNKNOWN,
        )?;
        if e != NO_ERROR {
            return Err(stop(r, &format!("ERROR: writing {name}")));
        }
        if let Some((sxa, _)) = sxa {
            sv_sxadat_by_stem(g, r.err, dir, sxa, &name);
        }
        return Ok(());
    }
    let stem = id_stem_from_name(&name);
    let ext = id_extension_from_name(g, &name);
    let (stem, ext) = (text(&stem).to_owned(), text(&ext).to_owned());
    let _ = writeln!(r.out, "Splitting frames, stem = {stem}, ext = {ext}");
    for f in 0..vals.nframes {
        let mut one = mri_copy_frame(g, r.out, r.err, Pair::New(&vals), f, 0)?.unwrap_new();
        let name = format!("{stem}{f:04}.{ext}");
        let _ = writeln!(r.out, "{f:2} {name}");
        let e = mri_write(
            g,
            r.out,
            r.err,
            r.env,
            dir,
            &mut one,
            &name,
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
        if e != NO_ERROR {
            return Err(stop(r, &format!("ERROR: failure writing {name}")));
        }
    }
    Ok(())
}

/// `mri_reshape`.
fn reshaped(
    g: &mut Globals,
    r: &mut Run,
    mut vals: Mri,
    shape: impl Fn(&Mri) -> [i32; 4],
) -> Result<Mri, Fatal> {
    let shape = shape(&vals);
    mri_reshape(g, r.out, r.err, &mut vals, shape)?
        .ok_or_else(|| stop(r, "ERROR: mri_reshape could not alloc"))
}

/// `--patch`'s output: the target's surface with the vertices the mapped rip flags name ripped, the rip
/// dilated, written as a patch.
fn save_patch(
    g: &mut Globals,
    r: &mut Run,
    p: &mut Program,
    o: &Options,
    vals: &Mri,
    name: &str,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let file = format!(
        "{}/{}/surf/{}.{}",
        p.sd,
        text(&o.trgsubject),
        text(&o.trghemi),
        text(&o.surf_targ_name)
    );
    let _ = writeln!(r.out, "Reading surface file for output patch {file}");
    let mut surf = read_surface(g, r, &mut p.sg, &file)?.ok_or(Fatal::Exit(1))?;
    let _ = writeln!(r.out, "Ripping patch");
    for v in 0..surf.nvertices {
        if f64::from(mri_get_vox_val(g, r.err, vals, v, 0, 0, 0, 0)?) >= 0.000001 {
            surf.vertex_mut(v as usize).ripflag = 1;
        }
    }
    let _ = writeln!(r.out, "Dilating {}", o.n_patch_dil);
    dilate_ripped(&mut surf, o.n_patch_dil);
    set_rip_in_faces_with_ripped_vertices(&mut surf);
    surf.patch = 1;
    surf.status = MrisStatus::CUT;
    for v in 0..surf.nvertices as usize {
        let t = surf.topology(v);
        if t.num == 0 || t.vnum == 0 {
            surf.vertex_mut(v).ripflag = 1;
        }
    }
    update_surface(g, &mut p.sg, &mut r.io(), dir, &mut surf)?;
    let _ = writeln!(r.out, "Writing patch to {name}");
    let status = write_patch(g, &mut r.io(), dir, &mut surf, name);
    written(g, r, status, name)
}

/// `NormVar(mri, NULL)`: every value divided by the standard deviation of all.
fn norm_var(g: &mut Globals, r: &mut Run, m: &mut Mri) -> Result<(), Fatal> {
    let _ = writeln!(r.out, "Normalizing variance");
    let (mut n, mut sum, mut sum2) = (0i64, 0.0f64, 0.0f64);
    for c in 0..m.vg.width {
        for row in 0..m.vg.height {
            for s in 0..m.vg.depth {
                for f in 0..m.nframes {
                    let v = f64::from(mri_get_vox_val(g, r.err, m, c, row, s, f, 0)?);
                    sum += v;
                    sum2 += v * v;
                    n += 1;
                }
            }
        }
    }
    let count = n as f64;
    let mean = sum / count;
    let var = (count * mean * mean - 2.0 * mean * sum + sum2) / (n - 1) as f64;
    let std = var.sqrt();
    let f = |x: f64| fmt_f(x, 0, 6);
    let _ = write!(
        r.out,
        "sum = {}, sum2 = {}\nn = {n}, mean = {}, var = {}, stddev = {}\n",
        f(sum),
        f(sum2),
        f(mean),
        f(var),
        f(std)
    );
    for_each_value(g, r, m, |v| (f64::from(v) / std) as f32)
}
