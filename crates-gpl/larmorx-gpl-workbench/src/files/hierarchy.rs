// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! A hierarchy of labels, which a file keeps as XML in its metadata under `CaretHierarchy`
//! (`CaretHierarchy`): read, checked, and written again in the form Workbench gives it.
//!
//! Workbench reads it with Qt's stream parser. This reader takes the same well-formed texts; of the
//! others it tells those that end too early, whose tags do not match and that go on after their
//! end, with Qt's messages, and calls the rest "not well-formed".

use crate::Error;

/// An item: its name, what else is said of it, and the items below.
#[derive(Clone, Debug, Default, PartialEq)]
struct Item {
    name: String,
    details: Vec<(String, String)>,
    items: Vec<Item>,
}

/// The items at the top.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hierarchy(Vec<Item>);

/// The name of the metadata entry.
pub(crate) const ENTRY: &str = "CaretHierarchy";

const TOO_EARLY: &str = "Premature end of document.";
const NOT_WELL_FORMED: &str = "larmorx: the text is not well-formed XML.";

/// A tag of the document.
enum Tag {
    Start(String, Vec<(String, String)>),
    End(String),
}

/// Goes through a document tag by tag.
struct Tags<'a> {
    text: &'a str,
    open: Vec<String>,
    /// The end of an element that is one tag.
    pending: Option<String>,
    ended: bool,
}

fn unescape(text: &str) -> Result<String, Error> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find(';').ok_or(Error::new(NOT_WELL_FORMED))? + at;
        let name = &rest[at + 1..end];
        let c = match name {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => name
                .strip_prefix('#')
                .and_then(|n| match n.strip_prefix('x') {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => n.parse().ok(),
                })
                .and_then(char::from_u32)
                .ok_or(Error::new(NOT_WELL_FORMED))?,
        };
        out.push(c);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

impl Tags<'_> {
    /// Goes past `end`.
    fn past(&mut self, end: &str) -> Result<(), Error> {
        let at = self.text.find(end).ok_or(Error::new(TOO_EARLY))?;
        self.text = &self.text[at + end.len()..];
        Ok(())
    }

    fn name(&mut self) -> Result<String, Error> {
        let stop = |c: char| c.is_ascii_whitespace() || matches!(c, '=' | '/' | '>' | '<');
        let end = self.text.find(stop).ok_or(Error::new(TOO_EARLY))?;
        if end == 0 {
            return Err(Error::new(NOT_WELL_FORMED));
        }
        let name = self.text[..end].to_owned();
        self.text = &self.text[end..];
        Ok(name)
    }

    fn attributes(&mut self) -> Result<Vec<(String, String)>, Error> {
        let mut all: Vec<(String, String)> = Vec::new();
        loop {
            self.text = self.text.trim_ascii_start();
            if self.text.starts_with(['>', '/']) {
                return Ok(all);
            }
            let name = self.name()?;
            self.text = self.text.trim_ascii_start();
            self.text = match self.text.strip_prefix('=') {
                Some(rest) => rest.trim_ascii_start(),
                None if self.text.is_empty() => return Err(Error::new(TOO_EARLY)),
                None => return Err(Error::new(NOT_WELL_FORMED)),
            };
            let quote = self.text.chars().next().ok_or(Error::new(TOO_EARLY))?;
            if quote != '"' && quote != '\'' {
                return Err(Error::new(NOT_WELL_FORMED));
            }
            let rest = &self.text[1..];
            let end = rest.find(quote).ok_or(Error::new(TOO_EARLY))?;
            let value = &rest[..end];
            if value.contains('<') {
                return Err(Error::new(NOT_WELL_FORMED));
            }
            // (white space in an attribute counts as blanks)
            let value = unescape(&value.replace(['\t', '\n', '\r'], " "))?;
            self.text = &rest[end + 1..];
            if all.iter().any(|(n, _)| *n == name) {
                return Err(Error::new(format!("Attribute '{name}' redefined.")));
            }
            all.push((name, value));
        }
    }

    /// The next tag; none at the document's end.
    fn next(&mut self) -> Result<Option<Tag>, Error> {
        if let Some(name) = self.pending.take() {
            self.ended = self.open.is_empty();
            return Ok(Some(Tag::End(name)));
        }
        loop {
            let at = self.text.find('<').unwrap_or(self.text.len());
            let between = &self.text[..at];
            if self.open.is_empty() && !between.trim_ascii().is_empty() {
                return Err(Error::new(if self.ended {
                    "Extra content at end of document."
                } else {
                    "Start tag expected."
                }));
            }
            self.text = &self.text[at..];
            if self.text.is_empty() {
                return if self.ended {
                    Ok(None)
                } else {
                    Err(Error::new(TOO_EARLY))
                };
            }
            if self.text.starts_with("<!--") {
                self.past("-->")?;
            } else if self.text.starts_with("<![CDATA[") {
                self.past("]]>")?;
            } else if self.text.starts_with("<?") {
                self.past("?>")?;
            } else if self.text.starts_with("<!") {
                self.past(">")?;
            } else if let Some(rest) = self.text.strip_prefix("</") {
                self.text = rest;
                let name = self.name()?;
                self.past(">")?;
                if self.open.pop().as_ref() != Some(&name) {
                    return Err(Error::new("Opening and ending tag mismatch."));
                }
                self.ended = self.open.is_empty();
                return Ok(Some(Tag::End(name)));
            } else {
                if self.ended {
                    return Err(Error::new("Extra content at end of document."));
                }
                self.text = &self.text[1..];
                let name = self.name()?;
                let attributes = self.attributes()?;
                if let Some(rest) = self.text.strip_prefix('/') {
                    self.text = rest;
                    self.pending = Some(name.clone());
                } else {
                    self.open.push(name.clone());
                }
                self.past(">")?;
                return Ok(Some(Tag::Start(name, attributes)));
            }
        }
    }
}

fn value<'a>(attributes: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

impl Hierarchy {
    /// Reads a hierarchy.
    pub fn read(text: &str) -> Result<Hierarchy, Error> {
        Hierarchy::parse(text).map_err(|e| Error::new(format!("Hierarchy XML error: {e}")))
    }

    fn parse(text: &str) -> Result<Hierarchy, Error> {
        let mut tags = Tags {
            text: text.trim_start_matches('\u{feff}'),
            open: Vec::new(),
            pending: None,
            ended: false,
        };
        let mut names = std::collections::BTreeSet::from([String::new()]);
        // the items that are open, the hierarchy itself first
        let mut open = vec![Item::default()];
        let (mut have_root, mut root_ended) = (false, false);
        while let Some(tag) = tags.next()? {
            match tag {
                Tag::Start(name, attributes) => match name.as_str() {
                    "CaretHierarchy" => {
                        if std::mem::replace(&mut have_root, true) {
                            return Err(Error::new(
                                "found root 'CaretHierarchy' element more than once",
                            ));
                        }
                        match value(&attributes, "Version") {
                            None => {
                                return Err(Error::new("no Version attribute in hierarch XML"));
                            }
                            Some("1") => {}
                            Some(v) => {
                                return Err(Error::new(format!("unknown hierarchy version '{v}'")));
                            }
                        }
                    }
                    "Item" => {
                        if !have_root {
                            return Err(Error::new("hierarchy XML is missing root element"));
                        }
                        if root_ended {
                            return Err(Error::new(
                                "found Item tag after closing root tag in hierarchy XML",
                            ));
                        }
                        let name = value(&attributes, "Name").unwrap_or("").to_owned();
                        if !names.insert(name.clone()) {
                            return Err(Error::new(format!(
                                "failed to add item '{name}' to hierarchy, check for a duplicate, \
                                 empty, or missing Name attribute"
                            )));
                        }
                        open.push(Item {
                            name,
                            ..Item::default()
                        });
                    }
                    "Info" => {
                        if open.len() < 2 {
                            return Err(Error::new("Info element not allowed at root level"));
                        }
                        if let Some(item) = open.last_mut() {
                            item.details = details(&mut tags)?;
                        }
                    }
                    other => {
                        return Err(Error::new(format!(
                            "unexpected element '{other}' in hierarchy XML"
                        )));
                    }
                },
                Tag::End(name) if name == "Item" => {
                    if let Some(item) = open.pop()
                        && let Some(above) = open.last_mut()
                    {
                        above.items.push(item);
                    }
                }
                Tag::End(_) => root_ended = true,
            }
        }
        Ok(Hierarchy(open.swap_remove(0).items))
    }

    /// Whether it holds no item.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The hierarchy as XML (`writeXMLToString`: Qt's stream writer, indented).
    pub fn to_xml(&self) -> String {
        let mut out = "<?xml version=\"1.0\"?>\n<CaretHierarchy Version=\"1\">".to_owned();
        for item in &self.0 {
            item.write(1, &mut out);
        }
        out.push_str("\n</CaretHierarchy>\n");
        out
    }
}

/// The `InfoItem`s up to the end of their `Info`.
fn details(tags: &mut Tags<'_>) -> Result<Vec<(String, String)>, Error> {
    let mut all: Vec<(String, String)> = Vec::new();
    while let Some(tag) = tags.next()? {
        match tag {
            Tag::Start(name, attributes) if name == "InfoItem" => {
                let key = value(&attributes, "Key").unwrap_or("");
                let content = value(&attributes, "Value").unwrap_or("").to_owned();
                match all.iter_mut().find(|(k, _)| k == key) {
                    Some((_, v)) => *v = content,
                    None => all.push((key.to_owned(), content)),
                }
            }
            Tag::Start(name, _) => {
                return Err(Error::new(format!(
                    "found unexpected element in Info context: {name}"
                )));
            }
            Tag::End(name) if name != "InfoItem" => break,
            Tag::End(_) => {}
        }
    }
    Ok(all)
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
    out
}

impl Item {
    fn write(&self, level: usize, out: &mut String) {
        let line = |level: usize| format!("\n{}", "    ".repeat(level));
        out.push_str(&format!(
            "{}<Item Name=\"{}\"",
            line(level),
            escaped(&self.name)
        ));
        if self.details.is_empty() && self.items.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        if !self.details.is_empty() {
            out.push_str(&format!("{}<Info>", line(level + 1)));
            for (key, content) in &self.details {
                out.push_str(&format!(
                    "{}<InfoItem Key=\"{}\" Value=\"{}\"/>",
                    line(level + 2),
                    escaped(key),
                    escaped(content)
                ));
            }
            out.push_str(&format!("{}</Info>", line(level + 1)));
        }
        for item in &self.items {
            item.write(level + 1, out);
        }
        out.push_str(&format!("{}</Item>", line(level)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hierarchy_comes_back() {
        let text = "<?xml version=\"1.0\"?>\n<CaretHierarchy Version=\"1\">\n    \
                    <Item Name=\"a &amp; b\">\n        <Info>\n            \
                    <InfoItem Key=\"k\" Value=\"v\"/>\n        </Info>\n        \
                    <Item Name=\"c\"/>\n    </Item>\n    <Item Name=\"d\"/>\n</CaretHierarchy>\n";
        let read = Hierarchy::read(text).unwrap();
        assert_eq!(read.to_xml(), text);
        assert!(
            Hierarchy::read("<CaretHierarchy Version='1'/>")
                .unwrap()
                .is_empty()
        );
        for (text, why) in [
            ("", TOO_EARLY),
            ("<CaretHierarchy Version='1'>", TOO_EARLY),
            (
                "<CaretHierarchy Version='1'></x>",
                "Opening and ending tag mismatch.",
            ),
            (
                "<CaretHierarchy Version='2'/>",
                "unknown hierarchy version '2'",
            ),
            ("<Item Name='1'/>", "hierarchy XML is missing root element"),
            ("text", "Start tag expected."),
        ] {
            let e = Hierarchy::read(text).unwrap_err().to_string();
            assert_eq!(e, format!("Hierarchy XML error: {why}"), "{text}");
        }
    }
}
