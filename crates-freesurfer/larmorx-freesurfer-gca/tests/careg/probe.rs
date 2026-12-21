// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The port's side of `validation/probes/fs-careg/` (track A's relay 64), shared by the example
//! `careg_probe` and the test `careg_official`: `mri_ca_register`'s default set-up (the input
//! masked by `-mask`, the atlas without its Gibbs priors and with unified variances, `-T`'s
//! transform inverted, `GCAMalloc` on the prior grid, `GCAMinit` from the atlas), then the probe's
//! ops in order, printing what `fscareg` prints (`fscareg.cpp` lists the ops and the dump's
//! layout); and [`small_inputs`], a small synthetic atlas, image and transform.

#![allow(dead_code)]

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_filter::conv::{mri_convolve_gaussian, mri_gaussian1d};
use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::gcam::{
    CURRENT_POSITIONS, Gcam, GcamNode, ORIGINAL_POSITIONS, gcam_alloc,
    gcam_compute_metric_properties, gcam_compute_original_properties, gcam_copy_node_positions,
    gcam_read, gcam_store_metric_properties,
};
use larmorx_freesurfer_gca::gcam_energy::{
    GCAM_IGNORE_LIKELIHOOD, gcam_compute_sse, gcam_jacobian_energy, gcam_label_energy,
    gcam_log_likelihood_energy, gcam_smoothness_energy,
};
use larmorx_freesurfer_gca::gcam_fots::gcam_find_optimal_time_step;
use larmorx_freesurfer_gca::gcam_gradient::{gcam_compute_gradient, gcam_compute_rms};
use larmorx_freesurfer_gca::gcam_init::{
    GcLocator, gca_unify_variance, gcam_compute_max_prior_labels, gcam_init,
};
use larmorx_freesurfer_gca::gcam_label::gcam_label_term;
use larmorx_freesurfer_gca::gcam_parms::{GCAM_INTEGRATE_BOTH, GcamParms};
use larmorx_freesurfer_gca::gcam_register::{gcam_register, gcam_register_level};
use larmorx_freesurfer_gca::gcam_step::{
    gcam_apply_gradient, gcam_clear_momentum, gcam_undo_gradient,
};
use larmorx_freesurfer_gca::gcam_terms::{
    gcam_clear_gradient, gcam_jacobian_term, gcam_log_likelihood_term, gcam_smoothness_term,
};
use larmorx_freesurfer_gca::gcam_unfold::gcam_remove_negative_nodes;
use larmorx_freesurfer_gca::gcam_write::gcam_write;
use larmorx_freesurfer_gca::histoscale::gca_free_gibbs;
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::renorm_linear::gca_build_most_likely_volume_for_structure;
use larmorx_freesurfer_gca::transform::{transform_alloc, transform_invert, transform_read};
use larmorx_freesurfer_io::mriio::mri_read;
use larmorx_freesurfer_mri::lta::LINEAR_VOX_TO_VOX;
use larmorx_freesurfer_mri::mri::{Mri, mri_alloc_sequence, mri_copy_header};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_volume::arith::{Pair, mri_clone, mri_copy_frame};
use larmorx_freesurfer_volume::mriset::mri_mask;

/// Why the probe stopped before its ops ended.
pub enum Stop {
    /// FreeSurfer's code ended the program.
    Fatal(Fatal),
    /// The probe's own refusal (`fscareg: <what>`, status 2; `not ported`: status 3).
    Probe(&'static str),
    NotPorted(String),
}

impl From<Fatal> for Stop {
    fn from(f: Fatal) -> Stop {
        Stop::Fatal(f)
    }
}

fn need<T>(v: Option<T>, what: &'static str) -> Result<T, Stop> {
    v.ok_or(Stop::Probe(what))
}

/// `MIN_WM_VAL` (`include/mri.h`): `-mask` clears the input where the mask is below it.
const MIN_WM_VAL: i32 = 5;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0100_0000_01b3;

fn fnv(h: &mut u64, b: &[u8]) {
    for &x in b {
        *h ^= u64::from(x);
        *h = h.wrapping_mul(PRIME);
    }
}

/// The field names and sizes of a node's record (fscareg.cpp's `FIELDS`).
const FIELDS: &[(&str, usize)] = &[
    ("invalid", 4),
    ("label", 4),
    ("x", 8),
    ("y", 8),
    ("z", 8),
    ("origx", 8),
    ("origy", 8),
    ("origz", 8),
    ("saved_origx", 8),
    ("saved_origy", 8),
    ("saved_origz", 8),
    ("xs", 8),
    ("ys", 8),
    ("zs", 8),
    ("xs2", 8),
    ("ys2", 8),
    ("zs2", 8),
    ("xn", 4),
    ("yn", 4),
    ("zn", 4),
    ("n", 4),
    ("prior", 4),
    ("gc_node", 4),
    ("gc_index", 4),
    ("log_p", 4),
    ("dx", 4),
    ("dy", 4),
    ("dz", 4),
    ("odx", 4),
    ("ody", 4),
    ("odz", 4),
    ("jx", 4),
    ("jy", 4),
    ("jz", 4),
    ("area", 4),
    ("area1", 4),
    ("area2", 4),
    ("orig_area", 4),
    ("orig_area1", 4),
    ("orig_area2", 4),
    ("status", 4),
    ("label_dist", 4),
    ("last_se", 4),
    ("predicted_val", 4),
    ("sum_ci_vi_ui", 8),
    ("sum_ci_vi", 8),
    ("target_dist", 4),
];

fn node_record(n: &GcamNode, r: &mut Vec<u8>) {
    r.clear();
    let i = |r: &mut Vec<u8>, v: i32| r.extend_from_slice(&v.to_le_bytes());
    let f = |r: &mut Vec<u8>, v: f32| r.extend_from_slice(&v.to_bits().to_le_bytes());
    let d = |r: &mut Vec<u8>, v: f64| r.extend_from_slice(&v.to_bits().to_le_bytes());
    i(r, i32::from(n.invalid));
    i(r, n.label);
    for v in [
        n.x,
        n.y,
        n.z,
        n.origx,
        n.origy,
        n.origz,
        n.saved_origx,
        n.saved_origy,
        n.saved_origz,
        n.xs,
        n.ys,
        n.zs,
        n.xs2,
        n.ys2,
        n.zs2,
    ] {
        d(r, v);
    }
    for v in [n.xn, n.yn, n.zn, n.n] {
        i(r, v);
    }
    f(r, n.prior);
    let (gn, gi) = n.gc.map_or((-1, -1), |g| (g.node as i32, g.n as i32));
    i(r, gn);
    i(r, gi);
    for v in [
        n.log_p,
        n.dx,
        n.dy,
        n.dz,
        n.odx,
        n.ody,
        n.odz,
        n.jx,
        n.jy,
        n.jz,
        n.area,
        n.area1,
        n.area2,
        n.orig_area,
        n.orig_area1,
        n.orig_area2,
    ] {
        f(r, v);
    }
    i(r, n.status);
    f(r, n.label_dist);
    f(r, n.last_se);
    f(r, n.predicted_val);
    d(r, n.sum_ci_vi_ui);
    d(r, n.sum_ci_vi);
    f(r, n.target_dist);
}

fn fnv_mri(g: &mut Globals, m: &Mri) -> u64 {
    let mut h = OFFSET;
    let mut sink = std::io::sink();
    for z in 0..m.vg.depth {
        for y in 0..m.vg.height {
            for x in 0..m.vg.width {
                let v = mri_get_vox_val(g, &mut sink, m, x, y, z, 0, 0).expect("a float volume");
                fnv(&mut h, &v.to_bits().to_le_bytes());
            }
        }
    }
    h
}

fn header_record(g: &mut Globals, gcam: &Gcam) -> Vec<u8> {
    let mut r = b"FSCAREG1".to_vec();
    for v in [
        gcam.width,
        gcam.height,
        gcam.depth,
        gcam.spacing,
        gcam.neg,
        gcam.ninputs,
        gcam.mtype,
        gcam.status,
    ] {
        r.extend_from_slice(&v.to_le_bytes());
    }
    r.extend_from_slice(&gcam.exp_k.to_bits().to_le_bytes());
    r.extend_from_slice(&gcam.det.to_bits().to_le_bytes());
    r.extend_from_slice(&i32::from(gcam.m_affine.is_some()).to_le_bytes());
    for row in 1..=4 {
        for c in 1..=4 {
            let v = gcam.m_affine.as_ref().map_or(0.0, |m| m.relt(row, c));
            r.extend_from_slice(&v.to_bits().to_le_bytes());
        }
    }
    for ind in [&gcam.mri_xind, &gcam.mri_yind, &gcam.mri_zind] {
        let (w, h, d, hash) = ind.as_ref().map_or((0, 0, 0, 0), |m| {
            (m.vg.width, m.vg.height, m.vg.depth, fnv_mri(g, m))
        });
        for v in [w, h, d] {
            r.extend_from_slice(&v.to_le_bytes());
        }
        r.extend_from_slice(&hash.to_le_bytes());
    }
    r
}

/// `dump <file>` (a file) or `hash` (`None`: printed).
fn dump(g: &mut Globals, out: &mut dyn Write, gcam: &Gcam, file: Option<&Path>) {
    let head = header_record(g, gcam);
    let mut rec = Vec::with_capacity(256);
    if let Some(f) = file {
        let mut w = std::io::BufWriter::new(std::fs::File::create(f).expect("the dump"));
        w.write_all(&head).expect("the dump");
        for n in &gcam.nodes {
            node_record(n, &mut rec);
            w.write_all(&rec).expect("the dump");
        }
        return;
    }
    let mut hh = OFFSET;
    fnv(&mut hh, &head);
    let mut h = vec![OFFSET; FIELDS.len()];
    for n in &gcam.nodes {
        node_record(n, &mut rec);
        let mut off = 0;
        for (k, (_, size)) in FIELDS.iter().enumerate() {
            fnv(&mut h[k], &rec[off..off + size]);
            off += size;
        }
    }
    let _ = writeln!(out, "hash header {hh:016x}");
    for (k, (name, _)) in FIELDS.iter().enumerate() {
        let _ = writeln!(out, "hash {name} {:016x}", h[k]);
    }
}

/// `main()`'s defaults (mri_ca_register.cpp), the static structure's zeros for the rest.
fn default_parms() -> GcamParms {
    GcamParms {
        l_log_likelihood: f64::from(0.2f32),
        niterations: 500,
        levels: 6,
        scale_smoothness: 1,
        npasses: 1,
        diag_write_snapshots: 1,
        diag_sample_type: larmorx_freesurfer_volume::sample::SAMPLE_TRILINEAR,
        relabel_avgs: -1,
        dt: 0.05,
        momentum: 0.9,
        tol: 0.05,
        l_jacobian: 1.0,
        l_label: 1.0,
        label_dist: 10.0,
        l_smoothness: 2.0,
        max_grad: 0.3,
        sigma: f64::from(2.0f32),
        exp_k: 20.0,
        navgs: 256,
        noneg: 1,
        ratio_thresh: 0.1,
        nsmall: 1,
        integration_type: GCAM_INTEGRATE_BOTH,
        ..GcamParms::default()
    }
}

fn set_parm(p: &mut GcamParms, name: &str, value: &str) -> Result<(), Stop> {
    // atof / atoi of the value
    let v: f64 = value.parse().unwrap_or(0.0);
    let i: i32 = value.parse().unwrap_or(v as i32);
    match name {
        "l_log_likelihood" => p.l_log_likelihood = v,
        "l_likelihood" => p.l_likelihood = v,
        "l_jacobian" => p.l_jacobian = v,
        "l_smoothness" => p.l_smoothness = v,
        "l_label" => p.l_label = v,
        "l_distance" => p.l_distance = v,
        "l_area" => p.l_area = v,
        "l_map" => p.l_map = v,
        "l_elastic" => p.l_elastic = v,
        "label_dist" => p.label_dist = v,
        "ratio_thresh" => p.ratio_thresh = v,
        "tol" => p.tol = v,
        "dt" => p.dt = v,
        "orig_dt" => p.orig_dt = v,
        "momentum" => p.momentum = v as f32,
        "exp_k" => p.exp_k = v,
        "sigma" => p.sigma = v,
        "max_grad" => p.max_grad = v as f32,
        "navgs" => p.navgs = i,
        "noneg" => p.noneg = i,
        "relabel" => p.relabel = i,
        "relabel_avgs" => p.relabel_avgs = i,
        "integration_type" => p.integration_type = i,
        "constrain_jacobian" => p.constrain_jacobian = i,
        "uncompress" => p.uncompress = i,
        "niterations" => p.niterations = i,
        "levels" => p.levels = i,
        "npasses" => p.npasses = i,
        "reset_avgs" => p.reset_avgs = i,
        "enable_zero_passes" => p.enable_zero_passes = i,
        "scale_smoothness" => p.scale_smoothness = i,
        "min_avgs" => p.min_avgs = i,
        "min_sigma" => p.min_sigma = v,
        "nsmall" => p.nsmall = i,
        "start_t" => p.start_t = i,
        _ => return Err(Stop::Probe("unknown parameter")),
    }
    Ok(())
}

fn bits(out: &mut dyn Write, what: &str, v: f64) {
    let _ = writeln!(out, "{what} {:016x}", v.to_bits());
}

/// The `node_jitter` op (`jitter <k>`, the probe's own, in `fscareg.cpp` too): each node's
/// current position moved by multiples of 1/16 from integer arithmetic on its index `i` (`x`
/// slowest): exact in `double` on both sides.
fn jitter(gcam: &mut Gcam, k: i64) {
    for (i, n) in gcam.nodes.iter_mut().enumerate() {
        let i = i as i64;
        let s = |m: i64| ((i * m + k * 13) % 17 - 8) as f64 * 0.0625;
        n.x += s(7);
        n.y += s(11);
        n.z += s(5);
    }
}

/// The probe: `args` = `<input> <mask|-> <gca> <transform|-> <op> ...`, names relative to `dir`.
/// Returns the status and the two streams.
pub fn run(
    mode: UpstreamDefects,
    threads: usize,
    args: &[String],
    dir: Option<&Path>,
    env: &Environment,
) -> (i32, Vec<u8>, Vec<u8>) {
    larmorx_freesurfer_gca::register_io();
    let mut g = Globals::new(mode);
    g.threads = threads;
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = match ops(&mut g, &mut out, &mut err, args, dir, env) {
        Ok(()) => 0,
        Err(Stop::Fatal(Fatal::Exit(code))) => code & 0xff,
        Err(Stop::Fatal(other)) => {
            let _ = writeln!(err, "careg_probe: {other:?}");
            2
        }
        Err(Stop::Probe(what)) => {
            let _ = writeln!(err, "fscareg: {what}");
            2
        }
        Err(Stop::NotPorted(op)) => {
            let _ = writeln!(err, "careg_probe: op {op} is not ported yet");
            3
        }
    };
    (status, out, err)
}

fn path_of(dir: Option<&Path>, f: &str) -> std::path::PathBuf {
    match dir {
        Some(d) => d.join(f),
        None => Path::new(f).to_path_buf(),
    }
}

fn ops(
    g: &mut Globals,
    out: &mut Vec<u8>,
    err: &mut Vec<u8>,
    args: &[String],
    dir: Option<&Path>,
    env: &Environment,
) -> Result<(), Stop> {
    if args.len() < 5 {
        return Err(Stop::Probe(
            "usage: fscareg <input> <mask|-> <gca> <transform|-> <op> ...",
        ));
    }
    let mut mri_tmp = need(
        mri_read(g, out, err, env, dir, &args[0], -1, true, -1, -1)?,
        "cannot read the input",
    )?;
    if args[1] != "-" {
        let mask = need(
            mri_read(g, out, err, env, dir, &args[1], -1, true, -1, -1)?,
            "cannot read the mask",
        )?;
        for val in 0..MIN_WM_VAL {
            mri_mask(g, out, err, env, Pair::Same(&mut mri_tmp), &mask, val, 0.0)?;
        }
    }
    let v = &mri_tmp.vg;
    let mut mri_inputs =
        mri_alloc_sequence(g, out, err, v.width, v.height, v.depth, mri_tmp.mtype, 1)?;
    mri_copy_header(g, out, err, &mri_tmp, Some(&mut mri_inputs))?;
    mri_copy_frame(g, out, err, Pair::Given(&mri_tmp, &mut mri_inputs), 0, 0)?;
    drop(mri_tmp);
    let mut gca: Gca = need(
        gca_read(g, out, err, dir, &args[2])?,
        "cannot read the atlas",
    )?;
    gca_free_gibbs(&mut gca);
    let mut transform = if args[3] != "-" {
        let mut t = need(
            transform_read(g, out, err, env, dir, &args[3])?,
            "cannot read the transform",
        )?;
        transform_invert(g, out, err, env, dir, &mut t, Some(&mri_inputs))?;
        t
    } else {
        need(
            transform_alloc(g, out, err, LINEAR_VOX_TO_VOX, None)?,
            "no transform",
        )?
    };
    gca_unify_variance(&mut gca);
    let mut gcam = gcam_alloc(g, err, gca.prior_width, gca.prior_height, gca.prior_depth)?;
    let loc = GcLocator::new(&gca);
    gcam_init(
        g,
        out,
        err,
        env,
        dir,
        &mut gcam,
        &mri_inputs,
        &gca,
        &loc,
        &mut transform,
        false,
    )?;
    let mut parms = default_parms();
    let mut mri_smooth: Option<Mri> = None;
    let mut a = 4;
    while a < args.len() {
        let op = args[a].as_str();
        let _ = writeln!(out, "op {op}");
        let arg = |a: usize| need(args.get(a + 1).cloned(), "an op needs an argument");
        match op {
            "dump" => {
                let f = arg(a)?;
                dump(g, out, &gcam, Some(&path_of(dir, &f)));
                a += 1;
            }
            "hash" => dump(g, out, &gcam, None),
            "write" => {
                let f = arg(a)?;
                let st = gcam_write(g, out, err, env, dir, &mut gcam, &f, 0)?;
                let _ = writeln!(out, "status {st}");
                a += 1;
            }
            "pos" => {
                let f = arg(a)?;
                let src = need(
                    gcam_read(g, out, err, env, dir, &f)?,
                    "cannot read the morph",
                )?;
                if (src.width, src.height, src.depth) != (gcam.width, gcam.height, gcam.depth) {
                    return Err(Stop::Probe("the morph's grid differs"));
                }
                for (d, s) in gcam.nodes.iter_mut().zip(&src.nodes) {
                    d.x = s.x;
                    d.y = s.y;
                    d.z = s.z;
                }
                a += 1;
            }
            "jitter" => {
                let k: i64 = arg(a)?.parse().unwrap_or(0);
                jitter(&mut gcam, k);
                a += 1;
            }
            "lattice" => {
                // relay 67: every node's current position its indices times s
                let sp: f64 = arg(a)?.parse().unwrap_or(0.0);
                for x in 0..gcam.width {
                    for y in 0..gcam.height {
                        for z in 0..gcam.depth {
                            let n = gcam.node_mut(x, y, z);
                            n.x = sp * f64::from(x);
                            n.y = sp * f64::from(y);
                            n.z = sp * f64::from(z);
                        }
                    }
                }
                a += 1;
            }
            "set" | "nudge" => {
                // relay 67: one node's current position set to (or moved by) three numbers
                let num = |k: usize| -> Result<String, Stop> { arg(a + k) };
                let (x, y, z): (i32, i32, i32) = (
                    num(0)?.parse().unwrap_or(-1),
                    num(1)?.parse().unwrap_or(-1),
                    num(2)?.parse().unwrap_or(-1),
                );
                if x < 0 || y < 0 || z < 0 || x >= gcam.width || y >= gcam.height || z >= gcam.depth
                {
                    return Err(Stop::Probe("the node is outside the morph"));
                }
                let v: [f64; 3] = [
                    num(3)?.parse().unwrap_or(0.0),
                    num(4)?.parse().unwrap_or(0.0),
                    num(5)?.parse().unwrap_or(0.0),
                ];
                let n = gcam.node_mut(x, y, z);
                if op == "nudge" {
                    n.x += v[0];
                    n.y += v[1];
                    n.z += v[2];
                } else {
                    (n.x, n.y, n.z) = (v[0], v[1], v[2]);
                }
                a += 6;
            }
            "metric" => {
                gcam_compute_metric_properties(g, out, err, env, &mut gcam)?;
                let _ = writeln!(out, "neg {}", gcam.neg);
            }
            "orig" => {
                gcam_compute_original_properties(g, out, err, env, &mut gcam)?;
            }
            "store" => {
                gcam_store_metric_properties(g, out, err, env, &mut gcam)?;
            }
            "reset" => {
                gcam_copy_node_positions(g, err, &mut gcam, CURRENT_POSITIONS, ORIGINAL_POSITIONS);
                gcam_store_metric_properties(g, out, err, env, &mut gcam)?;
            }
            "maxprior" => {
                gcam_compute_max_prior_labels(g, out, err, &mut gcam, Some(&gca), &loc)?;
            }
            "energy" => {
                let ll = gcam_log_likelihood_energy(g, out, err, &gcam, &gca, &mri_inputs)?;
                bits(out, "ll", ll);
                let jac = gcam_jacobian_energy(g, out, &gcam, Some(&mri_inputs));
                bits(out, "jac", jac);
                let smooth = gcam_smoothness_energy(g, out, err, &gcam);
                bits(out, "smooth", smooth);
                bits(out, "label", gcam_label_energy(&gcam));
            }
            "llscan" => {
                let saved: Vec<i32> = gcam.nodes.iter().map(|n| n.status).collect();
                for k in 0..saved.len() {
                    for (i, n) in gcam.nodes.iter_mut().enumerate() {
                        n.status = if i == k {
                            saved[i]
                        } else {
                            saved[i] | GCAM_IGNORE_LIKELIHOOD
                        };
                    }
                    let ll = gcam_log_likelihood_energy(g, out, err, &gcam, &gca, &mri_inputs)?;
                    let _ = writeln!(out, "ll {k} {:016x}", ll.to_bits());
                }
                for (n, s) in gcam.nodes.iter_mut().zip(saved) {
                    n.status = s;
                }
            }
            "sse" => {
                let v = gcam_compute_sse(g, out, err, env, &mut gcam, &gca, &mri_inputs, &parms)?;
                bits(out, "sse", v);
            }
            "smooth" => {
                let sigma: f64 = arg(a)?.parse().unwrap_or(0.0);
                let kernel = mri_gaussian1d(g, out, err, sigma as f32, 100)?;
                mri_smooth = Some(
                    mri_convolve_gaussian(g, out, err, Pair::New(&mri_inputs), &kernel)?
                        .unwrap_new(),
                );
                a += 1;
            }
            "tll" => {
                let sm = need(mri_smooth.as_ref(), "tll needs smooth first")?;
                gcam_log_likelihood_term(
                    g,
                    out,
                    err,
                    &mut gcam,
                    &gca,
                    &mri_inputs,
                    sm,
                    parms.l_log_likelihood,
                )?;
            }
            "tlabel" => gcam_label_term(
                g,
                out,
                err,
                &mut gcam,
                &gca,
                &mri_inputs,
                parms.l_label,
                parms.label_dist,
                None,
            )?,
            "rms" => {
                let v = gcam_compute_rms(g, out, err, env, &mut gcam, &gca, &mri_inputs, &parms)?;
                bits(out, "rms", v);
            }
            "grad" => {
                let sm = need(mri_smooth.as_ref(), "grad needs smooth first")?;
                gcam_compute_gradient(g, out, err, env, &mut gcam, &gca, &mri_inputs, sm, &parms)?;
            }
            "fots" => {
                let dt = gcam_find_optimal_time_step(
                    g,
                    out,
                    err,
                    env,
                    &mut gcam,
                    &gca,
                    &mut parms,
                    &mri_inputs,
                )?;
                bits(out, "fots", dt);
                bits(out, "dt", parms.dt);
            }
            "level" => {
                let sm = need(mri_smooth.as_ref(), "level needs smooth first")?;
                gcam_register_level(
                    g,
                    out,
                    err,
                    env,
                    &mut gcam,
                    &gca,
                    &mri_inputs,
                    sm,
                    &mut parms,
                    None,
                )?;
                let _ = writeln!(out, "start_t {}", parms.start_t);
                bits(out, "dt", parms.dt);
            }
            "register" => {
                gcam_register(
                    g,
                    out,
                    err,
                    env,
                    dir,
                    &mut gcam,
                    &gca,
                    &loc,
                    &mri_inputs,
                    &mut parms,
                    None,
                )?;
                let _ = writeln!(out, "start_t {}", parms.start_t);
                bits(out, "dt", parms.dt);
            }
            "unfold" => {
                gcam_remove_negative_nodes(
                    g,
                    out,
                    err,
                    env,
                    &mut gcam,
                    &gca,
                    &mri_inputs,
                    &mut parms,
                )?;
                let _ = writeln!(out, "neg {}", gcam.neg);
                bits(out, "dt", parms.dt);
            }
            "clear" => gcam_clear_gradient(&mut gcam),
            "apply" => gcam_apply_gradient(g, out, &mut gcam, &parms),
            "undo" => gcam_undo_gradient(g, out, &mut gcam),
            "nomomentum" => gcam_clear_momentum(&mut gcam),
            "tsmooth" => gcam_smoothness_term(g, out, &mut gcam, parms.l_smoothness),
            "tjac" => {
                gcam_jacobian_term(g, out, err, &mut gcam, parms.l_jacobian, parms.ratio_thresh)
            }
            "mlvs" => {
                // relay 76: GCAbuildMostLikelyVolumeForStructure into clones of the input
                let (l, b) = (
                    arg(a)?,
                    need(args.get(a + 2).cloned(), "mlvs needs a label and a border")?,
                );
                let (label, border) = (l.parse().unwrap_or(0), b.parse().unwrap_or(0));
                let mut seg = mri_clone(g, out, err, &mri_inputs, None)?.unwrap_new();
                let mut labs = mri_clone(g, out, err, &mri_inputs, None)?.unwrap_new();
                gca_build_most_likely_volume_for_structure(
                    g,
                    out,
                    err,
                    env,
                    &gca,
                    &mut seg,
                    label,
                    border,
                    &mut transform,
                    Some(&mut labs),
                )?;
                let (hs, hl) = (fnv_mri(g, &seg), fnv_mri(g, &labs));
                let _ = writeln!(out, "mlvs {label} {border} seg {hs:016x} labels {hl:016x}");
                a += 2;
            }
            "parm" => {
                let (n, v) = (
                    arg(a)?,
                    need(args.get(a + 2).cloned(), "parm needs a value")?,
                );
                if n == "gcam_write_grad" {
                    g.gcam_write_grad = v.parse().unwrap_or(0);
                } else {
                    set_parm(&mut parms, &n, &v)?;
                }
                a += 2;
            }
            other => return Err(Stop::NotPorted(other.to_owned())),
        }
        a += 1;
    }
    Ok(())
}

/// The small atlas (`small.gca`), image (`small.mgh`) and transform (`small.lta`) of the
/// official test, written into `dir`. The atlas (version 5, one input): a 20 x 16 x 16 volume of
/// 1 mm, prior grid 10 x 8 x 8 (spacing 2), node grid 5 x 4 x 4 (spacing 4); each node has classes
/// of labels 0, 2 and 3 (label 41 at a few), each prior point one to three of the labels 0, 2,
/// 3, 4 and 41 (4 has no class anywhere: the nearest valid class is searched for; some points have
/// none, some only 0); the image's bytes come from integer arithmetic; the transform maps the
/// atlas's voxels onto the image's with a small rotation-like matrix and a shift.
pub fn small_inputs(dir: &Path) {
    let i = |d: &mut Vec<u8>, v: i32| d.extend_from_slice(&v.to_be_bytes());
    let f = |d: &mut Vec<u8>, v: f32| d.extend_from_slice(&v.to_be_bytes());
    let mut d = Vec::new();
    f(&mut d, 5.0);
    f(&mut d, 2.0);
    f(&mut d, 4.0);
    for v in [10, 8, 8, 5, 4, 4, 1, 1] {
        i(&mut d, v);
    }
    for x in 0..5 {
        for y in 0..4 {
            for z in 0..4 {
                let labels: &[i32] = if (x + y + z) % 5 == 0 {
                    &[0, 2, 3, 41]
                } else {
                    &[0, 2, 3]
                };
                i(&mut d, labels.len() as i32);
                i(&mut d, 20);
                for (k, &label) in labels.iter().enumerate() {
                    i(&mut d, label);
                    f(&mut d, (30 + 35 * k as i32 + 3 * x - 2 * y + z) as f32);
                    f(&mut d, (16 + 5 * k as i32 + x + y) as f32);
                }
            }
        }
    }
    for x in 0..10 {
        for y in 0..8 {
            for z in 0..8 {
                let c = (x * 7 + y * 3 + z * 5) % 11;
                let p = ((x * 3 + y + z * 2) % 9 + 1) as f32 / 10.0;
                let labels: Vec<(i32, f32)> = match c {
                    0 => vec![],
                    1 | 2 => vec![(0, 1.0)],
                    3 => vec![(4, 0.5), (2, 0.5)],
                    4 => vec![(41, 0.75), (0, 0.25)],
                    5 => vec![(2, 0.5), (3, 0.5)],
                    _ if c % 2 == 0 => vec![(2, p), (3, 0.4)],
                    _ => vec![(3, 0.3), (2, p), (0, 0.4)],
                };
                i(&mut d, labels.len() as i32);
                i(&mut d, 20);
                for &(l, p) in &labels {
                    i(&mut d, l);
                    f(&mut d, p);
                }
            }
        }
    }
    // the template geometry tag (as GCAwrite writes it): direction cosines, centre, extent, sizes
    i(&mut d, 0xab2c);
    i(&mut d, 3);
    for v in [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0] {
        f(&mut d, v);
    }
    for v in [20, 16, 16] {
        i(&mut d, v);
    }
    for _ in 0..3 {
        f(&mut d, 1.0);
    }
    std::fs::write(dir.join("small.gca"), d).expect("the atlas");
    // the image: an uncompressed MGH volume of bytes, 24 x 20 x 18, LIA at 1 mm
    let (w, h, dd) = (24i32, 20i32, 18i32);
    let mut m = Vec::new();
    for v in [1, w, h, dd, 1, 0, 0] {
        i(&mut m, v);
    }
    m.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        f(&mut m, v);
    }
    m.resize(284, 0);
    for z in 0..dd {
        for y in 0..h {
            for x in 0..w {
                let v = (x * 37 + y * 11 + z * 23) % 90 + 40;
                let v = if (x + 2 * y + 3 * z) % 13 == 0 { 0 } else { v };
                m.push(v as u8);
            }
        }
    }
    std::fs::write(dir.join("small.mgh"), m).expect("the image");
    let lta = "# transform file small.lta\ntype      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n0.98 0.05 -0.02 1.5\n-0.04 1.02 0.03 -2.25\n0.01 -0.03 0.97 0.75\n0 0 0 1\nsrc volume info\nvalid = 1  # volume info valid\nfilename = small.mgh\nvolume = 24 20 18\nvoxelsize = 1.000000000000000e+00 1.000000000000000e+00 1.000000000000000e+00\nxras   = -1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\nyras   = 0.000000000000000e+00 0.000000000000000e+00 -1.000000000000000e+00\nzras   = 0.000000000000000e+00 1.000000000000000e+00 0.000000000000000e+00\ncras   = 0.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\ndst volume info\nvalid = 1  # volume info valid\nfilename = small.gca\nvolume = 20 16 16\nvoxelsize = 1.000000000000000e+00 1.000000000000000e+00 1.000000000000000e+00\nxras   = -1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\nyras   = 0.000000000000000e+00 0.000000000000000e+00 -1.000000000000000e+00\nzras   = 0.000000000000000e+00 1.000000000000000e+00 0.000000000000000e+00\ncras   = 0.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\n";
    std::fs::write(dir.join("small.lta"), lta).expect("the transform");
}

/// The tissue of a point of the renormalization case's prior grid (16 x 16 x 16): 0 outside, then by
/// rows of the second axis on each side (the first axis below 8 the left): cortex, white matter, the
/// deep grey (left thalamus and pallidum, right caudate and putamen), lateral ventricle and
/// hippocampus.
pub fn renorm_label(xp: i32, yp: i32, zp: i32) -> i32 {
    if !(1..=14).contains(&xp) || !(1..=14).contains(&yp) || !(1..=14).contains(&zp) {
        return 0;
    }
    let left = xp < 8;
    let front = zp < 8;
    match yp {
        1..=3 => {
            if left {
                3
            } else {
                42
            }
        }
        4..=8 => {
            if left {
                2
            } else {
                41
            }
        }
        9..=11 => match (left, front) {
            (true, true) => 10,
            (true, false) => 13,
            (false, true) => 50,
            (false, false) => 51,
        },
        _ => match (left, front) {
            (true, true) => 4,
            (false, true) => 43,
            (true, false) => 17,
            (false, false) => 53,
        },
    }
}

/// The renormalization case (`renorm.gca`, `renorm.mgh`, `renorm.lta`; relay 69, for
/// `mri_ca_register -align-after`), written into `dir`: an atlas of a 32 x 32 x 32 volume of 1 mm
/// (prior grid 16^3, spacing 2; node grid 8^3, spacing 4; one input) whose priors follow
/// [`renorm_label`] (most with the structure at 0.7 and 0 at 0.3, some tied at 0.5, some points
/// without labels), each node with a class of every label (the right cortex missing at some),
/// means near the image's; the image (bytes, 32^3) of the same layout with each tissue's intensity
/// varying by integer arithmetic; a transform close to the identity.
pub fn renorm_inputs(dir: &Path) {
    const LABELS: [(i32, f32); 13] = [
        (0, 5.0),
        (2, 100.0),
        (3, 60.0),
        (4, 18.0),
        (10, 85.0),
        (13, 95.0),
        (17, 60.0),
        (41, 102.0),
        (42, 61.0),
        (43, 17.0),
        (50, 70.0),
        (51, 80.0),
        (53, 61.0),
    ];
    renorm_like(dir, "renorm", &LABELS, renorm_label, |_| 0, renorm_value);
}

/// [`renorm_label`] with label 251 (above 100) where the left white matter's back part was
/// (`yp` 4 to 8, `xp` below 8, `zp` from 11): 140 prior points.
pub fn mapren_label(xp: i32, yp: i32, zp: i32) -> i32 {
    let l = renorm_label(xp, yp, zp);
    if l == 2 && zp >= 11 { 251 } else { l }
}

/// The case of `-renorm_map` and `-cross-sequence` (`mapren.gca`, `mapren.mgh`, `mapren.lta`;
/// relay 73): [`renorm_inputs`]'s layout with label 251 ([`mapren_label`], bright: 110 to 114 in
/// the image, its classes' means 112), whose data end FreeSurfer's label loop (FS-1352), and
/// the inferior lateral ventricles (5 and 44) beside the lateral ventricles at their prior points
/// (0.3 in place of label 0's), whose modes FreeSurfer prints (FS-1353 without them).
pub fn mapren_inputs(dir: &Path) {
    const LABELS: [(i32, f32); 16] = [
        (0, 5.0),
        (2, 100.0),
        (3, 60.0),
        (4, 18.0),
        (5, 25.0),
        (10, 85.0),
        (13, 95.0),
        (17, 60.0),
        (41, 102.0),
        (42, 61.0),
        (43, 17.0),
        (44, 26.0),
        (50, 70.0),
        (51, 80.0),
        (53, 61.0),
        (251, 112.0),
    ];
    let second = |l| match l {
        4 => 5,
        43 => 44,
        _ => 0,
    };
    renorm_like(dir, "mapren", &LABELS, mapren_label, second, renorm_value);
    // mapren2: the left hippocampus's classes at 8 (its image near 13: a scale of 1.6 found
    // near the mode and rejected as excessive)
    let mut labels2 = LABELS;
    for e in labels2.iter_mut() {
        if e.0 == 17 {
            e.1 = 8.0;
        }
    }
    renorm_like(
        dir,
        "mapren2",
        &labels2,
        mapren_label,
        second,
        mapren2_value,
    );
}

/// The renormalization cases' image value of voxel `(x, y, z)` in the structure `l`: the
/// structure's intensity plus `(3x + 5y + 7z) mod 5`, 0 outside the head.
fn renorm_value(l: i32, x: i32, y: i32, z: i32) -> u8 {
    let v = (x * 3 + y * 5 + z * 7) % 5;
    let base = match l {
        0 => 0,
        2 | 41 => 104,
        3 | 42 => 62,
        10 => 88,
        13 => 102,
        50 => 72,
        51 => 85,
        4 | 43 => 16,
        251 => 110,
        _ => 64,
    };
    if base == 0 { 0 } else { (base + v) as u8 }
}

/// The second `-renorm_map` case's image (`mapren2.mgh`): [`renorm_value`] but the left thalamus
/// (10) at twice its intensity and the right putamen (51) at 0.4 times (scales FreeSurfer rejects
/// as excessive when no peak lies near their modes), the left pallidum (13) spread over 40
/// levels (few counts per bin: the search for a second peak), the left hippocampus (17) at 12 to
/// 14 (with its classes at 8 in `mapren2.gca`: a scale above 1.5 near the mode).
fn mapren2_value(l: i32, x: i32, y: i32, z: i32) -> u8 {
    match l {
        10 => (176 + (x * 3 + y * 5 + z * 7) % 5) as u8,
        51 => (34 + (x * 3 + y * 5 + z * 7) % 5) as u8,
        13 => (80 + (x * 7 + y * 11 + z * 5) % 40) as u8,
        17 => (12 + (x * 3 + y * 5 + z * 7) % 3) as u8,
        _ => renorm_value(l, x, y, z),
    }
}

fn renorm_like(
    dir: &Path,
    stem: &str,
    labels_of_nodes: &[(i32, f32)],
    label_of: fn(i32, i32, i32) -> i32,
    second_of: fn(i32) -> i32,
    value_of: fn(i32, i32, i32, i32) -> u8,
) {
    let i = |d: &mut Vec<u8>, v: i32| d.extend_from_slice(&v.to_be_bytes());
    let f = |d: &mut Vec<u8>, v: f32| d.extend_from_slice(&v.to_be_bytes());
    let mut d = Vec::new();
    f(&mut d, 5.0);
    f(&mut d, 2.0);
    f(&mut d, 4.0);
    for v in [16, 16, 16, 8, 8, 8, 1, 1] {
        i(&mut d, v);
    }
    for x in 0..8 {
        for y in 0..8 {
            for z in 0..8 {
                let labels: Vec<(i32, f32)> = labels_of_nodes
                    .iter()
                    .copied()
                    .filter(|&(l, _)| !(l == 42 && (x + y + z) % 7 == 0))
                    .collect();
                i(&mut d, labels.len() as i32);
                i(&mut d, 20);
                for (l, m) in labels {
                    i(&mut d, l);
                    f(&mut d, m + ((x + y + z) % 3 - 1) as f32);
                    f(&mut d, (20 + (x + 2 * y + z) % 5) as f32);
                }
            }
        }
    }
    for x in 0..16 {
        for y in 0..16 {
            for z in 0..16 {
                let l = label_of(x, y, z);
                let labels: Vec<(i32, f32)> = if (x * 5 + y * 3 + z) % 23 == 0 {
                    vec![]
                } else if l == 0 {
                    vec![(0, 1.0)]
                } else if (x + y + z) % 9 == 0 {
                    vec![(0, 0.5), (l, 0.5)]
                } else {
                    vec![(l, 0.7), (second_of(l), 0.3)]
                };
                i(&mut d, labels.len() as i32);
                i(&mut d, 20);
                for (l, p) in labels {
                    i(&mut d, l);
                    f(&mut d, p);
                }
            }
        }
    }
    i(&mut d, 0xab2c);
    i(&mut d, 3);
    for v in [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0] {
        f(&mut d, v);
    }
    for v in [32, 32, 32] {
        i(&mut d, v);
    }
    for _ in 0..3 {
        f(&mut d, 1.0);
    }
    std::fs::write(dir.join(format!("{stem}.gca")), d).expect("the atlas");
    let n = 32i32;
    let mut m = Vec::new();
    for v in [1, n, n, n, 1, 0, 0] {
        i(&mut m, v);
    }
    m.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        f(&mut m, v);
    }
    m.resize(284, 0);
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                m.push(value_of(label_of(x / 2, y / 2, z / 2), x, y, z));
            }
        }
    }
    std::fs::write(dir.join(format!("{stem}.mgh")), m).expect("the image");
    let geom = |name: &str| {
        format!(
            "valid = 1  # volume info valid\nfilename = {name}\nvolume = 32 32 32\nvoxelsize = 1.000000000000000e+00 1.000000000000000e+00 1.000000000000000e+00\nxras   = -1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\nyras   = 0.000000000000000e+00 0.000000000000000e+00 -1.000000000000000e+00\nzras   = 0.000000000000000e+00 1.000000000000000e+00 0.000000000000000e+00\ncras   = 0.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\n"
        )
    };
    let lta = format!(
        "# transform file {stem}.lta\ntype      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n1.0 0.01 0.0 0.4\n-0.01 1.0 0.02 -0.3\n0.0 -0.02 1.0 0.2\n0 0 0 1\nsrc volume info\n{}dst volume info\n{}",
        geom(&format!("{stem}.mgh")),
        geom(&format!("{stem}.gca"))
    );
    std::fs::write(dir.join(format!("{stem}.lta")), lta).expect("the transform");
}

/// A small library of label histograms (`label_scales.dat`, relay 73, for `mri_ca_register
/// -histo-norm` on the renormalization case): six subjects of two acquisition types, five labels
/// (2, 3, 4, 41, 42; the label values 0 to 4 get scale 1 first, the case's other labels none:
/// FS-1354), a comment and a blank line in the header; each subject's whole-head histogram and
/// each label's a triangle of half width 20 around the label's intensity times the subject's
/// factor (`(90 + 4 s) / 100`, integer arithmetic).
pub fn histolib_file(dir: &Path) {
    const LABELS: [(i32, i32); 5] = [(2, 104), (3, 62), (4, 16), (41, 104), (42, 62)];
    let tri = |c: i32, i: i32, h: i32| (h - (i - c).abs()).max(0);
    let mut t = String::from(
        "nsubjects = 6\nntypes = 2\n# the library of relay 73\n\nnlabels = 5\n#labels\n",
    );
    let names: Vec<String> = LABELS.iter().map(|l| l.0.to_string()).collect();
    t.push_str(&names.join(" "));
    t.push_str(" \n");
    for s in 0..6i32 {
        t.push_str(&format!("subject = s{s} type = {}\n", s % 2));
        let all: Vec<String> = (0..256)
            .map(|i| {
                let v: i32 = LABELS
                    .iter()
                    .map(|&(_, c)| tri(c * (90 + 4 * s) / 100, i, 20))
                    .sum();
                (v + (i * 7 + s * 13) % 3).to_string()
            })
            .collect();
        t.push_str(&all.join(" "));
        t.push('\n');
        for &(l, c) in &LABELS {
            t.push_str(&format!("label = {l}\n"));
            let h: Vec<String> = (0..256)
                .map(|i| tri(c * (90 + 4 * s) / 100, i, 20).to_string())
                .collect();
            t.push_str(&h.join(" "));
            t.push('\n');
        }
    }
    std::fs::write(dir.join("label_scales.dat"), t).expect("the library");
}

/// The renormalization case with two inputs (`renorm2.gca`, `renorm2a.mgh`, `renorm2b.mgh`,
/// `renorm2.lta`; relay 71, for the likelihood energy and term of several inputs and FS-279): the
/// layout of [`renorm_inputs`], an atlas of two inputs (each class's second mean the first's
/// contrast reversed, the background's kept; a covariance with a small off-diagonal term), the
/// first image [`renorm_inputs`]'s and a second of the reversed contrast.
pub fn renorm2_inputs(dir: &Path) {
    let i = |d: &mut Vec<u8>, v: i32| d.extend_from_slice(&v.to_be_bytes());
    let f = |d: &mut Vec<u8>, v: f32| d.extend_from_slice(&v.to_be_bytes());
    const LABELS: [(i32, f32); 13] = [
        (0, 5.0),
        (2, 100.0),
        (3, 60.0),
        (4, 18.0),
        (10, 85.0),
        (13, 95.0),
        (17, 60.0),
        (41, 102.0),
        (42, 61.0),
        (43, 17.0),
        (50, 70.0),
        (51, 80.0),
        (53, 61.0),
    ];
    let mut d = Vec::new();
    f(&mut d, 5.0);
    f(&mut d, 2.0);
    f(&mut d, 4.0);
    for v in [16, 16, 16, 8, 8, 8, 2, 1] {
        i(&mut d, v);
    }
    for x in 0..8 {
        for y in 0..8 {
            for z in 0..8 {
                let labels: Vec<(i32, f32)> = LABELS
                    .iter()
                    .copied()
                    .filter(|&(l, _)| !(l == 42 && (x + y + z) % 7 == 0))
                    .collect();
                i(&mut d, labels.len() as i32);
                i(&mut d, 20);
                for (l, m) in labels {
                    i(&mut d, l);
                    let m = m + ((x + y + z) % 3 - 1) as f32;
                    // the second input's mean: the first's contrast reversed (the background kept)
                    let m2 = if l == 0 {
                        m
                    } else {
                        140.0 - m + (x % 2) as f32
                    };
                    f(&mut d, m);
                    f(&mut d, m2);
                    let c = (20 + (x + 2 * y + z) % 5) as f32;
                    // the covariance's upper triangle, row by row
                    f(&mut d, c);
                    f(&mut d, ((y + z) % 3 + 1) as f32);
                    f(&mut d, c + 3.0);
                }
            }
        }
    }
    for x in 0..16 {
        for y in 0..16 {
            for z in 0..16 {
                let l = renorm_label(x, y, z);
                let labels: Vec<(i32, f32)> = if (x * 5 + y * 3 + z) % 23 == 0 {
                    vec![]
                } else if l == 0 {
                    vec![(0, 1.0)]
                } else if (x + y + z) % 9 == 0 {
                    vec![(0, 0.5), (l, 0.5)]
                } else {
                    vec![(l, 0.7), (0, 0.3)]
                };
                i(&mut d, labels.len() as i32);
                i(&mut d, 20);
                for (l, p) in labels {
                    i(&mut d, l);
                    f(&mut d, p);
                }
            }
        }
    }
    i(&mut d, 0xab2c);
    i(&mut d, 3);
    for v in [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0] {
        f(&mut d, v);
    }
    for v in [32, 32, 32] {
        i(&mut d, v);
    }
    for _ in 0..3 {
        f(&mut d, 1.0);
    }
    std::fs::write(dir.join("renorm2.gca"), d).expect("the atlas");
    let n = 32i32;
    let mut m = Vec::new();
    for v in [1, n, n, n, 1, 0, 0] {
        i(&mut m, v);
    }
    m.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        f(&mut m, v);
    }
    m.resize(284, 0);
    let header = m.clone();
    let mut m2 = header;
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let v = (x * 3 + y * 5 + z * 7) % 5;
                let v2 = (x * 7 + y * 3 + z * 5) % 5;
                let base = match renorm_label(x / 2, y / 2, z / 2) {
                    0 => 0,
                    2 | 41 => 104,
                    3 | 42 => 62,
                    10 => 88,
                    13 => 102,
                    50 => 72,
                    51 => 85,
                    4 | 43 => 16,
                    _ => 64,
                };
                m.push(if base == 0 { 0 } else { (base + v) as u8 });
                m2.push(if base == 0 {
                    0
                } else {
                    (140 - base + v2) as u8
                });
            }
        }
    }
    std::fs::write(dir.join("renorm2a.mgh"), m).expect("the first image");
    std::fs::write(dir.join("renorm2b.mgh"), m2).expect("the second image");
    let geom = |name: &str| {
        format!(
            "valid = 1  # volume info valid\nfilename = {name}\nvolume = 32 32 32\nvoxelsize = 1.000000000000000e+00 1.000000000000000e+00 1.000000000000000e+00\nxras   = -1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\nyras   = 0.000000000000000e+00 0.000000000000000e+00 -1.000000000000000e+00\nzras   = 0.000000000000000e+00 1.000000000000000e+00 0.000000000000000e+00\ncras   = 0.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\n"
        )
    };
    let lta = format!(
        "# transform file renorm2.lta\ntype      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n1.0 0.01 0.0 0.4\n-0.01 1.0 0.02 -0.3\n0.0 -0.02 1.0 0.2\n0 0 0 1\nsrc volume info\n{}dst volume info\n{}",
        geom("renorm2a.mgh"),
        geom("renorm2.gca")
    );
    std::fs::write(dir.join("renorm2.lta"), lta).expect("the transform");
}

/// `careg_probe gradin <dir>` (track A's relay 78): the reference inputs of FS-1419's correction.
/// `<dir>/renorm2a.mgh` read and written as `float` (`gradf.mgh`, no scaling), and the
/// derivatives `mri_ca_register` builds for an atlas with gradient inputs, from frame 0 of the
/// input smoothed by `MRIgaussian1d(1, 30)` (`MRIconvolveGaussian`): `gx.mgh`, `gy.mgh` and
/// `gz.mgh` (`MRIxSobel`, `MRIySobel`, `MRIzSobel`), each `float` with one frame. Given as
/// inputs beside `gradf.mgh` with the atlas unflagged, the official program computes what the
/// port's default computes for the flagged atlas.
pub fn gradient_reference_inputs(dir: &Path) {
    use larmorx_freesurfer_core::ret::Ret;
    use larmorx_freesurfer_filter::conv::mri_gaussian1d;
    use larmorx_freesurfer_filter::sobel::{mri_x_sobel, mri_y_sobel, mri_z_sobel};
    use larmorx_freesurfer_gca::blur_ushort::blur_input;
    use larmorx_freesurfer_io::mriio::mri_write;
    use larmorx_freesurfer_mri::mri::MRI_FLOAT;
    use larmorx_freesurfer_volume::resize::mri_change_type;
    let mut g = Globals::new(UpstreamDefects::Fix);
    let env = Environment::from_pairs(std::iter::empty::<(String, String)>());
    let (mut out, mut err) = (std::io::sink(), std::io::stderr());
    let src = dir.join("renorm2a.mgh");
    let src = src.to_str().expect("a UTF-8 path");
    let Ok(Some(input)) = mri_read(
        &mut g, &mut out, &mut err, &env, None, src, -1, true, -1, -1,
    ) else {
        panic!("{src} cannot be read");
    };
    let kernel = mri_gaussian1d(&mut g, &mut out, &mut err, 1.0, 30).expect("the kernel");
    let smooth = blur_input(&mut g, &mut out, &mut err, &input, &kernel, "gradin").expect("blur");
    let mut write = |m: &mut Mri, name: &str| {
        let p = dir.join(name);
        let rc = mri_write(
            &mut g,
            &mut out,
            &mut err,
            &env,
            None,
            m,
            p.to_str().expect("a UTF-8 path"),
            None,
            0,
        );
        assert!(matches!(rc, Ok(0)), "{name} written");
    };
    let mut gx = match mri_x_sobel(&mut g, &mut out, &mut err, &smooth, None, 0) {
        Ok(Ret::New(m)) => m,
        _ => panic!("MRIxSobel"),
    };
    let mut gy = match mri_y_sobel(&mut g, &mut out, &mut err, &smooth, None, 0) {
        Ok(Ret::New(m)) => m,
        _ => panic!("MRIySobel"),
    };
    let mut gz = match mri_z_sobel(&mut g, &mut out, &mut err, &smooth, None, 0) {
        Ok(Ret::New(m)) => m,
        _ => panic!("MRIzSobel"),
    };
    let mut f = mri_change_type(
        &mut g, &mut out, &mut err, &env, &input, MRI_FLOAT, 0.0, 0.0, 1,
    )
    .expect("MRIchangeType")
    .expect("a float volume");
    write(&mut f, "gradf.mgh");
    write(&mut gx, "gx.mgh");
    write(&mut gy, "gy.mgh");
    write(&mut gz, "gz.mgh");
}
