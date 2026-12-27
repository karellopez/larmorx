// SPDX-License-Identifier: Apache-2.0
//! The last fit (`specs/mri_watershed.md` §5.7, §5.8): each vertex with values of its own for the fluid and the grey matter
//! beside it.

use larmorx_core::math::tanh_glibc;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::balloon::{Balloon, Until, V3, bitw, displaced, held, three};
use super::fitted::{Samples, smooth};
use super::tissues::{self, Tissue};

/// A vertex's own values.
#[derive(Clone, Copy, Debug, Default)]
pub struct Own {
    pub fluid: f32,
    pub transition: f32,
    pub grey: f32,
}

/// The input's values between its voxels.
pub struct Image<'a> {
    v: &'a [u8],
    size: [usize; 3],
}

impl Image<'_> {
    pub fn of(v: &[u8], size: [usize; 3]) -> Image<'_> {
        Image { v, size }
    }

    /// `MRIsampleVolume` at a place in voxels; none beyond half a voxel outside.
    #[inline]
    pub fn at(&self, c: [f64; 3]) -> Option<f64> {
        let mut beside = [([0usize; 2], [0f64; 2]); 3];
        for a in 0..3 {
            let near = c[a].round_ties_even();
            if !(near >= 0.0 && near < self.size[a] as f64) {
                return None;
            }
            let v = c[a].max(0.0).min(self.size[a] as f64 - 1.0);
            let low = v as usize;
            let up = v - low as f64;
            beside[a] = ([low, (low + 1).min(self.size[a] - 1)], [1.0 - up, up]);
        }
        let [x, y, z] = beside;
        let mut sum = 0.0;
        for i in 0..2 {
            for j in 0..2 {
                for k in 0..2 {
                    let place = x.0[i] + self.size[0] * (y.0[j] + self.size[1] * z.0[k]);
                    sum += x.1[i] * y.1[j] * z.1[k] * f64::from(self.v[place]);
                }
            }
        }
        Some(sum)
    }
}

/// §5.7: every vertex's own values; the fluid's and the grey matter's of the whole brain change with them.
pub fn values(
    p: &mut Process,
    b: &Balloon,
    m: &Mri,
    image: &Image,
    csf: &mut i32,
    whole: &mut Tissue,
) -> Result<Vec<Own>, Stop> {
    let n = b.vertices();
    let mut found = vec![None; n];
    let most = f64::from((2 * *csf).min(whole.max));
    for v in 0..n {
        let (x, normal) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
        let at = |e: f32| {
            b.grid
                .at([0, 1, 2].map(|k| x[k] + e * normal[k]))
                .map(f64::from)
        };
        let value = |e: f32| image.at(at(e)).unwrap_or(0.0);
        let mut best = 0.0;
        for k in 0..40 {
            let e = 10.0 - 0.5 * k as f32;
            let (f, own, g) = (value(e + 1.0), value(e), value(e - 1.0));
            if !(f < own && own < g && f < most && g > f64::from(*csf)) {
                continue;
            }
            let (here, inner) = (at(e), at(e - 1.0));
            let d = if bitw(27) {
                [0, 1, 2].map(|k| here[k] - inner[k])
            } else {
                [0, 1, 2].map(|k| inner[k] - here[k])
            };
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let d = d.map(|v| v / l);
            let mut slope = 0.0;
            p.mri_sample_volume_derivative_scale(
                m, here[0], here[1], here[2], d[0], d[1], d[2], &mut slope, 1.0,
            )?;
            if if bitw(23) {
                slope >= best
            } else {
                slope > best
            } {
                best = slope;
                found[v] = Some((f as f32, g as f32, e));
            }
        }
        if best <= 5.0 || bitw(14) && best <= 0.0 {
            found[v] = None;
        }
    }
    let count = found.iter().flatten().count();
    if if bitw(15) {
        4 * count < 3 * n
    } else if bitw(16) {
        false
    } else {
        4 * (n - count) < 3 * n
    } {
        let mean = |of: fn(&(f32, f32, f32)) -> f32| {
            found
                .iter()
                .flatten()
                .map(|t| f64::from(of(t)))
                .sum::<f64>()
                / count as f64
        };
        let [f, g] = [mean(|t| t.0), mean(|t| t.1)];
        *csf = ((f64::from(*csf) + f) / 2.0) as i32;
        whole.grey = ((f64::from(whole.grey) + g) / 2.0) as i32;
    }
    // the values and their weight
    let mut own: Vec<[f32; 3]> = (0..n)
        .map(|v| {
            let usual = [*csf as f32, whole.grey as f32, 0.2];
            let Some((f, g, e)) = found[v] else {
                return usual;
            };
            let near = b
                .shape
                .rings
                .within(v, 1)
                .iter()
                .filter_map(|&j| found[j as usize]);
            let (mut sum, mut k) = (0f32, 0u32);
            if bitw(24) {
                sum = e;
                k = 1;
            }
            for t in near {
                sum += t.2;
                k += 1;
            }
            match k {
                0 => [f, g, 0.5],
                1 if bitw(24) => [f, g, 0.5],
                _ if ((sum / k as f32 - e).abs() < 3.0) => [f, g, 1.0],
                _ if bitw(18) => [f, g, 1.0],
                _ => usual,
            }
        })
        .collect();
    let averaged = |own: &Vec<[f32; 3]>| -> Vec<[f32; 3]> {
        (0..n)
            .map(|v| {
                let near = b.shape.rings.within(v, 1);
                let w = own[v][2];
                let mut sum = [own[v][0] * w, own[v][1] * w, w];
                for &j in near {
                    let q = own[j as usize];
                    sum[0] += q[0] * q[2];
                    sum[1] += q[1] * q[2];
                    sum[2] += q[2];
                }
                [
                    sum[0] / sum[2],
                    sum[1] / sum[2],
                    if bitw(22) {
                        w
                    } else {
                        sum[2] / (near.len() + 1) as f32
                    },
                ]
            })
            .collect()
    };
    for _ in 0..2 {
        own = averaged(&own);
    }
    // the fluid's and the grey matter's mean and deviation around each vertex, the weight
    let mut all: Vec<[f32; 5]> = (0..n)
        .map(|v| {
            let near = b.shape.rings.within(v, 1);
            let k = (near.len() + 1) as f32;
            let of = |a: usize| {
                let (mut sum, mut squares) = (own[v][a], own[v][a] * own[v][a]);
                for &j in near {
                    let q = own[j as usize][a];
                    sum += q;
                    squares += q * q;
                }
                let mean = sum / k;
                let deviation = (squares / k - mean * mean).max(0.0).sqrt();
                [
                    mean,
                    if bitw(19) {
                        deviation
                    } else if bitw(20) {
                        deviation.max(5.0)
                    } else {
                        deviation.clamp(5.0, 20.0)
                    },
                ]
            };
            let ([f, df], [g, dg]) = (of(0), of(1));
            [f, df, g, dg, own[v][2]]
        })
        .collect();
    for _ in 0..5 {
        all = (0..n)
            .map(|v| {
                let near = b.shape.rings.within(v, 1);
                let w = all[v][4];
                let mut sum = [0, 1, 2, 3].map(|a| all[v][a] * w);
                let mut weight = w;
                for &j in near {
                    let q = all[j as usize];
                    for a in 0..4 {
                        sum[a] += q[a] * q[4];
                    }
                    weight += q[4];
                }
                let [a, b, c, d] = sum.map(|s| s / weight);
                [
                    a,
                    b,
                    c,
                    d,
                    if bitw(21) {
                        w
                    } else {
                        weight / (near.len() + 1) as f32
                    },
                ]
            })
            .collect();
    }
    Ok(all
        .into_iter()
        .map(|[f, df, g, dg, _]| Own {
            fluid: f,
            transition: if bitw(25) {
                (f * df + g * dg) / (df + dg)
            } else if bitw(26) {
                (f + g) / 2.0
            } else {
                (f * dg + g * df) / (df + dg)
            },
            grey: g,
        })
        .collect())
}

/// §5.8: the last passes; their count. `bright`: what no tissue is brighter than.
pub fn last(
    p: &mut Process,
    b: &mut Balloon,
    source: &[u8],
    own: &[Own],
    bright: i32,
) -> Result<i32, Stop> {
    let until = Until {
        measure: 1.0,
        least: 10,
        most: 100,
        more: 0,
    };
    let planes = std::cell::RefCell::new(Vec::new());
    let bright = bright as f32;
    b.fit(
        p,
        &until,
        |b, v, around, _| {
            let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
            let [f, t, g] = [own[v].fluid, own[v].transition, own[v].grey]
                .map(|v| if bitw(13) { (v + 0.5) as i32 } else { v as i32 });
            let samples = Samples::of(b, source, x, n, planes.borrow()[v]);
            let full = pull(b, source, x, n, &samples, [f, t, g], bright);
            let force = full as f32;
            let q = bend(around.bend, around.far);
            let s = held(around.tangent);
            let _ = full;
            displaced(s, around.normal, q, n, force)
        },
        |b, _, _| {
            *planes.borrow_mut() = tissues::planes(b);
            Ok(())
        },
    )
}

/// The force along the normal in the last fit.
fn pull(
    b: &Balloon,
    source: &[u8],
    x: V3,
    n: V3,
    samples: &Samples,
    [f, t, g]: [i32; 3],
    bright: f32,
) -> f64 {
    let v = samples.first();
    let below = t as f32;
    if v == 0.0 {
        return -0.25;
    }
    if v <= f as f32 {
        return -0.1;
    }
    if v < below {
        return 0.0;
    }
    if v > bright {
        return -0.1;
    }
    let mut before = v;
    for h in 1..=9 {
        let now = f32::from(
            b.grid
                .value(source, [0, 1, 2].map(|k| x[k] - h as f32 * n[k])),
        );
        if now > bright && before > bright {
            return -0.2;
        }
        before = now;
    }
    samples.tissue(t, g, 0.15)
}

/// §5.8's end: the surface moved to the darkest place beside it.
pub fn darkest(p: &mut Process, b: &mut Balloon, image: &Image, passes: i32) -> Result<(), Stop> {
    if passes < 1 {
        return Ok(());
    }
    let until = Until {
        measure: -1.0,
        least: i32::MAX,
        most: passes - 2,
        more: 0,
    };
    let way = std::cell::RefCell::new(Vec::new());
    b.fit(
        p,
        &until,
        |b, v, around, _| {
            let n = three(&b.shape.normal[v]);
            displaced(around.tangent, around.normal, 0.5, n, way.borrow()[v])
        },
        |b, _, _| {
            let mut e: Vec<f32> = (0..b.vertices())
                .map(|v| {
                    let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
                    let mut best = (1000.0, 0.0);
                    for k in 0..5 {
                        let e = -1.0 + 0.5 * k as f32;
                        let at = b.grid.at([0, 1, 2].map(|k| x[k] + e * n[k])).map(f64::from);
                        let value = image.at(at).unwrap_or(1000.0);
                        if value < best.0 {
                            best = (value, e);
                        }
                    }
                    best.1
                })
                .collect();
            b.shape.average_numbers(&mut e, 2);
            e.iter_mut().for_each(|v| *v = v.clamp(-0.5, 0.5));
            *way.borrow_mut() = e;
            Ok(())
        },
    )?;
    let _ = tanh_glibc;
    Ok(())
}

/// §5.5's share of the bend in single precision.
fn bend(c: f32, far: f32) -> f32 {
    use larmorx_core::math::tanhf_glibc;
    const E: f64 = (1.0 / 3.33 + 1.0 / 10.0) / 2.0;
    const F: f64 = 6.0 / (1.0 / 3.33 - 1.0 / 10.0);
    let (e, f) = (E as f32, F as f32);
    let r = if bitw(10) {
        (f64::from(far * far) / (2.0 * (f64::from(c.abs()) + 0.00001))) as f32
    } else if bitw(11) {
        far * far / (2.0 * (f64::from(c.abs()) + 0.00001) as f32)
    } else {
        far * far / (2.0 * (c.abs() + 0.00001))
    };
    if bitw(12) {
        return ((1.0 + tanh_glibc(F * (1.0 / f64::from(r) - E))) / 2.0) as f32;
    }
    if bitw(14) {
        return ((1.0 + f64::from(tanhf_glibc((F * (1.0 / f64::from(r) - E)) as f32))) / 2.0)
            as f32;
    }
    (1.0 + tanhf_glibc(f * (1.0 / r - e))) / 2.0
}
