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
            let v = k.map(f64::from);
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
            blank: false,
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
            "surface is missing (No more parameters).",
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
    assert!(says(&["-list-commands"]).lines().count() >= 13);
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

/// The ball's points brought nearer or farther.
fn scaled(s: &Surface, by: f32) -> Surface {
    Surface {
        points: s.points.iter().map(|p| p.map(|x| x * by)).collect(),
        ..s.clone()
    }
}

/// 32 x 32 x 32 voxels of 8 mm with 0 mm between the middle ones, a frame for each function.
fn save_volume(frames: &[&dyn Fn([f32; 3]) -> f32], to: &Path) {
    let mut b = vec![0u8; 352];
    b[..4].copy_from_slice(&348i32.to_le_bytes());
    let dims = [4, 32, 32, 32, frames.len() as i16, 1, 1, 1];
    for (k, d) in dims.iter().enumerate() {
        b[40 + 2 * k..][..2].copy_from_slice(&d.to_le_bytes());
    }
    b[70..72].copy_from_slice(&16i16.to_le_bytes());
    b[72..74].copy_from_slice(&32i16.to_le_bytes());
    for (k, v) in [1.0f32, 8.0, 8.0, 8.0, 1.0].iter().enumerate() {
        b[76 + 4 * k..][..4].copy_from_slice(&v.to_le_bytes());
    }
    b[108..112].copy_from_slice(&352f32.to_le_bytes());
    b[112..116].copy_from_slice(&1f32.to_le_bytes());
    b[254..256].copy_from_slice(&1i16.to_le_bytes());
    for r in 0..3 {
        let mut row = [0.0f32, 0.0, 0.0, -124.0];
        row[r] = 8.0;
        for (c, v) in row.iter().enumerate() {
            b[280 + 16 * r + 4 * c..][..4].copy_from_slice(&v.to_le_bytes());
        }
    }
    b[344..348].copy_from_slice(b"n+1\0");
    for f in frames {
        for i in 0..32 * 32 * 32 {
            let at = [i % 32, i / 32 % 32, i / 1024].map(|v| v as f32 * 8.0 - 124.0);
            b.extend(f(at).to_le_bytes());
        }
    }
    std::fs::write(to, b).unwrap();
}

/// The values of a volume of 32 x 32 x 32 floats.
fn floats(at: &Path) -> Vec<f32> {
    let b = std::fs::read(at).unwrap();
    let start = f32::from_le_bytes(b[108..112].try_into().unwrap()) as usize;
    b[start..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

fn words(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

fn length(p: &[f32; 3]) -> f32 {
    p.iter().map(|x| x * x).sum::<f32>().sqrt()
}

#[test]
fn regions_lose_their_holes_and_islands() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let s = ball(8);
    save(&s, &at.join("s.surf.gii"));
    let caps = |sign: f32| -> Vec<f32> {
        let far = |p: &[f32; 3]| p[0].abs() > 90.0 || p[1] > 97.0;
        let some = s.points.iter().map(|p| if far(p) { 1.0 } else { 0.0 });
        some.map(|v| if sign > 0.0 { v } else { 1.0 - v }).collect()
    };
    save_metric(
        &[("islands", caps(1.0)), ("holes", caps(-1.0))],
        &at.join("r.func.gii"),
    );
    good(
        at,
        &words("-metric-remove-islands s.surf.gii r.func.gii one.func.gii"),
    );
    good(
        at,
        &words("-metric-fill-holes s.surf.gii r.func.gii full.func.gii"),
    );
    let (one, full) = (
        metric(&at.join("one.func.gii")),
        metric(&at.join("full.func.gii")),
    );
    let kept: Vec<usize> = (0..s.points.len())
        .filter(|&v| one.columns[0].values[v] == 1.0)
        .collect();
    let side = s.points[kept[0]][0].signum();
    assert!(kept.len() > 3 && kept.iter().all(|&v| s.points[v][0] * side > 90.0));
    assert_eq!(one.columns[1].values, caps(-1.0));
    // (the largest hole is the outside, and stays)
    assert_eq!(full.columns[0].values, caps(1.0));
    let left = full.columns[1].values.iter().filter(|&&v| v == 0.0).count();
    assert_eq!(left, kept.len());
}

#[test]
fn values_spread_into_what_has_none() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let s = ball(12);
    save(&s, &at.join("s.surf.gii"));
    let missing = |p: &[f32; 3]| p[2] > 97.0;
    let values: Vec<f32> = s
        .points
        .iter()
        .map(|p| {
            if missing(p) {
                0.0
            } else {
                300.0 + p[0] + 2.0 * p[1]
            }
        })
        .collect();
    save_metric(&[("v", values.clone())], &at.join("v.func.gii"));
    for (how, near) in [("", 45.0), (" -nearest", 60.0), (" -linear", 15.0)] {
        good(
            at,
            &words(&format!(
                "-metric-dilate v.func.gii s.surf.gii 40 o.func.gii{how}"
            )),
        );
        let o = metric(&at.join("o.func.gii"));
        for ((p, &a), &b) in s.points.iter().zip(&o.columns[0].values).zip(&values) {
            if missing(p) {
                let d = (a - 300.0 - p[0] - 2.0 * p[1]).abs();
                assert!(d < near, "{how}: {p:?} {a}");
            } else {
                assert_eq!(a, b);
            }
        }
    }
    // nothing near enough: the neighbours alone are asked
    good(
        at,
        &words("-metric-dilate v.func.gii s.surf.gii 0 o.func.gii -nearest"),
    );
    let o = metric(&at.join("o.func.gii"));
    let top = s.points.iter().position(|p| p[2] > 99.99).unwrap();
    assert_eq!(o.columns[0].values[top], 0.0);
}

#[test]
fn a_field_moves_a_surface() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let s = ball(5);
    save(&s, &at.join("s.surf.gii"));
    save_volume(
        &[&|p| p[0] / 100.0, &|_| -2.0, &|p| p[1] / 50.0 + 1.0],
        &at.join("w.nii"),
    );
    good(
        at,
        &words("-surface-apply-warpfield s.surf.gii w.nii o.surf.gii"),
    );
    for (p, q) in s.points.iter().zip(&surface(&at.join("o.surf.gii")).points) {
        let there = [p[0] * 1.01, p[1] - 2.0, p[2] + p[1] / 50.0 + 1.0];
        assert!(
            (0..3).all(|k| (there[k] - q[k]).abs() < 1e-3),
            "{p:?} {q:?}"
        );
    }
    save(&scaled(&s, 1.3), &at.join("s.surf.gii"));
    let (code, _, err) = wb(
        at,
        &words("-surface-apply-warpfield s.surf.gii w.nii o.surf.gii"),
        UpstreamDefects::Fix,
        2,
    );
    assert!(
        code == FAILED && err.contains("exceeds the bounding box"),
        "{err}"
    );
}

#[test]
fn distances_have_the_side_as_sign() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    save(&ball(20), &at.join("s.surf.gii"));
    save_volume(&[&|_| 0.0], &at.join("grid.nii"));
    for winding in ["EVEN_ODD", "NEGATIVE", "NONZERO", "NORMALS"] {
        let line = format!(
            "-create-signed-distance-volume s.surf.gii grid.nii o.nii -exact-limit 15 -approx-limit 45 -fill-value 999 -roi-out r.nii -winding {winding}"
        );
        let (code, _, err) = wb(at, &words(&line), UpstreamDefects::Fix, 2);
        assert!(
            code == 0 && err.contains("WB-40") && err.lines().count() == 1,
            "{err}"
        );
        let (o, roi) = (floats(&at.join("o.nii")), floats(&at.join("r.nii")));
        for (i, (&d, &r)) in o.iter().zip(&roi).enumerate() {
            let p = [i % 32, i / 32 % 32, i / 1024].map(|v| v as f32 * 8.0 - 124.0);
            // (the triangles lie a little inside the ball)
            let there = length(&p) - 100.0;
            let near = if there.abs() < 15.0 { 0.5 } else { 3.0 };
            if there.abs() < 38.0 {
                assert!(
                    (d - there).abs() < near && r == 1.0,
                    "{winding} {p:?}: {d} {there}"
                );
            } else if there.abs() > 46.0 {
                assert!(r == 0.0 && d == 999.0, "{winding} {p:?}: {d} {there}");
            }
        }
    }
}

#[test]
fn a_volume_is_mapped() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let s = ball(9);
    for (name, by) in [("in", 0.92), ("mid", 1.0), ("out", 1.08)] {
        save(&scaled(&s, by), &at.join(format!("{name}.surf.gii")));
    }
    let ramp = |p: [f32; 3]| 500.0 + p[0] + 2.0 * p[1] - p[2];
    save_volume(&[&ramp, &|_| 7.0], &at.join("v.nii"));
    save_volume(
        &[&|p| if p[0] > -60.0 { 1.0 } else { 0.0 }],
        &at.join("roi.nii"),
    );
    save_metric(
        &[("t", vec![16.0; s.points.len()])],
        &at.join("t.shape.gii"),
    );
    let ribbon = "-ribbon-constrained in.surf.gii out.surf.gii";
    for (how, near) in [
        ("-trilinear", 0.01),
        ("-cubic", 0.5),
        ("-enclosing", 16.1),
        (ribbon, 6.5),
        (
            &format!("{ribbon} -thin-columns -voxel-subdiv 4 -gaussian 0.5"),
            6.0,
        ),
        (&format!("{ribbon} -interpolate TRILINEAR"), 6.0),
        ("-myelin-style v.nii t.shape.gii 5", 12.0),
    ] {
        good(
            at,
            &words(&format!(
                "-volume-to-surface-mapping v.nii mid.surf.gii o.func.gii {how}"
            )),
        );
        let o = metric(&at.join("o.func.gii"));
        assert_eq!(o.columns.len(), 2);
        for (v, p) in s.points.iter().enumerate() {
            let d = o.columns[0].values[v] - ramp(*p);
            assert!(d.abs() < near, "{how}: {p:?} {d}");
            assert!((o.columns[1].values[v] - 7.0).abs() < 1e-4, "{how}: {p:?}");
        }
    }
    // a region, the vertices without voxels, one vertex's weights and all weights
    good(
        at,
        &words(&format!(
            "-volume-to-surface-mapping v.nii mid.surf.gii o.func.gii {ribbon} -volume-roi roi.nii -bad-vertices-out b.func.gii -output-weights 3 w.nii -output-weights-text w.txt"
        )),
    );
    let (o, b) = (
        metric(&at.join("o.func.gii")),
        metric(&at.join("b.func.gii")),
    );
    let mut bad = 0;
    for (v, p) in s.points.iter().enumerate() {
        let is = b.columns[0].values[v] == 1.0;
        bad += usize::from(is);
        assert!(!is || p[0] < -40.0);
        assert!(p[0] > -95.0 || is);
        assert_eq!(o.columns[1].values[v] == 0.0, is);
    }
    assert!(bad > 0 && bad < s.points.len());
    let text = std::fs::read_to_string(at.join("w.txt")).unwrap();
    assert_eq!(text.lines().count(), s.points.len());
    let third: Vec<f32> = text
        .lines()
        .nth(3)
        .unwrap()
        .split(',')
        .map(|x| x.trim().parse().unwrap())
        .collect();
    let w = floats(&at.join("w.nii"));
    assert_eq!(
        (third[0], third[1] as usize),
        (3.0, w.iter().filter(|&&x| x != 0.0).count())
    );
    for one in third[2..].as_chunks::<4>().0 {
        let i = (one[2] as usize * 32 + one[1] as usize) * 32 + one[0] as usize;
        assert!((w[i] - one[3]).abs() <= 1e-5 * one[3].abs());
    }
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
    let ramp = |p: [f32; 3]| p[0] + 2.0 * p[1] - p[2];
    save_volume(&[&ramp, &|p| p[0] * 0.01], &at.join("v.nii"));
    for (name, by) in [("in", 0.92), ("out", 1.08)] {
        save(&scaled(&coarse, by), &at.join(format!("{name}.surf.gii")));
    }
    let lines = [
        "-metric-dilate v.func.gii fine.surf.gii 9 o3.func.gii",
        "-metric-dilate v.func.gii fine.surf.gii 9 o4.func.gii -linear -bad-vertex-roi v.func.gii",
        "-metric-fill-holes fine.surf.gii v.func.gii o5.func.gii",
        "-create-signed-distance-volume coarse.surf.gii v.nii o6.nii -approx-limit 60",
        "-volume-to-surface-mapping v.nii coarse.surf.gii o7.func.gii -ribbon-constrained in.surf.gii out.surf.gii -dilate-missing 10",
        "-metric-resample v.func.gii fine.surf.gii coarse.surf.gii ADAP_BARY_AREA o.func.gii -area-surfs fine.surf.gii coarse.surf.gii",
        "-surface-resample fine.surf.gii fine.surf.gii coarse.surf.gii BARYCENTRIC o.surf.gii",
        "-surface-sphere-project-unproject fine.surf.gii coarse.surf.gii coarse.surf.gii o2.surf.gii",
    ];
    let files =
        "o.func.gii o.surf.gii o2.surf.gii o3.func.gii o4.func.gii o5.func.gii o6.nii o7.func.gii";
    let mut answers = Vec::new();
    for threads in [1, 5] {
        for line in lines {
            let words: Vec<&str> = line.split(' ').chain(["-disable-provenance"]).collect();
            assert_eq!(wb(at, &words, UpstreamDefects::Fix, threads).0, 0, "{line}");
        }
        answers.push(
            files
                .split(' ')
                .map(|f| std::fs::read(at.join(f)).unwrap())
                .collect::<Vec<_>>(),
        );
    }
    for (k, f) in files.split(' ').enumerate() {
        // (a volume's extension has the time)
        let whole = |b: &[u8]| {
            let start = f32::from_le_bytes(b[108..112].try_into().unwrap()) as usize;
            b[if f.ends_with(".nii") { start } else { 0 }..].to_vec()
        };
        assert!(whole(&answers[0][k]) == whole(&answers[1][k]), "{f}");
    }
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
