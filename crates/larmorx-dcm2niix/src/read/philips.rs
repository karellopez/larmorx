// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Philips' private elements (groups 2001 and 2005).

use larmorx_core::defects;

use super::value::Value;
use super::{Element, Reader};
use crate::code::{self, Manufacturer};
use crate::tags as t;

impl Reader<'_> {
    /// Whether the element is one of these.
    pub(super) fn philips(&mut self, e: &Element, v: &mut Value) -> bool {
        let philips = self.maker() == Manufacturer::Philips;
        let len = e.len;
        match e.tag {
            // Whatever the maker.
            t::PRIVATE_CREATOR => {
                if self.maker() == Manufacturer::Unknown {
                    self.d.manufacturer = Manufacturer::from_name(v.bytes());
                }
            }
            t::MR_IMAGE_DYNAMIC_SCAN_BEGIN_TIME => {
                if len == 4 {
                    let begin = v.f32();
                    self.dynamic_scan_begin = begin;
                    if begin < self.min_dynamic_scan_begin {
                        self.min_dynamic_scan_begin = begin;
                    }
                    if begin > self.max_dynamic_scan_begin {
                        self.max_dynamic_scan_begin = begin;
                    }
                }
            }
            t::NUMBER_OF_DYNAMIC_SCANS => self.dynamic_scans = v.text_int(),
            t::MR_ACQUISITION_TYPE_PHILIPS => {
                if len > 1 {
                    self.d.is_3d_acq = v.byte(0) == b'3' && v.upper(1) == b'D';
                }
            }
            t::ANGULATION_RL => self.d.angulation[1] = v.f32(),
            t::ANGULATION_AP => self.d.angulation[2] = v.f32(),
            t::ANGULATION_FH => self.d.angulation[3] = v.f32(),
            t::MR_STACK_OFFCENTRE_RL => self.d.stack_offcentre[1] = v.f32(),
            t::MR_STACK_OFFCENTRE_AP => self.d.stack_offcentre[2] = v.f32(),
            t::MR_STACK_OFFCENTRE_FH => self.d.stack_offcentre[3] = v.f32(),
            t::SLICE_ORIENT => {
                self.d.slice_orient = match v.text().as_bytes().first().map(u8::to_ascii_uppercase)
                {
                    Some(b'S') => code::ORIENT_SAGITTAL,
                    Some(b'C') => code::ORIENT_CORONAL,
                    _ => code::ORIENT_TRANSVERSE,
                };
            }

            t::PHILIPS_SLOPE if philips => {
                if len == 4 {
                    self.d.inten_scale_philips = v.f32();
                }
            }
            t::TR_ARRAY if philips => {
                let n = (len / 4).min(4) as usize;
                if n >= 2 {
                    let trs = v.floats(n);
                    self.d.number_of_tr = trs.iter().filter(|&&tr| tr > 0.0).count() as i32;
                    // The original goes on into the next element's case and takes the first
                    // repetition time's bits for the volume's number (DCM-05).
                    if self.volume_number < 1 && v.int() > 0 {
                        self.notices
                            .add(&defects::DCM_05, "several repetition times (2005,1030)");
                        if self.notices.reproduce() {
                            self.volume_number = v.int();
                        }
                    }
                }
            }
            t::FMRI_STATUS_INDICATION_PHILIPS if philips => {
                if self.volume_number < 1 && v.int() > 0 {
                    self.volume_number = v.int();
                }
            }
            t::DIFFUSION_B_VALUE_PHILIPS if philips => {
                self.b0_philips = v.f32();
                self.diffusion
                    .b_value(self.b0_philips, &mut self.d, &mut self.volumes);
            }
            t::PHASE_NUMBER if philips => self.d.phase_number = v.text_int(),
            t::SLICE_NUMBER_MR_PHILIPS if philips => {
                let slice = v.text_int();
                self.slice_number_philips = slice;
                let f = &mut self.frames;
                // The public position where there is one.
                let at = [f.position, f.position_private]
                    .into_iter()
                    .find(|p| p.known());
                if let Some(at) = at {
                    if slice == 1 {
                        f.first = at;
                    }
                    if slice == self.locations_philips {
                        f.last = at;
                    }
                }
            }
            t::EPI_FACTOR_PHILIPS if philips => self.echo_train_length_philips = v.int(),
            t::PREPULSE_DELAY if philips => self.d.ti = v.f32(),
            t::PREPULSE_TYPE if philips => {
                if len >= 3 {
                    let letters = [v.upper(0), v.upper(1), v.upper(2)];
                    let inversion = letters == *b"INV";
                    // The original takes every other prepulse for an inversion (DCM-10).
                    let taken = letters[0] != b'I' && letters[1] != b'N' && letters[2] != b'V';
                    if inversion != taken {
                        let kind = String::from_utf8_lossy(&letters).into_owned();
                        self.notices
                            .add(&defects::DCM_10, format!("the prepulse {kind}"));
                    }
                    self.d.is_ir |= if self.fix() { inversion } else { taken };
                }
            }
            t::NUMBER_OF_SLICES_MR_PHILIPS if philips => self.locations_philips = v.int(),
            t::PARTIAL_MATRIX_SCANNED_PHILIPS if philips => {
                self.d.is_partial_fourier |= len >= 2 && v.upper(0) == b'Y'
            }
            t::WATER_FAT_SHIFT_PHILIPS if philips => self.d.water_fat_shift = v.f32(),
            t::DIFFUSION_DIRECTION_RL | t::DIFFUSION_DIRECTION_AP | t::DIFFUSION_DIRECTION_FH
                if philips =>
            {
                let axis = match e.tag {
                    t::DIFFUSION_DIRECTION_RL => 0,
                    t::DIFFUSION_DIRECTION_AP => 1,
                    _ => 2,
                };
                let g = v.f32();
                self.gradient_philips[axis] = g;
                self.diffusion
                    .component(axis, g, &mut self.d, &mut self.volumes);
            }
            t::DEEP_LEARNING_PHILIPS if philips => {
                if v.text().contains("_AI") {
                    self.d.is_deep_learning = true;
                    v.large_text_into(&mut self.d.deep_learning_text);
                }
                // The original goes on as if the private frame sequence began here (DCM-16).
                self.as_if_private = !self.private_frame;
                if self.notices.reproduce() {
                    self.private_frame = true;
                }
            }
            t::PRIVATE_PER_FRAME_SQ if philips => {
                self.private_frame = true;
                self.as_if_private = false;
            }
            t::MR_IMAGE_GRADIENT_ORIENTATION_NUMBER if philips => {
                self.gradient_orientation_number = v.text_int()
            }
            t::MR_IMAGE_LABEL_TYPE if philips => {
                if len >= 2 {
                    match v.upper(0) {
                        b'L' => self.d.asl_flags = code::ASL_PHILIPS_LABEL,
                        b'C' => self.d.asl_flags = code::ASL_PHILIPS_CONTROL,
                        _ => {}
                    }
                }
            }
            t::MR_STACK_TABLE_POS_LONG if philips => {
                self.d.csa.table_pos[3] = -v.f32();
                self.d.csa.table_pos[0] = 1.0;
            }
            t::MR_IMAGE_DIFF_B_VALUE_NUMBER if philips => {
                self.philips_b_value_number = v.text_int()
            }
            t::MR_IMAGE_DIFF_VOLUME_NUMBER if philips => self.philips_volume_number = v.text_int(),
            _ => return false,
        }
        true
    }
}
