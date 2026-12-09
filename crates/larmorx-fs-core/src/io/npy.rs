// SPDX-License-Identifier: Apache-2.0
//! Reading a NumPy `.npy` file into a volume (`npy2mri`, `specs/freesurfer-io.md` §20): the
//! magic, the format version and the header's length, FreeSurfer's own reading of NumPy's
//! dictionary (not a Python parser), the squeeze of the extents, the voxel type, the volume made
//! as `specs/freesurfer-mri.md` §4 makes one, the data slice by slice (bytes swapped for another
//! byte order) and, for a C-order array, its move into FreeSurfer's order; with the defects
//! FS-199 to FS-213 and FS-55 as D13 switches. One thread (§19).
//!
//! The header is kept as the bytes the file gave and, up to its length, zeros (FS-202): a header
//! length of up to 4 GiB in a short file costs no memory beyond the file's bytes.

use larmorx_core::defects::{
    FS_199, FS_200, FS_201, FS_202, FS_203, FS_204, FS_205, FS_206, FS_207, FS_208, FS_209, FS_210,
    FS_211, FS_212, FS_213,
};

use super::CFile;
use crate::mri::types;
use crate::mri::volume::Mri;
use crate::process::{Process, Stop};

/// The header length from which FreeSurfer's reading crashes on its stack (FS-201): 7 MiB.
pub const NPY_BIG_HEADER: u64 = 7 << 20;

/// The machine's byte-order mark (every platform larmorx supports is little-endian, §19).
pub const NPY_MACHINE_ORDER: u8 = b'<';

/// The header text: the bytes the file gave and, up to `len`, zeros (FS-202).
struct Text {
    bytes: Vec<u8>,
    len: u64,
    /// Whether the parse reached a byte the file did not give (FS-202).
    reached_missing: bool,
}

impl Text {
    /// The byte at `i`, `None` at or past the text's end.
    fn at(&mut self, i: u64) -> Option<u8> {
        if i >= self.len {
            return None;
        }
        match self.bytes.get(i as usize) {
            Some(&b) => Some(b),
            None => {
                self.reached_missing = true;
                Some(0)
            }
        }
    }

    /// Replaces the byte at `i` by NUL (nothing to do past the file's bytes: they are zeros).
    fn clear(&mut self, i: u64) {
        if let Some(b) = self.bytes.get_mut(i as usize) {
            *b = 0;
        }
    }

    /// The first index at or after `from` whose byte satisfies `pred`, `None` when the text
    /// ends first.
    fn find(&mut self, from: u64, pred: impl Fn(u8) -> bool) -> Option<u64> {
        let real = self.bytes.len() as u64;
        let mut i = from;
        while i < real.min(self.len) {
            if pred(self.bytes[i as usize]) {
                return Some(i);
            }
            i += 1;
        }
        if i >= self.len {
            return None;
        }
        // the zeros the file did not give
        self.reached_missing = true;
        if pred(0) { Some(i) } else { None }
    }

    /// The C string at `[from, to)`: up to its first NUL byte.
    fn cstr(&mut self, from: u64, to: u64) -> Vec<u8> {
        let mut out = Vec::new();
        let mut i = from;
        while i < to {
            match self.at(i) {
                Some(0) | None => break,
                Some(b) => out.push(b),
            }
            i += 1;
        }
        out
    }

    /// `atoi` of the decimal digits from `from` (a digit there): their value as a signed 64-bit
    /// number, `2^63 - 1` when larger, then its low 32 bits as a signed 32-bit number; and the
    /// index of the first byte after them (`None` when the text ends inside them).
    fn digits(&mut self, from: u64) -> (i32, Option<u64>) {
        let mut v: i64 = 0;
        let mut i = from;
        loop {
            match self.at(i) {
                Some(b) if b.is_ascii_digit() => {
                    v = v.saturating_mul(10).saturating_add(i64::from(b - b'0'));
                    i += 1;
                }
                Some(_) => return (v as i32, Some(i)),
                None => return (v as i32, None),
            }
        }
    }
}

/// A list of extents as FreeSurfer keeps it: a growing array whose storage doubles (1, 2, 4, 8
/// places), so that places past its elements keep what a drop or a growth left there (§20 step
/// 13, FS-206).
#[derive(Clone, Debug, Default)]
struct Extents {
    /// The storage's places, `None` where never written.
    place: Vec<Option<i32>>,
    len: usize,
}

impl Extents {
    fn push(&mut self, v: i32) {
        if self.len == self.place.len() {
            // a growth: the elements copied to new storage, its other places unwritten
            let cap = (2 * self.place.len()).max(1);
            let mut n = vec![None; cap];
            n[..self.len].copy_from_slice(&self.place[..self.len]);
            self.place = n;
        }
        self.place[self.len] = Some(v);
        self.len += 1;
    }

    fn get(&self, i: usize) -> i32 {
        self.place[i].unwrap_or(0)
    }

    fn elements(&self) -> Vec<i32> {
        (0..self.len).map(|i| self.get(i)).collect()
    }

    /// Drops the last element (its place keeps its value).
    fn pop(&mut self) {
        self.len -= 1;
    }

    /// Drops the first element: the others move down one place, the last place keeps its value.
    fn erase_first(&mut self) {
        for i in 1..self.len {
            self.place[i - 1] = self.place[i];
        }
        self.len -= 1;
    }

    /// What a read of place `i` past the elements gives: the value a place holds, `None` for
    /// memory contents (beyond the storage, or never written).
    fn past(&self, i: usize) -> Option<i32> {
        self.place.get(i).copied().flatten()
    }
}

/// The dictionary's three entries as the parse read them.
#[derive(Clone, Debug, Default)]
struct Dict {
    /// The byte order, kind and item size of `'descr'`, when read.
    descr: Option<(u8, u8, i32)>,
    /// `'fortran_order'`: `true` for Fortran order, when read.
    fortran: Option<bool>,
    shape: Extents,
}

/// The name of a voxel type in the verbose report (§20 step 13).
fn type_name(kind: i32) -> &'static str {
    match kind {
        types::UCHAR => "UCHAR",
        types::SHORT => "SHORT",
        types::USHRT => "USHRT",
        types::INT => "INT",
        types::LONG => "LONG",
        types::BITMAP => "BITMAP",
        types::TENSOR => "TENSOR",
        types::FLOAT => "FLOAT",
        _ => "UNKNOWN",
    }
}

/// The voxel type of an array's kind and item size (§20 step 12), `None` for the others.
pub fn npy_type(kind: u8, size: i32) -> Option<i32> {
    match (kind, size) {
        (b'f', 4) => Some(types::FLOAT),
        (b'i', 2) => Some(types::SHORT),
        (b'i', 4) => Some(types::INT),
        (b'i', 8) => Some(types::LONG),
        (b'u', 1) => Some(types::UCHAR),
        (b'u', 2) => Some(types::USHRT),
        _ => None,
    }
}

/// C's `%p` of a byte offset: `(nil)` for 0, else `0x` and lower-case hexadecimal (FS-209).
pub fn c_pointer(offset: u64) -> String {
    if offset == 0 {
        "(nil)".to_owned()
    } else {
        format!("{offset:#x}")
    }
}

/// A slice's byte count (`item size x width x height`) in 64 bits (FS-211: FreeSurfer's is 32
/// bits), 0 when it is not positive.
pub fn npy_slice_bytes(size: i32, width: i32, height: i32) -> u64 {
    let n = i128::from(size) * i128::from(width) * i128::from(height);
    if n <= 0 {
        0
    } else {
        u64::try_from(n).unwrap_or(u64::MAX)
    }
}

/// Reverses each `size`-byte item of `buf` (2 and 4; 8 whole, or in 4-byte halves with
/// `halves`, FS-208).
fn swap_items(buf: &mut [u8], size: i32, halves: bool) {
    let k = match size {
        2 => 2,
        4 => 4,
        8 if halves => 4,
        8 => 8,
        _ => return,
    };
    for item in buf.chunks_exact_mut(k) {
        item.reverse();
    }
}

impl Process {
    /// `fscnpy::npy2mri(name, verbose)` (§20): the volume, `None` for a C-order array of a type
    /// it cannot reorder; a file it refuses ends the program (status 1) after its message.
    pub fn npy2mri(&mut self, name: &[u8], verbose: bool) -> Result<Option<Mri>, Stop> {
        let shown = String::from_utf8_lossy(name).into_owned();
        // step 1
        let mut fp = match CFile::open(name, b"rb") {
            Ok(fp) => fp,
            Err(_) => {
                self.put_out(format!("Error reading numpy file {shown}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
        };
        // step 2
        let mut magic = [0u8; 6];
        let (got, _) = fp.read_bytes(&mut magic);
        if got < 6 || &magic != b"\x93NUMPY" {
            self.put_out(format!("Error {shown} is not npy file\n").as_bytes());
            return Err(Stop::Exit(1));
        }
        // step 3
        let mut ver = [0u8; 2];
        let _ = fp.read_bytes(&mut ver);
        let (major, minor) = (ver[0], ver[1]);
        let len_size: usize = match major {
            1 => 2,
            2 => 4,
            3 if minor == 0 && self.mode().reproduce() => {
                self.note(
                    &FS_199,
                    "a header length of format version 3.0 read from 3 bytes, as in FreeSurfer",
                );
                3
            }
            3 => {
                self.note(
                    &FS_199,
                    format!(
                        "the header length of format version 3.{minor} read from NumPy's 4 bytes (FreeSurfer: 3 bytes or a crash)"
                    ),
                );
                4
            }
            _ => {
                self.note(
                    &FS_200,
                    format!(
                        "format version {major}.{minor} refused (FreeSurfer: a crash or a header from memory contents)"
                    ),
                );
                self.put_out(
                    format!("Error {shown}: npy format version {major}.{minor} is not supported\n")
                        .as_bytes(),
                );
                return Err(Stop::Exit(1));
            }
        };
        let mut lb = [0u8; 4];
        let _ = fp.read_bytes(&mut lb[..len_size]);
        let header_len = u64::from(u32::from_le_bytes(lb));
        // step 4
        if header_len >= NPY_BIG_HEADER {
            self.note(
                &FS_201,
                format!(
                    "a header of {header_len} bytes read whole (FreeSurfer keeps it on its stack and crashes from about 8 MiB)"
                ),
            );
        }
        let mut bytes = Vec::new();
        let mut chunk = vec![0u8; (header_len.min(1 << 20)) as usize];
        while (bytes.len() as u64) < header_len {
            let want = (header_len - bytes.len() as u64).min(chunk.len() as u64) as usize;
            let (n, _) = fp.read_bytes(&mut chunk[..want]);
            bytes.extend_from_slice(&chunk[..n]);
            if n < want {
                break;
            }
        }
        drop(chunk);
        let mut text = Text {
            bytes,
            len: header_len,
            reached_missing: false,
        };
        // step 5
        let total = 6 + 2 + len_size as u64 + header_len;
        if !total.is_multiple_of(16) {
            let skip = 16 - total % 16;
            if self.mode().reproduce() {
                self.note(
                    &FS_213,
                    format!(
                        "{skip} bytes after a header that ends at byte {total} skipped to the next multiple of 16, as in FreeSurfer"
                    ),
                );
                let mut pad = [0u8; 16];
                let _ = fp.read_bytes(&mut pad[..skip as usize]);
            } else {
                self.note(
                    &FS_213,
                    format!(
                        "the data read right after a header that ends at byte {total}, as NumPy reads it (FreeSurfer skips {skip} bytes to the next multiple of 16)"
                    ),
                );
            }
        }
        // step 6
        let mut dict = Dict::default();
        let finished = self.npy_parse(&mut text, &mut dict, &shown)?;
        if text.reached_missing {
            self.note(
                &FS_202,
                format!(
                    "the header's bytes past the file's end ({} of {header_len} given) read as zeros (FreeSurfer: memory contents)",
                    text.bytes.len()
                ),
            );
        }
        if !finished {
            self.note(
                &FS_203,
                "the header's parse stopped at the header's end (FreeSurfer reads past it: a crash or values from memory contents)",
            );
        }
        // step 7
        if dict.shape.len == 0 {
            self.note(
                &FS_205,
                "a header without a shape refused (FreeSurfer crashes)",
            );
            self.note(
                &FS_207,
                "a header without a shape refused (FreeSurfer crashes)",
            );
            self.put_out(format!("Error {shown}: npy header has no shape\n").as_bytes());
            return Err(Stop::Exit(1));
        }
        let (order, kind, size) = match dict.descr {
            Some(d) => d,
            None if self.mode().reproduce() => {
                self.note(
                    &FS_207,
                    "a header without descr read with the byte order, kind and size 0 (FreeSurfer: memory contents)",
                );
                (0, 0, 0)
            }
            None => {
                self.note(
                    &FS_207,
                    "a header without descr refused (FreeSurfer takes the type from memory contents)",
                );
                self.put_out(format!("Error {shown}: npy header has no descr\n").as_bytes());
                return Err(Stop::Exit(1));
            }
        };
        let fortran = match dict.fortran {
            Some(f) => f,
            None if self.mode().reproduce() => {
                self.note(
                    &FS_207,
                    "a header without fortran_order read in C order (FreeSurfer: memory contents)",
                );
                false
            }
            None => {
                self.note(
                    &FS_207,
                    "a header without fortran_order refused (FreeSurfer takes the order from memory contents)",
                );
                self.put_out(
                    format!("Error {shown}: npy header has no fortran_order\n").as_bytes(),
                );
                return Err(Stop::Exit(1));
            }
        };
        // step 8
        if verbose {
            let mut v = Vec::new();
            v.extend_from_slice(b"archendian : < (little endian)\n");
            v.extend_from_slice(format!("NPY version: {major}.{minor}\n").as_bytes());
            v.extend_from_slice(format!("NPY header_len: {header_len}\n").as_bytes());
            v.extend_from_slice(b"NPY dict.descr : ");
            v.push(order);
            v.push(kind);
            v.extend_from_slice(format!("{size}\n").as_bytes());
            v.extend_from_slice(
                format!(
                    "NPY dict.fortran_order: {}\n",
                    if fortran { "True" } else { "False" }
                )
                .as_bytes(),
            );
            v.extend_from_slice(b"NPY dict.shape: {");
            for e in dict.shape.elements() {
                v.extend_from_slice(format!(" {e}, ").as_bytes());
            }
            v.extend_from_slice(b"}\n");
            self.put_out(&v);
        }
        // step 9
        let mut ext = dict.shape;
        let all_ones = ext.elements().iter().all(|&e| e == 1);
        if all_ones {
            self.note(
                &FS_205,
                format!(
                    "an array whose {} extents are all 1 kept as one extent of 1 (FreeSurfer crashes)",
                    ext.len
                ),
            );
        }
        let mut squeezed = false;
        while ext.len > 1 && ext.get(ext.len - 1) == 1 {
            ext.pop();
            squeezed = true;
        }
        while ext.len > 1 && ext.get(0) == 1 {
            ext.erase_first();
            squeezed = true;
        }
        let swap = order != NPY_MACHINE_ORDER;
        // step 10
        if verbose {
            let mut v = format!(
                "NPY shape dimension: {} ({}) ( ",
                ext.len,
                if squeezed { "squeezed" } else { "" }
            );
            for e in ext.elements() {
                v.push_str(&format!("{e}, "));
            }
            v.push_str(")\n");
            v.push_str(if swap {
                "Data is in different endian. Need to swap bytes\n"
            } else {
                "Data is in same endian\n"
            });
            self.put_out(v.as_bytes());
        }
        // step 11
        if ext.len > 4 {
            self.put_out(
                format!(
                    "numpy file contains {}D data. Cannot fit them in MRI structure.\n",
                    ext.len
                )
                .as_bytes(),
            );
            return Err(Stop::Exit(1));
        }
        // step 12
        let mri_type = match npy_type(kind, size) {
            Some(t) => t,
            None => {
                let mut v = b"WARN: !!! unsupported __dtype_char=".to_vec();
                v.push(kind);
                if matches!(kind, b'f' | b'i' | b'u') {
                    v.extend_from_slice(format!(", __dtype_len={size}\n").as_bytes());
                } else {
                    v.extend_from_slice(b"!!!\n");
                }
                self.put_out(&v);
                -1
            }
        };
        // step 13
        let dims = self.npy_extents(&ext);
        let [w, h, d, frames] = dims;
        let mut mri = self.npy_volume(&ext, dims, mri_type)?;
        if verbose {
            self.put_out(
                format!(
                    "MRI dimensions: {w} x {h} x {d} x {frames}\n          type: {} ({mri_type})\n",
                    type_name(mri_type)
                )
                .as_bytes(),
            );
        }
        // step 14
        let want = npy_slice_bytes(size, w, h);
        if want >= 1 << 31 {
            self.note(
                &FS_211,
                format!(
                    "a slice of {want} bytes counted in 64 bits (FreeSurfer's 32-bit count reads it wrongly)"
                ),
            );
        }
        if swap && size == 8 {
            if self.mode().reproduce() {
                self.note(
                    &FS_208,
                    "the 8-byte items of another byte order reversed in 4-byte halves, as in FreeSurfer",
                );
            } else {
                self.note(
                    &FS_208,
                    "the 8-byte items of another byte order reversed whole (FreeSurfer reverses 4-byte halves: every value wrong)",
                );
            }
        }
        let slices = i64::from(d.max(0)) * i64::from(frames.max(0));
        let slice_bytes = mri.vox_per_slice.wrapping_mul(mri.bytes_per_vox);
        let mut read = 0u64;
        let mut expected = 0u64;
        let halves = self.mode().reproduce();
        if let Some(vox) = mri.voxels.as_mut() {
            for s in 0..slices as u64 {
                expected = expected.saturating_add(want);
                let off = s.saturating_mul(slice_bytes);
                let start = usize::try_from(off).unwrap_or(usize::MAX).min(vox.len());
                let end = usize::try_from(off.saturating_add(want))
                    .unwrap_or(usize::MAX)
                    .min(vox.len());
                let (n, _) = fp.read_bytes(&mut vox[start..end]);
                read += n as u64;
                if swap {
                    swap_items(&mut vox[start..end], size, halves);
                }
            }
        }
        if verbose {
            self.put_out(format!("{read} bytes read\n").as_bytes());
        }
        if read < expected {
            if self.mode().reproduce() {
                self.note(
                    &FS_212,
                    format!(
                        "{read} bytes of data for an array of {expected}: the rest left 0 silently, as in FreeSurfer"
                    ),
                );
            } else {
                self.note(
                    &FS_212,
                    format!(
                        "{read} bytes of data for an array of {expected} refused (FreeSurfer leaves the rest 0 silently)"
                    ),
                );
                self.put_out(
                    format!("Error {shown}: {read} bytes of data read, {expected} expected\n")
                        .as_bytes(),
                );
                return Err(Stop::Exit(1));
            }
        }
        drop(fp);
        // step 15
        if fortran {
            return Ok(Some(mri));
        }
        if npy_type(kind, size).is_none() {
            self.put_out(b"Unsupported datatype, no array contiguous reordering\n");
            return Ok(None);
        }
        self.put_out(b"array contiguous reordering ...\n");
        let mut out = self.npy_volume(&ext, dims, mri_type)?;
        let bpv = mri.bytes_per_vox as usize;
        let [w, h, d, f] = dims.map(|e| e.max(0) as u64);
        if let (Some(src), Some(dst)) = (mri.voxels.as_ref(), out.voxels.as_mut()) {
            let mut lines = Vec::new();
            let mut n = 0u64;
            for l in 0..f {
                for k in 0..d {
                    for j in 0..h {
                        for i in 0..w {
                            let item = l + f * (k + d * (j + h * i));
                            let from = (item as usize) * bpv;
                            let to = (n as usize) * bpv;
                            if from + bpv <= src.len() && to + bpv <= dst.len() {
                                dst[to..to + bpv].copy_from_slice(&src[from..from + bpv]);
                            }
                            if verbose {
                                lines.extend_from_slice(
                                    format!(
                                        "memcpy({}, {}, {bpv})\n      offset_voxel = {item}, offset_bytes = {}\n",
                                        c_pointer(from as u64),
                                        c_pointer(to as u64),
                                        from
                                    )
                                    .as_bytes(),
                                );
                            }
                            n += 1;
                        }
                    }
                }
            }
            if verbose && n > 0 {
                self.note(
                    &FS_209,
                    "the reorder's lines print the voxels' byte offsets in the two volumes (FreeSurfer: their memory addresses, which differ from run to run)",
                );
                self.put_out(&lines);
            }
        }
        Ok(Some(out))
    }

    /// The width, height, depth and frames of a volume made from the list of extents (§20 step
    /// 13; FS-206 for fewer than 3).
    fn npy_extents(&mut self, ext: &Extents) -> [i32; 4] {
        let mut dims = [1i32; 4];
        let mut memory = false;
        for (i, dim) in dims.iter_mut().enumerate().take(3) {
            if i < ext.len {
                *dim = ext.get(i);
            } else if self.mode().reproduce() {
                *dim = match ext.past(i) {
                    Some(v) => v,
                    None => {
                        memory = true;
                        0
                    }
                };
            }
        }
        dims[3] = if ext.len == 4 { ext.get(3) } else { 1 };
        if ext.len < 3 {
            if !self.mode().reproduce() {
                self.note(
                    &FS_206,
                    format!(
                        "a volume of {} extents: the missing ones 1 (FreeSurfer reads them from memory)",
                        ext.len
                    ),
                );
            } else if memory {
                self.note(
                    &FS_206,
                    format!(
                        "a volume of {} extents: those past the list's written places read as 0 (FreeSurfer: memory contents)",
                        ext.len
                    ),
                );
            } else {
                self.note(
                    &FS_206,
                    format!(
                        "a volume of {} extents: the missing ones read from the list's places, as in FreeSurfer",
                        ext.len
                    ),
                );
            }
        }
        dims
    }

    /// A volume made from the list of extents (§20 step 13): the shape messages of the list's
    /// elements, then `specs/freesurfer-mri.md` §4's allocation with voxels from its step 2.
    fn npy_volume(&mut self, ext: &Extents, dims: [i32; 4], kind: i32) -> Result<Mri, Stop> {
        if ext.len != 3 && ext.len != 4 {
            self.put_out(
                format!(
                    "MRI::Shape::Shape(): volume must be 3D or 4D (provided shape has {} dimensions)\n",
                    ext.len
                )
                .as_bytes(),
            );
        }
        self.shape_messages(&ext.elements());
        let [w, h, d, f] = dims;
        self.mri_alloc_after_shape(w, h, d, kind, f, true)
    }

    /// Step 6: the dictionary's parse; `Ok(false)` when it stopped at the header's end (FS-203).
    fn npy_parse(&mut self, t: &mut Text, dict: &mut Dict, shown: &str) -> Result<bool, Stop> {
        let mut pos = 0u64;
        loop {
            let Some(c) = t.at(pos) else {
                return Ok(false);
            };
            match c {
                b'\n' => return Ok(true),
                b'{' | b'}' | b',' | b' ' => {
                    pos += 1;
                    continue;
                }
                _ => {}
            }
            let start = pos;
            let Some(e) = t.find(start, |b| b == b':' || b == b'\n') else {
                return Ok(false);
            };
            if t.at(e) == Some(b'\n') {
                pos = e + 1;
                continue;
            }
            t.clear(e);
            let Some(v) = t.find(e + 1, |b| b != b' ') else {
                return Ok(false);
            };
            pos = v;
            let key = t.cstr(start, e);
            match key.as_slice() {
                b"'descr'" => {
                    // the opening quote skipped; the byte order, the kind, the size's digits
                    let (Some(o), Some(k)) = (t.at(pos + 1), t.at(pos + 2)) else {
                        return Ok(false);
                    };
                    let (size, after) = if t.at(pos + 3).is_some_and(|b| b.is_ascii_digit()) {
                        t.digits(pos + 3)
                    } else {
                        (0, if pos + 3 < t.len { Some(pos + 3) } else { None })
                    };
                    let Some(after) = after else {
                        return Ok(false);
                    };
                    t.clear(after);
                    dict.descr = Some((o, k, size));
                    pos = after;
                }
                b"'fortran_order'" => {
                    let Some(comma) = t.find(pos, |b| b == b',') else {
                        return Ok(false);
                    };
                    let value = t.cstr(pos, comma);
                    t.clear(comma);
                    dict.fortran = Some(match value.as_slice() {
                        b"False" => false,
                        b"True" => true,
                        _ => {
                            let shown_value = String::from_utf8_lossy(&value).into_owned();
                            if self.mode().reproduce() {
                                self.note(
                                    &FS_210,
                                    format!(
                                        "fortran_order {shown_value:?} taken as Fortran order, as in FreeSurfer"
                                    ),
                                );
                                true
                            } else {
                                self.note(
                                    &FS_210,
                                    format!(
                                        "fortran_order {shown_value:?} refused (FreeSurfer takes it as Fortran order)"
                                    ),
                                );
                                let mut m =
                                    format!("Error {shown}: npy header's fortran_order is ")
                                        .into_bytes();
                                m.extend_from_slice(&value);
                                m.extend_from_slice(b", not True or False\n");
                                self.put_out(&m);
                                return Err(Stop::Exit(1));
                            }
                        }
                    });
                    pos = comma;
                }
                b"'shape'" => {
                    let Some(first) = t.find(pos, |b| b.is_ascii_digit()) else {
                        return Ok(false);
                    };
                    let mut from = first;
                    loop {
                        let Some(sep) = t.find(from, |b| b == b',' || b == b')') else {
                            return Ok(false);
                        };
                        let close = t.at(sep) == Some(b')');
                        let digit =
                            (from..sep).find(|&i| t.at(i).is_some_and(|b| b.is_ascii_digit()));
                        match digit {
                            Some(dg) => {
                                let (v, _) = t.digits(dg);
                                dict.shape.push(v);
                            }
                            None => self.note(
                                &FS_204,
                                "a shape element without digits skipped (FreeSurfer crashes)",
                            ),
                        }
                        t.clear(sep);
                        if close {
                            pos = sep;
                            break;
                        }
                        from = sep + 1;
                    }
                }
                _ => {}
            }
            pos += 1;
        }
    }
}
