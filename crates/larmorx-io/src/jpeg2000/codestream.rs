// SPDX-License-Identifier: Apache-2.0 AND BSD-2-Clause
//! The codestream of JPEG 2000 (ISO/IEC 15444-1, annex A) as OpenJPEG reads it (`j2k.c`): the marker segments of the main
//! header and of the tile-parts, and the bytes of every tile.

use super::{Result, fail};

/// `SIZ`: the reference grid and the components.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Size {
    pub x: [u32; 2],
    pub y: [u32; 2],
    /// The tiles' size and the place of the first.
    pub tile: [u32; 2],
    pub origin: [u32; 2],
    pub components: Vec<Precision>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Precision {
    pub bits: u32,
    pub signed: bool,
    pub dx: u32,
    pub dy: u32,
}

/// The coding of a tile's component (`COD`, `COC`, `QCD`, `QCC`, `RGN`).
#[derive(Clone, Debug, Default)]
pub(super) struct Coding {
    pub levels: usize,
    /// The exponents of a code-block's width and height, the style of its passes.
    pub block: [u32; 2],
    pub style: u8,
    pub reversible: bool,
    /// The exponents of the precincts' width and height, level by level from the lowest.
    pub precincts: Vec<[u32; 2]>,
    pub guard: u32,
    /// The exponent and the mantissa of every band's step.
    pub steps: Vec<(u32, u32)>,
    /// The region of interest's shift.
    pub shift: u32,
}

/// A progression: the bounds of the resolutions, components and layers, and the order.
#[derive(Clone, Copy, Debug)]
pub(super) struct Progression {
    pub resolutions: [usize; 2],
    pub components: [usize; 2],
    pub layers: usize,
    pub order: u8,
}

/// A tile's coding, and its data.
#[derive(Clone, Debug, Default)]
pub(super) struct Tile {
    /// `SOP` markers before the packets, `EPH` markers after their headers.
    pub starts: bool,
    pub ends: bool,
    pub order: u8,
    pub layers: usize,
    pub transformed: bool,
    pub coding: Vec<Coding>,
    pub progressions: Vec<Progression>,
    /// The packet headers kept apart (`PPM`, `PPT`).
    pub headers: Option<Vec<u8>>,
    pub data: Vec<u8>,
    pub seen: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Codestream {
    pub size: Size,
    pub main: Tile,
    pub tiles: Vec<Tile>,
    /// The end marker follows the last tile-part.
    pub ended: bool,
    /// Two other bytes do, and nothing after them.
    pub nearly_ended: bool,
    /// Some tile stands in several parts; the main header holds the packet headers.
    pub split: bool,
    pub packed: bool,
}

impl Codestream {
    /// The tiles along x and y.
    pub fn grid(&self) -> [usize; 2] {
        let s = &self.size;
        [s.x, s.y].iter().enumerate().fold([0; 2], |mut n, (k, e)| {
            n[k] = (e[1] - s.origin[k]).div_ceil(s.tile[k]) as usize;
            n
        })
    }
}

/// The bytes of a marker segment.
struct Segment<'a> {
    b: &'a [u8],
    at: usize,
}

impl Segment<'_> {
    fn left(&self) -> usize {
        self.b.len() - self.at
    }

    fn take(&mut self, n: usize) -> Result<u32> {
        let Some(b) = self.b.get(self.at..self.at + n) else {
            return fail("a marker segment ends before its last field");
        };
        self.at += n;
        Ok(b.iter().fold(0, |v, b| v << 8 | u32::from(*b)))
    }

    /// A component's number: two bytes in an image of many.
    fn component(&mut self, of: usize) -> Result<usize> {
        Ok(self.take(if of <= 256 { 1 } else { 2 })? as usize)
    }
}

fn size(b: &[u8]) -> Result<Size> {
    let mut s = Segment { b, at: 0 };
    s.take(2)?; // the capabilities
    let v: Vec<u32> = (0..8).map(|_| s.take(4)).collect::<Result<_>>()?;
    let count = s.take(2)? as usize;
    if count == 0 || count > 16384 || s.left() != 3 * count {
        return fail(format!(
            "SIZ marker: {count} components in {} bytes",
            s.left()
        ));
    }
    let mut out = Size {
        x: [v[2], v[0]],
        y: [v[3], v[1]],
        tile: [v[4], v[5]],
        origin: [v[6], v[7]],
        components: Vec::with_capacity(count),
    };
    let empty = out.x[0] >= out.x[1] || out.y[0] >= out.y[1];
    if empty || out.tile.contains(&0) {
        return fail("SIZ marker: negative or zero image size");
    }
    for k in 0..2 {
        let from = [out.x[0], out.y[0]][k];
        if out.origin[k] > from
            || u64::from(out.origin[k]) + u64::from(out.tile[k]) <= u64::from(from)
        {
            return fail("SIZ marker: illegal tile offset");
        }
    }
    if v[0] > i32::MAX as u32 || v[1] > i32::MAX as u32 {
        return fail("SIZ marker: an image too large");
    }
    for _ in 0..count {
        let (p, dx, dy) = (s.take(1)?, s.take(1)?, s.take(1)?);
        let c = Precision {
            bits: (p & 0x7f) + 1,
            signed: p & 0x80 != 0,
            dx,
            dy,
        };
        if dx == 0 || dy == 0 {
            return fail("SIZ marker: a component's step of 0");
        }
        if c.bits > 31 {
            return fail(format!("Unsupported precision of {} bits", c.bits));
        }
        out.components.push(c);
    }
    Ok(out)
}

/// `opj_j2k_read_SPCod_SPCoc`.
fn blocks(s: &mut Segment<'_>, own: bool, c: &mut Coding) -> Result<()> {
    c.levels = s.take(1)? as usize;
    if c.levels > 32 {
        return fail("a component of more than 33 resolutions");
    }
    c.block = [s.take(1)? + 2, s.take(1)? + 2];
    if c.block.iter().any(|&b| b > 10) || c.block[0] + c.block[1] > 12 {
        return fail("Error reading SPCod SPCoc element, Invalid cblkw/cblkh combination");
    }
    c.style = s.take(1)? as u8;
    if c.style & 0xc0 != 0 {
        return fail("Error reading SPCod SPCoc element, Invalid code-block style found");
    }
    c.reversible = s.take(1)? == 1;
    c.precincts = (0..=c.levels)
        .map(|level| {
            if !own {
                return Ok([15, 15]);
            }
            let v = s.take(1)?;
            let p = [v & 15, v >> 4];
            if level > 0 && p.contains(&0) {
                return fail("Invalid precinct size");
            }
            Ok(p)
        })
        .collect::<Result<_>>()?;
    Ok(())
}

/// `opj_j2k_read_SQcd_SQcc`.
fn steps(s: &mut Segment<'_>, c: &mut Coding) -> Result<()> {
    let v = s.take(1)?;
    c.guard = v >> 5;
    let kind = v & 31;
    c.steps.clear();
    match kind {
        0 => {
            while s.left() > 0 {
                c.steps.push((s.take(1)? >> 3, 0));
            }
        }
        1 => {
            let v = s.take(2)?;
            let (e, m) = (v >> 11, v & 0x7ff);
            c.steps = (0..97u32)
                .map(|band| (e.saturating_sub(band.saturating_sub(1) / 3), m))
                .collect();
        }
        _ => {
            while s.left() > 1 {
                let v = s.take(2)?;
                c.steps.push((v >> 11, v & 0x7ff));
            }
        }
    }
    if c.steps.is_empty() {
        return fail("Error reading SQcd or SQcc element");
    }
    // A band without a step of its own has none of the two.
    c.steps.resize(97, (0, 0));
    Ok(())
}

impl Tile {
    /// One marker segment of a header.
    fn read(&mut self, marker: u16, b: &[u8]) -> Result<()> {
        let count = self.coding.len();
        let s = &mut Segment { b, at: 0 };
        let known = |c: usize| {
            if c < count {
                Ok(c)
            } else {
                fail(format!("a marker of the component {c} of {count}"))
            }
        };
        match marker {
            0xff52 => {
                let style = s.take(1)?;
                (self.starts, self.ends) = (style & 2 != 0, style & 4 != 0);
                self.order = s.take(1)? as u8;
                if self.order > 4 {
                    return fail("Unknown progression order in COD marker");
                }
                self.layers = s.take(2)? as usize;
                if self.layers == 0 {
                    return fail("Invalid number of layers in COD marker");
                }
                self.transformed = match s.take(1)? {
                    0 => false,
                    1 => true,
                    _ => return fail("Invalid multiple component transformation"),
                };
                let mut c = Coding::default();
                blocks(s, style & 1 != 0, &mut c)?;
                for own in &mut self.coding {
                    *own = Coding {
                        guard: own.guard,
                        steps: std::mem::take(&mut own.steps),
                        shift: own.shift,
                        ..c.clone()
                    };
                }
            }
            0xff53 => {
                let c = known(s.component(count)?)?;
                let style = s.take(1)?;
                blocks(s, style & 1 != 0, &mut self.coding[c])?;
            }
            0xff5c => {
                let mut c = Coding::default();
                steps(s, &mut c)?;
                for own in &mut self.coding {
                    own.guard = c.guard;
                    own.steps.clone_from(&c.steps);
                }
            }
            0xff5d => {
                let c = known(s.component(count)?)?;
                steps(s, &mut self.coding[c])?;
            }
            0xff5e => {
                let c = known(s.component(count)?)?;
                s.take(1)?;
                self.coding[c].shift = s.take(1)?;
            }
            0xff5f => {
                let size = if count <= 256 { 7 } else { 9 };
                if s.left() == 0 || !s.left().is_multiple_of(size) {
                    return fail("Error reading POC marker");
                }
                while s.left() > 0 {
                    let first = s.take(1)? as usize;
                    let component = s.component(count)?;
                    let layers = (s.take(2)? as usize).min(self.layers);
                    let last = s.take(1)? as usize;
                    let end = s.component(count)?;
                    self.progressions.push(Progression {
                        resolutions: [first, last],
                        components: [component, end.min(count)],
                        layers,
                        order: s.take(1)? as u8,
                    });
                }
            }
            // Part 2's transformations.
            0xff74..=0xff78 => return fail("a transformation of JPEG 2000's part 2"),
            _ => {}
        }
        Ok(())
    }
}

/// `PPM` (or `PPT`) segments by their number, joined.
fn joined(mut parts: Vec<(u32, &[u8])>) -> Vec<u8> {
    parts.sort_by_key(|p| p.0);
    parts.iter().flat_map(|p| p.1).copied().collect()
}

/// The main header: its size and where it ends (at the first `SOT`).
fn main_header<'a>(b: &'a [u8], packed: &mut Vec<(u32, &'a [u8])>) -> Result<(Codestream, usize)> {
    let word = |at: usize| b.get(at..at + 2).map(|v| u16::from_be_bytes([v[0], v[1]]));
    if word(0) != Some(0xff4f) {
        return fail("Expected a SOC marker");
    }
    let mut out = Codestream::default();
    let mut at = 2;
    let mut seen = [false; 3];
    loop {
        let Some(marker) = word(at) else {
            return fail("Stream too short");
        };
        if marker < 0xff00 {
            return fail(format!(
                "A marker ID was expected (0xff--) instead of {marker:x}"
            ));
        }
        if marker == 0xff90 {
            break;
        }
        let Some(length) = word(at + 2).map(usize::from).filter(|n| *n >= 2) else {
            return fail("Stream too short");
        };
        let Some(body) = b.get(at + 4..at + 2 + length) else {
            return fail("Marker size inconsistent with stream length");
        };
        match marker {
            0xff51 => {
                out.size = size(body)?;
                out.main.coding = vec![Coding::default(); out.size.components.len()];
                seen[0] = true;
            }
            _ if !seen[0] => return fail("Marker is not compliant with its position"),
            0xff60 => packed.push((
                body.first().map_or(0, |b| u32::from(*b)),
                body.get(1..).unwrap_or_default(),
            )),
            _ => {
                seen[1] |= marker == 0xff52;
                seen[2] |= marker == 0xff5c;
                out.main.read(marker, body)?;
            }
        }
        at += 2 + length;
    }
    match seen {
        [false, ..] => fail("required SIZ marker not found in main header"),
        [_, false, _] => fail("required COD marker not found in main header"),
        [_, _, false] => fail("required QCD marker not found in main header"),
        _ => Ok((out, at)),
    }
}

/// The size of the image alone.
pub fn read_size(b: &[u8]) -> Result<Size> {
    Ok(main_header(b, &mut Vec::new())?.0.size)
}

/// Every header and the tiles' data.
pub(super) fn read(b: &[u8]) -> Result<Codestream> {
    let mut packed = Vec::new();
    let (mut out, mut at) = main_header(b, &mut packed)?;
    let word = |at: usize| b.get(at..at + 2).map(|v| u16::from_be_bytes([v[0], v[1]]));
    let long = |at: usize| {
        b.get(at..at + 4)
            .map(|v| u32::from_be_bytes([v[0], v[1], v[2], v[3]]))
    };
    let grid = out.grid();
    if grid[0] * grid[1] > 65535 {
        return fail("Invalid number of tiles (maximum fixed by jpeg2000 norm is 65535 tiles)");
    }
    out.tiles = vec![out.main.clone(); grid[0] * grid[1]];
    // The main header's packet headers: the tile-parts take theirs in turn, each after its length.
    let packed = (!packed.is_empty()).then(|| joined(packed));
    let mut rest = packed.as_deref().unwrap_or_default();
    while word(at) == Some(0xff90) {
        let (Some(tile), Some(length)) = (word(at + 4).map(usize::from), long(at + 6)) else {
            return fail("Stream too short");
        };
        let Some(t) = out.tiles.get_mut(tile) else {
            return fail(format!("Invalid tile number {tile}"));
        };
        // Without a length the part goes on to the end marker.
        let end = match length as usize {
            0 => b
                .len()
                .saturating_sub(if b.ends_with(&[0xff, 0xd9]) { 2 } else { 0 }),
            n if n < 12 || n == 13 => {
                return fail(format!(
                    "Psot value is not correct regards to the JPEG2000 norm: {n}"
                ));
            }
            n => at + n,
        };
        if end > b.len() {
            return fail("Tile part length size inconsistent with stream length");
        }
        let mut own: Vec<(u32, &[u8])> = Vec::new();
        let mut progressions = false;
        at += 12;
        while at < end {
            let Some(marker) = word(at) else {
                return fail("Stream too short");
            };
            if marker == 0xff93 {
                at += 2;
                break;
            }
            let Some(size) = word(at + 2).map(usize::from).filter(|n| *n >= 2) else {
                return fail("Inconsistent marker size");
            };
            let Some(body) = b.get(at + 4..at + 2 + size) else {
                return fail("Marker size inconsistent with stream length");
            };
            if marker == 0xff61 {
                own.push((
                    body.first().map_or(0, |b| u32::from(*b)),
                    body.get(1..).unwrap_or_default(),
                ));
            } else {
                if marker == 0xff5f && !std::mem::replace(&mut progressions, true) && !t.seen {
                    t.progressions.clear();
                }
                t.read(marker, body)?;
            }
            at += 2 + size;
        }
        if packed.is_some() {
            let Some((n, tail)) = rest.split_first_chunk::<4>() else {
                return fail("Not enough bytes to read Nppm");
            };
            let n = u32::from_be_bytes(*n) as usize;
            let Some(head) = tail.get(..n) else {
                return fail("Not enough bytes to read Ippm");
            };
            t.headers.get_or_insert_default().extend_from_slice(head);
            rest = &tail[n..];
        } else if !own.is_empty() {
            t.headers.get_or_insert_default().extend(joined(own));
        }
        out.split |= t.seen;
        t.data.extend_from_slice(b.get(at..end).unwrap_or_default());
        t.seen = true;
        at = at.max(end);
    }
    out.ended = word(at) == Some(0xffd9);
    out.nearly_ended = !out.ended && b.len() == at + 2;
    out.packed = packed.is_some();
    Ok(out)
}
