// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The random search (`mris_fix_topology -random <n>`, or `USE_RANDOM_TOPOLOGY_CORRECTION` in the
//! environment): `mrisComputeRandomRetessellation` (`utils/mrisurf_defect.cpp` 13560-14013), the
//! table's order and then `n` random reorderings of it, each scored, the best kept; and the single
//! patch in the table's order both searches fall back on (`tessellatePatch`, 11853-11950).

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::Histogram;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::random::random_number;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;

use crate::dvs::record_vertex_state;
use crate::fitness::{FINAL_VERTEX, defect_match, end_defect_context};
use crate::optimal::{GaStatics, Setup, defect_volumes, patch_mode, weights_from_environment};
use crate::patch::{DefectPatch, RandomPatch, build_edge_table};
use crate::retess::{
    USED_IN_BOTH_TESSELLATION, detect_defect_faces, orient_defect_faces, retessellate_defect,
};
use crate::save::{Saver, save_defect_volumes, save_eliminated, saving};
use crate::search::{VERBOSE_MODE_LOW, fitness_of, print_defect_statistics, save_as};
use crate::tessellate::{Inputs, USED_IN_NEW_TESSELLATION};
use crate::types::{DISCARD_VERTEX, Defect, Edge, TopologyParms};
use crate::unlikelihood::DefectContext;

/// `mrisComputeRandomRetessellation(...)`: at the first search the environment's weights
/// (`FS_QCURV`, `FS_CURV`, `FS_MRI`, `FS_UNMRI`; `setting <name> = <value>` on standard output);
/// above 200,000 edges the patch is tessellated once in the table's order ([`tessellate_patch`]). The edge table without crossing lists, the defect volumes, the corrected surface's
/// state around the defect recorded; then for `niters` from 0 to `parms.niters`: `iteration <n>`
/// (standard error) every 100th; after the first, the order shuffled (11 passes, each place
/// swapped with `nint(randomNumber(0, nedges - 1))`); the patch scored; the first and every better
/// one kept (`new optimal fitness found at <n>: <fitness %2.4f>` on standard output; with the low
/// verbose mode its statistics). Then `0 (out of <n>) vertices were eliminated from retessellated
/// patch` and `best patch # is <i> - total number of generated patches <n>` (standard error), the
/// best order and vertex states taken back, scored again (`Warning - incorrect dp selected!!!!`
/// when the fitness differs), and the defect retessellated with it for good: faces found and
/// oriented, smoothed and matched; vertices of no final edge discarded; marks cleared. With a
/// negative `niters` no order is ever kept and FreeSurfer goes on with memory it never wrote
/// (FS-1572: a clear error). `-save`'s files are [`crate::save`]'s.
#[allow(clippy::too_many_arguments)]
pub fn random_retessellation(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    sv: &mut Saver,
    parms: &mut TopologyParms,
    mris_corrected: &mut Mris,
    inp: &Inputs,
    defect: &mut Defect,
    vertex_trans: &[i32],
    et: &[Edge],
    h_white: &Histogram,
    h_gray: &Histogram,
    n_threads: usize,
) -> Result<(), Fatal> {
    if st.first_time {
        weights_from_environment(g, io, parms, true);
        st.first_time = false;
    }
    st.dno += 1;
    let nedges = et.len();
    if nedges > 200_000 {
        return tessellate_patch(
            g,
            sg,
            io,
            st,
            parms,
            mris_corrected,
            inp.mri,
            defect,
            vertex_trans,
            et,
        );
    }
    if parms.niters < 0 {
        g.notices.add(
            &larmorx_core::defects::FS_1572,
            format!(
                "mris_fix_topology: the random search with {} iterations keeps no order: FreeSurfer would retessellate with an order it never wrote",
                parms.niters
            ),
        );
        let _ = writeln!(
            io.err,
            "mris_fix_topology: the random search needs at least 0 iterations (-random <n>; USE_RANDOM_TOPOLOGY_CORRECTION alone gives {}): FreeSurfer would use an order it never wrote",
            parms.niters
        );
        return Err(Fatal::Exit(1));
    }
    let etable = build_edge_table(io, mris_corrected, et, 0);
    let vols = defect_volumes(
        g,
        sg,
        io,
        parms,
        mris_corrected,
        &etable,
        inp.mri,
        defect,
        h_white,
        h_gray,
    )?;
    save_defect_volumes(g, io, sv.dir, vols.as_ref(), defect, parms)?;
    let save = saving(parms, defect);
    let dno = defect.defect_number;
    let mut nbests = 0i32;
    let dvs = record_vertex_state(&mut st.clock, mris_corrected, defect, vertex_trans);
    let nv = defect.nvertices();
    let mut setup = Setup {
        etable,
        vols,
        dvs,
        rp: RandomPatch {
            best_ordering: vec![0; nedges],
            best_fitness: 0.0,
            status: defect.status.clone(),
            nused: vec![0; nv],
            vertex_fitness: vec![0.0; nv],
        },
    };
    let mut dp = DefectPatch::identity(nedges, patch_mode(parms));
    let mut ctx = DefectContext::default();
    let low = parms.verbose == VERBOSE_MODE_LOW;
    let mut best_fitness = 0.0f64;
    let mut nbestpatch = 0;
    // `nremovedvertices` stays 0: the random search eliminates no vertex
    let nfinalvertices = 0;
    let hi = f64::from(nedges as i32) - 1.0;
    let mut niters = 0i32;
    while niters <= parms.niters {
        if niters % 100 == 0 {
            let _ = writeln!(io.err, "iteration {niters}");
        }
        if niters != 0 {
            for _ in 0..11 {
                for j in 0..nedges {
                    let x = random_number(g, io.env, io.out, io.err, 0.0, hi)?;
                    let k = nint(g, x) as usize;
                    dp.ordering.swap(j, k);
                }
            }
        }
        let fitness = fitness_of(
            g,
            sg,
            io,
            st,
            &mut ctx,
            mris_corrected,
            inp,
            defect,
            vertex_trans,
            &mut dp,
            &mut setup,
            parms,
            n_threads,
        )?;
        if niters == 0 || fitness > best_fitness {
            best_fitness = fitness;
            let _ = writeln!(
                io.out,
                "new optimal fitness found at {niters}: {}",
                fmt_f(fitness, 2, 4)
            );
            nbestpatch = niters;
            setup.rp.best_fitness = best_fitness as f32;
            setup.rp.best_ordering.copy_from_slice(&dp.ordering);
            setup.rp.status.copy_from_slice(&defect.status);
            if low {
                print_defect_statistics(io, &dp, defect);
            }
            if save {
                // `ngenerations` stays 0 in the random search
                for rest in [
                    format!("rh.defect_{dno}_best_0_{niters}"),
                    format!("rh.defect_{dno}_best_{nbests}"),
                ] {
                    save_as(
                        g,
                        sg,
                        io,
                        st,
                        sv,
                        mris_corrected,
                        inp,
                        defect,
                        vertex_trans,
                        &mut dp,
                        &mut setup,
                        parms,
                        &rest,
                    )?;
                }
                nbests += 1;
            }
        }
        niters += 1;
    }
    if save {
        save_eliminated(
            g,
            io,
            sv,
            mris_corrected,
            defect,
            vertex_trans,
            &setup.rp,
            parms,
        )?;
    }
    let _ = writeln!(
        io.err,
        "{nfinalvertices} (out of {nv}) vertices were eliminated from retessellated patch"
    );
    let _ = writeln!(
        io.err,
        "best patch # is {nbestpatch} - total number of generated patches {}",
        niters - 1
    );
    st.nkilled += i64::from(nfinalvertices);
    dp.ordering.copy_from_slice(&setup.rp.best_ordering);
    defect.status.copy_from_slice(&setup.rp.status);
    for i in 0..nv {
        let vni = vertex_trans[defect.vertices[i] as usize];
        if vni < 0 {
            continue;
        }
        mris_corrected.vertex_mut(vni as usize).ripflag =
            i8::from(defect.status[i] == DISCARD_VERTEX);
    }
    let fitness = fitness_of(
        g,
        sg,
        io,
        st,
        &mut ctx,
        mris_corrected,
        inp,
        defect,
        vertex_trans,
        &mut dp,
        &mut setup,
        parms,
        n_threads,
    )?;
    if fitness != best_fitness {
        let _ = writeln!(
            io.err,
            "Warning - incorrect dp selected!!!!({} >= {} ) ",
            fmt_f(fitness, 0, 6),
            fmt_f(best_fitness, 0, 6)
        );
    }
    if low {
        print_defect_statistics(io, &dp, defect);
    }
    retessellate_defect(
        g,
        sg,
        io,
        &mut st.ist,
        mris_corrected,
        defect,
        vertex_trans,
        &mut dp,
        &mut setup.etable,
        &setup.dvs,
    )?;
    detect_defect_faces(g, sg, io, mris_corrected, defect, &mut dp)?;
    orient_defect_faces(mris_corrected, &dp);
    defect_match(
        g,
        sg,
        io,
        inp.mri,
        mris_corrected,
        &dp.tp,
        defect,
        parms.smooth,
        parms.r#match,
    )?;
    dp.tp.vertices.clear();
    dp.tp.faces.clear();
    dp.tp.edges.clear();
    for e in &setup.etable.edges {
        if e.used == USED_IN_NEW_TESSELLATION || e.used == USED_IN_BOTH_TESSELLATION {
            mris_corrected.vertex_mut(e.vno1 as usize).marked = FINAL_VERTEX;
            mris_corrected.vertex_mut(e.vno2 as usize).marked = FINAL_VERTEX;
        }
    }
    for i in 0..nv {
        let vno = vertex_trans[defect.vertices[i] as usize] as usize;
        if mris_corrected.vertex(vno).marked != FINAL_VERTEX {
            defect.status[i] = DISCARD_VERTEX;
            mris_corrected.vertex_mut(vno).ripflag = 1;
        }
        mris_corrected.vertex_mut(vno).marked = 0;
    }
    for &b in &defect.border {
        mris_corrected
            .vertex_mut(vertex_trans[b as usize] as usize)
            .marked = 0;
    }
    end_defect_context(mris_corrected, &mut ctx);
    Ok(())
}

/// `tessellatePatch(mri, mris, mris_corrected, defect, vertex_trans, et, nedges, NULL, NULL,
/// parms)`: with the verbose diagnostic `tessellating patch....` (standard error); the corrected
/// surface's state around the defect recorded (and dropped); the defect retessellated once with the
/// edges in the table's order (no crossing lists), its faces found and oriented, smoothed and
/// matched; vertices of no final edge discarded (a defect vertex with no place on the corrected
/// surface skipped); marks cleared; `done` with the verbose diagnostic.
#[allow(clippy::too_many_arguments)]
pub fn tessellate_patch(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    parms: &TopologyParms,
    mris_corrected: &mut Mris,
    mri: &larmorx_freesurfer_mri::mri::Mri,
    defect: &mut Defect,
    vertex_trans: &[i32],
    et: &[Edge],
) -> Result<(), Fatal> {
    let verbose = larmorx_freesurfer_core::diag::verbose_on(g);
    if verbose {
        let _ = writeln!(io.err, "tessellating patch....");
    }
    let dvs = record_vertex_state(&mut st.clock, mris_corrected, defect, vertex_trans);
    let mut etable = build_edge_table(io, mris_corrected, et, 0);
    let mut dp = DefectPatch::identity(et.len(), patch_mode(parms));
    retessellate_defect(
        g,
        sg,
        io,
        &mut st.ist,
        mris_corrected,
        defect,
        vertex_trans,
        &mut dp,
        &mut etable,
        &dvs,
    )?;
    detect_defect_faces(g, sg, io, mris_corrected, defect, &mut dp)?;
    orient_defect_faces(mris_corrected, &dp);
    defect_match(
        g,
        sg,
        io,
        mri,
        mris_corrected,
        &dp.tp,
        defect,
        parms.smooth,
        parms.r#match,
    )?;
    dp.tp.vertices.clear();
    dp.tp.faces.clear();
    dp.tp.edges.clear();
    for e in &etable.edges {
        if e.used == USED_IN_NEW_TESSELLATION || e.used == USED_IN_BOTH_TESSELLATION {
            mris_corrected.vertex_mut(e.vno1 as usize).marked = FINAL_VERTEX;
            mris_corrected.vertex_mut(e.vno2 as usize).marked = FINAL_VERTEX;
        }
    }
    for i in 0..defect.nvertices() {
        let vni = vertex_trans[defect.vertices[i] as usize];
        if vni < 0 {
            continue;
        }
        let vno = vni as usize;
        if mris_corrected.vertex(vno).marked != FINAL_VERTEX {
            defect.status[i] = DISCARD_VERTEX;
            mris_corrected.vertex_mut(vno).ripflag = 1;
        }
        mris_corrected.vertex_mut(vno).marked = 0;
    }
    for &b in &defect.border {
        mris_corrected
            .vertex_mut(vertex_trans[b as usize] as usize)
            .marked = 0;
    }
    if verbose {
        let _ = writeln!(io.err, "done");
    }
    Ok(())
}
