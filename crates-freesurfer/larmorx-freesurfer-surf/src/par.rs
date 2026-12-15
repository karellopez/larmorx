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

/// [`map_store`] for values of varying length: `value(&state, i, buf)` appends iteration `i`'s
/// list to `buf` (never reading what is there already) and returns its other result; `store(&mut
/// state, i, result, list)` then gets them in increasing order of `i`. One buffer serves every
/// iteration on one thread (relay 65 of track D: no allocation per iteration). The same as the
/// plain loop whenever no `store` changes what a `value` of the same loop reads.
pub(crate) fn map_store_lists<S, R, T, V, W>(
    threads: usize,
    n: usize,
    state: &mut S,
    value: V,
    mut store: W,
) where
    S: Sync,
    R: Send,
    T: Send,
    V: Fn(&S, usize, &mut Vec<T>) -> R + Sync,
    W: FnMut(&mut S, usize, R, &[T]),
{
    if threads <= 1 || n < MIN_PARALLEL {
        let mut buf = Vec::new();
        for i in 0..n {
            buf.clear();
            let r = value(state, i, &mut buf);
            store(state, i, r, &buf);
        }
        return;
    }
    type Part<R, T> = (Vec<R>, Vec<usize>, Vec<T>);
    let mut lo = 0;
    while lo < n {
        let hi = n.min(lo + BLOCK);
        let len = hi - lo;
        let nt = threads.min(len);
        let parts: Vec<Part<R, T>> = {
            let (st, value) = (&*state, &value);
            std::thread::scope(|sc| {
                let hs: Vec<_> = (0..nt)
                    .map(|k| {
                        let (a, b) = (lo + k * len / nt, lo + (k + 1) * len / nt);
                        sc.spawn(move || {
                            let (mut rs, mut ends, mut buf) = (
                                Vec::with_capacity(b - a),
                                Vec::with_capacity(b - a),
                                Vec::new(),
                            );
                            for i in a..b {
                                rs.push(value(st, i, &mut buf));
                                ends.push(buf.len());
                            }
                            (rs, ends, buf)
                        })
                    })
                    .collect();
                hs.into_iter()
                    .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                    .collect()
            })
        };
        let mut i = lo;
        for (rs, ends, buf) in parts {
            let mut start = 0;
            for (r, end) in rs.into_iter().zip(ends) {
                store(state, i, r, &buf[start..end]);
                start = end;
                i += 1;
            }
        }
        lo = hi;
    }
}

/// `f(&state, lo, hi)` for each range (a reproducible sum's ranges, `romp_partials`), computed on
/// up to `threads` threads (contiguous runs of ranges, one per thread) when the ranges hold at
/// least [`MIN_PARALLEL`] iterations, else on one; the results in the ranges' order, so sums
/// over them in that order are the one thread's for any thread count.
pub(crate) fn map_ranges<S, R, F>(threads: usize, ranges: &[(i32, i32)], state: &S, f: F) -> Vec<R>
where
    S: Sync,
    R: Send,
    F: Fn(&S, usize, usize) -> R + Sync,
{
    let n = ranges.len();
    let total: usize = ranges
        .iter()
        .map(|&(lo, hi)| usize::try_from(hi - lo).unwrap_or(0))
        .sum();
    let range = |&(lo, hi): &(i32, i32)| {
        (
            usize::try_from(lo).unwrap_or(0),
            usize::try_from(hi).unwrap_or(0),
        )
    };
    if threads <= 1 || n < 2 || total < MIN_PARALLEL {
        return ranges
            .iter()
            .map(|r| {
                let (lo, hi) = range(r);
                f(state, lo, hi)
            })
            .collect();
    }
    let nt = threads.min(n);
    let f = &f;
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..nt)
            .map(|k| {
                let part = &ranges[k * n / nt..(k + 1) * n / nt];
                sc.spawn(move || {
                    part.iter()
                        .map(|r| {
                            let (lo, hi) = range(r);
                            f(state, lo, hi)
                        })
                        .collect::<Vec<R>>()
                })
            })
            .collect();
        hs.into_iter()
            .flat_map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    })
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

    /// The lists come in increasing order with the plain loop's results and contents, at any
    /// thread count, for lengths around the block and the parallel threshold (relay 65).
    #[test]
    fn lists_same_as_plain_loop() {
        let list = |i: usize| (0..i % 7).map(move |k| (i * 31 + k) as u32);
        for n in [0, 1, 4095, 4096, 4097, BLOCK + 1, 2 * BLOCK + 3] {
            for threads in [1, 2, 3, 5, 8] {
                let mut got: Vec<(usize, usize, Vec<u32>)> = Vec::new();
                map_store_lists(
                    threads,
                    n,
                    &mut got,
                    |_, i, buf: &mut Vec<u32>| {
                        buf.extend(list(i));
                        i * 3
                    },
                    |g, i, r, l| g.push((i, r, l.to_vec())),
                );
                assert_eq!(got.len(), n);
                for (k, (i, r, l)) in got.iter().enumerate() {
                    assert_eq!((*i, *r), (k, k * 3), "n {n} threads {threads}");
                    assert_eq!(*l, list(k).collect::<Vec<_>>(), "n {n} threads {threads}");
                }
            }
        }
    }

    /// The ranges' results in order at any thread count, with ranges as `romp_partials` cuts
    /// them, small and large (relay 65).
    #[test]
    fn ranges_in_order() {
        for n in [0i32, 5, 127, 128, 4096, 200_000] {
            let ranges = crate::mp::romp_partials(0, n);
            let plain: Vec<(usize, usize)> = ranges
                .iter()
                .map(|&(a, b)| (a as usize, b as usize))
                .collect();
            for threads in [1, 2, 3, 8, 200] {
                let got = map_ranges(threads, &ranges, &(), |_, lo, hi| (lo, hi));
                assert_eq!(got, plain, "n {n} threads {threads}");
            }
        }
    }
}
