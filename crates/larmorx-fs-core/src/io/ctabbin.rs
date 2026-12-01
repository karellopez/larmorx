// SPDX-License-Identifier: Apache-2.0
//! The binary colour tables (§13): the writers (`CTABwriteIntoBinary`, `znzCTABwriteIntoBinary`)
//! and readers (`CTABreadFromBinary`, `znzCTABreadFromBinary`) of both versions, with §17.1's
//! memory for the numbers the file cuts (FS-192) and the defects FS-187 to FS-192 and FS-194.

use larmorx_core::defects::{FS_187, FS_188, FS_189, FS_190, FS_191, FS_192, FS_194};

use super::cstream::CFile;
use super::slots::Slots;
use super::znz::ZnzFile;
use crate::mri::ctab::{ColorTable, ColorTableEntry};
use crate::mri::geom::{DIAG_INFO, DIAG_SHOW};
use crate::process::{Process, codes};

/// A stream a table is written to or read from.
pub enum Stream<'a> {
    C(&'a mut CFile),
    Znz(&'a mut ZnzFile),
}

impl Stream<'_> {
    fn is_c(&self) -> bool {
        matches!(self, Stream::C(_))
    }

    /// The reading met the end of the file (§1).
    fn at_end(&self) -> bool {
        match self {
            Stream::C(f) => f.feof(),
            Stream::Znz(z) => z.eof(),
        }
    }
}

/// `(float)i / 255.0` stored as a float.
fn c255(i: i32) -> f32 {
    (f64::from(i as f32) / 255.0) as f32
}

/// A C string's bytes (to its NUL).
fn cstr(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]
}

/// What a reader keeps of a name it read: its bytes to their first NUL, at most 1,023.
fn kept(b: &[u8]) -> Vec<u8> {
    let c = cstr(b);
    c[..c.len().min(1023)].to_vec()
}

/// One name read: the bytes the file gave, and whether the length's bytes were all there.
struct NameRead {
    bytes: Vec<u8>,
    whole: bool,
}

impl Process {
    // ---- writing -------------------------------------------------------------------------------

    fn ct_int(&mut self, w: &mut Stream<'_>, v: i32) {
        match w {
            Stream::C(f) => {
                self.fwrite_int(v, f);
            }
            Stream::Znz(z) => {
                self.znzwrite_int(v, z);
            }
        }
    }

    fn ct_bytes(&mut self, w: &mut Stream<'_>, b: &[u8]) {
        let e = match w {
            Stream::C(f) => f.fwrite(b, 1, b.len()).1,
            Stream::Znz(z) => z.write(b, 1, b.len()).1,
        };
        if let Some(e) = e {
            self.errno = e;
        }
    }

    /// A name with its length: the C string's length + 1, the name and its NUL.
    fn ct_name(&mut self, w: &mut Stream<'_>, name: &[u8]) {
        let n = cstr(name);
        self.ct_int(w, n.len() as i32 + 1);
        let mut b = n.to_vec();
        b.push(0);
        self.ct_bytes(w, &b);
    }

    /// `CTABwriteIntoBinary(ct, fp)` and `znzCTABwriteIntoBinary(ct, fp)`: version 1 (the count,
    /// the file name, each non-empty entry's name and `r, g, b, 255 - a`) or 2 (-2, the count,
    /// the file name, the number stored, each non-empty entry with its structure number);
    /// `ERROR_BADPARM` (-4) before anything is written for a missing table or stream or another
    /// version; 0.
    pub fn ctab_write_into_binary(
        &mut self,
        ct: Option<&ColorTable>,
        w: Option<Stream<'_>>,
    ) -> i32 {
        let Some(ct) = ct else {
            self.error_printf(codes::BAD_PARM, b"CTABwriteIntoBinary: ct was NULL");
            return codes::BAD_PARM;
        };
        let Some(mut w) = w else {
            self.error_printf(codes::BAD_PARM, b"CTABwriteIntoBinary: fp was NULL");
            return codes::BAD_PARM;
        };
        let n = ct.entries.len() as i32;
        match ct.version {
            1 => {
                if ct.entries.iter().any(Option::is_none) {
                    self.note(
                        &FS_194,
                        "a first-version table's count includes its empty places, which are not stored (kept)",
                    );
                }
                self.ct_int(&mut w, n);
                self.ct_name(&mut w, &ct.fname);
                for e in ct.entries.iter().flatten() {
                    self.ct_entry_body(&mut w, e);
                }
            }
            2 => {
                self.ct_int(&mut w, -2);
                self.ct_int(&mut w, n);
                self.ct_name(&mut w, &ct.fname);
                let k = ct.entries.iter().flatten().count() as i32;
                self.ct_int(&mut w, k);
                if w.is_c() && self.gdiag & DIAG_SHOW != 0 {
                    self.put_out(
                        format!("[DEBUG] CTABwriteIntoBinaryV2(): ct->entries={n}, to_write={k}\n")
                            .as_bytes(),
                    );
                }
                for (i, e) in ct.entries.iter().enumerate() {
                    if let Some(e) = e {
                        self.ct_int(&mut w, i as i32);
                        self.ct_entry_body(&mut w, e);
                    }
                }
            }
            _ => {
                self.error_printf(codes::BAD_PARM, b"CTABwriteIntoBinary: unknown version");
                return codes::BAD_PARM;
            }
        }
        0
    }

    fn ct_entry_body(&mut self, w: &mut Stream<'_>, e: &ColorTableEntry) {
        self.ct_name(w, &e.name);
        self.ct_int(w, e.rgbai[0]);
        self.ct_int(w, e.rgbai[1]);
        self.ct_int(w, e.rgbai[2]);
        self.ct_int(w, 255i32.wrapping_sub(e.rgbai[3]));
    }

    // ---- reading -------------------------------------------------------------------------------

    /// One 32-bit number of a table (§17.1's memory, FS-192 where the file cuts it).
    fn ct_read_int(&mut self, r: &mut Stream<'_>, s: &mut Slots) -> i32 {
        match r {
            Stream::C(f) => self.fread_int_in(f, s, &FS_192),
            Stream::Znz(z) => self.znzread_int_in(z, s, &FS_192),
        }
    }

    /// Up to `want` bytes of a name (in pieces: never the whole length held when the file holds
    /// less), the rest of `len - want` read and dropped when `skip`.
    fn ct_read_bytes(&mut self, r: &mut Stream<'_>, want: u64) -> NameRead {
        let mut bytes = Vec::new();
        let mut rest = want;
        let mut piece = vec![0u8; (want as usize).clamp(1, 1 << 16)];
        while rest > 0 {
            let k = (rest as usize).min(piece.len());
            let got = match r {
                Stream::C(f) => {
                    let (got, e) = f.read_bytes(&mut piece[..k]);
                    if let Some(e) = e {
                        self.errno = e;
                    }
                    got
                }
                Stream::Znz(z) => {
                    let (_, got, e) = z.read_copied(&mut piece[..k], 1, k);
                    if let Some(e) = e {
                        self.errno = e;
                    }
                    got
                }
            };
            // the bytes beyond the 1,023 a name keeps are dropped as they come
            if bytes.len() < 4096 {
                let room = 4096 - bytes.len();
                bytes.extend_from_slice(&piece[..got.min(room)]);
            }
            rest -= got as u64;
            if got < k {
                return NameRead {
                    bytes,
                    whole: false,
                };
            }
        }
        NameRead { bytes, whole: true }
    }

    /// `CTABreadFromBinary(fp)` and `znzCTABreadFromBinary(fp)`: the first number decides the
    /// version (positive: version 1's count; -2: version 2); a missing stream, another first
    /// number or one of the errors of §13: the error and no table.
    pub fn ctab_read_from_binary(&mut self, r: Option<Stream<'_>>) -> Option<ColorTable> {
        let Some(mut r) = r else {
            self.error_printf(codes::BAD_PARM, b"CTABreadFromBinary: fp was NULL");
            return None;
        };
        let mut s = Slots::new();
        let v = self.ct_read_int(&mut r, &mut s);
        let ct = if v > 0 {
            self.ct_read_v1(&mut r, v, &mut s)
        } else if v == -2 {
            self.ct_read_v2(&mut r, &mut s)
        } else {
            self.error_printf(codes::BAD_PARM, b"CTABreadFromBinary: unknown version");
            return None;
        };
        let ct = ct?;
        if r.at_end() {
            let k = if ct.version == 1 { 1 } else { 2 };
            if !self.mode().reproduce() {
                self.note(
                    &FS_192,
                    "the colour table the file ends inside refused (FreeSurfer returns it with memory contents)",
                );
                self.error_printf(
                    codes::BAD_FILE,
                    format!("CTABreadFromBinaryV{k}: the file ends inside the colour table")
                        .as_bytes(),
                );
                return None;
            }
        }
        Some(ct)
    }

    /// A name of `len` bytes (§13): its kept bytes. `v`: the version, `entry`: an entry's name
    /// (not the table's file name); a C stream's name the file cannot complete prints `could not
    /// read parameter(s)`.
    fn ct_read_name(&mut self, r: &mut Stream<'_>, len: i32, v: i32, entry: bool) -> Vec<u8> {
        let znz2 = !r.is_c() && v == 2;
        let ulen = len.max(0) as u64;
        if ulen > 1 << 24 {
            // FreeSurfer allocates the whole length first (FS-191's other half)
            self.note(
                &FS_191,
                format!(
                    "a name length of {len} read as the bytes the file holds, without allocating it"
                ),
            );
        }
        let want = if znz2 { ulen.min(1023) } else { ulen };
        let got = self.ct_read_bytes(r, want);
        if znz2 && ulen > 1023 {
            if self.mode().reproduce() {
                self.note(
                    &FS_190,
                    format!("a name of {len} bytes: its bytes after the first 1,023 read as the numbers that follow"),
                );
            } else {
                self.note(
                    &FS_190,
                    format!("a name of {len} bytes: its bytes after the first 1,023 skipped (FreeSurfer reads them as the numbers that follow)"),
                );
                let _ = self.ct_read_bytes(r, ulen - 1023);
            }
        }
        if r.is_c() && !got.whole {
            self.error_printf(
                codes::BAD_FILE,
                format!("CTABreadFromBinaryV{v}: could not read parameter(s)").as_bytes(),
            );
        }
        let has_nul = got.bytes.contains(&0);
        // FS-187: the name's bytes in the file hold no NUL where FreeSurfer's copy runs on
        let runs_on = !has_nul
            && (len == 0 && (r.is_c() || (znz2 && entry))
                || !got.whole && !(znz2 && !entry)
                || entry && !(v == 1 && got.whole && ulen <= 1023) && got.bytes.len() >= 1023);
        if runs_on {
            self.note(
                &FS_187,
                format!("a name of {} bytes without NUL ended after them (FreeSurfer's has memory contents after it)", got.bytes.len()),
            );
        }
        if v == 1 && entry && ulen >= 1024 {
            self.note(
                &FS_188,
                format!("a first-version name length of {len}: nothing written past the name"),
            );
        }
        kept(&got.bytes)
    }

    /// The four colour numbers of an entry (one run of §17.1).
    fn ct_read_colours(
        &mut self,
        r: &mut Stream<'_>,
        s: &mut Slots,
        name: Vec<u8>,
    ) -> ColorTableEntry {
        s.forget();
        let ri = self.ct_read_int(r, s);
        let gi = self.ct_read_int(r, s);
        let bi = self.ct_read_int(r, s);
        let t = self.ct_read_int(r, s);
        let ai = 255i32.wrapping_sub(t);
        ColorTableEntry {
            name,
            rgbai: [ri, gi, bi, ai],
            rgbaf: [c255(ri), c255(gi), c255(bi), c255(ai)],
            tissue_type: 0,
            count: 0,
        }
    }

    /// Version 1 after its count `n`.
    fn ct_read_v1(&mut self, r: &mut Stream<'_>, n: i32, s: &mut Slots) -> Option<ColorTable> {
        if n > 1 << 20 {
            self.note(
                &FS_191,
                format!("a first-version count of {n} refused (FreeSurfer's outcome depends on the machine's memory)"),
            );
            self.error_printf(
                codes::NO_MEMORY,
                format!("CTABreadFromBinaryV1: could not allocate {n} entries").as_bytes(),
            );
            return None;
        }
        s.forget();
        let fl = self.ct_read_int(r, s);
        if fl < 0 {
            self.error_printf(
                codes::BAD_FILE,
                format!("CTABreadFromBinaryV1: file name length was {fl}").as_bytes(),
            );
            return None;
        }
        let fname = self.ct_read_name(r, fl, 1, false);
        let mut entries = Vec::with_capacity(n as usize);
        for i in 0..n {
            s.forget();
            let nl = self.ct_read_int(r, s);
            if nl < 0 {
                self.error_printf(
                    codes::BAD_FILE,
                    format!("CTABreadFromBinaryV1: structure {i} name length was {nl}").as_bytes(),
                );
                return None;
            }
            let name = self.ct_read_name(r, nl, 1, true);
            entries.push(Some(self.ct_read_colours(r, s, name)));
        }
        if n > 65_536 && r.at_end() {
            self.note(
                &FS_191,
                format!("a first-version count of {n} the file does not hold (FreeSurfer's outcome depends on the machine's memory)"),
            );
        }
        Some(ColorTable {
            entries,
            fname,
            version: 1,
            ..ColorTable::default()
        })
    }

    /// Version 2 after its -2.
    fn ct_read_v2(&mut self, r: &mut Stream<'_>, s: &mut Slots) -> Option<ColorTable> {
        let n = self.ct_read_int(r, s);
        if n < 0 {
            self.error_printf(
                codes::BAD_FILE,
                format!("CTABreadFromBinaryV2: nentries was {n}").as_bytes(),
            );
            return None;
        }
        if n > 1 << 24 {
            self.note(
                &FS_191,
                format!("a second-version count of {n} refused (FreeSurfer's outcome depends on the machine's memory)"),
            );
            self.error_printf(
                codes::NO_MEMORY,
                format!("CTABreadFromBinaryV2: could not allocate {n} entries").as_bytes(),
            );
            return None;
        }
        s.forget();
        let fl = self.ct_read_int(r, s);
        if fl < 0 {
            self.error_printf(
                codes::BAD_FILE,
                format!("CTABreadFromBinaryV2: file name length was {fl}").as_bytes(),
            );
            return None;
        }
        let fname = self.ct_read_name(r, fl, 2, false);
        s.forget();
        let k = self.ct_read_int(r, s);
        let line = if r.is_c() {
            (self.gdiag & DIAG_SHOW != 0).then(|| {
                format!(
                    "[INFO] CTABreadFromBinaryV2(): ct->nentries={n}, num_entries_to_read={k}\n"
                )
                .into_bytes()
            })
        } else {
            (self.gdiag & DIAG_INFO != 0).then(|| {
                let mut b = b"[INFO] znzCTABreadFromBinaryV2(): fname = '".to_vec();
                b.extend_from_slice(&fname);
                b.extend_from_slice(
                    format!(
                        "' ({} bytes), ct->nentries={n}, num_entries_to_read={k}\n",
                        fl.clamp(0, 1023)
                    )
                    .as_bytes(),
                );
                b
            })
        };
        if let Some(b) = line {
            self.put_out(&b);
            // the print comes between the count and the first structure number
            s.forget();
        }
        let mut entries: Vec<Option<ColorTableEntry>> = vec![None; n as usize];
        for _ in 0..k.max(0) {
            let idx = self.ct_read_int(r, s);
            if idx < 0 {
                self.error_printf(
                    codes::BAD_FILE,
                    format!("CTABreadFromBinaryV2: read entry index {idx}").as_bytes(),
                );
                return None;
            }
            if idx >= n {
                self.note(
                    &FS_189,
                    format!("a structure number {idx} at or past the count {n} refused (FreeSurfer reads and writes outside the table)"),
                );
                self.error_printf(
                    codes::BAD_FILE,
                    format!("CTABreadFromBinaryV2: read entry index {idx}").as_bytes(),
                );
                return None;
            }
            if entries[idx as usize].is_some() {
                self.error_printf(
                    codes::BAD_FILE,
                    format!("CTABreadFromBinaryV2: Duplicate structure {idx}").as_bytes(),
                );
                return None;
            }
            s.forget();
            let nl = self.ct_read_int(r, s);
            if nl < 0 {
                self.error_printf(
                    codes::BAD_FILE,
                    format!("CTABreadFromBinaryV2: structure {idx} name length was {nl}")
                        .as_bytes(),
                );
                return None;
            }
            let name = self.ct_read_name(r, nl, 2, true);
            entries[idx as usize] = Some(self.ct_read_colours(r, s, name));
        }
        Some(ColorTable {
            entries,
            fname,
            version: 2,
            ..ColorTable::default()
        })
    }
}
