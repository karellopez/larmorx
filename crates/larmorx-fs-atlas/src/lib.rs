// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `mri_ca_register` (the nonlinear registration of a volume to a Gaussian
//! classifier atlas), a **program-level clean room** of `specs/freesurfer-mri-ca-register.md`:
//! written from one specification of the whole program, with its own design built for speed, and
//! judged on its outputs against FreeSurfer's own measured spread (the spec's §6), not call by call
//! (`docs/porting-guide.md`, "Program-level clean rooms for the heavy programs").
//!
//! - [`cli`]: the command line (§2): options, messages, statuses;
//! - [`mgh`], [`gca`], [`morph`]: the files (§3): the input volumes and the mask, the atlas, the
//!   morph and the label intensities written;
//! - [`model`]: the atlas's model before the registration and the initial morph's labels (§4.2,
//!   §4.3);
//! - [`program`]: the program's run and its messages in order (§5).
//!
//! [`em`] is a second program of the same kind on the same atlas, `mri_em_register` (the affine
//! registration that comes before), written from `specs/freesurfer-mri-em-register.md`.
//! [`canorm`] is a third, `mri_ca_normalize` (the head's intensities evened between the two registrations),
//! [`ca`] a fourth, `mri_ca_label` (every voxel's structure after them), and [`cortex`] a fifth on the surface atlases,
//! `mris_ca_label` (every vertex's region).
//!
//! The defects of the spec's §8 are D13 switches ([`larmorx_core::defects`]).
#![forbid(unsafe_code)]
// The grids are walked by their indices as the spec states them (x, y, z; ranks; bins).
#![allow(clippy::needless_range_loop)]

mod barrier;
pub mod ca;
pub mod canorm;
mod careg;
pub mod cli;
pub mod cortex;
pub mod descent;
pub mod diag;
pub mod em;
pub mod gca;
pub mod help;
pub mod image;
pub mod invert;
pub mod label;
mod lanes;
mod likelihood;
pub mod mgh;
pub mod model;
pub mod morph;
pub mod names;
pub mod options;
pub mod prof;
pub mod program;
mod quick;
pub mod reg;
pub mod renorm;
pub mod smooth;
pub mod t2mask;
mod unfold;

pub use program::{RunOptions, Stage, run};

/// Runs `work` without telling `quiet`, a defect whose correction changes nothing the caller uses.
pub(crate) fn without<T>(
    p: &mut larmorx_fs_core::Process,
    quiet: &'static larmorx_core::defects::Defect,
    work: impl FnOnce(&mut larmorx_fs_core::Process) -> T,
) -> T {
    let before = p.take_notices().into_vec();
    let done = work(p);
    let new = p.take_notices().into_vec();
    for n in before
        .into_iter()
        .chain(new.into_iter().filter(|n| n.defect.id != quiet.id))
    {
        p.note(n.defect, n.detail);
    }
    done
}

/// The end of a program: what it wrote is on its way, then the defects met are told on standard error (each
/// once: what larmorx corrected, or what it reproduced). GLIBC-07, whose correction shows in a printed number's last
/// digit alone, is not told of every run: the programs' pages say it once.
pub(crate) fn told(p: &mut larmorx_fs_core::Process) {
    p.flush();
    let quiet = larmorx_core::defects::GLIBC_07.id;
    let notices = p.take_notices().into_vec();
    for n in notices.iter().filter(|n| n.defect.id != quiet) {
        p.put_err(format!("larmorx: {}\n", n.line()).as_bytes());
    }
}
