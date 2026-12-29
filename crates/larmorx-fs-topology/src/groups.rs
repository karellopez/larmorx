// SPDX-License-Identifier: Apache-2.0
//! Vertices that hang together (`specs/freesurfer-surfio.md` §132, §136.7): the groups a set of vertices falls into along the edges, and
//! the holes in a set filled.

use larmorx_core::defects::FS_901;
use larmorx_core::glibc_qsort;
use larmorx_fs_core::Process;
use larmorx_fs_surf::Mesh;

/// How many vertices deep FreeSurfer's search of a group goes before its stack is full (observed: 103,500 end, 104,000 crash).
const DEEP: usize = 103_750;

/// The groups of a set of vertices, numbered from 1, the largest first.
#[derive(Clone, Debug, Default)]
pub(crate) struct Groups {
    /// Each vertex's group, 0 outside the set.
    pub of: Vec<u32>,
    /// Each group's area (`float`s added up in the order of the vertices), by its number less 1.
    pub area: Vec<f32>,
}

impl Groups {
    /// The groups of the vertices that are `inside`: the largest first, of two as large the one with the lower first vertex.
    pub fn found(p: &mut Process, mesh: &Mesh, inside: &[bool], area: &[f32]) -> Groups {
        let near = mesh.neighbours();
        let mut of = vec![0u32; inside.len()];
        let mut count = 0;
        // (the way to the vertex the search stands at: each one's vertex and how many of its neighbours were looked at)
        let mut way: Vec<(u32, u32)> = Vec::new();
        let mut deepest = 0;
        for first in 0..of.len() {
            if !inside[first] || of[first] != 0 {
                continue;
            }
            count += 1;
            of[first] = count;
            way.push((first as u32, 0));
            while let Some((v, k)) = way.last_mut() {
                let list = &near.of(*v as usize)[*k as usize..];
                let next = list
                    .iter()
                    .position(|&w| inside[w as usize] && of[w as usize] == 0);
                match next {
                    Some(i) => {
                        let w = list[i];
                        *k += i as u32 + 1;
                        of[w as usize] = count;
                        way.push((w, 0));
                        deepest = deepest.max(way.len());
                    }
                    None => {
                        way.pop();
                    }
                }
            }
        }
        if deepest > DEEP {
            p.note(&FS_901, "the group grown whole");
        }
        let mut sum = vec![0f32; count as usize];
        for (&k, &a) in of.iter().zip(area) {
            if k > 0 {
                sum[k as usize - 1] += a;
            }
        }
        let mut order: Vec<u32> = (0..count).collect();
        glibc_qsort::merge_order(&mut order, |&a, &b| {
            let [a, b] = [a, b].map(|k| sum[k as usize]);
            i32::from(a < b) - i32::from(a > b)
        });
        let mut number = vec![0; count as usize + 1];
        for (&k, n) in order.iter().zip(1..) {
            number[k as usize + 1] = n;
        }
        of.iter_mut().for_each(|k| *k = number[*k as usize]);
        let area = order.iter().map(|&k| sum[k as usize]).collect();
        Groups { of, area }
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        self.area.len()
    }
}

/// The holes of a set filled: every group of vertices outside the set but the largest joins it. How many groups were outside, and how many
/// vertices joined.
pub(crate) fn fill_holes(
    p: &mut Process,
    mesh: &Mesh,
    set: &mut [bool],
    area: &[f32],
) -> (usize, usize) {
    let outside: Vec<bool> = set.iter().map(|s| !s).collect();
    let g = Groups::found(p, mesh, &outside, area);
    let mut joined = 0;
    for (s, &k) in set.iter_mut().zip(&g.of) {
        if k > 1 {
            *s = true;
            joined += 1;
        }
    }
    (g.count(), joined)
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    use super::*;

    /// A sheet of 6 by 6 vertices: a ring of marked ones holds a hole.
    #[test]
    fn a_ring_filled() {
        let at = |i: u32, j: u32| 6 * i + j;
        let faces = (0..25)
            .flat_map(|k| {
                let (i, j) = (k / 5, k % 5);
                [
                    [at(i, j), at(i, j + 1), at(i + 1, j)],
                    [at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)],
                ]
            })
            .collect();
        let mesh = Mesh::new(36, faces);
        let ring = |v: usize| {
            let (i, j) = (v / 6, v % 6);
            (1..5).contains(&i)
                && (1..5).contains(&j)
                && !((2..4).contains(&i) && (2..4).contains(&j))
        };
        let mut set: Vec<bool> = (0..36).map(ring).collect();
        let mut p = Process::silent(Environment::default(), UpstreamDefects::Reproduce);
        assert_eq!(fill_holes(&mut p, &mesh, &mut set, &[1.0; 36]), (2, 4));
        assert_eq!(set.iter().filter(|s| **s).count(), 16);
        assert_eq!(fill_holes(&mut p, &mesh, &mut set, &[1.0; 36]), (1, 0));
        let mut all = vec![true; 36];
        assert_eq!(fill_holes(&mut p, &mesh, &mut all, &[1.0; 36]), (0, 0));
    }
}
