// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_convert`'s golden cases: a subject whose surfaces are the ball of `tests/shared/ball.rs` moved
//! to a sphere, with a volume geometry, overlays, an annotation, labels, a patch in text, a GIFTI file
//! (text) of a surface and two overlays, paint files. The program run on them: every format, every
//! option, the failures. A volume or an annotation that is missing is in the probe's `--extra`: its
//! message holds the whole path.
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/golden.rs"]
pub mod golden;
#[path = "../shared/maps.rs"]
mod maps;
#[path = "../shared/subject.rs"]
mod subject;

use golden::{Case, Golden, c};

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: larmorx_freesurfer_cortex::mris_convert::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
        // (the finer surface's temporary file)
        ("FREESURFER_TMP_DIR", "tmp"),
    ],
    // (the official program reads its own FreeSurferColorLUT.txt)
    port_env: &[("FREESURFER_HOME", "home")],
    volatile: &[
        "MRISupsampleSplit(): writing/reading temporary surf",
        "#!ascii version of tmp/MRISupsample",
    ],
    inputs: write_inputs,
    cases,
    fix_cases,
};

const W: &str = "subj/surf/lh.white";
const P: &str = "subj/surf/lh.pial";

fn cases() -> Vec<Case> {
    let to = |options: &str, out: &str| c(&format!("{options} {W} {out}"), out);
    let g = "lh.o.gii";
    let mut v = vec![
        // the surface's formats
        c(&format!("{W} o"), "o"),
        c(&format!("{W} lh.o.asc"), "lh.o.asc"),
        c(&format!("{W} {g}"), g),
        c("subj/surf/rh.white rh.o.gii", "rh.o.gii"),
        c(&format!("{W} o.vtk"), "o.vtk"),
        c(&format!("{W} o.stl"), "o.stl"),
        c(&format!("{W} o.mgh"), "o.mgh"),
        c(&format!("{W} o.tri"), "o.tri"),
        c("both.gii lh.back", "lh.back"),
        c("both.gii lh.back.asc", "lh.back.asc"),
        c("plain o.gii", "o.gii"),
        // moves
        to("--to-scanner", g),
        to("--userealras", "o"),
        to("--to-tkr", "o"),
        c("--to-tkr scanner.white lh.tkr.asc", "lh.tkr.asc"),
        c("--usesurfras scanner.white lh.tkr.gii", "lh.tkr.gii"),
        c("--to-scanner scanner.white o", "o"),
        c("--to-scanner plain o", "o"),
        to("--cras_add", "o"),
        to("--CRAS_CORRECTION", g),
        to("--cras_subtract", "o"),
        to("--cras_add --to-tkr", "o"),
        to("--to-scanner --cras_remove", "o.asc"),
        to(&format!("--to-surf {P}"), "o"),
        to("--to-surf plain", "o.asc"),
        to("--to-surf small", "o"),
        to("--vol-geom subj/mri/orig.mgh", "o"),
        to("--remove-vol-geom", "o"),
        to("--center --left-right-rev", "o.asc"),
        to("-center -s 1.5", "o.asc"),
        to("-s none", "o"),
        to("-t subj", "o.asc"),
        to("-t nobody", "o"),
        to("-r", "o"),
        to("--delete-cmds", "o"),
        to("--upsample 1 0", "o"),
        to("--upsample 1 1", "o.asc"),
        to("--upsample 1 2", "o"),
        to("--upsample 1 3", g),
        to("--upsample 2 4", "o"),
        to("--upsample 0 7", "o"),
        // other outputs of the surface
        to("-a", "o.txt"),
        to("-n", "o"),
        to("-n", "o.asc"),
        to("-v", "o.txt"),
        c(&format!("--combinesurfs {W} {P} o"), "o"),
        c(&format!("--combinesurfs {W} {P} {g}"), g),
        c(&format!("--combinesurfs {W} gone o"), "o"),
        c(&format!("--combinesurfs {W} o"), "o"),
        // overlays
        to("-c subj/surf/lh.thickness", "o.gii"),
        to("-c subj/surf/lh.thickness", "o"),
        to("-c subj/surf/lh.sulc", "o.asc"),
        to("-c subj/surf/lh.curv", "o.mgh"),
        to("-c map.mgh", "o.gii"),
        to("-curv map.gii", "lh.o.curv"),
        to("-c subj/surf/lh.sulc -c subj/surf/lh.curv", "o.asc"),
        to("-c subj/surf/lh.area --to-scanner", "o.gii"),
        to(
            "-c subj/surf/lh.curv subj/surf/lh.sulc map.mgh --mergegifti",
            "o.gii",
        ),
        to("-c subj/surf/lh.curv map.gii --mergegifti", "o.gii"),
        to("-c subj/surf/lh.curv subj/surf/lh.sulc", "o.gii"),
        to("-c subj/surf/lh.curv subj/surf/lh.sulc --mergegifti", "o"),
        to("-c gone", "o.gii"),
        to("-c gone subj/surf/lh.sulc --mergegifti", "o.gii"),
        c(
            "--splitgifti --giftioutdir split both.gii lh.white.split",
            "lh.white.split split/thick.gii split/lh.curv.gii",
        ),
        c(
            "--splitgifti --giftioutdir split both.gii o.gii",
            "o.gii split/thick.gii",
        ),
        c(
            "--splitgifti --giftioutdir split stats.gii o.gii",
            "o.gii split/thick.gii split/stats.gii.gii split/stats.ttest.gii split/stats.zscore.gii",
        ),
        c("--splitgifti both.gii o", "o"),
        c(&format!("--splitgifti --giftioutdir split {W} o"), "o"),
        // annotations and labels
        to("--annot subj/label/lh.parts.annot", "o.gii"),
        to("--annot subj/label/lh.parts.annot --no-writect", "o.gii"),
        to("--annot subj/label/lh.parts.annot", "./lh.o.annot"),
        to("--annot subj/label/lh.parts.annot --ctab t.txt", "o.gii"),
        to(
            "--annot subj/label/lh.parts.annot --parcstats stats.txt",
            "o.gii",
        ),
        to(
            "--annot subj/label/lh.parts.annot --parcstats stats.txt",
            "o.asc",
        ),
        to(
            "--annot subj/label/lh.parts.annot --parcstats stats.txt",
            "o",
        ),
        to(
            "--annot subj/label/lh.parts.annot --parcstats gone.txt",
            "o",
        ),
        to("--label subj/label/lh.part.label Left-Thing", "o.gii"),
        to("--label subj/label/lh.part.label part", "./lh.o.annot"),
        to(
            "--label subj/label/lh.part.label part --labelstats s.gii",
            "o.gii",
        ),
        c(
            &format!("--label subj/label/lh.part.label part --labelstats s.asc {W} o.gii"),
            "o.gii",
        ),
        to("--label subj/label/lh.part.label part", "o"),
        // volumes, patches, paint files
        to("-f map.mgh", "o.mgh"),
        c("-p lh.patch.asc o", "o"),
        c("-p subj/surf/lh.flat lh.o.flat.asc", "lh.o.flat.asc"),
        c("-p subj/surf/lh.flat o.gii", "o.gii"),
        c("-p subj/surf/lh.flat lh.o.patch", "lh.o.patch"),
        c(
            "-p -o subj/surf/lh.pial subj/surf/lh.flat lh.o.patch",
            "lh.o.patch",
        ),
        c("-p subj/surf/lh.white o", "o"),
        c("values.txt o.w", "o.w"),
        c("paint.w o.txt", "o.txt"),
        c("gone.txt o.w", "o.w"),
        c("gone.w o.txt", "o.txt"),
        c("values.txt no/o.w", ""),
        // the options that end the program
        c(&format!("--area {W} o.mgh"), "o.mgh"),
        c(&format!("--max-edge-stat {W} 0 o.mgh"), "o.mgh"),
        c(&format!("--max-edge-stat {W} 2 o.mgh"), "o.mgh"),
        c(&format!("--angle {W} o.mgh"), "o.mgh"),
        c(
            &format!("--label2mask {W} subj/label/lh.part.label o.mgh"),
            "o.mgh",
        ),
        c("--volume subj lh o.mgh", "o.mgh"),
        c("--volume subj lh subj/surf/lh.o", "subj/surf/lh.o"),
        c("--volume nobody lh o", "o"),
        c(&format!("--volume2 {W} {P} nolabel ./lh.vol"), "lh.vol"),
        c(
            &format!("--volume2 {W} {P} subj/label/lh.part.label ./lh.vol"),
            "lh.vol",
        ),
        c(&format!("--volume2 {W} gone nolabel ./lh.vol"), "lh.vol"),
        c(&format!("--to-curv map.mgh {W} ./lh.fromvol"), "lh.fromvol"),
        c("--to-curv map.mgh small ./lh.fromvol", "lh.fromvol"),
        // what does not go together, the failures
        to("--to-scanner --to-tkr", "o"),
        to("-t subj -c map.mgh", "o"),
        to("--labelstats s.gii", "o"),
        to("--parcstats stats.txt", "o"),
        c(&format!("--combinesurfs -c map.mgh {W} {P} o"), "o"),
        c("gone o", "o"),
        c(&format!("{W} no/o"), ""),
        c(&format!("{W} no/o.asc"), ""),
        c(&format!("{W} no/o.gii"), ""),
        c(&format!("-v {W} no/o.txt"), ""),
        c(&format!("-a {W} no/o.txt"), ""),
        c(&format!("-n {W} no/o"), ""),
        c(&format!("-c map.mgh {W} no/o"), ""),
        c(W, ""),
        c(&format!("{W} o more"), ""),
        // the help, the version, the errors
        c("", ""),
        c("--help", ""),
        c("-?", ""),
        c("-U", ""),
        c("--version", ""),
        c("--foo", ""),
        c("-", ""),
        c("-b x y", ""),
        c("--mergegifti", ""),
    ];
    // options without their values
    for o in [
        "--annot",
        "--ctab",
        "--da_num",
        "--label",
        "--label x",
        "--labelstats",
        "--parcstats",
        "--giftioutdir",
        "--upsample",
        "--upsample 1",
        "--to-surf",
        "--vol-geom",
        "-f",
        "-c",
        "-o",
        "-s",
        "-t",
        "--area",
        "--area subj/surf/lh.white",
        "--angle",
        "--max-edge-stat subj/surf/lh.white",
        "--label2mask subj/surf/lh.white",
        "--volume subj",
        "--volume subj lh",
        "--volume2 subj/surf/lh.white subj/surf/lh.pial",
        "--to-curv map.mgh",
        "--combinesurfs --annot",
    ] {
        v.push(c(o, ""));
    }
    v
}

/// The cases FreeSurfer cannot be compared on: memory contents (FS-394's arrays behind the second of a run, FS-1965,
/// FS-1966, FS-1969).
fn fix_cases() -> Vec<Case> {
    let to = |options: &str, out: &str| c(&format!("{options} {W} {out}"), out);
    vec![
        to("--label subj/label/lh.beyond.label part", "o.gii"),
        to(
            "--annot subj/label/lh.parts.annot --parcstats odd.txt",
            "o.asc",
        ),
        c("odd.txt o.w", "o.w"),
        c("one.txt o.w", "o.w"),
        c(
            "--splitgifti --giftioutdir split series.gii o",
            "o split/series.none.gii split/series.estimate.gii split/series.none-2.gii",
        ),
    ]
}

/// A triangle file's end: its coordinates' space (`real_ras`) and its volume's geometry.
fn geometry(real_ras: i32, centre: &str) -> Vec<u8> {
    let mut b = Vec::new();
    for x in [2, real_ras, 20] {
        b.extend_from_slice(&x.to_be_bytes());
    }
    b.extend_from_slice(
        format!(
            "valid = 1  # volume info valid\nfilename = ../mri/orig.mgh\nvolume = 20 22 24\n\
             voxelsize = 1.000000000000000e+00 1.000000000000000e+00 1.000000000000000e+00\n\
             xras   = -1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\n\
             yras   = 0.000000000000000e+00 0.000000000000000e+00 -1.000000000000000e+00\n\
             zras   = 0.000000000000000e+00 1.000000000000000e+00 0.000000000000000e+00\n\
             cras   = {centre}\n"
        )
        .as_bytes(),
    );
    b
}

/// A GIFTI file in text: the surface and two overlays.
fn gifti(v: &[[f32; 3]], f: &[[i32; 3]], with_surface: bool) -> String {
    let shapes = [
        ("SHAPE", "thick", "Thickness"),
        ("SHAPE", "lh.curv", "CurvatureRadial"),
    ];
    gifti_of(v, f, with_surface, &shapes)
}

/// ... with overlays of an intent, a name and a kind each.
fn gifti_of(
    v: &[[f32; 3]],
    f: &[[i32; 3]],
    with_surface: bool,
    overlays: &[(&str, &str, &str)],
) -> String {
    let array = |intent: &str, kind: &str, dims: &str, meta: &str, data: String| {
        format!(
            "<DataArray Intent=\"NIFTI_INTENT_{intent}\" DataType=\"NIFTI_TYPE_{kind}\" \
             ArrayIndexingOrder=\"RowMajorOrder\" {dims} Encoding=\"ASCII\" Endian=\"LittleEndian\" \
             ExternalFileName=\"\" ExternalFileOffset=\"\">\n<MetaData>{meta}</MetaData>\n\
             <Data>{data}</Data>\n</DataArray>\n"
        )
    };
    let meta = |n: &str, x: &str| {
        format!("<MD><Name><![CDATA[{n}]]></Name><Value><![CDATA[{x}]]></Value></MD>")
    };
    let n = v.len();
    let mut arrays = Vec::new();
    if with_surface {
        let mut p = array(
            "POINTSET",
            "FLOAT32",
            &format!("Dimensionality=\"2\" Dim0=\"{n}\" Dim1=\"3\""),
            &(meta("AnatomicalStructurePrimary", "CortexLeft")
                + &meta("AnatomicalStructureSecondary", "GrayWhite")
                + &meta("GeometricType", "Anatomical")),
            v.iter()
                .map(|p| format!("{} {} {}\n", p[0], p[1], p[2]))
                .collect(),
        );
        p = p.replace(
            "<Data>",
            "<CoordinateSystemTransformMatrix><DataSpace><![CDATA[NIFTI_XFORM_UNKNOWN]]></DataSpace>\
             <TransformedSpace><![CDATA[NIFTI_XFORM_UNKNOWN]]></TransformedSpace>\
             <MatrixData>1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1</MatrixData>\
             </CoordinateSystemTransformMatrix><Data>",
        );
        arrays.push(p);
        arrays.push(array(
            "TRIANGLE",
            "INT32",
            &format!("Dimensionality=\"2\" Dim0=\"{}\" Dim1=\"3\"", f.len()),
            &meta("TopologicalType", "Closed"),
            f.iter()
                .map(|t| format!("{} {} {}\n", t[0], t[1], t[2]))
                .collect(),
        ));
    }
    for (k, &(intent, name, kind)) in overlays.iter().enumerate() {
        arrays.push(array(
            intent,
            "FLOAT32",
            &format!("Dimensionality=\"1\" Dim0=\"{n}\""),
            &(meta("Name", name) + &meta("ShapeDataType", kind)),
            (0..n)
                .map(|i| format!("{} ", ((i * (k + 3)) % 17) as f32 / 4.0))
                .collect(),
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE GIFTI SYSTEM \"http://www.nitrc.org/frs/download.php/115/gifti.dtd\">\n\
         <GIFTI Version=\"1.0\" NumberOfDataArrays=\"{}\">\n<MetaData/>\n<LabelTable/>\n{}</GIFTI>\n",
        arrays.len(),
        arrays.concat()
    )
}

fn write_inputs(dir: &Path) {
    let (v, f) = ball::boundary(&ball::ball());
    let round = ball::corners(&v, true);
    let n = v.len();
    let scaled = |by: f32| -> Vec<[f32; 3]> { round.iter().map(|p| p.map(|x| x * by)).collect() };
    let w = |file: &str, b: &[u8]| {
        let p = dir.join(file);
        std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
        std::fs::write(p, b).expect("written");
    };
    std::fs::create_dir_all(dir.join("split")).expect("a folder");
    std::fs::create_dir_all(dir.join("tmp")).expect("a folder");
    let centre = "2.500000000000000e+00 -4.000000000000000e+00 8.250000000000000e+00";
    let whole = |p: &[[f32; 3]], real: i32| {
        let mut b = ball::triangle_file(p, &f);
        b.extend(geometry(real, centre));
        b
    };
    for name in ["lh.white", "rh.white", "lh.orig"] {
        w(&format!("subj/surf/{name}"), &whole(&round, 0));
    }
    w("subj/surf/lh.pial", &whole(&scaled(1.5), 0));
    w("scanner.white", &whole(&scaled(1.25), 1));
    w("plain", &ball::triangle_file(&round, &f));
    let tetra = [
        [0.0f32, 0.0, 0.0],
        [3.0, 0.0, 0.0],
        [0.0, 3.0, 0.0],
        [0.0, 0.0, 3.0],
    ];
    w(
        "small",
        &ball::triangle_file(&tetra, &[[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]),
    );
    for (name, by) in [
        ("thickness", 0.5f32),
        ("sulc", 1.0),
        ("curv", 0.25),
        ("area", 2.0),
    ] {
        w(
            &format!("subj/surf/lh.{name}"),
            &maps::curvature(n, f.len(), by),
        );
    }
    w(
        "map.mgh",
        &subject::mgh_f32([n as i32, 1, 1], |k, _, _| {
            ((7 * k) % 13) as f32 / 4.0 - 1.0
        }),
    );
    w("map.gii", gifti(&round, &f, false).as_bytes());
    w("both.gii", gifti(&round, &f, true).as_bytes());
    // Statistics: runs of one intent, a shape between them. (What follows the second array of a run
    // FreeSurfer writes outside its volume: `series.gii` is for the default alone.)
    let statistics = |intents: &[&'static str]| {
        let each = intents.iter().map(|&i| (i, "thick", "Thickness"));
        gifti_of(&round, &f, true, &each.collect::<Vec<_>>())
    };
    let runs = ["TTEST", "SHAPE", "ZSCORE", "ZSCORE"];
    w("stats.gii", statistics(&runs).as_bytes());
    let runs = ["NONE", "NONE", "NONE", "SHAPE", "ESTIMATE", "NONE"];
    w("series.gii", statistics(&runs).as_bytes());
    let names = [
        ("unknown", 25, 5, 25),
        ("frontal", 25, 100, 40),
        ("temporal", 100, 25, 0),
        ("insula", 255, 192, 32),
    ];
    let of = |k: usize| [None, Some(1), Some(2), Some(3), Some(0), Some(1)][k % 6];
    w(
        "subj/label/lh.parts.annot",
        &subject::annotation(n, &names, of, true),
    );
    let part: Vec<i32> = (1..200).filter(|k| k % 3 != 0).collect();
    w("subj/label/lh.part.label", &subject::label(&part));
    w("subj/label/lh.cortex.label", &subject::label(&part));
    w(
        "subj/label/lh.beyond.label",
        &subject::label(&[3, n as i32 + 5]),
    );
    w(
        "t.txt",
        b"0  Unknown  0 0 0 0\n1  front  25 100 40 0\n2  temp  100 25 0 0\n3  ins  255 192 32 0\n",
    );
    w("stats.txt", b"frontal 2.25\ninsula -1.5\nnothing 7\n");
    w("odd.txt", b"\nfrontal\n12 0.5\ninsula 3 4\n\n40\n");
    w("one.txt", b"only a line\n");
    w("values.txt", b"0\n4\n3 0.5\n10 -1.25\n12\n481 2\n");
    let mut paint = vec![0u8, 25, 0, 0, 3];
    for (k, x) in [(3u8, 0.5f32), (10, -1.25), (200, 2.0)] {
        paint.extend([0, 0, k]);
        paint.extend(x.to_be_bytes());
    }
    w("paint.w", &paint);
    w(
        "subj/mri/orig.mgh",
        &subject::mgh_u8([10, 11, 12], 2.0, |c, r, s| (c + r + s) as u8),
    );
    w(
        "subj/mri/transforms/talairach.xfm",
        subject::TALAIRACH.as_bytes(),
    );
    // the vertices of the upper half and their triangles, flat, as a patch in text
    let upper: Vec<usize> = (0..n).filter(|&k| round[k][2] >= 1.0).collect();
    let inside: Vec<(usize, &[i32; 3])> = f
        .iter()
        .enumerate()
        .filter(|(_, t)| t.iter().all(|&x| round[x as usize][2] >= 1.0))
        .collect();
    let mut text = format!(
        "#!ascii version of patch lh.flat\n{} {}\n",
        upper.len(),
        inside.len()
    );
    for &k in &upper {
        let p = round[k];
        text += &format!("{k} vno={k}\n{:.6}  {:.6}  {:.6}  \n", p[0], p[1], 0.0);
    }
    for (k, t) in inside {
        text += &format!("{k}\n{} {} {}\n", t[0], t[1], t[2]);
    }
    w("lh.patch.asc", text.as_bytes());
    w("lh.orig", &whole(&round, 0));
    // the same as a binary patch: its vertices numbered from 1, a border's negative
    let mut b = (-1i32).to_be_bytes().to_vec();
    b.extend((upper.len() as i32).to_be_bytes());
    for &k in &upper {
        let p = round[k];
        let number = k as i32 + 1;
        b.extend((if p[2] < 2.0 { -number } else { number }).to_be_bytes());
        for x in [p[0], p[1], 0.0] {
            b.extend(x.to_be_bytes());
        }
    }
    w("subj/surf/lh.flat", &b);
    w(
        "home/FreeSurferColorLUT.txt",
        b"0  Unknown  0 0 0 0\n2  Left-Cerebral-White-Matter  245 245 245 0\n",
    );
}
