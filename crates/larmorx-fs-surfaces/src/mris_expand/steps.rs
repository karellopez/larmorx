// SPDX-License-Identifier: Apache-2.0
//! The way to the targets (`specs/mris_expand.md` §4): rounds with ever fewer averages of the pull, each of the same number of steps.

use larmorx_core::defects::{FS_1861, FS_2059, FS_2060, FS_2068};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::areas::AreaWeights;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::spacing::Spacer;
use larmorx_fs_surf::threads::{each, pieces};

use super::aim::aim;
use super::hold::Holds;
use super::options::{Call, Options, refused};
use super::push::{draw_to_farthest, push};
use super::watch;
use super::{Share, icosahedron, numbered, save, snapshot, write_targets};
use crate::mris_curvature::text;
use crate::mris_place_surface::moves::{self, Layout, Rule, Tries};
use crate::mris_place_surface::pull::towards;

/// The longest way towards a target that counts in a step's pull, mm.
const PULL: f64 = 0.25;
/// The longest move of a vertex in a step, mm.
const LONGEST: f64 = 0.1f32 as f64;
/// How far a vertex is thought to come in a step of length 1, mm.
const STEP: f64 = 0.1;

/// The rounds, the steps of each, and the springs' weight in all of them.
struct Plan {
    rounds: i32,
    steps: i32,
    spring: f32,
}

/// FreeSurfer's count of rounds and steps for `n` surfaces.
fn plan(p: &mut Process, o: &Options, distance: f32) -> Result<Plan, Stop> {
    let [most, least] = o.averages.map(f64::from);
    let w = &o.weights;
    let mut rounds = cut(most.log2() - (least + 1.0).log2() + 2.0);
    let mut spring = w.spring * (least as f32 / most as f32).sqrt();
    if o.averages == [0, 0] {
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_2060,
            if reproduce {
                "FreeSurfer's count of rounds"
            } else {
                "one round"
            },
        );
        if !reproduce {
            (rounds, spring) = (1, w.spring);
        }
    }
    let n = o.surfaces as f32;
    let way = f64::from(2.0 * distance.abs());
    let by = if o.share {
        f64::from(n)
    } else {
        f64::from(w.location * rounds as f32 * n)
    };
    let steps = p.nint(way / (by * o.dt * STEP));
    if steps == i32::MAX {
        return Err(refused(
            p,
            "steps of no length never arrive: -t or -location is 0",
        ));
    }
    Ok(Plan {
        rounds,
        steps,
        spring,
    })
}

/// A whole number as x86-64 cuts one.
fn cut(v: f64) -> i32 {
    if v > -2_147_483_649.0 && v < 2_147_483_648.0 {
        v as i32
    } else {
        i32::MIN
    }
}

/// A surface on its way.
struct Way<'a> {
    o: &'a Options,
    target: Vec<Four>,
    spring: f32,
    tries: Tries,
    refused: Vec<bool>,
    start: Vec<Four>,
    holds: Option<Holds>,
    /// The width of the table's voxels in this step, mm.
    wide: f32,
    /// What measures the spacing alone, when a step looks at nothing else (sMRIPrep's call): at no normal, at no area.
    spacer: Option<Spacer>,
}

impl Way<'_> {
    fn pull(&self, p: &mut Process, s: &Shape, averages: i32) -> Result<Vec<Four>, Stop> {
        let w = &self.o.weights;
        let mut d = vec![[0f32; 4]; s.vertices()];
        if w.location != 0.0 {
            each(s.threads, pieces(&mut d, 4096), |(first, to)| {
                for (k, d) in to.iter_mut().enumerate() {
                    let v = first + k;
                    if !s.is_ripped(v) {
                        let t = &self.target[v];
                        *d = towards(&s.at[v], &[t[0], t[1], t[2]], w.location.into(), PULL);
                        // (a held vertex's stronger pull is worked out from the pull itself, rounded twice)
                        let by = self.holds.as_ref().map_or(1.0, |h| h.by[v]);
                        if by != 1.0 {
                            *d = d.map(|c| (f64::from(c) * by) as f32);
                        }
                    }
                }
            });
        }
        if w.location != 0.0 {
            let by = watch::watched(p, d.len()).zip(self.holds.as_ref());
            let by = by.map_or(1.0, |(v, h)| h.by[v]);
            watch::tell_location(p, s, &self.target, &d, by);
        }
        let spring: f64 = self.spring.into();
        s.springs(&mut d, spring);
        if spring != 0.0 {
            watch::tell_term(p, s, "spring term:         ", |d| s.springs(d, spring));
        }
        let convexity: f64 = w.convexity.into();
        s.push_hollows(&mut d, convexity);
        if convexity != 0.0 {
            watch::tell_term(p, s, "convexity term: ", |d| s.push_hollows(d, convexity));
        }
        let normalized: f64 = w.normalized_spring.into();
        s.normalized_springs(&mut d, normalized);
        if normalized != 0.0 {
            watch::tell_term(p, s, "spring norm term: ", |d| {
                s.normalized_springs(d, normalized);
            });
        }
        s.normal_springs(&mut d, w.normal_spring.into());
        push(p, s, &mut d, w.push.into(), self.wide);
        s.curvature_term(p, &mut d, w.curvature.into())?;
        watch::tell_curvature(p, s, w.curvature)?;
        let longest: f64 = w.longest_spring.into();
        draw_to_farthest(s, &mut d, longest);
        if longest != 0.0 {
            watch::tell_term(p, s, "spring max term:     ", |d| {
                draw_to_farthest(s, d, longest);
            });
        }
        s.tangential_springs(&mut d, w.tangential_spring.into());
        let angle = AreaWeights {
            area: 0.0,
            parallel: 0.0,
            angle: w.angle,
            nonlinear: 0.0,
            sharpness: 0.0,
        };
        s.pull_to_areas(p, &mut d, &angle);
        let before = watch::along_normal(p, s, &d);
        s.average_steps(&mut d, averages);
        watch::tell_averages(p, s, &d, before, averages);
        Ok(d)
    }

    fn step(&mut self, p: &mut Process, s: &mut Shape, averages: i32) -> Result<(), Stop> {
        // T:x-other
        self.wide = if let Some(spacer) = &self.spacer {
            spacer.measure(p, s)?
        } else {
            s.measure(p)?;
            s.spacing()
        } as f32;
        if let Some(h) = &mut self.holds {
            h.look(p, s, &self.start, &mut self.target);
        }
        // T:x-measure
        let mut d = self.pull(p, s, averages)?;
        // T:x-pull
        self.tries.rule = Rule {
            longest: LONGEST,
            voxel: self.wide,
        };
        self.tries.begin(s);
        moves::step(
            s,
            &mut self.tries,
            &mut d,
            &mut self.refused,
            self.o.dt as f32,
        );
        // T:moves
        if self.o.weights.longest_spring != 0.0
            && let Some(h) = &mut self.holds
        {
            h.release();
        }
        Ok(())
    }
}

/// The places a share of the way to the outer points; a vertex whose point is its own place is left out from here on.
fn part_way(
    s: &mut Shape,
    start: &[Four],
    outer: &[Four],
    share: impl Fn(Option<&f32>, f64) -> f64,
    shares: Option<&[f32]>,
) -> Vec<Four> {
    let mut target = start.to_vec();
    for (v, to) in target
        .iter_mut()
        .enumerate()
        .filter(|(v, _)| !s.is_ripped(*v))
        .collect::<Vec<_>>()
    {
        let (o, p) = (start[v].map(f64::from), outer[v].map(f64::from));
        let d = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
        let long = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if long < f64::from(f32::EPSILON) {
            s.rip(v);
            continue;
        }
        let far = share(shares.map(|s| &s[v]), long);
        for k in 0..3 {
            to[k] = (o[k] + far * (d[k] / long)) as f32;
        }
    }
    target
}

/// `-a`: the positions averaged.
fn smooth(p: &mut Process, s: &mut Shape, passes: i32) {
    p.put_out(format!("smoothing vertex locations {passes} times\n").as_bytes());
    s.average_positions(passes);
}

/// `MRISexpandSurface`: the surface moved to where it should be, in one go or by way of several, each written then.
pub(super) fn expand(
    p: &mut Process,
    o: &Options,
    surface: &mut Surface,
    s: &mut Shape,
    share: Option<Share>,
    call: &Call,
) -> Result<(), Stop> {
    let (distance, output) = (call.distance, call.output);
    let shared = share.as_ref().is_some_and(|s| s.shares.is_some());
    let mut share = share;
    p.put_out(
        // (FreeSurfer tells where in its memory the shares lie)
        format!(
            "MRISexpandSurface, use_thick {}, mri_dtrans {}\n",
            if o.own { -1 } else { i32::from(o.share) },
            if shared { "1000" } else { "0" }
        )
        .as_bytes(),
    );
    if o.share {
        icosahedron(p)?;
    }
    let several = o.surfaces > 1;
    if several && o.smoothing > 0 {
        if share.is_none() {
            if p.mode().reproduce() {
                p.note(&FS_2068, "refused: FreeSurfer's program does not end");
                return Err(refused(
                    p,
                    "-n and -a with a distance in mm: FreeSurfer smooths positions it never read, and does not end",
                ));
            }
            p.note(&FS_2068, "the surface given smoothed");
        }
        smooth(p, s, o.smoothing);
        if let Some(share) = &mut share {
            let white = std::mem::replace(&mut s.at, std::mem::take(&mut share.pial));
            s.average_positions(o.smoothing);
            share.pial = std::mem::replace(&mut s.at, white);
            s.place(s.at.clone());
        }
    }
    let start = s.at.clone();
    if several {
        let file = numbered(surface, output, 0);
        save(p, surface, s, &file)?;
    }
    let mut outer = Vec::new();
    let mut shares = None;
    let thickness = share.as_ref().and_then(|s| s.thickness);
    if let Some(mut share) = share {
        // (the shares of a map are for `-tmap`; after a `-thickness` behind it nobody takes them)
        shares = share.shares.filter(|_| o.own);
        // T:x-begin
        let pial = &mut share.pial;
        aim(p, s, share.sphere, pial, share.wide, share.radius)?;
        // T:x-aim
        outer = share.pial;
        // every vertex takes part from here on, those without a thickness too; those outside the label stay where they are
        if share.outside.is_some() {
            let how = if p.mode().reproduce() {
                share.outside = None;
                // (the vertices of the faces that were out are a border from then on, where no spring pulls)
                s.mark_border_of_left_out();
                s.release_faces();
                "the vertices outside the label move too"
            } else {
                "the vertices outside the label stay where they are"
            };
            p.note(&FS_2059, how);
        }
        s.leave_out(share.outside);
        // (the angles to keep are the surface's own from here on, whatever `-o` named: with a share `-angle` changes nothing)
        s.original_angle.clone_from(&s.angle);
    }
    watch::tell_way(p, s.vertices(), distance, thickness);
    let plan = plan(p, o, distance)?;
    p.put_out(format!("nrounds = {}\n", plan.rounds).as_bytes());
    let across =
        f64::from(surface.geometry.xsize + surface.geometry.ysize + surface.geometry.zsize);
    let mut way = Way {
        o,
        target: Vec::new(),
        spring: plan.spring,
        tries: Tries::default(),
        refused: vec![false; s.vertices()],
        start,
        holds: None,
        wide: 1.0,
        spacer: None,
    };
    let mut layout = Layout::default();
    // (FreeSurfer's count of steps goes on from one surface to the next, less the steps of the rounds planned: not all of them come)
    let mut done = 0i64;
    // (the snapshots' own does not go back)
    let mut made = 0i64;
    let all = i64::from(plan.rounds) * i64::from(plan.steps);
    for k in 1..=o.surfaces {
        way.target = if o.share {
            // (the surface's number times the share is a number of single precision)
            let far = |v: Option<&f32>, long: f64| {
                let share = k as f32 * v.copied().unwrap_or(distance);
                f64::from(share) * long / f64::from(o.surfaces)
            };
            part_way(s, &way.start, &outer, far, shares.as_deref())
        } else {
            let to = |(q, n): (&Four, &Four)| {
                [
                    q[0] + n[0] * distance,
                    q[1] + n[1] * distance,
                    q[2] + n[2] * distance,
                    0.0,
                ]
            };
            way.start.iter().zip(&s.normal).map(to).collect()
        };
        let lean = o.share && plan.spring == 0.0 && o.weights.only_location();
        way.spacer = if lean { Spacer::new(s) } else { None };
        way.tries = Tries::new(across, p.mode().reproduce(), layout, s);
        if o.snapshots.is_some() {
            if k == 1 {
                snapshot(p, surface, s, output, 0)?;
            }
            write_targets(p, surface, s, &way.target, output, k - 1)?;
        }
        watch::tell_target(p, &way.target);
        let mut averages = o.averages[0];
        while averages >= o.averages[1] {
            p.put_out(format!("***************** integrating with averages = {averages}, niter = {}, l_spring = {} ***********************\n", plan.steps, text("%2.3f", plan.spring.into())).as_bytes());
            for _ in 0..plan.steps {
                done += 1;
                let end = if p.gdiag_no >= 0 { "\n" } else { "" };
                p.put_out(format!("\rstep {done} of {all}     {end}").as_bytes());
                if let (0, Some(i)) = (made, &o.intensity) {
                    way.holds = Holds::new(p, i, surface)?;
                }
                way.step(p, s, averages)?;
                made += 1;
                if o.snapshots
                    .is_some_and(|n| n > 0 && made % i64::from(n) == 0)
                {
                    snapshot(p, surface, s, output, made)?;
                }
            }
            if averages == 0 {
                break;
            }
            averages /= 2;
        }
        done -= all;
        p.put_out(b"\n");
        if way.tries.is_away() {
            let how = if p.mode().reproduce() {
                "the turns that FreeSurfer loses or gives twice"
            } else {
                "its turn before those of the vertices of no part"
            };
            p.note(&FS_1861, how);
        }
        layout = std::mem::take(&mut way.tries).into_start().1;
        if o.smoothing > 0 {
            smooth(p, s, o.smoothing);
        }
        if several {
            let file = numbered(surface, output, k);
            save(p, surface, s, &file)?;
        }
    }
    Ok(())
}
