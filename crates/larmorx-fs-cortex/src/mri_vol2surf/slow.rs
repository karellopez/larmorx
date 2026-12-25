// SPDX-License-Identifier: Apache-2.0
//! The volume read by `sinc` and by cubic B-splines, a point and a frame at a time.

use std::sync::Mutex;

use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::sse::{add32, mul64, narrow, widen};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;

use super::options::Interpolation;
use super::sample::{Gather, Wanted};

/// The vertices of a job.
const PIECE: usize = 512;
/// The half width of `sinc`.
const REACH: i32 = 5;

/// The values of the points `at` (by step and vertex, in voxels) that fall in the volume, as [`Wanted::values`] gives them.
/// `first_only`: the first frame's in all.
#[allow(clippy::too_many_arguments)]
pub(crate) fn values(
    p: &mut Process,
    volume: &Mri,
    how: Interpolation,
    w: &Wanted,
    at: &(impl Fn(usize, usize) -> Option<[f32; 3]> + Sync),
    first_only: bool,
    to: &mut [u8],
    threads: usize,
) -> Result<(), Stop> {
    let mut quiet = Process::silent(p.env.clone(), p.mode());
    let spline = match how {
        Interpolation::Cubic => Some(quiet.mri_to_bspline(volume, None, 3)?),
        _ => None,
    };
    let n = w.vertices;
    let to = to.as_chunks_mut::<4>().0;
    let jobs: Vec<_> = (to.chunks_mut(n.max(1)).enumerate())
        .flat_map(|(f, frame)| {
            let pieces = frame.chunks_mut(PIECE).enumerate();
            pieces.map(move |(k, piece)| (f, k * PIECE, piece))
        })
        .collect();
    let stopped = Mutex::new(None);
    let part = 1.0 / w.steps as f64;
    let (env, mode) = (&p.env, p.mode());
    each(threads, jobs, |(f, first, piece)| {
        let mut quiet = Process::silent(env.clone(), mode);
        let f = if first_only { 0 } else { f as i32 };
        let mut one = |s: usize, v: usize| -> Result<f32, Stop> {
            if !w.places[s * n + v].inside() {
                return Ok(0.0);
            }
            let Some(at) = at(s, v) else { return Ok(0.0) };
            let [x, y, z] = at.map(f64::from);
            let mut value = 0.0;
            match &spline {
                Some(b) => {
                    value = quiet.mri_sample_bspline(b, x, y, z, f)?.1.unwrap_or(0.0);
                }
                None => {
                    quiet.mri_sinc_sample_volume_frame(volume, x, y, z, f, REACH, &mut value)?;
                }
            }
            Ok(narrow(value))
        };
        for (k, x) in piece.iter_mut().enumerate() {
            let mut sum = 0f32;
            for s in 0..w.steps {
                let new = match one(s, first + k) {
                    Ok(v) => v,
                    Err(e) => {
                        let mut stopped = stopped.lock().unwrap_or_else(|e| e.into_inner());
                        *stopped = Some(e);
                        return;
                    }
                };
                sum = match (s, w.gather) {
                    (0, _) => new,
                    (_, Gather::Mean) => add32(new, sum),
                    (_, Gather::Largest) if sum < new => new,
                    _ => sum,
                };
            }
            if w.steps > 1 && w.gather == Gather::Mean {
                sum = narrow(mul64(part, widen(sum)));
            }
            *x = sum.to_le_bytes();
        }
    });
    match stopped.into_inner().unwrap_or_else(|e| e.into_inner()) {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
