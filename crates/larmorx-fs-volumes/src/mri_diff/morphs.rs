// SPDX-License-Identifier: Apache-2.0
//! `mri_diff` of two morphs (§5, item 8).

use larmorx_core::defects::FS_2101;
use larmorx_fs_core::Stop;
use larmorx_fs_core::io::morphs::GcaMorph;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::sse::{sub32, sub64, widen};
use larmorx_fs_core::volume::vgcopy::VG_IS_EQUAL_THRESHOLD;
use rayon::prelude::*;

use super::{Options, Run, is_morph, status};
use crate::apart::at_once;
use crate::ends::crash;
use crate::segmentation::parallel;
use crate::text::doubles;

/// Two morphs: the status.
pub(super) fn compare(run: &mut Run) -> Result<i32, Stop> {
    let names = run.o.names();
    let [one, two] = &names;
    if !is_morph(two) {
        run.p.put_out(
            &[
                b"Input files ",
                &one[..],
                b" and ",
                two,
                b" are different types\n",
            ]
            .concat(),
        );
        return Ok(1);
    }
    let thresh = doubles("%.10f", &[run.o.thresh]);
    run.p.put_out(
        &[
            b"Diff MGH_MORPH ",
            &one[..],
            b" and ",
            two,
            b" using threshold = ",
            &thresh,
            b"\n",
        ]
        .concat(),
    );
    let (a, b) = match at_once(run.p, |p, k| p.gcam_read(&names[k])) {
        Some([a, b]) => (Some(a), Some(b)),
        None => (run.p.gcam_read(one)?, run.p.gcam_read(two)?),
    };
    let (Some(a), Some(b)) = (a, b) else {
        return Err(crash(run.p, &FS_2101, &[b"ERROR: a morph cannot be read"]));
    };
    let ([w, h, d], [i, j, k]) = (a.grid(), b.grid());
    if [w, h, d] != [i, j, k] {
        run.p.put_out(
            format!("Dimensions differ: ({w} x {h} x {d}) vs ({i} x {j} x {k})\n").as_bytes(),
        );
    }
    if a.spacing != b.spacing {
        run.p
            .put_out(format!("Spacing differ: {} vs {}\n", a.spacing, b.spacing).as_bytes());
    }
    if a.exp_k != b.exp_k {
        run.p.put_out(&doubles(
            "exp_k differ: %.2f vs %.2f\n",
            &[a.exp_k, b.exp_k],
        ));
    }
    if nodes(run, &a, &b) {
        run.found = status::MORPH;
    }
    // (a morph's status: whether its nodes have labels)
    let labelled = [&a, &b].map(|g| i32::from(g.is_labelled()));
    if labelled[0] != labelled[1] {
        run.p
            .put_out(format!("Status differ:  {} vs {}\n", labelled[0], labelled[1]).as_bytes());
        run.found = status::MORPH;
    }
    for (what, x, y) in [("image", &a.image, &b.image), ("atlas", &a.atlas, &b.atlas)] {
        let (x, y) = (x.to_vol_geom(), y.to_vol_geom());
        if run.p.vg_is_equal(&x, &y, VG_IS_EQUAL_THRESHOLD) == 0 {
            run.p
                .put_out(format!("{what} VOL_GEOMs differ:\n").as_bytes());
            for (name, g) in [(one, &x), (two, &y)] {
                geometry(run, name, g);
            }
            run.found = status::MORPH;
        }
    }
    if a.kind != b.kind {
        run.p
            .put_out(format!("Types differ: {} vs {}\n", a.kind, b.kind).as_bytes());
        run.found = status::MORPH;
    }
    match (&a.affine, &b.affine) {
        (Some(x), Some(y)) => affine(run, x, y, [a.det, b.det])?,
        (None, None) => {}
        (x, _) => {
            let lacking = if x.is_none() { one } else { two };
            run.p
                .put_out(&[&lacking[..], b" doesn't contain m_affine matrix\n"].concat());
            run.found = status::MORPH;
        }
    }
    Ok(run.found)
}

fn geometry(run: &mut Run, name: &[u8], g: &VolGeom) {
    run.p.put_out(&[name, b" geometry:\n"].concat());
    let text = run.p.write_vol_geom(g);
    run.p.put_out(&text);
}

/// The affine matrices, element by element: the first difference ends the program.
fn affine(run: &mut Run, x: &Matrix, y: &Matrix, det: [f64; 2]) -> Result<(), Stop> {
    for r in 1..=4 {
        for c in 1..=4 {
            let d = widen(sub32(x.at(r, c), y.at(r, c))).abs();
            if d > run.o.geometry_thresh {
                let head =
                    format!("m_affine matrix differ in geometry row={r} col={c} diff=%f (%g)\n");
                run.p.put_out(&doubles(&head, &[d, d]));
                for (m, det, line) in [
                    (x, det[0], "v1 m_affine (det = %.3f) ----------\n"),
                    (y, det[1], "v2 m_affine (det = %.3f) ---------\n"),
                ] {
                    run.p.put_out(&doubles(line, &[det]));
                    run.p.put_out(&super::matrix(m));
                }
                return Err(Stop::Exit(status::MORPH));
            }
        }
    }
    Ok(())
}

/// What differs between the nodes of one layer: how many of each kind, the largest distances and the lines.
#[derive(Default)]
struct Layer {
    counts: [usize; 5],
    most: [f64; 3],
    lines: Vec<u8>,
}

impl Layer {
    /// One more node that differs in `k`; its line is only made to be shown.
    fn say(
        &mut self,
        o: &Options,
        [x, y, z]: [usize; 3],
        k: usize,
        line: &dyn Fn(&str) -> Vec<u8>,
    ) {
        self.counts[k] += 1;
        if o.verbose {
            let at = format!("differ at ({x:03},{y:03},{z:03}): ");
            self.lines.extend(line(&at));
        }
    }
}

/// The nodes that both morphs have in the layer `x` of the grid.
fn layer(a: &GcaMorph, b: &GcaMorph, x: usize, [h, d]: [usize; 2], o: &Options) -> Layer {
    let mut l = Layer::default();
    let place = |g: [i32; 3], y: usize| (x * g[1].max(0) as usize + y) * g[2].max(0) as usize;
    for y in 0..h {
        let (first, second) = (place(a.grid(), y), place(b.grid(), y));
        for z in 0..d {
            let (u, v) = (a.node(first + z), b.node(second + z));
            let apart = [0, 1, 2].map(|k| sub64(u.now[k], v.now[k]).abs());
            let far = apart.iter().any(|&d| d > o.thresh);
            let same = !far
                && u.orig == v.orig
                && u.coordinates == v.coordinates
                && u.invalid == v.invalid
                && u.label == v.label;
            if same {
                continue;
            }
            let at = [x, y, z];
            let points = |name: &str, at: &str, u: [f64; 3], v: [f64; 3]| {
                doubles(
                    &format!("{name} {at}(%.6f %.6f %.6f) vs (%.6f %.6f %.6f)\n"),
                    &[u, v].concat(),
                )
            };
            if u.orig != v.orig {
                l.say(o, at, 0, &|at| {
                    points("(origx, origy, origz)", at, u.orig, v.orig)
                });
            }
            if far {
                l.say(o, at, 1, &|at| points("(x, y, z)", at, u.now, v.now));
                for (m, d) in l.most.iter_mut().zip(apart) {
                    if d > *m {
                        *m = d;
                    }
                }
            }
            if u.coordinates != v.coordinates {
                l.say(o, at, 2, &|at| {
                    let [f, g] = [u, v].map(|n| n.coordinates.map(|c| c.to_string()).join(" "));
                    format!("(xn, yn, zn) {at}({f}) vs ({g})\n").into_bytes()
                });
            }
            if u.invalid != v.invalid {
                l.say(o, at, 3, &|at| {
                    [
                        b"Invalid ",
                        at.as_bytes(),
                        &[u.invalid],
                        b" vs ",
                        &[v.invalid],
                        b"\n",
                    ]
                    .concat()
                });
            }
            if u.label != v.label {
                l.say(o, at, 4, &|at| {
                    format!("Labels {at}{} vs {}\n", u.label, v.label).into_bytes()
                });
            }
        }
    }
    l
}

/// Every node of the grid that both morphs have; whether any differs.
fn nodes(run: &mut Run, a: &GcaMorph, b: &GcaMorph) -> bool {
    let (p, q) = (a.grid(), b.grid());
    let [w, h, d] = [0, 1, 2].map(|k| p[k].min(q[k]).max(0) as usize);
    let o = &run.o;
    let layers: Vec<Layer> = parallel(run.p.io_threads(), || {
        let all = (0..w).into_par_iter();
        all.map(|x| layer(a, b, x, [h, d], o)).collect()
    });
    let (mut counts, mut most) = ([0usize; 5], [0f64; 3]);
    let mut out = Vec::new();
    for l in layers {
        counts.iter_mut().zip(l.counts).for_each(|(n, k)| *n += k);
        for (m, d) in most.iter_mut().zip(l.most) {
            if d > *m {
                *m = d;
            }
        }
        out.extend(l.lines);
    }
    let verbose = run.o.verbose;
    let names = [
        "(origx, origy, origz)",
        "(x, y, z)            ",
        "(xn, yn, zn)         ",
        "invalid flag         ",
        "label flag           ",
    ];
    for (k, (name, count)) in names.iter().zip(counts).enumerate() {
        if count > 0 {
            out.extend(format!("{name} diff counts = {count}\n").into_bytes());
            if k == 1 {
                out.extend(doubles(
                    &format!(
                        "{:22}max diffx = %.6f, max diffy = %.6f, max diffz = %.6f\n",
                        ""
                    ),
                    &most,
                ));
            }
        }
    }
    let any = counts.iter().any(|&n| n > 0);
    if any && !verbose {
        out.extend_from_slice(b"use --verbose to print the details\n");
    }
    run.p.put_out(&out);
    any
}
