// SPDX-License-Identifier: Apache-2.0
//! Large buffers in large pages of memory.
//!
//! A system gives new memory a page at a time, when it is first written: 4 KiB a page, so 16,384 stops for a volume of
//! 64 MiB, which on a fast computation take longer than the computation. Linux can give it in pieces of 2 MiB instead,
//! to a program that asks: [`zeros`] and [`room`] make a list as `vec![0; n]` and `Vec::with_capacity(n)` do, and ask.
//! The list is an ordinary `Vec` with the same contents. Where the system refuses, has no such pages or is not Linux,
//! nothing else happens. A program never holds more than the list's own bytes for it: only pieces that lie whole inside it
//! are asked for.
//!
//! AUDIT (unsafe; the user's decision of 2026-12-23, CLAUDE.md rule 5): one call, in `ask`, of the C library's
//! `madvise(address, length, MADV_HUGEPAGE)`. It changes neither the contents of the memory nor who owns it; it is unsafe
//! only because it is a C function that takes an address. The address and the length are those of memory a `Vec` of this
//! thread owns, rounded inwards.

use bytemuck::Zeroable;

/// The size of a large page.
const LARGE: usize = 2 << 20;
/// The size from which a list asks: below it the few stops saved are not worth a call.
const WORTH: usize = 2 * LARGE;

/// `vec![0; n]`, in large pages where the system has them.
pub fn zeros<T: Zeroable + Clone>(n: usize) -> Vec<T> {
    let mut v = vec![T::zeroed(); n];
    ask(&mut v);
    v
}

/// `Vec::with_capacity(n)`, in large pages where the system has them.
pub fn room<T>(n: usize) -> Vec<T> {
    let mut v = Vec::with_capacity(n);
    ask(&mut v);
    v
}

/// The whole pieces of `large` bytes inside `bytes` bytes from `start`: their first address and their length.
fn inside(start: usize, bytes: usize, large: usize) -> Option<(usize, usize)> {
    let first = start.checked_next_multiple_of(large)?;
    let end = start.checked_add(bytes)? / large * large;
    (first < end).then(|| (first, end - first))
}

/// Asks for large pages for a list's memory, before it is first written.
#[allow(unsafe_code)]
fn ask<T>(v: &mut Vec<T>) {
    let bytes = v.capacity() * size_of::<T>();
    if bytes < WORTH {
        return;
    }
    let start = v.as_mut_ptr();
    let Some((first, length)) = inside(start.addr(), bytes, LARGE) else {
        return;
    };
    #[cfg(target_os = "linux")]
    {
        use std::ffi::{c_int, c_void};
        const MADV_HUGEPAGE: c_int = 14;
        unsafe extern "C" {
            fn madvise(address: *mut c_void, length: usize, advice: c_int) -> c_int;
        }
        // SAFETY: the range lies inside the memory `v` owns (`inside`), at a multiple of 2 MiB and so of any page size;
        // MADV_HUGEPAGE is a hint that leaves its contents, its protection and its owner as they are. A refusal
        // (an error returned) leaves ordinary pages.
        let _ = unsafe {
            madvise(
                start.with_addr(first).cast::<c_void>(),
                length,
                MADV_HUGEPAGE,
            )
        };
    }
    let _ = (first, length);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_pieces_inside() {
        let l = 4096;
        assert_eq!(inside(0, 4096, l), Some((0, 4096)));
        assert_eq!(inside(1, 4096, l), None);
        assert_eq!(inside(1, 8192, l), Some((4096, 4096)));
        assert_eq!(inside(4095, 8193, l), Some((4096, 8192)));
        assert_eq!(inside(usize::MAX - 10, 5, l), None);
        assert_eq!(inside(4096, usize::MAX, l), None);
        for start in [0, 1, 4095, 4096, 5000] {
            for bytes in [0, 1, 4095, 4096, 12_288, 13_000] {
                if let Some((first, n)) = inside(start, bytes, l) {
                    assert!(
                        first >= start
                            && first + n <= start + bytes
                            && first % l == 0
                            && n % l == 0
                    );
                }
            }
        }
    }

    #[test]
    fn the_same_lists_as_without() {
        for n in [0usize, 1, 1000, WORTH / 4 - 1, WORTH / 4, 3 * WORTH / 4 + 5] {
            let mut v: Vec<f32> = zeros(n);
            assert_eq!(
                (v.len(), v.iter().filter(|x| x.to_bits() != 0).count()),
                (n, 0)
            );
            v.iter_mut().enumerate().for_each(|(i, x)| *x = i as f32);
            v.push(-1.0);
            assert!(v[..n].iter().enumerate().all(|(i, &x)| x == i as f32));
            let mut r: Vec<u32> = room(n);
            assert!(r.is_empty() && r.capacity() >= n);
            r.extend(0..n as u32);
            assert!(r.iter().enumerate().all(|(i, &x)| x == i as u32));
        }
    }
}
