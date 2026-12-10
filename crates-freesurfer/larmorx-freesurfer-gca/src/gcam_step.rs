// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! One step of `mri_ca_register`'s integration (track A's relay 64; wave 3.3): from gcamorph.cpp
//! `gcamApplyGradient` (7023), `gcamClearMomentum` (7071) and `gcamUndoGradient` (7661). Serial
//! in FreeSurfer; each node is its own, so the nodes run on the call's threads here.

use std::io::Write;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::sse;

use crate::gcam::{GCAM_POSITION_INVALID, Gcam, for_each_node};
use crate::gcam_parms::GcamParms;

/// `gcamApplyGradient(gcam, parms)`: each node not position-invalid moves by `dx * dt + odx *
/// momentum` per axis (`float`), which becomes its momentum (`odx`); the position (`double`) adds
/// it. With `Gx`, `Gy`, `Gz` at a node, `GRAD: node(<x>,<y>,<z>): moving by (..) from (..) to
/// (..)` on standard output. An area-intensity coefficient (`l_area_intensity`) would rebuild
/// the node lookup table: not ported (`mri_ca_register` never sets it).
pub fn gcam_apply_gradient(g: &Globals, out: &mut dyn Write, gcam: &mut Gcam, parms: &GcamParms) {
    let dt = parms.dt as f32;
    let momentum = parms.momentum;
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let debug =
        gcam.width > gx && gx >= 0 && gcam.height > gy && gy >= 0 && gcam.depth > gz && gz >= 0;
    let before = debug.then(|| gcam.node(gx, gy, gz).clone());
    for_each_node(g.threads, &mut gcam.nodes, |n| {
        if n.invalid == GCAM_POSITION_INVALID {
            return;
        }
        let dx = sse::add(sse::mul(n.dx, dt), sse::mul(n.odx, momentum));
        let dy = sse::add(sse::mul(n.dy, dt), sse::mul(n.ody, momentum));
        let dz = sse::add(sse::mul(n.dz, dt), sse::mul(n.odz, momentum));
        n.odx = dx;
        n.ody = dy;
        n.odz = dz;
        n.x = sse::add64(n.x, f64::from(dx));
        n.y = sse::add64(n.y, f64::from(dy));
        n.z = sse::add64(n.z, f64::from(dz));
    });
    if let Some(b) = before.filter(|b| b.invalid != GCAM_POSITION_INVALID) {
        let n = gcam.node(gx, gy, gz);
        let _ = writeln!(
            out,
            "GRAD: node({gx},{gy},{gz}): moving by ({}, {}, {}) from ({},{},{}) to ({},{},{})",
            fmt_f(f64::from(n.odx), 2, 3),
            fmt_f(f64::from(n.ody), 2, 3),
            fmt_f(f64::from(n.odz), 2, 3),
            fmt_f(b.x, 2, 2),
            fmt_f(b.y, 2, 2),
            fmt_f(b.z, 2, 2),
            fmt_f(n.x, 2, 2),
            fmt_f(n.y, 2, 2),
            fmt_f(n.z, 2, 2)
        );
    }
}

/// `gcamClearMomentum(gcam)`: every node's momentum 0.
pub fn gcam_clear_momentum(gcam: &mut Gcam) {
    for n in &mut gcam.nodes {
        n.odx = 0.0;
        n.ody = 0.0;
        n.odz = 0.0;
    }
}

/// `gcamUndoGradient(gcam)`: each node not position-invalid moves back by its momentum, which
/// becomes 0. With `Gx`, `Gy`, `Gz` at a node, `UNGRAD: node(<x>,<y>,<z>): moving by (..) from
/// (..) to (..)` on standard output.
pub fn gcam_undo_gradient(g: &Globals, out: &mut dyn Write, gcam: &mut Gcam) {
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let debug =
        gcam.width > gx && gx >= 0 && gcam.height > gy && gy >= 0 && gcam.depth > gz && gz >= 0;
    let before = debug.then(|| gcam.node(gx, gy, gz).clone());
    for_each_node(g.threads, &mut gcam.nodes, |n| {
        if n.invalid == GCAM_POSITION_INVALID {
            return;
        }
        let (dx, dy, dz) = (n.odx, n.ody, n.odz);
        n.odx = 0.0;
        n.ody = 0.0;
        n.odz = 0.0;
        n.x = sse::sub64(n.x, f64::from(dx));
        n.y = sse::sub64(n.y, f64::from(dy));
        n.z = sse::sub64(n.z, f64::from(dz));
    });
    if let Some(b) = before.filter(|b| b.invalid != GCAM_POSITION_INVALID) {
        let n = gcam.node(gx, gy, gz);
        let _ = writeln!(
            out,
            "UNGRAD: node({gx},{gy},{gz}): moving by ({}, {}, {}) from ({},{},{}) to ({},{},{})",
            fmt_f(f64::from(b.odx), 2, 3),
            fmt_f(f64::from(b.ody), 2, 3),
            fmt_f(f64::from(b.odz), 2, 3),
            fmt_f(b.x, 2, 1),
            fmt_f(b.y, 2, 1),
            fmt_f(b.z, 2, 1),
            fmt_f(n.x, 2, 1),
            fmt_f(n.y, 2, 1),
            fmt_f(n.z, 2, 1)
        );
    }
}
