// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! How the image was encoded and read out: what corrections of motion, slices' times and distortion ask
//! of a sidecar (part of `nii_SaveBIDSX`, `nii_dicom_batch.cpp`).

use larmorx_core::defects;

use super::Sidecar;
use super::json::Json;
use crate::code::{
    ASL_GE_3DCASL, ASL_GE_3DPCASL, ASL_GE_CONTINUOUS, ASL_GE_PSEUDOCONTINUOUS, ASL_GE_PULSED,
    Manufacturer, Modality, PARTIAL_FOURIER_COMBINATION, PARTIAL_FOURIER_FREQUENCY,
    PARTIAL_FOURIER_PHASE, PARTIAL_FOURIER_SLICE_SELECT,
};
use crate::header::MAX_EPI_3D;
use crate::matrix::nearly;
use crate::{DicomHeader, Text};

impl Sidecar<'_> {
    /// The encoding steps; the size of the image along the phase-encoding axis.
    pub(super) fn encoding(&self, out: &mut Json, d: &DicomHeader) -> i32 {
        let mr = d.modality == Modality::Mr;
        if d.number_of_excitations > 1.0 {
            out.positive("NumberOfExcitations", f64::from(d.number_of_excitations));
        }
        let mut together = d.csa.multi_band_factor;
        if together < 2 && mr {
            let of_times = self.together(d);
            if of_times > 1 {
                out.notices.add(
                    &defects::DCM_76,
                    "slices measured at once that only their times tell",
                );
                if out.notices.fix() {
                    together = of_times;
                }
            }
        }
        if together > 1 && mr {
            out.count("MultibandAccelerationFactor", together);
        }
        out.positive("PercentPhaseFOV", f64::from(d.phase_field_of_view));
        out.positive("PercentSampling", f64::from(d.percent_sampling));
        if d.echo_train_length > 1 {
            out.count("EchoTrainLength", d.echo_train_length);
        }
        let direction = match d.partial_fourier_direction {
            PARTIAL_FOURIER_PHASE => "PHASE",
            PARTIAL_FOURIER_FREQUENCY => "FREQUENCY",
            PARTIAL_FOURIER_SLICE_SELECT => "SLICE_SELECT",
            PARTIAL_FOURIER_COMBINATION => "COMBINATION",
            _ => "",
        };
        if !direction.is_empty() {
            out.word("PartialFourierDirection", direction);
        }
        let steps = d.phase_encoding_steps;
        if steps > 0 && d.is_partial_fourier && d.manufacturer == Manufacturer::Philips {
            out.word("PartialFourierEnabled", "YES");
            out.count("PhaseEncodingStepsNoPartialFourier", steps);
        } else {
            out.count("PhaseEncodingSteps", steps);
        }
        out.count("FrequencyEncodingSteps", d.frequency_encoding_steps);
        let slab = d.phase_encoding_steps_out_of_plane;
        out.count("PhaseEncodingStepsOutOfPlane", slab);
        if mr {
            out.count("AcquisitionMatrixPE", d.phase_encoding_lines);
        }
        let [x, y] = [self.image.dim[1], self.image.dim[2]].map(i32::from);
        let matrix = match d.phase_encoding_rc {
            _ if x < 1 || y < 1 => d.phase_encoding_lines,
            _ if x == y => y,
            b'C' => y,
            b'R' => x,
            _ => d.phase_encoding_lines,
        };
        if mr {
            out.count("ReconMatrixPE", matrix);
        }
        matrix
    }

    /// The slices' times, where they are told.
    fn slice_times<'b>(&self, d: &'b DicomHeader) -> Option<&'b [f32]> {
        let slices = usize::try_from(self.image.dim[3]).unwrap_or(0);
        let times = &d.csa.slice_timing;
        let elsewhere = [Modality::Ct, Modality::Pt].contains(&d.modality);
        let told = slices > 1 && times[1] >= 0.0 && times[0] >= 0.0;
        (told && !elsewhere && !d.is_3d_acq).then(|| &times[..slices.min(MAX_EPI_3D)])
    }

    /// How many slices are measured at a time, where that is the same at every time.
    fn together(&self, d: &DicomHeader) -> i32 {
        let Some(times) = self.slice_times(d) else {
            return 1;
        };
        let at = |t: f32| times.iter().filter(|&&x| nearly(x, t)).count();
        let n = at(times[0]);
        let even = n < times.len() && times.iter().all(|&t| at(t) == n);
        if even { n as i32 } else { 1 }
    }

    /// What tells how far echo-planar images are distorted.
    pub(super) fn readout(
        &self,
        out: &mut Json,
        d: &mut DicomHeader,
        matrix: i32,
        oversampling: f32,
    ) {
        let of = |v: f32| f64::from(v);
        let compressed = d.parallel_acquisition_technique.contains("CSENSE");
        if d.accel_factor_pe > 1.0 && d.manufacturer == Manufacturer::Philips && compressed {
            d.compressed_sensing_factor = d.accel_factor_pe;
            d.accel_factor_pe = 1.0;
            d.parallel_acquisition_technique = Text::new();
        }
        let mut bandwidth = d.bandwidth_per_pixel_phase_encode;
        if bandwidth == 0.0 {
            bandwidth = of(d.csa.bandwidth_per_pixel_phase_encode);
        }
        out.positive("BandwidthPerPixelPhaseEncode", bandwidth);
        if d.accel_factor_pe > 1.0 {
            out.number("ParallelReductionFactorInPlane", of(d.accel_factor_pe));
        }
        let technique = &d.parallel_acquisition_technique;
        out.text("ParallelAcquisitionTechnique", technique);
        if d.accel_factor_oop > 1.0 {
            out.positive("ParallelReductionFactorOutOfPlane", of(d.accel_factor_oop));
        }
        if d.compressed_sensing_factor > 1.0 {
            let factor = of(d.compressed_sensing_factor);
            out.positive("CompressedSensingFactor", factor);
        }
        if d.manufacturer == Manufacturer::Siemens {
            // Boost, gain, sharp.
            let kinds = ["_DRB_", "_DRG_", "_DRS_"];
            let told = |t: &Text| kinds.iter().any(|kind| t.contains(kind));
            d.is_deep_learning = told(&d.image_type) || told(&d.image_type_text);
        }
        if d.is_deep_learning {
            out.flag("DeepLearning", true);
            out.text("DeepLearningDetails", &d.deep_learning_text);
        }
        let mut spacing = 0.0;
        if matrix > 0 && bandwidth > 0.0 {
            spacing = 1.0 / (bandwidth * f64::from(matrix));
        }
        out.positive("WaterFatShift", of(d.water_fat_shift));
        let shift = d.imaging_frequency > 0.0 && d.water_fat_shift != 0.0;
        if spacing == 0.0 && shift && d.echo_train_length > 0 && matrix > 1 {
            let train = f64::from(d.echo_train_length.wrapping_add(1));
            let actual = (of(d.water_fat_shift) / (d.imaging_frequency * 3.4 * train)) as f32;
            let readout = actual * d.echo_train_length as f32;
            let effective = readout / (matrix - 1) as f32;
            out.positive("EstimatedEffectiveEchoSpacing", of(effective));
            out.number("EstimatedTotalReadoutTime", of(readout));
        }
        if d.effective_echo_spacing_ge > 0 && matrix > 1 && d.accel_factor_pe > 0.0 {
            // The authors' formula, with GE (`GE/README.md` of the original).
            let round: f32 = if d.is_partial_fourier { 4.0 } else { 2.0 };
            let lines = 1.0 / round * d.phase_encoding_lines as f32 / d.accel_factor_pe;
            let lines = lines.ceil() * round;
            let step = f64::from(d.effective_echo_spacing_ge);
            let readout = ((of(lines) - 1.0) * step * 0.000_001) as f32;
            spacing = of(readout / d.phase_encoding_lines.wrapping_sub(1) as f32);
        }
        out.positive("EffectiveEchoSpacing", spacing);
        let mut factor = 1.0;
        if d.accel_factor_pe > 1.0 {
            factor /= of(d.accel_factor_pe);
        }
        if oversampling > 0.0 {
            factor *= 1.0 + of(oversampling);
        }
        let mut derived = (bandwidth * factor * f64::from(matrix)) as f32;
        if derived != 0.0 {
            derived = 1.0 / derived;
        }
        out.positive("DerivedVendorReportedEchoSpacing", of(derived));
        let uih = d.manufacturer == Manufacturer::Uih;
        if !uih {
            out.positive("AcquisitionDuration", d.acquisition_duration);
        }
        if uih && spacing <= 0.0 {
            out.positive("TotalReadoutTime", d.acquisition_duration / 1000.0);
        } else if matrix > 0 && spacing > 0.0 {
            out.number("TotalReadoutTime", spacing * (f64::from(matrix) - 1.0));
        }
        out.positive("PixelBandwidth", of(d.pixel_bandwidth));
        if d.manufacturer == Manufacturer::Siemens && d.dwell_time > 0 {
            out.number("DwellTime", f64::from(d.dwell_time) * 1e-9);
        }
    }

    /// Along which axis of the image, and which way, the phase is encoded: of 2D images and of
    /// echo-planar 3D ones, for which the original leaves it out.
    pub(super) fn direction(&self, out: &mut Json, d: &DicomHeader) {
        let axis = match d.phase_encoding_rc {
            b'C' => 'j',
            b'R' => 'i',
            _ => return,
        };
        if d.is_3d_acq {
            let bands = d.bandwidth_per_pixel_phase_encode > 0.0
                || d.csa.bandwidth_per_pixel_phase_encode > 0.0;
            // (Trains of spin echoes, SPACE and its kin, are not distorted.)
            let train = d.echo_train_length > 1 && !d.scanning_sequence.contains("SE");
            if !bands && !train {
                return;
            }
            out.notices.add(
                &defects::DCM_74,
                "the phase encoding of an echo-planar 3D series",
            );
            if out.notices.reproduce() {
                return;
            }
        }
        let positive = d.csa.phase_encoding_direction_positive;
        if positive < 0 {
            out.word("PhaseEncodingAxis", &axis.to_string());
            return;
        }
        // The image's rows run the other way than the files', unless they are kept (`-y n`).
        let turned = axis == 'j' && self.options.turn_rows;
        let minus = match positive {
            0 => !turned,
            1 => turned,
            _ => false,
        };
        let sign = if minus { "-" } else { "" };
        out.word("PhaseEncodingDirection", &format!("{axis}{sign}"));
    }

    pub(super) fn slices(&self, out: &mut Json, d: &DicomHeader) {
        if let Some(times) = self.slice_times(d) {
            let times: Vec<f64> = times.iter().map(|&t| f64::from(t) / 1000.0).collect();
            out.list("SliceTiming", &times, true);
        }
        let most = d.orient[1..]
            .iter()
            .fold(0.0f32, |a, v| if a > v.abs() { a } else { v.abs() });
        if !nearly(most, 0.0) {
            let of: Vec<f64> = d.orient[1..].iter().map(|&v| f64::from(v)).collect();
            out.list("ImageOrientationPatientDICOM", &of, true);
        }
        out.text("ImageOrientationText", &d.image_orientation_text);
    }
}

impl Json<'_> {
    /// The time between two labellings; the original gives ms where BIDS asks for seconds.
    pub(super) fn preparation(&mut self, ms: f32) {
        let mut time = f64::from(ms);
        if time > 0.0 {
            self.notices.add(
                &defects::DCM_70,
                "RepetitionTimePreparation of a labelled perfusion series",
            );
            if self.notices.fix() {
                time /= 1000.0;
            }
        }
        self.positive("RepetitionTimePreparation", time);
    }

    /// Perfusion as public elements and GE's tell it.
    pub(super) fn perfusion_told(&mut self, d: &DicomHeader) {
        let ms = |v: i32| f64::from(v as f32) / 1000.0;
        if d.post_label_delay > 0 {
            self.positive("PostLabelingDelay", ms(d.post_label_delay));
        }
        for (kinds, name) in [
            (ASL_GE_CONTINUOUS | ASL_GE_3DCASL, "CASL"),
            (ASL_GE_PSEUDOCONTINUOUS | ASL_GE_3DPCASL, "PCASL"),
            (ASL_GE_PULSED, "PASL"),
        ] {
            if d.asl_flags & kinds != 0 {
                self.word("ArterialSpinLabelingType", name);
            }
        }
        if d.duration_label_pulse_ge > 0 {
            let duration = f64::from(d.duration_label_pulse_ge) / 1000.0;
            self.positive("LabelingDuration", duration);
            self.positive("PostLabelingDelay", f64::from(d.ti) / 1000.0);
            self.positive(
                "NumberOfPointsPerArm",
                f64::from(d.number_of_points_per_arm),
            );
            self.positive("NumberOfArms", f64::from(d.number_of_arms));
        }
    }
}
