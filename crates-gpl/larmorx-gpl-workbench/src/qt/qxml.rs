// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2016 The Qt Company Ltd. (qt5compat 6.9.1, src/core5/sax/qxml.cpp and qxml_p.h:
// LicenseRef-Qt-Commercial OR LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only, used here under
// GPL-3.0-only). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Qt's SAX parser (`QXmlSimpleReader`), as Workbench reads GIFTI files and palettes with it.
//!
//! The parser is non-validating, works on UTF-16 units and has one state machine per production of
//! the XML grammar; its messages and its line and column numbers reach Workbench's users, so the
//! state machines and their tables are Qt's, one function each. What Workbench never sets is left
//! out: the lexical, declaration and DTD handlers and the entity resolver (external entities are
//! skipped), and the entity reports.
//!
//! Two of Qt's behaviours matter to Workbench's results: a file's encoding is taken from its first
//! 1,024 bytes (byte order mark, first characters, then the XML declaration), and a text parsed
//! from memory (`parse_str`, a palette) is parsed *incrementally*, so one that ends too early is
//! accepted as far as it goes.
//!
//! Runs of plain character data (a GIFTI file's base64) are taken in one step; every state,
//! message and position stays the same.
#![allow(non_upper_case_globals)]
// the state machines keep the shape of Qt's tables
#![allow(clippy::collapsible_match, clippy::if_same_then_else)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

use super::codec::{Decoder, detect};
use super::unicode::{NameChar, name_char_wide};

/// A text in UTF-16 units, as `QString` holds it.
type QStr = Vec<u16>;

/// A SAX handler: every `Err` stops the parser, which adds the position to the message.
pub trait Handler {
    /// A start tag with its attributes, in order (`xmlns:...` ones left out, as Qt does).
    fn start_element(&mut self, name: &str, attributes: &Attributes) -> Result<(), String>;
    /// An end tag.
    fn end_element(&mut self, name: &str) -> Result<(), String>;
    /// Character data, up to its first NUL character (Workbench passes a C string on).
    fn characters(&mut self, text: &str) -> Result<(), String>;
}

/// An element's attributes, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attributes(pub Vec<(String, String)>);

impl Attributes {
    /// The value of the first attribute called `name`, if there is one.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The value of `name`, empty when it is missing.
    pub fn value(&self, name: &str) -> &str {
        self.get(name).unwrap_or("")
    }
}

const XMLERR_UNEXPECTEDEOF: &str = "unexpected end of file";
const XMLERR_ERRORPARSINGELEMENT: &str = "error occurred while parsing element";
const XMLERR_TAGMISMATCH: &str = "tag mismatch";
const XMLERR_ERRORPARSINGCONTENT: &str = "error occurred while parsing content";
const XMLERR_UNEXPECTEDCHARACTER: &str = "unexpected character";
const XMLERR_INVALIDNAMEFORPI: &str = "invalid name for processing instruction";
const XMLERR_VERSIONEXPECTED: &str = "version expected while reading the XML declaration";
const XMLERR_WRONGVALUEFORSDECL: &str = "wrong value for standalone declaration";
const XMLERR_EDECLORSDDECLEXPECTED: &str =
    "encoding declaration or standalone declaration expected while reading the XML declaration";
const XMLERR_SDDECLEXPECTED: &str =
    "standalone declaration expected while reading the XML declaration";
const XMLERR_ERRORPARSINGDOCTYPE: &str = "error occurred while parsing document type definition";
const XMLERR_LETTEREXPECTED: &str = "letter is expected";
const XMLERR_ERRORPARSINGCOMMENT: &str = "error occurred while parsing comment";
const XMLERR_ERRORPARSINGREFERENCE: &str = "error occurred while parsing reference";
const XMLERR_INTERNALGENERALENTITYINDTD: &str =
    "internal general entity reference not allowed in DTD";
const XMLERR_EXTERNALGENERALENTITYINAV: &str =
    "external parsed general entity reference not allowed in attribute value";
const XMLERR_EXTERNALGENERALENTITYINDTD: &str =
    "external parsed general entity reference not allowed in DTD";
const XMLERR_UNPARSEDENTITYREFERENCE: &str = "unparsed entity reference in wrong context";
const XMLERR_RECURSIVEENTITIES: &str = "recursive entities";

const DTD_RECURSION_LIMIT: usize = 2;
const ENTITY_CHARACTER_LIMIT: i64 = 4096;

/// `QXmlInputSource::EndOfData`: this block is used up.
const END_OF_DATA: u16 = 0xfffe;
/// `QXmlInputSource::EndOfDocument`.
const END_OF_DOCUMENT: u16 = 0xffff;

// charLookupTable's classes, for the content state machine
const cltWS: usize = 0;
const cltPer: usize = 1;
const cltAmp: usize = 2;
const cltGt: usize = 3;
const cltLt: usize = 4;
const cltSlash: usize = 5;
const cltQm: usize = 6;
const cltEm: usize = 7;
const cltDash: usize = 8;
const cltCB: usize = 9;
const cltOB: usize = 10;
const cltEq: usize = 11;
const cltDq: usize = 12;
const cltSq: usize = 13;
const cltUnknown: usize = 14;

/// The class of a character (`charLookupTable`; every character above U+00FF is unknown).
fn clt(c: u16) -> usize {
    match u8::try_from(c) {
        Ok(b'\t' | b'\n' | b'\r' | b' ') => cltWS,
        Ok(b'%') => cltPer,
        Ok(b'&') => cltAmp,
        Ok(b'>') => cltGt,
        Ok(b'<') => cltLt,
        Ok(b'/') => cltSlash,
        Ok(b'?') => cltQm,
        Ok(b'!') => cltEm,
        Ok(b'-') => cltDash,
        Ok(b']') => cltCB,
        Ok(b'[') => cltOB,
        Ok(b'=') => cltEq,
        Ok(b'"') => cltDq,
        Ok(b'\'') => cltSq,
        _ => cltUnknown,
    }
}

/// `is_S`: XML's white space.
fn is_s(c: u16) -> bool {
    matches!(c, 0x20 | 0x09 | 0x0a | 0x0d)
}

/// `determineNameChar`: where in a name a character may stand.
fn name_char(c: u16) -> NameChar {
    match u8::try_from(c) {
        Ok(b'a'..=b'z' | b'A'..=b'Z' | b':' | b'_') => NameChar::NameBeginning,
        Ok(b'0'..=b'9' | b'-' | b'.') => NameChar::NameNotBeginning,
        Ok(0..=0x7f) => NameChar::NotName,
        _ => name_char_wide(c),
    }
}

/// Where a reference stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    InContent,
    InAttributeValue,
    InEntityValue,
    InDTD,
}

/// The XML declaration's `standalone`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standalone {
    Yes,
    No,
    Unknown,
}

/// An external entity: its notation is null for a parsed one.
struct ExternEntity {
    notation: Option<QStr>,
}

/// An entity being read (`XmlRef`).
struct XmlRef {
    value: QStr,
    index: usize,
}

impl XmlRef {
    fn is_empty(&self) -> bool {
        self.index >= self.value.len()
    }
}

/// The text to parse.
enum Source<'a> {
    /// A file, decoded block by block.
    File {
        file: &'a mut dyn Read,
        decoder: Option<Decoder>,
        raw: Vec<u8>,
    },
    /// A text from memory.
    Text,
}

/// The first read of a file: `QXmlInputSource`'s buffer size, which bounds what the encoding is
/// taken from.
const FIRST_BLOCK: usize = 1024;
/// The later reads (Qt's are 1,024 bytes too; the size changes nothing).
const BLOCK: usize = 1 << 16;

struct Input<'a> {
    source: Source<'a>,
    unicode: QStr,
    pos: usize,
    next_returned_end_of_data: bool,
}

/// Reads up to `size` bytes (a read error counts as the end, as `QFile::read` returning -1 does).
fn read_block(file: &mut dyn Read, raw: &mut Vec<u8>, size: usize) {
    raw.resize(size, 0);
    let mut n = 0;
    while n < size {
        match file.read(&mut raw[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    raw.truncate(n);
}

impl Input<'_> {
    fn fetch_data(&mut self) {
        let Source::File { file, decoder, raw } = &mut self.source else {
            return;
        };
        self.pos = 0;
        self.unicode.clear();
        match decoder {
            None => {
                read_block(*file, raw, FIRST_BLOCK);
                if !raw.is_empty() {
                    let mut d = detect(raw);
                    d.decode(raw, &mut self.unicode);
                    *decoder = Some(d);
                }
            }
            Some(d) => {
                // a block can decode to nothing (the middle of a character): read on
                while self.unicode.is_empty() {
                    read_block(*file, raw, BLOCK);
                    if raw.is_empty() {
                        break;
                    }
                    d.decode(raw, &mut self.unicode);
                }
            }
        }
        self.next_returned_end_of_data = false;
    }

    fn next(&mut self) -> u16 {
        if let Some(&c) = self.unicode.get(self.pos) {
            self.pos += 1;
            // EndOfDocument can never be data's own character, nor EndOfData
            return if c == END_OF_DATA { END_OF_DOCUMENT } else { c };
        }
        if self.next_returned_end_of_data {
            self.next_returned_end_of_data = false;
            self.fetch_data();
            if self.pos >= self.unicode.len() {
                return END_OF_DOCUMENT;
            }
            return self.next();
        }
        self.next_returned_end_of_data = true;
        END_OF_DATA
    }
}

struct Reader<'a> {
    input: Input<'a>,
    handler: &'a mut dyn Handler,
    /// `parse(..., true)`: an input used up suspends the parser instead of failing.
    incremental: bool,
    /// The error, when one was reported.
    error: Option<String>,
    c: u16,
    line_nr: i64,
    column_nr: i64,
    tags: Vec<QStr>,
    attributes: Attributes,
    string_value: QStr,
    name_value: QStr,
    ref_value: QStr,
    xml_ref_stack: Vec<XmlRef>,
    parameter_entities: BTreeMap<QStr, QStr>,
    extern_parameter_entities: BTreeSet<QStr>,
    extern_entities: BTreeMap<QStr, ExternEntity>,
    entities: BTreeMap<QStr, QStr>,
    literal_entity_sizes: BTreeMap<QStr, i64>,
    references_to_other_entities: BTreeMap<QStr, BTreeMap<QStr, i64>>,
    expanded_sizes: BTreeMap<QStr, i64>,
    xml_version: QStr,
    encoding: QStr,
    standalone: Standalone,
    doctype: QStr,
    system_id: QStr,
    public_id: QStr,
    att_decl_ename: QStr,
    att_decl_aname: QStr,
    content_char_data_read: bool,
    xmldecl_possible: bool,
    parse_pi_xmldecl: bool,
    parse_name_use_ref: bool,
    parse_reference_char_data_read: bool,
    parse_reference_context: Context,
    parse_external_id_allow_public_id: bool,
    parse_pe_reference_context: Context,
    parse_string_s: &'static str,
}

fn ascii(s: &str) -> QStr {
    s.bytes().map(u16::from).collect()
}

fn text(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

/// Parses a file: the message of the first error otherwise (Workbench's `whatString`: the
/// message, then `line number:` and `column number:`).
pub fn parse_file(file: &mut dyn Read, handler: &mut dyn Handler) -> Result<(), String> {
    let source = Source::File {
        file,
        decoder: None,
        raw: Vec::new(),
    };
    Reader::new(source, Vec::new(), true, false, handler).parse()
}

/// Parses a text from memory, incrementally: an end that comes too early is no error.
pub fn parse_str(xml: &str, handler: &mut dyn Handler) -> Result<(), String> {
    Reader::new(
        Source::Text,
        xml.encode_utf16().collect(),
        false,
        true,
        handler,
    )
    .parse()
}

impl<'a> Reader<'a> {
    fn new(
        source: Source<'a>,
        unicode: QStr,
        fetch_first: bool,
        incremental: bool,
        handler: &'a mut dyn Handler,
    ) -> Reader<'a> {
        Reader {
            input: Input {
                source,
                unicode,
                pos: 0,
                next_returned_end_of_data: fetch_first,
            },
            handler,
            incremental,
            error: None,
            c: END_OF_DATA,
            line_nr: 0,
            column_nr: -1,
            tags: Vec::new(),
            attributes: Attributes::default(),
            string_value: Vec::new(),
            name_value: Vec::new(),
            ref_value: Vec::new(),
            xml_ref_stack: Vec::new(),
            parameter_entities: BTreeMap::new(),
            extern_parameter_entities: BTreeSet::new(),
            extern_entities: BTreeMap::new(),
            entities: BTreeMap::new(),
            literal_entity_sizes: BTreeMap::new(),
            references_to_other_entities: BTreeMap::new(),
            expanded_sizes: BTreeMap::new(),
            xml_version: Vec::new(),
            encoding: Vec::new(),
            standalone: Standalone::Unknown,
            doctype: Vec::new(),
            system_id: Vec::new(),
            public_id: Vec::new(),
            att_decl_ename: Vec::new(),
            att_decl_aname: Vec::new(),
            content_char_data_read: false,
            xmldecl_possible: false,
            parse_pi_xmldecl: false,
            parse_name_use_ref: false,
            parse_reference_char_data_read: false,
            parse_reference_context: Context::InContent,
            parse_external_id_allow_public_id: false,
            parse_pe_reference_context: Context::InDTD,
            parse_string_s: "",
        }
    }

    /// `parse` and `parseBeginOrContinue`: a parser suspended by an incremental input's end has
    /// reported no error, and Qt's answer is success.
    fn parse(mut self) -> Result<(), String> {
        self.next();
        if let Source::File {
            decoder: Some(d), ..
        } = &self.input.source
            && let Some(name) = d.unsupported()
        {
            return Err(format!("larmorx does not read XML in the encoding {name}"));
        }
        let mut ok = self.parse_prolog() && self.parse_element();
        while ok && !self.at_end() {
            ok = self.parse_misc();
        }
        match self.error {
            Some(message) => Err(message),
            None => Ok(()),
        }
    }

    fn at_end(&self) -> bool {
        self.c | 1 == 0xffff
    }

    fn next(&mut self) {
        while let Some(top) = self.xml_ref_stack.last_mut() {
            if top.is_empty() {
                self.xml_ref_stack.pop();
            } else {
                self.c = top.value[top.index];
                top.index += 1;
                return;
            }
        }
        let uc = self.c;
        self.c = self.input.next();
        if self.c == END_OF_DATA && !self.incremental {
            self.c = self.input.next();
        }
        if uc == u16::from(b'\n') || (uc == u16::from(b'\r') && self.c != u16::from(b'\n')) {
            self.line_nr += 1;
            self.column_nr = -1;
        }
        self.column_nr += 1;
    }

    /// Takes the plain characters that follow in this block, one step for all of them: exactly
    /// what `next` and the content state machine's "character data" state do one at a time.
    fn take_run(&mut self) {
        if !self.xml_ref_stack.is_empty() {
            return;
        }
        let rest = &self.input.unicode[self.input.pos..];
        // `c` itself must be plain (it is added by the caller's state), as must the run
        let plain = |c: u16| {
            !(c == u16::from(b'<')
                || c == u16::from(b'&')
                || c == u16::from(b']')
                || c == u16::from(b'\n')
                || c == u16::from(b'\r')
                || c >= END_OF_DATA)
        };
        if !plain(self.c) {
            return;
        }
        let n = rest.iter().position(|&c| !plain(c)).unwrap_or(rest.len());
        if n == 0 {
            return;
        }
        // the run is `c` and the first n - 1 units after it; the next `c` is the n-th
        self.string_value.push(self.c);
        self.string_value.extend_from_slice(&rest[..n - 1]);
        self.c = rest[n - 1];
        self.input.pos += n;
        self.column_nr += n as i64;
    }

    fn eat_ws(&mut self) -> bool {
        while !self.at_end() {
            if !is_s(self.c) {
                return true;
            }
            self.next();
        }
        if self.incremental {
            self.unexpected_eof();
            return false;
        }
        true
    }

    fn next_eat_ws(&mut self) -> bool {
        self.next();
        self.eat_ws()
    }

    fn report_parse_error(&mut self, error: &str) {
        self.error = Some(format!(
            "{error}\nline number: {} column number: {}",
            self.line_nr + 1,
            self.column_nr + 1
        ));
    }

    fn unexpected_eof(&mut self) {
        if !self.incremental || self.c == END_OF_DOCUMENT {
            self.report_parse_error(XMLERR_UNEXPECTEDEOF);
        }
    }

    fn string(&self) -> QStr {
        self.string_value.clone()
    }

    fn name(&self) -> QStr {
        self.name_value.clone()
    }

    fn reference(&self) -> QStr {
        self.ref_value.clone()
    }

    fn string_is(&self, s: &str) -> bool {
        self.string_value
            .iter()
            .copied()
            .eq(s.bytes().map(u16::from))
    }

    fn name_is(&self, s: &str) -> bool {
        self.name_value.iter().copied().eq(s.bytes().map(u16::from))
    }

    fn string_clear(&mut self) {
        self.string_value.clear();
    }

    fn name_clear(&mut self) {
        self.name_value.clear();
    }

    fn ref_clear(&mut self) {
        self.ref_value.clear();
    }

    fn string_add_c(&mut self, c: u16) {
        self.string_value.push(c);
    }

    fn name_add_c(&mut self, c: u16) {
        self.name_value.push(c);
    }

    fn ref_add_c(&mut self, c: u16) {
        self.ref_value.push(c);
    }

    fn string_add(&mut self, s: &str) {
        self.string_value.extend(s.bytes().map(u16::from));
    }

    fn entity_exist(&self, e: &[u16]) -> bool {
        self.parameter_entities.contains_key(e)
            || self.extern_parameter_entities.contains(e)
            || self.extern_entities.contains_key(e)
            || self.entities.contains_key(e)
    }

    /// The handler's `characters`, with Workbench's cut at a NUL character.
    fn report_characters(&mut self) -> bool {
        let cut = self
            .string_value
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(self.string_value.len());
        let s = text(&self.string_value[..cut]);
        if let Err(message) = self.handler.characters(&s) {
            self.report_parse_error(&message);
            return false;
        }
        true
    }

    fn report_start_element(&mut self) -> bool {
        let name = text(self.tags.last().map_or(&[][..], |t| t));
        if let Err(message) = self.handler.start_element(&name, &self.attributes) {
            self.report_parse_error(&message);
            return false;
        }
        true
    }

    fn report_end_element(&mut self, name: &[u16]) -> bool {
        if let Err(message) = self.handler.end_element(&text(name)) {
            self.report_parse_error(&message);
            return false;
        }
        true
    }

    fn insert_xml_ref(&mut self, data: QStr, in_literal: bool) -> bool {
        let value = if in_literal {
            let mut v = Vec::with_capacity(data.len());
            for c in data {
                if c == u16::from(b'"') {
                    v.extend(ascii("&quot;"));
                } else if c == u16::from(b'\'') {
                    v.extend(ascii("&apos;"));
                } else {
                    v.push(c);
                }
            }
            v
        } else {
            data
        };
        self.xml_ref_stack.push(XmlRef { value, index: 0 });
        let n = self.parameter_entities.len().max(self.entities.len());
        if self.xml_ref_stack.len() > n + 1 {
            self.report_parse_error(XMLERR_RECURSIVEENTITIES);
            return false;
        }
        true
    }

    /// `isExpandedEntityValueTooLarge`: the message for the first entity that expands to more than
    /// 4,096 characters (Qt goes through a hash table: which one it names is not defined there).
    fn expanded_entity_value_too_large(&mut self) -> Option<String> {
        for (to_search, value) in &self.entities {
            if self.literal_entity_sizes.contains_key(to_search) {
                continue;
            }
            let mut left = value.clone();
            for entity in self.entities.keys() {
                let mut pattern = vec![u16::from(b'&')];
                pattern.extend(entity);
                pattern.push(u16::from(b';'));
                let mut i = 0;
                while i < left.len() {
                    let Some(k) = left[i..]
                        .windows(pattern.len())
                        .position(|w| w == pattern.as_slice())
                    else {
                        break;
                    };
                    i += k;
                    left.drain(i..i + pattern.len());
                    *self
                        .references_to_other_entities
                        .entry(to_search.clone())
                        .or_default()
                        .entry(entity.clone())
                        .or_default() += 1;
                }
            }
            self.literal_entity_sizes
                .insert(to_search.clone(), left.len() as i64);
        }
        for (entity, references) in &self.references_to_other_entities {
            if self.expanded_sizes.contains_key(entity) {
                continue;
            }
            let size = |map: &BTreeMap<QStr, i64>, k: &QStr| map.get(k).copied().unwrap_or(0);
            let mut expanded = size(&self.literal_entity_sizes, entity);
            for (to, &n) in references {
                expanded +=
                    size(&self.expanded_sizes, to) * n + size(&self.literal_entity_sizes, to) * n;
            }
            self.expanded_sizes.insert(entity.clone(), expanded);
            if expanded > ENTITY_CHARACTER_LIMIT {
                return Some(format!(
                    "The XML entity \"{}\" expands to a string that is too large to process \
                     ({expanded} characters > {ENTITY_CHARACTER_LIMIT}).",
                    text(entity)
                ));
            }
        }
        None
    }

    fn process_element_empty_tag(&mut self) -> bool {
        if !self.report_start_element() {
            return false;
        }
        let name = self.tags.pop().unwrap_or_default();
        self.report_end_element(&name)
    }

    fn process_element_etag_begin2(&mut self) -> bool {
        let name = self.name();
        if self.tags.pop().as_ref() != Some(&name) {
            self.report_parse_error(XMLERR_TAGMISMATCH);
            return false;
        }
        self.report_end_element(&name)
    }

    fn process_element_attribute(&mut self) {
        // splitName: the prefix is what stands before the first colon
        let prefix = self
            .name_value
            .iter()
            .position(|&c| c == u16::from(b':'))
            .map_or(&[][..], |k| &self.name_value[..k]);
        if !prefix.iter().copied().eq("xmlns".bytes().map(u16::from)) {
            self.attributes
                .0
                .push((text(&self.name_value), text(&self.string_value)));
        }
    }

    fn process_reference(&mut self) -> bool {
        let reference = self.reference();
        let context = self.parse_reference_context;
        for (name, character) in [
            ("amp", "&"),
            ("lt", "<"),
            ("gt", ">"),
            ("apos", "'"),
            ("quot", "\""),
        ] {
            if reference == ascii(name) {
                if context == Context::InEntityValue {
                    self.string_add("&");
                    self.string_add(name);
                    self.string_add(";");
                } else {
                    self.string_add(character);
                }
                self.parse_reference_char_data_read = true;
                return true;
            }
        }
        let keep = |s: &mut Self| {
            s.string_add("&");
            s.string_value.extend(&reference);
            s.string_add(";");
            s.parse_reference_char_data_read = true;
        };
        if let Some(value) = self.entities.get(&reference).cloned() {
            match context {
                Context::InContent | Context::InAttributeValue => {
                    if !self.insert_xml_ref(value, context == Context::InAttributeValue) {
                        return false;
                    }
                    self.parse_reference_char_data_read = false;
                }
                Context::InEntityValue => keep(self),
                Context::InDTD => {
                    self.report_parse_error(XMLERR_INTERNALGENERALENTITYINDTD);
                    return false;
                }
            }
            return true;
        }
        match self.extern_entities.get(&reference) {
            None => {
                if context == Context::InEntityValue {
                    keep(self);
                } else if context == Context::InContent && self.content_char_data_read {
                    // the entity is skipped; what stood before it is reported on its own
                    if !self.report_characters() {
                        return false;
                    }
                    self.string_clear();
                    self.content_char_data_read = false;
                }
            }
            Some(ExternEntity { notation: None }) => match context {
                Context::InContent => self.parse_reference_char_data_read = false,
                Context::InAttributeValue => {
                    self.report_parse_error(XMLERR_EXTERNALGENERALENTITYINAV);
                    return false;
                }
                Context::InEntityValue => keep(self),
                Context::InDTD => {
                    self.report_parse_error(XMLERR_EXTERNALGENERALENTITYINDTD);
                    return false;
                }
            },
            Some(ExternEntity { notation: Some(_) }) => {
                self.report_parse_error(XMLERR_UNPARSEDENTITYREFERENCE);
                return false;
            }
        }
        true
    }

    fn parse_string(&mut self) -> bool {
        for expected in self.parse_string_s.bytes() {
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            if self.c != u16::from(expected) {
                self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                return false;
            }
            self.next();
        }
        true
    }

    /// A character reference's character, as one or two UTF-16 units.
    fn add_character(&mut self, code: u32) {
        if code > 0xffff {
            // QChar::highSurrogate and lowSurrogate, for any 32-bit value
            self.string_add_c(((code >> 10) as u16).wrapping_add(0xd7c0));
            self.string_add_c((code % 0x400) as u16 + 0xdc00);
        } else {
            self.string_add_c(code as u16);
        }
    }

    fn parse_prolog(&mut self) -> bool {
        const Init: i8 = 0;
        const EatWS: i8 = 1;
        const Lt: i8 = 2;
        const Em: i8 = 3;
        const DocType: i8 = 4;
        const Comment: i8 = 5;
        const CommentR: i8 = 6;
        const PInstr: i8 = 7;
        const PInstrR: i8 = 8;
        const Done: i8 = 9;
        const InpWs: usize = 0;
        const InpLt: usize = 1;
        const InpQm: usize = 2;
        const InpEm: usize = 3;
        const InpD: usize = 4;
        const InpDash: usize = 5;
        const InpUnknown: usize = 6;
        static TABLE: [[i8; 7]; 9] = [
            [EatWS, Lt, -1, -1, -1, -1, -1],
            [-1, Lt, -1, -1, -1, -1, -1],
            [-1, -1, PInstr, Em, Done, -1, Done],
            [-1, -1, -1, -1, DocType, Comment, -1],
            [EatWS, Lt, -1, -1, -1, -1, -1],
            [EatWS, Lt, -1, -1, -1, -1, -1],
            [EatWS, Lt, -1, -1, -1, -1, -1],
            [EatWS, Lt, -1, -1, -1, -1, -1],
            [EatWS, Lt, -1, -1, -1, -1, -1],
        ];
        self.xmldecl_possible = true;
        let mut state = Init;
        loop {
            match state {
                Comment => {
                    state = CommentR;
                }
                PInstr => {
                    self.xmldecl_possible = false;
                    state = PInstrR;
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_ERRORPARSINGELEMENT);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'<') {
                InpLt
            } else if self.c == u16::from(b'?') {
                InpQm
            } else if self.c == u16::from(b'!') {
                InpEm
            } else if self.c == u16::from(b'D') {
                InpD
            } else if self.c == u16::from(b'-') {
                InpDash
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                EatWS => {
                    self.xmldecl_possible = false;
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Lt => {
                    self.next();
                }
                Em => {
                    self.xmldecl_possible = false;
                    self.next();
                }
                DocType => {
                    if !self.parse_doctype() {
                        return false;
                    }
                }
                Comment | CommentR => {
                    if !self.parse_comment() {
                        return false;
                    }
                }
                PInstr | PInstrR => {
                    self.parse_pi_xmldecl = self.xmldecl_possible;
                    if !self.parse_pi() {
                        return false;
                    }
                }
                _ => {}
            }
        }
    }

    fn parse_element(&mut self) -> bool {
        const Init: i8 = 0;
        const ReadName: i8 = 1;
        const Ws1: i8 = 2;
        const STagEnd: i8 = 3;
        const STagEnd2: i8 = 4;
        const ETagBegin: i8 = 5;
        const ETagBegin2: i8 = 6;
        const Ws2: i8 = 7;
        const EmptyTag: i8 = 8;
        const Attrib: i8 = 9;
        const AttribPro: i8 = 10;
        const Ws3: i8 = 11;
        const Done: i8 = 12;
        const InpWs: usize = 0;
        const InpNameBe: usize = 1;
        const InpGt: usize = 2;
        const InpSlash: usize = 3;
        const InpUnknown: usize = 4;
        static TABLE: [[i8; 5]; 12] = [
            [-1, ReadName, -1, -1, -1],
            [Ws1, Attrib, STagEnd, EmptyTag, -1],
            [-1, Attrib, STagEnd, EmptyTag, -1],
            [STagEnd2, STagEnd2, STagEnd2, STagEnd2, STagEnd2],
            [-1, -1, -1, ETagBegin, -1],
            [-1, ETagBegin2, -1, -1, -1],
            [Ws2, -1, Done, -1, -1],
            [-1, -1, Done, -1, -1],
            [-1, -1, Done, -1, -1],
            [Ws3, Attrib, STagEnd, EmptyTag, -1],
            [Ws3, Attrib, STagEnd, EmptyTag, -1],
            [-1, Attrib, STagEnd, EmptyTag, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                ReadName => {
                    self.tags.push(self.name());
                    self.attributes.0.clear();
                }
                ETagBegin2 => {
                    if !self.process_element_etag_begin2() {
                        return false;
                    }
                }
                Attrib => {
                    self.process_element_attribute();
                    state = AttribPro;
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_ERRORPARSINGELEMENT);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if name_char(self.c) == NameChar::NameBeginning {
                InpNameBe
            } else if self.c == u16::from(b'>') {
                InpGt
            } else if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'/') {
                InpSlash
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                ReadName => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Ws1 | Ws2 | Ws3 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                STagEnd => {
                    if !self.report_start_element() {
                        return false;
                    }
                    self.next();
                }
                STagEnd2 => {
                    if !self.parse_content() {
                        return false;
                    }
                }
                ETagBegin => {
                    self.next();
                }
                ETagBegin2 => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                EmptyTag => {
                    if self.tags.is_empty() {
                        self.report_parse_error(XMLERR_TAGMISMATCH);
                        return false;
                    }
                    if !self.process_element_empty_tag() {
                        return false;
                    }
                    self.next();
                }
                Attrib | AttribPro => {
                    if !self.parse_attribute() {
                        return false;
                    }
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_content(&mut self) -> bool {
        const Init: i8 = 0;
        const ChD: i8 = 1;
        const ChD1: i8 = 2;
        const ChD2: i8 = 3;
        const Ref: i8 = 4;
        const Lt: i8 = 5;
        const PInstr: i8 = 6;
        const PInstrR: i8 = 7;
        const Elem: i8 = 8;
        const Em: i8 = 9;
        const Com: i8 = 10;
        const ComR: i8 = 11;
        const CDS: i8 = 12;
        const CDS1: i8 = 13;
        const CDS2: i8 = 14;
        const CDS3: i8 = 15;
        const Done: i8 = 16;
        const InpLt: usize = 0;
        const InpGt: usize = 1;
        const InpSlash: usize = 2;
        const InpQMark: usize = 3;
        const InpEMark: usize = 4;
        const InpAmp: usize = 5;
        const InpDash: usize = 6;
        const InpOpenB: usize = 7;
        const InpCloseB: usize = 8;
        const InpUnknown: usize = 9;
        // the input of each character class (Qt's `mapCLT2FSMChar`: white space, %, &, >, <, /, ?, !, -, ], [, =, ", ', others)
        static CLASS_TO_INPUT: [usize; 15] = [
            InpUnknown, InpUnknown, InpAmp, InpGt, InpLt, InpSlash, InpQMark, InpEMark, InpDash,
            InpCloseB, InpOpenB, InpUnknown, InpUnknown, InpUnknown, InpUnknown,
        ];
        static TABLE: [[i8; 10]; 16] = [
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD1, ChD],
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD1, ChD],
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD2, ChD],
            [Lt, -1, ChD, ChD, ChD, Ref, ChD, ChD, ChD2, ChD],
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD, ChD],
            [-1, -1, Done, PInstr, Em, -1, -1, -1, -1, Elem],
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD, ChD],
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD, ChD],
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD, ChD],
            [-1, -1, -1, -1, -1, -1, Com, CDS, -1, -1],
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD, ChD],
            [Lt, ChD, ChD, ChD, ChD, Ref, ChD, ChD, ChD, ChD],
            [CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS2, CDS1],
            [CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS2, CDS1],
            [CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS3, CDS1],
            [CDS1, Init, CDS1, CDS1, CDS1, CDS1, CDS1, CDS1, CDS3, CDS1],
        ];
        self.content_char_data_read = false;
        let mut state = Init;
        loop {
            match state {
                Ref => {
                    if !self.content_char_data_read {
                        self.content_char_data_read = self.parse_reference_char_data_read;
                    }
                }
                PInstr => {
                    state = PInstrR;
                }
                Com => {
                    state = ComR;
                }
                CDS => {
                    self.string_clear();
                }
                CDS2 => {
                    if !self.at_end() && self.c != u16::from(b']') {
                        self.string_add_c(u16::from(b']'));
                    }
                }
                CDS3 => {
                    if !self.at_end() {
                        if self.c == u16::from(b'>') {
                            if !self.report_characters() {
                                return false;
                            }
                        } else if self.c == u16::from(b']') {
                            self.string_add_c(u16::from(b']'));
                        } else {
                            self.string_add_c(u16::from(b']'));
                            self.string_add_c(u16::from(b']'));
                        }
                    }
                }
                Done => {
                    if self.content_char_data_read && !self.report_characters() {
                        return false;
                    }
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_ERRORPARSINGCONTENT);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if self.c >> 8 != 0 {
                InpUnknown
            } else {
                CLASS_TO_INPUT[clt(self.c)]
            };
            state = TABLE[state as usize][input];
            match state {
                Init => {
                    self.next();
                }
                ChD => {
                    if !self.content_char_data_read {
                        self.content_char_data_read = true;
                        self.string_clear();
                    }
                    self.take_run();
                    self.string_add_c(self.c);
                    self.next();
                }
                ChD1 => {
                    if !self.content_char_data_read {
                        self.content_char_data_read = true;
                        self.string_clear();
                    }
                    self.string_add_c(self.c);
                    self.next();
                }
                ChD2 => {
                    self.string_add_c(self.c);
                    self.next();
                }
                Ref => {
                    if !self.content_char_data_read {
                        self.string_clear();
                        self.parse_reference_context = Context::InContent;
                        if !self.parse_reference() {
                            return false;
                        }
                    } else {
                        self.parse_reference_context = Context::InContent;
                        if !self.parse_reference() {
                            return false;
                        }
                    }
                }
                Lt => {
                    if self.content_char_data_read && !self.report_characters() {
                        return false;
                    }
                    self.content_char_data_read = false;
                    self.next();
                }
                PInstr | PInstrR => {
                    self.parse_pi_xmldecl = false;
                    if !self.parse_pi() {
                        return false;
                    }
                }
                Elem => {
                    if !self.parse_element() {
                        return false;
                    }
                }
                Em => {
                    self.next();
                }
                Com | ComR => {
                    if !self.parse_comment() {
                        return false;
                    }
                }
                CDS => {
                    self.parse_string_s = "[CDATA[";
                    if !self.parse_string() {
                        return false;
                    }
                }
                CDS1 => {
                    self.string_add_c(self.c);
                    self.next();
                }
                CDS2 => {
                    self.next();
                }
                CDS3 => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_misc(&mut self) -> bool {
        const Init: i8 = 0;
        const Lt: i8 = 1;
        const Comment: i8 = 2;
        const eatWS: i8 = 3;
        const PInstr: i8 = 4;
        const Comment2: i8 = 5;
        const InpWs: usize = 0;
        const InpLt: usize = 1;
        const InpQm: usize = 2;
        const InpEm: usize = 3;
        const InpUnknown: usize = 4;
        static TABLE: [[i8; 5]; 3] = [
            [eatWS, Lt, -1, -1, -1],
            [-1, -1, PInstr, Comment, -1],
            [-1, -1, -1, -1, Comment2],
        ];
        let mut state = Init;
        loop {
            match state {
                eatWS => {
                    return true;
                }
                PInstr => {
                    return true;
                }
                Comment2 => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'<') {
                InpLt
            } else if self.c == u16::from(b'?') {
                InpQm
            } else if self.c == u16::from(b'!') {
                InpEm
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                eatWS => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Lt => {
                    self.next();
                }
                PInstr => {
                    self.parse_pi_xmldecl = false;
                    if !self.parse_pi() {
                        return false;
                    }
                }
                Comment => {
                    self.next();
                }
                Comment2 => {
                    if !self.parse_comment() {
                        return false;
                    }
                }
                _ => {}
            }
        }
    }

    fn parse_pi(&mut self) -> bool {
        const Init: i8 = 0;
        const QmI: i8 = 1;
        const Name: i8 = 2;
        const XMLDecl: i8 = 3;
        const Ws1: i8 = 4;
        const PInstr: i8 = 5;
        const Ws2: i8 = 6;
        const Version: i8 = 7;
        const Ws3: i8 = 8;
        const EorSD: i8 = 9;
        const Ws4: i8 = 10;
        const SD: i8 = 11;
        const Ws5: i8 = 12;
        const ADone: i8 = 13;
        const Char: i8 = 14;
        const Qm: i8 = 15;
        const Done: i8 = 16;
        const InpWs: usize = 0;
        const InpNameBe: usize = 1;
        const InpGt: usize = 2;
        const InpQm: usize = 3;
        const InpUnknown: usize = 4;
        static TABLE: [[i8; 5]; 16] = [
            [-1, -1, -1, QmI, -1],
            [-1, Name, -1, -1, -1],
            [-1, -1, -1, -1, -1],
            [Ws1, -1, -1, -1, -1],
            [-1, Version, -1, -1, -1],
            [Ws2, -1, -1, Qm, -1],
            [Char, Char, Char, Qm, Char],
            [Ws3, -1, -1, ADone, -1],
            [-1, EorSD, -1, ADone, -1],
            [Ws4, -1, -1, ADone, -1],
            [-1, SD, -1, ADone, -1],
            [Ws5, -1, -1, ADone, -1],
            [-1, -1, -1, ADone, -1],
            [-1, -1, Done, -1, -1],
            [Char, Char, Char, Qm, Char],
            [Char, Char, Done, Qm, Char],
        ];
        let mut state = Init;
        loop {
            match state {
                Name => {
                    if text(&self.name_value).to_lowercase() == "xml" {
                        if self.parse_pi_xmldecl && self.name_is("xml") {
                            state = XMLDecl;
                        } else {
                            self.report_parse_error(XMLERR_INVALIDNAMEFORPI);
                            return false;
                        }
                    } else {
                        state = PInstr;
                        self.string_clear();
                    }
                }
                Version => {
                    if !self.name_is("version") {
                        self.report_parse_error(XMLERR_VERSIONEXPECTED);
                        return false;
                    }
                    self.xml_version = self.string();
                }
                EorSD => {
                    if self.name_is("standalone") {
                        if self.string_is("yes") {
                            self.standalone = Standalone::Yes;
                        } else if self.string_is("no") {
                            self.standalone = Standalone::No;
                        } else {
                            self.report_parse_error(XMLERR_WRONGVALUEFORSDECL);
                            return false;
                        }
                    } else if self.name_is("encoding") {
                        self.encoding = self.string();
                    } else {
                        self.report_parse_error(XMLERR_EDECLORSDDECLEXPECTED);
                        return false;
                    }
                }
                SD => {
                    if !self.name_is("standalone") {
                        self.report_parse_error(XMLERR_SDDECLEXPECTED);
                        return false;
                    }
                    if self.string_is("yes") {
                        self.standalone = Standalone::Yes;
                    } else if self.string_is("no") {
                        self.standalone = Standalone::No;
                    } else {
                        self.report_parse_error(XMLERR_WRONGVALUEFORSDECL);
                        return false;
                    }
                }
                Qm => {
                    if !self.at_end() && self.c != u16::from(b'>') {
                        self.string_add_c(u16::from(b'?'));
                    }
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if name_char(self.c) == NameChar::NameBeginning {
                InpNameBe
            } else if self.c == u16::from(b'>') {
                InpGt
            } else if self.c == u16::from(b'?') {
                InpQm
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                QmI => {
                    self.next();
                }
                Name => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Ws1 | Ws2 | Ws3 | Ws4 | Ws5 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Version => {
                    if !self.parse_attribute() {
                        return false;
                    }
                }
                EorSD => {
                    if !self.parse_attribute() {
                        return false;
                    }
                }
                SD => {
                    if self.standalone != Standalone::Unknown {
                        self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                        return false;
                    }
                    if !self.parse_attribute() {
                        return false;
                    }
                }
                ADone => {
                    self.next();
                }
                Char => {
                    self.string_add_c(self.c);
                    self.next();
                }
                Qm => {
                    self.next();
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_doctype(&mut self) -> bool {
        const Init: i8 = 0;
        const Doctype: i8 = 1;
        const Ws1: i8 = 2;
        const Doctype2: i8 = 3;
        const Ws2: i8 = 4;
        const Sys: i8 = 5;
        const Ws3: i8 = 6;
        const MP: i8 = 7;
        const MPR: i8 = 8;
        const PER: i8 = 9;
        const Mup: i8 = 10;
        const Ws4: i8 = 11;
        const MPE: i8 = 12;
        const Done: i8 = 13;
        const InpWs: usize = 0;
        const InpD: usize = 1;
        const InpS: usize = 2;
        const InpOB: usize = 3;
        const InpCB: usize = 4;
        const InpPer: usize = 5;
        const InpGt: usize = 6;
        const InpUnknown: usize = 7;
        static TABLE: [[i8; 8]; 13] = [
            [-1, Doctype, -1, -1, -1, -1, -1, -1],
            [Ws1, -1, -1, -1, -1, -1, -1, -1],
            [-1, Doctype2, Doctype2, -1, -1, -1, -1, Doctype2],
            [Ws2, -1, Sys, MP, -1, -1, Done, -1],
            [-1, -1, Sys, MP, -1, -1, Done, -1],
            [Ws3, -1, -1, MP, -1, -1, Done, -1],
            [-1, -1, -1, MP, -1, -1, Done, -1],
            [-1, -1, -1, -1, MPE, PER, -1, Mup],
            [-1, -1, -1, -1, MPE, PER, -1, Mup],
            [Ws4, -1, -1, -1, MPE, PER, -1, Mup],
            [Ws4, -1, -1, -1, MPE, PER, -1, Mup],
            [-1, -1, -1, -1, MPE, PER, -1, Mup],
            [-1, -1, -1, -1, -1, -1, Done, -1],
        ];
        self.system_id.clear();
        self.public_id.clear();
        let mut state = Init;
        loop {
            match state {
                Doctype2 => {
                    self.doctype = self.name();
                }
                MP => {
                    state = MPR;
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_ERRORPARSINGDOCTYPE);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'D') {
                InpD
            } else if self.c == u16::from(b'S') {
                InpS
            } else if self.c == u16::from(b'P') {
                InpS
            } else if self.c == u16::from(b'[') {
                InpOB
            } else if self.c == u16::from(b']') {
                InpCB
            } else if self.c == u16::from(b'%') {
                InpPer
            } else if self.c == u16::from(b'>') {
                InpGt
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Doctype => {
                    self.parse_string_s = "DOCTYPE";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Ws1 | Ws2 | Ws3 | Ws4 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Doctype2 => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Sys => {
                    self.parse_external_id_allow_public_id = false;
                    if !self.parse_external_id() {
                        return false;
                    }
                }
                MP | MPR => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                PER => {
                    self.parse_pe_reference_context = Context::InDTD;
                    if !self.parse_pe_reference() {
                        return false;
                    }
                }
                Mup => {
                    if self.parameter_entities.len() > DTD_RECURSION_LIMIT {
                        self.report_parse_error(&format!(
                            "DTD parsing exceeded recursion limit of {DTD_RECURSION_LIMIT}."
                        ));
                        return false;
                    }
                    if !self.parse_markupdecl() {
                        return false;
                    }
                }
                MPE => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_external_id(&mut self) -> bool {
        const Init: i8 = 0;
        const Sys: i8 = 1;
        const SysWS: i8 = 2;
        const SysSQ: i8 = 3;
        const SysSQ2: i8 = 4;
        const SysDQ: i8 = 5;
        const SysDQ2: i8 = 6;
        const Pub: i8 = 7;
        const PubWS: i8 = 8;
        const PubSQ: i8 = 9;
        const PubSQ2: i8 = 10;
        const PubDQ: i8 = 11;
        const PubDQ2: i8 = 12;
        const PubE: i8 = 13;
        const PubWS2: i8 = 14;
        const PDone: i8 = 15;
        const Done: i8 = 16;
        const InpSQ: usize = 0;
        const InpDQ: usize = 1;
        const InpS: usize = 2;
        const InpP: usize = 3;
        const InpWs: usize = 4;
        const InpUnknown: usize = 5;
        static TABLE: [[i8; 6]; 15] = [
            [-1, -1, Sys, Pub, -1, -1],
            [-1, -1, -1, -1, SysWS, -1],
            [SysSQ, SysDQ, -1, -1, -1, -1],
            [Done, SysSQ2, SysSQ2, SysSQ2, SysSQ2, SysSQ2],
            [Done, SysSQ2, SysSQ2, SysSQ2, SysSQ2, SysSQ2],
            [SysDQ2, Done, SysDQ2, SysDQ2, SysDQ2, SysDQ2],
            [SysDQ2, Done, SysDQ2, SysDQ2, SysDQ2, SysDQ2],
            [-1, -1, -1, -1, PubWS, -1],
            [PubSQ, PubDQ, -1, -1, -1, -1],
            [PubE, -1, PubSQ2, PubSQ2, PubSQ2, PubSQ2],
            [PubE, -1, PubSQ2, PubSQ2, PubSQ2, PubSQ2],
            [-1, PubE, PubDQ2, PubDQ2, PubDQ2, PubDQ2],
            [-1, PubE, PubDQ2, PubDQ2, PubDQ2, PubDQ2],
            [PDone, PDone, PDone, PDone, PubWS2, PDone],
            [SysSQ, SysDQ, PDone, PDone, PDone, PDone],
        ];
        self.system_id.clear();
        self.public_id.clear();
        let mut state = Init;
        loop {
            match state {
                PDone => {
                    if self.parse_external_id_allow_public_id {
                        self.public_id = self.string();
                        return true;
                    } else {
                        self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                        return false;
                    }
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'\'') {
                InpSQ
            } else if self.c == u16::from(b'"') {
                InpDQ
            } else if self.c == u16::from(b'S') {
                InpS
            } else if self.c == u16::from(b'P') {
                InpP
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Sys => {
                    self.parse_string_s = "SYSTEM";
                    if !self.parse_string() {
                        return false;
                    }
                }
                SysWS => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                SysSQ | SysDQ => {
                    self.string_clear();
                    self.next();
                }
                SysSQ2 | SysDQ2 => {
                    self.string_add_c(self.c);
                    self.next();
                }
                Pub => {
                    self.parse_string_s = "PUBLIC";
                    if !self.parse_string() {
                        return false;
                    }
                }
                PubWS => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                PubSQ | PubDQ => {
                    self.string_clear();
                    self.next();
                }
                PubSQ2 | PubDQ2 => {
                    self.string_add_c(self.c);
                    self.next();
                }
                PubE => {
                    self.next();
                }
                PubWS2 => {
                    self.public_id = self.string();
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Done => {
                    self.system_id = self.string();
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_markupdecl(&mut self) -> bool {
        const Init: i8 = 0;
        const Lt: i8 = 1;
        const Em: i8 = 2;
        const CE: i8 = 3;
        const Qm: i8 = 4;
        const Dash: i8 = 5;
        const CA: i8 = 6;
        const CEL: i8 = 7;
        const CEN: i8 = 8;
        const CN: i8 = 9;
        const Done: i8 = 10;
        const InpLt: usize = 0;
        const InpQm: usize = 1;
        const InpEm: usize = 2;
        const InpDash: usize = 3;
        const InpA: usize = 4;
        const InpE: usize = 5;
        const InpL: usize = 6;
        const InpN: usize = 7;
        const InpUnknown: usize = 8;
        static TABLE: [[i8; 9]; 4] = [
            [Lt, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, Qm, Em, -1, -1, -1, -1, -1, -1],
            [-1, -1, -1, Dash, CA, CE, -1, CN, -1],
            [-1, -1, -1, -1, -1, -1, CEL, CEN, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                Qm => {
                    return true;
                }
                Dash => {
                    return true;
                }
                CA => {
                    return true;
                }
                CEL => {
                    return true;
                }
                CEN => {
                    return true;
                }
                CN => {
                    return true;
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_LETTEREXPECTED);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if self.c == u16::from(b'<') {
                InpLt
            } else if self.c == u16::from(b'?') {
                InpQm
            } else if self.c == u16::from(b'!') {
                InpEm
            } else if self.c == u16::from(b'-') {
                InpDash
            } else if self.c == u16::from(b'A') {
                InpA
            } else if self.c == u16::from(b'E') {
                InpE
            } else if self.c == u16::from(b'L') {
                InpL
            } else if self.c == u16::from(b'N') {
                InpN
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Lt => {
                    self.next();
                }
                Em => {
                    self.next();
                }
                CE => {
                    self.next();
                }
                Qm => {
                    self.parse_pi_xmldecl = false;
                    if !self.parse_pi() {
                        return false;
                    }
                }
                Dash => {
                    if !self.parse_comment() {
                        return false;
                    }
                }
                CA => {
                    if !self.parse_attlist_decl() {
                        return false;
                    }
                }
                CEL => {
                    if !self.parse_element_decl() {
                        return false;
                    }
                }
                CEN => {
                    if !self.parse_entity_decl() {
                        return false;
                    }
                }
                CN => {
                    if !self.parse_notation_decl() {
                        return false;
                    }
                }
                _ => {}
            }
        }
    }

    fn parse_pe_reference(&mut self) -> bool {
        const Init: i8 = 0;
        const Next: i8 = 1;
        const Name: i8 = 2;
        const NameR: i8 = 3;
        const Done: i8 = 4;
        const InpSemi: usize = 0;
        const InpPer: usize = 1;
        const InpUnknown: usize = 2;
        static TABLE: [[i8; 3]; 4] = [
            [-1, Next, -1],
            [-1, -1, Name],
            [Done, -1, -1],
            [Done, -1, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                Name => {
                    let name = self.reference();
                    // an external or unknown parameter entity is skipped (no entity resolver)
                    if let Some(value) = self.parameter_entities.get(&name).cloned() {
                        let ok = match self.parse_pe_reference_context {
                            Context::InEntityValue => self.insert_xml_ref(value, true),
                            Context::InDTD => {
                                let mut spaced = vec![0x20];
                                spaced.extend(value);
                                spaced.push(0x20);
                                self.insert_xml_ref(spaced, false)
                            }
                            _ => true,
                        };
                        if !ok {
                            return false;
                        }
                    }

                    state = NameR;
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_LETTEREXPECTED);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if self.c == u16::from(b';') {
                InpSemi
            } else if self.c == u16::from(b'%') {
                InpPer
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Next => {
                    self.next();
                }
                Name | NameR => {
                    self.parse_name_use_ref = true;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_attlist_decl(&mut self) -> bool {
        const Init: i8 = 0;
        const Attlist: i8 = 1;
        const Ws: i8 = 2;
        const Name: i8 = 3;
        const Ws1: i8 = 4;
        const Attdef: i8 = 5;
        const Ws2: i8 = 6;
        const Atttype: i8 = 7;
        const Ws3: i8 = 8;
        const DDecH: i8 = 9;
        const DefReq: i8 = 10;
        const DefImp: i8 = 11;
        const DefFix: i8 = 12;
        const Attval: i8 = 13;
        const Ws4: i8 = 14;
        const Done: i8 = 15;
        const InpWs: usize = 0;
        const InpGt: usize = 1;
        const InpHash: usize = 2;
        const InpA: usize = 3;
        const InpI: usize = 4;
        const InpF: usize = 5;
        const InpR: usize = 6;
        const InpUnknown: usize = 7;
        static TABLE: [[i8; 8]; 15] = [
            [-1, -1, -1, Attlist, -1, -1, -1, -1],
            [Ws, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, -1, Name, Name, Name, Name, Name],
            [Ws1, Done, Attdef, Attdef, Attdef, Attdef, Attdef, Attdef],
            [-1, Done, Attdef, Attdef, Attdef, Attdef, Attdef, Attdef],
            [Ws2, -1, -1, -1, -1, -1, -1, -1],
            [
                -1, Atttype, Atttype, Atttype, Atttype, Atttype, Atttype, Atttype,
            ],
            [Ws3, -1, -1, -1, -1, -1, -1, -1],
            [-1, Attval, DDecH, Attval, Attval, Attval, Attval, Attval],
            [-1, -1, -1, -1, DefImp, DefFix, DefReq, -1],
            [Ws4, Ws4, -1, -1, -1, -1, -1, -1],
            [Ws4, Ws4, -1, -1, -1, -1, -1, -1],
            [Ws3, -1, -1, -1, -1, -1, -1, -1],
            [Ws4, Ws4, -1, -1, -1, -1, -1, -1],
            [-1, Done, Attdef, Attdef, Attdef, Attdef, Attdef, Attdef],
        ];
        let mut state = Init;
        loop {
            match state {
                Name => {
                    self.att_decl_ename = self.name();
                }
                Attdef => {
                    self.att_decl_aname = self.name();
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_LETTEREXPECTED);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'>') {
                InpGt
            } else if self.c == u16::from(b'#') {
                InpHash
            } else if self.c == u16::from(b'A') {
                InpA
            } else if self.c == u16::from(b'I') {
                InpI
            } else if self.c == u16::from(b'F') {
                InpF
            } else if self.c == u16::from(b'R') {
                InpR
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Attlist => {
                    self.parse_string_s = "ATTLIST";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Ws | Ws1 | Ws2 | Ws3 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Name => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Attdef => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Atttype => {
                    if !self.parse_att_type() {
                        return false;
                    }
                }
                DDecH => {
                    self.next();
                }
                DefReq => {
                    self.parse_string_s = "REQUIRED";
                    if !self.parse_string() {
                        return false;
                    }
                }
                DefImp => {
                    self.parse_string_s = "IMPLIED";
                    if !self.parse_string() {
                        return false;
                    }
                }
                DefFix => {
                    self.parse_string_s = "FIXED";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Attval => {
                    if !self.parse_att_value() {
                        return false;
                    }
                }
                Ws4 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_att_type(&mut self) -> bool {
        const Init: i8 = 0;
        const ST: i8 = 1;
        const TTI: i8 = 2;
        const TTI2: i8 = 3;
        const TTI3: i8 = 4;
        const TTE: i8 = 5;
        const TTEY: i8 = 6;
        const TTEI: i8 = 7;
        const N: i8 = 8;
        const TTNM: i8 = 9;
        const TTNM2: i8 = 10;
        const NO: i8 = 11;
        const NO2: i8 = 12;
        const NO3: i8 = 13;
        const NOName: i8 = 14;
        const NO4: i8 = 15;
        const EN: i8 = 16;
        const ENNmt: i8 = 17;
        const EN2: i8 = 18;
        const ADone: i8 = 19;
        const Done: i8 = 20;
        const InpWs: usize = 0;
        const InpOp: usize = 1;
        const InpCp: usize = 2;
        const InpPipe: usize = 3;
        const InpC: usize = 4;
        const InpE: usize = 5;
        const InpI: usize = 6;
        const InpM: usize = 7;
        const InpN: usize = 8;
        const InpO: usize = 9;
        const InpR: usize = 10;
        const InpS: usize = 11;
        const InpY: usize = 12;
        const InpUnknown: usize = 13;
        static TABLE: [[i8; 14]; 19] = [
            [-1, EN, -1, -1, ST, TTE, TTI, -1, N, -1, -1, -1, -1, -1],
            [
                Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done,
            ],
            [
                Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, TTI2, Done, Done, Done,
            ],
            [
                Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, TTI3, Done, Done,
            ],
            [
                Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done,
            ],
            [-1, -1, -1, -1, -1, -1, TTEI, -1, -1, -1, -1, -1, TTEY, -1],
            [
                Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done,
            ],
            [
                Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done,
            ],
            [-1, -1, -1, -1, -1, -1, -1, TTNM, -1, NO, -1, -1, -1, -1],
            [
                Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, TTNM2, Done, Done,
            ],
            [
                Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done, Done,
            ],
            [NO2, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, NO3, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [
                NOName, NOName, NOName, NOName, NOName, NOName, NOName, NOName, NOName, NOName,
                NOName, NOName, NOName, NOName,
            ],
            [NO4, -1, ADone, NO3, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, ADone, NO3, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [
                -1, -1, ENNmt, -1, ENNmt, ENNmt, ENNmt, ENNmt, ENNmt, ENNmt, ENNmt, ENNmt, ENNmt,
                ENNmt,
            ],
            [EN2, -1, ADone, EN, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, ADone, EN, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                ADone => {
                    return true;
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_LETTEREXPECTED);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'(') {
                InpOp
            } else if self.c == u16::from(b')') {
                InpCp
            } else if self.c == u16::from(b'|') {
                InpPipe
            } else if self.c == u16::from(b'C') {
                InpC
            } else if self.c == u16::from(b'E') {
                InpE
            } else if self.c == u16::from(b'I') {
                InpI
            } else if self.c == u16::from(b'M') {
                InpM
            } else if self.c == u16::from(b'N') {
                InpN
            } else if self.c == u16::from(b'O') {
                InpO
            } else if self.c == u16::from(b'R') {
                InpR
            } else if self.c == u16::from(b'S') {
                InpS
            } else if self.c == u16::from(b'Y') {
                InpY
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                ST => {
                    self.parse_string_s = "CDATA";
                    if !self.parse_string() {
                        return false;
                    }
                }
                TTI => {
                    self.parse_string_s = "ID";
                    if !self.parse_string() {
                        return false;
                    }
                }
                TTI2 => {
                    self.parse_string_s = "REF";
                    if !self.parse_string() {
                        return false;
                    }
                }
                TTI3 => {
                    self.next();
                }
                TTE => {
                    self.parse_string_s = "ENTIT";
                    if !self.parse_string() {
                        return false;
                    }
                }
                TTEY => {
                    self.next();
                }
                TTEI => {
                    self.parse_string_s = "IES";
                    if !self.parse_string() {
                        return false;
                    }
                }
                N => {
                    self.next();
                }
                TTNM => {
                    self.parse_string_s = "MTOKEN";
                    if !self.parse_string() {
                        return false;
                    }
                }
                TTNM2 => {
                    self.next();
                }
                NO => {
                    self.parse_string_s = "OTATION";
                    if !self.parse_string() {
                        return false;
                    }
                }
                NO2 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                NO3 => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                NOName => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                NO4 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                EN => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                ENNmt => {
                    if !self.parse_nmtoken() {
                        return false;
                    }
                }
                EN2 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                ADone => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_att_value(&mut self) -> bool {
        const Init: i8 = 0;
        const Dq: i8 = 1;
        const DqRef: i8 = 2;
        const DqC: i8 = 3;
        const Sq: i8 = 4;
        const SqRef: i8 = 5;
        const SqC: i8 = 6;
        const Done: i8 = 7;
        const InpDq: usize = 0;
        const InpSq: usize = 1;
        const InpAmp: usize = 2;
        const InpLt: usize = 3;
        const InpUnknown: usize = 4;
        static TABLE: [[i8; 5]; 7] = [
            [Dq, Sq, -1, -1, -1],
            [Done, DqC, DqRef, -1, DqC],
            [Done, DqC, DqRef, -1, DqC],
            [Done, DqC, DqRef, -1, DqC],
            [SqC, Done, SqRef, -1, SqC],
            [SqC, Done, SqRef, -1, SqC],
            [SqC, Done, SqRef, -1, SqC],
        ];
        let mut state = Init;
        loop {
            match state {
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if self.c == u16::from(b'"') {
                InpDq
            } else if self.c == u16::from(b'\'') {
                InpSq
            } else if self.c == u16::from(b'&') {
                InpAmp
            } else if self.c == u16::from(b'<') {
                InpLt
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Dq | Sq => {
                    self.string_clear();
                    self.next();
                }
                DqRef | SqRef => {
                    self.parse_reference_context = Context::InAttributeValue;
                    if !self.parse_reference() {
                        return false;
                    }
                }
                DqC | SqC => {
                    self.string_add_c(self.c);
                    self.next();
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_element_decl(&mut self) -> bool {
        const Init: i8 = 0;
        const Elem: i8 = 1;
        const Ws1: i8 = 2;
        const Nam: i8 = 3;
        const Ws2: i8 = 4;
        const Empty: i8 = 5;
        const Any: i8 = 6;
        const Cont: i8 = 7;
        const Mix: i8 = 8;
        const Mix2: i8 = 9;
        const Mix3: i8 = 10;
        const MixN1: i8 = 11;
        const MixN2: i8 = 12;
        const MixN3: i8 = 13;
        const MixN4: i8 = 14;
        const Cp: i8 = 15;
        const Cp2: i8 = 16;
        const WsD: i8 = 17;
        const Done: i8 = 18;
        const InpWs: usize = 0;
        const InpGt: usize = 1;
        const InpPipe: usize = 2;
        const InpOp: usize = 3;
        const InpCp: usize = 4;
        const InpHash: usize = 5;
        const InpQm: usize = 6;
        const InpAst: usize = 7;
        const InpPlus: usize = 8;
        const InpA: usize = 9;
        const InpE: usize = 10;
        const InpL: usize = 11;
        const InpUnknown: usize = 12;
        static TABLE: [[i8; 13]; 18] = [
            [-1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, Elem, -1],
            [Ws1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, -1, -1, -1, -1, -1, -1, -1, Nam, Nam, Nam, Nam],
            [Ws2, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, -1, Cont, -1, -1, -1, -1, -1, Any, Empty, -1, -1],
            [WsD, Done, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [WsD, Done, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, -1, Cp, Cp, Mix, -1, -1, -1, Cp, Cp, Cp, Cp],
            [Mix2, -1, MixN1, -1, Mix3, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, MixN1, -1, Mix3, -1, -1, -1, -1, -1, -1, -1, -1],
            [WsD, Done, -1, -1, -1, -1, -1, WsD, -1, -1, -1, -1, -1],
            [
                -1, -1, -1, -1, -1, -1, -1, -1, -1, MixN2, MixN2, MixN2, MixN2,
            ],
            [MixN3, -1, MixN1, -1, MixN4, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, MixN1, -1, MixN4, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, -1, -1, -1, -1, -1, -1, WsD, -1, -1, -1, -1, -1],
            [WsD, Done, -1, -1, -1, -1, Cp2, Cp2, Cp2, -1, -1, -1, -1],
            [WsD, Done, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
            [-1, Done, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'>') {
                InpGt
            } else if self.c == u16::from(b'|') {
                InpPipe
            } else if self.c == u16::from(b'(') {
                InpOp
            } else if self.c == u16::from(b')') {
                InpCp
            } else if self.c == u16::from(b'#') {
                InpHash
            } else if self.c == u16::from(b'?') {
                InpQm
            } else if self.c == u16::from(b'*') {
                InpAst
            } else if self.c == u16::from(b'+') {
                InpPlus
            } else if self.c == u16::from(b'A') {
                InpA
            } else if self.c == u16::from(b'E') {
                InpE
            } else if self.c == u16::from(b'L') {
                InpL
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Elem => {
                    self.parse_string_s = "LEMENT";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Ws1 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Nam => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Ws2 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Empty => {
                    self.parse_string_s = "EMPTY";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Any => {
                    self.parse_string_s = "ANY";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Cont => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                Mix => {
                    self.parse_string_s = "#PCDATA";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Mix2 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Mix3 => {
                    self.next();
                }
                MixN1 => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                MixN2 => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                MixN3 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                MixN4 => {
                    self.next();
                }
                Cp => {
                    if !self.parse_choice_seq() {
                        return false;
                    }
                }
                Cp2 => {
                    self.next();
                }
                WsD => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_notation_decl(&mut self) -> bool {
        const Init: i8 = 0;
        const Not: i8 = 1;
        const Ws1: i8 = 2;
        const Nam: i8 = 3;
        const Ws2: i8 = 4;
        const ExtID: i8 = 5;
        const ExtIDR: i8 = 6;
        const Ws3: i8 = 7;
        const Done: i8 = 8;
        const InpWs: usize = 0;
        const InpGt: usize = 1;
        const InpN: usize = 2;
        const InpUnknown: usize = 3;
        static TABLE: [[i8; 4]; 8] = [
            [-1, -1, Not, -1],
            [Ws1, -1, -1, -1],
            [-1, -1, Nam, Nam],
            [Ws2, Done, -1, -1],
            [-1, Done, ExtID, ExtID],
            [Ws3, Done, -1, -1],
            [Ws3, Done, -1, -1],
            [-1, Done, -1, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                ExtID => {
                    state = ExtIDR;
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'>') {
                InpGt
            } else if self.c == u16::from(b'N') {
                InpN
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Not => {
                    self.parse_string_s = "NOTATION";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Ws1 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Nam => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Ws2 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                ExtID | ExtIDR => {
                    self.parse_external_id_allow_public_id = true;
                    if !self.parse_external_id() {
                        return false;
                    }
                }
                Ws3 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_choice_seq(&mut self) -> bool {
        const Init: i8 = 0;
        const Ws1: i8 = 1;
        const CoS: i8 = 2;
        const Ws2: i8 = 3;
        const More: i8 = 4;
        const Name: i8 = 5;
        const Done: i8 = 6;
        const InpWs: usize = 0;
        const InpOp: usize = 1;
        const InpCp: usize = 2;
        const InpQm: usize = 3;
        const InpAst: usize = 4;
        const InpPlus: usize = 5;
        const InpPipe: usize = 6;
        const InpComm: usize = 7;
        const InpUnknown: usize = 8;
        static TABLE: [[i8; 9]; 6] = [
            [-1, Ws1, -1, -1, -1, -1, -1, -1, Name],
            [-1, CoS, -1, -1, -1, -1, -1, -1, CoS],
            [Ws2, -1, Done, Ws2, Ws2, Ws2, More, More, -1],
            [-1, -1, Done, -1, -1, -1, More, More, -1],
            [-1, Ws1, -1, -1, -1, -1, -1, -1, Name],
            [Ws2, -1, Done, Ws2, Ws2, Ws2, More, More, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'(') {
                InpOp
            } else if self.c == u16::from(b')') {
                InpCp
            } else if self.c == u16::from(b'?') {
                InpQm
            } else if self.c == u16::from(b'*') {
                InpAst
            } else if self.c == u16::from(b'+') {
                InpPlus
            } else if self.c == u16::from(b'|') {
                InpPipe
            } else if self.c == u16::from(b',') {
                InpComm
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Ws1 => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                CoS => {
                    if !self.parse_choice_seq() {
                        return false;
                    }
                }
                Ws2 => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                More => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                Name => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_entity_decl(&mut self) -> bool {
        const Init: i8 = 0;
        const Ent: i8 = 1;
        const Ws1: i8 = 2;
        const Name: i8 = 3;
        const Ws2: i8 = 4;
        const EValue: i8 = 5;
        const EValueR: i8 = 6;
        const ExtID: i8 = 7;
        const Ws3: i8 = 8;
        const Ndata: i8 = 9;
        const Ws4: i8 = 10;
        const NNam: i8 = 11;
        const NNamR: i8 = 12;
        const PEDec: i8 = 13;
        const Ws6: i8 = 14;
        const PENam: i8 = 15;
        const Ws7: i8 = 16;
        const PEVal: i8 = 17;
        const PEValR: i8 = 18;
        const PEEID: i8 = 19;
        const PEEIDR: i8 = 20;
        const WsE: i8 = 21;
        const Done: i8 = 22;
        const EDDone: i8 = 23;
        const InpWs: usize = 0;
        const InpPer: usize = 1;
        const InpQuot: usize = 2;
        const InpGt: usize = 3;
        const InpN: usize = 4;
        const InpUnknown: usize = 5;
        static TABLE: [[i8; 6]; 22] = [
            [-1, -1, -1, -1, Ent, -1],
            [Ws1, -1, -1, -1, -1, -1],
            [-1, PEDec, -1, -1, Name, Name],
            [Ws2, -1, -1, -1, -1, -1],
            [-1, -1, EValue, -1, -1, ExtID],
            [WsE, -1, -1, Done, -1, -1],
            [WsE, -1, -1, Done, -1, -1],
            [Ws3, -1, -1, EDDone, -1, -1],
            [-1, -1, -1, EDDone, Ndata, -1],
            [Ws4, -1, -1, -1, -1, -1],
            [-1, -1, -1, -1, NNam, NNam],
            [WsE, -1, -1, Done, -1, -1],
            [WsE, -1, -1, Done, -1, -1],
            [Ws6, -1, -1, -1, -1, -1],
            [-1, -1, -1, -1, PENam, PENam],
            [Ws7, -1, -1, -1, -1, -1],
            [-1, -1, PEVal, -1, -1, PEEID],
            [WsE, -1, -1, Done, -1, -1],
            [WsE, -1, -1, Done, -1, -1],
            [WsE, -1, -1, Done, -1, -1],
            [WsE, -1, -1, Done, -1, -1],
            [-1, -1, -1, Done, -1, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                EValue => {
                    if !self.entity_exist(&self.name_value) {
                        if let Some(message) = self.expanded_entity_value_too_large() {
                            self.report_parse_error(&message);
                            return false;
                        }
                        self.entities.insert(self.name(), self.string());
                    }
                    state = EValueR;
                }
                NNam => {
                    if !self.entity_exist(&self.name_value) {
                        self.extern_entities.insert(
                            self.name(),
                            ExternEntity {
                                notation: Some(self.reference()),
                            },
                        );
                    }
                    state = NNamR;
                }
                PEVal => {
                    if !self.entity_exist(&self.name_value) {
                        self.parameter_entities.insert(self.name(), self.string());
                    }
                    state = PEValR;
                }
                PEEID => {
                    if !self.entity_exist(&self.name_value) {
                        self.extern_parameter_entities.insert(self.name());
                    }
                    state = PEEIDR;
                }
                EDDone => {
                    if !self.entity_exist(&self.name_value) {
                        self.extern_entities
                            .insert(self.name(), ExternEntity { notation: None });
                    }
                    return true;
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_LETTEREXPECTED);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if is_s(self.c) {
                InpWs
            } else if self.c == u16::from(b'%') {
                InpPer
            } else if self.c == u16::from(b'"') || self.c == u16::from(b'\'') {
                InpQuot
            } else if self.c == u16::from(b'>') {
                InpGt
            } else if self.c == u16::from(b'N') {
                InpN
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Ent => {
                    self.parse_string_s = "NTITY";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Ws1 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Name => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Ws2 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                EValue | EValueR => {
                    if !self.parse_entity_value() {
                        return false;
                    }
                }
                ExtID => {
                    self.parse_external_id_allow_public_id = false;
                    if !self.parse_external_id() {
                        return false;
                    }
                }
                Ws3 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Ndata => {
                    self.parse_string_s = "NDATA";
                    if !self.parse_string() {
                        return false;
                    }
                }
                Ws4 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                NNam | NNamR => {
                    self.parse_name_use_ref = true;
                    if !self.parse_name() {
                        return false;
                    }
                }
                PEDec => {
                    self.next();
                }
                Ws6 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                PENam => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Ws7 => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                PEVal | PEValR => {
                    if !self.parse_entity_value() {
                        return false;
                    }
                }
                PEEID | PEEIDR => {
                    self.parse_external_id_allow_public_id = false;
                    if !self.parse_external_id() {
                        return false;
                    }
                }
                WsE => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                EDDone => {
                    self.next();
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_entity_value(&mut self) -> bool {
        const Init: i8 = 0;
        const Dq: i8 = 1;
        const DqC: i8 = 2;
        const DqPER: i8 = 3;
        const DqRef: i8 = 4;
        const Sq: i8 = 5;
        const SqC: i8 = 6;
        const SqPER: i8 = 7;
        const SqRef: i8 = 8;
        const Done: i8 = 9;
        const InpDq: usize = 0;
        const InpSq: usize = 1;
        const InpAmp: usize = 2;
        const InpPer: usize = 3;
        const InpUnknown: usize = 4;
        static TABLE: [[i8; 5]; 9] = [
            [Dq, Sq, -1, -1, -1],
            [Done, DqC, DqRef, DqPER, DqC],
            [Done, DqC, DqRef, DqPER, DqC],
            [Done, DqC, DqRef, DqPER, DqC],
            [Done, DqC, DqRef, DqPER, DqC],
            [SqC, Done, SqRef, SqPER, SqC],
            [SqC, Done, SqRef, SqPER, SqC],
            [SqC, Done, SqRef, SqPER, SqC],
            [SqC, Done, SqRef, SqPER, SqC],
        ];
        let mut state = Init;
        loop {
            match state {
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_LETTEREXPECTED);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if self.c == u16::from(b'"') {
                InpDq
            } else if self.c == u16::from(b'\'') {
                InpSq
            } else if self.c == u16::from(b'&') {
                InpAmp
            } else if self.c == u16::from(b'%') {
                InpPer
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Dq | Sq => {
                    self.string_clear();
                    self.next();
                }
                DqC | SqC => {
                    self.string_add_c(self.c);
                    self.next();
                }
                DqPER | SqPER => {
                    self.parse_pe_reference_context = Context::InEntityValue;
                    if !self.parse_pe_reference() {
                        return false;
                    }
                }
                DqRef | SqRef => {
                    self.parse_reference_context = Context::InEntityValue;
                    if !self.parse_reference() {
                        return false;
                    }
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_comment(&mut self) -> bool {
        const Init: i8 = 0;
        const Dash1: i8 = 1;
        const Dash2: i8 = 2;
        const Com: i8 = 3;
        const Com2: i8 = 4;
        const ComE: i8 = 5;
        const Done: i8 = 6;
        const InpDash: usize = 0;
        const InpGt: usize = 1;
        const InpUnknown: usize = 2;
        static TABLE: [[i8; 3]; 6] = [
            [Dash1, -1, -1],
            [Dash2, -1, -1],
            [Com2, Com, Com],
            [Com2, Com, Com],
            [ComE, Com, Com],
            [-1, Done, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                Dash2 => {
                    self.string_clear();
                }
                Com2 => {
                    if !self.at_end() && self.c != u16::from(b'-') {
                        self.string_add_c(u16::from(b'-'));
                    }
                }
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_ERRORPARSINGCOMMENT);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if self.c == u16::from(b'-') {
                InpDash
            } else if self.c == u16::from(b'>') {
                InpGt
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                Dash1 => {
                    self.next();
                }
                Dash2 => {
                    self.next();
                }
                Com => {
                    self.string_add_c(self.c);
                    self.next();
                }
                Com2 => {
                    self.next();
                }
                ComE => {
                    self.next();
                }
                Done => {
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_attribute(&mut self) -> bool {
        const Init: i8 = 0;
        const PName: i8 = 1;
        const Ws: i8 = 2;
        const Eq: i8 = 3;
        const Quotes: i8 = 4;
        const InpNameBe: usize = 0;
        const InpEq: usize = 1;
        const InpDq: usize = 2;
        const InpSq: usize = 3;
        const InpUnknown: usize = 4;
        static TABLE: [[i8; 5]; 4] = [
            [PName, -1, -1, -1, -1],
            [-1, Eq, -1, -1, Ws],
            [-1, Eq, -1, -1, -1],
            [-1, -1, Quotes, Quotes, -1],
        ];
        let mut state = Init;
        loop {
            match state {
                Quotes => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_UNEXPECTEDCHARACTER);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if name_char(self.c) == NameChar::NameBeginning {
                InpNameBe
            } else if self.c == u16::from(b'=') {
                InpEq
            } else if self.c == u16::from(b'"') {
                InpDq
            } else if self.c == u16::from(b'\'') {
                InpSq
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                PName => {
                    self.parse_name_use_ref = false;
                    if !self.parse_name() {
                        return false;
                    }
                }
                Ws => {
                    if !self.eat_ws() {
                        return false;
                    }
                }
                Eq => {
                    if !self.next_eat_ws() {
                        return false;
                    }
                }
                Quotes => {
                    if !self.parse_att_value() {
                        return false;
                    }
                }
                _ => {}
            }
        }
    }

    fn parse_name(&mut self) -> bool {
        const Init: i8 = 0;
        const Name1: i8 = 1;
        const Name: i8 = 2;
        const Done: i8 = 3;
        static TABLE: [[i8; 3]; 3] = [[Name1, -1, -1], [Name, Name, Done], [Name, Name, Done]];
        let mut state: i8;
        state = Init;
        loop {
            match state {
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_LETTEREXPECTED);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            state = TABLE[state as usize][name_char(self.c) as usize];
            match state {
                Name1 => {
                    if self.parse_name_use_ref {
                        self.ref_clear();
                        self.ref_add_c(self.c);
                    } else {
                        self.name_clear();
                        self.name_add_c(self.c);
                    }
                    self.next();
                }
                Name => {
                    if self.parse_name_use_ref {
                        self.ref_add_c(self.c);
                    } else {
                        self.name_add_c(self.c);
                    }
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_nmtoken(&mut self) -> bool {
        const Init: i8 = 0;
        const NameF: i8 = 1;
        const Name: i8 = 2;
        const Done: i8 = 3;
        const InpNameCh: usize = 0;
        const InpUnknown: usize = 1;
        static TABLE: [[i8; 2]; 3] = [[NameF, -1], [Name, Done], [Name, Done]];
        let mut state = Init;
        loop {
            match state {
                Done => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_LETTEREXPECTED);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if name_char(self.c) == NameChar::NotName {
                InpUnknown
            } else {
                InpNameCh
            };
            state = TABLE[state as usize][input];
            match state {
                NameF => {
                    self.name_clear();
                    self.name_add_c(self.c);
                    self.next();
                }
                Name => {
                    self.name_add_c(self.c);
                    self.next();
                }
                _ => {}
            }
        }
    }

    fn parse_reference(&mut self) -> bool {
        const Init: i8 = 0;
        const SRef: i8 = 1;
        const ChRef: i8 = 2;
        const ChDec: i8 = 3;
        const ChHexS: i8 = 4;
        const ChHex: i8 = 5;
        const Name: i8 = 6;
        const DoneD: i8 = 7;
        const DoneH: i8 = 8;
        const DoneN: i8 = 9;
        const InpAmp: usize = 0;
        const InpSemi: usize = 1;
        const InpHash: usize = 2;
        const InpX: usize = 3;
        const InpNum: usize = 4;
        const InpHex: usize = 5;
        const InpUnknown: usize = 6;
        static TABLE: [[i8; 7]; 7] = [
            [SRef, -1, -1, -1, -1, -1, -1],
            [-1, -1, ChRef, Name, Name, Name, Name],
            [-1, -1, -1, ChHexS, ChDec, -1, -1],
            [-1, DoneD, -1, -1, ChDec, -1, -1],
            [-1, -1, -1, -1, ChHex, ChHex, -1],
            [-1, DoneH, -1, -1, ChHex, ChHex, -1],
            [-1, DoneN, -1, -1, -1, -1, -1],
        ];
        self.parse_reference_char_data_read = false;
        let mut state = Init;
        loop {
            match state {
                DoneD => {
                    return true;
                }
                DoneH => {
                    return true;
                }
                DoneN => {
                    return true;
                }
                -1 => {
                    self.report_parse_error(XMLERR_ERRORPARSINGREFERENCE);
                    return false;
                }
                _ => {}
            }
            if self.at_end() {
                self.unexpected_eof();
                return false;
            }
            let input = if self.c >> 8 != 0 {
                InpUnknown
            } else if self.c == u16::from(b'&') {
                InpAmp
            } else if self.c == u16::from(b';') {
                InpSemi
            } else if self.c == u16::from(b'#') {
                InpHash
            } else if self.c == u16::from(b'x') {
                InpX
            } else if u16::from(b'0') <= self.c && self.c <= u16::from(b'9') {
                InpNum
            } else if u16::from(b'a') <= self.c && self.c <= u16::from(b'f') {
                InpHex
            } else if u16::from(b'A') <= self.c && self.c <= u16::from(b'F') {
                InpHex
            } else {
                InpUnknown
            };
            state = TABLE[state as usize][input];
            match state {
                SRef => {
                    self.ref_clear();
                    self.next();
                }
                ChRef => {
                    self.next();
                }
                ChDec => {
                    self.ref_add_c(self.c);
                    self.next();
                }
                ChHexS => {
                    self.next();
                }
                ChHex => {
                    self.ref_add_c(self.c);
                    self.next();
                }
                Name => {
                    self.parse_name_use_ref = true;
                    if !self.parse_name() {
                        return false;
                    }
                }
                DoneD => {
                    match text(&self.ref_value).parse::<u32>() {
                        Ok(code) => self.add_character(code),
                        Err(_) => {
                            self.report_parse_error(XMLERR_ERRORPARSINGREFERENCE);
                            return false;
                        }
                    }
                    self.parse_reference_char_data_read = true;
                    self.next();
                }
                DoneH => {
                    match u32::from_str_radix(&text(&self.ref_value), 16) {
                        Ok(code) => self.add_character(code),
                        Err(_) => {
                            self.report_parse_error(XMLERR_ERRORPARSINGREFERENCE);
                            return false;
                        }
                    }
                    self.parse_reference_char_data_read = true;
                    self.next();
                }
                DoneN => {
                    if !self.process_reference() {
                        return false;
                    }
                    self.next();
                }
                _ => {}
            }
        }
    }
}
