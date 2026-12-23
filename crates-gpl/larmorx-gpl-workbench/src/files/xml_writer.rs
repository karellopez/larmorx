// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Workbench's own writer of XML (`XmlWriter`): three blanks a level, a start tag's attributes one
//! a line, texts as they are.

use std::io::{self, Write};

use larmorx_core::defects::{WB_02, WB_03};

use crate::log::Events;

/// An XML document being written.
pub struct XmlWriter<'a> {
    out: &'a mut dyn Write,
    spaces: usize,
    stack: Vec<&'static str>,
}

impl<'a> XmlWriter<'a> {
    /// A writer at the outermost level.
    pub fn new(out: &'a mut dyn Write) -> XmlWriter<'a> {
        XmlWriter {
            out,
            spaces: 0,
            stack: Vec::new(),
        }
    }

    fn put(&mut self, text: &str) -> io::Result<()> {
        self.out.write_all(text.as_bytes())
    }

    /// The blanks a line of this level begins with.
    pub fn indentation(&mut self) -> io::Result<()> {
        let pad = " ".repeat(self.spaces * 3);
        self.put(&pad)
    }

    /// Lines made elsewhere for this level: `lines` gets the blanks each begins with.
    pub fn lines(&mut self, lines: impl FnOnce(&str) -> String) -> io::Result<()> {
        let text = lines(&" ".repeat(self.spaces * 3));
        self.put(&text)
    }

    /// `<?xml version="1.0" encoding="UTF-8"?>`.
    pub fn start_document(&mut self) -> io::Result<()> {
        self.put("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")
    }

    /// Closes every open element.
    pub fn end_document(&mut self) -> io::Result<()> {
        while !self.stack.is_empty() {
            self.end_element()?;
        }
        self.out.flush()
    }

    /// `<name>`, or `<name a="..."` with one attribute a line.
    pub fn start_element(
        &mut self,
        name: &'static str,
        attributes: &[(&str, String)],
    ) -> io::Result<()> {
        self.indentation()?;
        if attributes.is_empty() {
            self.put(&format!("<{name}>\n"))?;
        } else {
            self.put(&format!("<{name} "))?;
            let hang = " ".repeat(name.len() + 2);
            for (i, (k, v)) in attributes.iter().enumerate() {
                if i > 0 {
                    self.put("\n")?;
                    self.indentation()?;
                    self.put(&hang)?;
                }
                self.put(&format!("{k}=\"{v}\""))?;
            }
            self.put(">\n")?;
        }
        self.spaces += 1;
        self.stack.push(name);
        Ok(())
    }

    /// `</name>` of the innermost open element.
    pub fn end_element(&mut self) -> io::Result<()> {
        if let Some(name) = self.stack.pop() {
            self.spaces -= 1;
            self.indentation()?;
            self.put(&format!("</{name}>\n"))?;
        }
        Ok(())
    }

    /// `<name>text</name>`, the text's bytes as they are.
    pub fn element(&mut self, name: &str, text: &[u8]) -> io::Result<()> {
        self.indentation()?;
        self.put(&format!("<{name}>"))?;
        self.out.write_all(text)?;
        self.put(&format!("</{name}>\n"))
    }

    /// `<name a="..."><![CDATA[text]]></name>`.
    pub fn element_cdata(
        &mut self,
        name: &str,
        attributes: &[(&str, String)],
        text: &str,
        events: &mut Events,
    ) -> io::Result<()> {
        self.indentation()?;
        self.put(&format!("<{name}"))?;
        for (k, v) in attributes {
            self.put(&format!(" {k}=\"{v}\""))?;
        }
        self.put("><![CDATA[")?;
        self.cdata(text, events)?;
        self.put(&format!("]]></{name}>\n"))
    }

    /// A text inside CDATA. A text that holds `]]>` ends the section early (WB-03): corrected,
    /// it is split between two sections.
    fn cdata(&mut self, text: &str, events: &mut Events) -> io::Result<()> {
        if text.contains("]]>") {
            events.defect(&WB_03, format!("the text '{text}'"));
            if events.fix() {
                let split = text.replace("]]>", "]]]]><![CDATA[>");
                return self.characters(&split, events);
            }
        }
        self.characters(text, events)
    }

    /// `writeCharacters`: control characters but tab, line feed and carriage return are left out,
    /// each with a warning. Workbench tests each byte as a signed number, so it leaves out every
    /// byte of a character that is not ASCII as well (WB-02).
    pub fn characters(&mut self, text: &str, events: &mut Events) -> io::Result<()> {
        let plain = |b: u8| matches!(b, b'\r' | b'\n' | b'\t' | 0x20..=0x7f);
        if text.bytes().all(plain) {
            return self.put(text);
        }
        if !text.is_ascii() {
            events.defect(&WB_02, format!("the text '{text}'"));
        }
        let keep_wide = events.fix();
        let mut kept = Vec::with_capacity(text.len());
        for b in text.bytes() {
            if plain(b) || (keep_wide && b >= 0x80) {
                kept.push(b);
            } else {
                events.warning(format!(
                    "Unicode value of character not written: {}",
                    b.cast_signed()
                ));
            }
        }
        self.out.write_all(&kept)
    }
}

/// `encodeXmlSpecialCharacters`.
pub fn encode_special(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}
