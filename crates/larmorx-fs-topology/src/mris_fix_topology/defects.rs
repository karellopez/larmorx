// SPDX-License-Identifier: Apache-2.0
//! The defects: where the surface, spread over the sphere, folds over itself (`specs/mris_fix_topology.md` §3, steps 3 to 7).

use std::collections::HashMap;

use larmorx_core::defects::{FS_911, FS_1524};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::closeby::{Bounds, Closeby};
use larmorx_fs_surf::crossing::{Voxel, corners};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

use super::arcs::Arc;
use super::walk;
use crate::listed::{any_too_large, cut_short};

/// A region of the surface that is taken out and spanned anew.
#[derive(Clone, Debug, Default)]
pub(crate) struct Defect {
    pub vertices: Vec<u32>,
    /// Which of them may be used again.
    pub kept: Vec<bool>,
    /// The ring around it; and that ring with the one around it.
    pub border: Vec<u32>,
    pub hull: Vec<u32>,
}

/// What the look at every face found.
pub(crate) struct Folded {
    /// The vertices of faces that cross another one, and those of edges not in two faces.
    pub vertices: Vec<bool>,
    pub faces: usize,
}

/// How many faces a list holds in FreeSurfer.
const MOST_FACES: u32 = 1000;

/// The edges of the faces whose number of faces is not two mark their ends.
fn mark_odd_edges(mesh: &Mesh, marked: &mut [bool]) {
    let (near, corner) = (mesh.neighbours(), mesh.corners());
    for v in 0..mesh.vertices() {
        for &w in near.of(v) {
            if (w as usize) < v {
                continue;
            }
            let faces = corner
                .of(v)
                .iter()
                .filter(|c| mesh.faces()[c.face()].contains(&w))
                .count();
            if faces != 2 {
                marked[v] = true;
                marked[w as usize] = true;
            }
        }
    }
}

/// The voxels FreeSurfer looks into around a face: from its box's low corner in steps of half a millimetre, each place rounded to single
/// precision. Of the last voxel on an axis it may see nothing.
#[inline(always)]
fn walked(t: &[[f64; 3]; 3]) -> [Voxel; 2] {
    let at = |c: f64| (c as f32 + 1000.0f32) as i32;
    let mut low = [0; 3];
    let mut high = [0; 3];
    for k in 0..3 {
        let l = t[0][k].min(t[1][k]).min(t[2][k]);
        let h = t[0][k].max(t[1][k]).max(t[2][k]);
        low[k] = at(l);
        high[k] = at(l + 0.5 * ((h - l) / 0.5).floor());
    }
    [low, high]
}

/// The faces whose edges cross another face's on the sphere, as FreeSurfer finds them (`specs/freesurfer-surfio.md` §158.11): those it
/// looks at are the faces listed in a voxel its walk around the face passes.
pub(crate) fn folded(
    p: &mut Process,
    mesh: &Mesh,
    at: &[Four],
    threads: usize,
) -> Result<Folded, Stop> {
    let faces = mesh.faces();
    // (a face in more than 10,000 voxels is not in all of them there)
    let mut short = HashMap::new();
    if any_too_large(faces, at) {
        p.note(&FS_911, "a face in more than 10,000 voxels of the sphere");
        if p.mode().reproduce() {
            short = cut_short(p, mesh, at);
        }
    }
    p.put_err(b"marking ambiguous vertices...\n");
    let mut marked = vec![false; mesh.vertices()];
    mark_odd_edges(mesh, &mut marked);
    // arcs that cross do so on the sphere, a little above both faces' boxes
    let mut boxes = vec![Bounds::NONE; faces.len()];
    each(threads, pieces(&mut boxes, 8192), |(first, to)| {
        for (to, f) in to.iter_mut().zip(&faces[first..]) {
            let t = corners(at, f);
            let b = larmorx_fs_surf::crossing::around(&t);
            let long = (0..3).fold(0f32, |s, k| s + (b.high[k] - b.low[k]).powi(2));
            // (the arc's height over a chord of that length, and a hair more)
            *to = b.grown(long / 700.0 + 2e-3);
        }
    });
    // (a list of pairs that leaves out none for a corner in common)
    let apart: Vec<[u32; 3]> = (0..faces.len() as u32)
        .map(|f| [3 * f, 3 * f + 1, 3 * f + 2])
        .collect();
    let close = Closeby::new(&boxes, &apart, threads);
    drop(boxes);
    let found = close.pairs(&apart, threads, |pairs, to: &mut Vec<[u32; 2]>| {
        let mut arcs = [Arc::default(); 3];
        let mut last = u32::MAX;
        for &[f, g] in pairs {
            let (a, b) = (faces[f as usize], faces[g as usize]);
            let edge = |t: &[u32; 3], k: usize| [t[k], t[(k + 1) % 3]];
            let arc = |[v, w]: [u32; 2]| Arc::new(&at[v as usize], &at[w as usize]);
            if f != last {
                arcs = [0, 1, 2].map(|k| arc(edge(&a, k)));
                last = f;
            }
            let (mut there, mut back) = (false, false);
            for m in 0..3 {
                let u = edge(&b, m);
                let mut other = None;
                for (n, own) in arcs.iter().enumerate() {
                    let e = edge(&a, n);
                    if e.contains(&u[0]) || e.contains(&u[1]) {
                        continue;
                    }
                    let other = other.get_or_insert_with(|| arc(u));
                    there |= own.crosses(other);
                    back |= other.crosses(own);
                }
            }
            if !(there || back) {
                continue;
            }
            let (t, u) = (corners(at, &a), corners(at, &b));
            let seen = |walker: &[[f64; 3]; 3], (g, listed): (u32, &[[f64; 3]; 3])| {
                let [low, high] = walked(walker);
                let within = |v: &Voxel| (0..3).all(|k| low[k] <= v[k] && v[k] <= high[k]);
                match short.get(&g) {
                    Some(list) => list.iter().any(within),
                    None => walk::meets(listed, &low, &high),
                }
            };
            if there && seen(&t, (g, &u)) {
                to.push([f, g]);
            }
            if back && seen(&u, (f, &t)) {
                to.push([g, f]);
            }
        }
    });
    let mut others = vec![0u32; faces.len()];
    for &[f, g] in found.iter().flatten() {
        others[f as usize] += 1;
        for v in faces[f as usize].iter().chain(&faces[g as usize]) {
            marked[*v as usize] = true;
        }
    }
    // (the list holds the face itself too)
    if others.iter().any(|&n| n + 1 >= MOST_FACES) {
        p.error_exit(codes::BAD_PARM, b"Too many faces")?;
        return Err(Stop::Exit(1));
    }
    Ok(Folded {
        vertices: marked,
        faces: others.iter().filter(|&&n| n > 0).count(),
    })
}

/// The connected regions of the marked vertices, each with the ring around it.
pub(crate) fn segments(p: &mut Process, mesh: &Mesh, marked: &[bool]) -> Result<Vec<Defect>, Stop> {
    let all = segments_and(p, mesh, marked.to_vec(), |_, _| Ok(()))?;
    if all.len() > 25_000 {
        p.note(&FS_1524, "more than 25,000 defects, all kept");
    }
    Ok(all)
}

/// The same, each region changed as soon as it is found: the vertices it takes in are looked at no more.
pub(crate) fn segments_and(
    p: &mut Process,
    mesh: &Mesh,
    mut marked: Vec<bool>,
    mut change: impl FnMut(&mut Process, &mut Defect) -> Result<(), Stop>,
) -> Result<Vec<Defect>, Stop> {
    const MOST_VERTICES: usize = 899_999;
    let near = mesh.neighbours();
    let mut open = marked.clone();
    let mut met = vec![u32::MAX; marked.len()];
    let mut all = Vec::new();
    for v in 0..marked.len() {
        if !open[v] {
            continue;
        }
        open[v] = false;
        let mut d = Defect {
            vertices: vec![v as u32],
            ..Defect::default()
        };
        let mut i = 0;
        while i < d.vertices.len() {
            for &w in near.of(d.vertices[i] as usize) {
                if open[w as usize] {
                    open[w as usize] = false;
                    d.vertices.push(w);
                }
            }
            i += 1;
        }
        if d.vertices.len() >= MOST_VERTICES {
            p.error_exit(
                codes::BAD_PARM,
                b"mrisSegmentDefect: max number of defective vertices 900000 exceeded",
            )?;
            return Err(Stop::Exit(1));
        }
        for &u in &d.vertices {
            for &w in near.of(u as usize) {
                if !marked[w as usize] && met[w as usize] != all.len() as u32 {
                    met[w as usize] = all.len() as u32;
                    d.border.push(w);
                }
            }
        }
        d.kept = vec![true; d.vertices.len()];
        change(p, &mut d)?;
        for &u in &d.vertices {
            marked[u as usize] = true;
            open[u as usize] = false;
        }
        all.push(d);
    }
    Ok(all)
}

/// Defects that share a border made one, FreeSurfer's lines with it.
pub(crate) fn merge(p: &mut Process, mesh: &Mesh, mut all: Vec<Defect>) -> Vec<Defect> {
    p.put_err(b"analyzing neighboring defects...\n");
    let near = mesh.neighbours();
    let mut of = vec![0u32; mesh.vertices()];
    for (i, d) in all.iter().enumerate() {
        for &v in &d.vertices {
            of[v as usize] = i as u32 + 1;
        }
    }
    let mut count = vec![0u32; all.len()];
    let mut met = vec![0u32; mesh.vertices()];
    let mut turn = 0;
    for i in 0..all.len() {
        loop {
            let mut others = Vec::new();
            for &v in &all[i].border {
                for &w in near.of(v as usize) {
                    let j = of[w as usize];
                    if j != 0 && j != i as u32 + 1 {
                        if count[j as usize - 1] == 0 {
                            others.push(j - 1);
                        }
                        count[j as usize - 1] += 1;
                    }
                }
            }
            others.sort_unstable();
            let mut merged = false;
            for j in others {
                let j = j as usize;
                let n = std::mem::take(&mut count[j]);
                if n < 2 {
                    continue;
                }
                merged = true;
                p.put_err(format!("      -merging segment {j} into {i}\n").as_bytes());
                let other = std::mem::take(&mut all[j]);
                for &v in &other.vertices {
                    of[v as usize] = i as u32 + 1;
                }
                all[i].vertices.extend(other.vertices);
            }
            if !merged {
                break;
            }
            turn += 1;
            let d = &mut all[i];
            d.kept = vec![true; d.vertices.len()];
            d.border.clear();
            for &v in &d.vertices {
                for &w in near.of(v as usize) {
                    if of[w as usize] == 0 && met[w as usize] != turn {
                        met[w as usize] = turn;
                        d.border.push(w);
                    }
                }
            }
        }
    }
    all.retain(|d| !d.vertices.is_empty());
    p.put_err(format!("{} defects to be corrected \n", all.len()).as_bytes());
    all
}

/// Every kept vertex closer than the root of `limit` to an earlier kept one is kept no longer.
fn thin(d: &mut Defect, at: &[Four], limit: f64) {
    let place = |i: usize, d: &Defect| at[d.vertices[i] as usize];
    // the kept ones side by side
    let mut left: Vec<usize> = (0..d.vertices.len()).filter(|&i| d.kept[i]).collect();
    let mut points: Vec<Four> = left.iter().map(|&i| place(i, d)).collect();
    let mut i = 0;
    while i < left.len() {
        let q = points[i];
        let mut to = i + 1;
        for j in i + 1..left.len() {
            let p = points[j];
            let (x, y, z) = (p[0] - q[0], p[1] - q[1], p[2] - q[2]);
            let far = x * x + y * y + z * z;
            if f64::from(far) < limit {
                d.kept[left[j]] = false;
            } else {
                left[to] = left[j];
                points[to] = p;
                to += 1;
            }
        }
        left.truncate(to);
        points.truncate(to);
        i += 1;
    }
}

/// Which vertices of a defect may be used again, and its hull. `inside_out`: the vertices of faces of negative area on the sphere.
pub(crate) fn prepare(
    d: &mut Defect,
    mesh: &Mesh,
    sphere: &[Four],
    original: &[Four],
    inside_out: &[bool],
    keep: bool,
) {
    thin(d, sphere, 0.01);
    if !keep {
        thin(d, original, 0.75);
        for (kept, &v) in d.kept.iter_mut().zip(&d.vertices) {
            *kept &= !inside_out[v as usize];
        }
    }
    let near = mesh.neighbours();
    let mut own: Vec<u32> = d.vertices.iter().chain(&d.border).copied().collect();
    own.sort_unstable();
    d.hull = d.border.clone();
    let mut more: Vec<u32> = Vec::new();
    for &v in &d.border {
        for &w in near.of(v as usize) {
            if own.binary_search(&w).is_err() && !more.contains(&w) {
                more.push(w);
            }
        }
    }
    d.hull.extend(more);
}

/// The pairs of a defect's kept or border vertices that lie on top of each other.
pub(crate) fn coincident(d: &Defect, at: &[Four]) -> usize {
    let mut points: Vec<Four> = d
        .vertices
        .iter()
        .zip(&d.kept)
        .filter(|(_, k)| **k)
        .map(|(v, _)| v)
        .chain(&d.border)
        .map(|&v| at[v as usize])
        .collect();
    // (sorted along one axis, a point's equals are next to it)
    points.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    let mut pairs = 0;
    for (i, a) in points.iter().enumerate() {
        for b in &points[i + 1..] {
            if (a[0] - b[0]).abs() >= f32::EPSILON {
                break;
            }
            pairs += usize::from(
                (a[1] - b[1]).abs() < f32::EPSILON && (a[2] - b[2]).abs() < f32::EPSILON,
            );
        }
    }
    pairs
}
