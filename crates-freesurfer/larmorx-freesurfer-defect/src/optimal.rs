// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The genetic search (`mrisComputeOptimalRetessellation` and its worker,
//! `utils/mrisurf_defect.cpp` 12087-13559), in parts: its head (the weights from the environment,
//! the debugging switches, the limits of large defects, the edge table, the defect volumes, the
//! saved vertex state, the record of the best patch) and the first patches' orders. The patches'
//! fitness is in [`crate::fitness`], the generations and the patch kept in [`crate::search`].

use larmorx_core::defects::FS_1561;
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::Histogram;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;

use crate::dvs::{Dvs, HashClock, record_vertex_state};
use crate::patch::{
    DefectPatch, EdgeTable, MAX_EDGES, RandomPatch, USE_ALL_VERTICES, USE_SOME_VERTICES,
    build_edge_table,
};
use crate::segmentation::{Segmentation, generate_ordering, segment_intersecting_edges};
use crate::tessellate::Es;
use crate::types::{Defect, Edge, TopologyParms};
use crate::volume::{DefectVolume, defect_volume_likelihood, mri_defect_volume};

/// The search's state across defects (FreeSurfer's function statics): the weights read from the
/// environment once, the count of searched defects (`dno`), the movie frame number, the vertex
/// state record's hash clock and the crossing tests' state.
#[derive(Clone, Debug)]
pub struct GaStatics {
    pub first_time: bool,
    pub dno: i32,
    pub nmovies: i32,
    pub clock: HashClock,
    /// The crossing tests' run-long state.
    pub ist: crate::retess::IntersectStatics,
    /// The fitness's run-long state (its weights, the volume term's environment switch).
    pub ll: crate::fitness::LikelihoodStatics,
    /// The vertex elimination's count (`static int count = 1`): the rip flag the eliminated
    /// vertices get, one more after each elimination of a search that stopped improving.
    pub count: i32,
    /// `deleteWorstVertices`'s `static float threshold` (4), halved at every call.
    pub threshold: f32,
    /// The run's counts of improving crossovers and mutations and of the eliminated vertices of the
    /// patches kept (`ncross`, `nmut`, `nkilled`).
    pub ncross: i64,
    pub nmut: i64,
    pub nkilled: i64,
}

impl Default for GaStatics {
    fn default() -> Self {
        GaStatics {
            first_time: true,
            dno: 0,
            nmovies: 1,
            clock: HashClock::default(),
            ist: crate::retess::IntersectStatics::default(),
            ll: crate::fitness::LikelihoodStatics::default(),
            count: 1,
            threshold: 4.0,
            ncross: 0,
            nmut: 0,
            nkilled: 0,
        }
    }
}

/// The search's limits for one defect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub max_patches: i32,
    pub max_unchanged: i32,
    pub max_edges: i32,
    /// `FS_DEBUG_PATCH_N`: stop after this many best patches (-1: never).
    pub debug_patch_n: i32,
}

/// The weights' environment variables (`FS_QCURV`, `FS_CURV`, `FS_MRI`, `FS_UNMRI`), read at the
/// first search: each sets its weight and prints `setting <name> = <value>` (`%2.3f`, standard
/// error; the random search's on standard output: `on_stdout`). FreeSurfer prints the weight in
/// force before the setting (FS-1561: 1.000 at the first search); larmorx prints the value set by
/// default (`reproduce`: 1.000), noted when they differ.
pub(crate) fn weights_from_environment(
    g: &mut Globals,
    io: &mut Io,
    parms: &mut TopologyParms,
    on_stdout: bool,
) {
    use larmorx_freesurfer_core::cstd::fmt_f;
    let names: [(&str, &str); 4] = [
        ("FS_QCURV", "qcurv"),
        ("FS_CURV", "curv"),
        ("FS_MRI", "mri"),
        ("FS_UNMRI", "unmri"),
    ];
    for (var, name) in names {
        let Some(cp) = io.env.get(var) else {
            continue;
        };
        let v = atof(cp.as_encoded_bytes());
        match name {
            "qcurv" => parms.l_qcurv = v,
            "curv" => parms.l_curv = v,
            "mri" => parms.l_mri = v,
            _ => parms.l_unmri = v,
        }
        // the global weights are 1.0 until the first patch's likelihood sets them
        let before = 1.0f64;
        if v != before {
            g.notices.add(
                &FS_1561,
                format!("mris_fix_topology: {var}={v} printed as the weight before it ({before})"),
            );
        }
        let shown = if g.notices.reproduce() { before } else { v };
        let line = format!("setting {name} = {}", fmt_f(shown, 2, 3));
        let _ = if on_stdout {
            writeln!(io.out, "{line}")
        } else {
            writeln!(io.err, "{line}")
        };
    }
}

/// The worker's head (lines 12180-12257): the environment's weights at the first search; the
/// limits from `parms` (`max_edges` `MAX_EDGES`); `FS_DEBUG_PATCH` other than this search's number
/// makes `max_patches` 0, else `FS_DEBUG_PATCH_N` is printed (`terminating after <n>th best
/// tessellation`, standard error); the search counted; `None` when `max_patches` is 0 (the patch
/// is then tessellated once in the table's order). Large defects (on standard output): above
/// 200,000 edges `An extra large defect has been detected...` with its advice, at most 3 patches,
/// 25 edges and 1 unchanged generation; above 100,000 `A large defect ...`, at most 10, 100 and 1;
/// above 50,000 half the patches (at least 1), a fifth of the edges and of the unchanged
/// generations.
pub fn ga_head(
    g: &mut Globals,
    io: &mut Io,
    st: &mut GaStatics,
    parms: &mut TopologyParms,
    nedges: i32,
) -> Option<Limits> {
    if st.first_time {
        weights_from_environment(g, io, parms, false);
        st.first_time = false;
    }
    let mut l = Limits {
        max_patches: parms.max_patches,
        max_unchanged: parms.max_unchanged,
        max_edges: MAX_EDGES,
        debug_patch_n: -1,
    };
    if let Some(dp) = io.env.get("FS_DEBUG_PATCH") {
        let debug_patch = atoi(dp.as_encoded_bytes());
        if debug_patch != st.dno {
            l.max_patches = 0;
        } else if let Some(n) = io.env.get("FS_DEBUG_PATCH_N") {
            l.debug_patch_n = atoi(n.as_encoded_bytes());
            let _ = writeln!(
                io.err,
                "terminating after {}th best tessellation",
                l.debug_patch_n
            );
        }
    }
    st.dno += 1;
    if l.max_patches == 0 {
        return None;
    }
    let advice = |io: &mut Io, what: &str| {
        let _ = write!(
            io.out,
            "{what}\nThis often happens because cerebellum or dura has not been removed from wm.mgz.\nThis may cause recon-all to run very slowly or crash.\nif so, see https://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/TopologicalDefect_freeview\n"
        );
    };
    if nedges > 200_000 {
        advice(io, "An extra large defect has been detected...");
        l.max_unchanged = l.max_unchanged.min(1);
        l.max_patches = l.max_patches.clamp(1, 3);
        l.max_edges = l.max_edges.min(25);
    } else if nedges > 100_000 {
        advice(io, "A large defect has been detected...");
        l.max_unchanged = l.max_unchanged.min(1);
        l.max_patches = l.max_patches.clamp(1, 10);
        l.max_edges = l.max_edges.min(100);
    } else if nedges > 50_000 {
        l.max_patches = (l.max_patches / 2).max(1);
        l.max_edges /= 5;
        l.max_unchanged /= 5;
    }
    Some(l)
}

/// The defect volumes a patch's fitness reads: the volume of the candidate edges (then the
/// intensities), the white and gray log-likelihoods and the signed distances.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PatchVolumes {
    pub defect: DefectVolume<u8>,
    pub white: DefectVolume<f32>,
    pub gray: DefectVolume<f32>,
    pub sign: DefectVolume<f32>,
}

/// The defect volumes (lines 12321-12342): none when `l_unmri` is 0 (`FZERO`); else
/// [`mri_defect_volume`] over the edge table, three `float` volumes of its extent, and
/// [`defect_volume_likelihood`] with the defect's white and gray means (type 0).
#[allow(clippy::too_many_arguments)]
pub fn defect_volumes(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    parms: &TopologyParms,
    mris_corrected: &Mris,
    etable: &EdgeTable,
    mri: &Mri,
    defect: &Defect,
    h_white: &Histogram,
    h_gray: &Histogram,
) -> Result<Option<PatchVolumes>, Fatal> {
    if parms.l_unmri.abs() < f64::from(f32::EPSILON) {
        return Ok(None);
    }
    let mut d = mri_defect_volume(g, io, mris_corrected, &etable.edges, parms)?;
    let mut white = DefectVolume::like(&d);
    let mut gray = DefectVolume::like(&d);
    let sign = DefectVolume::like(&d);
    defect_volume_likelihood(
        g,
        sg,
        io,
        mri,
        &mut d,
        &mut white,
        &mut gray,
        h_white,
        h_gray,
        defect.white_mean,
        defect.gray_mean,
        0,
        0,
    )?;
    Ok(Some(PatchVolumes {
        defect: d,
        white,
        gray,
        sign,
    }))
}

/// The search's setup for one defect (lines 12258-12384, without `-save`'s files): the edge
/// table, the defect volumes, the corrected surface's state around the defect recorded, the
/// record of the best patch (its order room, the defect's vertex states, the use counts and
/// fitnesses 0).
pub struct Setup {
    pub etable: EdgeTable,
    pub vols: Option<PatchVolumes>,
    pub dvs: Dvs,
    pub rp: RandomPatch,
}

/// [`Setup`] for `defect` with the worker's edges `et`.
#[allow(clippy::too_many_arguments)]
pub fn ga_setup(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    parms: &TopologyParms,
    mris_corrected: &Mris,
    mri: &Mri,
    defect: &Defect,
    vertex_trans: &[i32],
    et: &[Edge],
    h_white: &Histogram,
    h_gray: &Histogram,
) -> Result<Setup, Fatal> {
    let etable = build_edge_table(io, mris_corrected, et, parms.edge_table);
    let vols = defect_volumes(
        g,
        sg,
        io,
        parms,
        mris_corrected,
        &etable,
        mri,
        defect,
        h_white,
        h_gray,
    )?;
    let dvs = record_vertex_state(&mut st.clock, mris_corrected, defect, vertex_trans);
    let nv = defect.nvertices();
    let rp = RandomPatch {
        best_ordering: vec![0; et.len()],
        best_fitness: 0.0,
        status: defect.status.clone(),
        nused: vec![0; nv],
        vertex_fitness: vec![0.0; nv],
    };
    Ok(Setup {
        etable,
        vols,
        dvs,
        rp,
    })
}

/// The mode of the search's patches (`USE_SOME_VERTICES` with `-retessellation_mode`, else
/// `USE_ALL_VERTICES`).
pub fn patch_mode(parms: &TopologyParms) -> i32 {
    if parms.retessellation_mode != 0 {
        USE_SOME_VERTICES
    } else {
        USE_ALL_VERTICES
    }
}

/// The orders of the first `max_patches` patches with `initial_selection` (lines 12387-12450):
/// the crossing edges of the original tessellation clustered ([`segment_intersecting_edges`]; the
/// list `es` reordered), then for each patch the table's order made by [`generate_ordering`]. The
/// search computes each patch's fitness right after its order (the next part); this is the order
/// alone, for the probe.
#[allow(clippy::too_many_arguments)]
pub fn initial_orderings(
    g: &mut Globals,
    io: &mut Io,
    parms: &TopologyParms,
    mris_corrected: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    etable: &EdgeTable,
    es: &mut [Es],
    max_patches: i32,
) -> Result<(Option<Segmentation>, Vec<DefectPatch>), Fatal> {
    let segmentation = segment_intersecting_edges(g, io, mris_corrected, defect, vertex_trans, es);
    let mut dps = Vec::new();
    for i in 0..max_patches {
        let mut dp = DefectPatch::identity(etable.edges.len(), patch_mode(parms));
        generate_ordering(g, io, &mut dp, etable, segmentation.as_ref(), es, i)?;
        dps.push(dp);
    }
    Ok((segmentation, dps))
}
