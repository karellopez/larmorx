// SPDX-License-Identifier: Apache-2.0
//! Medians (`specs/freesurfer-robust.md` §9). Of a list of numbers only the median's value counts, so it is
//! looked for where a sample says it lies: one pass over the list counts what is below and keeps what
//! is near, and the few kept are sorted out. A list with a NaN is ordered by FreeSurfer's own steps,
//! whose result depends on them.

use std::cmp::Ordering;

use rayon::prelude::*;

/// The precision of a registration's system.
pub trait Real:
    Copy
    + PartialOrd
    + Send
    + Sync
    + std::fmt::Debug
    + std::ops::Add<Output = Self>
    + std::ops::Sub<Output = Self>
    + std::ops::Mul<Output = Self>
    + std::ops::Div<Output = Self>
    + std::ops::Neg<Output = Self>
{
    const ZERO: Self;
    const ONE: Self;
    /// Its size in bytes.
    const SIZE: usize;
    fn of(v: f64) -> Self;
    fn wide(self) -> f64;
    fn narrow(self) -> f32;
    fn size(self) -> Self;
}

macro_rules! real {
    ($t:ty) => {
        impl Real for $t {
            const ZERO: Self = 0.0;
            const ONE: Self = 1.0;
            const SIZE: usize = size_of::<$t>();
            #[inline(always)]
            fn of(v: f64) -> Self {
                v as $t
            }
            #[inline(always)]
            fn wide(self) -> f64 {
                self as f64
            }
            #[inline(always)]
            fn narrow(self) -> f32 {
                self as f32
            }
            #[inline(always)]
            fn size(self) -> Self {
                self.abs()
            }
        }
    };
}
real!(f32);
real!(f64);

/// Below this many numbers a list is simply copied.
const FEW: usize = 4096;
/// The numbers of a piece of the list that one thread takes at a time.
const PIECE: usize = 1 << 16;
/// How many numbers say where the median lies.
const SAMPLE: usize = 2048;

fn order<T: Real>(a: &T, b: &T) -> Ordering {
    a.partial_cmp(b).unwrap_or(Ordering::Equal)
}

/// The `k`th smallest (from 0) of some numbers without a NaN, and the one after it.
fn two_of<T: Real>(list: &mut [T], k: usize) -> (T, T) {
    let (_, &mut at, above) = list.select_nth_unstable_by(k, order);
    let next = above.iter().copied().min_by(order).unwrap_or(at);
    (at, next)
}

/// The `k`th smallest (from 0) of `key(v)` over a list, and the one after it; None where one is a NaN.
fn two<T: Real>(v: &[T], key: impl Fn(T) -> T + Sync, k: usize, threads: usize) -> Option<(T, T)> {
    if v.len() <= FEW {
        let mut all: Vec<T> = v.iter().map(|&v| key(v)).collect();
        let whole = all.iter().all(|v| v.partial_cmp(v).is_some());
        return whole.then(|| two_of(&mut all, k));
    }
    let step = v.len() / SAMPLE;
    let mut some: Vec<T> = (0..SAMPLE).map(|i| key(v[i * step])).collect();
    if some.iter().any(|v| v.partial_cmp(v).is_none()) {
        return None;
    }
    some.sort_unstable_by(order);
    let middle = (k as f64 / v.len() as f64 * SAMPLE as f64) as usize;
    let mut around = 96;
    loop {
        let low = if middle > around {
            some[middle - around]
        } else {
            T::of(f64::NEG_INFINITY)
        };
        let end = T::of(f64::INFINITY);
        let high = some.get(middle + around).copied().unwrap_or(end);
        let (below, mut near, above) = parted(v, &key, low, high, threads);
        if below + near.len() + above != v.len() {
            return None;
        }
        if (below..below + near.len()).contains(&k) {
            let (at, next) = two_of(&mut near, k - below);
            if k - below + 1 < near.len() || above == 0 {
                return Some((at, next));
            }
        }
        // (the window missed it, or its neighbour: a wider one)
        around *= 4;
    }
}

/// How many keys lie below `low`, those from `low` to `high`, and how many lie above `high`.
fn parted<T: Real>(
    v: &[T],
    key: &(impl Fn(T) -> T + Sync),
    low: T,
    high: T,
    threads: usize,
) -> (usize, Vec<T>, usize) {
    let part = |piece: &[T]| {
        let mut near = Vec::with_capacity(piece.len() / 8);
        let (mut below, mut above) = (0, 0);
        let mut kept = [T::ZERO; 256];
        for few in piece.chunks(256) {
            let mut n = 0;
            for &v in few {
                // (a NaN is counted nowhere)
                let v = key(v);
                kept[n] = v;
                n += usize::from((v >= low) & (v <= high));
                below += usize::from(v < low);
                above += usize::from(v > high);
            }
            near.extend_from_slice(&kept[..n]);
        }
        (below, near, above)
    };
    if threads <= 1 {
        return part(v);
    }
    let parts: Vec<_> = v.par_chunks(PIECE).map(part).collect();
    let mut near = Vec::with_capacity(parts.iter().map(|p| p.1.len()).sum());
    let (mut below, mut above) = (0, 0);
    for (b, n, a) in parts {
        below += b;
        above += a;
        near.extend(n);
    }
    (below, near, above)
}

/// The mean of the two middle numbers.
fn middle<T: Real>(a: T, b: T) -> T {
    T::of(0.5 * (a + b).wide())
}

/// The median of `key(v)` over a list; None where one is a NaN, or of an empty list.
fn median_of<T: Real>(v: &[T], key: impl Fn(T) -> T + Sync, threads: usize) -> Option<T> {
    let n = v.len();
    if n == 0 {
        return None;
    }
    let (at, next) = two(v, key, (n - 1) / 2, threads)?;
    Some(if n % 2 == 1 { at } else { middle(at, next) })
}

/// `median(v)`: NaN for an empty list.
pub fn median<T: Real>(v: &[T], threads: usize) -> T {
    median_of(v, |v| v, threads).unwrap_or_else(|| by_steps(&mut v.to_vec()))
}

/// `mad(v, d)`: the median distance from the median, times `d`.
pub fn deviation<T: Real>(v: &[T], d: T, threads: usize) -> T {
    let quick =
        median_of(v, |v| v, threads).and_then(|m| median_of(v, move |v| (v - m).size(), threads));
    if let Some(m) = quick {
        return d * m;
    }
    let mut v = v.to_vec();
    let m = by_steps(&mut v);
    let mut t: Vec<T> = v.iter().map(|&v| (v - m).size()).collect();
    d * by_steps(&mut t)
}

/// FreeSurfer's median by its two ways of choosing, step by step: the list is left in their order.
pub fn by_steps<T: Real>(v: &mut [T]) -> T {
    let n = v.len();
    if n == 0 {
        return T::of(f64::NAN);
    }
    if n % 2 == 1 {
        return wirth(v, n.div_ceil(2));
    }
    let first = quick(v, n / 2);
    let second = quick(v, n / 2 + 1);
    middle(first, second)
}

/// `kth_smallest`: Wirth's way, `k` from 1.
fn wirth<T: Real>(v: &mut [T], k: usize) -> T {
    let (mut l, mut m, k) = (0isize, v.len() as isize - 1, k as isize - 1);
    // (with a NaN about, a walk may leave the list: FreeSurfer's reads its neighbours in memory)
    let at = |v: &[T], i: isize| v.get(i as usize).copied();
    while l < m {
        let x = v[k as usize];
        let (mut i, mut j) = (l, m);
        loop {
            while at(v, i).is_some_and(|a| a < x) {
                i += 1;
            }
            while at(v, j).is_some_and(|a| x < a) {
                j -= 1;
            }
            if i <= j {
                if j >= 0 && (i as usize) < v.len() {
                    v.swap(i as usize, j as usize);
                }
                i += 1;
                j -= 1;
            }
            if i > j {
                break;
            }
        }
        if j < k {
            l = i;
        }
        if k < i {
            m = j;
        }
    }
    v[k as usize]
}

/// `quick_select`: by halves around the median of three, `k` from 1.
fn quick<T: Real>(v: &mut [T], k: usize) -> T {
    let (mut low, mut high, median) = (0isize, v.len() as isize - 1, k as isize - 1);
    loop {
        if high <= low {
            return v[median as usize];
        }
        let [l, h] = [low as usize, high as usize];
        if high == low + 1 {
            if v[l] > v[h] {
                v.swap(l, h);
            }
            return v[median as usize];
        }
        let middle = ((low + high) / 2) as usize;
        if v[middle] > v[h] {
            v.swap(middle, h);
        }
        if v[l] > v[h] {
            v.swap(l, h);
        }
        if v[middle] > v[l] {
            v.swap(middle, l);
        }
        v.swap(middle, l + 1);
        let (mut up, mut down) = (low + 1, high);
        let at = |v: &[T], i: isize| v.get(i as usize).copied();
        loop {
            up += 1;
            while at(v, up).is_some_and(|a| v[l] > a) {
                up += 1;
            }
            down -= 1;
            while at(v, down).is_some_and(|a| a > v[l]) {
                down -= 1;
            }
            if down < up {
                break;
            }
            if (up as usize) < v.len() {
                v.swap(up as usize, down as usize);
            }
        }
        if down >= 0 {
            v.swap(l, down as usize);
        }
        if down <= median {
            low = up;
        }
        if down >= median {
            high = down - 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(n: usize, seed: u64) -> Vec<f32> {
        let mut z = seed;
        let next = |_| {
            z = z
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1442695040888963407);
            ((z >> 40) as f32 - 8.0e6) / 1024.0
        };
        (0..n).map(next).collect()
    }

    #[test]
    fn the_median_is_that_of_the_sorted_list() {
        for (n, threads) in [
            (1, 1),
            (2, 1),
            (4095, 1),
            (5000, 1),
            (70_001, 1),
            (300_000, 3),
        ] {
            let v = numbers(n, n as u64);
            let mut s = v.clone();
            s.sort_unstable_by(f32::total_cmp);
            let m = if n % 2 == 1 {
                s[n / 2]
            } else {
                (0.5 * f64::from(s[n / 2 - 1] + s[n / 2])) as f32
            };
            assert_eq!(median(&v, threads), m, "{n}");
            assert_eq!(by_steps(&mut v.clone()), m, "{n}");
            let mut t: Vec<f32> = v.iter().map(|v| (v - m).abs()).collect();
            let d = 1.4826f32 * by_steps(&mut t);
            assert_eq!(deviation(&v, 1.4826, threads), d, "{n}");
        }
    }

    #[test]
    fn a_list_of_few_values() {
        let v: Vec<f32> = (0..50_000).map(|i| (i % 3) as f32).collect();
        assert_eq!(median(&v, 1), 1.0);
        let same = vec![7.0f64; 20_000];
        assert_eq!(deviation(&same, 1.0, 2), 0.0);
        assert!(median::<f32>(&[], 1).is_nan());
    }
}
