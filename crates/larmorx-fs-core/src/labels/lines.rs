// SPDX-License-Identifier: Apache-2.0
//! A text file's lines as FreeSurfer's readers take them (`fgets` with a buffer, `fgetl`), without a copy.

use larmorx_core::cscan::is_c_space;

/// A text read piece by piece.
#[derive(Clone, Copy)]
pub(crate) struct Lines<'a> {
    rest: &'a [u8],
}

/// A piece to its first zero byte.
fn c(piece: &[u8]) -> &[u8] {
    let n = piece.iter().position(|&b| b == 0).unwrap_or(piece.len());
    &piece[..n]
}

impl<'a> Lines<'a> {
    pub(crate) fn new(text: &'a [u8]) -> Lines<'a> {
        Lines { rest: text }
    }

    /// What is not read yet.
    pub(crate) fn rest(&self) -> &'a [u8] {
        self.rest
    }

    /// `fgets` with a buffer of `n` bytes: the C string it holds; `None` at the end.
    pub(crate) fn fgets(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.rest.is_empty() {
            return None;
        }
        let room = self.rest.len().min(n - 1);
        let at = self.rest[..room].iter().position(|&b| b == b'\n');
        let (piece, rest) = self.rest.split_at(at.map_or(room, |i| i + 1));
        self.rest = rest;
        Some(c(piece))
    }

    /// `fgetl` with a buffer of `n` bytes: the next piece not empty, blank or a comment, without its
    /// leading white space, cut at its first `#`, without its newline.
    pub(crate) fn fgetl(&mut self, n: usize) -> Option<&'a [u8]> {
        self.fgetl_buffer(n).0
    }

    /// The same, and what the buffer holds afterwards (`None`: untouched): the piece with its leading
    /// white space, cut and without its newline as well; at the end of the file the last piece read,
    /// whole.
    pub(crate) fn fgetl_buffer(&mut self, n: usize) -> (Option<&'a [u8]>, Option<&'a [u8]>) {
        let mut buffer = None;
        while let Some(piece) = self.fgets(n) {
            buffer = Some(piece);
            let start = piece.iter().position(|&b| !is_c_space(b));
            let Some(start) = start.filter(|&s| piece[s] != b'#') else {
                continue;
            };
            let end = piece.iter().position(|&b| b == b'#').unwrap_or(piece.len());
            let kept = &piece[..end];
            let kept = kept.strip_suffix(b"\n").unwrap_or(kept);
            return (Some(&kept[start..]), Some(kept));
        }
        (None, buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_core_module_reads() {
        let text = b"  # c\n\n  one # two\n\t\n0123456789\nlast\0x\ny";
        for n in [4, 7, 100] {
            let mut a: &[u8] = text;
            let mut b = Lines::new(text);
            loop {
                let x = crate::strings::fgetl(&mut a, n);
                assert_eq!(x.as_deref(), b.fgetl(n));
                if x.is_none() {
                    break;
                }
            }
        }
        let mut l = Lines::new(b"  a b#c\n # d\n");
        assert_eq!(l.fgetl_buffer(99), (Some(&b"a b"[..]), Some(&b"  a b"[..])));
        assert_eq!(l.fgetl_buffer(99), (None, Some(&b" # d\n"[..])));
        assert_eq!(l.fgetl_buffer(99), (None, None));
    }
}
