// SPDX-License-Identifier: Apache-2.0
//! Small surface files made by the tests: triangle and quadrangle files, their tags and geometries, from plain arithmetic.
#![allow(dead_code)]

/// A surface's positions and faces.
pub type Shape = (Vec<[f32; 3]>, Vec<[i32; 3]>);

/// An octahedron of `size` mm around (3, -4, 5), no two vertices alike.
pub fn octahedron(size: f32) -> Shape {
    let at = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    let v = at
        .iter()
        .enumerate()
        .map(|(i, p): (usize, &[f32; 3])| {
            [
                3.0 + p[0] * size + i as f32 / 64.0,
                -4.0 + p[1] * size - i as f32 / 32.0,
                5.0 + p[2] * size,
            ]
        })
        .collect();
    let f = vec![
        [0, 1, 4],
        [1, 2, 4],
        [2, 3, 4],
        [3, 0, 4],
        [1, 0, 5],
        [2, 1, 5],
        [3, 2, 5],
        [0, 3, 5],
    ];
    (v, f)
}

/// The octahedron with each face cut in four `times` times, every vertex moved to `size` from the centre: 6, 18, 66, 258
/// vertices. (The square root is the same everywhere.)
pub fn ball(times: usize, size: f32) -> Shape {
    let mut faces = octahedron(1.0).1;
    let mut at = vec![
        [1.0f32, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    for _ in 0..times {
        let mut middle: Vec<([i32; 2], i32)> = Vec::new();
        let mut cut = Vec::new();
        for f in &faces {
            let mut half = |a: i32, b: i32| {
                let edge = [a.min(b), a.max(b)];
                if let Some((_, v)) = middle.iter().find(|(e, _)| *e == edge) {
                    return *v;
                }
                let (p, q) = (at[a as usize], at[b as usize]);
                at.push([0, 1, 2].map(|k| (p[k] + q[k]) / 2.0));
                let v = at.len() as i32 - 1;
                middle.push((edge, v));
                v
            };
            let [a, b, c] = *f;
            let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
            cut.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
        }
        faces = cut;
    }
    for p in &mut at {
        let far = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        *p = p.map(|c| c / far * size);
    }
    (at, faces)
}

/// Two pairs of faces back to back on one edge: vertices without a normal, which a read moves.
pub fn folded() -> Shape {
    (
        vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.5, 0.0],
            [3.0, 8.0, 1.0],
            [-7.0, 2.0, 6.0],
        ],
        vec![[0, 1, 2], [0, 2, 1], [0, 3, 2], [0, 2, 3]],
    )
}

/// A fan of `n` faces around vertex 0.
pub fn fan(n: i32) -> Shape {
    let v = (0..n + 2)
        .map(|i| [i as f32 / 8.0, (i * i % 17) as f32 / 4.0, (i % 5) as f32])
        .collect();
    (v, (1..=n).map(|i| [0, i, i + 1]).collect())
}

pub fn int(v: i32) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn three(v: i32) -> Vec<u8> {
    v.to_be_bytes()[1..].to_vec()
}

fn floats(p: &[f32; 3]) -> Vec<u8> {
    p.iter().flat_map(|c| c.to_be_bytes()).collect()
}

/// A geometry's block: a head's, of another size and place with `other`.
pub fn block(valid: i32, other: bool) -> Vec<u8> {
    let (size, voxel, centre) = if other {
        (
            "176 256 192",
            "8.000000119209290e-01 1.000000000000000e+00 1.200000047683716e+00",
            "4.250000000000000e+00 -1.850000000000000e+01 7.125000000000000e+00",
        )
    } else {
        (
            "256 256 256",
            "1.000000000000000e+00 1.000000000000000e+00 1.000000000000000e+00",
            "5.000000000000000e-01 -1.725000000000000e+01 1.212500000000000e+01",
        )
    };
    let state = if valid == 0 { "invalid" } else { "valid" };
    format!(
        "valid = {valid}  # volume info {state}\nfilename = orig.mgz\nvolume = {size}\nvoxelsize = {voxel}\nxras   = -1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\nyras   = 0.000000000000000e+00 0.000000000000000e+00 -1.000000000000000e+00\nzras   = 0.000000000000000e+00 1.000000000000000e+00 0.000000000000000e+00\ncras   = {centre}\n"
    )
    .into_bytes()
}

/// A command line's tag, its length as given or its own.
pub fn command(line: &str, length: Option<i64>) -> Vec<u8> {
    let mut b = int(3);
    b.extend(length.unwrap_or(line.len() as i64 + 1).to_be_bytes());
    b.extend(line.bytes());
    b.push(0);
    b
}

/// A tag of a number, a length and bytes.
pub fn tag(number: i32, bytes: &[u8]) -> Vec<u8> {
    let mut b = int(number);
    b.extend((bytes.len() as i64).to_be_bytes());
    b.extend(bytes);
    b
}

/// The real-RAS flag, a geometry and a command line, as FreeSurfer writes them.
pub fn tags(real: i32, valid: i32, other: bool) -> Vec<u8> {
    [
        int(2),
        int(real),
        int(20),
        block(valid, other),
        command("mris_inflate a b", None),
    ]
    .concat()
}

/// A triangle file with this creator's line.
pub fn triangles_by(shape: &Shape, line: &str, tags: &[u8]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend(line.bytes());
    b.extend(int(shape.0.len() as i32));
    b.extend(int(shape.1.len() as i32));
    b.extend(shape.0.iter().flat_map(floats));
    b.extend(shape.1.iter().flatten().flat_map(|&v| int(v)));
    b.extend(tags);
    b
}

/// A triangle file.
pub fn triangles(shape: &Shape, tags: &[u8]) -> Vec<u8> {
    triangles_by(shape, "created by nobody on a day\n\n", tags)
}

/// A quadrangle file's form.
#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    Hundredths,
    Floats,
    Old,
}

/// A quadrangle file of these quadrangles.
pub fn quadrangles(at: &[[f32; 3]], quads: &[[i32; 4]], form: Form, tags: &[u8]) -> Vec<u8> {
    let mut b = match form {
        Form::Hundredths => vec![0xff, 0xff, 0xff],
        Form::Floats => vec![0xff, 0xff, 0xfd],
        Form::Old => vec![],
    };
    b.extend(three(at.len() as i32));
    b.extend(three(quads.len() as i32));
    for (v, p) in at.iter().enumerate() {
        if form == Form::Hundredths {
            b.extend(p.iter().flat_map(|c| ((c * 100.0) as i16).to_be_bytes()));
        } else {
            b.extend(floats(p));
        }
        if form == Form::Old {
            let mine: Vec<i32> = (0..quads.len() as i32)
                .filter(|&q| quads[q as usize].contains(&(v as i32)))
                .collect();
            b.push(mine.len() as u8);
            b.extend(mine.into_iter().flat_map(three));
        }
    }
    b.extend(quads.iter().flatten().flat_map(|&v| three(v)));
    b.extend(tags);
    b
}

/// The octahedron's faces as quadrangles: pairs of triangles, and one triangle alone in each of the two ways to say it.
pub const QUADS: [[i32; 4]; 5] = [
    [0, 1, 2, 4],
    [2, 3, 0, 4],
    [1, 0, 3, 5],
    [3, 2, 2, 5],
    [2, 1, 1, 5],
];

/// A linear transform's text form.
pub const XFM: &[u8] = b"MNI Transform File\n% tkregister2\n\nTransform_Type = Linear;\nLinear_Transform =\n1.125 0.03125 -0.0625 -1.5\n-0.015625 1.0625 0.25 -20.25\n0.046875 -0.1875 1.25 3.5;\n";
