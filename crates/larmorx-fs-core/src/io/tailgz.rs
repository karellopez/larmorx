// SPDX-License-Identifier: Apache-2.0
//! The last bytes of a gzip file without its others: what follows a volume's voxels (its scan parameters
//! and tags) read from the compressed file's end, for a header that needs no voxel.
//!
//! A deflate stream (RFC 1951) can be entered at any of its blocks but for the 32 KiB before it, which
//! are not known ([`super::blocks`]): the decoder starts at the first block it finds some way before the
//! end, keeps a number for each unknown byte, and gives the last bytes when none of them is unknown and the
//! stream ends where the file's trailer begins. A false block cannot reach the stream's end. Whatever else
//! happens the answer is `None` and the file is read whole.
//!
//! The file's CRC-32, which only all its data give, is not checked: this is for a header alone.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use super::blocks::{Decoder, MARGIN, PADDING, Step, WINDOW};

/// The bytes of the file's end tried, one after the other.
const TRIED: [u64; 3] = [64 << 10, 512 << 10, 1536 << 10];
/// The longest end looked for.
const LONGEST: u64 = 1 << 20;
/// The values decoded before the older ones are dropped.
const HELD: usize = 256 << 10;
/// A file whose data are more than this many times its size is read whole: a run of equal voxels lasts from the
/// unknown bytes to its end, and reading it whole is quick.
const DENSE: u64 = 100;

/// The stream decoded from the block at the bit `start` to its end, its last `keep` values or more: one of 256 or
/// more is an unknown byte. `None` unless the stream ends at byte `end`.
fn last_values(
    decoder: &mut Decoder,
    b: &[u8],
    start: usize,
    end: usize,
    keep: usize,
) -> Option<Vec<u16>> {
    let keep = keep.max(WINDOW);
    let mut out = vec![0; keep + HELD + MARGIN];
    for (k, v) in out[..WINDOW].iter_mut().enumerate() {
        *v = 256 + k as u16;
    }
    let mut made = WINDOW;
    decoder.begin(start);
    loop {
        match decoder.run(b, &mut out, &mut made, 0) {
            Step::Block => {}
            Step::Room => {
                out.copy_within(made - keep..made, 0);
                made = keep;
            }
            Step::End => {
                out.truncate(made);
                return (decoder.at().div_ceil(8) == end).then_some(out);
            }
            Step::Input | Step::Bad => return None,
        }
    }
}

/// The bytes of a gzip file's data from the place `from` to their end, when they are few and the file's last
/// blocks give them; the file's place is anywhere afterwards.
pub(super) fn tail(file: &mut File, from: u64) -> Option<Vec<u8>> {
    let size = file.metadata().ok().filter(|m| m.is_file())?.len();
    let mut decoder = Decoder::new();
    for tried in TRIED {
        if size < 4 * tried {
            return None;
        }
        let read = tried as usize;
        let mut b = vec![0u8; read + PADDING];
        file.seek(SeekFrom::Start(size - tried)).ok()?;
        file.read_exact(&mut b[..read]).ok()?;
        let end = read - 8;
        // the data's length modulo 2^32 is the file's last number
        let length = u32::from_le_bytes(b[end + 4..read].try_into().ok()?);
        let n = length.wrapping_sub(from as u32) as usize;
        if n as u64 > LONGEST || from + n as u64 > DENSE * size {
            return None;
        }
        let mut at = 0;
        while let Some(start) = decoder.first(&b, at, 8 * end) {
            if let Some(out) = last_values(&mut decoder, &b, start, end, n) {
                let last = &out[out.len().checked_sub(n)?..];
                if last.iter().all(|&v| v < 256) {
                    return Some(last.iter().map(|&v| v as u8).collect());
                }
                break;
            }
            at = start + 1;
        }
    }
    None
}
