// SPDX-License-Identifier: Apache-2.0
//! `wb_command`'s clean room as a user meets it: files in a folder, arguments, messages, statuses.

use std::collections::HashMap;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_workbench::cli::{FAILED, Settings, run};
use larmorx_workbench::gifti;
use larmorx_workbench::metadata::{Metadata, STRUCTURE};
use larmorx_workbench::metric::{Column, Metric};
use larmorx_workbench::report::Report;
use larmorx_workbench::surface::Surface;

/// An octahedron whose triangles are divided `n` times, on a sphere of radius 100.
fn ball(n: i32) -> Surface {
    let mut seen: HashMap<[i32; 3], i32> = HashMap::new();
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    let mut vertex = |k: [i32; 3]| {
        *seen.entry(k).or_insert_with(|| {
            let v = k.map(|x| f64::from(x));
            let l = v.iter().map(|x| x * x).sum::<f64>().sqrt();
            points.push(v.map(|x| (x / l * 100.0) as f32));
            points.len() as i32 - 1
        })
    };
    for sides in 0..8 {
        let sign = [0, 1, 2].map(|k| if sides >> k & 1 == 0 { 1 } else { -1 });
        let at = |i: i32, j: i32| [sign[0] * (n - i - j), sign[1] * i, sign[2] * j];
        let turned = sign[0] * sign[1] * sign[2] < 0;
        for i in 0..n {
            for j in 0..n - i {
                let mut put = |a, b, c| {
                    let t = [vertex(a), vertex(b), vertex(c)];
                    triangles.push(if turned { [t[0], t[2], t[1]] } else { t });
                };
                put(at(i, j), at(i + 1, j), at(i, j + 1));
                if i + j < n - 1 {
                    put(at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                }
            }
        }
    }
    let mut points_metadata = Metadata::default();
    points_metadata.set(STRUCTURE, "CortexLeft");
    Surface {
        points,
        triangles,
        points_metadata,
        ..Surface::default()
    }
}

fn report() -> Report {
    Report::new(UpstreamDefects::Fix)
}

fn save(s: &Surface, to: &Path) {
    let mut file = std::fs::File::create(to).unwrap();
    s.write(&mut file, &Metadata::default(), &mut report())
        .unwrap();
}

fn save_metric(columns: &[(&str, Vec<f32>)], to: &Path) {
    let mut m = Metric::new("CortexLeft", columns[0].1.len());
    m.columns = columns
        .iter()
        .map(|(name, values)| Column {
            name: (*name).to_owned(),
            palette: None,
            values: values.clone(),
        })
        .collect();
    let mut file = std::fs::File::create(to).unwrap();
    m.write(&mut file, &Metadata::default(), &mut report())
        .unwrap();
}

fn surface(at: &Path) -> Surface {
    let file = gifti::read(std::fs::read(at).unwrap(), Path::new(""), &mut report()).unwrap();
    Surface::from_gifti(file).unwrap()
}

fn metric(at: &Path) -> Metric {
    let file = gifti::read(std::fs::read(at).unwrap(), Path::new(""), &mut report()).unwrap();
    Metric::from_gifti(file, "it", &mut report()).unwrap()
}

/// The status, standard output and standard error of a line.
fn wb(dir: &Path, line: &[&str], mode: UpstreamDefects, n_threads: usize) -> (u8, String, String) {
    let args: Vec<String> = line.iter().map(|a| (*a).to_owned()).collect();
    let settings = Settings {
        dir: Some(dir.to_owned()),
        n_threads,
        upstream_defects: mode,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, &settings, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn good(dir: &Path, line: &[&str]) {
    let (code, _, err) = wb(dir, line, UpstreamDefects::Fix, 2);
    assert_eq!((code, err.as_str()), (0, ""), "{line:?}");
}

#[test]
fn a_metric_is_masked() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let columns = [
        ("one", vec![1.0, 2.0, f32::NAN, 4.0]),
        ("two", vec![-0.0, 5.0, 6.0, 7.0]),
    ];
    save_metric(&columns, &at.join("in.func.gii"));
    save_metric(
        &[("roi", vec![1.0, f32::NAN, 0.5, -1.0])],
        &at.join("roi.shape.gii"),
    );
    good(
        at,
        &[
            "-metric-mask",
            "in.func.gii",
            "roi.shape.gii",
            "out.func.gii",
        ],
    );
    let m = metric(&at.join("out.func.gii"));
    assert_eq!(m.structure, "CortexLeft");
    assert_eq!(
        (m.columns[0].name.as_str(), m.columns[1].name.as_str()),
        ("one", "two")
    );
    assert!(m.columns[0].values[2].is_nan() && m.columns[0].values[1] == 0.0);
    assert_eq!(m.columns[1].values, [-0.0, 0.0, 6.0, 0.0]);
    assert!(m.columns[1].values[0].is_sign_negative());
    assert!(
        m.provenance
            .unwrap()
            .starts_with("wb_command -metric-mask in.func.gii")
    );
    // (the thresholds are the input's range)
    assert!(
        m.columns[1]
            .palette
            .as_ref()
            .unwrap()
            .text()
            .contains("0.000000 7.000000</ThresholdNormalValues>")
    );
    good(
        at,
        &[
            "-metric-mask",
            "in.func.gii",
            "-column",
            "two",
            "roi.shape.gii",
            "in.func.gii",
        ],
    );
    assert_eq!(metric(&at.join("in.func.gii")).columns.len(), 1);
}

#[test]
fn what_cannot_be_done_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    save_metric(&[("one", vec![1.0, 2.0])], &at.join("a.func.gii"));
    save_metric(&[("one", vec![1.0, 2.0, 3.0])], &at.join("b.func.gii"));
    std::fs::write(at.join("words.func.gii"), "words").unwrap();
    for (line, why) in [
        (
            vec!["-metric-mask", "a.func.gii", "b.func.gii", "o.func.gii"],
            "mask metric must have the same number of vertices",
        ),
        (
            vec![
                "-metric-mask",
                "a.func.gii",
                "a.func.gii",
                "o.func.gii",
                "-column",
                "x",
            ],
            "invalid column specified",
        ),
        (
            vec!["-metric-mask", "a.func.gii", "a.func.gii"],
            "metric-out is missing (No more parameters).",
        ),
        (
            vec![
                "-metric-mask",
                "sub/no.func.gii",
                "a.func.gii",
                "o.func.gii",
            ],
            "NAME OF FILE: no.func.gii\nPATH TO FILE: sub\n   File does not exist.",
        ),
        (
            vec!["-metric-mask", "words.func.gii", "a.func.gii", "o.func.gii"],
            "NAME OF FILE: words.func.gii\n   File is not a valid GIFTI file: ",
        ),
        (
            vec![
                "-metric-mask",
                "a.func.gii",
                "a.func.gii",
                "o.func.gii",
                "-logging",
            ],
            "missing argument #1 to global option ",
        ),
        (
            vec!["-metric-dilate", "a"],
            "larmorx's clean room of wb_command does not have -metric-dilate yet.",
        ),
        (
            vec!["-nosuch"],
            "the switch '-nosuch' does not match any processing commands",
        ),
    ] {
        let (code, out, err) = wb(at, &line, UpstreamDefects::Fix, 1);
        assert_eq!((code, out.as_str()), (FAILED, ""));
        let command = line.join(" ");
        assert!(
            err.starts_with(&format!(
                "\nWhile running:\nwb_command {command}\n\nERROR: {why}"
            )),
            "{err}"
        );
    }
    assert!(!at.join("o.func.gii").exists());
    let (code, _, err) = wb(
        at,
        &["-metric-mask", "a.func.gii", "a.func.gii", "o.gii"],
        UpstreamDefects::Fix,
        1,
    );
    let warning = "\nWARNING: metric file 'o.gii' should be saved ending in .func.gii or .shape.gii, see wb_command -gifti-help\n\n";
    assert_eq!((code, err.as_str()), (0, warning));
}

#[test]
fn texts_that_ask_for_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let says = |line: &[&str]| {
        let (code, out, err) = wb(dir.path(), line, UpstreamDefects::Fix, 1);
        assert_eq!((code, err.as_str()), (0, ""));
        out
    };
    assert!(says(&[]).contains("-list-commands"));
    assert!(says(&["-list-commands"]).lines().count() >= 7);
    assert!(says(&["-metric-mask"]).contains("<metric-out>"));
    assert!(says(&["-metric-ma"]).starts_with("-metric-mask  "));
    assert!(
        says(&["-completion", "-metric-mask", "a", "b", "c", "-column"]).ends_with("fileglob *\n")
    );
}

#[test]
fn an_affine_there_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let s = ball(4);
    save(&s, &at.join("s.surf.gii"));
    std::fs::write(
        at.join("m.txt"),
        "0.9 0.1 -0.02 3\n-0.1 1.05 0.03 -7.5\n0.01 0.02 0.97 10\n0 0 0 1\n",
    )
    .unwrap();
    good(
        at,
        &[
            "-surface-apply-affine",
            "s.surf.gii",
            "m.txt",
            "moved.surf.gii",
        ],
    );
    good(
        at,
        &[
            "-surface-affine-regression",
            "s.surf.gii",
            "moved.surf.gii",
            "found.txt",
        ],
    );
    let text = std::fs::read_to_string(at.join("found.txt")).unwrap();
    let numbers: Vec<f32> = text
        .split_whitespace()
        .map(|v| v.parse().unwrap())
        .collect();
    let want = [
        0.9, 0.1, -0.02, 3.0, -0.1, 1.05, 0.03, -7.5, 0.01, 0.02, 0.97, 10.0, 0.0, 0.0, 0.0, 1.0,
    ];
    assert!(
        numbers.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5),
        "{text}"
    );
    good(
        at,
        &[
            "-surface-modify-sphere",
            "s.surf.gii",
            "50",
            "half.surf.gii",
            "-recenter",
        ],
    );
    let half = surface(&at.join("half.surf.gii"));
    assert!(
        half.points
            .iter()
            .zip(&s.points)
            .all(|(a, b)| (0..3).all(|k| (2.0 * a[k] - b[k]).abs() < 1e-4))
    );
}

#[test]
fn a_mesh_resampled_onto_itself_keeps_everything() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let s = ball(9);
    let mut shape = s.clone();
    shape
        .points
        .iter_mut()
        .for_each(|p| *p = [p[0] * 0.7, p[1] * 0.9 + 4.0, p[2] * 0.5]);
    save(&s, &at.join("s.surf.gii"));
    save(&shape, &at.join("shape.surf.gii"));
    let values: Vec<f32> = (0..s.points.len()).map(|i| (i * 7 % 31) as f32).collect();
    save_metric(&[("v", values.clone())], &at.join("v.func.gii"));
    let areas = ["-area-surfs", "shape.surf.gii", "shape.surf.gii"];
    let line = [
        "-metric-resample",
        "v.func.gii",
        "s.surf.gii",
        "s.surf.gii",
        "ADAP_BARY_AREA",
        "o.func.gii",
    ];
    good(
        at,
        &[&line[..], &areas, &["-valid-roi-out", "roi.func.gii"]].concat(),
    );
    let o = metric(&at.join("o.func.gii"));
    assert!(
        o.columns[0]
            .values
            .iter()
            .zip(&values)
            .all(|(a, b)| (a - b).abs() < 1e-4)
    );
    assert!(
        metric(&at.join("roi.func.gii")).columns[0]
            .values
            .iter()
            .all(|&v| v == 1.0)
    );
    good(
        at,
        &[
            "-surface-resample",
            "shape.surf.gii",
            "s.surf.gii",
            "s.surf.gii",
            "BARYCENTRIC",
            "o.surf.gii",
        ],
    );
    let o = surface(&at.join("o.surf.gii"));
    assert!(
        o.points
            .iter()
            .zip(&shape.points)
            .all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-4))
    );
    good(
        at,
        &[
            "-surface-sphere-project-unproject",
            "s.surf.gii",
            "s.surf.gii",
            "s.surf.gii",
            "p.surf.gii",
        ],
    );
    let p = surface(&at.join("p.surf.gii"));
    assert!(
        p.points
            .iter()
            .zip(&s.points)
            .all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-4))
    );
}

/// The bytes of every output are the same on any number of threads.
#[test]
fn threads_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let (fine, coarse) = (ball(40), ball(23));
    save(&fine, &at.join("fine.surf.gii"));
    save(&coarse, &at.join("coarse.surf.gii"));
    let n = fine.points.len();
    let column = |k: usize| {
        (0..n)
            .map(|i| ((i * 31 + k * 17) % 1009) as f32 / 7.0)
            .collect()
    };
    let columns: Vec<(&str, Vec<f32>)> = ["a", "b", "c", "d", "e"]
        .into_iter()
        .enumerate()
        .map(|(k, c)| (c, column(k)))
        .collect();
    save_metric(&columns, &at.join("v.func.gii"));
    let lines = [
        "-metric-resample v.func.gii fine.surf.gii coarse.surf.gii ADAP_BARY_AREA o.func.gii -area-surfs fine.surf.gii coarse.surf.gii",
        "-surface-resample fine.surf.gii fine.surf.gii coarse.surf.gii BARYCENTRIC o.surf.gii",
        "-surface-sphere-project-unproject fine.surf.gii coarse.surf.gii coarse.surf.gii o2.surf.gii",
    ];
    let mut answers = Vec::new();
    for threads in [1, 5] {
        for line in lines {
            let words: Vec<&str> = line.split(' ').chain(["-disable-provenance"]).collect();
            assert_eq!(wb(at, &words, UpstreamDefects::Fix, threads).0, 0);
        }
        answers.push(
            ["o.func.gii", "o.surf.gii", "o2.surf.gii"].map(|f| std::fs::read(at.join(f)).unwrap()),
        );
    }
    assert!(answers[0] == answers[1]);
}

/// Defects of the original are corrected and named, or reproduced and named.
#[test]
fn defects_have_two_modes() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    save_metric(&[("épais ]]> x", vec![1.0, 2.0])], &at.join("a.func.gii"));
    let line = [
        "-metric-mask",
        "a.func.gii",
        "a.func.gii",
        "sortié.func.gii",
        "-logging",
        "SEVERE",
    ];
    let (code, _, err) = wb(at, &line, UpstreamDefects::Fix, 1);
    assert_eq!(code, 0);
    for id in ["WB-02", "WB-03", "WB-07"] {
        assert!(
            err.contains(&format!("upstream defect {id} (wb_command) corrected")),
            "{err}"
        );
    }
    assert_eq!(
        metric(&at.join("sortié.func.gii")).columns[0].name,
        "épais ]]> x"
    );
    let (code, _, err) = wb(at, &line, UpstreamDefects::Reproduce, 1);
    assert!(
        code == 0 && err.contains("WB-07 (wb_command) reproduced"),
        "{err}"
    );
    assert!(at.join("sorti__.func.gii").exists() && !at.join("sortié.func.gii").exists());
}
