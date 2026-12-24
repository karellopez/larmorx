// SPDX-License-Identifier: Apache-2.0
//! A side's fill from its seed, the places where it touches itself mended, and the two sides joined
//! (`specs/mri_fill.md` §4.3), on sets of voxels.
//!
//! A fill holds one value, so that it is a set, a bit a voxel ([`Bits`]):
//! - **The sweeps.** A row's free voxels take the fill 64 at a time: a sum carries it along a run of them.
//! - **The holes.** Whether a voxel of 0 is filled depends on how many of its 27 are, and a filled voxel
//!   never takes that away from another: the order does not matter, and after the first look only rows
//!   beside a change are looked at. The 27 are counted for 64 voxels at once, a bit of the count a word.
//! - **The places that touch.** Of a side's voxels only the blocks that are neither empty nor full are
//!   looked at, each a number of eight bits with its answer in a table.
//! - **The sides joined.** Each voxel that both claim keeps the counts of the voxels around it that one
//!   side has: a voxel that is given to a side adds one to its neighbours' counts, and a pass looks only
//!   at the voxels whose counts are large enough.

use larmorx_core::defects::{FS_1291, FS_1296, FS_1297, FS_1300, FS_1301};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::mri::volume::Region;
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::{CRASHED, ON, extents};
use crate::bits::{Bits, along};

/// The value of the background's own fill.
const BACKGROUND: u8 = 255;
/// The most sweeps of a fill.
const SWEEPS: i32 = 1000;

/// A fill: its voxels and the value they hold.
pub(super) struct Fill {
    on: Bits,
    value: u8,
}

/// What a side is filled from.
enum Source<'a> {
    Volume(&'a Mri),
    /// The side's own fill: nothing is left to fill at first.
    Again(&'a Fill),
}

impl Fill {
    /// The box of the voxels above the smallest white matter's value, as `MRIboundingBox` gives it.
    fn region(&self) -> Region {
        let [w, h, d] = self.on.size;
        let mut low = [w - 1, h - 1, d - 1];
        let mut high = [0; 3];
        if i32::from(self.value) > ON {
            for z in 0..d {
                for y in 0..h {
                    if let Some([first, last]) = self.on.columns(y, z) {
                        let ends = [[first, last], [y, y], [z, z]];
                        for (k, [a, b]) in ends.into_iter().enumerate() {
                            (low[k], high[k]) = (low[k].min(a), high[k].max(b));
                        }
                    }
                }
            }
        }
        let [dx, dy, dz] = [0, 1, 2].map(|k| high[k] - low[k] + 1);
        let [x, y, z] = low;
        Region {
            x,
            y,
            z,
            dx,
            dy,
            dz,
        }
    }

    /// A volume of the fill, like another one.
    pub(super) fn volume(&self, p: &mut Process, like: &Mri) -> Result<Mri, Stop> {
        let mut out = p.mri_clone_new(like)?;
        let voxels = out.voxels.as_deref_mut().ok_or(CRASHED)?;
        self.on.places().for_each(|k| voxels[k] = self.value);
        Ok(out)
    }

    /// The voxels whose value is below white matter's smallest: the source of the background's fill, and
    /// of the last one.
    fn free(&self) -> Bits {
        match i32::from(self.value) < ON {
            true => Bits::none(self.on.size).others(),
            false => self.on.clone().others(),
        }
    }
}

/// `fill_brain`: the fill spread over free voxels, in sweeps from one corner of the volume and from the
/// other by turns; how many it took.
fn spread(free: &Bits, fill: &mut Bits) -> u64 {
    let ([w, h, d], row) = (fill.size, fill.words_of_row());
    let h = h.max(0) as usize;
    let slice = row * h;
    let free = free.words();
    let fill = fill.words_mut();
    let last = (w - 1) as usize;
    let mut total = 0;
    for sweep in 0..SWEEPS {
        let mut filled = 0;
        if sweep % 2 == 0 {
            // (not into the first slice, row or column, nor into the last slice)
            for z in 1..(d - 1).max(1) as usize {
                for r in z * h + 1..(z + 1) * h {
                    let mut before = 0;
                    for k in 0..row {
                        let at = r * row + k;
                        let here = fill[at];
                        let mut room = free[at] & !here;
                        if k == 0 {
                            room &= !1;
                        }
                        let from = fill[at - slice] | fill[at - row] | here << 1 | before;
                        let new = along(room, from & room);
                        fill[at] = here | new;
                        before = (here | new) >> 63;
                        filled += u64::from(new.count_ones());
                    }
                }
            }
        } else {
            for z in (0..(d - 1).max(0) as usize).rev() {
                for r in (z * h..(z + 1) * h - 1).rev() {
                    let mut after = 0;
                    for k in (0..row).rev() {
                        let at = r * row + k;
                        let here = fill[at];
                        let mut room = free[at] & !here;
                        if k == last / 64 {
                            room &= !(1 << (last % 64));
                        }
                        let from = fill[at + slice] | fill[at + row] | here >> 1 | after;
                        let new = along(room.reverse_bits(), (from & room).reverse_bits());
                        let new = new.reverse_bits();
                        fill[at] = here | new;
                        after = (here | new) << 63;
                        filled += u64::from(new.count_ones());
                    }
                }
            }
        }
        total += filled;
        if filled == 0 {
            break;
        }
    }
    total
}

/// The sum of three bits of 64 voxels, and what is carried.
#[inline(always)]
fn three(a: u64, b: u64, c: u64) -> [u64; 2] {
    let half = a ^ b;
    [half ^ c, a & b | half & c]
}

/// Of 64 voxels those of whose 27 (themselves, their neighbours) at least `least` are in the set.
/// `rows` starts the nine rows, `k` is the word.
#[inline(always)]
fn many(set: &Bits, rows: &[[usize; 3]; 3], k: usize, least: u32) -> u64 {
    // (a count is a bit a word: 1, 2, 4, 8, 16)
    let slices = rows.map(|rows| {
        let lines =
            rows.map(|r| three(set.moved(r, k, -1), set.moved(r, k, 0), set.moved(r, k, 1)));
        let [ones, twos] = three(lines[0][0], lines[1][0], lines[2][0]);
        let [half, fours] = three(lines[0][1], lines[1][1], lines[2][1]);
        let [second, more] = [half ^ twos, half & twos];
        [ones, second, fours ^ more, fours & more]
    });
    let sums = [0, 1, 2, 3].map(|b| three(slices[0][b], slices[1][b], slices[2][b]));
    let mut count = [sums[0][0], 0, 0, 0, 0];
    let mut carry = 0;
    for b in 1..5 {
        let own = if b < 4 { sums[b][0] } else { 0 };
        [count[b], carry] = three(own, sums[b - 1][1], carry);
    }
    let (mut above, mut equal) = (0, u64::MAX);
    for b in (0..5).rev() {
        if least >> b & 1 == 0 {
            above |= equal & count[b];
            equal &= !count[b];
        } else {
            equal &= count[b];
        }
    }
    above | equal
}

/// `fill_holes`: the voxels of 0 with few zeros around take the fill.
fn close_holes(fill: &mut Bits, region: &Region, threshold: i32) {
    if threshold < 1 {
        return;
    }
    let [w, h, d] = fill.size;
    let range = |from: i32, n: i32, end: i32| (from - 10).max(1)..(from + n + 10).min(end - 1);
    let (columns, lines) = (range(region.x, region.dx, w), range(region.y, region.dy, h));
    let row = fill.words_of_row();
    let columns: Vec<u64> = (0..row as i32)
        .map(|k| {
            let within = (0..64).filter(|b| columns.contains(&(64 * k + b)));
            within.fold(0, |w, b| w | 1 << b)
        })
        .collect();
    let least = 27 - threshold as u32;
    let mut look = vec![true; (h * d) as usize];
    let mut again = vec![false; (h * d) as usize];
    loop {
        let mut any = false;
        for z in 1..d - 1 {
            for y in lines.clone() {
                let r = (z * h + y) as usize;
                if !look[r] {
                    continue;
                }
                let rows = [z - 1, z, z + 1].map(|z| [y - 1, y, y + 1].map(|y| fill.row_at(y, z)));
                let mut changed = false;
                for (k, &column) in columns.iter().enumerate() {
                    let empty = !fill.words()[rows[1][1] + k] & column;
                    if empty == 0 {
                        continue;
                    }
                    let new = empty & many(fill, &rows, k, least);
                    changed |= new != 0;
                    fill.words_mut()[rows[1][1] + k] |= new;
                }
                if changed {
                    any = true;
                    for z in z - 1..=z + 1 {
                        let from = (z * h + y - 1) as usize;
                        again[from..from + 3].fill(true);
                    }
                }
            }
        }
        if !any {
            return;
        }
        std::mem::swap(&mut look, &mut again);
        again.fill(false);
    }
}

/// A side's fill from its seed (`fill_volume`).
fn side(
    p: &mut Process,
    o: &Options,
    source: Source<'_>,
    seed: [i32; 3],
    value: i32,
) -> Result<Fill, Stop> {
    let value = value as u8;
    if o.threshold >= 27 || value == 0 {
        p.note(&FS_1296, "an error");
        let text =
            "mri_fill: a fill that would never end (-T of 27 or more, or a fill value of 0)\n";
        p.put_err(text.as_bytes());
        return Err(Stop::Exit(1));
    }
    let mut region = Region::default();
    let (mut free, on) = match source {
        Source::Volume(m) => {
            p.mri_bounding_box(m, ON, &mut region)?;
            let voxels = m.voxels.as_deref().ok_or(CRASHED)?;
            let e = extents(m);
            let bright = Bits::of(e, &voxels[..m.vox_per_vol as usize], |v| i32::from(v) > ON);
            (bright, Bits::none(e))
        }
        Source::Again(fill) => {
            region = fill.region();
            // (what the fill holds is no free voxel)
            (Bits::none(fill.on.size), fill.on.clone())
        }
    };
    let mut fill = Fill { on, value };
    let passes = [(seed, value), ([1; 3], BACKGROUND), (seed, value)];
    for (k, (from, with)) in passes.into_iter().enumerate() {
        let start = if k == 0 { "" } else { "\r" };
        let line = format!("{start}filling volume: pass {} of 3...", k + 1);
        p.put_err(line.as_bytes());
        if k > 0 {
            free = fill.free();
            fill.on.words_mut().fill(0);
        }
        fill.value = with;
        let e = fill.on.size;
        fill.on.set([0, 1, 2].map(|k| from[k].clamp(0, e[k] - 1)));
        let total = spread(&free, &mut fill.on);
        p.put_err(format!("total of {total} voxels filled...").as_bytes());
        if k == 1 {
            close_holes(&mut fill.on, &region, o.threshold);
        }
    }
    region = fill.region();
    close_holes(&mut fill.on, &region, o.threshold);
    let slice = fill.on.words_of_row() * fill.on.size[1] as usize;
    let words = fill.on.words_mut();
    let end = words.len() - slice;
    words[..slice].fill(0);
    words[end..].fill(0);
    p.put_err(b"done.\n");
    Ok(fill)
}

/// `-fillonly`: a side's fill of a volume.
pub(super) fn only(
    p: &mut Process,
    o: &Options,
    m: &Mri,
    seed: [i32; 3],
    value: i32,
) -> Result<Mri, Stop> {
    side(p, o, Source::Volume(m), seed, value)?.volume(p, m)
}

/// §4.3: both sides' fills, joined.
pub(super) fn both(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    seeds: [[i32; 3]; 2],
) -> Result<Mri, Stop> {
    let names = ["right", "left"];
    let mut fills = [None, None];
    // (the left one first)
    for n in [1, 0] {
        if o.only[1 - n] {
            continue;
        }
        p.put_err(format!("filling {} hemisphere...\n", names[n]).as_bytes());
        fills[n] = Some(side(p, o, Source::Volume(m), seeds[n], o.values[n])?);
    }
    for n in [1, 0] {
        if let Some(fill) = &mut fills[n] {
            let line = format!(
                "filling degenerate {} hemisphere surface locations...\n",
                names[n]
            );
            p.put_err(line.as_bytes());
            mend(p, fill)?;
        }
    }
    if o.only != [false; 2] && p.mode().reproduce() {
        p.note(&FS_1301, "FreeSurfer's crash");
        return Err(CRASHED);
    }
    for n in [1, 0] {
        if let Some(fill) = fills[n].take() {
            p.put_err(format!("refilling {} hemisphere...\n", names[n]).as_bytes());
            fills[n] = Some(side(p, o, Source::Again(&fill), seeds[n], o.values[n])?);
        } else {
            p.note(&FS_1301, "the side left out is not refilled");
        }
    }
    p.put_err(b"combining hemispheres...\n");
    match fills {
        [Some(right), Some(left)] => join(p, m, [right, left], seeds),
        [Some(one), None] | [None, Some(one)] => one.volume(p, m),
        [None, None] => p.mri_clone_new(m),
    }
}

/// Two voxels of each axis: bit `n` is the voxel `n & 1` columns, `n >> 1 & 1` rows and `n >> 2` slices on.
type Block = u8;

/// How often, along an axis, the difference across a block of a voxel that is off is the opposite of the
/// one kept: the last such voxel's before a change (0 where it had none). `off`: the voxels asked.
fn changes(block: Block, off: Block, axis: usize) -> u8 {
    let on = |n: u8| i32::from(block >> n & 1);
    let (mut kept, mut found) = (0, 0);
    for n in (0..8u8).filter(|n| off >> n & 1 != 0) {
        let step = 1 << axis;
        let across = on(n | step) - on(n & !step);
        if across * kept < 0 {
            found += 1;
        } else {
            kept = across;
        }
    }
    found
}

/// Blocks of a fill and the changes in them.
struct Blocks {
    /// The changes of every block along each axis; none where one voxel or fewer is on, or more than six.
    changes: Vec<[u8; 3]>,
    /// The axes looked at.
    axes: usize,
    /// Whether a voxel past a row's end is the next row's first (FS-1291).
    past: bool,
    /// Whether one was read that differs from the row's last.
    read_past: bool,
    /// Whether a row or a slice was asked for that the volume does not have (FS-1300).
    read_out: bool,
}

impl Blocks {
    fn new(value: u8, reproduce: bool) -> Blocks {
        let low = i32::from(value) < ON;
        let of = |block: u8| match block.count_ones() {
            2..=6 => {
                let off = if low { u8::MAX } else { !block };
                [0, 1, 2].map(|axis| changes(block, off, axis))
            }
            _ => [0; 3],
        };
        Blocks {
            changes: (0..=u8::MAX).map(of).collect(),
            // (FreeSurfer looks for a change along x and y, never along z: FS-1297)
            axes: if reproduce { 2 } else { 3 },
            past: reproduce,
            read_past: false,
            read_out: false,
        }
    }

    fn count(&self, block: Block) -> u8 {
        self.changes[usize::from(block)][..self.axes].iter().sum()
    }

    /// The block from a voxel on.
    fn at(&mut self, on: &Bits, [x, y, z]: [i32; 3]) -> Block {
        let [w, h, d] = on.size;
        let mut block = 0;
        for n in 0..4 {
            let (y, z) = (y + (n & 1), z + (n >> 1));
            // (a row or a slice that is not there reads as 0)
            if y >= h || z >= d {
                self.read_out = true;
                continue;
            }
            let near = u8::from(on.has([x, y, z]));
            let far = match x + 1 < w {
                true => on.has([x + 1, y, z]),
                false => {
                    let r = z * h + y + 1;
                    let next = r < h * d && on.has([0, r % h, r / h]);
                    self.read_past |= next != (near != 0);
                    if self.past { next } else { near != 0 }
                }
            };
            block |= (near | u8::from(far) << 1) << (2 * n);
        }
        block
    }

    /// Sets the voxel of a block whose blocks have the fewest changes then: none when there is no such
    /// voxel, else whether FreeSurfer, which looks along x and y alone, sets another one or none.
    fn mend(&mut self, on: &mut Bits, from: [i32; 3], block: Block) -> Option<bool> {
        // (the first axis with a change is mended, by a voxel with a difference along it)
        let of = self.changes[usize::from(block)];
        let axis = (0..self.axes).find(|&axis| of[axis] > 0)?;
        let mut best: [Option<(u8, u32)>; 2] = [None; 2];
        let voxel = |n: u8| {
            let n = i32::from(n);
            [
                from[0] + (n & 1),
                from[1] + (n >> 1 & 1),
                from[2] + (n >> 2),
            ]
        };
        for n in 0..8u8 {
            if block >> n & 1 != 0 || block >> (n ^ 1 << axis) & 1 == 0 {
                continue;
            }
            let at = voxel(n);
            on.set(at);
            let mut sums = [0u32; 3];
            for b in 0..8 {
                let block = self.at(
                    on,
                    [at[0] - (b & 1), at[1] - (b >> 1 & 1), at[2] - (b >> 2)],
                );
                let of = self.changes[usize::from(block)];
                (0..self.axes).for_each(|axis| sums[axis] += u32::from(of[axis]));
            }
            on.clear(at);
            let counts = [sums[0] + sums[1] + sums[2], sums[0] + sums[1]];
            for (best, count) in best.iter_mut().zip(counts) {
                if best.is_none_or(|(_, least)| count <= least) {
                    *best = Some((n, count));
                }
            }
        }
        let [chosen, freesurfers] = best.map(|b| b.map(|(n, _)| n));
        on.set(voxel(chosen?));
        Some(axis == 2 || chosen != freesurfers)
    }
}

/// The voxels that touch each other only by an edge or a corner joined.
fn mend(p: &mut Process, fill: &mut Fill) -> Result<(), Stop> {
    let mut blocks = Blocks::new(fill.value, p.mode().reproduce());
    let mut others = false;
    let on = &mut fill.on;
    let [w, h, d] = on.size;
    let row = on.words_of_row();
    let columns: Vec<u64> = (0..row as i32)
        .map(|k| {
            let within = (0..64).filter(|b| (1..w - 1).contains(&(64 * k + b)));
            within.fold(0, |w, b| w | 1 << b)
        })
        .collect();
    loop {
        let mut filled = 0;
        for z in 1..d - 1 {
            for y in 1..h - 1 {
                let rows = [(y, z), (y + 1, z), (y, z + 1), (y + 1, z + 1)];
                let rows = rows.map(|(y, z)| on.row_at(y, z));
                for (k, &column) in columns.iter().enumerate() {
                    // (a block that is neither empty nor full, among those not looked at yet)
                    let mut left = column;
                    while left != 0 {
                        let (mut any, mut all) = (0, u64::MAX);
                        for r in rows {
                            let (near, far) = (on.moved(r, k, 0), on.moved(r, k, 1));
                            any |= near | far;
                            all &= near & far;
                        }
                        let mut found = any & !all & left;
                        let mut mended = false;
                        while found != 0 && !mended {
                            let bit = found.trailing_zeros();
                            found &= found - 1;
                            left &= !(u64::MAX >> (63 - bit));
                            let at = [64 * k as i32 + bit as i32, y, z];
                            let mut block = blocks.at(on, at);
                            while blocks.count(block) > 0 {
                                if i32::from(fill.value) < ON {
                                    p.note(&FS_1296, "an error");
                                    p.put_err(b"mri_fill: places filled with a value below 5 would never end\n");
                                    return Err(Stop::Exit(1));
                                }
                                let Some(other) = blocks.mend(on, at, block) else {
                                    break;
                                };
                                others |= other;
                                mended = true;
                                filled += 1;
                                block = blocks.at(on, at);
                            }
                        }
                        if !mended {
                            break;
                        }
                    }
                }
            }
        }
        p.put_err(format!("{filled} voxels filled\n").as_bytes());
        if filled == 0 {
            break;
        }
    }
    if others {
        p.note(
            &FS_1297,
            "a side that touches itself across the slices is mended too",
        );
    }
    if blocks.read_out {
        p.note(&FS_1300, "a row or a slice that is not there reads as 0");
    }
    if blocks.read_past {
        p.note(
            &FS_1291,
            "a row's last voxel instead of the next row's first",
        );
    }
    Ok(())
}

/// The larger of the two fills; where they meet, each voxel goes to the side of most around it.
fn join(p: &mut Process, m: &Mri, fills: [Fill; 2], seeds: [[i32; 3]; 2]) -> Result<Mri, Stop> {
    let values = [0, 1].map(|n| fills[n].value);
    let mut out = p.mri_clone_new(m)?;
    let to = out.voxels.as_deref_mut().ok_or(CRASHED)?;
    let mut meet = fills[0].on.clone();
    meet.meet(&fills[1].on);
    let low = values.iter().any(|&v| i32::from(v) < ON);
    if low || meet.count() == 0 {
        // (the larger value last)
        let order = if values[0] <= values[1] {
            [0, 1]
        } else {
            [1, 0]
        };
        for n in order {
            fills[n].on.places().for_each(|k| to[k] = values[n]);
        }
        return Ok(out);
    }
    drop(meet);
    // (the voxels of both have the value between: without one FreeSurfer's passes never end)
    let ambiguous = u8::midpoint(values[0], values[1]);
    if values.contains(&ambiguous) {
        p.note(&FS_1296, "an error");
        p.put_err(match values[0] == values[1] {
            true => b"mri_fill: the two sides overlap and have one fill value\n",
            false => {
                b"mri_fill: the two sides overlap and no value lies between their fill values\n"
            }
        });
        return Err(Stop::Exit(1));
    }
    p.put_err(b"using variable coefficient diffusion to correct hemispheric overlap...\n");
    let [right, left] = fills;
    let mut either = right.on;
    either.join(&left.on);
    drop(left.on);
    let size = either.size;
    let mut open: Vec<usize> = either.places().collect();
    drop(either);
    open.iter().for_each(|&k| to[k] = ambiguous);
    let mut given = Vec::new();
    for side in 0..2 {
        for n in 0..343 {
            let step = [n % 7 - 3, n / 7 % 7 - 3, n / 49 - 3];
            let [x, y, z] = [0, 1, 2].map(|k| (seeds[side][k] + step[k]).clamp(0, size[k] - 1));
            let k = ((z * size[1] + y) * size[0] + x) as usize;
            if to[k] == ambiguous {
                to[k] = values[side];
                given.push((k, side));
            }
        }
    }
    let mut share = Sharing {
        to,
        size,
        values,
        ambiguous,
        around: vec![[0; 2]; m.vox_per_vol as usize],
    };
    share.count(&given, u8::MAX, &mut Vec::new());
    drop(given);
    let mut least = 26;
    // the voxels with so many of one side around them
    let mut ready: Vec<usize> = Vec::new();
    let mut next = Vec::new();
    loop {
        if ready.is_empty() {
            open.retain(|&k| share.to[k] == ambiguous);
            ready.extend(open.iter().filter(|&&k| share.most(k) >= least));
        }
        if ready.is_empty() {
            let text = format!("{least}:  {} ambiguous voxels remaining\n", open.len());
            p.put_err(text.as_bytes());
            let most = open.iter().map(|&k| share.most(k)).max();
            let Some(most) = most else {
                break;
            };
            least = most;
            continue;
        }
        let decided = share.pass(&ready);
        next.clear();
        share.count(&decided, least, &mut next);
        next.sort_unstable();
        next.dedup();
        std::mem::swap(&mut ready, &mut next);
    }
    Ok(out)
}

/// The voxels that both sides claim, given to one of them pass after pass.
struct Sharing<'a> {
    to: &'a mut [u8],
    size: [i32; 3],
    values: [u8; 2],
    ambiguous: u8,
    /// How many of the voxels around each have one side's value, and the other's.
    around: Vec<[u8; 2]>,
}

impl Sharing<'_> {
    fn most(&self, k: usize) -> u8 {
        let [a, b] = self.around[k];
        a.max(b)
    }

    /// Voxels (in the memory's order) given to the side of most around them, as the pass before left
    /// these; equal counts go to the sides in turn, from the left one on.
    fn pass(&mut self, ready: &[usize]) -> Vec<(usize, usize)> {
        let mut turn = 0;
        let sides = ready.iter().map(|&k| {
            let [a, b] = self.around[k];
            if a == b {
                turn = 1 - turn;
                return (k, turn);
            }
            (k, usize::from(b > a))
        });
        let decided: Vec<_> = sides.collect();
        for &(k, side) in &decided {
            self.to[k] = self.values[side];
        }
        decided
    }

    /// Counts voxels that were given to a side at their neighbours, and names the open ones with so many
    /// around them (some twice).
    fn count(&mut self, given: &[(usize, usize)], least: u8, found: &mut Vec<usize>) {
        let [w, h, d] = self.size;
        for &(k, side) in given {
            let n = k as i32;
            let at = [n % w, n / w % h, n / (w * h)];
            // (past the volume's sides its nearest voxels count again)
            let ends =
                [0, 1, 2].map(|a| 1 + u8::from(at[a] == 0) + u8::from(at[a] + 1 == self.size[a]));
            for z in (at[2] - 1).max(0)..(at[2] + 2).min(d) {
                for y in (at[1] - 1).max(0)..(at[1] + 2).min(h) {
                    let row = (z * h + y) * w;
                    for x in (at[0] - 1).max(0)..(at[0] + 2).min(w) {
                        let q = (row + x) as usize;
                        if self.to[q] != self.ambiguous {
                            continue;
                        }
                        let times = [x == at[0], y == at[1], z == at[2]];
                        let times = (0..3).map(|a| if times[a] { ends[a] } else { 1 });
                        self.around[q][side] += times.product::<u8>();
                        if self.around[q][side] >= least {
                            found.push(q);
                        }
                    }
                }
            }
        }
    }
}
