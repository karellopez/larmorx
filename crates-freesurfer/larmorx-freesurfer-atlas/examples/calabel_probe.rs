// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The port's side of `validation/probes/fs-calabel` (track A's relay 79): `mri_ca_label`'s steps
//! one at a time, with `fscalabel`'s arguments, ops and output.
//!
//!     calabel_probe <fix|reproduce> <threads> <input> <gca> <transform|none> <op> ...

#[path = "../tests/calabel/inputs.rs"]
mod inputs;

use std::io::Write;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_atlas::mri_ca_label::edit::{edit_amygdala, edit_hippocampus};
use larmorx_freesurfer_atlas::mri_ca_label::temporal::insert_thin_temporal_white_matter;
use larmorx_freesurfer_atlas::mri_ca_label::unlikely::{Posteriors, gca_relabel_unlikely};
use larmorx_freesurfer_atlas::mri_ca_label::{bigvent, insert, ventfix};
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::random::set_random_seed;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_gca::covar::{
    gca_fix_singular_covariance_matrices, gca_regularize_covariance,
};
use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::gcalabel::{Ggca, Io, Labeler, Labels, Values, VoxelMap};
use larmorx_freesurfer_gca::gibbs::{Place, Snapshots};
use larmorx_freesurfer_gca::mean_filter::gca_mean_filter_conditional_densities;
use larmorx_freesurfer_gca::normchan::gca_regularize_conditional_densities;
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::renorm_align::{
    Alignment, gca_compute_renormalization_with_alignment, gca_seq_renormalize_with_alignment,
};
use larmorx_freesurfer_gca::transform::{transform_alloc, transform_invert, transform_read};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::lta::LINEAR_VOX_TO_VOX;
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_INT, Mri, mri_alloc, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_volume::arith::{Pair, mri_copy_frame};

struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    fn f(&mut self, v: f32) {
        for b in v.to_le_bytes() {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

fn fnv_labels(l: &Labels) -> u64 {
    let mut h = Fnv::new();
    for &v in &l.v {
        h.f(v as f32);
    }
    h.0
}

fn fnv_mri(g: &mut Globals, err: &mut dyn Write, m: &Mri) -> u64 {
    let mut h = Fnv::new();
    for n in 0..m.nframes {
        for z in 0..m.vg.depth {
            for y in 0..m.vg.height {
                for x in 0..m.vg.width {
                    h.f(mri_get_vox_val(g, err, m, x, y, z, n, 0).unwrap_or(f32::NAN));
                }
            }
        }
    }
    h.0
}

fn fnv_gca(gca: &Gca) -> u64 {
    let mut h = Fnv::new();
    for n in &gca.nodes {
        for gc in n.gcs.iter() {
            gc.means.iter().for_each(|&v| h.f(v));
            gc.covars.iter().for_each(|&v| h.f(v));
        }
    }
    for p in &gca.priors {
        p.priors.iter().for_each(|&v| h.f(v));
    }
    h.0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "statistics" {
        inputs::add_statistics(None, &args[2], &args[3]);
        return;
    }
    if args.len() == 4 && args[1] == "noise" {
        larmorx_freesurfer_gca::register_io();
        inputs::add_noise(None, &args[2], &args[3]);
        return;
    }
    if args.len() == 3 && args[1] == "volumes" {
        larmorx_freesurfer_gca::register_io();
        inputs::label_volumes(Some(std::path::Path::new(&args[2])));
        return;
    }
    if args.len() == 4 && args[1] == "temporal" {
        inputs::temporal_atlas(None, &args[2], &args[3]);
        return;
    }
    if args.len() == 5 && args[1] == "rename" {
        inputs::rename_labels(None, &args[2], &args[3], &args[4]);
        return;
    }
    if args.len() < 7 {
        eprintln!(
            "usage: calabel_probe <fix|reproduce> <threads> <input> <gca> <transform|none> <op> ..."
        );
        std::process::exit(2);
    }
    let mode = if args[1] == "reproduce" {
        UpstreamDefects::Reproduce
    } else {
        UpstreamDefects::Fix
    };
    let env = Environment::from_pairs(std::env::vars().filter(|(k, _)| {
        matches!(
            k.as_str(),
            "FREESURFER_HOME" | "FS_LICENSE" | "USE_PARTIAL_VOLUME_STUFF"
        )
    }));
    larmorx_freesurfer_gca::register_io();
    let mut g = Globals::new(mode);
    g.threads = args[2].parse().unwrap_or(1);
    g.progname = "mri_ca_label".to_owned();
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let status = match probe(&mut g, &mut out, &mut err, &env, &args[3..]) {
        Ok(()) => 0,
        Err(f) => f.status(),
    };
    g.notices.print(&mut err);
    std::process::exit(i32::from(status));
}

fn probe(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    a: &[String],
) -> Result<(), larmorx_freesurfer_core::log::Fatal> {
    set_random_seed(g, -1);
    diag_init(g, env, out);
    let mut gca = gca_read(g, out, err, None, &a[1])?.expect("the atlas");
    let tmp = mri_read_volume(g, out, err, env, None, &a[0])?.expect("the input");
    let (w, h, d, nf) = (tmp.vg.width, tmp.vg.height, tmp.vg.depth, tmp.nframes);
    let mut mri = mri_alloc_sequence(g, out, err, w, h, d, tmp.mtype, nf)?;
    mri_copy_header(g, out, err, &tmp, Some(&mut mri))?;
    for f in 0..nf {
        mri_copy_frame(g, out, err, Pair::Given(&tmp, &mut mri), f, f)?;
    }
    drop(tmp);
    let mut transform = if a[2] == "none" {
        transform_alloc(g, out, err, LINEAR_VOX_TO_VOX, None)?.expect("the identity")
    } else {
        let mut t = transform_read(g, out, err, env, None, &a[2])?.expect("the transform");
        transform_invert(g, out, err, env, None, &mut t, Some(&mri))?;
        t
    };
    let t0 = Instant::now();
    let (map, vals) = {
        let mut io = Io { g, out, err };
        let map = VoxelMap::new(&mut io, env, &gca, &mut transform, &mri)?;
        let vals = Values::new(&mut io, &mri, gca.ninputs)?;
        (map, vals)
    };
    let _ = writeln!(err, "t map {:.3}", t0.elapsed().as_secs_f64());
    let place = Place { env, dir: None };
    let ggca = Ggca::default();
    let mut lab: Option<(Mri, Labels)> = None;
    let mut ind: Option<Labels> = None;
    let mut prior = 1.0f64;
    let mut it = a[3..].iter();
    macro_rules! arg {
        () => {
            it.next().expect("an op's value")
        };
        ($t:ty) => {
            arg!().parse::<$t>().expect("a number")
        };
    }
    while let Some(op) = it.next() {
        let t0 = Instant::now();
        macro_rules! io {
            () => {
                Io {
                    g: &mut *g,
                    out: &mut *out,
                    err: &mut *err,
                }
            };
        }
        macro_rules! labeler {
            () => {
                Labeler::new(&mut io!(), &gca, &map, &vals)?
            };
        }
        match op.as_str() {
            "mean" => gca_mean_filter_conditional_densities(g, &mut gca, arg!(f64) as f32),
            "regcov" => {
                gca_regularize_covariance(g, out, err, &mut gca, arg!(f64) as f32)?;
            }
            "fixsing" => {
                gca_fix_singular_covariance_matrices(g, out, err, &mut gca)?;
            }
            "label" => {
                if lab.is_none() {
                    let mut m = mri_alloc(g, out, err, w, h, d, MRI_INT)?;
                    mri_copy_header(g, out, err, &mri, Some(&mut m))?;
                    let l = Labels::load(&mut io!(), &m)?;
                    lab = Some((m, l));
                }
                let l = &mut lab.as_mut().expect("the labels").1;
                labeler!().label(&mut io!(), l)?;
                if ind.is_none() {
                    ind = Some(l.clone());
                }
            }
            "loadseg" => {
                let m = mri_read_volume(g, out, err, env, None, arg!())?.expect("a volume");
                let l = Labels::load(&mut io!(), &m)?;
                lab = Some((m, l));
            }
            "int" => {
                let (m, l) = lab.take().expect("labels");
                let mut n = mri_alloc(g, out, err, w, h, d, MRI_INT)?;
                mri_copy_header(g, out, err, &m, Some(&mut n))?;
                l.store(&mut io!(), &mut n)?;
                let l = Labels::load(&mut io!(), &n)?;
                lab = Some((n, l));
            }
            "renorm" => {
                let base = arg!().clone();
                let how = || Alignment::Morph(transform.gcam());
                let mut sc = gca_compute_renormalization_with_alignment(
                    g,
                    out,
                    err,
                    env,
                    None,
                    &mut gca,
                    &mri,
                    how(),
                    None,
                    None,
                    Some(&base),
                    -1,
                )?;
                gca_seq_renormalize_with_alignment(
                    g,
                    out,
                    err,
                    env,
                    None,
                    &mut gca,
                    &mri,
                    how(),
                    None,
                    None,
                    Some(&base),
                    -1,
                    &mut sc,
                )?;
            }
            "regmean" => {
                gca_regularize_conditional_densities(g, &mut gca, arg!(f64) as f32);
            }
            "relabel" => {
                let (t, w) = (arg!(f64), arg!(i32));
                let (m, l) = lab.as_mut().expect("labels");
                let lb = labeler!();
                let mut post = Posteriors::new(map.ext);
                gca_relabel_unlikely(&mut io!(), place, &lb, &mut post, l, ind.as_ref(), t, w, m)?;
            }
            "mark" => {
                let mrf = arg!(i32);
                let l = &lab.as_ref().expect("labels").1;
                let lb = labeler!();
                if mrf != 0 {
                    let m = lb.mark_impossible(l);
                    let _ = writeln!(out, "impossible {mrf} {}", m.iter().filter(|&&b| b).count());
                    let mut h = Fnv::new();
                    m.iter().for_each(|&b| h.f(f32::from(u8::from(b))));
                    let _ = writeln!(out, "mark {:016x}", h.0);
                } else {
                    let n = (0..l.v.len())
                        .filter(|&v| !lb.label_exists(v, l.v[v]))
                        .count();
                    let _ = writeln!(out, "impossible {mrf} {n}");
                }
            }
            "cortex" => {
                let l = &mut lab.as_mut().expect("labels").1;
                labeler!().relabel_cortical_gray_and_white(&mut io!(), l)?;
            }
            "hippo" => {
                let l = &mut lab.as_mut().expect("labels").1;
                let lb = labeler!();
                edit_hippocampus(&mut io!(), &lb, l, ggca)?;
            }
            "amyg" => {
                let l = &mut lab.as_mut().expect("labels").1;
                let lb = labeler!();
                edit_amygdala(&mut io!(), &lb, l, ggca)?;
            }
            "prior" => prior = arg!(f64),
            "post" => {
                let l = &lab.as_ref().expect("labels").1;
                let p = labeler!().image_log_posterior(&mut io!(), l, prior)?;
                let _ = writeln!(out, "post {:016x}", p.to_bits());
            }
            "probs" => {
                let p = labeler!().label_probabilities(&mut io!())?;
                let mut h = Fnv::new();
                p.iter().for_each(|&b| h.f(f32::from(b)));
                let _ = writeln!(out, "probs {:016x}", h.0);
            }
            "gibbs" => {
                let n = arg!(i32);
                let (m, l) = lab.as_mut().expect("labels");
                labeler!().reclassify_using_gibbs_priors(
                    &mut io!(),
                    place,
                    &mri,
                    m,
                    l,
                    n,
                    None,
                    prior,
                    prior,
                    &Snapshots::default(),
                )?;
            }
            "topo" => {
                let (a, b, c) = (arg!(f64), arg!(f64), arg!(f64));
                let (m, l) = lab.as_mut().expect("labels");
                l.store(&mut io!(), m)?;
                labeler!().constrain_label_topology(&mut io!(), &mri, m, l, a, b, c)?;
            }
            "lik" | "topn" | "wmsaprob" => {
                let lb = labeler!();
                let l = || &lab.as_ref().expect("labels").1;
                let m = match op.as_str() {
                    "lik" => lb.likelihood_image(&mut io!(), &mri, l())?,
                    "topn" => {
                        assert_eq!(arg!(i32), 3, "the program's");
                        lb.top_n_probabilities::<3>(&mut io!(), &mri, l())?
                    }
                    _ => lb.wmsa_prior_image(&mut io!(), &mri)?,
                };
                let _ = writeln!(out, "{op} {:016x}", fnv_mri(g, err, &m));
            }
            "nowmsa" => larmorx_freesurfer_atlas::mri_ca_label::wmsa::gca_remove_wmsa(&mut gca),
            "expandvent" | "expandinto" | "expandcortex" => {
                let l = &mut lab.as_mut().expect("labels").1;
                let lb = labeler!();
                match op.as_str() {
                    "expandvent" => lb.expand_ventricle(&mut io!(), l, arg!(i32), ggca)?,
                    "expandinto" => lb.expand_label_into_wm(&mut io!(), l, arg!(i32), ggca)?,
                    _ => lb.expand_cortex(&mut io!(), l, ggca)?,
                }
            }
            "fcd" | "putctx" | "insert" => {
                let (m, l) = lab.as_mut().expect("labels");
                l.store(&mut io!(), m)?;
                match op.as_str() {
                    "fcd" => {
                        let lb = labeler!();
                        insert::gca_check_for_fcds(&mut io!(), &lb, m, ggca)?;
                    }
                    "putctx" => {
                        insert::insert_wm_bet_putctx(&mut io!(), None, m, arg!(i32), None)?;
                    }
                    _ => {
                        let f = mri_read_volume(g, out, err, env, None, arg!())?.expect("a volume");
                        let zero = arg!(i32);
                        let idx: Vec<i32> = arg!()
                            .split(',')
                            .map(|x| x.parse().expect("a label"))
                            .collect();
                        insert::mri_insert_from_seg(&mut io!(), m, &f, &idx, zero)?;
                    }
                }
                *l = Labels::load(&mut io!(), m)?;
            }
            "bigvent" => {
                let l = &mut lab.as_mut().expect("labels").1;
                bigvent::mri_expand_ventricles(&mut io!(), l, &gca, &mri, 10)?;
            }
            "wmsa" => {
                let l = &mut lab.as_mut().expect("labels").1;
                labeler!().label_wm_and_wmsas(&mut io!(), l, ggca)?;
            }
            "ventfix" => {
                let (n, nmax, topo) = (arg!(i32), arg!(i32), arg!(i32));
                let (m, l) = lab.as_mut().expect("labels");
                l.store(&mut io!(), m)?;
                *m = ventfix::fix_aseg_ps(&mut io!(), env, m, &mri, n, nmax, topo)?;
                *l = Labels::load(&mut io!(), m)?;
            }
            "tl" => {
                let tl = gca_read(g, out, err, None, arg!())?.expect("an atlas");
                let tm = VoxelMap::new(&mut io!(), env, &tl, &mut transform, &mri)?;
                let tv = Values::new(&mut io!(), &mri, tl.ninputs)?;
                let l = &mut lab.as_mut().expect("labels").1;
                let lb = labeler!();
                let tb = Labeler::new(&mut io!(), &tl, &tm, &tv)?;
                insert_thin_temporal_white_matter(&mut io!(), &tb, &lb, l, ggca)?;
            }
            "wmseg" => {
                let f = mri_read_volume(g, out, err, env, None, arg!())?.expect("a volume");
                let fixed = arg!(i32) != 0;
                let l = &mut lab.as_mut().expect("labels").1;
                let lb = labeler!();
                let fx = insert::insert_wm_segmentation(&mut io!(), &lb, l, &f, fixed)?;
                let mut h = Fnv::new();
                match fx {
                    Some(v) => v.iter().for_each(|&b| h.f(f32::from(u8::from(b)))),
                    None => l.v.iter().for_each(|_| h.f(0.0)),
                }
                let _ = writeln!(out, "fixed {:016x}", h.0);
            }
            "hash" => {
                let (m, l) = lab.as_ref().expect("labels");
                let _ = writeln!(out, "labels {:016x} type {}", fnv_labels(l), m.mtype);
            }
            "gcahash" => {
                let _ = writeln!(out, "gca {:016x}", fnv_gca(&gca));
            }
            "write" => {
                let name = arg!().clone();
                let (m, l) = lab.as_mut().expect("labels");
                l.store(&mut io!(), m)?;
                mri_write(g, out, err, env, None, m, &name, None, MGZ_INTENT_UNKNOWN)?;
            }
            _ => {
                let _ = writeln!(err, "calabel_probe: unknown op {op}");
                std::process::exit(2);
            }
        }
        let _ = out.flush();
        let _ = writeln!(err, "t {op} {:.3}", t0.elapsed().as_secs_f64());
    }
    Ok(())
}
