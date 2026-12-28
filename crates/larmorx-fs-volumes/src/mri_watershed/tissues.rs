// SPDX-License-Identifier: Apache-2.0
//! The values of the fluid and of the grey matter at the brain's surface (`specs/mri_watershed.md` §5.4), of the whole brain
//! and of each region that an atlas tells.

use larmorx_core::defects::{FS_1661, FS_1662, FS_1663};
use larmorx_fs_core::{Process, Stop};

use super::balloon::{Balloon, V3, dot, length, three};
use super::basins::Watershed;
use super::error;
use super::guide::{Guide, region};
use super::options::{Hold, Options};

/// A number that is none as FreeSurfer's program has it for a whole number of 64 bits.
const NO_NUMBER: f64 = 9_223_372_036_854_775_808.0;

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
    /// What a vertex without a region is fitted with: the numbers beside the regions' (FS-1661).
    pub fn beside(of: &[Tissue]) -> Tissue {
        let other = of[usize::from(region::OTHER)];
        Tissue::given([other.half, other.grey, other.grey_least])
    }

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
                    directions.push(v.map(|v| v / l));
                }
            }
        }
    }
    (0..b.vertices())
        .map(|v| {
            let n = three(&b.shape.normal[v]);
            let mut best = (f32::MAX, [0.0; 3]);
            for &d in &directions {
                let s = dot(d, n).abs();
                if s < best.0 {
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
            [a, c.map(|v| v / l)]
        })
        .collect()
}

/// The same, each sum in double precision and rounded once.
#[inline(always)]
pub fn across_wide(x: V3, n: V3, [u, w]: [V3; 2], h: f32, [a, b]: [f32; 2]) -> V3 {
    let d = |v: f32| f64::from(v);
    [0, 1, 2].map(|k| (d(x[k]) - d(h) * d(n[k]) + d(a) * d(u[k]) + d(b) * d(w[k])) as f32)
}

/// `x - h n + a n1 + b n2`.
#[inline(always)]
pub fn across(x: V3, n: V3, [u, w]: [V3; 2], h: f32, [a, b]: [f32; 2]) -> V3 {
    [0, 1, 2].map(|k| ((x[k] - h * n[k]) + a * u[k]) + b * w[k])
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
                        let Some(place) = b.grid.voxel(at) else {
                            continue;
                        };
                        let r = guide.region(place);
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
        .collect::<Vec<u8>>();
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
            let at = b.grid.voxel([0, 1, 2].map(|k| x[k] - h * n[k]));
            if let Some(value) = at.map(|at| source[b.grid.place(at)])
                && value < darkest.0
            {
                darkest = (value, h);
            }
        }
        if i32::from(darkest.0) < c3 {
            let [one, mut other] = planes[v];
            for ab in NINE {
                let at = b.grid.voxel(across(x, n, [one, other], darkest.1, ab));
                if let Some(at) = at {
                    add(regions[v], source[b.grid.place(at)]);
                    if regions[v] == region::NONE {
                        // (FS-1661: the count of a vertex without a region is the bits of this number)
                        other[2] = f32::from_bits(other[2].to_bits().wrapping_add(1));
                    }
                }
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
    // §5.4.4
    let wide = [white.min - 10, white.max + 10].map(|v| v as f32);
    let lowest = white.min - 10;
    let below = lowest - white.variance / 2;
    let mut grey = [[0u64; 256]; region::COUNT];
    for v in 0..b.vertices() {
        let r = usize::from(regions[v]);
        // (FS-1661: a vertex without a region reads and counts in what stands beside the regions' numbers)
        let lost = regions[v] == region::NONE;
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
            let mean = values.iter().map(|&v| f64::from(v)).sum::<f64>() / 36.0;
            let spread = (values
                .iter()
                .fold(0f64, |s, &v| s + (f64::from(v) - mean).powi(2))
                / 36.0)
                .sqrt();
            let ok = mean >= f64::from(wide[0])
                && mean <= f64::from(wide[1])
                && spread <= f64::from(white.variance);
            if ok {
                deep = Some(h);
                break;
            }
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
        let stop = if lost {
            of[usize::from(region::OTHER)].fluid
        } else {
            of[r].half
        };
        while outer >= 0 && on_normal(outer) >= stop {
            outer -= 1;
        }
        for h in outer..inner {
            for ab in NINE {
                let at = across(x, n, planes[v], h as f32, ab);
                let value = b.grid.value(source, at);
                if i32::from(value) > lowest / 4 && i32::from(value) < below {
                    grey[0][usize::from(value)] += 1;
                    if lost {
                        fluid[usize::from(region::OTHER)][usize::from(value)] += 1;
                    }
                    if split && r < region::COUNT && r > 0 {
                        grey[r][usize::from(value)] += 1;
                    }
                }
            }
        }
    }
    // §5.4.5
    let mut basins = doubles(&found.flooded);
    for r in 0..count {
        if grey[r].iter().sum::<u64>() > 10 {
            // (each region takes its fluid from what the one before it left)
            let least = white.min - 10;
            let (of, grey, fluid) = (&mut of[r], &grey[r], &fluid[r]);
            the_grey(p, of, grey, fluid, &mut basins, csf, least);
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
    let mut max = end(&h, half, 1, whole(h[half as usize], 2.0), limit) - 1 + 2;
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
    for k in max.max(0)..=c3.min(255) {
        // (whole weights: 1 at most at the largest value itself, 0 after it)
        counts[k as usize] *= (a * k as f32 + b) as u64;
    }
    counts[(c3 + 1).max(max).clamp(0, 256) as usize..].fill(0);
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
            .fold(0f32, |s, k| s + h[k as usize] as f32)
    };
    if csf < 2 {
        p.note(&FS_1662, "0 in both modes");
    }
    let fluid = doubles(fluid);
    let sum = near(&fluid);
    let reproduce = p.mode().reproduce();
    let mut without = |h: &mut [f64; 256]| {
        let own = near(h);
        if sum == 0.0 {
            let what = if reproduce {
                "FreeSurfer's numbers"
            } else {
                "the histogram as it is"
            };
            p.note(&FS_1663, what);
            if !reproduce {
                return;
            }
        }
        for k in 0..256 {
            let left = h[k] as f32 - own * fluid[k] as f32 / sum;
            h[k] = if (k as i32) < csf {
                0.0
            } else if left.is_nan() {
                NO_NUMBER
            } else {
                f64::from(left.max(0.0)).floor()
            };
        }
    };
    let mut grey = doubles(&smoothed(counts));
    without(&mut grey);
    *basins = doubles(&smoothed(&basins.map(|v| v as u64)));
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
    // (whole numbers of 64 bits, which FS-1663's counts pass)
    if basins.iter().fold(0u64, |s, &v| s.wrapping_add(v as u64)) < 100_000 {
        basins.fill(1.0);
    }
    let both: [f64; 256] =
        std::array::from_fn(|k| (basins[k] as u64).wrapping_mul(grey[k] as u64) as f64);
    let mut best = 0f32;
    for k in 0..white.clamp(0, 256) {
        if both[k as usize] > f64::from(best) {
            best = both[k as usize] as f32;
            t.grey = k;
        }
    }
    let g = t.grey;
    // (a quarter of the float that the search left)
    let low = end(&both, g, -1, f64::from(best / 4.0), -1);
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
