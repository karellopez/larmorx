// SPDX-License-Identifier: Apache-2.0
//! The rotation that lays a person's map over the reference's best: every rotation of a grid
//! tried on a coarse mesh, the best few then improved by Gauss-Newton steps.

use rayon::prelude::*;

use crate::icosphere::Icosphere;
use crate::maps::{Field, LevelMap};
use crate::vec3::{V3, cross, dot};

/// A rotation's matrix, row by row.
pub type Matrix = [V3; 3];

/// `m` applied to `p`.
#[inline(always)]
pub fn turn(m: &Matrix, p: V3) -> V3 {
    [dot(m[0], p), dot(m[1], p), dot(m[2], p)]
}

/// The rotation about the vector `v` (its length is the tangent of a quarter of the angle: the
/// modified Rodrigues parameters, which need no sine or cosine).
pub fn matrix(v: V3) -> Matrix {
    // the quaternion ((1 - v^2), 2 v) / (1 + v^2)
    let s = dot(v, v);
    let (w, k) = ((1.0 - s) / (1.0 + s), 2.0 / (1.0 + s));
    let [x, y, z] = [v[0] * k, v[1] * k, v[2] * k];
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - w * z),
            2.0 * (x * z + w * y),
        ],
        [
            2.0 * (x * y + w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
        ],
        [
            2.0 * (x * z - w * y),
            2.0 * (y * z + w * x),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j])
    })
}

/// The sums the correlation needs, and with `STEPS` those of a Gauss-Newton step.
struct Sums {
    correlation: f64,
    step: Option<V3>,
}

/// The maps' correlation after the rotation `m`, on `level`'s vertices.
fn score(ico: &Icosphere, person: &LevelMap, reference: &Field, m: &Matrix, step: bool) -> Sums {
    let n = person.value.len();
    let mut s = [0.0; 6];
    let mut read = Vec::with_capacity(if step { n } else { 0 });
    for i in 0..n {
        let y = turn(m, ico.points[i]);
        let (t, g) = reference.at(ico, y);
        let (w, p) = (person.weight[i], person.value[i]);
        let add = [w, w * t, w * p, w * t * t, w * p * p, w * t * p];
        (0..6).for_each(|k| s[k] += add[k]);
        if step {
            // turning by a small vector o moves y by o x y: the map changes by o . (y x g)
            read.push((t, cross(y, g)));
        }
    }
    let w = s[0].max(1e-300);
    let (mt, mp) = (s[1] / w, s[2] / w);
    let (vt, vp, c) = (s[3] / w - mt * mt, s[4] / w - mp * mp, s[5] / w - mt * mp);
    let correlation = c / (vt * vp).max(1e-300).sqrt();
    if !step || c <= 0.0 {
        return Sums {
            correlation,
            step: None,
        };
    }
    let gain = c / vt;
    let mut a = [[0.0; 3]; 3];
    let mut b = [0.0; 3];
    for (i, (t, g)) in read.into_iter().enumerate() {
        let w = person.weight[i];
        let left = gain * (t - mt) - (person.value[i] - mp);
        for r in 0..3 {
            b[r] -= w * left * gain * g[r];
            for q in 0..3 {
                a[r][q] += w * gain * gain * g[r] * g[q];
            }
        }
    }
    // Cramer's rule on the 3 by 3 system
    let d = dot(a[0], cross(a[1], a[2]));
    let step = (d > 0.0).then(|| {
        let columns = [cross(a[1], a[2]), cross(a[2], a[0]), cross(a[0], a[1])];
        std::array::from_fn(|k| {
            (columns[0][k] * b[0] + columns[1][k] * b[1] + columns[2][k] * b[2]) / d
        })
    });
    Sums { correlation, step }
}

/// How to search.
#[derive(Clone, Debug, PartialEq)]
pub struct Search {
    /// No rotation is farther than this from one that is tried (degrees).
    pub within: f64,
    /// How many different rotations to give back at most. 0: the sphere as it arrives lies near
    /// its place already, and only the rotations around it are tried.
    pub starts: usize,
    /// The mesh each of them is judged on: by the energy a movement from it comes to there, in at
    /// most this many steps.
    pub level: usize,
    pub steps: usize,
    /// Around the one judged best twelve more starts at each of these distances from it (degrees),
    /// in the directions of an icosahedron's corners.
    pub around: Vec<f64>,
}

/// What a search found.
#[derive(Clone, Debug)]
pub struct Found {
    /// The rotations, the best first, and the maps' correlation with each.
    pub starts: Vec<(Matrix, f64)>,
    /// The best correlation of the coarse grid, and the best one with the sign of one of the two
    /// maps turned.
    pub grid: (f64, f64),
}

/// One plus twice the cosine of the angle between two rotations: larger is nearer.
fn nearness(a: &Matrix, b: &Matrix) -> f64 {
    dot(a[0], b[0]) + dot(a[1], b[1]) + dot(a[2], b[2])
}

/// [`nearness`] of two rotations `degrees` apart.
fn apart(degrees: f64) -> f64 {
    1.0 + 2.0 * larmorx_core::math::cos(degrees.to_radians())
}

/// Whether two rotations are less than `degrees` apart.
pub fn within(a: &Matrix, b: &Matrix, degrees: f64) -> bool {
    nearness(a, b) > apart(degrees)
}

/// Rotations so that every rotation is one of them after one of the mesh's own sixty
/// (`symmetries`), but for at most about `within` degrees: a body-centred cubic lattice of
/// rotation vectors, those that no symmetry brings nearer to the identity.
fn cell(symmetries: &[(Matrix, Vec<u32>)], within: f64) -> Vec<Matrix> {
    // no point is farther than sqrt(5) / 4 of the lattice's step from one of its own
    let half = within * 2.0 / 5.0f64.sqrt();
    let identity = matrix([0.0; 3]);
    // the cell's corners are 44.5 degrees from the identity; a third of `within` over its border,
    // so that nothing is left out between two cells (the border's points are 36 degrees and more
    // away, where one degree further changes the two nearnesses by twice its sine, one up and one
    // down)
    let reach = 44.5 + within / 3.0;
    let over = 4.0 * larmorx_core::math::sin(36.0f64.to_radians()) * (within / 3.0).to_radians();
    let steps = (reach / half).ceil() as i32;
    let mut out = Vec::new();
    for x in -steps..=steps {
        for y in -steps..=steps {
            for z in -steps..=steps {
                let v = [x, y, z];
                if v.iter().any(|c| (c - x).rem_euclid(2) != 0) {
                    continue;
                }
                let v = v.map(f64::from);
                let n = dot(v, v).sqrt();
                let angle = n * half;
                if angle > reach {
                    continue;
                }
                let size = larmorx_core::math::tan(angle.to_radians() / 4.0) / n.max(1.0);
                let m = matrix(v.map(|v| v * size));
                let own = nearness(&m, &identity) + over;
                if symmetries
                    .iter()
                    .all(|h| nearness(&times(&m, &h.0), &identity) <= own)
                {
                    out.push(m);
                }
            }
        }
    }
    out
}

/// `m` and twelve rotations around it at each of the distances `degrees`.
pub fn around(ico: &Icosphere, m: &Matrix, degrees: &[f64]) -> Vec<Matrix> {
    let mut all = vec![*m];
    for d in degrees {
        let size = larmorx_core::math::tan(d.to_radians() / 4.0);
        let corners = ico.points[..12].iter();
        all.extend(corners.map(|p| times(&matrix(p.map(|v| v * size)), m)));
    }
    all
}

/// The rotation nearest to the movement of `from`'s points to `to`: that of the smallest sum of
/// squared distances (the rotation in the polar decomposition of the sum of `to` times `from`, by
/// Newton's steps: Higham, SIAM Journal on Scientific and Statistical Computing 7, 1986). `None`
/// where there is none, or only a mirror image.
pub fn nearest(from: &[V3], to: &[V3]) -> Option<Matrix> {
    let mut m = [[0.0; 3]; 3];
    for (p, q) in from.iter().zip(to) {
        for r in 0..3 {
            for c in 0..3 {
                m[r][c] += q[r] * p[c];
            }
        }
    }
    let size = 3.0 / from.len().max(1) as f64;
    m = m.map(|r| r.map(|v| v * size));
    for _ in 0..50 {
        // the rows' cross products are the inverse's columns times the determinant
        let other = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
        let volume = dot(m[0], other[0]);
        if volume.is_nan() || volume < 1e-9 {
            return None;
        }
        let next: Matrix = std::array::from_fn(|r| {
            std::array::from_fn(|c| 0.5 * (m[r][c] + other[r][c] / volume))
        });
        let moved = (0..9).map(|k| (next[k / 3][k % 3] - m[k / 3][k % 3]).abs());
        let moved = moved.fold(0.0, f64::max);
        m = next;
        if moved < 1e-14 {
            break;
        }
    }
    Some(m)
}

/// `sum(a * b)`, in eight lanes.
#[inline(always)]
fn product(a: &[f64], b: &[f64]) -> f64 {
    let ((a, x), (b, y)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let mut s = [0.0; 8];
    for (a, b) in a.iter().zip(b) {
        for k in 0..8 {
            s[k] += a[k] * b[k];
        }
    }
    let rest = x.iter().zip(y).fold(0.0, |r, (a, b)| r + a * b);
    (s[0] + s[4]) + (s[1] + s[5]) + ((s[2] + s[6]) + (s[3] + s[7])) + rest
}

/// The rotations that lay the maps on each other best, out of all there are.
///
/// Every rotation is tried on the coarse maps, on a grid. The mesh lies on itself in sixty ways, so
/// a rotation after one of these asks for the reference at the same places: one reading serves
/// sixty rotations. The best ones that are not each other's neighbours are improved on the coarse
/// maps and then on the fine ones; of those that end in the same place one is kept.
pub fn search(
    ico: &Icosphere,
    coarse: (&LevelMap, &Field),
    fine: (&LevelMap, &Field),
    how: &Search,
) -> Found {
    let (person, reference) = coarse;
    let n = person.value.len();
    let symmetries = ico.symmetries(reference.level);
    // each symmetry's weights and weighted values, at the vertices it carries them to
    let carried: Vec<[Vec<f64>; 2]> = symmetries
        .iter()
        .map(|(_, to)| {
            let mut out = [vec![0.0; n], vec![0.0; n]];
            for (i, &j) in to.iter().enumerate() {
                out[0][j as usize] = person.weight[i];
                out[1][j as usize] = person.weight[i] * person.value[i];
            }
            out
        })
        .collect();
    let even = person.weight.iter().all(|&w| w == person.weight[0]);
    let [w, p, pp] = (0..n).fold([0.0; 3], |[a, b, c], i| {
        let (w, p) = (person.weight[i], person.value[i]);
        [a + w, b + w * p, c + w * p * p]
    });
    let w = w.max(1e-300);
    let (mean, spread) = (p / w, pp / w - p / w * (p / w));
    let grid = cell(&symmetries, how.within);
    let tried: Vec<(f64, u32, u32)> = grid
        .par_iter()
        .enumerate()
        .flat_map_iter(|(g, m)| {
            let mut read = vec![0.0; n];
            for (r, &p) in read.iter_mut().zip(&ico.points) {
                *r = reference.value(ico, turn(m, p));
            }
            let squares: Vec<f64> = read.iter().map(|t| t * t).collect();
            let moments =
                |weight: &[f64]| (product(weight, &read) / w, product(weight, &squares) / w);
            let whole = moments(&carried[0][0]);
            let scores: Vec<_> = carried
                .iter()
                .enumerate()
                .map(|(h, [weight, value])| {
                    let (t, tt) = if even { whole } else { moments(weight) };
                    let c = product(value, &read) / w - t * mean;
                    let r = c / ((tt - t * t) * spread).max(1e-300).sqrt();
                    (r, g as u32, h as u32)
                })
                .collect();
            scores
        })
        .collect();
    let rotation =
        |&(_, g, h): &(f64, u32, u32)| times(&grid[g as usize], &symmetries[h as usize].0);
    let mut order: Vec<u32> = (0..tried.len() as u32).collect();
    let better = |a: &u32, b: &u32| {
        let (x, y) = (&tried[*a as usize], &tried[*b as usize]);
        y.0.total_cmp(&x.0).then(a.cmp(b))
    };
    // only the best few hundred are looked at
    let most = (64 * how.starts.max(1)).min(order.len() - 1);
    order.select_nth_unstable_by(most, better);
    order[..most].sort_unstable_by(better);
    let mut first: Vec<Matrix> = Vec::new();
    for &i in &order[..most] {
        let m = rotation(&tried[i as usize]);
        if first.len() < how.starts.max(1) && !first.iter().any(|k| within(k, &m, 2.5 * how.within))
        {
            first.push(m);
        }
    }
    let mut refined: Vec<(Matrix, f64)> = first
        .par_iter()
        .map(|m| {
            let (m, _) = refine(ico, person, reference, *m, 12);
            refine(ico, fine.0, fine.1, m, 12)
        })
        .collect();
    refined.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut starts: Vec<(Matrix, f64)> = Vec::new();
    for r in refined {
        if !starts.iter().any(|k| within(&k.0, &r.0, how.within)) {
            starts.push(r);
        }
    }
    let ends = tried
        .iter()
        .fold((-1.0f64, 1.0f64), |(a, b), t| (a.max(t.0), b.min(t.0)));
    Found {
        starts,
        grid: (ends.0, -ends.1),
    }
}

/// `m` improved by at most `most` Gauss-Newton steps, each halved until it helps.
pub fn refine(
    ico: &Icosphere,
    person: &LevelMap,
    reference: &Field,
    m: Matrix,
    most: usize,
) -> (Matrix, f64) {
    let mut now = m;
    let mut s = score(ico, person, reference, &now, true);
    for _ in 0..most {
        let Some(step) = s.step else { break };
        let mut share = 0.25; // of the angle: matrix() takes its quarter
        let mut better = None;
        for _ in 0..6 {
            let next = times(&matrix(step.map(|v| v * share)), &now);
            let t = score(ico, person, reference, &next, true);
            if t.correlation > s.correlation {
                better = Some((next, t));
                break;
            }
            share *= 0.5;
        }
        let Some((next, t)) = better else { break };
        let gained = t.correlation - s.correlation;
        (now, s) = (next, t);
        if gained < 1e-7 {
            break;
        }
    }
    (now, s.correlation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_map_is_turned_back() {
        let ico = Icosphere::new(4);
        let map = |p: V3| p[0] * p[1] + 2.0 * p[2] * p[2] * p[0] - p[1] + 0.5 * p[2] * p[1] * p[1];
        let truth = matrix([0.08, -0.05, 0.11]);
        for i in 0..3 {
            for j in 0..3 {
                let d = dot(truth[i], truth[j]);
                assert!((d - f64::from(u8::from(i == j))).abs() < 1e-14);
            }
        }
        let field = Field::new(
            &ico,
            4,
            &ico.points.iter().map(|&p| map(p)).collect::<Vec<_>>(),
        );
        let person = LevelMap {
            value: ico.points.iter().map(|&p| map(turn(&truth, p))).collect(),
            weight: vec![1.0; ico.points.len()],
        };
        let how = Search {
            within: 7.0,
            starts: 3,
            level: 2,
            steps: 30,
            around: vec![10.0],
        };
        let found = search(&ico, (&person, &field), (&person, &field), &how);
        // (the map with its sign turned agrees less, anywhere)
        assert!(found.grid.0 > found.grid.1 + 0.1, "{:?}", found.grid);
        let moved: Vec<V3> = ico.points.iter().map(|&p| turn(&truth, p)).collect();
        let back = nearest(&ico.points, &moved).unwrap();
        assert!((nearness(&back, &truth) - 3.0).abs() < 1e-12);
        let mirrored: Vec<V3> = ico.points.iter().map(|&[x, y, z]| [-x, y, z]).collect();
        assert!(nearest(&ico.points, &mirrored).is_none());
        let (found, correlation) = found.starts[0];
        assert!(correlation > 0.99999);
        for i in 0..3 {
            for j in 0..3 {
                assert!(
                    (found[i][j] - truth[i][j]).abs() < 1e-3,
                    "{found:?} {truth:?}"
                );
            }
        }
    }

    /// A rotation from four numbers that a seeded generator gives.
    fn any(z: &mut u64) -> Matrix {
        let mut next = || {
            *z = z
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (*z >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        loop {
            let q = [next(), next(), next(), next()];
            let n = q.iter().map(|v| v * v).sum::<f64>();
            if (0.01..1.0).contains(&n) {
                let w = 1.0 + q[0].abs() / n.sqrt();
                return matrix([q[1], q[2], q[3]].map(|v| v / n.sqrt() / w));
            }
        }
    }

    #[test]
    fn no_rotation_is_far_from_the_grid() {
        let ico = Icosphere::new(1);
        let symmetries = ico.symmetries(1);
        for within in [7.0, 12.0] {
            let grid = cell(&symmetries, within);
            // (8 pi^2 of all rotations over what one point of the lattice takes, and the border's)
            let all = 60 * grid.len();
            let step = within.to_radians() * 4.0 / 5.0f64.sqrt();
            let least = 8.0 * std::f64::consts::PI.powi(2) / (step * step * step / 2.0);
            assert!(
                (least..2.0 * least).contains(&(all as f64)),
                "{all} {least}"
            );
            let mut z = 11;
            let mut worst = 3.0f64;
            for _ in 0..300 {
                let m = any(&mut z);
                let near = symmetries.iter().flat_map(|h| {
                    let m = &m;
                    grid.iter().map(move |g| nearness(&times(g, &h.0), m))
                });
                worst = worst.min(near.fold(-1.0, f64::max));
            }
            assert!(worst > apart(1.05 * within), "{within}: {worst}");
        }
    }
}
