// SPDX-License-Identifier: Apache-2.0 AND BSD-2-Clause
//! Writing JPEG 2000 without loss, as OpenJPEG does with its default settings: one tile, one layer, one precinct a
//! resolution, code-blocks of 64 by 64, the reversible wavelet (`j2k.c`, `tcd.c`, `t2.c`, `jp2.c`).

use rayon::prelude::*;

use super::{Result, SIGNATURE, block, fail, wavelet};

/// The two versions of OpenJPEG ITK carries, which write other comments and count a block's last passes otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writer {
    /// ITK's own, for `.jp2` and `.j2k` files.
    Itk,
    /// GDCM's, for DICOM files.
    Gdcm,
}

impl Writer {
    fn comment(self) -> &'static [u8] {
        match self {
            Writer::Itk => b"Created by OpenJPEG version 1.2.0",
            Writer::Gdcm => b"Created by GDCM/OpenJPEG version 2.3.0",
        }
    }
}

/// The exponent of a code-block's width and height.
const BLOCK: usize = 6;
const GUARD: u32 = 2;

/// The bits of a packet header (B.10.1).
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    byte: u8,
    used: u32,
}

impl Bits {
    fn one(&mut self, bit: bool) {
        let room = if self.out.last() == Some(&0xff) { 7 } else { 8 };
        self.used += 1;
        self.byte |= u8::from(bit) << (room - self.used);
        if self.used == room {
            self.out.push(self.byte);
            (self.byte, self.used) = (0, 0);
        }
    }

    fn many(&mut self, value: u32, n: u32) {
        (0..n).rev().for_each(|k| self.one(value >> k & 1 == 1));
    }

    /// Table B.4.
    fn passes(&mut self, n: u32) {
        match n {
            1 => self.many(0, 1),
            2 => self.many(2, 2),
            3..=5 => self.many(0b1100 | (n - 3), 4),
            6..=36 => self.many(0b1_1110_0000 | (n - 6), 9),
            _ => self.many(0b1111_1111_1000_0000 | (n - 37), 16),
        }
    }

    fn end(mut self) -> Vec<u8> {
        if self.used > 0 || self.out.last() == Some(&0xff) {
            self.out.push(self.byte);
        }
        self.out
    }
}

/// A tag tree to write (B.10.2): the nodes level by level, the leaves first; each its value, how far it is told, and whether
/// the value itself is.
struct Tree(Vec<(usize, Vec<Node>)>);

type Node = (u32, u32, bool);

impl Tree {
    fn new(across: usize, values: impl Iterator<Item = u32>) -> Self {
        let mut levels = vec![(across, values.map(|v| (v, 0, false)).collect::<Vec<_>>())];
        while let Some((w, nodes)) = levels.last().filter(|l| l.1.len() > 1) {
            let (w, h) = (*w, nodes.len() / w);
            let (across, down) = (w.div_ceil(2), h.div_ceil(2));
            let mut up = vec![(u32::MAX, 0, false); across * down];
            for (k, n) in nodes.iter().enumerate() {
                let parent = &mut up[k / w / 2 * across + k % w / 2];
                parent.0 = parent.0.min(n.0);
            }
            levels.push((across, up));
        }
        Tree(levels)
    }

    /// Tells the leaf at `k` as far as `threshold`.
    fn write(&mut self, bits: &mut Bits, k: usize, threshold: u32) {
        let across = self.0[0].0;
        let mut low = 0;
        for (level, (w, nodes)) in self.0.iter_mut().enumerate().rev() {
            let (value, known, told) =
                &mut nodes[((k / across) >> level) * *w + ((k % across) >> level)];
            low = low.max(*known);
            while low < threshold {
                if low >= *value {
                    if !std::mem::replace(told, true) {
                        bits.one(true);
                    }
                    break;
                }
                bits.one(false);
                low += 1;
            }
            *known = low;
        }
    }
}

/// `numberOfResolutions` of ITK and GDCM: how often the shorter side can be halved, 6 at most; at least one.
fn resolutions(w: usize, h: usize) -> usize {
    (w.min(h).max(2).ilog2() as usize).min(6)
}

/// What stands before the picture in the codestream of a gray one of `bits` a sample (none: what OpenJPEG makes of a type
/// it was not told).
fn head((w, h): (usize, usize), bits: u32, signed: bool, writer: Writer) -> Vec<u8> {
    let mut out = vec![0xff, 0x4f];
    let mut segment = |marker: u8, body: &[u8]| {
        out.extend_from_slice(&[0xff, marker]);
        out.extend_from_slice(&(body.len() as u16 + 2).to_be_bytes());
        out.extend_from_slice(body);
    };
    let levels = resolutions(w, h) - 1;
    let mut size = vec![0, 0];
    for v in [w, h, 0, 0, w, h, 0, 0] {
        size.extend_from_slice(&(v as u32).to_be_bytes());
    }
    let depth = bits.wrapping_sub(1) as u8 | u8::from(signed) << 7;
    size.extend_from_slice(&[0, 1, depth, 1, 1]);
    segment(0x51, &size);
    segment(0x52, &[0, 0, 0, 1, 0, levels as u8, 4, 4, 0, 1]);
    let mut steps = vec![(GUARD << 5) as u8, (bits << 3) as u8];
    for _ in 0..levels {
        steps.extend([1, 1, 2].map(|gain| ((bits + gain) << 3) as u8));
    }
    segment(0x5c, &steps);
    segment(0x64, &[&[0, 1], writer.comment()].concat());
    out
}

/// The codestream OpenJPEG leaves when it cannot write the picture: its header and its end.
pub fn without_picture(size: (usize, usize), bits: u32, writer: Writer) -> Vec<u8> {
    let mut out = head(size, bits, false, writer);
    out.extend_from_slice(&[0xff, 0xd9]);
    out
}

/// Whether the OpenJPEG that ITK carries has room for the picture of this codestream (of [`encode`]): it gives a tile 1.3
/// times its samples' bytes and nine.
pub fn has_room(stream: &[u8], size: (usize, usize), bits: u32, writer: Writer) -> bool {
    // The tile's header (14 bytes) and the end of the stream (2) stand around the packets.
    let packets = stream.len() - head(size, bits, false, writer).len() - 16;
    let room = ((size.0 * size.1) as f64 * f64::from(bits) * 0.1625) as usize;
    packets <= room + 9
}

/// The codestream of a gray picture of `bits` a sample.
pub fn encode(
    samples: &[i32],
    (w, h): (usize, usize),
    bits: u32,
    signed: bool,
    writer: Writer,
) -> Result<Vec<u8>> {
    if w == 0 || h == 0 || samples.len() != w * h || w > i32::MAX as usize || h > i32::MAX as usize
    {
        return fail("a picture without samples");
    }
    let levels = resolutions(w, h) - 1;
    let shift = if signed { 0 } else { 1 << (bits - 1) };
    let mut plane: Vec<i32> = samples.iter().map(|v| v - shift).collect();
    let half = |n: usize, k: usize| n.div_ceil(1 << k);
    let sizes: Vec<(usize, usize)> = (0..=levels)
        .rev()
        .map(|k| (half(w, k), half(h, k)))
        .collect();
    wavelet::forward(&mut plane, w, &sizes);

    // Every band's place in the plane, and its code-blocks.
    let mut packets = Vec::new();
    for (r, &(rw, rh)) in sizes.iter().enumerate() {
        let (lw, lh) = if r == 0 { (0, 0) } else { sizes[r - 1] };
        let bands: &[u8] = if r == 0 { &[0] } else { &[1, 2, 3] };
        let mut head = Bits::default();
        let mut body = Vec::new();
        head.one(true);
        for &kind in bands {
            let (x, bw) = if kind & 1 != 0 {
                (lw, rw - lw)
            } else {
                (0, if r == 0 { rw } else { lw })
            };
            let (y, bh) = if kind & 2 != 0 {
                (lh, rh - lh)
            } else {
                (0, if r == 0 { rh } else { lh })
            };
            if bw == 0 || bh == 0 {
                continue;
            }
            let across = bw.div_ceil(1 << BLOCK);
            let count = across * bh.div_ceil(1 << BLOCK);
            let blocks: Vec<block::Coded> = (0..count)
                .into_par_iter()
                .map(|k| {
                    let (i, j) = ((k % across) << BLOCK, (k / across) << BLOCK);
                    let size = ((bw - i).min(1 << BLOCK), (bh - j).min(1 << BLOCK));
                    let values: Vec<i32> = (0..size.1)
                        .flat_map(|row| &plane[(y + j + row) * w + x + i..][..size.0])
                        .copied()
                        .collect();
                    block::encode(&values, size, kind, writer == Writer::Gdcm)
                })
                .collect();
            let gain = [0, 1, 1, 2][usize::from(kind)];
            let most = bits + gain + GUARD - 1;
            if blocks.iter().any(|b| b.planes > most) {
                return fail("a coefficient of too many bits");
            }
            // The layer a block first stands in: this one, or none.
            let mut included = Tree::new(
                across,
                blocks.iter().map(|b| if b.passes > 0 { 0 } else { 999 }),
            );
            let mut empty = Tree::new(
                across,
                blocks
                    .iter()
                    .map(|b| if b.passes > 0 { most - b.planes } else { 999 }),
            );
            for (k, b) in blocks.iter().enumerate() {
                included.write(&mut head, k, 1);
                if b.passes == 0 {
                    continue;
                }
                empty.write(&mut head, k, 999);
                head.passes(b.passes);
                let size = b.data.len() as u32;
                let width = u32::BITS - size.leading_zeros();
                let own = 3 + b.passes.ilog2();
                let more = width.saturating_sub(own);
                (0..more).for_each(|_| head.one(true));
                head.one(false);
                head.many(size, own + more);
                body.extend_from_slice(&b.data);
            }
        }
        packets.extend(head.end());
        packets.append(&mut body);
    }

    let mut out = head((w, h), bits, signed, writer);
    out.extend_from_slice(&[0xff, 0x90, 0, 10, 0, 0]);
    out.extend_from_slice(&(packets.len() as u32 + 14).to_be_bytes());
    out.extend_from_slice(&[0, 1, 0xff, 0x93]);
    out.append(&mut packets);
    out.extend_from_slice(&[0xff, 0xd9]);
    Ok(out)
}

/// A gray picture of 8 bits as a `.jp2` file.
pub fn boxed(codestream: &[u8], (w, h): (usize, usize), bits: u32) -> Vec<u8> {
    let mut out = SIGNATURE.to_vec();
    let mut add = |kind: &[u8; 4], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
    };
    add(b"ftyp", b"jp2 \0\0\0\0jp2 ");
    let mut header = b"\0\0\0\x16ihdr".to_vec();
    header.extend_from_slice(&(h as u32).to_be_bytes());
    header.extend_from_slice(&(w as u32).to_be_bytes());
    header.extend_from_slice(&[0, 1, bits.wrapping_sub(1) as u8, 7, 0, 0]);
    header.extend_from_slice(b"\0\0\0\x0fcolr\x01\0\0\0\0\0\x11");
    add(b"jp2h", &header);
    add(b"jp2c", codestream);
    out
}
