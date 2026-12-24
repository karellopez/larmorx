// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! A DICOM file as GDCM reads it: the preamble, the file's own information (group 0002), which
//! may be missing or implicit, and the data set, tried again as each kind of broken file that a
//! failure points to.
//!
//! Translated, modified, from GDCM 3.0 as ITK 5.4.5 bundles it (`gdcmReader`, `gdcmPreamble`,
//! `gdcmFileMetaInformation`; Copyright (c) 2006-2016 Mathieu Malaterre, 1993-2005 CREATIS).

use std::borrow::Cow;

use super::element::{DataSet, Element, Kind, UNDEFINED, Value};
use super::storage::{CLASSES, Storage};
use super::stream::{Fault, Parsed, Stream};
use super::vr::{Syntax, Tag, Vr, c_string};

/// `gdcm::File`: the file's own information and its data set.
#[derive(Clone, Debug, Default)]
pub(super) struct File<'a> {
    pub meta: DataSet<'a>,
    /// How the data set is written (`None`: not known).
    pub syntax: Option<Syntax>,
    pub data: DataSet<'a>,
    /// The file ends before its pixels do; the missing ones are zeros.
    pub cut: bool,
}

const SYNTAX: Tag = Tag(0x0002, 0x0010);

/// `zip_istream` over the rest of a file: raw deflate data. `None` where they are broken or cut
/// short: GDCM then says that the file cannot be read.
pub(super) fn inflated(mut data: &[u8]) -> Option<Vec<u8>> {
    use flate2::{Decompress, FlushDecompress, Status};
    let mut z = Decompress::new(false);
    let mut out = Vec::with_capacity(4 * data.len() + 1024);
    loop {
        let (read, written) = (z.total_in(), out.len());
        let status = z
            .decompress_vec(data, &mut out, FlushDecompress::Sync)
            .ok()?;
        let used = (z.total_in() - read) as usize;
        data = &data[used..];
        match status {
            Status::StreamEnd => return Some(out),
            _ if used == 0 && out.len() == written && out.len() < out.capacity() => return None,
            _ => out.reserve(out.len().max(1 << 16)),
        }
    }
}

/// Whether the data set of a file is deflated: its bytes from the data set on are unpacked before
/// they are read ([`File::read`]).
pub(super) fn deflated_part(bytes: &[u8]) -> Option<&[u8]> {
    let mut file = File::default();
    let mut s = Stream::file(bytes);
    let _ = file.read_information(&mut s);
    (file.syntax == Some(Syntax::Deflated)).then(|| s.tail())
}

impl<'a> File<'a> {
    /// `Reader::Read`: `None` where GDCM gives up. `unpacked` is the data set of a deflated file
    /// ([`deflated_part`], [`inflated`]).
    pub fn read(bytes: &'a [u8], unpacked: Option<&'a [u8]>) -> Option<File<'a>> {
        let mut file = File::default();
        let mut s = Stream::file(bytes);
        let read = file.read_all(&mut s, unpacked).ok()?;
        file.cut = s.cut;
        read.then_some(file)
    }

    /// The preamble and the file's information: whether each was there.
    fn read_information(&mut self, s: &mut Stream<'a>) -> (bool, bool) {
        let preamble = s.read(132).get(128..) == Some(b"DICM");
        if !preamble {
            s.clear();
            s.seek(0);
        }
        let mut information = false;
        if preamble {
            if self.read_meta(s).is_ok() {
                information = true;
            } else {
                s.seek(132);
                let _ = self.read_meta_guessing(s);
            }
        } else if self.read_meta_guessing(s).is_err() {
            s.seek(0);
        }
        (preamble, information && !self.meta.0.is_empty())
    }

    fn read_all(&mut self, s: &mut Stream<'a>, unpacked: Option<&'a [u8]>) -> Parsed<bool> {
        let (preamble, information) = self.read_information(s);
        let syntax = self.syntax.ok_or(Fault::Gdcm("Meta Header issue"))?;
        if syntax == Syntax::Deflated {
            let mut inner = Stream::file(unpacked.ok_or(Fault::Other)?);
            self.data.read(Kind::Explicit, &mut inner, false)?;
            return Ok(true);
        }
        let attempt = self.read_data(syntax, preamble && information, s);
        let Err(fault) = attempt else {
            return Ok(true);
        };
        let Fault::Parse { tag, vr, undefined } = fault else {
            return Err(fault);
        };
        // Reads the data set again, from its start, as another kind of broken file.
        let restart = |file: &mut Self, s: &mut Stream<'a>, kind: Kind| -> Parsed<()> {
            s.clear();
            s.cut = false;
            s.seek(if preamble { 132 } else { 0 });
            if information {
                File::default().read_meta(s)?;
            }
            file.data.0.clear();
            file.data.read(kind, s, false)
        };
        if vr == Vr::UN {
            let kind = if undefined { Kind::Cp246 } else { Kind::Un16 };
            restart(self, s, kind)?;
        } else if tag == Tag(0xfeff, 0x00e0) {
            s.clear();
            s.seek(if preamble { 132 } else { 0 });
            if information {
                File::default().read_meta(s)?;
            }
            self.data.0.clear();
        } else if vr == Vr::INVALID {
            if !syntax.is_implicit() {
                s.skip(-6);
                let again = (|| {
                    let mut first = Element::default();
                    first.read_one(Kind::Vr16, s)?;
                    self.data.add(first);
                    self.data.read(Kind::Vr16, s, false)
                })();
                match again {
                    Err(f) if f.is_exception() => {
                        restart(self, s, Kind::ExplicitImplicit)?;
                    }
                    other => other?,
                }
            }
        } else if !syntax.is_big_endian() && !syntax.is_implicit() {
            s.seek(if preamble { 132 } else { 0 });
            if information {
                File::default().read_meta_guessing(s)?;
            }
            self.data.0.clear();
            self.data.read(Kind::ExplicitImplicit, s, false)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    fn read_data(&mut self, syntax: Syntax, complete: bool, s: &mut Stream<'a>) -> Parsed<()> {
        if !syntax.is_implicit() {
            return self.data.read(Kind::Explicit, s, syntax.is_big_endian());
        }
        if syntax.is_big_endian() {
            return Err(Fault::Other);
        }
        if complete {
            return self.data.read(Kind::Implicit, s, false);
        }
        // Without its information the file's own length bounds the elements'.
        let mut length = s.rest() as u32;
        self.data
            .read_within(Kind::Implicit, s, false, &mut length, 0)?;
        s.set_eof();
        Ok(())
    }

    /// `FileMetaInformation::Read`: explicit elements of group 0002, the group's length first.
    fn read_meta(&mut self, s: &mut Stream<'a>) -> Parsed<()> {
        let start = s.tell();
        let first: [u8; 6] = s.array();
        if first != *b"\x02\0\0\0UL" {
            return Err(Fault::Gdcm("INVALID"));
        }
        s.skip(-6);
        let mut de = Element::default();
        de.read_one(Kind::Explicit, s)?;
        self.add_meta(de);
        loop {
            match read_meta_element(s, true) {
                Ok(Some(de)) => self.add_meta(de),
                Ok(None) => break,
                Err(_) => {
                    // An unreadable representation: as many elements as the group's length says.
                    s.seek(start);
                    let mut length = 0;
                    if let Some(de) = read_meta_element(s, true)? {
                        length = de.bytes().map_or(0, |b| {
                            let mut v = [0; 4];
                            let n = b.len().min(4);
                            v[..n].copy_from_slice(&b[..n]);
                            u32::from_le_bytes(v)
                        });
                    }
                    let mut read = 0u32;
                    while read < length
                        && let Some(de) = read_meta_element(s, true)?
                    {
                        let vr = 2 * de.vr.length_size();
                        read = read.wrapping_add(4 + vr).wrapping_add(de.length);
                        self.add_meta(de);
                    }
                    break;
                }
            }
        }
        self.find_syntax()
    }

    /// `FileMetaInformation::ReadCompat`: a file without its information, or with an implicit one.
    fn read_meta_guessing(&mut self, s: &mut Stream<'a>) -> Parsed<()> {
        if !self.meta.0.is_empty() {
            return Err(Fault::Gdcm("Serious bug"));
        }
        let b: [u8; 4] = s.array();
        if !s.ok() {
            return Err(Fault::Gdcm("Cannot read very first tag"));
        }
        let tag = Tag(
            u16::from_le_bytes([b[0], b[1]]),
            u16::from_le_bytes([b[2], b[3]]),
        );
        let letters: [u8; 2] = s.array();
        let explicit = Vr::is_known_word(letters);
        if tag.0 == 2 {
            if Vr::named(letters).is_some() {
                s.skip(-6);
                while let Some(mut de) = read_meta_element(s, true)? {
                    if de.vr == Vr::UN {
                        de.vr = meta_vr(de.tag).unwrap_or(de.vr);
                    }
                    self.add_meta(de);
                }
                return self.find_syntax();
            }
            s.skip(-6);
            while let Some(mut de) = read_meta_element(s, false)? {
                if let Some(vr) = meta_vr(de.tag) {
                    de.vr = vr;
                    self.add_meta(de);
                }
            }
            if self.find_syntax().is_err() {
                s.read(4);
                if !s.ok() {
                    return Err(Fault::Gdcm("Cannot read very first tag"));
                }
                self.syntax = Some(if Vr::is_known_word(s.array()) {
                    Syntax::ExplicitLittle
                } else {
                    Syntax::ImplicitLittle
                });
                s.skip(-6);
            }
            return Ok(());
        }
        let known = tag.0 == 0x0008 || tag.1 == 0x0010 && tag.0 != 0x0800;
        if known || tag.0 == 0x0800 {
            self.syntax = Some(match (known, explicit) {
                (true, true) => Syntax::ExplicitLittle,
                (true, false) => Syntax::ImplicitLittle,
                (false, true) => Syntax::ExplicitBig,
                (false, false) => Syntax::ImplicitBigAcrNema,
            });
            s.skip(-6);
            return Ok(());
        }
        if !s.ok() {
            return Err(Fault::Gdcm("Impossible: cannot read 2bytes for VR"));
        }
        s.skip(-6);
        if explicit {
            self.syntax = Some(if tag.0 > 0xff || tag.1 > 0xff {
                Syntax::ExplicitBig
            } else {
                Syntax::ExplicitLittle
            });
            return Ok(());
        }
        let head: [u8; 8] = s.array();
        if head == [0, 0, 0, 0, 4, 0, 0, 0] {
            // A command group's length before the data set.
            s.read(4);
            self.read_meta_guessing(s)?;
            s.skip(-12);
            return Ok(());
        }
        Err(Fault::Gdcm("Cannot find DICOM type. Giving up."))
    }

    fn add_meta(&mut self, de: Element<'a>) {
        if de.tag.0 == 2 {
            self.meta.0.entry(de.tag).or_insert(de);
        }
    }

    /// `ComputeDataSetTransferSyntax`.
    fn find_syntax(&mut self) -> Parsed<()> {
        let uid = self.meta.get(SYNTAX).and_then(Element::bytes);
        let syntax = uid.and_then(Syntax::named);
        if syntax.is_none() {
            return Err(Fault::Gdcm("Unknown Transfer syntax"));
        }
        self.syntax = syntax;
        Ok(())
    }

    /// `FileMetaInformation::GetMediaStorage` (`None`: no class, or an unknown one).
    pub fn meta_storage(&self) -> Option<Storage> {
        class_of(self.meta.get(Tag(0x0002, 0x0002))?)
    }

    /// `DataSet::GetMediaStorage`.
    pub fn data_storage(&self) -> Option<Storage> {
        class_of(self.data.get(Tag(0x0008, 0x0016))?)
    }

    /// `MediaStorage::SetFromFile`: the class of the data set, else of the file's information, else
    /// by the modality.
    pub fn storage(&self) -> Option<Storage> {
        let word = |e: Option<&Element<'_>>| -> Vec<u8> {
            let b = e.and_then(Element::bytes).unwrap_or_default();
            let end = b.iter().rposition(|c| *c == b' ').unwrap_or(b.len());
            b[..end].to_vec()
        };
        let mut uid = word(self.data.get(Tag(0x0008, 0x0016)));
        if uid.is_empty() {
            uid = word(self.meta.get(Tag(0x0002, 0x0002)));
        }
        if !uid.is_empty() {
            return named_class(&uid);
        }
        storage_of_modality(&self.data)
    }
}

/// `MediaStorage::SetFromModality`: secondary capture where the modality says nothing.
pub(super) fn storage_of_modality(data: &DataSet<'_>) -> Option<Storage> {
    let modality = data.get(Tag(0x0008, 0x0060)).and_then(Element::bytes);
    modality
        .and_then(|m| guessed_class(c_string(m), 2))
        .or(Some(Storage::SecondaryCaptureImageStorage))
}

/// `GuessFromModality`.
pub(super) fn guessed_class(modality: &[u8], dimensions: u32) -> Option<Storage> {
    CLASSES
        .iter()
        .find(|c| c.modality.as_bytes() == modality && !c.retired && c.dimensions >= dimensions)
        .map(|c| c.storage)
}

/// `MediaStorage::GetMSType` of a C string: as it stands, or without the spaces around it.
fn named_class(uid: &[u8]) -> Option<Storage> {
    let uid = c_string(uid);
    let find = |u: &[u8]| CLASSES.iter().find(|c| c.uid.as_bytes() == u);
    let class = find(uid).or_else(|| find(trimmed(uid)));
    class.map(|c| c.storage)
}

/// The identifier of an element, a space at its end left out.
fn class_of(de: &Element<'_>) -> Option<Storage> {
    let b = de.bytes()?;
    if b.is_empty() {
        return None;
    }
    named_class(b.strip_suffix(b" ").unwrap_or(b))
}

/// Without the spaces at both ends (`String::Trim`).
pub(super) fn trimmed(s: &[u8]) -> &[u8] {
    let Some(start) = s.iter().position(|b| *b != b' ') else {
        return &s[..s.len().saturating_sub(1)];
    };
    let end = s.iter().rposition(|b| *b != b' ').unwrap_or(start);
    &s[start..=end]
}

/// `ReadExplicitDataElement` and `ReadImplicitDataElement`: the next element of group 0002, or
/// `None` where another group (or the end) follows.
fn read_meta_element<'a>(s: &mut Stream<'a>, explicit: bool) -> Parsed<Option<Element<'a>>> {
    let start = s.tell();
    let b: [u8; 4] = s.array();
    if !s.ok() {
        return Ok(None);
    }
    let mut de = Element {
        tag: Tag(
            u16::from_le_bytes([b[0], b[1]]),
            u16::from_le_bytes([b[2], b[3]]),
        ),
        ..Element::default()
    };
    if de.tag.0 != 2 {
        s.seek(start);
        return Ok(None);
    }
    if explicit {
        de.vr = Vr::from_file(s.array());
        if de.vr == Vr::INVALID {
            return Err(Fault::Gdcm("INVALID VR"));
        }
        if de.vr.is_long() {
            s.read(2);
        }
        if !s.ok() {
            s.seek(start);
            return Ok(None);
        }
    }
    if !explicit || de.vr.is_long() {
        de.length = u32::from_le_bytes(s.array());
        if !s.ok() {
            return Ok(None);
        }
    } else {
        de.length = u32::from(u16::from_le_bytes(s.array()));
    }
    if de.vr == Vr::SQ || de.length == UNDEFINED {
        return Ok(None);
    }
    let value = s.read(de.length as usize);
    if !s.ok() {
        return Ok(None);
    }
    de.value = Value::Bytes(Cow::Borrowed(value));
    Ok(Some(de))
}

/// `AddVRToDataElement`: the representations of group 0002.
fn meta_vr(tag: Tag) -> Option<Vr> {
    match tag.1 {
        0x0000 => Some(Vr::UL),
        0x0001 | 0x0102 => Some(Vr::OB),
        0x0002 | 0x0003 | 0x0010 | 0x0012 | 0x0100 => Some(Vr::UI),
        0x0013 => Some(Vr::SH),
        0x0016 => Some(Vr::AE),
        _ => None,
    }
}
