// SPDX-License-Identifier: Apache-2.0
//! The surfaces' measures (`specs/freesurfer-surfio.md` §171) beyond the probe's lines: the same numbers on every count of
//! threads, in every width of vectors and in any order of the vertices; the ends of the program; the defects' notices.

mod surf_files;

use std::sync::Arc;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{Width, limit};
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::mesh::Order;
use larmorx_fs_surf::shape::{Four, Shape, form, set};

fn process(mode: UpstreamDefects) -> Process {
    Process::silent(Environment::new(), mode)
}

fn noted(p: &Process, id: &str) -> bool {
    p.notices().as_slice().iter().any(|n| n.defect.id == id)
}

/// A ball with a rough surface, measured as a file read is.
fn shape(times: usize, rough: f32, threads: usize) -> Shape {
    let (at, faces) = surf_files::ball(times, 20.0);
    let at: Vec<Four> = at
        .iter()
        .enumerate()
        .map(|(v, p)| {
            let r = |k: usize| ((v * 7919 + k * 104_729) % 33) as f32 / 16.0 - 1.0;
            [
                p[0] + rough * r(1),
                p[1] + rough * r(2),
                p[2] + rough * r(3),
                0.0,
            ]
        })
        .collect();
    let faces = faces.iter().map(|f| f.map(|v| v as u32)).collect();
    let mut s = Shape::new(Arc::new(Mesh::new(at.len(), faces)), at, threads);
    let mut p = process(Fix);
    s.measure(&mut p).expect("measures");
    s
}

/// Everything a program does step after step, on a surface and on its sphere.
fn work(s: &mut Shape) -> Vec<Four> {
    let mut p = process(Reproduce);
    let p = &mut p;
    let mut steps: Vec<Four> = s.normal.clone();
    s.average_steps(&mut steps, 21);
    s.set_hops(p, 3).expect("three rings");
    s.measure(p).expect("measures");
    s.store();
    s.average_positions(11);
    s.scale_to_original_area(p).expect("a scale");
    s.project_onto_sphere(100.0);
    s.measure(p).expect("measures");
    s.save(p, set::CANONICAL).expect("a set");
    s.rotate(p, 0.5, -0.25, 1.0);
    s.reset_hops(p, 1).expect("one ring");
    s.measure(p).expect("measures");
    steps
}

fn same(a: &Shape, b: &Shape) {
    let bits = |v: &[Four]| -> Vec<[u32; 4]> { v.iter().map(|p| p.map(f32::to_bits)).collect() };
    assert_eq!(bits(&a.at), bits(&b.at));
    assert_eq!(bits(&a.normal), bits(&b.normal));
    assert_eq!(bits(&a.face), bits(&b.face));
    assert_eq!(a.area, b.area);
    assert_eq!(a.original_area, b.original_area);
    assert_eq!(a.distance, b.distance);
    assert_eq!(a.original_distance, b.original_distance);
    assert_eq!(a.totals, b.totals);
    assert_eq!(a.bounds, b.bounds);
    assert_eq!(a.radius.to_bits(), b.radius.to_bits());
}

#[test]
fn any_threads_any_width_any_order() {
    // (more vertices than a block of the averaging holds)
    let times = 6;
    let mut one = shape(times, 0.2, 1);
    assert_eq!(one.vertices(), 16_386);
    let steps = work(&mut one);
    for (threads, width, arranged) in [
        (3, Width::Avx512, false),
        (2, Width::Avx2, true),
        (1, Width::Ordinary, true),
        (4, Width::Ordinary, false),
    ] {
        limit(width);
        let mut s = shape(times, 0.2, threads);
        let order = arranged.then(|| {
            // the vertices from the last to the first, in two halves
            let n = s.vertices() as u32;
            Arc::new(Order::new((0..n).map(|v| (n - 1 - v) ^ 1).collect()))
        });
        if let Some(o) = &order {
            s = s.arranged(o.clone());
        }
        let mut got = work(&mut s);
        if let Some(o) = &order {
            got = o.restored(&got);
            s = s.restored();
        }
        assert_eq!(got, steps, "{threads} threads, {width:?}");
        same(&one, &s);
    }
    limit(Width::Avx512);
}

/// A closed surface's measures are what geometry says.
#[test]
fn a_ball() {
    let mut s = shape(5, 0.0, 2);
    let mut p = process(Fix);
    // the area of a sphere, a little less; every vertex 20 from the centre; every normal outwards
    let sphere = 4.0 * std::f32::consts::PI * 400.0;
    let part = s.totals.area / sphere;
    assert!(part > 0.995 && part < 1.0, "{part}");
    assert!((s.mean_radius() - 20.0).abs() < 1e-4);
    for (n, q) in s.normal.iter().zip(&s.at) {
        let along: f32 = (0..3).map(|k| n[k] * q[k]).sum();
        assert!((along / 20.0 - 1.0).abs() < 1e-3);
    }
    assert!((s.area.iter().sum::<f32>() / s.totals.area - 1.0).abs() < 1e-5);
    // on its sphere the distances go along it, and no face is inside out
    s.project_onto_sphere(100.0);
    s.measure(&mut p).expect("measures");
    assert_eq!((s.kind, s.faces_inside_out()), (form::SPHERE, 0));
    assert_eq!(
        s.totals.area,
        (4.0 * std::f64::consts::PI * 10_000.0) as f32
    );
    let values = s.distance.values().expect("distances").to_vec();
    s.kind = form::SURFACE;
    s.measure(&mut p).expect("measures");
    for (a, b) in values.iter().zip(s.distance.values().expect("distances")) {
        assert!(
            (-1e-4..0.01).contains(&(a - b)),
            "{a} along the sphere, {b} straight"
        );
    }
    // turned round, every face is inside out
    s.kind = form::SPHERE;
    for q in &mut s.at {
        q[0] = -q[0];
    }
    s.measure(&mut p).expect("measures");
    assert_eq!(s.faces_inside_out(), s.face.len());
    assert!(p.notices().as_slice().is_empty());
}

/// Averaging leaves a constant as it is and keeps what a ripped vertex holds.
#[test]
fn averages() {
    let mut s = shape(3, 0.1, 1);
    let mut same = vec![[1.0, -2.0, 0.5, 0.0]; s.vertices()];
    s.average_steps(&mut same, 40);
    for v in &same {
        assert!((v[0] - 1.0).abs() < 1e-5 && (v[1] + 2.0).abs() < 1e-5);
    }
    s.rip(7);
    let mut one = vec![[0f32; 4]; s.vertices()];
    one[7] = [9.0; 4];
    let mut two = one.clone();
    s.average_steps(&mut one, 5);
    s.threads = 4;
    s.average_steps(&mut two, 5);
    assert_eq!(one, two);
    assert_eq!(one[7][..3], [9.0; 3]);
    assert!(
        one.iter()
            .enumerate()
            .all(|(v, q)| v == 7 || q[..3] == [0.0; 3])
    );
}

/// The failed assertions end the program: with status 1, with FreeSurfer's 139 in `reproduce`.
#[test]
fn ends_of_the_program() {
    for (mode, status) in [(Fix, 1), (Reproduce, 139)] {
        let mut p = process(mode);
        let end = Stop::Exit(status);
        let mut s = shape(1, 0.1, 1);
        assert_eq!(s.set_hops(&mut p, 4), Err(end));
        assert_eq!(s.save(&mut p, 99), Err(end));
        assert_eq!(s.percent_distance_error(&mut p), Err(end));
        assert_eq!(s.neighbours_within(&mut p, 0, 51, 100), Err(end));
        assert_eq!(s.neighbours_within(&mut p, 0, 2, 3), Err(end));
        s.rip(3);
        assert_eq!(s.neighbours_within(&mut p, 3, 1, 100), Err(end));
        s.kind = 10;
        assert_eq!(s.measure(&mut p), Err(end));
        assert!(noted(&p, "FS-03"));
    }
}

/// FS-113 (a negative scale's box), FS-114 (no vertex to centre), FS-115 (a spherical patch's canonical positions),
/// FS-121 (a vertex that never has a normal), FS-357 (a search over a ripped vertex).
#[test]
fn defects() {
    for mode in [Fix, Reproduce] {
        let mut p = process(mode);
        let mut s = shape(1, 0.1, 1);
        s.scale(&mut p, -2.0);
        assert!(noted(&p, "FS-113"));
        assert_eq!(s.bounds.low[0] < s.bounds.high[0], mode == Fix);

        let mut none = Shape::new(Arc::new(Mesh::new(0, vec![])), vec![], 1);
        assert_eq!(none.centre_sphere(&mut p), Err(Stop::Exit(252)));
        assert!(noted(&p, "FS-114"));

        s.save(&mut p, set::TARGET).expect("a set");
        s.kind = form::SPHERICAL_PATCH;
        s.back(&mut p, set::TARGET).expect("a set");
        assert!(noted(&p, "FS-115"));
        let canonical = s.positions(set::CANONICAL)[5];
        assert_eq!(canonical == s.at[5], mode == Fix);

        s.kind = form::SURFACE;
        s.rip(1);
        let (list, hops) = s.neighbours_within(&mut p, 0, 2, 100).expect("neighbours");
        assert!(noted(&p, "FS-357") && !list.contains(&1));
        assert!(hops.is_sorted() && hops.contains(&2));

        // every vertex at one place: five moves, and no normal
        let mut s = shape(1, 0.1, 1);
        let n = s.vertices();
        s.place(vec![[f32::NAN, 1.0, 2.0, 0.0]; n]);
        s.measure(&mut p).expect("measures");
        assert!(noted(&p, "FS-121"));
    }
}
