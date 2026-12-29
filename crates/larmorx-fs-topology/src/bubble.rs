// SPDX-License-Identifier: Apache-2.0
//! Vertices drawn to the middle of their neighbours round after round (`specs/freesurfer-surfio.md` §146.1), and what is told of one that
//! is watched.

use larmorx_core::defects::FS_996;
use larmorx_fs_core::Process;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces, team};

/// In which order a vertex's neighbours are added up, which shows in the last digits: as they stand in a surface that was read, or in one
/// put together anew from its faces, each face's corners in their order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Order {
    #[default]
    Read,
    Rebuilt,
}

impl Order {
    fn near(self, mesh: &Mesh, v: u32) -> Vec<u32> {
        if self == Order::Read {
            return mesh.neighbours().of(v as usize).to_vec();
        }
        let mut near = Vec::new();
        for c in mesh.corners().of(v as usize) {
            for w in mesh.faces()[c.face()] {
                if w != v && !near.contains(&w) {
                    near.push(w);
                }
            }
        }
        near
    }
}

/// Vertices given to a thread at a time.
const PIECE: usize = 2048;

/// `rounds` times each vertex of `free` (in the order of their numbers) to the mean of itself and its first neighbours, all at once.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bubble(
    p: &mut Process,
    mesh: &Mesh,
    at: &mut [Four],
    free: &[u32],
    order: Order,
    rounds: i32,
    watched: i32,
    threads: usize,
) {
    if watched >= 0 && watched as usize >= at.len() {
        p.note(
            &FS_996,
            "nothing told of a vertex the surface does not have",
        );
    }
    let shown = u32::try_from(watched).ok().filter(|v| free.contains(v));
    let near: Vec<Vec<u32>> = free.iter().map(|&v| order.near(mesh, v)).collect();
    let mut next = vec![[0f32; 4]; free.len()];
    let mut told = shown.map(|v| Watched::new(at.len(), free, v));
    team(threads.min(free.len().div_ceil(PIECE)), || {
        for round in 0..rounds.max(0) {
            if let Some(t) = &told {
                let i = free.iter().position(|&v| v == t.vertex).unwrap_or(0);
                t.before(p, at, &near[i]);
            }
            each(threads, pieces(&mut next, PIECE), |(first, to)| {
                for ((to, &v), list) in to.iter_mut().zip(&free[first..]).zip(&near[first..]) {
                    let mut sum = at[v as usize];
                    for &w in list {
                        let q = &at[w as usize];
                        for k in 0..3 {
                            sum[k] += q[k];
                        }
                    }
                    let n = (list.len() + 1) as f32;
                    *to = [sum[0] / n, sum[1] / n, sum[2] / n, 0.0];
                }
            });
            if let Some(t) = &mut told {
                let i = free.iter().position(|&v| v == t.vertex).unwrap_or(0);
                t.after(p, round, &next[i], &at[t.vertex as usize]);
            }
            for (&v, q) in free.iter().zip(&next) {
                at[v as usize] = *q;
            }
        }
    });
}

/// A vertex whose way is told, and every vertex's mark: 1 where it stays, 0 before its first round, 2 after it.
struct Watched {
    vertex: u32,
    mark: Vec<u8>,
    free: Vec<u32>,
}

impl Watched {
    fn new(n: usize, free: &[u32], vertex: u32) -> Watched {
        let mut mark = vec![1; n];
        free.iter().for_each(|&v| mark[v as usize] = 0);
        Watched {
            vertex,
            mark,
            free: free.to_vec(),
        }
    }

    fn point(q: &Four) -> String {
        let [x, y, z] = [0, 1, 2]
            .map(|k| String::from_utf8(sprintf_f64(b"%2.1f", q[k].into())).unwrap_or_default());
        format!("({x}, {y}, {z})")
    }

    fn before(&self, p: &mut Process, at: &[Four], near: &[u32]) {
        let v = self.vertex;
        let mut t = format!(
            "v {v} @ {} will be moved during soap bubble:\n",
            Self::point(&at[v as usize])
        );
        for (k, &w) in near.iter().enumerate() {
            let (m, q) = (self.mark[w as usize], &at[w as usize]);
            t += &format!("\tnbr {k}={w}, marked = {m}, {}\n", Self::point(q));
        }
        p.put_out(t.as_bytes());
    }

    fn after(&mut self, p: &mut Process, round: i32, new: &Four, old: &Four) {
        // (the new place first: FreeSurfer's order)
        let (v, new, old) = (self.vertex, Self::point(new), Self::point(old));
        p.put_out(format!("iter {round}: moving v {v} from {new} --> {old}\n").as_bytes());
        for &v in &self.free {
            self.mark[v as usize] = 2;
        }
    }
}
