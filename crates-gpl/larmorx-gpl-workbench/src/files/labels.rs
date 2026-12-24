// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! A GIFTI file's label table (`GiftiLabelTable`): names and colours by key.

use std::collections::BTreeMap;
use std::io;

use super::xml_writer::XmlWriter;
use crate::log::Events;
use crate::qt::number::{number, to_f32, to_i32};
use crate::qt::qxml::Attributes;

/// The name of the label that means "no label".
const UNLABELED: &str = "???";

#[derive(Clone, Debug, PartialEq)]
struct Label {
    name: String,
    rgba: [f32; 4],
}

/// The labels, by key; key 0 is `???` unless the file says otherwise.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelTable(BTreeMap<i32, Label>);

impl Default for LabelTable {
    fn default() -> Self {
        let unlabeled = Label {
            name: UNLABELED.to_owned(),
            rgba: [0.0; 4],
        };
        LabelTable(BTreeMap::from([(0, unlabeled)]))
    }
}

impl LabelTable {
    fn key_of(&self, name: &str) -> Option<i32> {
        self.0.iter().find(|(_, l)| l.name == name).map(|(k, _)| *k)
    }

    /// The key of the label that means "no label" (`getUnassignedLabelKey`): a table without one
    /// gets it, under key 0 or the first free key.
    pub fn unassigned(&self) -> i32 {
        if let Some(key) = self.key_of(UNLABELED) {
            return key;
        }
        if !self.0.contains_key(&0) {
            return 0;
        }
        // `generateUnusedKey`
        let count = self.0.len() as i32;
        let last = self.0.last_key_value().map_or(0, |(k, _)| *k);
        if last > 0 && last < count {
            return last + 1;
        }
        (1..).find(|k| !self.0.contains_key(k)).unwrap_or(1)
    }

    /// `setLabel`: an existing key is overwritten; a new one is added (`addLabel`), under the key
    /// that already has its name, with a warning.
    fn set(&mut self, key: i32, label: Label, events: &mut Events) {
        if let Some(l) = self.0.get_mut(&key) {
            *l = label;
            return;
        }
        match self.key_of(&label.name) {
            Some(other) => {
                events.warning(format!(
                    "merging keys for label '{}' from key {key} to key {other}",
                    label.name
                ));
                self.0.insert(other, label);
            }
            None => {
                self.0.insert(key, label);
            }
        }
    }

    /// Writes the `LabelTable` element.
    pub fn write(&self, xml: &mut XmlWriter<'_>, events: &mut Events) -> io::Result<()> {
        xml.start_element("LabelTable", &[])?;
        for (key, l) in &self.0 {
            let colour = |k: usize| number(f64::from(l.rgba[k]));
            let attributes = [
                ("Key", key.to_string()),
                ("Red", colour(0)),
                ("Green", colour(1)),
                ("Blue", colour(2)),
                ("Alpha", colour(3)),
            ];
            xml.element_cdata("Label", &attributes, &l.name, events)?;
        }
        xml.end_element()
    }
}

/// The reader of a `LabelTable` element (`GiftiLabelTableSaxReader`).
#[derive(Debug, Default)]
pub struct LabelTableReader {
    depth: usize,
    key: i32,
    rgba: [f32; 4],
    text: String,
    have_unlabeled: bool,
}

impl LabelTableReader {
    /// A start tag inside the element (its own first).
    pub fn start(&mut self, name: &str, attributes: &Attributes) -> Result<(), String> {
        match self.depth {
            0 if name == "LabelTable" => {}
            0 => {
                return Err(format!(
                    "Root element is \"{name}\" but should be LabelTable"
                ));
            }
            1 if name == "Label" => {
                let mut key = attributes.value("Key");
                if key.is_empty() {
                    key = attributes.value("Index");
                }
                if key.is_empty() {
                    return Err("Tag Label is missing its Key".to_owned());
                }
                // texts that are no numbers count as 0
                self.key = to_i32(key).unwrap_or(0);
                self.rgba = [1.0; 4];
                for (c, n) in self.rgba.iter_mut().zip(["Red", "Green", "Blue", "Alpha"]) {
                    let v = attributes.value(n);
                    if !v.is_empty() {
                        *c = to_f32(v).unwrap_or(0.0);
                    }
                }
                for n in ["X", "Y", "Z"] {
                    if let Some(v) = attributes.get(n)
                        && to_f32(v).is_none()
                    {
                        return Err(format!(
                            "float required for XML attribute {n}, got '{v}' instead"
                        ));
                    }
                }
            }
            1 => {
                return Err(format!(
                    "Child of LabelTable is \"{name}\" but should be Label"
                ));
            }
            _ => {
                return Err(format!(
                    "Label has child \"{name}\" but should not have any child nodes"
                ));
            }
        }
        self.depth += 1;
        self.text.clear();
        Ok(())
    }

    /// An end tag inside the element.
    pub fn end(&mut self, into: &mut LabelTable, events: &mut Events) {
        if self.depth == 2 {
            let mut name = std::mem::take(&mut self.text);
            let unknown = name == "unknown" || name == "Unknown";
            if (unknown && self.rgba[3] == 0.0) || name == UNLABELED {
                if self.have_unlabeled {
                    events.warning(
                        "found multiple label elements that should be interpreted as unlabeled",
                    );
                } else if unknown {
                    name = UNLABELED.to_owned();
                }
                self.have_unlabeled = true;
            }
            let label = Label {
                name,
                rgba: self.rgba,
            };
            into.set(self.key, label, events);
        }
        self.depth = self.depth.saturating_sub(1);
        self.text.clear();
    }

    /// Character data inside the element.
    pub fn characters(&mut self, text: &str) {
        self.text.push_str(text);
    }
}
