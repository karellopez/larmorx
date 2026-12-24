// SPDX-License-Identifier: Apache-2.0
//! `mris_sphere` (`specs/freesurfer-mris-sphere.md`, the command line and the messages in `specs/mris_sphere.md`): a closed cortical
//! surface spread over a sphere so that the distances along the cortex change as little as possible (Fischl, Sereno, Dale 1999).
//!
//! A program-level clean room: what is lowered and in which order is FreeSurfer's, how it is computed is this module's own
//! ([`larmorx_fs_surf::globe`]), judged by the whole program's spheres against FreeSurfer's own spread (the spec's §6.3).

use std::time::Instant;

use larmorx_core::defects::FS_1751;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::globe::{Energy, Globe, Reach, Scale, Weights, unit};
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Hemisphere, Surface, positions, read, write};

mod blow;
mod descend;
mod folds;
mod options;

use crate::mris_inflate::text;
use descend::{By, Descent, levels};
use options::{Options, help, parse};

const PROGRAM: &str = "mris_sphere";
const HELP: &[u8] = include_bytes!("help.txt");
/// The surface's largest extent before it is put on the sphere, mm.
const EXTENT: f64 = 75.0;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let started = Instant::now();
    let whole: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&whole, PROGRAM.as_bytes());
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let (o, names) = parse(p, left.get(1..).unwrap_or_default())?;
    let [input, output] = names else {
        return Err(help(p));
    };
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => p.io_threads(),
    };
    p.put_out(b"version: 8.2.0\n");
    p.put_out(format!("available threads: {threads}\n").as_bytes());
    if let Some(what) = &o.missing {
        let t = format!("mris_sphere: larmorx does not do {what} yet");
        p.error_exit(codes::UNSUPPORTED, t.as_bytes())?;
        return Ok(1);
    }
    p.flush();
    let Some(mut surface) = read::mris_read(p, input, true)? else {
        let t = [b"mris_sphere: could not read surface file ", &input[..]].concat();
        let code = if p.gerror == codes::BAD_FILE {
            codes::BAD_FILE
        } else {
            codes::NO_FILE
        };
        p.error_exit(code, &t)?;
        return Ok(1);
    };
    surface.commands.push(command);
    let done = team(threads, || spread(p, &mut surface, &o, threads))?;
    if done != 0 {
        return Ok(done);
    }
    p.put_err(&[b"writing spherical brain to ", &output[..], b"\n"].concat());
    if !o.keep_geometry {
        surface.geometry.valid = 0;
    }
    let wrote = write::mris_write(p, &surface, output)?;
    let hours = started.elapsed().as_secs_f64() / 3600.0;
    p.put_err(
        format!(
            "spherical transformation took {} hours\n",
            text("%2.4f", hours)
        )
        .as_bytes(),
    );
    let run = text("%7.4f", hours);
    p.put_out(format!("FSRUNTIME@ mris_sphere {run} hours {threads} threads\n").as_bytes());
    let peak = p.vm_peak();
    p.put_out(format!("#VMPC# mris_sphere VmPeak  {peak}\nmris_sphere done\n").as_bytes());
    if wrote == 0 {
        return Ok(0);
    }
    if p.mode().reproduce() {
        p.note(&FS_1751, "status 0 though nothing was written");
        return Ok(0);
    }
    p.note(
        &FS_1751,
        "status 1: the output could not be written (FreeSurfer ends with 0)",
    );
    Ok(1)
}

/// The faces' areas, mm².
fn areas(surface: &Surface, at: &[Four]) -> Vec<f32> {
    let mut s = Shape::bare(surface.mesh.clone(), at.to_vec());
    s.measure_face_areas()
}

fn sum(areas: &[f32]) -> f64 {
    areas.iter().map(|&a| f64::from(a)).sum()
}

/// The surface's vertices put on the sphere; 0, or the exit status after a message.
fn spread(
    p: &mut Process,
    surface: &mut Surface,
    o: &Options,
    threads: usize,
) -> Result<i32, Stop> {
    let mut at = fours(&surface.position);
    let first = areas(surface, &at);
    let original = if o.quick {
        None
    } else {
        p.put_err(b"reading original vertex positions...\n");
        let mut original = surface.clone();
        if positions::read_vertex_positions(p, &mut original, &o.original)? != 0 {
            let t = [
                b"MRISreadOriginalProperties: could not read surface file ",
                &o.original[..],
            ]
            .concat();
            p.error_printf(codes::BAD_FILE, &t);
            return Ok(1);
        }
        Some(fours(&original.position))
    };
    // the size and the centre
    let extent = {
        let mut s = Shape::bare(surface.mesh.clone(), at.clone());
        s.measure_bounds();
        (0..3)
            .map(|k| f64::from((s.bounds.high[k] - s.bounds.low[k]).abs()))
            .fold(0.0, f64::max)
    };
    let mut scaled = first;
    if extent > EXTENT {
        let by = (EXTENT / extent) as f32;
        p.put_out(format!("scaling brain by {}...\n", text("%2.3f", by.into())).as_bytes());
        for q in &mut at {
            *q = q.map(|c| c * by);
        }
        if o.quick {
            scaled = areas(surface, &at);
        }
    }
    // (the quick call compares with the surface as it is now, the full one with the surface as it was read)
    let scale = Scale::new(o.radius, sum(&scaled));
    let c = blow::centre(&at);
    let centred = |at: &mut Vec<Four>, c: [f32; 3]| {
        for q in at {
            *q = [q[0] - c[0], q[1] - c[1], q[2] - c[2], 0.0];
        }
    };
    centred(&mut at, c);
    if o.quick {
        p.put_err(b"inflating...\n");
        p.flush();
        let Some((blown, told)) = blow::inflate(&surface.mesh, &at, blow::STEPS, threads) else {
            return refuse(p);
        };
        tell_inflation(p, &told);
        at = blown;
        for q in &mut at {
            *q = q.map(|c| c * 0.5);
        }
        let c = blow::centre(&at);
        centred(&mut at, c);
    }
    p.put_err(b"projecting onto sphere...\n");
    let mut on: Vec<Four> = at.iter().map(|&q| unit(q)).collect();
    if on.iter().flatten().any(|c| !c.is_finite()) {
        return refuse(p);
    }
    p.put_err(b"surface projected - minimizing metric distortion...\n");
    p.flush();
    let faces = original.as_ref().map_or(scaled, |at| areas(surface, at));
    let Some(mut globe) = Globe::new(&surface.mesh, &on, &faces, scale, threads) else {
        return refuse(p);
    };
    let count = surface.mesh.faces().len();
    let start = globe.arrangement.order.arranged(&on);
    let folded = globe.look_at_all(&start, &Weights::default()).folded;
    let allowed = p.nint(0.8 * count as f64);
    let start = if folded as i64 > i64::from(allowed) {
        p.put_out(format!("!!!!!!!!!  everted surface detected (countNegativeFaces:{folded} > allowedNegativeFaces:{allowed}) - correcting !!!!!!!!!!!!!!\n").as_bytes());
        for q in &mut on {
            q[0] = -q[0];
        }
        globe.arrangement.order.arranged(&on)
    } else {
        start
    };
    let mut d = Descent::new(&mut globe, start);
    if let Some(original) = original {
        unfold(p, &mut d, &original, o, surface.hemisphere)?;
    } else {
        tell_tessellation(p, surface, &on, &scale);
        quick(p, &mut d, o);
    }
    let (end, steps) = (d.at, d.steps);
    let mut end = globe.arrangement.order.restored(&end);
    if o.unfold {
        folds::remove(p, &surface.mesh, &mut end, steps);
    }
    let r = o.radius;
    for q in &mut end {
        let v = [q[0], q[1], q[2]].map(f64::from);
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        *q = [
            (v[0] / l * r) as f32,
            (v[1] / l * r) as f32,
            (v[2] / l * r) as f32,
            0.0,
        ];
    }
    surface.position = columns(&end);
    Ok(0)
}

/// A surface that is not closed around every vertex.
fn refuse(p: &mut Process) -> Result<i32, Stop> {
    p.error_exit(
        codes::BAD_FILE,
        b"mris_sphere: the surface has a vertex without a face or without a normal",
    )?;
    Ok(1)
}

fn tell_inflation(p: &mut Process, told: &[f64]) {
    let three = |v: f64| text("%2.3f", f64::from(v as f32));
    let mut t =
        "Entering MRISinflateToSphere()\ninflating to sphere (rms error < 2.00)\n".to_owned();
    for (k, &v) in told.iter().enumerate() {
        t += &if k == 0 {
            format!("000: dt: 0.0000, rms radial error={}, avgs=0\n", three(v))
        } else {
            let (k, n) = (5 * k, blow::STEPS);
            format!(
                "{k:03}/{n}: dt: 0.9000, rms radial error={}, avgs=0\n",
                three(v)
            )
        };
    }
    t += "\nspherical inflation complete.\n";
    p.put_out(t.as_bytes());
    p.flush();
}

/// The mean, the deviation, the least and the greatest of some numbers.
fn statistics(v: impl Iterator<Item = f64> + Clone) -> [f64; 4] {
    let n = v.clone().count().max(1) as f64;
    let mean = v.clone().sum::<f64>() / n;
    let spread = (v.clone().map(|x| x * x).sum::<f64>() / n - mean * mean).max(0.0);
    let (low, high) = v.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| {
        (l.min(x), h.max(x))
    });
    [mean, spread.sqrt(), low, high]
}

/// The lines about the vertices' distances and the faces' areas (`specs/freesurfer-surfio.md` §94).
fn tell_tessellation(p: &mut Process, surface: &Surface, on: &[Four], scale: &Scale) {
    let radius = scale.radius;
    let at: Vec<Four> = on.iter().map(|q| q.map(|c| c * radius as f32)).collect();
    let near = surface.mesh.neighbours();
    let far = |v: usize, w: u32| {
        let (a, b) = (at[v], at[w as usize]);
        let d: [f64; 3] = std::array::from_fn(|k| f64::from(a[k] - b[k]));
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    let pairs = (0..at.len()).flat_map(|v| near.of(v).iter().map(move |&w| (v, w)));
    let [mean, spread, low, high] = statistics(pairs.clone().map(|(v, w)| far(v, w)));
    let (v, w) = pairs
        .fold(((0, 0), -1.0), |(at, m), (v, w)| {
            let d = far(v, w);
            if d > m { ((v, w), d) } else { (at, m) }
        })
        .0;
    let two = |v: f64| text("%2.2f", v);
    let line = |what: &str, s: [f64; 4]| {
        format!(
            "{what} {} +- {} ({}-->{})",
            two(s[0]),
            two(s[1]),
            two(s[2]),
            two(s[3])
        )
    };
    let mut t = line("vertex spacing", [mean, spread, low, high]);
    t += &format!(" (max @ vno {v} --> {w})\n");
    let signed = surface.mesh.faces().iter().map(|f| {
        let [a, b, c] = f.map(|v| at[v as usize].map(f64::from));
        let (u, v): ([f64; 3], [f64; 3]) = (
            std::array::from_fn(|k| b[k] - a[k]),
            std::array::from_fn(|k| c[k] - a[k]),
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let area = 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let out: f64 = (0..3).map(|k| n[k] * (a[k] + b[k] + c[k])).sum();
        if out < 0.0 { -area } else { area }
    });
    t += &(line(
        "face area",
        statistics(signed.map(|a| a * scale.by * scale.by)),
    ) + "\n");
    p.put_err(t.as_bytes());
}

/// The quick call's descent (§4.8).
fn quick(p: &mut Process, d: &mut Descent, o: &Options) {
    let tolerance = o.tolerance * 1024.0 / f64::from(o.averages.max(0) + 1).sqrt();
    d.stand_still();
    for (k, sharpness) in [10f32, 40.0, 160.0, 640.0].into_iter().enumerate() {
        let w = Weights {
            sharp: o.sharp,
            sharpness,
            ..Weights::default()
        };
        let mut pass = 0;
        loop {
            pass += 1;
            let before = d.energy(&w);
            let start = d.steps;
            p.put_out(
                format!(
                    "epoch {} (K={}), pass {pass}, starting sse = {}\n",
                    k + 1,
                    text("%2.1f", sharpness.into()),
                    text("%2.2f", before)
                )
                .as_bytes(),
            );
            for c in levels(o.averages) {
                d.integrate(&w, c, o.steps, tolerance, By::Line);
                if c > 0 {
                    p.put_out(b"taking momentum steps...\n");
                    d.integrate(&w, c, 10, tolerance, By::Momentum);
                    d.integrate(&w, c, o.steps, tolerance, By::Line);
                }
            }
            let after = d.energy(&w);
            let falls = (before - after) / before;
            // (FreeSurfer counts the steps of the integrations by the line alone)
            let steps = d.steps - start;
            let each = falls / steps as f64;
            p.put_out(
                format!(
                    "pass {pass} complete, delta sse/iter = {}/{steps} = {}\n",
                    text("%2.2f", falls),
                    text("%2.5f", each)
                )
                .as_bytes(),
            );
            p.flush();
            if each.is_nan() || each <= tolerance {
                break;
            }
        }
    }
    p.put_out(b"final distance error %100000.00\n");
}

/// The mean difference of the distances, percent of the distances wanted.
fn distance_error(e: &Energy, wanted: f64) -> f64 {
    100.0 * e.off / wanted
}

/// The full call's descent (§4.5).
fn unfold(
    p: &mut Process,
    d: &mut Descent,
    original: &[Four],
    o: &Options,
    side: Hemisphere,
) -> Result<(), Stop> {
    p.put_out(parameters(o, side, p.random_seed()).as_bytes());
    p.flush();
    // (the first draw asks for a seed when none was given; the neighbours are drawn from streams of their own)
    p.random_number(0.0, 1.0)?;
    let seed = p.random_seed();
    let reach = Reach {
        whole: 3,
        rings: o.rings.max(0) as usize,
        each: o.each.max(0) as usize,
        seed: seed as u64,
    };
    let rings = d.globe.measure(original, reach);
    let wanted = rings.total();
    d.globe.keep(&rings);
    d.forget();
    let near = rings.whole_rings(1, d.globe);
    drop(rings);
    let distances = Weights {
        distance: 1.0,
        ..Weights::default()
    };
    let error = |d: &mut Descent| {
        text(
            "%2.2f",
            distance_error(&d.globe.look(&d.at, &distances, None), wanted),
        )
    };
    p.put_out(b"  mrisRemoveNegativeArea()\n");
    flatten(d, o.averages, 30, 0.5, None);
    for (epoch, weight) in [(1, 0.1), (2, 1.0)] {
        let e = error(d);
        p.put_out(format!("pass 1: epoch {epoch} of 3 starting distance error %{e}\n").as_bytes());
        p.flush();
        let w = Weights {
            distance: weight * o.distance,
            area: o.area,
            ..Weights::default()
        };
        d.sweep(&w, o.averages, o.steps, o.tolerance);
    }
    let e = error(d);
    p.put_out(format!("unfolding complete - removing small folds...\nstarting distance error %{e}\nremoving remaining folds...\n").as_bytes());
    let q = d.globe.mean_neighbours;
    let all = d.globe.keep(&near);
    d.globe.mean_neighbours = q;
    d.forget();
    flatten(d, o.averages.min(32), o.steps, 0.01, Some(10.0));
    d.globe.keep_again(all);
    d.forget();
    let e = error(d);
    p.put_out(
        format!(
            "final distance error %{e}\nMRISunfold() return, current seed {}\n",
            seed
        )
        .as_bytes(),
    );
    p.flush();
    Ok(())
}

/// The folds taken out with hardly a weight on the distances, then more and more of it (§4.5, step 1).
fn flatten(d: &mut Descent, averages: i32, steps: i32, tolerance: f64, sharpness: Option<f32>) {
    let sphere = 4.0 * std::f64::consts::PI * d.globe.scale.radius * d.globe.scale.radius;
    let folded = d.globe.look_at_all(&d.at, &Weights::default()).folded_area;
    if 100.0 * folded / (folded + sphere) <= 0.005 {
        return;
    }
    for distance in [1e-6, 1e-5, 1e-3, 1e-2, 1e-1] {
        let w = Weights {
            distance,
            area: if sharpness.is_some() { 0.0 } else { 1.0 },
            sharp: if sharpness.is_some() { 1.0 } else { 0.0 },
            sharpness: sharpness.unwrap_or(0.0),
        };
        d.sweep(&w, averages, steps, tolerance);
    }
}

/// The lines about the parameters (`specs/mris_sphere.md` §7, `specs/mris_inflate.md` §7).
fn parameters(o: &Options, side: Hemisphere, seed: i64) -> String {
    let mut weights = String::new();
    for (name, w) in [("nlarea", o.sharp), ("area", o.area), ("dist", o.distance)] {
        if w != 0.0 {
            weights += &format!(", l_{name}={}", text("%2.3f", w));
        }
    }
    let host: String = std::env::var("HOST")
        .unwrap_or_else(|_| "unknown".into())
        .chars()
        .take(5)
        .collect();
    format!(
        "MRISunfold() max_passes = {} -------\ntol={}, sigma=0.0, host={host:>5}, nav={}, nbrs=2{weights}\nusing quadratic fit line minimization\ncomplete_dist_mat 0\nrms 0\nsmooth_averages 0\nremove_neg 0\nico_order 0\nwhich_surface 0\ntarget_radius 0.000000\nnfields 0\nscale 1.000000\ndesired_rms_height -1.000000\nmomentum 0.900000\nnbhd_size {}\nmax_nbrs {}\nniterations {}\nnsurfaces 0\nSURFACES 3\nflags 0 (0)\nuse curv 0\nno sulc 0\nno rigid align 0\nmris->nsize 2\nmris->hemisphere {}\nrandomSeed {}\n\n--------------------\n",
        o.passes,
        text("%2.1e", o.tolerance),
        o.averages,
        o.rings,
        o.each,
        o.steps,
        side.code(),
        seed,
    )
}
