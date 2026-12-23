// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's tags on C streams and znz files (§11) and the matrix tags (§12): a 32-bit tag
//! number, usually a 64-bit data length, then the data; the readers with §17.1's memory (a
//! length the file cuts after the tag number takes the tag number's bytes, `reproduce`), the skips
//! that read what the file holds (FS-177, FS-178), the 4 x 4 matrix's text (FS-179 to FS-181) and
//! the command line (FS-182).

use larmorx_core::defects::{FS_49, FS_167, FS_177, FS_178, FS_179, FS_180, FS_181, FS_182};

use super::cstream::CFile;
use super::errno::ENOMEM;
use super::slots::Slots;
use super::znz::ZnzFile;
use crate::clib::printf::sprintf_f64;
use crate::maths::matrix::{MATRIX_REAL, Matrix};
use crate::maths::mfiles::{CStream, Call};
use crate::process::{Process, Stop, codes};
use crate::sse;

/// The tag numbers (§11).
pub mod tag {
    pub const OLD_COLORTABLE: i32 = 1;
    pub const OLD_USEREALRAS: i32 = 2;
    pub const CMDLINE: i32 = 3;
    pub const USEREALRAS: i32 = 4;
    pub const DOF: i32 = 7;
    pub const RAS_XFORM: i32 = 8;
    pub const RAS_XFORM_EXTRA: i32 = 9;
    pub const GCAMORPH_GEOM: i32 = 10;
    pub const GCAMORPH_TYPE: i32 = 11;
    pub const GCAMORPH_LABELS: i32 = 12;
    pub const GCAMORPH_META: i32 = 13;
    pub const GCAMORPH_AFFINE: i32 = 14;
    pub const GCAMORPH_GEOM_PLUSSHEAR: i32 = 15;
    pub const OLD_SURF_GEOM: i32 = 20;
    pub const SURF_DATASPACE: i32 = 22;
    pub const SURF_MATRIXDATA: i32 = 23;
    pub const SURF_TRANSFORMEDSPACE: i32 = 24;
    pub const OLD_MGH_XFORM: i32 = 30;
    pub const MGH_XFORM: i32 = 31;
    pub const GROUP_AVG_SURFACE_AREA: i32 = 32;
    pub const AUTO_ALIGN: i32 = 33;
    pub const SCALAR_DOUBLE: i32 = 40;
    pub const PEDIR: i32 = 41;
    pub const MRI_FRAME: i32 = 42;
    pub const FIELDSTRENGTH: i32 = 43;
    pub const ORIG_RAS2VOX: i32 = 44;
    pub const SCAN_PARAMETERS: i32 = 45;
    pub const END_NIIHDREXTENSION: i32 = -1;
}

/// The bytes of a matrix tag in an `.mgz` (§12).
pub const MATRIX_TAG_BYTES: usize = 1600;

/// The size of the pieces a skip reads (it never holds the whole length: FS-178).
const PIECE: usize = 1 << 20;
/// The bytes a program can address on Linux x86-64, and the `errno` of a read into more.
const ADDRESS_SPACE: u64 = 1 << 47;
pub(crate) const EFAULT: i32 = 14;

/// What a skip reads from.
pub(crate) enum Src<'a> {
    C(&'a mut CFile),
    Znz(&'a mut ZnzFile),
}

/// A tag's length that cannot be allocated anywhere: 1 TiB (a flipped bit of its number's upper bytes gives more).
const NO_MEMORY_HOLDS: i64 = 1 << 40;

impl Process {
    // ---- §11: the tag starts ------------------------------------------------------------------

    /// `TAGreadStart(fp, &len)`: the tag number, then its length (tag 30: the 32-bit number that
    /// follows minus 1; tags 20, 2 and 1: none, 0; any other the 64-bit length); 0, `len` left,
    /// when the tag number's read sets the end-of-file flag.
    pub fn tag_read_start(&mut self, fp: &mut CFile, len: &mut i64) -> i32 {
        let mut s = Slots::new();
        let Some(t) = self.tag_number(fp, &mut s) else {
            return 0;
        };
        match t {
            tag::OLD_MGH_XFORM => {
                *len = i64::from(self.fread_int_in(fp, &mut s, &FS_49)) - 1;
            }
            tag::OLD_SURF_GEOM | tag::OLD_USEREALRAS | tag::OLD_COLORTABLE => *len = 0,
            _ => *len = self.fread_long_in(fp, &mut s, &FS_167),
        }
        t
    }

    /// `znzTAGreadStart(fp, &len, tagwithzerolen)`: 0 (nothing read, `len` left) at the end of
    /// the file; the tag number (0 when the file is then at its end); `len` 0 for the tag
    /// `tagwithzerolen` (other than 0) and the tags 1, 2, 10, 11, 12 and 20; tag 30 as
    /// [`Process::tag_read_start`]; any other the 64-bit length.
    pub fn znz_tag_read_start(
        &mut self,
        fp: &mut ZnzFile,
        len: &mut i64,
        tagwithzerolen: i32,
    ) -> i32 {
        let mut s = Slots::new();
        self.znz_tag_read_start_in(fp, len, tagwithzerolen, false, &mut s)
    }

    /// [`Process::znz_tag_read_start`] with the run's memory; `all_long`: every tag has its 64-bit
    /// length, read before `tagwithzerolen` is considered (FreeSurfer's NIfTI extension).
    pub(crate) fn znz_tag_read_start_in(
        &mut self,
        fp: &mut ZnzFile,
        len: &mut i64,
        tagwithzerolen: i32,
        all_long: bool,
        s: &mut Slots,
    ) -> i32 {
        if fp.eof() {
            return 0;
        }
        let Some(t) = self.znz_tag_number(fp, s) else {
            return 0;
        };
        if all_long {
            // the extension's tags all have their length: `tagwithzerolen` changes nothing
            *len = self.znzread_long_in(fp, s, &FS_167);
            return t;
        }
        if tagwithzerolen != 0 && tagwithzerolen == t {
            *len = 0;
            return t;
        }
        match t {
            tag::OLD_COLORTABLE
            | tag::OLD_USEREALRAS
            | tag::GCAMORPH_GEOM
            | tag::GCAMORPH_TYPE
            | tag::GCAMORPH_LABELS
            | tag::OLD_SURF_GEOM => *len = 0,
            tag::OLD_MGH_XFORM => *len = i64::from(self.znzread_int_in(fp, s, &FS_167)) - 1,
            _ => *len = self.znzread_long_in(fp, s, &FS_167),
        }
        t
    }

    // ---- §11: skips and data -----------------------------------------------------------------

    /// The bytes a skip reads, in pieces (never the whole length at once): the count as C's `int`
    /// (-1 for a compressed file's error) and whether the file held fewer than `len` bytes.
    pub(crate) fn skip_bytes(&mut self, src: Src<'_>, len: u64) -> (i32, bool) {
        let mut piece = match &src {
            Src::Znz(ZnzFile::Compressed(_)) => Vec::new(),
            _ => vec![0u8; (len as usize).clamp(1, PIECE)],
        };
        let mut total: u64 = 0;
        let mut rest = len;
        let mut src = src;
        while rest > 0 {
            let want = (rest as usize).min(PIECE);
            let got = match &mut src {
                Src::C(f) => {
                    let (got, e) = f.read_bytes(&mut piece[..want]);
                    if let Some(e) = e {
                        self.errno = e;
                    }
                    got as i64
                }
                Src::Znz(z) => {
                    let (n, e) = match z {
                        ZnzFile::Compressed(g) => {
                            let n = g.pass(want);
                            (n, g.take_errno())
                        }
                        z => z.read(&mut piece[..want], 1, want),
                    };
                    if let Some(e) = e {
                        self.errno = e;
                    }
                    if n < 0 {
                        return (-1, true);
                    }
                    i64::from(n)
                }
            };
            total += got as u64;
            rest -= got as u64;
            if (got as usize) < want {
                break;
            }
        }
        (total as i32, total < len)
    }

    /// The end of a skip whose length cannot be allocated (a negative one): the line of `errno`
    /// 12, then `<who>: tag=<tag>, failed to calloc <n> bytes!` and status 254. FS-177: the
    /// length itself by default, its low 32 bits as an unsigned number with `reproduce`.
    pub(crate) fn skip_failed(&mut self, who: &str, tag_text: &str, len: i64) -> Stop {
        let low = len as u32;
        let shown = if self.mode().reproduce() {
            self.note(
                &FS_177,
                format!("{who}'s message shows the length {len} as its low 32 bits, {low}"),
            );
            low.to_string()
        } else {
            self.note(
                &FS_177,
                format!(
                    "{who}'s message shows the length {len} (FreeSurfer: its low 32 bits, {low})"
                ),
            );
            len.to_string()
        };
        self.errno = ENOMEM;
        let msg = format!("{who}: tag={tag_text}, failed to calloc {shown} bytes!\n");
        match self.error_exit(codes::NO_MEMORY, msg.as_bytes()) {
            Err(s) => s,
            Ok(()) => Stop::Exit(254),
        }
    }

    /// A skip of `len` bytes (§11, §17): the count; a negative length ends the program; FS-178
    /// noted where the file held fewer bytes than the length.
    pub(crate) fn skip_len(
        &mut self,
        src: Src<'_>,
        who: &str,
        tag_text: &str,
        len: i64,
    ) -> Result<i32, Stop> {
        // a length no machine holds ends FreeSurfer on every one, as a negative one does; between what the file
        // holds and that, the machine decides (FS-178)
        if !(0..NO_MEMORY_HOLDS).contains(&len) {
            return Err(self.skip_failed(who, tag_text, len));
        }
        let (n, short) = self.skip_bytes(src, len as u64);
        if short {
            self.note(
                &FS_178,
                format!("{who}: a length of {len} read as the bytes the file held, without allocating it (FreeSurfer allocates the whole length first)"),
            );
        }
        Ok(n)
    }

    /// `TAGskip(fp, tag, len)`: reads `len` bytes and drops them; the count.
    pub fn tag_skip(&mut self, fp: &mut CFile, t: i32, len: i64) -> Result<i32, Stop> {
        self.skip_len(Src::C(fp), "TAGskip", &t.to_string(), len)
    }

    /// `znzTAGskip(fp, tag, len)`: as [`Process::tag_skip`] on a znz file.
    pub fn znz_tag_skip(&mut self, fp: &mut ZnzFile, t: i32, len: i64) -> Result<i32, Stop> {
        self.skip_len(Src::Znz(fp), "znzTAGskip", &t.to_string(), len)
    }

    /// `TAGread(fp, buf, len)`: `len` bytes into `buf` (a negative length: to the end of the
    /// file), those beyond `buf` read and dropped; 0.
    pub fn tag_read(&mut self, fp: &mut CFile, buf: &mut [u8], len: i64) -> i32 {
        let want = if len < 0 { u64::MAX } else { len as u64 };
        let first = (want.min(buf.len() as u64)) as usize;
        let (got, e) = fp.read_bytes(&mut buf[..first]);
        if let Some(e) = e {
            self.errno = e;
            return 0;
        }
        let mut cut = got < first;
        if !cut && want > first as u64 {
            cut = self.skip_bytes(Src::C(fp), want - first as u64).1;
        }
        if want >= ADDRESS_SPACE {
            // the system refuses a read past the address space (observed: the error flag and EFAULT)
            fp.refuse();
            self.errno = EFAULT;
        } else if cut {
            self.note(
                &FS_178,
                format!(
                    "TAGread: the file held fewer than the {len} bytes of a tag: those it held (FreeSurfer's read of a length beyond its memory fails)"
                ),
            );
        }
        0
    }

    // ---- §11: the writers ----------------------------------------------------------------------

    /// `TAGwriteStart(fp, tag, &here, len)`: the tag number, `here` the position after it, the
    /// 64-bit length (FS-176); 0.
    pub fn tag_write_start(&mut self, fp: &mut CFile, t: i32, here: &mut i64, len: i64) -> i32 {
        self.fwrite_int(t, fp);
        *here = fp.ftell();
        self.fwrite_long(len, fp);
        0
    }

    /// `TAGwriteEnd(fp, there)`: nothing; 0.
    pub fn tag_write_end(&mut self, _fp: &mut CFile, _there: i64) -> i32 {
        0
    }

    /// `TAGwrite(fp, tag, buf, len)`: the start, `len` bytes of `buf`, the end; 0.
    pub fn tag_write(&mut self, fp: &mut CFile, t: i32, buf: &[u8], len: i64) -> i32 {
        let mut here = 0;
        self.tag_write_start(fp, t, &mut here, len);
        let n = (len.max(0) as usize).min(buf.len());
        let (_, e) = fp.fwrite(&buf[..n], 1, n);
        if let Some(e) = e {
            self.errno = e;
        }
        self.tag_write_end(fp, here);
        0
    }

    /// `znzTAGwriteStart(fp, tag, &here, len)`: as [`Process::tag_write_start`] (`here` a
    /// compressed file's uncompressed position); 0.
    pub fn znz_tag_write_start(
        &mut self,
        fp: &mut ZnzFile,
        t: i32,
        here: &mut i64,
        len: i64,
    ) -> i32 {
        self.znzwrite_int(t, fp);
        *here = fp.tell();
        self.znzwrite_long(len, fp);
        0
    }

    /// `znzTAGwriteEnd(fp, there)`: nothing; 0.
    pub fn znz_tag_write_end(&mut self, _fp: &mut ZnzFile, _there: i64) -> i32 {
        0
    }

    /// `TAGmakeCommandLineString(argc, argv, line)`: each argument followed by one space; 0.
    /// FS-182 noted when the line and its NUL pass the caller's `space` (kept whole).
    pub fn tag_make_command_line_string(
        &mut self,
        args: &[Vec<u8>],
        space: usize,
    ) -> (i32, Vec<u8>) {
        let mut line = Vec::new();
        for a in args {
            let end = a.iter().position(|&b| b == 0).unwrap_or(a.len());
            line.extend_from_slice(&a[..end]);
            line.push(b' ');
        }
        if line.len() + 1 > space {
            self.note(
                &FS_182,
                format!(
                    "the command line of {} bytes kept whole (the caller has {space})",
                    line.len()
                ),
            );
        }
        (0, line)
    }

    // ---- §12: the matrix tags --------------------------------------------------------------------

    /// The text of a 4 x 4 matrix: `Matrix` and its first four rows' first four elements, each as
    /// one space and `%10lf`; FS-181: an element outside a smaller matrix is 0 (noted).
    pub fn matrix_tag_text(&mut self, m: &Matrix) -> Vec<u8> {
        let mut t = b"Matrix".to_vec();
        let mut outside = false;
        for r in 1..=4 {
            for c in 1..=4 {
                let v = if r <= m.rows && c <= m.cols {
                    m.at(r, c)
                } else {
                    outside = true;
                    0.0
                };
                t.push(b' ');
                t.extend_from_slice(&sprintf_f64(b"%10f", sse::widen(v)));
            }
        }
        if outside {
            self.note(
                &FS_181,
                format!(
                    "a {} x {} matrix written as a 4 x 4 with 0 outside it (FreeSurfer reads beyond it)",
                    m.rows, m.cols
                ),
            );
        }
        t
    }

    /// `TAGwriteMatrix(fp, M, tag)`: [`Process::tag_write_start`] with the text's length, then the
    /// text; 0.
    pub fn tag_write_matrix(&mut self, fp: &mut CFile, m: &Matrix, t: i32) -> i32 {
        let text = self.matrix_tag_text(m);
        let mut here = 0;
        self.tag_write_start(fp, t, &mut here, text.len() as i64);
        let (_, e) = fp.fwrite(&text, 1, text.len());
        if let Some(e) = e {
            self.errno = e;
        }
        0
    }

    /// The 1,600 bytes of an `.mgz`'s matrix tag: the text, then zeros.
    pub fn matrix_tag_bytes(&mut self, m: &Matrix) -> Vec<u8> {
        let mut b = self.matrix_tag_text(m);
        b.resize(MATRIX_TAG_BYTES, 0);
        b
    }

    /// `znzWriteMatrix(fp, M, tag)`: [`Process::znz_tag_write_start`] with 1,600, then the text
    /// and zeros; 0.
    pub fn znz_write_matrix(&mut self, fp: &mut ZnzFile, m: &Matrix, t: i32) -> i32 {
        let b = self.matrix_tag_bytes(m);
        let mut here = 0;
        self.znz_tag_write_start(fp, t, &mut here, MATRIX_TAG_BYTES as i64);
        let (_, e) = fp.write(&b, 1, b.len());
        if let Some(e) = e {
            self.errno = e;
        }
        0
    }

    /// `TAGreadMatrix(fp)`: a 4 x 4 of zeros; one `fscanf("%s")` (the word dropped) and 16
    /// `fscanf("%f")` calls row by row, each leaving its element 0 when it fails. FS-179: a word of
    /// 1,600 bytes or more read whole (noted).
    pub fn tag_read_matrix(&mut self, fp: &mut CFile) -> Matrix {
        let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
        if fp.is_dir() {
            // every call's read fails (EISDIR), setting the error flag
            for _ in 0..17 {
                let (_, e) = fp.read_bytes(&mut [0u8; 1]);
                if let Some(e) = e {
                    self.errno = e;
                }
            }
            return m;
        }
        let start = fp.ftell() as u64;
        let (rest, e) = fp.read_rest();
        let mut s = CStream::new(rest);
        if let Some(word) = Call::new().s(self, &mut s, None)
            && word.len() >= 1600
        {
            self.note(
                &FS_179,
                format!("a matrix text's first word of {} bytes read whole (FreeSurfer's buffer holds 1,600)", word.len()),
            );
        }
        for k in 0..16 {
            if let Some(v) = Call::new().f(self, &mut s) {
                m.set(k / 4 + 1, k % 4 + 1, v);
            }
        }
        let eof = s.pos >= s.bytes.len();
        if let Some(e) = e {
            self.errno = e;
        }
        let _ = fp.reposition(start + s.pos as u64, eof);
        m
    }

    /// The scan of an `.mgz`'s matrix text (`znzReadMatrix`, `FStagsIO::read_matrix`): `bytes`
    /// the bytes read (1,600 at most), the text up to their first NUL, `sscanf(text, "%s %f ...
    /// %f")` into a 4 x 4 of zeros until a conversion fails. FS-179: a first word of 100 bytes or
    /// more; FS-180: no NUL in the bytes and the scan reached their end (ended there).
    pub(crate) fn scan_matrix_text(&mut self, bytes: &[u8]) -> Matrix {
        let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
        let nul = bytes.iter().position(|&b| b == 0);
        let text = &bytes[..nul.unwrap_or(bytes.len())];
        let mut s = CStream::new(text.to_vec());
        let mut call = Call::new();
        if let Some(word) = call.s(self, &mut s, None) {
            if word.len() >= 100 {
                self.note(
                    &FS_179,
                    format!("a matrix text's first word of {} bytes read whole (FreeSurfer's buffer holds 100)", word.len()),
                );
            }
            for k in 0..16 {
                match call.f(self, &mut s) {
                    Some(v) => m.set(k / 4 + 1, k % 4 + 1, v),
                    None => break,
                }
            }
        }
        if nul.is_none() && s.pos >= s.bytes.len() {
            self.note(
                &FS_180,
                format!("a matrix text of {} bytes without NUL ended at them (FreeSurfer's scan reads on into memory)", bytes.len()),
            );
        }
        m
    }

    /// `znzReadMatrix(fp)`: [`Process::znz_tag_read_start`] (its tag and length unused), 1,600
    /// bytes read (fewer at the end of the file) and scanned ([`Process::scan_matrix_text`]).
    pub fn znz_read_matrix(&mut self, fp: &mut ZnzFile) -> Matrix {
        let mut len = 0;
        self.znz_tag_read_start(fp, &mut len, 0);
        let b = self.read_matrix_bytes(fp);
        self.scan_matrix_text(&b)
    }

    /// The 1,600 bytes of a matrix tag, fewer at the end of the file.
    pub(crate) fn read_matrix_bytes(&mut self, fp: &mut ZnzFile) -> Vec<u8> {
        let mut b = vec![0u8; MATRIX_TAG_BYTES];
        let (_, got, e) = fp.read_copied(&mut b, 1, MATRIX_TAG_BYTES);
        if let Some(e) = e {
            self.errno = e;
        }
        b.truncate(got);
        b
    }
}
