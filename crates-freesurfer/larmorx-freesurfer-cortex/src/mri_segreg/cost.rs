// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The cost of a registration (`mri_segreg/mri_segreg.cpp` 2094-2320, 2360-2399: `VertexCost`, `GetSurfCosts`, `RelativeSurfCost`): the
//! volume's values at each vertex moved into the white matter and into the cortex, their contrast in
//! percent, `1 + tanh` of it, and the means over the vertices of both hemispheres.
//!
//! The vertices are taken once per subsampling into arrays of their own ([`Points`]); each evaluation then goes
//! through them on the run's threads and adds the values up in the vertices' order, so the same bits come
//! out for any number of threads. FreeSurfer samples every vertex, the masked ones too, on one thread.

use larmorx_core::math::{self, Libm};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::matrix_inverse;
use larmorx_freesurfer_core::sse::{add, add64, div64, mul, mul64, sub64};
use larmorx_freesurfer_core::utils::sum2stddev;
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, SAMPLE_NEAREST, SAMPLE_TRILINEAR,
};
use larmorx_freesurfer_mri::tkreg::xfm_crs2xyz_tkreg;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::vol2surf::{self, Along, Into, Shift, vsm_places};
use larmorx_freesurfer_volume::rotmat::mri_angles2rot_mat;

use super::main::product;
use super::options::matrix_with;
use super::surfs::Side;

const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// The vertices a pass takes together.
const BLOCK: usize = 64;

/// The contrast in percent, and `slope (contrast - center)`. `CAREFUL`: with SSE's NaN rules, which only a value
/// that is a NaN needs.
#[inline]
fn contrast<const CAREFUL: bool>(
    vctx: f64,
    vwm: f64,
    slope: f64,
    center: f64,
    exclude_zeros: bool,
) -> (f64, f64) {
    let eps = if exclude_zeros {
        0.0
    } else {
        f64::from(f32::EPSILON)
    };
    if CAREFUL {
        let mean = add64(add64(vctx, vwm) / 2.0, eps);
        let d = div64(mul64(100.0, sub64(vctx, vwm)), mean);
        (d, mul64(slope, sub64(d, center)))
    } else {
        let d = 100.0 * (vctx - vwm) / ((vctx + vwm) / 2.0 + eps);
        (d, slope * (d - center))
    }
}

/// `1 + tanh` of the contrast `d`'s `x = slope (d - center)` with the sign asked for.
#[inline]
fn penalty(libm: &Libm, d: f64, x: f64, sign: i32) -> f64 {
    let a = match sign {
        0 => -x.abs(),
        -1 => -x,
        1 => x,
        // `--ignore-neg`
        _ if d >= 0.0 => -x,
        _ => 0.0,
    };
    1.0 + libm.choose64(|| math::tanh(a), || math::tanh_glibc(a))
}

/// `VertexCost(vctx, vwm, slope, center, sign, &pct)`: the cost and the contrast in percent.
pub fn vertex_cost(
    libm: &Libm,
    vctx: f64,
    vwm: f64,
    (sign, slope, center): (i32, f64, f64),
    exclude_zeros: bool,
) -> (f64, f64) {
    let (d, x) = contrast::<true>(vctx, vwm, slope, center, exclude_zeros);
    (penalty(libm, d, x, sign), d)
}

/// `GetSurfCosts`' eight numbers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Costs {
    pub nhits: i32,
    pub wm_mean: f64,
    pub wm_std: f64,
    pub con_std: f64,
    pub ctx_mean: f64,
    pub ctx_std: f64,
    pub con_mean: f64,
    pub cost: f64,
}

/// The vertices of a hemisphere that an evaluation goes through, for one subsampling.
struct Points {
    vno: Vec<u32>,
    /// The positions in the white matter and in the cortex, an array a coordinate.
    at: [[Vec<f32>; 3]; 2],
    /// The contrasts to aim at (`--targ-con`).
    target: Option<Vec<f32>>,
    /// The two sets of positions as surfaces, for [`Evaluator::sampled`].
    surfs: Option<[Mris; 2]>,
}

/// What one vertex gives.
#[derive(Clone, Copy, Default)]
struct One {
    hit: bool,
    wm: f32,
    ctx: f32,
    con: f64,
    cost: f64,
}

/// The sums over the vertices.
#[derive(Clone, Copy, Default)]
struct Sums {
    n: i32,
    wm: f64,
    wm2: f64,
    ctx: f64,
    ctx2: f64,
    con: f64,
    con2: f64,
    cost: f64,
    cost2: f64,
}

impl Sums {
    #[inline]
    fn take<const CAREFUL: bool>(&mut self, v: &One) {
        let (wm, ctx) = (f64::from(v.wm), f64::from(v.ctx));
        let add = |to: &mut f64, x: f64| {
            *to = if CAREFUL { add64(*to, x) } else { *to + x };
        };
        let square = |x: f64| if CAREFUL { mul64(x, x) } else { x * x };
        self.n += 1;
        add(&mut self.wm, wm);
        add(&mut self.wm2, square(wm));
        add(&mut self.ctx, ctx);
        add(&mut self.ctx2, square(ctx));
        add(&mut self.con, v.con);
        add(&mut self.con2, square(v.con));
        add(&mut self.cost, v.cost);
        add(&mut self.cost2, square(v.cost));
    }

    fn nan(&self) -> bool {
        (self.wm2 + self.ctx2 + self.con2 + self.cost2).is_nan()
    }

    fn costs(&self) -> Costs {
        let n = f64::from(self.n);
        Costs {
            nhits: self.n,
            wm_std: sum2stddev(self.wm, self.wm2, self.n),
            wm_mean: div64(self.wm, n),
            con_std: sum2stddev(self.con, self.con2, self.n),
            ctx_std: sum2stddev(self.ctx, self.ctx2, self.n),
            ctx_mean: div64(self.ctx, n),
            con_mean: div64(self.con, n),
            cost: if self.n == 0 {
                10.0
            } else {
                div64(self.cost, n)
            },
        }
    }
}

/// What the evaluations keep per vertex when it is asked for: the costs, the contrasts (`--surf-cost`,
/// `--surf-con`, `--init-surf-cost`).
#[derive(Clone, Default)]
pub struct PerVertex {
    pub cost: Option<Vec<f32>>,
    pub con: Option<Vec<f32>>,
}

/// The settings that do not change between evaluations.
pub struct Rule {
    pub interp: i32,
    pub penalty: (i32, f64, f64),
    pub exclude_zeros: bool,
    pub vsm: Option<Mri>,
    pub vsm_lta: Option<larmorx_freesurfer_mri::lta::Lta>,
    pub pedir: i32,
}

/// The volume and the surfaces, ready to be evaluated.
pub struct Evaluator<'a> {
    pub rule: Rule,
    src: &'a Mri,
    /// The volume's voxels in `float`, when its type has the same values there.
    voxels: Option<Voxels>,
    sides: &'a [Side],
    targets: [Option<Vec<f32>>; 2],
    libm: Libm,
    /// `inv(MRIxfmCRS2XYZtkreg(mov))`.
    ras2vox: Matrix,
    /// The vertices for each subsampling used so far.
    points: Vec<(i32, Vec<Points>)>,
    each: Vec<One>,
}

impl<'a> Evaluator<'a> {
    pub fn new(
        g: &mut Globals,
        io: &mut Io,
        src: &'a Mri,
        sides: &'a [Side],
        targets: [Option<Vec<f32>>; 2],
        rule: Rule,
    ) -> Result<Evaluator<'a>, Fatal> {
        let vox2ras = xfm_crs2xyz_tkreg(g, io.out, io.err, &src.vg)?;
        let ras2vox = matrix_inverse(g, io.out, io.err, Some(&vox2ras), None)?.into_new();
        let same = [MRI_UCHAR, MRI_SHORT, MRI_USHRT, MRI_FLOAT].contains(&src.mtype);
        let voxels = if same {
            Some(Voxels::of(g, io, src)?)
        } else {
            None
        };
        Ok(Evaluator {
            rule,
            src,
            voxels,
            sides,
            targets,
            libm: Libm::quiet(g.mode()),
            ras2vox: ras2vox.ok_or(Fatal::Exit(1))?,
            points: Vec::new(),
            each: Vec::new(),
        })
    }

    /// The vertices of every hemisphere for the subsampling `step` (at least 1): their place in `points`.
    fn at_step(&mut self, step: i32, plain: bool) -> usize {
        if let Some(k) = self.points.iter().position(|(s, _)| *s == step) {
            return k;
        }
        let of = |s: &Side| {
            let vno: Vec<u32> = (0..s.keep.len())
                .step_by(step.max(1) as usize)
                .filter(|&v| s.keep[v])
                .map(|v| v as u32)
                .collect();
            let take = |from: &[[f32; 3]]| -> [Vec<f32>; 3] {
                std::array::from_fn(|k| vno.iter().map(|&v| from[v as usize][k]).collect())
            };
            let at = [take(&s.wm), take(&s.ctx)];
            Points {
                surfs: (!plain).then(|| {
                    [&at[0], &at[1]].map(|[x, y, z]| {
                        let p = |k| [x[k], y[k], z[k]];
                        surface_of(&(0..vno.len()).map(p).collect::<Vec<_>>())
                    })
                }),
                at,
                target: self.targets[s.hemi]
                    .as_ref()
                    .map(|t| vno.iter().map(|&v| t[v as usize]).collect()),
                vno,
            }
        };
        let all = self.sides.iter().map(of).collect();
        self.points.push((step, all));
        self.points.len() - 1
    }

    /// `GetSurfCosts(mov, NULL, R0, R, p, dof, costs)`: the matrix `R = shear scale translation rotation R0` of
    /// the `dof` parameters `p` (millimetres, degrees, scales, shears) and its costs over every `step`-th
    /// vertex; the values per vertex into `keep` (one a hemisphere), where it asks for them.
    #[allow(clippy::too_many_arguments)]
    pub fn costs(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        r0: &Matrix,
        p: &[f64; 12],
        dof: i32,
        step: i32,
        mut keep: Option<&mut [PerVertex]>,
    ) -> Result<(Matrix, Costs), Fatal> {
        let r = registration(g, io, r0, p, dof)?;
        let near = [SAMPLE_TRILINEAR, SAMPLE_NEAREST].contains(&self.rule.interp);
        let voxels = self
            .voxels
            .as_ref()
            .filter(|_| near && self.rule.vsm.is_none());
        let plain = voxels.is_some();
        let at = self.at_step(step, plain);
        let places = matrix_multiply(g, io.out, io.err, Some(&self.ras2vox), Some(&r), None)?
            .into_new()
            .ok_or(Fatal::Exit(1))?;
        let rows = columns(&places);
        let mut sums = Sums::default();
        let mut each = std::mem::take(&mut self.each);
        for (k, pts) in self.points[at].1.iter().enumerate() {
            let from = match (&self.voxels, &pts.surfs) {
                (Some(m), _) if plain => Source::Volume(m, &rows, self.rule.interp),
                (_, Some([wm, ctx])) => {
                    Source::Given([self.sampled(g, io, &r, wm)?, self.sampled(g, io, &r, ctx)?])
                }
                _ => return Err(Fatal::Exit(1)),
            };
            let per = keep.as_deref_mut().map(|k2| &mut k2[k]);
            let kept = per
                .as_ref()
                .is_some_and(|p| p.cost.is_some() || p.con.is_some());
            let before = sums;
            self.pass::<false>(g.threads, pts, &from, &mut sums, &mut each, kept);
            if sums.nan() {
                sums = before;
                self.pass::<true>(g.threads, pts, &from, &mut sums, &mut each, kept);
            }
            let Some(per) = per.filter(|_| kept) else {
                continue;
            };
            for (to, cost) in [(&mut per.cost, true), (&mut per.con, false)] {
                let Some(to) = to else { continue };
                // (0 at each vertex gone through, then the value where there is one)
                for v in (0..to.len()).step_by(step.max(1) as usize) {
                    to[v] = 0.0;
                }
                for (e, &v) in each.iter().zip(&pts.vno).filter(|(e, _)| e.hit) {
                    to[v as usize] = if cost { e.cost } else { e.con } as f32;
                }
            }
        }
        self.each = each;
        Ok((r, sums.costs()))
    }

    /// One hemisphere's vertices, on the run's threads, added to the sums in their order; each vertex's
    /// numbers left in `each` when they are `kept`.
    fn pass<const CAREFUL: bool>(
        &self,
        threads: usize,
        pts: &Points,
        from: &Source,
        sums: &mut Sums,
        each: &mut Vec<One>,
        kept: bool,
    ) {
        let n = pts.vno.len();
        let parts = par::parts(threads, n);
        if parts.len() == 1 && !kept {
            let mut lo = 0;
            while lo < n {
                let hi = (lo + BLOCK).min(n);
                let b = self.block::<CAREFUL>(pts, from, lo, hi);
                for e in b[..hi - lo].iter().filter(|e| e.hit) {
                    sums.take::<CAREFUL>(e);
                }
                lo = hi;
            }
            return;
        }
        each.resize(n, One::default());
        let cut = par::cut(each, &parts);
        par::run_parts(&parts, cut, |lo, _, to| {
            for (k, to) in to.chunks_mut(BLOCK).enumerate() {
                let lo = lo + k * BLOCK;
                let b = self.block::<CAREFUL>(pts, from, lo, lo + to.len());
                to.copy_from_slice(&b[..to.len()]);
            }
        });
        for e in each.iter().filter(|e| e.hit) {
            sums.take::<CAREFUL>(e);
        }
    }

    /// The vertices `lo..hi`, at most [`BLOCK`]: the two values, the contrast, the cost.
    #[inline]
    fn block<const CAREFUL: bool>(
        &self,
        pts: &Points,
        from: &Source,
        lo: usize,
        hi: usize,
    ) -> [One; BLOCK] {
        let n = hi - lo;
        let rule = &self.rule;
        let mut v = [[0f32; BLOCK]; 2];
        for (side, v) in v.iter_mut().enumerate() {
            match from {
                Source::Given(all) => v[..n].copy_from_slice(&all[side][lo..hi]),
                Source::Volume(m, a, interp) => {
                    let at = &pts.at[side];
                    let trilinear = *interp == SAMPLE_TRILINEAR;
                    m.values::<CAREFUL>(a, at, lo, trilinear, &mut v[..n]);
                }
            }
        }
        let [wm, ctx] = v;
        let mut out = [One::default(); BLOCK];
        // every contrast, the vertices without a value too
        let mut d = [0f64; BLOCK];
        let mut a = [0f64; BLOCK];
        let (sign, slope, center) = rule.penalty;
        for k in 0..BLOCK {
            let (w, c) = (f64::from(wm[k]), f64::from(ctx[k]));
            (d[k], a[k]) = contrast::<CAREFUL>(c, w, slope, center, rule.exclude_zeros);
        }
        for (k, e) in out[..n].iter_mut().enumerate() {
            if rule.exclude_zeros && (wm[k] == 0.0 || ctx[k] == 0.0) {
                continue;
            }
            *e = One {
                hit: true,
                wm: wm[k],
                ctx: ctx[k],
                con: d[k],
                cost: match &pts.target {
                    Some(t) => {
                        let x = sub64(d[k], f64::from(t[lo + k]));
                        mul64(x, x)
                    }
                    None => penalty(&self.libm, d[k], a[k], sign),
                },
            };
        }
        out
    }

    /// The volume's values at points by fs.surf's `MRIvol2surfVSM`: a shift map, another interpolation than the
    /// nearest voxel and the eight around, a volume of 32-bit integers.
    fn sampled(
        &self,
        g: &mut Globals,
        io: &mut Io,
        r: &Matrix,
        surf: &Mris,
    ) -> Result<Vec<f32>, Fatal> {
        let vsm = self.rule.vsm.as_ref().map(|map| Shift {
            map,
            lta: self.rule.vsm_lta.as_ref(),
            pedir: self.rule.pedir,
        });
        let none = Along::Distance(0.0);
        let places = vsm_places(g, io, self.src, Some(r), surf, none, vsm.as_ref())?;
        let places = places.ok_or(Fatal::Exit(1))?;
        let mut v = vec![0f32; places.len()];
        let how = (self.rule.interp, vol2surf::Sampler::Vsm, Into::First);
        vol2surf::sample(g, io, self.src, &places, how.0, how.1, how.2, &mut v)?;
        Ok(v)
    }
}

/// A surface of these positions alone.
pub fn surface_of(at: &[[f32; 3]]) -> Mris {
    Mris {
        nvertices: at.len() as i32,
        vertices: Some(
            at.iter()
                .map(|&[x, y, z]| Vertex {
                    x,
                    y,
                    z,
                    ..Vertex::default()
                })
                .collect(),
        ),
        ..Mris::default()
    }
}

/// The columns of the upper three rows of an affine matrix.
fn columns(m: &Matrix) -> [[f32; 3]; 4] {
    std::array::from_fn(|c| std::array::from_fn(|r| m.relt(r as i32 + 1, c as i32 + 1)))
}

/// Where a pass takes the volume's values from.
enum Source<'a> {
    /// The voxels, the matrix from the surfaces to them (its columns), the interpolation (trilinear or
    /// nearest).
    Volume(&'a Voxels, &'a [[f32; 3]; 4], i32),
    /// The values, sampled before.
    Given([Vec<f32>; 2]),
}

/// The functional volume's voxels, columns first.
struct Voxels {
    v: Vec<f32>,
    /// Columns, rows, slices.
    size: [i32; 3],
    /// `outside_val`.
    outside: f32,
}

impl Voxels {
    fn of(g: &mut Globals, io: &mut Io, src: &Mri) -> Result<Voxels, Fatal> {
        let size = [src.vg.width, src.vg.height, src.vg.depth];
        let mut v = Vec::with_capacity(size.iter().map(|&n| n.max(0) as usize).product());
        for s in 0..size[2] {
            for row in 0..size[1] {
                for c in 0..size[0] {
                    v.push(mri_get_vox_val(g, io.err, src, c, row, s, 0, 0)?);
                }
            }
        }
        Ok(Voxels {
            v,
            size,
            outside: src.outside_val as f32,
        })
    }

    #[inline]
    fn at(&self, c: usize, r: usize, s: usize) -> usize {
        (s * self.size[1] as usize + r) * self.size[0] as usize + c
    }

    /// The values at the points from `lo` on: each point in voxels (`AffineMV`, in `float`), then
    /// `MRIvol2surfVSM`'s value there.
    #[inline]
    fn values<const CAREFUL: bool>(
        &self,
        a: &[[f32; 3]; 4],
        [x, y, z]: &[Vec<f32>; 3],
        lo: usize,
        trilinear: bool,
        to: &mut [f32],
    ) {
        let n = to.len();
        let (x, y, z) = (&x[lo..lo + n], &y[lo..lo + n], &z[lo..lo + n]);
        let mut p = [[0f32; BLOCK]; 3];
        for (i, p) in p.iter_mut().enumerate() {
            for (k, p) in p[..n].iter_mut().enumerate() {
                *p = if CAREFUL {
                    let t = add(mul(x[k], a[0][i]), mul(y[k], a[1][i]));
                    add(add(t, mul(z[k], a[2][i])), mul(1.0, a[3][i]))
                } else {
                    x[k] * a[0][i] + y[k] * a[1][i] + z[k] * a[2][i] + a[3][i]
                };
            }
        }
        let last = self.size.map(|n| f64::from(n - 1));
        for (k, to) in to.iter_mut().enumerate() {
            let p = [p[0][k], p[1][k], p[2][k]].map(f64::from);
            let inner = |i: usize| p[i] >= 0.0 && p[i] < last[i];
            *to = if trilinear && !CAREFUL && inner(0) && inner(1) && inner(2) {
                self.inside(p)
            } else {
                self.anywhere(p, trilinear)
            };
        }
    }

    /// 0 where the voxel nearest to the point is outside the volume, else that voxel or `MRIsampleSeqVolume`'s
    /// value.
    fn anywhere(&self, p: [f64; 3], trilinear: bool) -> f32 {
        let mut near = [0usize; 3];
        for i in 0..3 {
            // `nint`, inside when -1 < t < size (a NaN is outside)
            let t = if p[i] < 0.0 { p[i] - 0.5 } else { p[i] + 0.5 };
            if !(t > -1.0 && t < f64::from(self.size[i])) {
                return 0.0;
            }
            near[i] = t as i32 as usize;
        }
        if trilinear {
            self.edge(p)
        } else {
            self.v[self.at(near[0], near[1], near[2])]
        }
    }

    /// `MRIsampleSeqVolume` where the point has a voxel after it on every axis: the eight voxels' values times
    /// `(wx wy) wz`, added in its order.
    #[inline]
    fn inside(&self, [x, y, z]: [f64; 3]) -> f32 {
        let (c, r, s) = (x as i32, y as i32, z as i32);
        let (xm, ym, zm) = (x - f64::from(c), y - f64::from(r), z - f64::from(s));
        let (xp, yp, zp) = (1.0 - xm, 1.0 - ym, 1.0 - zm);
        let (w, h) = (self.size[0] as usize, self.size[1] as usize);
        let at = self.at(c as usize, r as usize, s as usize);
        let pair = |at: usize| -> [f64; 2] {
            let v = &self.v[at..at + 2];
            [f64::from(v[0]), f64::from(v[1])]
        };
        // (this slice and row, the next slice, the next row, both)
        let (a, b, c, d) = (
            pair(at),
            pair(at + w * h),
            pair(at + w),
            pair(at + w * h + w),
        );
        let (q0, q1, q2, q3) = (xp * yp, xp * ym, xm * yp, xm * ym);
        let v = q0 * zp * a[0]
            + q0 * zm * b[0]
            + q1 * zp * c[0]
            + q1 * zm * d[0]
            + q2 * zp * a[1]
            + q2 * zm * b[1]
            + q3 * zp * c[1]
            + q3 * zm * d[1];
        v as f32
    }

    /// `MRIsampleSeqVolume` at any point (near the volume's faces, or with a NaN among its voxels): outside
    /// (`MRIindexNotInVolume` 1) the volume's outside value; else the point taken into the volume.
    fn edge(&self, p: [f64; 3]) -> f32 {
        let size = self.size.map(f64::from);
        let within = |i: usize| p[i] >= 0.0 && p[i] <= size[i] - 1.0;
        let near = |i: usize| {
            let v = f64::from(p[i].round_ties_even() as f32);
            v >= 0.0 && v < size[i]
        };
        if !(0..3).all(within) && !(0..3).all(near) {
            return self.outside;
        }
        let mut lo = [0usize; 3];
        let mut hi = [0usize; 3];
        let mut m = [0.0; 3];
        for i in 0..3 {
            let v = if p[i] >= size[i] { size[i] - 1.0 } else { p[i] };
            let v = if v < 0.0 { 0.0 } else { v };
            lo[i] = v as i32 as usize;
            hi[i] = (lo[i] + 1).min(self.size[i] as usize - 1);
            m[i] = v - lo[i] as f64;
        }
        let q = m.map(|m| 1.0 - m);
        let mut sum = 0.0;
        for k in 0..8 {
            let bits = [k >> 2 & 1, k >> 1 & 1, k & 1];
            let weight = |i: usize| if bits[i] == 1 { m[i] } else { q[i] };
            let place = |i: usize| if bits[i] == 1 { hi[i] } else { lo[i] };
            let v = self.v[self.at(place(0), place(1), place(2))];
            let t = mul64(weight(0) * weight(1) * weight(2), f64::from(v));
            sum = if k == 0 { t } else { add64(sum, t) };
        }
        sum as f32
    }
}

/// `R = Mshear Mscale Mtrans Mrot R0` from the first `dof` parameters.
fn registration(
    g: &mut Globals,
    io: &mut Io,
    r0: &Matrix,
    p: &[f64; 12],
    dof: i32,
) -> Result<Matrix, Fatal> {
    let [tx, ty, tz, ax, ay, az, sx, sy, sz, hx, hy, hz] = *p;
    let when = |least: i32, m: &[(i32, i32, f64)], g: &mut Globals, io: &mut Io| {
        matrix_with(g, io, if dof > least { m } else { &[] })
    };
    let trans = when(0, &[(1, 4, tx), (2, 4, ty), (3, 4, tz)], g, io)?;
    let rot = if dof > 3 {
        let angles = [ax * DEGREE, ay * DEGREE, az * DEGREE];
        mri_angles2rot_mat(g, io.out, io.err, &angles)?
    } else {
        matrix_with(g, io, &[])?
    };
    let scale = when(6, &[(1, 1, sx), (2, 2, sy), (3, 3, sz)], g, io)?;
    let shear = when(9, &[(1, 2, hx), (1, 3, hy), (2, 3, hz)], g, io)?;
    let mut r = product(g, io, &rot, r0)?;
    for m in [&trans, &scale, &shear] {
        r = product(g, io, m, &r)?;
    }
    Ok(r)
}

/// `RelativeSurfCost(mov, R0)`: the cost at a registration over the mean of the costs at the eight corners of
/// a cube of rotations of 25 degrees around it, printed.
pub fn relative(
    e: &mut Evaluator,
    g: &mut Globals,
    io: &mut Io,
    r0: &Matrix,
    step: i32,
) -> Result<f64, Fatal> {
    use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
    let _ = writeln!(io.out, "Computing relative cost");
    let mut p = [0.0; 12];
    let cost0 = e.costs(g, io, r0, &p, 6, step, None)?.1.cost;
    let (mut sum, mut n) = (0.0, 0);
    let ends = [-25.0, 25.0];
    for x in ends {
        for y in ends {
            for z in ends {
                (p[3], p[4], p[5]) = (x, y, z);
                let c = e.costs(g, io, r0, &p, 6, step, None)?.1.cost;
                sum = add64(sum, c);
                let _ = writeln!(
                    io.out,
                    "{n:2}  {} {} {}   {}",
                    fmt_f(x, 5, 1),
                    fmt_f(y, 5, 1),
                    fmt_f(z, 5, 1),
                    fmt_f(c, 8, 6)
                );
                n += 1;
            }
        }
    }
    let mean = div64(sum, f64::from(n));
    let rel = div64(cost0, mean);
    let _ = writeln!(
        io.out,
        "REL: {n:2}  {} {}  {} rel = {} ",
        fmt_f(cost0, 8, 6),
        fmt_f(sum, 11, 6),
        fmt_f(mean, 8, 6),
        format_double("%g", rel).unwrap_or_default()
    );
    Ok(rel)
}
