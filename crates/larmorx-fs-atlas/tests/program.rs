// SPDX-License-Identifier: Apache-2.0
//! The whole program on a tiny synthetic head (golden-style): a 16^3 byte volume made by plain
//! arithmetic, a small atlas written in the layout of spec §3.3 (prior grid 8^3, node grid 4^3),
//! recon-all's options; the SHA-256 of the morph (uncompressed), of the label intensities and of
//! the standard output without its time lines, recorded on Linux x64 and checked on every platform;
//! the same bytes at 1, 2, 3 and 8 threads (rule 5).

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_atlas::mgh::Place;
use larmorx_fs_atlas::{RunOptions, Stage};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

fn put_i32(b: &mut Vec<u8>, v: i32) {
    b.extend_from_slice(&v.to_be_bytes());
}
fn put_f32(b: &mut Vec<u8>, v: f32) {
    b.extend_from_slice(&v.to_be_bytes());
}

/// The prior point's labels and priors (plain arithmetic).
fn priors_at(x: i32, y: i32, z: i32) -> Vec<(i32, f32)> {
    let inside = (1..7).contains(&x) && (1..7).contains(&y) && (1..7).contains(&z);
    if !inside {
        return vec![(0, 0.9), (3, 0.1)];
    }
    match y {
        2 => vec![(17, 0.7), (2, 0.2), (3, 0.1)],
        3 | 4 => vec![(2, 0.8), (17, 0.1), (3, 0.1)],
        _ => vec![(3, 0.6), (2, 0.3), (0, 0.1)],
    }
}

type Priors = fn(i32, i32, i32) -> Vec<(i32, f32)>;

/// A small atlas file (version 5.0, no neighbour statistics).
fn atlas_bytes() -> Vec<u8> {
    atlas_bytes_of(&[(0, 2.0f32), (2, 105.0), (3, 62.0), (17, 76.0)], priors_at)
}

/// Whether a voxel (`half` 1) or a prior point (`half` 2) lies in a ventricle, `more` voxels larger than the atlas's.
fn in_a_ventricle([x, y, z]: [i32; 3], half: i32, more: i32) -> bool {
    let within = |v: i32, from: i32, to: i32| (from - more..to + more).contains(&(v * half));
    within(x, 6, 10) && within(y, 4, 12) && within(z, 6, 10)
}

/// An atlas's ventricles in the middle, their caudates beside them, white matter around.
fn ventricles_at(x: i32, y: i32, z: i32) -> Vec<(i32, f32)> {
    let left = x >= 4;
    if in_a_ventricle([x, y, z], 2, 0) {
        return vec![(if left { 4 } else { 43 }, 0.8), (2, 0.2)];
    }
    if (2..6).contains(&x) && (2..6).contains(&y) && (2..6).contains(&z) {
        return vec![(2, 0.1), (if left { 11 } else { 50 }, 0.9)];
    }
    let inside = (1..7).contains(&x) && (1..7).contains(&y) && (1..7).contains(&z);
    vec![
        (0, if inside { 0.1 } else { 0.9 }),
        (2, if inside { 0.9 } else { 0.1 }),
    ]
}

/// [`ventricles_at`] with a tissue in the ventricles' lower half that so few subjects have there that no class of it was
/// trained.
fn ventricles_and_plexus_at(x: i32, y: i32, z: i32) -> Vec<(i32, f32)> {
    let mut at = ventricles_at(x, y, z);
    if in_a_ventricle([x, y, z], 2, 0) && y >= 4 {
        at[0].1 = 0.79;
        at.push((if x >= 4 { 31 } else { 63 }, 0.01));
    }
    at
}

/// The atlas of `classes` (at every point the same ones, their means and variances a little different).
fn atlas_bytes_of(classes: &[(i32, f32)], priors_at: Priors) -> Vec<u8> {
    let mut b = Vec::new();
    put_f32(&mut b, 5.0);
    put_f32(&mut b, 2.0);
    put_f32(&mut b, 4.0);
    for _ in 0..3 {
        put_i32(&mut b, 8);
    }
    for _ in 0..3 {
        put_i32(&mut b, 4);
    }
    put_i32(&mut b, 1);
    put_i32(&mut b, 1);
    for x in 0..4 {
        for y in 0..4 {
            for z in 0..4 {
                put_i32(&mut b, classes.len() as i32);
                put_i32(&mut b, 40);
                for &(l, m) in classes {
                    put_i32(&mut b, l);
                    put_f32(&mut b, m + ((x + 2 * y + 3 * z) % 5) as f32);
                    put_f32(&mut b, 20.0 + (x + y + z) as f32);
                }
            }
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            for z in 0..8 {
                let pr = priors_at(x, y, z);
                put_i32(&mut b, pr.len() as i32);
                put_i32(&mut b, 30);
                for (l, p) in pr {
                    put_i32(&mut b, l);
                    put_f32(&mut b, p);
                }
            }
        }
    }
    put_i32(&mut b, 0xab2c);
    put_i32(&mut b, 2);
    put_i32(&mut b, 1);
    put_i32(&mut b, 0);
    put_i32(&mut b, 3);
    for v in [
        -1.0f32, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        put_f32(&mut b, v);
    }
    for _ in 0..3 {
        put_i32(&mut b, 16);
    }
    for _ in 0..3 {
        put_f32(&mut b, 1.0);
    }
    b
}

/// A 16^3 byte volume (plain arithmetic), MGH layout.
fn volume_bytes(mask: bool) -> Vec<u8> {
    volume_bytes_of(mask, false)
}

/// The same volume as bytes or as unsigned 16-bit voxels (type 10).
fn volume_bytes_of(mask: bool, ushort: bool) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, 16, 16, 16, 1, if ushort { 10 } else { 0 }, 0] {
        put_i32(&mut b, v);
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.5, -0.25, 0.0,
    ] {
        put_f32(&mut b, v);
    }
    b.resize(284, 0);
    for z in 0..16i32 {
        for y in 0..16i32 {
            for x in 0..16i32 {
                let inside = (2..14).contains(&x) && (2..14).contains(&y) && (2..14).contains(&z);
                let v = if !inside {
                    0
                } else if mask {
                    80
                } else if (4..7).contains(&y) {
                    70 + (x * 7 + z * 3) % 9
                } else if (7..10).contains(&y) {
                    100 + (x * 5 + y + z * 11) % 13
                } else {
                    55 + (x * 3 + y * 13 + z * 7) % 11
                };
                if ushort {
                    b.extend_from_slice(&(v as u16).to_be_bytes());
                } else {
                    b.push(v as u8);
                }
            }
        }
    }
    for v in [2000.0f32, 0.15, 3.0, 0.0] {
        put_f32(&mut b, v);
    }
    b
}

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);
impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect()
}

/// One run in `dir` at `threads`: the hashes of the morph, the label intensities and the output.
fn run_once(
    dir: &std::path::Path,
    threads: usize,
    mode: UpstreamDefects,
) -> (String, String, String, i32) {
    let a = |s: &str| s.as_bytes().to_vec();
    let mut argv = vec![
        a("mri_ca_register"),
        a("-nobigventricles"),
        a("-align-after"),
        a("-levels"),
        a("2"),
        a("-mask"),
        a("brainmask.mgh"),
        a("norm.mgh"),
        a("atlas.gca"),
        a("out.m3d"),
    ];
    if mode == UpstreamDefects::Reproduce {
        // the reset at the second level (a = 64): the original positions reset, the barrier's
        // original volumes kept (spec §4.5 step 2, relay 32)
        argv.splice(5..5, [a("-reset_avgs"), a("64")]);
    }
    let out = Buf::default();
    let err = Buf::default();
    let opts = RunOptions {
        mode,
        threads: Some(threads),
        stage: Stage::Full,
        place: Default::default(),
    };
    let status = larmorx_fs_atlas::run(
        &argv,
        Environment::new(),
        &opts,
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    let morph = std::fs::read(dir.join("out.m3d")).unwrap_or_default();
    let intens = std::fs::read(dir.join("out.label_intensities.txt")).unwrap_or_default();
    let text = String::from_utf8_lossy(&out.0.lock().unwrap()).into_owned();
    let kept: String = text
        .lines()
        .filter(|l| {
            !(l.contains("tsec")
                || l.contains(" min")
                || l.contains("took")
                || l.starts_with("#VMPC#")
                || l.starts_with("FSRUNTIME@")
                || l.starts_with("Calls to")
                || l.contains("Number of threads"))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    (sha(&morph), sha(&intens), sha(kept.as_bytes()), status)
}

/// A test's folder, gone with it whether it passes or not.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let own = format!("larmorx-fs-atlas-{name}-{}", std::process::id());
        let d = std::env::temp_dir().join(own);
        std::fs::create_dir_all(&d).unwrap();
        Folder(d)
    }
}

impl std::ops::Deref for Folder {
    type Target = std::path::Path;
    fn deref(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // (Windows does not remove the folder one works in; another test's is left alone)
        if std::env::current_dir().is_ok_and(|d| d.starts_with(&self.0)) {
            let _ = std::env::set_current_dir(std::env::temp_dir());
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The tests change the working directory (the program's names are relative): one at a time.
static CWD: Mutex<()> = Mutex::new(());

#[test]
fn whole_program_golden_and_threads() {
    let _cwd = CWD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = Folder::new("test");
    std::fs::write(dir.join("atlas.gca"), atlas_bytes()).unwrap();
    std::fs::write(dir.join("norm.mgh"), volume_bytes(false)).unwrap();
    std::fs::write(dir.join("brainmask.mgh"), volume_bytes(true)).unwrap();
    std::env::set_current_dir(&*dir).unwrap();
    // the quick way (the default) and FreeSurfer's own arithmetic (`reproduce`)
    let modes = [UpstreamDefects::Fix, UpstreamDefects::Reproduce];
    let [exact, first] = [modes[1], modes[0]].map(|mode| {
        let first = run_once(&dir, 1, mode);
        assert_eq!(first.3, 0, "the run failed");
        for threads in [2, 3, 8] {
            let r = run_once(&dir, threads, mode);
            assert_eq!(r, first, "{threads} threads differ from 1, {mode:?}");
        }
        // the same in every copy this processor has (larmorx_core::wide): the ordinary one, AVX2's,
        // AVX-512's
        for width in larmorx_core::wide::widths() {
            larmorx_core::wide::limit(width);
            assert_eq!(
                run_once(&dir, 2, mode),
                first,
                "{width:?} differs, {mode:?}"
            );
        }
        first
    });
    // recorded on Linux x64 (relay 50: FreeSurfer's arithmetic to the last bit)
    let got = format!("{} {} {}", exact.0, exact.1, exact.2);
    let want = "fee25bd540976ea23ea83cc70940e2bcc8efa6f38b92819f6beb83b0fd0cc185 7000e22a82b6c4e316b32f7e69caa61e5a9a951382de903695ce40139bb6fa4d c3fb7d56d635cb36f9d649c0f7902efd42e798c80ab985a9dad8c8ed35a0afcd";
    assert_eq!(got, want);
    // -invert-and-save of the morph just written (spec §2.5)
    let a = |s: &str| s.as_bytes().to_vec();
    let argv = vec![
        a("mri_ca_register"),
        a("-invert-and-save"),
        a("out.m3d"),
        a("inv.m3d"),
    ];
    let opts = RunOptions {
        mode: UpstreamDefects::Fix,
        threads: Some(2),
        stage: Stage::Full,
        place: Default::default(),
    };
    let out = Buf::default();
    let status = larmorx_fs_atlas::run(
        &argv,
        Environment::new(),
        &opts,
        Box::new(out.clone()),
        Box::new(Buf::default()),
    );
    assert_eq!(status, 0, "invert-and-save failed");
    let inv = sha(&std::fs::read(dir.join("inv.m3d")).unwrap_or_default());
    let got = format!("{} {} {} {inv}", first.0, first.1, first.2);
    // recorded on Linux x64 (relay 51: the quick way)
    let want = "d3ec58864bf661a48807d766f212ab2ae758fc7da23aeac44e6cf14ad8e08f90 7000e22a82b6c4e316b32f7e69caa61e5a9a951382de903695ce40139bb6fa4d b2f518ce24aa291afc5f0a39c37b57eeb218d7298e4d89ea847cdcee58ee6ff5 e775b6f801500e9a30266fa74cd75f4c8dac6b0cec34714bf318ba77fd0d2f1a";
    if want != "RECORD" {
        assert_eq!(got, want);
    } else {
        eprintln!("GOLDEN {got}");
    }
}

/// The options recon-all does not use (spec §4.11) in one run: their files and messages hashed,
/// the same at 1 and 3 threads.
fn run_options(dir: &std::path::Path, threads: usize, mode: UpstreamDefects) -> (String, i32) {
    let a = |s: &str| s.as_bytes().to_vec();
    let argv: Vec<Vec<u8>> = [
        "mri_ca_register",
        "-nobigventricles",
        "-align-after",
        "-levels",
        "2",
        "-LH",
        "-NOCEREBELLUM",
        "-B",
        "0.7",
        "-scale_smoothness",
        "0",
        "-RESET",
        "-ri",
        "ri.txt",
        "-write_gca",
        "out.gcz",
        "-VF",
        "vf.txt",
        "-mask",
        "brainmask.mgh",
        "norm.mgh",
        "atlas.gca",
        "opt.m3d",
    ]
    .iter()
    .map(|s| a(s))
    .collect();
    let out = Buf::default();
    let opts = RunOptions {
        mode,
        threads: Some(threads),
        stage: Stage::Full,
        place: Default::default(),
    };
    let status = larmorx_fs_atlas::run(
        &argv,
        Environment::new(),
        &opts,
        Box::new(out.clone()),
        Box::new(Buf::default()),
    );
    let text = String::from_utf8_lossy(&out.0.lock().unwrap()).into_owned();
    let kept: String = text
        .lines()
        .filter(|l| {
            !(l.contains("tsec")
                || l.contains(" min")
                || l.contains("took")
                || l.starts_with("#VMPC#")
                || l.starts_with("FSRUNTIME@")
                || l.starts_with("Calls to")
                || l.contains("Number of threads"))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    if std::env::var_os("LARMORX_FS_ATLAS_SHOW").is_some() {
        eprintln!("{kept}");
    }
    let files: Vec<String> = ["opt.m3d", "opt.label_intensities.txt", "out.gcz", "vf.txt"]
        .iter()
        .map(|f| sha(&std::fs::read(dir.join(f)).unwrap_or_default()))
        .collect();
    (
        format!("{} {}", files.join(" "), sha(kept.as_bytes())),
        status,
    )
}

#[test]
fn stated_options_golden_and_threads() {
    let _cwd = CWD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = Folder::new("opt");
    std::fs::write(dir.join("atlas.gca"), atlas_bytes()).unwrap();
    std::fs::write(dir.join("norm.mgh"), volume_bytes(false)).unwrap();
    std::fs::write(dir.join("brainmask.mgh"), volume_bytes(true)).unwrap();
    std::fs::write(
        dir.join("ri.txt"),
        "2 Left-Cerebral-White-Matter 1.04 0.5 110\n17 Left-Hippocampus 0.97 1.0 76\n",
    )
    .unwrap();
    std::env::set_current_dir(&*dir).unwrap();
    let first = run_options(&dir, 1, UpstreamDefects::Fix);
    assert_eq!(first.1, 0, "the run failed");
    assert_eq!(
        run_options(&dir, 3, UpstreamDefects::Fix),
        first,
        "3 threads differ from 1"
    );
    let want = "7d082bcc0cf2507d87d9028ec8e7544df0163c91e63c986869f103cfa3deca12 fea71a06640beb1e9479a25f3bdae79cecdfcee49743d98c273e062b94c805f9 b6d4a7ad40f87bd1d4f002dd262dbe276b53617443aaf5ba190534988dd4b79a 567f6b472c71c97c995a9d3fda8f7d5159557787d949b9082eca385e955cb03e 4d89edd92e2e247457bd8cd0dc13b1878d15c16ff63d9265dfe97d240a60f679";
    if want != "RECORD" {
        assert_eq!(first.0, want);
    } else {
        eprintln!("GOLDEN-OPTIONS {}", first.0);
    }
}

/// One run of `args` (between the program's name and the three file names) in `dir`: the morph's
/// hash, the standard output (times masked) and standard error, and the exit status.
fn run_args(
    dir: &std::path::Path,
    args: &[&str],
    input: &str,
    threads: usize,
    mode: UpstreamDefects,
) -> (String, String, String, i32) {
    let a = |s: &str| s.as_bytes().to_vec();
    let mut argv: Vec<Vec<u8>> = vec![a("mri_ca_register")];
    argv.extend(args.iter().map(|s| a(s)));
    for f in ["-mask", "brainmask.mgh", input, "atlas.gca", "sch.m3d"] {
        argv.push(a(f));
    }
    let _ = std::fs::remove_file(dir.join("sch.m3d"));
    let out = Buf::default();
    let err = Buf::default();
    let opts = RunOptions {
        mode,
        threads: Some(threads),
        stage: Stage::Full,
        place: Default::default(),
    };
    let status = larmorx_fs_atlas::run(
        &argv,
        Environment::new(),
        &opts,
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    let text = String::from_utf8_lossy(&out.0.lock().unwrap()).into_owned();
    let kept: String = text
        .lines()
        .filter(|l| {
            !(l.contains("tsec")
                || l.contains(" min")
                || l.contains("took")
                || l.starts_with("#VMPC#")
                || l.starts_with("FSRUNTIME@")
                || l.starts_with("Calls to")
                || l.contains("Number of threads"))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let errs = String::from_utf8_lossy(&err.0.lock().unwrap()).into_owned();
    if std::env::var_os("LARMORX_FS_ATLAS_SHOW").is_some() {
        eprintln!("{args:?}\n{kept}\n{errs}");
    }
    (
        sha(&std::fs::read(dir.join("sch.m3d")).unwrap_or_default()),
        kept,
        errs,
        status,
    )
}

/// §4.5's schedule under the options (relay 34 of the spec: items 214 and 215) and FS-1486 (a
/// 16-bit unsigned input): which registrations run, the sub-levels, the blur lines and errors.
#[test]
fn schedule_variants_golden_and_threads() {
    let _cwd = CWD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = Folder::new("sch");
    std::fs::write(dir.join("atlas.gca"), atlas_bytes()).unwrap();
    std::fs::write(dir.join("norm.mgh"), volume_bytes(false)).unwrap();
    std::fs::write(dir.join("norm16.mgh"), volume_bytes_of(false, true)).unwrap();
    std::fs::write(dir.join("brainmask.mgh"), volume_bytes(true)).unwrap();
    std::env::set_current_dir(&*dir).unwrap();
    let count = |t: &str, pat: &str| t.lines().filter(|l| l.contains(pat)).count();
    let fix = UpstreamDefects::Fix;
    let mut hashes = Vec::new();
    // (1) without -align-after: registration 1 with t and s, no renormalisation, then 4
    let r = run_args(&dir, &["-levels", "1"], "norm.mgh", 1, fix);
    assert_eq!(r.3, 0);
    assert_eq!(count(&r.1, "Starting GCAMregister()"), 2);
    assert_eq!(count(&r.1, "noneg pre"), 0);
    assert_eq!(count(&r.1, "tol=5.00e-02"), 2, "registration 1 keeps t");
    // one sub-level with one level (item 215)
    assert_eq!(count(&r.1, "l_jacobian="), 2);
    hashes.push(r.0.clone());
    // (2) -NONEG 2: registrations 2 and 3 not run; -LABEL 0: no registration 4; -S 0: no blur
    let r = run_args(
        &dir,
        &[
            "-align-after",
            "-levels",
            "2",
            "-NONEG",
            "2",
            "-LABEL",
            "0",
            "-S",
            "0",
        ],
        "norm.mgh",
        1,
        fix,
    );
    assert_eq!(r.3, 0);
    assert_eq!(count(&r.1, "Starting GCAMregister()"), 1);
    assert_eq!(count(&r.1, "Morphing with label term"), 0);
    assert_eq!(count(&r.1, "blurring input image"), 0);
    assert_eq!(
        count(&r.1, "l_jacobian="),
        2,
        "-S 0: one sub-level per level"
    );
    assert_eq!(count(&r.2, "label assignment complete"), 2);
    hashes.push(r.0.clone());
    // (3) -A 16 -tol 0.1 with -align-after: registrations 1 and 2 from 16 averages, 3 and 4 from
    // 256, registration 3's tol 0.25
    let r = run_args(
        &dir,
        &["-align-after", "-levels", "2", "-A", "16", "-tol", "0.1"],
        "norm.mgh",
        3,
        fix,
    );
    assert_eq!(r.3, 0);
    assert_eq!(count(&r.1, "avgs=16,"), 4);
    assert_eq!(count(&r.1, "avgs=256,"), 4);
    assert_eq!(count(&r.1, "tol=5.00e-01"), 4);
    assert_eq!(count(&r.1, "tol=1.00e-01"), 4);
    assert_eq!(count(&r.1, "tol=2.50e-01"), 8);
    let again = run_args(
        &dir,
        &["-align-after", "-levels", "2", "-A", "16", "-tol", "0.1"],
        "norm.mgh",
        1,
        fix,
    );
    assert_eq!(again.0, r.0, "1 thread differs from 3");
    hashes.push(r.0.clone());
    // (4) a 16-bit unsigned input with -B 1, one level: FreeSurfer's refusals under reproduce
    // (three lines for -B and for each registration's blur), the input blurred by default
    let args = ["-align-after", "-levels", "1", "-B", "1"];
    let r = run_args(&dir, &args, "norm16.mgh", 1, UpstreamDefects::Reproduce);
    assert_eq!(r.3, 0);
    assert_eq!(
        count(&r.2, "MRIconvolve1d: unsupported dst pixel format 10"),
        15
    );
    hashes.push(r.0.clone());
    let r = run_args(&dir, &args, "norm16.mgh", 1, fix);
    assert_eq!(r.3, 0);
    assert_eq!(count(&r.2, "MRIconvolve1d"), 0);
    hashes.push(r.0.clone());
    let got = hashes.join(" ");
    let want = "aafc6b1c7e31e95a4afa20f93ce4638ea2cd89941c0575aab4731625f439975e 0fb5681781691cde2c11dbe8e32864e8698c1ef458c41b98a93f59146e3bf51b e94e6db57c8fa6f412388fc288ea9465b9d8c2448c94c9537c566fb5d0159538 b485ea692799e9404cb8adcd27f062684a823d0d28e037665dafb1209f836053 a8bcb6054a9bcee0b25b5b61bd4247df222a4f216add308e10bf76975bdc310e";
    if want != "RECORD" {
        assert_eq!(got, want);
    } else {
        eprintln!("GOLDEN-SCHEDULE {got}");
    }
}

/// The options that recon-all does not use and that change the way the nodes go, each run at 1 and 3 threads: the other
/// terms, the labels taken anew, an earlier morph, a registration of the white matter first, compressed nodes, the
/// structures moved one by one; a volume in place of the morph's file.
#[test]
fn rare_options_golden_and_threads() {
    let _cwd = CWD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = Folder::new("rare");
    std::fs::write(dir.join("atlas.gca"), atlas_bytes()).unwrap();
    std::fs::write(dir.join("norm.mgh"), volume_bytes(false)).unwrap();
    std::fs::write(dir.join("brainmask.mgh"), volume_bytes(true)).unwrap();
    std::env::set_current_dir(&*dir).unwrap();
    let fix = UpstreamDefects::Fix;
    let mut hashes = Vec::new();
    for (k, options) in [
        "-MAP 0.5 -DIST 1 -area 1 -LIKELIHOOD 0.3 -levels 1 -N 3",
        "-RELABEL 1 -RELABEL_AVGS 64 -levels 2 -N 2 -WM",
        "-L first.m3d identity.nofile -levels 2 -N 3 -FIXED -A 4 -uncompress",
        "-align -no-re-init -secondpassrenorm -GSMOOTH 2 -levels 1 -N 2",
    ]
    .iter()
    .enumerate()
    {
        let args: Vec<&str> = options.split(' ').collect();
        let one = run_args(&dir, &args, "norm.mgh", 1, fix);
        assert_eq!(one.3, 0, "{options}: {}", one.2);
        assert_ne!(one.0, sha(b""), "{options}");
        hashes.push(one.0.clone());
        if k == 0 {
            std::fs::copy(dir.join("sch.m3d"), dir.join("first.m3d")).unwrap();
        }
        let three = run_args(&dir, &args, "norm.mgh", 3, fix);
        assert_eq!(three.0, one.0, "{options}: 3 threads differ from 1");
        assert_eq!(three.1, one.1, "{options}: 3 threads tell other lines");
    }
    // recorded on Linux x64 (relay 49)
    let want = "454b31ed8a3a391493eaceef937041e955765ff2afccb60e52ca04447e6b52d2 c2243c6d9669f7bea830057118f6ec89ae1fac968fdbd9e351e2620a489329e9 87d5683026d425e60538d7a5a28e8b5220911a948faf47d648d72c5b45065028 9f28d60fcdfa235801a6bddef4daf9f9136275e9be43c0c6f9ef7a6fa69dc3b3";
    assert_eq!(hashes.join(" "), want);
}

/// The searched ways of `-align` without `-no-re-init` and of `-bigventricles` (§4.13, §4.14), with FreeSurfer's
/// defects and without: the morphs, the ventricles found, and the squeezed nodes' relief from a tight ratio.
#[test]
fn searched_starts_golden_and_threads() {
    let _cwd = CWD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = Folder::new("start");
    let classes = [
        (0, 2.0),
        (2, 105.0),
        (4, 30.0),
        (11, 70.0),
        (43, 30.0),
        (50, 70.0),
    ];
    let mut head = volume_bytes(false);
    for (i, v) in head[284..284 + 4096].iter_mut().enumerate() {
        let i = i as i32;
        let [x, y, z] = [i % 16, i / 16 % 16, i / 256];
        *v = match () {
            _ if *v == 0 => 0,
            _ if in_a_ventricle([x, y, z], 1, 2) => 28 + ((x * 7 + y * 5 + z * 3) % 5) as u8,
            _ if (3..13).contains(&x) && (3..13).contains(&y) => 68 + ((x + z * 5) % 6) as u8,
            _ => 100 + ((x * 5 + y + z * 11) % 13) as u8,
        };
    }
    std::fs::write(dir.join("brainmask.mgh"), volume_bytes(true)).unwrap();
    std::env::set_current_dir(&*dir).unwrap();
    let mut hashes = Vec::new();
    let usual = (atlas_bytes(), volume_bytes(false));
    let with_plexus: Vec<(i32, f32)> = (classes.iter().copied())
        .chain([(31, 45.0), (63, 45.0)])
        .collect();
    let placed = (
        atlas_bytes_of(&with_plexus, ventricles_and_plexus_at),
        head.clone(),
    );
    let ventricles = (atlas_bytes_of(&classes, ventricles_at), head);
    std::fs::write(
        dir.join("placed.lta"),
        "type      = 0\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n1.03 0.05 0.0 -0.4\n-0.05 0.97 0.02 0.7\n0.0 -0.02 1.01 0.3\n0 0 0 1\n",
    )
    .unwrap();
    for ((atlas, head), options) in [
        (&usual, "-align -levels 2 -N 2"),
        (&usual, "-uncompress -rthresh 0.97 -levels 1 -N 0 -FIXED"),
        (&ventricles, "-bigventricles -MIN_AVGS 1024 -levels 1 -N 1"),
        // (the voxels follow the affine, the nodes their moves)
        (
            &placed,
            "-bigventricles -MIN_AVGS 4096 -levels 1 -N 0 -T placed.lta",
        ),
    ] {
        std::fs::write(dir.join("atlas.gca"), atlas).unwrap();
        std::fs::write(dir.join("norm.mgh"), head).unwrap();
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            let args: Vec<&str> = options.split(' ').collect();
            let one = run_args(&dir, &args, "norm.mgh", 1, mode);
            assert_eq!(one.3, 0, "{options}: {}", one.2);
            assert_ne!(one.0, sha(b""), "{options}");
            let found = std::fs::read(dir.join("v.mgz")).unwrap_or_default();
            hashes.push(format!("{} {}", one.0, sha(one.1.as_bytes())));
            if mode == UpstreamDefects::Reproduce {
                continue;
            }
            let three = run_args(&dir, &args, "norm.mgh", 3, mode);
            assert_eq!(three.0, one.0, "{options}: 3 threads differ from 1");
            assert_eq!(three.1, one.1, "{options}: 3 threads tell other lines");
            assert_eq!(
                std::fs::read(dir.join("v.mgz")).unwrap_or_default().len(),
                found.len()
            );
        }
    }
    // recorded on Linux x64 (relay 50)
    let want = [
        "7bc94f49d0a466b8117abcb1994bab6fbc36b69047749451846b571509c40c85 09d9466a763f4739dc2b626fc56f751b1cc5e620033cccfb43fc4ced8284069b",
        "1907baf854f951ef016096c8959bbd53bcaf8808a1e2271c5b42f518c9e45bb3 da7e175be64c3b3d1ca7c06221a15850bbb52538cc8d9179c130bb603d2ec2a5",
        "00b26d77f52a0faff3d8f5815176a748e87921982276fb6e12ef77d24747c829 13cdc3025d86ae0aae018d1d67c18a1669a5257feaacf87e498e305beaf23626",
        "00b26d77f52a0faff3d8f5815176a748e87921982276fb6e12ef77d24747c829 13cdc3025d86ae0aae018d1d67c18a1669a5257feaacf87e498e305beaf23626",
        "bd3800e3f4f6d17b9b5805edbadb063f177c08936b93dbb4457943b8225aa835 16935235be1c0f258824f3b28acf28202eb0ba3c22095c6b25fe5e4f60dd0df2",
        "873a57966d1c7805faee2bac9aaaf73fd5d6a803eda8d713644d1bca50d662b5 09028a5544dffc1c7eeca3791670e6e529b6b695168ea52a6294f271acf12b86",
        // (the voxels follow the affine)
        "ec812495ffe5ffd3c35bddddd68df434f476ff1b22bf4324bc05e3f3b3fddb2f 4576e46f5c8a1e314014650d8821d37acca4ef1fa16bff8a6e8091a6703721fb",
        "92239f7431de658c7905e4d8841708cf9a841553c6b1d81feae84cfe136758aa f609a64a42df054afe3485a0f1cf5f3448b134c08916cbe78513efa8f3fef2b7",
    ];
    assert_eq!(hashes, want);
}

/// Every name whole, as the system writes it: the label intensities and the log take the output's name without its
/// folders and lie where the program runs, the morph where its name says.
#[test]
fn whole_names() {
    let dir = Folder::new("whole");
    let (inputs, runs) = (dir.join("the inputs"), dir.join("where it runs"));
    std::fs::create_dir_all(&inputs).unwrap();
    std::fs::create_dir_all(&runs).unwrap();
    std::fs::write(inputs.join("atlas.gca"), atlas_bytes()).unwrap();
    std::fs::write(inputs.join("norm.mgh"), volume_bytes(false)).unwrap();
    let whole = |name: &str| larmorx_fs_core::env::os_bytes(inputs.join(name).as_os_str());
    let mut argv: Vec<Vec<u8>> = "mri_ca_register -align-after -levels 1 -N 1"
        .split(' ')
        .map(|s| s.as_bytes().to_vec())
        .collect();
    argv.extend(["norm.mgh", "atlas.gca", "out.v1.m3z"].map(whole));
    let out = Buf::default();
    let opts = RunOptions {
        mode: UpstreamDefects::Fix,
        threads: Some(2),
        stage: Stage::Full,
        place: Place(Some(runs.clone())),
    };
    let sink = || Box::new(Buf::default());
    let status = larmorx_fs_atlas::run(
        &argv,
        Environment::new(),
        &opts,
        Box::new(out.clone()),
        sink(),
    );
    let text = String::from_utf8_lossy(&out.0.lock().unwrap()).into_owned();
    assert_eq!(status, 0, "{text}");
    assert!(text.contains("\nlogging results to out.v1.log\n"), "{text}");
    assert!(inputs.join("out.v1.m3z").is_file());
    assert!(runs.join("out.v1.label_intensities.txt").is_file());
}
