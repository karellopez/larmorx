// SPDX-License-Identifier: Apache-2.0
//! `-sa-aqueduct` (`specs/mri_ca_label.md` §5.14): the canal of the fourth ventricle through the brain stem,
//! and on to the third ventricle, given a label of its own.

use larmorx_core::defects::{FS_1438, FS_1439};

use larmorx_fs_core::mri::ctab::ColorTableEntry;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::{Process, Stop};

use super::moved::rows;
use super::pieces::pieces;
use super::program::file_name;
use crate::em::affine::single;
use crate::em::cli::f;
use crate::em::intensity;
use crate::em::program::{End, line};
use crate::mgh::Place;

/// The aqueduct's label, name and colour.
const AQUEDUCT: i32 = 540;
const NAME: &[u8] = b"Cerebral-Aqueduct";
const COLOUR: [i32; 4] = [170, 85, 255, 0];
const STEM: i32 = 16;
const FOURTH: i32 = 15;
const THIRD: i32 = 14;

/// The values of `m` at the nearest voxels of `like`'s grid, 0 outside it.
fn onto(p: &mut Process, m: &Mri, values: &[f32], like: &Mri) -> Result<Vec<f32>, Stop> {
    let g = &like.geom;
    let of = [m.geom.width, m.geom.height, m.geom.depth];
    let mut out = Vec::with_capacity((g.width * g.height * g.depth) as usize);
    let Some(there) = p.mri_get_voxel_to_voxel_xform(like, m)? else {
        out.resize(out.capacity(), 0.0);
        return Ok(out);
    };
    let there = rows(&there);
    for z in 0..g.depth {
        for y in 0..g.height {
            for x in 0..g.width {
                let q = single::place(&there, [x, y, z].map(|v| v as f32));
                let q = [0, 1, 2].map(|a| p.nint(f64::from(q[a])));
                let inside = (0..3).all(|a| q[a] >= 0 && q[a] < of[a]);
                out.push(if inside {
                    values[((q[2] * of[1] + q[1]) * of[0] + q[0]) as usize]
                } else {
                    0.0
                });
            }
        }
    }
    Ok(out)
}

/// The aqueduct in `labels` (with the image they were made on) written to `name`; the program's status.
pub fn segment(
    p: &mut Process,
    mut labels: Mri,
    image: &Mri,
    name: &[u8],
    place: &Place,
) -> Result<i32, End> {
    let extents = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    if extents(&labels) != extents(image) {
        line(p, "ERROR: MRIaqueductSeg(): dimension mismatch");
        return Ok(1);
    }
    if labels.kind == types::UCHAR {
        line(p, "Changing aseg type from uchar to int");
    }
    let mut own = intensity::values(&labels);
    let mut values = intensity::values(image);
    let mut letters = [0u8; 4];
    p.dircos_to_orientation_string(&labels.geom, &mut letters);
    let turn = String::from_utf8_lossy(&letters[..3]).into_owned();
    line(p, format!("Orientation {turn}"));
    let g = labels.geom.clone();
    let mut upright = p.mri_alloc_sequence(g.width, g.height, g.depth, types::INT, 1)?;
    p.mri_copy_header(&labels, Some(&mut upright))?;
    if turn != "RAS" {
        line(p, "Reorientating to RAS");
        let mut to = g.copied();
        (to.x, to.y, to.z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        p.use_vol_geom(&to, &mut upright)?;
        own = onto(p, &labels, &own, &upright)?;
        values = onto(p, image, &values, &upright)?;
    }
    let mut found: Vec<i32> = own.iter().map(|&v| v as i32).collect();
    let dims = [g.width, g.height, g.depth].map(|v| v as usize);
    follow(p, &mut found, &values, dims)?;
    let mut back: Vec<f32> = found.iter().map(|&l| l as f32).collect();
    if turn != "RAS" {
        line(p, format!("Reorientating back to {turn}"));
        back = onto(p, &upright, &back, &labels)?;
    }
    let count = back.iter().filter(|&&l| l as i32 == AQUEDUCT).count();
    // the output: the given volume, its labels whole numbers, the aqueduct in its colour table
    if labels.kind == types::UCHAR || turn != "RAS" {
        // (a volume of its own; FreeSurfer's has the geometry of a turn there and back, the same but for
        // the last digit)
        let kind = if labels.kind == types::UCHAR {
            types::INT
        } else {
            labels.kind
        };
        let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, kind, 1)?;
        p.mri_copy_header(&labels, Some(&mut m))?;
        m.ct = labels.ct.take();
        labels = m;
    }
    let mut bytes = Vec::with_capacity(4 * back.len());
    for v in back {
        intensity::store(&mut bytes, v, labels.kind);
    }
    labels.voxels = Some(bytes);
    let mut table = match labels.ct.take() {
        Some(t) => Some(t),
        None => p.ctab_read_default(),
    };
    if let Some(t) = &mut table {
        if t.entries.len() <= AQUEDUCT as usize {
            p.note(
                &FS_1439,
                "-sa-aqueduct: a colour table too short for the aqueduct's label made longer",
            );
            t.entries.resize(AQUEDUCT as usize + 1, None);
        }
        t.entries[AQUEDUCT as usize] = Some(ColorTableEntry {
            name: NAME.to_vec(),
            rgbai: COLOUR,
            rgbaf: COLOUR.map(|v| v as f32 / 255.0),
            tissue_type: 0,
            count: 0,
        });
    }
    labels.ct = table;
    let size = f64::from(g.xsize) * f64::from(g.ysize) * f64::from(g.zsize);
    line(
        p,
        format!(
            "#AQ# Found {count} aqueduct voxels = {} mm3 thresh = 0.9",
            f("%g", count as f64 * size)
        ),
    );
    let mut told = b"Writing to ".to_vec();
    told.extend_from_slice(name);
    line(p, told);
    let status = p.mri_write(&mut labels, &file_name(name, place), 0)?;
    Ok(status)
}

/// The aqueduct in upright labels: slice by slice down through the fourth ventricle, then up to the third.
fn follow(
    p: &mut Process,
    labels: &mut [i32],
    values: &[f32],
    [w, h, d]: [usize; 3],
) -> Result<(), End> {
    let wh = w * h;
    let count = |l: i32, labels: &[i32]| labels.iter().filter(|&&v| v == l).count();
    let (mut rows, mut slices) = ([h as i32, -1], [d as i32, -1]);
    for (o, _) in labels.iter().enumerate().filter(|v| *v.1 == FOURTH) {
        let (y, z) = ((o / w % h) as i32, (o / wh) as i32);
        rows = [rows[0].min(y), rows[1].max(y)];
        slices = [slices[0].min(z), slices[1].max(z)];
    }
    let (fourth, third) = (count(FOURTH, labels), count(THIRD, labels));
    line(
        p,
        format!(
            "nv4 = {fourth}, AP=({},{}) SI=({},{})",
            rows[0], rows[1], slices[0], slices[1]
        ),
    );
    line(p, format!("nv3 {third}"));
    line(p, format!("nbs0 = {}, t1bmn = 0", count(STEM, labels)));
    // the canal's voxels in the order they were named
    let mut canal: Vec<usize> = Vec::new();
    let mut closed = false;
    for z in (slices[0]..=slices[1]).rev() {
        let z = z as usize;
        let mut named = 0;
        let open: Vec<u32> = (z * wh..(z + 1) * wh)
            .filter(|&o| labels[o] != STEM)
            .map(|o| o as u32)
            .collect();
        let mut clusters = pieces(&open, [w, h, d]);
        clusters.sort_by_key(|c| std::cmp::Reverse(c.len()));
        for &o in clusters.iter().skip(1).flatten() {
            if labels[o as usize] == FOURTH {
                labels[o as usize] = AQUEDUCT;
                canal.push(o as usize);
                closed = true;
            }
        }
        if !closed {
            for x in 0..w {
                for y in 0..h {
                    let o = z * wh + y * w + x;
                    if labels[o] == FOURTH {
                        labels[o] = AQUEDUCT;
                        canal.push(o);
                        named += 1;
                    }
                }
            }
        }
        line(
            p,
            format!(
                "s={z} nnotbs={named} nc={} aqfound={} nv4r={named} naqtot={}",
                clusters.len(),
                i32::from(closed),
                canal.len()
            ),
        );
        if closed && clusters.len() < 2 {
            break;
        }
    }
    if fourth == 0 || third == 0 || canal.is_empty() {
        p.note(
            &FS_1438,
            "-sa-aqueduct: without a third or a fourth ventricle the aqueduct is not continued",
        );
        if p.mode().reproduce() {
            p.flush();
            return Err(End::Status(139));
        }
        return Ok(());
    }
    // the nearest voxels of the canal and of the third ventricle
    let at = |o: usize| [o % w, o / w % h, o / wh].map(|v| v as i32);
    let mut above: Vec<usize> = (0..labels.len()).filter(|&o| labels[o] == THIRD).collect();
    above.sort_by_key(|&o| at(o));
    let mut best = (f64::INFINITY, [0; 3], [0; 3]);
    for &a in &canal {
        let a = at(a);
        for &b in &above {
            let b = at(b);
            let far: i32 = (0..3).map(|k| (a[k] - b[k]).pow(2)).sum();
            let far = f64::from(far).sqrt();
            if far < best.0 {
                best = (far, a, b);
            }
        }
    }
    let (far, a, b) = best;
    let along = [0, 1, 2].map(|k| f64::from(b[k] - a[k]) / far);
    let sum: f64 = canal.iter().map(|&o| f64::from(values[o])).sum();
    let mean = sum / canal.len() as f64;
    let limit = 0.1 * mean;
    let g = |v: f64| f("%g", v);
    line(
        p,
        format!(
            "Aq-V3: {}  ({},{},{})  ({},{},{}) ({},{},{}) t1aqmn={} ",
            g(far),
            a[0],
            a[1],
            a[2],
            b[0],
            b[1],
            b[2],
            g(along[0]),
            g(along[1]),
            g(along[2]),
            g(mean)
        ),
    );
    let mut recoded = 0;
    let mut t = 0.0;
    while t < far {
        let q = [0, 1, 2].map(|k| p.nint(f64::from(a[k]) + t * along[k]) as usize);
        t += far / 100.0;
        let o = (q[2] * h + q[1]) * w + q[0];
        if labels[o] != STEM {
            continue;
        }
        labels[o] = AQUEDUCT;
        for (dx, dy) in [(-1i32, 0i32), (0, -1), (0, 1), (1, 0)] {
            let (x, y) = (q[0] as i32 + dx, q[1] as i32 + dy);
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                continue;
            }
            let o = (q[2] * h + y as usize) * w + x as usize;
            let v = f64::from(values[o]);
            if labels[o] != STEM || v > limit {
                continue;
            }
            labels[o] = AQUEDUCT;
            recoded += 1;
            line(
                p,
                format!(
                    "recode {recoded} {STEM} {} 0 {} {}",
                    g(v),
                    g(mean),
                    g(limit)
                ),
            );
        }
    }
    Ok(())
}
