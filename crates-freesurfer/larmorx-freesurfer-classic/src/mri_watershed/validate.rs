// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The surface compared with a template of the brain's shape (`mri_watershed/mri_watershed.cpp`):
//! the sphere (`Sphere`, `SphereAverageVals`, 257-337; `SphereCenterCOG`, `SphereScale`,
//! `Sphereadius`, 7716-7768), `ValidationSurfaceShape` (7534-7713), `initSurfaces` (7770-7812),
//! `MRISdistanceToCOG` (7814-7846), `mrisComputeCorrelationErrorLocal` (7848-7923),
//! `mrisRigidBodyAlignGlobal` (7955-8104), `mrisLocalizeErrors` (8108-8235), `MRISscaleFields`
//! (8250-8386), `mrisAverageGradients` (8471-8517), `MRISCorrectSurface` (8522-8886).
//!
//! The template (`average/rigidly_aligned_brain_template.tif`) holds, over the sphere, the mean
//! and the variance of the brain surface's curvature (frames 0 and 1) and of its distance to its
//! centre (frames 3 and 4). FreeSurfer keeps each field on a copy of the surface; only the values
//! are read, and only they are kept here ([`Fields`]).
//!
//! - **FS-1664** (a wrong result): `mrisLocalizeErrors` erodes and dilates the marks of the wrong
//!   vertices by averaging over neighbours, but `SphereAverageVals` adds the neighbours' values
//!   of the surface the sphere was read from, always 0, not the sphere's own marks. Every mark is
//!   eroded away: no vertex is ever wrong, the shape is always accepted, and `-atlas` never
//!   corrects one. By default the sphere's own values are averaged (as the function's name, its
//!   two passes and the messages say); a shape with more than a fifth of wrong vertices is then
//!   refused, which also changes the fine segmentation's force. `reproduce`: always accepted.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::FS_1664;
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::utils::{
    fast_approx_atan2f_choice, fast_approx_atan2f_note, fast_approx_atan2f_value,
};
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::metric::NORM_MEAN;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp::{self, Mrisp};
use larmorx_freesurfer_surf::views::ORIGINAL_VERTICES;
use larmorx_freesurfer_surf::{
    metric, mp, mp_slow, nbhd, positions, props5, props6, props8, props10, readwrite, valfilter,
};

use super::fit::{Motion, move_vertices, smooth_surface, source_file, tanhf};
use super::geom::{Nbrs, limit, map, normals, nverts, positions as pos_of, spread, tension};
use super::main::Run;
use super::template::{home_file, io};
use super::types::MriVariables;

/// `ITER_SMOOTH`, `NBR_AVGS`, `NBR_NGBS`.
const ITER_SMOOTH: i32 = 10;
const NBR_AVGS: i32 = 20;
const NBR_NGBS: i32 = 2;
/// `CORR_THRESHOLD`.
const CORR_THRESHOLD: f32 = 5.3;
/// `ERROR_THRESHOLD`.
const ERROR_THRESHOLD: f32 = 25.0;

/// `Sphere::Vertex`: the fields the skull strip uses.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SphereVertex {
    pub marked: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub tx: f32,
    pub ty: f32,
    pub tz: f32,
    pub odx: f32,
    pub odz: f32,
    pub tdx: f32,
    pub tdz: f32,
    pub mean: f32,
    pub val: f32,
    pub curv: f32,
}

/// `Sphere`: the icosahedron `ic5.tri`, its values and its neighbour lists.
#[derive(Clone, Debug, Default)]
pub struct Sphere {
    pub vertices: Vec<SphereVertex>,
    pub radius: f32,
    pub status: MrisStatus,
    nbrs: Nbrs,
}

impl Sphere {
    /// `Sphere(mris)` with the vertices of `mris`.
    fn new(mris: &Mris) -> Sphere {
        Sphere {
            vertices: (0..nverts(mris))
                .map(|k| {
                    let v = mris.vertex(k);
                    SphereVertex {
                        x: v.x,
                        y: v.y,
                        z: v.z,
                        ..SphereVertex::default()
                    }
                })
                .collect(),
            radius: 0.0,
            status: mris.status,
            nbrs: Nbrs::new(mris),
        }
    }

    /// `SphereCenterCOG`, `Sphereadius` and `SphereScale`: centred on its vertices' mean, its
    /// root-mean-square radius made 100.
    fn center_and_scale(&mut self) {
        let n = self.vertices.len() as f64;
        let mut c = [0.0f64; 3];
        for v in &self.vertices {
            c[0] += f64::from(v.x);
            c[1] += f64::from(v.y);
            c[2] += f64::from(v.z);
        }
        for x in &mut c {
            *x /= n;
        }
        let mut r = 0.0f64;
        for v in &mut self.vertices {
            v.x = (f64::from(v.x) - c[0]) as f32;
            v.y = (f64::from(v.y) - c[1]) as f32;
            v.z = (f64::from(v.z) - c[2]) as f32;
            r += f64::from(v.x * v.x);
            r += f64::from(v.y * v.y);
            r += f64::from(v.z * v.z);
        }
        self.radius = (r / n).sqrt() as f32;
        let s = 100.0 / f64::from(self.radius);
        for v in &mut self.vertices {
            v.x = (f64::from(v.x) * s) as f32;
            v.y = (f64::from(v.y) * s) as f32;
            v.z = (f64::from(v.z) * s) as f32;
        }
        self.radius = 100.0;
    }

    /// `SphereAverageVals(sphere, navgs)`: each value the mean of itself and its neighbours',
    /// `navgs` times; the neighbours' values the sphere's own (`own`), or 0 as FreeSurfer reads
    /// them (FS-1664).
    fn average_vals(&mut self, navgs: i32, own: bool) {
        for _ in 0..navgs {
            for k in 0..self.vertices.len() {
                let nb = self.nbrs.of(k);
                let mut val = self.vertices[k].val;
                for &m in nb {
                    val += if own {
                        self.vertices[m as usize].val
                    } else {
                        0.0
                    };
                }
                self.vertices[k].tdx = val / (nb.len() + 1) as f32;
            }
            for v in &mut self.vertices {
                v.val = v.tdx;
            }
        }
    }

    /// `SphereChangeCoordinates(mris, sphere)`: the surface's positions, radius and status set to
    /// the sphere's.
    fn give_coordinates(&self, g: &mut Globals, r: &mut Run, mris: &mut Mris) -> Result<(), Fatal> {
        let file = source_file();
        for (k, v) in self.vertices.iter().enumerate() {
            coords::set_xyz(g, io!(r), mris, k as i32, v.x, v.y, v.z, &file, 7932)?;
        }
        mris.radius = f64::from(self.radius);
        mris.status = self.status;
        Ok(())
    }
}

/// The template's fields on the surface's vertices (`mris_curv`, `mris_var_curv`, `mris_dCOG`,
/// `mris_var_dCOG`): the curvature's mean and variance, the distance's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fields {
    pub curv: Vec<f32>,
    pub var_curv: Vec<f32>,
    pub dcog: Vec<f32>,
    pub var_dcog: Vec<f32>,
}

/// `MRISdistanceToCOG(mris)`: each vertex's curvature set to its distance from the vertices' mean.
pub fn distance_to_cog(mris: &mut Mris) {
    let n = nverts(mris);
    let mut c = [0.0f64; 3];
    for k in 0..n {
        let v = mris.vertex(k);
        c[0] += f64::from(v.x);
        c[1] += f64::from(v.y);
        c[2] += f64::from(v.z);
    }
    for x in &mut c {
        *x /= f64::from(mris.nvertices);
    }
    for k in 0..n {
        let v = mris.vertex_mut(k);
        let (x, y, z) = (
            f64::from(v.x) - c[0],
            f64::from(v.y) - c[1],
            f64::from(v.z) - c[2],
        );
        v.curv = (x * x + y * y + z * z).sqrt() as f32;
    }
}

/// `initSurfaces(mris_curv, mris_dCOG, sphere)`: the first copy smoothed, its mean curvature
/// averaged 20 times and normalized; the second at the same positions, its distances to its
/// centre averaged and normalized; both then given the sphere's positions.
fn init_surfaces(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    curv: &mut Mris,
    dcog: &mut Mris,
    sphere: &Sphere,
) -> Result<(), Fatal> {
    let dir = r.dir;
    smooth_surface(g, sg, r, curv, ITER_SMOOTH)?;
    positions::save_vertex_positions(g, io!(r), curv, ORIGINAL_VERTICES)?;
    nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), curv, NBR_NGBS)?;
    mp::compute_metric_properties(g, sg, io!(r), curv)?;
    props6::compute_second_fundamental_form(g, sg, io!(r), dir, curv)?;
    props5::use_mean_curvature(curv);
    props10::mris_average_curvatures(curv, NBR_AVGS);
    metric::normalize_curvature(io!(r), curv, NORM_MEAN);
    let file = source_file();
    for (k, p) in pos_of(curv).into_iter().enumerate() {
        coords::set_xyz(g, io!(r), dcog, k as i32, p[0], p[1], p[2], &file, 7946)?;
    }
    dcog.radius = curv.radius;
    dcog.status = curv.status;
    positions::save_vertex_positions(g, io!(r), dcog, ORIGINAL_VERTICES)?;
    nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), dcog, NBR_NGBS)?;
    mp::compute_metric_properties(g, sg, io!(r), dcog)?;
    distance_to_cog(dcog);
    props10::mris_average_curvatures(dcog, NBR_AVGS);
    metric::normalize_curvature(io!(r), dcog, NORM_MEAN);
    sphere.give_coordinates(g, r, curv)?;
    sphere.give_coordinates(g, r, dcog)
}

/// The template compared with a field: what `mrisComputeCorrelationErrorLocal` needs beside the
/// surface.
struct Correlation<'a> {
    template: &'a Mrisp,
    libm: Libm,
    use_atan2f: bool,
    threads: usize,
}

impl Correlation<'_> {
    /// `mrisComputeCorrelationErrorLocal(mris, parms, 1)` of the values `src` at the positions
    /// `pos` against frame `fno`: the mean of the squared differences over the standard
    /// deviations (4 where it is 0), leaving out what is not finite or above 5.3; the variance of
    /// the squares in `var` (`parms->momentum`), unchanged and the answer 1000 when nothing is
    /// left. With whether FS-06's notice is due.
    fn error(
        &self,
        pos: &[[f32; 3]],
        radius: f32,
        src: &[f32],
        fno: i32,
        var: &mut f64,
        note: &mut bool,
    ) -> f64 {
        let val = |p: &[f32; 3], fno: i32| {
            mrisp::function_val(
                self.template,
                &self.libm,
                self.use_atan2f,
                radius,
                p[0],
                p[1],
                p[2],
                fno,
            )
        };
        let terms = map(self.threads, pos.len(), |k| {
            let (target, n1) = val(&pos[k], fno);
            let (std, n2) = val(&pos[k], fno + 1);
            let mut std = std.sqrt();
            if std.abs() < f64::from(f32::EPSILON) {
                std = 4.0;
            }
            ((f64::from(src[k]) - target) / std, n1 || n2)
        });
        let (mut sse, mut var_sse, mut count) = (0.0f64, 0.0f64, 0i32);
        for (delta, n) in terms {
            *note |= n;
            if !delta.is_finite() || delta > f64::from(CORR_THRESHOLD) {
                continue;
            }
            let d = delta * delta;
            sse += d;
            var_sse += d * d;
            count += 1;
        }
        if count == 0 {
            return 1000.0;
        }
        sse /= f64::from(count);
        *var = var_sse / f64::from(count) - sse * sse;
        sse
    }
}

/// `%w.pf` of a number.
fn f(x: f64, w: usize, p: usize) -> String {
    format!("{:>w$}", cfmt::f(x, p))
}

/// `ValidationSurfaceShape(MRI_var)`: the surface smoothed; the curvature and distance fields of
/// a smoothed copy of the surface as it was, put on the sphere, compared with the template (after
/// a rigid alignment with `-atlas`); the template's fields at the surface's vertices kept in
/// `v.fields`. The answer of [`localize_errors`]: 1 where the shape is accepted.
pub fn validation_surface_shape(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
) -> Result<i32, Fatal> {
    v.sphere = Sphere::default();
    v.fields = Fields::default();
    let fname = home_file(r, "lib/bem/ic5.tri")?;
    let dir = r.dir;
    let Some(ico) = readwrite::read(g, sg, io!(r), dir, &fname, true)? else {
        let m = format!("{}: could not open surface file {fname}", super::main::NAME);
        log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let mut sphere = Sphere::new(&ico);
    drop(ico);
    sphere.center_and_scale();

    let mut mris = v.mris.take().expect("the surface");
    let mut curv = props8::clone(g, sg, io!(r), &mris)?;
    let mut dcog = props8::clone(g, sg, io!(r), &mris)?;
    init_surfaces(g, sg, r, &mut curv, &mut dcog, &sphere)?;
    smooth_surface(g, sg, r, &mut mris, ITER_SMOOTH)?;
    v.mris = Some(mris);

    let fname = home_file(r, "average/rigidly_aligned_brain_template.tif")?;
    let Some(template) = mrisp::read(g, r.out, r.err, r.env, dir, &fname)? else {
        let m = format!("Could not open the file {fname}\n");
        log::error_exit(g, r.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let values = |m: &Mris| -> Vec<f32> { (0..nverts(m)).map(|k| m.vertex(k).curv).collect() };
    let (own_curv, own_dcog) = (values(&curv), values(&dcog));
    drop(dcog);
    let corr = Correlation {
        template: &template,
        libm: Libm::quiet(g.mode()),
        use_atan2f: fast_approx_atan2f_choice(g, r.env, r.out),
        threads: g.threads,
    };
    let radius = curv.radius as f32;
    let mut momentum = 0.0f64;
    let mut note = false;
    let mut both = |pos: &[[f32; 3]], momentum: &mut f64| {
        let s = corr.error(pos, radius, &own_curv, 0, momentum, &mut note);
        let v = *momentum;
        let t = corr.error(pos, radius, &own_dcog, 3, momentum, &mut note);
        ((s + t) / 2.0, (v + *momentum) / 2.0)
    };
    let (init_sse, var_init) = both(&pos_of(&curv), &mut momentum);
    if v.atlas != 0 {
        let _ = write!(r.out, "\nRigid alignment...");
        rigid_body_align(g, r, &mut curv, &mut momentum, &mut both);
        let _ = write!(r.out, "\ndone");
    } else {
        let _ = write!(
            r.out,
            "\nNo Rigid alignment: -atlas Mode Off (basic atlas / no registration)"
        );
    }
    // the rotated positions are read by the two passes below, then no more
    let mut field = |g: &mut Globals, r: &mut Run, curv: &mut Mris, fno: i32| {
        mrisp::values(g, sg, io!(r), &template, curv, fno)
    };
    v.fields = Fields {
        curv: field(g, r, &mut curv, 0)?,
        var_curv: field(g, r, &mut curv, 1)?,
        dcog: field(g, r, &mut curv, 3)?,
        var_dcog: field(g, r, &mut curv, 4)?,
    };
    let (rot_sse, var_rot) = both(&pos_of(&curv), &mut momentum);
    if note {
        fast_approx_atan2f_note(g);
    }
    let _ = write!(
        r.out,
        "\n      before rotation: sse = {}, sigma = {}\n      after  rotation: sse = {}, sigma = {}",
        f(init_sse, 2, 2),
        f(var_init.sqrt(), 2, 2),
        f(rot_sse, 2, 2),
        f(var_rot.sqrt(), 2, 2)
    );
    let validation = localize_errors(g, r, &own_curv, &own_dcog, &v.fields, &mut sphere);
    v.sphere = sphere;
    if validation == 0 {
        let _ = write!(
            r.out,
            "\n\n      The surface validation has detected a possible Error\n"
        );
        if v.atlas == 0 {
            let _ = write!(
                r.out,
                "      If the final segmentation is not valid,\n      try using the option '-atlas'\n"
            );
        }
    } else {
        let _ = write!(
            r.out,
            "\n      Validation of the shape of the surface done."
        );
    }
    let _ = r.out.flush();
    Ok(validation)
}

/// `mrisRigidBodyAlignGlobal(mris_curv, mris_dist, parms, DEFAULT_MODE, 4, 32, 8)`: from 32 to
/// 4 degrees, halved each time, the best of the nine by nine by nine rotations up to that angle
/// (the least mean of the two fields' errors; the place now where none is better), then the
/// surface turned by it. The two fields' surfaces hold the same positions, so one is turned.
fn rigid_body_align(
    g: &mut Globals,
    r: &mut Run,
    mris: &mut Mris,
    momentum: &mut f64,
    both: &mut impl FnMut(&[[f32; 3]], &mut f64) -> (f64, f64),
) {
    use std::f64::consts::PI;
    let radians = |deg: f32| ((2.0 * PI * f64::from(deg)) / 360.0) as f32;
    let deg = |rad: f64| f64::from(((360.0 * rad) / (2.0 * PI)) as f32);
    let zero = |x: f64| x.abs() < f64::from(f32::EPSILON);
    let (min_degrees, max_degrees) = (radians(4.0), radians(32.0));
    let nangles = 8.0f32;
    let mut degrees = f64::from(max_degrees);
    while degrees >= f64::from(min_degrees) {
        let mut best = [0.0f64; 3];
        let base = pos_of(mris);
        let (mut min_sse, _) = both(&base, momentum);
        let delta = 2.0 * degrees / f64::from(nangles);
        let mut alpha = -degrees;
        while alpha <= degrees {
            let mut beta = -degrees;
            while beta <= degrees {
                let mut gamma = -degrees;
                while gamma <= degrees {
                    coords::rotate(g, mris, alpha as f32, beta as f32, gamma as f32);
                    let (sse, _) = both(&pos_of(mris), momentum);
                    put(mris, &base);
                    if sse < min_sse {
                        best = [alpha, beta, gamma];
                        min_sse = sse;
                    }
                    gamma += delta;
                }
                beta += delta;
            }
            alpha += delta;
        }
        let [a, b, c] = best;
        let _ = write!(
            r.out,
            "\n      scanning {} degree nbhd, min sse = {} at ({}, {}, {})",
            f(deg(degrees), 5, 2),
            f(min_sse, 5, 2),
            f(deg(a), 5, 2),
            f(deg(b), 5, 2),
            f(deg(c), 5, 2)
        );
        let _ = r.out.flush();
        if !zero(a) || !zero(b) || !zero(c) {
            coords::rotate(g, mris, a as f32, b as f32, c as f32);
            both(&pos_of(mris), momentum);
        }
        degrees /= 2.0;
    }
}

/// The surface's positions set to `pos` (`MRISrestoreVertexPositions`).
fn put(mris: &mut Mris, pos: &[[f32; 3]]) {
    for (k, p) in pos.iter().enumerate() {
        let v = mris.vertex_mut(k);
        (v.x, v.y, v.z) = (p[0], p[1], p[2]);
    }
}

/// `mrisLocalizeErrors(mris_curv, mris_dCOG, MRI_var, sphere)`: the vertices whose two fields
/// differ from the template's by 25 times its variances (their mean) or more are marked on the
/// sphere; the marks eroded (three averages, those under 1 cleared), dilated (five averages, over
/// the marked vertices; three more); 0 when more than a fifth of the vertices stay marked, with
/// the share of them farther from the centre than the template and of those nearer. FS-1664.
fn localize_errors(
    g: &mut Globals,
    r: &mut Run,
    curv: &[f32],
    dcog: &[f32],
    t: &Fields,
    sphere: &mut Sphere,
) -> i32 {
    let _ = write!(
        r.out,
        "\nLocalization of inacurate regions: Erosion-Dilation steps"
    );
    let n = sphere.vertices.len();
    let (mut mean_sse, mut var_sse, mut wrong) = (0.0f64, 0.0f64, 0i32);
    for (k, v) in sphere.vertices.iter_mut().enumerate() {
        let sq = |a: f32, b: f32, var: f32| f64::from((a - b) * (a - b) / var);
        let mut sse = sq(curv[k], t.curv[k], t.var_curv[k]);
        sse += sq(dcog[k], t.dcog[k], t.var_dcog[k]);
        sse /= 2.0;
        mean_sse += sse;
        var_sse += sse * sse;
        if sse < f64::from(ERROR_THRESHOLD) {
            v.val = 0.0;
        } else {
            wrong += 1;
            v.val = 1.0;
        }
        v.curv = sse as f32;
    }
    mean_sse /= n as f64;
    var_sse = var_sse / n as f64 - mean_sse * mean_sse;
    let own = r.own_marks || !g.notices.reproduce();
    // FreeSurfer's marks never survive: the corrected ones that do are what it loses
    let kept = |s: &Sphere| s.vertices.iter().filter(|v| v.val > 0.0).count();
    let mut lost = 0;
    if !own {
        let mut corrected = sphere.clone();
        erode_dilate(&mut corrected, true);
        lost = kept(&corrected);
    }
    erode_dilate(sphere, own);
    if own {
        lost = kept(sphere);
    }
    if lost != 0 {
        g.notices.add(
            &FS_1664,
            "mri_watershed: FreeSurfer's erosion clears every vertex whose shape differs from the \
             template's (it averages with zeros): the shape is always accepted there",
        );
    }
    let (mut wrong2, mut pos, mut neg) = (0i32, 0.0f32, 0.0f32);
    for (k, v) in sphere.vertices.iter_mut().enumerate() {
        if v.val > 0.0 {
            wrong2 += 1;
            v.val = 1.0;
            if dcog[k] - t.dcog[k] > 0.0 {
                pos += 1.0;
            } else {
                neg += 1.0;
            }
        }
    }
    let percent = |c: i32| 100.0 * f64::from(c as f32) / n as f64;
    let validation = percent(wrong2) as f32;
    let _ = write!(
        r.out,
        "\n      the sse mean is {}, its var is {}   \n      before Erosion-Dilatation {}% of \
         inacurate vertices\n      after  Erosion-Dilatation {}% of inacurate vertices",
        f(mean_sse, 5, 2),
        f(var_sse.sqrt(), 5, 2),
        f(percent(wrong), 5, 2),
        f(f64::from(validation), 5, 2)
    );
    let refused = f64::from(validation) > 20.0;
    if !refused {
        return 1;
    }
    neg = (100.0 * f64::from(neg) / f64::from(wrong2 as f32)) as f32;
    pos = (100.0 * f64::from(pos) / f64::from(wrong2 as f32)) as f32;
    let _ = write!(
        r.out,
        "\n            {}% of 'positive' inacurate vertices\n            {}% of 'negative' inacurate vertices",
        f(f64::from(pos), 5, 2),
        f(f64::from(neg), 5, 2)
    );
    0
}

/// [`localize_errors`]' erosion and dilation of the sphere's marks.
fn erode_dilate(sphere: &mut Sphere, own: bool) {
    sphere.average_vals(3, own);
    for v in &mut sphere.vertices {
        if v.val < 1.0 {
            v.val = 0.0;
        }
    }
    sphere.average_vals(5, own);
    for v in &mut sphere.vertices {
        v.val = if v.val > 0.0 && v.curv > ERROR_THRESHOLD {
            1.0
        } else {
            0.0
        };
    }
    sphere.average_vals(3, own);
}

/// The field [`scale_fields`] scales (`CURV_MODE`, `DIST_MODE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Curvature,
    Distance,
}

/// `MRISscaleFields(mris, fdst, vdst, which)`: the surface's own field (at its original positions:
/// the mean curvature, or the distance to the centre, averaged 20 times), and the template's
/// scaled to its mean and variance; then up to ten times again over the vertices within `sqrt(10)`
/// standard deviations, until the mean settles. (Each time the variance's sum starts from the last
/// variance, not from 0: one part in the number of vertices, kept.)
pub fn scale_fields(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
    which: Field,
) -> Result<(), Fatal> {
    let dir = r.dir;
    let mut mris = v.mris.take().expect("the surface");
    positions::restore_vertex_positions(g, io!(r), &mut mris, ORIGINAL_VERTICES)?;
    nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), &mut mris, NBR_NGBS)?;
    mp::compute_metric_properties(g, sg, io!(r), &mut mris)?;
    if which == Field::Curvature {
        props6::compute_second_fundamental_form(g, sg, io!(r), dir, &mut mris)?;
        props5::use_mean_curvature(&mut mris);
    } else {
        distance_to_cog(&mut mris);
    }
    props10::mris_average_curvatures(&mut mris, NBR_AVGS);
    let own: Vec<f32> = (0..nverts(&mris)).map(|k| mris.vertex(k).curv).collect();
    let (dst, var_dst) = match which {
        Field::Curvature => (&mut v.fields.curv, &mut v.fields.var_curv),
        Field::Distance => (&mut v.fields.dcog, &mut v.fields.var_dcog),
    };
    scale_field(&own, dst, var_dst);
    if which == Field::Distance {
        mp::compute_metric_properties(g, sg, io!(r), &mut mris)?;
        props6::compute_second_fundamental_form(g, sg, io!(r), dir, &mut mris)?;
        props5::use_mean_curvature(&mut mris);
    }
    v.mris = Some(mris);
    let _ = r.out.flush();
    Ok(())
}

/// [`scale_fields`]' arithmetic: the template's means `dst` and variances `var_dst` scaled to
/// the field `own`.
fn scale_field(own: &[f32], dst: &mut [f32], var_dst: &mut [f32]) {
    const THRESHOLD: f64 = 0.01;
    let n = own.len() as f64;
    let moments = |t: &[f32]| {
        let (mut m, mut s) = (0.0f64, 0.0f64);
        for &x in t {
            let x = f64::from(x);
            m += x;
            s += x * x;
        }
        m /= n;
        (m, s / n - m * m)
    };
    let (mut field, mut var) = moments(own);
    let mut sigma = var.sqrt();
    let (mut old_field, mut old_var) = moments(dst);
    let mut old_sigma = old_var.sqrt();
    let mut iter = 10;
    let mut stop = 0.1f64;
    loop {
        for (d, s) in dst.iter_mut().zip(var_dst.iter_mut()) {
            *d = ((f64::from(*d) - old_field) * sigma / old_sigma + field) as f32;
            *s = (f64::from(*s) * (var / old_var)) as f32;
        }
        if iter < 10 {
            stop = (stop + (old_field - field).abs() / sigma) / 2.0;
        }
        (old_field, old_var, old_sigma) = (field, var, sigma);
        if iter == 0 || !(stop > THRESHOLD) {
            break;
        }
        iter -= 1;
        // `field = var == 0;`: the variance's sum goes on from the last variance
        field = if var == 0.0 { 1.0 } else { 0.0 };
        let mut count = 0.0f64;
        for ((&o, &d), &s) in own.iter().zip(dst.iter()).zip(var_dst.iter()) {
            let sse = f64::from((o - d) * (o - d) / s);
            if sse < 10.0 {
                let x = f64::from(o);
                field += x;
                var += x * x;
                count += 1.0;
            }
        }
        field /= count;
        var = var / count - field * field;
        sigma = var.sqrt();
    }
}

/// `mrisAverageGradients(mris, niter)`: each step the mean of itself and of the neighbours' that do
/// not point the other way, `niter` times.
fn average_gradients(threads: usize, nb: &Nbrs, od: &mut Vec<[f32; 3]>, niter: i32) {
    for _ in 0..niter {
        let from = &*od;
        let next = map(threads, from.len(), |k| {
            let o = from[k];
            let mut d = o;
            let mut num = 0.0f32;
            for &m in nb.of(k) {
                let q = from[m as usize];
                if q[0] * o[0] + q[1] * o[1] + q[2] * o[2] < 0.0 {
                    continue;
                }
                num += 1.0;
                for i in 0..3 {
                    d[i] += q[i];
                }
            }
            num += 1.0;
            [d[0] / num, d[1] / num, d[2] / num]
        });
        *od = next;
    }
}

/// `MRISCorrectSurface(MRI_var)` (`-atlas`, a shape refused): the marked vertices pulled to the
/// template's distance from the centre (`0.5 tanh(2 difference / standard deviation)`, averaged
/// twice), the rest held, the steps averaged with their neighbours'; `<n> iterations`.
pub fn correct_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    v: &mut MriVariables,
) -> Result<(), Fatal> {
    let mut mris = v.mris.take().expect("the surface");
    nbhd::set_neighborhood_size_and_dist(g, sg, io!(r), &mut mris, 1)?;
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    let nb = Nbrs::new(&mris);
    let n = nverts(&mris);
    let libm = Libm::quiet(g.mode());
    let mut m = Motion::new(n);
    let mut iter = 0;
    loop {
        let (pos, nor) = (pos_of(&mris), normals(&mris));
        let mut c = [0.0f64; 3];
        for p in &pos {
            for i in 0..3 {
                c[i] += f64::from(p[i]);
            }
        }
        for x in &mut c {
            *x /= n as f64;
        }
        for (k, p) in pos.iter().enumerate() {
            let mut force = 0.0f32;
            if v.sphere.vertices[k].val != 0.0 {
                let dcog = distance(p, &c);
                force = ((f64::from(v.fields.dcog[k]) - dcog)
                    / f64::from(v.fields.var_dcog[k].sqrt())) as f32;
                force = (0.5 * f64::from(tanhf(&libm, 2.0 * force))) as f32;
            }
            mris.vertex_mut(k).val = force;
        }
        valfilter::average_vals(&mut mris, 2);
        let (mut lm, mut d10) = (0.0f64, 0.0f64);
        for (k, &p) in pos.iter().enumerate() {
            let t = tension(&pos, nb.of(k), p, nor[k]);
            lm += f64::from(t.sd);
            let force3 = mris.vertex(k).val;
            let od = m.od[k];
            let (ct, force1) =
                if force3 != 0.0 || od[0] * od[0] + od[1] * od[1] + od[2] * od[2] != 0.0 {
                    (0.8f32, 0.5f32)
                } else {
                    (0.2, 0.1)
                };
            let d: [f32; 3] = std::array::from_fn(|i| {
                0.8 * od[i] + 0.9 * (t.st[i] * ct + force1 * t.sn[i] + nor[k][i] * force3)
            });
            m.od[k] = if force3.abs() < f32::EPSILON {
                [0.0; 3]
            } else {
                limit(d)
            };
        }
        average_gradients(g.threads, &nb, &mut m.od, 3);
        for (h, &p) in m.hist.iter_mut().zip(&pos) {
            d10 += spread(h, iter, p) / 4.0;
        }
        move_vertices(g, r, &mut mris, &pos, &m.od, 8799)?;
        let cout = m.converge(iter, lm, d10, n);
        mp_slow::compute_normals(g, sg, io!(r), &mut mris);
        let stop = (iter > 10 && 10000.0 * cout < 1.0) || iter > 48;
        iter += 1;
        if stop {
            break;
        }
    }
    let _ = write!(r.out, "{iter} iterations");
    mp_slow::compute_normals(g, sg, io!(r), &mut mris);
    v.mris = Some(mris);
    let _ = r.out.flush();
    Ok(())
}

/// The distance of a vertex from a centre (in `double`).
#[inline(always)]
pub fn distance(p: &[f32; 3], c: &[f64; 3]) -> f64 {
    let d: [f64; 3] = std::array::from_fn(|i| f64::from(p[i]) - c[i]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Kept for the callers that sample the arctangent's table themselves.
#[doc(hidden)]
pub fn table_atan2f(y: f32, x: f32) -> f32 {
    fast_approx_atan2f_value(false, y, x).0
}
