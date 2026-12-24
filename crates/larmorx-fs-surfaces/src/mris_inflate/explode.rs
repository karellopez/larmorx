// SPDX-License-Identifier: Apache-2.0
//! `-explode` (`specs/mris_inflate.md` §4 "The tear", §9): a vertex too far from its neighbours loses its links to them. FreeSurfer's
//! program stops at the first step that would tear, by an assertion about distances it did not release (FS-1307); so does this one.

use larmorx_core::defects::{FS_1307, FS_1308};
use larmorx_fs_core::process::BUILD_ROOT;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Shape;

use super::options::text;

/// The links of a surface as they are torn.
struct Links<'a> {
    faces: &'a [[u32; 3]],
    near: Vec<Vec<u32>>,
    faces_of: Vec<Vec<u32>>,
    ripped: Vec<bool>,
    ripped_faces: Vec<bool>,
}

impl Links<'_> {
    /// The link between two vertices taken away, and with it the faces that hold both; a vertex without a face left goes too.
    fn cut(&mut self, a: u32, b: u32) {
        for (v, w) in [(a, b), (b, a)] {
            let near = &mut self.near[v as usize];
            if let Some(i) = near.iter().position(|&x| x == w) {
                near.remove(i);
            }
        }
        for &f in &self.faces_of[a as usize] {
            if self.faces[f as usize].contains(&b) {
                self.ripped_faces[f as usize] = true;
            }
        }
        for v in [a, b] {
            let v = v as usize;
            if self.faces_of[v]
                .iter()
                .all(|&f| self.ripped_faces[f as usize])
            {
                self.ripped[v] = true;
            }
        }
    }
}

/// The first step of an inflation that tears: its lines, and the end.
pub(crate) fn first_step(p: &mut Process, s: &Shape, threshold: f64) -> Stop {
    let n = s.vertices();
    let near = s.mesh.neighbours();
    let corners = s.mesh.corners();
    let mut l = Links {
        faces: s.mesh.faces(),
        near: (0..n).map(|v| near.of(v).to_vec()).collect(),
        faces_of: (0..n)
            .map(|v| corners.of(v).iter().map(|c| c.face() as u32).collect())
            .collect(),
        ripped: vec![false; n],
        ripped_faces: vec![false; s.mesh.faces().len()],
    };
    let reproduce = p.mode().reproduce();
    let (mut most, mut torn) = (0f64, 0);
    for v in 0..n {
        let near = l.near[v].clone();
        if near.is_empty() {
            continue;
        }
        let far = |w: u32| {
            let d: [f64; 3] =
                std::array::from_fn(|k| f64::from(s.at[w as usize][k]) - f64::from(s.at[v][k]));
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        };
        let stress = near.iter().map(|&w| far(w)).sum::<f64>() / near.len() as f64;
        if stress > most {
            most = stress;
        }
        if stress >= threshold {
            torn += 1;
            // FreeSurfer walks along a list that gets shorter: every other link stays
            for &w in near.iter().step_by(if reproduce { 2 } else { 1 }) {
                l.cut(v as u32, w);
            }
        }
    }
    if torn > 0 {
        let how = if reproduce {
            "every other one, as FreeSurfer's"
        } else {
            "all of them (FreeSurfer: every other one)"
        };
        p.note(
            &FS_1308,
            format!("the links of a torn vertex removed: {how}"),
        );
    }
    for v in 0..n {
        if l.ripped[v] {
            for &f in &l.faces_of[v] {
                l.ripped_faces[f as usize] = true;
            }
        }
    }
    let faces = l.faces.len();
    let two = |v: f64| text("%2.2f", v);
    let mut t = format!(
        "max stress = {}, nrip = {torn}, nv = {n}, nf = {faces}\n",
        two(most)
    );
    if threshold < 0.0 {
        t += &format!("!!!!!!!!! setting thresh flag to {}\n", two(most));
    }
    let there = |v: usize| !l.ripped[v];
    let v = (0..n).filter(|&v| there(v)).count() as i64;
    let f = l.ripped_faces.iter().filter(|r| !**r).count() as i64;
    let e: usize = (0..n)
        .filter(|&v| there(v))
        .map(|v| {
            let later = |w: &&u32| **w as usize > v && there(**w as usize);
            l.near[v].iter().filter(later).count()
        })
        .sum();
    let euler = v - e as i64 + f;
    t += &format!(
        "euler # = v-e+f = 2g-2: {v} - {e} + {f} = {euler} --> {} holes\n",
        2 - euler
    );
    p.put_out(t.as_bytes());
    p.note(
        &FS_1307,
        "the surface cannot be renumbered while it holds distances: the program ends, as FreeSurfer's",
    );
    p.assert_failed(
        format!("{BUILD_ROOT}/utils/mrisurf_topology.cpp").as_bytes(),
        2859,
        b"!mris->dist_alloced_flags",
    )
}
