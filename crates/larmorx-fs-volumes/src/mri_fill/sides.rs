// SPDX-License-Identifier: Apache-2.0
//! The fill with a segmentation (`specs/mri_fill.md` §4.2): each voxel of white matter goes to the
//! side of the nearest structures of one.

use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::{CRASHED, ON, alone, extents};
use crate::voxels::Reading;

/// The corpus callosum's labels.
const CALLOSUM: std::ops::RangeInclusive<i32> = 251..=255;
/// The white matter of the two sides.
const WHITE: [i32; 2] = [41, 2];
const CORTEX: [i32; 2] = [42, 3];
/// How far a label's distance is known, mm.
const REACH: f32 = 100.0;
/// The structures of each side: right, left.
const OF_SIDE: [&[i32]; 2] = [
    &[
        41, 42, 43, 44, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 62, 63, 64, 65, 66, 67, 68,
        69, 70, 71,
    ],
    &[
        2, 3, 4, 5, 10, 11, 12, 13, 17, 18, 19, 20, 25, 26, 27, 28, 30, 31, 32, 33, 34, 35, 36, 37,
        38, 39,
    ],
];
/// The brainstem and the cerebellum.
const BELOW: [i32; 5] = [16, 7, 8, 46, 47];
/// Lesions and white matter that is dark in the image: filled whatever the input says.
const DARK: [i32; 8] = [25, 57, 77, 78, 79, 87, 88, 89];

/// Each voxel of the corpus callosum gets the white matter label of the nearer side.
pub(super) fn give_callosum(p: &mut Process, seg: &mut Mri) -> Result<(), Stop> {
    let mut distance = |p: &mut Process, seg: &mut Mri, label: i32| -> Result<Mri, Stop> {
        match p.mri_distance_transform(seg, Dst::New, label, REACH, 1, None)? {
            VolOut::New(m) => Ok(m),
            _ => Err(alone::no_volume(p, "the distance to a side")),
        }
    };
    let left = distance(p, seg, WHITE[1])?;
    let right = distance(p, seg, WHITE[0])?;
    let [w, h, d] = extents(seg);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let label = p.mri_get_vox_val(seg, x, y, z, 0, 0)? as i32;
                if CALLOSUM.contains(&label) {
                    let l = p.mri_get_vox_val(&left, x, y, z, 0, 0)?;
                    let r = p.mri_get_vox_val(&right, x, y, z, 0, 0)?;
                    let side = usize::from(l < r);
                    p.mri_set_vox_val(seg, x, y, z, 0, WHITE[side] as f32, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// What a voxel's label says of it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Class(u8);

impl Class {
    const RIGHT: u8 = 1;
    const LEFT: u8 = 2;
    const BELOW: u8 = 4;
    const DARK: u8 = 8;
}

/// The classes of the labels that have one.
fn classes() -> [u8; 256] {
    let mut of = [0; 256];
    for (labels, class) in [
        (OF_SIDE[0], Class::RIGHT),
        (OF_SIDE[1], Class::LEFT),
        (&BELOW, Class::BELOW),
        (&DARK, Class::DARK),
    ] {
        labels.iter().for_each(|&l| of[l as usize] |= class);
    }
    of
}

/// The two sides' fills.
pub(super) fn fill(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    seg: &mut Mri,
    threads: usize,
) -> Result<Mri, Stop> {
    p.put_out(b"compute mri_fill using aseg\nErasing Brain Stem and Cerebellum ...\n");
    let e = extents(m);
    if extents(seg) != e {
        // (FreeSurfer reads the segmentation at the input's voxels, past its ends)
        return Err(alone::no_volume(p, "a segmentation of another size"));
    }
    let count = m.vox_per_vol as usize;
    let mut class = vec![0u8; count];
    {
        let of = classes();
        let labels = Reading::of(p, seg, 0)?;
        crate::voxels::in_pieces(threads, &mut class, |start, piece| {
            let mut values = [0f32; 1024];
            for (k, piece) in piece.chunks_mut(1024).enumerate() {
                let values = &mut values[..piece.len()];
                labels.read(start + k * 1024, values);
                for (c, v) in piece.iter_mut().zip(values.iter()) {
                    let label = *v as i32;
                    *c = if (0..256).contains(&label) {
                        of[label as usize]
                    } else {
                        0
                    };
                }
            }
        });
    }
    let voxels = m.voxels.as_deref_mut().ok_or(CRASHED)?;
    for (v, c) in voxels.iter_mut().zip(&class) {
        if c & Class::BELOW != 0 {
            *v = 0;
        }
    }
    p.put_out(b"Define left and right masks using aseg:\n");
    let [right, left] = o.values;
    let mut values = crate::voxels::like(p, m, types::UCHAR, 1)?;
    let to = values.voxels.as_deref_mut().ok_or(CRASHED)?;
    for (v, c) in to.iter_mut().zip(&class) {
        if c & Class::LEFT != 0 {
            *v = left as u8;
        } else if c & Class::RIGHT != 0 {
            *v = right as u8;
        }
    }
    let whole = o.only == [false; 2];
    if whole {
        p.put_out(b"Building Voronoi diagram ...\n");
        let mut control = crate::voxels::like(p, m, types::UCHAR, 1)?;
        let marks = control.voxels.as_deref_mut().ok_or(CRASHED)?;
        for (v, c) in marks.iter_mut().zip(&class) {
            *v = u8::from(c & (Class::LEFT | Class::RIGHT) != 0);
        }
        p.mri_voronoi_diagram(&mut values, &mut control, Dst::Src, threads)?;
        p.put_out(b"Using the Voronoi diagram for ");
    }
    p.put_out(b"separating WM into two hemispheres ...\n");
    let mut sides = [
        crate::voxels::like(p, m, types::UCHAR, 1)?,
        crate::voxels::like(p, m, types::UCHAR, 1)?,
    ];
    let voxels = m.voxels.as_deref().ok_or(CRASHED)?;
    let near = values.voxels.as_deref().ok_or(CRASHED)?;
    let reach = match whole {
        true => (5.0 / f64::from(m.geom.xsize)).ceil() as i32,
        false => 1,
    };
    for k in 0..count {
        let v = i32::from(voxels[k]);
        let side = match v {
            1 => continue,
            255 => {
                let k = k as i32;
                let at = [k % e[0], k / e[0] % e[1], k / e[0] / e[1]];
                let side = side_around(p, seg, at, reach)?;
                usize::from(i32::from(o.values[side] as u8) != right)
            }
            v if v < ON && class[k] & Class::DARK == 0 => continue,
            _ => usize::from(i32::from(near[k]) != right),
        };
        if !o.only[1 - side]
            && let Some(v) = sides[side].voxels.as_deref_mut()
        {
            v[k] = 1;
        }
    }
    drop(values);
    p.put_out(b"Find the largest connected component for each hemisphere ...\n");
    let mut out = p.mri_clone_new(m)?;
    for (side, volume) in sides.iter_mut().enumerate() {
        if o.only[1 - side] {
            continue;
        }
        p.largest_component_18(volume, threads)?;
        p.remove_holes(volume, threads)?;
        let to = out.voxels.as_deref_mut().ok_or(CRASHED)?;
        let from = volume.voxels.as_deref().ok_or(CRASHED)?;
        for (v, on) in to.iter_mut().zip(from) {
            if *on != 0 {
                *v = o.values[side] as u8;
            }
        }
    }
    Ok(out)
}

/// The side with more cerebral white matter and cortex around a voxel, the window as wide as it needs.
fn side_around(p: &mut Process, seg: &Mri, at: [i32; 3], reach: i32) -> Result<usize, Stop> {
    let mut reach = reach;
    loop {
        let mut n = [0; 2];
        for side in 0..2 {
            for label in [WHITE[side], CORTEX[side]] {
                n[side] += p.mri_labels_in_nbhd(seg, (at[0], at[1], at[2]), reach, label)?;
            }
        }
        let [right, left] = n;
        if right + left > 0 || reach >= 21 {
            return Ok(usize::from(left > right));
        }
        reach += 1;
    }
}
