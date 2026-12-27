// SPDX-License-Identifier: Apache-2.0
//! The last fit (`specs/mri_watershed.md` §5.7, §5.8): each vertex with values of its own for the fluid and the grey matter
//! beside it.

use larmorx_core::math::tanhf_glibc;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::balloon::{Balloon, Until, V3, displaced, held, three};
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
            let d = [0, 1, 2].map(|k| inner[k] - here[k]);
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let d = d.map(|v| v / l);
            let mut slope = 0.0;
            p.mri_sample_volume_derivative_scale(
                m, here[0], here[1], here[2], d[0], d[1], d[2], &mut slope, 1.0,
            )?;
            if slope > best {
                best = slope;
                found[v] = Some((f as f32, g as f32, e));
            }
        }
        if best <= 5.0 {
            found[v] = None;
        }
    }
    let count = found.iter().flatten().count();
    if 4 * (n - count) < 3 * n {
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
            for t in near {
                sum += t.2;
                k += 1;
            }
            match k {
                0 => [f, g, 0.5],
                _ if ((sum / k as f32 - e).abs() < 3.0) => [f, g, 1.0],
                _ => usual,
            }
        })
        .collect();
    // (forms of the averages, by LX_K: ones the first, tens the deviations, hundreds the second)
    let k_ = super::balloon::mode();
    let (ka, kd, ks, kt) = (k_ % 10, k_ / 10 % 10, k_ / 100 % 10, k_ / 1000 % 10);
    let e = |v: f32| f64::from(v);
    let mean = |values: &dyn Fn(usize) -> (f32, f32), v: usize, form: u32| -> f32 {
        let near = b.shape.rings.within(v, 1);
        let (x, w) = values(v);
        match form {
            0 => {
                let (mut s, mut q) = (x * w, w);
                for &j in near {
                    let (y, u) = values(j as usize);
                    s += y * u;
                    q += u;
                }
                s / q
            }
            1 => {
                let (mut s, mut q) = (e(x) * e(w), e(w));
                for &j in near {
                    let (y, u) = values(j as usize);
                    s += e(y) * e(u);
                    q += e(u);
                }
                (s / q) as f32
            }
            2 => {
                let (mut s, mut q) = (0f32, 0f32);
                for &j in near {
                    let (y, u) = values(j as usize);
                    s += y * u;
                    q += u;
                }
                (s + x * w) / (q + w)
            }
            3 => {
                let (mut s, mut q) = (e(x * w), e(w));
                for &j in near {
                    let (y, u) = values(j as usize);
                    s += e(y * u);
                    q += e(u);
                }
                (s / q) as f32
            }
            4 => {
                let (mut s, mut q) = (e(x * w), w);
                for &j in near {
                    let (y, u) = values(j as usize);
                    s += e(y * u);
                    q += u;
                }
                (s / e(q)) as f32
            }
            5 => {
                let (mut s, mut q) = (x * w, w);
                for &j in near {
                    let (y, u) = values(j as usize);
                    s += y * u;
                    q += u;
                }
                s * (1.0 / q)
            }
            6 => {
                let (mut s, mut q) = (e(x) * e(w), w);
                for &j in near {
                    let (y, u) = values(j as usize);
                    s += e(y) * e(u);
                    q += u;
                }
                (s / e(q)) as f32
            }
            _ => {
                let (mut s, mut q) = (0f64, 0f64);
                for &j in near {
                    let (y, u) = values(j as usize);
                    s += e(y) * e(u);
                    q += e(u);
                }
                ((s + e(x) * e(w)) / (q + e(w))) as f32
            }
        }
    };
    let weight = |values: &dyn Fn(usize) -> f32, v: usize, form: u32| -> f32 {
        let near = b.shape.rings.within(v, 1);
        let k = (near.len() + 1) as f32;
        if form % 2 == 0 && form != 2 {
            near.iter().fold(values(v), |s, &j| s + values(j as usize)) / k
        } else if form == 2 {
            (near.iter().fold(0f32, |s, &j| s + values(j as usize)) + values(v)) / k
        } else {
            (near
                .iter()
                .fold(e(values(v)), |s, &j| s + e(values(j as usize)))
                / e(k)) as f32
        }
    };
    for _ in 0..2 {
        own = (0..n)
            .map(|v| {
                [
                    mean(&|j| (own[j][0], own[j][2]), v, ka),
                    mean(&|j| (own[j][1], own[j][2]), v, ka),
                    weight(&|j| own[j][2], v, ka),
                ]
            })
            .collect();
    }
    let mut all: Vec<[f32; 5]> = (0..n)
        .map(|v| {
            let near = b.shape.rings.within(v, 1);
            let k = (near.len() + 1) as f32;
            let of = |a: usize| -> [f32; 2] {
                let x = own[v][a];
                match kd {
                    0 => {
                        let (mut s, mut q) = (x, x * x);
                        for &j in near {
                            let y = own[j as usize][a];
                            s += y;
                            q += y * y;
                        }
                        let m = s / k;
                        [m, (q / k - m * m).max(0.0).sqrt().clamp(5.0, 20.0)]
                    }
                    1 => {
                        let (mut s, mut q) = (e(x), e(x) * e(x));
                        for &j in near {
                            let y = e(own[j as usize][a]);
                            s += y;
                            q += y * y;
                        }
                        let m = s / e(k);
                        [
                            m as f32,
                            (q / e(k) - m * m).max(0.0).sqrt().clamp(5.0, 20.0) as f32,
                        ]
                    }
                    2 => {
                        let (mut s, mut q) = (0f32, 0f32);
                        for &j in near {
                            let y = own[j as usize][a];
                            s += y;
                            q += y * y;
                        }
                        let m = (s + x) / k;
                        [
                            m,
                            ((q + x * x) / k - m * m).max(0.0).sqrt().clamp(5.0, 20.0),
                        ]
                    }
                    3 => {
                        let m = near.iter().fold(x, |s, &j| s + own[j as usize][a]) / k;
                        let q = near.iter().fold((x - m) * (x - m), |s, &j| {
                            let y = own[j as usize][a] - m;
                            s + y * y
                        });
                        [m, (q / k).sqrt().clamp(5.0, 20.0)]
                    }
                    4 => {
                        let m = near.iter().fold(x, |s, &j| s + own[j as usize][a]) / k;
                        let q = near.iter().fold(0f32, |s, &j| {
                            let y = own[j as usize][a] - m;
                            s + y * y
                        }) + (x - m) * (x - m);
                        [m, (e(q) / e(k)).sqrt().clamp(5.0, 20.0) as f32]
                    }
                    _ => {
                        let m = (near.iter().fold(e(x), |s, &j| s + e(own[j as usize][a])) / e(k))
                            as f32;
                        let q = near.iter().fold(e((x - m) * (x - m)), |s, &j| {
                            let y = own[j as usize][a] - m;
                            s + e(y * y)
                        });
                        [m, (q / e(k)).sqrt().clamp(5.0, 20.0) as f32]
                    }
                }
            };
            let ([f, df], [g, dg]) = (of(0), of(1));
            [f, df, g, dg, own[v][2]]
        })
        .collect();
    for _ in 0..5 {
        all = (0..n)
            .map(|v| {
                let [a, b_, c, d] = [0, 1, 2, 3].map(|a| mean(&|j| (all[j][a], all[j][4]), v, ks));
                [a, b_, c, d, weight(&|j| all[j][4], v, ks)]
            })
            .collect();
    }
    Ok(all
        .into_iter()
        .map(|[f, df, g, dg, _]| Own {
            fluid: f,
            transition: match kt {
                0 => (f * dg + g * df) / (df + dg),
                1 => ((e(f) * e(dg) + e(g) * e(df)) / (e(df) + e(dg))) as f32,
                _ => (g * df + f * dg) / (dg + df),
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
            let [f, t, g] = [own[v].fluid, own[v].transition, own[v].grey].map(|v| v as i32);
            let samples = Samples::of(b, source, x, n, planes.borrow()[v]);
            let force = pull(b, source, x, n, &samples, [f, t, g], bright) as f32;
            let q = bend(around.bend, around.far);
            let (t, s) = (around.tangent, around.normal);
            [0, 1, 2].map(|a| {
                (0.8 * f64::from(t[a]) + f64::from(q * s[a]) + f64::from(force * n[a])) as f32
            })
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
            displaced(
                around.tangent,
                around.normal,
                0.5,
                n,
                f64::from(way.borrow()[v]),
            )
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
    Ok(())
}

/// §5.5's share of the bend in single precision.
fn bend(c: f32, far: f32) -> f32 {
    const LOW: f32 = 1.0 / 3.33;
    const HIGH: f32 = 1.0 / 10.0;
    const E: f32 = (LOW + HIGH) / 2.0;
    const F: f32 = 6.0 / (LOW - HIGH);
    let r = far * far / (2.0 * (c.abs() + 0.00001));
    (1.0 + tanhf_glibc(F * (1.0 / r - E))) / 2.0
}
