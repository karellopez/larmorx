// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! One map's statistics (`MRIS_curvatureStats_analyze` and what it calls: the map's values, its
//! extremes, its four surface integrals, its histogram; `mris_curvature_stats.cpp` 108-150,
//! 752-1495, 1590-1760, 1955-2432).

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1624, FS_1628, FS_1629, FS_1631, FS_1634};
use larmorx_core::math::{self, Libm};
use larmorx_freesurfer_core::cstd::note_glibc07;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_SIZE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_io::label::{label_alloc, label_write};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::basemisc::cprintd;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props5::{
    compute_average_curvature, use_gaussian_curvature, use_k1_curvature, use_k2_curvature,
    use_mean_curvature, use_principal_curvature_function,
};

use super::filters::{Filters, nverts};
use super::main::{Files, NAME};
use super::options::Options;
use crate::program::Run;

/// `e_secondOrderType`: the maps the program analyses (a curvature file's, `Raw`, and `-G`'s).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapKind {
    Raw,
    Gaussian,
    Mean,
    K1,
    K2,
    S,
    C,
    SI,
    BE,
    FI,
}

impl MapKind {
    /// `Gppch`: the name every line of the report starts with.
    pub fn name(self) -> &'static str {
        match self {
            MapKind::Raw => "Raw",
            MapKind::Gaussian => "K",
            MapKind::Mean => "H",
            MapKind::K1 => "k1",
            MapKind::K2 => "k2",
            MapKind::S => "S",
            MapKind::C => "C",
            MapKind::SI => "SI",
            MapKind::BE => "BE",
            MapKind::FI => "FI",
        }
    }
}

/// `f_sharpnessCurvature`: `(k1 - k2)²`.
fn sharpness(k1: f32, k2: f32) -> f32 {
    let d = sse::sub(k1, k2);
    sse::mul(d, d)
}

/// `f_bendingEnergyCurvature`: `k1² + k2²`.
fn bending_energy(k1: f32, k2: f32) -> f32 {
    sse::add(sse::mul(k1, k1), sse::mul(k2, k2))
}

/// `f_curvednessCurvature`: `sqrt((k1² + k2²) / 2)` in `double`.
fn curvedness(k1: f32, k2: f32) -> f32 {
    sse::sqrt64(sse::mul64(0.5, f64::from(bending_energy(k1, k2)))) as f32
}

/// `f_shapeIndexCurvature`: `atanf((k1 + k2) / (k2 - k1))`, 0 when they are equal; `atanf`
/// correctly rounded, or glibc's with `reproduce`.
fn shape_index(libm: &Libm, k1: f32, k2: f32) -> f32 {
    if k1 == k2 {
        return 0.0;
    }
    let x = sse::div(sse::add(k1, k2), sse::sub(k2, k1));
    if x.is_nan() {
        return x;
    }
    libm.choose32(
        || math::atan2(f64::from(x), 1.0) as f32,
        || math::atanf_glibc(x),
    )
}

/// `f_foldingIndexCurvature`: `|k1| (|k1| - |k2|)` in `float`.
fn folding_index(k1: f32, k2: f32) -> f32 {
    let (a, b) = (k1.abs(), k2.abs());
    sse::mul(a, sse::sub(a, b))
}

/// `MRIS_curvatures_prepare`: the map's values in the curvatures (a curvature file's are there
/// already), then the vertex areas' weights.
pub fn prepare(g: &mut Globals, mris: &mut Mris, o: &Options, kind: MapKind) {
    match kind {
        MapKind::Raw => NO_ERROR,
        MapKind::Gaussian => use_gaussian_curvature(mris),
        MapKind::Mean => use_mean_curvature(mris),
        MapKind::K1 => use_k1_curvature(g, mris),
        MapKind::K2 => use_k2_curvature(g, mris),
        MapKind::S => use_principal_curvature_function(g, mris, &sharpness),
        MapKind::C => use_principal_curvature_function(g, mris, &curvedness),
        MapKind::BE => use_principal_curvature_function(g, mris, &bending_energy),
        MapKind::SI => {
            let libm = Libm::new(g.notices.mode());
            let e = use_principal_curvature_function(g, mris, &|k1, k2| shape_index(&libm, k1, k2));
            note_glibc07(g, &libm, "atanf");
            e
        }
        MapKind::FI => use_principal_curvature_function(g, mris, &folding_index),
    };
    if o.area_normalize || o.area_weigh || o.area_normalize_frac || o.area_weigh_frac {
        area_post_process(g, mris, o);
    }
}

/// A range with `c` in it (a NaN changes nothing).
fn grown((low, high): (f32, f32), c: f32) -> (f32, f32) {
    (
        if c < low { c } else { low },
        if c > high { c } else { high },
    )
}

/// `MRISvertexAreaPostProcess`: each unripped curvature divided or multiplied by the vertex's area,
/// or by that area's part of the surface's (in this order when several are asked for); the
/// curvatures' range, which FreeSurfer starts from the first vertex's value before (FS-1628).
fn area_post_process(g: &mut Globals, mris: &mut Mris, o: &Options) {
    if nverts(mris) == 0 {
        return;
    }
    let total = mris.total_area;
    let first = mris.vertex(0).curv;
    let mut original = (first, first);
    let mut own: Option<(f32, f32)> = None;
    for vno in 0..nverts(mris) {
        let v = mris.vertex_mut(vno);
        if v.ripflag != 0 {
            continue;
        }
        if o.area_normalize {
            v.curv = sse::div(v.curv, v.area);
        }
        if o.area_weigh {
            v.curv = sse::mul(v.curv, v.area);
        }
        if o.area_normalize_frac {
            v.curv = sse::div(v.curv, sse::div(v.area, total));
        }
        if o.area_weigh_frac {
            v.curv = sse::mul(v.curv, sse::div(v.area, total));
        }
        let c = v.curv;
        original = grown(original, c);
        own = Some(grown(own.unwrap_or((c, c)), c));
    }
    let own = own.unwrap_or(original);
    (mris.min_curv, mris.max_curv) = if g.notices.reproduce() { original } else { own };
}

/// A map's extremes and their vertices.
#[derive(Clone, Copy)]
struct Extremes {
    min: f32,
    max: f32,
    at_min: i32,
    at_max: i32,
}

/// `MRISminMaxCurvaturesSearch`: the smallest and largest curvature of the unripped vertices, each
/// at its first vertex. FreeSurfer starts from the first vertex even when it is left out (FS-1628:
/// `reproduce`); the default from the first one counted.
fn search(g: &mut Globals, mris: &Mris) -> Extremes {
    let find = |first: usize| {
        let c = mris.vertex(first).curv;
        let mut e = Extremes {
            min: c,
            max: c,
            at_min: first as i32,
            at_max: first as i32,
        };
        for vno in first..nverts(mris) {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            if v.curv > e.max {
                (e.max, e.at_max) = (v.curv, vno as i32);
            }
            if v.curv < e.min {
                (e.min, e.at_min) = (v.curv, vno as i32);
            }
        }
        e
    };
    if nverts(mris) == 0 {
        return Extremes {
            min: 1e6,
            max: -1e6,
            at_min: 0,
            at_max: 0,
        };
    }
    let original = find(0);
    if mris.vertex(0).ripflag == 0 {
        return original;
    }
    let Some(first) = (0..nverts(mris)).find(|&v| mris.vertex(v).ripflag == 0) else {
        return original;
    };
    let own = find(first);
    if own.at_min != original.at_min || own.at_max != original.at_max {
        g.notices.add(
            &FS_1628,
            format!("{NAME}: the first vertex, which is left out, is one of the extremes FreeSurfer reports"),
        );
    }
    if g.notices.reproduce() { original } else { own }
}

/// `MRIS_minMaxCurve_report`: the extremes the surface carries (the Gaussian and mean curvature's
/// own for those maps) replaced by the searched ones, with FreeSurfer's warnings on standard
/// error where they differ, and the report's two lines.
fn min_max_report(g: &mut Globals, r: &mut Run, mris: &mut Mris, kind: MapKind) -> String {
    let (mut min, mut max) = match kind {
        MapKind::Gaussian => (mris.Kmin, mris.Kmax),
        MapKind::Mean => (mris.Hmin, mris.Hmax),
        _ => (mris.min_curv, mris.max_curv),
    };
    let e = search(g, mris);
    let name = kind.name();
    let f = |v: f32| cfmt::f(f64::from(v), 6);
    if min != e.min {
        let _ = writeln!(r.err, "\nWARN:{name:>5}{:<40}{}", " lookup   min:", f(min));
        let _ = writeln!(
            r.err,
            "WARN:{name:>5}{:<40}{}\tvertex = {}",
            " explicit min:",
            f(e.min),
            e.at_min
        );
        min = e.min;
        match kind {
            MapKind::Gaussian => mris.Kmin = min,
            MapKind::Mean => mris.Hmin = min,
            _ => {}
        }
        mris.min_curv = min;
    }
    if max != e.max {
        let _ = writeln!(r.err, "\nWARN:{name:>5}{:<40}{}", " lookup   max:", f(max));
        let _ = writeln!(
            r.err,
            "WARN:{name:>5}{:<40}{}\tvertex = {}",
            " explicit max:",
            f(e.max),
            e.at_max
        );
        max = e.max;
        match kind {
            MapKind::Gaussian => mris.Kmax = max,
            MapKind::Mean => mris.Hmax = max,
            _ => {}
        }
        mris.max_curv = max;
    }
    let line = |what: &str, v: f32, at: i32| {
        format!(
            "{name:>10}{what:<40}{} at vertex {at:<8}\n",
            cfmt::pad(&cfmt::f(f64::from(v), 5), 12)
        )
    };
    line(" Min:", min, e.at_min) + &line(" Max:", max, e.at_max)
}

/// `e_surfaceIntegral`: which vertices an integral counts and how it takes their values.
#[derive(Clone, Copy)]
enum Integrand {
    Natural,
    Rectified,
    Positive,
    Negative,
}

/// One surface integral.
#[derive(Clone, Copy, Default)]
struct Integral {
    /// The integral, and its mean over the vertices and over the area counted.
    sum: f32,
    mean: f32,
    area_norm: f32,
    vertices: i32,
    area: f32,
}

/// The running results of a run (its globals).
pub struct Totals {
    /// `Gf_foldingIndex`, `Gf_intrinsicCurvaturePos`, `...Neg`, `...Nat`.
    pub folding: f32,
    pub intrinsic_pos: f32,
    pub intrinsic_neg: f32,
    pub intrinsic_nat: f32,
    /// `Gf_mean`, `Gf_sigma`: the last map's.
    pub mean: f64,
    pub sigma: f64,
    /// The filter's label file has been written.
    label_written: bool,
    /// The files FreeSurfer could not write, whose failure it does not report.
    pub unwritten: Vec<String>,
}

impl Totals {
    pub fn new() -> Totals {
        Totals {
            folding: 0.0,
            intrinsic_pos: 0.0,
            intrinsic_neg: 0.0,
            intrinsic_nat: 0.0,
            mean: 0.0,
            sigma: 0.0,
            label_written: false,
            unwritten: Vec::new(),
        }
    }
}

impl Default for Totals {
    fn default() -> Self {
        Self::new()
    }
}

/// `MRIS_surfaceIntegral_compute`: over the unripped vertices `which` takes, the sum in `double` of
/// the curvature (its magnitude but for the natural integral) times the vertex's area (in
/// `float`), and that sum over the vertices' number and over their area, `--postScale`d. With one
/// vertex FreeSurfer leaves both means 0 (FS-1629: `reproduce`). The first integral of a run with
/// `--filterLabel` writes the vertices it counted as a label.
fn integral(
    g: &mut Globals,
    r: &mut Run,
    mris: &Mris,
    o: &Options,
    t: &mut Totals,
    which: Integrand,
) -> Result<Integral, Fatal> {
    let mut i = Integral::default();
    let mut total = 0.0f64;
    let label = o.filter_label.as_deref().filter(|_| !t.label_written);
    let mut counted = Vec::new();
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let takes = match which {
            Integrand::Natural | Integrand::Rectified => true,
            Integrand::Positive => v.curv >= 0.0,
            Integrand::Negative => v.curv < 0.0,
        };
        if !takes {
            continue;
        }
        let c = match which {
            Integrand::Natural => v.curv,
            _ => v.curv.abs(),
        };
        total = sse::add64(total, f64::from(sse::mul(c, v.area)));
        i.area = sse::add(i.area, v.area);
        i.vertices += 1;
        if label.is_some() {
            counted.push(vno);
        }
    }
    if i.vertices == 1 {
        g.notices.add(
            &FS_1629,
            format!("{NAME}: an integral over one vertex: FreeSurfer reports its means as 0"),
        );
    }
    if i.vertices > 1 || (i.vertices == 1 && !g.notices.reproduce()) {
        i.mean = sse::div64(total, f64::from(i.vertices)) as f32;
        i.area_norm = sse::div64(total, f64::from(i.area)) as f32;
    }
    if let Some(s) = o.post_scale {
        i.mean = sse::mul(i.mean, s);
        i.area_norm = sse::mul(i.area_norm, s);
    }
    i.sum = total as f32;
    if let Some(name) = label {
        save_label(g, r, mris, &counted, name, t)?;
        cprintd(r.err, b"Label size", i.vertices);
        t.label_written = true;
    }
    Ok(i)
}

/// `LABEL_save`: the vertices `counted` at their current positions as a label file.
fn save_label(
    g: &mut Globals,
    r: &mut Run,
    mris: &Mris,
    counted: &[usize],
    name: &str,
    t: &mut Totals,
) -> Result<(), Fatal> {
    let n = counted.len() as i32;
    let mut l = label_alloc(g, r.env, r.err, n, Some(b""), Some(name.as_bytes()))?;
    for (k, &vno) in counted.iter().enumerate() {
        let v = mris.vertex(vno);
        let p = &mut l.lv[k];
        (p.vno, p.x, p.y, p.z) = (vno as i32, v.x, v.y, v.z);
    }
    l.n_points = n;
    if label_write(g, r.env, r.out, r.err, r.dir, &l, name)? != NO_ERROR {
        t.unwritten.push(name.to_owned());
    }
    Ok(())
}

/// `printf("%05.2f")`.
fn percent(v: f32) -> String {
    let s = cfmt::f(f64::from(v), 2);
    if v.is_finite() {
        let (sign, digits) = s.split_at(usize::from(s.starts_with('-')));
        format!("{sign}{digits:0>w$}", w = 5 - sign.len())
    } else {
        cfmt::pad(&s, 5)
    }
}

/// `MRIS_surfaceIntegrals_report`: the four integrals and the report's lines; `-G`'s indices kept
/// from the Gaussian curvature's and the folding index's integrals. With a filter the surface's
/// metric properties are computed again first.
#[allow(clippy::too_many_arguments)]
fn integrals_report(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    o: &Options,
    filters: &Filters,
    t: &mut Totals,
    kind: MapKind,
) -> Result<String, Fatal> {
    let (mut total_area, mut total_vertices) = (mris.total_area, mris.nvertices);
    let mut i = [Integral::default(); 4];
    for (k, which) in [
        Integrand::Natural,
        Integrand::Rectified,
        Integrand::Positive,
        Integrand::Negative,
    ]
    .into_iter()
    .enumerate()
    {
        i[k] = integral(g, r, mris, o, t, which)?;
    }
    // `f / 4 / M_PI`: the first division in `float`, the second in `double`
    let index = |x: f32| sse::div64(f64::from(sse::div(x, 4.0)), std::f64::consts::PI) as f32;
    if kind == MapKind::Gaussian {
        t.intrinsic_pos = index(i[2].sum);
        t.intrinsic_neg = index(i[3].sum);
        t.intrinsic_nat = index(i[0].sum);
    }
    if kind == MapKind::FI {
        t.folding = index(i[0].sum);
    }
    if o.filter() {
        compute_metric_properties(g, sg, &mut r.io(), mris)?;
    }
    let region = o.filter() || o.label.is_some();
    let name = kind.name();
    let mut text = String::new();
    let mut line = |what: &str, value: String| {
        text.push_str(&format!("{name:>10}{what:<40}{value}\n"));
    };
    let f5 = |v: f64| cfmt::pad(&cfmt::f(v, 5), 12);
    let count = |n: i32| cfmt::pad(&format!("{n:05}"), 12);
    let two = |v: f32| cfmt::pad(&cfmt::f(f64::from(v), 2), 12);
    let hundred = |v: f32| sse::mul(100.0, v);
    line(
        " Curvature Calculation Type:",
        cfmt::pad(o.calculation(), 12),
    );
    line(
        if region {
            " Mean Vertex Separation (ROI Surface):"
        } else {
            " Mean Vertex Separation (Whole Surface):"
        },
        format!(
            "{} +- {} mm",
            f5(mris.avg_vertex_dist),
            cfmt::f(mris.std_vertex_dist, 5)
        ),
    );
    line(
        " Total Surface Area:",
        format!("{} mm^2", f5(f64::from(mris.total_area))),
    );
    line(" Total Number of Vertices:", count(mris.nvertices));
    line(
        " Average Vertex Area (Whole Surface):",
        format!("{} mm^2", f5(mris.avg_vertex_area)),
    );
    if region {
        let (area, n) = (i[0].area, i[0].vertices);
        line(
            " ROI Surface Area:",
            format!("{} mm^2", f5(f64::from(area))),
        );
        line(" ROI Number of Vertices:", count(n));
        line(
            " ROI Surface Area Percentage:",
            two(sse::div(hundred(area), mris.total_area)) + "%",
        );
        line(
            " ROI Surface Vertex Percentage:",
            two(sse::div(hundred(n as f32), mris.nvertices as f32)) + "%",
        );
        line(
            " Average Vertex Area (ROI Surface):",
            format!("{} mm^2", f5(f64::from(sse::div(area, n as f32)))),
        );
        if o.regional {
            (total_vertices, total_area) = (filters.count, filters.area);
        }
    }
    for (k, what) in [
        " Natural Surface Integral:",
        " Rectified Surface Integral:",
        " Positive Surface Integral:",
        " Negative Surface Integral:",
    ]
    .into_iter()
    .enumerate()
    {
        line(what, f5(f64::from(i[k].sum)));
    }
    for (k, what) in [
        " Mean Natural Surface Integral:",
        " Mean Rectified Surface Integral:",
        " Mean Positive Surface Integral:",
        " Mean Negative Surface Integral:",
    ]
    .into_iter()
    .enumerate()
    {
        let n = i[k].vertices;
        let p = sse::div(hundred(n as f32), total_vertices as f32);
        line(
            what,
            format!(
                "{} across {n} ({}%) vertices",
                f5(f64::from(i[k].mean)),
                percent(p)
            ),
        );
    }
    for (k, what) in [
        " AreaNorm Natural Surface Integral:",
        " AreaNorm Rectified Surface Integral:",
        " AreaNorm Positive Surface Integral:",
        " AreaNorm Negative Surface Integral:",
    ]
    .into_iter()
    .enumerate()
    {
        let a = i[k].area;
        line(
            what,
            format!(
                "{} across {} ({}%) mm^2",
                f5(f64::from(i[k].area_norm)),
                cfmt::f(f64::from(a), 6),
                percent(sse::div(hundred(a), total_area))
            ),
        );
    }
    Ok(text)
}

/// `MRIS_curvatureStats_analyze`: the map's values, its report on the log (`-o`) or standard
/// output, and its histogram. `source` is the name the first line gives (the curvature file's or
/// the surface's).
#[allow(clippy::too_many_arguments)]
pub fn analyze(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    mris: &mut Mris,
    o: &Options,
    filters: &mut Filters,
    files: &mut Files,
    t: &mut Totals,
    kind: MapKind,
    source: &str,
) -> Result<(), Fatal> {
    if kind != MapKind::Raw && o.filter() && !g.notices.reproduce() {
        filters.reset(mris);
    }
    prepare(g, mris, o, kind);
    if kind != MapKind::Raw {
        filters.for_map(g, r, mris, o, kind.name())?;
    }
    let min_max = if o.min_max {
        min_max_report(g, r, mris, kind)
    } else {
        String::new()
    };
    let report = integrals_report(g, sg, r, mris, o, filters, t, kind)?;
    let units = match kind {
        MapKind::Raw => "",
        MapKind::K1 | MapKind::K2 | MapKind::Mean => "mm^-1",
        _ => "mm^-2",
    };
    t.mean = compute_average_curvature(g, mris, Some(&mut t.sigma));
    let head = format!("\n{} <mean> +- <std> (using '{source}'):", kind.name());
    let blanks = " ".repeat(50usize.saturating_sub(head.len()));
    let head = format!(
        "{head}{blanks} {} +- {} {units}\n",
        cfmt::pad(&cfmt::f(t.mean, 5), 12),
        cfmt::f(t.sigma, 4)
    );
    files.say(r, &head);
    files.say(r, &min_max);
    files.say(r, &report);
    if o.histogram.is_some() {
        histogram(g, r, mris, o, files, kind)?;
    }
    Ok(())
}

/// `(long)x` as x86-64's `cvttsd2si` gives it.
fn to_long(x: f64) -> i64 {
    if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&x) {
        x as i64
    } else {
        i64::MIN
    }
}

/// `histogram_wrapper`: the histogram's range (the curvatures' extremes, or `-i` and `-j` within
/// them) in equal bins, counted by [`count`], one line a bin on standard output and in the map's
/// histogram file. FS-1624: FreeSurfer computes the bins' size over `-b`'s; the default uses
/// `-b`'s.
fn histogram(
    g: &mut Globals,
    r: &mut Run,
    mris: &Mris,
    o: &Options,
    files: &mut Files,
    kind: MapKind,
) -> Result<(), Fatal> {
    let bins = o.histogram.unwrap_or(1);
    let (mut min, mut max) = (mris.min_curv, mris.max_curv);
    if let Some(v) = o.hist_start {
        min = v;
    }
    if min < mris.min_curv {
        min = mris.min_curv;
    }
    if let Some(v) = o.hist_end {
        max = v;
    }
    if max > mris.max_curv {
        max = mris.max_curv;
    }
    let (lo, hi) = (f64::from(min), f64::from(max));
    let mut size = sse::div64(sse::sub64(hi, lo), f64::from(bins));
    if max <= min {
        let m = format!(
            "{}: f_maxCurv ({}) < f_minCurv ({})",
            g.progname,
            cfmt::f(hi, 6),
            cfmt::f(lo, 6)
        );
        log::error_exit(g, r.err, ERROR_SIZE, &m)?;
    }
    let end = |size: f64| sse::add64(lo, sse::mul64(f64::from(bins), size));
    // FreeSurfer's check of its own size: only the rounding of `lo + n (hi - lo) / n` can fail it
    let mut refused = to_long(sse::mul64(end(size), 1e10)) > to_long(sse::mul64(hi, 1e10));
    if refused {
        g.notices.add(
            &FS_1634,
            format!("{NAME}: the last of the {bins} bins ends a rounding error above the largest value ({}): FreeSurfer refuses the histogram", cfmt::f(hi, 6)),
        );
    }
    if !g.notices.reproduce() {
        refused = false;
    }
    if let Some(b) = o.bin_size
        && b.to_bits() != size.to_bits()
    {
        g.notices.add(
            &FS_1624,
            format!(
                "{NAME}: -b {} is used; FreeSurfer computes the bins' size over it",
                cfmt::f(b, 6)
            ),
        );
        if !g.notices.reproduce() {
            size = b;
            // (NaN and sizes that are not above 0 make no bins)
            let past = sse::sub64(end(b), hi);
            refused = b.is_nan() || b <= 0.0 || past > 1e-10f64.max(1e-9 * (hi - lo));
        }
    }
    if refused {
        let m = format!("{}: Invalid <binSize> and <bins> combination", g.progname);
        log::error_exit(g, r.err, ERROR_SIZE, &m)?;
    }
    let counts = count(g, r, mris, o, files, kind, min, size, bins);
    let _ = writeln!(
        r.out,
        "{:>10}{:>20}{:>20}",
        "\tbin start", "\tbin end", "\tcount"
    );
    for (i, &n) in counts.iter().enumerate() {
        let from = sse::add64(sse::mul64(i as f64, size), lo);
        let to = sse::add64(sse::mul64((i + 1) as f64, size), lo);
        let four = |v: f64| cfmt::pad(&cfmt::f(v, 4), 20);
        let _ = writeln!(r.out, "{}{}{} ", four(from), four(to), four(f64::from(n)));
        files.histogram_line(
            kind,
            &format!(
                "{}\t{}\t{}\n",
                cfmt::f(from, 6),
                cfmt::f(to, 6),
                cfmt::f(f64::from(n), 6)
            ),
        );
    }
    Ok(())
}

/// `comp`: a NaN sorts after everything it is compared with.
fn comp(a: f32, b: f32) -> i32 {
    if a < b {
        -1
    } else if a == b {
        0
    } else {
        1
    }
}

/// `qsort(v, n, sizeof(float), comp)` as glibc 2.35 sorts it (`specs/glibc-qsort.md` section 4: a
/// top-down merge sort, the first half's element taken while the comparison gives 0 or less).
/// Without NaNs any sort gives the same order.
fn qsort_floats(v: &mut [f32]) {
    if v.iter().any(|x| x.is_nan()) {
        merge_sort(v);
    } else {
        v.sort_unstable_by(f32::total_cmp);
    }
}

/// [`qsort_floats`]' merge sort.
fn merge_sort(v: &mut [f32]) {
    let n = v.len();
    if n <= 1 {
        return;
    }
    let n1 = n / 2;
    {
        let (a, b) = v.split_at_mut(n1);
        merge_sort(a);
        merge_sort(b);
    }
    merge(v, n1);
}

fn merge(v: &mut [f32], n1: usize) {
    let n = v.len();
    let mut tmp = Vec::with_capacity(n);
    let (mut i, mut j) = (0, n1);
    while i < n1 && j < n {
        if comp(v[i], v[j]) <= 0 {
            tmp.push(v[i]);
            i += 1;
        } else {
            tmp.push(v[j]);
            j += 1;
        }
    }
    tmp.extend_from_slice(&v[i..n1]);
    // (what is left of the second half is in its place)
    v[..tmp.len()].copy_from_slice(&tmp);
}

/// `AlmostEqual2sComplement`: whether two `float`s are at most `ulps` steps apart (their bits as
/// ordered integers, the differences wrapping; the assertion on `ulps` is not in the official
/// build).
fn almost_equal(a: f32, b: f32, ulps: i32) -> bool {
    let ordered = |x: f32| {
        let i = x.to_bits() as i32;
        if i < 0 { i32::MIN.wrapping_sub(i) } else { i }
    };
    ordered(a).wrapping_sub(ordered(b)).wrapping_abs() <= ulps
}

/// `histogram_create`: the sorted curvatures counted into `bins` bins of `size` from `min` (both
/// borders inside; `-q`: also those within its steps of a border), each count over the vertices'
/// number with `-p`; its four lines on the log or standard output. FreeSurfer counts the vertices
/// left out too (FS-1628: `reproduce`).
#[allow(clippy::too_many_arguments)]
fn count(
    g: &mut Globals,
    r: &mut Run,
    mris: &Mris,
    o: &Options,
    files: &mut Files,
    kind: MapKind,
    min: f32,
    size: f64,
    bins: i32,
) -> Vec<f32> {
    let name = kind.name();
    let ripped = (0..nverts(mris)).any(|v| mris.vertex(v).ripflag != 0);
    if ripped {
        g.notices.add(
            &FS_1628,
            format!("{NAME}: the histograms count only the vertices of the region; FreeSurfer's count the vertices left out too"),
        );
    }
    let all = g.notices.reproduce();
    let mut curv: Vec<f32> = (0..nverts(mris))
        .map(|v| mris.vertex(v))
        .filter(|v| all || v.ripflag == 0)
        .map(|v| v.curv)
        .collect();
    let n = curv.len();
    files.say(
        r,
        &format!(
            "\n{name:>10} bin size = {}\n{name:>10} surface vertices = {n}\n",
            cfmt::f(size, 6)
        ),
    );
    qsort_floats(&mut curv);
    let lo = f64::from(min);
    let mut counts = vec![0.0f32; usize::try_from(bins).unwrap_or(0)];
    let (mut start, mut total) = (0usize, 0usize);
    let (mut on_left, mut on_right) = (false, false);
    for (i, bin) in counts.iter_mut().enumerate() {
        let left = sse::add64(sse::mul64(i as f64, size), lo);
        let right = sse::add64(sse::mul64((i + 1) as f64, size), lo);
        let mut inside = 0usize;
        for (j, &c) in curv.iter().enumerate().skip(start) {
            let v = f64::from(c);
            if let Some(ulps) = o.max_ulps {
                on_right = almost_equal(c, right as f32, ulps);
                on_left = almost_equal(c, left as f32, ulps);
            }
            if (v >= left && v <= right) || on_left || on_right {
                inside += 1;
                total += 1;
            }
            if v > right && !on_right {
                start = j;
                break;
            }
        }
        *bin = inside as f32;
        if o.percent {
            *bin = sse::div(*bin, n as f32);
        }
        if total == n {
            break;
        }
    }
    files.say(
        r,
        &format!(
            "{name:>10} sorted vertices = {total}\n{name:>10} ratio = {}\n",
            cfmt::f(f64::from(sse::div(total as f32, n as f32)), 6)
        ),
    );
    counts
}

/// FS-1631: the files not written, whose failure FreeSurfer does not report.
pub fn not_written(g: &mut Globals, t: &Totals) -> Result<(), Fatal> {
    let Some(first) = t.unwritten.first() else {
        return Ok(());
    };
    g.notices.add(
        &FS_1631,
        format!(
            "{NAME}: {} of the output files not written ({first} the first): FreeSurfer ends with status 0",
            t.unwritten.len()
        ),
    );
    if g.notices.reproduce() {
        Ok(())
    } else {
        Err(Fatal::Exit(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_are_padded_with_zeros() {
        assert_eq!(percent(5.234), "05.23");
        assert_eq!(percent(100.0), "100.00");
        assert_eq!(percent(-1.5), "-1.50");
        assert_eq!(percent(f32::NAN), "  nan");
    }

    #[test]
    fn steps_between_floats() {
        assert!(almost_equal(1.0, f32::from_bits(1.0f32.to_bits() + 3), 3));
        assert!(!almost_equal(1.0, f32::from_bits(1.0f32.to_bits() + 4), 3));
        assert!(almost_equal(0.0, -0.0, 0));
        assert!(!almost_equal(1.0, 1.0, -1));
    }

    #[test]
    fn the_sort_puts_nans_as_glibc() {
        // the comparison with a NaN gives 1: the second half's element is taken first
        let mut v = [f32::NAN, 1.0, 3.0, 2.0];
        qsort_floats(&mut v);
        assert_eq!(v[..2], [1.0, 2.0]);
        assert!(v[2].is_nan() || v[3].is_nan());
        let mut w = [3.0f32, -1.0, 2.0, 0.0, -0.0];
        qsort_floats(&mut w);
        assert_eq!(w, [-1.0, -0.0, 0.0, 2.0, 3.0]);
    }
}
