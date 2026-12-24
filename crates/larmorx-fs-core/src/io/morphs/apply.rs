// SPDX-License-Identifier: Apache-2.0
//! A volume resampled through a morph (§157): onto the atlas, with the density form, and back onto the image. FS-930 to
//! FS-932.
//!
//! The whole volume is done a slice at a time, on any thread. A slice of the atlas takes the two planes of nodes around
//! it, turned so that a row's nodes lie one after the other; a row's points then come from eight nodes each, four numbers
//! at a time.

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::defects::{FS_930, FS_931, FS_932};
use larmorx_core::wide::{self, Kernel};

use super::super::pargz::on_threads;
use super::sample::{Place, beside};
use super::*;
use crate::bspline::BSpline;
use crate::maths::histo::DIAG_WRITE;
use crate::volume::VolOut;
use crate::volume::points::{Between, Element, Float, Points, by_type, readable, stored};
use crate::volume::sample::sample_type;

/// The offset of `MGH_TAL` and the centre of `USE_AVERAGE305`.
const MGH_TAL: [f64; 3] = [-7.42, 24.88, -18.85];
const AVERAGE_305: [f32; 3] = [-0.0950, -16.5100, 9.7500];

/// Where each voxel of a new volume takes its value from.
trait Route: Sync {
    /// What a thread keeps from one row to the next.
    type Kept;
    fn kept(&self) -> Self::Kept;
    /// The points of row `y` of slice `z`, NaN and `false` where a voxel has none.
    fn row(&self, kept: &mut Self::Kept, y: usize, z: usize, to: &mut [[f32; 3]], has: &mut [bool]);
    /// One voxel's point.
    fn one(&self, p: [usize; 3]) -> Option<[f32; 3]>;
    /// Whether a point is read at all (otherwise the voxel becomes 0), and whether FS-932 decides it.
    fn reads(&self, p: [f32; 3]) -> (bool, bool);
}

/// An axis's voxels: the nodes beside each and their weights, none outside the grid.
type Axis = Vec<Option<([usize; 2], [f32; 2])>>;

/// The nodes' positions: the atlas's voxels in the image.
struct ByNodes<'a> {
    g: &'a GcaMorph,
    axes: [Axis; 3],
    offset: Option<[f64; 3]>,
    /// The source's extent.
    n: [i32; 3],
    reproduce: bool,
}

/// A plane of nodes, x fastest.
struct Plane {
    z: usize,
    at: Vec<[f64; 4]>,
    /// The nodes without a position, when the plane has some.
    lost: Option<Vec<bool>>,
}

impl Plane {
    fn of(g: &GcaMorph, z: usize) -> Plane {
        let [w, h, d] = g.size;
        let mut at = Vec::with_capacity(w * h);
        let mut any = false;
        for y in 0..h {
            for x in 0..w {
                let i = (x * h + y) * d + z;
                let [a, b, c] = g.now[i];
                any |= g.invalid[i] == POSITION_INVALID;
                at.push([a, b, c, 0.0]);
            }
        }
        let lost = any.then(|| {
            (0..w * h)
                .map(|k| g.invalid[(k % w * h + k / w) * d + z] == POSITION_INVALID)
                .collect()
        });
        Plane { z, at, lost }
    }
}

/// A row's points from the four rows of nodes around it: a row of nodes and its weight (y's and z's), for each.
struct RowPoints<'a> {
    axis: &'a [Option<([usize; 2], [f32; 2])>],
    nodes: [&'a [[f64; 4]]; 4],
    y: [f32; 2],
    z: [f32; 2],
    to: &'a mut [[f32; 3]],
    has: &'a mut [bool],
}

impl Kernel for RowPoints<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for ((a, to), has) in self.axis.iter().zip(self.to).zip(self.has) {
            let Some((i, w)) = a else {
                *has = false;
                continue;
            };
            let mut s = [0f64; 4];
            for (e, (&i, &x)) in i.iter().zip(w).enumerate() {
                let (low, high) = (x * self.y[0], x * self.y[1]);
                let w = [
                    low * self.z[0],
                    low * self.z[1],
                    high * self.z[0],
                    high * self.z[1],
                ];
                for (k, (row, w)) in self.nodes.iter().zip(w).enumerate() {
                    let (p, w) = (&row[i], f64::from(w));
                    let t: [f64; 4] = std::array::from_fn(|c| p[c] * w);
                    s = if e + k == 0 {
                        t
                    } else {
                        std::array::from_fn(|c| s[c] + t[c])
                    };
                }
            }
            *to = [s[0] as f32, s[1] as f32, s[2] as f32];
            *has = true;
        }
    }
}

impl<'a> ByNodes<'a> {
    fn new(
        g: &'a GcaMorph,
        extent: [usize; 3],
        src: &Mri,
        offset: Option<[f64; 3]>,
        reproduce: bool,
    ) -> ByNodes<'a> {
        let axis = |k: usize| {
            (0..extent[k])
                .map(|v| {
                    let c = div32(v as f32, g.spacing as f32);
                    let outside = c < 0.0 || c >= g.asked[k] as f32 || g.size[k] == 0;
                    (!outside).then(|| beside(c, g.size[k]))
                })
                .collect()
        };
        ByNodes {
            g,
            axes: [axis(0), axis(1), axis(2)],
            offset,
            n: [src.geom.width, src.geom.height, src.geom.depth],
            reproduce,
        }
    }

    fn moved(&self, p: [f32; 3]) -> [f32; 3] {
        match self.offset {
            Some(o) => std::array::from_fn(|k| narrow(add64(widen(p[k]), o[k]))),
            None => p,
        }
    }
}

impl Route for ByNodes<'_> {
    type Kept = [Option<Plane>; 2];

    fn kept(&self) -> Self::Kept {
        [None, None]
    }

    fn row(
        &self,
        kept: &mut Self::Kept,
        y: usize,
        z: usize,
        to: &mut [[f32; 3]],
        has: &mut [bool],
    ) {
        let (Some((iy, wy)), Some((iz, wz))) = (&self.axes[1][y], &self.axes[2][z]) else {
            has.fill(false);
            return;
        };
        for z in iz {
            if !kept.iter().flatten().any(|p| p.z == *z) {
                // the plane that is not needed any more goes
                let old = usize::from(!kept[0].as_ref().is_none_or(|p| !iz.contains(&p.z)));
                kept[old] = Some(Plane::of(self.g, *z));
            }
        }
        let plane = |z: usize| {
            kept.iter()
                .flatten()
                .find(|p| p.z == z)
                .expect("both planes are there")
        };
        let w = self.g.size[0];
        let planes = [plane(iz[0]), plane(iz[1])];
        let rows = [(0, 0), (0, 1), (1, 0), (1, 1)];
        wide::run(RowPoints {
            axis: &self.axes[0],
            nodes: rows.map(|(y, z)| &planes[z].at[iy[y] * w..][..w]),
            y: *wy,
            z: *wz,
            to,
            has,
        });
        if planes.iter().any(|p| p.lost.is_some()) {
            for (has, a) in has.iter_mut().zip(&self.axes[0]) {
                let Some((ix, _)) = a else { continue };
                *has = !rows.iter().any(|&(y, z)| {
                    planes[z]
                        .lost
                        .as_ref()
                        .is_some_and(|l| ix.iter().any(|x| l[iy[y] * w + x]))
                });
            }
        }
        for (x, (to, has)) in to.iter_mut().zip(has.iter()).enumerate() {
            if *has && to.iter().any(|v| v.is_nan()) {
                // which NaN it is
                if let Some(p) = self.one([x, y, z]) {
                    *to = p;
                }
            } else {
                *to = self.moved(*to);
            }
        }
    }

    fn one(&self, p: [usize; 3]) -> Option<[f32; 3]> {
        match self.g.place(self.g.in_grid(p.map(|v| v as f32))) {
            Place::At(q) => Some(self.moved(q)),
            _ => None,
        }
    }

    #[inline(always)]
    fn reads(&self, p: [f32; 3]) -> (bool, bool) {
        let n = self.n.map(|n| n as f32);
        let beside = p[0] > -1.0 && p[1] > -1.0 && p[0] < n[0] && p[1] < n[1] && p[2] < n[2];
        if self.n[2] == 1 {
            return (beside && p[2] == 0.0, false);
        }
        let lost = beside && p[2] > -1.0 && p[2] <= 0.0;
        (beside && p[2] > 0.0 || lost && !self.reproduce, lost)
    }
}

/// The inverse's index volumes: the image's voxels in the atlas.
struct ByIndex<'a> {
    index: [&'a [[u8; 4]]; 3],
    n: [usize; 3],
    spacing: f64,
}

impl Route for ByIndex<'_> {
    type Kept = ();

    fn kept(&self) {}

    fn row(&self, (): &mut (), y: usize, z: usize, to: &mut [[f32; 3]], has: &mut [bool]) {
        has.fill(true);
        for (x, to) in to.iter_mut().enumerate() {
            *to = self.one([x, y, z]).unwrap_or_default();
        }
    }

    #[inline(always)]
    fn one(&self, [x, y, z]: [usize; 3]) -> Option<[f32; 3]> {
        let i = (z * self.n[1] + y) * self.n[0] + x;
        Some(
            self.index
                .map(|v| narrow(mul64(widen(f32::from_le_bytes(v[i])), self.spacing))),
        )
    }

    #[inline(always)]
    fn reads(&self, _: [f32; 3]) -> (bool, bool) {
        (true, false)
    }
}

/// A value that needs a message where it is stored: its frame, its voxel.
type Odd = (usize, [usize; 3], f32);

/// Every voxel of `out` from `src` along `route`: whether FS-932 decided one, and the values left to store.
fn resample<R: Route, E: Element>(
    route: &R,
    src: &Mri,
    out: &mut Mri,
    frames: usize,
    how: Between,
    threads: usize,
) -> (bool, Vec<Odd>) {
    let g = &out.geom;
    let (w, h, d) = (g.width as usize, g.height as usize, g.depth as usize);
    let kind = out.kind;
    let size = out.bytes_per_vox as usize;
    let voxels = out.voxels.as_deref_mut().unwrap_or_default();
    // each slice's frames
    let mut slices: Vec<Vec<&mut [u8]>> = (0..d).map(|_| Vec::with_capacity(frames)).collect();
    for (k, v) in voxels.chunks_exact_mut(w * h * size).enumerate() {
        if k / d < frames {
            slices[k % d].push(v);
        }
    }
    let left = Mutex::new(slices.into_iter().enumerate());
    let decided = AtomicBool::new(false);
    let odd = Mutex::new(Vec::new());
    on_threads(threads.min(d), &|| {
        let mut kept = route.kept();
        let mut points = vec![[0f32; 3]; w];
        let mut has = vec![false; w];
        let mut mine: Vec<Odd> = Vec::new();
        loop {
            // (a few slices at a time: the planes of nodes serve the next slice too)
            let some: Vec<_> = {
                let mut left = left.lock().unwrap_or_else(PoisonError::into_inner);
                left.by_ref().take(4).collect()
            };
            if some.is_empty() {
                break;
            }
            for (z, mut to) in some {
                for y in 0..h {
                    route.row(&mut kept, y, z, &mut points, &mut has);
                    for (f, to) in to.iter_mut().enumerate() {
                        let from = Points::of(src, f);
                        let to = &mut to[y * w * size..][..w * size];
                        let mut lost = false;
                        for (x, (to, (p, has))) in to
                            .chunks_exact_mut(size)
                            .zip(points.iter().zip(&has))
                            .enumerate()
                        {
                            if !has {
                                continue;
                            }
                            let (reads, l) = route.reads(*p);
                            lost |= l;
                            let v = if reads {
                                narrow(from.sample::<E>(p.map(widen), how))
                            } else {
                                0.0
                            };
                            match stored(kind, v) {
                                Some((b, n)) => to.copy_from_slice(&b[..n]),
                                None => mine.push((f, [x, y, z], v)),
                            }
                        }
                        if lost {
                            decided.store(true, Ordering::Relaxed);
                        }
                    }
                }
            }
        }
        odd.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .append(&mut mine);
    });
    let odd = odd.into_inner().unwrap_or_else(PoisonError::into_inner);
    (decided.into_inner(), odd)
}

/// Each voxel of `out` times the Jacobian at it, a slice at a time on any thread: the values left to store.
fn scale<E: Element>(g: &GcaMorph, jacobian: &Mri, out: &mut Mri, threads: usize) -> Vec<Odd> {
    let kind = out.kind;
    let size = out.bytes_per_vox as usize;
    let (w, h, d) = (
        out.geom.width as usize,
        out.geom.height as usize,
        out.geom.depth as usize,
    );
    // each axis's voxels in the grid, none past its last node
    let axis = |n: usize, k: usize| -> Vec<Option<f64>> {
        let last = (g.asked[k] - 1) as f32;
        (0..n)
            .map(|v| div32(v as f32, g.spacing as f32))
            .map(|c| (c <= last || c.is_nan()).then(|| widen(c)))
            .collect()
    };
    let axes = [axis(w, 0), axis(h, 1), axis(d, 2)];
    let from = Points::of(jacobian, 0);
    let voxels = out.voxels.as_deref_mut().unwrap_or_default();
    let left = Mutex::new(voxels.chunks_exact_mut(w * h * size).take(d).enumerate());
    let odd = Mutex::new(Vec::new());
    on_threads(threads.min(d), &|| {
        loop {
            let next = left.lock().unwrap_or_else(PoisonError::into_inner).next();
            let Some((z, slice)) = next else { return };
            let Some(pz) = axes[2][z] else { continue };
            for (y, row) in slice.chunks_exact_mut(w * size).enumerate() {
                let Some(py) = axes[1][y] else { continue };
                for (x, (to, px)) in row.chunks_exact_mut(size).zip(&axes[0]).enumerate() {
                    let Some(px) = *px else { continue };
                    let j = from.sample::<Float>([px, py, pz], Between::Linear);
                    let v = narrow(mul64(widen(narrow(E::value(to))), j));
                    match stored(kind, v) {
                        Some((b, n)) => to.copy_from_slice(&b[..n]),
                        None => odd.lock().unwrap_or_else(PoisonError::into_inner).push((
                            0,
                            [x, y, z],
                            v,
                        )),
                    }
                }
            }
        }
    });
    odd.into_inner().unwrap_or_else(PoisonError::into_inner)
}

impl Process {
    /// `src` along `route` into `out`, the interpolation `interp`.
    fn morph_resample<R: Route>(
        &mut self,
        route: &R,
        src: &Mri,
        out: &mut Mri,
        frames: i32,
        interp: i32,
        spline: Option<&BSpline>,
    ) -> Result<(), Stop> {
        let g = &out.geom;
        let n = [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
        let mut decided = false;
        let whole = readable(src)
            && readable(out)
            && out.kind == src.kind
            && (0..=src.nframes.min(out.nframes)).contains(&frames);
        if let Some(how) = Between::of(interp).filter(|_| whole) {
            let threads = self.io.threads;
            let (lost, mut odd) = by_type!(src.kind, E => resample::<R, E>(route, src, out, frames as usize, how, threads));
            decided = lost;
            odd.sort_by_key(|(f, p, _)| (*p, *f));
            for (f, [x, y, z], v) in odd {
                self.mri_set_vox_val(out, x as i32, y as i32, z as i32, f as i32, v, 0)?;
            }
        } else {
            // the kinds and types whose samples print or give nothing, one after the other as the original
            let mut last: Option<f64> = None;
            for x in 0..n[0] {
                for y in 0..n[1] {
                    for z in 0..n[2] {
                        let Some(p) = route.one([x, y, z]) else {
                            continue;
                        };
                        let (reads, l) = route.reads(p);
                        decided |= l;
                        for f in 0..frames {
                            let v = if !reads {
                                last = Some(0.0);
                                0.0
                            } else if let Some(b) = spline {
                                let [x, y, z] = p.map(widen);
                                let (_, v) = self.mri_sample_bspline(b, x, y, z, f)?;
                                let v = v.or(last).unwrap_or(0.0);
                                last = Some(v);
                                v
                            } else {
                                self.morph_value(src, p, f, interp, &mut last)?
                            };
                            let (x, y, z) = (x as i32, y as i32, z as i32);
                            self.mri_set_vox_val(out, x, y, z, f, narrow(v), 0)?;
                        }
                    }
                }
            }
        }
        if decided {
            self.note(
                &FS_932,
                if self.mode().reproduce() {
                    "the source's first slice gives 0, as in FreeSurfer"
                } else {
                    "the source's first slice sampled as the others (FreeSurfer: 0)"
                },
            );
        }
        Ok(())
    }

    /// One sample of a kind or a type that may give none: 0 then by default (FS-930), the value before it with `reproduce`;
    /// FS-931 when there is none.
    fn morph_value(
        &mut self,
        src: &Mri,
        p: [f32; 3],
        f: i32,
        interp: i32,
        last: &mut Option<f64>,
    ) -> Result<f64, Stop> {
        let mut v = last.unwrap_or(0.0);
        let [x, y, z] = p.map(widen);
        if self.frame_type_kept(src, x, y, z, f, interp, &mut v)? {
            *last = Some(v);
            return Ok(v);
        }
        if last.is_none() {
            self.note(
                &FS_931,
                "a sample that gives no value before any other: 0 (FreeSurfer: memory contents)",
            );
            return Ok(0.0);
        }
        if self.mode().reproduce() {
            self.note(
                &FS_930,
                "a sample that gives no value takes the value before it, as in FreeSurfer",
            );
            return Ok(v);
        }
        self.note(
            &FS_930,
            "a sample that gives no value: 0 (FreeSurfer: the value before it)",
        );
        Ok(0.0)
    }

    /// `GCAMmorphToAtlas(src, morph, dst, frames, interp)` (§157, item 1): `src` onto the atlas, into `dst` when given.
    pub(in crate::io) fn morph_onto_atlas(
        &mut self,
        g: &GcaMorph,
        src: &Mri,
        dst: Option<&mut Mri>,
        frames: i32,
        interp: i32,
    ) -> Result<VolOut, Stop> {
        let offset = self.env.is_set("MGH_TAL").then_some(MGH_TAL);
        let mut atlas = g.atlas.to_vol_geom();
        self.shearless_components(&mut atlas)?;
        let n = [atlas.width, atlas.height, atlas.depth];
        let mut new = None;
        let given = dst.is_some();
        let out = match dst {
            Some(d) => {
                if [d.geom.width, d.geom.height, d.geom.depth] != n {
                    self.error_exit(
                        codes::BAD_PARM,
                        b"invalid input MRI size for GCAMmorphToAtlas()",
                    )?;
                }
                d
            }
            None => new.insert(self.mri_alloc_sequence(n[0], n[1], n[2], src.kind, frames)?),
        };
        self.copy_vol_geom_to_mri(out, &atlas);
        if offset.is_some() {
            self.put_out(b"INFO: adding MGH tal offset (-7.4, 24.9, -18.9) to xform\n");
        }
        if g.spacing == 0 && g.size.contains(&0) && !n.contains(&0) {
            self.morph_nowhere()?;
        }
        let route = ByNodes::new(
            g,
            n.map(|v| v.max(0) as usize),
            src,
            offset,
            self.mode().reproduce(),
        );
        // (the cubic B-spline of the source, made once)
        let spline = match interp {
            sample_type::CUBIC_BSPLINE => Some(self.mri_to_bspline(src, None, 3)?),
            _ => None,
        };
        self.morph_resample(&route, src, out, frames, interp, spline.as_ref())?;
        if self.env.is_set("USE_AVERAGE305") {
            self.put_err(b"INFO: Environmental variable USE_AVERAGE305 set\n");
            self.put_err(b"INFO: Modifying dst c_(r,a,s), using average_305 values\n");
            out.geom.c = AVERAGE_305;
        }
        Ok(match new {
            Some(m) => VolOut::New(m),
            None if given => VolOut::Given,
            None => VolOut::Nothing,
        })
    }

    /// `TransformCreateDensityMap` of a morph (§157, item 2).
    pub(in crate::io) fn morph_density(
        &mut self,
        g: &mut GcaMorph,
        src: &Mri,
    ) -> Result<VolOut, Stop> {
        let VolOut::New(mut out) = self.morph_onto_atlas(g, src, None, 1, 1)? else {
            return Ok(VolOut::Nothing);
        };
        self.morph_volumes(g);
        let shown = self.env.is_set("SHOW_NEG");
        self.morph_metric(g, false, true, shown);
        let [w, h, _] = g.size;
        let mut jacobian =
            self.mri_alloc_sequence(g.asked[0], g.asked[1], g.asked[2], types::FLOAT, 1)?;
        if let (Volumes::Held(a), Some(to)) = (&g.volumes, jacobian.voxels.as_deref_mut()) {
            let to = to.as_chunks_mut::<4>().0;
            for (i, [x, y, z]) in g.walk() {
                let (o, v) = (g.original.at(0, i), a.area[i]);
                let small = |v: f32| widen(v).abs() < EPSILON;
                let j = match (small(v), small(o)) {
                    (true, true) => 1.0,
                    (true, false) => 0.001,
                    _ => div32(o, v),
                };
                to[(z * h + y) * w + x] = j.to_le_bytes();
            }
        }
        let at = self.gvoxel;
        if (0..3).all(|k| at[k] >= 0 && (at[k] as usize) < g.size[k]) {
            let v = self.mri_get_vox_val(&jacobian, at[0], at[1], at[2], 0, 0)?;
            let t = [
                format!("jacobian({}, {}, {}) = ", at[0], at[1], at[2]).as_bytes(),
                &sprintf_f64(b"%2.3f", widen(v)),
                b"\n",
            ]
            .concat();
            self.put_out(&t);
        }
        if self.gdiag & DIAG_WRITE != 0 && self.gdiag & DIAG_VERBOSE != 0 {
            self.mri_write(&mut jacobian, b"jac.mgz", -1)?;
        }
        self.morph_scale(g, &jacobian, &mut out)?;
        Ok(VolOut::New(out))
    }

    /// Each voxel of `out` times the Jacobian at it.
    fn morph_scale(&mut self, g: &GcaMorph, jacobian: &Mri, out: &mut Mri) -> Result<(), Stop> {
        let n = [out.geom.width, out.geom.height, out.geom.depth];
        if readable(out) && readable(jacobian) {
            let threads = self.io.threads;
            let odd = by_type!(out.kind, E => scale::<E>(g, jacobian, out, threads));
            for (_, [x, y, z], v) in odd {
                self.mri_set_vox_val(out, x as i32, y as i32, z as i32, 0, v, 0)?;
            }
            return Ok(());
        }
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let p = g.in_grid([x as f32, y as f32, z as f32]);
                    if (0..3).any(|k| p[k] > (g.asked[k] - 1) as f32) {
                        continue;
                    }
                    let v = self.mri_get_vox_val(out, x, y, z, 0, 0)?;
                    let mut j = 0.0;
                    let [px, py, pz] = p.map(widen);
                    self.mri_sample_volume(jacobian, px, py, pz, &mut j)?;
                    let v = narrow(mul64(widen(v), j));
                    self.mri_set_vox_val(out, x, y, z, 0, v, 0)?;
                }
            }
        }
        Ok(())
    }

    /// `GCAMmorphFromAtlas(src, morph, NULL, interp)` (§157, item 3): `src` back onto the image, the inverse made first
    /// when there is none.
    pub(in crate::io) fn morph_onto_image(
        &mut self,
        g: &mut GcaMorph,
        src: &Mri,
        interp: i32,
    ) -> Result<VolOut, Stop> {
        let image = g.image.to_vol_geom();
        let mut out = self.mri_alloc_sequence(
            image.width,
            image.height,
            image.depth,
            src.kind,
            src.nframes,
        )?;
        self.copy_vol_geom_to_mri(&mut out, &image);
        if g.inverse.is_none() {
            self.gcam_invert(g, &out)?;
        }
        let Some(index) = g.inverse.as_deref() else {
            return Ok(VolOut::New(out));
        };
        let route = ByIndex {
            index: [0, 1, 2].map(|k: usize| {
                index[k]
                    .voxels
                    .as_deref()
                    .unwrap_or_default()
                    .as_chunks::<4>()
                    .0
            }),
            n: [image.width, image.height, image.depth].map(|v| v.max(0) as usize),
            spacing: f64::from(g.spacing),
        };
        self.morph_resample(&route, src, &mut out, src.nframes, interp, None)?;
        Ok(VolOut::New(out))
    }
}
