// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Metric files (`MetricFile` over `GiftiTypeFile`): one value a vertex in each of their columns.

use std::path::Path;

use larmorx_core::defects::WB_10;

use super::array::{DataArray, LABEL, NORMAL, Values};
use super::gifti::GiftiFile;
use super::palette::Palette;
use super::structure::{PRIMARY, structure};
use crate::Error;
use crate::log::Events;
use crate::qt::number::to_i32;

/// A metric file: every array is one column of 32-bit floating point numbers.
#[derive(Clone, Debug)]
pub struct MetricFile {
    /// The GIFTI file.
    pub gifti: GiftiFile,
}

impl MetricFile {
    /// Reads a metric file. A single two-dimensional array becomes one column for each of its
    /// columns, called `#1`, `#2`, ...; the labels of a label file count as numbers.
    pub fn read(dir: &Path, name: &str, events: &mut Events) -> Result<MetricFile, Error> {
        let mut gifti = GiftiFile::read(dir, name, events)?;
        check_same_rows(&gifti.arrays, name)?;
        let count = gifti.arrays.len();
        let mut labels = false;
        let mut split = None;
        for a in &mut gifti.arrays {
            if a.f32().is_none() {
                labels |= a.intent == LABEL;
                a.convert_to_f32().map_err(Error::new)?;
            }
            if a.dims.len() == 1 || (a.dims.len() == 2 && a.dims[1] == 1) {
                continue;
            }
            if a.dims.len() != 2 {
                return Err(Error::data_file(
                    name,
                    &format!(
                        "Invalid number of dimensions in metric file: {}",
                        a.dims.len()
                    ),
                ));
            }
            if count != 1 {
                return Err(Error::data_file(
                    name,
                    "Two dimensional data arrays are not allowed in metric files with multiple \
                     data arrays",
                ));
            }
            split = Some(split_columns(a));
        }
        if let Some(arrays) = split {
            gifti = GiftiFile {
                metadata: std::mem::take(&mut gifti.metadata),
                arrays,
                ..GiftiFile::default()
            };
        }
        if labels {
            events.warning(format!(
                "Metric File: {name} contains data array with NIFTI_INTENT_LABEL !!!"
            ));
        }
        if let Some(rows) = gifti.arrays.iter().map(DataArray::rows).find(|&n| n < 0) {
            events.defect(&WB_10, format!("'{name}' has {rows} rows"));
            return Err(if events.fix() {
                Error::data_file(name, &format!("A data array has {rows} rows."))
            } else {
                Error::new("vector::_M_default_append")
            });
        }
        for a in &mut gifti.arrays {
            a.palette(events);
            if let (Some(p), Values::F32(v)) = (&mut a.palette, &a.values) {
                p.set_thresholds_from(v);
            }
        }
        Ok(MetricFile { gifti })
    }

    /// A metric file of these columns, without names, for a structure.
    pub fn from_columns(columns: Vec<Vec<f32>>, vertices: usize, structure: &str) -> MetricFile {
        let mut gifti = GiftiFile {
            arrays: columns
                .into_iter()
                .map(|v| DataArray::new(NORMAL, Values::F32(v), &[vertices as i64]))
                .collect(),
            ..GiftiFile::default()
        };
        gifti.metadata.set(PRIMARY, structure);
        MetricFile { gifti }
    }

    /// The number of vertices.
    pub fn vertices(&self) -> usize {
        self.gifti
            .arrays
            .first()
            .map_or(0, |a| a.rows().max(0) as usize)
    }

    /// The number of columns.
    pub fn columns(&self) -> usize {
        self.gifti.arrays.len()
    }

    /// The values of a column.
    pub fn column(&self, k: usize) -> &[f32] {
        self.gifti.arrays[k].f32().unwrap_or(&[])
    }

    /// The values of a column, taken out of the file.
    pub fn take_column(&mut self, k: usize) -> Vec<f32> {
        match &mut self.gifti.arrays[k].values {
            Values::F32(v) => std::mem::take(v),
            _ => Vec::new(),
        }
    }

    /// The name of a column.
    pub fn column_name(&self, k: usize) -> &str {
        self.gifti.arrays[k].name()
    }

    /// The palette of a column that was read.
    pub fn palette(&self, k: usize) -> Palette {
        self.gifti.arrays[k].palette.clone().unwrap_or_default()
    }

    /// Names a column.
    pub fn name_column(&mut self, k: usize, name: &str) {
        self.gifti.arrays[k].metadata.set("Name", name);
    }

    /// Names a column and gives it a palette.
    pub fn describe_column(&mut self, k: usize, name: &str, palette: Palette) {
        self.name_column(k, name);
        self.gifti.arrays[k].palette = Some(palette);
    }

    /// The structure the file is of.
    pub fn structure(&self) -> &'static str {
        structure(self.gifti.metadata.get(PRIMARY))
    }

    /// The column a user names: by its number from 1, when the text is a whole number, else by its
    /// name (`getMapIndexFromNameOrNumber`).
    pub fn column_index(&self, text: &str) -> Option<usize> {
        match to_i32(text) {
            Some(n) => usize::try_from(n)
                .ok()
                .and_then(|n| n.checked_sub(1))
                .filter(|&k| k < self.columns()),
            None => (0..self.columns()).find(|&k| self.column_name(k) == text),
        }
    }

    /// Writes the file.
    pub fn write(
        &mut self,
        dir: &Path,
        name: &str,
        threads: usize,
        events: &mut Events,
    ) -> Result<(), Error> {
        if !(name.ends_with(".func.gii") || name.ends_with(".shape.gii")) {
            events.warning(format!(
                "metric file '{name}' should be saved ending in .func.gii or .shape.gii, see \
                 wb_command -gifti-help"
            ));
        }
        self.gifti.write(dir, name, threads, events)
    }
}

/// `verifyDataArraysHaveSameNumberOfRows(0, 0)`.
fn check_same_rows(arrays: &[DataArray], name: &str) -> Result<(), Error> {
    let [first, rest @ ..] = arrays else {
        return Ok(());
    };
    if rest.is_empty() {
        return Ok(());
    }
    for (i, a) in rest.iter().enumerate() {
        if a.rows() != first.rows() {
            return Err(Error::data_file(
                name,
                &format!(
                    "All data arrays (columns) in the file must have the same number of rows.  The \
                     first array (column) contains {} rows.  Array {} contains {} rows.",
                    first.rows(),
                    i + 2,
                    a.rows()
                ),
            ));
        }
    }
    for (i, a) in arrays.iter().enumerate() {
        let n = a.dims.len();
        if n > 2 {
            return Err(Error::data_file(
                name,
                &format!(
                    "Data array {} contains {n} dimensions.  Two is the maximum allowed.",
                    i + 1
                ),
            ));
        }
        let second = a.dims.get(1).copied().filter(|&d| d != 1).unwrap_or(0);
        if second != 0 {
            // the message gives the number of dimensions where it means the second one
            return Err(Error::data_file(
                name,
                &format!(
                    "Data array {} second dimension is {n}.  Minimum allowed is 0.  Maximum \
                     allowed is 0",
                    i + 1
                ),
            ));
        }
    }
    Ok(())
}

/// The columns of a two-dimensional array as arrays of their own.
fn split_columns(a: &DataArray) -> Vec<DataArray> {
    let values = a.f32().unwrap_or(&[]);
    let columns = a.dims[1].max(0) as usize;
    (0..columns)
        .map(|j| {
            let column = values.iter().skip(j).step_by(columns).copied().collect();
            let mut out = DataArray::new(NORMAL, Values::F32(column), &[a.dims[0], 1]);
            out.metadata.set("Name", format!("#{}", j + 1));
            out
        })
        .collect()
}
