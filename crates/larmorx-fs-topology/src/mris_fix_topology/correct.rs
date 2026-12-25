// SPDX-License-Identifier: Apache-2.0
//! Each defect's best patch looked for and built into the corrected surface (`specs/mris_fix_topology.md` §4 steps 5 to 7, §4d step 4).

use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::set;
use larmorx_fs_surf::{Shape, Surface};

use super::bench::Bench;
use super::corrected::Corrected;
use super::defects::Defect;
use super::distance::Volume;
use super::fitness::{Judge, Room};
use super::grid::Image;
use super::learn::Learnt;
use super::moves::Pull;
use super::options::Options;
use super::save::Saver;
use super::search::{Run, Search};
use super::{statistics, table};

/// Every defect corrected, one after the other: each on the surface with the patches before it.
pub(crate) fn correct(
    p: &mut Process,
    o: &Options,
    given: &Surface,
    s: &Shape,
    all: &[Defect],
    l: &Learnt,
    image: &Image,
) -> Result<(Corrected, Run), Stop> {
    let sphere = s.positions(set::CANONICAL).into_owned();
    let mesh = &s.mesh;
    let mut c = Corrected::new(mesh, all, &l.inside, &l.original, &sphere, &l.before);
    drop(sphere);
    let mut run = Run::new(p)?;
    let mut curious = false;
    for (i, d) in all.iter().enumerate() {
        if o.only >= 0 && i as i32 != o.only {
            continue;
        }
        let (n, hull, first) = (d.vertices.len(), d.hull.len(), d.vertices[0]);
        p.put_err(
            format!("CORRECTING DEFECT {i} (vertices={n}, convex hull={hull}, v0={first})\n")
                .as_bytes(),
        );
        let around = statistics::around(
            p,
            &d.hull,
            &l.inside,
            |v| s.rings.within(v as usize, 2),
            &l.intensities,
            l.spread.logs,
        )?;
        let list = table::vertices(d);
        let kept = list.len() - d.border.len();
        let edges = table::edges(
            mesh,
            &c,
            &list,
            &l.original,
            &l.intensities,
            image,
            s.threads,
        );
        let here = |v: &u32| c.place_of[*v as usize];
        let list: Vec<u32> = list.iter().map(here).collect();
        let hull: Vec<u32> = d.hull.iter().map(here).collect();
        let b = Bench::new(&c, &list, kept, &hull, edges, s.threads);
        if b.curious && !curious {
            curious = true;
            p.put_out(b"Large defect found - not a problem, but a curiousity\n");
        }
        let volume = if o.weights[3] > f64::from(f32::EPSILON) {
            Volume::new(p, &c, &b, image, &around, o.resolution, s.threads)
        } else {
            None
        };
        let judge = Judge {
            image,
            spread: &l.spread,
            pull: Pull {
                smooth: o.smooth,
                fit: o.fit,
                curvatures: l.spread.curvatures,
                middle: (around.means[0] + around.means[1]) / 2.0,
                glibc: p.mode().reproduce(),
            },
            weights: o.weights,
            volume: volume.as_ref(),
        };
        let saver = match &o.save {
            Some((folder, n)) if *n < 0 || *n == i as i32 => Some(Saver {
                folder,
                defect: i,
                given,
                c: &c,
            }),
            _ => None,
        };
        if let (Some(s), Some(v)) = (&saver, &volume) {
            s.volumes(p, v)?;
        }
        let places = (0..d.kept.len() as u32)
            .filter(|&k| d.kept[k as usize])
            .collect();
        let best = Search::new(
            p,
            &mut run,
            o,
            &b,
            &judge,
            saver.as_ref(),
            places,
            s.threads,
        )
        .run(i)?;
        if let Some(s) = &saver {
            let mut map = vec![0f32; mesh.vertices()];
            let places = d.vertices.iter().zip(&d.kept).filter(|(_, k)| **k);
            for (((&v, _), &m), &gone) in places.zip(&best.moved).zip(&best.gone) {
                if !gone {
                    map[v as usize] = m;
                }
            }
            s.fitness(p, &map)?;
        }
        // the best made once more, for good
        let mut room = Room::new(p, &b, volume.as_ref());
        let last = judge.score(&mut room, &b, &best.order, &best.gone)?;
        super::search::tell_last(p, o, &room, &best, &last, &run);
        run.eliminated += best.gone.iter().filter(|g| **g).count();
        c.build(&b, &room.patch, &room.lay.at);
        let [v, f, e] = c.counts();
        let (x, t) = (v - e + f, 3 + i as i64 - all.len() as i64);
        p.put_err(format!("After retessellation of defect {i} (v0={first}), euler #={x} ({v},{e},{f}) : difference with theory ({t}) = {} \n", t - x).as_bytes());
        p.flush();
        if o.only >= 0 {
            p.error_exit(
                codes::BAD_PARM,
                b"TERMINATING PROGRAM AFTER CORRECTED DEFECT\n \n",
            )?;
            return Err(Stop::Exit(252));
        }
    }
    Ok((c, run))
}
