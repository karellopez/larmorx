// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The elements of the DICOM standard.

use larmorx_core::defects;

use super::value::{Value, atof};
use super::{Element, Reader};
use crate::code::{self, Compression, Manufacturer, Modality};
use crate::crc::crc32;
use crate::csa::whole;
use crate::header::{MAX_DEID_CODES, MAX_DIMENSIONS, MAX_EPI_3D};
use crate::message::{Gs, text};
use crate::tags as t;
use crate::text::Text;

/// Whether an empty element changes what is read: the original takes these values from the bytes at
/// their place whatever the length, so from the element that follows, and an empty slope for 0.
pub(super) fn empty_matters(tag: u32, v: &mut Value) -> bool {
    match tag {
        t::PATIENT_SEX => matches!(v.upper(0), b'M' | b'F' | b'O'),
        t::IN_PLANE_PHASE_ENCODING_DIRECTION => matches!(v.upper(0), b'R' | b'C'),
        t::VARIABLE_FLIP_ANGLE_FLAG => v.upper(0) == b'Y',
        t::SLOPE
        | t::DIM_1
        | t::DIM_2
        | t::SAMPLES_PER_PIXEL
        | t::PLANAR_RGB
        | t::BITS_ALLOCATED
        | t::BITS_STORED
        | t::HIGH_BIT
        | t::IS_SIGNED
        | t::PIXEL_PADDING_VALUE
        | t::PET_IMAGE_INDEX
        | t::LOCATIONS_IN_ACQUISITION
        | t::LOCATIONS_IN_ACQUISITION_GE
        | t::REFERENCED_SEGMENT_NUMBER
        | t::MR_ACQUISITION_PHASE_ENCODING_STEPS_IN_PLANE
        | t::MR_ACQUISITION_PHASE_ENCODING_STEPS_OUT_OF_PLANE
        | t::MR_ACQUISITION_FREQUENCY_ENCODING_STEPS
        | t::GRADIENT_ECHO_TRAIN_LENGTH
        | t::IN_STACK_POSITION_NUMBER
        | t::TEMPORAL_POSITION_INDEX
        | t::DIMENSION_INDEX_POINTER
        | t::ASL_PULSE_TRAIN_DURATION
        | t::DIFFUSION_DIRECTIONALITY
        | t::SLICE_ORIENT
        | t::Z_THICK
        | t::XY_SPACING => true,
        _ => false,
    }
}

impl Reader<'_> {
    /// Whether the element is one of these.
    pub(super) fn public(&mut self, e: &mut Element, v: &mut Value) -> bool {
        let maker = self.maker();
        let len = e.len;
        match e.tag {
            t::MEDIA_STORAGE_SOP_CLASS_UID => self.sop_class(&v.text()),
            t::MEDIA_STORAGE_SOP_INSTANCE_UID => {
                v.text_into(&mut self.d.instance_uid);
                self.d.instance_uid_crc = crc32(self.d.instance_uid.as_bytes());
            }
            t::TRANSFER_SYNTAX => self.transfer_syntax(v),
            t::IMPLEMENTATION_VERSION_NAME => {
                let name = v.text();
                self.matlab |= name.len() > 5 && name.contains("MATLAB");
                self.d.is_xa10a |= name.len() >= 5 && name.contains("XA10A");
            }
            t::SOURCE_APPLICATION_ENTITY_TITLE => {
                let title = v.text();
                self.d.is_segami_oasis |= title.len() >= 5 && title.contains("oasis");
            }
            t::DIRECTORY_RECORD_SEQUENCE => self.d.is_raw_data_storage = true,
            t::IMAGE_TYPE => self.image_type(v),
            t::ACQUISITION_DATE => self.d.acquisition_date = atof(v.text().as_bytes()),
            t::ACQUISITION_DATE_TIME => v.text_into(&mut self.acquisition_date_time),
            t::STUDY_DATE => {
                v.text_into(&mut self.d.study_date);
                self.neologica |=
                    self.d.study_date.len() > 7 && self.d.study_date.contains("19000101");
            }
            t::MODALITY => {
                if len >= 2 {
                    let known = [
                        (b"CR", Modality::Cr),
                        (b"CT", Modality::Ct),
                        (b"MR", Modality::Mr),
                        (b"PT", Modality::Pt),
                        (b"US", Modality::Us),
                    ];
                    let two = [v.byte(0), v.upper(1)];
                    if let Some((_, m)) = known.iter().find(|(name, _)| **name == two) {
                        self.d.modality = *m;
                    }
                }
            }
            t::MANUFACTURER => {
                if maker == Manufacturer::Unknown {
                    self.d.manufacturer = Manufacturer::from_name(v.bytes());
                }
            }
            t::INSTITUTION_NAME => v.text_into(&mut self.d.institution_name),
            t::INSTITUTION_ADDRESS => v.large_text_into(&mut self.d.institution_address),
            t::REFERRING_PHYSICIAN_NAME => v.text_into(&mut self.d.referring_physician_name),
            t::REFERENCED_IMAGE_EVIDENCE_SQ => self.referenced_evidence |= len <= 8,
            t::COMPLEX_IMAGE_COMPONENT => self.complex_component(v),
            t::ACQUISITION_CONTRAST => {
                let contrast = v.text();
                self.d.is_diffusion |= contrast.len() > 8 && contrast.contains("DIFFUSION");
            }
            t::ACQUISITION_TIME => {
                self.d.acquisition_time = atof(v.text().as_bytes());
                if maker == Manufacturer::Uih {
                    self.slice_time(self.d.acquisition_time as f32);
                    self.d.csa.times_of_day.push(self.d.acquisition_time);
                }
            }
            t::SERIES_TIME => v.text_into(&mut self.series_time),
            t::STUDY_TIME => {
                if self.d.study_time.len() < 2 {
                    v.text_into(&mut self.d.study_time);
                }
            }
            t::PATIENT_NAME => v.text_into(&mut self.d.patient_name),
            t::ANATOMICAL_ORIENTATION_TYPE => {
                let kind = v.text();
                self.d.is_quadruped |= kind.len() >= 9 && kind.contains("QUADRUPED");
            }
            t::DEIDENTIFICATION_METHOD => {
                v.text_into(&mut self.d.deidentification_method);
                let method = &self.d.deidentification_method;
                if method.len() >= 10 && method.contains("DICOMANON") {
                    self.dicomanon = true;
                    self.log.warning(text![
                        "Matlab DICOMANON can scramble SeriesInstanceUID (0020,000e) and remove crucial data (see issue 383). \n"
                    ]);
                }
            }
            t::DEIDENTIFICATION_METHOD_CODE_SEQUENCE => self.deid_sequence = true,
            t::CODE_VALUE
            | t::CODING_SCHEME_DESIGNATOR
            | t::CODING_SCHEME_VERSION
            | t::CODE_MEANING => {
                let i = self.d.deid_code_count as usize;
                if self.deid_sequence && i < MAX_DEID_CODES {
                    let code = self.volumes.deid_code(i);
                    match e.tag {
                        t::CODE_VALUE => v.text_into(&mut code.code_value),
                        t::CODING_SCHEME_DESIGNATOR => {
                            v.text_into(&mut code.coding_scheme_designator)
                        }
                        t::CODING_SCHEME_VERSION => v.text_into(&mut code.coding_scheme_version),
                        _ => {
                            v.text_into(&mut code.code_meaning);
                            self.d.deid_code_count += 1;
                        }
                    }
                }
            }
            t::PATIENT_ID => {
                if self.d.patient_id.len() <= 1 {
                    v.text_into(&mut self.d.patient_id);
                }
            }
            t::ACCESSION_NUMBER => v.text_into(&mut self.d.accession_number),
            t::PATIENT_BIRTH_DATE => v.text_into(&mut self.d.patient_birth_date),
            t::PATIENT_SEX => {
                let sex = v.upper(0);
                if matches!(sex, b'M' | b'F' | b'O') {
                    self.d.patient_sex = sex;
                }
            }
            t::PATIENT_AGE => v.text_into(&mut self.d.patient_age),
            t::PATIENT_SIZE => self.d.patient_size = v.text_f32(),
            t::PATIENT_WEIGHT => self.d.patient_weight = v.text_f32(),
            t::STATION_NAME => v.text_into(&mut self.d.station_name),
            t::STUDY_DESCRIPTION => v.text_into(&mut self.d.study_description),
            t::SERIES_DESCRIPTION => {
                v.text_into(&mut self.d.series_description);
                if self.prefs.freesurfer && self.d.series_description.contains(" ") {
                    let kept = |c| !matches!(c, b' ' | b'[' | b']');
                    self.d.series_description.retain(kept);
                }
            }
            t::INSTITUTIONAL_DEPARTMENT_NAME => {
                v.text_into(&mut self.d.institutional_department_name)
            }
            t::FRAME_NUM => self.d.frame_num = v.text_int(),
            t::MANUFACTURERS_MODEL_NAME => v.text_into(&mut self.d.manufacturers_model_name),
            t::DERIVATION_DESCRIPTION => {
                let description = v.text();
                self.d.is_resampled |= description
                    .as_bytes()
                    .eq_ignore_ascii_case(b"MEDCOM_RESAMPLED");
            }
            t::DEVICE_SERIAL_NUMBER => v.text_into(&mut self.d.device_serial_number),
            t::SOFTWARE_VERSIONS => {
                v.text_into(&mut self.d.software_versions);
                let versions = &self.d.software_versions;
                let has = |names: &[&str]| {
                    versions.len() > 4 && names.iter().any(|name| versions.contains(name))
                };
                // The early systems need more care than the later ones.
                self.d.is_xa10a |= has(&["XA10", "XA11", "XA20", "XA30", "XA31"]);
                self.siemens_xa |= self.d.is_xa10a || has(&["XA5", "XA6", "XA7"]);
            }
            t::PROTOCOL_NAME => v.text_into(&mut self.d.protocol_name),
            t::PATIENT_ORIENT => v.text_into(&mut self.d.patient_orient),
            t::PULSE_SEQUENCE_NAME => v.text_into(&mut self.d.pulse_sequence_name),
            t::INVERSION_RECOVERY => self.d.is_ir |= len >= 2 && v.upper(0) == b'Y',
            t::SPOILING => {
                if len >= 2 {
                    self.spoiling(&v.text());
                }
            }
            t::ECHO_PLANAR_PULSE_SEQUENCE => self.d.is_epi |= len >= 2 && v.upper(0) == b'Y',
            t::MAGNETIZATION_TRANSFER_ATTRIBUTE => {
                if len >= 2 {
                    match [v.upper(0), v.upper(1)] {
                        [b'O', b'F'] => self.d.mt_state = 1,
                        [b'O', b'N'] | [b'N', b'O'] => self.d.mt_state = 0, // ON_RESONANCE, NONE
                        _ => {}
                    }
                }
            }
            t::PARTIAL_FOURIER_DIRECTION => {
                if len >= 2 {
                    self.d.partial_fourier_direction = match v.upper(0) {
                        b'P' => code::PARTIAL_FOURIER_PHASE,
                        b'F' => code::PARTIAL_FOURIER_FREQUENCY,
                        b'S' => code::PARTIAL_FOURIER_SLICE_SELECT,
                        b'C' => code::PARTIAL_FOURIER_COMBINATION,
                        _ => self.d.partial_fourier_direction,
                    };
                }
            }
            t::PARALLEL_REDUCTION_FACTOR_IN_PLANE => {
                self.accel_in_plane = v.f64() as f32;
                if maker != Manufacturer::Siemens {
                    self.d.accel_factor_pe = self.accel_in_plane;
                }
            }
            t::ACQUISITION_DURATION => {
                // A more precise measure read before has precedence.
                if crate::matrix::nearly(self.d.acquisition_duration as f32, 0.0) {
                    self.d.acquisition_duration = v.f64();
                }
            }
            t::DIFFUSION_DIRECTIONALITY => {
                let first = v.peek(0, 12).to_vec();
                self.diffusion
                    .directionality(&first, &mut self.d, &mut self.volumes);
                if maker == Manufacturer::Philips && len >= 10 {
                    self.philips_derived |= &v.text() == "ISOTROPIC";
                }
            }
            t::PARALLEL_ACQUISITION_TECHNIQUE => {
                v.text_into(&mut self.d.parallel_acquisition_technique)
            }
            t::INVERSION_TIMES => {
                if len >= 8 && len.is_multiple_of(8) {
                    self.d.ti = v.f64() as f32;
                }
            }
            t::PARTIAL_FOURIER => self.d.is_partial_fourier |= len >= 2 && v.upper(0) == b'Y',
            t::MR_ECHO_SEQUENCE => {
                if maker == Manufacturer::Bruker {
                    self.frame_sequence();
                }
            }
            t::FRAME_CONTENT_SEQUENCE => self.frame_sequence(),
            t::MR_ACQUISITION_PHASE_ENCODING_STEPS_IN_PLANE => {
                self.d.phase_encoding_steps = v.int()
            }
            t::MR_ACQUISITION_FREQUENCY_ENCODING_STEPS => self.d.frequency_encoding_steps = v.int(),
            t::MR_ACQUISITION_PHASE_ENCODING_STEPS_OUT_OF_PLANE => {
                self.d.phase_encoding_steps_out_of_plane = v.int()
            }
            t::GRADIENT_ECHO_TRAIN_LENGTH => {
                let length = v.int();
                if length >= 2 {
                    self.d.echo_train_length = length;
                }
            }
            t::STUDY_INSTANCE_UID => v.text_into(&mut self.d.study_instance_uid),
            t::SERIES_INSTANCE_UID => {
                if self.depth <= self.series_uid_depth {
                    self.series_uid_depth = self.depth;
                    v.text_into(&mut self.d.series_instance_uid);
                    self.d.series_uid_crc = crc32(self.d.series_instance_uid.as_bytes());
                }
            }
            t::IMAGE_POSITION_PATIENT => self.image_position(v),
            t::IN_PLANE_PHASE_ENCODING_DIRECTION => self.d.phase_encoding_rc = v.upper(0),
            t::SAR => {
                self.d.sar = v.text_f32();
                self.max_sar = self.max_sar.max(f64::from(self.d.sar));
            }
            t::STUDY_ID => v.text_into(&mut self.d.study_id),
            t::SERIES_NUM => self.d.series_num = i64::from(v.text_int()),
            t::ACQU_NUM => self.d.acquisition_num = v.text_int(),
            t::IMAGE_NUM => {
                // Philips gives each image other numbers further on, which can repeat.
                self.has_instance_number = true;
                if self.d.image_num < 1 {
                    self.d.image_num = v.text_int();
                }
            }
            t::IN_STACK_POSITION_NUMBER => {
                if matches!(
                    maker,
                    Manufacturer::Canon
                        | Manufacturer::Hitachi
                        | Manufacturer::Unknown
                        | Manufacturer::Philips
                        | Manufacturer::Bruker
                ) {
                    self.frames.in_stack = v.int_of(4);
                    self.frames.max_in_stack = self.frames.max_in_stack.max(self.frames.in_stack);
                }
            }
            t::TEMPORAL_POSITION_INDEX => {
                let index = v.int_of(4);
                self.max_temporal_index = self.max_temporal_index.max(index);
                self.min_temporal_index = self.min_temporal_index.min(index);
            }
            t::DIMENSION_INDEX_POINTER => {
                if self.frames.pointers.len() < MAX_DIMENSIONS {
                    // An element's number: two halves, each in the file's byte order.
                    let low = v.int_of(2) as u32;
                    v.at += 2;
                    let high = v.int_of(2) as u32;
                    v.at -= 2;
                    self.frames.pointers.push(t::tag(low, high));
                }
            }
            t::TRIGGER_DELAY_TIME => {
                if !self.prefs.ignore_trigger_times && maker == Manufacturer::Philips {
                    let delay = v.f64();
                    let none = crate::matrix::nearly(delay as f32, 0.0);
                    self.d.trigger_delay_time = if none { 0.0 } else { delay };
                }
            }
            t::DIMENSION_INDEX_VALUES => {
                if len >= 4 {
                    let mut n = (len / 4) as usize;
                    if n > MAX_DIMENSIONS {
                        self.log.error(text![
                            n,
                            " is too many dimensions.  Only up to ",
                            MAX_DIMENSIONS,
                            " are supported\n"
                        ]);
                        n = MAX_DIMENSIONS;
                    }
                    for i in 0..n {
                        self.d.dimension_index_values[i] = v.int_of(4) as u32;
                        v.at += 4;
                    }
                    v.at -= 4 * n as u64;
                    self.frames.indices = Some(n);
                }
            }
            t::PHOTOMETRIC_INTERPRETATION => {
                self.d.photometric_interpretation = v.text();
                self.palette |= &self.d.photometric_interpretation == "PALETTE_COLOR";
            }
            t::PLANAR_RGB => self.d.is_planar_rgb = v.int() != 0,
            t::DIM_3 => {
                if len >= 1 {
                    self.d.xyz_dim[3] = v.text_int();
                    self.number_of_frames = self.d.xyz_dim[3];
                }
            }
            t::SAMPLES_PER_PIXEL => self.d.samples_per_pixel = v.int(),
            t::DIM_2 => self.d.xyz_dim[2] = v.int(),
            t::DIM_1 => self.d.xyz_dim[1] = v.int(),
            t::XY_SPACING => {
                // Rows, then columns. A missing number is never set by the original (DCM-41).
                let mut yx = [f32::NAN; 3];
                v.text_numbers(&mut yx);
                if yx[1..].iter().any(|n| n.is_nan()) {
                    self.notices.add(
                        &defects::DCM_41,
                        "a pixel spacing of fewer than two numbers",
                    );
                    yx = yx.map(|n| if n.is_nan() { 0.0 } else { n });
                }
                self.d.xyz_mm[1] = yx[2];
                self.d.xyz_mm[2] = yx[1];
            }
            t::IMAGE_COMMENTS => v.large_text_into(&mut self.d.image_comments),
            t::BITS_ALLOCATED => self.d.bits_allocated = v.int(),
            t::BITS_STORED => self.d.bits_stored = v.int(),
            t::HIGH_BIT => self.high_bit = v.int(),
            t::IS_SIGNED => self.d.is_signed = v.int() != 0,
            t::PIXEL_PADDING_VALUE => self.d.pixel_padding_value = f32::from(v.int() as i16),
            t::FLOAT_PIXEL_PADDING_VALUE => self.d.pixel_padding_value = v.f32(),
            t::TR => self.d.tr = v.text_f32(),
            t::TE => self.d.te = v.text_f32(),
            t::NUMBER_OF_AVERAGES => self.d.number_of_averages = v.text_f32(),
            t::IMAGING_FREQUENCY => self.d.imaging_frequency = v.text_f64(),
            t::TRIGGER_TIME => {
                if !self.prefs.ignore_trigger_times
                    && matches!(maker, Manufacturer::Ge | Manufacturer::Philips)
                {
                    self.d.trigger_delay_time = f64::from(v.text_f32());
                    if maker == Manufacturer::Ge {
                        self.slice_time(self.d.trigger_delay_time as f32);
                    }
                }
            }
            t::RADIONUCLIDE_TOTAL_DOSE => self.d.radionuclide_total_dose = v.text_f32(),
            t::EFFECTIVE_TE => {
                let te = v.f64();
                if self.d.te <= 0.0 {
                    self.d.te = te as f32;
                }
            }
            t::TI => self.d.ti = v.text_f32(),
            t::ECHO_NUM => self.d.echo_num = v.text_int(),
            t::MAGNETIC_FIELD_STRENGTH => self.d.field_strength = v.text_f32(),
            t::Z_SPACING => self.d.z_spacing = v.text_f32(),
            t::PHASE_ENCODING_STEPS => self.d.phase_encoding_steps = v.text_int(),
            t::ECHO_TRAIN_LENGTH => self.d.echo_train_length = v.text_int(),
            t::PERCENT_SAMPLING => {
                self.d.percent_sampling = v.text_f32();
                // The original goes on into the next element's case (DCM-04).
                self.sampling_alone = true;
                if self.notices.reproduce() {
                    self.d.phase_field_of_view = self.d.percent_sampling;
                }
            }
            t::PHASE_FIELD_OF_VIEW => {
                self.d.phase_field_of_view = v.text_f32();
                self.sampling_alone = false;
            }
            t::PIXEL_BANDWIDTH => self.d.pixel_bandwidth = v.text_f32(),
            t::ACQUISITION_MATRIX => {
                if len == 8 {
                    // Frequency rows and columns, phase rows and columns: one of each is 0.
                    let mut matrix = [0; 4];
                    for m in &mut matrix {
                        *m = v.int_of(2);
                        v.at += 2;
                    }
                    v.at -= 8;
                    for lines in [matrix[3], matrix[2]] {
                        if lines > 0 {
                            self.d.phase_encoding_lines = lines;
                        }
                    }
                    for rows in [matrix[1], matrix[0]] {
                        if rows > 0 {
                            self.frequency_rows = rows;
                        }
                    }
                }
            }
            t::FLIP_ANGLE => self.d.flip_angle = v.text_f32(),
            t::VARIABLE_FLIP_ANGLE_FLAG => self.d.is_variable_flip_angle = v.upper(0) == b'Y',
            t::RADIONUCLIDE_HALF_LIFE => self.d.radionuclide_half_life = v.text_f32(),
            t::RADIONUCLIDE_POSITRON_FRACTION => {
                self.d.radionuclide_positron_fraction = v.text_f32()
            }
            t::GANTRY_TILT => self.d.gantry_tilt = v.text_f32(),
            t::X_RAY_TIME_MS => self.d.exposure_time_ms = v.text_int() as f32,
            t::X_RAY_TUBE_CURRENT => self.d.x_ray_tube_current = v.text_int() as f32,
            t::X_RAY_EXPOSURE => {
                // CT images have no echo time: the exposure tells them apart.
                if self.d.te == 0.0 {
                    self.d.is_x_ray = true;
                    self.d.te = v.text_f32();
                }
            }
            t::CONVOLUTION_KERNEL => v.text_into(&mut self.d.convolution_kernel),
            t::FRAME_DURATION => self.d.frame_duration = v.text_int() as f32,
            t::RECEIVE_COIL_NAME => {
                v.text_into(&mut self.d.coil_name);
                self.coil_crc();
            }
            t::SLOPE => self.d.inten_scale = v.text_f32(),
            t::INTERCEPT => self.d.inten_intercept = v.text_f32(),
            t::RADIOPHARMACEUTICAL => v.text_into(&mut self.d.radiopharmaceutical),
            t::Z_THICK => {
                self.d.xyz_mm[3] = v.text_f32();
                self.d.z_thick = self.d.xyz_mm[3];
            }
            t::LOCATIONS_IN_ACQUISITION => self.d.locations_in_acquisition = v.int(),
            t::UNITS_PT => v.text_into(&mut self.d.units_pt),
            t::ATTENUATION_CORRECTION_METHOD => {
                v.text_into(&mut self.d.attenuation_correction_method)
            }
            t::DECAY_CORRECTION => v.text_into(&mut self.d.decay_correction),
            t::RECONSTRUCTION_METHOD => v.text_into(&mut self.d.reconstruction_method),
            t::FRAME_REFERENCE_TIME => self.d.frame_reference_time = v.text_f32(),
            t::DECAY_FACTOR => self.d.decay_factor = v.text_f32(),
            t::SCATTER_FRACTION => self.d.scatter_fraction = v.text_f32(),
            t::DOSE_CALIBRATION_FACTOR => self.d.dose_calibration_factor = v.text_f32(),
            t::PET_IMAGE_INDEX => self.pet_image_index = v.int(),
            t::REFERENCED_SEGMENT_NUMBER => {
                let segment = v.int();
                self.min_segment = self.min_segment.min(segment);
                self.max_segment = self.max_segment.max(segment);
            }
            t::ICON_IMAGE_SEQUENCE => {
                // An icon whose length is told is skipped whole.
                if len <= 8 {
                    self.open_icon();
                }
            }
            t::MR_ACQUISITION_TYPE => {
                if len > 1 {
                    let d = v.upper(1) == b'D';
                    self.d.is_2d_acq = v.byte(0) == b'2' && d;
                    self.d.is_3d_acq = v.byte(0) == b'3' && d;
                }
            }
            t::BODY_PART_EXAMINED => v.text_into(&mut self.d.body_part_examined),
            t::SCANNING_SEQUENCE => {
                v.text_into(&mut self.d.scanning_sequence);
                // Siemens before XA, Canon and GE tell EPI here, not in (0018,9018).
                self.d.is_ir |= len > 1 && self.d.scanning_sequence.contains("IR");
                self.d.is_epi |= len > 1 && self.d.scanning_sequence.contains("EP");
            }
            t::SEQUENCE_VARIANT => v.text_into(&mut self.d.sequence_variant),
            t::SCAN_OPTIONS => {
                v.large_text_into(&mut self.d.scan_options);
                self.d.is_partial_fourier |= len > 1 && self.d.scan_options.contains("PFF"); // GE
            }
            t::SEQUENCE_NAME => v.text_into(&mut self.d.sequence_name),
            t::DIFFUSION_B_VALUE => {
                if maker == Manufacturer::Unknown {
                    self.d.manufacturer = Manufacturer::Philips;
                    self.log.warning(text![
                        "Found 0018,9087 but manufacturer (0008,0070) unknown: assuming Philips.\n"
                    ]);
                }
                self.b0_philips = v.f64() as f32;
                self.diffusion
                    .b_value(self.b0_philips, &mut self.d, &mut self.volumes);
            }
            t::DIFFUSION_ORIENTATION => {
                if !self.uih_dwi {
                    let direction = v.doubles::<3>();
                    self.gradient_philips = direction;
                    self.has_directionality = true;
                    self.d.is_bvec_world_coordinates = true;
                    self.diffusion
                        .orientation(direction, &mut self.d, &mut self.volumes);
                    self.has_bvec = true;
                }
            }
            t::IMAGING_FREQUENCY_FD => self.d.imaging_frequency = v.f64(),
            t::PARALLEL_REDUCTION_FACTOR_OUT_OF_PLANE => {
                if maker != Manufacturer::Siemens {
                    self.d.accel_factor_oop = v.f64() as f32;
                }
            }
            t::ARTERIAL_SPIN_LABELING_CONTRAST => {
                let contrast = v.text();
                self.d.asl_flags |= if contrast.contains("PSEUDOCONTINUOUS") {
                    code::ASL_GE_PSEUDOCONTINUOUS
                } else if contrast.contains("CONTINUOUS") {
                    code::ASL_GE_CONTINUOUS
                } else if contrast.contains("PULSED") {
                    code::ASL_GE_PULSED
                } else {
                    0
                };
            }
            t::ASL_PULSE_TRAIN_DURATION => self.d.post_label_delay = v.int_of(4),
            t::DIFFUSION_B_VALUE_XX => {
                // The other makers give the direction itself.
                if maker == Manufacturer::Bruker {
                    let b = v.f64();
                    self.diffusion
                        .b_matrix_xx(b, &mut self.d, &mut self.volumes);
                    self.has_bmatrix = true;
                }
            }
            t::ORIGINAL_ATTRIBUTES_SQ => {
                if len <= 8 {
                    self.original_attributes_depth = self.depth;
                }
            }
            t::WAVEFORM_SQ => {
                self.d.image_start = 1; // ends the reading
                self.log.out(text![
                    "Skipping DICOM (audio not image) '",
                    self.name,
                    "'\n"
                ]);
            }
            t::SPECTROSCOPY_DATA => {
                self.log
                    .out(text!["Skipping Spectroscopy DICOM '", self.name, "'\n"]);
                self.d.xyz_dim[1] = 0;
                self.d.image_start = v.at as i32;
            }
            t::REAL_WORLD_INTERCEPT => {
                if maker == Manufacturer::Philips {
                    self.d.rwv_intercept = v.f64();
                    if self.d.inten_intercept.abs() <= f32::EPSILON {
                        self.d.inten_intercept = self.d.rwv_intercept as f32;
                    }
                }
            }
            t::REAL_WORLD_SLOPE => {
                if maker == Manufacturer::Philips {
                    self.d.rwv_scale = v.f64();
                    if self.d.rwv_scale > 1.0e38 {
                        self.d.rwv_scale = 0.0;
                    } else if (1.0 - self.d.inten_scale).abs() <= f32::EPSILON {
                        self.d.inten_scale = self.d.rwv_scale as f32;
                    }
                }
            }
            t::PROCEDURE_STEP_DESCRIPTION => v.text_into(&mut self.d.procedure_step_description),
            t::ORIENTATION_ACR => {
                if !self.is_orient {
                    v.text_numbers(&mut self.d.orient);
                }
            }
            t::ORIENTATION => self.orientation(v),
            t::TEMPORAL_POSITION => self.volume_number = v.text_int(),
            t::TEMPORAL_RESOLUTION => self.temporal_resolution = v.text_f32(),
            t::IMAGES_IN_ACQUISITION => self.images_in_acquisition = v.text_int(),
            t::IMAGE_START => {
                if self.icon {
                    if self.depth < 1 {
                        self.log.warning(text![
                            "Assuming 7FE0,0010 refers to an icon not the main image\n"
                        ]);
                    }
                } else if self.compressed() {
                    self.encapsulated = true;
                    self.encapsulated_at = v.at as i32;
                    e.len = 0; // its fragments follow
                } else {
                    self.d.image_start = v.at as i32;
                }
                self.icon = false;
            }
            t::IMAGE_START_FLOAT | t::IMAGE_START_DOUBLE => {
                if e.tag == t::IMAGE_START_DOUBLE {
                    self.log.warning(text![
                        "Double-precision DICOM conversion untested: please provide samples to developer\n"
                    ]);
                }
                self.d.is_float = true;
                if !self.icon {
                    self.d.image_start = v.at as i32;
                }
                self.icon = false;
            }
            t::ICON_SQ => {
                // GE's icon, where the file says that it is a sequence.
                if &e.vr == b"SQ" && len == 8 {
                    self.open_icon();
                }
            }
            t::ELSCINT_ICON => {
                self.log.warning(text!["Assuming icon SQ 07a3,10ce.\n"]);
                self.open_icon();
            }
            t::PMSCT_RLE1 => {
                if self.d.compression_scheme == Compression::PmsctRle1 {
                    self.d.image_start = v.at as i32;
                    self.d.image_bytes = len as i32;
                }
            }
            _ => return false,
        }
        true
    }

    /// An icon's elements follow: its dimensions and voxels are not the image's.
    pub(super) fn open_icon(&mut self) {
        self.icon = true;
        if self.icon_depth < 0 {
            self.icon_depth = self.depth;
        }
    }

    /// One more slice time. The original writes past its table of 1,024 (DCM-14).
    fn slice_time(&mut self, time: f32) {
        if self.slice_times_read < MAX_EPI_3D {
            self.d.csa.slice_timing[self.slice_times_read] = time;
        } else {
            self.notices.add(
                &defects::DCM_14,
                "more than 1,024 trigger or acquisition times",
            );
        }
        self.slice_times_read += 1;
    }

    /// The coil's name tells the images of its elements apart.
    pub(super) fn coil_crc(&mut self) {
        if !self.d.coil_name.is_empty() {
            self.d.coil_crc = crc32(self.d.coil_name.as_bytes());
        }
    }

    /// The sequence whose items' ends are the frames' ends.
    fn frame_sequence(&mut self) {
        if self.depth == 0 {
            self.depth = 1; // a faulty anonymisation
        }
        self.echo_sequence_depth = self.depth - 1;
    }

    fn sop_class(&mut self, uid: &Text) {
        const SEGMENTATION: &str = "1.2.840.10008.5.1.4.1.1.66.4";
        const RAW: [&str; 4] = [
            "1.2.840.10008.5.1.4.1.1.66",
            "1.3.46.670589.11.0.0.12.1", // Philips' spectra, series data and exam cards
            "1.3.46.670589.11.0.0.12.2",
            "1.3.46.670589.11.0.0.12.4",
        ];
        const PRESENTATION_STATE: &str = "1.2.840.10008.5.1.4.1.1.11.1";
        let segmentation = uid.contains(SEGMENTATION);
        self.d.is_derived |= segmentation;
        let first = usize::from(segmentation);
        self.d.is_raw_data_storage |= RAW[first..].iter().any(|raw| uid.contains(raw));
        if self.d.is_raw_data_storage {
            self.d.is_derived = true;
            self.log
                .out(text!["Skipping non-image DICOM: ", self.name, "\n"]);
        }
        self.d.is_grayscale_softcopy_presentation_state |= uid.contains(PRESENTATION_STATE);
        self.d.is_derived |= self.d.is_grayscale_softcopy_presentation_state;
    }

    fn transfer_syntax(&mut self, v: &mut Value) {
        let syntax = v.text();
        if self.prefs.freesurfer {
            self.d.transfer_syntax = syntax.clone();
        }
        let name = syntax.to_string();
        let scheme = match name.as_str() {
            "1.2.840.10008.1.2.1" => return, // explicit, little endian: as the reader begins
            "1.2.840.10008.1.2.4.50" | "1.2.840.10008.1.2.4.51" => Compression::JpegLossy,
            "1.2.840.10008.1.2.4.57" | "1.2.840.10008.1.2.4.70" => Compression::JpegLossless,
            "1.2.840.10008.1.2.4.80" | "1.2.840.10008.1.2.4.81" if self.prefs.newer_codecs() => {
                Compression::JpegLs
            }
            "1.2.840.10008.1.2.4.80" | "1.2.840.10008.1.2.4.81" => {
                self.log.warning(text![
                    "Unsupported transfer syntax '",
                    &syntax,
                    "' (decode with 'dcmdjpls jpg.dcm raw.dcm' or 'gdcmconv -w jpg.dcm raw.dcm', or recompile dcm2niix with JPEGLS support)\n"
                ]);
                self.d.image_start = 1; // ends the reading: no image
                return;
            }
            "1.3.46.670589.33.1.4.1" => Compression::PmsctRle1,
            "1.2.840.10008.1.2.4.90"
            | "1.2.840.10008.1.2.4.91"
            | "1.2.840.10008.1.2.4.201"
            | "1.2.840.10008.1.2.4.203"
                if self.prefs.newer_codecs() =>
            {
                Compression::Jpeg2000
            }
            "1.2.840.10008.1.2.1.99" => {
                self.log.warning(text![
                    "Unsupported transfer syntax '",
                    &syntax,
                    "' (inflate files with 'dcmconv +te gz.dcm raw.dcm' or 'gdcmconv -w gz.dcm raw.dcm)'\n"
                ]);
                self.d.image_start = 1;
                return;
            }
            "1.2.840.10008.1.2.5" => Compression::Rle,
            "1.2.840.10008.1.2.2" => {
                self.switch_to_big_endian = true;
                return;
            }
            "1.2.840.10008.1.2" => {
                self.switch_to_implicit = true;
                return;
            }
            _ if v.len < 1 => {
                self.log.warning(text![
                    "Missing transfer syntax: assuming default (1.2.840.10008.1.2)\n"
                ]);
                return;
            }
            _ => {
                self.log.warning(text![
                    "Unsupported transfer syntax '",
                    &syntax,
                    "' (see www.nitrc.org/plugins/mwiki/index.php/dcm2nii:MainPage)\n"
                ]);
                self.d.image_start = 1;
                return;
            }
        };
        self.d.compression_scheme = scheme;
    }

    fn image_type(&mut self, v: &mut Value) {
        let first = self.d.image_type.is_empty();
        v.text_into(&mut self.d.image_type);
        if self.d.image_type.len() > 1 {
            self.d.image_type.replace(b'\\', b'_');
        }
        if first {
            self.first_image_type = self.d.image_type.clone();
        }
        let kind = &self.d.image_type;
        let n = kind.len();
        let has = |least: usize, part: &str| n > least && kind.contains(part);
        self.moco |= has(5, "_MOCO_");
        self.d.is_real_phase_map_hz |= has(5, "B0") && has(5, "MAP");
        self.d.is_derived |= ["_ADC_", "_TRACEW_", "_TRACE_", "_FA_"]
            .iter()
            .any(|p| has(5, p));
        self.d.is_diffusion |= has(12, "_DIFFUSION_");
        self.mosaic |= has(0, "MOSAIC");
        let real = has(3, "_R_") || has(6, "_REAL_");
        let magnitude = has(3, "_M_") || has(11, "_MAGNITUDE_");
        let imaginary = has(3, "_I_") || has(11, "_IMAGINARY_");
        let phase = has(3, "_P_") || has(6, "PHASE");
        self.d.is_derived |= has(6, "DERIVED");
        self.d.has_real |= real;
        self.is_real |= real;
        self.d.has_magnitude |= magnitude;
        self.is_magnitude |= magnitude;
        self.d.has_imaginary |= imaginary;
        self.is_imaginary |= imaginary;
        self.d.has_phase |= phase;
        self.is_phase |= phase;
    }

    /// (0008,9208): one file can hold magnitude and phase.
    fn complex_component(&mut self, v: &mut Value) {
        self.deep_learning_frame();
        // Philips' private frames can say REAL of a magnitude image.
        if self.private_frame || v.len < 2 {
            return;
        }
        let first = [v.byte(0), v.upper(1)];
        self.is_real = first == *b"RE";
        self.is_imaginary = first == *b"IM";
        self.is_phase = first == *b"PH";
        self.is_magnitude = first == *b"MA";
        self.d.has_real |= self.is_real;
        self.d.has_imaginary |= self.is_imaginary;
        self.d.has_phase |= self.is_phase;
        self.d.has_magnitude |= self.is_magnitude;
    }

    /// (0018,9016): NONE, RF, GRADIENT or RF_AND_GRADIENT. The original takes RF for both (DCM-01).
    fn spoiling(&mut self, value: &Text) {
        let (rf, gradient) = (value.contains("RF"), value.contains("GRADIENT"));
        self.d.spoiling = match (rf, gradient) {
            (true, true) => code::SPOILING_RF_AND_GRADIENT,
            (true, false) => {
                self.notices
                    .add(&defects::DCM_01, "RF spoiling (0018,9016)");
                if self.fix() {
                    code::SPOILING_RF
                } else {
                    code::SPOILING_RF_AND_GRADIENT
                }
            }
            (false, true) => code::SPOILING_GRADIENT,
            _ if value.contains("NONE") => code::SPOILING_NONE,
            _ => self.d.spoiling,
        };
    }

    /// (0020,0032): the slice's position.
    fn image_position(&mut self, v: &mut Value) {
        self.deep_learning_frame();
        if self.private_frame {
            v.text_numbers(&mut self.frames.position_private.0);
            return;
        }
        self.positions += 1;
        v.text_numbers(&mut self.frames.position.0);
        let p = self.frames.position.0;
        let mut first = true;
        if self.d.patient_position[1].is_nan() {
            self.d.patient_position = p;
        } else {
            self.d.patient_position_last = p;
            first = !(1..4).any(|k| (p[k] - self.d.patient_position[k]).abs() > f32::EPSILON);
        }
        self.diffusion
            .position(first, &mut self.d, &mut self.volumes);
        if self.prefs.verbose > 1 {
            self.log.out(text![
                "   Patient Position 0020,0032 (#,@,X,Y,Z)\t",
                self.positions,
                "\t",
                v.at - self.segment.0,
                "\t",
                Gs(&p[1..], "\t"),
                "\n"
            ]);
        }
        self.place();
    }

    /// (0020,0037): the rows' and columns' directions.
    fn orientation(&mut self, v: &mut Value) {
        let old = self.d.orient;
        let mut orient = old;
        v.text_numbers(&mut orient);
        let mut again = [0f32; 7];
        again[1..].fill(f32::NAN);
        v.text_numbers(&mut again);
        if self.is_orient && again[1..].iter().any(|x| x.is_nan()) {
            // The original compares the missing numbers with memory never set (DCM-20), here 0.
            self.notices.add(
                &defects::DCM_20,
                "an image orientation (0020,0037) told in part",
            );
        }
        let fix = self.fix();
        for (new, kept) in again.iter_mut().zip(old) {
            if new.is_nan() {
                *new = if fix { kept } else { 0.0 };
            }
        }
        if self.is_orient && !(1..7).all(|i| crate::matrix::nearly(old[i], again[i])) {
            if !self.d.is_localizer {
                self.log.error(text![
                    "DICOM incompatible with NIfTI slice orientation varies (issue 894, localizer?) [",
                    Gs(&old[1..], " "),
                    "] != [",
                    Gs(&again[1..], " "),
                    "]\n"
                ]);
            }
            self.d.is_localizer = true;
            self.orient_varies = true;
        }
        self.d.orient = orient;
        let [_, a, b, c, x, y, z] = orient;
        self.frames.normal = [b * z - y * c, -a * z + x * c, a * y - x * b];
        self.is_orient = true;
    }
}

/// `(int)round(x)`.
pub(super) fn rounded(x: f32) -> i32 {
    whole(f64::from(x).round())
}
