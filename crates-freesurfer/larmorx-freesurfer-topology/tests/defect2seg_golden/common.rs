// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `defect2seg`, shared by the test (`tests/defect2seg_golden.rs`) and the
//! example `fs_defect2seg_golden`, which writes the same inputs for the official script
//! (`validation/probes/fs-defect2seg/prog.py`). The inputs: a stand-in `FREESURFER_HOME` (its
//! build stamp), a subject `sd/subj` with two surfaces tessellated from 32^3 volumes, their defect
//! numbers (a curvature file of integers), `mri/orig.mgz` and a segmentation for the cortex
//! labels, made with integer arithmetic (`mri_label2label`'s golden helpers); a second subject
//! `sd/nolab` without a label folder. Every case runs in a fresh copy of the inputs, with
//! `FREESURFER_SEED=1234` (the defect segmentation's colour table draws random colours: FS-04),
//! the C locale and UTC; its canonical text holds the exit status, both streams and every file
//! the run wrote or removed, what varies from run to run masked (the case's folder, the
//! temporary folder's name, dates, run times, the process number, `uname -a`, the `#VMPC#`
//! peaks, larmorx's notices).

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_mri::mri::{MRI_INT, MRI_UCHAR};
use sha2::{Digest, Sha256};

#[path = "../mri_label2label_golden/common.rs"]
mod l2l;

/// The stand-in installation's build stamp (FreeSurfer 8.2.0's text).
pub const BUILD_STAMP: &str = "freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45\n";

/// One case: the arguments, and the environment's changes (`None`: the variable unset).
pub struct Case {
    pub args: Vec<String>,
    pub env: Vec<(&'static str, Option<&'static str>)>,
}

const S: &str = "sd/subj";
const LS: &str = "sd/subj/surf/lh.orig.nofix";
const LD: &str = "sd/subj/surf/lh.defect_labels";
const RS: &str = "sd/subj/surf/rh.orig.nofix";
const RD: &str = "sd/subj/surf/rh.defect_labels";
const T: &str = "sd/subj/mri/orig.mgz";

/// The cases: recon-all's call and `--s`'s forms, the explicit form, every option, message and
/// failure the script has.
pub fn cases() -> Vec<Case> {
    let c = |args: &[&str]| Case {
        args: args.iter().map(|w| (*w).to_owned()).collect(),
        env: Vec::new(),
    };
    let e = |args: &[&str], env: Vec<(&'static str, Option<&'static str>)>| Case {
        args: args.iter().map(|w| (*w).to_owned()).collect(),
        env,
    };
    vec![
        // 0: recon-all's call
        c(&["--s", "subj", "--cortex"]),
        c(&["--s", "subj"]),
        c(&["--subject", "subj", "--lh-only", "--cortex"]),
        c(&["--s", "subj", "--rh-only"]),
        c(&[
            "--s",
            "subj",
            "--rh-only",
            "--lh-only",
            "--cortex",
            "--no-cortex",
        ]),
        // 5: the explicit form, both hemispheres, the right merged into the left's output
        c(&[
            "--o",
            "out/seg.mgz",
            "--t",
            T,
            "--lh",
            LS,
            LD,
            "lh.pts",
            "100",
            "--rh",
            RS,
            RD,
            "rh.pts",
            "200",
        ]),
        c(&["--o", "seg2.mgz", "--t", T, "--rh", RS, RD, "rh2.pts", "7"]),
        // 7: FS-1503: --cortex without --s
        c(&[
            "--o", "seg3.mgz", "--t", T, "--lh", LS, LD, "lh3.pts", "1", "--cortex",
        ]),
        // FS-1508: --log and --nolog with --s
        c(&["--s", "subj", "--log", "mylog.txt"]),
        c(&["--s", "subj", "--nolog"]),
        // 10: the temporary folder kept, given, given and removed
        c(&[
            "--o",
            "seg4.mgz",
            "--t",
            T,
            "--lh",
            LS,
            LD,
            "lh4.pts",
            "1",
            "--nolog",
            "--nocleanup",
        ]),
        c(&[
            "--o", "seg5.mgz", "--t", T, "--lh", LS, LD, "lh5.pts", "1", "--tmp", "mytmp",
        ]),
        c(&[
            "--o",
            "seg6.mgz",
            "--t",
            T,
            "--lh",
            LS,
            LD,
            "lh6.pts",
            "1",
            "--tmpdir",
            "mytmp2",
            "--cleanup",
        ]),
        // a log in a missing folder
        c(&[
            "--o",
            "seg7.mgz",
            "--t",
            T,
            "--lh",
            LS,
            LD,
            "lh7.pts",
            "1",
            "--log",
            "logs/x.log",
        ]),
        // FS-1506: --sd
        c(&["--sd", "sd", "--s", "subj", "--rh-only"]),
        // 15: the checks
        c(&["--s", "nosuch"]),
        c(&["--o", "x.mgz", "--t", T]),
        c(&["--o", "x.mgz", "--lh", LS, LD, "x.pts", "1"]),
        c(&[
            "--o",
            "x.mgz",
            "--t",
            "missing.mgz",
            "--lh",
            LS,
            LD,
            "x.pts",
            "1",
        ]),
        c(&["--o", "x.mgz", "--t", T, "--lh", "nosurf", LD, "x.pts", "1"]),
        // 20: no output
        c(&["--t", T, "--lh", LS, LD, "x.pts", "1"]),
        // the options' words (FS-1507), an unknown flag, the usage, the help, the version
        c(&["--lh", LS, LD, "x.pts"]),
        c(&["--o"]),
        c(&["--o", "x.mgz", "--bogus", "1"]),
        c(&[]),
        // 25
        c(&["--help"]),
        c(&["--version"]),
        // FS-1274: an argument holding -version
        c(&[
            "--o",
            "x-version.mgz",
            "--t",
            T,
            "--lh",
            LS,
            LD,
            "v.pts",
            "1",
        ]),
        // the environment: no SUBJECTS_DIR with --s, without --s (FS-1505), no FREESURFER_HOME,
        // FS_GII, PBS_JOBID
        e(&["--s", "subj"], vec![("SUBJECTS_DIR", None)]),
        e(
            &["--o", "seg8.mgz", "--t", T, "--lh", LS, LD, "lh8.pts", "1"],
            vec![("SUBJECTS_DIR", None)],
        ),
        // 30
        e(&["--s", "subj"], vec![("FREESURFER_HOME", None)]),
        e(&["--s", "subj"], vec![("FS_GII", Some(".x"))]),
        e(
            &["--s", "subj", "--lh-only"],
            vec![("PBS_JOBID", Some("42"))],
        ),
        // a step that fails: the defect numbers of the other hemisphere (another vertex count);
        // a point set in a missing folder (FS-1400: FreeSurfer's program ends with status 0)
        c(&["--o", "seg9.mgz", "--t", T, "--lh", LS, RD, "lh9.pts", "1"]),
        c(&[
            "--o",
            "seg10.mgz",
            "--t",
            T,
            "--rh",
            RS,
            RD,
            "nodir/rh.pts",
            "3",
        ]),
        // 35: the cortex label in a missing folder; the output's folder under a file
        c(&["--s", "nolab", "--cortex", "--lh-only"]),
        c(&["--o", "afile/x.mgz", "--t", T, "--lh", LS, LD, "x.pts", "1"]),
    ]
}

/// The common environment of every case (the case's own changes after).
pub fn base_env(dir: &Path) -> Vec<(String, String)> {
    let d = dir.to_string_lossy().into_owned();
    vec![
        ("FREESURFER_HOME".into(), format!("{d}/fsh")),
        ("SUBJECTS_DIR".into(), "sd".into()),
        ("HOME".into(), d),
        ("LC_ALL".into(), "C".into()),
        ("LANG".into(), "C".into()),
        ("TZ".into(), "UTC".into()),
        ("USER".into(), "golden".into()),
        ("FS_DISABLE_LANG".into(), "1".into()),
        ("OMP_NUM_THREADS".into(), "1".into()),
        ("FREESURFER_SEED".into(), "1234".into()),
    ]
}

/// The defect number of vertex `v`: 1, 2, 2, -, -, 4, -, 3 by `v` mod 13, else 0.
fn defect(v: usize) -> f32 {
    match v % 13 {
        0 => 1.0,
        1 | 2 => 2.0,
        5 => 4.0,
        7 => 3.0,
        _ => 0.0,
    }
}

/// Writes the inputs into `dir`.
pub fn write_inputs(dir: &Path) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    std::fs::create_dir_all(dir.join("fsh")).expect("a folder");
    std::fs::write(dir.join("fsh/build-stamp.txt"), BUILD_STAMP).expect("written");
    for f in ["surf", "mri", "label", "scripts"] {
        std::fs::create_dir_all(dir.join(S).join(f)).expect("a folder");
    }
    let lh = |x, y, z| {
        if l2l::d2(x, y, z, (16, 16, 16)) < 400 {
            255
        } else {
            0
        }
    };
    let rh = |x, y, z| {
        if l2l::d2(x, y, z, (15, 17, 16)) < 324 {
            255
        } else {
            0
        }
    };
    let mut v = l2l::volume(&mut g, MRI_UCHAR, &lh);
    l2l::write_mri(&mut g, &mut v, &dir.join("lh.mgz"));
    let mut v = l2l::volume(&mut g, MRI_UCHAR, &rh);
    l2l::write_mri(&mut g, &mut v, &dir.join("rh.mgz"));
    l2l::tessellate(dir, &["lh.mgz", "255", LS]);
    l2l::tessellate(dir, &["rh.mgz", "255", RS]);
    for (surf, def) in [(LS, LD), (RS, RD)] {
        let n = l2l::positions(&mut g, &dir.join(surf)).len();
        std::fs::write(dir.join(def), l2l::curv(n, 0, &|v| defect(v))).expect("written");
    }
    let mut t = l2l::volume(&mut g, MRI_UCHAR, &|x, y, z| (x + 2 * y + 3 * z) % 11);
    l2l::write_mri(&mut g, &mut t, &dir.join(T));
    // the segmentation of the cortex labels: white matter, cortex, a ventricle, putamen and
    // thalamus blobs (mri_label2label's golden segmentation)
    let aseg = |x, y, z| {
        let r = l2l::d2(x, y, z, (16, 16, 16));
        if r < 16 {
            4
        } else if l2l::d2(x, y, z, (22, 16, 22)) < 36 {
            12
        } else if l2l::d2(x, y, z, (10, 20, 16)) < 25 {
            10
        } else if l2l::d2(x, y, z, (16, 26, 12)) < 12 {
            25
        } else if r < 256 {
            2
        } else if r < 576 {
            3
        } else {
            0
        }
    };
    let mut m = l2l::volume(&mut g, MRI_INT, &aseg);
    l2l::write_mri(&mut g, &mut m, &dir.join(S).join("mri/aseg.presurf.mgz"));
    // a subject without a label folder
    for f in ["surf", "mri", "scripts"] {
        std::fs::create_dir_all(dir.join("sd/nolab").join(f)).expect("a folder");
    }
    for f in [
        "surf/lh.orig.nofix",
        "surf/lh.defect_labels",
        "mri/orig.mgz",
        "mri/aseg.presurf.mgz",
    ] {
        std::fs::copy(dir.join(S).join(f), dir.join("sd/nolab").join(f)).expect("a copy");
    }
    std::fs::write(dir.join("afile"), "a file\n").expect("written");
}

/// Every file and folder under `dir` (relative names with `/`), sorted.
pub fn walk(dir: &Path) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let rel = p
                .strip_prefix(dir)
                .expect("under the folder")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let is_dir = p.is_dir();
            if is_dir {
                stack.push(p);
            }
            out.push((rel, is_dir));
        }
    }
    out.sort();
    out
}

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The inputs' digests (relative name -> SHA-256; folders `dir`).
pub fn input_digests(dir: &Path) -> Vec<(String, String)> {
    walk(dir)
        .into_iter()
        .map(|(r, is_dir)| {
            let d = if is_dir {
                "dir".to_owned()
            } else {
                sha(&std::fs::read(dir.join(&r)).expect("an input"))
            };
            (r, d)
        })
        .collect()
}

/// Copies `from` into `to` (a new folder).
pub fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for (r, is_dir) in walk(from) {
        if is_dir {
            std::fs::create_dir_all(to.join(&r)).expect("a folder");
        } else {
            if let Some(p) = to.join(&r).parent() {
                std::fs::create_dir_all(p).expect("a folder");
            }
            std::fs::copy(from.join(&r), to.join(&r)).expect("a copy");
        }
    }
}

/// The case folder's names in texts: as given and physical, longest first.
pub fn folders(dir: &Path) -> Vec<String> {
    let mut f = vec![dir.to_string_lossy().into_owned()];
    if let Ok(c) = std::fs::canonicalize(dir) {
        let s = c.to_string_lossy().into_owned();
        let s = s.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(s);
        f.push(s);
    }
    if cfg!(windows) {
        let more: Vec<String> = f.iter().map(|s| s.replace('\\', "/")).collect();
        f.extend(more);
    }
    f.sort_by_key(|s| std::cmp::Reverse(s.len()));
    f.dedup();
    f
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Whether `s` is `date`'s text in the C locale (`Sun Dec 20 05:56:07 UTC 2026`).
fn is_date(s: &str) -> bool {
    let w: Vec<&str> = s.split_whitespace().collect();
    w.len() == 6
        && DAYS.contains(&w[0])
        && MONTHS.contains(&w[1])
        && w[2].chars().all(|c| c.is_ascii_digit())
        && w[3].len() == 8
        && w[3].matches(':').count() == 2
        && w[5].len() == 4
        && w[5].chars().all(|c| c.is_ascii_digit())
}

/// `tmp.` and six letters or digits (`fs_temp_dir`'s names) as `tmp.<R>`.
fn mask_temp_names(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    while i < b.len() {
        if t[i..].starts_with("tmp.")
            && b.len() >= i + 10
            && b[i + 4..i + 10].iter().all(|c| c.is_ascii_alphanumeric())
            && (b.len() == i + 10 || !b[i + 10].is_ascii_alphanumeric())
        {
            out.push_str("tmp.<R>");
            i += 10;
        } else {
            let c = t[i..].chars().next().expect("a char");
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// A text with what varies masked; `bin` the official installation's `bin` folder (the official
/// script's `$0`), `uname` the system's `uname -a`.
pub fn mask_text(text: &str, folders: &[String], uname: &str, bin: &str) -> String {
    let mut t = text.replace("\r\n", "\n");
    if !uname.is_empty() {
        t = t.replace(uname, "<uname>");
    }
    if !bin.is_empty() {
        t = t.replace(bin, "<FSBIN>");
    }
    for f in folders {
        t = t.replace(f.as_str(), "<D>");
    }
    t = t.replace("<D>/fsh/bin", "<FSBIN>");
    if cfg!(windows) {
        t = t.replace('\\', "/");
    }
    let mut lines = String::new();
    for l in t.split_inclusive('\n') {
        let body = l.trim_end_matches('\n');
        if body.starts_with("larmorx: ") {
            continue;
        }
        let masked = if is_date(body) {
            "<date>".to_owned()
        } else if body.starts_with("Started at ") {
            "Started at <date> ".to_owned()
        } else if body.starts_with("Ended   at ") {
            "Ended   at <date>".to_owned()
        } else if let Some(k) = body.find("-Run-Time-") {
            let space = body[k..].find(' ').map_or(body.len(), |s| k + s);
            format!("{} <n>", &body[..space])
        } else if body.starts_with("pid ") {
            "pid <n>".to_owned()
        } else if let Some(rest) = body.strip_prefix("#VMPC# ") {
            let prog = rest.split(' ').next().unwrap_or("");
            format!("#VMPC# {prog} <n>")
        } else {
            body.to_owned()
        };
        lines.push_str(&masked);
        if l.ends_with('\n') {
            lines.push('\n');
        }
    }
    mask_temp_names(&lines)
}

/// The files the run wrote or removed: each new or changed file (its masked name and digest; a
/// log's masked text), each new folder, each input gone; sorted.
pub fn tree(
    dir: &Path,
    inputs: &[(String, String)],
    folders: &[String],
    uname: &str,
    bin: &str,
) -> String {
    let mut rows = Vec::new();
    let now = walk(dir);
    for (r, is_dir) in &now {
        let before = inputs.iter().find(|(n, _)| n == r).map(|(_, d)| d.as_str());
        let name = mask_temp_names(r);
        if *is_dir {
            if before.is_none() {
                rows.push(format!("{name}/ new folder"));
            }
            continue;
        }
        let bytes = std::fs::read(dir.join(r)).unwrap_or_default();
        let d = sha(&bytes);
        if before == Some(d.as_str()) {
            continue;
        }
        let digest = if r.ends_with(".log") || r.ends_with(".txt") {
            let t = mask_text(&String::from_utf8_lossy(&bytes), folders, uname, bin);
            format!("text {}", sha(t.as_bytes()))
        } else {
            format!("bytes {d}")
        };
        rows.push(format!("{name} {digest}"));
    }
    for (r, _) in inputs {
        if !now.iter().any(|(n, _)| n == r) {
            rows.push(format!("{r} gone"));
        }
    }
    rows.sort();
    rows.join("\n")
}

/// A run's canonical text.
#[allow(clippy::too_many_arguments)]
pub fn outcome(
    dir: &Path,
    inputs: &[(String, String)],
    status: u8,
    out: &[u8],
    err: &[u8],
    uname: &str,
    bin: &str,
) -> String {
    let fs = folders(dir);
    format!(
        "status {status}\n--out\n{}\n--err\n{}\n--files\n{}\n",
        mask_text(&String::from_utf8_lossy(out), &fs, uname, bin),
        mask_text(&String::from_utf8_lossy(err), &fs, uname, bin),
        tree(dir, inputs, &fs, uname, bin)
    )
}

/// The environment of case `case` in `dir`.
pub fn case_env(dir: &Path, case: &Case) -> Environment {
    let mut env: Vec<(String, String)> = base_env(dir);
    for (k, v) in &case.env {
        env.retain(|(n, _)| n != k);
        if let Some(v) = v {
            env.push(((*k).to_owned(), (*v).to_owned()));
        }
    }
    Environment::from_pairs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
}

/// Runs case `k` with the port in a fresh copy (`<root>/case-<k>`) of the inputs in `<root>/in`
/// (`inputs` their digests): its canonical text.
pub fn run_case(
    root: &Path,
    inputs: &[(String, String)],
    k: usize,
    mode: UpstreamDefects,
    threads: usize,
) -> String {
    let case = cases().swap_remove(k);
    let dir: PathBuf = root.join(format!("case-{k}"));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("removed");
    }
    copy_tree(&root.join("in"), &dir);
    let settings = Settings {
        threads,
        mode,
        env: case_env(&dir, &case),
        dir: Some(dir.clone()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = larmorx_freesurfer_topology::defect2seg::main::run(
        &case.args, &settings, &mut out, &mut err,
    );
    let uname = larmorx_freesurfer_volumes::script::uname_a(&settings.env);
    let text = outcome(&dir, inputs, status, &out, &err, &uname, "");
    let _ = std::fs::remove_dir_all(&dir);
    text
}

/// The default's texts of `--s subj` with and without `FREESURFER_HOME` (FS-2023), without the lines that
/// hold the script's own name (its folder's with it) and the log's digest.
pub fn with_and_without_installation() -> [String; 2] {
    let root = tempfile::tempdir().expect("a folder");
    write_inputs(&root.path().join("in"));
    let inputs = input_digests(&root.path().join("in"));
    let run = |without: bool| {
        let k = cases()
            .iter()
            .position(|c| {
                c.args == ["--s", "subj"]
                    && c.env.len() == usize::from(without)
                    && c.env.iter().all(|e| e.0 == "FREESURFER_HOME")
            })
            .expect("the case");
        let text = run_case(root.path(), &inputs, k, UpstreamDefects::Fix, 1);
        let own = |l: &&str| l.contains("defect2seg --s subj") || l.contains(".log text ");
        let rest: Vec<&str> = text.lines().filter(|l| !own(l)).collect();
        rest.join("\n")
    };
    [run(false), run(true)]
}

/// The digest of every case's canonical text with `mode` on `threads` threads.
pub fn cases_digest(mode: UpstreamDefects, threads: usize) -> String {
    let root = tempfile::tempdir().expect("a folder");
    write_inputs(&root.path().join("in"));
    let inputs = input_digests(&root.path().join("in"));
    let mut h = Sha256::new();
    for k in 0..cases().len() {
        let text = run_case(root.path(), &inputs, k, mode, threads);
        h.update(format!("case {k}\n{text}"));
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
