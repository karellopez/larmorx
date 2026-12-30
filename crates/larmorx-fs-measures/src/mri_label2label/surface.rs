// SPDX-License-Identifier: Apache-2.0
//! The surface mapping (`specs/mri_label2label.md` §3): from vertex to nearest vertex on the registered spheres, and back.
//!
//! FreeSurfer searches the nearest source vertex of every target vertex, 130,000 of them, to find the few whose nearest one is in the label. Here a
//! coarse grid says first where that can be: a target vertex with a source vertex in its own cube has its nearest one within the
//! cube's diagonal, so unless a vertex of the label is as near as that, it is done with one look.

use std::collections::HashMap;

use larmorx_core::defects::{FS_1453, FS_1456, FS_1457, FS_1460};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::labels::{Label, LabelPoint};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::{Shape, columns, fours};
use larmorx_fs_surf::{Columns, Surface};
use larmorx_fs_volumes::formats::AnyFormat;

use super::options::Options;
use super::{g, mask, needed, text, unread};
use crate::annotation::{self, Annotation};
use crate::loading::{Files, Kind};
use crate::nearest::Nearest;
use crate::on_surface::{self, Around};

/// The radius that both registered spheres are brought to, mm.
const RADIUS: f32 = 100.0;

fn scale(s: &mut Surface, by: f32) {
    s.position = Columns::from_triples(
        s.position
            .triples()
            .map(|v| v.map(|c| c * by))
            .collect::<Vec<_>>()
            .into_iter(),
    );
}

fn rescale(p: &mut Process, s: &mut Surface) {
    p.put_out(b"Rescaling ... ");
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    let r = shape.mean_radius() as f32;
    shape.scale_around_centre([RADIUS / r; 3]);
    s.position = columns(&shape.at);
    p.put_out(format!(" original radius = {}\n", g(r.into())).as_bytes());
}

fn icosahedron(p: &mut Process, order: i32) -> Result<Surface, Stop> {
    p.put_out(
        format!(
            "Reading icosahedron, order = {order}, radius = {}\n",
            g(RADIUS.into())
        )
        .as_bytes(),
    );
    let home = p
        .env
        .get("FREESURFER_HOME")
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    let file = [&home[..], format!("/lib/bem/ic{order}.tri").as_bytes()].concat();
    p.put_out(&[b"   Reading icosahedron ", &file[..], b"\n"].concat());
    let Some(mut s) = mris_read(p, &file, true)? else {
        p.put_err(b"ERROR: ReadIcoByOrder: failed reading icosahedron file\n");
        p.put_out(b"ERROR reading icosahedron\n");
        return Err(Stop::Exit(1));
    };
    scale(&mut s, RADIUS);
    Ok(s)
}

/// The registration surface of FreeSurfer's average subject where only its labels are there, as in larmorx's data cache: its vertices are the
/// seventh icosahedron's, 100 times as far out, to the last bit. `None` for every other source, and with `reproduce`, where a missing file is an
/// error.
fn average_registration(
    p: &mut Process,
    o: &Options,
    folder: &[u8],
) -> Result<Option<Surface>, Stop> {
    let there = |name: &[u8]| path_of(name).exists();
    let average = o.source.as_deref() == Some(b"fsaverage")
        && o.source_registration_file.is_none()
        && o.source_registration.is_none()
        && o.registration == b"sphere.reg";
    if !average || !p.mode().fix() || there(&source_registration_file(o, folder)) {
        return Ok(None);
    }
    let home = p.env.non_empty("FREESURFER_HOME").unwrap_or_default();
    if !there(&[home, b"/lib/bem/ic7.tri"].concat()) {
        return Ok(None);
    }
    icosahedron(p, 7).map(Some)
}

/// `<folder>/<subject>/surf/<name>`.
fn in_subject(folder: &[u8], subject: &Option<Vec<u8>>, name: &[&[u8]]) -> Vec<u8> {
    let subject = subject.as_deref().unwrap_or_default();
    [folder, b"/", subject, b"/surf/", &name.concat()].concat()
}

fn is_ico(subject: &Option<Vec<u8>>) -> bool {
    subject.as_deref() == Some(b"ico")
}

fn source_registration_file(o: &Options, folder: &[u8]) -> Vec<u8> {
    let hemi = o.source_hemisphere.clone().unwrap_or_default();
    let name = o.source_registration.as_ref().unwrap_or(&o.registration);
    let own = || in_subject(folder, &o.source, &[&hemi, b".", name]);
    o.source_registration_file.clone().unwrap_or_else(own)
}

/// The source's registration surface as it is read, before it is rescaled; `told`: with its line.
fn source_registration(
    p: &mut Process,
    o: &Options,
    folder: &[u8],
    told: bool,
    ahead: &mut Ahead,
) -> Result<Surface, Stop> {
    let file = source_registration_file(o, folder);
    if told {
        p.put_out(&[b"Reading source registration \n ", &file[..], b"\n"].concat());
    }
    ahead.surface(p, &file)
}

fn target_surface_file(o: &Options, folder: &[u8]) -> Vec<u8> {
    let hemi = o.target_hemisphere.clone().unwrap_or_default();
    in_subject(folder, &o.target, &[&hemi, b".", &o.target_surface])
}

fn target_registration_file(o: &Options, folder: &[u8]) -> Vec<u8> {
    let source = o.source_hemisphere.clone().unwrap_or_default();
    let hemi = o.target_hemisphere.clone().unwrap_or_default();
    if let Some(f) = &o.target_registration_file {
        f.clone()
    } else if source == hemi {
        let name = o.target_registration.as_ref().unwrap_or(&o.registration);
        in_subject(folder, &o.target, &[&hemi, b".", name])
    } else {
        let name = o.source_registration.as_ref().unwrap_or(&o.registration);
        in_subject(folder, &o.source, &[&hemi, b".", &source, b".", name])
    }
}

fn target_registration(
    p: &mut Process,
    o: &Options,
    folder: &[u8],
    ahead: &mut Ahead,
) -> Result<Surface, Stop> {
    let file = target_registration_file(o, folder);
    p.put_out(&[b"Reading target registration \n ", &file[..], b"\n"].concat());
    ahead.surface(p, &file)
}

/// The surfaces of a mapping read side by side before their turn comes (each reading is a quarter of the program's time), when there are
/// threads for it.
#[derive(Default)]
struct Ahead(Option<Files>);

impl Ahead {
    fn new(p: &Process, o: &Options, folder: &[u8]) -> Ahead {
        let threads = p.io_threads();
        if threads < 2 || is_ico(&o.source) || is_ico(&o.target) {
            return Ahead(None);
        }
        let files = [
            source_registration_file(o, folder),
            target_surface_file(o, folder),
            target_registration_file(o, folder),
        ];
        let files = files.map(|f| (f, Kind::Surface)).to_vec();
        Ahead(Some(Files::new(p, files, threads.min(3))))
    }

    /// A surface of the mapping, or the end of the program after its message.
    fn surface(&mut self, p: &mut Process, file: &[u8]) -> Result<Surface, Stop> {
        match &mut self.0 {
            Some(files) if files.name() == file => match files.surface(p)? {
                Some((s, _)) => Ok(s),
                None => Err(unread(p, file, false)),
            },
            _ => needed(p, file, false),
        }
    }
}

/// The points of a label without a vertex given the nearest one (§7.2), on the surface's positions `at`.
pub(super) fn give_vertices(p: &mut Process, label: &mut Label, s: &Surface, at: &Columns) {
    let n = at.len() as i32;
    let lost = |v: i32| v < 0 || v >= n;
    let count = label.points().iter().filter(|q| lost(q.vno)).count();
    if count == 0 {
        return;
    }
    p.put_err(
        format!("{count} unassigned vertices in label - building spatial LUT...\n").as_bytes(),
    );
    // a table of cubes twice as wide as the longest side; a point looks in its own cube alone
    let mut longest = -1.0f64;
    for (v, near) in (0..at.len()).map(|v| (v, s.mesh.neighbours().of(v))) {
        let a = at.at(v);
        for &u in near {
            let b = at.at(u as usize);
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let d = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if f64::from(d) > longest {
                longest = d.into();
            }
        }
    }
    let side = (2.0 * longest) as f32;
    let cube = |q: [f32; 3]| q.map(|c| (c / side + 1000.0).clamp(0.0, 1999.0) as i32);
    let mut cubes: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for (v, q) in at.triples().enumerate() {
        cubes.entry(cube(q)).or_default().push(v as u32);
    }
    p.put_err(b"assigning vertex numbers to label...\n");
    let all = Nearest::new(at);
    let mut ties = Vec::new();
    let mut left = 0;
    let points = label.points().len();
    for q in &mut label.places[..points] {
        if !lost(q.vno) {
            continue;
        }
        if q.vno == n {
            if p.mode().reproduce() {
                p.note(&FS_1453, "left as it is");
                continue;
            }
            p.note(&FS_1453, "given a vertex");
        }
        let place = [q.x, q.y, q.z];
        let mut best = (10_000f32, -1i32);
        for &v in cubes.get(&cube(place)).into_iter().flatten() {
            let b = at.at(v as usize);
            let d = [b[0] - place[0], b[1] - place[1], b[2] - place[2]];
            let d = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if d < best.0 {
                best = (d, v as i32);
            }
        }
        if best.1 < 0
            && let Some((v, _)) = all.of_all(place, &mut ties)
        {
            best.1 = v as i32;
        }
        q.vno = best.1;
        left += i32::from(best.1 < 0);
    }
    p.label_remove_duplicates(label);
    if left > 0 {
        p.put_err(format!("Couldn't assign {left} vertices.\n").as_bytes());
    }
}

/// The target's vertices and where they go: along their normals by a distance or a part of the thickness.
struct Project<'a> {
    at: &'a Columns,
    normals: Option<Vec<[f32; 3]>>,
    absolute: Option<f32>,
    /// The fraction and the thickness.
    fraction: Option<(f32, Vec<f32>)>,
}

impl Project<'_> {
    fn place(&self, v: usize) -> [f32; 3] {
        let q = self.at.at(v);
        let Some(normals) = &self.normals else {
            return q;
        };
        let d = match (&self.absolute, &self.fraction) {
            (Some(d), _) => *d,
            (None, Some((f, thick))) => f * thick[v],
            _ => return q,
        };
        let n = normals[v];
        [q[0] + d * n[0], q[1] + d * n[1], q[2] + d * n[2]]
    }
}

/// Where a target vertex can have a vertex of the label for its nearest (`Some`), or cannot.
struct Reach {
    per: f32,
    low: [f32; 3],
    count: [usize; 3],
    /// 1: a source vertex is in the cube; 2: a vertex of the label is within two cubes.
    marks: Vec<u8>,
}

/// The side of the cubes, mm: their diagonal is far below a table's side of 16.
const CUBE: f32 = 4.0;

impl Reach {
    fn new(at: &Columns, label: impl Iterator<Item = usize>, side: f32) -> Option<Reach> {
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for q in at.triples() {
            for k in 0..3 {
                low[k] = low[k].min(q[k]);
                high[k] = high[k].max(q[k]);
            }
        }
        let long = [0, 1, 2].map(|k| (high[k] - low[k]) / CUBE);
        // (other sizes than a registered sphere's, or a table of small cubes: every vertex is looked at)
        if side < 2.0 * CUBE || !long.iter().all(|l| *l >= 0.0 && *l < 200.0) {
            return None;
        }
        let mut r = Reach {
            per: 1.0 / CUBE,
            low,
            count: long.map(|l| l as usize + 1),
            marks: Vec::new(),
        };
        r.marks = vec![0; r.count.iter().product()];
        for q in at.triples() {
            if let Some(c) = r.cube(q) {
                let k = r.index(c);
                r.marks[k] |= 1;
            }
        }
        for v in label {
            let Some(c) = r.cube(at.at(v)) else { continue };
            let near = |k: usize| c[k].saturating_sub(2)..=(c[k] + 2).min(r.count[k] - 1);
            for x in near(0) {
                for y in near(1) {
                    for z in near(2) {
                        let k = r.index([x, y, z]);
                        r.marks[k] |= 2;
                    }
                }
            }
        }
        Some(r)
    }

    fn cube(&self, q: [f32; 3]) -> Option<[usize; 3]> {
        let c = [0, 1, 2].map(|k| (q[k] - self.low[k]) * self.per);
        (0..3)
            .all(|k| c[k] >= 0.0 && c[k] < self.count[k] as f32)
            .then(|| c.map(|v| v as usize))
    }

    fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        (x * self.count[1] + y) * self.count[2] + z
    }

    /// Whether the nearest source vertex of `q` is near enough and none of the label's, for certain.
    fn beside(&self, q: [f32; 3]) -> bool {
        self.cube(q).is_some_and(|c| self.marks[self.index(c)] == 1)
    }
}

fn point(vno: usize, [x, y, z]: [f32; 3], stat: f32) -> LabelPoint {
    LabelPoint {
        vno: vno as i32,
        x,
        y,
        z,
        stat,
        ..LabelPoint::default()
    }
}

pub(super) fn map(
    p: &mut Process,
    o: &Options,
    folder: &[u8],
    mut source: Label,
) -> Result<Label, Stop> {
    p.put_out(b"Starting surface-based mapping\n");
    let mut ahead = Ahead::new(p, o, folder);
    let hemi = o.source_hemisphere.clone().unwrap_or_default();
    let from = if is_ico(&o.source) {
        icosahedron(p, o.source_order)?
    } else if let Some(mut s) = average_registration(p, o, folder)? {
        let n = s.position.len() as i32;
        if source.points().iter().any(|q| q.vno < 0 || q.vno >= n) {
            // (points without their vertices need the average subject's white surface)
            let white = in_subject(folder, &o.source, &[&hemi, b".white"]);
            return Err(unread(p, &white, false));
        }
        if o.paint.is_none() {
            rescale(p, &mut s);
        }
        s
    } else {
        let mut s = source_registration(p, o, folder, true, &mut ahead)?;
        let white = in_subject(folder, &o.source, &[&hemi, b".white"]);
        let n = s.position.len() as i32;
        let white = on_surface::positions_beside(p, &s, &white)?;
        let Some(white) = white else {
            return Err(Stop::Exit(1));
        };
        if source.points().iter().any(|q| q.vno < 0 || q.vno >= n) {
            give_vertices(p, &mut source, &s, &white);
        }
        if o.paint.is_none() {
            rescale(p, &mut s);
        }
        s
    };
    // the target's surface and its registration
    let (target, sphere) = if is_ico(&o.target) {
        let s = icosahedron(p, o.target_order)?;
        (s.clone(), s)
    } else {
        let file = target_surface_file(o, folder);
        p.put_out(&[b"Reading target surface \n ", &file[..], b"\n"].concat());
        let surface = ahead.surface(p, &file)?;
        let mut sphere = target_registration(p, o, folder, &mut ahead)?;
        if surface.position.len() != sphere.position.len() {
            p.put_out(b"ERROR: vertex mismatch between target surface and registration\n");
            return Err(Stop::Exit(1));
        }
        if o.paint.is_none() {
            rescale(p, &mut sphere);
        }
        (surface, sphere)
    };
    if o.hash {
        for what in ["target", "source"] {
            let t = format!(
                "Building {what} registration hash (res={}).\n",
                g(o.resolution.into())
            );
            p.put_out(t.as_bytes());
        }
    }
    let mut to = Project {
        at: &target.position,
        normals: None,
        absolute: o.absolute,
        fraction: None,
    };
    if o.fraction.is_some() || o.absolute.is_some() {
        to.normals = Some(on_surface::normals(p, &target, p.io_threads())?);
    }
    if let Some(f) = o.fraction {
        let file = in_subject(folder, &o.source, &[&hemi, b".thickness"]);
        p.put_out(&[b"Reading thickness ", &file[..], b"\n"].concat());
        let n = target.position.len();
        let thick = on_surface::curvature(p, &file, n)?.unwrap_or_else(|| vec![0.0; n]);
        p.put_out(b"Done\n");
        to.fraction = Some((f, thick));
    }
    if let Some(m) = &o.mask {
        source = mask::masked(p, o, folder, m, &source, &from)?;
    }
    if o.invert_source {
        p.put_out(b"Inverting source label\n");
        source = inverted(p, &source, &from)?;
    }

    let near = Nearest::new(&sphere.position);
    let back = Nearest::new(&from.position);
    let mut ties = Vec::new();
    let found = |near: &Nearest, q: [f32; 3], ties: &mut Vec<u32>| {
        if o.hash {
            near.in_table(q, o.resolution, ties)
        } else {
            near.of_all(q, ties)
        }
    };
    let painted = match &o.paint {
        Some((most, name)) => Some(paint(p, o, folder, &source, &from, *most, name)?),
        None => None,
    };
    // forward
    let mut out = p.label_alloc(source.n_points, o.target.as_deref(), None)?;
    let mut points = Vec::with_capacity(2 * source.points().len());
    let given: Vec<(i32, f32)> = match &painted {
        Some((list, _)) => list.clone(),
        None => source.points().iter().map(|q| (q.vno, q.stat)).collect(),
    };
    let count = from.position.len();
    let mut all_zero = true;
    for (n, &(vno, stat)) in given.iter().enumerate() {
        all_zero &= vno == 0;
        let v = match usize::try_from(vno) {
            Ok(v) if v < count => v,
            _ if painted.is_some() => return Err(beyond_painted(p)),
            _ => {
                p.put_out(b"ERROR: there is a vertex in the label that cannot be \nmatched to the surface. This usually occurs when\nthe label and surface are from different subjects or \nhemispheres or the surface has been changed since\nthe label was created.\n");
                p.put_out(format!("Label point {n}: vno = {vno}, max = {count}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
        };
        let q = from.position.at(v);
        let Some((t, _)) = found(&near, q, &mut ties) else {
            p.put_out(
                format!(
                    "ERROR: trgvtxno = -1 < 0\nsrcvtxno = {v}, dmin = {}\nsrcxyz = {}, {}, {}\n",
                    g(1000.0),
                    g(q[0].into()),
                    g(q[1].into()),
                    g(q[2].into())
                )
                .as_bytes(),
            );
            return Err(Stop::Exit(1));
        };
        points.push(point(t, to.place(t), stat));
    }
    p.put_out(format!("INFO: found  {} nlabel points\n", points.len()).as_bytes());
    if let Some((_, (least, at))) = &painted {
        p.put_out(format!("dminmin = {} at source vertex {at}\n", text("%lf", *least)).as_bytes());
    }
    if painted.is_some() && points.len() < source.points().len() {
        if p.mode().reproduce() {
            p.note(&FS_1456, "FreeSurfer's empty places");
            points.resize(
                source.points().len(),
                LabelPoint {
                    vno: -1,
                    ..LabelPoint::default()
                },
            );
        } else {
            p.note(&FS_1456, "the painted points alone");
        }
    }
    if o.reverse {
        reverse(p, o, &source, (&from, &back), (&sphere, &to), &mut points)?;
    }
    if all_zero {
        p.put_out(b"---------------------------------------------\nWARNING: all source vertex numbers were zero.\nMake sure that the source label is surface-based.\n---------------------------------------------\n");
    }
    p.put_out(b"Checking for and removing duplicates\n");
    out.n_points = points.len() as i32;
    out.places = points;
    p.label_remove_duplicates(&mut out);
    if o.invert_target {
        p.put_out(b"Inverting target label\n");
        empty_places(p, &out)?;
        out = inverted(p, &out, &sphere)?;
    }
    morphology(p, o, &mut out, &target)?;
    if let Some(file) = &o.out_mask {
        p.put_out(&[b"Creating output ", &file[..], b"\n"].concat());
        if o.out_statistic {
            p.put_out(b"Saving output statistic\n");
        }
        let Some(mut m) = on_surface::mask(p, &out, sphere.position.len(), o.out_statistic)? else {
            return Err(crash_or(p, FS_1460_TEXT));
        };
        p.write_named(&mut m, file)?;
        if !o.out_statistic {
            empty_places(p, &out)?;
        }
    }
    Ok(out)
}

/// FreeSurfer writes a mark before its mask's memory for a point without a vertex, and aborts when the mask is freed (FS-1456's empty
/// places, with `reproduce`).
fn empty_places(p: &mut Process, label: &Label) -> Result<(), Stop> {
    if label.points().iter().all(|q| q.vno >= 0) || !p.mode().reproduce() {
        return Ok(());
    }
    p.put_err(b"double free or corruption (out)\n");
    Err(Stop::Exit(134))
}

const FS_1460_TEXT: &str = "a label with a vertex beyond the surface";

/// FS-1460: FreeSurfer crashes at something missing; an error by default.
pub(super) fn crash_or(p: &mut Process, what: &str) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_1460, "FreeSurfer's crash");
        return Stop::Exit(139);
    }
    p.note(&FS_1460, "an error");
    p.put_err(&[b"ERROR: ", what.as_bytes(), b"\n"].concat());
    Stop::Exit(1)
}

/// The target vertices whose nearest source vertex is in the label (§3.7).
fn reverse(
    p: &mut Process,
    o: &Options,
    source: &Label,
    (from, back): (&Surface, &Nearest),
    (sphere, to): (&Surface, &Project),
    points: &mut Vec<LabelPoint>,
) -> Result<(), Stop> {
    let n = sphere.position.len();
    p.put_out(format!("Performing mapping from target back to the source label {n}\n").as_bytes());
    let mut there = vec![false; n];
    for q in points.iter() {
        if let Some(t) = usize::try_from(q.vno).ok().filter(|&v| v < n) {
            there[t] = true;
        }
    }
    let mut first = vec![-1i32; from.position.len()];
    for (k, q) in source.points().iter().enumerate() {
        if let Some(f) = usize::try_from(q.vno).ok().and_then(|v| first.get_mut(v))
            && *f < 0
        {
            *f = k as i32;
        }
    }
    let members = (0..first.len()).filter(|&v| first[v] >= 0);
    let reach = if o.hash {
        Reach::new(&from.position, members, o.resolution)
    } else {
        None
    };
    let mut ties = Vec::new();
    let mut hits = 0;
    for (t, q) in sphere.position.triples().enumerate() {
        if there[t] || reach.as_ref().is_some_and(|r| r.beside(q)) {
            continue;
        }
        let found = if o.hash {
            back.in_table(q, o.resolution, &mut ties)
        } else {
            back.of_all(q, &mut ties)
        };
        let Some((v, _)) = found else {
            let far = back.of_all(q, &mut ties).map_or(10_000.0, |v| v.1);
            p.put_out(
                format!(
                    "ERROR: srcvtxno = -1 < 0\ntrgvtxno = {t}, dmin = {}\ntrgregxyz = {}, {}, {}\n  This means that a vertex in the target surface could\n  not be mapped to a vertex in the source surface\n  because the xyz of the target is outside of the \n  range of the hash table.\ndmin = {}\n",
                    g(1000.0),
                    g(q[0].into()),
                    g(q[1].into()),
                    g(q[2].into()),
                    g(far.into())
                )
                .as_bytes(),
            );
            return Err(Stop::Exit(1));
        };
        if first[v] >= 0 {
            let stat = source.points()[first[v] as usize].stat;
            points.push(point(t, to.place(t), stat));
            hits += 1;
        }
    }
    p.put_out(format!("Number of reverse mapping hits = {hits}\n").as_bytes());
    Ok(())
}

/// The vertices a label does not hold (`MRISlabelInvert`).
fn inverted(p: &mut Process, label: &Label, s: &Surface) -> Result<Label, Stop> {
    match on_surface::inverted(p, label, &s.position)? {
        Some(l) => Ok(l),
        None => Err(crash_or(p, FS_1460_TEXT)),
    }
}

/// §3.11: `--ring`, `--dilate`, `--erode`, `--close`, `--open`.
fn morphology(p: &mut Process, o: &Options, out: &mut Label, s: &Surface) -> Result<(), Stop> {
    let around = Around::of(s);
    if o.ring != 0 {
        let before = out.clone();
        around.dilate(p, out, o.ring)?;
        p.label_remove_overlap(out, &before);
    }
    if o.dilate != 0 {
        around.dilate(p, out, o.dilate)?;
    }
    if o.erode != 0 {
        around.erode(p, out, o.erode)?;
    }
    if o.close != 0 {
        around.dilate(p, out, o.close)?;
        around.erode(p, out, o.close)?;
    }
    if o.open != 0 {
        around.erode(p, out, o.open)?;
        around.dilate(p, out, o.open)?;
    }
    Ok(())
}

/// FS-1457: a painted vertex that the registration surface does not have.
fn beyond_painted(p: &mut Process) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_1457, "FreeSurfer's crash");
        return Stop::Exit(139);
    }
    p.note(&FS_1457, "an error");
    p.put_err(b"ERROR: a painted vertex is not on the source registration surface\n");
    Stop::Exit(1)
}

/// The painted vertices with their statistics; the least distance and its vertex.
type Painted = (Vec<(i32, f32)>, (f64, i32));

/// §3.5: each source point's nearest vertex on the painted surface, and its statistic.
fn paint(
    p: &mut Process,
    o: &Options,
    folder: &[u8],
    source: &Label,
    from: &Surface,
    most: f64,
    name: &[u8],
) -> Result<Painted, Stop> {
    let hemi = o.source_hemisphere.clone().unwrap_or_default();
    let file = in_subject(folder, &o.source, &[&hemi, b".", name]);
    p.put_out(&[b"Painting onto ", &file[..], b"\n"].concat());
    let s = needed(p, &file, true)?;
    let near = Nearest::new(&s.position);
    let mut ties = Vec::new();
    let mut out: Vec<(i32, f32)> = Vec::new();
    // (FreeSurfer's start: 10^11 in single precision, vertex 0)
    let mut least = (f64::from(1e11f32), 0i32);
    for (n, q) in source.points().iter().enumerate() {
        let at = [q.x, q.y, q.z];
        let (v, d) = near
            .in_table(at, o.resolution, &mut ties)
            .map_or((-1, 1000.0), |(v, d)| (v as i32, d));
        if o.debug {
            let c = |v: f32| text("%5.2f", v.into());
            p.put_out(
                format!(
                    "{n:3} {v:6} ({},{},{}) {}\n",
                    c(q.x),
                    c(q.y),
                    c(q.z),
                    g(d.into())
                )
                .as_bytes(),
            );
        }
        if f64::from(d) > most {
            continue;
        }
        if f64::from(d) < least.0 {
            least = (d.into(), v);
        }
        let stat = if p.mode().reproduce() {
            source.points()[out.len()].stat
        } else {
            q.stat
        };
        out.push((v, stat));
    }
    if let Some(file) = &o.nearest {
        let n = from.position.len() as i32;
        let mut m = p.mri_alloc_sequence(n, 1, 1, types::INT, 1)?;
        if (0..n).contains(&least.1) {
            p.mri_set_vox_val(&mut m, least.1, 0, 0, 0, 1.0, 0)?;
        }
        if p.write_named(&mut m, file)? != 0 {
            return Err(Stop::Exit(1));
        }
    }
    Ok((out, least))
}

/// §5: an annotation taken from one surface to another.
pub(super) fn direct(
    p: &mut Process,
    o: &Options,
    folder: &[u8],
    from: &[u8],
    to: &[u8],
) -> Result<i32, Stop> {
    p.put_out(b"Starting direct surface-based mapping\n");
    let mut ahead = Ahead::default();
    let source = source_registration(p, o, folder, false, &mut ahead)?;
    let Some(a) = annotation::read(p, &source, from)? else {
        let t = [super::PROGRAM, b": could not read annotation from ", from].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(1);
    };
    let target = target_registration(p, o, folder, &mut ahead)?;
    let t = format!(
        "Building source registration hash (res={}).\n",
        g(o.resolution.into())
    );
    p.put_out(t.as_bytes());
    let near = Nearest::new(&source.position);
    let mut ties = Vec::new();
    let mut out = Annotation {
        of: Vec::with_capacity(target.position.len()),
        table: a.table,
    };
    for (v, q) in target.position.triples().enumerate() {
        out.of
            .push(match near.in_table(q, o.resolution, &mut ties) {
                Some((u, _)) => a.of[u],
                None => {
                    p.put_out(format!("trg vertex {v} could not be mapped!\n").as_bytes());
                    0
                }
            });
    }
    p.put_out(&[b"writing mapped annotation to ", to, b"\n"].concat());
    annotation::write(p, &target, &out, to)?;
    Ok(0)
}
