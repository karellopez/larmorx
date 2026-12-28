// SPDX-License-Identifier: Apache-2.0
//! A piece of a program in a run of its own, beside the program's.
//!
//! [`Apart`] is such a run: what it says waits until it is given to the program's own streams. [`at_once`] reads several files at once with
//! it, and gives what one after the other would have given.

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::segmentation::parallel;

/// A stream into memory: its bytes, and how many of them were flushed.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<(Vec<u8>, usize)>>);

impl Write for Kept {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.1 = kept.0.len();
        Ok(())
    }
}

impl Kept {
    /// What was written, or what of it was flushed.
    fn take(&self, flushed_only: bool) -> Vec<u8> {
        let (mut all, flushed) =
            std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        if flushed_only {
            all.truncate(flushed);
        }
        all
    }

    fn is_empty(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .is_empty()
    }
}

/// A run beside `p`'s, on another thread perhaps: its messages wait until [`Apart::join`] puts them where they belong.
pub struct Apart {
    pub process: Process,
    out: Kept,
    err: Kept,
}

impl Apart {
    pub fn new(p: &Process) -> Apart {
        let (out, err) = (Kept::default(), Kept::default());
        let mut process = Process::new(
            p.env.clone(),
            p.mode(),
            Box::new(out.clone()),
            Box::new(err.clone()),
        );
        process.progname.clone_from(&p.progname);
        process.set_io_threads(p.io_threads());
        Apart { process, out, err }
    }

    /// What it wrote on standard output and on standard error, its notices left out.
    pub fn said(self) -> [Vec<u8>; 2] {
        [self.out.take(false), self.err.take(false)]
    }

    /// Whether nothing went wrong: no line on standard error, no notice.
    fn went_well(&self) -> bool {
        self.err.is_empty() && self.process.notices().as_slice().is_empty()
    }

    /// Its messages and notices given to `p`; without the lines of standard output that were not flushed when they are `lost`.
    pub fn join(mut self, p: &mut Process, lost: bool) {
        p.put_out(&self.out.take(lost));
        p.put_err(&self.err.take(false));
        for n in self.process.take_notices().as_slice() {
            p.note(n.defect, n.detail.clone());
        }
    }
}

/// `N` files read at once by `read(run, k)`, where there are threads for it: what one after the other would give and say. None when there are no
/// threads, when a file is not there and when a reader has a message or a notice: nothing was said then, and the program reads them in turn.
pub fn at_once<T: Send, const N: usize>(
    p: &mut Process,
    read: impl Fn(&mut Process, usize) -> Result<Option<T>, Stop> + Sync,
) -> Option<[T; N]> {
    let threads = p.io_threads();
    if threads < 2 || N < 2 {
        return None;
    }
    let mut runs: Vec<(Apart, Option<T>)> = Vec::with_capacity(N);
    for _ in 0..N {
        let mut run = Apart::new(p);
        run.process.set_io_threads((threads / N).max(1));
        runs.push((run, None));
    }
    parallel(threads.min(N), || {
        let each = runs.par_iter_mut().enumerate().with_max_len(1);
        each.for_each(|(k, (run, to))| *to = read(&mut run.process, k).ok().flatten());
    });
    if !runs.iter().all(|(run, to)| to.is_some() && run.went_well()) {
        return None;
    }
    let mut all = Vec::with_capacity(N);
    for (run, to) in runs {
        p.errno = run.process.errno;
        run.join(p, false);
        all.extend(to);
    }
    all.try_into().ok()
}

#[cfg(test)]
mod tests {
    use larmorx_fs_core::process::Environment;

    use super::*;

    fn run(threads: usize) -> (Process, Kept, Kept) {
        let (out, err) = (Kept::default(), Kept::default());
        let mut p = Process::new(
            Environment::default(),
            larmorx_core::defects::UpstreamDefects::Fix,
            Box::new(out.clone()),
            Box::new(err.clone()),
        );
        p.set_io_threads(threads);
        (p, out, err)
    }

    #[test]
    fn what_is_read_at_once_is_said_in_turn() {
        for threads in [2, 3, 8] {
            let (mut p, out, _) = run(threads);
            let read = |p: &mut Process, k: usize| {
                p.put_out(format!("file {k}\n").as_bytes());
                Ok(Some(k * 2))
            };
            assert_eq!(at_once::<_, 3>(&mut p, read), Some([0, 2, 4]));
            assert_eq!(out.take(false), b"file 0\nfile 1\nfile 2\n");
        }
        assert_eq!(at_once::<_, 3>(&mut run(1).0, |_, k| Ok(Some(k))), None);
    }

    #[test]
    fn a_message_leaves_the_files_to_be_read_in_turn() {
        for end in [Ok(None), Err(Stop::Exit(1)), Ok(Some(1))] {
            let (mut p, out, err) = run(8);
            let read = |p: &mut Process, k: usize| {
                p.put_out(format!("file {k}\n").as_bytes());
                if k == 1 {
                    p.put_err(b"no such file\n");
                    return end.clone();
                }
                Ok(Some(k))
            };
            assert_eq!(at_once::<_, 3>(&mut p, read), None);
            assert!(out.is_empty() && err.is_empty());
        }
    }
}
