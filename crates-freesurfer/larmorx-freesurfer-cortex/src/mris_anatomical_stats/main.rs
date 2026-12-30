// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_anatomical_stats`' program (`mris_anatomical_stats/mris_anatomical_stats.cpp`): the entry
//! point [`run`] (registered as `mris_anatomical_stats` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mris_anatomical_stats [options] <subject> <hemi> [<surface>]`: the version options, the
//! options (`options`), the surface (`white` by default) read, the volume of each vertex between the
//! white and pial surfaces (`-th3`, the default), the pial and white positions, the thickness
//! (smoothed with `-nsmooth`), the principal curvatures of the surface over two rings, the
//! annotation, the label; then, for the whole surface, the label or each structure of the
//! annotation: its vertices, area, gray matter volume, mean thickness and deviation, mean
//! rectified curvatures and indices, on standard output, in the table (`-f`, whose head holds the
//! cortex's measures and the brain's) and in the log (`-log`).
//!
//! FreeSurfer's loops here run on one thread; the library's (the surface reads, the metric
//! properties) on several, the port's on the settings' threads, one answer for any count. The two
//! lines that give a time (`Time`, `exec_time_sec`) differ in every run.

use std::io::Write;
use std::time::Instant;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1636, FS_1637, FS_1638, FS_1641, FS_1642};
use larmorx_freesurfer_core::cstd::double_to_int_x86;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{histo_alloc, histo_plot};
use larmorx_freesurfer_core::log::{
    self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, Fatal, NO_ERROR,
};
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sub64};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::version::{
    argv2cmdline, get_version, ver_cur_time_stamp, ver_file_time_stamp, ver_user,
};
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::colortab::{ctab_find_annotation, ctab_write_file_ascii};
use larmorx_freesurfer_io::fio::{fio_basename, fio_file_exists_readable};
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::read_annotation;
use larmorx_freesurfer_surf::brainvol::compute_brain_volume_stats;
use larmorx_freesurfer_surf::curvfile::read_curvature_file;
use larmorx_freesurfer_surf::labelsurf::{label_mark, label_mark2, mris_label2mask};
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::names::read_annotation_getfilename;
use larmorx_freesurfer_surf::nbhd::set_neighborhood_size_and_dist;
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::props6::compute_second_fundamental_form;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::surfvol::{smooth_values, volume_th3};
use larmorx_freesurfer_surf::valcopy::copy_curvature_to_imag_values;
use larmorx_freesurfer_surf::views::{
    ORIGINAL_VERTICES, PIAL_VERTICES, TMP_VERTICES, WHITE_VERTICES,
};
use larmorx_freesurfer_surf::vpos::read_vertex_positions;
use larmorx_freesurfer_volume::cma::read_cached_brain_volume_stats;
use larmorx_freesurfer_volume::combine::mri_estimate_tiv;

use super::options::{Options, get_option, print_help, subjects_dir};
use super::table::{Row, TABULAR_HEAD, columns};
use crate::program::{self, OutFile, Run};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mris_anatomical_stats";
/// `STRLEN`: the room of a file's name.
pub const STRLEN: usize = 1024;
/// `MAX_INDICES`: the structures.
const MAX_INDICES: i32 = 50000;
/// `etiv_scale_factor`.
const ETIV_SCALE: f64 = 1948.106;
/// The structures left out: not cortex.
const NOT_CORTEX: [&str; 4] = ["corpuscallosum", "unknown", "Medial_wall", "Unknown"];

/// `mris_anatomical_stats`' entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// The run's open files.
#[derive(Default)]
struct Files {
    /// `-f`'s table and `-log`'s log.
    table: Option<OutFile>,
    log: Option<OutFile>,
}

/// The names of the structures and what the annotation gave.
struct Structures {
    /// `names[index]`.
    names: Vec<Option<String>>,
    /// `full_name`: the annotation's or label's file.
    full_name: String,
}

/// The call's subject.
struct Subject<'a> {
    sdir: &'a str,
    name: &'a str,
    hemi: &'a str,
    surf: &'a str,
}

/// `mris_anatomical_stats`' `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let mut files = Files::default();
    let done = whole(g, r, args, &mut files);
    let crashed = match &done {
        Ok(()) => false,
        Err(f) => r.lost || program::is_signal(f.status()),
    } && g.notices.reproduce();
    for f in [files.table, files.log].into_iter().flatten() {
        f.close(crashed);
    }
    done
}

/// `snprintf(name, STRLEN, ...)`: the name cut to 1,023 bytes with `<function>: Truncation on line
/// <line>` on standard error (FreeSurfer's behaviour, kept).
fn cut(r: &mut Run, name: String, line: u32) -> String {
    if name.len() < STRLEN {
        return name;
    }
    // (`std::cerr`: the standard output flushed first)
    let _ = r.out.flush();
    let _ = writeln!(r.err, "main: Truncation on line {line}");
    let mut n = STRLEN - 1;
    while !name.is_char_boundary(n) {
        n -= 1;
    }
    name[..n].to_owned()
}

/// `ErrorExit(code, "%s: <what>")`.
fn stop(g: &mut Globals, r: &mut Run, code: i32, what: &str) -> Fatal {
    let m = format!("{}: {what}", g.progname);
    match log::error_exit(g, r.err, code, &m) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(1),
    }
}

/// The vertices' volumes between the subject's `<hemi>.white` and `<hemi>.pial` inside
/// `<hemi>.cortex.label` (`MRISvolumeTH3`). A file that cannot be read ends the program with status
/// 1, its reader's messages only.
fn vertex_volumes(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    s: &Subject,
) -> Result<Mri, Fatal> {
    let dir = r.dir;
    let _ = writeln!(r.out, "Using TH3 vertex volume calc");
    let base = format!("{}/{}", s.sdir, s.name);
    let mut surface = |g: &mut Globals, r: &mut Run, name: &str, line: u32| {
        let name = cut(r, format!("{base}/surf/{}.{name}", s.hemi), line);
        readwrite::read(g, sg, &mut r.io(), dir, &name, true)?.ok_or(Fatal::Exit(1))
    };
    let white = surface(g, r, "white", 229)?;
    let pial = surface(g, r, "pial", 235)?;
    let name = cut(r, format!("{base}/label/{}.cortex.label", s.hemi), 241);
    let label = label_read(g, r.env, r.out, r.err, dir, None, &name)?.ok_or(Fatal::Exit(1))?;
    let mask = mris_label2mask(g, &mut r.io(), &white, &label, None, 0, false)?
        .into_new()
        .ok_or(Fatal::Exit(1))?;
    let (volumes, _) =
        volume_th3(g, &mut r.io(), &white, &pial, Some(&mask))?.ok_or(Fatal::Exit(1))?;
    larmorx_freesurfer_core::leave::leave((white, pial));
    Ok(volumes)
}

/// The annotation: read, its colour table written (`-c`), every vertex marked with its structure's
/// place in the table, the structures' names.
fn annotate(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    mris: &mut Mris,
    annotation: &str,
    unwritten: &mut bool,
) -> Result<Vec<Option<String>>, Fatal> {
    let dir = r.dir;
    if read_annotation(g, sg, &mut r.io(), dir, mris, annotation, -1, None)? != NO_ERROR {
        let what = format!(" could  not read annotation file {annotation}");
        return Err(stop(g, r, ERROR_NOFILE, &what));
    }
    let Some(ct) = mris.ct.take() else {
        // FS-1641: `CTABfindAnnotation(NULL, ...)` for every vertex, then `ct->entries`
        g.notices.add(
            &FS_1641,
            format!("{NAME}: the annotation {annotation} holds no colour table"),
        );
        if g.notices.reproduce() {
            log::error_printf(g, r.err, ERROR_BADPARM, "CTABfindAnnotation: ct was NULL");
            return Err(r.crash());
        }
        return Err(stop(
            g,
            r,
            ERROR_BADFILE,
            "no color table loaded - cannot translate annot  file",
        ));
    };
    if let Some(name) = o.ctab.as_deref() {
        let _ = writeln!(r.out, "Saving annotation colortable {name}");
        if ctab_write_file_ascii(g, r.out, r.err, dir, &ct, name) != NO_ERROR {
            *unwritten = true;
        }
    }
    let mut names: Vec<Option<String>> = Vec::new();
    // the last annotation's place (neighbours share it)
    let mut last = (0i32, -2i32);
    for vno in 0..nverts(mris) {
        let v = mris.vertex_mut(vno);
        if last.1 == -2 || last.0 != v.annotation {
            last = (v.annotation, ctab_find_annotation(&ct, v.annotation));
        }
        let index = last.1;
        v.marked = index as i16;
        if index >= MAX_INDICES {
            let _ = writeln!(
                r.out,
                "ERROR: index = {index} > MAX_INDICES = {MAX_INDICES}"
            );
            return Err(Fatal::Exit(1));
        }
        let Ok(k) = usize::try_from(index) else {
            continue;
        };
        if names.len() <= k {
            names.resize(k + 1, None);
        }
        if names[k].is_none() {
            names[k] = ct
                .entries
                .get(k)
                .and_then(|e| e.as_ref())
                .map(|e| String::from_utf8_lossy(&e.name).into_owned());
        }
    }
    mris.ct = Some(ct);
    Ok(names)
}

/// `-l`: the label's vertices marked 1, the others -1 (the subject's label folder first, then the
/// name as it is), and the name whose time the table gives.
fn limit_to_label(
    g: &mut Globals,
    r: &mut Run,
    s: &Subject,
    mris: &mut Mris,
    label: &str,
) -> Result<String, Fatal> {
    let dir = r.dir;
    let folder = format!("{}/{}/label", s.sdir, s.name);
    let mut fname = cut(r, format!("{folder}/{label}"), 421);
    if fio_file_exists_readable(g, dir, &fname) == 0 {
        fname = cut(r, label.to_owned(), 428);
    }
    let Some(area) = label_read(g, r.env, r.out, r.err, dir, None, &fname)? else {
        // (the message starts with the subject's name)
        let m = format!("{}: could not read label file {fname}\n", s.name);
        log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let points = usize::try_from(area.n_points).unwrap_or(0);
    for (n, lv) in area.lv.iter().take(points).enumerate() {
        if lv.vno >= mris.nvertices {
            let _ = write!(
                r.out,
                "ERROR: label point {n} has vertex number = {}, but surface only has {} vertices\n\
                 Make sure that the label and surface come from the same hemisphere of the same subject.\n\
                 Make sure that the label was created after the surface.\n",
                lv.vno, mris.nvertices
            );
            return Err(Fatal::Exit(1));
        }
    }
    for vno in 0..nverts(mris) {
        mris.vertex_mut(vno).marked = -1;
    }
    label_mark(g, &area, mris);
    let here = label.starts_with("./") || (cfg!(windows) && label.starts_with(".\\"));
    let mut full = if pathsep::is_absolute_name(label.as_bytes()) || here {
        label.to_owned()
    } else if label.contains(".label") {
        cut(r, format!("{folder}/{label}"), 471)
    } else {
        cut(r, format!("{folder}/{label}.label"), 464)
    };
    if fio_file_exists_readable(g, dir, &full) == 0 {
        full = label.to_owned();
    }
    Ok(full)
}

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// `-cortex`: the vertices of the label with an annotation (when there is one), the sum of their
/// areas (a third of each face around, in `float`) and their mean thickness.
fn cortex_measures(mris: &Mris, annotated: bool) -> (i32, f32, f32) {
    let (mut n, mut area, mut thickness) = (0i32, 0.0f32, 0.0f32);
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.marked2 == 0 || (annotated && v.annotation <= 0) {
            continue;
        }
        let t = mris.topology(vno);
        let mut own = 0.0f32;
        for &f in
            t.f.as_deref()
                .unwrap_or(&[])
                .iter()
                .take(usize::from(t.num))
        {
            let f = mris.face(f as usize);
            if f.ripflag == 0 {
                own = add(own, div(f.area, 3.0));
            }
        }
        area = add(area, own);
        n += 1;
        thickness = add(thickness, v.imag_val);
    }
    if thickness != 0.0 && n != 0 {
        thickness = div(thickness, n as f32);
    }
    (n, area, thickness)
}

/// The table's head: the run, the cortex's measures, the brain's (without `-noglobal`), the
/// columns. Gives the cortex's number of vertices and area, `-crosscheck`'s.
#[allow(clippy::too_many_arguments)]
fn table_head(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    s: &Subject,
    mris: &mut Mris,
    full_name: &str,
    cmdline: &str,
    voxelvolume: f64,
    file: &mut OutFile,
) -> Result<(i32, f32), Fatal> {
    let dir = r.dir;
    let uts = system::uname(r.env);
    let (sysname, hostname, machine) =
        uts.map_or_else(Default::default, |u| (u.sysname, u.nodename, u.machine));
    let input = o.annotation.as_deref().or(o.label.as_deref());
    let stamped = if input.is_some() {
        full_name.to_owned()
    } else {
        mris.fname.clone()
    };
    let stamp =
        ver_file_time_stamp(g, r.env, dir, r.out, &stamped).unwrap_or_else(|| "(null)".to_owned());
    let user = ver_user(g, r.env);
    let created = ver_cur_time_stamp(g, r.env);
    let text = format!(
        "# Table of FreeSurfer cortical parcellation anatomical statistics \n\
         # \n\
         # CreationTime {}\n\
         # generating_program {}\n\
         # cvs_version {version}\n\
         # mrisurf.c-cvs_version {version}\n\
         # cmdline {cmdline}\n\
         # sysname  {sysname}\n\
         # hostname {hostname}\n\
         # machine  {machine}\n\
         # user     {}\n\
         # \n\
         # SUBJECTS_DIR {}\n\
         # anatomy_type surface\n\
         # subjectname {}\n\
         # hemi {}\n\
         # AnnotationFile {}\n\
         # AnnotationFileTimeStamp {stamp}\n",
        created,
        g.progname,
        user,
        s.sdir,
        s.name,
        s.hemi,
        input.unwrap_or(&mris.fname),
        version = get_version(),
    );
    let _ = file.text.write_all(text.as_bytes());
    let (mut n, mut area, mut thickness) = (mris.nvertices, mris.total_area, None);
    if let Some(label) = &o.cortex {
        label_mark2(g, label, mris);
        let (cn, ca, ct) = cortex_measures(mris, o.annotation.is_some());
        (n, area, thickness) = (cn, ca, Some(ct));
    }
    let g6 = |x: f32| cfmt::g(f64::from(x), 6);
    let mut text = format!("# Measure Cortex, NumVert, Number of Vertices, {n}, unitless\n");
    let what = match s.surf {
        "white" => "WhiteSurfArea, White Surface Total Area",
        "pial" => "PialSurfArea, Pial Surface Total Area",
        _ => "SurfArea, Surface Total Area",
    };
    text += &format!("# Measure Cortex, {what}, {}, mm^2\n", g6(area));
    if let Some(t) = thickness {
        text += &format!(
            "# Measure Cortex, MeanThickness, Mean Thickness, {}, mm\n",
            g6(t)
        );
    }
    let _ = file.text.write_all(text.as_bytes());
    if o.global {
        let _ = writeln!(r.out, "Global");
        let xfm = format!("{}/{}/mri/transforms/talairach.xfm", s.sdir, s.name);
        let mut lta_io = GcaLtaIo { env: r.env };
        let (icv, det) = mri_estimate_tiv(g, r.out, r.err, dir, &xfm, ETIV_SCALE, &mut lta_io)?;
        let _ = writeln!(
            r.out,
            "atlas_icv (eTIV) = {} mm^3    (det: {} )",
            double_to_int_x86(icv),
            cfmt::pad(&cfmt::f(det, 6), 3)
        );
        let env = r.env;
        let mut compute = |g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write| {
            let mut io = larmorx_freesurfer_surf::coords::Io { out, err, env };
            compute_brain_volume_stats(g, sg, &mut io, dir, s.name, s.sdir)
        };
        let v = read_cached_brain_volume_stats(g, r.out, r.err, dir, s.name, s.sdir, &mut compute)?;
        let mut text = String::from(if sub64(voxelvolume, 1.0).abs() > 0.01 {
            "# BrainVolStatsFixed see surfer.nmr.mgh.harvard.edu/fswiki/BrainVolStatsFixed\n"
        } else {
            "# BrainVolStatsFixed-NotNeeded because voxelvolume=1mm3\n"
        });
        for (what, x) in [
            ("BrainSeg, BrainSegVol, Brain Segmentation Volume", v[0]),
            (
                "BrainSegNotVent, BrainSegVolNotVent, Brain Segmentation Volume Without Ventricles",
                v[1],
            ),
            (
                "BrainSegNotVentSurf, BrainSegVolNotVentSurf, Brain Segmentation Volume Without Ventricles from Surf",
                v[14],
            ),
            ("Cortex, CortexVol, Total cortical gray matter volume", v[7]),
            (
                "SupraTentorial, SupraTentorialVol, Supratentorial volume",
                v[2],
            ),
            (
                "SupraTentorialNotVent, SupraTentorialVolNotVent, Supratentorial volume",
                v[3],
            ),
            (
                "EstimatedTotalIntraCranialVol, eTIV, Estimated Total Intracranial Volume",
                icv,
            ),
        ] {
            text += &format!("# Measure {what}, {}, mm^3\n", cfmt::f(x, 6));
        }
        let _ = file.text.write_all(text.as_bytes());
    }
    let _ = file.text.write_all(columns().as_bytes());
    // `fclose(fp)`
    let _ = file.text.flush();
    Ok((n, area))
}

/// Each structure's statistics, by its mark.
struct Sums {
    rows: Vec<Row>,
}

/// The statistics of every mark from 0: a face gives a third of its area times its corners' mean
/// thickness to each corner's volume, on the white and on the pial surface (their half is the
/// volume, unless the vertices' own volumes are given), and a third of its area on the surface
/// asked for to each corner's area.
fn measure(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    o: &Options,
    mris: &mut Mris,
    volumes: Option<&Mri>,
) -> Result<Sums, Fatal> {
    let marks: Vec<i32> = (0..nverts(mris))
        .map(|v| i32::from(mris.vertex(v).marked))
        .collect();
    let n = usize::try_from(marks.iter().copied().max().unwrap_or(-1) + 1).unwrap_or(0);
    let mut rows = vec![Row::default(); n];
    let faces = usize::try_from(mris.nfaces).unwrap_or(0);
    if volumes.is_none() {
        for which in [WHITE_VERTICES, PIAL_VERTICES] {
            restore_vertex_positions(g, &mut r.io(), mris, which)?;
            compute_metric_properties(g, sg, &mut r.io(), mris)?;
            for fno in 0..faces {
                let f = mris.face(fno);
                if f.ripflag != 0 {
                    continue;
                }
                let mut thick = 0.0f64;
                for &v in &f.v {
                    thick = add64(thick, f64::from(mris.vertex(v as usize).imag_val));
                }
                let volume = mul64(div64(thick, 3.0), f64::from(f.area));
                let third = div64(volume, 3.0);
                for &v in &f.v {
                    if let Ok(m) = usize::try_from(marks[v as usize]) {
                        rows[m].volume = add64(rows[m].volume, third);
                    }
                }
            }
        }
        for row in &mut rows {
            row.volume = div64(row.volume, 2.0);
        }
    }
    restore_vertex_positions(g, &mut r.io(), mris, ORIGINAL_VERTICES)?;
    compute_metric_properties(g, sg, &mut r.io(), mris)?;
    for fno in 0..faces {
        let f = mris.face(fno);
        if f.ripflag != 0 {
            continue;
        }
        let third = f64::from(div(f.area, 3.0));
        for &v in &f.v {
            if let Ok(m) = usize::try_from(marks[v as usize]) {
                rows[m].area = add64(rows[m].area, third);
            }
        }
    }
    // the thickness: `-i`'s range by default (FS-1638), every vertex with `reproduce`
    let range = o.range.filter(|_| !g.notices.reproduce());
    let within = |t: f32| range.is_none_or(|(low, high)| !(t < low || t > high));
    let mut counted = vec![0i32; n];
    for (vno, &m) in marks.iter().enumerate() {
        let Ok(m) = usize::try_from(m) else { continue };
        rows[m].vertices += 1;
        let t = mris.vertex(vno).imag_val;
        if within(t) {
            rows[m].thickness = add64(rows[m].thickness, f64::from(t));
            counted[m] += 1;
        }
    }
    for (row, &c) in rows.iter_mut().zip(&counted) {
        if c != 0 {
            row.thickness = div64(row.thickness, f64::from(c));
        }
    }
    for (vno, &m) in marks.iter().enumerate() {
        let Ok(m) = usize::try_from(m) else { continue };
        let t = mris.vertex(vno).imag_val;
        if within(t) {
            let d = sub64(f64::from(t), rows[m].thickness);
            rows[m].variance = add64(rows[m].variance, mul64(d, d));
        }
    }
    for (row, &c) in rows.iter_mut().zip(&counted) {
        if c != 0 {
            row.variance = div64(row.variance, f64::from(c));
        }
    }
    // `MRIScomputeAbsoluteCurvatureMarked` of the mean and Gaussian curvatures and
    // `MRIScomputeCurvatureIndicesMarked`, every mark in one pass over the vertices (each mark's
    // sums in FreeSurfer's order)
    for (vno, &m) in marks.iter().enumerate() {
        let Ok(m) = usize::try_from(m) else { continue };
        let v = mris.vertex(vno);
        let row = &mut rows[m];
        let rectified = |x: f32| f64::from(mul(x.abs(), v.area));
        row.mean_curvature = add64(row.mean_curvature, rectified(v.H));
        row.gaussian_curvature = add64(row.gaussian_curvature, rectified(v.K));
        let area = f64::from(v.area);
        if v.K > 0.0 {
            row.intrinsic = add64(mul64(f64::from(v.K), area), row.intrinsic);
        }
        let (kmax, kmin) = (f64::from(v.k1).abs(), f64::from(v.k2).abs());
        row.folding = add64(mul64(mul64(area, kmax), sub64(kmax, kmin)), row.folding);
        if let Some(volumes) = volumes {
            let x = mri_get_vox_val(g, r.err, volumes, vno as i32, 0, 0, 0, 0)?;
            row.volume = add64(row.volume, f64::from(x));
        }
    }
    let four_pi = 4.0 * std::f64::consts::PI;
    for row in &mut rows {
        let n = f64::from(row.vertices);
        row.mean_curvature = div64(row.mean_curvature, n);
        row.gaussian_curvature = div64(row.gaussian_curvature, n);
        row.intrinsic = div64(row.intrinsic, four_pi);
        row.folding = div64(row.folding, four_pi);
    }
    Ok(Sums { rows })
}

/// `-crosscheck`: the structures' vertices and area against the cortex's.
fn crosscheck(r: &mut Run, vertices: (i32, i32), areas: (f32, f32)) -> Result<(), Fatal> {
    if vertices.0 != vertices.1 {
        let _ = writeln!(
            r.out,
            "ERROR: cross-check failed! dofs_total={} != num_cortex_vertices={}",
            vertices.0, vertices.1
        );
        return Err(Fatal::Exit(1));
    }
    let whole = |x: f32| double_to_int_x86(f64::from(x));
    let (sum, cortex) = (whole(areas.0), whole(areas.1));
    if ![0, 1, -1].iter().any(|d| sum.wrapping_add(*d) == cortex) {
        let _ = writeln!(
            r.out,
            "ERROR: cross-check failed! areas_total={sum} != total_cortex_area={cortex}"
        );
        return Err(Fatal::Exit(1));
    }
    let _ = writeln!(r.out, "INFO: cross-check passed");
    Ok(())
}

fn whole(g: &mut Globals, r: &mut Run, args: &[String], files: &mut Files) -> Result<(), Fatal> {
    let mut rest = program::start(g, r, NAME, args)?;
    let argv: Vec<String> = std::iter::once(g.progname.clone())
        .chain(rest.iter().cloned())
        .collect();
    let cmdline = argv2cmdline(&argv);
    let started = Instant::now();
    let seconds = || cfmt::g(started.elapsed().as_millis() as f64 / 1000.0, 6);
    let mut o = Options::default();
    while !rest.is_empty() && rest[0].starts_with('-') {
        let n = get_option(g, r, &mut o, &rest)?;
        let take = (1 + n).min(rest.len());
        rest.drain(..take);
    }
    if rest.len() < 2 {
        return Err(print_help(g, r));
    }
    if rest.len() > 3 {
        let _ = r
            .err
            .write_all(b"\nFlagged-options must go first in argument list.\n\n");
        return Err(print_help(g, r));
    }
    let sdir = match o.sdir.take().filter(|s| !s.is_empty()) {
        Some(s) => s,
        None => match r.env.get("SUBJECTS_DIR") {
            Some(s) => {
                let s = s.to_string_lossy().into_owned();
                subjects_dir(g, r, &s)?
            }
            None => {
                return Err(stop(
                    g,
                    r,
                    ERROR_BADPARM,
                    "SUBJECTS_DIR not defined in environment.\n",
                ));
            }
        },
    };
    let s = Subject {
        sdir: &sdir,
        name: &rest[0],
        hemi: &rest[1],
        surf: rest.get(2).map_or("white", String::as_str),
    };
    let dir = r.dir;
    let surf_file = |name: &str| format!("{sdir}/{}/surf/{}.{name}", s.name, s.hemi);
    cut(r, format!("{sdir}/{}/mri/wm", s.name), 183);
    let fname = cut(r, surf_file(s.surf), 202);
    let _ = writeln!(r.err, "reading input surface {fname}...");
    let mut sg = SurfGlobals::default();
    let Some(mut mris) = readwrite::read(g, &mut sg, &mut r.io(), dir, &fname, true)? else {
        let what = format!("could not read surface file {fname}");
        return Err(stop(g, r, ERROR_NOFILE, &what));
    };
    let voxelvolume = f64::from(mris.vg.xsize * mris.vg.ysize * mris.vg.zsize);
    if mris.group_avg_vtxarea_loaded != 0 {
        let _ = write!(
            r.out,
            "\nERROR: subject {} is an average subject. mris_anatomical_stats\n\
             cannot currently be used with an average subject. \n\n",
            s.name
        );
        return Err(Fatal::Exit(1));
    }
    let _ = writeln!(r.out, "Time {}", seconds());
    let _ = r.out.flush();
    let volumes = if o.th3 {
        Some(vertex_volumes(g, &mut sg, r, &s)?)
    } else {
        None
    };
    save_vertex_positions(g, &mut r.io(), &mut mris, ORIGINAL_VERTICES)?;
    save_vertex_positions(g, &mut r.io(), &mut mris, TMP_VERTICES)?;
    for (what, name, which, line) in [
        ("pial", &o.pial, PIAL_VERTICES, 262),
        ("white", &o.white, WHITE_VERTICES, 271),
    ] {
        let fname = cut(r, surf_file(name), line);
        let _ = writeln!(r.err, "reading input {what} surface {fname}...");
        if read_vertex_positions(g, &mut sg, &mut r.io(), dir, &mut mris, &fname)? != NO_ERROR {
            let what = format!("could not read surface file {fname}");
            return Err(stop(g, r, ERROR_NOFILE, &what));
        }
        save_vertex_positions(g, &mut r.io(), &mut mris, which)?;
    }
    restore_vertex_positions(g, &mut r.io(), &mut mris, TMP_VERTICES)?;
    compute_metric_properties(g, &mut sg, &mut r.io(), &mut mris)?;
    let read = read_curvature_file(
        g,
        &mut sg,
        &mut r.io(),
        dir,
        &mut mris,
        &o.thickness,
        None,
        None,
    )?;
    if read != NO_ERROR {
        g.notices.add(
            &FS_1636,
            format!(
                "{NAME}: the thickness file {} cannot be read: FreeSurfer reports thicknesses of 0",
                o.thickness
            ),
        );
        if !g.notices.reproduce() {
            let what = format!("could not read thickness file {}", o.thickness);
            return Err(stop(g, r, ERROR_NOFILE, &what));
        }
    }
    if o.nsmooth > 0 {
        let _ = writeln!(
            r.out,
            "Smooth thickness and area map with {} iterations on surface",
            o.nsmooth
        );
        // (FreeSurfer smooths the vertices' areas too, which it then computes again)
        let mut t: Vec<f32> = (0..nverts(&mris)).map(|v| mris.vertex(v).curv).collect();
        smooth_values(&mris, &mut t, o.nsmooth);
        for (vno, t) in t.into_iter().enumerate() {
            mris.vertex_mut(vno).curv = t;
        }
    }
    copy_curvature_to_imag_values(&mut mris);
    set_neighborhood_size_and_dist(g, &mut sg, &mut r.io(), &mut mris, 2)?;
    compute_second_fundamental_form(g, &mut sg, &mut r.io(), dir, &mut mris)?;
    let mut unwritten = false;
    let mut names = match o.annotation.as_deref() {
        Some(a) => annotate(g, &mut sg, r, &o, &mut mris, a, &mut unwritten)?,
        None => Vec::new(),
    };
    let histogram = match o.histogram.as_deref() {
        Some(_) => {
            let mut fname = cut(r, format!("{sdir}/{}/mri/{}", s.name, o.volume), 377);
            if o.mgz {
                fname.push_str(".mgz");
            }
            let _ = writeln!(r.err, "reading volume {fname}...");
            if mri_read_volume(g, r.out, r.err, r.env, dir, &fname)?.is_none() {
                let what = format!("could not read input volume {fname}");
                return Err(stop(g, r, ERROR_NOFILE, &what));
            }
            Some(histo_alloc(g, r.err, 256)?)
        }
        None => None,
    };
    if let Some(name) = o.log.as_deref() {
        files.log = OutFile::open(g, dir, name, true);
        if files.log.is_none() {
            let what = format!("could not open log file {name}");
            return Err(stop(g, r, ERROR_NOFILE, &what));
        }
    }
    let full_name = if let Some(label) = o.label.as_deref() {
        let full = limit_to_label(g, r, &s, &mut mris, label)?;
        if names.len() < 2 {
            names.resize(2, None);
        }
        names[1] = Some(label.to_owned());
        names[0] = None;
        full
    } else if let Some(a) = o.annotation.as_deref() {
        read_annotation_getfilename(g, &mut r.io(), dir, Some(&mris), a)?.1
    } else {
        for vno in 0..nverts(&mris) {
            mris.vertex_mut(vno).marked = 0;
        }
        names = vec![Some(mris.fname.clone())];
        String::new()
    };
    let st = Structures { names, full_name };
    if o.tabular {
        let _ = r.out.write_all(TABULAR_HEAD.as_bytes());
    }
    let mut cortex = (0i32, 0.0f32);
    if let Some(name) = o.table.as_deref() {
        let Some(mut file) = OutFile::open(g, dir, name, false) else {
            let what = format!("couldn't open file {name}");
            return Err(stop(g, r, ERROR_NOFILE, &what));
        };
        let head = table_head(
            g,
            &mut sg,
            r,
            &o,
            &s,
            &mut mris,
            &st.full_name,
            &cmdline,
            voxelvolume,
            &mut file,
        );
        files.table = Some(file);
        cortex = head?;
    }
    let sums = measure(g, &mut sg, r, &o, &mut mris, volumes.as_ref())?;
    if o.range.is_some() {
        g.notices.add(
            &FS_1638,
            format!("{NAME}: -i limits the mean thickness and its deviation (FreeSurfer takes every vertex)"),
        );
    }
    let mut total = (0i32, 0.0f32);
    let mut logged = 0;
    for (row, name) in sums.rows.iter().zip(&st.names) {
        let Some(name) = name.as_deref() else {
            continue;
        };
        if row.vertices == 0 || NOT_CORTEX.contains(&name) {
            continue;
        }
        total.0 = total.0.wrapping_add(row.vertices);
        total.1 = add64(f64::from(total.1), row.area) as f32;
        if let Some(f) = &mut files.table {
            let base = fio_basename(Some(name), None).unwrap_or_default();
            let _ = f.text.write_all(row.table_line(&base).as_bytes());
            let _ = f.text.flush();
        }
        let line = if o.tabular {
            row.tabular_line(name)
        } else {
            row.sentences(name)
        };
        let _ = r.out.write_all(line.as_bytes());
        if let Some(f) = &mut files.log {
            logged += 1;
            if logged == 2 {
                g.notices.add(
                    &FS_1637,
                    format!("{NAME}: -log with more than one structure: FreeSurfer closes the log after the first and aborts at the second"),
                );
                if g.notices.reproduce() {
                    r.lost = true;
                    let _ = r
                        .err
                        .write_all(b"free(): double free detected in tcache 2\n");
                    return Err(Fatal::Exit(program::ABORT));
                }
            }
            let _ = f
                .text
                .write_all(row.log_lines(s.name, o.noheader).as_bytes());
            // `fclose(log_fp)`
            let _ = f.text.flush();
        }
    }
    if o.crosscheck {
        crosscheck(r, (total.0, cortex.0), (total.1, cortex.1))?;
    }
    if let (Some(h), Some(name)) = (&histogram, o.histogram.as_deref()) {
        let _ = writeln!(r.err, "plotting gray matter histogram to file {name}...");
        histo_plot(h, dir, name);
    }
    let _ = writeln!(r.out, "exec_time_sec {}", seconds());
    let _ = r.out.flush();
    let _ = writeln!(r.out, "mris_anatomical_stats done");
    larmorx_freesurfer_core::leave::leave(mris);
    if unwritten {
        g.notices.add(
            &FS_1642,
            format!("{NAME}: the colour table was not written: FreeSurfer ends with status 0"),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}
