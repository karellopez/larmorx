// SPDX-License-Identifier: Apache-2.0
//! The vertices (spec §3): each with its point in white matter and its point in cortex, and whether it counts.

use larmorx_core::defects::{FS_1928, FS_1935, FS_1936, FS_1937};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::fours;
use larmorx_fs_surf::{Shape, Surface, read};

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
    for k in 0..2 {
        if o.sides[k] {
            sides[k] = side(p, o, k)?;
        }
    }
    if o.mask {
        regions(p, o, &mut sides)?;
    }
    if o.cortex_label {
        for k in 0..2 {
            if o.sides[k] {
                cortex(p, o, k, &mut sides[k])?;
            }
        }
    }
    Ok(sides)
}

/// One hemisphere's surface and thickness, projected.
fn side(p: &mut Process, o: &Options, k: usize) -> Result<Side, Stop> {
    let h = NAMES[k];
    let title = format!("Projecting {} Surfs\n", h.to_ascii_uppercase()).into_bytes();
    p.put_out(&title);
    let surface = o.surface.clone().unwrap_or_else(|| b"(null)".to_vec());
    let name = [h.as_bytes(), b".", &surface].concat();
    p.put_out(&[b"Loading ", &name[..], b" surf\n"].concat());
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
            if thickness.is_none() {
                thickness = Some(values(p, o, h, &read)?);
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
        let kept = marked(p, l, n, b"--label")?;
        s.counts = kept;
        p.put_out(format!("Setting label mask {}\n", l.n_points).as_bytes());
    }
    if let Some(t) = &o.targets {
        targets(p, t[k].as_ref(), &mut s)?;
    }
    Ok(s)
}

/// A hemisphere's thickness.
fn values(p: &mut Process, o: &Options, h: &str, s: &Surface) -> Result<Vec<f32>, Stop> {
    let file = path(o, &[b"surf", format!("{h}.thickness").as_bytes()]);
    let read = p.curv_read(&file, true)?.ok_or(Stop::Exit(1))?;
    let v = first_values(&read);
    if v.len() < s.position.len() {
        return Err(Stop::Exit(1));
    }
    Ok(v)
}

/// A volume's numbers of its first frame, in the file's order, as floats.
fn first_values(m: &Mri) -> Vec<f32> {
    let n = m.vox_per_vol as usize;
    let bytes = m.voxels.as_deref().unwrap_or_default();
    let size = m.bytes_per_vox.max(1) as usize;
    let one = |b: &[u8]| larmorx_fs_core::volume::arith::Elem::decode(m.kind, b).to_f32();
    bytes.chunks_exact(size).take(n).map(one).collect()
}

/// The points of every vertex: along its unit normal, inwards and outwards.
fn projected(p: &mut Process, s: &Surface, thickness: &[f32], o: &Options) -> Vec<Vertex> {
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.measure_normals_alone(p);
    let far = |r: &Reach, v: usize| -> f32 {
        if r.part {
            (r.fraction * f64::from(thickness[v])) as f32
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
                target: 0.0,
            }
        })
        .collect()
}

/// Which vertices a label holds; one the surface does not have ends the program.
fn marked(p: &mut Process, l: &Label, n: usize, what: &[u8]) -> Result<Vec<bool>, Stop> {
    let mut kept = vec![false; n];
    for point in l.points() {
        let Some(k) = usize::try_from(point.vno).ok().and_then(|v| kept.get_mut(v)) else {
            let t = format!("ERROR: {} has a vertex {} the surface does not have\n", lossy(what), point.vno);
            p.put_out(t.as_bytes());
            return Err(Stop::Exit(1));
        };
        *k = true;
    }
    Ok(kept)
}

/// `--targ-con`: the contrasts aimed at.
fn targets(p: &mut Process, t: Option<&Mri>, s: &mut Side) -> Result<(), Stop> {
    let _ = (&FS_1936, &FS_1937);
    let Some(t) = t else {
        return Ok(());
    };
    let v = first_values(t);
    let _ = p;
    for (i, vertex) in s.vertices.iter_mut().enumerate() {
        vertex.target = v.get(i).copied().unwrap_or(0.0);
    }
    Ok(())
}

/// `--mask`: the given masks, or the regions of the parcellation.
fn regions(p: &mut Process, o: &Options, sides: &mut [Side; 2]) -> Result<(), Stop> {
    let _ = &FS_1935;
    for k in 0..2 {
        if !o.sides[k] {
            continue;
        }
        let n = sides[k].counts.len();
        if let Some(m) = &o.masks[k] {
            let v = first_values(m);
            for (i, c) in sides[k].counts.iter_mut().enumerate() {
                if v.get(i).copied().unwrap_or(0.0) < 0.5 {
                    *c = false;
                }
            }
            continue;
        }
        let file = path(o, &[b"label", format!("{}.aparc.annot", NAMES[k]).as_bytes()]);
        p.put_out(&[b"Reading ", &file[..], b"\n"].concat());
        let a = Annotation::read(p, &file, n).ok_or(Stop::Exit(1))?;
        let out = a.named(&LEFT_OUT);
        for (c, r) in sides[k].counts.iter_mut().zip(&a.of) {
            *c &= !out.contains(r);
        }
    }
    Ok(())
}

/// The hemisphere's cortex label.
fn cortex(p: &mut Process, o: &Options, k: usize, s: &mut Side) -> Result<(), Stop> {
    let _ = &FS_1928;
    let name = format!("{}.cortex.label", NAMES[k]);
    p.put_out(format!("Using {name}\n").as_bytes());
    let read = p.label_read(o.subject.as_deref(), name.as_bytes())?;
    let Some(l) = read else {
        p.put_out(format!("Warning cannot find {name} ... continuing\n").as_bytes());
        return Ok(());
    };
    let _ = codes::NO_FILE;
    let kept = marked(p, &l, s.counts.len(), name.as_bytes())?;
    for (c, k) in s.counts.iter_mut().zip(kept) {
        *c &= k;
    }
    Ok(())
}
