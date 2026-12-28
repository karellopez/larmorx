// SPDX-License-Identifier: Apache-2.0
//! The last fit (`specs/mri_watershed.md` §5.7, §5.8): each vertex with values of its own for the fluid and the grey matter
//! beside it.

use larmorx_core::math::tanhf_glibc;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::filled;

use super::balloon::{Around, Balloon, Until, V3, pulled, three};
use super::fitted::Samples;
use super::template::{CURVATURE, DISTANCE, Template, bends, distances, even_distances};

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

/// What the last fit looks at.
pub struct Scene<'a> {
    pub volume: &'a Mri,
    pub image: &'a Image<'a>,
    /// The white matter's value, and what no tissue is brighter than.
    pub white: i32,
    pub bright: i32,
    /// `-atlas`: the template that pulls the surface.
    pub shape: Option<Template>,
}

/// The whole brain's values, which the surface's own change.
#[derive(Clone, Copy)]
pub struct Whole {
    pub fluid: i32,
    pub grey: i32,
    /// The fluid's largest value.
    pub max: i32,
}

/// A vertex's step from the fluid to the grey matter: the two values, how far out it lies.
type Step = Option<(f32, f32, f32)>;

/// The steepest rise inwards along each vertex's normal.
fn steps(p: &mut Process, b: &Balloon, s: &Scene, whole: &Whole) -> Result<Vec<Step>, Stop> {
    let most = f64::from((2 * whole.fluid).min(whole.max));
    let least = f64::from(whole.fluid);
    let place = |v: usize, e: f32| {
        let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
        b.grid.at([0, 1, 2].map(|k| x[k] + e * n[k])).map(f64::from)
    };
    // where the values rise, a bit for each distance: the image alone says so
    let rising: Vec<u64> = filled(b.threads, b.vertices(), |v| {
        // (a millimetre is two of the distances)
        let at: [f64; 44] = std::array::from_fn(|k| {
            let e = 11.0 - 0.5 * k as f32;
            s.image.at(place(v, e)).unwrap_or(0.0)
        });
        let rises = |k: &usize| {
            let [f, own, g] = [at[*k], at[k + 2], at[k + 4]];
            f < own && own < g && f < most && g > least
        };
        (0..40).filter(rises).fold(0, |bits, k| bits | 1 << k)
    });
    let mut found = vec![None; b.vertices()];
    for (v, (found, mut bits)) in found.iter_mut().zip(rising).enumerate() {
        let mut best = 0.0;
        while bits != 0 {
            let e = 10.0 - 0.5 * bits.trailing_zeros() as f32;
            bits &= bits - 1;
            let (here, inner) = (place(v, e), place(v, e - 1.0));
            let d = [0, 1, 2].map(|k| inner[k] - here[k]);
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let [[x, y, z], [dx, dy, dz]] = [here, d.map(|v| v / l)];
            let mut slope = 0.0;
            p.mri_sample_volume_derivative_scale(s.volume, x, y, z, dx, dy, dz, &mut slope, 1.0)?;
            if slope > best {
                best = slope;
                let value = |e: f32| s.image.at(place(v, e)).unwrap_or(0.0) as f32;
                *found = Some((value(e + 1.0), value(e - 1.0), e));
            }
        }
        if best <= STEEP {
            *found = None;
        }
    }
    Ok(found)
}

/// A step less steep than this is none.
const STEEP: f64 = 5.0;

/// §5.7: every vertex's own values; the fluid's and the grey matter's of the whole brain change with them.
fn values(p: &mut Process, b: &Balloon, s: &Scene, whole: &mut Whole) -> Result<Vec<Own>, Stop> {
    let n = b.vertices();
    let found = steps(p, b, s, whole)?;
    let count = found.iter().flatten().count();
    let mean = |of: fn(&(f32, f32, f32)) -> f32| {
        let sum: f64 = found.iter().flatten().map(|t| wide(of(t))).sum();
        sum / count as f64
    };
    let [fluid, grey] = [mean(|t| t.0), mean(|t| t.1)];
    if 4 * (n - count) < 3 * n {
        whole.fluid = ((f64::from(whole.fluid) + fluid) / 2.0) as i32;
        whole.grey = ((f64::from(whole.grey) + grey) / 2.0) as i32;
    }
    let usual = [whole.fluid as f32, whole.grey as f32, 0.2];
    // where the template lies further out, the grey matter is looked for there
    let further = s.shape.as_ref().map(|t| {
        let own = even_distances(b);
        let [to, variance] = [&t.mean[DISTANCE], &t.variance[DISTANCE]];
        let off = move |v: usize| (to[v] - own[v]) / variance[v].sqrt();
        off
    });
    let otherwise = |v: usize| {
        let Some(off) = &further else { return usual };
        let off = off(v);
        let at = b.grid.at(three(&b.shape.at[v])).map(f64::from);
        let value = s.image.at(at).unwrap_or(0.0);
        if off > 0.0 && value > fluid && value < f64::from(s.white) {
            let weight = if off * off < 1.0 { 0.5 } else { 0.25 };
            return [usual[0], ((wide(usual[1]) + value) / 2.0) as f32, weight];
        }
        usual
    };
    // the values and their weight
    let mut own: Vec<[f32; 3]> = (0..n)
        .map(|v| {
            let Some((f, g, e)) = found[v] else {
                return otherwise(v);
            };
            let near = b.shape.rings.within(v, 1);
            let near = near.iter().filter_map(|&j| found[j as usize]);
            let (sum, k) = near.fold((0f32, 0u32), |(sum, k), t| (sum + t.2, k + 1));
            match k {
                0 => [f, g, 0.5],
                _ if ((sum / k as f32 - e).abs() < 3.0) => [f, g, 1.0],
                _ => otherwise(v),
            }
        })
        .collect();
    for _ in 0..2 {
        own = weighed(b, &own, |_| true);
    }
    // the fluid's and the grey matter's mean and deviation around each vertex, the weight
    let mut all: Vec<[f32; 5]> = (0..n)
        .map(|v| {
            let near = b.shape.rings.within(v, 1);
            let k = (near.len() + 1) as f32;
            let of = |a: usize| {
                let x = own[v][a];
                let (mut sum, mut squares) = (x, (wide(x) * wide(x)) as f32);
                for &j in near {
                    let q = own[j as usize][a];
                    sum += q;
                    squares = (wide(squares) + wide(q) * wide(q)) as f32;
                }
                let mean = sum / k;
                let deviation = (squares / k - mean * mean).max(0.0).sqrt();
                [mean, deviation.clamp(5.0, 20.0)]
            };
            let ([f, df], [g, dg]) = (of(0), of(1));
            [f, df, g, dg, own[v][2]]
        })
        .collect();
    for _ in 0..5 {
        all = weighed(b, &all, |a| a % 2 == 0);
    }
    Ok(all
        .into_iter()
        .map(|[f, df, g, dg, _]| Own {
            fluid: f,
            transition: ((wide(f) * wide(dg) + wide(g) * wide(df)) / wide(df + dg)) as f32,
            grey: g,
        })
        .collect())
}

fn wide(v: f32) -> f64 {
    f64::from(v)
}

/// Each of a vertex's numbers averaged with its neighbours' by their weights, the last of them; the weight's mean. A last bit
/// moves a value across a whole number about once a head, and the surface with it: the own product is one of doubles, a
/// neighbour's one of floats; `doubled` tells the numbers whose sums are doubles too.
fn weighed<const N: usize>(
    b: &Balloon,
    own: &[[f32; N]],
    doubled: impl Fn(usize) -> bool,
) -> Vec<[f32; N]> {
    (0..own.len())
        .map(|v| {
            let near = b.shape.rings.within(v, 1);
            let weights = near.iter().fold(wide(own[v][N - 1]), |sum, &j| {
                sum + wide(own[j as usize][N - 1])
            });
            std::array::from_fn(|a| {
                if a == N - 1 {
                    return (weights / (near.len() + 1) as f64) as f32;
                }
                let first = wide(own[v][a]) * wide(own[v][N - 1]);
                let parts = near
                    .iter()
                    .map(|&j| own[j as usize][a] * own[j as usize][N - 1]);
                let sum = if doubled(a) {
                    parts.fold(first, |sum, part| sum + wide(part))
                } else {
                    wide(parts.fold(first as f32, |sum, part| sum + part))
                };
                (sum / weights) as f32
            })
        })
        .collect()
}

/// What the last fit's passes read.
struct Now {
    own: Vec<Own>,
    /// `-atlas`: the template's pull of the distance and of the curvature.
    pulls: Option<[Vec<f32>; 2]>,
    shape: Option<Template>,
}

/// How often the template is scaled to the surface and the vertices' own values are looked for again.
const AGAIN: i32 = 10;

/// §5.8: the last passes; their count.
pub fn last(
    p: &mut Process,
    b: &mut Balloon,
    source: &[u8],
    s: &mut Scene,
    whole: &mut Whole,
) -> Result<i32, Stop> {
    let until = Until {
        measure: 1.0,
        least: 10,
        most: 100,
        more: 0,
    };
    b.normals(p);
    let mut now = Now {
        own: values(p, b, s, whole)?,
        pulls: None,
        shape: s.shape.take(),
    };
    p.put_out(b"\nFine Segmentation...");
    let bright = s.bright as f32;
    let before = |now: &mut Now, b: &Balloon, p: &mut Process| {
        let Some(t) = &now.shape else { return Ok(()) };
        now.pulls = Some(pulls(p, b, t)?);
        Ok(())
    };
    let pull = |now: &Now, b: &Balloon, v: usize, around: &Around| {
        let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
        let own = &now.own[v];
        let values = [own.fluid, own.transition, own.grey].map(|v| v as i32);
        let samples = Samples::of(b, source, x, n);
        let force = pull(b, source, x, n, &samples, values, bright) as f32;
        let q = bend(around.bend, around.far);
        let (t, s) = (around.tangent, around.normal);
        [0, 1, 2].map(|a| {
            let mut d = 0.8 * wide(t[a]) + wide(q * s[a]) + wide(force * n[a]);
            for pull in now.pulls.iter().flatten() {
                d += wide(n[a] * pull[v]);
            }
            d as f32
        })
    };
    let after = |now: &mut Now, b: &Balloon, p: &mut Process, i: i32| {
        if now.shape.is_none() || i == 0 || i % AGAIN != 0 {
            return Ok(());
        }
        if let Some(t) = &mut now.shape {
            t.scale(DISTANCE, &even_distances(b));
            t.scale(CURVATURE, &bends(p, b)?);
        }
        s.shape = now.shape.take();
        now.own = values(p, b, s, whole)?;
        now.shape = s.shape.take();
        Ok(())
    };
    b.fit(p, &until, &mut now, before, pull, after)
}

/// How the template pulls each vertex along its normal: by the distance, evened out, and by the curvature.
fn pulls(p: &mut Process, b: &Balloon, t: &Template) -> Result<[Vec<f32>; 2], Stop> {
    /// The template's weight, and its shares.
    const WEIGHT: f64 = 0.25;
    const BY_DISTANCE: f64 = 0.25;
    const BY_CURVATURE: f64 = -0.0002;
    let (bends, far) = (bends(p, b)?, distances(b));
    let mut distance: Vec<f32> = (0..b.vertices())
        .map(|v| {
            let off = wide(t.mean[DISTANCE][v]) - far[v];
            (BY_DISTANCE * WEIGHT * off / wide(t.variance[DISTANCE][v])) as f32
        })
        .collect();
    b.averaged(&mut distance, 2);
    let curvature = (0..b.vertices())
        .map(|v| {
            let off = wide(t.mean[CURVATURE][v] - bends[v]);
            (BY_CURVATURE * WEIGHT * off / wide(t.variance[CURVATURE][v])) as f32
        })
        .collect();
    Ok([distance, curvature])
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
    if v == 0.0 {
        return -0.25;
    }
    if v <= f as f32 {
        return -0.1;
    }
    if v < t as f32 {
        return 0.0;
    }
    if v > bright {
        return -0.1;
    }
    let mut before = v;
    for h in 1..=9 {
        let at = [0, 1, 2].map(|a| x[a] - h as f32 * n[a]);
        let now = f32::from(b.grid.value(source, at));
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
    let before = |way: &mut Vec<f32>, b: &Balloon, _: &mut Process| {
        *way = filled(b.threads, b.vertices(), |v| {
            let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
            let mut best = (1000.0, 0.0);
            for k in 0..5 {
                let e = -1.0 + 0.5 * k as f32;
                let at = b.grid.at([0, 1, 2].map(|k| x[k] + e * n[k])).map(f64::from);
                // (beyond the last voxel's middle a sample is 0, outside the volume there is none)
                if (0..3).any(|k| at[k] < 0.0 || at[k] >= image.size[k] as f64) {
                    continue;
                }
                let value = image.at(at).unwrap_or(0.0);
                if value < best.0 {
                    best = (value, e);
                }
            }
            best.1
        });
        b.averaged(way, 2);
        way.iter_mut().for_each(|v| *v = v.clamp(-0.5, 0.5));
        Ok(())
    };
    let pull = |way: &Vec<f32>, b: &Balloon, v: usize, around: &Around| {
        let n = three(&b.shape.normal[v]);
        pulled(around.tangent, around.normal, n, way[v])
    };
    b.fit(
        p,
        &until,
        &mut Vec::new(),
        before,
        pull,
        |_, _, _, _| Ok(()),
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
