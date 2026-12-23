// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `bbregister` on the inputs of `mri_segreg`'s: the script from a registration given (a
//! `register.dat`, an LTA), so without `tkregister2_cmdl`, which is another program.
//! Shared by the test `bbregister_golden` and the example `fs_bbregister_golden`.
#![allow(dead_code)]

#[path = "../mri_segreg_golden/common.rs"]
pub mod segreg;

use larmorx_freesurfer_cortex::bbregister::main as program;
use segreg::cases::Golden;

/// The script's cases.
pub fn golden() -> Golden {
    Golden {
        run: program::run,
        cases: segreg::split(&CASES),
        inputs,
        mask,
    }
}

const CASES: [&str; 14] = [
    "--init-reg reg.lta --mov three.mgh --mid-frame --t2 --6 --reg out.dat --initcost i.txt --rms rms.txt --tol 1e-2 --tol1d 1e-2 --nmax 1 --nsub 3",
    "--init-reg reg.dat --s a --mov func.mgh --bold --reg new/out.txt --9 --tol 1e-2 --tol1d 1e-2 --nmax 1 --nsub 3 --lh-only --gm-proj-abs 1.5 --wm-proj-abs 1 --epi-mask --init-reg-out first.dat --o moved.mgh",
    "--init-reg reg.dat --mov t1.mgh --t1 --reg out.dat --no-pass1 --no-brute2 --nearest --slope2 0.3 --tol 1e-2 --tol1d 1e-2 --nmax 1 --nsub 3 --cost-fail 0.000001",
    "--init-reg reg.dat --mov func.mgh --abs --reg out.dat --initcost i.txt --brute1max 1 --brute1delta 1 --subsamp1 20 --tol 1e-2 --tol1d 1e-2 --nmax 1 --nsub 3",
    "--init-reg reg.dat --mov func.mgh --t2 --init-surf-cost cost0 --init-surf-cost-only --no-cortex-label",
    "--init-reg reg.dat --mov reg.dat --t2 --reg out.dat --nolog",
    "--init-reg reg.dat --mov func.mgh --t2",
    "--init-reg reg.dat --mov func.mgh --reg out.dat",
    "--init-reg nosuch.dat",
    "--s a --mov func.mgh --t2 --reg out.dat --init-best --init-best-coreg",
    "--vsm vsm.mgh --vsm-pedir 4",
    "--zz",
    "--version",
    "",
];

/// The lines that name the machine, the day, the run's process and the time it took.
fn mask(text: &str) -> String {
    let own = [
        "Linux ",
        "FREESURFER_HOME ",
        "Started at ",
        "Ended   at ",
        "BBR-Run-Time-Sec ",
    ];
    let mut out = String::new();
    for l in segreg::mask(text).split_inclusive('\n') {
        if let Some(w) = own.iter().find(|w| l.starts_with(*w)) {
            out += w;
            out += "...\n";
            continue;
        }
        // `date`'s line, the script by its installed name, `uname -a` elsewhere than on Linux
        let w: Vec<&str> = l.split_whitespace().collect();
        let date = w.len() == 6 && w[3].matches(':').count() == 2;
        let system = w.len() > 5 && (l.starts_with("Darwin ") || l.starts_with("Windows"));
        if date || system {
            out += "...\n";
            continue;
        }
        let l = match l.find("/bin/bbregister ") {
            Some(p) => &l[p..],
            None => l,
        };
        // the process' number in the names of temporary files
        let mut rest = l;
        while let Some((at, name)) = ["tmp.bbregister.", "islta.", "init.reg."]
            .iter()
            .filter_map(|n| rest.find(n).map(|p| (p, *n)))
            .min()
        {
            let (before, after) = rest.split_at(at + name.len());
            out += before;
            rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        }
        out += rest;
    }
    out
}

fn inputs() -> Vec<(String, Vec<u8>)> {
    let mut all = segreg::inputs();
    // (what `mri_surf2surf` reads for `--rms`)
    for h in ["lh", "rh"] {
        let white = all
            .iter()
            .find(|(n, _)| *n == format!("a/surf/{h}.white"))
            .map(|(_, b)| b.clone())
            .expect("a surface");
        all.push((format!("a/surf/{h}.sphere.reg"), white));
    }
    all.push(("home/sources.csh".to_owned(), b"# (golden)\n".to_vec()));
    let axes = "xras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\n";
    let geometry = |name: &str, size: &str, voxel: &str| {
        format!(
            "valid = 1  # volume info valid\nfilename = {name}\nvolume = {size}\nvoxelsize = {voxel}\n{axes}cras   = 1.0 2.0 -1.5\n"
        )
    };
    let lta = format!(
        "type      = 14\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n\
         0.96875 -0.25 0.0 1.5\n0.25 0.96875 0.0 -1.0\n0.0 0.0 1.0 0.75\n0.0 0.0 0.0 1.0\n\
         src volume info\n{}dst volume info\n{}subject a\nfscale 0.15\n",
        geometry("three.mgh", "32 18 18", "3.0 3.0 3.0"),
        geometry("orig.mgz", "14 12 10", "8.0 6.0 7.0")
    );
    all.push(("reg.lta".to_owned(), lta.into_bytes()));
    all
}
