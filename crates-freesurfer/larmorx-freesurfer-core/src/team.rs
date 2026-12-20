// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A team of threads kept between parallel regions, as OpenMP keeps its threads (larmorx's own
//! code, relay 76 of track A; no FreeSurfer code). FreeSurfer's loops on OpenMP's threads start
//! their team once; the replica's regions that started new threads at every region paid more for
//! the starts than for the work on small grids: `mri_ca_register -bigventricles` on a 16^3 atlas
//! started 25,048 threads at 4 threads, and the port then took 5.5 s against 0.8 s at one thread.
//! [`map`] runs its items on larmorx-core's pool of that many threads (`with_threads`: started on
//! first use, kept for the process) and gives the results in the items' order, so a caller that
//! combines them in that order has the same answer for any thread count (CLAUDE.md rule 5).

use rayon::iter::{IntoParallelIterator, ParallelIterator};

/// `items.into_iter().map(f).collect()`, the items run on a pool of `threads` threads (on the
/// calling thread alone when `threads` is at most 1 or there is at most one item); the results in
/// the items' order. Each item is one task: callers pass the parts they want run side by side
/// (consecutive runs of nodes, slices, columns).
pub fn map<T: Send, R: Send>(threads: usize, items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    if threads <= 1 || items.len() <= 1 {
        return items.into_iter().map(f).collect();
    }
    let f = &f;
    larmorx_core::parallel::with_threads(threads, move || {
        items.into_par_iter().map(f).collect::<Vec<R>>()
    })
    .unwrap_or_else(|e| panic!("{e}"))
}

/// [`map`] for work with no result: `f(item)` for every item on a pool of `threads` threads.
pub fn run<T: Send>(threads: usize, items: Vec<T>, f: impl Fn(T) + Sync) {
    map(threads, items, f);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_keep_the_items_order_for_any_thread_count() {
        let items: Vec<u64> = (0..1000).collect();
        let one = map(1, items.clone(), |i| i * i + 7);
        for t in [2, 3, 4, 8] {
            assert_eq!(map(t, items.clone(), |i| i * i + 7), one);
        }
    }

    #[test]
    fn parts_of_a_slice_are_written_in_place() {
        let mut v = vec![0u32; 103];
        let parts: Vec<(usize, &mut [u32])> = v.chunks_mut(10).enumerate().collect();
        run(4, parts, |(k, p)| {
            for (i, x) in p.iter_mut().enumerate() {
                *x = (k * 10 + i) as u32;
            }
        });
        assert!(v.iter().enumerate().all(|(i, &x)| x == i as u32));
    }

    #[test]
    fn regions_reuse_the_pool() {
        for _ in 0..200 {
            run(4, (0..4).collect::<Vec<_>>(), |_| {});
        }
        assert!(larmorx_core::parallel::pool_sizes().contains(&4));
    }
}
