// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The genetic search of a defect's retessellation, whole (`mrisComputeOptimalRetessellation_wkr`,
//! `utils/mrisurf_defect.cpp` 12387-13500: the first patches, the generations, the vertex
//! elimination of `deleteWorstVertices` 5206-5284, the patch kept), the count of a patch's
//! crossing faces (`mrisCountIntersectingFaces`, 11958-12058) and the dispatch of
//! `mrisTessellateDefect` (11543-11618).

use larmorx_core::defects::{FS_1565, FS_1566, FS_1569, FS_1570};
use larmorx_core::math;
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::Histogram;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::random::random_number;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::tritri::tri_tri_intersect;

use crate::fitness::{FINAL_VERTEX, defect_match, defect_patch_fitness, end_defect_context};
use crate::optimal::{GaStatics, ga_head, ga_setup, patch_mode};
use crate::patch::{
    DefectPatch, ELITISM_PCT, MAX_PATCHES, MUTATION_PCT, MUTATION_PCT_INIT, REPLACEMENT_PCT,
    RandomPatch, SELECTION_PCT, copy_defect_patch, crossover_defect_patches, defect_patch_rank,
    draw_index, mutate_defect_patch,
};
use crate::retess::{
    USED_IN_BOTH_TESSELLATION, detect_defect_faces, orient_defect_faces, retessellate_defect,
};
use crate::save::{
    Saver, save_defect_volumes, save_eliminated, save_patch, save_segmentation, saving,
};
use crate::segmentation::{generate_ordering, segment_intersecting_edges};
use crate::tessellate::{Es, Inputs, USED_IN_NEW_TESSELLATION, tessellate_defect_head};
use crate::types::{
    DISCARD_VERTEX, Defect, Edge, GENETIC_SEARCH, GREEDY_SEARCH, RANDOM_SEARCH, TopologyParms,
};
use crate::unlikelihood::DefectContext;

/// `VERBOSE_MODE_DEFAULT`.
pub const VERBOSE_MODE_DEFAULT: i32 = 1;
/// `VERBOSE_MODE_LOW`.
pub const VERBOSE_MODE_LOW: i32 = 2;
/// `VERBOSE_MODE_HIGH`.
pub const VERBOSE_MODE_HIGH: i32 = 4;
/// `NEXT`: the generations a search that stopped improving may go on eliminating vertices.
const NEXT: i32 = 5;

/// `FZERO` of a `double`.
fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// The C library's `exp` of a `double` (glibc's with `reproduce`).
fn exp_d(g: &Globals, x: f64) -> f64 {
    if g.notices.reproduce() {
        math::exp_glibc(x)
    } else {
        math::exp(x)
    }
}

/// `printf("%2.4e", x)`.
fn e4(x: f64) -> String {
    format_double("%2.4e", x).unwrap_or_default()
}

/// `printDefectStatistics(dp)` (lines 6743-6765): the patch's Euler number and counts, then its
/// terms and their change from the first patch's (`%2.4f`), on standard error.
pub(crate) fn print_defect_statistics(io: &mut Io, dp: &DefectPatch, defect: &Defect) {
    let tp = &dp.tp;
    let _ = writeln!(
        io.err,
        "X={} (v={},e={},f={}): {} vertices were discarded",
        tp.ninside + tp.nfaces - tp.nedges,
        tp.ninside,
        tp.nedges,
        tp.nfaces,
        tp.ndiscarded
    );
    let f = |x: f32| fmt_f(f64::from(x), 2, 4);
    let _ = writeln!(
        io.err,
        "fll={} ({}), vll={} ({}),cll={} ({}),qcll={} ({}) umll={} ({})",
        f(tp.face_ll),
        f(tp.face_ll - defect.initial_face_ll),
        f(tp.vertex_ll),
        f(tp.vertex_ll - defect.initial_vertex_ll),
        f(tp.curv_ll),
        f(tp.curv_ll - defect.initial_curv_ll),
        f(tp.qcurv_ll),
        f(tp.qcurv_ll - defect.initial_qcurv_ll),
        f(tp.unmri_ll),
        f(tp.unmri_ll - defect.initial_unmri_ll)
    );
}

/// `mrisCountIntersectingFaces(mris, flist, nfaces)`: how many of the listed faces cross a later
/// listed face sharing no vertex with it (`tri_tri_intersect` on the original positions in
/// `double`); a face whose shortest side is about 0 (`FZERO` of its length) is skipped on either
/// side.
pub fn count_intersecting_faces(mris: &Mris, flist: &[i32]) -> i32 {
    let pos = |vno: i32| {
        let v = mris.vertex(vno as usize);
        [f64::from(v.origx), f64::from(v.origy), f64::from(v.origz)]
    };
    let sqr = |x: f64| x * x;
    let shortest = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        let d0 = sqr(b[0] - a[0]) + sqr(b[1] - a[1]) + sqr(b[2] - a[2]);
        let d1 = sqr(b[0] - c[0]) + sqr(b[1] - c[1]) + sqr(b[2] - c[2]);
        let d2 = sqr(a[0] - c[0]) + sqr(a[1] - c[1]) + sqr(a[2] - c[2]);
        let m = if d1 < d2 { d1 } else { d2 };
        (if d0 < m { d0 } else { m }).sqrt()
    };
    let mut count = 0;
    for (n, &f1) in flist.iter().enumerate() {
        let vn = mris.face(f1 as usize).v;
        let (v0, v1, v2) = (pos(vn[0]), pos(vn[1]), pos(vn[2]));
        if fzero(shortest(v0, v1, v2)) {
            continue;
        }
        for &f2 in &flist[n + 1..] {
            let un = mris.face(f2 as usize).v;
            if vn.iter().any(|a| un.contains(a)) {
                continue;
            }
            let (u0, u1, u2) = (pos(un[0]), pos(un[1]), pos(un[2]));
            if fzero(shortest(u0, u1, u2)) {
                continue;
            }
            if tri_tri_intersect(v0, v1, v2, u0, u1, u2) != 0 {
                count += 1;
                break;
            }
        }
    }
    count
}

/// `deleteWorstVertices(mris, rp, defect, vertex_trans, fraction, count)`: every kept defect
/// vertex no patch has used yet discarded (its rip flag `count`, as a `char`); with fewer than 10
/// kept vertices 0 is returned (FS-1567: the unused ones are discarded all the same); else the
/// run-long threshold halved (a `float` fraction above 0.1 in `double`: 0.2 and 0.1 alike), and up
/// to a `fraction` of the kept vertices (at least 1), worst vertex fitness first, discarded, the
/// search stopping early once more than half are discarded and the worst vertex's place in the
/// defect (not its fitness: FS-1568) is below the threshold. The count of discarded vertices.
#[allow(clippy::too_many_arguments)]
fn delete_worst_vertices(
    io: &mut Io,
    st: &mut GaStatics,
    mris: &mut Mris,
    rp: &RandomPatch,
    defect: &mut Defect,
    vertex_trans: &[i32],
    fraction: f32,
    mut count: i32,
) -> i32 {
    let mut nvoxels = 0;
    if count <= 0 {
        let _ = writeln!(io.err, "error: count ({count}) <= 0 ");
        count = 1;
    }
    let mut niters = 0i32;
    for i in 0..defect.nvertices() {
        if defect.status[i] == DISCARD_VERTEX {
            continue;
        }
        niters += 1;
        if rp.nused[i] == 0 {
            defect.status[i] = DISCARD_VERTEX;
            mris.vertex_mut(vertex_trans[defect.vertices[i] as usize] as usize)
                .ripflag = count as i8;
            nvoxels += 1;
        }
    }
    if niters < 10 {
        return 0;
    }
    if f64::from(fraction) > 0.1 {
        st.threshold /= 2.0;
    }
    if niters != 0 {
        niters = 1.max((fraction * niters as f32) as i32);
    }
    let init = niters;
    let mut changed = true;
    while niters != 0 && changed {
        changed = false;
        let mut max = 0f32;
        let mut max_i = -1i32;
        for i in 0..defect.nvertices() {
            if defect.status[i] == DISCARD_VERTEX {
                continue;
            }
            if rp.vertex_fitness[i] > max {
                max = rp.vertex_fitness[i];
                max_i = i as i32;
            }
        }
        if (max_i as f32) < st.threshold && 2 * niters < init {
            break;
        }
        if max_i >= 0 {
            let i = max_i as usize;
            defect.status[i] = DISCARD_VERTEX;
            mris.vertex_mut(vertex_trans[defect.vertices[i] as usize] as usize)
                .ripflag = count as i8;
            nvoxels += 1;
            changed = true;
        }
        niters -= 1;
    }
    nvoxels
}

/// What the generations keep of the best patch found.
struct Best {
    fitness: f64,
    i: usize,
    nbest: i32,
    nfinalvertices: i32,
    nbestpatch: i32,
}

/// The best patch so far recorded in the search's record (`rp`): its order and the defect
/// vertices' states.
fn record_best(rp: &mut RandomPatch, fitness: f64, dp: &DefectPatch, defect: &Defect) {
    rp.best_fitness = fitness as f32;
    rp.best_ordering.copy_from_slice(&dp.ordering);
    rp.status.copy_from_slice(&defect.status);
}

/// One patch's fitness in the search ([`defect_patch_fitness`] without a watch).
#[allow(clippy::too_many_arguments)]
pub(crate) fn fitness_of(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    ctx: &mut DefectContext,
    mris_corrected: &mut Mris,
    inp: &Inputs,
    defect: &Defect,
    vertex_trans: &[i32],
    dp: &mut DefectPatch,
    setup: &mut crate::optimal::Setup,
    parms: &TopologyParms,
    n_threads: usize,
) -> Result<f64, Fatal> {
    defect_patch_fitness(
        g,
        sg,
        io,
        &mut st.ist,
        &mut st.ll,
        ctx,
        mris_corrected,
        inp,
        defect,
        vertex_trans,
        dp,
        setup,
        parms,
        n_threads,
        None,
    )
}

/// One of `-save`'s patches: `<folder>/<rest>` and its smoothed and matched forms
/// ([`save_patch`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn save_as(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    sv: &Saver,
    mris_corrected: &mut Mris,
    inp: &Inputs,
    defect: &Defect,
    vertex_trans: &[i32],
    dp: &mut DefectPatch,
    setup: &mut crate::optimal::Setup,
    parms: &TopologyParms,
    rest: &str,
) -> Result<(), Fatal> {
    let name = crate::save::file_name(g, parms, rest);
    save_patch(
        g,
        sg,
        io,
        st,
        sv.dir,
        inp.mri,
        mris_corrected,
        defect,
        vertex_trans,
        dp,
        setup,
        parms,
        &name,
    )
}

/// With `-movie`, the patch saved again as the next frame `rh.defect_<n>_movie_<k>` (`k` counts
/// the run's frames from 1, over all defects).
#[allow(clippy::too_many_arguments)]
fn save_movie(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    sv: &Saver,
    mris_corrected: &mut Mris,
    inp: &Inputs,
    defect: &Defect,
    vertex_trans: &[i32],
    dp: &mut DefectPatch,
    setup: &mut crate::optimal::Setup,
    parms: &TopologyParms,
) -> Result<(), Fatal> {
    if parms.movie == 0 {
        return Ok(());
    }
    let k = st.nmovies;
    st.nmovies += 1;
    let rest = format!("rh.defect_{}_movie_{k}", defect.defect_number);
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
        dp,
        setup,
        parms,
        &rest,
    )
}

/// The search's tally of patches, mutations and crossovers (printed with the highest verbose
/// mode).
#[derive(Default)]
struct Tally {
    number_of_patches: i32,
    nmutations: i32,
    ntotalmutations: i32,
    ncross_overs: i32,
    ntotalcross_overs: i32,
    nremovedvertices: i32,
}

/// `mrisComputeOptimalRetessellation_wkr(...)` (lines 12180-13500): the search's head
/// ([`ga_head`]: with `max_patches` 0 (`-patches 0`, or `FS_DEBUG_PATCH` naming another
/// defect), the single patch in the table's order, [`crate::random::tessellate_patch`]) and setup
/// ([`ga_setup`]); the first `max_patches` patches (with `initial_selection` the clustered orders
/// of [`generate_ordering`], else the table's order and mutated copies of it), each scored
/// ([`defect_patch_fitness`]); then generations while the best fitness changed (`FEQUAL`) within
/// the last `max_unchanged` generations (and until `niters`): the patches ranked; the elite
/// (`ELITISM_PCT`, at least 1) copied; the best `REPLACEMENT_PCT` copied and mutated; the parents
/// of the rest chosen among the best `SELECTION_PCT` (at least 2), each by its share of `exp`'s
/// weights (`nint`, at least 1, below the count) and the remainder by random draws (FS-1564),
/// crossed over with a second parent drawn among them (FS-1566), and mutated when not better;
/// the vertex elimination (`vertex_eliminate`, [`delete_worst_vertices`]: after a search stops
/// improving, 20 % at a time for up to `NEXT` generations; else every third generation from the
/// tenth, 10 %). Then the best order and vertex states taken back, scored again (`Warning -
/// incorrect dp selected!!!!` when the fitness differs), and the defect retessellated with it for
/// good: faces found and oriented, smoothed and matched, its crossing faces counted
/// (`check_surface_intersection`); vertices of no final edge discarded; marks cleared.
#[allow(clippy::too_many_arguments)]
pub fn optimal_retessellation(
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
    es: &mut [Es],
    h_white: &Histogram,
    h_gray: &Histogram,
    n_threads: usize,
) -> Result<(), Fatal> {
    let nedges = et.len();
    let Some(l) = ga_head(g, io, st, parms, nedges as i32) else {
        return crate::random::tessellate_patch(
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
    };
    if l.max_patches < 0 {
        g.notices.add(
            &FS_1570,
            format!(
                "mris_fix_topology: {} patches: the search would use orders never made",
                l.max_patches
            ),
        );
        let _ = writeln!(
            io.err,
            "mris_fix_topology: the genetic search needs at least 1 patch (-patches {}): FreeSurfer would use patches never made",
            l.max_patches
        );
        return Err(Fatal::Exit(1));
    }
    let max_patches = l.max_patches as usize;
    if max_patches > MAX_PATCHES {
        g.notices.add(
            &FS_1569,
            format!("mris_fix_topology: {max_patches} patches, room for {MAX_PATCHES}"),
        );
    }
    let room = max_patches.max(MAX_PATCHES);
    let max_unchanged = l.max_unchanged;
    let debug_patch_n = l.debug_patch_n;
    let mut setup = ga_setup(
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
        h_white,
        h_gray,
    )?;
    save_defect_volumes(g, io, sv.dir, setup.vols.as_ref(), defect, parms)?;
    let save = saving(parms, defect);
    let dno = defect.defect_number;
    // `-save`'s patch files (`nbests` counts this defect's best patches)
    let mut nbests = 0i32;
    macro_rules! keep {
        ($dp:expr, $($name:tt)+) => {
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
                $dp,
                &mut setup,
                parms,
                &format!($($name)+),
            )?
        };
    }
    macro_rules! keep_best {
        ($dp:expr) => {{
            keep!($dp, "rh.defect_{dno}_best_{nbests}");
            nbests += 1;
        }};
    }
    macro_rules! movie {
        ($dp:expr) => {
            save_movie(
                g,
                sg,
                io,
                st,
                sv,
                mris_corrected,
                inp,
                defect,
                vertex_trans,
                $dp,
                &mut setup,
                parms,
            )?
        };
    }
    let mut ctx = DefectContext::default();
    let mode = patch_mode(parms);
    let mut dps1: Vec<DefectPatch> = (0..max_patches)
        .map(|_| DefectPatch::identity(nedges, mode))
        .collect();
    let mut dps2 = dps1.clone();
    let mut tally = Tally::default();
    let mut best = Best {
        fitness: -1000000.0,
        i: 0,
        nbest: 0,
        nfinalvertices: 0,
        nbestpatch: 0,
    };
    let low = parms.verbose == VERBOSE_MODE_LOW;
    let chatty = parms.verbose > VERBOSE_MODE_DEFAULT;
    // the current generation: dps1 (true) or dps2
    let mut cur1 = true;
    let mut stop = false;

    // the first patches (lines 12385-12734)
    let segmentation = if parms.initial_selection != 0 {
        segment_intersecting_edges(g, io, mris_corrected, defect, vertex_trans, es)
    } else {
        None
    };
    if parms.initial_selection != 0 && save {
        save_segmentation(
            g,
            sg,
            io,
            sv,
            mris_corrected,
            defect,
            vertex_trans,
            es,
            parms,
        )?;
    }
    for (i, dp) in dps1.iter_mut().enumerate() {
        if parms.initial_selection != 0 {
            generate_ordering(
                g,
                io,
                dp,
                &setup.etable,
                segmentation.as_ref(),
                es,
                i as i32,
            )?;
        } else if i != 0 {
            mutate_defect_patch(g, io, dp, &setup.etable, MUTATION_PCT_INIT)?;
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
            dp,
            &mut setup,
            parms,
            n_threads,
        )?;
        tally.number_of_patches += 1;
        if parms.initial_selection != 0 && low {
            let _ = writeln!(
                io.err,
                "for the patch #{i}, we have fitness = {} ",
                fmt_f(fitness, 0, 6)
            );
        }
        if parms.initial_selection == 0 && i == 0 && g.gdiag & 0x1000000 != 0 {
            crate::save::save_snapshot(
                g,
                sg,
                io,
                st,
                sv,
                mris_corrected,
                defect,
                vertex_trans,
                dp,
                &mut setup,
            )?;
        }
        if save {
            keep!(dp, "rh.defect_{dno}_select{i}");
            movie!(dp);
        }
        if i == 0 {
            setup.rp.best_ordering.copy_from_slice(&dp.ordering);
            setup.rp.status.copy_from_slice(&defect.status);
            defect.initial_face_ll = dp.tp.face_ll;
            defect.initial_vertex_ll = dp.tp.vertex_ll;
            defect.initial_curv_ll = dp.tp.curv_ll;
            defect.initial_qcurv_ll = dp.tp.qcurv_ll;
            defect.initial_mri_ll = dp.tp.mri_ll;
            defect.initial_unmri_ll = dp.tp.unmri_ll;
            if low {
                if parms.initial_selection != 0 {
                    let _ = writeln!(io.err, "initial defect");
                } else {
                    let _ = writeln!(
                        io.err,
                        "defect {}: initial fitness = {}, nvertices={}, nedges={}, max patches={}",
                        st.dno - 1,
                        e4(fitness),
                        defect.nvertices(),
                        nedges,
                        max_patches
                    );
                }
                print_defect_statistics(io, dp, defect);
            }
            best.fitness = fitness;
            best.i = 0;
            if save {
                keep_best!(dp);
            }
            best.nbest += 1;
            if best.nbest == debug_patch_n {
                stop = true;
                break;
            }
        }
        if fitness > best.fitness {
            best.fitness = fitness;
            best.i = i;
            if chatty {
                let _ = writeln!(
                    io.err,
                    "new optimal fitness found at {i}: {}",
                    fmt_f(fitness, 2, 4)
                );
            }
            best.nfinalvertices = tally.nremovedvertices;
            best.nbestpatch = tally.number_of_patches;
            record_best(&mut setup.rp, fitness, dp, defect);
            if low {
                print_defect_statistics(io, dp, defect);
            }
            if save {
                keep!(dp, "rh.defect_{dno}_best_0_{i}");
                keep_best!(dp);
            }
            best.nbest += 1;
            if best.nbest == debug_patch_n {
                stop = true;
                break;
            }
        }
    }
    drop(segmentation);

    // the generations (lines 12740-13325)
    let mut ranks = vec![0usize; room];
    let mut ranked = vec![false; room];
    if !stop {
        let mp = max_patches as f64;
        if chatty {
            let (mean, sigma) = mean_sigma(&dps1, max_patches, true);
            let _ = writeln!(
                io.err,
                "Initial population for defect {}:\nbest fitness at {}: {} ({} +- {})",
                defect.defect_number,
                best.i,
                fmt_f(best.fitness, 2, 4),
                fmt_f(mean, 2, 4),
                fmt_f(sigma, 2, 4)
            );
        }
        let nelite = nint(g, ELITISM_PCT * mp).max(1);
        let nselected = nint(g, SELECTION_PCT * mp).max(2);
        let mut nreplacements = nint(g, REPLACEMENT_PCT * mp);
        if nreplacements + nelite > max_patches as i32 {
            nreplacements = max_patches as i32 - nelite;
        }
        let mut gen_no = 0i32;
        let mut ngenerations = 0i32;
        let mut nunchanged = 0i32;
        let mut last_euthanasia = -1i32;
        let mut last_fitness = best.fitness;
        let mut selected = vec![0usize; room];
        while nunchanged < max_unchanged {
            if ngenerations == parms.niters {
                break;
            }
            let (cur, next) = if cur1 {
                (&mut dps1, &mut dps2)
            } else {
                (&mut dps2, &mut dps1)
            };
            let last_best = best.fitness;
            for i in 0..max_patches {
                let rank = defect_patch_rank(cur, i, max_patches);
                cur[i].rank = rank;
                ranks[rank as usize] = i;
                ranked[rank as usize] = true;
            }
            let dno = defect.defect_number;
            let rank_of = |g: &mut Globals, ranks: &[usize], ranked: &[bool], k: usize| {
                if !ranked[k] {
                    g.notices.add(
                        &FS_1565,
                        format!(
                            "mris_fix_topology: defect {dno}: the selection read rank {k}, never given (0 used)"
                        ),
                    );
                }
                ranks[k]
            };
            // the elite, unchanged
            let mut next_gen_index = 0usize;
            for i in 0..nelite as usize {
                let r = rank_of(g, &ranks, &ranked, i);
                copy_defect_patch(&cur[r], &mut next[next_gen_index]);
                next_gen_index += 1;
            }
            // the best ones' mutated copies replace the worst
            for i in 0..nreplacements.max(0) as usize {
                tally.ntotalmutations += 1;
                let r = rank_of(g, &ranks, &ranked, i);
                let dp = &mut next[next_gen_index];
                next_gen_index += 1;
                copy_defect_patch(&cur[r], dp);
                mutate_defect_patch(g, io, dp, &setup.etable, MUTATION_PCT)?;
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
                    dp,
                    &mut setup,
                    parms,
                    n_threads,
                )?;
                tally.number_of_patches += 1;
                if fitness > best.fitness {
                    tally.nmutations += 1;
                    nunchanged = 0;
                    best.fitness = fitness;
                    best.i = next_gen_index - 1;
                    best.nfinalvertices = tally.nremovedvertices;
                    best.nbestpatch = tally.number_of_patches;
                    record_best(&mut setup.rp, fitness, dp, defect);
                    if chatty {
                        let _ = writeln!(
                            io.err,
                            "replacement {i} MUTATION: new optimal fitness found at {}: {}",
                            best.i,
                            e4(fitness)
                        );
                    }
                    if low {
                        print_defect_statistics(io, dp, defect);
                    }
                    if save {
                        let gm1 = ngenerations - 1;
                        keep!(&mut cur[r], "rh.defect_{dno}_surf_{gm1}_{r}");
                        keep!(dp, "rh.defect_{dno}_best_{ngenerations}_{r}m");
                        keep_best!(dp);
                        movie!(dp);
                    }
                    st.nmut += 1;
                    best.nbest += 1;
                    if best.nbest == debug_patch_n {
                        stop = true;
                        break;
                    }
                }
            }
            if stop {
                cur1 = !cur1;
                break;
            }
            // the selection's weights
            let r0 = rank_of(g, &ranks, &ranked, 0);
            let rl = rank_of(g, &ranks, &ranked, nselected as usize - 1);
            let mut two_sigma_sq = cur[r0].fitness - cur[rl].fitness;
            if fzero(two_sigma_sq) {
                two_sigma_sq = 1.0;
            }
            let mut fitness_norm = 0.0f64;
            for j in 0..nselected as usize {
                let i = rank_of(g, &ranks, &ranked, j);
                fitness_norm += exp_d(g, (cur[i].fitness - cur[r0].fitness) / two_sigma_sq);
            }
            if fzero(fitness_norm) {
                for i in 0..max_patches {
                    let rank = defect_patch_rank(cur, i, max_patches);
                    cur[i].rank = rank;
                    if cur[i].fitness >= best.fitness {
                        best.fitness = cur[i].fitness;
                        best.i = i;
                    }
                    ranks[rank as usize] = i;
                    ranked[rank as usize] = true;
                }
                break;
            }
            // the parents of the crossovers
            let ncrossovers = max_patches as i32 - (nelite + nreplacements);
            let mut l = 0usize;
            for j in 0..nselected as usize {
                let i = rank_of(g, &ranks, &ranked, j);
                let pfitness =
                    exp_d(g, (cur[i].fitness - cur[r0].fitness) / two_sigma_sq) / fitness_norm;
                let mut nadd = nint(g, pfitness * f64::from(ncrossovers));
                if nadd >= ncrossovers {
                    nadd = ncrossovers - 1;
                } else if nadd == 0 {
                    nadd = 1;
                }
                let mut k = 0;
                while (l as i32) < ncrossovers && k < nadd {
                    selected[l] = i;
                    l += 1;
                    k += 1;
                }
            }
            while (l as i32) < ncrossovers {
                let p = random_number(g, io.env, io.out, io.err, 0.0, 1.0)?;
                let mut fitness = 0.0f64;
                let mut i = 0usize;
                for j in 0..nselected as usize {
                    i = rank_of(g, &ranks, &ranked, j);
                    // FS-1564: the weights are not taken relative to the best here
                    let pfitness = exp_d(g, cur[i].fitness / two_sigma_sq) / fitness_norm;
                    fitness += pfitness;
                    if fitness > p {
                        break;
                    }
                }
                selected[l] = i;
                l += 1;
            }
            // the crossovers (each child mutated when it is not better)
            for i in 0..ncrossovers.max(0) as usize {
                tally.ntotalcross_overs += 1;
                let p1 = selected[i];
                if selected[..ncrossovers as usize].iter().all(|&s| s == p1) {
                    g.notices.add(
                        &FS_1566,
                        format!(
                            "mris_fix_topology: defect {}: every crossover parent is patch {p1}",
                            defect.defect_number
                        ),
                    );
                    let _ = writeln!(
                        io.err,
                        "mris_fix_topology: the genetic search's crossover has no second parent ({ncrossovers} crossover(s) of {max_patches} patches): FreeSurfer would loop forever"
                    );
                    return Err(Fatal::Exit(1));
                }
                let mut p2;
                loop {
                    p2 = selected[draw_index(g, io, f64::from(ncrossovers) - 0.001)?];
                    if p2 != p1 {
                        break;
                    }
                }
                let dp = &mut next[next_gen_index];
                next_gen_index += 1;
                crossover_defect_patches(g, io, &cur[p1], &cur[p2], dp)?;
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
                    dp,
                    &mut setup,
                    parms,
                    n_threads,
                )?;
                tally.number_of_patches += 1;
                if fitness > best.fitness {
                    tally.ncross_overs += 1;
                    nunchanged = 0;
                    best.fitness = fitness;
                    best.i = next_gen_index - 1;
                    best.nfinalvertices = tally.nremovedvertices;
                    best.nbestpatch = tally.number_of_patches;
                    record_best(&mut setup.rp, fitness, dp, defect);
                    if chatty {
                        let _ = writeln!(
                            io.err,
                            "CROSSOVER ({} x {}): new optimal fitness found at {}: {}",
                            cur[p1].rank,
                            cur[p2].rank,
                            best.i,
                            e4(fitness)
                        );
                    }
                    if low {
                        print_defect_statistics(io, dp, defect);
                    }
                    if save {
                        let gm1 = ngenerations - 1;
                        let (r1, r2) = (cur[p1].rank, cur[p2].rank);
                        keep!(&mut cur[p1], "rh.defect_{dno}_surf_{gm1}_{r1}");
                        keep!(&mut cur[p2], "rh.defect_{dno}_surf_{gm1}_{r2}");
                        let bi = best.i;
                        keep!(dp, "rh.defect_{dno}_best_{ngenerations}_{bi}c{r1}_{r2}");
                        keep_best!(dp);
                        movie!(dp);
                    }
                    st.ncross += 1;
                    best.nbest += 1;
                    if best.nbest == debug_patch_n {
                        stop = true;
                        break;
                    }
                } else {
                    mutate_defect_patch(g, io, dp, &setup.etable, MUTATION_PCT)?;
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
                        dp,
                        &mut setup,
                        parms,
                        n_threads,
                    )?;
                    tally.number_of_patches += 1;
                    tally.ntotalmutations += 1;
                    if fitness > best.fitness {
                        tally.nmutations += 1;
                        nunchanged = 0;
                        best.fitness = fitness;
                        best.i = next_gen_index - 1;
                        best.nfinalvertices = tally.nremovedvertices;
                        best.nbestpatch = tally.number_of_patches;
                        record_best(&mut setup.rp, fitness, dp, defect);
                        if chatty {
                            let _ = writeln!(
                                io.err,
                                "CROSSOVER ({} x {}) & MUTATION: new optimal fitness found at {}: {}",
                                cur[p1].rank,
                                cur[p2].rank,
                                best.i,
                                e4(fitness)
                            );
                        }
                        if low {
                            print_defect_statistics(io, dp, defect);
                        }
                        if save {
                            let gm1 = ngenerations - 1;
                            let (r1, r2) = (cur[p1].rank, cur[p2].rank);
                            keep!(&mut cur[p1], "rh.defect_{dno}_surf_{gm1}_{r1}");
                            keep!(&mut cur[p2], "rh.defect_{dno}_surf_{gm1}_{r2}");
                            let bi = best.i;
                            keep!(dp, "rh.defect_{dno}_best_{ngenerations}_{bi}cm{r1}_{r2}");
                            keep_best!(dp);
                            movie!(dp);
                        }
                        best.nbest += 1;
                        if best.nbest == debug_patch_n {
                            stop = true;
                            break;
                        }
                        st.nmut += 1;
                        st.ncross += 1;
                    }
                }
            }
            // the next generation made current
            cur1 = !cur1;
            if stop {
                break;
            }
            let cur = if cur1 { &mut dps1 } else { &mut dps2 };
            best.fitness = cur[0].fitness;
            best.i = 0;
            for i in 0..max_patches {
                let rank = defect_patch_rank(cur, i, max_patches);
                cur[i].rank = rank;
                if cur[i].fitness >= best.fitness {
                    best.fitness = cur[i].fitness;
                    best.i = i;
                }
                ranks[rank as usize] = i;
                ranked[rank as usize] = true;
            }
            if chatty {
                let (mean, sigma) = mean_sigma(cur, max_patches, false);
                gen_no += 1;
                let _ = writeln!(
                    io.err,
                    "generation {gen_no} complete, optimal fitness = {} ({} +- {})",
                    e4(best.fitness),
                    e4(mean),
                    e4(sigma)
                );
            }
            if fzero(last_best - best.fitness) {
                nunchanged += 1;
            } else {
                last_euthanasia = -1;
                nunchanged = 0;
            }
            if save {
                let bi = best.i;
                keep!(&mut cur[bi], "rh.defect_{dno}_generation_{ngenerations}");
            }
            if parms.vertex_eliminate != 0 {
                if nunchanged >= max_unchanged {
                    if last_euthanasia < 0 {
                        last_euthanasia = ngenerations;
                        last_fitness = best.fitness;
                    } else if last_euthanasia + NEXT <= ngenerations {
                        break;
                    }
                    if last_fitness < best.fitness {
                        last_euthanasia = ngenerations;
                    }
                    if nunchanged >= max_unchanged {
                        nunchanged -= NEXT;
                    }
                    if low {
                        let _ = write!(io.err, "Deleting worst vertices : ");
                    }
                    let count = st.count;
                    let ndeleted = delete_worst_vertices(
                        io,
                        st,
                        mris_corrected,
                        &setup.rp,
                        defect,
                        vertex_trans,
                        0.2,
                        count,
                    );
                    tally.nremovedvertices += ndeleted;
                    if low {
                        let _ = writeln!(io.err, "{ndeleted} vertices have been deleted");
                    }
                    if ndeleted == 0 {
                        break;
                    }
                    st.count += 1;
                } else if ngenerations >= 10 && ngenerations % 3 == 0 {
                    let count = st.count;
                    let ndeleted = delete_worst_vertices(
                        io,
                        st,
                        mris_corrected,
                        &setup.rp,
                        defect,
                        vertex_trans,
                        0.1,
                        count,
                    );
                    tally.nremovedvertices += ndeleted;
                    if low {
                        if ndeleted == 1 {
                            let _ = writeln!(io.err, "Worst vertex has been deleted");
                        } else if ndeleted != 0 {
                            let _ = writeln!(
                                io.err,
                                "Worst {ndeleted} vertices have been deleted (corresponds to ~1%)"
                            );
                        }
                    }
                }
            }
            ngenerations += 1;
        }
    }

    // the patch kept (lines 13327-13497)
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
    let dp = if cur1 {
        &mut dps1[best.i]
    } else {
        &mut dps2[best.i]
    };
    st.nkilled += i64::from(best.nfinalvertices);
    dp.ordering.copy_from_slice(&setup.rp.best_ordering);
    defect.status.copy_from_slice(&setup.rp.status);
    for i in 0..defect.nvertices() {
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
        dp,
        &mut setup,
        parms,
        n_threads,
    )?;
    defect.fitness = fitness as f32;
    if fitness != best.fitness {
        let _ = writeln!(
            io.err,
            "Warning - incorrect dp selected!!!!({} >= {} ) ",
            fmt_f(fitness, 0, 6),
            fmt_f(best.fitness, 0, 6)
        );
    }
    if low {
        print_defect_statistics(io, dp, defect);
    }
    retessellate_defect(
        g,
        sg,
        io,
        &mut st.ist,
        mris_corrected,
        defect,
        vertex_trans,
        dp,
        &mut setup.etable,
        &setup.dvs,
    )?;
    detect_defect_faces(g, sg, io, mris_corrected, defect, dp)?;
    orient_defect_faces(mris_corrected, dp);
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
    let nintersections = if parms.check_surface_intersection != 0 {
        count_intersecting_faces(mris_corrected, &dp.tp.faces[..dp.tp.nfaces as usize])
    } else {
        0
    };
    defect.intersect = nintersections;
    if parms.verbose == VERBOSE_MODE_HIGH {
        let _ = write!(
            io.err,
            "PATCH #:{:03}:  FITNESS:   {}\n              MUTATIONS: {} (out of {})\n              CROSSOVERS: {} (out of {})\n",
            defect.defect_number,
            fmt_f(fitness, 2, 2),
            tally.nmutations,
            tally.ntotalmutations,
            tally.ncross_overs,
            tally.ntotalcross_overs
        );
        let _ = writeln!(
            io.err,
            "              ELIMINATED VERTICES:  {} (out of {})",
            best.nfinalvertices,
            defect.nvertices()
        );
        let _ = writeln!(
            io.err,
            "              BEST PATCH #: {} (out of {} generated patches)",
            best.nbestpatch, tally.number_of_patches
        );
        if parms.check_surface_intersection != 0 {
            let _ = writeln!(
                io.err,
                "              NUMBER OF INTERSECTING FACES: {} (out of {}) ",
                nintersections, dp.tp.nfaces
            );
        }
    }
    dp.tp.vertices.clear();
    dp.tp.faces.clear();
    dp.tp.edges.clear();
    for e in &setup.etable.edges {
        if e.used == USED_IN_NEW_TESSELLATION || e.used == USED_IN_BOTH_TESSELLATION {
            mris_corrected.vertex_mut(e.vno1 as usize).marked = FINAL_VERTEX;
            mris_corrected.vertex_mut(e.vno2 as usize).marked = FINAL_VERTEX;
        }
    }
    for i in 0..defect.nvertices() {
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

/// The patches' mean fitness and spread (`/ (float)max_patches`, the variance's square root; a
/// negative variance is 0 before the generations (`clamp`) and NaN after them, as FreeSurfer's
/// `sqrt` gives).
fn mean_sigma(dps: &[DefectPatch], max_patches: usize, clamp: bool) -> (f64, f64) {
    let (mut mean, mut sigma) = (0.0f64, 0.0f64);
    for dp in &dps[..max_patches] {
        mean += dp.fitness;
        sigma += dp.fitness * dp.fitness;
    }
    mean /= f64::from(max_patches as f32);
    let var = sigma / max_patches as f64 - mean * mean;
    let sigma = if var < 0.0 {
        if clamp {
            0.0
        } else {
            f64::from_bits(0xfff8_0000_0000_0000)
        }
    } else {
        var.sqrt()
    };
    (mean, sigma)
}

/// `mrisTessellateDefect(...)`'s search (lines 11543-11612), after its head
/// ([`tessellate_defect_head`]): `USE_GA_TOPOLOGY_CORRECTION` (then
/// `USE_RANDOM_TOPOLOGY_CORRECTION`) in the environment sets the search mode for good; the genetic
/// search ([`optimal_retessellation`]), the random one ([`crate::random::random_retessellation`]),
/// the greedy one ([`crate::greedy::retessellate_defect`]).
#[allow(clippy::too_many_arguments)]
pub fn tessellate_defect(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut GaStatics,
    sv: &mut Saver,
    mris_corrected: &mut Mris,
    defect: &mut Defect,
    vertex_trans: &[i32],
    inp: &Inputs,
    h_white: &Histogram,
    h_gray: &Histogram,
    parms: &mut TopologyParms,
    n_threads: usize,
) -> Result<(), Fatal> {
    let Some(mut t) = tessellate_defect_head(
        g,
        sg,
        io,
        sv.mris,
        mris_corrected,
        defect,
        vertex_trans,
        inp,
        h_white,
        h_gray,
        parms,
    )?
    else {
        return Ok(());
    };
    if io.env.get("USE_GA_TOPOLOGY_CORRECTION").is_some() {
        parms.search_mode = GENETIC_SEARCH;
    }
    if io.env.get("USE_RANDOM_TOPOLOGY_CORRECTION").is_some() {
        parms.search_mode = RANDOM_SEARCH;
    }
    match parms.search_mode {
        GENETIC_SEARCH => optimal_retessellation(
            g,
            sg,
            io,
            st,
            sv,
            parms,
            mris_corrected,
            inp,
            defect,
            vertex_trans,
            &t.et,
            &mut t.es,
            h_white,
            h_gray,
            n_threads,
        ),
        RANDOM_SEARCH => crate::random::random_retessellation(
            g,
            sg,
            io,
            st,
            sv,
            parms,
            mris_corrected,
            inp,
            defect,
            vertex_trans,
            &t.et,
            h_white,
            h_gray,
            n_threads,
        ),
        _ => {
            parms.search_mode = GREEDY_SEARCH;
            crate::greedy::retessellate_defect(
                g,
                sg,
                io,
                &mut st.ist,
                mris_corrected,
                defect,
                vertex_trans,
                &mut t.et,
            )
        }
    }
}
