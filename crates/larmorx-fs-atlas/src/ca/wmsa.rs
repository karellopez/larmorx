// SPDX-License-Identifier: Apache-2.0
//! `-wmsa` (`specs/mri_ca_label.md` §5.9): the white matter's hypointensities found once more, side by side:
//! white matter deep in the white matter and as dark as they are, then three growths around them.

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::defects::{FS_1435, FS_1436};
use larmorx_fs_core::Process;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::cma;
use rayon::prelude::*;

use super::field::Field;
use super::gibbs::around;
use super::more::{Over, over};
use super::program::fatal;
use crate::em::criteria;
use crate::em::program::End;
use crate::names::label_name;
use crate::renorm::NONE;

/// How many of the 125 voxels around one are most of them, and half of them.
const MOST: f64 = 112.5;
const HALF: f64 = 62.5;

/// A tissue over the atlas.
#[derive(Clone)]
struct Tissue {
    means: Vec<f64>,
    /// The covariance's inverse, row by row (of one input the variance itself), and its determinant.
    spread: Vec<f64>,
    det: f64,
}

impl Tissue {
    /// `means` with the covariance of `of`; none without an inverse.
    fn new(means: Vec<f64>, of: &Over) -> Option<Tissue> {
        let n = means.len();
        if n == 1 {
            let v = of.covariance[0];
            return (v > 0.0).then(|| Tissue {
                means,
                spread: vec![v],
                det: v,
            });
        }
        let tri: Vec<f32> = of.covariance.iter().map(|&v| v as f32).collect();
        let whole = criteria::matrix(&tri, n, true);
        let (det, inverse) = criteria::determinant_and_inverse(&whole, n);
        (det != 0.0).then(|| Tissue {
            means,
            spread: inverse.into_iter().map(f64::from).collect(),
            det: f64::from(det),
        })
    }

    /// The squared distance of a voxel's values from the means.
    fn far(&self, v: &[f64]) -> f64 {
        let each = self.means.iter().zip(v);
        each.map(|(m, v)| (v - m).powi(2)).sum()
    }

    /// The squared distance in deviations.
    fn off(&self, v: &[f64]) -> f64 {
        let n = self.means.len();
        if n == 1 {
            return self.far(v) / self.spread[0];
        }
        let d = |k: usize| v[k] - self.means[k];
        (0..n)
            .map(|r| d(r) * (0..n).map(|c| self.spread[r * n + c] * d(c)).sum::<f64>())
            .sum()
    }

    fn density(&self, v: &[f64]) -> f64 {
        larmorx_core::math::exp_glibc(-0.5 * self.off(v)) / self.det.sqrt()
    }

    /// Whether every value lies nearer to this tissue's mean than to `other`'s.
    fn nearer(&self, other: &Tissue, v: &[f64]) -> bool {
        let both = self.means.iter().zip(&other.means);
        both.zip(v).all(|((a, b), v)| (v - a).abs() < (v - b).abs())
    }
}

/// The values of voxel `o` in every input.
fn values(f: &Field<'_>, o: usize) -> Vec<f64> {
    let every = f.point.len();
    (0..f.inputs())
        .map(|k| f64::from(f.image[o + k * every]))
        .collect()
}

/// The voxels of the 5 x 5 x 5 around `o`, held inside the volume.
fn wide([w, h, d]: [usize; 3], o: usize) -> impl Iterator<Item = usize> {
    let at = [o % w, o / w % h, o / (w * h)];
    let near = move |a: usize, n: usize| {
        (0..5usize).map(move |k| (at[a] + k).saturating_sub(2).min(n - 1))
    };
    near(2, d).flat_map(move |z| {
        near(1, h).flat_map(move |y| near(0, w).map(move |x| (z * h + y) * w + x))
    })
}

/// The hypointensities of both sides found in `labels` (`priors`: [`crate::renorm::class_priors`]).
pub fn relabel(
    p: &mut Process,
    f: &Field<'_>,
    labels: &mut [u16],
    priors: &[f32],
) -> Result<(), End> {
    // (whether each of the two defects would have changed something)
    let (spread, outside) = (AtomicBool::new(false), AtomicBool::new(false));
    let own = "-wmsa: the white matter's own variance (FreeSurfer takes the caudate's)";
    let reproduce = p.mode().reproduce();
    let before = labels.to_vec();
    for [white, hypo, caudate] in [[2u16, 78, 11], [41, 79, 50]] {
        let mut of = |l: u16, told: u16| -> Result<(Tissue, Over), End> {
            let known = f
                .atlas
                .class_label
                .iter()
                .zip(priors)
                .any(|(&k, &w)| k == l && w > 0.0);
            let of = over(f, l, priors, true);
            if known && let Some(tissue) = Tissue::new(of.means.clone(), &of) {
                return Ok((tissue, of));
            }
            p.errno = 0;
            let text = format!(
                "could not compute inverse covariance for {} ({told})",
                label_name(i32::from(told))
            );
            Err(fatal(p, codes::BAD_PARM, &text, b""))
        };
        let (mut w, own_white) = of(white, white)?;
        let mut other = w.clone();
        let with = |of: &Over| Tissue::new(own_white.means.clone(), of);
        if reproduce {
            // (the caudate's covariance, told as the white matter's where there is none)
            let caudate = of(caudate, white)?.1;
            w = with(&caudate).unwrap_or(w);
        }
        let h = of(hypo, hypo)?.0;
        let c = of(caudate, caudate);
        let (c, own_caudate) = match c {
            Ok(c) => c,
            Err(e) => {
                p.note(&FS_1435, own);
                return Err(e);
            }
        };
        if !reproduce {
            other = with(&own_caudate).unwrap_or(other);
        }
        let u = of(0, 0)?.0;
        let may = |o: usize| {
            let p = f.point[o];
            if p == NONE {
                outside.store(true, Ordering::Relaxed);
            }
            p != NONE
                && f.listed(p).any(|e| match f.atlas.prior_label[e] {
                    2 | 41 => f64::from(f.atlas.prior_value[e]) > 0.1,
                    l => cma::is_hypo(f64::from(l)),
                })
        };
        // deep in the white matter
        let deep: Vec<(usize, u16)> = (0..labels.len())
            .into_par_iter()
            .with_min_len(4096)
            .filter_map(|o| {
                let l = before[o];
                if l != white && l != hypo && l != 0 {
                    return None;
                }
                if l == 0 && !around(f.dims, o).any(|q| before[q] == white || before[q] == hypo) {
                    // (no half of them can be white matter then: cheap, most voxels)
                    return None;
                }
                let (mut matter, mut unknown) = (0u32, 0u32);
                for q in wide(f.dims, o) {
                    matter += u32::from(before[q] == white || before[q] == hypo);
                    unknown += u32::from(before[q] == 0);
                }
                let enough = if l == 0 {
                    f64::from(matter) >= HALF && f64::from(matter + unknown) >= MOST
                } else {
                    f64::from(matter) >= MOST
                };
                if !enough || !may(o) {
                    return None;
                }
                let v = &values(f, o)[..];
                let darker = |w: &Tissue| {
                    l == white
                        && h.density(v) > w.density(v)
                        && w.far(v) > h.far(v)
                        && w.off(v) > h.off(v)
                        && (h.nearer(w, v)
                            || (2.0 * h.far(v) < w.far(v) && 2.0 * h.off(v) < w.off(v)))
                };
                let is = darker(&w);
                if is != darker(&other) {
                    spread.store(true, Ordering::Relaxed);
                }
                Some((o, if is { hypo } else { l }))
            })
            .collect();
        for (o, l) in deep {
            labels[o] = l;
        }
        for _ in 0..3 {
            grow(f, labels, [white, hypo, caudate], [&w, &h, &c, &u], &may);
        }
    }
    if spread.into_inner() {
        p.note(&FS_1435, own);
    }
    if outside.into_inner() {
        p.note(&FS_1436, "-wmsa: a voxel outside the atlas keeps its label");
    }
    Ok(())
}

/// One growth: voxels beside a hypointensity become one, in place (x outermost, then y, then z).
fn grow(
    f: &Field<'_>,
    labels: &mut [u16],
    [white, hypo, caudate]: [u16; 3],
    [w, h, c, u]: [&Tissue; 4],
    may: &(impl Fn(usize) -> bool + Sync),
) {
    let copy = labels.to_vec();
    let cortex = if white == 2 { 3 } else { 42 };
    let [nx, ny, nz] = f.dims;
    // those that would become one, wherever a hypointensity comes to lie beside them
    let ready: Vec<bool> = (0..labels.len())
        .into_par_iter()
        .with_min_len(4096)
        .map(|o| {
            let l = copy[o];
            if l != white && l != 0 && l != caudate {
                return false;
            }
            let v = &values(f, o)[..];
            let own = if l == white {
                w
            } else if l == 0 {
                u
            } else {
                c
            };
            if !h.nearer(own, v) && !(l == white && 3.0 * h.far(v) < w.far(v)) {
                return false;
            }
            if around(f.dims, o).any(|q| copy[q] == cortex) {
                return false;
            }
            let (mut kin, mut matter) = (0u32, false);
            for q in wide(f.dims, o) {
                let l = copy[q];
                matter |= l == white || l == hypo;
                kin += u32::from(l == white || l == hypo || l == caudate || l == 0);
            }
            matter && f64::from(kin) >= MOST && may(o)
        })
        .collect();
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let o = (z * ny + y) * nx + x;
                if ready[o] && around(f.dims, o).any(|q| labels[q] == hypo) {
                    labels[o] = hypo;
                }
            }
        }
    }
}
