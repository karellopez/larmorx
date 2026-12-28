// SPDX-License-Identifier: Apache-2.0
//! Members taken out of a compressed tar archive: read from its start until the last wanted one, each
//! checked against its size and SHA-256 before it gets its name.

use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use super::download::{place, temporary};
use super::table::{Archive, Packing};
use super::{sha256, sha256_file};

/// A member to take out.
#[derive(Clone, Debug)]
pub struct Wanted<'a> {
    /// Its name in the archive.
    pub member: &'a str,
    pub bytes: u64,
    pub sha256: &'a str,
    pub to: PathBuf,
}

/// Checks a copy of an archive that the user gave, by its size and SHA-256.
pub fn check(path: &Path, archive: &Archive) -> Result<(), String> {
    let whose = archive.whose;
    let meta = fs::metadata(path)
        .map_err(|e| format!("the package {} cannot be read: {e}", path.display()))?;
    if meta.len() != archive.bytes {
        return Err(format!(
            "the package {} has {} bytes, {whose} has {}: not {whose} {}",
            path.display(),
            meta.len(),
            archive.bytes,
            archive.name
        ));
    }
    let sum = sha256_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if sum != archive.sha256 {
        return Err(format!(
            "the package {} is damaged or another file (SHA-256 {sum}, {whose} has {})",
            path.display(),
            archive.sha256
        ));
    }
    Ok(())
}

/// Takes the `wanted` members out of the archive at `path`, `of` in the table.
pub fn extract(path: &Path, of: &Archive, wanted: &[Wanted<'_>]) -> Result<(), String> {
    let whose = of.whose;
    let bad = |e: io::Error| format!("{}: {e}", path.display());
    let file = BufReader::new(File::open(path).map_err(bad)?);
    let mut tar: Box<dyn Read> = match of.packing {
        Packing::Gzip => Box::new(flate2::bufread::MultiGzDecoder::new(file)),
        Packing::Bzip2 => Box::new(bzip2::bufread::MultiBzDecoder::new(file)),
    };
    let mut wanted: Vec<&Wanted<'_>> = wanted.iter().collect();
    while !wanted.is_empty() {
        let Some((name, size)) = next_member(&mut tar).map_err(bad)? else {
            break;
        };
        let padded = size.div_ceil(512) * 512;
        let Some(at) = wanted.iter().position(|w| w.member == name) else {
            io::copy(&mut (&mut tar).take(padded), &mut io::sink()).map_err(bad)?;
            continue;
        };
        let w = wanted.swap_remove(at);
        if size != w.bytes {
            return Err(format!(
                "the package's {name} is not {whose} file ({size} bytes, {whose} has {})",
                w.bytes
            ));
        }
        let mut bytes = vec![0u8; size as usize];
        tar.read_exact(&mut bytes).map_err(bad)?;
        io::copy(&mut (&mut tar).take(padded - size), &mut io::sink()).map_err(bad)?;
        let sum = sha256(&bytes);
        if sum != w.sha256 {
            return Err(format!(
                "the package's {name} is not {whose} file (SHA-256 {sum}, {whose} has {})",
                w.sha256
            ));
        }
        write(&w.to, &bytes).map_err(|e| format!("{}: {e}", w.to.display()))?;
    }
    match wanted.first() {
        Some(w) => Err(format!(
            "the package {} holds no {}",
            path.display(),
            w.member
        )),
        None => Ok(()),
    }
}

/// Writes a file under another name, then names it.
pub(super) fn write(to: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    let beside = temporary(to);
    let done = fs::write(&beside, bytes).and_then(|()| place(&beside, to));
    if done.is_err() {
        let _ = fs::remove_file(&beside);
    }
    done
}

/// The next regular file of a tar stream: its name (ustar's prefix joined, a pax `path` or a
/// GNU long name applied) and size; the stream left at its data. `None` at the archive's end.
fn next_member(r: &mut dyn Read) -> io::Result<Option<(String, u64)>> {
    let mut long: Option<String> = None;
    loop {
        let mut h = [0u8; 512];
        if !read_block(r, &mut h)? || h.iter().all(|&b| b == 0) {
            return Ok(None);
        }
        let size = octal(&h[124..136]);
        let kind = h[156];
        let padded = size.div_ceil(512) * 512;
        let field = |a: &[u8]| -> String {
            let end = a.iter().position(|&b| b == 0).unwrap_or(a.len());
            String::from_utf8_lossy(&a[..end]).into_owned()
        };
        match kind {
            // pax extended header: its `path` applies to the next member; GNU long name
            b'x' | b'L' => {
                let mut data = vec![0u8; padded as usize];
                r.read_exact(&mut data)?;
                let data = &data[..size as usize];
                if kind == b'L' {
                    long = Some(field(data));
                } else {
                    long = pax_path(data).or(long);
                }
            }
            b'0' | 0 | b'7' => {
                let name = long.take().unwrap_or_else(|| {
                    let (name, prefix) = (field(&h[0..100]), field(&h[345..500]));
                    if &h[257..262] == b"ustar" && !prefix.is_empty() {
                        format!("{prefix}/{name}")
                    } else {
                        name
                    }
                });
                return Ok(Some((name.trim_start_matches("./").to_owned(), size)));
            }
            _ => {
                // directories, links, global headers: skipped with their data
                io::copy(&mut r.take(padded), &mut io::sink())?;
                long = None;
            }
        }
    }
}

/// Reads one 512-byte block; `false` at a clean end of the stream.
fn read_block(r: &mut dyn Read, h: &mut [u8; 512]) -> io::Result<bool> {
    let mut got = 0;
    while got < h.len() {
        let n = r.read(&mut h[got..])?;
        if n == 0 {
            return if got == 0 {
                Ok(false)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "a tar header cut short",
                ))
            };
        }
        got += n;
    }
    Ok(true)
}

/// A tar number field: octal digits (blanks and NULs around them), or GNU's base-256 form.
fn octal(field: &[u8]) -> u64 {
    if field.first().is_some_and(|&b| b & 0x80 != 0) {
        return field[1..]
            .iter()
            .fold(u64::from(field[0] & 0x7f), |a, &b| (a << 8) | u64::from(b));
    }
    field
        .iter()
        .skip_while(|&&b| b == b' ' || b == 0)
        .take_while(|&&b| (b'0'..=b'7').contains(&b))
        .fold(0, |a, &b| a * 8 + u64::from(b - b'0'))
}

/// The `path` record of a pax header (`<length> path=<name>\n`).
fn pax_path(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    text.lines().find_map(|line| {
        let (_, rec) = line.split_once(' ')?;
        rec.strip_prefix("path=").map(str::to_owned)
    })
}
