// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of wave 3.5's tcsh scripts (`fsr-getxopts`, `mri_mergelabels`, `vertexvol`,
//! `label-cortex`, `pctsurfcon`): a small subject whose surfaces are the ball of
//! `tests/shared/ball.rs` moved to a sphere, with its volumes, overlays, labels, annotations; label
//! files that are none, expert-options files. The scripts run on them: every option, the failures, the
//! defects. What differs in every run is masked (dates, process numbers, the folder, the machine).
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/golden.rs"]
pub mod golden;
#[path = "../shared/maps.rs"]
mod maps;
#[path = "../shared/subject.rs"]
mod subject;

use golden::{Case, Golden, c};
use larmorx_freesurfer_cortex::scripts;

const ENV: &[(&str, &str)] = &[
    ("OMP_NUM_THREADS", "1"),
    ("USER", "golden"),
    ("HOME", "/nohome"),
    ("SUBJECTS_DIR", "."),
    ("FREESURFER", "own"),
    ("TZ", "UTC0"),
];
const PORT_ENV: &[(&str, &str)] = &[
    ("FREESURFER_HOME", "<case>/home"),
    // (mri_segstats' temporary table: without it /tmp, which GitHub's Windows machines do not have)
    ("TMPDIR", "<case>"),
];
/// What the scripts and the programs they run say of the machine, the folder and the time.
const VOLATILE: &[&str] = &[
    "=uname",
    "*UTC 20",
    "#VMPC#",
    "cd ",
    "cwd ",
    "sysname ",
    "hostname ",
    "machine ",
    "user ",
    "pid ",
    "FREESURFER_HOME ",
    "Label-Cortex-Run-Time",
    "*tmp.pctsurfcon.",
    "*tmpdir.label-cortex.",
    // the script's own file, which the port does not have
    "!rwxr-xr-x",
    "!ls: cannot access",
    "*/bin/label-cortex",
    "*/bin/pctsurfcon",
    "*/bin/fscalc",
    // (vertexvol's and label-cortex's first folder)
    "*/subj/surf",
    "*/nest/surf",
    "*/ready/surf",
    "*/labels/surf",
    // (with the default an absolute name)
    "masking with ",
    "# CreationTime",
    "# sysname",
    "# hostname",
    "# machine",
    "# user",
    "# cwd",
    "# SUBJECTS_DIR",
    "# AnnotationFileTimeStamp",
    "# ColorTable",
    "# InVolFileTimeStamp",
];
/// Besides, `label-cortex`: `fscalc`'s temporary folder, and what `mris_calc` says inside it: its two
/// streams meet through a `tee`, in no fixed order (`fscalc`'s output, whose command line names that
/// folder, is not among the outputs compared: the label made of it is); a whole path in a message.
const LOG: &[&str] = &[
    "!Saving result to",
    "!acking",
    "!  [ ok ]",
    "*/tmp.",
    "*/ERROR:",
];

static LABEL_CORTEX_VOLATILE: [&str; VOLATILE.len() + LOG.len()] = {
    let mut all = [""; VOLATILE.len() + LOG.len()];
    let mut k = 0;
    while k < all.len() {
        all[k] = if k < LOG.len() {
            LOG[k]
        } else {
            VOLATILE[k - LOG.len()]
        };
        k += 1;
    }
    all
};

const fn golden(
    run: golden::Entry,
    cases: fn() -> Vec<Case>,
    fix_cases: fn() -> Vec<Case>,
) -> Golden {
    Golden {
        run,
        env: ENV,
        port_env: PORT_ENV,
        volatile: VOLATILE,
        inputs: write_inputs,
        cases,
        fix_cases,
    }
}

pub const FSR_GETXOPTS: Golden = golden(scripts::fsr_getxopts::run, getxopts_cases, Vec::new);
pub const MRI_MERGELABELS: Golden = golden(scripts::mri_mergelabels::run, merge_cases, Vec::new);
pub const VERTEXVOL: Golden = golden(scripts::vertexvol::run, vertexvol_cases, Vec::new);
pub const LABEL_CORTEX: Golden = Golden {
    volatile: &LABEL_CORTEX_VOLATILE,
    ..golden(scripts::label_cortex::run, label_cortex_cases, Vec::new)
};
pub const PCTSURFCON: Golden = golden(scripts::pctsurfcon::run, pctsurfcon_cases, Vec::new);

fn getxopts_cases() -> Vec<Case> {
    let mut v: Vec<Case> = [
        "mri_em_register",
        "mri_ca_label",
        "mri_x",
        "mri_y",
        "indented",
        "1",
        "01",
        "words",
        "nokey",
        "last",
        "#",
        "user",
        "deep",
        "brace",
    ]
    .iter()
    .map(|k| c(&format!("{k} o1.txt o2.txt o3.txt"), ""))
    .collect();
    v.extend(
        [
            "",
            "a",
            "a gone",
            "mri_em_register o2.txt gone",
            "mri_ca_label o1.txt",
            "a .",
            "a o1.txt -v",
        ]
        .map(|a| c(a, "")),
    );
    v
}

fn merge_cases() -> Vec<Case> {
    let o = |a: &str| c(&format!("{a} -o out.label"), "out.label");
    let mut v = vec![
        o("-i a.label -i b.label"),
        o("-i b.label -i c.label"),
        o("-i a.label -i b.label -i c.label"),
        o("-i a.label"),
        c("-i a.label -i b.label", ""),
        c("", ""),
        o("-i a.label -i gone"),
        o("-d gone"),
        o("-d labels"),
        o("-d odd"),
        c(
            "-d labels/ -i c.label -o new/deep/out.label",
            "new/deep/out.label",
        ),
        o("-d empty -i a.label -i b.label"),
        o("-i odd/blank.label -i a.label"),
        o("-i a.label -i odd/blank.label"),
        o("-i odd/none.label -i a.label"),
        o("-i a.label -i odd/none.label"),
        o("-i odd/word.label -i a.label"),
        o("-i odd/part.label -i a.label"),
        o("-i odd/part.label -i odd/part.label"),
        o("-i odd/two.label -i a.label"),
        o("-i odd/again.label -i a.label"),
        o("-i odd/open.label -i a.label"),
        o("-i odd/match.label -i a.label"),
        o("-i odd/nomatch.label -i a.label"),
        o("-i empty -i a.label"),
        c("-i a.label -i b.label -o a.label", "a.label"),
        c("-i a.label -i b.label -o ./b.label", "b.label"),
        c("-i a.label -i b.label -o a.label/x.label", "a.label"),
        c("-i a.label -i b.label -o labels", ""),
        c("-version", ""),
        c("-i a.label -version", ""),
        c("-foo", ""),
        c("--help", ""),
        o("-i a.label -i b.label").env("-FREESURFER_HOME"),
    ];
    v.extend(["-i", "-o", "-d", "-i a.label -o"].map(|a| c(a, "")));
    v
}

fn vertexvol_cases() -> Vec<Case> {
    let all = "subj/surf/lh.area.mid subj/surf/lh.volume";
    let l = |a: &str| c(&format!("--s subj --lh {a}"), all);
    let gii = "subj/surf/lh.area.mid.gii subj/surf/lh.volume.gii subj/surf/lh.volume.gii.gii";
    let mut v = vec![
        // (a relative SUBJECTS_DIR: FS-1976, `--th3` alone needs it)
        l("--th3"),
        l("--no-th3"),
        l("--no-th3 --th3"),
        c(
            "--s nest --lh",
            "nest/surf/lh.area.mid nest/surf/nest/surf/lh.volume",
        ),
        c("--s nest --lh --o my.vol", "nest/surf/nest/surf/lh.my.vol"),
        c(
            "--s subj --lh --no-th3 --o my.vol",
            "subj/surf/my.vol subj/surf/lh.area.mid",
        ),
        c("--s subj --lh --no-th3 --o my.mgh", "subj/surf/my.mgh"),
        c("--s ready --lh", "ready/surf/lh.area.mid"),
        c("--s ready --lh --no-th3", "ready/surf/lh.volume"),
        c("--s subj --rh", "subj/surf/rh.area.mid"),
        c("--s ./subj/surf/.. --lh --no-th3", all),
        c("--s subj --lh --no-th3", gii).env("FS_GII=.gii"),
        c("--s nobody --lh", ""),
        c("--s labels --lh", ""),
        c("--lh", ""),
        c("--s subj", ""),
        l("--no-th3 --log x --nolog --no-log --tmp t --tmpdir t --nocleanup --cleanup"),
        c("", ""),
        c("--help", ""),
        c("-help", ""),
        c("--version", ""),
        c("--s sub-helper --lh", ""),
        c("--foo x", ""),
        c("--s subj --lh", "").env("-SUBJECTS_DIR"),
        c("--s subj --lh", "").env("-FREESURFER_HOME"),
        c("--s subj --lh", "").env("SUBJECTS_DIR=gone"),
    ];
    v.extend(["--s", "--o", "--log", "--tmp", "--tmpdir"].map(|a| c(a, "")));
    v
}

fn label_cortex_cases() -> Vec<Case> {
    let lh = "subj/label/lh.cortex.label";
    let both = "subj/label/lh.cortex.label subj/label/rh.cortex.label lf.log";
    let s = |a: &str, outputs: &str| c(&format!("--s subj --log lf.log {a}"), outputs);
    let mut v = vec![
        // recon-all's calls (classic, v8)
        s("--lh", &format!("{lh} lf.log")),
        s(
            "--lh --fix-ga --tmpdir t",
            &format!(
                "{lh} lf.log t/lh.cortex-no-ga.label t/gyrus-ambiens.lh.mgz t/lh.gyrus-ambiens.mgz t/lh.white.preaparc.nxyz.mgz t/lh.nx.mask.mgz t/lh.nz.mask.mgz t/lh.gyrus-ambiens.med.label"
            ),
        ),
        s(
            "--rh --fix-ga --tmp t",
            "subj/label/rh.cortex.label lf.log t/rh.nx.mask.mgz t/rh.gyrus-ambiens.med.label",
        ),
        s(
            "--lh --hip-amyg",
            &format!("{lh} subj/label/lh.cortex+hipamyg.label lf.log"),
        ),
        // the options
        s("", both),
        s("--fix-ga --no-fix-ga", both),
        s("--hip-amyg --no-hip-amyg --rh", both),
        s(
            "--lh --fix-ga --thresh 0.9 --tmpdir t",
            &format!("{lh} lf.log t/lh.nx.mask.mgz"),
        ),
        s(
            "--lh --fix-ga --thresh 9 --tmpdir t",
            &format!("{lh} lf.log"),
        ),
        s("--lh --o out --tmpdir t", "out/lh.cortex.label lf.log"),
        c("--s subj --lh --o out --nolog", "out/lh.cortex.label"),
        c("--s subj --lh --nolog --nocleanup --cleanup", lh),
        s(
            "--lh --dontrun --fix-ga --tmpdir t",
            &format!("{lh} lf.log"),
        ),
        s("--lh -no-run --hip-amyg", &format!("{lh} lf.log")),
        s("--lh --no-run --force", "lf.log"),
        c(
            "--s ready --lh --log lf.log",
            "ready/label/lh.cortex.label lf.log",
        ),
        c(
            "--s ready --lh --log lf.log --force-update",
            "ready/label/lh.cortex.label lf.log",
        ),
        c(
            "--s ready --lh --log lf.log --force --no-force --o ready/label",
            "ready/label/lh.cortex.label lf.log",
        ),
        c(
            "--s subj --lh --sd ready/.. --log lf.log",
            &format!("{lh} lf.log"),
        ),
        c("--s subj --lh --log no/lf.log", ""),
        c("--s subj --lh --log subj", ""),
        s("--lh --gii", "lf.log"),
        s(
            "--lh --hip-amyg",
            &format!("{lh} subj/label/lh.cortex+hipamyg.label lf.log"),
        )
        .env("FS_V8_XOPTS=1"),
        s("--lh --hip-amyg", "lf.log").env("FS_V8_XOPTS=1 FREESURFER=none"),
        s("--lh", &format!("{lh} lf.log")).env("-FREESURFER"),
        s("--lh", &format!("{lh} lf.log")).env("PBS_JOBID=12 SLURM_JOB_ID=34"),
        // the failures
        c("--s nobody --lh", ""),
        c("--lh", ""),
        c("--s bare --lh --fix-ga", ""),
        c("--s bare --lh", ""),
        c("--s bare --rh", ""),
        c("", ""),
        c("--help", ""),
        c("--version", ""),
        c("--foo x", ""),
        c("--s subj --lh", "").env("-SUBJECTS_DIR"),
    ];
    v.extend(
        [
            "--o", "--s", "--sd", "--thresh", "--log", "--tmp", "--tmpdir",
        ]
        .map(|a| c(a, "")),
    );
    v
}

fn pctsurfcon_cases() -> Vec<Case> {
    let out = |h: &str, base: &str, ext: &str| {
        format!(
            "subj/surf/{h}.{base}.{ext} subj/stats/{h}.{base}.stats subj/scripts/pctsurfcon.log"
        )
    };
    let lh = out("lh", "w-g.pct", "mgh");
    let s = |a: &str| c(&format!("--s subj --tmpdir t {a}"), &lh);
    let mut v = vec![
        // recon-all's calls
        c("--s subj --lh-only", &lh),
        c("--s subj --rh-only", &out("rh", "w-g.pct", "mgh")),
        // the options
        c(
            "--s subj --tmpdir t",
            &format!(
                "{lh} {} t/lh.wm.mgh t/lh.gm.mgh t/rh.wm.mgh",
                out("rh", "w-g.pct", "mgh")
            ),
        ),
        s("--no-rh --no-mask"),
        s("--no-rh --gm-proj-frac 0.5 --wm-proj-abs 2"),
        s("--no-rh --gm-proj-abs 1 --nearest"),
        s("--no-rh --neg --trilinear"),
        s("--no-rh --nearest --trilin --neg --pos"),
        s("--no-rh --pial --nolog"),
        c(
            "--s subj --tmpdir t --no-rh --b other --mgz",
            &out("lh", "other", "mgz"),
        ),
        c("--s subj --tmpdir t --no-rh --nii.gz --mgh", &lh),
        c("--s subj/ --tmp t --no-rh --fsvol orig", &lh),
        s("--no-rh --mov bold.mgh"),
        c("--mov bold.mgh --reg reg.dat --tmpdir t --no-rh", &lh),
        c("--mov bold.mgh --reg to.lta --tmpdir t --no-rh", &lh),
        c(
            "--reg to.lta --s subj --mov subj/mri/rawavg.mgz --tmpdir t --no-rh",
            &lh,
        ),
        s("--no-rh --no-lh"),
        c(
            "--s subj --no-rh --no-lh --nocleanup",
            "subj/scripts/pctsurfcon.log",
        ),
        c(
            "--s again --tmpdir t --no-rh --no-lh",
            "again/scripts/pctsurfcon.log again/scripts/pctsurfcon.log.old",
        ),
        // the failures
        s("--gm-proj-abs 1 --gm-proj-frac 1"),
        c("--s bare --tmpdir t", ""),
        c("--s bare --tmpdir t --mov bold.mgh", ""),
        c("--s again --tmpdir t --mov bold.mgh", ""),
        c("--s nobody", ""),
        c("--lh-only", ""),
        c("--s subj --mov gone", ""),
        c("--s subj --reg gone", ""),
        c("", ""),
        c("--help", ""),
        c("--version", ""),
        c("--help --version", ""),
        c("--foo x", ""),
        c("--s subj", "").env("-SUBJECTS_DIR"),
        c("--s subj", "").env("-FREESURFER_HOME"),
    ];
    v.extend(
        [
            "--s",
            "--fsvol",
            "--mov",
            "--reg",
            "--b",
            "--gm-proj-frac",
            "--gm-proj-abs",
            "--wm-proj-abs",
            "--tmp",
            "--tmpdir",
        ]
        .map(|a| c(a, "")),
    );
    v
}

/// An MGH volume (`kind` 0 bytes, 1 integers, 3 floats) as wide as the surfaces.
fn mgh(size: f32, kind: i32, value: impl Fn(i32, i32, i32) -> f32) -> Vec<u8> {
    let dims = [16, 15, 16];
    let mut b = Vec::new();
    for v in [1, dims[0], dims[1], dims[2], 1, kind, 0] {
        b.extend_from_slice(&i32::to_be_bytes(v));
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        size, size, size, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.resize(284, 0);
    for s in 0..dims[2] {
        for r in 0..dims[1] {
            for c in 0..dims[0] {
                let v = value(c, r, s);
                match kind {
                    0 => b.push(v as u8),
                    1 => b.extend_from_slice(&(v as i32).to_be_bytes()),
                    _ => b.extend_from_slice(&v.to_be_bytes()),
                }
            }
        }
    }
    b
}

/// That volume's geometry, as a surface's or a transform's file writes it.
fn info(size: f32, name: &str) -> String {
    let e = |x: f32| format!("{x:.15e}").replace('e', "e+");
    let (z, o, m) = (e(0.0), e(1.0), format!("-{}", e(1.0)));
    format!(
        "valid = 1  # volume info valid\nfilename = {name}\nvolume = 16 15 16\nvoxelsize = {s} {s} {s}\n\
         xras   = {m} {z} {z}\nyras   = {z} {z} {m}\nzras   = {z} {o} {z}\ncras   = {z} {z} {z}\n",
        s = e(size)
    )
}

fn write_inputs(dir: &Path) {
    let w = |file: &str, b: &[u8]| {
        let p = dir.join(file);
        std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
        std::fs::write(p, b).expect("written");
    };
    // the expert options
    w(
        "o1.txt",
        b"# comment\nmri_em_register -p .5   -x \"a b\"\nmri_ca_label\nmri_x -a # with hash\nmri_y -s a\nmri_y again\n  indented -q\n1.0 -one\nwords ~ {a,b} x{}y =0x *.txt\nuser ~nobodyhere\ndeep =7\nbrace {a\n",
    );
    w(
        "o2.txt",
        b"mri_em_register -z 3\nmri_ca_label -relabel\n\n\tmri_y\ttabs\t1\n",
    );
    w("o3.txt", b"last -nonl");
    // (the probe's --extra: their results hold the folder, or pass through tcsh's echo, which is
    // Unix's alone)
    w("stack.txt", b"deep =0/z\nslash a\\nb \\t\n-n -n\n");
    w("stack.label", b"a =0/z\n1\n5\n");
    w("slash.label", b"a\\nb \\101\n1\n5\n");
    // the labels
    let label = |who: &str, n: &str, rows: &str| {
        format!("#!ascii label  , from subject {who} vox2ras=TkReg\n{n}\n{rows}").into_bytes()
    };
    let a = label("s", "2", "1  1.0 2.0 3.0 0.5\n2  1.0 2.0 3.0 0.5\n");
    let b = label("t", "1", "7  1.0 2.0 3.0 0.5");
    w("a.label", &a);
    w("b.label", &b);
    w("c.label", &label("u", " 3 ", "1 a\n2 b\n3 c\n"));
    w("labels/one.label", &a);
    w("labels/two.label", &b);
    w("labels/.hidden.label", &a);
    w("labels/other.txt", b"no label");
    w("odd/blank.label", b"");
    w("odd/none.label", b"one line\n");
    w("odd/word.label", b"head\nabc\nx\n");
    w("odd/part.label", b"head\n2.50\nx\ny\n");
    w("odd/two.label", b"head\n-2 4\nx\n");
    w("odd/again.label", b"a {q,r} ~\n1\n5\n");
    w("odd/open.label", b"a {q\n1\n5\n");
    w("odd/match.label", b"a [ab].label q\n1\n5\n");
    w("odd/nomatch.label", b"a [xy].label q\n1\n5\n");
    std::fs::create_dir_all(dir.join("empty")).expect("a folder");
    // the port's installation, and the folder FREESURFER names
    w("home/sources.csh", b"# nothing\n");
    w(
        "home/FreeSurferColorLUT.txt",
        b"0  Unknown  0 0 0 0\n2  Left-Cerebral-White-Matter  245 245 245 0\n",
    );
    w(
        "home/build-stamp.txt",
        b"freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45\n",
    );
    w(
        "own/etc/global-expert-options.v8.txt",
        b"CortexLabelHA\nmri_ca_label -x\n",
    );
    subject(&w);
    let moved = |file: &str, later: bool| {
        let step = std::time::Duration::from_secs(100);
        let now = std::time::SystemTime::now();
        let f = std::fs::File::options()
            .write(true)
            .open(dir.join(file))
            .expect("a file");
        f.set_modified(if later { now + step } else { now - step })
            .expect("its time");
    };
    for h in ["lh", "rh"] {
        moved(&format!("subj/label/{h}.cortex.label"), false);
        moved(&format!("ready/label/{h}.cortex.label"), true);
    }
    moved("ready/surf/lh.area.mid", true);
    moved("ready/surf/lh.volume", true);
}

fn subject(w: &dyn Fn(&str, &[u8])) {
    let (v, f) = ball::boundary(&ball::ball());
    let round = ball::corners(&v, true);
    let n = v.len();
    let whole = |by: f32| {
        let p: Vec<[f32; 3]> = round.iter().map(|p| p.map(|x| x * by)).collect();
        let mut b = ball::triangle_file(&p, &f);
        for x in [2i32, 0, 20] {
            b.extend_from_slice(&x.to_be_bytes());
        }
        b.extend(info(1.0, "../mri/orig.mgz").into_bytes());
        b
    };
    let names = [
        ("unknown", 25, 5, 25),
        ("frontal", 25, 100, 40),
        ("temporal", 100, 25, 0),
        ("insula", 255, 192, 32),
    ];
    let of = |k: usize| [None, Some(1), Some(2), Some(3), Some(0), Some(1)][k % 6];
    let part: Vec<i32> = (1..n as i32).filter(|k| k % 3 != 0).collect();
    // cortex under the surface but for the middle and a pole: white matter, hippocampus, amygdala,
    // a nucleus, the brain stem
    let aseg = |c: i32, r: i32, s: i32| {
        let (x, y, z) = (7 - c, s - 8, 7 - r);
        match (x * x + y * y + z * z, x, z) {
            (_, 2.., -20..=-3) => 17.0,
            (_, 2.., 3..) => 26.0,
            (0..=9, _, _) => 2.0,
            (_, _, ..=-4) => 18.0,
            (_, -2..=1, _) => 10.0,
            _ => 3.0,
        }
    };
    let entowm = |c: i32, r: i32, s: i32| match (c + r + s) % 4 {
        0 => 3006.0,
        1 => 3201.0,
        2 => 4201.0,
        _ => 0.0,
    };
    let raw = |c: i32, r: i32, s: i32| ((c * 13 + r * 29 + s * 7) % 151) as f32 + 0.5;
    for who in ["subj", "ready", "again"] {
        let at = |x: &str| format!("{who}/{x}");
        for h in ["lh", "rh"] {
            for name in ["white", "white.preaparc"] {
                w(&at(&format!("surf/{h}.{name}")), &whole(1.0));
            }
            w(&at(&format!("surf/{h}.pial")), &whole(1.25));
            for (name, by) in [("thickness", 0.5f32), ("area", 2.0), ("area.pial", 2.5)] {
                // (the right hemisphere has no areas)
                if h == "lh" || name == "thickness" {
                    w(
                        &at(&format!("surf/{h}.{name}")),
                        &maps::curvature(n, f.len(), by),
                    );
                }
            }
            w(
                &at(&format!("label/{h}.aparc.annot")),
                &subject::annotation(n, &names, of, true),
            );
        }
        w(&at("mri/aseg.presurf.mgz"), &mgh(1.0, 0, aseg));
        w(&at("mri/entowm.mgz"), &mgh(1.0, 1, entowm));
        w(&at("mri/orig.mgz"), &mgh(1.0, 0, raw));
        w(&at("mri/rawavg.mgz"), &mgh(1.0, 3, raw));
        w(&at("stats/none"), b"");
        w(&at("scripts/none"), b"");
    }
    w("again/scripts/pctsurfcon.log", b"an earlier log\n");
    w("bare/surf/lh.white.preaparc", &whole(1.0));
    w("bare/mri/aseg.presurf.mgz", &mgh(1.0, 0, aseg));
    for (name, by) in [("area", 2.0f32), ("area.pial", 2.5), ("thickness", 0.5)] {
        w(&format!("subj/surf/lh.{name}.gii"), gifti(n, by).as_bytes());
    }
    // what a run finds made: older than its inputs in one subject, newer in the other
    for (who, name) in [("subj", "cortex.label"), ("ready", "cortex.label")] {
        for h in ["lh", "rh"] {
            w(&format!("{who}/label/{h}.{name}"), &subject::label(&part));
        }
    }
    w("ready/surf/lh.area.mid", &maps::curvature(n, f.len(), 2.25));
    w("ready/surf/lh.volume", &maps::curvature(n, f.len(), 1.0));
    // a subject whose surf folder holds the subject again: a relative SUBJECTS_DIR leads there too
    for (name, by) in [("area", 2.0f32), ("area.pial", 2.5)] {
        w(
            &format!("nest/surf/lh.{name}"),
            &maps::curvature(n, f.len(), by),
        );
    }
    for at in ["nest", "nest/surf/nest"] {
        w(&format!("{at}/surf/lh.white"), &whole(1.0));
        w(&format!("{at}/surf/lh.pial"), &whole(1.25));
        w(
            &format!("{at}/label/lh.cortex.label"),
            &subject::label(&part),
        );
    }
    // a registered volume
    w("bold.mgh", &mgh(1.25, 3, raw));
    w(
        "reg.dat",
        b"subj\n1.250000\n1.250000\n0.150000\n1 0 0 0.25\n0 1 0 0\n0 0 1 -0.25\n0 0 0 1\nround\n",
    );
    w(
        "to.lta",
        format!(
            "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n1 0 0 0.25\n0 1 0 0\n0 0 1 -0.25\n0 0 0 1\nsrc volume info\n{}dst volume info\n{}subject subj\nfscale 0.1\n",
            info(1.25, "bold.mgh"),
            info(1.0, "orig.mgz")
        )
        .as_bytes(),
    );
}

/// A GIFTI file (text) of `n` values: eighths from `first`.
fn gifti(n: usize, first: f32) -> String {
    let data: Vec<String> = (0..n)
        .map(|k| format!("{:.3}", first + (k * 7 % 23) as f32 / 8.0))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE GIFTI SYSTEM \"http://www.nitrc.org/frs/download.php/115/gifti.dtd\">\n<GIFTI Version=\"1.0\"  NumberOfDataArrays=\"1\">\n   <MetaData />\n   <LabelTable/>\n   <DataArray  Intent=\"NIFTI_INTENT_SHAPE\"\n               DataType=\"NIFTI_TYPE_FLOAT32\"\n               ArrayIndexingOrder=\"RowMajorOrder\"\n               Dimensionality=\"1\"\n               Dim0=\"{n}\"\n               Encoding=\"ASCII\"\n               Endian=\"LittleEndian\"\n               ExternalFileName=\"\"\n               ExternalFileOffset=\"\">\n      <MetaData>\n      </MetaData>\n      <Data>{}</Data>\n   </DataArray>\n</GIFTI>\n",
        data.join(" ")
    )
}
