// SPDX-License-Identifier: Apache-2.0
//! `mri_diff` of two morphs (§5, item 8).

use larmorx_core::defects::FS_2101;
use larmorx_fs_core::Stop;
use larmorx_fs_core::io::morphs::GcaMorph;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::sse::{sub32, sub64, widen};
use larmorx_fs_core::volume::vgcopy::VG_IS_EQUAL_THRESHOLD;

use super::{Run, is_morph, status};
use crate::ends::crash;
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
    let (a, b) = (run.p.gcam_read(one)?, run.p.gcam_read(two)?);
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

/// Every node of the grid that both morphs have; whether any differs.
fn nodes(run: &mut Run, a: &GcaMorph, b: &GcaMorph) -> bool {
    let (p, q) = (a.grid(), b.grid());
    let least = [0, 1, 2].map(|k| p[k].min(q[k]).max(0) as usize);
    let place = |g: [i32; 3], [x, y, z]: [usize; 3]| {
        (x * g[1].max(0) as usize + y) * g[2].max(0) as usize + z
    };
    let verbose = run.o.verbose;
    let (mut counts, mut most) = ([0usize; 5], [0f64; 3]);
    let mut out = Vec::new();
    for x in 0..least[0] {
        for y in 0..least[1] {
            for z in 0..least[2] {
                let (u, v) = (a.node(place(p, [x, y, z])), b.node(place(q, [x, y, z])));
                let at = format!("differ at ({x:03},{y:03},{z:03}): ");
                let points = |name: &str, u: [f64; 3], v: [f64; 3]| {
                    doubles(
                        &format!("{name} {at}(%.6f %.6f %.6f) vs (%.6f %.6f %.6f)\n"),
                        &[u, v].concat(),
                    )
                };
                let mut say = |k: usize, line: Vec<u8>| {
                    counts[k] += 1;
                    if verbose {
                        out.extend(line);
                    }
                };
                if u.orig != v.orig {
                    say(0, points("(origx, origy, origz)", u.orig, v.orig));
                }
                let d = [0, 1, 2].map(|k| sub64(u.now[k], v.now[k]).abs());
                if d.iter().any(|&d| d > run.o.thresh) {
                    say(1, points("(x, y, z)", u.now, v.now));
                    for (m, d) in most.iter_mut().zip(d) {
                        if d > *m {
                            *m = d;
                        }
                    }
                }
                if u.coordinates != v.coordinates {
                    let [f, g] = [u, v].map(|n| n.coordinates.map(|c| c.to_string()).join(" "));
                    say(2, format!("(xn, yn, zn) {at}({f}) vs ({g})\n").into_bytes());
                }
                if u.invalid != v.invalid {
                    say(
                        3,
                        [
                            b"Invalid ",
                            at.as_bytes(),
                            &[u.invalid],
                            b" vs ",
                            &[v.invalid],
                            b"\n",
                        ]
                        .concat(),
                    );
                }
                if u.label != v.label {
                    say(
                        4,
                        format!("Labels {at}{} vs {}\n", u.label, v.label).into_bytes(),
                    );
                }
            }
        }
    }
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
