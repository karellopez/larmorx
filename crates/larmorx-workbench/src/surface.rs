// SPDX-License-Identifier: Apache-2.0
//! Surfaces: vertices, and the triangles between them.

use std::borrow::Cow;
use std::io::{self, Write};

use larmorx_core::defects;

use crate::gifti::{Array, Gifti, Given, POINTSET, Refusal, TRIANGLE, Values, Words, write};
use crate::labels::{Hierarchy, LabelTable};
use crate::metadata::{Metadata, PROVENANCE, STRUCTURE, structure};
use crate::report::Report;

/// A surface with everything its file says.
#[derive(Clone, Debug, Default)]
pub struct Surface {
    /// Millimetres.
    pub points: Vec<[f32; 3]>,
    /// Three vertices each, counted from 0.
    pub triangles: Vec<[i32; 3]>,
    /// The file's entries, the coordinates' and the triangles'.
    pub metadata: Metadata,
    pub points_metadata: Metadata,
    pub triangles_metadata: Metadata,
    pub labels: LabelTable,
    pub hierarchy: Option<Hierarchy>,
    /// The triangles stand first in the file.
    pub triangles_first: bool,
    /// The coordinates, the triangles were a text that says `BigEndian` (WB-04).
    pub big_text: [bool; 2],
}

/// Values three by three.
fn threes<T: bytemuck::Pod>(v: Vec<T>) -> Vec<[T; 3]> {
    v.as_chunks::<3>().0.to_vec()
}

impl Surface {
    /// The surface in a file.
    pub fn from_gifti(file: Gifti) -> Result<Surface, Refusal> {
        let refused = |why: String| Err(Refusal::File(why));
        let Ok([a, b]) = <[Array; 2]>::try_from(file.arrays) else {
            return refused("Number of data arrays MUST be two in a SurfaceFile.".to_owned());
        };
        let shaped = |a: &Array| a.dims.len() == 2 && a.dims[0] > 0 && a.dims[1] == 3;
        let coordinates =
            |a: &Array| a.intent == POINTSET && matches!(a.values, Values::Real(_)) && shaped(a);
        let topology =
            |a: &Array| a.intent == TRIANGLE && matches!(a.values, Values::Whole(_)) && shaped(a);
        let missing = |what: &str, kind: &str, intent: &str| {
            refused(format!(
                "Unable to find {what} data array which  contains data type {kind}, Intent {intent}, and two  dimensions with the second dimension set to three.{}",
                if what == "coordinate" { "  " } else { "" }
            ))
        };
        if !coordinates(&a) && !coordinates(&b) {
            return missing("coordinate", "FLOAT32", "POINTSET");
        }
        if !topology(&a) && !topology(&b) {
            return missing("topology", "INT32", "TRIANGLE");
        }
        let triangles_first = topology(&a);
        let (points, triangles) = if triangles_first { (b, a) } else { (a, b) };
        let big_text = [points.big_text, triangles.big_text];
        let (Values::Real(p), Values::Whole(t)) = (points.values, triangles.values) else {
            return refused("no coordinates".to_owned());
        };
        let out = Surface {
            points: threes(p),
            triangles: threes(t),
            metadata: file.metadata,
            points_metadata: points.metadata,
            triangles_metadata: triangles.metadata,
            labels: file.labels,
            hierarchy: file.hierarchy,
            triangles_first,
            big_text,
        };
        let n = out.points.len();
        for (k, t) in out.triangles.iter().enumerate() {
            if let Some(v) = t
                .iter()
                .find(|&&v| usize::try_from(v).map_or(true, |v| v >= n))
            {
                return refused(format!(
                    "Invalid vertex in triangle array: triangle {k}, vertex {v}"
                ));
            }
            if t[0] == t[1] || t[0] == t[2] || t[1] == t[2] {
                let v = if t[0] == t[1] || t[0] == t[2] {
                    t[0]
                } else {
                    t[1]
                };
                return refused(format!(
                    "Vertex used twice in one triangle: triangle {k}, vertex {v}"
                ));
            }
        }
        Ok(out)
    }

    /// Writes it as a file with these entries beside its own.
    pub fn write(
        &self,
        file: &mut dyn Write,
        provenance: &Metadata,
        report: &mut Report,
    ) -> io::Result<()> {
        let mut metadata = self.metadata.clone();
        metadata.remove(PROVENANCE);
        for (name, value) in provenance.iter() {
            metadata.set(name, value);
        }
        if self.big_text != [false; 2] {
            report.defect(
                &defects::WB_04,
                "a surface read from a text that says BigEndian was written",
            );
        }
        let says = self.big_text.map(|b| b && !report.fix());
        let points = Given {
            intent: POINTSET,
            dims: vec![self.points.len(), 3],
            values: Words::Real(self.points.as_flattened()),
            metadata: Cow::Borrowed(&self.points_metadata),
            matrix: true,
            says_big: says[0],
        };
        let triangles = Given {
            intent: TRIANGLE,
            dims: vec![self.triangles.len(), 3],
            values: Words::Whole(self.triangles.as_flattened()),
            metadata: Cow::Borrowed(&self.triangles_metadata),
            matrix: false,
            says_big: says[1],
        };
        let arrays = if self.triangles_first {
            [triangles, points]
        } else {
            [points, triangles]
        };
        write(
            file,
            &metadata,
            &self.labels,
            self.hierarchy.as_ref(),
            &arrays,
            report,
        )
    }

    /// The part of the brain, one of Workbench's words.
    pub fn structure(&self) -> &'static str {
        structure(self.points_metadata.get(STRUCTURE))
    }

    /// How its file was made, when the file says so.
    pub fn provenance(&self) -> Option<&str> {
        self.metadata.get(PROVENANCE)
    }
}
