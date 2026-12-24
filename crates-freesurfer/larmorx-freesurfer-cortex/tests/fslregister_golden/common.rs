// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `fslregister` on the inputs of `bbregister`'s: the calls that end before the first program of
//! FSL's (`flirt.fsl`), which no test machine has: the command line, what must be there, the two conversions.
//! Shared by the test `fslregister_golden` and the example `fs_fslregister_golden`.
#![allow(dead_code)]

#[path = "../bbregister_golden/common.rs"]
pub mod bbregister;

pub use bbregister::segreg::cases;
use bbregister::segreg::split;
use cases::Golden;
use larmorx_freesurfer_cortex::fslregister::main as program;

/// The script's cases.
pub fn golden() -> Golden {
    Golden {
        run: program::run,
        cases: split(&CASES),
        inputs,
        mask,
    }
}

const CASES: [&str; 23] = [
    "",
    "--help",
    "--version",
    "-version",
    "--s a --mov x--help",
    "--s a --zz x",
    "--s",
    "--mov func.mgh --reg out.dat",
    "--s zz --mov func.mgh --reg out.dat",
    "--s a --reg out.dat",
    "--s a --mov nosuch.mgh --reg out.dat",
    "--s a --mov func.mgh",
    "--s a --mov func.mgh --reg out.dat --initfslmat nosuch.mat",
    "--s a --mov func.mgh --reg out.dat --initfslmat reg.dat --initxfm",
    // the reference, the frame
    "--s a --mov func.mgh --reg out.dat --fsvol nosuch --tmp keep",
    "--s a --mov func.mgh --reg out.dat --fsvol nosuch.mgz --tmp keep --nolog",
    "--s a --mov reg.dat --reg out.dat --fsvol orig --tmp keep",
    "--s a --mov three.mgh --reg out.dat --fsvol orig.mgz --frame 9 --tmp keep",
    "--s a --mov three.mgh --reg logged.dat --fsvol orig --frame 9 --tmp keep --niters 4 --cost mutualinfo",
    "--s a --mov three.mgh --reg nodir/out.dat --fsvol orig --tmp keep",
    // the options that are only kept until FLIRT runs
    "--s zz --out o.mgh --dof 7 --bins 64 --niters 2 --maxangle 30 --betfunc --betmov --nobetmov --betfvalue 0.3 --betref --noinitxfm --initxfm",
    "--s zz --trans --notrans --no-trans --allow-swap --noallow-swap --no-allow-swap --fslmat m --template-out t --mid-frame --lta l --bbr b",
    "--s zz --segreg b --bbr-mask --bbr-no-mask --no-new-schedule --nocleanup --cleanup --no-log --nolog --reg",
];

/// The lines that name the machine, the day and the process, as in `bbregister`'s; the machine's name alone on its line
/// stands before `uname -a`'s.
pub fn mask(text: &str) -> String {
    let mut out = String::new();
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut system = None;
    for (k, l) in lines.iter().enumerate() {
        if ["fslregister 8.2.0\n", "mni152reg 8.2.0\n"].contains(l) && lines.len() > k + 2 {
            system = Some(k + 1);
        }
        // the version, the machine's name, `uname -a`, `nIters`
        let after = system.is_some_and(|s| k == s || k == s + 1)
            && lines[system.unwrap_or(0) + 2..]
                .first()
                .is_some_and(|n| n.starts_with("nIters "));
        out += if after { "...\n" } else { l };
    }
    bbregister::segreg::mask(&bbregister_lines(&out))
}

/// The masks of `bbregister`'s golden text that hold for every script.
fn bbregister_lines(text: &str) -> String {
    (bbregister::golden().mask)(text)
}

pub fn inputs() -> Vec<(String, Vec<u8>)> {
    let mut all = (bbregister::golden().inputs)();
    // (FSL's schedules, whose place the script looks at before anything else)
    for name in ["fsl.5.0.2.xyztrans.sch", "flirt.newdefault.20080811.sch"] {
        all.push((format!("home/bin/{name}"), b"# (golden)\n".to_vec()));
    }
    all.push((
        "logged.dat.fslregister.log".to_owned(),
        b"the log before\n".to_vec(),
    ));
    all
}
