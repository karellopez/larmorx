// SPDX-License-Identifier: Apache-2.0
//! Maps on the regular meshes: a surface's map taken over at the finest level and averaged down
//! level by level, and a level's map read at any direction with its slope.

use crate::icosphere::{Icosphere, Spot};
use crate::locate::Mesh;
use crate::vec3::{V3, add, cross, dot, scale, sub};
use crate::{fill, sum};

/// A map at one level: a value and a weight (0: unknown) for each vertex.
#[derive(Clone, Debug)]
pub struct LevelMap {
    pub value: Vec<f64>,
    pub weight: Vec<f64>,
}

/// `values` (with `weights`, 0 to 1) of `mesh`'s vertices at the finest level's vertices, and its
/// averages at every coarser level: each coarse vertex takes its own value and half of each new
/// neighbour's, so that every fine value counts once over all (the transpose of drawing straight
/// lines between the coarse values). Index 0 is level 0.
pub fn pyramid(
    mesh: &Mesh,
    values: &[f64],
    weights: Option<&[f64]>,
    ico: &Icosphere,
) -> Vec<LevelMap> {
    let finest = ico.finest();
    let spots = mesh.find_all(ico, finest);
    // value times weight, weight, and the weight there would be if every value were known
    let mut first = vec![[0.0; 3]; spots.len()];
    fill(&mut first, |i| {
        let Spot { face, weight } = spots[i];
        let mut s = [0.0, 0.0, 1.0];
        for (k, &v) in mesh.faces[face as usize].iter().enumerate() {
            let w = weight[k] * weights.map_or(1.0, |w| w[v as usize]);
            s[0] += w * values[v as usize];
            s[1] += w;
        }
        s
    });
    let mut sums = vec![first];
    for l in (0..finest).rev() {
        let fine = &sums[sums.len() - 1];
        let ring = &ico.levels[l + 1].ring;
        let mut coarse = vec![[0.0; 3]; ico.levels[l].vertices];
        fill(&mut coarse, |v| {
            let mut s = fine[v];
            for &n in &ring[v] {
                if n as usize != v {
                    for k in 0..3 {
                        s[k] += 0.5 * fine[n as usize][k];
                    }
                }
            }
            s
        });
        sums.push(coarse);
    }
    sums.reverse();
    sums.into_iter()
        .map(|level| LevelMap {
            value: level
                .iter()
                .map(|s| if s[1] > 0.0 { s[0] / s[1] } else { 0.0 })
                .collect(),
            weight: level.iter().map(|s| s[1] / s[2]).collect(),
        })
        .collect()
}

/// The mean and the standard deviation of a map, each vertex counted by its weight.
pub fn moments(m: &LevelMap) -> (f64, f64) {
    let [w, s] = sum(m.value.len(), |i| [m.weight[i], m.weight[i] * m.value[i]]);
    let mean = s / w.max(1e-300);
    let [v] = sum(m.value.len(), |i| {
        [m.weight[i] * (m.value[i] - mean) * (m.value[i] - mean)]
    });
    (mean, (v / w.max(1e-300)).sqrt())
}

/// A map to be read at any direction: at each vertex its value and its slope along the sphere.
#[derive(Clone, Debug)]
pub struct Field {
    pub level: usize,
    /// Value, slope.
    pub nodes: Vec<[f64; 4]>,
}

impl Field {
    /// The slope at a vertex is that of its triangles, each counted by its area.
    pub fn new(ico: &Icosphere, level: usize, value: &[f64]) -> Field {
        let l = &ico.levels[level];
        let mut nodes = vec![[0.0; 4]; l.vertices];
        fill(&mut nodes, |v| {
            let p = ico.points[v];
            let mut slope = [0.0; 3];
            let mut area = 0.0;
            for &(f, _) in &l.around[v] {
                if f == u32::MAX {
                    continue;
                }
                let [a, b, c] = l.faces[f as usize];
                let (x, y, z) = (
                    ico.points[a as usize],
                    ico.points[b as usize],
                    ico.points[c as usize],
                );
                let n = cross(sub(y, x), sub(z, x));
                // twice the area times the slope of the plane through the three values
                let g = add(
                    add(
                        scale(cross(n, sub(z, y)), value[a as usize]),
                        scale(cross(n, sub(x, z)), value[b as usize]),
                    ),
                    scale(cross(n, sub(y, x)), value[c as usize]),
                );
                let two = dot(n, n).sqrt();
                slope = add(slope, scale(g, 1.0 / two));
                area += two;
            }
            slope = scale(slope, 1.0 / area);
            slope = sub(slope, scale(p, dot(slope, p)));
            [value[v], slope[0], slope[1], slope[2]]
        });
        Field { level, nodes }
    }

    /// The value and the slope at the direction `p` (a unit vector): between the corners of its
    /// triangle, each corner's value carried half way along its slope (exact for a map of the
    /// second degree).
    #[inline]
    pub fn at(&self, ico: &Icosphere, p: V3) -> (f64, V3) {
        let s = ico.find(p, self.level);
        let mut value = 0.0;
        let mut slope = [0.0; 3];
        for (k, &v) in ico.levels[self.level].faces[s.face as usize]
            .iter()
            .enumerate()
        {
            let [t, x, y, z] = self.nodes[v as usize];
            let g = [x, y, z];
            let d = sub(p, ico.points[v as usize]);
            value += s.weight[k] * (t + 0.5 * dot(g, d));
            slope = add(slope, scale(g, s.weight[k]));
        }
        (value, slope)
    }

    /// [`Field::at`]'s value.
    #[inline]
    pub fn value(&self, ico: &Icosphere, p: V3) -> f64 {
        let s = ico.find(p, self.level);
        let corners = &ico.levels[self.level].faces[s.face as usize];
        let mut value = 0.0;
        for (w, &v) in s.weight.iter().zip(corners) {
            let [t, x, y, z] = self.nodes[v as usize];
            let d = sub(p, ico.points[v as usize]);
            value += w * (t + 0.5 * dot([x, y, z], d));
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::Surface;
    use crate::vec3::unit;

    fn mesh(ico: &Icosphere, level: usize) -> Mesh {
        let surface = Surface {
            points: ico.points[..ico.levels[level].vertices].to_vec(),
            faces: ico.levels[level].faces.clone(),
            ..Surface::default()
        };
        Mesh::new(&surface, "test").unwrap()
    }

    #[test]
    fn a_smooth_map_is_read_with_its_slope() {
        let ico = Icosphere::new(5);
        let map = |p: V3| 1.0 + 2.0 * p[0] - p[1] * p[2] + 0.5 * p[2] * p[2];
        let grad = |p: V3| [2.0, -p[2], -p[1] + p[2]];
        let value: Vec<f64> = ico.points.iter().map(|&p| map(p)).collect();
        let field = Field::new(&ico, 5, &value);
        let (mut worst, mut steep) = (0.0f64, 0.0f64);
        for i in 0..500 {
            let p = unit([
                (i as f64 * 0.37) % 2.0 - 1.0,
                (i as f64 * 0.71) % 2.0 - 1.0,
                (i as f64 * 0.13) % 2.0 - 1.01,
            ]);
            let (t, g) = field.at(&ico, p);
            assert_eq!(t.to_bits(), field.value(&ico, p).to_bits());
            worst = worst.max((t - map(p)).abs());
            let want = sub(grad(p), scale(p, dot(grad(p), p)));
            let miss = sub(g, scale(p, dot(g, p)));
            steep = steep.max(dot(sub(miss, want), sub(miss, want)).sqrt());
        }
        assert!(worst < 1e-3, "{worst}");
        assert!(steep < 2e-2, "{steep}");
    }

    #[test]
    fn the_averages_keep_the_sum() {
        let ico = Icosphere::new(4);
        let m = mesh(&ico, 4);
        let value: Vec<f64> = (0..ico.points.len())
            .map(|i| ((i * 37) % 11) as f64)
            .collect();
        let p = pyramid(&m, &value, None, &ico);
        assert_eq!(p.len(), 5);
        assert!(
            p[4].value
                .iter()
                .zip(&value)
                .all(|(a, b)| (a - b).abs() < 1e-9)
        );
        // a constant stays itself, and an unknown value counts for nothing
        let one = pyramid(&m, &vec![3.0; value.len()], None, &ico);
        assert!(
            one.iter()
                .all(|l| l.value.iter().all(|v| (v - 3.0).abs() < 1e-12))
        );
        let mut known = vec![1.0; value.len()];
        let mut odd = vec![3.0; value.len()];
        (known[500], odd[500]) = (0.0, 1e6);
        let one = pyramid(&m, &odd, Some(&known), &ico);
        assert!(one[2].value.iter().all(|v| (v - 3.0).abs() < 1e-6));
        let (mean, sd) = moments(&one[2]);
        assert!((mean - 3.0).abs() < 1e-6 && sd < 1e-6);
    }
}
