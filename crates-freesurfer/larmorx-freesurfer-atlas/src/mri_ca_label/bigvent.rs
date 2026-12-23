// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Enlarged ventricles (`-bigventricles`): `MRIexpandVentricles`
//! (`mri_ca_label/mri_ca_label.cpp` 4571-4695 of FreeSurfer 8.2.0; queue item 3.6-08, track A's
//! relay 80).

use std::collections::HashMap;

use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::gcalabel::{Io, Labels};
use larmorx_freesurfer_gca::gibbs::dilate_marks;
use larmorx_freesurfer_gca::histoscale::{gca_label_mean, gca_label_var};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_volume::cma::{
    CSF, Left_Inf_Lat_Vent, Left_Lateral_Ventricle, Right_Inf_Lat_Vent, Right_Lateral_Ventricle,
    Third_Ventricle, Unknown, is_lat_vent,
};

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    format_double(fmt, x).unwrap_or_default()
}

/// `MRIexpandVentricles(mri, mri, gca, mri_inputs, n)`: the lateral and inferior lateral ventricles
/// grown `n` times by the voxels around them, but unknown, CSF and third ventricle ones, whose value
/// (the first input's) is more than twice nearer to the ventricles' mean in the image (in its
/// standard deviations) than to their own label's mean over the atlas (in its). Each voxel added
/// then takes the ventricle with the most voxels within `n` voxels of it, among the labels as they
/// are changed, x then y then z (left and right lateral, third, left and right inferior; on equal
/// counts the later in that list). Prints the threshold line and `adding <n> ventricular labels`
/// (the last growth's count).
pub fn mri_expand_ventricles(
    io: &mut Io,
    labs: &mut Labels,
    gca: &Gca,
    mri_inputs: &Mri,
    n: i32,
) -> Result<(), Fatal> {
    let e = labs.ext;
    let mut vent: Vec<u8> = labs.v.iter().map(|&l| u8::from(is_lat_vent(l))).collect();
    let orig = vent.clone();
    let mut val = Vec::with_capacity(e.n());
    let rd = mri_inputs.frame_reader(0);
    for z in 0..e.d {
        for y in 0..e.h {
            for x in 0..e.w {
                val.push(match rd.as_ref().and_then(|r| r.get(x, y, z)) {
                    Some(f) => f,
                    None => mri_get_vox_val(io.g, io.err, mri_inputs, x, y, z, 0, 0)?,
                });
            }
        }
    }
    // MRImeanAndStdInLabel: the sums in FreeSurfer's order (x, y, z)
    let (mut sum, mut sq, mut nvox) = (0.0f64, 0.0f64, 0i32);
    for x in 0..e.w {
        for y in 0..e.h {
            for z in 0..e.d {
                let v = e.at(x, y, z);
                if vent[v] != 0 {
                    sum = sse::add64(sum, f64::from(val[v]));
                    sq = sse::add64(sq, f64::from(sse::mul(val[v], val[v])));
                    nvox += 1;
                }
            }
        }
    }
    let nvox = f64::from(nvox.max(1));
    let mean = sse::div64(sum, nvox);
    let std = sse::sqrt64(sse::sub64(sse::div64(sq, nvox), sse::mul64(mean, mean)));
    let thresh = sse::add64(mean, sse::mul64(0.5, std));
    let _ = writeln!(
        io.out,
        "expanding ventricles using {} + 0.5 * {} = {} as threshold",
        cf("%2.1f", mean),
        cf("%2.1f", std),
        cf("%2.1f", thresh)
    );
    let excluded = |l: i32| l == Unknown || l == CSF || l == Third_Ventricle;
    // each label's mean and standard deviation over the atlas (the first input's), once asked for
    let mut stats: HashMap<i32, (f32, f32)> = HashMap::new();
    let mut nadded = 0;
    for _ in 0..n {
        let mut dilated = vent.clone();
        dilate_marks(&mut dilated, e);
        nadded = 0;
        for v in 0..e.n() {
            if dilated[v] == vent[v] || excluded(labs.v[v]) {
                continue;
            }
            let l = labs.v[v];
            let (m, s) = *stats.entry(l).or_insert_with(|| {
                (
                    gca_label_mean(io.g, gca, l)[0],
                    sse::sqrt64(f64::from(gca_label_var(io.g, gca, l)[0])) as f32,
                )
            });
            let d = sse::div64(sse::sub64(f64::from(val[v]), mean), std);
            let vdist = sse::sqrt64(sse::mul64(d, d)) as f32;
            let d = sse::div(sse::sub(val[v], m), s);
            let ldist = sse::sqrt64(f64::from(sse::mul(d, d))) as f32;
            if f64::from(vdist) < sse::mul64(0.5, f64::from(ldist)) {
                nadded += 1;
                // the voxel is outside `vent` as it was dilated: the others' tests do not change
                dilated[v] = 2;
            }
        }
        for (a, b) in vent.iter_mut().zip(&dilated) {
            *a |= u8::from(*b == 2);
        }
    }
    let _ = writeln!(io.out, "adding {nadded} ventricular labels");
    for x in 0..e.w {
        for y in 0..e.h {
            for z in 0..e.d {
                let v = e.at(x, y, z);
                if vent[v] == 0 || orig[v] != 0 {
                    continue;
                }
                let [lh, lhi, rh, rhi, third] = labs.in_nbhd(
                    [x, y, z],
                    n,
                    [
                        Left_Lateral_Ventricle,
                        Left_Inf_Lat_Vent,
                        Right_Lateral_Ventricle,
                        Right_Inf_Lat_Vent,
                        Third_Ventricle,
                    ],
                );
                let label = if lh > rh && lh > third && lh > lhi && lh > rhi {
                    Left_Lateral_Ventricle
                } else if rh > third && rh > lhi && rh > rhi {
                    Right_Lateral_Ventricle
                } else if third > lhi && third > rhi {
                    Third_Ventricle
                } else if lhi > rhi {
                    Left_Inf_Lat_Vent
                } else {
                    Right_Inf_Lat_Vent
                };
                labs.set(v, label);
            }
        }
    }
    Ok(())
}
