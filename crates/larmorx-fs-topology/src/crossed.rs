// SPDX-License-Identifier: Apache-2.0
//! The faces of a surface that cut each other, known step after step while vertices move, marked, and drawn apart
//! (`specs/freesurfer-surfio.md` §136.4, §136.5, §154.6).
//!
//! FreeSurfer lists every face of the surface anew in each step. Here a step looks only at the faces of the vertices that moved and at
//! those they share a voxel with: no other pair of faces can have changed.

use std::sync::Arc;

use larmorx_core::defects::{FS_909, FS_910, FS_911, FS_913};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::crossing::crossing_faces;
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::filled;

use crate::bubble::{Order, bubble};
use crate::groups::fill_holes;
use crate::listed::{any_larger, any_too_large, as_freesurfer};

/// The most cells the look for near faces uses (a bit each).
const MOST_CELLS: usize = 1 << 28;

/// The faces that cut another one they share no vertex with.
#[derive(Clone, Debug)]
pub(crate) struct Crossings {
    mesh: Arc<Mesh>,
    /// The faces that are there, when some were taken out: those cut nothing.
    there: Option<Vec<bool>>,
    /// Whether FreeSurfer's lists do not reach every vertex or hold every voxel, and its own answer is wanted.
    beyond: bool,
    /// Whether a face is so large that this may change as its vertices move.
    vast: bool,
    crosses: Vec<bool>,
    threads: usize,
    /// Each vertex's number in the piece of the surface looked at.
    local: Vec<u32>,
}

const NONE: u32 = u32::MAX;

/// The cells of 1 mm a face's box touches.
fn cells(at: &[Four], f: &[u32; 3]) -> [[i32; 2]; 3] {
    let [a, b, c] = f.map(|v| at[v as usize]);
    std::array::from_fn(|k| {
        let low = a[k].min(b[k]).min(c[k]) - 1e-3;
        let high = a[k].max(b[k]).max(c[k]) + 1e-3;
        [low.floor() as i32, high.floor() as i32]
    })
}

/// A box of cells, some of them marked.
struct Grid {
    low: [i32; 3],
    size: [usize; 3],
    bits: Vec<u64>,
}

impl Grid {
    /// The cells of these faces; nothing when they are too many.
    fn new(at: &[Four], faces: impl Iterator<Item = [u32; 3]> + Clone) -> Option<Grid> {
        let mut around = [[i32::MAX, i32::MIN]; 3];
        for f in faces.clone() {
            for (a, c) in around.iter_mut().zip(cells(at, &f)) {
                *a = [a[0].min(c[0]), a[1].max(c[1])];
            }
        }
        let low = around.map(|a| a[0]);
        let size = around.map(|a| (i64::from(a[1]) - i64::from(a[0]) + 1).max(0) as usize);
        let n = size[0].checked_mul(size[1])?.checked_mul(size[2])?;
        if n > MOST_CELLS {
            return None;
        }
        let mut g = Grid {
            low,
            size,
            bits: vec![0; n.div_ceil(64)],
        };
        for f in faces {
            let Some((rows, across)) = g.rows(cells(at, &f)) else {
                continue;
            };
            for i in rows.flat_map(|row| across.clone().map(move |z| row + z)) {
                g.bits[i / 64] |= 1 << (i % 64);
            }
        }
        Some(g)
    }

    /// The rows of cells a box goes through inside the grid, each by its first cell, and the box's cells in a row.
    fn rows(
        &self,
        b: [[i32; 2]; 3],
    ) -> Option<(impl Iterator<Item = usize> + use<>, std::ops::Range<usize>)> {
        let mut r = [0..0, 0..0, 0..0];
        for k in 0..3 {
            let low = i64::from(b[k][0]) - i64::from(self.low[k]);
            let high = i64::from(b[k][1]) - i64::from(self.low[k]) + 1;
            let (low, high) = (low.max(0), high.min(self.size[k] as i64));
            if low >= high {
                return None;
            }
            r[k] = low as usize..high as usize;
        }
        let [xs, ys, zs] = r;
        let [_, high, deep] = self.size;
        let rows = xs.flat_map(move |x| ys.clone().map(move |y| (x * high + y) * deep));
        Some((rows, zs))
    }

    fn touches(&self, b: [[i32; 2]; 3]) -> bool {
        self.rows(b).is_some_and(|(mut rows, across)| {
            rows.any(|row| {
                let mut cells = across.clone().map(|z| row + z);
                cells.any(|i| self.bits[i / 64] >> (i % 64) & 1 != 0)
            })
        })
    }
}

impl Crossings {
    /// The crossing faces of a surface at the positions `at`; `gone`: faces that were taken out.
    pub fn of(
        p: &mut Process,
        mesh: &Arc<Mesh>,
        at: &[Four],
        gone: Option<&[i8]>,
        threads: usize,
    ) -> Result<Crossings, Stop> {
        let mut c = Crossings {
            mesh: mesh.clone(),
            there: gone
                .filter(|g| g.iter().any(|&g| g != 0))
                .map(|g| g.iter().map(|&g| g == 0).collect()),
            beyond: false,
            vast: any_larger(mesh.faces(), at, 500.0),
            crosses: vec![false; mesh.faces().len()],
            threads,
            local: vec![NONE; mesh.vertices()],
        };
        c.reaches(p, at)?;
        c.look(p, at);
        Ok(c)
    }

    /// Whether FreeSurfer's lists reach every vertex.
    fn reaches(&mut self, p: &mut Process, at: &[Four]) -> Result<(), Stop> {
        let reproduce = p.mode().reproduce();
        self.beyond = false;
        if self.vast && any_too_large(self.mesh.faces(), at) {
            p.note(&FS_911, "a face in more than 10,000 voxels");
            self.beyond = reproduce;
        }
        let far = |q: &Four| q[..3].iter().any(|c| !(-1000.0..1000.0).contains(c));
        if !at.iter().any(far) {
            return Ok(());
        }
        let nowhere = |q: &Four| {
            q[..3]
                .iter()
                .any(|c| c.is_nan() || c.abs() >= 2_147_482_000.0)
        };
        if at.iter().any(nowhere) {
            const WHY: &str =
                "a vertex that lies nowhere (a coordinate that is none, or beyond every voxel)";
            // (FreeSurfer lists such a vertex in no voxel; it takes hours over a face that lies in part somewhere)
            let of = |f: &[u32; 3]| f.iter().filter(|&&v| nowhere(&at[v as usize])).count();
            let torn = self.mesh.faces().iter().any(|f| (1..3).contains(&of(f)));
            if p.mode().fix() || torn {
                p.note(if p.mode().fix() { &FS_909 } else { &FS_913 }, WHY);
                let t = format!("surface hash table: {WHY}");
                p.error_exit(codes::BAD_PARM, t.as_bytes())?;
                return Err(Stop::Exit(codes::BAD_PARM & 255));
            }
            p.note(&FS_909, WHY);
        }
        p.note(&FS_910, "faces a metre or more from the origin");
        self.beyond = reproduce;
        Ok(())
    }

    /// How many faces cut another one.
    pub fn count(&self) -> usize {
        self.crosses.iter().filter(|c| **c).count()
    }

    /// The vertices of the faces that do.
    pub fn vertices(&self) -> Vec<bool> {
        let mut of = vec![false; self.mesh.vertices()];
        for (f, _) in self
            .mesh
            .faces()
            .iter()
            .zip(&self.crosses)
            .filter(|(_, c)| **c)
        {
            f.iter().for_each(|&v| of[v as usize] = true);
        }
        of
    }

    /// Every face looked at.
    fn look(&mut self, p: &mut Process, at: &[Four]) {
        if self.there.is_some() || self.beyond {
            let all: Vec<u32> = (0..self.crosses.len() as u32)
                .filter(|&f| self.is_there(f))
                .collect();
            self.look_among(p, at, &all, |_| true);
        } else {
            self.crosses = crossing_faces(&self.mesh, at, self.threads);
        }
    }

    fn is_there(&self, f: u32) -> bool {
        self.there.as_ref().is_none_or(|t| t[f as usize])
    }

    /// These faces (in the order of their numbers) looked at as a surface of their own, and what is found kept for those `asked` for.
    fn look_among(
        &mut self,
        p: &mut Process,
        at: &[Four],
        list: &[u32],
        asked: impl Fn(usize) -> bool,
    ) {
        let faces = self.mesh.faces();
        let mut own: Vec<Four> = Vec::new();
        let part: Vec<[u32; 3]> = list
            .iter()
            .map(|&f| {
                faces[f as usize].map(|v| {
                    let to = &mut self.local[v as usize];
                    if *to == NONE {
                        *to = own.len() as u32;
                        own.push(at[v as usize]);
                    }
                    *to
                })
            })
            .collect();
        for &f in list {
            for v in faces[f as usize] {
                self.local[v as usize] = NONE;
            }
        }
        let part = Mesh::new(own.len(), part);
        let mut found = crossing_faces(&part, &own, self.threads);
        if self.beyond {
            as_freesurfer(p, &part, &own, &mut found);
        }
        for (k, (&f, c)) in list.iter().zip(found).enumerate() {
            if asked(k) {
                self.crosses[f as usize] = c;
            }
        }
    }

    /// The faces looked at again where they are: FreeSurfer tells once more what found no room in its lists.
    fn again(&mut self, p: &mut Process, at: &[Four]) {
        if self.beyond {
            self.look(p, at);
        }
    }

    /// The vertices listed in `moved` have moved to where `at` has them now.
    pub fn moved(&mut self, p: &mut Process, at: &[Four], moved: &[u32]) -> Result<(), Stop> {
        if self.beyond || self.vast {
            self.reaches(p, at)?;
        }
        if self.beyond {
            self.look(p, at);
            return Ok(());
        }
        let mesh = self.mesh.clone();
        let (faces, own) = (mesh.faces(), mesh.corners());
        // (a face that cut another one is looked at again too, for the other may have moved away)
        let mut asks = self.crosses.clone();
        for &v in moved {
            for c in own.of(v as usize) {
                asks[c.face()] = true;
            }
        }
        let asking = asks.iter().zip(faces).filter(|(a, _)| **a).map(|(_, f)| *f);
        let Some(grid) = Grid::new(at, asking) else {
            self.look(p, at);
            return Ok(());
        };
        let near: Vec<bool> = filled(self.threads, faces.len(), |f| {
            asks[f] || grid.touches(cells(at, &faces[f]))
        });
        // (with the faces beside them, whose folds decide which are looked at closely)
        let mut touched = vec![false; at.len()];
        for (f, _) in faces.iter().zip(&near).filter(|(_, n)| **n) {
            f.iter().for_each(|&v| touched[v as usize] = true);
        }
        let list: Vec<u32> = (0u32..)
            .zip(faces)
            .filter(|(f, t)| self.is_there(*f) && t.iter().any(|&v| touched[v as usize]))
            .map(|(f, _)| f)
            .collect();
        if 2 * list.len() > faces.len() && self.there.is_none() {
            self.look(p, at);
            return Ok(());
        }
        self.look_among(p, at, &list, |k| near[list[k] as usize]);
        Ok(())
    }
}

/// How the crossing faces of a surface are looked for and drawn apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Untangling<'a> {
    /// The holes between marked vertices marked too: the vertices' areas (mm²).
    pub fill: Option<&'a [f32]>,
    /// The vertex whose way is told, below 0 for none.
    pub watched: i32,
    pub order: Order,
    pub threads: usize,
}

impl Untangling<'_> {
    /// The vertices of the crossing faces, with `fill` those of the holes between them too, told as FreeSurfer tells it.
    pub fn marked(&self, p: &mut Process, mesh: &Mesh, c: &Crossings) -> Vec<bool> {
        let mut marks = c.vertices();
        if let Some(area) = self.fill {
            p.put_out(b"mrisMarkIntersections(): Filling any holes\n");
            let (n, _) = fill_holes(p, mesh, &mut marks, area);
            p.put_out(format!("  Found {n} holes\n").as_bytes());
        }
        marks
    }

    /// `MRISremoveIntersections`: the vertices of faces that cut others drawn to the middle of their neighbours until none does, for 102
    /// rounds, or until 16 brought nothing; the best positions stay. `first`: the crossing faces as they are. Whether a vertex moved.
    pub fn remove(
        &self,
        p: &mut Process,
        mesh: &Arc<Mesh>,
        at: &mut [Four],
        first: &Crossings,
    ) -> Result<bool, Stop> {
        let listed = |marks: Vec<bool>| -> Vec<u32> {
            (0u32..)
                .zip(marks)
                .filter(|(_, m)| *m)
                .map(|(v, _)| v)
                .collect()
        };
        let mut c = first.clone();
        c.again(p, at);
        self.marked(p, mesh, &c);
        let mut count = c.count();
        if count == 0 {
            return Ok(false);
        }
        p.put_out(b"removing intersecting faces\n");
        c.again(p, at);
        let mut moving = listed(self.marked(p, mesh, &c));
        let (mut before, mut least) = (at.len(), at.len());
        let mut best = at.to_vec();
        let mut idle = 0;
        const LAST: usize = 101;
        for step in 0..=LAST {
            if count == 0 {
                break;
            }
            if count >= before {
                idle += 1;
                let t = format!("step {idle} with no progress (num={count}, old_num={before})\n");
                p.put_out(t.as_bytes());
                if idle > 15 {
                    break;
                }
            } else {
                idle = 0;
                if count < least {
                    least = count;
                    best.copy_from_slice(at);
                }
            }
            before = count;
            p.put_out(format!("{step:03}: {count} intersecting\n").as_bytes());
            bubble(
                p,
                mesh,
                at,
                &moving,
                self.order,
                100,
                self.watched,
                self.threads,
            );
            if step == LAST {
                // (what that move did is not looked at any more: observed)
                break;
            }
            c.moved(p, at, &moving)?;
            moving = listed(self.marked(p, mesh, &c));
            count = c.count();
        }
        if count > least {
            at.copy_from_slice(&best);
            c.look(p, at);
            count = c.count();
        }
        p.put_out(format!("terminating search with {count} intersecting\n").as_bytes());
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    use super::*;

    /// A sheet of `n` by `n` squares, each cut in two, folded back over itself and shaken.
    fn sheet(n: u32, draw: &mut impl FnMut() -> f32) -> (Arc<Mesh>, Vec<Four>) {
        let faces = (0..n - 1)
            .flat_map(|i| (0..n - 1).map(move |j| i * n + j))
            .flat_map(|v| [[v, v + 1, v + n], [v + 1, v + n + 1, v + n]])
            .collect();
        let at = (0..n * n)
            .map(|v| {
                let (i, j) = ((v / n) as f32, (v % n) as f32);
                let fold = (i - n as f32 / 2.0).abs();
                [
                    0.8 * fold + 0.4 * draw(),
                    0.8 * j + 0.4 * draw(),
                    0.05 * i + 0.4 * draw(),
                    0.0,
                ]
            })
            .collect();
        (Arc::new(Mesh::new((n * n) as usize, faces)), at)
    }

    /// Step after step the faces known to cross are those a look at the whole surface finds, on one thread and on three.
    #[test]
    fn followed_beside_looked_at() {
        let mut state = 11u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32 - 0.5
        };
        let (mesh, mut at) = sheet(60, &mut draw);
        let mut p = Process::silent(Environment::default(), UpstreamDefects::Fix);
        let mut both = [1, 3].map(|n| Crossings::of(&mut p, &mesh, &at, None, n).expect("a look"));
        for step in 0..12 {
            let first = 60 * (4 * step + 3) as u32;
            let moved: Vec<u32> = (first..first + 90).step_by(1 + step % 3).collect();
            for &v in &moved {
                let q = &mut at[v as usize];
                (0..3).for_each(|k| q[k] += 1.5 * draw());
            }
            let want = crossing_faces(&mesh, &at, 1);
            assert!(want.contains(&true));
            for c in &mut both {
                c.moved(&mut p, &at, &moved).expect("a look");
                assert!(c.crosses == want, "{step}");
            }
        }
    }

    /// A sheet drawn apart; faces that are gone cut nothing.
    #[test]
    fn drawn_apart() {
        let mut state = 5u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32 - 0.5
        };
        let (mesh, at) = sheet(14, &mut draw);
        let mut p = Process::silent(Environment::default(), UpstreamDefects::Fix);
        let c = Crossings::of(&mut p, &mesh, &at, None, 1).expect("a look");
        let how = Untangling {
            fill: None,
            watched: -1,
            order: Order::Read,
            threads: 1,
        };
        let mut moved = at.clone();
        assert!(how.remove(&mut p, &mesh, &mut moved, &c).expect("a way"));
        let left = Crossings::of(&mut p, &mesh, &moved, None, 1).expect("a look");
        assert!(left.count() < c.count());
        let gone: Vec<i8> = c.crosses.iter().map(|c| i8::from(*c)).collect();
        let none = Crossings::of(&mut p, &mesh, &at, Some(&gone), 1).expect("a look");
        assert_eq!((c.count() > 0, none.count()), (true, 0));
    }
}
