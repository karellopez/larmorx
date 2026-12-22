// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_label`'s program (track A's relay 79) against FreeSurfer 8.2.0's official `mri_ca_label`
//! on every platform: the SHA-256 of the official program's standard output (from the thread
//! count's line, masked, to the resources used), standard error and every file written, for
//! fs.gca's small case (`tests/careg/probe.rs`, `small_inputs`) as it is and with neighbour
//! statistics and noise (`tests/calabel/inputs.rs`), and for the case with structures to align
//! (`mapren_inputs`, its transform 1.1 about the middle) with recon-all's options and a snapshot
//! after every step, without the renormalization (`-read_renorm`) and, ignored by default for its
//! time, with it; recorded by `validation/probes/fs-calabel/program.py --pins` on Linux x64 from
//! the official program at one thread (2026-12-22), against the port's `reproduce` at 1 thread and
//! its default at 3 (one answer for any count).

#[path = "calabel/inputs.rs"]
mod inputs;
#[path = "../../larmorx-freesurfer-gca/tests/careg/probe.rs"]
mod probe;

use std::io::Read;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_atlas::mri_ca_label::main::run_with;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use sha2::{Digest, Sha256};

const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn hex(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// `program.py`'s `pins`: standard output from the thread count's line (its number masked) to the
/// line before the resources used.
fn pinned_part(out: &[u8]) -> String {
    let text = String::from_utf8_lossy(out);
    let a = text.find("== Number of threads").expect("the thread count");
    let b = text.find("mri_ca_label utimesec").expect("the resources");
    let (first, rest) = text[a..b].split_once('\n').expect("lines");
    assert!(first.ends_with(" == "), "{first:?}");
    format!("== Number of threads available to for OpenMP = <N> == \n{rest}")
}

/// A file's bytes as `program.py`'s `pins` takes them: a compressed volume's header (its first 284
/// bytes) and voxels.
fn content(p: &Path) -> Vec<u8> {
    let b = std::fs::read(p).expect("a file");
    if p.extension().is_none_or(|e| e != "mgz") {
        return b;
    }
    let mut v = Vec::new();
    flate2::read::MultiGzDecoder::new(&b[..])
        .read_to_end(&mut v)
        .expect("a compressed volume");
    let i = |k: usize| i32::from_be_bytes(v[k..k + 4].try_into().expect("4 bytes")) as usize;
    let size = match i(20) {
        0 => 1,
        4 => 2,
        _ => 4,
    };
    v.truncate(284 + i(4) * i(8) * i(12) * i(16) * size);
    v
}

/// Runs `args` in a folder that `make` fills, `reproduce` at 1 thread and the default at 3, against
/// the official values.
fn check(make: impl Fn(&Path), args: &[&str], stdout: &str, files: &[(&str, &str)]) {
    for (mode, threads) in [(UpstreamDefects::Reproduce, 1), (UpstreamDefects::Fix, 3)] {
        let dir = tempfile::tempdir().expect("a folder");
        make(dir.path());
        // the atlases have no colour table: the program reads the default one (not pinned)
        std::fs::write(
            dir.path().join("FreeSurferColorLUT.txt"),
            "0 Unknown 0 0 0 0\n2 Left-Cerebral-White-Matter 245 245 245 0\n",
        )
        .expect("written");
        let env = Environment::from_pairs([(
            "FREESURFER_HOME".to_owned(),
            dir.path().to_string_lossy().into_owned(),
        )]);
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let status = run_with(
            &mut g,
            &args,
            &env,
            Some(dir.path()),
            threads,
            &mut out,
            &mut err,
        );
        let what = format!("{mode:?}, {threads} threads");
        assert_eq!(
            (status, hex(&err).as_str()),
            (0, EMPTY),
            "{what}: {}",
            String::from_utf8_lossy(&err)
        );
        let text = pinned_part(&out);
        assert_eq!(hex(text.as_bytes()), stdout, "{what}: {text}");
        for (name, sha) in files {
            assert_eq!(
                &hex(&content(&dir.path().join(name))),
                sha,
                "{what}: {name}"
            );
        }
    }
}

#[test]
fn small_case_gives_the_official_labels() {
    check(
        probe::small_inputs,
        &["small.mgh", "small.lta", "small.gca", "out.mgz"],
        "45d7615c08068da75138a68ac05e9d0f2ecdcdbf115d9b5cf11765294d65c802",
        &[(
            "out.mgz",
            "4b0daaad62bfa4d849988f2cd47b90e00bac7cf676c3934fde54e97185c9a1d2",
        )],
    );
}

#[test]
fn neighbour_statistics_give_the_official_labels() {
    check(
        |d| {
            probe::small_inputs(d);
            inputs::add_statistics(Some(d), "small.gca", "small_s.gca");
            inputs::add_noise(Some(d), "small.mgh", "small_s.mgh");
        },
        &["small_s.mgh", "small.lta", "small_s.gca", "out.mgz"],
        "e00a05e84c50bcbf4814ecd719fd861ef8e111e8bb242c140082f315e9e4f89d",
        &[(
            "out.mgz",
            "d6ac755e509c98dbf2a08e01adf2bf70e612f5752583c7e8ffa8346727b6f8b5",
        )],
    );
}

/// The case with structures to align (`mapren_inputs`) with neighbour statistics and noise, and its
/// transform 1.1 about the volume's middle (`mapren_mid.lta`, fs-careg's `program.py`).
fn aligned_inputs(d: &Path) {
    probe::mapren_inputs(d);
    inputs::add_statistics(Some(d), "mapren.gca", "mapren_s.gca");
    inputs::add_noise(Some(d), "mapren.mgh", "mapren_s.mgh");
    let lta = std::fs::read_to_string(d.join("mapren.lta")).expect("the transform");
    let old = "1.0 0.01 0.0 0.4\n-0.01 1.0 0.02 -0.3\n0.0 -0.02 1.0 0.2\n";
    assert!(lta.contains(old));
    let mid = "1.1 0.0 0.0 -1.6\n0.0 1.1 0.0 -1.6\n0.0 0.0 1.1 -1.6\n";
    std::fs::write(d.join("mapren_mid.lta"), lta.replace(old, mid)).expect("written");
}

#[test]
fn recon_all_options_without_the_renormalization_give_the_official_labels_at_every_step() {
    const FIRST: &str = "e7a999d5886d18998ae73c2f81c6c67b10545f4b6e06e0facb4cd661c362e10c";
    const AFTER: &str = "dc64495c66cd2335e6999f669afe84a90c0e2aa33b793bcfced8c00acdc91a73";
    check(
        aligned_inputs,
        &[
            "-w",
            "2",
            "snap",
            "-read_renorm",
            "mapren_s.gca",
            "-relabel_unlikely",
            "5",
            ".3",
            "-prior",
            "0.5",
            "-align",
            "mapren_s.mgh",
            "mapren_mid.lta",
            "mapren_s.gca",
            "out.mgz",
        ],
        "0d3f8b08f335e685bf89b2afb3a891f1baacdda7194f0b24d8a8ed6694dc1674",
        &[
            (
                "out.mgz",
                "51c0b3be910a9940b0dad990540ed56105e37e6e91162bdaada9bbb07c193ed6",
            ),
            (
                "snap_pre.mgz",
                "a51f982edca4c97c214aa18e0e98099737e9687de264c24c2e87cf0bccb8571e",
            ),
            ("snap_cortex.mgz", FIRST),
            ("snap000.mgz", FIRST),
            ("snap001.mgz", AFTER),
            ("snap_iter1.mgz", AFTER),
            ("snap_un.w2.mgz", AFTER),
            ("snap_un.w1.mgz", AFTER),
            ("snap_post.mgz", AFTER),
        ],
    );
}

#[test]
#[ignore = "half a minute a run in a debug build (the structures' alignment, which mri_ca_register's tests cover)"]
fn recon_all_options_give_the_official_labels_at_every_step() {
    const FIRST: &str = "a51f982edca4c97c214aa18e0e98099737e9687de264c24c2e87cf0bccb8571e";
    const AFTER: &str = "cd8ce1169a2bfd525f5aa0cb25148a44b122f04f3cb230d90d5f3f7c9351101e";
    check(
        aligned_inputs,
        &[
            "-w",
            "2",
            "snap",
            "-relabel_unlikely",
            "9",
            ".3",
            "-prior",
            "0.5",
            "-align",
            "mapren_s.mgh",
            "mapren_mid.lta",
            "mapren_s.gca",
            "out.mgz",
        ],
        "3939cfc7396431b3b0b72629344f8bbc1ca5982159afe5a4cb28e639fc6cc3e1",
        &[
            (
                "out.label_intensities.txt",
                "221a5513b02f5dc78257a9e68ce75f81096fe484478701075a99c3b9cd074cb7",
            ),
            (
                "out.mgz",
                "a673ecd06746fa950eb24232dba08434b6b1f3ddb9d0362ef05d7ca5ed77e349",
            ),
            ("snap_pre.mgz", FIRST),
            ("snap_cortex.mgz", FIRST),
            ("snap000.mgz", FIRST),
            ("snap001.mgz", AFTER),
            ("snap_iter1.mgz", AFTER),
            ("snap_un.w4.mgz", AFTER),
            ("snap_un.w1.mgz", AFTER),
            ("snap_post.mgz", AFTER),
        ],
    );
}
