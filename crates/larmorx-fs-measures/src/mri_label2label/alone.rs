// SPDX-License-Identifier: Apache-2.0
//! The four options that are programs of their own (`specs/mri_label2label.md` §6).

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_1500, FS_1501, FS_1502};
use larmorx_fs_core::labels::LabelPoint;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read;

use super::surface::crash_or;
use super::{label_of, text};
use crate::on_surface;

/// `--surf-label2mask label surf mask`.
pub(super) fn label_to_mask(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    let [label, surface, out] = args else {
        p.put_out(b"--surf-label2mask label surf mask\n");
        return Ok(1);
    };
    let Some(label) = label_of(p, label)? else {
        return Ok(1);
    };
    let Some(s) = read::mris_read(p, surface, true)? else {
        return Ok(1);
    };
    let Some(mut m) = on_surface::mask(p, &label, s.position.len(), false)? else {
        return Err(crash_or(p, "a label with a vertex beyond the surface"));
    };
    p.mri_write(&mut m, out, -1)
}

/// `--baryfill surf label delta out`: points all over the faces that a label touches (§7.6).
pub(super) fn fill_faces(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    let [surface, label, delta, out] = args else {
        return Ok(1);
    };
    let Some(s) = read::mris_read(p, surface, true)? else {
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

/// `--label-cortex surf aseg keep label [entowm]`.
pub(super) fn label_cortex(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    if args.len() < 4 {
        p.put_out(b"ERROR: when using --label-cortex, the usage is:\n  --label-cortex surf aseg KeepHipAmyg01 outlabel <entowm.mgz>\n");
        return Ok(1);
    }
    later(p, "--label-cortex")
}

/// `--annot-fill-holes surf annot out`.
pub(super) fn fill_holes(p: &mut Process, _args: &[Vec<u8>]) -> Result<i32, Stop> {
    later(p, "--annot-fill-holes")
}

fn later(p: &mut Process, option: &str) -> Result<i32, Stop> {
    let t = format!(
        "mri_label2label: {option} is not in this clean room yet; larmorx-freesurfer has it\n"
    );
    p.put_err(t.as_bytes());
    Ok(1)
}
