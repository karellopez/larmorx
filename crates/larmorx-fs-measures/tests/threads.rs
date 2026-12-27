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
    for d in ["surf", "mri", "label", "stats"] {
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

/// The files of the head's folders.
const GIVEN: [&str; 14] = [
    "aseg.mgz",
    "orig.mgz",
    "brainmask.mgz",
    "talairach.xfm",
    "lh.a.label",
    "lh.p.annot",
    "rh.p.annot",
    "lh.thickness",
    "lh.white",
    "lh.pial",
    "lh.sphere.reg",
    "rh.white",
    "rh.pial",
    "rh.sphere.reg",
];

/// More of the head: regions, a brain mask, a transform, tables of names and colours.
fn more(folder: &Path) {
    let sub = folder.join("sub");
    std::fs::create_dir_all(sub.join("mri/transforms")).expect("a folder");
    let mut table = Vec::new();
    for v in [1i32, -2, 3, 5] {
        table.extend(v.to_be_bytes());
    }
    table.extend(b"made\0");
    table.extend(3i32.to_be_bytes());
    for (k, name) in [(0i32, b"zero\0"), (1, b"fold\0"), (2, b"side\0")] {
        for v in [k, 5] {
            table.extend(v.to_be_bytes());
        }
        table.extend(name);
        for v in [k + 1, 0, 0, 0] {
            table.extend(v.to_be_bytes());
        }
    }
    let count = octahedron(9).0.len() as i32;
    let mut b = count.to_be_bytes().to_vec();
    for v in 0..count {
        b.extend(v.to_be_bytes());
        // (some vertices without a region)
        b.extend(if v % 11 < 2 { 0 } else { 1 + v / 40 % 3 }.to_be_bytes());
    }
    b.extend(table);
    for hemi in ["lh", "rh"] {
        std::fs::write(sub.join(format!("label/{hemi}.p.annot")), &b).expect("an annotation");
    }
    std::fs::copy(sub.join("mri/aseg.mgz"), sub.join("mri/brainmask.mgz")).expect("a mask");
    std::fs::copy(sub.join("mri/aseg.mgz"), sub.join("mri/orig.mgz")).expect("a volume");
    std::fs::write(folder.join("t.txt"), "fold 2.5\nside -1\n").expect("a text");
    std::fs::write(folder.join("m.tif"), map()).expect("a map");
    let mut values = b"\xff\xff\xff".to_vec();
    for n in [count, 2 * count - 4, 1] {
        values.extend(n.to_be_bytes());
    }
    values.extend((0..count).flat_map(|v| ((v % 7) as f32 / 4.0).to_be_bytes()));
    std::fs::write(sub.join("surf/lh.thickness"), values).expect("a thickness");
    let xfm = "MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n1 0 0 2\n0 1 0 0\n0 0 1 0;\n";
    std::fs::write(sub.join("mri/transforms/talairach.xfm"), xfm).expect("a transform");
    let names: String = [0, 2, 3, 17, 41, 42]
        .iter()
        .map(|n| format!("{n} L{n} {n} 1 2 0\n"))
        .collect();
    for name in ["FreeSurferColorLUT.txt", "ASegStatsLUT.txt", "t.ctab"] {
        std::fs::write(folder.join(name), names.replace("L17", "a")).expect("a table");
    }
}

/// A map of 8 columns and 16 rows: a TIFF file of three pages of floats.
fn map() -> Vec<u8> {
    let mut b = b"II*\0\0\0\0\0".to_vec();
    let mut link = 4;
    for page in 0..3u32 {
        let at = b.len() as u32;
        for k in 0..128u32 {
            b.extend((((k * 7 + page * 5) % 23) as f32 / 4.0 - 1.0).to_le_bytes());
        }
        let next = (b.len() as u32).to_le_bytes();
        b[link..link + 4].copy_from_slice(&next);
        let tags = [
            (256u16, 8u32),
            (257, 16),
            (258, 32),
            (259, 1),
            (262, 1),
            (273, at),
            (274, 4),
            (277, 1),
            (278, 16),
            (279, 512),
            (284, 1),
            (339, 3),
        ];
        b.extend((tags.len() as u16).to_le_bytes());
        for (tag, value) in tags {
            let long = matches!(tag, 256 | 257 | 273 | 278 | 279);
            b.extend(tag.to_le_bytes());
            b.extend(if long { 4u16 } else { 3 }.to_le_bytes());
            b.extend(1u32.to_le_bytes());
            b.extend(value.to_le_bytes());
        }
        link = b.len();
        b.extend([0; 4]);
    }
    b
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
    // (the time, the memory and the threads of the run itself, and the machine)
    let own = [
        " took ",
        "VmPeak",
        "avail.processors",
        "cwd ",
        "cmdline ",
        "sysname ",
        "hostname ",
        "machine ",
        "user ",
    ];
    let said = said
        .replace(&dir, "<dir>")
        .lines()
        .filter(|l| !own.iter().any(|w| l.contains(w)))
        .collect::<Vec<_>>()
        .join("\n");
    let mut files = Vec::new();
    for d in ["mri", "label", "stats", "surf"] {
        for f in std::fs::read_dir(folder.join("sub").join(d)).expect("a folder") {
            let f = f.expect("a file").path();
            if f.is_dir() {
                continue;
            }
            let name = f
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            if !GIVEN.contains(&&*name) {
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

/// The programs that take many files, each by its whole name in the system's own form (on Windows with a drive and `\` alone): the same files on
/// any number of threads.
#[test]
fn many_files_by_their_whole_names() {
    let folder = tempfile::tempdir().expect("a folder");
    head(folder.path());
    more(folder.path());
    let part = std::path::MAIN_SEPARATOR;
    let own = |s: String| s.replace('/', &part.to_string());
    let sides: String = ["lh", "rh"]
        .map(|h| {
            format!("--{h}-white @/sub/surf/{h}.white --{h}-pial @/sub/surf/{h}.pial --{h}-cortex-mask @/sub/label/lh.a.label ")
        })
        .concat();
    let regions = "--lh-annot @/sub/label/lh.p.annot 1000 --rh-annot @/sub/label/rh.p.annot 2000";
    let volume = "mri_surf2volseg --i @/sub/mri/aseg.mgz --o @/sub/mri/out.mgz";
    for (line, files) in [
        (format!("{volume} --fix-presurf-with-ribbon @/sub/mri/brainmask.mgz {sides}"), 1),
        (format!("{volume} --label-cortex {sides} {regions}"), 1),
        (format!("{volume} --label-wm {sides} {regions} --nhops 3"), 1),
        ("mris_jacobian @/sub/surf/lh.white @/sub/surf/lh.sphere.reg @/sub/label/lh.out".to_owned(), 1),
        ("mris_label2annot --s sub --h lh --ctab @/t.ctab --surf white --annot-path @/sub/label/lh.o.annot --l @/sub/label/lh.a.label".to_owned(), 1),
        ("mri_brainvol_stats --subject sub".to_owned(), 1),
        ("mrisp_paint -a 2 @/m.tif#1 @/sub/surf/lh.sphere.reg @/sub/label/lh.out".to_owned(), 1),
        ("mrisp_paint -coords white @/m.tif @/sub/surf/lh.sphere.reg @/sub/label/lh.out.asc".to_owned(), 1),
        ("mris_curvature_stats -m -n -G --shapeIndex -h 9 -o @/sub/label/t.txt -F white sub lh thickness".to_owned(), 21),
        ("mris_curvature_stats -G --continuous --lowPassFilter 0.2 -F white sub lh".to_owned(), 0),
        ("mris_convert --to-scanner @/sub/surf/lh.white @/sub/label/lh.o.asc".to_owned(), 1),
        ("mris_convert --upsample 2 1 -t sub @/sub/surf/lh.white @/sub/label/lh.o.asc".to_owned(), 1),
        ("mris_convert --annot @/sub/label/lh.p.annot --parcstats @/t.txt @/sub/surf/lh.white @/sub/label/lh.o.asc".to_owned(), 1),
        ("mris_convert --label @/sub/label/lh.a.label a @/sub/surf/lh.white @/sub/label/lh.o.annot".to_owned(), 1),
        ("mris_convert --volume2 @/sub/surf/lh.white @/sub/surf/lh.pial nolabel @/sub/label/lh.o".to_owned(), 1),
        ("mris_convert --area @/sub/surf/lh.white @/sub/label/o.mgh".to_owned(), 1),
        ("mris_convert --max-edge-stat @/sub/surf/lh.white 2 @/sub/label/o.mgh".to_owned(), 1),
        ("mris_convert -n @/sub/surf/lh.white @/sub/label/o.mgh".to_owned(), 1),
        ("mris_convert --combinesurfs @/sub/surf/lh.white @/sub/surf/lh.pial @/sub/label/lh.o.geo".to_owned(), 1),
        ("mri_label2label --annot-fill-holes @/sub/surf/lh.white @/sub/label/lh.p.annot @/sub/label/holes.mgh".to_owned(), 1),
    ] {
        let line = own(line);
        for mode in [Fix, Reproduce] {
            let one = run(folder.path(), &line, mode, 1);
            assert_eq!((one.0, one.2.len()), (0, files), "{line}: {}", one.1);
            let more = run(folder.path(), &line, mode, 3);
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

/// The vertices and the faces of a surface's text.
fn text_of(b: &[u8]) -> (Vec<[f64; 3]>, Vec<[usize; 3]>) {
    let t = String::from_utf8_lossy(b).into_owned();
    let mut lines = t.lines().skip(1);
    let row = |l: &str| -> Vec<f64> {
        let words = l.split_whitespace();
        words.map(|w| w.parse().expect("a number")).collect()
    };
    let n = row(lines.next().expect("the counts"));
    let rows: Vec<Vec<f64>> = lines.map(row).collect();
    let (at, faces) = rows.split_at(n[0] as usize);
    assert_eq!(faces.len(), n[1] as usize);
    (
        at.iter().map(|r| [r[0], r[1], r[2]]).collect(),
        faces
            .iter()
            .map(|r| [r[0] as usize, r[1] as usize, r[2] as usize])
            .collect(),
    )
}

fn cross(at: &[[f64; 3]], f: [usize; 3]) -> [f64; 3] {
    let [a, b, c] = f.map(|v| at[v]);
    let (u, v): ([f64; 3], [f64; 3]) = (
        std::array::from_fn(|k| b[k] - a[k]),
        std::array::from_fn(|k| c[k] - a[k]),
    );
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

fn area(at: &[[f64; 3]], faces: &[[usize; 3]]) -> f64 {
    let one = |&f: &[usize; 3]| cross(at, f).iter().map(|c| c * c).sum::<f64>().sqrt() / 2.0;
    faces.iter().map(one).sum()
}

/// What `mris_convert` gives where FreeSurfer's answer is a defect's: a surface with a border cut finer everywhere, two surfaces as one with
/// all their faces in the file, the normals of the surface that is written.
#[test]
fn what_the_corrections_of_mris_convert_give() {
    let folder = tempfile::tempdir().expect("a folder");
    head(folder.path());
    let (at, mut faces) = octahedron(5);
    let at: Vec<[f32; 3]> = at.iter().map(|p| p.map(|c| c as f32 * 4.0)).collect();
    faces.remove(20);
    surface(&folder.path().join("lh.open"), &at, &faces);
    let one = |line: &str, mode| {
        let (status, said, files) = run(folder.path(), line, mode, 2);
        assert_eq!((status, files.len()), (0, 1), "{line}: {said}");
        files.into_iter().next().expect("a file").1
    };
    // FS-2437: every edge that may be, the hole's three too
    let line = "mris_convert --upsample 2 1 @/lh.open @/sub/label/lh.o.asc";
    let (coarse, own) = text_of(&one("mris_convert @/lh.open @/sub/label/lh.o.asc", Fix));
    let (fine, cut) = text_of(&one(line, Fix));
    let (_, few) = text_of(&one(line, Reproduce));
    let (n, m, k) = (own.len(), cut.len(), few.len());
    assert!(2 * m > 5 * n && k < 2 * n, "{n} faces: {m}, FreeSurfer {k}");
    assert!((area(&fine, &cut) - area(&coarse, &own)).abs() < 1e-2 * area(&coarse, &own));
    let mut edges = std::collections::HashSet::new();
    for f in &cut {
        for k in 0..3 {
            let (a, b) = (f[k], f[(k + 1) % 3]);
            assert_ne!(a, b, "a face without a corner twice");
            edges.insert((a.min(b), a.max(b)));
        }
    }
    let euler = fine.len() as i64 - edges.len() as i64 + cut.len() as i64;
    assert_eq!(euler, 1, "a sphere with one hole");
    // FS-2462: the file of two surfaces holds the faces of both
    let both = "mris_convert --combinesurfs @/sub/surf/lh.white @/sub/surf/lh.pial";
    let whole = one(&format!("{both} @/sub/label/lh.o.asc"), Fix);
    for (mode, all) in [(Fix, true), (Reproduce, false)] {
        let (status, said, files) = run(
            folder.path(),
            &format!("{both} @/sub/label/lh.both"),
            mode,
            1,
        );
        assert_eq!((status, files.len()), (0, 1), "{said}");
        std::fs::write(folder.path().join("lh.both"), &files[0].1).expect("a surface");
        let again = one("mris_convert @/lh.both @/sub/label/lh.o.asc", Fix);
        let after = |b: &[u8]| b.iter().position(|&c| c == b'\n').map(|k| b[k..].to_vec());
        assert_eq!(after(&again) == after(&whole), all, "{mode:?}");
    }
    // FS-2448: the normals of an STL file are its triangles' own
    for (mode, own) in [(Fix, true), (Reproduce, false)] {
        let b = one(
            "mris_convert --left-right-rev @/sub/surf/lh.white @/sub/label/o.stl",
            mode,
        );
        let (triangles, _) = b[84..].as_chunks::<50>();
        let good = triangles.iter().all(|t| {
            let (floats, _) = t.as_chunks::<4>();
            let c: Vec<f64> = floats
                .iter()
                .map(|c| f32::from_le_bytes(*c).into())
                .collect();
            let p = [[c[3], c[4], c[5]], [c[6], c[7], c[8]], [c[9], c[10], c[11]]];
            let n = cross(&p, [0, 1, 2]);
            let l = n.iter().map(|x| x * x).sum::<f64>().sqrt();
            (0..3).all(|k| (n[k] / l - c[k]).abs() < 1e-5)
        });
        assert_eq!(good, own, "{mode:?}");
    }
}
