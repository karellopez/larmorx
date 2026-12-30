// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The cases of recon-all and its helpers for the probe `validation/probes/fs-recon-all/` and this
//! crate's tests: the calls, the folder each runs in, and the canonical text of a run (its status, both
//! streams, every file the folder then holds, what varies from run to run or from machine to machine
//! masked), the same for the official programs and the port.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_UCHAR, Mri, mri_alloc};
use larmorx_freesurfer_recon::runner::{StandIn, with_stand_in};

/// The fixture's build stamp.
pub const STAMP: &str = "freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45";
#[path = "stand_in.rs"]
pub mod stand_in;

use stand_in::{ENTO, VOLUMES};

const CONFIG: &str = include_str!("../../src/recon_all/recon-config.yaml");

/// One call.
#[derive(Clone, Debug)]
pub struct Case {
    pub prog: &'static str,
    /// `<D>` stands for the case's folder.
    pub args: Vec<String>,
    /// Variables set, or taken away (`None`).
    pub env: Vec<(String, Option<String>)>,
    /// Text files the case adds or replaces (`<D>`-relative name, text); `+40 <name>`: 40 seconds newer than the
    /// others.
    pub files: Vec<(String, String)>,
}

impl Case {
    pub fn env(mut self, k: &str, v: &str) -> Case {
        self.env.push((k.to_owned(), Some(v.to_owned())));
        self
    }
    pub fn unset(mut self, k: &str) -> Case {
        self.env.push((k.to_owned(), None));
        self
    }
    pub fn file(mut self, k: &str, v: &str) -> Case {
        self.files.push((k.to_owned(), v.to_owned()));
        self
    }
}

/// A call from its words (blanks separate them; `_` stands for a blank inside one).
pub fn c(prog: &'static str, words: &str) -> Case {
    Case {
        prog,
        args: words
            .split(' ')
            .filter(|w| !w.is_empty())
            .map(|w| {
                if prog == "recon-all" {
                    w.to_owned()
                } else {
                    w.replace('_', " ")
                }
            })
            .collect(),
        env: Vec::new(),
        files: Vec::new(),
    }
}

/// [`c`] with its words as they are.
pub fn w(prog: &'static str, words: &[&str]) -> Case {
    Case {
        prog,
        args: words.iter().map(|s| (*s).to_owned()).collect(),
        env: Vec::new(),
        files: Vec::new(),
    }
}

/// The helpers' cases.
pub fn helper_cases() -> Vec<Case> {
    let mut v = Vec::new();
    // UpdateNeeded: the fixture's t/old < t/mid < t/new, t/same as old
    for a in [
        "",
        "--csv t.csv --f a",
        "--csv t.csv --f b a",
        "--csv t.csv --field c --f a",
        "--csv t.csv --f total_volume",
        "--csv t.csv --f x",
        "--csv t.csv",
        "--f a",
        "--csv",
        "--csv t.csv --f",
        "--csv t.csv --f --rid 3",
        "--csv none.csv --f a",
        "--csv empty.csv --f a",
        "--csv t.tsv --f b",
        "--csv t.txt --f b",
        "--csv t.txt --tsv --f b",
        "--csv t.csv --tsv --f b",
        "--csv quoted.csv --f a",
        "--csv quoted.csv --f b",
        "--csv short.csv --f a",
        "--csv short.csv --f b",
        "--csv short.csv --f c",
        "--csv ids.csv --f v --rid 41 7",
        "--csv ids.csv --f v --s 0041 007",
        "--csv ids.csv --f v --s x1",
        "--csv ids.csv --f v --s 1_0 -7",
        "--csv ids.csv --f v --v bl",
        "--csv ids.csv --f v --viscode m06 --RID 41",
        "--csv ids.csv --f v --l P1 --label P2",
        "--csv t.csv --f a --rid 1",
        "--csv t.csv --f a --v 1",
        "--csv t.csv --f a --l 1",
        "--csv t.csv --f a --debug --f b",
        "--csv t.csv --f a --nothing",
        "--csv t.csv --f a -h",
        "--csv in/t.csv --f a",
    ] {
        v.push(c("csvprint", a));
    }
    // a table that begins with a byte-order mark, and names with other characters Python writes out
    for (a, names) in [
        ("--csv t.csv --f a", "\u{feff}a,b"),
        ("--csv t.csv --f b", "\u{feff}a,b"),
        (
            "--csv t.csv --f x",
            "a\u{a0}b,\u{3000},\u{200b}c,\u{e000},\u{1d173},d\u{ad},\u{e9}\u{4e2d}",
        ),
        ("--csv t.csv --f x --l 1", "a\u{7f}\u{85}'b,\u{2028}\""),
    ] {
        v.push(c("csvprint", a).file("t.csv", &format!("{names}\n1,2\n")));
    }
    for a in [
        "",
        "t/old",
        "t/old t/mid",
        "t/mid t/old",
        "t/old t/same",
        "t/old t/old",
        "t/new t/old t/mid",
        "t/mid t/old t/new t/none",
        "t/mid t/old t/none t/new",
        "t/none t/old",
        "t/none t/none",
        "t t/old",
        "t/mid t/a_name",
    ] {
        v.push(c("UpdateNeeded", a));
    }
    // fsr-checkxopts
    for a in [
        "", "x/one", "x/two", "x/blank1", "x/blank2", "x/hash", "x/none", "x/empty", "x", "x/tabs",
        "x/last",
    ] {
        v.push(c("fsr-checkxopts", a));
    }
    // fs-check-os
    let allowed = "subjects/fs-allowed-os.txt";
    for a in [
        "",
        "--help",
        "a-helper",
        "--version",
        "-versions",
        "--v",
        "--v --check",
        "--check",
        "--no-check --v",
        "--sd",
        "--sd <D>/other --v --check",
        "--nope x",
        "--v --check --no-check",
    ] {
        v.push(c("fs-check-os", a));
        v.push(c("fs-check-os", a).file(allowed, "Some-Other-OS\nand another\n"));
    }
    v.push(
        c("fs-check-os", "--v")
            .env("FS_CHECK_OS", "2")
            .file(allowed, "x\n"),
    );
    v.push(c("fs-check-os", "--v").env("FS_CHECK_OS", "a"));
    v.push(c("fs-check-os", "--v").env("FS_CHECK_OS", ""));
    v.push(c("fs-check-os", "--v --check").unset("SUBJECTS_DIR"));
    v.push(c("fs-check-os", "--v --check").unset("FREESURFER_HOME"));
    // fs-check-version
    let list = "subjects/fs-allowed-versions.txt";
    let both = format!("other-version {STAMP}\n");
    for a in [
        "",
        "--help",
        "--version",
        "--o",
        "--s",
        "--sd",
        "--log",
        "--s s1",
        "--o ans",
        "--o ans --s s1",
        "--o ans --s s2",
        "--o ans --s none",
        "--o ans --s s1 --require-match",
        "--o ans --s s2 --require-match",
        "--o ans --s s2 --no-require-match",
        "--o ans --require-match",
        "--o ans --s s1 --log my.log",
        "--o ans --log x/one",
        "--o nodir/ans",
        "--o ans --log nodir/log",
        "--o ans --sd <D>/other",
        "--nope a",
        "--test",
    ] {
        v.push(c("fs-check-version", a));
    }
    let full = format!("x:{STAMP}:old-version");
    for req in [
        "0",
        "1",
        "2",
        "NotSet",
        STAMP,
        "a:b",
        "old-version",
        full.as_str(),
        "",
    ] {
        for s in ["", " --s s1", " --s s2"] {
            let a = format!("--o ans{s} --log my.log");
            v.push(c("fs-check-version", &a).env("REQUIRE_FS_MATCH", req));
            v.push(
                c("fs-check-version", &a)
                    .env("REQUIRE_FS_MATCH", req)
                    .file(list, &both),
            );
        }
    }
    for s in ["", " --s s1", " --s s2"] {
        for text in [both.as_str(), "x\n", "old-version\n", ""] {
            v.push(c("fs-check-version", &format!("--o ans{s}")).file(list, text));
        }
    }
    v.push(
        c("fs-check-version", "--o ans --log my.log")
            .env("PBS_JOBID", "12")
            .env("SLURM_JOB_ID", "34"),
    );
    v.push(c("fs-check-version", "--o ans").unset("SUBJECTS_DIR"));
    v.push(c("fs-check-version", "--o ans --s s1").unset("SUBJECTS_DIR"));
    v.push(c("fs-check-version", "--o ans").unset("FREESURFER_HOME"));
    // rca-config
    let real = "fsh/etc/recon-config.yaml";
    for a in [
        "",
        "a",
        "a b",
        "none.yaml a b",
        "<R> up un",
        "<R> up un -s s1 -all",
        "<R> up un -gca x.gca -no-remesh -decimate -decimation-area 0.7 -i a_b -topofit 2",
        "<R> up un -gca",
        "<R> up un -gca -all",
        "<R> up un -gca -1",
        "<R> up un -gca -.5 -gca -1.",
        "<R> up un -gca=y -gca= -ants-n3",
        "<R> up un -ants-n3=1",
        "<R> up un -ants",
        "<R> up un -s -- -gca x -- -y",
        "<R> up un -gca -- x",
        "<R> up un -gca a -gca-skull b c -gca d - e",
        "<R> up un --gca x -a_b",
        "<R> up un -gca \"q\" -gca-skull it's",
        "<R> nodir/up un",
        "<R> up nodir/un",
        "cfg.yaml up un -n 1 2 3 -m a b c -k -f 2",
        "cfg.yaml up un -n 1 2",
        "cfg.yaml up un -m",
        "cfg.yaml up un -m=1 -z -k",
        "cfg.yaml up un -n=1",
    ] {
        v.push(c("rca-config", &a.replace("<R>", real)));
    }
    v.push(c("rca-config", &format!("{real} up un -s s1")).env("FS_RECON_VERSION", "8 (x)"));
    v.push(c("rca-config", &format!("{real} up un -gca")).env("COLUMNS", "60"));
    v.push(c("rca-config", &format!("{real} up un -gca")).env("COLUMNS", "2000"));
    v.push(c("rca-config", &format!("{real} up un")).unset("FREESURFER_HOME"));
    for text in [
        "A:\n    value: 1\n    descr: x\n",
        "A:\n    value: 1\n    flags: -a\n    action: turn\n    descr: x\n",
        "A:\n    value: 1\n    flags: -a\n    nargs: 0\n    descr: x\n",
        "A:\n    flags: -a\n    descr: x\n",
        "A:\n    value: 1\n    flags: -a\n    descr: x\nB:\n    value: 1\n    flags: -a\n    descr: x\n",
        "",
        "A:\n    value: 1\n    flags: -a\n    descr: x\nB:\n    value: 1\n    flags: -b\n    action: enable\nC:\n    value: 1\n    flags: -c\n    descr: x\n",
        "A:\n    value: 1\n    flags: -a\n",
    ] {
        if !text.is_empty() {
            v.push(c("rca-config", "cfg.yaml up un -a").file("cfg.yaml", text));
        }
    }
    // rca-config2csh
    for a in ["", "none.yaml", real, "cfg.yaml", "vals.yaml"] {
        v.push(c("rca-config2csh", a));
    }
    v.push(c("rca-config2csh", "cfg.yaml").file("cfg.yaml", "A:\n    flags: -a\n"));
    // mri_seg_diff
    for a in [
        "",
        "--help",
        "--version",
        "-version",
        "-all-info",
        "--nope",
        "-seg1 x",
        "--seg1",
        "--diff-in",
        "--seg1 v/a.mgz",
        "--seg1 v/a.mgz --diff d.mgz",
        "--seg1 v/a.mgz --diff d.mgz --diff-in e.mgz",
        "--seg1 v/a.mgz --diff d.mgz --seg2 v/b.mgz --merged m.mgz",
        "--seg v/a.mgz --diff-in v/d.mgz",
        "--seg v/a.mgz --diff-in v/d.mgz --merged m.mgz --seg2 v/b.mgz",
        "--diff d.mgz --seg2 v/b.mgz",
        "--checkopts --seg1 v/a.mgz --diff d.mgz --seg2 v/b.mgz",
        "--checkopts --nocheckopts --seg1 v/a.mgz --diff d.mgz --seg2 v/b.mgz",
        "--seg1 v/a.mgz --seg2 v/b.mgz --diff d.mgz",
        "--SEG1 v/a.mgz --Seg2 v/b.mgz --DIFF d.mgz --Debug --seg1 v/b.mgz",
        "--seg1 v/a.mgz --seg2 v/a.mgz --diff d.mgz",
        "--seg1 v/a.mgz --seg2 v/a.mgz --diff d.mgz --diff-force",
        "--seg1 v/a.mgz --seg2 v/b.mgz --diff nodir/d.mgz",
        "--seg1 v/a.mgz --seg2 v/none.mgz --diff d.mgz",
        "--seg1 v/none.mgz --seg2 v/b.mgz --diff d.mgz",
        "--seg1 v/f.mgz --seg2 v/b.mgz --diff d.mgz",
        "--seg1 v/b.mgz --seg2 v/f.mgz --diff d.nii.gz",
        "--seg v/a.mgz --diff-in v/d.mgz --merged m.mgz",
        "--seg v/f.mgz --diff-in v/d.mgz --merged m.mgz",
        "--seg v/a.mgz --diff-in v/none.mgz --merged m.mgz",
        "--seg v/a.mgz --diff-in v/d.mgz --merged nodir/m.mgz",
        "--seg1 v/big.mgz --seg2 v/a.mgz --diff d.mgz",
    ] {
        v.push(c("mri_seg_diff", a));
    }
    v.push(c("mri_seg_diff", "--seg1 v/a.mgz --seg2 v/b.mgz --diff d.mgz").unset("SUBJECTS_DIR"));
    v
}

/// Expert options for every program of the steps on the volumes.
const EXPERT3: &str = "synthstrip -b 2\nsynthseg --robust\nsamseg --x\nsamseg2recon --y\n\
    mri_nu_correct.mni --stop .001\ntalairach --z\ntalairach_avi --debug\ntalairach_afd -V\n\
    fs-synthmorph-reg --t2\nmri_normalize -b 21\nmri_mcadura_seg --m\nmri_vsinus_seg --v\n\
    mri_watershed -T 25 -less\nmri_em_register -novar\nmri_log_likelihood -l\nmri_gcut -T 0.5\n\
    mri_ca_normalize -r\nmri_ca_register -levels 3\nmri_remove_neck -q\nmri_entowm_seg --e\n\
    mri_ca_label -a\nmri_mask -abc 1\nbfsfixentowm -c\nbfsfixacj -d\nmri_segment -wlo 1\n\
    mri_edit_wm_with_aseg -f\nmri_pretess -g\nmri_fill -h2\n";

/// Expert options for every program of the steps on the surfaces.
const EXPERT4: &str = "mri_pretess -g\nmri_tessellate -n\nmris_extract_main_component -h\nmris_smooth -b 3\n\
    mris_inflate -dist .1\nmris_sphere -w 0\nmris_fix_topology -niters 5\nmris_topo_fixer -niters 2\n\
    mris_remesh-quality --x\nmris_remove_intersection -v\nmris_autodet_gwstats --min_border_white 3\n\
    StopMaskSCM --y\nWhitePreAparc --z\nCortexLabel --a\nCortexLabelHA --b\nmris_curvature -c\n\
    mris_register -d\nmrisp_paint -e\nmris_ca_label -f\nconf2hires --i\nPlaceWhiteSurf --j\n\
    PlaceT1PialSurf --k\nPlaceMMPialSurf --l\nReposWhiteSurf --m\nReposPialSurf --o\nbbregister --p\n\
    whitecurv --q\npialarea --r\nvertexvol --s2\nrca-topofit --t\n";

/// Expert options for every program of the last steps.
const EXPERT5: &str = "mris_curvature_stats --a\nmris_volmask --b\nmris_ca_label -c\npctsurfcon --d\n\
    mri_relabel_hypointensities -e\nmri_surf2volseg-aseg --f\nmri_surf2volseg-aparc+aseg --g\n\
    mri_surf2volseg-aparc.a2009s+aseg --h\nmri_surf2volseg-wmparc --i\nmri_segstats --j\n\
    mris_anatomical_stats -k\n";

/// The files of recon-all's fixture: the installation's atlases (empty: recon-all looks only whether
/// they are there), inputs, expert options.
const RECON_FILES: &[(&str, &str)] = &[
    ("fsh/etc/global-expert-options.v8.txt", V8),
    ("fsh/sources.csh", "# nothing\n"),
    ("fsh/average/RB_all_2020-01-02.gca", ""),
    ("fsh/average/RB_all_withskull_2020_01_02.gca", ""),
    (
        "fsh/average/RB_all_withskull_2019_10_22.talxfm.mni305.gca",
        "",
    ),
    ("fsh/average/RB_all_2019_10_25.talxfm.mni305.gca", ""),
    (
        "fsh/average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif",
        "",
    ),
    (
        "fsh/average/rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif",
        "",
    ),
    (
        "fsh/average/lh.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs",
        "",
    ),
    (
        "fsh/average/rh.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs",
        "",
    ),
    ("atlas/my.gca", ""),
    ("atlas/lh.my.gcs", ""),
    ("atlas/rh.my.gcs", ""),
    ("atlas/lh.my.tif", ""),
    ("atlas/rh.my.tif", ""),
    ("in/T1.mgz", ""),
    ("in/T1b.nii.gz", ""),
    ("in/T2.mgz", ""),
    ("in/mask.mgz", ""),
    ("in/twm.dat", "1 2 3\ninfo\nnumpoints 1\nuseRealRAS 1\n"),
    ("in/expert", "mri_normalize -mprage\nmri_watershed -T 25\n"),
    ("in/expert2", "mri_normalize -a\nmri_normalize -b\n"),
    ("in/expert3", EXPERT3),
    ("in/expert4", EXPERT4),
    ("in/expert5", EXPERT5),
    ("in/license.txt", "nothing\n"),
    ("subjects/base1/base-tps", "tp1\ntp2\n"),
    ("subjects/badbase/base-tps", "tp1\nbadbase\n"),
    ("subjects/tp1/x", ""),
    ("subjects/tp3/x", ""),
    (
        "subjects/edited/tmp/control.dat",
        "1 2 3\n4 5 6\ninfo\nnumpoints 2\nuseRealRAS 1\n",
    ),
    (
        "subjects/edited/tmp/twm.dat",
        "1 2 3\ninfo\nnumpoints 1\nuseRealRAS 1\n",
    ),
    ("subjects/edited/tmp/cw256", ""),
    ("subjects/edited/scripts/expert-options", "mri_segment -x\n"),
    (
        "subjects/edited/scripts/seed-pons.crs.man.dat",
        "# a point\n1 2 3\n",
    ),
    ("subjects/edited/scripts/seed-cc.crs.man.dat", "4 5 6\n"),
    ("subjects/edited/scripts/recon-all.log", "an old log\n"),
    (
        "subjects/edited/scripts/recon-all-status.log",
        "an old status\n",
    ),
    ("subjects/edited/scripts/recon-all.cmd", "an old command\n"),
    (
        "subjects/edited/scripts/recon-all.env",
        "an old environment\n",
    ),
    ("subjects/edited/scripts/csurfdir", "/an/older/freesurfer\n"),
    ("subjects/edited/mri/transforms/talairach.xfm", "a\n"),
    ("subjects/edited/mri/transforms/talairach.auto.xfm", "b\n"),
    ("subjects/edited/mri/transforms/T2raw.lta", ""),
    ("subjects/edited/mri/brainmask.mgz", ""),
    ("subjects/edited/mri/T2.mgz", ""),
    ("subjects/edited/mri/wm.mgz", ""),
    ("subjects/edited/mri/filled.auto.mgz", ""),
    ("subjects/done/scripts/recon-all.done", "x\n"),
    ("subjects/running/scripts/IsRunning.lh+rh", "who\n"),
    ("subjects/runlh/scripts/IsRunning.lh", "who else\n"),
    ("subjects/synthsr/mri/rawavg.synthsr.mgz", ""),
    ("subjects/conf2/scripts/DoConf2Hires", ""),
    ("subjects/oneraw/mri/orig/001.mgz", ""),
    ("subjects/tworaw/mri/orig/001.mgz", ""),
    ("subjects/tworaw/mri/orig/002.mgz", ""),
    ("subjects/hasavg/mri/rawavg.mgz", ""),
    ("subjects/hasavg/mri/orig.mgz", ""),
];
/// What an earlier run left in a subject's folder (`made`: every file of one age; `late`: the files of
/// [`NEWER`] edited after it).
const MADE: &[&str] = &[
    "mri/orig.mgz",
    "mri/orig_nu.mgz",
    "mri/nu.mgz",
    "mri/T1.mgz",
    "mri/brainmask.auto.mgz",
    "mri/brainmask.mgz",
    "mri/norm.mgz",
    "mri/aseg.auto_noCCseg.mgz",
    "mri/aseg.auto.mgz",
    "mri/aseg.presurf.mgz",
    "mri/brain.mgz",
    "mri/antsdn.brain.mgz",
    "mri/brain.finalsurfs.mgz",
    "mri/wm.seg.mgz",
    "mri/wm.mgz",
    "mri/filled.mgz",
    "mri/filled.auto.mgz",
    "mri/synthstrip.mgz",
    "mri/synthseg.rca.mgz",
    "mri/mca-dura.mgz",
    "mri/vsinus.mgz",
    "mri/entowm.mgz",
    "mri/samseg.rca/seg.mgz",
    "mri/transforms/talairach.auto.xfm",
    "mri/transforms/talairach.xfm",
    "mri/transforms/talairach.xfm.lta",
    "mri/transforms/talairach.lta",
    "mri/transforms/talairach.m3z",
    "mri/transforms/talairach_with_skull.lta",
    "mri/transforms/talairach_avi.log",
    "surf/lh.white",
    "surf/lh.pial",
    "surf/lh.curv",
    "surf/lh.area",
    "surf/lh.curv.pial",
    "surf/lh.area.pial",
    "surf/lh.thickness",
    "surf/lh.area.mid",
    "surf/lh.volume",
    "surf/rh.white",
];
/// The files of `late` that are newer than what is made from them, and by how much.
const NEWER: &[(&str, u64)] = &[
    ("mri/orig.mgz", 90),
    ("mri/nu.mgz", 60),
    ("mri/T1.mgz", 60),
    ("mri/aseg.auto.mgz", 60),
    ("mri/norm.mgz", 60),
    ("mri/brain.mgz", 70),
    ("mri/transforms/talairach.xfm", 60),
    ("surf/lh.pial", 50),
];
/// The surfaces an earlier run left (`surfs`: every file of one age; `moved`: the files of [`MOVED`] edited
/// after it), `<h>` for each hemisphere.
const SURFACES: &[&str] = &[
    "surf/<h>.orig.nofix",
    "surf/<h>.smoothwm.nofix",
    "surf/<h>.inflated.nofix",
    "surf/<h>.qsphere.nofix",
    "surf/<h>.orig.premesh",
    "surf/<h>.orig",
    "surf/autodet.gw.stats.<h>.dat",
    "surf/<h>.white.preaparc",
    "surf/<h>.white.preaparc.H",
    "surf/<h>.white.preaparc.K",
    "surf/<h>.white.H",
    "surf/<h>.white.K",
    "surf/<h>.smoothwm",
    "surf/<h>.inflated",
    "surf/<h>.inflated.H",
    "surf/<h>.inflated.K",
    "surf/<h>.sphere",
    "surf/<h>.sphere.reg",
    "surf/<h>.jacobian_white",
    "surf/<h>.avg_curv",
    "surf/<h>.white",
    "surf/<h>.pial.T1",
    "surf/<h>.pial",
    "label/<h>.cortex.label",
    "label/<h>.cortex+hipamyg.label",
    "label/<h>.aparc.annot",
    "mri/stopmask.scm.mgz",
];
/// What the last steps left (`ended`, and `again`: the files of [`AGAIN`] edited after it).
const ENDED: &[&str] = &[
    "surf/lh.sulc",
    "surf/rh.sulc",
    "mri/ribbon.mgz",
    "mri/aseg.presurf.hypos.mgz",
    "mri/aseg.mgz",
    "mri/aparc+aseg.mgz",
    "mri/aparc.a2009s+aseg.mgz",
    "mri/aparc.DKTatlas+aseg.mgz",
    "mri/wmparc.mgz",
    "label/lh.aparc.a2009s.annot",
    "label/rh.aparc.a2009s.annot",
    "label/lh.aparc.DKTatlas.annot",
    "label/rh.aparc.DKTatlas.annot",
    "label/lh.BA_exvivo.annot",
    "label/rh.BA_exvivo.thresh.annot",
    "label/lh.mpm.vpnl.annot",
];
/// The files of `again` that are newer than what is made from them, and by how much.
const AGAIN: &[(&str, u64)] = &[
    ("mri/aseg.mgz", 50),
    ("surf/rh.pial", 60),
    ("label/lh.aparc.a2009s.annot", 70),
];
/// The average subject's labels that `-balabels` needs.
const AVERAGE: &[&str] = &[
    "BA1_exvivo",
    "BA2_exvivo",
    "BA3a_exvivo",
    "BA3b_exvivo",
    "BA4a_exvivo",
    "BA4p_exvivo",
    "BA6_exvivo",
    "BA44_exvivo",
    "BA45_exvivo",
    "V1_exvivo",
    "V2_exvivo",
    "MT_exvivo",
    "entorhinal_exvivo",
    "perirhinal_exvivo",
    "FG1.mpm.vpnl",
    "FG2.mpm.vpnl",
    "FG3.mpm.vpnl",
    "FG4.mpm.vpnl",
    "hOc1.mpm.vpnl",
    "hOc2.mpm.vpnl",
    "hOc3v.mpm.vpnl",
    "hOc4v.mpm.vpnl",
];
/// The files of `moved` that are newer than what is made from them, and by how much.
const MOVED: &[(&str, u64)] = &[
    ("mri/brain.finalsurfs.mgz", 50),
    ("surf/lh.orig.premesh", 40),
    ("surf/lh.white.preaparc", 60),
    ("surf/rh.white", 70),
    ("label/lh.cortex.label", 80),
];
const V8: &str = include_str!("../../src/recon_all/global-expert-options.v8.txt");

/// What a flag that takes arguments is given in the cases of every flag.
fn some_arguments(flag: &str, needs: usize) -> Vec<String> {
    let one = match flag {
        "-license" => "in/license.txt",
        "-restart" => "restart.tar",
        "-subject" | "-subjid" | "-sid" | "-s" | "--s" | "-sb" => "tp1",
        "-sd" => "<D>/subjects",
        "-i" | "--i" => return vec!["in/T1.mgz".into(), "-s".into(), "new".into()],
        "-T2" | "-t2" | "-FLAIR" | "-flair" => "in/T2.mgz",
        "-long" | "-longitudinal" => return vec!["tp1".into(), "base1".into()],
        "-long-samseg" => return vec!["base1".into(), "tp1".into()],
        "-base" | "-base-affine" => return vec!["base1".into(), "-tp".into(), "tp1".into()],
        "-xmask" | "-emregmask" => "in/mask.mgz",
        "-watershed" => "atlas",
        "-twm" => "in/twm.dat",
        "-gca-dir" | "-gcs-dir" | "-avgcurvtifpath" => "<D>/fsh/average",
        "-gcatrain-iter" => return vec!["atlas/my.gca".into(), "it1".into()],
        "-hemi" | "-autorecon-hemi" => "rh",
        "-expert" => "in/expert",
        "-termscript" => "ls",
        "-csurfdir" => "fsh",
        "-patch" => "atlas",
        "-umask" => "022",
        "-grp" => "no-such-group",
        "-waitfor" => "in/T1.mgz",
        "-done" | "-status" | "-log" | "-notify" => "<D>/record.txt",
        "-gcs" => "DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs",
        "-avgcurvtif" => "folding.atlas.acfb40.noaparc.i12.2016-08-02.tif",
        "-sbatch-account" => "acc",
        _ if needs == 0 => return Vec::new(),
        _ if needs == 3 => return vec!["1".into(), "2".into(), "3".into()],
        _ => "5",
    };
    vec![one.to_owned()]
}

/// Every flag of recon-all by each of its names, in the classic stream and in FreeSurfer 8's; every
/// parameter of its configuration.
pub fn flag_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let mut add = |flag: &str, args: Vec<String>| {
        for stream in ["-no-v8", "-v8"] {
            let mut case = c("recon-all", stream);
            case.args.extend(["-s", "s1", "-curvHK"].map(String::from));
            case.args.push(flag.to_owned());
            case.args.extend(args.iter().cloned());
            v.push(case);
        }
    };
    for row in larmorx_freesurfer_recon::recon_all::flags::FLAGS {
        for flag in row.names {
            // (another program's queue)
            if *flag == "-sbatch" {
                continue;
            }
            add(flag, some_arguments(flag, row.needs));
        }
    }
    let config = larmorx_freesurfer_recon::yaml::read(CONFIG).expect("the parameters");
    for (_, keys) in &config {
        let flag = larmorx_freesurfer_recon::yaml::get(keys, "flags").expect("a flag");
        let switch = larmorx_freesurfer_recon::yaml::get(keys, "action").is_some();
        let value = match flag.show().as_str() {
            "-gca" => "RB_all_2019_10_25.talxfm.mni305.gca",
            "-gca-skull" => "RB_all_withskull_2019_10_22.talxfm.mni305.gca",
            _ => "1",
        };
        let args = if switch {
            Vec::new()
        } else {
            vec![value.to_owned()]
        };
        add(&flag.show(), args);
    }
    v
}

/// The calls sMRIPrep makes, and the rules between flags.
pub fn call_cases() -> Vec<Case> {
    let mut v = Vec::new();
    for a in [
        // sMRIPrep's
        "-autorecon1 -i <D>/in/T1.mgz -noskullstrip -noT2pial -noFLAIRpial -openmp 8 -subjid new -sd <D>/subjects",
        "-autorecon1 -i <D>/in/T1.mgz -i <D>/in/T1b.nii.gz -T2 <D>/in/T2.mgz -noskullstrip -noT2pial -noFLAIRpial -cw256 -hires -openmp 8 -subjid new",
        "-autorecon1 -i <D>/in/T1.mgz -FLAIR <D>/in/T2.mgz -noskullstrip -noT2pial -noFLAIRpial -openmp 8 -subjid new",
        "-gcareg -openmp 8 -subjid tp1 -sd <D>/subjects",
        "-autorecon2-volonly -openmp 8 -subjid tp1",
        "-autorecon-hemi lh -noparcstats -noparcstats2 -noparcstats3 -nohyporelabel -nobalabels -openmp 4 -subjid tp1",
        "-autorecon-hemi rh -noparcstats -noparcstats2 -noparcstats3 -nohyporelabel -nobalabels -openmp 4 -subjid tp1",
        "-cortribbon -parallel -openmp 8 -subjid tp1",
        "-cortribbon -parallel -T2pial -subjid tp1",
        "-autorecon-hemi lh -nohyporelabel -openmp 4 -subjid tp1",
        "-autorecon3 -openmp 8 -subjid tp1",
        "-autorecon3 -expert <D>/in/expert -openmp 8 -subjid tp1",
        // the reference runs'
        "-all -s new -i <D>/in/T1.mgz -openmp 4 -itkthreads 4",
        "-all -s new -i <D>/in/T1.mgz -openmp 4 -itkthreads 4 -no-v8",
        // the longitudinal stream
        "-long tp1 base1 -all",
        "-long tp3 base1 -all",
        "-long tp3 base1 -all -addtp",
        "-long tp9 base1 -all",
        "-long tp1 nobase -all",
        "-long tp1 tp3 -all",
        "-long tp1 badbase -all",
        "-long a.long.b base1 -all",
        "-long tp1 a.long.b -all",
        "-long tp1",
        "-long-samseg base1",
        "-long-samseg base1 tp3 -autorecon2-samseg -autorecon3",
        "-s a.long.b -all",
        "-s xhemi.long.b -all",
        "-s base1 -all",
        "-base newbase -tp tp1 -tp tp3 -all",
        "-base newbase -tp newbase -all",
        "-base newbase -all",
        "-base tp1 -tp tp3 -all",
        "-base base1 -tp tp1 -all -T2 in/T2.mgz",
        "-base base1 -tp tp1 -all",
        "-base-affine base1 -base-tp tp1/ -all",
        // what flags exclude
        "-s tp1 -T2pial -FLAIRpial",
        "-s tp1",
        "-all",
        "-s nobody -all",
        "-s tp1 -all -i in/T1.mgz",
        "-s new -all -i in/none.mgz",
        "-s new -all -i in",
        "-s new -all -T2 in/none.mgz",
        "-s new -all -FLAIR in/none.mgz",
        "-s new -all -i",
        "-s tp1 -all -parallel -hemi lh",
        "-s tp1 -all -hemi ch",
        "-s tp1 -autorecon-hemi both",
        "-s tp1 -all -wsless -wsmore",
        "-s tp1 -all -wsless -wsthresh 10",
        "-s tp1 -all -wsless -wsthresh 0",
        "-s tp1 -all -wsthresh 10",
        "-s tp1 -all -watershed odd",
        "-s tp1 -all -watershed",
        "-s tp1 -all -watershed nowatershed -watershed normal",
        "-s tp1 -all -watershed watershedonly",
        "-s tp1 -all -watershed watershedtemplate",
        "-s tp1 -all -synthseg -samseg",
        "-s tp1 -all -synthseg -cblum-from-synthseg",
        "-s tp1 -all -synthseg -synthseg-for-surf",
        "-s tp1 -all -samseg -no-v8",
        "-s tp1 -all -synthseg-for-surf -no-v8",
        "-s tp1 -all -topofit 1",
        "-s tp1 -all -topofit x",
        "-s tp1 -all -josareg",
        "-s tp1 -all -fix-ga -no-v8",
        "-s tp1 -all -no-fix-ento-wm",
        "-s tp1 -all -no-fix-ga -no-fix-vsinus -no-fix-mca-dura -no-fix-acj",
        "-s tp1 -all -ants-n3 -skip-nu-intensity-cor",
        "-s tp1 -all -no-emreg",
        "-s tp1 -all -gca nothing.gca",
        "-s tp1 -skullstrip -gca-skull nothing.gca",
        "-s tp1 -all -gca-dir atlas",
        "-s tp1 -all -gcs-dir atlas",
        "-s tp1 -all -gcs-dir atlas -gcs my.gcs",
        "-s tp1 -all -avgcurvtifpath atlas -avgcurvtif my.tif",
        "-s tp1 -all -avgcurvtifpath atlas",
        "-s tp1 -all -washu_mprage",
        "-s tp1 -all -washu_mprage -no-mprage",
        "-s tp1 -all -washu_mprage -mprage",
        "-s tp1 -all -xopts-clean",
        "-s edited -all -xopts-clean",
        "-s edited -all -xopts-use",
        "-s edited -all -expert in/expert",
        "-s edited -all -expert in/expert -xopts-overwrite",
        "-s tp1 -all -expert in/expert",
        "-s tp1 -all -expert in/expert2",
        "-s tp1 -all -expert in/none",
        "-s edited -fill -no-allow-filled-edit",
        "-s edited -fill",
        "-s tp1 -fill -no-allow-filled-edit",
        "-s synthsr -all",
        "-s synthsr -all -synthsr",
        "-s conf2 -all",
        "-s conf2 -white",
        "-s tp1 -all -twm in/none",
        "-s tp1 -all -xmask in/none",
        "-s tp1 -all -emregmask in/none",
        "-s tp1 -all -license in/none",
        "-s tp1 -all -patch in/none",
        "-s tp1 -all -csurfdir in/none",
        "-s tp1 -all -termscript no-such-program",
        "-s tp1 -gcatrain-iter in/none.gca x",
        "-s tp1 -gcatrain-iter in/none.gca",
        "-s tp1 -all -umask 99",
        "-s tp1 -all -wsseed 1 2",
        "-s tp1 -all -no-such-flag -x",
        "-s tp1 -all stray",
        "-s tp1 -all -gca",
        "-s tp1/ -all",
        "-s <D>/subjects/tp1 -all",
        "-sb sub/tp1 -all",
        "-s tp1 -measure thickness -measure curv -qcache",
        "-s tp1 -all -skip-done",
        "-s done -all -skip-done",
        "-s tp1 -all -gii",
        "-s tp1 -make all",
        "-s tp1 -hippo-subfields",
        "-s tp1 -brainstem-structures",
        "-s tp1 -all -brainstem-structures",
        "-s tp1 -parallel -openmp 2",
        "-s tp1 -openmp 2 -parallel",
        "-s tp1 -parallel -itkthreads 3",
        "-s tp1 -all -notify new/dir/note -waitfor in/T1.mgz",
        "-s tp1 -all -sd nowhere",
        "-s tp1 -all -csurfdir fsh -i in/T1.mgz",
        "-s tp1 -sbatch part",
        "-s tp1 -deface -emreg-strip -nocerebellum -no-ca-align -no-ca-align-after",
        "-s sub-helper -all",
        "-s sub-version2 -all",
    ] {
        v.push(c("recon-all", a));
    }
    v.push(c("recon-all", "-s tp1 -all").unset("SUBJECTS_DIR"));
    v.push(c("recon-all", "-s tp1 -all -sd <D>/subjects").unset("SUBJECTS_DIR"));
    v.push(c("recon-all", "-s tp1 -all").unset("FREESURFER"));
    v.push(c("recon-all", "-s tp1 -all -no-v8").unset("FREESURFER"));
    v.push(c("recon-all", "-s tp1 -all").env("FS_V8_XOPTS", "0"));
    v.push(c("recon-all", "-s tp1 -all").env("FS_OMP_NUM_THREADS", "6"));
    v.push(c("recon-all", "-s tp1 -all -josareg").env("FS_ALLOW_DEEP", "1"));
    v.push(c("recon-all", "-s tp1 -all -topofit 1").env("FS_ALLOW_DEEP", "1"));
    v.push(c("recon-all", "-s tp1 -all -topofit 2 -conf2hires").env("FS_ALLOW_DEEP", "1"));
    v.push(c("recon-all", "-s tp1 -all -topofit 2").env("FS_ALLOW_DEEP", "1"));
    v.push(c("recon-all", "-s tp1 -all").env("REQUIRE_FS_MATCH", "a:b"));
    v.push(c("recon-all", "-s s2 -all").env("REQUIRE_FS_MATCH", "1"));
    v.push(c("recon-all", "-s tp1 -all").file("subjects/fs-allowed-os.txt", "Other-OS\n"));
    let global = "subjects/global-expert-options.txt";
    v.push(c("recon-all", "-s tp1 -all").file(global, "recon-all -no-v8 -cw256\nmri_x -a\n"));
    v.push(c("recon-all", "-s tp1 -all").file(global, "mri_x -b\nmri_x -a\n"));
    v.push(
        c("recon-all", "-s s9 -all -sd other")
            .file("other/global-expert-options.txt", "recon-all -cw256\n")
            .file("other/s9/x", ""),
    );
    v.push(c("recon-all", "-s tp1 -all -no-v8 -FS").file(global, "recon-all -hires # no\n"));
    v
}

/// Whole runs without a step (or with `-dontrun`): the records, the cleaning, the points, the guards.
pub fn record_cases() -> Vec<Case> {
    let mut v = Vec::new();
    for a in [
        "",
        "-help",
        "-version",
        "-s tp1 -parallel -no-v8 -dontrun",
        "-s tp1 -parallel -no-v8",
        "-s tp1 -parallel -no-v8 -notime -umask 002 -allowcoredump",
        "-s edited -parallel -no-v8",
        "-s edited -parallel -no-v8 -noappend",
        "-s edited -parallel -no-v8 -noappendlog",
        "-s edited -parallel -no-v8 -noappendstatus",
        "-s edited -clean -no-v8 -dontrun",
        "-s edited -clean -no-v8",
        "-s edited -clean-T2 -clean-FLAIR -clean-cpwm -no-v8",
        "-s edited -clean-seed -clean-xopts -no-v8",
        "-s edited -clean-tal -clean-lta -clean-bm -no-v8",
        "-s tp1 -clean-seed -clean-lta -no-v8",
        "-s edited -superclean -no-v8 -dontrun",
        "-s edited -superclean -no-v8",
        "-s tp1 -superclean -no-v8",
        "-s tp1 -parallel -no-v8 -pons-crs 1 2 3 -cc-crs 4 5 6 -lh-crs 7 8 9 -rh-crs 1 1 1 -wsseed 2 2 2",
        "-s edited -parallel -no-v8 -pons-crs 7 7 7",
        "-s tp1 -parallel -no-v8 -cw256",
        "-s edited -show-edits -no-v8 -dontrun",
        "-s tp1 -show-edits -no-v8 -dontrun -expert in/expert",
        "-s tp1 -parallel -no-v8 -log <D>/my.log -status <D>/my.status -done <D>/my.done",
        "-s tp1 -parallel -no-v8 -log in/twm.dat",
        "-s tp1 -parallel -no-v8 -nolog",
        "-s tp1 -parallel -no-v8 -notify new/note -waitfor in/T1.mgz",
        "-s tp1 -clean-cp -hemi lh -no-v8",
        "-s running -parallel -no-v8",
        "-s running -parallel -no-v8 -no-isrunning",
        "-s running -clean-cp -hemi rh -no-v8",
        "-s runlh -parallel -no-v8",
        "-s runlh -clean-cp -hemi rh -no-v8",
        "-s runlh -clean-cp -hemi lh -no-v8",
        "-s tp1 -parallel -no-v8 -no-emreg -dontrun",
        "-s tp1 -parallel -no-v8 -no-emreg",
        "-s tp1 -parallel -no-v8 -no-emreg-aseg",
        "-s tp1 -parallel -no-v8 -no-ants-n4 -hires",
        "-s tp1 -parallel -no-v8 -gca nothing.gca",
        "-s tp1 -parallel -no-v8 -expert in/expert",
        "-s edited -parallel -no-v8 -expert in/expert -xopts-overwrite",
        "-s edited -parallel -no-v8 -xopts-clean",
        "-s tp1 -parallel -no-v8 -twm <D>/in/twm.dat",
        "-s tp1 -parallel -no-v8 -twm <D>/in/twm.dat -dontrun",
        "-s tp1 -parallel -no-v8 -twm in/twm.dat",
        "-s tp1 -parallel -no-v8 -patch atlas",
        "-s tp1 -parallel -no-v8 -csurfdir fsh",
        "-s tp1 -parallel -no-v8 -nothing",
        "-s done -parallel -no-v8",
        "-s tp1 -parallel -no-v8 -washu_mprage",
        "-s tp1 -parallel -no-v8 -openmp 2 -itkthreads 3 -chunk -fixvertexarea",
        "-onlyversions -no-v8",
        "-onlyversions -s tp1 -no-v8",
    ] {
        v.push(c("recon-all", a));
    }
    let plain = "-s tp1 -parallel -no-v8";
    v.push(
        c("recon-all", plain)
            .env("PBS_JOBID", "12")
            .env("SLURM_JOB_ID", "34"),
    );
    v.push(
        c("recon-all", plain)
            .env("RECONALL_USAGE_FILE", "<D>/usage")
            .file("usage", "a run\n"),
    );
    v.push(c("recon-all", plain).file(
        "subjects/global-expert-options.txt",
        "mri_x -a\nrecon-all -cw256\n",
    ));
    v
}

/// recon-all's first steps: the inputs, the average, `orig.mgz`; with `-dontrun` on every flag of
/// theirs, and run on small volumes.
pub fn step_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let d = "-no-v8 -dontrun";
    for a in [
        format!("-s new -i in/T1.mgz -motioncor {d}"),
        format!("-s new -i in/T1.mgz -i in/T1b.nii.gz -mc {d}"),
        format!("-s new -i in/T1.mgz {d}"),
        format!("-s new -i in/T1.mgz -T2 in/T2.mgz -noT2pial -mc -cw256 {d}"),
        format!("-s new -i in/T1.mgz -FLAIR in/T2.mgz -noFLAIRpial -mc -cm {d}"),
        format!("-s new -i in/T1.mgz -xmask in/mask.mgz -mc -hires -cubic -conform-dc {d}"),
        format!("-s tp1 -mc -notime {d}"),
        format!("-s tp1 -mc -flirt-motioncor -log <D>/my.log {d}"),
        format!("-s oneraw -mc {d}"),
        format!("-s oneraw -mc -force-update -synthsr {d}"),
        format!("-s tworaw -mc {d}"),
        format!("-s tworaw -flirt-motioncor {d}"),
        format!("-s tworaw -mc -cw256 {d}"),
        format!("-s hasavg -parallel {d}"),
        format!("-s hasavg -mc {d}"),
        format!("-s hasavg -parallel -force-update {d}"),
        format!("-s synthsr -mc -synthsr {d}"),
        "-s new -i v/one.mgz -mc -cm -no-v8".to_owned(),
        "-s new -i v/one.mgz -i v/other.mgz -mc -cm -no-v8".to_owned(),
        "-s new -i in/T1.mgz -mc -no-v8".to_owned(),
        "-s new -i v/one.mgz -T2 v/two.mgz -noT2pial -xmask v/one.mgz -no-v8".to_owned(),
        "-s new -i v/four.mgz -mc -cm -no-v8 -notime".to_owned(),
        "-s tp1 -mc -no-v8".to_owned(),
    ] {
        v.push(c("recon-all", &a));
    }
    v
}

/// recon-all's steps on the volumes (from `-synthstrip` to `-fill`), their commands with `-dontrun`: on a new
/// subject, on one an earlier run made (`made`), and on one with files edited since (`late`), with every
/// flag of theirs; and real runs that end at the first program.
pub fn volume_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let old = "-no-v8 -dontrun";
    let one = |v: &mut Vec<Case>, a: String| v.push(c("recon-all", &a));
    // whole parts of the stream, sMRIPrep's calls among them
    for s in ["tp1", "made", "late", "edited"] {
        for a in [
            "-autorecon1",
            "-autorecon2-volonly",
            "-autorecon1 -noskullstrip -noT2pial -noFLAIRpial",
            "-autorecon1 -autorecon2-volonly -force-update",
        ] {
            one(&mut v, format!("-s {s} {a} {old}"));
        }
    }
    for a in [
        "-autorecon1 -autorecon2-volonly -3T",
        "-autorecon1 -autorecon2-volonly -clean",
        "-autorecon1 -autorecon2-volonly -cm -hires",
        "-autorecon1 -autorecon2-volonly -no-ants-n4 -randomness -no-mprage",
        "-autorecon1 -autorecon2-volonly -washu_mprage -mprage -rng-seed 7",
        "-autorecon1 -autorecon2-volonly -noaseg",
        "-autorecon1 -autorecon2-volonly -nosubcortseg",
        "-autorecon1 -autorecon2-volonly -lh",
        "-autorecon1 -autorecon2-volonly -rh -no-cerebellum",
        "-autorecon1 -autorecon2-volonly -no-emreg",
        "-autorecon1 -autorecon2-volonly -expert in/expert3 -xopts-overwrite",
        "-autorecon1 -autorecon2-volonly -notime",
        "-autorecon1 -autorecon2-volonly -gca my.gca -gca-dir atlas -gca-skull my.gca",
    ] {
        for s in ["tp1", "late"] {
            one(&mut v, format!("-s {s} {a} {old}"));
        }
    }
    // each step with its own flags
    for a in [
        "-deface",
        "-synthstrip",
        "-synthstrip -autorecon1 -use-gpu",
        "-synthseg",
        "-synthseg -autorecon1 -autorecon2-volonly",
        "-cblum-from-synthseg -calabel",
        "-synthseg-for-surf -segmentation",
        "-samseg",
        "-samseg-reg -talairach",
        "-emregmask in/mask.mgz -gcareg",
        "-talairach -talairach-nu -clean-tal",
        "-talairach -use-mritotal -tal-check",
        "-talairach -custom-tal-atlas mine -tal-check",
        "-talairach -schwartzya3t-atlas",
        "-talairach -synthmorph -tal-check",
        "-talairach -synthmorph -force-update -expert in/expert3 -xopts-overwrite",
        "-notalairach -tal-check",
        "-nuintensitycor -no-numakeuchar -nuiterations 5",
        "-nuintensitycor-3T -ants-n3",
        "-skip-nu-intensity-cor",
        "-normalization -norm3diters 3 -normmaxgrad 2 -norm1-b 4 -norm1-n 5",
        "-normalization2 -norm3diters 3 -norm2-b 4 -norm2-n 5 -noaseg-inorm2",
        "-normalization -normalization2 -usecontrolpoints",
        "-fix-mca-dura -maskbfs",
        "-fix-vsinus",
        "-fix-vsinus -normalization -expert in/expert3 -xopts-overwrite",
        "-fix-mca-dura -fix-vsinus -synthmorph -maskbfs",
        "-skullstrip -wsless -wsatlas -wscopy -wsthresh 30",
        "-skullstrip -wsmore -wsseed 1 2 3 -nowsgcaatlas",
        "-skullstrip -wstalxfm",
        "-skullstrip -clean-bm -clean-lta",
        "-skullstrip -watershed 0",
        "-skullstrip -watershed 2",
        "-skullstrip -watershed 3",
        "-skullstrip -watershed 4 -expert in/expert -xopts-overwrite",
        "-skullstrip -no-emreg-strip",
        "-skullstrip -gcut",
        "-skullstrip -multistrip",
        "-skullstrip -multistrip -gcut -clean-bm",
        "-gcareg -no-emreg-aseg",
        "-gcareg -gca-output-name x -canorm -careg",
        "-canorm-usecps",
        "-careg -gcareg-iters 3 -gcareg-tol 0.1 -uncompress -bigventricles -secondpassrenorm -no-ca-align-after",
        "-careg -twm <D>/in/twm.dat",
        "-careg -synthseg",
        "-careg -synthseg -synthmorph",
        "-rmneck -rmneck-radius 30",
        "-skull-lta",
        "-fix-ento-wm",
        "-fix-ento-wm -fix-ga -maskbfs -segmentation",
        "-calabel -clean-aseg",
        "-calabel -nowmsa -no-ca-align",
        "-ccseg",
        "-asegmerge",
        "-maskbfs -fix-acj",
        "-segmentation -clean-wm",
        "-segmentation -no-ants-denoise -nothicken -wsizemm 9 -seg-wlo 100 -seg-ghi 120",
        "-wmseg-from-aseg",
        "-segmentation -no-use-aseg",
        "-segmentation -fix-acj -fix-ento-wm -synthseg",
        "-fill -use-new-fixer",
        "-fill -pons-crs 1 2 3 -cc-crs 4 5 6 -lh-crs 7 8 9 -rh-crs 1 1 1",
        "-fill -no-allow-filled-edit -no-use-aseg",
    ] {
        for s in ["tp1", "made", "late"] {
            one(&mut v, format!("-s {s} {a} {old}"));
        }
    }
    // FreeSurfer 8's stream
    let full = |a: &str| c("recon-all", a).file("subjects/tp1/stats/entowm.stats", ENTO);
    for a in [
        "-s tp1 -autorecon1 -autorecon2-volonly -dontrun",
        "-s made -autorecon1 -autorecon2-volonly -dontrun",
        "-s late -autorecon1 -autorecon2-volonly -dontrun",
        "-s late -autorecon1 -autorecon2-volonly -dontrun -force-update -openmp 3",
        "-s late -autorecon1 -autorecon2-volonly -dontrun -no-synthseg -no-synthstrip -no-synthmorph",
    ] {
        v.push(full(a));
        v.push(c("recon-all", a));
    }
    // files that change what a step does
    let made = |a: &str| c("recon-all", &format!("-s made {a} {old}"));
    v.push(made("-fix-ento-wm").file(
        "subjects/made/stats/entowm.stats",
        &ENTO.replace(" 377 ", " 37 "),
    ));
    v.push(made("-fix-ento-wm").file("subjects/made/stats/entowm.stats", "# nothing\n"));
    v.push(made("-calabel").file("subjects/made/mri/aseg.manedit.mgz", ""));
    v.push(
        made("-calabel -maskbfs")
            .file("subjects/made/mri/aseg.manedit.mgz", "")
            .file("subjects/made/mri/aseg.manedit.tmp.mgz", "")
            .file("subjects/made/mri/brain.finalsurfs.manedit.mgz", ""),
    );
    v.push(made("-asegmerge").file("subjects/made/mri/aseg.manedit.mgz", ""));
    v.push(
        made("-segmentation")
            .file("subjects/made/mri/wm1.txt", "0 0 0\n")
            .file("subjects/made/mri/wm255.txt", "0 0 0\n"),
    );
    v.push(
        made("-segmentation")
            .file("subjects/made/mri/wm1.txt", "3 0 0\n")
            .file("subjects/made/mri/wm255.txt", "0 0 0\n"),
    );
    v.push(
        made("-skullstrip")
            .file("subjects/made/mri/optimal_preflood_height", "20\n")
            .file("subjects/made/mri/optimal_skullstrip_invol", "orig\n"),
    );
    v.push(
        made("-skullstrip -multistrip")
            .file("subjects/made/mri/brainmask_orig_PFH5.auto.mgz", "")
            .file("subjects/made/mri/brainmask_T1_PFH5.auto.mgz", "")
            .env("WATERSHED_PREFLOOD_HEIGHTS", "5 7"),
    );
    v.push(
        made("-skullstrip -multistrip")
            .file("subjects/made/mri/brainmask_T1_PFH5.auto.mgz", "")
            .env("GOTO_LL_CALC", "1"),
    );
    for s in ["made", "tp1"] {
        v.push(
            c("recon-all", &format!("-s {s} -skullstrip {old}"))
                .file(&format!("subjects/{s}/mri/orig/rawmask.mgz"), ""),
        );
    }
    v.push(made("-fill").env("FS_ALLOW_FILLED_EDIT", "0"));
    v.push(
        made("-fill")
            .env("FS_GII", ".gii")
            .file("subjects/made/surf/rh.white.gii", ""),
    );
    v.push(made("-talairach -tal-check").file("subjects/made/mri/transforms/bak/x", ""));
    // real runs that end at their first program
    for a in [
        "-talairach",
        "-tal-check",
        "-nuintensitycor",
        "-skip-nu-intensity-cor",
        "-normalization",
        "-skullstrip",
        "-skullstrip -nowsgcaatlas",
        "-skullstrip -no-emreg-strip -notime",
        "-emregmask in/mask.mgz",
        "-gcareg",
        "-gcareg -no-emreg-aseg",
        "-canorm",
        "-careg",
        "-skull-lta",
        "-calabel",
        "-ccseg",
        "-asegmerge",
        "-normalization2",
        "-maskbfs",
        "-segmentation",
        "-wmseg-from-aseg",
        "-fill",
    ] {
        one(&mut v, format!("-s tp1 {a} -no-v8"));
    }
    v.push(
        c("recon-all", "-s made -asegmerge -no-v8").file("subjects/made/mri/aseg.auto.mgz", "new"),
    );
    one(&mut v, "-s late -asegmerge -no-v8".to_owned());
    v.push(
        c("recon-all", "-s tp1 -skullstrip -no-v8").file("subjects/tp1/mri/orig/rawmask.mgz", ""),
    );
    v
}

/// Whole runs of `-show-edits` (`mri_compile_edits` itself on small volumes), and `SET_FS_CMD_TIMING`'s files.
pub fn edit_cases() -> Vec<Case> {
    let r = |a: &str| c("recon-all", a);
    vec![
        r("-s hand -show-edits -no-v8"),
        r("-s hand -show-edits -no-v8").file("part.txt", "brainmask brain.finalsurfs"),
        r("-s hand -show-edits -no-v8")
            .file("part.txt", "brain wm brain.finalsurfs brainmask.auto"),
        r("-s hand -show-edits -no-v8 -notime -expert in/expert"),
        r("-s hand -show-edits -no-v8 -dontrun"),
        r("-s hand -show-edits -no-v8 -log <D>/my.log"),
        r("-s hand -show-edits -no-v8 -nolog"),
        r("-s hand -show-edits -no-v8 -pons-crs 1 2 3 -lh-crs 7 8 9 -cw256"),
        r("-s hand -show-edits -no-v8").file(
            "subjects/hand/tmp/compile_edits",
            "7 mri_compile_edits_found\n",
        ),
        r("-s tp1 -show-edits -no-v8"),
        r("-s edited -show-edits -no-v8"),
        r("-s hand -show-edits -no-v8").env("SET_FS_CMD_TIMING", "1"),
        r("-s tp1 -parallel -no-v8").env("SET_FS_CMD_TIMING", ""),
        r("-s tp1 -parallel -no-v8 -dontrun").env("SET_FS_CMD_TIMING", "1"),
    ]
}

/// The volumes of the subject `hand`, with edits made by hand in each.
/// (`part.txt`: the ones that are not there)
fn edited_by_hand(dir: &Path, gone: &str) {
    for file in [
        "brain",
        "wm",
        "brainmask",
        "brainmask.auto",
        "brain.finalsurfs",
        "aseg",
        "aseg.auto",
    ] {
        if gone.split(' ').any(|g| g == file) {
            continue;
        }
        let m = volume(MRI_UCHAR, [6, 5, 4], |x, y, z| {
            let k = x + 6 * y + 30 * z;
            let (own, edited) = (f64::from(3 + (k * 7) % 90), k % 13 == 5);
            match file {
                "brainmask" | "aseg" if edited => 200.0,
                "brain" | "wm" | "brain.finalsurfs" if edited => [1.0, 255.0][(k % 2) as usize],
                _ => own,
            }
        });
        put(dir, &format!("subjects/hand/mri/{file}.mgz"), m);
    }
    text(
        dir,
        "subjects/hand/tmp/control.dat",
        "1 2 3\ninfo\nnumpoints 1\nuseRealRAS 0\n",
    );
    text(dir, "subjects/hand/mri/transforms/talairach.xfm", "one\n");
    text(
        dir,
        "subjects/hand/mri/transforms/talairach.auto.xfm",
        "two\n",
    );
}

/// Whether the case's programs are replaced ([`stand_in`]).
pub fn replaced(case: &Case) -> bool {
    case.files.iter().any(|f| f.0 == "fail.txt")
}

/// Whole runs with stand-ins for the programs: the streams, the ones that start again, and a failure at every
/// program.
pub fn run_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let r = |a: &str, fail: &str| c("recon-all", a).file("fail.txt", fail);
    let both = "-autorecon1 -autorecon2-volonly";
    let new = "-s new -i v/one.mgz";
    for a in [
        format!("{new} {both} -no-v8"),
        format!("{new} {both}"),
        format!("{new} -i v/two.mgz {both} -no-v8 -notime"),
        format!(
            "{new} -autorecon1 -noskullstrip -noT2pial -noFLAIRpial -no-v8 -openmp 3 -itkthreads 2"
        ),
        format!("-s made {both} -no-v8"),
        format!("-s made {both}"),
        format!("-s late {both} -no-v8"),
        format!("-s late {both}"),
        format!("-s late {both} -force-update -openmp 2"),
        format!("-s late {both} -clean -no-v8"),
        format!("-s edited {both} -no-v8"),
        format!("{new} {both} -no-v8 -multistrip -gcut"),
        format!("{new} {both} -no-v8 -no-emreg -deface"),
        format!("{new} {both} -no-v8 -xmask v/two.mgz"),
        format!("{new} {both} -no-v8 -samseg -samseg-reg -emregmask v/two.mgz"),
        format!("{new} {both} -no-v8 -noaseg"),
        format!("{new} {both} -no-v8 -wmseg-from-aseg -rmneck -skull-lta"),
        format!("{new} {both} -no-v8 -gca-output-name x"),
        format!("{new} {both} -no-v8 -cblum-from-synthseg"),
        format!("{new} {both} -expert in/expert3 -xopts-overwrite"),
        format!("{new} {both} -no-v8 -expert in/expert3 -xopts-overwrite -skip-nu-intensity-cor"),
    ] {
        v.push(r(&a, ""));
    }
    // the check of the Talairach transform fails, once, twice, always
    let tal = "-s made -talairach -tal-check -no-v8";
    for n in 1..=3 {
        let fail: String = (1..=n).map(|k| format!("talairach_afd {k} 1\n")).collect();
        v.push(r(tal, &fail));
    }
    for eta in ["0.90 0.98", "0.90 0.90", "0.93850", "0.93849", "x"] {
        v.push(r(tal, "").file("eta.txt", eta));
    }
    v.push(
        r("-s made -tal-check -no-v8", "")
            .file("subjects/made/mri/transforms/talairach_avi.log", "x"),
    );
    v.push(r("-s made -tal-check -no-v8", "talairach_afd 1 1"));
    // too little entorhinal white matter; edits of the white matter and of the labels
    v.push(
        r("-s made -fix-ento-wm -no-v8 -force-update", "")
            .file("ento.txt", &ENTO.replace(" 420 ", " 42 ")),
    );
    v.push(r("-s made -fix-ento-wm -no-v8 -force-update", "").file("ento.txt", "# x\n"));
    v.push(r("-s made -segmentation -no-v8", "").file("counts.txt", "0 12"));
    v.push(r("-s made -segmentation -no-v8 -force-update", "").file("counts.txt", "7 0"));
    v.push(r("-s made -calabel -no-v8", "").file("subjects/made/mri/aseg.manedit.mgz", ""));
    // each program fails, at its first and at its second call
    for prog in stand_in::PROGRAMS {
        for k in 1..=2 {
            let fail = format!("{prog} {k} {}", if k == 1 { 1 } else { 3 });
            let a = match *prog {
                "mri_deface" => format!("{new} -deface -no-v8"),
                "mri_gcut" | "mri_log_likelihood" => {
                    format!("{new} -autorecon1 -multistrip -gcut -no-v8")
                }
                "mri_synthsr" => format!("{new} -motioncor -synthsr -no-v8"),
                "mri_robust_template" => format!("{new} -i v/two.mgz -motioncor -no-v8"),
                "mri_motion_correct.fsl" => {
                    format!("{new} -i v/two.mgz -motioncor -flirt-motioncor -no-v8")
                }
                "samseg" | "samseg2recon" | "run_samseg" => {
                    format!("{new} -autorecon1 -samseg -samseg-reg -no-v8")
                }
                "talairach" => format!("{new} -autorecon1 -use-mritotal -no-v8"),
                "mri_seg_diff" => "-s made -calabel -no-v8".to_owned(),
                "mris_place_surface" | "vertexvol" => {
                    "-s late -ccseg -force-update -no-v8".to_owned()
                }
                "mri_binarize" => "-s made -segmentation -no-v8".to_owned(),
                "mri_vol2vol" => format!("{new} -autorecon1 -emregmask v/two.mgz -no-v8"),
                "mri_remove_neck" => format!("{new} {both} -rmneck -no-v8"),
                p if p.starts_with("mri_synth")
                    || p.contains("synthmorph")
                    || p.ends_with("_seg")
                    || p.starts_with("rca") =>
                {
                    format!("{new} {both}")
                }
                _ => format!("{new} {both} -no-v8"),
            };
            v.push(r(&a, &fail));
        }
    }
    v
}

/// recon-all's steps on the surfaces (from `-tessellate` to `-T2pial`), their commands with `-dontrun`: on a new
/// subject, on one an earlier run made (`surfs`) and on one with files edited since (`moved`).
pub fn surface_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let one = |v: &mut Vec<Case>, a: String| v.push(c("recon-all", &a));
    let old = "-no-v8 -dontrun";
    let curvstats = "-nocurvstats";
    for s in ["tp1", "surfs", "moved"] {
        for a in [
            format!("-autorecon2 {curvstats}"),
            format!("-autorecon2-perhemi -parallel {curvstats}"),
            format!("-autorecon2-perhemi -hemi lh {curvstats}"),
            format!("-autorecon2-perhemi -hemi rh -notime -force-update {curvstats}"),
            format!("-autorecon2-cp {curvstats}"),
            format!("-autorecon2-wm {curvstats}"),
            format!("-autorecon2-inflate1 {curvstats}"),
            format!("-autorecon2-perhemi -expert in/expert4 -xopts-overwrite {curvstats}"),
            "-tessellate -smooth1 -decimate -decimation-area 0.8 -randomness".to_owned(),
            "-tessellate -noaseg".to_owned(),
            "-inflate1 -qsphere -parallel -openmp 2".to_owned(),
            "-fix".to_owned(),
            "-fix -no-remesh -no-defects-cortex -no-fix-with-ga".to_owned(),
            "-fix-diag-only -hemi lh".to_owned(),
            "-fix -use-new-fixer".to_owned(),
            "-fix -use-new-fixer -parallel".to_owned(),
            "-fix -gii".to_owned(),
            "-autodetgwstats -seg-wlo 100 -seg-ghi 115".to_owned(),
            "-autodetgwstats -no-remesh".to_owned(),
            "-white-preaparc -stopmask-scm".to_owned(),
            "-white-preaparc -no-use-aseg -mps_n_averages 4".to_owned(),
            "-white-preaparc -fix-acj".to_owned(),
            "-cortex-label".to_owned(),
            "-cortex-label -force-update -gii".to_owned(),
            "-smooth2 -inflate2 -curvHK".to_owned(),
            "-smooth2 -inflate2 -curvHK -parallel -gii".to_owned(),
            "-sphere -noneg".to_owned(),
            "-sphere -parallel".to_owned(),
            "-surfreg".to_owned(),
            "-surfreg -hemi rh -noneg -force-update".to_owned(),
            "-surfreg -expert in/expert4 -xopts-overwrite".to_owned(),
            "-jacobian_white -jacobian_dist0 -avgcurv".to_owned(),
            "-jacobian_white -jacobian_dist0 -avgcurv -cortparc -parallel".to_owned(),
            "-avgcurv -avgcurvtifpath <D>/atlas -avgcurvtif my.tif".to_owned(),
            "-cortparc -gcs-dir <D>/atlas -gcs my.gcs".to_owned(),
            "-cortparc -no-use-aseg".to_owned(),
            "-whitesurfs".to_owned(),
            "-whitesurfs -high-myelin 0.3 -rip-wmsa -rip-lesion -first-peak-d1 -stopmask-scm"
                .to_owned(),
            "-pialsurfs -mps_n_averages 4 -first-peak-d1".to_owned(),
            "-finalsurfs -expert in/expert4 -xopts-overwrite".to_owned(),
            "-finalsurfs -hemi lh -force-update -fix-acj".to_owned(),
            "-T2 in/T2.mgz -T2pial".to_owned(),
            "-FLAIR in/T2.mgz -FLAIRpial -pialsurfs -cubic -hemi rh".to_owned(),
            "-T2pial -bbr-init-fsl -expert in/expert4 -xopts-overwrite".to_owned(),
        ] {
            one(&mut v, format!("-s {s} {a} {old}"));
        }
    }
    for a in [
        "-s tp1 -autorecon2-perhemi -nocurvstats -dontrun",
        "-s moved -autorecon2-perhemi -nocurvstats -finalsurfs -dontrun",
        "-s surfs -conf2hires -dontrun -no-v8",
        "-s surfs -conf2hires -T2pial -high-myelin 0.4 -first-peak-d1 -hires -dontrun -no-v8",
    ] {
        one(&mut v, a.to_owned());
    }
    let surfs = |a: &str| c("recon-all", &format!("-s surfs {a} {old}"));
    v.push(surfs("-T2pial").file("subjects/surfs/mri/T2.mgz", ""));
    v.push(surfs("-T2pial").env("FS_RCA_T2_MASK_71", "0"));
    v.push(
        surfs("-T2pial")
            .file("subjects/surfs/mri/transforms/T2raw.auto.lta", "a\n")
            .file("subjects/surfs/mri/transforms/T2raw.lta", "a\n"),
    );
    v.push(
        surfs("-T2pial")
            .file("subjects/surfs/mri/transforms/T2raw.auto.lta", "# a\nb\n")
            .file("subjects/surfs/mri/transforms/T2raw.lta", "# c\nb\n"),
    );
    for a in [
        "-finalsurfs -force-update",
        "-finalsurfs",
        "-pialsurfs -T2pial",
    ] {
        v.push(
            surfs(a)
                .file("subjects/surfs/surf/repos.lh.white.json", "{}")
                .file("subjects/surfs/surf/repos.rh.pial.json", "{}"),
        );
    }
    v
}

/// Whole real runs of the steps on the surfaces with stand-ins: one hemisphere after the other and side by
/// side, the second fix of the topology, a person's points, a failure at every program.
pub fn surface_run_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let r = |a: &str, fail: &str| c("recon-all", a).file("fail.txt", fail);
    let second = "-autorecon2-perhemi -nocurvstats";
    let third = "-sphere -surfreg -jacobian_white -jacobian_dist0 -avgcurv -cortparc -whitesurfs -pialsurfs";
    for s in ["made", "surfs", "moved"] {
        for a in [
            format!("{second} {third}"),
            format!("{second} {third} -parallel -nocurvHK"),
            format!("{second} {third} -force-update -openmp 2"),
            format!("{second} {third} -hemi rh"),
            format!("{second} {third} -gii"),
            format!("{second} {third} -expert in/expert4 -xopts-overwrite -nosurfreg"),
            format!("{second} -stopmask-scm -use-new-fixer -no-remesh -decimate"),
            format!("{third} -T2 v/two.mgz -T2pial"),
            format!("{third} -FLAIR v/two.mgz -FLAIRpial -cubic -notime"),
            format!("{third} -high-myelin 0.3 -stopmask-scm"),
        ] {
            v.push(r(&format!("-s {s} {a} -no-v8"), ""));
        }
        v.push(r(&format!("-s {s} {second} {third}"), ""));
        // (FreeSurfer's result of this one varies: FS-1833)
        v.push(r(&format!("-s {s} -curvHK -parallel -no-v8"), ""));
    }
    v.push(r(
        "-s surfs -surfreg -expert in/expert4 -xopts-overwrite -no-v8",
        "",
    ));
    v.push(r("-s surfs -conf2hires -no-v8", ""));
    v.push(r("-s surfs -topofit 2 -no-v8", "").env("FS_ALLOW_DEEP", "1"));
    for (a, euler) in [
        ("-fix", "2 0"),
        ("-fix", "0 6"),
        ("-fix", "2 6"),
        ("-fix -parallel", "2 6"),
        ("-fix -no-remesh -gii", "0 1"),
    ] {
        v.push(r(&format!("-s surfs {a} -no-v8"), "").file("euler.txt", euler));
    }
    for a in [
        "-finalsurfs -force-update",
        "-pialsurfs -T2 v/two.mgz -T2pial -force-update",
    ] {
        v.push(
            r(&format!("-s surfs {a} -no-v8"), "")
                .file("subjects/surfs/surf/repos.lh.white.json", "{}")
                .file("subjects/surfs/surf/repos.rh.pial.json", "{}"),
        );
    }
    v.push(
        r("-s surfs -T2pial -no-v8", "")
            .file("subjects/surfs/mri/orig/T2raw.mgz", "")
            .file("subjects/surfs/mri/transforms/T2raw.auto.lta", "a\n")
            .file("subjects/surfs/mri/transforms/T2raw.lta", "b\n"),
    );
    for prog in [
        "mri_pretess",
        "mri_tessellate",
        "mris_extract_main_component",
        "mris_smooth",
        "mris_inflate",
        "mris_sphere",
        "mris_fix_topology",
        "mris_euler_number",
        "defect2seg",
        "mris_topo_fixer",
        "mris_remesh",
        "mris_remove_intersection",
        "mris_autodet_gwstats",
        "mri_stopmask",
        "mris_place_surface",
        "label-cortex",
        "mri_label2label",
        "mris_curvature",
        "rca-surfreg",
        "mris_jacobian",
        "mris_register",
        "mrisp_paint",
        "mris_ca_label",
        "mris_apply_reg",
        "bbregister",
        "mri_convert",
        "mri_normalize",
        "mri_mask",
        "mris_reposition_surface",
        "vertexvol",
    ] {
        let more = "-stopmask-scm -high-myelin 0.3 -T2 v/two.mgz -T2pial";
        for k in [1, 2, 3] {
            v.push(
                r(
                    &format!("-s made {second} {third} {more} -no-v8"),
                    &format!("{prog} {k} {k}"),
                )
                .file("euler.txt", "0 2")
                .file("subjects/made/surf/repos.lh.white.json", "{}")
                .file("subjects/made/surf/repos.rh.pial.json", "{}"),
            );
        }
        v.push(
            r(
                &format!("-s made {second} {third} -parallel -nocurvHK -no-v8"),
                &format!("{prog} /rh 1"),
            )
            .file("euler.txt", "3 2"),
        );
    }
    v
}

/// recon-all's last steps and whole streams with `-dontrun`, sMRIPrep's calls among them.
pub fn last_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let old = "-no-v8 -dontrun";
    for s in ["surfs", "ended", "again"] {
        for a in [
            "-all",
            "-autorecon3",
            "-autorecon3 -parallel",
            "-autorecon3 -hemi lh",
            "-autorecon3 -hemi rh -force-update -notime",
            "-autorecon3 -expert in/expert5 -xopts-overwrite -nosurfreg",
            "-autorecon-hemi lh -noparcstats -noparcstats2 -noparcstats3 -nohyporelabel -nobalabels",
            "-autorecon-hemi rh -nohyporelabel",
            "-cortribbon -parallel",
            "-autorecon-pial",
            "-curvstats -gii",
            "-cortparc2 -cortparc3 -no-use-aseg -randomness",
            "-hyporelabel -nowmsa",
            "-apas2aseg -aparc2aseg -wmparc",
            "-wmparc -force-update",
            "-parcstats -no-th3",
            "-parcstats2 -parcstats3 -noaseg",
            "-segstats -gii",
            "-aparc+aseg-stats",
            "-balabels",
            "-label-v1",
            "-label-exvivo-ec-avg",
            "-lgi",
            "-qcache -measure thickness -fwhm 10",
            "-qcache -measure curv.mgz -measuredir <D>/other -no-smooth-cortex-only",
            "-vno-check",
            "-subfields",
            "-termscript my-script",
        ] {
            v.push(c("recon-all", &format!("-s {s} {a} {old}")));
        }
    }
    v.push(c("recon-all", "-s ended -all -dontrun"));
    v.push(c("recon-all", "-s tp1 -autorecon3 -no-v8 -dontrun"));
    for average in ["old", "whole"] {
        for a in ["-balabels", "-qcache -parallel"] {
            v.push(c("recon-all", &format!("-s ended {a} {old}")).file("average.txt", average));
        }
    }
    v
}

/// Whole real runs of recon-all with stand-ins, from the image to the last table; the last steps, a failure at each
/// of their programs.
pub fn last_run_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let r = |a: &str, fail: &str| c("recon-all", a).file("fail.txt", fail);
    for a in [
        "-s new -i v/one.mgz -all -no-v8",
        "-s new -i v/one.mgz -all",
        "-s new -i v/one.mgz -all -no-v8 -parallel -nocurvHK",
        "-s ended -all -no-v8",
        "-s again -all -no-v8 -T2 v/two.mgz -T2pial",
        "-s again -autorecon3 -no-v8 -parallel",
        "-s again -autorecon3 -no-v8 -hemi lh",
        "-s surfs -autorecon3 -no-v8 -gii",
        "-s ended -autorecon3 -no-v8 -expert in/expert5 -xopts-overwrite -nosurfreg",
        "-s ended -autorecon-hemi lh -no-v8 -noparcstats -noparcstats2 -noparcstats3 -nohyporelabel -nobalabels",
        "-s ended -cortribbon -parallel -no-v8",
        "-s ended -aparc+aseg-stats -lgi -vno-check -subfields -no-v8",
        "-s ended -aparc+aseg-stats -lgi -vno-check -parallel -no-v8",
        "-s ended -label-exvivo-ec-avg -no-v8",
        "-s ended -label-v1 -no-v8",
        "-s ended -termscript my-script -termscript my-script -no-v8",
        "-s ended -qcache -measure thickness -fwhm 10 -no-v8",
        "-s ended -qcache -parallel -no-v8",
        "-s ended -hyporelabel -nowmsa -no-v8",
    ] {
        v.push(r(a, ""));
    }
    v.push(r("-s ended -label-v1 -no-v8", "").file("subjects/V1_average/x", ""));
    v.push(
        r(
            "-s ended -qcache -measure thickness -measuredir <D>/other -fwhm 10 -no-v8",
            "",
        )
        .file("other/tmp.mris_preproc.12/x", ""),
    );
    for average in ["old", "whole"] {
        v.push(r("-s ended -balabels -no-v8", "").file("average.txt", average));
        v.push(r("-s ended -balabels -parallel -no-v8", "").file("average.txt", average));
        v.push(r("-s ended -qcache -measure curv -no-v8", "").file("average.txt", average));
    }
    for prog in [
        "mris_curvature_stats",
        "mris_volmask",
        "mris_ca_label",
        "pctsurfcon",
        "mri_relabel_hypointensities",
        "mri_surf2volseg",
        "mri_brainvol_stats",
        "mri_segstats",
        "mris_anatomical_stats",
        "mri_label2label",
        "mris_label2annot",
        "mris_compute_lgi",
        "vno_match_check",
        "mris_preproc",
        "mri_surf2surf",
        "segmentBS.sh",
        "my-script",
        "mris_spherical_average",
        "predict_v1.sh",
    ] {
        let a = "-s again -autorecon3 -aparc+aseg-stats -label-exvivo-ec-avg -lgi -qcache -measure curv -vno-check \
                 -subfields -termscript my-script -label-v1 -no-v8";
        for k in [1, 2, 5] {
            v.push(r(a, &format!("{prog} {k} {k}")).file("subjects/V1_average/x", ""));
        }
        v.push(
            r(&format!("{a} -parallel"), &format!("{prog} /lh 1"))
                .file("subjects/V1_average/x", ""),
        );
    }
    v
}

/// Random runs with stand-ins of recon-all's groups and last steps.
pub fn random_last_cases(seed: u64) -> Vec<Case> {
    let mut state = seed;
    let mut next = |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as usize) % n
    };
    let subjects = ["surfs", "ended", "again", "made"];
    (0..200)
        .map(|k| {
            let mut a = format!("-s {}", subjects[next(subjects.len())]);
            for _ in 0..1 + next(6) {
                a.push(' ');
                a.push_str(LAST_FLAGS[next(LAST_FLAGS.len())]);
            }
            let parallel = next(4) == 0;
            if parallel {
                a.push_str(" -parallel -nocurvHK");
            }
            if next(4) > 0 {
                a.push_str(" -no-v8");
            }
            if k % 5 == 4 {
                a.push_str(" -dontrun");
            }
            let fail = if next(3) == 0 {
                let p = stand_in::PROGRAMS[next(stand_in::PROGRAMS.len())];
                if parallel {
                    format!("{p} /{} 1", ["lh", "rh"][next(2)])
                } else {
                    format!("{p} {} {}", 1 + next(4), 1 + next(3))
                }
            } else {
                String::new()
            };
            let case = c("recon-all", &a).file("fail.txt", &fail);
            match next(3) {
                0 => case.file("average.txt", "old"),
                1 => case.file("average.txt", "whole"),
                _ => case,
            }
        })
        .collect()
}

/// The scripts of the longitudinal stream's start.
const LONG_SCRIPTS: &[&str] = &[
    "rca-long-tp-init",
    "rca-base-init",
    "longmc",
    "mri_add_new_tp",
    "make_upright",
    "fname2stem",
];

/// The scripts of the longitudinal stream's start by themselves, with stand-ins for the programs they run.
///
/// Time points: `t1` (one image, control points), `t2` (two), `t3` (one, in no base), `t4` (none); bases (of `t1` and
/// `t2`): `b1`, `b4` (its time points made since), `b5` (the same, then edited), `b2` (of `t1` alone), `b3`
/// (affine).
pub fn long_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let mut add = |prog: &'static str, a: &str, fail: &str| {
        v.push(c(prog, a).file("fail.txt", fail));
    };
    let start = "rca-long-tp-init";
    let logs = "-log <D>/a.log -cf <D>/a.cmd -sf <D>/a.status";
    for a in [
        "",
        "--help",
        "-helper",
        "-version",
        "-long",
        "-long t1",
        "-long t1 b1",
        "-long t1/ b1/",
        "-longitudinal t1 b1 -nolog",
        &format!("-long t1 b1 -s other {logs}"),
        &format!("-long t1 b1 -sb deep/er {logs}"),
        &format!("-long t1 b1 {logs} -hemi lh"),
        &format!("-long t1 b1 {logs} -hemi x"),
        &format!("-long t1 b1 {logs} -hemi"),
        &format!("-long t1 b1 {logs} -uselongbasectrlvol"),
        &format!("-long t1 b1 {logs} -conf2hires"),
        &format!("-long t1 b1 {logs} -dontrun"),
        &format!("-long t1 b1 {logs} -dontrun -conf2hires"),
        &format!("-long t1 b1 {logs} -cp-fp"),
        &format!("-long t1 b1 {logs} -cp-fp -no-cp-fp"),
        &format!("-long t1 b4 {logs}"),
        &format!("-long t1 b4 {logs} -cp-force"),
        &format!("-long t1 b4 {logs} -cp-force -no-cp-force --force-update"),
        &format!("-long t1 b5 {logs}"),
        &format!("-long t1 b5 {logs} -hemi rh -dontrun"),
        &format!("-long t1 b1 {logs} -expert in/long"),
        "-long t1 b1 -expert in/twice",
        "-long t1 b1 -expert in/none",
        "-long t1 b1 -log a.log -cf b.cmd",
        "-long t1 b1 -log nodir/a.log",
        "-long t1 b1 -log <D>/nodir/a.log",
        "-long t1 b1 -cf <D>/nodir/a.cmd",
        "-long t1 b1 -sd <D>/subjects",
        "-long t1 b1 -sd",
        "-long t3 b1",
        "-long t4 b1",
        "-long t1 nobase",
        "-long t1 b1 -nope x",
        "-long-samseg b1",
        &format!("-long-samseg b1 seg1 {logs}"),
        "-s t9",
        "-hemi lh",
        "-uselongbasectrlvol -dontrun",
    ] {
        add(start, a, "");
    }
    for k in ["mri_map_cpdat", "mri_convert"] {
        for n in 1..=2 {
            add(start, &format!("-long t1 b1 {logs}"), &format!("{k} {n} 3"));
        }
    }
    let base = "rca-base-init";
    for a in [
        "",
        "-help",
        "--version",
        "-base",
        "-base n1",
        "-tp t1 -base n1",
        "-base n1 -tp n1",
        "-base n1 -tp t1/",
        &format!("-base n1/ -tp t1 {logs}"),
        &format!("-base n1 -tp t1 -tp t2 {logs}"),
        &format!("-base n1 -base-tp t1 -tp t2 -tp t3 -tp t1 {logs} -base-invol nu.mgz"),
        &format!("-base-affine n1 -tp t1 -tp t2 {logs}"),
        &format!("-base-affine n1 -tp t1 {logs}"),
        &format!("-base b1 -tp t1 -tp t2 {logs}"),
        &format!("-s n1 -tp t1 -tp t2 {logs} -nobase-init"),
        &format!("-base n1 -tp t1 -tp t2 {logs} -nobase-init -base-init -noskullstrip"),
        &format!("-base n1 -tp t1 {logs} -noskullstrip -skullstrip"),
        "-base n1 -tp t1 -tp t2 -log a.log -cf b.cmd -sf c.status",
        "-base n1 -tp t1 -log <D>/nodir/a.log",
        "-base n1 -tp t1 -cf <D>/nodir/a.cmd -sf <D>/nodir/x",
        "-base n1 -tp t1 -sd <D>/subjects",
        "-base n1 -tp t1 -no-log",
        "-base n1 -nope",
    ] {
        add(base, a, "");
    }
    let two = format!("-base n1 -tp t1 -tp t2 {logs}");
    for fail in [
        "mri_diff 1 1",
        "mri_robust_template 1 1",
        "mri_robust_template 2 2",
        "mri_robust_template 3 1",
        "mri_concatenate_lta 1 1",
        "mri_concatenate_lta 2 2",
    ] {
        add(base, &two, fail);
    }
    for fail in [
        "mri_convert 1 1",
        "mri_convert 2 1",
        "mri_robust_register 1 1",
        "mri_concatenate_lta 1 1",
    ] {
        add(base, &format!("-base n1 -tp t1 {logs}"), fail);
    }
    add(
        base,
        &two.replace("-base ", "-base-affine "),
        "mri_robust_template 2 1",
    );
    for a in [
        "",
        "-help",
        "-version",
        "-long t1",
        "-long t1 b1",
        "-long t1/ b1/ -s other",
        "-long t1 b1 --log <D>/a.log",
        "-long t1 b1 --log a.log -conf2hires",
        "-long t1 b1 -conf2hires -no-conf2hires --nolog",
        "-long t1 b1 --log nodir/a.log",
        "-long t1 b4",
        "-long t1 b4 -no-force-update",
        "-long t1 b4 -no-force-update -conf2hires",
        "-long t1 b4 -no-force-update --force-update",
        "-long t1 b5 --no-force-update",
        "-long t2 b1",
        "-long t2 b1 -conf2hires",
        "-long t2 b4 -no-force-update",
        "-long t2 b5 -no-force-update",
        "-long t3 b1",
        "-long t4 b1",
        "-long t4 b1 --log <D>/a.log",
        "-long t9 b1",
        "-long t1 b9",
        "-long t1 b1 -sd <D>/subjects",
        "-long t1 b1 --tmp x --nocleanup --cleanup",
        "-long t1 b1 --tmpdir",
        "-long t1 b1 --nope",
        "-s t1",
        "-conf2hires",
    ] {
        add("longmc", a, "");
    }
    for (a, fail) in [
        ("-long t1 b1", "mri_convert 1 1"),
        ("-long t1 b1", "mri_convert 2 2"),
        ("-long t1 b1 -conf2hires", "tkregister2_cmdl 1 1"),
        ("-long t1 b1 -conf2hires", "mri_concatenate_lta 1 1"),
        ("-long t1 b1 -conf2hires", "mri_vol2vol 1 1"),
        ("-long t2 b1", "mri_concatenate_lta 2 1"),
        ("-long t2 b1", "mri_robust_template 1 1"),
        ("-long t2 b1", "mri_convert 1 1"),
    ] {
        add("longmc", a, fail);
    }
    for a in [
        "",
        "b1",
        "b1 t3",
        "b1 t1",
        "b3 t3",
        "b9 t3",
        "b1 t9",
        "nolist t3",
        "b1 t4",
        "nonorm t3",
        "b1 t3 more",
    ] {
        add("mri_add_new_tp", a, "");
    }
    for fail in [
        "mri_robust_register 1 1",
        "mri_robust_template 1 1",
        "mri_diff 1 1",
        "mri_concatenate_lta 1 1",
    ] {
        add("mri_add_new_tp", "b1 t3", fail);
    }
    for k in 2..=3 {
        add(
            "mri_add_new_tp",
            "b3 t3",
            &format!("mri_robust_register {k} 1"),
        );
    }
    let head = "subjects/t1/mri/norm.mgz up.mgz up.lta";
    for (a, fail) in [
        ("", ""),
        ("a b", ""),
        (head, ""),
        ("subjects/t1/mri/norm.mgz other/up.mgz up.lta more", ""),
        (head, "mri_convert 1 1"),
        (head, "mri_robust_register 1 2"),
        (head, "mri_robust_register 1 1"),
    ] {
        add("make_upright", a, fail);
    }
    for a in [
        "",
        "f.mgz",
        "a/f.nii.gz",
        "a/b/f.nii",
        "./f.mgh",
        "f.x",
        "f",
        ".mgz",
        "a b",
        "f.mgz.gii",
        "/f.annot",
        "f.MGZ",
    ] {
        add("fname2stem", a, "");
    }
    let long = |a: &str| c(start, a).file("fail.txt", "");
    v.push(long("-long t1 b4").env("FS_RCA_LONG_TP_INIT_CP_FORCE", "1"));
    v.push(long("-long t1 b1").env("FS_RCA_LONG_TP_INIT_CP_FP", "1"));
    v.push(long("-long t1 b1").env("FS_RCA_LONG_TP_INIT_CP_FP", "x"));
    v.push(long("-long t1 b1").env("PBS_JOBID", "12"));
    v.push(long("-long t1 b1").env("SUBJECTS_DIR", "subjects"));
    v.push(long("-long t1 b1").unset("SUBJECTS_DIR"));
    v.push(long("-long t1 b1").unset("FREESURFER_HOME"));
    v.push(long("-long t1 b1 -expert in/long").file("in/long", "longmc -n\n"));
    let of = |prog: &'static str, a: &str| c(prog, a).file("fail.txt", "");
    v.push(of(base, "-base n1 -tp t1 -tp t2").env("SUBJECTS_DIR", "subjects"));
    v.push(of(base, "-base n1 -tp t1").unset("SUBJECTS_DIR"));
    v.push(of("longmc", "-long t1 b4").env("RCA_LONGMC_FORCE_UPDATE", "0"));
    v.push(of("longmc", "-long t1 b4").env("RCA_LONGMC_FORCE_UPDATE", "x"));
    v.push(of("longmc", "-long t1 b1").env("SUBJECTS_DIR", "subjects"));
    v.push(of("longmc", "-long t1 b1").unset("SUBJECTS_DIR"));
    v.push(of("longmc", "-long t5 b1").file("subjects/t5/mri/orig/001.MGZ", ""));
    v.push(
        of("longmc", "-long t5 b1")
            .file("subjects/t5/mri/orig/001.MGZ", "")
            .file("subjects/t5/mri/orig/002.MGZ", ""),
    );
    v.push(
        of("longmc", "-long t5 b1")
            .file("subjects/t5/mri/orig/001.mgz", "")
            .file("subjects/t5/mri/orig/002.mgz", "")
            .file("subjects/t5/mri/orig/001.lta", ""),
    );
    v.push(of("mri_add_new_tp", "b1 t3").unset("SUBJECTS_DIR"));
    v.push(of("mri_add_new_tp", "b1 t3").unset("FREESURFER_HOME"));
    v.push(of("mri_add_new_tp", "b1 t3").env("SUBJECTS_DIR", "<D>/nowhere"));
    v.push(of("mri_add_new_tp", "b1 t3").env("SUBJECTS_DIR", "subjects"));
    // relay 88: names that end with a slash; the base's transform newer than rawavg.mgz
    for a in ["b1/ t3/", "b1 t1/", "b3/ t3//", "b1/ t3"] {
        v.push(of("mri_add_new_tp", a));
    }
    v.push(c("mri_add_new_tp", "b1/ t3/").file("fail.txt", "mri_concatenate_lta 1 1"));
    for a in ["/f", "/"] {
        v.push(of("fname2stem", a));
    }
    for a in [
        "-long t1 b4 -no-force-update -conf2hires",
        "-long t1 b4 -conf2hires",
        "-long t1 b4 -no-force-update",
    ] {
        for (conf, base) in [(0, 40), (40, 40), (0, 0)] {
            v.push(
                of("longmc", a)
                    .file(
                        &format!("+{conf} subjects/t1.long.b4/mri/transforms/rawavgcross2conf.lta"),
                        "",
                    )
                    .file(
                        &format!("+{base} subjects/b4/mri/transforms/t1_to_b4.lta"),
                        "",
                    ),
            );
        }
    }
    v
}

/// The other names of the options [`long_cases`] uses, for the completeness table (`check.py long-names`; no digest).
pub fn long_name_cases() -> Vec<Case> {
    [
        ("rca-long-tp-init", "-long t1 b1 -subject other -nolog"),
        ("rca-long-tp-init", "-long t1 b1 -subjid other -nolog"),
        ("rca-long-tp-init", "-long t1 b1 -sid other -nolog"),
        ("rca-long-tp-init", "-long t1 b1 -no-log"),
        ("rca-base-init", "-base n1 -tp t1 -nolog"),
        ("longmc", "-longitudinal t1 b1"),
        ("longmc", "-long t1 b1 --s other"),
        ("longmc", "-long t1 b1 --sd <D>/subjects"),
        ("longmc", "-long t1 b1 --conf2hires"),
        ("longmc", "-long t1 b1 -conf2hires --no-conf2hires"),
        ("longmc", "-long t1 b4 -no-force-update -force-update"),
        ("longmc", "-long t1 b1 --no-log"),
        ("longmc", "-long t1 b1 --tmpdir x"),
        ("longmc", "-long t1 b1 -debug"),
        ("longmc", "-long t1 b1 --debug"),
        ("rca-long-tp-init", "-long t1 b1 -nolog -debug"),
        ("rca-long-tp-init", "-long t1 b1 -nolog --debug"),
        ("rca-base-init", "-base n1 -tp t1 -nolog -debug"),
        ("rca-base-init", "-base n1 -tp t1 -nolog --debug"),
    ]
    .iter()
    .map(|(prog, a)| c(prog, a).file("fail.txt", ""))
    .collect()
}

/// recon-all's longitudinal calls, with stand-ins: a base made, a time point from it, both again, and what
/// they add to the later steps.
pub fn long_run_cases() -> Vec<Case> {
    let mut v = Vec::new();
    let r = |a: &str, fail: &str| c("recon-all", a).file("fail.txt", fail);
    let two = "-base n1 -tp t1 -tp t2";
    for a in [
        format!("{two} -all"),
        format!("{two} -all -no-v8"),
        format!("{two} -all -no-v8 -dontrun"),
        format!("{two} -autorecon1 -no-v8 -base-affine n1"),
        format!("{two} -autorecon1 -no-v8 -base-invol nu.mgz"),
        format!("{two} -motioncor -no-v8 -nobase-init"),
        format!("{two} -normalization -no-v8"),
        format!("{two} -base-init -no-v8"),
        format!("{two} -autorecon1 -no-v8 -expert in/long -xopts-overwrite"),
        "-base n1 -tp t1 -autorecon1 -no-v8".to_owned(),
        "-base b4 -tp t1 -tp t2 -all -no-v8".to_owned(),
        "-base b5 -tp t1 -tp t2 -autorecon2 -no-v8".to_owned(),
        "-base b5 -tp t1 -tp t2 -autorecon2 -autorecon3 -no-v8 -parallel".to_owned(),
        "-long t1 b4 -all".to_owned(),
        "-long t1 b4 -all -no-v8".to_owned(),
        "-long t1 b1 -all -no-v8".to_owned(),
        "-long t1 b5 -all -no-v8".to_owned(),
        "-long t1 b5 -all -no-v8 -parallel".to_owned(),
        "-long t1 b5 -all -no-v8 -dontrun".to_owned(),
        "-long t1 b1 -all -no-v8 -hemi lh".to_owned(),
        "-long t1 b1 -all -no-v8 -uselongbasectrlvol".to_owned(),
        "-long t1 b1 -all -no-v8 -asegbase".to_owned(),
        "-long t1 b1 -all -no-v8 -noasegfusion".to_owned(),
        "-long t1 b1 -all -no-v8 -conf2hires".to_owned(),
        "-long t1 b1 -all -no-v8 -T2pial".to_owned(),
        "-long t1 b1 -all -no-v8 -expert in/long -xopts-overwrite -nosurfreg".to_owned(),
        "-long t1 b1 -autorecon1 -no-v8 -notime".to_owned(),
        // (FS-1828: which program's expert options reach mri_normalize)
        "-long t1 b1 -nuintensitycor -normalization -no-v8 -expert in/expert3 -xopts-overwrite"
            .to_owned(),
        "-long t3 b1 -addtp -autorecon1 -no-v8".to_owned(),
        "-long t3 b3 -addtp -autorecon1 -no-v8".to_owned(),
        "-long t3 b1 -addtp -autorecon1 -no-v8 -dontrun".to_owned(),
        "-long t3 b1 -autorecon1 -no-v8".to_owned(),
        "-long-samseg b1 seg1 -autorecon2-samseg -no-v8".to_owned(),
        "-long-samseg b1 seg1 -autorecon2-samseg -autorecon3 -no-v8 -dontrun".to_owned(),
        "-s made -restart <D>/kept.tar -calabel -ccseg -no-v8".to_owned(),
        "-s made -restart kept.tar -ccseg -no-v8".to_owned(),
        "-s made -restart <D>/old.tar -calabel -no-v8".to_owned(),
    ] {
        v.push(r(&a, ""));
    }
    for (a, fails) in [
        (
            "-long t3 b1 -addtp -autorecon1 -no-v8",
            &["mri_robust_register 1 1", "mri_convert 1 1"][..],
        ),
        (
            "-long t1 b1 -all -no-v8",
            &[
                "mri_map_cpdat 1 1",
                "mri_convert 2 3",
                "mri_normalize 1 1",
                "mri_fuse_segmentations 1 1",
                "mri_ca_register 1 1",
                "mri_place_surface 1 1",
            ],
        ),
        (
            "-base n1 -tp t1 -tp t2 -all -no-v8",
            &["mri_diff 1 1", "mri_robust_template 2 1", "mri_mask 1 1"],
        ),
        ("-base n1 -tp t1 -all -no-v8", &["mri_robust_register 1 1"]),
    ] {
        for f in fails {
            v.push(r(a, f));
        }
    }
    v
}

/// Random longitudinal calls of recon-all with stand-ins.
pub fn random_long_cases(seed: u64) -> Vec<Case> {
    let mut state = seed;
    let mut next = |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as usize) % n
    };
    let calls = [
        "-long t1 b1",
        "-long t1 b4",
        "-long t1 b5",
        "-long t3 b1 -addtp",
        "-base n1 -tp t1 -tp t2",
        "-base n1 -tp t1",
        "-base b4 -tp t1 -tp t2",
        "-base b5 -tp t1 -tp t3",
    ];
    let own = [
        "-uselongbasectrlvol",
        "-asegbase",
        "-noasegbase",
        "-asegfusion",
        "-noasegfusion",
        "-all",
        "-autorecon1",
        "-autorecon2",
        "-expert in/long -xopts-overwrite",
        "-nobase-init",
        "-base-init",
    ];
    (0..200)
        .map(|k| {
            let mut a = calls[next(calls.len())].to_owned();
            for _ in 0..1 + next(5) {
                a.push(' ');
                a.push_str(match next(3) {
                    0 => own[next(own.len())],
                    1 => STEP_FLAGS[next(STEP_FLAGS.len())],
                    _ => SURFACE_FLAGS[next(SURFACE_FLAGS.len())],
                });
            }
            if next(4) > 0 {
                a.push_str(" -no-v8");
            }
            if k % 5 == 4 {
                a.push_str(" -dontrun");
            }
            let mut fail = if next(3) == 0 {
                let of = [stand_in::PROGRAMS, stand_in::LONGITUDINAL][next(2)];
                format!("{} {} {}", of[next(of.len())], 1 + next(3), 1 + next(3))
            } else {
                String::new()
            };
            // (which of the masks made side by side is the first changes)
            if a.contains("-multistrip")
                && (fail.starts_with("mri_watershed") || fail.starts_with("mri_mask"))
            {
                fail.clear();
            }
            c("recon-all", &a).file("fail.txt", &fail)
        })
        .collect()
}

/// The time points and bases of the longitudinal cases.
fn time_points(dir: &Path, case: &Case) {
    let names = |a: &str| case.args.iter().any(|x| x.trim_end_matches('/') == a);
    text(
        dir,
        "in/long",
        "longmc --no-force-update\nrca-base-init -noskullstrip\nrca-long-tp-init -cp-force\n",
    );
    text(dir, "in/twice", "longmc -a\nlongmc -b\n");
    text(dir, "fsh/sources.csh", "# nothing\n");
    let cross = [
        "mri/norm.mgz",
        "mri/T1.mgz",
        "mri/orig.mgz",
        "mri/nu.mgz",
        "mri/brainmask.mgz",
        "mri/rawavg.mgz",
        "mri/wm.mgz",
        "mri/aseg.auto_noCCseg.mgz",
        "mri/aseg.presurf.mgz",
        "mri/aseg.mgz",
        "mri/filled.mgz",
    ];
    for t in ["t1", "t2", "t3", "t4"] {
        for f in cross {
            text(dir, &format!("subjects/{t}/{f}"), "");
        }
    }
    for f in ["t1/mri/orig/001.mgz", "t3/mri/orig/001.mgz"] {
        text(dir, &format!("subjects/{f}"), "");
    }
    for r in ["002", "001"] {
        for end in [".mgz", ".lta", "-iscale.txt"] {
            text(dir, &format!("subjects/t2/mri/orig/{r}{end}"), "");
        }
    }
    std::fs::create_dir_all(dir.join("subjects/t4/mri/orig")).expect("a folder");
    let points = "1 2 3\ninfo\nnumpoints 1\nuseRealRAS 1\n";
    text(dir, "subjects/t1/tmp/control.dat", points);
    text(dir, "subjects/nolist/x", "");
    text(dir, "subjects/nonorm/base-tps", "t1\n");
    let made = |s: &str| {
        for f in MADE.iter().chain(ENDED) {
            text(dir, &format!("subjects/{s}/{f}"), "");
        }
        for f in SURFACES {
            for h in ["lh", "rh"] {
                text(dir, &format!("subjects/{s}/{}", f.replace("<h>", h)), "");
            }
        }
        text(dir, &format!("subjects/{s}/stats/entowm.stats"), ENTO);
        text(
            dir,
            &format!("subjects/{s}/stats/synthseg.vol.csv"),
            VOLUMES,
        );
    };
    for b in ["b1", "b2", "b3", "b4", "b5"] {
        if !names(b) {
            continue;
        }
        let of = |f: &str| format!("subjects/{b}/{f}");
        made(b);
        let points = if b == "b2" { "t1\n" } else { "t1\nt2\n" };
        text(dir, &of("base-tps"), points);
        text(dir, &of("mri/brainmask_template.mgz"), "");
        text(dir, &of("mri/ctrl_vol.mgz"), "");
        text(dir, &of("mri/bias_vol.mgz"), "");
        text(dir, &of("mri/aseg.auto_noCCseg.label_intensities.txt"), "");
        for t in points.lines() {
            text(dir, &of(&format!("mri/transforms/{t}_to_{b}.lta")), "");
            text(dir, &of(&format!("mri/transforms/{b}_to_{t}.lta")), "");
        }
        if b == "b3" {
            text(dir, &of("mri/transforms/t1_to_b3_affine.lta"), "");
        }
        if b == "b4" || b == "b5" {
            for t in ["t1", "t2"] {
                let s = format!("{t}.long.{b}");
                made(&s);
                let own = |f: &str| format!("subjects/{s}/{f}");
                for h in ["lh", "rh"] {
                    for f in ["orig_white", "orig_pial"] {
                        text(dir, &own(&format!("surf/{h}.{f}")), "");
                    }
                }
                for f in ["brainmask", "aseg"] {
                    text(dir, &own(&format!("mri/{f}_{b}.mgz")), "");
                }
                text(dir, &own("mri/rawavg.mgz"), "");
                text(dir, &own("tmp/control.dat"), "");
                if t == "t2" {
                    text(dir, "subjects/t2/mri/orig/001-to-base.lta", "");
                    text(dir, "subjects/t2/mri/orig/002-to-base.lta", "");
                }
            }
        }
    }
    if names("b5") {
        for (f, dt) in [
            ("b5/mri/brainmask.mgz", 50),
            ("b5/mri/transforms/t2_to_b5.lta", 40),
            ("b5/surf/lh.white", 60),
            ("b5/surf/rh.sphere", 60),
            ("b5/surf/rh.pial", 70),
            ("t1/tmp/control.dat", 30),
            ("t1/mri/orig/001.mgz", 20),
        ] {
            touch(&dir.join("subjects").join(f), dt);
        }
    }
}

const LAST_FLAGS: &[&str] = &[
    "-all",
    "-autorecon2",
    "-autorecon3",
    "-autorecon-pial",
    "-autorecon-hemi lh",
    "-hemi rh",
    "-lh",
    "-rh",
    "-force-update",
    "-notime",
    "-gii",
    "-noaseg",
    "-no-use-aseg",
    "-nowmsa",
    "-randomness",
    "-openmp 2",
    "-expert in/expert5 -xopts-overwrite",
    "-curvstats",
    "-nocurvstats",
    "-cortribbon",
    "-nocortribbon",
    "-cortparc2",
    "-nocortparc2",
    "-cortparc3",
    "-pctsurfcon",
    "-hyporelabel",
    "-nohyporelabel",
    "-apas2aseg",
    "-aparc2aseg",
    "-noaparc2aseg",
    "-wmparc",
    "-nowmparc",
    "-parcstats",
    "-noparcstats",
    "-parcstats2",
    "-parcstats3",
    "-no-th3",
    "-th3",
    "-segstats",
    "-aparc+aseg-stats",
    "-balabels",
    "-nobalabels",
    "-lgi",
    "-label-exvivo-ec-avg",
    "-qcache -measure thickness",
    "-fwhm 10",
    "-vno-check",
    "-subfields",
    "-termscript my-script",
    "-stopmask-scm",
    "-T2pial",
    "-nosurfreg",
];

/// Random runs with stand-ins: a subject in a random state, one to six flags of the steps on the
/// volumes, a program that fails in one of three.
pub fn random_run_cases(seed: u64) -> Vec<Case> {
    let mut state = seed;
    let mut next = |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as usize) % n
    };
    let subjects = ["tp1", "made", "late", "edited", "new -i v/one.mgz"];
    (0..300)
        .map(|k| {
            let mut a = format!("-s {}", subjects[next(subjects.len())]);
            for _ in 0..1 + next(6) {
                a.push(' ');
                a.push_str(STEP_FLAGS[next(STEP_FLAGS.len())]);
            }
            if next(3) > 0 {
                a.push_str(" -no-v8");
            }
            if k % 4 == 3 {
                a.push_str(" -dontrun");
            }
            let mut fail = if next(3) == 0 {
                let p = stand_in::PROGRAMS[next(stand_in::PROGRAMS.len())];
                format!("{p} {} {}", 1 + next(2), 1 + next(3))
            } else {
                String::new()
            };
            // (which of the masks made side by side is the first changes)
            if a.contains("-multistrip")
                && (fail.starts_with("mri_watershed") || fail.starts_with("mri_mask"))
            {
                fail.clear();
            }
            let mut case = c("recon-all", &a).file("fail.txt", &fail);
            if next(4) == 0 {
                case = case.file("counts.txt", ["3 0", "0 5", "2 2"][next(3)]);
            }
            case
        })
        .collect()
}

/// Random runs of the steps on the surfaces with stand-ins.
pub fn random_surface_cases(seed: u64) -> Vec<Case> {
    let mut state = seed;
    let mut next = |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as usize) % n
    };
    let subjects = ["made", "late", "surfs", "moved", "surfs"];
    (0..300)
        .map(|k| {
            let mut a = format!("-s {}", subjects[next(subjects.len())]);
            for _ in 0..1 + next(7) {
                a.push(' ');
                a.push_str(SURFACE_FLAGS[next(SURFACE_FLAGS.len())]);
            }
            a.push_str(" -nocurvstats");
            let parallel = next(4) == 0;
            if parallel {
                a.push_str(" -parallel -nocurvHK");
            }
            if next(4) > 0 {
                a.push_str(" -no-v8");
            }
            if k % 5 == 4 {
                a.push_str(" -dontrun");
            }
            let fail = if next(3) == 0 {
                let p = stand_in::PROGRAMS[next(stand_in::PROGRAMS.len())];
                if parallel {
                    format!("{p} /{} 1", ["lh", "rh"][next(2)])
                } else {
                    format!("{p} {} {}", 1 + next(3), 1 + next(3))
                }
            } else {
                String::new()
            };
            let mut case = c("recon-all", &a).file("fail.txt", &fail);
            let s = a.split(' ').nth(1).expect("a subject").to_owned();
            if next(4) == 0 {
                case = case.file("euler.txt", ["2 0", "0 4", "6 8"][next(3)]);
            }
            for f in ["lh.white", "rh.pial"] {
                if next(6) == 0 {
                    case = case.file(&format!("subjects/{s}/surf/repos.{f}.json"), "{}");
                }
            }
            case
        })
        .collect()
}

const SURFACE_FLAGS: &[&str] = &[
    "-autorecon2-perhemi",
    "-autorecon2-cp",
    "-autorecon2-wm",
    "-finalsurfs",
    "-force-update",
    "-notime",
    "-lh",
    "-rh",
    "-hemi lh",
    "-gii",
    "-noaseg",
    "-no-use-aseg",
    "-randomness",
    "-openmp 3",
    "-expert in/expert4 -xopts-overwrite",
    "-tessellate",
    "-decimate",
    "-smooth1",
    "-inflate1",
    "-qsphere",
    "-fix",
    "-no-fix-with-ga",
    "-fix-diag-only",
    "-use-new-fixer",
    "-no-remesh",
    "-no-defects-cortex",
    "-autodetgwstats",
    "-seg-ghi 115",
    "-white-preaparc",
    "-stopmask-scm",
    "-fix-acj",
    "-cortex-label",
    "-smooth2",
    "-inflate2",
    "-curvHK",
    "-sphere",
    "-noneg",
    "-surfreg",
    "-jacobian_white",
    "-jacobian_dist0",
    "-avgcurv",
    "-cortparc",
    "-high-myelin 0.3",
    "-whitesurfs",
    "-pialsurfs",
    "-first-peak-d1",
    "-rip-wmsa",
    "-rip-lesion",
    "-mps_n_averages 4",
    "-T2 v/two.mgz -T2pial",
    "-FLAIR v/two.mgz -FLAIRpial",
    "-cubic",
    "-bbr-init-fsl",
];

/// The flags of the random runs.
const STEP_FLAGS: &[&str] = &[
    "-autorecon1",
    "-autorecon2-volonly",
    "-force-update",
    "-notime",
    "-clean",
    "-clean-tal",
    "-clean-lta",
    "-clean-bm",
    "-clean-aseg",
    "-clean-wm",
    "-3T",
    "-cm",
    "-lh",
    "-rh",
    "-no-cerebellum",
    "-no-emreg",
    "-no-emreg-strip",
    "-no-emreg-aseg",
    "-noaseg",
    "-nosubcortseg",
    "-no-use-aseg",
    "-usecontrolpoints",
    "-randomness",
    "-no-mprage",
    "-expert in/expert3 -xopts-overwrite",
    "-synthstrip",
    "-synthseg",
    "-cblum-from-synthseg",
    "-synthseg-for-surf",
    "-samseg",
    "-samseg-reg",
    "-emregmask in/mask.mgz",
    "-deface",
    "-talairach",
    "-talairach-nu",
    "-notalairach",
    "-use-mritotal",
    "-custom-tal-atlas mine",
    "-tal-check",
    "-notal-check",
    "-synthmorph",
    "-nuintensitycor",
    "-nonuintensitycor",
    "-skip-nu-intensity-cor",
    "-ants-n3",
    "-no-ants-n4",
    "-no-numakeuchar",
    "-normalization",
    "-normalization2",
    "-fix-mca-dura",
    "-fix-vsinus",
    "-fix-ento-wm",
    "-fix-ga",
    "-fix-acj",
    "-skullstrip",
    "-noskullstrip",
    "-multistrip",
    "-gcut",
    "-wsthresh 30",
    "-wsless",
    "-nowsgcaatlas",
    "-wstalxfm",
    "-watershed 2",
    "-gcareg",
    "-gca-output-name x",
    "-canorm",
    "-canorm-usecps",
    "-careg",
    "-bigventricles",
    "-secondpassrenorm",
    "-rmneck",
    "-skull-lta",
    "-calabel",
    "-nowmsa",
    "-ccseg",
    "-asegmerge",
    "-maskbfs",
    "-segmentation",
    "-wmseg-from-aseg",
    "-no-ants-denoise",
    "-nothicken",
    "-fill",
    "-use-new-fixer",
    "-no-allow-filled-edit",
];

/// Whether the case is one of the longitudinal stream's.
fn longitudinal(case: &Case) -> bool {
    LONG_SCRIPTS.contains(&case.prog)
        || case
            .args
            .iter()
            .any(|a| a == "t1" || a == "t3" || a == "seg1")
}

/// A `tar` file (ustar) with one small file.
fn small_tar(to: &Path, name: &str, body: &[u8]) {
    let mut h = vec![0u8; 512];
    let mut put = |at: usize, s: &str| h[at..at + s.len()].copy_from_slice(s.as_bytes());
    put(0, name);
    put(100, "0000644\0");
    put(108, "0000000\0");
    put(116, "0000000\0");
    put(124, &format!("{:011o}\0", body.len()));
    put(136, "00000000000\0");
    put(148, "        ");
    put(156, "0");
    put(257, "ustar\x0000");
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    h.extend_from_slice(body);
    h.resize(1024 + 1024, 0);
    std::fs::write(to, h).expect("written");
}

/// The names in a `tar` file, in order (its members' sizes and times are the run's).
fn tar_names(b: &[u8]) -> String {
    let field = |f: &[u8]| {
        let n = f.iter().position(|&c| c == 0).unwrap_or(f.len());
        String::from_utf8_lossy(&f[..n]).trim().to_owned()
    };
    let mut names = Vec::new();
    let mut at = 0;
    while let Some(h) = b.get(at..at + 512).filter(|h| h[0] != 0) {
        names.push(field(&h[..100]));
        let size = usize::from_str_radix(&field(&h[124..136]), 8).unwrap_or(0);
        at += 512 + size.div_ceil(512) * 512;
    }
    names.sort();
    names.iter().map(|n| format!("{n}\n")).collect()
}

/// Whether a case leaves files outside its folder (`-onlyversions` in `/tmp`), or takes several runs in the order
/// a folder gives them (`longmc`): only the probe, which gives each run a `/tmp` of its own and both sides the
/// same kind of folder, runs it.
pub fn outside(case: &Case) -> bool {
    let has = |a: &str| case.args.iter().any(|x| x == a);
    let several = case.files.iter().any(|f| f.0.contains("orig/002."));
    has("-onlyversions") || (case.prog == "longmc" && (has("t2") || several))
}

/// Random calls: three to eight flags of every kind, from a seeded generator of its own.
pub fn random_cases() -> Vec<Case> {
    let rows = larmorx_freesurfer_recon::recon_all::flags::FLAGS;
    let mut state = 81u64;
    let mut next = |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as usize) % n
    };
    let mut v = Vec::new();
    while v.len() < 400 {
        let mut case = c("recon-all", "-s tp1");
        for _ in 0..3 + next(6) {
            let row = &rows[next(rows.len())];
            let flag = row.names[next(row.names.len())];
            if matches!(
                flag,
                "-sbatch" | "-csurfdir" | "-grp" | "-echo" | "-verbose" | "-debug"
            ) {
                continue;
            }
            case.args.push(flag.to_owned());
            case.args.extend(some_arguments(flag, row.needs));
        }
        v.push(case);
    }
    v
}

/// The port's variables after its checks, with the environment's (`%NAME`), a line each: the
/// script's own are dumped at the same place.
pub fn run_variables(
    case: &Case,
    dir: &Path,
    mode: UpstreamDefects,
) -> (u8, Vec<u8>, Vec<u8>, String) {
    let settings = settings_of(case, dir, mode);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let (status, end) = larmorx_freesurfer_recon::recon_all::variables(
        &args_of(case, dir),
        &settings,
        &mut out,
        &mut err,
    );
    let mut t = String::new();
    if let Some((vars, env)) = end {
        for (k, w) in vars.iter() {
            let shown = match w.as_slice() {
                [one] => one.clone(),
                many => format!("({})", many.join(" ")),
            };
            t.push_str(&format!("{k}\t{shown}\n"));
        }
        for (k, v) in env {
            t.push_str(&format!("%{k}\t{v}\n"));
        }
    }
    (status, out, err, t)
}

/// tcsh's own variables, the environment's names it copies, and the script's temporary ones that decide
/// nothing after its checks.
const SHELL_OWN: &str = "_ cdtohome set addsuffix argv argv0 autologout command csubstnonl cwd dirstack \
     echo_style edit euid euser gid group history home killring loginsh owd path prompt prompt2 prompt3 \
     shell shlvl status tcsh term tty uid user version anyerror noglob CPAtlas CustomMaskInputBase \
     CustomMaskInputDir FlairInVolBase FlairInVolDir GCSHemi InVolBase InVolDir InputVol PWD ProgName \
     T2InVolBase T2InVolDir arg avgtif checkfile cmd cmdline curgrp f flag filledauto fname \
     found_longbaseid found_tpNid gcafile grp hasxhemi haslong hemi inputargs n ok tcsh61706 tmp_config \
     tmp_unknown_args tmpdir ts verbose echo";

/// A dump of recon-all's variables (the script's, or [`run_variables`]'), what one side's shell adds
/// left out, a line each in the names' order. An empty word and no word look the same.
pub fn variables_text(dump: &str, dir: &Path) -> String {
    let mut lines: Vec<String> = Vec::new();
    for l in mask_folders(dump, dir).lines() {
        let (name, value) = l.split_once('\t').unwrap_or((l, ""));
        let plain = name.strip_prefix('%');
        let out = match plain {
            Some(p) => {
                NOT_COMPARED.contains(&p)
                    || p == "RECON_DUMP"
                    || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            }
            None => SHELL_OWN.split_whitespace().any(|s| s == name),
        };
        if !out {
            let value = if value == "()" { "" } else { value };
            lines.push(format!("{name}\t{value}\n"));
        }
    }
    lines.sort();
    lines.concat()
}

/// The canonical text of recon-all's reading of a case's arguments by the port, and the defects named.
pub fn variables_case(case: &Case, mode: UpstreamDefects) -> (String, Vec<String>) {
    let (_tmp, dir) = fresh();
    write_fixture(&dir, case);
    let (status, out, err, vars) = run_variables(case, &dir, mode);
    let uname = uname_of(case, &dir);
    let t = format!(
        "status {status}\n--out\n{}--err\n{}--variables\n{}",
        mask(&out, &dir, &uname),
        mask(&err, &dir, &uname),
        variables_text(&vars, &dir)
    );
    (t, notices(&err))
}

/// A case whose outcome in FreeSurfer depends on its memory: not compared with it.
pub fn memory_case(k: &Case) -> bool {
    k.prog == "mri_seg_diff" && k.args.iter().any(|a| a.contains("small"))
}

const T0: u64 = 1_700_000_000;

/// Sets a file's modification time to `T0 + dt` seconds.
fn touch(p: &Path, dt: u64) {
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(T0 + dt);
    std::fs::File::options()
        .write(true)
        .open(p)
        .expect("the file")
        .set_modified(t)
        .expect("a time");
}

/// Writes a text file of the fixture, its folder made.
fn text(dir: &Path, name: &str, body: &str) {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
    std::fs::write(&p, body.replace("<D>", &dir.to_string_lossy())).expect("written");
    touch(&p, 0);
}

/// A volume of `mtype` on a grid of `n` voxels, 1 mm, with the value `f(x, y, z)`.
fn volume(mtype: i32, n: [i32; 3], f: impl Fn(i32, i32, i32) -> f64) -> Mri {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut o, mut e) = (std::io::sink(), std::io::sink());
    let mut m = mri_alloc(&mut g, &mut o, &mut e, n[0], n[1], n[2], mtype).expect("a volume");
    (m.vg.xsize, m.vg.ysize, m.vg.zsize) = (1.0, 1.0, 1.0);
    [m.vg.x_r, m.vg.x_a, m.vg.x_s] = [-1.0, 0.0, 0.0];
    [m.vg.y_r, m.vg.y_a, m.vg.y_s] = [0.0, 0.0, -1.0];
    [m.vg.z_r, m.vg.z_a, m.vg.z_s] = [0.0, 1.0, 0.0];
    let bytes = m.bytes_per_vox;
    let chunk = m.chunk.as_mut().expect("voxels");
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let i = ((z * n[1] + y) * n[0] + x) as usize * bytes;
                let v = f(x, y, z);
                match mtype {
                    MRI_UCHAR => chunk[i] = v as u8,
                    MRI_INT => chunk[i..i + 4].copy_from_slice(&(v as i32).to_le_bytes()),
                    _ => chunk[i..i + 4].copy_from_slice(&(v as f32).to_le_bytes()),
                }
            }
        }
    }
    m
}

fn put(dir: &Path, name: &str, mut m: Mri) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut o, mut e) = (std::io::sink(), std::io::sink());
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
    let env = Environment::default();
    let s = p.to_str().expect("a UTF-8 name");
    let st = mri_write(&mut g, &mut o, &mut e, &env, None, &mut m, s, None, -1);
    assert_eq!(st.ok(), Some(0));
}

/// Writes the fixture of a case into `dir` (it exists and is empty).
pub fn write_fixture(dir: &Path, case: &Case) {
    text(dir, "fsh/build-stamp.txt", &format!("{STAMP}\n"));
    text(dir, "fsh/etc/recon-config.yaml", CONFIG);
    std::fs::create_dir_all(dir.join("other")).expect("a folder");
    std::fs::create_dir_all(dir.join("subjects/s1")).expect("a folder");
    text(dir, "subjects/s2/scripts/build-stamp.txt", "old-version\n");
    match case.prog {
        "UpdateNeeded" => {
            for (n, dt) in [
                ("old", 10),
                ("mid", 20),
                ("new", 30),
                ("same", 10),
                ("a name", 40),
            ] {
                text(dir, &format!("t/{n}"), "x\n");
                touch(&dir.join("t").join(n), dt);
            }
        }
        "fsr-checkxopts" | "fs-check-version" => {
            for (n, body) in [
                ("one", "mri_convert -a\nmris_x -b 1\n"),
                ("two", "mri_convert -a\nmris_x -b 1\n  mri_convert -c\n"),
                ("blank1", "mri_convert -a\n\nmris_x -b 1\n"),
                ("blank2", "mri_convert -a\n\nmris_x -b 1\n   \n"),
                (
                    "hash",
                    "mri_convert -a\n#mri_convert -c\nmri_convert -d # x\n",
                ),
                ("empty", ""),
                ("tabs", "a\tb\nc\td\na\te\n"),
                ("last", "a 1\nb 2\na 3"),
            ] {
                text(dir, &format!("x/{n}"), body);
            }
        }
        "csvprint" => {
            let plain = "a,b,total volume\n1,2,3\n4,,6\n\n7,8,9\n";
            for (n, body) in [
                ("t.csv", plain),
                ("t.txt", "a\tb\n1\t2\n"),
                ("t.tsv", "a\tb\n1\t2\n3,4\t5\n"),
                ("empty.csv", ""),
                (
                    "quoted.csv",
                    "\"a\",b\n\"x, y\",\"say \"\"z\"\"\"\n\"two\nlines\",1\r\nit's,\"p\"q\n\"open,2\n3,4",
                ),
                ("short.csv", "a,b,c\n1,2,3\n4,5\n6\n7,8,9\n"),
                (
                    "ids.csv",
                    "RID,VISCODE,Label,v\n41,bl,P1,1.5\n41,m06,P2,2.5\n7,bl,P1,3.5\n-7,m06,P3,4.5\n10,bl\n",
                ),
            ] {
                text(dir, n, body);
            }
            std::fs::create_dir_all(dir.join("in/t.csv")).expect("a folder");
        }
        "rca-config" | "rca-config2csh" => {
            text(
                dir,
                "cfg.yaml",
                "# a file\nA:\n    value: [1, b, 2.50]\n    flags: -n\n    nargs: 3\n    descr: three\n\
                 B:\n    value: x # y\n    flags: [-m, -mm]\n    nargs: '+'\n    descr: \"more\"\n\
                 C:\n    value: yes\n    flags: -k\n    action: disable\n    descr: a switch\n\
                 D:\n    value:\n    flags: -f\n    descr: none yet\n",
            );
            text(
                dir,
                "vals.yaml",
                "A:\n    value: 010\nB:\n    value: 0x1F\nC:\n    value: 1e3\nD:\n    value: 1.5e+3\n\
                 E:\n    value: .5\nF:\n    value: ~\nG:\n    value: off\nH:\n    value: 'it is'\n\
                 I:\n    value: say \"x\"\nJ:\n    value: [a, True, 3]\nK:\n    value: 1_000\nL:\n    \
                 value: -7\nM:\n    value: 1.0e-7\nN:\n    value: 12345678901234567890.5\nO:\n    \
                 value: []\n",
            );
        }
        "mri_seg_diff" => {
            let n = [12, 10, 8];
            let lab =
                |x: i32, y: i32, z: i32| f64::from([0, 2, 41, 253][((x + 2 * y + z) % 4) as usize]);
            put(dir, "v/a.mgz", volume(MRI_UCHAR, n, lab));
            put(
                dir,
                "v/b.mgz",
                volume(MRI_INT, n, |x, y, z| {
                    if x == 3 && y > 4 {
                        1000.0
                    } else {
                        lab(x, y, z)
                    }
                }),
            );
            put(
                dir,
                "v/f.mgz",
                volume(MRI_FLOAT, n, |x, y, z| {
                    lab(x, y, z) - 0.25 * f64::from(z % 3)
                }),
            );
            put(
                dir,
                "v/d.mgz",
                volume(MRI_INT, n, |x, y, _| if x == y { 77.0 } else { 256.0 }),
            );
            put(dir, "v/big.mgz", volume(MRI_UCHAR, [14, 11, 9], lab));
        }
        "recon-all" => {
            for (name, body) in RECON_FILES {
                text(dir, name, body);
            }
            if replaced(case) || case.args.iter().any(|a| a.starts_with("v/")) {
                let f = |x: i32, y: i32, z: i32| f64::from((x * 7 + y * 5 + z * 3) % 200);
                put(dir, "v/one.mgz", volume(MRI_UCHAR, [20, 18, 16], f));
                put(
                    dir,
                    "v/two.mgz",
                    volume(MRI_UCHAR, [20, 18, 16], |x, y, z| f(y, z, x)),
                );
                put(dir, "v/other.mgz", volume(MRI_UCHAR, [20, 18, 15], f));
                put(dir, "v/four.mgz", volume(MRI_FLOAT, [8, 8, 8 * 4], f));
            }
            if case.args.iter().any(|a| a == "hand") {
                let gone = case.files.iter().find(|f| f.0 == "part.txt");
                edited_by_hand(dir, gone.map_or("", |f| f.1.as_str()));
            }
            // the installation's average subject; the subjects folder's own, whole or of an older version
            let average = |dir: &Path, at: &str, thresh: bool| {
                for l in AVERAGE {
                    for h in ["lh", "rh"] {
                        text(dir, &format!("{at}/label/{h}.{l}.label"), "a label\n");
                        if thresh {
                            text(
                                dir,
                                &format!("{at}/label/{h}.{l}.thresh.label"),
                                "a label\n",
                            );
                        }
                    }
                }
            };
            if case.args.iter().any(|a| a == "ended" || a == "again") {
                average(dir, "fsh/subjects/fsaverage", true);
                match case.files.iter().find(|f| f.0 == "average.txt") {
                    Some(f) if f.1 == "old" => average(dir, "subjects/fsaverage", false),
                    Some(f) if f.1 == "whole" => average(dir, "subjects/fsaverage", true),
                    _ => {}
                }
            }
            for s in ["made", "late", "surfs", "moved", "ended", "again"] {
                if !case.args.iter().any(|a| a == s) {
                    continue;
                }
                for f in MADE {
                    text(dir, &format!("subjects/{s}/{f}"), "");
                }
                if s == "ended" || s == "again" {
                    for f in ENDED {
                        text(dir, &format!("subjects/{s}/{f}"), "");
                    }
                }
                if ["surfs", "moved", "ended", "again"].contains(&s) {
                    for f in SURFACES {
                        for h in ["lh", "rh"] {
                            text(dir, &format!("subjects/{s}/{}", f.replace("<h>", h)), "");
                        }
                    }
                }
                text(dir, &format!("subjects/{s}/stats/entowm.stats"), ENTO);
                text(
                    dir,
                    &format!("subjects/{s}/stats/synthseg.vol.csv"),
                    VOLUMES,
                );
            }
            if replaced(case) {
                // (recon-all reads the size of these)
                for s in ["made", "late", "surfs", "moved", "ended", "again"] {
                    if case.args.iter().any(|a| a == s) {
                        for f in ["orig/001", "rawavg", "orig"] {
                            let to = dir.join(format!("subjects/{s}/mri/{f}.mgz"));
                            std::fs::create_dir_all(to.parent().expect("a folder"))
                                .expect("a folder");
                            std::fs::copy(dir.join("v/one.mgz"), &to).expect("copied");
                            touch(&to, 0);
                        }
                    }
                }
            }
            if case.args.iter().any(|a| a == "again") {
                for (f, dt) in AGAIN {
                    touch(&dir.join("subjects/again").join(f), *dt);
                }
            }
            if case.args.iter().any(|a| a == "moved") {
                for (f, dt) in MOVED {
                    touch(&dir.join("subjects/moved").join(f), *dt);
                }
            }
            if case.args.iter().any(|a| a == "late") {
                for (f, dt) in NEWER {
                    touch(&dir.join("subjects/late").join(f), *dt);
                }
            }
        }
        _ => {}
    }
    if longitudinal(case) {
        time_points(dir, case);
    }
    for (name, body) in &case.files {
        let newer = name.strip_prefix('+').and_then(|n| n.split_once(' '));
        let (dt, name) = newer.map_or((0, name.as_str()), |(dt, n)| {
            (dt.parse().expect("seconds"), n)
        });
        text(dir, name, body);
        touch(&dir.join(name), dt);
        #[cfg(unix)]
        if name.starts_with("bin/") {
            use std::os::unix::fs::PermissionsExt;
            let run = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(dir.join(name), run).expect("a program");
        }
    }
    if case.args.iter().any(|a| a == "<D>/old.tar") {
        small_tar(&dir.join("old.tar"), "./from-the-tar", b"kept\n");
    }
}

/// The environment of a case in `dir` (what `check.py` gives both sides).
pub fn env_of(case: &Case, dir: &Path) -> Vec<(String, String)> {
    let d = dir.to_string_lossy().into_owned();
    let mut env: Vec<(String, String)> = [
        ("FREESURFER_HOME", "<D>/fsh"),
        ("FREESURFER", "<D>/fsh"),
        ("SUBJECTS_DIR", "<D>/subjects"),
        ("HOME", "<D>"),
        ("PWD", "<D>"),
        ("LC_ALL", "C"),
        ("LANG", "C"),
        ("TZ", "UTC"),
        ("USER", "probe"),
        ("FS_DISABLE_LANG", "1"),
        ("OMP_NUM_THREADS", "1"),
        ("PATH", "/usr/bin:/bin"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), v.replace("<D>", &d)))
    .collect();
    for (k, v) in &case.env {
        env.retain(|(n, _)| n != k);
        if let Some(v) = v {
            env.push((k.clone(), v.replace("<D>", &d)));
        }
    }
    env
}

pub fn args_of(case: &Case, dir: &Path) -> Vec<String> {
    let d = dir.to_string_lossy();
    case.args.iter().map(|a| a.replace("<D>", &d)).collect()
}

/// The port's run of a case in `dir`: its status and streams.
pub fn run_port(case: &Case, dir: &Path, mode: UpstreamDefects) -> (u8, Vec<u8>, Vec<u8>) {
    let settings = settings_of(case, dir, mode);
    let p = larmorx_freesurfer_recon::registry::find(case.prog).expect("a registered program");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut run = || (p.run)(&args_of(case, dir), &settings, &mut out, &mut err);
    let status = if replaced(case) {
        with_stand_in(player(dir), run)
    } else {
        run()
    };
    (status, out, err)
}

/// The stand-ins of a case in `dir`, for the port.
pub fn player(dir: &Path) -> StandIn {
    let dir = dir.to_path_buf();
    std::sync::Arc::new(move |s: &Settings, prog: &str, args: &[String]| {
        if !stand_in::plays(prog) {
            return None;
        }
        let env = |k: &str| {
            let v = s.env.get(k).map(|v| v.to_string_lossy().into_owned());
            v.unwrap_or_default()
        };
        let call = stand_in::Call {
            case: &dir,
            cwd: s.dir.as_deref().expect("a folder"),
            env: &env,
            prog,
            args,
        };
        Some(call.play())
    })
}

fn settings_of(case: &Case, dir: &Path, mode: UpstreamDefects) -> Settings {
    let mut env = env_of(case, dir);
    // (a file in the place of larmorx's program for `talairach_avi`: recon-all asks whether there is one)
    let stamp = dir.join("fsh/build-stamp.txt");
    env.push((
        "LARMORX_BIN".to_owned(),
        stamp.to_string_lossy().into_owned(),
    ));
    if cfg!(windows) {
        // the system's own temporary folder
        for k in ["TMP", "TEMP"] {
            if let Ok(v) = std::env::var(k) {
                env.push((k.to_owned(), v));
            }
        }
    }
    Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs(env),
        dir: Some(dir.to_path_buf()),
    }
}

/// A date as `date` prints it in the C locale at `b[i..]`: its length.
fn date_at(b: &[u8], i: usize) -> Option<usize> {
    // `Www Mmm dd hh:mm:ss Z yyyy`
    let s = b.get(i..i + 20)?;
    let shape = b"aaa aaa _d dd:dd:dd ";
    let fits = s.iter().zip(shape).all(|(&c, &p)| match p {
        b'a' => c.is_ascii_alphabetic(),
        b'd' => c.is_ascii_digit(),
        b'_' => c == b' ' || c.is_ascii_digit(),
        _ => c == p,
    });
    if !fits {
        return None;
    }
    let rest = &b[i + 20..];
    let z = rest.iter().take_while(|c| !c.is_ascii_whitespace()).count();
    let tail = rest.get(z..z + 5)?;
    (z > 0 && tail[0] == b' ' && tail[1..].iter().all(u8::is_ascii_digit)).then_some(20 + z + 5)
}

/// `tmp.` and its random letters at `b[i..]`: their length (mktemp's ten, FreeSurfer's six).
fn temp_at(b: &[u8], i: usize) -> Option<usize> {
    if !b[i..].starts_with(b"tmp.") {
        return None;
    }
    let n = b[i + 4..]
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric())
        .count();
    (n == 6 || n == 10).then_some(4 + n)
}

/// The names of the case's folder in a text, `<D>`; the official programs' folder, `<FSBIN>`.
fn mask_folders(t: &str, dir: &Path) -> String {
    let mut t = t.replace("\r\n", "\n");
    if let Ok(b) = std::env::var("FS_RECON_PROBE_BIN") {
        t = t.replace(&b, "<FSBIN>");
    }
    let mut names = vec![dir.to_path_buf()];
    if let Ok(p) = std::fs::canonicalize(dir) {
        names.push(p);
    }
    let mut names: Vec<String> = names
        .iter()
        .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_owned())
        .collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    names.dedup();
    for n in names {
        t = t.replace(&n, "<D>").replace(&n.replace('\\', "/"), "<D>");
    }
    if cfg!(windows) {
        // (a backslash before a quote is the script's text)
        t = t
            .replace("\\'", "\u{1}")
            .replace('\\', "/")
            .replace('\u{1}', "\\'");
    }
    if cfg!(windows) {
        // where Windows keeps temporary files (the case's own folder is below it, and masked)
        for k in ["TMP", "TEMP"] {
            if let Ok(v) = std::env::var(k) {
                t = t.replace(&v.replace('\\', "/"), "/tmp");
            }
        }
    }
    t.replace("<D>/fsh/bin", "<FSBIN>")
}

/// A text with what varies masked.
pub fn mask(raw: &[u8], dir: &Path, uname: &str) -> String {
    let mut t = mask_minute(&mask_folders(&String::from_utf8_lossy(raw), dir));
    if !uname.is_empty() {
        t = t.replace(uname, "<uname>");
    }
    if let Ok(r) = std::fs::read_to_string("/etc/os-release") {
        t = t.replace(&r, "");
        if let Some(l) = r.lines().find(|l| l.starts_with("PRETTY_NAME=")) {
            let name = l["PRETTY_NAME=".len()..].replace(['"', '(', ')'], "");
            t = t.replace(&name.replace(' ', "-"), "<os>");
        }
    }
    let mut lines = String::new();
    let mut traceback = false;
    let mut restart = false;
    let mut last = String::new();
    for l in t.lines() {
        // a Python traceback: its last line
        if l == "Traceback (most recent call last):" {
            traceback = true;
            continue;
        }
        if traceback && l.starts_with(' ') {
            continue;
        }
        // (an exception inside another's handler)
        if traceback && l.is_empty() {
            continue;
        }
        traceback = false;
        // `ls -l` of a file, larmorx's notices
        if l.starts_with("-rw")
            || l.starts_with("larmorx: ")
            || l.starts_with("@#@FSTIME ")
            || l.starts_with("@#@FSLOADPOST ")
            // (fs_time's, only where GNU time is installed: the probe compares them apart)
            || l.starts_with("Command exited with non-zero status ")
        {
            continue;
        }
        // the numbers of the commands that ran side by side: how many there were is compared
        // (the lines for the second one on reach the log beside what the commands said)
        if let Some(rest) = l.strip_prefix("Waiting for PID ") {
            let ids = rest
                .split_once(" of (")
                .map(|(id, all)| (id, all.split(' ').next()));
            if ids.is_some_and(|(id, first)| first.map(|f| f.trim_end_matches(')')) != Some(id)) {
                continue;
            }
        }
        // -restart: the names tar prints, the environment and the variables, up to the next step
        if l.starts_with("Create Restart File ") || l.starts_with("Restart using ") {
            restart = true;
            lines.push_str(l);
            lines.push('\n');
            continue;
        }
        restart &= !l.starts_with("#-----");
        if restart {
            continue;
        }
        let l = if l.starts_with("Waiting for PID ") || l.starts_with("PIDs (") {
            let n = l.split('(').nth(1).map_or(0, |t| t.split(' ').count());
            format!("{} {n} side by side", &l[..4])
        } else if l.starts_with("SynthSeed ") {
            "SynthSeed <n>".to_owned()
        } else if l.starts_with("Longmc-Run-Time-Sec ") {
            "Longmc-Run-Time-Sec <n>".to_owned()
        } else if l.starts_with("Longmc-Run-Time-") {
            l.replace(|c: char| c.is_ascii_digit(), "n")
        } else if l.starts_with("pid ") {
            "pid <n>".to_owned()
        } else if l.starts_with("ERROR: current group (") {
            "ERROR: current group <x>".to_owned()
        } else if let Some(i) = l.find("  ProgramVersion: ") {
            l[..i].to_owned()
        } else if ["hostname ", "user     ", "sysname  ", "machine  "]
            .iter()
            .any(|k| l.starts_with(k))
        {
            format!("{} <x>", &l[..8])
        } else {
            l.to_owned()
        };
        last.clear();
        let b = l.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if let Some(n) = date_at(b, i) {
                last.push_str("<date>");
                i += n;
            } else if let Some(n) = temp_at(b, i) {
                last.push_str("tmp.<x>");
                i += n;
            } else {
                let ch = l[i..].chars().next().expect("a character");
                last.push(ch);
                i += ch.len_utf8();
            }
        }
        lines.push_str(&last);
        lines.push('\n');
    }
    // (a stand-in's file read as a volume: its type is letters of the case's folder)
    let t = mask_number(&in_order(&lines), "unsupported MRI data type: ");
    let t = mask_number(&t, "tmp.make_upright.");
    mask_number(&t, "fs-check-version-test-")
}

/// `rm -v`'s lines of files one after the other in order: it takes a folder's files as they come.
fn in_order(t: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    for l in t.lines() {
        if l.starts_with("removed '") {
            run.push(l);
            continue;
        }
        run.sort_unstable();
        out.append(&mut run);
        out.push(l);
    }
    run.sort_unstable();
    out.append(&mut run);
    out.iter().map(|l| format!("{l}\n")).collect()
}

/// The digits after `before`, `<n>`.
fn mask_number(t: &str, before: &str) -> String {
    let mut parts = t.split(before);
    let mut o = parts.next().unwrap_or("").to_owned();
    for p in parts {
        o.push_str(before);
        o.push_str("<n>");
        o.push_str(p.trim_start_matches(|c: char| c.is_ascii_digit()));
    }
    o
}

/// Every file and folder below `dir` (not the installation's), in order, a folder's name with `/`.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p == dir.join("fsh") || p == dir.join("tmp") {
                continue;
            }
            if p.is_dir() {
                stack.push(p.clone());
            }
            all.push(p);
        }
    }
    all.sort();
    all
}

fn hex(h: impl AsRef<[u8]>) -> String {
    h.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The variables of the environment one side's shell or system adds.
const NOT_COMPARED: &[&str] = &[
    "HOSTTYPE",
    "VENDOR",
    "OSTYPE",
    "MACHTYPE",
    "SHLVL",
    "LOGNAME",
    "GROUP",
    "HOST",
    "PATH",
    "PWD",
    "FS_LICENSE",
    "TMP",
    "TEMP",
    "LARMORX_BIN",
];
/// The lines of tcsh's `limit` and of `free`.
const SYSTEM_LINES: &[&str] = &[
    "cputime ",
    "filesize ",
    "datasize ",
    "stacksize ",
    "coredumpsize ",
    "memoryuse ",
    "vmemoryuse ",
    "descriptors ",
    "memorylocked ",
    "maxproc ",
    "maxlocks ",
    "maxsignal ",
    "maxmessage ",
    "maxnice ",
    "maxrtprio ",
    "maxrttime ",
    "Mem: ",
    "Swap: ",
    "               total ",
];

/// One of recon-all's records, masked: the system's lines out, the environment in order.
fn record(name: &str, t: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut env: Vec<String> = Vec::new();
    let is_env = name.ends_with(".env") || name.ends_with(".env.bak");
    for l in t.lines() {
        if SYSTEM_LINES.iter().any(|k| l.starts_with(k)) {
            continue;
        }
        // (`free`'s lines stand between two empty ones, `limit`'s where a system tells them)
        if l.is_empty() && lines.last().is_some_and(String::is_empty) {
            continue;
        }
        if l.starts_with("########") && lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        match l.split_once('=') {
            Some((k, _)) if is_env && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => {
                if !NOT_COMPARED.contains(&k) {
                    env.push(l.to_owned());
                }
            }
            _ => {
                let k = l.split(' ').next().unwrap_or("");
                lines.push(match k {
                    "HOST" | "PROCESSID" | "PROCESSOR" | "OS" if l != k => format!("{k} <x>"),
                    // (the number's form is compared, not its digits)
                    "RUNTIME_HOURS" | "#@#%#" => l.replace(|c: char| c.is_ascii_digit(), "n"),
                    _ => l.to_owned(),
                });
            }
        }
    }
    env.sort();
    lines.extend(env);
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// A file of a run: its text masked, or, of a volume, the digest of what it holds.
fn content(p: &Path, dir: &Path, uname: &str) -> String {
    use sha2::{Digest, Sha256};
    let name = p.to_string_lossy();
    if name.ends_with(".mgz") || name.ends_with(".nii.gz") {
        let mut g = Globals::new(UpstreamDefects::Reproduce);
        let (mut o, mut e) = (std::io::sink(), std::io::sink());
        let env = Environment::default();
        let m = larmorx_freesurfer_io::mriio::mri_read_volume(
            &mut g, &mut o, &mut e, &env, None, &name,
        );
        return match m {
            Ok(Some(m)) => format!(
                "volume {} {} {} {} type {} {}",
                m.width,
                m.height,
                m.depth,
                m.nframes,
                m.mtype,
                hex(Sha256::digest(m.chunk.as_deref().unwrap_or(&[])))
            ),
            _ => {
                // (a stand-in's file says what made it)
                let t = std::fs::read(p).unwrap_or_default();
                if t.starts_with(stand_in::MADE_BY.as_bytes()) {
                    mask(&t, dir, uname)
                } else {
                    "an unreadable volume".to_owned()
                }
            }
        };
    }
    if name.ends_with("proc.status") || (name.ends_with("cpuinfo") && !name.contains("fsh")) {
        let own = if name.ends_with("cpuinfo") {
            "processor"
        } else {
            "Name:"
        };
        let t = std::fs::read(p).unwrap_or_default();
        return format!(
            "the system's own words: {}\n",
            t.starts_with(own.as_bytes())
        );
    }
    if name.ends_with("orig_nu.log") {
        // (fs_time's lines over the program's: their figures' lengths are the run's)
        let b = std::fs::read(p).unwrap_or_default();
        if ["@#@FSTIME ", "Command exited "]
            .iter()
            .any(|k| b.starts_with(k.as_bytes()))
        {
            return "the times over the program's lines\n".to_owned();
        }
    }
    if name.ends_with(".tar") {
        return tar_names(&std::fs::read(p).unwrap_or_default());
    }
    if name.ends_with("recon-all.local-copy") {
        return "the script\n".to_owned();
    }
    let t = mask(&std::fs::read(p).unwrap_or_default(), dir, uname);
    if name.ends_with("calls.txt") {
        return calls_in_order(&t);
    }
    if name.contains("scripts") || t.contains("program versions used") {
        record(&name, &t)
    } else {
        t
    }
}

/// The calls of the stand-ins, those of one program after the other in the names' order: programs that
/// run side by side are written down as they start.
fn calls_in_order(t: &str) -> String {
    let mut lines: Vec<&str> = t.lines().collect();
    let prog = |l: &str| l.split(' ').next().unwrap_or("").to_owned();
    for part in lines.chunk_by_mut(|a, b| prog(a) == prog(b)) {
        part.sort_unstable();
    }
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// The canonical text of a run in `dir`.
pub fn outcome(dir: &Path, status: u8, out: &[u8], err: &[u8], uname: &str) -> String {
    let out = mask(out, dir, uname);
    let out = if out.contains("recon-all-run-time-hours") || out.contains("program versions used") {
        record("", &out)
    } else {
        out
    };
    let mut t = format!(
        "status {status}\n--out\n{out}--err\n{}--files\n",
        mask(err, dir, uname)
    );
    for p in walk(dir) {
        let rel = p.strip_prefix(dir).expect("below");
        let mut rel = rel.to_string_lossy().replace('\\', "/");
        // (an edited transform is kept under the run's date)
        if let Some(k) = rel.find("bak/talairach.xfm.") {
            rel.truncate(k + "bak/talairach.xfm.".len());
        }
        if p.is_dir() {
            t.push_str(&format!("== {rel}/\n"));
        } else {
            t.push_str(&format!("== {rel}\n{}", content(&p, dir, uname)));
            if !t.ends_with('\n') {
                t.push('\n');
            }
        }
    }
    t
}

/// The defects a run's notices name.
pub fn notices(err: &[u8]) -> Vec<String> {
    let t = String::from_utf8_lossy(err);
    let mut ids: Vec<String> = Vec::new();
    for l in t.lines().filter(|l| l.starts_with("larmorx: ")) {
        if l.contains("not reproduced") {
            ids.push("UNMODELLED".to_owned());
        }
        for word in l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
            if word
                .strip_prefix("FS-")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                && !ids.iter().any(|i| i == word)
            {
                ids.push(word.to_owned());
            }
        }
    }
    ids
}

/// A new folder's physical name (macOS's and Windows' temporary folders have two), and its guard.
fn fresh() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().expect("a folder");
    let top = std::fs::canonicalize(tmp.path()).expect("a folder");
    let top = PathBuf::from(top.to_string_lossy().trim_start_matches(r"\\?\"));
    let dir = top.join("case");
    std::fs::create_dir_all(&dir).expect("a folder");
    (tmp, dir)
}

/// Whether a debug build, or another system than Linux, runs case `k` of a set of `n`: one of eight; of a
/// large set, or of real runs with stand-ins (each waits for the clock), one of forty (a few seconds in all).
pub fn quick(case: &Case, k: usize, n: usize) -> bool {
    k % (if n >= 280 || replaced(case) { 40 } else { 8 }) == 3
}

/// Whether the default's text of a case is the same on every system: the case neither names this
/// system or its temporary folder (or asks for its `/proc`), nor runs a program of its own (or the system's `tar`), nor makes a link to a file that is
/// not there.
pub fn portable(case: &Case) -> bool {
    let has = |a: &str| case.args.iter().any(|x| x == a);
    let own = |f: &str| f.contains("allowed-os") || f == "bin/sbatch";
    let system =
        case.files.iter().any(|f| own(&f.0)) || case.env.iter().any(|v| v.0 == "SET_FS_CMD_TIMING");
    let link = ["-no-emreg", "-no-emreg-aseg", "-no-emreg-strip"]
        .iter()
        .any(|a| has(a));
    !(system
        || has("--test")
        || (has("-sbatch") && case.env.iter().any(|v| v.0 == "FS_SBATCH_ACCOUNT"))
        || has("-termscript")
        || has("-skip-nu-intensity-cor")
        || (has("-restart") && replaced(case))
        || (link && !has("-dontrun")))
}

/// `uname -a` as the case's run prints it (some systems tell their name through the environment).
fn uname_of(case: &Case, dir: &Path) -> String {
    let env = Environment::from_pairs(env_of(case, dir));
    larmorx_freesurfer_volumes::script::uname_a(&env)
}

/// Runs a case of the port in a fresh folder: its canonical text and the defects it names.
pub fn run_case(case: &Case, mode: UpstreamDefects) -> (String, Vec<String>) {
    let (_tmp, dir) = fresh();
    write_fixture(&dir, case);
    let (status, out, err) = run_port(case, &dir, mode);
    let uname = uname_of(case, &dir);
    (outcome(&dir, status, &out, &err, &uname), notices(&err))
}

/// How a call names a file whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whole {
    /// `/` between the folders.
    Slashes,
    /// `C:\folder\t1.mgz`.
    Drive,
    /// `\\server\share\folder\t1.mgz` (the system's own share of the drive).
    Share,
}

/// `-sbatch`: the call given to the queue. The queue's program is a small script that writes down what it is given.
pub fn sbatch_cases() -> Vec<Case> {
    let queue = "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '<D>/given'\n\
                 echo Submitted batch job 7\necho a warning >&2\nexit <n>\n";
    let call = |words: &str, status: &str| {
        c("recon-all", words)
            .env("PATH", "<D>/bin:/usr/bin:/bin")
            .file("bin/sbatch", &queue.replace("<n>", status))
    };
    let mut v: Vec<Case> = [
        "-s tp1 -all -sbatch part -sbatch-account acc",
        "-all -sbatch part -sbatch-account acc -s new -i <D>/in/T1.mgz -openmp 8",
        "-s tp1 -all -parallel -sbatch part -sbatch-account acc -sbatch-jobname a.job",
        "-sbatch part -sbatch-jobname job -sbatch-account acc -s tp1 -sd <D>/other -no-v8 -all",
        "-s tp1 -all -sbatch one -sbatch two -sbatch-account a -sbatch-account b",
        "-sbatch part -sbatch-account acc -all",
        "-s deep/er -sbatch part -sbatch-account acc -curvHK",
        "-s tp1 -autorecon3 -expert in/expert -sbatch part -sbatch-account acc",
        "-long tp1 base1 -all -sbatch part -sbatch-account acc",
        "-s tp1 -all -sbatch part",
        "-s tp1 -dontrun -curvHK -sbatch part -sbatch-account acc -no-sbatch",
        "-s tp1 -all -sbatch",
        "-s tp1 -all -sbatch part -sbatch-account",
        "-s tp1 -all -sbatch part -sbatch-jobname",
        "-s tp1 -all -nosuchflag -sbatch part -sbatch-account acc",
    ]
    .iter()
    .map(|a| call(a, "0"))
    .collect();
    let plain = "-s tp1 -all -sbatch part";
    v.push(call(plain, "0").env("FS_SBATCH_ACCOUNT", "ours"));
    v.push(call(plain, "0").env("FS_SBATCH_ACCOUNT", ""));
    v.push(call(plain, "3").env("FS_SBATCH_ACCOUNT", "ours"));
    // no queue here
    v.push(c("recon-all", plain).env("FS_SBATCH_ACCOUNT", "ours"));
    // the options of FreeSurfer 8's stream and the folder's own come before the call's
    v.push(
        call("-s tp1 -all -v8 -sbatch part", "0")
            .env("FS_SBATCH_ACCOUNT", "ours")
            .file(
                "subjects/global-expert-options.txt",
                "recon-all -notal-check\n",
            ),
    );
    v
}

/// The minute in the name of a queue's log (`.yyyy.mm.hh.mm`, with the day by default).
fn mask_minute(t: &str) -> String {
    let mut o = String::new();
    let mut rest = t;
    while let Some(k) = rest.find("/sbatch/sbatch.") {
        let (before, name) = rest.split_at(k);
        let end = name.find(|c: char| c.is_whitespace()).unwrap_or(name.len());
        let (name, after) = name.split_at(end);
        let digits = |p: &&str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
        let n = name.rsplit('.').take_while(digits).count();
        let kept = name.rsplitn(n + 1, '.').last().unwrap_or(name);
        o += &format!("{before}{kept}{}", ".<n>".repeat(n));
        rest = after;
    }
    o + rest
}

/// The case with every file of its folder that it names, named whole. `None`: it names none.
pub fn whole_names(case: &Case, how: Whole) -> Option<Case> {
    let mut last = "";
    let named = case.args.iter().any(|a| {
        let folder = ["-csurfdir", "-patch"].contains(&std::mem::replace(&mut last, a));
        folder || (!a.starts_with('-') && a.contains(['/', '.']))
    });
    if !named {
        return None;
    }
    let (_tmp, dir) = fresh();
    write_fixture(&dir, case);
    let mut one = case.clone();
    let mut named = false;
    for a in &mut one.args {
        if !a.is_empty() && !a.starts_with(['-', '<']) && dir.join(a.as_str()).exists() {
            *a = format!("<D>/{a}");
        }
        if a.starts_with("<D>/") {
            named = true;
            *a = match how {
                Whole::Slashes => continue,
                Whole::Drive => a.replace('/', "\\"),
                Whole::Share => a.replace("<D>", "<S>").replace('/', "\\"),
            };
        }
    }
    named.then_some(one)
}

/// The name of `dir` by the system's own share of its drive, where that can be reached.
fn shared(dir: &str) -> Option<String> {
    let (drive, rest) = dir.split_once(r":\")?;
    let name = format!(r"\\localhost\{drive}$\{rest}");
    Path::new(&name).is_dir().then_some(name)
}

/// [`variables_case`] of `named` (`<S>`: the case's folder by its share) in the folder of `case`: `None` without such
/// a share.
pub fn read_as(case: &Case, named: &Case, mode: UpstreamDefects) -> Option<String> {
    let (_tmp, dir) = fresh();
    write_fixture(&dir, case);
    let (uname, d) = (uname_of(case, &dir), dir.to_string_lossy().into_owned());
    let mut named = named.clone();
    let mut share = String::new();
    if named.args.iter().any(|a| a.starts_with("<S>")) {
        share = shared(&d)?;
        for a in &mut named.args {
            *a = a.replace("<S>", &share);
        }
    }
    let (status, _, err, vars) = run_variables(&named, &dir, mode);
    let drive = |t: String| {
        if share.is_empty() {
            t
        } else {
            t.replace(&share, &d)
        }
    };
    let err = mask(
        drive(String::from_utf8_lossy(&err).into_owned()).as_bytes(),
        &dir,
        &uname,
    );
    let vars = variables_text(&drive(vars), &dir);
    Some(format!("status {status}\n--err\n{err}--variables\n{vars}"))
}

/// [`run_case`] of `named` in the folder of `case`.
pub fn run_as(case: &Case, named: &Case, mode: UpstreamDefects) -> String {
    let (_tmp, dir) = fresh();
    write_fixture(&dir, case);
    let uname = uname_of(case, &dir);
    let (status, out, err) = run_port(named, &dir, mode);
    // (Python's text of a name doubles its `\`)
    let one = |b: &[u8]| String::from_utf8_lossy(b).replace(r"\\", r"\").into_bytes();
    outcome(&dir, status, &one(&out), &one(&err), &uname)
}
