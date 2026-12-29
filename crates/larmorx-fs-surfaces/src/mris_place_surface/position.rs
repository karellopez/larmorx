// SPDX-License-Identifier: Apache-2.0
//! The movement at one scale: steps towards the targets, shorter when they stop helping (`specs/freesurfer-mris-place-surface.md`
//! §8.4, `specs/mris_place_surface.md` §9.1).

use std::time::Instant;

use larmorx_core::defects::{FS_910, FS_1861, FS_1862};
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::mesh::Order;
use larmorx_fs_surf::patches::Patches;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::filled;

use super::buckets::Buckets;
use super::edges::Edges;
use super::grid::Voxel;
use super::moves::{self, Layout, Tries};
use super::packs::Packs;
use super::points::Points;
use super::pull::{Errors, Field, Other, Rings, Sources, Stand, Terms, errors, pull};
use super::targets::Target;
use super::{refuse, text};

/// The first step's length, and how often it is halved before the scale is done.
const FIRST: f64 = 0.5;
const HALVINGS: i32 = 3;
/// A step that brings the root mean square error down by less than this is followed by shorter ones.
const GAIN: f64 = 0.05;
/// The share by which a step towards places must bring them nearer.
const PLACES: f64 = 1e-4;
/// The same for the sum of the errors, percent.
const TOLERANCE: f64 = 1e-4;

/// The settings FreeSurfer prints which no option of this program changes, after the first line about the weights.
fn settings(side: i32, hops: i32, steps: i32) -> String {
    let mut t = String::new();
    let steps = steps.to_string();
    for (name, value) in [
        ("complete_dist_mat", "0"),
        ("rms", "0"),
        ("smooth_averages", "0"),
        ("remove_neg", "0"),
        ("ico_order", "0"),
        ("which_surface", "0"),
        ("target_radius", "0.000000"),
        ("nfields", "0"),
        ("scale", "0.000000"),
        ("desired_rms_height", "0.000000"),
        ("momentum", "0.000000"),
        ("nbhd_size", "0"),
        ("max_nbrs", "0"),
        ("niterations", &steps),
        ("nsurfaces", "0"),
        ("SURFACES", "3"),
        ("flags", "0 (0)"),
        ("use curv", "0"),
        ("no sulc", "0"),
        ("no rigid align", "0"),
    ] {
        t += &format!("{name} {value}\n");
    }
    t + &format!("mris->nsize {hops}\nmris->hemisphere {side}\nrandomSeed 0\n\n")
}

/// The scale: its number, its smoothing, how often a pull is averaged.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scale {
    pub sigma: f64,
    pub averages: i32,
    /// The most steps.
    pub steps: i32,
    /// The first positioning of all, which tells its settings.
    pub first: bool,
    /// Whether steps towards the targets' places are made shorter when they stop helping.
    pub shorten: bool,
}

/// The line of a step made shorter.
fn tell_halving(p: &mut Process, (now, last): (&Errors, &Errors), times: i32, dt: f64, why: &str) {
    p.put_out(
        format!(
            "rms = {}/{}, sse={}/{}, time step reduction {times} of {HALVINGS} to {}  {why}\n",
            text("%5.4f", now.rms),
            text("%5.4f", last.rms),
            text("%2.1f", now.sum),
            text("%2.1f", last.sum),
            text("%2.3f", dt),
        )
        .as_bytes(),
    );
}

/// What the scales of one surface share.
#[derive(Default)]
pub(crate) struct Held {
    pub skin: Option<Patches>,
    pub layout: Layout,
    pub stood: Stood,
}

/// Where the vertices stood when the surface was last measured as a whole, unless that moved some of them, and which stayed then.
pub(crate) type Stood = Option<(Vec<Four>, Vec<bool>)>;

/// Everything of FreeSurfer's metric properties this program looks at (it never asks for the distances). FreeSurfer computes them again and
/// again; where no vertex has moved since the last time, and none that stayed then is free now (it kept its old normal), they are what they
/// were. Who measures the surface in another way sets `stood` to none.
pub(crate) fn measure_whole(p: &mut Process, s: &mut Shape, stood: &mut Stood) -> Result<(), Stop> {
    let same = stood.as_ref().is_some_and(|(at, still)| {
        *at == s.at
            && still
                .iter()
                .enumerate()
                .all(|(v, was)| !was || s.is_ripped(v))
    });
    if same {
        return Ok(());
    }
    let before = s.at.clone();
    s.measure_but_distances(p)?;
    // (a vertex without a normal is moved: the next time it may have one)
    let still = (0..s.vertices()).map(|v| s.is_ripped(v)).collect();
    *stood = (s.at == before).then_some((before, still));
    Ok(())
}

/// The free vertices' normals and the surface's area where it is now: all that a step needs of FreeSurfer's metric properties.
fn measure(p: &mut Process, s: &mut Shape, skin: Option<&mut Patches>) -> Result<(), Stop> {
    if let Some(skin) = skin {
        let order = skin.arrangement.order.clone();
        let (n, old_of) = (s.vertices(), order.old_of());
        let at = filled(s.threads, n, |v| s.at[old_of[v] as usize]);
        let mut normal = vec![[0f32; 4]; n];
        if let Some(area) = skin.measure(&at, &mut normal, s.threads) {
            let new_of = order.new_of();
            s.normal = filled(s.threads, n, |v| {
                if s.is_ripped(v) {
                    s.normal[v]
                } else {
                    normal[new_of[v] as usize]
                }
            });
            s.totals.area = area;
            return Ok(());
        }
    }
    // (a vertex without a normal, which FreeSurfer moves)
    s.measure_but_distances(p)
}

/// Moves the surface at one scale; `count`: the steps made at the scales before, and with these. Gives the vertices' places at the last pull.
#[allow(clippy::too_many_arguments)]
pub(crate) fn position<T: Voxel>(
    p: &mut Process,
    s: &mut Shape,
    field: &Field<T>,
    terms: &Terms,
    targets: &[Target],
    scale: Scale,
    other: Option<&Other>,
    edges: Option<&(Edges, f32)>,
    refused: &mut [bool],
    made: &mut [Four],
    side: i32,
    count: &mut i32,
    held: &mut Held,
    mut points: Option<&mut Points>,
) -> Result<Vec<Four>, Stop> {
    let started = Instant::now();
    let host = crate::host::word(&p.env);
    let weight = |name: &str, w: f32| {
        if w == 0.0 {
            String::new()
        } else {
            format!(", l_{name}={}", text("%2.3f", w.into()))
        }
    };
    let (shorten, steps) = (i32::from(scale.shorten), scale.steps);
    p.put_out(format!("Entering MRISpositionSurface()\n  max_mm = 0.3\n  MAX_REDUCTIONS = 2, REDUCTION_PCT = 0.5\n  parms->check_tol = {shorten}, niterations = {steps}\n").as_bytes());
    p.put_out(
        format!(
            "tol={}, sigma={}, host=",
            text("%2.1e", TOLERANCE),
            text("%2.1f", scale.sigma)
        )
        .as_bytes(),
    );
    p.put_out(&host);
    p.put_out(
        format!(
            ", nav={}, nbrs={}{}{}{}{}{}{}{}{}{}\nmom=0.00, dt=0.50\n",
            scale.averages,
            s.hops,
            weight("repulse", terms.repulsion),
            weight("surf_repulse", terms.other_repulsion),
            weight("spring", terms.spring),
            weight("tspring", terms.tangential_spring),
            weight("nspring", terms.normal_spring),
            weight("intensity", terms.intensity),
            weight("location", terms.location),
            weight("curv", terms.curvature),
            weight(
                "targetpointset",
                points.as_ref().map_or(0.0, |q| q.weight())
            ),
        )
        .as_bytes(),
    );
    if scale.first {
        p.put_out(settings(side, s.hops, scale.steps).as_bytes());
    }
    // (places that are no numbers would never be done with)
    if s.at.iter().any(|q| q[..3].iter().any(|c| !c.is_finite())) {
        return Err(refuse(p, "a vertex of the surface has no place"));
    }
    measure_whole(p, s, &mut held.stood)?;
    // T:p-measure
    let first_area = s.totals.area;
    let packs = Packs::new(s);
    let rings = (scale.averages > 0).then(|| {
        let order = match &held.skin {
            Some(skin) => skin.arrangement.order.clone(),
            None => Order::new((0..s.vertices() as u32).collect()),
        };
        Rings::new(s, order)
    });
    // T:p-packs
    let mut stand = Stand::default();
    let measured =
        |p: &mut Process, s: &Shape, stand: &mut Stand, points: &mut Option<&mut Points>| {
            let mut e = errors(s, &packs, field, terms, targets, first_area, stand);
            if let Some(points) = points {
                points.map(p, s)?;
                e.sum += points.missed(s);
            }
            Ok::<Errors, Stop>(e)
        };
    let mut last = measured(p, s, &mut stand, &mut points)?;
    let numbers = |e: &Errors| {
        (
            text("%2.1f", f64::from(e.sum as f32)),
            text("%2.3f", f64::from(e.rms as f32)),
        )
    };
    let (sse, rms) = numbers(&last);
    p.put_out(format!("000: dt: 0.0000, sse={sse}, rms={rms}\n").as_bytes());
    // (the other surface does not move)
    let other = other.map(|o| {
        let listed = |v: usize| !s.is_ripped(v);
        (o, Buckets::new(&o.at, 1.0, listed, s.threads))
    });
    let mut dt = FIRST;
    let mut halvings = 0;
    let mut tries = Tries::new(
        field.across,
        p.mode().reproduce(),
        std::mem::take(&mut held.layout),
        s,
    );
    for _ in 0..scale.steps {
        *count += 1;
        // T:other
        if let Some(points) = &mut points {
            points.map(p, s)?;
            points.pull(s, true, made);
        }
        let mut pulls = pull(
            p,
            s,
            &Sources {
                field,
                packs: &packs,
                rings: rings.as_ref(),
                stand: &stand,
                terms,
                targets,
                sigma: scale.sigma,
                first_area,
                other: other.as_ref(),
                refused,
                averages: scale.averages,
                edges,
                step: *count - 1,
                points: points.as_deref(),
            },
        )?;
        // T:pull
        // (a vertex that has become still keeps the last step it made, and its box in the step's order with it: observed on surfaces
        // whose vertices stand close together)
        for (v, (d, made)) in pulls.iter_mut().zip(&*made).enumerate() {
            if s.is_ripped(v) {
                *d = *made;
            }
        }
        tries.begin(s);
        // T:begin
        let (now, used) = loop {
            // T:other
            moves::step(s, &mut tries, &mut pulls, refused, dt as f32);
            // T:moves
            measure(p, s, held.skin.as_mut())?;
            // T:measure
            let now = measured(p, s, &mut stand, &mut points)?;
            // T:errors
            let used = dt;
            if terms.location != 0.0 {
                // (a step towards places is never taken back)
                p.put_out(
                    format!(
                        "#@% {:2} loc cost weight={}, cost = {}\n",
                        *count - 1,
                        text("%g", terms.location.into()),
                        text("%14.12f", now.rms)
                    )
                    .as_bytes(),
                );
                if scale.shorten && (last.rms - now.rms) / last.rms < PLACES {
                    dt *= 0.5;
                    halvings += 1;
                    tell_halving(p, (&now, &last), halvings, dt, "1 0 0");
                }
                break (now, used);
            }
            // (beside a second volume by its share, else by itself)
            let by_share = scale.shorten && (last.rms - now.rms) / last.rms < PLACES;
            let by_rms = !scale.shorten && now.rms > last.rms - GAIN;
            let by_sum = 100.0 * (last.sum - now.sum) / last.sum < TOLERANCE;
            if !by_share && !by_rms && !by_sum {
                break (now, used);
            }
            dt *= 0.5;
            halvings += 1;
            let why = [by_share, by_sum, by_rms].map(i32::from);
            let why = format!("{} {} {}", why[0], why[1], why[2]);
            tell_halving(p, (&now, &last), halvings, dt, &why);
            if now.rms.partial_cmp(&last.rms) != Some(std::cmp::Ordering::Greater) {
                break (now, used);
            }
            p.put_out(b"   RMS increased, rejecting step\n");
            tries.take_back(s);
            measure(p, s, held.skin.as_mut())?;
            if halvings >= HALVINGS {
                break (now, used);
            }
        };
        made.copy_from_slice(&pulls);
        let (sse, rms) = numbers(&now);
        // (no share of an error that is no number: observed on a surface whose vertices all stay)
        let gain = if !last.rms.is_nan() {
            // (of no error at all a number that is none, with x86-64's sign)
            let share = sse::div64(100.0 * (last.rms - now.rms), last.rms);
            format!(" ({}%)", text("%2.3f", share))
        } else {
            String::new()
        };
        p.put_out(
            format!(
                "{:03}: dt: {}, sse={sse}, rms={rms}{gain}\n",
                *count,
                text("%2.4f", used)
            )
            .as_bytes(),
        );
        last = now;
        if halvings >= HALVINGS {
            p.put_out(b"  maximum number of reductions reached, breaking from loop\n");
            break;
        }
    }
    // T:other
    // (the areas too, which the steps did without)
    measure_whole(p, s, &mut held.stood)?;
    // T:p-last
    p.put_out(
        format!(
            "positioning took {} minutes\n",
            text("%2.1f", started.elapsed().as_secs_f64() / 60.0)
        )
        .as_bytes(),
    );
    if stand.beyond {
        let how = if p.mode().reproduce() {
            "nothing found around a vertex farther out than the table of the vertices reaches"
        } else {
            "every vertex's neighbours found"
        };
        p.note(&FS_910, how);
    }
    if tries.is_away() {
        let how = if p.mode().reproduce() {
            "the turns that FreeSurfer loses or gives twice"
        } else {
            "its turn before those of the vertices of no part"
        };
        p.note(&FS_1861, how);
    }
    if tries.is_blind() {
        p.note(
            &FS_1862,
            "a face passed through another that lay where a rejected try had not put it: kept in both modes",
        );
    }
    let (start, layout) = tries.into_start();
    held.layout = layout;
    Ok(start)
}
