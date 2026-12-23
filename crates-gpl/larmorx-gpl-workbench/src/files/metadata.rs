// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! A GIFTI file's metadata (`GiftiMetaData`): texts by name, in the names' order.

use std::collections::BTreeMap;
use std::io;

use super::xml_writer::XmlWriter;
use crate::log::Events;
use crate::qt::qxml::Attributes;

/// The metadata of a file or of one array. Names are compared by their UTF-16 units, as `QString`
/// compares them: the map's key keeps those.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetaData(BTreeMap<Vec<u16>, (String, String)>);

impl MetaData {
    /// The text called `name`, empty when there is none.
    pub fn get(&self, name: &str) -> &str {
        self.0
            .get(&name.encode_utf16().collect::<Vec<u16>>())
            .map_or("", |(_, v)| v)
    }

    /// The text called `name`, if there is one.
    pub fn find(&self, name: &str) -> Option<&str> {
        self.0
            .get(&name.encode_utf16().collect::<Vec<u16>>())
            .map(|(_, v)| v.as_str())
    }

    /// Sets a text.
    pub fn set(&mut self, name: &str, value: impl Into<String>) {
        self.0.insert(
            name.encode_utf16().collect(),
            (name.to_owned(), value.into()),
        );
    }

    /// Takes a text out.
    pub fn remove(&mut self, name: &str) {
        self.0.remove(&name.encode_utf16().collect::<Vec<u16>>());
    }

    /// Whether there is no text.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Writes the `MetaData` element (`writeAsXML`).
    pub fn write(&self, xml: &mut XmlWriter<'_>, events: &mut Events) -> io::Result<()> {
        xml.start_element("MetaData", &[])?;
        for (name, value) in self.0.values() {
            xml.start_element("MD", &[])?;
            xml.element_cdata("Name", &[], name, events)?;
            xml.element_cdata("Value", &[], value, events)?;
            xml.end_element()?;
        }
        xml.end_element()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    MetaData,
    Md,
    Name,
    Value,
}

/// The reader of a `MetaData` element (`GiftiMetaDataSaxReader`).
#[derive(Debug)]
pub struct MetaDataReader {
    state: State,
    stack: Vec<State>,
    name: String,
    value: String,
    text: String,
}

impl Default for MetaDataReader {
    fn default() -> Self {
        MetaDataReader {
            state: State::None,
            stack: vec![State::None],
            name: String::new(),
            value: String::new(),
            text: String::new(),
        }
    }
}

impl MetaDataReader {
    /// A start tag inside the element (its own first).
    pub fn start(&mut self, name: &str, _attributes: &Attributes) -> Result<(), String> {
        let next = match (self.state, name) {
            (State::None, "MetaData") => State::MetaData,
            (State::None, _) => {
                return Err(format!("Root element is \"{name}\" but should be MetaData"));
            }
            (State::MetaData, "MD") => State::Md,
            (State::MetaData, _) => {
                return Err(format!("Child of MetaData is \"{name}\" but should be MD"));
            }
            (State::Md, "Name") => State::Name,
            (State::Md, "Value") => State::Value,
            (State::Md, _) => {
                return Err(format!(
                    "Child of MD is \"{name}\" but should be one of \n   Name\n   Value"
                ));
            }
            (State::Name | State::Value, _) => {
                let parent = if self.state == State::Name {
                    "Name"
                } else {
                    "Value"
                };
                return Err(format!(
                    "{parent} has child \"{name}\" but should not have any child nodes"
                ));
            }
        };
        self.stack.push(self.state);
        self.state = next;
        self.text.clear();
        Ok(())
    }

    /// An end tag inside the element. An entry whose name or value is empty is left out.
    pub fn end(&mut self, into: &mut MetaData) {
        match self.state {
            State::None | State::MetaData => {}
            State::Md => {
                if !self.name.is_empty() && !self.value.is_empty() {
                    into.set(&self.name, std::mem::take(&mut self.value));
                    self.name.clear();
                }
            }
            State::Name => self.name = std::mem::take(&mut self.text),
            State::Value => self.value = std::mem::take(&mut self.text),
        }
        self.text.clear();
        self.state = self.stack.pop().unwrap_or(State::None);
    }

    /// Character data inside the element.
    pub fn characters(&mut self, text: &str) {
        self.text.push_str(text);
    }
}
