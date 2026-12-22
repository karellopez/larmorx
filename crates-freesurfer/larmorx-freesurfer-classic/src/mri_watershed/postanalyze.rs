// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The watershed's post-analysis (`mri_watershed/mri_watershed.cpp`): `TypeVoxel` (3807-3818),
//! `AroundCell` (3822-3866), `MergeRoutine` (3869-3899), `Merge` (3902-3937), `AddVoxel`
//! (3940-3960), `TRY` (4006-4037), `TRYMERGE` (4040-4065), `BASIN_PRIOR` (4078-4196),
//! `PostAnalyze` (4198-4562) and `Save` (4582-4603).
//!
//! `MergeRoutine` works on a copy of the voxel's cell: the cell itself never changes there, so a
//! voxel can join the border list more than once (FreeSurfer's behaviour, kept). Its border
//! coordinates are bytes (`unsigned char`): they wrap below 0 and above 255.
//!
//! The defects (`larmorx_core::defects`; `docs/findings/freesurfer-mri-watershed.md`):
//! - **FS-1657** (crash): `PostAnalyze`'s search for a complement of a main basin too small reads
//!   each voxel's link instead of the voxel itself: a basin's own voxel is read as a voxel whose
//!   type is the basin's depth, and a basin of depth 1 or 2 met there crashes FreeSurfer
//!   (status 139); the other basins' own voxels are passed over. By default every voxel of the
//!   search box is looked at itself (rule A); `reproduce`: FreeSurfer's reading and its crash.
//! - **FS-1658** (out of bounds): that search box (around the centre, a fifth of the radius) or
//!   the border's growth (`AddVoxel`) reaching outside the volume: FreeSurfer reads and writes
//!   outside it. Its voxels outside the volume are passed over in both modes, noted.

use std::io::Write;

use larmorx_core::defects::{FS_1657, FS_1658};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::note_glibc07;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;

use super::atlas::{prior_transform, to_prior};
use super::types::{Cell, MriVariables, Next, StripParms};
use super::vox::idx;

/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

/// `TypeVoxel(cell)`: the first cell along the `next` links whose type is not 1.
pub fn type_voxel(v: &MriVariables, cell: usize) -> usize {
    let mut c = cell;
    while v.basin[c].typ == 1 {
        match v.basin[c].next {
            Next::Cell(t) => c = t as usize,
            _ => break,
        }
    }
    c
}

/// The basin record a basin's cell holds.
fn record(v: &MriVariables, cell: usize) -> Option<usize> {
    match v.basin[cell].next {
        Next::Basin(b) => Some(b as usize),
        _ => None,
    }
}

/// `MRIvox(mri_src, i, j, k)`.
fn src_at(v: &MriVariables, i: i32, j: i32, k: i32) -> u8 {
    let s = v.src();
    s.chunk.as_ref().expect("voxels")[idx(s, i, j, k)]
}

/// `BASIN_PRIOR(parms, MRI_var)`: each basin's prior (the sum of its voxels' brain priors); the
/// auxiliary basins whose mean prior is above the basin prior merged into the global minimum's.
pub fn basin_prior(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    parms: &StripParms,
    v: &mut MriVariables,
) -> Result<(), Fatal> {
    let t = prior_transform(err, parms)?;
    let brain = parms.mri_atlas_brain.as_ref().expect("the maps are made");
    let (w, h, d) = (v.width, v.height, v.depth);
    for k in 2..d - 2 {
        for j in 2..h - 2 {
            for i in 2..w - 2 {
                let c = v.cell_index(i, j, k);
                if v.basin[c].typ != 0 {
                    let c1 = if v.basin[c].typ == 1 {
                        type_voxel(v, c)
                    } else {
                        c
                    };
                    if let Some(b) = record(v, c1) {
                        v.basins[b].prior = 0.0;
                    }
                }
            }
        }
    }
    for k in 2..d - 2 {
        for j in 2..h - 2 {
            for i in 2..w - 2 {
                let c = v.cell_index(i, j, k);
                if v.basin[c].typ != 0 {
                    let c1 = if v.basin[c].typ == 1 {
                        type_voxel(v, c)
                    } else {
                        c
                    };
                    let (xp, yp, zp) = to_prior(g, &t, i, j, k);
                    if xp > 0 && yp > 0 && zp > 0 && xp < 128 && yp < 128 && zp < 128 {
                        let p =
                            if xp < brain.vg.width && yp < brain.vg.height && zp < brain.vg.depth {
                                super::atlas::get_f32(brain, idx(brain, xp, yp, zp))
                            } else {
                                larmorx_freesurfer_mri::voxel::mri_get_vox_val(
                                    g, err, brain, xp, yp, zp, 0, 0,
                                )?
                            };
                        if let Some(b) = record(v, c1) {
                            v.basins[b].prior += f64::from(p);
                        }
                    }
                }
            }
        }
    }
    let gi = v.cell_index(v.i_global_min, v.j_global_min, v.k_global_min);
    let gb = record(v, gi).expect("the global minimum holds the main basin");
    let nu = f64::from(parms.basinprior);
    let mut nb_merging = 0i32;
    for k in 2..d - 2 {
        for j in 2..h - 2 {
            for i in 2..w - 2 {
                let c = v.cell_index(i, j, k);
                if v.basin[c].typ != 2 {
                    continue;
                }
                let b = record(v, c).expect("an auxiliary basin's record");
                let bc = v.basins[b];
                if bc.prior / bc.size as f64 > nu {
                    v.basins[gb].size = v.basins[gb].size.wrapping_add(bc.size);
                    v.basin[c] = Cell {
                        typ: 1,
                        next: Next::Cell(gi as u32),
                    };
                    v.basinnumber = v.basinnumber.wrapping_sub(1);
                    nb_merging += 1;
                }
            }
        }
    }
    let _ = write!(out, " {nb_merging} basins merged thanks to atlas ");
    Ok(())
}

/// `TRY(i, j, k, MRI_var)`: at least 9 voxels of the 3x3x3 neighbourhood that are main-basin
/// voxels (type 4) or ambiguous voxels of the same basin (types 7 and 8 with the same link) have
/// a value in the white matter's half-height range.
fn try_(v: &MriVariables, i: i32, j: i32, k: i32) -> bool {
    let me = v.basin[v.cell_index(i, j, k)].next;
    let mut n = 0;
    for a in -1..=1 {
        for b in -1..=1 {
            for c in -1..=1 {
                let cell = v.basin[v.cell_index(i + a, j + b, k + c)];
                if cell.typ == 4 || (cell.next == me && (cell.typ == 7 || cell.typ == 8)) {
                    let val = i32::from(src_at(v, i + a, j + b, k + c));
                    if val >= v.wm_half_min && val <= v.wm_half_max {
                        n += 1;
                    }
                }
            }
        }
    }
    n >= 9
}

/// `TRYMERGE(i, j, k, MRI_var)`: at least 6 voxels of the 3x3x3 neighbourhood with the same
/// link are of type 7 or 8.
fn try_merge(v: &MriVariables, i: i32, j: i32, k: i32) -> bool {
    let me = v.basin[v.cell_index(i, j, k)].next;
    let mut n = 0;
    for a in -1..=1 {
        for b in -1..=1 {
            for c in -1..=1 {
                let cell = v.basin[v.cell_index(i + a, j + b, k + c)];
                if cell.next == me && (cell.typ == 7 || cell.typ == 8) {
                    n += 1;
                }
            }
        }
    }
    n >= 6
}

/// `AroundCell(i, j, k, MRI_var)` (byte coordinates): the mean value (in `int`) of the voxel and
/// its face neighbours in a basin, when at least one face neighbour is in none; else 0.
fn around_cell(g: &mut Globals, v: &MriVariables, i: u8, j: u8, k: u8) -> i32 {
    if i == 0
        || j == 0
        || k == 0
        || i32::from(i) + 1 >= v.width
        || i32::from(j) + 1 >= v.height
        || i32::from(k) + 1 >= v.depth
    {
        // a volume over 256 voxels wide: FreeSurfer's byte coordinates wrap to the border
        g.notices.add(
            &FS_1658,
            format!(
                "mri_watershed: the border search's byte coordinates ({i}, {j}, {k}) wrap to the                  volume's edge: FreeSurfer reads outside the volume (passed over)"
            ),
        );
        return 0;
    }
    let (i, j, k) = (i32::from(i), i32::from(j), i32::from(k));
    let mut val = 0i32;
    let mut n = 0i32;
    for (a, b, c) in [
        (i - 1, j, k),
        (i + 1, j, k),
        (i, j - 1, k),
        (i, j + 1, k),
        (i, j, k - 1),
        (i, j, k + 1),
    ] {
        if v.basin[v.cell_index(a, b, c)].typ != 0 {
            val += i32::from(src_at(v, a, b, c));
            n += 1;
        }
    }
    if 6 - n != 0 {
        (val + i32::from(src_at(v, i, j, k))) / (n + 1)
    } else {
        0
    }
}

/// `Bound`: a border voxel (byte coordinates) and its value.
#[derive(Clone, Copy, Debug)]
struct Bound {
    x: u8,
    y: u8,
    z: u8,
    val: u8,
}

/// Whether byte coordinates `(i, j, k)` are inside the volume (FS-1658 outside).
fn inside(g: &mut Globals, v: &MriVariables, i: u8, j: u8, k: u8) -> bool {
    if i32::from(i) < v.width && i32::from(j) < v.height && i32::from(k) < v.depth {
        return true;
    }
    g.notices.add(
        &FS_1658,
        format!(
            "mri_watershed: the border's growth reaches the voxel ({i}, {j}, {k}) outside the \
             volume: FreeSurfer reads and writes outside it (passed over)"
        ),
    );
    false
}

/// `MergeRoutine(i, j, k, val, &n, MRI_var)` on a copy of the cell: a voxel in no basin whose
/// value is within 15 % of `val` joins the new border list.
#[allow(clippy::too_many_arguments)]
fn merge_routine(
    g: &mut Globals,
    v: &MriVariables,
    i: u8,
    j: u8,
    k: u8,
    val: i32,
    n: &mut i32,
    bound2: &mut Vec<Bound>,
) {
    if !inside(g, v, i, j, k) {
        return;
    }
    let cell = v.basin[v.cell_index(i32::from(i), i32::from(j), i32::from(k))];
    if cell.typ < 2 {
        let x = i32::from(src_at(v, i32::from(i), i32::from(j), i32::from(k)));
        if (x - val).abs() * 100 < 15 * val {
            // a cell of type 1 has no border record (none is left at this point)
            if cell.typ != 1 {
                bound2.push(Bound {
                    x: i,
                    y: j,
                    z: k,
                    val: val as u8,
                });
                *n += 1;
            }
        }
    }
}

/// `Merge(i, j, k, val, &n, MRI_var)`: `MergeRoutine` on the 26 neighbours, in FreeSurfer's order.
#[allow(clippy::too_many_arguments)]
fn merge(
    g: &mut Globals,
    v: &MriVariables,
    i: u8,
    j: u8,
    k: u8,
    val: i32,
    n: &mut i32,
    b2: &mut Vec<Bound>,
) {
    let m = |x: u8, d: i32| (i32::from(x) + d) as u8;
    let order: [(i32, i32, i32); 26] = [
        (-1, 0, 0),
        (1, 0, 0),
        (0, -1, 0),
        (0, 1, 0),
        (0, 0, -1),
        (0, 0, 1),
        (-1, -1, -1),
        (-1, -1, 0),
        (-1, -1, 1),
        (-1, 0, -1),
        (-1, 0, 1),
        (-1, 1, -1),
        (-1, 1, 0),
        (-1, 1, 1),
        (1, -1, -1),
        (1, -1, 0),
        (1, -1, 1),
        (1, 0, -1),
        (1, 0, 1),
        (1, 1, -1),
        (1, 1, 0),
        (1, 1, 1),
        (0, -1, -1),
        (0, -1, 1),
        (0, 1, -1),
        (0, 1, 1),
    ];
    for (a, b, c) in order {
        merge_routine(g, v, m(i, a), m(j, b), m(k, c), val, n, b2);
    }
}

/// `AddVoxel(MRI_var)`: the border list grown by one step (`Merge` from each of its voxels, the
/// list's head first); its voxels made main-basin voxels (type 4); the new list kept.
fn add_voxel(g: &mut Globals, v: &mut MriVariables, bound1: &mut Vec<Bound>) -> i32 {
    let mut n = 0i32;
    let mut bound2 = Vec::new();
    for b in bound1.iter().rev() {
        merge(g, v, b.x, b.y, b.z, i32::from(b.val), &mut n, &mut bound2);
    }
    for b in bound1.iter().rev() {
        let c = v.cell_index(i32::from(b.x), i32::from(b.y), i32::from(b.z));
        v.basin[c].typ = 4;
    }
    *bound1 = bound2;
    n
}

/// The complement search of `PostAnalyze` (a main basin smaller than a fifth of the estimate):
/// the largest auxiliary basin under twice the estimate met in a box above the centre becomes a
/// main basin.
fn complement(g: &mut Globals, out: &mut dyn Write, v: &mut MriVariables) -> Result<(), Fatal> {
    let _ = write!(
        out,
        "\n      Main basin size probably too small...looking for complement..."
    );
    let p = (v.rad_brain / 5.0) as i32;
    let mut n: u64 = 0;
    let mut celltp = None;
    let est2 = v.estimated_size.wrapping_mul(2);
    for i in (v.x_cog - f64::from(p)) as i32..(v.x_cog + f64::from(p)) as i32 {
        for j in (v.y_cog - f64::from(2 * p)) as i32..v.y_cog as i32 {
            for k in (v.z_cog - f64::from(p)) as i32..(v.z_cog + f64::from(p)) as i32 {
                if i < 0 || j < 0 || k < 0 || i >= v.width || j >= v.height || k >= v.depth {
                    g.notices.add(
                        &FS_1658,
                        format!(
                            "mri_watershed: the main basin's complement search reaches the voxel \
                             ({i}, {j}, {k}) outside the volume: FreeSurfer reads outside it \
                             (passed over)"
                        ),
                    );
                    continue;
                }
                let me = v.cell_index(i, j, k);
                let cell = match v.basin[me].next {
                    Next::Null => continue,
                    Next::Cell(t) => t as usize,
                    Next::Basin(b) => {
                        let depth = v.basins[b as usize].depth;
                        if depth == 1 || depth == 2 {
                            g.notices.add(
                                &FS_1657,
                                "mri_watershed: the main basin's complement search reads a \
                                 basin's record as a voxel (a basin of depth 1 or 2: FreeSurfer \
                                 crashes)",
                            );
                        } else {
                            g.notices.add(
                                &FS_1657,
                                "mri_watershed: the main basin's complement search reads a \
                                 basin's record as a voxel and passes over the basin's own voxel",
                            );
                        }
                        if g.notices.reproduce() {
                            if depth == 1 || depth == 2 {
                                let _ = out.flush();
                                return Err(Fatal::Exit(SEGFAULT));
                            }
                            continue;
                        }
                        me
                    }
                    Next::Value(_) => continue,
                };
                let c1 = if v.basin[cell].typ == 1 {
                    type_voxel(v, cell)
                } else {
                    cell
                };
                if v.basin[c1].typ == 2
                    && let Some(b) = record(v, c1)
                {
                    let size = v.basins[b].size;
                    if size > n && size < est2 {
                        n = size;
                        celltp = Some(c1);
                    }
                }
            }
        }
    }
    if n != 0 {
        let c = celltp.expect("found with n");
        v.basin[c].typ = 3;
        let _ = writeln!(out, "OK");
        let b = record(v, c).expect("a basin's record");
        v.main_basin_size = v.main_basin_size.wrapping_add(v.basins[b].size);
        let _ = writeln!(
            out,
            "      Corrected main basin size = {:3}",
            v.main_basin_size as i64
        );
    } else {
        let _ = writeln!(out, "Could not find a correcting basin");
    }
    Ok(())
}

/// `PostAnalyze(parms, MRI_var)`: the complement search, the atlas's basin prior, the labelling
/// of the voxels (main basin, empty, ambiguous basins), the ambiguous basins merged where they
/// look like white matter, the final types (3 brain, 0 not); with the watershed alone
/// (`-wat`), the border grown three steps.
pub fn post_analyze(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    parms: &StripParms,
    v: &mut MriVariables,
) -> Result<(), Fatal> {
    if v.main_basin_size < v.estimated_size / 5 {
        complement(g, out, v)?;
    }
    if parms.basinprior != 0.0 {
        let _ = writeln!(out, "Basin Prior");
        basin_prior(g, out, err, parms, v)?;
    }
    let (w, h, d) = (v.width, v.height, v.depth);
    for k in 2..d - 2 {
        for j in 2..h - 2 {
            for i in 2..w - 2 {
                let c = v.cell_index(i, j, k);
                let pb = src_at(v, i, j, k);
                let c1 = if v.basin[c].typ == 1 {
                    type_voxel(v, c)
                } else {
                    c
                };
                match v.basin[c1].typ {
                    3 => {
                        v.basin[c].typ = 4;
                        v.basin[c1].typ = 4;
                        v.basin[c].next = Next::Value(pb);
                    }
                    4 => {
                        v.basin[c].typ = 4;
                        v.basin[c].next = Next::Value(pb);
                    }
                    0 => {
                        v.basin[c].typ = 0;
                        v.basin[c].next = Next::Value(pb);
                    }
                    2 => {
                        if parms.watershed_analyze != 0 {
                            if c != c1 {
                                v.basin[c] = Cell {
                                    typ: 5,
                                    next: Next::Cell(c1 as u32),
                                };
                            }
                            v.basin[c1].typ = 6;
                            if let Some(b) = record(v, c1) {
                                v.basins[b].ambiguous = 0;
                            }
                        } else {
                            v.basin[c].typ = 0;
                            v.basin[c1].typ = 0;
                            v.basin[c].next = Next::Value(pb);
                        }
                    }
                    5 => {
                        let nx = v.basin[c1].next;
                        v.basin[c] = Cell { typ: 5, next: nx };
                    }
                    6 if c != c1 => {
                        v.basin[c] = Cell {
                            typ: 5,
                            next: Next::Cell(c1 as u32),
                        };
                    }
                    _ => {}
                }
            }
        }
    }
    if parms.watershed_analyze != 0 {
        let libm = Libm::new(g.mode());
        let mut n: u64 = 0;
        let mut q = 0i32;
        let mut added_size: u64 = 0;
        loop {
            let mut p = 0i32;
            for k in 2..d - 2 {
                for j in 2..h - 2 {
                    for i in 2..w - 2 {
                        let c = v.cell_index(i, j, k);
                        match v.basin[c].typ {
                            5 if try_(v, i, j, k) => v.basin[c].typ = 7,
                            6 if try_(v, i, j, k) => v.basin[c].typ = 8,
                            _ => {}
                        }
                    }
                }
            }
            for k in 2..d - 2 {
                for j in 2..h - 2 {
                    for i in 2..w - 2 {
                        let c = v.cell_index(i, j, k);
                        let typ = v.basin[c].typ;
                        if typ == 7 {
                            let Next::Cell(c1) = v.basin[c].next else {
                                continue;
                            };
                            let c1 = c1 as usize;
                            if v.basin[c1].typ == 9 {
                                v.basin[c].typ = 9;
                            } else if try_merge(v, i, j, k) {
                                let b = record(v, c1).expect("an ambiguous basin's record");
                                v.basins[b].ambiguous = v.basins[b].ambiguous.wrapping_add(1);
                                let bc = v.basins[b];
                                let lim = f64::from(parms.threshold_analyze)
                                    * libm.pow(bc.size as f64, 1.0 / 3.0)
                                    / 100.0;
                                if bc.ambiguous as f64 >= lim {
                                    let _ = write!(
                                        out,
                                        "\n      ambiguous basin, merged: at least {} ambiguous \
                                         voxels; size: {} voxels",
                                        bc.ambiguous as i64, bc.size as i64
                                    );
                                    p += 1;
                                    n += 1;
                                    v.basin[c].typ = 9;
                                    v.basin[c1].typ = 9;
                                    added_size = added_size.wrapping_add(bc.size);
                                }
                            }
                        } else if typ == 8 && try_merge(v, i, j, k) {
                            let b = record(v, c).expect("an ambiguous basin's record");
                            v.basins[b].ambiguous = v.basins[b].ambiguous.wrapping_add(1);
                            let bc = v.basins[b];
                            let lim = f64::from(parms.threshold_analyze)
                                * libm.pow(bc.size as f64, 1.0 / 3.0)
                                / 100.0;
                            if bc.ambiguous as f64 >= lim {
                                let _ = write!(
                                    out,
                                    "\n      ambiguous basin, merged: at least {} ambiguous \
                                     voxels; size: {} voxels",
                                    bc.ambiguous as i64, bc.size as i64
                                );
                                p += 1;
                                n += 1;
                                v.basin[c].typ = 9;
                                added_size = added_size.wrapping_add(bc.size);
                            }
                        }
                    }
                }
            }
            q += 1;
            if p == 0 {
                break;
            }
        }
        note_glibc07(g, &libm, "pow");
        let _ = write!(
            out,
            "\n      ***** {} basin(s) merged in {q} iteration(s)\n      ***** {} voxel(s) added \
             to the main basin\n",
            n as i32, added_size as i64
        );
    }
    for k in 2..d - 2 {
        for j in 2..h - 2 {
            for i in 2..w - 2 {
                let c = v.cell_index(i, j, k);
                match v.basin[c].typ {
                    4 => v.basin[c].typ = 3,
                    5 | 7 => {
                        let t = match v.basin[c].next {
                            Next::Cell(c1) => v.basin[c1 as usize].typ,
                            _ => 0,
                        };
                        v.basin[c].typ = if t == 3 || t == 9 { 3 } else { 0 };
                    }
                    6 => {
                        v.basin[c].typ = 0;
                        if let Some(b) = record(v, c) {
                            let bc = v.basins[b];
                            if bc.ambiguous != 0 {
                                let _ = writeln!(
                                    out,
                                    "      ambiguous basin, non merged: {} ambiguous voxels; size: \
                                     {} voxels",
                                    bc.ambiguous as i64, bc.size as i64
                                );
                            }
                        }
                    }
                    8 => {
                        if let Some(b) = record(v, c) {
                            let bc = v.basins[b];
                            let _ = writeln!(
                                out,
                                "      ambiguous basin, non merged: {} ambiguous voxels; size: {} \
                                 voxels",
                                bc.ambiguous as i64, bc.size as i64
                            );
                        }
                        // FreeSurfer falls through to type 9's case
                        v.basin[c].typ = 3;
                    }
                    9 => v.basin[c].typ = 3,
                    _ => {}
                }
            }
        }
    }
    if parms.template_deformation == 0 {
        let mut bound1: Vec<Bound> = Vec::new();
        for k in 2..d - 2 {
            for j in 2..h - 2 {
                for i in 2..w - 2 {
                    let c = v.cell_index(i, j, k);
                    if v.basin[c].typ != 0 {
                        let val = around_cell(g, v, i as u8, j as u8, k as u8);
                        if val != 0 {
                            v.basin[c] = Cell {
                                typ: 4,
                                next: Next::Value(val as u8),
                            };
                            if val > v.csf_intensity {
                                bound1.push(Bound {
                                    x: i as u8,
                                    y: j as u8,
                                    z: k as u8,
                                    val: val as u8,
                                });
                            }
                        }
                    }
                }
            }
        }
        for _ in 0..3 {
            add_voxel(g, v, &mut bound1);
        }
    }
    let _ = out.flush();
    Ok(())
}

/// `Save(MRI_var)`: every voxel of the source in no basin (type 0) set to 0.
pub fn save(v: &mut MriVariables) {
    let (w, h, d) = (v.width, v.height, v.depth);
    let basin = std::mem::take(&mut v.basin);
    {
        let src = v.mri_src.as_mut().expect("mri_src is set");
        let c = src.chunk.as_mut().expect("voxels");
        let row = src.vox_per_row as usize;
        let mut n = 0usize;
        for k in 0..d as usize {
            for j in 0..h as usize {
                let o = (k * h as usize + j) * row;
                for i in 0..w as usize {
                    if basin[n].typ == 0 {
                        c[o + i] = 0;
                    }
                    n += 1;
                }
            }
        }
    }
    v.basin = basin;
}
