// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The gradient terms of a surface's deformation (`utils/mrisurf_deform.cpp`, queue item 3.4-06;
//! relay 66 of track D, for `mris_smooth`'s `-g` path): [`marked_spring_term`].

use std::io::Write;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::NO_ERROR;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse::{add, div, mul64, sub};
use larmorx_freesurfer_surf::mris::Mris;

/// `MRISmarkedSpringTerm(mris, l_spring)`: nothing when `l_spring` is 0 (`FZERO`). Each unripped
/// marked vertex (in vertex order) moves towards its unripped 1-hop neighbours: the sum of their
/// offsets `neighbour - vertex` (in `float`, neighbour by neighbour), divided by their count when
/// there are any, times `l_spring` (in double, stored as `float`), added to the vertex's gradient
/// `dx, dy, dz`; for the vertex `Gdiag_no` `v <vno> marked spring term:  (<sx>, <sy>, <sz>)`
/// (`%2.3f`) on standard output. A vertex moved earlier in the loop is read at its position (the
/// gradient never moves it). Returns `NO_ERROR`.
pub fn marked_spring_term(g: &Globals, out: &mut dyn Write, mris: &mut Mris, l_spring: f64) -> i32 {
    if fzero(l_spring) {
        return NO_ERROR;
    }
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..n {
        let s = {
            let v = mris.vertex(vno);
            if v.ripflag != 0 || v.marked == 0 {
                continue;
            }
            let (x, y, z) = (v.x, v.y, v.z);
            let vt = mris.topology(vno);
            let vnum = usize::try_from(vt.vnum).unwrap_or(0);
            let list: &[i32] = if vnum == 0 {
                &[]
            } else {
                &vt.v.as_deref().expect("VERTEX_TOPOLOGY::v is NULL")[..vnum]
            };
            let (mut sx, mut sy, mut sz) = (0.0f32, 0.0f32, 0.0f32);
            let mut count = 0i32;
            for &m in list {
                let vn = mris.vertex(usize::try_from(m).expect("a neighbour outside the surface"));
                if vn.ripflag == 0 {
                    sx = add(sx, sub(vn.x, x));
                    sy = add(sy, sub(vn.y, y));
                    sz = add(sz, sub(vn.z, z));
                    count += 1;
                }
            }
            if count > 0 {
                let c = count as f32;
                (sx, sy, sz) = (div(sx, c), div(sy, c), div(sz, c));
            }
            (sx, sy, sz)
        };
        // `l_spring * s` in double, stored as `float`
        let sx = mul64(l_spring, f64::from(s.0)) as f32;
        let sy = mul64(l_spring, f64::from(s.1)) as f32;
        let sz = mul64(l_spring, f64::from(s.2)) as f32;
        let v = mris.vertex_mut(vno);
        v.dx = add(v.dx, sx);
        v.dy = add(v.dy, sy);
        v.dz = add(v.dz, sz);
        if vno as i32 == g.gdiag_no {
            let w = |x: f32| fmt_f(f64::from(x), 2, 3);
            let _ = writeln!(
                out,
                "v {vno} marked spring term:  ({}, {}, {})",
                w(sx),
                w(sy),
                w(sz)
            );
        }
    }
    NO_ERROR
}
