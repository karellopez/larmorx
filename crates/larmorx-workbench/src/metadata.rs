// SPDX-License-Identifier: Apache-2.0
//! The entries of name and value that a file, an array or a map carries.

/// The structure's entry.
pub const STRUCTURE: &str = "AnatomicalStructurePrimary";
/// A column's name.
pub const NAME: &str = "Name";
/// A column's colour settings.
pub const PALETTE: &str = "PaletteColorMapping";
/// How a file was made.
pub const PROVENANCE: &str = "Provenance";

/// Entries in the order of their names (by UTF-16 code), each name once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata(Vec<(String, String)>);

impl Metadata {
    fn place(&self, name: &str) -> Result<usize, usize> {
        self.0
            .binary_search_by(|(n, _)| n.encode_utf16().cmp(name.encode_utf16()))
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.place(name).ok().map(|i| self.0[i].1.as_str())
    }

    /// Sets an entry; an empty name sets nothing.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        if name.is_empty() {
            return;
        }
        match self.place(&name) {
            Ok(i) => self.0[i].1 = value.into(),
            Err(i) => self.0.insert(i, (name, value.into())),
        }
    }

    pub fn remove(&mut self, name: &str) -> Option<String> {
        self.place(name).ok().map(|i| self.0.remove(i).1)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(n, v)| (n.as_str(), v.as_str()))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The structures Workbench knows (observed); another word is `Invalid`.
const STRUCTURES: &[&str] = &[
    "CortexLeft",
    "CortexRight",
    "Cerebellum",
    "Invalid",
    "All",
    "AllGreyMatter",
    "AllWhiteMatter",
    "AccumbensLeft",
    "AccumbensRight",
    "AmygdalaLeft",
    "AmygdalaRight",
    "BrainStem",
    "CaudateLeft",
    "CaudateRight",
    "CerebellumLeft",
    "CerebellumRight",
    "CerebellarWhiteMatterLeft",
    "CerebellarWhiteMatterRight",
    "CerebralWhiteMatterLeft",
    "CerebralWhiteMatterRight",
    "Cortex",
    "DiencephalonVentralLeft",
    "DiencephalonVentralRight",
    "HippocampusLeft",
    "HippocampusRight",
    "HippocampusDentateLeft",
    "HippocampusDentateRight",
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

/// `word` when it names a structure, else `Invalid`.
pub fn structure(word: Option<&str>) -> &'static str {
    STRUCTURES
        .iter()
        .find(|&&s| Some(s) == word)
        .copied()
        .unwrap_or("Invalid")
}
