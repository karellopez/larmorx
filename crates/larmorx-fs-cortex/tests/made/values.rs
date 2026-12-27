// SPDX-License-Identifier: Apache-2.0
//! Beside the made subject: values of its vertices, another subject, registered spheres, registrations, an icosahedron.
#![allow(dead_code)]

use std::path::Path;

use super::made;

/// The frames of the values: past sixteen, so that both of the averages' loops run.
pub const FRAMES: usize = 18;

pub fn big(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// A volume of a voxel a vertex, frame after frame.
pub fn row(n: usize, values: &[f32]) -> Vec<u8> {
    let frames = values.len() / n;
    let mut b = big(&[1, n as i32, 1, 1, frames as i32, 3, 0]);
    b.extend(1i16.to_be_bytes());
    let axes = [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0,
    ];
    b.extend(axes.iter().flat_map(|v| v.to_be_bytes()));
    b.resize(284, 0);
    b.extend(values.iter().flat_map(|v| v.to_be_bytes()));
    b.extend([0u8; 20]);
    b
}

/// Where a surface file's counts begin, and its vertices.
pub fn vertices(b: &[u8]) -> (usize, usize) {
    let title = b.windows(2).position(|w| w == b"\n\n").expect("a title");
    let n = i32::from_be_bytes(*b[title + 2..].first_chunk().expect("a count"));
    (title + 2, n as usize)
}

/// A surface with every place taken through `f`.
pub fn moved(b: &[u8], f: impl Fn([f32; 3]) -> [f32; 3]) -> Vec<u8> {
    let mut b = b.to_vec();
    let (at, n) = vertices(&b);
    for v in 0..n {
        let to = &mut b[at + 8 + 12 * v..][..12];
        let numbers = to.as_chunks_mut::<4>().0;
        let place = [0, 1, 2].map(|k| f32::from_be_bytes(numbers[k]));
        for (to, x) in numbers.iter_mut().zip(f(place)) {
            *to = x.to_be_bytes();
        }
    }
    b
}

/// The made subject `s` and beside it: spheres of its two sides around the middle, a subject `t` with fewer vertices' places changed, values
/// (whole ones, some that are no numbers, a paint file, a selective average), a patch, registrations, an icosahedron.
pub fn more(at: &Path) {
    made(at);
    let read = |n: &str| std::fs::read(at.join(n)).expect("a file");
    let write = |n: &str, b: &[u8]| {
        let to = at.join(n);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::write(to, b).expect("written");
    };
    let (left, right) = (read("s/surf/lh.white"), read("s/surf/rh.white"));
    write(
        "s/surf/lh.sphere.reg",
        &moved(&left, |[x, y, z]| [4.0 * (x + 18.0), 4.0 * y, 4.0 * z]),
    );
    write("s/surf/lh.orig", &left);
    write(
        "t/surf/lh.sphere.reg",
        &moved(&right, |[x, y, z]| {
            [4.0 * (x - 18.0) + 2.0, 4.0 * z, -4.0 * y]
        }),
    );
    write("t/surf/lh.white", &right);
    write("t/surf/lh.orig", &right);
    write("t/label/lh.cortex.label", &read("s/label/rh.cortex.label"));
    let n = vertices(&left).1;
    let mut state = 9u32;
    let mut next = |m: u32| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) % m
    };
    let values: Vec<f32> = (0..n * FRAMES)
        .map(|k| {
            if k % n % 9 == 4 {
                0.0
            } else {
                next(1601) as f32 / 16.0 - 40.0
            }
        })
        .collect();
    write("v.mgh", &row(n, &values));
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.0, -0.0];
    let strange = values[..2 * n].iter().enumerate();
    let strange = strange.map(|(k, &v)| if k % 97 == 7 { odd[k / 97 % 5] } else { v });
    write("odd.mgh", &row(n, &strange.collect::<Vec<f32>>()));
    let averages: Vec<f32> = values[..4 * n].iter().map(|v| v.abs()).collect();
    write("avg.mgh", &row(n, &averages));
    let header = "TR 2\nTimeWindow 20\nTPreStim 4\nnCond 2\nNh 1\nversion 2\nTER 2\nDOF 100\nNPerCond 10 12\nnruns 1\nntp 90\nnrows 1\nncols 9\nnskip 0\nDTOrder 0\nRescaleFactor 1\nHanningRadius 0\nnNoiseAC 0\nBrainAirSeg 0\nGammaFit 0\nNullCondId 0\nSumXtX\n5\nhCovMtx\n0.25\nCondIdMap 0 1\n";
    write("avg.dat", header.as_bytes());
    let three = |k: usize| [(k >> 16) as u8, (k >> 8) as u8, k as u8];
    let some: Vec<usize> = (0..n).filter(|k| k % 3 == 0).collect();
    let mut paint = vec![0, 0];
    paint.extend(three(some.len()));
    for &k in &some {
        paint.extend(three(k));
        paint.extend((k as f32 / 8.0 + 0.5).to_be_bytes());
    }
    write("p.w", &paint);
    // (the half of the left side that looks up)
    let (begin, _) = vertices(&left);
    let place = |v: usize| &left[begin + 8 + 12 * v..][..12];
    let up = |v: usize| f32::from_be_bytes(*place(v)[8..].first_chunk().expect("z")) > 3.0;
    let kept: Vec<usize> = (0..n).filter(|&v| up(v)).collect();
    let mut patch = big(&[-1, kept.len() as i32]);
    for &v in &kept {
        patch.extend((v as i32 + 1).to_be_bytes());
        patch.extend(place(v));
    }
    write("s/surf/lh.up.patch", &patch);
    let rows = "0 -1 0 0.5\n1 0 0 -1\n0 0 1 0.25\n0 0 0 1\n";
    write("tk.dat", format!("s\n2\n2\n0.1\n{rows}round\n").as_bytes());
    write(
        "mirror.dat",
        format!(
            "s\n2\n2\n0.1\n{}round\n",
            rows.replace("-1 0 0.5", "1 0 0.5")
        )
        .as_bytes(),
    );
    write("s/mri/transforms/talairach.xfm", b"MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n1.125 0 0 2\n0 0.875 0.0625 -5\n0 0 1.25 3.5;\n");
    write("s/mri/orig.mgz", &read("s/mri/orig.mgh"));
    let (a, b) = (0.5257f32, 0.8507f32);
    let ico = [
        [0.0, 0.0, 1.0],
        [0.8944, 0.0, 0.4472],
        [0.2764, b, 0.4472],
        [-0.7236, a, 0.4472],
        [-0.7236, -a, 0.4472],
        [0.2764, -b, 0.4472],
        [0.7236, -a, -0.4472],
        [0.7236, a, -0.4472],
        [-0.2764, b, -0.4472],
        [-0.8944, 0.0, -0.4472],
        [-0.2764, -b, -0.4472],
        [0.0, 0.0, -1.0],
    ];
    let faces = [
        [1, 5, 4],
        [1, 6, 5],
        [1, 2, 6],
        [1, 3, 2],
        [1, 4, 3],
        [4, 9, 3],
        [4, 10, 9],
        [4, 5, 10],
        [5, 11, 10],
        [5, 6, 11],
        [6, 7, 11],
        [6, 2, 7],
        [2, 8, 7],
        [2, 3, 8],
        [3, 9, 8],
        [9, 10, 12],
        [10, 11, 12],
        [11, 7, 12],
        [7, 8, 12],
        [8, 9, 12],
    ];
    let mut text = "12\n".to_owned();
    for (k, [x, y, z]) in (1..).zip(ico) {
        text += &format!("{k} {x} {y} {z}\n");
    }
    text += "20\n";
    for (k, [a, b, c]) in (1..).zip(faces) {
        text += &format!("{k} {a} {b} {c}\n");
    }
    write("lib/bem/ic0.tri", text.as_bytes());
}
