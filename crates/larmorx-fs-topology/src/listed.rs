// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's lists of the faces in each voxel where they fall short (`specs/freesurfer-surfio.md` §136.1, §136.2, §136.8): faces a metre
//! or more from the origin (FS-910), faces in more than 10,000 voxels (FS-911). Everywhere else [`larmorx_fs_surf::crossing`] says the same
//! without lists.

use std::collections::{HashMap, HashSet};

use larmorx_fs_core::Process;
use larmorx_fs_core::process::codes;
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::crossing::{
    Triangle, Voxel, corners, share_a_corner, triangles_meet, voxel, voxels_of,
};
use larmorx_fs_surf::shape::Four;

/// The table's voxels on an axis, the origin's in the middle.
const TABLE: i32 = 2000;
/// The most voxels a face is listed in.
const MOST: usize = 10_000;

/// FreeSurfer's walk over a face: every voxel it lists, those listed before too, in its order.
fn walk(t: &Triangle, mut add: impl FnMut(Voxel)) {
    let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let square = |a: [f64; 3]| a[0] * a[0] + a[1] * a[1] + a[2] * a[2];
    // the box between two voxels, the first left out
    let between = |from: Voxel, to: Voxel, add: &mut dyn FnMut(Voxel)| {
        let along = |k: usize| {
            let step = (to[k] - from[k]).signum();
            (0..=(to[k] - from[k]).abs()).map(move |i| from[k] + i * step)
        };
        for x in along(0) {
            for y in along(1) {
                for z in along(2).filter(|&z| [x, y, z] != from) {
                    add([x, y, z]);
                }
            }
        }
    };
    let [a, b, c] = *t;
    let (ab, ac) = (less(a, b), less(a, c));
    let (sb, sc) = (square(ab), square(ac));
    let steps = (2.0 * if sb >= sc { sb } else { sc }.sqrt())
        .ceil()
        .max(1.0);
    let (db, dc) = (ab.map(|d| d / steps), ac.map(|d| d / steps));
    let (mut p, mut q) = (b, c);
    let mut at = [voxel(p), voxel(q)];
    at.into_iter().for_each(&mut add);
    for step in 0..=steps as usize {
        if step > 0 {
            for k in 0..3 {
                p[k] += db[k];
                q[k] += dc[k];
            }
        }
        let now = [voxel(p), voxel(q)];
        for (from, to) in at.iter().zip(now).filter(|(f, t)| *f != t) {
            between(*from, to, &mut add);
        }
        at = now;
        if now[0] == now[1] {
            continue;
        }
        let rung = less(q, p);
        let pieces = (2.0 * square(rung).sqrt()).ceil().max(1.0);
        let d = rung.map(|r| r * (0.9995 / pieces));
        let (mut r, mut from) = (p, now[0]);
        for _ in 0..pieces as usize {
            for k in 0..3 {
                r[k] += d[k];
            }
            let to = voxel(r);
            if to != from {
                between(from, to, &mut add);
                from = to;
            }
        }
    }
}

/// The voxels in the box of a face.
fn room(t: &Triangle) -> f64 {
    let along = |k: usize| {
        let (low, high) = (
            t[0][k].min(t[1][k]).min(t[2][k]),
            t[0][k].max(t[1][k]).max(t[2][k]),
        );
        high.floor() - low.floor() + 1.0
    };
    along(0) * along(1) * along(2)
}

/// Whether a face's box holds more voxels than a list.
fn is_large(t: &Triangle) -> bool {
    room(t) > MOST as f64
}

/// Whether the box of any of these faces holds more than `most` voxels.
pub(crate) fn any_larger(faces: &[[u32; 3]], at: &[Four], most: f64) -> bool {
    faces.iter().any(|f| room(&corners(at, f)) > most)
}

/// Whether any face of these is in more voxels than FreeSurfer's list holds.
pub(crate) fn any_too_large(faces: &[[u32; 3]], at: &[Four]) -> bool {
    faces.iter().map(|f| corners(at, f)).any(|t| {
        is_large(&t) && {
            let mut all = HashSet::new();
            walk(&t, |v| {
                all.insert(v);
            });
            all.len() > MOST
        }
    })
}

/// The voxels of a face FreeSurfer has room for, and the lines about the others.
fn list(t: &Triangle) -> (Vec<Voxel>, Vec<Voxel>) {
    let (mut kept, mut lost) = (Vec::new(), Vec::new());
    if !is_large(t) {
        voxels_of(t, &mut kept);
        return (kept, lost);
    }
    let mut known = HashSet::new();
    walk(t, |v| {
        if known.contains(&v) {
        } else if kept.len() == MOST {
            lost.push(v);
        } else {
            known.insert(v);
            kept.push(v);
        }
    });
    (kept, lost)
}

/// One line for each voxel a list had no room for.
fn tell<'a>(p: &mut Process, lost: impl Iterator<Item = &'a Voxel>) {
    for [x, y, z] in lost {
        let t = format!("mhtVoxelList_Add({x}, {y}, {z}): complete list too big!");
        p.put_err(format!("{t}\n").as_bytes());
        p.error_printf(codes::NO_MEMORY, t.as_bytes());
    }
}

/// The voxels of each face that is in more of them than FreeSurfer's list holds, as far as they are in it; the others told.
pub(crate) fn cut_short(p: &mut Process, mesh: &Mesh, at: &[Four]) -> HashMap<u32, Vec<Voxel>> {
    let mut short = HashMap::new();
    for (f, t) in mesh.faces().iter().enumerate() {
        let t = corners(at, t);
        if is_large(&t) {
            let (kept, lost) = list(&t);
            if !lost.is_empty() {
                tell(p, lost.iter());
                short.insert(f as u32, kept);
            }
        }
    }
    short
}

/// FreeSurfer's answer for the faces that cut others where they lie beyond its table or its lists: the voxels at the table's edge hold
/// what lies beyond them, and none beyond is looked at; what finds no room in a list is told (each face when it is listed, and again when it
/// is looked at) and left out.
pub(crate) fn as_freesurfer(p: &mut Process, mesh: &Mesh, at: &[Four], crosses: &mut [bool]) {
    let faces = mesh.faces();
    let mut told = Vec::new();
    let mut of: Vec<(usize, Triangle, Vec<Voxel>)> = Vec::new();
    for (f, crosses) in crosses.iter().enumerate() {
        let t = corners(at, &faces[f]);
        if *crosses || is_large(&t) {
            let (kept, lost) = list(&t);
            told.extend(lost);
            if *crosses {
                of.push((f, t, kept));
            }
        }
    }
    tell(p, told.iter().chain(&told));
    let inside = |v: &&Voxel| v.iter().all(|c| (0..TABLE).contains(c));
    for (f, t, own) in &of {
        let own: HashSet<Voxel> = own.iter().filter(inside).copied().collect();
        crosses[*f] = of.iter().any(|(g, u, theirs)| {
            !share_a_corner(&faces[*f], &faces[*g])
                && triangles_meet(t, u)
                && theirs
                    .iter()
                    .any(|w| own.contains(&w.map(|c| c.clamp(0, TABLE - 1))))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The walk lists the voxels the library lists, each first where it does.
    #[test]
    fn the_same_voxels() {
        let mut state = 7u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(state >> 8) / f64::from(1 << 24) * 9.0 - 4.5
        };
        for _ in 0..200 {
            let t: Triangle = std::array::from_fn(|_| std::array::from_fn(|_| draw()));
            let mut want = Vec::new();
            voxels_of(&t, &mut want);
            let mut got = Vec::new();
            walk(&t, |v| {
                if !got.contains(&v) {
                    got.push(v);
                }
            });
            assert_eq!(got, want);
        }
    }
}
