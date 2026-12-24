// SPDX-License-Identifier: Apache-2.0
//! `fs-surf-layouts <surface> <passes>` (`THREADS`, 1): a vector per vertex averaged over the first ring (`specs/freesurfer-surfio.md` §104.1)
//! in the layouts larmorx-fs-surf was chosen from: columns, fours, along a curve, runs by the number of neighbours, tiles; the fastest
//! of three, milliseconds a pass, and whether the bits are the same. README.md has the table.
use larmorx_core::{
    defects::UpstreamDefects,
    wide::{self, Kernel},
};
use larmorx_fs_core::{Environment, Process};
use larmorx_fs_surf::{Mesh, mesh::Order, read};
use std::time::Instant;
type V = [f32; 4];
fn best(n: usize, mut f: impl FnMut()) -> f64 {
    (0..n)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1e3
        })
        .fold(1e9, f64::min)
}
struct Rows<'a> {
    start: &'a [u32],
    items: &'a [u32],
    from: &'a [V],
    to: &'a mut [V],
    first: usize,
}
impl Kernel for Rows<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const B: usize>(self) {
        for (k, to) in self.to.iter_mut().enumerate() {
            let v = self.first + k;
            let l = &self.items[self.start[v] as usize..self.start[v + 1] as usize];
            let mut s = self.from[v];
            for &n in l {
                let p = &self.from[n as usize];
                for c in 0..4 {
                    s[c] += p[c];
                }
            }
            let m = 1.0 / (l.len() + 1) as f32;
            for c in 0..4 {
                to[c] = s[c] * m;
            }
        }
    }
}
struct Cols<'a> {
    start: &'a [u32],
    items: &'a [u32],
    from: [&'a [f32]; 3],
    to: [&'a mut [f32]; 3],
}
impl Kernel for Cols<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const B: usize>(self) {
        let [a, b, c] = self.to;
        for v in 0..a.len() {
            let l = &self.items[self.start[v] as usize..self.start[v + 1] as usize];
            let mut s = [self.from[0][v], self.from[1][v], self.from[2][v]];
            for &n in l {
                for k in 0..3 {
                    s[k] += self.from[k][n as usize];
                }
            }
            let m = 1.0 / (l.len() + 1) as f32;
            a[v] = s[0] * m;
            b[v] = s[1] * m;
            c[v] = s[2] * m;
        }
    }
}
/// a tile: its own vertices, then rings of others around them, neighbours by 16-bit places
struct Tile {
    own: std::ops::Range<usize>,
    all: Vec<u32>,
    reach: Vec<usize>,
    start: Vec<u32>,
    items: Vec<u16>,
}
fn tiles(m: &Mesh, size: usize, depth: usize) -> Vec<Tile> {
    let n = m.vertices();
    let nb = m.neighbours();
    let mut place = vec![u32::MAX; n];
    let mut out = vec![];
    for a in (0..n).step_by(size) {
        let own = a..(a + size).min(n);
        let mut all: Vec<u32> = own.clone().map(|v| v as u32).collect();
        for (i, &v) in all.iter().enumerate() {
            place[v as usize] = i as u32;
        }
        let mut reach = vec![all.len()];
        let mut from = 0;
        for _ in 0..depth {
            let to = all.len();
            for i in from..to {
                for &w in nb.of(all[i] as usize) {
                    if place[w as usize] == u32::MAX {
                        place[w as usize] = all.len() as u32;
                        all.push(w);
                    }
                }
            }
            from = to;
            reach.push(all.len());
        }
        let inner = reach[depth - 1];
        let mut start = vec![0u32];
        let mut items = vec![];
        for &v in &all[..inner] {
            items.extend(nb.of(v as usize).iter().map(|&w| place[w as usize] as u16));
            start.push(items.len() as u32);
        }
        for &v in &all {
            place[v as usize] = u32::MAX;
        }
        assert!(all.len() < 65536);
        out.push(Tile {
            own,
            all,
            reach,
            start,
            items,
        });
    }
    out
}
struct InTile<'a> {
    t: &'a Tile,
    from: &'a [V],
    to: &'a mut [V],
    depth: usize,
    a: &'a mut Vec<V>,
    b: &'a mut Vec<V>,
}
impl Kernel for InTile<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const B: usize>(self) {
        let t = self.t;
        self.a.clear();
        self.a.extend(t.all.iter().map(|&v| self.from[v as usize]));
        self.b.resize(self.a.len(), [0.0; 4]);
        let (mut a, mut b) = (&mut self.a[..], &mut self.b[..]);
        for pass in 0..self.depth {
            let n = t.reach[self.depth - 1 - pass + (t.reach.len() - 1 - self.depth)];
            for v in 0..n {
                let l = &t.items[t.start[v] as usize..t.start[v + 1] as usize];
                let mut s = a[v];
                for &w in l {
                    let p = &a[w as usize];
                    for c in 0..4 {
                        s[c] += p[c];
                    }
                }
                let m = 1.0 / (l.len() + 1) as f32;
                b[v] = s.map(|x| x * m);
            }
            std::mem::swap(&mut a, &mut b);
        }
        self.to.copy_from_slice(&a[..self.to.len()]);
    }
}
fn curve(p: impl Fn(usize) -> [f32; 3], n: usize) -> Order {
    // a Hilbert-like order: Morton of 10 bits an axis
    let mut lo = [1e9f32; 3];
    let mut hi = [-1e9f32; 3];
    for v in 0..n {
        for k in 0..3 {
            lo[k] = lo[k].min(p(v)[k]);
            hi[k] = hi[k].max(p(v)[k]);
        }
    }
    let e = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
    let spread = |mut x: u64| {
        let mut r = 0;
        for i in 0..10 {
            r |= (x & 1) << (3 * i);
            x >>= 1;
        }
        r
    };
    let mut key: Vec<(u64, u32)> = (0..n)
        .map(|v| {
            let q = p(v);
            let c: Vec<u64> = (0..3)
                .map(|k| ((q[k] - lo[k]) / e * 1023.0) as u64)
                .collect();
            (
                spread(c[0]) | spread(c[1]) << 1 | spread(c[2]) << 2,
                v as u32,
            )
        })
        .collect();
    key.sort_unstable();
    Order::new(key.into_iter().map(|k| k.1).collect())
}
fn breadth(m: &Mesh) -> Order {
    let n = m.vertices();
    let nb = m.neighbours();
    let mut seen = vec![false; n];
    let mut o: Vec<u32> = vec![];
    for s in 0..n {
        if seen[s] {
            continue;
        }
        seen[s] = true;
        o.push(s as u32);
        let mut i = o.len() - 1;
        while i < o.len() {
            let v = o[i] as usize;
            i += 1;
            for &w in nb.of(v) {
                if !seen[w as usize] {
                    seen[w as usize] = true;
                    o.push(w);
                }
            }
        }
    }
    Order::new(o)
}
/// one run of vertices of K neighbours each, from place `first`
#[inline(always)]
fn run_k<const K: usize, I: Copy + Place>(items: &[I], own: &[V], from: &[V], to: &mut [V]) {
    let m = 1.0 / (K + 1) as f32;
    for ((l, s0), to) in items.as_chunks::<K>().0.iter().zip(own).zip(to) {
        let mut s = *s0;
        for &w in l {
            let p = &from[w.at()];
            for c in 0..4 {
                s[c] += p[c];
            }
        }
        *to = s.map(|x| x * m);
    }
}
#[inline(always)]
fn run_any<I: Copy + Place>(k: usize, items: &[I], own: &[V], from: &[V], to: &mut [V]) {
    match k {
        0 => to.copy_from_slice(own),
        1 => run_k::<1, I>(items, own, from, to),
        2 => run_k::<2, I>(items, own, from, to),
        3 => run_k::<3, I>(items, own, from, to),
        4 => run_k::<4, I>(items, own, from, to),
        5 => run_k::<5, I>(items, own, from, to),
        6 => run_k::<6, I>(items, own, from, to),
        7 => run_k::<7, I>(items, own, from, to),
        8 => run_k::<8, I>(items, own, from, to),
        9 => run_k::<9, I>(items, own, from, to),
        10 => run_k::<10, I>(items, own, from, to),
        _ => {
            let m = 1.0 / (k + 1) as f32;
            for ((l, s0), to) in items.chunks_exact(k).zip(own).zip(to) {
                let mut s = *s0;
                for &w in l {
                    let p = &from[w.at()];
                    for c in 0..4 {
                        s[c] += p[c];
                    }
                }
                *to = s.map(|x| x * m);
            }
        }
    }
}
trait Place {
    fn at(self) -> usize;
}
impl Place for u16 {
    #[inline(always)]
    fn at(self) -> usize {
        self as usize
    }
}
#[derive(Clone, Copy)]
struct Ix(u32);
impl Place for Ix {
    #[inline(always)]
    fn at(self) -> usize {
        self.0 as usize
    }
}
struct Runs<'a> {
    runs: &'a [(u32, u32, u32)],
    items: &'a [Ix],
    from: &'a [V],
    to: &'a mut [V],
    first: usize,
}
impl Kernel for Runs<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const B: usize>(self) {
        for &(a, n, at) in self.runs {
            let (a, k, n, at) = (
                a as usize,
                (n & 255) as usize,
                (n >> 8) as usize,
                at as usize,
            );
            run_any(
                k,
                &self.items[at..at + k * n],
                &self.from[a..a + n],
                self.from,
                &mut self.to[a - self.first..][..n],
            );
        }
    }
}
/// the curve's order, each block of `size` vertices by valence; the runs
fn valence(m: &Mesh, base: &Order, size: usize) -> (Order, Vec<(u32, u32, u32)>) {
    let n = m.vertices();
    let nb = m.neighbours();
    let ids: Vec<u32> = (0..n as u32).collect();
    let mut o = base.arranged(&ids);
    let mut runs = vec![];
    let mut at = 0;
    for (b, c) in o.chunks_mut(size).enumerate() {
        c.sort_by_key(|&v| nb.of(v as usize).len());
        let mut i = 0;
        while i < c.len() {
            let k = nb.of(c[i] as usize).len();
            let j = c[i..]
                .iter()
                .position(|&v| nb.of(v as usize).len() != k)
                .map_or(c.len(), |j| i + j);
            runs.push((
                (b * size + i) as u32,
                ((j - i) as u32) << 8 | k as u32,
                at as u32,
            ));
            at += (j - i) * k;
            i = j;
        }
    }
    (Order::new(o), runs)
}
struct RTile {
    own: std::ops::Range<usize>,
    all: Vec<u32>,
    runs: Vec<Vec<(u32, u32, u32, u32)>>,
    items: Vec<u16>,
}
fn rtiles(m: &Mesh, size: usize, depth: usize) -> Vec<RTile> {
    let n = m.vertices();
    let nb = m.neighbours();
    let mut place = vec![u32::MAX; n];
    let mut out = vec![];
    for a in (0..n).step_by(size) {
        let own = a..(a + size).min(n);
        let mut all: Vec<u32> = own.clone().map(|v| v as u32).collect();
        for (i, &v) in all.iter().enumerate() {
            place[v as usize] = i as u32;
        }
        let mut cuts = vec![0, all.len()];
        for _ in 0..depth {
            let (from, to) = (cuts[cuts.len() - 2], all.len());
            let mut ring = vec![];
            for i in from..to {
                for &w in nb.of(all[i] as usize) {
                    if place[w as usize] == u32::MAX {
                        place[w as usize] = 0;
                        ring.push(w);
                    }
                }
            }
            ring.sort_by_key(|&v| nb.of(v as usize).len());
            for w in ring {
                place[w as usize] = all.len() as u32;
                all.push(w);
            }
            cuts.push(all.len());
        }
        let mut items = vec![];
        let mut runs = vec![];
        for r in 0..depth {
            let mut l = vec![];
            let (mut i, e) = (cuts[r], cuts[r + 1]);
            while i < e {
                let k = nb.of(all[i] as usize).len();
                let mut j = i;
                let at = items.len();
                while j < e && nb.of(all[j] as usize).len() == k {
                    items.extend(
                        nb.of(all[j] as usize)
                            .iter()
                            .map(|&w| place[w as usize] as u16),
                    );
                    j += 1;
                }
                l.push((i as u32, (j - i) as u32, k as u32, at as u32));
                i = j;
            }
            runs.push(l);
        }
        for &v in &all {
            place[v as usize] = u32::MAX;
        }
        assert!(all.len() < 65536);
        out.push(RTile {
            own,
            all,
            runs,
            items,
        });
    }
    out
}
struct InRTile<'a> {
    t: &'a RTile,
    from: &'a [V],
    to: &'a mut [V],
    depth: usize,
    a: &'a mut Vec<V>,
    b: &'a mut Vec<V>,
}
impl Kernel for InRTile<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const B: usize>(self) {
        let t = self.t;
        self.a.clear();
        self.a.extend(t.all.iter().map(|&v| self.from[v as usize]));
        self.b.resize(self.a.len(), [0.0; 4]);
        let (mut a, mut b) = (&mut self.a[..], &mut self.b[..]);
        for pass in 0..self.depth {
            for l in &t.runs[..self.depth - pass] {
                for &(i, n, k, at) in l {
                    let (i, n, k, at) = (i as usize, n as usize, k as usize, at as usize);
                    run_any(
                        k,
                        &t.items[at..at + k * n],
                        &a[i..i + n],
                        a,
                        &mut b[i..i + n],
                    );
                }
            }
            std::mem::swap(&mut a, &mut b);
        }
        self.to.copy_from_slice(&a[..self.to.len()]);
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let passes: usize = a[2].parse().unwrap();
    let threads: usize = std::env::var("THREADS").map_or(1, |t| t.parse().unwrap());
    let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
    let s = read::mris_read(&mut p, a[1].as_bytes(), true)
        .ok()
        .flatten()
        .unwrap();
    let n = s.mesh.vertices();
    let want = std::cell::RefCell::new(None::<Vec<[u32; 3]>>);
    let check = |name: &str, ms: f64, got: Vec<[u32; 3]>| {
        let mut w = want.borrow_mut();
        let same = w.as_ref().is_none_or(|w| *w == got);
        w.get_or_insert(got);
        println!(
            "{name:<34} {:8.4} ms a pass  {}",
            ms / passes as f64,
            if same { "same" } else { "DIFFERENT" }
        );
    };
    let csr = |m: &Mesh| {
        let nb = m.neighbours();
        let mut st = vec![0u32];
        for v in 0..n {
            st.push(st[v] + nb.of(v).len() as u32);
        }
        (st, nb.items().to_vec())
    };
    println!("{n} vertices, {passes} passes, {threads} threads");
    {
        let (st, it) = csr(&s.mesh);
        let g = [&s.position.x, &s.position.y, &s.position.z];
        let mut out = vec![];
        let ms = best(3, || {
            let mut u = g.map(|c| c.clone());
            let mut w = u.clone();
            for _ in 0..passes {
                let [x, y, z] = &mut w;
                wide::run(Cols {
                    start: &st,
                    items: &it,
                    from: [&u[0], &u[1], &u[2]],
                    to: [x, y, z],
                });
                std::mem::swap(&mut u, &mut w);
            }
            out = (0..n)
                .map(|v| [u[0][v].to_bits(), u[1][v].to_bits(), u[2][v].to_bits()])
                .collect();
        });
        check("columns, the file's order", ms, out);
    }
    let base = curve(|v| s.position.at(v), n);
    for size in [512, 1024, 4096] {
        let (o, runs) = valence(&s.mesh, &base, size);
        let m = s.mesh.renumbered(&o);
        let it: Vec<Ix> = m.neighbours().items().iter().map(|&w| Ix(w)).collect();
        let g: Vec<V> = o.arranged(
            &(0..n)
                .map(|v| {
                    let [x, y, z] = s.position.at(v);
                    [x, y, z, 0.0]
                })
                .collect::<Vec<V>>(),
        );
        let give = |u: &[V]| {
            o.restored(u)
                .iter()
                .map(|p| [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()])
                .collect::<Vec<_>>()
        };
        let mut out = vec![];
        let ms = best(3, || {
            let mut u = g.clone();
            let mut w = g.clone();
            for _ in 0..passes {
                wide::run(Runs {
                    runs: &runs,
                    items: &it,
                    from: &u,
                    to: &mut w,
                    first: 0,
                });
                std::mem::swap(&mut u, &mut w);
            }
            out = give(&u);
        });
        check(&format!("fours, curve, valence runs in {size}"), ms, out);
        for (size, depth) in [(size, 4), (size, 8), (size, 16)] {
            let t0 = Instant::now();
            let t = rtiles(&m, size, depth);
            let made = t0.elapsed().as_secs_f64() * 1e3;
            let mut out = vec![];
            let ms = best(3, || {
                let mut u = g.clone();
                let mut w = g.clone();
                for _ in 0..passes / depth {
                    let mut jobs: Vec<_> = vec![];
                    {
                        let mut rest = &mut w[..];
                        for t in &t {
                            let (x, y) = rest.split_at_mut(t.own.len());
                            jobs.push((t, x));
                            rest = y;
                        }
                    }
                    let left = std::sync::Mutex::new(jobs.into_iter());
                    let work = || {
                        let (mut a, mut b) = (vec![], vec![]);
                        loop {
                            let j = left.lock().unwrap().next();
                            let Some((t, to)) = j else { return };
                            wide::run(InRTile {
                                t,
                                from: &u,
                                to,
                                depth,
                                a: &mut a,
                                b: &mut b,
                            });
                        }
                    };
                    std::thread::scope(|sc| {
                        for _ in 1..threads {
                            sc.spawn(&work);
                        }
                        work();
                    });
                    std::mem::swap(&mut u, &mut w);
                }
                out = give(&u);
            });
            check(
                &format!("  tiles by valence, {depth} passes ({made:.0} ms)"),
                ms,
                out,
            );
        }
    }
    let morton = curve(|v| s.position.at(v), n);
    let bf = breadth(&s.mesh);
    for (name, o) in [
        ("fours, the file's order", None),
        ("fours, along a curve", Some(&morton)),
        ("fours, by breadth", Some(&bf)),
    ] {
        let m = o.map_or(Mesh::new(n, s.mesh.faces().to_vec()), |o| {
            s.mesh.renumbered(o)
        });
        let (st, it) = csr(&m);
        let g: Vec<V> = (0..n)
            .map(|v| {
                let [x, y, z] = s.position.at(v);
                [x, y, z, 0.0]
            })
            .collect();
        let g = o.map_or(g.clone(), |o| o.arranged(&g));
        let mut out = vec![];
        let give = |u: &[V]| {
            let u = o.map_or(u.to_vec(), |o| o.restored(u));
            u.iter()
                .map(|p| [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()])
                .collect::<Vec<_>>()
        };
        let ms = best(3, || {
            let mut u = g.clone();
            let mut w = g.clone();
            let share = n.div_ceil(threads);
            for _ in 0..passes {
                if threads == 1 {
                    wide::run(Rows {
                        start: &st,
                        items: &it,
                        from: &u,
                        to: &mut w,
                        first: 0,
                    });
                } else {
                    std::thread::scope(|sc| {
                        for (k, to) in w.chunks_mut(share).enumerate() {
                            let (st, it, u) = (&st, &it, &u);
                            sc.spawn(move || {
                                wide::run(Rows {
                                    start: st,
                                    items: it,
                                    from: u,
                                    to,
                                    first: k * share,
                                })
                            });
                        }
                    });
                }
                std::mem::swap(&mut u, &mut w);
            }
            out = give(&u);
        });
        check(name, ms, out);
        if o.is_none() {
            continue;
        }
        for (size, depth) in [
            (1024, 4),
            (2048, 4),
            (2048, 8),
            (4096, 4),
            (4096, 8),
            (8192, 8),
            (8192, 16),
        ] {
            if passes % depth != 0 {
                continue;
            }
            let t0 = Instant::now();
            let t = tiles(&m, size, depth);
            let made = t0.elapsed().as_secs_f64() * 1e3;
            let extra: f64 = t
                .iter()
                .map(|t| t.reach[..depth].iter().sum::<usize>())
                .sum::<usize>() as f64
                / (n * depth) as f64;
            let mut out = vec![];
            let ms = best(3, || {
                let mut u = g.clone();
                let mut w = g.clone();
                for _ in 0..passes / depth {
                    let mut jobs: Vec<_> = vec![];
                    {
                        let mut rest = &mut w[..];
                        for t in &t {
                            let (x, y) = rest.split_at_mut(t.own.len());
                            jobs.push((t, x));
                            rest = y;
                        }
                    }
                    let left = std::sync::Mutex::new(jobs.into_iter());
                    let work = || {
                        let (mut a, mut b) = (vec![], vec![]);
                        loop {
                            let j = left.lock().unwrap().next();
                            let Some((t, to)) = j else { return };
                            wide::run(InTile {
                                t,
                                from: &u,
                                to,
                                depth,
                                a: &mut a,
                                b: &mut b,
                            });
                        }
                    };
                    std::thread::scope(|sc| {
                        for _ in 1..threads {
                            sc.spawn(&work);
                        }
                        work();
                    });
                    std::mem::swap(&mut u, &mut w);
                }
                out = give(&u);
            });
            check(
                &format!("  tiles of {size}, {depth} passes (x{extra:.2}, {made:.0} ms)"),
                ms,
                out,
            );
        }
    }
}
