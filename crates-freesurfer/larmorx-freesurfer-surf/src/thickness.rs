// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The searches of `MRISmeasureCorticalThickness` ([`crate::props3::measure_cortical_thickness`])
//! for every vertex at once, faster (relay 78 of track D: recon-all's `mris_place_surface
//! --thickness`), with the same results.
//!
//! FreeSurfer searches twice per vertex, from its original position to the current ones and from
//! its current position to the original ones, each time walking the same 20 rings of neighbours
//! and going through its whole list again at every ring, with marks in the shared vertices. Both
//! searches meet the same vertices in the same order (the walk looks at the rip flags and the
//! neighbours only), and only the last ring's vertices can add new ones, so one walk ring by ring
//! gives both; the marks are each thread's own, so the vertices are searched on the run's threads.
//! A distance is compared before its square root is taken: roots keep the order of the squares.

use larmorx_freesurfer_core::sse;

use crate::mris::Mris;
use crate::par;

/// A vertex's nearest distance (`float`) and its ring, for the two searches: from the original
/// position to the current ones, and from the current position to the original ones.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nearest {
    pub to_current: (f32, i32),
    pub to_original: (f32, i32),
    /// More than 100,000 vertices in the search's list (FS-370).
    pub long: bool,
}

/// What the walk reads of a vertex.
#[derive(Clone, Copy)]
struct Point {
    p: [f32; 3],
    o: [f32; 3],
    n: [f32; 3],
}

/// One search's nearest so far.
struct Best {
    /// the smallest sum of squares whose root is `dist`
    square: f32,
    dist: f32,
    ring: i32,
}

impl Best {
    fn new(d: [f32; 3]) -> Best {
        // `sqrt(z² + (x² + y²))`
        let square = sse::add(
            sse::mul(d[2], d[2]),
            sse::add(sse::mul(d[0], d[0]), sse::mul(d[1], d[1])),
        );
        Best {
            square,
            dist: sse::sqrt(square),
            ring: 0,
        }
    }

    /// A neighbour at the offset `d`, whose normal is `n2`, seen from the normal `n`.
    #[inline(always)]
    fn meet(&mut self, d: [f32; 3], n: [f32; 3], n2: [f32; 3], ring: i32) {
        let square = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        if square >= self.square
            || d[0] * n[0] + d[1] * n[1] + d[2] * n[2] < 0.0
            || n2[0] * n[0] + n2[1] * n[1] + n2[2] * n[2] < 0.0
        {
            return;
        }
        let dist = square.sqrt();
        if dist < self.dist {
            *self = Best { square, dist, ring };
        }
    }
}

#[inline(always)]
fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The two searches of every unripped vertex (`None` for a ripped one) within `nbhd_size` rings,
/// on `threads` threads; `None` for a surface with a vertex already marked (the marks take part
/// in FreeSurfer's walk: the general search decides).
pub fn nearest_both_ways(
    mris: &Mris,
    nbhd_size: i32,
    threads: usize,
) -> Option<Vec<Option<Nearest>>> {
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut points = Vec::with_capacity(nv);
    let mut start = Vec::with_capacity(nv + 1);
    let mut nbrs: Vec<u32> = Vec::with_capacity(6 * nv);
    start.push(0u32);
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.marked != 0 {
            return None;
        }
        points.push(Point {
            p: [v.x, v.y, v.z],
            o: [v.origx, v.origy, v.origz],
            n: [v.nx, v.ny, v.nz],
        });
        // a ripped vertex adds no neighbour and is not met itself
        if v.ripflag == 0 {
            let vt = mris.topology(vno);
            let list = vt.v.as_deref().unwrap_or(&[]);
            for &n in &list[..usize::try_from(vt.vnum).unwrap_or(0).min(list.len())] {
                let n = usize::try_from(n).ok().filter(|&n| n < nv)?;
                if mris.vertex(n).ripflag == 0 {
                    nbrs.push(n as u32);
                }
            }
        }
        start.push(nbrs.len() as u32);
    }
    let mut out: Vec<Option<Nearest>> = vec![None; nv];
    // more parts than threads: the walks near a cut or a rip are shorter
    let parts = par::parts(threads, nv);
    let views = par::cut(&mut out, &parts);
    let (points, start, nbrs) = (&points, &start, &nbrs);
    par::run_parts(&parts, views, |lo, hi, out| {
        let mut seen = vec![0u32; nv];
        let mut list: Vec<u32> = Vec::with_capacity(4096);
        for vno in lo..hi {
            if mris.vertex(vno).ripflag != 0 {
                continue;
            }
            let stamp = (vno - lo) as u32 + 1;
            let v = points[vno];
            let d = minus(v.p, v.o);
            let (mut a, mut b) = (Best::new(d), Best::new(d));
            seen[vno] = stamp;
            list.clear();
            list.push(vno as u32);
            let mut from = 0;
            for ring in 1..=nbhd_size {
                let to = list.len();
                if from == to {
                    break;
                }
                for i in from..to {
                    let l = list[i] as usize;
                    for &nb in &nbrs[start[l] as usize..start[l + 1] as usize] {
                        let nb = nb as usize;
                        if seen[nb] == stamp {
                            continue;
                        }
                        seen[nb] = stamp;
                        list.push(nb as u32);
                        let w = &points[nb];
                        a.meet(minus(w.p, v.o), v.n, w.n, ring);
                        b.meet(minus(v.p, w.o), v.n, w.n, ring);
                    }
                }
                from = to;
            }
            out[vno - lo] = Some(Nearest {
                to_current: (a.dist, a.ring),
                to_original: (b.dist, b.ring),
                long: list.len() > 100_000,
            });
        }
    });
    Some(out)
}
