// SPDX-License-Identifier: Apache-2.0
//! A script's temporary folder as `fs_temp_dir` makes it (`specs/freesurfer-classic-small.md` §3): a new empty folder `tmp.XXXXXX`, six
//! letters or digits that nobody can foresee.

use larmorx_core::defects::FS_2203;
use larmorx_fs_core::temp::directory_is_writable;
use larmorx_fs_core::{Process, Stop};

/// The variable that names the place of temporary files before any other.
const PLACE: &str = "FS_TMPDIR";

/// `fs_temp_dir --base <base>`: a new folder in `base`. A base where nothing can be made is an error (FS-2203: FreeSurfer goes on to the
/// next place without a word).
pub(crate) fn folder(p: &mut Process, base: &[u8]) -> Result<Vec<u8>, Stop> {
    if !directory_is_writable(base) {
        let told = [
            "an error, where FreeSurfer makes it in another folder",
            "made in another folder",
        ];
        p.note(
            &FS_2203,
            format!(
                "no temporary folder can be made in the output's folder: {}",
                told[usize::from(p.mode().reproduce())]
            ),
        );
        if p.mode().fix() {
            p.fatal(
                1,
                &[b"Can not write to temporary directory ", base].concat(),
            )?;
        }
    }
    placed(p, base, |p| p.make_temp_dir())
}

/// `mktemp`'s empty file `tmp.XXXXXX` in `base`.
pub(crate) fn file(p: &mut Process, base: &[u8]) -> Result<Vec<u8>, Stop> {
    placed(p, base, |p| p.make_temp_file(b""))
}

/// What `make` makes in `base`. (The variable is the small program's own: the script's environment keeps what it had.)
fn placed(
    p: &mut Process,
    base: &[u8],
    make: impl FnOnce(&mut Process) -> Result<Vec<u8>, Stop>,
) -> Result<Vec<u8>, Stop> {
    let before = p.env.get(PLACE).map(<[u8]>::to_vec);
    p.env.set(PLACE.as_bytes(), base);
    let made = make(p);
    match before {
        Some(value) => p.env.set(PLACE.as_bytes(), &value),
        None => p.env.remove(PLACE.as_bytes()),
    }
    made
}
