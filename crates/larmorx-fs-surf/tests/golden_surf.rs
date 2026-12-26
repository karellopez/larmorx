// SPDX-License-Identifier: Apache-2.0
//! Golden cases of the surface files' clean room (`specs/freesurfer-surfio.md` §170, CLAUDE.md rule 10): the open probe's
//! commands (`tests/surf_cmd/`) on small files made by plain arithmetic, in both defect modes, one SHA-256 per group over
//! every result line (the surfaces, the files written, both streams, the notices), recorded on Linux x86-64 and checked on
//! every platform. At most 260 vertices a surface.
//!
//! Record: `FS_SURF_GOLDEN_RECORD=1 cargo test -p larmorx-fs-surf --test golden_surf -- --nocapture` prints `GOLDEN <case>
//! <sha256>` for each case instead of checking it (`FS_SURF_GOLDEN_DUMP=<dir>` also writes each group's lines and results).

mod surf_cmd;
mod surf_files;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};
use surf_cmd::args::hexbytes;
use surf_files::*;

const GOLDEN: &[(&str, &str)] = &[
    (
        "names.fix",
        "b68f511c54787b8e5b314d0c0d6dfd7e5d6615879a6b9f8e7d919f86f50ee69c",
    ),
    (
        "names.reproduce",
        "e70f8be97176c92809a3ea0b758ccccd2632e0fccb1f3c6bf863a0eb38f463ca",
    ),
    (
        "triangles.fix",
        "c76876fdc97b6241606aefffbd25bc9cf9408debb6edb4345d8b0f3d21298a53",
    ),
    (
        "triangles.reproduce",
        "98268f9b38793b1067c966311592ae559ab7f771044fb9663320c16990bb8a16",
    ),
    (
        "quadrangles.fix",
        "54096dec59e464477db3c38e503528fd05b6a392e312fefaf106c83e3ad837d7",
    ),
    (
        "quadrangles.reproduce",
        "6b608e7d10305c534072e9a430eb5c81b6f17f4d6b55f9a4e68b11e0ac846a73",
    ),
    (
        "written.fix",
        "9f700fcd827478906529d913706301ddc23aac277086d3755333d5826da341d4",
    ),
    (
        "written.reproduce",
        "1b5e8c2d5d5f7d0415f21fae97fa35e3b5d68c523319d54bc16543298e9393fc",
    ),
    (
        "again.fix",
        "4809319c813ab4d7c1ebd0fc3f007f0f3b12353e4ee73d6b4ad8b3b3931155c9",
    ),
    (
        "again.reproduce",
        "62ffd9c6ec189f9dbd09638920abeb4c166fa22e17a9e616d901293ab1d32ae5",
    ),
    (
        "positions.fix",
        "091eedd1bf5ed17ca31a615f02fc4e0a06f6549d433e9a3da5769e73ad412abe",
    ),
    (
        "positions.reproduce",
        "29df970408a670876d275315efd9724e7d4ca5942f442a97169af52cf978a13f",
    ),
    (
        "measures.fix",
        "923d486af3b1c47e0bc93263c796b3eab60ba771491633407c097feaf449eee1",
    ),
    (
        "measures.reproduce",
        "855c8756e0b0fb2b11d578b942860072f0f150cdd05474be68b85ec78ce6a799",
    ),
    (
        "forms.fix",
        "f30210f3797ee21a3e85153d241a0a1cbc8c4be4fcf50b2939e3dbb628d16750",
    ),
    (
        "forms.reproduce",
        "b4b4907f069fa497cf0f5e625cd60bc9d65ded9ae8f78af639f3bc63ead8dcba",
    ),
    (
        "values.fix",
        "3fda388270087003997e8eeac7cee39d0ef220acaf7efa2684945e28ce9545bc",
    ),
    (
        "values.reproduce",
        "e920bf46b979d0d46fe45ef0a462fa64820afd1ea3ed89992f00fd90d40e5e17",
    ),
    (
        "bent.fix",
        "bd316a6bc7685444d61fcc149e40d322e8dcaf47b146d54c88aab0bb445a8ac1",
    ),
    (
        "bent.reproduce",
        "bd316a6bc7685444d61fcc149e40d322e8dcaf47b146d54c88aab0bb445a8ac1",
    ),
];

/// The licence check's own switch: nothing to larmorx, and the lines run on the probe too.
const SIDE: &str = "+env=SURFER_SIDEDOOR=1 ";
const WHEN: &str = "+env=SURFER_SIDEDOOR=1 +env=FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING=a_day +env=USER=me ";

fn x(name: &str) -> String {
    hexbytes(name.as_bytes())
}

/// FILES.
fn files(list: &[(&str, &[u8])]) -> String {
    let mut s = list.len().to_string();
    for (name, bytes) in list {
        s += &format!(" {} {}", x(name), hexbytes(bytes));
    }
    s
}

fn f(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn names() -> Vec<String> {
    let mut l: Vec<String> = [
        "lh.x",
        "lh.x.asc",
        "x.GEO",
        "x.tri",
        "x.Ico",
        "x.vtk",
        "x.stl",
        "a.b/x.gii",
        "x.mgh",
        "x.MGH",
        "x.mgz",
        "x.annot",
        "x.label",
        "x.nii",
        "x.nii.gz",
        "x.img",
        "x.bhdr",
        "x_000.bfloat",
        "lh.x@tri",
        "x@x@vtk",
        "x.asc#1",
        "x.tri@",
        "#.tri",
        "",
        "/",
        "a.tri/",
        ".",
    ]
    .iter()
    .map(|n| format!("snt {}", x(n)))
    .collect();
    let good = triangles(&octahedron(10.0), &tags(0, 1, false));
    for n in ["lh.white", "surf/x.mgz", "x.MGH", "lh.white.gii"] {
        for g in ["", "+env=FS_GII=.gii "] {
            l.push(format!("{SIDE}{g}srd 0 {} 1", x(n)));
        }
    }
    for g in ["", "+env=FS_GII=.gii ", "+env=FS_GII=gii "] {
        let one = files(&[("lh.white", &good)]);
        let both = files(&[("lh.white", &good), ("lh.white.gii", b"x")]);
        l.push(format!("{SIDE}{g}srd {one} {} 1", x("lh.white")));
        l.push(format!("{SIDE}{g}srd {both} {} 1", x("lh.white")));
    }
    for n in ["surf/Rh.x", "both.x", "r", "a/rh/x", "lh.a b", "lh.x@tri"] {
        let one = files(&[(n, &good)]);
        l.push(format!("{SIDE}srd {one} {} 1", x(n)));
    }
    for b in [&b""[..], b"\xff\xff", b"\xff\xff\xfe", b"\0\0\0"] {
        let one = files(&[("lh.white", b)]);
        l.push(format!("{SIDE}srd {one} {} 1", x("lh.white")));
    }
    l
}

fn read(bytes: &[u8]) -> String {
    format!(
        "srd {} {} 1",
        files(&[("surf/lh.a", bytes)]),
        x("surf/lh.a")
    )
}

fn triangle_files() -> Vec<String> {
    let o = octahedron(25.0);
    let v = tags(0, 1, false);
    let mut b: Vec<Vec<u8>> = Vec::new();
    for t in [
        vec![],
        v.clone(),
        tags(1, 1, true),
        tags(1, 0, false),
        [
            tag(32, &80000f32.to_be_bytes()),
            tags(0, 1, true),
            tag(77, b"abc"),
            int(1),
            int(9),
        ]
        .concat(),
        [int(0), v.clone()].concat(),
        [int(20), block(1, false)[33..].to_vec()].concat(),
        [int(2), vec![0, 0]].concat(),
        [command("abc", Some(2)), v.clone()].concat(),
        [command("abc", Some(40)), v.clone()].concat(),
        [command("abc", Some(-1)), v.clone()].concat(),
        command("abc", Some(-2)),
        [v.clone(), command("a", None).repeat(1001)].concat(),
        [tag(24, b"NIFTI_XFORM_TALAIRACH"), v.clone()].concat(),
    ] {
        b.push(triangles(&o, &t));
    }
    let long = "q".repeat(260) + "\n\n";
    for line in ["", "\n", "a\r\n\r\n\n", &long] {
        b.push(triangles_by(&o, line, &v));
    }
    let whole = triangles(&o, &v);
    b.push(whole[..29 + 8 + 30].to_vec());
    b.push(whole[..29 + 8 + 72 + 41].to_vec());
    for (k, c) in [
        (1, 10000.0),
        (2, 10000.5),
        (0, f32::NAN),
        (1, f32::NEG_INFINITY),
    ] {
        let mut far = o.clone();
        far.0[2][k] = c;
        b.push(triangles(&far, &v));
    }
    for n in [-1, 6, i32::MAX] {
        let mut out = o.clone();
        out.1[3][1] = n;
        b.push(triangles(&out, &v));
    }
    let mut counts = whole.clone();
    counts[29..33].copy_from_slice(&int(-5));
    b.push(counts);
    b.push(triangles(&fan(200), &v));
    b.push(triangles(&fan(256), &v));
    b.push(triangles(&folded(), &v));
    let mut l: Vec<String> = b.iter().map(|b| format!("{SIDE}{}", read(b))).collect();
    l.push(format!("{SIDE}+env=FS_SKIP_TAGS=1 {}", read(&whole)));
    l.push(format!("{SIDE}+gdiag=10000040 {}", read(&whole)));
    // a Talairach transform beside the surface
    for text in [XFM, b"nonsense\n"] {
        for t in [&v, &tags(0, 0, false)] {
            let two = files(&[
                ("a/surf/lh.b", &triangles(&o, t)),
                ("a/mri/transforms/talairach.xfm", text),
            ]);
            l.push(format!("{SIDE}srd {two} {} 1", x("a/surf/lh.b")));
        }
    }
    l
}

fn quadrangle_files() -> Vec<String> {
    let o = octahedron(20.0);
    let v = tags(0, 1, false);
    let mut l = Vec::new();
    for form in [Form::Hundredths, Form::Floats, Form::Old] {
        for t in [
            v.clone(),
            [tag(32, &91_234f32.to_be_bytes()), tags(1, 1, true)].concat(),
        ] {
            l.push(quadrangles(&o.0, &QUADS, form, &t));
        }
    }
    l.push(quadrangles(
        &o.0,
        &[[0, 1, 2, 6], [0, 1, 2, 3]],
        Form::Floats,
        &v,
    ));
    l.push(quadrangles(&[], &QUADS, Form::Floats, &v));
    l.push(quadrangles(&o.0[..1], &QUADS, Form::Hundredths, &v));
    l.push(quadrangles(
        &o.0,
        &QUADS,
        Form::Floats,
        &command("abc", Some(-2)),
    ));
    l.push(quadrangles(&o.0, &QUADS, Form::Floats, &v)[..60].to_vec());
    let mut l: Vec<String> = l.iter().map(|b| format!("{SIDE}{}", read(b))).collect();
    let old = quadrangles(&o.0, &QUADS, Form::Old, &v);
    l.push(format!("{SIDE}+gdiag=10000040 {}", read(&old)));
    l
}

/// SURF: a surface to write.
fn surface(
    shape: &Shape,
    kind: i32,
    real: i32,
    geometry: &str,
    area: f32,
    commands: &[&str],
    talairach: &str,
) -> String {
    let at: Vec<u8> = shape
        .0
        .iter()
        .flatten()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    let faces: Vec<u8> = shape
        .1
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut c = commands.len().to_string();
    for line in commands {
        c += &format!(" {}", x(line));
    }
    format!(
        "{kind} {} {} {} {} {real} {geometry} {} {c} {talairach} 0 {}",
        shape.0.len(),
        shape.1.len(),
        hexbytes(&at),
        hexbytes(&faces),
        f(area),
        x("lh.x")
    )
}

/// G: a geometry of voxels of these sizes.
fn geometry(valid: i32, voxel: [f32; 3]) -> String {
    let mut s = format!("{valid} 176 256 256");
    let n = [
        -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.5, -17.25, 12.125, 0.0, 0.0, 0.0,
    ];
    for v in voxel {
        s += &format!(" {}", f(v));
    }
    s += " 1";
    for v in n {
        s += &format!(" {}", f(v));
    }
    s + " " + &x("orig.mgz")
}

fn written() -> Vec<String> {
    let o = octahedron(12.0);
    let good = geometry(1, [1.0, 0.75, 1.25]);
    let bad = geometry(0, [1.0; 3]);
    let flat = geometry(1, [1.0, 0.0, 1.0]);
    let matrix = {
        let m = [
            1.1f32, 0.02, -0.03, -1.5, -0.01, 1.05, 0.2, -20.25, 0.04, -0.2, 1.2, 3.5, 0.0, 0.0,
            0.0, 1.0,
        ];
        m.iter().fold("4 4".to_string(), |s, &v| s + " " + &f(v))
    };
    let had = files(&[("surf/", b"")]);
    let mut l = Vec::new();
    for kind in [3, 0] {
        for (real, g, area, commands, tal) in [
            (0, &good, 0.0, &[][..], "null"),
            (1, &good, 80000.0, &["mris_smooth a", ""][..], "null"),
            (0, &bad, 1e-8, &["a\tb"][..], "null"),
            (2, &bad, f32::NAN, &[][..], "null"),
            (0, &bad, f32::EPSILON, &[][..], matrix.as_str()),
            (0, &flat, 0.0, &["x"][..], "null"),
        ] {
            let s = surface(&o, kind, real, g, area, commands, tal);
            l.push(format!("{WHEN}swr {had} {s} {}", x("surf/lh.out")));
        }
    }
    let s = surface(&o, 3, 0, &good, 0.0, &["a"], "null");
    l.push(format!(
        "{WHEN}+env=TRIANGULARSURFACE_NOEXTRA_WRITE=1 swr {had} {s} {}",
        x("lh.out")
    ));
    l.push(format!(
        "{WHEN}+gdiag=10000040 swr {had} {s} {}",
        x("x.annot")
    ));
    l.push(format!("{WHEN}swr {had} {s} {}", x("missing/lh.x")));
    let other = files(&[("lh.out.gii", b"g")]);
    l.push(format!("{WHEN}swr {other} {s} {}", x("lh.out")));
    let older = files(&[("lh.out", b"older")]);
    l.push(format!("{WHEN}swr {older} {s} {}", x("lh.out")));
    l.push(format!(
        "{WHEN}+env=FS_GII=.gii swr {older} {s} {}",
        x("lh.out")
    ));
    l
}

fn again() -> Vec<String> {
    let o = octahedron(30.0);
    let mut l = Vec::new();
    for b in [
        triangles(&o, &tags(0, 1, false)),
        triangles(&o, &tags(1, 1, true)),
        triangles(&folded(), &tags(0, 1, true)),
        quadrangles(&o.0, &QUADS, Form::Hundredths, &tags(0, 1, false)),
        quadrangles(&o.0, &QUADS, Form::Floats, &tags(1, 1, true)),
    ] {
        for k in [0, 1] {
            let one = files(&[("lh.a", &b)]);
            l.push(format!("{WHEN}srw {one} {} {k} {}", x("lh.a"), x("lh.b")));
        }
    }
    let two = files(&[
        ("a/surf/lh.b", &triangles(&o, &tags(0, 0, false))),
        ("a/mri/transforms/talairach.xfm", XFM),
    ]);
    l.push(format!(
        "{WHEN}srw {two} {} 1 {}",
        x("a/surf/lh.b"),
        x("lh.c")
    ));
    l
}

fn alone() -> Vec<String> {
    let (o, p) = (octahedron(30.0), octahedron(45.0));
    let v = tags(0, 1, false);
    let first = triangles(&o, &v);
    let four = [[0, 1, 2, 4], [2, 3, 0, 4], [1, 0, 3, 5], [3, 2, 1, 5]];
    let mut l = Vec::new();
    for b in [
        triangles(&p, &v),
        triangles(&fan(5), &v),
        quadrangles(&p.0, &four, Form::Hundredths, &v),
        quadrangles(&p.0, &four, Form::Floats, &v),
        quadrangles(&p.0, &four, Form::Old, &v),
        quadrangles(&p.0, &QUADS, Form::Floats, &v),
    ] {
        let one = files(&[("surf/lh.b", &b)]);
        l.push(format!("{SIDE}svo {one} {}", x("surf/lh.b")));
        for n in ["surf/lh.b", "lh.b", "b"] {
            let two = files(&[("surf/lh.a", &first), ("surf/lh.b", &b)]);
            l.push(format!("{SIDE}spo {two} {} {}", x("surf/lh.a"), x(n)));
        }
    }
    for n in ["x.asc", "x.tri", "lh.none"] {
        l.push(format!("{SIDE}svo 0 {}", x(n)));
    }
    let one = files(&[("surf/lh.a", &first)]);
    l.push(format!("{SIDE}spo {one} {} {}", x("surf/lh.a"), x("none")));
    l
}

/// A surface in the text forms and STL, a flag after each vertex and face of the first, and in GIFTI with its numbers as text.
fn texts(s: &Shape, taken: i32) -> Vec<(&'static str, String)> {
    let (n, m) = (s.0.len(), s.1.len());
    let row = |k: usize, tail: &str| format!("{} {} {}{tail}", s.0[k][0], s.0[k][1], s.0[k][2]);
    let vertices =
        |tail: &dyn Fn(usize) -> String| -> String { (0..n).map(|k| row(k, &tail(k))).collect() };
    let faces = |form: &dyn Fn(usize, [i32; 3]) -> String| -> String {
        s.1.iter().enumerate().map(|(k, f)| form(k, *f)).collect()
    };
    let flag = |k: usize| i32::from(k as i32 == taken);
    let array = |intent: &str, kind: &str, n: usize, meta: &str, text: &str| {
        format!(
            "<DataArray Intent=\"NIFTI_INTENT_{intent}\" DataType=\"NIFTI_TYPE_{kind}\" ArrayIndexingOrder=\"RowMajorOrder\" Dimensionality=\"2\" Dim0=\"{n}\" Dim1=\"3\" Encoding=\"ASCII\" Endian=\"LittleEndian\" ExternalFileName=\"\" ExternalFileOffset=\"\"><MetaData>{meta}</MetaData><Data>{text}</Data></DataArray>"
        )
    };
    let side = "<MD><Name>AnatomicalStructurePrimary</Name><Value>CortexRight</Value></MD>";
    vec![
        (
            "asc",
            format!("#!ascii\n{n} {m}\n")
                + &vertices(&|k| format!(" {}\n", flag(k)))
                + &faces(&|k, [a, b, c]| format!("{a} {b} {c} {}\n", flag(k + n))),
        ),
        (
            "vtk",
            format!("# vtk DataFile Version 1.0\nvtk output\nASCII\nDATASET POLYDATA\nPOINTS {n} float\n")
                + &vertices(&|_| "\n".into())
                + &format!("POLYGONS {m} {}\n", 4 * m)
                + &faces(&|_, [a, b, c]| format!("3 {a} {b} {c}\n"))
                + &format!("POINT_DATA {n}\nFIELD FieldData 1\ncurv 1 {n} double\n")
                + &(0..n).map(|k| format!("{}\n", k as f32 / 4.0 - 1.0)).collect::<String>(),
        ),
        (
            "geo",
            format!("1 {n} {m} {}\n1 {m}\n", 3 * m)
                + &vertices(&|k| if k % 2 == 0 { " ".into() } else { "\n".into() })
                + &faces(&|_, [a, b, c]| format!("{} {} -{}\n", a + 1, b + 1, c + 1)),
        ),
        (
            "tri",
            format!("{n}\n")
                + &(0..n).map(|k| format!("{} {}", k + 1, row(k, "\n"))).collect::<String>()
                + &format!("{m}\n")
                + &faces(&|k, [a, b, c]| format!("{} {} {} {}\n", k + 1, a + 1, b + 1, c + 1)),
        ),
        (
            "stl",
            "solid x\n".to_owned()
                + &faces(&|_, f| {
                    let corners: String = f.iter().map(|&v| format!("vertex {}", row(v as usize, "\n"))).collect();
                    format!("facet normal 0 0 1\nouter loop\n{corners}endloop\nendfacet\n")
                })
                + "endsolid x\n",
        ),
        (
            "gii",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<GIFTI Version=\"1.0\" NumberOfDataArrays=\"2\">".to_owned()
                + &array("POINTSET", "FLOAT32", n, side, &vertices(&|_| "\n".into()))
                + &array("TRIANGLE", "INT32", m, "", &faces(&|_, [a, b, c]| format!("{a} {b} {c}\n")))
                + "</GIFTI>\n",
        ),
    ]
}

/// §54, §62, §63, §66, §67, §70, §71, §89, §107, §109: the other formats, read, written and read again; a number per vertex
/// written in each.
fn forms() -> Vec<String> {
    let mut l = Vec::new();
    let ends = ["asc", "vtk", "geo", "tri", "stl", "gii"];
    for (s, taken) in [(folded(), -1), (octahedron(20.0), 2), (octahedron(20.0), 9)] {
        for (k, (e, t)) in texts(&s, taken).iter().enumerate() {
            let name = format!("rh.x.{e}");
            let one = files(&[("surf/", b""), (&name, t.as_bytes())]);
            l.push(format!("{SIDE}srd {one} {} 1", x(&name)));
            let to = x(&format!("surf/lh.o.{}", ends[(k + 3) % 6]));
            l.push(format!("{WHEN}srr {one} {} 1 {to}", x(&name)));
            let cut = files(&[(&name, &t.as_bytes()[..t.len() / 2 + 3])]);
            l.push(format!("{SIDE}srd {cut} {} 1", x(&name)));
        }
    }
    let b = triangles(&folded(), &tags(1, 1, true));
    let one = files(&[("surf/lh.white", &b)]);
    let n = folded().0.len();
    let v: Vec<u8> = (0..n)
        .flat_map(|k| (k as f32 * 0.375 - 3.0).to_le_bytes())
        .collect();
    for e in ends {
        l.push(format!(
            "{WHEN}srw {one} {} 1 {}",
            x("surf/lh.white"),
            x(&format!("rh.out.{e}"))
        ));
        let name = x(&format!("lh.curv.{e}"));
        l.push(format!(
            "{WHEN}cwr {one} {} {} {name} {}",
            x("surf/lh.white"),
            hexbytes(&v),
            x("a.thickness")
        ));
    }
    l
}

/// A small plain number from a seed.
fn small(seed: &mut u32, range: i32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 12) as i32 % (2 * range + 1) - range) as f32
}

/// Positions as the probe's `pos` takes them.
fn placed(at: &[[f32; 3]]) -> String {
    let b: Vec<u8> = at.iter().flatten().flat_map(|c| c.to_le_bytes()).collect();
    hexbytes(&b)
}

/// §171: a surface read, some steps, every measure.
fn measures() -> Vec<String> {
    let mut l = Vec::new();
    let mut seed = 7;
    let mut smp = |shape: &Shape, ops: &[&str]| {
        l.push(format!(
            "{SIDE}smp {} {} 1 {} {}",
            files(&[("lh.a", &triangles(shape, &tags(0, 1, false)))]),
            x("lh.a"),
            ops.len(),
            ops.join(" ")
        ));
    };
    let mut bent = |times: usize, by: f32| {
        let mut s = ball(times, 20.0);
        for p in &mut s.0 {
            *p = p.map(|c| c + small(&mut seed, 16) / 16.0 * by);
        }
        s
    };
    let sphere = format!("sphere {:016x}", 100f64.to_bits());
    let turn = format!("rotate {} {} {}", f(0.5), f(-0.25), f(1.5));
    let to = format!("origin {} {} {}", f(1.0), f(-2.0), f(0.5));
    for (times, by) in [(0, 0.0), (1, 2.0), (2, 1.0)] {
        let s = bent(times, by);
        let steps = placed(&bent(times, 4.0).0);
        smp(&s, &[]);
        smp(&s, &["nsize 3", "metric", "store", "reset 1", "metric"]);
        smp(&s, &[&sphere, "nsize 3", "metric", "negf", "near 1 4 100"]);
        smp(&s, &["store", "avgpos 5", "rescale", "perr", "normals"]);
        for passes in [1, 9] {
            smp(&s, &[&format!("avgrad {steps} {passes}")]);
        }
        smp(&s, &["centres", "save 3", &turn, "metric", "faces"]);
        smp(&s, &["setorig", "odist", &to, "centre", "back 0", "metric"]);
        for kind in [1, 2, 3, 5, 6, 7, 8] {
            smp(&s, &[&format!("kind {kind}"), "metric", "zeroneg", "meanr"]);
        }
        let more = [
            "rip 2",
            "ripf 3",
            "metric",
            "near 0 3 50",
            "reset 2",
            "metric",
        ];
        smp(&s, &more);
        // two vertices at one place, one that is no number
        let mut odd = s.0.clone();
        odd[1] = odd[0];
        smp(&s, &[&format!("pos {}", placed(&odd)), "metric", "metric"]);
        odd[2][1] = f32::from_bits(0x7fc0_1234);
        smp(
            &s,
            &[&format!("pos {}", placed(&odd)), "metric", "avgpos 2"],
        );
    }
    smp(&folded(), &["metric", "store"]);
    smp(&fan(9), &["nsize 2", "metric"]);
    l
}

/// §57, §58, §80, §122: a number per vertex read into a surface, in every form but GIFTI's own.
fn values() -> Vec<String> {
    let mut l = Vec::new();
    let s = octahedron(20.0);
    let (n, m) = (s.0.len(), s.1.len());
    let white = triangles(&s, &tags(0, 1, false));
    let number = |k: usize| (k * 7 % 11) as f32 * 0.375 - 1.5;
    let new = |n: usize, m: usize, each: i32| {
        let mut b = vec![0xff; 3];
        for v in [n as i32, m as i32, each] {
            b.extend(int(v));
        }
        (0..n).for_each(|k| b.extend(number(k).to_be_bytes()));
        b
    };
    let three = |v: usize| (v as u32).to_be_bytes()[1..].to_vec();
    let mut old = [three(n), three(m)].concat();
    (0..n).for_each(|k| old.extend((k as i16 * 37 - 100).to_be_bytes()));
    let text: String = (0..n)
        .map(|k| format!("{k:03} 1.0 2.0 3.0 {}\n", number(k)))
        .collect();
    let mut volume: Vec<u8> = [1, n as i32, 1, 1, 2, 3, 0]
        .into_iter()
        .flat_map(int)
        .collect();
    volume.resize(284, 0);
    (0..2 * n).for_each(|k| volume.extend(number(k).to_be_bytes()));
    let mut read = |name: &str, file: &str, b: &[u8], frame: i32| {
        let given = files(&[("surf/lh.white", &white), (file, b)]);
        l.push(format!(
            "{SIDE}crd {given} {} {} {frame}",
            x("surf/lh.white"),
            x(name)
        ));
    };
    let depth = new(n, m, 1);
    read("sulc", "surf/lh.sulc", &depth, 0);
    read("lh.sulc", "surf/lh.sulc", &depth, -1);
    read("rh.sulc", "surf/rh.sulc", &depth, 0);
    read("surf/x", "surf/x", &depth, 0);
    read("sulc", "surf/lh.sulc", &depth, 1);
    read("sulc", "surf/lh.sulc", &new(n + 1, m, 1), 0);
    read("sulc", "surf/lh.sulc", &new(n, m, 2), 0);
    read("sulc", "surf/lh.sulc", &depth[..26], 0);
    read("none", "surf/lh.sulc", &depth, 0);
    read("curv", "surf/lh.curv", &old, 0);
    read("curv", "surf/lh.curv", &old[..15], 0);
    read("curv.asc", "surf/lh.curv.asc", text.as_bytes(), 0);
    read("curv.asc", "surf/lh.curv.asc", &text.as_bytes()[..60], 0);
    read("curv.asc", "surf/lh.curv.asc", b"0 1 2 x\n", 0);
    read("curv.asc", "surf/lh.other", b"", 0);
    for frame in [0, 1, 2] {
        read("curv.mgh", "surf/lh.curv.mgh", &volume, frame);
    }
    l
}

/// §103, §22: how a surface bends, one of its curvatures made the vertices' and normalized.
fn bent() -> Vec<String> {
    let mut l = Vec::new();
    let mut seed = 11;
    let mut smp = |shape: &Shape, ops: &[&str]| {
        l.push(format!(
            "{SIDE}smp {} {} 1 {} {}",
            files(&[("lh.a", &triangles(shape, &tags(0, 1, false)))]),
            x("lh.a"),
            ops.len(),
            ops.join(" ")
        ));
    };
    for (times, by) in [(0, 0.0), (1, 2.0), (2, 1.0)] {
        let mut s = ball(times, 20.0);
        for p in &mut s.0 {
            *p = p.map(|c| c + small(&mut seed, 16) / 16.0 * by);
        }
        smp(&s, &["planes", "curvs", "fund", "curvs"]);
        smp(
            &s,
            &[
                "nsize 3",
                "store",
                "fund",
                "use mean",
                "curvnorm 0",
                "curvs",
            ],
        );
        smp(
            &s,
            &[
                "nsize 2",
                "rip 2",
                "fund",
                "use mean",
                "curvnorm 0",
                "curvs",
            ],
        );
        smp(&s, &["kind 2", "fund", "curvs"]);
        // three vertices at one place
        let mut odd = s.0.clone();
        (odd[1], odd[2]) = (odd[0], odd[0]);
        let odd = format!("pos {}", placed(&odd));
        smp(&s, &[&odd, "metric", "fund", "curvs"]);
    }
    smp(&fan(9), &["fund", "curvs"]);
    l
}

#[test]
fn golden_cases() {
    let dir = std::env::temp_dir().join(format!("larmorx-golden-surf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let dump = std::env::var_os("FS_SURF_GOLDEN_DUMP").map(std::path::PathBuf::from);
    let record = std::env::var_os("FS_SURF_GOLDEN_RECORD").is_some();
    std::env::set_current_dir(&dir).expect("a temporary folder");
    let mut wrong = Vec::new();
    let env = Environment::new();
    for (group, lines) in [
        ("names", names()),
        ("triangles", triangle_files()),
        ("quadrangles", quadrangle_files()),
        ("written", written()),
        ("again", again()),
        ("positions", alone()),
        ("measures", measures()),
        ("forms", forms()),
        ("values", values()),
        ("bent", bent()),
    ] {
        for (mode, m) in [
            ("fix", UpstreamDefects::Fix),
            ("reproduce", UpstreamDefects::Reproduce),
        ] {
            let mut h = Sha256::new();
            let mut all = String::new();
            for line in &lines {
                let toks: Vec<String> = line.split(' ').map(str::to_owned).collect();
                let r = surf_cmd::run_line(&toks, m, &env);
                h.update(r.as_bytes());
                h.update(b"\n");
                all += &(r + "\n");
            }
            let hash: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
            let case = format!("{group}.{mode}");
            if let Some(d) = &dump {
                std::fs::write(d.join(format!("{group}.lines")), lines.join("\n") + "\n")
                    .expect("a dump");
                std::fs::write(d.join(format!("{case}.txt")), all).expect("a dump");
            }
            if record {
                println!("GOLDEN {case} {hash}");
            } else if !GOLDEN.contains(&(case.as_str(), hash.as_str())) {
                wrong.push(format!("{case} {hash}"));
            }
        }
    }
    std::env::set_current_dir(std::env::temp_dir()).expect("the temporary folder");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        wrong.is_empty(),
        "other results than recorded:\n{}",
        wrong.join("\n")
    );
}
