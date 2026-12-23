// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The options about white matter hypointensities: `GCAremoveWMSA` (`-nowmsa`;
//! `mri_ca_label/mri_ca_label.cpp` 4495-4567 of FreeSurfer 8.2.0; queue item 3.6-08, track A's
//! relay 79) and `replace_cortex_far_from_surface_with_wmsa` (`-wmsa` with `-surf`; 4697-4816,
//! relay 80). `-wmsa`'s own search is fs.gca's (`larmorx_freesurfer_gca::label_wmsa`).

use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::gcalabel::{Extent, Ggca, Io, Values, fzero};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::surfmri::compute_distance_to_surface;
use larmorx_freesurfer_volume::cma::{
    Left_Cerebral_Cortex, Left_Cerebral_White_Matter, Left_WM_hypointensities,
    Right_Cerebral_Cortex, Right_Cerebral_White_Matter, Right_WM_hypointensities, is_cortex,
    is_hypo,
};
use larmorx_freesurfer_volume::frames::mri_clone_different_type;
use larmorx_freesurfer_volume::labels::mri_mean_in_label_multispectral;

use super::insert::whole_labels;

/// `GCAremoveWMSA(gca)`: at each prior point the first hypointensity label's prior made 1e-10 and
/// the priors divided by their sum; at each node the first hypointensity class's means made
/// -10,000.
pub fn gca_remove_wmsa(gca: &mut Gca) {
    for p in gca.priors.iter_mut() {
        let nl = (p.nlabels.max(0) as usize)
            .min(p.labels.len())
            .min(p.priors.len());
        let Some(n) = p.labels[..nl].iter().position(|&l| is_hypo(i32::from(l))) else {
            continue;
        };
        p.priors[n] = 1e-10;
        let mut total = 0.0f64;
        for &x in &p.priors[..nl] {
            total = sse::add64(total, f64::from(x));
        }
        if !fzero(total) {
            for x in p.priors[..nl].iter_mut() {
                *x = sse::div64(f64::from(*x), total) as f32;
            }
        }
    }
    let ninputs = gca.ninputs.max(0) as usize;
    for node in gca.nodes.iter_mut() {
        let nl = (node.nlabels.max(0) as usize)
            .min(node.labels.len())
            .min(node.gcs.len());
        if let Some(n) = node.labels[..nl]
            .iter()
            .position(|&l| is_hypo(i32::from(l)))
        {
            let m = &mut node.gcs[n].means;
            let k = ninputs.min(m.len());
            m[..k].fill(-1e4);
        }
    }
}

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    format_double(fmt, x).unwrap_or_default()
}

/// `replace_cortex_far_from_surface_with_wmsa(mri_inputs, mri, mri, mris_lh, mris_rh)`: a cortex
/// voxel more than 1.5 mm inside either surface whose values are nearer to the hypointensities'
/// mean in the image than to the cortex's and the white matter's (each the mean of the two sides'
/// means) becomes the hypointensity of its side. Prints how many.
#[allow(clippy::too_many_arguments)]
pub fn replace_cortex_far_from_surface_with_wmsa(
    io: &mut Io,
    env: &Environment,
    sg: &mut SurfGlobals,
    mri_inputs: &Mri,
    mri: &mut Mri,
    surfaces: [&mut Mris; 2],
    vals: &Values,
    ggca: Ggca,
) -> Result<(), Fatal> {
    let mut dists = Vec::with_capacity(2);
    for s in surfaces {
        let mut d = mri_clone_different_type(io.g, io.out, io.err, mri, MRI_FLOAT)?;
        let mut sio = larmorx_freesurfer_surf::coords::Io {
            out: &mut *io.out,
            err: &mut *io.err,
            env,
        };
        compute_distance_to_surface(io.g, sg, &mut sio, s, Some(&mut d), mri.vg.xsize)?;
        dists.push(d);
    }
    let nf = mri_inputs.nframes.max(0);
    let mut mean = |l: i32, r: i32| -> Result<Vec<f32>, Fatal> {
        let mut side = |label: i32| {
            mri_mean_in_label_multispectral(io.g, io.out, io.err, mri_inputs, mri, label)?
                .ok_or(Fatal::Exit(139))
        };
        let (a, b) = (side(l)?, side(r)?);
        Ok((1..=nf)
            .map(|f| sse::mul(sse::add(a.relt(f, 1), b.relt(f, 1)), 0.5))
            .collect())
    };
    let gm = mean(Left_Cerebral_Cortex, Right_Cerebral_Cortex)?;
    let wm = mean(Left_Cerebral_White_Matter, Right_Cerebral_White_Matter)?;
    let wmsa = mean(Left_WM_hypointensities, Right_WM_hypointensities)?;
    let dist = |m: &[f32], v: &[f32]| {
        let mut t = 0.0f32;
        for (&a, &b) in m.iter().zip(v) {
            let d = sse::sub(a, b);
            t = sse::add(t, sse::mul(d, d));
        }
        t
    };
    let e = Extent::of(mri);
    let labs = whole_labels(io, mri)?;
    let mut nchanged = 0;
    for x in 0..e.w {
        for y in 0..e.h {
            for z in 0..e.d {
                let v = e.at(x, y, z);
                let label = labs[v];
                if !is_cortex(label) {
                    continue;
                }
                let here = ggca.at(x, y, z);
                let mut d = [0.0f32; 2];
                for (d, m) in d.iter_mut().zip(&dists) {
                    *d = mri_get_vox_val(io.g, io.err, m, x, y, z, 0, 0)?;
                }
                let surf = || {
                    format!(
                        "{}, {}",
                        cf("%2.1f", f64::from(d[0])),
                        cf("%2.1f", f64::from(d[1]))
                    )
                };
                if !d.iter().any(|&d| f64::from(d) < -1.5) {
                    if here {
                        let _ = writeln!(
                            io.out,
                            "voxel ({x}, {y}, {z}) is not interior to surface and not changed (surf dists {})",
                            surf()
                        );
                    }
                    continue;
                }
                let val = vals.at(v);
                let (dw, dl, dg) = (dist(&wm, val), dist(&wmsa, val), dist(&gm, val));
                let ints = || {
                    let f = |x: f32| cf("%2.0f", f64::from(x));
                    format!("{}, {}, {}", f(dw), f(dg), f(dl))
                };
                if dl < dg && dl < dw {
                    nchanged += 1;
                    let new = if label == Left_Cerebral_Cortex {
                        Left_WM_hypointensities
                    } else {
                        Right_WM_hypointensities
                    };
                    if here {
                        let _ = writeln!(
                            io.out,
                            "voxel ({x}, {y}, {z}) is interior to surface and changed to {} (int dists {}, surf dists {})",
                            cma_label_to_name(new),
                            ints(),
                            surf()
                        );
                    }
                    mri_set_vox_val(io.g, io.err, mri, x, y, z, 0, new as f32, 0)?;
                } else if here {
                    let _ = writeln!(
                        io.out,
                        "voxel ({x}, {y}, {z}) is interior to surface but not changed (int dists {}, surf dists {})",
                        ints(),
                        surf()
                    );
                }
            }
        }
    }
    let _ = writeln!(
        io.out,
        "{nchanged} voxels interior to surface changed from cortex to WMSA"
    );
    Ok(())
}
