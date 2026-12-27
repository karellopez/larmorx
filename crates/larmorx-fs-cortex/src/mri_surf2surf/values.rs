// SPDX-License-Identifier: Apache-2.0
//! Where `mri_surf2surf`'s values come from (spec §3, §8, §9): a file of numbers, or a surface's own positions, normals, areas, regions.

use std::sync::Arc;

use larmorx_core::defects::{FS_1912, FS_1916, FS_1918, FS_1919, FS_2366, FS_2367};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::{file_exists, has_folder};
use larmorx_fs_core::io::{CFile, ftype};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::BUILD_ROOT;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::fours;
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::{Mesh, Shape, Surface, values};
use larmorx_fs_volumes::formats::AnyFormat;

use super::Run;
use super::averaged::{Averages, beside};
use super::options::{Field, From, Moved, Options};
use crate::speech::{CRASHED, fail, number, refuse, say, told};
use crate::{annotation, files};

/// `ENOENT`.
const NO_ENTRY: i32 = 2;
/// The date FreeSurfer's program was built, as one of its messages tells it.
const BUILT: &str = "Mar 14 2026";

/// A row of `float`s, a vertex a column, in the default geometry.
pub(super) fn row(p: &mut Process, frames: &[&[f32]]) -> Result<Mri, Stop> {
    let n = frames[0].len();
    let mut m = p.mri_alloc_sequence(n as i32, 1, 1, types::FLOAT, frames.len() as i32)?;
    let all = frames.iter().flat_map(|f| f.iter());
    m.voxels = Some(all.flat_map(|v| v.to_le_bytes()).collect());
    Ok(m)
}

impl Run<'_> {
    /// The values, a row of vertices a frame; none when all was done here (`--rms`).
    pub(super) fn values(&mut self, sphere: &Surface) -> Result<Option<Mri>, Stop> {
        let o = self.o;
        match (self.kinds.from, &o.field) {
            (From::Paint, _) => {
                let m = self.painted(sphere.position.len())?;
                self.no_averages();
                Ok(Some(m))
            }
            (From::Curvature, _) => {
                let m = self.curved(sphere)?;
                self.no_averages();
                Ok(Some(m))
            }
            (From::Volume(kind), _) => self.read(kind, sphere.position.len()).map(Some),
            (From::Surface, Some((field, name))) => self.of_surface(*field, name),
            (From::Surface, None) => Err(Stop::Exit(1)),
        }
    }

    /// `--sfmt paint`, `w`.
    fn painted(&mut self, n: usize) -> Result<Mri, Stop> {
        // (FreeSurfer's program writes out here what it has said)
        self.p.flush();
        let name = self.o.values.clone();
        let read = match &name {
            Some(name) => files::vertex_values(self.p, name, n)?,
            None => {
                self.p.error_printf(-4, b"Parameter was NULL.");
                None
            }
        };
        let v = match read {
            Some(v) => v,
            None if told(self.p, &FS_1916, "zeros", "an error") => vec![0.0; n],
            None => {
                let name = name.unwrap_or_else(|| b"(null)".to_vec());
                return Err(fail(self.p, &[b"ERROR: could not read ", &name]));
            }
        };
        let m = row(self.p, &[&v])?;
        self.painted = Some(v);
        Ok(m)
    }

    /// `--sfmt curv`.
    fn curved(&mut self, on: &Surface) -> Result<Mri, Stop> {
        let name = self.o.values.clone().unwrap_or_else(|| b"(null)".to_vec());
        let shown = if file_exists(&name) {
            name.clone()
        } else {
            self.file(&self.o.source, "surf", &name)
        };
        say(self.p, &[b"Reading curvature file ", &shown]);
        // (FreeSurfer's program writes out here what it has said)
        self.p.flush();
        let mut to = Values::none(on.position.len());
        if values::read_values(self.p, on, &shown, &mut to)? != 0 {
            return Err(refuse(self.p, &[b"ERROR: reading curvature file"]));
        }
        let m = row(self.p, &[&to.curvature])?;
        self.curvature = Some(to.curvature);
        Ok(m)
    }

    /// A volume of one voxel a vertex, in any shape.
    fn read(&mut self, kind: i32, n: usize) -> Result<Mri, Stop> {
        let name = self.o.values.clone().unwrap_or_default();
        let read = match kind {
            ftype::ANNOT => annotation::as_volume(self.p, &name)?,
            ftype::GCA | ftype::VTK | ftype::LABEL => {
                self.p
                    .put_err(format!("mri_read(): type = {kind}\n").as_bytes());
                self.p.errno = 0;
                let text = b"mri_read(): code inconsistency (file type recognized but not caught)";
                self.p.error_printf(codes::BAD_PARM, text);
                None
            }
            _ => self.p.read_volume(&name, kind, true)?,
        };
        let Some(mut m) = read else {
            if told(self.p, &FS_1912, "FreeSurfer's crash", "an error") {
                return Err(CRASHED);
            }
            return Err(refuse(self.p, &[b"ERROR: could not read ", &name]));
        };
        let g = &m.geom;
        if g.height != 1 || g.depth != 1 {
            let slices = g.height * g.depth;
            let (all, frames) = (g.width * slices, m.nframes);
            self.p.put_out(format!("Reshaping {slices}\n").as_bytes());
            let to = self.p.mri_reshape(&mut m, all, 1, 1, frames)?;
            m = to.ok_or(Stop::Exit(1))?;
        }
        let have = m.geom.width;
        if have as usize != n {
            let text = format!(
                "ERROR: dimension inconsistency in source data\n       Number of surface vertices = {n}\n       Number of value vertices = {have}"
            );
            return Err(fail(self.p, &[text.as_bytes()]));
        }
        if m.kind != types::FLOAT {
            self.p.put_out(b"Converting source to float\n");
            let to = self.p.mri_change_type(&m, types::FLOAT, 0.0, 0.0, 1)?;
            m = to.ok_or(Stop::Exit(1))?;
        }
        self.averages(&mut m)?;
        Ok(m)
    }

    /// The values that are the surface's own.
    fn of_surface(&mut self, field: Field, name: &[u8]) -> Result<Option<Mri>, Stop> {
        let o = self.o;
        let name: &[u8] = match field {
            _ if o.patch.is_some() => &o.source.sphere,
            Field::Annotation => b"orig",
            _ => name,
        };
        let file = self.file(&o.source, "surf", name);
        say(self.p, &[b"Reading surface file ", &file]);
        let mut s = self.surface(&file)?;
        let mut whole = None;
        let mut kept: Option<Vec<bool>> = None;
        if let Some(patch) = &o.patch {
            let file = if has_folder(&patch.file) {
                patch.file.clone()
            } else {
                self.file(&o.source, "surf", &patch.file)
            };
            say(self.p, &[b"Reading source patch file ", &file]);
            let cut = crate::patch::read(self.p, &s, &file)?;
            let cut = cut.ok_or(Stop::Exit(1))?;
            whole = Some(s.clone());
            for &(v, place) in &cut.places {
                s.position.set(v as usize, place);
            }
            s.mesh = Arc::new(Mesh::new(s.position.len(), cut.faces(&s)));
            kept = Some(cut.kept);
        }
        match field {
            Field::Position | Field::Talairach => {
                if let Some(by) = o.moved {
                    self.along(&mut s, by, whole.as_ref().zip(kept.as_deref()))?;
                }
                if field == Field::Talairach {
                    self.in_talairach(&mut s)?;
                }
                if self.registered(&mut s, field)? {
                    return Ok(None);
                }
                let at = &s.position;
                row(self.p, &[&at.x, &at.y, &at.z]).map(Some)
            }
            Field::Normal => {
                self.p.put_out(b"Extracting surface normals\n");
                let mut normal = self.normals(&s);
                if let (Some(whole), Some(kept)) = (&whole, &kept) {
                    let before = self.normals(whole);
                    outside(&mut normal, &before, kept);
                }
                let of = |k: usize| normal.iter().map(|n| n[k]).collect::<Vec<f32>>();
                let [x, y, z] = [0, 1, 2].map(of);
                row(self.p, &[&x, &y, &z]).map(Some)
            }
            Field::Area => {
                let mut area = areas(self.p, &s, self.threads)?;
                if let (Some(whole), Some(kept)) = (&whole, &kept) {
                    let before = areas(self.p, whole, self.threads)?;
                    outside(&mut area, &before, kept);
                }
                row(self.p, &[&area]).map(Some)
            }
            Field::Rip => {
                let v: Vec<f32> = match (&kept, &s.ripped) {
                    (Some(kept), _) => kept.iter().map(|&k| f32::from(!k)).collect(),
                    (None, Some(r)) => r.vertices.iter().map(|&r| f32::from(r)).collect(),
                    (None, None) => vec![0.0; s.position.len()],
                };
                row(self.p, &[&v]).map(Some)
            }
            Field::Annotation => {
                let Some((_, name)) = &o.field else {
                    return Err(Stop::Exit(1));
                };
                let read = annotation::read(self.p, &s, name)?;
                let a = read.ok_or(Stop::Exit(1))?;
                let v = annotation::numbers(self.p, &a);
                if a.table.is_none() {
                    self.p.errno = NO_ENTRY;
                    self.p.error_printf(-4, b"CTABdeepCopy: ct was NULL");
                }
                self.annotation = a.table;
                row(self.p, &[&v]).map(Some)
            }
        }
    }

    pub(super) fn normals(&mut self, s: &Surface) -> Vec<[f32; 4]> {
        let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
        shape.threads = self.threads;
        shape.measure_normals_alone(self.p);
        shape.normal
    }

    /// `--projabs`, `--projfrac`: the vertices along their normals.
    fn along(
        &mut self,
        s: &mut Surface,
        moved: Moved,
        cut: Option<(&Surface, &[bool])>,
    ) -> Result<(), Stop> {
        let mut far = vec![1.0; s.position.len()];
        if moved.fraction {
            let file = self.file(&self.o.source, "surf", b"thickness");
            say(self.p, &[b"Loading thickness ", &file]);
            let read = files::values(self.p, &file, far.len())?;
            far = read.ok_or(Stop::Exit(1))?;
        }
        let way = format!(" along the normal ({})", 1 + i32::from(moved.fraction));
        say(
            self.p,
            &[b"Projecting surface ", &number(moved.by), way.as_bytes()],
        );
        let mut normal = self.normals(s);
        if let Some((whole, kept)) = cut {
            let before = self.normals(whole);
            outside(&mut normal, &before, kept);
        }
        project(s, &normal, |v| far[v] * moved.by as f32);
        Ok(())
    }

    fn in_talairach(&mut self, s: &mut Surface) -> Result<(), Stop> {
        let subject = self.o.source.subject.clone().unwrap_or_default();
        let m = self.p.devolve_xfm(&subject, None, None)?.new_object();
        let m = m.ok_or(Stop::Exit(1))?;
        self.p.put_out(b"Applying MNI305 talairach transform\n");
        self.p.matrix_print(Some(false), Some(&m), 5);
        self.p.flush();
        moved_by(s, &m);
        self.talairach = Some(m);
        Ok(())
    }

    /// `--reg` and its like, and `--rms` (then true: all is done).
    fn registered(&mut self, s: &mut Surface, field: Field) -> Result<bool, Stop> {
        let o = self.o;
        let Some(m) = &o.registration else {
            return Ok(false);
        };
        let mut m = m.clone();
        if let (Field::Talairach, Some(t)) = (field, &self.talairach) {
            let corrected = "the registration given";
            if told(
                self.p,
                &FS_2366,
                "the Talairach transform once more",
                corrected,
            ) {
                m = t.clone();
            }
        }
        if let Some(other) = &o.other_registration {
            self.p.put_out(b"Computing diff in registration matrices\n");
            for (i, j) in (1..=4).flat_map(|i| (1..=4).map(move |j| (i, j))) {
                m.set(i, j, m.at(i, j) - other.at(i, j));
            }
        }
        self.p.put_out(b"Applying linear registration transform\n");
        self.p.matrix_print(Some(false), Some(&m), 5);
        self.p.flush();
        moved_by(s, &m);
        if let Some(name) = &o.distances {
            self.distances(s, name)?;
            return Ok(true);
        }
        if self.p.matrix_determinant(&m) < 0.0 && o.turn_faces {
            self.p
                .put_out(b"Determinant of linear transform is negative, so reversing face order\n");
            self.turned = true;
        }
        Ok(false)
    }

    /// `--rms`: how far from the origin the vertices are (§9).
    fn distances(&mut self, s: &Surface, name: &[u8]) -> Result<(), Stop> {
        let o = self.o;
        self.p.put_out(b"Computing RMS\n");
        let n = s.position.len();
        let mut mask = None;
        if let Some(file) = &o.distances_mask {
            say(self.p, &[b"Loading RMS Mask ", file]);
            let m = files::whole(self.p, file)?.ok_or(Stop::Exit(1))?;
            if m.geom.width as usize != n {
                let text = format!("Dimension Mismatch: {} {n}", m.geom.width);
                return Err(refuse(self.p, &[text.as_bytes()]));
            }
            mask = Some(files::first_frame(&m));
        }
        let (mut sum, mut least, mut most, mut count) = (0.0f64, 1e11f64, 0.0f64, 0usize);
        for (v, [x, y, z]) in s.position.triples().enumerate() {
            if mask.as_ref().is_some_and(|m| m[v] == 0.0) {
                continue;
            }
            let far = f64::from((x * x + y * y + z * z).sqrt());
            sum += far;
            least = least.min(far);
            most = most.max(far);
            count += 1;
        }
        if count == 0 && !told(self.p, &FS_1919, "a value that is no number", "an error") {
            return Err(fail(self.p, &[b"ERROR: --rms-mask holds no vertex"]));
        }
        let mean = if count == 0 {
            larmorx_fs_core::sse::div64(0.0, 0.0)
        } else {
            sum / count as f64
        };
        let mut text = Vec::new();
        for v in [mean, least, most] {
            text.extend_from_slice(&sprintf_f64(b"%13.10lf ", v));
        }
        text.extend_from_slice(count.to_string().as_bytes());
        say(self.p, &[b"RMS ", &text]);
        text.push(b'\n');
        super::output::beside(self.p, name, &text, CRASHED)
    }

    /// How many vertices a file of values is for: an icosahedron's order is found by it.
    pub(super) fn count(&mut self) -> Result<i64, Stop> {
        let o: &Options = self.o;
        let Some(name) = &o.values else {
            if told(self.p, &FS_1918, "FreeSurfer's crash", "an error") {
                return Err(CRASHED);
            }
            let text =
                b"ERROR: --srcsubject ico needs --srcicoorder where no file of values tells it";
            return Err(refuse(self.p, &[text]));
        };
        let format = o.values_format.clone().unwrap_or_default();
        say(self.p, &[b"GetNVtxs: ", name, b" ", &format]);
        match self.kinds.from {
            From::Curvature => {
                let text = b"ERROR: cannot get nvertices from curv format";
                Err(refuse(self.p, &[text]))
            }
            From::Paint => self.last_vertex(name).map(|v| v + 1),
            From::Volume(kind) => {
                let m = self.p.read_header(name, kind)?.ok_or(Stop::Exit(1))?;
                let g = &m.geom;
                Ok(i64::from(
                    g.width.wrapping_mul(g.height).wrapping_mul(g.depth),
                ))
            }
            From::Surface => Err(Stop::Exit(1)),
        }
    }

    /// The last vertex a `.w` file names.
    fn last_vertex(&mut self, name: &[u8]) -> Result<i64, Stop> {
        let Ok(mut file) = CFile::open(name, b"r") else {
            let text = format!("\n({BUILD_ROOT}/mri_surf2surf/mri_surf2surf.cpp,2367,{BUILT})");
            let text: [&[u8]; 3] = [
                b"ERROR: Progname: GetNVtxsFromWFile():\nCould not open ",
                name,
                text.as_bytes(),
            ];
            return Err(refuse(self.p, &text));
        };
        let mut head = [0; 5];
        file.read_bytes(&mut head);
        let three = |b: &[u8]| i64::from(u32::from_be_bytes([0, b[0], b[1], b[2]]));
        let mut last = 0;
        for _ in 0..three(&head[2..]) {
            let mut entry = [0; 7];
            let got = file.read_bytes(&mut entry).0;
            last = three(&entry);
            if got < 7 {
                self.p.errno = 0;
                self.p.error_printf(-1, b"freadFloat: fread failed");
                break;
            }
        }
        Ok(last)
    }

    /// The header of a selective average beside the values' file, and its deviations squared.
    fn averages(&mut self, m: &mut Mri) -> Result<(), Stop> {
        let name = self.o.values.clone().unwrap_or_default();
        let file = beside(self.p, &name);
        let Some(a) = Averages::read(&file) else {
            return Ok(());
        };
        let (says, has) = (a.frames(), m.nframes);
        if says != has {
            let corrected = "the file beside the values left alone";
            if !told(self.p, &FS_2367, "FreeSurfer's error", corrected) {
                return Ok(());
            }
            self.p
                .put_out(b"INFO: Source volume detected as selxavg format\n");
            let text = format!(" number of frames is incorrect ({says},{has})");
            return Err(fail(self.p, &[text.as_bytes()]));
        }
        self.p.put_out(
            b"INFO: Source volume detected as selxavg format\nINFO: Adjusting Frame Power\n",
        );
        let n = m.geom.width as usize;
        a.powers(super::bytes(m), n, false);
        self.averages = Some(a);
        Ok(())
    }

    /// Values that are no volume, with a selective average's header beside them (FS-2367).
    fn no_averages(&mut self) {
        let name = self.o.values.clone().unwrap_or_default();
        let file = beside(self.p, &name);
        if file_exists(&file) {
            let corrected = "the file beside the values left alone";
            self.no_header = told(self.p, &FS_2367, "FreeSurfer's crash", corrected);
        }
    }
}

/// What a patch leaves out keeps what it had before the cut.
fn outside<T: Copy>(now: &mut [T], before: &[T], kept: &[bool]) {
    for ((x, b), k) in now.iter_mut().zip(before).zip(kept) {
        if !k {
            *x = *b;
        }
    }
}

/// Every vertex along its normal by its distance, in `float`.
pub(super) fn project(s: &mut Surface, normal: &[[f32; 4]], far: impl Fn(usize) -> f32) {
    for (v, n) in normal.iter().enumerate() {
        let d = far(v);
        let at = s.position.at(v);
        s.position.set(v, std::array::from_fn(|k| at[k] + d * n[k]));
    }
}

/// Every vertex moved by a matrix, in `float`.
fn moved_by(s: &mut Surface, m: &Matrix) {
    for v in 0..s.position.len() {
        let [x, y, z] = s.position.at(v);
        let row = |i: i32| m.at(i, 1) * x + m.at(i, 2) * y + m.at(i, 3) * z + m.at(i, 4);
        s.position.set(v, [row(1), row(2), row(3)]);
    }
}

/// The vertices' areas: a group's own where the surface carries them, or its total's share.
fn areas(p: &mut Process, s: &Surface, threads: usize) -> Result<Vec<f32>, Stop> {
    let shape = Shape::measured(p, s, threads)?;
    let mut area = shape.area;
    if s.group_area > 0.0 {
        let scale = s.group_area / shape.totals.area;
        for a in &mut area {
            *a *= scale;
        }
    }
    Ok(area)
}
