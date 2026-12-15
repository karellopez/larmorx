// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The loops FreeSurfer 8.2.0 runs on OpenMP's threads whose iterations never meet (relay 64 of
//! track D, the user's rule of 2026-11-30: "if the original FreeSurfer program supports threads,
//! we should support it in our replica"): each iteration's value is computed from a state no
//! iteration writes, on the run's threads, then stored in increasing order on one thread, so the
//! result is the one thread's for any thread count. The values wait in blocks of
//! [`BLOCK`] iterations, so the memory added stays small whatever the loop's length.

/// The iterations computed between two stores.
pub(crate) const BLOCK: usize = 1 << 15;

/// Below this many iterations the loop runs on one thread (starting threads would cost more).
pub(crate) const MIN_PARALLEL: usize = 4096;

/// `for i in 0..n { let t = value(&state, i); store(&mut state, i, t) }` with the values of each
/// block computed on up to `threads` threads (contiguous runs of iterations, one per thread) and
/// stored in increasing order of `i`. The same as the plain loop whenever no `store` changes what
/// a `value` of the same loop reads.
pub(crate) fn map_store<S, T, V, W>(threads: usize, n: usize, state: &mut S, value: V, mut store: W)
where
    S: Sync,
    T: Send,
    V: Fn(&S, usize) -> T + Sync,
    W: FnMut(&mut S, usize, T),
{
    if threads <= 1 || n < MIN_PARALLEL {
        for i in 0..n {
            let t = value(state, i);
            store(state, i, t);
        }
        return;
    }
    let mut lo = 0;
    while lo < n {
        let hi = n.min(lo + BLOCK);
        let len = hi - lo;
        let nt = threads.min(len);
        let parts: Vec<Vec<T>> = {
            let (st, value) = (&*state, &value);
            std::thread::scope(|sc| {
                let hs: Vec<_> = (0..nt)
                    .map(|k| {
                        let (a, b) = (lo + k * len / nt, lo + (k + 1) * len / nt);
                        sc.spawn(move || (a..b).map(|i| value(st, i)).collect::<Vec<T>>())
                    })
                    .collect();
                hs.into_iter()
                    .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                    .collect()
            })
        };
        let mut i = lo;
        for part in parts {
            for t in part {
                store(state, i, t);
                i += 1;
            }
        }
        lo = hi;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stores come in increasing order with the plain loop's values, at any thread count, for
    /// lengths around the block and the parallel threshold.
    #[test]
    fn same_as_plain_loop() {
        for n in [
            0,
            1,
            4095,
            4096,
            4097,
            BLOCK - 1,
            BLOCK,
            BLOCK + 1,
            3 * BLOCK + 17,
        ] {
            let plain: Vec<u64> = (0..n as u64)
                .map(|i| i.wrapping_mul(2_654_435_761) ^ 7)
                .collect();
            for threads in [1, 2, 3, 5, 8, 13] {
                let mut got: Vec<(usize, u64)> = Vec::new();
                map_store(
                    threads,
                    n,
                    &mut got,
                    |_, i| (i as u64).wrapping_mul(2_654_435_761) ^ 7,
                    |g, i, t| g.push((i, t)),
                );
                assert_eq!(got.len(), n);
                for (k, &(i, t)) in got.iter().enumerate() {
                    assert_eq!((i, t), (k, plain[k]), "n {n} threads {threads}");
                }
            }
        }
    }
}
