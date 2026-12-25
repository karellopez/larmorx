// SPDX-License-Identifier: Apache-2.0
//! Work shared out over threads: each piece of the output belongs to one job, so the result is the same for every count.

use std::sync::{Mutex, PoisonError};

use rayon::prelude::*;

/// `work` done by a team of `threads` threads that stays together: every [`each`] inside it finds them waiting, where it otherwise starts
/// its own. For programs of many short loops.
pub fn team<T: Send>(threads: usize, work: impl FnOnce() -> T + Send) -> T {
    if threads <= 1 {
        return work();
    }
    match rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
        Ok(pool) => pool.install(work),
        // (no more threads to be had: the same work without them)
        Err(_) => work(),
    }
}

/// Every job done, on up to `threads` threads, this one among them.
pub fn each<J: Send>(threads: usize, jobs: Vec<J>, work: impl Fn(J) + Sync) {
    if threads <= 1 || jobs.len() <= 1 {
        jobs.into_iter().for_each(work);
        return;
    }
    if rayon::current_thread_index().is_some() {
        jobs.into_par_iter().with_max_len(1).for_each(&work);
        return;
    }
    let many = threads.min(jobs.len());
    let left = Mutex::new(jobs.into_iter());
    let run = || {
        loop {
            let next = left.lock().unwrap_or_else(PoisonError::into_inner).next();
            match next {
                Some(j) => work(j),
                None => return,
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 1..many {
            // (fewer threads do the same work)
            let _ = std::thread::Builder::new().spawn_scoped(s, run);
        }
        run();
    });
}

/// `list` in pieces of `size`, each with its first index.
pub fn pieces<T>(list: &mut [T], size: usize) -> Vec<(usize, &mut [T])> {
    list.chunks_mut(size.max(1))
        .enumerate()
        .map(|(k, c)| (k * size.max(1), c))
        .collect()
}

/// A list of `n` things, each made from its number, on up to `threads` threads.
#[inline(always)]
pub fn filled<T: Copy + Default + Send>(
    threads: usize,
    n: usize,
    make: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    let mut list = vec![T::default(); n];
    each(threads, pieces(&mut list, 8192), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            *to = make(first + i);
        }
    });
    list
}

/// The ranges FreeSurfer's reproducible sums cut `0..n` into (`specs/freesurfer-surfio.md` §41): at most 128.
pub fn ranges(n: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    let m = n.min(128);
    let mut at = 0;
    (0..m).map(move |i| {
        let size = (n - at) / (m - i);
        let r = at..at + size;
        at += size;
        r
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_cover_every_index_once() {
        for n in [0, 1, 5, 128, 129, 1000, 245_764] {
            let mut at = 0;
            for r in ranges(n) {
                assert_eq!(r.start, at);
                assert!(!r.is_empty());
                at = r.end;
            }
            assert_eq!(at, n);
        }
    }

    #[test]
    fn filled_by_number() {
        for n in [0, 1, 20_000] {
            assert!(
                filled(3, n, |i| 3 * i)
                    .iter()
                    .enumerate()
                    .all(|(i, &x)| x == 3 * i)
            );
        }
    }

    #[test]
    fn every_job_once() {
        for threads in [1, 3, 8] {
            let mut v = vec![0u32; 1000];
            let mut add = || {
                each(threads, pieces(&mut v, 7), |(first, c)| {
                    for (k, x) in c.iter_mut().enumerate() {
                        *x += (first + k) as u32;
                    }
                });
            };
            add();
            team(threads, add);
            assert!(v.iter().enumerate().all(|(i, &x)| 2 * i as u32 == x));
        }
    }
}
