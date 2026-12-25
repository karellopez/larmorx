// SPDX-License-Identifier: Apache-2.0
//! Work shared out over threads that calls the library: each job has a process of its own, without streams, and what the processes note
//! goes to the program's in the jobs' order, whatever thread ran them.

use std::sync::{Mutex, PoisonError};

use larmorx_core::defects::{Notice, UpstreamDefects};
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_surf::threads::each;

/// What a job left: its number, its notices, its end.
type Left = (usize, Vec<Notice>, Result<(), Stop>);

/// Every job done, each on a silent process; the notices, and the first job's end that was not a good one.
pub(crate) fn each_apart<J: Send>(
    p: &mut Process,
    threads: usize,
    jobs: Vec<J>,
    work: impl Fn(&mut Process, J) -> Result<(), Stop> + Sync,
) -> Result<(), Stop> {
    let (env, mode): (Environment, UpstreamDefects) = (p.env.clone(), p.mode());
    let left: Mutex<Vec<Left>> = Mutex::default();
    let jobs = jobs.into_iter().enumerate().collect();
    each(threads, jobs, |(k, job)| {
        let mut quiet = Process::silent(env.clone(), mode);
        let ended = work(&mut quiet, job);
        let notices = quiet.take_notices().into_vec();
        if ended.is_err() || !notices.is_empty() {
            let mut left = left.lock().unwrap_or_else(PoisonError::into_inner);
            left.push((k, notices, ended));
        }
    });
    let mut left = left.into_inner().unwrap_or_else(PoisonError::into_inner);
    left.sort_unstable_by_key(|l| l.0);
    for (_, notices, ended) in left {
        for n in notices {
            p.note(n.defect, n.detail);
        }
        ended?;
    }
    Ok(())
}
