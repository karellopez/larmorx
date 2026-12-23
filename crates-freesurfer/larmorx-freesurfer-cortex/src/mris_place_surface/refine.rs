// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The pial surface's targets on several volumes (`--mm-refine`):
//! `resurf/Code/mris_multimodal_refinement.h`, `MRIS_MultimodalRefinement` (relay 81 of track D):
//! `SegmentWM`, `SegmentVessel`, `GetMeanAndVariance`, `getTarget` and the calls of
//! `mris_place_surface.cpp` 776-836.
//!
//! White matter and vessels are marked from two volumes' intensities (or white matter alone from
//! the segmentation); each vertex's cortex is described by the mean and the spread of the
//! intensities between the two surfaces within nine links of it; along the vertex's normal, from
//! 4.8 mm inside to 4.8 mm outside (farther while it still looks like cortex, to 19.2 mm), the
//! target is the place of steepest intensity after which nothing looks like cortex, unless a
//! structure, a vessel or the other hemisphere is met before. A vertex within 1 mm of its white one,
//! or whose normal's next 2 mm are nearest to vertices that are not its neighbours, is frozen.
//!
//! Speed (larmorx's arrangement, the same bits): a vertex's intensities, its neighbourhood, its
//! line through the volumes and its search are made on the run's threads; the two things a vertex
//! takes from the ones before it (which of them are frozen, what their longer lines left in the
//! lists) are settled in order between them.
//!
//! Defects: FS-1877 (what is not checked), FS-1878 (the lines' lists keep the values of vertices
//! before), FS-1879 (the vertices the search for the next fold does not see), FS-1880 (a number
//! before a list printed), FS-1881 (a standard deviation where the variance belongs).

use std::collections::BTreeMap;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1877, FS_1878, FS_1879};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, mul_rows4, rows4x4};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri, mri_alloc};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nearest::VertexGrid;
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::sras::sras2vox_matrix;
use larmorx_freesurfer_surf::views::CURRENT_VERTICES;
use larmorx_freesurfer_volume::coords::{index_not_in_volume, surface_ras_from_voxel};
use larmorx_freesurfer_volume::deriv::sample_volume_derivative_scale;
use larmorx_freesurfer_volume::linederiv::LineDerivative;
use larmorx_freesurfer_volume::sample::{
    SAMPLE_NEAREST, VolumeSampler, sample_volume, sample_volume_frame_type,
};

use super::options::{CONTRAST_FLAIR, CONTRAST_T1, CONTRAST_T2};

/// `SetNumberOfSteps(12)`, `SetStep(.4)`, `SetGradientSigma(.3)`: the steps on either side of a
/// vertex, their length in voxels, the derivatives' scale.
const STEPS: usize = 12;
const STEP: f32 = 0.4;
const SIGMA: f32 = 0.3;
/// The lists' length: five times the steps, and one.
const SIZE: usize = STEPS * 5 + 1;
/// `MHTcreateVertexTable_Resolution(surf, CURRENT_VERTICES, 10)`.
const TABLE_RES: f32 = 10.0;
/// `GetMeanAndVariance`'s `numberOfHops`: the vertex and those up to nine links away.
const HOPS: usize = 10;
/// The vertices whose lines are held at once.
const BLOCK: usize = 8192;

type D3 = [f64; 3];
type Rows = [[f32; 4]; 4];

fn g6(x: f64) -> String {
    cfmt::g(x, 6)
}

fn sizes(m: &Mri) -> [i32; 3] {
    [m.vg.width, m.vg.height, m.vg.depth]
}

/// A 4 x 4 matrix times a point, in `float`.
#[inline]
fn through(rows: &Rows, p: [f32; 3]) -> D3 {
    let x = mul_rows4(rows, [p[0], p[1], p[2], 1.0]);
    [f64::from(x[0]), f64::from(x[1]), f64::from(x[2])]
}

/// The volumes the search reads.
struct Volumes<'a> {
    /// The images, by contrast (`mmvols`' order).
    images: Vec<&'a Mri>,
    seg: &'a Mri,
    /// `whiteMR`, `vesselMR`: 1 where white matter, where a vessel is.
    white: Mri,
    vessel: Mri,
}

/// What an image says of each vertex's cortex: the mean, and the spread FreeSurfer calls a variance.
type Stats = Vec<[f32; 2]>;

/// The white matter and the vessels, 1 in volumes like `invol` (`SegmentWM`, `SegmentVessel`): from
/// the intensities of a T1 (`t1`) and a second volume of contrast `contrast`; with a contrast
/// below 0 the white matter is `second`'s, a segmentation, and nothing is a vessel.
fn segment(
    g: &mut Globals,
    io: &mut Io,
    invol: &Mri,
    t1: &Mri,
    second: &Mri,
    contrast: i32,
) -> Result<(Mri, Mri), Fatal> {
    let [w, h, d] = sizes(invol);
    let new = |g: &mut Globals, io: &mut Io| -> Result<Mri, Fatal> {
        let mut m = mri_alloc(g, io.out, io.err, w, h, d, MRI_UCHAR)?;
        m.outside_val = invol.outside_val;
        Ok(m)
    };
    let (mut white, mut vessel) = (new(g, io)?, new(g, io)?);
    let flair = contrast == CONTRAST_FLAIR;
    let (mult, max) = if flair {
        (1.0f32, 50.0f32)
    } else {
        (1.4, 80.0)
    };
    let [w1, h1, d1] = sizes(t1);
    for z in 0..d1 {
        for y in 0..h1 {
            for x in 0..w1 {
                let a = mri_get_vox_val(g, io.err, t1, x, y, z, 0, 0)?;
                let b = mri_get_vox_val(g, io.err, second, x, y, z, 0, 0)?;
                let (is_white, is_vessel) = if contrast < 0 {
                    (b == 2.0 || b == 41.0, false)
                } else {
                    let sum = a + b;
                    (
                        1.3 * f64::from(a) > f64::from(b) && sum >= 180.0 && a > 80.0 && b > 80.0,
                        (mult * a > b && sum < 180.0)
                            || (a < max && b < max)
                            || (a > 110.0 && b > 110.0),
                    )
                };
                if is_white {
                    mri_set_vox_val(g, io.err, &mut white, x, y, z, 0, 1.0, 0)?;
                }
                if is_vessel {
                    mri_set_vox_val(g, io.err, &mut vessel, x, y, z, 0, 1.0, 0)?;
                }
            }
        }
    }
    Ok((white, vessel))
}

/// How the volumes are read: straight, on any thread ([`Straight`]), or by the library's functions
/// ([`General`]).
trait Look {
    type E;
    /// `MRIsampleVolume` of the image `k`.
    fn image(&mut self, k: usize, p: D3) -> Result<f64, Self::E>;
    /// `MRIsampleVolume` of the white matter.
    fn white(&mut self, p: D3) -> Result<f64, Self::E>;
    /// `MRIsampleVolume` of the vessels.
    fn vessel(&mut self, p: D3) -> Result<f64, Self::E>;
    /// `fabs(MRIsampleVolumeDerivativeScale)` of the image `k` along `n`.
    fn slope(&mut self, k: usize, p: D3, n: D3) -> Result<f64, Self::E>;
    /// `MRIsampleVolumeFrameType(segmentation, ..., SAMPLE_NEAREST)`.
    fn label(&mut self, p: D3) -> Result<f64, Self::E>;
}

/// A point only the library's functions read.
struct Late;

/// A volume and its sampler.
type Reading<'a> = (&'a Mri, VolumeSampler<'a>);

/// The volumes read straight.
struct Straight<'a> {
    images: Vec<(Reading<'a>, LineDerivative<'a>)>,
    white: Reading<'a>,
    vessel: Reading<'a>,
    seg: Reading<'a>,
}

impl<'a> Straight<'a> {
    fn new(libm: &Libm, v: &'a Volumes) -> Option<Straight<'a>> {
        let read = |m: &'a Mri| Some((m, VolumeSampler::new(m)?));
        Some(Straight {
            images: v
                .images
                .iter()
                .map(|&m| Some((read(m)?, LineDerivative::new(libm, m, f64::from(SIGMA))?)))
                .collect::<Option<_>>()?,
            white: read(&v.white)?,
            vessel: read(&v.vessel)?,
            seg: read(v.seg)?,
        })
    }
}

#[inline]
fn read((mri, s): &Reading, p: D3) -> Result<f64, Late> {
    s.try_sample(mri, p[0], p[1], p[2], 0).ok_or(Late)
}

impl Look for &Straight<'_> {
    type E = Late;

    #[inline]
    fn image(&mut self, k: usize, p: D3) -> Result<f64, Late> {
        read(&self.images[k].0, p)
    }

    #[inline]
    fn white(&mut self, p: D3) -> Result<f64, Late> {
        read(&self.white, p)
    }

    #[inline]
    fn vessel(&mut self, p: D3) -> Result<f64, Late> {
        read(&self.vessel, p)
    }

    #[inline]
    fn slope(&mut self, k: usize, p: D3, n: D3) -> Result<f64, Late> {
        self.images[k].1.at(p, n).map(f64::abs).ok_or(Late)
    }

    #[inline]
    fn label(&mut self, p: D3) -> Result<f64, Late> {
        let (mri, _) = &self.seg;
        if !p.iter().all(|x| x.abs() < 1e9) {
            return Err(Late);
        }
        if index_not_in_volume(mri, p[0], p[1], p[2]) == 1 {
            return Ok(mri.outside_val);
        }
        // (`nint`, then into the volume)
        let n = sizes(mri);
        let near = |k: usize| {
            let x = p[k];
            let i = (if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i32;
            f64::from(i.clamp(0, n[k] - 1))
        };
        read(&self.seg, [near(0), near(1), near(2)])
    }
}

/// The volumes read by the library's functions.
struct General<'a, 'b, 'c> {
    g: &'a mut Globals,
    io: &'a mut Io<'c>,
    v: &'b Volumes<'b>,
}

impl General<'_, '_, '_> {
    fn trilinear(&mut self, m: &Mri, p: D3) -> f64 {
        let mut x = 0.0;
        sample_volume(self.g, self.io.err, m, p[0], p[1], p[2], &mut x);
        x
    }
}

impl Look for General<'_, '_, '_> {
    type E = Fatal;

    fn image(&mut self, k: usize, p: D3) -> Result<f64, Fatal> {
        let v = self.v;
        Ok(self.trilinear(v.images[k], p))
    }

    fn white(&mut self, p: D3) -> Result<f64, Fatal> {
        let v = self.v;
        Ok(self.trilinear(&v.white, p))
    }

    fn vessel(&mut self, p: D3) -> Result<f64, Fatal> {
        let v = self.v;
        Ok(self.trilinear(&v.vessel, p))
    }

    fn slope(&mut self, k: usize, p: D3, n: D3) -> Result<f64, Fatal> {
        let mut x = 0.0;
        let (m, s) = (self.v.images[k], f64::from(SIGMA));
        sample_volume_derivative_scale(
            self.g,
            self.io.err,
            m,
            p[0],
            p[1],
            p[2],
            n[0],
            n[1],
            n[2],
            &mut x,
            s,
        )?;
        Ok(x.abs())
    }

    fn label(&mut self, p: D3) -> Result<f64, Fatal> {
        let mut x = 0.0;
        let (err, m) = (&mut *self.io.err, self.v.seg);
        sample_volume_frame_type(self.g, err, m, p[0], p[1], p[2], 0, SAMPLE_NEAREST, &mut x);
        Ok(x)
    }
}

/// The intensities of an image between a vertex's two surfaces that look like cortex (at most
/// three: a half, a quarter and a sixth of the way in).
#[derive(Clone, Copy, Default)]
struct Inner {
    n: u8,
    vals: [f64; 3],
}

fn inner<L: Look>(
    l: &mut L,
    k: usize,
    rows: &Rows,
    mris: &Mris,
    vno: usize,
) -> Result<Inner, L::E> {
    let v = mris.vertex(vno);
    let d = [v.x - v.whitex, v.y - v.whitey, v.z - v.whitez];
    let mut out = Inner::default();
    for i in [2.0f32, 4.0, 6.0] {
        let p = through(rows, [v.x - d[0] / i, v.y - d[1] / i, v.z - d[2] / i]);
        let val = l.image(k, p)?;
        let white = l.white(p)?;
        if val > 30.0 && val < 300.0 && white < 0.3 {
            out.vals[usize::from(out.n)] = val;
            out.n += 1;
        }
    }
    Ok(out)
}

/// The vertices up to [`HOPS`]` - 1` links around one, in `SetSurfHopList`'s order.
struct Around {
    seen: Vec<u32>,
    turn: u32,
    list: Vec<u32>,
}

impl Around {
    fn new(n: usize) -> Around {
        Around {
            seen: vec![0; n],
            turn: 0,
            list: Vec::new(),
        }
    }

    fn of(&mut self, mris: &Mris, vno: usize) -> &[u32] {
        self.turn += 1;
        let turn = self.turn;
        self.list.clear();
        self.list.push(vno as u32);
        self.seen[vno] = turn;
        let mut from = 0;
        for _ in 1..HOPS {
            let to = self.list.len();
            for k in from..to {
                for &n in links(mris, self.list[k] as usize) {
                    let s = &mut self.seen[n as usize];
                    if *s != turn {
                        *s = turn;
                        self.list.push(n as u32);
                    }
                }
            }
            from = to;
        }
        &self.list
    }
}

/// A vertex's neighbours one link away.
#[inline]
fn links(mris: &Mris, vno: usize) -> &[i32] {
    let t = mris.topology(vno);
    let n = usize::try_from(t.vnum).unwrap_or(0);
    &t.v.as_deref().unwrap_or(&[])[..n]
}

/// The mean of the values around a vertex and the square root of their variance, which FreeSurfer
/// uses as the variance (FS-1881).
fn mean_and_spread(values: &[Inner], around: &[u32], grey: &mut Vec<f32>) -> [f32; 2] {
    grey.clear();
    let mut mean = 0.0f64;
    for &v in around {
        let v = &values[v as usize];
        for &x in &v.vals[..usize::from(v.n)] {
            grey.push(x as f32);
            mean += x;
        }
    }
    let n = grey.len() as f64;
    mean /= n;
    let mut var = 0.0f64;
    for &x in &*grey {
        let d = f64::from(x) - mean;
        var += d * d;
    }
    [mean as f32, (var / n).sqrt() as f32]
}

/// What the volumes hold along a vertex's normal: the first `len` places were read.
#[derive(Clone)]
struct Line {
    len: usize,
    slope: [f32; SIZE],
    /// How much a place looks like the vertex's cortex.
    p: [f32; SIZE],
    white: [f32; SIZE],
    vessel: [f32; SIZE],
    seg: [f32; SIZE],
}

impl Line {
    const EMPTY: Line = Line {
        len: 0,
        slope: [0.0; SIZE],
        p: [0.0; SIZE],
        white: [0.0; SIZE],
        vessel: [0.0; SIZE],
        seg: [0.0; SIZE],
    };
}

/// A vertex's place in the first image's voxels and its normal there, of length 1.
#[derive(Clone, Copy, Default)]
struct Ray {
    at: D3,
    n: D3,
}

impl Ray {
    fn new(rows: &Rows, mris: &Mris, vno: usize) -> Ray {
        let v = mris.vertex(vno);
        let at = through(rows, [v.x, v.y, v.z]);
        let to = through(rows, [v.x + v.nx, v.y + v.ny, v.z + v.nz]);
        let n: D3 = std::array::from_fn(|k| to[k] - at[k]);
        let len = f64::from((n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() as f32);
        Ray {
            at,
            n: n.map(|x| x / len),
        }
    }

    /// The place `t` steps out, in `float`.
    #[inline]
    fn place(&self, t: i32) -> [f32; 3] {
        std::array::from_fn(|k| (self.at[k] + self.n[k] * f64::from(t) * f64::from(STEP)) as f32)
    }
}

/// The least a place must look like cortex: `1 / 10^p`, and `1 / 10^(p / 3)`.
#[derive(Clone, Copy)]
struct Least {
    p: f64,
    third: f64,
}

/// The volumes along the vertex's ray, from [`STEPS`] steps inside it: to as many outside, and on
/// while the place before looks like cortex; two places in a row that look nothing like it, after
/// one that does, end it.
fn line<L: Look>(
    l: &mut L,
    libm: &Libm,
    ray: &Ray,
    stats: &[Stats],
    vno: usize,
    least: Least,
    out: &mut Line,
) -> Result<(), L::E> {
    out.slope = [0.0; SIZE];
    out.p = [0.0; SIZE];
    let images = stats.len() as f64;
    let (mut like, mut nothing) = (false, 0);
    let mut i = 0;
    while i <= 2 * STEPS || (i < SIZE && f64::from(out.p[i - 1]) > least.p) {
        let x = ray.place(i as i32 - STEPS as i32).map(f64::from);
        let white = l.white(x)?;
        out.vessel[i] = l.vessel(x)? as f32;
        out.white[i] = white as f32;
        out.seg[i] = l.label(x)? as f32;
        for (k, s) in stats.iter().enumerate() {
            let val = l.image(k, x)?;
            let slope = l.slope(k, x, ray.n)?;
            let [mean, spread] = s[vno];
            let d = val - f64::from(mean);
            let p = libm.exp(-(d * d) / f64::from(2.0 * spread)) as f32;
            out.slope[i] = (f64::from(out.slope[i]) + slope / images) as f32;
            out.p[i] = (f64::from(out.p[i]) + (1.0 - white) * f64::from(p)) as f32;
        }
        let p = out.p[i];
        i += 1;
        if p > 0.5 {
            like = true;
        }
        if like && p == 0.0 {
            nothing += 1;
        } else {
            nothing = 0;
        }
        if nothing == 2 {
            break;
        }
    }
    out.len = i;
    Ok(())
}

/// The target along a vertex's line: the step it lies at (`None`: the vertex's own place), and
/// whether the search read past what the line's own places hold.
fn target(l: &Line, least: Least) -> (Option<usize>, bool) {
    let mut best = 0.0f32;
    let mut found = None;
    let (mut last, mut zeros) = (0i32, 0);
    let mut past = false;
    // (FreeSurfer counts the structures and the other hemisphere's places met; the search ends
    // with the first of either)
    let mut i = 1;
    while i < STEPS + 1 || (f64::from(l.p[i - 1]) > least.p && i < SIZE - 1) {
        past |= i + 1 >= l.len;
        let label = l.seg[i] as i32;
        let next = l.seg[i + 1];
        let own_white = label == 2 || label == 41;
        let touched = matches!(label, 53 | 17 | 16 | 47 | 8)
            || (!own_white
                && f64::from(l.white[i]) < 0.1
                && f64::from(l.vessel[i + 1]) > 0.1
                && f64::from(l.white[i + 1]) < 0.01);
        let crossed = !touched
            && ((next > 1000.0 && last > 1000 && (next - last as f32).abs() > 900.0)
                || (next == 42.0 && last == 3)
                || (next == 3.0 && last == 42));
        if label == 0 {
            zeros += 1;
        }
        let slope = l.slope[i];
        if (slope > best && f64::from(l.p[i]) > least.p)
            || touched
            || (crossed && f64::from(slope) * 1.5 > f64::from(best))
            || (crossed && zeros < 3 && best < 5.0)
        {
            let mut w = i;
            let mut good = true;
            while w > 0 && good && (f64::from(l.p[w - 1]) < least.third || w == i) {
                good = l.p[w - 1] >= l.p[w] && f64::from(l.vessel[w]) < 0.1;
                w -= 1;
            }
            // (before the list FreeSurfer reads the upper half of its size: 0)
            let before = if w > 0 { l.p[w - 1] } else { 0.0 };
            let cortex = f64::from(before) > least.third || good;
            if (cortex || (touched && f64::from(l.p[i - 1]) > 0.0001)) && !own_white {
                best = slope;
                found = Some(i);
            }
        }
        if touched || crossed {
            break;
        }
        if label != 0 {
            last = label;
            zeros = 0;
        }
        i += 1;
    }
    (found, past)
}

/// The four points of a vertex's normal, half a millimetre apart, whose nearest vertices tell
/// whether the next fold is near.
fn ahead(mris: &Mris, vno: usize) -> [[f32; 3]; 4] {
    let v = mris.vertex(vno);
    let n = [v.nx, v.ny, v.nz].map(f64::from);
    let sum = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let at = [v.x, v.y, v.z];
    std::array::from_fn(|t| {
        let far = (t + 1) as f64 * 0.5;
        std::array::from_fn(|k| (f64::from(at[k]) + far * n[k] / sum) as f32)
    })
}

/// The answer of a vertex's search that must be asked again of the table.
const ASK: i32 = -2;

/// How many of the four points ahead of each vertex are nearest to a vertex that is not its
/// neighbour, and how many vertices far from their white one are frozen so. A vertex looks past
/// the vertices that were ripped when the table was made, itself, and those before it that will not
/// move (FS-1879; `all`, to measure it: past none but itself). The vertices' rip flags are left as
/// the search sets them: 0 for a vertex that will move, else 1.
fn next_fold(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    all: bool,
) -> Result<(Vec<u8>, usize), Fatal> {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    if all {
        for v in 0..n {
            mris.vertex_mut(v).ripflag = 0;
        }
    }
    let table = Mht::create_vertex_table_resolution(g, io.err, mris, CURRENT_VERTICES, TABLE_RES)?;
    let grid = VertexGrid::new(mris);
    let far: Vec<bool> = (0..n)
        .map(|vno| {
            let v = mris.vertex(vno);
            let sq = |a: f32, b: f32| {
                let d = f64::from(a - b);
                (d * d) as f32
            };
            sq(v.x, v.whitex) + sq(v.y, v.whitey) + sq(v.z, v.whitez) > 1.0
        })
        .collect();
    // every search as if every far vertex moved
    let mut nearest = vec![[ASK; 4]; n];
    let ps = par::parts(g.threads, n);
    {
        let (mris, far, grid) = (&*mris, &far, &grid);
        par::run_parts(&ps, par::cut(&mut nearest, &ps), |lo, _, out| {
            for (i, near) in out.iter_mut().enumerate() {
                let vno = (lo + i) as i32;
                let seen = |v: i32| v > vno || (v < vno && (all || far[v as usize]));
                *near = ahead(mris, lo + i).map(|p| {
                    grid.closest_seen(f64::from(TABLE_RES), p, seen)
                        .unwrap_or(ASK)
                });
            }
        });
    }
    // then in order: a search that found a vertex that will not move is made again
    let mut frozen = vec![false; n];
    let mut folds = vec![0u8; n];
    for vno in 0..n {
        mris.vertex_mut(vno).ripflag = 1;
        let mut dmin = 0;
        for (t, &guess) in nearest[vno].iter().enumerate() {
            let gone = |v: i32| usize::try_from(v).is_ok_and(|v| v < vno && frozen[v]);
            let near = if guess == ASK || (!all && gone(guess)) {
                let p = ahead(mris, vno)[t];
                table.find_closest_vertex_no_xyz(g, io.err, mris, p)?.0
            } else {
                guess
            };
            // (FreeSurfer never takes vertex 0 for another fold's)
            if near > 0 && !links(mris, vno).contains(&near) {
                dmin += 1;
            }
        }
        folds[vno] = dmin;
        frozen[vno] = far[vno] && dmin > 3;
        let moves = far[vno] && dmin <= 3;
        mris.vertex_mut(vno).ripflag = u8::from(!moves && !all) as _;
    }
    if all {
        for vno in 0..n {
            mris.vertex_mut(vno).ripflag = u8::from(!far[vno] || frozen[vno]) as _;
        }
    }
    let frozen = frozen.iter().filter(|&&f| f).count();
    Ok((folds, frozen))
}

/// The first line of `GetMeanAndVariance`'s numbers for the vertex -1 (FS-1880): the size the
/// allocator keeps before a list that grew to `n` pairs, its lower half as a `float`, and its
/// upper half, 0.
fn before_the_list(n: usize) -> String {
    let bytes = 8 * n.max(1).next_power_of_two();
    let chunk = ((bytes + 8 + 15) & !15).max(32) | 1;
    format!(
        " ah {} {}",
        g6(f64::from(f32::from_bits(chunk as u32))),
        g6(f64::from(f32::from_bits((chunk >> 32) as u32)))
    )
}

/// `MRISsurfaceRASToVoxel`'s matrix for the volume `m`.
fn to_voxel(g: &mut Globals, io: &mut Io, mris: &Mris, m: &Mri) -> Result<Rows, Fatal> {
    let rows = |m: Option<Matrix>| m.as_ref().and_then(rows4x4);
    // (a matrix FreeSurfer refuses ends its program at the first point)
    rows(sras2vox_matrix(g, io, mris, m)?).ok_or(Fatal::Exit(1))
}

/// Why FreeSurfer would crash, or read outside a volume, with these inputs (FS-1877).
fn wrong(vols: &BTreeMap<i32, Option<Mri>>, seg: Option<&Mri>, invol: &Mri) -> Option<String> {
    if vols.is_empty() {
        return Some("no volume given".to_owned());
    }
    if vols.values().any(Option::is_none) {
        return Some("a volume that could not be read".to_owned());
    }
    let Some(seg) = seg else {
        return Some("no segmentation (--seg)".to_owned());
    };
    let all: Vec<&Mri> = vols.values().flatten().chain([seg]).collect();
    if let Some(m) = all.iter().find(|m| sizes(m) != sizes(invol)) {
        return Some(format!(
            "volumes of different sizes ({:?} and the input volume's {:?})",
            sizes(m),
            sizes(invol)
        ));
    }
    if all.iter().any(|m| VolumeSampler::new(m).is_none()) {
        return Some("a volume that is not of bytes, shorts, ints or floats".to_owned());
    }
    None
}

/// `mris_place_surface.cpp` 777-836: the white matter and the vessels marked, every vertex's
/// target (`targx`, ...) and rip flag set, `curv` the number of its points ahead that lie in
/// another fold. `vols`: `--mm-refine`'s volumes by contrast; `invol`: the input volume, the T1
/// where none was given; `min_p`: `--mm-min-p-grey`; `sees_all`: FS-1879 corrected, to measure it
/// (no option sets it).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn refine_targets(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    vols: &BTreeMap<i32, Option<Mri>>,
    seg: Option<&Mri>,
    invol: &Mri,
    min_p: f32,
    sees_all: bool,
) -> Result<(), Fatal> {
    let _ = writeln!(io.out, "UseMMRefine, num vols{}", vols.len());
    let _ = io.out.flush();
    if let Some(what) = wrong(vols, seg, invol) {
        g.notices.add(
            &FS_1877,
            format!("mris_place_surface --mm-refine: {what}: FreeSurfer does not check; it crashes (status 139) or reads what lies outside its volumes"),
        );
        if !g.notices.reproduce() {
            let _ = writeln!(io.err, "ERROR: --mm-refine: {what}");
            return Err(Fatal::Exit(1));
        }
    }
    let get = |c: i32| vols.get(&c).and_then(Option::as_ref);
    let contrast = [CONTRAST_T2, CONTRAST_FLAIR]
        .into_iter()
        .find(|c| vols.contains_key(c));
    let t1 = match (contrast, vols.contains_key(&CONTRAST_T1)) {
        (Some(_), false) => Some(invol),
        _ => get(CONTRAST_T1),
    };
    let second = contrast.map_or(seg, get);
    let contrast = contrast.unwrap_or(-1);
    let (Some(t1), Some(second)) = (t1, second) else {
        return Err(Fatal::Exit(139));
    };
    // (`reproduce`: volumes of other sizes are read where they hold what is read)
    let fits = |m: &Mri| (0..3).all(|k| sizes(t1)[k] <= sizes(m)[k]);
    if !fits(second) || !fits(invol) {
        return Err(Fatal::Exit(139));
    }
    let (white, vessel) = segment(g, io, invol, t1, second, contrast)?;
    let _ = writeln!(io.out, "{contrast} {CONTRAST_FLAIR} flair");
    for c in vols.keys() {
        let _ = writeln!(io.out, "{c}");
    }

    // `getTarget`
    let libm = Libm::quiet(g.mode());
    let least = Least {
        p: 1.0 / libm.pow(10.0, f64::from(min_p)),
        third: 1.0 / libm.pow(10.0, f64::from(min_p) / 3.0),
    };
    let _ = writeln!(
        io.out,
        " getTarget \n number of steps {STEPS}\n step {}\n gradient sigma {}\n Min P Grey  {}\n min p {} {}\n ps size {SIZE} images size {}\n holi ",
        g6(f64::from(STEP)),
        g6(f64::from(SIGMA)),
        g6(f64::from(min_p)),
        g6(least.p),
        g6(1.0 / libm.pow(10.0, f64::from(min_p / 3.0))),
        vols.len()
    );
    let _ = io.out.flush();
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut images = Vec::with_capacity(vols.len());
    for m in vols.values() {
        images.push(m.as_ref().ok_or(Fatal::Exit(139))?);
        let _ = writeln!(io.out, " hi \n{}", before_the_list(n));
        let _ = io.out.flush();
    }
    let seg = seg.ok_or(Fatal::Exit(139))?;
    let v = Volumes {
        images,
        seg,
        white,
        vessel,
    };
    let straight = Straight::new(&libm, &v);
    let stats = mean_and_variance(g, io, mris, &v, straight.as_ref())?;

    let reproduce = g.notices.reproduce();
    let (folds, frozen) = next_fold(g, io, mris, sees_all)?;
    let rows = to_voxel(g, io, mris, v.images[0])?;
    let back = {
        let mut vg = v.images[0].vg.clone();
        let m = surface_ras_from_voxel(g, io.out, io.err, &mut vg)?;
        rows4x4(&m).ok_or(Fatal::Exit(1))?
    };

    // the lines, block by block; what a line leaves unread keeps the lists' earlier values
    let mut lines = vec![Line::EMPTY; BLOCK.min(n)];
    let mut carried = Line::EMPTY;
    let mut found: Vec<Option<[f32; 3]>> = vec![None; n];
    let (mut lo, mut leftover) = (0, 0);
    while lo < n {
        let hi = n.min(lo + BLOCK);
        let block = &mut lines[..hi - lo];
        let ps = par::parts(g.threads, hi - lo);
        let mut ready = vec![false; hi - lo];
        {
            let items: Vec<_> = par::cut(block, &ps)
                .into_iter()
                .zip(par::cut(&mut ready, &ps))
                .collect();
            let (mris, stats, libm, straight) = (&*mris, &stats[..], &libm, straight.as_ref());
            par::run_parts(&ps, items, |a, _, (out, ready)| {
                for (i, (out, ready)) in out.iter_mut().zip(ready).enumerate() {
                    let vno = lo + a + i;
                    let ray = Ray::new(&rows, mris, vno);
                    *ready = straight.is_some_and(|mut l| {
                        line(&mut l, libm, &ray, stats, vno, least, out).is_ok()
                    });
                }
            });
        }
        for (i, l) in block.iter_mut().enumerate() {
            if !ready[i] {
                let ray = Ray::new(&rows, mris, lo + i);
                let mut to = General {
                    g: &mut *g,
                    io: &mut *io,
                    v: &v,
                };
                line(&mut to, &libm, &ray, &stats, lo + i, least, l)?;
            }
            let k = l.len;
            if reproduce {
                for (own, kept) in [
                    (&mut l.white, &mut carried.white),
                    (&mut l.vessel, &mut carried.vessel),
                    (&mut l.seg, &mut carried.seg),
                ] {
                    own[k..].copy_from_slice(&kept[k..]);
                    kept[..k].copy_from_slice(&own[..k]);
                }
            } else {
                for own in [&mut l.white, &mut l.vessel, &mut l.seg] {
                    own[k..].fill(0.0);
                }
            }
        }
        let (block, mris) = (&*block, &*mris);
        let past = par::run_parts(&ps, par::cut(&mut found[lo..hi], &ps), |a, _, out| {
            let mut past = 0;
            for (i, out) in out.iter_mut().enumerate() {
                let vno = lo + a + i;
                if mris.vertex(vno).ripflag != 0 {
                    continue;
                }
                let (t, p) = target(&block[a + i], least);
                past += usize::from(p);
                *out = t.map(|t| {
                    let ray = Ray::new(&rows, mris, vno);
                    through(&back, ray.place(t as i32 - STEPS as i32)).map(|x| x as f32)
                });
            }
            past
        });
        leftover += past.iter().sum::<usize>();
        lo = hi;
    }
    if leftover > 0 {
        g.notices.add(
            &FS_1878,
            format!("mris_place_surface --mm-refine: {leftover} vertices whose search looks past the end of what was read along their normal, where FreeSurfer's lists hold what the vertices before left"),
        );
    }
    if frozen > 0 && !sees_all {
        g.notices.add(
            &FS_1879,
            format!("mris_place_surface --mm-refine: {frozen} vertices frozen because another fold lies just ahead, each unseen by the vertices after it, as in FreeSurfer"),
        );
    }
    for vno in 0..n {
        let v = mris.vertex_mut(vno);
        [v.targx, v.targy, v.targz] = found[vno].unwrap_or([v.x, v.y, v.z]);
        v.curv = f32::from(folds[vno]);
    }
    Ok(())
}

/// `GetMeanAndVariance` of each image.
fn mean_and_variance(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    v: &Volumes,
    straight: Option<&Straight>,
) -> Result<Vec<Stats>, Fatal> {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let ps = par::parts(g.threads, n);
    let mut values = Vec::with_capacity(v.images.len());
    for (k, m) in v.images.iter().enumerate() {
        let rows = to_voxel(g, io, mris, m)?;
        let mut own: Vec<Option<Inner>> = vec![None; n];
        par::run_parts(&ps, par::cut(&mut own, &ps), |lo, _, out| {
            for (i, out) in out.iter_mut().enumerate() {
                *out = straight.and_then(|mut l| inner(&mut l, k, &rows, mris, lo + i).ok());
            }
        });
        let mut all = Vec::with_capacity(n);
        for (vno, x) in own.into_iter().enumerate() {
            all.push(match x {
                Some(x) => x,
                None => {
                    let mut l = General {
                        g: &mut *g,
                        io: &mut *io,
                        v,
                    };
                    inner(&mut l, k, &rows, mris, vno)?
                }
            });
        }
        values.push(all);
    }
    let mut stats: Vec<Stats> = vec![vec![[0.0; 2]; n]; values.len()];
    let mut items: Vec<Vec<&mut [[f32; 2]]>> = ps.iter().map(|_| Vec::new()).collect();
    for s in &mut stats {
        for (item, part) in items.iter_mut().zip(par::cut(s, &ps)) {
            item.push(part);
        }
    }
    let values = &values;
    par::run_parts(&ps, items, |lo, hi, mut out| {
        let mut around = Around::new(n);
        let mut grey = Vec::new();
        for vno in lo..hi {
            let list = around.of(mris, vno);
            for (out, values) in out.iter_mut().zip(values) {
                out[vno - lo] = mean_and_spread(values, list, &mut grey);
            }
        }
    });
    Ok(stats)
}
