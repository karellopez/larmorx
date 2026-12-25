// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The time of each stage of recon-all's second `mris_curvature` call (`-seed 1234 -thresh .999
//! -n -a 5 -w -distances 10 10 <surf>`) in the port: `fs_curvature_stages <surf> [threads] [records]`
//! prints the read, the neighbourhood, the sampled distances, the second fundamental form, the
//! indices and the outputs' seconds (no file written); with `records`, the distances sampled vertex record by vertex record
//! (`sample_distances_by_records`, FreeSurfer's loop as translated). A tool of the speed work
//! (`validation/probes/fs-speed/`); `perf` is not available to this account.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::random::set_random_seed;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::metric::{NORM_MEAN, normalize_curvature};
use larmorx_freesurfer_surf::nbhd::set_neighborhood_size_and_dist;
use larmorx_freesurfer_surf::props::histo_threshold_curvature;
use larmorx_freesurfer_surf::props4::total_variation;
use larmorx_freesurfer_surf::props5::{compute_curvature_indices, use_gaussian_curvature};
use larmorx_freesurfer_surf::props6::compute_second_fundamental_form_thresholded;
use larmorx_freesurfer_surf::props10::mris_average_curvatures;
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::sampdist::{sample_at_each_distance, sample_distances_by_records};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let name = a
        .get(1)
        .expect("usage: fs_curvature_stages <surface> [threads] [records]");
    let threads = a.get(2).map_or(1, |t| t.parse().expect("a thread count"));
    let records = a.get(3).is_some_and(|x| x == "records");
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let env = Environment::from_pairs([("OMP_NUM_THREADS", "1")]);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let mut sg = SurfGlobals::default();
    let mut t = Instant::now();
    let stage = |what: &str, t: &mut Instant| {
        println!("{what:<28} {:8.3} s", t.elapsed().as_secs_f64());
        *t = Instant::now();
    };
    set_random_seed(&mut g, 1234);
    let mut mris = readwrite::read(&mut g, &mut sg, &mut io, None, name, true)
        .expect("read")
        .expect("a surface");
    stage("MRISread", &mut t);
    set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut mris, 2).expect("nbhd");
    stage("SetNeighborhoodSizeAndDist", &mut t);
    if records {
        sample_distances_by_records(&mut g, &mut io, None, &mut mris, &[10; 11], 10)
    } else {
        sample_at_each_distance(&mut g, &mut io, None, &mut mris, 10, 10)
    }
    .expect("sample");
    stage("SampleAtEachDistance", &mut t);
    compute_second_fundamental_form_thresholded(&mut g, &mut sg, &mut io, None, &mut mris, 0.999)
        .expect("sff");
    stage("SecondFundamentalForm", &mut t);
    let _ = compute_curvature_indices(&mris);
    let _ = total_variation(&mut g, &mut io, &mris);
    stage("indices, variation", &mut t);
    use_gaussian_curvature(&mut mris);
    histo_threshold_curvature(&mut g, &mut io, None, &mut mris, 0.999).expect("histo");
    mris_average_curvatures(&mut mris, 5);
    normalize_curvature(&mut io, &mut mris, NORM_MEAN);
    stage("K: threshold, average", &mut t);
    std::mem::forget(mris);
}
