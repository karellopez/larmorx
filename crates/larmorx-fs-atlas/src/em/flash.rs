// SPDX-License-Identifier: Apache-2.0
//! Atlases of tissue parameters (T1 and PD) and of FLASH images brought to the input's sequences
//! (`specs/mri_em_register.md` §2a): the FLASH signal of a tissue, its slopes, the tissue that fits a
//! class's signals best, and the classes' new means and covariances.

use larmorx_core::defects::{FS_1445, FS_1446, FS_1448, FS_1449};
use larmorx_core::math::{cos, exp, sin};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::cli::f;
use super::criteria;
use super::program::{End, line};
use crate::gca::Atlas;
use crate::mgh::Geometry;
use crate::names::label_name;

/// An atlas's kinds (its file's type).
pub const KIND_FLASH: i32 = 1;
pub const KIND_PARAMETERS: i32 = 2;

/// An image's sequence: TR (ms), flip angle (radians), TE (ms).
pub type Sequence = [f64; 3];

/// The sequences an atlas's file records.
fn recorded(atlas: &Atlas) -> Vec<Sequence> {
    atlas.mr.iter().map(|s| s.map(f64::from)).collect()
}

/// The FLASH signal of a tissue.
pub fn signal(t1: f64, pd: f64, tr: f64, angle: f64) -> f64 {
    let (s, c) = (sin(angle), cos(angle));
    if t1.abs() < 1e-7 {
        return pd * s;
    }
    let e = exp(-tr / t1);
    pd * s * (1.0 - e) / (1.0 - c * e)
}

/// The signal's slopes along T1 and PD.
fn slopes(t1: f64, pd: f64, tr: f64, angle: f64) -> [f64; 2] {
    let kept = |v: f64| if v.abs() < 1e-7 { 0.0001 } else { v };
    let (s, c, e) = (sin(angle), cos(angle), exp(tr / t1));
    let d = kept(t1 * (e - c));
    [
        e * pd * tr * (c - 1.0) * s / (d * d),
        (e - 1.0) * s / kept(e - c),
    ]
}

/// The slopes of several sequences, a row each.
fn jacobian(t1: f64, pd: f64, to: &[Sequence]) -> Matrix {
    let mut j = Matrix::zeros(to.len() as i32, 2, MATRIX_REAL);
    for (r, s) in to.iter().enumerate() {
        for (c, v) in slopes(t1, pd, s[0], s[1]).into_iter().enumerate() {
            j.set(r as i32 + 1, c as i32 + 1, v as f32);
        }
    }
    j
}

fn made(r: Returned<Matrix>) -> Option<Matrix> {
    match r {
        Returned::New(m) => Some(m),
        _ => None,
    }
}

/// `J C J^T`.
fn carried(p: &mut Process, j: &Matrix, c: &Matrix) -> Result<Option<Matrix>, Stop> {
    let Some(jt) = made(p.matrix_transpose(j, None)?) else {
        return Ok(None);
    };
    let Some(jc) = made(p.matrix_multiply(Some(j), Some(c), None)?) else {
        return Ok(None);
    };
    Ok(made(p.matrix_multiply(Some(&jc), Some(&jt), None)?))
}

/// The debugging options' part in a mapping: the node and the label whose numbers are printed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown {
    pub voxel: Option<[i32; 3]>,
    pub label: Option<i32>,
}

/// A new atlas on the grids of `from` whose classes have `n` inputs.
fn on_grids_of(from: &Atlas, n: usize) -> Atlas {
    let classes = from.class_label.len();
    Atlas {
        ninputs: n,
        kind: KIND_FLASH,
        mr: vec![[0.0; 3]; n],
        class_mean: vec![0.0; classes * n],
        class_cov: vec![0.0; classes * n * (n + 1) / 2],
        geometry: Geometry {
            sizes: [1.0; 3],
            ..from.geometry.clone()
        },
        ..from.clone()
    }
}

/// Whose numbers a class's covariance keeps of `J C J^T`, whose two triangles differ in their last bits (observed: the
/// labelling program's written atlas holds the lower one's, the affine registration's log densities the upper one's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Triangle {
    Lower,
    Upper,
}

/// Stores a class's covariance.
fn store(atlas: &mut Atlas, c: usize, m: Option<&Matrix>, of: Triangle) {
    let (n, ncov) = (atlas.ninputs, atlas.ncov());
    let mut k = c * ncov;
    for r in 0..n {
        for col in r..n {
            atlas.class_cov[k] = match m {
                Some(m) if of == Triangle::Lower => m.at(col as i32 + 1, r as i32 + 1),
                Some(m) => m.at(r as i32 + 1, col as i32 + 1),
                None => f32::from(u8::from(r == col)),
            };
            k += 1;
        }
    }
}

fn no_neighbours(p: &mut Process, atlas: &Atlas) -> Result<(), End> {
    if atlas.flags & 1 != 0 {
        p.note(
            &FS_1445,
            "an atlas without neighbour statistics mapped to the input's sequences",
        );
        if p.mode().reproduce() {
            p.flush();
            return Err(End::Status(139));
        }
    }
    Ok(())
}

/// An atlas of T1 and PD made one of the inputs' FLASH images.
pub fn from_parameters(
    p: &mut Process,
    from: &Atlas,
    to: &[Sequence],
    shown: Shown,
    of: Triangle,
) -> Result<Atlas, End> {
    let n = to.len();
    if from.ninputs != 2 {
        p.errno = 0;
        let text = format!(
            "GCAcreateFlashGCAfromParameterGCA: input gca must be T1/PD (ninputs={}, should be 2",
            from.ninputs
        );
        return Err(super::program::fatal(p, codes::BAD_PARM, text.as_bytes()));
    }
    no_neighbours(p, from)?;
    let mut out = on_grids_of(from, n);
    let [nx, ny, nz] = from.node_dims;
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let node = from.node_index(x, y, z);
                let range = from.class_start[node] as usize..from.class_start[node + 1] as usize;
                for c in range.clone() {
                    let label = i32::from(from.class_label[c]);
                    let (t1, pd) = (from.class_mean[2 * c], from.class_mean[2 * c + 1]);
                    if t1 < 0.0 {
                        warn_negative(p, from, [x, y, z], range.clone(), (t1, pd));
                    }
                    let tissue = (
                        f64::from(if t1 > 10.0 { t1 } else { 10.0 }),
                        f64::from(if pd > 0.0 { pd } else { 0.0 }),
                    );
                    let here = [x, y, z].map(|v| v as i32);
                    let told = shown.voxel == Some(here) && shown.label.is_none_or(|l| l == label);
                    means(p, &mut out, c, tissue, to, told.then_some((here, label)));
                    let m = if t1 < 50.0 {
                        None
                    } else {
                        let tri = &from.class_cov[3 * c..3 * c + 3];
                        let mut cov = Matrix::zeros(2, 2, MATRIX_REAL);
                        for (k, v) in criteria::matrix(tri, 2, true).into_iter().enumerate() {
                            cov.set(k as i32 / 2 + 1, k as i32 % 2 + 1, v);
                        }
                        carried(p, &jacobian(tissue.0, tissue.1, to), &cov)?
                    };
                    store(&mut out, c, m.as_ref(), of);
                    if told {
                        line(p, "predicted covariance matrix:");
                        let mut shown = Matrix::zeros(n as i32, n as i32, MATRIX_REAL);
                        let ncov = out.ncov();
                        let whole =
                            criteria::matrix(&out.class_cov[c * ncov..(c + 1) * ncov], n, true);
                        for (k, v) in whole.into_iter().enumerate() {
                            shown.set((k / n) as i32 + 1, (k % n) as i32 + 1, v);
                        }
                        p.matrix_print(Some(false), Some(&shown), 5);
                    }
                }
            }
        }
    }
    if let Some(label) = shown.label {
        label_means(p, &out, label);
    }
    Ok(out)
}

/// The class's new means: the tissue's signals.
fn means(
    p: &mut Process,
    out: &mut Atlas,
    c: usize,
    (t1, pd): (f64, f64),
    to: &[Sequence],
    told: Option<([i32; 3], i32)>,
) {
    let n = to.len();
    for (i, s) in to.iter().enumerate() {
        let v = signal(t1, pd, s[0], s[1]) as f32;
        out.class_mean[c * n + i] = v;
        if let Some(([x, y, z], label)) = told {
            line(
                p,
                format!(
                    "gcan({x}, {y}, {z}) {}: image[{i}] (fa={}) predicted mean ({},{}) --> {}",
                    label_name(label),
                    f("%2.1f", s[1].to_degrees()),
                    f("%2.1f", t1),
                    f("%2.1f", pd),
                    f("%2.1f", f64::from(v))
                ),
            );
        }
    }
}

fn warn_negative(
    p: &mut Process,
    from: &Atlas,
    [x, y, z]: [usize; 3],
    classes: std::ops::Range<usize>,
    (t1, pd): (f32, f32),
) {
    let stars = "WARN: ******************************************";
    line(p, stars);
    line(
        p,
        format!(
            "WARN: ({x}, {y}, {z}) has T1 = {} < 0 and PD = {}",
            f("%f", f64::from(t1)),
            f("%f", f64::from(pd))
        ),
    );
    line(p, format!("WARN: nlabels = {}", classes.len()));
    for (i, c) in classes.enumerate() {
        line(p, format!("WARN: {i}: label = {}", from.class_label[c]));
    }
    line(p, "WARN: make T1 = 10 msec");
    line(p, stars);
}

/// `-debug_label`'s line: the label's means over its classes.
fn label_means(p: &mut Process, atlas: &Atlas, label: i32) {
    p.note(&FS_1448, "a label's mean intensities summed from 0");
    let n = atlas.ninputs;
    let (mut sums, mut count) = (vec![0f64; n], 0.0f64);
    for (l, m) in atlas.class_label.iter().zip(atlas.class_mean.chunks(n)) {
        if i32::from(*l) == label {
            sums.iter_mut()
                .zip(m)
                .for_each(|(s, &v)| *s += f64::from(v));
            count += 1.0;
        }
    }
    let text: String = sums.iter().map(|s| f("%2.1f ", s / count)).collect();
    line(
        p,
        format!("label {} ({label}): means = {text}", label_name(label)),
    );
}

/// The T1 values a fit looks at: 10 to 10000 ms in steps of 5.
const FIRST: f64 = 10.0;
const STEP: f64 = 5.0;
const COUNT: usize = 1999;

/// The signals at PD 1 of the T1 values for each of an atlas's sequences, and their lengths.
struct Fit {
    signals: Vec<Vec<f64>>,
    lengths: Vec<f64>,
}

/// The table's entry of a T1.
fn entry(t1: f64) -> usize {
    (((t1 - FIRST) / STEP).round().max(0.0) as usize).min(COUNT - 1)
}

impl Fit {
    fn new(from: &[Sequence]) -> Fit {
        let signals: Vec<Vec<f64>> = from
            .iter()
            .map(|s| {
                (0..COUNT)
                    .map(|k| {
                        let t1 = FIRST + STEP * k as f64;
                        signal(t1, 1.0, s[0], s[1])
                    })
                    .collect()
            })
            .collect();
        let lengths = (0..COUNT)
            .map(|k| signals.iter().map(|s| s[k] * s[k]).sum::<f64>().sqrt())
            .collect();
        Fit { signals, lengths }
    }

    /// The T1 and PD whose signals are nearest to a class's means in direction.
    fn tissue(&self, means: &[f32]) -> (f64, f64) {
        let length = means.iter().map(|&v| f64::from(v * v)).sum::<f64>().sqrt();
        if length == 0.0 {
            return (10.0, 10.0);
        }
        let unit: Vec<f32> = means
            .iter()
            .map(|&v| (f64::from(v) / length) as f32)
            .collect();
        let far = |t1: f64| -> f64 {
            let k = entry(t1);
            self.signals
                .iter()
                .zip(&unit)
                .map(|(s, &u)| {
                    let d = s[k] / self.lengths[k] - f64::from(u);
                    d * d
                })
                .sum()
        };
        let (mut at, mut range) = (4995.0f64, 4995.0f64);
        loop {
            let (up, down) = (
                (at + range / 2.0).min(10_000.0),
                (at - range / 2.0).max(FIRST),
            );
            let (here, above, below) = (far(at), far(up), far(down));
            if below <= here && below <= above {
                at = down;
            } else if above < here {
                at = up;
            }
            range /= 2.0;
            if entry(up).abs_diff(entry(down)) <= 3 {
                break;
            }
        }
        (at, length / self.lengths[entry(at)])
    }
}

/// An atlas of FLASH images brought to other sequences.
pub fn from_flash(
    p: &mut Process,
    from: &Atlas,
    to: &[Sequence],
    of: Triangle,
) -> Result<Atlas, End> {
    no_neighbours(p, from)?;
    let source_sequences = recorded(from);
    let fit = Fit::new(&source_sequences);
    if let Some(k) = (0..COUNT - 1).find(|&k| fit.lengths[k].abs() < f64::from(f32::EPSILON)) {
        line(p, format!("norms[{k}] is zero!"));
        p.note(
            &FS_1449,
            "an atlas whose sequences give no signal ends the program with status 1",
        );
        p.flush();
        return Err(End::Status(i32::from(!p.mode().reproduce())));
    }
    let mut out = on_grids_of(from, to.len());
    out.mr = to.iter().map(|s| s.map(|v| v as f32)).collect();
    let (n, ncov) = (from.ninputs, from.ncov());
    let [nx, ny, nz] = from.node_dims;
    for node in 0..nx * ny * nz {
        for c in from.class_start[node] as usize..from.class_start[node + 1] as usize {
            let (t1, pd) = fit.tissue(&from.class_mean[c * n..(c + 1) * n]);
            let tissue = (t1.max(10.0), pd.max(0.0));
            means(p, &mut out, c, tissue, to, None);
            let m = if t1 < 50.0 {
                None
            } else {
                // the covariance taken to T1 and PD by the sequences' slopes, then to the new ones
                let source = jacobian(tissue.0, tissue.1, &source_sequences);
                let inverse = made(p.matrix_pseudo_inverse(&source, None)?);
                match inverse {
                    Some(inverse) => {
                        let mut cov = Matrix::zeros(n as i32, n as i32, MATRIX_REAL);
                        let tri = &from.class_cov[c * ncov..(c + 1) * ncov];
                        for (k, v) in criteria::matrix(tri, n, true).into_iter().enumerate() {
                            cov.set((k / n) as i32 + 1, (k % n) as i32 + 1, v);
                        }
                        match carried(p, &inverse, &cov)? {
                            Some(own) => carried(p, &jacobian(tissue.0, tissue.1, to), &own)?,
                            None => None,
                        }
                    }
                    None => {
                        p.note(
                            &FS_1446,
                            "a class whose sequences' slopes have no pseudo-inverse: a unit covariance",
                        );
                        if p.mode().reproduce() {
                            p.flush();
                            return Err(End::Status(139));
                        }
                        None
                    }
                }
            };
            store(&mut out, c, m.as_ref(), of);
        }
    }
    Ok(out)
}

/// Whether an atlas's sequences are the inputs'.
pub fn same(atlas: &Atlas, to: &[Sequence]) -> bool {
    atlas.ninputs == to.len()
        && recorded(atlas)
            .iter()
            .zip(to)
            .all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < f64::from(f32::EPSILON)))
}

/// Every class's means made of length 100.
pub fn unit_means(atlas: &mut Atlas) {
    let n = atlas.ninputs;
    for m in atlas.class_mean.chunks_mut(n) {
        let length = m
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            .sqrt();
        if length.abs() >= f64::from(f32::EPSILON) {
            m.iter_mut()
                .for_each(|v| *v = (f64::from(*v) * 100.0 / length) as f32);
        }
    }
}
