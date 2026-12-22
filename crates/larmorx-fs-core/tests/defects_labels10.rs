// SPDX-License-Identifier: Apache-2.0
//! fs.labels' second piece (`specs/freesurfer-io.md` parts 10 to 12: labels, control points, annotation
//! tables, point sets, registration files): the defects of §82.4, §86.4 and §89.4 in both modes, and what
//! the probe does not reach (§82.5): the creation time, large labels, larger volumes filled.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::regfile::RegisterInfo;
use larmorx_fs_core::labels::{Label, LabelPoint, Point, PointSet, coords};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::{Environment, Process, Stop};

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("buffer").extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Buf {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("buffer")).into_owned()
    }
}

fn proc(mode: UpstreamDefects) -> (Process, Buf, Buf) {
    let (o, e) = (Buf::default(), Buf::default());
    let mut p = Process::new(
        Environment::new(),
        mode,
        Box::new(o.clone()),
        Box::new(e.clone()),
    );
    p.progname = b"prog".to_vec();
    (p, o, e)
}

fn noted(p: &Process, id: &str) -> bool {
    p.notices().as_slice().iter().any(|n| n.defect.id == id)
}

/// A folder of the test's own, emptied.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!(
            "larmorx-defects-labels10-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn name(&self, n: &str) -> Vec<u8> {
        self.0.join(n).to_string_lossy().into_owned().into_bytes()
    }
    fn put(&self, n: &str, bytes: &[u8]) -> Vec<u8> {
        std::fs::write(self.0.join(n), bytes).expect("written");
        self.name(n)
    }
    fn text(&self, n: &str) -> String {
        String::from_utf8_lossy(&std::fs::read(self.0.join(n)).expect("read")).into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn point(vno: i32, x: f32, y: f32, z: f32, stat: f32) -> LabelPoint {
    LabelPoint {
        vno,
        x,
        y,
        z,
        stat,
        ..LabelPoint::default()
    }
}

fn label(points: &[LabelPoint]) -> Label {
    Label {
        places: points.to_vec(),
        n_points: points.len() as i32,
        coords: coords::TKREG_RAS,
        space: b"TkReg".to_vec(),
        ..Label::default()
    }
}

#[test]
fn a_label_s_count_and_its_points() {
    let d = Dir::new("count");
    let points = "1  1.000  2.000  3.000 0.5000000000\n2  -1.5  .5  1e1 -0\n";
    for mode in [Fix, Reproduce] {
        // FS-425: fewer points than the count
        let f = d.put(
            "a.label",
            format!("#!ascii label  , from subject  vox2ras=TkReg\n4\n{points}").as_bytes(),
        );
        let (mut p, _, _) = proc(mode);
        let a = p.label_read(None, &f).expect("no end").expect("a label");
        assert!(noted(&p, "FS-425"));
        assert_eq!(a.places.len(), 4);
        assert_eq!(a.n_points, if mode.reproduce() { 4 } else { 2 });
        assert_eq!(a.places[1], point(2, -1.5, 0.5, 10.0, -0.0));
        assert_eq!(a.places[3], LabelPoint::default());
        assert_eq!((a.coords, &a.space[..]), (coords::TKREG_RAS, &b"TkReg"[..]));
        // FS-424: a count of 0
        let f = d.put("b.label", format!("scanner\n0\n{points}").as_bytes());
        let (mut p, _, _) = proc(mode);
        let a = p.label_read(None, &f).expect("no end").expect("a label");
        assert!(noted(&p, "FS-424"));
        assert_eq!((a.places.len(), a.n_points, a.coords), (0, 0, 2));
        // FS-423: a space of 100 bytes
        let space = "voxel".repeat(20);
        let f = d.put(
            "c.label",
            format!("vox2ras={space}\n2\n{points}").as_bytes(),
        );
        let (mut p, _, _) = proc(mode);
        let a = p.label_read(None, &f).expect("no end").expect("a label");
        assert!(noted(&p, "FS-423"));
        assert_eq!((&a.space[..], a.coords), (space.as_bytes(), 3));
        // FS-426: a count beyond the memory, a negative one
        for (n, bytes) in [(67_108_865i64, -1_879_048_156i64), (-1, -36)] {
            let f = d.put("d.label", format!("\n{n}\n{points}").as_bytes());
            let (mut p, _, e) = proc(mode);
            assert_eq!(p.label_read(None, &f), Err(Stop::Exit(254)));
            assert_eq!(noted(&p, "FS-426"), n > 0);
            let want = format!("prog: LabelReadFrom could not allocate {bytes}-sized vector");
            assert!(e.text().contains(&want), "{}", e.text());
            let (mut p, _, _) = proc(mode);
            assert_eq!(p.label_alloc(n as i32, None, None), Err(Stop::Exit(254)));
        }
        // a line that does not give its five values
        let f = d.put("e.label", b"\n2\n1 2 3 4 5\n1 2 x 4 5\n");
        let (mut p, _, e) = proc(mode);
        assert_eq!(p.label_read(None, &f), Ok(None));
        assert!(e.text().contains("could not parse 2th line '1 2 x 4 5'"));
    }
}

#[test]
fn a_large_label_read_written_and_read_back() {
    let d = Dir::new("large");
    let n = 40_000;
    let mut a = label(
        &(0..n)
            .map(|i| {
                let v = i as f32;
                point(
                    i,
                    v / 8.0 - 900.0,
                    -v / 64.0,
                    0.125 * (v % 77.0),
                    v / 4096.0,
                )
            })
            .collect::<Vec<_>>(),
    );
    a.places[7].deleted = 1;
    a.places[9].stat = f32::NAN;
    a.places[11].x = f32::INFINITY;
    let (mut p, _, _) = proc(Fix);
    let f = d.name("a");
    assert_eq!(p.label_write(&a, &f), Ok(0));
    let text = d.text("a.label");
    let lines: Vec<&str> = text.lines().take(14).collect();
    assert_eq!(
        lines[..3],
        [
            "#!ascii label  , from subject  vox2ras=TkReg",
            "39999",
            "0  -900.000  -0.000  0.000 0.0000000000"
        ]
    );
    assert!(lines[10].starts_with("9  ") && lines[10].ends_with("        nan"));
    assert!(lines[12].starts_with("11  inf  "));
    let b = p.label_read(None, &f).expect("no end").expect("a label");
    assert_eq!(b.n_points, n - 1);
    let (x, y) = (&a.places[n as usize - 1], &b.places[n as usize - 2]);
    assert_eq!((x.vno, x.x, x.z), (y.vno, y.x, y.z));
    assert!(p.notices().as_slice().is_empty());
}

/// FreeSurfer's own way (every pair of points), for the comparison.
fn pairs(points: &mut [LabelPoint]) {
    let near = |a: f32, b: f32| (a - b).abs() < f32::EPSILON;
    for i in 0..points.len() {
        if points[i].deleted != 0 {
            continue;
        }
        let a = points[i];
        for b in &mut points[i + 1..] {
            let same = if a.vno >= 0 && b.vno >= 0 {
                a.vno == b.vno
            } else {
                a.vno < 0 && b.vno < 0 && near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z)
            };
            if same {
                b.deleted = 1;
            }
        }
    }
}

#[test]
fn duplicates_as_every_pair_gives_them() {
    let mut s = 0x2545_f491_4f6c_dd1du64;
    let mut below = |n: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 24) % n
    };
    let (mut p, _, e) = proc(Fix);
    p.gdiag = 0x40;
    for round in 0..40 {
        let mut a = label(
            &(0..120)
                .map(|_| {
                    let mut at = || {
                        (below(3) as f32 - 1.0) / [1024.0, 1.0, 3.0][round % 3]
                            + below(4) as f32 * f32::EPSILON / 2.0
                    };
                    let (x, y, z) = (at(), at(), at());
                    let vno = match below(4) {
                        0 => below(20) as i32,
                        1 if round % 5 == 0 => i32::MAX - below(3) as i32,
                        _ => -1,
                    };
                    LabelPoint {
                        deleted: u8::from(below(9) == 0),
                        ..point(vno, x, y, z, 0.0)
                    }
                })
                .collect::<Vec<_>>(),
        );
        let mut want = a.places.clone();
        pairs(&mut want);
        assert_eq!(p.label_remove_duplicates(&mut a), 0);
        assert!(a.places == want, "round {round}");
    }
    assert!(
        e.text()
            .contains(" duplicate vertices removed from label .")
    );
}

#[test]
fn copies_long_names_and_subjects() {
    let d = Dir::new("copies");
    for mode in [Fix, Reproduce] {
        // FS-429: a destination with fewer places
        let (mut p, _, _) = proc(mode);
        let a = label(&[point(1, 1.0, 2.0, 3.0, 4.0), point(2, 5.0, 6.0, 7.0, 8.0)]);
        let mut b = label(&[point(9, 0.0, 0.0, 0.0, 0.0)]);
        b.avg_stat = 2.5;
        p.label_copy_into(&a, &mut b);
        assert!(noted(&p, "FS-429"));
        assert_eq!((b.points(), b.avg_stat), (a.points(), 2.5));
        // a new copy needs SUBJECTS_DIR, whatever the subject
        assert_eq!(p.label_copy(&a), Err(Stop::Exit(252)));
        p.env.set(b"SUBJECTS_DIR", &d.name("subjects"));
        assert_eq!(p.label_copy(&a).expect("a label").points(), a.points());
        // FS-427: names past 1,023 bytes
        let long = vec![b'n'; 1100];
        let (mut p, _, _) = proc(mode);
        let c = p.label_alloc(1, None, Some(&long)).expect("a label");
        assert!(noted(&p, "FS-427"));
        assert_eq!((c.name.len(), c.places[0].vno), (1023, -1));
    }
    // a subject's label, with its transform
    let base = d.0.join("subjects/bert");
    std::fs::create_dir_all(base.join("label")).expect("a folder");
    std::fs::create_dir_all(base.join("mri/transforms")).expect("a folder");
    let (mut p, _, _) = proc(Fix);
    p.env.set(b"SUBJECTS_DIR", &d.name("subjects"));
    let mut a = label(&[point(3, 1.0, 1.0, 1.0, 1.0)]);
    a.subject = b"bert".to_vec();
    assert_eq!(p.label_write(&a, b"lh.x"), Ok(0));
    std::fs::write(
        base.join("mri/transforms/talairach.xfm"),
        b"MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n 2 0 0 1\n 0 2 0 2\n 0 0 2 3;\n",
    )
    .expect("written");
    let b = p.label_read(Some(b"bert"), b"lh.x").expect("no end");
    let b = b.expect("a label");
    assert_eq!(b.subject, b"bert");
    assert_eq!(b.linear.map(|t| (t[0], t[3], t[11])), Some((2.0, 1.0, 3.0)));
    assert_eq!(
        b.inverse.map(|t| (t[0], t[3], t[11])),
        Some((0.5, -0.5, -1.5))
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_label_s_failed_write_closes_the_file_once() {
    let a = label(&vec![point(1, 1.0, 2.0, 3.0, 4.0); 400]);
    for mode in [Fix, Reproduce] {
        let (mut p, o, _) = proc(mode);
        let mut fp = larmorx_fs_core::io::CFile::open(b"/dev/full", b"w").expect("opens");
        assert_eq!(p.label_write_into(&a, &mut fp), 1);
        assert_eq!(o.text(), "ERROR: writing to label file 3");
        assert!(noted(&p, "FS-428"));
        assert_eq!(p.errno, 28);
    }
}

#[test]
fn a_surface_s_label_from_its_voxels() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut m = p
            .mri_alloc_sequence(16, 16, 16, types::UCHAR, 1)
            .expect("a volume");
        p.reinit_cache(&mut m.geom).expect("matrices");
        let mut a = label(&[point(1, 3.0, 4.0, 5.0, 0.0)]);
        a.coords = coords::VOXEL;
        a.surface = Some(Box::new(m.geom.clone()));
        let given = a.clone();
        let b = p
            .label_voxel_to_surface_ras(&a, &mut m, Some(given))
            .expect("a label");
        assert!(noted(&p, "FS-437"));
        // the voxel's place, and by FreeSurfer the voxel of that place taken as one
        let want = if mode.reproduce() {
            [5.0, 3.0, 12.0]
        } else {
            [5.0, -3.0, 4.0]
        };
        assert_eq!([b.places[0].x, b.places[0].y, b.places[0].z], want);
        // without a surface both modes give the place
        a.surface = None;
        let c = p.label_voxel_to_surface_ras(&a, &mut m, Some(a.clone()));
        let c = c.expect("a label").places[0];
        assert_eq!([c.x, c.y, c.z], [5.0, -3.0, 4.0]);
    }
}

#[test]
fn control_points_with_the_time_they_were_written() {
    let d = Dir::new("control");
    let (mut p, _, e) = proc(Fix);
    p.env.set(b"TZ", b"UTC0");
    p.clock = Some(1_700_000_000);
    let f = d.name("a.dat");
    let points = [[1.0, -2.5, 1e-9], [f64::NAN, 1e7, 0.0]];
    assert_eq!(p.mri_write_control_points(&points, 1, &f), 0);
    let text = d.text("a.dat");
    assert!(text.starts_with(
        "1.000000 -2.500000 0.000000\nnan 10000000.000000 0.000000\ninfo\nnumpoints 2\nuseRealRAS 1\nwritten by "
    ));
    assert!(text.ends_with(" on Tue Nov 14 22:13:20 2023\n"), "{text}");
    let got = p
        .mri_read_control_points(&f)
        .expect("no end")
        .expect("points");
    assert_eq!((got.points.len(), got.use_real_ras), (2, 1));
    assert_eq!(got.points[0], [1.0, -2.5, 0.0]);
    assert!(e.text().ends_with("Reading 2 control points...\n"));
    assert!(p.notices().as_slice().is_empty());
    // a point past the int range: FS-12
    for mode in [Fix, Reproduce] {
        let (mut p, o, _) = proc(mode);
        let mut m = p
            .mri_alloc_sequence(20, 20, 20, types::SHORT, 1)
            .expect("a volume");
        let r = p.mri_fill_points(&mut m, 300, &[[0.0; 3], [9.0, 0.0, 0.0]], 0);
        assert_eq!(r, Ok(0));
        // the ten places are 0.9 mm apart: every voxel of the line but the last
        assert!(
            o.text().ends_with("fillvaluse 300\nnhits = 9\n"),
            "{}",
            o.text()
        );
        assert!(!noted(&p, "FS-12"));
        p.mri_fill_points(&mut m, 300, &[[0.0; 3], [-1e12, 0.0, 0.0]], 0)
            .expect("no end");
        assert!(noted(&p, "FS-12"));
    }
}

#[test]
fn annotation_tables_and_point_sets_keep_long_names() {
    let d = Dir::new("tables");
    let long = "n".repeat(120);
    let f = d.put(
        "t.txt",
        format!("3 {long} 1 2 3 0\n4 b 255 0 255 0\n").as_bytes(),
    );
    for mode in [Fix, Reproduce] {
        let (mut p, o, _) = proc(mode);
        p.set_annotation_table_file(Some(&f));
        assert_eq!(p.index_to_name(3), long.as_bytes());
        assert!(noted(&p, "FS-430"));
        assert_eq!(p.annotation_to_index(0xff00ff), 4);
        assert_eq!(p.index_to_annotation(5), -1);
        assert_eq!(o.text().matches("2 entries").count(), 1);
        assert_eq!(p.annotation_table().len(), 2);
        // FS-431: a point outside the set
        let mut set = PointSet::default();
        assert_eq!(set.add(Point::new(1.0, 2.0, 3.0, 4.0)), 0);
        p.point_set_remove(&mut set, 1);
        p.point_set_remove(&mut set, -1);
        assert_eq!(set.points.len(), 1);
        assert!(noted(&p, "FS-431"));
    }
}

#[test]
fn a_point_set_saved_and_read_back() {
    let d = Dir::new("json");
    let mut set = PointSet::default();
    set.add(Point {
        labelname: b"a".to_vec(),
        ..Point::new(1.5, -2.0, 1e-7, 7.0)
    });
    set.add(Point::new(0.1, 0.2, 0.3, 1.0));
    let f = d.name("p.json");
    assert!(set.save(&f));
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let got = p.load_fs_point_set(&f).expect("a set");
        assert_eq!(got.vox2ras, b"scanner_ras");
        assert_eq!(got.points.len(), 2);
        // the reader takes `legacy_stat`, which the writer always gives as 1
        assert_eq!(got.points[0], Point::new(1.5, -2.0, 1e-7, 1.0));
        assert!(p.notices().as_slice().is_empty());
        // FS-433: what is no point set
        for (text, kind, what) in [
            (
                &b"[1, 2]"[..],
                "type_error",
                "[json.exception.type_error.305] cannot use operator[] with a string argument with array",
            ),
            (
                b"{\"vox2ras\": 3}",
                "type_error",
                "[json.exception.type_error.302] type must be string, but is number",
            ),
            (
                b"",
                "parse_error",
                "[json.exception.parse_error.101] parse error at 1: syntax error - unexpected end of input; expected '[', '{', or a literal",
            ),
        ] {
            let g = d.put("q.json", text);
            let (mut p, _, e) = proc(mode);
            let end = p.load_fs_point_set(&g).expect_err("an end");
            assert!(noted(&p, "FS-433"));
            if mode.reproduce() {
                assert_eq!(end, Stop::Exit(134));
                assert_eq!(
                    e.text(),
                    format!(
                        "terminate called after throwing an instance of 'nlohmann::detail::{kind}'\n  what():  {what}\n"
                    )
                );
            } else {
                assert_eq!(end, Stop::Exit(1));
                let name = String::from_utf8_lossy(&g).into_owned();
                assert_eq!(e.text(), format!("error: loadfsPointSet({name}): {what}\n"));
            }
        }
    }
}

#[test]
fn registration_files_written_and_read_back() {
    let d = Dir::new("reg");
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    for (k, v) in [
        0.5f32, -1.25, 3.0, 4.5, 2.0, 1.0, -8.0, 16.0, 0.0, 1.0, 1.0, -2.0,
    ]
    .iter()
    .enumerate()
    {
        m.set(k as i32 / 4 + 1, k as i32 % 4 + 1, *v);
    }
    m.set(4, 4, 1.0);
    let (mut p, o, _) = proc(Fix);
    p.env
        .set(b"FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING", b"D");
    let f = d.name("a.xfm");
    assert_eq!(p.regio_write_mincxfm(&f, &m, Some(b"made here")), 0);
    let text = d.text("a.xfm");
    assert!(text.starts_with(
        "MNI Transform File\n% made here\n% This file was created by prog\n% D\n\nTransform_Type = Linear;\nLinear_Transform =\n5.000000e-01 "
    ));
    let got = p.regio_read_mincxfm(&f, true);
    assert_eq!((got.status, got.matrix.as_ref()), (0, Some(&m)));
    assert_eq!(got.info.as_deref(), Some(&b"% made here"[..]));
    let r = RegisterInfo {
        subject: Some(b"bert"),
        inplane: 1.0,
        betplane: 2.0,
        intensity: 0.15,
        method: 0,
    };
    let f = d.name("register.dat");
    assert_eq!(p.regio_write_register(&f, &r, &m), 0);
    assert_eq!(p.regio_read_registermat(&f), Ok(Some(m)));
    assert_eq!(o.text(), "\n% made here\n\n");
    assert!(p.notices().as_slice().is_empty());
}
