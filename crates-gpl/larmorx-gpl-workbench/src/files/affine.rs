// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Affine matrices in text files (`AffineFile`): the "world" kind from millimetres to
//! millimetres, and FSL FLIRT's, which means something only beside its two volumes.

use std::path::Path;

use super::istream::Scanner;
use super::nifti::Header;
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
