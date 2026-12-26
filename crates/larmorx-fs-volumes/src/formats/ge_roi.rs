// SPDX-License-Identifier: Apache-2.0
//! A series of GE region-of-interest files (`specs/freesurfer-io.md` §164, `MRIreadGeRoi`): a slice each, big-endian.

use larmorx_core::defects::{FS_944, FS_945, FS_946, FS_947};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::refuse;

const EISDIR: i32 = 21;
const EINVAL: i32 = 22;
/// More voxels' bytes than this are refused.
const MOST: u64 = 16 << 30;

/// A file's bytes; none for a folder, whose reads fail.
fn open(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, i32> {
    let path = path_of(name);
    if std::fs::metadata(&path).is_ok_and(|m| m.is_dir()) {
        p.errno = EISDIR;
        return Ok(Vec::new());
    }
    std::fs::read(path).map_err(|e| errno_of(&e))
}

/// A big-endian number at a place, and the bytes of it that are there.
fn number(b: &[u8], at: usize) -> ([u8; 4], usize) {
    let mut out = [0; 4];
    let there = b.get(at..).unwrap_or_default();
    let n = there.len().min(4);
    out[..n].copy_from_slice(&there[..n]);
    (out, n)
}

/// The volume of the series that a file belongs to.
pub fn read(p: &mut Process, name: &[u8], slices: i32) -> Result<Option<Mri>, Stop> {
    let first = match open(p, name) {
        Ok(b) => b,
        Err(_) => {
            let text = [b"MRIreadGeRoi(): error opening file ", name].concat();
            return Ok(refuse(p, codes::BAD_FILE, &text));
        }
    };
    let short = |p: &mut Process| {
        p.error_printf(codes::BAD_FILE, b"MRIreadGeRoi(): could not read file");
    };
    let mut size = [0i32; 2];
    for (k, to) in size.iter_mut().enumerate() {
        let (b, n) = number(&first, 8 + 4 * k);
        if n < 4 {
            short(p);
            p.note(&FS_944, "0 for the bytes that are not there");
        }
        *to = i32::from_be_bytes(b);
    }
    let base = name
        .iter()
        .rposition(|&c| c == b'/' || cfg!(windows) && c == b'\\');
    let base = base.map_or(0, |n| n + 1);
    let digits = name[base..]
        .windows(3)
        .position(|w| w.iter().all(u8::is_ascii_digit));
    let Some(digits) = digits.map(|n| base + n) else {
        let text = b"MRIreadGeRoi(): bad GE file name (couldn't find three consecutive digits in the base file name)";
        return Ok(refuse(p, codes::BAD_PARM, text));
    };
    let (before, after) = (&name[..digits], &name[digits + 3..]);
    p.put_out(&[before, b"---", after, b"\n"].concat());
    let [w, h] = size;
    let bytes: u64 = [w, h, slices]
        .map(|n| u64::try_from(n).unwrap_or(0))
        .iter()
        .product();
    if bytes.saturating_mul(2) > MOST {
        p.note(&FS_947, "an error");
        let text = b"MRIreadGeRoi(): couldn't allocate MRI structure";
        return Ok(refuse(p, codes::NO_MEMORY, text));
    }
    let mut m = p.mri_alloc_sequence(w, h, slices, types::SHORT, 1)?;
    let row = 2 * w.max(0) as usize;
    let mut voxels = m.voxels.take().unwrap_or_default();
    let (mut any, mut before_this): (bool, Option<i32>) = (false, None);
    for i in 0..slices.max(0) {
        let file = [before, format!("{i:03}").as_bytes(), after].concat();
        let b = match open(p, &file) {
            Ok(b) => b,
            Err(e) => {
                p.errno = e;
                continue;
            }
        };
        any = true;
        let (mut at, n) = number(&b, 4);
        if n < 4 {
            short(p);
            match before_this {
                None => p.note(&FS_945, "0 for the bytes that are not there"),
                Some(offset) => {
                    // (what the place holds of the slice before, its bytes in the machine's order)
                    let kept = p.mode().reproduce();
                    p.note(&FS_946, if kept { "the slice before's" } else { "0" });
                    if kept {
                        at[n..].copy_from_slice(&offset.to_le_bytes()[n..]);
                    }
                }
            }
        }
        let offset = i32::from_be_bytes(at);
        before_this = Some(offset);
        let mut from = match usize::try_from(offset) {
            Ok(n) => n,
            Err(_) => {
                p.errno = EINVAL;
                8.min(b.len())
            }
        };
        for y in 0..h.max(0) as usize {
            let Some(line) = b.get(from..from + row) else {
                let text = [b"MRIreadGeRoi(): error reading from file file ", &file[..]].concat();
                return Ok(refuse(p, codes::BAD_FILE, &text));
            };
            from += row;
            let to = &mut voxels[(i as usize * h as usize + y) * row..][..row];
            for (a, b) in line
                .as_chunks::<2>()
                .0
                .iter()
                .zip(to.as_chunks_mut::<2>().0)
            {
                *b = [a[1], a[0]];
            }
        }
    }
    m.voxels = Some(voxels);
    if !any {
        return Ok(refuse(
            p,
            codes::BAD_FILE,
            b"MRIreadGeRoi(): didn't read any ROI files",
        ));
    }
    Ok(Some(m))
}
