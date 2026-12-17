// SPDX-License-Identifier: Apache-2.0
//! [`ThinList`]: a list of plain values owned through one pointer, for records that hold many
//! short lists (a surface's per-vertex neighbour, face and distance lists, one record per vertex).
//!
//! `Vec<T>` keeps its pointer, length and capacity in the record (24 bytes; `Option<Vec<T>>` 24),
//! `Box<[T]>` its pointer and length (16). A `ThinList<T>` keeps only the pointer (8 bytes, and
//! `Option<ThinList<T>>` 8 too: the pointer is never null); the length lives in the allocation, in
//! a 4-byte header before the values. The allocation is exact (no spare capacity: growing
//! reallocates to the new length, as C's `realloc` of an array does), and an empty list allocates
//! nothing (it points at one shared, never-written header of length 0).
//!
//! Only `Copy` values of nonzero size (numbers, small plain records): nothing is ever dropped
//! value by value. The values are reached as a slice (`Deref<Target = [T]>`), so a
//! `ThinList<T>` reads like a `Vec<T>` or a `Box<[T]>`.
//!
//! This module is one of larmorx-core's audited `unsafe` exceptions (CLAUDE.md rule 5): the
//! allocation, the slice views and the thread markers. The invariant every `unsafe` block relies
//! on is written once on [`ThinList`] and at each block; the module's tests exercise every path
//! (empty, growing, shrinking to and from zero, clones, both alignments in use).

use std::alloc::{self, Layout};
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::ptr::{self, NonNull};

/// The allocation's header: the number of values that follow it.
#[repr(C)]
struct Header {
    len: u32,
}

/// The header every empty list points at. It is never written: a list writes its header only
/// when it owns an allocation (length above 0).
static EMPTY: Header = Header { len: 0 };

/// A list of `T` owned through one pointer, its length stored before the values (module docs).
///
/// Invariant (every `unsafe` block below relies on it): either the list is empty and `ptr` points
/// at [`EMPTY`] (nothing allocated, nothing written), or `ptr` is the start of a live allocation
/// made with `Self::layout(len)` from the global allocator, owned by this list alone, whose
/// [`Header`] holds `len` (between 1 and `u32::MAX`), followed at `Self::data_offset()` by `len`
/// initialised values of `T`.
pub struct ThinList<T: Copy> {
    ptr: NonNull<Header>,
    _owns: PhantomData<T>,
}

// SAFETY: a `ThinList<T>` owns its values as a `Box<[T]>` does (no sharing, no interior
// mutability; `EMPTY` is never written), so it may move to or be shared with another thread
// exactly when `T` may.
#[allow(unsafe_code)]
unsafe impl<T: Copy + Send> Send for ThinList<T> {}
// SAFETY: as above; `&ThinList<T>` gives only `&[T]`.
#[allow(unsafe_code)]
unsafe impl<T: Copy + Sync> Sync for ThinList<T> {}

impl<T: Copy> ThinList<T> {
    /// The values' offset from the header's start (4 for values aligned to 4 bytes or less).
    #[inline]
    fn data_offset() -> usize {
        const {
            assert!(
                size_of::<T>() > 0,
                "ThinList holds values of nonzero size only"
            )
        };
        let (_, off) = Layout::new::<Header>()
            .extend(Layout::new::<T>())
            .expect("a ThinList header and value fit a layout");
        off
    }

    /// The layout of an allocation holding `len` values (`None`: more than `u32::MAX` values or
    /// more bytes than a layout allows).
    #[inline]
    fn try_layout(len: usize) -> Option<Layout> {
        u32::try_from(len).ok()?;
        let values = Layout::array::<T>(len).ok()?;
        Layout::new::<Header>()
            .extend(values)
            .ok()
            .map(|(layout, _)| layout)
    }

    /// The layout of an allocation holding `len` values (panics on overflow, as `Vec` does).
    #[inline]
    fn layout(len: usize) -> Layout {
        Self::try_layout(len).expect("ThinList capacity overflow")
    }

    /// The pointer to [`EMPTY`].
    #[inline]
    fn empty_ptr() -> NonNull<Header> {
        NonNull::from(&EMPTY)
    }

    /// An empty list (nothing allocated).
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            ptr: Self::empty_ptr(),
            _owns: PhantomData,
        }
    }

    /// The number of values.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        // SAFETY: `ptr` points at a valid header (the invariant: `EMPTY` or this list's own
        // allocation), and no `&mut` to it exists while `&self` does.
        #[allow(unsafe_code)]
        let len = unsafe { (*self.ptr.as_ptr()).len };
        len as usize
    }

    /// Whether the list holds no values.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The values' start in an allocated list (`len() > 0`).
    #[inline]
    fn data_ptr(&self) -> *mut T {
        debug_assert!(!self.is_empty());
        // SAFETY: the list owns an allocation (len > 0), which holds the header and then, at
        // `data_offset()`, the values: the offset stays inside it.
        #[allow(unsafe_code)]
        unsafe {
            self.ptr
                .as_ptr()
                .cast::<u8>()
                .add(Self::data_offset())
                .cast::<T>()
        }
    }

    /// The values as a slice.
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        let len = self.len();
        if len == 0 {
            return &[];
        }
        // SAFETY: an allocated list holds `len` initialised values of `T` at `data_ptr()`,
        // aligned (the layout puts them at an offset aligned for `T`), borrowed with `&self`.
        #[allow(unsafe_code)]
        unsafe {
            std::slice::from_raw_parts(self.data_ptr(), len)
        }
    }

    /// The values as a mutable slice.
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        let len = self.len();
        if len == 0 {
            return &mut [];
        }
        // SAFETY: as `as_slice`; `&mut self` makes the borrow unique, and the allocation is this
        // list's alone (never `EMPTY`: len > 0).
        #[allow(unsafe_code)]
        unsafe {
            std::slice::from_raw_parts_mut(self.data_ptr(), len)
        }
    }

    /// A new allocation for `len` values (`len` > 0), its header written, its values not yet
    /// (`Err`: the size overflows, `None`, or the allocator refused it, the layout).
    fn try_alloc_uninit(len: usize) -> Result<NonNull<Header>, Option<Layout>> {
        debug_assert!(len > 0);
        let layout = Self::try_layout(len).ok_or(None)?;
        // SAFETY: the layout has a nonzero size (a header of 4 bytes at least).
        #[allow(unsafe_code)]
        let raw = unsafe { alloc::alloc(layout) };
        let p = NonNull::new(raw.cast::<Header>()).ok_or(Some(layout))?;
        // SAFETY: `p` is a fresh allocation of `layout`, aligned for `Header` and large enough;
        // `len` fits a `u32` (`try_layout`).
        #[allow(unsafe_code)]
        unsafe {
            p.as_ptr().write(Header { len: len as u32 });
        }
        Ok(p)
    }

    /// As [`Self::try_alloc_uninit`], failing as `Vec` does (a panic on overflow, the
    /// allocator's error handler when memory runs out).
    fn alloc_uninit(len: usize) -> NonNull<Header> {
        match Self::try_alloc_uninit(len) {
            Ok(p) => p,
            Err(failure) => fail(failure),
        }
    }

    /// A list of `len` copies of `value`.
    #[must_use]
    pub fn from_elem(value: T, len: usize) -> Self {
        match Self::try_from_elem(value, len) {
            Ok(list) => list,
            Err(failure) => fail(failure.0),
        }
    }

    /// A list of `len` copies of `value`, or an error when the memory cannot be had (C's
    /// `calloc` returning `NULL`).
    pub fn try_from_elem(value: T, len: usize) -> Result<Self, AllocFailure> {
        if len == 0 {
            return Ok(Self::new());
        }
        let list = Self {
            ptr: Self::try_alloc_uninit(len).map_err(AllocFailure)?,
            _owns: PhantomData,
        };
        let data = list.data_ptr();
        for i in 0..len {
            // SAFETY: `i < len`: inside the fresh allocation's values, written before any read.
            #[allow(unsafe_code)]
            unsafe {
                data.add(i).write(value);
            }
        }
        Ok(list)
    }

    /// A list holding a copy of `values`.
    #[must_use]
    pub fn from_slice(values: &[T]) -> Self {
        if values.is_empty() {
            return Self::new();
        }
        let list = Self {
            ptr: Self::alloc_uninit(values.len()),
            _owns: PhantomData,
        };
        // SAFETY: the fresh allocation holds room for `values.len()` values at `data_ptr()`; a
        // fresh allocation does not overlap `values`.
        #[allow(unsafe_code)]
        unsafe {
            ptr::copy_nonoverlapping(values.as_ptr(), list.data_ptr(), values.len());
        }
        list
    }

    /// The list made `new_len` long: values kept up to the shorter length, new places set to
    /// `value` (an exact reallocation, as C's `realloc`; to 0, the allocation is freed).
    pub fn resize(&mut self, new_len: usize, value: T) {
        if let Err(failure) = self.try_resize(new_len, value) {
            fail(failure.0);
        }
    }

    /// As [`Self::resize`], or an error when the memory cannot be had, the list then unchanged
    /// (C's `realloc` returning `NULL`).
    pub fn try_resize(&mut self, new_len: usize, value: T) -> Result<(), AllocFailure> {
        let old_len = self.len();
        if new_len == old_len {
            return Ok(());
        }
        if new_len == 0 {
            *self = Self::new();
            return Ok(());
        }
        if old_len == 0 {
            *self = Self::try_from_elem(value, new_len)?;
            return Ok(());
        }
        let new_layout = Self::try_layout(new_len).ok_or(AllocFailure(None))?;
        let old_layout = Self::layout(old_len);
        // SAFETY: the list owns an allocation made with `old_layout` (the invariant; old_len >
        // 0); the new size is nonzero and, as `Layout::array` and `extend` checked, does not
        // overflow `isize` once aligned; the alignment is the same.
        #[allow(unsafe_code)]
        let raw = unsafe {
            alloc::realloc(
                self.ptr.as_ptr().cast::<u8>(),
                old_layout,
                new_layout.size(),
            )
        };
        // a refused reallocation leaves the old allocation (and so the list) as it was
        let p = NonNull::new(raw.cast::<Header>()).ok_or(AllocFailure(Some(new_layout)))?;
        // the old pointer is no longer valid; the new allocation holds the old header and the
        // first min(old_len, new_len) values
        self.ptr = p;
        // SAFETY: `p` is this list's allocation for `new_len` values (`new_len` fits a `u32`:
        // `try_layout`); its header is written, then the places from `old_len` to `new_len`
        // (when growing) before any read.
        #[allow(unsafe_code)]
        unsafe {
            (*p.as_ptr()).len = new_len as u32;
        }
        if new_len > old_len {
            let data = self.data_ptr();
            for i in old_len..new_len {
                // SAFETY: `i < new_len`: inside the allocation's values.
                #[allow(unsafe_code)]
                unsafe {
                    data.add(i).write(value);
                }
            }
        }
        Ok(())
    }

    /// The list cut to its first `len` values (nothing when it is not longer).
    pub fn truncate(&mut self, len: usize) {
        if len < self.len() {
            let keep = self.as_slice()[0];
            self.resize(len, keep);
        }
    }

    /// `value` appended (one exact reallocation).
    pub fn push(&mut self, value: T) {
        let len = self.len();
        self.resize(len + 1, value);
    }

    /// `values` appended (one exact reallocation).
    pub fn extend_from_slice(&mut self, values: &[T]) {
        if values.is_empty() {
            return;
        }
        let len = self.len();
        self.resize(len + values.len(), values[0]);
        self.as_mut_slice()[len..].copy_from_slice(values);
    }

    /// The list emptied (its allocation freed).
    pub fn clear(&mut self) {
        *self = Self::new();
    }

    /// The values in a `Vec`.
    #[must_use]
    pub fn into_vec(self) -> Vec<T> {
        self.as_slice().to_vec()
    }
}

/// A [`ThinList`] allocation that could not be made: its layout (`None`: the size overflows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocFailure(pub Option<Layout>);

/// `Vec`'s failures: a panic on a size that overflows, the allocator's error handler (an abort)
/// when memory runs out.
fn fail(failure: Option<Layout>) -> ! {
    match failure {
        Some(layout) => alloc::handle_alloc_error(layout),
        None => panic!("ThinList capacity overflow"),
    }
}

impl<T: Copy> Drop for ThinList<T> {
    fn drop(&mut self) {
        let len = self.len();
        if len > 0 {
            // SAFETY: an allocated list (len > 0) owns its allocation, made with
            // `Self::layout(len)`; nothing uses it after this.
            #[allow(unsafe_code)]
            unsafe {
                alloc::dealloc(self.ptr.as_ptr().cast::<u8>(), Self::layout(len));
            }
        }
    }
}

impl<T: Copy> Default for ThinList<T> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy> Clone for ThinList<T> {
    fn clone(&self) -> Self {
        Self::from_slice(self.as_slice())
    }
}

impl<T: Copy> Deref for ThinList<T> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: Copy> DerefMut for ThinList<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T: Copy> AsRef<[T]> for ThinList<T> {
    #[inline]
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: Copy> AsMut<[T]> for ThinList<T> {
    #[inline]
    fn as_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T: Copy + fmt::Debug> fmt::Debug for ThinList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl<T: Copy + PartialEq> PartialEq for ThinList<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + Eq> Eq for ThinList<T> {}

impl<T: Copy + PartialEq> PartialEq<[T]> for ThinList<T> {
    #[inline]
    fn eq(&self, other: &[T]) -> bool {
        self.as_slice() == other
    }
}

impl<T: Copy + PartialEq> PartialEq<Vec<T>> for ThinList<T> {
    #[inline]
    fn eq(&self, other: &Vec<T>) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + std::hash::Hash> std::hash::Hash for ThinList<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state);
    }
}

impl<T: Copy> From<&[T]> for ThinList<T> {
    #[inline]
    fn from(values: &[T]) -> Self {
        Self::from_slice(values)
    }
}

impl<T: Copy> From<Vec<T>> for ThinList<T> {
    #[inline]
    fn from(values: Vec<T>) -> Self {
        Self::from_slice(&values)
    }
}

impl<T: Copy, const N: usize> From<[T; N]> for ThinList<T> {
    #[inline]
    fn from(values: [T; N]) -> Self {
        Self::from_slice(&values)
    }
}

impl<T: Copy> FromIterator<T> for ThinList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let values: Vec<T> = iter.into_iter().collect();
        Self::from_slice(&values)
    }
}

impl<'a, T: Copy> IntoIterator for &'a ThinList<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<'a, T: Copy> IntoIterator for &'a mut ThinList<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.as_mut_slice().iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(size_of::<ThinList<i32>>(), 8);
        assert_eq!(size_of::<Option<ThinList<i32>>>(), 8);
        assert_eq!(size_of::<Option<ThinList<u8>>>(), 8);
        assert_eq!(size_of::<Option<ThinList<f64>>>(), 8);
        assert_eq!(ThinList::<i32>::data_offset(), 4);
        assert_eq!(ThinList::<u8>::data_offset(), 4);
        assert_eq!(ThinList::<f64>::data_offset(), 8);
        assert_eq!(ThinList::<i32>::layout(6).size(), 28);
        assert_eq!(ThinList::<u8>::layout(6).size(), 10);
    }

    #[test]
    fn empty() {
        let e = ThinList::<i32>::new();
        assert!(e.is_empty());
        assert_eq!(e.len(), 0);
        assert_eq!(e.as_slice(), &[] as &[i32]);
        assert_eq!(e, ThinList::default());
        assert_eq!(ThinList::<i32>::from_elem(7, 0), e);
        assert_eq!(ThinList::<i32>::from_slice(&[]), e);
        let mut m = e.clone();
        assert_eq!(m.as_mut_slice(), &mut [] as &mut [i32]);
        m.truncate(3);
        m.clear();
        assert!(m.is_empty());
        assert_eq!(format!("{e:?}"), "[]");
    }

    #[test]
    fn grow_shrink_and_back_to_empty() {
        let mut l = ThinList::<i32>::from_elem(3, 2);
        assert_eq!(l.as_slice(), &[3, 3]);
        l.resize(5, 9);
        assert_eq!(l.as_slice(), &[3, 3, 9, 9, 9]);
        l[1] = -4;
        l.resize(3, 0);
        assert_eq!(l.as_slice(), &[3, -4, 9]);
        l.push(11);
        l.extend_from_slice(&[12, 13]);
        assert_eq!(l, vec![3, -4, 9, 11, 12, 13]);
        l.truncate(2);
        assert_eq!(l.into_vec(), vec![3, -4]);
        let mut z = ThinList::<u8>::from([1u8, 2, 3]);
        z.resize(0, 0);
        assert!(z.is_empty());
        z.resize(4, 7);
        assert_eq!(z.as_slice(), &[7, 7, 7, 7]);
        z.clear();
        z.push(5);
        assert_eq!(z.as_slice(), &[5]);
        let mut w = ThinList::<f64>::from_slice(&[0.5, -1.25]);
        w.resize(40, 2.0);
        assert_eq!(w[1], -1.25);
        assert_eq!(w[39], 2.0);
        assert_eq!(w.len(), 40);
    }

    #[test]
    fn failures_leave_the_list_unchanged() {
        let mut l = ThinList::<i32>::from_elem(5, 3);
        assert_eq!(l.try_resize(usize::MAX / 2, 0), Err(AllocFailure(None)));
        assert_eq!(
            l.try_resize(u32::MAX as usize + 1, 0),
            Err(AllocFailure(None))
        );
        assert_eq!(l.as_slice(), &[5, 5, 5]);
        assert!(ThinList::<i32>::try_from_elem(0, usize::MAX / 2).is_err());
        assert!(ThinList::<u8>::try_from_elem(0, u32::MAX as usize + 1).is_err());
        assert_eq!(l.try_resize(4, 6), Ok(()));
        assert_eq!(l.as_slice(), &[5, 5, 5, 6]);
    }

    #[test]
    fn clones_are_independent_and_iterate() {
        let a: ThinList<i32> = (0..100).collect();
        let mut b = a.clone();
        for x in &mut b {
            *x *= 2;
        }
        assert_eq!(a.iter().sum::<i32>(), 4950);
        assert_eq!((&b).into_iter().sum::<i32>(), 9900);
        assert_ne!(a, b);
        let c: ThinList<i32> = a.as_slice().into();
        assert_eq!(a, c);
        assert_eq!(&a[..], &c[..]);
        let lists: Vec<Option<ThinList<i32>>> = (0..1000)
            .map(|k| (k % 3 != 0).then(|| ThinList::from_elem(k, (k % 17) as usize)))
            .collect();
        let copy = lists.clone();
        assert_eq!(lists, copy);
        let total: usize = lists.iter().flatten().map(|l| l.len()).sum();
        assert_eq!(
            total,
            (0..1000)
                .filter(|k| k % 3 != 0)
                .map(|k| k % 17)
                .sum::<i32>() as usize
        );
    }

    #[test]
    fn shared_between_threads() {
        let lists: Vec<ThinList<i32>> = (0..64).map(|k| ThinList::from_elem(k, 10)).collect();
        let sums: Vec<i32> = std::thread::scope(|s| {
            let hs: Vec<_> = lists
                .chunks(16)
                .map(|c| s.spawn(move || c.iter().map(|l| l.iter().sum::<i32>()).sum::<i32>()))
                .collect();
            hs.into_iter().map(|h| h.join().expect("thread")).collect()
        });
        assert_eq!(sums.iter().sum::<i32>(), (0..64).sum::<i32>() * 10);
    }
}
