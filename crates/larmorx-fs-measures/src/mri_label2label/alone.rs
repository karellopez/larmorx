// SPDX-License-Identifier: Apache-2.0
//! The four options that are programs of their own (`specs/mri_label2label.md` §6).

use std::cmp::Ordering;

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_902, FS_1500, FS_1501, FS_1502, FS_2432};
use larmorx_fs_core::labels::LabelPoint;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_volumes::formats::AnyFormat;

use super::cortex::connected;
use super::surface::crash_or;
use super::text;
use crate::on_surface::label_of;
use crate::{annotation, on_surface};

/// `--surf-label2mask label surf mask`.
pub(super) fn label_to_mask(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    let [label, surface, out] = args else {
        p.put_out(b"--surf-label2mask label surf mask\n");
        return Ok(1);
    };
    let Some(label) = label_of(p, label)? else {
        return Ok(1);
    };
    let Some(s) = mris_read(p, surface, true)? else {
        return Ok(1);
    };
    let Some(mut m) = on_surface::mask(p, &label, s.position.len(), false)? else {
        return Err(crash_or(p, "a label with a vertex beyond the surface"));
    };
    p.write_named(&mut m, out)
}

/// `--baryfill surf label delta out`: points all over the faces that a label touches (§7.6).
pub(super) fn fill_faces(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    let [surface, label, delta, out] = args else {
        return Ok(1);
    };
    let Some(s) = mris_read(p, surface, true)? else {
        return Ok(1);
    };
    let Some(label) = label_of(p, label)? else {
        return Ok(1);
    };
    let step = match sscanf_f64(delta) {
        Some(d) => d,
        None if p.mode().reproduce() => {
            p.note(&FS_1501, "0 printed");
            0.0
        }
        None => {
            p.note(&FS_1501, "an error");
            p.put_err(
                &[
                    b"ERROR: --baryfill: delta '",
                    &delta[..],
                    b"' is not a number\n",
                ]
                .concat(),
            );
            return Ok(1);
        }
    };
    let unread = sscanf_f64(delta).is_none();
    p.put_out(format!("delta = {}\n", text("%lf", step)).as_bytes());
    // (FreeSurfer's steps are 0.1 whatever is asked for, and so end)
    if (step <= 0.0 || step.is_nan()) && !unread && !p.mode().reproduce() {
        p.note(&FS_1500, "an error: such a step never ends");
        let t = format!(
            "ERROR: LabelBaryFill: a step of {} never ends\n",
            text("%g", step)
        );
        p.put_err(t.as_bytes());
        return Ok(1);
    }
    let n = s.position.len();
    if label.points().iter().any(|q| q.vno < 0) {
        if p.mode().reproduce() {
            p.note(&FS_1502, "FreeSurfer's abort");
            p.put_err(b"double free or corruption (out)\n");
            return Err(Stop::Exit(134));
        }
        p.note(&FS_1502, "a point without a vertex left out");
    }
    if on_surface::mask(p, &label, n, false)?.is_none() {
        return Err(crash_or(p, "a label with a vertex beyond the surface"));
    }
    let mut held = vec![false; n];
    for q in label.points() {
        if let Ok(v) = usize::try_from(q.vno) {
            held[v] = true;
        }
    }
    let used = if p.mode().reproduce() { 0.1 } else { step };
    if used != step {
        p.note(&FS_1500, "steps of 0.1");
    } else if step != 0.1 {
        p.note(&FS_1500, "the steps asked for");
    }
    let mut weights = Vec::new();
    let mut a = 0.0;
    while a <= 1.0 {
        let mut b = 0.0;
        while b <= 1.0 {
            if a + b <= 1.0 {
                weights.push([a, b, 1.0 - (a + b)]);
            }
            b += used;
        }
        a += used;
    }
    let mut places = Vec::new();
    for f in s.mesh.faces() {
        if !f.iter().any(|&v| held[v as usize]) {
            continue;
        }
        let [a, b, c] = f.map(|v| s.position.at(v as usize).map(f64::from));
        for w in &weights {
            let [x, y, z] = [0, 1, 2].map(|k| (w[0] * a[k] + w[1] * b[k] + w[2] * c[k]) as f32);
            places.push(LabelPoint {
                vno: -1,
                x,
                y,
                z,
                ..LabelPoint::default()
            });
        }
    }
    let mut filled = p.label_alloc(places.len() as i32, Some(&label.subject), None)?;
    filled.n_points = places.len() as i32;
    filled.places = places;
    p.put_out(&[b"writing to ", &out[..], b"\n"].concat());
    p.label_write(&filled, out)?;
    Ok(0)
}

/// `--annot-fill-holes surf annot out`: each region without the holes in it, as a volume of the regions' numbers.
pub(super) fn fill_holes(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    let [surface, name, out] = args else {
        return Ok(1);
    };
    let Some(s) = mris_read(p, surface, true)? else {
        return Ok(1);
    };
    let Some(regions) = annotation::as_volume(p, name)? else {
        return Ok(1);
    };
    let n = s.position.len();
    if regions.of.len() != n {
        let fewer = regions.of.len() < n;
        if !p.mode().reproduce() {
            p.note(&FS_2432, "an error");
            let t = format!(
                "ERROR: --annot-fill-holes: the annotation has {} vertices, the surface {n}\n",
                regions.of.len()
            );
            p.put_err(t.as_bytes());
            return Ok(1);
        }
        p.note(
            &FS_2432,
            if fewer {
                "FreeSurfer's crash"
            } else {
                "the first vertices"
            },
        );
        if fewer {
            return Err(Stop::Exit(139));
        }
    }
    let mut all = regions.of.clone();
    all.sort_unstable();
    all.dedup();
    p.put_out(format!("Found {} segids\n", all.len()).as_bytes());
    let threads = p.io_threads();
    let shape = on_surface::measured(p, &s, threads)?;
    let mut filled = vec![0i32; n];
    for region in all {
        let outside: Vec<bool> = regions.of[..n].iter().map(|&v| v != region).collect();
        let pieces = pieces_shown(p, &s, &shape.area, connected(&s.mesh, &outside));
        // the first of the pieces with the most vertices stays outside; the others are holes
        let most = pieces.iter().map(Vec::len).max();
        let Some(k) = pieces.iter().position(|q| Some(q.len()) == most) else {
            p.note(&FS_902, "a region of the whole surface");
            if p.mode().reproduce() {
                return Err(Stop::Exit(139));
            }
            filled.fill(region);
            continue;
        };
        p.put_out(format!("n = {k} {}\n", pieces[k].len()).as_bytes());
        let mut within = vec![true; n];
        for &v in &pieces[k] {
            within[v as usize] = false;
        }
        for (to, within) in filled.iter_mut().zip(within) {
            if within {
                *to = region;
            }
        }
    }
    let mut m = p.mri_alloc_sequence(n as i32, 1, 1, types::INT, 1)?;
    m.voxels = Some(filled.iter().flat_map(|v| v.to_le_bytes()).collect());
    m.ct = p.ctab_deep_copy(regions.table.as_ref());
    p.write_named(&mut m, out)
}

/// The pieces as FreeSurfer tells them (`specs/freesurfer-surfio.md` §132.5, §132.7): a table of the largest area first, then their numbers of vertices.
fn pieces_shown(
    p: &mut Process,
    s: &Surface,
    area: &[f32],
    pieces: Vec<Vec<u32>>,
) -> Vec<Vec<u32>> {
    let mut rows: Vec<(f32, Vec<u32>)> = pieces
        .into_iter()
        .map(|mut list| {
            list.sort_unstable();
            (list.iter().map(|&v| area[v as usize]).sum(), list)
        })
        .collect();
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal));
    let line = b"-------------------------------------\n";
    p.put_out(line);
    for (k, (area, list)) in rows.iter().enumerate() {
        let at = s.position.at(list[0] as usize).map(f64::from);
        let mut row = format!(
            "{k:4}  {:4}    1.0000  {:6}    {}  {:4}  ",
            k + 1,
            list[0],
            text("%6.2f", (*area).into()),
            list.len()
        );
        for (k, v) in at.into_iter().chain([0.0; 3]).enumerate() {
            row.push_str([" ", " ", " ", "   ", " ", " "][k]);
            row.push_str(&text("%5.1f", v));
        }
        row.push('\n');
        p.put_out(row.as_bytes());
    }
    p.put_out(line);
    for (_, list) in &rows {
        p.put_out(format!("{} \n", list.len()).as_bytes());
    }
    rows.into_iter().map(|r| r.1).collect()
}
