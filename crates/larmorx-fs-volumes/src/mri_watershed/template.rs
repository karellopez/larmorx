// SPDX-License-Identifier: Apache-2.0
//! Whether the surface has a brain's shape (`specs/mri_watershed.md` §5.6): its folding and its distance from the middle
//! beside a template's.

use larmorx_core::defects::FS_1664;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Shape;
use larmorx_fs_surf::fundamental::normalize;
use larmorx_fs_surf::map::{self, Map};

use super::balloon::{Balloon, Grid, length, three};
use super::options::Options;
use crate::text::doubles;

/// Where a deviation is as good as none, and what stands for one.
const NONE: f32 = 1.2e-7;
const NO_DEVIATION: f32 = 4.0;
/// A value further than this from the template's is left out.
const ODD: f32 = 5.3;
/// A vertex is wrong from here on.
const WRONG: f64 = 25.0;

/// A surface's two numbers a vertex, and the template's means and variances there.
pub struct Fields {
    pub own: [Vec<f32>; 2],
    pub mean: [Vec<f32>; 2],
    pub variance: [Vec<f32>; 2],
}

/// The vertices' middle.
pub fn middle(s: &Shape) -> [f64; 3] {
    let mut sum = [0f64; 3];
    for at in &s.at {
        (0..3).for_each(|a| sum[a] += f64::from(at[a]));
    }
    sum.map(|v| v / s.at.len() as f64)
}

/// Each vertex halfway to its neighbours' mean, all at once, so many times; the normals are those before the last of them.
pub fn smoothed(p: &mut Process, b: &mut Balloon, times: usize) {
    for _ in 0..times {
        b.normals(p);
        let at: Vec<_> = (0..b.vertices())
            .map(|v| {
                let near = b.shape.rings.within(v, 1);
                let mut sum = [0f32; 3];
                for &j in near {
                    let y = b.shape.at[j as usize];
                    (0..3).for_each(|a| sum[a] += y[a]);
                }
                let k = near.len() as f32;
                let x = b.shape.at[v];
                {
                    let n = b.shape.normal[v];
                    let r: [f32; 3] = [0, 1, 2].map(|a| match super::balloon::mode() {
                        80 => ((f64::from(x[a]) + f64::from(sum[a]) / f64::from(k)) / 2.0) as f32,
                        103 => {
                            (x[a] + {
                                let i = 1.0 / k;
                                sum[a] * i
                            }) * 0.5
                        }
                        104 => 0.5 * x[a] + 0.5 * (sum[a] / k),
                        105 => {
                            let mut s = 0f64;
                            for &j in near {
                                s += f64::from(b.shape.at[j as usize][a]);
                            }
                            let m = (s / f64::from(k)) as f32;
                            (x[a] + m) / 2.0
                        }
                        106 => {
                            let mut s = 0f64;
                            for &j in near {
                                s += f64::from(b.shape.at[j as usize][a]) / f64::from(k);
                            }
                            ((f64::from(x[a]) + s) / 2.0) as f32
                        }
                        107 => {
                            let mut s = 0f32;
                            for &j in near {
                                s += b.shape.at[j as usize][a] / k;
                            }
                            (x[a] + s) / 2.0
                        }
                        108 => {
                            let mut s = 0f32;
                            for &j in near {
                                s += b.shape.at[j as usize][a] - x[a];
                            }
                            x[a] + s / (2.0 * k)
                        }
                        109 => {
                            let mut s = 0f32;
                            for &j in near {
                                s += b.shape.at[j as usize][a] - x[a];
                            }
                            s /= k;
                            (0.5 * s) + x[a]
                        }
                        81 => {
                            let s: f64 = near
                                .iter()
                                .map(|&j| f64::from(b.shape.at[j as usize][a]))
                                .sum();
                            ((f64::from(x[a]) + s / f64::from(k)) / 2.0) as f32
                        }
                        82 => {
                            let mut s = 0f32;
                            for &j in near {
                                s += b.shape.at[j as usize][a] - x[a];
                            }
                            x[a] + 0.5 * (s / k)
                        }
                        83 => {
                            let mut s = 0f32;
                            for &j in near {
                                s += b.shape.at[j as usize][a] - x[a];
                            }
                            (f64::from(x[a]) + 0.5 * f64::from(s / k)) as f32
                        }
                        84 | 85 | 86 | 87 => {
                            let mut s = [0f32; 3];
                            for &j in near {
                                let y = b.shape.at[j as usize];
                                (0..3).for_each(|a| s[a] += y[a] - x[a]);
                            }
                            let s = s.map(|v| v / k);
                            let c = (s[0] * n[0] + s[1] * n[1]) + s[2] * n[2];
                            let nn = c * n[a];
                            let t = s[a] - nn;
                            match super::balloon::mode() {
                                84 => x[a] + (0.5 * t + 0.5 * nn),
                                85 => {
                                    (f64::from(x[a]) + 0.5 * f64::from(t) + 0.5 * f64::from(nn))
                                        as f32
                                }
                                86 => x[a] + 0.5 * t + 0.5 * nn,
                                _ => x[a] + ((0.5 * f64::from(t) + 0.5 * f64::from(nn)) as f32),
                            }
                        }
                        _ => (x[a] + sum[a] / k) / 2.0,
                    });
                    [r[0], r[1], r[2], x[3]]
                }
            })
            .collect();
        b.shape.at = at;
    }
}

/// How far a field lies from the template's: the mean of the squares, their variance.
fn error(own: &[f32], mean: &[f32], variance: &[f32]) -> [f64; 2] {
    let (mut n, mut sum, mut squares) = (0u32, 0f64, 0f64);
    for ((v, m), s) in own.iter().zip(mean).zip(variance) {
        let deviation = if s.sqrt() < NONE {
            NO_DEVIATION
        } else {
            s.sqrt()
        };
        let z = (v - m) / deviation;
        if !z.is_finite() || z > ODD {
            continue;
        }
        let z = f64::from(z * z);
        n += 1;
        sum += z;
        squares += z * z;
    }
    if n == 0 {
        return [1000.0, 1000.0];
    }
    let mean = sum / f64::from(n);
    [mean, squares / f64::from(n) - mean * mean]
}

/// §5.6 without the template's pull: the surface smoothed; its fields and the template's.
pub fn check(p: &mut Process, o: &Options, b: &mut Balloon, grid: &Grid) -> Result<Fields, Stop> {
    p.put_out(b"\n\n*********************VALIDATION*********************\n");
    let mut sphere = Balloon::read(p, "ic5.tri", grid.clone())?;
    let to = middle(&sphere.shape);
    let n = sphere.vertices() as f64;
    let mut far = 0f64;
    for at in &mut sphere.shape.at {
        for a in 0..3 {
            at[a] = (f64::from(at[a]) - to[a]) as f32;
            far += f64::from(at[a]) * f64::from(at[a]);
        }
    }
    let scale = 100.0 / (far / n).sqrt();
    for at in &mut sphere.shape.at {
        (0..3).for_each(|a| at[a] = (f64::from(at[a]) * scale) as f32);
    }
    smoothed(p, b, 10);
    let mut copy = b.shape.clone();
    copy.set_hops(p, 2)?;
    copy.measure(p)?;
    let bends = copy.curvatures(p)?.map(|c| c.mean).unwrap_or_default();
    copy.reset_hops(p, 1)?;
    let mut fields = [bends, Vec::new()];
    let to = middle(&copy);
    fields[1] = copy
        .at
        .iter()
        .map(|at| {
            let d = [0, 1, 2].map(|a| f64::from(at[a]) - to[a]);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() as f32
        })
        .collect();
    for field in &mut fields {
        copy.average_numbers(field, 20);
        normalize(p, &copy, field);
    }
    let home = p.env.get("FREESURFER_HOME").unwrap_or_default().to_vec();
    let file = [&home[..], b"/average/rigidly_aligned_brain_template.tif"].concat();
    let map = Map::read(p, &file)?.filter(|m| m.frames.len() >= 5);
    let Some(map) = map else {
        return Err(Stop::Exit(1));
    };
    let mut at = |p: &mut Process, f: usize| map::sample(p, &mut sphere.shape, &map, f);
    let mean = [at(p, 0), at(p, 3)];
    let variance = [at(p, 1), at(p, 4)];
    let errors = [0, 1].map(|k| error(&fields[k], &mean[k], &variance[k]));
    let both = [0, 1].map(|k| (errors[0][k] + errors[1][k]) / 2.0);
    if !o.shape {
        p.put_out(b"\nNo Rigid alignment: -atlas Mode Off (basic atlas / no registration)");
    }
    let both = [both[0], both[1].sqrt()];
    p.put_out(&doubles(
        "\n      before rotation: sse = %2.2f, sigma = %2.2f",
        &both,
    ));
    p.put_out(&doubles(
        "\n      after  rotation: sse = %2.2f, sigma = %2.2f",
        &both,
    ));
    p.put_out(b"\nLocalization of inacurate regions: Erosion-Dilation steps");
    let n = b.vertices();
    let (mut wrong, mut sum, mut squares) = (0u32, 0f64, 0f64);
    for v in 0..n {
        let part = |k: usize| {
            let d = fields[k][v] - mean[k][v];
            f64::from(d * d / variance[k][v])
        };
        let s = (part(0) + part(1)) / 2.0;
        sum += s;
        squares += s * s;
        wrong += u32::from(s >= WRONG);
    }
    let of = sum / n as f64;
    let deviation = (squares / n as f64 - of * of).sqrt();
    p.note(&FS_1664, "every wrong vertex cleared");
    let share = 100.0 * f64::from(wrong) / n as f64;
    p.put_out(&doubles(
        "\n      the sse mean is %5.2f, its var is %5.2f   ",
        &[of, deviation],
    ));
    p.put_out(&doubles(
        "\n      before Erosion-Dilatation %5.2f%% of inacurate vertices",
        &[share],
    ));
    p.put_out(b"\n      after  Erosion-Dilatation  0.00% of inacurate vertices");
    p.put_out(b"\n      Validation of the shape of the surface done.");
    p.put_out(b"\nScaling of atlas fields onto current surface fields");
    let _ = (length, three);
    Ok(Fields {
        own: fields,
        mean,
        variance,
    })
}
