// SPDX-License-Identifier: Apache-2.0
//! NIfTI files with a text header (`.nia`), which ITK 5.4.5 writes through nifti_clib
//! (`nifti_image_to_ascii`, public domain) and cannot read back: an XML-like header, then the
//! voxels in binary. Ported from ITK's bundled nifti_clib; see `PROVENANCE.md`.

use larmorx_core::cfmt::ostream;

use super::super::header::NiftiHeader;
use super::write::{M33, mat33_determ};

type M44 = [[f32; 4]; 4];

/// `nifti_mat44_inverse` (its `long double` constants do not survive the rounding to float).
fn inverse(r: &M44) -> M44 {
    let m = |i: usize, j: usize| f64::from(r[i][j]);
    let (r11, r12, r13, v1) = (m(0, 0), m(0, 1), m(0, 2), m(0, 3));
    let (r21, r22, r23, v2) = (m(1, 0), m(1, 1), m(1, 2), m(1, 3));
    let (r31, r32, r33, v3) = (m(2, 0), m(2, 1), m(2, 2), m(2, 3));
    let mut deti =
        r11 * r22 * r33 - r11 * r32 * r23 - r21 * r12 * r33 + r21 * r32 * r13 + r31 * r12 * r23
            - r31 * r22 * r13;
    if deti != 0.0 {
        deti = 1.0 / deti;
    }
    let f = |x: f64| (deti * x) as f32;
    [
        [
            f(r22 * r33 - r32 * r23),
            f(-r12 * r33 + r32 * r13),
            f(r12 * r23 - r22 * r13),
            f(
                -r12 * r23 * v3 + r12 * v2 * r33 + r22 * r13 * v3 - r22 * v1 * r33 - r32 * r13 * v2
                    + r32 * v1 * r23,
            ),
        ],
        [
            f(-r21 * r33 + r31 * r23),
            f(r11 * r33 - r31 * r13),
            f(-r11 * r23 + r21 * r13),
            f(
                r11 * r23 * v3 - r11 * v2 * r33 - r21 * r13 * v3 + r21 * v1 * r33 + r31 * r13 * v2
                    - r31 * v1 * r23,
            ),
        ],
        [
            f(r21 * r32 - r31 * r22),
            f(-r11 * r32 + r31 * r12),
            f(r11 * r22 - r21 * r12),
            f(
                -r11 * r22 * v3 + r11 * r32 * v2 + r21 * r12 * v3 - r21 * r32 * v1 - r31 * r12 * v2
                    + r31 * r22 * v1,
            ),
        ],
        [0.0, 0.0, 0.0, if deti == 0.0 { 0.0 } else { 1.0 }],
    ]
}

/// `nifti_mat44_to_orientation`: where each axis points, or `None` for a matrix without three
/// directions.
fn orientation(r: &M44) -> Option<[&'static str; 3]> {
    let dot = |a: &[f32; 3], b: &[f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let norm = |a: &[f32; 3]| f64::from(dot(a, a)).sqrt() as f32;
    let unit = |a: [f32; 3]| {
        let n = norm(&a);
        (n != 0.0).then(|| a.map(|x| x / n))
    };
    let less = |a: [f32; 3], b: &[f32; 3]| -> Option<[f32; 3]> {
        let v = dot(b, &a);
        if f64::from(v).abs() > 1.0e-4 {
            unit(std::array::from_fn(|i| a[i] - v * b[i]))
        } else {
            Some(a)
        }
    };
    let column = |j: usize| [r[0][j], r[1][j], r[2][j]];
    let i = unit(column(0))?;
    let j = less(unit(column(1))?, &i)?;
    let k = unit(column(2)).unwrap_or([
        i[1] * j[2] - i[2] * j[1],
        i[2] * j[0] - j[2] * i[0],
        i[0] * j[1] - i[1] * j[0],
    ]);
    let k = less(less(k, &i)?, &j)?;
    let q: M33 = std::array::from_fn(|a| [i[a], j[a], k[a]]);
    let det = mat33_determ(&q);
    if det == 0.0 {
        return None;
    }
    let mut best = (-666.0f32, [1i32, 2, 3]);
    for a in 0..3usize {
        for b in (0..3usize).filter(|b| *b != a) {
            let c = 3 - a - b;
            for signs in 0..8 {
                let s = [4, 2, 1].map(|bit| if signs & bit == 0 { -1.0f32 } else { 1.0 });
                let mut p: M33 = [[0.0; 3]; 3];
                p[0][a] = s[0];
                p[1][b] = s[1];
                p[2][c] = s[2];
                if mat33_determ(&p) * det <= 0.0 {
                    continue;
                }
                let m = |x: usize| p[x][0] * q[0][x] + p[x][1] * q[1][x] + p[x][2] * q[2][x];
                let trace = m(0) + m(1) + m(2);
                if trace > best.0 {
                    let code = |axis: usize, s: f32| (axis as i32 + 1) * s as i32;
                    best = (trace, [code(a, s[0]), code(b, s[1]), code(c, s[2])]);
                }
            }
        }
    }
    Some(best.1.map(|c| match c {
        1 => "Left-to-Right",
        -1 => "Right-to-Left",
        2 => "Posterior-to-Anterior",
        -2 => "Anterior-to-Posterior",
        3 => "Inferior-to-Superior",
        _ => "Superior-to-Inferior",
    }))
}

/// `escapize_string`: a quoted text with XML's escapes.
fn escaped(text: &[u8]) -> Vec<u8> {
    let mut out = vec![b'\''];
    for &b in text {
        match b {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b'"' => out.extend_from_slice(b"&quot;"),
            b'\'' => out.extend_from_slice(b"&apos;"),
            b'\r' => out.extend_from_slice(b"&#x0d;"),
            b'\n' => out.extend_from_slice(b"&#x0a;"),
            _ => out.push(b),
        }
    }
    out.push(b'\'');
    out
}

fn type_name(datatype: i16) -> &'static str {
    match datatype {
        2 => "UINT8",
        4 => "INT16",
        8 => "INT32",
        16 => "FLOAT32",
        64 => "FLOAT64",
        256 => "INT8",
        512 => "UINT16",
        768 => "UINT32",
        1024 => "INT64",
        1280 => "UINT64",
        _ => "**ILLEGAL**",
    }
}

/// The text header of a file named `name` with the header `h`, the qform's matrix `m` (without the
/// voxel sizes, as ITK leaves it) and its offsets.
pub(super) fn header(name: &str, h: &NiftiHeader, m: &M33, offset: [f32; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut line = |key: &str, value: &[u8]| {
        out.extend_from_slice(b"  ");
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(b" = ");
        out.extend_from_slice(value);
        out.push(b'\n');
    };
    let quote = |s: String| format!("'{s}'").into_bytes();
    let ndim = h.dim[0] as usize;
    line("nifti_type", b"'NIFTI-1A'");
    line("header_filename", &escaped(name.as_bytes()));
    line("image_filename", &escaped(name.as_bytes()));
    line("image_offset", b"'-1'");
    line("ndim", &quote(ndim.to_string()));
    for (i, key) in ["nx", "ny", "nz", "nt", "nu", "nv", "nw"]
        .iter()
        .enumerate()
        .take(ndim)
    {
        line(key, &quote(h.dim[i + 1].to_string()));
    }
    for (i, key) in ["dx", "dy", "dz", "dt", "du", "dv", "dw"]
        .iter()
        .enumerate()
        .take(ndim)
    {
        line(key, &quote(ostream(h.pixdim[i + 1])));
    }
    let nbyper = match h.datatype {
        2 | 256 => 1,
        4 | 512 => 2,
        64 | 1024 | 1280 => 8,
        _ => 4,
    };
    line("datatype", &quote(h.datatype.to_string()));
    line("datatype_name", &quote(type_name(h.datatype).to_owned()));
    let nvox: i64 = h.dim[1..=ndim].iter().product();
    line("nvox", &quote((nvox as u32).to_string()));
    line("nbyper", &quote(nbyper.to_string()));
    line("byteorder", b"'LSB_FIRST'");
    if h.scl_slope != 0.0 {
        line("scl_slope", &quote(ostream(h.scl_slope)));
        line("scl_inter", &quote(ostream(h.scl_inter)));
    }
    if h.intent_code > 0 {
        line("intent_code", &quote(h.intent_code.to_string()));
        line(
            "intent_code_name",
            match h.intent_code {
                1005 => b"'Symmetric Matrix'".as_slice(),
                1006 => b"'Displacement Vector'",
                _ => b"'Vector'",
            },
        );
        for key in ["intent_p1", "intent_p2", "intent_p3"] {
            line(key, b"'0'");
        }
    }
    if h.toffset != 0.0 {
        line("toffset", &quote(ostream(h.toffset)));
    }
    line("xyz_units", b"'2'");
    line("xyz_units_name", b"'mm'");
    line("time_units", b"'8'");
    line("time_units_name", b"'s'");
    let text = |b: &[u8]| super::dictionary::c_string(b, b.len());
    for (key, t) in [
        ("descrip", text(&h.descrip)),
        ("aux_file", text(&h.aux_file)),
    ] {
        if !t.is_empty() {
            line(key, &escaped(&t));
        }
    }
    let list = |m: &M44| {
        let v: Vec<String> = m.iter().flatten().map(|x| ostream(f64::from(*x))).collect();
        quote(v.join(" "))
    };
    let row = |r: &[f64; 4]| r.map(|v| v as f32);
    let qto: M44 = [
        [m[0][0], m[0][1], m[0][2], offset[0]],
        [m[1][0], m[1][1], m[1][2], offset[1]],
        [m[2][0], m[2][1], m[2][2], offset[2]],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let sto: M44 = [
        row(&h.srow_x),
        row(&h.srow_y),
        row(&h.srow_z),
        [0.0, 0.0, 0.0, 1.0],
    ];
    line("qform_code", b"'1'");
    line("qform_code_name", b"'Scanner Anat'");
    line("qto_xyz_matrix", &list(&qto));
    line("qto_ijk_matrix", &list(&inverse(&qto)));
    for (key, v) in [
        ("quatern_b", h.quatern_b),
        ("quatern_c", h.quatern_c),
        ("quatern_d", h.quatern_d),
        ("qoffset_x", h.qoffset_x),
        ("qoffset_y", h.qoffset_y),
        ("qoffset_z", h.qoffset_z),
        ("qfac", h.pixdim[0]),
    ] {
        line(key, &quote(ostream(v)));
    }
    let mut axes = |prefix: &str, m: &M44| {
        if let Some(o) = orientation(m) {
            for (axis, o) in ["i", "j", "k"].iter().zip(o) {
                line(
                    &format!("{prefix}_{axis}_orientation"),
                    &quote(o.to_owned()),
                );
            }
        }
    };
    axes("qform", &qto);
    line("sform_code", b"'1'");
    line("sform_code_name", b"'Scanner Anat'");
    line("sto_xyz_matrix", &list(&sto));
    line("sto_ijk matrix", &list(&inverse(&sto)));
    let mut axes = |prefix: &str, m: &M44| {
        if let Some(o) = orientation(m) {
            for (axis, o) in ["i", "j", "k"].iter().zip(o) {
                line(
                    &format!("{prefix}_{axis}_orientation"),
                    &quote(o.to_owned()),
                );
            }
        }
    };
    axes("sform", &sto);
    line("num_ext", b"'0'");
    let mut whole = b"<nifti_image\n".to_vec();
    whole.append(&mut out);
    whole.extend_from_slice(b"/>\n");
    whole
}
