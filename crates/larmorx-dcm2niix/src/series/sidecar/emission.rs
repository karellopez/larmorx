// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! What the sidecar tells of positron emission images (part of `nii_SaveBIDSX`, `nii_dicom_batch.cpp`).

use larmorx_core::defects;

use super::json::Json;
use crate::code::Modality;
use crate::matrix::nearly;
use crate::series::VolumeTimes;
use crate::{DicomHeader, NiftiHeader, Text};

/// Whole names of reconstructions (by their first match).
const WHOLE: [(&str, &str); 8] = [
    ("PSF+TOF3i21s", "Point-Spread Function + Time Of Flight"),
    ("PSF TOF 3D OSEM", "Point-Spread Function 3D Time Of Flight"),
    (
        "OP-OSEM",
        "Ordinary Poisson - Ordered Subset Expectation Maximization",
    ),
    (
        "OSEM3D-OP-PSF",
        "Ordinary Poisson 3D Ordered Subset Expectation Maximization + Point-Spread Function",
    ),
    (
        "LOR-RAMLA",
        "Line Of Response - Row Action Maximum Likelihood",
    ),
    ("3D-RAMLA", "3D Row Action Maximum Likelihood"),
    ("3DRP", "3DRP"),
    ("3D Kinahan-Rogers", "3D Kinahan-Rogers"),
];

/// Parts of names; of those in one row the first match counts, as the original looks for them. The
/// longer of two names that begin alike stands second there, so it is never found (DCM-71).
const PARTS: [&[(&str, &str)]; 11] = [
    &[
        ("OSEM", "Ordered Subset Expectation Maximization"),
        ("OS", "Ordered Subset"),
    ],
    &[("LOR", "Line Of Response")],
    &[("RAMLA", "Row Action Maximum Likelihood")],
    &[("OP", "Ordinary Poisson")],
    &[("PSF", "Point-Spread Function modelling")],
    &[("TOF", "Time Of Flight")],
    &[("TF", "Time Of Flight")],
    &[
        ("VPHD", "VUE Point HD"),
        (
            "VPHD-S",
            "3D Ordered Subset Expectation Maximization with Point-Spread Function modelling",
        ),
    ],
    &[
        ("VPFX", "VUE Point HD using Time Of Flight"),
        (
            "VPFXS",
            "VUE Point HD using Time Of Flight with Point-Spread Function modelling",
        ),
    ],
    &[("Q.Clear", "VUE Point HD with regularization (smoothing)")],
    &[("BLOB", "3D spherically symmetric basis function")],
];

/// The method's name in words.
fn method(name: &Text, fix: bool) -> String {
    if let Some((_, words)) = WHOLE.iter().find(|(part, _)| name.contains(part)) {
        return (*words).to_owned();
    }
    let rest: [&[(&str, &str)]; 2] = [
        &[("FilteredBackProjection", "Filtered Back Projection")],
        &[("3DRP", "3D Kinahan-Rogers")],
    ];
    let mut words = Vec::new();
    for row in PARTS.iter().copied().chain(rest) {
        let mut found = row.iter().filter(|(part, _)| name.contains(part));
        let of = if fix && row.len() > 1 && row[1].0.starts_with(row[0].0) {
            found.next_back()
        } else {
            found.next()
        };
        words.extend(of.map(|(_, words)| *words));
    }
    words.join(" ")
}

/// How many `letter`s (iterations, subsets) a name tells, as the original looks for them: the largest
/// number below `end` that stands beside the letter.
fn beside(name: &Text, letter: char, end: u32, before: bool) -> u32 {
    let of = |i: u32| {
        if before {
            format!("{i}{letter}")
        } else {
            format!("{letter}{i}")
        }
    };
    (1..end).rev().find(|&i| name.contains(&of(i))).unwrap_or(0)
}

/// The largest whole number beside the letter: `34s` tells 34, not 4.
fn all_beside(name: &Text, letter: u8, before: bool) -> u32 {
    let bytes = name.as_bytes();
    let mut most = 0;
    for (at, _) in bytes.iter().enumerate().filter(|(_, b)| **b == letter) {
        let digit = |b: &&u8| b.is_ascii_digit();
        let digits: Vec<u8> = if before {
            let mut digits: Vec<u8> = bytes[..at]
                .iter()
                .rev()
                .take_while(digit)
                .copied()
                .collect();
            digits.reverse();
            digits
        } else {
            bytes[at + 1..].iter().take_while(digit).copied().collect()
        };
        let number = std::str::from_utf8(&digits).unwrap_or_default().parse();
        most = most.max(number.unwrap_or(0));
    }
    most
}

impl Json<'_> {
    fn reconstruction(&mut self, name: &Text) {
        let (words, corrected) = (method(name, false), method(name, true));
        let before = name.as_bytes().last() == Some(&b's');
        let iterations = beside(name, 'i', 33, before);
        let subsets = beside(name, 's', 32, before);
        let all = (*b"is").map(|letter| all_beside(name, letter, before));
        if words != corrected || all != [iterations, subsets] {
            self.notices
                .add(&defects::DCM_71, "a reconstruction's name in the sidecar");
        }
        let (words, [iterations, subsets]) = if self.notices.fix() {
            (corrected, all)
        } else {
            (words, [iterations, subsets])
        };
        self.text("ReconMethodName", &Text::from_c(words.as_bytes()));
        if subsets > 0 && iterations > 0 {
            self.raw(
                "ReconMethodParameterLabels",
                "[\"subsets\", \"iterations\"]",
            );
            let values = [f64::from(subsets), f64::from(iterations)];
            self.list("ReconMethodParameterValues", &values, true);
        }
    }

    /// One value for each volume, as far as they are told. (Where the image has more volumes than
    /// files tell of, the original goes on through memory it never set, mostly zeros.)
    fn of_volumes(&mut self, key: &str, of: &[f32], volumes: usize, value: impl Fn(f32) -> f64) {
        let mut of = of[..of.len().min(volumes)].to_vec();
        if of.len() < volumes {
            self.notices.add(
                &defects::DCM_69,
                "an image of more volumes than its files tell of",
            );
            if self.notices.reproduce() {
                of.resize(volumes, 0.0);
            }
        }
        let told = of.iter().take_while(|v| **v >= 0.0);
        let told: Vec<f64> = told.map(|&v| value(v)).collect();
        self.list(key, &told, told.len() == of.len());
    }

    /// The tracer, the reconstruction and the volumes' times.
    pub(super) fn emission(&mut self, d: &DicomHeader, h: &NiftiHeader, times: &VolumeTimes) {
        self.text("TracerRadionuclide", &d.tracer_radionuclide);
        self.text("Radiopharmaceutical", &d.radiopharmaceutical);
        let fraction = d.radionuclide_positron_fraction;
        self.positive("RadionuclidePositronFraction", f64::from(fraction));
        let dose = d.radionuclide_total_dose;
        self.positive_of("InjectedRadioactivity", f64::from(dose), 8);
        if dose > 0.0 {
            self.word("InjectedRadioactivityUnits", "MBq");
        }
        self.positive("InjectedVolume", f64::from(d.injected_volume));
        self.positive("RadionuclideHalfLife", f64::from(d.radionuclide_half_life));
        let factor = d.dose_calibration_factor;
        self.positive_of("DoseCalibrationFactor", f64::from(factor), 8);
        self.positive("IsotopeHalfLife", f64::from(d.ecat_isotope_halflife));
        self.positive("Dosage", f64::from(d.ecat_dosage));
        self.text("ConvolutionKernel", &d.convolution_kernel);
        self.text("Units", &d.units_pt);
        self.text("DecayCorrection", &d.decay_correction);
        self.text(
            "AttenuationCorrectionMethod",
            &d.attenuation_correction_method,
        );
        self.text("ReconstructionMethod", &d.reconstruction_method);
        self.reconstruction(&d.reconstruction_method);
        self.positive("ScatterFraction", f64::from(d.scatter_fraction));
        let volumes = usize::try_from(h.dim[4]).unwrap_or(0);
        let told = |of: &[f32]| of.first().is_some_and(|&v| v >= 0.0);
        if told(&times.decay) {
            self.of_volumes("DecayFactor", &times.decay, volumes, f64::from);
        } else if d.decay_factor > 0.0 {
            self.list("DecayFactor", &[f64::from(d.decay_factor)], true);
        }
        if volumes > 1 && told(&times.onset) {
            self.of_volumes("FrameTimesStart", &times.onset, volumes, f64::from);
        } else if d.decay_factor > 0.0 && h.dim[4] == 1 {
            self.list("FrameTimesStart", &[0.0], true);
        }
        let ms = |v: f32| f64::from(v) / 1000.0;
        if volumes > 0 && told(&times.duration) {
            // (A duration of 0: the repetition time stands for it.)
            let tr = d.tr;
            let of = |v: f32| ms(if nearly(v, 0.0) && tr > 0.0 { tr } else { v });
            self.of_volumes("FrameDuration", &times.duration, volumes, of);
        }
        let varies = times.reference.iter().take(volumes);
        let varies = varies.clone().any(|v| *v != times.reference[0]);
        if told(&times.reference) && volumes > 1 && times.reference.len() < volumes {
            // (The original compares with what the series before left behind.)
            self.notices.add(
                &defects::DCM_69,
                "an image of more volumes than its files tell of",
            );
        }
        if told(&times.reference) && volumes > 1 && varies {
            self.of_volumes("FrameReferenceTime", &times.reference, volumes, ms);
        }
        self.known("ReconFilterSize", f64::from(d.recon_filter_size));
        if d.modality == Modality::Pt && d.acquisition_time > 0.0 {
            let time = super::c_int(d.acquisition_time);
            let of = [time / 10000, time / 100 % 100, time % 100];
            self.word(
                "TimeZero",
                &format!("{:02}:{:02}:{:02}", of[0], of[1], of[2]),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Text {
        Text::from_c(s.as_bytes())
    }

    #[test]
    fn names_in_words() {
        for (name, words, corrected) in [
            ("OP-OSEM4i21s", WHOLE[2].1, WHOLE[2].1),
            (
                "OSEM3D 2i8s",
                "Ordered Subset Expectation Maximization",
                "Ordered Subset Expectation Maximization",
            ),
            ("VPFXS", PARTS[8][0].1, PARTS[8][1].1),
            ("VPFX", PARTS[8][0].1, PARTS[8][0].1),
            ("OSEM", PARTS[0][0].1, PARTS[0][0].1),
            ("", "", ""),
        ] {
            assert_eq!(method(&text(name), false), words, "{name}");
            assert_eq!(method(&text(name), true), corrected, "{name}");
        }
    }

    #[test]
    fn iterations_and_subsets() {
        for (name, theirs, all) in [
            ("PSF+TOF3i21s", [3, 21], [3, 21]),
            ("OP-OSEM4i34s", [4, 4], [4, 34]),
            ("OSEM3D-OP-PSFi10s16", [10, 16], [10, 16]),
            ("FBP", [0, 0], [0, 0]),
        ] {
            let name = text(name);
            let before = name.as_bytes().last() == Some(&b's');
            let found = [
                beside(&name, 'i', 33, before),
                beside(&name, 's', 32, before),
            ];
            assert_eq!(found, theirs);
            assert_eq!((*b"is").map(|l| all_beside(&name, l, before)), all);
        }
    }
}
