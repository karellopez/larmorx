// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The files the commands read and write.

pub mod affine;
pub mod array;
pub mod base64;
pub mod binary;
pub(crate) mod extension;
pub mod gifti;
pub(crate) mod hierarchy;
pub mod istream;
pub mod labels;
pub mod metadata;
pub mod metric;
pub mod nifti;
pub mod output;
pub mod palette;
pub(crate) mod source;
pub mod structure;
pub mod surface;
pub mod volume;
pub mod xml_writer;
