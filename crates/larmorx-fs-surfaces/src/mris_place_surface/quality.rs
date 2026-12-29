// SPDX-License-Identifier: Apache-2.0
//! The four lines about a surface's triangles, their corners, edges and folds (`specs/freesurfer-surfio.md` §115, §116).

use larmorx_core::defects::FS_535;
use larmorx_core::math;
use larmorx_core::x87::F80;
use larmorx_fs_core::numbers::ListStats;
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::summary;
use larmorx_fs_surf::threads::{each, pieces};

use super::text;

/// A few faces' or vertices' work given to a thread.
const PIECE: usize = 4096;

/// A vector and its length: in the x87's numbers, as FreeSurfer computes them, rounded to double precision at the end.
fn unit([x, y, z]: [F80; 3]) -> ([f64; 3], f64) {
    let long = (x * x + y * y + z * z).sqrt();
    if long == F80::ZERO {
        return ([0.0; 3], 0.0);
    }
    ([x, y, z].map(|c| (c / long).to_f64()), long.to_f64())
}

fn less(a: &Four, b: &Four) -> [F80; 3] {
    std::array::from_fn(|k| F80::from_f32(a[k]) - F80::from_f32(b[k]))
}

fn degrees(dot: f64) -> f64 {
    math::acos(dot) * 180.0 / std::f64::consts::PI
}

/// Whether every edge has two faces. The first that has not ends FreeSurfer's table of the edges, whose measures then crash (FS-535); by
/// default the two errors are told, and there are no lines.
pub(crate) fn has_edges(p: &mut Process, s: &Shape) -> Result<bool, Stop> {
    let faces = s.mesh.faces();
    let shared = |v: usize, w: u32| {
        let of = s.mesh.corners().of(v).iter().map(|c| c.face());
        of.filter(|&f| faces[f].contains(&w)).count()
    };
    let odd = (0..s.vertices()).find_map(|v| {
        let later = s.rings.within(v, 1).iter().filter(|&&w| w as usize >= v);
        let mut later = later.map(|&w| (w, shared(v, w)));
        later.find(|e| e.1 != 2).map(|(w, n)| (v, w, n))
    });
    let Some((v, w, n)) = odd else {
        return Ok(true);
    };
    if p.mode().reproduce() {
        p.note(&FS_535, "FreeSurfer's crash");
        return Err(Stop::Exit(139));
    }
    p.note(
        &FS_535,
        "no line about the triangles, corners, edges and folds (FreeSurfer crashes)",
    );
    let what = if n < 2 {
        format!("not enough faces {v} {w} k={n}")
    } else {
        format!("too many faces: {v} {w} of {n}")
    };
    p.put_out(
        format!(
            "ERROR: MRISedges(): {what}\nERROR: MRIScorners(): the surface's edges are not built (MRISedges failed): no corners\n"
        )
        .as_bytes(),
    );
    Ok(false)
}

/// The lines, for a surface whose faces are measured. The corners and the folds are those of the vertices at `before`, where they
/// stood when they were measured: only a surface whose faces had no area has been moved since (observed).
pub(crate) fn tell(p: &mut Process, s: &Shape, before: &[Four]) {
    lines(p, s, Some(before), before);
}

/// The same with the corners between the sides as they ran when the vertices were at `before`; without that they had no direction yet.
pub(crate) fn tell_after(p: &mut Process, s: &Shape, before: Option<&[Four]>) {
    lines(p, s, before, &s.at);
}

/// The sides of the triangles, each once: from every vertex to its neighbours of higher numbers, in the lists' order.
struct Sides {
    /// Where each vertex's begin.
    first: Vec<u32>,
    /// Each side's direction, from its lower vertex to its higher one, and its length.
    unit: Vec<([f64; 3], f64)>,
}

impl Sides {
    fn new(s: &Shape, at: &[Four]) -> Sides {
        let higher = |v: usize| {
            s.rings
                .within(v, 1)
                .iter()
                .filter(move |&&w| w as usize >= v)
        };
        let mut first = vec![0u32; s.vertices() + 1];
        for v in 0..s.vertices() {
            first[v + 1] = first[v] + higher(v).count() as u32;
        }
        let mut pieces = Vec::new();
        let mut ways = vec![([0.0; 3], 0.0); first[s.vertices()] as usize];
        let mut left = &mut ways[..];
        for begin in (0..s.vertices()).step_by(PIECE) {
            let end = (begin + PIECE).min(s.vertices());
            let (own, rest) = left.split_at_mut((first[end] - first[begin]) as usize);
            left = rest;
            pieces.push((begin..end, own));
        }
        each(s.threads, pieces, |(some, to)| {
            let sides = some.flat_map(|v| higher(v).map(move |&w| (v, w as usize)));
            for ((v, w), to) in sides.zip(to) {
                *to = unit(less(&at[w], &at[v]));
            }
        });
        Sides { first, unit: ways }
    }

    /// The direction of the side between two vertices, from the lower one to the higher.
    fn of(&self, s: &Shape, a: u32, b: u32) -> [f64; 3] {
        let (low, high) = (a.min(b), a.max(b));
        let ring = s.rings.within(low as usize, 1).iter();
        let place = ring.filter(|&&w| w >= low).position(|&w| w == high);
        place.map_or([0.0; 3], |k| {
            self.unit[self.first[low as usize] as usize + k].0
        })
    }
}

/// How many numbers there are, their mean, their deviation, the least and the largest: `DListStats` (`Process::dlist_stats`), without a message.
fn told(list: &[f64]) -> Option<[f64; 5]> {
    let (&first, n) = (list.first()?, list.len());
    let (mut sum, mut squares) = (F80::ZERO, F80::ZERO);
    let (mut low, mut high) = (first, first);
    for &x in list {
        sum += F80::from_f64(x);
        squares += F80::from_f64(sse::mul64(x, x));
        if x < low {
            low = x;
        }
        if x > high {
            high = x;
        }
    }
    let count = F80::from_i64(n as i64);
    let mean = (sum / count).to_f64();
    let spread = (squares / count - F80::from_f64(sse::mul64(mean, mean))).sqrt();
    Some([n as f64, mean, spread.to_f64(), low, high])
}

fn lines(p: &mut Process, s: &Shape, before: Option<&[Four]>, folded: &[Four]) {
    // (worked out in doubles where that leaves no digit in doubt: nearly always)
    if let Some(quick) = summary::lines(s, before, folded) {
        p.put_out(quick.as_bytes());
        return;
    }
    let faces = s.mesh.faces();
    let areas: Vec<f64> = s.face.iter().map(|f| f64::from(f[3])).collect();
    // (the x87's numbers are slow: on threads, each piece's list by itself and then put together; and every side once, though two
    // triangles have it)
    let mut normals = vec![[0f64; 3]; faces.len()];
    each(s.threads, pieces(&mut normals, PIECE), |(first, to)| {
        for (n, f) in to.iter_mut().zip(&faces[first..]) {
            let at = |v: u32| &folded[v as usize];
            let (a, b) = (less(at(f[1]), at(f[0])), less(at(f[2]), at(f[1])));
            let c = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            let long = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
            *n = c.map(|c| (c / long).to_f64());
        }
    });
    let now = Sides::new(s, &s.at);
    let then = before.map(|b| (b != &s.at[..]).then(|| Sides::new(s, b)));
    let mut corners = vec![[0f64; 3]; faces.len()];
    each(s.threads, pieces(&mut corners, PIECE), |(first, to)| {
        for (to, f) in to.iter_mut().zip(&faces[first..]) {
            // each side from its lower vertex to its higher one
            let sides: [([f64; 3], bool); 3] = std::array::from_fn(|k| {
                let (a, b) = (f[k], f[(k + 1) % 3]);
                let way = then
                    .as_ref()
                    .map_or([0.0; 3], |t| t.as_ref().unwrap_or(&now).of(s, a, b));
                (way, a < b)
            });
            for (k, to) in to.iter_mut().enumerate() {
                let ((u1, up1), (u2, up2)) = (sides[k], sides[(k + 2) % 3]);
                let sign = |up: bool| if up { 1.0 } else { -1.0 };
                // (the second side leads into this corner)
                let (d1, d2) = (sign(up1), sign(!up2));
                let mut dot = (u1[0] * d1) * (u2[0] * d2) + 0.0;
                dot += (u1[1] * d1) * (u2[1] * d2);
                dot += (d2 * u2[2]) * (d1 * u1[2]);
                *to = degrees(dot);
            }
        }
    });
    let mut folds = vec![Vec::new(); s.vertices().div_ceil(PIECE)];
    each(s.threads, pieces(&mut folds, 1), |(piece, to)| {
        let first = piece * PIECE;
        for v in first..(first + PIECE).min(s.vertices()) {
            for &w in s.rings.within(v, 1) {
                if (w as usize) < v {
                    continue;
                }
                let mut both = s.mesh.corners().of(v).iter().map(|c| c.face());
                let mut next = || both.find(|&f| faces[f].contains(&w)).unwrap_or(0);
                let (a, b) = (normals[next()], normals[next()]);
                // (added up in the x87's numbers: observed where two faces lie nearly in one plane)
                let [x, y, z]: [F80; 3] =
                    std::array::from_fn(|k| F80::from_f64(a[k]) * F80::from_f64(b[k]));
                let dot = (x + y + z).to_f64();
                to[0].push(degrees(dot.clamp(-1.0, 1.0)));
            }
        }
    });
    let lengths: Vec<f64> = now.unit.iter().map(|u| u.1).collect();
    let folds = folds.concat();
    let lists = [&areas[..], corners.as_flattened(), &lengths, &folds];
    let mut stats = [None; 4];
    each(
        s.threads,
        stats.iter_mut().zip(lists).collect(),
        |(to, list)| {
            *to = told(list);
        },
    );
    let names = ["Area   ", "Corner ", "Edge   ", "Hinge  "];
    for ((name, list), stats) in names.into_iter().zip(lists).zip(stats) {
        // (an empty list: the message about it)
        let stats = stats.or_else(|| match p.dlist_stats(Some(list), list.len() as i32) {
            ListStats::Stats(all) => Some(all),
            ListStats::None => None,
        });
        if let Some([n, mean, spread, low, high]) = stats {
            p.put_out(
                format!(
                    "{name}{:7} {} {} {} {}\n",
                    n as i64,
                    text("%8.5f", mean),
                    text("%8.5f", spread),
                    text("%8.6f", low),
                    text("%8.4f", high)
                )
                .as_bytes(),
            );
        }
    }
}
