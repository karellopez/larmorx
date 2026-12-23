// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A small writer of DICOM files for the golden cases (larmorx's own code, from the DICOM
//! standard's part 10 and part 5): explicit or implicit little endian, or explicit big endian; every
//! name, date and number in the files is made up.
#![allow(dead_code)]

use std::collections::BTreeMap;

/// How the data set is written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Explicit,
    Implicit,
    BigEndian,
    /// No preamble and no group 2: a bare implicit data set.
    Bare,
}

/// A file's elements by tag: the representation and the value's bytes (numbers in little endian).
#[derive(Clone)]
pub struct Dicom {
    pub syntax: Syntax,
    /// The transfer syntax written into (0002,0010), when it is not the data set's own.
    pub uid: Option<&'static str>,
    pub elements: BTreeMap<(u16, u16), ([u8; 2], Vec<u8>)>,
}

impl Dicom {
    pub fn new(syntax: Syntax) -> Dicom {
        Dicom {
            syntax,
            uid: None,
            elements: BTreeMap::new(),
        }
    }

    pub fn set(&mut self, group: u16, element: u16, vr: &str, value: Vec<u8>) -> &mut Self {
        let vr: [u8; 2] = vr.as_bytes().try_into().expect("two letters");
        self.elements.insert((group, element), (vr, value));
        self
    }

    /// A text element.
    pub fn text(&mut self, group: u16, element: u16, vr: &str, value: &str) -> &mut Self {
        self.set(group, element, vr, value.as_bytes().to_vec())
    }

    /// An unsigned 16-bit element.
    pub fn us(&mut self, group: u16, element: u16, value: u16) -> &mut Self {
        self.set(group, element, "US", value.to_le_bytes().to_vec())
    }

    pub fn without(&mut self, group: u16, element: u16) -> &mut Self {
        self.elements.remove(&(group, element));
        self
    }

    /// The file's bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let mut data = Vec::new();
        for ((g, e), (vr, value)) in &self.elements {
            self.element(&mut data, [*g, *e], *vr, value, self.syntax);
        }
        if self.syntax == Syntax::Bare {
            return data;
        }
        let uid = self.uid.unwrap_or(match self.syntax {
            Syntax::Implicit | Syntax::Bare => "1.2.840.10008.1.2",
            Syntax::Explicit => "1.2.840.10008.1.2.1",
            Syntax::BigEndian => "1.2.840.10008.1.2.2",
        });
        let mut meta = Vec::new();
        for (e, vr, value) in [
            (1u16, b"OB", vec![0u8, 1]),
            (2, b"UI", b"1.2.840.10008.5.1.4.1.1.4".to_vec()),
            (3, b"UI", b"1.2.3.4".to_vec()),
            (0x10, b"UI", uid.as_bytes().to_vec()),
            (0x12, b"UI", b"1.2.3".to_vec()),
        ] {
            self.element(&mut meta, [2, e], *vr, &value, Syntax::Explicit);
        }
        let mut b = vec![0u8; 128];
        b.extend_from_slice(b"DICM");
        let length = (meta.len() as u32).to_le_bytes();
        self.element(&mut b, [2, 0], *b"UL", &length, Syntax::Explicit);
        b.extend(meta);
        b.extend(data);
        b
    }

    fn element(&self, b: &mut Vec<u8>, tag: [u16; 2], vr: [u8; 2], value: &[u8], syntax: Syntax) {
        let big = syntax == Syntax::BigEndian;
        let two = |v: u16| {
            if big {
                v.to_be_bytes()
            } else {
                v.to_le_bytes()
            }
        };
        let four = |v: u32| {
            if big {
                v.to_be_bytes()
            } else {
                v.to_le_bytes()
            }
        };
        let mut value = value.to_vec();
        if value.len() % 2 == 1 {
            value.push(if matches!(&vr, b"UI" | b"OB" | b"UN") {
                0
            } else {
                b' '
            });
        }
        if big {
            let size = match &vr {
                b"US" | b"SS" | b"OW" => 2,
                b"UL" | b"SL" | b"FL" => 4,
                b"FD" => 8,
                _ => 1,
            };
            for x in value.chunks_exact_mut(size) {
                x.reverse();
            }
        }
        b.extend_from_slice(&two(tag[0]));
        b.extend_from_slice(&two(tag[1]));
        let n = value.len() as u32;
        if matches!(syntax, Syntax::Implicit | Syntax::Bare) {
            b.extend_from_slice(&four(n));
        } else {
            b.extend_from_slice(&vr);
            if matches!(&vr, b"OB" | b"OW" | b"SQ" | b"UN" | b"UT") {
                b.extend_from_slice(&[0, 0]);
                b.extend_from_slice(&four(n));
            } else {
                b.extend_from_slice(&two(n as u16));
            }
        }
        b.extend_from_slice(&value);
    }
}
