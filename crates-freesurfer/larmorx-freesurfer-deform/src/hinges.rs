// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISremoveHighAngleHinges` (`utils/mrisurf_deform.cpp` 4085-4144; relay 69 of track C, for
//! `mris_remove_intersection -remove-hah`): the vertices of edges whose hinge angle passes a
//! threshold smoothed by soap bubbles until none is left or the search gives up.

use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::discrete::{clear_marks, dilate_marked};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props10::mris_mark_edge;
use larmorx_freesurfer_surf::soap::soap_bubble_vertex_positions;
use larmorx_freesurfer_surf::valmarks::not_marked;

/// The steps without progress after which the search gives up (`no_progress_max`).
const NO_PROGRESS_MAX: i32 = 5;
/// The last step (`kmax`).
const KMAX: i32 = 100;

/// `MRISremoveHighAngleHinges(mris, AngleThresh, FillHoles, ndil, nsmoothiters, mask)`:
/// `MRISremoveHighAngleHinges(): <thresh %g> <fill> <ndil> <nsmooth> 5 100`; the marks cleared and
/// the vertices of the edges whose hinge angle (degrees) passes `angle_thresh` marked
/// (`MRISmarkEdge`, metric 2, outside `mask` left out, with `fill_holes`); ` Found <n> vertices
/// with high angle hinges` (the edges counted, or the hole filling's added); none: `NO_ERROR` at
/// once. The marks dilated `ndil` times when `ndil > 0`. Then while the count is above 0:
/// `k=<k> num=<n> ===...`; a count not below the last (`step <s> with no progress (num=<n>,
/// old_num=<old>)`, the search given up after 6 such steps in a row) or past step 100 ends it;
/// `  000: <n> high angle hinges ` (FreeSurfer's step number never advances); the marks inverted
/// and the unmarked vertices soap-bubble smoothed `nsmoothiters` times with the marked ones fixed;
/// the marks cleared, the edges marked again (a negative answer ends the loop), dilated. `
/// terminating search with <n> high angle hing vertices remaining`. All on standard output.
/// `NO_ERROR`.
#[allow(clippy::too_many_arguments)]
pub fn remove_high_angle_hinges(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    angle_thresh: f64,
    fill_holes: i32,
    ndil: i32,
    nsmoothiters: i32,
    mask: Option<&Mri>,
) -> Result<i32, Fatal> {
    let thresh = format_double("%g", angle_thresh).unwrap_or_default();
    let _ = writeln!(
        io.out,
        "MRISremoveHighAngleHinges(): {thresh} {fill_holes} {ndil} {nsmoothiters} {NO_PROGRESS_MAX} {KMAX}"
    );
    clear_marks(mris);
    let mut num = mris_mark_edge(g, sg, io, mris, mask, 2, angle_thresh, fill_holes)?;
    let _ = writeln!(io.out, " Found {num} vertices with high angle hinges");
    if num == 0 {
        return Ok(NO_ERROR);
    }
    if ndil > 0 {
        dilate_marked(mris, ndil);
    }
    let (mut k, n, mut no_progress, mut old_num) = (0i32, 0i32, 0i32, mris.nvertices);
    while num > 0 {
        let _ = writeln!(io.out, "k={k} num={num} =================================");
        let _ = io.out.flush();
        if num >= old_num {
            no_progress += 1;
            let _ = writeln!(
                io.out,
                "step {no_progress} with no progress (num={num}, old_num={old_num})"
            );
            let _ = io.out.flush();
            if no_progress > NO_PROGRESS_MAX {
                break;
            }
        } else {
            no_progress = 0;
        }
        if k > KMAX {
            break;
        }
        let _ = writeln!(io.out, "  {n:03}: {num} high angle hinges ");
        let _ = io.out.flush();
        not_marked(mris);
        soap_bubble_vertex_positions(g, io, mris, nsmoothiters);
        clear_marks(mris);
        old_num = num;
        num = mris_mark_edge(g, sg, io, mris, mask, 2, angle_thresh, fill_holes)?;
        if ndil > 0 {
            dilate_marked(mris, ndil);
        }
        k += 1;
    }
    let _ = writeln!(
        io.out,
        "  terminating search with {num} high angle hing vertices remaining"
    );
    Ok(NO_ERROR)
}
