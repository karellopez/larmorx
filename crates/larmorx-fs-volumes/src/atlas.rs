// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's Gaussian classifier atlases (`.gca`), read by the clean room of the atlas programs
//! (`larmorx-fs-atlas`).

use larmorx_core::defects::FS_167;
use larmorx_fs_atlas::gca::Atlas;
use larmorx_fs_atlas::mgh::Place;
use larmorx_fs_core::Process;
use larmorx_fs_core::process::codes;

/// The atlas a file holds, or none after the reader's message.
pub fn read(p: &mut Process, name: &[u8]) -> Option<Atlas> {
    match Atlas::read(name, &Place(None)) {
        Ok(atlas) => Some(atlas),
        Err(e) => {
            if e.errno != 0 {
                p.errno = e.errno;
            }
            if e.message.windows(9).any(|w| w == b"file ends") {
                p.note(
                    &FS_167,
                    "an atlas that its file cuts is an error (FreeSurfer goes on with memory contents)",
                );
            }
            p.error_printf(codes::BAD_FILE, &e.message);
            None
        }
    }
}
