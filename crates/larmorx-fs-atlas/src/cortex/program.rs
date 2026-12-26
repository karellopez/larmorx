// SPDX-License-Identifier: Apache-2.0
//! The program (`specs/mris_ca_label.md` §3 to §8): the files, the surface laid on the atlas, the steps and their
//! messages in order.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use larmorx_core::defects::{
    Defect, FS_340, FS_978, FS_1681, FS_1685, FS_1686, FS_1687, FS_1688, FS_1691, FS_1692, FS_1693,
    FS_1694, FS_1696, FS_1697, UpstreamDefects,
};
use larmorx_fs_core::files::has_folder;
use larmorx_fs_core::labels::ctabops::rgb_to_annotation;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::mri::{ColorTable, types};
use larmorx_fs_core::process::{BUILD_ROOT, codes};
use larmorx_fs_core::{Environment, Process};
use larmorx_fs_surf::columns::Columns;
use larmorx_fs_surf::mesh::Mesh;
use larmorx_fs_surf::positions::read_vertex_positions;
use larmorx_fs_surf::read::read_shape;
use larmorx_fs_surf::rings::Rings;
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::surface::Surface;
use rayon::prelude::*;

use super::bend::{Bend, bends};
use super::cli::{self, Parsed, Settings};
use super::files::{Annotation, read_values};
use super::gcs::{Gcs, must_read};
use super::nodes::{Cells, Sphere, onto_sphere};
use super::work::{Laid, NOTHING, filter, islands};
use crate::canorm::program::Buffer;
use crate::diag::Marks;
use crate::em::affine::single;
use crate::em::cli::f;
use crate::em::program::{End, file_name};
use crate::mgh::Place;

pub const NAME: &[u8] = b"mris_ca_label";
pub const CRASHED: i32 = 139;
const HELP: &str = include_str!("help.txt");

/// `ERANGE`.
const OUT_OF_RANGE: i32 = 34;

/// The structures of the aseg that are no cortex (§5.3).
const CALLOSUM: std::ops::RangeInclusive<i32> = 251..=255;
const MIDLINE: [i32; 8] = [4, 5, 43, 44, 10, 49, 11, 50];

/// A run's options outside FreeSurfer's command line (larmorx's own).
#[derive(Clone, Debug)]
pub struct Options {
    pub mode: UpstreamDefects,
    /// The thread count (`None`: `OMP_NUM_THREADS`, else the machine's).
    pub threads: Option<usize>,
    /// Where relative names start.
    pub place: Place,
}

pub fn lossy(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

/// A name between two texts.
pub fn with(before: &str, name: &[u8], after: &str) -> Vec<u8> {
    [before.as_bytes(), name, after.as_bytes()].concat()
}

/// A fatal error: `errno`'s text, then `text`, and its code's status.
pub fn fatal(p: &mut Process, code: i32, text: &[u8]) -> End {
    p.error_printf(code, text);
    p.flush();
    End::Status(larmorx_fs_core::messages::exit_status(code))
}

/// What FreeSurfer crashes on: refused with `text`, or its status with `reproduce`.
pub fn refused(p: &mut Process, defect: &'static Defect, code: i32, text: &str) -> End {
    p.note(defect, text);
    if p.mode().reproduce() {
        return End::Status(CRASHED);
    }
    p.errno = 0;
    fatal(p, code, text.as_bytes())
}

/// Runs the program on `argv` (`argv[0]` the program's name) and returns its exit status.
pub fn run(
    argv: &[Vec<u8>],
    env: Environment,
    options: &Options,
    out: Box<dyn std::io::Write + Send>,
    err: Box<dyn std::io::Write + Send>,
) -> i32 {
    let from_env = env
        .get("OMP_NUM_THREADS")
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);
    let buffer = Buffer::new(out);
    let mut p = Process::new(env, options.mode, Box::new(buffer.clone()), err);
    p.progname = NAME.to_vec();
    let (removed, left) = p.handle_version_option(argv, NAME);
    if removed > 0 && left.len() <= 1 {
        p.flush();
        return 0;
    }
    let threads = options
        .threads
        .or(from_env)
        .unwrap_or_else(|| larmorx_core::parallel::resolve_threads(0));
    let status = larmorx_core::parallel::with_threads(threads, || {
        match whole(&mut p, &left, &options.place, threads) {
            Ok(status) | Err(End::Status(status)) => status,
            Err(End::Stop(stop)) => stop.status(),
        }
    })
    .unwrap_or(1);
    if status == CRASHED {
        buffer.lose();
    }
    crate::told(&mut p);
    status
}

fn whole(p: &mut Process, argv: &[Vec<u8>], place: &Place, threads: usize) -> Result<i32, End> {
    let start = Instant::now();
    match cli::parse(p, argv, place)? {
        Parsed::Help => {
            p.put_out(HELP.as_bytes());
            Ok(1)
        }
        Parsed::Likeliest(names) => likeliest(p, &names, place, threads),
        Parsed::Run(s) => {
            let mut s = *s;
            if s.subjects.is_none() {
                let Some(dir) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
                    let text = b"mris_ca_label: SUBJECTS_DIR not defined in environment";
                    return Err(fatal(p, codes::BAD_PARM, text));
                };
                s.subjects = Some(dir);
            }
            if s.names.len() < 5 {
                p.put_out(HELP.as_bytes());
                return Ok(1);
            }
            if s.given.is_some() && s.shares.is_some() && !p.mode().reproduce() {
                let text = "-p with -r: no probability is computed for an annotation that is read";
                return Err(refused(p, &FS_1693, codes::BAD_PARM, text));
            }
            label(p, &s, place, threads, start)
        }
    }
}

/// The atlas's spheres, and each place's class node.
struct Spheres {
    prior: Sphere,
    node: Vec<u32>,
}

fn spheres(p: &mut Process, a: &Gcs) -> Result<Spheres, End> {
    let mut read = |order: i32| -> Result<Sphere, End> {
        match Sphere::read(p, order)? {
            Some(s) => Ok(s),
            None => {
                let text =
                    format!("mris_ca_label: could not read the icosahedron of order {order}");
                Err(fatal(p, codes::NO_FILE, text.as_bytes()))
            }
        }
    };
    let (class, prior) = (read(a.class_order)?, read(a.prior_order)?);
    let node = Cells::new(&class)
        .all(&prior.at)
        .into_iter()
        .map(|n| n.unwrap_or(0))
        .collect();
    Ok(Spheres { prior, node })
}

/// `mean = ..., std = ...` and the values brought to mean 0 and deviation 1.
fn normalized(p: &mut Process, v: &mut [f32], input: usize) {
    p.put_out(
        format!("GCSA::load_default_data(): normalizing #{input}, which_norm=0\n").as_bytes(),
    );
    let n = v.len() as f64;
    let mean = v.iter().fold(0f64, |s, &x| s + f64::from(x)) / n;
    let square = v.iter().fold(0f64, |s, &x| {
        let d = f64::from(x) - mean;
        s + d * d
    });
    let std = (square / n).sqrt();
    p.put_out(
        format!(
            "curvature mean = {}, std = {}\n",
            f("%2.3f", mean),
            f("%2.3f", std)
        )
        .as_bytes(),
    );
    for x in v {
        *x = ((f64::from(*x) - mean) / std) as f32;
    }
}

/// `passes` averages of a value over the vertex and its nearest neighbours (§116).
fn averaged(v: &mut Vec<f32>, rings: &Rings, passes: i32) {
    for _ in 0..passes {
        *v = (0..v.len())
            .into_par_iter()
            .with_min_len(2048)
            .map(|k| {
                let near = rings.within(k, 1);
                let sum = near.iter().fold(v[k], |s, &w| s + v[w as usize]);
                sum / (near.len() as f32 + 1.0)
            })
            .collect();
    }
}

/// What the steps after the first labelling need besides.
struct Around<'a> {
    names: &'a [Vec<u8>],
    /// The aseg's value at each vertex.
    aseg: Option<Vec<i32>>,
    surface: &'a Surface,
    place: &'a Place,
}

/// A name's region in a table (-1 without one).
fn region_named(p: &mut Process, table: Option<&ColorTable>, name: &[u8]) -> i32 {
    let Some(t) = table else { return -1 };
    let i = p.ctab_name_to_index(t, name);
    if i < 0 {
        return -1;
    }
    p.ctab_annotation_at_index(t, i).unwrap_or(-1)
}

/// The regions that are no part of the cortex (§5.3, §7.3).
const OUTSIDE: [&[u8]; 3] = [b"Medial_wall", b"unknown", b"corpuscallosum"];

/// The regions of vertex `v`'s place that have no class there, each told as FreeSurfer's classifier meets it.
fn tell_lacking(p: &mut Process, laid: &Laid<'_>, v: usize, without: &[i32]) {
    for met in laid.met(v, without) {
        let Some(k) = met else {
            p.errno = OUT_OF_RANGE;
            continue;
        };
        let text = format!("GCSANclassify: could not find GCS for node {k}!");
        p.error_printf(codes::BAD_PARM, text.as_bytes());
    }
}

/// `-v` after §4: what the classifier made of each region at the watched vertex.
fn tell_watched(p: &mut Process, laid: &Laid<'_>, labels: &[i32], v: usize) {
    let a = laid.atlas;
    let n = a.ninputs();
    let x = laid.inputs(v).to_vec();
    let all = laid.told(v);
    let wide = |v: f64| f("%8.4f", v);
    for (k, (e, found, class)) in all.iter().enumerate() {
        let (Some([far, density, own]), Some(c)) = (found, class) else {
            continue;
        };
        let mean = f64::from(a.mean[c * n]);
        let text = format!(
            "#@# vno={v} n={k} annot={} in={} mu={}; cvar={};  d={}; det={}; proj={}; pl={}; ppost={}; prior={}\n",
            a.region[*e],
            wide(f64::from(x[0])),
            wide(mean),
            wide(f64::from(a.covariance[c * n * n])),
            wide(mean - f64::from(x[0])),
            wide(f64::from(a.determinant[*c])),
            wide(*far),
            wide(*density),
            wide(*own),
            wide(f64::from(a.prior[*e])),
        );
        p.put_out(text.as_bytes());
    }
    if n == 2 {
        let (name, index) = p.annotation_to_name(labels[v]);
        let text = format!(
            "v {v}: inputs ({}, {}), label={} ({index}, {})\n",
            f("%2.2f", f64::from(x[0])),
            f("%2.2f", f64::from(x[1])),
            lossy(&name),
            labels[v],
        );
        p.put_out(text.as_bytes());
        for (k, (e, found, class)) in all.iter().enumerate() {
            let (name, _) = p.annotation_to_name(a.region[*e]);
            let share = found.map_or(0.0, |f| f[2]);
            let means = match class {
                Some(c) => (a.mean[c * n..(c + 1) * n].iter())
                    .map(|&m| format!("{} ", f("%2.2f", f64::from(m))))
                    .collect(),
                None => {
                    p.note(&FS_1697, "-v: a region without a class told as having none");
                    "none".to_owned()
                }
            };
            let text = format!(
                "label {} ({k}) [{}], p={}, means:\n{means}\n",
                lossy(&name),
                a.region[*e],
                f("%2.4f", share),
            );
            p.put_out(text.as_bytes());
        }
    }
}

/// `-v` after each step: the watched vertex's region.
fn tell_region(p: &mut Process, s: &Settings, labels: &[i32]) {
    if let Some(v) = s.watched {
        let (name, _) = p.annotation_to_name(labels[v as usize]);
        p.put_out(format!("vertex {v}: label {}\n", lossy(&name)).as_bytes());
    }
}

/// §5.3: the midline by the aseg; how many vertices changed.
fn by_aseg(
    p: &mut Process,
    laid: &Laid<'_>,
    labels: &mut [i32],
    aseg: &[i32],
) -> Result<usize, End> {
    if laid.atlas.table.is_none() {
        let text = "the atlas has no colour table: -aseg cannot find the midline's names";
        if !p.mode().reproduce() {
            return Err(refused(p, &FS_1686, codes::BAD_PARM, text));
        }
        p.note(&FS_1686, text);
        return Ok(0);
    }
    let [wall, unknown, callosum] = OUTSIDE.map(|n| region_named(p, laid.atlas.table.as_ref(), n));
    let new: Vec<i32> = (0..labels.len())
        .into_par_iter()
        .with_min_len(4096)
        .map(|v| {
            if CALLOSUM.contains(&aseg[v]) {
                if callosum >= 0 { callosum } else { wall }
            } else if MIDLINE.contains(&aseg[v]) {
                if wall >= 0 { wall } else { unknown }
            } else if labels[v] == callosum && callosum >= 0 {
                laid.alone(v, &[callosum]).region
            } else {
                labels[v]
            }
        })
        .collect();
    for v in 0..labels.len() {
        let midline = CALLOSUM.contains(&aseg[v]) || MIDLINE.contains(&aseg[v]);
        if labels[v] == callosum && callosum >= 0 && !midline {
            tell_lacking(p, laid, v, &[callosum]);
        }
    }
    let changed = labels.iter().zip(&new).filter(|(a, b)| a != b).count();
    labels.copy_from_slice(&new);
    p.put_out(format!("{changed} labels changed using aseg\n").as_bytes());
    Ok(changed)
}

/// The labels as they are, written under a snapshot's name.
fn snapshot(
    p: &mut Process,
    a: &Gcs,
    labels: &[i32],
    what: &Around<'_>,
    name: &[u8],
) -> Result<(), End> {
    p.put_out(&with("writing snapshot to ", name, "...\n"));
    let annotation = Annotation {
        of: labels.to_vec(),
        table: a.table.clone(),
    };
    annotation.write(p, what.surface, &file_name(name, what.place))?;
    Ok(())
}

/// §5: the labels among their neighbours, the midline by the aseg before and after.
fn among_neighbours(
    p: &mut Process,
    s: &Settings,
    laid: &Laid<'_>,
    labels: &mut [i32],
    what: &Around<'_>,
) -> Result<(), End> {
    if let Some(aseg) = &what.aseg {
        by_aseg(p, laid, labels, aseg)?;
    }
    p.put_out(b"relabeling using gibbs priors...\n");
    passes(p, s, laid, labels, what)?;
    if let Some(aseg) = &what.aseg {
        by_aseg(p, laid, labels, aseg)?;
    }
    Ok(())
}

/// §5.2: the passes over the vertices until one changes nothing.
fn passes(
    p: &mut Process,
    s: &Settings,
    laid: &Laid<'_>,
    labels: &mut [i32],
    what: &Around<'_>,
) -> Result<(), End> {
    let n = labels.len();
    let every = s.snapshots.as_ref().filter(|(n, _)| *n != 0);
    let named = |prefix: &[u8], end: String| [prefix, end.as_bytes()].concat();
    if let Some((_, prefix)) = every {
        snapshot(
            p,
            laid.atlas,
            labels,
            what,
            &named(prefix, "000.annot".into()),
        )?;
    }
    let mut look = vec![true; n];
    for pass in 0.. {
        let order = p.compute_permutation(n as i32)?;
        let (mut changed, mut examined) = (0, 0);
        let mut next = vec![false; n];
        // each vertex judged on the labels as they are now; one is judged again only when a label it depends on has
        // changed by the time its turn comes
        let several = |v: usize| laid.atlas.regions(laid.place[v] as usize).len() > 1;
        let guess: Vec<i32> = (0..n)
            .into_par_iter()
            .with_min_len(256)
            .map(|v| {
                if look[v] && several(v) {
                    laid.best(labels, v)
                } else {
                    labels[v]
                }
            })
            .collect();
        let mut old = vec![false; n];
        for v in order {
            let v = v as usize;
            if !look[v] {
                continue;
            }
            examined += 1;
            if !several(v) {
                continue;
            }
            let to = if old[v] {
                laid.best(labels, v)
            } else {
                guess[v]
            };
            if to != labels[v] {
                labels[v] = to;
                changed += 1;
                next[v] = true;
                old[v] = true;
                for &w in laid.rings.within(v, 2) {
                    old[w as usize] = true;
                }
            }
        }
        p.put_out(format!("{pass:03}: {changed:6} changed, {examined} examined...\n").as_bytes());
        if let Some((every, prefix)) = every
            && (pass + 1) % every.abs() == 0
        {
            let end = format!("{:03}.annot", pass + 1);
            snapshot(p, laid.atlas, labels, what, &named(prefix, end))?;
        }
        if changed == 0 {
            break;
        }
        look.fill(false);
        for v in (0..n).filter(|&v| next[v]) {
            look[v] = true;
            for &w in laid.rings.within(v, 1) {
                look[w as usize] = true;
            }
        }
    }
    Ok(())
}

/// §6: the small islands.
fn small_islands(p: &mut Process, s: &Settings, laid: &Laid<'_>, labels: &mut [i32], area: &[f32]) {
    let whole = p.mode().reproduce();
    for round in 0..6 {
        let r = islands(laid, labels, area, s.least_area, whole);
        if r.otherwise {
            p.note(
                &FS_1685,
                "the small islands' likelihoods compared as they are, not cut to whole numbers",
            );
        }
        p.put_out(
            format!(
                "{round:03}: {} total segments, {} labels ({} vertices) changed\n",
                r.pieces, r.small, r.changed
            )
            .as_bytes(),
        );
        if r.changed == 0 {
            break;
        }
    }
}

/// §7.2: the mode filter, `passes` times.
fn mode_filter(p: &mut Process, a: &Annotation, labels: &mut [i32], rings: &Rings, passes: i32) {
    if a.table.is_some() {
        p.set_atable_from_ctable(a.table.as_ref());
    }
    p.annotation_to_index(0);
    let theirs: HashMap<i32, i32> = (p.annotation_table().iter().rev())
        .map(|e| (e.annotation, e.index))
        .collect();
    let table = match &a.table {
        Some(t) => {
            let own: HashMap<i32, i32> = (t.entries.iter().enumerate().rev())
                .filter_map(|(k, e)| {
                    let [r, g, b, _] = e.as_ref()?.rgbai;
                    Some((rgb_to_annotation(r, g, b), k as i32))
                })
                .collect();
            let other = |r: &i32| theirs.get(r) != own.get(r);
            if labels.iter().any(other) {
                p.note(
                    &FS_978,
                    "the regions counted by the surface's own colour table",
                );
            }
            if p.mode().reproduce() { theirs } else { own }
        }
        None => theirs,
    };
    let index = |r: i32| table.get(&r).copied().unwrap_or(-1);
    let most = labels.iter().map(|&l| index(l)).max().unwrap_or(-1).max(0);
    let (mut done, mut changed) = (0, 0);
    let mut look = vec![true; labels.len()];
    while done < passes {
        changed = filter(labels, rings, index, most, &mut look);
        if changed == 0 {
            break;
        }
        done += 1;
    }
    p.put_out(
        format!("{done} filter iterations complete ({passes} requested, {changed} changed)\n")
            .as_bytes(),
    );
}

/// §7.3: a region of the cortex for every vertex of the cortex label, none outside it.
fn by_cortex(
    p: &mut Process,
    s: &Settings,
    laid: &Laid<'_>,
    table: Option<&ColorTable>,
    labels: &mut [i32],
) -> Result<(), End> {
    let Some(cortex) = &s.cortex else {
        return Ok(());
    };
    p.put_out(b"rationalizing unknown annotations with cortex label\n");
    if table.is_none() {
        let text = "the atlas has no colour table: -l cannot find the names of what is no cortex";
        return Err(refused(p, &FS_1686, codes::BAD_PARM, text));
    }
    let n = labels.len();
    let mut inside = vec![false; n];
    for q in cortex.points() {
        if let Some(i) = usize::try_from(q.vno).ok().and_then(|v| inside.get_mut(v)) {
            *i = true;
        }
    }
    let mut out = Vec::new();
    for name in OUTSIDE {
        let r = region_named(p, table, name);
        if r >= 0 {
            p.put_out(&with("relabeling ", name, " label...\n"));
            out.push(r);
        }
    }
    let mut marked = 0;
    let mut changed = 0;
    let mut open = Vec::new();
    for v in 0..n {
        if !inside[v] {
            labels[v] = 0;
        } else if labels[v] <= 0 || out.contains(&labels[v]) {
            marked += 1;
            tell_lacking(p, laid, v, &out);
            let to = laid.alone(v, &out).region;
            if to == NOTHING {
                open.push(v);
            } else {
                changed += 1;
                labels[v] = to;
            }
        }
    }
    p.put_out(format!("{marked} vertices marked for relabeling...\n").as_bytes());
    let mut settled = vec![true; n];
    for &v in &open {
        settled[v] = false;
    }
    while !open.is_empty() {
        let before = open.len();
        open.retain(|&v| {
            let near = laid.rings.within(v, 1).iter().map(|&w| w as usize);
            let Some(w) = near.into_iter().find(|&w| settled[w] && labels[w] > 0) else {
                return true;
            };
            labels[v] = labels[w];
            settled[v] = true;
            changed += 1;
            false
        });
        if open.len() == before {
            break;
        }
    }
    p.put_out(format!("{changed} labels changed in reclassification.\n").as_bytes());
    Ok(())
}

/// The surface with its atlas, ready to be labelled.
fn label(
    p: &mut Process,
    s: &Settings,
    place: &Place,
    threads: usize,
    start: Instant,
) -> Result<i32, End> {
    let mut marks = Marks::new("LARMORX_CORTEX_TIMES");
    let [subject, hemisphere, canonical, classifier, output] = [0, 1, 2, 3, 4].map(|k| &s.names[k]);
    p.put_out(format!("{0}\n  {0}\n", larmorx_fs_core::version::VERSION).as_bytes());
    p.flush();
    p.put_out(&with("reading atlas from ", classifier, "...\n"));
    let mut atlas = must_read(p, &file_name(classifier, place))?;
    marks.mark("the atlas read");
    atlas.regularize(p)?;
    if s.without_variance {
        atlas.without_variance();
    }
    atlas.solve(p)?;
    marks.mark("the covariances");
    let spheres = spheres(p, &atlas)?;
    marks.mark("the atlas's spheres");
    let subjects = s.subjects.as_deref().unwrap_or(b".");
    let name = [
        subjects,
        b"/",
        subject,
        b"/",
        &s.surf_dir,
        b"/",
        hemisphere,
        b".",
        &s.original,
    ]
    .concat();
    p.put_out(&with("reading surface from ", &name, "...\n"));
    let Some((mut surface, mut shape)) = read_shape(p, &file_name(&name, place), true, threads)?
    else {
        let text = [
            b"mris_ca_label: could not read surface file ".as_slice(),
            &name,
            b" for ",
            subject,
        ]
        .concat();
        return Err(fatal(p, codes::NO_FILE, &text));
    };
    marks.mark("the surface read");
    shape.reset_hops(p, s.hops)?;
    if atlas.table.is_some() {
        p.set_atable_from_ctable(atlas.table.as_ref());
    }
    let hops = u8::try_from(s.hops).unwrap_or(0);
    let bends = bends(&shape, hops, &p.env.clone(), p.mode())?;
    marks.mark("how the surface bends");
    let direction = directions(&shape, &bends);
    if let Some(v) = s.watched
        && !usize::try_from(v).is_ok_and(|v| v < shape.vertices())
    {
        let text = format!("mris_ca_label: the surface has no vertex {v}");
        return Err(refused(p, &FS_1691, codes::BAD_PARM, &text));
    }
    let aseg = match &s.aseg {
        Some(m) => Some(aseg_at(p, &surface, m)?),
        None => None,
    };
    // the vertices on the atlas's sphere
    let unread = |p: &mut Process| {
        let text = [
            b"mris_ca_label: could not read spherical coordinate system from ".as_slice(),
            canonical,
            b" for ",
            subject,
        ]
        .concat();
        fatal(p, codes::NO_FILE, &text)
    };
    let there = sphere_there(&surface, canonical, place);
    let own = surface.position.clone();
    let from = sphere_name(canonical, place);
    let status = read_vertex_positions(p, &mut surface, &from)?;
    if !there {
        p.note(&FS_1696, "a spherical surface that is not there");
        if p.mode().reproduce() {
            return Err(End::Status(CRASHED));
        }
    }
    if status != 0 {
        return Err(unread(p));
    }
    let mut on: Vec<[f32; 3]> = std::mem::replace(&mut surface.position, own)
        .triples()
        .collect();
    let inputs = inputs(p, &atlas, &surface, &shape, &bends)?;
    marks.mark("the inputs");
    onto_sphere(&mut on);
    let places = Cells::new(&spheres.prior).all(&on);
    if let Some(v) = places.iter().position(Option::is_none) {
        let text = format!("mris_ca_label: vertex {v} is far from the atlas's sphere");
        return Err(refused(p, &FS_1688, codes::BAD_PARM, &text));
    }
    let places: Vec<u32> = places.into_iter().flatten().collect();
    let laid = Laid::new(
        &atlas,
        &shape.rings,
        &inputs,
        &places,
        &spheres.node,
        direction,
    );
    marks.mark("the surface laid on the atlas");
    let what = Around {
        names: &s.names,
        aseg,
        surface: &surface,
        place,
    };
    let n = shape.vertices();
    let mut labels = vec![0i32; n];
    let mut shares = None;
    let mut out = Annotation {
        of: Vec::new(),
        table: atlas.table.clone(),
    };
    if let Some(name) = &s.given {
        let (a, status) = Annotation::read(p, &surface, &beside(name, place))?;
        if status != 0 {
            p.note(&FS_1692, "an annotation that cannot be read");
            if !p.mode().reproduce() {
                let text = with("mris_ca_label: could not read the annotation ", name, "");
                p.errno = 0;
                return Err(fatal(p, codes::BAD_FILE, &text));
            }
        }
        labels = a.of;
        // (its own colours name the regions from here on)
        out.table = a.table.or(out.table);
        if s.refine {
            passes(p, s, &laid, &mut labels, &what)?;
            small_islands(p, s, &laid, &mut labels, &shape.area);
        }
    } else {
        p.put_out(b"labeling surface...\n");
        let alone: Vec<_> = (0..n)
            .into_par_iter()
            .with_min_len(2048)
            .map(|v| laid.alone(v, &[]))
            .collect();
        for (v, _) in alone
            .iter()
            .enumerate()
            .filter(|(_, a)| a.without > 0 || a.nowhere)
        {
            tell_lacking(p, &laid, v, &[]);
        }
        p.flush();
        labels = alone.iter().map(|a| a.region).collect();
        if let Some(v) = s.watched {
            tell_watched(p, &laid, &labels, v as usize);
        }
        tell_region(p, s, &labels);
        shares = Some(alone.iter().map(|a| a.share).collect::<Vec<_>>());
        marks.mark("each vertex alone");
        among_neighbours(p, s, &laid, &mut labels, &what)?;
        tell_region(p, s, &labels);
        marks.mark("with the neighbours");
        small_islands(p, s, &laid, &mut labels, &shape.area);
        tell_region(p, s, &labels);
        marks.mark("the small islands");
    }
    if let Some((_, prefix)) = s.snapshots.as_ref().filter(|(n, _)| *n != 0) {
        let name = [prefix.as_slice(), b"_post.annot"].concat();
        snapshot(p, &atlas, &labels, &what, &name)?;
    }
    mode_filter(p, &out, &mut labels, &shape.rings, s.filter);
    tell_region(p, s, &labels);
    marks.mark("the mode filter");
    by_cortex(p, s, &laid, out.table.as_ref(), &mut labels)?;
    if s.cortex.is_some() {
        tell_region(p, s, &labels);
    }
    out.of = labels;
    p.put_out(&with("writing output to ", output, "...\n"));
    if out.write(p, &surface, &beside(output, place))? != 0 {
        let text = [
            b"mris_ca_label: could not write annot file ".as_slice(),
            output,
            b" for ",
            &what.names[0],
        ]
        .concat();
        return Err(fatal(p, codes::NO_FILE, &text));
    }
    if let Some(name) = &s.shares {
        write_shares(p, name, shares, place)?;
    }
    marks.mark("the annotation written");
    let seconds = start.elapsed().as_secs_f64().round() as u64;
    p.put_out(
        format!(
            "classification took {} minutes and {} seconds.\n",
            seconds / 60,
            seconds % 60
        )
        .as_bytes(),
    );
    Ok(0)
}

/// `-p`: the three numbers of each vertex.
fn write_shares(
    p: &mut Process,
    name: &[u8],
    shares: Option<Vec<[f32; 3]>>,
    place: &Place,
) -> Result<(), End> {
    p.put_out(&with("Writing probs to ", name, "\n"));
    let Some(shares) = shares else {
        // (only with `reproduce`: FS-1693)
        return Err(End::Status(CRASHED));
    };
    let mut m = p.mri_alloc_sequence(shares.len() as i32, 1, 1, types::FLOAT, 3)?;
    m.voxels = Some(
        (0..3)
            .flat_map(|k| shares.iter().flat_map(move |s| s[k].to_le_bytes()))
            .collect(),
    );
    let status = p.mri_write(&mut m, &file_name(name, place), 0)?;
    if status != 0 {
        p.note(&FS_1694, "-p: a volume that cannot be written");
        if !p.mode().reproduce() {
            let text = with(
                "mris_ca_label: could not write the probabilities to ",
                name,
                "",
            );
            p.errno = 0;
            return Err(fatal(p, codes::NO_FILE, &text));
        }
    }
    Ok(())
}

/// A name with a folder from the call's folder; one without stays as it is (the subject's folders).
fn beside(name: &[u8], place: &Place) -> Vec<u8> {
    if has_folder(name) {
        file_name(name, place)
    } else {
        name.to_vec()
    }
}

fn sphere_name(name: &[u8], place: &Place) -> Vec<u8> {
    beside(name, place)
}

fn sphere_there(s: &Surface, name: &[u8], place: &Place) -> bool {
    let file = if has_folder(name) {
        file_name(name, place)
    } else {
        [larmorx_fs_surf::names::folder(&s.name), b"/", name].concat()
    };
    larmorx_fs_core::io::CFile::open(&file, b"r").is_ok()
}

/// Per neighbour of a vertex: list 0 when the edge runs more along the first principal direction, else list 2.
fn directions(shape: &Shape, bends: &[Bend]) -> Vec<u8> {
    let mut out = vec![2u8; shape.rings.len()];
    for v in 0..shape.vertices() {
        let at = shape.at[v];
        let [e1, e2] = bends[v].along;
        for (k, &w) in shape.rings.places(v, 1).zip(shape.rings.within(v, 1)) {
            let q = shape.at[w as usize];
            let d = [0, 1, 2].map(|a| q[a] - at[a]);
            let along = |e: [f32; 3]| (d[0] * e[0] + d[1] * e[1] + d[2] * e[2]).abs();
            if along(e1) > along(e2) {
                out[k] = 0;
            }
        }
    }
    out
}

/// The aseg's voxel nearest to each vertex's place in the head; 0 outside the volume (FS-340).
fn aseg_at(p: &mut Process, s: &Surface, m: &Mri) -> Result<Vec<i32>, End> {
    let values = crate::em::intensity::values(m);
    let dims = [m.geom.width, m.geom.height, m.geom.depth].map(i64::from);
    let Some([to, _]) = crate::ca::interior::to_voxels(p, s, m)? else {
        return Ok(vec![0; s.mesh.vertices()]);
    };
    let at: Vec<[f32; 3]> = s.position.triples().collect();
    let outside = AtomicBool::new(false);
    let found = at
        .par_iter()
        .with_min_len(8192)
        .map(|&q| {
            let v = single::place(&to, q).map(|v| {
                let v = f64::from(v);
                (if v < 0.0 { v - 0.5 } else { v + 0.5 }) as i64
            });
            if (0..3).any(|a| v[a] < 0 || v[a] >= dims[a]) {
                outside.store(true, Ordering::Relaxed);
                return 0;
            }
            values[((v[2] * dims[1] + v[1]) * dims[0] + v[0]) as usize] as i32
        })
        .collect();
    if outside.into_inner() {
        p.note(
            &FS_340,
            "-aseg: a vertex outside the volume belongs to no structure (FreeSurfer reads memory)",
        );
    }
    Ok(found)
}

/// §3.3: the inputs the atlas asks for.
fn inputs(
    p: &mut Process,
    a: &Gcs,
    surface: &Surface,
    shape: &Shape,
    bends: &[Bend],
) -> Result<Vec<Vec<f32>>, End> {
    let n = a.ninputs();
    let head = format!("GCSA::load_default_data(): ninputs={n}  ");
    p.put_out(format!("{head}sulc_only=0 which_norm=0\n").as_bytes());
    if n > 3 {
        p.put_out(format!("{head}must be 1,2,3\n").as_bytes());
        return Err(End::Status(1));
    }
    let mut out = Vec::new();
    for (k, input) in a.inputs.iter().enumerate() {
        let mut v = if k == 0 {
            let mut v: Vec<f32> = bends.iter().map(|b| b.mean).collect();
            averaged(&mut v, &shape.rings, input.averages);
            v
        } else {
            if input.averages > 0 {
                let which = if k == 1 { "#2 or sulconly" } else { "#3" };
                let text = format!(
                    "GCSA::load_default_data(): input {which} navg={} > 0\n",
                    input.averages
                );
                p.put_out(text.as_bytes());
                p.note(&FS_1687, "averages of the second or third input");
                if !p.mode().reproduce() {
                    return Err(End::Status(1));
                }
                out.resize(n, vec![0.0; surface.mesh.vertices()]);
                break;
            }
            match read_values(p, surface, &input.name)? {
                Ok(v) => v,
                Err(code) => {
                    p.flush();
                    return Err(End::Status(larmorx_fs_core::messages::exit_status(code)));
                }
            }
        };
        if input.flags & 1 != 0 {
            normalized(p, &mut v, k + 1);
        }
        out.push(v);
    }
    Ok(out)
}

/// `-ml-annot` (§8): the likeliest region of each vertex of an icosahedron.
fn likeliest(
    p: &mut Process,
    [atlas, order, output]: &[Vec<u8>; 3],
    place: &Place,
    threads: usize,
) -> Result<i32, End> {
    let order = cli::order(p, order)?;
    p.put_out(
        &[
            b"ML Label: ".as_slice(),
            atlas,
            format!(" {order} ").as_bytes(),
            output,
            b"\n",
        ]
        .concat(),
    );
    let home = p.env.get("FREESURFER_HOME").unwrap_or(b"(null)").to_vec();
    let ico = [&home[..], format!("/lib/bem/ic{order}.tri").as_bytes()].concat();
    p.put_out(&with("   Reading icosahedron ", &ico, "\n"));
    let Some(sphere) = Sphere::read(p, order)? else {
        let text = with("ICOreadOverAlloc(", &ico, "): could not open file");
        p.error_printf(codes::NO_FILE, &text);
        p.put_err(b"ERROR: ReadIcoByOrder: failed reading icosahedron file\n");
        return Ok(1);
    };
    let name = [&home[..], b"/average/", atlas].concat();
    p.put_out(&with("Reading gcsa from ", &name, "\n"));
    let Some(mut a) = Gcs::read(p, &name)? else {
        return Ok(1);
    };
    a.regularize(p)?;
    p.put_out(b"Building most likely labels\n");
    let text = "-ml-annot: the most likely labels";
    p.note(&FS_1681, text);
    if p.mode().reproduce() {
        let failed = format!(
            "ASSERTION FAILED: {BUILD_ROOT}/utils/mrishash.cpp:2501 0 <= vno && vno < mris_for_v->nvertices\n"
        );
        p.put_err(failed.as_bytes());
        p.put_out(failed.as_bytes());
        p.put_out(format!(" break {BUILD_ROOT}/utils/diag.cpp:85\n").as_bytes());
        p.flush();
        return Err(End::Status(CRASHED));
    }
    let places = Cells::new(&spheres(p, &a)?.prior).all(&sphere.at);
    let mut labels: Vec<i32> = places
        .iter()
        .map(|q| {
            let Some(q) = q else { return 0 };
            let mut best = (f32::NEG_INFINITY, 0);
            for e in a.regions(*q as usize) {
                if a.prior[e] > best.0 {
                    best = (a.prior[e], a.region[e]);
                }
            }
            best.1
        })
        .collect();
    p.put_out(b"Filtering labels\n");
    let mesh = Mesh::new(sphere.at.len(), sphere.faces.clone());
    let rings = Rings::new(&mesh, threads);
    let surface = Surface::new(
        std::sync::Arc::new(mesh),
        Columns::from_triples(sphere.at.iter().copied()),
    );
    let mut out = Annotation {
        of: Vec::new(),
        table: a.table.clone(),
    };
    mode_filter(p, &out, &mut labels, &rings, 2);
    out.of = labels;
    if out.write(p, &surface, &file_name(output, place))? != 0 {
        return Ok(1);
    }
    Ok(0)
}
