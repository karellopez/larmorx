// SPDX-License-Identifier: Apache-2.0
//! What is done to the corrected surface once its patches are in it (`specs/mris_fix_topology.md` §4e, §4f step 7): the soap bubble, long
//! edges divided, and the look at which way its faces turn.

use larmorx_fs_core::process::BUILD_ROOT;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Four;

use super::corrected::{Corrected, corner};
use super::options::text;

/// Rounds in which each vertex that is `free` moves to the mean of itself and its neighbours (`specs/freesurfer-surfio.md` §146.1);
/// what happens to the vertex `watched` is told.
pub(crate) fn soap_bubble(
    p: &mut Process,
    c: &mut Corrected,
    free: &[bool],
    rounds: i32,
    watched: i32,
) {
    let list: Vec<usize> = (0..free.len())
        .filter(|&v| free[v] && !c.ripped[v])
        .collect();
    let shown = usize::try_from(watched).ok().filter(|&v| v < free.len());
    let one = |v: f32| text("%2.1f", v.into());
    let point = |q: &Four| format!("({}, {}, {})", one(q[0]), one(q[1]), one(q[2]));
    let mut mark = vec![0; free.len()];
    for (m, f) in mark.iter_mut().zip(free) {
        *m = i32::from(!f);
    }
    for i in 0..rounds {
        if let Some(v) = shown.filter(|&v| mark[v] != 1) {
            let mut t = format!(
                "v {v} @ {} will be moved during soap bubble:\n",
                point(&c.original[v])
            );
            for (k, &w) in c.near[v].iter().enumerate() {
                let (m, q) = (mark[w as usize], &c.original[w as usize]);
                t += &format!("\tnbr {k}={w}, marked = {m}, {}\n", point(q));
            }
            p.put_out(t.as_bytes());
        }
        let next: Vec<Four> = list
            .iter()
            .map(|&v| {
                let q = c.original[v];
                let mut m = [q[0], q[1], q[2]];
                let mut n = 1f32;
                for &w in &c.near[v] {
                    if !c.ripped[w as usize] {
                        let q = c.original[w as usize];
                        (0..3).for_each(|k| m[k] += q[k]);
                        n += 1.0;
                    }
                }
                [m[0] / n, m[1] / n, m[2] / n, 0.0]
            })
            .collect();
        for (&v, q) in list.iter().zip(&next) {
            if shown == Some(v) {
                let t = format!(
                    "iter {i}: moving v {v} from {} --> {}\n",
                    point(q),
                    point(&c.original[v])
                );
                p.put_out(t.as_bytes());
            }
            c.original[v] = *q;
            mark[v] = 2;
        }
    }
}

/// Edges longer than 12, 6, 3 and 1.5 mm divided in their middles, the faces beside them in two.
pub(crate) fn divide_long_edges(p: &mut Process, c: &mut Corrected) -> Result<(), Stop> {
    // (room for half as many again: FreeSurfer's)
    let most = [c.original.len() * 3 / 2, c.faces.len() * 3 / 2];
    for long in [12f32, 6.0, 3.0, 1.5] {
        loop {
            let mut divided = false;
            let mut v = 0;
            while v < c.original.len() {
                for k in 0..c.near[v].len() {
                    let w = c.near[v][k];
                    let (a, b) = (c.original[v], c.original[w as usize]);
                    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                    let far = ((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt();
                    if far > long {
                        if c.original.len() >= most[0] || c.faces.len() + 1 >= most[1] {
                            let file = format!("{BUILD_ROOT}/utils/mrisurf_topology.cpp");
                            let test = b"!(v1->ripflag || v2->ripflag || mris->nvertices >= mris->max_vertices || mris->nfaces >= (mris->max_faces - 1))";
                            return Err(p.assert_failed(file.as_bytes(), 2277, test));
                        }
                        let new = c.original.len();
                        divide(c, v as u32, w);
                        if c.corners[new].is_empty() {
                            // (an edge no face has: the new vertex has neither faces nor neighbours)
                            p.put_err(format!("empty vertex ({v} <-- {new} --> {w}!\n").as_bytes());
                        }
                        divided = true;
                    }
                }
                v += 1;
            }
            if !divided {
                break;
            }
        }
    }
    Ok(())
}

/// The edge between `a` and `b` divided.
fn divide(c: &mut Corrected, a: u32, b: u32) {
    let new = c.original.len() as u32;
    let (x, y) = (a as usize, b as usize);
    let both = |at: &mut Vec<Four>| {
        let (p, q) = (at[x], at[y]);
        at.push(std::array::from_fn(|k| (p[k] + q[k]) / 2.0));
    };
    both(&mut c.original);
    both(&mut c.sphere);
    both(&mut c.current);
    c.normal.push([0.0; 4]);
    c.reached.push(0);
    c.was.push([c.was[x][0], c.was[y][0]]);
    c.ripped.push(false);
    let split: Vec<usize> = c.corners[x]
        .iter()
        .map(|k| k.face())
        .filter(|&f| c.faces[f].contains(&b))
        .collect();
    let mut faces = split.clone();
    for &f in &split {
        let g = c.faces.len();
        let old = c.faces[f];
        c.faces[f] = old.map(|v| if v == b { new } else { v });
        let added = old.map(|v| if v == a { new } else { v });
        c.faces.push(added);
        for (k, &v) in added.iter().enumerate() {
            if v == b {
                for q in c.corners[y].iter_mut().filter(|q| q.face() == f) {
                    *q = corner(g, k);
                }
            } else if v != new {
                c.near[v as usize].push(new);
                c.corners[v as usize].push(corner(g, k));
            }
        }
        faces.push(g);
    }
    for (own, other) in [(x, b), (y, a)] {
        for w in c.near[own].iter_mut().filter(|w| **w == other) {
            *w = new;
        }
    }
    let mut near: Vec<u32> = Vec::new();
    let mut corners = Vec::new();
    for &f in &faces {
        let t = c.faces[f];
        let k = (0..3).find(|&k| t[k] == new).unwrap_or(0);
        corners.push(corner(f, k));
        for w in [t[(k + 2) % 3], t[(k + 1) % 3]] {
            if !near.contains(&w) {
                near.push(w);
            }
        }
    }
    c.near.push(near);
    c.corners.push(corners);
}

/// What the look at the faces' directions found: a code per vertex, how many edges two faces run through the same way (each counted from
/// both ends).
pub(crate) struct Turned {
    pub codes: Vec<f32>,
    pub count: usize,
}

/// Looks at every edge from both its ends: whether its two faces run through it in opposite directions, as two that look the same way do.
pub(crate) fn turned(p: &mut Process, c: &Corrected) -> Turned {
    let (near, corners, faces) = (&c.near, &c.corners, &c.faces);
    let mut r = Turned {
        codes: vec![0.0; near.len()],
        count: 0,
    };
    for (v, list) in near.iter().enumerate() {
        if c.ripped[v] {
            continue;
        }
        let mut t = String::new();
        if list.is_empty() {
            t += &format!("vertex {v} without neighbors ! \n");
        }
        if corners[v].is_empty() {
            t += &format!("vertex {v} without faces ! \n");
        }
        for &w in list {
            let own = corners[v].iter().map(|k| k.face());
            let of: Vec<usize> = own.filter(|&f| faces[f].contains(&w)).collect();
            let edge = format!("edge ({v}<-->{w}) has");
            match of[..] {
                [] => t += &format!("{edge} no face !\n"),
                [f] => t += &format!("{edge} one single face {f} !\n"),
                [f, g] => {
                    let forth = |f: usize| {
                        let q = faces[f];
                        (0..3).any(|k| q[k] as usize == v && q[(k + 1) % 3] == w)
                    };
                    if forth(f) == forth(g) {
                        r.count += 1;
                        r.codes[v] = 1.0;
                        t += &format!(
                            "\ndefective orientation at vertex {v}({w}) with faces {f} and {g}\n"
                        );
                    }
                }
                [f, g, ..] => t += &format!("{edge} too many faces (at least : {f} {g}) !\n"),
            }
        }
        if !t.is_empty() {
            p.put_err(t.as_bytes());
        }
    }
    r
}
