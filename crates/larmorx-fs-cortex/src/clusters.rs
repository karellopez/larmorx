// SPDX-License-Identifier: Apache-2.0
//! The clusters of a map on a surface: connected vertices whose value passes a threshold (`specs/freesurfer-surfio.md` §132).
//!
//! FreeSurfer grows each cluster from vertex to vertex through the lists of neighbours, one call inside the other. Here the faces are
//! gone through once: two corners in range belong together ([`Sets`]), and every sum a cluster needs is made in one pass over the
//! vertices, in FreeSurfer's order.

use std::cmp::Ordering;

use larmorx_core::defects::{FS_901, FS_904, FS_905};
use larmorx_core::glibc_qsort::qsort;
use larmorx_fs_core::Process;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::sse::{add32, add64, div32, div64, mul32, mul64, narrow, widen};
use larmorx_fs_surf::{Columns, Mesh};

/// Which values pass: by their size (`sign` 0), their own (1) or the opposite's (-1), at least `least` and, when `most` is above 0, at
/// most `most`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub least: f32,
    pub most: f32,
    pub sign: i32,
}

impl Range {
    /// Whether a value passes; what is no number never does.
    #[inline(always)]
    pub fn holds(&self, v: f32) -> bool {
        let v = match self.sign {
            0 => v.abs(),
            -1 => -v,
            _ => v,
        };
        v >= self.least && !(self.most > 0.0 && v > self.most)
    }
}

/// How large the vertices are.
#[derive(Clone, Copy, Debug)]
pub struct Sizes<'a> {
    /// Each vertex's area: its own, or the group's average.
    pub area: &'a [f32],
    /// What the smallest clusters are measured by beside it: a group's area over the surface's, where the vertices' own areas are the
    /// surface's.
    pub scale: Option<f32>,
    /// Every vertex counts this much instead (`FS_CLUSTER_USE_AVG_VERTEX_AREA`).
    pub even: Option<f32>,
    /// A map of the smoothness, by which the areas are weighed.
    pub smoothness: Option<&'a [f32]>,
}

/// A cluster.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cluster {
    /// Its number on the surface, from 1.
    pub number: i32,
    pub vertices: i32,
    pub area: f32,
    /// The value of the largest size, and its vertex.
    pub most: f32,
    pub at: usize,
    /// The sums of the values, and of the values times the areas.
    pub weight: f32,
    pub weight_by_area: f32,
    /// Where the largest value is, and the mean of the vertices' places; in Talairach space when a transform was given.
    pub place: [f32; 3],
    pub centre: [f32; 3],
    /// Its probability, and the limits of that.
    pub p: f64,
    pub p_low: f64,
    pub p_high: f64,
}

/// Vertices that belong together, by the first of them.
struct Sets(Vec<u32>);

/// No set: a vertex out of range.
const OUT: u32 = u32::MAX;

impl Sets {
    fn first(&mut self, mut v: u32) -> u32 {
        while self.0[v as usize] != v {
            let up = self.0[self.0[v as usize] as usize];
            self.0[v as usize] = up;
            v = up;
        }
        v
    }

    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.first(a), self.first(b));
        let (low, high) = (a.min(b), a.max(b));
        self.0[high as usize] = low;
    }
}

/// The clusters of `values`, each at least `smallest` large: each vertex's cluster by its number (0: none), numbered by the clusters'
/// first vertices, and how many there are.
pub fn grow(
    mesh: &Mesh,
    values: &[f32],
    range: Range,
    smallest: f32,
    sizes: &Sizes,
) -> (Vec<i32>, usize) {
    let own = |(v, x): (u32, &f32)| if range.holds(*x) { v } else { OUT };
    let mut sets = Sets((0u32..).zip(values).map(own).collect());
    for &[a, b, c] in mesh.faces() {
        let there = [a, b, c].map(|v| sets.0[v as usize] != OUT);
        if there[0] && there[1] {
            sets.join(a, b);
        }
        if there[1] && there[2] {
            sets.join(b, c);
        }
        if there[2] && there[0] {
            sets.join(c, a);
        }
    }
    let n = values.len();
    // (a set's first vertex is its smallest, and points to itself; its area is added up there)
    let mut area = vec![0f32; if smallest > 0.0 { n } else { 0 }];
    for v in 0..n as u32 {
        if sets.0[v as usize] == OUT {
            continue;
        }
        let first = sets.first(v);
        sets.0[v as usize] = first;
        if let Some(a) = area.get_mut(first as usize) {
            *a = add32(*a, sizes.area[v as usize]);
        }
    }
    let mut number = vec![0i32; n];
    let mut count = 0;
    for v in 0..n {
        let first = sets.0[v];
        if first == OUT {
            continue;
        }
        if first as usize == v {
            let small = area.get(v).is_some_and(|&a| {
                let a = sizes.scale.map_or(a, |by| mul32(a, by));
                a < smallest
            });
            if !small {
                count += 1;
                number[v] = count;
            }
        } else {
            number[v] = number[first as usize];
        }
    }
    (number, count as usize)
}

/// How deep FreeSurfer's growth of a cluster may go before its stack is full.
const DEEP: usize = 104_000;

/// Notes a cluster whose growth would crash FreeSurfer (FS-901).
pub fn note_depth(p: &mut Process, mesh: &Mesh, number: &[i32], clusters: &[Cluster]) {
    for c in clusters {
        if c.vertices as usize >= DEEP && depth(mesh, number, c.number) >= DEEP {
            p.note(
                &FS_901,
                format!("a cluster of {} vertices grown whole", c.vertices),
            );
        }
    }
}

/// The length of the longest way of a growth depth first, each vertex's neighbours in their order.
fn depth(mesh: &Mesh, number: &[i32], cluster: i32) -> usize {
    let near = mesh.neighbours();
    let mut left: Vec<bool> = number.iter().map(|&k| k == cluster).collect();
    let Some(seed) = left.iter().position(|&l| l) else {
        return 0;
    };
    left[seed] = false;
    let mut way = vec![(seed, 0)];
    let mut longest = 1;
    while let Some((v, next)) = way.last_mut() {
        let Some(&u) = near.of(*v).get(*next) else {
            way.pop();
            continue;
        };
        *next += 1;
        if std::mem::take(&mut left[u as usize]) {
            way.push((u as usize, 0));
            longest = longest.max(way.len());
        }
    }
    longest
}

/// What each of `count` clusters is: one pass over the vertices, FreeSurfer's sums in its order (§132.3).
pub fn summary(
    p: &mut Process,
    position: &Columns,
    values: &[f32],
    number: &[i32],
    count: usize,
    sizes: &Sizes,
    to: Option<&Matrix>,
) -> Vec<Cluster> {
    let mean = sizes.smoothness.map(|map| {
        let (mut sum, mut n) = (0f64, 0u32);
        for &f in map.iter().filter(|f| **f > 0.0) {
            sum = add64(widen(f), sum);
            n += 1;
        }
        let mean = div64(sum, f64::from(n));
        mul64(mean, mean)
    });
    let mut all: Vec<Cluster> = (1..=count as i32)
        .map(|number| Cluster {
            number,
            ..Cluster::default()
        })
        .collect();
    let mut weights = vec![[0f64; 2]; count];
    for (v, &k) in number.iter().enumerate() {
        let Some(c) = usize::try_from(k - 1).ok().and_then(|k| all.get_mut(k)) else {
            continue;
        };
        let value = values[v];
        c.vertices += 1;
        if c.vertices == 1 {
            (c.most, c.at) = (value, v);
        }
        let mut area = sizes.even.unwrap_or(sizes.area[v]);
        if let (Some(map), Some(mean)) = (sizes.smoothness, mean) {
            let f = widen(map[v]);
            let by = if f == 0.0 {
                mean
            } else {
                div64(mean, mul64(f, f))
            };
            area = narrow(mul64(widen(area), by));
        }
        c.area = add32(c.area, area);
        if value.abs() > c.most.abs() {
            (c.most, c.at) = (value, v);
        }
        let w = &mut weights[k as usize - 1];
        w[0] = add64(widen(value), w[0]);
        w[1] = add64(widen(mul32(area, value)), w[1]);
        let at = position.at(v);
        c.centre = std::array::from_fn(|k| add32(c.centre[k], at[k]));
    }
    for (c, [weight, by_area]) in all.iter_mut().zip(weights) {
        (c.weight, c.weight_by_area) = (narrow(weight), narrow(by_area));
        c.place = position.at(c.at);
        c.centre = c.centre.map(|x| div32(x, c.vertices as f32));
        if let Some(m) = to {
            c.place = moved(p, m, c.place);
            c.centre = moved(p, m, c.centre);
        }
    }
    all
}

/// A place through a matrix, as FreeSurfer multiplies.
fn moved(p: &mut Process, m: &Matrix, at: [f32; 3]) -> [f32; 3] {
    use larmorx_fs_core::maths::Returned;
    use larmorx_fs_core::maths::matrix::MATRIX_REAL;
    let mut v = Matrix::zeros(4, 1, MATRIX_REAL);
    for (k, x) in (1..).zip([at[0], at[1], at[2], 1.0]) {
        v.set(k, 1, x);
    }
    match p.matrix_multiply(Some(m), Some(&v), None) {
        Ok(Returned::New(r)) => [r.at(1, 1), r.at(2, 1), r.at(3, 1)],
        _ => at,
    }
}

/// The clusters sorted, the most certain first, then the largest, then the highest (§132.4).
pub fn sort(clusters: &mut [Cluster]) {
    let down = |a: f32, b: f32| b.partial_cmp(&a).unwrap_or(Ordering::Equal);
    qsort(clusters, |a: &Cluster, b: &Cluster| {
        let p = a.p.partial_cmp(&b.p).unwrap_or(Ordering::Equal);
        p.then(down(a.area, b.area))
            .then(down(a.most.abs(), b.most.abs())) as i32
    });
}

/// The vertices' numbers and the clusters' own made those of the clusters' places in their list; a vertex of a cluster that is not in
/// the list belongs to none.
pub fn renumber(number: &mut [i32], clusters: &mut [Cluster]) {
    let most = number.iter().copied().max().unwrap_or(0).max(0) as usize;
    let mut new = vec![0; most + 1];
    for (k, c) in (1..).zip(clusters) {
        new[c.number as usize] = k;
        c.number = k;
    }
    for n in number {
        *n = new[*n as usize];
    }
}

/// The clusters that FreeSurfer's table of new numbers holds.
const TABLE: usize = 10_000;

/// Only the clusters of a probability of at most `most` kept; the others' vertices get the value 0 (`sclustPruneByCWPval`).
pub fn prune(
    p: &mut Process,
    clusters: &mut Vec<Cluster>,
    most: f64,
    number: &mut [i32],
    values: &mut [f32],
) {
    let unknown = clusters.iter().any(|c| c.p.is_nan());
    if unknown {
        p.note(&FS_905, "a cluster whose probability is no number");
    }
    if clusters.len() > TABLE {
        p.note(&FS_904, format!("{} clusters renumbered", clusters.len()));
    }
    let mut lost = vec![false; clusters.len() + 1];
    for c in clusters.iter() {
        // (in FreeSurfer such a cluster's vertices keep their values)
        lost[c.number as usize] = c.p > most || c.p.is_nan() && p.mode().fix();
    }
    for (n, v) in number.iter().zip(values) {
        if lost[*n as usize] {
            *v = 0.0;
        }
    }
    clusters.retain(|c| c.p <= most);
    renumber(number, clusters);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of squares, each two triangles: vertices 0 to 5 below, 6 to 11 above.
    fn strip() -> Mesh {
        let square = |k: u32| [[k, k + 1, k + 6], [k + 1, k + 7, k + 6]];
        Mesh::new(12, (0..5).flat_map(square).collect())
    }

    const ABOVE: Range = Range {
        least: 1.0,
        most: 0.0,
        sign: 0,
    };

    fn sizes(area: &[f32]) -> Sizes<'_> {
        Sizes {
            area,
            scale: None,
            even: None,
            smoothness: None,
        }
    }

    #[test]
    fn a_range_is_told_by_size_or_sign() {
        let of = |sign| Range {
            least: 1.0,
            most: 3.0,
            sign,
        };
        let taken = |sign: i32| {
            [-4.0f32, -2.0, 0.5, 1.0, 3.0, 3.5, f32::NAN].map(|v| u8::from(of(sign).holds(v)))
        };
        assert_eq!(taken(0), [0, 1, 0, 1, 1, 0, 0]);
        assert_eq!(taken(1), [0, 0, 0, 1, 1, 0, 0]);
        assert_eq!(taken(-1), [0, 1, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn clusters_are_numbered_by_their_first_vertices() {
        let mut v = [0f32; 12];
        for (k, x) in [(5, 2.0), (11, -3.0), (0, 1.5), (6, 1.0), (3, 9.0)] {
            v[k] = x;
        }
        let area: Vec<f32> = (0..12).map(|k| k as f32).collect();
        let (number, n) = grow(&strip(), &v, ABOVE, 0.0, &sizes(&area));
        assert_eq!(n, 3);
        assert_eq!(number, [1, 0, 0, 2, 0, 3, 1, 0, 0, 0, 0, 3]);
        // (areas 6, 3 and 16)
        let (number, n) = grow(&strip(), &v, ABOVE, 6.0, &sizes(&area));
        assert_eq!((n, number[0], number[3], number[5]), (2, 1, 0, 2));
        let half = Sizes {
            scale: Some(0.5),
            ..sizes(&area)
        };
        assert_eq!(grow(&strip(), &v, ABOVE, 6.0, &half).1, 1);
    }

    #[test]
    fn a_way_is_as_long_as_the_growth_goes_deep() {
        let number = vec![1; 12];
        assert_eq!(depth(&strip(), &number, 1), 12);
        assert_eq!(depth(&strip(), &number, 2), 0);
    }
}
