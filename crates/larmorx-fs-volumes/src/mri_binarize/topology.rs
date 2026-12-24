// SPDX-License-Identifier: Apache-2.0
//! `--fix-vol-topo` (`specs/mri_binarize.md` §4): the mask grown until its surface is one sphere,
//! then taken back, as far as it stays one. A surface has 2 corners more than edges, less its
//! faces, when it is one sphere: they are counted, no surface is made (`crate::tessellation`).

use larmorx_core::defects::{FS_1021, FS_1022, FS_1027};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::CRASHED;
use crate::bits::{Bits, share};
use crate::tessellation;
use crate::voxels::{Reading, Values, encode};

/// The most dilations, erosions and erosions that keep the topology.
const MOST: i32 = 1000;
/// The neighbours by a face, for the library's erosion.
const FACE: i32 = 1;

/// A mask as it changes: sets of voxels where it holds two values, the volume itself otherwise.
enum Mask {
    /// The voxels that are on.
    Set(Bits),
    /// Voxels of other values too.
    Volume(Box<Mri>),
}

impl Mask {
    /// Whether both are the same set of voxels (of volumes: not asked).
    fn is_same(&self, other: &Mask) -> bool {
        matches!((self, other), (Mask::Set(a), Mask::Set(b)) if a == b)
    }
}

struct Fix {
    on: i32,
    threads: usize,
    /// How many times FreeSurfer has made the surface.
    surfaces: i32,
}

/// The volume with one sphere for its surface, from the volume's first frame.
pub(super) fn fix(p: &mut Process, mut m: Mri, on: i32, threads: usize) -> Result<Mri, Stop> {
    let mut f = Fix {
        on,
        threads,
        surfaces: 0,
    };
    let size = [m.geom.width, m.geom.height, m.geom.depth];
    // the voxels above a half
    let set = {
        let v = Values::of(&m).ok_or(CRASHED)?;
        Bits::of_values(size, &v, |v| v > 0.5)
    };
    let mut mask = Mask::Volume(Box::new(m.clone()));
    let mut euler = f.euler(p, &mask)?;
    if euler == 2 {
        if p.mode().fix() {
            p.note(&FS_1021, "the volume as it is");
            return Ok(m);
        }
        p.note(&FS_1021, "FreeSurfer's crash");
        return Err(CRASHED);
    }
    let one = on as f32;
    let two_values = Reading::of(p, &m, 0)?.all_of(threads, |v| v == 0.0 || v == one);
    if on >= 1 && m.nframes == 1 && two_values {
        mask = Mask::Set(set.clone());
    }
    let found = set.count();
    p.put_out(format!("Found {found} voxels in binseg\n").as_bytes());
    let at_edges = edges_of(&set);
    if at_edges > 0 {
        let text = format!(
            "WARNING: binseg has {at_edges} edge voxels. You may want to add some padding if results are not good\n"
        );
        p.put_out(text.as_bytes());
    }

    p.put_out(b"\nDilating ============================\n");
    let mut n = 0;
    // (steps that change nothing any more are counted, not made)
    let mut still = false;
    while euler != 2 {
        n += 1;
        if n > MOST {
            p.put_out(format!("ERROR: number of dilations > ndilationsmax={MOST}\n").as_bytes());
            return Err(super::no_volume(p, "--fix-vol-topo"));
        }
        p.put_out(format!("dilate n={n} eno={euler}\n").as_bytes());
        if !still {
            still = f.dilate(p, &mut mask)?;
        }
        euler = f.euler_unless(still, p, &mask, euler)?;
    }
    p.put_out(b"  no defects found, breaking from dilation\n");

    p.put_out(b"\nEroding ============================\n");
    // the voxels that stay on
    let mut kept = set.clone();
    let first = first_of(&set);
    if p.mode().reproduce()
        && let Some(at) = first
    {
        kept.clear(at);
    }
    let (mut n, mut still) = (0, false);
    loop {
        n += 1;
        p.put_out(format!("erode n={n} eno={euler}\n").as_bytes());
        if n > MOST {
            p.put_out(format!("  WARNING: number of erodes > nerodesmax={MOST}\n").as_bytes());
            break;
        }
        if still {
            euler = f.euler_unless(true, p, &mask, euler)?;
            continue;
        }
        let less = f.erode(p, &mask, &kept, first)?;
        still = less.is_same(&mask);
        let e = f.euler_unless(still, p, &less, euler)?;
        if e != 2 {
            p.put_out(b"  defects found, breaking from erode, and reverting to previous\n");
            break;
        }
        (mask, euler) = (less, e);
    }

    p.put_out(b"\nTopoEroding ============================\n");
    let mut n = 0;
    loop {
        n += 1;
        if n > MOST {
            p.put_out(format!("  WARNING: number of topoerodes > max={MOST}\n").as_bytes());
            break;
        }
        let hits = f.topological(p, &mut mask, &set, &m)?;
        let e = f.euler(p, &mask)?;
        p.put_out(format!("n={n} nhits = {hits} eno={e}\n").as_bytes());
        if hits == 0 {
            break;
        }
    }
    match mask {
        Mask::Set(set) => {
            let on = encode(m.kind, one).ok_or(CRASHED)?;
            let size = m.bytes_per_vox as usize;
            let voxels = m.voxels.as_deref_mut().ok_or(CRASHED)?;
            voxels.fill(0);
            for k in set.places() {
                voxels[k * size..][..size].copy_from_slice(&on[..size]);
            }
            Ok(m)
        }
        Mask::Volume(v) => Ok(*v),
    }
}

impl Fix {
    /// [`Fix::euler`], or the number known for a mask that did not change.
    fn euler_unless(
        &mut self,
        known: bool,
        p: &mut Process,
        mask: &Mask,
        euler: i64,
    ) -> Result<i64, Stop> {
        if known {
            self.one_more(p);
            return Ok(euler);
        }
        self.euler(p, mask)
    }

    fn one_more(&mut self, p: &mut Process) {
        self.surfaces += 1;
        if self.surfaces == 32 {
            p.note(&FS_1027, "the surfaces are counted, none is kept");
        }
    }

    /// The Euler number of the mask's surface.
    fn euler(&mut self, p: &mut Process, mask: &Mask) -> Result<i64, Stop> {
        self.one_more(p);
        let own;
        let set = match mask {
            Mask::Set(set) => set,
            Mask::Volume(m) => {
                let on = self.on as f32;
                let v = Values::of(m).ok_or(CRASHED)?;
                own = Bits::of_values(extent(m), &v, |v| v == on);
                &own
            }
        };
        let parts = tessellation::count(set, self.threads);
        if !tessellation::fits(parts) {
            tessellation::tessellate(p, set)?;
        }
        Ok(parts.euler())
    }

    /// The mask with its neighbours by a face, but for the volume's faces, which are off; whether
    /// it is as it was.
    fn dilate(&self, p: &mut Process, mask: &mut Mask) -> Result<bool, Stop> {
        let mut same = false;
        match mask {
            Mask::Set(set) => {
                let mut more = by_faces(set, self.threads, |w, [a, b, c, d, e, f]| {
                    w | a | b | c | d | e | f
                });
                clear_edges(&mut more);
                same = more == *set;
                *set = more;
            }
            Mask::Volume(m) => {
                let made = p.mri_dilate6(m, Dst::New)?;
                super::replace(m, made);
                let made = p.mri_set_edges(m, 0.0, Dst::Src)?;
                super::replace(m, made);
            }
        }
        Ok(same)
    }

    /// The mask without the voxels that have a neighbour by a face that is off or outside; `kept`'s
    /// stay. (FreeSurfer forgets the first of them, FS-1022.)
    fn erode(
        &self,
        p: &mut Process,
        mask: &Mask,
        kept: &Bits,
        first: Option<[i32; 3]>,
    ) -> Result<Mask, Stop> {
        let mut less = match mask {
            Mask::Set(set) => Mask::Set(by_faces(set, self.threads, |w, [a, b, c, d, e, f]| {
                w & a & b & c & d & e & f
            })),
            Mask::Volume(m) => {
                let mut m = m.clone();
                match p.mri_erode_nn(&mut m, Dst::New, FACE, 1)? {
                    VolOut::New(less) => Mask::Volume(Box::new(less)),
                    _ => return Err(super::no_volume(p, "--fix-vol-topo")),
                }
            }
        };
        let gone = first.is_some_and(|at| match &less {
            Mask::Set(set) => !set.has(at),
            Mask::Volume(m) => {
                let [w, h, _] = extent(m);
                let k = at[0] + w * (at[1] + h * at[2]);
                Values::of(m).is_some_and(|v| {
                    let mut one = [0.0];
                    v.read(k as usize, &mut one);
                    one[0] != self.on as f32
                })
            }
        });
        if gone {
            let what = if p.mode().fix() {
                "the first voxel kept as the others"
            } else {
                "the first voxel taken away"
            };
            p.note(&FS_1022, what);
        }
        match &mut less {
            Mask::Set(set) => set.join(kept),
            Mask::Volume(m) => {
                let [w, h, _] = extent(m);
                for k in kept.places() {
                    let k = k as i32;
                    p.mri_set_vox_val(m, k % w, k / w % h, k / w / h, 0, self.on as f32, 0)?;
                }
            }
        }
        Ok(less)
    }

    /// The voxels of the mask's surface taken away one after the other where the surface keeps its
    /// shape, `kept`'s aside: how many.
    fn topological(
        &self,
        p: &mut Process,
        mask: &mut Mask,
        kept: &Bits,
        kept_volume: &Mri,
    ) -> Result<i32, Stop> {
        let set = match mask {
            Mask::Set(set) => set,
            Mask::Volume(m) => return p.mri_vol_topo_erode_one(m, Some(kept_volume)),
        };
        // the surface's voxels, in FreeSurfer's order: columns outermost
        let mut inner = by_faces(set, self.threads, |w, [a, b, c, d, e, f]| {
            w & a & b & c & d & e & f
        });
        inner.join(kept);
        let mut there = set.clone();
        let words = there.words_mut().iter_mut().zip(inner.words());
        words.for_each(|(w, i)| *w &= !i);
        clear_edges(&mut there);
        let [w, h, _] = set.size.map(|n| n as usize);
        let mut order: Vec<[u16; 3]> = there
            .places()
            .map(|k| [k % w, k / w % h, k / w / h].map(|n| n as u16))
            .collect();
        order.sort_unstable();
        let changes = Changes::new();
        let mut gone = 0;
        for at in order {
            let at = at.map(i32::from);
            if changes.of(set, at) == 0 {
                set.clear(at);
                gone += 1;
            }
        }
        Ok(gone)
    }
}

/// How a voxel changes the Euler number of a surface it is added to: the sum over the eight cubes
/// of voxels that it is a corner of, each one's part by its seven other voxels.
struct Changes {
    /// In quarters: a face belongs to four cubes, an edge to two.
    parts: [i8; 128],
}

impl Changes {
    fn new() -> Changes {
        // the voxels of a cube: bit `n - 1` that of the steps `n` (1 a column, 2 a row, 4 a slice)
        let parts = std::array::from_fn(|on: usize| {
            let is_on = |n: usize| on >> (n - 1) & 1 != 0;
            let mut change = 0;
            for n in 1..8usize {
                let others: Vec<bool> = (1..8).filter(|&m| m & n == m).map(is_on).collect();
                let (all, none) = (others.iter().all(|&v| v), !others.iter().any(|&v| v));
                change += match n.count_ones() {
                    1 => i8::from(none) - i8::from(all),
                    2 => 2 * (i8::from(all) - i8::from(none)),
                    _ => 4 * (i8::from(none) - i8::from(all)),
                };
            }
            change
        });
        Changes { parts }
    }

    /// For a voxel that is not on the volume's faces.
    fn of(&self, set: &Bits, [x, y, z]: [i32; 3]) -> i32 {
        // the three voxels of each of the nine rows around it
        let mut rows = [0u32; 9];
        for (k, row) in rows.iter_mut().enumerate() {
            let k = k as i32;
            *row = set.three(x, y - 1 + k % 3, z - 1 + k / 3);
        }
        let mut sum = 0;
        for n in 0..8usize {
            let [dx, dy, dz] = [2 * (n & 1), 2 * (n >> 1 & 1), 2 * (n >> 2)];
            // a row's voxel beside the middle one, and the middle one
            let pair = |row: u32| (row >> 1 & 1) << 1 | (row >> dx & 1);
            let [own, y_row, z_row, both] = [
                rows[3 + 1],
                rows[3 + dy],
                rows[3 * dz + 1],
                rows[3 * dz + dy],
            ]
            .map(pair);
            // (steps 1: the own row's; 2, 3: the next row's; 4, 5 and 6, 7: the next slice's)
            let two = |p: u32| (p >> 1) | (p & 1) << 1;
            let on = (own & 1) | two(y_row) << 1 | two(z_row) << 3 | two(both) << 5;
            sum += i32::from(self.parts[on as usize]);
        }
        sum / 4
    }
}

fn extent(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

/// Each voxel's word from its own and its six neighbours' by a face (off outside the volume).
fn by_faces(set: &Bits, threads: usize, f: impl Fn(u64, [u64; 6]) -> u64 + Sync) -> Bits {
    let mut out = Bits::none(set.size);
    let row = set.words_of_row();
    let slice = row * set.size[1].max(0) as usize;
    if slice == 0 {
        return out;
    }
    // (a voxel moved past the end of its row is no voxel)
    let last = u64::MAX >> (63 - (set.size[0].max(1) as u32 - 1) % 64);
    let slices: Vec<_> = out.words_mut().chunks_mut(slice).enumerate().collect();
    share(threads, slices, |(z, to)| {
        let z = z as i32;
        for (y, line) in to.chunks_mut(row).enumerate() {
            let y = y as i32;
            for (k, w) in line.iter_mut().enumerate() {
                let near = |d: [i32; 3]| set.word(k, [d[0], y + d[1], z + d[2]]);
                *w = f(
                    near([0; 3]),
                    [
                        near([-1, 0, 0]),
                        near([1, 0, 0]),
                        near([0, -1, 0]),
                        near([0, 1, 0]),
                        near([0, 0, -1]),
                        near([0, 0, 1]),
                    ],
                );
            }
            line[row - 1] &= last;
        }
    });
    out
}

/// The voxels of the volume's faces off.
fn clear_edges(set: &mut Bits) {
    let [w, h, d] = set.size.map(|n| n.max(0) as usize);
    let row = set.words_of_row();
    if w * h * d == 0 {
        return;
    }
    for (k, line) in set.words_mut().chunks_mut(row).enumerate() {
        let (y, z) = (k % h, k / h);
        if y == 0 || z == 0 || y == h - 1 || z == d - 1 {
            line.fill(0);
        } else {
            line[0] &= !1;
            line[(w - 1) / 64] &= !(1 << ((w - 1) % 64));
        }
    }
}

/// The set's voxels on the volume's faces.
fn edges_of(set: &Bits) -> u64 {
    let mut inner = set.clone();
    clear_edges(&mut inner);
    set.count() - inner.count()
}

/// The set's first voxel, columns outermost.
fn first_of(set: &Bits) -> Option<[i32; 3]> {
    let [w, h, _] = set.size.map(|n| n as usize);
    let at = |k: usize| [k % w, k / w % h, k / w / h].map(|n| n as i32);
    set.places().map(at).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each voxel's change is the difference of the two surfaces' numbers.
    #[test]
    fn a_voxel_changes_the_number_as_counted() {
        let size = [5, 5, 5];
        let noise = |k: u64| k.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
        let changes = Changes::new();
        for seed in 0..400u64 {
            let bytes: Vec<u8> = (0..125)
                .map(|k| (noise(1 + k + 131 * seed) % 5 < 1 + seed % 4) as u8)
                .collect();
            let mut set = Bits::of(size, &bytes, |v| v != 0);
            // (a surface's faces lie inside the volume: the voxels at its faces are off)
            clear_edges(&mut set);
            let at = [2, 2, 2];
            set.clear(at);
            let without = tessellation::count(&set, 1).euler();
            let change = changes.of(&set, at);
            set.set(at);
            let with = tessellation::count(&set, 1).euler();
            assert_eq!(i64::from(change), with - without, "{seed}");
        }
    }
}
