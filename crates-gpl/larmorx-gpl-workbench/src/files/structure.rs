// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The brain structures' names (`StructureEnum`).

/// The names a file's `AnatomicalStructurePrimary` may have.
const NAMES: &[&str] = &[
    "CortexLeft",
    "CortexRight",
    "Cerebellum",
    "AccumbensLeft",
    "AccumbensRight",
    "All",
    "AllGreyMatter",
    "AllWhiteMatter",
    "AmygdalaLeft",
    "AmygdalaRight",
    "BrainStem",
    "CaudateLeft",
    "CaudateRight",
    "CerebellarWhiteMatterLeft",
    "CerebellarWhiteMatterRight",
    "CerebellumLeft",
    "CerebellumRight",
    "CerebralWhiteMatterLeft",
    "CerebralWhiteMatterRight",
    "Cortex",
    "DiencephalonVentralLeft",
    "DiencephalonVentralRight",
    "HippocampusLeft",
    "HippocampusRight",
    "HippocampusDentateLeft",
    "HippocampusDentateRight",
    "Invalid",
    "Other",
    "OtherGreyMatter",
    "OtherWhiteMatter",
    "PallidumLeft",
    "PallidumRight",
    "PutamenLeft",
    "PutamenRight",
    "ThalamusLeft",
    "ThalamusRight",
];

/// The metadata entry that names a file's structure.
pub const PRIMARY: &str = "AnatomicalStructurePrimary";

/// The structure a text names, `Invalid` when it names none.
pub fn structure(name: &str) -> &'static str {
    NAMES
        .iter()
        .find(|n| **n == name)
        .copied()
        .unwrap_or("Invalid")
}
