// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remove_intersection -notches` (`mris_fix_topology/mris_remove_intersection.cpp`:
//! `get_option`'s `notches` branch and `GetNotches`, 154-191 and 273-485): the notches of a white
//! surface (breaks in a gyrus's ridge) as a point set and a volume of cluster numbers.
//!
//! `-notches <surface> <mm> <k1> <label> <nmin> <nmax> <std> <point set> [<ocn> [<pial>]]`: the
//! surface read (none: status 1), `<mm>` and `<k1>` (`%lf`), the label (`LabelRead`; none: status
//! 1), `<nmin>` and `<nmax>` (`%d`, `<nmax>` -1 when it reads none), `<std>` (`%lf`), with a tenth
//! value the pial surface read (none: status 1); [`get_notches`]; then an empty line, `fsvglrun
//! freeview --hide-3d-slices -neuro-view -rotate-around-cursor -f <surface>:annot=<ocn> ` (with a
//! pial surface also `-f <pial>:annot=<ocn> `), `-c <point set>`, an empty line; status 0. A
//! missing `<ocn>` prints as `(null)` (glibc's `%s` of `NULL`), and no volume is written.

use std::io::Write;

use larmorx_core::defects::{FS_1513, FS_1514};
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::utils::{resolve, sum2stddev};
use larmorx_freesurfer_io::colortab::{ctab_alloc, ctab_unique};
use larmorx_freesurfer_io::label::{Label, label_read};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_io::pointset::{Point, PointSet};
use larmorx_freesurfer_mri::mri::{MRI_INT, mri_alloc};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::discrete::compute_second_fundamental_form_discrete;
use larmorx_freesurfer_surf::labelsurf::mris_label2mask;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nbhd::set_neighborhood_size_and_dist;
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::props10::mris_mark_intersections;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::sclust::{map_surf_clusters, sort_surf_cluster_sum};
use larmorx_freesurfer_surf::views::TMP_VERTICES;

use super::main::{
    NAME, Run, count_marked, need_str, not_written, opt_str, scan_unset_d, scan_unset_lf, too_few,
};
use crate::mri_label2label::options::scan_d;

/// `FLT_EPSILON`, widened.
const FLT_EPSILON: f64 = f32::EPSILON as f64;

/// The settings of `GetNotches` (its arguments but the surfaces and the label).
pub struct NotchParams<'s> {
    pub projdistmm: f64,
    pub k1thresh: f64,
    pub nmin: i32,
    pub nmax: i32,
    pub stdthresh: f64,
    pub psfile: Option<&'s str>,
    pub ocnfile: Option<&'s str>,
}

/// `get_option`'s `notches` branch on `rest` (`argv[1]` on): the program's end.
pub fn notches(g: &mut Globals, r: &mut Run, rest: &[String]) -> Result<(), Fatal> {
    let opt = &rest[0];
    if rest.len() < 9 {
        too_few(
            g,
            r,
            opt,
            "a surface, the projection, the curvature threshold, a label, the cluster sizes, the deviation threshold and a point set",
        )?;
    }
    let mut sg = SurfGlobals::default();
    let inname = need_str(g, r, rest, 2, opt)?;
    let mut surf = read_or_exit(g, &mut sg, r, inname)?;
    let s = need_str(g, r, rest, 3, opt)?;
    let projdistmm = scan_unset_lf(g, r, s, opt)?;
    let s = need_str(g, r, rest, 4, opt)?;
    let k1thresh = scan_unset_lf(g, r, s, opt)?;
    let lname = need_str(g, r, rest, 5, opt)?;
    let Some(lb) = label_read(g, r.env, r.out, r.err, r.dir, None, lname)? else {
        return Err(Fatal::Exit(1));
    };
    let s = need_str(g, r, rest, 6, opt)?;
    let nmin = scan_unset_d(g, r, s, opt)?;
    let s = need_str(g, r, rest, 7, opt)?;
    let nmax = scan_d(g, s).unwrap_or(-1);
    let s = need_str(g, r, rest, 8, opt)?;
    let stdthresh = scan_unset_lf(g, r, s, opt)?;
    // argc > 11: the pial surface
    let pial = rest.get(10).map(String::as_str);
    let csurf = match pial {
        Some(p) => Some(read_or_exit(g, &mut sg, r, p)?),
        None => None,
    };
    let params = NotchParams {
        projdistmm,
        k1thresh,
        nmin,
        nmax,
        stdthresh,
        psfile: opt_str(g, rest, 9, opt),
        ocnfile: opt_str(g, rest, 10, opt),
    };
    let failed = get_notches(g, &mut sg, r, &mut surf, &lb, &params, csurf.as_ref())?;
    let ocn = params.ocnfile.unwrap_or("(null)");
    let _ = writeln!(r.out);
    let _ = write!(
        r.out,
        "fsvglrun freeview --hide-3d-slices -neuro-view -rotate-around-cursor "
    );
    let _ = write!(r.out, "-f {inname}:annot={ocn} ");
    if let Some(p) = pial {
        let _ = write!(r.out, "-f {p}:annot={ocn} ");
    }
    let _ = writeln!(r.out, "-c {}", params.psfile.unwrap_or("(null)"));
    let _ = writeln!(r.out);
    if failed && !g.notices.reproduce() {
        return Err(Fatal::Exit(1));
    }
    Err(Fatal::Exit(0))
}

/// `MRISread(name)`; none: status 1.
fn read_or_exit(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    name: &str,
) -> Result<Mris, Fatal> {
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    match readwrite::read(g, sg, &mut io, r.dir, name, true)? {
        Some(m) => Ok(m),
        None => Err(Fatal::Exit(1)),
    }
}

/// `GetNotches(surf, projdistmm, k1thresh, lb, nmin, nmax, stdthresh, psfile, ocnfile, csurf)`:
/// `GetNotches(): <mm %g> <k1 %g> <nmin> <nmax> <std %g>`; the neighbourhood set to 2 hops with its
/// distances and the discrete second fundamental form (unsigned); the positions kept, `Projecting
/// surface <mm %g> mm`, each vertex moved `mm` along its normal (`float += double * float`), the
/// intersections marked with holes filled, `Found <n> vertices with intersections`, the positions
/// restored; the label's mask (`MRISlabel2Mask`); every marked vertex outside the mask (under 0.5)
/// or whose `-k1` is below `k1thresh` unmarked, the rest `val` 1 (else 0) and counted (`Found <n>
/// vertices with intersections`); the clusters of `val` (`sclustMapSurfClusters` at 0.5, positive,
/// no minimum area; `Found <n> clusters`). For each cluster in `double`: the normals' sum made a
/// unit vector, the centroid of its vertices (from `csurf` when given), the dot products of its
/// vertices' normals with that vector: their standard deviation (`sum2stddev`, 0 for two members or
/// fewer) as the cluster's `maxval` (a `float`), `1 / (std + FLT_EPSILON)` its clusterwise p-value;
/// the clusters sorted by it (`SortSurfClusterSum`). Each cluster with at least `nmin` members, at
/// most `nmax` when `nmax > 0`, and a deviation not below `stdthresh`: `%3d %3d %4d  %6.4lf %6.4lf
/// %6.2lf %6.2lf %6.2lf` (its number from 1, its cluster number, members, deviation, p-value,
/// centroid) and a point (index from 0, count, value the deviation, the centroid) of a point set in
/// `tkreg` space, written to `psfile` (JSON) when given. With `ocnfile`, a volume of `int` voxels,
/// one per vertex, each the number of its kept cluster (0 elsewhere), with a colour table of
/// `kept + 1` random entries (`CTABalloc`, `CTABunique`), written there. Returns whether an output
/// could not be written (FS-1512, noted).
pub fn get_notches(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    r: &mut Run,
    surf: &mut Mris,
    lb: &Label,
    p: &NotchParams,
    csurf: Option<&Mris>,
) -> Result<bool, Fatal> {
    let gf = |x: f64| format_double("%g", x).unwrap_or_default();
    let _ = writeln!(
        r.out,
        "GetNotches(): {} {} {} {} {}",
        gf(p.projdistmm),
        gf(p.k1thresh),
        p.nmin,
        p.nmax,
        gf(p.stdthresh)
    );
    let nv = usize::try_from(surf.nvertices).unwrap_or(0);
    let mut io = Io {
        out: &mut *r.out,
        err: &mut *r.err,
        env: r.env,
    };
    set_neighborhood_size_and_dist(g, sg, &mut io, surf, 2)?;
    compute_second_fundamental_form_discrete(g, sg, &mut io, surf, false)?;
    save_vertex_positions(g, &mut io, surf, TMP_VERTICES)?;
    let _ = writeln!(io.out, "Projecting surface {} mm", gf(p.projdistmm));
    for n in 0..nv {
        let v = surf.vertex_mut(n);
        v.x = (f64::from(v.x) + p.projdistmm * f64::from(v.nx)) as f32;
        v.y = (f64::from(v.y) + p.projdistmm * f64::from(v.ny)) as f32;
        v.z = (f64::from(v.z) + p.projdistmm * f64::from(v.nz)) as f32;
    }
    mris_mark_intersections(g, &mut io, surf, 1)?;
    let found = count_marked(surf);
    let _ = writeln!(io.out, "Found {found} vertices with intersections");
    restore_vertex_positions(g, &mut io, surf, TMP_VERTICES)?;
    let labelmask = match mris_label2mask(g, &mut io, surf, lb, None, 0, false)? {
        Ret::New(m) => Some(m),
        _ => {
            g.notices.add(
                &FS_1513,
                format!(
                    "{NAME}: option '-notches': the label has a vertex beyond the surface's: FreeSurfer goes on without the label"
                ),
            );
            if !g.notices.reproduce() {
                let _ = writeln!(
                    io.err,
                    "{NAME}: the label does not fit the surface (a vertex beyond its {} vertices)",
                    surf.nvertices
                );
                return Err(Fatal::Exit(1));
            }
            None
        }
    };
    let mut nintersections = 0i32;
    for vtxno in 0..nv {
        surf.vertex_mut(vtxno).val = 0.0;
        if surf.vertex(vtxno).marked == 0 {
            continue;
        }
        let outside = match &labelmask {
            Some(m) => mri_get_vox_val(g, io.err, m, vtxno as i32, 0, 0, 0, 0)? < 0.5,
            None => false,
        };
        let v = surf.vertex_mut(vtxno);
        if outside || f64::from(-v.k1) < p.k1thresh {
            v.marked = 0;
            continue;
        }
        v.val = 1.0;
        nintersections += 1;
    }
    let _ = writeln!(io.out, "Found {nintersections} vertices with intersections");
    let (list, nclusters) = map_surf_clusters(g, &mut io, surf, 0.5, -1.0, 1, 0.0, None, None)?;
    let _ = writeln!(io.out, "Found {nclusters} clusters");
    let mut list = list.unwrap_or_default();
    let nc = usize::try_from(nclusters).unwrap_or(0);
    let (mut nx, mut ny, mut nz) = (vec![0f64; nc], vec![0f64; nc], vec![0f64; nc]);
    let (mut cx, mut cy, mut cz) = (vec![0f64; nc], vec![0f64; nc], vec![0f64; nc]);
    let csurf_nv = csurf.map(|c| usize::try_from(c.nvertices).unwrap_or(0));
    for vtxno in 0..nv {
        let v = surf.vertex(vtxno);
        let cno = v.undefval - 1;
        if cno == -1 {
            continue;
        }
        let cno = cno as usize;
        nx[cno] += f64::from(v.nx);
        ny[cno] += f64::from(v.ny);
        nz[cno] += f64::from(v.nz);
        let (x, y, z) = match (csurf, csurf_nv) {
            (Some(c), Some(cn)) if vtxno < cn => {
                let w = c.vertex(vtxno);
                (w.x, w.y, w.z)
            }
            (Some(_), Some(cn)) => {
                g.notices.add(
                    &FS_1514,
                    format!(
                        "{NAME}: option '-notches': the pial surface has {cn} vertices, fewer than the surface's {nv}: FreeSurfer reads past them (0 here)"
                    ),
                );
                if !g.notices.reproduce() {
                    let _ = writeln!(
                        io.err,
                        "{NAME}: the pial surface has {cn} vertices, fewer than the surface's {nv}"
                    );
                    return Err(Fatal::Exit(1));
                }
                (0.0, 0.0, 0.0)
            }
            _ => (v.x, v.y, v.z),
        };
        cx[cno] += f64::from(x);
        cy[cno] += f64::from(y);
        cz[cno] += f64::from(z);
    }
    for cno in 0..nc {
        let mag = (nx[cno] * nx[cno] + ny[cno] * ny[cno] + nz[cno] * nz[cno]).sqrt();
        nx[cno] /= mag;
        ny[cno] /= mag;
        nz[cno] /= mag;
        let m = f64::from(list[cno].nmembers);
        cx[cno] /= m;
        cy[cno] /= m;
        cz[cno] /= m;
        list[cno].cx = cx[cno] as f32;
        list[cno].cy = cy[cno] as f32;
        list[cno].cz = cz[cno] as f32;
    }
    let (mut dotsum, mut dotsum2) = (vec![0f64; nc], vec![0f64; nc]);
    for vtxno in 0..nv {
        let v = surf.vertex(vtxno);
        let cno = v.undefval - 1;
        if cno == -1 {
            continue;
        }
        let cno = cno as usize;
        let dot = nx[cno] * f64::from(v.nx) + ny[cno] * f64::from(v.ny) + nz[cno] * f64::from(v.nz);
        dotsum[cno] += dot;
        dotsum2[cno] += dot * dot;
    }
    for cno in 0..nc {
        let n = list[cno].nmembers;
        let dotstd = if n > 2 {
            sum2stddev(dotsum[cno], dotsum2[cno], n)
        } else {
            0.0
        };
        list[cno].maxval = dotstd as f32;
        list[cno].pval_clusterwise = 1.0 / (dotstd + FLT_EPSILON);
    }
    let sorted = sort_surf_cluster_sum(&list, nclusters);
    let mut kclusters = 0i32;
    let mut kcnolist: Vec<i32> = Vec::new();
    let mut ps = PointSet {
        vox2ras: b"tkreg".to_vec(),
        ..PointSet::default()
    };
    for scs in sorted.iter().take(nc) {
        if scs.nmembers < p.nmin {
            continue;
        }
        if p.nmax > 0 && scs.nmembers > p.nmax {
            continue;
        }
        if f64::from(scs.maxval) < p.stdthresh {
            continue;
        }
        let _ = writeln!(
            io.out,
            "{:3} {:3} {:4}  {} {}  {} {} {}",
            kclusters + 1,
            scs.clusterno,
            scs.nmembers,
            fmt_f(f64::from(scs.maxval), 6, 4),
            fmt_f(scs.pval_clusterwise, 6, 4),
            fmt_f(f64::from(scs.cx), 6, 2),
            fmt_f(f64::from(scs.cy), 6, 2),
            fmt_f(f64::from(scs.cz), 6, 2)
        );
        let mut pt = Point {
            index: kclusters,
            count: scs.nmembers,
            value: f64::from(scs.maxval),
            ..Point::default()
        };
        pt.x = f64::from(scs.cx);
        pt.y = f64::from(scs.cy);
        pt.z = f64::from(scs.cz);
        ps.add(pt);
        kcnolist.push(scs.clusterno);
        kclusters += 1;
    }
    let mut failed = false;
    if let Some(psfile) = p.psfile {
        // the ofstream's open (create, truncate): FreeSurfer writes nothing, silently, when it fails
        let opened = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(resolve(r.dir, psfile))
            .is_ok();
        ps.save(r.dir, psfile);
        if !opened {
            not_written(g, "-notches", psfile);
            failed = true;
        }
    }
    if let Some(ocnfile) = p.ocnfile {
        let mut m = mri_alloc(g, io.out, io.err, surf.nvertices, 1, 1, MRI_INT)?;
        for vtxno in 0..nv {
            let cno0 = surf.vertex(vtxno).undefval;
            if cno0 <= 0 {
                mri_set_vox_val(g, io.err, &mut m, vtxno as i32, 0, 0, 0, 0.0, 0)?;
                continue;
            }
            if let Some(k) = kcnolist.iter().position(|&c| c == cno0) {
                mri_set_vox_val(g, io.err, &mut m, vtxno as i32, 0, 0, 0, (k + 1) as f32, 0)?;
            }
        }
        m.ct = ctab_alloc(g, r.env, io.out, io.err, kclusters + 1)?;
        if let Some(ct) = m.ct.as_mut() {
            ctab_unique(g, r.env, io.out, io.err, ct, kclusters + 1)?;
        }
        if mri_write(g, io.out, io.err, r.env, r.dir, &mut m, ocnfile, None, -1)? != 0 {
            not_written(g, "-notches", ocnfile);
            failed = true;
        }
    }
    Ok(failed)
}
