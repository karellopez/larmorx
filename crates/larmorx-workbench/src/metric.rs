// SPDX-License-Identifier: Apache-2.0
//! Metrics: values on a surface's vertices, a column for each map.

use std::borrow::Cow;
use std::io::{self, Write};

use crate::gifti::{Array, Gifti, Given, LABEL, NORMAL, Refusal, Values, Words, write};
use crate::labels::LabelTable;
use crate::metadata::{Metadata, NAME, PALETTE, PROVENANCE, STRUCTURE, structure};
use crate::palette::Palette;
use crate::report::Report;

/// A map: a value for each vertex.
#[derive(Clone, Debug, Default)]
pub struct Column {
    pub name: String,
    /// An empty name is written too.
    pub blank: bool,
    /// Its colour settings, when its file has them ([`Column::settings`]).
    pub palette: Option<Palette>,
    pub values: Vec<f32>,
}

impl Column {
    /// Its colour settings: those it came with, or the defaults with its values' range.
    pub fn settings(&self) -> Palette {
        self.palette
            .clone()
            .unwrap_or_else(|| Palette::of_values(&self.values))
    }
}

/// Columns of values on the vertices of a surface.
#[derive(Clone, Debug)]
pub struct Metric {
    /// The part of the brain, one of Workbench's words (`CortexLeft`, `Invalid`, ...).
    pub structure: &'static str,
    /// How many vertices, whatever the columns.
    pub vertices: usize,
    pub columns: Vec<Column>,
    /// How its file was made, when the file says so.
    pub provenance: Option<String>,
}

impl Metric {
    /// A metric without columns.
    pub fn new(structure: &'static str, vertices: usize) -> Metric {
        Metric {
            structure,
            vertices,
            columns: Vec::new(),
            provenance: None,
        }
    }

    /// The metric in a file; `name`: the file's, for messages.
    pub fn from_gifti(file: Gifti, name: &str, report: &mut Report) -> Result<Metric, Refusal> {
        let arrays = &file.arrays;
        let refused = |why: String| Err(Refusal::File(why));
        if let [one] = &arrays[..] {
            if !(1..=2).contains(&one.dims.len()) {
                return refused(format!(
                    "Invalid number of dimensions in metric file: {}",
                    one.dims.len()
                ));
            }
        } else {
            let rows = |a: &Array| a.dims.first().copied().unwrap_or(0);
            if let Some(i) = arrays.iter().position(|a| rows(a) != rows(&arrays[0])) {
                return refused(format!(
                    "All data arrays (columns) in the file must have the same number of rows.  The first array (column) contains {} rows.  Array {} contains {} rows.",
                    rows(&arrays[0]),
                    i + 1,
                    rows(&arrays[i])
                ));
            }
            for (i, a) in arrays.iter().enumerate() {
                let (k, n) = (i + 1, a.dims.len());
                if n > 2 {
                    return refused(format!(
                        "Data array {k} contains {n} dimensions.  Two is the maximum allowed."
                    ));
                }
                if n == 2 && a.dims[1] > 1 {
                    return refused(format!(
                        "Data array {k} second dimension is {n}.  Minimum allowed is 0.  Maximum allowed is 0"
                    ));
                }
            }
        }
        let mut out = Metric::new(structure(file.metadata.get(STRUCTURE)), 0);
        out.provenance = file.metadata.get(PROVENANCE).map(str::to_owned);
        out.vertices = arrays.first().map_or(0, |a| a.dims[0] as usize);
        let table = matches!(&arrays[..], [a] if a.dims.len() == 2 && a.dims[1] != 1);
        for mut a in file.arrays {
            if a.intent == LABEL {
                report.warn(format!(
                    "Metric File: {name} contains data array with {LABEL} !!!"
                ));
            }
            let values = match a.values {
                Values::Real(v) => v,
                Values::Whole(v) => v.into_iter().map(|x| x as f32).collect(),
                Values::Bytes(v) => v.into_iter().map(f32::from).collect(),
                Values::Other => {
                    return refused("its values are of a type that is not read".to_owned());
                }
            };
            if table {
                let n = a.dims[1] as usize;
                out.columns = (0..n)
                    .map(|c| Column {
                        name: format!("#{}", c + 1),
                        blank: false,
                        palette: None,
                        values: values[c.min(values.len())..]
                            .iter()
                            .step_by(n)
                            .copied()
                            .collect(),
                    })
                    .collect();
                continue;
            }
            out.columns.push(Column {
                name: a.metadata.remove(NAME).unwrap_or_default(),
                blank: false,
                palette: a
                    .metadata
                    .get(PALETTE)
                    .and_then(|p| Palette::read(p, report)),
                values,
            });
        }
        Ok(out)
    }

    /// Writes it as a file with these entries beside the structure's.
    pub fn write(
        &self,
        file: &mut dyn Write,
        provenance: &Metadata,
        report: &mut Report,
    ) -> io::Result<()> {
        let mut metadata = provenance.clone();
        metadata.set(STRUCTURE, self.structure);
        let arrays: Vec<Given> = self
            .columns
            .iter()
            .map(|c| {
                let mut entries = Metadata::default();
                if !c.name.is_empty() || c.blank {
                    entries.set(NAME, c.name.as_str());
                }
                if let Some(p) = &c.palette {
                    entries.set(PALETTE, p.text());
                }
                Given {
                    intent: NORMAL,
                    dims: vec![self.vertices],
                    values: Words::Real(&c.values),
                    metadata: Cow::Owned(entries),
                    matrix: false,
                    says_big: false,
                }
            })
            .collect();
        write(
            file,
            &metadata,
            &LabelTable::default(),
            None,
            &arrays,
            report,
        )
    }

    /// The column that a text means: a whole number is its number from 1, another text its name.
    pub fn column(&self, text: &str) -> Option<usize> {
        match crate::numbers::to_i32(text) {
            Some(n) => usize::try_from(n)
                .ok()?
                .checked_sub(1)
                .filter(|&c| c < self.columns.len()),
            None => self.columns.iter().position(|c| c.name == text),
        }
    }

    /// The first column's values, for a metric that is a region, a mask or areas.
    pub fn first(&self) -> Option<&[f32]> {
        self.columns.first().map(|c| c.values.as_slice())
    }
}
