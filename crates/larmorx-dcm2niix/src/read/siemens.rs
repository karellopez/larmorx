// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Siemens' private elements (groups 0019, 0021, 0029 and 0051), and the few of these groups that
//! any maker may write.

use larmorx_core::cscan::{strtof, strtol10};
use larmorx_core::defects;

use super::value::{Value, atoi};
use super::{Element, Reader};
use crate::code::{self, Manufacturer};
use crate::header::MAX_EPI_3D;
use crate::message::text;
use crate::tags as t;
use crate::text::{Text, only_after_key, only_digits};

impl Reader<'_> {
    /// Whether the element is one of these.
    pub(super) fn siemens(&mut self, e: &Element, v: &mut Value) -> bool {
        let siemens = self.maker() == Manufacturer::Siemens;
        let len = e.len;
        match e.tag {
            // Whatever the maker.
            t::DWELL_TIME => self.d.dwell_time = v.text_int(),
            t::LAST_SCAN_LOC => self.d.last_scan_loc = v.text_f32(),
            t::BANDWIDTH_PER_PIXEL_PHASE_ENCODE => {
                self.d.bandwidth_per_pixel_phase_encode = v.f64()
            }
            t::SCAN_OPTIONS_SIEMENS => v.large_text_into(&mut self.scan_options_siemens),
            t::PAT_MODE_TEXT | t::IMA_PAT_MODE_TEXT => self.acceleration(&v.text()),
            t::GEIIS_FLAG => {
                if len > 4 && v.peek(0, 4) == b"GEII" {
                    self.log.warning(text![
                        "GEIIS violates the DICOM standard. Inspect results and admonish your vendor.\n"
                    ]);
                    self.open_icon();
                }
            }
            t::CSA_IMAGE_HEADER_INFO => self.image_header(v),
            t::CSA_SERIES_HEADER_INFO => self.series_header(v),
            // Shared with GE: the element means something else there.
            t::SCANNING_SEQUENCE_SIEMENS if siemens => {
                v.text_into(&mut self.scanning_sequence_siemens)
            }
            t::SCANNING_SEQUENCE_SIEMENS => return false,

            t::NUMBER_OF_IMAGES_IN_MOSAIC if siemens => self.images_in_mosaic = v.int(),
            t::DIFFUSION_B_VALUE_SIEMENS if siemens => {
                self.b0_philips = v.text_int() as f32;
                self.diffusion
                    .b_value(self.b0_philips, &mut self.d, &mut self.volumes);
            }
            t::SLICE_TIME_SIEMENS if siemens => {
                let slices = (len / 8) as usize;
                if len >= 8 && len.is_multiple_of(8) && slices <= MAX_EPI_3D {
                    self.d.csa.mosaic_slices = slices as i32;
                    for z in 0..slices {
                        self.d.csa.slice_timing[z] = v.f64_at(z as u64 * 8) as f32;
                    }
                    let (verbose, is_3d) = (self.prefs.verbose, self.d.is_3d_acq);
                    if slices == 1 {
                        self.notices
                            .add(&defects::DCM_21, "one slice time (0019,1029)");
                    }
                    self.d
                        .csa
                        .check_slice_times(slices, verbose, is_3d, &mut self.log);
                }
            }
            t::DIFFUSION_GRADIENT_DIRECTION_SIEMENS if siemens => {
                self.d.csa.dti_v[1..].copy_from_slice(&v.doubles::<3>());
            }
            t::IMA_REL_TABLE_POSITION | t::REL_TABLE_POSITION if siemens => {
                let position = &mut self.d.csa.table_pos;
                v.text_numbers(position);
                position[3] = -position[3];
                position[0] = 1.0;
            }
            t::FRAME_NUMBER_IN_SERIES if siemens => self.frame_number_in_series = v.text_int(),
            t::CSA_SERIES_HEADER_INFO_XA if siemens => self.series_header(v),
            t::TIME_AFTER_START if siemens => {
                if self.slice_times_read < MAX_EPI_3D {
                    let ms = f64::from(v.text_f32()) * 1000.0;
                    self.d.csa.slice_timing[self.slice_times_read] = ms as f32;
                    self.slice_times_read += 1;
                }
            }
            t::ICE_DIMS if siemens && self.d.echo_num <= 1 => self.ice_dims(&v.text()),
            t::ICE_DIMS_LONG if siemens && self.frames_ice_dims <= 0 => {
                // The 21st dimension: slices of a volume.
                let dims = v.text();
                let mut parts = dims
                    .as_bytes()
                    .split(|&b| b == b'_')
                    .filter(|p| !p.is_empty());
                if let Some(part) = parts.nth(20) {
                    self.frames_ice_dims = atoi(part);
                }
            }
            t::PHASE_ENCODING_DIRECTION_POSITIVE_SIEMENS if siemens => match v.text_int() {
                0 => self.d.phase_encoding_ge = code::GE_POLARITY_FLIPPED,
                1 => self.d.phase_encoding_ge = code::GE_POLARITY_UNFLIPPED,
                _ => {}
            },
            t::REAL_DWELL_TIME if siemens => self.d.dwell_time = v.text_int(),
            t::BANDWIDTH_PER_PIXEL_PHASE_ENCODE_21 if siemens => {
                self.d.bandwidth_per_pixel_phase_encode = v.f64()
            }
            t::COIL_ELEMENTS if siemens => v.text_into(&mut self.d.coil_elements),
            t::IMAGE_TYPE_TEXT if siemens => {
                v.text_into(&mut self.d.image_type_text);
                if self.d.image_type_text.len() > 1 {
                    self.d.image_type_text.replace(b'\\', b'_');
                }
            }
            t::DEEP_LEARNING_TEXT if siemens && len >= 2 => {
                v.large_text_into(&mut self.d.deep_learning_text)
            }
            t::ACQUISITION_MATRIX_TEXT | t::ACQUISITION_MATRIX_TEXT_21 if siemens => {
                self.interpolated |= v.text().contains("I")
            }
            t::IMAGE_ORIENTATION_TEXT if siemens => v.text_into(&mut self.d.image_orientation_text),
            t::COIL_SIEMENS if siemens => {
                v.text_into(&mut self.d.coil_name);
                self.coil_crc();
            }
            t::SEQUENCE_VARIANT_21 if siemens => v.text_into(&mut self.d.sequence_variant),
            _ => return false,
        }
        true
    }

    /// `p2s4`: twofold in the plane, fourfold between slices. The original refuses a factor with
    /// anything after it, so of `p2s4` it takes the second only (DCM-24).
    fn acceleration(&mut self, mode: &Text) {
        let mut in_plane = mode.clone();
        only_after_key(&mut in_plane, b'p');
        let (value, used) = strtof(in_plane.as_bytes());
        self.d.accel_factor_pe = if self.whole_factor(&in_plane, used) {
            value
        } else {
            0.0
        };
        let mut slices = mode.clone();
        only_after_key(&mut slices, b's');
        let (value, used) = strtol10(slices.as_bytes());
        self.multi_band_factor = if self.whole_factor(&slices, used) {
            value as i32
        } else {
            0
        };
    }

    /// Whether the number of `used` bytes is all there is of `factor`.
    fn whole_factor(&mut self, factor: &Text, used: usize) -> bool {
        let rest = &factor.as_bytes()[used..];
        if used > 0 && !rest.is_empty() && rest.iter().all(|&b| b == b' ') {
            self.notices
                .add(&defects::DCM_24, "an acceleration in and between slices");
            return self.fix();
        }
        rest.is_empty()
    }

    fn image_header(&mut self, v: &mut Value) {
        if !self.held(v) {
            return;
        }
        let (verbose, is_3d) = (self.prefs.verbose, self.d.is_3d_acq);
        self.d
            .csa
            .read(v.bytes(), verbose, is_3d, &mut self.log, &mut self.notices);
        self.d.has_phase |= self.d.csa.is_phase_map;
        if self.d.csa.coil_number > 0 && self.d.coil_name.is_empty() {
            self.d
                .coil_name
                .push(self.d.csa.coil_number.to_string().as_bytes());
            self.coil_crc();
        }
    }

    /// Whether the file holds the whole value.
    fn held(&self, v: &Value) -> bool {
        v.at + u64::from(v.len) <= v.window.len()
    }

    /// Where the series header lies. The original counts from the start of its piece of the file,
    /// so a header past the first 1,000,000 bytes is looked for at another place (DCM-08).
    fn series_header(&mut self, v: &mut Value) {
        if !self.held(v) {
            return;
        }
        let mut at = v.at;
        if self.segment.0 > 0 {
            self.notices.add(
                &defects::DCM_08,
                "the Siemens series header lies past the first 1,000,000 bytes",
            );
            if !self.fix() {
                at -= self.segment.0;
            }
        }
        self.d.csa.series_header_offset = at as i32;
        self.d.csa.series_header_length = v.len as i32;
    }

    /// (0021,1106): `X_4_1_1_...`: the coil of an uncombined image, then the echo.
    fn ice_dims(&mut self, dims: &Text) {
        let mut digits = dims.as_bytes().to_vec();
        only_digits(&mut digits);
        if digits.first().is_some_and(u8::is_ascii_digit) {
            let (coil, used) = strtol10(&digits);
            if used > 0 && coil as i32 > 0 {
                self.d.coil_name = Text::from_c((coil as i32).to_string().as_bytes());
                self.coil_crc();
            }
        }
        // The original reads on without a second item and crashes (DCM-17).
        match digits.iter().position(|&b| b == b' ') {
            Some(at) => {
                let (echo, used) = strtol10(&digits[at..]);
                if at > 0 || used > 0 {
                    self.d.echo_num = echo as i32;
                }
            }
            None => self
                .notices
                .add(&defects::DCM_17, "ICE dimensions of one item (0021,1106)"),
        }
    }
}
