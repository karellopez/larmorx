// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! GDCM's data elements and how it reads them: explicit and implicit ones, and the four kinds of
//! broken files it knows. What it does with a stream that ends, a wrong length or a missing end is
//! part of the behaviour: it decides which files are read.
//!
//! Translated, modified, from GDCM 3.0 as ITK 5.4.5 bundles it (`gdcmExplicitDataElement`,
//! `gdcmImplicitDataElement`, `gdcmExplicitImplicitDataElement`, `gdcmVR16ExplicitDataElement`,
//! `gdcmUNExplicitDataElement`, `gdcmCP246ExplicitDataElement`, `gdcmSequenceOfItems`,
//! `gdcmSequenceOfFragments`, `gdcmFragment`, `gdcmItem`, `gdcmDataSet`, `gdcmDataElement`,
//! `gdcmByteSwapFilter`; Copyright (c) 2006-2016 Mathieu Malaterre, 1993-2005 CREATIS).

use std::borrow::Cow;
use std::collections::BTreeMap;

use super::stream::{Fault, Parsed, Stream, padded};
use super::vr::{Tag, Vr};

/// A length that is not given.
pub(super) const UNDEFINED: u32 = u32::MAX;

/// `gdcm::Value`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Value<'a> {
    #[default]
    None,
    /// `ByteValue`: as many bytes as its length says.
    Bytes(Cow<'a, [u8]>),
    Items(Sequence<'a>),
    Fragments(Fragments<'a>),
}

/// `gdcm::DataElement`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Element<'a> {
    pub tag: Tag,
    pub length: u32,
    pub vr: Vr,
    pub value: Value<'a>,
}

/// `gdcm::SequenceOfItems`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Sequence<'a> {
    pub length: u32,
    pub items: Vec<Item<'a>>,
}

/// `gdcm::Item`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Item<'a> {
    pub tag: Tag,
    pub length: u32,
    pub nested: DataSet<'a>,
}

/// `gdcm::SequenceOfFragments`: the pixels of a compressed image.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Fragments<'a> {
    /// The offset table's length.
    pub table: u32,
    pub parts: Vec<Element<'a>>,
}

/// How the elements of a data set are written: GDCM's element classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Explicit,
    Implicit,
    /// Explicit, but private elements implicit (Philips).
    ExplicitImplicit,
    /// Explicit with 16-bit lengths where the representation is unreadable.
    Vr16,
    /// Unknown representations with 16-bit lengths (GDCM 1.x).
    Un16,
    /// Sequences of unknown representation written explicitly (before DICOM's CP 246).
    Cp246,
}

/// `gdcm::DataSet`: elements by tag, the first of two with the same one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct DataSet<'a>(pub BTreeMap<Tag, Element<'a>>);

/// How deep sequences may stand in one another. GDCM has no limit but its stack.
const DEPTH: usize = 256;

fn number16(bytes: [u8; 2], swap: bool) -> u16 {
    if swap {
        u16::from_be_bytes(bytes)
    } else {
        u16::from_le_bytes(bytes)
    }
}

impl Tag {
    /// `Tag::Read`; the tag stays as it was where the stream ends.
    fn read(&mut self, s: &mut Stream<'_>, swap: bool) -> bool {
        let b: [u8; 4] = s.array();
        if s.ok() {
            *self = Tag(number16([b[0], b[1]], swap), number16([b[2], b[3]], swap));
        }
        s.ok()
    }

    fn swapped(self) -> Tag {
        Tag(self.0.swap_bytes(), self.1.swap_bytes())
    }
}

/// `VL::Read`.
fn read_length(s: &mut Stream<'_>, swap: bool) -> u32 {
    let b = s.array();
    if swap {
        u32::from_be_bytes(b)
    } else {
        u32::from_le_bytes(b)
    }
}

/// `VL::Read16`.
fn read_length16(s: &mut Stream<'_>, swap: bool) -> u32 {
    u32::from(number16(s.array(), swap))
}

/// `VR::Read`.
fn read_vr(s: &mut Stream<'_>, vr: &mut Vr) -> Parsed<()> {
    *vr = Vr::from_file(s.array());
    if *vr == Vr::INVALID {
        return Err(Fault::Gdcm("INVALID VR"));
    }
    if vr.is_long() {
        s.read(2);
    }
    Ok(())
}

/// `ByteValue::Read` into a value of `length` bytes, swapped by `size` bytes. Bytes the stream
/// does not hold are zeros.
fn read_bytes<'a>(s: &mut Stream<'a>, length: u32, size: usize) -> Parsed<Cow<'a, [u8]>> {
    if length == UNDEFINED {
        return Err(Fault::Gdcm("Impossible"));
    }
    let n = length as usize;
    if n == 0 {
        return Ok(Cow::Borrowed(&[]));
    }
    let got = s.read(n);
    let mut value = padded(got, n);
    if size > 1 {
        let v = value.to_mut();
        // An odd length is stored with one zero more, and swapped with it.
        if n % 2 == 1 {
            v.push(0);
        }
        v.chunks_exact_mut(size).for_each(<[u8]>::reverse);
        v.truncate(n);
    }
    Ok(value)
}

impl<'a> Element<'a> {
    pub fn new(tag: Tag, vr: Vr, value: Vec<u8>) -> Self {
        Element {
            tag,
            length: value.len() as u32,
            vr,
            value: Value::Bytes(Cow::Owned(value)),
        }
    }

    fn fault(&self) -> Fault {
        Fault::Parse {
            tag: self.tag,
            vr: self.vr,
            undefined: self.length == UNDEFINED,
        }
    }

    /// `GetByteValue()`.
    pub fn bytes(&self) -> Option<&[u8]> {
        match &self.value {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }

    /// `IsEmpty()`.
    pub fn is_empty(&self) -> bool {
        match &self.value {
            Value::None => true,
            Value::Bytes(b) => b.is_empty(),
            _ => false,
        }
    }

    /// `GetSequenceOfFragments()`.
    pub fn fragments(&self) -> Option<&Fragments<'a>> {
        match &self.value {
            Value::Fragments(f) => Some(f),
            _ => None,
        }
    }

    /// `DataElement::Read<TDE, TSwap>`: whether the stream still stands.
    fn read(&mut self, kind: Kind, s: &mut Stream<'a>, swap: bool, depth: usize) -> Parsed<bool> {
        self.read_start(kind, s, swap, depth)?;
        self.read_value(kind, s, swap, None, depth)?;
        Ok(s.ok())
    }

    /// The next element of a stream, on its own.
    pub fn read_one(&mut self, kind: Kind, s: &mut Stream<'a>) -> Parsed<bool> {
        self.read(kind, s, false, 0)
    }

    /// `ReadWithLength`: implicit elements may not be longer than `limit`.
    fn read_within(
        &mut self,
        kind: Kind,
        s: &mut Stream<'a>,
        swap: bool,
        limit: u32,
        depth: usize,
    ) -> Parsed<bool> {
        self.read_start(kind, s, swap, depth)?;
        self.read_value(kind, s, swap, Some(limit), depth)?;
        Ok(s.ok())
    }

    /// `ReadPreValue`: tag, representation and length.
    fn read_start(
        &mut self,
        kind: Kind,
        s: &mut Stream<'a>,
        swap: bool,
        depth: usize,
    ) -> Parsed<()> {
        if !self.tag.read(s, swap) {
            return Ok(());
        }
        if kind == Kind::Implicit {
            if self.tag != Tag::ITEM {
                self.length = read_length(s, swap);
                if !s.ok() {
                    return Err(Fault::Gdcm("Impossible ValueLengthField"));
                }
            }
            return Ok(());
        }
        if self.tag == Tag::SEQUENCE_END && !matches!(kind, Kind::Vr16 | Kind::Cp246) {
            return Err(self.fault());
        }
        if self.tag == Tag::ITEM_END {
            self.length = read_length(s, swap);
            if !s.ok() {
                return Ok(());
            }
            if kind == Kind::Explicit {
                self.length = 0;
            }
            self.value = Value::None;
            if !matches!(kind, Kind::Vr16 | Kind::Cp246) {
                self.vr = Vr::INVALID;
            }
            return Ok(());
        }
        if self.tag == Tag(0x00ff, 0x4aa5)
            && matches!(kind, Kind::Explicit | Kind::ExplicitImplicit)
        {
            // Pixels to the end of the file without an element of their own.
            s.skip(-4);
            self.tag = Tag::PIXELS;
            self.vr = Vr::OW;
            self.length = s.rest() as u32;
            self.value = Value::Bytes(read_bytes(s, self.length, if swap { 2 } else { 1 })?);
            return if s.ok() { Ok(()) } else { Err(Fault::Other) };
        }
        let mut long_pixels = false;
        if let Err(fault) = read_vr(s, &mut self.vr) {
            match kind {
                Kind::Explicit | Kind::Un16 => return Err(self.fault()),
                Kind::ExplicitImplicit => return self.read_implicitly(s, swap, depth),
                Kind::Cp246 => self.vr = Vr::INVALID,
                Kind::Vr16 => {
                    self.vr = Vr::INVALID;
                    if self.tag == Tag::ITEM {
                        return Err(self.fault());
                    }
                    if self.tag == Tag::PIXELS {
                        long_pixels = true;
                        s.read(2);
                    }
                }
                Kind::Implicit => return Err(fault),
            }
        }
        if kind == Kind::Un16 && self.vr == Vr::UN {
            s.skip(-2);
        }
        let long = long_pixels || self.vr.is_long() && !(kind == Kind::Un16 && self.vr == Vr::UN);
        if long {
            self.length = read_length(s, swap);
            if !s.ok() {
                return Ok(());
            }
        } else {
            self.length = read_length16(s, swap);
            if !s.ok() {
                return if kind == Kind::Cp246 {
                    Err(Fault::Gdcm("Should not happen CP246"))
                } else {
                    Ok(())
                };
            }
            // Siemens Leonardo.
            if self.length == 6
                && self.vr == Vr::UL
                && self.tag.0 == 9
                && !matches!(kind, Kind::Un16 | Kind::Cp246)
            {
                self.length = 4;
            }
        }
        if self.tag == Tag(0, 0)
            && self.length == 0
            && self.vr == Vr::INVALID
            && !matches!(kind, Kind::Un16 | Kind::Cp246)
        {
            return Err(self.fault());
        }
        Ok(())
    }

    /// The part of `ExplicitImplicitDataElement::ReadPreValue` that reads an element without a
    /// representation, its value included.
    fn read_implicitly(&mut self, s: &mut Stream<'a>, swap: bool, depth: usize) -> Parsed<()> {
        self.vr = Vr::INVALID;
        s.skip(-2);
        if self.tag == Tag::ITEM {
            return Ok(());
        }
        self.length = read_length(s, swap);
        if !s.ok() {
            return Err(Fault::Gdcm("Impossible"));
        }
        self.read_implicit_value(s, swap, depth)
    }

    /// The value of an implicit element: bytes, a sequence or fragments by its length alone.
    fn read_implicit_value(&mut self, s: &mut Stream<'a>, swap: bool, depth: usize) -> Parsed<()> {
        if self.length == 0 {
            self.value = Value::None;
            return Ok(());
        }
        if self.length == UNDEFINED {
            if self.tag == Tag::PIXELS {
                self.value = Value::Fragments(Fragments::default());
            } else {
                self.value = Value::Items(Sequence {
                    length: UNDEFINED,
                    items: Vec::new(),
                });
            }
        } else {
            // A GE workstation's lengths, but for the elements in which Theralys wrote 13 itself.
            if self.length == 13
                && self.tag != Tag(0x0008, 0x0070)
                && self.tag != Tag(0x0008, 0x0080)
            {
                self.length = 10;
            }
            // Papyrus.
            if self.length == 0x031f_031c && self.tag == Tag(0x031e, 0x0324) {
                self.length = 202;
            }
            self.value = Value::Bytes(Cow::Borrowed(&[]));
        }
        self.fill(Kind::Implicit, s, swap, 1, depth)?;
        if !s.ok() {
            if self.tag == Tag::PIXELS {
                s.clear();
                s.cut = true;
            } else {
                return Err(Fault::Gdcm("Should not happen (imp)"));
            }
        }
        Ok(())
    }

    /// `ValueIO::Read` into the kind of value chosen before.
    fn fill(
        &mut self,
        kind: Kind,
        s: &mut Stream<'a>,
        swap: bool,
        size: usize,
        depth: usize,
    ) -> Parsed<()> {
        let length = self.length;
        match &mut self.value {
            Value::None => Ok(()),
            Value::Bytes(b) => {
                *b = read_bytes(s, length, if swap { size } else { 1 })?;
                Ok(())
            }
            Value::Items(q) => q.read(kind, s, swap, depth),
            Value::Fragments(f) => f.read(s, swap),
        }
    }

    /// `ReadValue`, and for implicit elements with a `limit` `ReadValueWithLength`.
    fn read_value(
        &mut self,
        kind: Kind,
        s: &mut Stream<'a>,
        swap: bool,
        limit: Option<u32>,
        depth: usize,
    ) -> Parsed<()> {
        if s.eof() {
            return Ok(());
        }
        if kind == Kind::Implicit {
            if limit.is_some() && self.tag == Tag::ITEM {
                return Ok(());
            }
            if self.tag == Tag::ITEM_END {
                self.value = Value::None;
                return Ok(());
            }
            if limit.is_some_and(|l| self.length > l) && self.length != UNDEFINED {
                return Err(Fault::Gdcm("Impossible (more)"));
            }
            return self.read_implicit_value(s, swap, depth);
        }
        if kind == Kind::ExplicitImplicit && self.vr == Vr::INVALID {
            return Ok(());
        }
        if self.length == 0 {
            self.value = Value::None;
            return Ok(());
        }
        let undefined = self.length == UNDEFINED;
        let unknown = match kind {
            Kind::Explicit => self.tag != Tag::PIXELS,
            _ => self.vr == Vr::UN,
        };
        if self.vr == Vr::SQ {
            self.value = Value::Items(Sequence {
                length: self.length,
                items: Vec::new(),
            });
        } else if undefined && unknown {
            // A sequence whose representation is not given: its elements are implicit (CP 246), or
            // explicit before that rule.
            let nested = if kind == Kind::Cp246 {
                kind
            } else {
                Kind::Implicit
            };
            let mut items = Sequence {
                length: UNDEFINED,
                items: Vec::new(),
            };
            let r = items.read(nested, s, swap, depth);
            self.value = Value::Items(items);
            return match r {
                Err(fault) if fault.is_exception() => Err(if kind == Kind::Un16 {
                    Fault::Gdcm("CP 246")
                } else {
                    self.fault()
                }),
                other => other,
            };
        } else if undefined {
            if kind == Kind::Vr16 && self.tag != Tag::PIXELS {
                return Err(self.fault());
            }
            self.value = Value::Fragments(Fragments::default());
        } else {
            self.value = Value::Bytes(Cow::Borrowed(&[]));
        }
        let philips = kind == Kind::Cp246
            && matches!(
                self.tag,
                Tag(0x2001, 0xe05f | 0xe100) | Tag(0x2005, 0xe080 | 0xe083 | 0xe084)
            );
        if philips {
            return match self.fill(kind, s, true, 1, depth) {
                Err(fault) if fault.is_exception() => Ok(()),
                other => other,
            };
        }
        let swaps = matches!(kind, Kind::Explicit | Kind::ExplicitImplicit) && !self.vr.is_text();
        let size = if swaps { self.vr.value_size() } else { 1 };
        self.fill(kind, s, swap, size, depth)?;
        if !s.ok() {
            if self.tag == Tag::PIXELS && matches!(kind, Kind::Explicit | Kind::ExplicitImplicit) {
                s.clear();
                s.cut = true;
                return Ok(());
            }
            return Err(self.fault());
        }
        if kind == Kind::Explicit
            && self.length != UNDEFINED
            && let Value::Items(q) = &mut self.value
        {
            // An end within the sequence's length is not kept.
            self.length = q.size(kind);
            q.length = self.length;
        }
        Ok(())
    }

    /// `GetLength<TDE>()`: the bytes the element takes in a file.
    fn size(&self, kind: Kind) -> u32 {
        let undefined = self.length == UNDEFINED;
        let content = match &self.value {
            Value::Items(q) if undefined || kind == Kind::Implicit => q.size(kind),
            Value::Fragments(f) if undefined => f.size(),
            _ if undefined && kind == Kind::Implicit => return self.length,
            _ if undefined => return 0,
            _ => self.length,
        };
        if kind == Kind::Implicit {
            return content.wrapping_add(8);
        }
        if undefined {
            return content.wrapping_add(8 + self.vr.length_size());
        }
        let vr = self.vr;
        let too_long = !vr.is_long() && vr != Vr::INVALID && self.length > 0xffff;
        let field = if kind == Kind::Explicit && (too_long || vr == Vr::INVALID) {
            Vr::UN.length_size()
        } else {
            vr.length_size()
        };
        content.wrapping_add(4 + 2 * field)
    }

    /// `GetValueAsSQ()`: the items of a sequence, also of one read as bytes because its
    /// representation was not known.
    pub fn sequence(&self) -> Option<Cow<'_, Sequence<'a>>> {
        let bytes = match &self.value {
            Value::Items(q) => return Some(Cow::Borrowed(q)),
            Value::Bytes(b) if !b.is_empty() => b,
            _ => return None,
        };
        if self.vr != Vr::INVALID && !self.vr.any(Vr(Vr::OB_OW.0 | Vr::UN.0)) {
            return None;
        }
        let attempt = |kind: Kind, swap: bool| -> Parsed<Sequence<'static>> {
            let mut q = Sequence {
                length: bytes.len() as u32,
                items: Vec::new(),
            };
            q.read(kind, &mut Stream::string(bytes), swap, 0)?;
            Ok(q.into_owned())
        };
        let first = attempt(Kind::Implicit, false);
        match first {
            Ok(q) => return Some(Cow::Owned(q)),
            // What `catch( Exception & )` does not take ends the reading of the file; no value
            // either way.
            Err(f) if !f.is_exception() => return None,
            Err(_) => {}
        }
        if self.vr == Vr::INVALID {
            let start = Tag(
                u16::from_le_bytes([bytes[0], *bytes.get(1)?]),
                u16::from_le_bytes([*bytes.get(2)?, *bytes.get(3)?]),
            );
            if start == Tag(0xfeff, 0x00e0) {
                return attempt(Kind::Explicit, true).ok().map(Cow::Owned);
            }
            return None;
        }
        if self.vr == Vr::UN {
            return match attempt(Kind::Explicit, true) {
                Ok(q) => Some(Cow::Owned(q)),
                Err(f) if !f.is_exception() => None,
                Err(_) => attempt(Kind::Explicit, false).ok().map(Cow::Owned),
            };
        }
        None
    }

    fn into_owned(self) -> Element<'static> {
        Element {
            tag: self.tag,
            length: self.length,
            vr: self.vr,
            value: match self.value {
                Value::None => Value::None,
                Value::Bytes(b) => Value::Bytes(Cow::Owned(b.into_owned())),
                Value::Items(q) => Value::Items(q.into_owned()),
                Value::Fragments(f) => Value::Fragments(Fragments {
                    table: f.table,
                    parts: f.parts.into_iter().map(Element::into_owned).collect(),
                }),
            },
        }
    }
}

impl<'a> Sequence<'a> {
    fn into_owned(self) -> Sequence<'static> {
        Sequence {
            length: self.length,
            items: self
                .items
                .into_iter()
                .map(|i| Item {
                    tag: i.tag,
                    length: i.length,
                    nested: DataSet(
                        (i.nested.0.into_iter())
                            .map(|(t, e)| (t, e.into_owned()))
                            .collect(),
                    ),
                })
                .collect(),
        }
    }

    /// `ComputeLength<TDE>()`.
    fn size(&self, kind: Kind) -> u32 {
        let items = self
            .items
            .iter()
            .fold(0u32, |n, i| n.wrapping_add(i.size(kind)));
        items.wrapping_add(if self.length == UNDEFINED { 8 } else { 0 })
    }

    fn read(&mut self, kind: Kind, s: &mut Stream<'a>, swap: bool, depth: usize) -> Parsed<()> {
        if depth >= DEPTH {
            return Err(Fault::Other);
        }
        if self.length == UNDEFINED {
            loop {
                let mut item = Item::default();
                item.read(kind, s, swap, depth + 1)?;
                if !s.ok() || item.tag == Tag::SEQUENCE_END {
                    return Ok(());
                }
                self.items.push(item);
            }
        }
        let mut l = 0u32;
        while l != self.length {
            let mut item = Item::default();
            if let Err(fault) = item.read(kind, s, swap, depth + 1) {
                if fault != Fault::Gdcm("Changed Length") {
                    return Err(fault.sliced());
                }
                let longer = l.wrapping_add(item.size(kind));
                if longer > self.length {
                    self.length = longer;
                }
            }
            l = l.wrapping_add(item.size(kind));
            if item.tag != Tag::SEQUENCE_END {
                self.items.push(item);
            }
            if l > self.length {
                return Err(Fault::Other);
            }
            // Two lengths Philips wrote wrongly.
            if self.length == 778 && l == 774 {
                self.length = l;
                return Err(Fault::Gdcm("Wrong Length"));
            }
            if self.length == 444 && l == 3 * 71 {
                l = self.length;
            }
        }
        Ok(())
    }
}

impl<'a> Item<'a> {
    /// `Item::GetLength<TDE>()`.
    fn size(&self, kind: Kind) -> u32 {
        let end = if self.length == UNDEFINED { 8 } else { 0 };
        self.nested.size(kind).wrapping_add(8 + end)
    }

    fn read(&mut self, kind: Kind, s: &mut Stream<'a>, swap: bool, depth: usize) -> Parsed<()> {
        self.nested.0.clear();
        if !self.tag.read(s, swap) {
            return Err(Fault::Gdcm("Should not happen (item)"));
        }
        if matches!(self.tag, Tag(0xfeff, 0x00e0 | 0xdde0)) {
            return self.read_swapped(kind, s, depth);
        }
        if self.tag != Tag::ITEM && self.tag != Tag::SEQUENCE_END {
            return Err(Fault::Gdcm("Not a valid Item"));
        }
        self.length = read_length(s, swap);
        if !s.ok() || self.tag == Tag::SEQUENCE_END {
            return Ok(());
        }
        if self.length == UNDEFINED {
            self.nested.read_nested(kind, s, swap, depth)
        } else {
            self.nested
                .read_within(kind, s, swap, &mut self.length, depth)
        }
    }

    /// Philips' private sequences with the bytes of their tags and lengths swapped.
    fn read_swapped(&mut self, kind: Kind, s: &mut Stream<'a>, depth: usize) -> Parsed<()> {
        self.tag = self.tag.swapped();
        self.length = read_length(s, true);
        if !s.ok() || self.tag == Tag::SEQUENCE_END {
            return Ok(());
        }
        if self.length == UNDEFINED {
            let start = s.tell();
            match self.nested.read_nested(kind, s, true, depth) {
                Ok(()) => self.nested.swap_values(false),
                Err(Fault::Parse { .. }) => {
                    s.skip(start - s.tell());
                    self.nested.0.clear();
                    self.nested.read_nested(kind, s, false, depth)?;
                    self.nested.swap_values(true);
                }
                Err(Fault::Other) => {}
                Err(fault) => return Err(fault),
            }
        } else {
            self.nested
                .read_within(kind, s, true, &mut self.length, depth)?;
            self.nested.swap_values(false);
        }
        Ok(())
    }
}

impl<'a> Fragments<'a> {
    /// `ComputeLength()`.
    fn size(&self) -> u32 {
        let parts = self.parts.iter().fold(0u32, |n, p| {
            let len = p.bytes().map_or(0, |b| b.len() as u32);
            n.wrapping_add(8 + len + len % 2)
        });
        parts.wrapping_add(self.table).wrapping_add(8 + 8)
    }

    /// `WriteBuffer`: all fragments as one stream.
    pub fn joined(&self) -> Cow<'_, [u8]> {
        if let [one] = self.parts.as_slice() {
            return Cow::Borrowed(one.bytes().unwrap_or_default());
        }
        let mut out = Vec::new();
        for p in &self.parts {
            // An odd fragment is stored, and so written, with one zero more.
            out.extend_from_slice(p.bytes().unwrap_or_default());
            out.resize(out.len() + out.len() % 2, 0);
        }
        Cow::Owned(out)
    }

    fn read(&mut self, s: &mut Stream<'a>, swap: bool) -> Parsed<()> {
        // The table of offsets (`BasicOffsetTable::Read`).
        let mut table = Element {
            tag: Tag::ITEM,
            ..Element::default()
        };
        if !table.tag.read(s, swap) {
            // The end of the stream: the fragments' own reading meets it.
        } else if table.tag != Tag::ITEM {
            return Err(table.fault());
        } else {
            self.table = read_length(s, swap);
            if s.ok() {
                read_bytes(s, self.table, 1)?;
                if !s.ok() {
                    return Err(Fault::Other);
                }
            }
        }
        let mut frag = Element {
            tag: Tag::ITEM,
            ..Element::default()
        };
        let parts = &mut self.parts;
        let mut read_all = || -> Parsed<()> {
            loop {
                frag.read_fragment(s, swap)?;
                if frag.tag == Tag::SEQUENCE_END {
                    return Ok(());
                }
                parts.push(frag.clone());
            }
        };
        match read_all() {
            Err(fault) if fault.is_exception() => {}
            other => return other,
        }
        let Tag(group, element) = frag.tag;
        // What to cut from the last fragment, and how far to go back.
        let (cut, back) = if frag.tag == Tag::ITEM {
            self.parts.push(frag);
            s.clear();
            return Ok(());
        } else if frag.tag == Tag(0xddff, 0x00e0) {
            if let Some(first) = self.parts.first_mut() {
                first.shorten(1);
            }
            s.clear();
            return Ok(());
        } else if group == 0x00ff && element & 0x00ff == 0x00e0 {
            (1, 9)
        } else if group == 0xe000 {
            (2, 10)
        } else if group & 0x00ff == 0x00e0 && element & 0xff00 == 0 {
            (3, 11)
        } else {
            return Ok(());
        };
        // A fragment one to three bytes longer than its pixels: the next item starts within it.
        let last = self.parts.last().and_then(|p| p.bytes());
        if last.is_none_or(|b| b.len() < cut || b[b.len() - cut] != 0xfe) {
            return Err(Fault::Other);
        }
        if let Some(last) = self.parts.last_mut() {
            last.shorten(cut);
        }
        s.skip(-back);
        loop {
            frag.read_backtrack(s, swap)?;
            if !s.ok() || frag.tag == Tag::SEQUENCE_END {
                return Ok(());
            }
            self.parts.push(frag.clone());
        }
    }
}

/// `gdcm::Fragment`.
impl<'a> Element<'a> {
    /// The fragment without its last `cut` bytes (`SetByteValue`: an odd rest gets a zero).
    fn shorten(&mut self, cut: usize) {
        let mut v = self.bytes().unwrap_or_default().to_vec();
        v.truncate(v.len().saturating_sub(cut));
        v.resize(v.len() + v.len() % 2, 0);
        self.length = v.len() as u32;
        self.value = Value::Bytes(Cow::Owned(v));
    }

    fn read_fragment(&mut self, s: &mut Stream<'a>, swap: bool) -> Parsed<()> {
        if !self.tag.read(s, swap) {
            return Err(Fault::Gdcm("Problem #1"));
        }
        self.length = read_length(s, swap);
        if !s.ok() {
            return Err(Fault::Gdcm("Problem #2"));
        }
        if self.tag != Tag::ITEM && self.tag != Tag::SEQUENCE_END {
            return Err(Fault::Gdcm("Problem #3"));
        }
        self.read_fragment_value(s)
    }

    fn read_fragment_value(&mut self, s: &mut Stream<'a>) -> Parsed<()> {
        self.value = Value::Bytes(read_bytes(s, self.length, 1)?);
        if s.ok() { Ok(()) } else { Err(self.fault()) }
    }

    fn read_backtrack(&mut self, s: &mut Stream<'a>, swap: bool) -> Parsed<()> {
        let start = s.tell();
        let mut offset = 0;
        loop {
            self.tag.read(s, swap);
            if self.tag == Tag::ITEM || self.tag == Tag::SEQUENCE_END {
                break;
            }
            offset += 1;
            s.seek(start - offset);
            if offset > 10 {
                return Err(Fault::Other);
            }
        }
        self.length = read_length(s, swap);
        if !s.ok() {
            return Ok(());
        }
        self.read_fragment_value(s)
    }
}

impl<'a> DataSet<'a> {
    /// `InsertDataElement`: a tag that is there already keeps its element.
    fn insert(&mut self, de: &mut Element<'a>) {
        self.0.entry(de.tag).or_insert_with(|| Element {
            tag: de.tag,
            length: de.length,
            vr: de.vr,
            value: std::mem::take(&mut de.value),
        });
    }

    /// `Insert`: not the ends of sequences, nor groups that no data set holds.
    pub fn add(&mut self, mut de: Element<'a>) {
        let ends = [Tag::ITEM, Tag::ITEM_END, Tag::SEQUENCE_END];
        if (de.tag.0 >= 8 || de.tag.0 == 4) && !ends.contains(&de.tag) {
            self.insert(&mut de);
        }
    }

    pub fn replace(&mut self, de: Element<'a>) {
        self.0.insert(de.tag, de);
    }

    pub fn get(&self, tag: Tag) -> Option<&Element<'a>> {
        self.0.get(&tag)
    }

    /// The element when it holds something.
    pub fn filled(&self, tag: Tag) -> Option<&Element<'a>> {
        self.get(tag).filter(|e| !e.is_empty())
    }

    /// `FindNextDataElement`: the element at `tag` or the next one.
    pub fn next(&self, tag: Tag) -> Option<&Element<'a>> {
        self.0.range(tag..).next().map(|(_, e)| e)
    }

    /// `GetLength<TDE>()`.
    fn size(&self, kind: Kind) -> u32 {
        (self.0.values())
            .filter(|e| e.tag != Tag::ITEM_END)
            .fold(0, |n, e| n.wrapping_add(e.size(kind)))
    }

    /// `Read`: elements to the end of the stream.
    pub fn read(&mut self, kind: Kind, s: &mut Stream<'a>, swap: bool) -> Parsed<()> {
        let mut de = Element::default();
        while !s.eof() && de.read(kind, s, swap, 0)? {
            self.insert(&mut de);
        }
        Ok(())
    }

    /// `ReadNested`: elements to the end of an item.
    fn read_nested(
        &mut self,
        kind: Kind,
        s: &mut Stream<'a>,
        swap: bool,
        depth: usize,
    ) -> Parsed<()> {
        let mut de = Element::default();
        loop {
            match de.read(kind, s, swap, depth) {
                Ok(true) if de.tag != Tag::ITEM_END => self.insert(&mut de),
                Ok(_) => return Ok(()),
                // The sequence ends without the item's own end.
                Err(Fault::Parse { tag, .. }) if tag == Tag::SEQUENCE_END => {
                    s.skip(-4);
                    return Ok(());
                }
                Err(fault) => return Err(fault),
            }
        }
    }

    /// `ReadWithLength`: elements of `length` bytes together, with the lengths GDCM corrects.
    pub fn read_within(
        &mut self,
        kind: Kind,
        s: &mut Stream<'a>,
        swap: bool,
        length: &mut u32,
        depth: usize,
    ) -> Parsed<()> {
        let mut de = Element::default();
        let mut l = 0u32;
        let mut limit = *length;
        let start = s.tell();
        let result = (|| -> Parsed<()> {
            while l != limit && de.read_within(kind, s, swap, limit, depth)? {
                l = l.wrapping_add(de.size(kind));
                self.insert(&mut de);
                let read = s.tell() - start;
                if l == 70 && limit == 63 {
                    *length = 140;
                    limit = 140;
                }
                if read + 1 == i64::from(l) {
                    return Err(Fault::Gdcm("Papyrus odd padding"));
                }
                if l > limit {
                    if read == i64::from(limit) {
                        limit = l;
                        *length = l;
                        return Err(Fault::Gdcm("Changed Length"));
                    }
                    return Err(Fault::Gdcm("Out of Range"));
                }
            }
            Ok(())
        })();
        match result {
            Err(Fault::Parse { tag, .. }) if tag == Tag::ITEM => {
                s.skip(-6);
                *length = l;
                Ok(())
            }
            Err(Fault::Parse { .. }) if de.tag == Tag::PIXELS && de.length == UNDEFINED => {
                // Pixels of undefined length that are not fragments: the rest of the item.
                s.skip(-16);
                let mut pixels = Element::default();
                pixels.read_start(kind, s, swap, depth)?;
                if pixels.tag != Tag::PIXELS || pixels.vr != Vr::OB || pixels.length != UNDEFINED {
                    return Err(Fault::Other);
                }
                pixels.length = limit.wrapping_sub(l).wrapping_sub(12);
                pixels.read_value(kind, s, swap, None, depth)?;
                self.insert(&mut pixels);
                *length = l;
                Ok(())
            }
            Err(Fault::Parse { .. }) => Err(Fault::Gdcm("Unhandled")),
            Err(Fault::Gdcm("Out of Range")) => {
                // The length was wrong: the item ends where the next one, or a group, starts.
                while de.read(kind, s, swap, depth)? && de.tag != Tag::ITEM && de.tag.1 != 0 {
                    l = l.wrapping_add(de.size(kind));
                    self.insert(&mut de);
                }
                s.skip(if de.tag.1 == 0 { -12 } else { -4 });
                *length = l;
                Err(Fault::Gdcm("Changed Length"))
            }
            Err(Fault::Gdcm("Papyrus odd padding")) => {
                s.read(1);
                Err(Fault::Gdcm("Changed Length"))
            }
            other => other,
        }
    }

    /// `ByteSwapFilter`: the values, and with `tags` the tags too, of a sequence whose bytes are
    /// swapped.
    fn swap_values(&mut self, tags: bool) {
        for de in self.0.values_mut() {
            if de.sequence().is_some() {
                // One read as bytes stays as it is: the filter swaps a copy.
                if let Value::Items(q) = &mut de.value {
                    q.items.iter_mut().for_each(|i| i.nested.swap_values(false));
                }
                continue;
            }
            let size = match de.vr {
                Vr::FL | Vr::SL | Vr::UL => 4,
                Vr::SS | Vr::US => 2,
                _ => continue,
            };
            if let Value::Bytes(b) = &mut de.value {
                b.to_mut().chunks_exact_mut(size).for_each(<[u8]>::reverse);
            }
        }
        if tags {
            let mut copy = DataSet::default();
            for (_, mut de) in std::mem::take(&mut self.0) {
                de.tag = de.tag.swapped();
                copy.add(de);
            }
            *self = copy;
        }
    }
}
