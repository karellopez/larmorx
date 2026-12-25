// SPDX-License-Identifier: Apache-2.0
//! The intensities `mris_autodet_gwstats` found (`specs/mris_autodet_gwstats.md` §7): what is white, gray and fluid in this volume.

use larmorx_core::cscan::sscanf_f64;
use larmorx_fs_core::files::path_of;

/// The five intensities that bound one surface's targets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Limits {
    pub inside_high: f64,
    pub border_high: f64,
    pub border_low: f64,
    pub outside_low: f64,
    pub outside_high: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Stats {
    pub white: Limits,
    pub pial: Limits,
    pub middle_gray: f64,
    pub white_mean: f64,
    pub gray_mean: f64,
}

/// The statistics in a file, each line a name and a number; `None` for a file that does not read or lacks one.
pub(crate) fn read(name: &[u8]) -> Option<Stats> {
    let text = std::fs::read(path_of(name)).ok()?;
    let number = |wanted: &str| {
        text.split(|&b| b == b'\n').find_map(|line| {
            let rest = line.strip_prefix(wanted.as_bytes())?;
            rest.first()
                .is_some_and(u8::is_ascii_whitespace)
                .then(|| sscanf_f64(rest))?
        })
    };
    let limits = |kind: &str| {
        let n = |what: &str| number(&format!("{kind}_{what}"));
        Some(Limits {
            inside_high: n("inside_hi")?,
            border_high: n("border_hi")?,
            border_low: n("border_low")?,
            outside_low: n("outside_low")?,
            outside_high: n("outside_hi")?,
        })
    };
    Some(Stats {
        white: limits("white")?,
        pial: limits("pial")?,
        middle_gray: number("MID_GRAY")?,
        white_mean: number("white_mean")?,
        gray_mean: number("gray_mean")?,
    })
}
