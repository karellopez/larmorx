// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-create-signed-distance-volume` (`AlgorithmCreateSignedDistanceVolume`).

use larmorx_core::defects::{Defect, UpstreamDefects, WB_14, WB_15, WB_19, WB_40};
use larmorx_core::parallel::{resolve_threads, with_threads};
use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use super::{Call, Command, Data};
use crate::Error;
use crate::closest::Nearest;
use crate::files::nifti::Header;
use crate::files::surface::SurfaceFile;
use crate::files::volume::VolumeFile;
use crate::heap::TicketHeap;
use crate::maths::{Vec3, add, cross, dot, least, length, most, normalize, scale, sub};
use crate::params::{Kind, Level};
use crate::quick::{Needs, Quick, QuickScratch};
use crate::space::VolumeSpace;
use crate::winding::{Sides, Winding};

pub(super) const COMMAND: Command = Command {
    switch: "-create-signed-distance-volume",
    short: "CREATE SIGNED DISTANCE VOLUME FROM SURFACE",
    level,
    prose: include_str!("../text/create-signed-distance-volume.txt"),
    run,
};

fn level() -> Level {
    let one =
        |kind: Kind, name: &'static str, text: &'static str| Level::new().input(kind, name, text);
    Level::new()
        .input(Kind::Surface, "surface", "the input surface")
        .input(
            Kind::Text,
            "refspace",
            "a volume in the desired output space (dims, spacing, origin)",
        )
        .output(Kind::Volume, "outvol", "the output volume")
        .option(
            "-roi-out",
            "output an roi volume of where the output has a computed value",
            Level::new().output(Kind::Volume, "roi-vol", "the output roi volume"),
        )
        .option(
            "-fill-value",
            "specify a value to put in all voxels that don't get assigned a distance",
            one(Kind::Double, "value", "value to fill with (default 0)"),
        )
        .option(
            "-exact-limit",
            "specify distance for exact output",
            one(Kind::Double, "dist", "distance in mm (default 5)"),
        )
        .option(
            "-approx-limit",
            "specify distance for approximate output",
            one(Kind::Double, "dist", "distance in mm (default 20)"),
        )
        .option(
            "-approx-neighborhood",
            "voxel neighborhood for approximate calculation",
            one(
                Kind::Integer,
                "num",
                "size of neighborhood cube measured from center to face, in voxels (default 2 = \
                 5x5x5)",
            ),
        )
        .option(
            "-winding",
            "winding method for point inside surface test",
            one(
                Kind::Text,
                "method",
                "name of the method (default EVEN_ODD)",
            ),
        )
}

/// What is known of a voxel.
mod mark {
    /// Its exact distance was asked for.
    pub const ASKED: u8 = 1;
    /// It has a value the way outwards may go on from.
    pub const OUTWARDS: u8 = 2;
    /// Its value is final.
    pub const FROZEN: u8 = 4;
    /// It waits in the heap.
    pub const WAITING: u8 = 8;
    /// It has a value the way inwards may go on from.
    pub const INWARDS: u8 = 16;
    /// An exact distance was found.
    pub const EXACT: u8 = OUTWARDS | FROZEN | INWARDS;
}

/// `-approx-limit` and `-approx-neighborhood` when they are not given.
const APPROXIMATE: f32 = 20.0;
const NEIGHBOURHOOD: i32 = 2;

/// The options.
struct Settings {
    fill: f32,
    exact: f32,
    approximate: f32,
    neighbourhood: i32,
    winding: Winding,
}

fn settings(call: &Call<'_, '_>) -> Result<Settings, Error> {
    let number = |switch: &str, name: &str, otherwise: f32| {
        call.args
            .option(switch)
            .map_or(otherwise, |o| o.double(name) as f32)
    };
    let winding = match call.args.option("-winding").map(|o| o.text("method")) {
        None | Some("EVEN_ODD") => Winding::EvenOdd,
        Some("NEGATIVE") => Winding::Negative,
        Some("NONZERO") => Winding::NonZero,
        Some("NORMALS") => Winding::Normals,
        Some(_) => return Err(Error::new("unrecognized winding method")),
    };
    let settings = Settings {
        fill: number("-fill-value", "value", 0.0),
        exact: number("-exact-limit", "dist", 5.0),
        approximate: number("-approx-limit", "dist", APPROXIMATE),
        // (the original keeps the lower 32 bits)
        neighbourhood: call
            .args
            .option("-approx-neighborhood")
            .map_or(NEIGHBOURHOOD, |o| o.integer("num") as i32),
        winding,
    };
    if settings.exact <= 0.0 {
        return Err(Error::new("exact limit must be positive"));
    }
    if settings.neighbourhood < 1 {
        return Err(Error::new("approximate neighborhood must be at least 1"));
    }
    Ok(settings)
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let surface = call.take_surface("surface");
    let reference = call.args.text("refspace").to_owned();
    let dir = &call.env.dir;
    let space = call.with_events(|events| {
        let (header, input) = Header::open(dir, &reference, events)?;
        let mut dims = [1; 3];
        for (d, &given) in dims.iter_mut().zip(&header.dims) {
            *d = given;
        }
        let sform = header.sform(events);
        input.close(events);
        Ok(VolumeSpace::new(dims, sform))
    })?;
    // (a volume too large for the memory is the first thing to fail)
    Vec::<f32>::new()
        .try_reserve_exact(usize::try_from(space.count()).unwrap_or(usize::MAX))
        .map_err(|_| Error::out_of_memory())?;
    let settings = settings(call)?;
    let frame = frame(&settings, &space)?;
    let threads = resolve_threads(call.env.threads);
    let mode = call.env.mode;
    let done = with_threads(threads, || {
        distances(&surface, &space, &settings, mode, frame)
    })
    .map_err(|e| Error::new(e.to_string()))?;
    if done.endless {
        call.log.defect(&WB_19, "");
    }
    let changed = done.defects.iter().map(|&d| (d, done.counts.changed));
    for (defect, count) in changed.chain([
        (&WB_14, done.counts.sideless),
        (&WB_15, done.counts.alone),
        (&WB_40, done.strays.len()),
    ]) {
        if count > 0 {
            let s = if count == 1 { "" } else { "s" };
            call.log.defect(defect, format!("{count} voxel{s}"));
        }
    }
    if call.args.option("-roi-out").is_some() {
        let roi = done
            .marks
            .iter()
            .map(|m| f32::from(u8::from(m & mark::FROZEN != 0)))
            .collect();
        let roi = VolumeFile::new(space.clone(), roi);
        call.set_option_output("-roi-out", "roi-vol", Data::Volume(roi));
    }
    call.set_output("outvol", Data::Volume(VolumeFile::new(space, done.frame)));
    Ok(())
}

/// The distances of a volume's voxels to a surface: exact below `limit`, then along the way from
/// voxel to voxel up to 20 mm, `limit` beyond.
pub(super) fn distances_from(
    surface: &SurfaceFile,
    space: &VolumeSpace,
    limit: f32,
    mode: UpstreamDefects,
) -> Result<Done, Error> {
    let settings = Settings {
        fill: limit,
        exact: limit,
        approximate: APPROXIMATE,
        neighbourhood: NEIGHBOURHOOD,
        winding: Winding::EvenOdd,
    };
    let frame = frame(&settings, space)?;
    Ok(distances(surface, space, &settings, mode, frame))
}

/// The volume before it has distances.
fn frame(settings: &Settings, space: &VolumeSpace) -> Result<Vec<f32>, Error> {
    let count = usize::try_from(space.count()).unwrap_or(usize::MAX);
    let mut frame: Vec<f32> = Vec::new();
    frame
        .try_reserve_exact(count)
        .map_err(|_| Error::out_of_memory())?;
    if settings.approximate > settings.exact && i32::try_from(count).is_err() {
        // (the original's 32-bit place in the volume overflows)
        return Err(Error::new(
            "a volume of more than 2147483647 voxels needs an approximate limit of 0",
        ));
    }
    frame.resize(count, settings.fill);
    Ok(frame)
}

/// The answer: the values, what is known of each voxel, and the count of those that met a defect.
pub(super) struct Done {
    pub frame: Vec<f32>,
    marks: Vec<u8>,
    counts: Counts,
    /// What can have changed a distance (WB-11, WB-25).
    defects: Vec<&'static Defect>,
    /// WB-40: the places, in order, of the voxels no way passed through to which the original leaves
    /// what a step offered them.
    strays: Vec<usize>,
    /// The surface met WB-19.
    pub endless: bool,
}

impl Done {
    /// Whether a voxel met WB-40.
    pub fn is_stray(&self, voxel: u32) -> bool {
        self.strays.binary_search(&(voxel as usize)).is_ok()
    }
}

/// How many voxels met each defect.
#[derive(Clone, Copy, Default)]
struct Counts {
    /// WB-11 or WB-25 changes the distance.
    changed: usize,
    /// WB-14: the normals say nothing.
    sideless: usize,
    /// WB-15: nearest to an edge of one triangle.
    alone: usize,
}

impl Counts {
    fn and(self, other: Counts) -> Counts {
        Counts {
            changed: self.changed + other.changed,
            sideless: self.sideless + other.sideless,
            alone: self.alone + other.alone,
        }
    }
}

/// What a thread keeps between two distances.
#[derive(Default)]
struct Thread {
    mine: QuickScratch,
    other: QuickScratch,
    counts: Counts,
}

/// The surface, ready for distances.
struct Measure<'a> {
    quick: &'a Quick<'a>,
    sides: Sides<'a>,
    needs: Needs,
    /// The other answer to WB-11 and WB-25, where a triangle can have it.
    other: Option<&'a Quick<'a>>,
    fix: bool,
}

impl Measure<'_> {
    /// The signed distance of a point below the limit, and the nearest point.
    #[inline(always)]
    fn at(
        &self,
        space: &VolumeSpace,
        voxel: [i64; 3],
        limit: f32,
        thread: &mut Thread,
    ) -> Option<(f32, Nearest)> {
        let p = space.to_space(voxel);
        let found = self
            .quick
            .search(p, Some(limit), self.needs, &mut thread.mine);
        if let Some(other) = self.other
            && self
                .quick
                .depends_on_collapsed(p, found.map_or(limit, |f| f.0))
        {
            self.compare(p, voxel, limit, &found, other, thread);
        }
        let (d, nearest) = found?;
        let (mut side, alone) = self.sides.sign(p, voxel, &nearest, &mut thread.mine.exact);
        thread.counts.alone += usize::from(alone);
        if side == 0 {
            thread.counts.sideless += 1;
            if self.fix {
                side = 1;
            }
        }
        Some((d * side as f32, nearest))
    }

    /// Counts a voxel whose value WB-11 or WB-25 changes.
    #[cold]
    fn compare(
        &self,
        p: Vec3,
        voxel: [i64; 3],
        limit: f32,
        found: &Option<(f32, Nearest)>,
        other: &Quick<'_>,
        thread: &mut Thread,
    ) {
        let theirs = other.search(p, Some(limit), self.needs, &mut thread.other);
        let [a, b] = [found, &theirs].map(|f| {
            f.as_ref().map(|(d, nearest)| {
                let (side, _) = self.sides.sign(p, voxel, nearest, &mut thread.mine.exact);
                (d * side as f32).to_bits()
            })
        });
        thread.counts.changed += usize::from(a != b);
    }
}

/// The axes of the grid and what a ball around a point needs of it.
struct Axes {
    steps: [Vec3; 3],
    /// Of length 1, at right angles to the other two steps and along their own.
    across: [Vec3; 3],
}

impl Axes {
    fn new(space: &VolumeSpace) -> Axes {
        let [i, j, k, _] = space.sform.columns();
        let along = |a: Vec3, step: Vec3| {
            let a = normalize(a).0;
            if dot(a, step) < 0.0 { a.map(|v| -v) } else { a }
        };
        Axes {
            steps: [i, j, k],
            across: [
                along(cross(j, k), i),
                along(cross(i, k), j),
                along(cross(i, j), k),
            ],
        }
    }
}

/// The longest edge of the triangles (`getNodesSpacingStatistics`: neither infinite nor NaN).
fn longest_edge(surface: &SurfaceFile) -> f32 {
    let points = surface.coordinates().as_chunks::<3>().0;
    let at = |v: i32| points[v as usize];
    let mut longest = 0.0;
    for &[a, b, c] in surface.triangles() {
        for (v, w) in [(a, b), (b, c), (c, a)] {
            let d = length(sub(at(v), at(w)));
            if d.is_finite() && d > longest {
                longest = d;
            }
        }
    }
    longest
}

fn distances(
    surface: &SurfaceFile,
    space: &VolumeSpace,
    settings: &Settings,
    mode: UpstreamDefects,
    mut frame: Vec<f32>,
) -> Done {
    let (points, triangles) = (surface.coordinates(), surface.triangle_list());
    let axes = Axes::new(space);
    let sizes = axes.steps.map(length);
    let smallest = least(least(sizes[0], sizes[1]), sizes[2]);
    let exact = settings.exact;
    // a ball's worth more than is needed around each vertex: the surface between them is then
    // nearly always inside
    let reach = exact + 1.0 * smallest;
    let vertices = surface.vertices();
    let [a, b, c] = [0, 1, 2].map(|i| dot(axes.across[i], axes.steps[i]));
    let balls = vertices as f32 * reach * reach * reach / a / b / c;
    let [ni, nj, nk] = space.dims.map(|d| d as f64);
    let by_balls = 2.9 * ni * nj * nk > f64::from(balls);

    let quick = Quick::new(points, triangles, mode);
    let other = quick.other(points, triangles);
    let mut sides = Sides::new(quick.closest(), vertices, settings.winding);
    sides.look_along(space);
    let measure = Measure {
        sides,
        needs: if settings.winding == Winding::Normals {
            Needs::Point
        } else {
            Needs::Distance
        },
        quick: &quick,
        other: other.as_ref(),
        fix: mode.fix(),
    };
    let mut marks = vec![0u8; frame.len()];
    let mut list = Vec::new();
    let mut counts;
    if by_balls {
        mark_balls(points, space, &axes, reach, &mut marks);
        // beyond the exact limit, exact distances are used where they are known
        let limit = if exact < settings.approximate {
            settings.approximate
        } else {
            exact
        };
        let exactly = Exactly {
            space,
            measure: &measure,
            limit,
            screen: None,
        };
        counts = exactly.everywhere(&mut frame, &mut marks, true);
        listed(&marks, mark::ASKED, &mut list);
        let more = exactly.fill_gaps(exact, &mut frame, &mut marks, &mut list);
        counts = counts.and(more);
    } else {
        // the distance from a triangle's middle to its vertices bounds how far the nearest vertex
        // is: only voxels near one are looked at, unless the edges are too long for that to help
        let middle = longest_edge(surface) / 3.0f32.sqrt();
        let near = (exact * exact + middle * middle).sqrt();
        let screen = (near < 2.0 * exact).then_some(near);
        let exactly = Exactly {
            space,
            measure: &measure,
            limit: exact,
            screen,
        };
        counts = exactly.everywhere(&mut frame, &mut marks, false);
        listed(&marks, u8::MAX, &mut list);
    }
    let mut strays = Vec::new();
    if settings.approximate > exact {
        let mut way = Way {
            space,
            steps: steps(space, &axes, settings.neighbourhood),
            around: settings.neighbourhood.into(),
            limit: settings.approximate,
            frame: &mut frame,
            marks: &mut marks,
        };
        way.go(&list, mark::OUTWARDS);
        // inwards: the same way for the negative values, which become positive for it
        way.turn();
        way.go(&list, mark::INWARDS);
        way.turn();
        strays = settle(&mut frame, &marks, settings.fill, mode);
    }
    Done {
        frame,
        marks,
        counts,
        defects: quick.defects(),
        strays,
        endless: quick.closest().is_endless(),
    }
}

/// The voxels without a final distance whose value is not the one for them: a step longer than one to
/// a neighbour offered it, and no way came by. Corrected, they get theirs (WB-40).
fn settle(frame: &mut [f32], marks: &[u8], fill: f32, mode: UpstreamDefects) -> Vec<usize> {
    const VALUED: u8 = mark::OUTWARDS | mark::INWARDS;
    let mut strays = Vec::new();
    for (at, (v, m)) in frame.iter_mut().zip(marks).enumerate() {
        if m & mark::FROZEN == 0 && m & VALUED != 0 && v.to_bits() != fill.to_bits() {
            strays.push(at);
            if mode.fix() {
                *v = fill;
            }
        }
    }
    strays
}

/// The places of the voxels that have a mark, in the data's order.
fn listed(marks: &[u8], which: u8, list: &mut Vec<usize>) {
    list.extend(
        marks
            .iter()
            .enumerate()
            .filter(|(_, m)| **m & which != 0)
            .map(|(at, _)| at),
    );
}

// ---- the exact distances -----------------------------------------------------------------------

/// How many rows of voxels a thread takes at a time.
const ROWS: usize = 16;
/// How many voxels of a row are looked at together before each one.
const RUN: usize = 8;

/// The exact distances of voxels.
struct Exactly<'a> {
    space: &'a VolumeSpace,
    measure: &'a Measure<'a>,
    limit: f32,
    /// A distance counts only where a vertex is this near.
    screen: Option<f32>,
}

/// Some rows of voxels, from the row `first` (counted over all slices).
struct RowsOf<'a, 'b> {
    exactly: &'a Exactly<'a>,
    first: usize,
    frame: &'b mut [f32],
    marks: &'b mut [u8],
    asked_only: bool,
    thread: &'b mut Thread,
}

impl Kernel for RowsOf<'_, '_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let RowsOf {
            exactly,
            first,
            frame,
            marks,
            asked_only,
            thread,
        } = self;
        let space = exactly.space;
        let width = space.dims[0] as usize;
        for (r, (frame, marks)) in frame
            .chunks_mut(width)
            .zip(marks.chunks_mut(width))
            .enumerate()
        {
            let row = (first + r) as i64;
            let (j, k) = (row % space.dims[1], row / space.dims[1]);
            for start in (0..width).step_by(RUN) {
                let end = (start + RUN).min(width);
                if asked_only {
                    if marks[start..end].iter().all(|m| m & mark::ASKED == 0) {
                        continue;
                    }
                } else if exactly.is_far([start as i64, j, k], [end as i64 - 1, j, k], thread) {
                    continue;
                }
                for i in start..end {
                    if asked_only && marks[i] & mark::ASKED == 0 {
                        continue;
                    }
                    let voxel = [i as i64, j, k];
                    if let Some((d, nearest)) =
                        exactly.measure.at(space, voxel, exactly.limit, thread)
                        && exactly.counts(space.to_space(voxel), &nearest)
                    {
                        frame[i] = d;
                        marks[i] |= mark::ASKED | mark::EXACT;
                    }
                }
            }
        }
    }
}

impl Exactly<'_> {
    /// The distances of every voxel, or of those already asked for.
    fn everywhere(&self, frame: &mut [f32], marks: &mut [u8], asked_only: bool) -> Counts {
        let size = self.space.dims[0] as usize * ROWS;
        frame
            .par_chunks_mut(size)
            .zip(marks.par_chunks_mut(size))
            .enumerate()
            .map_init(Thread::default, |thread, (n, (frame, marks))| {
                thread.counts = Counts::default();
                wide::run(RowsOf {
                    exactly: self,
                    first: n * ROWS,
                    frame,
                    marks,
                    asked_only,
                    thread,
                });
                thread.counts
            })
            .reduce(Counts::default, Counts::and)
    }

    /// Whether every voxel between two is certainly beyond the limit.
    #[inline(always)]
    fn is_far(&self, from: [i64; 3], to: [i64; 3], thread: &mut Thread) -> bool {
        let (a, b) = (self.space.to_space(from), self.space.to_space(to));
        let middle = add(a, b).map(|v| v * 0.5);
        let around = self.limit + length(sub(b, a)) * 0.5;
        let rounding = middle.iter().fold(0.0f32, |m, v| m.max(v.abs())) * 1e-5;
        !self
            .measure
            .quick
            .may_reach(middle, around * 1.0001 + rounding, &mut thread.mine)
    }

    /// Whether a vertex is near enough for the distance to count: one of the nearest triangle's,
    /// but for rounding.
    #[inline(always)]
    fn counts(&self, p: Vec3, nearest: &Nearest) -> bool {
        let Some(near) = self.screen else {
            return true;
        };
        let within = |v: Vec3| {
            let away = sub(v, p);
            dot(away, away) <= near * near
        };
        let closest = self.measure.quick.closest();
        closest.corners(nearest.triangle).into_iter().any(within)
            || closest.vertices().iter().any(|&v| within(v))
    }

    /// The exact distances of voxels beside those within the exact limit that were not asked for:
    /// a triangle can come near where no vertex does. One beyond the limit ends it.
    fn fill_gaps(
        &self,
        exact: f32,
        frame: &mut [f32],
        marks: &mut [u8],
        list: &mut Vec<usize>,
    ) -> Counts {
        let mut thread = Thread::default();
        let mut more = Vec::new();
        let (first, mut at) = (list.len(), 0);
        while at < first + more.len() {
            let voxel = if at < first {
                list[at]
            } else {
                more[at - first]
            };
            at += 1;
            if marks[voxel] & mark::EXACT == 0 || frame[voxel].abs() > exact {
                continue;
            }
            let here = self.space.voxel(voxel);
            for step in FACES {
                let v = [here[0] + step[0], here[1] + step[1], here[2] + step[2]];
                if !self.space.holds(v) {
                    continue;
                }
                let place = self.space.index(v);
                if marks[place] & mark::ASKED != 0 {
                    continue;
                }
                marks[place] |= mark::ASKED;
                if let Some((d, _)) = self.measure.at(self.space, v, self.limit, &mut thread) {
                    frame[place] = d;
                    marks[place] |= mark::EXACT;
                    list.push(place);
                    if d.abs() <= exact {
                        more.push(place);
                    }
                }
            }
        }
        thread.counts
    }
}

/// The voxels that share a face with one.
const FACES: [[i64; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// How many slices a thread marks at a time.
const SLAB: usize = 8;

/// Marks the voxels within `reach` of a vertex.
fn mark_balls(points: &[f32], space: &VolumeSpace, axes: &Axes, reach: f32, marks: &mut [u8]) {
    let points = points.as_chunks::<3>().0;
    let boxes: Vec<[[i32; 2]; 3]> = points
        .par_iter()
        .map(|&p| {
            std::array::from_fn(|i| {
                let away = scale(axes.across[i], reach);
                let low = space.to_index(sub(p, away))[i].ceil();
                let high = space.to_index(add(p, away))[i].floor() as i64 + 1;
                let most = space.dims[i];
                [
                    (low as i64).clamp(0, most) as i32,
                    high.clamp(0, most) as i32,
                ]
            })
        })
        .collect();
    let slabs = (space.dims[2] as usize).div_ceil(SLAB);
    let mut lists = vec![Vec::new(); slabs];
    for (v, [i, j, k]) in boxes.iter().enumerate() {
        if i[0] < i[1] && j[0] < j[1] && k[0] < k[1] {
            let reached = k[0] as usize / SLAB..=(k[1] as usize - 1) / SLAB;
            lists[reached].iter_mut().for_each(|l| l.push(v as u32));
        }
    }
    let width = space.dims[0] as usize;
    let along: [Vec<f32>; 3] =
        std::array::from_fn(|r| (0..width).map(|i| i as f32 * space.sform.0[r][0]).collect());
    let within = largest_square(reach);
    let slice = width * space.dims[1] as usize;
    marks
        .par_chunks_mut(slice * SLAB)
        .zip(&lists)
        .enumerate()
        .for_each(|(slab, (marks, list))| {
            wide::run(Balls {
                points,
                boxes: &boxes,
                list,
                space,
                along: &along,
                within,
                first: (slab * SLAB) as i32,
                marks,
            });
        });
}

/// The largest number whose square root is not above `v`.
fn largest_square(v: f32) -> f32 {
    let mut s = v * v;
    while s.sqrt() > v {
        s = s.next_down();
    }
    while s.next_up().sqrt() <= v && s < s.next_up() {
        s = s.next_up();
    }
    s
}

/// The balls around some vertices in some slices from `first` on.
struct Balls<'a> {
    points: &'a [Vec3],
    boxes: &'a [[[i32; 2]; 3]],
    list: &'a [u32],
    space: &'a VolumeSpace,
    /// The first index's part of each coordinate.
    along: &'a [Vec<f32>; 3],
    within: f32,
    first: i32,
    marks: &'a mut [u8],
}

impl Kernel for Balls<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let m = &self.space.sform.0;
        let width = self.space.dims[0] as usize;
        let slice = width * self.space.dims[1] as usize;
        let last = self.first + (self.marks.len() / slice) as i32;
        for &v in self.list {
            let p = self.points[v as usize];
            let [i, j, k] = self.boxes[v as usize];
            let (from, to) = (i[0] as usize, i[1] as usize);
            let along: [&[f32]; 3] = std::array::from_fn(|r| &self.along[r][from..to]);
            for k in k[0].max(self.first)..k[1].min(last) {
                for j in j[0]..j[1] {
                    let at = (k - self.first) as usize * slice + j as usize * width;
                    let marks = &mut self.marks[at + from..at + to];
                    let part = |r: usize| (j as f32 * m[r][1], k as f32 * m[r][2], m[r][3], p[r]);
                    let (x, y, z) = (part(0), part(1), part(2));
                    let away = |a: f32, (b, c, d, p): (f32, f32, f32, f32)| a + b + c + d - p;
                    for (((mark, &a), &b), &c) in
                        marks.iter_mut().zip(along[0]).zip(along[1]).zip(along[2])
                    {
                        let (dx, dy, dz) = (away(a, x), away(b, y), away(c, z));
                        *mark |= u8::from(dx * dx + dy * dy + dz * dz <= self.within);
                    }
                }
            }
        }
    }
}

// ---- the approximate distances -----------------------------------------------------------------

/// A step between two voxels.
#[derive(Clone, Copy)]
struct Step {
    voxels: [i64; 3],
    /// In the data.
    places: isize,
    length: f32,
    /// Whether it may add a voxel to the heap: a step to a face's neighbour, or one no longer.
    adds: bool,
}

/// The steps of the neighbourhood, the shortest one in each direction.
fn steps(space: &VolumeSpace, axes: &Axes, around: i32) -> Vec<Step> {
    let common = |mut a: i32, mut b: i32| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let sizes = axes.steps.map(length);
    let largest = most(most(sizes[0], sizes[1]), sizes[2]) * 1.01;
    let mut out = Vec::new();
    for i in -around..=around {
        for j in -around..=around {
            for k in -around..=around {
                if common(common(i.abs(), j.abs()), k.abs()) != 1 {
                    continue;
                }
                let away = add(
                    add(
                        scale(axes.steps[0], i as f32),
                        scale(axes.steps[1], j as f32),
                    ),
                    scale(axes.steps[2], k as f32),
                );
                let voxels = [i, j, k].map(i64::from);
                let [ni, nj, _] = space.dims;
                let length = length(away);
                out.push(Step {
                    voxels,
                    places: (voxels[0] + ni * (voxels[1] + nj * voxels[2])) as isize,
                    length,
                    adds: length <= largest,
                });
            }
        }
    }
    out
}

/// Dijkstra's way from the exact distances outwards.
struct Way<'a> {
    space: &'a VolumeSpace,
    steps: Vec<Step>,
    around: i64,
    limit: f32,
    frame: &'a mut [f32],
    marks: &'a mut [u8],
}

impl Way<'_> {
    /// Turns the values' signs.
    fn turn(&mut self) {
        self.frame
            .par_iter_mut()
            .with_min_len(1 << 16)
            .for_each(|v| *v = -*v);
    }

    /// Whether every step from a voxel stays inside.
    #[inline(always)]
    fn is_inside(&self, v: [i64; 3]) -> bool {
        (0..3).all(|i| v[i] >= self.around && v[i] < self.space.dims[i] - self.around)
    }

    /// Goes from the voxels of `list` that have a value of this way (`valued`) and are positive.
    fn go(&mut self, list: &[usize], valued: u8) {
        let mut heap = TicketHeap::default();
        for &from in list {
            if self.marks[from] & valued == 0 {
                continue;
            }
            let here = self.space.voxel(from);
            let value = self.frame[from];
            let inside = self.is_inside(here);
            for step in &self.steps {
                let [i, j, k] = step.voxels;
                if !(inside || self.space.holds([here[0] + i, here[1] + j, here[2] + k])) {
                    continue;
                }
                let to = from.wrapping_add_signed(step.places);
                let m = &mut self.marks[to];
                let there = value + step.length;
                if *m & mark::FROZEN == 0
                    && there.abs() <= self.limit
                    && (*m & valued == 0 || there < self.frame[to])
                {
                    *m |= valued;
                    self.frame[to] = there;
                }
            }
            if value > 0.0
                && FACES.iter().any(|f| {
                    let v = [here[0] + f[0], here[1] + f[1], here[2] + f[2]];
                    self.space.holds(v) && self.marks[self.space.index(v)] & mark::ASKED == 0
                })
            {
                heap.push(from as u32, value);
            }
        }
        let mut tickets = vec![0u32; self.frame.len()];
        while let Some((value, from)) = heap.pop() {
            let from = from as usize;
            self.marks[from] = (self.marks[from] | mark::FROZEN) & !mark::WAITING;
            let here = self.space.voxel(from);
            let inside = self.is_inside(here);
            for step in &self.steps {
                let [i, j, k] = step.voxels;
                if !(inside || self.space.holds([here[0] + i, here[1] + j, here[2] + k])) {
                    continue;
                }
                let to = from.wrapping_add_signed(step.places);
                let m = &mut self.marks[to];
                if *m & mark::FROZEN != 0 {
                    continue;
                }
                let there = value + step.length;
                if there.abs() <= self.limit && (*m & valued == 0 || self.frame[to] > there) {
                    *m |= valued;
                    self.frame[to] = there;
                    if *m & mark::WAITING != 0 {
                        heap.change(tickets[to], there);
                    }
                }
                if step.adds && *m & mark::WAITING == 0 && *m & valued != 0 {
                    tickets[to] = heap.push(to as u32, self.frame[to]);
                    *m |= mark::WAITING;
                }
            }
        }
    }
}
