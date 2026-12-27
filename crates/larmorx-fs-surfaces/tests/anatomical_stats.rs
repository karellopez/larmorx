// SPDX-License-Identifier: Apache-2.0
//! `mris_anatomical_stats` on a small subject made by whole numbers: the exit status, both streams and every file of each call, one answer for every
//! number of threads and every platform. The same kinds of calls are compared with FreeSurfer's program in the parity suite
//! (`freesurfer-anatomical-stats`).

use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

mod register_parts;
use register_parts::{Text, octahedron, out, regions, wave, write_surface, write_values};

const N: i32 = 6;

/// A volume of one frame of bytes, uncompressed though its name says so.
fn volume(path: &Path, of: impl Fn(i32, i32, i32) -> u8) {
    const SIZE: [i32; 3] = [9, 10, 11];
    let mut b = Vec::new();
    for n in [1, SIZE[0], SIZE[1], SIZE[2], 1, 0, 0] {
        b.extend(i32::to_be_bytes(n));
    }
    b.resize(284, 0);
    for z in 0..SIZE[2] {
        for y in 0..SIZE[1] {
            b.extend((0..SIZE[0]).map(|x| of(x, y, z)));
        }
    }
    std::fs::write(path, b).expect("a volume");
}

/// The subject `s`, and `new` without the brain's volumes in its cache.
fn subjects(dir: &Path) {
    let (at, faces) = octahedron(N);
    let of = |f: &dyn Fn([i32; 3]) -> [f32; 3]| at.iter().map(|&p| f(p)).collect::<Vec<_>>();
    let folds = |p: [i32; 3]| wave(p[0] * 2 + p[1] * 3 - p[2], 2 * N);
    for subject in ["s", "new"] {
        let at_ = |f: &str| dir.join(subject).join(f);
        for d in ["surf", "label", "stats", "mri/transforms"] {
            std::fs::create_dir_all(at_(d)).expect("a folder");
        }
        for (k, side) in ["lh", "rh"].into_iter().enumerate() {
            for (name, by) in [("white", 1.0), ("pial", 1.25)] {
                let r = 20.0 + k as f32;
                let these = of(&|p| out(p, by * (r + 4.0 * folds(p)), 0.25));
                write_surface(&at_(&format!("surf/{side}.{name}")), &these, &faces);
            }
            let thick: Vec<f32> = at.iter().map(|&p| 2.5 + wave(p[0] - p[1], 7)).collect();
            write_values(&at_(&format!("surf/{side}.thickness")), &thick, faces.len());
        }
        regions(&at_("label"), N);
        for side in ["lh", "rh"] {
            for (from, to) in [("wall.annot", "wall.annot"), ("top.label", "cortex.label")] {
                let to = at_("label").join(format!("{side}.{to}"));
                std::fs::copy(at_("label").join(from), to).expect("a copy");
            }
        }
        std::fs::write(
            at_("mri/transforms/talairach.xfm"),
            "MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n 1.25 0 0 1\n 0 1.125 0 -2\n 0 0 1.25 3;\n",
        )
        .expect("the transform");
    }
    const KINDS: [u8; 20] = [
        0, 2, 3, 41, 42, 77, 4, 43, 10, 49, 11, 17, 53, 14, 24, 7, 8, 47, 251, 16,
    ];
    let mri = |f: &str| dir.join("new/mri").join(f);
    volume(&mri("aseg.presurf.mgz"), |x, y, z| {
        KINDS[((x * 7 + y * 3 + z * 11) % 20) as usize]
    });
    volume(&mri("ribbon.mgz"), |x, y, z| {
        [0, 2, 3, 41, 42][((x + y * 2 + z * 3) % 5) as usize]
    });
    volume(&mri("brainmask.mgz"), |x, y, _| ((x + y) % 3) as u8);
    let names = "BrainSegVol BrainSegVolNotVent SupraTentorialVol SupraTentorialVolNotVent SubCortGrayVol lhCortexVol rhCortexVol CortexVol TotalGrayVol lhCerebralWhiteMatterVol rhCerebralWhiteMatterVol CerebralWhiteMatterVol MaskVol SupraTentorialVolNotVentVox BrainSegVolNotVentSurf VentricleChoroidVol";
    let lines: String = names
        .split(' ')
        .enumerate()
        .map(|(k, n)| {
            let short = match n {
                "VentricleChoroidVol" => n.to_owned(),
                _ => n.replacen("Vol", "", 1),
            };
            format!(
                "# Measure {short}, {n}, a volume, {}.5, mm^3\n",
                1000 * (k + 1)
            )
        })
        .collect();
    std::fs::write(dir.join("s/stats/brainvol.stats"), lines).expect("the cache");
}

/// The options and names (`@`: the folder), the mode, the exit status, the hash of everything said and left.
const CASES: &[(&str, UpstreamDefects, i32, &str)] = &[
    (
        "-no-th3 -mgz -cortex @s/label/lh.cortex.label -f @t.txt -b -a @s/label/lh.wall.annot -c @c.txt s lh white",
        Fix,
        0,
        "b604269cdbcc8a8e29f29e16b4a8239ec07dd81983858d97e5baf0bc4530d18f",
    ),
    (
        "-f @t.txt -b -a wall -nsmooth 3 s lh pial",
        Fix,
        0,
        "f9e06629ab0abc7e023ea545c8422f1d5ff543b5be45e7a11d8ba557b99efd63",
    ),
    (
        "-noglobal -f @t.txt -i 2 3 s rh",
        Fix,
        0,
        "a475009c65bcf337ad6505074815335521770d0e369af188145b37dad624d2cc",
    ),
    (
        "-l @s/label/top.label -log @l.txt -crosscheck -f @t.txt s lh",
        Fix,
        1,
        "ece5749870f72a1acc41bbaea078debaa9b4d165688a6ede879b58f550c02cc7",
    ),
    (
        "-b -a @s/label/lh.wall.annot -log @l.txt -noheader s lh",
        Fix,
        0,
        "2dbb851b5f9e8fe1eff302b2b0997b111fb022fa5f3d7676d8171dd11453c4ee",
    ),
    (
        "-b -a @s/label/lh.wall.annot -log @l.txt -f @t.txt s lh",
        Reproduce,
        134,
        "f02fbd7816c2af32a13c0546190002632fc7fd73219bc2ec7d449b01ed092e38",
    ),
    (
        "-b -f @t.txt new lh",
        Fix,
        0,
        "50726835dbee57ba6444687a6973856e87923ef86c09ca09eccb6dfd925e40b7",
    ),
    (
        "-b -f @t.txt new rh",
        Reproduce,
        0,
        "fc0885526f0c16607871c27769aa4df9f1c1cac99c08b56b103fcbb3f3045c28",
    ),
    (
        "-a @s/label/bare.annot s lh",
        Fix,
        251,
        "0ec2c3642d93e58a8fe7dd40fd9d5ea5bf14457bc9f587c9b002608d66205339",
    ),
    (
        "-t none -b s lh",
        Fix,
        255,
        "c81363fec2bb6d1b15f171eaf2f47efacd23a8de048c7194a4dc14357e875360",
    ),
    (
        "-t none -b s lh",
        Reproduce,
        0,
        "5bb46bbdfca97937582e96fd818186f7c6a6a04fa78a9eb7f4a372e392a87e65",
    ),
    (
        "-b -a @s/label/lh.wall.annot -c @none/c.txt s lh",
        Fix,
        1,
        "c5b51e2492b068fb28491436387dff6f3bd30b9105866c7f3ba78b6b0ede1304",
    ),
    (
        "-nsmooth",
        Fix,
        1,
        "fc26f6ad6b777c62711c690ffa41187face7695bc69da77166aa3841cc547739",
    ),
    (
        "-nsmooth",
        Reproduce,
        139,
        "565d240f5343e625ae579a4d45a770f1f02c6368b5ed4d06da4fbe6f47c28866",
    ),
    (
        "s lh none",
        Fix,
        255,
        "ad5ce097f732ded517104cfe312ae2451db67ee81e751f2c0af0c77acbaa90c6",
    ),
];

/// A text without the times, the machine and the folder.
fn steady(t: &str, dir: &Path) -> String {
    let own = [
        "Time ",
        "exec_time_sec",
        "larmorx: ",
        "# CreationTime",
        "# sysname",
        "# hostname",
        "# machine",
        "# user",
        "# AnnotationFileTimeStamp",
    ];
    let lines = t.split_inclusive('\n');
    let kept: String = lines
        .filter(|l| !own.iter().any(|o| l.starts_with(o)))
        .collect();
    // (the folder's separator is the platform's)
    kept.replace(dir.to_str().expect("a name"), "<dir>")
        .replace('\\', "/")
}

fn run(dir: &Path, words: &str, mode: UpstreamDefects, threads: usize) -> (i32, String) {
    let place = dir.to_str().expect("a name");
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.replace('@', &format!("{place}/")).into_bytes())
        .collect();
    let threads = threads.to_string();
    let env = Environment::from_pairs([("OMP_NUM_THREADS", &threads[..]), ("SUBJECTS_DIR", place)]);
    let (o, e) = (Text::default(), Text::default());
    let [a, b] = [&o, &e].map(|t| Box::new(t.clone()));
    let status = larmorx_fs_surfaces::run("mris_anatomical_stats", &args, env, mode, a, b);
    let mut h = Sha256::new();
    for t in [&o, &e] {
        let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
        h.update(steady(&t, dir));
        h.update(b"|");
    }
    for f in ["t.txt", "c.txt", "l.txt", "new/stats/brainvol.stats"] {
        if let Ok(b) = std::fs::read(dir.join(f)) {
            h.update(f);
            h.update(steady(&String::from_utf8_lossy(&b), dir));
            std::fs::remove_file(dir.join(f)).expect("removed");
        }
    }
    let h = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    (status.expect("the program"), h)
}

#[test]
fn golden() {
    let dir = tempfile::tempdir().expect("a folder");
    subjects(dir.path());
    let mut wrong = Vec::new();
    let widest = wide::width();
    for &(words, mode, status, hash) in CASES {
        let first = run(dir.path(), words, mode, 1);
        for width in wide::widths() {
            wide::limit(width);
            assert_eq!(first, run(dir.path(), words, mode, 3), "{words}, {width:?}");
        }
        wide::limit(widest);
        if (first.0, &first.1[..]) != (status, hash) {
            wrong.push(format!("{words} {mode:?}: {}, {}", first.0, first.1));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
