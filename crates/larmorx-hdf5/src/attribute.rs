// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The attributes of an object: small named values beside its data (HDF5 1.12.1's `src/H5Oattr.c`, `src/H5Oainfo.c`,
//! `src/H5Adense.c`), stored as messages of the object's header or, when they are many or large, in a fractal heap indexed
//! by a version-2 B-tree.

use crate::btree;
use crate::datatype::{self, Datatype, Order};
use crate::error::{Result, corrupt, unsupported};
use crate::file::File;
use crate::heap;
use crate::message::{self, Dataspace};
use crate::object::{ObjectHeader, flag, msg};
use crate::source::{Cursor, UNDEF};

/// `H5O_FHEAP_ID_LEN`: the heap ID of a densely stored attribute.
const HEAP_ID: usize = 8;

/// One attribute: its name, type, shape and stored bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
    pub name: Vec<u8>,
    pub dtype: Datatype,
    pub space: Dataspace,
    pub data: Vec<u8>,
}

impl Attribute {
    /// The number of elements.
    pub fn len(&self) -> usize {
        self.space.npoints() as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The first `room` bytes of a fixed-length string up to its end, or `None` for another type (`H5Aread` into a C string
    /// of `room` bytes, which has no conversion from a variable-length one).
    pub fn text(&self, room: usize) -> Option<&[u8]> {
        let Datatype::String { size, .. } = self.dtype else {
            return None;
        };
        let b = self.data.get(..size.min(room))?;
        Some(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
    }

    /// The numbers as doubles (`H5Aread` with `H5T_NATIVE_DOUBLE`), or `None` for a type that is no number.
    pub fn doubles(&self) -> Option<Vec<f64>> {
        match &self.dtype {
            Datatype::Float(f) => {
                let strip = (self.data.len() / f.size.max(1)).max(1);
                Some(
                    datatype::convert_floats(f, true, &self.data, strip, false)
                        .ok()?
                        .0,
                )
            }
            Datatype::Integer { .. } => {
                Some(self.integers()?.into_iter().map(|v| v as f64).collect())
            }
            _ => None,
        }
    }

    /// The numbers as 32-bit integers, those beyond their range at its end (`H5Aread` with `H5T_NATIVE_INT`).
    pub fn ints(&self) -> Option<Vec<i32>> {
        let clamp = |v: i128| v.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
        match &self.dtype {
            Datatype::Integer { .. } => Some(self.integers()?.into_iter().map(clamp).collect()),
            Datatype::Float(_) => Some(self.doubles()?.into_iter().map(|v| v as i32).collect()),
            _ => None,
        }
    }

    fn integers(&self) -> Option<Vec<i128>> {
        let Datatype::Integer {
            size,
            order,
            signed,
        } = self.dtype
        else {
            return None;
        };
        if size == 0 || size > 8 {
            return None;
        }
        let one = |b: &[u8]| {
            let fold = |v: u64, x: &u8| v << 8 | u64::from(*x);
            let v = if order == Order::Be {
                b.iter().fold(0, fold)
            } else {
                b.iter().rev().fold(0, fold)
            };
            let bits = 64 - 8 * size as u32;
            if signed {
                i128::from((v << bits) as i64 >> bits)
            } else {
                i128::from(v)
            }
        };
        Some(self.data.chunks_exact(size).map(one).collect())
    }
}

/// `H5O__attr_decode`.
fn decode(file: &File, data: &[u8]) -> Result<Attribute> {
    let sb = file.superblock();
    let (a, s) = (sb.sizeof_addr, sb.sizeof_size);
    let mut c = Cursor::new(data, a, s, "an attribute message");
    let version = c.u8()?;
    if !(1..=3).contains(&version) {
        return Err(corrupt("bad version number for attribute message"));
    }
    let flags = c.u8()?;
    let flags = if version > 1 { flags } else { 0 };
    let sizes = [
        usize::from(c.u16()?),
        usize::from(c.u16()?),
        usize::from(c.u16()?),
    ];
    if version > 2 {
        c.u8()?; // the name's character set
    }
    // Version 1 pads each part to 8 bytes.
    let mut part = |size: usize| {
        let b = c.bytes(size)?;
        if version == 1 {
            c.skip(size.next_multiple_of(8) - size)?;
        }
        Ok(b)
    };
    let name = part(sizes[0])?;
    let name = name[..name.iter().position(|x| *x == 0).unwrap_or(name.len())].to_vec();
    let dtype = part(sizes[1])?;
    let dtype = if flags & 1 != 0 {
        let at = message::shared_location(&mut Cursor::new(dtype, a, s, "a shared datatype"))?;
        let message::SharedAt::Object(at) = at else {
            return Err(unsupported(
                "an attribute's datatype in the file's shared-message heap",
            ));
        };
        let header = file.object_header(at)?;
        let m = header
            .find(msg::DATATYPE)
            .ok_or_else(|| corrupt("a committed datatype without its message"))?;
        message::datatype(&mut Cursor::new(&m.data, a, s, "a datatype message"))?
    } else {
        message::datatype(&mut Cursor::new(dtype, a, s, "a datatype message"))?
    };
    let space = part(sizes[2])?;
    if flags & 2 != 0 {
        return Err(unsupported("an attribute's shared dataspace"));
    }
    let space = message::dataspace(&mut Cursor::new(space, a, s, "a dataspace message"))?;
    let size = usize::try_from(space.npoints())
        .ok()
        .and_then(|n| n.checked_mul(dtype.size()));
    let size = size.ok_or_else(|| corrupt("bad attribute size"))?;
    Ok(Attribute {
        name,
        dtype,
        space,
        data: c.bytes(size)?.to_vec(),
    })
}

/// The attributes of an object, in the order they are stored.
pub(crate) fn attributes(file: &File, oh: &ObjectHeader) -> Result<Vec<Attribute>> {
    let sb = file.superblock();
    let (a, s) = (sb.sizeof_addr, sb.sizeof_size);
    let mut out = Vec::new();
    for m in oh.all(msg::ATTRIBUTE) {
        if m.flags & flag::SHARED != 0 {
            return Err(unsupported(
                "an attribute in the file's shared-message heap",
            ));
        }
        out.push(decode(file, &m.data)?);
    }
    let Some(m) = oh.find(msg::ATTRIBUTE_INFO) else {
        return Ok(out);
    };
    let mut c = Cursor::new(&m.data, a, s, "an attribute info message");
    if c.u8()? != 0 {
        return Err(corrupt("bad version number for attribute info message"));
    }
    if c.u8()? & 1 != 0 {
        c.u16()?; // the highest creation order
    }
    let (heap_addr, names) = (c.addr()?, c.addr()?);
    if heap_addr == UNDEF {
        return Ok(out);
    }
    let fh = heap::FractalHeap::open(file, heap_addr)?;
    for rec in btree::v2_records(file, &btree::v2_header(file, names, 8)?)? {
        // `H5A_dense_bt2_name_rec_t`: the heap ID, the message's flags, its creation order, the name's hash.
        let (Some(id), Some(flags)) = (rec.get(..HEAP_ID), rec.get(HEAP_ID)) else {
            return Err(corrupt("bad attribute name index record"));
        };
        if flags & flag::SHARED != 0 {
            return Err(unsupported(
                "an attribute in the file's shared-message heap",
            ));
        }
        out.push(decode(file, &fh.read(file, id)?)?);
    }
    Ok(out)
}
