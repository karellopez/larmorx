// SPDX-License-Identifier: Apache-2.0
//! The volume along a vertex's normal, nearly: what the search for a target asks is nearly always answered by it.
//!
//! The search compares: is this intensity above a limit, does the image fall more steeply here than 0.1 mm further. Each of FreeSurfer's
//! numbers is a sample, or a slope smoothed over up to twenty samples, at points rounded in their own way: a thousand samples a vertex. All
//! these points lie, but for some 1e-5 mm, on one lattice of 0.05 mm along the normal. So the volume along the normal is had cell by cell,
//! where it is asked for (within a cell it is a cubic of the way), in single precision, and every number is had from the lattice with a
//! bound on how far FreeSurfer's lies from it. Only where the bound leaves a comparison open is FreeSurfer's number itself computed: the
//! search takes the same turns as with exact numbers throughout, and what it writes down is exact.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::lanes::LANES;

use larmorx_fs_surf::threads::{each, pieces};

use super::grid::{Grid, Voxel, Way, Weights};

/// The lattice's step, mm (on a volume of 1 mm voxels a voxel's twentieth).
const STEP: f64 = 0.05;
/// How many places it has: 16 mm to either side.
const PLACES: usize = 640;
const MIDDLE: i32 = 320;
const PIECES: usize = PLACES / LANES;

/// How far, on each axis, a point rounded as FreeSurfer rounds it lies from where it should, voxels. Its coordinates are below 128 mm and
/// the volume's axes lie along the surface's: one sum is off by 2^-18, the next, of a number below 256, by 2^-17.
const ROUNDED: f64 = 1.2e-5;
/// How far a number of the lattice lies from its own formula: single precision on numbers up to 255.
const SINGLE: f64 = 6e-4;

/// What a way through a volume must be for the lattice to hold: each axis of the volume along one of the surface's, 1 mm a voxel.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lattice {
    /// The way's rows without rounding.
    way: [[f64; 4]; 3],
    /// The smoothing's places in lattice steps and their weights; the sum of the weights, and what a slope is divided by.
    far: [(i32, f32); 16],
    count: usize,
    sum: f64,
    over: f64,
    /// The greatest difference between two voxels side by side.
    steepest: f64,
}

/// The greatest difference between two voxels side by side in a volume.
pub(crate) fn steepest<T: Voxel>(g: &Grid<T>, threads: usize) -> f64 {
    let [nx, ny, _] = g.size;
    let v = &g.voxels;
    const SOME: usize = 1 << 18;
    let mut most = vec![0f64; v.len().div_ceil(SOME)];
    each(threads, pieces(&mut most, 1), |(k, to)| {
        for by in [1, nx, nx * ny] {
            let (from, end) = (k * SOME, v.len().min((k + 1) * SOME));
            let next = v.get(from + by..v.len().min(end + by)).unwrap_or(&[]);
            to[0] = to[0].max(T::furthest_apart(&v[from..end], next));
        }
    });
    most.into_iter().fold(0.0, f64::max)
}

impl Lattice {
    /// For a way, a smoothing and volumes no steeper than `steepest`; `None` where the numbers must all be computed as they are.
    pub fn new(way: &Way, w: &Weights, steepest: f64) -> Option<Lattice> {
        if !steepest.is_finite() {
            return None;
        }
        let rows = way.rows();
        let mut taken = [false; 3];
        for row in &rows {
            let along = (0..3).find(|&j| row[j].abs() == 1.0)?;
            let others = (0..3).all(|j| j == along || row[j].abs() < 1e-9);
            if !others || taken[along] || row[3].abs() > 256.0 {
                return None;
            }
            taken[along] = true;
        }
        let each = w.each();
        let mut far = [(0, 0.0); 16];
        if each.len() > far.len() {
            return None;
        }
        for (to, (d, weight)) in far.iter_mut().zip(each) {
            let steps = d / STEP;
            if (steps - steps.round()).abs() > 1e-6 || steps > 100.0 {
                return None;
            }
            *to = (steps.round() as i32, *weight as f32);
        }
        let (sum, distance) = w.sums();
        Some(Lattice {
            way: rows.map(|r| r.map(f64::from)),
            far,
            count: each.len(),
            sum,
            over: 1.0 / (2.0 * distance * sum),
            steepest,
        })
    }

    /// How many steps the smoothing reaches.
    fn reach(&self) -> i32 {
        self.far[self.count - 1].0
    }
}

/// A number and how far FreeSurfer's may lie from it.
pub(crate) type About = (f64, f64);

/// The line through a vertex along FreeSurfer's direction of its normal, in voxels: a whole voxel and what is left.
#[derive(Clone, Copy, Default)]
struct Ray {
    base: [i32; 3],
    from: [f32; 3],
    along: [f32; 3],
}

/// A volume along the ray, as far as it was asked for. (On the heap: the compiler takes many minutes to go through an array of this size
/// number by number.)
struct Track {
    v: Vec<f32>,
    /// The places known, and those past which the volume ends.
    low: i32,
    high: i32,
    ends: [i32; 2],
}

/// Room before the first and behind the last place: sixteen are written at once.
const SPARE: i32 = LANES as i32;

impl Track {
    fn new() -> Track {
        Track {
            v: vec![0.0; PLACES + 2 * LANES],
            low: 0,
            high: -1,
            ends: [0, 0],
        }
    }

    fn begin(&mut self) {
        (self.low, self.high) = (MIDDLE, MIDDLE - 1);
        self.ends = [-1, PLACES as i32];
    }

    #[inline(always)]
    fn at(&self, i: i32) -> f32 {
        self.v[(i + SPARE) as usize]
    }

    /// Makes the places from `low` to `high` known; whether they are.
    #[inline]
    fn need<T: Voxel>(&mut self, g: &Grid<T>, ray: &Ray, low: i32, high: i32) -> bool {
        if low < 0 || high >= PLACES as i32 {
            return false;
        }
        while self.high < high && self.ends[1] == PLACES as i32 {
            self.extend::<T, true>(g, ray);
        }
        while self.low > low && self.ends[0] == -1 {
            self.extend::<T, false>(g, ray);
        }
        self.high >= high && self.low <= low
    }

    /// One cell more, upwards or downwards.
    fn extend<T: Voxel, const UP: bool>(&mut self, g: &Grid<T>, ray: &Ray) {
        let first = if UP { self.high + 1 } else { self.low - 1 };
        let step = if UP { STEP as f32 } else { -STEP as f32 };
        let t = (first - MIDDLE) as f32 * STEP as f32;
        let mut cell = [0i32; 3];
        let mut f = [0f32; 3];
        let mut u = [0f32; 3];
        // how many steps until it leaves the cell
        let mut last = LANES as f32;
        for k in 0..3 {
            let x = ray.from[k] + ray.along[k] * t;
            // (cut towards 0, which is downwards for a number above it; one just below a whole number is rounded up to it by the sum)
            let whole = (x + 64.0) as i32 - 64;
            let whole = whole - i32::from(x < whole as f32);
            f[k] = x - whole as f32;
            cell[k] = ray.base[k] + whole;
            u[k] = ray.along[k] * step;
            let left = if u[k] > 0.0 { 1.0 - f[k] } else { f[k] };
            let steps = left / u[k].abs().max(1e-6);
            last = if steps < last { steps } else { last };
        }
        let Some([a, b, c, d, e, g, h, i]) = g.cell(cell) else {
            self.ends[usize::from(UP)] = first;
            return;
        };
        // the cell as p(y, z) + x q(y, z), then as a cubic of the steps
        let [x, y, z] = f;
        let [ux, uy, uz] = u;
        let side = |v00: f32, v10: f32, v01: f32, v11: f32| {
            let (dy, dz) = (v10 - v00, v01 - v00);
            let both = (v11 - v01) - dy;
            [
                v00 + dy * y + dz * z + both * (y * z),
                dy * uy + dz * uz + both * (y * uz + z * uy),
                both * (uy * uz),
            ]
        };
        let p = side(a, c, e, h);
        let q = side(b - a, d - c, g - e, i - h);
        let c0 = p[0] + x * q[0];
        let c1 = p[1] + x * q[1] + ux * q[0];
        let c2 = p[2] + x * q[2] + ux * q[1];
        let c3 = ux * q[2];
        let mut v = [0f32; LANES];
        for (l, v) in v.iter_mut().enumerate() {
            let s = l as f32;
            *v = ((c3 * s + c2) * s + c1) * s + c0;
        }
        // (one place at least, or the walk would never end)
        let count = (last as i32 + 1).clamp(1, LANES as i32);
        let n = LANES;
        if UP {
            let at = (first + SPARE) as usize;
            self.v[at..at + n].copy_from_slice(&v);
            self.high = (first + count - 1).min(PLACES as i32 - 1);
        } else {
            let at = (first + SPARE + 1) as usize;
            for (to, v) in self.v[at - n..at].iter_mut().rev().zip(v) {
                *to = v;
            }
            self.low = (first - count + 1).max(0);
        }
    }
}

/// What is known of the volumes along one vertex's normal.
pub(crate) struct Profile<'a, T> {
    lattice: &'a Lattice,
    volume: &'a Grid<T>,
    /// The volume the slopes are taken of, when it is another.
    slopes: Option<&'a Grid<T>>,
    ray: Ray,
    value: Track,
    smooth: Track,
    slope: Vec<[f32; LANES]>,
    /// The pieces of slopes that are known.
    have: u64,
    /// The bound of a sample but for what it grows by with every mm.
    bound: f64,
    more: f64,
}

impl<'a, T: Voxel> Profile<'a, T> {
    /// No vertex's yet.
    pub fn new(lattice: &'a Lattice, volume: &'a Grid<T>, slopes: Option<&'a Grid<T>>) -> Self {
        Profile {
            lattice,
            volume,
            slopes,
            ray: Ray::default(),
            value: Track::new(),
            smooth: Track::new(),
            slope: vec![[0.0; LANES]; PIECES],
            have: 0,
            bound: 0.0,
            more: 0.0,
        }
    }

    /// The vertex at `p` with the normal `n`, whose direction in voxels FreeSurfer takes for `u`; whether the lattice holds for it.
    pub fn begin(&mut self, p: &[f32; 3], n: &[f32; 3], u: &[f64; 3]) -> bool {
        self.value.begin();
        self.smooth.begin();
        self.have = 0;
        let mut aside = 0f64;
        for k in 0..3 {
            let m = &self.lattice.way[k];
            let (p, n) = (p.map(f64::from), n.map(f64::from));
            let q = ((m[0] * p[0] + m[1] * p[1]) + m[2] * p[2]) + m[3];
            let d = (m[0] * n[0] + m[1] * n[1]) + m[2] * n[2];
            if !(p[k].abs() < 115.0 && q > 0.0 && q < 240.0 && u[k].abs() < 1.1) {
                return false;
            }
            let whole = q.floor();
            self.ray.base[k] = whole as i32;
            self.ray.from[k] = (q - whole) as f32;
            self.ray.along[k] = u[k] as f32;
            aside += (u[k] - d).abs();
        }
        // (a slope's points lie along the ray from a point on the normal: what is between the two directions counts for that way alone)
        self.bound = 3.0 * self.lattice.steepest * ROUNDED + SINGLE;
        self.more = self.lattice.steepest * aside;
        aside < 1e-3
    }

    /// The place of a point `t` mm outwards, and how far FreeSurfer's sample there may be from the lattice's.
    #[inline(always)]
    fn place(&self, t: f64) -> Option<(i32, f64)> {
        let i = (t * (1.0 / STEP) + 1024.5) as i32 - 1024;
        let off = (t - f64::from(i) * STEP).abs();
        let bound = self.bound + self.more * t.abs() + 3.0 * self.lattice.steepest * off;
        (off < 1e-5).then_some((i + MIDDLE, bound))
    }

    /// The volume `t` mm outwards.
    #[inline(always)]
    pub fn value(&mut self, t: f64) -> Option<About> {
        let (i, bound) = self.place(t)?;
        let known = (self.value.low..=self.value.high).contains(&i);
        if !known && !self.value.need(self.volume, &self.ray, i, i) {
            return None;
        }
        Some((f64::from(self.value.at(i)), bound))
    }

    /// The smoothed slope `t` mm outwards.
    #[inline(always)]
    pub fn slope(&mut self, t: f64) -> Option<About> {
        let (i, bound) = self.place(t)?;
        if !(0..PLACES as i32).contains(&i) {
            return None;
        }
        let i = i as usize;
        if self.have >> (i / LANES) & 1 == 0 && !self.fill_slopes(i / LANES) {
            return None;
        }
        Some((
            f64::from(self.slope[i / LANES][i % LANES]),
            2.0 * bound * self.lattice.over * self.lattice.sum,
        ))
    }

    /// Looks at `n` places 0.1 mm apart from `a` mm outwards on, all at once: what each needs of the search ([`glance`]), and how steeply
    /// the image falls there. How far FreeSurfer's slopes may be from these; `None`: the lattice does not reach.
    pub fn look(
        &mut self,
        a: f64,
        n: usize,
        range: &Range,
        to: &mut [u8],
        steep: &mut [f32],
    ) -> Option<f64> {
        let end = a + 0.1 * n as f64 + 1.2;
        let (Some((i, _)), Some((_, near)), Some((_, far))) = (
            self.place(a),
            self.place(a),
            self.place((end / STEP).round() * STEP),
        ) else {
            return None;
        };
        let last = i + 2 * (n as i32 - 1) + OUTSIDE;
        if n == 0 || !self.value.need(self.volume, &self.ray, i - 2, last) {
            return None;
        }
        wide::run(Look {
            from: &self.value.v,
            first: (i + SPARE) as usize,
            range,
            off: near.max(far) as f32 + 1e-4,
            to: &mut to[..n],
        });
        // the slopes from the first to the last place that wants one, and those beside them
        let wants = |t: &u8| t & (glance::PAST | glance::NO_BORDER) == 0;
        let (Some(first), Some(last)) = (
            to[..n].iter().position(wants),
            to[..n].iter().rposition(wants),
        ) else {
            return Some(0.0);
        };
        let (low, high) = (i + 2 * first as i32 - 2, i + 2 * last as i32 + 2);
        for piece in low as usize / LANES..=high as usize / LANES {
            if self.have >> piece & 1 == 0 && !self.fill_slopes(piece) {
                return None;
            }
        }
        let off = 2.0 * near.max(far) * self.lattice.over * self.lattice.sum + 1e-4;
        let e = 2.0 * off as f32;
        let slopes = &self.slope.as_flattened()[low as usize..=high as usize];
        let beside = slopes.windows(5).step_by(2);
        // (the intensity at the next place, which stands two steps before a slope's window ends)
        let next = &self.value.v[(low + 4 + SPARE) as usize..];
        let dark = range.dark + near.max(far) as f32 + 1e-4;
        let places = to[first..=last].iter_mut().zip(&mut steep[first..=last]);
        for ((to, steep), (s, next)) in places.zip(beside.zip(next.iter().step_by(2))) {
            let (before, here, after) = (s[0].abs(), s[2].abs(), s[4].abs());
            *steep = here;
            let none = (here < before - e) | ((here < after - e) & (*next >= dark));
            *to |= u8::from(none) * glance::NO_PEAK;
        }
        Some(off)
    }

    fn fill_slopes(&mut self, piece: usize) -> bool {
        let reach = self.lattice.reach();
        let first = (piece * LANES) as i32;
        let (track, volume) = match self.slopes {
            Some(g) => (&mut self.smooth, g),
            None => (&mut self.value, self.volume),
        };
        if !track.need(
            volume,
            &self.ray,
            first - reach,
            first + LANES as i32 - 1 + reach,
        ) {
            return false;
        }
        self.slope[piece] = wide::run(Slopes {
            from: &track.v,
            first: (first + SPARE) as usize,
            far: &self.lattice.far[..self.lattice.count],
            over: self.lattice.over as f32,
        });
        self.have |= 1 << piece;
        true
    }
}

/// What a glance at a place tells of it.
pub(crate) mod glance {
    /// The intensity before it is none of the inside: the search passes on.
    pub const PAST: u8 = 1;
    /// Whether it is, is open.
    pub const OPEN: u8 = 2;
    /// Its own or the intensity 1 mm further is none of a border's: no slope is wanted.
    pub const NO_BORDER: u8 = 4;
    /// The image falls no more steeply here than 0.1 mm before or after.
    pub const NO_PEAK: u8 = 8;
}

/// The intensities a glance looks for: before the place, at it, and 1 mm further.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Range {
    pub inner: [f32; 2],
    pub value: [f32; 2],
    pub outside: [f32; 2],
    /// Below this intensity the next place's slope counts as none (the pial surface's rule).
    pub dark: f32,
}

/// The lattice's steps in 1 mm.
const OUTSIDE: i32 = 20;

/// A glance at places two steps apart.
struct Look<'a> {
    from: &'a [f32],
    first: usize,
    range: &'a Range,
    /// How far FreeSurfer's numbers may be from these.
    off: f32,
    to: &'a mut [u8],
}

impl Kernel for Look<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Range {
            inner,
            value,
            outside,
            ..
        } = *self.range;
        let e = self.off;
        let n = self.to.len();
        let at = |by: usize| &self.from[self.first + by - 2..][..2 * n];
        let (a, b, c) = (at(0), at(2), at(2 + OUTSIDE as usize));
        let pairs = a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0);
        for (to, ((a, b), c)) in self.to.iter_mut().zip(pairs.zip(c.as_chunks::<2>().0)) {
            let (a, b, c) = (a[0], b[0], c[0]);
            let past = (a < inner[0] - e) | (a > inner[1] + e);
            let open = !past & !((a > inner[0] + e) & (a < inner[1] - e));
            let none = (b < value[0] - e)
                | (b > value[1] + e)
                | (c < outside[0] - e)
                | (c > outside[1] + e);
            *to = u8::from(past) * glance::PAST
                + u8::from(open) * glance::OPEN
                + u8::from(none) * glance::NO_BORDER;
        }
    }
}

/// Sixteen slopes from the samples, from place `first` on.
struct Slopes<'a> {
    from: &'a [f32],
    first: usize,
    far: &'a [(i32, f32)],
    over: f32,
}

impl Kernel for Slopes<'_> {
    type Out = [f32; LANES];
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [f32; LANES] {
        let mut sum = [0f32; LANES];
        for &(far, w) in self.far {
            let far = far as usize;
            let (Some(up), Some(down)) = (
                self.from[self.first + far..].first_chunk::<LANES>(),
                self.from[self.first - far..].first_chunk::<LANES>(),
            ) else {
                continue;
            };
            for l in 0..LANES {
                sum[l] += w * (up[l] - down[l]);
            }
        }
        for s in &mut sum {
            *s *= self.over;
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines along the planes between the voxels, a little below, on and above them: every walk ends, with the volume's own values.
    #[test]
    fn along_the_planes() {
        let size = [24usize; 3];
        let voxels = (0..size.iter().product::<usize>())
            .map(|i| (i * 7919 % 251) as u8)
            .collect();
        let g = Grid {
            size,
            voxels,
            outside: 0.0,
        };
        let offs = [-3e-6f32, -1e-9, 0.0, 1e-9, 3e-6];
        let slants = [-1e-4f32, -1e-6, -1e-9, 0.0, 1e-9, 1e-6, 1e-4];
        let mut walks = 0;
        for axis in 0..3 {
            for way in [-1.0f32, 1.0] {
                for (a, b) in offs.iter().flat_map(|a| offs.iter().map(move |b| (*a, *b))) {
                    for slant in slants {
                        let (mut from, mut along) = ([a, a, a], [slant; 3]);
                        from[(axis + 1) % 3] = b;
                        along[axis] = way;
                        let ray = Ray {
                            base: [12; 3],
                            from,
                            along,
                        };
                        let mut track = Track::new();
                        track.begin();
                        let reach = 6 * 20;
                        assert!(track.need(&g, &ray, MIDDLE - reach, MIDDLE + reach));
                        for i in -reach..=reach {
                            let t = f64::from(i) * STEP;
                            let q = [0, 1, 2]
                                .map(|k| 12.0 + f64::from(from[k]) + f64::from(along[k]) * t);
                            let (is, want) = (f64::from(track.at(MIDDLE + i)), g.at(q));
                            assert!(
                                (is - want).abs() < 0.02,
                                "{from:?} {along:?} {i}: {is} {want}"
                            );
                        }
                        walks += 1;
                    }
                }
            }
        }
        assert_eq!(walks, 3 * 2 * 25 * 7);
    }
}
