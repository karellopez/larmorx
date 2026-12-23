// SPDX-License-Identifier: Apache-2.0
//! A loop run in the copy compiled for the processor's widest vectors, chosen at run time.
//!
//! larmorx is compiled for every x86-64 processor, whose vectors hold two `f64`. [`run`] takes a
//! piece of work (a [`Kernel`]) that the compiler has made three copies of: the ordinary one, one
//! for AVX2 with FMA (four `f64`; Intel and AMD processors since 2013 to 2017) and one for AVX-512
//! (eight). It asks the processor once which it can run and takes that copy; on other processors
//! (Apple's and Arm's, whose ordinary vectors are the ones there are) it runs the ordinary one. So
//! the user has nothing to choose, and an old processor runs the same program.
//!
//! **The copies give the same bits.** Rust never fuses `a * b + c` into one operation and never
//! reorders a sum, so a copy differs from the ordinary code in how many operations it makes at a
//! time, never in the operations. (`f64::mul_add` is one rounding on every processor, with or
//! without the instruction.) What a kernel must keep to: a sum that is to run in lanes is written in
//! lanes, the same ones in every copy; and [`Kernel::run`]'s `BYTES` may choose how work is grouped,
//! never what is computed. The tests of a kernel run it at every [`Width`] of the machine
//! ([`run_at`]) and compare the bits.
//!
//! **Only what is inlined into the copy is compiled for it.** So [`Kernel::run`] and the functions
//! that hold its loops are `#[inline(always)]`, and a call goes inside the threads' work, not around
//! it (a closure that rayon runs is a function of its own).
//!
//! AUDIT (unsafe; the user's decision of 2026-12-22, CLAUDE.md rule 5): two calls, both in [`run_at`],
//! of functions compiled with processor features. Such a call is unsafe only because the processor
//! must have the features; [`run_at`] makes it only at a width that [`best`] found there.

use std::sync::atomic::{AtomicU8, Ordering};

/// The vectors a copy is compiled for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Width {
    /// The target's own (x86-64: 16 bytes).
    Ordinary = 1,
    /// AVX2 and FMA: 32 bytes.
    Avx2 = 2,
    /// AVX-512 (F, VL, DQ, BW): 64 bytes.
    Avx512 = 3,
}

const WIDTHS: [Width; 3] = [Width::Ordinary, Width::Avx2, Width::Avx512];

/// Work that [`run`] runs in the widest copy the processor has.
pub trait Kernel {
    /// What the work gives.
    type Out;
    /// The work. Implementations are `#[inline(always)]`. `BYTES` is the copy's vector size (16, 32
    /// or 64), for a kernel whose grouping follows it.
    fn run<const BYTES: usize>(self) -> Self::Out;
}

/// The widest [`Width`] this processor (and the system) has.
fn best() -> Width {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::is_x86_feature_detected as has;
        // (each is asked once in the process: the standard library keeps the answers)
        if has!("avx2") && has!("fma") {
            if has!("avx512f") && has!("avx512vl") && has!("avx512dq") && has!("avx512bw") {
                return Width::Avx512;
            }
            return Width::Avx2;
        }
    }
    Width::Ordinary
}

/// The width [`run`] stays within ([`limit`]).
static LIMIT: AtomicU8 = AtomicU8::new(Width::Avx512 as u8);

/// Keeps [`run`] at `width` or below in this process: for tests and benchmarks (the results do not
/// depend on it).
pub fn limit(width: Width) {
    LIMIT.store(width as u8, Ordering::Relaxed);
}

/// The width [`run`] takes.
#[inline]
pub fn width() -> Width {
    let limit = LIMIT.load(Ordering::Relaxed);
    let best = best();
    if limit >= best as u8 {
        best
    } else {
        WIDTHS[usize::from(limit.max(1)) - 1]
    }
}

/// The widths this processor can run, from the ordinary one.
pub fn widths() -> impl Iterator<Item = Width> {
    WIDTHS.into_iter().filter(|&w| w <= best())
}

/// `kernel` in the widest copy the processor has.
#[inline]
pub fn run<K: Kernel>(kernel: K) -> K::Out {
    run_at(width(), kernel)
}

/// `kernel` in the copy for `width`, or for the widest the processor has when that is narrower.
#[inline]
#[allow(unsafe_code)]
pub fn run_at<K: Kernel>(width: Width, kernel: K) -> K::Out {
    #[cfg(target_arch = "x86_64")]
    {
        #[target_feature(enable = "avx2,fma")]
        fn avx2<K: Kernel>(kernel: K) -> K::Out {
            kernel.run::<32>()
        }
        #[target_feature(enable = "avx2,fma,avx512f,avx512vl,avx512dq,avx512bw")]
        fn avx512<K: Kernel>(kernel: K) -> K::Out {
            kernel.run::<64>()
        }
        match width.min(best()) {
            // SAFETY: `best` found AVX2 and FMA, and those of AVX-512's features, on this
            // processor just above.
            Width::Avx512 => return unsafe { avx512(kernel) },
            // SAFETY: `best` found AVX2 and FMA on this processor just above.
            Width::Avx2 => return unsafe { avx2(kernel) },
            Width::Ordinary => {}
        }
    }
    let _ = width;
    kernel.run::<16>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values whose arithmetic shows every special case: ordinary ones, zeros of both signs,
    /// infinities, NaN, subnormals and the largest.
    fn values(n: usize, mut z: u64) -> Vec<f64> {
        let special = [
            0.0,
            -0.0,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            f64::MIN_POSITIVE / 8.0,
            -5e-324,
            f64::MAX,
            -f64::MAX,
        ];
        (0..n)
            .map(|_| {
                z ^= z << 13;
                z ^= z >> 7;
                z ^= z << 17;
                match z % 16 {
                    0 => special[(z >> 8) as usize % special.len()],
                    1 => f64::from_bits(z),
                    _ => (z >> 12) as f64 / (1u64 << 51) as f64 - 1.0,
                }
            })
            .collect()
    }

    /// `y = a x + y`, a sum in eight fixed lanes and a sum in order.
    struct Sums<'a> {
        a: f64,
        x: &'a [f64],
        y: &'a mut [f64],
    }

    impl Kernel for Sums<'_> {
        type Out = (f64, f64, usize);

        #[inline(always)]
        fn run<const BYTES: usize>(self) -> Self::Out {
            for (y, &x) in self.y.iter_mut().zip(self.x) {
                *y += self.a * x;
            }
            let (blocks, rest) = self.x.as_chunks::<8>();
            let mut lanes = [0.0f64; 8];
            for b in blocks {
                for (l, v) in lanes.iter_mut().zip(b) {
                    *l += v * v;
                }
            }
            let mut s = lanes.iter().sum::<f64>();
            for v in rest {
                s += v * v;
            }
            let mut t = 0.0;
            for v in self.y.iter() {
                t += v.sqrt().max(0.5) / 3.0;
            }
            (s, t, BYTES)
        }
    }

    fn bits(v: f64) -> u64 {
        // (which NaN an operation of two NaNs gives is not part of a kernel's result)
        if v.is_nan() {
            f64::NAN.to_bits()
        } else {
            v.to_bits()
        }
    }

    #[test]
    fn every_copy_gives_the_same_bits() {
        assert_eq!(widths().next(), Some(Width::Ordinary));
        for n in (0..70).chain([255, 256, 257, 1000]) {
            let (x, y0) = (
                values(n, 0x9e37_79b9_7f4a_7c15),
                values(n, 0x243f_6a88_85a3_08d3),
            );
            let mut want: Option<(Vec<u64>, u64, u64)> = None;
            for w in widths() {
                let mut y = y0.clone();
                let (s, t, bytes) = run_at(
                    w,
                    Sums {
                        a: 0.37,
                        x: &x,
                        y: &mut y,
                    },
                );
                assert_eq!(bytes, 8 << w as usize);
                let got = (y.iter().map(|&v| bits(v)).collect(), bits(s), bits(t));
                assert_eq!(want.get_or_insert_with(|| got.clone()), &got, "{w:?}, {n}");
            }
        }
    }

    #[test]
    fn the_limit_holds() {
        struct Bytes;
        impl Kernel for Bytes {
            type Out = usize;
            #[inline(always)]
            fn run<const BYTES: usize>(self) -> usize {
                BYTES
            }
        }
        let widest = widths().last().unwrap();
        for w in WIDTHS {
            limit(w);
            assert_eq!(width(), w.min(widest));
            assert_eq!(run(Bytes), 8 << w.min(widest) as usize);
            assert_eq!(run_at(w, Bytes), run(Bytes));
        }
        assert_eq!(width(), widest);
    }
}
