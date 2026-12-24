// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Caret's extension of a NIfTI volume, read (`CaretVolumeExtension`,
//! `CaretVolumeExtensionXMLReader`, `XmlUnexpectedElementSaxParser`): the file's metadata and, for
//! each map, its name, its type and its label table. An error ends the reading with a warning, and
//! what was read until then counts.

use std::collections::BTreeMap;

use super::hierarchy::{ENTRY, Hierarchy};
use super::labels::{LabelTable, LabelTableReader};
use super::metadata::{MetaData, MetaDataReader};
use super::palette::PaletteReader;
use crate::log::Events;
use crate::qt::codec::from_utf8;
use crate::qt::number::to_i32;
use crate::qt::qxml::{Attributes, Handler, parse_str};

/// Caret's code for its extension.
const CARET: i32 = 30;

/// The type of a map, as far as these commands ask.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MapType {
    #[default]
    Other,
    Label,
}

/// What an extension says of a map (`SubvolumeAttributes`).
#[derive(Debug, Default)]
struct MapInformation {
    name: String,
    kind: MapType,
    labels: Option<LabelTable>,
    metadata: MetaData,
}

/// An extension's content.
#[derive(Debug, Default)]
pub(crate) struct Extension {
    /// The metadata of the file.
    pub metadata: MetaData,
    maps: BTreeMap<i32, MapInformation>,
}

impl Extension {
    /// Reads the first of a file's extensions that is Caret's; without one it is empty.
    pub fn read(extensions: &[(i32, Vec<u8>)], events: &mut Events) -> Extension {
        let mut read = Extension::default();
        let Some((_, content)) = extensions.iter().find(|(code, _)| *code == CARET) else {
            return read;
        };
        let mut text = from_utf8(content);
        if let Some(end) = text.iter().position(|&c| c == 0) {
            text.truncate(end);
        }
        let mut reader = Reader {
            into: &mut read,
            events,
            stack: Vec::new(),
            texts: Vec::new(),
            map: 0,
            palette: None,
            labels: None,
            metadata: None,
            unexpected: None,
        };
        let result = parse_str(&String::from_utf16_lossy(&text), &mut reader);
        if let Err(message) = result {
            events.warning(format!("Failed to parse caret volume extension: {message}"));
        }
        read
    }

    /// The name of a map.
    pub fn name(&self, map: usize) -> String {
        self.map(map).map_or(String::new(), |m| m.name.clone())
    }

    fn map(&self, map: usize) -> Option<&MapInformation> {
        i32::try_from(map).ok().and_then(|map| self.maps.get(&map))
    }

    /// Whether the maps are of labels: the first one's type counts for all (`validateMembers`).
    pub fn is_label(&self) -> bool {
        self.map(0).is_some_and(|m| m.kind == MapType::Label)
    }

    /// The key of a map's label for "no label".
    pub fn unassigned(&self, map: usize) -> i32 {
        self.map(map)
            .and_then(|m| m.labels.as_ref())
            .map_or(0, LabelTable::unassigned)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Extension,
    Information,
    Name,
    Type,
    /// A comment or a date.
    Text,
    LabelTable,
    Links,
    Palette,
    MetaData,
    MapMetaData,
    Unexpected,
}

struct Reader<'a> {
    into: &'a mut Extension,
    events: &'a mut Events,
    stack: Vec<State>,
    texts: Vec<String>,
    /// The number of the map being read.
    map: i32,
    palette: Option<PaletteReader>,
    labels: Option<LabelTableReader>,
    metadata: Option<MetaDataReader>,
    unexpected: Option<Unexpected>,
}

impl Reader<'_> {
    fn information(&mut self) -> &mut MapInformation {
        self.into.maps.entry(self.map).or_default()
    }

    /// A child of the element that is open.
    fn child(
        &mut self,
        of: State,
        name: &str,
        attributes: &Attributes,
    ) -> Result<Option<State>, String> {
        Ok(Some(match (of, name) {
            (State::Extension | State::Information, "Comment") | (State::Extension, "Date") => {
                State::Text
            }
            (State::Extension, "VolumeInformation") => {
                self.map = match attributes.get("Index") {
                    None => 0,
                    Some(v) => to_i32(v).ok_or_else(|| {
                        format!("integer required for XML attribute Index, got '{v}' instead")
                    })?,
                };
                if self.map < 0 {
                    return Err("negative number encountered in VolumeInformation index".to_owned());
                }
                self.into.maps.insert(self.map, MapInformation::default());
                State::Information
            }
            (State::Extension | State::Information, "MetaData") => {
                let mut reader = MetaDataReader::default();
                reader.start(name, attributes)?;
                self.metadata = Some(reader);
                if of == State::Extension {
                    State::MetaData
                } else {
                    State::MapMetaData
                }
            }
            (State::Information, "GuiLabel") => State::Name,
            (State::Information, "VolumeType") => State::Type,
            (State::Information, "StudyMetaDataLinkSet") => State::Links,
            (State::Information, "LabelTable") => {
                self.information().labels = Some(LabelTable::default());
                let mut reader = LabelTableReader::default();
                reader.start(name, attributes)?;
                self.labels = Some(reader);
                State::LabelTable
            }
            (State::Information, "PaletteColorMapping") => {
                let mut reader = PaletteReader::default();
                reader.start(name, attributes)?;
                self.palette = Some(reader);
                State::Palette
            }
            _ => return Ok(None),
        }))
    }

    fn end_information(&mut self) {
        let map = self.information();
        if map.kind == MapType::Label
            && map.labels.is_some()
            && let Some(text) = map.metadata.find(ENTRY)
            && let Err(message) = Hierarchy::read(text)
        {
            self.events.warning(format!(
                "failed to parse hierarchy XML, discarding hierarchy: {message}"
            ));
        }
    }
}

impl Handler for Reader<'_> {
    fn start_element(&mut self, name: &str, attributes: &Attributes) -> Result<(), String> {
        let next = match self.stack.last().copied() {
            None if name == "CaretExtension" => Some(State::Extension),
            None => {
                return Err(format!(
                    "CaretVolumeExtension encountered unexpected root element: {name}"
                ));
            }
            Some(State::LabelTable) => {
                return match &mut self.labels {
                    Some(r) => r.start(name, attributes),
                    None => Ok(()),
                };
            }
            Some(State::Palette) => {
                return match &mut self.palette {
                    Some(r) => r.start(name, attributes),
                    None => Ok(()),
                };
            }
            Some(State::MetaData | State::MapMetaData) => {
                return match &mut self.metadata {
                    Some(r) => r.start(name, attributes),
                    None => Ok(()),
                };
            }
            Some(State::Links) => return Ok(()),
            Some(State::Unexpected) => {
                if let Some(u) = &mut self.unexpected {
                    u.start(name, attributes);
                }
                return Ok(());
            }
            Some(of) => self.child(of, name, attributes)?,
        };
        let next = next.unwrap_or_else(|| {
            let mut unexpected = Unexpected::default();
            unexpected.start(name, attributes);
            self.unexpected = Some(unexpected);
            State::Unexpected
        });
        self.stack.push(next);
        self.texts.push(String::new());
        Ok(())
    }

    fn end_element(&mut self, name: &str) -> Result<(), String> {
        let Some(state) = self.stack.last().copied() else {
            return Ok(());
        };
        let text = self.texts.last_mut().map(std::mem::take);
        let text = text.unwrap_or_default();
        let done = match state {
            State::Extension | State::Text => true,
            State::Information => {
                self.end_information();
                true
            }
            State::Name => {
                self.information().name = text;
                true
            }
            State::Type => {
                self.information().kind = if text == "Label" {
                    MapType::Label
                } else {
                    MapType::Other
                };
                true
            }
            State::LabelTable => {
                let (map, events) = (self.map, &mut *self.events);
                let into = self.into.maps.entry(map).or_default();
                if let (Some(r), Some(table)) = (&mut self.labels, &mut into.labels) {
                    r.end(table, events);
                }
                name == "LabelTable"
            }
            State::Links => name == "StudyMetaDataLinkSet",
            State::Palette => {
                if let Some(r) = &mut self.palette {
                    let result = r.end(name);
                    for w in r.warnings() {
                        self.events.warning(w);
                    }
                    result?;
                }
                name == "PaletteColorMapping"
            }
            State::MetaData | State::MapMetaData => {
                let into = if state == State::MetaData {
                    &mut self.into.metadata
                } else {
                    &mut self.into.maps.entry(self.map).or_default().metadata
                };
                if let Some(r) = &mut self.metadata {
                    r.end(into);
                }
                name == "MetaData"
            }
            State::Unexpected => {
                let ended = self.unexpected.as_mut().is_none_or(Unexpected::end);
                if ended && let Some(u) = self.unexpected.take() {
                    self.events.warning(format!(
                        "encountered XML warning in CaretVolumeExtension: Unexpected XML \
                         ignored:\n{}",
                        u.text
                    ));
                }
                ended
            }
        };
        if done {
            self.stack.pop();
            self.texts.pop();
        }
        Ok(())
    }

    fn characters(&mut self, text: &str) -> Result<(), String> {
        match self.stack.last() {
            Some(State::LabelTable) => {
                if let Some(r) = &mut self.labels {
                    r.characters(text);
                }
            }
            Some(State::Palette) => {
                if let Some(r) = &mut self.palette {
                    r.characters(text);
                }
            }
            Some(State::MetaData | State::MapMetaData) => {
                if let Some(r) = &mut self.metadata {
                    r.characters(text);
                }
            }
            Some(State::Unexpected) => {
                if let Some(u) = &mut self.unexpected {
                    u.characters(text, self.events);
                }
            }
            _ => {
                if let Some(t) = self.texts.last_mut() {
                    t.push_str(text);
                }
            }
        }
        Ok(())
    }
}

/// An element nobody expected, written out again for the warning about it.
#[derive(Debug, Default)]
struct Unexpected {
    text: String,
    stack: Vec<String>,
    had_characters: bool,
}

impl Unexpected {
    fn indentation(&mut self) {
        self.text.push_str(&" ".repeat(3 * self.stack.len()));
    }

    fn start(&mut self, name: &str, attributes: &Attributes) {
        // (without the namespace's prefix)
        let name = name.split_once(':').map_or(name, |(_, local)| local);
        self.indentation();
        self.text.push_str(&format!("<{name}"));
        for (i, (key, value)) in attributes.0.iter().enumerate() {
            if i == 0 {
                self.text.push(' ');
            } else {
                self.text.push('\n');
                self.indentation();
                let hang = name.encode_utf16().count() + 2;
                self.text.push_str(&" ".repeat(hang));
            }
            self.text.push_str(&format!("{key}=\"{value}\""));
        }
        self.text.push_str(">\n");
        self.stack.push(name.to_owned());
    }

    /// Whether the outermost element ends here.
    fn end(&mut self) -> bool {
        if std::mem::take(&mut self.had_characters) {
            self.text.push('\n');
        }
        if let Some(name) = self.stack.pop() {
            self.indentation();
            self.text.push_str(&format!("</{name}>\n"));
        }
        self.stack.is_empty()
    }

    fn characters(&mut self, text: &str, events: &mut Events) {
        if text.trim().is_empty() {
            return;
        }
        if std::mem::replace(&mut self.had_characters, true) {
            for c in text.chars() {
                if c >= ' ' || matches!(c, '\r' | '\n' | '\t') {
                    self.text.push(c);
                } else {
                    events.warning(format!(
                        "Unicode value of character not written: {}",
                        u32::from(c)
                    ));
                }
            }
        } else {
            self.indentation();
            self.text.push_str(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;

    fn read(text: &str) -> Extension {
        let extensions = [
            (6, b"a comment".to_vec()),
            (CARET, text.as_bytes().to_vec()),
        ];
        Extension::read(&extensions, &mut Events::new(UpstreamDefects::Fix))
    }

    #[test]
    fn names_types_and_labels() {
        let map = |i: usize, rest: &str| {
            format!("<VolumeInformation Index=\"{i}\">{rest}</VolumeInformation>")
        };
        let table =
            "<LabelTable><Label Key=\"0\">V1</Label><Label Key=\"4\">???</Label></LabelTable>";
        let first = map(
            0,
            &format!("<GuiLabel>one</GuiLabel>{table}<VolumeType>Label</VolumeType>"),
        );
        let third = map(2, "<GuiLabel>three</GuiLabel>");
        let whole = read(&format!(
            "<CaretExtension>{first}{third}</CaretExtension>\0junk"
        ));
        assert_eq!([0, 1, 2].map(|k| whole.name(k)), ["one", "", "three"]);
        assert!(whole.is_label());
        assert_eq!([whole.unassigned(0), whole.unassigned(2)], [4, 0]);
        // what stands before an error counts
        let cut = read(&format!(
            "<CaretExtension>{first}<VolumeInformation Index=\"-1\">"
        ));
        assert_eq!(cut.name(0), "one");
        assert!(!read("no XML").is_label());
    }
}
