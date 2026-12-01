// SPDX-License-Identifier: Apache-2.0
//! §17.1: a number cut by the end of the file. Within one call of one of part 2's functions, the
//! numbers are read into two places of 8 bytes: the **shared bytes** take the integers, floats and
//! longs (a 32-bit number its last 4 bytes, a long all 8; the number's bytes in file order, a
//! float's reversed), the **double bytes** the doubles (their bytes reversed) and a long's bytes
//! reversed too. A number the file cuts after `k` of its bytes takes the file's `k` bytes, then the
//! bytes that follow them in its memory as it stands, read big-endian. [`Slots`] models those two
//! places byte by byte, each byte known (an earlier number of the same run left it) or not (memory
//! contents): with `reproduce` a cut number takes the known bytes (its notice then says `as in
//! FreeSurfer`), 0 for the others; by default every missing byte is 0.

/// The kind of a number, which decides the place it is read into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A 32-bit integer: the shared bytes' last 4, in file order.
    Int,
    /// A float: the shared bytes' last 4, left reversed.
    Float,
    /// A 64-bit integer: all 8 shared bytes in file order, the double bytes reversed.
    Long,
    /// A double: the double bytes, left reversed.
    Double,
}

/// The two places of §17.1, byte by byte (`None`: memory contents).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slots {
    shared: [Option<u8>; 8],
    dbl: [Option<u8>; 8],
}

/// How a cut number's missing bytes were filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filled {
    /// Every missing byte from an earlier number of the same run (FreeSurfer's bytes).
    Known,
    /// At least one missing byte is memory contents in FreeSurfer (0 here).
    Memory,
}

impl Slots {
    /// A call's start: both places memory contents.
    pub fn new() -> Slots {
        Slots::default()
    }

    /// Something else between two numbers (an allocation, a name or data read, a print, a call of
    /// another function): the next number is memory contents.
    pub fn forget(&mut self) {
        *self = Slots::default();
    }

    /// The place a number of `kind` is read into.
    fn place(&self, kind: Kind) -> &[Option<u8>] {
        match kind {
            Kind::Int | Kind::Float => &self.shared[4..],
            Kind::Long => &self.shared[..],
            Kind::Double => &self.dbl[..],
        }
    }

    /// The bytes of a number the file gave `got` of: `b[..got]` holds them; the others are taken
    /// from the number's place where known and `reproduce`, else 0. Returns how they were filled
    /// (`None` when the number was whole) and leaves the places as such a number does.
    pub fn complete(
        &mut self,
        kind: Kind,
        b: &mut [u8],
        got: usize,
        reproduce: bool,
    ) -> Option<Filled> {
        let n = b.len();
        let mut known = vec![true; n];
        let mut filled = None;
        if got < n {
            let place = self.place(kind).to_vec();
            let mut all = true;
            for i in got..n {
                match place.get(i).copied().flatten() {
                    Some(x) if reproduce => b[i] = x,
                    Some(_) => b[i] = 0,
                    None => {
                        b[i] = 0;
                        known[i] = false;
                        all = false;
                    }
                }
                if !reproduce {
                    known[i] = false;
                }
            }
            filled = Some(if all { Filled::Known } else { Filled::Memory });
        }
        let byte = |i: usize| known[i].then_some(b[i]);
        match kind {
            Kind::Int => {
                for i in 0..4 {
                    self.shared[4 + i] = byte(i);
                }
            }
            Kind::Float => {
                for i in 0..4 {
                    self.shared[4 + i] = byte(3 - i);
                }
            }
            Kind::Long => {
                for i in 0..8 {
                    self.shared[i] = byte(i);
                    self.dbl[i] = byte(7 - i);
                }
            }
            Kind::Double => {
                for i in 0..8 {
                    self.dbl[i] = byte(7 - i);
                }
            }
        }
        filled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spec_examples() {
        // tag 31, then a long cut after 6 bytes: it ends with the integer before it
        let mut s = Slots::new();
        let mut t = [0, 0, 0, 0x1f];
        assert_eq!(s.complete(Kind::Int, &mut t, 4, true), None);
        let mut l = [0, 0, 0, 0, 1, 2, 0, 0];
        assert_eq!(s.complete(Kind::Long, &mut l, 6, true), Some(Filled::Known));
        assert_eq!(u64::from_be_bytes(l), 0x0000_0000_0102_001f);
        // a double cut at 0 bytes after a flat of 11: the long's bytes reversed
        let mut s = Slots::new();
        let mut f = 11i64.to_be_bytes();
        s.complete(Kind::Long, &mut f, 8, true);
        let mut d = [0u8; 8];
        assert_eq!(
            s.complete(Kind::Double, &mut d, 0, true),
            Some(Filled::Known)
        );
        assert_eq!(u64::from_be_bytes(d), 0x0b00_0000_0000_0000);
        // two floats cut at 0 bytes alternate between the two orders
        let mut s = Slots::new();
        let mut a = [1, 2, 3, 4];
        s.complete(Kind::Float, &mut a, 4, true);
        let mut b = [0u8; 4];
        s.complete(Kind::Float, &mut b, 0, true);
        assert_eq!(b, [4, 3, 2, 1]);
        let mut c = [0u8; 4];
        s.complete(Kind::Float, &mut c, 0, true);
        assert_eq!(c, [1, 2, 3, 4]);
        // an integer cut leaves the double bytes alone; a call's first number is memory contents
        let mut s = Slots::new();
        let mut i = [0u8; 4];
        assert_eq!(s.complete(Kind::Int, &mut i, 1, true), Some(Filled::Memory));
        // by default every missing byte is 0
        let mut s = Slots::new();
        s.complete(Kind::Int, &mut [9, 9, 9, 9], 4, false);
        let mut j = [0u8; 4];
        assert_eq!(s.complete(Kind::Int, &mut j, 0, false), Some(Filled::Known));
        assert_eq!(j, [0; 4]);
    }
}
