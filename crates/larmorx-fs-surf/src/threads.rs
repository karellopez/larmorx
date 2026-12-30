// SPDX-License-Identifier: Apache-2.0
//! Work shared out over threads: each piece of the output belongs to one job, so the result is the same for every count.

use std::sync::{Mutex, PoisonError};

use larmorx_fs_core::files::Here;
use rayon::prelude::*;

/// `work` done by a team of `threads` threads that stays together: every [`each`] inside it finds them waiting, where it otherwise starts
/// its own. For programs of many short loops.
pub fn team<T: Send>(threads: usize, work: impl FnOnce() -> T + Send) -> T {
    let threads = larmorx_core::parallel::allowed(threads);
    if threads <= 1 {
        return work();
    }
    let here = Here::now();
    let pool = rayon::ThreadPoolBuilder::new().start_handler(move |_| here.stay());
    match pool.num_threads(threads).build() {
        Ok(pool) => pool.install(work),
        // (no more threads to be had: the same work without them)
        Err(_) => work(),
    }
}

/// How many threads the team has that this is called in; 1 without one.
pub fn team_size() -> usize {
    match rayon::current_thread_index() {
        Some(_) => rayon::current_num_threads(),
        None => 1,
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
    let many = larmorx_core::parallel::allowed(threads).min(jobs.len());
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
    let here = Here::now();
    std::thread::scope(|s| {
        for _ in 1..many {
            // (fewer threads do the same work)
            let _ = std::thread::Builder::new().spawn_scoped(s, || here.enter(run));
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

/// The same with `piece` things to a job: for things that take so long that eight thousand are too many for the threads to end together.
#[inline(always)]
pub fn filled_by<T: Copy + Default + Send>(
    threads: usize,
    n: usize,
    piece: usize,
    make: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    let mut list = vec![T::default(); n];
    each(threads, pieces(&mut list, piece), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            *to = make(first + i);
        }
    });
    list
}

/// `main` on this thread while the others of its team see to `aside`, which may not count on being done before `main` asks for what they make
/// (a `OnceLock` makes it then, or waits for who makes it). Without a team they are left out.
pub fn beside<T>(aside: Vec<Box<dyn FnOnce() + Send + '_>>, main: impl FnOnce() -> T) -> T {
    if rayon::current_thread_index().is_none() || rayon::current_num_threads() <= 1 {
        return main();
    }
    rayon::in_place_scope(|s| {
        for work in aside {
            s.spawn(|_| work());
        }
        main()
    })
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
    fn beside_the_main_work() {
        use std::sync::OnceLock;
        for threads in [1, 2, 5] {
            let made: [OnceLock<usize>; 3] = Default::default();
            let sum = team(threads, || {
                let aside = made.iter().enumerate().map(|(k, m)| {
                    let work = move || {
                        m.get_or_init(|| k + 1);
                    };
                    Box::new(work) as Box<dyn FnOnce() + Send + '_>
                });
                beside(aside.collect(), || {
                    let asked = made.iter().enumerate();
                    asked.map(|(k, m)| *m.get_or_init(|| k + 1)).sum::<usize>()
                })
            });
            assert_eq!(sum, 6);
            let thrice = filled_by(threads, 1000, 64, |i| 3 * i);
            assert!(thrice.iter().enumerate().all(|(i, &x)| x == 3 * i));
        }
    }

    #[test]
    fn a_folder_goes_with_the_work() {
        let dir = tempfile::tempdir().expect("a folder");
        let name = dir.path().to_str().expect("a plain name");
        let here = Here::at(name.as_bytes()).expect("the folder");
        let same = || {
            let jobs: Vec<u32> = (0..64).collect();
            each(4, jobs, |_| {
                assert_eq!(Here::now().folder(), here.folder());
            });
        };
        here.enter(same);
        here.enter(|| team(4, same));
        assert_eq!(Here::now().folder(), None);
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
