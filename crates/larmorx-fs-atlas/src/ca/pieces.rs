// SPDX-License-Identifier: Apache-2.0
//! The small pieces of each label given away (`specs/mri_ca_label.md` §4.11), piece by piece and
//! voxel by voxel in the order FreeSurfer's segments have them (`specs/freesurfer-filter.md` §22):
//! joined pieces are joined lists, so an order costs no more than the voxels.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::field::Field;
use super::gibbs::around;
use super::table::is_hypo;

/// The labels looked at, in order: 1 to 97 and 251 to 254 without the hypointensities and the
/// choroid plexus.
fn labels_judged() -> impl Iterator<Item = u16> {
    (1..=97)
        .chain(251..=254)
        .filter(|&l| !is_hypo(l) && !is_choroid(l))
}

fn is_choroid(l: u16) -> bool {
    l == 31 || l == 63
}

fn is_ventricle(l: u16) -> bool {
    matches!(l, 4 | 5 | 43 | 44)
}

/// The settings of the ventricles' pieces.
#[derive(Clone, Copy, Debug)]
pub struct Ventricles {
    /// How far the label is dilated, in mm.
    pub distance: f64,
    /// A piece above it (mm³) stays when it belongs to the dilated label's largest piece.
    pub near: f64,
    /// A piece above it stays.
    pub large: f64,
}

/// A connected piece's voxels by faces, in FreeSurfer's order.
pub type Piece = Vec<u32>;

/// The pieces of the voxels `of` (in the volume's order) by faces, in FreeSurfer's order of its
/// segments.
pub fn pieces(of: &[u32], dims: [usize; 3]) -> Vec<Piece> {
    let [w, h, _] = dims;
    let wh = w * h;
    // each voxel's place in `of`: looked up among the voxels of the row and slice before
    const NO: u32 = u32::MAX;
    let find = |list: &[u32], v: usize| list.binary_search(&(v as u32)).ok();
    // a segment: its slot, a list of voxels (first, last, next), its parent once joined to another
    let mut parent: Vec<u32> = Vec::new();
    let mut slot_of: Vec<u32> = Vec::new();
    let mut ends: Vec<(u32, u32)> = Vec::new();
    let mut next = vec![NO; of.len()];
    let mut segment = vec![0u32; of.len()];
    let mut free: BinaryHeap<Reverse<u32>> = BinaryHeap::new();
    let mut slots = 0u32;
    fn root(parent: &mut [u32], mut s: u32) -> u32 {
        while parent[s as usize] != s {
            parent[s as usize] = parent[parent[s as usize] as usize];
            s = parent[s as usize];
        }
        s
    }
    // where the row before and the slice before are in the list
    for (k, &v) in of.iter().enumerate() {
        let v = v as usize;
        let (x, y, z) = (v % w, (v / w) % h, v / wh);
        let seen = &of[..k];
        let from = |back: usize| {
            // the voxel `back` places earlier in the volume is at most as many places back here
            let low = k.saturating_sub(back);
            find(&seen[low..], v - back).map(|i| i + low)
        };
        let beside = [
            (z > 0).then(|| from(wh)).flatten(),
            (y > 0).then(|| from(w)).flatten(),
            (x > 0).then(|| from(1)).flatten(),
        ];
        let mut own = NO;
        for i in beside.into_iter().flatten() {
            let r = root(&mut parent, segment[i]);
            if own == NO {
                own = r;
            } else if own != r {
                // joined to the first: its voxels after the first's, its slot free
                let (first, last) = ends[r as usize];
                next[ends[own as usize].1 as usize] = first;
                ends[own as usize].1 = last;
                parent[r as usize] = own;
                free.push(Reverse(slot_of[r as usize]));
            }
        }
        if own == NO {
            own = parent.len() as u32;
            parent.push(own);
            slot_of.push(match free.pop() {
                Some(Reverse(s)) => s,
                None => {
                    slots += 1;
                    slots - 1
                }
            });
            ends.push((k as u32, k as u32));
        } else {
            next[ends[own as usize].1 as usize] = k as u32;
            ends[own as usize].1 = k as u32;
        }
        segment[k] = own;
    }
    let mut left: Vec<(u32, u32)> = (0..parent.len() as u32)
        .filter(|&s| parent[s as usize] == s)
        .map(|s| (slot_of[s as usize], s))
        .collect();
    left.sort_unstable();
    left.into_iter()
        .map(|(_, s)| {
            let mut piece = Vec::new();
            let mut k = ends[s as usize].0;
            while k != NO {
                piece.push(of[k as usize]);
                k = next[k as usize];
            }
            piece
        })
        .collect()
}

/// The voxels within `times` steps of 26 neighbours of `of`, in the volume's order.
fn dilated(of: &[u32], dims: [usize; 3], times: usize) -> Vec<u32> {
    let mut all = of.to_vec();
    let mut edge = all.clone();
    for _ in 0..times {
        let mut out: Vec<u32> = edge
            .iter()
            .flat_map(|&o| around(dims, o as usize).map(|q| q as u32))
            .collect();
        out.sort_unstable();
        out.dedup();
        edge = out
            .into_iter()
            .filter(|q| all.binary_search(q).is_err())
            .collect();
        all.extend_from_slice(&edge);
        all.sort_unstable();
    }
    all
}

/// The small pieces of every label given to the labels around them. Returns the lines about the
/// ventricles' pieces that stay.
pub fn give_away(
    f: &Field<'_>,
    labels: &mut [u16],
    sizes: [f32; 3],
    ventricles: Ventricles,
) -> Vec<String> {
    let voxel = sizes[0] * sizes[1] * sizes[2];
    let mut lines = Vec::new();
    let mut of: Vec<Vec<u32>> = vec![Vec::new(); 256];
    for (o, &l) in labels.iter().enumerate() {
        if l != 0 && l < 256 {
            of[usize::from(l)].push(o as u32);
        }
    }
    let mut around_it: Vec<u16> = Vec::new();
    for l in labels_judged() {
        let mut own = std::mem::take(&mut of[usize::from(l)]);
        own.retain(|&o| labels[o as usize] == l);
        own.sort_unstable();
        own.dedup();
        if own.is_empty() {
            continue;
        }
        let enough = 0.15 * own.len() as f64;
        let all = pieces(&own, f.dims);
        // the dilated label's largest piece, made when it is asked for
        let mut largest: Option<Vec<u32>> = None;
        for (number, piece) in all.iter().enumerate() {
            if is_ventricle(l) {
                let volume = f64::from(piece.len() as f32 * voxel);
                if volume > ventricles.large {
                    lines.push(format!(
                        " !!!!!!!!! ventricle segment {number} with volume {} above threshold {} - not erasing !!!!!!!!!!",
                        crate::em::cli::f("%2.0f", volume),
                        crate::em::cli::f("%2.0f", ventricles.large)
                    ));
                    continue;
                }
                if volume > ventricles.near {
                    let largest = largest.get_or_insert_with(|| {
                        let times = (ventricles.distance / f64::from(sizes[0])).round() as usize;
                        let mut most: Vec<u32> = Vec::new();
                        for p in pieces(&dilated(&own, f.dims, times), f.dims) {
                            if p.len() > most.len() {
                                most = p;
                            }
                        }
                        most.sort_unstable();
                        most
                    });
                    if largest.binary_search(&piece[0]).is_ok() {
                        continue;
                    }
                }
            }
            if piece.len() as f64 >= enough {
                continue;
            }
            for &o in piece {
                let o = o as usize;
                around_it.clear();
                for q in around(f.dims, o) {
                    let q = labels[q];
                    if q != l && !around_it.contains(&q) && !(is_ventricle(l) && is_choroid(q)) {
                        around_it.push(q);
                    }
                }
                around_it.sort_unstable();
                let mut best: Option<(f64, u16)> = None;
                for &q in &around_it {
                    let s = f.posterior(labels, o, q, 0.1);
                    if best.is_none_or(|(b, _)| s >= b) {
                        best = Some((s, q));
                    }
                }
                let to = best.map_or(0, |(_, q)| q);
                labels[o] = to;
                if to > l && to < 256 {
                    of[usize::from(to)].push(o as u32);
                }
            }
        }
    }
    lines
}
