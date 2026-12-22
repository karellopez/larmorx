// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A defect's correction (relay 76 of track D, `mris_topo_fixer` part 3b):
//! `mris_topo_fixer/mris_topology.cpp`'s `MRIScorrectDefect` (38-114), `MRIScorrectPatchTopology`
//! (116-159), `MRISincreaseEuler` (164-465) and `doesMRISselfIntersect` (467-473), over the
//! library's fitness (fs.defect's [`topofit`]). The debugging writes compiled out (`WS 0`,
//! `__PRINT_MODE 0`) are not translated.
//!
//! The patch is cut by [`Surface::cut_patch`] with the program's random numbers; FreeSurfer runs
//! none of this on threads (the surface library's loops it calls run on the run's threads with one
//! answer for any count).

use std::cell::RefCell;
use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_defect::topofit::{
    self as tf, Dp, FitParms, FitnessStatics, PatchMaps, TopoFixStats,
};
use larmorx_freesurfer_defect::types::DefectList;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{INFLATED_VERTICES, ORIGINAL_VERTICES};
use larmorx_freesurfer_surf::{discrete, mht, mp_slow, positions, readwrite, valcopy, valmarks};

use super::classes::random;
use super::fastloop::LoopNotes;
use super::patchdisk::PatchDisk;
use super::surface::{Surface, surface_from_mris};
use super::topology::{self as mt, Mrip};

/// `VERBOSE_MODE_MEDIUM`, `VERBOSE_MODE_HIGH` (`include/mrisurf.h`).
const VERBOSE_MODE_MEDIUM: i32 = 3;
const VERBOSE_MODE_HIGH: i32 = 4;

/// The fields of `TOPOFIX_PARMS` the correction reads and writes (the program's options, the
/// counts of a defect's search and its fitness).
#[derive(Clone, Debug, Default)]
pub struct TopoParms {
    pub verbose: i32,
    pub smooth: i32,
    pub match_: i32,
    pub defect_number: i32,
    pub no_self_intersections: i32,
    pub write: i32,
    pub nattempts_percent: f64,
    pub nattempts: i32,
    pub minimal_mode: i32,
    pub nminattempts: i32,
    pub minimal_loop_percent: f64,
    pub nminimal_attempts: i32,
    pub max_face: i32,
    pub l_curv: f64,
    pub l_unmri: f64,
    pub volume_resolution: i32,
    pub contrast: i32,
    pub fitness: f32,
    pub initial_fitness: f32,
    pub ngeneratedpatches: i32,
    pub nselfintersectingpatches: i32,
}

impl TopoParms {
    /// The settings the fitness reads.
    pub fn fit(&self) -> FitParms {
        FitParms {
            verbose: self.verbose,
            l_curv: self.l_curv,
            l_unmri: self.l_unmri,
            volume_resolution: self.volume_resolution,
            contrast: self.contrast,
        }
    }
}

/// What the defects' corrections share: the volumes, the defect list, the surface statistics, the
/// fitness's process statics, the four patching disks and the written patches' counter (the
/// static `s_nbr` of `MRISincreaseEuler`).
pub struct Fixer<'a> {
    pub mri: &'a Mri,
    pub mri_wm: &'a Mri,
    pub dl: &'a DefectList,
    pub stats: TopoFixStats,
    pub statics: FitnessStatics,
    pub disks: Vec<PatchDisk>,
    /// What the loop finder met that FreeSurfer leaves undefined (FS-1547, FS-1548).
    pub loop_notes: LoopNotes,
    pub s_nbr: i32,
    pub dir: Option<&'a Path>,
    pub env: &'a Environment,
}

/// A stream shared by the cut and the random numbers it draws (both FreeSurfer's standard output).
struct Shared<'a, 'b, 'c>(&'a RefCell<&'b mut (dyn Write + 'c)>);

impl Write for Shared<'_, '_, '_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.borrow_mut().flush()
    }
}

/// `surface->CutPatch(seed, maxinitface, nattempts, very_small_patch)` of a fresh copy of `mris`
/// (`MRIStoSurface`, its Euler number computed first): the copy and the answer.
#[allow(clippy::too_many_arguments)]
fn cut_copy(
    g: &mut Globals,
    io: &mut Io,
    fx: &mut Fixer,
    mris: &Mris,
    seed: i32,
    maxinitface: i32,
    nattempts: i32,
    very_small: i32,
) -> Result<(Surface, i32, i32), Fatal> {
    let mut s = surface_from_mris(mris);
    let init_euler = s.get_euler(-1);
    let env = fx.env;
    let out = RefCell::new(&mut *io.out);
    let err = &mut *io.err;
    let mut rout = Shared(&out);
    let mut rng = |n: i32| random(g, env, &mut rout, err, n);
    let mut cout = Shared(&out);
    let r = s.cut_patch(
        &mut cout,
        &mut rng,
        seed,
        maxinitface,
        nattempts,
        very_small,
        &mut fx.disks,
        &mut fx.loop_notes,
    )?;
    Ok((s, r, init_euler))
}

/// `doesMRISselfIntersect(mris, parms)`: with `no_self_intersections`, whether the surface
/// intersects itself (`IsMRISselfIntersecting`); otherwise no.
fn self_intersects(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    parms: &TopoParms,
) -> Result<bool, Fatal> {
    if parms.no_self_intersections == 0 {
        return Ok(false);
    }
    Ok(mht::is_mris_self_intersecting(g, io.err, mris)? != 0)
}

/// One cut of the patch made into a surface (`MRISincreaseEuler` 196-255): the copy cut
/// ([`cut_copy`], the first attempt with the minimal loop, `nminimal_attempts` tries, else 10;
/// `very_small` the last argument), `PBM: Euler Number incorrect for surface (defect <d>)` when the
/// cut fails; the surface made (`SurfaceToMRIS`), the patch's header copied, its positions kept as
/// the inflated ones, `PBM: Euler Number incorrect for mris (defect <d>)` when its Euler number is
/// not the patch's plus 2; then its lists ([`tf::init_defect_patch`]). `None` for a failed cut.
#[allow(clippy::too_many_arguments)]
fn new_work(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    fx: &mut Fixer,
    mris: &Mris,
    dp: &mut Dp,
    parms: &TopoParms,
    first: bool,
    very_small: i32,
) -> Result<Option<(Mris, i32)>, Fatal> {
    let (seed, tries) = if first {
        (-2, parms.nminimal_attempts)
    } else {
        (-1, 10)
    };
    let (s, correct, init_euler) =
        cut_copy(g, io, fx, mris, seed, parms.max_face, tries, very_small)?;
    if correct < 0 {
        let _ = writeln!(
            io.err,
            "\r      PBM: Euler Number incorrect for surface (defect {})",
            parms.defect_number
        );
        return Ok(None);
    }
    let mut w = mt::surface_to_mris(g, sg, io, &s)?;
    drop(s);
    mt::copy_header(g, io, mris, &mut w)?;
    positions::save_vertex_positions(g, io, &mut w, INFLATED_VERTICES)?;
    let euler = mt::get_euler(&mut w, -1);
    if euler != init_euler + 2 {
        let _ = writeln!(
            io.err,
            "\r      PBM: Euler Number incorrect for mris (defect {})",
            parms.defect_number
        );
        return Ok(None);
    }
    tf::init_defect_patch(&mut w, &mut dp.tp);
    Ok(Some((w, euler)))
}

/// The patch's maps for the fitness.
fn maps_of(m: &Mrip) -> PatchMaps<'_> {
    PatchMaps {
        n_vertices: m.n_vertices,
        n_faces: m.n_faces,
        vtrans_to: &m.vtrans_to,
        ftrans_to: &m.ftrans_to,
        vtrans_from: &m.vtrans_from,
    }
}

/// `MRISfitness` of a cut patch (`MRIScomputeFitness(mris_work, &parms, 1)`): the patch's maps
/// to the corrected surface.
#[allow(clippy::too_many_arguments)]
fn fitness_of(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    fx: &mut Fixer,
    w: &mut Mris,
    source: &mut Mris,
    mrip: &Mrip,
    dp: &mut Dp,
    parms: &TopoParms,
) -> Result<f64, Fatal> {
    let maps = maps_of(mrip);
    tf::compute_fitness(
        g,
        sg,
        io,
        w,
        source,
        &maps,
        dp,
        &mut fx.statics,
        &parms.fit(),
    )
}

/// A best patch noted (`BEST FITNESS (o)is` / `(M) is`, `%3.5f`, and the patch's terms with
/// `verbose` medium or more) and, with `-write`, the patch written to `./defect_<d>_<n>.asc`.
#[allow(clippy::too_many_arguments)]
fn note_best(
    g: &mut Globals,
    io: &mut Io,
    fx: &mut Fixer,
    w: &mut Mris,
    dp: &Dp,
    parms: &TopoParms,
    best_fitness: f64,
    label: &str,
) -> Result<(), Fatal> {
    if parms.verbose >= VERBOSE_MODE_MEDIUM {
        let _ = writeln!(
            io.err,
            "\r      BEST FITNESS {label} {} ",
            fmt_f(best_fitness, 3, 5)
        );
        tf::print_info(io.err, &dp.tp);
    }
    if parms.write != 0 {
        let fname = format!("./defect_{}_{}.asc", parms.defect_number, fx.s_nbr);
        fx.s_nbr += 1;
        let _ = readwrite::write(g, io, fx.dir, w, &fname)?;
    }
    Ok(())
}

/// `MRISincreaseEuler(mris, parms)`: `nattempts` attempts (the count may grow to 50 in the
/// minimal mode) of a cut patch ([`new_work`]); one that intersects itself is replaced once by
/// another cut (its own small-disk argument 0); a patch that does not intersect itself is
/// evaluated ([`tf::compute_fitness`]) and kept (a copy) when it is the first or better; then,
/// with `-smooth` or `-match` (the default), its added vertices and their 3-neighbourhoods less
/// the border are matched to the intensities ([`tf::defect_match`]) whether or not it intersected
/// itself, and the matched patch, unless it intersects itself, is evaluated and kept when better.
/// Messages with `verbose` high: the attempt (`\r      <pct>% [<n>,<nattempts>]`), `SELF-INTERSECTING
/// PATCH`; medium: the counts of patches. No patch kept: `PBM : Could Not Increase Euler Number
/// for defect <d>` and `false`. Otherwise the patch replaced by the best, the parameters'
/// fitness and counts updated.
#[allow(clippy::too_many_arguments)]
pub fn increase_euler(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    fx: &mut Fixer,
    mrip: &mut Mrip,
    source: &mut Mris,
    dp: &mut Dp,
    parms: &mut TopoParms,
) -> Result<bool, Fatal> {
    let mut nattempts = parms.nattempts;
    let mut final_euler = -1;
    let (mut nintersections, mut npatches) = (0i32, 0i32);
    let mut best: Option<Mris> = None;
    let mut best_fitness = -1f64;
    let mut n = 0i32;
    while n < nattempts {
        let attempt = n;
        n += 1;
        if parms.verbose >= VERBOSE_MODE_HIGH {
            let _ = write!(
                io.err,
                "\r      {}% [{:5},{:5}]",
                fmt_f(f64::from(attempt) * 100.0 / f64::from(nattempts), 3, 2),
                attempt,
                nattempts
            );
        }
        npatches += 1;
        let Some((mut w, euler)) = new_work(g, sg, io, fx, &mrip.mris, dp, parms, attempt == 0, 1)?
        else {
            continue;
        };
        let mut selfintersect = self_intersects(g, io, &w, parms)?;
        if selfintersect {
            nintersections += 1;
            if parms.verbose >= VERBOSE_MODE_HIGH {
                let _ = writeln!(io.err, "\r      SELF-INTERSECTING PATCH");
            }
            drop(w);
            npatches += 1;
            let Some((w2, _)) = new_work(g, sg, io, fx, &mrip.mris, dp, parms, attempt == 0, 0)?
            else {
                continue;
            };
            w = w2;
            selfintersect = self_intersects(g, io, &w, parms)?;
        }
        if selfintersect {
            nintersections += 1;
            if parms.verbose >= VERBOSE_MODE_HIGH {
                let _ = writeln!(io.err, "\r      SELF-INTERSECTING PATCH");
            }
            if parms.minimal_mode != 0 && best.is_none() {
                nattempts = if 50 >= nattempts { 50 } else { nattempts };
            }
        } else {
            let fitness = fitness_of(g, sg, io, fx, &mut w, source, mrip, dp, parms)?;
            if best.is_none() || fitness > best_fitness {
                best = Some(mt::duplicate_over(g, sg, io, &w)?);
                best_fitness = fitness;
                final_euler = euler;
                note_best(g, io, fx, &mut w, dp, parms, best_fitness, "(o)is")?;
            }
        }
        if parms.smooth == 0 && parms.match_ == 0 {
            continue;
        }
        tf::mark_patch_vertices(&mut w, mrip.mris.nvertices);
        for _ in 0..3 {
            valmarks::expand_marked(&mut w);
        }
        tf::mark_border_vertices(&mut w, &dp.tp, 0);
        tf::defect_match(g, sg, io, fx.mri, &mut w, dp)?;
        npatches += 1;
        if self_intersects(g, io, &w, parms)? {
            nintersections += 1;
            if parms.verbose >= VERBOSE_MODE_HIGH {
                let _ = writeln!(io.err, "\r      SELF-INTERSECTING PATCH");
            }
            continue;
        }
        let fitness = fitness_of(g, sg, io, fx, &mut w, source, mrip, dp, parms)?;
        if best.is_none() || fitness > best_fitness {
            best_fitness = fitness;
            final_euler = euler;
            note_best(g, io, fx, &mut w, dp, parms, best_fitness, "(M) is")?;
            best = Some(w);
        }
    }
    if parms.verbose >= VERBOSE_MODE_HIGH {
        let _ = write!(io.err, "\r                             \r");
    }
    if parms.verbose >= VERBOSE_MODE_MEDIUM {
        let _ = writeln!(
            io.err,
            "      {npatches} patches have been generated - {nintersections} self-intersected"
        );
    }
    let Some(best) = best else {
        let _ = writeln!(
            io.err,
            "PBM : Could Not Increase Euler Number for defect {}",
            parms.defect_number
        );
        return Ok(false);
    };
    if final_euler == 1 {
        fx.s_nbr = 0;
    }
    mrip.mris = best;
    parms.fitness = best_fitness as f32;
    parms.ngeneratedpatches += npatches;
    parms.nselfintersectingpatches += nintersections;
    Ok(true)
}

/// `MRIScorrectPatchTopology(mris, parms)`: the search's bounds from the patch (`max_face` its
/// faces, `nattempts = nint(nattempts_percent * nfaces + 1)`, `nminimal_attempts =
/// nint(minimal_loop_percent * nfaces + nminattempts)`); the patch's normals, triangle properties,
/// original positions, lists ([`tf::init_defect_patch`]) and initial fitness
/// ([`tf::compute_initial_fitness`]); the parameters' fitness -1 and counts 0; with `nloops = (1 -
/// euler) / 2`, `nattempts` at most `2000 / nloops`; then each loop ([`increase_euler`], with
/// `      max face = ...` at `verbose` medium or more); `false` when one fails.
#[allow(clippy::too_many_arguments)]
pub fn correct_patch_topology(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    fx: &mut Fixer,
    mrip: &mut Mrip,
    source: &mut Mris,
    dp: &mut Dp,
    parms: &mut TopoParms,
) -> Result<bool, Fatal> {
    let nfaces = mrip.mris.nfaces;
    parms.max_face = nfaces;
    parms.nattempts = nint(g, parms.nattempts_percent * f64::from(nfaces) + 1.0);
    parms.nminimal_attempts = nint(
        g,
        parms.minimal_loop_percent * f64::from(nfaces) + f64::from(parms.nminattempts),
    );
    mp_slow::compute_normals(g, sg, io, &mut mrip.mris);
    mp_slow::compute_triangle_properties(g, sg, io, &mut mrip.mris);
    positions::save_vertex_positions(g, io, &mut mrip.mris, ORIGINAL_VERTICES)?;
    tf::init_defect_patch(&mut mrip.mris, &mut dp.tp);
    {
        let Mrip {
            mris,
            n_vertices,
            n_faces,
            vtrans_to,
            ftrans_to,
            vtrans_from,
            ..
        } = &mut *mrip;
        let maps = PatchMaps {
            n_vertices: *n_vertices,
            n_faces: *n_faces,
            vtrans_to,
            ftrans_to,
            vtrans_from,
        };
        tf::compute_initial_fitness(
            g,
            sg,
            io,
            mris,
            source,
            &maps,
            dp,
            &mut fx.statics,
            &parms.fit(),
        )?;
    }
    parms.fitness = -1.0;
    parms.ngeneratedpatches = 0;
    parms.nselfintersectingpatches = 0;
    let nloops = (1 - mt::get_euler(&mut mrip.mris, -1)) / 2;
    // FreeSurfer's `2000 / nloops`: the patch's Euler number is odd and not 1, so `nloops` is
    // never 0
    let limit = 2000i32.wrapping_div(nloops);
    parms.nattempts = if limit < parms.nattempts {
        limit
    } else {
        parms.nattempts
    };
    for n in 0..nloops {
        if parms.verbose >= VERBOSE_MODE_MEDIUM {
            let _ = writeln!(
                io.err,
                "      max face = {}({}) - loop = {} ({})  - ntries = [{},{}]",
                parms.max_face,
                mrip.mris.nfaces,
                n + 1,
                nloops,
                parms.nattempts,
                parms.nminimal_attempts
            );
        }
        if !increase_euler(g, sg, io, fx, mrip, source, dp, parms)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `MRIScorrectDefect(mris, defect_number, parms)`: `Correcting Topology of defect <d> with euler
/// number <e> (<loops> loops)` after a line of X's; Euler number 1: `   Nothing to correct for
/// defect <d>!!` and done. Otherwise the defect's statistics and volumes
/// ([`tf::init_defect_parameters`]), its patch ([`mt::extract_mrip`]; none: `false`), the marks
/// cleared and the triangle properties of the surface, the patch's correction
/// ([`correct_patch_topology`]; failed: `PBM : Could not correct topology` and `false`), the patch
/// put back ([`mt::add_mrip`]); with `verbose`, `INITIAL FITNESS :`, `FINAL FITNESS   :` (`%3.5f`)
/// and `# generated patches : <n> (<m> self-intersecting)`.
#[allow(clippy::too_many_arguments)]
pub fn correct_defect(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    fx: &mut Fixer,
    mris: &mut Mris,
    defect_number: i32,
    parms: &mut TopoParms,
) -> Result<bool, Fatal> {
    let euler = mt::get_euler(mris, defect_number);
    let _ = write!(
        io.err,
        "\nXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX\nCorrecting Topology of defect {} with euler number {euler} ({} loops) \n",
        parms.defect_number,
        (1 - euler) / 2
    );
    if euler == 1 {
        let _ = writeln!(
            io.err,
            "   Nothing to correct for defect {}!!",
            parms.defect_number
        );
        return Ok(true);
    }
    let fit = parms.fit();
    let dp = tf::init_defect_parameters(
        g,
        sg,
        io,
        fx.dir,
        mris,
        fx.dl,
        fx.mri,
        Some(fx.mri_wm),
        &mut fx.stats,
        &fit,
        defect_number,
    )?;
    let Some(mut mrip) = mt::extract_mrip(g, sg, io, mris, defect_number)? else {
        return Ok(false);
    };
    // an empty defect has no patch either (both look for the vertices of the defect's number)
    let Some(mut dp) = dp else {
        return Ok(false);
    };
    valcopy::clear_face_marks(mris);
    discrete::clear_marks(mris);
    mp_slow::compute_triangle_properties(g, sg, io, mris);
    if !correct_patch_topology(g, sg, io, fx, &mut mrip, mris, &mut dp, parms)? {
        let _ = writeln!(io.err, "PBM : Could not correct topology");
        return Ok(false);
    }
    mt::add_mrip(g, sg, io, mris, &mut mrip)?;
    if parms.verbose != 0 {
        let _ = writeln!(
            io.err,
            "INITIAL FITNESS :  {} ",
            fmt_f(f64::from(parms.initial_fitness), 3, 5)
        );
        let _ = writeln!(
            io.err,
            "FINAL FITNESS   :  {} ",
            fmt_f(f64::from(parms.fitness), 3, 5)
        );
        let _ = writeln!(
            io.err,
            "# generated patches : {} ({} self-intersecting)",
            parms.ngeneratedpatches, parms.nselfintersectingpatches
        );
    }
    Ok(true)
}
