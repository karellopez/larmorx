// SPDX-License-Identifier: Apache-2.0
//! The subject and the volumes of this crate's tests, made with whole numbers: the same bytes on every machine.

#[allow(dead_code)]
pub mod values;

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Stream(pub Arc<Mutex<Vec<u8>>>);

impl Write for Stream {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the text").extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A row of whole numbers without an end, the same on every machine.
struct Row(u64);

impl Row {
    /// The next one, from 0 to `n - 1`.
    fn next(&mut self, n: u64) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 33) % n) as i32
    }
}

/// How large the octahedra are, in mm, and how far from the middle.
const SIDE: i32 = 14;
const AWAY: i32 = 18;

/// An octahedron cut into triangles, its corners at whole numbers, each moved by a few eighths.
fn surface(x: i32, row: &mut Row) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let n = SIDE;
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            let q = [p[0] + x, p[1], p[2]];
            at.push(q.map(|c| (8 * c + row.next(5) - 2) as f32 / 8.0));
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

fn big(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn floats(v: impl IntoIterator<Item = f32>) -> Vec<u8> {
    v.into_iter().flat_map(f32::to_be_bytes).collect()
}

/// A volume of floats in FreeSurfer's format: its extent, voxel size, centre, and numbers; the axes of an anatomical volume when
/// `upright`, the scanner's otherwise.
fn volume(n: [i32; 3], size: f32, centre: [f32; 3], upright: bool, v: &[f32]) -> Vec<u8> {
    let mut b = big(&[1, n[0], n[1], n[2], 1, 3, 0]);
    b.extend(1i16.to_be_bytes());
    let axes = if upright {
        [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0]
    } else {
        [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
    };
    b.extend(floats([size; 3].into_iter().chain(axes).chain(centre)));
    b.resize(284, 0);
    b.extend(floats(v.iter().copied()));
    b.extend(floats([2000.0, 0.5, 30.0, 0.0, 0.0]));
    b
}

/// The functional volume: brighter in the cortex around each octahedron than inside it, nothing far outside.
fn image(n: [i32; 3], size: i32, row: &mut Row) -> Vec<f32> {
    let mut v = Vec::new();
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                // (twice the places in mm, so that they are whole)
                let at = [n[0] - 2 * i, 2 * j - n[1], 2 * k - n[2]].map(|c| c * size);
                let far = [-AWAY, AWAY].map(|x| (at[0] - 2 * x).abs() + at[1].abs() + at[2].abs());
                let far = far[0].min(far[1]);
                let tissue = match far {
                    ..=26 => 80,
                    27..=33 => 100,
                    34..=48 => 125,
                    _ => 0,
                };
                let noise = if tissue == 0 { 0 } else { row.next(49) - 24 };
                v.push((8 * tissue + noise) as f32 / 8.0);
            }
        }
    }
    v
}

/// The regions of the parcellation: a name and its colour.
const REGIONS: [(&str, [i32; 3]); 3] = [
    ("cuneus", [220, 20, 100]),
    ("fusiform", [180, 220, 140]),
    ("precentral", [60, 20, 220]),
];

fn annotation(vertices: usize) -> Vec<u8> {
    let colour = |c: [i32; 3]| c[0] + (c[1] << 8) + (c[2] << 16);
    let mut b = big(&[vertices as i32]);
    for v in 0..vertices {
        b.extend(big(&[v as i32, colour(REGIONS[v * 3 / vertices].1)]));
    }
    let text = |t: &str| [big(&[t.len() as i32 + 1]), t.as_bytes().to_vec(), vec![0]].concat();
    b.extend(big(&[1, -2, REGIONS.len() as i32]));
    b.extend(text("made"));
    b.extend(big(&[REGIONS.len() as i32]));
    for (k, (name, c)) in REGIONS.iter().enumerate() {
        b.extend(big(&[k as i32]));
        b.extend(text(name));
        b.extend(big(&[c[0], c[1], c[2], 0]));
    }
    b
}

/// The subject `s` and the volumes in a folder.
pub fn made(dir: &Path) {
    let mut row = Row(88_172_645_463_325_252);
    let put = |name: &str, b: Vec<u8>| {
        let to = dir.join(name);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::write(to, b).expect("written");
    };
    for (h, x) in [("lh", -AWAY), ("rh", AWAY)] {
        let (at, faces) = surface(x, &mut row);
        let n = at.len();
        let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
        b.extend(big(&[n as i32, faces.len() as i32]));
        b.extend(floats(at.iter().flatten().copied()));
        b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
        put(&format!("s/surf/{h}.white"), b);
        let mut b = vec![0xff; 3];
        b.extend(big(&[n as i32, faces.len() as i32, 1]));
        b.extend(floats((0..n).map(|_| (32 + row.next(33)) as f32 / 16.0)));
        put(&format!("s/surf/{h}.thickness"), b);
        let kept: Vec<usize> = (0..n).filter(|v| v % 9 != 4).collect();
        let mut t = format!("#!ascii label , from subject s\n{}\n", kept.len());
        for v in kept {
            t += &format!("{v} 0 0 0 0\n");
        }
        put(&format!("s/label/{h}.cortex.label"), t.into_bytes());
        put(&format!("s/label/{h}.aparc.annot"), annotation(n));
        let aims = (0..n)
            .map(|_| row.next(41) as f32 - 5.0)
            .collect::<Vec<_>>();
        put(
            &format!("{h}.aims.mgh"),
            volume([n as i32, 1, 1], 1.0, [0.0; 3], true, &aims),
        );
    }
    let orig = vec![0.0; 32 * 32 * 32];
    put(
        "s/mri/orig.mgh",
        volume([32; 3], 2.0, [1.0, -2.0, 3.0], true, &orig),
    );
    let n = [28, 16, 15];
    put(
        "mov.mgh",
        volume(n, 3.0, [2.5, -2.0, 2.0], false, &image(n, 3, &mut row)),
    );
    let shift = |row: &mut Row| (row.next(12) - 3) as f32 / 8.0;
    let map: Vec<f32> = (0..n[0] * n[1] * n[2]).map(|_| shift(&mut row)).collect();
    put("map.mgh", volume(n, 3.0, [2.5, -2.0, 2.0], false, &map));
    let start = "s\n3\n3\n0.15\n1 0 0 1.25\n0 0 1 -0.5\n0 -1 0 0.75\n0 0 0 1\nround\n";
    put("start.dat", start.into());
}
