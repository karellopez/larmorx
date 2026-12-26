// SPDX-License-Identifier: Apache-2.0
//! Caret's extension of NIfTI volumes: an XML text with the maps' names, types and labels
//! (`specs/wb-command.md` §9.1).

use crate::labels::{HIERARCHY, Hierarchy, LabelTable, NOTHING};
use crate::metadata::Metadata;
use crate::numbers::to_i32;
use crate::palette::Palette;
use crate::report::Report;
use crate::xml::{Event, Reader, XmlError, document};

/// What it says of one map.
#[derive(Clone, Debug, Default)]
pub struct Map {
    pub name: String,
    labels: bool,
    table: LabelTable,
    metadata: Metadata,
}

impl Map {
    /// The number that stands for "nothing here" where a volume has labels: the key of the label for that,
    /// or one that no label has.
    fn nothing(&self) -> i32 {
        let labels = &self.table.labels;
        if let Some(l) = labels.iter().find(|l| l.name == NOTHING) {
            return l.key;
        }
        let last = labels.last().map_or(0, |l| l.key);
        if (last as i64) < labels.len() as i64 {
            return last.wrapping_add(1);
        }
        (1..)
            .find(|k| labels.binary_search_by_key(k, |l| l.key).is_err())
            .unwrap_or(0)
    }
}

/// What an extension says.
#[derive(Clone, Debug, Default)]
pub struct Caret {
    pub metadata: Metadata,
    pub maps: Vec<Map>,
}

/// A text that an element holds, or why there is none.
type Read<T> = Result<T, String>;

impl Caret {
    /// Reads an extension's content for a volume of `maps` maps. What is wrong is said, and what stands
    /// before it counts.
    pub fn read(content: &[u8], maps: usize, report: &mut Report) -> Caret {
        let mut out = Caret::default();
        let end = content.iter().position(|&b| b == 0);
        let content = &content[..end.unwrap_or(content.len())];
        if let Err(why) = out.parse(content, report)
            && why != XmlError::Ended.to_string()
        {
            report.warn(format!("Failed to parse caret volume extension: {why}"));
        }
        out.maps.resize_with(maps, Map::default);
        if out.labels() {
            for m in &mut out.maps {
                if let Some(text) = m.metadata.remove(HIERARCHY)
                    && let Err(why) = Hierarchy::parse(&text)
                {
                    report.warn(format!(
                        "failed to parse hierarchy XML, discarding hierarchy: Hierarchy XML error: {why}"
                    ));
                }
            }
        }
        out
    }

    /// Whether the volume is one of labels: the first map's type is every map's.
    fn labels(&self) -> bool {
        self.maps.first().is_some_and(|m| m.labels)
    }

    /// Each map's value where there is none.
    pub fn nothing(&self) -> Vec<f32> {
        let labels = self.labels();
        self.maps
            .iter()
            .map(|m| if labels { m.nothing() as f32 } else { 0.0 })
            .collect()
    }

    fn parse(&mut self, content: &[u8], report: &mut Report) -> Read<()> {
        let text = document(content.to_vec()).map_err(|e| e.to_string())?;
        // (a text that ends early counts as far as it goes, without a word: observed)
        let mut walk = Walk {
            reader: Reader::new(&text),
            report,
        };
        let Some((root, _)) = walk.child(&mut String::new())? else {
            return Ok(());
        };
        if root != "CaretExtension" {
            return Err(format!(
                "CaretVolumeExtension encountered unexpected root element: {root}"
            ));
        }
        while let Some((name, attributes)) = walk.child(&mut String::new())? {
            match name {
                "Comment" | "Date" => {
                    walk.text()?;
                }
                "MetaData" => self.metadata = walk.metadata()?,
                "VolumeInformation" => {
                    let index = match attributes.iter().find(|(a, _)| *a == "Index") {
                        None => 0,
                        Some((_, v)) => to_i32(v).ok_or_else(|| {
                            format!("integer required for XML attribute Index, got '{v}' instead")
                        })?,
                    };
                    let Ok(index) = usize::try_from(index) else {
                        return Err(
                            "negative number encountered in VolumeInformation index".to_owned()
                        );
                    };
                    // (a map far behind the volume's last one says nothing of them)
                    let mut beyond = Map::default();
                    let map = if index < 1 << 20 {
                        if self.maps.len() <= index {
                            self.maps.resize_with(index + 1, Map::default);
                        }
                        &mut self.maps[index]
                    } else {
                        &mut beyond
                    };
                    *map = Map::default();
                    walk.map(map)?;
                }
                _ => walk.unexpected()?,
            }
        }
        Ok(())
    }
}

/// An element: its name and attributes.
type Element<'a> = (&'a str, Vec<(&'a str, String)>);

/// An extension's text on the way through it.
struct Walk<'a, 'r> {
    reader: Reader<'a>,
    report: &'r mut Report,
}

impl<'a> Walk<'a, '_> {
    /// The next element inside the one that is open, or none when that ends; the text before it goes to
    /// `inside`.
    fn child(&mut self, inside: &mut String) -> Read<Option<Element<'a>>> {
        loop {
            match self.reader.next_event().map_err(|e| e.to_string())? {
                Event::Start { name, attributes } => return Ok(Some((name, attributes))),
                Event::End { .. } | Event::Done => return Ok(None),
                Event::Text(t) => t.add_to(inside).map_err(|e| e.to_string())?,
            }
        }
    }

    /// Goes to the end of the element that began last.
    fn skip(&mut self) -> Read<()> {
        while self.child(&mut String::new())?.is_some() {
            self.skip()?;
        }
        Ok(())
    }

    /// Passes over an element that has no place there, and says so.
    fn unexpected(&mut self) -> Read<()> {
        let from = self.reader.began();
        self.skip()?;
        let element = self.reader.since(from);
        self.report.warn(format!(
            "encountered XML warning in CaretVolumeExtension: Unexpected XML ignored:\n{element}\n"
        ));
        Ok(())
    }

    /// The text of the element that began last.
    fn text(&mut self) -> Read<String> {
        let mut out = String::new();
        while self.child(&mut out)?.is_some() {
            self.unexpected()?;
        }
        Ok(out)
    }

    fn metadata(&mut self) -> Read<Metadata> {
        let mut out = Metadata::default();
        while let Some((name, _)) = self.child(&mut String::new())? {
            if name != "MD" {
                self.unexpected()?;
                continue;
            }
            let (mut key, mut value) = (String::new(), String::new());
            while let Some((name, _)) = self.child(&mut String::new())? {
                match name {
                    "Name" => key = self.text()?,
                    "Value" => value = self.text()?,
                    _ => self.unexpected()?,
                }
            }
            if !key.is_empty() && !value.is_empty() {
                out.set(key, value);
            }
        }
        Ok(out)
    }

    fn map(&mut self, map: &mut Map) -> Read<()> {
        while let Some((name, _)) = self.child(&mut String::new())? {
            match name {
                "GuiLabel" => map.name = self.text()?,
                "VolumeType" => map.labels = self.text()? == "Label",
                "MetaData" => map.metadata = self.metadata()?,
                "LabelTable" => self.labels(&mut map.table)?,
                "StudyMetaDataLinkSet" => self.skip()?,
                "PaletteColorMapping" => {
                    let from = self.reader.began();
                    self.skip()?;
                    let mut said = Vec::new();
                    let palette = Palette::parse(self.reader.since(from), &mut said);
                    said.into_iter().for_each(|s| self.report.warn(s));
                    palette?;
                }
                "Comment" => {
                    self.text()?;
                }
                _ => self.unexpected()?,
            }
        }
        Ok(())
    }

    fn labels(&mut self, table: &mut LabelTable) -> Read<()> {
        *table = LabelTable::default();
        while let Some((name, attributes)) = self.child(&mut String::new())? {
            if name != "Label" {
                return Err(format!(
                    "Child of LabelTable is \"{name}\" but should be Label"
                ));
            }
            let mut text = String::new();
            if self.child(&mut text)?.is_some() {
                return Err("Label has a child but should not have any child nodes".to_owned());
            }
            table.read(&attributes, &text, self.report)?;
        }
        Ok(())
    }
}
