// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's surfaces, a clean room of `specs/freesurfer-surfio.md` (its parts made ready for
//! clean rooms: files, §60, §73 to §79, §82, §83, §85, §86, §90, §92, §124.6, checked by the plan of §170; what a program
//! measures on a surface, §15 to §28, §38 to §43, §87, §88, §104.1, §152.2, checked by the plan of §171).
//!
//! **A surface in memory** ([`Surface`]) is larmorx's own design, for the programs that move a
//! surface's vertices millions of times: the positions are three columns of numbers ([`Columns`]), the faces one flat
//! list, and what a program derives from them (the corners around a vertex, its neighbours) flat lists too, each made
//! when a program first asks for it ([`Mesh`]). Two surfaces of a hemisphere share one mesh. The numbering of the
//! vertices is the file's; a program that wants near vertices near in memory renumbers a mesh by a list and gives the
//! results back through it ([`mesh::Order`]).
//!
//! **A surface being worked on** ([`Shape`]): positions as four floats a vertex, neighbours to three hops ([`Rings`]) with the
//! distances to them, normals, areas, and the steps the surface programs repeat: measure, average, scale, rotate, project onto a
//! sphere, keep and take back. [`read::read_shape`] gives a file's with everything FreeSurfer's reading computes.
//! [`average`] says how the averaging passes are made fast; [`Shape::arranged`] puts a whole shape into that order of vertices.
//!
//! **Files.** [`read::mris_read`] reads a surface as FreeSurfer's `MRISread` does, its messages and corrections
//! included; [`read::read_contents`] stops after the file's own contents; [`read::counts`] gives the vertices, faces and
//! edges (an Euler number); [`write::mris_write`] writes it; [`positions`] reads positions alone. A file is read at once and its
//! numbers are turned in one pass. The formats read and written: FreeSurfer's binary triangle and quadrangle files, GIFTI (through
//! `larmorx-io`), and VTK, text (`.asc`), `.geo`, `.tri`/`.ico` and STL files.
//!
//! **A surface spread over a sphere** ([`globe`]): the chosen neighbours of every vertex to seven rings, the energy of their distances and
//! of the folded faces, and its pull, sixteen vertices side by side. It is larmorx's own design for `mris_sphere`.
//!
//! **Beside these**: how a surface bends ([`fundamental`], over any neighbours; [`discrete`], as the polyhedron it is), a part of a surface from a
//! patch's file ([`patch`]), the face a point belongs to ([`face_table`]), the lines about its triangles ([`summary`]).
//!
//! Everything runs on a [`larmorx_fs_core::Process`], which holds a program's streams, environment and defects' mode.
#![forbid(unsafe_code)]

pub mod areas;
pub mod around;
pub mod average;
pub mod brain;
pub mod closeby;
pub mod columns;
pub mod crossing;
pub mod discrete;
pub mod distance;
mod drift;
pub mod energy;
pub mod face_table;
pub mod follow;
mod forms;
pub mod fundamental;
pub mod globe;
pub mod images;
pub mod lanes;
mod links;
pub mod map;
mod measure;
pub mod mesh;
mod moves;
pub mod names;
pub mod nearest;
pub mod patch;
pub mod patches;
pub mod positions;
mod quadrangle;
pub mod read;
mod real;
mod release;
pub mod rings;
pub mod sample;
mod settle;
pub mod shape;
mod space;
pub mod spacing;
pub mod summary;
pub mod surface;
mod tags;
mod talairach;
pub mod terms;
pub mod threads;
mod triangle;
pub mod values;
pub mod write;

pub use columns::Columns;
pub use forms::gifti::parts as gifti_parts;
pub use mesh::Mesh;
pub use rings::Rings;
pub use shape::Shape;
pub use surface::{Hemisphere, Surface, kind};
