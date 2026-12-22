// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The vertices `mris_curvature_stats` leaves out (`LABEL_RipSurface`,
//! `MRIS_surfaceRipFlags_filterVertex`, `MRIS_surfaceRipFlags_filter`, `surface_applyFilter`;
//! `mris_curvature_stats.cpp` 463-516, 1828-1953).

use larmorx_core::defects::FS_1625;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_io::label::Label;
use larmorx_freesurfer_surf::basemisc::{cprintd, cprintf, cprints};
use larmorx_freesurfer_surf::labelsurf::label_to_flat;
use larmorx_freesurfer_surf::mris::Mris;

use super::main::NAME;
use super::options::Options;
use crate::program::Run;

/// The number of vertices.
pub fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// What the filters have left out so far, and what FreeSurfer's own order would have.
#[derive(Default)]
pub struct Filters {
    /// The rips before any filter (the label's).
    base: Vec<bool>,
    /// FreeSurfer's rips: the first filtering of each curvature file on top of the last one's, or
    /// one filtering before the first of `-G`'s maps.
    original: Vec<bool>,
    /// A filtering has been applied to the surface (`b_surfaceFiltered`).
    applied: bool,
    /// `G_regionalTotalVertexCount`, `Gf_regionalTotalSurfaceArea`.
    pub count: i32,
    pub area: f32,
}

/// `LABEL_RipSurface(mris, label)`: the label moved to the surface (`LabelToFlat`: its points
/// without a vertex take the closest one), then every vertex excluded but the label's.
pub fn rip_all_but_label(
    g: &mut Globals,
    r: &mut Run,
    mris: &mut Mris,
    label: &mut Label,
) -> Result<(), Fatal> {
    label_to_flat(g, r.err, label, mris)?;
    for vno in 0..nverts(mris) {
        mris.vertex_mut(vno).ripflag = 1;
    }
    let n = usize::try_from(label.n_points).unwrap_or(0);
    for lv in &label.lv[..n.min(label.lv.len())] {
        if (0..mris.nvertices).contains(&lv.vno) {
            mris.vertex_mut(lv.vno as usize).ripflag = 0;
        }
    }
    Ok(())
}

/// `MRIS_surfaceRipFlags_filterVertex`'s test: the magnitude of the curvature below `low` and at
/// least `high`, that of the Gaussian curvature likewise (a NaN passes none).
fn passes(o: &Options, curv: f32, k: f32) -> bool {
    o.low.is_none_or(|f| curv.abs() < f.abs())
        && o.high.is_none_or(|f| curv.abs() >= f.abs())
        && o.low_k.is_none_or(|f| k.abs() < f.abs())
        && o.high_k.is_none_or(|f| k.abs() >= f.abs())
}

impl Filters {
    /// The state after the label.
    pub fn new(mris: &Mris) -> Filters {
        let base: Vec<bool> = (0..nverts(mris))
            .map(|v| mris.vertex(v).ripflag != 0)
            .collect();
        Filters {
            original: base.clone(),
            base,
            applied: false,
            count: 0,
            area: 0.0,
        }
    }

    /// The default's first step for a map: only the label's rips.
    pub fn reset(&self, mris: &mut Mris) {
        for (vno, &b) in self.base.iter().enumerate() {
            mris.vertex_mut(vno).ripflag = i8::from(b);
        }
    }

    /// `surface_applyFilter(mris)`: the vertices that fail the filters excluded, with its three
    /// columns on standard error. FreeSurfer counts the vertices not excluded before (FS-1625:
    /// those it has just excluded too, in `reproduce`); the default those left.
    fn apply(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        mris: &mut Mris,
        o: &Options,
    ) -> Result<(), Fatal> {
        cprints(
            g,
            r.err,
            b"Scanning surface for labels and/or filters...",
            b"",
        )?;
        let (mut seen, mut left) = ((0i32, 0.0f32), (0i32, 0.0f32));
        for vno in 0..nverts(mris) {
            let v = mris.vertex_mut(vno);
            if v.ripflag != 0 {
                continue;
            }
            seen = (seen.0 + 1, sse::add(seen.1, v.area));
            if passes(o, v.curv, v.K) {
                left = (left.0 + 1, sse::add(left.1, v.area));
            } else {
                v.ripflag = 1;
            }
        }
        if left.0 != seen.0 {
            note(
                g,
                format!(
                    "{} vertices pass the filters; FreeSurfer reports {} (with those it has just left out)",
                    left.0, seen.0
                ),
            );
        }
        (self.count, self.area) = if g.notices.reproduce() { seen } else { left };
        self.applied = true;
        cprints(g, r.err, b"", b"ok")?;
        cprintd(r.err, b"Filtered vertices", self.count);
        cprintf(r.err, b"Filtered Area (mm^2)", self.area);
        Ok(())
    }

    /// The filters (or the label) before a curvature file's statistics. FreeSurfer adds each
    /// file's excluded vertices to the last one's, and has no Gaussian curvature yet; the default
    /// starts again from the label, and the program has computed `K` before.
    pub fn for_file(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        mris: &mut Mris,
        o: &Options,
    ) -> Result<(), Fatal> {
        if g.notices.reproduce() {
            return self.apply(g, r, mris, o);
        }
        self.reset(mris);
        for (vno, rip) in self.original.iter_mut().enumerate() {
            *rip = *rip || !passes(o, mris.vertex(vno).curv, 0.0);
        }
        self.apply(g, r, mris, o)?;
        self.compare(g, mris, "a curvature file");
        Ok(())
    }

    /// The filters (or the label) before `-G`'s first map: FreeSurfer's one filtering, on what the
    /// curvature holds then, unless a curvature file's has been applied.
    pub fn before_maps(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        mris: &mut Mris,
        o: &Options,
    ) -> Result<(), Fatal> {
        if self.applied {
            return Ok(());
        }
        if g.notices.reproduce() || !o.filter() {
            return self.apply(g, r, mris, o);
        }
        for (vno, rip) in self.original.iter_mut().enumerate() {
            let v = mris.vertex(vno);
            *rip = *rip || !passes(o, v.curv, v.K);
        }
        Ok(())
    }

    /// The default's filtering of one of `-G`'s maps, whose values the curvatures hold.
    pub fn for_map(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        mris: &mut Mris,
        o: &Options,
        name: &str,
    ) -> Result<(), Fatal> {
        if g.notices.reproduce() || !o.filter() {
            return Ok(());
        }
        self.apply(g, r, mris, o)?;
        self.compare(g, mris, name);
        Ok(())
    }

    /// FS-1625, noted when FreeSurfer would have left out other vertices.
    fn compare(&self, g: &mut Globals, mris: &Mris, what: &str) {
        let differ = self
            .original
            .iter()
            .enumerate()
            .filter(|&(vno, &rip)| rip != (mris.vertex(vno).ripflag != 0))
            .count();
        if differ > 0 {
            note(
                g,
                format!(
                    "the filters of {what} leave out other vertices than FreeSurfer's ({differ} differ)"
                ),
            );
        }
    }
}

fn note(g: &mut Globals, detail: String) {
    g.notices.add(&FS_1625, format!("{NAME}: {detail}"));
}
