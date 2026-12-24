// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `make_upright <input> <output> <transform>` (`scripts/make_upright`, 78 lines of csh): a head turned upright: the
//! image registered to itself with left and right exchanged (`mri_convert --left-right-reverse-pix`,
//! `mri_robust_register --satit`), half of that transform applied. `rca-base-init` makes the base of a single time
//! point with it. The mirrored image and the whole transform go into a temporary folder beside the output.
//!
//! FS-2082: a failure of either program is not noticed (status 0, "make_upright done"); by default it is the
//! script's own.

use std::io::Write;

use larmorx_core::defects::FS_2082;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh::{dirname, split_output};
use larmorx_freesurfer_volumes::script::{Flow, Sh};

use super::words;
use crate::common::{raw, run_script};
use crate::runner;

/// The script's name.
pub const NAME: &str = "make_upright";
const USAGE: &str = "\n   Usage: make_upright input.mgz output.mgz map.lta\n\n   Description: \n    \
                     Registers input to the left/right reversed version using \n    \
                     mri_robust_register and making use of the half-way space, resulting\n    \
                     in an upright, forward facing head position\n\n   Reference:\n    \
                     Highly Accurate Inverse Consistent Registration: A Robust Approach, M.\n    \
                     Reuter, H.D. Rosas, B. Fischl.  NeuroImage 53(4):1181-1196, 2010.\n    \
                     DOI-Link http://dx.doi.org/10.1016/j.neuroimage.2010.07.020 \n    \
                     Pre-Print http://reuter.mit.edu/papers/reuter-robreg10.pdf \n\n\
                     make_upright 8.2.0\n\n";

/// `make_upright`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    let [input, output, map, ..] = args else {
        raw(sh, USAGE);
        return Err(1);
    };
    for a in &args[..3] {
        sh.check_name("the argument", a);
    }
    let folder = split_output(&dirname(output)).join(" ");
    let tmp = format!("{folder}/tmp.make_upright.{}", std::process::id());
    sh.mkdir_p(&tmp);
    let mirrored = format!("{tmp}/tmp_reverse.mgz");
    let mut cmd = words("mri_convert --left-right-reverse-pix");
    cmd.extend([input.clone(), mirrored.clone()]);
    let first = runner::straight(sh, &cmd[0], &cmd[1..]);
    let mut cmd = words("mri_robust_register --mov");
    cmd.extend([input.clone(), "--dst".to_owned(), mirrored]);
    cmd.extend(words("--satit --lta"));
    cmd.extend([format!("{tmp}/tmp_reverse.lta"), "--halfmov".to_owned()]);
    cmd.extend([output.clone(), "--halfmovlta".to_owned(), map.clone()]);
    // (the script's command goes over several lines: `echo` prints a blank more at each)
    let line = cmd.join(" ");
    let line = ["--mov", "--dst", "--lta", "--halfmov", "--halfmovlta"]
        .iter()
        .fold(line, |l, f| {
            l.replacen(&format!(" {f} "), &format!("  {f} "), 1)
        });
    sh.say(&line);
    let status = match (first, runner::straight(sh, &cmd[0], &cmd[1..])) {
        (first, 0) => first,
        (_, second) => second,
    };
    sh.rm_rf(&tmp);
    if status != 0 {
        let reproduce = sh.reproduce();
        sh.notice(
            &FS_2082,
            if reproduce {
                "make_upright: a program failed: status 0, as in FreeSurfer"
            } else {
                "make_upright: a program failed: its status is make_upright's (FreeSurfer's script goes on and ends with 0)"
            },
        );
        if !reproduce {
            return Err(status);
        }
    }
    raw(sh, "make_upright done\n\n");
    Ok(())
}
