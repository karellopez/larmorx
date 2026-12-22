// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's labels and colour tables (`fs.labels`), a clean room of
//! `specs/freesurfer-io.md` part 9 (§65 to §74): text colour tables read and written ([`ctabtext`]),
//! tables of random colours, counts, lookups and merges ([`ctabops`]) and the tissue-type schemas
//! ([`schema`]), with the defects §74.4 indexes. The table itself is `fs.mri`'s
//! [`ColorTable`](crate::mri::ColorTable). FreeSurfer runs none of it on threads (§65).

pub mod ctabops;
pub mod ctabtext;
pub mod schema;

pub use ctabtext::TextTableReader;
