// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Where `mris_register`'s time goes (relay 79 of track C): the pieces of one step of its
//! integration, each timed alone on a hemisphere at the state of the first epoch.
//!
//! ```text
//! fs_register_timing <surf folder>/lh.sphere <template> <threads> [rounds]
//! ```

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_deform::averages::{Averager, average_gradients};
use larmorx_freesurfer_deform::corr::{correlation_error, correlation_term};
use larmorx_freesurfer_deform::linemin::{
    apply_gradient, line_minimize, sse_as_though_gradient_applied,
};
use larmorx_freesurfer_deform::parms::IntegrationParms;
use larmorx_freesurfer_deform::project::project_surface;
use larmorx_freesurfer_deform::sse::{compute_sse, distance_error, spring_energy};
use larmorx_freesurfer_deform::trial::Mesh;
use larmorx_freesurfer_deform::{areaterms, dxyz, trial};
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mrisp::mrisp_read;
use larmorx_freesurfer_surf::mrisp_make::{BlurTables, Map, blur};
use larmorx_freesurfer_surf::{
    curvfile, metric, mp, nbhd, positions, project, props7, readwrite, valmarks, views, vpos,
};

fn parms_for_steps(p: &mut IntegrationParms) {
    p.integration_type = 0;
}

fn work(g: &mut Globals, io: &mut Io, a: &[String]) -> Result<(), Fatal> {
    let rounds: usize = a.get(3).map_or(5, |r| r.parse().unwrap());
    let mut sg = SurfGlobals::default();
    let sg = &mut sg;
    let mut mris = readwrite::read(g, sg, io, None, &a[0], true)?.expect("a sphere");
    let mris = &mut mris;
    nbhd::reset_neighborhood_size(g, io, mris, 1)?;
    project::project_onto_sphere_src_dst(g, io, mris, true, 100.0)?;
    mris.status = MrisStatus::PARAMETERIZED_SPHERE;
    mp::compute_metric_properties(g, sg, io, mris)?;
    metric::scale_distances(mris, 1.0);
    vpos::read_original_properties(g, sg, io, None, mris, Some("smoothwm"))?;
    vpos::read_canonical_coordinates(g, sg, io, None, mris, "sphere")?;
    nbhd::reset_neighborhood_size(g, io, mris, 3)?;
    let avg = mris.avg_nbrs;
    nbhd::reset_neighborhood_size(g, io, mris, 1)?;
    metric::compute_original_vertex_distances(g, io, mris)?;
    curvfile::read_curvature_file(g, sg, io, None, mris, "lh.sulc", None, None)?;
    metric::normalize_curvature(io, mris, 0);
    mris.avg_nbrs = avg;
    let atlas = mrisp_read(g, io, None, &a[1])?.expect("a template");
    let mut t = BlurTables::default();
    let b = blur(g, io, &mut t, &atlas, None, 4.0, 3)?;
    let b = blur(g, io, &mut t, &atlas, Some(b), 4.0, 4)?;
    let mut p = IntegrationParms {
        mrisp_template: Some(Map(b)),
        frame_no: 3,
        l_corr: 1.0,
        l_dist: 5.0,
        l_parea: 0.2,
        l_nlarea: 1.0,
        projection: 3,
        ..IntegrationParms::default()
    };
    sg.mp_retain();
    sg.ring_retain(mris);
    mp::compute_metric_properties(g, sg, io, mris)?;
    valmarks::clear_gradient(mris);
    let mut times: Vec<(&str, Vec<f64>)> = Vec::new();
    macro_rules! time {
        ($name:literal, $e:expr) => {{
            let t = Instant::now();
            let r = $e;
            let s = t.elapsed().as_secs_f64() * 1e3;
            match times.iter_mut().find(|x| x.0 == $name) {
                Some(x) => x.1.push(s),
                None => times.push(($name, vec![s])),
            }
            r
        }};
    }
    let averager = time!("numbering", Averager::of(mris));
    let mut mesh = time!("mesh", Mesh::of(g, io, mris, &p));
    for _ in 0..rounds {
        valmarks::clear_gradient(mris);
        time!(
            "distance term",
            dxyz::distance_term(g, sg, io, None, mris, &mut p)?
        );
        let k = sg.neg_area_k;
        time!(
            "area terms",
            areaterms::angle_area_terms(g, io.out, mris, &p, k)
        );
        time!("correlation term", correlation_term(g, io, mris, &p)?);
        time!("averages 1", props7::average_gradients(g, sg, io, mris, 1));
        time!(
            "averages 64",
            props7::average_gradients(g, sg, io, mris, 64)
        );
        time!(
            "averages 1024",
            props7::average_gradients(g, sg, io, mris, 1024)
        );
        let a = averager.as_ref();
        time!(
            "numbered averages 1",
            average_gradients(g, sg, io, mris, a, 1)
        );
        time!(
            "numbered averages 64",
            average_gradients(g, sg, io, mris, a, 64)
        );
        time!(
            "numbered averages 1024",
            average_gradients(g, sg, io, mris, a, 1024)
        );
        time!(
            "mesh: sse along the line",
            mesh.as_mut().map(|m| m.sse_at(g, sg, io, mris, &p, 0.01))
        );
        time!(
            "mesh: sse here",
            mesh.as_mut().map(|m| m.sse_here(g, sg, io, mris, &p))
        );
        time!("apply", apply_gradient(g, io, mris, 0.01)?);
        time!("project", project_surface(g, sg, io, mris)?);
        time!(
            "metric properties",
            mp::compute_metric_properties(g, sg, io, mris)?
        );
        time!("sse: whole", compute_sse(g, sg, io, mris, &mut p)?);
        time!("sse: distances", distance_error(g, io, mris, &mut p)?);
        time!("sse: correlation", correlation_error(g, io, mris, &mut p)?);
        time!(
            "sse: nonlinear area",
            areaterms::nonlinear_area_sse(mris, 1.0, k, g.threads, &g.libm_original())
        );
        time!("sse: spring", spring_energy(mris));
        time!("restore", metric::restore_old_positions(g, io, mris)?);
        positions::save_vertex_positions(g, io, mris, views::TMP_VERTICES)?;
    }
    // the mesh's errors beside the surface's own, where it stands and along the line
    mp::compute_metric_properties(g, sg, io, mris)?;
    for dt in [0.0, 1e-3, 0.1, 1.0, 10.0] {
        let (from_mesh, from_surface) = if dt == 0.0 {
            let k = mesh.as_mut().map(|m| m.sse_here(g, sg, io, mris, &p));
            let k = k.transpose()?.flatten();
            (k, compute_sse(g, sg, io, mris, &mut p)?)
        } else {
            let k = mesh.as_mut().map(|m| {
                m.new_line();
                m.sse_at(g, sg, io, mris, &p, dt)
            });
            let s = sse_as_though_gradient_applied(g, sg, io, mris, dt, &mut p)?;
            (k.transpose()?.flatten(), s)
        };
        let same = from_mesh.map(f64::to_bits) == Some(from_surface.to_bits());
        eprintln!("step {dt}: surface {from_surface:e}, mesh {from_mesh:?}, same bits: {same}");
    }
    // whole steps, the way an integration takes them
    parms_for_steps(&mut p);
    time!("begin", trial::begin(g, sg, io, mris, &mut p)?);
    for _ in 0..rounds {
        for (name, n) in [("gradient, 0 averages", 0), ("gradient, 64 averages", 64)] {
            let t = Instant::now();
            let done = trial::gradient(g, sg, io, mris, &mut p, n)?;
            assert!(done, "the mesh does not serve");
            let s = t.elapsed().as_secs_f64() * 1e3;
            match times.iter_mut().find(|x| x.0 == name) {
                Some(x) => x.1.push(s),
                None => times.push((name, vec![s])),
            }
        }
        time!(
            "line minimization",
            line_minimize(g, sg, io, None, mris, &mut p)?
        );
        time!("settle", trial::settle(g, sg, io, mris, &mut p)?);
    }
    time!("end", trial::end(g, sg, io, mris, &mut p)?);
    for (name, mut t) in times {
        t.sort_by(f64::total_cmp);
        eprintln!(
            "{name:24} median {:9.3} least {:9.3} ms",
            t[t.len() / 2],
            t[0]
        );
    }
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = a[2].parse().unwrap();
    let env = Environment::of_process();
    let (mut out, mut err) = (std::io::sink(), std::io::stderr());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let r = work(&mut g, &mut io, &a);
    std::process::exit(match r {
        Ok(()) => 0,
        Err(f) => i32::from(f.status()),
    });
}
