// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_topo_fixer` (queue items 3.4-26 to 3.4-28, track D, from relay 74): FreeSurfer 8.2.0's
//! `mris_topo_fixer/mris_topo_fixer.cpp`, Ségonne's genetic topology correction of a cortical
//! surface's defects (recon-all runs it only when `mris_fix_topology` leaves a defect).
//!
//! - [`main`]: the program (`main`, `get_option`, the parameters' set-up), its entry point
//!   [`main::run`]. Part 1 (relay 74): the options and the checks before the defects are
//!   identified; the identification and the correction are "not ported yet" (parts 1 to 3 of the
//!   plan in track D's notes).
//! - [`fastloop`]: `FastLoop`, the loop finder (part 1).
//! - [`patchdisk`]: `PatchDisk`, the four disks that close a cut loop.
//! - [`classes`]: `Vertex`, `Face`, `Loop`, `Segment` and `globals.cpp`'s helpers.
//! - [`surface`]: the `Surface` class's construction, connectivity, Euler numbers, marks and
//!   smoothing (part 1); its patches and cuts come in part 2.
//! - [`cut`]: the `Surface` class's loop cut, its knitting and `CutPatch` (part 2).
//! - [`topology`]: `mris_topology.cpp`'s surface helpers: the duplicate, the Euler numbers, a
//!   defect's patch and its return, the topology rebuilt, the header, `SurfaceToMRIS` (part 2).

pub mod classes;
pub mod correct;
pub mod cut;
pub mod fastloop;
pub mod main;
pub mod patchdisk;
pub mod surface;
pub mod topology;
