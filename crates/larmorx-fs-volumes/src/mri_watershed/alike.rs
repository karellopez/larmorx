// SPDX-License-Identifier: Apache-2.0
//! The basins beside the brain's that look like white matter go into it (`specs/mri_watershed.md` §3.7).

use std::collections::BTreeMap;

use larmorx_core::defects::FS_2399;
use larmorx_core::math::pow_glibc;
use larmorx_fs_core::Process;
use rayon::prelude::*;

use super::Size;
use super::basins::{MAIN, NONE, Watershed, inner};

/// So many of the 27 voxels around one, itself among them, make it look like white matter; so many marked ones count it.
const ALIKE: u8 = 9;
const TOGETHER: usize = 6;

/// A voxel outside the brain with enough voxels around it that have the white matter's value.
struct Candidate {
    at: usize,
    basin: u32,
    /// How many of those are the brain's.
    beside: u8,
    /// Whether its basin began here: FreeSurfer sees no other voxel of the basin from it, nor it from them.
    own: bool,
    marked: bool,
}

/// `share`: how many hundredths of the cube root of its size a basin needs of such voxels.
pub fn merge(p: &mut Process, w: &mut Watershed, share: i32, v: &[u8], size: Size, threads: usize) {
    let [y, z] = [size[0] as isize, (size[0] * size[1]) as isize];
    let near: [isize; 27] = std::array::from_fn(|k| {
        let k = k as isize;
        (k % 3 - 1) + (k / 3 % 3 - 1) * y + (k / 9 - 1) * z
    });
    let half = w.white.half.map(|v| v.clamp(0, 255) as u8);
    let alike = |k: usize| (half[0]..=half[1]).contains(&v[k]);
    let tops = w.tops();
    let mut found = candidates(w, &tops, &near, v, half, size, threads);
    let mut marked = vec![0u64; v.len().div_ceil(64)];
    // how many of a basin's voxels count
    let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
    let (mut merged, mut rounds, mut added) = (0, 0, 0u64);
    loop {
        rounds += 1;
        // each voxel sees those that were marked before it
        for c in found.iter_mut().filter(|c| !c.marked) {
            let mut n = c.beside;
            if !c.own {
                for j in near.map(|s| c.at.wrapping_add_signed(s)) {
                    let on = marked[j / 64] >> (j % 64) & 1 != 0;
                    n += u8::from(on && tops[w.of[j] as usize] == c.basin && alike(j));
                }
            }
            if n >= ALIKE {
                c.marked = true;
                if !c.own {
                    marked[c.at / 64] |= 1 << (c.at % 64);
                }
            }
        }
        let before = merged;
        for c in found.iter().filter(|c| c.marked && !c.own) {
            if w.top(c.basin) == MAIN {
                continue;
            }
            let together = near.iter().filter(|&&s| {
                let j = c.at.wrapping_add_signed(s);
                marked[j / 64] >> (j % 64) & 1 != 0 && tops[w.of[j] as usize] == c.basin
            });
            if together.count() < TOGETHER {
                continue;
            }
            let n = counts.entry(c.basin).or_default();
            *n += 1;
            let of = w.basins[c.basin as usize].size;
            let least = f64::from(share) * pow_glibc(f64::from(of), 1.0 / 3.0) / 100.0;
            if f64::from(*n) >= least {
                let text = format!(
                    "\n      ambiguous basin, merged: at least {n} ambiguous voxels; size: {of} voxels"
                );
                p.put_out(text.as_bytes());
                w.join(c.basin, MAIN);
                added += u64::from(of);
                merged += 1;
            }
        }
        if merged == before {
            break;
        }
    }
    let text = format!(
        "\n      ***** {merged} basin(s) merged in {rounds} iteration(s)\n      ***** {added} voxel(s) added to the main basin\n"
    );
    p.put_out(text.as_bytes());
    // the basins with such voxels that stay outside, by their first voxels
    let mut refused: BTreeMap<u32, bool> = BTreeMap::new();
    for &b in counts.keys() {
        refused.insert(b, false);
    }
    for c in found.iter().filter(|c| c.own && c.marked) {
        refused.insert(c.basin, true);
    }
    refused.retain(|&b, _| w.top(b) != MAIN);
    let own = |b: u32| w.basins[b as usize].own;
    let mut refused: Vec<(u32, u32, bool)> = refused
        .into_iter()
        .map(|(b, first)| (own(b), b, first))
        .collect();
    refused.sort_unstable();
    for (own, b, first) in refused {
        let n = counts.get(&b).copied().unwrap_or(0);
        let of = w.basins[b as usize].size;
        let text =
            format!("      ambiguous basin, non merged: {n} ambiguous voxels; size: {of} voxels\n");
        p.put_out(text.as_bytes());
        if first {
            let reproduce = p.mode().reproduce();
            let what = if reproduce {
                "the basin taken for brain from that voxel on"
            } else {
                "the whole basin outside the brain"
            };
            p.note(&FS_2399, what);
            if reproduce {
                for k in &mut w.of[own as usize..] {
                    if *k != NONE && tops[*k as usize] == b {
                        *k = MAIN;
                    }
                }
            }
        }
    }
}

fn candidates(
    found: &Watershed,
    tops: &[u32],
    near: &[isize; 27],
    v: &[u8],
    half: [u8; 2],
    size: Size,
    threads: usize,
) -> Vec<Candidate> {
    let (basin_of, basins) = (&found.of, &found.basins);
    let rows: Vec<_> = inner(size).map(|(_, range)| range).collect();
    let [w, h, _] = size;
    let of_row = |row: &std::ops::Range<usize>| {
        // how many of each column's nine voxels around the row have the value
        let mut columns = vec![0u8; row.len() + 2];
        for z in 0..3 {
            for y in 0..3 {
                let first = row.start + z * w * h + y * w - w * h - w - 1;
                for (n, k) in columns.iter_mut().zip(&v[first..]) {
                    *n += u8::from((half[0]..=half[1]).contains(k));
                }
            }
        }
        let mut out = Vec::new();
        for (at, n) in row.clone().zip(columns.windows(3)) {
            if n[0] + n[1] + n[2] < ALIKE {
                continue;
            }
            let basin = tops[basin_of[at] as usize];
            if basin <= MAIN {
                continue;
            }
            let around = near.iter().map(|&s| at.wrapping_add_signed(s));
            let mains = around.filter(|&j| {
                (half[0]..=half[1]).contains(&v[j]) && tops[basin_of[j] as usize] == MAIN
            });
            out.push(Candidate {
                at,
                basin,
                beside: mains.count() as u8,
                own: basins[basin as usize].own as usize == at,
                marked: false,
            });
        }
        out
    };
    crate::segmentation::parallel(threads, || {
        rows.par_iter().map(of_row).flatten_iter().collect()
    })
}
