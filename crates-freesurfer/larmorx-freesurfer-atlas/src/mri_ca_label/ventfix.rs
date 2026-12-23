// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Ventricles with holes filled (`-vent-fix`, `-sa-vent-fix`): `VentFix::fixasegps` and
//! `VentFix::ExpandSegIndices` (`utils/ventfix.cpp` 14-248 of FreeSurfer 8.2.0; queue item 3.6-08,
//! track A's relay 80). The file's relabelling of a segment beside another
//! (`relabelSegANeighboringSegB`) is called by no program of the port.

use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, matrix_alloc, matrix_multiply};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_filter::volcluster::{clust_cluster_list2vol, clust_get_clusters};
use larmorx_freesurfer_gca::gcalabel::{Extent, Io};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MRI_INT, Mri, mri_alloc_sequence, mri_copy_header};
use larmorx_freesurfer_mri::vol_geom::xfm_crs2xyz;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, mri_binarize};
use larmorx_freesurfer_volume::mriset::mri_mask;

/// The voxel whose visits FreeSurfer's source prints (`#@# ...`), whatever the options.
const DEBUG: [i32; 3] = [139, 153, 73];

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    format_double(fmt, x).unwrap_or_default()
}

/// `VentFix::fixasegps(asegps, brainmask, "4,43", 0.5, niters, nmax, topo)`: the voxels without a
/// label inside the brain mask gathered in clusters (by faces), and each lateral ventricle (left,
/// then right) grown into the clusters but the largest ([`expand_seg_indices`]).
pub fn fix_aseg_ps(
    io: &mut Io,
    env: &Environment,
    aseg: &Mri,
    brainmask: &Mri,
    niters: i32,
    nmax: i32,
    topo: i32,
) -> Result<Mri, Fatal> {
    let e = Extent::of(aseg);
    let mut bin = mri_alloc_sequence(io.g, io.out, io.err, e.w, e.h, e.d, MRI_INT, 1)?;
    mri_copy_header(io.g, io.out, io.err, aseg, Some(&mut bin))?;
    mri_binarize(
        io.g,
        io.out,
        io.err,
        Pair::Given(aseg, &mut bin),
        0.5,
        1.0,
        0.0,
    )?;
    let masked = mri_mask(
        io.g,
        io.out,
        io.err,
        env,
        Pair::New(&bin),
        brainmask,
        0,
        0.0,
    )?;
    // volumes that do not match: no masked volume, which FreeSurfer reads
    let bin = masked.into_new().ok_or(Fatal::Exit(139))?;
    let list = clust_get_clusters(
        io.g, io.out, io.err, &bin, 0, 0.5, 0.0, 0, 0.0, None, None, false,
    )?;
    let ocn = clust_cluster_list2vol(io.g, io.out, io.err, &list, &bin, 0)?;
    drop((bin, list));
    let mut seg: Option<Mri> = None;
    for segid in [4, 43] {
        let _ = write!(io.out, "\nexpandSegIndices for segid {segid}\n");
        let (new, nc) = expand_seg_indices(
            io,
            seg.as_ref().unwrap_or(aseg),
            segid,
            &ocn,
            niters,
            nmax,
            topo,
        )?;
        let _ = writeln!(
            io.out,
            "segid {segid} niters {niters} nmax {nmax} topo {topo}   nc {nc:5} "
        );
        seg = Some(new);
    }
    Ok(seg.expect("two segments"))
}

/// `VentFix::ExpandSegIndices(seg, segid, ocn, niters, nmax, topo, &nexpansions, centroid, NULL)`:
/// a copy of `seg` in which the voxels of `segid` grow, step by step, into the neighbours (`topo` 1:
/// faces, 2: edges too, 3: corners too) without a label whose cluster in `ocn` is not the first one;
/// until a step adds none, `niters` steps (the first only finds the segment) or more than `nmax`
/// voxels were added (above 0 each); and how many were added. Prints each step's counts and the
/// centre of the voxels added.
fn expand_seg_indices(
    io: &mut Io,
    seg: &Mri,
    segid: i32,
    ocn: &Mri,
    niters: i32,
    nmax: i32,
    topo: i32,
) -> Result<(Mri, i32), Fatal> {
    let mut new = mri_copy(io.g, io.out, io.err, seg, None)?
        .into_new()
        .ok_or(Fatal::Exit(139))?;
    let e = Extent::of(seg);
    let mut idx: Vec<[i32; 3]> = Vec::new();
    let line = |io: &mut Io, iter: i32, n: usize, added: usize, total: i32| {
        let _ = writeln!(io.out, "Iter {iter:3} {n:6} {added:6} {total:6}");
    };
    for c in 0..e.w {
        for r in 0..e.h {
            for s in 0..e.d {
                if mri_get_vox_val(io.g, io.err, seg, c, r, s, 0, 0)? == segid as f32 {
                    idx.push([c, r, s]);
                }
            }
        }
    }
    let mut total = 0i32;
    let mut sum = [0.0f64; 3];
    line(io, 1, idx.len(), idx.len(), total);
    // the voxels already visited add nothing again (what lies around them has a label or stays
    // out), but FreeSurfer's lines about its one voxel are printed at each visit
    let mut visited = 0;
    let mut iter = 1;
    while !(niters > 0 && iter == niters) {
        iter += 1;
        let mut found: Vec<[i32; 3]> = Vec::new();
        for (n, &[c0, r0, s0]) in idx.iter().enumerate() {
            let near = (c0 - DEBUG[0]).abs() <= 1
                && (r0 - DEBUG[1]).abs() <= 1
                && (s0 - DEBUG[2]).abs() <= 1;
            if n < visited && !near {
                continue;
            }
            for dc in -1i32..=1 {
                for dr in -1i32..=1 {
                    for ds in -1i32..=1 {
                        let [c, r, s] = [c0 + dc, r0 + dr, s0 + ds];
                        if c < 0 || c >= e.w || r < 0 || r >= e.h || s < 0 || s >= e.d {
                            continue;
                        }
                        let debug = [c, r, s] == DEBUG;
                        if dc.abs() + dr.abs() + ds.abs() > topo {
                            if debug {
                                let _ =
                                    writeln!(io.out, "#@# {c} {r} {s} topo skip ({c0} {r0} {s0})");
                            }
                            continue;
                        }
                        let m = mri_get_vox_val(io.g, io.err, ocn, c, r, s, 0, 0)?;
                        if debug {
                            let m = cf("%g", f64::from(m));
                            let _ = writeln!(io.out, "#@# {c} {r} {s}  m={m}");
                        }
                        if f64::from(m) < 1.5 {
                            continue;
                        }
                        let v = mri_get_vox_val(io.g, io.err, &new, c, r, s, 0, 0)?;
                        if debug {
                            let v = cf("%g", f64::from(v));
                            let _ = writeln!(io.out, "#@# {c} {r} {s}  m={v}");
                        }
                        if v != 0.0 {
                            continue;
                        }
                        if debug {
                            let _ = writeln!(io.out, "#@# {c} {r} {s}  adding");
                        }
                        found.push([c, r, s]);
                        for (t, x) in sum.iter_mut().zip([c, r, s]) {
                            *t = sse::add64(*t, f64::from(x));
                        }
                        mri_set_vox_val(io.g, io.err, &mut new, c, r, s, 0, segid as f32, 0)?;
                    }
                }
            }
        }
        visited = idx.len();
        let added = found.len();
        idx.append(&mut found);
        total += added as i32;
        line(io, iter, idx.len(), added, total);
        if niters > 0 && iter == niters || added == 0 || nmax > 0 && total > nmax {
            break;
        }
    }
    if total > 0 {
        let mut crs =
            matrix_alloc(io.g, io.out, io.err, 4, 1, MATRIX_REAL)?.ok_or(Fatal::Exit(139))?;
        for (i, t) in sum.iter_mut().enumerate() {
            *t = sse::div64(*t, f64::from(total));
            crs.set_relt(i as i32 + 1, 1, *t as f32);
        }
        crs.set_relt(4, 1, 1.0);
        let m = xfm_crs2xyz(io.g, io.out, io.err, &new.vg, 0, false)?;
        let ras = matrix_multiply(io.g, io.out, io.err, Some(&m), Some(&crs), None)?
            .into_new()
            .ok_or(Fatal::Exit(139))?;
        let f = |x: f64| cf("%6.4f", x);
        let _ = writeln!(
            io.out,
            "Centriod CRS {} {} {}",
            f(sum[0]),
            f(sum[1]),
            f(sum[2])
        );
        let _ = writeln!(
            io.out,
            "Centriod RAS {} {} {}",
            f(f64::from(ras.relt(1, 1))),
            f(f64::from(ras.relt(2, 1))),
            f(f64::from(ras.relt(3, 1)))
        );
    }
    Ok((new, total))
}
