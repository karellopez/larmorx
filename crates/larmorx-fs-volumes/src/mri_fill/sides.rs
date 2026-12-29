// SPDX-License-Identifier: Apache-2.0
//! The fill with a segmentation (`specs/mri_fill.md` §4.2): each voxel of white matter goes to the
//! side of the nearest structures of one.

use larmorx_core::parallel::with_threads;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::{Dst, VolOut, cma};
use larmorx_fs_core::{Environment, Process, Stop};

use super::options::Options;
use super::{CRASHED, ON, alone, extents};
use crate::bits::Bits;
use crate::voxels::{PIECE, Reading};

/// The corpus callosum's labels.
const CALLOSUM: std::ops::RangeInclusive<i32> = 251..=255;
/// The white matter of the two sides.
const WHITE: [i32; 2] = [41, 2];
const CORTEX: [i32; 2] = [42, 3];
/// How far a label's distance is known, voxels.
const REACH: f32 = 100.0;
/// How far the distances go at first, voxels.
const FIRST_REACH: f32 = 8.0;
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
/// Voxels edited by hand: into the white matter, and out of it.
const EDITED_ON: u8 = 255;
const EDITED_OFF: i32 = 1;
/// Lesions and white matter that is dark in the image: filled whatever the input says.
const DARK: [i32; 8] = [25, 57, 77, 78, 79, 87, 88, 89];

/// Each voxel of the corpus callosum gets the white matter label of the nearer side.
///
/// FreeSurfer's distances to both sides go on over the whole volume; here they end once each voxel of
/// the callosum is reached by one of them. (A distance depends on the smaller ones alone. The marches
/// still start from all of a side's surface: their order among equal distances, which FreeSurfer's
/// arithmetic keeps, depends on it.)
pub(super) fn give_callosum(p: &mut Process, seg: &mut Mri, threads: usize) -> Result<(), Stop> {
    let e = extents(seg);
    let mut voxels: Vec<(usize, i32)> = Vec::new();
    {
        let labels = Reading::of(p, seg, 0)?;
        let mut row = vec![0f32; e[0].max(0) as usize];
        for k in 0..(e[1] * e[2]).max(0) as usize {
            labels.read(k * row.len(), &mut row);
            let found = row.iter().enumerate();
            let found = found.filter(|(_, v)| **v > 250.0 && CALLOSUM.contains(&(**v as i32)));
            voxels.extend(found.map(|(x, v)| (k * row.len() + x, *v as i32)));
        }
    }
    let mut reach = FIRST_REACH;
    let sides = loop {
        let of_label = &*seg;
        let far = |p: &mut Process, label: i32| -> Result<Vec<f32>, Stop> {
            // (the voxels outside the label)
            let mut own = marks(p, of_label, label, threads)?;
            let made = p.mri_extract_distance_map(&mut own, Dst::New, 1, reach, 1, None)?;
            let VolOut::New(made) = made else {
                return Err(alone::no_volume(p, "the distance to a side"));
            };
            let v = made.voxels.as_deref().ok_or(CRASHED)?.as_chunks::<4>().0;
            let of = |&(k, _): &(usize, i32)| f32::from_le_bytes(v[k]);
            Ok(voxels.iter().map(of).collect())
        };
        let [right, left] = if threads > 1 {
            // (nothing is said on the way)
            let mode = p.mode();
            let silent = |label| {
                let mut own = Process::silent(Environment::new(), mode);
                (far(&mut own, label), own.errno)
            };
            let both = with_threads(2, || rayon::join(|| silent(WHITE[0]), || silent(WHITE[1])));
            match both {
                Ok(sides) => {
                    // (what a root of a number below 0 leaves stands in a later error's message)
                    let left_over = [sides.0.1, sides.1.1].into_iter().filter(|&e| e != 0);
                    p.errno = left_over.last().unwrap_or(p.errno);
                    [sides.0.0?, sides.1.0?]
                }
                Err(_) => [far(p, WHITE[0])?, far(p, WHITE[1])?],
            }
        } else {
            [far(p, WHITE[0])?, far(p, WHITE[1])?]
        };
        let pairs = || right.iter().zip(&left);
        if reach >= REACH || pairs().all(|(r, l)| r.min(*l) < reach) {
            // (compared in mm: two distances that part in the last bit can be one then)
            let size = seg.geom.xsize;
            let nearer = |(r, l): (&f32, &f32)| usize::from(l * size < r * size);
            break pairs().map(nearer).collect::<Vec<_>>();
        }
        reach = (2.0 * reach).min(REACH);
    };
    for ((k, _), side) in voxels.into_iter().zip(sides) {
        let k = k as i32;
        let [x, y, z] = [k % e[0], k / e[0] % e[1], k / e[0] / e[1]];
        p.mri_set_vox_val(seg, x, y, z, 0, WHITE[side] as f32, 0)?;
    }
    Ok(())
}

/// A volume of bytes, 1 where the label is.
fn marks(p: &mut Process, seg: &Mri, label: i32, threads: usize) -> Result<Mri, Stop> {
    let mut made = crate::voxels::like(p, seg, types::UCHAR, 1)?;
    let labels = Reading::of(p, seg, 0)?;
    let to = made.voxels.as_deref_mut().ok_or(CRASHED)?;
    crate::voxels::in_pieces(threads, to, |start, piece| {
        let mut values = [0f32; PIECE];
        let values = &mut values[..piece.len()];
        labels.read(start, values);
        let pairs = piece.iter_mut().zip(values.iter());
        pairs.for_each(|(to, v)| *to = u8::from(f64::from(*v).round() == f64::from(label)));
    });
    Ok(made)
}

/// Each voxel's label of white matter as a small number, 0 for the others; and the box around them.
pub(super) fn whites(
    p: &mut Process,
    seg: &Mri,
    threads: usize,
) -> Result<(Vec<u8>, [[i32; 2]; 3]), Stop> {
    let mut numbers = [0u8; 256];
    let labels = (0..256).filter(|&l| cma::is_wm(f64::from(l)));
    for (k, label) in labels.enumerate() {
        numbers[label as usize] = k as u8 + 1;
    }
    let mut out = vec![0u8; seg.vox_per_vol as usize];
    let labels = Reading::of(p, seg, 0)?;
    crate::voxels::in_pieces(threads, &mut out, |start, piece| {
        let mut values = [0f32; PIECE];
        let values = &mut values[..piece.len()];
        labels.read(start, values);
        for (to, &v) in piece.iter_mut().zip(values.iter()) {
            let label = v as u8;
            *to = if f32::from(label) == v {
                numbers[usize::from(label)]
            } else {
                0
            };
        }
    });
    let e = extents(seg);
    let mut within = [[i32::MAX, i32::MIN]; 3];
    for (k, row) in out.chunks(e[0].max(1) as usize).enumerate() {
        let Some(first) = row.iter().position(|&v| v != 0) else {
            continue;
        };
        let last = row.iter().rposition(|&v| v != 0).unwrap_or(first);
        let (y, z) = (k as i32 % e[1], k as i32 / e[1]);
        for (ends, [a, b]) in within
            .iter_mut()
            .zip([[first as i32, last as i32], [y, y], [z, z]])
        {
            *ends = [ends[0].min(a), ends[1].max(b)];
        }
    }
    Ok((out, within))
}

/// The input's voxels of a label set to 0.
pub(super) fn erase(
    p: &mut Process,
    m: &mut Mri,
    seg: &mut Mri,
    label: i32,
    threads: usize,
) -> Result<(), Stop> {
    if extents(m) != extents(seg) {
        // (the library's message, and the end)
        p.mri_set_label_values(m, seg, Dst::Src, label, 0.0)?;
        return Ok(());
    }
    let labels = Reading::of(p, seg, 0)?;
    let count = m.vox_per_vol as usize;
    let to = &mut m.voxels.as_deref_mut().ok_or(CRASHED)?[..count];
    crate::voxels::in_pieces(threads, to, |start, piece| {
        let mut values = [0f32; PIECE];
        let values = &mut values[..piece.len()];
        labels.read(start, values);
        for (to, v) in piece.iter_mut().zip(values.iter()) {
            if *v as i32 == label {
                *to = 0;
            }
        }
    });
    Ok(())
}

/// The nearest structures' fill values at the voxels asked for (`MRIbuildVoronoiDiagram` on bytes): each
/// layer of voxels around the structures takes the mean of its neighbours in the layers before, cut to a
/// whole number. Only the voxels that a voxel asked for depends on are computed.
fn spread(values: &mut [u8], control: &Bits, asked: &Bits, threads: usize) {
    let e = control.size;
    let mut reached = control.clone();
    let mut layers: Vec<Bits> = Vec::new();
    while !asked.is_within(&reached) {
        let next = reached.near(1);
        if next == reached {
            break;
        }
        let mut layer = next.clone();
        layer.leave_out(&reached);
        layers.push(layer);
        reached = next;
    }
    // from the last layer back: the voxels asked for, and the neighbours of those in the next layer
    let mut wanted: Option<Bits> = None;
    for layer in layers.iter_mut().rev() {
        let mut of_layer = asked.clone();
        if let Some(next) = &wanted {
            of_layer.join(&next.near(1));
        }
        layer.meet(&of_layer);
        wanted = Some(layer.clone());
    }
    let mut marked = control.clone();
    let [w, h] = [e[0] as usize, e[1] as usize];
    for layer in &layers {
        let places: Vec<usize> = layer.places().collect();
        let mut made = vec![0u8; places.len()];
        let from = &*values;
        crate::voxels::in_pieces(threads, &mut made, |start, piece| {
            for (v, &k) in piece.iter_mut().zip(&places[start..]) {
                let [x, y, z] = [k % w, k / w % h, k / w / h].map(|n| n as i32);
                let (mut sum, mut n) = (0u32, 0u32);
                // (at the volume's sides its nearest voxels count again)
                for dz in -1..=1 {
                    for dy in -1..=1 {
                        let (y, z) = ((y + dy).clamp(0, e[1] - 1), (z + dz).clamp(0, e[2] - 1));
                        let bits = marked.three(x, y, z);
                        let row = ((z * e[1] + y) * e[0]) as usize;
                        for (k, x) in (x - 1..=x + 1).enumerate() {
                            if bits >> k & 1 != 0 {
                                sum += u32::from(from[row + x.clamp(0, e[0] - 1) as usize]);
                                n += 1;
                            }
                        }
                    }
                }
                *v = (sum as f32 / n.max(1) as f32) as u8;
            }
        });
        places.iter().zip(made).for_each(|(&k, v)| values[k] = v);
        marked.join(layer);
    }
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
        let control = Bits::of(e, &class, |c| c & (Class::LEFT | Class::RIGHT) != 0);
        let voxels = &m.voxels.as_deref().ok_or(CRASHED)?[..count];
        // the white matter outside the structures
        let mut asked = Bits::of(e, voxels, |v| i32::from(v) >= ON && v != EDITED_ON);
        asked.join(&Bits::of(e, &class, |c| c & Class::DARK != 0));
        asked.leave_out(&control);
        let to = values.voxels.as_deref_mut().ok_or(CRASHED)?;
        spread(to, &control, &asked, threads);
        p.put_out(b"Using the Voronoi diagram for ");
    }
    p.put_out(b"separating WM into two hemispheres ...\n");
    let mut sides = [
        crate::voxels::like(p, m, types::UCHAR, 1)?,
        crate::voxels::like(p, m, types::UCHAR, 1)?,
    ];
    let voxels = m.voxels.as_deref().ok_or(CRASHED)?;
    let near = values.voxels.as_deref().ok_or(CRASHED)?;
    let reach = (5.0 / f64::from(m.geom.xsize)).ceil() as i32;
    for k in 0..count {
        let v = i32::from(voxels[k]);
        let side = match v {
            EDITED_OFF => continue,
            _ if v == i32::from(EDITED_ON) => {
                let k = k as i32;
                let at = [k % e[0], k / e[0] % e[1], k / e[0] / e[1]];
                let around = if whole { reach } else { 1 };
                let side = side_around(p, seg, at, around)?;
                // (the right's value where a byte holds it; observed)
                let value = o.values[side];
                let side = usize::from(value != right || i32::from(value as u8) != value);
                // (with a side left out, the voxel's own fill value is asked too)
                match !whole && o.only[1 - side] {
                    true => usize::from(i32::from(near[k as usize]) != right),
                    false => side,
                }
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
        // (a voxel of both is the left's)
        let from = volume.voxels.as_deref().ok_or(CRASHED)?;
        for (to, v) in to.iter_mut().zip(from) {
            if *v != 0 {
                *to = o.values[side] as u8;
            }
        }
    }
    Ok(out)
}

/// The side with more cerebral white matter and cortex around a voxel, the window as wide as it needs.
fn side_around(p: &mut Process, seg: &Mri, at: [i32; 3], reach: i32) -> Result<usize, Stop> {
    let mut reach = reach;
    loop {
        let [right, left] = [
            of_side(p, seg, at, reach, 0)?,
            of_side(p, seg, at, reach, 1)?,
        ];
        if right + left > 0 || reach >= 21 {
            return Ok(usize::from(left > right));
        }
        reach += 1;
    }
}

/// How many voxels around a voxel are a side's white matter or cortex.
fn of_side(
    p: &mut Process,
    seg: &Mri,
    [x, y, z]: [i32; 3],
    reach: i32,
    side: usize,
) -> Result<i32, Stop> {
    let white = p.mri_labels_in_nbhd(seg, (x, y, z), reach, WHITE[side])?;
    Ok(white + p.mri_labels_in_nbhd(seg, (x, y, z), reach, CORTEX[side])?)
}
