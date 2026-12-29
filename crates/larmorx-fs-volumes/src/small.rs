// SPDX-License-Identifier: Apache-2.0
//! What the small programs of volumes share: volumes read on as many threads as they are worth.
//!
//! FreeSurfer's programs hold their volumes and little else. A file read on several threads needs some megabytes for its
//! pieces beside the volume, which is little beside a volume of numbers of four bytes and much beside one of bytes, which
//! one thread has read in some hundredths of a second.

use std::io::{Read, Seek, SeekFrom};

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use crate::apart::at_once;
use crate::input::Reader;

/// A volume below this many bytes is read on one thread, a larger one on a few.
const WORTH_THREADS: u64 = 24 << 20;
const FEW: usize = 4;

/// `MRIread` of the volumes of one program.
#[derive(Default)]
pub struct Volumes(Reader);

impl Volumes {
    /// The volume, or none after the reader's message.
    pub fn read(&mut self, p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
        let threads = p.io_threads();
        let small = content_size(name).is_some_and(|n| n < WORTH_THREADS);
        p.set_io_threads(if small { 1 } else { threads.min(FEW) });
        let read = self.0.read_named(p, name);
        p.set_io_threads(threads);
        read
    }

    /// The volume, or the program's end with status 1 after the reader's message.
    pub fn need(&mut self, p: &mut Process, name: &[u8]) -> Result<Mri, Stop> {
        self.read(p, name)?.ok_or(Stop::Exit(1))
    }

    /// Several volumes that are read one after the other: at once where there are threads.
    pub fn need_all<const N: usize>(
        &mut self,
        p: &mut Process,
        names: [&[u8]; N],
    ) -> Result<[Mri; N], Stop> {
        // (a reader each: only one that has a message would have to know of the others, and then they are read in turn)
        if let Some(all) = at_once(p, |p, k| Volumes::default().read(p, names[k])) {
            return Ok(all);
        }
        let mut all = Vec::with_capacity(N);
        for name in names {
            all.push(self.need(p, name)?);
        }
        all.try_into().map_err(|_| Stop::Exit(1))
    }
}

/// How many bytes a file holds, a compressed one's as its last four bytes say.
fn content_size(name: &[u8]) -> Option<u64> {
    let mut file = std::fs::File::open(path_of(name)).ok()?;
    let size = file.metadata().ok()?.len();
    let mut magic = [0; 2];
    file.read_exact(&mut magic).ok()?;
    if magic != [0x1f, 0x8b] {
        return Some(size);
    }
    let mut end = [0; 4];
    file.seek(SeekFrom::End(-4)).ok()?;
    file.read_exact(&mut end).ok()?;
    Some(u64::from(u32::from_le_bytes(end)))
}
