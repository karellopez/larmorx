// SPDX-License-Identifier: Apache-2.0
//! The intensity each vertex shall stand at (`specs/freesurfer-mris-place-surface.md` §8.3): along the vertex's normal the image is
//! followed to where it falls steepest between the two tissues; the intensity there is the vertex's target.

use std::sync::{Mutex, MutexGuard, PoisonError};

use larmorx_core::defects::FS_1552;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::{Process, sse};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

use super::grid::{Grid, Voxel, Way, Weights};
use super::options::Kind;
use super::profile::{About, Lattice, Profile, Range, glance};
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
    /// The first fall of the intensities was taken.
    first: bool,
    past: bool,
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
    /// The greatest difference between two voxels side by side.
    pub steepest: f64,
    /// Where a mask is above a half no way in goes on.
    pub stop: Option<&'a (Grid<f32>, Way)>,
    /// -1: the slopes the other way round.
    pub sign: f64,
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
    /// The first place where the intensities fall most taken in place of a steeper one further out: by their first differences, by their
    /// second ones too.
    pub first_peak: [bool; 2],
    /// The number of the vertex FreeSurfer tells about, in one of the lines.
    pub watched: i32,
}

/// A target closer than this is not one of the volume's.
const DARK: f64 = 1000.0;

/// Finds every free vertex's target at one scale, and tells about them. `other`: the surface the vertices keep near; `low`: some
/// vertices' own lowest border intensity; `left`: the intensities along the last vertices' lines, which FreeSurfer keeps from scale to scale.
#[allow(clippy::too_many_arguments)]
pub(crate) fn find<T: Voxel>(
    p: &mut Process,
    s: &Shape,
    other: &[Four],
    image: &Image<T>,
    rules: &Rules,
    low: Option<(&[bool], f64)>,
    left: &mut Vec<f32>,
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
            "  sigma = {sigma};\n  max_thickness = {};\n  step_size={};\n  STEP_SIZE=0.1;\n  which = {which}\n  thresh = 0.5\n  flags = 0\n  CBVfindFirstPeakD1={}\n  CBVfindFirstPeakD2={}\n  nvertices={}\n  Gdiag_no={}\n  VMPeak = {peak}\n  vno start=0, stop={}\n",
            text("%g", rules.farthest),
            text("%g", (image.voxel / 2.0).into()),
            i32::from(rules.first_peak[0]),
            i32::from(rules.first_peak[1]),
            s.vertices(),
            if rules.watched >= 0 {
                rules.watched
            } else {
                p.gdiag_no
            },
            s.vertices()
        )
        .as_bytes(),
    );
    if T::BYTES {
        p.put_out(b"Replacing 255s with 0s\n");
    }
    // the smoothings tried for the way in, the scale's own first
    let mut wider = Vec::new();
    let mut now = rules.sigma;
    while now <= 10.0 * rules.sigma {
        wider.push((now, Weights::new(p, now)));
        now *= 2.0;
    }
    let lattice = Lattice::new(image.way, &wider[0].1, image.steepest);
    let mut found = vec![Search::default(); s.vertices()];
    let lower = Rules {
        limits: Limits {
            border_low: low.map_or(l.border_low, |(_, v)| v),
            ..*l
        },
        ..*rules
    };
    // (FreeSurfer's second differences see what the vertex before left: one after the other, then)
    let in_turn = rules.first_peak[1] && p.mode().reproduce();
    let size = if in_turn { s.vertices().max(1) } else { 512 };
    let kept = Mutex::new(left);
    let jobs = pieces(targets, size)
        .into_iter()
        .zip(pieces(&mut found, size));
    each(
        s.threads,
        jobs.collect(),
        |((first, targets), (_, found))| {
            let (volume, slopes) = (image.volume, image.slopes);
            let apart = (!std::ptr::eq(volume, slopes)).then_some(slopes);
            let mut profile = lattice.as_ref().map(|l| Profile::new(l, volume, apart));
            let mut left = in_turn.then(|| std::mem::take(&mut **lock(&kept)));
            for (i, (t, f)) in targets.iter_mut().zip(found).enumerate() {
                let v = first + i;
                if !s.is_ripped(v) {
                    let own = low.is_some_and(|(of, _)| of[v]);
                    let rules = if own { &lower } else { rules };
                    *f = one(
                        s,
                        other,
                        image,
                        rules,
                        &wider,
                        &mut profile,
                        &mut left,
                        v,
                        t,
                    );
                } else {
                    // (a vertex that stays is its own target: observed)
                    t.at = [s.at[v][0], s.at[v][1], s.at[v][2]];
                }
            }
            if let Some(left) = left {
                **lock(&kept) = left;
            }
        },
    );
    if found.iter().any(|f| f.past) {
        let how = if p.mode().reproduce() {
            "what the vertices before left there, 0 where none did"
        } else {
            "such a fall taken"
        };
        p.note(&FS_1552, how);
    }
    tell(p, s, targets, &found, still, &sigma);
}

/// What a lock holds, whoever held it before.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A vertex's normal as a line through the volume.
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

    fn slope(&self, q: [f64; 3], w: &Weights) -> f64 {
        let slope = wide::run(Slope {
            of: self.image.slopes,
            at: q,
            along: self.along,
            w,
        });
        self.image.sign * slope
    }

    /// Whether the mask ends the way in so many mm outwards.
    fn stops(&self, t: f32) -> bool {
        self.image.stop.is_some_and(|(mask, way)| {
            let (p, n) = (&self.at, &self.normal);
            let q = [p[0] + n[0] * t, p[1] + n[1] * t, p[2] + n[2] * t];
            mask.at(way.single(q).map(f64::from)) > 0.5
        })
    }

    /// How far the image keeps falling, inwards and outwards, a quarter of a voxel short of where it stops; `gone`: how far the vertex
    /// has gone already.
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
                if f64::from(t.abs()) + gone > rules.farthest || other || self.stops(t) {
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
}

/// One slope of FreeSurfer's.
struct Slope<'a, T> {
    of: &'a Grid<T>,
    at: [f64; 3],
    along: [f64; 3],
    w: &'a Weights,
}

impl<T: Voxel> Kernel for Slope<'_, T> {
    type Out = f64;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        self.of.slope(self.at, self.along, self.w)
    }
}

/// Something the search asks for, a number of FreeSurfer's.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// A number that is known.
    Known(f64),
    /// The volume so many mm outwards, the point reckoned in single or in double precision.
    Single(f32),
    Double(f64),
    /// The smoothed slope there, and how steep it is.
    Slope(f32),
    Steep(f32),
    SteepDouble(f64),
}

/// Answers what the search asks: by the lattice where that decides, else by FreeSurfer's numbers.
struct Answers<'a, 'b, 'c, T> {
    line: &'a Line<'a, 'b, T>,
    /// The scale's own smoothing.
    own: &'a Weights,
    profile: Option<&'a mut Profile<'c, T>>,
    /// The numbers computed last.
    last: [(Ask, f64); 8],
    turn: usize,
}

impl<T: Voxel> Answers<'_, '_, '_, T> {
    /// FreeSurfer's number.
    #[cold]
    #[inline(never)]
    fn exact(&mut self, q: Ask) -> f64 {
        if let Ask::Known(v) = q {
            return v;
        }
        if let Some((_, v)) = self.last.iter().find(|(k, _)| *k == q) {
            return *v;
        }
        let line = self.line;
        let v = match q {
            Ask::Known(v) => v,
            Ask::Single(t) => line.image.volume.at(line.place(t)),
            Ask::Double(t) => line.image.volume.at(line.between(t)),
            Ask::Slope(_) | Ask::Steep(_) | Ask::SteepDouble(_) => {
                let at = match q {
                    Ask::SteepDouble(t) => line.between(t),
                    Ask::Slope(t) | Ask::Steep(t) => line.place(t),
                    _ => [0.0; 3],
                };
                let v = line.slope(at, self.own);
                if matches!(q, Ask::Slope(_)) {
                    v
                } else {
                    v.abs()
                }
            }
        };
        self.last[self.turn % 8] = (q, v);
        self.turn += 1;
        v
    }

    /// A number near it, and how near.
    #[inline]
    fn about(&mut self, q: Ask) -> About {
        let near = match (&mut self.profile, q) {
            (_, Ask::Known(v)) => return (v, 0.0),
            (None, _) => None,
            (Some(p), Ask::Single(t)) => p.value(t.into()),
            (Some(p), Ask::Double(t)) => p.value(t),
            (Some(p), Ask::Slope(t)) => {
                let sign = self.line.image.sign;
                p.slope(t.into()).map(|(v, e)| (sign * v, e))
            }
            (Some(p), Ask::Steep(t)) => p.slope(t.into()).map(|(v, e)| (v.abs(), e)),
            (Some(p), Ask::SteepDouble(t)) => p.slope(t).map(|(v, e)| (v.abs(), e)),
        };
        match near {
            Some(near) => near,
            None => (self.exact(q), 0.0),
        }
    }

    /// Whether `q` is less than a number that is known.
    #[inline]
    fn under(&mut self, q: Ask, limit: f64) -> bool {
        let (v, e) = self.about(q);
        if v + e < limit {
            true
        } else if v - e > limit {
            false
        } else {
            self.exact(q) < limit
        }
    }

    /// Whether it is greater.
    #[inline]
    fn over(&mut self, q: Ask, limit: f64) -> bool {
        let (v, e) = self.about(q);
        if v - e > limit {
            true
        } else if v + e < limit {
            false
        } else {
            self.exact(q) > limit
        }
    }

    /// Whether `a` is less than `b`.
    fn less(&mut self, a: Ask, b: Ask) -> bool {
        let ((x, ex), (y, ey)) = (self.about(a), self.about(b));
        if x + ex < y - ey {
            true
        } else if x - ex > y + ey {
            false
        } else {
            self.exact(a) < self.exact(b)
        }
    }

    /// [`Line::bracket`] at the scale's own smoothing.
    fn bracket(&mut self, rules: &Rules, gone: f64) -> (f32, f32) {
        let half = self.line.image.voxel / 2.0;
        let falls = self.under(Ask::Slope(0.0), 0.0);
        let mut ends = [0f32; 2];
        for (outwards, end) in [false, true].into_iter().zip(&mut ends) {
            let mut t = 0f32;
            while f64::from(t.abs()) < rules.farthest {
                let here = Ask::Single(t);
                if f64::from(t.abs()) + gone > rules.farthest
                    || (outwards && self.under(here, rules.limits.border_low))
                    || (!outwards && self.over(here, rules.limits.border_high))
                    || self.line.stops(t)
                    || !(if t == 0.0 {
                        falls
                    } else {
                        self.under(Ask::Slope(t), 0.0)
                    })
                {
                    break;
                }
                t = if outwards { t + half } else { t - half };
            }
            *end = t;
        }
        (ends[0] + half / 2.0, ends[1] - half / 2.0)
    }
}

/// The most places of one search: 20 mm by 0.1 mm.
const MOST: usize = 256;

/// The smallest intensity at some places and the first that has it.
fn smallest<T: Voxel>(ask: &mut Answers<T>, places: &[f32]) -> (f64, f32) {
    let about: Vec<About> = places.iter().map(|&t| ask.about(Ask::Single(t))).collect();
    let most = about.iter().fold(f64::INFINITY, |a, (v, e)| a.min(v + e));
    let mut best = (DARK * 10.0, 0f32);
    for (&t, (v, e)) in places.iter().zip(&about) {
        if v - e <= most {
            let v = ask.exact(Ask::Single(t));
            if v < best.0 {
                best = (v, t);
            }
        }
    }
    best
}

/// One vertex's search.
#[allow(clippy::too_many_arguments)]
fn one<T: Voxel>(
    s: &Shape,
    other: &[Four],
    image: &Image<T>,
    rules: &Rules,
    wider: &[(f64, Weights)],
    profile: &mut Option<Profile<T>>,
    left: &mut Option<Vec<f32>>,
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
    let own = &wider[0].1;
    let holds = profile
        .as_mut()
        .is_some_and(|p| p.begin(&line.at, &line.normal, &line.along));
    let mut ask = Answers {
        line: &line,
        own,
        profile: if holds { profile.as_mut() } else { None },
        last: [(Ask::Known(f64::NAN), 0.0); 8],
        turn: 0,
    };
    let mut way = ask.bracket(rules, gone);
    let mut sigma = rules.sigma;
    let found = |way: (f32, f32)| way.0 <= 0.0 || way.1 >= 0.0;
    if !found(way) {
        for (now, w) in &wider[1..] {
            way = line.bracket(w, rules, gone);
            if found(way) {
                sigma = *now;
                break;
            }
        }
    }
    search.widened = sigma > rules.sigma;
    target.sigma = sigma as f32;

    if rules.first_peak != [false; 2] {
        let mut taken = in_steps(&mut ask, &line, image.segmentation, rules, way, left);
        (search.first, search.past) = (taken.first, taken.past);
        search.ignored = taken.is_cortex_behind(&mut ask, rules);
        taken.tell(l, target, &mut search);
        target.at = std::array::from_fn(|k| at[k] + target.distance * n[k]);
        return search;
    }
    // the places looked at, and what a glance at them tells
    let mut places = [0f32; MOST];
    let mut count = 0;
    let mut t = way.0;
    while t <= way.1 && count < MOST {
        places[count] = t;
        count += 1;
        t = (f64::from(t) + 0.1) as f32;
    }
    let places = &places[..count];
    let mut told = [glance::OPEN; MOST];
    let mut steep = [0f32; MOST];
    let mut steep_off = f64::INFINITY;
    if holds && count > 0 {
        let range = Range {
            inner: [l.border_low as f32, l.inside_high as f32],
            value: [l.border_low as f32, l.border_high as f32],
            outside: [l.outside_low as f32, l.border_high as f32],
            dark: if rules.kind == Kind::Pial {
                l.border_low as f32
            } else {
                f32::NEG_INFINITY
            },
        };
        if let Some(p) = &mut ask.profile {
            match p.look(way.0.into(), count, &range, &mut told, &mut steep) {
                Some(off) => steep_off = off,
                None => told.fill(glance::OPEN),
            }
        }
    }
    let first_told = told;
    let wants = |k: usize, bits: u8| first_told[k] & bits == 0;
    // whether the intensity 0.1 mm before a place is one of the inside
    let mut inside = |ask: &mut Answers<T>, k: usize| {
        if told[k] & glance::OPEN != 0 {
            let inner = Ask::Double(f64::from(places[k]) - 0.1);
            let is = !ask.under(inner, l.border_low) && ask.under(inner, l.inside_high);
            told[k] ^= if is {
                glance::OPEN
            } else {
                glance::OPEN | glance::PAST
            };
        }
        told[k] & glance::PAST == 0
    };
    // the search ends where the other hemisphere begins; looked for only as far as something was found
    let (mut end, mut seen) = (count, 0);
    let other_side = image
        .segmentation
        .filter(|seg| seg.is_near_other_side(&line.at));
    let mut reaches =
        |ask: &mut Answers<T>, inside: &mut dyn FnMut(&mut Answers<T>, usize) -> bool, k: usize| {
            if let Some(seg) = other_side {
                while seen <= k.min(count - 1) && seen < end {
                    if inside(ask, seen) {
                        let q = line.place(places[seen]);
                        if seg.grid.spans(q)
                            && tissue::is_other_side(seg.grid.nearest(q) as i32, rules.side)
                        {
                            end = seen;
                        }
                    }
                    seen += 1;
                }
            }
            (k < end, end)
        };
    // whether a place's own intensity and the one 1 mm further are a border's: for a peak, for the largest slope
    let peak_high = l.border_high.min(l.outside_high);
    let border = |ask: &mut Answers<T>, k: usize| {
        let (value, outside) = (Ask::Single(places[k]), Ask::Single(places[k] + 1.0));
        if ask.under(value, l.border_low)
            || ask.over(value, l.border_high)
            || ask.under(outside, l.outside_low)
        {
            return (false, false);
        }
        let slope = !ask.over(outside, l.border_high) && ask.under(outside, l.outside_high);
        (!ask.over(outside, peak_high), slope)
    };
    // FreeSurfer goes outwards and keeps the last thing taken: the first peak whatever it found before, then every steeper one. So it ends
    // with the first of the steepest peaks, and without a peak with the first of the steepest places.
    let mut best: Option<(Ask, f32)> = None;
    for (k, &here) in places.iter().enumerate() {
        if !wants(k, glance::PAST | glance::NO_BORDER | glance::NO_PEAK) {
            continue;
        }
        let own = Ask::Steep(here);
        if best.is_some_and(|b| !ask.less(b.0, own))
            || !inside(&mut ask, k)
            || !border(&mut ask, k).0
        {
            continue;
        }
        let (before, after) = (f64::from(here) - 0.1, f64::from(here) + 0.1);
        let outer = if rules.kind == Kind::Pial && ask.under(Ask::Double(after), l.border_low) {
            Ask::Known(0.0)
        } else {
            Ask::SteepDouble(after)
        };
        if ask.less(outer, own) && ask.less(Ask::SteepDouble(before), own) {
            if !reaches(&mut ask, &mut inside, k).0 {
                break;
            }
            best = Some((own, here));
        }
    }
    let peak = best.is_some();
    if !peak {
        // (a place whose slope is surely less than another's before it, or after it, is not the first of the steepest)
        let mut least = 0f64;
        for k in 0..count {
            if !wants(k, glance::PAST | glance::NO_BORDER) {
                continue;
            }
            let about = f64::from(steep[k]);
            let open = steep_off.is_infinite();
            if !open && about + steep_off < least {
                continue;
            }
            if !inside(&mut ask, k) || !border(&mut ask, k).1 {
                continue;
            }
            if !reaches(&mut ask, &mut inside, k).0 {
                break;
            }
            let own = Ask::Steep(places[k]);
            if ask.less(best.map_or(Ask::Known(0.0), |b| b.0), own) {
                best = Some((own, places[k]));
                if !open {
                    least = least.max(about - steep_off);
                }
            }
        }
    }
    if rules.kind == Kind::Pial
        && !peak
        && let Some((_, from)) = best
        && from > 0.0
    {
        // cortex all the way behind it
        let end = f64::from(from) + 2.0;
        let mut t = from;
        let mut all = true;
        while all && f64::from(t) < end {
            let w = Ask::Single(t);
            all = !ask.under(w, l.outside_high) && !ask.over(w, l.border_high);
            t = (f64::from(t) + 0.1) as f32;
        }
        if all {
            best = None;
            search.ignored = true;
        }
    }
    // (what is written down is FreeSurfer's number)
    let best = best.map(|(_, t)| (ask.exact(Ask::Single(t)), t));
    let smallest = match best {
        Some((value, _)) if value > 0.0 => (0.0, 0.0),
        _ => {
            // the smallest intensity met, the first place that has it (also where the search ended)
            let end = if count > 0 {
                reaches(&mut ask, &mut inside, count - 1).1
            } else {
                0
            };
            let met = (0..count.min(end + 1)).filter(|&k| inside(&mut ask, k));
            let met: Vec<f32> = met.map(|k| places[k]).collect();
            smallest(&mut ask, &met)
        }
    };
    let floor = |v: f64| v.max(l.border_low) as f32;
    match best {
        Some((value, t)) if value > 0.0 => {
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

/// What a search place by place took.
struct Taken {
    /// The intensity, its place, how steep it is there; whether it is a peak.
    best: Option<(f64, f32, f64)>,
    peak: bool,
    smallest: (f64, f32),
    first: bool,
    /// What stands past the last place was asked for (FS-1552).
    past: bool,
}

impl Taken {
    /// Lets a slope of the pial surface go when only cortex-like intensities follow it.
    fn is_cortex_behind<T: Voxel>(&mut self, ask: &mut Answers<T>, rules: &Rules) -> bool {
        let l = &rules.limits;
        let Some((_, from, _)) = self
            .best
            .filter(|b| rules.kind == Kind::Pial && !self.peak && b.1 > 0.0)
        else {
            return false;
        };
        let end = f64::from(from) + 2.0;
        let mut t = from;
        while f64::from(t) < end {
            let w = ask.exact(Ask::Single(t));
            if w < l.outside_high || w > l.border_high {
                return false;
            }
            t = (f64::from(t) + 0.1) as f32;
        }
        self.best = None;
        true
    }

    /// Writes it down.
    fn tell(&self, l: &Limits, target: &mut Target, search: &mut Search) {
        let floor = |v: f64| v.max(l.border_low) as f32;
        match self.best {
            Some((value, t, _)) if value > 0.0 => {
                (target.value, target.distance) = (floor(value), t);
                search.found = if self.peak { Found::Peak } else { Found::Slope };
            }
            _ if self.smallest.0 < DARK => {
                (target.value, target.distance) = (floor(self.smallest.0), self.smallest.1);
                search.found = Found::Smallest;
            }
            _ => {
                target.distance = 0.0;
                search.found = Found::Missing(target.value >= 0.0);
            }
        }
        target.peak = search.found == Found::Peak;
    }
}

/// How many places each way a fall of the intensities is held against, how much steeper than they it must be, and how much brighter than
/// the target the brightest place (`specs/freesurfer-mris-place-surface.md` §13.6).
const FALLS: usize = 7;
const STEEPER: f32 = 1.5;
const BRIGHTER: f64 = 1.15;

/// The search as FreeSurfer goes, place by place with its own numbers, for the options that ask what each place showed. `left`: the
/// intensities along the line as the vertices before left them, where they matter.
fn in_steps<T: Voxel>(
    ask: &mut Answers<T>,
    line: &Line<T>,
    segmentation: Option<&Segmentation>,
    rules: &Rules,
    way: (f32, f32),
    left: &mut Option<Vec<f32>>,
) -> Taken {
    let l = &rules.limits;
    let pial = rules.kind == Kind::Pial;
    let mut taken = Taken {
        best: None,
        peak: false,
        smallest: (DARK * 10.0, 0.0),
        first: false,
        past: false,
    };
    let (mut places, mut seen) = (Vec::new(), Vec::new());
    let mut beyond = 0.0;
    let mut t = way.0;
    while t <= way.1 {
        let v = ask.exact(Ask::Single(t));
        places.push(t);
        seen.push(v as f32);
        let here = t;
        t = (f64::from(t) + 0.1) as f32;
        let inner = ask.exact(Ask::Double(f64::from(here) - 0.1));
        if inner < l.border_low || inner >= l.inside_high {
            continue;
        }
        if v < taken.smallest.0 {
            taken.smallest = (v, here);
        }
        let mut after = ask.exact(Ask::SteepDouble(f64::from(here) + 0.1));
        let before = ask.exact(Ask::SteepDouble(f64::from(here) - 0.1));
        let own = ask.exact(Ask::Steep(here));
        if !pial && v > inner && beyond > v {
            break;
        }
        let q = line.place(here);
        if segmentation.is_some_and(|s| {
            s.grid.spans(q) && tissue::is_other_side(s.grid.nearest(q) as i32, rules.side)
        }) {
            break;
        }
        if pial && ask.exact(Ask::Double(f64::from(here) + 0.1)) < l.border_low {
            after = 0.0;
        }
        let is_border = v >= l.border_low && v <= l.border_high;
        let last = taken.best.map_or(0.0, |b| b.2);
        if own > before && own > after && is_border {
            beyond = ask.exact(Ask::Single(here + 1.0));
            let is_outside = beyond >= l.outside_low && beyond <= l.border_high.min(l.outside_high);
            if is_outside && (!taken.peak || own > last) {
                (taken.best, taken.peak) = (Some((v, here, own)), true);
            }
        } else if !taken.peak && own > last && is_border {
            beyond = ask.exact(Ask::Single(here + 1.0));
            if beyond >= l.outside_low && beyond <= l.border_high && beyond < l.outside_high {
                taken.best = Some((v, here, own));
            }
        }
    }
    let m = seen.len();
    // (what stands one place past the last: FS-1552)
    let mut past = 1.0;
    if let Some(left) = left {
        past = left.get(m).copied().unwrap_or(0.0);
        if left.len() < m {
            left.resize(m, 0.0);
        }
        left[..m].copy_from_slice(&seen);
    }
    let brightest = seen.iter().fold(f32::NEG_INFINITY, |a, v| a.max(*v));
    if !(taken
        .best
        .is_some_and(|b| b.0 > 0.0 && f64::from(brightest) / BRIGHTER > b.0))
    {
        return taken;
    }
    let differences = |v: &[f32]| -> Vec<f32> {
        let of = |i: usize| {
            if i == 0 || i + 1 >= v.len() {
                0.0
            } else {
                v[i + 1] - v[i - 1]
            }
        };
        (0..v.len()).map(of).collect()
    };
    // the first of the allowed places where the differences are lower than at the seven on either side, and their mean there
    let first = |d: &[f32], allowed: &dyn Fn(usize) -> bool| -> Option<(usize, f32)> {
        (0..m).filter(|&i| d[i] < 0.0 && allowed(i)).find_map(|i| {
            let (mut sum, mut n) = (0f32, 0f32);
            for j in i.saturating_sub(FALLS)..=(i + FALLS).min(m - 1) {
                sum += d[j];
                n += 1.0;
                if d[j] < d[i] {
                    return None;
                }
            }
            (i + FALLS < m).then_some((i, sum / n))
        })
    };
    let once = differences(&seen);
    if let Some((i, mean)) = first(&once, &|_| true)
        && i + FALLS < m
        && once[i] / mean > STEEPER
    {
        taken.best = Some((seen[i].into(), places[i], once[i].abs().into()));
        (taken.peak, taken.first) = (true, true);
        return taken;
    }
    if rules.first_peak[1] {
        let twice = differences(&once);
        let asked = std::cell::Cell::new(false);
        let within = |v: f32, low: f64, high: f64| f64::from(v) >= low && f64::from(v) <= high;
        let allowed = |i: usize| {
            within(seen[i], l.border_low, l.border_high)
                && i > 0
                && within(seen[i - 1], l.border_low, l.inside_high)
                && i + 1 < m
                && within(seen[i + 1], l.outside_low, l.outside_high)
                && {
                    let after = seen.get(i + FALLS + 1);
                    asked.set(asked.get() || (after.is_none() && i + FALLS < m));
                    after.copied().unwrap_or(past) != 0.0
                }
        };
        if let Some((i, mean)) = first(&twice, &allowed)
            && i + FALLS < m
            && twice[i] / mean > STEEPER
        {
            let k = (i + 1..m).find(|&j| once[j] < once[i]).map_or(i, |j| j - 1);
            taken.best = Some((seen[k].into(), places[k], once[k].abs().into()));
            taken.peak = true;
        }
        taken.past = asked.get();
    }
    taken
}

/// A share in percent, in single precision (observed: 129,974 of 172,151 are printed as 76).
fn percent(part: usize, whole: usize) -> f64 {
    f64::from(sse::div32(100.0 * part as f32, whole as f32))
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
        let share = one(percent(n, taken));
        (one(sum / n.max(1) as f64), share)
    };
    let ((inner, inner_share), (outer, outer_share)) = (mean(inwards), mean(outwards));
    let ignored = found.iter().filter(|f| f.ignored).count();
    let share = |n: usize| text("%2.0f", percent(n, s.vertices()));
    p.put_out(
        format!(
            "mean border={}, {missing} ({never}) missing vertices, mean dist {} [{inner} (%{inner_share})->{outer} (%{outer_share}))]\n%{} local maxima, %{} large gradients and %{} min vals, {ignored} gradients ignored\nnFirstPeakD1 {}\n",
            one(sse::div64(value, all as f64)),
            one(sse::div64(distance, all as f64 - missing as f64)),
            share(peaks),
            share(slopes),
            share(smallest),
            found.iter().filter(|f| f.first).count(),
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
    // (none at all: numbers that are none, with x86-64's sign)
    let mean = sse::div32(sum, n as f32);
    let spread = sse::sqrt32(sse::sub32(
        sse::div32(squares, n as f32),
        sse::mul32(mean, mean),
    ));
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
