// SPDX-License-Identifier: Apache-2.0
//! `-surface`: a volume (recon-all's T2 or FLAIR image) made even by the white matter inside surfaces
//! (`specs/mri_normalize.md` §3.2, §2.5, §2.7, §2.8).

use larmorx_core::defects::{FS_1015, FS_1746};
use larmorx_fs_core::io::transform::{Map, Transform};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::mul32;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::cma::{is_cortex, is_wm};
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::{Shape, columns, fours};

use super::passes::Passes;
use super::{Job, PROGRAM, TARGET, extents, failed, given, named, own};
use crate::bits::Bits;
use crate::interior;
use crate::surface_move::move_surface;
use crate::text::{doubles, floats};
use crate::voxels::{Reading, like};

/// A surface's file and the transform to it from the volume (none for `identity.nofile`).
pub(super) struct Given {
    pub name: Vec<u8>,
    pub transform: Option<Transform>,
}

/// `EDOM`.
const EDOM: i32 = 33;
/// The intensity a control point needs.
const DARK: f32 = 10.0;
/// The planes at each face of the volume that hold no control point.
const BORDER: i32 = 4;
/// §2.7: the gradient an edge needs; how far a walk goes, mm, and the most steps of one.
const EDGE: f32 = 2.5;
const FARTHEST: f64 = 10.0;
const STEPS: u32 = 10_000_000;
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
            // (FreeSurfer's copy does not know how the phase was encoded)
            Mri { pedir: None, ..src }
        };
        // (the distances serve the ridges and the edges; else the voxels so deep inside are all that is asked for)
        let mut distance = None;
        let mut control = if !self.o.suppress && !self.o.t2 && within_one(&m, self.o.least_distance)
        {
            let mut inside: Option<[Bits; 2]> = None;
            self.each_surface(p, |p, job, surface| {
                let all = interior::interior(p, surface, &m, job.threads)?;
                // (the root of a number below 0 that FreeSurfer's distances ask for)
                p.errno = EDOM;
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
        if let Some(read) = &self.o.read
            && self.o.beside == *read
        {
            if p.mode().reproduce() {
                p.note(&FS_1746, "written over");
            } else {
                p.note(&FS_1746, "left as they are");
                self.o.beside = [None, None];
            }
        }
        let quick = self.o.beside == [None, None] && super::passes::serve(self, p, &m);
        let mut passes = match quick {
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
        self.reader.remove_nans(p, &mut m);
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
            let Some(mut read) = read(p, &surface.name)? else {
                let what = [b"could not surface ", &surface.name[..]].concat();
                return Err(failed(p, codes::NO_FILE, &what));
            };
            if let Some(mut to) = surface.transform {
                // (its inverse is made and not used; a morph's would show nothing)
                if let Map::Array(_) = to.map {
                    p.transform_invert(&mut to, None)?;
                }
                move_surface(p, &mut read, &mut to)?;
                // (vertices moved onto each other have no normal: the measures that follow move them again)
                let mut shape = Shape::new(read.mesh.clone(), fours(&read.position), self.threads);
                shape.measure(p)?;
                read.position = columns(&shape.at);
            }
            p.put_out(b"computing distance transform\n");
            work(p, self, &read)?;
        }
        Ok(())
    }

    /// §2.4, `-interior`: the control points of the white matter inside two surfaces, away from them: all of them, or
    /// with a segmentation those of its white matter and cortex whose intensity is near the target.
    pub(super) fn add_interiors(
        &self,
        p: &mut Process,
        m: &Mri,
        control: &mut Mri,
        labels: Option<&Mri>,
    ) -> Result<(), Stop> {
        let names = self.o.interior.clone().unwrap_or_default();
        let mut core = Bits::none(extents(control));
        for name in names {
            let Some(read) = read(p, &name)? else {
                let what = b"could not read white matter surface from ";
                let what = [&what[..], &name, b"\n"].concat();
                return Err(failed(p, codes::NO_FILE, &what));
            };
            core.join(&interior::interior(p, &read, control, self.threads)?);
        }
        let more = p.nint(1.0 / f64::from(control.geom.xsize)) - 1;
        for _ in 0..=more.max(0) {
            core = core.inner(1, self.threads);
        }
        let [least, most] = [TARGET - self.o.below * 1.25, TARGET + self.o.above];
        let [w, h, d] = extents(control);
        for z in 0..d {
            for y in 0..h {
                for x in (0..w).filter(|&x| core.has([x, y, z])) {
                    if let Some(labels) = labels {
                        let label = f64::from(p.mri_get_vox_val(labels, x, y, z, 0, 0)?);
                        let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
                        let near = (least..=most).contains(&v);
                        if !(is_wm(label) || is_cortex(label)) || !near {
                            continue;
                        }
                    }
                    p.mri_set_vox_val(control, x, y, z, 0, 1.0, 0)?;
                }
            }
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
            *v = mul32(f32::from_le_bytes(*v), -1.0).to_le_bytes();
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
                .map(|b| u8::from(f32::from_le_bytes(*b) >= least as f32))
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
            let smooth = p.mri_gaussian_smooth(m, sigma.into(), 1, Dst::New, self.threads)?;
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
            if extents(&other) == extents(m) {
                leave_out(p, control, &other, |v| v < least)?;
            } else {
                // (a mask on another grid: each point asks the voxel it lies in)
                let made = p.mri_binarize(&mut { other }, Dst::New, least, 0.0, 1.0)?;
                let mut other = given(p, "-mask_orig's volume", own(made))?;
                let mut volume = volume_of(p, m, control)?;
                p.mri_mask(&mut volume, &mut other, Dst::Src, 0, 0.0)?;
                let bytes = volume.voxels.as_deref().unwrap_or_default();
                *control = Bits::of(extents(m), bytes, |v| v != 0);
            }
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
        let before = control.count();
        control.leave_out(&other);
        let n = before - control.count();
        // (the points beside a ventricle go too, and are not counted)
        control.leave_out(&near.near(1));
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
        let [control_name, bias_name] = self.o.beside.clone();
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

/// `MRISread`. (The licence, whose check clears `errno`, was looked at when the volume was read.)
fn read(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
    const CHECKED: &[u8] = b"SURFER_SIDEDOOR";
    let before = p.env.get_bytes(CHECKED).map(<[u8]>::to_vec);
    p.env.set(CHECKED, b"1");
    let read = mris_read(p, name, true);
    match before {
        Some(v) => p.env.set(CHECKED, &v),
        None => p.env.remove(CHECKED),
    }
    read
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

/// A volume's Sobel gradient (three frames) and its size.
fn gradient(p: &mut Process, m: &mut Mri, threads: usize) -> Result<[Mri; 2], Stop> {
    let mut size = like(p, m, types::FLOAT, 1)?;
    let made = p.mri_sobel(m, None, Some(&mut size), threads)?;
    Ok([given(p, "a gradient", made)?, size])
}

/// §2.7: the points of a T2-weighted volume from which the way deeper into the surface meets an edge.
fn edges(
    p: &mut Process,
    m: &mut Mri,
    distance: &mut Mri,
    control: &mut Bits,
    threads: usize,
) -> Result<(), Stop> {
    let [mut slope, mut size] = gradient(p, m, threads)?;
    let [mut inwards, _] = gradient(p, distance, threads)?;
    let ridges = p.mri_non_max_suppress(distance, Dst::New, 0.0, 1)?;
    let ridges = given(p, "the ridges", own(ridges))?;
    p.mri_write(&mut inwards, b"dg.mgz", -1)?;
    p.mri_write(&mut slope, b"g.mgz", -1)?;
    p.mri_write(&mut size, b"m.mgz", -1)?;
    let edges = p.mri_non_max_suppress(&mut size, Dst::New, EDGE, 1)?;
    let mut edges = given(p, "the edges", own(edges))?;
    drop(size);
    p.mri_write(&mut edges, b"nm1.mgz", -1)?;
    let count = edges.vox_per_vol as usize;
    let at = |m: &Mri, k: usize| {
        let b = m.voxels.as_deref().unwrap_or_default().as_chunks::<4>().0;
        f32::from_le_bytes(b[k])
    };
    let three = |m: &Mri, k: usize| [0, 1, 2].map(|f| at(m, k + f * count));
    for (k, v) in super::floats_of(&mut edges).iter_mut().enumerate() {
        if f32::from_le_bytes(*v).abs() < f32::EPSILON {
            continue;
        }
        let [a, b] = [&slope, &inwards].map(|m| three(m, k));
        if a[0] * b[0] + a[1] * b[1] + a[2] * b[2] > 0.0 {
            *v = [0; 4];
        }
    }
    drop(slope);
    p.mri_write(&mut edges, b"nm2.mgz", -1)?;
    let mut volume = volume_of(p, m, control)?;
    p.mri_write(&mut volume, b"c1.mgz", -1)?;
    let [w, h, _] = extents(m);
    let step = f64::from(m.geom.xsize) / 2.0;
    let place = |q: [i32; 3]| ((q[2] * h + q[1]) * w + q[0]) as usize;
    let inside = |q: [i32; 3]| (0..3).all(|k| (0..extents(m)[k]).contains(&q[k]));
    let points: Vec<usize> = control.places().collect();
    for k in points {
        let k = k as i32;
        let start = [k % w, k / w % h, k / w / h];
        let first = three(&inwards, place(start));
        let mut at_point = start.map(|v| v as f32);
        let (mut q, mut walked, mut steps) = (start, 0.0, 0);
        while walked <= FARTHEST {
            walked += step;
            steps += 1;
            if steps == STEPS {
                p.note(&FS_1015, "an error");
                let [x, y, z] = start;
                let text = format!(
                    "remove_surface_outliers_T2: the walk from control point ({x}, {y}, {z}) along the distance gradient does not end (voxel size %g)\n"
                );
                p.put_err(&floats(&text, &[m.geom.xsize]));
                return Err(Stop::Exit(1));
            }
            let g = three(&inwards, place(q));
            let length = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
            if length.abs() < f32::EPSILON {
                break;
            }
            let g = g.map(|v| v / length);
            at_point = [0, 1, 2].map(|k| at_point[k] + g[k] * 0.5);
            q = at_point.map(|v| p.nint(f64::from(v)));
            if !inside(q) {
                break;
            }
            if at(&edges, place(q)) > 0.0 {
                control.clear(start);
                break;
            }
            let along = first[0] * g[0] + first[1] * g[1] + first[2] * g[2];
            if along <= 0.0 || at(&ridges, place(q)) > 0.0 {
                break;
            }
        }
    }
    let mut volume = volume_of(p, m, control)?;
    p.mri_write(&mut volume, b"c2.mgz", -1)?;
    Ok(())
}
