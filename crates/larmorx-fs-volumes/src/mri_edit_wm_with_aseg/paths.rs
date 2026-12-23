// SPDX-License-Identifier: Apache-2.0
//! The search for paths from the hippocampus, the amygdala and the inferior lateral ventricle to the
//! cortex outside the white matter, closed one voxel at a time (`specs/mri_edit_wm_with_aseg.md` §3.1).
//!
//! FreeSurfer keeps its marks in volumes of the segmentation's type but writes them as bytes
//! (FS-1234): with recon-all's segmentations the marks land in other voxels and no path is found.
//! [`Marks`] does the same with the rows that hold the structures alone.

use std::ops::RangeInclusive;

use larmorx_core::defects::{FS_1236, FS_1740};
use larmorx_fs_core::Process;
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::DIAG_VERBOSE;

use super::head::{
    AMYGDALA, BACK, CORTEX, DOWN, FORWARD, HIPPOCAMPUS, INF_VENTRICLE, Labels, UNKNOWN, WHITE,
};
use super::white::{Bytes, FILLED, ON, White};
use crate::bits::{Bits, Step, plus};
use crate::voxels::Values;

/// What marks a voxel.
const MARK: u8 = 128;
/// FreeSurfer's limit on the paths of a hemisphere.
const MOST: usize = 100_001;

/// A volume of some type, zero but in a box of rows, whose voxels are also written and read by the
/// bytes of a row.
struct Marks {
    kind: i32,
    unit: usize,
    width: i32,
    /// The first row and slice kept, and how many.
    from: [i32; 2],
    count: [i32; 2],
    data: Vec<u8>,
}

impl Marks {
    fn new(kind: i32, unit: usize, width: i32, from: [i32; 2], count: [i32; 2]) -> Marks {
        let bytes = width as usize * unit * count[0] as usize * count[1] as usize;
        Marks {
            kind,
            unit,
            width,
            from,
            count,
            data: vec![0; bytes],
        }
    }

    /// The same rows without a mark.
    fn empty(&self) -> Marks {
        Marks::new(self.kind, self.unit, self.width, self.from, self.count)
    }

    /// The start of a row's bytes.
    fn row(&self, y: i32, z: i32) -> Option<usize> {
        let [y, z] = [y - self.from[0], z - self.from[1]];
        let inside = (0..self.count[0]).contains(&y) && (0..self.count[1]).contains(&z);
        inside.then(|| self.width as usize * self.unit * (y + self.count[0] * z) as usize)
    }

    fn byte(&self, [x, y, z]: [i32; 3]) -> u8 {
        self.row(y, z).map_or(0, |row| self.data[row + x as usize])
    }

    /// Writes a byte; whether that changed it.
    fn put_byte(&mut self, [x, y, z]: [i32; 3], v: u8) -> bool {
        self.row(y, z).is_some_and(|row| {
            let before = std::mem::replace(&mut self.data[row + x as usize], v);
            before != v
        })
    }

    fn value(&self, [x, y, z]: [i32; 3]) -> f32 {
        let Some(row) = self.row(y, z) else {
            return 0.0;
        };
        let at = row + x as usize * self.unit;
        let mut v = [0.0];
        Values::from_bytes(self.kind, &self.data[at..at + self.unit]).read(0, &mut v);
        v[0]
    }

    /// Every voxel of a set its mark as a value of the volume's type.
    fn mark(&mut self, set: &Bits) {
        let value = match self.kind {
            types::FLOAT => f32::from(MARK).to_le_bytes(),
            _ => i32::from(MARK).to_le_bytes(),
        };
        let [w, h, _] = set.size.map(|n| n as usize);
        for k in set.places() {
            if let Some(row) = self.row((k / w % h) as i32, (k / w / h) as i32) {
                let at = row + k % w * self.unit;
                self.data[at..at + self.unit].copy_from_slice(&value[..self.unit]);
            }
        }
    }

    /// The columns of a row's first and last byte that is not 0.
    fn bytes_of_row(&self, y: i32, z: i32) -> Option<[i32; 2]> {
        let row = &self.data[self.row(y, z)?..][..self.width as usize * self.unit];
        let first = row.iter().position(|&b| b != 0)?;
        let last = row.iter().rposition(|&b| b != 0)?;
        Some([first as i32, last as i32])
    }

    /// The box of the voxels above 1: the first and last column, row and slice.
    fn bounds(&self) -> Option<[[i32; 2]; 3]> {
        let mut found: Option<[[i32; 2]; 3]> = None;
        for z in self.from[1]..self.from[1] + self.count[1] {
            for y in self.from[0]..self.from[0] + self.count[0] {
                let Some(bytes) = self.bytes_of_row(y, z) else {
                    continue;
                };
                let [first, last] = bytes.map(|b| b / self.unit as i32);
                for x in first..=last {
                    let at = [x, y, z];
                    if self.value(at) > 1.0 {
                        let bounds = found.get_or_insert(at.map(|n| [n, n]));
                        for (b, n) in bounds.iter_mut().zip(at) {
                            *b = [b[0].min(n), b[1].max(n)];
                        }
                    }
                }
            }
        }
        found
    }
}

/// One hemisphere's search.
struct Search<'a> {
    labels: &'a Labels,
    t1: &'a Bytes<'a>,
    right: usize,
    region: Marks,
    box_of_region: [[i32; 2]; 3],
    /// The voxels of the hippocampus, the amygdala and the inferior lateral ventricle in that box.
    inner: Vec<[i32; 3]>,
    /// The marks of a search, and where they were written.
    filled: Marks,
    marked: Vec<[i32; 3]>,
}

/// §3.1 for both hemispheres: the paths closed, and the line that counts them. `kind` and `unit`: the
/// segmentation's type and the bytes of its voxels.
pub fn close(
    p: &mut Process,
    labels: &Labels,
    (kind, unit): (i32, usize),
    t1: &Bytes,
    white: &mut White,
) {
    let mut count = 0usize;
    let known = matches!(
        kind,
        types::UCHAR | types::SHORT | types::USHRT | types::INT | types::FLOAT
    );
    if labels.size == white.bytes.size && known {
        let structures = [0, 1].map(|i| [HIPPOCAMPUS[i], AMYGDALA[i], INF_VENTRICLE[i]]);
        let inner = [0, 1].map(|i| [HIPPOCAMPUS[i], AMYGDALA[i]]);
        let structures: [Bits; 2] = labels.exact_sets([&structures[0], &structures[1]]);
        let [amygdala, left, right] = labels.sets([&AMYGDALA, &inner[0], &inner[1]]);
        let trims = [&left, &right].map(|inner| (&amygdala, inner));
        for right in [0, 1] {
            let of = (&structures[right], trims[right]);
            if let Some(mut search) = Search::new(labels, t1, right, (kind, unit), of) {
                count += (0..MOST).take_while(|_| search.path(p, white)).count();
            }
        }
    } else if kind == types::UCHAR {
        p.note(&FS_1236, "no path is looked for");
    }
    let line =
        format!("{count} voxels added to wm to prevent paths from MTL structures to cortex\n");
    p.put_out(line.as_bytes());
}

impl<'a> Search<'a> {
    fn new(
        labels: &'a Labels,
        t1: &'a Bytes<'a>,
        right: usize,
        (kind, unit): (i32, usize),
        (structures, trims): (&Bits, (&Bits, &Bits)),
    ) -> Option<Self> {
        let set = structures.near(5);
        let [ys, zs] = set.rows()?;
        let [from, count] = [[ys[0], zs[0]], [ys[1] - ys[0] + 1, zs[1] - zs[0] + 1]];
        let mut region = Marks::new(kind, unit, labels.size[0], from, count);
        region.mark(&set);
        let mut search = Search {
            labels,
            t1,
            right,
            filled: region.empty(),
            region,
            box_of_region: [[0; 2]; 3],
            inner: Vec::new(),
            marked: Vec::new(),
        };
        search.trim(trims);
        let mut bounds = search.region.bounds()?;
        for (a, b) in bounds.iter_mut().enumerate() {
            *b = [b[0].max(1), b[1].min(labels.size[a] - 2)];
        }
        search.box_of_region = bounds;
        let [columns, rows, slices] = bounds;
        let structures = [HIPPOCAMPUS[right], AMYGDALA[right], INF_VENTRICLE[right]];
        for z in slices[0]..=slices[1] {
            for y in rows[0]..=rows[1] {
                let row = (columns[0]..=columns[1]).map(|x| [x, y, z]);
                search
                    .inner
                    .extend(row.filter(|&at| structures.contains(&labels.near(at))));
            }
        }
        Some(search)
    }

    /// The region's rows with the first and the last column whose byte is marked: what the trims, which
    /// write bytes, can take away.
    fn each_row(&self) -> Vec<([i32; 2], RangeInclusive<i32>)> {
        let ([y, z], [rows, slices]) = (self.region.from, self.region.count);
        let each = (z..z + slices).flat_map(move |z| (y..y + rows).map(move |y| [y, z]));
        let marked = each.filter_map(|[y, z]| {
            let [first, last] = self.region.bytes_of_row(y, z)?;
            let last = last.min(self.labels.size[0] - 1);
            (first <= last).then_some(([y, z], first..=last))
        });
        marked.collect()
    }

    /// The region without what FreeSurfer takes out of it.
    fn trim(&mut self, (amygdala, inner): (&Bits, &Bits)) {
        let labels = self.labels;
        let [w, h, d] = labels.size;
        let right = self.right;
        // the amygdala's upper front
        for k in amygdala.places() {
            let k = k as i32;
            let at = [k % w, k / w % h, k / w / h];
            if at[1] < 1 || at[2] >= d - 1 {
                continue;
            }
            let label = labels.near(at);
            let front =
                labels.to_anterior_edge(label, at) <= 3 || labels.to_superior_edge(label, at) <= 2;
            if front
                && labels.to_inferior_edge(label, at) > 3
                && labels.to_lateral_edge(label, at, label == AMYGDALA[0]) > 3
            {
                for by in [[0, 0, 0], [0, 0, 1], [0, -1, 0]] {
                    self.region.put_byte(plus(at, by), 0);
                }
            }
        }
        // the columns of the hippocampus and the amygdala in each slice
        let columns: Vec<[i32; 2]> = (0..d)
            .map(|z| {
                let rows = (0..h).filter_map(|y| inner.columns(y, z));
                rows.fold([w - 1, 0], |all, row| {
                    [all[0].min(row[0]), all[1].max(row[1])]
                })
            })
            .collect();
        let inner = [HIPPOCAMPUS[right], AMYGDALA[right]];
        let cortex = CORTEX[right];
        for ([y, z], marked) in self.each_row() {
            let [low, high] = columns[z as usize];
            for x in marked {
                let label = labels.near([x, y, z]);
                let medial = |least: i32, most: i32| if right == 0 { x < least } else { x > most };
                let out = if label == UNKNOWN {
                    medial(low + 3, high - 3)
                } else {
                    (inner.contains(&label) || label == cortex)
                        && medial((2 * low + high) / 3, (2 * high + low) / 3)
                };
                if out {
                    self.region.put_byte([x, y, z], 0);
                }
            }
        }
        for ([y, z], marked) in self.each_row() {
            let [low, high] = columns[z as usize];
            let middle = (low + high) / 2;
            let lateral = if right == 0 {
                low..=middle
            } else {
                middle..=high
            };
            let lateral = *lateral.start().max(marked.start())..=*lateral.end().min(marked.end());
            for at in lateral.map(|x| [x, y, z]) {
                if labels.near(at) == UNKNOWN && labels.steps(at, DOWN, 6, |l| l >= 5) >= 6 {
                    self.region.put_byte(at, 0);
                }
            }
        }
        // the cortex of either side behind its amygdala
        for ([y, z], marked) in self.each_row() {
            for at in marked.map(|x| [x, y, z]) {
                let Some(side) = CORTEX.iter().position(|&l| l == labels.near(at)) else {
                    continue;
                };
                let amygdala = [AMYGDALA[side]];
                if labels.within(&amygdala, at, BACK, 2)
                    && !labels.within(&amygdala, at, FORWARD, 9)
                {
                    self.region.put_byte(at, 0);
                }
            }
        }
    }

    /// Finds a path and closes it with one voxel; whether there was one.
    fn path(&mut self, p: &mut Process, white: &mut White) -> bool {
        let right = self.right == 1;
        // where the search starts
        let (mut medial, mut front) = (if right { 0 } else { self.labels.size[0] }, 0);
        let mut starts = Vec::new();
        for &at in &self.inner {
            if value(white, at) <= ON && value(white, plus(at, DOWN)) > ON {
                starts.push(at);
                medial = if right {
                    medial.max(at[0])
                } else {
                    medial.min(at[0])
                };
                front = front.max(at[2]);
            }
        }
        starts.retain(|&[x, _, z]| {
            let near = if right {
                x > medial - 10
            } else {
                x < medial + 10
            };
            !near && z <= front - 15
        });
        if starts.is_empty() {
            return false;
        }
        for at in std::mem::take(&mut self.marked) {
            self.filled.put_byte(at, 0);
        }
        for &at in &starts {
            self.filled.put_byte(at, MARK);
        }
        self.marked.clone_from(&starts);
        let end = if self.by_value() {
            self.sweeps(p, white, medial)
        } else {
            self.spread(white, medial, &starts)
        };
        let Some(end) = end else {
            return false;
        };
        // the brightest voxel of the path beside white matter
        let inside = |at: [i32; 3]| white.bytes.inside(at);
        let mut best = (self.t1.at(p, end), end);
        for dx in -3..=3 {
            for dy in -3..=0 {
                for dz in -3..=3 {
                    let at = inside(plus(end, [dx, dy, dz]));
                    if self.filled.value(at) == 0.0 || value(white, at) > ON {
                        continue;
                    }
                    let beside = FACES.iter().any(|&by| white.on.has(inside(plus(at, by))));
                    let bright = self.t1.at(p, at);
                    if beside && bright > best.0 {
                        best = (bright, at);
                    }
                }
            }
        }
        let [x, y, z] = best.1;
        if p.gdiag & DIAG_SHOW != 0 && p.gdiag & DIAG_VERBOSE != 0 {
            p.put_out(format!("filling voxel ({x}, {y}, {z})\n").as_bytes());
        }
        white.put(p, best.1, FILLED);
        true
    }

    /// Whether the marks are read as values of the volume's type, not as the bytes they are written as.
    fn by_value(&self) -> bool {
        self.right == 0 && self.region.kind != types::UCHAR
    }

    fn is_marked(&self, marks: &Marks, at: [i32; 3]) -> bool {
        if self.by_value() {
            marks.value(at) != 0.0
        } else {
            marks.byte(at) != 0
        }
    }

    /// The voxels a sweep of FreeSurfer's looks at, whose first and last column depend on where the search
    /// starts.
    fn looked_at(&self, medial: i32) -> [[i32; 2]; 3] {
        let [columns, rows, slices] = self.box_of_region;
        let columns = if self.right == 1 {
            [columns[0], medial]
        } else {
            [medial, columns[1]]
        };
        [columns, rows, [0, slices[1]]]
    }

    /// What a neighbour of a marked voxel is: the end of a path, a voxel to mark, or neither.
    fn neighbour(&self, white: &White, medial: i32, to: [i32; 3]) -> Next {
        if !self.is_marked(&self.region, to)
            || self.is_marked(&self.filled, to)
            || value(white, to) > ON
        {
            return Next::Nothing;
        }
        let label = self.labels.near_exact(to);
        if CORTEX.contains(&label) {
            return Next::End;
        }
        let lateral = if self.right == 1 {
            to[0] < medial - 10
        } else {
            to[0] > medial + 10 && PASSABLE.contains(&label)
        };
        if lateral && self.region.value(to) > 0.0 {
            Next::Mark
        } else {
            Next::Nothing
        }
    }

    /// FreeSurfer's sweeps over the region, again and again until one marks nothing or meets the end of a
    /// path. A voxel's neighbours are all marked when it is met: each needs to be met once, in the sweep
    /// under way when it was marked ahead of it, else in the next.
    fn spread(&mut self, white: &White, medial: i32, starts: &[[i32; 3]]) -> Option<[i32; 3]> {
        let [columns, rows, slices] = self.looked_at(medial);
        let [height, depth] = [rows[1] - rows[0] + 1, slices[1] - slices[0] + 1];
        // a voxel's place in a sweep's order, if the sweep looks at it
        let place = |[x, y, z]: [i32; 3]| {
            let seen = (columns[0]..=columns[1]).contains(&x)
                && (rows[0]..=rows[1]).contains(&y)
                && (slices[0]..=slices[1]).contains(&z);
            let k = ((x - columns[0]) * height + y - rows[0]) * depth + z - slices[0];
            seen.then_some(k as usize)
        };
        let count = (columns[1] - columns[0] + 1).max(0) * height * depth;
        // the marked voxels not yet met
        let mut left = vec![0u64; count as usize / 64 + 1];
        for &at in starts {
            if let (Some(k), true) = (place(at), self.is_marked(&self.region, at)) {
                left[k / 64] |= 1 << (k % 64);
            }
        }
        loop {
            let mut any = false;
            for word in 0..left.len() {
                // (a voxel marked behind the one met waits for the next sweep)
                let mut ahead = u64::MAX;
                while left[word] & ahead != 0 {
                    any = true;
                    let k = word * 64 + (left[word] & ahead).trailing_zeros() as usize;
                    ahead = u64::MAX << (k % 64);
                    left[word] &= !(1 << (k % 64));
                    let k = k as i32;
                    let at = [
                        k / depth / height + columns[0],
                        k / depth % height + rows[0],
                        k % depth + slices[0],
                    ];
                    for by in AROUND {
                        let to = white.bytes.inside(plus(at, by));
                        match self.neighbour(white, medial, to) {
                            Next::End => return Some(to),
                            Next::Nothing => {}
                            Next::Mark => {
                                self.filled.put_byte(to, MARK);
                                self.marked.push(to);
                                if let Some(k) = place(to) {
                                    left[k / 64] |= 1 << (k % 64);
                                }
                            }
                        }
                    }
                }
            }
            if !any {
                return None;
            }
        }
    }

    /// The same where a mark is written as a byte and read as a value (FS-1234): sweep by sweep. A sweep that
    /// marks voxels but changes nothing would be followed by the same one without end.
    fn sweeps(&mut self, p: &mut Process, white: &White, medial: i32) -> Option<[i32; 3]> {
        let [columns, rows, slices] = self.looked_at(medial);
        // (most often no mark is where a sweep looks)
        let unit = self.filled.unit as i32;
        let read = |&[x, y, z]: &[i32; 3]| {
            columns[0] <= x / unit && self.is_marked(&self.region, [x / unit, y, z])
        };
        if !self.marked.iter().any(read) {
            return None;
        }
        loop {
            let (mut count, mut changed) = (0, false);
            for x in columns[0]..=columns[1] {
                for y in rows[0]..=rows[1] {
                    for z in slices[0]..=slices[1] {
                        let at = [x, y, z];
                        if !self.is_marked(&self.filled, at) || !self.is_marked(&self.region, at) {
                            continue;
                        }
                        for by in AROUND {
                            let to = white.bytes.inside(plus(at, by));
                            match self.neighbour(white, medial, to) {
                                Next::End => return Some(to),
                                Next::Nothing => {}
                                Next::Mark => {
                                    count += 1;
                                    if self.filled.put_byte(to, MARK) {
                                        changed = true;
                                        self.marked.push(to);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if count == 0 {
                return None;
            }
            if !changed {
                p.note(&FS_1740, "the search ends without a path");
                return None;
            }
        }
    }
}

enum Next {
    End,
    Mark,
    Nothing,
}

/// The labels a path goes through on the left (on the right any).
const PASSABLE: [u8; 6] = [
    UNKNOWN,
    CORTEX[0],
    HIPPOCAMPUS[0],
    AMYGDALA[0],
    INF_VENTRICLE[0],
    WHITE[0],
];

const FACES: [Step; 6] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// The neighbours a marked voxel looks at: beside it and one row below.
const AROUND: [Step; 18] = {
    let mut steps = [[0; 3]; 18];
    let mut n = 0;
    while n < 18 {
        let k = n as i32;
        steps[n] = [k / 6 - 1, k / 3 % 2, k % 3 - 1];
        n += 1;
    }
    steps
};

/// The white matter at a voxel of the volume.
fn value(white: &White, [x, y, z]: [i32; 3]) -> u8 {
    let [w, h, _] = white.bytes.size;
    white.bytes.voxels[(x + w * (y + h * z)) as usize]
}
