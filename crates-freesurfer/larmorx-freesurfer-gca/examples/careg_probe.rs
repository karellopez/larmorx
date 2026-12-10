// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The port's side of `validation/probes/fs-careg/` (track A's relay 64): `mri_ca_register`'s
//! default set-up (the input masked by `-mask`, the atlas without its Gibbs priors and with
//! unified variances, `-T`'s transform inverted, `GCAMalloc` on the prior grid, `GCAMinit` from the
//! atlas), then the probe's ops in order, printing what `fscareg` prints (`fscareg.cpp` lists the
//! ops and the dump's layout).
//!
//!     careg_probe <fix|reproduce> <threads> <input> <mask|-> <gca> <transform|-> <op> ...

use std::io::Write;
use std::process::exit;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::gcam::{
    CURRENT_POSITIONS, Gcam, GcamNode, ORIGINAL_POSITIONS, gcam_alloc,
    gcam_compute_metric_properties, gcam_compute_original_properties, gcam_copy_node_positions,
    gcam_read, gcam_store_metric_properties,
};
use larmorx_freesurfer_gca::gcam_energy::{
    gcam_compute_sse, gcam_jacobian_energy, gcam_label_energy, gcam_log_likelihood_energy,
    gcam_smoothness_energy,
};
use larmorx_freesurfer_gca::gcam_parms::{GCAM_INTEGRATE_BOTH, GcamParms};
use larmorx_freesurfer_gca::gcam_terms::{
    gcam_clear_gradient, gcam_jacobian_term, gcam_smoothness_term,
};
use larmorx_freesurfer_gca::gcam_init::{
    GcLocator, gca_unify_variance, gcam_compute_max_prior_labels, gcam_init,
};
use larmorx_freesurfer_gca::gcam_write::gcam_write;
use larmorx_freesurfer_gca::histoscale::gca_free_gibbs;
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::transform::{transform_alloc, transform_invert, transform_read};
use larmorx_freesurfer_io::mriio::mri_read;
use larmorx_freesurfer_mri::lta::LINEAR_VOX_TO_VOX;
use larmorx_freesurfer_mri::mri::{Mri, mri_alloc_sequence, mri_copy_header};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_volume::arith::{Pair, mri_copy_frame};
use larmorx_freesurfer_volume::mriset::mri_mask;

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
fn dump(g: &mut Globals, gcam: &Gcam, file: Option<&str>) {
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
    println!("hash header {hh:016x}");
    for (k, (name, _)) in FIELDS.iter().enumerate() {
        println!("hash {name} {:016x}", h[k]);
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

fn set_parm(p: &mut GcamParms, name: &str, value: &str) {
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
        _ => need(None::<()>, "unknown parameter"),
    }
}

fn bits(what: &str, v: f64) {
    println!("{what} {:016x}", v.to_bits());
}

fn fatal(e: Fatal) -> ! {
    let _ = std::io::stdout().flush();
    match e {
        Fatal::Exit(code) => exit(code & 0xff),
        other => {
            eprintln!("careg_probe: {other:?}");
            exit(2)
        }
    }
}

fn need<T>(v: Option<T>, what: &str) -> T {
    v.unwrap_or_else(|| {
        eprintln!("careg_probe: {what}");
        exit(2)
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 8 {
        eprintln!("usage: careg_probe <fix|reproduce> <threads> <input> <mask|-> <gca> <transform|-> <op> ...");
        exit(2);
    }
    let mode = if args[1] == "reproduce" {
        UpstreamDefects::Reproduce
    } else {
        UpstreamDefects::Fix
    };
    larmorx_freesurfer_gca::register_io();
    let mut g = Globals::new(mode);
    g.threads = args[2].parse().unwrap_or(1);
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let env = Environment::from_pairs(std::env::vars().filter(|(k, _)| {
        matches!(
            k.as_str(),
            "FS_SKIP_TAGS" | "SHOW_NEG" | "FS_LEAVE_NANS" | "FREESURFER_HOME" | "FS_LICENSE"
        )
    }));
    let r = (|| -> Result<(), Fatal> {
        let g = &mut g;
        let read = |g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write, f: &str| {
            mri_read(g, out, err, &env, None, f, -1, true, -1, -1)
        };
        let mut mri_tmp = need(read(g, &mut out, &mut err, &args[3])?, "cannot read the input");
        if args[4] != "-" {
            let mask = need(read(g, &mut out, &mut err, &args[4])?, "cannot read the mask");
            for val in 0..MIN_WM_VAL {
                mri_mask(g, &mut out, &mut err, &env, Pair::Same(&mut mri_tmp), &mask, val, 0.0)?;
            }
        }
        let v = &mri_tmp.vg;
        let mut mri_inputs =
            mri_alloc_sequence(g, &mut out, &mut err, v.width, v.height, v.depth, mri_tmp.mtype, 1)?;
        mri_copy_header(g, &mut out, &mut err, &mri_tmp, Some(&mut mri_inputs))?;
        mri_copy_frame(g, &mut out, &mut err, Pair::Given(&mri_tmp, &mut mri_inputs), 0, 0)?;
        drop(mri_tmp);
        let mut gca: Gca = need(gca_read(g, &mut out, &mut err, None, &args[5])?, "cannot read the atlas");
        gca_free_gibbs(&mut gca);
        let mut transform = if args[6] != "-" {
            let mut t = need(
                transform_read(g, &mut out, &mut err, &env, None, &args[6])?,
                "cannot read the transform",
            );
            transform_invert(g, &mut out, &mut err, &env, None, &mut t, Some(&mri_inputs))?;
            t
        } else {
            need(
                transform_alloc(g, &mut out, &mut err, LINEAR_VOX_TO_VOX, None)?,
                "no transform",
            )
        };
        gca_unify_variance(&mut gca);
        let mut gcam = gcam_alloc(g, &mut err, gca.prior_width, gca.prior_height, gca.prior_depth)?;
        let loc = GcLocator::new(&gca);
        gcam_init(
            g, &mut out, &mut err, &env, None, &mut gcam, &mri_inputs, &gca, &loc, &mut transform,
            false,
        )?;
        out.flush().ok();
        let mut parms = default_parms();
        let mut a = 7;
        while a < args.len() {
            let op = args[a].as_str();
            println!("op {op}");
            let arg = |a: usize| need(args.get(a + 1).cloned(), "an op needs an argument");
            match op {
                "dump" => {
                    dump(g, &gcam, Some(&arg(a)));
                    a += 1;
                }
                "hash" => dump(g, &gcam, None),
                "write" => {
                    let f = arg(a);
                    let st = gcam_write(g, &mut out, &mut err, &env, None, &mut gcam, &f, 0)?;
                    println!("status {st}");
                    a += 1;
                }
                "pos" => {
                    let f = arg(a);
                    let src = need(gcam_read(g, &mut out, &mut err, &env, None, &f)?, "cannot read the morph");
                    if (src.width, src.height, src.depth) != (gcam.width, gcam.height, gcam.depth) {
                        need(None::<()>, "the morph's grid differs");
                    }
                    for (d, s) in gcam.nodes.iter_mut().zip(&src.nodes) {
                        d.x = s.x;
                        d.y = s.y;
                        d.z = s.z;
                    }
                    a += 1;
                }
                "metric" => {
                    gcam_compute_metric_properties(g, &mut out, &mut err, &env, &mut gcam)?;
                    println!("neg {}", gcam.neg);
                }
                "orig" => {
                    gcam_compute_original_properties(g, &mut out, &mut err, &env, &mut gcam)?;
                }
                "store" => {
                    gcam_store_metric_properties(g, &mut out, &mut err, &env, &mut gcam)?;
                }
                "reset" => {
                    gcam_copy_node_positions(g, &mut err, &mut gcam, CURRENT_POSITIONS, ORIGINAL_POSITIONS);
                    gcam_store_metric_properties(g, &mut out, &mut err, &env, &mut gcam)?;
                }
                "maxprior" => {
                    gcam_compute_max_prior_labels(g, &mut out, &mut err, &mut gcam, Some(&gca), &loc)?;
                }
                "energy" => {
                    let ll = gcam_log_likelihood_energy(g, &mut out, &mut err, &gcam, &gca, &mri_inputs)?;
                    bits("ll", ll);
                    bits("jac", gcam_jacobian_energy(g, &mut out, &gcam, Some(&mri_inputs)));
                    bits("smooth", gcam_smoothness_energy(g, &mut out, &gcam));
                    bits("label", gcam_label_energy(&gcam));
                }
                "sse" => {
                    let v = gcam_compute_sse(
                        g, &mut out, &mut err, &env, &mut gcam, &gca, &mri_inputs, &parms,
                    )?;
                    bits("sse", v);
                }
                "clear" => gcam_clear_gradient(&mut gcam),
                "tsmooth" => gcam_smoothness_term(g, &mut out, &mut gcam, parms.l_smoothness),
                "tjac" => gcam_jacobian_term(
                    g, &mut out, &mut err, &mut gcam, parms.l_jacobian, parms.ratio_thresh,
                ),
                "parm" => {
                    let (n, v) = (arg(a), need(args.get(a + 2).cloned(), "parm needs a value"));
                    set_parm(&mut parms, &n, &v);
                    a += 2;
                }
                other => {
                    out.flush().ok();
                    eprintln!("careg_probe: op {other} is not ported yet");
                    exit(3);
                }
            }
            out.flush().ok();
            err.flush().ok();
            a += 1;
        }
        Ok(())
    })();
    if let Err(e) = r {
        fatal(e);
    }
}
