// SPDX-License-Identifier: Apache-2.0
//! ITK v5.4.5's moving histogram (`itkMovingHistogramImageFilter.hxx`,
//! `itkMovingHistogramImageFilterBase.hxx`, `itkMorphologyHistogram.h`) on one thread, value for
//! value, with what it does to zeros of both signs, to NaN and on images one voxel wide. The grayscale
//! dilation and erosion ([`crate::morphology::grayscale`]) and ANTs' neighbourhood statistics use it
//! only where that shows; everywhere else their fast filters give the same bits.
//!
//! The filter keeps a histogram of the kernel's values (a `std::map` from value to count) and moves it
//! voxel by voxel along the lines of the first axis. For the start of the next line it keeps one
//! histogram an axis, each at the start of that axis' last line. After a move along an axis it copies
//! the moved histogram to every axis that has made *more steps* so far, meaning the faster ones.
//! On an image one voxel wide the first axis has made as many steps as the second, not more, until
//! the first plane is done: its histogram stays behind and the first plane's values come from a wrong
//! place ([`lines_lose_their_place`]). The same happens to an axis of two voxels before the last one.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::morphology::ball_contains;
use crate::volume::strides;

/// What [`walk`] moves over the image: the values under the kernel.
pub trait Tally: Clone {
    fn add(&mut self, value: f32);
    fn remove(&mut self, value: f32);
    /// Whether the original program is dead by now: [`walk`] ends with `None`.
    fn dead(&self) -> bool {
        false
    }
}

/// A value in the map's order: the smallest first for an erosion, the largest first for a dilation;
/// zeros of both signs are one key.
#[derive(Clone, Copy, PartialEq)]
struct Key(f32);

impl Eq for Key {}

impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.partial_cmp(&other.0).unwrap_or(Ordering::Equal)
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// `MorphologyHistogram<float, Compare>`: a count for each value.
///
/// NaN compares false with everything, so `std::map` takes it for the first key it holds (its search
/// goes left all the way, and the key found there is not greater): a NaN is counted as the extreme
/// value of the moment. In an empty map it becomes the only key, which every later value then equals.
#[derive(Clone, Default)]
struct Histogram {
    /// For a dilation the keys are the values' negatives, so the first is the largest.
    max: bool,
    map: BTreeMap<Key, (f32, u64)>,
    /// The entry of a NaN that came first.
    nan: Option<(f32, u64)>,
}

impl Tally for Histogram {
    fn add(&mut self, value: f32) {
        let n = self.count(value);
        *n = n.wrapping_add(1);
    }

    fn remove(&mut self, value: f32) {
        let n = self.count(value);
        *n = n.wrapping_sub(1);
    }
}

impl Histogram {
    fn count(&mut self, value: f32) -> &mut u64 {
        if self.nan.is_none() && value.is_nan() && self.map.is_empty() {
            self.nan = Some((value, 0));
        }
        if let Some(entry) = &mut self.nan {
            return &mut entry.1;
        }
        if value.is_nan() {
            let entry = self.map.first_entry().expect("a map that holds something");
            return &mut entry.into_mut().1;
        }
        let key = Key(if self.max { -value } else { value });
        &mut self.map.entry(key).or_insert((value, 0)).1
    }

    /// `GetValue`: the first key with a count. The counts add up to the ball's voxels, so there is
    /// one; an empty map would give what libstdc++ keeps in its header there, 0.
    fn value(&mut self) -> f32 {
        if let Some((value, n)) = self.nan {
            if n != 0 {
                return value;
            }
            self.nan = None;
        }
        while let Some(first) = self.map.first_entry() {
            if first.get().1 != 0 {
                return first.get().0;
            }
            first.remove();
        }
        0.0
    }
}

/// The place of each axis' histogram as the filter walks over the lines of an image: which one the
/// next line starts from, and which ones are copied from it.
struct Lines {
    size: Vec<usize>,
    /// The start of the current line.
    start: Vec<usize>,
    /// `Steps`: the voxels passed along the first axis, and the moves made along the others.
    steps: Vec<usize>,
}

impl Lines {
    fn new(size: &[usize]) -> Self {
        Self {
            size: size.to_vec(),
            start: vec![0; size.len()],
            steps: vec![0; size.len()],
        }
    }

    /// `GetDirAndOffset` after a line: the next line's start, and the axis it is one step further
    /// on; `None` after the last line.
    fn next(&mut self) -> Option<usize> {
        self.steps[0] += self.size[0];
        let axis = (1..self.size.len()).find(|&a| {
            self.start[a] += 1;
            if self.start[a] == self.size[a] {
                self.start[a] = 0;
            }
            self.start[a] != 0
        })?;
        self.steps[axis] += 1;
        Some(axis)
    }

    /// Whether axis `a`'s histogram becomes a copy of the one moved along `axis`.
    fn copied(&self, a: usize, axis: usize) -> bool {
        self.steps[a] > self.steps[axis]
    }
}

/// Whether some line of an image of `size` starts from a histogram that is not at its place (module
/// documentation).
pub fn lines_lose_their_place(size: &[usize]) -> bool {
    let d = size.len();
    // With `L` lines done, the axes after the first have made `L` moves together, and an axis `n`
    // long `n - 1` for each of the next axis: an axis of three voxels is always ahead of the next,
    // and so is a first axis of two.
    if size.contains(&0) || (size[0] >= 2 && size[1..d.max(2) - 1].iter().all(|&n| n >= 3)) {
        return false;
    }
    let mut lines = Lines::new(size);
    // Where each axis' histogram is.
    let mut at = vec![vec![0usize; d]; d];
    loop {
        if at[0] != lines.start {
            return true;
        }
        at[0][0] += size[0];
        let Some(axis) = lines.next() else {
            return false;
        };
        at[axis][axis] += 1;
        let moved = at[axis].clone();
        for (a, place) in at.iter_mut().enumerate() {
            if lines.copied(a, axis) {
                place.clone_from(&moved);
            }
        }
    }
}

/// The voxels a step of the kernel by one voxel along an axis adds and removes, as offsets from the
/// centre before the step, in the filter's order.
type Step = (Vec<Vec<isize>>, Vec<Vec<isize>>);

/// The moving histogram's maximum (`max`) or minimum over the ball of `radius` in every voxel of an
/// image; voxels outside it count as `-f32::MAX` (`f32::MAX`).
pub(crate) fn moving_histogram(data: &[f32], size: &[usize], radius: usize, max: bool) -> Vec<f32> {
    let boundary = if max { -f32::MAX } else { f32::MAX };
    let kernel = Kernel::new(size.len(), radius, |o| ball_contains(radius, o));
    let first = Histogram {
        max,
        ..Histogram::default()
    };
    walk(data, size, &kernel, Some(boundary), first, Histogram::value)
        .expect("a histogram that never dies")
}

/// A kernel as the moving histogram takes it (`MovingHistogramImageFilterBase::SetKernel`).
pub struct Kernel {
    /// Its voxels' offsets from the centre, the first axis fastest.
    offsets: Vec<Vec<isize>>,
    /// The voxels a step forward along each axis adds and removes.
    steps: Vec<Step>,
}

impl Kernel {
    /// The voxels within `radius` along every one of `d` axes that `contains` takes. It must be
    /// alike along all axes, for the walk to go along the first.
    pub fn new(d: usize, radius: usize, contains: impl Fn(&[isize]) -> bool) -> Self {
        let r = radius as isize;
        let inside = |o: &[isize]| o.iter().all(|c| c.abs() <= r) && contains(o);
        let offsets: Vec<_> = offsets(d, radius)
            .into_iter()
            .filter(|o| inside(o))
            .collect();
        // `m_AddedOffsets` and `m_RemovedOffsets`: `push_front` leaves them last voxel first.
        let steps = (0..d)
            .map(|axis| {
                let moved = |o: &[isize], by: isize| {
                    let mut o = o.to_vec();
                    o[axis] += by;
                    o
                };
                let last_first = || offsets.iter().rev();
                (
                    last_first()
                        .map(|o| moved(o, 1))
                        .filter(|o| !inside(o))
                        .collect(),
                    last_first()
                        .filter(|o| !inside(&moved(o, -1)))
                        .cloned()
                        .collect(),
                )
            })
            .collect();
        Self { offsets, steps }
    }
}

/// `MovingHistogramImageFilter`: `value` of the histogram of the kernel's voxels around every voxel
/// of an image, `first` being an empty one; voxels outside the image count as `boundary`, or not at
/// all. `None` when a tally is [`Tally::dead`].
pub fn walk<T: Tally>(
    data: &[f32],
    size: &[usize],
    kernel: &Kernel,
    boundary: Option<f32>,
    mut first: T,
    mut value: impl FnMut(&mut T) -> f32,
) -> Option<Vec<f32>> {
    let d = size.len();
    let mut out = vec![0.0f32; data.len()];
    if data.is_empty() {
        return Some(out);
    }
    let stride = strides(size);
    let voxel = |centre: &[usize], offset: &[isize]| -> Option<f32> {
        let mut at = 0;
        for a in 0..d {
            let c = centre[a] as isize + offset[a];
            if c < 0 || c >= size[a] as isize {
                return boundary;
            }
            at += c as usize * stride[a];
        }
        Some(data[at])
    };
    let push = |tally: &mut T, centre: &[usize], axis: usize| {
        let (added, removed) = &kernel.steps[axis];
        let values = |offsets: &'_ [Vec<isize>]| -> Vec<f32> {
            offsets.iter().filter_map(|o| voxel(centre, o)).collect()
        };
        values(added).into_iter().for_each(|v| tally.add(v));
        values(removed).into_iter().for_each(|v| tally.remove(v));
    };
    let mut lines = Lines::new(size);
    for v in kernel
        .offsets
        .iter()
        .rev()
        .filter_map(|o| voxel(&lines.start, o))
    {
        first.add(v);
    }
    let mut tallies = vec![first; d];
    let mut centre = vec![0usize; d];
    for row in out.chunks_mut(size[0]) {
        centre.copy_from_slice(&lines.start);
        for (x, o) in row.iter_mut().enumerate() {
            centre[0] = x;
            *o = value(&mut tallies[0]);
            push(&mut tallies[0], &centre, 0);
            if tallies[0].dead() {
                return None;
            }
        }
        let Some(axis) = lines.next() else { break };
        centre.copy_from_slice(&lines.start);
        centre[axis] -= 1;
        push(&mut tallies[axis], &centre, axis);
        if tallies[axis].dead() {
            return None;
        }
        for a in 0..d {
            if lines.copied(a, axis) {
                tallies[a] = tallies[axis].clone();
            }
        }
    }
    Some(out)
}

/// The offsets of a box of `radius` from its centre, the first axis fastest.
fn offsets(d: usize, radius: usize) -> Vec<Vec<isize>> {
    let r = radius as isize;
    let mut all = Vec::new();
    let mut o = vec![-r; d];
    loop {
        all.push(o.clone());
        let stepped = o.iter_mut().any(|c| {
            *c = if *c == r { -r } else { *c + 1 };
            *c != -r
        });
        if !stepped {
            return all;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thin_images_lose_their_place() {
        for (size, lost) in [
            (vec![5usize, 1, 4], false),
            (vec![2, 3, 3, 1], false),
            (vec![1, 1, 7], true),
            (vec![1, 5, 13], true),
            (vec![9, 2, 4], true),
            (vec![22, 2, 1, 8], true),
            (vec![22, 3, 2, 8], true),
            (vec![22, 3, 2, 1], false),
            (vec![4, 9], false),
        ] {
            assert_eq!(lines_lose_their_place(&size), lost, "{size:?}");
        }
    }

    #[test]
    fn the_first_plane_of_an_image_one_voxel_wide() {
        // `ImageMath 3 o GD a 0`, a of 1 x 3 x 2 voxels: ANTs' values, printed by a run.
        let data = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
        let out = moving_histogram(&data, &[1, 3, 2], 0, true);
        assert_eq!(out[0], 1.0);
        assert_eq!(out[1], -f32::MAX);
        assert_eq!(out[3..], [4.0, 5.0, 6.0]);
    }

    #[test]
    fn nan_is_counted_as_the_first_key() {
        let mut h = Histogram::default();
        h.add(2.0);
        h.add(f32::NAN);
        h.remove(2.0);
        assert_eq!(h.value(), 2.0);
        h.add(1.0);
        h.remove(f32::NAN);
        // The NaN is taken off the 1 now, and the 2 stays.
        assert_eq!(h.value(), 2.0);
    }
}
