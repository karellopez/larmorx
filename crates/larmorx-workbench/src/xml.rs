// SPDX-License-Identifier: Apache-2.0
//! XML 1.0 documents read event by event, without copying them: what GIFTI files, palettes, Caret's
//! extension in volumes and hierarchies of labels are written in. A document that is not well formed is
//! refused where it goes wrong.

use std::borrow::Cow;
use std::fmt;

/// Why a document is no XML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XmlError {
    /// It ends before its root element does.
    Ended,
    /// An end tag that is not the last start tag's.
    Mismatch,
    /// Something before the root element that is no tag.
    NoStart,
    /// Something behind the root element.
    After,
    /// Anything else, in words.
    Other(String),
}

impl fmt::Display for XmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            XmlError::Ended => "unexpected end of file",
            XmlError::Mismatch => "tag mismatch",
            XmlError::NoStart => "text before the root element",
            XmlError::After => "something after the root element",
            XmlError::Other(what) => what,
        })
    }
}

fn wrong<T>(what: impl Into<String>) -> Result<T, XmlError> {
    Err(XmlError::Other(what.into()))
}

/// Characters as they stand in the document, or what a CDATA section holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Characters<'a> {
    pub raw: &'a str,
    pub cdata: bool,
}

impl Characters<'_> {
    /// Adds the characters that are meant to `to`: references resolved. Line ends stay as they are, as
    /// Workbench keeps them (observed; the standard has them all read as line feeds).
    pub fn add_to(self, to: &mut String) -> Result<(), XmlError> {
        if self.cdata {
            to.push_str(self.raw);
            Ok(())
        } else {
            resolved(self.raw, to)
        }
    }
}

/// One of a document's parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<'a> {
    /// An element begins.
    Start {
        name: &'a str,
        attributes: Vec<(&'a str, String)>,
    },
    /// The element that began last ends.
    End {
        name: &'a str,
    },
    Text(Characters<'a>),
    /// The document has ended.
    Done,
}

/// The characters between a document's parts.
const BLANKS: [char; 4] = [' ', '\t', '\n', '\r'];

/// `rest` begins with a blank and what follows it, or nothing.
fn past_blanks(rest: &str) -> Option<&str> {
    let r = rest.trim_start_matches(BLANKS);
    (r.len() < rest.len()).then_some(r)
}

fn begins_name(c: char) -> bool {
    c.is_ascii_alphabetic()
        || c == '_'
        || c == ':'
        || (c >= '\u{c0}' && !matches!(c, '\u{d7}' | '\u{f7}' | '\u{fffd}'..))
}

fn in_name(c: char) -> bool {
    begins_name(c) || c.is_ascii_digit() || matches!(c, '-' | '.' | '\u{b7}')
}

/// The name that `text` begins with.
fn name(text: &str) -> Option<&str> {
    text.starts_with(begins_name)
        .then(|| &text[..text.find(|c| !in_name(c)).unwrap_or(text.len())])
}

/// The character of a reference by number (`#65`, `#x41`); one that is no character is passed over
/// (observed), like a reference to an entity that nothing declares.
fn by_number(what: &str) -> Result<Option<char>, XmlError> {
    let (digits, base) = match what.strip_prefix('x') {
        Some(h) => (h, 16),
        None => (what, 10),
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(base)) {
        return wrong("a reference that is no number");
    }
    Ok(u32::from_str_radix(digits, base)
        .ok()
        .and_then(char::from_u32))
}

/// The character of a predefined entity.
fn predefined(name: &str) -> Option<char> {
    Some(match name {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        _ => return None,
    })
}

/// A text with its references resolved.
fn resolved(raw: &str, to: &mut String) -> Result<(), XmlError> {
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        to.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let Some(what) = rest.find(';').map(|end| &rest[..end]) else {
            return wrong("a reference without its end");
        };
        rest = &rest[what.len() + 1..];
        to.extend(match what.strip_prefix('#') {
            Some(n) => by_number(n)?,
            None if name(what) == Some(what) => predefined(what),
            None => return wrong("a reference without a name"),
        });
    }
    to.push_str(rest);
    Ok(())
}

/// Where in a document its reader stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Before,
    Inside,
    After,
}

/// A document that is being read.
pub struct Reader<'a> {
    text: &'a str,
    at: usize,
    open: Vec<&'a str>,
    place: Place,
    /// The element just begun was an empty one.
    ends: bool,
    began: usize,
}

impl<'a> Reader<'a> {
    /// `text`: a document as [`document`] gives it.
    pub fn new(text: &'a str) -> Reader<'a> {
        Reader {
            text,
            at: 0,
            open: Vec::new(),
            place: Place::Before,
            ends: false,
            began: 0,
        }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    /// How far it is: behind the part it gave last.
    pub fn at(&self) -> usize {
        self.at
    }

    /// Where the element begins whose start it gave last.
    pub fn began(&self) -> usize {
        self.began
    }

    /// The document from `from` to where it is.
    pub fn since(&self, from: usize) -> &'a str {
        &self.text[from..self.at]
    }

    /// The next part. After [`Event::Done`] only it comes.
    pub fn next_event(&mut self) -> Result<Event<'a>, XmlError> {
        if self.ends {
            self.ends = false;
            return Ok(self.close());
        }
        loop {
            let rest = self.rest();
            if self.place != Place::Inside {
                let rest = rest.trim_start_matches(BLANKS);
                self.at = self.text.len() - rest.len();
                if rest.is_empty() {
                    return if self.place == Place::After {
                        Ok(Event::Done)
                    } else {
                        Err(XmlError::Ended)
                    };
                }
                if !rest.starts_with('<') {
                    return Err(self.outside());
                }
            } else if !rest.starts_with('<') {
                let Some(end) = memchr(b'<', rest.as_bytes()) else {
                    return Err(XmlError::Ended);
                };
                let raw = &rest[..end];
                // (it may begin a text, but not right behind a start tag or a CDATA section: observed)
                let from = if raw.starts_with("]]>") && self.after_an_end() {
                    3
                } else {
                    0
                };
                self.at += end;
                if raw[from..].contains("]]>") {
                    return wrong("']]>' in the text");
                }
                return Ok(Event::Text(Characters { raw, cdata: false }));
            }
            let rest = self.rest();
            if let Some(r) = rest.strip_prefix("<!--") {
                let Some(end) = r.find("--") else {
                    return Err(XmlError::Ended);
                };
                if !r[end + 2..].starts_with('>') {
                    return wrong("'--' in a comment");
                }
                self.at += 4 + end + 3;
            } else if let Some(r) = rest.strip_prefix("<?") {
                self.instruction(r)?;
            } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
                if self.place != Place::Inside {
                    return Err(self.outside());
                }
                let Some(end) = r.find("]]>") else {
                    return Err(XmlError::Ended);
                };
                self.at += 9 + end + 3;
                return Ok(Event::Text(Characters {
                    raw: &r[..end],
                    cdata: true,
                }));
            } else if rest.starts_with("<!") {
                if self.place != Place::Before {
                    return wrong("a declaration where none may stand");
                }
                self.at += doctype(rest)?.0;
            } else if let Some(r) = rest.strip_prefix("</") {
                let Some(n) = name(r) else {
                    return if r.is_empty() {
                        Err(XmlError::Ended)
                    } else {
                        wrong("an end tag without a name")
                    };
                };
                let tail = r[n.len()..].trim_start_matches(BLANKS);
                if tail.is_empty() {
                    return Err(XmlError::Ended);
                }
                if !tail.starts_with('>') {
                    return wrong("an end tag without its end");
                }
                if self.open.last() != Some(&n) {
                    return Err(XmlError::Mismatch);
                }
                self.at += rest.len() - tail.len() + 1;
                return Ok(self.close());
            } else {
                if self.place == Place::After {
                    return Err(XmlError::After);
                }
                return self.start(rest);
            }
        }
    }

    /// Whether an end tag, an empty element, a comment or an instruction stands right before.
    fn after_an_end(&self) -> bool {
        let before = &self.text[..self.at];
        let last = &before[before.rfind('<').unwrap_or(0)..];
        last.starts_with("</") || ["/>", "-->", "?>"].iter().any(|e| before.ends_with(e))
    }

    /// What something outside the root element is.
    fn outside(&self) -> XmlError {
        match self.place {
            Place::After => XmlError::After,
            _ => XmlError::NoStart,
        }
    }

    fn close(&mut self) -> Event<'a> {
        let name = self.open.pop().unwrap_or_default();
        if self.open.is_empty() {
            self.place = Place::After;
        }
        Event::End { name }
    }

    /// Passes over a processing instruction; `r`: from its target on.
    fn instruction(&mut self, r: &str) -> Result<(), XmlError> {
        let Some(target) = name(r) else {
            return wrong("a processing instruction without a name");
        };
        if target.eq_ignore_ascii_case("xml") {
            return wrong("an XML declaration inside the document");
        }
        let after = &r[target.len()..];
        if !after.starts_with("?>") && !after.starts_with(BLANKS) {
            return wrong("a processing instruction whose name goes on wrongly");
        }
        let Some(end) = r.find("?>") else {
            return Err(XmlError::Ended);
        };
        self.at += 2 + end + 2;
        Ok(())
    }

    /// An element's start tag; `rest` from its `<` on.
    fn start(&mut self, rest: &'a str) -> Result<Event<'a>, XmlError> {
        self.began = self.at;
        let Some(n) = name(&rest[1..]) else {
            return if rest.len() == 1 {
                Err(XmlError::Ended)
            } else {
                wrong("a tag without a name")
            };
        };
        let mut at = 1 + n.len();
        let mut attributes: Vec<(&'a str, String)> = Vec::new();
        loop {
            let r = rest[at..].trim_start_matches(BLANKS);
            if r.starts_with('>') {
                at = rest.len() - r.len() + 1;
                break;
            }
            if r.starts_with("/>") {
                at = rest.len() - r.len() + 2;
                self.ends = true;
                break;
            }
            if r.is_empty() {
                return Err(XmlError::Ended);
            }
            // (an attribute may follow another one without a blank: observed)
            let Some(a) = name(r) else {
                return wrong("something wrong in a tag");
            };
            let r = r[a.len()..].trim_start_matches(BLANKS);
            let Some(r) = r.strip_prefix('=') else {
                return if r.is_empty() {
                    Err(XmlError::Ended)
                } else {
                    wrong("an attribute without a value")
                };
            };
            let r = r.trim_start_matches(BLANKS);
            let Some(quote) = r.chars().next() else {
                return Err(XmlError::Ended);
            };
            if !matches!(quote, '"' | '\'') {
                return wrong("a value without quotes");
            }
            let raw = &r[1..1 + r[1..].find([quote, '<']).ok_or(XmlError::Ended)?];
            if r[1 + raw.len()..].starts_with('<') {
                return wrong("'<' in a value");
            }
            let mut value = String::with_capacity(raw.len());
            resolved(raw, &mut value)?;
            attributes.push((a, value));
            at = rest.len() - r.len() + raw.len() + 2;
        }
        self.at += at;
        self.open.push(n);
        self.place = Place::Inside;
        Ok(Event::Start {
            name: n,
            attributes,
        })
    }
}

/// The first `what` in `bytes`, looked for 32 bytes at a time.
fn memchr(what: u8, bytes: &[u8]) -> Option<usize> {
    let (blocks, rest) = bytes.as_chunks::<32>();
    for (i, b) in blocks.iter().enumerate() {
        if b.iter().fold(false, |f, &c| f | (c == what)) {
            return Some(32 * i + b.iter().position(|&c| c == what)?);
        }
    }
    let i = rest.iter().position(|&c| c == what)?;
    Some(bytes.len() - rest.len() + i)
}

/// What a quoted text holds, and what stands behind it.
fn quoted(rest: &str) -> Result<(&str, &str), XmlError> {
    let quote = rest.chars().next().ok_or(XmlError::Ended)?;
    if !matches!(quote, '"' | '\'') {
        return wrong("a text without quotes");
    }
    let end = rest[1..].find(quote).ok_or(XmlError::Ended)?;
    Ok((&rest[1..1 + end], &rest[end + 2..]))
}

/// The entities a document declares, by name.
type Entities = Vec<(String, String)>;

/// A document type declaration at the beginning of `rest`: its length and the entities it declares.
fn doctype(rest: &str) -> Result<(usize, Entities), XmlError> {
    let mut entities = Vec::new();
    let Some(r) = rest.strip_prefix("<!DOCTYPE").and_then(past_blanks) else {
        return wrong("an unknown declaration");
    };
    let Some(n) = name(r) else {
        return wrong("a document type without a name");
    };
    let mut r = r[n.len()..].trim_start_matches(BLANKS);
    if r.starts_with("SYSTEM") || r.starts_with("PUBLIC") {
        r = external(r)?.trim_start_matches(BLANKS);
    }
    if let Some(inside) = r.strip_prefix('[') {
        r = subset(inside, &mut entities, &mut Vec::new(), 0)?;
        let Some(after) = r.strip_prefix(']') else {
            return Err(XmlError::Ended);
        };
        r = after.trim_start_matches(BLANKS);
    }
    match r.strip_prefix('>') {
        Some(r) => Ok((rest.len() - r.len(), entities)),
        None if r.is_empty() => Err(XmlError::Ended),
        None => wrong("something wrong in the document type"),
    }
}

/// Passes over `SYSTEM "..."` or `PUBLIC "..." "..."`.
fn external(rest: &str) -> Result<&str, XmlError> {
    let (word, count) = if rest.starts_with("SYSTEM") {
        ("SYSTEM", 1)
    } else {
        ("PUBLIC", 2)
    };
    let mut r = &rest[word.len()..];
    for _ in 0..count {
        r = past_blanks(r).ok_or_else(|| XmlError::Other("a blank is missing".into()))?;
        r = quoted(r)?.1;
    }
    Ok(r)
}

/// The declarations of a document type, up to the `]` or the end of `rest`: what is left.
fn subset<'a>(
    rest: &'a str,
    entities: &mut Entities,
    parameters: &mut Entities,
    depth: usize,
) -> Result<&'a str, XmlError> {
    let mut r = rest;
    loop {
        r = r.trim_start_matches(BLANKS);
        if r.is_empty() || r.starts_with(']') {
            return Ok(r);
        }
        if let Some(c) = r.strip_prefix("<!--") {
            let end = c.find("--").ok_or(XmlError::Ended)?;
            r = c[end + 2..]
                .strip_prefix('>')
                .ok_or_else(|| XmlError::Other("'--' in a comment".into()))?;
        } else if let Some(c) = r.strip_prefix("<?") {
            r = &c[c.find("?>").ok_or(XmlError::Ended)? + 2..];
        } else if let Some(c) = r.strip_prefix('%') {
            let n = name(c).ok_or_else(|| XmlError::Other("letter is expected".into()))?;
            r = c[n.len()..]
                .strip_prefix(';')
                .ok_or_else(|| XmlError::Other("a reference without its end".into()))?;
            if depth > 20 {
                return wrong("recursive entities");
            }
            if let Some((_, text)) = parameters.iter().find(|(p, _)| p == n).cloned() {
                subset(&text, entities, parameters, depth + 1)?;
            }
        } else if let Some(c) = r.strip_prefix("<!ENTITY").and_then(past_blanks) {
            let (parameter, c) = match c.strip_prefix('%') {
                Some(c) => (
                    true,
                    past_blanks(c).ok_or_else(|| XmlError::Other("a blank is missing".into()))?,
                ),
                None => (false, c),
            };
            let n = name(c).ok_or_else(|| XmlError::Other("letter is expected".into()))?;
            let c = past_blanks(&c[n.len()..])
                .ok_or_else(|| XmlError::Other("a blank is missing".into()))?;
            let c = if c.starts_with("SYSTEM") || c.starts_with("PUBLIC") {
                let c = external(c)?.trim_start_matches(BLANKS);
                match c.strip_prefix("NDATA").and_then(past_blanks) {
                    Some(c) => &c[name(c).unwrap_or_default().len()..],
                    None => c,
                }
            } else {
                let (value, c) = quoted(c)?;
                let list = if parameter {
                    &mut *parameters
                } else {
                    &mut *entities
                };
                if !list.iter().any(|(e, _)| e == n) {
                    list.push((n.to_owned(), declared(value)?));
                }
                c
            };
            r = closed(c)?;
        } else if ["<!ELEMENT", "<!ATTLIST", "<!NOTATION"]
            .iter()
            .any(|d| r.starts_with(d))
        {
            // (their content says nothing about this document's)
            let mut quote = None;
            let end = r
                .find(|c| match quote {
                    Some(q) => {
                        if c == q {
                            quote = None;
                        }
                        false
                    }
                    None => {
                        if matches!(c, '"' | '\'') {
                            quote = Some(c);
                        }
                        c == '>'
                    }
                })
                .ok_or(XmlError::Ended)?;
            r = &r[end + 1..];
        } else {
            return wrong("something wrong in the document type");
        }
    }
}

/// `rest` behind the `>` that a declaration ends with.
fn closed(rest: &str) -> Result<&str, XmlError> {
    let r = rest.trim_start_matches(BLANKS);
    r.strip_prefix('>')
        .ok_or_else(|| XmlError::Other("a declaration without its end".into()))
}

/// An entity's text as its declaration gives it: characters by number resolved, other references kept.
fn declared(value: &str) -> Result<String, XmlError> {
    let mut out = String::new();
    let mut rest = value;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let what = &rest[..rest
            .find(';')
            .ok_or_else(|| XmlError::Other("a reference without its end".into()))?];
        match what.strip_prefix('#') {
            Some(n) => out.extend(by_number(n)?),
            None if name(what) == Some(what) => {
                out.push('&');
                out.push_str(what);
                out.push(';');
            }
            None => return wrong("a reference without a name"),
        }
        rest = &rest[what.len() + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// `text` with the entities it refers to in place of the references (not in comments, instructions and
/// CDATA sections).
fn expanded(
    text: &str,
    entities: &Entities,
    open: &mut Vec<String>,
    out: &mut String,
) -> Result<(), XmlError> {
    let mut rest = text;
    while let Some(i) = rest.find(['&', '<']) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let whole = |end: &str| rest.find(end).map_or(rest.len(), |k| k + end.len());
        let n = if rest.starts_with("<!--") {
            whole("-->")
        } else if rest.starts_with("<![CDATA[") {
            whole("]]>")
        } else if rest.starts_with("<?") {
            whole("?>")
        } else if let Some((e, text)) = rest
            .strip_prefix('&')
            .and_then(|r| r.split_once(';'))
            .and_then(|(n, _)| entities.iter().find(|(e, _)| e == n))
        {
            if open.contains(e) {
                return wrong("recursive entities");
            }
            open.push(e.clone());
            expanded(text, entities, open, out)?;
            open.pop();
            e.len() + 2
        } else {
            1
        };
        if !rest.starts_with('&') || n == 1 {
            out.push_str(&rest[..n]);
        }
        rest = &rest[n..];
    }
    out.push_str(rest);
    Ok(())
}

/// Encodings a file may name that larmorx does not read, by how their names begin.
const OTHERS: [&str; 16] = [
    "iso-8859-",
    "iso8859-",
    "iso_8859-",
    "windows-",
    "cp1",
    "cp8",
    "koi8",
    "shift",
    "sjis",
    "euc",
    "gb",
    "big5",
    "iso-2022",
    "macintosh",
    "tis-620",
    "ibm",
];

/// A file's bytes as the text of its document, for a [`Reader`]: decoded, without its XML declaration,
/// the entities it declares put in place.
pub fn document(bytes: Vec<u8>) -> Result<String, XmlError> {
    let mut text = decoded(bytes)?;
    if !text.is_ascii() && (text.contains('\u{fffe}') || text.contains('\u{ffff}')) {
        return Err(XmlError::Ended);
    }
    let start = declaration(&text)?.0;
    let mut at = start;
    // (a document type stands before the first element)
    while let Some(r) = {
        let r = text[at..].trim_start_matches(BLANKS);
        at = text.len() - r.len();
        ["<!--", "<?", "<!DOCTYPE"]
            .iter()
            .any(|b| r.starts_with(b))
            .then_some(r)
    } {
        if r.starts_with("<!DOCTYPE") {
            let (n, entities) = doctype(r)?;
            at += n;
            if !entities.is_empty() {
                let mut out = String::with_capacity(text.len() + 64);
                expanded(&text[at..], &entities, &mut Vec::new(), &mut out)?;
                return Ok(out);
            }
            continue;
        }
        let Some(end) = r.find(if r.starts_with("<?") { "?>" } else { "-->" }) else {
            break;
        };
        at += end + 2;
    }
    if start > 0 {
        text.drain(..start);
    }
    Ok(text)
}

/// The length of the XML declaration `text` begins with (0: none) and the encoding it names.
fn declaration(text: &str) -> Result<(usize, Option<&str>), XmlError> {
    let Some(mut r) = text.strip_prefix("<?xml").and_then(past_blanks) else {
        return Ok((0, None));
    };
    let mut encoding = None;
    for (k, word) in ["version", "encoding", "standalone"]
        .into_iter()
        .enumerate()
    {
        let Some(v) = r.strip_prefix(word) else {
            if k == 0 {
                return wrong("version expected while reading the XML declaration");
            }
            continue;
        };
        let Some(v) = v.trim_start_matches(BLANKS).strip_prefix('=') else {
            return wrong("something wrong in the XML declaration");
        };
        let (value, after) = quoted(v.trim_start_matches(BLANKS))?;
        if value.contains('<') {
            return wrong("'<' in the XML declaration");
        }
        resolved(value, &mut String::new())?;
        match word {
            "encoding" => encoding = Some(value),
            "standalone" if !matches!(value, "yes" | "no") => {
                return wrong("wrong value for standalone declaration");
            }
            _ => {}
        }
        r = after.trim_start_matches(BLANKS);
        if r.len() == after.len() && !r.starts_with("?>") {
            return wrong("something wrong in the XML declaration");
        }
    }
    match r.strip_prefix("?>") {
        Some(r) => Ok((text.len() - r.len(), encoding)),
        None => wrong("something wrong in the XML declaration"),
    }
}

/// A file's bytes as text, by its byte order mark, its first characters and the encoding it names.
fn decoded(bytes: Vec<u8>) -> Result<String, XmlError> {
    let wide = |bytes: &[u8], little: bool| {
        let units = bytes.as_chunks::<2>().0.iter().map(|&b| {
            if little {
                u16::from_le_bytes(b)
            } else {
                u16::from_be_bytes(b)
            }
        });
        char::decode_utf16(units)
            .map(|c| c.unwrap_or('\u{fffd}'))
            .collect::<String>()
    };
    let widest = |bytes: &[u8], little: bool| {
        let units = bytes.as_chunks::<4>().0.iter().map(|&b| {
            if little {
                u32::from_le_bytes(b)
            } else {
                u32::from_be_bytes(b)
            }
        });
        units
            .map(|c| char::from_u32(c).unwrap_or('\u{fffd}'))
            .collect::<String>()
    };
    let utf8 = |bytes: Vec<u8>| match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    };
    let marks: [(&[u8], u8); 9] = [
        (&[0xff, 0xfe, 0, 0], 4),
        (&[0, 0, 0xfe, 0xff], 5),
        (&[b'<', 0, 0, 0], 4),
        (&[0, 0, 0, b'<'], 5),
        (&[0xef, 0xbb, 0xbf], 1),
        (&[0xff, 0xfe], 2),
        (&[0xfe, 0xff], 3),
        (&[b'<', 0], 2),
        (&[0, b'<'], 3),
    ];
    let form = marks
        .iter()
        .find(|(m, _)| bytes.starts_with(m))
        .map_or(0, |m| m.1);
    let mut text = match form {
        5 => widest(&bytes, false),
        4 => widest(&bytes, true),
        3 => wide(&bytes, false),
        2 => wide(&bytes, true),
        _ => {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(400)]);
            let named = declaration(&head)
                .ok()
                .and_then(|d| d.1)
                .unwrap_or_default()
                .to_ascii_lowercase();
            match named.as_str() {
                _ if form == 1 => utf8(bytes),
                "iso-8859-1" | "latin1" | "iso_8859-1" | "l1" => {
                    bytes.iter().map(|&b| char::from(b)).collect()
                }
                "iso-8859-15" | "latin-9" | "latin9" => bytes
                    .iter()
                    .map(|&b| match b {
                        0xa4 => '€',
                        0xa6 => 'Š',
                        0xa8 => 'š',
                        0xb4 => 'Ž',
                        0xb8 => 'ž',
                        0xbc => 'Œ',
                        0xbd => 'œ',
                        0xbe => 'Ÿ',
                        _ => char::from(b),
                    })
                    .collect(),
                n if n.starts_with("utf-16") || n.starts_with("utf-32") => {
                    return wrong(format!("the file is not in {n}, as it says"));
                }
                n if OTHERS.iter().any(|o| n.starts_with(o)) => {
                    return wrong(format!(
                        "larmorx does not read the encoding {n}; save the file in UTF-8"
                    ));
                }
                _ => utf8(bytes),
            }
        }
    };
    if text.starts_with('\u{feff}') {
        text.drain(..3);
    }
    Ok(text)
}

/// `text` for an element's content or an attribute's value.
pub fn escaped(text: &str) -> Cow<'_, str> {
    if !text.contains(['&', '<', '>', '"', '\'']) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of a document: `<a x=1`, `/a`, and texts.
    fn parts(bytes: &[u8]) -> Result<Vec<String>, XmlError> {
        let text = document(bytes.to_vec())?;
        let mut r = Reader::new(&text);
        let mut out: Vec<String> = Vec::new();
        loop {
            match r.next_event()? {
                Event::Start { name, attributes } => {
                    let a: String = attributes
                        .iter()
                        .map(|(k, v)| format!(" {k}={v}"))
                        .collect();
                    out.push(format!("<{name}{a}"));
                }
                Event::End { name } => out.push(format!("/{name}")),
                Event::Text(t) => {
                    let mut s = String::new();
                    t.add_to(&mut s)?;
                    out.push(s);
                }
                Event::Done => return Ok(out),
            }
        }
    }

    #[test]
    fn documents_part_by_part() {
        let doc = "<?xml version='1.0' encoding=\"UTF-8\"?>\n<!-- c --><a x = '1&lt;' y=\"&#65;\"><b/>t&amp;<![CDATA[<&]]><?p q?></a>\n<!-- e -->";
        let want = ["<a x=1< y=A", "<b", "/b", "t&", "<&", "/a"];
        assert_eq!(parts(doc.as_bytes()).unwrap(), want);
        let wide: Vec<u8> = "\u{feff}"
            .chars()
            .chain(doc.chars())
            .collect::<String>()
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(parts(&wide).unwrap(), want);
        let widest: Vec<u8> = doc.chars().flat_map(|c| (c as u32).to_be_bytes()).collect();
        assert_eq!(parts(&widest).unwrap(), want);
        assert_eq!(
            parts(b"<?xml version='1.0' encoding='ISO-8859-1'?><a>\xe9</a>").unwrap(),
            ["<a", "é", "/a"]
        );
    }

    #[test]
    fn entities_are_put_in_place() {
        let doc = "<!DOCTYPE a [<!ENTITY x 'X&y;'><!-- c --><!ENTITY y '&#38;amp;<b/>'><!ENTITY % p \"<!ENTITY z 'Z'>\">%p;<!ATTLIST a b (c|d) '>'>]><a>&x;&z;&nosuch;<![CDATA[&x;]]></a>";
        assert_eq!(
            parts(doc.as_bytes()).unwrap(),
            ["<a", "X&", "<b", "/b", "Z", "&x;", "/a"]
        );
        for bad in [
            "<!DOCTYPE a [<!ENTITY x '&y;'><!ENTITY y '&x;'>]><a>&x;</a>",
            "<!DOCTYPE a [<!ENTITY x 'a & b'>]><a/>",
            "<!DOCTYPE a [ x ]><a/>",
            "<!DOCTYPE a SYSTEM><a/>",
        ] {
            assert!(parts(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn what_is_not_well_formed_is_refused() {
        for (doc, why) in [
            ("", XmlError::Ended),
            ("<a>", XmlError::Ended),
            ("<a", XmlError::Ended),
            ("<a b='", XmlError::Ended),
            ("<a><b></a></b>", XmlError::Mismatch),
            ("x<a/>", XmlError::NoStart),
            ("<a/>x", XmlError::After),
            ("<a/><b/>", XmlError::After),
        ] {
            assert_eq!(parts(doc.as_bytes()), Err(why), "{doc}");
        }
        for doc in [
            "<a>]]></a>",
            "<a b=c/>",
            "<a b='<'/>",
            "<a>& b</a>",
            "<a>&#xZ;</a>",
            "<a>]]></a>",
            "<a><b/>]]>]]></a>",
            "<a><![CDATA[x]]>]]></a>",
            "<a><!-- a -- b --></a>",
            "<a>< b/></a>",
            "<a><b / ></a>",
            " <?xml version='1.0'?><a/>",
            "<a></ a>",
            "<?xml encoding='UTF-8'?><a/>",
            "<1/>",
        ] {
            assert!(
                matches!(parts(doc.as_bytes()), Err(XmlError::Other(_))),
                "{doc}: {:?}",
                parts(doc.as_bytes())
            );
        }
    }
}
