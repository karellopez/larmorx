// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `rca-surfreg`'s golden cases (a tcsh script): the small spheres and atlas of `mris_register`'s
//! golden cases as a subject's two hemispheres, registered with a quick schedule given in an
//! expert-options file; every option, the failures, the defects.
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/golden.rs"]
pub mod golden;
#[path = "../mris_register_golden/common.rs"]
mod register;

use golden::{Case, Golden, c};

/// The script's cases.
pub const GOLDEN: Golden = Golden {
    run: larmorx_freesurfer_cortex::scripts::rca_surfreg::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("HOME", "/nohome"),
        ("SUBJECTS_DIR", "."),
        ("FREESURFER", "own"),
        ("TZ", "UTC0"),
    ],
    port_env: &[("FREESURFER_HOME", "<case>/home")],
    volatile: &[
        "=uname",
        "=folder",
        "*UTC 20",
        "#VMPC#",
        "*VmPeak",
        "FSRUNTIME@",
        "registration took",
        "*elapsed since starting",
        "MRISrigidBodyAlignGlobal() done",
        "*host=",
        "cd ",
        "cwd ",
        "pid ",
        "Rca-Surfreg-Run-Time",
        // (GNU time's and the load's lines, on Linux alone)
        "!@#@FS",
        "!Command exited with non-zero status",
        // the script's own file, which the port does not have; its default atlas' folder
        "!rwxr-xr-x",
        "!ls: cannot access",
        "*/bin/rca-surfreg",
        "*/average",
        // (the default's, in the installation's folder: the correction of FS-2136 and FS-2137)
        "*home/etc/global-expert-options",
    ],
    inputs: write_inputs,
    cases,
    fix_cases,
};

fn cases() -> Vec<Case> {
    let lh = "reg/surf/lh.sphere.reg reg/surf/lh.fsaverage.sphere.reg lf.log";
    let atlas = "--log lf.log --tif-path atlas --tif-name t.mgh";
    let s = |a: &str| c(&format!("--s reg {atlas} {a}"), lh);
    let mut v = vec![
        // recon-all's call (its registrations: `fix_cases` and the recorded heads), an up-to-date
        // hemisphere
        s("--threads 2 -dontrun"),
        c(
            &format!("--s done {atlas} --lh"),
            "done/surf/lh.sphere.reg lf.log",
        ),
        c(
            &format!("-s done {atlas} -lh --long base --force --usenoneg -dontrun"),
            "done/surf/lh.sphere.reg lf.log",
        ),
        s("--dontrun"),
        s("-dontrun --rh -threads 2 -usenoneg --long base"),
        s("--lh --long gone"),
        s("--lh --dontrun --force --no-force --o x --i y --tmp z --tmpdir z --nocleanup --cleanup"),
        s("--lh --dontrun -expert quick.txt"),
        c(&format!("--sd more --s reg {atlas} -rh -dontrun"), "lf.log"),
        c("--s reg --lh -dontrun --nolog", ""),
        c("--s reg --lh -dontrun --no-log -threads 3", ""),
        c("--s reg --lh -dontrun --log no/lf.log", ""),
        s("--lh -dontrun").env("FS_V8_XOPTS=0 -FREESURFER"),
        s("--lh -dontrun").env("-FREESURFER"),
        s("--lh -dontrun").env("FREESURFER=none"),
        s("--lh -dontrun").env("FREESURFER=none FS_V8_XOPTS=0"),
        s("--lh -dontrun").env("FREESURFER=other"),
        s("--lh --dontrun").env("PBS_JOBID=12 SLURM_JOB_ID=34"),
        s("--lh -dontrun").env("FS_GII=.gii"),
        // josareg's command line alone
        s("--josa --dontrun"),
        s("-josa -dontrun --lh --force"),
        // the failures
        c("--s reg -expert gone.txt", ""),
        c("--s reg -expert twice.txt", ""),
        c("--s nobody", ""),
        c("--lh", ""),
        c("", ""),
        c("--help", ""),
        c("--version", ""),
        c("--foo x", ""),
        c("--s reg", "").env("-SUBJECTS_DIR"),
        c("--s reg --log lf.log", "").env("-FREESURFER_HOME"),
    ];
    v.extend(
        [
            "--s",
            "-s",
            "-sd",
            "--sd",
            "--sdir",
            "--threads",
            "--tif-path",
            "--tif-name",
            "-long",
            "-expert",
            "--log",
            "--o",
            "--i",
            "--tmp",
            "--tmpdir",
        ]
        .map(|a| c(a, "")),
    );
    v
}

/// The cases not compared with FreeSurfer here: the registrations (`mris_register`'s two streams meet
/// in another order in the log; its spheres are compared on the recorded heads), quick with expert
/// options, which FreeSurfer's never takes (FS-2138); an atlas that is not there.
fn fix_cases() -> Vec<Case> {
    let s = |a: &str| {
        c(
            &format!("--s reg --log lf.log --tif-path atlas {a}"),
            "reg/surf/lh.sphere.reg reg/surf/lh.fsaverage.sphere.reg",
        )
    };
    vec![
        s("--lh --tif-name t.mgh -expert quick.txt"),
        s("--lh --tif-name gone.mgh -expert quick.txt"),
        s("--lh --tif-name t.mgh -expert quick.txt").env("FS_GII=.gii"),
    ]
}

fn write_inputs(dir: &Path) {
    let w = |file: &str, b: &[u8]| {
        let p = dir.join(file);
        std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
        std::fs::write(p, b).expect("written");
    };
    let made = dir.join("made");
    std::fs::create_dir_all(&made).expect("a folder");
    register::write_inputs(&made);
    let read = |name: &str| std::fs::read(made.join(name)).expect("an input");
    for h in ["lh", "rh"] {
        let from = if h == "lh" { "lh." } else { "s2/lh." };
        for subject in ["reg", "done", "more/reg"] {
            for part in ["sphere", "sulc", "smoothwm", "inflated.H"] {
                w(
                    &format!("{subject}/surf/{h}.{part}"),
                    &read(&format!("{from}{part}")),
                );
            }
            // (only its time counts)
            w(
                &format!("{subject}/surf/{h}.curv"),
                &read(&format!("{from}sulc")),
            );
        }
        w(&format!("base/surf/{h}.sphere.reg"), &read("lh.start"));
        w(&format!("atlas/{h}.t.mgh"), &read("t.mgh"));
    }
    // (the last file written of the subject)
    w("done/surf/lh.sphere.reg", &read("lh.start"));
    std::fs::remove_dir_all(&made).expect("removed");
    w(
        "quick.txt",
        b"mris_register -a 16 -n 1 -nsurfaces 2 -sigma 2\n",
    );
    w("twice.txt", b"mris_register -a 16\nmris_register -n 1\n");
    w(
        "own/etc/global-expert-options.v8.txt",
        b"mri_ca_label -relabel_unlikely\n",
    );
    w(
        "other/etc/global-expert-options.v8.txt",
        b"mris_register -min_degrees 4\nrca-josareg --extra\n",
    );
    w("home/sources.csh", b"\n");
    w(
        "home/build-stamp.txt",
        b"freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45\n",
    );
    w(
        "home/FreeSurferColorLUT.txt",
        b"0 Unknown 0 0 0 0\n1 First 10 20 30 0\n",
    );
}
