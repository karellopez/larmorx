// SPDX-License-Identifier: Apache-2.0
//! Each defect's best patch looked for and built into the corrected surface (`specs/mris_fix_topology.md` §4 steps 5 to 7, §4d step 4,
//! §4f).

use larmorx_core::defects::{FS_1561, FS_1569, FS_1570, FS_1572, FS_2207, FS_2209, FS_2400};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::set;
use larmorx_fs_surf::{Shape, Surface};

use super::bench::{Bench, Test};
use super::corrected::{Corrected, Places};
use super::defects::Defect;
use super::distance::Volume;
use super::draws::Draws;
use super::fitness::{Judge, Room};
use super::grid::Image;
use super::learn::Learnt;
use super::moves::{Flat, Pull, tell_flat};
use super::options::{Options, Search as How, text};
use super::save::Saver;
use super::search::{Best, Limits, Run, Search, Site};
use super::{greedy, statistics, table};

/// What every defect's correction needs.
pub(crate) struct Work<'a> {
    pub o: &'a Options,
    /// The search in use: the options', or the random one the environment asks for.
    pub how: How,
    pub given: &'a Surface,
    pub shape: &'a Shape,
    pub all: &'a [Defect],
    pub learnt: &'a Learnt,
    pub image: &'a Image,
}

/// Every defect corrected, one after the other: each on the surface with the patches before it. Nothing where the program ends with one
/// defect (`-correct_defect`).
pub(crate) fn correct(p: &mut Process, w: &Work) -> Result<(Corrected, Run), Stop> {
    let (o, s, l) = (w.o, w.shape, w.learnt);
    let sphere = s.positions(set::CANONICAL).into_owned();
    let at = Places {
        original: &l.original,
        sphere: &sphere,
        current: &l.before,
        normal: &l.normal,
    };
    let is_greedy = w.how == How::Greedy;
    let mut c = Corrected::new(&s.mesh, w.all, &l.inside, &at, is_greedy);
    drop(sphere);
    // (the vertices are counted anew with the first defect's vertex that is used again: observed)
    if is_greedy && c.near.len() < c.given && !w.all.iter().any(|d| d.kept.contains(&true)) {
        p.note(
            &FS_2400,
            "vertices of defects that keep none, at the coordinates' origin",
        );
        if p.mode().reproduce() {
            c.fill_up();
        }
    }
    let mut run = Run::new(o);
    let plain = p.env.get("FREESURFER_intersectDefectEdges_old").is_some();
    for (i, d) in w.all.iter().enumerate() {
        if o.only >= 0 && i as i32 != o.only {
            continue;
        }
        let (n, hull, first) = (d.vertices.len(), d.hull.len(), d.vertices[0]);
        p.put_err(
            format!("CORRECTING DEFECT {i} (vertices={n}, convex hull={hull}, v0={first})\n")
                .as_bytes(),
        );
        let list = table::vertices(d);
        let kept = list.len() - d.border.len();
        let edges = table::edges(
            &s.mesh,
            &c,
            &list,
            &l.original,
            &l.intensities,
            w.image,
            s.threads,
        );
        let here = |v: &u32| c.place_of[*v as usize];
        let list: Vec<u32> = list.iter().map(here).collect();
        // (a hull may hold another defect's vertices, which need not be there)
        let hull: Vec<u32> = d.hull.iter().map(here).filter(|&v| v != u32::MAX).collect();
        if is_greedy {
            greedy::take_edges(&mut c, &list, kept, &hull, &edges);
        } else {
            let limits = Limits::new(p, o, edges.len());
            let test = Test {
                plain,
                by_kinds: o.variable,
                list: o.edge_table && w.how == How::Genetic,
            };
            if test.list && edges.len() > 50_000 {
                let n = edges.len();
                for i in (0..n).step_by(25_000) {
                    p.put_err(format!("{i} of {n} edges processed\n").as_bytes());
                }
            }
            let b = Bench::new(&c, &list, kept, &hull, edges, test, s.threads);
            patch(p, w, &mut c, &mut run, (i, d), &b, limits)?;
            let [v, f, e] = c.counts();
            let (x, t) = (v - e + f, 3 + i as i64 - w.all.len() as i64);
            p.put_err(format!("After retessellation of defect {i} (v0={first}), euler #={x} ({v},{e},{f}) : difference with theory ({t}) = {} \n", t - x).as_bytes());
        }
        p.flush();
        if o.only >= 0 {
            return Err(one_defect(p));
        }
    }
    if is_greedy {
        for d in w.all {
            let list: Vec<u32> = table::vertices(d)
                .iter()
                .map(|v| c.place_of[*v as usize])
                .collect();
            greedy::close(&mut c, &list);
        }
    }
    Ok((c, run))
}

/// The end after `-correct_defect`'s defect: FreeSurfer's lines, and the status of a call that did what it was asked.
fn one_defect(p: &mut Process) -> Stop {
    p.note(&FS_2209, "-correct_defect: the status of a run that worked");
    let t = b"TERMINATING PROGRAM AFTER CORRECTED DEFECT\n";
    let _ = p.error_exit(codes::BAD_PARM, t);
    Stop::Exit(if p.mode().reproduce() { 252 } else { 0 })
}

/// The weights the environment gives, from the first defect searched on (§4b step 1).
fn weigh(p: &mut Process, how: How, weights: &mut [f64; 4]) {
    for (name, k) in [("qcurv", 2), ("curv", 1), ("mri", 0), ("unmri", 3)] {
        let set = format!("FS_{}", name.to_uppercase());
        let Some(v) = p.env.get(&set).map(atof) else {
            continue;
        };
        weights[k] = f64::from(v as f32);
        p.note(&FS_1561, "a weight's message with the value in use");
        let shown = if p.mode().reproduce() { 1.0 } else { v };
        let t = format!("setting {name} = {}\n", text("%2.3f", shown));
        if how == How::Random {
            p.put_out(t.as_bytes());
        } else {
            p.put_err(t.as_bytes());
        }
    }
}

/// One defect's patch looked for and built in.
fn patch(
    p: &mut Process,
    w: &Work,
    c: &mut Corrected,
    run: &mut Run,
    (i, d): (usize, &Defect),
    b: &Bench,
    limits: Limits,
) -> Result<(), Stop> {
    let (o, s, l) = (w.o, w.shape, w.learnt);
    let around = statistics::around(
        p,
        &d.hull,
        &l.inside,
        |v| s.rings.within(v as usize, 2),
        &l.intensities,
        l.spread.logs,
    )?;
    let mut in_order = b.edges.len() > 200_000;
    let mut last_best = None;
    if w.how == How::Genetic {
        if o.patches < 0 {
            p.note(&FS_1570, "a negative number of patches refused");
            let t = b"mris_fix_topology: -patches needs a number of 0 or more\n";
            p.error_exit(codes::BAD_PARM, t)?;
            return Err(Stop::Exit(1));
        }
        if o.patches > 1000 {
            p.note(&FS_1569, "more than 1,000 patches a generation");
        }
        in_order = o.patches == 0;
        if let Some(n) = p.env.get("FS_DEBUG_PATCH").map(atoi) {
            in_order |= n != run.searched;
            if n == run.searched
                && let Some(n) = p.env.get("FS_DEBUG_PATCH_N").map(atoi)
            {
                p.put_err(format!("terminating after {n}th best tessellation\n").as_bytes());
                last_best = Some(n);
            }
        }
    }
    if run.searched == 0 && !in_order {
        weigh(p, w.how, &mut run.weights);
    }
    let volume = if run.weights[3] > f64::from(f32::EPSILON) && !in_order {
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_2207,
            if reproduce {
                "a face's obtuse corners weighed as right ones"
            } else {
                "a face's obtuse corners weighed by their own angles (FreeSurfer: as right ones)"
            },
        );
        let v = Volume::new(c, b, w.image, &around, o.resolution, reproduce, s.threads);
        Some(v)
    } else {
        None
    };
    if let Some(v) = volume.as_ref().filter(|_| o.verbose == 4) {
        let [x, y, z] = v.size();
        let t = format!(
            "      defect volume : {x} by {y} by {z} (scale = {})\n",
            o.resolution
        );
        p.put_err(t.as_bytes());
    }
    let judge = Judge {
        image: w.image,
        spread: &l.spread,
        pull: Pull {
            smooth: o.smooth,
            fit: o.fit,
            curvatures: l.spread.curvatures,
            middle: (around.means[0] + around.means[1]) / 2.0,
            glibc: super::GLIBC,
        },
        weights: run.weights,
        volume: volume.as_ref().filter(|v| !v.is_small()),
    };
    let mut room = Room::new(p, b, judge.volume);
    if in_order {
        let best = Best::plain(b.edges.len(), b.kept);
        room.patch.make(b, &best.order, &best.gone);
        room.patch.trouble.check(p, &mut run.curious)?;
        room.lay.settle(b, &room.patch, &judge.pull, judge.image);
        tell_flat(p, b, &room.lay.flat);
        c.build(b, &room.patch, &room.lay);
        run.searched += 1;
        return Ok(());
    }
    if run.searched == 0
        && volume.is_some()
        && p.env
            .get("FREESURFER_SUPPRESS_using_computeDefectContext")
            .is_some()
    {
        p.put_err(b"Suppressing using computeDefectContext\n");
    }
    run.searched += 1;
    if run.draws.is_none() {
        run.draws = Some(Draws::new(p)?);
    }
    let best = {
        let saver = match &o.save {
            Some((folder, n)) if *n < 0 || *n == i as i32 => Some(Saver {
                folder,
                defect: i,
                given: w.given,
                c,
                all: w.all,
                tell: o.verbose == 2,
            }),
            _ => None,
        };
        if let (Some(s), Some(v)) = (&saver, &volume) {
            s.volumes(p, v)?;
        }
        let places: Vec<u32> = (0..d.kept.len() as u32)
            .filter(|&k| d.kept[k as usize])
            .collect();
        let own: Vec<usize> = places
            .iter()
            .map(|&k| d.vertices[k as usize] as usize)
            .collect();
        let site = Site {
            b,
            judge: &judge,
            saver: saver.as_ref(),
            places,
            whole: d.vertices.len(),
            limits,
            last_best,
        };
        let search = Search::new(p, run, o, site, s.threads);
        let best = if w.how == How::Genetic {
            search.run(i)?
        } else {
            if o.generations < 0 {
                p.note(&FS_1572, "a random search without a number of patches");
                if p.mode().reproduce() {
                    let n = d.vertices.len();
                    p.put_err(format!("0 (out of {n}) vertices were eliminated from retessellated patch\nbest patch # is 0 - total number of generated patches {}\n", o.generations).as_bytes());
                    return Err(Stop::Exit(139));
                }
                let t = b"mris_fix_topology: the random search needs a number of patches (-random <n>)\n";
                p.error_exit(codes::BAD_PARM, t)?;
                return Err(Stop::Exit(1));
            }
            search.shuffle(o.generations)?
        };
        if let Some(s) = &saver {
            let mut map = vec![0f32; s.given.mesh.vertices()];
            for (&v, &kept) in d.vertices.iter().zip(&d.kept) {
                map[v as usize] = f32::from(u8::from(!kept));
            }
            for (k, &by) in best.gone_by.iter().enumerate() {
                map[own[k]] = by.into();
            }
            s.eliminated(p, &map)?;
            map.fill(0.0);
            for (k, &m) in best.moved.iter().enumerate() {
                if best.gone_by[k] == 0 {
                    map[own[k]] = m;
                }
            }
            s.fitness(p, &map)?;
        }
        best
    };
    // the best made once more, for good (one that hangs on those before it may come out otherwise)
    room.lay.memory.clone_from(&best.memory);
    let last = judge.score(&mut room, b, &best.order, &best.gone)?;
    if last.whole.to_bits() != best.fitness.to_bits() {
        let [a, b] = [last.whole, best.fitness].map(|v| text("%f", v));
        p.put_err(format!("Warning - incorrect dp selected!!!!({a} >= {b} ) \n").as_bytes());
    }
    tell_flat(p, b, &room.lay.flat);
    super::search::tell_last(p, o, &room, &best, &last, run);
    run.eliminated += best.gone.iter().filter(|g| **g).count();
    // (made, smoothed and fitted once more: the same lines about its normals)
    let is_normal = |(_, what): &(u32, Flat)| matches!(what, Flat::Normal(_));
    room.lay.flat.retain(is_normal);
    tell_flat(p, b, &room.lay.flat);
    c.build(b, &room.patch, &room.lay);
    if o.verbose == 4 && !best.story.is_empty() {
        p.put_err(best.story.as_bytes());
        if o.count_crossings {
            let (n, of) = (room.crossing_faces(), room.patch.faces.len());
            let t = format!("              NUMBER OF INTERSECTING FACES: {n} (out of {of}) \n");
            p.put_err(t.as_bytes());
        }
    }
    Ok(())
}
