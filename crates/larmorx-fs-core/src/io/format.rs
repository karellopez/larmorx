// SPDX-License-Identifier: Apache-2.0
//! The volume format probe of part 4 (§25 to §31): the formats' numbers and words and the volume
//! name (§26), `mri_identify` (§27), the format tests (§28), the stem and volume-extension helpers
//! (§29), Bruker's study folders (§30) and GE Signa's header test (§31); the DICOM probe (§32) is
//! [`super::dicomid`]. FreeSurfer runs none of them on threads (§25).
//!
//! `errno` is part of every result (§25): a test that cannot open or read a file sets it to 0
//! unless the section says it keeps the open's error; a failed status query keeps its error.
//! FS-221 (names past FreeSurfer's buffers): both modes use the whole name. FS-222, FS-224: no
//! answer changes. FS-223, FS-225, FS-226: corrected by default, FreeSurfer's with `reproduce`.

use larmorx_core::defects::{FS_221, FS_222, FS_223, FS_225, FS_226};

use super::cstream::CFile;
use super::errno::EISDIR;
use super::errno_of;
use crate::files::{is_separator, last_separator, path_of};
use crate::process::Process;

/// The formats' numbers (§26).
pub mod ftype {
    pub const UNKNOWN: i32 = -1;
    pub const GZIP: i32 = -2;
    pub const COR: i32 = 0;
    pub const MINC: i32 = 1;
    pub const ANALYZE: i32 = 2;
    pub const MGH: i32 = 3;
    pub const GENESIS: i32 = 4;
    pub const GE_LX: i32 = 5;
    pub const SIEMENS: i32 = 6;
    pub const BRIK: i32 = 7;
    pub const BSHORT: i32 = 8;
    pub const BFLOAT: i32 = 9;
    pub const SDT: i32 = 10;
    pub const OTL: i32 = 11;
    pub const GDF: i32 = 12;
    pub const RAW: i32 = 13;
    pub const SIGNA: i32 = 14;
    pub const DICOM: i32 = 15;
    pub const ANALYZE4D: i32 = 16;
    pub const SIEMENS_DICOM: i32 = 17;
    pub const BRUKER: i32 = 18;
    pub const XIMG: i32 = 19;
    pub const NIFTI1: i32 = 20;
    pub const IMAGE: i32 = 21;
    pub const GCA: i32 = 22;
    pub const BHDR: i32 = 23;
    pub const NII: i32 = 24;
    pub const CURV: i32 = 25;
    pub const NRRD: i32 = 26;
    pub const GIFTI: i32 = 27;
    pub const VTK: i32 = 28;
    pub const MORPH: i32 = 29;
    pub const AUTOENCODER: i32 = 30;
    pub const ITK_MORPH: i32 = 31;
    pub const LABEL: i32 = 32;
    pub const ANNOT: i32 = 33;
    pub const NPY: i32 = 34;
    pub const ASCII: i32 = 35;
}

use ftype::*;

/// FreeSurfer's name buffers (§25, FS-221).
const NAME_BUFFER: usize = 1024;
/// Bruker's full names (§30, FS-221).
const BRUKER_BUFFER: usize = 512;
/// The stem helpers' names (§29, FS-221).
const STEM_BUFFER: usize = 2000;
/// GE Signa's header (§31).
const SIGNA_HEADER: usize = 14336;

/// §25: what follows the name's last `.` (a dot in a folder's name counts); `None` without a dot.
pub fn extension(name: &[u8]) -> Option<&[u8]> {
    name.iter()
        .rposition(|&b| b == b'.')
        .map(|i| &name[i + 1..])
}

/// The bytes before the first NUL (what a C string holds).
pub(crate) fn cstr(b: &[u8]) -> &[u8] {
    match b.iter().position(|&c| c == 0) {
        Some(i) => &b[..i],
        None => b,
    }
}

/// `n` bytes at `off` of a stream: `None` when the file holds fewer or a read fails.
fn read_at(fp: &mut CFile, off: u64, n: usize) -> Option<Vec<u8>> {
    if fp.is_dir() {
        return None;
    }
    fp.reposition(off, false).ok()?;
    let mut b = vec![0u8; n];
    let (got, e) = fp.read_bytes(&mut b);
    (got == n && e.is_none()).then_some(b)
}

/// `type_to_string(t)` (§26).
pub fn type_to_string(t: i32) -> &'static [u8] {
    match t {
        COR => b"COR",
        GCA => b"GCA",
        MINC => b"MINC",
        ANALYZE => b"analyze3d",
        ANALYZE4D => b"analyze4d",
        MGH => b"MGH",
        GENESIS => b"genesis",
        GE_LX => b"gelx",
        SIEMENS => b"siemens",
        DICOM => b"dicom",
        SIEMENS_DICOM => b"siemens_dicom",
        BRIK => b"brik",
        BSHORT => b"bshort",
        BFLOAT => b"bfloat",
        BHDR => b"bhdr",
        SDT => b"varian",
        OTL => b"outline",
        GDF => b"gdf",
        BRUKER => b"bruker",
        XIMG => b"ximg",
        NIFTI1 => b"nifti1",
        NII => b"nii",
        NRRD => b"nrrd",
        CURV => b"curv",
        GIFTI => b"gii",
        ANNOT => b"annot",
        NPY => b"npy",
        _ => b"unknown",
    }
}

/// `string_to_type(s)` of a string already lower-cased (§26).
fn type_of_word(l: &[u8]) -> i32 {
    match l {
        b"gz" => GZIP,
        b"ae" | b"sae" | b"csae" => AUTOENCODER,
        b"m3z" | b"m3d" => MORPH,
        b"cor" => COR,
        b"minc" | b"mnc" => MINC,
        b"spm" | b"analyze" | b"analyze3d" => ANALYZE,
        b"analyze4d" | b"img" => ANALYZE4D,
        b"mgh" | b"mgz" => MGH,
        b"gca" => GCA,
        b"signa" => SIGNA,
        b"ge" | b"genesis" => GENESIS,
        b"gelx" | b"lx" => GE_LX,
        b"bshort" => BSHORT,
        b"bfloat" => BFLOAT,
        b"bhdr" => BHDR,
        b"siemens" | b"ima" => SIEMENS,
        b"dicom" => DICOM,
        b"siemens_dicom" => SIEMENS_DICOM,
        b"brik" | b"afni" => BRIK,
        b"sdt" | b"varian" => SDT,
        b"otl" | b"outline" => OTL,
        b"gdf" => GDF,
        b"bruker" => BRUKER,
        b"ximg" => XIMG,
        b"nifti1" => NIFTI1,
        b"nii" => NII,
        b"nrrd" => NRRD,
        b"mat" | b"svs" | b"tif" | b"tiff" | b"jpg" | b"jpeg" | b"pgm" | b"ppm" | b"pbm"
        | b"rgb" => IMAGE,
        b"curv" => CURV,
        b"gii" => GIFTI,
        b"vtk" => VTK,
        b"label" => LABEL,
        b"annot" => ANNOT,
        b"npy" => NPY,
        _ => UNKNOWN,
    }
}

/// A file name for messages (its bytes as they are).
fn shown(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

/// GE Signa's Data General float (§31): 4 bytes big-endian, divided by 1,000 in `float`.
pub fn signa_float(b: [u8; 4]) -> f32 {
    let v = u32::from_be_bytes(b);
    let sign = v >> 31;
    let e = ((v >> 24) & 0x7f) as i32;
    let mut m = (v & 0x00ff_ffff) << 8;
    let mut k = 0;
    if m != 0 {
        k = m.leading_zeros() as i32;
        m <<= k;
    }
    let exp = (4 * (e - 64) + 126 - k).clamp(0, 255) as u32;
    let frac = (m >> 8) & 0x007f_ffff;
    f32::from_bits((sign << 31) | (exp << 23) | frac) / 1000.0f32
}

impl Process {
    /// FreeSurfer's switch `MRIIO_Strip_Pound` (on at the start; §26).
    pub fn set_strip_pound(&mut self, on: bool) {
        self.io.strip_pound = on;
    }

    /// Notes FS-221 for a name of `len` bytes from FreeSurfer's buffer of `limit` (both modes use
    /// the whole name).
    pub(crate) fn note_long_name(&mut self, len: usize, limit: usize) {
        if len >= limit {
            self.note(
                &FS_221,
                format!(
                    "a name of {len} bytes used whole (FreeSurfer's buffer of {limit} overflows: its answer is undefined)"
                ),
            );
        }
    }

    /// `string_to_type(s)` (§26): empty → -1; the lower-cased word's number.
    pub fn string_to_type(&mut self, s: &[u8]) -> i32 {
        let s = cstr(s);
        self.note_long_name(s.len(), NAME_BUFFER);
        if s.is_empty() {
            return UNKNOWN;
        }
        type_of_word(&s.to_ascii_lowercase())
    }

    /// `MRIgetVolumeName(s)` (§26): without what follows the last `@` (the `@` too), then, with
    /// the switch on, without what follows the last `#`.
    pub fn mri_get_volume_name(&self, s: &[u8]) -> Vec<u8> {
        let mut v = cstr(s).to_vec();
        if let Some(i) = v.iter().rposition(|&b| b == b'@') {
            v.truncate(i);
        }
        if self.io.strip_pound
            && let Some(i) = v.iter().rposition(|&b| b == b'#')
        {
            v.truncate(i);
        }
        v
    }

    /// A file opened for reading (`fopen(name, "r")`): `None` with `errno` 0 when it does not
    /// open (§28's rule).
    fn open_test(&mut self, name: &[u8]) -> Option<CFile> {
        match CFile::open(name, b"r") {
            Ok(fp) => Some(fp),
            Err(_) => {
                self.errno = 0;
                None
            }
        }
    }

    /// The first `n` bytes at `off` of a file that opens (§28's rule: 0 in `errno` when it does
    /// not open or the read fails).
    fn bytes_at(&mut self, name: &[u8], off: u64, n: usize) -> Option<Vec<u8>> {
        let mut fp = self.open_test(name)?;
        let r = read_at(&mut fp, off, n);
        if r.is_none() {
            self.errno = 0;
        }
        r
    }

    /// A status query (`stat`): its metadata, or `None` with its `errno` kept.
    fn status(&mut self, name: &[u8]) -> Option<std::fs::Metadata> {
        if name.is_empty() {
            self.errno = super::errno::ENOENT;
            return None;
        }
        match std::fs::metadata(path_of(name)) {
            Ok(m) => Some(m),
            Err(e) => {
                self.errno = errno_of(&e);
                None
            }
        }
    }

    /// `is_cor` (§28): the name exists (a failed status query keeps its `errno`) and is a folder,
    /// or its last component (trailing slashes ignored) starts with `COR-`.
    pub fn is_cor(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        let Some(m) = self.status(name) else {
            return 0;
        };
        if m.is_dir() {
            return 1;
        }
        let mut t = name;
        while t.len() > 1 && t.last().is_some_and(|&b| is_separator(b)) {
            t = &t[..t.len() - 1];
        }
        let last = match last_separator(t) {
            Some(i) => &t[i + 1..],
            None => t,
        };
        i32::from(last.starts_with(b"COR-"))
    }

    /// `is_brik` (§28): extension `BRIK`, case-insensitive.
    pub fn is_brik(&mut self, name: &[u8]) -> i32 {
        i32::from(extension(cstr(name)).is_some_and(|e| e.eq_ignore_ascii_case(b"brik")))
    }

    /// `is_siemens` (§28): extension `ima` (case-insensitive), or `SL`, `SP`, `FoV` at 5,790,
    /// 5,802 and 5,838.
    pub fn is_siemens(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        if extension(name).is_some_and(|e| e.eq_ignore_ascii_case(b"ima")) {
            return 1;
        }
        let Some(mut fp) = self.open_test(name) else {
            return 0;
        };
        for (off, n, want) in [
            (5790u64, 2usize, &b"SL"[..]),
            (5802, 2, b"SP"),
            (5838, 3, b"FoV"),
        ] {
            match read_at(&mut fp, off, n) {
                Some(b) if cstr(&b) == want => {}
                Some(_) => return 0,
                None => {
                    self.errno = 0;
                    return 0;
                }
            }
        }
        1
    }

    /// `is_genesis` (§28): the whole name starts with `I.`, or the extension is exactly `MR`, or
    /// the first 4 bytes are `IMGF`.
    pub fn is_genesis(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        if name.starts_with(b"I.") || extension(name) == Some(b"MR") {
            return 1;
        }
        i32::from(self.bytes_at(name, 0, 4).is_some_and(|b| b == b"IMGF"))
    }

    /// `is_ge_lx` (§28): the 4 bytes at 3,228 are `IMGF`.
    pub fn is_ge_lx(&mut self, name: &[u8]) -> i32 {
        i32::from(
            self.bytes_at(cstr(name), 3228, 4)
                .is_some_and(|b| b == b"IMGF"),
        )
    }

    /// `is_analyze` (§28): with an extension, 1 for `img` (case-insensitive); without one,
    /// `<name>.hdr`'s 348 bytes as ANALYZE's header: the file's length is the integer at 0.
    pub fn is_analyze(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        if let Some(e) = extension(name) {
            return i32::from(e.eq_ignore_ascii_case(b"img"));
        }
        let mut hdr = name.to_vec();
        hdr.extend_from_slice(b".hdr");
        self.note_long_name(hdr.len(), NAME_BUFFER);
        let Some(b) = self.bytes_at(&hdr, 0, 348) else {
            return 0;
        };
        let size = std::fs::metadata(path_of(&hdr)).map_or(-1, |m| m.len() as i64);
        let be = |o: usize| i32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        i32::from(size == i64::from(be(0)) && be(32) == 16384 && b[38] == b'r')
    }

    /// `is_mnc` (§28): extension `mnc`, or `gz` with `.mnc.gz` from the dot before the last one,
    /// or `CDF` first (FS-222: no read before the name; the answer is FreeSurfer's).
    pub fn is_mnc(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        if let Some(e) = extension(name) {
            if e.eq_ignore_ascii_case(b"mnc") {
                return 1;
            }
            if e.eq_ignore_ascii_case(b"gz") {
                let last = name.len() - e.len() - 1;
                if last == 0 {
                    self.note(
                        &FS_222,
                        "is_mnc of a name whose only dot is its first: no byte before the name read (the answer is the same)",
                    );
                }
                let from = name[..last].iter().rposition(|&b| b == b'.').unwrap_or(0);
                if name[from..].eq_ignore_ascii_case(b".mnc.gz") {
                    return 1;
                }
            }
        }
        i32::from(self.bytes_at(name, 0, 3).is_some_and(|b| b == b"CDF"))
    }

    /// `is_mgh` (§28): 0 without a dot; names ending in `.mgh`, `.mgz` or `.mgh.gz` (FS-223's
    /// correction); with `reproduce` only those three names themselves.
    pub fn is_mgh(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        if !name.contains(&b'.') {
            return 0;
        }
        let ends = [&b".mgh"[..], b".mgz", b".mgh.gz"]
            .iter()
            .any(|s| name.ends_with(s));
        let whole = [&b".mgh"[..], b".mgz", b".mgh.gz"].contains(&name);
        if ends != whole {
            self.note(
                &FS_223,
                format!(
                    "is_mgh of {}: {} (FreeSurfer compares the whole name)",
                    shown(name),
                    if self.mode().reproduce() {
                        "0 as in FreeSurfer"
                    } else {
                        "1 by its end"
                    }
                ),
            );
        }
        i32::from(if self.mode().reproduce() { whole } else { ends })
    }

    fn ext_is(name: &[u8], e: &[u8]) -> i32 {
        i32::from(extension(cstr(name)) == Some(e))
    }

    /// `is_bshort` (§28).
    pub fn is_bshort(&mut self, name: &[u8]) -> i32 {
        Self::ext_is(name, b"bshort")
    }
    /// `is_bfloat` (§28).
    pub fn is_bfloat(&mut self, name: &[u8]) -> i32 {
        Self::ext_is(name, b"bfloat")
    }
    /// `is_bhdr` (§28).
    pub fn is_bhdr(&mut self, name: &[u8]) -> i32 {
        Self::ext_is(name, b"bhdr")
    }
    /// `is_gdf` (§28).
    pub fn is_gdf(&mut self, name: &[u8]) -> i32 {
        Self::ext_is(name, b"gdf")
    }
    /// `is_otl` (§28).
    pub fn is_otl(&mut self, name: &[u8]) -> i32 {
        Self::ext_is(name, b"otl")
    }
    /// `is_ximg` (§28): always 0.
    pub fn is_ximg(&mut self, _name: &[u8]) -> i32 {
        0
    }

    /// `is_sdt` (§28): the file opens, and so does its header (`.spr` for the extension).
    pub fn is_sdt(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        if self.open_test(name).is_none() {
            return 0;
        }
        let mut hdr = match name.iter().rposition(|&b| b == b'.') {
            Some(i) => name[..=i].to_vec(),
            None => {
                let mut h = name.to_vec();
                h.push(b'.');
                h
            }
        };
        hdr.extend_from_slice(b"spr");
        self.note_long_name(hdr.len(), NAME_BUFFER);
        i32::from(self.open_test(&hdr).is_some())
    }

    /// `is_nifti1` (§28): `<name without a last .img or .hdr>.hdr` holds `ni1\0` at 344.
    pub fn is_nifti1(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        let base = if name.ends_with(b".img") || name.ends_with(b".hdr") {
            &name[..name.len() - 4]
        } else {
            name
        };
        let mut hdr = base.to_vec();
        hdr.extend_from_slice(b".hdr");
        self.note_long_name(hdr.len(), NAME_BUFFER);
        i32::from(self.bytes_at(&hdr, 344, 4).is_some_and(|b| b == b"ni1\0"))
    }

    /// `is_nii` (§28): extension exactly `nii`, or `gz` in a name holding `.nii.gz`, or `n+1\0`
    /// at 344.
    pub fn is_nii(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        match extension(name) {
            Some(b"nii") => return 1,
            Some(b"gz") if contains(name, b".nii.gz") => return 1,
            _ => {}
        }
        i32::from(self.bytes_at(name, 344, 4).is_some_and(|b| b == b"n+1\0"))
    }

    /// `is_nrrd` (§28): extension exactly `nrrd`, or `NRRD` first.
    pub fn is_nrrd(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        if extension(name) == Some(b"nrrd") {
            return 1;
        }
        i32::from(self.bytes_at(name, 0, 4).is_some_and(|b| b == b"NRRD"))
    }

    /// `IDisCurv` (§28): the first 3 bytes big-endian (missing ones 0) are 16,777,215; a failed
    /// open keeps its `errno`, a folder leaves 21.
    pub fn id_is_curv(&mut self, name: &[u8]) -> i32 {
        let mut fp = match CFile::open(cstr(name), b"r") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                return 0;
            }
        };
        if fp.is_dir() {
            self.errno = EISDIR;
            return 0;
        }
        let mut b = [0u8; 3];
        let _ = fp.read_bytes(&mut b);
        i32::from(b == [0xff, 0xff, 0xff])
    }

    /// `is_signa` (§31).
    pub fn is_signa(&mut self, name: &[u8]) -> i32 {
        let mut fp = match CFile::open(cstr(name), b"rb") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                return 0;
            }
        };
        if fp.is_dir() {
            self.errno = EISDIR;
            return 0;
        }
        let mut h = vec![0u8; SIGNA_HEADER];
        let (got, e) = fp.read_bytes(&mut h);
        if got < SIGNA_HEADER || e.is_some() {
            // FS-224: FreeSurfer leaves the file open; no answer changes, so nothing is noted
            self.errno = 0;
            return 0;
        }
        // an integer by its two bytes, or as FreeSurfer reads one whose second byte is 0x80 or more (FS-225)
        let int_at = |w: usize, own: bool| -> i32 {
            let (b0, b1) = (h[2 * w], h[2 * w + 1]);
            if own && b1 >= 0x80 {
                i32::from(b1) - 256
            } else {
                i32::from(i16::from_be_bytes([b0, b1]))
            }
        };
        let fl = |w: usize| signa_float([h[2 * w], h[2 * w + 1], h[2 * w + 2], h[2 * w + 3]]);
        let (tr, te, ti) = (fl(2642), fl(2646), fl(2648));
        let (sx, ex, sy, ey, sz, ez) = (fl(2612), fl(2614), fl(2616), fl(2618), fl(2620), fl(2622));
        let psiz = fl(2699);
        let fov = fl(2199);
        let floats = 0.0 < tr
            && tr < 1_000_000.0
            && f64::from(fov) > 0.0002
            && fov < 300.0
            && f64::from(sx.abs() + ex.abs()) > 0.000001
            && f64::from(sz.abs() + ey.abs()) > 0.000001
            && f64::from(sy.abs() + ez.abs()) > 0.000001
            && ti.abs() < 100_000.0
            && te.abs() < 10_000.0
            && ti > 0.0
            && psiz.is_finite();
        let sizes = 3..10_240;
        let [right, own] = [false, true].map(|own| {
            let (x, y, ialloc) = (int_at(2697, own), int_at(2698, own), int_at(2250, own));
            floats && sizes.contains(&x) && sizes.contains(&y) && ialloc >= 0
        });
        let reproduce = self.mode().reproduce();
        if right != own {
            self.note(
                &FS_225,
                if reproduce {
                    "a header's integers read as FreeSurfer reads them, which decides whether it is a Signa file"
                } else {
                    "a header's integers read by their two bytes, which decides whether it is a Signa file (FreeSurfer reads some otherwise)"
                },
            );
        }
        let ok = if reproduce { own } else { right };
        i32::from(ok)
    }

    /// `is_bruker` (§30): 0 when the status query fails (`errno` kept) or the name is no folder,
    /// else `checkBrukerFiles` without messages.
    pub fn is_bruker(&mut self, name: &[u8]) -> i32 {
        let name = cstr(name);
        match self.status(name) {
            Some(m) if m.is_dir() => self.check_bruker_files(name, false).0,
            _ => 0,
        }
    }

    /// `checkBrukerFiles(name, flag)` (§30): 1 when the folder holds the study's five files
    /// (status queries in order), and the five full names built (empty past a failure); with
    /// `flag` the messages.
    pub fn check_bruker_files(&mut self, name: &[u8], flag: bool) -> (i32, [Vec<u8>; 5]) {
        self.check_bruker_files_in(name, flag, BRUKER_BUFFER)
    }

    /// `checkBrukerFiles` with the caller's names of `buffer` bytes (FS-221).
    pub(crate) fn check_bruker_files_in(
        &mut self,
        name: &[u8],
        flag: bool,
        buffer: usize,
    ) -> (i32, [Vec<u8>; 5]) {
        let name = cstr(name);
        let mut names: [Vec<u8>; 5] = Default::default();
        let shown_name = shown(name);
        match self.status(name) {
            None => {
                if flag {
                    self.put_err(format!("ERROR: could not stat {shown_name}.\n").as_bytes());
                }
                return (0, names);
            }
            Some(m) if !m.is_dir() => {
                if flag {
                    self.put_err(format!("ERROR: {shown_name} is not a directory.\n").as_bytes());
                }
                return (0, names);
            }
            Some(_) => {}
        }
        if flag {
            self.put_out(format!("INFO: directory {shown_name} \n").as_bytes());
        }
        let files: [(&[u8], &str); 5] = [
            (b"method", "INFO:    method "),
            (b"acqp", "INFO:      acqp "),
            (b"pdata/1/2dseq", "INFO:     2dseq "),
            (b"pdata/1/d3proc", "INFO:    d3proc "),
            (b"pdata/1/reco", "INFO:    d3proc "),
        ];
        for (k, (f, label)) in files.iter().enumerate() {
            let mut full = name.to_vec();
            full.push(b'/');
            full.extend_from_slice(f);
            self.note_long_name(full.len(), buffer);
            names[k] = full.clone();
            if self.status(&full).is_none() {
                if flag {
                    let mut l = b"ERROR: could not stat ".to_vec();
                    l.extend_from_slice(&full);
                    l.extend_from_slice(b".\n");
                    self.put_err(&l);
                }
                return (0, names);
            }
            if flag {
                let tail = if k < 2 { "\n" } else { " \n" };
                self.put_out(format!("{label}{}{tail}", shown(&full)).as_bytes());
            }
        }
        (1, names)
    }

    /// `IDstemFromName(name)` (§29).
    pub fn id_stem_from_name(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        let n = cstr(name);
        if n.len() < 3 {
            return None;
        }
        if n.ends_with(b".w") {
            return Some(n[..n.len() - 2].to_vec());
        }
        if n.len() < 5 {
            return None;
        }
        for s in [&b".nii"[..], b".mgz", b".mgh", b".img"] {
            if n.ends_with(s) {
                return Some(n[..n.len() - 4].to_vec());
            }
        }
        if n.len() < 6 {
            return None;
        }
        if n.ends_with(b".bhdr") {
            return Some(n[..n.len() - 5].to_vec());
        }
        if n.len() < 8 {
            return None;
        }
        if n.ends_with(b".nii.gz") {
            return Some(n[..n.len() - 7].to_vec());
        }
        if n.len() < 12 {
            return None;
        }
        for s in [&b"_000.bfloat"[..], b"_000.bshort"] {
            if n.ends_with(s) {
                return Some(n[..n.len() - 11].to_vec());
            }
        }
        None
    }

    /// `IDextensionFromName(name)` (§29); FS-226: a dot before the first five by default.
    pub fn id_extension_from_name(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        let n = cstr(name);
        if n.len() < 5 {
            return None;
        }
        let reproduce = self.mode().reproduce();
        let check = |p: &mut Process, e: &[u8]| -> Option<bool> {
            if !n.ends_with(e) {
                return None;
            }
            let dotted = n[..n.len() - e.len()].ends_with(b".");
            if !dotted {
                p.note(
                    &FS_226,
                    format!(
                        "{}: {} (no dot before {})",
                        shown(n),
                        if reproduce {
                            "taken as a volume extension as in FreeSurfer"
                        } else {
                            "no volume extension"
                        },
                        shown(e)
                    ),
                );
            }
            Some(dotted || reproduce)
        };
        for e in [&b"nii"[..], b"mgz", b"mgh", b"img"] {
            if check(self, e) == Some(true) {
                return Some(e.to_vec());
            }
        }
        if n.len() < 6 {
            return None;
        }
        if check(self, b"bhdr") == Some(true) {
            return Some(b"bhdr".to_vec());
        }
        if n.len() < 8 {
            return None;
        }
        if n.ends_with(b"nii.gz") {
            return Some(b"nii.gz".to_vec());
        }
        if n.len() < 12 {
            return None;
        }
        if n.ends_with(b"_000.bfloat") {
            return Some(b"bfloat".to_vec());
        }
        if n.ends_with(b"_000.bshort") {
            return Some(b"bshort".to_vec());
        }
        None
    }

    /// Whether `name` opens for reading (`errno` set by a failure, kept on success).
    pub(super) fn opens(&mut self, name: &[u8]) -> bool {
        match CFile::open(name, b"r") {
            Ok(_) => true,
            Err(e) => {
                self.errno = e;
                false
            }
        }
    }

    /// `IDtypeFromStem(stem)` (§29).
    pub fn id_type_from_stem(&mut self, stem: &[u8]) -> i32 {
        let stem = cstr(stem);
        for (s, t) in [
            (&b".nii"[..], NII),
            (b".nii.gz", NII),
            (b".mgh", MGH),
            (b".mgz", MGH),
            (b"_000.bfloat", BFLOAT),
            (b"_000.bshort", BSHORT),
        ] {
            let mut n = stem.to_vec();
            n.extend_from_slice(s);
            self.note_long_name(n.len(), STEM_BUFFER);
            if self.opens(&n) {
                return t;
            }
        }
        UNKNOWN
    }

    /// `IDnameFromStem(stem)` (§29).
    pub fn id_name_from_stem(&mut self, stem: &[u8]) -> Option<Vec<u8>> {
        let stem = cstr(stem);
        for s in [
            &b".nii"[..],
            b".nii.gz",
            b".mgh",
            b".mgz",
            b".img",
            b".bhdr",
            b"_000.bfloat",
            b"_000.bshort",
            b".w",
        ] {
            let mut n = stem.to_vec();
            n.extend_from_slice(s);
            self.note_long_name(n.len(), STEM_BUFFER);
            if self.opens(&n) {
                return Some(n);
            }
        }
        None
    }

    /// `bhdr_stem(name)` (§29): a `.bhdr` name without its last dot and what follows.
    pub fn bhdr_stem(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        let name = cstr(name);
        if extension(name) != Some(b"bhdr") {
            return None;
        }
        let i = name.iter().rposition(|&b| b == b'.')?;
        Some(name[..i].to_vec())
    }

    /// The first slice of a `.bhdr` name's stem that opens: its name and its precision word.
    fn bhdr_first(&mut self, name: &[u8]) -> Option<Option<(Vec<u8>, &'static str)>> {
        let stem = self.bhdr_stem(name)?;
        for w in ["bfloat", "bshort"] {
            let mut n = stem.clone();
            n.extend_from_slice(b"_000.");
            n.extend_from_slice(w.as_bytes());
            if self.opens(&n) {
                return Some(Some((n, w)));
            }
        }
        Some(None)
    }

    /// `bhdr_firstslicefname(name)` (§29).
    pub fn bhdr_firstslicefname(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        self.bhdr_first(name).flatten().map(|(n, _)| n)
    }

    /// `bhdr_precisionstring(name)` (§29).
    pub fn bhdr_precisionstring(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        self.bhdr_first(name)
            .flatten()
            .map(|(_, w)| w.as_bytes().to_vec())
    }

    /// `bhdr_precision(name)` (§29): 3 (float), 4 (short), -1 when neither opens, 0 for a name
    /// that is not `.bhdr`.
    pub fn bhdr_precision(&mut self, name: &[u8]) -> i32 {
        match self.bhdr_first(name) {
            None => 0,
            Some(None) => -1,
            Some(Some((_, "bfloat"))) => 3,
            Some(Some(_)) => 4,
        }
    }

    /// The format test of step 2 for a format number (§27).
    fn format_test(&mut self, t: i32, name: &[u8]) -> bool {
        let r = match t {
            BRUKER => self.is_bruker(name),
            COR => self.is_cor(name),
            BSHORT => self.is_bshort(name),
            BFLOAT => self.is_bfloat(name),
            SIEMENS_DICOM => self.is_siemens_dicom(name),
            DICOM => self.is_dicom(name),
            GENESIS => self.is_genesis(name),
            SIGNA => self.is_signa(name),
            GE_LX => self.is_ge_lx(name),
            SDT => self.is_sdt(name),
            MINC => self.is_mnc(name),
            NII => self.is_nii(name),
            NIFTI1 => self.is_nifti1(name),
            SIEMENS => self.is_siemens(name),
            BRIK => self.is_brik(name),
            OTL => self.is_otl(name),
            GDF => self.is_gdf(name),
            XIMG => self.is_ximg(name),
            NRRD => self.is_nrrd(name),
            CURV => self.id_is_curv(name),
            ANALYZE => self.is_analyze(name),
            _ => 0,
        };
        r != 0
    }

    /// `mri_identify(name)` (§27): the format's number.
    pub fn mri_identify(&mut self, name: &[u8]) -> i32 {
        let fname = self.mri_get_volume_name(name);
        self.note_long_name(fname.len(), NAME_BUFFER);
        let dir = self.fio_is_directory(&fname) == 1;
        let ext = extension(&fname).map(<[u8]>::to_vec);
        let mut by_ext = UNKNOWN;
        if !dir && let Some(e) = &ext {
            by_ext = self.string_to_type(e);
            match by_ext {
                GZIP => {
                    if contains(&fname, b".mgh.gz") {
                        return MGH;
                    }
                    if contains(&fname, b".nii.gz") {
                        return NII;
                    }
                    self.put_out(b"INFO: Currently supports gzipped mgh or nifti file (.mgz, .mgh.gz, or nii.gz) only.\n");
                    let mut l = b"fname = ".to_vec();
                    l.extend_from_slice(&fname);
                    l.push(b'\n');
                    self.put_out(&l);
                    return UNKNOWN;
                }
                IMAGE | NPY | MGH | GCA | BHDR | ANALYZE4D | GIFTI | ANNOT | VTK | LABEL => {
                    return by_ext;
                }
                BRUKER | COR | BSHORT | BFLOAT | SIEMENS_DICOM | DICOM | GENESIS | SIGNA
                | GE_LX | SDT | MINC | NII | NIFTI1 | SIEMENS | BRIK | OTL | GDF | XIMG | NRRD => {
                    if self.format_test(by_ext, &fname) {
                        return by_ext;
                    }
                }
                ANALYZE => {
                    if self.is_nifti1(&fname) != 0 {
                        return NIFTI1;
                    }
                    if self.is_analyze(&fname) != 0 {
                        return ANALYZE;
                    }
                }
                _ => {}
            }
        }
        // (one of these tests leaves nothing waiting on standard output: observed with both streams in one pipe)
        self.flush();
        for t in [
            BRUKER,
            COR,
            BSHORT,
            BFLOAT,
            SIEMENS_DICOM,
            DICOM,
            GENESIS,
            NRRD,
            CURV,
            SIGNA,
            GE_LX,
            SDT,
            MINC,
            NIFTI1,
            NII,
            ANALYZE,
            SIEMENS,
            BRIK,
            OTL,
            GDF,
            XIMG,
        ] {
            if self.format_test(t, &fname) {
                return t;
            }
        }
        if by_ext == MORPH || by_ext == AUTOENCODER {
            return by_ext;
        }
        UNKNOWN
    }
}

/// Whether `hay` holds `needle`.
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signa_floats() {
        assert_eq!(signa_float([0x40, 0, 0, 0]), 0.0005);
        assert_eq!(signa_float([0, 0, 0, 0]), 0.0);
        // 16^1 * 0x100000/2^24 = 1
        assert_eq!(signa_float([0x41, 0x10, 0, 0]), 0.001);
    }

    #[test]
    fn words() {
        assert_eq!(type_of_word(b"mgz"), MGH);
        assert_eq!(type_to_string(SIGNA), b"unknown");
        assert_eq!(extension(b"a.b/c"), Some(&b"b/c"[..]));
    }
}
