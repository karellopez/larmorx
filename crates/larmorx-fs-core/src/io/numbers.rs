// SPDX-License-Identifier: Apache-2.0
//! The readers of one big-endian number on C streams (§2) and znz files (§3), and the writers
//! (§4). At the end of the file the bytes the file gave are the number's first bytes: `fread3`'s
//! and `znzread3`'s missing bytes are 0; an `Ex` reader's variable keeps its own bytes where the
//! file ended, in memory order (its little-endian bytes overwritten from the first by the file's,
//! then all reversed: kept, rule C); every other reader's missing bytes are memory contents in
//! FreeSurfer, 0 here in both modes with FS-49 (`freadInt`, `freadDouble`) or FS-167 noted.
//! FS-176: the 64-bit numbers exact by default, rounded to 53 bits with `reproduce`.

use larmorx_core::defects::{Defect, FS_49, FS_167, FS_176, Notices};

use super::cstream::CFile;
use super::slots::{Filled, Kind, Slots};
use super::znz::ZnzFile;
use crate::process::{Process, codes};

/// FreeSurfer's byte reversal of a 64-bit integer through a double (FS-176): rounded to 53
/// significant bits (to nearest, ties to even), 2^63 becoming -2^63.
pub fn round53(v: i64) -> i64 {
    let d = v as f64;
    if d >= 9_223_372_036_854_775_808.0 {
        i64::MIN
    } else {
        d as i64
    }
}

/// Where a number is read from.
enum From<'a> {
    C(&'a mut CFile),
    Znz(&'a mut ZnzFile),
}

impl Process {
    /// Reads `buf.len()` bytes as one member: (the count, the bytes copied into `buf`).
    fn take_number(&mut self, fp: From<'_>, buf: &mut [u8]) -> (i32, usize) {
        let n = buf.len();
        match fp {
            From::C(f) => {
                let (got, e) = f.read_bytes(buf);
                if let Some(e) = e {
                    self.errno = e;
                }
                (i32::from(got == n), got)
            }
            From::Znz(z) => {
                let (count, copied, e) = z.read_copied(buf, n, 1);
                if let Some(e) = e {
                    self.errno = e;
                }
                (count, copied)
            }
        }
    }

    /// A number of `N` bytes whose missing bytes are 0 (memory contents in FreeSurfer: `defect`
    /// noted when the file ended before them): the bytes and the count.
    fn number<const N: usize>(
        &mut self,
        fp: From<'_>,
        name: &str,
        defect: Option<&'static larmorx_core::defects::Defect>,
    ) -> ([u8; N], i32) {
        let mut b = [0u8; N];
        let (count, got) = self.take_number(fp, &mut b);
        if got < N
            && let Some(d) = defect
        {
            self.note(
                d,
                format!(
                    "{name}: the file ended {got} bytes into the number's {N}: its missing bytes read as 0 (FreeSurfer's are memory contents)"
                ),
            );
        }
        (b, count)
    }

    /// An `Ex` reader's variable: its little-endian bytes overwritten from the first by the
    /// file's, then reversed (§2); the count.
    fn number_ex<const N: usize>(&mut self, fp: From<'_>, var: [u8; N]) -> ([u8; N], i32) {
        let mut b = var;
        let (count, _) = self.take_number(fp, &mut b);
        b.reverse();
        (b, count)
    }

    /// FS-176 on a 64-bit number read: exact by default, rounded with `reproduce`.
    fn long_read(&mut self, v: i64, name: &str) -> i64 {
        let r = round53(v);
        if r == v {
            return v;
        }
        if self.mode().reproduce() {
            self.note(
                &FS_176,
                format!(
                    "{name}: {v} read rounded to {r} (FreeSurfer's byte reversal through a double)"
                ),
            );
            r
        } else {
            self.note(
                &FS_176,
                format!("{name}: {v} read exactly (FreeSurfer rounds it to {r} through a double)"),
            );
            v
        }
    }

    /// FS-176 on a 64-bit number written: its bytes in the file (big-endian by default; with
    /// `reproduce` those of the rounded byte-reversed number).
    fn long_bytes(&mut self, v: i64, name: &str) -> [u8; 8] {
        let exact = v.to_be_bytes();
        let rounded = round53(v.swap_bytes()).to_le_bytes();
        if rounded == exact {
            return exact;
        }
        if self.mode().reproduce() {
            self.note(
                &FS_176,
                format!("{name}: {v} written as FreeSurfer's rounded byte-reversed number"),
            );
            rounded
        } else {
            self.note(
                &FS_176,
                format!("{name}: {v} written exactly (FreeSurfer writes its rounded byte-reversed number)"),
            );
            exact
        }
    }

    /// A reader's error (§2's message column).
    fn read_failed(&mut self, message: &str) {
        self.error_printf(codes::BAD_FILE, message.as_bytes());
    }

    // ---- §2: C streams ------------------------------------------------------------------------

    /// `fread1(&v, fp)`: one unsigned byte; the count.
    pub fn fread1(&mut self, v: &mut i32, fp: &mut CFile) -> i32 {
        let (b, n) = self.number::<1>(From::C(fp), "fread1", Some(&FS_167));
        *v = i32::from(b[0]);
        n
    }

    /// `fread2(&v, fp)`: a signed 16-bit number, widened with its sign; the count.
    pub fn fread2(&mut self, v: &mut i32, fp: &mut CFile) -> i32 {
        let (b, n) = self.number::<2>(From::C(fp), "fread2", Some(&FS_167));
        *v = i32::from(i16::from_be_bytes(b));
        n
    }

    /// `fread3(&v, fp)`: an unsigned 24-bit number (missing bytes 0, defined); the count.
    pub fn fread3(&mut self, v: &mut i32, fp: &mut CFile) -> i32 {
        let (b, n) = self.number::<3>(From::C(fp), "fread3", None);
        *v = i32::from_be_bytes([0, b[0], b[1], b[2]]);
        n
    }

    /// `fread4(&f, fp)`: a float, its bits kept; the count.
    pub fn fread4(&mut self, f: &mut f32, fp: &mut CFile) -> i32 {
        let (b, n) = self.number::<4>(From::C(fp), "fread4", Some(&FS_167));
        *f = f32::from_bits(u32::from_be_bytes(b));
        n
    }

    /// `freadInt(fp)`: a signed 32-bit number (no message, ever; FS-49 at the end).
    pub fn fread_int(&mut self, fp: &mut CFile) -> i32 {
        let (b, _) = self.number::<4>(From::C(fp), "freadInt", Some(&FS_49));
        i32::from_be_bytes(b)
    }

    /// `freadLong(fp)`: a signed 64-bit number (FS-176); `freadLong: fread failed` when the file
    /// does not hold it.
    pub fn fread_long(&mut self, fp: &mut CFile) -> i64 {
        let (b, n) = self.number::<8>(From::C(fp), "freadLong", Some(&FS_167));
        if n != 1 {
            self.read_failed("freadLong: fread failed");
        }
        self.long_read(i64::from_be_bytes(b), "freadLong")
    }

    /// `freadDouble(fp)`: a double, its bits kept; `freadDouble: fread failed` (FS-49).
    pub fn fread_double(&mut self, fp: &mut CFile) -> f64 {
        let (b, n) = self.number::<8>(From::C(fp), "freadDouble", Some(&FS_49));
        if n != 1 {
            self.read_failed("freadDouble: fread failed");
        }
        f64::from_bits(u64::from_be_bytes(b))
    }

    /// `freadFloat(fp)`: a float, its bits kept; `freadFloat: fread failed`.
    pub fn fread_float(&mut self, fp: &mut CFile) -> f32 {
        let (b, n) = self.number::<4>(From::C(fp), "freadFloat", Some(&FS_167));
        if n != 1 {
            self.read_failed("freadFloat: fread failed");
        }
        f32::from_bits(u32::from_be_bytes(b))
    }

    /// `getf(fp)`: a float, its bits kept; `getf: fread failed`.
    pub fn getf(&mut self, fp: &mut CFile) -> f32 {
        let (b, n) = self.number::<4>(From::C(fp), "getf", Some(&FS_167));
        if n != 1 {
            self.read_failed("getf: fread failed");
        }
        f32::from_bits(u32::from_be_bytes(b))
    }

    /// `freadShort(fp)`: a signed 16-bit number; `freadShort: fread failed`.
    pub fn fread_short(&mut self, fp: &mut CFile) -> i16 {
        let (b, n) = self.number::<2>(From::C(fp), "freadShort", Some(&FS_167));
        if n != 1 {
            self.read_failed("freadShort: fread failed");
        }
        i16::from_be_bytes(b)
    }

    /// `freadIntEx(&i, fp)`: into the caller's `i` (§2's rule at the end); the count.
    pub fn fread_int_ex(&mut self, i: &mut i32, fp: &mut CFile) -> i32 {
        let (b, n) = self.number_ex(From::C(fp), i.to_le_bytes());
        *i = i32::from_le_bytes(b);
        n
    }

    /// `freadFloatEx(&f, fp)`: as [`Process::fread_int_ex`], bits kept.
    pub fn fread_float_ex(&mut self, f: &mut f32, fp: &mut CFile) -> i32 {
        let (b, n) = self.number_ex(From::C(fp), f.to_bits().to_le_bytes());
        *f = f32::from_bits(u32::from_le_bytes(b));
        n
    }

    /// `freadDoubleEx(&d, fp)`: as [`Process::fread_int_ex`], bits kept.
    pub fn fread_double_ex(&mut self, d: &mut f64, fp: &mut CFile) -> i32 {
        let (b, n) = self.number_ex(From::C(fp), d.to_bits().to_le_bytes());
        *d = f64::from_bits(u64::from_le_bytes(b));
        n
    }

    /// `freadShortEx(&s, fp)`: as [`Process::fread_int_ex`].
    pub fn fread_short_ex(&mut self, s: &mut i16, fp: &mut CFile) -> i32 {
        let (b, n) = self.number_ex(From::C(fp), s.to_le_bytes());
        *s = i16::from_le_bytes(b);
        n
    }

    // ---- §3: znz files ------------------------------------------------------------------------

    /// The messages of `znzreadShort`, `znzreadInt`, `znzreadLong` and `znzreadDouble`: only
    /// when the count is not 1, the file is not at its end and `Gdiag_no >= 0`.
    fn znz_failed(&mut self, count: i32, fp: &ZnzFile, message: &str) {
        if count != 1 && !fp.eof() && self.gdiag_no >= 0 {
            self.read_failed(message);
        }
    }

    /// `znzread1(&v, fp)`: one unsigned byte; the count.
    pub fn znzread1(&mut self, v: &mut i32, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number::<1>(From::Znz(fp), "znzread1", Some(&FS_167));
        *v = i32::from(b[0]);
        n
    }

    /// `znzread2(&v, fp)`: as [`Process::fread2`]; the count (§1's for zlib's error).
    pub fn znzread2(&mut self, v: &mut i32, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number::<2>(From::Znz(fp), "znzread2", Some(&FS_167));
        *v = i32::from(i16::from_be_bytes(b));
        n
    }

    /// `znzread3(&v, fp)`: as [`Process::fread3`] (missing bytes 0); the count.
    pub fn znzread3(&mut self, v: &mut i32, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number::<3>(From::Znz(fp), "znzread3", None);
        *v = i32::from_be_bytes([0, b[0], b[1], b[2]]);
        n
    }

    /// `znzread4(&f, fp)`: as [`Process::fread4`]; the count.
    pub fn znzread4(&mut self, f: &mut f32, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number::<4>(From::Znz(fp), "znzread4", Some(&FS_167));
        *f = f32::from_bits(u32::from_be_bytes(b));
        n
    }

    /// `znzreadShort(fp)`: a signed 16-bit number; `znzreadShort: znzread failed`.
    pub fn znzread_short(&mut self, fp: &mut ZnzFile) -> i16 {
        let (b, n) = self.number::<2>(From::Znz(&mut *fp), "znzreadShort", Some(&FS_167));
        self.znz_failed(n, fp, "znzreadShort: znzread failed");
        i16::from_be_bytes(b)
    }

    /// `znzreadInt(fp)`: a signed 32-bit number; `znzreadInt: znzread failed`.
    pub fn znzread_int(&mut self, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number::<4>(From::Znz(&mut *fp), "znzreadInt", Some(&FS_167));
        self.znz_failed(n, fp, "znzreadInt: znzread failed");
        i32::from_be_bytes(b)
    }

    /// `znzreadLong(fp)`: a signed 64-bit number (FS-176); `znzreadLong: znzread failed`.
    pub fn znzread_long(&mut self, fp: &mut ZnzFile) -> i64 {
        let (b, n) = self.number::<8>(From::Znz(&mut *fp), "znzreadLong", Some(&FS_167));
        self.znz_failed(n, fp, "znzreadLong: znzread failed");
        self.long_read(i64::from_be_bytes(b), "znzreadLong")
    }

    /// `znzreadDouble(fp)`: a double, its bits kept; `znzreadDouble: znzread failed`.
    pub fn znzread_double(&mut self, fp: &mut ZnzFile) -> f64 {
        let (b, n) = self.number::<8>(From::Znz(&mut *fp), "znzreadDouble", Some(&FS_167));
        self.znz_failed(n, fp, "znzreadDouble: znzread failed");
        f64::from_bits(u64::from_be_bytes(b))
    }

    /// `znzreadFloat(fp)`: a float, its bits kept; `freadFloat: fread failed` whenever the read
    /// fails (at the end of the file too).
    pub fn znzread_float(&mut self, fp: &mut ZnzFile) -> f32 {
        let (b, n) = self.number::<4>(From::Znz(fp), "znzreadFloat", Some(&FS_167));
        if n != 1 {
            self.read_failed("freadFloat: fread failed");
        }
        f32::from_bits(u32::from_be_bytes(b))
    }

    /// `znzreadIntEx(&i, fp)`: as [`Process::fread_int_ex`]; the count.
    pub fn znzread_int_ex(&mut self, i: &mut i32, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number_ex(From::Znz(fp), i.to_le_bytes());
        *i = i32::from_le_bytes(b);
        n
    }

    /// `znzreadFloatEx(&f, fp)`: as [`Process::fread_float_ex`]; the count.
    pub fn znzread_float_ex(&mut self, f: &mut f32, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number_ex(From::Znz(fp), f.to_bits().to_le_bytes());
        *f = f32::from_bits(u32::from_le_bytes(b));
        n
    }

    /// `znzreadDoubleEx(&d, fp)`: as [`Process::fread_double_ex`]; the count.
    pub fn znzread_double_ex(&mut self, d: &mut f64, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number_ex(From::Znz(fp), d.to_bits().to_le_bytes());
        *d = f64::from_bits(u64::from_le_bytes(b));
        n
    }

    /// `znzreadShortEx(&s, fp)`: as [`Process::fread_short_ex`]; the count.
    pub fn znzread_short_ex(&mut self, s: &mut i16, fp: &mut ZnzFile) -> i32 {
        let (b, n) = self.number_ex(From::Znz(fp), s.to_le_bytes());
        *s = i16::from_le_bytes(b);
        n
    }

    // ---- part 2: the readers with §17.1's memory -------------------------------------------------

    /// A number of `kind` read into `s` (§17.1): its bytes and the count; where the file cut it,
    /// `defect` noted (`as in FreeSurfer` when every missing byte is FreeSurfer's).
    fn slot_number<const N: usize>(
        &mut self,
        fp: From<'_>,
        kind: Kind,
        s: &mut Slots,
        name: &str,
        defect: &'static Defect,
    ) -> ([u8; N], i32) {
        let mut b = [0u8; N];
        let (count, got) = self.take_number(fp, &mut b);
        let reproduce = self.mode().reproduce();
        if let Some(filled) = s.complete(kind, &mut b, got, reproduce) {
            self.note_cut(defect, name, got, N, filled);
        }
        (b, count)
    }

    /// A tag's number of a znz file: `None` at the end of the file, whatever bytes were left of it (the
    /// number is not used then, so no defect shows).
    pub(crate) fn znz_tag_number(&mut self, fp: &mut ZnzFile, s: &mut Slots) -> Option<i32> {
        let mut b = [0u8; 4];
        let (n, got) = self.take_number(From::Znz(&mut *fp), &mut b);
        let filled = s.complete(Kind::Int, &mut b, got, self.mode().reproduce());
        self.znz_failed(n, fp, "znzreadInt: znzread failed");
        if fp.eof() {
            return None;
        }
        if let Some(filled) = filled {
            self.note_cut(&FS_167, "znzreadInt", got, 4, filled);
        }
        Some(i32::from_be_bytes(b))
    }

    /// A tag's number of a C stream, as [`Process::znz_tag_number`].
    pub(crate) fn tag_number(&mut self, fp: &mut CFile, s: &mut Slots) -> Option<i32> {
        let mut b = [0u8; 4];
        let (_, got) = self.take_number(From::C(&mut *fp), &mut b);
        let filled = s.complete(Kind::Int, &mut b, got, self.mode().reproduce());
        if fp.feof() {
            return None;
        }
        if let Some(filled) = filled {
            self.note_cut(&FS_49, "freadInt", got, 4, filled);
        }
        Some(i32::from_be_bytes(b))
    }

    /// The notice of a number the file cut (§17.1): once one number took memory contents, the
    /// notice says memory contents.
    pub(crate) fn note_cut(
        &mut self,
        defect: &'static Defect,
        name: &str,
        got: usize,
        n: usize,
        filled: Filled,
    ) {
        let head = format!("{name}: the file ended {got} bytes into the number's {n}");
        match (filled, self.mode().reproduce()) {
            (Filled::Known, true) => self.note(
                defect,
                format!("{head}: its missing bytes are the earlier number's, as in FreeSurfer"),
            ),
            (Filled::Known, false) => self.note(
                defect,
                format!(
                    "{head}: its missing bytes read as 0 (FreeSurfer's are the earlier number's)"
                ),
            ),
            (Filled::Memory, _) => self.note_over(
                defect,
                format!("{head}: its missing bytes read as 0 (FreeSurfer's are memory contents)"),
            ),
        }
    }

    /// Notes `defect` with `detail`, replacing an earlier notice of it in its place.
    pub(crate) fn note_over(&mut self, defect: &'static Defect, detail: String) {
        if !self.notices.contains(defect) {
            self.note(defect, detail);
            return;
        }
        let mode = self.mode();
        let old = std::mem::replace(&mut self.notices, Notices::new(mode));
        for mut n in old.into_vec() {
            if n.defect.id == defect.id {
                n.detail = detail.clone();
            }
            self.notices.extend([n]);
        }
    }

    /// `freadInt` with §17.1's memory (no message, ever).
    pub fn fread_int_in(&mut self, fp: &mut CFile, s: &mut Slots, d: &'static Defect) -> i32 {
        let (b, _) = self.slot_number::<4>(From::C(fp), Kind::Int, s, "freadInt", d);
        i32::from_be_bytes(b)
    }

    /// `freadLong` with §17.1's memory: `freadLong: fread failed` when the file does not hold it
    /// (FS-176).
    pub fn fread_long_in(&mut self, fp: &mut CFile, s: &mut Slots, d: &'static Defect) -> i64 {
        let (b, n) = self.slot_number::<8>(From::C(fp), Kind::Long, s, "freadLong", d);
        if n != 1 {
            self.read_failed("freadLong: fread failed");
        }
        self.long_read(i64::from_be_bytes(b), "freadLong")
    }

    /// `znzreadInt` with §17.1's memory (§3's message rule).
    pub fn znzread_int_in(&mut self, fp: &mut ZnzFile, s: &mut Slots, d: &'static Defect) -> i32 {
        let (b, n) = self.slot_number::<4>(From::Znz(&mut *fp), Kind::Int, s, "znzreadInt", d);
        self.znz_failed(n, fp, "znzreadInt: znzread failed");
        i32::from_be_bytes(b)
    }

    /// `znzreadLong` with §17.1's memory (§3's message rule, FS-176).
    pub fn znzread_long_in(&mut self, fp: &mut ZnzFile, s: &mut Slots, d: &'static Defect) -> i64 {
        let (b, n) = self.slot_number::<8>(From::Znz(&mut *fp), Kind::Long, s, "znzreadLong", d);
        self.znz_failed(n, fp, "znzreadLong: znzread failed");
        self.long_read(i64::from_be_bytes(b), "znzreadLong")
    }

    /// `znzreadDouble` with §17.1's memory (§3's message rule).
    pub fn znzread_double_in(
        &mut self,
        fp: &mut ZnzFile,
        s: &mut Slots,
        d: &'static Defect,
    ) -> f64 {
        let (b, n) =
            self.slot_number::<8>(From::Znz(&mut *fp), Kind::Double, s, "znzreadDouble", d);
        self.znz_failed(n, fp, "znzreadDouble: znzread failed");
        f64::from_bits(u64::from_be_bytes(b))
    }

    /// `znzreadFloat` with §17.1's memory: `freadFloat: fread failed` whenever the read fails.
    pub fn znzread_float_in(&mut self, fp: &mut ZnzFile, s: &mut Slots, d: &'static Defect) -> f32 {
        let (b, n) = self.slot_number::<4>(From::Znz(fp), Kind::Float, s, "znzreadFloat", d);
        if n != 1 {
            self.read_failed("freadFloat: fread failed");
        }
        f32::from_bits(u32::from_be_bytes(b))
    }

    // ---- §4: the writers ----------------------------------------------------------------------

    fn cput(&mut self, fp: &mut CFile, b: &[u8]) -> i32 {
        let (n, e) = fp.fwrite(b, b.len(), 1);
        if let Some(e) = e {
            self.errno = e;
        }
        n as i32
    }

    fn zput(&mut self, fp: &mut ZnzFile, b: &[u8]) -> i32 {
        let (n, e) = fp.write(b, b.len(), 1);
        if let Some(e) = e {
            self.errno = e;
        }
        n
    }

    /// `fwrite1(v, fp)`: the low 8 bits of `v`; the count.
    pub fn fwrite1(&mut self, v: i32, fp: &mut CFile) -> i32 {
        self.cput(fp, &[v as u8])
    }

    /// `fwrite2(v, fp)`: `v` clamped to [-32767, 32767], 2 bytes; the count.
    pub fn fwrite2(&mut self, v: i32, fp: &mut CFile) -> i32 {
        self.cput(fp, &(v.clamp(-32767, 32767) as i16).to_be_bytes())
    }

    /// `fwrite3(v, fp)`: the low 24 bits of `v` (the format's limit, kept: rule C); the count.
    pub fn fwrite3(&mut self, v: i32, fp: &mut CFile) -> i32 {
        let b = v.to_be_bytes();
        self.cput(fp, &b[1..])
    }

    /// `fwrite4(v, fp)` and `fwriteInt(v, fp)`: 4 bytes; the count.
    pub fn fwrite4(&mut self, v: i32, fp: &mut CFile) -> i32 {
        self.cput(fp, &v.to_be_bytes())
    }

    /// `fwriteInt(v, fp)`: 4 bytes; the count.
    pub fn fwrite_int(&mut self, v: i32, fp: &mut CFile) -> i32 {
        self.cput(fp, &v.to_be_bytes())
    }

    /// `fwriteLong(v, fp)`: 8 bytes (FS-176); the count.
    pub fn fwrite_long(&mut self, v: i64, fp: &mut CFile) -> i32 {
        let b = self.long_bytes(v, "fwriteLong");
        self.cput(fp, &b)
    }

    /// `fwriteFloat(f, fp)` (and `putf`): 4 bytes, bits kept; the count.
    pub fn fwrite_float(&mut self, f: f32, fp: &mut CFile) -> i32 {
        self.cput(fp, &f.to_bits().to_be_bytes())
    }

    /// `putf(f, fp)`: as [`Process::fwrite_float`].
    pub fn putf(&mut self, f: f32, fp: &mut CFile) -> i32 {
        self.fwrite_float(f, fp)
    }

    /// `fwriteShort(s, fp)`: 2 bytes; the count.
    pub fn fwrite_short(&mut self, s: i16, fp: &mut CFile) -> i32 {
        self.cput(fp, &s.to_be_bytes())
    }

    /// `fwriteDouble(d, fp)`: 8 bytes, bits kept; the count.
    pub fn fwrite_double(&mut self, d: f64, fp: &mut CFile) -> i32 {
        self.cput(fp, &d.to_bits().to_be_bytes())
    }

    /// `znzwrite1(v, fp)`: as [`Process::fwrite1`]; the count (§1).
    pub fn znzwrite1(&mut self, v: i32, fp: &mut ZnzFile) -> i32 {
        self.zput(fp, &[v as u8])
    }

    /// `znzwrite2(v, fp)`: as [`Process::fwrite2`] (clamped).
    pub fn znzwrite2(&mut self, v: i32, fp: &mut ZnzFile) -> i32 {
        self.zput(fp, &(v.clamp(-32767, 32767) as i16).to_be_bytes())
    }

    /// `znzwrite3(v, fp)`: as [`Process::fwrite3`] (low 24 bits).
    pub fn znzwrite3(&mut self, v: i32, fp: &mut ZnzFile) -> i32 {
        let b = v.to_be_bytes();
        self.zput(fp, &b[1..])
    }

    /// `znzwrite4(v, fp)`: as [`Process::fwrite4`].
    pub fn znzwrite4(&mut self, v: i32, fp: &mut ZnzFile) -> i32 {
        self.zput(fp, &v.to_be_bytes())
    }

    /// `znzwriteShort(s, fp)`: 2 bytes.
    pub fn znzwrite_short(&mut self, s: i16, fp: &mut ZnzFile) -> i32 {
        self.zput(fp, &s.to_be_bytes())
    }

    /// `znzwriteUShort(s, fp)`: 2 bytes.
    pub fn znzwrite_ushort(&mut self, s: u16, fp: &mut ZnzFile) -> i32 {
        self.zput(fp, &s.to_be_bytes())
    }

    /// `znzwriteInt(v, fp)`: 4 bytes.
    pub fn znzwrite_int(&mut self, v: i32, fp: &mut ZnzFile) -> i32 {
        self.zput(fp, &v.to_be_bytes())
    }

    /// `znzwriteLong(v, fp)`: 8 bytes (FS-176).
    pub fn znzwrite_long(&mut self, v: i64, fp: &mut ZnzFile) -> i32 {
        let b = self.long_bytes(v, "znzwriteLong");
        self.zput(fp, &b)
    }

    /// `znzwriteFloat(f, fp)`: 4 bytes, bits kept.
    pub fn znzwrite_float(&mut self, f: f32, fp: &mut ZnzFile) -> i32 {
        self.zput(fp, &f.to_bits().to_be_bytes())
    }

    /// `znzwriteDouble(d, fp)`: 8 bytes, bits kept.
    pub fn znzwrite_double(&mut self, d: f64, fp: &mut ZnzFile) -> i32 {
        self.zput(fp, &d.to_bits().to_be_bytes())
    }
}
