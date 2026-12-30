// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fname2stem <name>` (`scripts/fname2stem`, 60 lines of csh): a file's name without its extension (`mgh`,
//! `mgz`, `nii`, `nii.gz`, `img`, `bhdr`, `annot`, `m3z`, `gii`), its folder kept (`./x.mgz` gives `x`);
//! another name: `ERROR: cannot determine stem`, status 1. The file need not exist. FS-2084: a file in the root folder, capitals.

use std::io::Write;

use larmorx_core::defects::FS_2084;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh::{basename, dirname, inside};
use larmorx_freesurfer_volumes::script::{Flow, Sh};

use crate::common::{raw, run_script};

/// The script's name.
pub const NAME: &str = "fname2stem";
const EXTENSIONS: &[&str] = &[
    "mgh", "mgz", "nii", "nii.gz", "img", "bhdr", "annot", "m3z", "gii",
];

/// `fname2stem`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    let [name] = args else {
        raw(
            sh,
            "fname2stem filename\n  Converts the name of a file to a stem\n  \
             Eg, f.mgh f.nii f.nii.gz would return f\n  \
             The file does not need to exist. See also stem2fname\n",
        );
        return Err(1);
    };
    sh.check_name("the argument", name);
    let stem = stem(name);
    // (the shell takes the folder's `/`, or the name's own, for a division)
    if basename(name) == "/" || (stem.is_some() && dirname(name) == "/") {
        if sh.reproduce() {
            sh.notice(
                &FS_2084,
                "fname2stem: a name in the root folder: the shell's message, as in FreeSurfer",
            );
            return sh.stop("Division by 0.");
        }
        sh.notice(
            &FS_2084,
            "fname2stem: a name in the root folder taken (FreeSurfer's script stops)",
        );
    }
    let Some(stem) = stem else {
        sh.say("ERROR: cannot determine stem");
        return Err(1);
    };
    sh.echo(&[stem]);
    Ok(())
}

/// A run whose name's extension [`stem`] does not know (`001.MGZ`), in `longmc`: the shell's message.
pub fn unread(sh: &mut Sh, name: &str) -> Flow {
    if sh.reproduce() {
        sh.notice(
            &FS_2084,
            format!("longmc: {name}: the shell's message, as in FreeSurfer"),
        );
        return sh.stop("set: Variable name must contain alphanumeric characters.");
    }
    sh.notice(
        &FS_2084,
        format!(
            "longmc: {name} taken (FreeSurfer's script stops at the capitals of its extension)"
        ),
    );
    Ok(())
}

/// The name without its extension; `None` when it has none of the list.
pub fn stem(name: &str) -> Option<String> {
    let (folder, file) = (dirname(name), basename(name));
    let s = EXTENSIONS.iter().find_map(|e| {
        file.strip_suffix(&format!(".{e}"))
            .filter(|s| !s.is_empty())
    })?;
    Some(match folder.as_str() {
        "." => s.to_owned(),
        "/" => format!("/{s}"),
        _ => inside(&folder, s),
    })
}
