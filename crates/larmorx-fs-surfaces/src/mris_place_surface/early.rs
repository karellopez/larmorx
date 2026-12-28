// SPDX-License-Identifier: Apache-2.0
//! The volumes read while the surface is made ready: taking a compressed file apart is work for one thread, and the surface leaves the
//! others idle for longer than that. What a volume's reader has to say is said in its place: a file about which it says anything at all is
//! read again there.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Environment, Process, Stop};

/// Only whether anything was written.
struct Said(Arc<AtomicBool>);

impl Write for Said {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.store(true, Relaxed);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A volume, and the reader's `errno`.
type Read = Mutex<Option<(Mri, i32)>>;

/// Files and what they hold.
pub(crate) struct Early<'a> {
    env: Environment,
    mode: UpstreamDefects,
    diagnostics: (u64, i32),
    files: Vec<(&'a [u8], OnceLock<Read>)>,
}

impl<'a> Early<'a> {
    /// Those of `names` that are FreeSurfer's own files, compressed.
    pub fn new(p: &Process, names: impl Iterator<Item = &'a Vec<u8>>) -> Early<'a> {
        let names = names.filter(|n| n.ends_with(b".mgz"));
        Early {
            env: p.env.clone(),
            mode: p.mode(),
            diagnostics: (p.gdiag, p.gdiag_no),
            files: names.map(|n| (&n[..], OnceLock::new())).collect(),
        }
    }

    /// The reading of each file, for other threads.
    pub fn work(&self) -> Vec<Box<dyn FnOnce() + Send + '_>> {
        let all = self.files.iter().map(|(name, read)| {
            let work = move || {
                read.get_or_init(|| Mutex::new(self.read(name)));
            };
            Box::new(work) as Box<dyn FnOnce() + Send + '_>
        });
        all.collect()
    }

    /// A volume, if its reader has nothing to say.
    fn read(&self, name: &[u8]) -> Option<(Mri, i32)> {
        let said = Arc::new(AtomicBool::new(false));
        let to = || Box::new(Said(said.clone()));
        let mut p = Process::new(self.env.clone(), self.mode, to(), to());
        (p.gdiag, p.gdiag_no) = self.diagnostics;
        let m = p.mri_read_whole(name).ok().flatten()?;
        (!said.load(Relaxed) && p.notices().is_empty()).then_some((m, p.errno))
    }

    /// `MRIread(name)`: what another thread has read or is reading, else read now.
    pub fn volume(&self, p: &mut Process, name: &[u8]) -> Result<Option<Mri>, Stop> {
        let file = self.files.iter().find(|(n, _)| *n == name);
        let read = file.and_then(|(_, read)| {
            // (nobody has begun: read here)
            let read = read.get_or_init(|| Mutex::new(None));
            read.lock().unwrap_or_else(PoisonError::into_inner).take()
        });
        let Some((m, errno)) = read else {
            return p.mri_read_whole(name);
        };
        p.errno = errno;
        Ok(Some(m))
    }
}
