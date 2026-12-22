// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIScorrectTopology` (`utils/mrisurf_defect.cpp` 7825-8972): the topology fixer's driver.
//! Relay 72 of track C brought its first part (to line 8152): the defects found, segmented,
//! merged and arbitrated, the gray/white border means, the smoothed original positions, the
//! curvature and normal-dot distributions and the three defect files; the retessellation and what
//! follows come in the next parts (`docs/freesurfer/queue.md` 3.4-19 to 3.4-24).

use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::diag::{
    DIAG_SAVE_DIAGS, DIAG_SHOW, DIAG_VERBOSE, DIAG_WRITE, diag_break,
};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{Histogram, histo_alloc};
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::curvfile::write_curvature;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, ORIGINAL_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{
    discrete, metric, mp, nbhd, positions, props11, readwrite, valfile, valmarks,
};
use larmorx_freesurfer_volume::coords::get_surface_ras_to_voxel_matrix;

use crate::corrected::{Corrected, build_corrected};
use crate::segment::{
    find_defect_convex_hull, find_gray_white_border_mean, mark_all_defects,
    mark_ambiguous_vertices, mark_retained_part_of_defect, merge_neighboring_defects,
    rip_all_defects, segment_defects,
};
use crate::stats::{
    compute_gray_white_border_distributions, compute_joint_gray_white_border_distributions,
    compute_surface_statistics,
};
use crate::types::{
    DISCARD_VERTEX, DefectList, FaceDefectList, GREEDY_SEARCH, MARK_AMBIGUOUS, MARK_SEGMENTED,
    TopologyParms, Tp,
};

/// `LEFT_HEMISPHERE`.
const LEFT_HEMISPHERE: i32 = 0;

/// Where [`correct_topology`] stopped.
pub enum Correction {
    /// `topology_fixing_exit_after_diag` (`-diagonly`): FreeSurfer returns `NULL` after the
    /// three defect files.
    AfterDiag,
    /// The state after the defect files, for the parts that follow (not ported yet).
    Segmented(Box<State>),
}

/// The fixer's state after its first part.
pub struct State {
    pub fdl: FaceDefectList,
    pub dl: DefectList,
    pub ninitialfaces: i32,
    pub h_k1: Histogram,
    pub h_k2: Histogram,
    pub h_dot: Histogram,
    pub mri_k1_k2: Mri,
    /// The corrected surface's first form ([`build_corrected`]).
    pub corrected: Corrected,
    /// The joint gray/white histogram (256 x 256, `float`).
    pub mri_gray_white: Mri,
    pub h_gray: Histogram,
    pub h_white: Histogram,
    pub h_border: Histogram,
    pub h_grad: Histogram,
    /// The initial surface statistics (not in the greedy search).
    pub tp0: Option<Tp>,
}

/// The per-defect distributions before a defect's retessellation (lines 8436-8447): the defects
/// marked, [`compute_gray_white_border_distributions`] for defect `i` into the state's four
/// histograms, the marks cleared.
pub fn defect_distributions(
    g: &mut Globals,
    dir: Option<&Path>,
    mris: &mut Mris,
    st: &mut State,
    i: usize,
) {
    mark_all_defects(mris, &st.dl, 1);
    compute_gray_white_border_distributions(
        g,
        dir,
        mris,
        &st.dl.defects[i],
        &mut st.h_white,
        &mut st.h_gray,
        &mut st.h_border,
        &mut st.h_grad,
    );
    mark_all_defects(mris, &st.dl, 0);
}

/// A caller's look at the fixer after each defect's retessellation (the probes' records): the
/// defect's index, the state, the search's run-long state and the Euler line's numbers (the
/// surface's Euler number, its vertices, edges and faces; zeros in the greedy search, which prints
/// none).
pub type DefectWatch<'a> = &'a mut dyn FnMut(usize, &State, &crate::optimal::GaStatics, [i32; 4]);

/// The Euler number of the corrected surface as the per-defect lines count it: the faces, the
/// vertices neither ripped nor alone, half their neighbour counts as edges.
pub fn corrected_euler(mc: &Mris) -> [i32; 4] {
    let nf = mc.nfaces;
    let (mut ne, mut nv) = (0i32, 0i32);
    for tt in 0..usize::try_from(mc.nvertices).unwrap_or(0) {
        if mc.vertex(tt).ripflag != 0 {
            continue;
        }
        let vnum = i32::from(mc.topology(tt).vnum);
        if vnum == 0 {
            continue;
        }
        ne += vnum;
        nv += 1;
    }
    ne /= 2;
    [nv + nf - ne, nv, ne, nf]
}

/// The retessellation of every defect in turn (`MRIScorrectTopology`, lines 8433-8755): with
/// `correct_defect` only that defect; its distributions ([`defect_distributions`]); its
/// retessellation ([`crate::search::tessellate_defect`]; with `-mappings`, outside the greedy search,
/// [`crate::mapping`]: an error by default, FreeSurfer's first search and crash with `reproduce`); outside the greedy search `After retessellation of defect <i> (v0=<vno>), euler
/// #=<x> (<v>,<e>,<f>) : difference with theory (<t>) = <t - x> ` on standard error, the theory
/// being `3 + <defect number> - <defects>`; after the defect `correct_defect` names, `TERMINATING
/// PROGRAM AFTER CORRECTED DEFECT` (`ErrorExit`, `ERROR_BADPARM`).
#[allow(clippy::too_many_arguments)]
pub fn retessellate_defects(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    mri: &Mri,
    st: &mut State,
    parms: &mut TopologyParms,
    gst: &mut crate::optimal::GaStatics,
    n_threads: usize,
    mut watch: Option<DefectWatch>,
) -> Result<(), Fatal> {
    let ndefects = st.dl.ndefects();
    for i in 0..ndefects {
        if parms.correct_defect >= 0 && i as i32 != parms.correct_defect {
            continue;
        }
        if i as i32 == g.gdiag_no {
            diag_break();
        }
        defect_distributions(g, dir, mris, st, i);
        // -mappings (FS-1579): the first search on the statuses taken again, then the crash
        let mapping = parms.search_mode != GREEDY_SEARCH && parms.optimal_mapping != 0;
        if mapping {
            crate::mapping::refuse(g, io)?;
            parms.check_surface_intersection = 1;
            crate::mapping::first_mapping(g, io, mris, &mut st.dl.defects[i], parms.keep);
        }
        {
            let State {
                dl,
                corrected,
                h_k1,
                h_k2,
                h_dot,
                mri_k1_k2,
                mri_gray_white,
                h_white,
                h_gray,
                ..
            } = &mut *st;
            let inp = crate::tessellate::Inputs {
                mri,
                h_k1,
                h_k2,
                mri_k1_k2,
                mri_gray_white,
                h_dot,
            };
            let mut sv = crate::save::Saver { dir, mris };
            crate::search::tessellate_defect(
                g,
                sg,
                io,
                gst,
                &mut sv,
                &mut corrected.mris,
                &mut dl.defects[i],
                &corrected.vertex_trans,
                &inp,
                h_white,
                h_gray,
                parms,
                n_threads,
            )?;
        }
        if mapping {
            return Err(crate::mapping::after_first_search(
                io,
                &st.corrected.mris,
                &st.dl.defects[i],
                i,
                ndefects,
            ));
        }
        let mut nums = [0i32; 4];
        if parms.search_mode != GREEDY_SEARCH {
            nums = corrected_euler(&st.corrected.mris);
            let d = &st.dl.defects[i];
            let theoric = 3 + d.defect_number - ndefects as i32;
            let _ = writeln!(
                io.err,
                "After retessellation of defect {i} (v0={}), euler #={} ({},{},{}) : difference with theory ({theoric}) = {} ",
                d.vertices[0],
                nums[0],
                nums[1],
                nums[2],
                nums[3],
                theoric - nums[0]
            );
        }
        if let Some(w) = watch.as_deref_mut() {
            w(i, st, gst, nums);
        }
        if parms.correct_defect >= 0 && i as i32 == parms.correct_defect {
            larmorx_freesurfer_core::log::error_exit(
                g,
                io.err,
                larmorx_freesurfer_core::log::ERROR_BADPARM,
                "TERMINATING PROGRAM AFTER CORRECTED DEFECT\n",
            )?;
        }
    }
    Ok(())
}

/// The end of `MRIScorrectTopology` (lines 8765-8971): with
/// `DIAG_SAVE_DIAGS` each defect's kept vertices' curvature its number plus 1 on the corrected
/// surface, written (`writing corrected defect labels to <dir>/<hemi>.fixed.defect_labels.mgz`,
/// standard output); the face lists checked (`mrisCheckSurface`); with `DIAG_SHOW` and verbose
/// `checking corrected surface for self-intersection...`; the neighbourhoods forgotten; on standard
/// error `computing original vertex metric properties...`, the original positions' metric
/// properties, `storing new metric properties...`, `computing tessellation statistics...` and the
/// statistics; every vertex marked but the defects' and their borders'; `performing soap bubble on
/// retessellated vertices for <nsmooth> iterations...`, the soap bubble on the original positions,
/// saved as the original ones; marks cleared; the statistics again; the temporary positions back;
/// `tessellation finished, orienting corrected surface...`; `<m> mutations (<p>%), <c> crossovers
/// (<p>%), <k> vertices were eliminated` (or `<k> vertices were eliminated` without any); the
/// surface rebuilt without its ripped vertices and faces, with the uncorrected surface's
/// hemisphere and name. The greedy search adds its faces ([`crate::greedy::add_all_defect_faces`])
/// before the face lists' check and orients them
/// ([`crate::greedy::orient_retessellated_surface`]) after `tessellation finished, ...`;
/// With `-save` the end's orientation files ([`crate::save::save_orientation`]) after the greedy
/// search's orientation.
#[allow(clippy::too_many_arguments)]
pub fn finish_correction(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    st: State,
    parms: &TopologyParms,
    nsmooth: i32,
    gst: &crate::optimal::GaStatics,
) -> Result<Mris, Fatal> {
    use larmorx_freesurfer_core::cstd::fmt_f;
    use larmorx_freesurfer_surf::{props, props8, soap, toprest};
    let State {
        dl,
        corrected:
            Corrected {
                mris: mut mc,
                vertex_trans,
                ..
            },
        ..
    } = st;
    if g.gdiag & DIAG_SAVE_DIAGS != 0 {
        metric::clear_curvature(&mut mc);
        for (i, d) in dl.defects.iter().enumerate() {
            for &v in &d.vertices {
                let vd = mc.vertex_mut(vertex_trans[v as usize] as usize);
                if vd.ripflag == 0 {
                    vd.curv = (i + 1) as f32;
                }
            }
        }
        let path = larmorx_freesurfer_core::utils::file_name_path(&mris.fname);
        let hemi = if mris.hemisphere == LEFT_HEMISPHERE {
            "lh"
        } else {
            "rh"
        };
        let fname = format!("{path}/{hemi}.fixed.defect_labels.mgz");
        let _ = writeln!(io.out, "writing corrected defect labels to {fname}");
        write_curvature(g, io, dir, &mut mc, &fname, None)?;
    }
    if parms.search_mode == GREEDY_SEARCH {
        crate::greedy::add_all_defect_faces(g, sg, io, &mut mc, &dl, &vertex_trans)?;
    }
    props8::check_surface(&mc, io);
    if g.gdiag & DIAG_SHOW != 0 && g.gdiag & DIAG_VERBOSE != 0 {
        let _ = writeln!(
            io.err,
            "checking corrected surface for self-intersection..."
        );
        positions::save_vertex_positions(g, io, &mut mc, TMP_VERTICES)?;
        positions::restore_vertex_positions(g, io, &mut mc, ORIGINAL_VERTICES)?;
        let mht = Mht::create_face_table(g, io.err, &mc)?;
        drop(mht);
        positions::restore_vertex_positions(g, io, &mut mc, TMP_VERTICES)?;
    }
    toprest::forget_neighborhoods(g, sg, io.err, &mut mc);
    let _ = writeln!(io.err, "computing original vertex metric properties...");
    positions::restore_vertex_positions(g, io, &mut mc, ORIGINAL_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, &mut mc)?;
    let _ = writeln!(io.err, "storing new metric properties...");
    let _ = writeln!(io.err, "computing tessellation statistics...");
    let mut e: Vec<u8> = Vec::new();
    props::print_tessellation_stats(g, sg, io, &mut mc, &mut e)?;
    let _ = io.err.write_all(&e);
    discrete::set_marks(&mut mc, 1);
    let nv = mc.nvertices;
    for d in &dl.defects {
        for &v in d.vertices.iter().chain(d.border.iter()) {
            let vno = vertex_trans[v as usize];
            if vno < 0 || vno >= nv {
                continue;
            }
            mc.vertex_mut(vno as usize).marked = 0;
        }
    }
    let _ = writeln!(
        io.err,
        "performing soap bubble on retessellated vertices for {nsmooth} iterations..."
    );
    soap::soap_bubble_vertex_positions(g, io, &mut mc, nsmooth);
    positions::save_vertex_positions(g, io, &mut mc, ORIGINAL_VERTICES)?;
    discrete::clear_marks(&mut mc);
    let mut e: Vec<u8> = Vec::new();
    props::print_tessellation_stats(g, sg, io, &mut mc, &mut e)?;
    let _ = io.err.write_all(&e);
    positions::restore_vertex_positions(g, io, &mut mc, TMP_VERTICES)?;
    let _ = writeln!(
        io.err,
        "tessellation finished, orienting corrected surface..."
    );
    if parms.search_mode == GREEDY_SEARCH {
        crate::greedy::orient_retessellated_surface(g, sg, io, &mut mc)?;
    }
    if parms.save_fname.is_some() {
        crate::save::save_orientation(g, io, dir, mris, &mut mc, &dl, &vertex_trans, parms)?;
    }
    let (nmut, ncross, nkilled) = (gst.nmut, gst.ncross, gst.nkilled);
    if nmut + ncross > 0 {
        let pct = |n: i64| {
            let x = n as f32 * 100.0 / (nmut + ncross) as f32;
            fmt_f(f64::from(x), 2, 1)
        };
        let _ = writeln!(
            io.err,
            "{nmut} mutations ({}%), {ncross} crossovers ({}%), {nkilled} vertices were eliminated",
            pct(nmut),
            pct(ncross)
        );
    } else {
        let _ = writeln!(io.err, "{nkilled} vertices were eliminated");
    }
    let mut fin =
        larmorx_freesurfer_deform::ripremove::remove_ripped_surface_elements(g, sg, io, &mc)?;
    fin.hemisphere = mris.hemisphere;
    fin.fname = mris.fname.clone();
    Ok(fin)
}

/// `FEQUAL(a, b)` of two `float`s: `fabs(a - b) < FLT_EPSILON` in `float`.
fn fequal(a: f32, b: f32) -> bool {
    (a - b).abs() < f32::EPSILON
}

/// `MRIScorrectTopology(mris, mri, mri_wm, nsmooth, parms, defectbase)` up to its three defect
/// files (lines 7825-8152). `topology_fixing_exit_after_diag` is `exit_after_diag`.
///
/// `\nCorrection of the Topology` on standard error; the surface-RAS-to-voxel matrix of `mri`
/// kept for the sampling (`MATRIX_ALLOCATION`); the canonical (spherical) positions centred
/// (`MRIScenterSphere`) and saved; the ambiguous faces marked ([`mark_ambiguous_vertices`]),
/// `segmenting defects...`, the defects segmented ([`segment_defects`]); every vertex's `val` 0
/// and each defect's vertices' `val` its area (with `DIAG_WRITE` and verbose written to
/// `defect_area`); `<n> defects found, arbitrating ambiguous regions...`; metric properties, marks
/// and curvature cleared; neighbouring defects merged ([`merge_neighboring_defects`]); for each
/// defect its retained part ([`mark_retained_part_of_defect`], `parms->keep`) and convex hull
/// ([`find_defect_convex_hull`]); `<n> vertices coincident` (pairs of kept defect or border
/// vertices at the same canonical position: with `DIAG_SHOW` each `defect <i>, vertices <a> and
/// <b> coincident!` and an empty line after the count). On the original positions, with the
/// defects ripped, the gray/white border means ([`find_gray_white_border_mean`]); the original
/// positions smoothed twice (`MRISaverageVertexPositions`) and saved as the original ones, the
/// unsmoothed back as current; neighbourhoods of size 2; the principal-curvature and normal-dot
/// distributions (histograms of 100 bins, a 100 x 100 `float` image). Each defect vertex's
/// curvature -1 (discarded) or 1 (with `DIAG_SAVE_DIAGS`, or `DIAG_WRITE` and verbose, written to
/// `defect_status`); metric properties; the curvature cleared (with `DIAG_WRITE` and verbose the
/// per-defect logs). Then the three files, each a curvature written on the surface's name
/// (`MRISwriteCurvature`, `<defectbase>_labels`, `_borders`, `_chull`, each followed by `FS_GII`'s
/// value when set): the defects' vertices' curvature their number plus 1; then the borders' too;
/// then the convex hulls' 2, the borders' -1 and the vertices' their number plus 1.
#[allow(clippy::too_many_arguments)]
pub fn correct_topology(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    mri: &Mri,
    parms: &TopologyParms,
    defectbase: Option<&str>,
    exit_after_diag: bool,
) -> Result<Correction, Fatal> {
    let defectbase = defectbase.unwrap_or("defect");
    let _ = write!(io.err, "\nCorrection of the Topology\n");
    positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    let mut vg = mri.vg.clone();
    sg.voxel_from_sras = get_surface_ras_to_voxel_matrix(g, io.out, io.err, &mut vg)?;
    positions::restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
    metric::center_sphere(g, io, mris)?;
    positions::save_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;

    let fdl = mark_ambiguous_vertices(g, io, dir, mris, MARK_AMBIGUOUS)?;
    let ninitialfaces = mris.nfaces;
    let _ = writeln!(io.err, "segmenting defects...");
    let mut dl = segment_defects(g, io, dir, mris, MARK_AMBIGUOUS, MARK_SEGMENTED)?;
    valmarks::set_vals(mris, 0.0);
    for (i, defect) in dl.defects.iter_mut().enumerate() {
        defect.defect_number = i as i32;
        for &v in &defect.vertices {
            mris.vertex_mut(v as usize).val = defect.area;
        }
    }
    let write_verbose = g.gdiag & DIAG_WRITE != 0 && g.gdiag & DIAG_VERBOSE != 0;
    if write_verbose {
        valfile::write_values(g, io, dir, mris, "defect_area")?;
    }
    let _ = writeln!(
        io.err,
        "{} defects found, arbitrating ambiguous regions...",
        dl.ndefects()
    );
    mp::compute_metric_properties(g, sg, io, mris)?;
    discrete::clear_marks(mris);
    metric::clear_curvature(mris);
    dl = merge_neighboring_defects(io, mris, dl);
    discrete::clear_marks(mris);

    // MHTcreateFaceTable: built and freed by FreeSurfer, used by nothing in between (the retained
    // part's arbitration does not read it); built here too for its messages
    let mht = Mht::create_face_table(g, io.err, mris)?;
    for (i, defect) in dl.defects.iter_mut().enumerate() {
        defect.defect_number = i as i32;
        mark_retained_part_of_defect(g, mris, defect, parms.keep);
        find_defect_convex_hull(g, mris, defect);
    }
    let mut counter = 0i32;
    let show = g.gdiag & DIAG_SHOW != 0;
    for (i, defect) in dl.defects.iter().enumerate() {
        let nv = defect.nvertices();
        let total = nv + defect.nborder();
        for n in 0..total {
            if n < nv && defect.status[n] == DISCARD_VERTEX {
                continue;
            }
            let vno = defect.vertex_or_border(n);
            let v = mris.vertex(vno as usize);
            for n2 in n + 1..total {
                if n2 < nv && defect.status[n2] == DISCARD_VERTEX {
                    continue;
                }
                let vno2 = defect.vertex_or_border(n2);
                if vno == vno2 {
                    continue;
                }
                let vn = mris.vertex(vno2 as usize);
                if fequal(vn.x, v.x) && fequal(vn.y, v.y) && fequal(vn.z, v.z) {
                    counter += 1;
                    if show {
                        let _ =
                            writeln!(io.err, "defect {i}, vertices {vno} and {vno2} coincident!");
                    }
                }
            }
        }
    }
    let _ = writeln!(io.err, "{counter} vertices coincident");
    if show {
        let _ = writeln!(io.err);
    }
    drop(mht);

    positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    rip_all_defects(mris, &dl, 1);
    find_gray_white_border_mean(g, sg, io, mris, mri)?;
    rip_all_defects(mris, &dl, 0);
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    metric::average_vertex_positions(g, io, mris, 2)?;
    positions::save_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;

    nbhd::set_neighborhood_size_and_dist(g, sg, io, mris, 2)?;
    let mut h_k1 = histo_alloc(g, io.err, 100)?;
    let mut h_k2 = histo_alloc(g, io.err, 100)?;
    let mut mri_k1_k2 = mri_alloc(g, io.out, io.err, 100, 100, 1, MRI_FLOAT)?;
    let mut h_dot = histo_alloc(g, io.err, 100)?;
    props11::compute_principal_curvature_distributions(
        g,
        sg,
        io,
        dir,
        mris,
        &mut h_k1,
        &mut h_k2,
        &mut mri_k1_k2,
    )?;
    props11::compute_normal_dot_distribution(g, sg, io, dir, mris, &mut h_dot)?;
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;

    for defect in &dl.defects {
        for (n, &v) in defect.vertices.iter().enumerate() {
            mris.vertex_mut(v as usize).curv = if defect.status[n] == DISCARD_VERTEX {
                -1.0
            } else {
                1.0
            };
        }
    }
    if write_verbose || g.gdiag & DIAG_SAVE_DIAGS != 0 {
        write_curvature(g, io, dir, mris, "defect_status", None)?;
    }
    mp::compute_metric_properties(g, sg, io, mris)?;
    metric::clear_curvature(mris);
    if write_verbose {
        defect_logs(g, dir, mris, &dl);
    }

    if write_verbose {
        positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
        readwrite::write(g, io, dir, mris, "new_orig_uncorrected")?;
        positions::restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
        readwrite::write(g, io, dir, mris, "new_qsphere_uncorrected")?;
        positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    }
    metric::clear_curvature(mris);
    for (i, defect) in dl.defects.iter().enumerate() {
        for &v in &defect.vertices {
            mris.vertex_mut(v as usize).curv = (i + 1) as f32;
        }
    }
    let cc = io
        .env
        .get("FS_GII")
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    write_curvature(
        g,
        io,
        dir,
        mris,
        &format!("{defectbase}_labels{cc}"),
        Some("defect_labels"),
    )?;
    let mut flushed = false;
    for (i, defect) in dl.defects.iter().enumerate() {
        for &v in &defect.border {
            // fflush(stdout) before each border vertex: nothing is written in between
            if !flushed {
                let _ = io.out.flush();
                flushed = true;
            }
            mris.vertex_mut(v as usize).curv = (i + 1) as f32;
        }
    }
    write_curvature(
        g,
        io,
        dir,
        mris,
        &format!("{defectbase}_borders{cc}"),
        Some("defect_borders"),
    )?;
    for (i, defect) in dl.defects.iter().enumerate() {
        for &v in &defect.chull {
            mris.vertex_mut(v as usize).curv = 2.0;
        }
        for &v in &defect.border {
            mris.vertex_mut(v as usize).curv = -1.0;
        }
        for &v in &defect.vertices {
            let _ = io.out.flush();
            mris.vertex_mut(v as usize).curv = (i + 1) as f32;
        }
    }
    write_curvature(
        g,
        io,
        dir,
        mris,
        &format!("{defectbase}_chull{cc}"),
        Some("defect_chull"),
    )?;
    if exit_after_diag {
        return Ok(Correction::AfterDiag);
    }

    let corrected = build_corrected(g, sg, io, mris, &dl, parms)?;
    let h_gray = histo_alloc(g, io.err, 256)?;
    let h_white = histo_alloc(g, io.err, 256)?;
    let h_border = histo_alloc(g, io.err, 256)?;
    let h_grad = histo_alloc(g, io.err, 256)?;
    let mut mri_gray_white = mri_alloc(g, io.out, io.err, 256, 256, 1, MRI_FLOAT)?;
    mark_all_defects(mris, &dl, 1);
    compute_joint_gray_white_border_distributions(g, sg, io, dir, mris, mri, &mut mri_gray_white)?;
    let tp0 = if parms.search_mode != GREEDY_SEARCH {
        Some(compute_surface_statistics(
            g,
            sg,
            io,
            dir,
            mris,
            mri,
            &h_k1,
            &h_k2,
            &mri_k1_k2,
            &mri_gray_white,
            &h_dot,
        )?)
    } else {
        None
    };
    mark_all_defects(mris, &dl, 0);
    Ok(Correction::Segmented(Box::new(State {
        fdl,
        dl,
        ninitialfaces,
        h_k1,
        h_k2,
        h_dot,
        mri_k1_k2,
        corrected,
        mri_gray_white,
        h_gray,
        h_white,
        h_border,
        h_grad,
        tp0,
    })))
}

/// The per-defect logs FreeSurfer writes with `DIAG_WRITE` and verbose (lines 8037-8094): for
/// defect 0 only, `<hemi>.<subject>.defect0.log` (its count and area `%2.3f`, its vertices, `border
/// (<n>)` and its border, `convex hull (<n>)` and its hull) and `<hemi>.<subject>.defects.log` (the
/// totals and every defect's vertices): FreeSurfer's loop over the defects reuses its counter for
/// the totals, which ends it after the first defect. Each defect-0 vertex's curvature becomes 1.
fn defect_logs(g: &Globals, dir: Option<&Path>, mris: &mut Mris, dl: &DefectList) {
    use larmorx_freesurfer_core::cstd::fmt_f;
    let Some(d0) = dl.defects.first() else {
        return;
    };
    let hemi = if mris.hemisphere == LEFT_HEMISPHERE {
        "lh"
    } else {
        "rh"
    };
    let subject = mris.subject_name.clone();
    let open = |name: String| {
        let p = match dir {
            Some(d) => d.join(name),
            None => std::path::PathBuf::from(name),
        };
        std::fs::File::create(p).ok()
    };
    let mut s = format!("{} {}\n", d0.nvertices(), fmt_f(f64::from(d0.area), 2, 3));
    for &v in &d0.vertices {
        s += &format!("{v}\n");
        mris.vertex_mut(v as usize).curv = 1.0;
        if v == g.gdiag_no {
            diag_break();
        }
    }
    s += &format!("\nborder ({})\n", d0.nborder());
    for &v in &d0.border {
        s += &format!("{v}\n");
    }
    s += &format!("\nconvex hull ({})\n", d0.nchull());
    for &v in &d0.chull {
        s += &format!("{v}\n");
    }
    if let Some(mut f) = open(format!("{hemi}.{subject}.defect0.log")) {
        let _ = f.write_all(s.as_bytes());
    }
    let mut total_v = 0i32;
    let mut total_a = 0.0f32;
    for d in &dl.defects {
        total_v += d.nvertices() as i32;
        total_a += d.area;
    }
    let mut s = format!("{total_v} {}\n", fmt_f(f64::from(total_a), 2, 3));
    for d in &dl.defects {
        for &v in &d.vertices {
            s += &format!("{v}\n");
        }
    }
    if let Some(mut f) = open(format!("{hemi}.{subject}.defects.log")) {
        let _ = f.write_all(s.as_bytes());
    }
}
