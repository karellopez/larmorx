// SPDX-License-Identifier: Apache-2.0 AND BSD-2-Clause
//! A tile of JPEG 2000: its resolutions, bands, precincts and code-blocks (ISO/IEC 15444-1, annex B), the packets that bring
//! their data in one of five orders, and the way back to the samples (OpenJPEG's `pi.c`, `t2.c`, `tcd.c`).

use rayon::prelude::*;

use super::codestream::{Codestream, Coding, Progression, Tile};
use super::{Result, block, fail, wavelet};

/// A tag tree (B.10.2) being read: the nodes level by level, the leaves first, each a value and the lower bound known so far.
struct Tree {
    levels: Vec<(usize, Vec<(u32, u32)>)>,
}

impl Tree {
    fn new(w: usize, h: usize) -> Self {
        let mut levels = Vec::new();
        let (mut w, mut h) = (w, h);
        loop {
            levels.push((w, vec![(u32::MAX, 0); w * h]));
            if w * h <= 1 {
                return Tree { levels };
            }
            (w, h) = (w.div_ceil(2), h.div_ceil(2));
        }
    }

    /// Whether the leaf's value is below `threshold`.
    fn read(&mut self, bits: &mut Bits<'_>, x: usize, y: usize, threshold: u32) -> bool {
        let mut low = 0;
        for (level, (w, nodes)) in self.levels.iter_mut().enumerate().rev() {
            let (value, known) = &mut nodes[(y >> level) * *w + (x >> level)];
            low = low.max(*known);
            while low < threshold && low < *value {
                if bits.one() {
                    *value = low;
                } else {
                    low += 1;
                }
            }
            *known = low;
            if level == 0 {
                return *value < threshold;
            }
        }
        false
    }
}

/// The bits of a packet header: after a byte `0xff` comes one of seven bits (B.10.1); past the end, zeros.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    byte: u8,
    left: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Bits {
            data,
            at: 0,
            byte: 0,
            left: 0,
        }
    }

    fn next(&mut self) -> bool {
        self.left = if self.byte == 0xff { 7 } else { 8 };
        let b = self.data.get(self.at);
        self.byte = b.copied().unwrap_or(0);
        self.at += usize::from(b.is_some());
        b.is_some()
    }

    fn one(&mut self) -> bool {
        if self.left == 0 {
            self.next();
        }
        self.left -= 1;
        self.byte >> self.left & 1 == 1
    }

    fn many(&mut self, n: u32) -> u32 {
        (0..n).fold(0, |v, _| v << 1 | u32::from(self.one()))
    }

    /// The bytes read, to the next whole one; nothing when the stuffed byte after a last `0xff` is missing.
    fn bytes(mut self) -> Option<usize> {
        if self.byte == 0xff && !self.next() {
            return None;
        }
        Some(self.at)
    }

    /// Table B.4: the number of coding passes.
    fn passes(&mut self) -> u32 {
        if !self.one() {
            return 1;
        }
        if !self.one() {
            return 2;
        }
        match self.many(2) {
            3 => match self.many(5) {
                31 => 37 + self.many(7),
                n => 6 + n,
            },
            n => 3 + n,
        }
    }
}

/// A run of passes with a codeword of its own.
#[derive(Clone, Copy, Default)]
struct Segment {
    passes: u32,
    room: u32,
    bytes: usize,
}

/// A code-block: its place in its band, and what the packets have brought.
struct Block {
    x: [i64; 2],
    y: [i64; 2],
    planes: u32,
    length: u32,
    segments: Vec<Segment>,
    data: Vec<std::ops::Range<usize>>,
}

struct Precinct {
    across: usize,
    blocks: Vec<Block>,
    included: Tree,
    empty: Tree,
}

struct Band {
    x: [i64; 2],
    y: [i64; 2],
    /// 0 LL, 1 HL, 2 LH, 3 HH.
    kind: u8,
    planes: u32,
    step: f32,
    precincts: Vec<Precinct>,
    /// A precinct of the resolution has no code-block here.
    vacant: bool,
}

impl Band {
    fn is_empty(&self) -> bool {
        self.x[0] >= self.x[1] || self.y[0] >= self.y[1]
    }
}

struct Resolution {
    x: [i64; 2],
    y: [i64; 2],
    /// The precincts across and down, and the exponents of their size.
    count: [usize; 2],
    size: [u32; 2],
    bands: Vec<Band>,
}

/// A component of the tile.
struct Component {
    x: [i64; 2],
    y: [i64; 2],
    step: [i64; 2],
    resolutions: Vec<Resolution>,
}

fn ceil(a: i64, b: i64) -> i64 {
    a.div_euclid(b) + i64::from(a.rem_euclid(b) != 0)
}

fn ceil2(a: i64, n: u32) -> i64 {
    (a + (1i64 << n) - 1) >> n
}

/// The next multiple of `2^n` after a whole number of them.
fn cut(from: i64, to: i64, n: u32) -> impl Iterator<Item = [i64; 2]> {
    (from >> n..ceil2(to, n)).map(move |k| [k << n, (k + 1) << n])
}

impl Component {
    /// `opj_tcd_init_tile` for one component.
    fn new(x: [i64; 2], y: [i64; 2], step: [i64; 2], bits: u32, c: &Coding) -> Self {
        let at = |v: [i64; 2], n: u32| [ceil2(v[0], n), ceil2(v[1], n)];
        let resolutions = (0..=c.levels)
            .map(|r| {
                let down = (c.levels - r) as u32;
                let (rx, ry) = (at(x, down), at(y, down));
                let size = c.precincts[r];
                let span = |v: [i64; 2], n: u32| {
                    if v[0] < v[1] {
                        (ceil2(v[1], n) - (v[0] >> n)) as usize
                    } else {
                        0
                    }
                };
                let count = [span(rx, size[0]), span(ry, size[1])];
                let kinds: &[u8] = if r == 0 { &[0] } else { &[1, 2, 3] };
                let bands = kinds
                    .iter()
                    .map(|&kind| {
                        let half = |v: [i64; 2], high: bool| {
                            if kind == 0 {
                                return at(v, down);
                            }
                            let offset = if high { 1i64 << down } else { 0 };
                            [
                                ceil2(v[0] - offset, down + 1),
                                ceil2(v[1] - offset, down + 1),
                            ]
                        };
                        let (bx, by) = (half(x, kind & 1 != 0), half(y, kind & 2 != 0));
                        let index = if r == 0 {
                            0
                        } else {
                            3 * (r - 1) + usize::from(kind)
                        };
                        let (exponent, mantissa) = c.steps[index];
                        let gain = match (c.reversible, kind) {
                            (false, _) | (_, 0) => 0,
                            (_, 3) => 2,
                            _ => 1,
                        };
                        let power = bits as i32 + gain - exponent as i32;
                        let step =
                            ((1.0 + f64::from(mantissa) / 2048.0) * 2f64.powi(power)) as f32 * 0.5;
                        // A precinct of the resolution is half as wide and high in its bands.
                        let half = u32::from(r > 0);
                        let within = [size[0].saturating_sub(half), size[1].saturating_sub(half)];
                        let mut band = Band {
                            x: bx,
                            y: by,
                            kind,
                            planes: (exponent + c.guard).saturating_sub(1),
                            step,
                            precincts: Vec::new(),
                            vacant: false,
                        };
                        let first = [rx[0] >> size[0], ry[0] >> size[1]];
                        let part = |v: [i64; 2], k: i64, n: u32| {
                            [(k << n).max(v[0]), ((k + 1) << n).min(v[1])]
                        };
                        let places = (0..(count[0] * count[1]) as i64).map(|k| {
                            let (i, j) = (k % count[0] as i64, k / count[0] as i64);
                            let px = part(bx, first[0] + i, within[0]);
                            (px, part(by, first[1] + j, within[1]))
                        });
                        let blocks = |v: [i64; 2], a: usize| {
                            let n = c.block[a].min(within[a]);
                            ceil2(v[1], n) - (v[0] >> n)
                        };
                        band.vacant = places
                            .clone()
                            .any(|(px, py)| blocks(px, 0) * blocks(py, 1) <= 0);
                        if !band.is_empty() {
                            band.precincts = places
                                .map(|(px, py)| Precinct::new(px, py, c.block, within))
                                .collect();
                        }
                        band
                    })
                    .collect();
                Resolution {
                    x: rx,
                    y: ry,
                    count,
                    size,
                    bands,
                }
            })
            .collect();
        Component {
            x,
            y,
            step,
            resolutions,
        }
    }
}

impl Precinct {
    fn new(x: [i64; 2], y: [i64; 2], block: [u32; 2], within: [u32; 2]) -> Self {
        let size = [block[0].min(within[0]), block[1].min(within[1])];
        let mut blocks = Vec::new();
        let (mut across, mut down) = (0, 0);
        if x[0] < x[1] && y[0] < y[1] {
            across = cut(x[0], x[1], size[0]).count();
            for by in cut(y[0], y[1], size[1]) {
                down += 1;
                for bx in cut(x[0], x[1], size[0]) {
                    blocks.push(Block {
                        x: [bx[0].max(x[0]), bx[1].min(x[1])],
                        y: [by[0].max(y[0]), by[1].min(y[1])],
                        planes: 0,
                        length: 3,
                        segments: Vec::new(),
                        data: Vec::new(),
                    });
                }
            }
        }
        Precinct {
            across,
            blocks,
            included: Tree::new(across, down),
            empty: Tree::new(across, down),
        }
    }
}

/// `opj_t2_init_seg`: the passes the next segment has room for.
fn room(style: u8, last: Option<&Segment>) -> u32 {
    if style & block::TERMINATE != 0 {
        1
    } else if style & block::BYPASS != 0 {
        match last {
            None => 10,
            Some(s) if s.room == 1 || s.room == 10 => 2,
            Some(_) => 1,
        }
    } else {
        109
    }
}

/// The tile's data and how far they are read.
struct Source<'a> {
    data: &'a [u8],
    at: usize,
    headers: Option<&'a [u8]>,
}

/// `opj_t2_decode_packet`: one layer of a precinct in every band of a resolution.
fn packet(
    source: &mut Source<'_>,
    tile: &Tile,
    style: u8,
    bands: &mut [Band],
    precinct: usize,
    layer: usize,
) -> Result<()> {
    let marker = |b: &[u8], v: u8| b.starts_with(&[0xff, v]);
    if tile.starts && source.data.len() - source.at >= 6 && marker(&source.data[source.at..], 0x91)
    {
        source.at += 6;
    }
    let header = source.headers.unwrap_or(&source.data[source.at..]);
    let mut bits = Bits::new(header);
    let mut brought: Vec<(usize, usize, usize, u32)> = Vec::new();
    if bits.one() {
        for (b, band) in bands.iter_mut().enumerate() {
            let planes = band.planes;
            let Some(p) = band.precincts.get_mut(precinct) else {
                continue;
            };
            for k in 0..p.blocks.len() {
                let (x, y) = (k % p.across, k / p.across);
                let own = &mut p.blocks[k];
                let known = !own.segments.is_empty();
                let included = if known {
                    bits.one()
                } else {
                    p.included.read(&mut bits, x, y, layer as u32 + 1)
                };
                if !included {
                    continue;
                }
                if !known {
                    let mut i = 1;
                    while !p.empty.read(&mut bits, x, y, i) {
                        i += 1;
                        if i > planes + 1 {
                            return fail("a code-block of fewer bit planes than none");
                        }
                    }
                    own.planes = planes + 1 - i;
                    own.length = 3;
                }
                let mut passes = bits.passes();
                while bits.one() {
                    own.length += 1;
                }
                while passes > 0 {
                    if own.segments.last().is_none_or(|s| s.passes == s.room) {
                        let room = room(style, own.segments.last());
                        own.segments.push(Segment {
                            room,
                            ..Default::default()
                        });
                    }
                    let index = own.segments.len() - 1;
                    let s = &mut own.segments[index];
                    let n = passes.min(s.room - s.passes);
                    let width = own.length + n.ilog2();
                    if width > 32 {
                        return fail(format!(
                            "Invalid bit number {width} in opj_t2_read_packet_header()"
                        ));
                    }
                    s.passes += n;
                    passes -= n;
                    brought.push((b, k, index, bits.many(width)));
                }
            }
        }
    }
    let Some(mut used) = bits.bytes() else {
        return fail("a packet header without its end");
    };
    if tile.ends && header.get(used..).is_some_and(|b| marker(b, 0x92)) {
        used += 2;
    }
    match &mut source.headers {
        Some(h) => *h = &h[used..],
        None => source.at += used,
    }
    for (b, k, segment, bytes) in brought {
        let bytes = bytes as usize;
        let end = source
            .at
            .checked_add(bytes)
            .filter(|e| *e <= source.data.len());
        let Some(end) = end else {
            return fail(format!("read: segment too long ({bytes})"));
        };
        let own = &mut bands[b].precincts[precinct].blocks[k];
        own.segments[segment].bytes += bytes;
        own.data.push(source.at..end);
        source.at = end;
    }
    Ok(())
}

/// The packets of one progression in their order (B.12): layer, resolution, component, precinct.
fn order(
    p: &Progression,
    components: &[Component],
    x: [i64; 2],
    y: [i64; 2],
    give: &mut dyn FnMut([usize; 4]) -> Result<()>,
) -> Result<()> {
    let [c0, c1] = [p.components[0], p.components[1].min(components.len())];
    let most = components
        .iter()
        .map(|c| c.resolutions.len())
        .max()
        .unwrap_or(0);
    let [r0, r1] = [p.resolutions[0], p.resolutions[1].min(most)];
    let all = |c: usize, r: usize| {
        components[c]
            .resolutions
            .get(r)
            .map_or(0, |r| r.count[0] * r.count[1])
    };
    if p.order == 0 {
        for l in 0..p.layers {
            for r in r0..r1 {
                for c in c0..c1 {
                    for k in 0..all(c, r) {
                        give([l, r, c, k])?;
                    }
                }
            }
        }
        return Ok(());
    }
    if p.order == 1 {
        for r in r0..r1 {
            for l in 0..p.layers {
                for c in c0..c1 {
                    for k in 0..all(c, r) {
                        give([l, r, c, k])?;
                    }
                }
            }
        }
        return Ok(());
    }
    // By position: where a precinct starts on the reference grid.
    let place = |c: usize, r: usize, px: i64, py: i64| -> Option<usize> {
        let own = &components[c];
        let res = own.resolutions.get(r)?;
        let level = (own.resolutions.len() - 1 - r) as u32;
        if res.count.contains(&0) {
            return None;
        }
        let along = |at: i64, from: i64, step: i64, axis: usize| {
            let size = res.size[axis];
            let start = [res.x[0], res.y[0]][axis];
            let begins = at % (step << (size + level)) == 0
                || (at == from && (start << level) % (1i64 << (size + level)) != 0);
            begins.then(|| (ceil(at, step << level) >> size) - (start >> size))
        };
        let j = along(py, y[0], own.step[1], 1)?;
        let i = along(px, x[0], own.step[0], 0)?;
        Some((i + j * res.count[0] as i64) as usize)
    };
    let grid = |from: usize, to: usize| {
        let mut step = [i64::MAX; 2];
        for c in &components[from..to] {
            for (r, res) in c.resolutions.iter().enumerate() {
                let level = (c.resolutions.len() - 1 - r) as u32;
                for (a, step) in step.iter_mut().enumerate() {
                    *step = (*step).min(c.step[a] << (res.size[a] + level).min(40));
                }
            }
        }
        step
    };
    let steps = |from: i64, to: i64, step: i64| {
        std::iter::successors(Some(from), move |v| Some(v - v % step + step))
            .take_while(move |v| *v < to)
    };
    let mut layers = |r: usize, c: usize, px: i64, py: i64| -> Result<()> {
        match place(c, r, px, py) {
            Some(k) => (0..p.layers).try_for_each(|l| give([l, r, c, k])),
            None => Ok(()),
        }
    };
    if c0 >= c1 {
        return Ok(());
    }
    match p.order {
        2 => {
            let [dx, dy] = grid(0, components.len());
            for r in r0..r1 {
                for py in steps(y[0], y[1], dy) {
                    for px in steps(x[0], x[1], dx) {
                        for c in c0..c1 {
                            layers(r, c, px, py)?;
                        }
                    }
                }
            }
        }
        3 => {
            let [dx, dy] = grid(0, components.len());
            for py in steps(y[0], y[1], dy) {
                for px in steps(x[0], x[1], dx) {
                    for c in c0..c1 {
                        for r in r0..r1 {
                            layers(r, c, px, py)?;
                        }
                    }
                }
            }
        }
        4 => {
            for c in c0..c1 {
                let [dx, dy] = grid(c, c + 1);
                for py in steps(y[0], y[1], dy) {
                    for px in steps(x[0], x[1], dx) {
                        for r in r0..r1 {
                            layers(r, c, px, py)?;
                        }
                    }
                }
            }
        }
        _ => return fail("an unknown progression order"),
    }
    Ok(())
}

/// The coefficients of a component, whole or real.
enum Plane {
    Whole(Vec<i32>),
    Real(Vec<f32>),
}

/// The decoded samples of a tile's component, and where they lie in the component.
pub(super) struct Samples {
    pub x: [i64; 2],
    pub y: [i64; 2],
    pub values: Vec<i32>,
    /// A precinct has no code-block.
    pub vacant: bool,
}

/// Decodes the tile `index`.
pub(super) fn decode(stream: &Codestream, index: usize) -> Result<Vec<Samples>> {
    let size = &stream.size;
    let across = stream.grid()[0];
    let (i, j) = ((index % across) as u64, (index / across) as u64);
    let tile = &stream.tiles[index];
    let side = |k: u64, a: usize, e: [u32; 2]| {
        let at = |k: u64| u64::from(size.origin[a]) + k * u64::from(size.tile[a]);
        [
            at(k).max(u64::from(e[0])) as i64,
            at(k + 1).min(u64::from(e[1])) as i64,
        ]
    };
    let (x, y) = (side(i, 0, size.x), side(j, 1, size.y));
    let mut components: Vec<Component> = size
        .components
        .iter()
        .zip(&tile.coding)
        .map(|(p, c)| {
            let step = [i64::from(p.dx), i64::from(p.dy)];
            let of = |v: [i64; 2], d: i64| [ceil(v[0], d), ceil(v[1], d)];
            Component::new(of(x, step[0]), of(y, step[1]), step, p.bits, c)
        })
        .collect();

    // Tier 2: the packets.
    let mut source = Source {
        data: &tile.data,
        at: 0,
        headers: tile.headers.as_deref(),
    };
    let whole = [Progression {
        resolutions: [0, usize::MAX],
        components: [0, usize::MAX],
        layers: tile.layers,
        order: tile.order,
    }];
    let progressions = if tile.progressions.is_empty() {
        &whole[..]
    } else {
        &tile.progressions
    };
    let mut done = std::collections::HashSet::new();
    let shape: Vec<Component> = components
        .iter()
        .map(|c| Component {
            resolutions: c
                .resolutions
                .iter()
                .map(|r| Resolution {
                    bands: Vec::new(),
                    ..*r
                })
                .collect(),
            ..*c
        })
        .collect();
    for p in progressions {
        order(p, &shape, x, y, &mut |[l, r, c, k]| {
            // A packet is given once, whichever progressions name it.
            if progressions.len() > 1 && !done.insert([l, r, c, k]) {
                return Ok(());
            }
            let bands = &mut components[c].resolutions[r].bands;
            packet(&mut source, tile, tile.coding[c].style, bands, k, l)
        })?;
    }

    // Tier 1: the code-blocks; then each component's wavelet.
    let mut planes: Vec<Plane> = components
        .iter()
        .zip(&tile.coding)
        .map(|(own, coding)| component(own, coding, &tile.data))
        .collect::<Result<_>>()?;

    if tile.transformed && planes.len() >= 3 {
        let same =
            |k: usize| components[k].x == components[0].x && components[k].y == components[0].y;
        if !(same(1) && same(2)) {
            return fail("Tiles don't all have the same dimension. Skip the MCT step.");
        }
        let (first, rest) = planes.split_at_mut(1);
        let (second, third) = rest.split_at_mut(1);
        match (&mut first[0], &mut second[0], &mut third[0]) {
            (Plane::Whole(a), Plane::Whole(b), Plane::Whole(c)) => {
                for ((a, b), c) in a.iter_mut().zip(b).zip(c) {
                    let g = a.wrapping_sub(b.wrapping_add(*c) >> 2);
                    (*a, *b, *c) = (c.wrapping_add(g), g, b.wrapping_add(g));
                }
            }
            (Plane::Real(a), Plane::Real(b), Plane::Real(c)) => {
                for ((a, b), c) in a.iter_mut().zip(b).zip(c) {
                    let (y, u, v) = (*a, *b, *c);
                    *a = y + v * 1.402;
                    *b = y - u * 0.34413 - v * 0.71414;
                    *c = y + u * 1.772;
                }
            }
            _ => return fail("a colour transformation of components coded in two ways"),
        }
    }

    Ok(components
        .iter()
        .zip(planes)
        .zip(&size.components)
        .map(|((own, plane), p)| {
            let (low, high) = if p.signed {
                (-(1i64 << (p.bits - 1)), (1i64 << (p.bits - 1)) - 1)
            } else {
                (0, (1i64 << p.bits) - 1)
            };
            let shift = if p.signed { 0 } else { 1i64 << (p.bits - 1) };
            let clamp = |v: i64| (v + shift).clamp(low, high) as i32;
            let values = match plane {
                Plane::Whole(mut v) => {
                    v.iter_mut().for_each(|v| *v = clamp(i64::from(*v)));
                    v
                }
                Plane::Real(v) => v
                    .into_iter()
                    .map(|v| clamp(v.round_ties_even() as i64))
                    .collect(),
            };
            Samples {
                x: own.x,
                y: own.y,
                values,
                vacant: (own.resolutions.iter().flat_map(|r| &r.bands)).any(|b| b.vacant),
            }
        })
        .collect())
}

/// The code-blocks of a component decoded into their places, and the inverse wavelet over all levels.
fn component(own: &Component, coding: &Coding, data: &[u8]) -> Result<Plane> {
    let (w, h) = (
        (own.x[1] - own.x[0]).max(0) as usize,
        (own.y[1] - own.y[0]).max(0) as usize,
    );
    // Every block with its place in the plane: the low band first, along x and y.
    let mut work = Vec::new();
    for (r, res) in own.resolutions.iter().enumerate() {
        let lower = r.checked_sub(1).map(|r| &own.resolutions[r]);
        for band in &res.bands {
            let offset = lower.map_or([0, 0], |l| {
                let high = |on: bool, v: [i64; 2]| if on { v[1] - v[0] } else { 0 };
                [high(band.kind & 1 != 0, l.x), high(band.kind & 2 != 0, l.y)]
            });
            for b in band.precincts.iter().flat_map(|p| &p.blocks) {
                if !b.segments.is_empty() {
                    work.push((band, offset, b));
                }
            }
        }
    }
    let shift = coding.shift;
    let decoded: Vec<(usize, usize, usize, f32, Vec<i32>)> = work
        .par_iter()
        .map(|(band, offset, b)| {
            let planes = shift + b.planes;
            if planes >= 31 {
                return fail(format!(
                    "opj_t1_decode_cblk(): unsupported bpno_plus_one = {planes} >= 31"
                ));
            }
            let bytes: Vec<u8> = b
                .data
                .iter()
                .flat_map(|r| &data[r.clone()])
                .copied()
                .collect();
            let mut at = 0;
            let segments: Vec<(u32, &[u8])> = b
                .segments
                .iter()
                .map(|s| {
                    at += s.bytes;
                    (s.passes, &bytes[at - s.bytes..at])
                })
                .collect();
            let size = ((b.x[1] - b.x[0]) as usize, (b.y[1] - b.y[0]) as usize);
            let mut v = block::decode(size, band.kind, coding.style, planes, b.planes, &segments);
            if shift > 0 {
                for v in &mut v {
                    let size = v.unsigned_abs();
                    if size >> shift != 0 {
                        let size = (size >> shift) as i32;
                        *v = if *v < 0 { -size } else { size };
                    }
                }
            }
            let x = (b.x[0] - band.x[0] + offset[0]) as usize;
            let y = (b.y[0] - band.y[0] + offset[1]) as usize;
            Ok((x, y, size.0, band.step, v))
        })
        .collect::<Result<_>>()?;
    let sizes: Vec<_> = own.resolutions.iter().map(|r| (r.x, r.y)).collect();
    if coding.reversible {
        let mut plane = vec![0i32; w * h];
        for (x, y, across, _, v) in decoded {
            for (j, row) in v.chunks_exact(across).enumerate() {
                for (to, v) in plane[(y + j) * w + x..].iter_mut().zip(row) {
                    *to = v / 2;
                }
            }
        }
        wavelet::inverse(&mut plane, w, &sizes);
        Ok(Plane::Whole(plane))
    } else {
        let mut plane = vec![0f32; w * h];
        for (x, y, across, step, v) in decoded {
            for (j, row) in v.chunks_exact(across).enumerate() {
                for (to, v) in plane[(y + j) * w + x..].iter_mut().zip(row) {
                    *to = *v as f32 * step;
                }
            }
        }
        wavelet::inverse(&mut plane, w, &sizes);
        Ok(Plane::Real(plane))
    }
}
