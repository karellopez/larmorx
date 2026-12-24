// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The words of GDCM's parser: tags, value representations, transfer syntaxes and storage
//! classes, with the public dictionary's lookup.
//!
//! Translated, modified, from GDCM 3.0 as ITK 5.4.5 bundles it (`gdcmTag`, `gdcmVR`,
//! `gdcmTransferSyntax`, `gdcmMediaStorage`, `gdcmDicts`; Copyright (c) 2006-2016 Mathieu
//! Malaterre, 1993-2005 CREATIS).

use std::collections::HashMap;
use std::sync::OnceLock;

/// `gdcm::Tag`: group and element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Tag(pub u16, pub u16);

impl Tag {
    pub const ITEM: Tag = Tag(0xfffe, 0xe000);
    pub const ITEM_END: Tag = Tag(0xfffe, 0xe00d);
    pub const SEQUENCE_END: Tag = Tag(0xfffe, 0xe0dd);
    pub const PIXELS: Tag = Tag(0x7fe0, 0x0010);

    pub fn is_public(self) -> bool {
        self.0 % 2 == 0
    }

    pub fn is_group_length(self) -> bool {
        self.1 == 0
    }

    pub fn is_private_creator(self) -> bool {
        !self.is_public() && (0x10..=0xff).contains(&self.1)
    }

    /// `PrintAsPipeSeparatedString`.
    pub fn piped(self) -> String {
        format!("{:04x}|{:04x}", self.0, self.1)
    }
}

/// `gdcm::VR`: a value representation, or several of the dictionary, as a set of bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Vr(pub u64);

const NAMES: [&[u8; 2]; 34] = [
    b"AE", b"AS", b"AT", b"CS", b"DA", b"DS", b"DT", b"FD", b"FL", b"IS", b"LO", b"LT", b"OB",
    b"OF", b"OW", b"PN", b"SH", b"SL", b"SQ", b"SS", b"ST", b"TM", b"UI", b"UL", b"UN", b"US",
    b"UT", b"OD", b"OL", b"UC", b"UR", b"OV", b"SV", b"UV",
];

macro_rules! names {
    ($($name:ident = $bit:expr;)*) => { $(pub const $name: Vr = Vr(1 << $bit);)* };
}

impl Vr {
    pub const INVALID: Vr = Vr(0);
    names! {
        AE = 0; AS = 1; AT = 2; CS = 3; DA = 4; DS = 5; DT = 6; FD = 7; FL = 8; IS = 9; LO = 10;
        LT = 11; OB = 12; OF = 13; OW = 14; PN = 15; SH = 16; SL = 17; SQ = 18; SS = 19; ST = 20;
        TM = 21; UI = 22; UL = 23; UN = 24; US = 25; UT = 26; OD = 27; OL = 28; UC = 29; UR = 30;
        OV = 31; SV = 32; UV = 33;
    }
    pub const OB_OW: Vr = Vr(Self::OB.0 | Self::OW.0);
    pub const US_SS: Vr = Vr(Self::US.0 | Self::SS.0);
    pub const US_SS_OW: Vr = Vr(Self::US_SS.0 | Self::OW.0);
    pub const US_OW: Vr = Vr(Self::US.0 | Self::OW.0);
    /// Those whose length takes 32 bits.
    const LONG: Vr = Vr(Self::OB.0
        | Self::OW.0
        | Self::OD.0
        | Self::OF.0
        | Self::OL.0
        | Self::OV.0
        | Self::SQ.0
        | Self::SV.0
        | Self::UC.0
        | Self::UN.0
        | Self::UR.0
        | Self::UT.0
        | Self::UV.0);
    /// Those written as text.
    const TEXT: Vr = Vr(Self::AE.0
        | Self::AS.0
        | Self::CS.0
        | Self::DA.0
        | Self::DS.0
        | Self::DT.0
        | Self::IS.0
        | Self::LO.0
        | Self::LT.0
        | Self::PN.0
        | Self::SH.0
        | Self::ST.0
        | Self::TM.0
        | Self::UC.0
        | Self::UI.0
        | Self::UR.0
        | Self::UT.0);

    /// `vr & other`.
    pub fn any(self, other: Vr) -> bool {
        self.0 & other.0 != 0
    }

    pub fn is_long(self) -> bool {
        self.any(Self::LONG)
    }

    pub fn is_text(self) -> bool {
        self.any(Self::TEXT)
    }

    /// `VR::GetLength`: the bytes of its length's field (which stand, once more, for the two
    /// letters and what follows them).
    pub fn length_size(self) -> u32 {
        if self.is_long() { 4 } else { 2 }
    }

    /// `VR::IsVRFile`: one representation, or none.
    pub fn is_single(self) -> bool {
        self.0.count_ones() <= 1
    }

    /// `VR::GetSize` of the binary ones: the bytes of one value (of a tag, its halves).
    pub fn value_size(self) -> usize {
        match self {
            Self::AT | Self::OW | Self::SS | Self::US | Self::US_SS => 2,
            Self::FL | Self::OF | Self::OL | Self::SL | Self::UL => 4,
            Self::FD | Self::OD | Self::OV | Self::SV | Self::UV => 8,
            _ => 1,
        }
    }

    pub fn letters(self) -> &'static [u8; 2] {
        match self.0.count_ones() {
            1 => NAMES[self.0.trailing_zeros() as usize],
            _ => b"??",
        }
    }

    /// `GetVRTypeFromFile`: two printable letters that name nothing are an unknown
    /// representation, others none.
    pub fn from_file(letters: [u8; 2]) -> Vr {
        if let Some(vr) = Self::named(letters) {
            return vr;
        }
        if letters.iter().all(|b| (b' '..=b'~').contains(b)) {
            Self::UN
        } else {
            Self::INVALID
        }
    }

    /// `VR::IsValid(letters)`, and which it is.
    pub fn named(letters: [u8; 2]) -> Option<Vr> {
        NAMES
            .iter()
            .position(|n| **n == letters)
            .map(|i| Vr(1 << i))
    }

    /// `GetVRType(letters) != VR_END`: the names and the two question marks of none.
    pub fn is_known_word(letters: [u8; 2]) -> bool {
        letters == *b"??" || Self::named(letters).is_some()
    }
}

/// `gdcm::DictEntry` without its names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub vr: Vr,
    /// `VM::GetLength()`: 0 where the number of values is not fixed.
    pub values: usize,
}

const NOTHING: Entry = Entry {
    vr: Vr::INVALID,
    values: 0,
};

/// `Dicts::GetDictEntry` of a public element, a group's length or a private creator (the elements
/// of private groups are not looked up: ITK does not keep them).
pub(super) fn entry(tag: Tag) -> Entry {
    static TABLE: OnceLock<HashMap<Tag, Entry>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut out = HashMap::new();
        let mut group = 0;
        for word in super::dictionary::PUBLIC.split_ascii_whitespace() {
            let hex = |s: &str| u16::from_str_radix(s, 16).expect("the table's digits");
            if word.len() == 4 {
                group = hex(word);
                continue;
            }
            let vr = match &word[4..6] {
                "bw" => Vr::OB_OW,
                "us" => Vr::US_SS,
                "uw" => Vr::US_SS_OW,
                "uo" => Vr::US_OW,
                "??" => Vr::INVALID,
                w => Vr::named(w.as_bytes().try_into().expect("two letters")).expect("a name"),
            };
            let values = match &word[6..] {
                "n" => 0,
                "g" => 16,
                digit => usize::from(digit.as_bytes()[0] - b'0'),
            };
            out.insert(Tag(group, hex(&word[..4])), Entry { vr, values });
        }
        out
    });
    if tag.is_group_length() {
        return Entry {
            vr: Vr::UL,
            values: 1,
        };
    }
    if tag.is_public() {
        let group = match tag.0 >> 8 {
            0x50 => 0x5000,
            0x60 => 0x6000,
            _ => tag.0,
        };
        return table.get(&Tag(group, tag.1)).copied().unwrap_or(NOTHING);
    }
    if tag.is_private_creator() {
        return Entry {
            vr: Vr::LO,
            values: 1,
        };
    }
    NOTHING
}

/// `gdcm::TransferSyntax`: how a file's elements and pixels are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Syntax {
    ImplicitLittle,
    ImplicitBigPrivateGe,
    ExplicitLittle,
    Deflated,
    ExplicitBig,
    JpegBaseline,
    JpegExtended24,
    JpegExtended35,
    JpegSpectral68,
    JpegProgressive1012,
    JpegLossless14,
    JpegLossless141,
    JpegLsLossless,
    JpegLsNear,
    Jpeg2000Lossless,
    Jpeg2000,
    Jpeg2000Part2Lossless,
    Jpeg2000Part2,
    Rle,
    Mpeg2Main,
    ImplicitBigAcrNema,
    WeirdPapyrus,
    CtPrivateEle,
    Jpip,
    Mpeg2High,
    Mpeg4High,
    Mpeg4Bd,
    Unknown,
}

const SYNTAXES: [(&[u8], Syntax); 28] = [
    (b"1.2.840.10008.1.2", Syntax::ImplicitLittle),
    (b"1.2.840.113619.5.2", Syntax::ImplicitBigPrivateGe),
    (b"1.2.840.10008.1.2.1", Syntax::ExplicitLittle),
    (b"1.2.840.10008.1.2.1.99", Syntax::Deflated),
    (b"1.2.840.10008.1.2.2", Syntax::ExplicitBig),
    (b"1.2.840.10008.1.2.4.50", Syntax::JpegBaseline),
    (b"1.2.840.10008.1.2.4.51", Syntax::JpegExtended24),
    (b"1.2.840.10008.1.2.4.52", Syntax::JpegExtended35),
    (b"1.2.840.10008.1.2.4.53", Syntax::JpegSpectral68),
    (b"1.2.840.10008.1.2.4.55", Syntax::JpegProgressive1012),
    (b"1.2.840.10008.1.2.4.57", Syntax::JpegLossless14),
    (b"1.2.840.10008.1.2.4.70", Syntax::JpegLossless141),
    (b"1.2.840.10008.1.2.4.80", Syntax::JpegLsLossless),
    (b"1.2.840.10008.1.2.4.81", Syntax::JpegLsNear),
    (b"1.2.840.10008.1.2.4.90", Syntax::Jpeg2000Lossless),
    (b"1.2.840.10008.1.2.4.91", Syntax::Jpeg2000),
    (b"1.2.840.10008.1.2.4.92", Syntax::Jpeg2000Part2Lossless),
    (b"1.2.840.10008.1.2.4.93", Syntax::Jpeg2000Part2),
    (b"1.2.840.10008.1.2.5", Syntax::Rle),
    (b"1.2.840.10008.1.2.4.100", Syntax::Mpeg2Main),
    (b"ImplicitVRBigEndianACRNEMA", Syntax::ImplicitBigAcrNema),
    (b"1.2.840.10008.1.20", Syntax::WeirdPapyrus),
    (b"1.3.46.670589.33.1.4.1", Syntax::CtPrivateEle),
    (b"1.2.840.10008.1.2.4.94", Syntax::Jpip),
    (b"1.2.840.10008.1.2.4.101", Syntax::Mpeg2High),
    (b"1.2.840.10008.1.2.4.102", Syntax::Mpeg4High),
    (b"1.2.840.10008.1.2.4.103", Syntax::Mpeg4Bd),
    (b"Unknown Transfer Syntax", Syntax::Unknown),
];

impl Syntax {
    /// `GetTSType` of a C string (spaces at its end do not count).
    pub fn named(uid: &[u8]) -> Option<Syntax> {
        let uid = c_string(uid);
        let end = uid.iter().rposition(|b| *b != b' ').map_or(0, |i| i + 1);
        SYNTAXES
            .iter()
            .find(|(name, _)| *name == &uid[..end])
            .map(|(_, s)| *s)
    }

    /// Its identifier (`GetTSString`).
    pub fn uid(self) -> &'static [u8] {
        SYNTAXES[self as usize].0
    }

    pub fn is_implicit(self) -> bool {
        matches!(
            self,
            Syntax::ImplicitLittle
                | Syntax::ImplicitBigAcrNema
                | Syntax::ImplicitBigPrivateGe
                | Syntax::WeirdPapyrus
        )
    }

    pub fn is_big_endian(self) -> bool {
        matches!(self, Syntax::ExplicitBig | Syntax::ImplicitBigAcrNema)
    }

    /// `IsEncapsulated`: the pixels stand in fragments.
    pub fn is_encapsulated(self) -> bool {
        self.is_jpeg()
            || self.is_jpeg_ls()
            || self.is_jpeg_2000()
            || matches!(
                self,
                Syntax::Jpip
                    | Syntax::Rle
                    | Syntax::Mpeg2Main
                    | Syntax::Mpeg2High
                    | Syntax::Mpeg4High
                    | Syntax::Mpeg4Bd
            )
    }

    /// `JPEGCodec::CanDecode`.
    pub fn is_jpeg(self) -> bool {
        matches!(
            self,
            Syntax::JpegBaseline
                | Syntax::JpegExtended24
                | Syntax::JpegExtended35
                | Syntax::JpegSpectral68
                | Syntax::JpegProgressive1012
                | Syntax::JpegLossless14
                | Syntax::JpegLossless141
        )
    }

    /// `JPEGLSCodec::CanDecode`.
    pub fn is_jpeg_ls(self) -> bool {
        matches!(self, Syntax::JpegLsLossless | Syntax::JpegLsNear)
    }

    /// `JPEG2000Codec::CanDecode`.
    pub fn is_jpeg_2000(self) -> bool {
        matches!(
            self,
            Syntax::Jpeg2000Lossless
                | Syntax::Jpeg2000
                | Syntax::Jpeg2000Part2Lossless
                | Syntax::Jpeg2000Part2
        )
    }

    /// `RAWCodec::CanDecode`.
    pub fn is_raw(self) -> bool {
        matches!(
            self,
            Syntax::ImplicitLittle
                | Syntax::ExplicitLittle
                | Syntax::ExplicitBig
                | Syntax::ImplicitBigPrivateGe
                | Syntax::Deflated
        )
    }
}

/// The bytes before the first zero.
pub(super) fn c_string(s: &[u8]) -> &[u8] {
    &s[..s.iter().position(|b| *b == 0).unwrap_or(s.len())]
}
