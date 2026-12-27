// SPDX-License-Identifier: Apache-2.0
//! A finer surface (`mris_convert --upsample`, `specs/mris_convert.md` §2, step 3): every edge whose faces are still whole is cut at its
//! middle, and each of its faces becomes two. And what the program measures of an edge (`--max-edge-stat`).

use std::sync::Arc;

use larmorx_core::defects::{FS_2437, FS_2442};
use larmorx_core::glibc_qsort::merge_order;
use larmorx_core::math::acos;
use larmorx_core::x87::F80;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::filled;
use larmorx_fs_surf::{Columns, Hemisphere, Mesh, Surface};

use super::settle;
use crate::on_surface;

/// No face.
const NONE: u32 = u32::MAX;

/// What FreeSurfer still has of an earlier place of the surface: its lists of neighbours, and where its faces were measured.
#[derive(Default)]
pub(super) struct Before {
    pub lists: Option<Arc<Mesh>>,
    pub place: Option<Surface>,
    /// The surface is one that was made finer, not its file's.
    pub finer: bool,
}

/// An edge: its two ends and the faces that have it (on a border the second is [`NONE`]).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Edge {
    pub ends: [u32; 2],
    pub faces: [u32; 2],
}

impl Edge {
    pub fn has_two_faces(self) -> bool {
        self.faces[1] != NONE && self.faces[0] != NONE
    }
}

/// What the edges of a surface are, in FreeSurfer's order: around each vertex to the neighbours of a greater number.
pub(super) struct Edges {
    pub all: Vec<Edge>,
    /// The line about the edge at which FreeSurfer's table ends.
    pub stop: Option<String>,
}

/// The edges of a mesh; `before`: the mesh whose lists of neighbours FreeSurfer still has (it turns the faces round and leaves the lists).
pub(super) fn edges(p: &mut Process, mesh: &Mesh, before: Option<&Mesh>) -> Edges {
    let near = before.unwrap_or(mesh).neighbours();
    let own = |v: usize| near.of(v).iter().filter(move |&&u| u as usize >= v);
    let count = (0..mesh.vertices()).map(|v| own(v).count()).sum();
    let corners = mesh.corners();
    let mut all = Vec::with_capacity(count);
    let mut stop = None;
    let reproduce = p.mode().reproduce();
    for v in 0..mesh.vertices() {
        for &u in own(v) {
            let mut faces = [NONE; 2];
            let mut n = 0;
            for c in corners.of(v) {
                if mesh.faces()[c.face()].contains(&u) {
                    if n < 2 {
                        faces[n] = c.face() as u32;
                    }
                    n += 1;
                }
            }
            let ends = [v as u32, u];
            if n != 2 && stop.is_none() {
                stop = Some(if n < 2 {
                    format!("ERROR: MRISedges(): not enough faces {v} {u} k={n}\n")
                } else {
                    let (i, j) = third(mesh, ends);
                    format!("ERROR: MRISedges(): too many faces: {v} {u} n={i}, m={j}, k=2\n")
                });
                if reproduce {
                    // (what the table had there and after it: zeros)
                    let faces = faces.map(|f| if f == NONE { 0 } else { f });
                    all.push(Edge { ends, faces });
                    all.resize(count, Edge::default());
                    return Edges { all, stop };
                }
            }
            all.push(Edge { ends, faces });
        }
    }
    Edges { all, stop }
}

/// Where the lists of an edge's two ends have the third face that both have.
fn third(mesh: &Mesh, ends: [u32; 2]) -> (usize, usize) {
    let of = |v: u32| mesh.corners().of(v as usize);
    let mut n = 0;
    for (i, a) in of(ends[0]).iter().enumerate() {
        for (j, b) in of(ends[1]).iter().enumerate() {
            if a.face() == b.face() {
                n += 1;
                if n == 3 {
                    return (i, j);
                }
            }
        }
    }
    (0, 0)
}

/// From one point to another in extended precision, as FreeSurfer's x87 instructions do it: the way and its length.
fn way(from: [f32; 3], to: [f32; 3]) -> ([F80; 3], F80) {
    let d: [F80; 3] = std::array::from_fn(|k| F80::from_f32(to[k]) - F80::from_f32(from[k]));
    let [x, y, z] = d.map(|c| c * c);
    let zero = F80::from_f64(0.0);
    (d, (zero + x + y + z).sqrt())
}

pub(super) fn length(at: &Columns, e: Edge) -> f64 {
    let [a, b] = e.ends.map(|v| at.at(v as usize));
    way(a, b).1.to_f64()
}

/// The faces' unit normals.
pub(super) fn unit_normals(threads: usize, s: &Surface) -> Vec<[f64; 3]> {
    let faces = s.mesh.faces();
    filled(threads, faces.len(), |f| unit_normal(&s.position, faces[f]))
}

/// A face's unit normal, in extended precision until its last step.
fn unit_normal(at: &Columns, f: [u32; 3]) -> [f64; 3] {
    let [p, q, r] = f.map(|v| at.at(v as usize).map(F80::from_f32));
    let a: [F80; 3] = std::array::from_fn(|k| q[k] - p[k]);
    let b: [F80; 3] = std::array::from_fn(|k| r[k] - q[k]);
    let c = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let l = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    c.map(|c| (c / l).to_f64())
}

/// The cosine of the angle between the normals of an edge's two faces.
pub(super) fn bend(normals: &[[f64; 3]], e: Edge) -> f64 {
    let [m, n] = e.faces.map(|f| normals[f as usize]);
    let mut dot = F80::from_f64(0.0);
    for (a, b) in m.into_iter().zip(n) {
        dot += F80::from_f64(a) * F80::from_f64(b);
    }
    dot.to_f64().clamp(-1.0, 1.0)
}

/// An angle's cosine as degrees.
pub(super) fn degrees(cosine: f64) -> f64 {
    acos(cosine) * 180.0 / std::f64::consts::PI
}

/// What FreeSurfer says while it makes its table of edges and sorts it.
fn said_of(p: &mut Process, edges: &Edges, order: i32) {
    if let (Some(t), true) = (&edges.stop, p.mode().reproduce()) {
        // (it measures the edges to sort them, and asks for the table again)
        p.put_out(t.repeat(if order == 0 { 1 } else { 2 }).as_bytes());
    }
    if !(0..=4).contains(&order) {
        // (its comparison knows no such order, says so every time, and leaves the edges as they are)
        let mut asked = 0usize;
        merge_order(&mut edges.all.clone(), |_, _| {
            asked += 1;
            0
        });
        let line = format!("ERROR: MRISEdgeCompare() SorType = {order}\n");
        p.put_out(line.repeat(asked).as_bytes());
    }
}

/// The order in which the edges are cut: their lengths are those of `s`, their faces' areas those of the place where the surface was last
/// measured (the last bits of a surface moved since are others, and decide between edges that are alike).
fn sorted(
    p: &mut Process,
    s: &Surface,
    place: Option<&Surface>,
    edges: &mut Vec<Edge>,
    order: i32,
) -> Result<(), Stop> {
    if !(1..=4).contains(&order) {
        return Ok(());
    }
    let shape = match place {
        Some(place) => on_surface::measured_here(p, place, p.io_threads())?,
        None => on_surface::measured(p, s, p.io_threads())?,
    };
    let area = |f: u32| match f {
        NONE => f64::NEG_INFINITY,
        f => f64::from(shape.face[f as usize][3]),
    };
    let key = |k: usize| {
        let e = edges[k];
        let [a, b] = e.faces.map(area);
        (length(&s.position, e), if a > b { a } else { b }, e)
    };
    let mut keyed: Vec<(f64, f64, Edge)> = filled(p.io_threads(), edges.len(), key);
    let by_length = order < 3;
    let largest = matches!(order, 1 | 3);
    keyed.sort_by(|a, b| {
        let (a, b) = if largest { (b, a) } else { (a, b) };
        let (l, s) = (a.0.partial_cmp(&b.0), a.1.partial_cmp(&b.1));
        let [first, second] = if by_length { [l, s] } else { [s, l] };
        let first = first.unwrap_or(std::cmp::Ordering::Equal);
        first.then(second.unwrap_or(std::cmp::Ordering::Equal))
    });
    *edges = keyed.into_iter().map(|q| q.2).collect();
    Ok(())
}

/// A face cut at the middle of one of its edges: what it becomes, and the new face; it stays, and the new one is of zeros, when it does
/// not have the edge.
fn cut(face: [u32; 3], ends: [u32; 2], middle: u32) -> [[u32; 3]; 2] {
    let place = |v: u32| face.iter().position(|&c| c == v);
    let [p, q, r] = face;
    match (place(ends[0]), place(ends[1])) {
        (Some(0), Some(1)) | (Some(1), Some(0)) => [[p, middle, r], [middle, q, r]],
        (Some(1), Some(2)) | (Some(2), Some(1)) => [[p, q, middle], [middle, r, p]],
        (Some(0), Some(2)) | (Some(2), Some(0)) => [[p, q, middle], [q, r, middle]],
        _ => [face, [0; 3]],
    }
}

/// The surface once finer.
fn once(p: &mut Process, s: &Surface, before: &Before, order: i32) -> Result<Surface, Stop> {
    let mesh = &s.mesh;
    let table = edges(p, mesh, before.lists.as_deref());
    if table.stop.is_some() {
        let how = if p.mode().fix() {
            "every edge cut"
        } else {
            "the edges before the first of a border alone"
        };
        p.note(&FS_2437, how);
    }
    said_of(p, &table, order);
    let mut all = table.all;
    let place = before.place.as_ref().or(before.finer.then_some(s));
    sorted(p, s, place, &mut all, order)?;
    let (n, m) = (mesh.vertices(), mesh.faces().len());
    p.put_out(
        format!(
            "MRISupsampleSplit(): source nvertices = {n} nfaces = {m}, nedges={} new nv = {} nf = {}\n",
            all.len(),
            n + all.len(),
            2 * m
        )
        .as_bytes(),
    );
    let mut at: Vec<[f32; 3]> = s.position.triples().collect();
    let mut faces = mesh.faces().to_vec();
    let mut whole = vec![true; m];
    for e in all {
        let own = e.faces.iter().filter(|&&f| f != NONE);
        if !own.clone().all(|&f| whole[f as usize]) {
            continue;
        }
        let [a, b] = e.ends.map(|v| at[v as usize]);
        let middle = at.len() as u32;
        at.push(std::array::from_fn(|k| (a[k] + b[k]) / 2.0));
        for &f in own {
            let f = f as usize;
            let [half, other] = cut(mesh.faces()[f], e.ends, middle);
            faces[f] = half;
            faces.push(other);
            whole[f] = false;
        }
    }
    p.put_out(format!("new surf nv = {} nf = {}\n", at.len(), faces.len()).as_bytes());
    let mut finer = Surface::new(
        Arc::new(Mesh::new(at.len(), faces)),
        Columns::from_triples(at.into_iter()),
    );
    finer.geometry = s.geometry.clone();
    settle(p, &mut finer)?;
    if p.mode().reproduce() {
        // (FreeSurfer writes the surface into a file of its own and reads it again)
        const FILE: &str = "/tmp/MRISupsample.tmpsurf.larmor";
        let t = format!("MRISupsampleSplit(): writing/reading temporary surf to {FILE}\n");
        p.put_out(t.as_bytes());
        finer.name = FILE.as_bytes().to_vec();
        finer.hemisphere = Hemisphere::Neither;
        if s.real_ras != 0 || s.group_area != 0.0 || !s.commands.is_empty() {
            p.note(&FS_2442, "they are lost");
        }
        return Ok(finer);
    }
    if s.real_ras != 0 || s.group_area != 0.0 || !s.commands.is_empty() {
        p.note(&FS_2442, "they are kept");
    }
    finer.name.clone_from(&s.name);
    finer.hemisphere = s.hemisphere;
    finer.real_ras = s.real_ras;
    finer.group_area = s.group_area;
    finer.commands.clone_from(&s.commands);
    Ok(finer)
}

/// The surface `times` times finer.
pub(super) fn finer(
    p: &mut Process,
    s: &Surface,
    mut before: Before,
    [times, order]: [i32; 2],
) -> Result<Surface, Stop> {
    p.put_out(format!("Upsampling {times} times, SortType {order}\n").as_bytes());
    let mut s = std::borrow::Cow::Borrowed(s);
    for level in 0..times {
        if times > 1 {
            if level == 0 {
                // (the table is made before the first level too)
                let table = edges(p, &s.mesh, before.lists.as_deref());
                said_of(p, &table, order);
            }
            let t = format!(
                "MRISupsampleSplit() upsample level = {level} SortType={order} ======================\n"
            );
            p.put_out(t.as_bytes());
        }
        s = std::borrow::Cow::Owned(once(p, &s, &before, order)?);
        before = Before {
            finer: true,
            ..Before::default()
        };
    }
    Ok(s.into_owned())
}
