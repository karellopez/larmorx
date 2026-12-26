// SPDX-License-Identifier: Apache-2.0
//! The pial surface's targets on a second contrast, a T2 or a FLAIR volume (`specs/freesurfer-mris-place-surface.md` §9,
//! `specs/mris_place_surface.md` §10.4): where the way from the white surface to the vertex leaves what cortex looks like nearby, or
//! where the way on outwards does.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use larmorx_core::defects::{FS_1874, FS_1875, FS_2254};
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::maths::{Output, Returned};
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::{Mri, Region, types};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

use super::grid::{Grid, Way};
use super::inside::{self, Distances};
use super::spread;
use super::still::tissue;
use super::targets::Target;
use super::{refuse, text};

/// What the second volume shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Contrast {
    T2 = 1,
    Flair = 2,
}

/// The intensities of the cortex and of what lies outside it: the darkest inside, the brightest inside, the darkest outside, the brightest
/// outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Range {
    pub inside: [f64; 2],
    pub outside: [f64; 2],
}

impl Contrast {
    /// The limits when none are given.
    pub fn range(self) -> Range {
        match self {
            Contrast::T2 => Range {
                inside: [110.0, 300.0],
                outside: [130.0, 300.0],
            },
            Contrast::Flair => Range {
                inside: [50.0, 200.0],
                outside: [10.0, 50.0],
            },
        }
    }
}

/// How far out of the vertex the end of the cortex is looked for, and by which steps, mm.
const FARTHEST: f64 = 3.0;
const STEP: f64 = 0.1;
/// Half the side of the cube the cortex's intensities are taken from, mm.
const AROUND: f64 = 7.0;
/// The shares of the histogram's highest count at which the ranges end: the darkest and brightest inside, both outside.
const T2_DARK: f64 = 0.1;
const FLAIR_DARK: f64 = 0.01;
const BRIGHT: f64 = 0.01;
const OUTSIDE: f64 = 0.5;
/// The farthest FreeSurfer's maps of distances say, voxels. The searches ask for a few millimetres, and a map's near numbers do not
/// depend on how far it goes: larmorx's go as far as they are asked, and say when that was not enough.
const MOST: f32 = 100.0;
/// How far the maps of the two sides' cortex go at first.
const NEAR: f32 = 20.0;
/// How far beyond the farthest question the map of a surface goes, voxels: a surface drawn in voxels lies within two of its place.
const SPARE: f64 = 4.0;

/// The second volume and what is looked at beside it.
pub(crate) struct Second {
    pub contrast: Contrast,
    pub range: Range,
    volume: Mri,
    grid: Grid<f32>,
    way: Way,
    /// The segmentation, for a T2 without the cortex's voxels that are dark there, and its grid.
    labels: Mri,
    seen: Grid<f32>,
    /// The cortex's voxels taken out.
    changed: usize,
    /// The vertices that had a target of their own once.
    found: Vec<bool>,
    /// Where the vertices began.
    first: Vec<Four>,
    /// The distances to the white surface, and to the two sides' cortex with how far they go: the same at every scale.
    to_white: Option<Distances>,
    cortex: Option<([Distances; 2], f32)>,
}

/// What a vertex's surroundings say of the limits: `None` where they say nothing.
#[derive(Clone, Copy, Debug, Default)]
struct Said {
    dark_inside: f64,
    bright_inside: Option<f64>,
    dark_outside: f64,
    bright_outside: Option<f64>,
    /// The cortex's mean and spread.
    mean: f64,
    spread: f64,
}

/// A vertex's limits.
#[derive(Clone, Copy, Debug)]
struct Limits {
    inside: [f64; 2],
    outside: [f64; 2],
    mean: f64,
    spread: f64,
}

/// Where a search ended.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// The vertex stands on the white surface.
    Itself,
    Inside([f32; 3]),
    Outside([f32; 3]),
    None,
}

fn dimensions(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

impl Second {
    #[allow(clippy::too_many_arguments)]
    /// `brain`: the intensity volume with the bright voxels as they were; `volume`: the second one; `first`: where the vertices began.
    pub fn new(
        p: &mut Process,
        contrast: Contrast,
        range: Range,
        volume: Mri,
        labels: Option<&Mri>,
        brain: &Mri,
        first: &[Four],
        surface: &VolGeom,
    ) -> Result<Second, Stop> {
        // (FreeSurfer crashes or reads outside the volumes)
        let known = matches!(volume.kind, types::UCHAR | types::SHORT | types::FLOAT);
        let wrong = match labels {
            None => Some("--mmvol needs a segmentation (--seg)"),
            Some(l)
                if dimensions(l) != dimensions(&volume) || dimensions(l) != dimensions(brain) =>
            {
                Some("--mmvol needs volumes of one size")
            }
            _ if !known => Some("--mmvol needs a volume of bytes, short integers or real numbers"),
            _ => None,
        };
        let (Some(labels), None) = (labels, wrong) else {
            p.note(&FS_1875, "refused");
            return Err(refuse(p, wrong.unwrap_or_default()));
        };
        let mut labels = labels.clone();
        let mut changed = 0;
        if contrast == Contrast::T2 {
            let [nx, ny, nz] = dimensions(&labels);
            for z in 0..nz {
                for y in 0..ny {
                    for x in 0..nx {
                        let l = p.mri_get_vox_val(&labels, x, y, z, 0, 0)? as i32;
                        if !matches!(l, 3 | 42) {
                            continue;
                        }
                        let first = f64::from(p.mri_get_vox_val(brain, x, y, z, 0, 0)?);
                        let second = f64::from(p.mri_get_vox_val(&volume, x, y, z, 0, 0)?);
                        if 1.1 * first > second {
                            p.mri_set_vox_val(&mut labels, x, y, z, 0, 0.0, 0)?;
                            changed += 1;
                        }
                    }
                }
            }
        }
        Ok(Second {
            contrast,
            range,
            grid: Grid::new(p, &volume, |v| v)?,
            way: Way::new(p, surface, &volume)?,
            seen: Grid::new(p, &labels, |v| v)?,
            volume,
            labels,
            changed,
            found: vec![false; first.len()],
            first: first.to_vec(),
            to_white: None,
            cortex: None,
        })
    }

    /// The limits a histogram of the cortex around a vertex gives.
    fn said(&self, p: &mut Process, h: Histogram, near_cerebellum: bool) -> Result<Said, Stop> {
        let mut h = h;
        let Returned::New(mut h) = p.histo_smooth(&mut h, Output::New, 4.0)? else {
            return Err(Stop::Exit(1));
        };
        let mut said = Said::default();
        if self.contrast == Contrast::T2 {
            (said.mean, said.spread) = spread::robust_fit(p, &h, 0.2)?;
            if h.bin_size.is_nan() || h.bin_size <= 0.0 {
                h.bin_size = 1.0;
            }
        }
        let peak = p.histo_find_highest_peak_in_region(&h, 0, h.nbins);
        let highest = usize::try_from(peak).ok();
        let bin = |b: usize| f64::from(h.bins[b]);
        let below = |share: f64| {
            let peak = highest?;
            let least = f64::from(h.counts[peak]) * share;
            (0..peak)
                .rev()
                .find(|&b| f64::from(h.counts[b]) < least)
                .map(bin)
        };
        let above = |share: f64| {
            let peak = highest?;
            let least = f64::from(h.counts[peak]) * share;
            (peak + 1..h.nbins.max(0) as usize)
                .find(|&b| f64::from(h.counts[b]) < least)
                .map(bin)
        };
        let lesser = |a: f64, b: f64| if a > b { b } else { a };
        let greater = |a: f64, b: f64| if a < b { b } else { a };
        let r = &self.range;
        match self.contrast {
            Contrast::T2 => {
                let (mean, spread) = (said.mean, said.spread);
                let (dark, darker) = (below(T2_DARK), below(OUTSIDE));
                if dark.is_none() || darker.is_none() {
                    p.note(&FS_1874, "0, the number before the list");
                }
                said.bright_inside =
                    above(BRIGHT).map(|v| lesser(greater(v, mean + 2.0 * spread), r.inside[1]));
                said.dark_inside = greater(lesser(dark.unwrap_or(0.0), mean - spread), r.inside[0]);
                said.bright_outside = above(OUTSIDE).map(|v| lesser(v, r.outside[1]));
                said.dark_outside = lesser(darker.unwrap_or(0.0), r.outside[0]);
            }
            Contrast::Flair => {
                let more = if near_cerebellum { 20.0 } else { 0.0 };
                let (inside, outside) = (r.inside[0] + more, r.outside[0] + more);
                said.dark_inside = below(FLAIR_DARK).map_or(inside, |v| greater(v, inside));
                said.dark_outside = below(OUTSIDE).map_or(outside, |v| greater(v, outside));
            }
        }
        Ok(said)
    }

    /// The cortex's intensities in the cube around a vertex.
    fn around(&self, p: &mut Process, at: [f64; 3], half: i32) -> Result<(Histogram, bool), Stop> {
        let q = self.way.of(at);
        let c = q.map(|c| (if c < 0.0 { c - 0.5 } else { c + 0.5 }) as i32);
        let region = Region {
            x: c[0] - half,
            y: c[1] - half,
            z: c[2] - half,
            dx: 2 * half + 1,
            dy: 2 * half + 1,
            dz: 2 * half + 1,
        };
        let (volume, labels) = ((&self.volume, &self.grid), (&self.labels, &self.seen));
        let h = spread::histogram(p, volume, labels, &region)?;
        let mut near = false;
        if self.contrast == Contrast::Flair {
            let c = q.map(|c| c as i64);
            let size = self.seen.size;
            near = (0..343).any(|i| {
                let at: [usize; 3] = std::array::from_fn(|k| {
                    let d = [i % 7, i / 7 % 7, i / 49][k] - 3;
                    (c[k] + d).clamp(0, size[k] as i64 - 1) as usize
                });
                let i = (at[2] * size[1] + at[1]) * size[0] + at[0];
                matches!(self.seen.voxels[i] as i32, 8 | 47)
            });
        }
        Ok((h, near))
    }

    /// The maps of the distances to the left cortex and to the right one, at least as far as `most`.
    fn measure_cortex(
        &mut self,
        p: &mut Process,
        surface: &VolGeom,
        most: f32,
    ) -> Result<(), Stop> {
        if self.cortex.as_ref().is_some_and(|(_, far)| *far >= most) {
            return Ok(());
        }
        let left = inside::from_label(p, surface, &mut self.labels, 3, most)?;
        let right = inside::from_label(p, surface, &mut self.labels, 42, most)?;
        self.cortex = Some(([left, right], most));
        Ok(())
    }

    /// The targets of one scale: each free vertex's place on the way outwards, itself where none is found. `side`: the hemisphere.
    #[allow(clippy::too_many_arguments)]
    pub fn find(
        &mut self,
        p: &mut Process,
        s: &mut Shape,
        white: &[Four],
        side: i32,
        surface: &VolGeom,
        voxel: f64,
        targets: &mut [Target],
    ) -> Result<(), Stop> {
        let started = Instant::now();
        let minutes = || text("%g", started.elapsed().as_secs_f64() / 60.0);
        let n = s.vertices();
        let c = self.contrast as i32;
        let g = &self.volume.geom;
        let mean = (f64::from(g.xsize) + f64::from(g.ysize) + f64::from(g.zsize)) / 3.0;
        let half = p.nint(AROUND / mean);
        let step = STEP.min(voxel / 2.0);
        let [a, b] = self.range.inside.map(|v| text("%g", v));
        let [d, e] = self.range.outside.map(|v| text("%g", v));
        let dark = if self.contrast == Contrast::T2 {
            T2_DARK
        } else {
            FLAIR_DARK
        };
        p.put_out(
            format!(
                "Computing pial target locations using multimodal ({c})\nstarting MRIScomputePialTargetLocationsMultiModal()\nmax_outward_dist = 3, sample_dist = {}, pix_size = {}, whalf = {half}\nT2_min_inside = {a}, T2_max_inside {b}, T2_min_outside = {d}, T2_max_outside {e}\ninside_peak_pct = {}, 0.01, outside_peak_pct = 0.5, 0.5\nwm_weight = 3, nlabels=0, contrast_type={c}\n",
                text("%g", step),
                text("%g", mean),
                text("%g", dark)
            )
            .as_bytes(),
        );
        if self.contrast == Contrast::T2 {
            p.put_out(format!("Changed {} aseg cortex voxels to 0\n", self.changed).as_bytes());
        }
        p.put_out(format!("Creating lowres distance volumes t={}\n", minutes()).as_bytes());
        self.measure_cortex(p, surface, NEAR)?;
        p.put_out(format!("Creating white distance volumes t={}\n", minutes()).as_bytes());
        let margin = p.nint(30.0 / voxel);
        let resolution = voxel / 2.0;
        let limit = |reach: f64| ((reach / resolution + SPARE).ceil() as f32).min(MOST);
        if self.to_white.is_none() {
            let mut other = Shape::bare(s.mesh.clone(), white.to_vec());
            other.threads = s.threads;
            other.measure(p)?;
            // (asked: whether it is above 1.2 mm at most)
            let most = limit(voxel.max(1.2) + 1.0);
            self.to_white = Some(inside::of_surface(
                p, surface, &other, resolution, margin, most,
            )?);
        } else {
            // (what FreeSurfer says when it makes the same map again)
            let size = self.to_white.as_ref().map_or([0; 3], |w| w.grid.size);
            inside::tell_box(p, size.map(|n| n as i32 - 2 * margin));
        }
        p.put_out(format!("Creating pial distance volumes t={}\n", minutes()).as_bytes());
        let here = s.at.clone();
        s.average_positions(2);
        s.measure(p)?;
        // (asked: at most as far from a vertex as the search goes, and a vertex from its own smoothed place)
        let moved = |(a, b): (&Four, &Four)| {
            let d: [f64; 3] = std::array::from_fn(|k| f64::from(a[k] - b[k]));
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        };
        let farthest = s.at.iter().zip(&here).map(moved).fold(0.0, f64::max);
        let most = limit(FARTHEST + farthest);
        let to_pial = inside::of_surface(p, surface, s, resolution, margin, most)?;
        // (the normals of the smoothed surface, at the places of the surface itself)
        s.at = here;
        let normal = s.normal.clone();
        let [a, b] = self.range.inside.map(|v| text("%2.1f", v));
        let [d, e] = self.range.outside.map(|v| text("%2.1f", v));
        p.put_out(
            format!(
                "locating cortical regions not in interior range [{a} --> {b}], and not in exterior range [{d} --> {e}]\nt = {}\nStarting loop over {n} vertices\n",
                minutes()
            )
            .as_bytes(),
        );
        for v in (0..n).step_by(20_000) {
            p.put_out(format!("   vno = {v}, t = {}\n", minutes()).as_bytes());
        }
        // each vertex's surroundings by themselves, then what a vertex says nothing of from the one before it
        let mut said = vec![Said::default(); n];
        let failed = Mutex::new(None);
        let met = Mutex::new(Vec::new());
        let (env, mode) = (p.env.clone(), p.mode());
        each(s.threads, pieces(&mut said, 256), |(first, said)| {
            let mut p = Process::silent(env.clone(), mode);
            for (i, to) in said.iter_mut().enumerate() {
                let v = first + i;
                if s.is_ripped(v) {
                    continue;
                }
                let at = [s.at[v][0], s.at[v][1], s.at[v][2]].map(f64::from);
                let got = self.around(&mut p, at, half);
                match got.and_then(|(h, near)| self.said(&mut p, h, near)) {
                    Ok(v) => *to = v,
                    Err(stop) => {
                        if let Ok(mut f) = failed.lock() {
                            *f = Some(stop);
                        }
                    }
                }
            }
            if let Ok(mut met) = met.lock() {
                met.extend(p.take_notices().into_vec());
            }
        });
        for n in met.into_inner().unwrap_or_default() {
            p.note(n.defect, n.detail);
        }
        if let Some(stop) = failed.into_inner().ok().flatten() {
            return Err(stop);
        }
        let mut limits = Limits {
            inside: self.range.inside,
            outside: self.range.outside,
            mean: 0.0,
            spread: 0.0,
        };
        let limits: Vec<Limits> = (said.iter().enumerate())
            .map(|(v, said)| {
                if !s.is_ripped(v) {
                    limits.inside = [
                        said.dark_inside,
                        said.bright_inside.unwrap_or(limits.inside[1]),
                    ];
                    limits.outside = [
                        said.dark_outside,
                        said.bright_outside.unwrap_or(limits.outside[1]),
                    ];
                    (limits.mean, limits.spread) = (said.mean, said.spread);
                }
                limits
            })
            .collect();
        drop(said);
        let mut ends = vec![End::None; n];
        loop {
            let (Some(to_white), Some((cortex, most))) = (&self.to_white, &self.cortex) else {
                return Err(Stop::Exit(1));
            };
            let look = Look {
                second: self,
                to_white,
                to_pial: &to_pial,
                cortex: [&cortex[side as usize & 1], &cortex[1 - (side as usize & 1)]],
                far: f64::from(*most) * voxel - 2.0,
                short: AtomicBool::new(false),
                past: AtomicBool::new(false),
                exact: p.mode().reproduce(),
                side,
                step,
                voxel,
            };
            each(s.threads, pieces(&mut ends, 256), |(first, ends)| {
                for (i, end) in ends.iter_mut().enumerate() {
                    let v = first + i;
                    if !s.is_ripped(v) {
                        *end = look.end(&s.at[v], &white[v], &normal[v], &limits[v]);
                    }
                }
            });
            let (short, past) = (look.short.into_inner(), look.past.into_inner());
            if *most >= MOST || !short {
                if past {
                    let how = if p.mode().reproduce() {
                        "the label of the voxel its number says, 0 past the last of all"
                    } else {
                        "no label there"
                    };
                    p.note(&FS_2254, how);
                }
                break;
            }
            self.measure_cortex(p, surface, MOST)?;
        }
        let (mut inwards, mut outwards) = (0, 0);
        for (v, end) in ends.into_iter().enumerate() {
            let own = |p: &Four| [p[0], p[1], p[2]];
            if s.is_ripped(v) {
                targets[v].at = own(&s.at[v]);
                continue;
            }
            let stays = matches!(end, End::Itself);
            targets[v].at = match end {
                End::Itself => own(&s.at[v]),
                End::Inside(q) => {
                    inwards += 1;
                    self.found[v] = true;
                    q
                }
                End::Outside(q) => {
                    outwards += 1;
                    self.found[v] = true;
                    q
                }
                End::None if self.found[v] => own(&s.at[v]),
                End::None => own(&self.first[v]),
            };
            // (with a weight of the intensities the first volume is drawn towards this one's values: FS-2195)
            if !stays {
                let q = targets[v].at.map(f64::from);
                targets[v].value = self.grid.at(self.way.of(q)) as f32;
            }
            targets[v].sigma = 2.0;
        }
        p.put_out(
            format!(
                "CPTL: t = {}\n{} surface locations found to contain inconsistent values ({inwards} in, {outwards} out)\n",
                minutes(),
                inwards + outwards
            )
            .as_bytes(),
        );
        Ok(())
    }
}

/// What the search along a line looks at.
struct Look<'a> {
    second: &'a Second,
    to_white: &'a Distances,
    to_pial: &'a Distances,
    /// The distances to this hemisphere's cortex and to the other's.
    cortex: [&'a Distances; 2],
    /// How far those maps are sure of themselves, mm, and whether one was asked for more.
    far: f64,
    short: AtomicBool,
    /// The label of a place past the volume's end was asked for (FS-2254).
    past: AtomicBool,
    /// FreeSurfer's answer to that.
    exact: bool,
    side: i32,
    step: f64,
    voxel: f64,
}

impl Look<'_> {
    fn label(&self, q: [f64; 3]) -> i32 {
        let seen = &self.second.seen;
        let q = self.second.way.of(q).map(|c| c.round() as i64);
        let size = seen.size.map(|n| n as i64);
        if (0..3).all(|k| (0..size[k]).contains(&q[k])) {
            return seen.voxel(q.map(|c| c as usize)) as i32;
        }
        self.past.store(true, Ordering::Relaxed);
        if !self.exact || q.iter().any(|&c| c < 0) {
            return 0;
        }
        // (past a row's end the next row begins, past a slice's last row the next slice; past the last voxel lies what memory holds)
        let number = q[0] + size[0] * (q[1] + size[1] * q[2]);
        (seen.voxels.get(number as usize)).map_or(0, |&l| l as i32)
    }

    fn value(&self, q: [f64; 3]) -> f64 {
        self.second.grid.at(self.second.way.of(q))
    }

    fn end(&self, at: &Four, white: &Four, normal: &Four, l: &Limits) -> End {
        let from: [f64; 3] = std::array::from_fn(|k| f64::from(white[k]));
        let d: [f64; 3] = std::array::from_fn(|k| f64::from(at[k] - white[k]));
        let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if far < f64::from(f32::EPSILON) {
            return End::Itself;
        }
        let u = d.map(|c| c / far);
        if let Some(end) = self.inside(from, u, far, l) {
            return End::Inside(end.map(|c| c as f32));
        }
        let from: [f64; 3] = std::array::from_fn(|k| f64::from(at[k]));
        let n: [f64; 3] = std::array::from_fn(|k| f64::from(normal[k]));
        match self.outside(from, n, l) {
            Some(end) => End::Outside(end.map(|c| c as f32)),
            None => End::None,
        }
    }

    /// From the white surface to the vertex: the first place that does not look like cortex.
    fn inside(&self, from: [f64; 3], u: [f64; 3], far: f64, l: &Limits) -> Option<[f64; 3]> {
        let along = |t: f64| -> [f64; 3] { std::array::from_fn(|k| from[k] + t * u[k]) };
        let t2 = self.second.contrast == Contrast::T2;
        let [dark, bright] = l.inside;
        let nearly = {
            let v = 0.75 * l.outside[0];
            (if v < 0.0 { v - 0.5 } else { v + 0.5 }).trunc()
        };
        let mut reached = false;
        let mut before = 0.0;
        let mut t = (0.5f64).min(far / 2.0);
        while t <= far {
            let x = along(t);
            let next = t + self.step;
            let i = self.value(x);
            if i <= 0.0 {
                t = next;
                continue;
            }
            let a = self.to_white.at(x);
            if a <= 0.0 {
                return None;
            }
            if a <= 1.0 {
                t = next;
                continue;
            }
            if !reached {
                if i < dark && i > nearly {
                    t = next;
                    continue;
                }
                if i >= dark {
                    reached = true;
                    before = i;
                }
            }
            let mut found = tissue::is_other_side(self.label(x), self.side);
            if t2 && a > self.voxel {
                found |= i < before && i < l.mean - 2.0 * l.spread;
                found |=
                    i > before && i > l.mean + 2.0 * l.spread && self.value(along(t + 1.0)) < dark;
            }
            if found || i < dark || i > bright {
                return Some(std::array::from_fn(|k| x[k] - u[k] * self.step / 2.0));
            }
            before = i;
            t = next;
        }
        None
    }

    /// From the vertex on along its normal: the place before the first that does not look like cortex.
    fn outside(&self, from: [f64; 3], n: [f64; 3], l: &Limits) -> Option<[f64; 3]> {
        let along = |t: f64| -> [f64; 3] { std::array::from_fn(|k| from[k] + t * n[k]) };
        let [dark, bright] = l.inside;
        let mut before = self.to_pial.at(from);
        let (mut out, mut beyond) = (false, false);
        let mut left = 0.0;
        let mut t = 0.0;
        let mut given_up = false;
        while t <= FARTHEST {
            let x = along(t);
            let next = t + self.step;
            let a = self.to_white.at(x);
            if !self.to_white.holds(x) || a > 0.0 {
                out = true;
            } else if !out {
                left = t;
                t = next;
                continue;
            }
            let i = self.value(x);
            let b = self.to_pial.at(x);
            if b - before < -self.step {
                given_up = i > l.outside[0] && i < l.outside[1];
                break;
            }
            if b > self.voxel / 2.0 {
                beyond = true;
            } else if beyond && (b < self.voxel / 2.0 || b < before) {
                given_up = true;
                break;
            }
            before = b;
            // (`left`: the last place inside the white surface)
            if out && a <= 0.0 {
                if t - left > 0.5 {
                    given_up = true;
                    break;
                }
                left = t;
            }
            if i < 0.0 {
                t = next;
                continue;
            }
            let label = self.label(x);
            if tissue::is_other_side(label, self.side) {
                break;
            }
            if matches!(label, 0 | 255 | 190 | 191) {
                let [own, other] = self.cortex.map(|d| d.at(x));
                // (two numbers cut short cannot be compared)
                if own > self.far {
                    self.short.store(true, Ordering::Relaxed);
                }
                if other <= own + 0.1 {
                    break;
                }
            }
            if matches!(label, 8 | 47) {
                given_up = true;
                break;
            }
            if (i < dark && a > 1.2) || i > bright {
                break;
            }
            t = next;
        }
        if given_up || t > FARTHEST {
            let x = along(0.5);
            let label = self.label(x);
            let i = self.value(x);
            let free = !matches!(label, 8 | 47) && !tissue::is_other_side(label, self.side);
            if !(free && i >= l.outside[0] && i <= l.outside[1]) {
                return None;
            }
            t = 0.5 + self.step;
        }
        Some(along(t - self.step))
    }
}
