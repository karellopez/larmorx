// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! fs.deform's quadratic curvature fit (`mris_inflate -curv`, relay 71 of track D): the plain-array
//! path gives every vertex it takes the same `e`, bit for bit, as FreeSurfer's matrices (fs.core's
//! pseudo-inverse and products), with nothing printed or noted, on the golden cases' small closed
//! surface at 2 and 3 hops; the program's outputs against FreeSurfer's own are
//! `mris_inflate_golden`'s and the probe's.

#[allow(dead_code)]
#[path = "mris_inflate_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_deform::curv::compare_fit_paths;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::{mp_slow, nbhd, props, readwrite};

#[test]
fn the_plain_fit_is_the_matrices_fit() {
    let td = tempfile::tempdir().expect("a folder");
    common::write_inputs(td.path());
    for nsize in [2, 3] {
        let mut g = Globals::new(UpstreamDefects::Fix);
        let mut sg = SurfGlobals::default();
        let env = Environment::default();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            env: &env,
        };
        let mut mris = readwrite::read(&mut g, &mut sg, &mut io, Some(td.path()), "lh.cube", true)
            .expect("no fatal error")
            .expect("a surface");
        nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut mris, nsize)
            .expect("the neighbourhood");
        mp_slow::compute_normals(&mut g, &sg, &mut io, &mut mris);
        props::compute_tangent_planes(&mut g, &mut io, &mut mris);
        let (fast, same, slow) = compare_fit_paths(&mut g, &mris).expect("no fatal error");
        assert!(fast > 200, "the plain arrays took {fast} vertices");
        assert_eq!(
            same,
            fast,
            "{} of {fast} differ ({slow} left to the matrices)",
            fast - same
        );
    }
}
