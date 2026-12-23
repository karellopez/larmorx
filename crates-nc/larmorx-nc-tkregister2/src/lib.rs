// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! FreeSurfer 8.2.0's `tkregister2_cmdl`, bit for bit: the registration between two volumes, read,
//! computed from the volumes' headers or converted, and written in FreeSurfer's, FSL's, MNI's and
//! FreeView's forms. The official program is `tkregister2.cpp` built without its window
//! (`NO_GUI`), so it always computes, writes and ends (`--noedit` is its default).
//!
//! The program's own file (`tkregister2/tkregister2.cpp`) is "Copyright (C) 2002-2011, CorTechs
//! Labs, Inc. (La Jolla, CA) and The General Hospital Corporation (Boston, MA)", under the
//! FreeSurfer/CorTechs Software License Agreement (`LICENSE`): for non-commercial internal research
//! and educational purposes by not-for-profit entities, not for research sponsored by a
//! commercial entity. This product includes FreeSurfer developed by CorTechs Labs, Inc. and The
//! General Hospital Corporation. So its port is a program of its own (`larmorx-nc-tkregister2`):
//! it builds the FreeSurfer library crates of `crates-freesurfer/` (FreeSurfer's licence), as the
//! official program links `libutils`, and none of the FSL crates beside it
//! (`docs/freesurfer/third-party.md`, TP-10 and P-11).
//!
//! - [`options`]: the options, their messages, the checks, the texts of `--help`;
//! - [`register`]: the computation ([`register::run`], the program's entry point);
//! - [`write`]: the files it writes.
//!
//! The defects of the original (FS-1770 to FS-1789: `larmorx_core::defects`, the mechanisms in
//! `docs/findings/freesurfer-tkregister2.md`) are corrected by default, noted where they change the
//! result, and reproduced with `--upstream-defects reproduce`.
#![forbid(unsafe_code)]

pub mod options;
pub mod register;
pub mod write;

use larmorx_freesurfer_core::run::Program;

/// The program's name, as `bbregister` runs it.
pub const NAME: &str = "tkregister2_cmdl";

/// The agreement's text (`LICENSE`), which every copy carries (its 2(b)): `--license` prints it.
pub const LICENSE: &str = include_str!("../LICENSE");

/// The programs of this package. FreeSurfer installs the same program under two names
/// (`tkregister2` is a link to `tkregister2_cmdl`).
pub const PROGRAMS: &[Program] = &[
    Program {
        name: NAME,
        run: register::run,
    },
    Program {
        name: "tkregister2",
        run: register::run_tkregister2,
    },
];
