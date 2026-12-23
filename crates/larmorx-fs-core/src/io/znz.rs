// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's znz files (§1): a plain file read and written with `fread` and `fwrite`, a
//! compressed one with one zlib `gzread` (or `gzwrite`) of `size x nmemb` bytes, the count being
//! the bytes over `size` (complete members only); zlib's -1 taken as an unsigned 64-bit number
//! divided by `size`, its low 32 bits kept (-1 for the sizes 1, 2, 4 and 8, 1,431,655,765 for 3).
//! `znzeof` is `feof` or zlib's `gzeof`.

use super::cstream::CFile;
use super::gz::GzFile;
use super::pargz::Convert;
use super::quickgz::Fill;

/// A znz file ([`ZnzFile::open`]).
pub enum ZnzFile {
    Plain(CFile),
    Compressed(GzFile),
}

impl ZnzFile {
    /// `znzopen(name, mode, use_compression)`: a C stream or, compressed, a `gzFile`; the
    /// failure's `errno`.
    pub fn open(name: &[u8], mode: &[u8], compressed: bool) -> Result<ZnzFile, i32> {
        if compressed {
            GzFile::open(name, mode).map(ZnzFile::Compressed)
        } else {
            CFile::open(name, mode).map(ZnzFile::Plain)
        }
    }

    /// `znzread(buf, size, nmemb, file)` into the first `size x nmemb` bytes of `buf`: the
    /// count (§1), and the failure's `errno` when a system read failed.
    pub fn read(&mut self, buf: &mut [u8], size: usize, nmemb: usize) -> (i32, Option<i32>) {
        let (n, _, e) = self.read_copied(buf, size, nmemb);
        (n, e)
    }

    /// [`ZnzFile::read`], with the count of bytes it copied into `buf` (those of an incomplete
    /// member, or before an error, too).
    pub fn read_copied(
        &mut self,
        buf: &mut [u8],
        size: usize,
        nmemb: usize,
    ) -> (i32, usize, Option<i32>) {
        if size == 0 {
            return (0, 0, None);
        }
        let total = size.saturating_mul(nmemb).min(buf.len());
        match self {
            ZnzFile::Plain(f) => {
                let (got, e) = f.read_bytes(&mut buf[..total]);
                ((got / size) as i32, got, e)
            }
            ZnzFile::Compressed(g) => {
                let (r, copied) = g.gzread_copied(&mut buf[..total]);
                let e = g.take_errno();
                let count = if r < 0 {
                    (u64::MAX / size as u64) as u32 as i32
                } else {
                    (r as usize / size) as i32
                };
                (count, copied, e)
            }
        }
    }

    /// A volume's voxels, the file's next bytes, turned by `convert` into `to` on `threads` threads: `true` when
    /// they are all there, the file after them. `false` for one thread, a small volume and a file that must be
    /// read by the C library's or zlib's own rules: nothing was read then (`to` holds anything).
    pub(crate) fn volume(&mut self, to: &mut [u8], convert: &Convert<'_>, threads: usize) -> bool {
        match self {
            ZnzFile::Plain(f) => f.volume(to, convert, threads),
            ZnzFile::Compressed(g) => g.volume(to, convert, threads),
        }
    }

    /// `znzwrite(buf, size, nmemb, file)` of the first `size x nmemb` bytes: the count of
    /// members written, and the failure's `errno`.
    pub fn write(&mut self, buf: &[u8], size: usize, nmemb: usize) -> (i32, Option<i32>) {
        match self {
            ZnzFile::Plain(f) => {
                let (n, e) = f.fwrite(buf, size, nmemb);
                (n as i32, e)
            }
            ZnzFile::Compressed(g) => {
                if size == 0 {
                    return (0, None);
                }
                let total = size.saturating_mul(nmemb).min(buf.len());
                let r = g.gzwrite(&buf[..total]);
                (r / size as i32, g.take_errno())
            }
        }
    }

    /// `bytes` of data are about to be written: a compressed file of a megabyte or more takes the quick
    /// writer ([`GzFile::large`]).
    pub(crate) fn expect(&mut self, bytes: u64, threads: usize) {
        if let ZnzFile::Compressed(g) = self
            && bytes >= 1 << 20
        {
            g.large(threads);
        }
    }

    /// `len` bytes of a volume's voxels that `fill` makes, written: whether they were, or the failure's `errno`.
    /// `None` where they must be written slice by slice: a plain file, or a compressed one of zlib's own bytes.
    pub(crate) fn write_volume(&mut self, len: u64, fill: Fill<'_>) -> Option<Result<(), i32>> {
        match self {
            ZnzFile::Plain(_) => None,
            ZnzFile::Compressed(g) => g.write_volume(len, fill),
        }
    }

    /// `znztell`: `ftell`, or a compressed file's uncompressed position (`gztell`).
    pub fn tell(&self) -> i64 {
        match self {
            ZnzFile::Plain(f) => f.ftell(),
            ZnzFile::Compressed(g) => g.gztell(),
        }
    }

    /// `znzseek(file, to, SEEK_SET)`: `false` when the place cannot be reached (before the start).
    pub fn seek_to(&mut self, to: i64) -> bool {
        match self {
            ZnzFile::Plain(f) => match u64::try_from(to) {
                Ok(to) => f.reposition(to, false).is_ok(),
                Err(_) => false,
            },
            ZnzFile::Compressed(g) => g.seek_to(to),
        }
    }

    /// `znzeof`.
    pub fn eof(&self) -> bool {
        match self {
            ZnzFile::Plain(f) => f.feof(),
            ZnzFile::Compressed(g) => g.gzeof(),
        }
    }

    /// Whether a read or a write of the file failed.
    pub fn failed(&self) -> bool {
        match self {
            ZnzFile::Plain(f) => f.ferror(),
            ZnzFile::Compressed(g) => g.failed(),
        }
    }

    /// `znzclose`: the failure's `errno`.
    pub fn close(self) -> Result<(), i32> {
        match self {
            ZnzFile::Plain(f) => f.close(),
            ZnzFile::Compressed(g) => g.close(),
        }
    }
}
