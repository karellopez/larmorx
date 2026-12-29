// SPDX-License-Identifier: Apache-2.0
//! The small programs of volumes and transforms, their files named by whole names: the same answers and the same files on one
//! thread and on several, and a text or two that says they do their work.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;

#[derive(Clone, Default)]
struct Text(Arc<Mutex<Vec<u8>>>);

impl Write for Text {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the text").extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Text {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("the text")).into_owned()
    }
}

/// A folder of files, taken away at the end.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Folder {
        Folder(tempfile::tempdir().expect("a folder"))
    }

    fn file(&self, name: &str) -> String {
        self.0
            .path()
            .join(name)
            .to_str()
            .expect("a name")
            .to_owned()
    }

    fn write(&self, name: &str, text: impl AsRef<[u8]>) -> String {
        let path = self.0.path().join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        std::fs::write(&path, text).expect("a file");
        self.file(name)
    }
}

/// (some fifty pieces of the threads' work)
const SIZE: [usize; 3] = [61, 50, 67];

/// A volume of bytes: `of` its value at a column, a row and a slice.
fn volume(of: impl Fn(usize, usize, usize) -> usize) -> Vec<u8> {
    let mut b = Vec::new();
    let [w, h, d] = SIZE;
    for v in [1, w as i32, h as i32, d as i32, 1, 0, 0] {
        b.extend(v.to_be_bytes());
    }
    b.extend(1i16.to_be_bytes());
    let geometry = [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ];
    b.extend(geometry.iter().flat_map(|v| v.to_be_bytes()));
    b.resize(284, 0);
    for z in 0..d {
        for y in 0..h {
            b.extend((0..w).map(|x| of(x, y, z) as u8));
        }
    }
    b
}

/// A program's status and texts.
fn run(threads: usize, folder: &Path, words: &[&str]) -> (i32, String, String) {
    let (out, err) = (Text::default(), Text::default());
    let mut env = Environment::new();
    env.set(b"OMP_NUM_THREADS", threads.to_string().as_bytes());
    env.set(b"SUBJECTS_DIR", folder.to_str().expect("a name").as_bytes());
    let args: Vec<Vec<u8>> = words[1..].iter().map(|w| w.as_bytes().to_vec()).collect();
    let streams = (Box::new(out.clone()), Box::new(err.clone()));
    let status = larmorx_fs_volumes::run(
        words[0],
        &args,
        env,
        UpstreamDefects::Fix,
        streams.0,
        streams.1,
    );
    (status.expect("a program"), out.text(), err.text())
}

/// The same answer and file on one thread and on several; the texts of the first.
fn twice(f: &Folder, status: i32, output: &str, words: &[&str]) -> (String, Vec<u8>) {
    let mut last: Option<(String, Vec<u8>)> = None;
    for threads in [1, 4, 7] {
        let _ = std::fs::remove_file(output);
        let (code, out, err) = run(threads, f.0.path(), words);
        assert_eq!(code, status, "{words:?}: {out}{err}");
        let mut bytes = std::fs::read(output).unwrap_or_default();
        // (the tags after the voxels hold the hour)
        bytes.truncate(284 + 4 * SIZE.iter().product::<usize>());
        let text: String = out
            .lines()
            .filter(|l| !l.contains("VmPeak") && !l.contains("took"))
            .collect();
        if let Some(first) = &last {
            assert!(
                *first == (text.clone(), bytes.clone()),
                "{words:?}: {threads} threads"
            );
        }
        last = Some((text, bytes));
    }
    last.expect("two runs")
}

#[test]
fn two_volumes_are_compared() {
    let f = Folder::new();
    let a = f.write("a.mgh", volume(|x, y, z| (x + 3 * y + z) % 200));
    let b = f.write(
        "b.mgh",
        volume(|x, y, z| (x + 3 * y + z) % 200 + usize::from((x, y, z) == (4, 5, 6)) * 9),
    );
    let d = f.file("d.mgh");
    let (text, file) = twice(&f, 106, &d, &["mri_diff", &a, &b, "--ssd", "--diff", &d]);
    assert!(
        text.contains("81.000000 sum of squared differences"),
        "{text}"
    );
    assert!(text.contains("maxdiff   9.00000000 at 4 5 6 0"), "{text}");
    let place = 284 + 4 * (4 + SIZE[0] * (5 + SIZE[1] * 6));
    assert_eq!(file[place..place + 4], 9f32.to_be_bytes());
    assert_eq!(run(2, f.0.path(), &["mri_diff", &a, &a]).0, 0);
    // (a log that names what was compared)
    let log = f.file("l.log");
    assert_eq!(
        run(2, f.0.path(), &["mri_diff", &a, &b, "--log", &log]).0,
        106
    );
    let text = std::fs::read_to_string(&log).expect("a log");
    assert!(text.contains(&format!("\nv2        {b}\n")), "{text}");
}

#[test]
fn changes_are_found_and_put_back() {
    let f = Folder::new();
    let a = f.write("a.mgh", volume(|x, y, z| (x * y + z) % 5));
    let b = f.write(
        "b.mgh",
        volume(|x, y, z| (x * y + z) % 5 + usize::from(x == 3) * 7),
    );
    let (d, m) = (f.file("d.mgh"), f.file("m.mgh"));
    twice(
        &f,
        0,
        &d,
        &["mri_seg_diff", "--seg1", &a, "--seg2", &b, "--diff", &d],
    );
    let (_, file) = twice(
        &f,
        0,
        &m,
        &["mri_seg_diff", "--seg", &a, "--diff-in", &d, "--merged", &m],
    );
    let voxels: Vec<u8> = file[284..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| v[3])
        .collect();
    assert_eq!(voxels, std::fs::read(&b).expect("a volume")[284..]);
}

#[test]
fn edits_are_gathered_and_time_points_fused() {
    let f = Folder::new();
    let made = volume(|x, y, z| 2 + (x + y + z) % 9);
    let edited = volume(|x, y, z| if x == 2 { 255 } else { 2 + (x + y + z) % 9 });
    for (name, v) in [
        ("wm", &edited),
        ("brainmask.auto", &made),
        ("brainmask", &edited),
    ] {
        // (a file that is not compressed is read as it is, whatever its name)
        f.write(&format!("s/mri/{name}.mgz"), v);
    }
    let out = f.file("e.mgh");
    let (text, _) = twice(&f, 0, &out, &["mri_compile_edits", "s", &out]);
    assert!(
        text.contains("Found 3350 ON edits in wm.mgz")
            && text.contains("6700 mri_compile_edits_found"),
        "{text}"
    );
    let seg = f.write("seg.mgh", volume(|x, y, z| [2, 41, 251][(x + y * z) % 3]));
    let plain = f.write("plain.mgh", volume(|x, y, z| [2, 41, 41][(x + y * z) % 3]));
    let words = [
        "mri_fuse_segmentations",
        "-a",
        &seg,
        &seg,
        "-c",
        &plain,
        &plain,
        "-n",
    ];
    let (text, _) = twice(
        &f,
        0,
        &out,
        &[
            &words[..],
            &[
                &f.file("s/mri/wm.mgz"),
                &f.file("s/mri/brainmask.auto.mgz"),
                &f.file("s/mri/wm.mgz"),
                &out,
            ],
        ]
        .concat(),
    );
    assert!(text.contains("CC labels"), "{text}");
}

#[test]
fn transforms_are_put_together() {
    let f = Folder::new();
    let side = |name: &str| {
        format!(
            "{name} volume info\nvalid = 1\nfilename = {name}.mgh\nvolume = 11 9 7\nvoxelsize = 1 1 1\nxras = -1 0 0\nyras = 0 0 -1\nzras = 0 1 0\ncras = 0 0 0\n"
        )
    };
    let lta = |shift: i32| {
        format!(
            "type = 0\nnxforms = 1\nmean = 0 0 0\nsigma = 1\n1 4 4\n1 0 0 {shift}\n0 1 0 0\n0 0 1 0\n0 0 0 1\n{}{}subject s\nfscale 0\n",
            side("src"),
            side("dst")
        )
    };
    let (one, two, out) = (
        f.write("one.lta", lta(3)),
        f.write("two.lta", lta(4)),
        f.file("o.lta"),
    );
    let (_, file) = twice(&f, 0, &out, &["mri_concatenate_lta", &one, &two, &out]);
    let text = String::from_utf8_lossy(&file).into_owned();
    assert!(text.contains("\n1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00 7.000000000000000e+00 \n"), "{text}");
    let points = f.write("p.dat", "1 2 3\ninfo\nnumpoints 1\nuseRealRAS 0\n");
    let to = f.file("q.dat");
    assert_eq!(
        run(
            1,
            f.0.path(),
            &["mri_map_cpdat", "-in", &points, "-out", &to, "-lta", &one]
        )
        .0,
        0
    );
    assert!(
        std::fs::read_to_string(&to)
            .expect("points")
            .starts_with("-2.000000 2.000000 3.000000\n")
    );
    let m = f.write("m.dat", "s\n1\n1\n1\n1 0 0 5\n0 2 0 0\n0 0 1 0\n0 0 0 1\n");
    let product = f.file("n.dat");
    assert_eq!(
        run(
            1,
            f.0.path(),
            &[
                "mri_matrix_multiply",
                "-im",
                &m,
                "-iim",
                &m,
                "-im",
                &m,
                "-om",
                &product
            ]
        )
        .0,
        0
    );
    assert!(
        std::fs::read_to_string(&product)
            .expect("a matrix")
            .contains("\n1.000000 0.000000 0.000000 5.000000\n0.000000 2.000000")
    );
    let v = f.write("v.mgh", volume(|x, _, _| x));
    let voxels = f.write("v2v.txt", "# made\n1 0 0 1\n0 1 0 0\n0 0 1 0\n0 0 0 1\n");
    let xfm = f.file("t.xfm");
    assert_eq!(
        run(1, f.0.path(), &["avi2talxfm", &v, &v, &voxels, &xfm]).0,
        0
    );
    assert!(std::fs::read_to_string(&xfm).expect("a transform").ends_with("1.000000 0.000000 0.000000 1.000000\n0.000000 1.000000 0.000000 0.000000\n0.000000 0.000000 1.000000 0.000000;\n"));
}

/// `mri_matrix_multiply -v` (`specs/freesurfer-classic-small.md` §2, step 2; never asked of FreeSurfer's program).
#[test]
fn a_product_says_what_it_reads() {
    let f = Folder::new();
    // (a MATLAB file of version 4: doubles, column by column)
    let mut matlab: Vec<u8> = [0i32, 4, 4, 0, 2]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    matlab.extend_from_slice(b"M\0");
    for c in 0..4 {
        for r in 0..4 {
            let v = if r == c {
                1.0
            } else if (r, c) == (1, 3) {
                -2.5
            } else {
                0.0f64
            };
            matlab.extend_from_slice(&v.to_le_bytes());
        }
    }
    let m = f.write("m.mat", matlab);
    let r = f.write("r.dat", "s\n1\n1\n1\n1 0 0 5\n0 1 0 0\n0 0 1 0\n0 0 0 1\n");
    let to = f.file("p.dat");
    let words = [
        "mri_matrix_multiply",
        "-v",
        "-im",
        &m,
        "-iim",
        &r,
        "-om",
        &to,
    ];
    let (status, out, err) = run(1, f.0.path(), &words);
    assert_eq!((status, err.as_str()), (0, ""));
    let row = |v: [&str; 4]| v.join("  ") + ";\n";
    let want = [
        format!("---------- {m} ------------\n"),
        row([" 1.00000", " 0.00000", " 0.00000", " 0.00000"]),
        row([" 0.00000", " 1.00000", " 0.00000", "-2.50000"]),
        row([" 0.00000", " 0.00000", " 1.00000", " 0.00000"]),
        row([" 0.00000", " 0.00000", " 0.00000", " 1.00000"]),
        format!("reading transform from .dat file {r}\ninverting matrix\n"),
        format!("writing transform to .dat file {to}\n"),
    ];
    assert_eq!(out, want.concat());
}
