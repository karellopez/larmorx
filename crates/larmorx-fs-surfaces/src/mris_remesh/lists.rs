// SPDX-License-Identifier: Apache-2.0
//! Many short lists in one block of memory: the triangles at a point or an edge, a point's neighbours.

/// Where a list stands: its first item, its length, its room.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    first: u32,
    len: u32,
    room: u32,
}

/// Lists of a few items each. One that outgrows its room moves to the block's end.
#[derive(Clone, Debug, Default)]
pub(super) struct Lists<T> {
    places: Vec<Place>,
    items: Vec<T>,
}

impl<T: Copy + Default> Lists<T> {
    /// Empty lists with room for `count` items and `more`.
    pub fn with_room(counts: impl Iterator<Item = u32>, more: u32) -> Lists<T> {
        let mut lists = Lists::default();
        lists.empty(counts, more);
        lists
    }

    /// The same in the memory these lists have.
    pub fn empty(&mut self, counts: impl Iterator<Item = u32>, more: u32) {
        let mut first = 0;
        self.places.clear();
        self.places.extend(counts.map(|n| {
            let room = n + more;
            let place = Place {
                first,
                len: 0,
                room,
            };
            first += room;
            place
        }));
        // (what stood there before is written over)
        self.items.resize(first as usize, T::default());
    }

    pub fn len(&self) -> usize {
        self.places.len()
    }

    #[inline(always)]
    pub fn of(&self, k: u32) -> &[T] {
        let p = self.places[k as usize];
        &self.items[p.first as usize..][..p.len as usize]
    }

    #[inline(always)]
    pub fn of_mut(&mut self, k: u32) -> &mut [T] {
        let p = self.places[k as usize];
        &mut self.items[p.first as usize..][..p.len as usize]
    }

    /// One more list, at the end.
    pub fn add(&mut self, list: &[T]) {
        let (first, len) = (self.items.len() as u32, list.len() as u32);
        let room = len.max(2);
        self.items.extend_from_slice(list);
        self.items
            .resize(first as usize + room as usize, T::default());
        self.places.push(Place { first, len, room });
    }

    pub fn push(&mut self, k: u32, item: T) {
        let p = &mut self.places[k as usize];
        if p.len == p.room {
            let first = self.items.len();
            let old = p.first as usize..(p.first + p.len) as usize;
            self.items.extend_from_within(old);
            p.room = 2 * p.room + 2;
            p.first = first as u32;
            self.items.resize(first + p.room as usize, T::default());
        }
        self.items[(p.first + p.len) as usize] = item;
        p.len += 1;
    }

    pub fn insert(&mut self, k: u32, at: usize, item: T) {
        self.push(k, item);
        self.of_mut(k)[at..].rotate_right(1);
    }

    pub fn remove(&mut self, k: u32, at: usize) {
        self.of_mut(k)[at..].rotate_left(1);
        self.places[k as usize].len -= 1;
    }

    /// The last item in the place of this one.
    pub fn swap_out(&mut self, k: u32, at: usize) {
        let list = self.of_mut(k);
        list[at] = list[list.len() - 1];
        self.places[k as usize].len -= 1;
    }

    pub fn clear(&mut self, k: u32) {
        self.places[k as usize].len = 0;
    }
}
