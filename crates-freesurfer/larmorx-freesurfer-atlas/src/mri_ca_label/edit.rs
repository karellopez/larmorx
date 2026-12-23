// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The rules that edit the hippocampus and the amygdala: `edit_hippocampus`, `edit_amygdala` and
//! `distance_to_label` (`mri_ca_label/mri_ca_label.cpp` 2374-3243 of FreeSurfer 8.2.0; queue item
//! 3.6-08, track A's relay 79).
//!
//! `Ggca_x`, `Ggca_y`, `Ggca_z` (`-debug_voxel`): each change of that voxel is printed.

// FreeSurfer's names of the labels in patterns
#![allow(non_upper_case_globals)]

use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_gca::gcalabel::{Extent, Ggca, Io, Labeler, Labels, Nearest};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_volume::cma::{
    Left_Amygdala, Left_Cerebral_Cortex, Left_Cerebral_White_Matter, Left_Hippocampus,
    Left_Inf_Lat_Vent, Left_Lateral_Ventricle, Right_Amygdala, Right_Cerebral_Cortex,
    Right_Cerebral_White_Matter, Right_Hippocampus, Right_Inf_Lat_Vent, Right_Lateral_Ventricle,
    is_unknown,
};

/// `MIN_UNKNOWN`: the run of unknown voxels under a hippocampal one that makes it cortex.
const MIN_UNKNOWN: i32 = 5;

/// `distance_to_label(mri, label, x, y, z, dx, dy, dz, max_dist)`: the steps to the first voxel of
/// `label` along a direction (the index tables clamp it at the faces); `max_dist + 1` without one.
fn distance_to_label(
    v: &[i32],
    e: Extent,
    label: i32,
    [x, y, z]: [i32; 3],
    [dx, dy, dz]: [i32; 3],
    max_dist: i32,
) -> i32 {
    for d in 1..=max_dist {
        if v[e.clamped(x + d * dx, y + d * dy, z + d * dz)] == label {
            return d;
        }
    }
    max_dist + 1
}

/// `label at (x, y, z) changed from <old> to <new>` for the voxel to report on.
fn report(io: &mut Io, ggca: Ggca, p: [i32; 3], old: i32, new: i32) {
    if ggca.at(p[0], p[1], p[2]) {
        let _ = writeln!(
            io.out,
            "label at ({}, {}, {}) changed from {} to {}",
            p[0],
            p[1],
            p[2],
            cma_label_to_name(old),
            cma_label_to_name(new)
        );
    }
}

/// `f(voxel, its place)` over the volume in FreeSurfer's order (z, then y, then x: the linear one).
fn each(e: Extent, mut f: impl FnMut(usize, [i32; 3]) -> Result<(), Fatal>) -> Result<(), Fatal> {
    let mut v = 0;
    for z in 0..e.d {
        for y in 0..e.h {
            for x in 0..e.w {
                f(v, [x, y, z])?;
                v += 1;
            }
        }
    }
    Ok(())
}

/// `edit_hippocampus(mri_inputs, mri_labeled, gca, transform, mri_fixed)` on `labs`, step by step
/// (each step reads the labels the step before it left, and its own changes where FreeSurfer's
/// working copy holds them):
///
/// 1. where the node has a hippocampal class: cortex medial to a lateral ventricle becomes
///    hippocampus; hippocampus enclosed by white matter (and not twice as likely) becomes white
///    matter;
/// 2. twice: hippocampus closer to the white matter above than to hippocampus, with cortex below
///    nearer than white matter, becomes cortex (not where a ventricle lies below nearer than cortex);
/// 3. three times: cortex with hippocampus within 2 above and white matter within 3 below becomes
///    hippocampus;
/// 4. hippocampus over a run of 5 unknown voxels becomes cortex;
/// 5. hippocampus under a run of 3 white matter voxels under 2 of hippocampus becomes cortex;
/// 6. until nothing changes: cortex with 20 hippocampal voxels around it becomes hippocampus;
/// 7. until nothing changes: cortex beside a run of 8 left hippocampal voxels becomes hippocampus.
///    (The right side's rule looks for the run through the cortical voxel itself, so it never
///    applies; its rows are kept as FreeSurfer has them.)
///
/// Prints `<n> hippocampal voxels changed.`.
pub fn edit_hippocampus<'a>(
    io: &mut Io,
    lab: &Labeler<'a>,
    labs: &mut Labels,
    ggca: Ggca,
) -> Result<(), Fatal> {
    let e = labs.ext;
    let mut near = Nearest::default();
    let mut tmp = labs.clone();
    let mut total = 0i32;
    // step 1
    each(e, |v, p| {
        if !lab.node_has(v, Left_Hippocampus) && !lab.node_has(v, Right_Hippocampus) {
            return Ok(());
        }
        let [x, y, z] = p;
        let label = labs.v[v];
        let medial = match label {
            // medial is in the negative x direction on the left, the positive one on the right
            Left_Lateral_Ventricle | Left_Inf_Lat_Vent => {
                Some((x - 1, Left_Cerebral_Cortex, Left_Hippocampus))
            }
            Right_Lateral_Ventricle | Right_Inf_Lat_Vent => {
                Some((x + 1, Right_Cerebral_Cortex, Right_Hippocampus))
            }
            _ => None,
        };
        if let Some((xi, cortex, hippo)) = medial {
            let xi = xi.clamp(0, e.w - 1);
            let u = e.at(xi, y, z);
            if labs.v[u] == cortex && lab.label_exists(u, hippo) {
                report(io, ggca, [xi, y, z], cortex, hippo);
                tmp.set(u, hippo);
                total += 1;
            }
            return Ok(());
        }
        let wm = match label {
            Left_Hippocampus => Left_Cerebral_White_Matter,
            Right_Hippocampus => Right_Cerebral_White_Matter,
            _ => return Ok(()),
        };
        let pwm = lab.label_probability(io, &mut near, v, wm)?;
        let phippo = lab.label_probability(io, &mut near, v, label)?;
        if phippo > larmorx_freesurfer_core::sse::mul(2.0, pwm) {
            return Ok(());
        }
        let dist = |d: [i32; 3], m: i32| distance_to_label(&labs.v, e, wm, p, d, m);
        let (dleft, dright) = (dist([-1, 0, 0], 3), dist([1, 0, 0], 3));
        let dup = dist([0, -1, 0], 2);
        let (dpos, dant) = (dist([0, 0, -1], 3), dist([0, 0, 1], 3));
        if ((dpos <= 2 && dant <= 2)
            || (dleft <= 2 && dright <= 2)
            || (dup <= 1 && (dleft == 1 || dright == 1)))
            && lab.label_exists(v, wm)
        {
            total += 1;
            tmp.set(v, wm);
        }
        Ok(())
    })?;
    labs.v.copy_from_slice(&tmp.v);
    // step 2 (tmp is read and changed in place)
    for _ in 0..2 {
        each(e, |v, p| {
            // the left side looks 2 voxels down for white matter, the right side 3
            let (wm, cortex, vents, far) = match tmp.v[v] {
                Left_Hippocampus => (
                    Left_Cerebral_White_Matter,
                    Left_Cerebral_Cortex,
                    [Left_Lateral_Ventricle, Left_Inf_Lat_Vent],
                    2,
                ),
                Right_Hippocampus => (
                    Right_Cerebral_White_Matter,
                    Right_Cerebral_Cortex,
                    [Right_Lateral_Ventricle, Right_Inf_Lat_Vent],
                    3,
                ),
                _ => return Ok(()),
            };
            let hippo = tmp.v[v];
            let down = |l: i32, m: i32| distance_to_label(&tmp.v, e, l, p, [0, 1, 0], m);
            let up = |l: i32| distance_to_label(&tmp.v, e, l, p, [0, -1, 0], 3);
            let ddown = down(wm, far);
            let dup = up(wm);
            let ddown_gray = down(cortex, 3);
            let dup_hippo = up(hippo);
            let ddown_ventricle = down(vents[0], 3).min(down(vents[1], 3));
            // gray should never be superior to ventricle
            if ddown_ventricle < ddown_gray {
                return Ok(());
            }
            if dup < dup_hippo && ddown > ddown_gray && lab.label_exists(v, cortex) {
                total += 1;
                tmp.set(v, cortex);
            }
            Ok(())
        })?;
        labs.v.copy_from_slice(&tmp.v);
    }
    // step 3
    for _ in 0..3 {
        each(e, |v, p| {
            let (wm, hippo) = match tmp.v[v] {
                Left_Cerebral_Cortex => (Left_Cerebral_White_Matter, Left_Hippocampus),
                Right_Cerebral_Cortex => (Right_Cerebral_White_Matter, Right_Hippocampus),
                _ => return Ok(()),
            };
            let ddown = distance_to_label(&labs.v, e, wm, p, [0, 1, 0], 3);
            let dup = distance_to_label(&labs.v, e, hippo, p, [0, -1, 0], 2);
            if dup <= 2 && ddown <= 3 && lab.label_exists(v, hippo) {
                total += 1;
                tmp.set(v, hippo);
            }
            Ok(())
        })?;
        labs.v.copy_from_slice(&tmp.v);
    }
    let is_hippo = |l: i32| l == Left_Hippocampus || l == Right_Hippocampus;
    let cortex_of = |l: i32| {
        if l == Left_Hippocampus {
            Left_Cerebral_Cortex
        } else {
            Right_Cerebral_Cortex
        }
    };
    let cortex_possible = |v: usize| {
        lab.label_exists(v, Left_Cerebral_Cortex) || lab.label_exists(v, Right_Cerebral_Cortex)
    };
    let edited = |io: &mut Io, p: [i32; 3], old: i32, new: i32| {
        if ggca.at(p[0], p[1], p[2]) {
            let _ = writeln!(
                io.out,
                "({}, {}, {}) {} changed to {} in edit_hippocampus",
                p[0],
                p[1],
                p[2],
                cma_label_to_name(old),
                cma_label_to_name(new)
            );
        }
    };
    // step 4
    each(e, |v, p| {
        let label = tmp.v[v];
        if !is_hippo(label) {
            return Ok(());
        }
        let mut was_unknown = 0;
        for i in 1..=MIN_UNKNOWN + 3 {
            let o = tmp.v[e.clamped(p[0], p[1] + i, p[2])];
            if is_hippo(o) {
                was_unknown = 0;
                continue;
            }
            if !is_unknown(o) {
                break;
            }
            was_unknown += 1;
            if was_unknown >= MIN_UNKNOWN {
                break;
            }
        }
        if was_unknown >= MIN_UNKNOWN && cortex_possible(v) {
            total += 1;
            tmp.set(v, cortex_of(label));
            edited(io, p, label, tmp.v[v]);
        }
        Ok(())
    })?;
    // step 5
    each(e, |v, p| {
        let label = tmp.v[v];
        if is_hippo(label) && run_above(&tmp, p, is_hippo) && cortex_possible(v) {
            total += 1;
            tmp.set(v, cortex_of(label));
            edited(io, p, label, tmp.v[v]);
        }
        Ok(())
    })?;
    // step 6: tmp's changes of steps 4 and 5 reach labs at the end of the first round
    loop {
        let mut nchanged = 0;
        each(e, |v, p| {
            let label = labs.v[v];
            let hippo = match label {
                Left_Cerebral_Cortex => Left_Hippocampus,
                Right_Cerebral_Cortex => Right_Hippocampus,
                _ => return Ok(()),
            };
            if !lab.label_exists(v, Left_Hippocampus) && !lab.label_exists(v, Right_Hippocampus) {
                return Ok(());
            }
            if labs.count_nbhd(p[0], p[1], p[2], hippo) >= 20 {
                nchanged += 1;
                total += 1;
                report(io, ggca, p, label, hippo);
                tmp.set(v, hippo);
            }
            Ok(())
        })?;
        labs.v.copy_from_slice(&tmp.v);
        if nchanged == 0 {
            break;
        }
    }
    // step 7 (labs changed in place; tmp stays as step 6 left it)
    loop {
        let mut nchanged = 0;
        let mut v = 0;
        for z in 0..e.d {
            for y in 0..e.h {
                for x in 0..e.w {
                    let label = labs.v[v];
                    v += 1;
                    let (cortex, step, src) = match label {
                        Left_Hippocampus => (Left_Cerebral_Cortex, -1, &labs.v),
                        Right_Hippocampus => (Right_Cerebral_Cortex, 1, &tmp.v),
                        _ => continue,
                    };
                    let u = e.clamped(x + 1, y, z);
                    if src[u] != cortex {
                        continue;
                    }
                    if (0..8).any(|i| labs.v[e.clamped(x + step * i, y, z)] != label) {
                        continue;
                    }
                    if !lab.label_exists(u, label) {
                        continue;
                    }
                    nchanged += 1;
                    total += 1;
                    report(io, ggca, e.xyz(u), cortex, label);
                    labs.set(u, label);
                }
            }
        }
        if nchanged == 0 {
            break;
        }
    }
    let _ = writeln!(io.out, "{total} hippocampal voxels changed.");
    Ok(())
}

/// Whether the 10 voxels above `p` hold a run of 3 white matter voxels and, after it, a run of 2
/// that `is` takes.
fn run_above(labs: &Labels, p: [i32; 3], is: impl Fn(i32) -> bool) -> bool {
    let e = labs.ext;
    let (mut found_wm, mut found) = (false, false);
    let (mut was_wm, mut was) = (0, 0);
    for i in 1..=10 {
        let o = labs.v[e.clamped(p[0], p[1] - i, p[2])];
        if found_wm {
            if is(o) {
                was += 1;
                if was >= 2 {
                    found = true;
                }
            } else {
                was = 0;
            }
        } else if o == Right_Cerebral_White_Matter || o == Left_Cerebral_White_Matter {
            was_wm += 1;
            if was_wm >= 3 {
                found_wm = true;
            }
        } else {
            was_wm = 0;
        }
    }
    found_wm && found
}

/// `edit_amygdala(mri_inputs, mri_labeled, gca, transform, mri_fixed)` on `labs`: an amygdala voxel
/// under a run of 3 white matter voxels under 2 of amygdala becomes its side's cortex where the
/// voxel's prior has it (the changes read by the voxels after it); `<n> amygdala voxels changed.`.
/// (The report of `-debug_voxel` names the new label twice, as FreeSurfer's.)
pub fn edit_amygdala(
    io: &mut Io,
    lab: &Labeler,
    labs: &mut Labels,
    ggca: Ggca,
) -> Result<(), Fatal> {
    let e = labs.ext;
    let mut n = 0i32;
    each(e, |v, p| {
        let label = match labs.v[v] {
            Left_Amygdala => Left_Cerebral_Cortex,
            Right_Amygdala => Right_Cerebral_Cortex,
            _ => return Ok(()),
        };
        let amygdala = |l: i32| l == Left_Amygdala || l == Right_Amygdala;
        if run_above(labs, p, amygdala) && lab.label_exists(v, label) {
            n += 1;
            labs.set(v, label);
            if ggca.at(p[0], p[1], p[2]) {
                let _ = writeln!(
                    io.out,
                    "({}, {}, {}) {} changed to {} in edit_amygdala",
                    p[0],
                    p[1],
                    p[2],
                    cma_label_to_name(label),
                    cma_label_to_name(labs.v[v])
                );
            }
        }
        Ok(())
    })?;
    let _ = writeln!(io.out, "{n} amygdala voxels changed.");
    Ok(())
}
