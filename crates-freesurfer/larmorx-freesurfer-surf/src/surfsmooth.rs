// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Smoothing of values on a surface (queue item 3.5-23): averages with the neighbours
//! (`utils/mrisurf_mri.cpp` 5281-5573, `MRISsmoothMRI` and `MRISsmoothMRIFast`), how many of them stand for a
//! Gaussian of a given width (`utils/mrisutils.cpp` 1102-1127, 1152-1174, `MRISfwhm2niters`,
//! `MRISfwhm2nitersSubj`), and a truncated Gaussian on a sphere (`utils/mrisurf_deform.cpp` 3808-3973,
//! `MRISgaussianSmooth`).

use std::path::Path;

use larmorx_core::math::{self, Libm};
use larmorx_freesurfer_core::cstd::{format_double, note_glibc07};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse::{add, div};
use larmorx_freesurfer_mri::mri::Mri;

use crate::aaa::{MrisStatus, SurfGlobals};
use crate::coords::{Io, avg_vertex_radius};
use crate::look::read_to_look;
use crate::mp::{compute_metric_properties, romp_partials, romp_total};
use crate::mris::Mris;
use crate::par;
use crate::props8::{ExtendedNeighbors, extended_neighbors};
use crate::resample::{store, values_of};

/// `sqrt(log(256.0))`, the width of a Gaussian at half its height over its standard deviation.
pub fn fwhm_per_std(g: &mut Globals) -> f64 {
    let libm = Libm::new(g.notices.mode());
    let x = libm.log(256.0).sqrt();
    note_glibc07(g, &libm, "log");
    x
}

/// `MRISfwhm2niters(fwhm, surf)`: the number of averages with the neighbours that smooth about as much
/// as a Gaussian `fwhm` wide on this surface: `floor(1.14 (4 pi std²) / (7 a) + 0.5)`, `a` the
/// average area of a vertex (scaled to the group's area when the surface carries one). The metric
/// properties are computed first.
pub fn fwhm2niters(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    fwhm: f64,
    surf: &mut Mris,
) -> Result<i32, Fatal> {
    compute_metric_properties(g, sg, io, surf)?;
    Ok(niters_of(g, fwhm, surf))
}

/// [`fwhm2niters`] with the surface's area known.
fn niters_of(g: &mut Globals, fwhm: f64, surf: &Mris) -> i32 {
    let mut area = f64::from(div(surf.total_area, surf.nvertices as f32));
    if surf.group_avg_surface_area > 0.0 {
        area *= f64::from(div(surf.group_avg_surface_area, surf.total_area));
    }
    let std = fwhm / fwhm_per_std(g);
    let n = (1.14 * (4.0 * std::f64::consts::PI * (std * std)) / (7.0 * area) + 0.5).floor();
    larmorx_freesurfer_core::cstd::double_to_int_x86(n)
}

/// `total_area` as `MRIScomputeMetricProperties` leaves it on a surface that is no sphere, from the
/// positions alone: the unripped faces' areas in `float`, summed in `double` over FreeSurfer's fixed ranges
/// of faces; `None` when that is not a finite number.
fn area_of(surf: &Mris) -> Option<f32> {
    let of = |fno: i32| {
        let face = surf.face(fno as usize);
        if face.ripflag != 0 {
            return 0.0;
        }
        let [a, b, c] = face.v.map(|v| {
            let v = surf.vertex(v as usize);
            [v.x, v.y, v.z]
        });
        let less = |p: [f32; 3], q: [f32; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        let (d, e) = (less(b, a), less(c, a));
        let n = [
            d[1] * e[2] - d[2] * e[1],
            d[2] * e[0] - d[0] * e[2],
            d[0] * e[1] - d[1] * e[0],
        ];
        f64::from((n[2] * n[2] + (n[0] * n[0] + n[1] * n[1])).sqrt() * 0.5)
    };
    let sums: Vec<f64> = romp_partials(0, surf.nfaces)
        .into_iter()
        .map(|(lo, hi)| (lo..hi).fold(0.0, |s, f| s + of(f)))
        .collect();
    let total = romp_total(0.0, &sums) as f32;
    total.is_finite().then_some(total)
}

/// `MRISfwhm2nitersSubj(fwhm, subject, hemi, surfname)`: [`fwhm2niters`] on
/// `$SUBJECTS_DIR/<subject>/surf/<hemi>.<surfname>`; -1 after `ERROR: SUBJECTS_DIR not defined in
/// environment` or `ERROR: could not read <file>`.
#[allow(clippy::too_many_arguments)]
pub fn fwhm2niters_subj(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    fwhm: f64,
    subject: &str,
    hemi: &str,
    surfname: &str,
) -> Result<i32, Fatal> {
    let Some(sd) = io.env.get("SUBJECTS_DIR") else {
        let _ = writeln!(io.out, "ERROR: SUBJECTS_DIR not defined in environment");
        return Ok(-1);
    };
    let path = format!("{}/{subject}/surf/{hemi}.{surfname}", sd.to_string_lossy());
    // (relay 6 of track G, speed: only the number of vertices and the area are used)
    let Some(mut surf) = read_to_look(g, sg, io, dir, &path, true)? else {
        let _ = writeln!(io.out, "ERROR: could not read {path}");
        return Ok(-1);
    };
    if surf.status == MrisStatus::SURFACE
        && let Some(a) = area_of(&surf)
    {
        surf.total_area = a;
        return Ok(niters_of(g, fwhm, &surf));
    }
    // (FreeSurfer computes the metric properties once more here: the same values)
    fwhm2niters(g, sg, io, fwhm, &mut surf)
}

/// The averages' lists: each kept vertex and the vertices summed with it, itself first.
struct Lists {
    starts: Vec<u32>,
    of: Vec<u32>,
}

impl Lists {
    /// A vertex outside the mask has an empty list; a neighbour that is ripped or outside the mask is
    /// left out.
    fn new(surf: &Mris, inside: Option<&[bool]>) -> Lists {
        let n = surf.nvertices as usize;
        let within = |v: usize| inside.is_none_or(|m| m[v]);
        let mut l = Lists {
            starts: vec![0],
            of: Vec::with_capacity(7 * n),
        };
        for vno in 0..n {
            if within(vno) {
                l.of.push(vno as u32);
                let t = surf.topology(vno);
                let k = usize::try_from(t.vnum).unwrap_or(0);
                for &nb in &t.v.as_deref().unwrap_or(&[])[..k] {
                    let nb = nb as usize;
                    if surf.vertex(nb).ripflag == 0 && within(nb) {
                        l.of.push(nb as u32);
                    }
                }
            }
            l.starts.push(l.of.len() as u32);
        }
        l
    }
}

/// `MRISsmoothMRI(surf, src, steps, mask, src)`: a volume of one value (or more frames) per vertex
/// averaged `steps` times, in place: each vertex takes the average, in `float`, of itself and its
/// neighbours of the step before. Ripped neighbours are left out; with a mask (of one row), a vertex
/// whose value there is below 0.5 becomes 0 and is left out of its neighbours' averages. `false` after
/// `ERROR: MRISsmoothMRIFast(): Surf/Src dimension mismatch` (or `Surf/Mask`).
///
/// FreeSurfer has a slower form of the same sums (`USE_FAST_SURF_SMOOTHER` set to 0), which gives the
/// same values.
pub fn smooth_mri(
    g: &mut Globals,
    io: &mut Io,
    surf: &Mris,
    src: &mut Mri,
    steps: i32,
    mask: Option<&Mri>,
) -> bool {
    let n = surf.nvertices as usize;
    let count = |m: &Mri| i64::from(m.vg.width) * i64::from(m.vg.height) * i64::from(m.vg.depth);
    for (m, what) in [(Some(&*src), "Src"), (mask, "Mask")] {
        if m.is_some_and(|m| count(m) != n as i64) {
            let _ = writeln!(
                io.out,
                "ERROR: MRISsmoothMRIFast(): Surf/{what} dimension mismatch"
            );
            return false;
        }
    }
    let inside: Option<Vec<bool>> = mask.map(|m| {
        let read = m.frame_reader(0);
        (0..n as i32)
            .map(|v| {
                let (w, h) = (m.vg.width, m.vg.height);
                let x = read
                    .as_ref()
                    .and_then(|r| r.get(v % w, v / w % h, v / w / h));
                x.is_none_or(|x| x >= 0.5 || x.is_nan())
            })
            .collect()
    });
    let lists = Lists::new(surf, inside.as_deref());
    let mut all = values_of(src);
    let parts = par::parts(g.threads, n);
    for frame in all.chunks_exact_mut(n) {
        if let Some(m) = &inside {
            for (v, &keep) in frame.iter_mut().zip(m) {
                if !keep {
                    *v = 0.0;
                }
            }
        }
        let mut now = frame.to_vec();
        let mut next = now.clone();
        for _ in 0..steps {
            let views = par::cut(&mut next, &parts);
            let now_ = &now;
            par::run_parts(&parts, views, |lo, hi, view: &mut [f32]| {
                for (v, out) in (lo..hi).zip(view) {
                    let of = &lists.of[lists.starts[v] as usize..lists.starts[v + 1] as usize];
                    let Some((&first, rest)) = of.split_first() else {
                        continue;
                    };
                    let mut sum = now_[first as usize];
                    for &k in rest {
                        sum = add(sum, now_[k as usize]);
                    }
                    *out = div(sum, of.len() as f32);
                }
            });
            std::mem::swap(&mut now, &mut next);
        }
        frame.copy_from_slice(&now);
    }
    store(src, &all);
    true
}

/// `MRISgaussianSmooth(surf, src, std, src, trunc)`: each vertex takes the sum, over the vertices within
/// `trunc` standard deviations along the sphere (found through its neighbours, depth first), of their
/// values times `f exp(-d² / (2 std²))`, `f` the Gaussian's height in the plane, `d` the radius of
/// vertex 0 times the angle between the two. The sums are not divided by the weights' own sum. The
/// radius, distances and areas on standard output; every vertex's `val2bak` is changed. `false` after
/// `ERROR: MRISgaussianSmooth: Surf/Src dimension mismatch`.
#[allow(clippy::too_many_arguments)]
pub fn gaussian_smooth(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    surf: &mut Mris,
    src: &mut Mri,
    std: f64,
    trunc: f64,
) -> Result<bool, Fatal> {
    if surf.nvertices != src.vg.width {
        let _ = writeln!(
            io.out,
            "ERROR: MRISgaussianSmooth: Surf/Src dimension mismatch"
        );
        return Ok(false);
    }
    let gf = |x: f64| format_double("%g", x).unwrap_or_default();
    compute_metric_properties(g, sg, io, surf)?;
    let libm = Libm::new(g.notices.mode());
    let n = surf.nvertices as usize;
    let v0 = surf.vertex(0);
    // the sum in float, kept as a double
    let radius2 = f64::from(add(add(v0.x * v0.x, v0.y * v0.y), v0.z * v0.z));
    let radius = radius2.sqrt();
    let dmax = trunc * std;
    let gvar2 = 2.0 * (std * std);
    let f = {
        let x = 1.0 / ((2.0 * std::f64::consts::PI).sqrt() * std);
        libm.pow(x, 2.0)
    };
    let thresh = radius2 * libm.cos(dmax / radius) * 1.0001;
    let _ = writeln!(
        io.out,
        "Radius = {}, gstd = {}, dmax = {}, GVar2 = {}, f = {}, dpt = {}",
        gf(radius),
        gf(std),
        gf(dmax),
        gf(gvar2),
        gf(f),
        gf(thresh)
    );
    let (avg, sd) = avg_vertex_radius(surf, true);
    let _ = write!(
        io.out,
        "Total Area = {} \nDist   = {} +/- {}\nRadius = {} +/- {}\nnvertices = {n}\n",
        gf(f64::from(surf.total_area)),
        gf(surf.avg_vertex_dist),
        gf(surf.std_vertex_dist),
        gf(avg),
        gf(sd.unwrap_or(0.0))
    );
    for v in surf.vertices.iter_mut().flatten() {
        v.val2bak = -1.0;
    }
    let old = values_of(src);
    let mut new = vec![0.0f32; old.len()];
    let mut found = ExtendedNeighbors::default();
    for vno in 0..n {
        extended_neighbors(
            surf,
            vno as i32,
            vno as i32,
            thresh,
            &mut found,
            surf.nvertices,
            1,
        );
        for (&other, &dot) in found.vno.iter().zip(&found.dot) {
            let cos = (dot / radius2).clamp(-1.0, 1.0);
            let theta = math::acos(cos);
            let d = radius * theta;
            let w = f * libm.exp(-(d * d) / gvar2);
            if vno == 10000 {
                let _ = writeln!(
                    io.out,
                    "{vno} {other} {} {} {} {} {}",
                    gf(dot),
                    gf(cos),
                    gf(theta),
                    gf(d),
                    gf(w)
                );
            }
            for (from, to) in old.chunks_exact(n).zip(new.chunks_exact_mut(n)) {
                let val = (w * f64::from(from[other as usize])) as f32;
                to[vno] = add(to[vno], val);
            }
        }
    }
    note_glibc07(g, &libm, "exp, cos and pow");
    store(src, &new);
    Ok(true)
}
