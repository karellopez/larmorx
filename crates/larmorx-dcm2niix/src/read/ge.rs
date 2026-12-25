// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! GE's private elements (groups 0009, 0019, 0021, 0025, 0027 and 0043).

use larmorx_core::defects;

use super::public::rounded;
use super::value::Value;
use super::{Element, Reader};
use crate::code::{self, Manufacturer};
use crate::message::{G, text};
use crate::tags as t;
use crate::text::Text;

impl Reader<'_> {
    /// Whether the element is one of these.
    pub(super) fn ge(&mut self, e: &Element, v: &mut Value) -> bool {
        if e.tag == t::LOCATIONS_IN_ACQUISITION_GE {
            self.locations_ge = v.int(); // whatever the maker
            return true;
        }
        if self.maker() != Manufacturer::Ge {
            return false;
        }
        let len = e.len;
        match e.tag {
            t::INJECTED_VOLUME_GE => self.d.injected_volume = v.f32(),
            t::RECON_FILTER_SIZE_GE => self.d.recon_filter_size = v.f32(),
            t::RECTILINEAR_PHASE_ENCODE_REORDERING => {
                if len >= 2 {
                    match v.upper(0) {
                        b'L' => self.d.phase_encoding_ge = code::GE_POLARITY_FLIPPED,
                        b'R' => self.d.phase_encoding_ge = code::GE_POLARITY_UNFLIPPED,
                        _ => {}
                    }
                }
            }
            t::ACQUISITION_DURATION_GE => {
                // Microseconds, to seconds.
                self.d.acquisition_duration = f64::from(v.f32()) / 1_000_000.0;
            }
            t::SERIES_PLANE_GE => self.d.is_localizer |= v.int() == 256, // three planes
            t::NUMBER_OF_DIFFUSION_T2_GE => {
                self.d.number_of_diffusion_t2_ge = rounded(v.text_f32())
            }
            t::NUMBER_OF_DIFFUSION_DIRECTION_GE => {
                self.d.number_of_diffusion_direction_ge = rounded(v.text_f32())
            }
            t::VELOCITY_ENCODE_SCALE_GE => self.d.velocity_encode_scale_ge = v.text_f32(),
            t::RAW_DATA_RUN_NUMBER_GE => self.d.raw_data_run_number = v.int(),
            t::MAX_ECHO_NUM_GE => self.d.max_echo_num_ge = rounded(v.text_f32()),
            t::USER_DATA_11_GE => self.user_data_11 = rounded(v.text_f32()),
            t::USER_DATA_12_GE => self.user_data_12 = rounded(v.text_f32()),
            t::USER_DATA_15_GE => self.user_data_15 = v.text_f32(),
            t::DIFFUSION_DIRECTION_GE_X
            | t::DIFFUSION_DIRECTION_GE_Y
            | t::DIFFUSION_DIRECTION_GE_Z => {
                let axis = match e.tag {
                    t::DIFFUSION_DIRECTION_GE_X => 0,
                    t::DIFFUSION_DIRECTION_GE_Y => 1,
                    _ => 2,
                };
                self.diffusion
                    .component(axis, v.text_f32(), &mut self.d, &mut self.volumes);
            }
            t::PULSE_SEQUENCE_NAME_GE => {
                v.text_into(&mut self.d.pulse_sequence_name);
                let name = &self.d.pulse_sequence_name;
                let known = [
                    ("epi_pepolar", code::GE_EPI_PEPOLAR_FWD), // with (0019,10b3)
                    ("epi2", code::GE_EPI_EPI2),
                    ("epiRT", code::GE_EPI_EPIRT),
                    ("epi", code::GE_EPI_EPI),
                ];
                if let Some((_, version)) = known.iter().find(|(part, _)| name.contains(part)) {
                    self.d.epi_version_ge = *version;
                }
                self.ge_field_map |= name.contains("b0map");
            }
            t::INTERNAL_PULSE_SEQUENCE_NAME_GE => {
                let name = v.text();
                let kept = &mut self.d.phase_encoding_direction_displayed_uih;
                if !kept.is_empty() {
                    self.notices.add(
                        &defects::DCM_25,
                        "GE's internal sequence name told more than once",
                    );
                    if self.notices.fix() {
                        *kept = Text::new();
                    }
                }
                kept.push(name.as_bytes());
                if &name == "EPI" && self.d.epi_version_ge < code::GE_EPI_PEPOLAR_FWD {
                    self.d.internal_epi_version_ge = 1;
                    if self.d.epi_version_ge != code::GE_EPI_EPIRT {
                        self.d.epi_version_ge = code::GE_EPI_EPI; // multi-phase EPI
                    }
                }
                if &name == "EPI2" {
                    self.d.internal_epi_version_ge = 2;
                }
                self.ge_field_map |= &name == "B0map";
            }
            t::SCANNING_SEQUENCE_SIEMENS => self.series_diffusion_type_ge = v.int(),
            t::RTIA_TIMER => self.d.rtia_timer_ge = v.text_f32(),
            t::PROTOCOL_DATA_BLOCK_GE => {
                self.d.protocol_block_length_ge = v.int();
                self.d.protocol_block_start_ge = v.at as i32 + 4;
            }
            t::NUMBER_OF_EXCITATIONS => self.d.number_of_excitations = v.f32(),
            t::NUMBER_OF_ARMS => self.d.number_of_arms = v.f32(),
            t::NUMBER_OF_POINTS_PER_ARM => self.d.number_of_points_per_arm = v.f32(),
            t::SHIM_GRADIENT_X => self.d.shim_gradient_x = self.signed(v),
            t::SHIM_GRADIENT_Y => self.d.shim_gradient_y = self.signed(v),
            t::SHIM_GRADIENT_Z => self.d.shim_gradient_z = self.signed(v),
            t::VAS_COLLAPSE_FLAG_GE => self.diffusion_type_ge = self.signed(v),
            t::PRESCAN_REUSE_STRING => v.text_into(&mut self.d.prescan_reuse_string),
            t::USER_DEFINE_DATA_GE => {
                if len >= 128 {
                    self.raw_header(len, v);
                }
            }
            t::EFFECTIVE_ECHO_SPACING_GE => self.d.effective_echo_spacing_ge = v.int(),
            t::IMAGE_TYPE_GE => match v.int() {
                0 => self.d.has_magnitude = true,
                1 => self.d.has_phase = true,
                2 => self.d.has_real = true,
                3 => self.d.has_imaginary = true,
                _ => {}
            },
            t::DIFFUSION_B_VALUE_GE => {
                // 1,000,000,750 is 750: GE marks some b-values.
                let b = (v.text_int() % 1_000_000_000) as f32;
                self.diffusion.b_value(b, &mut self.d, &mut self.volumes);
                self.d.csa.dti_v[0] = b;
                self.d.csa.num_dti = 1;
                self.d.is_diffusion = true;
            }
            t::EPI_RT_GROUP_DELAY_GE => {
                self.d.group_delay = (f64::from(v.f32()) * 1000.0) as f32; // s to ms
                self.d.epi_version_ge = code::GE_EPI_EPIRT;
            }
            t::ASSET_R_FACTORS_GE => {
                let mut factors = [0.0, 0.0, f32::NAN];
                v.text_numbers(&mut factors);
                if factors[2].is_nan() {
                    self.notices
                        .add(&defects::DCM_73, "one acceleration factor only");
                }
                if factors[1] > 0.0 {
                    self.d.accel_factor_pe = 1.0 / factors[1];
                }
                if factors[2] > 0.0 {
                    self.d.accel_factor_oop = 1.0 / factors[2];
                }
            }
            t::ASL_CONTRAST_TECHNIQUE_GE => {
                let technique = v.text();
                if technique.contains("PSEUDOCONTINUOUS") {
                    self.d.asl_flags |= code::ASL_GE_PSEUDOCONTINUOUS;
                } else if technique.contains("CONTINUOUS") {
                    self.d.asl_flags |= code::ASL_GE_CONTINUOUS;
                }
            }
            t::ASL_LABELING_TECHNIQUE_GE => {
                let technique = v.text();
                if technique.contains("3D continuous") {
                    self.d.asl_flags |= code::ASL_GE_3DCASL;
                }
                if technique.contains("3D pulsed continuous") {
                    self.d.asl_flags |= code::ASL_GE_3DPCASL;
                }
            }
            t::DURATION_LABEL_PULSE_GE => self.d.duration_label_pulse_ge = v.text_int(),
            t::TABLE_DELTA_GE => {
                self.table_delta = v.text_f32();
                // The original goes on into the next element's case, with one number where it
                // expects three: a table position from memory never set (DCM-11), here 0.
                self.table_delta_alone = true;
                if self.notices.reproduce() {
                    self.table_position(v);
                }
            }
            t::MR_TABLE_POSITION_INFORMATION => {
                self.table_delta_alone = false;
                self.table_position(v);
            }
            t::MULTI_BAND_GE => {
                let factor = v.text_int();
                if factor > 1 {
                    self.d.csa.multi_band_factor = factor;
                }
            }
            t::COMPRESSED_SENSING_PARAMETERS => {
                let factor = if len >= 2 { v.text_f32() } else { 0.0 };
                if factor > 1.0 {
                    self.d.compressed_sensing_factor = factor;
                }
            }
            t::DEEP_LEARNING_PARAMETERS => {
                if len >= 2 {
                    self.d.is_deep_learning = true;
                    v.large_text_into(&mut self.d.deep_learning_text);
                }
            }
            _ => return false,
        }
        true
    }

    /// The third of five numbers, less the table's shift.
    fn table_position(&mut self, v: &mut Value) {
        let mut numbers = [0f32; 6];
        numbers[3] = f32::NAN;
        v.text_numbers(&mut numbers);
        if numbers[3].is_nan() {
            // Fewer than three: the original takes the third from memory it never set, too.
            numbers[3] = 0.0;
            if !self.table_delta_alone {
                self.notices.add(
                    &defects::DCM_11,
                    "a GE table position of fewer than three numbers",
                );
            }
        }
        self.d.csa.table_pos[3] = numbers[3] - self.table_delta;
        self.d.csa.table_pos[0] = 1.0;
    }

    /// A signed whole number of two bytes. Of a big-endian file the original takes the low byte
    /// only (DCM-02).
    fn signed(&mut self, v: &mut Value) -> i32 {
        let value = i32::from(v.short());
        if v.little || (0..256).contains(&value) {
            return value;
        }
        self.notices.add(
            &defects::DCM_02,
            "a signed number of two bytes in a big-endian file",
        );
        if self.fix() { value } else { value & 0xff }
    }

    /// (0043,102a): GE's own header, for the phase-encoding polarity of an EPI.
    fn raw_header(&mut self, len: u32, v: &mut Value) {
        let verbose = self.prefs.verbose > 1;
        if verbose {
            self.log.out(text![
                " UserDefineDataGE file offset/length ",
                v.at,
                " ",
                len,
                "\n"
            ]);
        }
        if len < 916 {
            self.log
                .out(text![" GE header too small to be valid  (A)\n"]);
            return;
        }
        if v.at - self.segment.0 + u64::from(len) > self.segment.1 {
            self.log.out(text![" GE header overflows buffer\n"]);
            return;
        }
        let short = |v: &mut Value, at: u64| {
            let b = v.peek(at, 2);
            i32::from(u16::from_le_bytes([b[0], b[1]]))
        };
        let at = short(v, 24) as u64;
        if verbose {
            self.log.out(text![" header offset: ", at, "\n"]);
        }
        if u64::from(len) < at + 916 {
            self.log
                .out(text![" GE header too small to be valid  (B)\n"]);
            return;
        }
        let b = v.peek(at, 4);
        let version = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if verbose {
            self.log
                .out(text![" version ", G(f64::from(version)), "\n"]);
        }
        if version < 5.0 || version > 40.0 {
            return;
        }
        let (start, order_at) = if f64::from(version) >= 25.002 {
            (at + 0x4c, 0x394 - 0x8c)
        } else {
            (at, 0x394)
        };
        if short(v, start + 0x3a) & 0x800 == 0 {
            if verbose {
                self.log
                    .out(text![self.name, ": Warning: Data is not EPI\n"]);
            }
            return;
        }
        let polarity = short(v, start + 0x30) & 4;
        let order = short(v, start + order_at);
        if verbose {
            self.log.out(text![
                " GE phasePolarity/sliceOrder flags ",
                polarity,
                " ",
                order,
                "\n"
            ]);
        }
        // (0018,9034) has precedence.
        if self.d.phase_encoding_ge == code::GE_POLARITY_UNKNOWN {
            let flipped = (polarity == code::GE_POLARITY_FLIPPED)
                != (order == code::GE_SLICE_ORDER_BOTTOM_UP);
            self.d.phase_encoding_ge = if flipped {
                code::GE_POLARITY_FLIPPED
            } else {
                code::GE_POLARITY_UNFLIPPED
            };
        }
    }
}
