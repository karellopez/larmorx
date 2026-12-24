// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `tri_tri_intersect` can say that two triangles meet that are far apart, in or near a common plane
//! (`validation/investigations/freesurfer-tritri-apart/`): why no bound on the distance between two
//! faces may stand for its answer.

use larmorx_freesurfer_surf::tritri::tri_tri_intersect;

/// Two triangles of ordinary size, 0.95 mm apart.
#[test]
fn two_triangles_apart_are_said_to_meet() {
    let v = [
        [-10.758490562438965, -63.17610549926758, 16.450780868530273],
        [-11.14309024810791, -63.6988410949707, 16.93079948425293],
        [-11.094393730163574, -64.31407165527344, 16.30853271484375],
    ];
    let u = [
        [-10.427148818969727, -63.303932189941406, 15.560819625854492],
        [-10.121238708496094, -62.479915618896484, 15.51539421081543],
        [-9.928750038146973, -63.16120529174805, 14.49819564819336],
    ];
    // a direction that keeps them apart: every corner of the one 0.95 mm beyond the other's
    let d: [f64; 3] = [-0.4037, 0.0047, 0.9149];
    let along = |p: [f64; 3]| p[0] * d[0] + p[1] * d[1] + p[2] * d[2];
    let from = v.map(along).into_iter().fold(f64::MAX, f64::min);
    let to = u.map(along).into_iter().fold(f64::MIN, f64::max);
    assert!(from - to > 0.94, "{from} {to}");
    assert_eq!(tri_tri_intersect(v[0], v[1], v[2], u[0], u[1], u[2]), 1);
}
