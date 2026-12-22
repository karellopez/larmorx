// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The watershed itself (`mri_watershed/mri_watershed.cpp`): `CharSorting` (3437-3496),
//! `sqroot` (3499-3510), `Analyze` (3516-3595), `FindBasin` (3598-3606), `Lookat` (3609-3686)
//! and `Test` (3689-3803).
//!
//! `CharSorting`'s tables (`Table[k]`, a square array of `sqroot(tabdim[k])` rows per value `k`,
//! the voxels two in from the borders in scan order) are one array of coordinates grouped by
//! value in scan order: `Analyze` tests, from `Imax - 1` down to 1, the first `tabdim[k]`
//! voxels of each value, in that order.
//!
//! **FS-1656** (memory contents): `Analyze`'s main basin size adds, for each seed point, the size
//! of the seed's basin, but a seed joined to the global minimum's basin points at that voxel's
//! cell, which FreeSurfer reads as a basin: it adds the address of the global basin's record (a
//! number that changes from run to run, about 10^14 per seed), prints it and compares it later
//! (`PostAnalyze`'s test for a main basin too small, never true with a seed). By default the
//! global basin's size alone (rule A); `reproduce`: each such seed adds 0x555555559000 (a
//! deterministic stand-in for a heap address), noted.

use std::io::Write;

use larmorx_core::defects::FS_1656;
use larmorx_freesurfer_core::globals::Globals;

use super::types::{Cell, MriVariables, Next, StripParms, create_basin_cell};
use super::vox::{idx, set_vox};

/// The stand-in for the global basin record's address (FS-1656 in `reproduce`).
pub const BASIN_ADDRESS: u64 = 0x5555_5555_9000;

/// `sqroot(r)`: the integer square root rounded up.
pub fn sqroot(r: i32) -> i32 {
    let i = f64::from(r).sqrt() as i32;
    if i.wrapping_mul(i) < r { i + 1 } else { i }
}

/// `CharSorting`'s result: the voxels (two in from the borders, value above 0) grouped by value,
/// in scan order within a value.
pub struct Sorted {
    /// The coordinates of every value's voxels, value after value.
    pub coords: Vec<[u16; 3]>,
    /// Where each value's voxels start in `coords` (257 entries).
    pub start: Vec<usize>,
}

/// `CharSorting(MRI_var)`: `sqrdim[k] = sqroot(tabdim[k])` for the values 1 to `Imax`, `count`
/// the histogram of the voxels sorted.
pub fn char_sorting(v: &mut MriVariables) -> Sorted {
    for k in 1..=v.imax as usize {
        v.sqrdim[k] = sqroot(v.tabdim[k] as i32) as i64 as u64;
    }
    let src = v.mri_src.as_ref().expect("mri_src is set");
    let c = src.chunk.as_ref().expect("voxels");
    let mut counts = [0usize; 256];
    for k in 2..v.depth - 2 {
        for j in 2..v.height - 2 {
            let row = idx(src, 0, j, k);
            for i in 2..v.width - 2 {
                counts[c[row + i as usize] as usize] += 1;
            }
        }
    }
    let mut start = vec![0usize; 257];
    for val in 1..256 {
        start[val + 1] = start[val] + counts[val];
    }
    let mut fill = start.clone();
    let mut coords = vec![[0u16; 3]; start[256]];
    for k in 2..v.depth - 2 {
        for j in 2..v.height - 2 {
            let row = idx(src, 0, j, k);
            for i in 2..v.width - 2 {
                let val = c[row + i as usize] as usize;
                if val != 0 {
                    v.count[val] = v.count[val].wrapping_add(1);
                    coords[fill[val]] = [i as u16, j as u16, k as u16];
                    fill[val] += 1;
                }
            }
        }
    }
    Sorted { coords, start }
}

/// `FindBasin(cell)`: from a joined voxel, the first cell along the `next` links that is not
/// joined (type 1).
fn find_basin(v: &MriVariables, cell: usize) -> usize {
    let mut c = match v.basin[cell].next {
        Next::Cell(t) => t as usize,
        _ => cell,
    };
    while v.basin[c].typ == 1 {
        c = match v.basin[c].next {
            Next::Cell(t) => t as usize,
            _ => break,
        };
    }
    c
}

/// The basin record of a basin's cell.
fn basin_of(v: &MriVariables, cell: usize) -> usize {
    match v.basin[cell].next {
        Next::Basin(b) => b as usize,
        other => panic!("cell {cell} of type {} holds {other:?}", v.basin[cell].typ),
    }
}

/// `Lookat(i, j, k, val, &dpt, &admax, &nb, adtab, parms, MRI_var)`: a neighbour's basin (its
/// own, or the one it is joined to): the deepest so far becomes `admax`; one whose depth is within
/// the preflooding height of `val` joins `adtab` (once).
#[allow(clippy::too_many_arguments)]
fn lookat(
    v: &MriVariables,
    hp: u8,
    cell: usize,
    val: u8,
    dpt: &mut i32,
    admax: &mut usize,
    adtab: &mut [usize; 27],
    nb: &mut usize,
) {
    if v.basin[cell].typ == 0 {
        return;
    }
    let add = if v.basin[cell].typ == 1 {
        find_basin(v, cell)
    } else {
        cell
    };
    let d = v.basins[basin_of(v, add)].depth;
    if i32::from(d) > *dpt {
        *admax = add;
        *dpt = i32::from(d);
    }
    if 100 * (i32::from(d) - i32::from(val)) < i32::from(hp) * i32::from(v.imax)
        && !adtab[..*nb].contains(&add)
    {
        adtab[*nb] = add;
        *nb += 1;
    }
}

/// `Test(crd, parms, MRI_var)`: the voxel joins the deepest neighbouring basin (merging into it
/// the neighbours' basins within the preflooding height) or starts a basin of its own.
pub fn test(v: &mut MriVariables, parms: &StripParms, i: i32, j: i32, k: i32) {
    let me = v.cell_index(i, j, k);
    let (val, tp) = {
        let src = v.mri_src.as_ref().expect("mri_src is set");
        let c = src.chunk.as_ref().expect("voxels");
        let val = c[idx(src, i, j, k)];
        let mut tp = 0;
        if parms.watershed_analyze != 0 {
            let mut mean = 0i32;
            let mut var = 0i32;
            for a in -1..2 {
                for b in -1..2 {
                    for cc in -1..2 {
                        let t = i32::from(c[idx(src, i + a, j + b, k + cc)]);
                        mean += t;
                        var += t * t;
                    }
                }
            }
            mean /= 27;
            var = var / 27 - mean * mean;
            tp = i32::from(mean >= v.wm_min && mean <= v.wm_max && var <= v.wm_variance);
        }
        (val, tp)
    };
    let mut adtab = [0usize; 27];
    let mut nb = 0usize;
    let mut dpt = -1i32;
    let mut admax = me;
    let (w, h) = (v.width as usize, v.height as usize);
    let wh = w * h;
    for n in [me - wh, me + wh, me - w, me + w, me - 1, me + 1] {
        lookat(
            v, parms.hpf, n, val, &mut dpt, &mut admax, &mut adtab, &mut nb,
        );
    }
    if dpt == -1 {
        v.basins.push(create_basin_cell(
            i32::from(val),
            1,
            if tp != 0 { 1 } else { 0 },
        ));
        v.basin[me] = Cell {
            typ: 2,
            next: Next::Basin((v.basins.len() - 1) as u32),
        };
        v.basinnumber = v.basinnumber.wrapping_add(1);
        return;
    }
    let admax_type = v.basin[admax].typ;
    if admax_type == 3 && i32::from(val) <= v.wm_min && val > 0 {
        v.gmnumber[val as usize] = v.gmnumber[val as usize].wrapping_add(1);
    }
    v.basin[me] = Cell {
        typ: 1,
        next: Next::Cell(admax as u32),
    };
    let bmax = basin_of(v, admax);
    v.basins[bmax].size = v.basins[bmax].size.wrapping_add(1);
    if tp != 0 && admax_type != 3 {
        v.basins[bmax].ambiguous = v.basins[bmax].ambiguous.wrapping_add(1);
    }
    let with_ambiguous = !(tp == 0 || admax_type == 3);
    for &a in &adtab[..nb] {
        if a != admax {
            let ba = basin_of(v, a);
            let (size, amb) = (v.basins[ba].size, v.basins[ba].ambiguous);
            v.basins[bmax].size = v.basins[bmax].size.wrapping_add(size);
            if with_ambiguous {
                v.basins[bmax].ambiguous = v.basins[bmax].ambiguous.wrapping_add(amb);
            }
            v.basin[a] = Cell {
                typ: 1,
                next: Next::Cell(admax as u32),
            };
            v.basinnumber = v.basinnumber.wrapping_sub(1);
        }
    }
    if v.basins[bmax].size > v.basinsize {
        v.basinsize = v.basins[bmax].size;
    }
}

/// `Analyze(parms, MRI_var)`: every sorted voxel tested from `Imax - 1` down to 1; the main
/// basin's size printed with its volume; the global minimum's and the seeds' voxels given back
/// their values.
pub fn analyze(
    g: &mut Globals,
    out: &mut dyn Write,
    parms: &StripParms,
    v: &mut MriVariables,
    sorted: &Sorted,
) {
    v.basinnumber = 0;
    v.basinsize = 0;
    let imax = v.imax as usize;
    for pos in (1..imax).rev() {
        let d = v.tabdim[pos] as i32;
        let have = sorted.start[pos + 1] - sorted.start[pos];
        let n = (d.max(0) as usize).min(have);
        for l in 0..n {
            let [i, j, k] = sorted.coords[sorted.start[pos] + l];
            test(v, parms, i32::from(i), i32::from(j), i32::from(k));
        }
    }
    let gi = v.cell_index(v.i_global_min, v.j_global_min, v.k_global_min);
    v.main_basin_size = v
        .main_basin_size
        .wrapping_add(v.basins[basin_of(v, gi)].size);
    for n in 0..parms.nb_seed_points.max(0) as usize {
        let s = parms.seed_coord[n];
        let c = v.cell_index(s[0], s[1], s[2]);
        match v.basin[c].next {
            Next::Basin(b) => {
                v.main_basin_size = v.main_basin_size.wrapping_add(v.basins[b as usize].size);
            }
            Next::Cell(_) => {
                g.notices.add(
                    &FS_1656,
                    "mri_watershed: the main basin's size adds, for a seed joined to the global \
                     minimum's basin, a heap address read as a size (a number that changes from \
                     run to run)",
                );
                if g.notices.reproduce() {
                    v.main_basin_size = v.main_basin_size.wrapping_add(BASIN_ADDRESS);
                }
            }
            Next::Null | Next::Value(_) => {}
        }
    }
    let src = v.mri_src.as_ref().expect("mri_src is set");
    let vol_elt = f64::from(src.vg.xsize * src.vg.ysize * src.vg.zsize);
    let _ = write!(
        out,
        "\n      main basin size={:8} voxels, voxel volume ={} ",
        v.main_basin_size as i64,
        larmorx_core::cfmt::f(f64::from(vol_elt as f32), 3)
    );
    let _ = write!(
        out,
        "\n                     = {} mmm3 = {} cm3",
        larmorx_core::cfmt::f(v.main_basin_size as f64 * vol_elt, 0),
        larmorx_core::cfmt::f(f64::from(v.main_basin_size as f32) / 1000.0 * vol_elt, 3)
    );
    let (ig, jg, kg, int_global_min) = (
        v.i_global_min,
        v.j_global_min,
        v.k_global_min,
        v.int_global_min,
    );
    set_vox(v.src_mut(), ig, jg, kg, int_global_min as u8);
    for n in 0..parms.nb_seed_points.max(0) as usize {
        let s = parms.seed_coord[n];
        set_vox(v.src_mut(), s[0], s[1], s[2], s[3] as u8);
    }
    let _ = out.flush();
}
