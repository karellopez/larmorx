// SPDX-License-Identifier: Apache-2.0
//! `--shrink`: the large triangles drawn together before the second scale (`specs/freesurfer-mris-place-surface.md` §15.2).

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use larmorx_core::defects::{FS_1860, FS_2257, FS_2259};
use larmorx_fs_core::numbers::ListStats;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape};

use super::{SEGMENTATION_FAULT, text};

/// A face by its area, the largest first, of equals the one with the lowest number.
#[derive(Clone, Copy, PartialEq)]
struct Large(f32, Reverse<u32>);

impl Eq for Large {}

impl Ord for Large {
    fn cmp(&self, other: &Large) -> Ordering {
        self.0.total_cmp(&other.0).then(self.1.cmp(&other.1))
    }
}

impl PartialOrd for Large {
    fn partial_cmp(&self, other: &Large) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The most times a triangle is shrunk, for each of the surface's faces: where all of them can lie below the limit it takes a few.
const MOST: usize = 1000;

/// The areas of the faces without a still corner: how many, their mean and deviation, the smallest and the largest.
fn tell(p: &mut Process, s: &Shape, when: &str) -> [f64; 5] {
    let free = |f: &[u32; 3]| f.iter().all(|&v| !s.is_ripped(v as usize));
    let areas: Vec<f64> = (s.mesh.faces().iter().zip(&s.face))
        .filter(|(f, _)| free(f))
        .map(|(_, n)| f64::from(n[3]))
        .collect();
    let found = match p.dlist_stats(Some(&areas), areas.len() as i32) {
        ListStats::Stats(five) => five,
        ListStats::None => [0.0; 5],
    };
    let [n, rest @ ..] = found;
    let rest = rest.map(|v| text("%g", v)).join(" ");
    p.put_out(format!("Shrink {when}{} {rest}\n", n as i64).as_bytes());
    found
}

fn area(p: [&Four; 3]) -> f32 {
    let less = |a: &Four, b: &Four| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let (u, v) = (less(p[0], p[2]), less(p[1], p[0]));
    let n = [
        -v[1] * u[2] + u[1] * v[2],
        v[0] * u[2] - u[0] * v[2],
        -v[0] * u[1] + u[0] * v[1],
    ];
    ((n[0] * n[0] + n[1] * n[1]) + n[2] * n[2]).sqrt() * 0.5
}

/// The corners of a triangle drawn towards its middle by the share `k` of their way.
fn drawn(p: [&Four; 3], k: f64) -> [Four; 3] {
    std::array::from_fn(|i| {
        let (own, next, last) = (p[i], p[(i + 1) % 3], p[(i + 2) % 3]);
        let way: [f64; 3] = std::array::from_fn(|c| {
            f64::from((own[c] + next[c]) + last[c]) / 3.0 - f64::from(own[c])
        });
        let long = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
        let mut to = *own;
        for (to, way) in to.iter_mut().zip(way) {
            *to = (f64::from(*to) + (k * long) * (way / long)) as f32;
        }
        to
    })
}

/// Shrinks every triangle larger than the mean area and `z` deviations to the mean.
pub(crate) fn shrink(p: &mut Process, s: &mut Shape, z: f64) -> Result<(), Stop> {
    p.put_out(format!("Shrinking big triangles {}\n", text("%g", z)).as_bytes());
    s.measure(p)?;
    let [free, mean, spread, _, largest] = tell(p, s, "Pre:  ");
    let most = mean + z * spread;
    let numbers = [mean, spread, z, most, largest].map(|v| text("%g", v));
    p.put_out(format!("MRISshrinkFaces(): {}\n", numbers.join(" ")).as_bytes());
    if free == 0.0 {
        // (FreeSurfer then draws every face to a point, since none may be larger than nothing, and crashes on what is left)
        let how = if p.mode().reproduce() {
            "status 139"
        } else {
            "nothing is shrunk"
        };
        p.note(&FS_2259, how);
        if p.mode().reproduce() {
            return Err(Stop::Exit(SEGMENTATION_FAULT));
        }
    }
    if largest < most || free == 0.0 {
        return Ok(());
    }
    let mesh = s.mesh.clone();
    let faces = mesh.faces();
    let mut areas: Vec<f32> = s.face.iter().map(|n| n[3]).collect();
    let mut order: BinaryHeap<Large> = (areas.iter().zip(0..))
        .filter(|(a, _)| **a > 0.0)
        .map(|(&a, f)| Large(a, Reverse(f)))
        .collect();
    let mut times = 0;
    let mut open = false;
    loop {
        // the largest now: a face whose area has changed since it was put in stands there again
        while order.peek().is_some_and(|l| areas[l.1.0 as usize] != l.0) {
            order.pop();
        }
        let f = order.peek().map_or(0, |l| l.1.0 as usize);
        let before = f64::from(areas[f]);
        let corners = faces[f].map(|v| v as usize);
        let now = drawn(corners.map(|v| &s.at[v]), 1.0 - (mean / before).sqrt());
        for (v, to) in corners.into_iter().zip(now) {
            s.at[v] = to;
        }
        let mut after = 0f64;
        for v in corners {
            let around = mesh.corners().of(v);
            open |= around.len() != mesh.neighbours().of(v).len();
            for c in around {
                let f = c.face();
                let a = area(faces[f].map(|v| &s.at[v as usize]));
                after = after.max(a.into());
                if a != areas[f] {
                    areas[f] = a;
                    if a > 0.0 {
                        order.push(Large(a, Reverse(f as u32)));
                    }
                }
            }
        }
        times += 1;
        if times >= MOST * faces.len() {
            // (a limit so near the mean that the faces cannot all lie below it)
            p.note(&FS_2257, "ended, in both modes");
            break;
        }
        if !(before > most || after > most) {
            break;
        }
    }
    if open {
        p.note(&FS_1860, "at an open edge the vertex's own faces");
    }
    p.put_out(format!("iter = {times}\n").as_bytes());
    s.measure(p)?;
    tell(p, s, "Post: ");
    Ok(())
}
