// SPDX-License-Identifier: Apache-2.0
//! The intensity each vertex shall stand at (`specs/freesurfer-mris-place-surface.md` §8.3): along the vertex's normal the image is
//! followed to where it falls steepest between the two tissues; the intensity there is the vertex's target.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::Process;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

use super::grid::{Grid, Voxel, Way, Weights};
use super::options::Kind;
use super::stats::Limits;
use super::still::{Segmentation, tissue};
use super::text;

/// A vertex's target, and how it was found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Target {
    /// The intensity; below 0: none.
    pub value: f32,
    /// Where it lies along the normal, mm.
    pub distance: f32,
    /// The smoothing at which the search began, voxels; 0: never searched.
    pub sigma: f32,
    /// Whether the last search found a slope steeper than its neighbours.
    pub peak: bool,
    /// Where the target of the last search lies, mm.
    pub at: [f32; 3],
}

impl Target {
    pub const NONE: Target = Target {
        value: -1.0,
        distance: 0.0,
        sigma: 0.0,
        peak: false,
        at: [0.0; 3],
    };
}

/// What one search found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Found {
    /// The vertex was not looked at.
    #[default]
    Nothing,
    Peak,
    Slope,
    /// The darkest place on the way.
    Smallest,
    /// No place at all: an earlier target stays (`true`), or there is none.
    Missing(bool),
}

#[derive(Clone, Copy, Debug, Default)]
struct Search {
    found: Found,
    /// A slope was given up: only cortex-like intensities follow it.
    ignored: bool,
    widened: bool,
}

/// What the search needs beside the shape.
pub(crate) struct Image<'a, T> {
    /// The volume, and the same with 0 where it holds 255 (what the slopes are taken of).
    pub volume: &'a Grid<T>,
    pub slopes: &'a Grid<T>,
    pub way: &'a Way,
    pub segmentation: Option<&'a Segmentation>,
    /// The voxels' size along the first axis, mm.
    pub voxel: f32,
}

/// The rules of one search.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rules {
    pub kind: Kind,
    pub limits: Limits,
    pub sigma: f64,
    /// The farthest a target may lie, mm.
    pub farthest: f64,
    pub side: i32,
}

/// A target closer than this is not one of the volume's.
const DARK: f64 = 1000.0;

/// Finds every free vertex's target at one scale, and tells about them. `other`: the surface the vertices keep near.
pub(crate) fn find<T: Voxel>(
    p: &mut Process,
    s: &Shape,
    other: &[Four],
    image: &Image<T>,
    rules: &Rules,
    targets: &mut [Target],
) {
    let l = &rules.limits;
    let still = (0..s.vertices()).filter(|&v| s.is_ripped(v)).count();
    let sigma = text("%g", rules.sigma);
    let which = if rules.kind == Kind::White { 1 } else { 2 };
    let peak = p.vm_peak();
    p.put_out(
        format!(
            "Entering MRIScomputeBorderValues_new(): \n  inside_hi   = {};\n  border_hi   = {};\n  border_low  = {};\n  outside_low = {};\n  outside_hi  = {};\n",
            text("%11.7f", l.inside_high),
            text("%11.7f", l.border_high),
            text("%11.7f", l.border_low),
            text("%11.7f", l.outside_low),
            text("%11.7f", l.outside_high)
        )
        .as_bytes(),
    );
    p.put_out(
        format!(
            "  sigma = {sigma};\n  max_thickness = {};\n  step_size={};\n  STEP_SIZE=0.1;\n  which = {which}\n  thresh = 0.5\n  flags = 0\n  CBVfindFirstPeakD1=0\n  CBVfindFirstPeakD2=0\n  nvertices={}\n  Gdiag_no={}\n  VMPeak = {peak}\n  vno start=0, stop={}\nReplacing 255s with 0s\n",
            text("%g", rules.farthest),
            text("%g", (image.voxel / 2.0).into()),
            s.vertices(),
            p.gdiag_no,
            s.vertices()
        )
        .as_bytes(),
    );
    // the smoothings tried for the way in, the scale's own first
    let mut wider = Vec::new();
    let mut now = rules.sigma;
    while now <= 10.0 * rules.sigma {
        wider.push((now, Weights::new(p, now)));
        now *= 2.0;
    }
    let mut found = vec![Search::default(); s.vertices()];
    let size = 512;
    let jobs = pieces(targets, size)
        .into_iter()
        .zip(pieces(&mut found, size));
    each(
        s.threads,
        jobs.collect(),
        |((first, targets), (_, found))| {
            wide::run(Piece {
                s,
                other,
                image,
                rules,
                wider: &wider,
                first,
                targets,
                found,
            });
        },
    );
    tell(p, s, targets, &found, still, &sigma);
}

/// The searches of some vertices.
struct Piece<'a, 'b, T> {
    s: &'a Shape,
    other: &'a [Four],
    image: &'a Image<'b, T>,
    rules: &'a Rules,
    wider: &'a [(f64, Weights)],
    first: usize,
    targets: &'a mut [Target],
    found: &'a mut [Search],
}

impl<T: Voxel> Kernel for Piece<'_, '_, T> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (i, (t, f)) in self.targets.iter_mut().zip(self.found).enumerate() {
            let v = self.first + i;
            if !self.s.is_ripped(v) {
                *f = one(self.s, self.other, self.image, self.rules, self.wider, v, t);
            }
        }
    }
}

/// A vertex's normal as a line through the volume. (Methods, not closures: only what is inlined is compiled for wide vectors.)
struct Line<'a, 'b, T> {
    image: &'a Image<'b, T>,
    at: [f32; 3],
    normal: [f32; 3],
    /// The normal's direction in voxels.
    along: [f64; 3],
}

impl<'a, 'b, T: Voxel> Line<'a, 'b, T> {
    /// `None` where the normal has no length.
    #[inline(always)]
    fn new(image: &'a Image<'b, T>, at: &Four, normal: &Four) -> Option<Line<'a, 'b, T>> {
        let mut line = Line {
            image,
            at: [at[0], at[1], at[2]],
            normal: [normal[0], normal[1], normal[2]],
            along: [0.0; 3],
        };
        let (a, b) = (image.way.single(line.at), line.place(1.0));
        let u: [f32; 3] = std::array::from_fn(|k| (b[k] - f64::from(a[k])) as f32);
        let long = ((u[0] * u[0] + u[1] * u[1]) + u[2] * u[2]).sqrt();
        if long < f32::EPSILON {
            return None;
        }
        line.along = u.map(|c| f64::from(c / long));
        Some(line)
    }

    /// The voxel point `t` mm outwards, reckoned in single precision.
    #[inline(always)]
    fn place(&self, t: f32) -> [f64; 3] {
        let (p, n) = (&self.at, &self.normal);
        let q = [p[0] + n[0] * t, p[1] + n[1] * t, p[2] + n[2] * t];
        self.image.way.single(q).map(f64::from)
    }

    /// The same in double precision.
    #[inline(always)]
    fn between(&self, t: f64) -> [f64; 3] {
        let (p, n) = (self.at.map(f64::from), self.normal.map(f64::from));
        let q = [p[0] + n[0] * t, p[1] + n[1] * t, p[2] + n[2] * t];
        self.image.way.of(q)
    }

    #[inline(always)]
    fn slope(&self, q: [f64; 3], w: &Weights) -> f64 {
        self.image.slopes.slope(q, self.along, w)
    }

    /// How far the image keeps falling, inwards and outwards, a quarter of a voxel short of where it stops; `gone`: how far the vertex
    /// has gone already.
    #[inline(always)]
    fn bracket(&self, w: &Weights, rules: &Rules, gone: f64) -> (f32, f32) {
        let half = self.image.voxel / 2.0;
        let here = self.slope(self.place(0.0), w);
        let mut ends = [0f32; 2];
        for (outwards, end) in [false, true].into_iter().zip(&mut ends) {
            let mut t = 0f32;
            while f64::from(t.abs()) < rules.farthest {
                let q = self.place(t);
                let v = self.image.volume.at(q);
                let other = if outwards {
                    v < rules.limits.border_low
                } else {
                    v > rules.limits.border_high
                };
                if f64::from(t.abs()) + gone > rules.farthest || other {
                    break;
                }
                let slope = if t == 0.0 { here } else { self.slope(q, w) };
                if slope >= 0.0 {
                    break;
                }
                t = if outwards { t + half } else { t - half };
            }
            *end = t;
        }
        (ends[0] + half / 2.0, ends[1] - half / 2.0)
    }

    /// The slope's steepness at the scale's own smoothing. The point 0.1 mm further is often, to the last bit, the next one looked at: the
    /// last four are kept.
    #[inline(always)]
    fn steepness(
        &self,
        q: [f64; 3],
        w: &Weights,
        known: &mut ([([f64; 3], f64); 4], usize),
    ) -> f64 {
        if let Some((_, s)) = known.0.iter().find(|(k, _)| *k == q) {
            return *s;
        }
        let s = self.slope(q, w).abs();
        known.0[known.1 % 4] = (q, s);
        known.1 += 1;
        s
    }
}

/// One vertex's search.
#[inline(always)]
fn one<T: Voxel>(
    s: &Shape,
    other: &[Four],
    image: &Image<T>,
    rules: &Rules,
    wider: &[(f64, Weights)],
    v: usize,
    target: &mut Target,
) -> Search {
    let l = &rules.limits;
    let mut search = Search::default();
    let (at, n, o) = (s.at[v], s.normal[v], other[v]);
    let Some(line) = Line::new(image, &at, &n) else {
        return search;
    };
    let gone = {
        let d: [f64; 3] = std::array::from_fn(|k| f64::from(at[k] - o[k]) * f64::from(n[k]));
        ((d[0] + d[1]) + d[2]).abs()
    };
    let mut way = (0.0, -1.0);
    let mut sigma = rules.sigma;
    for (now, w) in wider {
        way = line.bracket(w, rules, gone);
        if way.0 <= 0.0 || way.1 >= 0.0 {
            sigma = *now;
            break;
        }
    }
    search.widened = sigma > rules.sigma;
    target.sigma = sigma as f32;

    let own = &wider[0].1;
    let mut known = ([([f64::NAN; 3], 0f64); 4], 0);
    let mut smallest = (DARK * 10.0, 0f32);
    // the last taken: how steep, how bright, where
    let mut best: Option<(f64, f64, f32)> = None;
    let mut peak = false;
    let mut t = way.0;
    while t <= way.1 {
        let here = t;
        t = (f64::from(t) + 0.1) as f32;
        let before = line.between(f64::from(here) - 0.1);
        let inner = image.volume.at(before);
        if !(inner >= l.border_low && inner < l.inside_high) {
            continue;
        }
        let q = line.place(here);
        let value = image.volume.at(q);
        if value < smallest.0 {
            smallest = (value, here);
        }
        if let Some(seg) = image.segmentation
            && seg.grid.holds(q)
            && tissue::is_other_side(seg.grid.nearest(q) as i32, rules.side)
        {
            break;
        }
        // what is no place for a border needs no slope
        if value < l.border_low || value > l.border_high {
            continue;
        }
        let outside = image.volume.at(line.place(here + 1.0));
        let for_peak = outside >= l.outside_low && outside <= l.border_high.min(l.outside_high);
        let for_slope =
            outside >= l.outside_low && outside <= l.border_high && outside < l.outside_high;
        if !(for_peak || (for_slope && !peak)) {
            continue;
        }
        let steep = line.steepness(q, own, &mut known);
        if peak && best.is_some_and(|b| steep <= b.0) {
            continue;
        }
        if for_peak {
            let after = line.between(f64::from(here) + 0.1);
            let outer = if rules.kind == Kind::Pial && image.volume.at(after) < l.border_low {
                0.0
            } else {
                line.steepness(after, own, &mut known)
            };
            if steep > outer && steep > line.steepness(before, own, &mut known) {
                peak = true;
                best = Some((steep, value, here));
                continue;
            }
        }
        if !peak && for_slope && steep > best.map_or(0.0, |b| b.0) {
            best = Some((steep, value, here));
        }
    }
    if rules.kind == Kind::Pial
        && !peak
        && let Some((_, _, from)) = best
        && from > 0.0
    {
        // cortex all the way behind it
        let end = f64::from(from) + 2.0;
        let mut t = from;
        let mut all = true;
        while all && f64::from(t) < end {
            let w = image.volume.at(line.place(t));
            all = w >= l.outside_high && w <= l.border_high;
            t = (f64::from(t) + 0.1) as f32;
        }
        if all {
            best = None;
            search.ignored = true;
        }
    }
    let floor = |v: f64| v.max(l.border_low) as f32;
    match best {
        Some((_, value, t)) if value > 0.0 => {
            (target.value, target.distance) = (floor(value), t);
            search.found = if peak { Found::Peak } else { Found::Slope };
        }
        _ if smallest.0 < DARK => {
            (target.value, target.distance) = (floor(smallest.0), smallest.1);
            search.found = Found::Smallest;
        }
        _ => {
            target.distance = 0.0;
            search.found = Found::Missing(target.value >= 0.0);
        }
    }
    target.peak = search.found == Found::Peak;
    target.at = std::array::from_fn(|k| at[k] + target.distance * n[k]);
    search
}

/// The lines about the targets found.
fn tell(
    p: &mut Process,
    s: &Shape,
    targets: &[Target],
    found: &[Search],
    still: usize,
    sigma: &str,
) {
    let widened = found.iter().filter(|f| f.widened).count();
    p.put_out(
        format!("#SI# sigma={sigma} had to be increased for {widened} vertices, nripped={still}\n")
            .as_bytes(),
    );
    let (mut value, mut distance) = (0f64, 0f64);
    let (mut inwards, mut outwards) = ((0f64, 0usize), (0f64, 0usize));
    let (mut peaks, mut slopes, mut smallest, mut missing, mut never) = (0, 0, 0, 0, 0);
    for (t, f) in targets.iter().zip(found) {
        match f.found {
            Found::Nothing => continue,
            Found::Missing(earlier) => {
                missing += 1;
                never += usize::from(!earlier);
                continue;
            }
            Found::Smallest => smallest += 1,
            Found::Peak | Found::Slope => {
                if f.found == Found::Peak {
                    peaks += 1;
                } else {
                    slopes += 1;
                }
                let d = f64::from(t.distance);
                distance += d;
                let side = if d > 0.0 { &mut outwards } else { &mut inwards };
                side.0 += d.abs();
                side.1 += 1;
            }
        }
        value += f64::from(t.value);
    }
    let taken = peaks + slopes;
    let all = taken + smallest;
    let one = |v: f64| text("%2.1f", v);
    // (the mean of none is printed as 0: observed)
    let mean = |(sum, n): (f64, usize)| {
        let share = one(100.0 * n as f64 / taken as f64);
        (one(sum / n.max(1) as f64), share)
    };
    let ((inner, inner_share), (outer, outer_share)) = (mean(inwards), mean(outwards));
    let ignored = found.iter().filter(|f| f.ignored).count();
    let share = |n: usize| text("%2.0f", 100.0 * n as f64 / s.vertices() as f64);
    p.put_out(
        format!(
            "mean border={}, {missing} ({never}) missing vertices, mean dist {} [{inner} (%{inner_share})->{outer} (%{outer_share}))]\n%{} local maxima, %{} large gradients and %{} min vals, {ignored} gradients ignored\nnFirstPeakD1 0\n",
            one(value / all as f64),
            one(distance / (all as f64 - missing as f64)),
            share(peaks),
            share(slopes),
            share(smallest),
        )
        .as_bytes(),
    );
}

/// The means over the free vertices' distances that recon-all's log holds after a white surface's targets.
pub(crate) fn tell_expansion(p: &mut Process, s: &Shape, targets: &[Target]) {
    p.put_out(b"Finding expansion regions\n");
    let (mut sum, mut squares, mut n) = (0f32, 0f32, 0usize);
    for (v, t) in targets.iter().enumerate() {
        if !s.is_ripped(v) && t.value > 0.0 {
            let d = t.distance.abs();
            sum += d;
            squares += d * d;
            n += 1;
        }
    }
    let mean = sum / n as f32;
    let spread = (squares / n as f32 - mean * mean).sqrt();
    p.put_out(
        format!(
            "mean absolute distance = {} +- {}\n",
            text("%2.2f", mean.into()),
            text("%2.2f", spread.into())
        )
        .as_bytes(),
    );
    let far = f64::from(mean) + 2.0 * f64::from(spread);
    let is_far = |v: usize| f64::from(targets[v].distance.abs()) >= far;
    let count = (0..targets.len())
        .filter(|&v| !s.is_ripped(v) && targets[v].value > 0.0 && is_far(v))
        .filter(|&v| {
            let (mut all, mut far) = (1u32, 1u32);
            for &w in s.rings.within(v, 1) {
                if targets[w as usize].value > 0.0 {
                    all += 1;
                    far += u32::from(is_far(w as usize));
                }
            }
            f64::from(far) / f64::from(all) > 0.25
        })
        .count();
    p.put_err(format!("{count} vertices more than 2 sigmas from mean.\n").as_bytes());
}

/// The targets averaged `passes` times over the first neighbours that have one.
pub(crate) fn average(s: &Shape, targets: &mut [Target], passes: usize) {
    let has = |targets: &[Target], v: usize| !s.is_ripped(v) && targets[v].value >= 0.0;
    let mut next: Vec<f32> = targets.iter().map(|t| t.value).collect();
    for _ in 0..passes {
        for (v, to) in next.iter_mut().enumerate() {
            if has(targets, v) {
                let (mut sum, mut n) = (targets[v].value, 1f32);
                for &w in s.rings.within(v, 1) {
                    if has(targets, w as usize) {
                        sum += targets[w as usize].value;
                        n += 1.0;
                    }
                }
                *to = sum / n;
            }
        }
        for (t, v) in targets.iter_mut().zip(&next) {
            t.value = *v;
        }
    }
}
