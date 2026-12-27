// SPDX-License-Identifier: Apache-2.0
//! The values of the fluid and of the grey matter at the brain's surface (`specs/mri_watershed.md` §5.4), of the whole brain
//! and of each region that an atlas tells.

use larmorx_core::defects::{FS_1661, FS_1662, FS_1663};
use larmorx_fs_core::{Process, Stop};

use super::balloon::{Balloon, V3, bit, dot, length, three};
use super::basins::Watershed;
use super::error;
use super::guide::{Guide, region};
use super::options::{Hold, Options};

/// How often each value comes.
type Counts = [u64; 256];

const NAMES: [&str; region::COUNT] = [
    "  GLOBAL   ",
    " RIGHT_CER ",
    " LEFT_CER  ",
    "RIGHT_BRAIN",
    "LEFT_BRAIN ",
    "   OTHER   ",
];

/// A region's values.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tissue {
    /// The fluid's least, commonest and largest value, and where it falls to half.
    least: i32,
    pub fluid: i32,
    half: i32,
    pub max: i32,
    /// Between the fluid and the grey matter.
    pub transition: i32,
    grey_least: i32,
    pub grey: i32,
}

impl Tissue {
    pub fn given([max, transition, grey]: [i32; 3]) -> Tissue {
        Tissue {
            max,
            transition,
            grey,
            ..Tissue::default()
        }
    }
}

/// The planes across the normals: two unit vectors a vertex.
pub fn planes(b: &Balloon) -> Vec<[V3; 2]> {
    let mut directions = Vec::with_capacity(26);
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if [x, y, z] != [0, 0, 0] {
                    let v = [x, y, z].map(|v| v as f32);
                    let l = length(v);
                    directions.push(if super::balloon::mode() == 58 {
                        let q = 1.0 / f64::from((x * x + y * y + z * z) as f32).sqrt();
                        v.map(|v| (f64::from(v) * q) as f32)
                    } else {
                        v.map(|v| v / l)
                    });
                }
            }
        }
    }
    (0..b.vertices())
        .map(|v| {
            let n = three(&b.shape.normal[v]);
            let mut best = (f32::MAX, [0.0; 3]);
            for &d in &directions {
                let raw = d.map(|v| if v == 0.0 { 0.0 } else { v.signum() });
                let count = raw.iter().map(|v| v * v).sum::<f32>();
                let s = match super::balloon::mode() {
                    110 => dot(raw, n).abs() / count.sqrt(),
                    111 => {
                        ((0..3)
                            .map(|k| f64::from(raw[k]) * f64::from(n[k]))
                            .sum::<f64>()
                            .abs()
                            / f64::from(count).sqrt()) as f32
                    }
                    112 => {
                        let q = dot(raw, n);
                        q * q / count
                    }
                    113 => {
                        let q = 1.0 / count.sqrt();
                        dot(raw.map(|v| v * q), n).abs()
                    }
                    114 => {
                        let q = if count == 3.0 {
                            0.57735f32
                        } else if count == 2.0 {
                            0.70711
                        } else {
                            1.0
                        };
                        dot(raw.map(|v| v * q), n).abs()
                    }
                    115 => {
                        let q = if count == 3.0 {
                            0.577f32
                        } else if count == 2.0 {
                            0.707
                        } else {
                            1.0
                        };
                        dot(raw.map(|v| v * q), n).abs()
                    }
                    116 => (0..3)
                        .map(|k| f64::from(d[k]) * f64::from(n[k]))
                        .sum::<f64>()
                        .abs() as f32,
                    _ => dot(d, n).abs(),
                };
                if if super::balloon::mode() == 100 {
                    s <= best.0
                } else {
                    s < best.0
                } {
                    best = (s, d);
                }
            }
            let a = best.1;
            let c = [
                n[1] * a[2] - n[2] * a[1],
                n[2] * a[0] - n[0] * a[2],
                n[0] * a[1] - n[1] * a[0],
            ];
            let l = length(c);
            if super::balloon::mode() == 57 {
                let l = (0..3)
                    .map(|k| f64::from(c[k]) * f64::from(c[k]))
                    .sum::<f64>()
                    .sqrt();
                return [a, c.map(|v| (f64::from(v) / l) as f32)];
            }
            if super::balloon::mode() == 59 {
                return [a, c];
            }
            if super::balloon::mode() == 60 {
                return [a, c.map(|v| -v / l)];
            }
            [a, c.map(|v| v / l)]
        })
        .collect()
}

/// `x - h n + a n1 + b n2`.
#[inline(always)]
pub fn across(x: V3, n: V3, [u, w]: [V3; 2], h: f32, [a, b]: [f32; 2]) -> V3 {
    match super::balloon::mode() {
        51 => [0, 1, 2].map(|k| x[k] + ((-h * n[k] + a * u[k]) + b * w[k])),
        52 => [0, 1, 2].map(|k| (x[k] - h * n[k]) + (a * u[k] + b * w[k])),
        53 => [0, 1, 2].map(|k| {
            (f64::from(x[k]) - f64::from(h) * f64::from(n[k])
                + f64::from(a) * f64::from(u[k])
                + f64::from(b) * f64::from(w[k])) as f32
        }),
        54 => [0, 1, 2].map(|k| ((x[k] - h * n[k]) + b * w[k]) + a * u[k]),
        55 => [0, 1, 2].map(|k| ((x[k] + a * u[k]) + b * w[k]) - h * n[k]),
        _ => [0, 1, 2].map(|k| ((x[k] - h * n[k]) + a * u[k]) + b * w[k]),
    }
}

/// The nine places of a layer.
pub const NINE: [[f32; 2]; 9] = {
    let mut to = [[0.0; 2]; 9];
    let mut k = 0;
    while k < 9 {
        to[k] = [(k / 3) as f32 - 1.0, (k % 3) as f32 - 1.0];
        k += 1;
    }
    to
};

/// §5.4.1: each vertex's region; the whole brain without an atlas.
pub fn regions(p: &mut Process, b: &Balloon, guide: Option<&Guide>) -> Vec<u8> {
    let Some(guide) = guide else {
        return vec![region::WHOLE; b.vertices()];
    };
    let planes = planes(b);
    let reproduce = p.mode().reproduce();
    let mut lost = false;
    let out = (0..b.vertices())
        .map(|v| {
            let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
            for h in 0..=25 {
                for c in 0..4 {
                    for ab in NINE {
                        let at = across(x, n, planes[v], (h + c) as f32, ab);
                        let r = b.grid.voxel(at).map_or(region::NONE, |k| guide.region(k));
                        if (region::RIGHT_CEREBELLUM..=region::LEFT).contains(&r) {
                            return r;
                        }
                        if r == region::NONE {
                            lost = true;
                            if reproduce {
                                return region::NONE;
                            }
                        }
                    }
                }
            }
            region::OTHER
        })
        .collect();
    if lost {
        p.note(
            &FS_1661,
            if reproduce {
                "such a vertex without a region"
            } else {
                "looked for further inside"
            },
        );
    }
    out
}

/// A line through counts by least squares: where it is 0.
fn zero(counts: impl Iterator<Item = (i32, f64)>) -> Option<f32> {
    let (mut n, mut x, mut y, mut xx, mut xy) = (0f32, 0f32, 0f32, 0f32, 0f32);
    for (k, c) in counts {
        let (k, c) = (k as f32, c as f32);
        n += 1.0;
        x += k;
        y += c;
        xx += k * k;
        xy += k * c;
    }
    let a = (n * xy - y * x) / (n * xx - x * x);
    let b = -(a * x - y) / n;
    (a.abs() >= 1e-15 && a.is_finite()).then(|| -b / a)
}

/// A histogram as the mean of five of its counts (whole fifths).
fn smoothed(h: &Counts) -> Counts {
    let mut to = [0; 256];
    for k in 2..254 {
        to[k] = h[k - 2..=k + 2].iter().map(|v| v / 5).sum();
    }
    to
}

/// Where a run that starts at `from` ends, going by `step`: the first place whose count is below `least`.
fn end(h: &[f64; 256], from: i32, step: i32, least: f64, limit: i32) -> i32 {
    let mut k = from;
    while k != limit && (0..256).contains(&k) && h[k as usize] >= least {
        k += step;
    }
    k
}

fn doubles(h: &Counts) -> [f64; 256] {
    h.map(|v| v as f64)
}

/// §5.4: the regions' values from the surface's surroundings in the volume; the fluid's new value.
#[allow(clippy::too_many_arguments)]
pub fn measure(
    p: &mut Process,
    o: &Options,
    b: &Balloon,
    source: &[u8],
    found: &Watershed,
    basins: &Counts,
    regions: &[u8],
    split: bool,
) -> Result<([Tissue; region::COUNT], i32), Stop> {
    let planes = planes(b);
    let white = &found.white;
    let c3 = 3 * found.csf;
    let brightest = found.brightest;
    // §5.4.2
    let mut fluid = [[0u64; 256]; region::COUNT];
    let mut told = [0u64; region::COUNT];
    let mut add = |r: u8, v: u8| {
        let own = usize::from(r);
        let more = split && own > 0 && own < region::COUNT;
        for r in std::iter::once(0).chain(more.then_some(own)) {
            // (counted a second time after the message below)
            fluid[r][usize::from(v)] += 2;
            told[r] += 2;
        }
    };
    for v in 0..b.vertices() {
        let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
        let mut darkest = (brightest, 0f32);
        for h in -2..=1 {
            let h = h as f32;
            let value = b.grid.value(source, [0, 1, 2].map(|k| x[k] - h * n[k]));
            if value < darkest.0 {
                darkest = (value, h);
            }
        }
        if i32::from(darkest.0) < c3 {
            for ab in NINE {
                let at = across(x, n, planes[v], darkest.1, ab);
                add(regions[v], b.grid.value(source, at));
            }
        }
    }
    p.put_out(b"\n^^^^^^^^ couldn't find WM with original limits - expanding ^^^^^^\n");
    // §5.4.3
    let mut of = [Tissue::default(); region::COUNT];
    let count = if split { region::COUNT } else { 1 };
    for r in 0..count {
        let above: u64 = fluid[r].iter().sum();
        if above <= 10 {
            if r == 0 {
                return Err(error(p, "\n GLOBAL region of the brain empty !"));
            }
            of[r] = of[0];
        } else {
            of[r] = the_fluid(p, &mut fluid[r], c3)?;
        }
    }
    let csf = of[0].fluid;
    for r in 0..count {
        let Tissue {
            least, fluid, max, ..
        } = of[r];
        let line = format!(
            "\n {}   CSF_MIN={least}, CSF_intensity={fluid}, CSF_MAX={max} , nb = {}",
            NAMES[r], told[r]
        );
        p.put_out(line.as_bytes());
    }
    if std::env::var("LX_D").is_ok() {
        eprintln!("  H {:?}", of.map(|t| [t.least, t.fluid, t.half, t.max]));
    }
    // §5.4.4
    let wide = if bit(6) {
        [white.min, white.max]
    } else {
        [white.min - 10, white.max + 10]
    }
    .map(|v| v as f32);
    let lowest = if bit(2) { white.min - 10 } else { white.min };
    let below = lowest - white.variance / 2;
    let mut grey = [[0u64; 256]; region::COUNT];
    for v in 0..b.vertices() {
        let r = usize::from(regions[v]);
        let own = if r < region::COUNT { r } else { 0 };
        let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
        let mut deep = None;
        for h in 0..=25 {
            let mut values = [0f32; 36];
            for c in 0..4 {
                for (k, ab) in NINE.into_iter().enumerate() {
                    let at = across(x, n, planes[v], (h + c) as f32, ab);
                    values[c as usize * 9 + k] = f32::from(b.grid.value(source, at));
                }
            }
            let mean = values.iter().sum::<f32>() / 36.0;
            let spread = values.iter().fold(0f32, |s, v| s + (v - mean) * (v - mean)) / 36.0;
            let m = MODE.with(|m| *m);
            let (lo, hi) = (wide[0] - EDGE.with(|e| e.0), wide[1] + EDGE.with(|e| e.1));
            let ok = match m {
                10 => mean >= lo && mean <= hi && spread.sqrt() <= white.variance as f32,
                1 => {
                    mean >= wide[0]
                        && mean <= wide[1]
                        && spread.sqrt() <= white.variance as f32 + 1.0
                }
                2 => {
                    mean >= wide[0]
                        && mean <= wide[1]
                        && spread.sqrt() <= white.variance as f32 - 1.0
                }
                3 => {
                    mean >= wide[0] + 5.0
                        && mean <= wide[1] - 5.0
                        && spread.sqrt() <= white.variance as f32
                }
                4 => {
                    mean >= wide[0] - 5.0
                        && mean <= wide[1] + 5.0
                        && spread.sqrt() <= white.variance as f32
                }
                5 => {
                    mean.trunc() >= wide[0]
                        && mean.trunc() <= wide[1]
                        && spread.sqrt() <= white.variance as f32 + 0.999
                }
                6 => mean > wide[0] && mean < wide[1] && spread.sqrt() < white.variance as f32,
                7 => mean >= wide[0] && mean <= wide[1] && spread <= white.variance as f32,
                8 => {
                    mean >= wide[0]
                        && mean <= wide[1]
                        && spread.sqrt() <= white.variance as f32 + 2.0
                }
                9 => mean >= wide[0] && spread.sqrt() <= white.variance as f32,
                _ => mean >= wide[0] && mean <= wide[1] && spread.sqrt() <= white.variance as f32,
            };
            if !ok
                && std::env::var("LX_D").is_ok()
                && mean >= wide[0] - 3.0
                && mean < wide[0]
                && spread.sqrt() <= white.variance as f32
            {
                eprintln!(
                    "  V {v} region {r} h {h} mean {mean} std {} n {:?} n1 {:?} n2 {:?}",
                    spread.sqrt(),
                    n,
                    planes[v][0],
                    planes[v][1]
                );
            }
            if ok {
                deep = Some(h);
                break;
            }
        }
        if deep.is_none() && bit(13) {
            deep = Some(26);
        }
        if deep.is_none() && bit(14) {
            deep = Some(25);
        }
        let Some(deep) = deep else { continue };
        let on_normal = |h: i32| {
            i32::from(
                b.grid
                    .value(source, [0, 1, 2].map(|k| x[k] - h as f32 * n[k])),
            )
        };
        let mut inner = deep;
        while inner >= 0 && on_normal(inner) >= below {
            inner -= 1;
        }
        let mut outer = inner;
        let stop = of[own].half - SHIFT.with(|s| *s);
        while outer >= 0 && on_normal(outer) >= stop {
            outer -= 1;
        }
        for h in if bit(15) {
            (if outer >= 0 { outer - 1 } else { outer })..inner
        } else if bit(16) {
            (if outer < 0 { outer - 1 } else { outer })..inner
        } else if bit(17) {
            outer.max(0)..inner
        } else if bit(10) {
            outer..inner + 1
        } else if bit(11) {
            outer - 1..inner
        } else if bit(3) {
            outer + 1..inner + 1
        } else if bit(4) {
            outer + 1..inner
        } else {
            outer..inner
        } {
            for ab in NINE {
                let at = across(x, n, planes[v], h as f32, ab);
                let value = b.grid.value(source, at);
                if i32::from(value) > lowest / 4 && i32::from(value) < below {
                    grey[0][usize::from(value)] += 1;
                    if split && r < region::COUNT && r > 0 {
                        grey[r][usize::from(value)] += 1;
                    }
                }
            }
        }
    }
    // §5.4.5
    let mut basins = doubles(basins);
    let csf = if bit(5) { found.csf } else { csf };
    for r in 0..count {
        if grey[r].iter().sum::<u64>() > 10 {
            let csf = if bit(8) { of[r].fluid } else { csf };
            the_grey(
                p,
                &mut of[r],
                &grey[r],
                &fluid[r],
                &mut basins,
                csf,
                white.min,
            );
        } else if r > 0 {
            (of[r].grey, of[r].grey_least) = (of[0].grey, of[0].grey_least);
        }
    }
    bounds(p, o, &mut of[..count], lowest);
    Ok((of, csf))
}

/// §5.4.3: a region's fluid; its histogram smoothed and cut on the way.
fn the_fluid(p: &mut Process, counts: &mut Counts, c3: i32) -> Result<Tissue, Stop> {
    *counts = smoothed(counts);
    let h = doubles(counts);
    let limit = c3.min(256);
    let mut peak = 0i32;
    for k in 0..limit {
        if h[k as usize] > h[peak as usize] {
            peak = k;
        }
    }
    let whole = |v: f64, by: f64| (v / by).floor();
    let half = end(&h, peak, 1, whole(h[peak as usize], 2.0), limit) - 1;
    let mut max = end(&h, half, 1, whole(h[half as usize], 2.0), 256) - 1 + 2;
    if max > 255 {
        p.put_out(b"\n Problem with CSF_MAX\n");
        max -= 2;
    }
    match zero((peak..=max).map(|k| (k, h[k as usize]))) {
        Some(z) if (0.0..=255.0).contains(&z) => max = z as i32,
        Some(_) => p.put_out(b"\n (2) Problem with the least square interpolation for CSF_MAX"),
        None => p.put_out(b"\n Problem with the least square interpolation for CSF_MAX"),
    }
    let mut least = end(&h, peak, -1, whole(h[peak as usize], 10.0), -1).max(0);
    match zero((least..=peak).map(|k| (k, h[k as usize]))) {
        Some(z) => least = ((least as f32 + z.max(0.0)) / 2.0) as i32,
        None => p.put_out(b"\n Problem with the least square interpolation for CSF_MIN"),
    }
    let a = 1.0 / (max - c3) as f32;
    let b = c3 as f32 / (c3 - max) as f32;
    if bit(23) {
        return Ok(Tissue {
            least,
            fluid: peak,
            half,
            max,
            ..Tissue::default()
        });
    }
    for k in max.max(0)..=c3.min(255) {
        // (whole weights: 1 at most at the largest value itself, 0 after it)
        counts[k as usize] *= (a * k as f32 + b) as u64;
    }
    counts[(c3 + 1).clamp(0, 256) as usize..].fill(0);
    Ok(Tissue {
        least,
        fluid: peak,
        half,
        max,
        ..Tissue::default()
    })
}

/// §5.4.5: a region's grey matter.
fn the_grey(
    p: &mut Process,
    t: &mut Tissue,
    counts: &Counts,
    fluid: &Counts,
    basins: &mut [f64; 256],
    csf: i32,
    white: i32,
) {
    let near = |h: &[f64; 256]| {
        (csf - 2..=csf + 2)
            .filter(|k| (0..256).contains(k))
            .map(|k| h[k as usize])
            .sum::<f64>()
    };
    if csf < 2 {
        p.note(&FS_1662, "0 in both modes");
    }
    if std::env::var("LX_D").is_ok() {
        for k in 0..256 {
            eprintln!("  R {k} {} {} {}", counts[k], fluid[k], basins[k]);
        }
    }
    let fluid = doubles(fluid);
    let sum = near(&fluid);
    let mut without = |h: &mut [f64; 256]| {
        let own = near(h);
        if sum == 0.0 {
            p.note(&FS_1663, "the histogram as it is");
            return;
        }
        for k in 0..256 {
            h[k] = if (k as i32) < csf {
                0.0
            } else {
                (h[k] - own * fluid[k] / sum).max(0.0).floor()
            };
        }
    };
    let mut grey = doubles(&smoothed(counts));
    without(&mut grey);
    if bit(1) {
        *basins = doubles(&smoothed(&basins.map(|v| v as u64)));
    }
    if bit(9) {
        *basins = doubles(&smoothed(&basins.map(|v| v as u64)));
    }
    without(basins);
    let peak = (0..256).fold(0, |best, k| if basins[k] > basins[best] { k } else { best }) as i32;
    let half = if peak == 0 {
        0
    } else {
        end(basins, peak, -1, (basins[peak as usize] / 2.0).floor(), 0) + 1
    };
    t.grey = peak;
    match zero((half..=peak).map(|k| (k, basins[k as usize]))) {
        Some(z) => t.grey_least = z.max(0.0) as i32,
        None => {
            p.put_out(b"\n Problem with the least square interpolation in GM_MIN calculation.");
        }
    }
    if basins.iter().sum::<f64>() < 100_000.0 {
        basins.fill(1.0);
    }
    let both: [f64; 256] = std::array::from_fn(|k| basins[k] * grey[k]);
    let mut best = 0f64;
    for k in 0..white.clamp(0, 256) {
        if both[k as usize] > best {
            best = both[k as usize];
            t.grey = k;
        }
    }
    let g = t.grey;
    if std::env::var("LX_D").is_ok() {
        for k in 0..256 {
            eprintln!("  B {k} {} {} {} {}", basins[k], grey[k], both[k], fluid[k]);
        }
    }
    let low = end(&both, g, -1, (both[g as usize] / 4.0).floor(), -1);
    let low = (3 * low / 2 - g / 2).max(0);
    match zero((low..=g).map(|k| (k, both[k as usize]))) {
        Some(z) => t.grey_least = z.max(0.0) as i32,
        None => {
            p.put_out(b"\n (2) Problem with the least square interpolation in GM_MIN calculation.");
        }
    }
}

/// §5.4.6: the bounds that the fits use.
fn bounds(p: &mut Process, o: &Options, of: &mut [Tissue], white: i32) {
    p.put_out(b"\n   \n                     CSF_MAX  TRANSITION  GM_MIN  GM");
    for (t, name) in of.iter_mut().zip(NAMES) {
        let (f, mut max, mut half, mut m, mut g) = (t.fluid, t.max, t.half, t.grey_least, t.grey);
        let by = max + g - m - f;
        let mut mid = if by == 0 {
            p.put_out(b"\n Problem with MRI_var->TRANSITION_intensity\n");
            0
        } else {
            f + (g - f) * (max - f) / by
        };
        let line = |what: &str, v: [i32; 4]| {
            format!(
                "\n  {what} analyzing :    {},      {},        {},   {}",
                v[0], v[1], v[2], v[3]
            )
        };
        p.put_out(format!("\n  {name}  ").as_bytes());
        p.put_out(line("before", [max, mid, m, g]).as_bytes());
        max = max.min(mid);
        m = mid.max(m).max(white / 4);
        g = g.max(m);
        match o.hold {
            Hold::Usual => {
                mid = (2 * m + mid) / 3;
                half = (f / 2 + max.min(mid) / 2).min(half);
                if max == mid {
                    max = (half + mid) / 2;
                }
                g = (g + 3 * mid) / 4;
            }
            Hold::Less => {
                if m == mid {
                    mid = (3 * m + g) / 4;
                    g = (g + m) / 2;
                } else {
                    mid = m;
                    g = (g + 2 * m) / 3;
                }
                half = (f / 2 + max.min(mid) / 2).min(half);
                max = (half + mid) / 2;
            }
            Hold::More => {
                if m == mid {
                    mid = (f + 3 * mid) / 4;
                    g = m.min((g + 3 * mid) / 4);
                } else {
                    mid = (m + mid) / 2;
                    g = (g + 3 * mid) / 4;
                }
                half = ((f + max.min(mid)) / 2).min(half);
                if max >= mid {
                    max = (half + mid) / 2;
                }
            }
        }
        p.put_out(line("after ", [max, mid, m, g]).as_bytes());
        if let Some([a, b, c]) = o.manual {
            p.put_out(b"\n      Modification of the parameters manually");
            (max, mid, g) = (a, b, c);
            let text = format!("\n    after  analyzing :    {max},      {mid},        {g},   {m}");
            p.put_out(text.as_bytes());
        }
        (t.max, t.half, t.transition, t.grey_least, t.grey) = (max, half, mid, m, g);
    }
}

thread_local! { static SHIFT: i32 = std::env::var("LX_S").ok().and_then(|v| v.parse().ok()).unwrap_or(0); }

thread_local! { static MODE: i32 = std::env::var("LX_M").ok().and_then(|v| v.parse().ok()).unwrap_or(0); }

thread_local! { static EDGE: (f32, f32) = { let g = |n: &str| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(0.0); (g("LX_A"), g("LX_B")) }; }
