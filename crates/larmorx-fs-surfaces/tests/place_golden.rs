// SPDX-License-Identifier: Apache-2.0
//! `mris_place_surface` on a small head made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux
//! x64 by `validation/investigations/freesurfer-cleanroom-place/golden.py`), on every number of threads and at every vector width.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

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

struct Draw(u64);

impl Draw {
    /// A whole number from 0 to `n` - 1.
    fn below(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 33) % n as u64) as i32
    }
}

/// The side of the volumes, voxels, and of the octahedron the surfaces are.
const SIZE: i32 = 40;
const SIDE: i32 = 12;

/// An octahedron of side [`SIDE`] cut into triangles, closed: its corners in eighths of mm, `scale` eighths a step, each moved by up to
/// `noise` eighths.
fn surface(scale: i32, noise: i32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut draw = Draw(88_172_645_463_325_252);
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            at.push(p.map(|c| (scale * c + draw.below(2 * noise + 1) - noise) as f32 / 8.0));
            at.len() as u32 - 1
        })
    };
    let mut faces = Vec::new();
    let n = SIDE;
    for side in 0..8 {
        let s: [i32; 3] = std::array::from_fn(|k| if side >> k & 1 == 1 { -1 } else { 1 });
        let turned = s[0] * s[1] * s[2] < 0;
        for i in 0..n {
            for j in 0..n - i {
                let mut p = |i: i32, j: i32| of([s[0] * i, s[1] * j, s[2] * (n - i - j)]);
                let mut add = |a: u32, b: u32, c: u32| {
                    faces.push(if turned { [a, c, b] } else { [a, b, c] });
                };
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

fn surface_file(at: &[[f32; 3]], faces: &[[u32; 3]]) -> Vec<u8> {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    // the geometry of the volume it was made from
    b.extend([2, 0, 20].into_iter().flat_map(i32::to_be_bytes));
    b.extend(
        format!("valid = 1\nfilename = brain.mgh\nvolume = {SIZE} {SIZE} {SIZE}\nvoxelsize = 1 1 1\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 0 0 0\n")
            .bytes(),
    );
    b
}

/// An MGH file of [`SIZE`] voxels a side, 1 mm each, in FreeSurfer's usual directions; `kind`: 0 bytes, 1 whole numbers.
fn volume_file(kind: i32, of: impl Fn([i32; 3]) -> i32) -> Vec<u8> {
    let mut b = Vec::new();
    for n in [1, SIZE, SIZE, SIZE, 1, kind, 0] {
        b.extend(n.to_be_bytes());
    }
    b.extend(1i16.to_be_bytes());
    let numbers = [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ];
    b.extend(numbers.iter().flat_map(|v| v.to_be_bytes()));
    b.resize(284, 0);
    for z in 0..SIZE {
        for y in 0..SIZE {
            for x in 0..SIZE {
                // the place in the surface's coordinates: x to the left, y along the slices, z up the rows
                let half = SIZE / 2;
                let v = of([half - x, z - half, half - y]);
                if kind == 0 {
                    b.push(v as u8);
                } else {
                    b.extend(v.to_be_bytes());
                }
            }
        }
    }
    b
}

/// The statistics as `mris_autodet_gwstats` writes them (FreeSurfer reads the lines in their order: one that is missing leaves others 0).
const STATS: &str = "hemicode           1
white_border_hi    114.446144
white_border_low   62.000000
white_outside_low  50.176704
white_inside_hi    120.000000
white_outside_hi   114.446144
pial_border_hi    50.176704
pial_border_low   26.530113
pial_outside_low  10.000000
pial_inside_hi    95.553856
pial_outside_hi   44.265057
use_mode 1
variablesigma 3.000000
std_scale 1.000000
adWHITE_MATTER_MEAN 110.000000
MAX_WHITE 120.000000
MIN_BORDER_WHITE 85.000000
MAX_BORDER_WHITE 105.000000
MAX_GRAY 95.000000
MID_GRAY 61.500000
MIN_GRAY_AT_CSF_BORDER 40.000000
MAX_GRAY_AT_CSF_BORDER 75.000000
MIN_CSF 10.000000
adMAX_CSF 40.000000
white_mean 105.000000
white_mode 105.000000
white_std 9.446143
gray_mean 62.000000
gray_mode 62.000000
gray_std 11.823296
min_border_white 62.000000
max_border_white 114.446144
min_gray_at_white_border 50.176704
max_gray 95.553856
min_gray_at_csf_border 26.530113
max_gray_at_csf_border 50.176704
min_csf 10.000000
max_csf 38.353409
max_gray_scale 0.000000
max_scale_down 0.200000
";

/// The head in `dir`: white matter within 12 mm by the sum of the coordinates' sizes, gray within 15, fluid within 17.
fn make(dir: &Path) {
    let far = |p: [i32; 3]| p[0].abs() + p[1].abs() + p[2].abs();
    let mut draw = Draw(1_234_567_891);
    let noise: Vec<i32> = (0..SIZE.pow(3)).map(|_| draw.below(9) - 4).collect();
    let at = |p: [i32; 3]| {
        let [x, y, z] = p.map(|c| c + SIZE / 2 - 1);
        ((z.clamp(0, SIZE - 1) * SIZE + y.clamp(0, SIZE - 1)) * SIZE + x.clamp(0, SIZE - 1))
            as usize
    };
    let brain = volume_file(0, |p| {
        let far = far(p);
        let bright = p[2] == 14 && p[0].abs() < 2 && p[1].abs() < 3;
        let v = match far {
            _ if bright => 190,
            ..=11 => 106,
            12 => 90,
            13..=14 => 66,
            15 => 45,
            16..=17 => 22,
            _ => 3,
        };
        (v + noise[at(p)]).clamp(0, 255)
    });
    // (a T2's order of the tissues: fluid, gray matter, white matter)
    let second = volume_file(1, |p| {
        let v = match far(p) {
            ..=11 => 125,
            12..=14 => 190,
            15..=17 => 330,
            _ => 20,
        };
        v + 3 * noise[at(p)]
    });
    let wm = volume_file(0, |p| if far(p) < 12 { 110 } else { 0 });
    let labels = volume_file(1, |p| {
        let [x, y, z] = p;
        match far(p) {
            _ if x > 11 => 42,
            _ if x > 8 && y > 0 => 4,
            ..=11 if y > 6 => 12,
            ..=11 if z < -9 => 77,
            _ if z > 11 => 247,
            ..=11 => 2,
            12..=14 => 3,
            _ => 0,
        }
    });
    let (rough, faces) = surface(9, 2);
    let (outer, _) = surface(10, 1);
    let mut label = format!(
        "#!ascii label\n{}\n",
        rough.iter().filter(|p| p[0] < 7.0).count()
    );
    let mut regions = (rough.len() as i32).to_be_bytes().to_vec();
    for (v, p) in rough.iter().enumerate() {
        if p[0] < 7.0 {
            label += &format!("{v}  {:.3}  {:.3}  {:.3} 0.0\n", p[0], p[1], p[2]);
        }
        let region = if p[1] > 2.0 { 1 | 2 << 8 } else { 5 };
        regions.extend((v as i32).to_be_bytes());
        regions.extend(i32::to_be_bytes(region));
    }
    // places outside one side, in the scanner's coordinates
    let points: Vec<String> = (outer.iter().filter(|p| p[1] > 3.0 && p[2] > 3.0))
        .step_by(5)
        .map(|p| {
            let [x, y, z] = p.map(|c| 1.125 * c);
            format!(r#"{{"coordinates": {{"x": {x}, "y": {y}, "z": {z}}}}}"#)
        })
        .collect();
    let points = format!(
        r#"{{"points": [{}], "vox2ras": "scanner_ras"}}"#,
        points.join(", ")
    );
    // a table of two colours: the insula, and another region
    let text = |b: &mut Vec<u8>, t: &str| {
        b.extend((t.len() as i32 + 1).to_be_bytes());
        b.extend(t.as_bytes());
        b.push(0);
    };
    regions.extend([1, -2, 2].into_iter().flat_map(i32::to_be_bytes));
    text(&mut regions, "none");
    regions.extend(2i32.to_be_bytes());
    for (k, (name, colour)) in [("other", [5, 0, 0, 0]), ("insula", [1, 2, 0, 0])]
        .iter()
        .enumerate()
    {
        regions.extend((k as i32).to_be_bytes());
        text(&mut regions, name);
        regions.extend(colour.iter().flat_map(|c: &i32| c.to_be_bytes()));
    }
    for (name, bytes) in [
        ("brain.mgh", brain),
        ("wm.mgh", wm),
        ("t2.mgh", second),
        ("aseg.mgh", labels),
        ("lh.orig", surface_file(&rough, &faces)),
        ("lh.outer", surface_file(&outer, &faces)),
        ("stats.dat", STATS.as_bytes().to_vec()),
        ("lh.cortex.label", label.into_bytes()),
        ("lh.regions.annot", regions),
        ("points.json", points.into_bytes()),
    ] {
        std::fs::write(dir.join(name), bytes).expect("a file of the head");
    }
}

/// What is the run's own in the lines: its folder, times, memory, threads.
fn plain(text: &str, dir: &str) -> String {
    // (the last: a number of FreeSurfer's memory)
    let own = [
        "cd ",
        "setenv ",
        "mris_place_surface --",
        "mris_autodet_gwstats --",
        "larmorx: ",
        " ah ",
    ];
    let mut told = String::new();
    for line in text
        .lines()
        .filter(|l| !own.iter().any(|o| l.starts_with(o)))
    {
        // (the head's files stand behind the system's own separator)
        let line = line.replace(dir, "<dir>").replace("<dir>\\", "<dir>/");
        let cut = |from: &str| line.split(from).next().unwrap_or_default().to_owned() + from;
        let marks = [
            "VMPeak",
            "VmPeak",
            "host=",
            "finished in",
            "positioning took",
            "#ET#",
            "vno start",
        ];
        // (the minutes of a second volume's search)
        let timed = ["Creating ", "t = ", "   vno = ", "CPTL: "];
        if timed.iter().any(|m| line.starts_with(m)) {
            told += line.split([',', '=']).next().unwrap_or_default();
            told.push('\n');
            continue;
        }
        told += &marks
            .iter()
            .find(|m| line.contains(**m))
            .map_or(line.clone(), |m| cut(m));
        told.push('\n');
    }
    told
}

/// The numbers of a surface or a map: everything but a surface's line about its creator and its tags.
fn numbers(b: &[u8]) -> Vec<u8> {
    if !b.starts_with(b"\xff\xff\xfe") {
        return b.to_vec();
    }
    let at = b
        .windows(2)
        .position(|w| w == b"\n\n")
        .expect("the line of its creator")
        + 2;
    let count =
        |k: usize| u32::from_be_bytes(b[at + k..at + k + 4].try_into().expect("4")) as usize;
    b[at..at + 8 + 12 * (count(0) + count(4))].to_vec()
}

fn run(dir: &Path, words: &str, mode: UpstreamDefects) -> (i32, String, Option<Vec<u8>>) {
    let (o, e) = (Text::default(), Text::default());
    let out = dir.join("lh.out");
    let _ = std::fs::remove_file(&out);
    let name = dir.to_str().expect("a plain name");
    let (program, words) = match words.strip_prefix(STATISTICS) {
        Some(rest) => (STATISTICS, rest),
        None => ("mris_place_surface", words),
    };
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| match w.strip_prefix('@') {
            // (a file of the head)
            Some(f) => dir
                .join(f)
                .to_str()
                .expect("a plain name")
                .as_bytes()
                .to_vec(),
            None => w.as_bytes().to_vec(),
        })
        .collect();
    let status = larmorx_fs_surfaces::run(
        program,
        &args,
        Environment::from_pairs([
            ("OMP_NUM_THREADS", "1"),
            ("USER", "someone"),
            ("SUBJECTS_DIR", "none"),
        ]),
        mode,
        Box::new(o.clone()),
        Box::new(e.clone()),
    )
    .expect("the program");
    let text = |t: &Text| {
        let bytes = t.0.lock().expect("the text").clone();
        plain(&String::from_utf8_lossy(&bytes), name)
    };
    let told = format!("{}=====\n{}", text(&o), text(&e));
    // (a surface's file holds the second it was written in)
    (status, told, std::fs::read(out).ok().map(|f| numbers(&f)))
}

/// The program whose statistics the placement looks between, for the words that begin with its name.
const STATISTICS: &str = "mris_autodet_gwstats";

const WHITE: &str = "--adgws-in @stats.dat --lh --invol @brain.mgh --wm @wm.mgh --seg @aseg.mgh --o @lh.out --i @lh.orig --white";
const PIAL: &str = "--adgws-in @stats.dat --lh --invol @brain.mgh --wm @wm.mgh --seg @aseg.mgh --o @lh.out --i @lh.outer --pial --repulse-surf @lh.outer --white-surf @lh.outer --rip-label @lh.cortex.label --pin-medial-wall @lh.cortex.label";

fn cases() -> Vec<(&'static str, String, &'static str)> {
    vec![
        ("first", format!("{WHITE} --nsmooth 5"), "d7d02c156b13c3f7"),
        (
            "second",
            format!(
                "{WHITE} --rip-label @lh.cortex.label --rip-bg --rip-surf @lh.outer --aparc @lh.regions.annot"
            ),
            "3963fa5178d35e54",
        ),
        (
            "averages",
            format!("{WHITE} --nsmooth 1 --n_averages 1 --no-rip-midline"),
            "72911880a4c721ee",
        ),
        ("pial", PIAL.to_owned(), "733462c90779b25b"),
        (
            "points",
            format!("{WHITE} --nsmooth 5 --n_averages 1 --tps 0.6 @points.json 3 1 1 70 1 0.2"),
            "8c23ee58e076f8c4",
        ),
        (
            "several",
            format!("{PIAL} --white-surf @lh.orig --mm-refine 2 T1 @brain.mgh T2 @t2.mgh"),
            "b861a37fa5743beb",
        ),
        (
            "cover",
            format!("{PIAL} --cover-seg @aseg.mgh"),
            "97bb7a4cd64fde10",
        ),
        (
            "darkest",
            format!("{WHITE} --cbv-zero --n_averages 1"),
            "702cfc4fa662f138",
        ),
        (
            "shrink",
            format!("{WHITE} --shrink 0.4 --n_averages 1"),
            "9233c35531d4b57c",
        ),
        (
            "statistics",
            format!("{STATISTICS} --o @lh.out --i @brain.mgh --wm @wm.mgh --surf @lh.orig"),
            "e62e037b5d5f6030",
        ),
        (
            "curvature",
            "--curv-map @lh.orig 2 3 @lh.out".to_owned(),
            "962cbe87e1bb1e0a",
        ),
        (
            "areas",
            "--area-map @lh.orig @lh.out".to_owned(),
            "977115636aa20fd5",
        ),
        (
            "thickness",
            "--thickness @lh.orig @lh.outer 4 2 @lh.out".to_owned(),
            "6199347ed9ba4350",
        ),
    ]
}

#[test]
fn golden() {
    let dir = tempfile::tempdir().expect("a folder");
    make(dir.path());
    let dump = std::env::var_os("FS_PLACE_GOLDEN_DUMP").map(std::path::PathBuf::from);
    let mut wrong = Vec::new();
    for (name, words, want) in cases() {
        let (status, told, file) = run(dir.path(), &words, Reproduce);
        let file = file.unwrap_or_default();
        let mut h = Sha256::new();
        h.update(status.to_be_bytes());
        h.update(&told);
        h.update(&file);
        let hash: String = h
            .finalize()
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect();
        if hash != want {
            wrong.push(format!("{name}: {hash}"));
        }
        if let Some(to) = &dump {
            let to = to.join(name);
            std::fs::create_dir_all(&to).expect("a folder");
            for f in std::fs::read_dir(dir.path()).expect("the head").flatten() {
                std::fs::copy(f.path(), to.join(f.file_name())).expect("a copy");
            }
            std::fs::write(to.join("words"), &words).expect("the words");
            std::fs::write(to.join("said"), &told).expect("the lines");
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Both runs gave the same status, lines and numbers.
fn same(a: &(i32, String, Option<Vec<u8>>), b: &(i32, String, Option<Vec<u8>>), how: &str) {
    let other = a.1.lines().zip(b.1.lines()).find(|(x, y)| x != y);
    assert_eq!(other, None, "{how}: lines");
    assert!(a == b, "{how}: numbers");
}

/// One answer for every number of threads, and at every width of the processor's vectors.
#[test]
fn threads_and_widths() {
    let dir = tempfile::tempdir().expect("a folder");
    make(dir.path());
    // (a volume of whole numbers of 4 bytes is no kind that a second contrast may have: as short ones)
    let t2 = dir.path().join("t2.mgh");
    let whole = std::fs::read(&t2).expect("the volume");
    let mut short = whole[..284].to_vec();
    short[20..24].copy_from_slice(&4i32.to_be_bytes());
    short.extend(whole[284..].chunks(4).flat_map(|v| [v[2], v[3]]));
    std::fs::write(&t2, short).expect("the volume");
    let more = [
        (
            "forces",
            format!("{WHITE} --hinge 50 --spring_nzr 20 --n_averages 1"),
        ),
        (
            "first fall",
            format!("{WHITE} --first-peak-d1 --first-peak-d2 --stopmask @wm.mgh"),
        ),
        (
            "regions",
            format!(
                "{WHITE} --aparc @lh.regions.annot --rip-bg --rip-lesion --restore-255 --smooth-after-rip --nsmooth 2"
            ),
        ),
        ("second volume", format!("{PIAL} --mmvol @t2.mgh T2")),
        (
            "another contrast",
            format!("{PIAL} --mmvol @brain.mgh FLAIR"),
        ),
        (
            "fit",
            "--fit @lh.orig @brain.mgh @lh.outer 0.3 100 50 1 1 @lh.out".to_owned(),
        ),
    ];
    let all = cases()
        .into_iter()
        .map(|(name, words, _)| (name, words))
        .chain(more);
    for (name, words) in all {
        let one = run(dir.path(), &words, Fix);
        assert_eq!(one.0, 0, "{name}: {}", one.1);
        // (a map's option takes everything after it for its own)
        let three = match words.strip_prefix(STATISTICS) {
            Some(rest) => format!("{STATISTICS} --threads 3 {rest}"),
            None => format!("--threads 3 {words}"),
        };
        let three = run(dir.path(), &three, Fix);
        same(&one, &three, &format!("{name} on three threads"));
        for width in wide::widths() {
            wide::limit(width);
            let other = run(dir.path(), &words, Fix);
            same(&one, &other, &format!("{name} at {width:?}"));
        }
    }
}

/// Where no target is found, and where no error is left, FreeSurfer prints numbers that are none, with the sign x86-64 gives them: `-nan`,
/// on every processor (ARM's have no sign: GitHub, 2026-12-25; `larmorx_fs_core::sse`).
#[test]
fn numbers_that_are_none() {
    let dir = tempfile::tempdir().expect("a folder");
    make(dir.path());
    let nothing_found = format!(
        "{WHITE} --n_averages 1 --first-peak-d1 --first-peak-d2 --stopmask @brain.mgh --white_border_low 300 --white_border_hi 301"
    );
    let calls = [
        (
            nothing_found.as_str(),
            vec![
                "mean border=-nan, ",
                "[0.0 (%-nan)->0.0 (%-nan))]",
                "mean absolute distance = -nan +- -nan",
                "rms=-nan",
                "rms =  -nan/ -nan, ",
            ],
        ),
        (
            "--fit @lh.orig @brain.mgh @lh.outer 0.3 0 0 1 1 @lh.out",
            vec!["001: dt: 0.5000, sse=0.0, rms=0.000 (-nan%)"],
        ),
        (
            "mris_autodet_gwstats --o @lh.out --i @brain.mgh --wm @wm.mgh --surf @lh.orig --max_gray inf",
            vec!["white_outside_hi  = -nan;"],
        ),
    ];
    for (words, said) in calls {
        let (status, told, _) = run(dir.path(), words, Reproduce);
        assert_eq!(status, 0, "{words}");
        for said in said {
            assert!(told.contains(said), "{words}: no line says {said:?}");
        }
        let bare = told.replace("-nan", "");
        let other = bare.lines().find(|l| l.contains("nan"));
        assert_eq!(
            other, None,
            "{words}: a number that is none without its sign"
        );
    }
}
