// SPDX-License-Identifier: Apache-2.0
//! The configurations by which a label's surface touches itself, taken away (`specs/mri_pretess.md` §3.1 to
//! §3.3): `mri_pretess`, and `mri_fill -topofix` with a flag of its own at each line's end
//! (`specs/mri_fill.md` §6).

use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use crate::bits::{Bits, Step, plus};
use crate::voxels::Reading;

/// The most iterations.
const ITERATIONS: i32 = 100;

/// The removals of a label's configurations, and what they say.
pub struct Removals<'a> {
    norm: Reading<'a>,
    size: [i32; 3],
    /// Whether the corners are removed too.
    pub corners: bool,
    /// How often each removal ran: they number their messages.
    calls: [i32; 3],
    /// Of a side of a fill: whether the other side has the same value. Each line ends with a flag then.
    sides: Option<bool>,
}

/// What the iterations did.
#[derive(Clone, Copy, Debug, Default)]
pub struct Removed {
    pub voxels: i32,
    /// The iterations in which a pass of the corners' removal ended with its flag set.
    pub flagged: i32,
}

impl<'a> Removals<'a> {
    /// By the intensities of a volume of the label's extent.
    pub fn of(p: &mut Process, norm: &'a Mri, sides: Option<bool>) -> Result<Removals<'a>, Stop> {
        let g = &norm.geom;
        Ok(Removals {
            norm: Reading::of(p, norm, 0)?,
            size: [g.width, g.height, g.depth],
            corners: true,
            calls: [0; 3],
            sides,
        })
    }

    /// The three removals in turn until they set no voxel.
    pub fn run(&mut self, p: &mut Process, bits: &mut Bits) -> Removed {
        let mut all = Removed::default();
        for _ in 0..ITERATIONS {
            let mut set = self.edges(p, bits);
            if self.corners {
                let (n, flagged) = self.corners(p, bits);
                set += n;
                all.flagged += i32::from(flagged);
            }
            set += self.background_corners(p, bits);
            all.voxels += set;
            if set == 0 {
                break;
            }
        }
        all
    }

    fn at(&self, [x, y, z]: [i32; 3]) -> f32 {
        self.norm
            .at((x + self.size[0] * (y + self.size[1] * z)) as usize)
    }

    /// The `which`th removal: its directions, each run by `direction` with a function that prints its passes (their
    /// voxels, their flag); the voxels set, and whether a pass ended with its flag set.
    fn removal<const N: usize>(
        &mut self,
        p: &mut Process,
        which: usize,
        tags: [&str; N],
        mut direction: impl FnMut(&Self, usize, &mut dyn FnMut(i32, bool)),
    ) -> (i32, bool) {
        self.calls[which] += 1;
        p.put_err(format!("\nIteration Number : {}", self.calls[which]).as_bytes());
        let (mut total, mut flagged) = (0, false);
        for (k, tag) in tags.into_iter().enumerate() {
            let (mut number, mut so_far) = (0, 0);
            direction(self, k, &mut |count, flag| {
                number += 1;
                so_far += count;
                total += count;
                flagged |= flag;
                let mut line = format!(
                    "\npass {number:3} ({tag}): {count:3} found - {so_far:3} modified     |    TOTAL: {total:3}"
                );
                if self.sides.is_some() {
                    line += &format!("  (PBM={})", i32::from(flag));
                }
                p.put_err(line.as_bytes());
            });
        }
        (total, flagged)
    }

    /// §3.1: two voxels of the label that share an edge only: the brighter of the two voxels between
    /// them.
    fn edges(&mut self, p: &mut Process, bits: &mut Bits) -> i32 {
        const DIRECTIONS: [(&str, Step, Step, Step); 6] = [
            ("xy+", [1, 1, 0], [0, 1, 0], [1, 0, 0]),
            ("xy-", [-1, 1, 0], [0, 1, 0], [-1, 0, 0]),
            ("yz+", [0, 1, 1], [0, 1, 0], [0, 0, 1]),
            ("yz-", [0, 1, -1], [0, 1, 0], [0, 0, -1]),
            ("xz+", [1, 0, 1], [1, 0, 0], [0, 0, 1]),
            ("xz-", [-1, 0, 1], [-1, 0, 0], [0, 0, 1]),
        ];
        let tags = DIRECTIONS.map(|d| d.0);
        let removed = self.removal(p, 0, tags, |s, k, pass| {
            let (_, d, a, b) = DIRECTIONS[k];
            bits.passes(
                d,
                |read| read([0; 3]) & read(d) & !read(a) & !read(b),
                |bits, at| {
                    let [a, b] = [plus(at, a), plus(at, b)];
                    bits.set(if s.at(a) > s.at(b) { a } else { b });
                    1
                },
                |n| pass(n, false),
            );
        });
        removed.0
    }

    /// §3.2: two voxels of the label that share a corner only: the brightest of the six ways between
    /// them.
    fn corners(&mut self, p: &mut Process, bits: &mut Bits) -> (i32, bool) {
        let same = self.sides == Some(true);
        self.removal(p, 1, ["+++"; 4], |s, k, pass| {
            let [sy, sz] = CORNERS[k];
            let [x, y, z] = [[1, 0, 0], [0, sy, 0], [0, 0, sz]];
            let [xy, xz, yz] = [[1, sy, 0], [1, 0, sz], [0, sy, sz]];
            let flag = std::cell::Cell::new(false);
            bits.passes(
                [1, sy, sz],
                |read| {
                    let ends = read([0; 3]) & read([1, sy, sz]);
                    if ends == 0 {
                        return 0;
                    }
                    let [x, y, z] = [x, y, z].map(read);
                    let [xy, xz, yz] = [xy, xz, yz].map(read);
                    ends & !(x & (xy | xz)) & !(y & (yz | xy)) & !(z & (xz | yz))
                },
                |bits, at| {
                    let ways = [(x, xy), (x, xz), (y, yz), (y, xy), (z, xz), (z, yz)];
                    let ways = ways.map(|(a, b)| [plus(at, a), plus(at, b)]);
                    // (of a fill whose sides have one value: a way through a voxel that has it is passed over,
                    // unless every way is one)
                    let taken = |way: &[Step; 2]| same && way.iter().any(|&v| bits.has(v));
                    let every = same && ways.iter().all(taken);
                    flag.set(every);
                    let ways = ways.iter().filter(|way| every || !taken(way));
                    let mut ways = ways.map(|way| (s.at(way[0]) + s.at(way[1]), *way));
                    let Some(first) = ways.next() else { return 0 };
                    let best =
                        ways.fold(first, |best, way| if way.0 > best.0 { way } else { best });
                    let mut set = 0;
                    for voxel in best.1 {
                        if !bits.has(voxel) {
                            bits.set(voxel);
                            set += 1;
                        }
                    }
                    set
                },
                |n| pass(n, flag.get()),
            );
        })
    }

    /// §3.3: two voxels outside the label that share a corner only: the brighter of the two.
    fn background_corners(&mut self, p: &mut Process, bits: &mut Bits) -> i32 {
        let removed = self.removal(p, 2, ["++", "+-", "--", "-+"], |s, k, pass| {
            let [sy, sz] = CORNERS[k];
            let corner = [1, sy, sz];
            bits.passes(
                corner,
                |read| {
                    let between = read([1, 0, 0]) & read([1, sy, 0]) & read([0, sy, 0]);
                    if between == 0 {
                        return 0;
                    }
                    between & read([0, sy, sz]) & read([1, 0, sz]) & !read([0; 3]) & !read(corner)
                },
                |bits, at| {
                    let other = plus(at, corner);
                    bits.set(if s.at(at) > s.at(other) { at } else { other });
                    1
                },
                |n| pass(n, false),
            );
        });
        removed.0
    }
}

/// The directions of the corners' diagonals in rows and slices.
const CORNERS: [[i32; 2]; 4] = [[1, 1], [1, -1], [-1, -1], [-1, 1]];
