// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of this crate's small programs (`talairach_afd`, `mri_matrix_multiply`,
//! `avi2talxfm`, `extract_talairach_avi_QA.awk`, `fs_temp_dir`): small text files written here (a
//! training set of nine numbers, transforms, a registration log), two small volumes for
//! `avi2talxfm`; each case's status, streams and files. Shared by the test `classic_small_golden`
//! and the example `fs_classic_small_golden`, with which
//! `validation/probes/fs-classic-small/check.py --golden` runs FreeSurfer's programs on the same
//! inputs.
#![allow(dead_code)]

use std::fmt::Write as _;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_classic::PROGRAMS;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_UCHAR, mri_alloc};

/// The cases: the program, its arguments.
pub const CASES: &[(&str, &[&str])] = &[
    ("talairach_afd", &["-xfm", "good.xfm", "-afd", "afd", "-V"]),
    (
        "talairach_afd",
        &["-xfm", "odd.xfm", "-afd", "afd", "-T", "0.5"],
    ),
    ("talairach_afd", &["-xfm", "good.xfm", "-afd", "nosuch"]),
    ("talairach_afd", &["-z"]),
    (
        "mri_matrix_multiply",
        &[
            "-v", "-im", "a.dat", "-iim", "b.dat", "-om", "o1.dat", "-om", "o1.xfm",
        ],
    ),
    (
        "mri_matrix_multiply",
        &["-im", "good.xfm", "-im", "odd.xfm", "-om", "o2.xfm"],
    ),
    (
        "mri_matrix_multiply",
        &[
            "-fsl", "-bin", "-im", "a.fsl", "-iim", "b.fsl", "-om", "o3.fsl",
        ],
    ),
    (
        "mri_matrix_multiply",
        &["-fsl", "-im", "a.fsl", "-im", "empty.fsl", "-om", "o4.fsl"],
    ),
    ("mri_matrix_multiply", &[]),
    ("avi2talxfm", &["in.mgz", "target.mgz", "b.fsl", "o5.xfm"]),
    ("avi2talxfm", &["in.mgz"]),
    ("extract_talairach_avi_QA.awk", &["avi.log"]),
    ("fs_temp_dir", &["--base", "afd"]),
    ("fs_temp_dir", &["--base", "nosuch"]),
];

/// The files a case can leave.
const OUTPUTS: [&str; 6] = ["o1.dat", "o1.xfm", "o2.xfm", "o3.fsl", "o4.fsl", "o5.xfm"];

/// Writes the inputs into `dir`.
pub fn write_inputs(dir: &Path) {
    let put = |p: &str, t: &str| std::fs::write(dir.join(p), t).expect("an input");
    std::fs::create_dir_all(dir.join("afd")).expect("a folder");
    put(
        "afd/TalairachingMean.adf",
        "# a mean\n1.05 0.01 -0.02\n0.02 1.1 0.1\n0.01 -0.12 1.08\n",
    );
    let mut cov = String::from("# a covariance\n# of nine terms\n");
    for i in 0..9i32 {
        for j in 0..9i32 {
            // whole numbers over 10,000: a diagonal of 12 to 28, one or two beside it
            let v = if i == j {
                12 + 2 * i
            } else {
                2 - (i - j).abs().min(2)
            };
            let _ = write!(cov, "0.{v:04} ");
        }
        cov.push('\n');
    }
    put("afd/TalairachingCovariance.adf", &cov);
    let mut p = String::from("# densities\n# nrows 60\n# label x\n");
    for k in 0..60 {
        let _ = writeln!(p, "0.{:04}", (k * k * 37 + 113 * k) % 9973);
    }
    put("afd/TalairachingProbas.adf", &p);
    let xfm = |rows: &str| {
        format!(
            "MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n{rows};\n"
        )
    };
    put(
        "good.xfm",
        &xfm("1.06 0.02 -0.03 2.5\n0.01 1.09 0.12 -14.25\n0.02 -0.1 1.07 -6"),
    );
    put(
        "odd.xfm",
        &xfm("1.4 0.3 0.1 3\n-0.4 0.8 0.3 7\n0.2 0.3 1.6 -9"),
    );
    let dat = |m: &str| format!("one\n1.5\n2.25\n0.15\n{m}\n0 0 0 1\nround\n");
    put(
        "a.dat",
        &dat("-1 0 0.001 3.25\n0 0.002 -1 -4.5\n0 1 0.003 10"),
    );
    put(
        "b.dat",
        &dat("0.99 0.1 0 1\n-0.1 0.99 0.01 2\n0.002 -0.01 1 3"),
    );
    put("a.fsl", "0.8 0.6 0 5\n-0.6 0.8 0 6\n0 0 1 7\n0 0 0 1\n");
    put("b.fsl", "1.1 0 0.2 -5\n0 1 0 3\n-0.2 0 0.9 1\n0 0 0 1\n");
    put("empty.fsl", "");
    put(
        "avi.log",
        "eta,q 0.5 1.0\n second partial in parameter space\n 1 2 3 4 5 6\n -10 20.5 -30 40 50.5 60\n\
         1 2 3 4 5 6\neta,q   0.98765 13.2\nend\n",
    );
    for (name, n, c) in [
        ("in.mgz", 6, [3.0f32, -7.5, 11.0]),
        ("target.mgz", 8, [0.0, 1.0, -2.0]),
    ] {
        let mut g = Globals::new(UpstreamDefects::Fix);
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let mut m = mri_alloc(&mut g, &mut o, &mut e, n, n, n, MRI_UCHAR).expect("a volume");
        let v = &mut m.vg;
        (v.xsize, v.ysize, v.zsize) = (1.0, 1.5, 2.0);
        (v.x_r, v.x_a, v.x_s) = (-1.0, 0.0, 0.0);
        (v.y_r, v.y_a, v.y_s) = (0.0, 0.0, -1.0);
        (v.z_r, v.z_a, v.z_s) = (0.0, 1.0, 0.0);
        (v.c_r, v.c_a, v.c_s) = (c[0], c[1], c[2]);
        (v.ras_good_flag, v.valid) = (1, 1);
        (v.i_to_r, v.r_to_i) = (None, None);
        mri_write(
            &mut g,
            &mut o,
            &mut e,
            &Environment::default(),
            Some(dir),
            &mut m,
            name,
            None,
            MGZ_INTENT_UNKNOWN,
        )
        .expect("a volume");
    }
}

/// The two streams and the files of a case as the golden hash takes them: larmorx's notices and
/// FreeSurfer's NUL bytes left out, a temporary folder's six random characters masked, the
/// folder's name taken off.
pub fn text_of(dir: &Path, status: i32, out: &str, err: &str) -> String {
    let mut t = format!("status {status}\n{out}--\n");
    for l in err
        .split_inclusive('\n')
        .filter(|l| !l.starts_with("larmorx: "))
    {
        t.push_str(l);
    }
    for f in OUTPUTS {
        if let Ok(b) = std::fs::read(dir.join(f)) {
            let _ = write!(t, "{f}:\n{}", String::from_utf8_lossy(&b));
            std::fs::remove_file(dir.join(f)).expect("an output");
        }
    }
    let t = t.replace('\0', "");
    let mut s = String::new();
    let mut rest = t.as_str();
    while let Some(k) = rest.find("tmp.") {
        // the path before it, up to its line's start or the last blank
        let from = rest[..k].rfind([' ', '\n', '(']).map_or(0, |i| i + 1);
        s.push_str(&rest[..from]);
        s.push_str("<folder>");
        rest = rest.get(k + 10..).unwrap_or("");
    }
    s.push_str(rest);
    s
}

/// Runs case `k` in `dir` (which holds the inputs) with `mode`: its golden text.
pub fn run_case(dir: &Path, k: usize, mode: UpstreamDefects) -> String {
    let (prog, args) = CASES[k];
    let p = PROGRAMS.iter().find(|p| p.name == prog).expect("a program");
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let settings = Settings {
        threads: 1,
        mode,
        // TMPDIR for the case whose --base is no folder: without it the program falls back to /tmp, which
        // Windows need not have (CI's has none on its drive); the text is the same (the folder is masked)
        env: Environment::from_pairs([("FS_TMPDIR", "afd"), ("TMPDIR", "afd")]),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = (p.run)(&args, &settings, &mut out, &mut err);
    text_of(
        dir,
        i32::from(status),
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    )
}

/// Every case's golden text.
pub fn cases_text(dir: &Path, mode: UpstreamDefects) -> String {
    (0..CASES.len())
        .map(|k| format!("case {k}\n{}\n", run_case(dir, k, mode)))
        .collect()
}
