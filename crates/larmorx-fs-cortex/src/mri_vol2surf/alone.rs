// SPDX-License-Identifier: Apache-2.0
//! The programs of their own among `mri_vol2surf`'s options (spec §5): each runs where it is read and ends the program.

use larmorx_fs_core::{Process, Stop};

use super::options::Options;

/// The program `name` with the words after it: how it ends.
pub(crate) fn run(p: &mut Process, _o: &mut Options, name: &[u8], _after: &[Vec<u8>]) -> Stop {
    p.put_err(&[b"larmorx does not run ", name, b" yet\n"].concat());
    Stop::Exit(1)
}
