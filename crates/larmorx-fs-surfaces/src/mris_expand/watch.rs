// SPDX-License-Identifier: Apache-2.0
//! `-v`: what is told about one vertex while the surface moves (`specs/mris_expand.md` §8). Written from the text alone: FreeSurfer's
//! program is never asked, since its licence check may print the licence file then. Nothing here changes the surface.

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape};

use crate::mris_curvature::text;

/// Three numbers in one format, between commas.
pub(super) fn triple(format: &str, p: &[f32]) -> String {
    let [x, y, z] = [p[0], p[1], p[2]].map(|c| text(format, c.into()));
    format!("({x}, {y}, {z})")
}

/// A place or a pull along another, their first three numbers.
pub(super) fn dot(a: &Four, b: &Four) -> f64 {
    ((a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]).into()
}

/// The vertex somebody looks at, when the surface has it.
pub(super) fn watched(p: &Process, vertices: usize) -> Option<usize> {
    usize::try_from(p.gdiag_no).ok().filter(|&v| v < vertices)
}

/// Before the rounds: how far the vertex goes, and its thickness when that is what a share is taken of.
pub(super) fn tell_way(p: &mut Process, vertices: usize, distance: f32, thickness: Option<f32>) {
    let Some(v) = watched(p, vertices) else {
        return;
    };
    let two = |v: f32| text("%2.2f", v.into());
    let t = match thickness {
        Some(t) => format!(
            "v {v}: thickness={}, moving outwards {}mm\n",
            two(t),
            two(t * distance)
        ),
        None => format!("v {v}: moving outwards {}mm\n", two(distance)),
    };
    p.put_out(t.as_bytes());
}

/// Before a surface's rounds: where the vertex shall go.
pub(super) fn tell_target(p: &mut Process, target: &[Four]) {
    if let Some(v) = watched(p, target.len()) {
        let [x, y, z] = [0, 1, 2].map(|k| text("%2.1f", target[v][k].into()));
        p.put_out(format!("v{v}, target - {x} {y} {z}\n").as_bytes());
    }
}

/// The pull towards the target.
pub(super) fn tell_location(p: &mut Process, s: &Shape, target: &[Four], d: &[Four], by: f64) {
    let Some(v) = watched(p, s.vertices()).filter(|&v| !s.is_ripped(v)) else {
        return;
    };
    let (at, to) = (&s.at[v], &target[v]);
    let way = [to[0] - at[0], to[1] - at[1], to[2] - at[2], 0.0];
    let [x, y] = [0, 1].map(|k| text("%2.1f", to[k].into()));
    let one = |p: &Four| triple("%2.1f", p);
    p.put_out(
        format!(
            "l_location: targ ({x}, {y}, {}), current {}, del {}, norm={}, dot={}\n",
            text("%2.f", to[2].into()),
            one(at),
            one(&d[v]),
            text("%2.1f", dot(&way, &way).sqrt()),
            text("%2.3f", dot(&d[v], &s.normal[v]))
        )
        .as_bytes(),
    );
    if by != 1.0 {
        p.put_out(
            format!(
                "v {v}, increasing weight of intensity term by {}\n",
                text("%2.1f", by)
            )
            .as_bytes(),
        );
    }
}

/// One term's own pull, worked out once more by itself; `name` with the blanks before the numbers.
pub(super) fn tell_term(p: &mut Process, s: &Shape, name: &str, term: impl Fn(&mut Vec<Four>)) {
    let Some(v) = watched(p, s.vertices()).filter(|&v| !s.is_ripped(v)) else {
        return;
    };
    let mut own = vec![[0f32; 4]; s.vertices()];
    term(&mut own);
    let t = format!("v {v} {name}{}\n", triple("%2.3f", &own[v]));
    p.put_out(t.as_bytes());
}

/// The pull of a smooth curvature, and the neighbours it was fitted to, in the file `qcurv.dat`.
pub(super) fn tell_curvature(p: &mut Process, s: &Shape, weight: f32) -> Result<(), Stop> {
    let Some(v) = watched(p, s.vertices()).filter(|&v| weight != 0.0 && !s.is_ripped(v)) else {
        return Ok(());
    };
    let around = s.heights_around(v);
    let height = Shape::height_of_fit(p, &around)?.unwrap_or(0.0);
    let e = (f64::from(height) * f64::from(weight)) as f32;
    let pull = s.normal[v].map(|n| e * n);
    p.put_out(
        format!(
            "v {v} curvature term:      {}, e={}\n",
            triple("%2.3f", &pull),
            text("%2.1f", e.into())
        )
        .as_bytes(),
    );
    let near = s.rings.within(v, s.rings.used(v)).iter();
    let line = |(w, [a, b, h]): (&u32, &[f32; 3])| {
        let [a, b, h] = [a, b, h].map(|c| text("%f", f64::from(*c)));
        format!("{w} {a} {b} {h}\n")
    };
    let lines: String = near.zip(&around).map(line).collect();
    // (nothing hangs on it)
    let _ = std::fs::write("qcurv.dat", lines);
    Ok(())
}

/// The pull along the normal before the averages: told with [`tell_averages`].
pub(super) fn along_normal(p: &Process, s: &Shape, d: &[Four]) -> Option<f64> {
    watched(p, s.vertices()).map(|v| dot(&d[v], &s.normal[v]))
}

/// The pull along the normal before the averages and after them.
pub(super) fn tell_averages(
    p: &mut Process,
    s: &Shape,
    d: &[Four],
    before: Option<f64>,
    passes: i32,
) {
    let (Some(v), Some(before)) = (watched(p, s.vertices()), before.filter(|_| passes > 0)) else {
        return;
    };
    p.put_out(
        format!(
            "before averaging {passes} times dot = {}  after dot = {} D = {}, N = {}\n",
            text("%2.2f", before),
            text("%2.2f", dot(&d[v], &s.normal[v])),
            triple("%2.2f", &d[v]),
            triple("%2.1f", &s.normal[v])
        )
        .as_bytes(),
    );
}
