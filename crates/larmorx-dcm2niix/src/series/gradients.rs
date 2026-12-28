// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! A diffusion series' b-values and gradient directions in the image's own axes, and which of its
//! volumes were computed from others (`nii_saveDTI`, `geCorrectBvecs`,
//! `siemensPhilipsCorrectBvecs`, `nii_dicom_batch.cpp`).

use larmorx_core::cfmt;

use super::Options;
use super::place::same_place;
use crate::code::{Manufacturer, ORIENT_TRANSVERSE, ORIENT_UNKNOWN};
use crate::csa::whole;
use crate::header::MAX_FRAMES;
use crate::matrix::{cross, dot, length, nearly, same, unit};
use crate::message::{F, G, Gs, Messages, text};
use crate::orient::MOSAIC_NEGATIVE_DETERMINANT;
use crate::{DicomHeader, Prefs, Volumes, tags};

/// The b-value and the direction of each volume of an image.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gradients {
    pub volumes: Vec<[f32; 4]>,
    /// A diffusion image that tells no gradient: every b-value is taken as 0.
    pub assumed: bool,
    /// Every weighted volume is a mean over directions: there are none to write.
    pub isotropic: bool,
    /// The directions come from a b-matrix, which does not tell their sign (`.mvec`).
    pub from_matrix: bool,
}

impl Gradients {
    fn line(&self, k: usize, separator: char) -> String {
        let values: Vec<String> = self
            .volumes
            .iter()
            .map(|v| cfmt::g(f64::from(v[k]), 6))
            .collect();
        let mut line = values.join(&separator.to_string());
        if self.assumed {
            line.push(separator);
        }
        line.push('\n');
        line
    }

    /// The text of the `.bval` file; the original separates by a blank where it writes a sidecar,
    /// else by a tabulator.
    pub fn bval(&self, separator: char) -> String {
        self.line(0, separator)
    }

    /// The text of the `.bvec` (or `.mvec`) file, where there is one.
    pub fn bvec(&self, separator: char) -> Option<String> {
        (!self.isotropic).then(|| (1..4).map(|k| self.line(k, separator)).collect())
    }
}

/// What a series' gradients say of its image.
#[derive(Clone, Debug, Default)]
pub(super) struct Found {
    pub gradients: Option<Gradients>,
    /// The empty tables the original writes before it looks at the gradients themselves.
    pub empty: Option<Gradients>,
    /// The volume that comes to each place, where computed ones stood among the measured.
    pub order: Option<Vec<usize>>,
    /// Computed volumes, now the last ones.
    pub computed: usize,
    /// No file of a diffusion series lies at the first one's place (it has none that is a number): the
    /// original looks at b-values it never set (DCM-130).
    pub unset: bool,
}

fn zero(v: &[f32; 4]) -> bool {
    v[1..].iter().all(|&x| nearly(x, 0.0))
}

/// A volume with a b-value and no direction: a mean or a diffusion coefficient.
fn undirected(v: &[f32; 4]) -> bool {
    !same(v[0], 0.0) && v[1..].iter().all(|&x| same(x, 0.0))
}

/// The gradients of the image of `volumes` volumes made of `files`; the first header takes their
/// number.
pub(super) fn find(
    files: &[usize],
    headers: &mut [DicomHeader],
    frames: &Volumes,
    volumes: i32,
    direction: i32,
    options: &Options,
    log: &mut Messages,
) -> Found {
    let mut out = Found::default();
    let verbose = options.prefs.verbose != 0;
    let first = &headers[files[0]];
    let maker = first.manufacturer;
    if first.patient_position[1].is_nan() {
        return out;
    }
    let told = first.csa.num_dti;
    if told > files.len() as i32 && told > MAX_FRAMES as i32 {
        log.error(text!["nii_saveDTI unable to save vectors.\n"]);
        return out;
    }
    let derived = first.is_derived;
    let least = if maker == Manufacturer::Siemens {
        50.0
    } else {
        6.0
    };
    let of_frame = |i: usize| frames.directions.get(i).copied().unwrap_or([0.0; 4]);
    let unweighted = |&i: &usize| same(headers[i].csa.dti_v[0], 0.0);
    if first.is_diffusion
        && !derived
        && told < 2
        && (files.len() < 2 || files.iter().all(unweighted))
        && !(told == 1 && of_frame(0)[0] > least)
    {
        if verbose {
            log.out(text![
                "Diffusion image without gradients: assuming ",
                volumes,
                " volume B=0 series\n"
            ]);
        }
        out.gradients = Some(Gradients {
            volumes: vec![[0.0; 4]; usize::try_from(volumes).unwrap_or(0)],
            assumed: true,
            ..Gradients::default()
        });
        out.empty.clone_from(&out.gradients);
    }
    if told < 1 || (told < 2 && files.len() < 2) {
        return out;
    }
    let mut v: Vec<[f32; 4]>;
    if told > 1 {
        v = (0..told as usize).map(of_frame).collect();
    } else {
        let mosaic = first.csa.mosaic_slices > 1;
        let of_volume = files.iter().map(|&i| &headers[i]);
        let of_volume = of_volume.filter(|d| mosaic || same_place(first, d));
        v = of_volume.map(|d| d.csa.dti_v).collect();
        headers[files[0]].csa.num_dti = v.len() as i32;
    }
    if v.is_empty() {
        out.unset = true;
        return out;
    }
    let varies = v.iter().any(|x| x[0] != v[0][0])
        || v.iter()
            .fold(v[0][0], |a, b| if b[0] < a { b[0] } else { a })
            > least
        || !zero(&v[0]);
    if !varies {
        if v.iter().all(|x| x[1..] == v[0][1..]) {
            return out;
        }
        if verbose {
            for x in &v {
                log.out(text!["bxyz ", Gs(x, " "), "\n"]);
            }
        }
        let mut found = false;
        for x in v.iter_mut().filter(|x| zero(x)) {
            x[0] = 0.0;
            found = true;
        }
        if !found {
            log.warning(text![
                "No bvec/bval files created. Only one B-value reported for all volumes: ",
                G(f64::from(v[0][0])),
                "\n"
            ]);
            return out;
        }
        log.warning(text![
            "Assuming volumes without gradients are actually B=0\n"
        ]);
    }
    let first = &headers[files[0]];
    let (mut min, mut at, mut max) = (v[0][0], 0, v[0][0]);
    for (i, x) in v.iter().enumerate() {
        if x[0] < min {
            (min, at) = (x[0], i);
        }
        if x[0] > max {
            max = x[0];
        }
    }
    if !derived {
        if min > 50.0 {
            log.warning(text![
                "This diffusion series does not have a B0 (reference) volume\n"
            ]);
        }
        if at > 0 {
            log.out(text![
                "Note: B0 not the first volume in the series (FSL eddy reference volume is ",
                at,
                ")\n"
            ]);
        }
    }
    // The original marks a computed volume by a b-value of one more than the greatest, and so, among
    // values too large for one more to change them, every volume of the greatest.
    let mark = max + 1.0;
    let part = |i: usize| 0.5 * i as f64 / v.len() as f64;
    let mut marked: Vec<bool> = v
        .iter()
        .enumerate()
        .map(|(i, x)| (f64::from(x[0]) + part(i)) as f32 >= mark)
        .collect();
    // Which volumes are computed.
    let mut computed = vec![false; v.len()];
    let mut undirected_ge = 0;
    for (x, computed) in v.iter_mut().zip(&mut computed) {
        if maker == Manufacturer::Ge && undirected(x) {
            undirected_ge += 1;
            if first.number_of_diffusion_direction_ge == 0 {
                *computed = true;
            } else {
                x[0] = 0.0; // a measured volume without weighting
            }
        }
        *computed |= maker == Manufacturer::Philips && undirected(x);
    }
    for (marked, computed) in marked.iter_mut().zip(&computed) {
        *marked |= computed;
    }
    let mut n = computed.iter().filter(|&&c| c).count();
    let isotropic = n == v.len() || undirected_ge == v.len();
    let acquired = v.len() - n;
    if n > 0 && acquired < 2 {
        log.out(if n == 1 {
            text![
                "Note: this appears to be a b=0+trace DWI; ADC/trace removal has been disabled.\n"
            ]
        } else {
            text!["Warning: Isotropic DWI series, all bvecs are zero (issue 405)\n"]
        });
        n = 0;
    } else if n > 0 {
        log.out(text![
            "Note: ",
            n,
            " volumes appear to be ADC or trace images that will be removed to allow processing\n"
        ]);
    }
    let mut order: Vec<usize> = (0..v.len()).collect();
    if n > 0 {
        // The measured volumes come first; what stands behind them is told below by exchange.
        let measured = (0..v.len()).filter(|&i| !marked[i]);
        for (to, from) in order.iter_mut().zip(measured) {
            *to = from;
        }
    }
    let sorted: Vec<[f32; 4]> = order[..v.len() - n].iter().map(|&i| v[i]).collect();
    if order.windows(2).any(|w| w[1] <= w[0]) {
        log.out(text!["DTI volumes re-ordered by ascending b-value\n"]);
        out.order = Some(order);
    }
    out.computed = n;
    let mut v = sorted;
    let d = &mut headers[files[0]];
    d.csa.num_dti = v.len() as i32;
    turn_ge(d, direction, &mut v, &options.prefs, log);
    turn_others(d, direction, &mut v, verbose, log);
    if d.csa.num_dti < 1 {
        out.order = None;
        return out;
    }
    let turn = |x: &mut f32| {
        if x.abs() > f32::EPSILON {
            *x = -*x;
        }
    };
    if !options.turn_rows {
        // The rows run the other way, and with them the image's handedness.
        for x in &mut v {
            turn(&mut x[2]);
            turn(&mut x[1]);
        }
    }
    if options.prefs.freesurfer {
        for (i, x) in v.iter_mut().enumerate() {
            let before = *x;
            let how = if direction < 0 {
                x[1] = -x[1];
                turn(&mut x[3]);
                "sliceDir < 0"
            } else if direction == MOSAIC_NEGATIVE_DETERMINANT {
                x[1..].iter_mut().for_each(turn);
                "abs(sliceDir) == kSliceOrientMosaicNegativeDeterminant"
            } else {
                turn(&mut x[1]);
                "abs(sliceDir) != kSliceOrientMosaicNegativeDeterminant"
            };
            if options.tell_gradients && i < 6 {
                let whole = direction == MOSAIC_NEGATIVE_DETERMINANT;
                for k in 1..4 {
                    // (The first of a series whose slices run back is turned though it is 0.)
                    if x[k].to_bits() != before[k].to_bits() {
                        let column = if whole { "j".to_owned() } else { k.to_string() };
                        log.out(text![
                            "nii_saveDTI() (BVECS_DEBUG) (mgh adj. ",
                            how,
                            ") flip bvecs sign column ",
                            column,
                            ": ",
                            F(before[k].into()),
                            " => ",
                            F(x[k].into()),
                            "\n"
                        ]);
                    }
                }
            }
        }
    }
    if verbose {
        for (i, x) in v.iter().enumerate() {
            log.out(text![
                i,
                "\tB=\t",
                G(f64::from(x[0])),
                "\tVec=\t",
                Gs(&x[1..], "\t"),
                "\n"
            ]);
        }
    }
    out.gradients = Some(Gradients {
        volumes: v,
        assumed: false,
        isotropic,
        from_matrix: d.is_vector_from_bmatrix,
    });
    out
}

/// Head first, on the back.
fn usual_position(d: &DicomHeader) -> bool {
    let told = d.patient_orient.as_bytes();
    told.len() > 2 && told[..3].eq_ignore_ascii_case(b"HFS")
}

/// GE's and Canon's directions follow the read, phase and slice axes.
fn turn_ge(
    d: &mut DicomHeader,
    direction: i32,
    v: &mut [[f32; 4]],
    prefs: &Prefs,
    log: &mut Messages,
) {
    if ![Manufacturer::Ge, Manufacturer::Canon].contains(&d.manufacturer)
        || d.is_bvec_world_coordinates
    {
        return;
    }
    if !d.is_epi && d.csa.num_dti == 1 {
        d.csa.num_dti = 0;
    }
    if d.csa.num_dti < 1 {
        return;
    }
    if !usual_position(d) {
        log.warning(text![
            "Limited validation for non-HFS (Head first supine) GE DTI: confirm gradient vector transformation\n"
        ]);
    }
    let column = d.phase_encoding_rc == b'C';
    if !column && d.phase_encoding_rc != b'R' {
        log.warning(text![
            "Unable to determine DTI gradients, 0018,1312 should be either R or C"
        ]);
        return;
    }
    if direction.abs() != 3 {
        log.warning(text![
            "Limited validation for non-Axial DTI: confirm gradient vector transformation.\n"
        ]);
    }
    let mut flip = match direction.abs() {
        1 => [1, 1, 0],
        2 => [0, 1, 1],
        3 => [0, 0, 1],
        _ => {
            log.out(text!["Impossible GE slice orientation!"]);
            [0, 0, 1]
        }
    };
    if direction < 0 {
        flip[2] = 1 - flip[2];
    }
    if prefs.verbose != 0 || !column {
        log.out(text![
            "Saving ",
            d.csa.num_dti,
            " DTI gradients. GE Reorienting ",
            prefs.told(tags::PROTOCOL_NAME, d.protocol_name.as_bytes()),
            " : please validate. isCol=",
            column,
            " sliceDir=",
            direction,
            " flp=",
            flip[0],
            " ",
            flip[1],
            " ",
            flip[2],
            "\n"
        ]);
        if !column {
            log.warning(text!["Reorienting for ROW phase-encoding untested.\n"]);
        }
    }
    let mut told = false;
    for x in v.iter_mut() {
        let size = length([x[1], x[2], x[3]]);
        if x[0] <= f32::EPSILON || size <= f32::EPSILON {
            x[1..].fill(0.0);
            continue;
        }
        if f64::from(size) > 0.03 && f64::from(size) < 0.97 {
            // The largest b-value of the series, the direction's length telling the volume's own.
            let scaled = x[0] * (size * size);
            let b = if scaled > 0.0 && scaled < 5.0 {
                5.0
            } else {
                whole(f64::from((scaled + 2.5) / 5.0)).wrapping_mul(5) as f32
            };
            let scale = if b == 0.0 { 0.0 } else { (x[0] / b).sqrt() };
            if !told {
                log.out(text![
                    "GE BVal scaling (e.g. ",
                    G(f64::from(x[0])),
                    " -> ",
                    G(f64::from(b)),
                    " s/mm^2)\n"
                ]);
                told = true;
            }
            x[0] = b;
            x[1..].iter_mut().for_each(|x| *x *= scale);
        }
        if !column {
            (x[1], x[2]) = (x[2], -x[1]);
        }
        for (x, flip) in x[1..].iter_mut().zip(flip) {
            if flip == 1 {
                *x = -*x;
            }
        }
        x[2] = -x[2];
    }
    for x in v.iter_mut().flat_map(|x| &mut x[1..]) {
        *x = -*x;
        if same(*x, 0.0) {
            *x = 0.0;
        }
    }
}

/// The other makers' directions are the scanner's.
fn turn_others(
    d: &DicomHeader,
    direction: i32,
    v: &mut [[f32; 4]],
    verbose: bool,
    log: &mut Messages,
) {
    let scanner = [
        Manufacturer::Mediso,
        Manufacturer::Bruker,
        Manufacturer::Toshiba,
        Manufacturer::Hitachi,
        Manufacturer::Uih,
        Manufacturer::Siemens,
        Manufacturer::Philips,
    ];
    if (!d.is_bvec_world_coordinates && !scanner.contains(&d.manufacturer)) || d.csa.num_dti < 1 {
        return;
    }
    let unsign = |x: &mut [f32; 4]| {
        for x in x {
            if *x == 0.0 {
                *x = 0.0;
            }
        }
    };
    if d.manufacturer == Manufacturer::Uih {
        for x in v {
            x[2] = -x[2];
            unsign(x);
        }
        return;
    }
    if !usual_position(d) {
        log.out(text![
            "Check bvecs: expected Patient Position (0018,5100) to be 'HFS' not '",
            &d.patient_orient,
            "'\n"
        ]);
    }
    let least = if d.manufacturer == Manufacturer::Siemens {
        50.0
    } else {
        6.0
    };
    let o = &d.orient;
    let (read, phase) = ([o[1], o[2], o[3]], [o[4], o[5], o[6]]);
    let axes = [read, phase, cross(read, phase)].map(unit);
    let mosaic = direction.abs() == MOSAIC_NEGATIVE_DETERMINANT;
    for (i, x) in v.iter_mut().enumerate() {
        let old = [x[1], x[2], x[3]];
        if x[0] <= f32::EPSILON || length(old) <= f32::EPSILON {
            if x[0] > least && !d.is_derived {
                log.warning(text![
                    "Volume ",
                    i,
                    " appears to be derived image ADC/Isotropic (non-zero b-value with zero vector length)\n"
                ]);
            }
            continue;
        }
        let new = unit(axes.map(|axis| dot(old, axis)));
        x[1..].copy_from_slice(&new);
        if !mosaic {
            x[2] = -x[2];
        }
        unsign(x);
    }
    let n = d.csa.num_dti;
    if d.is_vector_from_bmatrix {
        log.warning(text![
            "Saving ",
            n,
            " DTI gradients. Eddy users: B-matrix does not encode b-vector polarity (issue 265).\n"
        ]);
    } else if mosaic {
        log.warning(text![
            "Saving ",
            n,
            " DTI gradients. Validate vectors (matrix had a negative determinant).\n"
        ]);
    } else if d.slice_orient == ORIENT_TRANSVERSE || d.manufacturer != Manufacturer::Philips {
        if verbose {
            log.out(text!["Saving ", n, " DTI gradients. Validate vectors.\n"]);
        }
    } else if d.slice_orient == ORIENT_UNKNOWN {
        log.warning(text![
            "Saving ",
            n,
            " DTI gradients. Validate vectors (image slice orientation not reported, e.g. 2001,100B).\n"
        ]);
    }
    if d.manufacturer == Manufacturer::Bruker {
        log.warning(text!["Bruker DTI support experimental (issue 265).\n"]);
    }
}
