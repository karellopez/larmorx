// SPDX-License-Identifier: Apache-2.0
//! `-surface`: a volume (recon-all's T2 or FLAIR image) made even by the white matter inside surfaces
//! (`specs/mri_normalize.md` §3.2, §2.5, §2.7, §2.8).

use larmorx_core::defects::FS_1015;
use larmorx_fs_core::io::transform::Transform;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::read::mris_read;

use super::passes::Passes;
use super::{Job, PROGRAM, TARGET, copy, extents, failed, given, named, own};
use crate::bits::Bits;
use crate::interior;
use crate::text::{doubles, floats};
use crate::voxels::{Reading, like};

/// A surface's file and the transform to it from the volume (none for `identity.nofile`).
pub(super) struct Given {
    pub name: Vec<u8>,
    pub transform: Option<Transform>,
}

/// The intensity a control point needs.
const DARK: f32 = 10.0;
/// The planes at each face of the volume that hold no control point.
const BORDER: i32 = 4;
/// §2.5: the labels that are not white matter.
const OTHERS: [i32; 31] = [
    0, 4, 5, 8, 10, 11, 12, 13, 14, 15, 17, 18, 26, 31, 43, 44, 47, 49, 50, 51, 52, 53, 54, 58, 63,
    77, 78, 79, 80, 81, 82,
];
/// The lateral ventricles.
const VENTRICLES: [i32; 2] = [4, 43];

impl Job {
    /// The program.
    pub(super) fn within_surfaces(
        &mut self,
        p: &mut Process,
        mut src: Mri,
        output: &[u8],
    ) -> Result<i32, Stop> {
        if let Some(name) = self.o.points.clone() {
            let name = given(p, "the control points", name)?;
            let n = p.mri_3d_use_file_points(&mut src, &name)?;
            self.points = Some(n.max(0) as u64);
        }
        let mut m = if self.points.is_some() {
            let limits = [self.o.above, self.o.below / 2.0];
            let made = self.by_points(p, &mut src, limits, None)?;
            given(p, "the gentle pass", made)?
        } else {
            p.put_out(b"Copying mri_dst from mri_src\n");
            src
        };
        // (the distances serve the ridges and the edges; else the voxels so deep inside are all that is asked for)
        let mut distance = None;
        let mut control = if !self.o.suppress && !self.o.t2 && within_one(&m, self.o.least_distance)
        {
            let mut inside: Option<[Bits; 2]> = None;
            self.each_surface(p, |p, job, surface| {
                let all = interior::interior(p, surface, &m, job.threads)?;
                let deep = all.with_faces();
                inside = Some(match inside.take() {
                    None => [all, deep],
                    // (a voxel inside both is as deep as in the one it is less deep in)
                    Some([other, other_deep]) => {
                        let [mut shallow, mut shallow_too] = [other.clone(), all.clone()];
                        shallow.leave_out(&other_deep);
                        shallow_too.leave_out(&deep);
                        shallow.join(&shallow_too);
                        let mut both = other;
                        both.join(&all);
                        let mut deep = both.clone();
                        deep.leave_out(&shallow);
                        [both, deep]
                    }
                });
                Ok(())
            })?;
            p.put_out(&doubles("min_dist = %g\n", &[self.o.least_distance]));
            let [_, mut deep] = given(p, "a surface", inside)?;
            for _ in 0..self.o.erosions {
                deep = deep.inner(1, self.threads);
            }
            deep
        } else {
            let mut found = self.distance(p, &m)?;
            let control = self.inside(p, &m, &mut found)?;
            distance = Some(found);
            control
        };
        if self.points.is_some() {
            let mut volume = volume_of(p, &m, &control)?;
            p.mri_norm_add_file_points(&mut volume, 1, None)?;
            let bytes = volume.voxels.as_deref().unwrap_or_default();
            control = Bits::of(extents(&m), bytes, |v| v != 0);
        }
        self.mask(p, &mut m, &mut control)?;
        p.put_out(format!("Erasing Border planes {BORDER}\n").as_bytes());
        let inner = extents(&m).map(|n| BORDER..n - BORDER);
        control.keep_within(&inner);
        if let Some(name) = self.o.labels.clone() {
            self.white_alone(p, &m, name.as_deref(), &mut control)?;
        } else {
            p.put_out(b"Removing surface outliers\n");
        }
        if let Some((name, range)) = self.o.check.clone() {
            self.checked(p, name.as_deref(), range, &mut control)?;
        }
        dark(p, &m, &mut control)?;
        if let Some(distance) = &mut distance
            && self.o.t2
        {
            edges(p, &mut m, distance, &mut control, self.threads)?;
        }
        drop(distance);
        let line = "smoothing bias field with sigma=%2.3f\n";
        let line = floats(line, &[self.o.sigma]);
        p.put_out(b"Building bias image\n");
        let mut passes = match super::passes::serve(self, p, &m) {
            true => Passes::new(p, &mut m, self.o.sigma, self.threads, 0)?,
            false => None,
        };
        if let Some(passes) = &mut passes
            && control.count() > 0
        {
            passes.by_points_inside(p, &mut m, &control, &line);
        } else {
            self.divide(p, &mut m, &control, &line)?;
        }
        if p.env.get("FS_LEAVE_NANS").is_none() {
            p.mri_remove_nans(&mut m);
        }
        named(p, "writing normalized volume to ", output, "\n");
        p.mri_write(&mut m, output, -1)?;
        let peak = p.vm_peak();
        let text = format!("#VMPC# {PROGRAM} VmPeak  {peak}\n{PROGRAM} done\n");
        p.put_out(text.as_bytes());
        Ok(0)
    }

    /// Each surface read, moved to the volume, and worked on.
    fn each_surface(
        &mut self,
        p: &mut Process,
        mut work: impl FnMut(&mut Process, &Job, &Surface) -> Result<(), Stop>,
    ) -> Result<(), Stop> {
        for surface in std::mem::take(&mut self.o.surfaces) {
            let Some(read) = mris_read(p, &surface.name, true)? else {
                let what = [b"could not surface ", &surface.name[..]].concat();
                return Err(failed(p, codes::NO_FILE, &what));
            };
            if surface.transform.is_some() {
                p.put_err(b"larmorx does not move a surface by a transform (-surface) yet\n");
                return Err(Stop::Exit(1));
            }
            p.put_out(b"computing distance transform\n");
            work(p, self, &read)?;
        }
        Ok(())
    }

    /// How deep the voxels lie inside the surfaces, mm: above 0 inside.
    fn distance(&mut self, p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
        let mut all: Option<Mri> = None;
        self.each_surface(p, |p, job, surface| {
            let one = interior::distance(p, surface, m, job.threads)?;
            let Some(all) = &mut all else {
                all = Some(one);
                return Ok(());
            };
            let to = super::floats_of(all).iter_mut();
            let from = one.voxels.as_deref().unwrap_or_default();
            for (a, b) in to.zip(from.as_chunks::<4>().0) {
                let [x, y] = [*a, *b].map(f32::from_le_bytes);
                let nearer = y < 0.0 && x > 0.0
                    || x > 0.0 && y > 0.0 && y < x
                    || x < 0.0 && y < 0.0 && y > x;
                if nearer {
                    *a = *b;
                }
            }
            Ok(())
        })?;
        let mut all = given(p, "a surface", all)?;
        for v in super::floats_of(&mut all) {
            *v = (f32::from_le_bytes(*v) * -1.0).to_le_bytes();
        }
        Ok(all)
    }

    /// The voxels so deep inside, or the ridges among them.
    fn inside(&self, p: &mut Process, m: &Mri, distance: &mut Mri) -> Result<Bits, Stop> {
        let least = self.o.least_distance;
        p.put_out(&doubles("min_dist = %g\n", &[least]));
        let size = extents(m);
        let deep = |m: &Mri| {
            let values = m.voxels.as_deref().unwrap_or_default().as_chunks::<4>().0;
            let bytes: Vec<u8> = values
                .iter()
                .map(|b| u8::from(f64::from(f32::from_le_bytes(*b)) >= least))
                .collect();
            Bits::of(size, &bytes, |v| v != 0)
        };
        let set = if self.o.suppress {
            p.put_out(b"computing nonmaximum suppression\n");
            let made = p.mri_non_max_suppress(distance, Dst::New, 0.0, 1)?;
            deep(&given(p, "the suppression", own(made))?)
        } else {
            let mut set = deep(distance);
            for _ in 0..self.o.erosions {
                set = set.inner(1, self.threads);
            }
            set
        };
        Ok(set)
    }

    /// `-mask_sigma`, `-mask_orig`: the points at edges, and the dark ones of another volume, out.
    fn mask(&mut self, p: &mut Process, m: &mut Mri, control: &mut Bits) -> Result<(), Stop> {
        let [sigma, most] = self.o.mask_sigma;
        if sigma > 0.0 {
            let kernel = p.mri_gaussian_1d(sigma, -1)?;
            let smooth = p.mri_convolve_gaussian(m, Dst::New, &kernel, self.threads)?;
            let mut smooth = given(p, "the smoothing", own(smooth))?;
            let mut size = like(p, &smooth, types::FLOAT, 1)?;
            p.mri_sobel(&mut smooth, None, Some(&mut size), self.threads)?;
            leave_out(p, control, &size, |v| v >= most)?;
        }
        if let Some((name, least)) = self.o.mask_original.take() {
            let read = match &name {
                Some(name) => self.reader.read_named(p, name)?,
                None => None,
            };
            let other = given(p, "-mask_orig's volume", read)?;
            leave_out(p, control, &other, |v| v < least)?;
        }
        Ok(())
    }

    /// §2.5: the points off the segmentation's white matter out.
    fn white_alone(
        &mut self,
        p: &mut Process,
        m: &Mri,
        name: Option<&[u8]>,
        control: &mut Bits,
    ) -> Result<(), Stop> {
        let shown = name.unwrap_or(b"(null)");
        let what = [b"could not load aseg from ", shown].concat();
        let mut labels = self.needed(p, name, codes::NO_FILE, &what)?;
        let (w, of) = (labels.geom.width, m.geom.width);
        p.put_out(format!("aseg read with width {w} (src width {of})\n").as_bytes());
        // (the control points are bytes)
        if extents(&labels) != extents(m) || labels.kind != types::UCHAR {
            p.put_out(b"resampling aseg...\n");
            let template = like(p, m, types::UCHAR, 1)?;
            let made = crate::regrid::onto(
                p,
                &labels,
                &template,
                sample_type::NEAREST,
                0.0,
                self.threads,
            )?;
            labels = given(p, "resampling the segmentation", made)?;
        }
        p.put_out(b"Removing non-wm voxels\n");
        let size = extents(&labels);
        let [w, h, d] = size;
        let mut row = vec![0f32; w.max(0) as usize];
        let (mut other, mut near) = (Bits::none(size), Bits::none(size));
        let from = Reading::of(p, &labels, 0)?;
        for r in 0..(h * d).max(0) {
            from.read(r as usize * row.len(), &mut row);
            for (x, &v) in row.iter().enumerate() {
                let label = v as i32;
                let at = [x as i32, r % h, r / h];
                if OTHERS.contains(&label) {
                    other.set(at);
                }
                if VENTRICLES.contains(&label) {
                    near.set(at);
                }
            }
        }
        other.join(&near.near(1));
        let before = control.count();
        control.leave_out(&other);
        let n = before - control.count();
        p.put_out(format!("{n} non wm control points removed\n").as_bytes());
        Ok(())
    }

    /// `-checknorm`: the points where another volume lies outside a range out.
    fn checked(
        &mut self,
        p: &mut Process,
        name: Option<&[u8]>,
        [least, most]: [f32; 2],
        control: &mut Bits,
    ) -> Result<(), Stop> {
        let what = [b"could not load ", name.unwrap_or(b"(null)")].concat();
        let other = self.needed(p, name, codes::NO_FILE, &what)?;
        let before = control.count();
        leave_out(p, control, &other, |v| v < least || v > most)?;
        let n = before - control.count();
        let text = format!("{n} control points removed in intensity range checking\n");
        p.put_out(text.as_bytes());
        Ok(())
    }

    /// The volume divided by the points' field, by the library's functions.
    fn divide(
        &self,
        p: &mut Process,
        m: &mut Mri,
        control: &Bits,
        smoothing: &[u8],
    ) -> Result<(), Stop> {
        let mut control = volume_of(p, m, control)?;
        let bias = p.mri_build_bias_image(m, &mut control, 0.0, self.threads)?;
        let mut bias = given(p, "the bias field", bias)?;
        if self.o.sigma > 0.0 {
            p.put_out(smoothing);
            self.smooth(p, &mut bias)?;
        }
        let [control_name, bias_name] = self.o.written.clone();
        if let Some(name) = control_name {
            named(p, "Writing control volume to ", &name, "\n");
            p.mri_write(&mut control, &name, -1)?;
        }
        if let Some(name) = bias_name {
            named(p, "Writing bias volume to ", &name, "\n");
            p.mri_write(&mut bias, &name, -1)?;
        }
        p.put_out(b"MRIapplyBiasCorrectionSameGeometry()\n");
        p.mri_apply_bias_correction(m, &mut bias, Dst::Src, TARGET)?;
        Ok(())
    }
}

/// Whether a voxel inside a surface is so deep in it exactly when all six voxels beside it are inside too: such a voxel's
/// distance is between 1.077 and 1.5 of a voxel's size or more, another's half of it.
fn within_one(m: &Mri, least: f64) -> bool {
    let size = f64::from(m.geom.xsize);
    size > 0.1 && size < 2.0 && least > 0.5 * size && least <= 1.07 * size
}

/// Bytes, 1 for the voxels of a set.
fn volume_of(p: &mut Process, m: &Mri, set: &Bits) -> Result<Mri, Stop> {
    let mut out = like(p, m, types::UCHAR, 1)?;
    let voxels = out.voxels.as_deref_mut().unwrap_or_default();
    set.places().for_each(|k| voxels[k] = 1);
    Ok(out)
}

/// The voxels of a set out where another volume's value says so.
fn leave_out(
    p: &mut Process,
    set: &mut Bits,
    m: &Mri,
    out: impl Fn(f32) -> bool,
) -> Result<(), Stop> {
    let size = set.size;
    let [w, h, d] = extents(m);
    let from = Reading::of(p, m, 0)?;
    let mut row = vec![0f32; w.max(0) as usize];
    for z in 0..d.min(size[2]) {
        for y in 0..h.min(size[1]) {
            from.read((z * h + y) as usize * row.len(), &mut row);
            for x in 0..w.min(size[0]) {
                if out(row[x as usize]) && set.has([x, y, z]) {
                    set.clear([x, y, z]);
                }
            }
        }
    }
    Ok(())
}

/// §2.8: the dark points out.
fn dark(p: &mut Process, m: &Mri, control: &mut Bits) -> Result<(), Stop> {
    let at = p.gvoxel;
    let there = (0..3).all(|k| (0..control.size[k]).contains(&at[k])) && control.has(at);
    leave_out(p, control, m, |v| v < DARK)?;
    if there && !control.has(at) {
        let [x, y, z] = at;
        let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
        let line = format!("({x}, {y}, {z}) - val %2.0f lower than threshold %2.0f - removing\n");
        p.put_out(&floats(&line, &[v, DARK]));
    }
    Ok(())
}

/// §2.7: the points of a T2-weighted volume beyond an edge.
fn edges(
    p: &mut Process,
    m: &mut Mri,
    distance: &mut Mri,
    control: &mut Bits,
    threads: usize,
) -> Result<(), Stop> {
    let _ = (m, distance, control, threads, copy, &FS_1015);
    p.put_err(b"larmorx does not remove a T2 image's outliers (-T2 -surface) yet\n");
    Err(Stop::Exit(1))
}
