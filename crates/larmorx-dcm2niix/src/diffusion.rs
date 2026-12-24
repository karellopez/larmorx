// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The b-value and gradient direction of each volume of a file, gathered from elements that come in
//! any order (Robert Reid's part of dcm2niix, 2017).

use crate::header::{DicomHeader, MAX_FRAMES, Volumes};

/// What has been read of the current volume.
#[derive(Clone, Debug)]
pub(crate) struct Diffusion {
    /// Whether the slice lies where the file's first slice does: one entry per volume is kept.
    at_first_position: bool,
    /// A Philips image without a direction (a trace image).
    non_directional: bool,
    /// The b-value (-1: not read yet) and the direction (2: not read yet).
    v: [f32; 4],
    /// The b-matrix's first element, NaN until read (Bruker).
    b_xx: f64,
}

impl Default for Diffusion {
    fn default() -> Diffusion {
        Diffusion {
            at_first_position: false,
            non_directional: false,
            v: [-1.0, 2.0, 2.0, 2.0],
            b_xx: f64::NAN,
        }
    }
}

impl Diffusion {
    /// (0018,9075): the value's first bytes.
    pub fn directionality(&mut self, value: &[u8], d: &mut DicomHeader, volumes: &mut Volumes) {
        self.non_directional =
            !(value.starts_with(b"DIRECTIONAL") || value.starts_with(b"BMATRIX"));
        if self.non_directional {
            // There may be no direction for this frame.
            self.v[1..].fill(0.0);
        }
        self.update(d, volumes);
    }

    /// One component of the direction.
    pub fn component(&mut self, axis: usize, v: f32, d: &mut DicomHeader, volumes: &mut Volumes) {
        self.v[axis + 1] = v;
        self.update(d, volumes);
    }

    /// (0018,9089): the direction, left out where the volume has none.
    pub fn orientation(&mut self, v: [f32; 3], d: &mut DicomHeader, volumes: &mut Volumes) {
        self.v[1..].copy_from_slice(if self.non_directional { &[0.0; 3] } else { &v });
        self.update(d, volumes);
    }

    pub fn b_value(&mut self, b: f32, d: &mut DicomHeader, volumes: &mut Volumes) {
        self.v[0] = b;
        self.update(d, volumes);
    }

    /// The b-matrix's xx element.
    pub fn b_matrix_xx(&mut self, b: f64, d: &mut DicomHeader, volumes: &mut Volumes) {
        self.b_xx = b;
        self.update(d, volumes);
    }

    pub fn position(&mut self, first: bool, d: &mut DicomHeader, volumes: &mut Volumes) {
        self.at_first_position = first;
        self.update(d, volumes);
    }

    /// Keeps the volume once its b-value and direction are both there.
    fn update(&mut self, d: &mut DicomHeader, volumes: &mut Volumes) {
        if !(self.at_first_position && self.v[0] >= 0.0) {
            return;
        }
        // A component may be a little above 1; 2 is "not read".
        if self.v[1..].iter().any(|&x| f64::from(x) > 1.5) {
            // Bruker leaves the direction out at low b-values but gives a b-matrix.
            if f64::from(self.v[0]) < 100.0 && !self.b_xx.is_nan() {
                self.v[1..].fill(0.0);
            } else {
                return;
            }
        }
        let csa = &mut d.csa;
        csa.num_dti += 1;
        if csa.num_dti == 2 {
            volumes.set_direction(0, csa.dti_v); // several volumes: the first one's too
        }
        csa.dti_v = self.v;
        if csa.num_dti > 1 && (csa.num_dti as usize) < MAX_FRAMES {
            volumes.set_direction(csa.num_dti as usize - 1, self.v);
        }
        *self = Diffusion::default();
    }
}
