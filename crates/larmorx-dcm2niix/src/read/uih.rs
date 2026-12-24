// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! United Imaging's private elements (group 0065).

use super::value::{Value, atof};
use super::{Element, Reader};
use crate::code::{self, Manufacturer};
use crate::csa::whole;
use crate::tags as t;
use crate::text::only_after_key;

impl Reader<'_> {
    /// Whether the element is one of these.
    pub(super) fn uih(&mut self, e: &Element, v: &mut Value) -> bool {
        if self.maker() != Manufacturer::Uih {
            return false;
        }
        match e.tag {
            t::PE_DIRECTION_DISPLAYED_UIH => {
                v.text_into(&mut self.d.phase_encoding_direction_displayed_uih)
            }
            t::DIFFUSION_B_VALUE_UIH => {
                let [b] = v.doubles::<1>();
                self.b0_philips = b;
                self.diffusion.b_value(b, &mut self.d, &mut self.volumes);
            }
            t::PARALLEL_INFORMATION_UIH => {
                // `F:2S`: twofold.
                let mut factor = v.text();
                only_after_key(&mut factor, b':');
                self.d.accel_factor_pe = atof(factor.as_bytes()) as f32;
            }
            t::NUMBER_OF_IMAGES_IN_GRID_UIH => {
                self.d.number_of_images_in_grid_uih = whole(f64::from(v.text_f32()));
                self.d.csa.mosaic_slices = self.d.number_of_images_in_grid_uih;
            }
            t::PHASE_ENCODING_DIRECTION_POSITIVE_UIH => match v.text_int() {
                1 => self.d.phase_encoding_ge = code::GE_POLARITY_FLIPPED,
                0 => self.d.phase_encoding_ge = code::GE_POLARITY_UNFLIPPED,
                _ => {}
            },
            t::DIFFUSION_GRADIENT_DIRECTION_UIH => {
                self.uih_dwi = true;
                self.d.csa.dti_v[1..].copy_from_slice(&v.doubles::<3>());
            }
            _ => return false,
        }
        true
    }
}
