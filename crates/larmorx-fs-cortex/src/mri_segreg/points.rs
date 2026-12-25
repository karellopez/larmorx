// SPDX-License-Identifier: Apache-2.0
//! The vertices (spec §3): each with its point in white matter and its point in cortex, and whether it counts.

use larmorx_core::defects::{FS_1928, FS_1935, FS_1936, FS_1937, FS_2350, FS_2351};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::fours;
use larmorx_fs_surf::{Shape, Surface, read};

use crate::files;

use super::annotation::Annotation;
use super::cost::{Vertex, Vertices};
use super::options::{Options, Reach, lossy};

/// The regions `--mask` leaves out: where an echo-planar image is distorted, and what is no cortex.
const LEFT_OUT: [&[u8]; 10] = [
    b"middletemporal",
    b"inferiortemporal",
    b"temporalpole",
    b"fusiform",
    b"entorhinal",
    b"medialorbitofrontal",
    b"caudalanteriorcingulate",
    b"rostralanteriorcingulate",
    b"unknown",
    b"corpuscallosum",
];

/// The hemispheres' names.
pub(crate) const NAMES: [&str; 2] = ["lh", "rh"];

/// A hemisphere's vertices.
pub(crate) struct Side {
    pub vertices: Vec<Vertex>,
    pub counts: Vec<bool>,
}

impl Side {
    fn none() -> Side {
        Side {
            vertices: Vec::new(),
            counts: Vec::new(),
        }
    }
}

/// Every `every`-th vertex of both hemispheres that counts, left before right, and where each stands (hemisphere, vertex).
pub(crate) fn chosen(sides: &[Side; 2], every: usize) -> (Vertices, Vec<(u8, u32)>) {
    let mut list = Vec::new();
    let mut places = Vec::new();
    for (h, side) in sides.iter().enumerate() {
        for v in (0..side.vertices.len()).step_by(every.max(1)) {
            if side.counts[v] {
                list.push(side.vertices[v]);
                places.push((h as u8, v as u32));
            }
        }
    }
    (Vertices::new(&list), places)
}

/// `<subjects>/<subject>/<rest>`.
pub(crate) fn path(o: &Options, rest: &[&[u8]]) -> Vec<u8> {
    let or_null = |n: &Option<Vec<u8>>| n.clone().unwrap_or_else(|| b"(null)".to_vec());
    let mut b = or_null(&o.subjects);
    b.push(b'/');
    b.extend_from_slice(&or_null(&o.subject));
    for r in rest {
        b.push(b'/');
        b.extend_from_slice(r);
    }
    b
}

/// Both hemispheres' vertices.
pub(crate) fn read(p: &mut Process, o: &Options) -> Result<[Side; 2], Stop> {
    let mut sides = [Side::none(), Side::none()];
    let mut names = Names::default();
    for (k, s) in sides.iter_mut().enumerate().filter(|(k, _)| o.sides[*k]) {
        *s = side(p, o, k, &mut names)?;
    }
    if o.cortex_label {
        for (k, s) in sides.iter_mut().enumerate().filter(|(k, _)| o.sides[*k]) {
            cortex(p, o, k, s)?;
        }
    }
    Ok(sides)
}

/// One hemisphere's surface and thickness, projected.
fn side(p: &mut Process, o: &Options, k: usize, names: &mut Names) -> Result<Side, Stop> {
    let h = NAMES[k];
    let title = format!("Projecting {} Surfs\n", h.to_ascii_uppercase()).into_bytes();
    p.put_out(&title);
    let surface = o.surface.clone().unwrap_or_else(|| b"(null)".to_vec());
    let name = [h.as_bytes(), b".", &surface].concat();
    p.put_out(&[b"Loading ", &name[..], b" surf\n"].concat());
    p.flush();
    let mut file = path(o, &[b"surf", &name]);
    // (a surface of another place: FreeSurfer looks for one for the left hemisphere only)
    if k == 0 && !file_exists(&file) && file_exists(&surface) {
        let info: [&[u8]; 5] = [
            b"INFO: cannot find ",
            &file,
            b" but ",
            &surface,
            b" does exist so using that\n",
        ];
        p.put_out(&info.concat());
        file = surface;
    }
    let read = read::mris_read(p, &file, true)?.ok_or(Stop::Exit(1))?;
    let mut thickness = None;
    for (reach, what) in [(&o.white, "WM"), (&o.cortex, "GM")] {
        if reach.part {
            p.put_out(format!("Loading {h}.thickness for {what}\n").as_bytes());
            p.flush();
            if thickness.is_none() {
                let file = path(o, &[b"surf", format!("{h}.thickness").as_bytes()]);
                let read = files::values(p, &file, read.position.len())?;
                thickness = Some(read.ok_or(Stop::Exit(1))?);
            }
        }
    }
    let thickness = thickness.unwrap_or_default();
    if k == 0 {
        for (r, what) in [(&o.cortex, "GM"), (&o.white, "WM")] {
            let mut line = format!("{what} Proj: {} ", i32::from(r.part)).into_bytes();
            line.extend_from_slice(&sprintf_f64(b"%f ", r.fraction));
            line.extend_from_slice(&sprintf_f64(b"%f\n", r.distance));
            p.put_out(&line);
        }
    } else {
        p.put_out(&title);
    }
    let n = read.position.len();
    let vertices = projected(p, &read, &thickness, o);
    let mut s = Side {
        vertices,
        counts: vec![true; n],
    };
    if let Some(l) = &o.label {
        s.counts = given_label(p, l, n);
        p.put_out(format!("Setting label mask {}\n", l.n_points).as_bytes());
    }
    if o.mask {
        regions(p, o, k, &mut s, names)?;
    }
    if let Some(t) = &o.targets {
        targets(p, t[k].as_ref(), &mut s)?;
    }
    Ok(s)
}

/// The points of every vertex: along its unit normal, inwards and outwards.
fn projected(p: &mut Process, s: &Surface, thickness: &[f32], o: &Options) -> Vec<Vertex> {
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.measure_normals_alone(p);
    let far = |r: &Reach, v: usize| -> f32 {
        if r.part {
            r.fraction as f32 * thickness[v]
        } else {
            r.distance as f32
        }
    };
    (0..s.position.len())
        .map(|v| {
            let at = s.position.at(v);
            let n = shape.normal[v];
            let along = |d: f32| std::array::from_fn(|k| at[k] + d * n[k]);
            Vertex {
                white: along(-far(&o.white, v)),
                cortex: along(far(&o.cortex, v)),
                target: f32::NAN,
            }
        })
        .collect()
}

/// Which vertices a label holds; one the surface does not have ends the program.
fn marked(p: &mut Process, l: &Label, n: usize) -> Result<Vec<bool>, Stop> {
    let mut kept = vec![false; n];
    for point in l.points() {
        match usize::try_from(point.vno)
            .ok()
            .and_then(|v| kept.get_mut(v))
        {
            Some(k) => *k = true,
            None => {
                let v = point.vno;
                let t = format!("ERROR: MRISlabel2Mask(): label vertex {v} is >= nvertices {n}\n");
                p.put_out(t.as_bytes());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok(kept)
}

/// `--label`'s vertices, for either hemisphere: those this one does not have are left out (FS-2350).
fn given_label(p: &mut Process, l: &Label, n: usize) -> Vec<bool> {
    let mut kept = vec![false; n];
    for point in l.points() {
        match usize::try_from(point.vno)
            .ok()
            .and_then(|v| kept.get_mut(v))
        {
            Some(k) => *k = true,
            None => p.note(&FS_2350, format!("vertex {} of {n}", point.vno)),
        }
    }
    kept
}

/// A volume of values with fewer of them than the surface has vertices (FS-1936).
fn enough(p: &mut Process, v: &[f32], n: usize, what: &str) -> Result<(), Stop> {
    if v.len() >= n {
        return Ok(());
    }
    p.note(
        &FS_1936,
        format!("{what}: {} values for {n} vertices", v.len()),
    );
    if p.mode().reproduce() {
        return Ok(());
    }
    let t = format!(
        "ERROR: {what} has {} values, the surface {n} vertices\n",
        v.len()
    );
    p.put_err(t.as_bytes());
    Err(Stop::Exit(1))
}

/// `--targ-con`: the contrasts aimed at.
fn targets(p: &mut Process, t: Option<&Mri>, s: &mut Side) -> Result<(), Stop> {
    let Some(t) = t else {
        p.note(&FS_1937, "a contrast volume that cannot be read");
        if p.mode().reproduce() {
            return Ok(());
        }
        p.put_err(b"ERROR: --targ-con: a volume cannot be read\n");
        return Err(Stop::Exit(1));
    };
    let v = files::first_frame(t);
    enough(p, &v, s.vertices.len(), "--targ-con's volume")?;
    for (i, vertex) in s.vertices.iter_mut().enumerate() {
        vertex.target = v.get(i).copied().unwrap_or(0.0);
    }
    Ok(())
}

/// The numbers of the regions `--mask` leaves out, by the left parcellation's names (FS-1935: the right one's own by default).
#[derive(Default)]
struct Names(Option<Vec<i32>>);

/// `--mask`: the given mask, or the regions of the parcellation.
fn regions(
    p: &mut Process,
    o: &Options,
    k: usize,
    s: &mut Side,
    left: &mut Names,
) -> Result<(), Stop> {
    if let Some(m) = &o.masks[k] {
        let v = files::first_frame(m);
        enough(p, &v, s.counts.len(), "the mask")?;
        for (i, c) in s.counts.iter_mut().enumerate() {
            *c &= v.get(i).is_some_and(|&v| v >= 0.5);
        }
        return Ok(());
    }
    let file = path(
        o,
        &[b"label", format!("{}.aparc.annot", NAMES[k]).as_bytes()],
    );
    p.put_out(&[b"Reading ", &file[..], b"\n"].concat());
    let (file, _) = files::found(p, &file)?.ok_or(Stop::Exit(1))?;
    let a = Annotation::read(p, &file, s.counts.len()).ok_or(Stop::Exit(1))?;
    if a.table.is_none() && (k == 0 || p.mode().fix()) {
        p.note(&FS_2351, lossy(&file));
        if p.mode().reproduce() {
            return Err(super::CRASHED);
        }
        let t = [
            b"ERROR: ",
            &file[..],
            b" has no colour table, which --mask needs\n",
        ];
        p.put_err(&t.concat());
        return Err(Stop::Exit(1));
    }
    let own = a.named(&LEFT_OUT);
    let mut out = own.clone();
    if k == 0 {
        left.0 = Some(own);
    } else if left.0.as_ref() != Some(&own) {
        p.note(&FS_1935, "the right hemisphere's regions by its own table");
        if p.mode().reproduce() {
            out = left.0.clone().ok_or(super::CRASHED)?;
        }
    }
    for (c, r) in s.counts.iter_mut().zip(&a.of) {
        *c &= !out.contains(r);
    }
    Ok(())
}

/// The hemisphere's cortex label.
fn cortex(p: &mut Process, o: &Options, k: usize, s: &mut Side) -> Result<(), Stop> {
    let name = format!("{}.cortex.label", NAMES[k]);
    let read = in_folder(p, o, |p| {
        files::label(p, o.subject.as_deref(), name.as_bytes())
    })?;
    let Some(l) = read else {
        p.put_out(format!("Warning cannot find {name} ... continuing\n").as_bytes());
        return Ok(());
    };
    p.put_out(format!("Using {name}\n").as_bytes());
    let kept = marked(p, &l, s.counts.len())?;
    for (c, k) in s.counts.iter_mut().zip(kept) {
        *c &= k;
    }
    Ok(())
}

/// `work` with `SUBJECTS_DIR` the folder of `--sd` (FS-1928: FreeSurfer looks for the cortex labels in the environment's).
fn in_folder<T>(p: &mut Process, o: &Options, work: impl FnOnce(&mut Process) -> T) -> T {
    let before = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    if !o.subjects_given || before == o.subjects {
        return work(p);
    }
    p.note(&FS_1928, "the cortex labels of the folder given by --sd");
    if p.mode().reproduce() {
        return work(p);
    }
    p.env
        .set(b"SUBJECTS_DIR", o.subjects.as_deref().unwrap_or_default());
    let done = work(p);
    match before {
        Some(b) => p.env.set(b"SUBJECTS_DIR", &b),
        None => p.env.remove(b"SUBJECTS_DIR"),
    }
    done
}
