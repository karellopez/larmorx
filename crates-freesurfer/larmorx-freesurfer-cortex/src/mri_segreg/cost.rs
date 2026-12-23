// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The cost of a registration (`mri_segreg/mri_segreg.cpp` 2122-2390: `VertexCost`, `GetSurfCosts`): the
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
    mri_alloc_sequence,
};
use larmorx_freesurfer_mri::tkreg::xfm_crs2xyz_tkreg;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::vol2surf::{self, Along, Into, Shift, vsm_places};
use larmorx_freesurfer_volume::points::{Frames, Trilinear};
use larmorx_freesurfer_volume::rotmat::mri_angles2rot_mat;

use super::main::product;
use super::options::matrix_with;
use super::surfs::Side;

const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// `VertexCost(vctx, vwm, slope, center, sign, &pct)`: the cost and the contrast in percent. `CAREFUL`: with
/// SSE's NaN rules, which only a value that is a NaN needs.
#[inline]
pub fn vertex_cost<const CAREFUL: bool>(
    libm: &Libm,
    vctx: f64,
    vwm: f64,
    (sign, slope, center): (i32, f64, f64),
    exclude_zeros: bool,
) -> (f64, f64) {
    let eps = if exclude_zeros {
        0.0
    } else {
        f64::from(f32::EPSILON)
    };
    let (d, x) = if CAREFUL {
        let d = div64(
            mul64(100.0, sub64(vctx, vwm)),
            add64(add64(vctx, vwm) / 2.0, eps),
        );
        (d, mul64(slope, sub64(d, center)))
    } else {
        let d = 100.0 * (vctx - vwm) / ((vctx + vwm) / 2.0 + eps);
        (d, slope * (d - center))
    };
    let a = match sign {
        0 => -x.abs(),
        -1 => -x,
        1 => x,
        // `--ignore-neg`
        _ if d >= 0.0 => -x,
        _ => 0.0,
    };
    let t = libm.choose64(|| math::tanh(a), || math::tanh_glibc(a));
    (1.0 + t, d)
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
    wm: Vec<[f32; 3]>,
    ctx: Vec<[f32; 3]>,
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
    /// The volume in `float` when its type has another one of the same values.
    float: Option<Mri>,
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
        let small = [MRI_UCHAR, MRI_SHORT, MRI_USHRT].contains(&src.mtype);
        let float = if small {
            Some(in_float(g, io, src)?)
        } else {
            None
        };
        Ok(Evaluator {
            rule,
            src,
            float,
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
            let take = |from: &[[f32; 3]]| -> Vec<[f32; 3]> {
                vno.iter().map(|&v| from[v as usize]).collect()
            };
            let (wm, ctx) = (take(&s.wm), take(&s.ctx));
            Points {
                surfs: (!plain).then(|| [surface_of(&wm), surface_of(&ctx)]),
                wm,
                ctx,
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
        let volume = self.float.as_ref().unwrap_or(self.src);
        let near = [SAMPLE_TRILINEAR, SAMPLE_NEAREST].contains(&self.rule.interp);
        let plain = self.rule.vsm.is_none() && near && Frames::of(volume).is_some();
        let at = self.at_step(step, plain);
        let places = matrix_multiply(g, io.out, io.err, Some(&self.ras2vox), Some(&r), None)?
            .into_new()
            .ok_or(Fatal::Exit(1))?;
        let rows = columns(&places);
        let volume = self.float.as_ref().unwrap_or(self.src);
        let frames = if plain { Frames::of(volume) } else { None };
        let mut sums = Sums::default();
        let mut each = std::mem::take(&mut self.each);
        for (k, pts) in self.points[at].1.iter().enumerate() {
            let n = pts.vno.len();
            let sampled = match &pts.surfs {
                Some([wm, ctx]) if !plain => {
                    Some([self.sampled(g, io, &r, wm)?, self.sampled(g, io, &r, ctx)?])
                }
                _ => None,
            };
            let trilinear = self.rule.interp == SAMPLE_TRILINEAR;
            let one = |v: usize, side: usize, careful: bool| -> f32 {
                match (&sampled, &frames) {
                    (Some(s), _) => s[side][v],
                    (None, Some(f)) => {
                        let at = if side == 0 { &pts.wm[v] } else { &pts.ctx[v] };
                        value(volume, f, &rows, *at, trilinear, careful)
                    }
                    (None, None) => 0.0,
                }
            };
            let per = keep.as_deref_mut().map(|k2| &mut k2[k]);
            let before = sums;
            self.pass::<false, _>(g.threads, n, pts, &one, &mut sums, &mut each);
            if sums.nan() {
                sums = before;
                self.pass::<true, _>(g.threads, n, pts, &one, &mut sums, &mut each);
            }
            if let Some(per) = per {
                for (to, cost) in [(&mut per.cost, true), (&mut per.con, false)] {
                    let Some(to) = to else { continue };
                    // (0 at each vertex gone through, then the value where there is one)
                    for v in (0..to.len()).step_by(step.max(1) as usize) {
                        to[v] = 0.0;
                    }
                    for (e, &v) in each.iter().zip(&pts.vno) {
                        if e.hit {
                            to[v as usize] = if cost { e.cost } else { e.con } as f32;
                        }
                    }
                }
            }
        }
        self.each = each;
        Ok((r, sums.costs()))
    }

    /// One hemisphere's vertices, on the run's threads, added to the sums in their order.
    fn pass<const CAREFUL: bool, F: Fn(usize, usize, bool) -> f32 + Sync>(
        &self,
        threads: usize,
        n: usize,
        pts: &Points,
        value: &F,
        sums: &mut Sums,
        each: &mut Vec<One>,
    ) {
        let rule = &self.rule;
        let vertex = |v: usize| -> One {
            let mut e = One {
                wm: value(v, 0, CAREFUL),
                ..One::default()
            };
            if rule.exclude_zeros && e.wm == 0.0 {
                return e;
            }
            e.ctx = value(v, 1, CAREFUL);
            if rule.exclude_zeros && e.ctx == 0.0 {
                return e;
            }
            e.hit = true;
            (e.cost, e.con) = vertex_cost::<CAREFUL>(
                &self.libm,
                f64::from(e.ctx),
                f64::from(e.wm),
                rule.penalty,
                rule.exclude_zeros,
            );
            if let Some(t) = &pts.target {
                let x = sub64(e.con, f64::from(t[v]));
                e.cost = mul64(x, x);
            }
            e
        };
        each.clear();
        each.resize(n, One::default());
        let parts = par::parts(threads, n);
        let cut = par::cut(each, &parts);
        par::run_parts(&parts, cut, |lo, _, to| {
            for (k, e) in to.iter_mut().enumerate() {
                *e = vertex(lo + k);
            }
        });
        for e in each.iter().filter(|e| e.hit) {
            sums.take::<CAREFUL>(e);
        }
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

/// The volume with `float` voxels of the same values.
fn in_float(g: &mut Globals, io: &mut Io, src: &Mri) -> Result<Mri, Fatal> {
    let (w, h, d) = (src.vg.width, src.vg.height, src.vg.depth);
    let mut m = mri_alloc_sequence(g, io.out, io.err, w, h, d, MRI_FLOAT, 1)?;
    m.outside_val = src.outside_val;
    for s in 0..d {
        for row in 0..h {
            for c in 0..w {
                let v = mri_get_vox_val(g, io.err, src, c, row, s, 0, 0)?;
                mri_set_vox_val(g, io.err, &mut m, c, row, s, 0, v, 0)?;
            }
        }
    }
    Ok(m)
}

/// The columns of the upper three rows of an affine matrix.
fn columns(m: &Matrix) -> [[f32; 3]; 4] {
    std::array::from_fn(|c| std::array::from_fn(|r| m.relt(r as i32 + 1, c as i32 + 1)))
}

/// `MRIvol2surfVSM`'s value at one point: the point in voxels (`AffineMV`, in `float`), 0 where the voxel nearest
/// to it is outside, else that voxel or `MRIsampleSeqVolume`'s value.
#[inline]
fn value(
    m: &Mri,
    frames: &Frames,
    a: &[[f32; 3]; 4],
    [x, y, z]: [f32; 3],
    trilinear: bool,
    careful: bool,
) -> f32 {
    let p: [f32; 3] = if careful {
        std::array::from_fn(|i| {
            add(
                add(add(mul(x, a[0][i]), mul(y, a[1][i])), mul(z, a[2][i])),
                mul(1.0, a[3][i]),
            )
        })
    } else {
        std::array::from_fn(|i| x * a[0][i] + y * a[1][i] + z * a[2][i] + a[3][i])
    };
    let size = [m.vg.width, m.vg.height, m.vg.depth];
    let mut near = [0usize; 3];
    for i in 0..3 {
        // `nint`, inside when -1 < t < size (a NaN is outside)
        let v = f64::from(p[i]);
        let t = if v < 0.0 { v - 0.5 } else { v + 0.5 };
        if !(t > -1.0 && t < f64::from(size[i])) {
            return 0.0;
        }
        near[i] = t as i32 as usize;
    }
    if !trilinear {
        let (w, h) = (m.vg.width as usize, m.vg.height as usize);
        return frames.voxel(0, (near[2] * h + near[1]) * w + near[0]);
    }
    let [x, y, z] = p.map(f64::from);
    Trilinear::of(m, x, y, z).map_or(frames.outside, |t| frames.trilinear(0, &t))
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
