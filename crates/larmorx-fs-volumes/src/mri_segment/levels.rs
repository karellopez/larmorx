// SPDX-License-Identifier: Apache-2.0
//! The thresholds of `mri_segment` and the labels they give (`specs/mri_segment.md` §2).

use std::io::Write;

use larmorx_core::defects::{
    FS_1216, FS_1217, FS_1218, FS_1221, FS_1222, FS_1223, FS_1225, FS_1231,
};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{narrow, widen};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::local::{self, Limits};
use super::options::{Labels, Options};
use super::{extents, failed, made};
use crate::input::{Reader, to_int};
use crate::text::floats;

/// The white matter's mean after `mri_normalize`.
const WHITE_MEAN: f32 = 110.0;
/// The value the statistics' counts reach on the grey matter's side.
const NOT_WHITE: i32 = 30;

/// The segmentation that FreeSurfer reads whatever `-seg` names.
const ASEG: &[u8] = b"aseg.presurf.mgz";

/// What the thresholds become.
pub(super) struct Levels {
    pub wm_low: f32,
    pub gray_hi: f32,
    /// The white matter's spread.
    pub slack: f32,
}

/// The statistics of the two tissues: means and deviations.
struct Statistics {
    white: [f32; 2],
    gray: [f32; 2],
}

/// The labels of the input's voxels and the thresholds.
pub(super) fn first(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    threads: usize,
) -> Result<(Mri, Levels), Stop> {
    let mask = match &o.mask {
        Some(mask) if extents(mask) != extents(m) => {
            p.note(&FS_1223, "an error (FreeSurfer reads outside the mask)");
            let what = b"the mask of -min-wm-mask has other dimensions than the input";
            return Err(failed(p, codes::BAD_PARM, what));
        }
        Some(mask) => {
            // (FS-1224, kept: the mask changes nothing)
            if mask.kind != types::UCHAR {
                let how = if p.mode().reproduce() {
                    "its labels read byte by byte"
                } else {
                    "not used"
                };
                p.note(&FS_1225, how);
            }
            // (FreeSurfer writes its labels into it: with bytes the same as into a new volume)
            (mask.kind != types::UCHAR && p.mode().reproduce()).then(|| mask.clone())
        }
        None => None,
    };
    match &o.labels {
        Some(labels) => by_segmentation(p, o, labels, m, threads),
        None => by_intensity(p, o, m, mask, threads),
    }
}

/// ` <name> <value>` as C++ prints a number.
fn number(p: &mut Process, name: &str, v: f32) {
    p.put_out(&floats(&format!("{name}%g\n"), &[v]));
}

fn limits(p: &mut Process, o: &Options, wm_low: f32, gray_hi: f32) {
    number(p, " wm_low ", wm_low);
    number(p, " wm_hi  ", o.wm_hi);
    number(p, " gray_low ", o.gray_low);
    number(p, " gray_hi  ", gray_hi);
}

/// The first labels, by intensity, and the undecided voxels' by their surroundings.
fn labelled(
    p: &mut Process,
    m: &mut Mri,
    [low, high, gray]: [f32; 3],
    window: i32,
    into: Option<Mri>,
    then: &str,
    threads: usize,
) -> Result<Mri, Stop> {
    let mut labels = match into {
        Some(mut labels) => {
            p.mri_intensity_segmentation(m, Dst::Given(&mut labels), low, high, gray)?;
            labels
        }
        None => {
            let out = p.mri_intensity_segmentation(m, Dst::New, low, high, gray)?;
            made(p, out)?
        }
    };
    p.put_out(then.as_bytes());
    let [low, high, gray] = [low, high, gray].map(|v| to_int(p, widen(v)));
    let limits = Limits {
        wm_low: low,
        wm_hi: high,
        gray_hi: gray,
    };
    let bytes = labels.kind == types::UCHAR;
    if !bytes || !local::relabel(p, m, &mut labels, limits, window, threads)? {
        p.mri_histo_segment(m, Dst::Given(&mut labels), low, high, gray, window, 3.0)?;
    }
    Ok(labels)
}

/// Without `-seg`.
fn by_intensity(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    mask: Option<Mri>,
    threads: usize,
) -> Result<(Mri, Levels), Stop> {
    // (`-mprage`'s own levels do not count as given)
    let given_low = o.wm_low.filter(|_| o.wm_low_given);
    let given_high = o.gray_hi.filter(|_| o.gray_hi_given);
    let mut wm_low = o.wm_low.unwrap_or(90.0);
    let mut gray_hi = o.gray_hi.unwrap_or(100.0);
    if o.statistics && given_low.is_none() {
        p.put_out(&floats(
            "Widening wm low from %g to %g\n",
            &[wm_low, wm_low - 10.0],
        ));
        wm_low -= 10.0;
    }
    if o.mprage {
        p.put_out(b"assuming input volume is MGH (Van der Kouwe) MP-RAGE\n");
    }
    p.put_out(format!("wm mean:  110\nwsize:    {}\n", o.window).as_bytes());
    number(p, "wm low:   ", wm_low);
    number(p, "wm hi:    ", o.wm_hi);
    number(p, "gray low: ", o.gray_low);
    number(p, "gray hi:  ", gray_hi);
    p.put_out(b"Doing initial trinary intensity segmentation \n");
    let then = "Using local statistics to label ambiguous voxels\n";
    let in_mask = mask.is_some();
    let mut labels = labelled(
        p,
        m,
        [wm_low, o.wm_hi, gray_hi],
        o.window,
        mask,
        then,
        threads,
    )?;
    let mut slack = 5.0;
    if o.statistics {
        p.put_out(b"Autodetecting stats\n");
        p.put_out(b"Computing class statistics for intensity windows...\n");
        let c = p.mri_compute_class_statistics(m, &mut labels, o.gray_low, WHITE_MEAN, threads)?;
        let s = Statistics {
            white: [c.white_mean, c.white_std],
            gray: [c.gray_mean, c.gray_std],
        };
        if ![s.white, s.gray].concat().iter().all(|v| v.is_finite()) {
            let what = b"class statistics not finite - check input volume!";
            return Err(failed(p, codes::BAD_PARM, what));
        }
        slack = s.white[1];
        number(p, " white_mean ", s.white[0]);
        number(p, " white_sigma ", s.white[1]);
        number(p, " gray_mean ", s.gray[0]);
        number(p, " gray_sigma ", s.gray[1]);
        if given_low.is_none() {
            wm_low = low_of(p, o, &s, false);
        }
        if given_high.is_none() {
            gray_hi = high_of(&s);
        }
        let low = "setting bottom of white matter range wm_low to %2.1f\n";
        p.put_out(&floats(low, &[wm_low]));
        let high = "setting top of gray matter range gray_hi to %2.1f\n";
        p.put_out(&floats(high, &[gray_hi]));
        limits(p, o, wm_low, gray_hi);
        if o.log {
            logged(o, &s, wm_low, gray_hi);
        }
        p.put_out(b"Redoing initial intensity segmentation...\n");
        // (into the mask again, when the first ones are there)
        let into = in_mask.then_some(labels);
        let then = "Recomputing local statistics to label ambiguous voxels...\n";
        let limits = [wm_low, o.wm_hi, gray_hi];
        labels = labelled(p, m, limits, o.window, into, then, threads)?;
    }
    limits(p, o, wm_low, gray_hi);
    let levels = Levels {
        wm_low,
        gray_hi,
        slack,
    };
    Ok((labels, levels))
}

/// The bottom of the white matter's range.
fn low_of(p: &mut Process, o: &Options, s: &Statistics, from_labels: bool) -> f32 {
    let ([white, _], [gray, spread]) = (s.white, s.gray);
    if !from_labels && spread.abs() < f32::EPSILON {
        return (white + gray) / 2.0;
    }
    if o.low_factor == 0.0 {
        return gray + spread;
    }
    // (FS-1232, kept: the two paths' formulas differ)
    p.put_out(&floats("using wm_low_factor = %2.1f\n", &[o.low_factor]));
    let f = widen(o.low_factor);
    let (white, gray) = (widen(white), widen(gray));
    narrow(if from_labels {
        f * gray + (1.0 - f) * white
    } else {
        (1.0 - f) * gray + f * white
    })
}

/// The top of the grey matter's range.
fn high_of(s: &Statistics) -> f32 {
    let high = s.gray[0] + 2.0 * s.gray[1];
    if high >= s.white[0] {
        s.white[0] - 1.0
    } else {
        high
    }
}

/// The statistics' file.
fn logged(o: &Options, s: &Statistics, wm_low: f32, gray_hi: f32) {
    let Ok(mut file) = std::fs::File::create(path_of(&o.log_file)) else {
        return;
    };
    let text = [
        floats("WM: %2.1f +- %2.1f\n", &s.white),
        floats("GM: %2.1f +- %2.1f\n", &s.gray),
        floats("setting bottom of white matter range to %2.1f\n", &[wm_low]),
        floats("setting top of gray matter range to %2.1f\n", &[gray_hi]),
    ];
    // (a full disk: FreeSurfer does not look either)
    let _ = file.write_all(&text.concat());
}

/// With `-seg`: the labels of a segmentation of the subcortical structures.
fn by_segmentation(
    p: &mut Process,
    o: &Options,
    of: &Labels,
    m: &mut Mri,
    threads: usize,
) -> Result<(Mri, Levels), Stop> {
    p.put_out(&[b"Reading ", &of.file[..], b"\n"].concat());
    let mut name = of.file.as_slice();
    if name != ASEG {
        if p.mode().reproduce() {
            p.note(&FS_1221, "aseg.presurf.mgz of the working folder");
            name = ASEG;
        } else {
            p.note(&FS_1221, "the file given");
        }
    }
    let mut aseg = Reader::default()
        .read_named(p, name)?
        .ok_or(Stop::Exit(1))?;
    if extents(&aseg) != extents(m) {
        p.note(
            &FS_1222,
            "an error (FreeSurfer reads outside the segmentation)",
        );
        let what = b"the segmentation of -seg has other dimensions than the input";
        return Err(failed(p, codes::BAD_PARM, what));
    }
    let relabelled = p.mri_reclassify_wm_ctx_nonpar(m, &mut aseg, NOT_WHITE, Dst::New, threads)?;
    let VolOut::New(mut relabelled) = relabelled else {
        return Err(Stop::Exit(1));
    };
    let (quantiles, dilations) = (of.quantiles, of.dilations);
    let labels = p.mri_classify_ambiguous_nonpar(
        m,
        &mut relabelled,
        Some(&mut aseg),
        quantiles,
        dilations,
        threads,
    )?;
    let Some(labels) = labels else {
        // (FS-574: a dilation less than once, noted by the library)
        if p.mode().reproduce() {
            return Err(Stop::Exit(139));
        }
        let what = b"-seg: the two dilations have to be at least 1";
        return Err(failed(p, codes::BAD_PARM, what));
    };
    let (_, found) = p.mri_compute_class_statistics_seg(m, &mut relabelled)?;
    if found.contains(&None) {
        p.note(
            &FS_1231,
            "an error (FreeSurfer goes on with memory contents)",
        );
        if p.mode().fix() {
            let what = b"-seg: no white matter is left of the segmentation";
            return Err(failed(p, codes::BAD_PARM, what));
        }
    }
    let [a, b, c, d] = found.map(|v| v.unwrap_or(0.0));
    let s = Statistics {
        white: [a, b],
        gray: [c, d],
    };
    let given_low = o.wm_low.filter(|_| o.wm_low_given);
    let given_high = o.gray_hi.filter(|_| o.gray_hi_given);
    let wm_low = given_low.unwrap_or_else(|| low_of(p, o, &s, true));
    let gray_hi = given_high.unwrap_or_else(|| high_of(&s));
    let low = "setting bottom of white matter range wm_low to %2.1f\n";
    p.put_out(&floats(low, &[wm_low]));
    let high = "setting top of gray matter range gray_hi to %2.1f\n";
    p.put_out(&floats(high, &[gray_hi]));
    limits(p, o, wm_low, gray_hi);
    let levels = Levels {
        wm_low,
        gray_hi,
        slack: s.white[1],
    };
    Ok((labels, levels))
}

/// FS-1216 to FS-1218: a plane or a line that FreeSurfer's arrays do not hold.
pub(super) fn check_plane(p: &mut Process, o: &Options) -> Result<(), Stop> {
    if p.mode().reproduce() {
        return Ok(());
    }
    let mut refuse = |defect, what: String| {
        p.note(defect, "an error");
        Err(failed(p, codes::BAD_PARM, what.as_bytes()))
    };
    let (length, window) = (o.length, o.plane);
    if length > 24.75 {
        let shown = String::from_utf8_lossy(&floats("%g", &[length])).into_owned();
        let what = "more than 200 positions along the normal (at most 24.75)";
        return refuse(&FS_1216, format!("-polvlen {shown}: {what}"));
    }
    if !(-16..=16).contains(&window) {
        let what =
            format!("-polvwsize {window}: the plane's window must be 0 or odd, from 1 to 15");
        return refuse(&FS_1218, what);
    }
    if window < 0 || window % 2 == 0 && window != 0 {
        let what =
            format!("-polvwsize {window}: the plane's window must be 0 or odd, from 1 to 15");
        return refuse(&FS_1217, what);
    }
    Ok(())
}
