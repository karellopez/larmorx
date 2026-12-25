// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! What a series shows, guessed from its sequence: the BIDS folder and the ending of the name
//! (`setBids`, `setBidsSiemens`, `setBidsPhilips`, `setBidsGE` of `nii_dicom_batch.cpp`). The guess
//! also tells which series `-i y` leaves out.

use std::path::Path;

use larmorx_core::defects::Notices;

use super::protocol;
use crate::code::{GE_POLARITY_UNFLIPPED, Manufacturer, Modality};
use crate::matrix::nearly;
use crate::message::{Messages, text};
use crate::text::{ROOM, Text};
use crate::{DicomHeader, Messages as Log};
use crate::{Prefs, tags};

/// A name's ending while it is put together.
#[derive(Debug)]
struct Guess {
    folder: &'static str,
    suffix: String,
    derived: bool,
    /// Which parts of the name the kind of image takes.
    echo: bool,
    multi_echo: bool,
    direction: bool,
    part: bool,
    run: bool,
}

impl Guess {
    fn new(d: &DicomHeader) -> Guess {
        Guess {
            folder: "",
            suffix: String::new(),
            derived: d.is_derived,
            echo: true,
            multi_echo: false,
            direction: false,
            part: false,
            run: true,
        }
    }

    fn is(&mut self, folder: &'static str, suffix: impl Into<String>) {
        self.folder = folder;
        self.suffix = suffix.into();
    }
}

fn letters(name: &Text) -> String {
    let kept = name.as_bytes().iter().filter(|b| b.is_ascii_alphanumeric());
    kept.map(|&b| char::from(b)).collect()
}

/// `p2` for twofold acceleration in the plane, `m3` for three slices at once.
fn acceleration(d: &DicomHeader, times: f64) -> String {
    let mut out = String::new();
    if d.accel_factor_pe > 1.0 {
        let factor = (times * f64::from(d.accel_factor_pe)).round();
        out += &format!("p{}", crate::csa::whole(factor));
    }
    if d.csa.multi_band_factor > 1 {
        out += &format!("m{}", d.csa.multi_band_factor);
    }
    out
}

fn echo(g: &Guess, d: &DicomHeader) -> String {
    let several = d.echo_num > 1 || g.multi_echo || (d.is_multi_echo && d.echo_num > 0);
    if g.echo && several {
        format!("_echo-{}", d.echo_num)
    } else {
        String::new()
    }
}

fn run(g: &Guess, d: &DicomHeader) -> String {
    if g.run {
        format!("_run-{}", d.series_num)
    } else {
        String::new()
    }
}

fn part(g: &Guess, parts: &[(bool, &str)]) -> String {
    let told = parts.iter().filter(|(has, _)| g.part && *has);
    told.map(|(_, name)| format!("_part-{name}")).collect()
}

fn ending(g: &Guess) -> String {
    if g.suffix.is_empty() {
        String::new()
    } else {
        format!("_{}", g.suffix)
    }
}

/// Keeps the guess in the header.
fn keep(d: &mut DicomHeader, g: &Guess, name: String) {
    d.csa.bids_data_type = Text::from(if g.derived { "derived" } else { g.folder });
    d.csa.bids_entity_suffix = Text::from(name.as_str());
}

fn siemens(d: &mut DicomHeader, files: usize, path: &Path, prefs: &Prefs, log: &mut Messages) {
    let mut p = protocol::Siemens::default();
    if d.csa.series_header_offset > 0 && d.csa.series_header_length > 0 {
        p = protocol::siemens(path, d, log);
    }
    if d.modality != Modality::Mr {
        return;
    }
    // Two inversion times: an MP2RAGE, unless the protocol says there is one inversion.
    let times = p
        .inversion_times
        .map(|t| t.map_or(f32::NAN, |t| (f64::from(t) / 1000.0) as f32));
    let mut two_inversions = p.inversions != 1 && times[0] > 0.0 && times[1] > 0.0;
    let mut g = Guess::new(d);
    g.part = d.has_phase;
    g.derived |= d.image_type.contains("DERIVED");
    let name = if d.sequence_name.len() < 2 {
        &d.pulse_sequence_name
    } else {
        &d.sequence_name
    };
    let details = if p.sequence_file.len() < 2 {
        name
    } else {
        &p.sequence_file
    };
    let has = |part: &str| details.contains(part);
    let one_of = |parts: &[&str]| parts.iter().any(|p| details.contains(p));
    let described = |part: &str| d.series_description.contains(part);
    let mut before = ""; // the acquisition label's start
    let mut reconstruction = "";
    if (d.xyz_dim[3] < 2 && files < 1) || d.is_localizer {
        g.is("discard", "localizer");
    } else if has("b1map") {
        g.is("fmap", "TB1TFL");
        before = if d.image_type.contains("FLIP ANGLE MAP") {
            "famp"
        } else {
            "anat"
        };
    } else if one_of(&["tfl", "mp2rage", "wip925"]) {
        g.is("anat", if two_inversions { "MP2RAGE" } else { "T1w" });
        if d.image_type.contains("T1 MAP") {
            g.suffix = "T1map".into();
            two_inversions = false;
        }
        if d.image_type.contains("_UNI") {
            g.suffix = "UNIT1".into();
            two_inversions = false;
            if d.image_comments.contains("DENOISED IMAGE") {
                reconstruction = "_rec-denoise";
            }
        }
        g.derived = false; // to Siemens a UNIT1 image is derived, not to BIDS
    } else if d.csa.num_dti > 0
        || one_of(&[
            "_diff",
            "resolve",
            "PtkSmsVB13ADwDualSpinEchoEpi",
            "ep2d_stejskal_386",
        ])
    {
        g.is("dwi", if described("_SBRef") { "sbref" } else { "dwi" });
        g.direction = true;
    } else if one_of(&["fairest", "_asl", "_pasl", "pcasl", "PCASL"]) {
        g.is("perf", if described("_m0") { "m0scan" } else { "asl" });
    } else if d.pulse_sequence_name.contains("spcR") {
        g.is("anat", "T2w");
    } else if has("tse_vfl") {
        let inverted = has("spcir") || d.sequence_name.contains("spcir");
        g.is("anat", if inverted { "FLAIR" } else { "T2w" });
    } else if has("tse") {
        g.echo = false; // a pair of T2w and PDw
        g.is("anat", "");
        if d.sequence_name.contains("tir") {
            g.suffix = "FLAIR".into();
        }
        if d.sequence_name.contains("tse2d") || d.pulse_sequence_name.contains("tse2d") {
            g.suffix = if d.te < 50.0 { "PDw" } else { "T2w" }.into();
        }
    } else if has("ep2d_ase") {
        g.suffix = "oef_ase".into(); // no folder yet in BIDS
    } else if has("ep2d_se") {
        g.is("fmap", "epi");
        g.direction = true;
    } else if has("gre_field_mapping") {
        (g.echo, g.run, g.part) = (false, false, false);
        g.is("fmap", if d.has_phase { "phasediff" } else { "" });
        if d.has_magnitude {
            g.suffix = format!("magnitude{}", d.echo_num);
        }
    } else if has("\\trufi")
        || ["fl3d1_ns", "fl2d1", "tfl2d1"]
            .iter()
            .any(|s| name.contains(s))
    {
        g.is("discard", "localizer");
    } else if name.contains("fl3d1r") {
        g.is("anat", "angio");
    } else if has("ep_seg_fid") {
        g.is("anat", "T2starw");
        g.part = true;
        for made in ["mIP", "SWI_Images"] {
            if described(made) {
                g.is("discard", made);
            }
        }
    } else if has("gre") {
        g.is("anat", "T2starw");
        if d.echo_num > 1 || p.contrasts > 1 {
            g.suffix = "MEGRE".into();
            g.multi_echo = true;
        }
        g.part = true;
    } else if one_of(&["AALScout", "haste"]) {
        g.is("discard", "localizer");
    } else if one_of(&["_bold", "pace", "ep2d_fid"]) || d.image_type.contains("FMRI") {
        g.is("func", "bold");
        g.direction = true;
        if d.protocol_name.as_bytes().starts_with(b"func_") && described("_SBRef") {
            g.suffix = "sbref".into();
        }
    } else if d.sequence_name.contains("*epse2d") {
        g.is("fmap", "epi");
        g.direction = true;
    }
    let mut acquisition = letters(name);
    if let Some(digit) = acquisition.find(|c: char| c.is_ascii_digit()) {
        acquisition.truncate(digit + 1);
    }
    let direction = match (d.phase_encoding_rc, d.csa.phase_encoding_direction_positive) {
        (b'C', 0) => "_dir-PA",
        (b'C', _) => "_dir-AP",
        (_, 0) => "_dir-LR",
        _ => "_dir-RL",
    };
    let inversion = match two_inversions {
        true if nearly(d.ti, times[1]) => "_inv-2",
        true => "_inv-1",
        false => "",
    };
    let whole = [
        format!("_acq-{before}{acquisition}{}", acceleration(d, 1.0)),
        reconstruction.into(),
        if g.direction { direction } else { "" }.into(),
        run(&g, d),
        echo(&g, d),
        inversion.into(),
        part(&g, &[(d.has_phase, "phase"), (d.has_magnitude, "mag")]),
        ending(&g),
    ]
    .concat();
    if prefs.verbose > 0 || g.folder.is_empty() {
        log.out(text![
            "::autoBids:Siemens CSAseqFname:'",
            details,
            "' pulseSeq:'",
            &d.pulse_sequence_name,
            "' seqName:'",
            &d.sequence_name,
            "'\n"
        ]);
    }
    keep(d, &g, whole);
}

fn philips(d: &mut DicomHeader, files: usize, prefs: &Prefs, log: &mut Messages) {
    if d.modality != Modality::Mr {
        return;
    }
    let (variant, scanning) = (&d.sequence_variant, &d.scanning_sequence);
    let steady = variant.contains("SK"); // segmented k-space
    let pulse = |s: &str| d.pulse_sequence_name.contains(s);
    let mut g = Guess::new(d);
    if (d.xyz_dim[3] < 4 && files < 4) || d.is_localizer {
        g.is("discard", "localizer");
    } else if variant.contains("MP") {
        g.is("anat", "T1w");
    } else if d.is_diffusion && steady && scanning.contains("SE") {
        g.is("dwi", "dwi");
    } else if d.image_type.contains("PERFUSION") {
        g.is("perf", "asl");
    } else if pulse("SEEPI") && !d.is_diffusion && steady && scanning.contains("SE") {
        g.run = false;
        g.is("fmap", "epi");
        log.warning(text![
            "Unable to estimate BIDS `_dir` for fmap epi as Philips DICOMs do not report phase encoding polarity\n"
        ]);
    } else if !d.is_diffusion && steady && scanning.contains("SE") {
        g.is("anat", if d.te < 40.0 { "PDw" } else { "T2w" });
    } else if steady && scanning.contains("IR") {
        g.is("anat", "FLAIR");
    } else if (d.raw_data_run_number >= 1 || pulse("FEEPI")) && steady && scanning.contains("GR") {
        g.is("func", "bold");
    } else if variant.contains("SS") && scanning.contains("GR") {
        g.is("anat", "T2starw");
        g.part = true;
    } else if d.is_real_phase_map_hz && variant.contains("SS") && scanning.contains("RM") {
        g.echo = false;
        g.is("fmap", if d.has_real { "fieldmap" } else { "magnitude" });
    } else if variant.contains("SP") && scanning.contains("GR") {
        log.warning(text![
            "Unable to distinguish Philips fieldmaps: phase difference, two phase/magnitude, direct fieldmapping."
        ]);
        g.echo = false;
        let kind = match d.echo_train_length > 1 {
            true if d.has_phase => "phase",
            true if d.has_imaginary => "imaginary",
            true if d.has_real => "real",
            _ => "magnitude",
        };
        g.is("fmap", format!("{kind}{}", d.echo_num));
        if d.has_phase && d.echo_train_length < 2 {
            g.suffix = "phasediff".into();
        }
    }
    let mut acquisition = [variant, scanning, &d.pulse_sequence_name]
        .map(letters)
        .concat();
    if d.trigger_delay_time > 1.0 {
        let delay = (d.trigger_delay_time as f32).round();
        acquisition += &format!("t{}", crate::csa::whole(f64::from(delay)));
    }
    let whole = [
        // (Philips' acceleration has decimals: 2.3 becomes p23.)
        format!("_acq-{acquisition}{}", acceleration(d, 10.0)),
        run(&g, d),
        echo(&g, d),
        part(&g, &[(d.has_phase, "phase"), (d.has_magnitude, "mag")]),
        ending(&g),
    ]
    .concat();
    if prefs.verbose > 0 {
        log.out(text![
            "::autoBids:Philips pulseSeq:'",
            &d.pulse_sequence_name,
            "' scanSeq:'",
            scanning,
            "' seqVariant:'",
            variant,
            "'\n"
        ]);
    }
    keep(d, &g, whole);
}

/// The sequence's name of the protocol joins the procedure step's description.
fn describe_ge(
    d: &mut DicomHeader,
    path: &Path,
    prefs: &Prefs,
    log: &mut Messages,
    notices: &mut Notices,
) {
    if d.modality != Modality::Mr {
        return;
    }
    if d.protocol_block_start_ge < 1 || d.protocol_block_length_ge < 19 {
        log.warning(text!["Missing GE protocol data block (0025,101B)\n"]);
        return;
    }
    if let Some(p) = protocol::ge(path, d, prefs, log, notices) {
        let sequence = p.sequence.as_bytes();
        let len = d.procedure_step_description.len();
        let room = (ROOM - 1).checked_sub(len).unwrap_or(usize::MAX);
        d.procedure_step_description
            .push(&sequence[..sequence.len().min(room)]);
    }
}

fn ge(
    d: &mut DicomHeader,
    files: usize,
    path: &Path,
    prefs: &Prefs,
    log: &mut Messages,
    notices: &mut Notices,
) {
    describe_ge(d, path, prefs, log, notices);
    let internal = &d.phase_encoding_direction_displayed_uih;
    let name = if internal.is_empty() {
        &d.pulse_sequence_name
    } else {
        internal
    };
    let has = |s: &str| name.contains(s);
    let scanning = |s: &str| d.scanning_sequence.contains(s);
    let step = |s: &str| d.procedure_step_description.contains(s);
    let described = |s: &str| d.series_description.contains(s);
    let research = scanning("EP\\RM"); // neither gradient nor spin echo is told
    let spin_echo_epi = scanning("EP\\SE") || (research && step("Spin Echo"));
    let gradient_echo_epi = scanning("EP\\GR") || (research && step("Gradient Echo"));
    let gradient_echo = gradient_echo_epi || has("GRE") || step("Gradient Echo");
    let mut g = Guess::new(d);
    let mut three_d = d.is_3d_acq;
    if (d.xyz_dim[3] < 2 && files < 4) || d.is_localizer {
        g.is("discard", "localizer");
    } else if described("3 Plane Loc") {
        g.is("discard", "localizer");
        g.echo = false;
    } else if d.is_real_phase_map_hz || has("B0map") || d.pulse_sequence_name.contains("3db0map") {
        (g.echo, g.run) = (false, false);
        let map = d.is_real_phase_map_hz;
        g.is("fmap", if map { "fieldmap" } else { "magnitude" });
    } else if d.is_multi_echo && !gradient_echo_epi && gradient_echo {
        g.is("anat", "T2starw");
        g.part = true;
    } else if *name == *"EFGRE3D" || (has("3dradial") && scanning("GR\\IR")) {
        g.is("anat", "T1w");
    } else if has("FSE") {
        let kind = match d.te < 40.0 {
            _ if scanning("IR") => "FLAIR",
            true => "PDw",
            false => "T2w",
        };
        g.is("anat", kind);
        g.echo = false;
    } else if *name == *"2DFAST" && described("STAR") {
        g.is("anat", "T2starw");
        g.part = true;
    } else if has("asl") {
        g.is("perf", "asl");
    } else if (spin_echo_epi && !d.is_diffusion) || (described("fieldmap") && has("EPI")) {
        g.is("fmap", "epi");
        g.direction = true;
    } else if has("LoopingStar") {
        three_d = true; // no slice times
        g.is("func", "bold");
    } else if gradient_echo_epi {
        g.is("func", "bold");
        g.direction = true;
    } else if has("EPI") && d.is_diffusion {
        g.is("dwi", "dwi");
        g.direction = true;
    } else if has("tof") {
        g.is("anat", "angio");
    }
    g.direction |= scanning("EP\\SE") || research;
    let unflipped = d.phase_encoding_ge == GE_POLARITY_UNFLIPPED;
    let direction = match (d.phase_encoding_rc, unflipped) {
        (b'C', true) => "_dir-AP",
        (b'C', false) => "_dir-PA",
        (_, true) => "_dir-LR",
        (_, false) => "_dir-RL",
    };
    let parts = [
        (d.has_imaginary, "imag"),
        (d.has_real, "real"),
        (d.has_phase, "phase"),
        (d.has_magnitude, "mag"),
    ];
    let whole = [
        format!("_acq-{}{}", letters(name), acceleration(d, 1.0)),
        if g.direction { direction } else { "" }.into(),
        run(&g, d),
        echo(&g, d),
        part(&g, &parts),
        ending(&g),
    ]
    .concat();
    if prefs.verbose > 0 || g.folder.is_empty() {
        log.out(text![
            "::autoBids:GE usedSeqName:'",
            name,
            "' seqName:'",
            &d.pulse_sequence_name,
            "' internalSeqName:'",
            internal,
            "' seriesDesc:'",
            prefs.told(tags::SERIES_DESCRIPTION, d.series_description.as_bytes()),
            "' scanSeq:'",
            &d.scanning_sequence,
            "' stepDesc:'",
            prefs.told(
                tags::PROCEDURE_STEP_DESCRIPTION,
                d.procedure_step_description.as_bytes(),
            ),
            "' bidsData:'",
            g.folder,
            "' bidsSuffix:'",
            whole.as_str(),
            "'\n"
        ]);
    }
    d.is_3d_acq = three_d;
    keep(d, &g, whole);
}

/// Guesses what the series of `files` files that `d` begins shows. Whether it is worth keeping:
/// neither a localizer nor computed from others.
pub(super) fn guess(
    d: &mut DicomHeader,
    path: &Path,
    files: usize,
    prefs: &Prefs,
    log: &mut Log,
    notices: &mut Notices,
) -> bool {
    let kind = match d.modality {
        Modality::Pt => "PET",
        Modality::Ct => "CT",
        _ => "",
    };
    if !kind.is_empty() {
        d.csa.bids_data_type = Text::from(kind);
        d.csa.bids_entity_suffix = Text::from(kind);
        return true;
    }
    if [
        Manufacturer::Siemens,
        Manufacturer::Philips,
        Manufacturer::Ge,
    ]
    .contains(&d.manufacturer)
    {
        d.csa.bids_data_type = Text::new();
        d.csa.bids_entity_suffix = Text::new();
    }
    match d.manufacturer {
        Manufacturer::Siemens => siemens(d, files, path, prefs, log),
        Manufacturer::Philips => philips(d, files, prefs, log),
        Manufacturer::Ge => ge(d, files, path, prefs, log, notices),
        _ => {}
    }
    let folder = &d.csa.bids_data_type;
    !folder.contains("discard") && !folder.contains("derived")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A factor of a damaged file beyond every whole number of 32 bits: x86's answer, as the original's
    /// (`mri_convert --createBIDS` gave another; found by the completeness table).
    #[test]
    fn a_factor_beyond_an_int() {
        let of = |factor| {
            let d = DicomHeader {
                accel_factor_pe: factor,
                ..DicomHeader::default()
            };
            acceleration(&d, 1.0)
        };
        assert_eq!([of(2.0), of(1e12), of(1.0)], ["p2", "p-2147483648", ""]);
    }
}
