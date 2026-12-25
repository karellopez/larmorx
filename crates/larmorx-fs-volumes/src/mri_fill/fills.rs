// SPDX-License-Identifier: Apache-2.0
//! The fills without a segmentation (`specs/mri_fill.md` §4.1, §4.3), from a seed in each side, and
//! the pons' search (§3.3).

use larmorx_core::defects::{FS_1296, FS_1301};
use larmorx_fs_core::mri::volume::Region;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::planes::{byte, smallest_size};
use super::{CRASHED, ON, extents, failed};
use crate::input::Reader;

/// The value of the background's own fill.
const BACKGROUND: i32 = 255;
/// The most sweeps of a fill.
const SWEEPS: i32 = 1000;

/// The six neighbours by a face.
const FACES: [[i32; 3]; 6] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
];

/// A volume's bytes with its size.
struct Grid<'a> {
    v: &'a mut [u8],
    e: [i32; 3],
}

impl<'a> Grid<'a> {
    fn of(m: &'a mut Mri) -> Result<Grid<'a>, Stop> {
        let (e, count) = (extents(m), m.vox_per_vol as usize);
        if m.kind != types::UCHAR {
            return Err(CRASHED);
        }
        let v = m.voxels.as_deref_mut().ok_or(CRASHED)?;
        Ok(Grid {
            v: &mut v[..count],
            e,
        })
    }

    fn place(&self, [x, y, z]: [i32; 3]) -> usize {
        ((z * self.e[1] + y) * self.e[0] + x) as usize
    }

    /// The voxel, the nearest one of the volume for a place outside.
    fn at(&self, at: [i32; 3]) -> u8 {
        self.v[self.place([0, 1, 2].map(|k| at[k].clamp(0, self.e[k] - 1)))]
    }
}

/// `-findrhv`, `-findlhv`: the first voxel whose neighbours are all white matter.
pub(super) fn seed_with_all_neighbours(
    p: &mut Process,
    m: &Mri,
    side: usize,
) -> Result<[i32; 3], Stop> {
    let [w, h, d] = extents(m);
    let e = [w, h, d];
    let on = |at: [i32; 3]| {
        let at = [0, 1, 2].map(|k| at[k].clamp(0, e[k] - 1));
        i32::from(byte(m, at)) > ON
    };
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let all = (0..27).all(|k| on([x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1]));
                if all {
                    let line = format!("seed point found at ({x}, {y}, {z})\n");
                    p.put_out(line.as_bytes());
                    return Ok([x, y, z]);
                }
            }
        }
    }
    let _ = side;
    p.error_exit(codes::BAD_PARM, b"could not find rh seed point")?;
    Err(Stop::Exit(1))
}

/// §4.1: the seed, or the nearest voxel to it with enough white matter around.
pub(super) fn seed_near(
    p: &mut Process,
    m: &Mri,
    at: [i32; 3],
    reach: i32,
    short: &str,
) -> Result<[i32; 3], Stop> {
    let e = extents(m);
    let near = |at: [i32; 3]| {
        let around = FACES
            .iter()
            .map(|d| [0, 1, 2].map(|k| (at[k] + d[k]).clamp(0, e[k] - 1)));
        around.filter(|&q| i32::from(byte(m, q)) >= ON).count()
    };
    if i32::from(byte(m, at)) > ON && near(at) >= 5 {
        return Ok(at);
    }
    let mut best: Option<([i32; 3], i32)> = None;
    for dz in -reach..=reach {
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let d = [dx, dy, dz];
                let q = [0, 1, 2].map(|k| (at[k] + d[k]).clamp(0, e[k] - 1));
                if i32::from(byte(m, q)) < ON || near(q) < 5 {
                    continue;
                }
                let far = (0..3).map(|k| (q[k] - at[k]).pow(2)).sum::<i32>();
                if best.is_none_or(|(_, least)| far < least) {
                    best = Some((q, far));
                }
            }
        }
    }
    match best {
        Some((q, _)) => Ok(q),
        None => {
            let [x, y, z] = at;
            let what = format!("could not find {short} seed point around ({x}, {y}, {z})");
            Err(failed(p, codes::BAD_PARM, what.as_bytes()))
        }
    }
}

/// `fill_brain`: the fill spread over the source's voxels above the threshold (below its opposite
/// where it is negative), in sweeps from one corner of the volume and from the other by turns.
fn spread(p: &mut Process, source: &[u8], fill: &mut Grid<'_>, threshold: i32) {
    let [w, h, d] = fill.e;
    let (row, slice) = (w as usize, (w * h) as usize);
    let open = |v: u8| {
        let v = i32::from(v);
        if threshold >= 0 {
            v > threshold
        } else {
            v < -threshold
        }
    };
    let mut total = 0;
    for sweep in 0..SWEEPS {
        let mut filled = 0;
        let mut one = |k: usize, before: [usize; 3], v: &mut [u8]| {
            if v[k] == 0 && open(source[k]) {
                let most = before.into_iter().map(|b| v[b]).max().unwrap_or(0);
                if most > 0 {
                    v[k] = most;
                    filled += 1;
                }
            }
        };
        if sweep % 2 == 0 {
            for z in 1..d - 1 {
                for y in 1..h {
                    let start = ((z * h + y) * w) as usize;
                    for k in start + 1..start + row {
                        one(k, [k - slice, k - row, k - 1], fill.v);
                    }
                }
            }
        } else {
            for z in (0..=d - 2).rev() {
                for y in (0..=h - 2).rev() {
                    let start = ((z * h + y) * w) as usize;
                    for k in (start..start + row - 1).rev() {
                        one(k, [k + slice, k + row, k + 1], fill.v);
                    }
                }
            }
        }
        total += filled;
        if filled == 0 {
            break;
        }
    }
    p.put_err(format!("total of {total} voxels filled...").as_bytes());
}

/// `fill_holes`: the voxels of 0 with few zeros around take the largest value there.
fn close_holes(fill: &mut Grid<'_>, region: &Region, threshold: i32) {
    let [w, h, d] = fill.e;
    let range = |from: i32, n: i32, end: i32| (from - 10).max(1)..(from + n + 10).min(end - 1);
    loop {
        let mut filled = 0;
        for z in 1..d - 1 {
            for y in range(region.y, region.dy, h) {
                for x in range(region.x, region.dx, w) {
                    let k = fill.place([x, y, z]);
                    if fill.v[k] != 0 {
                        continue;
                    }
                    let (mut zeros, mut most) = (0, 0);
                    for n in 0..27 {
                        let v = fill.at([x + n % 3 - 1, y + n / 3 % 3 - 1, z + n / 9 - 1]);
                        zeros += i32::from(v == 0);
                        most = most.max(v);
                    }
                    if zeros <= threshold {
                        fill.v[k] = most;
                        filled += 1;
                    }
                }
            }
        }
        if filled == 0 {
            return;
        }
    }
}

/// A side's fill from its seed (`fill_volume`).
pub(super) fn fill_side(
    p: &mut Process,
    o: &Options,
    m: &Mri,
    seed: [i32; 3],
    value: i32,
    again: bool,
) -> Result<Mri, Stop> {
    if o.threshold >= 27 || value as u8 == 0 {
        p.note(&FS_1296, "an error");
        let text =
            "mri_fill: a fill that would never end (-T of 27 or more, or a fill value of 0)\n";
        p.put_err(text.as_bytes());
        return Err(Stop::Exit(1));
    }
    let mut region = Region::default();
    p.mri_bounding_box(m, ON, &mut region)?;
    let mut last = m.voxels.as_deref().ok_or(CRASHED)?[..m.vox_per_vol as usize].to_vec();
    // (a side filled again is its own source, so that nothing is left to fill at first)
    let mut out = match again {
        true => m.clone(),
        false => p.mri_clone_new(m)?,
    };
    let passes = [
        (seed, value, ON),
        ([1, 1, 1], BACKGROUND, -ON),
        (seed, value, -ON),
    ];
    for (k, (from, with, threshold)) in passes.into_iter().enumerate() {
        let start = if k == 0 { "" } else { "\r" };
        let line = format!("{start}filling volume: pass {} of 3...", k + 1);
        p.put_err(line.as_bytes());
        if k > 0 {
            let filled = out.voxels.as_deref_mut().ok_or(CRASHED)?;
            let n = last.len();
            last.copy_from_slice(&filled[..n]);
            filled.fill(0);
        }
        let mut grid = Grid::of(&mut out)?;
        let at = grid.place([0, 1, 2].map(|k| from[k].min(grid.e[k] - 1)));
        grid.v[at] = with as u8;
        spread(p, &last, &mut grid, threshold);
        if k == 1 {
            close_holes(&mut grid, &region, o.threshold);
        }
    }
    p.mri_bounding_box(&out, ON, &mut region)?;
    let mut grid = Grid::of(&mut out)?;
    close_holes(&mut grid, &region, o.threshold);
    let slice = (grid.e[0] * grid.e[1]) as usize;
    let end = grid.v.len() - slice;
    grid.v[..slice].fill(0);
    grid.v[end..].fill(0);
    p.put_err(b"done.\n");
    Ok(out)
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
    for side in [1, 0] {
        if o.only[1 - side] {
            continue;
        }
        p.put_err(format!("filling {} hemisphere...\n", names[side]).as_bytes());
        fills[side] = Some(fill_side(p, o, m, seeds[side], o.values[side], false)?);
    }
    for side in [1, 0] {
        if let Some(fill) = &mut fills[side] {
            let line = format!(
                "filling degenerate {} hemisphere surface locations...\n",
                names[side]
            );
            p.put_err(line.as_bytes());
            degenerate(p, fill, o.values[side])?;
        }
    }
    if o.only != [false; 2] && p.mode().reproduce() {
        p.note(&FS_1301, "FreeSurfer's crash");
        return Err(CRASHED);
    }
    for side in [1, 0] {
        if let Some(fill) = fills[side].take() {
            p.put_err(format!("refilling {} hemisphere...\n", names[side]).as_bytes());
            let again = fill_side(p, o, &fill, seeds[side], o.values[side], true)?;
            fills[side] = Some(again);
        } else {
            p.note(&FS_1301, "the side left out is not refilled");
        }
    }
    p.put_err(b"combining hemispheres...\n");
    match fills {
        [Some(right), Some(left)] => join(p, o, right, left, seeds),
        [Some(one), None] | [None, Some(one)] => Ok(one),
        [None, None] => p.mri_clone_new(m),
    }
}

/// The voxels that touch each other only by an edge or a corner joined.
fn degenerate(p: &mut Process, m: &mut Mri, value: i32) -> Result<(), Stop> {
    let mut fill = Grid::of(m)?;
    let [w, h, d] = fill.e;
    loop {
        let mut filled = 0;
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let block = Block { at: [x, y, z] };
                    while block.on(&fill) && block.changes(&fill) > 0 {
                        if !block.mend(&mut fill, value as u8) {
                            break;
                        }
                        filled += 1;
                    }
                }
            }
        }
        p.put_err(format!("{filled} voxels filled\n").as_bytes());
        if filled == 0 {
            return Ok(());
        }
    }
}

/// Two voxels of each axis.
struct Block {
    at: [i32; 3],
}

impl Block {
    fn voxels(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        (0..8).map(|n| {
            [
                self.at[0] + (n & 1),
                self.at[1] + (n >> 1 & 1),
                self.at[2] + (n >> 2),
            ]
        })
    }

    /// Whether two to six of its voxels are on.
    fn on(&self, fill: &Grid<'_>) -> bool {
        let n = self.voxels().filter(|&v| fill.at(v) != 0).count();
        (2..=6).contains(&n)
    }

    /// A voxel's difference to the one across the block along an axis, as the far one less the near.
    fn across(&self, fill: &Grid<'_>, v: [i32; 3], axis: usize) -> i32 {
        let mut other = v;
        other[axis] = 2 * self.at[axis] + 1 - v[axis];
        let (a, b) = (i32::from(fill.at(v)), i32::from(fill.at(other)));
        if v[axis] == self.at[axis] {
            b - a
        } else {
            a - b
        }
    }

    /// How often, along an axis, the difference of a voxel that is off is the opposite of the one kept:
    /// the last such voxel's before a change (0 where it had none).
    fn changes_along(&self, fill: &Grid<'_>, axis: usize) -> i32 {
        let (mut kept, mut n) = (0, 0);
        for v in self.voxels().filter(|&v| i32::from(fill.at(v)) < ON) {
            let d = self.across(fill, v, axis).signum();
            if d * kept < 0 {
                n += 1;
            } else {
                kept = d;
            }
        }
        n
    }

    fn changes(&self, fill: &Grid<'_>) -> i32 {
        self.changes_along(fill, 0) + self.changes_along(fill, 1)
    }

    /// Sets the voxel whose blocks have the fewest changes then; false when there is none.
    fn mend(&self, fill: &mut Grid<'_>, value: u8) -> bool {
        // (the first axis with a change is mended, by a voxel with a difference along it)
        let axis = usize::from(self.changes_along(fill, 0) == 0);
        let mut best: Option<([i32; 3], i32)> = None;
        for v in self.voxels().collect::<Vec<_>>() {
            if i32::from(fill.at(v)) >= ON || self.across(fill, v, axis) == 0 {
                continue;
            }
            if (0..3).any(|k| v[k] >= fill.e[k]) {
                continue;
            }
            let k = fill.place(v);
            let before = std::mem::replace(&mut fill.v[k], value);
            let around = (0..8).map(|n| Block {
                at: [v[0] - (n & 1), v[1] - (n >> 1 & 1), v[2] - (n >> 2)],
            });
            let n = around.map(|b| b.changes(fill)).sum();
            fill.v[k] = before;
            if best.is_none_or(|(_, least)| n <= least) {
                best = Some((v, n));
            }
        }
        if let Some((v, _)) = best {
            let k = fill.place(v);
            fill.v[k] = value;
        }
        best.is_some()
    }
}

/// The larger of the two fills; where they meet, each voxel goes to the side of most around it.
fn join(
    p: &mut Process,
    o: &Options,
    mut right: Mri,
    mut left: Mri,
    seeds: [[i32; 3]; 2],
) -> Result<Mri, Stop> {
    let mut out = p.mri_clone_new(&left)?;
    let to = Grid::of(&mut out)?;
    let r = Grid::of(&mut right)?;
    let l = Grid::of(&mut left)?;
    let mut meet = None;
    for (k, v) in to.v.iter_mut().enumerate() {
        *v = r.v[k].max(l.v[k]);
        if meet.is_none() && i32::from(r.v[k]) >= ON && i32::from(l.v[k]) >= ON {
            meet = Some(k);
        }
    }
    let Some(first) = meet else {
        return Ok(out);
    };
    let values = [i32::from(r.v[first]), i32::from(l.v[first])];
    if values[0] == values[1] {
        p.note(&FS_1296, "an error");
        p.put_err(b"mri_fill: the two sides overlap and have one fill value\n");
        return Err(Stop::Exit(1));
    }
    p.put_err(b"using variable coefficient diffusion to correct hemispheric overlap...\n");
    let ambiguous = ((values[0] + values[1]) / 2) as u8;
    for (k, v) in to.v.iter_mut().enumerate() {
        if r.v[k] != 0 || l.v[k] != 0 {
            *v = ambiguous;
        }
    }
    let sides = [r, l];
    for side in 0..2 {
        for n in 0..343 {
            let step = [n % 7 - 3, n / 7 % 7 - 3, n / 49 - 3];
            let at = [0, 1, 2].map(|k| (seeds[side][k] + step[k]).clamp(0, to.e[k] - 1));
            let k = to.place(at);
            if to.v[k] == ambiguous {
                to.v[k] = values[side] as u8;
                sides[1 - side].v[k] = 0;
            }
        }
    }
    let [w, h, d] = to.e;
    let mut least = 26;
    loop {
        let (mut filled, mut left_over, mut most) = (0, 0, 0);
        // (equal counts go to the sides in turn, each pass from the left one on)
        let mut turn = 0;
        // (a pass looks at the voxels as the one before left them)
        let before = Grid {
            v: &mut to.v.to_vec(),
            e: to.e,
        };
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let k = to.place([x, y, z]);
                    if to.v[k] != ambiguous {
                        continue;
                    }
                    let mut n = [0; 2];
                    for a in 0..27 {
                        let v =
                            i32::from(before.at([x + a % 3 - 1, y + a / 3 % 3 - 1, z + a / 9 - 1]));
                        (0..2).for_each(|s| n[s] += i32::from(v == values[s]));
                    }
                    let largest = n[0].max(n[1]);
                    if largest < least {
                        left_over += 1;
                        most = most.max(largest);
                        continue;
                    }
                    let side = if n[0] == n[1] {
                        turn = 1 - turn;
                        turn
                    } else {
                        usize::from(n[1] > n[0])
                    };
                    to.v[k] = values[side] as u8;
                    sides[1 - side].v[k] = 0;
                    filled += 1;
                }
            }
        }
        if filled == 0 {
            p.put_err(format!("{least}:  {left_over} ambiguous voxels remaining\n").as_bytes());
            if left_over == 0 {
                break;
            }
            least = most.min(least);
        }
    }
    let _ = o;
    Ok(out)
}

/// §3.3.2: the voxels of a volume below the callosum's plane, from side to side.
pub(super) fn keep_below(p: &mut Process, callosum: &Mri, m: &mut Mri) -> Result<(), Stop> {
    let mut near = callosum.clone();
    for _ in 0..2 {
        p.mri_dilate(&mut near, Dst::Src)?;
    }
    let grid = Grid::of(&mut near)?;
    let to = Grid::of(m)?;
    let row = grid.e[0] as usize;
    for (line, to) in grid.v.chunks(row).zip(to.v.chunks_mut(row)) {
        if line.iter().all(|&v| v == 0) {
            to.fill(0);
        }
    }
    Ok(())
}

/// `find_pons`: the pons in a volume, in its coordinates, in the column that the callosum has in the
/// Talairach volume (the input's own is taken where FreeSurfer searches the input: FS-1294); none after
/// the line that says so.
pub(super) fn brainstem(
    p: &mut Process,
    m: &mut Mri,
    x: i32,
    closed: bool,
) -> Result<Option<[f64; 3]>, Stop> {
    let v = smallest_size(m);
    let low = |mm: f64| (mm / v).floor() as i32;
    let (thinnest, thickest) = (low(15.0), (35.0 / v).ceil() as i32);
    let (height, delta, least, rows) = (low(25.0), low(6.0), low(8.0), low(3.0));
    let text = format!(
        "brainstem (min, max) thickness = ({thinnest},{thickest})\nbrainstem min height = {height}\n\
         min_delta_thickness = {delta}\nmin_cont_brainstem_thickness = {least}\nmin_cont_brainstem_height = {rows}\n"
    );
    p.put_err(text.as_bytes());
    let made = p.mri_extract_plane(
        m,
        Dst::New,
        larmorx_fs_core::volume::resample::orientation::SAGITTAL,
        x,
    )?;
    let VolOut::New(mut plane) = made else {
        return Err(super::alone::no_volume(p, "the pons' slice"));
    };
    // (the closed slice says where the brainstem begins; its contour is followed in the slice itself)
    let shut = match closed {
        true => match p.mri_close(&mut plane, Dst::New)? {
            VolOut::New(made) => Some(made),
            _ => None,
        },
        false => None,
    };
    // (a plane's columns are the slices, from the back to the front)
    let (w, h) = (plane.geom.width, plane.geom.height);
    let on = |z: i32, y: i32| byte(shut.as_ref().unwrap_or(&plane), [z, y, 0]) != 0;
    let run_at = |y: i32| -> Option<[i32; 2]> {
        let mut z = w - 1;
        while z >= 0 {
            if !on(z, y) {
                z -= 1;
                continue;
            }
            let front = z;
            while z >= 0 && on(z, y) {
                z -= 1;
            }
            let long = front - z;
            let enough = if closed { least } else { thinnest };
            if (enough..=thickest).contains(&long) {
                return Some([z + 1, front]);
            }
        }
        None
    };
    let mut start = None;
    let mut lines = 0;
    for y in (0..h).rev() {
        match run_at(y) {
            Some(run) => {
                lines += 1;
                if !closed || lines >= rows {
                    start = Some((y, run));
                    break;
                }
            }
            None => lines = 0,
        }
    }
    let Some((y0, [back, front])) = start else {
        p.error_printf(codes::BAD_PARM, b"could not find bottom of brainstem");
        return Ok(None);
    };
    let middle = back + (front + 1 - back) / 2;
    let mut n = 0;
    let made = p.mri_fill_fg(&mut plane, Dst::New, [middle, y0, 0], ON, 127, &mut n)?;
    let VolOut::New(blob) = made else {
        return Err(super::alone::no_volume(p, "the brainstem"));
    };
    let edge = |y: i32| (0..w).rev().find(|&z| byte(&blob, [z, y, 0]) != 0);
    // (the first line's front is the closed slice's, and is not itself looked at)
    let (mut y, mut farthest) = (y0, front);
    let front = loop {
        y -= 1;
        if y < 0 {
            p.error_printf(codes::BAD_PARM, b"could not find bottom of brainstem");
            return Ok(None);
        }
        let Some(z) = edge(y) else {
            y += 1;
            break edge(y).unwrap_or(front);
        };
        // (a step forward past every row before: the pons is in the row above, looked for from where the
        // step ends, which can lie outside it)
        if z - farthest >= delta && y0 - y > height {
            y = (y - 1).max(0);
            break z;
        }
        farthest = farthest.max(z);
        if farthest - z >= delta {
            break z;
        }
    };
    // (the thickness is the slice's own, voxels too dark for the brainstem's fill included)
    let mut z = front;
    while z >= 0 && byte(&plane, [z, y, 0]) != 0 && front - z < thickest {
        z -= 1;
    }
    let middle = z + 1 + (front - z) / 2;
    p.voxel_to_world(&mut m.geom, f64::from(x), f64::from(y), f64::from(middle))
        .map(Some)
}

/// `-topofix`: each side's surface without the places where it touches itself.
pub(super) fn fix_topology(
    p: &mut Process,
    _o: &Options,
    _reader: &mut Reader,
    _filled: &mut Mri,
    _norm: Option<&[u8]>,
) -> Result<(), Stop> {
    p.put_err(b"larmorx does not fix the fill's topology (mri_fill -topofix) yet\n");
    Err(Stop::Exit(1))
}
