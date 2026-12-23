// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISread` for a program that never looks at a vertex's neighbours beyond the first ring (relay
//! 83 of track C, for `mri_label2label`): [`read`] is [`readwrite::read`] without its last step, the
//! rings of two and three hops with their distances, a quarter of a small program's time. The same
//! surface else (`max_nsize` 1: a step that asks for more rings finds them then), the same messages
//! and failures: a surface whose rings could be too large for FreeSurfer's lists (1,024 vertices)
//! gets them all here too, so that its error is made.

use std::path::Path;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;

use crate::aaa::{MAX_NEIGHBORS, SurfGlobals};
use crate::alloc;
use crate::coords::{self, Io};
use crate::curvio::apply_fsgii_read;
use crate::mris::Mris;
use crate::names::{
    MRIS_ASCII_TRIANGLE_FILE, MRIS_GEO_TRIANGLE_FILE, MRIS_GIFTI_FILE, MRIS_ICO_FILE,
    MRIS_STL_FILE, MRIS_VOLUME_FILE, MRIS_VTK_FILE, mris_file_name_type,
};
use crate::nbhd;
use crate::readwrite;
use crate::sfile::{c_str, strcpy_checked};

/// Whether no vertex can have [`MAX_NEIGHBORS`] others within three hops: the number of ways of one,
/// two and three steps from it, which are at least as many; and every vertex has a neighbour.
fn small_rings(mris: &Mris) -> bool {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let most = u64::try_from(MAX_NEIGHBORS).unwrap_or(0);
    let near = |v: usize| {
        let t = mris.topology(v);
        let k = usize::try_from(t.vnum).unwrap_or(0);
        let all = t.v.as_deref().unwrap_or(&[]);
        all[..k.min(all.len())].iter().map(|&u| u as usize)
    };
    // (an odd surface, without a vertex or with a lone one: FreeSurfer's own checks see it)
    if n == 0 || (0..n).any(|v| near(v).next().is_none()) {
        return false;
    }
    let one: Vec<u64> = (0..n).map(|v| near(v).count() as u64).collect();
    let step = |from: &[u64]| -> Vec<u64> {
        (0..n)
            .map(|v| near(v).map(|u| from.get(u).copied().unwrap_or(most)).sum())
            .collect()
    };
    let two = step(&one);
    let three = step(&two);
    (0..n).all(|v| one[v] + two[v] + three[v] < most)
}

/// The names that no GIFTI name is tried for (`MRISread`'s own list).
const NAMED: [i32; 6] = [
    MRIS_ASCII_TRIANGLE_FILE,
    MRIS_ICO_FILE,
    MRIS_GEO_TRIANGLE_FILE,
    MRIS_STL_FILE,
    MRIS_VTK_FILE,
    MRIS_GIFTI_FILE,
];

/// `MRISread(fname)`, the rings beyond the first left out (this module's text): every other step, in
/// its order, is [`readwrite::read`]'s with the conversion to tkregister space.
pub fn read(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    fname: &str,
) -> Result<Option<Mris>, Fatal> {
    let fname = c_str(fname);
    let mut ty = mris_file_name_type(g, fname);
    if ty == MRIS_VOLUME_FILE {
        // (its error)
        return readwrite::read(g, sg, io, dir, fname, true);
    }
    let mut name = strcpy_checked(g, io, fname, "MRISread")?;
    if !NAMED.contains(&ty) {
        apply_fsgii_read(g, io, dir, &mut name, fname, &mut ty)?;
    }
    let Some(mut mris) = readwrite::read_over_alloc(g, sg, io, dir, &name, 1.0)? else {
        return Ok(None);
    };
    mris.orig_xyzspace = mris.useRealRAS;
    if mris.useRealRAS != 0 {
        if mris.vg.valid == 0 {
            let _ = writeln!(
                io.out,
                "ERROR: Surface {name} doesn't have valid volume geometry!"
            );
            alloc::free(g, io.err, &mut Some(mris));
            return Ok(None);
        }
        coords::scanner2tkr(g, io, &mut mris)?;
    }
    if !small_rings(&mris) {
        nbhd::set_neighborhood_size_and_dist(g, sg, io, &mut mris, 3)?;
        nbhd::reset_neighborhood_size(g, io, &mut mris, 1)?;
    }
    Ok(Some(mris))
}
