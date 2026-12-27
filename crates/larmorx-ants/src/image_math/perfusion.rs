// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on perfusion and magnetization transfer images
//! (`ImageMath_Templates.hxx`, ANTs v2.6.5): the cerebral blood flow of a series of alternating
//! control and label volumes ([`blood_flow`]: `PASL`, `pCASL`), of a relative difference
//! ([`quantify_pulsed`], `PASLQuantifyCBF`, whose filter,
//! `Utilities/itkPulsedArterialSpinLabeledCerebralBloodFlowImageFilter`, never runs in ANTs 2.6.5)
//! and the magnetization transfer ratio ([`transfer_ratio`], `MTR`).

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::math;
use larmorx_core::parallel;
use larmorx_image::FilterError;
use larmorx_image::itk_math::almost_equal_f32;
use rayon::prelude::*;

use super::grids::offsets_at;

/// The labelling of [`blood_flow`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Labelling {
    Pulsed,
    PseudoContinuous,
}

/// The equilibrium magnetization ANTs takes ("Impact of equilibrium magnetization of blood on ASL
/// quantification", Chen et al.).
pub const EQUILIBRIUM: f32 = 2800.0;

/// `0/0` in float, as the x86-64 processor gives it.
fn invalid_nan() -> f32 {
    f32::from_bits(0xffc0_0000)
}

/// `PASL` and `pCASL`: the mean over the pairs of volumes of `λ·ΔM / scaling`, in 1/ms, for a
/// series of `times` volumes of `volume` voxels, its slices of `slice` voxels (`slice = volume`
/// for one slice). `m0` is the equilibrium image, on the volumes' grid.
///
/// Where ANTs departs from the models it states, and [`UpstreamDefects::Reproduce`] does as ANTs:
///
/// - the values of `m0` are not used: they only say where nothing is computed (0), and 2,800
///   stands for all the others (ANTS-200);
/// - pulsed: the time a slice waits is taken from the number of the volume, so the decay grows
///   along the series; it belongs to the slice (ANTS-201);
/// - pseudo-continuous: `4·α·M₀·T₁ₜ·(e^(−(τ+w)/T₁ₐ) − e^(−w/T₁ₜ))` stands for the model's
///   `2·α·M₀·T₁ₐ·(e^(−w/T₁ₐ) − e^(−(τ+w)/T₁ₐ))`, and the sign does not follow which volume is the
///   control (ANTS-201);
/// - where nothing is computed ANTs writes NaN, not 0 (ANTS-202).
#[allow(clippy::too_many_arguments)]
pub fn blood_flow(
    data: &[f32],
    volume: usize,
    slice: usize,
    first_is_control: bool,
    m0: Option<&[f32]>,
    labelling: Labelling,
    mode: UpstreamDefects,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let times = data.len() / volume.max(1);
    let fix = mode.fix();
    const LAMBDA: f64 = 0.9;
    const T1_BLOOD: f64 = 1650.0;
    // What multiplies M₀ in the denominator, in ANTs' order of operations: (before M₀, after it).
    let pulsed = |delay: f64| -> (f64, f64, f64) {
        let ti1 = 600.0;
        let ti2 = ti1 + delay * 42.0;
        (2.0 * 0.95, ti1, math::exp(-ti2 / T1_BLOOD))
    };
    let continuous = || -> (f64, f64, f64) {
        let (tau, w, t1_tissue) = (2100.0, 700.0, 1300.0);
        if fix {
            let decay = math::exp(-w / T1_BLOOD) - math::exp(-(tau + w) / T1_BLOOD);
            (2.0 * 0.85, T1_BLOOD, decay)
        } else {
            let decay = math::exp(-(tau + w) / T1_BLOOD) - math::exp(-w / t1_tissue);
            (4.0 * 0.85, t1_tissue, decay)
        }
    };
    let by_volume: Vec<(f64, f64, f64)> = (0..times)
        .map(|t| match labelling {
            Labelling::Pulsed => pulsed(t as f64),
            Labelling::PseudoContinuous => continuous(),
        })
        .collect();
    let mut out = vec![0.0f32; volume];
    parallel::with_threads(n_threads, || {
        out.par_chunks_mut(slice).enumerate().for_each(|(z, out)| {
            let of_slice = pulsed(z as f64);
            for (v, o) in out.iter_mut().enumerate() {
                let v = z * slice + v;
                let mut equilibrium = EQUILIBRIUM;
                let mut inside = true;
                if let Some(m) = m0 {
                    inside = !almost_equal_f32(m[v], 0.0);
                    if fix {
                        equilibrium = m[v];
                    }
                }
                let (mut total, mut pairs) = (0.0f64, 0u32);
                if inside {
                    for t in (1..times).step_by(2) {
                        let at = |t: usize| f64::from(data[t * volume + v]);
                        let odd_control = at(t) - at(t - 1);
                        let difference = match labelling {
                            Labelling::PseudoContinuous if !fix => odd_control,
                            _ if first_is_control => at(t - 1) - at(t),
                            _ => odd_control,
                        };
                        let (before, after, decay) = if fix && labelling == Labelling::Pulsed {
                            of_slice
                        } else {
                            by_volume[t]
                        };
                        let scaling = before * f64::from(equilibrium) * after * decay;
                        total += match labelling {
                            Labelling::PseudoContinuous if !fix => -(LAMBDA * difference) / scaling,
                            _ => LAMBDA * difference / scaling,
                        };
                        pairs += 1;
                    }
                }
                *o = if pairs > 0 {
                    (total / f64::from(pairs)) as f32
                } else if fix {
                    0.0
                } else {
                    invalid_nan()
                };
            }
        });
    })?;
    Ok(out)
}

/// The parameters of [`quantify_pulsed`], with the defaults ANTs' help names (times in ms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PulsedParameters {
    pub ti1: f64,
    pub ti2: f64,
    pub t1_blood: f64,
    pub lambda: f64,
    pub alpha: f64,
    pub slice_delay: f64,
}

impl Default for PulsedParameters {
    fn default() -> Self {
        PulsedParameters {
            ti1: 700.0,
            ti2: 1900.0,
            t1_blood: 1664.0,
            lambda: 0.9,
            alpha: 0.95,
            slice_delay: 45.0,
        }
    }
}

/// `PASLQuantifyCBF`: the cerebral blood flow in ml/100 g/min of the differences `data` (volumes
/// of slices of `slice` voxels) over the equilibrium image `m0`, by the QUIPSS II model (Wong et
/// al. 1998): `6·10⁶·λ·ΔM/M₀ / (2·α·TI₁·e^(−TI₂(z)/T₁))` with the times in ms and
/// `TI₂(z) = TI₂ + z·delay` for slice `z` (from 0); 0 where `m0` is 0.
///
/// ANTs aborts on every image (ANTS-203). Its filter as written would give the time from the end of
/// the bolus (`TI₂ − TI₁`), the first slice a negative delay, and λ twice.
pub fn quantify_pulsed(
    data: &[f32],
    m0: &[f32],
    slice: usize,
    p: &PulsedParameters,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let volume = m0.len();
    let slices = volume / slice.max(1);
    let factor: Vec<f64> = (0..slices)
        .map(|z| {
            let ti2 = p.ti2 + z as f64 * p.slice_delay;
            6.0e6 * p.lambda / (2.0 * p.alpha * p.ti1 * math::exp(-ti2 / p.t1_blood))
        })
        .collect();
    let mut out = vec![0.0f32; data.len()];
    parallel::with_threads(n_threads, || {
        out.par_chunks_mut(slice)
            .zip(data.par_chunks(slice))
            .enumerate()
            .for_each(|(k, (out, data))| {
                let z = k % slices;
                let m0 = &m0[z * slice..(z + 1) * slice];
                for ((o, &d), &m) in out.iter_mut().zip(data).zip(m0) {
                    if m != 0.0 {
                        *o = (f64::from(d) / f64::from(m) * factor[z]) as f32;
                    }
                }
            });
    })?;
    Ok(out)
}

/// `MTR`: `(M₀ − M₁) / M₀` in float, within 0 and 1, for the voxels of `mask` above 0 (all of them
/// without one); 0 elsewhere. Where both images are 0 ANTs writes NaN (ANTS-202): kept with
/// [`UpstreamDefects::Reproduce`], else 0.
pub fn transfer_ratio(
    m0: &[f32],
    m1: &[f32],
    mask: Option<&[f32]>,
    mode: UpstreamDefects,
) -> Vec<f32> {
    m0.iter()
        .zip(m1)
        .enumerate()
        .map(|(v, (&m0, &m1))| {
            if mask.is_some_and(|m| m[v].is_nan() || m[v] <= 0.0) {
                return 0.0;
            }
            let ratio = (m0 - m1) / m0;
            if ratio.is_nan() {
                if mode.fix() { 0.0 } else { invalid_nan() }
            } else {
                ratio.clamp(0.0, 1.0)
            }
        })
        .collect()
}

/// [`transfer_ratio`] as ANTs does it with a mask of another size (ANTS-07): it walks over the mask
/// and reads and writes the images at its indices. Beyond `m1`'s memory 0 is read; nothing is
/// written beyond the output's, where ANTs writes into other memory.
pub fn transfer_ratio_apart(
    m0: &[f32],
    size: &[usize],
    (m1, m1_size): (&[f32], &[usize]),
    (mask, mask_size): (&[f32], &[usize]),
) -> Vec<f32> {
    let mut out = vec![0.0; m0.len()];
    let places = offsets_at(size, mask_size).zip(offsets_at(m1_size, mask_size));
    for (&m, (at, at1)) in mask.iter().zip(places) {
        if m > 0.0 && at < m0.len() {
            let ratio = (m0[at] - m1.get(at1).copied().unwrap_or(0.0)) / m0[at];
            out[at] = if ratio.is_nan() {
                invalid_nan()
            } else {
                ratio.clamp(0.0, 1.0)
            };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use UpstreamDefects::{Fix, Reproduce};

    #[test]
    fn the_flow_of_a_series() {
        // Two slices of one voxel, control first, a difference of 28 with an equilibrium of 2,800.
        let data: Vec<f32> = [128.0, 128.0, 100.0, 100.0].repeat(3);
        let run = |labelling, first, m0: Option<&[f32]>, mode| {
            blood_flow(&data, 2, 1, first, m0, labelling, mode, 2).unwrap()
        };
        let expected =
            |z: f64| 0.9 * 0.01 / (2.0 * 0.95 * 600.0 * (-(600.0 + z * 42.0) / 1650.0f64).exp());
        let fix = run(Labelling::Pulsed, true, None, Fix);
        assert!((f64::from(fix[0]) / expected(0.0) - 1.0).abs() < 1e-6);
        assert!((f64::from(fix[1]) / expected(1.0) - 1.0).abs() < 1e-6);
        // ANTs: the same for both slices, the volumes 1, 3 and 5.
        let ants = run(Labelling::Pulsed, true, None, Reproduce);
        let mean = (expected(1.0) + expected(3.0) + expected(5.0)) / 3.0;
        assert_eq!(ants[0], ants[1]);
        assert!((f64::from(ants[0]) / mean - 1.0).abs() < 1e-6);
        // The equilibrium image: its values by default, only its zeros in ANTs.
        let m0 = [1400.0, 0.0];
        let fix = run(Labelling::Pulsed, true, Some(&m0), Fix);
        assert!((f64::from(fix[0]) / expected(0.0) - 2.0).abs() < 1e-6);
        assert_eq!(fix[1], 0.0);
        let again = run(Labelling::Pulsed, true, Some(&m0), Reproduce);
        assert_eq!(again[0], ants[0]);
        assert!(again[1].is_nan());
        // The control's place gives the sign; not in ANTs' pCASL.
        let c = |first, mode| run(Labelling::PseudoContinuous, first, None, mode)[0];
        assert!(c(true, Fix) > 0.0 && c(false, Fix) == -c(true, Fix));
        assert!(c(true, Reproduce) < 0.0 && c(false, Reproduce) == c(true, Reproduce));
    }

    #[test]
    fn the_flow_of_a_ratio_and_the_transfer_ratio() {
        let p = PulsedParameters::default();
        let out = quantify_pulsed(&[1.0, 1.0, 2.0, 5.0], &[100.0, 100.0], 1, &p, 1).unwrap();
        // 1 % of the equilibrium is about 127 ml/100 g/min at TI2 = 1.9 s.
        let first = 6e6 * 0.9 * 0.01 / (2.0 * 0.95 * 700.0 * (-1900.0f64 / 1664.0).exp());
        assert!((f64::from(out[0]) / first - 1.0).abs() < 1e-6);
        assert!(out[1] > out[0] && (out[2] / out[0] - 2.0).abs() < 1e-6);
        assert_eq!(quantify_pulsed(&[1.0], &[0.0], 1, &p, 1).unwrap(), [0.0]);

        let (a, b) = ([10.0, 10.0, 0.0, 0.0, 5.0], [4.0, 12.0, 3.0, 0.0, -5.0]);
        let r = transfer_ratio(&a, &b, None, Reproduce);
        assert_eq!((r[0], r[1], r[2], r[4]), (0.6, 0.0, 0.0, 1.0));
        assert!(r[3].is_nan() && r[3].is_sign_negative());
        let r = transfer_ratio(&a, &b, Some(&[1.0, 1.0, 1.0, 1.0, 0.0]), Fix);
        assert_eq!((r[3], r[4]), (0.0, 0.0));
    }
}
