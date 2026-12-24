// SPDX-License-Identifier: Apache-2.0
//! `fs-surf-candidate time <what> <times> <file>`: the fastest of `<times>` calls on one surface file, in milliseconds:
//! `read` (`mris_read`), `contents` (`read_contents`), `counts`, `write` (`mris_write` to `<file>.timing`); `steps`: each
//! measure and step of §171 on the surface and, from `sphere` on, on the sphere it is projected onto, on `THREADS` threads (1).

use std::process::ExitCode;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::{Environment, Process};
use larmorx_fs_surf::shape::{Four, Shape, form};
use larmorx_fs_surf::{read, write};

pub fn run(args: &[String]) -> ExitCode {
    let [what, times, file] = args else {
        eprintln!("usage: fs-surf-candidate time read|contents|counts|write <times> <file>");
        return ExitCode::from(2);
    };
    if what == "steps" {
        return steps(times.parse().unwrap_or(1), file);
    }
    let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
    let name = file.as_bytes();
    let given = read::mris_read(&mut p, name, true).ok().flatten();
    let Some(given) = given else {
        eprintln!("{file}: not a surface");
        return ExitCode::FAILURE;
    };
    let mut best = f64::INFINITY;
    for _ in 0..times.parse().unwrap_or(1) {
        let t = Instant::now();
        let done = match what.as_str() {
            "read" => read::mris_read(&mut p, name, true).map(|s| s.is_some()),
            "contents" => read::read_contents(&mut p, name).map(|s| s.is_some()),
            "counts" => read::counts(&mut p, name).map(|s| s.is_some()),
            _ => write::mris_write(&mut p, &given, format!("{file}.timing").as_bytes())
                .map(|r| r == 0),
        };
        if done != Ok(true) {
            eprintln!("{what} failed");
            return ExitCode::FAILURE;
        }
        best = best.min(t.elapsed().as_secs_f64());
    }
    println!("{what} {:.3} ms", best * 1000.0);
    ExitCode::SUCCESS
}

/// The time of one step on copies of a shape, the fastest of `times`.
fn step(name: &str, times: usize, s: &Shape, mut f: impl FnMut(&mut Shape) -> bool) {
    let mut best = f64::INFINITY;
    for _ in 0..times {
        let mut s = s.clone();
        let t = Instant::now();
        assert!(f(&mut s), "{name} failed");
        best = best.min(t.elapsed().as_secs_f64());
    }
    println!("{name:<22} {:9.3} ms", best * 1000.0);
}

fn steps(times: usize, file: &str) -> ExitCode {
    let threads = std::env::var("THREADS").map_or(1, |t| t.parse().unwrap_or(1));
    let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
    let mut best = f64::INFINITY;
    let mut given = None;
    for _ in 0..times {
        let t = Instant::now();
        given = read::read_shape(&mut p, file.as_bytes(), true, threads)
            .ok()
            .flatten();
        best = best.min(t.elapsed().as_secs_f64());
    }
    let Some((_, mut s)) = given else {
        eprintln!("{file}: not a surface");
        return ExitCode::FAILURE;
    };
    println!("{:<22} {:9.3} ms", "read with measures", best * 1000.0);
    let p = &mut p;
    let steps: Vec<Four> = s.at.iter().map(|q| q.map(|c| c * 0.01)).collect();
    // (the arrangement of the averaging is made once a mesh)
    let mut warm = steps.clone();
    s.average_steps(&mut warm, 16);
    if std::env::var_os("ARRANGED").is_some() {
        let order = std::sync::Arc::new(s.mesh.arrangement(&s.at).order.clone());
        s = s.arranged(order);
        s.average_steps(&mut warm, 16);
    }
    for kind in ["surface", "sphere"] {
        println!("-- {kind}");
        step("metric", times, &s, |s| s.measure(p).is_ok());
        step("normals", times, &s, |s| {
            s.measure_normals_alone(p);
            true
        });
        step("distances, 1 hop", times, &s, |s| {
            s.measure_distances(p).is_ok()
        });
        step("distances, 3 hops", times, &s, |s| {
            s.forget_distances();
            s.set_hops(p, 3).is_ok()
        });
        if kind == "surface" {
            step("project", times, &s, |s| {
                s.project_onto_sphere(100.0);
                true
            });
            s.project_onto_sphere(100.0);
            assert_eq!(s.kind, form::SPHERE);
        }
    }
    for passes in [1, 16, 1024] {
        step(&format!("average, {passes} passes"), times, &s, |s| {
            let mut v = steps.clone();
            s.average_steps(&mut v, passes);
            true
        });
    }
    step("average positions, 10", times, &s, |s| {
        s.average_positions(10);
        true
    });
    step("mean radius", times, &s, |s| s.mean_radius() > 0.0);
    ExitCode::SUCCESS
}
