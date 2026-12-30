// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_register`'s program (track A's relay 68) against FreeSurfer 8.2.0's official
//! `mri_ca_register` on every platform: the SHA-256 of the official program's standard output (its
//! times, peak memory and thread count masked: [`masked`]), standard error and written morph for
//! the fs-careg probe's small synthetic case (fs.gca's `tests/careg/probe.rs`,
//! `probe::small_inputs`) with recon-all's options but `-align-after`, and for the renormalization
//! case (`probe::renorm_inputs`, relay 69) with `-align-after` and a short schedule (its structures'
//! fits, the label intensities' file), recorded by `validation/probes/fs-careg/program.py --pins`
//! on Linux x64 from the official program at one thread (2026-12-14), against the port's in both
//! modes at 1, 2 and 5 threads (one answer for any count); since relay 71 also the two-input
//! renormalization case (`probe::renorm2_inputs`; FS-279 and FS-1346) and the small case with an
//! unsigned 16-bit image (FS-1486).

#[path = "../../larmorx-freesurfer-gca/tests/careg/probe.rs"]
mod probe;

use larmorx_core::defects::{FS_2460, FS_2465, UpstreamDefects};
use larmorx_freesurfer_atlas::mri_ca_register::main::run_with;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_gca::gcam::gcam_read;
use larmorx_freesurfer_gca::gcam_write::gcam_write;
use sha2::{Digest, Sha256};

/// The command line (`program.py`'s case `default`).
const ARGS: &[&str] = &[
    "-nobigventricles",
    "-T",
    "small.lta",
    "small.mgh",
    "small.gca",
    "out.m3z",
];

const OFFICIAL_STDOUT_SHA256: &str =
    "af4b41aa739e2ed1d14a65c90b8f03262c322cb45bb4f147cd2d7fc335d9331b";
const OFFICIAL_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const OFFICIAL_M3Z_SHA256: &str =
    "41ae5f650c16a5f64fdda2bd419015fcf9096f2a30f59f9036aba01a6c8fc262";

/// `program.py`'s `pin_mask`: each line that prints a time, the peak memory or the thread count
/// cut where the number starts (`#GCAMreg# ... tsec `, `GCAMregister done in `, `... tmin = `,
/// `mri_ca_register took `, `#VMPC# `, `FSRUNTIME@ `, `== Number of threads available to `,
/// `GCAmapRenormalizeWithAlignment() took `).
fn masked(b: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(b);
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let cut = if line.starts_with("#GCAMreg# ") {
            line.rfind(" tsec ").map(|k| k + 6)
        } else if let Some(k) = line.find(" tmin = ") {
            Some(k + 8)
        } else if let Some(k) = line.find(" interval took ") {
            Some(k + 15)
        } else {
            [
                "GCAMregister done in ",
                "mri_ca_register took ",
                "#VMPC# ",
                "FSRUNTIME@ ",
                "== Number of threads available to ",
                "GCAmapRenormalizeWithAlignment() took ",
            ]
            .iter()
            .find(|p| line.starts_with(**p))
            .map(|p| p.len())
        };
        match cut {
            Some(k) => {
                out.push_str(&line[..k]);
                out.push_str("<>\n");
            }
            None => out.push_str(line),
        }
    }
    out.into_bytes()
}

fn hex(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

#[test]
fn small_case_gives_the_official_outputs_at_any_thread_count() {
    let dir = tempfile::tempdir().unwrap();
    probe::small_inputs(dir.path());
    let args: Vec<String> = ARGS.iter().map(|s| s.to_string()).collect();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 2, 5] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = run_with(
                &mut g,
                &args,
                &env,
                Some(dir.path()),
                threads,
                &mut out,
                &mut err,
            );
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert_eq!(
                hex(&masked(&out)),
                OFFICIAL_STDOUT_SHA256,
                "{what}: standard output (times masked)"
            );
            assert_eq!(hex(&err), OFFICIAL_STDERR_SHA256, "{what}: standard error");
            let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
            assert_eq!(hex(&m3z), OFFICIAL_M3Z_SHA256, "{what}: the morph");
        }
    }
}

/// The renormalization case's command line (`program.py`'s `RENORM["align-short"]`).
const RENORM_ARGS: &[&str] = &[
    "-align-after",
    "-levels",
    "1",
    "-n",
    "1",
    "-T",
    "renorm.lta",
    "renorm.mgh",
    "renorm.gca",
    "out.m3z",
];

const RENORM_STDOUT_SHA256: &str =
    "92e76a90e04daffccda624657dbfb1fe0ce97b55f091607865b84957d838de90";
const RENORM_STDERR_SHA256: &str =
    "3023d7357343160f1e1ae6aa4e63b8f7144e752a70c8e94ee718f9e88e6796e2";
const RENORM_M3Z_SHA256: &str = "2ba2b29f1989030544a10837fd763caeffb36aa7e254618db506df94b64bdd01";
const RENORM_INTENSITIES_SHA256: &str =
    "833a9d8ce032d3f2a56cffb483b6d2ba564939fec898a80bae1a9781b83e4de0";

#[test]
fn renormalization_case_gives_the_official_outputs_at_any_thread_count() {
    let dir = tempfile::tempdir().unwrap();
    probe::renorm_inputs(dir.path());
    let args: Vec<String> = RENORM_ARGS.iter().map(|s| s.to_string()).collect();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 2, 5] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = run_with(
                &mut g,
                &args,
                &env,
                Some(dir.path()),
                threads,
                &mut out,
                &mut err,
            );
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert_eq!(
                hex(&masked(&out)),
                RENORM_STDOUT_SHA256,
                "{what}: standard output (times masked)"
            );
            assert_eq!(hex(&err), RENORM_STDERR_SHA256, "{what}: standard error");
            let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
            assert_eq!(hex(&m3z), RENORM_M3Z_SHA256, "{what}: the morph");
            let t = std::fs::read(dir.path().join("out.label_intensities.txt")).unwrap();
            assert_eq!(
                hex(&t),
                RENORM_INTENSITIES_SHA256,
                "{what}: the label intensities"
            );
        }
    }
}

/// The two-input renormalization case (`probe::renorm2_inputs`, relay 71: the likelihood energy
/// and term of several inputs): `program.py`'s `RENORM2["short"]` and `RENORM2["align-short"]`.
const RENORM2_SHORT_ARGS: &[&str] = &[
    "-levels",
    "1",
    "-n",
    "1",
    "-T",
    "renorm2.lta",
    "renorm2a.mgh",
    "renorm2b.mgh",
    "renorm2.gca",
    "out.m3z",
];

const RENORM2_SHORT_STDOUT_SHA256: &str =
    "0a83a4eb4a5e6304acad3ccdd18802d6e866c6fef94d96bf332635d04e2e8051";
const RENORM2_SHORT_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const RENORM2_SHORT_M3Z_SHA256: &str =
    "ef836bd862d350dfcff9e52e7ef74e684e22f895fd902199cd79e59cf3eccbdd";
const RENORM2_ALIGN_STDOUT_SHA256: &str =
    "0777d41e9248b30b9e802b25edff2324cb7349c24cc47f2755b5bf4bbed373d8";
const RENORM2_ALIGN_STDERR_SHA256: &str =
    "3023d7357343160f1e1ae6aa4e63b8f7144e752a70c8e94ee718f9e88e6796e2";
const RENORM2_ALIGN_M3Z_SHA256: &str =
    "a5c4f8b7b61d4861609706af44e867e53b5cd9b6fee929dbb7b8858f27be5b4e";
const RENORM2_ALIGN_INTENSITIES_SHA256: &str =
    "783a55f4b7d787e7e56262bc12726b2ca37fcbbf634a9a82fd53af30fb6c769c";

/// Two inputs: the short schedule gives the official outputs in both modes at 1 and 3 threads
/// (FreeSurfer's own result on several threads varies from run to run: FS-1346's notice); with
/// `-align-after`, `reproduce` gives the official outputs (the second input fitted against the
/// first input's means, FS-279) and the default fits each input against its own means (other
/// label intensities and lines, the same morph with this short schedule; FS-279's notice).
#[test]
fn two_input_case_gives_the_official_outputs_at_any_thread_count() {
    use larmorx_core::defects::{FS_279, FS_1346};
    let dir = tempfile::tempdir().unwrap();
    probe::renorm2_inputs(dir.path());
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let mut align = RENORM2_SHORT_ARGS.to_vec();
    align.insert(0, "-align-after");
    for (args, align) in [(RENORM2_SHORT_ARGS.to_vec(), false), (align, true)] {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            for threads in [1, 3] {
                let mut g = Globals::new(mode);
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let status = run_with(
                    &mut g,
                    &args,
                    &env,
                    Some(dir.path()),
                    threads,
                    &mut out,
                    &mut err,
                );
                let what = format!("align {align}, {mode:?} at {threads} threads");
                assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
                assert_eq!(g.notices.contains(&FS_1346), threads > 1, "{what}");
                let m3z = hex(&std::fs::read(dir.path().join("out.m3z")).unwrap());
                let stdout = hex(&masked(&out));
                if !align {
                    assert_eq!(
                        stdout, RENORM2_SHORT_STDOUT_SHA256,
                        "{what}: standard output"
                    );
                    assert_eq!(
                        hex(&err),
                        RENORM2_SHORT_STDERR_SHA256,
                        "{what}: standard error"
                    );
                    assert_eq!(m3z, RENORM2_SHORT_M3Z_SHA256, "{what}: the morph");
                    continue;
                }
                assert!(g.notices.contains(&FS_279), "{what}");
                assert_eq!(
                    hex(&err),
                    RENORM2_ALIGN_STDERR_SHA256,
                    "{what}: standard error"
                );
                let t = hex(&std::fs::read(dir.path().join("out.label_intensities.txt")).unwrap());
                let official = [
                    RENORM2_ALIGN_STDOUT_SHA256,
                    RENORM2_ALIGN_M3Z_SHA256,
                    RENORM2_ALIGN_INTENSITIES_SHA256,
                ];
                if mode == UpstreamDefects::Reproduce {
                    assert_eq!([stdout.as_str(), &m3z, &t], official, "{what}");
                } else {
                    // (the short schedule's morph is the official one: the renormalised means
                    // change the label intensities and the lines printed)
                    assert!(
                        stdout != official[0] && m3z == official[1] && t != official[2],
                        "{what}: each input against its own means"
                    );
                }
            }
        }
    }
}

/// The small case with its image as unsigned 16-bit voxels and `-B 1` (`program.py`'s
/// `SMALL16["blur"]`, relay 71, FS-1486).
const SMALL16_ARGS: &[&str] = &[
    "-B",
    "1",
    "-levels",
    "1",
    "-n",
    "1",
    "-T",
    "small.lta",
    "small16.mgh",
    "small.gca",
    "out.m3z",
];

const SMALL16_STDOUT_SHA256: &str =
    "ff9182d9b6241cc3b7f679793a1695072913d8bc20542e9a0401c6c27dcf7a9d";
const SMALL16_STDERR_SHA256: &str =
    "b783c943776b9c027afc5a4ba4bbf152db4cccdf9baeb74ce2bb48decc000112";
const SMALL16_M3Z_SHA256: &str = "afa968e85c6b4c42a3dd1a9d1d55cf0fc3f766291c45e1dee5c7b02df9f1c020";

/// An unsigned 16-bit input: `reproduce` gives the official outputs (FreeSurfer's blur refuses
/// the type: three errors per blur, the input unblurred) at 1 and 3 threads; the default blurs it
/// (another morph, FS-1486's notice).
#[test]
fn unsigned_16_bit_input_is_blurred_by_default() {
    use larmorx_core::defects::FS_1486;
    let dir = tempfile::tempdir().unwrap();
    probe::small_inputs(dir.path());
    // small16.mgh: small.mgh's header with the type 10 and each byte voxel as a big-endian u16
    let b = std::fs::read(dir.path().join("small.mgh")).unwrap();
    let mut m = b[..284].to_vec();
    m[20..24].copy_from_slice(&10i32.to_be_bytes());
    for &v in &b[284..] {
        m.extend_from_slice(&u16::from(v).to_be_bytes());
    }
    std::fs::write(dir.path().join("small16.mgh"), m).unwrap();
    let args: Vec<String> = SMALL16_ARGS.iter().map(|s| s.to_string()).collect();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 3] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = run_with(
                &mut g,
                &args,
                &env,
                Some(dir.path()),
                threads,
                &mut out,
                &mut err,
            );
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert!(g.notices.contains(&FS_1486), "{what}");
            let m3z = hex(&std::fs::read(dir.path().join("out.m3z")).unwrap());
            if mode == UpstreamDefects::Reproduce {
                assert_eq!(hex(&masked(&out)), SMALL16_STDOUT_SHA256, "{what}");
                assert_eq!(hex(&err), SMALL16_STDERR_SHA256, "{what}");
                assert_eq!(m3z, SMALL16_M3Z_SHA256, "{what}");
            } else {
                assert_ne!(m3z, SMALL16_M3Z_SHA256, "{what}: the input blurred");
                assert!(!String::from_utf8_lossy(&err).contains("unsupported dst pixel format"));
            }
        }
    }
}

/// The small case with the atlas smoothed (`program.py`'s `SMALL["gsmooth"]`, relay 72:
/// `GCAsmooth`).
const GSMOOTH_ARGS: &[&str] = &[
    "-gsmooth",
    "2",
    "-levels",
    "1",
    "-n",
    "1",
    "-T",
    "small.lta",
    "small.mgh",
    "small.gca",
    "out.m3z",
];
const GSMOOTH_STDOUT_SHA256: &str =
    "b42f90879819fad0f5ea1c5ebadac368d14217117a97d84b184ba34220050119";
const GSMOOTH_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const GSMOOTH_M3Z_SHA256: &str = "931cdc98af5f364a373fc4b7f11c574471760999b04fcfa6a518d3f0e9d59801";

/// `-gsmooth`: the official outputs in both modes at 1 and 3 threads.
#[test]
fn smoothed_atlas_gives_the_official_outputs() {
    let dir = tempfile::tempdir().unwrap();
    probe::small_inputs(dir.path());
    let args: Vec<String> = GSMOOTH_ARGS.iter().map(|s| s.to_string()).collect();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 3] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = run_with(
                &mut g,
                &args,
                &env,
                Some(dir.path()),
                threads,
                &mut out,
                &mut err,
            );
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert_eq!(hex(&masked(&out)), GSMOOTH_STDOUT_SHA256, "{what}");
            assert_eq!(hex(&err), GSMOOTH_STDERR_SHA256, "{what}");
            let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
            assert_eq!(hex(&m3z), GSMOOTH_M3Z_SHA256, "{what}");
        }
    }
}

/// The energies and terms an option weighs (`program.py`'s `SMALL["terms-node"]`, relay 84: fs.gca's
/// `gcam_option_terms`), all four at once, with the lines of one node.
const TERMS_ARGS: &[&str] = &[
    "-dist",
    "0.3",
    "-area",
    "0.2",
    "-map",
    "0.1",
    "-likelihood",
    "0.05",
    "-debug_node",
    "5",
    "5",
    "5",
    "-levels",
    "1",
    "-n",
    "1",
    "-T",
    "small.lta",
    "small.mgh",
    "small.gca",
    "out.m3z",
];
const TERMS_STDOUT_SHA256: &str =
    "3b84c609f4bf3af7da14555227cec3a2c62ead6119d9b70690a09e2c61b3c44a";
const TERMS_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const TERMS_M3Z_SHA256: &str = "bcbbfff2ffefdaa3c4d120fd280dff0438204f5a27224b271af9ff2bf5ed91bc";

/// `-dist`, `-area`, `-map`, `-likelihood`: the official outputs in both modes at 1 and 3 threads.
#[test]
fn the_terms_of_the_options_give_the_official_outputs() {
    let dir = tempfile::tempdir().unwrap();
    probe::small_inputs(dir.path());
    let args: Vec<String> = TERMS_ARGS.iter().map(|s| s.to_string()).collect();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    for (mode, threads) in [(UpstreamDefects::Reproduce, 1), (UpstreamDefects::Fix, 3)] {
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(
            &mut g,
            &args,
            &env,
            Some(dir.path()),
            threads,
            &mut out,
            &mut err,
        );
        let what = format!("{mode:?} at {threads} threads");
        assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
        assert_eq!(hex(&masked(&out)), TERMS_STDOUT_SHA256, "{what}");
        assert_eq!(hex(&err), TERMS_STDERR_SHA256, "{what}");
        let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
        assert_eq!(hex(&m3z), TERMS_M3Z_SHA256, "{what}");
    }
}

/// `-renorm_map` (relay 73): `program.py`'s `MAPREN["map2"]` (`probe::mapren_inputs`' `mapren2.*`:
/// the label loop ended by label 251, scales kept from the highest peak, a second peak, an
/// excessive scale rejected, the order of the means repaired) and `RENORM["map"]` (no label above
/// 100: FreeSurfer's loop runs off its arrays and the program crashes, FS-1352).
const MAPREN2_ARGS: &[&str] = &[
    "-renorm_map",
    "-levels",
    "1",
    "-n",
    "1",
    "-T",
    "mapren2.lta",
    "mapren2.mgh",
    "mapren2.gca",
    "out.m3z",
];
const MAPREN2_STDOUT_SHA256: &str =
    "02492b74656e941a6f7bd9f2db7c6fbd96cd9077557a5a683d3dffd6a38de402";
const MAPREN2_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const MAPREN2_M3Z_SHA256: &str = "418bd71864641d05bd1dfdddf341ffdf44fe509a12e54bcf3b03396c45d8562d";
const RENORM_MAP_ARGS: &[&str] = &[
    "-renorm_map",
    "-levels",
    "1",
    "-n",
    "1",
    "-T",
    "renorm.lta",
    "renorm.mgh",
    "renorm.gca",
    "out.m3z",
];
const RENORM_MAP_STDOUT_SHA256: &str =
    "93792ab9285955e77a52937f607cd1d63ba7e1b7beaecab3d4bcd5ff96d56679";
const RENORM_MAP_STDERR_SHA256: &str =
    "49b0f6aa63c2400a0596f2583b6e68dd5e3bba1bc25f575bafe5e01c35cd086e";

/// `-renorm_map`: the official outputs in both modes at 1 and 3 threads; without a label above
/// 100, `reproduce` gives FreeSurfer's crash (status 139, standard output cut as stdio's buffer
/// cuts it) and the default runs to the end with FS-1352's notice.
#[test]
fn renorm_map_gives_the_official_outputs() {
    let dir = tempfile::tempdir().unwrap();
    probe::mapren_inputs(dir.path());
    probe::renorm_inputs(dir.path());
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let args: Vec<String> = MAPREN2_ARGS.iter().map(|s| s.to_string()).collect();
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 3] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = run_with(
                &mut g,
                &args,
                &env,
                Some(dir.path()),
                threads,
                &mut out,
                &mut err,
            );
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert_eq!(hex(&masked(&out)), MAPREN2_STDOUT_SHA256, "{what}");
            assert_eq!(hex(&err), MAPREN2_STDERR_SHA256, "{what}");
            let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
            assert_eq!(hex(&m3z), MAPREN2_M3Z_SHA256, "{what}");
        }
    }
    let args: Vec<String> = RENORM_MAP_ARGS.iter().map(|s| s.to_string()).collect();
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(&mut g, &args, &env, Some(dir.path()), 2, &mut out, &mut err);
        let mut notes = Vec::new();
        g.notices.print(&mut notes);
        let notes = String::from_utf8_lossy(&notes).to_string();
        assert!(notes.contains("FS-1352"), "{mode:?}: {notes}");
        if matches!(mode, UpstreamDefects::Reproduce) {
            assert_eq!(status, 139, "the crash");
            assert_eq!(
                hex(&masked(&out)),
                RENORM_MAP_STDOUT_SHA256,
                "the cut output"
            );
            assert_eq!(hex(&err), RENORM_MAP_STDERR_SHA256, "standard error");
        } else {
            assert_eq!(status, 0, "{}", String::from_utf8_lossy(&err));
            assert!(String::from_utf8_lossy(&out).contains("Left_Inf_Lat_Vent (5): scaling by"));
        }
    }
}

/// `-histo-norm` with the small library `probe::histolib_file` in the run's folder (relay 73;
/// `program.py`'s `histolib-histo`) and `-cross-sequence-new` (`RENORM["crossnew"]`), on the
/// renormalization case.
const HISTOLIB_STDOUT_SHA256: &str =
    "7bf2e02c58183bb254c52644caa2019042e6e6acd23160df72fad45bb5e91f15";
const HISTOLIB_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const HISTOLIB_M3Z_SHA256: &str =
    "8556634083af8d14661d2582effc0455df617dde620ac332e6973a1ffca36942";
/// The label intensities file's lines of the labels FreeSurfer computes (0 to 4, 41, 42); the
/// others hold memory FreeSurfer never wrote (FS-1354).
const HISTOLIB_INTENSITIES_SHA256: &str =
    "285e0120a969355b36d63fa0ac845cad583f05efc016cc6d4fab3326c6245613";
const CROSSNEW_STDOUT_SHA256: &str =
    "a718a51a0c44ad2a66a5a422756eaadbcfc6cf16608b6ed1f747d94d19daa728";
const CROSSNEW_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const CROSSNEW_M3Z_SHA256: &str =
    "f6a28f794c22bc8aec94fba59ae44a51a84d1debce71e1ba4a8d2694de2d99d7";

/// `-histo-norm`: `reproduce` gives the official outputs at 1 and 3 threads (the labels without a
/// histogram scaled by 0, as FreeSurfer's memory held), the default another morph with FS-1354's
/// notice (those labels kept); `-cross-sequence-new`: the official outputs in both modes.
#[test]
fn histo_norm_and_class_renormalization_give_the_official_outputs() {
    let dir = tempfile::tempdir().unwrap();
    probe::renorm_inputs(dir.path());
    probe::histolib_file(dir.path());
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let tail = [
        "-levels",
        "1",
        "-n",
        "1",
        "-T",
        "renorm.lta",
        "renorm.mgh",
        "renorm.gca",
        "out.m3z",
    ];
    let run = |mode: UpstreamDefects, threads: usize, first: &str| {
        let args: Vec<String> = std::iter::once(first)
            .chain(tail)
            .map(|s| s.to_string())
            .collect();
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(
            &mut g,
            &args,
            &env,
            Some(dir.path()),
            threads,
            &mut out,
            &mut err,
        );
        let mut notes = Vec::new();
        g.notices.print(&mut notes);
        (
            status,
            out,
            err,
            String::from_utf8_lossy(&notes).to_string(),
        )
    };
    for threads in [1, 3] {
        let (status, out, err, _) = run(UpstreamDefects::Reproduce, threads, "-histo-norm");
        let what = format!("-histo-norm reproduce at {threads} threads");
        assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
        assert_eq!(hex(&masked(&out)), HISTOLIB_STDOUT_SHA256, "{what}");
        assert_eq!(hex(&err), HISTOLIB_STDERR_SHA256, "{what}");
        let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
        assert_eq!(hex(&m3z), HISTOLIB_M3Z_SHA256, "{what}");
        let t = std::fs::read_to_string(dir.path().join("out.label_intensities.txt")).unwrap();
        let kept: String = t
            .split_inclusive('\n')
            .filter(|l| {
                let n: i32 = l.split(' ').next().unwrap().parse().unwrap();
                n <= 4 || n == 41 || n == 42
            })
            .collect();
        assert_eq!(hex(kept.as_bytes()), HISTOLIB_INTENSITIES_SHA256, "{what}");
    }
    let (status, _, err, notes) = run(UpstreamDefects::Fix, 2, "-histo-norm");
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&err));
    assert!(notes.contains("FS-1354"), "{notes}");
    let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
    assert_ne!(
        hex(&m3z),
        HISTOLIB_M3Z_SHA256,
        "the default keeps the labels FreeSurfer zeroes"
    );
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 3] {
            let (status, out, err, _) = run(mode, threads, "-cross-sequence-new");
            let what = format!("-cross-sequence-new {mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert_eq!(hex(&masked(&out)), CROSSNEW_STDOUT_SHA256, "{what}");
            assert_eq!(hex(&err), CROSSNEW_STDERR_SHA256, "{what}");
            let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
            assert_eq!(hex(&m3z), CROSSNEW_M3Z_SHA256, "{what}");
        }
    }
}

/// `-cross-sequence-new` with a previous morph (`-X init.m3z`, the case's GCAMinit morph written by
/// `careg_probe`'s `write`) on the -renorm_map case (relay 74; `program.py`'s
/// `mapren-crossnew-prev`): FreeSurfer passes the morph without inverting it, so each voxel's two
/// lookups fail (`error: No such file or directory` and `error: TransformSample: gcam has not been
/// inverted! ` for each, 393,216 lines) and nothing is renormalized.
const CROSSPREV_INIT_SHA256: &str =
    "d550dc481dc28a9e9ff4d63bb82d67dfdf2fb74b3caa02a4a7be5365fb7b730a";
const CROSSPREV_STDOUT_SHA256: &str =
    "afe1cc4252d2771e5e41c5b4d8d8e2d16205cf34813c029a262b5ad62fd82eed";
const CROSSPREV_STDERR_SHA256: &str =
    "8bd598cb5ab8b953ed09f7ccc7dbf6b9d4caa3cce5be41550db795ddba88f034";
const CROSSPREV_M3Z_SHA256: &str =
    "187767f487bcc134f2fd05100243e10f68c613b6106ec84ea00af63ccb8133a6";

/// `reproduce` gives the official outputs at 1 and 3 threads; the default inverts the morph first
/// and renormalizes, with FS-1358's notice.
#[test]
fn class_renormalization_with_a_previous_morph_gives_the_official_outputs() {
    let dir = tempfile::tempdir().unwrap();
    probe::mapren_inputs(dir.path());
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let init: Vec<String> = [
        "mapren.mgh",
        "-",
        "mapren.gca",
        "mapren.lta",
        "write",
        "init.m3z",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let (status, _, err) = probe::run(UpstreamDefects::Fix, 1, &init, Some(dir.path()), &env);
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&err));
    let m = std::fs::read(dir.path().join("init.m3z")).unwrap();
    assert_eq!(hex(&m), CROSSPREV_INIT_SHA256, "the probe's init.m3z");
    let args: Vec<String> = [
        "-cross-sequence-new",
        "-X",
        "init.m3z",
        "-levels",
        "1",
        "-n",
        "1",
        "-T",
        "mapren.lta",
        "mapren.mgh",
        "mapren.gca",
        "out.m3z",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for (mode, threads) in [
        (UpstreamDefects::Reproduce, 1),
        (UpstreamDefects::Reproduce, 3),
        (UpstreamDefects::Fix, 2),
    ] {
        // the files the -X path writes are new in each run, as in FreeSurfer's (their `stat` sets
        // the errno its messages then print)
        for f in ["out.invalid.mgz", "out.status.mgz"] {
            let _ = std::fs::remove_file(dir.path().join(f));
        }
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(
            &mut g,
            &args,
            &env,
            Some(dir.path()),
            threads,
            &mut out,
            &mut err,
        );
        let mut notes = Vec::new();
        g.notices.print(&mut notes);
        let notes = String::from_utf8_lossy(&notes).to_string();
        let what = format!("{mode:?} at {threads} threads");
        assert_eq!(status, 0, "{what}");
        let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
        if matches!(mode, UpstreamDefects::Reproduce) {
            assert_eq!(hex(&masked(&out)), CROSSPREV_STDOUT_SHA256, "{what}");
            assert_eq!(hex(&err), CROSSPREV_STDERR_SHA256, "{what}");
            assert_eq!(hex(&m3z), CROSSPREV_M3Z_SHA256, "{what}");
            assert!(!notes.contains("FS-1358"), "{what}: {notes}");
        } else {
            assert!(notes.contains("FS-1358"), "{what}: {notes}");
            assert!(err.len() < 1000, "{what}: no failed lookup");
            assert!(
                String::from_utf8_lossy(&out).contains("CSF (0): peak at "),
                "{what}: the classes' histograms"
            );
            assert_ne!(hex(&m3z), CROSSPREV_M3Z_SHA256, "{what}");
        }
    }
}

/// `-twm` with three control points in tkregister RAS on the small case (relay 74; the file of
/// `program.py`'s probe `p-twm` `in3.dat`): the official outputs at 1 and 3 threads in both modes,
/// `twm.morphed.mgz` (the control points' volume morphed to the atlas, written at each label term
/// call) included.
const TWM_STDOUT_SHA256: &str = "e208b6200d430b25da910a844a97fe4ceea2a61085074dab569c218596f1c0fe";
const TWM_STDERR_SHA256: &str = "3dbade1f7b8b036f8217665d1eac25189a6f508dbe4b5f8127d0c5391e5934c8";
const TWM_M3Z_SHA256: &str = "d0fb9114d5e3d1b58ab7f11b584ee99178e8c8c1f138b904ce83446c03df46f0";
const TWM_MORPHED_SHA256: &str = "6523e9d902d6d2e9722f50e3bc055a12a6c4569847fcf09a25a57d6809766ae0";

#[test]
fn temporal_white_matter_points_give_the_official_outputs() {
    let dir = tempfile::tempdir().unwrap();
    probe::small_inputs(dir.path());
    std::fs::write(
        dir.path().join("in3.dat"),
        "0 0 0\n5 3 -2\n-4 -2 1\ninfo\nnumpoints 3\nuseRealRAS 0\n",
    )
    .unwrap();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let args: Vec<String> = ["-twm", "in3.dat", "-levels", "1", "-n", "1"]
        .iter()
        .chain(ARGS.iter().filter(|a| **a != "-nobigventricles"))
        .map(|s| s.to_string())
        .collect();
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 3] {
            // the morphed copy is a new file in each run, as in FreeSurfer's
            let _ = std::fs::remove_file(dir.path().join("twm.morphed.mgz"));
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = run_with(
                &mut g,
                &args,
                &env,
                Some(dir.path()),
                threads,
                &mut out,
                &mut err,
            );
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert_eq!(hex(&masked(&out)), TWM_STDOUT_SHA256, "{what}");
            assert_eq!(hex(&err), TWM_STDERR_SHA256, "{what}");
            let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
            assert_eq!(hex(&m3z), TWM_M3Z_SHA256, "{what}");
            let m = std::fs::read(dir.path().join("twm.morphed.mgz")).unwrap();
            assert_eq!(hex(&m), TWM_MORPHED_SHA256, "{what}");
        }
    }
}

/// `-bigventricles` on the `-renorm_map` case's inputs (relay 75; `program.py`'s
/// `MAPREN["bigvent"]`, its official pins by `--pins`): the ventricles registered three times
/// (`GCAMregisterVentricles`), `v.mgz` (the last grown ventricle estimate). Reproduce at 3
/// threads: the official outputs; the default (1 thread): FS-20 corrected, so the ventricle and caudate
/// histograms count their samples and the robust fits set the threshold (FreeSurfer's count none
/// on integer images: `caudate distribution could not be robustly estimated`).
const BIGVENT_STDOUT_SHA256: &str =
    "52ec3ebfeeac7d298c006fdd5dfbf1d7d8161e3f7d844dd6d92e4dcaecfad032";
const BIGVENT_STDERR_SHA256: &str =
    "f0146e5f0f0338cd0f8c6ebd038acdc880633a1369ad28cab7e1db57c5e3f8b7";
const BIGVENT_M3Z_SHA256: &str = "08653a8b5e2f6b426cd21d4c8114450db4dbe6af7c20bbfcc7060e05ab387ac8";
const BIGVENT_V_SHA256: &str = "5e0e866c463581a023afd9b270ddfd6620b31ddf6b31c45bb75d796690641ee9";

#[test]
fn big_ventricles_give_the_official_outputs() {
    let dir = tempfile::tempdir().unwrap();
    probe::mapren_inputs(dir.path());
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let args: Vec<String> = [
        "-bigventricles",
        "-levels",
        "1",
        "-n",
        "1",
        "-T",
        "mapren.lta",
        "mapren.mgh",
        "mapren.gca",
        "out.m3z",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    // two runs (the 16,384-average smoothing of the ventricles' descent is slow in a debug build):
    // the official outputs at 3 threads, the default at 1
    for (mode, threads) in [(UpstreamDefects::Reproduce, 3), (UpstreamDefects::Fix, 1)] {
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(
            &mut g,
            &args,
            &env,
            Some(dir.path()),
            threads,
            &mut out,
            &mut err,
        );
        let mut notes = Vec::new();
        g.notices.print(&mut notes);
        let notes = String::from_utf8_lossy(&notes).to_string();
        let what = format!("{mode:?} at {threads} threads");
        assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
        let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
        let v = std::fs::read(dir.path().join("v.mgz")).unwrap();
        if matches!(mode, UpstreamDefects::Reproduce) {
            assert_eq!(hex(&masked(&out)), BIGVENT_STDOUT_SHA256, "{what}");
            assert_eq!(hex(&err), BIGVENT_STDERR_SHA256, "{what}");
            assert_eq!(hex(&m3z), BIGVENT_M3Z_SHA256, "{what}");
            assert_eq!(hex(&v), BIGVENT_V_SHA256, "{what}");
        } else {
            assert!(notes.contains("FS-20"), "{what}: {notes}");
            assert!(
                String::from_utf8_lossy(&out).contains("using robust Gaussian fitting"),
                "{what}: the histograms' fits"
            );
            assert_ne!(hex(&m3z), BIGVENT_M3Z_SHA256, "{what}");
        }
    }
}

/// `-W 1` on the small case with a short schedule (relay 75; `program.py`'s `SMALL["W"]`): the
/// files FreeSurfer writes with `DIAG_WRITE` (the target views and volume, a snapshot and its
/// three views at each step, the log, the morph), one SHA-256 over their names and contents,
/// from the official run of `program.py` (its licence guard scanned every output: no match), at
/// 1 and 4 threads in reproduce.
const W_FILES_SHA256: &str = "15c5e824e0ad66912d3ff1c56da20dfa25d663830324873f8e37f00886af67ba";

#[test]
fn diagnostic_writes_give_the_official_files() {
    let dir = tempfile::tempdir().unwrap();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let args: Vec<String> = ["-W", "1", "-levels", "1", "-n", "2"]
        .iter()
        .chain(ARGS.iter().filter(|a| **a != "-nobigventricles"))
        .map(|s| s.to_string())
        .collect();
    for threads in [1, 4] {
        for e in std::fs::read_dir(dir.path()).unwrap() {
            let _ = std::fs::remove_file(e.unwrap().path());
        }
        probe::small_inputs(dir.path());
        let mut g = Globals::new(UpstreamDefects::Reproduce);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(
            &mut g,
            &args,
            &env,
            Some(dir.path()),
            threads,
            &mut out,
            &mut err,
        );
        assert_eq!(status, 0, "{threads}: {}", String::from_utf8_lossy(&err));
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .filter(|n| !n.starts_with("small."))
            .collect();
        names.sort();
        assert_eq!(names.len(), 26, "{threads}: {names:?}");
        let mut h = Sha256::new();
        for n in &names {
            h.update(n.as_bytes());
            h.update([0u8]);
            h.update(Sha256::digest(std::fs::read(dir.path().join(n)).unwrap()));
        }
        let got: String = h.finalize().iter().map(|x| format!("{x:02x}")).collect();
        assert_eq!(got, W_FILES_SHA256, "{threads} threads: the written files");
    }
}

/// `-align` on the renormalization case through the transform grown by 1.3 (relay 77;
/// `program.py`'s `RENORM["lin-reinit"]`: the structures stay off the volume's faces): the
/// structures aligned by Farid's method, the atlas renormalized, the array of their transforms
/// written, the morph reinitialised with it (`GCAMreinitWithLTA`), a short registration; the
/// official program's pins from `program.py --pins` (one thread), the array's second line (the
/// user and the time) masked.
const ALIGN_STDOUT_SHA256: &str =
    "ce0b6def1da558dd9d661416e341a5ecbab03c0c5ba2bf841f40ab6fc629d5ce";
const ALIGN_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const ALIGN_M3Z_SHA256: &str = "d34757eab4094814a40a193337cd3c93630dc6a3a4c0ea9497b35ba9c75cc37a";
const ALIGN_ARRAY_SHA256: &str = "393fd31e1a1371f89ead4e096e613a02025c5d8e9dc8b2d8e8dde8a3906e8437";
const ALIGN_INTENSITIES_SHA256: &str =
    "c017269caaacbaf68056113464924895067b1bbd7e3965d4937144f77fc3bde7";

/// An LTA file's `# created by` line masked (`program.py`'s mask).
fn lta_masked(b: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(b);
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if line.starts_with("# created by ") {
            out.push_str("# created by <U>");
            if line.ends_with('\n') {
                out.push('\n');
            }
        } else {
            out.push_str(line);
        }
    }
    out.into_bytes()
}

#[test]
fn align_gives_the_official_outputs() {
    let dir = tempfile::tempdir().unwrap();
    probe::renorm_inputs(dir.path());
    // renorm_out.lta: the transform grown by 1.3 about the volume's middle (program.py's)
    let lta = std::fs::read_to_string(dir.path().join("renorm.lta")).unwrap();
    let old = "1.0 0.01 0.0 0.4\n-0.01 1.0 0.02 -0.3\n0.0 -0.02 1.0 0.2\n";
    let outer = "1.3 0.0 0.0 -4.8\n0.0 1.3 0.0 -4.8\n0.0 0.0 1.3 -4.8\n";
    assert!(lta.contains(old), "renorm.lta's matrix changed");
    std::fs::write(dir.path().join("renorm_out.lta"), lta.replace(old, outer)).unwrap();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let args: Vec<String> = [
        "-align",
        "-levels",
        "1",
        "-n",
        "1",
        "-T",
        "renorm_out.lta",
        "renorm.mgh",
        "renorm.gca",
        "out.m3z",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    // one run (about 45 s in a debug build; both modes at 4 threads: program.py's lin-reinit)
    let (mode, threads) = (UpstreamDefects::Reproduce, 3);
    let run = |mode: UpstreamDefects, args: &[String]| {
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(&mut g, args, &env, Some(dir.path()), 3, &mut out, &mut err);
        assert_eq!(status, 0, "{mode:?}: {}", String::from_utf8_lossy(&err));
        (g, String::from_utf8_lossy(&out).into_owned())
    };
    {
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(
            &mut g,
            &args,
            &env,
            Some(dir.path()),
            threads,
            &mut out,
            &mut err,
        );
        let what = format!("{mode:?} at {threads} threads");
        assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
        let read = |n: &str| std::fs::read(dir.path().join(n)).unwrap();
        assert_eq!(hex(&masked(&out)), ALIGN_STDOUT_SHA256, "{what}");
        assert_eq!(hex(&err), ALIGN_STDERR_SHA256, "{what}");
        assert_eq!(hex(&read("out.m3z")), ALIGN_M3Z_SHA256, "{what}");
        assert_eq!(
            hex(&lta_masked(&read("out_array.lta"))),
            ALIGN_ARRAY_SHA256,
            "{what}"
        );
        assert_eq!(
            hex(&read("out.label_intensities.txt")),
            ALIGN_INTENSITIES_SHA256,
            "{what}"
        );
    }
    if cfg!(debug_assertions) {
        return;
    }
    earlier_morph_with_folds(dir.path(), &args, run);
    // FS-2460: by default the nodes are drawn to their places in every step (the clean room, written from the
    // specification, gives the same first 47 lines)
    let (g, out) = run(UpstreamDefects::Fix, &args);
    assert!(g.notices.contains(&FS_2460));
    assert!(out.contains("0029: dt=0.000000, rms=2.430 (0.065%), neg=0, invalid=90, LIN\n"));
}

/// The official morph of `-X folded.m3z` (2026-12-30: the program's own file), `folded.m3z` the morph of the case above
/// with a ball of its nodes turned inside out.
const FOLDED_M3Z_SHA256: &str = "4348eeb2277981443cf3bd1ad4c5574f37c688464b1956c4ca18e1518950d00f";
/// The default's, which is the clean room's in every node.
const FOLDED_FIX_M3Z_SHA256: &str =
    "2aa727f4999cb7847bb237e0cefae870aef32f6079bfdcbc2066774278ebedb4";

/// FS-2465: an earlier morph gives the nodes of the grid's faces a volume, and FreeSurfer takes them for folds.
fn earlier_morph_with_folds(
    dir: &std::path::Path,
    align: &[String],
    run: impl Fn(UpstreamDefects, &[String]) -> (Globals, String),
) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut o, mut e) = (std::io::sink(), std::io::sink());
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let read = gcam_read(&mut g, &mut o, &mut e, &env, Some(dir), "out.m3z");
    let mut m = read.expect("read").expect("the morph");
    let c = m.node(8, 8, 8);
    let c = [c.x, c.y, c.z];
    for (k, n) in m.nodes.iter_mut().enumerate() {
        let at = [k / 256, k / 16 % 16, k % 16];
        let far: f64 = at.iter().map(|&i| (i as f64 - 8.0).powi(2)).sum();
        if far.sqrt() < 2.6 {
            let turned = |x: f64, c: f64| f64::from((c - 0.6 * (x - c)) as f32);
            (n.x, n.y, n.z) = (turned(n.x, c[0]), turned(n.y, c[1]), turned(n.z, c[2]));
        }
    }
    gcam_write(
        &mut g,
        &mut o,
        &mut e,
        &env,
        Some(dir),
        &mut m,
        "folded.m3z",
        0,
    )
    .expect("written");
    let args = [&["-X".to_owned(), "folded.m3z".to_owned()], &align[1..]].concat();
    for (mode, rounds, morph) in [
        (UpstreamDefects::Reproduce, 10, FOLDED_M3Z_SHA256),
        (UpstreamDefects::Fix, 2, FOLDED_FIX_M3Z_SHA256),
    ] {
        let (g, out) = run(mode, &args);
        assert!(g.notices.contains(&FS_2465), "{mode:?}");
        assert!(out.contains("iter 0, gcam->neg = 87\n"), "{mode:?}");
        assert!(
            out.contains(&format!("after {rounds} iterations")),
            "{mode:?}"
        );
        let got = hex(&std::fs::read(dir.join("out.m3z")).unwrap());
        assert_eq!(got, morph, "{mode:?}");
    }
}

/// An atlas flagged for x gradients (relay 78; `program.py`'s `GRAD["x"]` and its reference): the
/// two-input case's atlas with the flags 0x3, one input. FreeSurfer's copies of the gradients fail
/// and its registration reads past the input's frames (FS-1419: memory contents, never compared);
/// the default gives the input the gradient frames, and its morph is the official program's on
/// the unflagged atlas given the input as float voxels and the derivative as a second input
/// (`program.py`'s `grad_reference`, one thread; `careg_probe gradin` writes those inputs).
const GRAD_REFERENCE_M3Z_SHA256: &str =
    "852df0a4b1b163c68ebcfbe10d949c12c6b56fa9cbad9288eb6c7ad038960540";

#[test]
fn gradient_atlas_gives_the_morph_of_its_gradients_as_inputs() {
    use larmorx_core::defects::FS_1419;
    let dir = tempfile::tempdir().unwrap();
    probe::renorm2_inputs(dir.path());
    std::fs::copy(dir.path().join("renorm2a.mgh"), dir.path().join("in.mgh")).unwrap();
    let mut gca = std::fs::read(dir.path().join("renorm2.gca")).unwrap();
    assert_eq!(gca[40..44], 1i32.to_be_bytes(), "the atlas's flags");
    gca[40..44].copy_from_slice(&3i32.to_be_bytes());
    std::fs::write(dir.path().join("grad.gca"), gca).unwrap();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    let args: Vec<String> = [
        "-levels",
        "1",
        "-n",
        "1",
        "-T",
        "renorm2.lta",
        "in.mgh",
        "grad.gca",
        "out.m3z",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for (mode, threads) in [
        (UpstreamDefects::Fix, 1),
        (UpstreamDefects::Fix, 3),
        (UpstreamDefects::Reproduce, 2),
    ] {
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(
            &mut g,
            &args,
            &env,
            Some(dir.path()),
            threads,
            &mut out,
            &mut err,
        );
        let what = format!("{mode:?} at {threads} threads");
        assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
        assert!(g.notices.contains(&FS_1419), "{what}");
        let m3z = hex(&std::fs::read(dir.path().join("out.m3z")).unwrap());
        if mode == UpstreamDefects::Fix {
            assert_eq!(m3z, GRAD_REFERENCE_M3Z_SHA256, "{what}: the morph");
        } else {
            // FreeSurfer's message for the failed copy; zeros read past the input's frames
            assert!(
                String::from_utf8_lossy(&err)
                    .contains("MRIcopyFrame: dst frame #1 out of range (nframes=1)"),
                "{what}"
            );
            assert_ne!(m3z, GRAD_REFERENCE_M3Z_SHA256, "{what}: the morph");
        }
    }
}

/// `-W 2` with `GCAM_WRITE_SAMPLES` and `GCAM_WRITE_LABELS` on the renormalization case (relay 78;
/// `program.py`'s `RENORM["W-samples"]` and `["W-samples-float"]`): the snapshots' label samples
/// (`out_fsamples_<iter>.mgz`, `out_labels_<iter>.mgz` at steps 0 and 2), one SHA-256 over their
/// names and contents, from the official runs (the licence guard scanned every output: no
/// match). With the image as float voxels FreeSurfer writes each label as a byte inside the
/// rows' values (FS-1422): `reproduce` gives the official files, the default other ones.
const SAMPLES_SHA256: &str = "1555ad6055a0eab46139dfb3ca006303abc51fcb3fb89941869378983dd6c676";
const SAMPLES_FLOAT_SHA256: &str =
    "895f4751a0cfa727a1ecb374fd6a388ddd1c13ae0c76356dcd0b944c0a180f72";

#[test]
fn label_samples_give_the_official_files() {
    use larmorx_core::defects::FS_1422;
    let dir = tempfile::tempdir().unwrap();
    let env = Environment::from_pairs([("GCAM_WRITE_SAMPLES", "1"), ("GCAM_WRITE_LABELS", "1")]);
    for (image, mode, official) in [
        ("renorm.mgh", UpstreamDefects::Fix, Some(SAMPLES_SHA256)),
        (
            "renormf.mgh",
            UpstreamDefects::Reproduce,
            Some(SAMPLES_FLOAT_SHA256),
        ),
        ("renormf.mgh", UpstreamDefects::Fix, None),
    ] {
        for e in std::fs::read_dir(dir.path()).unwrap() {
            let _ = std::fs::remove_file(e.unwrap().path());
        }
        probe::renorm_inputs(dir.path());
        // renormf.mgh: the image's header with the voxel type 3 (float) and each byte voxel as a
        // big-endian float
        let b = std::fs::read(dir.path().join("renorm.mgh")).unwrap();
        let mut f = b[..284].to_vec();
        f[20..24].copy_from_slice(&3i32.to_be_bytes());
        for v in &b[284..284 + 32 * 32 * 32] {
            f.extend_from_slice(&f32::from(*v).to_be_bytes());
        }
        f.extend_from_slice(&b[284 + 32 * 32 * 32..]);
        std::fs::write(dir.path().join("renormf.mgh"), f).unwrap();
        let args: Vec<String> = [
            "-W",
            "2",
            "-levels",
            "1",
            "-n",
            "2",
            "-T",
            "renorm.lta",
            image,
            "renorm.gca",
            "out.m3z",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let mut g = Globals::new(mode);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run_with(&mut g, &args, &env, Some(dir.path()), 2, &mut out, &mut err);
        let what = format!("{image} {mode:?}");
        assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .filter(|n| n.contains("_fsamples_") || n.contains("_labels_"))
            .collect();
        names.sort();
        assert_eq!(names.len(), 4, "{what}: {names:?}");
        let mut h = Sha256::new();
        for n in &names {
            h.update(n.as_bytes());
            h.update([0u8]);
            h.update(Sha256::digest(std::fs::read(dir.path().join(n)).unwrap()));
        }
        let got: String = h.finalize().iter().map(|x| format!("{x:02x}")).collect();
        assert_eq!(
            g.notices.contains(&FS_1422),
            image == "renormf.mgh",
            "{what}"
        );
        match official {
            Some(o) => assert_eq!(got, o, "{what}: the label samples"),
            None => assert_ne!(got, SAMPLES_FLOAT_SHA256, "{what}: the labels as values"),
        }
    }
}
