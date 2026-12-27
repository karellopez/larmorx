// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The pial surface's targets on a T2 or FLAIR volume (`--mmvol`): `utils/mrisurf_mri.cpp`
//! 8837-9574, `MRIScomputePialTargetLocationsMultiModal` (queue item 3.5-10, relay 80 of track D):
//! recon-all's `-T2pial` and `-FLAIRpial`.
//!
//! For each vertex: the range of the cortex's intensities within 7 mm ([`Range`]); if what lies
//! between the white surface and the vertex leaves it, the target is where it does; else the
//! target is where it is left outwards from the vertex.
//!
//! Speed (larmorx's arrangement, the same bits): the ranges are made once for each place of the
//! 7 mm cube, on the run's threads ([`super::mmrange`]); so are the vertices' searches. FreeSurfer
//! keeps a limit it cannot find from the vertex before: filled in between the two, in order. The
//! distance maps go as far as a search looks (a search that looks farther is made again on whole
//! ones), side by side, and those that stay the same from scale to scale are kept.
//!
//! Defects: FS-1874 (what lies before a histogram's lists read), FS-1875 (the segmentation and
//! the volumes' sizes and types not checked), FS-1876 (for a FLAIR volume a fit nobody reads, which
//! may never end: not made), FS-2254 (a place past the end of the segmentation's volume).

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_22, FS_1874, FS_1875, FS_2254, Notices};
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_add_into_first, histo_find_bin_with_count, histo_find_highest_peak_in_region,
    histo_make_cdf, histo_make_reverse_cdf, histo_plot, histo_robust_gaussian_fit, histo_smooth,
    histo_write_txt,
};
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::fastmarch::{DTRANS_MODE_SIGNED, mri_distance_transform};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, MriRegion};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::metric::average_vertex_positions;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mriflood::{mris_fill_interior, mris_make_bounding_volume};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::props11::vertex_to_voxel;
use larmorx_freesurfer_surf::sras::{mris_make_ras2voxel_map, mris_surface_ras_to_voxel_cached};
use larmorx_freesurfer_surf::views::{TMP2_VERTICES, WHITE_VERTICES};
use larmorx_freesurfer_volume::cma::*;
use larmorx_freesurfer_volume::mrihisto::mri_histogram_label_region;
use larmorx_freesurfer_volume::mriset::mri_count_val_in_nbhd;
use larmorx_freesurfer_volume::resize::mri_extract_region_and_pad;
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume};

use super::mmrange::{Quick, Scratch};
use super::options::{CONTRAST_FLAIR, CONTRAST_T2};

/// `LEFT_HEMISPHERE`, `RIGHT_HEMISPHERE` (`include/mrisurf.h`).
const LEFT_HEMISPHERE: i32 = 0;
const RIGHT_HEMISPHERE: i32 = 1;
/// `CPTL_SAMPLE_DIST`, `NUDGE_DIST`, `CEREBELLUM_OFFSET`.
const CPTL_SAMPLE_DIST: f64 = 0.1;
const NUDGE_DIST: f64 = 0.5;
const CEREBELLUM_OFFSET: f64 = 20.0;

/// How far (in voxels) the distance maps go: to the segmentation's cortex, to the surfaces.
const NEAR_SEG: f32 = 30.0;
const NEAR_SURF: f32 = 20.0;
/// Linux's `errno` of a result out of range, of an argument out of the function's domain.
const ERANGE: i32 = 34;
const EDOM: i32 = 33;

type D3 = [f64; 3];

/// The program's settings for the search.
#[derive(Clone, Copy, Debug)]
pub struct Args {
    pub contrast: i32,
    pub min_inside: f64,
    pub max_inside: f64,
    pub min_outside: f64,
    pub max_outside: f64,
    pub max_outward_dist: f64,
    pub left_inside_pct: f64,
    pub right_inside_pct: f64,
    pub left_outside_pct: f64,
    pub right_outside_pct: f64,
    pub wm_weight: f64,
    pub pial_sigma: f64,
}

fn g6(x: f64) -> String {
    cfmt::g(x, 6)
}

/// `MIN`, `MAX` (`include/macros.h`).
#[inline]
fn min(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
fn max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

/// The range of intensities a vertex's surroundings give the cortex; a limit not found (`None`)
/// stays the vertex's before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Range {
    pub min_in: f64,
    pub max_in: Option<f64>,
    pub min_out: f64,
    pub max_out: Option<f64>,
    /// The Gaussian fitted to the cortex's intensities (T2 alone).
    pub mean: f64,
    pub sigma: f64,
    /// FS-1874: a number before a list was read.
    pub before: bool,
}

/// `h->bins[bin]` for the bins the searches end at: before the list's first number (-1, and -2
/// where the histogram has no peak) FreeSurfer reads the size the allocator keeps there: its upper
/// half, 0, then its lower half, a `float` next to nothing.
fn bin_at(hs: &Histogram, bin: i32, before: &mut bool) -> f64 {
    if let Some(&x) = usize::try_from(bin).ok().and_then(|b| hs.bins.get(b)) {
        return f64::from(x);
    }
    *before = true;
    if bin == -1 {
        return 0.0;
    }
    let bytes = (4 * hs.nbins.max(1) as u32 + 23) & !15;
    f64::from(f32::from_bits(bytes.max(32) | 1))
}

/// The limits from the cortex's smoothed histogram. `near`: near the cerebellum's cortex.
pub(super) fn limits(hs: &Histogram, a: &Args, mean: f64, sigma: f64, near: bool) -> Range {
    let mut r = Range {
        min_in: a.min_inside,
        min_out: a.min_outside,
        mean,
        sigma,
        ..Range::default()
    };
    let peak = histo_find_highest_peak_in_region(hs, 0, hs.nbins - 1);
    let count = |b: i32| f64::from(hs.counts[b as usize]);
    // (without a peak the count before the list: 0)
    let top = if peak < 0 { 0.0 } else { count(peak) };
    r.before = peak < 0;
    let below = |thresh: f64| {
        let mut bin = peak - 1;
        while bin >= 0 && count(bin) >= thresh {
            bin -= 1;
        }
        bin
    };
    let above = |thresh: f64| {
        let mut bin = peak + 1;
        while bin < hs.nbins && count(bin) >= thresh {
            bin += 1;
        }
        (bin < hs.nbins).then_some(bin)
    };
    if a.contrast == CONTRAST_FLAIR {
        let offset = f64::from(u8::from(near)) * CEREBELLUM_OFFSET;
        let limit = |pct: f64, least: f64| {
            let bin = below(top * pct);
            if bin >= 0 {
                max(f64::from(hs.bins[bin as usize]), least + offset)
            } else {
                least + offset
            }
        };
        r.min_in = limit(a.left_inside_pct, a.min_inside);
        r.min_out = limit(a.left_outside_pct, a.min_outside);
    } else if a.contrast == CONTRAST_T2 {
        r.max_in = above(top * a.right_inside_pct).map(|bin| {
            let mut m = f64::from(hs.bins[bin as usize]);
            if m < mean + 2.0 * sigma {
                m = mean + 2.0 * sigma;
            }
            min(m, a.max_inside)
        });
        let mut m = bin_at(hs, below(top * a.left_inside_pct), &mut r.before);
        if m > mean - sigma {
            m = mean - sigma;
        }
        r.min_in = max(m, a.min_inside);
        r.max_out = above(top * a.right_outside_pct)
            .map(|bin| min(f64::from(hs.bins[bin as usize]), a.max_outside));
        let m = bin_at(hs, below(top * a.left_outside_pct), &mut r.before);
        r.min_out = min(m, a.min_outside);
    }
    r
}

/// What the ranges are made from: the T2 or FLAIR volume and the segmentation (its cortex
/// darker than the T1 taken out).
struct Volumes<'a> {
    t2: &'a Mri,
    aseg: &'a Mri,
}

/// The cube around the vertex `vno` its histograms are made of.
fn region(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    vno: usize,
    t2: &Mri,
    whalf: i32,
) -> Result<MriRegion, Fatal> {
    let x = vertex_to_voxel(g, sg, io, mris, mris.vertex(vno), t2)?;
    let wsize = 2 * whalf + 1;
    let [x, y, z] = x.map(|x| nint(g, x) - whalf);
    Ok(MriRegion {
        x,
        y,
        z,
        dx: wsize,
        dy: wsize,
        dz: wsize,
    })
}

/// The range around the vertex `vno` by the library's own functions, step by step
/// (`say`: the diagnostic vertex, its lines and files).
#[allow(clippy::too_many_arguments)]
fn range_general(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &Mris,
    vno: usize,
    v: &Volumes,
    whalf: i32,
    a: &Args,
    say: Option<&mut String>,
) -> Result<Range, Fatal> {
    let region = region(g, sg, io, mris, vno, v.t2, whalf)?;
    let both = |g: &mut Globals, io: &mut Io, l: i32, r: i32| -> Result<Histogram, Fatal> {
        let mut h = |label| mri_histogram_label_region(g, io.err, v.t2, v.aseg, &region, label, 0);
        let (h1, h2) = (h(l)?, h(r)?);
        // (a type the function refuses was refused before)
        let (mut h1, h2) = (h1.expect("a histogram"), h2.expect("a histogram"));
        histo_add_into_first(g, &mut h1, &h2);
        Ok(h1)
    };
    let h1 = both(g, io, Left_Cerebral_Cortex, Right_Cerebral_Cortex)?;
    let mut hs = histo_smooth(g, &h1, None, 4.0).unwrap_new();
    let (mut mean, mut sigma) = (0.0, 0.0);
    if a.contrast == CONTRAST_T2 {
        let r = histo_robust_gaussian_fit(g, io.err, dir, &mut hs, 0.2)?;
        (mean, sigma) = (r.1.unwrap_or(0.0), r.2.unwrap_or(0.0));
    }
    let mut near = false;
    if a.contrast == CONTRAST_FLAIR {
        let p = vertex_to_voxel(g, sg, io, mris, mris.vertex(vno), v.aseg)?.map(|x| x as i32);
        for l in [Left_Cerebellum_Cortex, Right_Cerebellum_Cortex] {
            near = near || mri_count_val_in_nbhd(g, io.err, v.aseg, 7, p[0], p[1], p[2], l)? > 0;
        }
    }
    let r = limits(&hs, a, mean, sigma, near);
    let Some(say) = say else {
        return Ok(r);
    };

    // the diagnostic vertex's lines and files
    let wm = both(
        g,
        io,
        Left_Cerebral_White_Matter,
        Right_Cerebral_White_Matter,
    )?;
    let wms = histo_smooth(g, &wm, None, 4.0).unwrap_new();
    let rev = histo_make_reverse_cdf(g, io.err, &h1, None)?.unwrap_new();
    let cdf = histo_make_cdf(g, io.err, &h1, None)?.unwrap_new();
    let bin1 = histo_find_bin_with_count(g, &cdf, 0.01);
    let bin2 = histo_find_bin_with_count(g, &rev, 0.01);
    let peak = histo_find_highest_peak_in_region(&hs, 0, hs.nbins - 1);
    let mut unused = false;
    let f3 = |x: f64| fmt_f(x, 2, 3);
    let f1 = |x: f64| fmt_f(x, 2, 1);
    let top = bin_at(&hs, peak, &mut unused);
    if a.contrast == CONTRAST_FLAIR {
        histo_write_txt(&hs, io.err, dir, "histo.cortex.dat");
        histo_write_txt(&wms, io.err, dir, "histo.wm.dat");
    } else {
        for (what, x) in [
            ("max gray inside", r.max_in),
            ("min gray inside", Some(r.min_in)),
            ("max gray outside", r.max_out),
            ("min gray outside", Some(r.min_out)),
        ] {
            if let Some(x) = x {
                let _ = writeln!(
                    say,
                    "resetting {what} to be {} (peak was at {})",
                    f3(x),
                    f1(top)
                );
            }
        }
    }
    let (lo, hi) = (
        bin_at(&cdf, bin1, &mut unused),
        bin_at(&rev, bin2, &mut unused),
    );
    let _ = writeln!(
        say,
        "T2 range {} --> {}, {} +- {}",
        f1(lo),
        f1(hi),
        f1(mean),
        f1(sigma)
    );
    for (h, name) in [
        (&wm, "hw.plt"),
        (&h1, "h.plt"),
        (&hs, "hs.plt"),
        (&rev, "hr.plt"),
        (&cdf, "hc.plt"),
    ] {
        histo_plot(h, dir, name);
    }
    Ok(r)
}

/// The volumes a search reads.
#[derive(Clone, Copy, Debug)]
enum Which {
    T2,
    White,
    Pial,
    Aseg,
    /// The distances to each hemisphere's cortex, on the segmentation's grid.
    Left,
    Right,
}

/// How a search reads the volumes at the surface's points.
trait Look {
    type E;
    /// `MRISsurfaceRASToVoxelCached`.
    fn voxel(&mut self, v: Which, p: D3) -> Result<D3, Self::E>;
    /// `MRIsampleVolume`.
    fn sample(&mut self, v: Which, x: D3) -> Result<f64, Self::E>;
    /// Whether a distance to the vertex's own hemisphere's cortex is one the maps tell apart from
    /// a greater one.
    fn known(&self, _own: f64) -> Result<(), Self::E> {
        Ok(())
    }
    /// `MRIgetVoxVal(mri_aseg, x, y, z, 0)` as an `int`.
    fn label(&mut self, x: [i32; 3]) -> Result<i32, Self::E>;
    fn nint(&mut self, x: f64) -> Result<i32, Self::E>;
    /// `MRIindexNotInVolume(mri_dist_white, ...)` of a voxel.
    fn outside_white(&self, x: [i32; 3]) -> bool;
}

/// A search that met what only the library's functions read.
struct Late;

/// A volume, its sampler and its map from the surface's coordinates.
type Reading<'a> = (&'a Mri, Option<VolumeSampler<'a>>, Option<[[f32; 4]; 4]>);

/// The volumes read straight.
struct Straight<'a> {
    vols: [Reading<'a>; 6],
    labels: &'a Labels,
    /// The distances (mm) to a hemisphere's cortex and to the pial surface below which the maps are
    /// FreeSurfer's.
    sure: [f64; 2],
}

impl Straight<'_> {
    fn of(&self, v: Which) -> usize {
        v as usize
    }
}

impl Look for &Straight<'_> {
    type E = Late;

    #[inline]
    fn voxel(&mut self, v: Which, p: D3) -> Result<D3, Late> {
        let rows = self.vols[self.of(v)].2.as_ref().ok_or(Late)?;
        let x = mul_rows4(rows, [p[0] as f32, p[1] as f32, p[2] as f32, 1.0]);
        Ok([f64::from(x[0]), f64::from(x[1]), f64::from(x[2])])
    }

    #[inline]
    fn sample(&mut self, v: Which, x: D3) -> Result<f64, Late> {
        let (mri, s, _) = &self.vols[self.of(v)];
        let y = s
            .as_ref()
            .and_then(|s| s.try_sample(mri, x[0], x[1], x[2], 0))
            .ok_or(Late)?;
        // (outside the volume: 100, exactly)
        if matches!(v, Which::Pial) && y.abs() >= self.sure[1] && y != 100.0 {
            return Err(Late);
        }
        Ok(y)
    }

    #[inline]
    fn known(&self, own: f64) -> Result<(), Late> {
        if own < self.sure[0] {
            Ok(())
        } else {
            Err(Late)
        }
    }

    #[inline]
    fn label(&mut self, x: [i32; 3]) -> Result<i32, Late> {
        let vg = &self.vols[Which::Aseg as usize].0.vg;
        let n = [vg.width, vg.height, vg.depth];
        if (0..3).any(|k| x[k] < 0 || x[k] >= n[k]) {
            return Err(Late);
        }
        let i = (x[2] as usize * n[1] as usize + x[1] as usize) * n[0] as usize + x[0] as usize;
        self.labels.get(i).ok_or(Late)
    }

    #[inline]
    fn nint(&mut self, x: f64) -> Result<i32, Late> {
        if x.abs() < 1e9 {
            Ok((if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i32)
        } else {
            Err(Late)
        }
    }

    fn outside_white(&self, x: [i32; 3]) -> bool {
        outside(self.vols[Which::White as usize].0, x)
    }
}

fn outside(mri: &Mri, x: [i32; 3]) -> bool {
    let n = [mri.vg.width, mri.vg.height, mri.vg.depth];
    (0..3).any(|k| x[k] < 0 || x[k] >= n[k])
}

/// The volumes read by the library's functions.
struct General<'a, 'b, 'c> {
    g: &'a mut Globals,
    sg: &'a mut SurfGlobals,
    io: &'a mut Io<'c>,
    mris: &'b Mris,
    vols: [&'b Mri; 6],
}

impl Look for General<'_, '_, '_> {
    type E = Fatal;

    fn voxel(&mut self, v: Which, p: D3) -> Result<D3, Fatal> {
        let m = self.vols[v as usize];
        mris_surface_ras_to_voxel_cached(self.g, self.sg, self.io, self.mris, m, p[0], p[1], p[2])
    }

    fn sample(&mut self, v: Which, x: D3) -> Result<f64, Fatal> {
        let mut out = 0.0;
        let m = self.vols[v as usize];
        sample_volume(self.g, self.io.err, m, x[0], x[1], x[2], &mut out);
        Ok(out)
    }

    fn label(&mut self, x: [i32; 3]) -> Result<i32, Fatal> {
        let m = self.vols[Which::Aseg as usize];
        if outside(m, x) && x.iter().all(|&i| i >= 0) {
            // FS-2254: past a row's end FreeSurfer reads the next row's first voxel, past the last voxel of all
            // what lies in memory (here 0)
            self.g.notices.add(
                &FS_2254,
                "--mmvol: the search from a vertex passes the end of the volume: no label there (FreeSurfer reads another voxel's, or memory)",
            );
            if !self.g.notices.reproduce() {
                return Ok(0);
            }
        }
        Ok(mri_get_vox_val(self.g, self.io.err, m, x[0], x[1], x[2], 0, 0)? as i32)
    }

    fn nint(&mut self, x: f64) -> Result<i32, Fatal> {
        Ok(nint(self.g, x))
    }

    fn outside_white(&self, x: [i32; 3]) -> bool {
        outside(self.vols[Which::White as usize], x)
    }
}

/// What the search sets at a vertex.
#[derive(Clone, Copy, Debug, Default)]
struct Found {
    targ: [f32; 3],
    /// `None`: a vertex at its white one's place, left as it is.
    set: Option<Set>,
}

#[derive(Clone, Copy, Debug)]
struct Set {
    inside: bool,
    out: bool,
    val: f32,
    d: f32,
    marked: Option<i32>,
    more: bool,
}

/// One vertex's search: `r` its range, every limit known.
struct Search<'a> {
    mris: &'a Mris,
    a: &'a Args,
    step: f64,
    /// The voxel sizes of the segmentation and of the pial distances.
    aseg_size: f64,
    pial_size: f64,
}

impl Search<'_> {
    /// `(xs, ys, zs)`'s label, and its voxel in the segmentation.
    fn label<L: Look>(&self, l: &mut L, p: D3) -> Result<(i32, D3, [i32; 3]), L::E> {
        let x = l.voxel(Which::Aseg, p)?;
        let i = [l.nint(x[0])?, l.nint(x[1])?, l.nint(x[2])?];
        Ok((l.label(i)?, x, i))
    }

    fn contra(&self, label: i32) -> bool {
        (self.mris.hemisphere == LEFT_HEMISPHERE && is_rh_class(label))
            || (self.mris.hemisphere == RIGHT_HEMISPHERE && is_lh_class(label))
    }

    #[allow(clippy::too_many_lines)]
    fn vertex<L: Look>(
        &self,
        l: &mut L,
        vno: usize,
        r: &Range,
        mut say: Option<&mut String>,
    ) -> Result<Found, L::E> {
        let (a, step) = (self.a, self.step);
        let v = self.mris.vertex(vno);
        let w = |x: f32| f64::from(x);
        let (min_in, min_out) = (r.min_in, r.min_out);
        let (max_in, max_out) = (r.max_in.unwrap_or(0.0), r.max_out.unwrap_or(0.0));
        let (mean, sigma) = (r.mean, r.sigma);
        let mut f = Found {
            targ: [v.x, v.y, v.z],
            set: None,
        };
        macro_rules! say {
            ($($t:tt)*) => {
                if let Some(s) = say.as_mut() {
                    let _ = writeln!(s, $($t)*);
                }
            };
        }
        let f1 = |x: f64| fmt_f(x, 2, 1);
        let f2 = |x: f64| fmt_f(x, 2, 2);
        let t3 = |p: D3| format!("{}, {}, {}", f1(p[0]), f1(p[1]), f1(p[2]));
        say!("gm interior range {} --> {}", f1(min_in), f1(max_in));
        say!("gm exterior range {} --> {}", f1(min_out), f1(max_out));

        let white = [v.whitex, v.whitey, v.whitez].map(f64::from);
        let mut n = [w(v.x - v.whitex), w(v.y - v.whitey), w(v.z - v.whitez)];
        let thickness = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        n = n.map(|x| x / thickness);
        if fzero(thickness) {
            return Ok(f);
        }

        // between the white surface and the vertex
        let mut bad = false;
        let mut previous = 0.0f64;
        let mut d = min(0.5, thickness / 2.0);
        let from_white = |d: f64| -> D3 { std::array::from_fn(|k| white[k] + d * n[k]) };
        let mut p = from_white(d);
        let mut out_of_white = false;
        while d <= thickness {
            p = from_white(d);
            let here = d;
            d += step;
            let x = l.voxel(Which::T2, p)?;
            let val = l.sample(Which::T2, x)?;
            if val <= 0.0 {
                continue;
            }
            let to_white = {
                let x = l.voxel(Which::White, p)?;
                l.sample(Which::White, x)?
            };
            if to_white <= 0.0 {
                d = here;
                break;
            }
            if to_white <= 1.0 {
                continue;
            }
            if val < min_in && val > f64::from(l.nint(min_out * 0.75)?) && !out_of_white {
                say!("here not sure");
                continue;
            }
            if val >= min_in && !out_of_white {
                previous = val;
                out_of_white = true;
            }
            let (label, _, i) = self.label(l, p)?;
            say!(
                "v {vno}: label distance {} = {} @ ({} {} {}), val = {}",
                f2(here),
                cma_label_to_name(label),
                i[0],
                i[1],
                i[2],
                f1(val)
            );
            if self.contra(label) {
                say!(
                    "v {vno}: terminating search at distance {} due to presence of contra tissue ({})",
                    f2(here),
                    cma_label_to_name(label)
                );
                (bad, d) = (true, here);
                break;
            }
            let t2 = a.contrast == CONTRAST_T2 && to_white > self.aseg_size;
            if t2 && val < previous && val < mean - 2.0 * sigma {
                say!(
                    "illegal intensity decrease {}->{} found at d={}, vox=({})",
                    f1(previous),
                    f1(val),
                    f2(here),
                    t3(x)
                );
                (bad, d) = (true, here);
                break;
            }
            if t2 && val > previous && val > mean + 2.0 * sigma {
                let x = l.voxel(Which::T2, from_white(here + 1.0))?;
                let next = l.sample(Which::T2, x)?;
                if next < min_in {
                    say!(
                        "v {vno}: prev {}, current {}>{}, next {}<{}, illegal",
                        f1(previous),
                        f1(val),
                        f1(mean + 2.0 * sigma),
                        f1(next),
                        f1(min_in)
                    );
                    (bad, d) = (true, here);
                    break;
                }
            }
            previous = val;
            if val < min_in || val > max_in {
                say!(
                    "vno = {vno} illegal intensity {} found at d={}, vox=({})\n   min_gray_inside = {}, max_gray_inside = {}",
                    f1(val),
                    f2(here),
                    t3(x),
                    g6(min_in),
                    g6(max_in)
                );
                (bad, d) = (true, here);
                break;
            }
        }
        let mut s = Set {
            inside: bad,
            out: false,
            val: 0.0,
            d: 0.0,
            marked: None,
            more: false,
        };
        let at = |l: &mut L, t: [f32; 3]| -> Result<(f64, D3), L::E> {
            let x = l.voxel(Which::T2, t.map(f64::from))?;
            Ok((l.sample(Which::T2, x)?, x))
        };
        if bad {
            f.targ = std::array::from_fn(|k| (p[k] - (n[k] * step / 2.0)) as f32);
            let (val, x) = at(l, f.targ)?;
            s.val = val as f32;
            s.marked = Some(1);
            s.more = true;
            s.d = ((d + step / 2.0) - thickness) as f32;
            say!(
                "vno {vno}: resetting target location to be d={}, ({} {} {}), val @ ({}) = {}",
                f2(d - thickness),
                f1(w(f.targ[0])),
                f1(w(f.targ[1])),
                f1(w(f.targ[2])),
                t3(x),
                fmt_f(val, 2, 0)
            );
            f.set = Some(s);
            return Ok(f);
        }

        // outwards from the vertex
        let (pos, nrm) = (
            [v.x, v.y, v.z].map(f64::from),
            [v.nx, v.ny, v.nz].map(f64::from),
        );
        let from_pial = |d: f64| -> D3 { std::array::from_fn(|k| pos[k] + d * nrm[k]) };
        let (mut out_of_white, mut out_of_pial, mut found) = (false, false, true);
        let mut last_white = 0.0f64;
        let mut last_pial = {
            let x = l.voxel(Which::Pial, pos)?;
            l.sample(Which::Pial, x)?
        };
        d = 0.0;
        while d <= a.max_outward_dist {
            let p = from_pial(d);
            let here = d;
            d += step;
            let x = l.voxel(Which::White, p)?;
            let to_white = l.sample(Which::White, x)?;
            let i = [l.nint(x[0])?, l.nint(x[1])?, l.nint(x[2])?];
            if l.outside_white(i) || to_white > 0.0 {
                out_of_white = true;
            } else if !out_of_white {
                last_white = here;
                continue;
            }
            let x = l.voxel(Which::T2, p)?;
            let val = l.sample(Which::T2, x)?;
            let x = l.voxel(Which::Pial, p)?;
            let to_pial = l.sample(Which::Pial, x)?;
            if to_pial - last_pial < -step {
                say!(
                    "v {vno}: terminating search at distance {} ({}) due to pial dist decrease",
                    f1(here),
                    t3(p)
                );
                d = here;
                if val > min_out && val < max_out {
                    (found, d) = (false, 0.0);
                }
                break;
            }
            if to_pial > self.pial_size {
                out_of_pial = true;
            } else if out_of_pial && (to_pial < self.pial_size || to_pial < last_pial) {
                say!(
                    "v {vno}: terminating searrch at distance {} ({}) due to pial reentry",
                    f1(here),
                    t3(p)
                );
                (found, d) = (false, 0.0);
                break;
            }
            last_pial = to_pial;
            if out_of_white && to_white <= 0.0 {
                if here - last_white > 0.5 {
                    say!(
                        "v {vno}: terminating search at distance {} ({}) due to wm reentry",
                        f1(here),
                        t3(p)
                    );
                    (found, d) = (false, 0.0);
                    break;
                }
                last_white = here;
            }
            if val < 0.0 {
                continue;
            }
            let (label, x, i) = self.label(l, p)?;
            say!(
                "v {vno}: label distance {} = {} @ ({} {} {}), dist to white, pial: {}, {}, val = {}",
                f2(here),
                cma_label_to_name(label),
                i[0],
                i[1],
                i[2],
                f1(to_white),
                f1(to_pial),
                f1(val)
            );
            if self.contra(label) {
                say!(
                    "v {vno}: terminating search at distance {} due to presence of contra tissue ({})",
                    f2(here),
                    cma_label_to_name(label)
                );
                d = here;
                break;
            }
            if is_unknown(label) {
                let (lh, rh) = (l.sample(Which::Left, x)?, l.sample(Which::Right, x)?);
                let (own, other) = if self.mris.hemisphere == LEFT_HEMISPHERE {
                    (lh, rh)
                } else {
                    (rh, lh)
                };
                l.known(own)?;
                if other <= own + CPTL_SAMPLE_DIST {
                    say!(
                        "v {vno}: terminating search at distance {} due to presence of contra hemi {}mm dist <= hemi dist {}mm",
                        f2(here),
                        f1(other),
                        f1(own)
                    );
                    d = here;
                    break;
                }
            }
            if is_cerebellar_gm(label) {
                found = false;
                say!(
                    "v {vno}: terminating search at distance {} due to presence of cerebellar gm ({}))",
                    f2(here),
                    cma_label_to_name(label)
                );
                d = here;
                break;
            }
            if (val < min_in && to_white > 1.2) || val > max_in {
                d = here;
                break;
            }
        }
        if !found || d > a.max_outward_dist {
            s.marked = Some(0);
            d = 0.0;
            // (a little outwards where it looks like cortex)
            found = true;
            let p = from_pial(NUDGE_DIST);
            let (label, _, _) = self.label(l, p)?;
            if is_cerebellar_gm(label) || self.contra(label) {
                found = false;
            }
            let x = l.voxel(Which::T2, p)?;
            let val = l.sample(Which::T2, x)?;
            if val < min_out || val > max_out {
                found = false;
            }
            if found {
                d = NUDGE_DIST + step;
                say!(
                    "v {vno}:  nudging pial surface 0.5mm outwards despite not detecting exterior"
                );
            } else {
                say!("v {vno}: could not find pial surface");
            }
        } else {
            s.marked = Some(1);
        }
        if found {
            d -= step;
            f.targ = from_pial(d).map(|x| x as f32);
            s.d = d as f32;
            s.out = true;
            s.more = true;
        } else {
            d = 0.0;
            f.targ = if v.marked2 > 0 {
                [v.x, v.y, v.z]
            } else {
                [v.pialx, v.pialy, v.pialz]
            };
        }
        let (val, x) = at(l, f.targ)?;
        s.val = val as f32;
        say!(
            "vno {vno}: target location found {} mm outwards ({}) --> vox ({} {} {})",
            f1(d),
            t3(f.targ.map(f64::from)),
            f1(x[0]),
            f1(x[1]),
            f1(x[2])
        );
        f.set = Some(s);
        Ok(f)
    }
}

/// The segmentation's labels, by voxel.
#[derive(Debug)]
enum Labels {
    Bytes(Vec<u8>),
    Ints(Vec<i32>),
}

impl Labels {
    #[inline]
    fn get(&self, i: usize) -> Option<i32> {
        match self {
            Labels::Bytes(l) => l.get(i).map(|&x| i32::from(x)),
            Labels::Ints(l) => l.get(i).copied(),
        }
    }
}

/// What does not change from one scale to the next: the segmentation without the cortex darker
/// than the T1, its labels and cortex, the distances to each hemisphere's cortex and to the white
/// surface, and what FreeSurfer prints while it makes that one.
#[derive(Debug)]
pub struct Kept {
    seg: Mri,
    labels: Labels,
    cortex: Vec<bool>,
    changed: i32,
    white_said: Vec<u8>,
    maps: Option<[Mri; 3]>,
}

fn sizes(m: &Mri) -> [i32; 3] {
    [m.vg.width, m.vg.height, m.vg.depth]
}

/// The segmentation read, its cortex darker than the T1 (1.1 times it above the T2) taken out.
fn segmentation(
    g: &mut Globals,
    io: &mut Io,
    aseg: &Mri,
    t2: &Mri,
    t1: Option<&Mri>,
) -> Result<Kept, Fatal> {
    let mut seg = mri_copy(g, io.out, io.err, aseg, None)?.unwrap_new();
    let [nx, ny, nz] = sizes(&seg);
    let mut labels = Vec::with_capacity(nx as usize * ny as usize * nz as usize);
    let mut cortex = Vec::with_capacity(labels.capacity());
    let mut changed = 0;
    let mut bytes = true;
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let mut v = mri_get_vox_val(g, io.err, &seg, x, y, z, 0, 0)?;
                if let Some(t1) = t1
                    && is_cortex(v as i32)
                {
                    let v1 = f64::from(mri_get_vox_val(g, io.err, t1, x, y, z, 0, 0)?);
                    let v2 = f64::from(mri_get_vox_val(g, io.err, t2, x, y, z, 0, 0)?);
                    if 1.1 * v1 > v2 {
                        mri_set_vox_val(g, io.err, &mut seg, x, y, z, 0, 0.0, 0)?;
                        v = 0.0;
                        changed += 1;
                    }
                }
                labels.push(v as i32);
                bytes &= (0..256).contains(&(v as i32));
                // (the histograms round where the search cuts)
                cortex.push(is_cortex(nint(g, f64::from(v))));
            }
        }
    }
    Ok(Kept {
        seg,
        labels: if bytes {
            Labels::Bytes(labels.into_iter().map(|x| x as u8).collect())
        } else {
            Labels::Ints(labels)
        },
        cortex,
        changed,
        white_said: Vec::new(),
        maps: None,
    })
}

/// A volume whose distance map is wanted.
enum Of<'a> {
    This(&'a Mri),
    Own(Box<Mri>),
}

/// The signed distances to the voxels of each volume's label up to its limit
/// (`MRIdistanceTransform`), on the run's threads. FreeSurfer goes 100 voxels far; the numbers below
/// a nearer limit are the same, since the march takes the voxels in the order of their distance.
fn distances(g: &mut Globals, io: &mut Io, jobs: Vec<(Of, i32, f32)>) -> Result<Vec<Mri>, Fatal> {
    let workers = g.threads.clamp(1, jobs.len().max(1));
    let own = || {
        let mut own = g.clone();
        own.notices = Notices::new(g.notices.mode());
        own
    };
    let queue: Vec<_> = jobs
        .into_iter()
        .map(|j| Mutex::new(Some((j, own()))))
        .collect();
    let next = AtomicUsize::new(0);
    let env = io.env;
    let one = |mut g: Globals, of: &Mri, label: i32, limit: f32| {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let m = mri_distance_transform(
            &mut g,
            &mut out,
            &mut err,
            env,
            of,
            None,
            label,
            limit,
            DTRANS_MODE_SIGNED,
            None,
        )
        .map(|r| {
            let mut m = r.unwrap_new();
            m.outside_val = 100.0;
            m
        });
        (m, out, err, g.notices, g.errno)
    };
    let work = || {
        let mut done = Vec::new();
        loop {
            let k = next.fetch_add(1, Ordering::Relaxed);
            let Some(j) = queue.get(k) else { return done };
            let ((of, label, limit), g) = j.lock().expect("a job").take().expect("once");
            done.push((
                k,
                match &of {
                    Of::This(m) => one(g, m, label, limit),
                    Of::Own(m) => one(g, m, label, limit),
                },
            ));
        }
    };
    let mut done: Vec<_> = std::thread::scope(|s| {
        let others: Vec<_> = (1..workers).map(|_| s.spawn(work)).collect();
        let mut all = work();
        for o in others {
            all.extend(o.join().expect("a distance map"));
        }
        all
    });
    done.sort_by_key(|d| d.0);
    let mut maps = Vec::with_capacity(done.len());
    for (_, (m, out, err, notices, errno)) in done {
        let _ = io.out.write_all(&out);
        let _ = io.err.write_all(&err);
        g.notices.extend(notices.into_vec());
        g.errno = errno;
        maps.push(m?);
    }
    Ok(maps)
}

/// The voxels inside the surface where it is, in a volume of half the T2's voxels with 30 mm
/// around.
fn interior(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    t2: &Mri,
) -> Result<Mri, Fatal> {
    let half = f64::from(t2.xsize / 2.0);
    let pad = nint(g, f64::from(30.0 / t2.xsize));
    let mut m = mris_make_bounding_volume(g, io, mris, half)?;
    mris_fill_interior(g, sg, io, mris, half, Some(&mut m))?;
    mri_extract_region_and_pad(g, io.out, io.err, &mut m, None, pad)
}

/// [`interior`] of the white surface.
fn white_interior(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    t2: &Mri,
) -> Result<Mri, Fatal> {
    restore_vertex_positions(g, io, mris, WHITE_VERTICES)?;
    let m = interior(g, sg, io, mris, t2)?;
    restore_vertex_positions(g, io, mris, TMP2_VERTICES)?;
    Ok(m)
}

/// [`interior`] of the surface as it is, smoothed (its normals stay those of the smoothed one).
fn pial_interior(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    t2: &Mri,
) -> Result<Mri, Fatal> {
    average_vertex_positions(g, io, mris, 2)?;
    compute_metric_properties(g, sg, io, mris)?;
    let m = interior(g, sg, io, mris, t2)?;
    restore_vertex_positions(g, io, mris, TMP2_VERTICES)?;
    Ok(m)
}

/// Every vertex's range, from the cubes around it: each cube's once, on the run's threads, the
/// ones the quick way leaves (and the diagnostic vertex's) by the library; a limit not found
/// taken from the vertex before.
#[allow(clippy::too_many_arguments)]
fn all_ranges(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &Mris,
    t2: &Mri,
    kept: &Kept,
    whalf: i32,
    a: &Args,
    diag: Option<usize>,
    text: &mut String,
) -> Result<Vec<Range>, Fatal> {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let v = Volumes {
        t2,
        aseg: &kept.seg,
    };
    let rows = |g: &mut Globals, io: &mut Io, m: &Mri| -> Result<_, Fatal> {
        let map = mris_make_ras2voxel_map(g, io, m, mris)?;
        Ok(map.sras2vox.as_ref().and_then(rows4x4))
    };
    let (to_t2, to_seg) = (rows(g, io, t2)?, rows(g, io, &kept.seg)?);
    let voxel = |rows: &Option<[[f32; 4]; 4]>, vno: usize| -> Option<[f64; 3]> {
        let p = mris.vertex(vno);
        let x = mul_rows4(rows.as_ref()?, [p.x, p.y, p.z, 1.0]);
        let x = [f64::from(x[0]), f64::from(x[1]), f64::from(x[2])];
        x.iter().all(|x| x.abs() < 1e6).then_some(x)
    };
    let quick = Quick::new(t2, &kept.cortex, whalf, a);

    // the cubes, each once
    let round = |x: f64| (if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i32;
    let mut places: Vec<([i32; 3], u32)> = Vec::with_capacity(n);
    if quick.is_some() {
        for vno in 0..n {
            if mris.vertex(vno).ripflag == 0
                && diag != Some(vno)
                && let Some(x) = voxel(&to_t2, vno)
            {
                places.push((x.map(round), vno as u32));
            }
        }
    }
    places.sort_unstable();
    let mut cubes: Vec<[i32; 3]> = places.iter().map(|p| p.0).collect();
    cubes.dedup();
    let mut made: Vec<Option<[Range; 2]>> = vec![None; cubes.len()];
    if let Some(q) = &quick {
        // (short parts: the cubes near much cortex take longer)
        let parts = par::parts(g.threads, cubes.len());
        let items: Vec<_> = par::cut(&mut made, &parts)
            .into_iter()
            .map(|out| (out, Scratch::new(g)))
            .collect();
        let ends = par::run_parts(&parts, items, |lo, _, (out, mut s)| {
            for (i, r) in out.iter_mut().enumerate() {
                *r = q.range(&mut s, cubes[lo + i]);
            }
            (s.erange, s.beyond)
        });
        if ends.iter().any(|e| e.0) {
            g.errno = ERANGE;
        }
        if ends.iter().any(|e| e.1) {
            g.notices.add(
                &FS_22,
                "HISTOrobustGaussianFit: a count past the histogram's arrays read (0 used)",
            );
        }
    }
    let mut ranges: Vec<Option<Range>> = vec![None; n];
    let mut at = 0;
    for &(cube, vno) in &places {
        while cubes[at] != cube {
            at += 1;
        }
        let Some(r) = &made[at] else { continue };
        let mut near = false;
        if a.contrast == CONTRAST_FLAIR {
            let Some(x) = voxel(&to_seg, vno as usize) else {
                continue;
            };
            near = near_cerebellum(&kept.labels, sizes(&kept.seg), x.map(|x| x as i32));
        }
        ranges[vno as usize] = Some(r[usize::from(near)]);
    }

    let mut last = Range {
        max_in: Some(a.max_inside),
        max_out: Some(a.max_outside),
        ..Range::default()
    };
    let mut before = 0;
    let mut out = Vec::with_capacity(n);
    for (vno, r) in ranges.into_iter().enumerate() {
        if mris.vertex(vno).ripflag != 0 {
            out.push(last);
            continue;
        }
        let mut r = match r {
            Some(r) => r,
            None => {
                let say = (diag == Some(vno)).then_some(&mut *text);
                range_general(g, sg, io, dir, mris, vno, &v, whalf, a, say)?
            }
        };
        before += i32::from(r.before);
        r.max_in = r.max_in.or(last.max_in);
        r.max_out = r.max_out.or(last.max_out);
        last = r;
        out.push(r);
    }
    if before > 0 {
        g.notices.add(
            &FS_1874,
            format!("mris_place_surface --mmvol: {before} vertices whose darkest limit lies below the histogram (or without cortex within 7 mm): FreeSurfer reads the number before its list (0, or next to it)"),
        );
    }
    Ok(out)
}

/// `MRIcountValInNbhd(mri_aseg, 7, ...) > 0` for either cerebellar cortex: a voxel of it within 3
/// of `x` on each axis, the places clamped to the volume.
fn near_cerebellum(labels: &Labels, n: [i32; 3], x: [i32; 3]) -> bool {
    let axis = |k: usize| (x[k] - 3..=x[k] + 3).map(move |i| i.clamp(0, n[k] - 1) as usize);
    let (nx, ny) = (n[0] as usize, n[1] as usize);
    axis(2).any(|z| {
        axis(1).any(|y| {
            axis(0).any(|x| {
                labels
                    .get((z * ny + y) * nx + x)
                    .is_some_and(is_cerebellar_gm)
            })
        })
    })
}

/// `MRIScomputePialTargetLocationsMultiModal(mris, mri_T2, NULL, 0, ..., mri_T1)` (the module's
/// text): each vertex's target (`targx`, ...), its distance (`d`) and intensity (`val`), `val2`
/// the smoothing scale, `marked` whether the pial surface was found and `marked2` how often.
/// `aseg`: the segmentation; `t1`: the T1 volume; `keep`: what the scale before left. FS-1875:
/// without a segmentation, with volumes of other sizes than its own, or a volume of a type its
/// histograms do not take, FreeSurfer crashes; an error in larmorx, status 1.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn pial_targets(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    t2: &Mri,
    aseg: Option<&Mri>,
    t1: &Mri,
    a: &Args,
    keep: &mut Option<Kept>,
) -> Result<(), Fatal> {
    let start = std::time::Instant::now();
    let minutes = || g6(start.elapsed().as_secs_f64() / 60.0);
    let _ = io
        .out
        .write_all(b"starting MRIScomputePialTargetLocationsMultiModal()\n");
    let pix = f64::from((t2.xsize + t2.ysize + t2.zsize) / 3.0);
    let step = min(CPTL_SAMPLE_DIST, f64::from(t2.xsize / 2.0));
    let whalf = nint(g, 7.0 / pix);
    let _ = writeln!(
        io.out,
        "max_outward_dist = {}, sample_dist = {}, pix_size = {}, whalf = {whalf}\nT2_min_inside = {}, T2_max_inside {}, T2_min_outside = {}, T2_max_outside {}\ninside_peak_pct = {}, {}, outside_peak_pct = {}, {}\nwm_weight = {}, nlabels=0, contrast_type={}",
        g6(a.max_outward_dist),
        g6(step),
        g6(pix),
        g6(a.min_inside),
        g6(a.max_inside),
        g6(a.min_outside),
        g6(a.max_outside),
        g6(a.left_inside_pct),
        g6(a.right_inside_pct),
        g6(a.left_outside_pct),
        g6(a.right_outside_pct),
        g6(a.wm_weight),
        a.contrast
    );
    let _ = io.out.flush();
    let t1 = (a.contrast == CONTRAST_T2).then_some(t1);
    let wrong = match aseg {
        None => Some("no segmentation (--seg)".to_owned()),
        Some(s) if sizes(s) != sizes(t2) || t1.is_some_and(|t| sizes(s) != sizes(t)) => {
            Some(format!(
                "volumes of different sizes (the segmentation {:?}, the T2 or FLAIR {:?}, the T1 {:?})",
                sizes(s),
                sizes(t2),
                t1.map(sizes)
            ))
        }
        Some(_) if ![MRI_UCHAR, MRI_SHORT, MRI_USHRT, MRI_FLOAT].contains(&t2.mtype) => {
            Some("a T2 or FLAIR volume that is not of bytes, shorts or floats".to_owned())
        }
        Some(_) => None,
    };
    // (`reproduce`: FreeSurfer crashes at the first vertex's histogram)
    let mut crash = false;
    if let Some(what) = wrong {
        g.notices.add(
            &FS_1875,
            format!("mris_place_surface --mmvol: {what}: FreeSurfer does not check; it crashes (status 139) or reads what lies outside its volumes"),
        );
        if !g.notices.reproduce() {
            let _ = writeln!(io.err, "ERROR: --mmvol: {what}");
            return Err(Fatal::Exit(1));
        }
        crash = aseg.is_none_or(|s| sizes(s) == sizes(t2));
    }

    // the segmentation, the voxels inside the surfaces, the distances
    if keep.is_none()
        && let Some(aseg) = aseg
    {
        *keep = Some(segmentation(g, io, aseg, t2, t1)?);
    }
    if let Some(k) = keep.as_ref() {
        if t1.is_some() {
            let _ = writeln!(io.out, "Changed {} aseg cortex voxels to 0", k.changed);
        }
        let _ = writeln!(io.out, "Creating lowres distance volumes t={}", minutes());
        let _ = io.out.flush();
    }
    save_vertex_positions(g, io, mris, TMP2_VERTICES)?;
    let _ = writeln!(io.out, "Creating white distance volumes t={}", minutes());
    let _ = io.out.flush();
    let mut white = None;
    match keep.as_ref().filter(|k| k.maps.is_some()) {
        Some(k) => {
            let _ = io.out.write_all(&k.white_said);
        }
        None => {
            let mut said = Vec::new();
            let mut to = Io {
                out: &mut said,
                err: &mut *io.err,
                env: io.env,
            };
            let m = white_interior(g, sg, &mut to, mris, t2);
            let _ = io.out.write_all(&said);
            white = Some(m?);
            if let Some(k) = keep.as_mut() {
                k.white_said = said;
            }
        }
    }
    let _ = writeln!(io.out, "Creating pial distance volumes t={}", minutes());
    let _ = io.out.flush();
    let pial = pial_interior(g, sg, io, mris, t2)?;
    let f1 = |x: f64| fmt_f(x, 2, 1);
    let _ = writeln!(
        io.out,
        "locating cortical regions not in interior range [{} --> {}], and not in exterior range [{} --> {}]",
        f1(a.min_inside),
        f1(a.max_inside),
        f1(a.min_outside),
        f1(a.max_outside)
    );
    let _ = io.out.flush();
    let _ = writeln!(
        io.out,
        "t = {}\nStarting loop over {} vertices",
        minutes(),
        mris.nvertices
    );

    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let Some(kept) = keep.as_mut().filter(|_| !crash) else {
        let first = (0..n).find(|&v| mris.vertex(v).ripflag == 0).unwrap_or(0);
        for vno in (0..=first).step_by(20000) {
            let _ = writeln!(io.out, "   vno = {vno}, t = {}", minutes());
        }
        let _ = io.out.flush();
        if let Some(k) = keep.as_ref() {
            // (the histogram's own message, with the `errno` the distance maps' roots leave)
            g.errno = EDOM;
            let region = region(g, sg, io, mris, first, t2, whalf)?;
            let label = Left_Cerebral_Cortex;
            mri_histogram_label_region(g, io.err, t2, &k.seg, &region, label, 0)?;
        }
        return Err(Fatal::Exit(139));
    };
    // how far the maps go, in voxels, and the distances (mm) up to which they are FreeSurfer's
    let half = pial.xsize;
    let mut far = [NEAR_SEG, NEAR_SURF];
    if NEAR_SURF * half < 6.0 || NEAR_SEG * kept.seg.xsize < 15.0 {
        far = [100.0; 2];
    }
    let sure = [
        f64::from(far[0] * kept.seg.xsize) - 2.0,
        f64::from(0.9 * far[1] * half),
    ];
    let mut jobs = vec![(Of::Own(Box::new(pial)), 1, far[1])];
    if let Some(w) = white {
        jobs.push((Of::Own(Box::new(w)), 1, far[1]));
        jobs.push((Of::This(&kept.seg), Left_Cerebral_Cortex, far[0]));
        jobs.push((Of::This(&kept.seg), Right_Cerebral_Cortex, far[0]));
    }
    let mut maps = distances(g, io, jobs)?;
    if maps.len() == 4 {
        let rest = maps.split_off(1);
        kept.maps = Some(rest.try_into().expect("three maps"));
    }
    let pial = maps.pop().expect("the pial map");
    let kept = &*kept;
    let [white, lh, rh] = kept.maps.as_ref().expect("made above");

    let diag = usize::try_from(g.gdiag_no).ok().filter(|&d| d < n);
    let mut text = String::new();
    let ranges = all_ranges(g, sg, io, dir, mris, t2, kept, whalf, a, diag, &mut text)?;

    let search = Search {
        mris,
        a,
        step,
        aseg_size: f64::from(kept.seg.xsize),
        pial_size: f64::from(pial.xsize),
    };
    let vols = [t2, white, &pial, &kept.seg, lh, rh];
    let mut read = Vec::with_capacity(6);
    for m in vols {
        let map = mris_make_ras2voxel_map(g, io, m, mris)?;
        read.push((
            m,
            VolumeSampler::new(m),
            map.sras2vox.as_ref().and_then(rows4x4),
        ));
    }
    let straight = Straight {
        vols: read.try_into().ok().expect("six volumes"),
        labels: &kept.labels,
        sure,
    };
    let mut found: Vec<Option<Found>> = vec![None; n];
    let ps = par::parts(g.threads, n);
    par::run_parts(&ps, par::cut(&mut found, &ps), |lo, _, out| {
        for (i, f) in out.iter_mut().enumerate() {
            let vno = lo + i;
            let v = mris.vertex(vno);
            *f = if v.ripflag != 0 {
                Some(Found {
                    targ: [v.x, v.y, v.z],
                    set: None,
                })
            } else if diag == Some(vno) {
                None
            } else {
                search.vertex(&mut &straight, vno, &ranges[vno], None).ok()
            };
        }
    });
    if found.iter().any(Option::is_none) {
        // the few that look farther than the maps go, on FreeSurfer's own
        drop(pial);
        let mut quiet = std::io::sink();
        let mut to = Io {
            out: &mut quiet,
            err: &mut *io.err,
            env: io.env,
        };
        let w = white_interior(g, sg, &mut to, mris, t2)?;
        let p = pial_interior(g, sg, &mut to, mris, t2)?;
        let seg = &kept.seg;
        let jobs = vec![
            (Of::Own(Box::new(p)), 1, 100.0),
            (Of::Own(Box::new(w)), 1, 100.0),
            (Of::This(seg), Left_Cerebral_Cortex, 100.0),
            (Of::This(seg), Right_Cerebral_Cortex, 100.0),
        ];
        let maps = distances(g, io, jobs)?;
        let search = Search {
            mris,
            a,
            step,
            aseg_size: f64::from(seg.xsize),
            pial_size: f64::from(maps[0].xsize),
        };
        for (vno, f) in found.iter_mut().enumerate() {
            if f.is_some() {
                continue;
            }
            let mut l = General {
                g: &mut *g,
                sg: &mut *sg,
                io: &mut *io,
                mris,
                vols: [t2, &maps[1], &maps[0], seg, &maps[2], &maps[3]],
            };
            let say = (diag == Some(vno)).then_some(&mut text);
            *f = Some(search.vertex(&mut l, vno, &ranges[vno], say)?);
        }
    }

    let (mut num_in, mut num_out) = (0, 0);
    for (vno, f) in found.into_iter().enumerate() {
        if vno % 20000 == 0 {
            let _ = writeln!(io.out, "   vno = {vno}, t = {}", minutes());
            let _ = io.out.flush();
        }
        if diag == Some(vno) {
            let _ = io.out.write_all(text.as_bytes());
        }
        let f = f.expect("every vertex's");
        let v = mris.vertex_mut(vno);
        [v.targx, v.targy, v.targz] = f.targ;
        let Some(s) = f.set else { continue };
        num_in += i32::from(s.inside);
        num_out += i32::from(s.out);
        v.val = s.val;
        v.val2 = a.pial_sigma as f32;
        v.d = s.d;
        if let Some(m) = s.marked {
            v.marked = m as _;
        }
        v.marked2 = v.marked2.wrapping_add(i32::from(s.more) as _);
    }
    let _ = writeln!(io.out, "CPTL: t = {}", minutes());
    let _ = io.out.flush();
    let _ = writeln!(
        io.out,
        "{} surface locations found to contain inconsistent values ({num_in} in, {num_out} out)",
        num_in + num_out
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{General, Io, Look, Mris, SurfGlobals};
    use larmorx_core::defects::{FS_2254, UpstreamDefects};
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_core::run::Environment;
    use larmorx_freesurfer_mri::mri::{MRI_UCHAR, mri_alloc};

    /// FS-2254: past the last column FreeSurfer reads the next row's first voxel, past the last row the next slice's,
    /// past the last voxel of all memory (0 here); by default there is no label past the end. Below 0 there is none in
    /// both modes.
    #[test]
    fn the_label_past_the_end() {
        let (mut out, mut err) = (std::io::sink(), std::io::sink());
        let env = Environment::default();
        for (mode, past) in [
            (UpstreamDefects::Reproduce, [4, 7, 10, 0]),
            (UpstreamDefects::Fix, [0; 4]),
        ] {
            let mut g = Globals::new(mode);
            let mut sg = SurfGlobals::default();
            let mut m =
                mri_alloc(&mut g, &mut out, &mut err, 3, 2, 2, MRI_UCHAR).expect("a volume");
            for (k, v) in m.chunk.as_mut().expect("voxels").iter_mut().enumerate() {
                *v = k as u8 + 1;
            }
            let mris = Mris::default();
            let mut io = Io {
                out: &mut out,
                err: &mut err,
                env: &env,
            };
            let mut l = General {
                g: &mut g,
                sg: &mut sg,
                io: &mut io,
                mris: &mris,
                vols: [&m; 6],
            };
            let mut label = |x| l.label(x).expect("a label");
            assert_eq!(label([2, 1, 1]), 12);
            assert_eq!(label([-1, 1, 1]), 0);
            assert_eq!(label([3, -1, 1]), 0);
            assert!(!l.g.notices.contains(&FS_2254));
            let mut label = |x| l.label(x).expect("a label");
            let at = [[3, 0, 0], [0, 2, 0], [3, 0, 1], [0, 0, 2]].map(&mut label);
            assert_eq!(at, past, "{mode:?}");
            assert!(l.g.notices.contains(&FS_2254));
        }
    }
}
