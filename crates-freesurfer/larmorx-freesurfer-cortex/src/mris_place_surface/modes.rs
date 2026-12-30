// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The modes of `mris_place_surface` that compute one map of a placed surface and end the program
//! (`mris_place_surface.cpp` 1462-1537): `--thickness`, `--curv-map` and `--area-map`, run by the
//! option parser where they stand (the options after their arguments are never looked at); and
//! `--fit` (1538-1599), which moves a surface by the forces between its own edges and faces.
//!
//! Defects: FS-1554 (a number that does not read is used unset), FS-1868 (`--fit`'s input files not
//! checked), FS-1869 (its target surface never read), FS-1558 (an output that cannot be written).

use larmorx_core::defects::{FS_1554, FS_1558, FS_1868, FS_1869, FS_2250};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_deform::parms::{INTEGRATE_MOMENTUM, IntegrationParms, NO_PROJECTION};
use larmorx_freesurfer_deform::position::{PlaceArgs, position_surface};
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::curvfile::{write_area, write_curvature};
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::set_neighborhood_size_and_dist;
use larmorx_freesurfer_surf::positions::save_vertex_positions;
use larmorx_freesurfer_surf::props3::measure_cortical_thickness;
use larmorx_freesurfer_surf::props5::use_mean_curvature;
use larmorx_freesurfer_surf::props6::compute_second_fundamental_form;
use larmorx_freesurfer_surf::props10::{
    mris_average_curvatures, mris_edge_metric, mris_edge_stats, mris_face_metric,
    mris_pretty_print_surf_quality_stats,
};
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::views::{ORIGINAL_VERTICES, TARGET_VERTICES};
use larmorx_freesurfer_surf::vpos::read_vertex_positions;

use super::main::{NAME, Run};
use super::options::{scan_d, scan_f};

/// The surface `name`, read whole; status 1 when it does not read.
fn read(g: &mut Globals, sg: &mut SurfGlobals, r: &mut Run, name: &str) -> Result<Mris, Fatal> {
    let env = r.env.clone();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    readwrite::read(g, sg, &mut io, r.dir, name, true)?.ok_or(Fatal::Exit(1))
}

/// A number the mode reads into a variable never set before: FS-1554.
fn unset(g: &mut Globals, r: &mut Run, opt: &str, what: &str, s: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1554,
        format!("{NAME}: {opt}'s {what} '{s}' is not a number: FreeSurfer uses what its stack held (0 in reproduce)"),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(r.err, "ERROR: {opt}: the {what} {s} is not a number");
    Err(Fatal::Exit(1))
}

/// A mode's end: status 0, the surface left to the process's end (FreeSurfer's `exit(0)`).
fn end(surf: Mris) -> Fatal {
    larmorx_freesurfer_core::leave::leave(surf);
    Fatal::Exit(0)
}

/// `--thickness <white> <pial> <nbhd size> <max> <out>` (`args`: what follows the option): the
/// white surface with its positions kept as the original ones and the pial one's read into the
/// current ones, `MRISmeasureCorticalThickness`, the curvature file; status 0, 1 when a file does
/// not read or write.
pub fn thickness(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    args: &[String],
) -> Result<Fatal, Fatal> {
    if args.len() < 5 {
        let _ = r
            .out
            .write_all(b"ERROR: usage --thickness white pial nbhd_size(20) maxthickness(5) out\n");
        return Err(Fatal::Exit(1));
    }
    let mut surf = read(g, sg, r, &args[0])?;
    let env = r.env.clone();
    {
        let mut io = Io {
            out: &mut *r.out,
            err: &mut *r.err,
            env: &env,
        };
        compute_metric_properties(g, sg, &mut io, &mut surf)?;
        save_vertex_positions(g, &mut io, &mut surf, ORIGINAL_VERTICES)?;
        if read_vertex_positions(g, sg, &mut io, r.dir, &mut surf, &args[1])? != 0 {
            return Err(Fatal::Exit(1));
        }
        compute_metric_properties(g, sg, &mut io, &mut surf)?;
    }
    let size = match scan_d(g, &args[2]) {
        Some(n) => n,
        None => {
            unset(g, r, "--thickness", "neighbourhood size", &args[2])?;
            0
        }
    };
    let max = match scan_f(g, &args[3]) {
        Some(x) => x,
        None => {
            unset(g, r, "--thickness", "maximum thickness", &args[3])?;
            0.0
        }
    };
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    measure_cortical_thickness(g, &mut io, &mut surf, size, max);
    if write_curvature(g, &mut io, r.dir, &mut surf, &args[4], None)? != 0 {
        return Err(Fatal::Exit(1));
    }
    Ok(end(surf))
}

/// `--curv-map <surf> <nbrs> <averages> <out>`: `insurf  <surf>, nbrs <n>, curvature_avgs <n>`,
/// the neighbourhood set (above 1), the second fundamental form, the mean curvature averaged, the
/// curvature file; status 0, 1 when a file does not read or write.
pub fn curv_map(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    nbrs: &mut i32,
    args: &[String],
) -> Result<Fatal, Fatal> {
    if args.len() < 4 {
        let _ = r
            .out
            .write_all(b"ERROR: usage --curv-map surf nbrs(2) curvature_avgs(10) out\n");
        return Err(Fatal::Exit(1));
    }
    let mut surf = read(g, sg, r, &args[0])?;
    if let Some(n) = scan_d(g, &args[1]) {
        *nbrs = n;
    }
    let avgs = match scan_d(g, &args[2]) {
        Some(n) => n,
        None => {
            unset(g, r, "--curv-map", "number of averages", &args[2])?;
            0
        }
    };
    let _ = writeln!(
        r.out,
        "insurf  {}, nbrs {nbrs}, curvature_avgs {avgs}",
        args[0]
    );
    let env = r.env.clone();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    if *nbrs > 1 {
        set_neighborhood_size_and_dist(g, sg, &mut io, &mut surf, *nbrs)?;
    }
    compute_metric_properties(g, sg, &mut io, &mut surf)?;
    compute_second_fundamental_form(g, sg, &mut io, r.dir, &mut surf)?;
    use_mean_curvature(&mut surf);
    mris_average_curvatures(&mut surf, avgs);
    if write_curvature(g, &mut io, r.dir, &mut surf, &args[3], None)? != 0 {
        return Err(Fatal::Exit(1));
    }
    Ok(end(surf))
}

/// `--area-map <surf> <out>`: the surface's metric properties and its vertices' areas
/// (`MRISwriteArea`); status 0, 1 when the surface does not read. FS-2250: a map that cannot be written ends FreeSurfer
/// with status 0 (`MRISwriteArea` does not say it); 1 by default.
pub fn area_map(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    args: &[String],
) -> Result<Fatal, Fatal> {
    if args.len() < 2 {
        let _ = r.out.write_all(b"ERROR: usage --area surf out\n");
        return Err(Fatal::Exit(1));
    }
    let mut surf = read(g, sg, r, &args[0])?;
    let env = r.env.clone();
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
    };
    compute_metric_properties(g, sg, &mut io, &mut surf)?;
    g.gerror = NO_ERROR;
    write_area(g, &mut io, r.dir, &mut surf, &args[1])?;
    if g.gerror != NO_ERROR {
        g.notices.add(
            &FS_2250,
            format!(
                "{NAME} --area-map: {} could not be written (FreeSurfer ends with status 0)",
                args[1]
            ),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(end(surf))
}

/// `--fit <surf> <volume> <target surf> <location> <hinge> <spring_nzr> <repulse> <iterations>
/// <out>`: the surface moved `<iterations>` times ([`position_surface`], 10 steps each) by the
/// pull of its own start, its hinges, its edges as springs of their mean length and the push
/// between near vertices; its quality before, after each time and at the end; status 0.
///
/// FS-1869: the target surface is never read (the source says "ignore for now"): the pull is
/// towards the surface's own start, kept in both modes, noted. FS-1868: FreeSurfer crashes
/// (status 139) without the surface or the volume; larmorx ends with status 1 by default.
/// FS-1558: a surface that cannot be written.
pub fn fit(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    args: &[String],
) -> Result<Fatal, Fatal> {
    if args.len() < 9 {
        let _ = r.out.write_all(
            b"ERROR: usage --fit inputsurf mri targsurf loc hin nzr rep iters outsurf\n",
        );
        return Err(Fatal::Exit(1));
    }
    let mut fp = IntegrationParms {
        projection: NO_PROJECTION,
        tol: 1e-4,
        dt: 0.5,
        base_dt: 0.5,
        integration_type: INTEGRATE_MOMENTUM,
        dt_increase: 1.0,
        dt_decrease: 0.5,
        error_ratio: 50.0,
        niterations: 10,
        ..Default::default()
    };
    let env = r.env.clone();
    macro_rules! io {
        () => {
            Io {
                out: &mut *r.out,
                err: &mut *r.err,
                env: &env,
            }
        };
    }
    let missing = |g: &mut Globals, what: &str, name: &str| {
        g.notices.add(
            &FS_1868,
            format!("{NAME} --fit: the {what} {name} does not read: FreeSurfer goes on without it and crashes (status 139)"),
        );
        if g.notices.reproduce() {
            Fatal::Exit(139)
        } else {
            Fatal::Exit(1)
        }
    };
    let surf = readwrite::read(g, sg, &mut io!(), r.dir, &args[0], true)?;
    if surf.is_none() && !g.notices.reproduce() {
        return Err(missing(g, "surface", &args[0]));
    }
    let volume = mri_read_volume(g, r.out, r.err, &env, r.dir, &args[1])?;
    let Some(mut surf) = surf else {
        return Err(missing(g, "surface", &args[0]));
    };
    if volume.is_none() && !g.notices.reproduce() {
        return Err(missing(g, "volume", &args[1]));
    }
    g.notices.add(
        &FS_1869,
        format!("{NAME} --fit: the target surface {} is not read, as in FreeSurfer: the location's force pulls each vertex back to where it started", args[2]),
    );
    save_vertex_positions(g, &mut io!(), &mut surf, TARGET_VERTICES)?;
    let mut a = PlaceArgs::default();
    for (k, to) in [
        (3, &mut fp.l_location),
        (4, &mut a.l_hinge),
        (5, &mut a.l_spring_nzr),
        (6, &mut fp.l_repulse),
    ] {
        if let Some(v) = scan_f(g, &args[k]) {
            *to = v;
        }
    }
    let times = match scan_d(g, &args[7]) {
        Some(n) => n,
        None => {
            unset(g, r, "--fit", "number of iterations", &args[7])?;
            0
        }
    };
    let quality = |g: &mut Globals, sg: &mut SurfGlobals, io: &mut Io, surf: &mut Mris| {
        let mut text = Vec::new();
        mris_pretty_print_surf_quality_stats(g, sg, io, &mut text, surf)?;
        let _ = io.out.write_all(&text);
        let _ = io.out.flush();
        Ok::<(), Fatal>(())
    };
    {
        let mut io = io!();
        compute_metric_properties(g, sg, &mut io, &mut surf)?;
        mris_face_metric(sg, &mut io, &mut surf);
        mris_edge_metric(g, sg, &mut io, &mut surf)?;
        quality(g, sg, &mut io, &mut surf)?;
        if a.l_spring_nzr > 0.0 {
            let mean = mris_edge_stats(g, sg, &mut io, &mut surf, 0, None)?.map_or(0.0, |s| s[1]);
            a.l_spring_nzr_len = mean as f32;
            let _ = writeln!(io.out, "edge len {}", larmorx_core::cfmt::g(mean, 6));
        }
    }
    for n in 1..=times {
        let _ = writeln!(
            r.out,
            "#@# nthiter {n} ===================================="
        );
        let _ = r.out.flush();
        let Some(volume) = volume.as_ref() else {
            let _ = r.out.write_all(b"Entering MRISpositionSurface()\n");
            return Err(missing(g, "volume", &args[1]));
        };
        position_surface(
            g,
            sg,
            &mut io!(),
            r.dir,
            &mut surf,
            volume,
            volume,
            &mut fp,
            a,
            None,
            &mut r.trace,
        )?;
        let mut io = io!();
        compute_metric_properties(g, sg, &mut io, &mut surf)?;
        quality(g, sg, &mut io, &mut surf)?;
    }
    quality(g, sg, &mut io!(), &mut surf)?;
    // (`MRISwrite` answers 1 for an STL file it has written)
    let e = readwrite::write(g, &mut io!(), r.dir, &mut surf, &args[8])?;
    if (e != 0) != args[8].to_ascii_lowercase().ends_with(".stl") {
        g.notices.add(
            &FS_1558,
            format!(
                "{NAME} --fit: {} could not be written (FreeSurfer ends with status 0)",
                args[8]
            ),
        );
        if !g.notices.reproduce() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(end(surf))
}
