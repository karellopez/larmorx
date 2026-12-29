// SPDX-License-Identifier: Apache-2.0
// At how many of their corners' turns the two faces of a pair could meet at all, whatever became of the corners before.
// rustc --edition 2024 -O turns.rs; ./turns <step file> ... (the file: README.md)
// of the pairs left: at how many of their corners' turns could the two faces meet, whatever became of the corners before
use std::io::Read;
type V = [f64; 3];
fn sub(a: V, b: V) -> V { [a[0]-b[0],a[1]-b[1],a[2]-b[2]] } fn cr(a: V, b: V) -> V { [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]] } fn dt(a: V, b: V) -> f64 { a[0]*b[0]+a[1]*b[1]+a[2]*b[2] }
fn dirs(t: &[V], full: bool) -> Vec<V> { let ea = [sub(t[1],t[0]),sub(t[2],t[1]),sub(t[0],t[2])]; let eb = [sub(t[4],t[3]),sub(t[5],t[4]),sub(t[3],t[5])]; let (na, nb) = (cr(ea[0],ea[1]), cr(eb[0],eb[1]));
    let mut d = vec![na, nb]; for e in ea { d.push(cr(e, na)); } for e in eb { d.push(cr(e, nb)); } if full { for a in ea { for b in eb { d.push(cr(a, b)); } } } d }
fn main() {
    for name in std::env::args().skip(1) {
        let mut b = Vec::new(); std::fs::File::open(&name).unwrap().read_to_end(&mut b).unwrap();
        let u = |i: usize| u32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap()); let f = |i: usize| f32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap()) as f64;
        let (n, m, left) = (u(0) as usize, u(1) as usize, u(2) as usize);
        let (pa, fa, pr) = (4, 4 + 8*n, 4 + 8*n + 3*m); let ti = pr + 2*left; let tu = ti + m;
        let (mut all, mut c) = (0usize, [0usize; 6]); let (mut free, mut open) = (vec![[true; 6]; n], vec![false; n]);
        for k in 0..left {
            let (g, h) = (u(pr+2*k) as usize, u(pr+2*k+1) as usize);
            let v: Vec<usize> = (0..6).map(|c| u(fa + 3*[g,h][c/3] + c%3) as usize).collect();
            let p: Vec<V> = v.iter().map(|&v| [f(pa+8*v),f(pa+8*v+1),f(pa+8*v+2)]).collect(); let e: Vec<V> = v.iter().zip(&p).map(|(&v,p)| [p[0]+f(pa+8*v+4),p[1]+f(pa+8*v+5),p[2]+f(pa+8*v+6)]).collect();
            let t: Vec<u32> = v.iter().map(|&v| u(tu+v)).collect();
            let start = dirs(&p, false);
            for i in 0..6 { if t[i] == u32::MAX { continue; } all += 1; open[v[i]] = true;
                // the places each corner may have
                let sets: Vec<Vec<V>> = (0..6).map(|j| if j == i { vec![e[j]] } else if t[j] < t[i] { vec![p[j], e[j]] } else { vec![p[j]] }).collect();
                let whole: Vec<V> = (0..6).map(|j| if j == i || t[j] < t[i] { e[j] } else { p[j] }).collect();
                let parts = |ds: &Vec<V>, room: f64| ds.iter().any(|d| { let l = dt(*d,*d).sqrt(); let r = |a: usize| { let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY); for s in &sets[a..a+3] { for x in s { let y = dt(sub(*x, p[0]), *d); lo = lo.min(y); hi = hi.max(y); } } (lo, hi) }; let (x, y) = (r(0), r(3)); (y.0-x.1).max(x.0-y.1) > room*l });
                let now = dirs(&whole, true);
                let ok = [parts(&start, 0.02), parts(&start, 0.002), parts(&now, 0.02), parts(&now, 0.002), parts(&now[..2].to_vec(), 0.002), parts(&now[..8].to_vec(), 0.002)];
                for q in 0..6 { if !ok[q] { c[q] += 1; free[v[i]][q] = false; } }
            }
        }
        let share = |q: usize| free.iter().zip(&open).filter(|(f, o)| **o && !f[q]).count();
        println!("{} pairs {left} turns {all}; may meet: start's 8 (.02) {} (.002) {}, own 17 (.02) {} (.002) {}, own 2 (.002) {}, own 8 (.002) {}; vertices with pairs {} of these with one that may: {:?}", name.rsplit('/').next().unwrap(), c[0], c[1], c[2], c[3], c[4], c[5], open.iter().filter(|o| **o).count(), [0,1,2,3,4,5].map(share));
    }
}
