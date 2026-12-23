// SPDX-License-Identifier: Apache-2.0
//! `fs_temp_file` (`specs/fs_temp_file.md`): makes a new empty file in the temporary folder and
//! prints its name.

use larmorx_core::defects::FS_1171;
use larmorx_fs_core::temp::directory_is_writable;
use larmorx_fs_core::{Process, Stop};

use crate::argparse::{Flag, Kind, Parsed, Takes, parse};

/// The variable that names the temporary folder before any other.
const FOLDER: &[u8] = b"FS_TMPDIR";

const FLAGS: [Flag; 3] = [
    Flag::new(Some(b"-s"), b"--suffix", Takes::One(Kind::Text)),
    Flag::new(Some(b"-b"), b"--base", Takes::One(Kind::Text)),
    Flag::new(None, b"--scratch", Takes::No),
];

/// The command line.
pub(crate) fn program(process: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let help = include_bytes!("fs_temp_file.help.txt");
    let Parsed::Run(given) = parse(process, argv, &FLAGS, help)? else {
        return Ok(0);
    };
    let suffix = given.text(0).unwrap_or_default();
    let file = make(process, suffix, given.text(1), given.has(2))?;
    process.put_out(&[&file[..], b"\n"].concat());
    Ok(0)
}

/// A new empty file `<folder>/tmp.XXXXXX<suffix>`, its name as printed. The folder: `base`, else
/// `FS_TMPDIR`'s, else `/scratch` when asked for, else the other variables' or `/tmp`
/// ([`Process::base_temp_dir`]). A `base` that cannot be used is an error (FS-1171: FreeSurfer
/// goes on to the other folders without a message).
pub fn make(
    process: &mut Process,
    suffix: &[u8],
    base: Option<&[u8]>,
    scratch: bool,
) -> Result<Vec<u8>, Stop> {
    if scratch && !process.env.is_set("FS_TMPDIR") {
        process.env.set(FOLDER, b"/scratch");
    }
    if let Some(base) = base {
        if !directory_is_writable(base) {
            let fix = process.mode().fix();
            let what = if fix {
                "an error, where FreeSurfer makes it in another folder without a message"
            } else {
                "made in another folder"
            };
            process.note(
                &FS_1171,
                format!("no file can be made in --base's folder: {what}"),
            );
            if fix {
                let message = [b"Can not write to temporary directory ", base].concat();
                process.fatal(1, &message)?;
            }
        }
        process.env.set(FOLDER, base);
    }
    process.make_temp_file(suffix)
}
