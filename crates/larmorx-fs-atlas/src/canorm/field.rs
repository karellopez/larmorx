// SPDX-License-Identifier: Apache-2.0
//! The field that puts control points at their tissue's intensity, and the head times it: from a
//! segmentation's white matter (`specs/mri_ca_normalize.md` §5) and from the atlas's control points
//! (§10). The field is of whole thousandths, as FreeSurfer keeps it, so its steps are in 16-bit numbers.

use larmorx_core::defects::{FS_338, FS_1466, FS_1475, FS_1476};
use larmorx_fs_core::Process;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use rayon::prelude::*;

use super::cli::{Name, WHITE, crash};
use super::points::{Head, Points};
use super::space::{Space, nint};
use crate::em::cli::f;
use crate::em::intensity;
use crate::em::program::{End, file_name, line};
use crate::gca::Atlas;
use crate::mgh::Place;

/// The field's value where nothing changes.
const ONE: i16 = 1000;
/// The structures whose classes give a control point of a file its intensity.
const EVEN: [u16; 14] = [2, 41, 186, 187, 251, 252, 253, 254, 255, 28, 60, 7, 46, 16];
/// The labels a segmentation's control points may lie in.
const SEGMENTED: [i32; 7] = [2, 41, 7, 46, 16, 28, 60];

fn whole(v: VolOut, or: Mri) -> Mri {
    match v {
        VolOut::New(m) => m,
        _ => or,
    }
}

/// `C`'s `(short) nint(b)`.
fn short(p: &mut Process, b: f32) -> i16 {
    p.nint(f64::from(b)) as i16
}

/// Control points and the field's value at each.
struct Control {
    bias: Vec<i16>,
    marked: Vec<u8>,
}

impl Control {
    fn new(voxels: usize) -> Control {
        Control {
            bias: vec![ONE; voxels],
            marked: vec![0; voxels],
        }
    }

    /// The field's mean over the control points, and the points further from it than `far` deviations
    /// left out.
    fn leave_outliers(&mut self, p: &mut Process, far: f64) {
        let of = |o: usize| f64::from(self.bias[o]);
        let at: Vec<usize> = (0..self.marked.len())
            .filter(|&o| self.marked[o] != 0)
            .collect();
        if at.is_empty() {
            line(p, "0 of 0 control points discarded");
            return;
        }
        let n = at.len() as f64;
        let mean = at.iter().map(|&o| of(o)).sum::<f64>() / n;
        let squares: f64 = at
            .iter()
            .map(|&o| f64::from(self.bias[o] as f32 * self.bias[o] as f32))
            .sum();
        let deviation = (squares / n - mean * mean).sqrt();
        line(
            p,
            format!(
                "bias field = {} +- {}",
                f("%2.3f", mean / 1000.0),
                f("%2.3f", deviation / 1000.0)
            ),
        );
        let mut left = 0;
        for &o in &at {
            if (f64::from(self.bias[o]) - mean).abs() > far * deviation {
                (self.bias[o], self.marked[o]) = (ONE, 0);
                left += 1;
            }
        }
        line(
            p,
            format!("{left} of {} control points discarded", at.len()),
        );
    }

    /// The two as volumes on the grid of `like`.
    fn volumes(self, p: &mut Process, like: &Mri) -> Result<(Mri, Mri), End> {
        let g = &like.geom;
        let mut one = |kind: i32, voxels: Vec<u8>| -> Result<Mri, End> {
            let mut m = p.mri_alloc(g.width, g.height, g.depth, kind, 1, true)?;
            p.mri_copy_header(like, Some(&mut m))?;
            m.voxels = Some(voxels);
            Ok(m)
        };
        let bias = one(
            types::SHORT,
            self.bias.iter().flat_map(|v| v.to_le_bytes()).collect(),
        )?;
        let marked = one(types::UCHAR, self.marked)?;
        Ok((bias, marked))
    }
}

/// `v` smoothed by a Gaussian of `sigma` voxels.
fn gaussian(p: &mut Process, mut v: Mri, sigma: f32) -> Result<Mri, End> {
    let kernel = p.mri_gaussian_1d(sigma, 100)?;
    let threads = rayon::current_num_threads();
    let out = p.mri_convolve_gaussian(&mut v, Dst::New, &kernel, threads)?;
    Ok(whole(out, v))
}

/// The field between the control points: each voxel the nearest ones', smoothed on every second voxel.
fn spread(p: &mut Process, control: Control, like: &Mri) -> Result<Mri, End> {
    let (mut bias, mut marked) = control.volumes(p, like)?;
    let threads = rayon::current_num_threads();
    let filled = p.mri_voronoi_diagram(&mut bias, &mut marked, Dst::Src, threads)?;
    let mut bias = whole(filled, bias);
    let small = p.mri_downsample2(&mut bias, Dst::New)?;
    let small = whole(small, bias);
    let mut smooth = gaussian(p, small, 16.0)?;
    let large = p.mri_upsample2(&mut smooth, Dst::New)?;
    Ok(whole(large, smooth))
}

fn extent(m: &Mri) -> [usize; 3] {
    [m.geom.width, m.geom.height, m.geom.depth].map(|v| v.max(0) as usize)
}

/// A frame normalised so that the voxels of a mask are white matter (§5): what its volume's type holds of it.
pub fn from_mask(
    p: &mut Process,
    head: &Mri,
    frame: &[f32],
    mask: &[bool],
    out: &mut Vec<u8>,
) -> Result<(), End> {
    let dims = extent(head);
    let mut control = Control::new(frame.len());
    for o in (0..frame.len()).filter(|&o| mask[o]) {
        control.marked[o] = 1;
        control.bias[o] = short(p, (110_000.0 / f64::from(frame[o])) as f32);
    }
    control.leave_outliers(p, 2.0);
    let field = spread(p, control, head)?;
    let field = gaussian(p, field, 2.0)?;
    let wide = extent(&field);
    let field = intensity::values(&field);
    if wide != dims {
        p.note(
            &FS_1475,
            "a segmentation's field of odd extent: its nearest voxel past its end",
        );
    }
    let outside = p.mode().reproduce().then_some(f32::from(ONE));
    if !matches!(
        head.kind,
        types::UCHAR | types::SHORT | types::USHRT | types::FLOAT
    ) {
        p.errno = 0;
        let text = format!("GCAnormalizeSamples: unsupported input type {}", head.kind);
        p.error_printf(codes::UNSUPPORTED, text.as_bytes());
        p.note(
            &FS_1476,
            "a volume of a type that a segmentation cannot normalise ends with an error",
        );
        if p.mode().reproduce() {
            return Err(crash());
        }
        p.flush();
        let text = [
            p.progname.as_slice(),
            format!(
                ": a volume of type {} cannot be normalized from a segmentation\n",
                head.kind
            )
            .as_bytes(),
        ]
        .concat();
        p.put_err(&text);
        return Err(End::Status(1));
    }
    let slices: Vec<Vec<u8>> = (0..dims[2])
        .into_par_iter()
        .map(|z| {
            let mut out = Vec::with_capacity(dims[0] * dims[1] * head.bytes_per_vox as usize);
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let at = [x, y, z];
                    let past = (0..3).any(|a| at[a] >= wide[a]);
                    let b = match outside {
                        Some(v) if past => v,
                        _ => {
                            let at = [0, 1, 2].map(|a| at[a].min(wide[a].max(1) - 1));
                            field[(at[2] * wide[1] + at[1]) * wide[0] + at[0]]
                        }
                    } / 1000.0;
                    let v = f64::from(frame[(z * dims[1] + y) * dims[0] + x]) * f64::from(b);
                    match head.kind {
                        types::UCHAR => out.push((v.clamp(0.0, 255.0) + 0.5) as u8),
                        types::FLOAT => out.extend_from_slice(&(v as f32).to_le_bytes()),
                        _ => {
                            let n = if v >= 0.0 { v + 0.5 } else { v - 0.5 } as i32;
                            out.extend_from_slice(&(n as i16).to_le_bytes());
                        }
                    }
                }
            }
            out
        })
        .collect();
    out.extend(slices.into_iter().flatten());
    Ok(())
}

/// The head normalised so that a segmentation's white matter is as bright as it should be (§5).
pub fn from_segmentation(p: &mut Process, head: &Mri, seg: &Mri) -> Result<Mri, End> {
    let labels = intensity::values(seg);
    let dims = extent(head);
    let g = &seg.geom;
    let mut both = vec![0u8; labels.len()];
    for label in [2.0f32, 41.0] {
        let mut one = p.mri_alloc(g.width, g.height, g.depth, types::UCHAR, 1, true)?;
        one.voxels = Some(labels.iter().map(|&l| u8::from(l == label)).collect());
        for _ in 0..2 {
            let v = p.mri_erode(&mut one, Dst::New)?;
            one = whole(v, one);
        }
        for (b, o) in both.iter_mut().zip(one.voxels.iter().flatten()) {
            *b += o;
        }
    }
    // (of the segmentation's type, which decides how the control points' search reads it: FS-587)
    let mut mask = p.mri_alloc(g.width, g.height, g.depth, seg.kind, 1, true)?;
    p.mri_copy_header(seg, Some(&mut mask))?;
    mask.nframes = 1;
    let mut stored = Vec::with_capacity(both.len() * mask.bytes_per_vox as usize);
    for v in both {
        intensity::store(&mut stored, f32::from(v), seg.kind);
    }
    mask.voxels = Some(stored);
    let opened = p.mri_open(&mut mask, Dst::New)?;
    let mut opened = whole(opened, mask.clone());
    p.mri_open(&mut mask, Dst::Src)?;
    if opened.voxels != mask.voxels {
        p.note(
            &FS_338,
            "the segmentation's white matter opened (FreeSurfer keeps what lies outside the eroded voxels' box)",
        );
        if !p.mode().reproduce() {
            std::mem::swap(&mut opened, &mut mask);
        }
    }
    drop(opened);
    let frames = intensity::frames(head);
    let marked =
        |m: &Mri| -> Vec<bool> { intensity::values(m).iter().map(|&v| v >= 1.0).collect() };
    let mut out = p.mri_alloc_sequence(
        head.geom.width,
        head.geom.height,
        head.geom.depth,
        head.kind,
        head.nframes,
    )?;
    p.mri_copy_header(head, Some(&mut out))?;
    let mut bytes = Vec::new();
    let from = marked(&mask);
    for frame in &frames {
        from_mask(p, head, frame, &from, &mut bytes)?;
    }
    out.voxels = Some(bytes);
    let threads = rayon::current_num_threads();
    p.mri_norm_gently_find_points(
        &mut out,
        WHITE as f32,
        20.0,
        10.0,
        Some(&mut mask),
        None,
        threads,
    )?;
    let mut from = marked(&mask);
    let values = intensity::values(&mask);
    for (o, m) in from.iter_mut().enumerate() {
        *m &= nint(values[o]) == 0 || SEGMENTED.contains(&(labels[o] as i32));
    }
    debug_assert_eq!(from.len(), dims.iter().product::<usize>());
    let frames = intensity::frames(&out);
    let mut bytes = Vec::new();
    for frame in &frames {
        from_mask(p, head, frame, &from, &mut bytes)?;
    }
    out.voxels = Some(bytes);
    Ok(out)
}

/// How a pass's control points become a field.
pub struct How<'a> {
    /// The file of control points, and whether they are the only ones.
    pub points: Option<&'a Name>,
    pub only: bool,
    pub sigma: f64,
    pub place: &'a Place,
}

/// The head normalised so that every control point has its class's mean (§10).
pub fn from_points(
    p: &mut Process,
    how: &How<'_>,
    (atlas, space): (&Atlas, &Space),
    points: &mut Points,
    volume: &mut Mri,
    head: &Head,
) -> Result<(), End> {
    let dims = head.dims;
    let inputs = atlas.ninputs;
    let mut bytes = Vec::with_capacity(volume.voxels.as_ref().map_or(0, Vec::len));
    for (r, frame) in head.frames.iter().enumerate() {
        let mut control = Control::new(frame.len());
        let mut by_hand = 0;
        if let Some(name) = how.points {
            let Some(name) = name else {
                return Err(crash());
            };
            let g = &volume.geom;
            let mut marks = p.mri_alloc(g.width, g.height, g.depth, types::UCHAR, 1, true)?;
            p.mri_copy_header(volume, Some(&mut marks))?;
            // (their values are asked of the empty control volume)
            p.mri_3d_use_file_points(&mut marks, &file_name(name, how.place))?;
            by_hand = p.mri_norm_add_file_points(&mut marks, 1, None)?;
            control.marked = marks.voxels.unwrap_or_default();
            for o in (0..frame.len()).filter(|&o| control.marked[o] != 0) {
                let v = f64::from(frame[o]);
                if how.only {
                    control.bias[o] = short(p, (110_000.0 / v) as f32);
                    continue;
                }
                let at = [o % dims[0], o / dims[0] % dims[1], o / dims[0] / dims[1]];
                let Some(mean) = likeliest_mean(atlas, space, at, r) else {
                    continue;
                };
                let b = (1000.0 * (f64::from(mean) / nonzero(v))) as f32;
                control.bias[o] = short(p, b.clamp(750.0, 1250.0));
            }
        }
        for i in 0..points.len() {
            let Some(o) = head.offset(points.voxel[i]) else {
                continue;
            };
            if matches!(points.label[i], 29 | 61) {
                points.label[i] = 0;
            }
            if points.label[i] <= 0 {
                control.marked[o] = 0;
                continue;
            }
            let mean = f64::from(points.mean[i * inputs + r]);
            let b = (1000.0 * (mean / nonzero(f64::from(frame[o])))) as f32;
            (control.marked[o], control.bias[o]) = (1, short(p, b));
        }
        control.leave_outliers(p, 4.0);
        let field = if by_hand == 0 {
            let field = spread(p, control, volume)?;
            let field = padded(p, field, volume)?;
            gaussian(p, field, 2.0)?
        } else {
            let (mut bias, mut marked) = control.volumes(p, volume)?;
            let threads = rayon::current_num_threads();
            let filled = p.mri_voronoi_diagram(&mut bias, &mut marked, Dst::Src, threads)?;
            let mut bias = whole(filled, bias);
            let soap = p.mri_soap_bubble(&mut bias, &mut marked, Dst::Src, 10, -1.0, threads)?;
            let bias = whole(soap, bias);
            gaussian(p, bias, how.sigma as f32)?
        };
        times(frame, &field, volume.kind, &mut bytes);
    }
    volume.voxels = Some(bytes);
    Ok(())
}

/// 1 for a value of 0.
fn nonzero(v: f64) -> f64 {
    if v.abs() < f64::from(f32::EPSILON) {
        1.0
    } else {
        v
    }
}

/// A field on the head's grid (one of odd extent is a voxel short).
fn padded(p: &mut Process, field: Mri, like: &Mri) -> Result<Mri, End> {
    let (from, to) = (extent(&field), extent(like));
    if from == to {
        return Ok(field);
    }
    p.note(
        &FS_1466,
        "a volume of odd extent: the field's last plane repeated",
    );
    let reproduce = p.mode().reproduce();
    let old = field.voxels.as_deref().unwrap_or(&[]);
    let mut out = p.mri_alloc(
        like.geom.width,
        like.geom.height,
        like.geom.depth,
        types::SHORT,
        1,
        true,
    )?;
    p.mri_copy_header(like, Some(&mut out))?;
    let mut bytes = Vec::with_capacity(2 * to.iter().product::<usize>());
    for z in 0..to[2] {
        for y in 0..to[1] {
            for x in 0..to[0] {
                let at = [x, y, z];
                if reproduce && (0..3).any(|a| at[a] >= from[a]) {
                    bytes.extend_from_slice(&[0, 0]);
                    continue;
                }
                let at = [0, 1, 2].map(|a| at[a].min(from[a].max(1) - 1));
                let o = 2 * ((at[2] * from[1] + at[1]) * from[0] + at[0]);
                bytes.extend_from_slice(&old[o..o + 2]);
            }
        }
    }
    out.voxels = Some(bytes);
    Ok(out)
}

/// A frame times the field, in the volume's type.
fn times(frame: &[f32], field: &Mri, kind: i32, out: &mut Vec<u8>) {
    let field = field.voxels.as_deref().unwrap_or(&[]);
    let bytes = kind == types::UCHAR;
    for (&v, b) in frame.iter().zip(field.chunks_exact(2)) {
        let b = f32::from(i16::from_le_bytes([b[0], b[1]])) / 1000.0;
        let mut v = f64::from(v) * f64::from(b);
        if bytes {
            v = v.clamp(0.0, 255.0);
        }
        let v = v as f32;
        match kind {
            types::UCHAR => out.push(nint(v) as u8),
            types::SHORT => out.extend_from_slice(
                &(nint(v.clamp(f32::from(i16::MIN), f32::from(i16::MAX))) as i16).to_le_bytes(),
            ),
            types::USHRT => out
                .extend_from_slice(&(nint(v.clamp(0.0, f32::from(u16::MAX))) as u16).to_le_bytes()),
            types::INT => out.extend_from_slice(&nint(v).to_le_bytes()),
            _ => out.extend_from_slice(&v.to_le_bytes()),
        }
    }
}

/// The mean of the class whose label is the most frequent at a voxel, among those of even tissue.
fn likeliest_mean(atlas: &Atlas, space: &Space, at: [usize; 3], r: usize) -> Option<f32> {
    let near = space.near(at);
    if near.outside {
        return None;
    }
    let node = space.node(near.point);
    let point = atlas.prior_index(near.point[0], near.point[1], near.point[2]);
    let (mut best, mut mean) = (0f32, None);
    for c in atlas.class_start[node] as usize..atlas.class_start[node + 1] as usize {
        let label = atlas.class_label[c];
        if !EVEN.contains(&label) {
            continue;
        }
        let prior = atlas.prior_weight(point, label);
        if prior >= best {
            (best, mean) = (prior, Some(atlas.class_mean[c * atlas.ninputs + r]));
        }
    }
    mean
}
