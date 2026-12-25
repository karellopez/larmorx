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
//! its default at 3 (one answer for any count). Relay 80: the options that insert, expand, check
//! and write something more, the reports of one voxel and the stand-alone ones, on the case whose
//! structures have histograms (`renorm_inputs`) and label volumes made here; where the default
//! differs from FreeSurfer (its defects corrected), the default's values are larmorx's own (golden:
//! the same on every platform).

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
/// line before the resources used; of a stand-alone option, what follows the command line.
fn pinned_part(out: &[u8]) -> String {
    let text = String::from_utf8_lossy(out);
    let Some(a) = text.find("== Number of threads") else {
        let a = text.find("mri_ca_label -sa-").expect("the command line");
        return text[a..].split_once('\n').expect("lines").1.to_owned();
    };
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

const BOTH: &[(UpstreamDefects, usize)] =
    &[(UpstreamDefects::Reproduce, 1), (UpstreamDefects::Fix, 3)];
const REPRODUCE: &[(UpstreamDefects, usize)] = &[(UpstreamDefects::Reproduce, 2)];
/// The default, at one thread and at three: one answer.
const DEFAULT: &[(UpstreamDefects, usize)] =
    &[(UpstreamDefects::Fix, 1), (UpstreamDefects::Fix, 3)];

/// Runs `args` in a folder that `make` fills, `reproduce` at 1 thread and the default at 3, against
/// the official values.
fn check(make: impl Fn(&Path), args: &[&str], stdout: &str, files: &[(&str, &str)]) {
    check_in(BOTH, make, args, [stdout, EMPTY], files);
}

/// [`check`] in the modes and at the thread counts given, with standard error's value.
fn check_in(
    modes: &[(UpstreamDefects, usize)],
    make: impl Fn(&Path),
    args: &[&str],
    [stdout, stderr]: [&str; 2],
    files: &[(&str, &str)],
) {
    for &(mode, threads) in modes {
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
        let text = pinned_part(&out);
        let got: Vec<(&str, String)> = files
            .iter()
            .map(|&(name, _)| (name, hex(&content(&dir.path().join(name)))))
            .collect();
        assert_eq!(
            (status, hex(&err).as_str(), hex(text.as_bytes()).as_str()),
            (0, stderr, stdout),
            "{what}: {got:?}\n{}\n{text}",
            String::from_utf8_lossy(&err)
        );
        for ((name, got), (_, want)) in got.iter().zip(files) {
            assert_eq!(got, want, "{what}: {name}");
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

/// The case whose structures have histograms (`renorm_inputs`) with neighbour statistics and noise,
/// its atlas with hypointensities (`renorm_h.gca`), one as a temporal lobe's (`tl.gca`), and the
/// label volumes.
fn option_inputs(d: &Path) {
    probe::renorm_inputs(d);
    inputs::add_statistics(Some(d), "renorm.gca", "renorm_s.gca");
    inputs::add_noise(Some(d), "renorm.mgh", "renorm_s.mgh");
    inputs::rename_labels(Some(d), "renorm_s.gca", "renorm_h.gca", "10:11,13:78,51:79");
    inputs::temporal_atlas(Some(d), "renorm_s.gca", "tl.gca");
    inputs::label_volumes(Some(d));
}

#[test]
fn images_and_enlarged_ventricles_are_the_official_ones() {
    images(
        REPRODUCE,
        "7c6fe0ec048ec3846fc65a0154fcfcc1315768a91bdfdddab17d95f08fe311cf",
    );
}

/// The default's image of the hypointensities' priors is the sum over them (FS-2191), the rest FreeSurfer's.
#[test]
fn the_hypointensities_priors_are_added_up_by_default() {
    images(
        DEFAULT,
        "b06cfca27e53888b15d129c3985f30528dc6b10247c5be681d8974b9b21fb3a7",
    );
}

fn images(modes: &[(UpstreamDefects, usize)], wmsa: &str) {
    check_in(
        modes,
        option_inputs,
        &[
            "-write_probs",
            "probs",
            "-write_likelihood",
            "lik.mgz",
            "-wmsa_probs",
            "wmsa",
            "-expand",
            "-bigventricles",
            "renorm_s.mgh",
            "renorm.lta",
            "renorm_h.gca",
            "out.mgz",
        ],
        [
            "4a12a7c87a1ae0123d2a04d44e8d2573c51fce1ec20fd1dd7ccc6e73cbe27059",
            EMPTY,
        ],
        &[
            (
                "lik.mgz",
                "723380ef46bbc3666eb71b831029c4c95ae3afc8416225084e09a21f91e6665e",
            ),
            (
                "out.mgz",
                "50cce6349e0542c90caeb4f0e23cca77a48a827b7d3c336031fa16835f8c2810",
            ),
            (
                "probs.mgz",
                "b76a3dd8a1cbbb67221c2b9ec1dabf3da4870358fca5806252eb7f84b1744069",
            ),
            (
                "probs000.mgz",
                "d22d17308901659718e4a39c31f8c88de55bf62d3d10f4672accf18538bee7c0",
            ),
            ("wmsa.mgz", wmsa),
        ],
    );
}

#[test]
fn late_steps_give_the_official_labels_and_the_default_its_own() {
    let args = [
        "-e",
        "1",
        "-fcd",
        "-insert-wm-bet-putctx",
        "2",
        "-wmsa",
        "-vent-fix",
        "2",
        "50",
        "1",
        "renorm_s.mgh",
        "renorm.lta",
        "renorm_h.gca",
        "out.mgz",
    ];
    check_in(
        REPRODUCE,
        option_inputs,
        &args,
        [
            "66a81a7cb1c7cdadfb4f583a249b8117cecc220d421dfffd7b49a832a261e785",
            "a29272ee939292757a688102e16c67aa4bf5cbf40af81a3807fdfc10eeff6e6c",
        ],
        &[(
            "out.mgz",
            "df8c374de454e6d35759d7be5209e7b7ec23857230634349f82e41fde91d812e",
        )],
    );
    // FS-1427, FS-1428, FS-1431, FS-1432, FS-1435, FS-1437 corrected
    check_in(
        DEFAULT,
        option_inputs,
        &args,
        [
            "61a4c944865953fbf8b8997a3232a59fbff1bacf3e91fc87edd95cf209f65c8d",
            EMPTY,
        ],
        &[(
            "out.mgz",
            "2b26585bedbf0efebae3c66d6202007ef2b073e3a4bed824a4e2b1bbb1a54064",
        )],
    );
}

#[test]
fn inserted_labels_are_the_official_ones() {
    check(
        option_inputs,
        &[
            "-fwm",
            "holes.mgh",
            "-cblum-from-seg",
            "holes.mgh",
            "-insert-from-seg",
            "stem.mgh",
            "2",
            "16",
            "renorm_s.mgh",
            "renorm.lta",
            "renorm_s.gca",
            "out.mgz",
        ],
        "d346220552f695cefe0909601574acf2dd3e04e4bd4b4804d330949739320f38",
        &[(
            "out.mgz",
            "5e906469fbf0a392e7d1d6db6bab7c6368120bb92c832d28ddd6fef26f1f8b61",
        )],
    );
}

#[test]
fn the_reports_of_one_voxel_are_the_official_ones() {
    check(
        option_inputs,
        &[
            "-debug_voxel",
            "9",
            "12",
            "14",
            "-relabel_unlikely",
            "3",
            ".6",
            "renorm_s.mgh",
            "renorm.lta",
            "renorm_s.gca",
            "out.mgz",
        ],
        "f2480f90ac8c4cfe1420e057946118b586cdccf8faf35c1a0a8df87d9e0345f8",
        &[
            (
                "out.mgz",
                "642cce602c588d61d8140ffbc3ca3598717787784188d39eae412a7135c4e169",
            ),
            (
                "vl.mgz",
                "2cb86e9563a73433e8f07f72dd2a8fa2d445ab44262d540c412d3d15c7f1d108",
            ),
        ],
    );
}

#[test]
fn stand_alone_steps_give_the_official_labels() {
    let volumes = |d: &Path| inputs::label_volumes(Some(d));
    check(
        volumes,
        &["-sa-aqueduct", "stem.mgh", "stem_t1.mgh", "out.mgz"],
        "e549c2ae8caa05b87e3ec43e39d5d2ad626dd7c596abab21f288482c8e9c043b",
        &[(
            "out.mgz",
            "33d95c4b670cbce8faf3334872398fb7ccf6b27d245e1704e95208a0c621f64f",
        )],
    );
    check(
        volumes,
        &[
            "-sa-vent-fix",
            "-1",
            "7000",
            "1",
            "holes.mgh",
            "ones.mgh",
            "out.mgz",
        ],
        "3b448de3a8579c4a0435fe8614d7e979a044c6d01a2aa77afdd4195324a28905",
        &[(
            "out.mgz",
            "14af1988e2f889c51a5f6eb920f00d3b3d9f0a4bb08e789bab0c0b3ff4dd8fbe",
        )],
    );
}

/// FS-1440: FreeSurfer crashes; the default's labels are what FreeSurfer's own function gives with
/// the memory it lacks (`validation/probes/fs-calabel/fscalabel_tl.cpp`), then larmorx's own steps.
#[test]
fn the_temporal_lobe_step_gives_its_own_labels() {
    check_in(
        DEFAULT,
        option_inputs,
        &[
            "-tl",
            "tl.gca",
            "renorm_s.mgh",
            "renorm.lta",
            "renorm_s.gca",
            "out.mgz",
        ],
        [
            "401c2cdef97bc6ccfa59eb6703c590bceb6a4ff51040190f54b022901ad251c6",
            EMPTY,
        ],
        &[(
            "out.mgz",
            "440637ad49ee4cd347df6cd4313fd2a0b9d2b48ab90841d76339ae718495bfd0",
        )],
    );
}

/// `-bigventricles -align` with a linear transform: the ventricles' own search, bit for bit.
#[test]
#[ignore = "a minute on four threads in a release build (46,656 transforms compared in each round)"]
fn enlarged_ventricles_align_as_the_official_ones() {
    check_in(
        &[(UpstreamDefects::Reproduce, 4)],
        aligned_inputs,
        &[
            "-bigventricles",
            "-align",
            "mapren_s.mgh",
            "mapren_mid.lta",
            "mapren_s.gca",
            "out.mgz",
        ],
        [
            "e6bb861fed6ee9a7cbb8156b5af866abb25895876dfa9ee1c66c99c56e7a9aac",
            EMPTY,
        ],
        &[
            (
                "gvd.mgz",
                "06b5799613211ba53f7b9cf1d71ae01af4b9e4eb247a787f7a5b9c49b4c9ddcb",
            ),
            (
                "out.label_intensities.txt",
                "221a5513b02f5dc78257a9e68ce75f81096fe484478701075a99c3b9cd074cb7",
            ),
            (
                "out.mgz",
                "4d891a376a3826815df0ee102fe427fb99ca78124e5eeedb263ddaa146c660eb",
            ),
            (
                "vd.mgz",
                "6a0337fa69aea4bef865d14eaac4b7b0f2a08bc424383926ec5d6af90c3d46db",
            ),
        ],
    );
}

/// Volumes and values with which FreeSurfer reads memory that is not theirs: an error and its notice in
/// both modes (FS-1429, FS-1434, FS-1803).
#[test]
fn sizes_and_values_freesurfer_reads_memory_for_are_errors() {
    let calls: [(&str, &[&str]); 3] = [
        (
            "FS-1429",
            &[
                "-sa-insert-from-seg",
                "small.mgh",
                "2",
                "ones.mgh",
                "out.mgz",
            ],
        ),
        (
            "FS-1434",
            &["-sa-insert-wm-bet-putctx", "ones.mgh", "faces", "out.mgz"],
        ),
        (
            "FS-1803",
            &[
                "-r",
                "ones.mgh",
                "small.mgh",
                "small.lta",
                "small.gca",
                "out.mgz",
            ],
        ),
    ];
    for (id, args) in calls {
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let dir = tempfile::tempdir().expect("a folder");
            probe::small_inputs(dir.path());
            inputs::label_volumes(Some(dir.path()));
            let mut g = Globals::new(mode);
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
            let env = Environment::from_pairs(std::iter::empty::<(String, String)>());
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let d = Some(dir.path());
            let status = run_with(&mut g, &args, &env, d, 1, &mut out, &mut err);
            let text = String::from_utf8_lossy(&err);
            assert_eq!(status, 252, "{id} {mode:?}: {text}");
            assert!(
                g.notices.as_slice().iter().any(|n| n.defect.id == id),
                "{id} {mode:?}: {text}"
            );
            assert!(!dir.path().join("out.mgz").exists());
        }
    }
}
