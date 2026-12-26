// SPDX-License-Identifier: Apache-2.0
//! The energy of a movement of the sphere, its slope and the matrix of a Gauss-Newton step.
//!
//! The unknowns are the positions `y` (unit vectors) of a regular mesh's vertices; `x` are the
//! mesh's own. With `J` the ratio of a triangle's area after to before (from the triple product of
//! its corners, so below 0 for a triangle turned over) and `Q` the sum of the squares of its two
//! stretches (from the squares of its edges, the cotangents its weights), the price of a triangle is
//!
//! `shape (Q / 2J - 1) + area ((J + 1/J) / 2 - 1)`:
//!
//! 0 for a triangle that only turned, the same for a stretch and its reverse, infinite at `J = 0`.
//! The price of the movement is the mean over the sphere; a map's part is half the mean square
//! of the difference between the person's and the reference's after the best straight line (both of
//! spread 1, so half of 1 minus the square of their correlation), times the map's importance.

use rayon::prelude::*;

use crate::icosphere::{Icosphere, Level};
use crate::maps::{Field, LevelMap};
use crate::vec3::{V3, add, cross, dot, frame, scale, sub};
use crate::{PIECE, fill, sum};

/// The prices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    /// Of a change of shape.
    pub shape: f64,
    /// Of a change of area.
    pub area: f64,
    /// How much faster than their size large changes cost: the price `w` of a triangle becomes
    /// `w + steep w^2`.
    pub steep: f64,
}

/// What a triangle needs to know of itself before the movement.
#[derive(Clone, Copy, Debug)]
struct Rest {
    /// Of each corner's opposite edge: `Q` is the sum of these times the edges' squares.
    edge: [f64; 3],
    /// 1 over its corners' triple product.
    volume: f64,
    /// Its share of the sphere's area.
    share: f64,
}

/// A 2 by 2 block, row by row.
pub type Block = [f64; 4];

/// A step's linear system: one row of blocks for each vertex (itself, then its neighbours in the
/// ring's order), and the right-hand side.
#[derive(Default)]
pub struct System {
    pub own: Vec<Block>,
    pub off: Vec<[Block; 6]>,
    pub slope: Vec<[f64; 2]>,
    /// Each vertex's two directions along the sphere, that its two numbers count along.
    pub frames: Vec<[V3; 2]>,
}

/// The parts of an energy.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parts {
    /// The maps' part: half of the mean square difference after the straight line, each map's
    /// times its importance.
    pub maps: f64,
    /// The movement's price.
    pub price: f64,
    /// Each map's correlation with the reference's.
    pub correlations: Vec<f64>,
}

impl Parts {
    /// The energy.
    pub fn total(&self) -> f64 {
        self.maps + self.price
    }
}

/// One map: the person's (mean 0, spread 1 under `weight`) and the reference's.
struct Pair<'a> {
    person: Vec<f64>,
    /// Each vertex's weight; they add up to 1.
    weight: Vec<f64>,
    importance: f64,
    reference: &'a Field,
}

/// The energy of one level.
pub struct Energy<'a> {
    ico: &'a Icosphere,
    level: &'a Level,
    rest: Vec<Rest>,
    maps: Vec<Pair<'a>>,
    price: Price,
}

/// What a map gives at one place of the vertices: the straight line and what it leaves.
struct Fit {
    gain: f64,
    offset: f64,
    maps: f64,
    correlation: f64,
}

impl<'a> Energy<'a> {
    /// The energy of `level`, with each map's person's side, reference and importance. `slack`: how well each
    /// vertex is known (0 to 1), and how much of its price a triangle costs where it is not known at all (1: as
    /// much as elsewhere). `sides`: the triangles before the movement as the cortex measures them
    /// ([`crate::metric::sides`]).
    pub fn new(
        ico: &'a Icosphere,
        level: usize,
        maps: &[(&LevelMap, &'a Field, f64)],
        price: Price,
        slack: Option<(&[f64], f64)>,
        sides: Option<&[[f64; 3]]>,
    ) -> Energy<'a> {
        let l = &ico.levels[level];
        let mut area = vec![0.0; l.faces.len()];
        fill(&mut area, |f| {
            let [a, b, c] = l.faces[f].map(|v| ico.points[v as usize]);
            let n = cross(sub(b, a), sub(c, a));
            0.5 * dot(n, n).sqrt()
        });
        let [whole] = sum(area.len(), |f| [area[f]]);
        let blank = Rest {
            edge: [0.0; 3],
            volume: 0.0,
            share: 0.0,
        };
        let mut rest = vec![blank; l.faces.len()];
        fill(&mut rest, |f| {
            let p = l.faces[f].map(|v| ico.points[v as usize]);
            let volume = 1.0 / dot(p[0], cross(p[1], p[2]));
            let share = area[f] / whole;
            if let Some(sides) = sides {
                // the triangle as the cortex measures it: from the lengths of two sides, their product
                let [a, b, c] = sides[f];
                let four = a * c - b * b;
                let edge = [b / four, (a - b) / four, (c - b) / four];
                let volume = volume * 2.0 * area[f] / four.sqrt();
                return Rest {
                    edge,
                    volume,
                    share,
                };
            }
            // the cotangent of a corner's angle over twice the area
            let edge = std::array::from_fn(|k| {
                let (u, v) = (sub(p[(k + 1) % 3], p[k]), sub(p[(k + 2) % 3], p[k]));
                dot(u, v) / (2.0 * area[f]) / (2.0 * area[f])
            });
            Rest {
                edge,
                volume,
                share,
            }
        });
        if let Some((known, slack)) = slack {
            for (r, face) in rest.iter_mut().zip(&l.faces) {
                let known = face.map(|v| known[v as usize]);
                r.share *= slack + (1.0 - slack) * (known[0] + known[1] + known[2]) / 3.0;
            }
        }
        let maps = maps
            .iter()
            .map(|&(person, reference, importance)| {
                // a vertex counts by a third of its triangles' areas and by its map's weight
                let mut weight = vec![0.0; l.vertices];
                fill(&mut weight, |v| {
                    let around = l.around[v].iter().filter(|s| s.0 != u32::MAX);
                    person.weight[v] * around.map(|s| area[s.0 as usize]).sum::<f64>()
                });
                let [w] = sum(weight.len(), |i| [weight[i]]);
                weight.iter_mut().for_each(|v| *v /= w.max(1e-300));
                let [mean, square] = sum(weight.len(), |i| {
                    let v = person.value[i];
                    [weight[i] * v, weight[i] * v * v]
                });
                let spread = (square - mean * mean).max(1e-300).sqrt();
                Pair {
                    person: person.value.iter().map(|v| (v - mean) / spread).collect(),
                    weight,
                    importance,
                    reference,
                }
            })
            .collect();
        Energy {
            ico,
            level: l,
            rest,
            maps,
            price,
        }
    }

    pub fn vertices(&self) -> usize {
        self.level.vertices
    }

    /// The straight line from the reference's values `t` to the person's, and what it leaves.
    fn fit(map: &Pair, t: &[[f64; 4]]) -> Fit {
        let [m, s, c] = sum(t.len(), |i| {
            let (w, t, p) = (map.weight[i], t[i][0], map.person[i]);
            [w * t, w * t * t, w * t * p]
        });
        let variance = (s - m * m).max(1e-300);
        // the person's map has mean 0 and spread 1
        let correlation = c / variance.sqrt();
        // a reference that runs against the person's map is not turned around
        let gain = (c / variance).max(0.0);
        Fit {
            gain,
            offset: -gain * m,
            maps: 0.5 * (1.0 - 2.0 * gain * c + gain * gain * variance),
            correlation,
        }
    }

    /// `J` and `Q` of a triangle.
    #[inline(always)]
    fn stretch(r: &Rest, y: [V3; 3]) -> (f64, f64) {
        let e = [sub(y[2], y[1]), sub(y[0], y[2]), sub(y[1], y[0])];
        let q =
            r.edge[0] * dot(e[0], e[0]) + r.edge[1] * dot(e[1], e[1]) + r.edge[2] * dot(e[2], e[2]);
        (dot(y[0], cross(y[1], y[2])) * r.volume, q)
    }

    /// A triangle's price before `steep`, infinite when it is turned over.
    #[inline(always)]
    fn cost(&self, j: f64, q: f64) -> f64 {
        if j <= 0.0 {
            return f64::INFINITY;
        }
        self.price.shape * (0.5 * q / j - 1.0) + self.price.area * (0.5 * (j + 1.0 / j) - 1.0)
    }

    /// The movement's price alone.
    pub fn price(&self, y: &[V3]) -> f64 {
        let [e] = sum(self.rest.len(), |f| {
            let r = &self.rest[f];
            let (j, q) = Self::stretch(r, self.level.faces[f].map(|v| y[v as usize]));
            let w = self.cost(j, q);
            [r.share * (w + self.price.steep * w * w)]
        });
        e
    }

    /// The energy at `y`; `read` holds each reference's values and slopes there afterwards.
    pub fn at(&self, y: &[V3], read: &mut Vec<Vec<[f64; 4]>>) -> Parts {
        let price = self.price(y);
        if !price.is_finite() {
            return Parts {
                price,
                ..Parts::default()
            };
        }
        let mut parts = Parts {
            price,
            ..Parts::default()
        };
        read.resize_with(self.maps.len(), Vec::new);
        for (map, read) in self.maps.iter().zip(read) {
            read.resize(y.len(), [0.0; 4]);
            fill(read, |i| {
                let (t, g) = map.reference.at(self.ico, y[i]);
                [t, g[0], g[1], g[2]]
            });
            let fit = Self::fit(map, read);
            parts.maps += map.importance * fit.maps;
            // (two equal maps may end a rounding beyond 1)
            parts.correlations.push(fit.correlation.clamp(-1.0, 1.0));
        }
        parts
    }

    /// The system of a step at `y`, from the references' values and slopes there (`read`, as
    /// [`Energy::at`] leaves them).
    ///
    /// The shape's part of the matrix is the exact second derivative of `Q - 2J` (a square: the
    /// part of a triangle's deformation that is no turn and no growth) at the present `1/J`; the
    /// area's that of `cosh` of the logarithm of `J` with the logarithm taken as linear; the maps'
    /// that of the square with the map taken as linear. All three are never negative.
    pub fn system(&self, y: &[V3], read: &[Vec<[f64; 4]>], out: &mut System) {
        let n = self.level.vertices;
        out.frames.resize(n, [[0.0; 3]; 2]);
        fill(&mut out.frames, |i| frame(y[i]));
        let fits: Vec<Fit> = self
            .maps
            .iter()
            .zip(read)
            .map(|(map, read)| Self::fit(map, read))
            .collect();
        out.own.resize(n, [0.0; 4]);
        out.off.resize(n, [[0.0; 4]; 6]);
        out.slope.resize(n, [0.0; 2]);
        let frames = &out.frames;
        // each vertex gathers from its triangles
        out.own
            .par_chunks_mut(PIECE)
            .zip(out.off.par_chunks_mut(PIECE))
            .zip(out.slope.par_chunks_mut(PIECE))
            .enumerate()
            .for_each(|(piece, ((own, off), slope))| {
                for k in 0..own.len() {
                    let i = piece * PIECE + k;
                    self.row(i, y, frames, &mut own[k], &mut off[k], &mut slope[k]);
                    for ((map, fit), read) in self.maps.iter().zip(&fits).zip(read) {
                        let [t, gx, gy, gz] = read[i];
                        let g = [gx, gy, gz];
                        let g = [dot(g, frames[i][0]), dot(g, frames[i][1])];
                        let left = fit.gain * t + fit.offset - map.person[i];
                        let w = map.importance * map.weight[i] * fit.gain;
                        let (a, b) = (w * left, w * fit.gain);
                        slope[k][0] += a * g[0];
                        slope[k][1] += a * g[1];
                        own[k][0] += b * g[0] * g[0];
                        own[k][1] += b * g[0] * g[1];
                        own[k][2] += b * g[0] * g[1];
                        own[k][3] += b * g[1] * g[1];
                    }
                }
            });
    }

    /// The movement's part of vertex `i`'s row.
    #[inline]
    fn row(
        &self,
        i: usize,
        y: &[V3],
        frames: &[[V3; 2]],
        own: &mut Block,
        off: &mut [Block; 6],
        slope: &mut [f64; 2],
    ) {
        *own = [0.0; 4];
        *off = [[0.0; 4]; 6];
        *slope = [0.0; 2];
        let around = &self.level.around[i];
        let sides = if around[5].0 == u32::MAX { 5 } else { 6 };
        let [t0, t1] = frames[i];
        for (s, &(f, c)) in around[..sides].iter().enumerate() {
            let r = &self.rest[f as usize];
            let c = c as usize;
            // this vertex a, then b (neighbour s) and c (neighbour s + 1), counterclockwise
            let v = self.level.faces[f as usize];
            let (vb, vc) = (v[(c + 1) % 3] as usize, v[(c + 2) % 3] as usize);
            let (a, b, d) = (y[i], y[vb], y[vc]);
            let (wa, wb, wc) = (r.edge[c], r.edge[(c + 1) % 3], r.edge[(c + 2) % 3]);
            let (ab, ac, bc) = (sub(a, b), sub(a, d), sub(d, b));
            let q = wa * dot(bc, bc) + wb * dot(ac, ac) + wc * dot(ab, ab);
            let nb = cross(b, d);
            let j = dot(a, nb) * r.volume;
            let inverse = 1.0 / j;
            let w = self.price.shape * (0.5 * q * inverse - 1.0)
                + self.price.area * (0.5 * (j + inverse) - 1.0);
            // the slope of w + steep w^2, times the triangle's share
            let outer = r.share * (1.0 + 2.0 * self.price.steep * w);
            let by_q = outer * self.price.shape * 0.5 * inverse;
            let by_j = outer
                * (0.5 * self.price.area * (1.0 - inverse * inverse)
                    - 0.5 * self.price.shape * q * inverse * inverse);
            // the slopes of Q and J at a, then (below) at b and d
            let qa = scale(add(scale(ab, wc), scale(ac, wb)), 2.0);
            let ja = scale(nb, r.volume);
            let along = |g: V3| [dot(g, t0), dot(g, t1)];
            let (qa2, ja2) = (along(qa), along(ja));
            slope[0] += by_q * qa2[0] + by_j * ja2[0];
            slope[1] += by_q * qa2[1] + by_j * ja2[1];
            // the matrix: shape
            let h = by_q;
            let area = outer * self.price.area * 0.5 * (j + inverse) * inverse * inverse;
            // the sphere's own curvature takes the slope's outward part off the diagonal
            let round = 2.0 * (wb + wc) - (wc * dot(ab, ab) + wb * dot(ac, ac)) + 2.0 * j;
            own[0] += h * round + area * ja2[0] * ja2[0];
            own[1] += area * ja2[0] * ja2[1];
            own[2] += area * ja2[0] * ja2[1];
            own[3] += h * round + area * ja2[1] * ja2[1];
            let jb = scale(cross(d, a), r.volume);
            let jd = scale(cross(a, b), r.volume);
            let qb = scale(sub(scale(bc, -wa), scale(ab, wc)), 2.0);
            let qd = scale(sub(scale(bc, wa), scale(ac, wb)), 2.0);
            // where large changes cost more than their size: the square of the price's own slope
            let extra = 2.0 * r.share * self.price.steep;
            let (kq, kj) = (by_q / outer, by_j / outer);
            let own_slope = [kq * qa2[0] + kj * ja2[0], kq * qa2[1] + kj * ja2[1]];
            own[0] += extra * own_slope[0] * own_slope[0];
            own[1] += extra * own_slope[0] * own_slope[1];
            own[2] += extra * own_slope[0] * own_slope[1];
            own[3] += extra * own_slope[1] * own_slope[1];
            for (at, other, w, turn, g, gq) in [
                (s, vb, wc, scale(d, -1.0), jb, qb),
                ((s + 1) % sides, vc, wb, b, jd, qd),
            ] {
                let [u0, u1] = frames[other];
                let g = [dot(g, u0), dot(g, u1)];
                let p = [
                    extra * (kq * dot(gq, u0) + kj * g[0]),
                    extra * (kq * dot(gq, u1) + kj * g[1]),
                ];
                // the second derivative of the triple product a . (b x d) in a and b is
                // t . (u x d), in a and d it is t . (b x u)
                let mixed = |t: V3, u: V3| dot(t, cross(turn, u)) * r.volume;
                let block = &mut off[at];
                let two = -2.0 * w;
                block[0] += h * (two * dot(t0, u0) - 2.0 * mixed(t0, u0))
                    + area * ja2[0] * g[0]
                    + own_slope[0] * p[0];
                block[1] += h * (two * dot(t0, u1) - 2.0 * mixed(t0, u1))
                    + area * ja2[0] * g[1]
                    + own_slope[0] * p[1];
                block[2] += h * (two * dot(t1, u0) - 2.0 * mixed(t1, u0))
                    + area * ja2[1] * g[0]
                    + own_slope[1] * p[0];
                block[3] += h * (two * dot(t1, u1) - 2.0 * mixed(t1, u1))
                    + area * ja2[1] * g[1]
                    + own_slope[1] * p[1];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vec3::unit;

    struct Case {
        ico: Icosphere,
        person: LevelMap,
        field: Field,
        y: Vec<V3>,
    }

    fn random(z: &mut u64) -> f64 {
        *z = z
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*z >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    /// A mesh moved unevenly, far from folding, and two smooth maps.
    fn case(level: usize, uneven: f64) -> Case {
        let ico = Icosphere::new(level);
        let map = |p: V3| p[0] * p[1] + 2.0 * p[2] * p[2] * p[0] - p[1];
        let other = |p: V3| 0.7 * p[0] * p[1] + 1.5 * p[2] * p[0] - 0.4 * p[1] + p[2];
        let mut z = 99;
        let y = ico
            .points
            .iter()
            .map(|&p| {
                let q = [
                    p[0] + 0.2 * p[1] * p[2] + uneven * random(&mut z),
                    p[1] - 0.15 * p[0] * p[0] + uneven * random(&mut z),
                    p[2] + 0.1 * p[1] + uneven * random(&mut z),
                ];
                unit(q)
            })
            .collect();
        let person = LevelMap {
            value: ico.points.iter().map(|&p| map(p)).collect(),
            weight: (0..ico.points.len())
                .map(|i| 0.5 + 0.5 * ((i % 3) as f64) / 2.0)
                .collect(),
        };
        let value: Vec<f64> = ico.points.iter().map(|&p| other(p)).collect();
        Case {
            field: Field::new(&ico, level, &value),
            person,
            y,
            ico,
        }
    }

    fn moved(y: &[V3], frames: &[[V3; 2]], step: &[[f64; 2]], by: f64) -> Vec<V3> {
        (0..y.len())
            .map(|i| {
                let [a, b] = frames[i];
                unit(add(
                    y[i],
                    add(scale(a, by * step[i][0]), scale(b, by * step[i][1])),
                ))
            })
            .collect()
    }

    const PRICE: Price = Price {
        shape: 0.3,
        area: 0.7,
        steep: 0.6,
    };

    #[test]
    fn a_turn_costs_nothing_and_a_fold_everything() {
        let c = case(3, 0.0);
        let e = Energy::new(
            &c.ico,
            3,
            &[(&c.person, &c.field, 0.8)],
            PRICE,
            Some((&c.person.weight, 0.4)),
            None,
        );
        let turned: Vec<V3> = c
            .ico
            .points
            .iter()
            .map(|p| [0.6 * p[0] - 0.8 * p[1], 0.8 * p[0] + 0.6 * p[1], p[2]])
            .collect();
        assert!(e.price(&turned).abs() < 1e-13);
        assert!(e.price(&c.y) > 1e-3);
        let mut folded = c.y.clone();
        let ring = c.ico.levels[3].ring[100];
        let over = folded[ring[0] as usize];
        folded[100] = unit(sub(scale(over, 3.0), scale(folded[100], 2.0)));
        assert_eq!(e.price(&folded), f64::INFINITY);
    }

    /// The slope is the energy's own (measured by small steps), and the matrix, where the price is
    /// the whole energy and the movement small, its second derivative.
    #[test]
    fn the_slope_and_the_matrix_are_the_energys() {
        let c = case(3, 0.02);
        let e = Energy::new(
            &c.ico,
            3,
            &[(&c.person, &c.field, 0.8)],
            PRICE,
            Some((&c.person.weight, 0.4)),
            None,
        );
        let n = c.y.len();
        let mut read = Vec::new();
        let mut system = System::default();
        e.at(&c.y, &mut read);
        e.system(&c.y, &read, &mut system);
        let mut z = 5;
        for _ in 0..5 {
            let step: Vec<[f64; 2]> = (0..n).map(|_| [random(&mut z), random(&mut z)]).collect();
            let h = 1e-6;
            let price = |by: f64| e.price(&moved(&c.y, &system.frames, &step, by));
            let mut scratch = read.clone();
            let mut all = |by: f64| {
                e.at(&moved(&c.y, &system.frames, &step, by), &mut scratch)
                    .total()
            };
            let along: f64 = (0..n)
                .map(|i| system.slope[i][0] * step[i][0] + system.slope[i][1] * step[i][1])
                .sum();
            let measured = (all(h) - all(-h)) / (2.0 * h);
            // the maps' slope is read between the vertices, not that of the value read
            assert!(
                (along - measured).abs() < 0.02 * measured.abs(),
                "{along} {measured}"
            );
            assert!(price(h).is_finite());
        }
        // near rest, the price alone (no map): the matrix is the second derivative
        let flat = LevelMap {
            value: vec![0.0; n],
            weight: vec![1.0; n],
        };
        let e = Energy::new(
            &c.ico,
            3,
            &[(&flat, &c.field, 1.0)],
            PRICE,
            Some((&c.person.weight, 0.4)),
            None,
        );
        let still: Vec<V3> = c.ico.points.clone();
        e.at(&still, &mut read);
        read[0].iter_mut().for_each(|r| *r = [0.0; 4]);
        e.system(&still, &read, &mut system);
        for _ in 0..3 {
            let step: Vec<[f64; 2]> = (0..n).map(|_| [random(&mut z), random(&mut z)]).collect();
            let h = 1e-5;
            let price = |by: f64| e.price(&moved(&still, &system.frames, &step, by));
            let second = (price(h) - 2.0 * price(0.0) + price(-h)) / (h * h);
            let ring = &c.ico.levels[3].ring;
            let mut twice = 0.0;
            for i in 0..n {
                let s = step[i];
                let b = system.own[i];
                twice += s[0] * (b[0] * s[0] + b[1] * s[1]) + s[1] * (b[2] * s[0] + b[3] * s[1]);
                for (b, &j) in system.off[i].iter().zip(&ring[i]) {
                    let t = step[j as usize];
                    twice +=
                        s[0] * (b[0] * t[0] + b[1] * t[1]) + s[1] * (b[2] * t[0] + b[3] * t[1]);
                }
            }
            assert!((second - twice).abs() < 5e-3 * second, "{second} {twice}");
        }
    }

    #[test]
    fn the_matrix_is_symmetric_and_never_negative() {
        let c = case(3, 0.04);
        let e = Energy::new(
            &c.ico,
            3,
            &[(&c.person, &c.field, 0.8)],
            PRICE,
            Some((&c.person.weight, 0.4)),
            None,
        );
        let n = c.y.len();
        let mut read = Vec::new();
        let mut system = System::default();
        assert!(e.at(&c.y, &mut read).price.is_finite());
        e.system(&c.y, &read, &mut system);
        let ring = &c.ico.levels[3].ring;
        for i in 0..n {
            for (k, &j) in ring[i].iter().enumerate() {
                let j = j as usize;
                if j == i {
                    assert_eq!(system.off[i][k], [0.0; 4]);
                    continue;
                }
                let back = ring[j].iter().position(|&v| v as usize == i).unwrap();
                let (a, b) = (system.off[i][k], system.off[j][back]);
                for (x, y) in [(a[0], b[0]), (a[1], b[2]), (a[2], b[1]), (a[3], b[3])] {
                    assert!((x - y).abs() < 1e-12, "{a:?} {b:?}");
                }
            }
        }
        let mut z = 3;
        for _ in 0..50 {
            let s: Vec<[f64; 2]> = (0..n).map(|_| [random(&mut z), random(&mut z)]).collect();
            let mut form = 0.0;
            for i in 0..n {
                let b = system.own[i];
                form += s[i][0] * (b[0] * s[i][0] + b[1] * s[i][1])
                    + s[i][1] * (b[2] * s[i][0] + b[3] * s[i][1]);
                for (b, &j) in system.off[i].iter().zip(&ring[i]) {
                    let t = s[j as usize];
                    form += s[i][0] * (b[0] * t[0] + b[1] * t[1])
                        + s[i][1] * (b[2] * t[0] + b[3] * t[1]);
                }
            }
            assert!(form > 0.0);
        }
    }
}
