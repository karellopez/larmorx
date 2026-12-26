// SPDX-License-Identifier: Apache-2.0
//! The programs on a small head made with whole numbers: the same files and the same lines on any number of threads.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use flate2::Compression;
use flate2::write::GzEncoder;
use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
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

/// A closed octahedron of side `n`: its corners, and its faces turned outwards.
fn octahedron(n: i32) -> (Vec<[i32; 3]>, Vec<[u32; 3]>) {
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut faces = Vec::new();
    for side in 0..8 {
        let s: [i32; 3] = std::array::from_fn(|k| if side >> k & 1 == 1 { -1 } else { 1 });
        let turned = s[0] * s[1] * s[2] < 0;
        for i in 0..n {
            for j in 0..n - i {
                let mut p = |i: i32, j: i32| {
                    let p = [s[0] * i, s[1] * j, s[2] * (n - i - j)];
                    *number.entry(p).or_insert_with(|| {
                        at.push(p);
                        at.len() as u32 - 1
                    })
                };
                let mut add = |a, b, c| faces.push(if turned { [a, c, b] } else { [a, b, c] });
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

fn surface(path: &Path, at: &[[f32; 3]], faces: &[[u32; 3]]) {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    std::fs::write(path, b).expect("a surface");
}

/// A head: two hemispheres with their white and pial surfaces and registered spheres, a volume, a label.
fn head(folder: &Path) {
    let (corners, faces) = octahedron(9);
    for d in ["surf", "mri", "label"] {
        std::fs::create_dir_all(folder.join("sub").join(d)).expect("a folder");
    }
    for (hemi, side) in [("lh", -11.0f32), ("rh", 11.0)] {
        // (unevenly scaled, and off the voxels' centres)
        for (name, size) in [("white", 0.8125f32), ("pial", 1.0625), ("sphere.reg", 4.25)] {
            let at: Vec<[f32; 3]> = corners
                .iter()
                .enumerate()
                .map(|(v, p)| {
                    let more = (v % 5) as f32 / 16.0;
                    let [x, y, z] = p.map(|c| c as f32 * (size + more / 8.0));
                    [x + side, y + 0.3125 + more, z - 0.4375]
                })
                .collect();
            surface(&folder.join(format!("sub/surf/{hemi}.{name}")), &at, &faces);
        }
    }
    let dims = [44i32, 28, 30];
    let mut b = Vec::new();
    for v in [1, dims[0], dims[1], dims[2], 1, 0, 0] {
        b.extend(v.to_be_bytes());
    }
    b.extend(1i16.to_be_bytes());
    let geometry = [1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0];
    b.extend(geometry.iter().flat_map(|&v| (v as f32).to_be_bytes()));
    b.resize(284, 0);
    b.extend((0..dims.iter().product::<i32>()).map(|i| [2u8, 3, 41, 42, 17][i as usize / 7 % 5]));
    let file = std::fs::File::create(folder.join("sub/mri/aseg.mgz")).expect("a volume");
    let mut gz = GzEncoder::new(file, Compression::fast());
    gz.write_all(&b)
        .and_then(|()| gz.finish().map(|_| ()))
        .expect("a volume");
    let points: String = (0..60)
        .map(|v| format!("{}  1.000  2.000  3.000 0.5\n", 3 * v))
        .collect();
    std::fs::write(
        folder.join("sub/label/lh.a.label"),
        format!("#!ascii label  , from subject sub vox2ras=TkReg\n60\n{points}"),
    )
    .expect("a label");
}

/// A program's status, lines and files on so many threads.
fn run(
    folder: &Path,
    line: &str,
    mode: UpstreamDefects,
    threads: usize,
) -> (i32, String, Vec<(String, Vec<u8>)>) {
    let dir = folder.to_str().expect("a name").to_owned();
    let mut words = line.split_whitespace().map(|w| w.replace("@", &dir));
    let program = words.next().expect("a program");
    let args: Vec<Vec<u8>> = words.map(String::into_bytes).collect();
    let env = Environment::from_pairs([
        ("SUBJECTS_DIR", dir.as_str()),
        ("FREESURFER_HOME", dir.as_str()),
        ("OMP_NUM_THREADS", &threads.to_string()),
        ("USER", "someone"),
        ("USERNAME", "someone"),
    ]);
    let (out, err) = (Text::default(), Text::default());
    let status = larmorx_fs_measures::run(
        &program,
        &args,
        env,
        mode,
        Box::new(out.clone()),
        Box::new(err.clone()),
    )
    .expect("a program of the crate");
    let mut said = String::new();
    for text in [out, err] {
        said += &String::from_utf8_lossy(&text.0.lock().expect("the text"));
    }
    let said = said
        .replace(&dir, "<dir>")
        .lines()
        .filter(|l| !l.contains(" took "))
        .collect::<Vec<_>>()
        .join("\n");
    let mut files = Vec::new();
    for d in ["mri", "label"] {
        for f in std::fs::read_dir(folder.join("sub").join(d)).expect("a folder") {
            let f = f.expect("a file").path();
            let name = f
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            if name != "aseg.mgz" && name != "lh.a.label" {
                files.push((name, std::fs::read(&f).expect("a file")));
                std::fs::remove_file(&f).expect("a file");
            }
        }
    }
    files.sort();
    (status, said, files)
}

#[test]
fn the_same_on_any_number_of_threads() {
    let folder = tempfile::tempdir().expect("a folder");
    head(folder.path());
    let map = "mri_label2label --srcsubject sub --trgsubject sub --srclabel @/sub/label/lh.a.label --trglabel new --hemi lh --regmethod surface";
    for (line, files) in [
        ("mris_volmask --save_ribbon --save_distance sub", 7),
        (
            "mris_volmask --save_distance --cap_distance 7 --parallel sub",
            5,
        ),
        ("mris_volmask --cap_distance 0.5 sub", 1),
        ("mris_volmask --edit_aseg sub", 1),
        (map, 1),
        (&format!("{map} --projabs 0.5 --dilate 2 --erode 1"), 1),
        (
            "mri_label2label --label-cortex @/sub/surf/lh.pial @/sub/mri/aseg.mgz 1 @/sub/label/c.label",
            1,
        ),
    ] {
        for mode in [Fix, Reproduce] {
            let one = run(folder.path(), line, mode, 1);
            assert_eq!((one.0, one.2.len()), (0, files), "{line}: {}", one.1);
            let more = run(folder.path(), line, mode, 3);
            assert!(one == more, "{line} on 3 threads: {}", more.1);
        }
    }
}

/// An annotation's whole name in the system's own form (on Windows with a drive and `\` alone): read there and written
/// there, not in the subject's folder of labels.
#[test]
fn an_annotation_by_its_whole_name() {
    let folder = tempfile::tempdir().expect("a folder");
    head(folder.path());
    let count = octahedron(9).0.len() as i32;
    let mut b = count.to_be_bytes().to_vec();
    for v in 0..count {
        b.extend(v.to_be_bytes());
        b.extend((1 + v % 7).to_be_bytes());
    }
    std::fs::write(folder.path().join("a.annot"), &b).expect("an annotation");
    let part = std::path::MAIN_SEPARATOR;
    let line = format!(
        "mri_label2label --srcsubject sub --trgsubject sub --srclabel @/sub/label/lh.a.label --trglabel new --hemi lh --regmethod surface --direct @{part}a.annot @{part}b.annot"
    );
    for mode in [Fix, Reproduce] {
        let (status, said, others) = run(folder.path(), &line, mode, 1);
        assert_eq!((status, others.len()), (0, 0), "{said}");
        let made = folder.path().join("b.annot");
        assert!(std::fs::read(&made).expect("an annotation") == b, "{said}");
        std::fs::remove_file(made).expect("an annotation");
    }
}

#[test]
fn a_folder_is_no_path_file() {
    // (FreeSurfer reads it forever: never compared)
    let folder = tempfile::tempdir().expect("a folder");
    head(folder.path());
    let line = "mri_label2label --usepathfiles --srcsubject sub --trgsubject sub --srclabel @/sub --trglabel @/x --hemi lh --regmethod surface";
    for mode in [Fix, Reproduce] {
        let (status, said, _) = run(folder.path(), line, mode, 1);
        assert_eq!(status, 1);
        assert!(
            said.contains("cannot be read (FreeSurfer reads it forever)"),
            "{said}"
        );
    }
}
