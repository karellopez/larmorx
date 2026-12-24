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
use super::spread::{Control, Past, Region, Smooth};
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

/// The field's mean over the control points, and the points further from it than `far` deviations left out.
fn leave_outliers(p: &mut Process, control: &mut Control, far: f64) {
    let at = control.marked();
    if at.is_empty() {
        line(p, "0 of 0 control points discarded");
        return;
    }
    let n = at.len() as f64;
    let mean = at.iter().map(|v| f64::from(v.1)).sum::<f64>() / n;
    let squares: f64 = at
        .iter()
        .map(|v| f64::from(f32::from(v.1) * f32::from(v.1)))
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
    for &(o, v) in &at {
        if (f64::from(v) - mean).abs() > far * deviation {
            control.unmark(o);
            left += 1;
        }
    }
    line(
        p,
        format!("{left} of {} control points discarded", at.len()),
    );
}

/// The control points as FreeSurfer's two volumes on the grid of `like`: the field (1000 without a point) and
/// where the points are.
fn volumes(p: &mut Process, control: &Control, like: &Mri) -> Result<(Mri, Mri), End> {
    let g = &like.geom;
    let voxels = extent(like).iter().product();
    let (mut bias, mut marked) = (vec![ONE; voxels], vec![0u8; voxels]);
    for (o, v) in control.marked() {
        (bias[o], marked[o]) = (v, 1);
    }
    let mut one = |kind: i32, voxels: Vec<u8>| -> Result<Mri, End> {
        let mut m = p.mri_alloc(g.width, g.height, g.depth, kind, 1, true)?;
        p.mri_copy_header(like, Some(&mut m))?;
        m.voxels = Some(voxels);
        Ok(m)
    };
    let bias = one(
        types::SHORT,
        bias.iter().flat_map(|v| v.to_le_bytes()).collect(),
    )?;
    Ok((bias, one(types::UCHAR, marked)?))
}

/// The weights of a Gaussian of `sigma` voxels.
fn weights(p: &mut Process, sigma: f32) -> Result<Vec<f32>, End> {
    let kernel = p.mri_gaussian_1d(sigma, 100)?;
    Ok(intensity::values(&kernel))
}

fn extent(m: &Mri) -> [usize; 3] {
    [m.geom.width, m.geom.height, m.geom.depth].map(|v| v.max(0) as usize)
}

/// The box of the voxels that are not 0: no others change.
fn filled(frame: &[f32], [w, h, _]: [usize; 3]) -> Region {
    let none = ([usize::MAX; 3], [0; 3]);
    let join = |a: ([usize; 3], [usize; 3]), b: ([usize; 3], [usize; 3])| {
        (
            [0, 1, 2].map(|k| a.0[k].min(b.0[k])),
            [0, 1, 2].map(|k| a.1[k].max(b.1[k])),
        )
    };
    let (lo, hi) = frame
        .par_chunks((w * h).max(1))
        .enumerate()
        .map(|(z, slice)| {
            let mut all = none;
            for (y, row) in slice.chunks(w).enumerate() {
                let some = |v: &f32| *v != 0.0;
                if let (Some(a), Some(b)) = (row.iter().position(some), row.iter().rposition(some))
                {
                    all = join(all, ([a, y, z], [b + 1, y + 1, z + 1]));
                }
            }
            all
        })
        .reduce(|| none, join);
    if lo[0] == usize::MAX {
        return Region {
            from: [0; 3],
            size: [0; 3],
        };
    }
    Region {
        from: lo,
        size: [0, 1, 2].map(|k| hi[k] - lo[k]),
    }
}

/// The part of a frame the field is needed for: its voxels that are not 0; all of them where a real number of 0 can
/// change its sign.
fn needed(frame: &[f32], dims: [usize; 3], kind: i32, control: &Control) -> Region {
    if kind == types::FLOAT && control.marked().iter().any(|v| v.1 < 0) {
        return Region {
            from: [0; 3],
            size: dims,
        };
    }
    filled(frame, dims)
}

/// Each voxel of a frame in a box made anew from its value and the field there.
fn times(
    frame: &mut [f32],
    [w, h, _]: [usize; 3],
    field: &Smooth,
    make: impl Fn(f32, f32) -> f32 + Sync,
) {
    let (from, size) = (field.at.from, field.at.size);
    if field.at.is_empty() {
        return;
    }
    frame
        .par_chunks_mut(w * h)
        .skip(from[2])
        .zip(field.v.par_chunks(size[0] * size[1]))
        .for_each(|(slice, field)| {
            for (y, field) in field.chunks(size[0]).enumerate() {
                let row = &mut slice[(from[1] + y) * w + from[0]..][..size[0]];
                for (v, &b) in row.iter_mut().zip(field) {
                    *v = make(*v, f32::from(b) / 1000.0);
                }
            }
        });
}

/// A frame normalised so that the voxels of a mask are white matter (§5), as its volume's type holds it.
fn from_mask(
    p: &mut Process,
    head: &Mri,
    frame: &mut [f32],
    mask: &[bool],
    control: &mut Control,
) -> Result<(), End> {
    let dims = extent(head);
    control.clear();
    for o in (0..frame.len()).filter(|&o| mask[o]) {
        control.mark(o, short(p, (110_000.0 / f64::from(frame[o])) as f32));
    }
    leave_outliers(p, control, 2.0);
    let kernels = (weights(p, 16.0)?, weights(p, 2.0)?);
    if !matches!(
        head.kind,
        types::UCHAR | types::SHORT | types::USHRT | types::FLOAT
    ) {
        p.errno = 0;
        p.flush();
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
    // (the field is a voxel short on an axis of odd extent)
    let grid = dims.map(|n| n / 2 * 2);
    let kind = head.kind;
    let make = move |v: f32, b: f32| {
        let v = f64::from(v) * f64::from(b);
        let nint = |v: f64| (if v >= 0.0 { v + 0.5 } else { v - 0.5 }) as i32;
        match kind {
            types::UCHAR => nint(v.clamp(0.0, 255.0)) as f32,
            types::SHORT => f32::from(nint(v) as i16),
            types::USHRT => f32::from(nint(v) as u16),
            _ => v as f32,
        }
    };
    let at = needed(frame, dims, kind, control);
    if grid == dims {
        let field = control.smoothed(at, (&kernels.0, &kernels.1), (dims, Past::Repeated));
        times(frame, dims, &field, make);
        return Ok(());
    }
    p.note(
        &FS_1475,
        "a segmentation's field of odd extent: its nearest voxel past its end",
    );
    if p.mode().reproduce() && (grid[1] != dims[1] || grid[2] != dims[2]) {
        return Err(crash());
    }
    let all = Region {
        from: [0; 3],
        size: grid,
    };
    let field = control.smoothed(all, (&kernels.0, &kernels.1), (grid, Past::Repeated));
    let ([w, h, _], reproduce) = (dims, p.mode().reproduce());
    for (o, v) in frame.iter_mut().enumerate() {
        let u = [o % w, o / w % h, o / w / h];
        let b = if all.is_empty() {
            0.0
        } else if reproduce {
            // (past a row's end the next row's first voxel, as the field lies in memory)
            let at = (u[2] * grid[1] + u[1]) * grid[0] + u[0];
            f32::from(field.v.get(at).copied().unwrap_or(0))
        } else {
            let u = [0, 1, 2].map(|a| u[a].min(grid[a] - 1));
            f32::from(field.v[(u[2] * grid[1] + u[1]) * grid[0] + u[0]])
        };
        *v = make(*v, b / 1000.0);
    }
    Ok(())
}

/// The head normalised so that a segmentation's white matter is as bright as it should be (§5).
pub fn from_segmentation(
    p: &mut Process,
    head: &Mri,
    frames: &mut Vec<Vec<f32>>,
    seg: &Mri,
) -> Result<(), End> {
    let labels = intensity::values(seg);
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
    let marked =
        |m: &Mri| -> Vec<bool> { intensity::values(m).iter().map(|&v| v >= 1.0).collect() };
    let mut control = Control::new(extent(head));
    let from = marked(&mask);
    let mut first = frames.clone();
    for frame in &mut first {
        from_mask(p, head, frame, &from, &mut control)?;
    }
    let mut out = head.clone();
    out.voxels = Some(stored_as(&first, head.kind));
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
    drop(out);
    let mut from = marked(&mask);
    let values = intensity::values(&mask);
    for (o, m) in from.iter_mut().enumerate() {
        *m &= nint(values[o]) == 0 || SEGMENTED.contains(&(labels[o] as i32));
    }
    for frame in &mut first {
        from_mask(p, head, frame, &from, &mut control)?;
    }
    *frames = first;
    Ok(())
}

/// Frames as a volume of the type `kind` holds them.
pub fn stored_as(frames: &[Vec<f32>], kind: i32) -> Vec<u8> {
    let mut out = Vec::new();
    for v in frames.iter().flatten() {
        intensity::store(&mut out, *v, kind);
    }
    out
}

/// How a pass's control points become a field.
pub struct How<'a> {
    /// The file of control points, and whether they are the only ones.
    pub points: Option<&'a Name>,
    pub only: bool,
    pub sigma: f64,
    pub place: &'a Place,
}

/// The head normalised so that every control point has its class's mean (§10). `like`: the volume whose frames
/// the head holds.
pub fn from_points(
    p: &mut Process,
    how: &How<'_>,
    (atlas, space): (&Atlas, &Space),
    points: &mut Points,
    like: &Mri,
    head: &mut Head,
    control: &mut Control,
) -> Result<(), End> {
    let dims = head.dims;
    let inputs = atlas.ninputs;
    let mut marks = crate::diag::Marks::new("LARMORX_CANORM_TIMES");
    for r in 0..head.frames.len() {
        control.clear();
        let mut by_hand = 0;
        if let Some(name) = how.points {
            let Some(name) = name else {
                return Err(crash());
            };
            let g = &like.geom;
            let mut marks = p.mri_alloc(g.width, g.height, g.depth, types::UCHAR, 1, true)?;
            p.mri_copy_header(like, Some(&mut marks))?;
            // (their values are asked of the empty control volume)
            p.mri_3d_use_file_points(&mut marks, &file_name(name, how.place))?;
            by_hand = p.mri_norm_add_file_points(&mut marks, 1, None)?;
            let marks = marks.voxels.unwrap_or_default();
            for o in (0..marks.len()).filter(|&o| marks[o] != 0) {
                let v = f64::from(head.frames[r][o]);
                if how.only {
                    control.mark(o, short(p, (110_000.0 / v) as f32));
                    continue;
                }
                let at = [o % dims[0], o / dims[0] % dims[1], o / dims[0] / dims[1]];
                let b = likeliest_mean(atlas, space, at, r).map_or(f32::from(ONE), |mean| {
                    ((1000.0 * (f64::from(mean) / nonzero(v))) as f32).clamp(750.0, 1250.0)
                });
                control.mark(o, short(p, b));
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
                control.unmark(o);
                continue;
            }
            let mean = f64::from(points.mean[i * inputs + r]);
            let b = (1000.0 * (mean / nonzero(f64::from(head.frames[r][o])))) as f32;
            control.mark(o, short(p, b));
        }
        leave_outliers(p, control, 4.0);
        marks.mark("  the points marked");
        let at = needed(&head.frames[r], dims, like.kind, control);
        let field = if by_hand == 0 {
            let past = if dims.iter().any(|n| n % 2 != 0) {
                p.note(
                    &FS_1466,
                    "a volume of odd extent: the field's last plane repeated",
                );
                if p.mode().reproduce() {
                    Past::Zero
                } else {
                    Past::Repeated
                }
            } else {
                Past::Repeated
            };
            let (wide, narrow) = (weights(p, 16.0)?, weights(p, 2.0)?);
            control.smoothed(at, (&wide, &narrow), (dims, past))
        } else {
            let (mut bias, mut marked) = volumes(p, control, like)?;
            let threads = rayon::current_num_threads();
            let filled = p.mri_voronoi_diagram(&mut bias, &mut marked, Dst::Src, threads)?;
            let mut bias = whole(filled, bias);
            let soap = p.mri_soap_bubble(&mut bias, &mut marked, Dst::Src, 10, -1.0, threads)?;
            let mut bias = whole(soap, bias);
            let kernel = p.mri_gaussian_1d(how.sigma as f32, 100)?;
            let smooth = p.mri_convolve_gaussian(&mut bias, Dst::New, &kernel, threads)?;
            let smooth = whole(smooth, bias);
            Smooth {
                at: Region {
                    from: [0; 3],
                    size: dims,
                },
                v: intensity::values(&smooth)
                    .iter()
                    .map(|&v| v as i16)
                    .collect(),
            }
        };
        marks.mark("  the field");
        let kind = like.kind;
        times(&mut head.frames[r], dims, &field, |v, b| held(v, b, kind));
        head.measure(r);
        marks.mark("  the head times it");
    }
    Ok(())
}

/// A value times the field, as a voxel of the type `kind` holds it.
#[inline(always)]
fn held(v: f32, b: f32, kind: i32) -> f32 {
    let mut v = f64::from(v) * f64::from(b);
    if kind == types::UCHAR {
        v = v.clamp(0.0, 255.0);
    }
    let v = v as f32;
    match kind {
        types::UCHAR | types::INT => nint(v) as f32,
        types::SHORT => nint(v.clamp(f32::from(i16::MIN), f32::from(i16::MAX))) as f32,
        types::USHRT => nint(v.clamp(0.0, f32::from(u16::MAX))) as f32,
        _ => v,
    }
}

/// 1 for a value of 0.
fn nonzero(v: f64) -> f64 {
    if v.abs() < f64::from(f32::EPSILON) {
        1.0
    } else {
        v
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
