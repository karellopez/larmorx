// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's labels and colour tables (`fs.labels`), a clean room of
//! `specs/freesurfer-io.md` part 9 (§65 to §74): text colour tables read and written ([`ctabtext`]),
//! tables of random colours, counts, lookups and merges ([`ctabops`]) and the tissue-type schemas
//! ([`schema`]), with the defects §74.4 indexes; and of its parts 10 to 12 (§76 to §82, §85, §87): labels
//! read, written, made, copied and converted between coordinate systems ([`label`]), control points
//! ([`points`]), the annotation tables ([`annot`]) and point sets with their JSON files ([`pointset`]), with
//! the defects §82.4, §86.4 and §89.4 index. The colour table itself is `fs.mri`'s
//! [`ColorTable`](crate::mri::ColorTable). FreeSurfer runs none of it on threads (§65, §87).

pub mod annot;
pub mod ctabops;
pub mod ctabtext;
pub mod label;
pub(crate) mod lines;
pub mod points;
pub mod pointset;
pub mod schema;

pub use annot::{AnnotationEntry, AnnotationState};
pub use ctabtext::TextTableReader;
pub use label::{Label, LabelPoint, coords};
pub use points::ControlPoints;
pub use pointset::{Point, PointSet};
