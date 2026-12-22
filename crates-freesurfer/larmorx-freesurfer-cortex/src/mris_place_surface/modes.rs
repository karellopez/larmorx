// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The modes of `mris_place_surface` that compute one map of a placed surface and end the program
//! (`mris_place_surface.cpp` 1462-1566): `--thickness`, `--curv-map` and `--area-map`, run by the
//! option parser where they stand (the options after their arguments are never looked at).
//!
//! Defects: FS-1554 (a number that does not read is used unset).

use std::io::Write;

use larmorx_core::defects::FS_1554;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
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
use larmorx_freesurfer_surf::props10::mris_average_curvatures;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::views::ORIGINAL_VERTICES;
use larmorx_freesurfer_surf::vpos::read_vertex_positions;

use super::main::{NAME, Run};
use super::options::{scan_d, scan_f};

/// The surface `name`, read whole; status 1 when it does not read.
fn read(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    name: &str,
) -> Result<Mris, Fatal> {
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
    std::mem::forget(surf);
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
        let _ = r.out.write_all(
            b"ERROR: usage --thickness white pial nbhd_size(20) maxthickness(5) out\n",
        );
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
/// (`MRISwriteArea`); status 0, 1 when a file does not read or write.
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
    if write_area(g, &mut io, r.dir, &mut surf, &args[1])? != 0 {
        return Err(Fatal::Exit(1));
    }
    Ok(end(surf))
}
