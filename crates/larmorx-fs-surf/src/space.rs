// SPDX-License-Identifier: Apache-2.0
//! A surface's positions moved between scanner and tkregister coordinates (`specs/freesurfer-surfio.md` §90).

use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::process::{Process, Stop};
use larmorx_fs_core::sse;

use crate::columns::Columns;
use crate::surface::Surface;

/// Every position multiplied by a 4 x 4 matrix (§16): FreeSurfer's float product of the matrix and `(x, y, z, 1)`.
pub(crate) fn multiply(at: &mut Columns, m: &Matrix) {
    let row = |r: i32| [m.at(r, 1), m.at(r, 2), m.at(r, 3), m.at(r, 4)];
    let rows = [row(1), row(2), row(3)];
    let plain =
        |r: &[f32; 4], x: f32, y: f32, z: f32| (((0.0 + x * r[0]) + y * r[1]) + z * r[2]) + r[3];
    let mut nan = false;
    let zip = at.x.iter_mut().zip(&mut at.y).zip(&mut at.z);
    let mut given: Vec<(usize, [f32; 3])> = Vec::new();
    for (v, ((x, y), z)) in zip.enumerate() {
        let was = [*x, *y, *z];
        let t = [0, 1, 2].map(|k| plain(&rows[k], was[0], was[1], was[2]));
        [*x, *y, *z] = t;
        if t.iter().any(|c| c.is_nan()) {
            nan = true;
            given.push((v, was));
        }
    }
    if nan {
        // a NaN result again with FreeSurfer's order of operands, which decides the NaN's bits
        for (v, was) in given {
            let p = [was[0], was[1], was[2], 1.0];
            let t = [0, 1, 2].map(|k| {
                let r = &rows[k];
                let q = |i: usize| sse::mul32(p[i], r[i]);
                let mut s = sse::add32(0.0, q(0));
                s = sse::add32(q(1), s);
                s = sse::add32(q(2), s);
                sse::add32(s, q(3))
            });
            at.set(v, t);
        }
    }
}

/// `MRISscanner2Tkr`: a surface in scanner coordinates moved to tkregister's (nothing for another).
pub(crate) fn scanner_to_tkregister(p: &mut Process, s: &mut Surface) -> Result<(), Stop> {
    if s.real_ras == 0 {
        return Ok(());
    }
    let scanner = p.vg_i_to_r(&s.geometry)?;
    let tkregister = p.tkr_vox2ras_from_vol_geom(&s.geometry)?;
    let back = p.inverse_of(&scanner)?;
    let m = p
        .matrix_multiply(Some(&tkregister), back.as_ref(), None)?
        .new_object();
    if let Some(m) = m {
        multiply(&mut s.position, &m);
    }
    s.real_ras = 0;
    Ok(())
}
