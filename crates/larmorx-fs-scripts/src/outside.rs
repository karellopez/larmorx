// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's data files that a script reads: those of its installation where there is one, else larmorx's own data cache, filled from
//! FreeSurfer's server when a file is needed for the first time ([`larmorx_core::assets`]).

use larmorx_core::assets;
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::as_path;
use larmorx_fs_core::{Process, Stop};

/// The whole name of a data file by its path in FreeSurfer's folder. One that is nowhere and cannot be fetched ends the script with a message that
/// says where it was looked for. (With `reproduce` a script reads FreeSurfer's folder alone: this is not asked then.)
pub(crate) fn file(p: &mut Process, path: &str) -> Result<Vec<u8>, Stop> {
    let from = p.env.clone();
    let env = |name: &str| Some(as_path(from.non_empty(name)?).into_os_string());
    let mut say = |line: &str| p.put_err(format!("larmorx: {line}\n").as_bytes());
    match assets::need("freesurfer", path, &env, &mut say) {
        Ok(found) => {
            let mut name = os_bytes(found.as_os_str());
            if cfg!(windows) {
                for c in name.iter_mut().filter(|c| **c == b'\\') {
                    *c = b'/';
                }
            }
            Ok(name)
        }
        Err(missing) => {
            p.put_err(format!("ERROR: {missing}\n").as_bytes());
            Err(Stop::Exit(1))
        }
    }
}
