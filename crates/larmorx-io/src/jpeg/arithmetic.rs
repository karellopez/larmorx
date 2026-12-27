// SPDX-License-Identifier: Apache-2.0 AND IJG
//! The arithmetic entropy decoder of the Independent JPEG Group's library, release 9f (`jdarith.c`,
//! `jaricom.c`; ITU-T T.81, annexes D, F and G), translated into Rust: sequential and progressive scans.
//!
//! This software is based in part on the work of the Independent JPEG Group (`LICENSES/IJG.txt`).
//! Changed from the original: the decoder's state is a value of its own; a binary decision's
//! probability state is a number and a sign instead of one byte.

use super::*;

/// A binary decision's state: the row of [`STATES`], and the likelier answer.
#[derive(Clone, Copy, Default)]
struct Bin {
    state: u8,
    likely: bool,
}

/// `jpeg_aritab` (table D.3, and a last row for a fixed probability of 0.5): the unlikely answer's
/// probability, the next states after the unlikely and the likely answer, and whether the
/// answers change their places.
#[rustfmt::skip]
const STATES: [(i64, u8, u8, bool); 114] = [
    (0x5a1d, 1, 1, true), (0x2586, 14, 2, false), (0x1114, 16, 3, false), (0x080b, 18, 4, false),
    (0x03d8, 20, 5, false), (0x01da, 23, 6, false), (0x00e5, 25, 7, false), (0x006f, 28, 8, false),
    (0x0036, 30, 9, false), (0x001a, 33, 10, false), (0x000d, 35, 11, false), (0x0006, 9, 12, false),
    (0x0003, 10, 13, false), (0x0001, 12, 13, false), (0x5a7f, 15, 15, true), (0x3f25, 36, 16, false),
    (0x2cf2, 38, 17, false), (0x207c, 39, 18, false), (0x17b9, 40, 19, false), (0x1182, 42, 20, false),
    (0x0cef, 43, 21, false), (0x09a1, 45, 22, false), (0x072f, 46, 23, false), (0x055c, 48, 24, false),
    (0x0406, 49, 25, false), (0x0303, 51, 26, false), (0x0240, 52, 27, false), (0x01b1, 54, 28, false),
    (0x0144, 56, 29, false), (0x00f5, 57, 30, false), (0x00b7, 59, 31, false), (0x008a, 60, 32, false),
    (0x0068, 62, 33, false), (0x004e, 63, 34, false), (0x003b, 32, 35, false), (0x002c, 33, 9, false),
    (0x5ae1, 37, 37, true), (0x484c, 64, 38, false), (0x3a0d, 65, 39, false), (0x2ef1, 67, 40, false),
    (0x261f, 68, 41, false), (0x1f33, 69, 42, false), (0x19a8, 70, 43, false), (0x1518, 72, 44, false),
    (0x1177, 73, 45, false), (0x0e74, 74, 46, false), (0x0bfb, 75, 47, false), (0x09f8, 77, 48, false),
    (0x0861, 78, 49, false), (0x0706, 79, 50, false), (0x05cd, 48, 51, false), (0x04de, 50, 52, false),
    (0x040f, 50, 53, false), (0x0363, 51, 54, false), (0x02d4, 52, 55, false), (0x025c, 53, 56, false),
    (0x01f8, 54, 57, false), (0x01a4, 55, 58, false), (0x0160, 56, 59, false), (0x0125, 57, 60, false),
    (0x00f6, 58, 61, false), (0x00cb, 59, 62, false), (0x00ab, 61, 63, false), (0x008f, 61, 32, false),
    (0x5b12, 65, 65, true), (0x4d04, 80, 66, false), (0x412c, 81, 67, false), (0x37d8, 82, 68, false),
    (0x2fe8, 83, 69, false), (0x293c, 84, 70, false), (0x2379, 86, 71, false), (0x1edf, 87, 72, false),
    (0x1aa9, 87, 73, false), (0x174e, 72, 74, false), (0x1424, 72, 75, false), (0x119c, 74, 76, false),
    (0x0f6b, 74, 77, false), (0x0d51, 75, 78, false), (0x0bb6, 77, 79, false), (0x0a40, 77, 48, false),
    (0x5832, 80, 81, true), (0x4d1c, 88, 82, false), (0x438e, 89, 83, false), (0x3bdd, 90, 84, false),
    (0x34ee, 91, 85, false), (0x2eae, 92, 86, false), (0x299a, 93, 87, false), (0x2516, 86, 71, false),
    (0x5570, 88, 89, true), (0x4ca9, 95, 90, false), (0x44d9, 96, 91, false), (0x3e22, 97, 92, false),
    (0x3824, 99, 93, false), (0x32b4, 99, 94, false), (0x2e17, 93, 86, false), (0x56a8, 95, 96, true),
    (0x4f46, 101, 97, false), (0x47e5, 102, 98, false), (0x41cf, 103, 99, false), (0x3c3d, 104, 100, false),
    (0x375e, 99, 93, false), (0x5231, 105, 102, false), (0x4c0f, 106, 103, false), (0x4639, 107, 104, false),
    (0x415e, 103, 99, false), (0x5627, 105, 106, true), (0x50e7, 108, 107, false), (0x4b85, 109, 103, false),
    (0x5597, 110, 109, false), (0x504f, 111, 107, false), (0x5a10, 110, 111, true), (0x5522, 112, 109, false),
    (0x59eb, 112, 111, true), (0x5a1d, 113, 113, false),
];

/// The state for a probability of 0.5 that stays so.
const FIXED: u8 = 113;
const DC_BINS: usize = 64;
const AC_BINS: usize = 256;
const TABLES: usize = 16;

/// `arith_entropy_decoder`, with the marker `DAC`'s numbers.
pub(super) struct Arithmetic {
    /// The base of the coding interval with the bits read ahead, and the interval's size.
    c: i64,
    a: i64,
    /// How many bits are read ahead; -16 before the first bytes; -1 after an error.
    ct: i32,
    dc_context: [usize; MAX_COMPS_IN_SCAN],
    dc: Vec<[Bin; DC_BINS]>,
    ac: Vec<[Bin; AC_BINS]>,
    fixed: Bin,
    pub(super) dc_low: [u8; TABLES],
    pub(super) dc_high: [u8; TABLES],
    pub(super) ac_k: [u8; TABLES],
}

impl Default for Arithmetic {
    fn default() -> Self {
        Arithmetic {
            c: 0,
            a: 0,
            ct: -16,
            dc_context: [0; MAX_COMPS_IN_SCAN],
            dc: vec![[Bin::default(); DC_BINS]; TABLES],
            ac: vec![[Bin::default(); AC_BINS]; TABLES],
            fixed: Bin {
                state: FIXED,
                likely: false,
            },
            dc_low: [0; TABLES],
            dc_high: [1; TABLES],
            ac_k: [5; TABLES],
        }
    }
}

/// Which bins a decision uses.
#[derive(Clone, Copy)]
enum At {
    Dc(usize, usize),
    Ac(usize, usize),
    Fixed,
}

impl At {
    fn plus(self, n: usize) -> At {
        match self {
            At::Dc(t, i) => At::Dc(t, i + n),
            At::Ac(t, i) => At::Ac(t, i + n),
            At::Fixed => At::Fixed,
        }
    }
}

/// A scan's error, after which its blocks stay as they are.
struct Overflow;

impl D<'_, '_> {
    /// `get_dac`.
    pub(super) fn get_dac(&mut self) -> Result<(), Fatal> {
        let mut length = self.two_bytes()? - 2;
        while length > 0 {
            let index = self.byte()? as usize;
            let v = self.byte()? as u8;
            length -= 2;
            if index >= 2 * TABLES {
                return Err(self.fatal(JERR_DAC_INDEX, &[index as i32]));
            }
            let a = &mut self.arithmetic;
            if index >= TABLES {
                a.ac_k[index - TABLES] = v;
            } else {
                (a.dc_low[index], a.dc_high[index]) = (v & 15, v >> 4);
                if v & 15 > v >> 4 {
                    return Err(self.fatal(JERR_DAC_VALUE, &[i32::from(v)]));
                }
            }
        }
        if length != 0 {
            return Err(self.fatal(JERR_BAD_LENGTH, &[]));
        }
        Ok(())
    }

    /// `start_pass`.
    pub(super) fn start_pass_arithmetic(&mut self) -> Result<(), Fatal> {
        if self.progressive {
            self.check_progression()?;
        } else if self.ss != 0 || self.se != 63 || self.ah != 0 || self.al != 0 {
            self.warn(JWRN_NOT_SEQUENTIAL, &[]);
        }
        for ci in 0..self.comps_in_scan {
            let c = &self.comps[self.cur_comp[ci]];
            let (dc, ac) = (c.dc_tbl_no, c.ac_tbl_no);
            for (used, table) in [(self.has_dc(), dc), (self.has_ac(), ac)] {
                if used && !(0..TABLES as i32).contains(&table) {
                    return Err(self.fatal(JERR_NO_ARITH_TABLE, &[table]));
                }
            }
        }
        self.begin();
        Ok(())
    }

    fn has_dc(&self) -> bool {
        !self.progressive || self.ss == 0 && self.ah == 0
    }

    fn has_ac(&self) -> bool {
        !self.progressive || self.ss != 0
    }

    /// The statistics and the decoder's registers at the start of a scan or restart interval.
    fn begin(&mut self) {
        for ci in 0..self.comps_in_scan {
            let c = &self.comps[self.cur_comp[ci]];
            let (dc, ac) = (c.dc_tbl_no as usize, c.ac_tbl_no as usize);
            if self.has_dc() {
                self.arithmetic.dc[dc] = [Bin::default(); DC_BINS];
                self.arithmetic.dc_context[ci] = 0;
                self.last_dc_val[ci] = 0;
            }
            if self.has_ac() {
                self.arithmetic.ac[ac] = [Bin::default(); AC_BINS];
            }
        }
        let a = &mut self.arithmetic;
        (a.c, a.a, a.ct) = (0, 0, -16);
        self.restarts_to_go = self.restart_interval;
    }

    /// `arith_decode`: one binary decision.
    fn decide(&mut self, at: At) -> Result<bool, Fatal> {
        while self.arithmetic.a < 0x8000 {
            self.arithmetic.ct -= 1;
            if self.arithmetic.ct < 0 {
                let byte = self.data_byte()?;
                let a = &mut self.arithmetic;
                a.c = a.c << 8 | i64::from(byte);
                a.ct += 8;
                if a.ct < 0 {
                    a.ct += 1;
                    if a.ct == 0 {
                        // The two first bytes are there.
                        a.a = 0x8000;
                    }
                }
            }
            self.arithmetic.a <<= 1;
        }
        let e = &mut *self.arithmetic;
        let bin = match at {
            At::Dc(t, i) => &mut e.dc[t][i],
            At::Ac(t, i) => &mut e.ac[t][i],
            At::Fixed => &mut e.fixed,
        };
        let (q, unlikely, likely, turn) = STATES[usize::from(bin.state)];
        let mut answer = bin.likely;
        e.a -= q;
        let cut = e.a << e.ct;
        // Whether the answer counts as the unlikely one: beyond the cut, unless the parts have changed
        // their sizes.
        let (beyond, smaller) = (e.c >= cut, e.a < q);
        if beyond {
            e.c -= cut;
            e.a = q;
        } else if e.a >= 0x8000 {
            return Ok(answer);
        }
        if beyond != smaller {
            answer = !answer;
            bin.state = unlikely;
            bin.likely ^= turn;
        } else {
            bin.state = likely;
        }
        Ok(answer)
    }

    /// The next byte of the scan; 0 once a marker is met.
    fn data_byte(&mut self) -> Result<u8, Fatal> {
        if self.unread_marker != 0 {
            return Ok(0);
        }
        let mut v = self.byte()?;
        if v == 0xff {
            while v == 0xff {
                v = self.byte()?;
            }
            if v == 0 {
                return Ok(0xff);
            }
            self.unread_marker = v;
            return Ok(0);
        }
        Ok(v as u8)
    }

    /// A value's size from its bins, `m`, doubled for each further bin; `None` beyond 15 bits.
    fn size(&mut self, mut m: i32, mut at: At) -> Result<Option<(i32, At)>, Fatal> {
        while self.decide(at)? {
            m <<= 1;
            if m == 0x8000 {
                return Ok(None);
            }
            at = at.plus(1);
        }
        Ok(Some((m, at)))
    }

    /// The bits below a value's highest, and its sign.
    fn value(&mut self, mut m: i32, at: At, negative: bool) -> Result<i32, Fatal> {
        let mut v = m;
        loop {
            m >>= 1;
            if m == 0 {
                break;
            }
            if self.decide(at.plus(14))? {
                v |= m;
            }
        }
        Ok(if negative { -(v + 1) } else { v + 1 })
    }

    /// `decode_mcu` and its four progressive kin.
    pub(super) fn decode_mcu_arithmetic(
        &mut self,
        blocks: &mut Blocks,
        idx: &[usize],
    ) -> Result<(), Fatal> {
        if self.restart_interval != 0 {
            if self.restarts_to_go == 0 {
                self.read_restart_marker()?;
                self.begin();
            }
            self.restarts_to_go -= 1;
        }
        if self.progressive && self.ss == 0 && self.ah != 0 {
            for &slot in &idx[..self.blocks_in_mcu] {
                if self.decide(At::Fixed)? {
                    blocks[slot][0] |= 1 << self.al;
                }
            }
            return Ok(());
        }
        if self.arithmetic.ct == -1 {
            return Ok(());
        }
        for (blkn, &slot) in idx.iter().enumerate().take(self.blocks_in_mcu) {
            let ci = self.mcu_membership[blkn];
            let c = &self.comps[self.cur_comp[ci]];
            let (dc, ac) = (c.dc_tbl_no as usize, c.ac_tbl_no as usize);
            let block = &mut blocks[slot];
            let mut read = Ok(());
            if self.has_dc() {
                read = self.first_coefficient(block, ci, dc)?;
            }
            if read.is_ok() && self.has_ac() {
                read = if self.ah == 0 || !self.progressive {
                    self.coefficients(block, ac)?
                } else {
                    self.refine(block, ac)?
                };
            }
            if read.is_err() {
                self.warn(JWRN_ARITH_BAD_CODE, &[]);
                self.arithmetic.ct = -1;
                return Ok(());
            }
        }
        Ok(())
    }

    fn first_coefficient(
        &mut self,
        block: &mut [i16; DCTSIZE2],
        ci: usize,
        table: usize,
    ) -> Result<Result<(), Overflow>, Fatal> {
        let at = At::Dc(table, self.arithmetic.dc_context[ci]);
        if self.decide(at)? {
            let negative = self.decide(at.plus(1))?;
            let mut at = at.plus(2 + usize::from(negative));
            let mut m = i32::from(self.decide(at)?);
            if m != 0 {
                let Some(found) = self.size(m, At::Dc(table, 20))? else {
                    return Ok(Err(Overflow));
                };
                (m, at) = found;
            }
            let a = &mut self.arithmetic;
            let kind = if m < (1 << a.dc_low[table]) >> 1 {
                0
            } else if m > (1 << a.dc_high[table]) >> 1 {
                12
            } else {
                4
            };
            let turned = if kind > 0 && negative { 4 } else { 0 };
            a.dc_context[ci] = kind + turned;
            let v = self.value(m, at, negative)?;
            self.last_dc_val[ci] = self.last_dc_val[ci].wrapping_add(v);
        } else {
            self.arithmetic.dc_context[ci] = 0;
        }
        let shift = if self.progressive { self.al as u32 } else { 0 };
        block[0] = self.last_dc_val[ci].wrapping_shl(shift) as i16;
        Ok(Ok(()))
    }

    fn coefficients(
        &mut self,
        block: &mut [i16; DCTSIZE2],
        table: usize,
    ) -> Result<Result<(), Overflow>, Fatal> {
        let (first, last, shift) = if self.progressive {
            (self.ss as usize, self.se as usize, self.al as u32)
        } else {
            (1, 63, 0)
        };
        let mut k = first - 1;
        while k < last {
            let mut at = At::Ac(table, 3 * k);
            if self.decide(at)? {
                break;
            }
            loop {
                k += 1;
                if self.decide(at.plus(1))? {
                    break;
                }
                at = at.plus(3);
                if k >= last {
                    return Ok(Err(Overflow));
                }
            }
            let negative = self.decide(At::Fixed)?;
            at = at.plus(2);
            let mut m = i32::from(self.decide(at)?);
            if m != 0 && self.decide(at)? {
                let low = k <= usize::from(self.arithmetic.ac_k[table]);
                let from = At::Ac(table, if low { 189 } else { 217 });
                let Some(found) = self.size(m << 1, from)? else {
                    return Ok(Err(Overflow));
                };
                (m, at) = found;
            }
            let v = self.value(m, at, negative)?;
            block[NATURAL_ORDER[k]] = v.wrapping_shl(shift) as i16;
        }
        Ok(Ok(()))
    }

    fn refine(
        &mut self,
        block: &mut [i16; DCTSIZE2],
        table: usize,
    ) -> Result<Result<(), Overflow>, Fatal> {
        let last = self.se as usize;
        let plus = 1i16 << self.al;
        // The last coefficient the scans before gave.
        let known = (1..=last)
            .rev()
            .find(|k| block[NATURAL_ORDER[*k]] != 0)
            .unwrap_or(0);
        let mut k = self.ss as usize - 1;
        while k < last {
            let mut at = At::Ac(table, 3 * k);
            if k >= known && self.decide(at)? {
                break;
            }
            loop {
                k += 1;
                let v = &mut block[NATURAL_ORDER[k]];
                if *v != 0 {
                    if self.decide(at.plus(2))? {
                        *v = v.wrapping_add(if *v < 0 { -plus } else { plus });
                    }
                    break;
                }
                if self.decide(at.plus(1))? {
                    *v = if self.decide(At::Fixed)? { -plus } else { plus };
                    break;
                }
                at = at.plus(3);
                if k >= last {
                    return Ok(Err(Overflow));
                }
            }
        }
        Ok(Ok(()))
    }
}
