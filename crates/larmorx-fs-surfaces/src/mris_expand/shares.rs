// SPDX-License-Identifier: Apache-2.0
//! `-tmap` (`specs/mris_expand.md` §3): each vertex's own share of the thickness, from a volume or drawn.

use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Shape;

use super::options::{Options, failed};
use crate::mris_curvature::average;

/// The shares; none when there is no map and none are drawn.
pub(super) fn shares(
    p: &mut Process,
    o: &Options,
    s: &Shape,
    distance: f32,
) -> Result<Option<Vec<f32>>, Stop> {
    let n = s.vertices();
    if let Some(name) = &o.map {
        let Some(m) = crate::volumes::read_whole(p, name)? else {
            return Err(failed(
                p,
                codes::NO_FILE,
                &[b"could not read tmap vertex percentages from ", name, b"\n"],
            ));
        };
        if m.geom.width as usize != n {
            let t = format!("tmap width {} != mris->nvertices {n} in ", m.geom.width);
            return Err(failed(p, codes::NO_FILE, &[t.as_bytes(), name, b"\n"]));
        }
        let mut v = Vec::with_capacity(n);
        for x in 0..n {
            v.push(p.mri_get_vox_val(&m, x as i32, 0, 0, 0, 0)?);
        }
        return Ok(Some(v));
    }
    let Some(d) = o.drawn() else {
        return Ok(None);
    };
    p.put_out(b"creating random tmap distances\n");
    let seed = p.pdf_tod_seed();
    p.set_random_seed(seed as i64);
    let mut v: Vec<f32> = (0..n)
        .map(|_| (f64::from(distance) + p.pdf_gaussian() * f64::from(d.deviation)) as f32)
        .collect();
    average(s, &mut v, d.averages, s.threads);
    let [low, high] = d.limits;
    for (k, v) in v.iter_mut().enumerate() {
        if s.is_ripped(k) {
            *v = 0.0;
            continue;
        }
        // (limits the wrong way round: the lower one last)
        if *v > high {
            *v = high;
        }
        if *v < low {
            *v = low;
        }
    }
    if let Some(name) = &o.shares_to {
        p.put_out(&[b"writing random tmap to ", &name[..], b"\n"].concat());
        let mut m = p.mri_alloc_sequence(n as i32, 1, 1, types::FLOAT, 1)?;
        m.voxels = Some(v.iter().flat_map(|v| v.to_le_bytes()).collect());
        crate::volumes::write(p, &mut m, name, -1)?;
    }
    Ok(Some(v))
}
