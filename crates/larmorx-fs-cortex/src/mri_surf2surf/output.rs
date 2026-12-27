// SPDX-License-Identifier: Apache-2.0
//! What `mri_surf2surf` writes (spec §7, §8): values, a surface, an annotation, a patch.

use std::sync::Arc;

use larmorx_core::defects::{FS_1917, FS_1920, FS_2369};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::sse::{add64, div64, mul64, narrow, sqrt64, sub64, widen};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Columns, Mesh, Surface, read, values, write};
use larmorx_fs_volumes::formats::AnyFormat;

use super::options::{Patch, To};
use super::{ICO, Run, bytes, numbers, report};
use crate::annotation::{self, Annotation};
use crate::speech::{fail, refuse, say, told};
use crate::{gifti, paint, patch};

/// fsaverage's vertices.
const FSAVERAGE: i32 = 163_842;

/// A small text written; one that cannot be: `reproduced` is FreeSurfer's end (FS-1917).
pub(super) fn beside(
    p: &mut Process,
    name: &[u8],
    text: &[u8],
    reproduced: Stop,
) -> Result<(), Stop> {
    if std::fs::write(path_of(name), text).is_ok() {
        return Ok(());
    }
    if told(p, &FS_1917, "FreeSurfer's crash", "an error") {
        return Err(reproduced);
    }
    Err(fail(p, &[b"ERROR: could not write ", name]))
}

/// A number per vertex as a `.w` file or a volume.
pub(super) fn hits_file(p: &mut Process, v: &[f32], name: &[u8]) -> Result<(), Stop> {
    if paint::write(p, v, name)? != 0 && !told(p, &FS_1917, "status 0", "an error") {
        return Err(Stop::Exit(1));
    }
    Ok(())
}

impl Run<'_> {
    /// A file that was not written: FreeSurfer's program ends well all the same (FS-1917).
    fn unwritten(&mut self) -> i32 {
        i32::from(!told(self.p, &FS_1917, "status 0", "status 1"))
    }

    /// The output (after `--trgdump`'s): the exit status.
    pub(super) fn written(&mut self, mut values: Mri, on: &Surface) -> Result<i32, Stop> {
        let o = self.o;
        if let Some(name) = &o.target_dump {
            report::dump_values(self.p, on, numbers(&values), name)?;
        }
        let out = o.out.clone().unwrap_or_else(|| b"(null)".to_vec());
        self.p.put_out(b"Saving target data\n");
        match self.kinds.to {
            To::Paint => {
                self.p.put_out(b"Saving as paint format\n");
                let kept = self.painted.take();
                let v = self.frame(&values, kept)?;
                let status = paint::write(self.p, &v, &out)?;
                return Ok(if status == 0 { 0 } else { self.unwritten() });
            }
            To::Curvature => {
                let kept = self.curvature.take();
                let v = self.frame(&values, kept)?;
                let status = values::write_values(self.p, on, &v, &out)?;
                return Ok(if status == 0 { 0 } else { self.unwritten() });
            }
            To::Volume(_) => {}
        }
        if o.surface_out {
            return self.as_surface(&values, on.clone(), &out);
        }
        if let Some((super::Field::Annotation, _)) = o.field {
            return self.as_annotation(&values, &on, &out);
        }
        if let Some(cut) = &o.patch {
            return self.as_patch(&values, cut, &out);
        }
        values = self.reshaped(values)?;
        if o.normalize {
            self.normalized(&mut values);
        }
        if let Some(ct) = self.colours.take() {
            self.p.put_out(b"Copying ctab from source\n");
            values.ct = Some(ct);
        }
        self.p.put_out(b"NOT Copying ctab from source\n");
        if o.split {
            return self.apart(&values, &out);
        }
        say(self.p, &[b"Saving to ", &out]);
        let To::Volume(kind) = self.kinds.to else {
            return Ok(0);
        };
        if gifti::write(self.p, &mut values, &out, kind, self.threads)? != 0 {
            return Err(refuse(self.p, &[b"ERROR: writing ", &out]));
        }
        if let Some(a) = &self.averages {
            a.write(self.p, &out, [on.position.len() as i32, 1]);
        }
        Ok(0)
    }

    /// The frame `--frame` names; one that is not there: `kept`, else zeros (FS-1920).
    fn frame(&mut self, values: &Mri, kept: Option<Vec<f32>>) -> Result<Vec<f32>, Stop> {
        let n = values.geom.width.max(1) as usize;
        let frame = self.o.frame;
        let all = numbers(values);
        let there = usize::try_from(frame)
            .ok()
            .and_then(|f| all.chunks(n).nth(f));
        if let Some(v) = there {
            return Ok(v.iter().map(|b| f32::from_le_bytes(*b)).collect());
        }
        let text = format!(
            "ERROR: MRIScopyMRI: requested frame number is too large.\nERROR:   requested = {frame}, max = {}",
            values.nframes
        );
        if frame < 0 {
            // (memory before the values)
            told(self.p, &FS_2369, "an error", "an error");
            let text = format!(
                "ERROR: --frame {frame}: the values have {} frames",
                values.nframes
            );
            return Err(fail(self.p, &[text.as_bytes()]));
        }
        say(self.p, &[text.as_bytes()]);
        if told(self.p, &FS_1920, "other values", "an error") {
            return Ok(kept.unwrap_or_else(|| vec![0.0; n]));
        }
        Err(Stop::Exit(1))
    }

    /// The output is the target's sphere with the values as its positions.
    fn as_surface(&mut self, values: &Mri, on: Surface, out: &[u8]) -> Result<i32, Stop> {
        let n = on.position.len();
        // (FreeSurfer keeps the faces' normals of the sphere, which some formats write)
        let faces = on.face_normals();
        let all = numbers(values);
        let axis = |k: usize| all[k * n..][..n].iter().map(|b| f32::from_le_bytes(*b));
        let mut s = on;
        s.face_normal = Some(faces);
        s.position = Columns {
            x: axis(0).collect(),
            y: axis(1).collect(),
            z: axis(2).collect(),
        };
        if let Some(g) = &self.geometry {
            s.geometry = g.clone();
        }
        if self.turned {
            self.p.put_out(b"Reversing Face Order\n");
            let faces = s.mesh.faces().iter().map(|&[a, b, c]| [c, b, a]);
            s.mesh = Arc::new(Mesh::new(n, faces.collect()));
        }
        let status = write::mris_write(self.p, &s, out)?;
        Ok(if status == 0 { 0 } else { self.unwritten() })
    }

    fn as_annotation(&mut self, values: &Mri, on: &Surface, out: &[u8]) -> Result<i32, Stop> {
        self.p.put_out(b"Converting to target annot\n");
        if self.annotation.is_none() {
            let text = b"ERROR: MRISseg2annot: both ctab and mris->ct are NULL";
            return Err(refuse(self.p, &[text]));
        }
        self.p.set_atable_from_ctable(self.annotation.as_ref());
        let places = numbers(values).iter().map(|b| f32::from_le_bytes(*b));
        let of = annotation::regions(self.p, places);
        let a = Annotation {
            of,
            table: self.annotation.take(),
        };
        say(self.p, &[b"Saving to target annot ", out]);
        let status = annotation::write(self.p, on, &a, out)?;
        Ok(if status == 0 { 0 } else { self.unwritten() })
    }

    fn as_patch(&mut self, values: &Mri, cut: &Patch, out: &[u8]) -> Result<i32, Stop> {
        let file = self.file(&self.o.target, "surf", &cut.surface);
        say(self.p, &[b"Reading surface file for output patch ", &file]);
        let read = read::mris_read(self.p, &file, true)?;
        let s = read.ok_or(Stop::Exit(1))?;
        self.p.put_out(b"Ripping patch\n");
        let whole = |b: &[u8; 4]| f64::from(f32::from_le_bytes(*b)) < 0.000_001;
        let all = numbers(values).iter().take(s.position.len());
        let mut kept: Vec<bool> = all.map(whole).collect();
        say(self.p, &[format!("Dilating {}", cut.rings).as_bytes()]);
        let near = s.mesh.neighbours();
        for _ in 0..cut.rings {
            let before = kept.clone();
            for (v, k) in kept.iter_mut().enumerate() {
                *k = *k && near.of(v).iter().all(|&u| before[u as usize]);
            }
        }
        say(self.p, &[b"Writing patch to ", out]);
        let status = patch::write(self.p, &s, &kept, out)?;
        Ok(if status == 0 { 0 } else { self.unwritten() })
    }

    /// `--norm-var`: every value over the deviation of all.
    fn normalized(&mut self, values: &mut Mri) {
        self.p.put_out(b"Normalizing variance\n");
        // (added column by column, each voxel's frames together)
        let (mut sum, mut squares) = (0.0f64, 0.0f64);
        let g = &values.geom;
        let [w, h, d] = [g.width, g.height, g.depth].map(|k| k.max(0) as usize);
        let (all, voxels) = (numbers(values), w * h * d);
        for x in 0..w {
            for k in (0..h * d).map(|k| k / d + k % d * h) {
                for frame in all.chunks(voxels.max(1)) {
                    let v = widen(f32::from_le_bytes(frame[x + w * k]));
                    sum = add64(sum, v);
                    squares = add64(mul64(v, v), squares);
                }
            }
        }
        let n = numbers(values).len();
        let count = n as f64;
        let mean = div64(sum, count);
        let spread = sub64(div64(squares, count), mul64(mean, mean));
        // (of values that are no numbers the mean's sign and bits, seen in FreeSurfer's answers)
        let variance = match mean.is_nan() {
            true => mean,
            false => div64(mul64(count, spread), count - 1.0),
        };
        let deviation = sqrt64(variance);
        let f = |v: f64| String::from_utf8_lossy(&sprintf_f64(b"%lf", v)).into_owned();
        let text = format!(
            "sum = {}, sum2 = {}\nn = {n}, mean = {}, var = {}, stddev = {}\n",
            f(sum),
            f(squares),
            f(mean),
            f(variance),
            f(deviation)
        );
        self.p.put_out(text.as_bytes());
        for b in bytes(values).as_chunks_mut::<4>().0 {
            *b = narrow(div64(widen(f32::from_le_bytes(*b)), deviation)).to_le_bytes();
        }
    }

    /// `--reshape`, `--reshape-factor`, `--reshape3d`.
    fn reshaped(&mut self, mut values: Mri) -> Result<Mri, Stop> {
        let o = self.o;
        let n = values.geom.width;
        let frames = values.nframes;
        if o.reshape {
            let ico = o.target.subject.as_deref() == Some(ICO) && self.mapped;
            let ico = ico || n == FSAVERAGE;
            let r = if ico {
                6
            } else {
                let near = o.slices_near;
                self.p.get_closest_prime_factor(n, near, false).unwrap_or(1)
            };
            if r == n {
                self.p
                    .put_out(b"INFO: nvertices is prime, cannot reshape\n");
            } else {
                let text = format!("Reshaping {r} (nvertices = {n})\n");
                self.p.put_out(text.as_bytes());
                let to = self.p.mri_reshape(&mut values, n / r, 1, r, frames)?;
                values = to.ok_or(Stop::Exit(1))?;
            }
        }
        if o.blocks {
            if n != FSAVERAGE {
                let text = b"ERROR: subject must have 163842 vertices to 3d reshape";
                return Err(refuse(self.p, &[text]));
            }
            let to = self.p.mri_reshape(&mut values, 42, 47, 83, frames)?;
            values = to.ok_or(Stop::Exit(1))?;
        }
        Ok(values)
    }

    /// `--split`: a file a frame.
    fn apart(&mut self, values: &Mri, out: &[u8]) -> Result<i32, Stop> {
        let none = || b"(null)".to_vec();
        let stem = self.p.id_stem_from_name(out).unwrap_or_else(none);
        let ending = self.p.id_extension_from_name(out).unwrap_or_else(none);
        let text: [&[u8]; 4] = [b"Splitting frames, stem = ", &stem, b", ext = ", &ending];
        say(self.p, &text);
        let size = values.vox_per_vol as usize;
        for (f, frame) in numbers(values).chunks(size.max(1)).enumerate() {
            let name = [&stem, format!("{f:04}.").as_bytes(), &ending].concat();
            say(self.p, &[format!("{f:2} ").as_bytes(), &name]);
            let g = &values.geom;
            let (w, h, d) = (g.width, g.height, g.depth);
            let mut m = self.p.mri_alloc_sequence(w, h, d, values.kind, 1)?;
            self.p.mri_copy_header(values, Some(&mut m))?;
            m.voxels = Some(frame.as_flattened().to_vec());
            if self.p.write_named(&mut m, &name)? != 0 {
                return Err(refuse(self.p, &[b"ERROR: failure writing ", &name]));
            }
        }
        Ok(0)
    }
}
