// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! What the sidecar tells of a Siemens file's own protocol (0029,1020): the part of `nii_SaveBIDSX`
//! that `siemensCsaAscii` serves, `nii_dicom_batch.cpp`.

use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects;

use super::json::Json;
use crate::code::Modality;
use crate::message::text;
use crate::series::protocol::{self, Protocol};
use crate::{DicomHeader, NiftiHeader, Text};

/// Entries looked for of a list of the protocol.
const FREE: usize = 64;
/// Directions of a free diffusion scheme.
const DIRECTIONS: usize = 512;
/// Room of the sequence's own text.
const ROOM_WIP: usize = 65536;
/// Microseconds in a second, as the original multiplies.
const US: f64 = 1.0 / 1_000_000.0;

/// What the rest of the sidecar takes from the protocol.
#[derive(Debug, Default)]
pub(super) struct Told {
    pub phase_oversampling: f32,
    /// Ms.
    pub preparation: f32,
}

/// `name[0]`, `name[1]`, ...; the value of a missing one.
fn entries(p: Option<&Protocol>, name: &str, missing: f32) -> [f32; FREE] {
    let mut out = [missing; FREE];
    if let Some(p) = p.filter(|p| p.has(name)) {
        for (k, out) in out.iter_mut().enumerate() {
            *out = p.number(&format!("{name}{k}]")).unwrap_or(missing);
        }
    }
    out
}

/// The delays told without a gap, ms.
fn delays(of: &[f32]) -> &[f32] {
    let n = of.iter().take_while(|v| **v > 0.0).count();
    &of[..n]
}

fn seconds(v: f32) -> f64 {
    f64::from(v) * US
}

fn ms(v: f32) -> f64 {
    f64::from(v) / 1000.0
}

/// The values of the protocol's lists that a sequence fills as it likes.
struct Lists {
    /// `sWipMemBlock.adFree`.
    ad: [f32; FREE],
    /// `sWipMemBlock.alFree`.
    al: [f32; FREE],
    /// Inversion times, microseconds.
    ti: [f32; FREE],
}

/// What a perfusion sequence is.
#[derive(Default)]
struct Labelling {
    continuous: bool,
    pulsed: bool,
    /// Delays of one volume pair.
    delays: usize,
}

impl Json<'_> {
    fn us(&mut self, key: &str, v: f32) {
        self.known(key, seconds(v));
    }

    fn post_labelling(&mut self, key: &str, of: &[f32]) -> usize {
        let of: Vec<f64> = delays(of).iter().map(|&v| ms(v)).collect();
        if !of.is_empty() {
            self.list(key, &of, true);
        }
        of.len()
    }

    /// The perfusion sequences the original knows by the name of their file.
    fn labelling(&mut self, name: &Text, p: Option<&Protocol>, l: &Lists) -> Labelling {
        let mut out = Labelling::default();
        let number = |key: &str| p.and_then(|p| p.number(key));
        if name.contains("ep2d_asl") {
            // (Without a protocol the original's delays are 0.)
            let told = |key: &str| number(key).unwrap_or(if p.is_some() { f32::NAN } else { 0.0 });
            self.us("LabelingDuration", told("sAsl.ulLabelingDuration"));
            self.us("PostLabelingDelay", told("sAsl.sPostLabelingDelay[0]"));
        }
        let blocks = l.ad[3];
        let by_blocks = (0.92 * 20.0 * f64::from(blocks)) / 1000.0;
        if name.contains("ep2d_pcasl") {
            out.continuous = true;
            self.known("LabelingDistance", f64::from(l.ad[1]));
            self.us("PostLabelingDelay", l.ad[2]);
            self.known("NumRFBlocks", f64::from(blocks));
            self.known("LabelingDuration", by_blocks);
            self.us("RFGap", l.ad[4]);
            self.known("MeanGzx10", f64::from(l.ad[10]));
            self.known("PhiAdjust", f64::from(l.ad[11]));
        }
        if name.contains("tgse_pcasl") {
            out.continuous = true;
            self.us("LabelingDuration", l.ad[2]);
            self.us("RFGap", l.ad[4]);
            self.known("MeanGzx10", f64::from(l.ad[10]));
            self.us("T1", l.ad[12]);
            self.known("NumRFBlocks", f64::from(blocks));
            // The duration a second time, by the rule of the 2D sequence.
            if !blocks.is_nan() && !l.ad[2].is_nan() {
                self.notices.add(
                    &defects::DCM_68,
                    "LabelingDuration of a tgse_pcasl sequence",
                );
            }
            if self.notices.reproduce() || l.ad[2].is_nan() {
                self.known("LabelingDuration", by_blocks);
            }
        }
        for (file, kind) in [("ep2d_pasl", "PICORE"), ("tgse_pasl", "FAIR QII")] {
            if name.contains(file) {
                out.pulsed = true;
                self.word("PASLType", kind);
                self.us("BolusDuration", l.ti[0]);
                self.us("InversionTime", l.ti[2]);
            }
        }
        if name.contains("ep2d_fairest") {
            out.pulsed = true;
            self.word("PASLType", "FAIR");
            let thousandth = |v: f32| f64::from(v) * (1.0 / 1000.0);
            self.known("PostInversionDelay", thousandth(l.ad[2]));
            self.known("PostLabelingDelay", thousandth(l.ad[4]));
        }
        let mut oxford = false;
        if name.contains("to_ep2d_VEPCASL") {
            (oxford, out.continuous) = (true, true);
            self.us("InversionTime", l.ti[2]);
            self.us("BolusDuration", l.ti[0]);
            self.positive("LabelingPulseFlipAngle", f64::from(l.al[4]));
            self.positive("LabelingPulseDuration", f64::from(l.al[5]) / 1_000_000.0);
            self.positive("TagRFSeparation", f64::from(l.al[6]) / 1_000_000.0);
            self.known("LabelingPulseAverageGradient", f64::from(l.ad[0]));
            self.known("LabelingPulseMaximumGradient", f64::from(l.ad[1]));
            self.positive("TagDuration", ms(l.al[9]));
            self.positive("MaximumT1Opt", ms(l.al[10]));
            out.delays = self.post_labelling("PostLabelingDelay", &l.al[11..31]);
            for (k, v) in l.ad.iter().enumerate().take(11).skip(3) {
                self.known(&format!("sWipMemBlockAdFree{k}"), f64::from(*v));
            }
        }
        if name.contains("jw_tgse_VEPCASL") {
            (oxford, out.continuous) = (true, true);
            self.positive("TagRFFlipAngle", f64::from(l.al[6]));
            self.positive("TagRFDuration", f64::from(l.al[7]) / 1_000_000.0);
            self.positive("TagRFSeparation", f64::from(l.al[8]) / 1_000_000.0);
            self.positive("MaximumT1Opt", ms(l.al[9]));
            for (k, v) in l.al[10..14].iter().enumerate() {
                self.positive(&format!("Tag{k}"), ms(*v));
            }
            out.delays += self.post_labelling("InitialPostLabelDelay", &l.al[30..38]);
        }
        if oxford {
            // (The original prints memory it never set where the plane is not told.)
            let thickness = number("sRSatArray.asElm[1].dThickness").unwrap_or(0.0);
            self.number("TagPlaneDThickness", f64::from(thickness));
            if thickness > 0.0 {
                for (key, name) in [
                    ("TagPlaneUlShape", "ulShape"),
                    ("TagPlaneSPositionDTra", "sPosition.dTra"),
                    ("TagPlaneSNormalDTra", "sNormal.dTra"),
                ] {
                    let v = number(&format!("sRSatArray.asElm[1].{name}")).unwrap_or(0.0);
                    self.number(key, f64::from(v));
                }
            } else {
                self.notices.add(
                    &defects::DCM_69,
                    "a labelling plane that the protocol does not tell",
                );
                if self.notices.reproduce() {
                    for key in ["UlShape", "SPositionDTra", "SNormalDTra"] {
                        self.number(&format!("TagPlane{key}"), 0.0);
                    }
                }
            }
        }
        out
    }

    /// Lund's sequence of free waveforms.
    fn free_waveform(&mut self, p: Option<&Protocol>, l: &Lists) {
        for (name, list) in [("ad", &l.ad), ("al", &l.al)] {
            for (i, v) in list.iter().enumerate().filter(|(_, v)| !v.is_nan()) {
                self.number(&format!("FWF_{name}Free[{i}]"), f64::from(*v));
            }
        }
        let scheme = "sDiffusion.sFreeDiffusionData";
        let told = p.and_then(|p| p.whole(&format!("{scheme}.lDiffDirections")));
        let n = usize::try_from(told.unwrap_or(0)).unwrap_or(0);
        for (axis, name) in [("x", "dSag"), ("y", "dCor"), ("z", "dTra")] {
            let one = |i: usize| {
                let v = p.and_then(|p| p.number(&format!("{scheme}.asDiffDirVector[{i}].{name}")));
                let mut v = cfmt::f(f64::from(v.unwrap_or(0.0)), 4);
                v.truncate(9);
                v
            };
            let line: Vec<String> = (0..n.min(DIRECTIONS)).map(one).collect();
            self.raw(
                &format!("FWF_DVS{axis}"),
                format!("[ {} ]", line.join(", ")),
            );
        }
    }

    /// The part of the sidecar a Siemens protocol gives; `d` takes what later parts need of it.
    pub(super) fn siemens(&mut self, d: &mut DicomHeader, h: &NiftiHeader, path: &Path) -> Told {
        let protocol = protocol::siemens_text(path, d, self.log);
        let p = protocol.as_ref();
        let number = |key: &str| p.and_then(|p| p.number(key)).unwrap_or(0.0);
        let whole = |key: &str| p.and_then(|p| p.whole(key)).unwrap_or(0);
        let text = |key: &str| p.map(|p| p.text(key)).unwrap_or_default();
        let lines = whole("sKSpace.lPhaseEncodingLines");
        if d.phase_encoding_lines < 1 && lines > 0 {
            d.phase_encoding_lines = lines;
        }
        let echo = |i: u8| {
            p.and_then(|p| p.number(&format!("alTE[{i}]")))
                .unwrap_or(0.0)
        };
        if d.has_phase && echo(0) > 0.0 && echo(1) > 0.0 {
            self.positive("EchoTime1", f64::from(echo(0)) / 1_000_000.0);
            self.positive("EchoTime2", f64::from(echo(1)) / 1_000_000.0);
        }
        let averages = number("dAveragesDouble");
        if averages > 1.0 {
            self.positive("AveragesDouble", f64::from(averages));
        }
        let mosaic = d.csa.mosaic_slices > 1;
        if mosaic && whole("sSliceArray.ucImageNumb") > 0 && d.csa.protocol_slice_number_1 < 2 {
            self.log.warning(text![
                "Assuming mosaics saved in reverse order due to 'sSliceArray.ucImageNumb'\n"
            ]);
        }
        let name = text("tSequenceFileName");
        if ["asl", "ASL", "fairest", "fwf"]
            .iter()
            .any(|n| name.contains(n))
        {
            let older = p.is_some_and(|p| !p.has("sWipMemBlock.adFree["));
            let lists = Lists {
                ad: entries(
                    p,
                    ["sWipMemBlock.adFree[", "sWiPMemBlock.adFree["][usize::from(older)],
                    f32::NAN,
                ),
                al: entries(p, "sWipMemBlock.alFree[", 0.0),
                ti: entries(p, "alTI[", f32::NAN),
            };
            let labelling = self.labelling(&name, p, &lists);
            let of = [whole("sKSpace.uc2DInterpolation"), whole("lContrasts")];
            self.perfusion(d, h, &labelling, of);
            if name.contains("ep2d_diff_fwf") || name.contains("ep2d_diff_sms_fwf_simple") {
                self.free_waveform(p, &lists);
            }
        }
        let mut told = Told {
            phase_oversampling: number("sKSpace.dPhaseOversamplingForDialog"),
            preparation: 0.0,
        };
        // (Every sequence of continuous labelling but the last one.)
        if ["ep2d_pcasl", "tgse_pcasl", "to_ep2d_VEPCASL"]
            .iter()
            .any(|n| name.contains(n))
        {
            told.preparation = d.tr;
        }
        self.acquisition(d, p, &told);
        self.coils(d, p, &name);
        self.acceleration(d, p);
        told
    }

    fn perfusion(
        &mut self,
        d: &DicomHeader,
        h: &NiftiHeader,
        l: &Labelling,
        [interpolated, echoes]: [i32; 2],
    ) {
        for (is, kind) in [(l.continuous, "PCASL"), (l.pulsed, "PASL")] {
            if is {
                self.word("ArterialSpinLabelingType", kind);
            }
        }
        if !l.pulsed && !l.continuous {
            return;
        }
        if interpolated <= 0 {
            let size = [d.xyz_mm[1], d.xyz_mm[2], d.z_thick].map(f64::from);
            self.list("AcquisitionVoxelSize", &size, true);
        }
        // (`TotalAcquiredPairs` is counted by the original but never written.)
        let contrasts = (l.delays.max(1) as i32).wrapping_mul(echoes.max(1));
        let volumes = i32::from(h.dim[4]);
        let pairs = contrasts.wrapping_mul(2);
        let fits = |n: i32| pairs != 0 && n.wrapping_rem(pairs) == 0;
        if fits(volumes) {
        } else if fits(volumes - 1) {
            self.word("M0Type", "Included");
        } else {
            self.log.warning(text!["Unable to determine M0Type\n"]);
        }
    }

    fn acquisition(&mut self, d: &DicomHeader, p: Option<&Protocol>, told: &Told) {
        let number = |key: &str| p.and_then(|p| p.number(key)).unwrap_or(0.0);
        let whole = |key: &str| p.and_then(|p| p.whole(key)).unwrap_or(0);
        let mr = d.modality == Modality::Mr;
        let partial = whole("sKSpace.ucPhasePartialFourier");
        if partial > 0 && mr {
            let part = match partial {
                1 => 0.5,
                2 => 0.625,
                4 => 0.75,
                8 => 0.875,
                _ => 1.0,
            };
            self.number("PartialFourier", part);
        }
        if whole("sKSpace.uc2DInterpolation") > 0 {
            self.whole("Interpolation2D", 1);
        }
        self.count("BaseResolution", whole("sKSpace.lBaseResolution"));
        let offset = |axis: char| {
            let newer = number(&format!("sGRADSPEC.asGPAData[0].lOffset{axis}"));
            if newer == 0.0 {
                number(&format!("sGRADSPEC.lOffset{axis}"))
            } else {
                newer
            }
        };
        let mut shims = ['X', 'Y', 'Z'].map(offset).to_vec();
        if shims[0] != 0.0 {
            shims.extend((0..5).map(|i| number(&format!("sGRADSPEC.alShimCurrent[{i}]"))));
            let shims: Vec<f64> = shims.into_iter().map(f64::from).collect();
            self.list("ShimSetting", &shims, true);
        }
        if d.csa.num_dti > 0 {
            // 1 bipolar, 2 monopolar; an older key counts the other way round.
            let mut scheme = whole("sDiffusion.dsScheme");
            if scheme == 0 {
                scheme = whole("ucReadOutMode");
                if [1, 2].contains(&scheme) {
                    scheme = 3 - scheme;
                }
            }
            match scheme {
                1 => self.word("DiffusionScheme", "Bipolar"),
                2 => self.word("DiffusionScheme", "Monopolar"),
                _ => {}
            }
        }
        let delay = p.map_or(-0.001, |p| p.number("lDelayTimeInTR").unwrap_or(0.0));
        self.positive("DelayTime", f64::from(delay) / 1_000_000.0);
        if mr {
            let amplitude = number("sTXSPEC.asNucleusInfo[0].flReferenceAmplitude");
            self.positive("TxRefAmp", f64::from(amplitude));
            let resolution = number("sKSpace.dPhaseResolution");
            self.positive("PhaseResolution", f64::from(resolution));
        }
        self.positive("PhaseOversampling", f64::from(told.phase_oversampling));
        let spacing = whole("sFastImaging.lEchoSpacing");
        self.positive(
            "VendorReportedEchoSpacing",
            f64::from(spacing) / 1_000_000.0,
        );
    }

    fn coils(&mut self, d: &DicomHeader, p: Option<&Protocol>, sequence: &Text) {
        let text = |key: &str| p.map(|p| p.text(key)).unwrap_or_default();
        let whole = |key: &str| p.and_then(|p| p.whole(key)).unwrap_or(0);
        self.text("ReceiveCoilName", &text("sCoilElementID.tCoilID"));
        let elements = text("sCoilSelectMeas.sCoilStringForConversion");
        if d.modality == Modality::Mr {
            self.text("ReceiveCoilActiveElements", &elements);
        }
        if elements != d.coil_name {
            self.text("CoilString", &d.coil_name);
        }
        self.text("PulseSequenceDetails", sequence);
        let own = p.map(|p| p.text_of("sWipMemBlock.tFree", ROOM_WIP));
        self.text("WipMemBlock", &own.unwrap_or_default());
        if d.protocol_name.is_empty() {
            self.text("ProtocolName", &text("tProtocolName"));
        }
        self.count("RefLinesPE", whole("sPat.lRefLinesPE"));
        // (-1: not told.)
        match p.and_then(|p| p.whole("ucCoilCombineMode")) {
            Some(1) => self.word("CoilCombinationMethod", "Sum of Squares"),
            Some(2) => self.word("CoilCombinationMethod", "Adaptive Combine"),
            _ => {}
        }
        if p.and_then(|p| p.whole("sPrepPulses.ucMTC")) == Some(1) && d.mt_state < 0 {
            self.flag("MTState", true);
        }
        let mut consistency = text("sProtConsistencyInfo.tMeasuredBaselineString");
        if consistency.is_empty() {
            consistency = text("sProtConsistencyInfo.tBaselineString");
        }
        let version = whole("sProtConsistencyInfo.ulConvFromVersion");
        if consistency.is_empty() && version > 0 {
            consistency.push(version.to_string().as_bytes());
        }
        self.text("ConsistencyInfo", &consistency);
    }

    fn acceleration(&mut self, d: &mut DicomHeader, p: Option<&Protocol>) {
        let whole = |key: &str| p.and_then(|p| p.whole(key));
        let of_slab = whole("sPat.lAccelFact3D").unwrap_or(0);
        if of_slab > 0 {
            d.accel_factor_oop = of_slab as f32;
        }
        let in_plane = whole("sPat.lAccelFactPE").unwrap_or(0);
        let mode = whole("sPat.ucPATMode").unwrap_or(if p.is_some() { -1 } else { 0 });
        if in_plane > 0 {
            match mode {
                1 => self.word("MatrixCoilMode", "SENSE"),
                2 => self.word("MatrixCoilMode", "GRAPPA"),
                _ => {}
            }
            // (The original means to compare it with the files' own element, but does so after.)
            d.accel_factor_pe = in_plane as f32;
        }
        let total = p
            .and_then(|p| p.number("sPat.dTotalAccelFact"))
            .unwrap_or(0.0);
        if mode == 256 && total > d.accel_factor_pe * d.accel_factor_oop {
            d.compressed_sensing_factor = total;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_end_at_a_gap() {
        assert_eq!(delays(&[250.0, 0.0, 375.0]), [250.0]);
        assert_eq!(delays(&[f32::NAN, 1.0]), [0.0; 0]);
        assert_eq!(delays(&[1.0, 2.0]), [1.0, 2.0]);
    }
}
