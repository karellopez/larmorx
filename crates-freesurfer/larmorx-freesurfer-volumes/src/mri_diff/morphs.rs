// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Two morphs compared (`diff_mgh_morph`, `mri_diff.cpp`): their grids and headers, and their nodes
//! over the grid they share.

use larmorx_core::defects::FS_2101;
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_gca::gcam::{Gcam, gcam_read};
use larmorx_freesurfer_volume::vgeom::{vg_is_equal, vol_geom_text};

use super::main::{NAME, pf};
use super::options::Options;
use crate::program::{Run, print_matrix};

/// Three `%.6f`.
fn three(v: [f64; 3]) -> String {
    v.map(pf).join(" ")
}

/// A morph that was read (FreeSurfer reads both files, then crashes on the one that is missing).
fn there(g: &mut Globals, r: &mut Run, m: Option<Gcam>, name: &str) -> Result<Gcam, Fatal> {
    if let Some(m) = m {
        return Ok(m);
    }
    g.notices.add(
        &FS_2101,
        format!("{NAME}: {name} cannot be read as a morph: FreeSurfer crashes there (status 139)"),
    );
    Err(if g.notices.reproduce() {
        r.crash()
    } else {
        Fatal::Exit(1)
    })
}

/// `diff_mgh_morph(file1, file2)`: the exit status, 201 when something differs. The grids', the
/// spacing's and `exp_k`'s differences are said and do not count.
pub fn compare(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    file1: &str,
    file2: &str,
) -> Result<i32, Fatal> {
    let _ = writeln!(
        r.out,
        "Diff MGH_MORPH {file1} and {file2} using threshold = {}",
        fmt_f(o.pixthresh, 0, 10)
    );
    let a = gcam_read(g, r.out, r.err, r.env, r.dir, file1)?;
    let b = gcam_read(g, r.out, r.err, r.env, r.dir, file2)?;
    let (a, b) = (there(g, r, a, file1)?, there(g, r, b, file2)?);
    if (a.width, a.height, a.depth) != (b.width, b.height, b.depth) {
        let _ = writeln!(
            r.out,
            "Dimensions differ: ({} x {} x {}) vs ({} x {} x {})",
            a.width, a.height, a.depth, b.width, b.height, b.depth
        );
    }
    if a.spacing != b.spacing {
        let _ = writeln!(r.out, "Spacing differ: {} vs {}", a.spacing, b.spacing);
    }
    if a.exp_k != b.exp_k {
        let _ = writeln!(
            r.out,
            "exp_k differ: {} vs {}",
            fmt_f(a.exp_k, 0, 2),
            fmt_f(b.exp_k, 0, 2)
        );
    }
    let mut status = nodes(r, o, &a, &b);
    if a.status != b.status {
        status = 201;
        let _ = writeln!(r.out, "Status differ:  {} vs {}", a.status, b.status);
    }
    for (what, x, y) in [
        ("image", &a.image, &b.image),
        ("atlas", &a.atlas, &b.atlas),
    ] {
        if vg_is_equal(g, x, y) == 0 {
            status = 201;
            let _ = writeln!(r.out, "{what} VOL_GEOMs differ:");
            for (file, vg) in [(file1, x), (file2, y)] {
                let _ = writeln!(r.out, "{file} geometry:");
                let _ = r.out.write_all(&vol_geom_text(vg));
            }
        }
    }
    if a.mtype != b.mtype {
        status = 201;
        let _ = writeln!(r.out, "Types differ: {} vs {}", a.mtype, b.mtype);
    }
    let missing = match (&a.m_affine, &b.m_affine) {
        (None, None) => return Ok(status),
        (None, _) => file1,
        (_, None) => file2,
        (Some(x), Some(y)) => {
            for row in 1..=4 {
                for col in 1..=4 {
                    let diff = (f64::from(x.relt(row, col)) - f64::from(y.relt(row, col))).abs();
                    if diff > o.geothresh {
                        let _ = writeln!(
                            r.out,
                            "m_affine matrix differ in geometry row={row} col={col} diff={} ({})",
                            pf(diff),
                            format_double("%g", diff).unwrap_or_default()
                        );
                        let _ = writeln!(
                            r.out,
                            "v1 m_affine (det = {}) ----------",
                            fmt_f(a.det, 0, 3)
                        );
                        print_matrix(g, r, Some(x), 5);
                        let _ = writeln!(
                            r.out,
                            "v2 m_affine (det = {}) ---------",
                            fmt_f(b.det, 0, 3)
                        );
                        print_matrix(g, r, Some(y), 5);
                        status = 201;
                        if o.exit_on_diff {
                            return Ok(status);
                        }
                    }
                }
            }
            return Ok(status);
        }
    };
    let _ = writeln!(r.out, "{missing} doesn't contain m_affine matrix");
    Ok(201)
}

/// The nodes both grids have: how many differ in each field, and the largest differences of the
/// positions (each with `--verbose` on a line of its own).
fn nodes(r: &mut Run, o: &Options, a: &Gcam, b: &Gcam) -> i32 {
    let (mut orig, mut place, mut atlas, mut invalid, mut label) = (0, 0, 0, 0, 0);
    let mut largest = [0f64; 3];
    for x in 0..a.width.min(b.width) {
        for y in 0..a.height.min(b.height) {
            for z in 0..a.depth.min(b.depth) {
                let (p, q) = (a.node(x, y, z), b.node(x, y, z));
                let at = format_args!("({x:03},{y:03},{z:03})").to_string();
                let (u, v) = ([p.origx, p.origy, p.origz], [q.origx, q.origy, q.origz]);
                if u != v {
                    orig += 1;
                    if o.verbose {
                        let _ = writeln!(
                            r.out,
                            "(origx, origy, origz) differ at {at}: ({}) vs ({})",
                            three(u),
                            three(v)
                        );
                    }
                }
                let (u, v) = ([p.x, p.y, p.z], [q.x, q.y, q.z]);
                let diff = [0, 1, 2].map(|k| (u[k] - v[k]).abs());
                if diff.iter().any(|&d| d > o.pixthresh) {
                    place += 1;
                    for (l, d) in largest.iter_mut().zip(diff) {
                        if d > *l {
                            *l = d;
                        }
                    }
                    if o.verbose {
                        let _ = writeln!(
                            r.out,
                            "(x, y, z) differ at {at}: ({}) vs ({})",
                            three(u),
                            three(v)
                        );
                    }
                }
                let (u, v) = ([p.xn, p.yn, p.zn], [q.xn, q.yn, q.zn]);
                if u != v {
                    atlas += 1;
                    if o.verbose {
                        let _ = writeln!(
                            r.out,
                            "(xn, yn, zn) differ at {at}: ({} {} {}) vs ({} {} {})",
                            u[0], u[1], u[2], v[0], v[1], v[2]
                        );
                    }
                }
                if p.invalid != q.invalid {
                    invalid += 1;
                    if o.verbose {
                        // (`%c`: the numbers 0, 1 and 2 as bytes)
                        let _ = write!(r.out, "Invalid differ at {at}: ");
                        let _ = r.out.write_all(&[p.invalid as u8]);
                        let _ = r.out.write_all(b" vs ");
                        let _ = r.out.write_all(&[q.invalid as u8, b'\n']);
                    }
                }
                if p.label != q.label {
                    label += 1;
                    if o.verbose {
                        let _ = writeln!(
                            r.out,
                            "Labels differ at {at}: {} vs {}",
                            p.label, q.label
                        );
                    }
                }
            }
        }
    }
    if [orig, place, atlas, invalid, label].iter().all(|&n| n == 0) {
        return 0;
    }
    if orig > 0 {
        let _ = writeln!(r.out, "(origx, origy, origz) diff counts = {orig}");
    }
    if place > 0 {
        let [x, y, z] = largest.map(pf);
        let _ = write!(
            r.out,
            "(x, y, z)             diff counts = {place}\n{:22}max diffx = {x}, max diffy = {y}, max diffz = {z}\n",
            ""
        );
    }
    if atlas > 0 {
        let _ = writeln!(r.out, "(xn, yn, zn)          diff counts = {atlas}");
    }
    if invalid > 0 {
        let _ = writeln!(r.out, "invalid flag          diff counts = {invalid}");
    }
    if label > 0 {
        let _ = writeln!(r.out, "label flag            diff counts = {label}");
    }
    if !o.verbose {
        let _ = r.out.write_all(b"use --verbose to print the details\n");
    }
    201
}
