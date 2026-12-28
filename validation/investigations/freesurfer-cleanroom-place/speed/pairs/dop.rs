// SPDX-License-Identifier: Apache-2.0
// How many pairs of boxes are left with more directions than the three axes; faces along Hilbert's curve in bundles of sixteen.
// rustc --edition 2024 -O dop.rs; ./dop <step file> ... (the file: README.md)
// box pairs of a step: how many remain with more directions than the three axes; how clusters of 16 faces in the layout's order do
use std::io::Read;
fn main() {
    for name in std::env::args().skip(1) {
        let mut b = Vec::new(); std::fs::File::open(&name).unwrap().read_to_end(&mut b).unwrap();
        let u = |i: usize| u32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap());
        let f = |i: usize| f32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap());
        let (n, m, left, all) = (u(0) as usize, u(1) as usize, u(2) as usize, u(3));
        let (pa, fa, pr) = (4, 4 + 8*n, 4 + 8*n + 3*m); let ti = pr + 2*left;
        let r2 = 0.5f32.sqrt(); let r3 = (1f32/3.0).sqrt();
        let dirs: Vec<[f32;3]> = vec![[1.,0.,0.],[0.,1.,0.],[0.,0.,1.],[r3,r3,r3],[r3,r3,-r3],[r3,-r3,r3],[-r3,r3,r3],[r2,r2,0.],[r2,-r2,0.],[r2,0.,r2],[r2,0.,-r2],[0.,r2,r2],[0.,r2,-r2]];
        let dop: Vec<Vec<[f32;2]>> = (0..m).map(|g| { let tiny = u(ti+g) > 0; dirs.iter().map(|d| { let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
            for c in 0..3 { let v = u(fa+3*g+c) as usize; let p = [f(pa+8*v),f(pa+8*v+1),f(pa+8*v+2)]; let o = [f(pa+8*v+4),f(pa+8*v+5),f(pa+8*v+6)]; let more = f(pa+8*v+7);
                let a = p[0]*d[0]+p[1]*d[1]+p[2]*d[2]; let e = a + o[0]*d[0]+o[1]*d[1]+o[2]*d[2]; lo = lo.min(a.min(e)-more); hi = hi.max(a.max(e)+more); }
            let g = if tiny { 1.0 } else { 0.01 }; [lo-g, hi+g] }).collect() }).collect();
        // the faces along a curve (a cell's bits turned into each other), by their middles
        let mid: Vec<[f32;3]> = (0..m).map(|g| std::array::from_fn(|a| (0..3).map(|c| f(pa+8*u(fa+3*g+c) as usize+a)).sum::<f32>()/3.0)).collect();
        let hilbert = |p: [f32;3]| -> u32 { let bits = 9; let mut x: [u32;3] = std::array::from_fn(|a| (((p[a] + 128.0) * 2.0).clamp(0.0, 511.0)) as u32);
            let mm = 1u32 << (bits - 1); let mut q = mm; while q > 1 { let pp = q - 1; for i in 0..3 { if x[i] & q != 0 { x[0] ^= pp; } else { let t = (x[0] ^ x[i]) & pp; x[0] ^= t; x[i] ^= t; } } q >>= 1; }
            for i in 1..3 { x[i] ^= x[i-1]; } let mut t = 0; let mut q = mm; while q > 1 { if x[2] & q != 0 { t ^= q - 1; } q >>= 1; } for i in 0..3 { x[i] ^= t; }
            let mut k = 0; for b in (0..bits).rev() { for i in 0..3 { k = k << 1 | (x[i] >> b & 1); } } k };
        let mut ord: Vec<usize> = (0..m).collect(); ord.sort_by_key(|&g| hilbert(mid[g]));
        let fc: Vec<[u32;3]> = ord.iter().map(|&g| std::array::from_fn(|c| u(fa+3*g+c))).collect();
        let dop: Vec<Vec<[f32;2]>> = ord.iter().map(|&g| dop[g].clone()).collect();
        let apart = |g: usize, h: usize, only: bool| -> bool { let pt = |g: usize| -> Vec<([f32;3],[f32;3],f32)> { fc[g].iter().map(|&v| { let v = pa + 8*v as usize; ([f(v),f(v+1),f(v+2)],[f(v+4),f(v+5),f(v+6)],f(v+7)) }).collect() };
            let (p, q) = (pt(g), pt(h)); let sub = |a:[f32;3],b:[f32;3]| [a[0]-b[0],a[1]-b[1],a[2]-b[2]]; let cr = |a:[f32;3],b:[f32;3]| [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]; let dt = |a:[f32;3],b:[f32;3]| a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
            let e = |t: &Vec<([f32;3],[f32;3],f32)>| [sub(t[1].0,t[0].0),sub(t[2].0,t[1].0),sub(t[0].0,t[2].0)]; let (ea, eb) = (e(&p), e(&q)); let (na, nb) = (cr(ea[0],ea[1]), cr(eb[0],eb[1]));
            let mut ds = vec![na, nb]; if !only { for x in ea { ds.push(cr(x,na)); } for x in eb { ds.push(cr(x,nb)); } }
            let o = p[0].0; ds.iter().any(|d| { let l = dt(*d,*d).sqrt(); let r = |t: &Vec<([f32;3],[f32;3],f32)>| { let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY); for (a, b, more) in t { let x = dt(sub(*a,o),*d); let y = x + dt(*b,*d); lo = lo.min(x.min(y)-more*l); hi = hi.max(x.max(y)+more*l); } (lo, hi) };
                let (x, y) = (r(&p), r(&q)); y.0 - x.1 > 0.02*l || x.0 - y.1 > 0.02*l }) };
        let mut rest = [0usize; 2];
        // clusters
        let k = m.div_ceil(16);
        let boxes: Vec<[[f32;2];3]> = (0..k).map(|c| std::array::from_fn(|a| { let mut r=[f32::INFINITY,f32::NEG_INFINITY]; for g in c*16..m.min(c*16+16) { r[0]=r[0].min(dop[g][a][0]); r[1]=r[1].max(dop[g][a][1]); } r })).collect();
        let mut order: Vec<usize> = (0..k).collect(); order.sort_by(|a,b| boxes[*a][1][0].total_cmp(&boxes[*b][1][0]));
        let meets = |x: &[[f32;2];3], y: &[[f32;2]]| (0..3).all(|a| x[a][0] <= y[a][1] && y[a][0] <= x[a][1]);
        let (mut cp, mut packs, mut cnt) = (0usize, 0usize, [0usize; 5]); let mut shared = 0usize;
        for i in 0..k { for j in i..k { let (a, c) = (order[i], order[j]); if boxes[c][1][0] > boxes[a][1][1] { break; } if !meets(&boxes[a], &boxes[c]) { continue; } cp += 1;
            for g in a*16..m.min(a*16+16) { if !meets(&boxes[c], &dop[g]) { continue; } packs += 1;
                for h in c*16..m.min(c*16+16) { if a == c && h <= g { continue; }
                    let ok = |r: std::ops::Range<usize>| r.into_iter().all(|q| dop[g][q][0] <= dop[h][q][1] && dop[h][q][0] <= dop[g][q][1]);
                    if !ok(0..3) { continue; }
                    let x = fc[g]; if (0..3).any(|q| x.contains(&fc[h][q])) { shared += 1; continue; }
                    cnt[0] += 1; if ok(3..7) { cnt[1] += 1; if ok(7..13) { cnt[2] += 1; if !apart(g, h, true) { rest[0] += 1; } if !apart(g, h, false) { rest[1] += 1; } } } if ok(7..13) { cnt[3] += 1; } } } } }
        let vol: f32 = boxes.iter().map(|b| (b[0][1]-b[0][0]).max(b[1][1]-b[1][0]).max(b[2][1]-b[2][0])).sum::<f32>() / k as f32;
        println!("{} faces {m} boxes' pairs {all} left {left}: here {} with 7 {} with 13 {} with 3+6 {}; clusters {k} of {vol:.2} mm, pairs {cp}, packs {packs}, sharing a corner {shared}; after 13 and two normals {} and all eight {}", name.rsplit('/').next().unwrap(), cnt[0], cnt[1], cnt[2], cnt[3], rest[0], rest[1]);
    }
}
