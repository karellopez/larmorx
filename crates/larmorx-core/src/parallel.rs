// SPDX-License-Identifier: Apache-2.0
//! Running work on an explicit number of threads.
//!
//! Every larmorx entry point takes `n_threads` (CLAUDE.md rule 5): there is no global thread
//! setting and no environment variable. `0` means "all logical CPUs".

use std::cell::Cell;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// The thread pool could not be created.
#[derive(Debug, thiserror::Error)]
#[error("could not start a pool of {n_threads} threads: {source}")]
pub struct ThreadPoolError {
    pub n_threads: usize,
    #[source]
    source: rayon::ThreadPoolBuildError,
}

/// `n_threads`, with 0 replaced by the number of logical CPUs.
pub fn resolve_threads(n_threads: usize) -> usize {
    if n_threads == 0 {
        std::thread::available_parallelism().map_or(1, NonZeroUsize::get)
    } else {
        n_threads
    }
}

/// What [`at_most`] set; 0: no limit.
static LIMIT: AtomicUsize = AtomicUsize::new(0);

/// Lets this process use at most `limit` threads at once from here on, whatever a call asks for (`None`: no limit), for a process that shares a
/// machine's threads with others: its programs do their work on fewer threads and say and write what they do for the number that they were given.
pub fn at_most(limit: Option<usize>) {
    LIMIT.store(limit.unwrap_or(0), Ordering::Relaxed);
}

/// The limit that [`at_most`] set: this process is a part of a run that shares out a machine's threads and its memory.
pub fn limit() -> Option<usize> {
    Some(LIMIT.load(Ordering::Relaxed)).filter(|&n| n > 0)
}

thread_local! {
    /// What [`sharing`] set for what this thread starts; 0: no limit of its own.
    static SHARE: Cell<usize> = const { Cell::new(0) };
}

/// Runs `f` with at most `limit` threads for each of its calls, beside whatever other threads of this process do ([`at_most`] is for all of them):
/// two pieces of work side by side then share a machine's threads. The limit is this thread's; one that `f` starts takes it over with [`share`].
pub fn sharing<R>(limit: Option<usize>, f: impl FnOnce() -> R) -> R {
    struct Back(usize);
    impl Drop for Back {
        fn drop(&mut self) {
            SHARE.set(self.0);
        }
    }
    let _back = Back(SHARE.replace(limit.unwrap_or(0)));
    f()
}

/// The limit that [`sharing`] set for this thread.
pub fn share() -> Option<usize> {
    Some(SHARE.get()).filter(|&n| n > 0)
}

/// The threads a call may use of those it asks for.
pub fn allowed(n_threads: usize) -> usize {
    let all = of_process(n_threads);
    share().map_or(all, |own| all.min(own))
}

/// What [`at_most`] leaves of them.
fn of_process(n_threads: usize) -> usize {
    match LIMIT.load(Ordering::Relaxed) {
        0 => n_threads,
        limit => n_threads.min(limit),
    }
}

/// Runs `f` inside a pool of exactly `n_threads` threads ([`at_most`] may allow fewer), so that rayon parallelism within `f`
/// uses that many (never the global pool).
///
/// Pools are created on first use and kept for later calls with the same thread count, so
/// small calls do not pay for starting threads.
pub fn with_threads<R, F>(n_threads: usize, f: F) -> Result<R, ThreadPoolError>
where
    R: Send,
    F: FnOnce() -> R + Send,
{
    // (two pieces of work side by side are in one pool, and share its threads: their own [`share`] says nothing here)
    Ok(pool(of_process(resolve_threads(n_threads)))?.install(f))
}

/// The pools started so far, by size.
static POOLS: OnceLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> = OnceLock::new();

/// The sizes of the pools [`with_threads`] has started in this process, in increasing order:
/// how the tests check that a thread count reached a tool (the command line's `--n-threads`).
pub fn pool_sizes() -> Vec<usize> {
    let pools = POOLS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut sizes: Vec<usize> = pools.keys().copied().collect();
    sizes.sort_unstable();
    sizes
}

fn pool(n: usize) -> Result<Arc<rayon::ThreadPool>, ThreadPoolError> {
    let mut pools = POOLS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(p) = pools.get(&n) {
        return Ok(Arc::clone(p));
    }
    let p = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .thread_name(move |i| format!("larmorx-{n}-{i}"))
            .build()
            .map_err(|source| ThreadPoolError {
                n_threads: n,
                source,
            })?,
    );
    pools.insert(n, Arc::clone(&p));
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_is_kept() {
        // (no number that another test of this process asks for)
        assert_eq!(super::allowed(100_000), 100_000);
        at_most(Some(90_000));
        assert_eq!(super::allowed(100_000), 90_000);
        assert_eq!((super::allowed(7), limit()), (7, Some(90_000)));
        at_most(None);
        assert_eq!(super::allowed(100_000), 100_000);
        // (a thread's own, given back at the end)
        let inside = sharing(Some(3), || {
            (super::allowed(100_000), super::allowed(2), share())
        });
        assert_eq!(inside, (3, 2, Some(3)));
        assert_eq!((super::allowed(100_000), share()), (100_000, None));
    }

    #[test]
    fn pools_have_the_requested_size() {
        assert_eq!(with_threads(3, rayon::current_num_threads).unwrap(), 3);
        assert_eq!(with_threads(1, rayon::current_num_threads).unwrap(), 1);
        assert_eq!(with_threads(3, rayon::current_num_threads).unwrap(), 3); // cached pool
        assert!(pool_sizes().contains(&3));
        assert_eq!(resolve_threads(5), 5);
        assert!(resolve_threads(0) >= 1);
    }
}
