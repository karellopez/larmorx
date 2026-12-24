// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! How often `tri_tri_intersect` says that two triangles meet that are 0.1 to 0.6 mm apart, by how
//! far they are out of a common plane (`validation/investigations/freesurfer-tritri-apart/`).

use larmorx_freesurfer_surf::tritri::tri_tri_intersect;

type V = [f64; 3];

/// Marsaglia's xorshift, a seeded generator for the inputs.
struct Draw(u64);

impl Draw {
    fn between(&mut self, a: f64, b: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        a + (b - a) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
}

fn less(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    a.map(|x| x / l)
}

fn main() {
    let pairs: u32 = std::env::args()
        .nth(1)
        .map_or(4_000_000, |n| n.parse().expect("a count of pairs"));
    let mut r = Draw(88_172_645_463_325_252);
    let (mut asked, mut yes) = (0u64, 0u64);
    let mut worst = (0.0f64, None);
    for tilt in [0.0f64, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2] {
        let (mut a, mut y, mut far) = (0u64, 0u64, 0.0f64);
        for _ in 0..pairs {
            // a plane (axes e and g, normal n) through a point of a head
            let n = unit(std::array::from_fn(|_| r.between(-1.0, 1.0)));
            let e = unit(cross(n, [0.3, 0.5, 0.8]));
            let g = cross(n, e);
            let o: V = std::array::from_fn(|_| r.between(-70.0, 70.0));
            // a triangle on each side of the line e = 0, tilted out of the plane by up to `tilt`,
            // its corners rounded to `float` as a surface's are
            let gap = r.between(0.1, 0.6);
            let mut side = |s: f64| -> [V; 3] {
                let c = r.between(-0.6, 0.6);
                let (p, q) = (r.between(-tilt, tilt), r.between(-tilt, tilt));
                let far = |r: &mut Draw, a, b| [r.between(0.5, 1.0), c + r.between(a, b)];
                [[0.0, c], far(&mut r, -0.7, 0.0), far(&mut r, 0.3, 0.9)].map(|[x, y]| {
                    let x = s * (gap / 2.0 + x);
                    let z = p * x + q * y;
                    std::array::from_fn(|k| {
                        f64::from((o[k] + x * e[k] + y * g[k] + z * n[k]) as f32)
                    })
                })
            };
            let (v, u) = (side(1.0), side(-1.0));
            let twice_area = |t: &[V; 3]| {
                let n = cross(less(t[1], t[0]), less(t[2], t[0]));
                dot(n, n).sqrt()
            };
            if twice_area(&v) < 0.3 || twice_area(&u) < 0.3 {
                continue;
            }
            a += 1;
            if tri_tri_intersect(v[0], v[1], v[2], u[0], u[1], u[2]) == 0 {
                continue;
            }
            y += 1;
            // how far apart along e: no less than that in space
            let along = |t: &[V; 3]| t.map(|p| dot(less(p, o), e));
            let from = along(&v).into_iter().fold(f64::MAX, f64::min);
            let to = along(&u).into_iter().fold(f64::MIN, f64::max);
            far = far.max(from - to);
            if from - to > worst.0 {
                worst = (from - to, Some((v, u)));
            }
        }
        println!(
            "out of the plane by up to {tilt:e}: {a} pairs, {y} said to meet, the farthest {far:.3} mm apart"
        );
        (asked, yes) = (asked + a, yes + y);
    }
    println!(
        "{asked} pairs, {yes} said to meet; the farthest, {:.4} mm apart: {:?}",
        worst.0, worst.1
    );
}
