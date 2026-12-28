// SPDX-License-Identifier: Apache-2.0
//! `--hsynth` (`specs/mri_volsynth.md` §5): Gaussian noise whose variance changes from frame to frame as that of a series of residuals.

use larmorx_core::cscan::sscanf_i32;
use larmorx_core::defects::{FS_2008, FS_2518};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::{add64, div32, div64, mul64, narrow, sqrt64, widen};
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::input::Reader;
use larmorx_fs_volumes::text::doubles;
use larmorx_fs_volumes::voxels::Reading;

use super::options::lacking;

/// A frame's values.
fn frame(p: &mut Process, m: &Mri, f: i32) -> Result<Vec<f32>, Stop> {
    let mut v = vec![0f32; m.vox_per_vol as usize];
    Reading::of(p, m, f)?.read(0, &mut v);
    Ok(v)
}

pub(super) fn noise(p: &mut Process, names: &[Vec<u8>; 4]) -> Result<i32, Stop> {
    let [residuals, mask, norm, out] = names;
    let mut reader = Reader::default();
    let Some(m) = reader.read_named(p, residuals)? else {
        return Err(lacking(p, "--hsynth's residuals do not read"));
    };
    let reproduce = p.mode().reproduce();
    let told = ["status 1", "status 0"];
    let within = match reader.read_named(p, mask)? {
        Some(mask) => Some(frame(p, &mask, 0)?),
        None => {
            p.note(&FS_2008, told[usize::from(reproduce)]);
            if !reproduce {
                return Ok(1);
            }
            None
        }
    };
    let count = m.nframes.max(0) as usize;
    let mut frames = Vec::with_capacity(count);
    for f in 0..count {
        frames.push(frame(p, &m, f as i32)?);
    }
    let voxels = m.vox_per_vol as usize;
    let normed = sscanf_i32(norm).unwrap_or(0) != 0;
    let mut least = 0.0;
    if normed
        && within
            .as_ref()
            .is_some_and(|w| w.iter().any(|&v| v != 0.0 && v < 0.5))
    {
        // (such a voxel has no deviation, and counts)
        let told = ["left out", "divided by 0"];
        p.note(&FS_2518, told[usize::from(reproduce)]);
        if !reproduce {
            least = 0.5;
        }
    }
    let inside = |k: usize| {
        let mask = within.as_ref();
        mask.is_none_or(|w| w[k] != 0.0 && (least == 0.0 || w[k] >= least))
    };
    if normed {
        for k in 0..voxels {
            let mean = frames.iter().map(|v| f64::from(v[k])).sum::<f64>() / count as f64;
            let square = |v: &Vec<f32>| (f64::from(v[k]) - mean).powi(2);
            let variance = frames.iter().map(square).sum::<f64>() / (count as f64 - 1.0);
            let counted = within.as_ref().is_none_or(|w| w[k] >= 0.5);
            let deviation = if counted { variance.sqrt() as f32 } else { 0.0 };
            for v in &mut frames {
                v[k] = div32(v[k], deviation);
            }
        }
    }
    let variances: Vec<f64> = frames
        .iter()
        .map(|v| {
            let used = (0..voxels).filter(|&k| inside(k));
            let (sum, n) = used.fold((0.0, 0usize), |(sum, n), k| {
                (add64(sum, mul64(widen(v[k]), widen(v[k]))), n + 1)
            });
            div64(sum, n as f64)
        })
        .collect();
    let sum = variances.iter().fold(0.0, |s, &v| add64(s, v));
    let mean = div64(sum, count as f64);
    let variances: Vec<f64> = variances.iter().map(|&v| div64(v, mean)).collect();
    for (f, v) in variances.iter().enumerate() {
        p.put_out(&doubles(&format!("{f:2} %g\n"), &[*v]));
    }
    let g = &m.geom;
    let made = p.mri_randn(g.width, g.height, g.depth, m.nframes, 0.0, 1.0, None)?;
    let VolOut::New(mut made) = made else {
        return Err(Stop::Exit(1));
    };
    super::draws::with_header(p, &m, &mut made)?;
    made.kind = types::FLOAT;
    let to = made.voxels.as_deref_mut().unwrap_or_default();
    for (k, to) in to.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let scale = sqrt64(variances[k / voxels.max(1)]);
        let v = if inside(k % voxels.max(1)) {
            narrow(mul64(widen(f32::from_le_bytes(*to)), scale))
        } else {
            0.0
        };
        *to = v.to_le_bytes();
    }
    if p.mri_write(&mut made, out, -1)? != 0 {
        p.note(&FS_2008, told[usize::from(reproduce)]);
        return Ok(i32::from(!reproduce));
    }
    Ok(0)
}
