// SPDX-License-Identifier: Apache-2.0
//! Which of a defect's possible edges an edge refuses once it is taken. The same few edges are taken in patch after patch, so what an edge
//! refuses is worked out when it is taken for the first time, a bit for each possible edge, and kept for every patch and thread.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::shape::Four;

use super::arcs::{SMALL, dot};
use super::bench::{Line, STEEP};

/// How many possible edges a defect may have for this, and how many bytes the rows may take together: past it a row is made whenever it is
/// asked for.
const MOST_EDGES: usize = 120_000;
const MOST_BYTES: usize = 96 << 20;

/// How many edges are looked at together.
const LANES: usize = 16;

/// Sixteen possible edges as they ask.
#[derive(Clone, Default)]
struct Asked {
    w: [[f32; LANES]; 2],
    h: [[f32; LANES]; 2],
    cells: [u32; LANES],
    ends: [[u32; LANES]; 2],
    /// Not 0 for an edge that leaves the grid.
    out: [u32; LANES],
}

/// What a defect's possible edges refuse.
pub(crate) struct Refused {
    asked: Vec<Asked>,
    /// The normals of the edges' planes, and the vertices on the sphere.
    normal: Vec<[f64; 3]>,
    at: Vec<[f64; 3]>,
    rows: Vec<OnceLock<Box<[u64]>>>,
    left: AtomicUsize,
}

/// The edges an edge may refuse: 1 where FreeSurfer's filter lets one through to the exact test, 2 where the filter is to be asked itself.
struct Filter<'a> {
    of: &'a Refused,
    taken: &'a Line,
    may: &'a mut [[u8; LANES]],
}

impl Kernel for Filter<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Filter { of, taken: t, may } = self;
        let (e, own) = (t.kept, t.flat.cells);
        let (a, c) = (e.w[1] - e.w[0], e.h[1] - e.h[0]);
        let (w0, h0) = (e.w[0], e.h[0]);
        let all = u32::from(e.out);
        let [t0, t1] = t.ends;
        for (asked, may) in of.asked.iter().zip(may) {
            let Asked {
                w,
                h,
                cells,
                ends,
                out,
            } = asked;
            for i in 0..LANES {
                let shared = cells[i] & own;
                let meet = (shared & 0xffff != 0) & (shared >> 16 != 0);
                let apart = (ends[0][i] != t0)
                    & (ends[0][i] != t1)
                    & (ends[1][i] != t0)
                    & (ends[1][i] != t1);
                // (as the bench's own test in single precision; what is nearly along the edge is left to it)
                let (b, d) = (w[0][i] - w[1][i], h[0][i] - h[1][i]);
                let (dx, dy) = (w[0][i] - w0, h[0][i] - h0);
                let whole = a * d - b * c;
                let half = whole / 2.0;
                let inside = (half.abs() >= (d * dx - b * dy - half).abs())
                    & (half.abs() >= (a * dy - c * dx - half).abs());
                let ask = !(whole.abs() >= STEEP) | (out[i] | all != 0);
                let what = if ask { 2 } else { u8::from(inside) };
                may[i] = if meet & apart { what } else { 0 };
            }
        }
    }
}

impl Refused {
    /// For the possible edges `lines` between vertices of these places on the sphere; none where they are too many.
    pub fn new(lines: &[Line], sphere: &[Four]) -> Option<Refused> {
        if lines.len() > MOST_EDGES {
            return None;
        }
        let mut asked = vec![Asked::default(); lines.len().div_ceil(LANES)];
        for (i, l) in lines.iter().enumerate() {
            let (to, k) = (&mut asked[i / LANES], i % LANES);
            for end in 0..2 {
                to.w[end][k] = l.flat.w[end];
                to.h[end][k] = l.flat.h[end];
                to.ends[end][k] = l.ends[end];
            }
            to.cells[k] = l.flat.cells;
            to.out[k] = l.flat.out.into();
        }
        let mut rows = Vec::new();
        rows.resize_with(lines.len(), OnceLock::new);
        Some(Refused {
            asked,
            normal: lines.iter().map(|l| l.arc.normal()).collect(),
            at: sphere
                .iter()
                .map(|q| [q[0], q[1], q[2]].map(f64::from))
                .collect(),
            rows,
            left: AtomicUsize::new(MOST_BYTES),
        })
    }

    fn make(&self, lines: &[Line], e: usize, scratch: &mut Scratch) {
        let taken = &lines[e];
        let Scratch { may, side, row } = scratch;
        may.resize(self.asked.len(), [0; LANES]);
        wide::run(Filter {
            of: self,
            taken,
            may,
        });
        // on which side of the taken edge's plane each vertex lies
        let own = self.normal[e];
        side.clear();
        side.extend(self.at.iter().map(|q| dot(*q, own)));
        let ends = taken.ends.map(|v| self.at[v as usize]);
        row.fill(0);
        for ((k, sixteen), asked) in may.iter().enumerate().zip(&self.asked) {
            let mut left = u128::from_le_bytes(*sixteen);
            while left != 0 {
                // (a byte each: its lowest two bits)
                let i = left.trailing_zeros() as usize / 8;
                let j = LANES * k + i;
                left &= !(0xff << (8 * i));
                let [v, w] = [asked.ends[0][i], asked.ends[1][i]];
                let n = self.normal[j];
                let (a, b) = (side[v as usize], side[w as usize]);
                let (c, d) = (dot(ends[0], n), dot(ends[1], n));
                // (where an end lies nearly in the other's plane there is more to look at)
                let far = (a.abs() >= SMALL)
                    & (b.abs() >= SMALL)
                    & (c.abs() >= SMALL)
                    & (d.abs() >= SMALL);
                let refused = if far & (sixteen[i] == 1) {
                    ((a < 0.0) != (b < 0.0)) & ((c < 0.0) != (d < 0.0))
                } else {
                    lines[j].meets(taken)
                };
                row[j / 64] |= u64::from(refused) << (j % 64);
            }
        }
    }

    /// The edges the edge `e` refuses, a bit each, joined with those `refused` already.
    pub fn join(&self, lines: &[Line], e: usize, scratch: &mut Scratch, refused: &mut [u64]) {
        let add = |row: &[u64], refused: &mut [u64]| {
            for (to, r) in refused.iter_mut().zip(row) {
                *to |= r;
            }
        };
        if let Some(row) = self.rows[e].get() {
            return add(row, refused);
        }
        scratch.row.resize(refused.len(), 0);
        self.make(lines, e, scratch);
        add(&scratch.row, refused);
        let bytes = 8 * scratch.row.len();
        let left = |l: usize| l.checked_sub(bytes);
        let order = Ordering::Relaxed;
        if self.left.try_update(order, order, left).is_ok() {
            // (another thread may have been faster: the same row)
            let _ = self.rows[e].set(scratch.row.as_slice().into());
        }
    }
}

/// The room one thread makes a row in.
#[derive(Default)]
pub(crate) struct Scratch {
    may: Vec<[u8; LANES]>,
    side: Vec<f64>,
    row: Vec<u64>,
}
