// SPDX-License-Identifier: Apache-2.0
//! What `mri_mask` does to its mask before it is applied (`specs/mri_mask.md` §2.3, §2.7 to §2.10),
//! and the background noise (§2.16).

use larmorx_core::defects::FS_17;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::mri::volume::Region;
use larmorx_fs_core::sse::{add32, mul32, mul64, narrow, sub64};
use larmorx_fs_core::{Process, Stop};

use super::{box_is_short, found};
use crate::text::doubles;
use crate::voxels::{Values, encode};

/// The voxels of samseg's labels that are not brain: unknown, CSF, skull, air, the rest of the head
/// and the CSF outside the brain.
const NOT_BRAIN: [i32; 6] = [0, 24, 165, 130, 258, 257];
const LEFT: [i32; 16] = [2, 3, 4, 5, 7, 8, 10, 11, 12, 13, 17, 18, 26, 28, 30, 31];
const RIGHT: [i32; 16] = [
    41, 42, 43, 44, 46, 47, 49, 50, 51, 52, 53, 54, 58, 60, 62, 63,
];
const CEREBELLUM: [i32; 4] = [7, 8, 46, 47];

/// Every voxel of the first frame 1 where `one` says so, else 0; how many are 1.
pub(super) fn binarize(
    p: &mut Process,
    m: &mut Mri,
    mut one: impl FnMut(f32) -> bool,
) -> Result<u64, Stop> {
    let (zero, unit) = (encode(m.kind, 0.0), encode(m.kind, 1.0));
    let count = m.vox_per_vol as usize;
    let mut ones = 0;
    if let (Some(from), Some(zero), Some(unit)) = (Values::of(m), zero, unit) {
        // the voxels are read a piece at a time, then written: the volume is lent to one at a time
        let size = m.bytes_per_vox as usize;
        let mut values = [0f32; 1024];
        let kind = from.kind;
        let mut bytes = m.voxels.take().unwrap_or_default();
        for piece in bytes[..count * size].chunks_mut(1024 * size) {
            let values = &mut values[..piece.len() / size];
            Values::from_bytes(kind, piece).read(0, values);
            for (to, &v) in piece.chunks_exact_mut(size).zip(&*values) {
                let on = one(v);
                ones += u64::from(on);
                to.copy_from_slice(&(if on { unit } else { zero })[..size]);
            }
        }
        m.voxels = Some(bytes);
        return Ok(ones);
    }
    let g = m.geom.clone();
    for z in 0..g.depth {
        for y in 0..g.height {
            for x in 0..g.width {
                let on = one(p.mri_get_vox_val(m, x, y, z, 0, 0)?);
                ones += u64::from(on);
                p.mri_set_vox_val(m, x, y, z, 0, f32::from(u8::from(on)), 0)?;
            }
        }
    }
    Ok(ones)
}

/// A voxel's label, C's `(int)` of it; `beyond` when no `int` holds it (FS-17).
struct Labels {
    reproduce: bool,
    beyond: bool,
}

impl Labels {
    fn new(p: &Process) -> Self {
        Self {
            reproduce: p.mode().reproduce(),
            beyond: false,
        }
    }

    fn of(&mut self, v: f32) -> i32 {
        if v.abs() < 2_147_483_648.0 {
            return v as i32;
        }
        self.beyond |= v != -2_147_483_648.0;
        if self.reproduce { i32::MIN } else { v as i32 }
    }

    fn note(&self, p: &mut Process) {
        if self.beyond {
            p.note(
                &FS_17,
                if self.reproduce {
                    "a label that is no 32-bit integer is -2147483648"
                } else {
                    "a label that is no 32-bit integer is the nearest one (0 for a NaN)"
                },
            );
        }
    }
}

/// `-samseg`: the brain's labels.
pub(super) fn brain_of_samseg(p: &mut Process, mask: &mut Mri) -> Result<(), Stop> {
    let mut labels = Labels::new(p);
    found(p, mask, |v| !NOT_BRAIN.contains(&labels.of(v)))?;
    labels.note(p);
    Ok(())
}

/// `-lh` and `-rh`: a new mask, 1 at the labels of the hemispheres asked for.
pub(super) fn hemispheres(
    p: &mut Process,
    labels: &Mri,
    [left, right]: [bool; 2],
    no_cerebellum: bool,
) -> Result<Mri, Stop> {
    let mut mask = labels.clone();
    let mut label = Labels::new(p);
    binarize(p, &mut mask, |v| {
        let l = label.of(v);
        let wanted = (left && LEFT.contains(&l)) || (right && RIGHT.contains(&l));
        wanted && !(no_cerebellum && CEREBELLUM.contains(&l))
    })?;
    label.note(p);
    // the frames after the first stay 0
    let first = (mask.vox_per_vol * mask.bytes_per_vox) as usize;
    if let Some(rest) = mask.voxels.as_mut().and_then(|v| v.get_mut(first..)) {
        rest.fill(0);
    }
    Ok(mask)
}

/// `REGIONgetBoundingBoxM`: the box of the first frame's voxels that are not 0, with a pad before
/// and after each axis: FreeSurfer's, one voxel short on each axis, in both modes.
pub(super) fn bounding_box(p: &mut Process, m: &Mri, pads: [i32; 6]) -> Result<Region, Stop> {
    let g = &m.geom;
    let extent = [g.width, g.height, g.depth];
    let (mut low, mut high) = ([1_000_000i32; 3], [0i32; 3]);
    let mut any = false;
    let counts = |v: f32| v.is_nan() || f64::from(v.abs()) >= 1e-5;
    let mut row = |[y, z]: [i32; 2], first: Option<usize>, last: Option<usize>| {
        if let (Some(first), Some(last)) = (first, last) {
            any = true;
            let ends = [[first as i32, last as i32], [y; 2], [z; 2]];
            for (k, [a, b]) in ends.into_iter().enumerate() {
                low[k] = low[k].min(a);
                high[k] = high[k].max(b);
            }
        }
    };
    let rows = (0..extent[2]).flat_map(|z| (0..extent[1]).map(move |y| [y, z]));
    if let Some(from) = Values::of(m) {
        let mut values = vec![0f32; extent[0].max(0) as usize];
        for (k, at) in rows.enumerate() {
            from.read(k * values.len(), &mut values);
            let first = values.iter().position(|&v| counts(v));
            let last = first.and_then(|_| values.iter().rposition(|&v| counts(v)));
            row(at, first, last);
        }
    } else {
        for at in rows {
            let (mut first, mut last) = (None, None);
            for x in 0..extent[0] {
                if counts(p.mri_get_vox_val(m, x, at[0], at[1], 0, 0)?) {
                    first = first.or(Some(x as usize));
                    last = Some(x as usize);
                }
            }
            row(at, first, last);
        }
    }
    let (mut start, mut size) = ([0; 3], [0; 3]);
    for k in 0..3 {
        let (before, after) = (pads[2 * k], pads[2 * k + 1]);
        start[k] = low[k].wrapping_sub(before).max(0);
        let whole = high[k].wrapping_sub(low[k]);
        size[k] = whole
            .wrapping_add(before)
            .wrapping_add(after)
            .min(extent[k].wrapping_sub(start[k]));
        if any && i64::from(start[k]) + i64::from(size[k]) <= i64::from(high[k]) {
            box_is_short(p);
        }
    }
    let ([x, y, z], [dx, dy, dz]) = (start, size);
    Ok(Region {
        x,
        y,
        z,
        dx,
        dy,
        dz,
    })
}

/// `MRIextractRegion` of a box inside the volume, copied a row at a time; none for another box and
/// for the types of voxels the library has rules of its own for.
pub(super) fn cut(p: &mut Process, m: &mut Mri, r: &Region) -> Result<Option<Mri>, Stop> {
    let (first, sizes) = ([r.x, r.y, r.z], [r.dx, r.dy, r.dz]);
    let extent = [m.geom.width, m.geom.height, m.geom.depth];
    let inside = (0..3).all(|k| {
        first[k] >= 0
            && sizes[k] > 0
            && i64::from(first[k]) + i64::from(sizes[k]) <= i64::from(extent[k])
    });
    let voxel = [m.geom.xsize, m.geom.ysize, m.geom.zsize];
    if !inside || !voxel.into_iter().all(|s| s.abs() < 1e6) || Values::of(m).is_none() {
        return Ok(None);
    }
    let mut d = p.mri_alloc_sequence(r.dx, r.dy, r.dz, m.kind, m.nframes)?;
    p.mri_copy_header(m, Some(&mut d))?;
    d.imnr0 = r.z + m.imnr0;
    d.imnr1 = d.imnr0 + r.dz - 1;
    let ends = [
        (&mut d.xstart, &mut d.xend),
        (&mut d.ystart, &mut d.yend),
        (&mut d.zstart, &mut d.zend),
    ];
    for (k, (start, end)) in ends.into_iter().enumerate() {
        // (FreeSurfer cuts the voxel's size to an integer, FS-295; no file this program writes
        // holds these two)
        let size = if p.mode().fix() {
            voxel[k]
        } else {
            voxel[k].trunc()
        };
        let length = |n: i32| mul32(n as f32, size);
        *start = add32(*start, length(first[k]));
        *end = add32(*start, length(sizes[k]));
    }
    let centre = p.mri_calc_cras_for_extracted_volume(m, &d, first, [0; 3])?;
    [d.geom.xsize, d.geom.ysize, d.geom.zsize] = voxel;
    (d.thick, d.ps) = (m.thick, m.ps);
    (d.flip_angle, d.tr, d.te, d.ti) = (m.flip_angle, m.tr, m.te, m.ti);
    d.geom.c = centre.map(narrow);
    p.reinit_cache(&mut d.geom)?;
    if m.ct.is_some() {
        d.ct = p.ctab_deep_copy(m.ct.as_ref());
    }
    let (Some(from), Some(to)) = (m.voxels.as_deref(), d.voxels.as_deref_mut()) else {
        return Ok(None);
    };
    let place = |n: i32| n as usize;
    let size = m.bytes_per_vox as usize;
    let [w, h, depth] = extent.map(place);
    let [x, y, z] = first.map(place);
    let [dx, dy, dz] = sizes.map(place);
    for (k, row) in to.chunks_exact_mut(dx * size).enumerate() {
        let (r, s) = (k % dy, k / dy);
        let slice = z + s % dz + s / dz * depth;
        let at = ((slice * h + y + r) * w + x) * size;
        row.copy_from_slice(&from[at..][..row.len()]);
    }
    Ok(Some(d))
}

/// `-bgnoise`: random numbers where the mask is 0, a number for each such voxel.
pub(super) fn noise(
    p: &mut Process,
    mask: &Mri,
    m: &mut Mri,
    (scale, sign): (f64, i32),
) -> Result<(), Stop> {
    p.put_out(&doubles("Adding background noise %g", &[scale]));
    p.put_out(format!(" {sign}\n").as_bytes());
    let mut labels = Labels::new(p);
    let g = mask.geom.clone();
    for z in 0..g.depth {
        for y in 0..g.height {
            for x in 0..g.width {
                if labels.of(p.mri_get_vox_val(mask, x, y, z, 0, 0)?) != 0 {
                    continue;
                }
                let drawn = p.drand48_state().drand48();
                let v = mul64(sub64(drawn, f64::from(sign) / 2.0), scale);
                p.mri_set_vox_val(m, x, y, z, 0, narrow(v), 0)?;
            }
        }
    }
    labels.note(p);
    Ok(())
}
