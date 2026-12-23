// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's surfaces, a clean room of `specs/freesurfer-surfio.md` (its parts made ready for
//! clean rooms: §60, §73 to §79, §82, §83, §85, §86, §90, §92, §124.6, checked by the plan of §170).
//!
//! **A surface in memory** ([`Surface`]) is larmorx's own design, for the programs that move a
//! surface's vertices millions of times: the positions are three columns of numbers ([`Columns`]), the faces one flat
//! list, and what a program derives from them (the corners around a vertex, its neighbours) flat lists too, each made
//! when a program first asks for it ([`Mesh`]). Two surfaces of a hemisphere share one mesh. The numbering of the
//! vertices is the file's; a program that wants near vertices near in memory renumbers a mesh by a list and gives the
//! results back through it ([`mesh::Order`]).
//!
//! **Files.** [`read::mris_read`] reads a surface as FreeSurfer's `MRISread` does, its messages and corrections
//! included; [`read::read_contents`] stops after the file's own contents; [`read::counts`] gives the vertices, faces and
//! edges (an Euler number); [`write::mris_write`] writes it; [`positions`] reads positions alone. A file is read at once and its
//! numbers are turned in one pass. The formats read and written so far are the binary triangle and quadrangle files.
//!
//! Everything runs on a [`larmorx_fs_core::Process`], which holds a program's streams, environment and defects' mode.
#![forbid(unsafe_code)]

pub mod average;
pub mod columns;
pub mod distance;
mod lanes;
mod measure;
pub mod mesh;
mod moves;
pub mod names;
pub mod positions;
mod quadrangle;
pub mod read;
mod real;
pub mod rings;
mod settle;
pub mod shape;
mod space;
pub mod surface;
mod tags;
mod talairach;
mod threads;
mod triangle;
pub mod write;

pub use columns::Columns;
pub use mesh::Mesh;
pub use rings::Rings;
pub use shape::Shape;
pub use surface::{Hemisphere, Surface, kind};
