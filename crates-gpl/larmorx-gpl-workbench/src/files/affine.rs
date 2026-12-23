// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Affine matrices in text files (`AffineFile`): the "world" kind from millimetres to
//! millimetres, and FSL FLIRT's, which means something only beside its two volumes.

use std::path::Path;

use larmorx_core::defects::WB_16;

use super::istream::Scanner;
use super::nifti::Header;
use super::output;
use crate::Error;
use crate::log::Events;
use crate::maths::Matrix;

/// Three rows of four numbers; a fourth row, if there is one, should be 0 0 0 1.
fn read34(dir: &Path, name: &str, events: &mut Events) -> Result<Matrix, Error> {
    let path = dir.join(name);
    if name.is_empty() || std::fs::metadata(&path).is_err() {
        return Err(Error::new(format!("affine file '{name}' does not exist")));
    }
    let failed = || Error::new(format!("error while reading file '{name}'"));
    let text = match std::fs::File::open(&path) {
        Err(_) => {
            return Err(Error::new(format!(
                "error opening file '{name}' for reading"
            )));
        }
        // a folder opens and gives nothing
        Ok(_) if path.is_dir() => return Err(failed()),
        Ok(_) => std::fs::read(&path).map_err(|_| failed())?,
    };
    let mut s = Scanner::new(&text);
    let mut out = Matrix::IDENTITY;
    for row in &mut out.0[..3] {
        for v in row {
            *v = s.f32().ok_or_else(failed)?;
        }
    }
    if let Some(first) = s.f32() {
        let row = [Some(first), s.f32(), s.f32(), s.f32()];
        if row != [Some(0.0), Some(0.0), Some(0.0), Some(1.0)] {
            events.warning(format!(
                "fourth row of affine '{name}' is not equal to 0 0 0 1"
            ));
        }
    }
    Ok(out)
}

/// `readWorld`: a matrix from millimetres to millimetres.
pub fn read_world(dir: &Path, name: &str, events: &mut Events) -> Result<Matrix, Error> {
    read34(dir, name, events)
}

/// `writeWorld`: four rows of four numbers with ten decimals. The original removes what has the
/// name first, an empty folder as well (WB-16).
pub fn write_world(dir: &Path, name: &str, m: &Matrix, events: &mut Events) -> Result<(), Error> {
    let path = dir.join(name);
    let failed = || Error::new(format!("error opening file '{name}' for writing"));
    if name.is_empty() {
        return Err(failed());
    }
    if path.is_dir() {
        let is_empty = std::fs::read_dir(&path).is_ok_and(|mut d| d.next().is_none());
        if !is_empty {
            return Err(failed());
        }
        events.defect(&WB_16, format!("'{name}'"));
        if events.fix() || std::fs::remove_dir(&path).is_err() {
            return Err(failed());
        }
    }
    let mut text = String::new();
    for row in &m.0 {
        let row = row.map(|v| fixed(f64::from(v)));
        text.push_str(&row.join("  "));
        text.push('\n');
    }
    output::write(&path, |out| out.write_all(text.as_bytes())).map_err(|_| failed())
}

/// A number with ten decimals, as C++ writes it.
fn fixed(v: f64) -> String {
    if v.is_finite() {
        return format!("{v:.10}");
    }
    let sign = if v.is_sign_negative() { "-" } else { "" };
    format!("{sign}{}", if v.is_nan() { "nan" } else { "inf" })
}

/// `readFlirt`: FLIRT's matrix as a matrix from millimetres to millimetres, by its source and
/// target volumes.
pub fn read_flirt(
    dir: &Path,
    name: &str,
    source: &str,
    target: &str,
    events: &mut Events,
) -> Result<Matrix, Error> {
    let flirt = read34(dir, name, events)?;
    let mut spaces = |volume: &str| -> Result<(Matrix, Matrix), Error> {
        let (header, file) = Header::open(dir, volume, events)?;
        let sform = header.sform(events);
        let space = header.fsl_space(events);
        file.close(events);
        Ok((sform, space?))
    };
    let (source_sform, source_scale) = spaces(source)?;
    let (target_sform, target_scale) = spaces(target)?;
    Ok(target_sform
        .times(&target_scale.inverse())
        .times(&flirt)
        .times(&source_scale)
        .times(&source_sform.inverse()))
}
