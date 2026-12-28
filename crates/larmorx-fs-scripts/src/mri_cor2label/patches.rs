// SPDX-License-Identifier: Apache-2.0
//! A label on a surface: its largest patch and the holes in it, rings of neighbours added and taken off (`specs/freesurfer-surfio.md` §128.3,
//! §132.7).

use larmorx_core::defects::FS_902;
use larmorx_fs_core::labels::{Label, LabelPoint};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_volumes::text::doubles;

use crate::CRASHED;

/// The vertices that a label holds.
fn held(s: &Surface, label: &Label) -> Vec<bool> {
    let mut held = vec![false; s.mesh.vertices()];
    for q in label.points().iter().filter(|q| q.deleted == 0) {
        held[q.vno as usize] = true;
    }
    held
}

/// A vertex as a point.
fn point(s: &Surface, v: usize, stat: f32) -> LabelPoint {
    let [x, y, z] = s.position.at(v);
    LabelPoint {
        vno: v as i32,
        x,
        y,
        z,
        stat,
        ..LabelPoint::default()
    }
}

/// Rings of neighbours added, each ring's vertices in order behind those there are.
pub(super) fn dilate(s: &Surface, label: &mut Label, rings: i32) {
    let mut held = held(s, label);
    let mut edge: Vec<usize> = (0..held.len()).filter(|&v| held[v]).collect();
    for _ in 0..rings {
        let mut new: Vec<usize> = Vec::new();
        for &v in &edge {
            for &u in s.mesh.neighbours().of(v) {
                if !std::mem::replace(&mut held[u as usize], true) {
                    new.push(u as usize);
                }
            }
        }
        new.sort_unstable();
        label.places.extend(new.iter().map(|&v| point(s, v, 0.0)));
        edge = new;
    }
    label.n_points = label.places.len() as i32;
}

/// Rings of vertices taken off: those beside a vertex that the label does not hold.
pub(super) fn erode(s: &Surface, label: &mut Label, rings: i32) {
    for _ in 0..rings {
        let held = held(s, label);
        for q in label.places.iter_mut().filter(|q| q.deleted == 0) {
            let beside = s.mesh.neighbours().of(q.vno as usize);
            q.deleted = u8::from(beside.iter().any(|&u| !held[u as usize]));
        }
    }
}

/// The rings of neighbours around the label in its place. (What an erosion took off belongs to neither.)
pub(super) fn ring(s: &Surface, label: &mut Label, rings: i32) {
    let mut inner = vec![false; s.mesh.vertices()];
    for q in label.points() {
        inner[q.vno as usize] = true;
    }
    dilate(s, label, rings);
    label.places.retain(|q| !inner[q.vno as usize]);
    label.n_points = label.places.len() as i32;
}

/// The largest patch of what the label leaves out stays out, and the rest of it comes in; then the label's largest patch alone stays.
pub(super) fn clean(
    p: &mut Process,
    s: &Surface,
    shape: &Shape,
    label: &mut Label,
) -> Result<(), Stop> {
    let mut stat = vec![0f32; s.mesh.vertices()];
    for q in label.points() {
        stat[q.vno as usize] = q.stat;
    }
    p.put_out(b"Removing label holes\n");
    let outside: Vec<bool> = held(s, label).iter().map(|h| !h).collect();
    let outside = largest(p, s, shape, &outside)?;
    let inside: Vec<bool> = outside.iter().map(|o| !o).collect();
    p.put_out(b"Removing label islands\n");
    let inside = largest(p, s, shape, &inside)?;
    let kept = (0..inside.len()).filter(|&v| inside[v]);
    label.places = kept.map(|v| point(s, v, stat[v])).collect();
    label.n_points = label.places.len() as i32;
    Ok(())
}

/// A connected patch of vertices: its first vertex, its area as a sum in the vertices' order, how many vertices it has.
struct Patch {
    first: usize,
    area: f32,
    count: usize,
}

/// The patch with the most vertices of those marked, with FreeSurfer's table of all (the largest area first).
fn largest(
    p: &mut Process,
    s: &Surface,
    shape: &Shape,
    marked: &[bool],
) -> Result<Vec<bool>, Stop> {
    const LINE: &[u8] = b"-------------------------------------\n";
    // each vertex's patch, from 1
    let mut of = vec![0usize; marked.len()];
    let mut patches: Vec<Patch> = Vec::new();
    let mut open = Vec::new();
    for first in 0..marked.len() {
        if marked[first] && of[first] == 0 {
            let k = patches.len() + 1;
            of[first] = k;
            open.push(first);
            while let Some(v) = open.pop() {
                for &u in s.mesh.neighbours().of(v) {
                    let u = u as usize;
                    if marked[u] && of[u] == 0 {
                        of[u] = k;
                        open.push(u);
                    }
                }
            }
            patches.push(Patch {
                first,
                area: 0.0,
                count: 0,
            });
        }
    }
    let group = s.group_vertex_area.as_deref();
    for (v, &k) in of.iter().enumerate().filter(|(_, k)| **k > 0) {
        let patch = &mut patches[k - 1];
        patch.area += group.map_or(shape.area[v], |a| a[v]);
        patch.count += 1;
    }
    if patches.is_empty() {
        p.put_out(&[LINE, LINE].concat());
        if p.mode().reproduce() {
            p.note(&FS_902, "FreeSurfer's crash");
            return Err(Stop::Exit(CRASHED));
        }
        p.note(&FS_902, "a label without points");
        return Ok(vec![false; marked.len()]);
    }
    let mut order: Vec<usize> = (0..patches.len()).collect();
    order.sort_by(|&a, &b| patches[b].area.total_cmp(&patches[a].area));
    let mut text = LINE.to_vec();
    for (k, &at) in order.iter().enumerate() {
        let q = &patches[at];
        let (first, count) = (q.first, q.count);
        text.extend(format!("{k:4}  {:4}  ", k + 1).bytes());
        text.extend(doubles("%8.4f", &[1.0]));
        text.extend(format!("  {first:6}    ").bytes());
        text.extend(doubles("%6.2f", &[q.area.into()]));
        text.extend(format!("  {count:4}  ").bytes());
        let [x, y, z] = s.position.at(first).map(f64::from);
        text.extend(doubles(" %5.1f %5.1f %5.1f", &[x, y, z]));
        text.extend(doubles("   %5.1f %5.1f %5.1f\n", &[0.0; 3]));
    }
    text.extend_from_slice(LINE);
    let mut best = 0;
    for (k, &at) in order.iter().enumerate() {
        text.extend(format!("{} \n", patches[at].count).bytes());
        if patches[at].count > patches[order[best]].count {
            best = k;
        }
    }
    let most = order[best];
    text.extend(format!("n = {best} {}\n", patches[most].count).bytes());
    p.put_out(&text);
    Ok(of.into_iter().map(|k| k == most + 1).collect())
}
