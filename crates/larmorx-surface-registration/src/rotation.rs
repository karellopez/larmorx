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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Search {
    /// Rotations of every axis up to this angle (degrees).
    pub reach: f64,
    /// The angle between neighbours of the grid (degrees).
    pub apart: f64,
    /// How many different rotations to give back at most.
    pub starts: usize,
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

/// The rotations that lay the maps on each other best: every rotation of the grid tried on the coarse maps, the best ones improved on the
/// fine ones, those that end within a third of the grid's step of a better one left out.
pub fn search(
    ico: &Icosphere,
    coarse: (&LevelMap, &Field),
    fine: (&LevelMap, &Field),
    how: Search,
) -> Found {
    let tangent = |degrees: f64| larmorx_core::math::tan(degrees.to_radians() / 4.0);
    let steps = (how.reach / how.apart).ceil() as i32;
    let mut grid = Vec::new();
    for x in -steps..=steps {
        for y in -steps..=steps {
            for z in -steps..=steps {
                let v = [x, y, z].map(f64::from);
                let n = dot(v, v).sqrt();
                if n * how.apart <= how.reach {
                    let size = if n > 0.0 {
                        tangent(n * how.apart) / n
                    } else {
                        0.0
                    };
                    grid.push(matrix(v.map(|v| v * size)));
                }
            }
        }
    }
    let mut tried: Vec<(f64, usize)> = grid
        .par_iter()
        .enumerate()
        .map(|(i, m)| (score(ico, coarse.0, coarse.1, m, false).correlation, i))
        .collect();
    tried.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut refined: Vec<(Matrix, f64)> = tried
        .par_iter()
        .take(4 * how.starts.max(1) + 4)
        .map(|&(_, i)| refine(ico, fine.0, fine.1, grid[i], 12))
        .collect();
    refined.sort_by(|a, b| b.1.total_cmp(&a.1));
    // 1 + 2 cos(angle) is the trace of the one rotation times the other's reverse
    let near = 1.0 + 2.0 * larmorx_core::math::cos((how.apart / 3.0).to_radians());
    let mut kept: Vec<(Matrix, f64)> = Vec::new();
    for r in refined {
        let same = |k: &(Matrix, f64)| (0..3).map(|i| dot(k.0[i], r.0[i])).sum::<f64>() > near;
        if kept.len() < how.starts.max(1) && !kept.iter().any(same) {
            kept.push(r);
        }
    }
    let grid = (tried[0].0, -tried[tried.len() - 1].0);
    Found { starts: kept, grid }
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
            reach: 48.0,
            apart: 12.0,
            starts: 3,
        };
        let found = search(&ico, (&person, &field), (&person, &field), how);
        // (the map with its sign turned agrees less, anywhere)
        assert!(found.grid.0 > found.grid.1 + 0.1, "{:?}", found.grid);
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
}
