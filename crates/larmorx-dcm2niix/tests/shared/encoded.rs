// SPDX-License-Identifier: Apache-2.0
//! DICOM files with voxels in every form the crate decodes, made from seeded whole numbers: the same
//! files everywhere. `validation/investigations/dcm2niix/made_voxels.py` makes larger sets of the same
//! kind, with a real JPEG encoder; here a lossy image is random coefficients.

use super::made::{Rng, Writer};

/// Bits of a JPEG scan: a zero after each 0xFF.
#[derive(Default)]
struct Bits {
    value: u64,
    count: u32,
    out: Vec<u8>,
}

impl Bits {
    fn put(&mut self, value: u32, n: u32) {
        self.value = self.value << n | u64::from(value);
        self.count += n;
        while self.count >= 8 {
            self.count -= 8;
            let byte = (self.value >> self.count) as u8;
            self.out.push(byte);
            if byte == 255 {
                self.out.push(0);
            }
        }
        self.value &= (1 << self.count) - 1;
    }

    /// A value of `n` bits as JPEG writes it: numbers below 0 one less.
    fn signed(&mut self, v: i32, n: u32) {
        self.put((if v > 0 { v } else { v + (1 << n) - 1 }) as u32, n);
    }

    fn align(&mut self) {
        if self.count > 0 {
            self.put((1 << (8 - self.count)) - 1, 8 - self.count);
        }
    }
}

fn size_of(v: i32) -> u32 {
    32 - v.unsigned_abs().leading_zeros()
}

/// A random prefix code for `values`: a table segment's bytes (counts, values) and each value's code.
struct Code {
    segment: Vec<u8>,
    codes: Vec<(u8, u32, u32)>,
}

impl Code {
    fn new(r: &mut Rng, values: &[u8]) -> Code {
        let mut values = values.to_vec();
        values.sort_unstable();
        values.dedup();
        for i in (1..values.len()).rev() {
            values.swap(i, r.below(i + 1));
        }
        // Leaves of a random tree, one of them left free.
        let mut leaves = vec![1u32, 1];
        while leaves.len() < values.len() + 1 {
            let mut i = r.below(leaves.len());
            if r.chance(50) {
                i = (0..leaves.len()).max_by_key(|&i| leaves[i]).unwrap();
            }
            if leaves[i] >= 16 {
                i = (0..leaves.len()).min_by_key(|&i| leaves[i]).unwrap();
            }
            leaves[i] += 1;
            leaves.push(leaves[i]);
        }
        leaves.sort_unstable();
        let (mut code, mut length) = (0, leaves[0]);
        let mut codes = Vec::new();
        for (&v, &n) in values.iter().zip(&leaves) {
            code <<= n - length;
            length = n;
            codes.push((v, code, n));
            code += 1;
        }
        let mut segment: Vec<u8> = (1..=16)
            .map(|n| codes.iter().filter(|c| c.2 == n).count() as u8)
            .collect();
        segment.extend(&values);
        Code { segment, codes }
    }

    fn put(&self, bits: &mut Bits, value: u8) {
        let &(_, code, n) = self.codes.iter().find(|c| c.0 == value).unwrap();
        bits.put(code, n);
    }
}

fn segment(mark: u8, body: &[u8]) -> Vec<u8> {
    let n = body.len() as u16 + 2;
    [&[255, mark][..], &n.to_be_bytes(), body].concat()
}

/// A lossless JPEG image of planes of `w` by `h` values.
fn lossless(r: &mut Rng, planes: &[Vec<i32>], w: usize, h: usize, precision: u8) -> Vec<u8> {
    let predictor = 1 + r.below(7) as u8;
    let n = planes.len();
    let expected = |p: &[i32], i: usize| {
        let (x, y) = (i % w, i / w);
        match (x, y) {
            (0, 0) => 1 << (precision - 1),
            (_, 0) => p[i - 1],
            (0, _) => p[i - w],
            _ => {
                let (a, b, c) = (p[i - 1], p[i - w], p[i - w - 1]);
                match predictor {
                    1 => a,
                    2 => b,
                    3 => c,
                    4 => a + b - c,
                    5 => a + ((b - c) >> 1),
                    6 => b + ((a - c) >> 1),
                    _ => (a + b) >> 1,
                }
            }
        }
    };
    let difference = |p: &[i32], i: usize| {
        let d = (p[i] - expected(p, i)) & 0xffff;
        if d > 32768 { d - 65536 } else { d }
    };
    let sizes = |p: &Vec<i32>| {
        (0..w * h)
            .map(|i| size_of(difference(p, i)) as u8)
            .collect()
    };
    let mut needed: Vec<Vec<u8>> = planes.iter().map(sizes).collect();
    let shared = n == 1 || r.chance(40);
    if shared {
        needed = vec![needed.concat()];
    }
    for list in &mut needed {
        list.extend((0..3).map(|_| r.below(17) as u8));
    }
    let codes: Vec<Code> = needed.iter().map(|v| Code::new(r, v)).collect();
    let tables: Vec<u8> = (0..codes.len())
        .flat_map(|i| [&[i as u8][..], &codes[i].segment].concat())
        .collect();
    let mut frame = vec![precision];
    frame.extend((h as u16).to_be_bytes());
    frame.extend((w as u16).to_be_bytes());
    frame.push(n as u8);
    frame.extend((0..n).flat_map(|f| [f as u8 + 1, 0x11, 0]));
    let mut scan = vec![n as u8];
    let of = |f: usize| if shared { 0 } else { f };
    scan.extend((0..n).flat_map(|f| [f as u8 + 1, (of(f) as u8) << 4]));
    scan.extend([predictor, 0, 0]);
    let mut bits = Bits::default();
    for i in 0..w * h {
        for (f, p) in planes.iter().enumerate() {
            let d = difference(p, i);
            let size = size_of(d);
            codes[of(f)].put(&mut bits, size as u8);
            if (1..16).contains(&size) {
                bits.signed(d, size);
            }
        }
    }
    bits.align();
    let mut out = vec![0xff, 0xd8];
    out.extend(segment(0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
    out.extend(segment(0xc4, &tables));
    out.extend(segment(0xc3, &frame));
    out.extend(segment(0xda, &scan));
    out.extend(bits.out);
    out.extend([0xff, 0xd9]);
    out
}

/// A lossy JPEG image of random coefficients.
fn lossy(r: &mut Rng, w: usize, h: usize, colours: bool) -> Vec<u8> {
    const RUNS: [u8; 9] = [0x01, 0x02, 0x04, 0x11, 0x13, 0x21, 0x32, 0x71, 0xf0];
    let n = if colours { 3 } else { 1 };
    let first = r.pick(&[[1, 1], [2, 1], [2, 2], [1, 2], [4, 1], [1, 1]]);
    let samples = |f: usize| if f == 0 { first } else { [1, 1] };
    let blocks = if colours {
        [w.div_ceil(8 * first[0]), h.div_ceil(8 * first[1])]
    } else {
        [w.div_ceil(8), h.div_ceil(8)]
    };
    let mut out = vec![0xff, 0xd8];
    let names: [u8; 3] = if colours && r.chance(15) {
        *b"RGB"
    } else {
        [1, 2, 3]
    };
    if r.chance(20) {
        let transform = r.below(2) as u8;
        out.extend(segment(
            0xee,
            &[b"Adobe\0\x64\0\0\0\0", &[transform][..]].concat(),
        ));
    }
    let mut quantisation = vec![0];
    quantisation.extend((0..64).map(|_| 1 + r.below(20) as u8));
    quantisation.push(1);
    quantisation.extend((0..64).map(|_| 1 + r.below(30) as u8));
    out.extend(segment(0xdb, &quantisation));
    let mut frame = vec![8];
    frame.extend((h as u16).to_be_bytes());
    frame.extend((w as u16).to_be_bytes());
    frame.push(n as u8);
    for (f, name) in names[..n].iter().enumerate() {
        let [a, b] = samples(f);
        frame.extend([*name, (a * 16 + b) as u8, f.min(1) as u8]);
    }
    out.extend(segment(0xc0, &frame));
    let dc = Code::new(r, &[0, 1, 2, 3, 4, 5, 6, 7, 8]);
    let ac = Code::new(r, &[&RUNS[..], &[0]].concat());
    let tables = [&[0][..], &dc.segment, &[0x10], &ac.segment].concat();
    out.extend(segment(0xc4, &tables));
    let restart = if r.chance(30) { 1 + r.below(5) } else { 0 };
    if restart > 0 {
        out.extend(segment(0xdd, &(restart as u16).to_be_bytes()));
    }
    let mut scan = vec![n as u8];
    scan.extend((0..n).flat_map(|f| [names[f], 0]));
    scan.extend([0, 63, 0]);
    out.extend(segment(0xda, &scan));
    let mut bits = Bits::default();
    let all = blocks[0] * blocks[1];
    let mut mark = 0;
    for i in 0..all {
        for f in 0..n {
            let [a, b] = if colours { samples(f) } else { [1, 1] };
            for _ in 0..a * b {
                let size = r.below(9) as u32;
                dc.put(&mut bits, size as u8);
                if size > 0 {
                    let low = 1 << (size - 1);
                    let v = low + r.below(low as usize) as i32;
                    bits.signed(if r.chance(50) { v } else { -v }, size);
                }
                let mut at = 0;
                while r.chance(70) {
                    let code = r.pick(&RUNS);
                    if at + usize::from(code >> 4) + 1 > 62 {
                        break;
                    }
                    at += usize::from(code >> 4) + 1;
                    ac.put(&mut bits, code);
                    let size = u32::from(code & 15);
                    if size > 0 {
                        let low = 1 << (size - 1);
                        let v = low + r.below(low as usize) as i32;
                        bits.signed(if r.chance(50) { v } else { -v }, size);
                    }
                }
                ac.put(&mut bits, 0);
            }
        }
        if restart > 0 && (i + 1) % restart == 0 && i + 1 < all {
            bits.align();
            out.append(&mut bits.out);
            out.extend([0xff, 0xd0 + mark]);
            mark = (mark + 1) % 8;
        }
    }
    bits.align();
    out.extend(bits.out);
    out.extend([0xff, 0xd9]);
    out
}

/// PackBits.
fn packed(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let run = data[i..]
            .iter()
            .take(128)
            .take_while(|&&b| b == data[i])
            .count();
        if run > 2 {
            out.extend([(257 - run) as u8, data[i]]);
            i += run;
            continue;
        }
        let n = data[i..].len().min(1 + (i * 7) % 9);
        out.push(n as u8 - 1);
        out.extend(&data[i..i + n]);
        i += n;
    }
    if out.len() % 2 == 1 {
        out.push(0x80);
    }
    out
}

/// DICOM's run lengths of pixels of `weight` bytes, most significant byte first.
fn run_lengths(pixels: &[u8], weight: usize) -> Vec<u8> {
    let mut head = vec![weight as u32];
    let mut body = Vec::new();
    for k in 0..weight {
        head.push(64 + body.len() as u32);
        let segment: Vec<u8> = pixels.iter().skip(k).step_by(weight).copied().collect();
        body.extend(packed(&segment));
    }
    head.resize(16, 0);
    let mut out: Vec<u8> = head.iter().flat_map(|v| v.to_le_bytes()).collect();
    out.extend(body);
    out
}

/// Philips' and Elscint's run lengths of 16-bit values.
fn philips(values: &[i32]) -> Vec<u8> {
    let mut plain = Vec::new();
    let mut before = 0;
    for &v in values {
        let d = v - before;
        if (-128..128).contains(&d) && d as u8 != 0x5a {
            plain.push(d as u8);
        } else {
            plain.push(0x5a);
            plain.extend((v as u16).to_le_bytes());
        }
        before = v;
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < plain.len() {
        let run = plain[i..]
            .iter()
            .take(256)
            .take_while(|&&b| b == plain[i])
            .count();
        if run > 3 || plain[i] == 0xa5 {
            out.extend([0xa5, (run - 1) as u8, plain[i]]);
            i += run;
        } else {
            out.push(plain[i]);
            i += 1;
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Plain,
    Runs,
    Philips,
    Lossless,
    Lossy,
}

const DIRECTIONS: [&str; 6] = [
    "1\\0\\0\\0\\1\\0",
    "0\\1\\0\\0\\0\\-1",
    "1\\0\\0\\0\\0\\-1",
    "-1\\0\\0\\0\\-1\\0",
    "0.96875\\0.248\\0\\-0.248\\0.96875\\0",
    "0.036\\0.998\\-0.048\\-0.012\\-0.0477\\-0.9988",
];

/// File `i`.
pub fn file(i: usize) -> Vec<u8> {
    let mut r = Rng(0x766f_7865_6c73 + i as u64);
    let r = &mut r;
    use Form::*;
    let form = [
        Plain, Lossless, Plain, Runs, Lossy, Plain, Lossless, Philips,
    ][i % 8];
    let bits = match form {
        Plain => r.pick(&[1, 8, 12, 16, 16, 32, 33, 64]),
        Runs => r.pick(&[8, 16, 32]),
        Lossless => r.pick(&[8, 16, 16]),
        Philips => 16,
        Lossy => 8,
    };
    let floating = bits > 32;
    let bits = if bits == 33 { 32 } else { bits };
    let colours = bits == 8 && r.chance(60);
    let samples = if colours { 3 } else { 1 };
    let (big, explicit) = if form == Plain {
        r.pick(&[(false, true), (false, true), (false, false), (true, true)])
    } else {
        (false, true)
    };
    let t = Writer { big, explicit };
    let maker = r.pick(&[
        "SIEMENS",
        "Philips",
        "UIH",
        "GE MEDICAL SYSTEMS",
        "Canon",
        "X",
    ]);
    let (mut w, mut h) = (2 + r.below(18), 2 + r.below(18));
    let (mut frames, mut tiles) = (1, 0);
    if r.chance(30) && form != Philips {
        frames = 2 + r.below(5);
    } else if bits == 16 && ["SIEMENS", "UIH"].contains(&maker) && r.chance(70) {
        tiles = 2 + r.below(8);
        let across = (1..).find(|n| n * n >= tiles).unwrap();
        let down = if maker == "UIH" {
            tiles.div_ceil(across)
        } else {
            across
        };
        (w, h) = (across * (1 + r.below(5)), down * (1 + r.below(5)));
    }
    let stored = match bits {
        16 => r.pick(&[12u16, 16, 16]),
        n => n as u16,
    };
    let signed = (stored == 16 && r.chance(50)) || (bits == 32 && !floating);
    let least = if signed {
        -(1 << (stored.min(17) - 1))
    } else {
        0
    };
    let range = 1u64 << stored.min(17);
    let planar = colours && r.chance(40);
    // The values: a ramp, a little noise.
    let mut frame = |z: usize| -> Vec<Vec<i32>> {
        let slope = [1 + r.below(9), 1 + r.below(9), r.below(99)];
        let noise = r.pick(&[1, 1, 3, range as usize]);
        (0..samples)
            .map(|c| {
                (0..w * h)
                    .map(|i| {
                        let ramp = i % w * slope[0] + i / w * slope[1] + (z + c) * slope[2];
                        let v = (ramp * range as usize / 256 + r.below(noise)) as u64 % range;
                        least + v as i32
                    })
                    .collect()
            })
            .collect()
    };
    let pictures: Vec<Vec<Vec<i32>>> = (0..frames).map(&mut frame).collect();
    let little = |v: i32| -> Vec<u8> {
        match (bits, floating) {
            (8, _) => vec![v as u8],
            (16, _) => (v as u16).to_le_bytes().to_vec(),
            (32, false) => v.to_le_bytes().to_vec(),
            (32, true) => (v as f32 * 0.25).to_le_bytes().to_vec(),
            _ => (f64::from(v) * 0.25).to_le_bytes().to_vec(),
        }
    };
    let bytes = |v: i32| {
        let mut b = little(v);
        if big {
            b.reverse();
        }
        b
    };
    let triplets = |p: &[Vec<i32>], one: &dyn Fn(i32) -> Vec<u8>| -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| p.iter().flat_map(|c| one(c[i])).collect::<Vec<_>>())
            .collect()
    };
    let mut pieces: Vec<Vec<u8>> = Vec::new();
    for p in &pictures {
        pieces.push(match form {
            Plain if bits == 1 || bits == 12 => Vec::new(),
            Plain if planar => p.iter().flatten().flat_map(|&v| bytes(v)).collect(),
            Plain => triplets(p, &bytes),
            Runs if colours => run_lengths(&triplets(p, &little), 3),
            Runs => {
                let highest_first = |v: i32| little(v).into_iter().rev().collect();
                run_lengths(&triplets(p, &highest_first), bits as usize / 8)
            }
            Philips => philips(&p[0]),
            Lossless => {
                let unsigned: Vec<Vec<i32>> = p
                    .iter()
                    .map(|c| c.iter().map(|v| v & 0xffff).collect())
                    .collect();
                lossless(r, &unsigned, w, h, if bits == 8 { 8 } else { stored as u8 })
            }
            Lossy => lossy(r, w, h, colours),
        });
    }
    let mut voxels = pieces.concat();
    let all: Vec<i32> = pictures.iter().flat_map(|p| p[0].clone()).collect();
    if bits == 1 {
        voxels = all
            .chunks(8)
            .map(|c| c.iter().rev().fold(0, |b, v| b << 1 | (*v & 1) as u8))
            .collect();
    } else if bits == 12 {
        for pair in all.chunks(2) {
            let (a, b) = (pair[0], pair.get(1).copied().unwrap_or(0));
            voxels.extend([a as u8, (a >> 8 | (b & 15) << 4) as u8, (b >> 4) as u8]);
        }
    }
    let mut body = Vec::new();
    let mut put = |group: u16, element: u16, vr: &[u8; 2], value: &[u8]| {
        let tag = u32::from(group) | u32::from(element) << 16;
        body.extend(t.element(tag, vr, value));
    };
    let short = |v: usize| t.shorts(&[v as u16]);
    put(
        0x0008,
        0x0008,
        b"CS",
        if tiles > 0 {
            b"ORIGINAL\\PRIMARY\\M\\ND\\MOSAIC"
        } else {
            b"ORIGINAL\\PRIMARY\\M\\ND"
        },
    );
    put(0x0008, 0x0032, b"TM", b"101530.25");
    put(0x0008, 0x0060, b"CS", r.pick(&[&b"MR"[..], b"CT", b"OT"]));
    put(0x0008, 0x0070, b"LO", maker.as_bytes());
    put(
        0x0018,
        0x0050,
        b"DS",
        r.pick(&[&b"3"[..], b"2.5", b"0.9375"]),
    );
    put(0x0018, 0x0080, b"DS", r.pick(&[&b"2000"[..], b"8.6"]));
    put(0x0018, 0x0081, b"DS", r.pick(&[&b"30"[..], b"2.98"]));
    if tiles > 0 && maker == "SIEMENS" {
        put(0x0019, 0x0010, b"LO", b"SIEMENS MR HEADER");
        put(0x0019, 0x100a, b"US", &short(tiles));
    }
    put(0x0020, 0x0011, b"IS", b"7");
    put(0x0020, 0x0013, b"IS", b"1");
    if r.chance(90) {
        let place = format!("{}.5\\{}.25\\{}", r.below(200), r.below(90), r.below(99));
        put(0x0020, 0x0032, b"DS", place.as_bytes());
    }
    if r.chance(90) {
        put(0x0020, 0x0037, b"DS", r.pick(&DIRECTIONS).as_bytes());
    }
    if r.chance(20) {
        put(0x0020, 0x4000, b"LT", b"a comment longer than its room");
    }
    put(0x0028, 0x0002, b"US", &short(samples));
    let photometric = match (colours, form) {
        (false, _) => "MONOCHROME2",
        (_, Lossy) => "YBR_FULL_422",
        _ => r.pick(&["RGB", "RGB", "YBR_FULL"]),
    };
    put(0x0028, 0x0004, b"CS", photometric.as_bytes());
    if colours {
        put(0x0028, 0x0006, b"US", &short(usize::from(planar)));
    }
    if frames > 1 {
        put(0x0028, 0x0008, b"IS", frames.to_string().as_bytes());
    }
    put(0x0028, 0x0010, b"US", &short(h));
    put(0x0028, 0x0011, b"US", &short(w));
    put(0x0028, 0x0030, b"DS", b"2.25\\2.5");
    put(0x0028, 0x0100, b"US", &short(bits as usize));
    put(0x0028, 0x0101, b"US", &short(usize::from(stored)));
    let high = if bits == 1 {
        0
    } else {
        usize::from(stored) - 1
    };
    put(0x0028, 0x0102, b"US", &short(high));
    put(0x0028, 0x0103, b"US", &short(usize::from(signed)));
    put(
        0x0028,
        0x1052,
        b"DS",
        r.pick(&[&b"0"[..], b"-1024", b"3.5"]),
    );
    put(0x0028, 0x1053, b"DS", r.pick(&[&b"1"[..], b"0.37", b"2"]));
    if tiles > 0 && maker == "UIH" {
        put(0x0065, 0x0010, b"LO", b"Image Private Header");
        put(0x0065, 0x1050, b"DS", tiles.to_string().as_bytes());
    }
    if form == Philips {
        put(0x07a1, 0x0010, b"LO", b"ELSCINT1");
        // Its length is the compressed one, so no blank may be added.
        let mut piece = pieces[0].clone();
        if piece.len() % 2 == 1 {
            let last = piece.pop().unwrap_or(0);
            piece.extend([0xa5, 0, last, 0][..].iter().take(3));
        }
        put(0x07a1, 0x100a, b"OB", &piece);
    }
    if frames > 1 && r.chance(80) {
        let mut order: Vec<usize> = (0..frames).collect();
        for k in (1..frames).rev() {
            order.swap(k, r.below(k + 1));
        }
        let items: Vec<Vec<u8>> = order.iter().map(|&z| frame_item(r, &t, z)).collect();
        body.extend(t.sequence(r, 0x9230_5200, &items));
    }
    match form {
        Plain => {
            let vr = if bits == 32 && floating {
                8
            } else if bits == 64 {
                9
            } else {
                0x10
            };
            body.extend(t.element(0x7fe0 | vr << 16, b"OW", &voxels));
        }
        Philips => {}
        _ => {
            body.extend(b"\xe0\x7f\x10\x00OB\0\0\xff\xff\xff\xff");
            body.extend(b"\xfe\xff\x00\xe0\0\0\0\0");
            for mut p in pieces {
                if p.len() % 2 == 1 {
                    p.push(0);
                }
                body.extend(b"\xfe\xff\x00\xe0");
                body.extend((p.len() as u32).to_le_bytes());
                body.extend(p);
            }
            body.extend(b"\xfe\xff\xdd\xe0\0\0\0\0");
        }
    }
    let syntax = match form {
        Plain => match (big, explicit) {
            (true, _) => "1.2.840.10008.1.2.2",
            (_, true) => "1.2.840.10008.1.2.1",
            _ => "1.2.840.10008.1.2",
        },
        Runs => "1.2.840.10008.1.2.5",
        Philips => "1.3.46.670589.33.1.4.1",
        Lossless => "1.2.840.10008.1.2.4.70",
        Lossy => "1.2.840.10008.1.2.4.50",
    };
    let meta = Writer {
        big: false,
        explicit: true,
    };
    let mut head = meta.element(0x0003_0002, b"UI", format!("1.2.{i}").as_bytes());
    head.extend(meta.element(0x0010_0002, b"UI", syntax.as_bytes()));
    let length = meta.element(0x0000_0002, b"UL", &(head.len() as u32).to_le_bytes());
    [&[0; 128][..], b"DICM", &length, &head, &body].concat()
}

/// A frame's place, its index and its own scale.
fn frame_item(r: &mut Rng, t: &Writer, z: usize) -> Vec<u8> {
    let long = |v: &[u32]| -> Vec<u8> {
        let one = |x: &u32| {
            if t.big {
                x.to_be_bytes()
            } else {
                x.to_le_bytes()
            }
        };
        v.iter().flat_map(one).collect()
    };
    let z = z as u32;
    let mut inner = t.element(0x9057_0020, b"UL", &long(&[z + 1]));
    inner.extend(t.element(0x9157_0020, b"UL", &long(&[1, z + 1])));
    let mut item = t.sequence(r, 0x9111_0020, &[inner]);
    let place = format!("-10.5\\20\\{}.5", 3 * z);
    let place = t.element(0x0032_0020, b"DS", place.as_bytes());
    item.extend(t.sequence(r, 0x9113_0020, &[place]));
    let mut scale = t.element(0x1052_0028, b"DS", format!("{}.5", r.below(9)).as_bytes());
    scale.extend(t.element(
        0x1053_0028,
        b"DS",
        format!("0.{}", 1 + r.below(99)).as_bytes(),
    ));
    item.extend(t.sequence(r, 0x9145_0028, &[scale]));
    item
}
