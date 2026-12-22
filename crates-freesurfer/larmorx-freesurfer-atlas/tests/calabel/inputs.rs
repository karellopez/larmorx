// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The synthetic atlases of `mri_ca_label`'s probe and tests (track A's relay 79): fs.gca's
//! (`tests/careg/probe.rs`) with neighbour statistics.

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_gca::gca::{GCA_NO_MRF, GIBBS_NEIGHBORS, Nbrs, gca_prior_to_node};
use larmorx_freesurfer_gca::gca_write::gca_write;
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_UCHAR, mri_alloc};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};

/// `calabel_probe statistics <in.gca> <out.gca>`: the atlas with neighbour statistics (the
/// synthetic atlases of fs-careg have none): beside class `n` of a node, neighbour `i` has the
/// node's labels but one (left out when `n + i` is a multiple of 5), the class's own seen
/// (2 + i) / 8 of the time and the others the rest in equal parts. Plain arithmetic: the same file on
/// every platform.
pub fn add_statistics(dir: Option<&Path>, from: &str, to: &str) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let Ok(Some(mut gca)) = gca_read(&mut g, &mut out, &mut err, dir, from) else {
        panic!("no atlas {from}");
    };
    gca.flags &= !GCA_NO_MRF;
    for node in gca.nodes.iter_mut() {
        let labels = node.labels.to_vec();
        for (n, gc) in node.gcs.iter_mut().enumerate() {
            let mut b = Nbrs {
                nlabels: [0; GIBBS_NEIGHBORS],
                labels: Box::new([]),
                label_priors: Box::new([]),
            };
            let (mut ls, mut ps) = (Vec::new(), Vec::new());
            for i in 0..GIBBS_NEIGHBORS {
                let keep: Vec<u16> = labels
                    .iter()
                    .enumerate()
                    .filter(|&(k, _)| k == n || (n + i) % 5 != 0 || k != (n + 1) % labels.len())
                    .map(|(_, &l)| l)
                    .collect();
                let own = (2 + i) as f32 / 8.0;
                let rest = (1.0 - own) / (keep.len().max(2) - 1) as f32;
                b.nlabels[i] = keep.len() as i16;
                for l in keep {
                    ps.push(if l == labels[n] { own } else { rest });
                    ls.push(l);
                }
            }
            b.labels = ls.into();
            b.label_priors = ps.into();
            gc.nbrs = Some(Box::new(b));
        }
    }
    gca_write(&mut g, &mut out, &mut err, dir, &gca, to);
}

/// `calabel_probe noise <in.mgh> <out.mgh>`: the byte image with noise from a linear congruential
/// generator: every voxel above 0 moved by -18 to 18, one in 16 set to 5 to 132 (so that the
/// labels change in the passes over their neighbours). Whole numbers only.
pub fn add_noise(dir: Option<&Path>, from: &str, to: &str) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let env = Environment::from_pairs(std::iter::empty::<(String, String)>());
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let Ok(Some(mut m)) = mri_read_volume(&mut g, &mut out, &mut err, &env, dir, from) else {
        panic!("no image {from}");
    };
    let mut s = 20261222u32;
    let mut next = |n: u32| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (s >> 16) % n
    };
    for z in 0..m.vg.depth {
        for y in 0..m.vg.height {
            for x in 0..m.vg.width {
                let v = mri_get_vox_val(&mut g, &mut err, &m, x, y, z, 0, 0).unwrap_or(0.0) as i32;
                let (shift, other, value) = (next(37) as i32, next(16), next(128) as i32);
                if v == 0 {
                    continue;
                }
                let v = if other == 0 {
                    5 + value
                } else {
                    (v + shift - 18).clamp(1, 255)
                };
                let _ = mri_set_vox_val(&mut g, &mut err, &mut m, x, y, z, 0, v as f32, 0);
            }
        }
    }
    let _ = mri_write(
        &mut g,
        &mut out,
        &mut err,
        &env,
        dir,
        &mut m,
        to,
        None,
        MGZ_INTENT_UNKNOWN,
    );
}

/// `calabel_probe rename <in.gca> <out.gca> <from>:<to>,..`: the atlas with other label numbers
/// (white matter hypointensities, for the options about them).
#[allow(dead_code)]
pub fn rename_labels(dir: Option<&Path>, from: &str, to: &str, pairs: &str) {
    let map: Vec<(u16, u16)> = pairs
        .split(',')
        .map(|p| {
            let (a, b) = p.split_once(':').expect("<from>:<to>");
            (a.parse().expect("a label"), b.parse().expect("a label"))
        })
        .collect();
    let new = |l: &mut u16| {
        if let Some(&(_, b)) = map.iter().find(|&&(a, _)| a == *l) {
            *l = b;
        }
    };
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let Ok(Some(mut gca)) = gca_read(&mut g, &mut out, &mut err, dir, from) else {
        panic!("no atlas {from}");
    };
    for node in gca.nodes.iter_mut() {
        node.labels.iter_mut().for_each(new);
        for gc in node.gcs.iter_mut() {
            if let Some(b) = gc.nbrs.as_mut() {
                b.labels.iter_mut().for_each(new);
            }
        }
    }
    for p in gca.priors.iter_mut() {
        p.labels.iter_mut().for_each(new);
    }
    gca_write(&mut g, &mut out, &mut err, dir, &gca, to);
}

/// `calabel_probe temporal <in.gca> <out.gca>`: the atlas as a temporal lobe's: a label of a prior point
/// without a class at the point's node becomes unknown (`-tl` reads every label's class).
#[allow(dead_code)]
pub fn temporal_atlas(dir: Option<&Path>, from: &str, to: &str) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let Ok(Some(mut gca)) = gca_read(&mut g, &mut out, &mut err, dir, from) else {
        panic!("no atlas {from}");
    };
    let (ph, pd) = (gca.prior_height, gca.prior_depth);
    for i in 0..gca.priors.len() {
        let k = i as i32;
        let p = [k / (ph * pd), k / pd % ph, k % pd];
        let n = gca_prior_to_node(&mut g, &gca, p);
        let labels = gca.node(n[0], n[1], n[2]).labels.to_vec();
        for l in gca.priors[i].labels.iter_mut() {
            if !labels.contains(l) {
                *l = 0;
            }
        }
    }
    gca_write(&mut g, &mut out, &mut err, dir, &gca, to);
}

/// `calabel_probe volumes <dir>`: byte volumes of 32^3 for the options that read labels, from plain
/// arithmetic: `holes.mgh`, two lateral ventricles in white matter, with holes that touch them, and
/// `ones.mgh`, a mask; `stem.mgh`, a brain stem with the fourth ventricle behind it, a closed canal
/// above and the third ventricle over a gap, in left-right, posterior-anterior, inferior-superior
/// order, and `stem_t1.mgh`, an image of it with a dark gap.
#[allow(dead_code)]
pub fn label_volumes(dir: Option<&Path>) {
    let within = |v: i32, a: i32, b: i32| (a..b).contains(&v);
    let holes = |x: i32, y: i32, z: i32| {
        let filled = |x0: i32, x1: i32| within(x, x0, x1) && within(y, 8, 20) && within(z, 8, 20);
        let hole = (within(x, 12, 15) && within(y, 10, 16) && within(z, 10, 16))
            || (within(x, 10, 12) && within(y, 18, 22) && within(z, 10, 12))
            || (within(x, 24, 26) && within(y, 9, 11) && within(z, 9, 11))
            || (x, y, z) == (8, 8, 7);
        if hole {
            0
        } else if filled(8, 12) {
            4
        } else if filled(20, 24) {
            43
        } else if within(x, 4, 28) && within(y, 4, 28) && within(z, 4, 28) {
            2
        } else {
            0
        }
    };
    let stem = |x: i32, y: i32, z: i32| {
        if within(x, 16, 19) && within(y, 15, 20) && within(z, 22, 28) {
            14
        } else if (within(x, 13, 20) && within(y, 5, 10) && within(z, 4, 12))
            || (within(x, 15, 18) && within(y, 12, 14) && within(z, 12, 17))
        {
            15
        } else if within(x, 10, 23) && within(y, 8, 20) && within(z, 3, 24) {
            16
        } else {
            0
        }
    };
    let t1 = |x: i32, y: i32, z: i32| {
        if matches!(stem(x, y, z), 14 | 15) {
            20 + x % 5
        } else if within(x, 16, 19) && within(z, 17, 22) {
            1
        } else {
            40 + (x * 7 + y * 5 + z * 3) % 60
        }
    };
    let ones = |_: i32, _: i32, _: i32| 1;
    let ras = [
        [1.0f32, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0; 3],
    ];
    let coronal = [
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        [0.0, 1.0, 0.0],
        [0.0; 3],
    ];
    type At<'a> = &'a dyn Fn(i32, i32, i32) -> i32;
    let volumes: [(&str, At, [[f32; 3]; 4]); 4] = [
        ("holes.mgh", &holes, coronal),
        ("ones.mgh", &ones, coronal),
        ("stem.mgh", &stem, ras),
        ("stem_t1.mgh", &t1, ras),
    ];
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let env = Environment::from_pairs(std::iter::empty::<(String, String)>());
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    for (name, at, d) in volumes {
        let mut m = mri_alloc(&mut g, &mut out, &mut err, 32, 32, 32, MRI_UCHAR)
            .unwrap_or_else(|_| panic!("a volume"));
        let v = &mut m.vg;
        [v.x_r, v.x_a, v.x_s] = d[0];
        [v.y_r, v.y_a, v.y_s] = d[1];
        [v.z_r, v.z_a, v.z_s] = d[2];
        [v.c_r, v.c_a, v.c_s] = d[3];
        v.ras_good_flag = 1;
        for z in 0..32 {
            for y in 0..32 {
                for x in 0..32 {
                    let l = at(x, y, z) as f32;
                    let _ = mri_set_vox_val(&mut g, &mut err, &mut m, x, y, z, 0, l, 0);
                }
            }
        }
        let _ = mri_write(
            &mut g,
            &mut out,
            &mut err,
            &env,
            dir,
            &mut m,
            name,
            None,
            MGZ_INTENT_UNKNOWN,
        );
    }
}
