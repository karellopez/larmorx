// SPDX-License-Identifier: Apache-2.0
//! `-tmap` (`specs/mris_expand.md` §3): each vertex's own share of the thickness, from a volume or drawn.

use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Shape;

use super::options::{Options, Shares, failed};
use crate::mris_curvature::average;

/// The shares; none when every vertex takes the program's distance.
pub(super) fn shares(
    p: &mut Process,
    o: &Options,
    s: &Shape,
    distance: f32,
) -> Result<Option<Vec<f32>>, Stop> {
    let n = s.vertices();
    match &o.shares {
        None => Ok(None),
        Some(Shares::Map(name)) => {
            let Some(m) = p.mri_read_whole(name)? else {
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
            Ok(Some(v))
        }
        Some(Shares::Drawn([deviation, low, high], averages)) => {
            if *deviation == 0.0 {
                return Ok(None);
            }
            p.put_out(b"creating random tmap distances\n");
            let seed = p.pdf_tod_seed();
            p.set_random_seed(seed as i64);
            let mut v: Vec<f32> = (0..n)
                .map(|_| (f64::from(distance) + p.pdf_gaussian() * f64::from(*deviation)) as f32)
                .collect();
            average(s, &mut v, *averages, s.threads);
            for (k, v) in v.iter_mut().enumerate() {
                *v = if s.is_ripped(k) {
                    0.0
                } else {
                    v.clamp(*low, *high)
                };
            }
            if let Some(name) = &o.shares_to {
                let mut m = p.mri_alloc_sequence(n as i32, 1, 1, types::FLOAT, 1)?;
                m.voxels = Some(v.iter().flat_map(|v| v.to_le_bytes()).collect());
                p.mri_write(&mut m, name, -1)?;
            }
            Ok(Some(v))
        }
    }
}
