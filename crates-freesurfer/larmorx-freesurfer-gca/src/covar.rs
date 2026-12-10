// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A class's Gaussian as matrices (`load_mean_vector`, `load_covariance_matrix`,
//! `load_inverse_covariance_matrix`, `covariance_determinant`) and the atlas's covariance
//! repairs (`GCAfixSingularCovarianceMatrices`, `GCAregularizeCovariance`), from `utils/gca.cpp`
//! of FreeSurfer 8.2.0 (queue items 3.3-02 to 3.3-04; track C's relay 57, for `mri_em_register`).
//!
//! With one input (every atlas FreeSurfer ships) the determinant is the variance itself and the
//! inverse is `MatrixInverse`'s of a 1 x 1 matrix; with more, FreeSurfer's matrix functions
//! (`fs.core`). FreeSurfer keeps one scratch matrix per thread in function statics; here each
//! call makes its own (the same numbers).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc};
use larmorx_freesurfer_core::matrix_ops::{matrix_determinant, matrix_inverse, matrix_print};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse;

use crate::gca::{Gc1d, Gca};
use crate::gcam::cma_label_to_name;

/// `MIN_DET` (`utils/gca.cpp`): the determinant used when no class could estimate the variances.
pub const MIN_DET: f64 = 1e-7;

/// `load_mean_vector(gc, NULL, ninputs)`: the class's means as an `ninputs` x 1 vector.
pub fn load_mean_vector(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gc: &Gc1d,
    ninputs: i32,
) -> Result<Option<Matrix>, Fatal> {
    let Some(mut v) = matrix_alloc(g, out, err, ninputs, 1, MATRIX_REAL)? else {
        return Ok(None);
    };
    for n in 0..ninputs {
        v.set_relt(n + 1, 1, gc.means[n as usize]);
    }
    Ok(Some(v))
}

/// `load_covariance_matrix(gc, NULL, ninputs)`: the upper triangle `covars` (row by row) as a
/// symmetric `ninputs` x `ninputs` matrix.
pub fn load_covariance_matrix(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    covars: &[f32],
    ninputs: i32,
) -> Result<Option<Matrix>, Fatal> {
    let Some(mut m) = matrix_alloc(g, out, err, ninputs, ninputs, MATRIX_REAL)? else {
        return Ok(None);
    };
    let mut i = 0usize;
    for n in 0..ninputs {
        for k in n..ninputs {
            m.set_relt(n + 1, k + 1, covars[i]);
            if k != n {
                m.set_relt(k + 1, n + 1, covars[i]);
            }
            i += 1;
        }
    }
    Ok(Some(m))
}

/// `load_inverse_covariance_matrix(gc, NULL, ninputs)`: `MatrixInverse` of the covariance
/// matrix (`None` when it is singular, after `MatrixInverse`'s message).
pub fn load_inverse_covariance_matrix(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    covars: &[f32],
    ninputs: i32,
) -> Result<Option<Matrix>, Fatal> {
    let Some(m) = load_covariance_matrix(g, out, err, covars, ninputs)? else {
        return Ok(None);
    };
    Ok(match matrix_inverse(g, out, err, Some(&m), None)? {
        Ret::New(inv) => Some(inv),
        _ => None,
    })
}

/// `covariance_determinant(gc, ninputs)`: the variance itself for one input, else
/// `MatrixDeterminant` of the covariance matrix (in `float`, widened).
pub fn covariance_determinant(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    covars: &[f32],
    ninputs: i32,
) -> Result<f64, Fatal> {
    if ninputs == 1 {
        return Ok(f64::from(covars[0]));
    }
    let Some(m) = load_covariance_matrix(g, out, err, covars, ninputs)? else {
        return Ok(0.0);
    };
    Ok(f64::from(matrix_determinant(g, err, &m)))
}

/// `(ninputs * (ninputs + 1)) / 2 + ninputs`: the parameters of a class's Gaussian.
fn nparams(ninputs: i32) -> i32 {
    (ninputs * (ninputs + 1)) / 2 + ninputs
}

/// Adds `vars[r]` to the diagonal of `covars` (the upper triangle, row by row).
fn add_to_diagonal(covars: &mut [f32], vars: &[f64], ninputs: i32) {
    let mut i = 0usize;
    for r in 0..ninputs {
        for c in r..ninputs {
            if r == c {
                // `gc->covars[i] += vars[r]`: the float widened, the sum narrowed
                covars[i] = sse::add64(f64::from(covars[i]), vars[r as usize]) as f32;
            }
            i += 1;
        }
    }
}

/// `GCAfixSingularCovarianceMatrices(gca)`: every class whose covariance is singular (its
/// determinant 0 or below, or `MatrixInverse` refuses it), or ill-conditioned (fewer training
/// samples than twice the parameters with a determinant below 0.1, or a determinant below the
/// average variances' product divided by 10 per input), gets the average variance of each input
/// added to its diagonal and is marked `regularized`. The averages come from the classes with
/// enough training samples (more than 2.5 times the parameters, or none with a determinant above
/// 1); a degenerate atlas (at most one training subject, spacings of 1) uses a tenth of each
/// class's mean squared. Prints `average std = <s> ...  using min determinant for regularization
/// = <d>` when it has averages, then `<n> singular and <m> ill-conditioned covariance matrices
/// regularized`, and a warning for each class whose determinant is still at or below the minimum
/// (`warning: regularization of node (<x>, <y>, <z>) label <name> failed`).
pub fn gca_fix_singular_covariance_matrices(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &mut Gca,
) -> Result<i32, Fatal> {
    let ni = gca.ninputs;
    let nu = ni.max(0) as usize;
    let np = nparams(ni);
    let mut vars = vec![0f64; nu.max(1)];
    let (nw, nh, nd) = (gca.node_width, gca.node_height, gca.node_depth);
    let mut num = 0i32;
    let degenerate = gca.total_training <= 1 && gca.prior_spacing <= 1.0 && gca.node_spacing <= 1.0;
    for x in 0..nw {
        for y in 0..nh {
            for z in 0..nd {
                let gcan = gca.node(x, y, z);
                for n in 0..gcan.nlabels.max(0) as usize {
                    let gc = &gcan.gcs[n];
                    if degenerate {
                        for r in 0..nu {
                            // SQR((gc->means[r] * 0.1)): the float times the double 0.1
                            let v = sse::mul64(f64::from(gc.means[r]), 0.1);
                            vars[r] = sse::add64(vars[r], sse::mul64(v, v));
                        }
                        num += 1;
                    } else {
                        let det = covariance_determinant(g, out, err, &gc.covars, ni)?;
                        let enough = (gc.ntraining == 0 && det > 1.0)
                            || f64::from(gc.ntraining * ni) > 2.5 * f64::from(np);
                        if enough {
                            let m = load_covariance_matrix(g, out, err, &gc.covars, ni)?;
                            if let Some(m) = m {
                                for r in 0..ni {
                                    vars[r as usize] = sse::add64(
                                        vars[r as usize],
                                        f64::from(m.relt(r + 1, r + 1)),
                                    );
                                }
                            }
                            num += 1;
                        }
                    }
                }
            }
        }
    }
    let min_det = if num >= 1 {
        let _ = write!(out, "average std = ");
        let mut min_det = 1.0f64;
        for v in vars.iter_mut().take(nu) {
            // vars[r] /= (float)num: the int made a float, widened
            *v = sse::div64(*v, f64::from(num as f32));
            let _ = write!(out, "{} ", larmorx_core::cfmt::f(v.sqrt(), 1));
            min_det = sse::mul64(min_det, *v);
        }
        let min_det = sse::div64(min_det, 10f64.powi(ni));
        let _ = writeln!(
            out,
            "  using min determinant for regularization = {}",
            larmorx_core::cfmt::f(min_det, 1)
        );
        min_det
    } else {
        MIN_DET
    };
    let (mut fixed, mut regularized) = (0i32, 0i32);
    for x in 0..nw {
        for y in 0..nh {
            for z in 0..nd {
                let Some(idx) = node_index(gca, x, y, z) else {
                    continue;
                };
                let nl = gca.nodes[idx].nlabels.max(0) as usize;
                for n in 0..nl.min(gca.nodes[idx].gcs.len()) {
                    let covars = gca.nodes[idx].gcs[n].covars.clone();
                    let det = covariance_determinant(g, out, err, &covars, ni)?;
                    let inv = load_inverse_covariance_matrix(g, out, err, &covars, ni)?;
                    let ntraining = gca.nodes[idx].gcs[n].ntraining;
                    let gc = &mut gca.nodes[idx].gcs[n];
                    if det <= 0.0 || inv.is_none() {
                        fixed += 1;
                        gc.regularized = 1;
                        add_to_diagonal(&mut gc.covars, &vars, ni);
                    } else if (f64::from(ntraining * ni) < 2.0 * f64::from(np) && det < 0.1)
                        || det < min_det
                    {
                        gc.regularized = 1;
                        regularized += 1;
                        add_to_diagonal(&mut gc.covars, &vars, ni);
                    }
                    let covars = gca.nodes[idx].gcs[n].covars.clone();
                    let det = covariance_determinant(g, out, err, &covars, ni)?;
                    let inv = load_inverse_covariance_matrix(g, out, err, &covars, ni)?;
                    if det <= min_det || inv.is_none() {
                        let label = i32::from(gca.nodes[idx].labels[n]);
                        let _ = writeln!(
                            out,
                            "warning: regularization of node ({x}, {y}, {z}) label {} failed",
                            cma_label_to_name(label)
                        );
                    }
                }
            }
        }
    }
    let _ = writeln!(
        out,
        "{fixed} singular and {regularized} ill-conditioned covariance matrices regularized"
    );
    Ok(NO_ERROR)
}

/// `GCAregularizeCovariance(gca, regularize)` (`-novar`): the average variance of each input
/// over the classes with enough training samples (as [`gca_fix_singular_covariance_matrices`]
/// counts them; `average std[<r>] = <s>` for each), then every class's covariance scaled by
/// `1 - regularize` (in `float`) with `regularize` times the average added to its diagonal.
pub fn gca_regularize_covariance(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &mut Gca,
    regularize: f32,
) -> Result<i32, Fatal> {
    let ni = gca.ninputs;
    let nu = ni.max(0) as usize;
    let np = nparams(ni);
    let mut vars = vec![0f64; nu.max(1)];
    let mut num = 0i32;
    for idx in 0..node_count(gca) {
        let nl = gca.nodes[idx].nlabels.max(0) as usize;
        for n in 0..nl.min(gca.nodes[idx].gcs.len()) {
            let gc = &gca.nodes[idx].gcs[n];
            let (covars, ntraining) = (gc.covars.clone(), gc.ntraining);
            let det = covariance_determinant(g, out, err, &covars, ni)?;
            if (ntraining == 0 && det > 1.0) || f64::from(ntraining * ni) > 2.5 * f64::from(np) {
                if let Some(m) = load_covariance_matrix(g, out, err, &covars, ni)? {
                    for r in 0..ni {
                        vars[r as usize] =
                            sse::add64(vars[r as usize], f64::from(m.relt(r + 1, r + 1)));
                    }
                }
                num += 1;
            }
        }
    }
    if num >= 1 {
        for (r, v) in vars.iter_mut().take(nu).enumerate() {
            *v = sse::div64(*v, f64::from(num as f32));
            let _ = writeln!(
                out,
                "average std[{r}] = {}",
                larmorx_core::cfmt::f(v.sqrt(), 1)
            );
        }
    }
    for idx in 0..node_count(gca) {
        let nl = gca.nodes[idx].nlabels.max(0) as usize;
        for gc in gca.nodes[idx].gcs.iter_mut().take(nl) {
            let mut i = 0usize;
            for r in 0..nu {
                for c in r..nu {
                    // (1 - regularize) * covars[i] in float, then += regularize * vars[r]
                    let scaled = sse::mul(sse::sub(1.0, regularize), gc.covars[i]);
                    gc.covars[i] = scaled;
                    if r == c {
                        gc.covars[i] = sse::add64(
                            f64::from(scaled),
                            sse::mul64(f64::from(regularize), vars[r]),
                        ) as f32;
                    }
                    i += 1;
                }
            }
        }
    }
    Ok(NO_ERROR)
}

/// The nodes the atlas holds (its grid's size, or fewer when its file ended early).
fn node_count(gca: &Gca) -> usize {
    let n = i64::from(gca.node_width) * i64::from(gca.node_height) * i64::from(gca.node_depth);
    (n.max(0) as usize).min(gca.nodes.len())
}

/// The flat index of node `(x, y, z)` when the atlas holds it.
pub fn node_index(gca: &Gca, x: i32, y: i32, z: i32) -> Option<usize> {
    if x < 0 || y < 0 || z < 0 || x >= gca.node_width || y >= gca.node_height || z >= gca.node_depth
    {
        return None;
    }
    let i = ((x as usize * gca.node_height as usize) + y as usize) * gca.node_depth as usize
        + z as usize;
    (i < gca.nodes.len()).then_some(i)
}

/// A covariance matrix printed (`MatrixPrint`), for the diagnostics of a node.
pub fn print_covariance(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gc: &Gc1d,
    ninputs: i32,
) -> Result<(), Fatal> {
    if let Some(m) = load_covariance_matrix(g, out, err, &gc.covars, ninputs)? {
        let mut sink = Vec::new();
        matrix_print(g, Some(&mut sink), out, err, Some(&m), 0);
        let _ = out.write_all(&sink);
    }
    Ok(())
}
