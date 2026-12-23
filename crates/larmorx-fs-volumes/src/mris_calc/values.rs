// SPDX-License-Identifier: Apache-2.0
//! The values of an input (`specs/mris_calc.md` §2): a volume's, a curvature file's, a number.
//!
//! FreeSurfer packs a volume into an array whose slice index runs fastest, and counts and sums in that
//! order. Here the values stay where the volume has them; what depends on the order goes through
//! [`Values::packed`], sixteen columns of a slice at a time.

use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use crate::voxels::Reading;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Volume,
    Curvature,
    Number,
}

/// An input's values.
pub enum Values {
    Volume(Box<Mri>),
    Curvature(Vec<f32>),
    /// As often as the other input has values.
    Number(f32),
    /// An input that could not be read.
    None,
}

/// A volume's columns, rows, slices and frames.
pub type Shape = [usize; 4];

pub fn shape_of(m: &Mri) -> Shape {
    let g = &m.geom;
    [g.width, g.height, g.depth, m.nframes].map(|n| n.max(0) as usize)
}

/// The place in the memory of the `i`th value of FreeSurfer's order.
pub fn place([w, h, d, _]: Shape, i: usize) -> usize {
    let (z, i) = (i % d, i / d);
    let (y, i) = (i % h, i / h);
    let (x, f) = (i % w, i / w);
    x + w * (y + h * (z + d * f))
}

impl Values {
    pub fn count(&self) -> usize {
        match self {
            Values::Volume(m) => shape_of(m).iter().product(),
            Values::Curvature(v) => v.len(),
            Values::Number(_) | Values::None => 0,
        }
    }

    /// The values in FreeSurfer's order, some at a time.
    pub fn packed(&self, p: &mut Process, mut each: impl FnMut(&[f32])) -> Result<(), Stop> {
        const COLUMNS: usize = 16;
        let m = match self {
            Values::Volume(m) => m,
            Values::Curvature(v) => {
                each(v);
                return Ok(());
            }
            Values::Number(_) | Values::None => return Ok(()),
        };
        let [w, h, d, frames] = shape_of(m);
        let mut columns = vec![0f32; COLUMNS * h * d];
        for f in 0..frames {
            let from = Reading::of(p, m, f as i32)?;
            for x in (0..w).step_by(COLUMNS) {
                let n = COLUMNS.min(w - x);
                let mut row = [0f32; COLUMNS];
                for z in 0..d {
                    for y in 0..h {
                        from.read(x + w * (y + h * z), &mut row[..n]);
                        for (c, &v) in row[..n].iter().enumerate() {
                            columns[(c * h + y) * d + z] = v;
                        }
                    }
                }
                each(&columns[..n * h * d]);
            }
        }
        Ok(())
    }

    /// Every value in FreeSurfer's order.
    pub fn all_packed(&self, p: &mut Process) -> Result<Vec<f32>, Stop> {
        let mut all = Vec::with_capacity(self.count());
        self.packed(p, |v| all.extend_from_slice(v))?;
        Ok(all)
    }
}

/// A `float` volume like `like`, without its voxels' values.
pub fn volume_like(p: &mut Process, like: &Mri) -> Result<Mri, Stop> {
    let g = &like.geom;
    let size = (g.width, g.height, g.depth);
    let mut m = p.mri_alloc_sequence(size.0, size.1, size.2, types::FLOAT, like.nframes)?;
    p.mri_copy_header(like, Some(&mut m))?;
    p.copy_pulse_parameters(like, &mut m);
    Ok(m)
}
