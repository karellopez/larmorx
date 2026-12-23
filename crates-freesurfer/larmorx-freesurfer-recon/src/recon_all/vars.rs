// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's settings while it runs: the script's variables by their own names, each a list of
//! words, so that a step reads like the script's line and the whole table can be compared with the
//! script's.

use std::collections::BTreeMap;

/// The variables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vars(BTreeMap<String, Vec<String>>);

impl Vars {
    /// `set name = (words)`.
    pub fn put(&mut self, name: &str, words: Vec<String>) {
        self.0.insert(name.to_owned(), words);
    }

    /// `set name = word`.
    pub fn one(&mut self, name: &str, word: impl Into<String>) {
        self.put(name, vec![word.into()]);
    }

    /// `set name = ()`.
    pub fn clear(&mut self, name: &str) {
        self.put(name, Vec::new());
    }

    /// `set name = 1` or `0`.
    pub fn switch(&mut self, name: &str, on: bool) {
        self.one(name, if on { "1" } else { "0" });
    }

    /// The same for several names.
    pub fn switches(&mut self, names: &[&str], on: bool) {
        for n in names {
            self.switch(n, on);
        }
    }

    /// `$?name`.
    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// `$name`'s words (`$#name` is their number). A name never set is a mistake of the port.
    pub fn words(&self, name: &str) -> &[String] {
        let w = self.0.get(name);
        debug_assert!(w.is_some(), "recon-all has no variable {name}");
        w.map_or(&[], Vec::as_slice)
    }

    /// `"$name"`: the words, a blank between them.
    pub fn text(&self, name: &str) -> String {
        self.words(name).join(" ")
    }

    /// `if($name)` for a switch: any other number than 0.
    pub fn on(&self, name: &str) -> bool {
        self.words(name)
            .first()
            .is_some_and(|w| w.parse::<i64>() != Ok(0) && !w.is_empty())
    }

    /// Whether one of the switches is on.
    pub fn any(&self, names: &[&str]) -> bool {
        names.iter().any(|n| self.on(n))
    }

    /// Every variable, in the names' order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Vec<String>)> {
        self.0.iter()
    }
}
