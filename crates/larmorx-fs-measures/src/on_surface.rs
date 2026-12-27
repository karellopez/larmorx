// SPDX-License-Identifier: Apache-2.0
//! A label on a surface (`specs/freesurfer-surfio.md` §128): its mask, its complement, its rings of neighbours added and taken off.

use larmorx_core::defects::{FS_621, FS_630};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::{errno_of, ftype};
use larmorx_fs_core::labels::{Label, LabelPoint};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read::{read_contents, read_shape};
use larmorx_fs_surf::shape::{Shape, fours};
use larmorx_fs_surf::{Columns, Mesh, Surface, names, positions};
use larmorx_fs_volumes::formats::AnyFormat;

const EINVAL: i32 = 22;

/// The positions of another file of a surface's vertices, or none after the reader's message.
pub(crate) fn positions_beside(
    p: &mut Process,
    s: &Surface,
    file: &[u8],
) -> Result<Option<Columns>, Stop> {
    let mut other = s.clone();
    let code = positions::read_vertex_positions(p, &mut other, file)?;
    Ok((code == 0).then_some(other.position))
}

/// Whether FreeSurfer may have moved vertices of a surface as it read it: it moves one whose faces' normals add up to nothing (its faces flat, or
/// back to back) by some thousandths of a millimetre, and the normals around it are then those of neither place. More surfaces are taken
/// for such than are.
pub(crate) fn moved(s: &Surface) -> bool {
    let less = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let square = |a: [f32; 3]| a[0] * a[0] + a[1] * a[1] + a[2] * a[2];
    let mut sum = vec![[0f32; 4]; s.position.len()];
    for f in s.mesh.faces() {
        let [a, b, c] = f.map(|v| s.position.at(v as usize));
        let (u, v) = (less(b, a), less(c, a));
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        // (a face lower than some hundredths of a millimetre may have been flat)
        let edge = square(u).max(square(v)).max(square(less(c, b)));
        let long = square(n);
        let scale = if long > 4e-4 * edge {
            1.0 / long.sqrt()
        } else {
            0.0
        };
        for &v in f {
            let to = &mut sum[v as usize];
            for k in 0..3 {
                to[k] += n[k] * scale;
            }
            to[3] = 1.0;
        }
    }
    sum.iter()
        .any(|&[x, y, z, faces]| faces > 0.0 && square([x, y, z]) < 0.01)
}

/// The measures of a surface that FreeSurfer's read moved vertices of; none for another.
fn moved_shape(p: &mut Process, s: &Surface, threads: usize) -> Result<Option<Shape>, Stop> {
    if !moved(s) {
        return Ok(None);
    }
    // (the reader has said already what there is to say about the file)
    let mut quiet = Process::silent(p.env.clone(), p.mode());
    if read_contents(&mut quiet, &s.name)?.is_some_and(|c| c.position == s.position) {
        return Ok(None);
    }
    Ok(read_shape(&mut quiet, &s.name, true, threads)?.map(|r| r.1))
}

/// The surface's normals and areas, as FreeSurfer has them once it has read it (the rings of neighbours, which cost more, left out).
pub(crate) fn measured(p: &mut Process, s: &Surface, threads: usize) -> Result<Shape, Stop> {
    if let Some(shape) = moved_shape(p, s, threads)? {
        return Ok(shape);
    }
    measured_here(p, s, threads)
}

/// The normals and areas of a surface where it is, whatever file it is of.
pub(crate) fn measured_here(p: &mut Process, s: &Surface, threads: usize) -> Result<Shape, Stop> {
    let mut shape = Shape::of(s, threads);
    shape.measure(p)?;
    Ok(shape)
}

/// The vertices' unit normals.
pub(crate) fn normals(p: &mut Process, s: &Surface, threads: usize) -> Result<Vec<[f32; 3]>, Stop> {
    let shape = if let Some(shape) = moved_shape(p, s, threads)? {
        shape
    } else {
        let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
        shape.measure_normals_alone(p);
        shape
    };
    Ok(shape.normal.iter().map(|n| [n[0], n[1], n[2]]).collect())
}

/// A volume's first frame, a voxel a vertex.
pub(crate) fn first_frame(p: &mut Process, m: &Mri, n: usize) -> Result<Vec<f32>, Stop> {
    let g = &m.geom;
    let mut out = Vec::with_capacity(n);
    for s in 0..g.depth {
        for r in 0..g.height {
            for c in 0..g.width {
                out.push(p.mri_get_vox_val(m, c, r, s, 0, 0)?);
            }
        }
    }
    out.truncate(n);
    Ok(out)
}

fn voxels(m: &Mri) -> i64 {
    let g = &m.geom;
    i64::from(g.width) * i64::from(g.height) * i64::from(g.depth)
}

/// A curvature file's numbers, a vertex each (`MRISreadCurvatureFile`, §122.2, §122.3): none after a message.
pub(crate) fn curvature(p: &mut Process, name: &[u8], n: usize) -> Result<Option<Vec<f32>>, Stop> {
    let (file, gifti) = names::name_to_read(p, name)?;
    if gifti && !path_of(&file).exists() {
        p.put_err(
            &[
                b"** failed to open GIFTI XML file '",
                &file[..],
                b"'\nmrisReadGIFTIdanum: ERROR reading gifti ",
                &file[..],
                b"\n",
            ]
            .concat(),
        );
        return Ok(None);
    }
    let read = match p.curv_read(&file, true)? {
        Some(m) => Some(m),
        None if p.mri_identify(&file) == ftype::UNKNOWN => {
            return old_curvature(p, &file, n);
        }
        None => p.read_volume(&file, ftype::UNKNOWN, true)?,
    };
    let Some(m) = read else {
        return Ok(None);
    };
    if voxels(&m) != n as i64 {
        p.put_out(
            &[
                b"ERROR: number of vertices in ",
                &file[..],
                format!(" does not match surface ({},{n})\n", voxels(&m)).as_bytes(),
            ]
            .concat(),
        );
        return Ok(None);
    }
    first_frame(p, &m, n).map(Some)
}

/// The older binary form (§58): numbers in hundredths; none for another count of vertices.
fn old_curvature(p: &mut Process, file: &[u8], n: usize) -> Result<Option<Vec<f32>>, Stop> {
    let bytes = match std::fs::read(path_of(file)) {
        Ok(b) => b,
        Err(e) => {
            p.errno = errno_of(&e);
            return Ok(None);
        }
    };
    let Some((head, rest)) = bytes.split_at_checked(6) else {
        return Ok(None);
    };
    if three(head) != n || rest.len() < 2 * n {
        return Ok(None);
    }
    Ok(Some(
        rest[..2 * n]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| (f64::from(i16::from_be_bytes([b[0], b[1]])) / 100.0) as f32)
            .collect(),
    ))
}

/// A big-endian number of three bytes.
fn three(b: &[u8]) -> usize {
    usize::from(b[0]) << 16 | usize::from(b[1]) << 8 | usize::from(b[2])
}

/// `MRISreadValuesIntoArray` (§124.5): a volume, a curvature file or a w file; none after a message.
pub(crate) fn values(p: &mut Process, name: &[u8], n: usize) -> Result<Option<Vec<f32>>, Stop> {
    if p.mri_identify(name) != ftype::UNKNOWN {
        let Some(m) = p.read_volume(name, ftype::UNKNOWN, true)? else {
            return Ok(None);
        };
        if voxels(&m) != n as i64 {
            let t = format!(
                " as volume encoded scalar file, but size doesn't match expected size of {n}\n"
            );
            p.error_printf(
                codes::BAD_FILE,
                &[b"ERROR: Reading ", name, t.as_bytes()].concat(),
            );
            return Ok(None);
        }
        return first_frame(p, &m, n).map(Some);
    }
    match std::fs::File::open(path_of(name)) {
        Ok(_) => {
            let read = match p.curv_read(name, true)? {
                Some(m) if voxels(&m) == n as i64 => Some(first_frame(p, &m, n)?),
                Some(_) => None,
                None => old_curvature(p, name, n)?,
            };
            if read.is_some() {
                p.put_out(b"reading values from curvature-format file...\n");
                return Ok(read);
            }
        }
        Err(e) => {
            p.errno = errno_of(&e);
            p.error_printf(
                codes::BAD_FILE,
                &[
                    b"MRISreadCurvatureVectorIntoArray(",
                    name,
                    b"): fopen failed",
                ]
                .concat(),
            );
        }
    }
    let end = name
        .iter()
        .rposition(|&b| b == b'.')
        .map(|k| name.get(k + 1));
    let file = if end == Some(Some(&b'w')) {
        name.to_vec()
    } else {
        [name, b".w"].concat()
    };
    let bytes = match std::fs::read(path_of(&file)) {
        Ok(b) => b,
        Err(e) => {
            p.errno = errno_of(&e);
            p.error_printf(
                codes::NO_FILE,
                &[
                    b"MRISreadValuesIntoArray: File ",
                    &file[..],
                    b" not found\n",
                ]
                .concat(),
            );
            return Ok(None);
        }
    };
    let short = |p: &mut Process, what: String| {
        p.error_printf(
            codes::BAD_FILE,
            &[
                b"MRISreadValues(",
                &file[..],
                b"): could not read ",
                what.as_bytes(),
            ]
            .concat(),
        );
    };
    if bytes.len() < 5 {
        short(p, "# of vertices".into());
        return Ok(None);
    }
    let count = three(&bytes[2..]);
    let mut out = vec![0f32; n];
    let mut rest = &bytes[5..];
    let mut before = 0f32;
    for i in 0..count {
        if rest.len() < 3 {
            short(p, format!("{i}th vno"));
            return Ok(None);
        }
        let v = three(rest);
        rest = &rest[3..];
        let read = rest
            .get(..4)
            .map_or(0.0, |b| f32::from_be_bytes([b[0], b[1], b[2], b[3]]));
        let outside = v >= n;
        let shown = if outside && p.mode().reproduce() {
            before
        } else {
            read
        };
        if outside {
            p.note(&FS_621, "a vertex that the surface does not have");
            let t = String::from_utf8_lossy(&sprintf_f64(b"%f", shown.into())).into_owned();
            p.put_out(format!("MRISreadValues: vertex index out of range: {v} f={t}\n").as_bytes());
            if p.mode().reproduce() {
                continue;
            }
        } else {
            out[v] = read;
        }
        before = read;
        rest = rest.get(4..).unwrap_or_default();
    }
    Ok(Some(out))
}

/// The label of a file. FreeSurfer's message about one that does not open tells `errno` after another call has changed it
/// (`Invalid argument`; observed).
pub(crate) fn label_of(p: &mut Process, file: &[u8]) -> Result<Option<Label>, Stop> {
    let whole = if file.windows(6).any(|w| w == b".label") {
        file.to_vec()
    } else {
        [file, b".label"].concat()
    };
    let opened = |f: &[u8]| std::fs::File::open(path_of(f)).map_err(|e| errno_of(&e));
    match opened(&whole).or_else(|e| opened(file).map_err(|_| e)) {
        Ok(_) => p.label_read(None, file),
        Err(e) => {
            p.put_err(format!("{}\n", strerror(e)).as_bytes());
            p.errno = EINVAL;
            let who = p.progname.clone();
            p.error_printf(
                codes::NO_FILE,
                &[&who[..], b": could not open label file ", &whole[..]].concat(),
            );
            Ok(None)
        }
    }
}

/// `MRISlabel2Mask`: 1, or a point's statistic, at each of the label's vertices; none for a vertex beyond the surface.
pub(crate) fn mask(
    p: &mut Process,
    label: &Label,
    n: usize,
    statistic: bool,
) -> Result<Option<Mri>, Stop> {
    let mut values = vec![0f32; n];
    for q in label.points() {
        if q.vno >= n as i32 {
            p.put_out(
                format!(
                    "ERROR: MRISlabel2Mask(): label vertex {} is >= nvertices {n}\n",
                    q.vno
                )
                .as_bytes(),
            );
            return Ok(None);
        }
        if let Ok(v) = usize::try_from(q.vno) {
            values[v] = if statistic { q.stat } else { 1.0 };
        }
    }
    let VolOut::New(mut m) = p.mri_const(n as i32, 1, 1, 1, 0.0, None)? else {
        return Ok(None);
    };
    m.voxels = Some(values.iter().flat_map(|v| v.to_le_bytes()).collect());
    Ok(Some(m))
}

/// `MRISlabelInvert`: the vertices that the label does not hold, or none for a vertex beyond the surface.
pub(crate) fn inverted(
    p: &mut Process,
    label: &Label,
    at: &Columns,
) -> Result<Option<Label>, Stop> {
    let n = at.len();
    if mask(p, label, n, false)?.is_none() {
        return Ok(None);
    }
    let mut held = vec![false; n];
    for q in label.points() {
        if let Ok(v) = usize::try_from(q.vno) {
            held[v] = true;
        }
    }
    let places: Vec<LabelPoint> = (0..n)
        .filter(|&v| !held[v])
        .map(|v| {
            let [x, y, z] = at.at(v);
            LabelPoint {
                vno: v as i32,
                x,
                y,
                z,
                ..LabelPoint::default()
            }
        })
        .collect();
    let mut out = p.label_alloc(places.len() as i32, Some(&label.subject), None)?;
    out.n_points = places.len() as i32;
    out.places = places;
    Ok(Some(out))
}

/// A surface's neighbours, for the rings around a label.
pub(crate) struct Around<'a> {
    mesh: &'a Mesh,
    at: &'a Columns,
}

impl<'a> Around<'a> {
    pub fn of(s: &'a Surface) -> Around<'a> {
        Around {
            mesh: &s.mesh,
            at: &s.position,
        }
    }

    /// The label's vertices marked.
    fn marks(&self, p: &mut Process, label: &Label) -> Vec<bool> {
        let mut marks = vec![false; self.at.len()];
        for q in label.points().iter().filter(|q| q.deleted == 0) {
            match usize::try_from(q.vno).ok().and_then(|v| marks.get_mut(v)) {
                Some(m) => *m = true,
                None => p.note(&FS_630, "a point that names no vertex left out"),
            }
        }
        marks
    }

    /// `LabelDilate`: `n` rings of neighbours added.
    pub fn dilate(&self, p: &mut Process, label: &mut Label, n: i32) -> Result<(), Stop> {
        if n < 1 {
            p.error_printf(codes::BAD_PARM, b"LabelDilate: num_times < 1");
            return Ok(());
        }
        label.places.truncate(label.n_points.max(0) as usize);
        let mut marks = self.marks(p, label);
        // the vertices that the last pass added are the only ones with new neighbours
        let mut edge: Vec<u32> = (0..marks.len() as u32)
            .filter(|&v| marks[v as usize])
            .collect();
        for _ in 0..n {
            let mut new: Vec<u32> = Vec::new();
            for &v in &edge {
                for &u in self.mesh.neighbours().of(v as usize) {
                    if !marks[u as usize] {
                        new.push(u);
                    }
                }
            }
            new.sort_unstable();
            new.dedup();
            for &v in &new {
                marks[v as usize] = true;
                let [x, y, z] = self.at.at(v as usize);
                label.places.push(LabelPoint {
                    vno: v as i32,
                    x,
                    y,
                    z,
                    ..LabelPoint::default()
                });
            }
            edge = new;
        }
        label.n_points = label.places.len() as i32;
        Ok(())
    }

    /// `LabelErode`: `n` rings taken off.
    pub fn erode(&self, p: &mut Process, label: &mut Label, n: i32) -> Result<(), Stop> {
        if n < 1 {
            p.error_printf(codes::BAD_PARM, b"LabelErode: num_times < 1");
            return Ok(());
        }
        let count = label.points().len();
        for _ in 0..n {
            let marks = self.marks(p, label);
            for q in &mut label.places[..count] {
                if q.deleted != 0 || q.vno < 0 {
                    continue;
                }
                let v = q.vno as usize;
                if v >= marks.len() {
                    let t = format!(
                        "LabelErode: label vertex {v} too big for surface ({})",
                        marks.len()
                    );
                    p.error_exit(codes::BAD_PARM, t.as_bytes())?;
                    return Ok(());
                }
                if self
                    .mesh
                    .neighbours()
                    .of(v)
                    .iter()
                    .any(|&u| !marks[u as usize])
                {
                    q.deleted = 1;
                }
            }
        }
        Ok(())
    }
}
