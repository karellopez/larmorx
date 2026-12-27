// SPDX-License-Identifier: Apache-2.0
//! The small spheres, maps, annotations and classifiers the tests of `mris_register` are made of, by whole numbers alone.

// (each test file uses some of them)
#![allow(dead_code)]

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Text(pub Arc<Mutex<Vec<u8>>>);

impl Write for Text {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the text").extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// An octahedron of side `n` cut into triangles: its vertices as whole numbers, its faces.
pub fn octahedron(n: i32) -> (Vec<[i32; 3]>, Vec<[u32; 3]>) {
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            at.push(p);
            at.len() as u32 - 1
        })
    };
    let mut faces = Vec::new();
    for side in 0..8 {
        let s: [i32; 3] = std::array::from_fn(|k| if side >> k & 1 == 1 { -1 } else { 1 });
        let turned = s[0] * s[1] * s[2] < 0;
        for i in 0..n {
            for j in 0..n - i {
                let mut p = |i: i32, j: i32| of([s[0] * i, s[1] * j, s[2] * (n - i - j)]);
                let mut add = |a: u32, b: u32, c: u32| {
                    faces.push(if turned { [a, c, b] } else { [a, b, c] });
                };
                let (a, b, c) = (p(i, j), p(i + 1, j), p(i, j + 1));
                add(a, b, c);
                if i + j < n - 1 {
                    let d = p(i + 1, j + 1);
                    add(b, d, c);
                }
            }
        }
    }
    (at, faces)
}

/// Between -1 and 1 and back every `every` steps.
pub fn wave(x: i32, every: i32) -> f32 {
    let x = x.rem_euclid(every) as f32 / every as f32;
    (4.0 * x - 2.0).abs() - 1.0
}

/// A vertex of the ball pushed out to `r` mm, its three coordinates moved by up to `off` mm that whole numbers decide.
pub fn out(p: [i32; 3], r: f32, off: f32) -> [f32; 3] {
    let q = p.map(|c| c as f32);
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
    std::array::from_fn(|k| {
        let moved = wave(p[0] * 5 + p[1] * 11 + p[2] * 23 + 7 * k as i32, 13);
        q[k] * (r / l) + off * moved
    })
}

pub fn write_surface(path: &Path, at: &[[f32; 3]], faces: &[[u32; 3]]) {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    std::fs::write(path, b).expect("a surface");
}

pub fn write_values(path: &Path, v: &[f32], faces: usize) {
    let mut b = vec![0xff; 3];
    for n in [v.len() as i32, faces as i32, 1] {
        b.extend(n.to_be_bytes());
    }
    b.extend(v.iter().flat_map(|v| v.to_be_bytes()));
    std::fs::write(path, b).expect("the values");
}

/// A map of `cols` columns and twice as many rows for three features: the mean, the variance, the count, as a volume of nine slices.
pub fn write_map(path: &Path, cols: i32) {
    let rows = 2 * cols;
    let times = cols / 32;
    let mut b = Vec::new();
    for n in [1, cols, rows, 9, 1, 3, 0] {
        b.extend(i32::to_be_bytes(n));
    }
    b.resize(284, 0);
    for k in 0..9 {
        for v in 0..rows {
            for u in 0..cols {
                let x = match k % 3 {
                    0 => {
                        wave(u * 2 + v * 3 + 5 * k, 64 * times) + 0.5 * wave(v - 3 * u, 32 * times)
                    }
                    1 => 0.6 + 0.4 * wave(u + v + k, 16 * times),
                    _ => 40.0,
                };
                b.extend(x.to_be_bytes());
            }
        }
    }
    std::fs::write(path, b).expect("the map");
}

/// A quarter of a turn about one axis, with a shift and a scale that count nothing.
pub const TURN: &str = "type      = 1
nxforms   = 1
mean      = 0.0000 0.0000 0.0000
sigma     = 10000.0000
1 4 4
0.0 -1.25 0.0 3.0
1.25 0.0 0.0 -4.0
0.0 0.0 1.25 5.0
0.0 0.0 0.0 1.0
src volume info
valid = 1  # volume info valid
filename = a.mgz
volume = 64 64 64
voxelsize = 1.0 1.0 1.0
xras   = -1.0 0.0 0.0
yras   = 0.0 0.0 -1.0
zras   = 0.0 1.0 0.0
cras   = 1.0 2.0 3.0
dst volume info
valid = 1  # volume info valid
filename = b.mgz
volume = 32 32 32
voxelsize = 2.0 2.0 2.0
xras   = -1.0 0.0 0.0
yras   = 0.0 0.0 -1.0
zras   = 0.0 1.0 0.0
cras   = 0.0 0.0 0.0
subject none
";

/// A folder with what a registration reads. `rough`: how far the sphere's vertices are from their places, mm; `cols`: the map's columns.
pub fn folder(n: i32, rough: f32, cols: i32) -> (tempfile::TempDir, Vec<[u32; 3]>) {
    let dir = tempfile::tempdir().expect("a folder");
    let (at, faces) = octahedron(n);
    let of = |f: &dyn Fn([i32; 3]) -> [f32; 3]| at.iter().map(|&p| f(p)).collect::<Vec<_>>();
    let folds = |p: [i32; 3]| wave(p[0] * 2 + p[1] * 3 - p[2], 2 * n);
    let path = |f: &str| dir.path().join(f);
    write_surface(&path("lh.sphere"), &of(&|p| out(p, 100.0, rough)), &faces);
    let white = of(&|p| out(p, 40.0 + 8.0 * folds(p), 0.5));
    write_surface(&path("lh.smoothwm"), &white, &faces);
    let depth: Vec<f32> = at.iter().map(|&p| 3.0 * folds(p) + 0.25).collect();
    write_values(&path("lh.sulc"), &depth, faces.len());
    let bend: Vec<f32> = at.iter().map(|&p| 0.1 * wave(p[1] * 3 - p[0], 9)).collect();
    write_values(&path("lh.inflated.H"), &bend, faces.len());
    let middle: Vec<f32> = at
        .iter()
        .map(|&p| 90.0 + 9.0 * wave(p[2] * 4 + p[1], 2 * n))
        .collect();
    write_values(&path("lh.graymid"), &middle, faces.len());
    let far: Vec<f32> = at.iter().map(|&p| (3 * (p[0] - n)).abs() as f32).collect();
    write_values(&path("lh.hippocampus_dist"), &far, faces.len());
    std::fs::write(path("turn.lta"), TURN).expect("the transform");
    write_map(&path("map.mgh"), cols);
    let kept: Vec<_> = at
        .iter()
        .enumerate()
        .filter(|(_, p)| p[2] > -n / 2)
        .collect();
    let mut label = format!(
        "#!ascii label  , from subject x vox2ras=TkReg\n{}\n",
        kept.len()
    );
    for (v, [x, y, z]) in kept {
        label += &format!("{v}  {x}.000  {y}.000  {z}.000 0.0000000000\n");
    }
    std::fs::write(path("lh.keep.label"), label).expect("the label");
    (dir, faces)
}

/// The regions of an annotation and of a classifier: their names and colours.
pub const REGIONS: [(&str, [i32; 3]); 4] = [
    ("unknown", [25, 5, 25]),
    ("one", [10, 200, 30]),
    ("Medial_Wall", [1, 2, 3]),
    ("two", [200, 20, 60]),
];

/// A region's number in a file: its colour.
pub fn region(k: usize) -> i32 {
    let [r, g, b] = REGIONS[k].1;
    r | g << 8 | b << 16
}

fn ints(b: &mut Vec<u8>, v: &[i32]) {
    v.iter().for_each(|v| b.extend(v.to_be_bytes()));
}

/// A colour table as it stands in an annotation or a classifier.
fn colours(b: &mut Vec<u8>) {
    let word = |b: &mut Vec<u8>, w: &str| {
        ints(b, &[w.len() as i32 + 1]);
        b.extend(w.as_bytes());
        b.push(0);
    };
    ints(b, &[1, -2, 4]);
    word(b, "made.ctab");
    ints(b, &[4]);
    for (k, (name, [r, g, blue])) in REGIONS.into_iter().enumerate() {
        ints(b, &[k as i32]);
        word(b, name);
        ints(b, &[r, g, blue, 0]);
    }
}

/// An icosahedron with every edge halved: 42 places around the origin, 80 faces.
fn halved() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut at: Vec<[f32; 3]> = Vec::new();
    for k in 0..3 {
        for (a, b) in [(1.0, 1.618), (1.0, -1.618), (-1.0, 1.618), (-1.0, -1.618)] {
            let mut p = [0.0; 3];
            (p[(k + 1) % 3], p[(k + 2) % 3]) = (a, b);
            at.push(p);
        }
    }
    let near =
        |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f32>() < 5.0;
    let mut middles = std::collections::HashMap::new();
    let mut faces = Vec::new();
    for a in 0..12 {
        for b in a + 1..12 {
            for c in b + 1..12 {
                if !(near(at[a], at[b]) && near(at[b], at[c]) && near(at[a], at[c])) {
                    continue;
                }
                let mut middle = |a: usize, b: usize| {
                    *middles.entry((a, b)).or_insert_with(|| {
                        at.push(std::array::from_fn(|k| (at[a][k] + at[b][k]) / 2.0));
                        at.len() - 1
                    })
                };
                let (ab, bc, ac) = (middle(a, b), middle(b, c), middle(a, c));
                faces.extend([[a, ab, ac], [b, bc, ab], [c, ac, bc], [ab, bc, ac]]);
            }
        }
    }
    (at, faces)
}

/// Beside what [`folder`] makes: an annotation of the sphere with its medial wall, a label, a classifier that has seen each region somewhere,
/// and the sphere its places lie on (`home`, FreeSurfer's folder of files).
pub fn regions(dir: &Path, n: i32) {
    let (at, _) = octahedron(n);
    let mut b = Vec::new();
    ints(&mut b, &[at.len() as i32]);
    for (v, p) in at.iter().enumerate() {
        let of = match p {
            [x, _, _] if 2 * x > n => 2,
            [_, _, z] if 3 * z < -2 * n => 0,
            [_, y, _] if *y > 0 => 1,
            _ => 3,
        };
        ints(&mut b, &[v as i32, region(of)]);
    }
    std::fs::write(dir.join("bare.annot"), &b).expect("an annotation");
    colours(&mut b);
    std::fs::write(dir.join("wall.annot"), &b).expect("an annotation");
    let top: Vec<_> = (0..at.len()).filter(|&v| 2 * at[v][1] > n).collect();
    let mut label = format!(
        "#!ascii label  , from subject x vox2ras=TkReg\n{}\n",
        top.len()
    );
    for v in top {
        label += &format!("{v}  0.000  0.000  0.000 0.0000000000\n");
    }
    std::fs::write(dir.join("top.label"), label).expect("the label");
    let (places, faces) = halved();
    let mut text = format!("{}\n", places.len());
    for (k, [x, y, z]) in places.iter().enumerate() {
        text += &format!("{} {x:.4} {y:.4} {z:.4}\n", k + 1);
    }
    text += &format!("{}\n", faces.len());
    for (k, [a, b, c]) in faces.iter().enumerate() {
        text += &format!("{} {} {} {}\n", k + 1, a + 1, b + 1, c + 1);
    }
    std::fs::create_dir_all(dir.join("home/lib/bem")).expect("a folder");
    std::fs::write(dir.join("home/lib/bem/ic1.tri"), text).expect("the places");
    let mut b = 0xabab_cdcd_u32.to_be_bytes().to_vec();
    ints(&mut b, &[1, 0, 1, 0, 5]);
    b.extend(b"sulc\0");
    ints(&mut b, &[0, 0]);
    for _ in 0..12 {
        ints(&mut b, &[1, 40, region(1), 40]);
        b.extend(b"1 1 1\n0.000000 \n1 1 1\n1.000000 \n");
    }
    for [x, y, z] in places {
        let mut seen = Vec::new();
        if y > 0.7 {
            seen.push(1);
        }
        if z > 0.9 || x > 0.7 {
            seen.push(3);
        }
        if seen.is_empty() {
            seen.push(0);
        }
        ints(&mut b, &[seen.len() as i32, 40]);
        for &k in &seen {
            ints(&mut b, &[region(k)]);
            b.extend((1.0 / seen.len() as f32).to_be_bytes());
            b.extend([0; 32]);
        }
    }
    std::fs::write(dir.join("bare.gcs"), &b).expect("a classifier");
    colours(&mut b);
    std::fs::write(dir.join("c.gcs"), &b).expect("a classifier");
}
