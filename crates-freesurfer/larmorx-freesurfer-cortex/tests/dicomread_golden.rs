// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `dicomread`' golden cases on every platform
//! (`dicomread_golden/common.rs`),
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-cortex/dicomread.py --golden`, Linux x64) with `reproduce`,
//! and against the port's own Linux x64 value with the default.

#[path = "dicomread_golden/common.rs"]
mod common;

use common::GOLDEN;

/// Recorded by `dicomread.py --golden` from the official program on Linux x64.
const OFFICIAL_SHA256: &str = "6790ea3831372e7f184a9e5c99b390a0bb2f7fa62dd835ff2315416fc7868a80";
/// The port's default on Linux x64: the cases and `fix_cases`.
const FIX_SHA256: &str = "92feac5953c7420b538b96b16a7170e5380bdb72270b324a918744ab5c5ddec7";

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(GOLDEN.reproduce_digest(), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(GOLDEN.fix_digest(), FIX_SHA256);
}

/// Prints both values (run on Linux x64 to record them: `-- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", GOLDEN.reproduce_digest());
    println!("fix {}", GOLDEN.fix_digest());
}

/// An image with the second it was written in hidden (`TimeStamp: ` in the command line FreeSurfer keeps in the
/// file): two runs in one test may fall into two seconds (red on GitHub's macOS once, 2026-12-27).
fn undated(mut image: Vec<u8>) -> Vec<u8> {
    let key = b"TimeStamp: ";
    let mut at = 0;
    while let Some(found) = image[at..].windows(key.len()).position(|w| w == key) {
        at += found + key.len();
        while image.get(at).is_some_and(|b| *b != 0) {
            image[at] = b'X';
            at += 1;
        }
    }
    image
}

/// `--personal-details remove`: neither the person's name nor the day and time of the examination, nor what
/// else is on the one list of every program, in what the program prints and in the files it writes; the
/// images as before. What asks for more is refused.
#[test]
fn personal_details_are_removed() {
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::run::{Environment, Settings};

    let tmp = tempfile::tempdir().expect("a folder");
    let dir = tmp.path();
    (GOLDEN.inputs)(dir);
    let run = |details: &str, args: &str| {
        let env = [
            ("USER", "golden"),
            ("FREESURFER_HOME", "home"),
            ("LARMORX_PERSONAL_DETAILS", details),
        ];
        let settings = Settings {
            threads: 1,
            mode: UpstreamDefects::Fix,
            env: Environment::from_pairs(env),
            dir: Some(dir.to_path_buf()),
        };
        let args: Vec<String> = args.split(' ').map(str::to_owned).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = (GOLDEN.run)(&args, &settings, &mut out, &mut err);
        out.extend(err);
        let mut files = Vec::new();
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let made = [".txt", ".json", ".mgh"].iter().any(|e| name.ends_with(e));
            if made && !name.contains("list") {
                let bytes = std::fs::read(&path).expect("read");
                if name.ends_with(".mgh") {
                    files.push((name, undated(bytes)));
                } else {
                    out.extend(bytes);
                }
                std::fs::remove_file(path).expect("removed");
            }
        }
        (status, String::from_utf8_lossy(&out).into_owned(), files)
    };
    let details = ["Nobody", "20200102", "101112", "101113", "101114"];
    let told = |text: &str| details.iter().any(|d| text.contains(d));
    let bids = "--dcm2niix --dcm2niix-createBIDS --dcm2niix-outdir . --dcm2niix-info-dump info.txt";
    for args in [
        "--no-dcm2niix slices/a00 o.mgh",
        "--no-dcm2niix -dicomread0 slices/a00 o.mgh",
        &format!("{bids} slices/a00 o.mgh"),
        &format!("{bids} --dcm2niix-opts v=2 slices/a00 o.mgh"),
    ] {
        let (status, before, images) = run("keep", args);
        assert_eq!(
            (status, told(&before), images.len()),
            (0, true, 1),
            "{args}"
        );
        let (status, after, same) = run("remove", args);
        assert_eq!((status, told(&after)), (0, false), "{args}: {after}");
        assert!(after.contains("removed"), "{args}: {after}");
        assert!(same == images, "{args}");
    }
    let asked = format!("{bids} --dcm2niix-opts ba=n,f=%s_%n slices/a00 o.mgh");
    let (status, said, _) = run("remove", &asked);
    assert_eq!(status, 1, "{said}");
    for what in [
        "--personal-details remove",
        "%n in the images' names",
        "-ba n",
    ] {
        assert!(said.contains(what), "{said}");
    }
    assert_eq!(run("keep", &asked).0, 0);
}
