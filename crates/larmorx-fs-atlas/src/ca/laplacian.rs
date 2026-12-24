// SPDX-License-Identifier: Apache-2.0
//! `-f` (`specs/mri_ca_label.md` §5.2): the input weighted by its second derivative along its gradient,
//! written with the weights, and nothing else.

use larmorx_core::defects::FS_291;
use larmorx_core::math::tanhf_glibc;
use larmorx_fs_core::Process;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;

use super::program::file_name;
use crate::em::intensity;
use crate::em::program::{End, fatal};
use crate::mgh::Place;

/// The window of the derivative.
const WINDOW: i32 = 5;

/// Writes `lap.mgz` and `filtered.mgz`; the program's status.
pub fn weigh(p: &mut Process, input: &Mri, place: &Place) -> Result<i32, End> {
    let bytes = input.kind == types::UCHAR;
    if !bytes && !p.mode().reproduce() {
        p.note(
            &FS_291,
            "-f: an input that is not of bytes is refused (FreeSurfer reads it as bytes)",
        );
        p.errno = 0;
        return Err(fatal(p, codes::UNSUPPORTED, b"-f needs an image of bytes"));
    }
    let (w, h, d) = (input.geom.width, input.geom.height, input.geom.depth);
    let mut weights = Vec::with_capacity((w * h * d) as usize);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let second = p.mri_voxel_gradient_dir_2nd_derivative(input, (x, y, z), WINDOW)?;
                weights.push(127.0f32 * (1.0 + tanhf_glibc(second / 30.0)));
            }
        }
    }
    let write = |p: &mut Process, values: &[f32], name: &[u8]| -> Result<Vec<u8>, End> {
        let mut out = p.mri_alloc_sequence(w, h, d, input.kind, 1)?;
        p.mri_copy_header(input, Some(&mut out))?;
        let mut held = Vec::with_capacity(input.voxels.as_ref().map_or(0, Vec::len));
        for &v in values {
            intensity::store(&mut held, v, input.kind);
        }
        out.voxels = Some(held.clone());
        p.mri_write(&mut out, &file_name(name, place), 0)?;
        Ok(held)
    };
    let held = write(p, &weights, b"lap.mgz")?;
    // (every volume read and written as one of bytes: byte x of each row)
    let size = held.len() / weights.len().max(1);
    let row = w as usize * size;
    let source = input.voxels.as_deref().unwrap_or_default();
    let mut filtered = source.to_vec();
    for (k, out) in filtered.chunks_exact_mut(row.max(1)).enumerate() {
        for x in 0..w as usize {
            let at = k * row + x;
            let v = f32::from(source[at]) * (f32::from(held[at]) / 128.0);
            out[x] = v.clamp(0.0, 255.0).round() as u8;
        }
    }
    let mut out = p.mri_alloc_sequence(w, h, d, input.kind, 1)?;
    p.mri_copy_header(input, Some(&mut out))?;
    out.voxels = Some(filtered);
    p.mri_write(&mut out, &file_name(b"filtered.mgz", place), 0)?;
    Ok(1)
}
