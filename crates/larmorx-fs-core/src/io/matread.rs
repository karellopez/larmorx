// SPDX-License-Identifier: Apache-2.0
//! Reading MATLAB `.mat` files (§37, §38): `MatlabRead` and `MatlabRead2` (a file's first
//! variable, version 4, version 5 and compressed), `MatFileRead`, `ReadMatlabFileContents`,
//! `ReadMatlabFileVariable`, `MLFCprint` and `MLFCfree`. The numbers are read in blocks of whole
//! columns and stored row by row; by default each type in its own size, signedness and byte order
//! (FS-230 to FS-240 corrected), with `reproduce` as FreeSurfer takes them ([`Num`]'s last three
//! forms, and [`fsz`] for a compressed variable).

use larmorx_core::defects::{
    FS_13, FS_230, FS_231, FS_232, FS_233, FS_234, FS_235, FS_236, FS_237, FS_238, FS_239, FS_240,
    FS_241, FS_243, FS_244, FS_245, FS_246, FS_248, FS_1720,
};
use larmorx_core::zlib::{Inflate, Z_BUF_ERROR, Z_DATA_ERROR, Z_NO_FLUSH, Z_OK, Z_STREAM_END};

use super::cstream::CFile;
use super::errno::ENOMEM;
use super::tags::EFAULT;
use crate::maths::matrix::{MATRIX_COMPLEX, MATRIX_REAL, Matrix};
use crate::maths::{Output, Returned};
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};
use crate::sse::{narrow, widen};

/// `MatFileRead`'s data types (§38).
pub const MAT_BYTE: i32 = 0;
pub const MAT_FLOAT: i32 = 4;

/// The diagnostic bit of the readers' step lines (§34).
const DIAG_SHOW: u64 = 0x40;
/// The numbers a file's sizes may ask for (FS-243): 256 MiB, as doubles or as the rows' places.
const MOST_BYTES: i64 = 1 << 28;
/// Bytes read at once (at least a column).
const BLOCK: usize = 1 << 16;

/// Where a variable's bytes come from: the file, or a compressed element's decoded bytes.
enum Src {
    File(CFile),
    Mem(Vec<u8>, usize),
}

impl Src {
    /// The next bytes: how many were there (a failed read's `errno` kept).
    fn get(&mut self, errno: &mut i32, out: &mut [u8]) -> usize {
        match self {
            Src::File(fp) => {
                let (n, e) = fp.read_bytes(out);
                if let Some(e) = e {
                    *errno = e;
                }
                n
            }
            Src::Mem(b, at) => {
                let n = out.len().min(b.len() - *at);
                out[..n].copy_from_slice(&b[*at..*at + n]);
                *at += n;
                n
            }
        }
    }

    fn place(&self) -> usize {
        match self {
            Src::File(fp) => fp.ftell() as usize,
            Src::Mem(_, at) => *at,
        }
    }

    /// Goes to place `at` (decoded bytes: their end when there are fewer).
    fn seek(&mut self, at: usize) {
        match self {
            Src::File(fp) => {
                let _ = fp.reposition(at as u64, false);
            }
            Src::Mem(b, place) => *place = at.min(b.len()),
        }
    }

    /// Passes over `n` bytes (fewer at the end of the file).
    fn skip(&mut self, errno: &mut i32, n: usize) {
        let mut junk = [0u8; 64];
        let mut left = n;
        while left > 0 {
            let k = left.min(junk.len());
            let got = self.get(errno, &mut junk[..k]);
            left -= got;
            if got < k {
                return;
            }
        }
    }
}

/// How one number of the file is read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Num {
    F64,
    F32,
    I32,
    U32,
    I16,
    U16,
    I8,
    U8,
    /// FreeSurfer's single of the other byte order: converted to a 32-bit integer, then swapped
    /// (FS-234).
    F32AsInt,
    /// FreeSurfer's 32-bit integer read as 8 bytes (FS-232); of the other order its low half,
    /// swapped.
    I32As8,
    /// FreeSurfer's 16-bit number, whose read of 2 bytes counts as a failure (FS-231).
    I16Fails,
}

impl Num {
    fn size(self) -> usize {
        match self {
            Num::F64 | Num::I32As8 => 8,
            Num::F32 | Num::I32 | Num::U32 | Num::F32AsInt => 4,
            Num::I16 | Num::U16 | Num::I16Fails => 2,
            Num::I8 | Num::U8 => 1,
        }
    }
}

/// x86-64's conversion of a double or single to a 32-bit integer (`i32::MIN` beyond its range).
fn to_i32(v: f64) -> i32 {
    if v > -2_147_483_649.0 && v < 2_147_483_648.0 {
        v as i32
    } else {
        i32::MIN
    }
}

fn u32_at(b: &[u8], at: usize, swap: bool) -> u32 {
    let v = u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    if swap { v.swap_bytes() } else { v }
}

/// A block of numbers decoded by `f` from `size` bytes each, in the file's order (column by
/// column from column `col`), and stored row by row.
fn place<const N: usize>(
    b: &[u8],
    rows: usize,
    col: usize,
    count: usize,
    f: impl Fn([u8; N]) -> f64,
    put: &mut impl FnMut(usize, usize, f64),
) {
    let one = |i: usize| -> f64 {
        let mut a = [0u8; N];
        a.copy_from_slice(&b[i * N..i * N + N]);
        f(a)
    };
    let cols = count / rows;
    for r in 0..rows {
        for c in 0..cols {
            put(r, col + c, one(c * rows + r));
        }
    }
    for r in 0..count - cols * rows {
        put(r, col + cols, one(cols * rows + r));
    }
}

/// Reads up to `rows * cols` numbers column by column; the count of whole numbers the file held.
#[allow(clippy::too_many_arguments)]
fn numbers(
    src: &mut Src,
    errno: &mut i32,
    num: Num,
    swap: bool,
    rows: usize,
    cols: usize,
    put: &mut impl FnMut(usize, usize, f64),
) -> usize {
    let size = num.size();
    let total = rows * cols;
    if total == 0 {
        return 0;
    }
    let block_cols = (BLOCK / (rows * size)).clamp(1, 64).min(cols);
    // a column longer than a block is read in pieces of whole numbers
    let piece = if rows * size > 16 * BLOCK {
        16 * BLOCK / size
    } else {
        rows * block_cols
    };
    let mut buf = vec![0u8; piece * size];
    let mut done = 0;
    while done < total {
        let want = if piece < rows {
            piece.min(rows - done % rows)
        } else {
            piece.min(total - done)
        };
        let got = src.get(errno, &mut buf[..want * size]);
        let n = got / size;
        let b = &buf[..n * size];
        let (row0, col0) = (done % rows, done / rows);
        macro_rules! go {
            ($f:expr) => {
                if row0 > 0 || piece < rows {
                    let mut shifted = |_: usize, c: usize, v: f64| put(row0 + c, col0, v);
                    // one row of `n` "columns": the piece's rows
                    place(b, 1, 0, n, $f, &mut shifted)
                } else {
                    place(b, rows, col0, n, $f, put)
                }
            };
        }
        match (num, swap) {
            (Num::F64, false) => go!(f64::from_le_bytes),
            (Num::F64, true) => go!(f64::from_be_bytes),
            (Num::F32, false) => go!(|a| widen(f32::from_le_bytes(a))),
            (Num::F32, true) => go!(|a| widen(f32::from_be_bytes(a))),
            (Num::I32, false) => go!(|a| f64::from(i32::from_le_bytes(a))),
            (Num::I32, true) => go!(|a| f64::from(i32::from_be_bytes(a))),
            (Num::U32, false) => go!(|a| f64::from(u32::from_le_bytes(a))),
            (Num::U32, true) => go!(|a| f64::from(u32::from_be_bytes(a))),
            (Num::I16 | Num::I16Fails, false) => go!(|a| f64::from(i16::from_le_bytes(a))),
            (Num::I16 | Num::I16Fails, true) => go!(|a| f64::from(i16::from_be_bytes(a))),
            (Num::U16, false) => go!(|a| f64::from(u16::from_le_bytes(a))),
            (Num::U16, true) => go!(|a| f64::from(u16::from_be_bytes(a))),
            (Num::I8, _) => go!(|a| f64::from(i8::from_le_bytes(a))),
            (Num::U8, _) => go!(|a| f64::from(u8::from_le_bytes(a))),
            (Num::F32AsInt, _) => go!(|a| {
                let v = to_i32(widen(f32::from_le_bytes(a))).swap_bytes();
                widen(v as f32)
            }),
            (Num::I32As8, false) => go!(|a| i64::from_le_bytes(a) as f64),
            (Num::I32As8, true) => {
                go!(|a: [u8; 8]| { f64::from(i32::from_be_bytes([a[0], a[1], a[2], a[3]])) })
            }
        }
        done += n;
        if n < want {
            break;
        }
    }
    done
}

/// A variable's header as the readers keep it (`MATFILE`'s fields) and how its numbers are read.
#[derive(Clone, Debug, Default)]
struct Head {
    kind: i32,
    rows: i32,
    cols: i32,
    imagf: i32,
    namlen: i32,
    name: Vec<u8>,
    /// Whether the numbers are of the other byte order.
    swap: bool,
    /// A version 5 variable (its element's type is the numbers' type, else version 4's digits).
    v5: bool,
    /// Whether the variable is complex (version 5: the array's flag, by default).
    complex: bool,
    /// The default's version 5 layout: the size the real part's numbers are padded to, the
    /// imaginary part's tag following (`None`: no tag between them).
    pad: Option<usize>,
    /// FreeSurfer's compressed reading: the numbers from fixed places of the decoded bytes.
    places: bool,
}

/// What a numbers' type is read as.
enum Read {
    As(Num),
    /// No reading of this type (the code the message names); `true`: read as bytes all the same.
    Unsupported(i32, bool),
}

/// A structure of `MatFileRead` (§38).
#[derive(Clone, Debug, PartialEq)]
pub struct MatFile {
    pub kind: i32,
    pub mrows: i32,
    pub ncols: i32,
    pub imagf: i32,
    pub namlen: i32,
    pub version: i32,
    pub data: MatData,
}

/// A structure's data.
#[derive(Clone, Debug, PartialEq)]
pub enum MatData {
    None,
    /// `MAT_BYTE`: `rows * cols` bytes, row by row.
    Bytes(Vec<u8>),
    /// `MAT_FLOAT`: `rows * cols` floats, row by row.
    Floats(Vec<f32>),
}

/// The variables of a version 4 file (`MLFC`, §38).
#[derive(Clone, Debug)]
pub struct MatlabContents {
    pub mfile: Vec<u8>,
    pub vars: Vec<(Vec<u8>, Matrix)>,
}

/// The bytes before the first NUL.
fn cstr(b: &[u8]) -> &[u8] {
    super::format::cstr(b)
}

/// Version 4's element code as the readers take it: the type's tens digit, times ten (its sign
/// kept).
fn element_code(kind: i32) -> i32 {
    kind / 10 % 10 * 10
}

impl Process {
    fn mat_verbose(&self) -> bool {
        self.gdiag & DIAG_VERBOSE != 0
    }

    fn mat_steps(&self) -> bool {
        self.gdiag & DIAG_VERBOSE != 0 && self.gdiag & DIAG_SHOW != 0
    }

    fn mat_line(&mut self, on: bool, text: &str) {
        if on {
            self.put_out(text.as_bytes());
        }
    }

    /// A field of 4 bytes: whether the file held it (what it held of it in its place).
    fn mat_word(&mut self, src: &mut Src, w: &mut [u8; 4]) -> bool {
        src.get(&mut self.errno, w) == 4
    }

    /// Version 4's header (§37). `Ok(false)`: it cannot be read, `h` holding the fields read so
    /// far and 0; `last` prints the verbose line about the variable.
    fn mat_head4(&mut self, src: &mut Src, h: &mut Head) -> Result<bool, Stop> {
        let verbose = self.mat_verbose();
        let mut b = [0u8; 20];
        let n = src.get(&mut self.errno, &mut b);
        let word =
            |i: usize| i32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        h.kind = word(0);
        h.rows = word(1);
        h.cols = word(2);
        h.imagf = word(3);
        h.namlen = word(4);
        h.complex = h.imagf != 0;
        if n != 20 {
            let m = format!("matfile: only read {n} bytes of header\n");
            self.error_printf(codes::BAD_FILE, m.as_bytes());
            return Ok(false);
        }
        self.mat_line(verbose, &format!("type = {}\n", h.kind as u32));
        let other = !(0..=999).contains(&h.kind);
        h.swap = other;
        if h.kind != 0 && !other {
            self.note(
                &FS_230,
                if self.mode().reproduce() {
                    "a little-endian matrix that is not of doubles taken for the other byte order, as in FreeSurfer"
                } else {
                    "a little-endian matrix that is not of doubles read in its own byte order"
                },
            );
            h.swap = self.mode().reproduce();
        }
        if h.swap {
            self.mat_line(verbose, "mat file generated with different endian\n");
            for v in [&mut h.kind, &mut h.rows, &mut h.cols, &mut h.namlen] {
                *v = v.swap_bytes();
            }
        }
        self.mat_line(verbose, &format!("after swap, type = {}\n", h.kind as u32));
        let count = h.namlen.wrapping_add(1);
        self.mat_line(
            verbose,
            &format!("MatReadHeader: nitems = 20, namelen={count}\n"),
        );
        if count < 0 {
            let m = format!("matReadHeader: couldn't allocate {count} bytes for name");
            self.errno = ENOMEM;
            self.error_exit(codes::NO_MEMORY, m.as_bytes())?;
            return Ok(false);
        }
        if h.namlen == -1 {
            // no byte is allocated, and the system refuses a read of -1 bytes: only what the stream's buffer held
            // of the file is read (into no memory at all in FreeSurfer)
            let (_, got) = self.mat_name(src, 4096 - 20);
            if got > 24 {
                self.note(
                    &FS_1720,
                    "a variable's name of -1 bytes refused, nothing written past its memory",
                );
            }
            self.errno = EFAULT;
            let m = format!("matfile: only read {got} bytes of name (4294967295 specified)\n");
            self.error_printf(codes::BAD_FILE, m.as_bytes());
            return Ok(false);
        }
        let want = h.namlen.max(0) as usize;
        if want as i64 >= MOST_BYTES {
            self.note(
                &FS_243,
                "a variable's name of more than 256 MiB read as far as the file goes",
            );
        }
        let (name, got) = self.mat_name(src, want);
        h.name = name;
        if got != want {
            let m = format!("matfile: only read {got} bytes of name ({want} specified)\n");
            self.error_printf(codes::BAD_FILE, m.as_bytes());
            return Ok(false);
        }
        Ok(true)
    }

    /// `want` bytes of a name: those the file holds, and their count.
    fn mat_name(&mut self, src: &mut Src, want: usize) -> (Vec<u8>, usize) {
        let mut name = Vec::new();
        let mut piece = [0u8; 4096];
        while name.len() < want {
            let k = (want - name.len()).min(piece.len());
            let got = src.get(&mut self.errno, &mut piece[..k]);
            name.extend_from_slice(&piece[..got]);
            if got < k {
                break;
            }
        }
        let got = name.len();
        (name, got)
    }

    /// The numbers' reading for the header's type in this mode, with the notices of the types
    /// FreeSurfer misreads.
    fn mat_reading(&mut self, h: &Head) -> Read {
        let fs = self.mode().reproduce();
        let (num, code) = if h.v5 {
            let num = match h.kind {
                1 => Some(Num::I8),
                2 => Some(Num::U8),
                3 => Some(Num::I16),
                4 => Some(Num::U16),
                5 => Some(Num::I32),
                6 => Some(Num::U32),
                7 => Some(Num::F32),
                9 => Some(Num::F64),
                _ => None,
            };
            (num, h.kind)
        } else {
            let code = element_code(h.kind);
            let num = match code {
                0 => Some(Num::F64),
                10 => Some(Num::F32),
                20 => Some(Num::I32),
                30 => Some(Num::I16),
                40 => Some(Num::U16),
                50 => Some(Num::U8),
                _ => None,
            };
            (num, code)
        };
        let Some(num) = num else {
            return Read::Unsupported(code, h.v5 && h.kind == 0);
        };
        Read::As(match num {
            Num::I16 | Num::U16 => {
                self.note(
                    &FS_231,
                    if fs {
                        "a matrix of 16-bit integers not read, as in FreeSurfer"
                    } else {
                        "a matrix of 16-bit integers read"
                    },
                );
                if fs { Num::I16Fails } else { num }
            }
            Num::I32 | Num::U32 => {
                self.note(
                    &FS_232,
                    if fs {
                        "32-bit integers read as 8 bytes each, as in FreeSurfer"
                    } else {
                        "32-bit integers read as 4 bytes each"
                    },
                );
                if fs { Num::I32As8 } else { num }
            }
            Num::U8 => {
                self.note(
                    &FS_233,
                    if fs {
                        "unsigned bytes read as signed ones, as in FreeSurfer"
                    } else {
                        "unsigned bytes read as unsigned"
                    },
                );
                if fs { Num::I8 } else { num }
            }
            Num::F32 if h.swap => {
                self.note(
                    &FS_234,
                    if fs {
                        "single-precision numbers of the other byte order converted to integers before their swap, as in FreeSurfer"
                    } else {
                        "single-precision numbers of the other byte order swapped as bytes"
                    },
                );
                if fs { Num::F32AsInt } else { num }
            }
            n => n,
        })
    }

    /// Whether numbers of these sizes may be allocated (§37's sizes, FS-13 and FS-243).
    fn mat_sizes(&mut self, h: &Head) -> bool {
        let (r, c) = (i64::from(h.rows), i64::from(h.cols));
        let negative = r < 0 || c < 0;
        if !negative && (r * 8).max(r.saturating_mul(c).saturating_mul(8)) <= MOST_BYTES {
            return true;
        }
        if negative {
            self.note(
                &FS_13,
                "a matrix of a negative size refused, as a failed allocation",
            );
        } else {
            self.note(
                &FS_243,
                "a matrix of more than 256 MiB of numbers refused, as a failed allocation",
            );
        }
        self.errno = ENOMEM;
        let m = format!("could not allocate {} x {} matrix\n", h.rows, h.cols);
        self.error_printf(codes::BAD_PARM, m.as_bytes());
        false
    }

    /// The numbers of a variable (§37, "The numbers"): `put(part, row, col, value)`.
    fn mat_numbers(
        &mut self,
        src: &mut Src,
        h: &Head,
        mut put: impl FnMut(usize, usize, usize, f64),
    ) {
        if h.places {
            self.mat_places(src, h, put);
            return;
        }
        let fs = self.mode().reproduce();
        let num = match self.mat_reading(h) {
            Read::As(num) => num,
            Read::Unsupported(code, bytes) => {
                let m = format!("unsupported matlab format {code} (unknown)\n");
                self.error_printf(codes::BAD_FILE, m.as_bytes());
                if !bytes {
                    if h.complex {
                        self.mat_no_imag();
                    }
                    return;
                }
                Num::I8
            }
        };
        let (rows, cols) = (h.rows.max(0) as usize, h.cols.max(0) as usize);
        let total = rows * cols;
        let before = |n: usize| (n % rows.max(1), n / rows.max(1));
        let n = if num == Num::I16Fails {
            // a read of 2 bytes counts 2, not 1: a failure; one byte left counts 1
            let mut b = [0u8; 2];
            let mut n = 0;
            if total > 0 && src.get(&mut self.errno, &mut b) == 1 {
                self.note(
                    &FS_245,
                    "a 16-bit number cut by the file's end: its other byte is memory contents (0)",
                );
                let v = i16::from_le_bytes(b);
                put(0, 0, 0, f64::from(if h.swap { v.swap_bytes() } else { v }));
                n = 1;
            }
            n
        } else {
            numbers(
                src,
                &mut self.errno,
                num,
                h.swap,
                rows,
                cols,
                &mut |r, c, v| put(0, r, c, v),
            )
        };
        if n < total {
            let (r, c) = before(n);
            let m = format!("matfile: could not read val[{r}, {c}] from .mat file\n");
            self.error_printf(codes::BAD_FILE, m.as_bytes());
            return;
        }
        if !h.complex {
            return;
        }
        let mut num = num;
        if num != Num::F64 {
            if fs {
                self.mat_no_imag();
                return;
            }
            self.note(
                &FS_235,
                "the imaginary part of a matrix that is not of doubles read in the real part's type",
            );
        }
        if let Some(pad) = h.pad {
            // the real part's padding, then the imaginary part's own tag
            src.skip(&mut self.errno, (pad - total * num.size() % pad) % pad);
            let mut w = [0u8; 4];
            self.mat_word(src, &mut w);
            let t = u32_at(&w, 0, h.swap);
            if t >> 16 == 0 {
                src.skip(&mut self.errno, 4);
            }
            let own = Head {
                kind: (t & 0xffff) as i32,
                ..h.clone()
            };
            if let Read::As(n) = self.mat_reading(&own) {
                num = n;
            }
        }
        let n = numbers(
            src,
            &mut self.errno,
            num,
            h.swap,
            rows,
            cols,
            &mut |r, c, v| put(1, r, c, v),
        );
        if n < total {
            let (r, c) = before(n);
            let m = format!("matfile: could not read val[{r}, {c}] from .mat file - imag\n");
            self.error_printf(codes::BAD_FILE, m.as_bytes());
        }
    }

    /// FreeSurfer's imaginary part of numbers other than doubles: memory never written.
    fn mat_no_imag(&mut self) {
        if self.mode().reproduce() {
            self.note(
                &FS_235,
                "the imaginary part of a matrix that is not of doubles not read, as in FreeSurfer",
            );
            self.note(
                &FS_245,
                "the imaginary part of a matrix that is not of doubles: memory contents (0)",
            );
        }
    }

    /// A variable's numbers as a matrix (its sizes allowed).
    fn mat_matrix(&mut self, src: &mut Src, h: &Head) -> Result<Option<Matrix>, Stop> {
        let kind = if h.complex {
            MATRIX_COMPLEX
        } else {
            MATRIX_REAL
        };
        let Some(mut m) = self.matrix_alloc(h.rows, h.cols, kind)? else {
            return Ok(None);
        };
        let (cols, step) = (h.cols.max(0) as usize, if h.complex { 2 } else { 1 });
        let data = &mut m.data[2..];
        self.mat_numbers(src, h, |part, r, c, v| {
            data[(r * cols + c) * step + part] = narrow(v);
        });
        Ok(Some(m))
    }

    /// `MatlabRead(fname)` (§37): `Using MatlabRead2()` first when the diagnostic index is above 0.
    pub fn matlab_read(&mut self, fname: &[u8]) -> Result<Option<Matrix>, Stop> {
        if self.gdiag_no > 0 {
            self.put_out(b"Using MatlabRead2()\n");
        }
        self.matlab_read2(fname)
    }

    /// `MatlabRead2(fname)` (§37): the file's first variable as a matrix; `None` when it cannot
    /// be opened or its header cannot be read.
    pub fn matlab_read2(&mut self, fname: &[u8]) -> Result<Option<Matrix>, Stop> {
        let steps = self.mat_steps();
        if steps {
            let mut b = b"MatlabRead: opening file ".to_vec();
            b.extend_from_slice(cstr(fname));
            b.push(b'\n');
            self.put_out(&b);
        }
        let mut fp = match CFile::open(cstr(fname), b"rb") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                return Ok(None);
            }
        };
        self.mat_line(steps, "MatReadHeader: fp=0, mf=0\n");
        // the version: the first four bytes as signed characters
        let mut b = [0xffu8; 4];
        let (_, e) = fp.read_bytes(&mut b);
        if let Some(e) = e {
            self.errno = e;
        }
        let mut h = Head::default();
        let mut src;
        let ok = if b.contains(&0xff) {
            self.error_printf(
                codes::BAD_FILE,
                b"matfile: could not detect the version of the Matfile\n",
            );
            src = Src::File(fp);
            false
        } else if b.contains(&0) {
            let _ = fp.reposition(0, false);
            src = Src::File(fp);
            self.mat_head4(&mut src, &mut h)?
        } else {
            src = Src::File(fp);
            h.v5 = true;
            self.mat_head5(&mut src, &mut h)?
        };
        if !ok {
            self.mat_line(steps, "MatlabRead: reading header\n");
            self.error_printf(codes::BAD_FILE, b"MatlabRead: readHeader returned NULL\n");
            return Ok(None);
        }
        if self.mat_verbose() && !matches!(src, Src::Mem(..)) {
            let mut b = format!(
                "MATFILE5: {} x {}, imag {}, name '",
                h.rows as u32, h.cols as u32, h.imagf as u32
            )
            .into_bytes();
            b.extend_from_slice(cstr(&h.name));
            b.extend_from_slice(b"'\n");
            self.put_out(&b);
        }
        self.mat_line(steps, "MatlabRead: reading header\n");
        self.mat_line(
            steps,
            &format!(
                "MatlabRead: allocating real matrix (r={},c={})\n",
                h.rows as u32, h.cols as u32
            ),
        );
        if !self.mat_sizes(&h) {
            return Ok(None);
        }
        self.mat_line(steps, "MatlabRead: done real mtx alloc\n");
        let m = self.mat_matrix(&mut src, &h)?;
        self.mat_line(steps, "MatlabRead: done\n");
        Ok(m)
    }

    /// A version 4 header with its lines, and the variable's own (`MatFileRead`'s form).
    fn mat_variable_head(&mut self, src: &mut Src, h: &mut Head) -> Result<bool, Stop> {
        let steps = self.mat_steps();
        self.mat_line(steps, "MatReadHeader: fp=0, mf=0\n");
        if !self.mat_head4(src, h)? {
            return Ok(false);
        }
        if self.mat_verbose() {
            let b = head_line("MATFILE", h);
            self.put_out(&b);
        }
        Ok(true)
    }

    /// `MatFileRead(fname, type)` (§38): a version 4 file's first variable as a structure, its
    /// numbers as bytes ([`MAT_BYTE`]) or floats ([`MAT_FLOAT`]); `None` when the file cannot be
    /// opened. A header that cannot be read leaves the fields read so far and 0 (FS-250, kept).
    pub fn mat_file_read(&mut self, fname: &[u8], kind: i32) -> Result<Option<MatFile>, Stop> {
        let fp = match CFile::open(cstr(fname), b"rb") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                return Ok(None);
            }
        };
        let mut src = Src::File(fp);
        let mut h = Head::default();
        let _ = self.mat_variable_head(&mut src, &mut h)?;
        let fits = self.mat_sizes(&h);
        let (rows, cols) = (h.rows.max(0) as usize, h.cols.max(0) as usize);
        let n = if fits { rows * cols } else { 0 };
        let mut bytes = vec![0u8; if kind == MAT_BYTE { n } else { 0 }];
        let mut floats = vec![0f32; if kind == MAT_FLOAT { n } else { 0 }];
        let mut wrapped = false;
        if fits {
            let fs = self.mode().reproduce();
            self.mat_numbers(&mut src, &h, |part, r, c, v| {
                if part != 0 {
                } else if kind == MAT_FLOAT {
                    floats[r * cols + c] = narrow(v);
                } else if kind == MAT_BYTE {
                    let (low, held) = (to_i32(v) as u8, v as i8 as u8);
                    wrapped |= low != held;
                    bytes[r * cols + c] = if fs { low } else { held };
                }
            });
        }
        if wrapped {
            self.note(
                &FS_244,
                if self.mode().reproduce() {
                    "numbers beyond a signed byte wrapped, as in FreeSurfer"
                } else {
                    "numbers beyond a signed byte saturated"
                },
            );
        }
        let data = match kind {
            MAT_BYTE | MAT_FLOAT if !fits => MatData::None,
            MAT_BYTE => MatData::Bytes(bytes),
            MAT_FLOAT => MatData::Floats(floats),
            _ => {
                let m = format!("MatFileRead: unsupported data format {kind}\n");
                self.error_printf(codes::BAD_PARM, m.as_bytes());
                MatData::None
            }
        };
        Ok(Some(MatFile {
            kind: h.kind,
            mrows: h.rows,
            ncols: h.cols,
            imagf: h.imagf,
            namlen: h.namlen,
            version: 0,
            data,
        }))
    }

    /// `ReadMatlabFileContents(fname)` (§38): every variable of a version 4 file, in order, until
    /// a byte read as -1 (the end of the file, or 0xff: FS-251, kept) or a header that cannot be
    /// read; `None` when there is none. FS-248: more than 1,000 are all kept.
    pub fn read_matlab_file_contents(
        &mut self,
        fname: &[u8],
    ) -> Result<Option<MatlabContents>, Stop> {
        let name = cstr(fname);
        let fp = match CFile::open(name, b"rb") {
            Ok(fp) => fp,
            Err(e) => {
                self.errno = e;
                self.put_out(&[b"ERROR: could not open ", name, b"\n"].concat());
                return Ok(None);
            }
        };
        let mut src = Src::File(fp);
        let mut vars = Vec::new();
        loop {
            let next = match &mut src {
                Src::File(fp) => fp.peek(),
                Src::Mem(..) => Ok(None),
            };
            match next {
                Ok(Some(b)) if b != 0xff => {}
                Err(e) => {
                    self.errno = e;
                    break;
                }
                _ => break,
            }
            let mut h = Head::default();
            if !self.mat_variable_head(&mut src, &mut h)? || !self.mat_sizes(&h) {
                break;
            }
            let Some(m) = self.mat_matrix(&mut src, &h)? else {
                break;
            };
            if vars.len() == 1000 {
                self.note(
                    &FS_248,
                    "a file of more than 1,000 variables: every one kept",
                );
            }
            vars.push((cstr(&h.name).to_vec(), m));
        }
        if vars.is_empty() {
            self.put_out(&[b"ERROR: did not find any variable in ", name, b"\n"].concat());
            return Ok(None);
        }
        Ok(Some(MatlabContents {
            mfile: name.to_vec(),
            vars,
        }))
    }

    /// `ReadMatlabFileVariable(fname, varname)` (§38): a copy of the file's first variable of
    /// that name.
    pub fn read_matlab_file_variable(
        &mut self,
        fname: &[u8],
        varname: &[u8],
    ) -> Result<Option<Matrix>, Stop> {
        let Some(all) = self.read_matlab_file_contents(fname)? else {
            return Ok(None);
        };
        let want = cstr(varname);
        for (name, m) in &all.vars {
            if name == want {
                return Ok(match self.matrix_copy(Some(m), Output::New)? {
                    Returned::New(m) => Some(m),
                    _ => None,
                });
            }
        }
        self.put_out(
            &[
                b"ERROR: varname ",
                want,
                b" not found in ",
                cstr(fname),
                b"\n",
            ]
            .concat(),
        );
        Ok(None)
    }

    /// `MLFCprint(fp, mlfc)` (§38) to standard output: the file, its count of variables, and each
    /// variable's number, name and matrix (5 decimals); 0.
    pub fn mlfc_print(&mut self, all: &MatlabContents) -> i32 {
        let mut b = [b"mfile: ".as_slice(), &all.mfile, b"\n"].concat();
        b.extend_from_slice(format!("number of variables: {}\n", all.vars.len()).as_bytes());
        for (i, (name, m)) in all.vars.iter().enumerate() {
            b.extend_from_slice(format!("n = {i} ---------------------\n").as_bytes());
            b.extend_from_slice(name);
            b.push(b'\n');
            self.put_out(&b);
            b.clear();
            self.matrix_print(Some(false), Some(m), 5);
        }
        self.put_out(&b);
        0
    }

    /// `MLFCfree(&mlfc)` (§38): the variables gone; 0.
    pub fn mlfc_free(&mut self, all: &mut Option<MatlabContents>) -> i32 {
        *all = None;
        0
    }

    /// Version 5's header from byte 4 on (§37); `src` becomes the decoded bytes of a compressed
    /// variable.
    fn mat_head5(&mut self, src: &mut Src, h: &mut Head) -> Result<bool, Stop> {
        // the rest of the 128-byte header, and the element's tag
        let mut b = [0u8; 132];
        let n = src.get(&mut self.errno, &mut b);
        h.swap = b[122] != b'I';
        let t = u32_at(&b, 124, h.swap) as i32;
        let size = u32_at(&b, 128, h.swap);
        if self.mode().reproduce() {
            return self.mat_head5_fs(src, h, n, t, size);
        }
        if n < 132 {
            return Ok(self.mat_cut5());
        }
        if t == 15 {
            self.note(
                &FS_240,
                "a compressed variable decoded whole and read as an uncompressed one",
            );
            let (stream, _) = self.mat_name(src, size as usize);
            let Some(whole) = inflate_all(&stream) else {
                self.put_out(b"ERROR: in uncompressing\n");
                return Ok(false);
            };
            // past the matrix element's own tag
            *src = Src::Mem(whole, 0);
            let mut tag = [0u8; 8];
            if src.get(&mut self.errno, &mut tag) < 8 {
                return Ok(self.mat_cut5());
            }
            let ok = self.mat_element5(src, h)?;
            if ok {
                let m = head_line("MATFILE5", h);
                self.error_printf(DIAG_VERBOSE as i32, &m);
            }
            return Ok(ok);
        }
        if t != 14 {
            let m = format!("WARNING: matlab elment type is {t}, which is not a matrix.\n");
            self.put_out(m.as_bytes());
        }
        self.mat_element5(src, h)
    }

    /// FreeSurfer's reading of version 5's header after byte 136 (§37, "Version 5,
    /// FreeSurfer"): fixed places, `n` of the 132 bytes before them read, the element's type `t`
    /// and `size`.
    fn mat_head5_fs(
        &mut self,
        src: &mut Src,
        h: &mut Head,
        n: usize,
        t: i32,
        size: u32,
    ) -> Result<bool, Stop> {
        let mut cut = n < 128;
        if t == 15 {
            return self.mat_head5_fsz(src, h, size);
        }
        if t != 14 {
            let m = format!("WARNING: matlab elment type is {t}, which is not a matrix.\n");
            self.put_out(m.as_bytes());
        }
        let swap = h.swap;
        let mut b = [0u8; 36];
        cut |= src.get(&mut self.errno, &mut b) < 36;
        let flags = u32_at(&b, 8, swap);
        h.imagf = ((flags >> 24) & 0x10) as i32;
        h.complex = h.imagf != 0;
        h.rows = u32_at(&b, 24, swap) as i32;
        h.cols = u32_at(&b, 28, swap) as i32;
        let w = u32_at(&b, 32, swap);
        let small = w >> 16 != 0;
        let (len, skip) = if small {
            ((w & 0xffff) as usize, 0)
        } else {
            let mut l = [0u8; 4];
            cut |= !self.mat_word(src, &mut l);
            let len = u32_at(&l, 0, swap) as i32;
            (len.max(0) as usize, 8 - len.max(0) as usize % 8)
        };
        let from = src.place();
        let (name, got) = self.mat_name(src, len);
        h.name = name;
        h.namlen = len as i32;
        cut |= got < len;
        let mut tag = [0u8; 4];
        if small {
            // the name's 4 bytes whatever its length (4 - length passed over, back when negative)
            src.seek(from + 4);
        } else {
            src.skip(&mut self.errno, skip);
        }
        cut |= !self.mat_word(src, &mut tag);
        src.skip(&mut self.errno, 4);
        h.kind = u32_at(&tag, 0, swap) as i32;
        if cut {
            self.note(
                &FS_241,
                "a version 5 file that ends in its variable's header read on, as in FreeSurfer",
            );
            self.note(
                &FS_245,
                "the header's fields the file does not hold: memory contents (0)",
            );
        }
        Ok(true)
    }

    /// FreeSurfer's reading of a compressed variable's header (§37, "Compressed, FreeSurfer"):
    /// `size` stored bytes decoded into 100 times as many, the fields from fixed places of the
    /// decoded bytes. The byte order of the name's length and of the type is the version 4 rule
    /// on a type it has not read (observed: the other order for every type but 0); the rows and
    /// the name's tag, its complex flag, are never swapped.
    fn mat_head5_fsz(&mut self, src: &mut Src, h: &mut Head, size: u32) -> Result<bool, Stop> {
        self.note(
            &FS_240,
            "a compressed variable read from the wrong places, as in FreeSurfer",
        );
        self.note(
            &FS_245,
            "a compressed variable: its byte order, and the bytes past its data, memory contents",
        );
        let (stream, _) = self.mat_name(src, size as usize);
        let room = (size as usize * 100).min(MOST_BYTES as usize);
        let (b, end) = inflate_into(&stream, room);
        if end != Z_OK {
            self.put_out(b"ERROR: in uncompressing\n");
        }
        if end == Z_BUF_ERROR {
            self.error_printf(DIAG_VERBOSE as i32, b"    not enough memory in buffer\n");
        }
        let raw = |at: usize| {
            let mut w = [0u8; 4];
            for (i, x) in w.iter_mut().enumerate() {
                *x = b.get(at + i).copied().unwrap_or(0);
            }
            u32::from_le_bytes(w)
        };
        let cols = raw(36);
        h.cols = if h.swap { cols.swap_bytes() } else { cols } as i32;
        h.imagf = raw(40) as i32;
        h.complex = h.imagf != 0;
        h.swap = raw(48) != 0;
        let order = |v: u32| if raw(48) != 0 { v.swap_bytes() } else { v };
        h.kind = order(raw(48)) as i32;
        h.rows = raw(52) as i32;
        let len = (order(raw(40)) & 0xffff) as usize;
        h.namlen = len as i32;
        h.name = b.iter().skip(44).take(len).copied().collect();
        let m = head_line("MATFILE5", h);
        self.error_printf(DIAG_VERBOSE as i32, &m);
        *src = Src::Mem(b, 0);
        h.places = true;
        Ok(true)
    }

    /// FreeSurfer's numbers of a compressed variable: element (row, col) from byte
    /// `56 + (col rows + row) size` of the decoded bytes (0 past them), the imaginary part of
    /// doubles after `rows cols 8` more, of other types 1.0, swapped again at each number when
    /// the order is the other.
    fn mat_places(
        &mut self,
        src: &mut Src,
        h: &Head,
        mut put: impl FnMut(usize, usize, usize, f64),
    ) {
        let num = match h.kind {
            0..=2 => Num::I8,
            3 | 4 => Num::I16,
            5 | 6 => Num::I32As8,
            7 => {
                if h.swap {
                    Num::F32AsInt
                } else {
                    Num::F32
                }
            }
            9 => Num::F64,
            _ => Num::U8,
        };
        let known = (1..=9).contains(&h.kind) && h.kind != 8;
        if !known {
            let m = format!("unsupported matlab format {} (unknown)\n", h.kind);
            self.error_printf(codes::BAD_FILE, m.as_bytes());
        }
        let (rows, cols) = (h.rows as usize, h.cols as usize);
        if known || h.kind == 0 {
            src.seek(56);
            numbers(
                src,
                &mut self.errno,
                num,
                h.swap,
                rows,
                cols,
                &mut |r, c, v| put(0, r, c, v),
            );
        }
        if !h.complex {
            return;
        }
        if num == Num::F64 {
            src.seek(56 + rows * cols * 8);
            numbers(
                src,
                &mut self.errno,
                num,
                h.swap,
                rows,
                cols,
                &mut |r, c, v| put(1, r, c, v),
            );
            return;
        }
        let mut one = 1f64.to_bits();
        for c in 0..cols {
            for r in 0..rows {
                if h.swap {
                    one = one.swap_bytes();
                }
                put(1, r, c, f64::from_bits(one));
            }
        }
    }

    /// A version 5 file that ends inside its variable's header, by default (FS-241).
    fn mat_cut5(&mut self) -> bool {
        self.note(
            &FS_241,
            "a version 5 file that ends in its variable's header refused",
        );
        self.error_printf(
            codes::BAD_FILE,
            b"matfile: the file ends in the variable's header\n",
        );
        false
    }

    /// The default's reading of a matrix element's parts after its own tag: the flags, the
    /// dimensions, the name and the numbers' tag, each by its own tag.
    fn mat_element5(&mut self, src: &mut Src, h: &mut Head) -> Result<bool, Stop> {
        let swap = h.swap;
        // the array flags' element (its tag passed over), then the dimensions' tag
        let mut b = [0u8; 24];
        if src.get(&mut self.errno, &mut b) < 24 {
            return Ok(self.mat_cut5());
        }
        let flags = u32_at(&b, 8, swap);
        h.complex = flags & 0x0800 != 0;
        h.imagf = i32::from(h.complex);
        if h.complex {
            self.note(&FS_236, "the complex flag of a version 5 matrix seen");
        }
        let dims = u32_at(&b, 20, swap);
        if dims != 8 {
            self.note(
                &FS_246,
                "a version 5 array that has not two dimensions refused",
            );
            let m = format!(
                "matfile: an array of {} dimensions is not a matrix\n",
                dims / 4
            );
            self.error_printf(codes::BAD_FILE, m.as_bytes());
            return Ok(false);
        }
        let mut d = [0u8; 12];
        if src.get(&mut self.errno, &mut d) < 12 {
            return Ok(self.mat_cut5());
        }
        h.rows = u32_at(&d, 0, swap) as i32;
        h.cols = u32_at(&d, 4, swap) as i32;
        let w = u32_at(&d, 8, swap);
        let (len, pad) = if w >> 16 != 0 {
            let len = ((w >> 16) as usize).min(4);
            if len > 1 {
                self.note(&FS_239, "a version 5 variable's short name read whole");
            }
            (len, 4 - len)
        } else {
            let mut l = [0u8; 4];
            if !self.mat_word(src, &mut l) {
                return Ok(self.mat_cut5());
            }
            let len = u32_at(&l, 0, swap) as usize;
            if len.is_multiple_of(8) {
                self.note(
                    &FS_238,
                    "a version 5 name whose length is a multiple of 8 passed over with its own padding",
                );
            }
            (len, (8 - len % 8) % 8)
        };
        let (name, got) = self.mat_name(src, len);
        h.name = name;
        h.namlen = len as i32;
        let mut skipped = [0u8; 8];
        let mut tag = [0u8; 4];
        if got < len
            || src.get(&mut self.errno, &mut skipped[..pad]) < pad
            || !self.mat_word(src, &mut tag)
        {
            return Ok(self.mat_cut5());
        }
        let t = u32_at(&tag, 0, swap);
        if t >> 16 != 0 {
            self.note(&FS_237, "the numbers of a version 5 small element read");
            h.kind = (t & 0xffff) as i32;
            h.pad = Some(4);
        } else {
            h.kind = t as i32;
            h.pad = Some(8);
            let mut l = [0u8; 4];
            if !self.mat_word(src, &mut l) {
                return Ok(self.mat_cut5());
            }
        }
        Ok(true)
    }
}

/// A header's line, as `MatFileRead` and the compressed reader print it.
fn head_line(word: &str, h: &Head) -> Vec<u8> {
    let mut b = format!(
        "{word}: {} x {}, type {}, imagf {}, name '",
        h.rows as u32, h.cols as u32, h.kind as u32, h.imagf as u32
    )
    .into_bytes();
    b.extend_from_slice(cstr(&h.name));
    b.extend_from_slice(b"'\n");
    b
}

/// zlib's `uncompress` of a stream into at most `room` bytes: the bytes made, and its return
/// (`Z_OK`, `Z_BUF_ERROR` when they do not fit, `Z_DATA_ERROR` otherwise).
fn inflate_into(stream: &[u8], room: usize) -> (Vec<u8>, i32) {
    let mut out = Vec::new();
    let Ok(mut z) = Inflate::init() else {
        return (out, Z_DATA_ERROR);
    };
    let mut piece = vec![0u8; BLOCK];
    let mut at = 0;
    loop {
        let k = piece.len().min(room - out.len());
        let (r, used, made) = z.inflate(&stream[at..], &mut piece[..k], Z_NO_FLUSH);
        at += used;
        out.extend_from_slice(&piece[..made]);
        let full = out.len() == room;
        match r {
            Z_STREAM_END => return (out, Z_OK),
            Z_OK if used > 0 || made > 0 => {}
            Z_OK | Z_BUF_ERROR if full => return (out, Z_BUF_ERROR),
            _ => return (out, Z_DATA_ERROR),
        }
    }
}

/// A zlib stream decoded whole (`None` when it does not decode).
fn inflate_all(stream: &[u8]) -> Option<Vec<u8>> {
    let mut z = Inflate::init().ok()?;
    let mut out = Vec::new();
    let mut piece = vec![0u8; BLOCK];
    let mut at = 0;
    loop {
        let (r, used, made) = z.inflate(&stream[at..], &mut piece, Z_NO_FLUSH);
        at += used;
        out.extend_from_slice(&piece[..made]);
        if r == Z_STREAM_END {
            return Some(out);
        }
        if r != 0 || (used == 0 && made == 0) || out.len() > 2 * MOST_BYTES as usize {
            return None;
        }
    }
}
