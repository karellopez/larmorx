// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! What the reader finds in one file: [`DicomHeader`] (the program's `TDICOMdata`, with
//! [`CsaHeader`], its `TCSAdata`) and [`Volumes`] (`TDTI4D`: the frames of a multi-frame file).
//!
//! Every field keeps the original's value and unit. [`DicomHeader::fields`] lists them by the
//! original's names, which is how the port is compared with it
//! (`validation/investigations/dcm2niix/`).

use crate::code::{self, Compression, Manufacturer, Modality};
use crate::text::{ROOM, Text};

/// Slices of a mosaic whose times are kept.
pub const MAX_EPI_3D: usize = 1024;
/// Overlay planes (groups 6000 to 601e).
pub const MAX_OVERLAYS: usize = 16;
/// Entries of a dimension index (0020,9157).
pub const MAX_DIMENSIONS: usize = 8;
/// Frames of one file (dcm2niix's limit on Linux, here on every platform).
pub const MAX_FRAMES: usize = 65535;
/// Entries kept of a de-identification method code sequence (0012,0064).
pub const MAX_DEID_CODES: usize = 10;

/// A field as [`DicomHeader::fields`] shows it.
trait Show {
    fn show(&self, name: &str, out: &mut Vec<(String, String)>);
}

macro_rules! show_whole {
    ($($t:ty)*) => {$(
        impl Show for $t {
            fn show(&self, name: &str, out: &mut Vec<(String, String)>) {
                out.push((name.to_owned(), self.to_string()));
            }
        }
    )*};
}
show_whole!(i32 i64 u32);

macro_rules! show_code {
    ($($t:ty)*) => {$(
        impl Show for $t {
            fn show(&self, name: &str, out: &mut Vec<(String, String)>) {
                (*self as i32).show(name, out);
            }
        }
    )*};
}
show_code!(bool Manufacturer Modality Compression);

/// A C `char`, which has a sign.
impl Show for u8 {
    fn show(&self, name: &str, out: &mut Vec<(String, String)>) {
        i32::from(*self as i8).show(name, out);
    }
}

impl Show for f32 {
    fn show(&self, name: &str, out: &mut Vec<(String, String)>) {
        let bits = if self.is_nan() {
            "nan".to_owned()
        } else {
            format!("{:08x}", self.to_bits())
        };
        out.push((name.to_owned(), bits));
    }
}

impl Show for f64 {
    fn show(&self, name: &str, out: &mut Vec<(String, String)>) {
        let bits = if self.is_nan() {
            "nan".to_owned()
        } else {
            format!("{:016x}", self.to_bits())
        };
        out.push((name.to_owned(), bits));
    }
}

/// Larmorx's own.
impl Show for Vec<f64> {
    fn show(&self, _: &str, _: &mut Vec<(String, String)>) {}
}

impl Show for Text {
    fn show(&self, name: &str, out: &mut Vec<(String, String)>) {
        let mut s = String::from("\"");
        for &b in self.as_bytes() {
            match b {
                b'"' | b'\\' => s += &format!("\\x{b:02x}"),
                32..=126 => s.push(char::from(b)),
                _ => s += &format!("\\x{b:02x}"),
            }
        }
        s.push('"');
        out.push((name.to_owned(), s));
    }
}

impl<T: Show, const N: usize> Show for [T; N] {
    fn show(&self, name: &str, out: &mut Vec<(String, String)>) {
        for (i, v) in self.iter().enumerate() {
            v.show(&format!("{name}[{i}]"), out);
        }
    }
}

/// A structure whose every field has its value before anything is read and its original name (none:
/// larmorx's own field).
macro_rules! structure {
    ($(#[$m:meta])* $name:ident { $($(#[$d:meta])* $f:ident: $t:ty = $v:expr, $c:literal;)* }) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name { $($(#[$d])* pub $f: $t,)* }

        impl Default for $name {
            fn default() -> $name {
                $name { $($f: $v,)* }
            }
        }

        impl $name {
            fn show_fields(&self, out: &mut Vec<(String, String)>) {
                $(if !$c.is_empty() {
                    Show::show(&self.$f, $c, out);
                })*
            }
        }
    };
}

structure! {
    /// A file's header.
    DicomHeader {
        /// The series number (0020,0011).
        series_num: i64 = 1, "seriesNum";
        /// Columns, rows, slices and volumes (entries 1 to 4) (0028,0008), (0028,0010), (0028,0011), (5600,0020).
        xyz_dim: [i32; 5] = [1; 5], "xyzDim";
        /// The coil name's CRC-32 (0021,1106), (0018,1250), (0051,100f), (0029,1010).
        coil_crc: u32 = 0, "coilCrc";
        /// The series UID's CRC-32 (0020,000e).
        series_uid_crc: u32 = 0, "seriesUidCrc";
        /// The instance UID's CRC-32 (0002,0003).
        instance_uid_crc: u32 = 0, "instanceUidCrc";
        /// Each overlay plane's place in the file.
        overlay_start: [i32; MAX_OVERLAYS] = [0; MAX_OVERLAYS], "overlayStart";
        /// Ms (0018,9258).
        post_label_delay: i32 = 0, "postLabelDelay";
        /// Element (0043,1002).
        shim_gradient_x: i32 = -33333, "shimGradientX";
        /// Element (0043,1003).
        shim_gradient_y: i32 = -33333, "shimGradientY";
        /// Element (0043,1004).
        shim_gradient_z: i32 = -33333, "shimGradientZ";
        /// Element (2001,1008).
        phase_number: i32 = -1, "phaseNumber";
        /// Element (0018,9016).
        spoiling: i32 = code::SPOILING_UNKNOWN, "spoiling";
        /// Element (0018,9020).
        mt_state: i32 = -1, "mtState";
        /// Element (0018,9036).
        partial_fourier_direction: i32 = code::PARTIAL_FOURIER_UNKNOWN, "partialFourierDirection";
        /// Interpolation between slices (GE ZIP).
        interp_3d: i32 = -1, "interp3D";
        /// Elements (0018,9250), (2005,1429), (0043,10a3), (0043,10a4).
        asl_flags: i32 = 0, "aslFlags";
        /// Element (0043,10a5).
        duration_label_pulse_ge: i32 = -1, "durationLabelPulseGE";
        /// Elements (0019,109c), (0019,109e), (0043,107c).
        epi_version_ge: i32 = -1, "epiVersionGE";
        /// Element (0019,109e).
        internal_epi_version_ge: i32 = -1, "internalepiVersionGE";
        /// Element (0019,10a9).
        max_echo_num_ge: i32 = -1, "maxEchoNumGE";
        /// Element (0019,10a2).
        raw_data_run_number: i32 = -1, "rawDataRunNumber";
        /// Element (2005,1030).
        number_of_tr: i32 = 1, "numberOfTR";
        /// Element (0065,1050).
        number_of_images_in_grid_uih: i32 = 0, "numberOfImagesInGridUIH";
        /// Element (0019,10df).
        number_of_diffusion_t2_ge: i32 = 0, "numberOfDiffusionT2GE";
        /// Element (0019,10e0).
        number_of_diffusion_direction_ge: i32 = -1, "numberOfDiffusionDirectionGE";
        /// GE's tensor file number.
        tensor_file_ge: i32 = 0, "tensorFileGE";
        /// GE's gradient cycling mode.
        diff_cycling_mode_ge: i32 = code::GE_CYCLING_UNKNOWN, "diffCyclingModeGE";
        /// Elements (0018,9034), (0021,111c), (0065,1058), (0043,102a).
        phase_encoding_ge: i32 = code::GE_POLARITY_UNKNOWN, "phaseEncodingGE";
        /// Element (0025,101b).
        protocol_block_start_ge: i32 = 0, "protocolBlockStartGE";
        /// Element (0025,101b).
        protocol_block_length_ge: i32 = 0, "protocolBlockLengthGE";
        /// Element (0008,0060).
        modality: Modality = Modality::Unknown, "modality";
        /// Elements (0019,1018), (0021,1142).
        dwell_time: i32 = 0, "dwellTime";
        /// Element (0043,102c).
        effective_echo_spacing_ge: i32 = 0, "effectiveEchoSpacingGE";
        /// Element (0018,1310).
        phase_encoding_lines: i32 = 0, "phaseEncodingLines";
        /// Elements (0018,9231), (0018,0089).
        phase_encoding_steps: i32 = 0, "phaseEncodingSteps";
        /// Element (0018,9058).
        frequency_encoding_steps: i32 = 0, "frequencyEncodingSteps";
        /// Element (0018,9232).
        phase_encoding_steps_out_of_plane: i32 = 0, "phaseEncodingStepsOutOfPlane";
        /// Elements (0018,9241), (0018,0091).
        echo_train_length: i32 = 0, "echoTrainLength";
        /// Elements (0021,1106), (0018,0086).
        echo_num: i32 = 0, "echoNum";
        /// Philips' slice orientation code (2001,100b).
        slice_orient: i32 = code::ORIENT_UNKNOWN, "sliceOrient";
        /// The maker (0008,0070).
        manufacturer: Manufacturer = Manufacturer::Unknown, "manufacturer";
        /// Whether the file is converted already.
        converted_to_nii: i32 = 0, "converted2NII";
        /// Element (0020,0012).
        acquisition_num: i32 = 0, "acquNum";
        /// Element (0008,1160).
        frame_num: i32 = 0, "frameNum";
        /// Element (0020,0013).
        image_num: i32 = 1, "imageNum";
        /// The voxels' place in the file (0002,0010), (07a1,100a), (5400,0100), (5600,0020), (7fe0,0010), (7fe0,0008), (7fe0,0009).
        image_start: i32 = 0, "imageStart";
        /// Bytes of a compressed image (07a1,100a).
        image_bytes: i32 = 0, "imageBytes";
        /// Element (0028,0101).
        bits_stored: i32 = 0, "bitsStored";
        /// Element (0028,0100).
        bits_allocated: i32 = 16, "bitsAllocated";
        /// Element (0028,0002).
        samples_per_pixel: i32 = 1, "samplesPerPixel";
        /// Element (0054,0081).
        locations_in_acquisition: i32 = 0, "locationsInAcquisition";
        /// The other count of slices where two elements disagree.
        locations_in_acquisition_conflict: i32 = 0, "locationsInAcquisitionConflict";
        /// How the voxels are compressed (0002,0010), (7fe0,0010).
        compression_scheme: Compression = Compression::None, "compressionScheme";
        /// Element (0043,10b7).
        compressed_sensing_factor: f32 = 0.0, "compressedSensingFactor";
        /// Element (0018,1151).
        x_ray_tube_current: f32 = 0.0, "xRayTubeCurrent";
        /// Element (0018,1150).
        exposure_time_ms: f32 = 0.0, "exposureTimeMs";
        /// Element (0027,1062).
        number_of_excitations: f32 = -1.0, "numberOfExcitations";
        /// Element (0027,1061).
        number_of_arms: f32 = -1.0, "numberOfArms";
        /// Element (0027,1060).
        number_of_points_per_arm: f32 = -1.0, "numberOfPointsPerArm";
        /// Element (0043,107c).
        group_delay: f32 = 0.0, "groupDelay";
        /// Element (0054,1321).
        decay_factor: f32 = 0.0, "decayFactor";
        /// Element (0054,1323).
        scatter_fraction: f32 = 0.0, "scatterFraction";
        /// Element (0018,0093).
        percent_sampling: f32 = 0.0, "percentSampling";
        /// Element (2001,1022).
        water_fat_shift: f32 = 0.0, "waterFatShift";
        /// Element (0018,0083).
        number_of_averages: f32 = 0.0, "numberOfAverages";
        /// Element (0010,1020).
        patient_size: f32 = 0.0, "patientSize";
        /// Element (0010,1030).
        patient_weight: f32 = 0.0, "patientWeight";
        /// Element (0018,0088).
        z_spacing: f32 = 0.0, "zSpacing";
        /// Element (0018,0050).
        z_thick: f32 = 0.0, "zThick";
        /// Element (0018,0095).
        pixel_bandwidth: f32 = 0.0, "pixelBandwidth";
        /// Element (0018,1316).
        sar: f32 = 0.0, "SAR";
        /// Element (0018,0094).
        phase_field_of_view: f32 = 0.0, "phaseFieldofView";
        /// Elements (0018,9069), (0021,1009), (0065,100d), (0051,1011), (0043,1083).
        accel_factor_pe: f32 = 0.0, "accelFactPE";
        /// Elements (0018,9155), (0043,1083).
        accel_factor_oop: f32 = 0.0, "accelFactOOP";
        /// Element (0018,1314).
        flip_angle: f32 = 0.0, "flipAngle";
        /// Element (0018,0087).
        field_strength: f32 = 0.0, "fieldStrength";
        /// Elements (0018,0081), (0018,9082), (0018,1152).
        te: f32 = 0.0, "TE";
        /// Elements (0018,9079), (0018,0082), (2001,101b).
        ti: f32 = 0.0, "TI";
        /// Element (0018,0080).
        tr: f32 = 0.0, "TR";
        /// Elements (0028,1053), (0040,9225).
        inten_scale: f32 = 1.0, "intenScale";
        /// Elements (0028,1052), (0040,9224).
        inten_intercept: f32 = 0.0, "intenIntercept";
        /// Element (2005,100e).
        inten_scale_philips: f32 = 0.0, "intenScalePhilips";
        /// Element (0018,1120).
        gantry_tilt: f32 = 0.0, "gantryTilt";
        /// Element (0019,101b).
        last_scan_loc: f32 = f32::NAN, "lastScanLoc";
        /// Elements (2005,1073), (2005,1071), (2005,1072).
        angulation: [f32; 4] = [0.0; 4], "angulation";
        /// Element (0019,10e2).
        velocity_encode_scale_ge: f32 = 1.0, "velocityEncodeScaleGE";
        /// Elements (0020,0035), (0020,0037).
        orient: [f32; 7] = [0.0; 7], "orient";
        /// Element (0020,0032).
        patient_position: [f32; 4] = [f32::NAN; 4], "patientPosition";
        /// The last slice's position (0020,0032) (0020,0032).
        patient_position_last: [f32; 4] = [f32::NAN; 4], "patientPositionLast";
        /// Elements (0028,0030), (0018,0050).
        xyz_mm: [f32; 4] = [1.0; 4], "xyzMM";
        /// Elements (2005,107a), (2005,1078), (2005,1079).
        stack_offcentre: [f32; 4] = [f32::NAN; 4], "stackOffcentre";
        /// Element (0021,105e).
        rtia_timer_ge: f32 = -1.0, "rtia_timerGE";
        /// Element (0018,1076).
        radionuclide_positron_fraction: f32 = 0.0, "radionuclidePositronFraction";
        /// Element (0018,1074).
        radionuclide_total_dose: f32 = 0.0, "radionuclideTotalDose";
        /// Element (0018,1075).
        radionuclide_half_life: f32 = 0.0, "radionuclideHalfLife";
        /// Element (0054,1322).
        dose_calibration_factor: f32 = 0.0, "doseCalibrationFactor";
        /// Element (0009,103a).
        injected_volume: f32 = 0.0, "injectedVolume";
        /// Element (0009,108f).
        recon_filter_size: f32 = f32::NAN, "reconFilterSize";
        /// Element (0054,1300).
        frame_reference_time: f32 = -1.0, "frameReferenceTime";
        /// Ms (0018,1242).
        frame_duration: f32 = -1.0, "frameDuration";
        /// ECAT files only.
        ecat_isotope_halflife: f32 = 0.0, "ecat_isotope_halflife";
        /// ECAT files only.
        ecat_dosage: f32 = 0.0, "ecat_dosage";
        /// Elements (0028,0120), (0028,0122).
        pixel_padding_value: f32 = f32::NAN, "pixelPaddingValue";
        /// Elements (0018,0084), (0018,9098).
        imaging_frequency: f64 = 0.0, "imagingFrequency";
        /// Elements (0018,9073), (0019,105a).
        acquisition_duration: f64 = 0.0, "acquisitionDuration";
        /// Elements (0020,9153), (0018,1060).
        trigger_delay_time: f64 = 0.0, "triggerDelayTime";
        /// Element (0040,9225).
        rwv_scale: f64 = 0.0, "RWVScale";
        /// Element (0040,9224).
        rwv_intercept: f64 = 0.0, "RWVIntercept";
        /// Study date and time as one number (YYYYMMDDHHMMSS).
        date_time: f64 = 19770703150928.0, "dateTime";
        /// Element (0008,0032).
        acquisition_time: f64 = 0.0, "acquisitionTime";
        /// Element (0008,0022).
        acquisition_date: f64 = 0.0, "acquisitionDate";
        /// Hz per pixel along the phase-encoding axis (0019,1028), (0021,1153).
        bandwidth_per_pixel_phase_encode: f64 = 0.0, "bandwidthPerPixelPhaseEncode";
        /// Element (0018,9078).
        parallel_acquisition_technique: Text = Text::new(), "parallelAcquisitionTechnique";
        /// How the voxels are colours or greys (0028,0004): larmorx's own, the original keeps it not.
        photometric_interpretation: Text = Text::new(), "";
        /// Element (0018,0031).
        radiopharmaceutical: Text = Text::new(), "radiopharmaceutical";
        /// Element (0018,1210).
        convolution_kernel: Text = Text::new(), "convolutionKernel";
        /// Element (0054,1001).
        units_pt: Text = Text::new(), "unitsPT";
        /// Never set by the reader.
        tracer_radionuclide: Text = Text::new(), "tracerRadionuclide";
        /// Element (0054,1102).
        decay_correction: Text = Text::new(), "decayCorrection";
        /// Element (0054,1101).
        attenuation_correction_method: Text = Text::new(), "attenuationCorrectionMethod";
        /// Element (0054,1103).
        reconstruction_method: Text = Text::new(), "reconstructionMethod";
        /// The transfer syntax's UID (kept in FreeSurfer's build only).
        transfer_syntax: Text = Text::new(), "transferSyntax";
        /// Element (0012,0063).
        deidentification_method: Text = Text::new(), "deidentificationMethod";
        /// Element (0043,1095).
        prescan_reuse_string: Text = Text::new(), "prescanReuseString";
        /// Element (0051,100e).
        image_orientation_text: Text = Text::new(), "imageOrientationText";
        /// Elements (0018,9005), (0019,109c).
        pulse_sequence_name: Text = Text::new(), "pulseSequenceName";
        /// Element (0021,114f).
        coil_elements: Text = Text::new(), "coilElements";
        /// Elements (0018,1250), (0051,100f).
        coil_name: Text = Text::new(), "coilName";
        /// Element (0065,1005).
        phase_encoding_direction_displayed_uih: Text = Text::new(), "phaseEncodingDirectionDisplayedUIH";
        /// The file's name without its folder.
        image_base_name: Text = Text::new(), "imageBaseName";
        /// Element (0008,1010).
        station_name: Text = Text::new(), "stationName";
        /// Element (0008,1030).
        study_description: Text = Text::new(), "studyDescription";
        /// Element (0018,1020).
        software_versions: Text = Text::new(), "softwareVersions";
        /// Element (0018,1000).
        device_serial_number: Text = Text::new(), "deviceSerialNumber";
        /// Element (0008,0080).
        institution_name: Text = Text::new(), "institutionName";
        /// Element (0008,0090).
        referring_physician_name: Text = Text::new(), "referringPhysicianName";
        /// Element (0002,0003).
        instance_uid: Text = Text::new(), "instanceUID";
        /// Element (0020,000e).
        series_instance_uid: Text = Text::new(), "seriesInstanceUID";
        /// Element (0020,000d).
        study_instance_uid: Text = Text::new(), "studyInstanceUID";
        /// Element (0018,0015).
        body_part_examined: Text = Text::new(), "bodyPartExamined";
        /// Element (0040,0254).
        procedure_step_description: Text = Text::new(), "procedureStepDescription";
        /// Element (0021,1175).
        image_type_text: Text = Text::new(), "imageTypeText";
        /// Element (0008,0008).
        image_type: Text = Text::new(), "imageType";
        /// Element (0008,1040).
        institutional_department_name: Text = Text::new(), "institutionalDepartmentName";
        /// Element (0008,1090).
        manufacturers_model_name: Text = Text::new(), "manufacturersModelName";
        /// Element (0010,0020).
        patient_id: Text = Text::new(), "patientID";
        /// Element (0018,5100).
        patient_orient: Text = Text::new(), "patientOrient";
        /// Element (0010,0010).
        patient_name: Text = Text::new(), "patientName";
        /// Element (0008,0050).
        accession_number: Text = Text::new(), "accessionNumber";
        /// Element (0008,103e).
        series_description: Text = Text::new(), "seriesDescription";
        /// Element (0020,0010).
        study_id: Text = Text::new(), "studyID";
        /// Element (0018,0024).
        sequence_name: Text = Text::new(), "sequenceName";
        /// Element (0018,1030).
        protocol_name: Text = Text::new(), "protocolName";
        /// Element (0018,0021).
        sequence_variant: Text = Text::new(), "sequenceVariant";
        /// Element (0018,0020).
        scanning_sequence: Text = Text::new(), "scanningSequence";
        /// Element (0010,0030).
        patient_birth_date: Text = Text::new(), "patientBirthDate";
        /// Element (0010,1010).
        patient_age: Text = Text::new(), "patientAge";
        /// Element (0008,0020).
        study_date: Text = Text::new(), "studyDate";
        /// Element (0008,0030).
        study_time: Text = Text::new(), "studyTime";
        /// Elements (0021,1176), (2005,1110), (0043,10ca).
        deep_learning_text: Text = Text::new(), "deepLearningText";
        /// Element (0018,0022).
        scan_options: Text = Text::new(), "scanOptions";
        /// Element (0008,0081).
        institution_address: Text = Text::new(), "institutionAddress";
        /// Element (0020,4000).
        image_comments: Text = Text::new(), "imageComments";
        /// The last frame's dimension index (0020,9157), with the keys the series are sorted by in its last entries.
        dimension_index_values: [u32; MAX_DIMENSIONS] = [0; MAX_DIMENSIONS], "dimensionIndexValues";
        /// Entries of the de-identification method code sequence (0012,0064).
        deid_code_count: i32 = 0, "deID_CS_n";
        /// Elements (2005,1110), (0043,10ca).
        is_deep_learning: bool = false, "isDeepLearning";
        /// Element (0018,1315).
        is_variable_flip_angle: bool = false, "isVariableFlipAngle";
        /// Element (0010,2210).
        is_quadruped: bool = false, "isQuadruped";
        /// Element (0008,0008).
        is_real_phase_map_hz: bool = false, "isRealIsPhaseMapHz";
        /// Never set by the reader.
        is_private_creator_remap: bool = false, "isPrivateCreatorRemap";
        /// An overlay plane fits the image.
        has_overlay: bool = false, "isHasOverlay";
        /// Elements (0018,9018), (0018,0020).
        is_epi: bool = false, "isEPI";
        /// Elements (0018,9009), (0018,0020), (2001,101c).
        is_ir: bool = false, "isIR";
        /// Elements (0018,9081), (0018,0022), (2001,1019).
        is_partial_fourier: bool = false, "isPartialFourier";
        /// Elements (0008,0008), (0008,9209), (0043,1039).
        is_diffusion: bool = false, "isDiffusion";
        /// The gradient direction comes from a b-matrix.
        is_vector_from_bmatrix: bool = false, "isVectorFromBMatrix";
        /// Elements (0002,0002), (0004,1220).
        is_raw_data_storage: bool = false, "isRawDataStorage";
        /// Element (0002,0002).
        is_grayscale_softcopy_presentation_state: bool = false, "isGrayscaleSoftcopyPresentationState";
        /// Series to join into one image.
        is_stackable_series: bool = false, "isStackableSeries";
        /// Found when series are compared.
        is_coil_varies: bool = false, "isCoilVaries";
        /// Found when series are compared.
        is_non_parallel_slices: bool = false, "isNonParallelSlices";
        /// Element (0018,9089).
        is_bvec_world_coordinates: bool = false, "isBVecWorldCoordinates";
        /// Element (0002,0016).
        is_segami_oasis: bool = false, "isSegamiOasis";
        /// An early Siemens XA system (0002,0013), (0018,1020).
        is_xa10a: bool = false, "isXA10A";
        /// The volumes of a multi-frame file differ in echo time, phase or trigger delay.
        is_scale_or_te_varies: bool = false, "isScaleOrTEVaries";
        /// The frames' intensity scales differ.
        is_scale_varies_enh: bool = false, "isScaleVariesEnh";
        /// Elements (0002,0002), (0008,0008).
        is_derived: bool = false, "isDerived";
        /// Element (0018,1152).
        is_x_ray: bool = false, "isXRay";
        /// The volumes' echo times differ.
        is_multi_echo: bool = false, "isMultiEcho";
        /// An image that can be converted.
        is_valid: bool = false, "isValid";
        /// Element (0018,0023).
        is_3d_acq: bool = false, "is3DAcq";
        /// Element (0018,0023).
        is_2d_acq: bool = false, "is2DAcq";
        /// Explicit value representations.
        is_explicit_vr: bool = true, "isExplicitVR";
        /// Little endian values.
        is_little_endian: bool = true, "isLittleEndian";
        /// Element (0028,0006).
        is_planar_rgb: bool = false, "isPlanarRGB";
        /// Element (0028,0103).
        is_signed: bool = false, "isSigned";
        /// Elements (0008,0008), (0008,9208), (0029,1010), (0043,102f).
        has_phase: bool = false, "isHasPhase";
        /// Elements (0008,0008), (0008,9208), (0043,102f).
        has_imaginary: bool = false, "isHasImaginary";
        /// Elements (0008,0008), (0008,9208), (0043,102f).
        has_real: bool = false, "isHasReal";
        /// Elements (0008,0008), (0008,9208), (0043,102f).
        has_magnitude: bool = false, "isHasMagnitude";
        /// Never set.
        has_mixed: bool = false, "isHasMixed";
        /// Elements (7fe0,0008), (7fe0,0009).
        is_float: bool = false, "isFloat";
        /// Element (0008,2111).
        is_resampled: bool = false, "isResampled";
        /// Elements (0019,1017), (0020,0037).
        is_localizer: bool = false, "isLocalizer";
        /// Element (0018,1312).
        phase_encoding_rc: u8 = b'?', "phaseEncodingRC";
        /// Element (0010,0040).
        patient_sex: u8 = b'?', "patientSex";
        /// Siemens' own header.
        csa: CsaHeader = CsaHeader::default(), "CSA";
    }
}

structure! {
    /// Siemens' image header (0029,1010), with what other elements tell of the same things.
    CsaHeader {
        /// Each slice's acquisition time in ms, the first negative where unknown (the last entry -2: negative times were shifted).
        slice_timing: [f32; MAX_EPI_3D] = [-1.0; MAX_EPI_3D], "CSA.sliceTiming";
        /// United Imaging's times of day (HHMMSS) of the slices with all their digits, which `slice_timing` has not: larmorx's own.
        times_of_day: Vec<f64> = Vec::new(), "";
        /// The b-value and the gradient direction (0019,100e), (0065,1037), (0043,1039).
        dti_v: [f32; 4] = [0.0; 4], "CSA.dtiV";
        /// The slices' normal (entries 1 to 3).
        slice_norm_v: [f32; 4] = [0.0, 0.0, 0.0, 1.0], "CSA.sliceNormV";
        /// Hz per pixel along the phase-encoding axis.
        bandwidth_per_pixel_phase_encode: f32 = 0.0, "CSA.bandwidthPerPixelPhaseEncode";
        /// Ms.
        slice_measurement_duration: f32 = 0.0, "CSA.sliceMeasurementDuration";
        /// Whether the table position is known (1), then x, y and z in mm (0019,1014), (0021,1005), (2005,143c), (0043,10b2).
        table_pos: [f32; 4] = [-1.0, 0.0, 0.0, 0.0], "CSA.tablePos";
        /// The coil's number in an uncombined image (-1: combined) (0029,1010).
        coil_number: i32 = -1, "CSA.coilNumber";
        /// How many volumes carry a b-value (0043,1039).
        num_dti: i32 = 0, "CSA.numDti";
        /// Where the Siemens series header lies in the file (0021,1019), (0029,1020).
        series_header_offset: i32 = 0, "CSA.SeriesHeader_offset";
        /// Its length in bytes (0021,1019), (0029,1020).
        series_header_length: i32 = 0, "CSA.SeriesHeader_length";
        /// Simultaneous slices (0043,10b6).
        multi_band_factor: i32 = 1, "CSA.multiBandFactor";
        /// NIfTI's slice order code.
        slice_order: i32 = code::SLICE_ORDER_UNKNOWN, "CSA.sliceOrder";
        /// The slice acquired first.
        slice_start: i32 = 0, "CSA.slice_start";
        /// The slice acquired last.
        slice_end: i32 = 0, "CSA.slice_end";
        /// Slices in a mosaic image (0: no mosaic; -1: a mosaic whose number of slices is not told) (0019,1029), (0065,1050).
        mosaic_slices: i32 = 0, "CSA.mosaicSlices";
        /// The first slice in the protocol.
        protocol_slice_number_1: i32 = 0, "CSA.protocolSliceNumber1";
        /// The phase-encoding polarity (1 positive, 0 negative, -1 unknown).
        phase_encoding_direction_positive: i32 = -1, "CSA.phaseEncodingDirectionPositive";
        /// A phase map by its image history.
        is_phase_map: bool = false, "CSA.isPhaseMap";
        /// The BIDS folder (anat, func, dwi) told by the series, filled later.
        bids_data_type: Text = Text::new(), "CSA.bidsDataType";
        /// The BIDS name entities and suffix, filled later.
        bids_entity_suffix: Text = Text::new(), "CSA.bidsEntitySuffix";
        /// The BIDS task, filled later.
        bids_task: Text = Text::new(), "CSA.bidsTask";
    }
}

impl Show for CsaHeader {
    fn show(&self, _: &str, out: &mut Vec<(String, String)>) {
        self.show_fields(out);
    }
}

impl DicomHeader {
    /// Every field: the original's name and its value (whole numbers as they are, floating point by
    /// its bits, text between quotes with every unprintable byte escaped).
    pub fn fields(&self) -> Vec<(String, String)> {
        // Two texts are joined of parts and may pass the room of the original's own arrays, whose
        // rest then stands in the field after them: a field shows its own array.
        let mut shown = self.clone();
        shown.protocol_name.truncate(ROOM);
        shown.phase_encoding_direction_displayed_uih.truncate(ROOM);
        let mut out = Vec::new();
        shown.show_fields(&mut out);
        out
    }
}

/// One entry of the de-identification method code sequence (0012,0064).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeidCode {
    /// (0008,0100).
    pub code_value: Text,
    /// (0008,0104).
    pub code_meaning: Text,
    /// (0008,0102).
    pub coding_scheme_designator: Text,
    /// (0008,0103).
    pub coding_scheme_version: Text,
}

/// What differs between the frames and volumes of one file. An empty list: not set by the reader.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Volumes {
    /// Each volume's b-value (-1: not told) and gradient direction.
    pub directions: Vec<[f32; 4]>,
    /// The frame of the file that comes at each place of the image, where frames were sorted.
    pub slice_order: Vec<i32>,
    /// Each frame's rescale slope, in the sorted order.
    pub inten_scale: Vec<f32>,
    /// Each frame's rescale intercept.
    pub inten_intercept: Vec<f32>,
    /// Each frame's Philips scale slope (2005,100e).
    pub inten_scale_philips: Vec<f32>,
    /// Each frame's real-world intercept (0040,9224).
    pub rwv_intercept: Vec<f32>,
    /// Each frame's real-world slope (0040,9225).
    pub rwv_scale: Vec<f32>,
    /// Each volume's echo time, ms.
    pub te: Vec<f32>,
    /// Each volume's repetition time, ms.
    pub tr: Vec<f32>,
    /// Each volume's trigger delay, ms.
    pub trigger_delay_time: Vec<f32>,
    pub is_phase: Vec<bool>,
    pub is_real: Vec<bool>,
    pub is_imaginary: Vec<bool>,
    /// Each volume's kind, where the original's flags (phase, real, imaginary) do not tell two apart:
    /// volumes of two kinds are two images. Larmorx's own.
    pub kind: Vec<i32>,
    /// The frames of the file that make this image, ascending, where it holds others; `slice_order`
    /// counts among them. Larmorx's own.
    pub stored: Vec<u32>,
    /// The de-identification method codes.
    pub deid_codes: Vec<DeidCode>,
}

impl Volumes {
    /// Sets volume `i`'s b-value and direction.
    pub(crate) fn set_direction(&mut self, i: usize, v: [f32; 4]) {
        if self.directions.len() <= i {
            self.directions.resize(i + 1, [-1.0, 0.0, 0.0, 0.0]);
        }
        self.directions[i] = v;
    }

    /// The code entry `i`.
    pub(crate) fn deid_code(&mut self, i: usize) -> &mut DeidCode {
        if self.deid_codes.len() <= i {
            self.deid_codes.resize(i + 1, DeidCode::default());
        }
        &mut self.deid_codes[i]
    }

    /// The values set, as [`DicomHeader::fields`] lists a header's.
    pub fn fields(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (i, v) in self
            .directions
            .iter()
            .enumerate()
            .filter(|(_, v)| v[0] != -1.0)
        {
            for (k, x) in v.iter().enumerate() {
                x.show(&format!("S.V[{}]", i * 4 + k), &mut out);
            }
        }
        for (i, te) in self.te.iter().enumerate().filter(|(_, te)| **te != -1.0) {
            te.show(&format!("TE4D[{i}]"), &mut out);
        }
        self.slice_order
            .first()
            .copied()
            .unwrap_or(-1)
            .show("sliceOrder[0]", &mut out);
        for (i, at) in self.slice_order.iter().enumerate() {
            at.show(&format!("sliceOrder[{i}]"), &mut out);
            for (name, list) in [
                ("intenScale4D", &self.inten_scale),
                ("intenIntercept4D", &self.inten_intercept),
                ("intenScalePhilips4D", &self.inten_scale_philips),
                ("RWVIntercept4D", &self.rwv_intercept),
                ("RWVScale4D", &self.rwv_scale),
            ] {
                list[i].show(&format!("{name}[{i}]"), &mut out);
            }
        }
        for i in 0..self.tr.len() {
            self.tr[i].show(&format!("TR4D[{i}]"), &mut out);
            self.trigger_delay_time[i].show(&format!("triggerDelayTime4D[{i}]"), &mut out);
            self.is_phase[i].show(&format!("isPhase4D[{i}]"), &mut out);
            self.is_real[i].show(&format!("isReal4D[{i}]"), &mut out);
            self.is_imaginary[i].show(&format!("isImaginary4D[{i}]"), &mut out);
        }
        for (i, c) in self.deid_codes.iter().enumerate() {
            for (name, text) in [
                ("CodeValue", &c.code_value),
                ("CodeMeaning", &c.code_meaning),
                ("CodingSchemeDesignator", &c.coding_scheme_designator),
                ("CodingSchemeVersion", &c.coding_scheme_version),
            ] {
                if !text.is_empty() {
                    text.show(&format!("deID_CS[{i}].{name}"), &mut out);
                }
            }
        }
        out
    }
}
