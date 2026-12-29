// SPDX-License-Identifier: Apache-2.0
// How many pairs of a step's faces a plane keeps apart for the whole step, and after how many turns of Gilbert's search it is found.
// rustc --edition 2024 -O hull.rs; ./hull <step file> ... (the file: README.md)
// how many of the pairs left are apart for the whole step by some plane, and after how many turns of Gilbert's search
use std::io::Read;
fn main() {
    for name in std::env::args().skip(1) {
        let mut b = Vec::new(); std::fs::File::open(&name).unwrap().read_to_end(&mut b).unwrap();
        let u = |i: usize| u32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap());
        let f = |i: usize| f32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap()) as f64;
        let (n, m, left) = (u(0) as usize, u(1) as usize, u(2) as usize);
        let (pa, fa, pr) = (4, 4 + 8*n, 4 + 8*n + 3*m);
        let ti = pr + 2*left;
        let mut hist = vec![0usize; 41]; let mut gaps = [0usize; 5]; let mut tiny = 0;
        for k in 0..left {
            let (g, h) = (u(pr+2*k) as usize, u(pr+2*k+1) as usize);
            if u(ti+g) + u(ti+h) > 0 { tiny += 1; }
            let pts = |g: usize| { let mut p = Vec::new(); for c in 0..3 { let v = u(fa+3*g+c) as usize; let a = [0,1,2].map(|i| f(pa+8*v+i)); let o = [0,1,2].map(|i| f(pa+8*v+4+i)); p.push(a); p.push([a[0]+o[0],a[1]+o[1],a[2]+o[2]]); } p };
            let (p, q) = (pts(g), pts(h));
            let dot = |a: [f64;3], b: [f64;3]| a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
            let mean = |p: &Vec<[f64;3]>| { let mut s = [0.0;3]; for x in p { for i in 0..3 { s[i] += x[i]/6.0; } } s };
            let (a, c) = (mean(&p), mean(&q));
            let mut v = [a[0]-c[0], a[1]-c[1], a[2]-c[2]];
            let mut at = 40; let mut best = -1f64;
            for it in 0..400 {
                let l = dot(v,v).sqrt(); if l < 1e-9 { break; }
                let lo = p.iter().map(|x| dot(*x, v)).enumerate().min_by(|a,b| a.1.total_cmp(&b.1)).unwrap();
                let hi = q.iter().map(|x| dot(*x, v)).enumerate().max_by(|a,b| a.1.total_cmp(&b.1)).unwrap();
                let gap = (lo.1 - hi.1) / l;
                if gap > best { best = gap; }
                if gap > 0.02 && at == 40 { at = it.min(39); }
                let s = [0,1,2].map(|i| p[lo.0][i] - q[hi.0][i]);
                let d = [0,1,2].map(|i| s[i]-v[i]);
                let t = (-dot(v,d)/dot(d,d)).clamp(0.0,1.0);
                if t.is_nan() { break; }
                for i in 0..3 { v[i] += t*d[i]; }
            }
            hist[at] += 1;
            for (i, g) in [0.0, 0.001, 0.01, 0.02, 0.05].iter().enumerate() { if best > *g { gaps[i] += 1; } }
        }
        let mut sum = 0; let cum: Vec<String> = hist.iter().enumerate().map(|(i,h)| { sum += h; format!("{i}:{:.3}", sum as f64/left as f64) }).collect();
        println!("{} left {left} tiny {tiny} gaps>0,.001,.01,.02,.05: {:?}\n  {}", name.rsplit('/').next().unwrap(), gaps, [0,1,2,3,4,5,6,8,10,12,16,20,30,39,40].map(|i: usize| cum[i].clone()).join(" "));
    }
}
