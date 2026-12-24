// SPDX-License-Identifier: Apache-2.0
//! Label tables (a name and a colour for each key) and the hierarchies their names may stand in.

use larmorx_core::cfmt;

use crate::metadata::Metadata;
use crate::numbers::{to_f32, to_i32};
use crate::report::Report;
use crate::xml::{Event, Reader, XmlError, document, escaped};

/// The name of what has no label.
pub const NOTHING: &str = "???";

/// The entry of a file's metadata that holds a hierarchy.
pub const HIERARCHY: &str = "CaretHierarchy";

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub key: i32,
    pub name: String,
    /// Red, green, blue, alpha, each from 0 to 1.
    pub colour: [f32; 4],
}

/// Labels in the order of their keys.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelTable {
    pub labels: Vec<Label>,
    /// A label for what has none was read already.
    unlabelled: bool,
}

impl Default for LabelTable {
    fn default() -> LabelTable {
        LabelTable {
            labels: vec![Label {
                key: 0,
                name: NOTHING.to_owned(),
                colour: [0.0; 4],
            }],
            unlabelled: false,
        }
    }
}

impl LabelTable {
    /// Adds a label as a file gives it: `attributes` and the text of its element.
    pub fn read(
        &mut self,
        attributes: &[(&str, String)],
        name: &str,
        report: &mut Report,
    ) -> Result<(), String> {
        let get = |n: &str| {
            attributes
                .iter()
                .find(|(a, _)| *a == n)
                .map(|(_, v)| v.as_str())
        };
        let Some(key) = get("Key").or_else(|| get("Index")) else {
            return Err("Tag Label is missing its Key".to_owned());
        };
        // (places that older files give; they must be numbers)
        for place in ["X", "Y", "Z"] {
            if let Some(v) = get(place)
                && !v.is_empty()
                && to_f32(v).is_none()
            {
                return Err(format!(
                    "float required for XML attribute {place}, got '{v}' instead"
                ));
            }
        }
        let mut colour = [1.0f32; 4];
        for (c, n) in colour.iter_mut().zip(["Red", "Green", "Blue", "Alpha"]) {
            if let Some(v) = get(n).filter(|v| !v.is_empty()) {
                *c = to_f32(v).unwrap_or(0.0);
                if c.is_nan() {
                    report.warn("GiftiLabel was given NaN as a color, changing to 1.0");
                    *c = 1.0;
                }
                *c = c.clamp(0.0, 1.0);
            }
        }
        let mut name = name.to_owned();
        if name == NOTHING || (colour[3] == 0.0 && matches!(name.as_str(), "unknown" | "Unknown")) {
            if self.unlabelled {
                report
                    .warn("found multiple label elements that should be interpreted as unlabeled");
            } else {
                name = NOTHING.to_owned();
                self.unlabelled = true;
            }
        }
        let key = to_i32(key).unwrap_or(0);
        self.insert(Label { key, name, colour }, report);
        Ok(())
    }

    /// Adds a label: one name has one key, the first it was given.
    fn insert(&mut self, mut label: Label, report: &mut Report) {
        if let Some(old) = self.labels.iter().find(|l| l.name == label.name)
            && old.key != label.key
        {
            report.warn(format!(
                "merging keys for label '{}' from key {} to key {}",
                label.name, label.key, old.key
            ));
            label.key = old.key;
        }
        match self.labels.binary_search_by_key(&label.key, |l| l.key) {
            Ok(i) => self.labels[i] = label,
            Err(i) => self.labels.insert(i, label),
        }
    }
}

/// A name in a hierarchy, with what is known of it and the names under it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Item {
    name: String,
    info: Vec<(String, String)>,
    items: Vec<Item>,
}

/// A tree of label names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hierarchy(Vec<Item>);

impl Hierarchy {
    /// The hierarchy in `metadata`, taken out of it; `None` when there is none, or none that can be
    /// read (which is said).
    pub fn take(metadata: &mut Metadata, report: &mut Report) -> Option<Hierarchy> {
        match Hierarchy::parse(&metadata.remove(HIERARCHY)?) {
            Ok(h) => Some(h).filter(|h| !h.0.is_empty()),
            Err(why) => {
                report.warn(format!(
                    "error parsing hierarchy metadata: Hierarchy XML error: {why}"
                ));
                None
            }
        }
    }

    /// Reads one, or says what is wrong with it.
    pub fn parse(text: &str) -> Result<Hierarchy, String> {
        let broken = |e: XmlError| {
            match e {
                XmlError::Ended => "Premature end of document.",
                XmlError::Mismatch => "Opening and ending tag mismatch.",
                XmlError::NoStart => "Start tag expected.",
                XmlError::After => "Extra content at end of document.",
                XmlError::Other(why) => return why,
            }
            .to_owned()
        };
        let text = document(text.as_bytes().to_vec()).map_err(broken)?;
        let mut reader = Reader::new(&text);
        let mut names: Vec<String> = Vec::new();
        // the items that are open, the tree itself first
        let mut open: Vec<Item> = Vec::new();
        let (mut in_info, mut in_entry) = (false, false);
        loop {
            match reader.next_event().map_err(broken)? {
                Event::Start { name, attributes } => {
                    if let Some(i) = (1..attributes.len())
                        .find(|&i| attributes[..i].iter().any(|a| a.0 == attributes[i].0))
                    {
                        return Err(format!("Attribute '{}' redefined.", attributes[i].0));
                    }
                    let get = |n: &str| {
                        attributes
                            .iter()
                            .find(|(a, _)| *a == n)
                            .map(|(_, v)| v.clone())
                    };
                    if open.is_empty() {
                        if name != HIERARCHY {
                            return Err("hierarchy XML is missing root element".to_owned());
                        }
                        match get("Version") {
                            None => return Err("no Version attribute in hierarch XML".to_owned()),
                            Some(v) if v != "1" => {
                                return Err(format!("unknown hierarchy version '{v}'"));
                            }
                            Some(_) => {}
                        }
                        open.push(Item::default());
                    } else if in_info {
                        if name != "InfoItem" || in_entry {
                            return Err(format!(
                                "found unexpected element in Info context: {name}"
                            ));
                        }
                        in_entry = true;
                        let (key, value) = (
                            get("Key").unwrap_or_default(),
                            get("Value").unwrap_or_default(),
                        );
                        let info = &mut open.last_mut().expect("an open item").info;
                        match info.iter_mut().find(|(k, _)| *k == key) {
                            Some(old) => old.1 = value,
                            None => info.push((key, value)),
                        }
                    } else if name == "Item" {
                        let name = get("Name").unwrap_or_default();
                        if name.is_empty() || names.contains(&name) {
                            return Err(format!(
                                "failed to add item '{name}' to hierarchy, check for a duplicate, empty, or missing Name attribute"
                            ));
                        }
                        names.push(name.clone());
                        open.push(Item {
                            name,
                            ..Item::default()
                        });
                    } else if name == "Info" {
                        if open.len() < 2 {
                            return Err("Info element not allowed at root level".to_owned());
                        }
                        in_info = true;
                    } else if name == HIERARCHY {
                        return Err(format!("found root '{HIERARCHY}' element more than once"));
                    } else {
                        return Err(format!("unexpected element '{name}' in hierarchy XML"));
                    }
                }
                Event::End { .. } => {
                    if in_entry {
                        in_entry = false;
                    } else if in_info {
                        in_info = false;
                    } else if open.len() > 1 {
                        let item = open.pop().expect("an open item");
                        open.last_mut().expect("the tree").items.push(item);
                    }
                }
                Event::Text(_) => {}
                Event::Done => {
                    return Ok(Hierarchy(open.pop().map(|t| t.items).unwrap_or_default()));
                }
            }
        }
    }

    /// The XML text of it.
    pub fn text(&self) -> String {
        let mut out = format!("<?xml version=\"1.0\"?>\n<{HIERARCHY} Version=\"1\">\n");
        for item in &self.0 {
            item.write(1, &mut out);
        }
        out.push_str(&format!("</{HIERARCHY}>\n"));
        out
    }
}

impl Item {
    fn write(&self, depth: usize, out: &mut String) {
        let pad = "    ".repeat(depth);
        out.push_str(&format!("{pad}<Item Name=\"{}\"", escaped(&self.name)));
        if self.info.is_empty() && self.items.is_empty() {
            out.push_str("/>\n");
            return;
        }
        out.push_str(">\n");
        if !self.info.is_empty() {
            out.push_str(&format!("{pad}    <Info>\n"));
            for (k, v) in &self.info {
                out.push_str(&format!(
                    "{pad}        <InfoItem Key=\"{}\" Value=\"{}\"/>\n",
                    escaped(k),
                    escaped(v)
                ));
            }
            out.push_str(&format!("{pad}    </Info>\n"));
        }
        for item in &self.items {
            item.write(depth + 1, out);
        }
        out.push_str(&format!("{pad}</Item>\n"));
    }
}

/// A colour's number as files have it.
pub fn colour_text(c: f32) -> String {
    cfmt::ostream(f64::from(c))
}
