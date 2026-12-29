// SPDX-License-Identifier: Apache-2.0
//! How many rows of neighbours the pass over a sphere's distances fetches at a time (`larmorx_fs_surf::globe::pairs`), on data made up:
//! packs of sixteen vertices with 76 rows each, the lists as long as a head's (57 MB), so that they come from the memory. `first`: every
//! row fetched, then all turned, then the sums, the greatest square kept as floats (the way until 2026-12-28); `whole`: the same, the
//! greatest kept as whole numbers; a number: so many rows at a time. The least time of the rounds and the one a quarter of them were
//! below, nanoseconds a row, the variants in turns; the last column shows that every variant's sums have the same bits.
//! `pair_rows [rounds]`
#![allow(clippy::needless_range_loop)]

use std::time::Instant;

use larmorx_core::wide::{self, Kernel};

const L: usize = 16;
const ROWS: usize = 76;
const PACKS: usize = 260;
const COPIES: usize = 25;
type Four = [f32; 4];
type Row = [f32; L];
type Places = [u16; L];
type Near = [Four; 1 << 16];

#[derive(Clone, Copy)]
struct Sums {
    squares: Row,
    sizes: Row,
    by: Row,
    far_squares: Row,
    pull: [Row; 3],
    far: Row,
    far_bits: [u32; L],
}

const NONE: Sums = Sums {
    squares: [0.0; L],
    sizes: [0.0; L],
    by: [0.0; L],
    far_squares: [0.0; L],
    pull: [[0.0; L]; 3],
    far: [0.0; L],
    far_bits: [0; L],
};

#[inline(always)]
fn each(a: Row, b: Row, f: impl Fn(f32, f32) -> f32) -> Row {
    let mut r = [0f32; L];
    for i in 0..L {
        r[i] = f(a[i], b[i]);
    }
    r
}

#[inline(always)]
fn add(a: Row, b: Row) -> Row {
    each(a, b, |x, y| x + y)
}

#[inline(always)]
fn sub(a: Row, b: Row) -> Row {
    each(a, b, |x, y| x - y)
}

#[inline(always)]
fn mul(a: Row, b: Row) -> Row {
    each(a, b, |x, y| x * y)
}

struct Lists {
    fours: Vec<Four>,
    q: [Vec<f32>; 3],
}

impl Lists {
    fn of(rows: usize) -> Lists {
        Lists {
            fours: vec![[0.0; 4]; rows * L],
            q: [(); 3].map(|()| vec![0.0; rows * L]),
        }
    }

    #[inline(always)]
    fn fill(&mut self, at: &Near, places: &[Places]) {
        let n = places.len() * L;
        for (to, &i) in self.fours[..n].iter_mut().zip(places.as_flattened()) {
            *to = at[usize::from(i)];
        }
        let [x, y, z] = self.q.each_mut().map(|l| &mut l[..n]);
        for i in 0..n {
            x[i] = self.fours[i][0];
            y[i] = self.fours[i][1];
            z[i] = self.fours[i][2];
        }
    }

    #[inline(always)]
    fn row(&self, r: usize) -> [Row; 3] {
        let of = |v: &[f32]| v.as_chunks::<L>().0[r];
        [of(&self.q[0]), of(&self.q[1]), of(&self.q[2])]
    }
}

#[inline(always)]
fn one<const PULL: bool, const BITS: bool>(s: &mut Sums, q: [Row; 3], p: [Row; 3], wanted: &Row) {
    let y = [sub(q[0], p[0]), sub(q[1], p[1]), sub(q[2], p[2])];
    let x = add(add(mul(y[0], y[0]), mul(y[1], y[1])), mul(y[2], y[2]));
    let c = each(x, x, |x, _| x.sqrt());
    let e = sub(c, *wanted);
    s.squares = add(s.squares, mul(e, e));
    s.by = add(s.by, mul(e, c));
    s.far_squares = add(s.far_squares, mul(c, c));
    if BITS {
        for i in 0..L {
            s.far_bits[i] = s.far_bits[i].max(x[i].to_bits());
        }
    } else {
        s.far = each(s.far, x, |a, b| if a > b { a } else { b });
    }
    if PULL {
        let by = each(e, c, |e, c| e / if c > 1e-15 { c } else { 1e-15 });
        for k in 0..3 {
            s.pull[k] = add(s.pull[k], mul(y[k], by));
        }
    } else {
        s.sizes = add(s.sizes, each(e, e, |e, _| e.abs()));
    }
}

/// Every pack's sums, `ahead` rows at a time.
struct Pass<'a, const PULL: bool, const BITS: bool> {
    at: &'a Near,
    own: &'a [Places],
    near: &'a [Places],
    wanted: &'a [Row],
    ahead: usize,
    out: &'a mut Vec<Sums>,
}

impl<const PULL: bool, const BITS: bool> Kernel for Pass<'_, PULL, BITS> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let mut some = Lists::of(self.ahead);
        let rows = self
            .near
            .chunks_exact(ROWS)
            .zip(self.wanted.chunks_exact(ROWS));
        for (own, (near, wanted)) in self.own.iter().zip(rows) {
            some.fill(self.at, std::slice::from_ref(own));
            let p = some.row(0);
            let mut s = NONE;
            for (near, wanted) in near.chunks(self.ahead).zip(wanted.chunks(self.ahead)) {
                some.fill(self.at, near);
                for (r, wanted) in wanted.iter().enumerate() {
                    one::<PULL, BITS>(&mut s, some.row(r), p, wanted);
                }
            }
            self.out.push(s);
        }
    }
}

/// The bits of the sums, folded.
fn folded(all: &[Sums]) -> u64 {
    let rows = |s: &Sums| {
        [
            s.squares,
            s.sizes,
            s.by,
            s.far_squares,
            s.pull[0],
            s.pull[1],
            s.pull[2],
        ]
    };
    (all.iter().flat_map(rows).flatten()).fold(0, |h, x| h.rotate_left(7) ^ u64::from(x.to_bits()))
}

fn main() {
    let rounds = std::env::args()
        .nth(1)
        .map_or(40, |a| a.parse().expect("a count"));
    let mut z = 1u64;
    let mut random = |n: u64| {
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        z % n
    };
    let place = |i: usize| [1.0, (i % 90) as f32 * 1e-3, (i / 90) as f32 * 1e-3, 0.0];
    let at: Box<Near> = (0..1 << 16)
        .map(place)
        .collect::<Vec<Four>>()
        .into_boxed_slice()
        .try_into()
        .expect("as many");
    let middle = |pack: usize, i: usize| (500 + 16 * pack + i) as u64;
    let own: Vec<Places> = (0..PACKS)
        .map(|k| std::array::from_fn(|i| middle(k, i) as u16))
        .collect();
    let mut near: Vec<Places> = Vec::new();
    let mut wanted: Vec<Row> = Vec::new();
    for r in 0..PACKS * ROWS {
        near.push(std::array::from_fn(|i| {
            (middle(r / ROWS, i) + 90 * random(6) + random(6)) as u16
        }));
        wanted.push(std::array::from_fn(|_| random(1000) as f32 * 7e-6));
    }
    let (near, wanted) = (near.repeat(COPIES), wanted.repeat(COPIES));
    let variants = [
        ("first", ROWS, false),
        ("whole", ROWS, true),
        ("4", 4, true),
        ("6", 6, true),
        ("8", 8, true),
        ("12", 12, true),
        ("16", 16, true),
        ("24", 24, true),
    ];
    for width in wide::widths() {
        for pull in [false, true] {
            let mut told = vec![(Vec::new(), 0u64); variants.len()];
            for _ in 0..rounds {
                for (&(_, ahead, bits), (times, sum)) in variants.iter().zip(&mut told) {
                    let mut out = Vec::with_capacity(PACKS * COPIES);
                    let start = Instant::now();
                    let packs = near.chunks_exact(PACKS * ROWS);
                    for (near, wanted) in packs.zip(wanted.chunks_exact(PACKS * ROWS)) {
                        macro_rules! run {
                            ($pull:literal, $bits:literal) => {
                                wide::run_at(
                                    width,
                                    Pass::<$pull, $bits> {
                                        at: &at,
                                        own: &own,
                                        near,
                                        wanted,
                                        ahead,
                                        out: &mut out,
                                    },
                                )
                            };
                        }
                        match (pull, bits) {
                            (false, false) => run!(false, false),
                            (false, true) => run!(false, true),
                            (true, false) => run!(true, false),
                            (true, true) => run!(true, true),
                        }
                    }
                    times.push(start.elapsed().as_secs_f64() * 1e9 / near.len() as f64);
                    *sum = folded(&out);
                }
            }
            println!(
                "{width:?}, {}",
                if pull { "the pull" } else { "the energy" }
            );
            for ((name, ..), (times, sum)) in variants.iter().zip(&mut told) {
                times.sort_by(f64::total_cmp);
                let quarter = times[times.len() / 4];
                println!("  {name:6} {:6.2} {quarter:6.2}  {sum:016x}", times[0]);
            }
        }
    }
}
