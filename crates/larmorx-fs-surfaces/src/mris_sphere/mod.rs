// SPDX-License-Identifier: Apache-2.0
//! `mris_sphere` (`specs/freesurfer-mris-sphere.md`, the command line and the messages in `specs/mris_sphere.md`): a closed cortical
//! surface spread over a sphere so that the distances along the cortex change as little as possible (Fischl, Sereno, Dale 1999).
//!
//! **Two ways.** recon-all's calls, and those that only change their numbers of steps, averages or neighbours, are a program-level clean
//! room: what is lowered and in which order is FreeSurfer's, how it is computed is this module's own ([`larmorx_fs_surf::globe`]),
//! judged by the whole program's spheres against FreeSurfer's own spread (the spec's §6.3). Every other option, a surface the globe cannot
//! take, any call that asks for the energies (`FREESURFER_logSSE`), and every call with `reproduce` go through [`literal`]: the
//! specification operation by operation, FreeSurfer's sphere bit for bit, at FreeSurfer's pace.

use std::time::Instant;

use larmorx_core::defects::FS_1751;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::globe::{Energy, Globe, Reach, Scale, Weights, unit};
use larmorx_fs_surf::shape::{Four, Shape, columns, fours, set};
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Hemisphere, Mesh, Rings, Surface, kind, positions, read, write};

pub(crate) mod blow;
pub(crate) mod descend;
pub(crate) mod folds;
pub(crate) mod literal;
pub(crate) mod options;
mod through;

use crate::mris_inflate::inflation::Inflation;
use crate::mris_inflate::text;
use descend::{By, Descent, Search, levels};
use literal::Unfolding;
use options::{Options, Way, help, parse};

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
    let (mut o, names) = parse(p, left.get(1..).unwrap_or_default())?;
    let [input, output] = names else {
        return Err(help(p));
    };
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => p.io_threads(),
    };
    p.put_out(b"version: 8.2.0\n");
    p.put_out(format!("available threads: {threads}\n").as_bytes());
    options::base(p, &o, output)?;
    options::check_rings(p, &o)?;
    if o.inflating.expansion > 0.0 && p.mode().fix() {
        o.missing.get_or_insert("-expand".into());
    }
    if let Some(what) = &o.missing {
        let t = format!("mris_sphere: larmorx does not do {what} yet");
        p.error_printf(codes::UNSUPPORTED, t.as_bytes());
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
    let ordinary = ordinary(p, &o, &surface);
    // (disturbed vertices come first)
    let original = if o.quick || !ordinary {
        None
    } else {
        let Some(original) = read_original(p, &surface, &o)? else {
            return Ok(1);
        };
        Some(original)
    };
    let done = team(threads, || {
        if ordinary && spread(p, &mut surface, original.as_deref(), &o, threads)? {
            return Ok(0);
        }
        spread_literally(p, &mut surface, original, &o, threads)
    })?;
    if done != 0 {
        return Ok(done);
    }
    options::end_of_rings(p, &o)?;
    let mut wrote = 0;
    if !o.load {
        p.put_err(&[b"writing spherical brain to ", &output[..], b"\n"].concat());
        if !o.keep_geometry {
            surface.geometry.valid = 0;
        }
        wrote = write::mris_write(p, &surface, output)?;
    }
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

/// Whether the globe is to do it: FreeSurfer's own numbers not asked for, a surface of triangles, all of them there, and no option it does
/// not know.
fn ordinary(p: &Process, o: &Options, surface: &Surface) -> bool {
    let told = [
        "FREESURFER_logSSE",
        "VDIAG1",
        "VDIAG2",
        "MRIS_SPHERE_NEW_BEHAVIOR",
    ];
    p.mode().fix()
        && o.weights == Options::weights(o.quick)
        && o.way == Way::Line
        && o.inflate == o.quick
        && o.inflating == Options::inflating(o.quick)
        && o.hops == if o.quick { 1 } else { 2 }
        && (o.passes == 1 || o.quick)
        && o.smooth <= 0
        && o.rotate == [0.0; 3]
        && !(o.talairach || o.mirror || o.own_radius || o.load)
        && o.disturb == 0.0
        && o.transform.is_none()
        && o.radius == 100.0
        && surface.kind != kind::QUADRANGLE
        && surface.ripped.is_none()
        && p.gdiag == 0
        && p.gdiag_no < 0
        && !told.iter().any(|name| p.env.is_set(name))
}

/// The unfolding operation by operation; the vertices on the sphere, or an exit status after a message.
fn spread_literally(
    p: &mut Process,
    surface: &mut Surface,
    original: Option<Vec<Four>>,
    o: &Options,
    threads: usize,
) -> Result<i32, Stop> {
    let mut s = Shape::measured(p, surface, threads)?;
    if o.disturb.abs() >= f64::from(f32::EPSILON) {
        p.put_err(b"disturbing vertex positions...\n");
        s.disturb(p, o.disturb)?;
    }
    if !o.quick {
        let original = match original {
            Some(original) => original,
            None => match read_original(p, surface, o)? {
                Some(original) => original,
                None => return Ok(1),
            },
        };
        s.take_original(p, original)?;
    }
    if o.smooth > 0 {
        p.put_err(b"smoothing...\n");
        s.save(p, set::TEMPORARY)?;
        s.back(p, set::ORIGINAL)?;
        s.average_positions(o.smooth);
        s.set_original();
        s.back(p, set::TEMPORARY)?;
    }
    if o.rotate.iter().any(|a| a.abs() >= f32::EPSILON) {
        p.put_err(b"rotating...\n");
        let [a, b, g] = o
            .rotate
            .map(|a| (2.0 * std::f64::consts::PI * f64::from(a) / 360.0) as f32);
        s.rotate(p, a, b, g);
        write_now(p, surface, &s, b"rot")?;
    }
    if o.talairach {
        p.put_err(b"talairach...\n");
        crate::mris_inflate::to_talairach(p, surface, &mut s)?;
        write_now(p, surface, &s, b"tal")?;
    }
    if let Some(files) = &o.transform {
        p.flush();
        p.put_err(b"xform...\n");
        through::move_through(p, surface, &mut s, files)?;
        write_now(p, surface, &s, b"xfm")?;
    }
    if o.mirror {
        p.put_out(b"Left-right reversing input\n");
        p.put_out(b"Reversing face order\n");
        s.mirror();
    }
    // (the box is the one before a rotation, as FreeSurfer's)
    let far = |k: usize| f64::from((s.bounds.high[k] - s.bounds.low[k]).abs());
    let extent = [0, 1, 2].map(far).into_iter().fold(0.0, f64::max);
    if extent > EXTENT {
        let by = (EXTENT / extent) as f32;
        p.put_out(format!("scaling brain by {}...\n", text("%2.3f", by.into())).as_bytes());
        s.scale_around_centre([by; 3]);
    }
    let mut radius = o.radius;
    if o.own_radius {
        radius = (f64::from(s.totals.area) / (4.0 * std::f64::consts::PI)).sqrt();
        let r = text("%2.3f", radius);
        p.put_out(format!("setting target radius to be {r} to match surface areas\n").as_bytes());
    }
    let mut run = Inflation::on_the_way(p, s);
    run.quadrangles = surface.kind == kind::QUADRANGLE;
    if o.inflate && !o.load {
        literal::inflate(p, &mut run, o, radius)?;
    }
    p.put_err(b"projecting onto sphere...\n");
    run.shape.project_onto_sphere(radius);
    p.put_err(b"surface projected - minimizing metric distortion...\n");
    run.shape.set_hops(p, o.hops)?;
    let folded = run.shape.faces_inside_out() as i64;
    let allowed = p.nint(0.8 * run.shape.face.len() as f64);
    let everted = folded > i64::from(allowed);
    if everted {
        tell_everted(p, folded, allowed);
        run.shape.evert();
    }
    p.flush();
    let named = p.gdiag_no >= 0 || p.env.is_set("VDIAG1") || p.env.is_set("VDIAG2");
    let listed = run.quadrangles || everted || o.mirror;
    let mut u = Unfolding::new(run, o, surface.hemisphere);
    if o.quick && !o.load {
        u.tell_tessellation(p)?;
    }
    if !named && !listed {
        u.arrange();
    }
    if !o.quick {
        u.unfold(p)?;
    } else if !o.load {
        u.unfold_quickly(p)?;
    }
    if o.unfold {
        u.smooth_folds(p)?;
    }
    surface.centre = u.run.shape.bounds.centre;
    let (at, mesh) = u.finish();
    surface.position = columns(&at);
    if let Some(mesh) = mesh {
        surface.mesh = mesh;
    }
    Ok(0)
}

/// The surface as it is now, under a name of its own in its folder.
fn write_now(p: &mut Process, surface: &Surface, s: &Shape, name: &[u8]) -> Result<(), Stop> {
    let mut now = surface.clone();
    now.position = columns(&s.at);
    write::mris_write(p, &now, name)?;
    Ok(())
}

/// The original surface's positions; none, after a message, when they cannot be read.
fn read_original(
    p: &mut Process,
    surface: &Surface,
    o: &Options,
) -> Result<Option<Vec<Four>>, Stop> {
    p.put_err(b"reading original vertex positions...\n");
    let mut original = surface.clone();
    if positions::read_vertex_positions(p, &mut original, &o.original)? != 0 {
        let t = [
            b"MRISreadOriginalProperties: could not read surface file ",
            &o.original[..],
        ]
        .concat();
        p.error_printf(codes::BAD_FILE, &t);
        return Ok(None);
    }
    Ok(Some(fours(&original.position)))
}

fn tell_everted(p: &mut Process, folded: i64, allowed: i32) {
    p.put_out(format!("!!!!!!!!!  everted surface detected (countNegativeFaces:{folded} > allowedNegativeFaces:{allowed}) - correcting !!!!!!!!!!!!!!\n").as_bytes());
}

/// The faces' areas, mm².
fn areas(surface: &Surface, at: &[Four]) -> Vec<f32> {
    let mut s = Shape::bare(surface.mesh.clone(), at.to_vec());
    s.measure_face_areas()
}

fn sum(areas: &[f32]) -> f64 {
    areas.iter().map(|&a| f64::from(a)).sum()
}

/// The surface's vertices put on the sphere; false, with nothing said, for a surface that is not closed around every vertex. `original`:
/// the positions whose distances are to be kept, none for the quick call.
fn spread(
    p: &mut Process,
    surface: &mut Surface,
    original: Option<&[Four]>,
    o: &Options,
    threads: usize,
) -> Result<bool, Stop> {
    // (said once it is sure that the surface can be done this way)
    let mut said = Said::default();
    let mut at = fours(&surface.position);
    let first = areas(surface, &at);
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
        said.out(&format!(
            "scaling brain by {}...\n",
            text("%2.3f", by.into())
        ));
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
        said.err("inflating...\n");
        let Some((blown, told)) = blow::inflate(&surface.mesh, &at, blow::STEPS, threads) else {
            return Ok(false);
        };
        said.out(&tell_inflation(&told));
        at = blown;
        for q in &mut at {
            *q = q.map(|c| c * 0.5);
        }
        let c = blow::centre(&at);
        centred(&mut at, c);
    }
    said.err("projecting onto sphere...\n");
    let mut on: Vec<Four> = at.iter().map(|&q| unit(q)).collect();
    if on.iter().flatten().any(|c| !c.is_finite()) {
        return Ok(false);
    }
    said.err("surface projected - minimizing metric distortion...\n");
    let faces = original.as_ref().map_or(scaled, |at| areas(surface, at));
    let Some(mut globe) = Globe::new(&surface.mesh, &on, &faces, scale, threads) else {
        return Ok(false);
    };
    said.tell(p);
    let count = surface.mesh.faces().len();
    let start = globe.arrangement.order.arranged(&on);
    let folded = globe.look_at_all(&start, &Weights::default()).folded;
    let allowed = p.nint(0.8 * count as f64);
    let start = if folded as i64 > i64::from(allowed) {
        tell_everted(p, folded as i64, allowed);
        for q in &mut on {
            q[0] = -q[0];
        }
        globe.arrangement.order.arranged(&on)
    } else {
        start
    };
    let mut d = Descent::new(&mut globe, start);
    if let Some(original) = original {
        unfold(p, &mut d, original, o, surface.hemisphere)?;
    } else {
        let at: Vec<Four> = on.iter().map(|q| q.map(|c| c * o.radius as f32)).collect();
        let by = scale.by * scale.by;
        let areas: Vec<f64> = signed_areas(&surface.mesh, &at).map(|a| a * by).collect();
        tell_tessellation(p, &Rings::new(&surface.mesh, threads), &at, &areas);
        quick(p, &mut d, o)?;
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
    surface.centre = blow::centre(&end);
    Ok(true)
}

/// Lines kept until they are to be said, each for its stream.
#[derive(Default)]
struct Said(Vec<(bool, String)>);

impl Said {
    fn out(&mut self, t: &str) {
        self.0.push((false, t.to_owned()));
    }

    fn err(&mut self, t: &str) {
        self.0.push((true, t.to_owned()));
    }

    fn tell(self, p: &mut Process) {
        for (error, t) in self.0 {
            if error {
                p.put_err(t.as_bytes());
            } else {
                p.put_out(t.as_bytes());
            }
        }
        p.flush();
    }
}

fn tell_inflation(told: &[f64]) -> String {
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
    t + "\nspherical inflation complete.\n"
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

/// The faces' areas on a sphere around 0, below 0 for one turned over.
fn signed_areas<'a>(mesh: &'a Mesh, at: &'a [Four]) -> impl Iterator<Item = f64> + 'a {
    mesh.faces().iter().map(|f| {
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
    })
}

/// The lines about the vertices' distances and the faces' areas (`specs/freesurfer-surfio.md` §94), and about the neighbours too far away
/// when a face is larger than 20 mm².
pub(super) fn tell_tessellation(p: &mut Process, near: &Rings, at: &[Four], areas: &[f64]) {
    let far = |v: usize, w: u32| {
        let (a, b) = (at[v], at[w as usize]);
        let d: [f32; 3] = std::array::from_fn(|k| b[k] - a[k]);
        (d[2] * d[2] + (d[0] * d[0] + d[1] * d[1])).sqrt()
    };
    let pairs = (0..at.len()).flat_map(|v| near.within(v, 1).iter().map(move |&w| (v, w)));
    let spacing = statistics(pairs.clone().map(|(v, w)| f64::from(far(v, w))));
    let ((v, w), _) = pairs.fold(((0, 0), -1.0), |(at, m), (v, w)| {
        let d = far(v, w);
        if d > m { ((v, w), d) } else { (at, m) }
    });
    let two = |v: f64| text("%2.2f", v);
    let line = |what: &str, s: [f64; 4]| {
        let [mean, spread, low, high] = s.map(two);
        format!("{what} {mean} +- {spread} ({low}-->{high})")
    };
    let mut t = line("vertex spacing", spacing);
    t += &format!(" (max @ vno {v} --> {w})\n");
    let area = statistics(areas.iter().copied());
    t += &(line("face area", area) + "\n");
    p.put_err(t.as_bytes());
    if area[3] > 20.0 {
        for &w in near.within(v, 1) {
            let d = far(v, w);
            if d > 20.0 {
                let d = text("%2.1f", d.into());
                p.put_out(format!("\t{v} --> {w} = {d} mm\n").as_bytes());
            }
        }
    }
}

/// The quick call's descent (§4.8).
fn quick(p: &mut Process, d: &mut Descent, o: &Options) -> Result<(), Stop> {
    let tolerance = o.tolerance * 1024.0 / f64::from(o.averages.max(0) + 1).sqrt();
    d.stand_still();
    for (k, sharpness) in [10f32, 40.0, 160.0, 640.0].into_iter().enumerate() {
        let w = Weights {
            sharp: 1.0,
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
                d.integrate(p, &w, c, o.steps, tolerance, By::Line)?;
                if c > 0 {
                    p.put_out(b"taking momentum steps...\n");
                    d.integrate(p, &w, c, 10, tolerance, By::Momentum)?;
                    d.integrate(p, &w, c, o.steps, tolerance, By::Line)?;
                }
            }
            let after = d.energy(&w);
            // (0 / 0 is printed with x86-64's sign on every processor)
            let falls = sse::div64(sse::sub64(before, after), before);
            // (FreeSurfer counts the steps of the integrations by the line alone)
            let steps = d.steps - start;
            let each = sse::div64(falls, steps as f64);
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
    Ok(())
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
    let t = format!("MRISunfold() max_passes = {} -------\n", o.passes);
    let t =
        t + &literal::settings(p, o, 2, side, literal::Extra::default()) + "--------------------\n";
    p.put_out(t.as_bytes());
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
    // (FreeSurfer makes at most `-n` here, 25; this engine was judged with 30, and most hemispheres need fewer)
    flatten(p, d, o.averages, 30, 0.5, None)?;
    for (epoch, weight) in [(1, 0.1), (2, 1.0)] {
        let e = error(d);
        p.put_out(format!("pass 1: epoch {epoch} of 3 starting distance error %{e}\n").as_bytes());
        p.flush();
        let w = Weights {
            distance: weight,
            area: 1.0,
            ..Weights::default()
        };
        d.sweep(p, &w, o.averages, o.steps, o.tolerance)?;
    }
    let e = error(d);
    p.put_out(format!("unfolding complete - removing small folds...\nstarting distance error %{e}\nremoving remaining folds...\n").as_bytes());
    let q = d.globe.mean_neighbours;
    let all = d.globe.keep(&near);
    d.globe.mean_neighbours = q;
    d.forget();
    d.search = Search::Tens;
    flatten(p, d, o.averages.min(32), o.steps, 0.01, Some(10.0))?;
    d.search = Search::Near;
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
fn flatten(
    p: &mut Process,
    d: &mut Descent,
    averages: i32,
    steps: i32,
    tolerance: f64,
    sharpness: Option<f32>,
) -> Result<(), Stop> {
    let sphere = 4.0 * std::f64::consts::PI * d.globe.scale.radius * d.globe.scale.radius;
    let folded = d.globe.look_at_all(&d.at, &Weights::default()).folded_area;
    if 100.0 * folded / (folded + sphere) <= 0.005 {
        return Ok(());
    }
    for distance in [1e-6, 1e-5, 1e-3, 1e-2, 1e-1] {
        let w = Weights {
            distance,
            area: if sharpness.is_some() { 0.0 } else { 1.0 },
            sharp: if sharpness.is_some() { 1.0 } else { 0.0 },
            sharpness: sharpness.unwrap_or(0.0),
            ..Weights::default()
        };
        d.sweep(p, &w, averages, steps, tolerance)?;
    }
    Ok(())
}
