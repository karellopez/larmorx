// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The loops FreeSurfer 8.2.0 runs on OpenMP's threads whose iterations never meet (relay 64 of
//! track D, the user's rule of 2026-11-30: "if the original FreeSurfer program supports threads,
//! we should support it in our replica"): each iteration's value is computed from a state no
//! iteration writes, on the run's threads, then stored in increasing order on one thread, so the
//! result is the one thread's for any thread count. The values wait in blocks of
//! [`BLOCK`] iterations, so the memory added stays small whatever the loop's length.

/// The worker threads of the loops here (relay 73 of track D, speed): one pool per thread count,
/// made once per process and kept, so a loop's parts start on waiting threads instead of new ones
/// (a surface read starts some 600 threads otherwise; FreeSurfer's OpenMP keeps its threads too).
/// Which thread runs a part changes no value: each part is the one fixed range it always is.
fn pool(threads: usize) -> std::sync::Arc<rayon::ThreadPool> {
    use std::sync::{Arc, Mutex, OnceLock};
    type Pools = Mutex<Vec<(usize, Arc<rayon::ThreadPool>)>>;
    static POOLS: OnceLock<Pools> = OnceLock::new();
    let pools = POOLS.get_or_init(|| Mutex::new(Vec::new()));
    let mut pools = pools
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, p)) = pools.iter().find(|(n, _)| *n == threads) {
        return Arc::clone(p);
    }
    let p = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .thread_name(|i| format!("larmorx-surf-{i}"))
            .build()
            .unwrap_or_else(|e| panic!("the surface library's threads: {e}")),
    );
    pools.push((threads, Arc::clone(&p)));
    p
}

/// A part's work for [`run_all`].
pub(crate) type Job<'a, R> = Box<dyn FnOnce() -> R + Send + 'a>;

/// Every job run on the pool of `threads` threads ([`pool`]), the results in the jobs' order (a
/// job's panic resumes here once all have ended).
///
/// Relay 74 of track D (speed): job `k` always runs on the pool's thread `k` (with more jobs than
/// threads, `k`, `k + t`, ...), as OpenMP's static schedule gives part `k` to thread `k` at every
/// loop, so a part's data tends to stay in the caches of the core that last used it (a job on
/// whichever thread was free first made the lists of a part move between cores at every loop:
/// the vertex distances' parts took 35 % longer at 8 threads). Called from one of the pool's own
/// threads, the jobs go to whichever thread is free (its threads may all be busy).
pub(crate) fn run_all<'a, R: Send + 'a>(threads: usize, jobs: Vec<Job<'a, R>>) -> Vec<R> {
    use std::sync::{Mutex, PoisonError};
    let p = pool(threads);
    let n = jobs.len();
    let mut out: Vec<Option<R>> = Vec::with_capacity(n);
    out.resize_with(n, || None);
    if p.current_thread_index().is_some() {
        p.scope(|s| {
            for (slot, job) in out.iter_mut().zip(jobs) {
                s.spawn(move |_| *slot = Some(job()));
            }
        });
    } else {
        let slots: Vec<Mutex<Option<Job<'a, R>>>> =
            jobs.into_iter().map(|j| Mutex::new(Some(j))).collect();
        let per_thread = p.broadcast(|ctx| {
            let mut mine = Vec::new();
            for k in (ctx.index()..n).step_by(ctx.num_threads().max(1)) {
                let job = slots[k]
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take()
                    .expect("each job taken once");
                mine.push((k, job()));
            }
            mine
        });
        for (k, r) in per_thread.into_iter().flatten() {
            out[k] = Some(r);
        }
    }
    out.into_iter().map(|r| r.expect("every job ran")).collect()
}

/// The iterations computed between two stores.
pub(crate) const BLOCK: usize = 1 << 15;

/// Below this many iterations the loop runs on one thread (starting threads would cost more).
pub const MIN_PARALLEL: usize = 4096;

/// `for i in 0..n { let t = value(&state, i); store(&mut state, i, t) }` with the values of each
/// block computed on up to `threads` threads (contiguous runs of iterations, one per thread) and
/// stored in increasing order of `i`. The same as the plain loop whenever no `store` changes what
/// a `value` of the same loop reads.
pub fn map_store<S, T, V, W>(threads: usize, n: usize, state: &mut S, value: V, mut store: W)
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
            let jobs: Vec<Job<'_, Vec<T>>> = (0..nt)
                .map(|k| {
                    let (a, b) = (lo + k * len / nt, lo + (k + 1) * len / nt);
                    Box::new(move || (a..b).map(|i| value(st, i)).collect::<Vec<T>>()) as Job<'_, _>
                })
                .collect();
            run_all(threads, jobs)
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
            let jobs: Vec<Job<'_, Part<R, T>>> = (0..nt)
                .map(|k| {
                    let (a, b) = (lo + k * len / nt, lo + (k + 1) * len / nt);
                    Box::new(move || {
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
                    }) as Job<'_, _>
                })
                .collect();
            run_all(threads, jobs)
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
pub fn map_ranges<S, R, F>(threads: usize, ranges: &[(i32, i32)], state: &S, f: F) -> Vec<R>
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
    let (f, range) = (&f, &range);
    let jobs: Vec<Job<'_, Vec<R>>> = (0..nt)
        .map(|k| {
            let part = &ranges[k * n / nt..(k + 1) * n / nt];
            Box::new(move || {
                part.iter()
                    .map(|r| {
                        let (lo, hi) = range(r);
                        f(state, lo, hi)
                    })
                    .collect::<Vec<R>>()
            }) as Job<'_, _>
        })
        .collect();
    run_all(threads, jobs).into_iter().flatten().collect()
}

/// [`map_ranges`] whose calls also write their own part of the output (relay 68 of track D: no
/// full-length array of values waits for one thread to store it): `outs[k]`, the caller's mutable
/// views cut at range `k`'s bounds, goes to range `k`'s call, on that call's thread. The ranges'
/// results come back in order, as [`map_ranges`]'s; each range writes only its own views, so the
/// outputs are the one thread's at any count.
pub(crate) fn map_ranges_with<S, C, R, F>(
    threads: usize,
    ranges: &[(i32, i32)],
    state: &S,
    outs: Vec<C>,
    f: F,
) -> Vec<R>
where
    S: Sync,
    C: Send,
    R: Send,
    F: Fn(&S, usize, usize, C) -> R + Sync,
{
    assert_eq!(outs.len(), ranges.len(), "one output view per range");
    let n = ranges.len();
    let range = |&(lo, hi): &(i32, i32)| {
        (
            usize::try_from(lo).unwrap_or(0),
            usize::try_from(hi).unwrap_or(0),
        )
    };
    let total: usize = ranges
        .iter()
        .map(|r| {
            let (lo, hi) = range(r);
            hi.saturating_sub(lo)
        })
        .sum();
    let mut items: Vec<(usize, usize, C)> = ranges
        .iter()
        .zip(outs)
        .map(|(r, c)| {
            let (lo, hi) = range(r);
            (lo, hi, c)
        })
        .collect();
    if threads <= 1 || n < 2 || total < MIN_PARALLEL {
        return items
            .into_iter()
            .map(|(lo, hi, c)| f(state, lo, hi, c))
            .collect();
    }
    let nt = threads.min(n);
    let f = &f;
    // the same parts as map_ranges' (part k: ranges k n / nt to (k + 1) n / nt), split off from
    // the end
    let mut jobs: Vec<Job<'_, Vec<R>>> = Vec::with_capacity(nt);
    for k in (0..nt).rev() {
        let part = items.split_off(k * n / nt);
        jobs.push(Box::new(move || {
            part.into_iter()
                .map(|(lo, hi, c)| f(state, lo, hi, c))
                .collect::<Vec<R>>()
        }));
    }
    jobs.reverse();
    run_all(threads, jobs).into_iter().flatten().collect()
}

/// Contiguous parts of `0..n`, one per thread, the `k`-th from `k n / t` to `(k + 1) n / t`; one
/// part (all of it) with one thread or fewer than [`MIN_PARALLEL`] items (relay 70 of track D).
pub fn parts(threads: usize, n: usize) -> Vec<(usize, usize)> {
    if threads <= 1 || n < MIN_PARALLEL {
        return vec![(0, n)];
    }
    let t = threads.min(n);
    (0..t).map(|k| (k * n / t, (k + 1) * n / t)).collect()
}

/// `s` cut at the parts' bounds (the parts cover `0..s.len()` in order, as [`parts`] makes them).
pub fn cut<'a, T>(s: &'a mut [T], parts: &[(usize, usize)]) -> Vec<&'a mut [T]> {
    let mut out = Vec::with_capacity(parts.len());
    let mut rest = s;
    let mut pos = 0;
    for &(lo, hi) in parts {
        let (_, r) = std::mem::take(&mut rest).split_at_mut(lo - pos);
        let (v, r) = r.split_at_mut(hi - lo);
        out.push(v);
        rest = r;
        pos = hi;
    }
    out
}

/// `out` extended by `f(state, k)` for `k` in `0..n`, in order, computed on up to `threads` threads
/// and written where they stay (relay 82 of track D: a record of a few hundred bytes made once, not
/// zeroed first and gone over again); `state` is one thread's own scratch, made by `init`, which
/// must not carry anything from one `k` to the next. The result is the one thread's at any count.
pub(crate) fn extend<T, S, I, F>(threads: usize, out: &mut Vec<T>, n: usize, init: I, f: F)
where
    T: Send,
    I: Fn() -> S + Sync + Send,
    F: Fn(&mut S, usize) -> T + Sync + Send,
{
    use rayon::iter::{
        IndexedParallelIterator, IntoParallelIterator, ParallelExtend, ParallelIterator,
    };
    if threads <= 1 || n < MIN_PARALLEL {
        let mut state = init();
        out.extend((0..n).map(|k| f(&mut state, k)));
        return;
    }
    pool(threads).install(|| {
        out.par_extend(
            (0..n)
                .into_par_iter()
                .with_min_len(n.div_ceil(2 * threads))
                .map_init(init, |state, k| f(state, k)),
        );
    });
}

/// `f(lo, hi, item)` for each part with its own item (views of the outputs cut at the part's
/// bounds), each part on its own thread (relay 73: the pool's, [`run_all`]); the results in the
/// parts' order. Each call writes only its own views, so the outputs are the one thread's at
/// any count (relay 70 of track D).
pub fn run_parts<C, R, F>(parts: &[(usize, usize)], items: Vec<C>, f: F) -> Vec<R>
where
    C: Send,
    R: Send,
    F: Fn(usize, usize, C) -> R + Sync,
{
    assert_eq!(items.len(), parts.len(), "one item per part");
    if parts.len() <= 1 {
        return parts
            .iter()
            .zip(items)
            .map(|(&(lo, hi), c)| f(lo, hi, c))
            .collect();
    }
    let f = &f;
    let jobs: Vec<Job<'_, R>> = parts
        .iter()
        .zip(items)
        .map(|(&(lo, hi), c)| Box::new(move || f(lo, hi, c)) as Job<'_, R>)
        .collect();
    run_all(parts.len(), jobs)
}

/// `sink(f(b))` for `b` in `0..nblocks`, in increasing order on the calling thread, with the
/// blocks computed on up to `threads` threads (worker `k` computes blocks `k`, `k + t`, ...;
/// each keeps at most two finished blocks waiting), so a sum over the blocks' values in `sink`
/// is the one thread's for any thread count while the memory waiting stays a few blocks (relay
/// 70 of track D: the RMS height's terms, summed in FreeSurfer's order).
pub fn map_blocks_ordered<T, F, S>(threads: usize, nblocks: usize, f: F, mut sink: S)
where
    T: Send,
    F: Fn(usize) -> T + Sync,
    S: FnMut(T),
{
    if threads <= 1 || nblocks <= 1 {
        for b in 0..nblocks {
            sink(f(b));
        }
        return;
    }
    let t = threads.min(nblocks);
    let f = &f;
    std::thread::scope(|sc| {
        let rxs: Vec<std::sync::mpsc::Receiver<T>> = (0..t)
            .map(|k| {
                let (tx, rx) = std::sync::mpsc::sync_channel::<T>(2);
                sc.spawn(move || {
                    let mut b = k;
                    while b < nblocks {
                        if tx.send(f(b)).is_err() {
                            return;
                        }
                        b += t;
                    }
                });
                rx
            })
            .collect();
        for b in 0..nblocks {
            // a worker that panicked closes its channel: the scope's join raises its panic
            match rxs[b % t].recv() {
                Ok(v) => sink(v),
                Err(_) => break,
            }
        }
    });
}

/// A barrier for `n` threads that spins briefly, then yields (relay 73 of track D: the passes of
/// the gradients' averaging meet at it once per pass, as FreeSurfer's OpenMP threads meet at the
/// end of each parallel loop; a lock-and-wake barrier costs more than a short pass). A thread's
/// writes before [`SpinBarrier::wait`] are seen by every thread after it.
pub struct SpinBarrier {
    n: usize,
    count: std::sync::atomic::AtomicUsize,
    generation: std::sync::atomic::AtomicUsize,
}

impl SpinBarrier {
    /// A barrier for `n` threads.
    #[must_use]
    pub fn new(n: usize) -> Self {
        Self {
            n,
            count: std::sync::atomic::AtomicUsize::new(0),
            generation: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    /// Waits until all `n` threads have called it (then the next round begins).
    pub fn wait(&self) {
        use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
        let generation = self.generation.load(Acquire);
        if self.count.fetch_add(1, AcqRel) + 1 == self.n {
            self.count.store(0, Relaxed);
            self.generation.fetch_add(1, Release);
            return;
        }
        let mut spins = 0u32;
        while self.generation.load(Acquire) == generation {
            if spins < 1 << 14 {
                std::hint::spin_loop();
                spins += 1;
            } else {
                std::thread::yield_now();
            }
        }
    }
}

/// `f(k, lo, hi, item)` for each part with its own item, each part on its own thread for the
/// whole call (one part on the calling thread), with a [`SpinBarrier`] the parts share (relay 73
/// of track D: loops of many short rounds, which [`run_parts`] would start threads for again and
/// again); the results in the parts' order.
pub fn run_parts_barrier<C, R, F>(parts: &[(usize, usize)], items: Vec<C>, f: F) -> Vec<R>
where
    C: Send,
    R: Send,
    F: Fn(usize, usize, usize, C, &SpinBarrier) -> R + Sync,
{
    assert_eq!(items.len(), parts.len(), "one item per part");
    let barrier = SpinBarrier::new(parts.len());
    let (f, b) = (&f, &barrier);
    if parts.len() <= 1 {
        return parts
            .iter()
            .zip(items)
            .enumerate()
            .map(|(k, (&(lo, hi), c))| f(k, lo, hi, c, b))
            .collect();
    }
    std::thread::scope(|sc| {
        let mut it = parts.iter().zip(items).enumerate();
        let first = it.next();
        let hs: Vec<_> = it
            .map(|(k, (&(lo, hi), c))| sc.spawn(move || f(k, lo, hi, c, b)))
            .collect();
        let mut out = Vec::with_capacity(parts.len());
        if let Some((k, (&(lo, hi), c))) = first {
            out.push(f(k, lo, hi, c, b));
        }
        for h in hs {
            out.push(h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)));
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The blocks reach the sink in order with the plain loop's values (relay 70).
    #[test]
    fn blocks_in_order() {
        for nblocks in [0usize, 1, 2, 7, 100] {
            for threads in [1, 2, 3, 8] {
                let mut got = Vec::new();
                map_blocks_ordered(threads, nblocks, |b| b * 3 + 1, |v| got.push(v));
                assert_eq!(got, (0..nblocks).map(|b| b * 3 + 1).collect::<Vec<_>>());
            }
        }
    }

    /// The parts cover the items in order and the views write each item once (relay 70).
    #[test]
    fn parts_cut_run() {
        for n in [0usize, 1, 4095, 4096, 70_001] {
            for threads in [1, 2, 3, 8] {
                let ps = parts(threads, n);
                assert_eq!(ps.first().map(|p| p.0), Some(0));
                assert_eq!(ps.last().map(|p| p.1), Some(n));
                let mut out = vec![0u64; n];
                let views = cut(&mut out, &ps);
                let sums = run_parts(&ps, views, |lo, hi, v| {
                    for i in lo..hi {
                        v[i - lo] = i as u64 * 7 + 1;
                    }
                    (lo..hi).map(|i| i as u64).sum::<u64>()
                });
                assert!(out.iter().enumerate().all(|(i, &x)| x == i as u64 * 7 + 1));
                assert_eq!(sums.iter().sum::<u64>(), (0..n as u64).sum::<u64>());
            }
        }
    }

    /// Each range writes its own views and the results come in order, at any thread count.
    #[test]
    fn ranges_with_views_same_as_plain_loop() {
        for n in [0usize, 1, 5000, 70_000] {
            let ranges: Vec<(i32, i32)> = {
                let parts = 64.min(n.max(1));
                (0..parts)
                    .map(|k| ((k * n / parts) as i32, ((k + 1) * n / parts) as i32))
                    .collect()
            };
            let input: Vec<u64> = (0..n as u64)
                .map(|i| i * 2_654_435_761 % 1_000_003)
                .collect();
            let mut want = vec![0u64; n];
            for (i, w) in want.iter_mut().enumerate() {
                *w = input[i] * 3 + 1;
            }
            let want_sums: Vec<u64> = ranges
                .iter()
                .map(|&(lo, hi)| input[lo as usize..hi as usize].iter().sum())
                .collect();
            for threads in [1, 2, 3, 8] {
                let mut out = vec![0u64; n];
                let mut views = Vec::new();
                let mut rest: &mut [u64] = &mut out;
                let mut pos = 0;
                for &(lo, hi) in &ranges {
                    let (_, r) = std::mem::take(&mut rest).split_at_mut(lo as usize - pos);
                    let (v, r) = r.split_at_mut((hi - lo) as usize);
                    views.push(v);
                    rest = r;
                    pos = hi as usize;
                }
                let sums = map_ranges_with(threads, &ranges, &input, views, |inp, lo, hi, v| {
                    for i in lo..hi {
                        v[i - lo] = inp[i] * 3 + 1;
                    }
                    inp[lo..hi].iter().sum::<u64>()
                });
                assert_eq!(out, want, "n {n} threads {threads}");
                assert_eq!(sums, want_sums, "n {n} threads {threads}");
            }
        }
    }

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
