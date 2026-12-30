// SPDX-License-Identifier: Apache-2.0
//! A folder in one file, as the system's `tar` writes and reads it (`-restart`): the format of POSIX.1-1988 (`ustar`) with GNU's long names and large
//! sizes; what other programs write in POSIX.1-2001's way (`pax`) is read too.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::path_of;

const BLOCK: usize = 512;
/// The name of a record whose data are the next record's long name.
const LONG: &[u8] = b"././@LongLink";

fn wrong(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

/// A number in a field of a record: octal digits, or its bytes when they are too many.
fn put_number(field: &mut [u8], value: u64) {
    let digits = field.len() - 1;
    let text = format!("{value:0digits$o}");
    if text.len() == digits {
        field[..digits].copy_from_slice(text.as_bytes());
        return;
    }
    let bytes = value.to_be_bytes();
    let from = field.len() - bytes.len();
    field[from..].copy_from_slice(&bytes);
    field[0] = 0x80;
}

fn number(field: &[u8]) -> io::Result<u64> {
    if field[0] & 0x80 != 0 {
        let last = &field[field.len() - 8..];
        return Ok(last.iter().fold(0, |n, &b| n << 8 | u64::from(b)));
    }
    let text = std::str::from_utf8(field).map_err(|_| wrong("a number"))?;
    let text = text.trim_matches(|c| c == ' ' || c == '\0');
    if text.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(text, 8).map_err(|_| wrong("a number"))
}

/// The bytes of a field up to its end.
fn word(field: &[u8]) -> &[u8] {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    &field[..end]
}

/// The sum of a record's bytes, those of the sum itself taken for blanks.
fn sum(record: &[u8; BLOCK]) -> u64 {
    let own = 148..156;
    let one = |(k, &b): (usize, &u8)| if own.contains(&k) { 32 } else { u64::from(b) };
    record.iter().enumerate().map(one).sum()
}

struct Entry<'a> {
    name: &'a [u8],
    link: &'a [u8],
    kind: u8,
    mode: u32,
    size: u64,
    seconds: u64,
}

fn put_record(to: &mut dyn Write, e: &Entry) -> io::Result<()> {
    for (long, kind) in [(e.link, b'K'), (e.name, b'L')] {
        if long.len() > 100 {
            let size = long.len() as u64 + 1;
            put_record(
                to,
                &Entry {
                    name: LONG,
                    link: b"",
                    kind,
                    mode: 0o644,
                    size,
                    seconds: 0,
                },
            )?;
            to.write_all(long)?;
            to.write_all(&vec![0; 1 + rest(size)])?;
        }
    }
    let mut r = [0; BLOCK];
    let short = |w: &[u8]| w.len().min(100);
    r[..short(e.name)].copy_from_slice(&e.name[..short(e.name)]);
    put_number(&mut r[100..108], u64::from(e.mode));
    put_number(&mut r[108..116], 0);
    put_number(&mut r[116..124], 0);
    put_number(&mut r[124..136], e.size);
    put_number(&mut r[136..148], e.seconds);
    r[156] = e.kind;
    r[157..157 + short(e.link)].copy_from_slice(&e.link[..short(e.link)]);
    r[257..265].copy_from_slice(b"ustar  \0");
    let sum = format!("{:06o}\0 ", sum(&r));
    r[148..156].copy_from_slice(sum.as_bytes());
    to.write_all(&r)
}

/// The bytes between the end of an entry's data and the next record.
fn rest(size: u64) -> usize {
    (BLOCK - (size % BLOCK as u64) as usize) % BLOCK
}

#[cfg(unix)]
fn mode_of(m: &std::fs::Metadata) -> u32 {
    std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o7777
}

#[cfg(not(unix))]
fn mode_of(m: &std::fs::Metadata) -> u32 {
    if m.is_dir() { 0o755 } else { 0o644 }
}

/// Writes all that is in `folder` into `file`, but the file itself where it lies there; tells each name.
pub(crate) fn write(folder: &Path, file: &Path, tell: &mut dyn FnMut(&[u8])) -> io::Result<()> {
    let mut to = BufWriter::new(File::create(file)?);
    let own = std::fs::canonicalize(file)?;
    put_folder(&mut to, folder, b"./", &own, tell)?;
    to.write_all(&[0; 2 * BLOCK])?;
    to.flush()
}

fn entry<'a>(
    name: &'a [u8],
    link: &'a [u8],
    kind: u8,
    m: &std::fs::Metadata,
) -> io::Result<Entry<'a>> {
    let time = m.modified()?.duration_since(UNIX_EPOCH);
    Ok(Entry {
        name,
        link,
        kind,
        mode: mode_of(m),
        size: if kind == b'0' { m.len() } else { 0 },
        seconds: time.map_or(0, |t| t.as_secs()),
    })
}

fn put_folder(
    to: &mut dyn Write,
    folder: &Path,
    name: &[u8],
    own: &Path,
    tell: &mut dyn FnMut(&[u8]),
) -> io::Result<()> {
    let m = std::fs::metadata(folder)?;
    put_record(to, &entry(name, b"", b'5', &m)?)?;
    tell(name);
    let mut inside: Vec<PathBuf> = std::fs::read_dir(folder)?
        .map(|e| e.map(|e| e.path()))
        .collect::<io::Result<_>>()?;
    inside.sort();
    for place in inside {
        let last = place.file_name().map(os_bytes).unwrap_or_default();
        let name = [name, &last[..]].concat();
        let m = std::fs::symlink_metadata(&place)?;
        if m.is_dir() {
            let name = [&name[..], b"/"].concat();
            put_folder(to, &place, &name, own, tell)?;
            continue;
        }
        if m.file_type().is_symlink() {
            let link = os_bytes(std::fs::read_link(&place)?.as_os_str());
            put_record(to, &entry(&name, &link, b'2', &m)?)?;
        } else {
            if std::fs::canonicalize(&place).is_ok_and(|p| p == own) {
                continue;
            }
            let size = m.len();
            put_record(to, &entry(&name, b"", b'0', &m)?)?;
            // (a file that grows or shrinks meanwhile keeps the size that was told)
            let mut from = File::open(&place)?.take(size);
            let copied = io::copy(&mut from, to)?;
            io::copy(&mut io::repeat(0).take(size - copied), to)?;
            to.write_all(&vec![0; rest(size)])?;
        }
        tell(&name);
    }
    Ok(())
}

/// What the records before an entry say about it.
#[derive(Default)]
struct Said {
    name: Option<Vec<u8>>,
    link: Option<Vec<u8>>,
    size: Option<u64>,
    seconds: Option<u64>,
}

/// Unpacks `file` in `folder`; tells each name. What is no archive is an error, and nothing is unpacked outside the folder.
pub(crate) fn read(file: &Path, folder: &Path, tell: &mut dyn FnMut(&[u8])) -> io::Result<()> {
    let mut from = BufReader::new(File::open(file)?);
    let (mut said, mut any) = (Said::default(), false);
    loop {
        let mut r = [0; BLOCK];
        match from.read_exact(&mut r) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof && any => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Err(wrong("no archive")),
            Err(e) => return Err(e),
        }
        if r == [0; BLOCK] {
            return if any {
                Ok(())
            } else {
                Err(wrong("no archive"))
            };
        }
        if number(&r[148..156]).ok() != Some(sum(&r)) {
            return Err(wrong(if any {
                "a damaged archive"
            } else {
                "no archive"
            }));
        }
        any = true;
        let size = said.size.unwrap_or(number(&r[124..136])?);
        let seconds = said.seconds.unwrap_or(number(&r[136..148])?);
        let gap = rest(size) as u64;
        let kind = r[156];
        if matches!(kind, b'L' | b'K' | b'x' | b'g') {
            if size > 1 << 20 {
                return Err(wrong("a damaged archive"));
            }
            let mut text = vec![0; size as usize];
            from.read_exact(&mut text)?;
            skip(&mut from, gap)?;
            match kind {
                b'L' => said.name = Some(word(&text).to_vec()),
                b'K' => said.link = Some(word(&text).to_vec()),
                b'x' => extended(&text, &mut said),
                _ => {}
            }
            continue;
        }
        let before = std::mem::take(&mut said);
        let name = before.name.unwrap_or_else(|| {
            let (first, last) = (word(&r[345..500]), word(&r[..100]));
            // (GNU's own records have other things in the place of a name's first part)
            if &r[257..263] == b"ustar\0" && !first.is_empty() {
                [first, b"/", last].concat()
            } else {
                last.to_vec()
            }
        });
        let link = before.link.unwrap_or_else(|| word(&r[157..257]).to_vec());
        let place = inside(folder, &name)?;
        let mut data = (&mut from).take(size);
        match kind {
            b'5' => std::fs::create_dir_all(&place)?,
            b'2' => {
                let _ = std::fs::remove_file(&place);
                crate::stage::linked(&path_of(&link), b"", &place)?;
            }
            b'1' => {
                let first = inside(folder, &link)?;
                if first != place {
                    std::fs::copy(first, &place)?;
                }
            }
            b'0' | 0 | b'7' => {
                if let Some(folder) = place.parent() {
                    std::fs::create_dir_all(folder)?;
                }
                // (a link in its place is not written through)
                let _ = std::fs::remove_file(&place);
                let mut to = File::create(&place)?;
                if io::copy(&mut data, &mut to)? != size {
                    return Err(wrong("a damaged archive"));
                }
                let time: SystemTime = UNIX_EPOCH + Duration::from_secs(seconds);
                to.set_modified(time)?;
                drop(to);
                #[cfg(unix)]
                {
                    let mode = number(&r[100..108])? as u32 & 0o777;
                    let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
                    std::fs::set_permissions(&place, mode)?;
                }
            }
            _ => {}
        }
        let left = data.limit();
        skip(&mut from, left + gap)?;
        tell(&name);
    }
}

fn skip(from: &mut dyn Read, bytes: u64) -> io::Result<()> {
    if io::copy(&mut from.take(bytes), &mut io::sink())? == bytes {
        Ok(())
    } else {
        Err(wrong("a damaged archive"))
    }
}

/// `pax`'s lines: `<length> <key>=<value>`.
fn extended(mut text: &[u8], said: &mut Said) {
    while let Some(at) = text.iter().position(|&b| b == b' ') {
        let long = std::str::from_utf8(&text[..at]).ok();
        let Some(long) = long.and_then(|l| l.parse::<usize>().ok()) else {
            return;
        };
        if long <= at + 1 || long > text.len() {
            return;
        }
        let line = &text[at + 1..long - 1];
        text = &text[long..];
        let Some(at) = line.iter().position(|&b| b == b'=') else {
            continue;
        };
        let value = &line[at + 1..];
        let whole = || {
            let digits = value.split(|&b| b == b'.').next()?;
            std::str::from_utf8(digits).ok()?.parse().ok()
        };
        match &line[..at] {
            b"path" => said.name = Some(value.to_vec()),
            b"linkpath" => said.link = Some(value.to_vec()),
            b"size" => said.size = whole(),
            b"mtime" => said.seconds = whole(),
            _ => {}
        }
    }
}

/// An entry's place in the folder; a name that leaves it is refused.
fn inside(folder: &Path, name: &[u8]) -> io::Result<PathBuf> {
    let name = path_of(name);
    let mut place = folder.to_path_buf();
    for part in name.components() {
        match part {
            Component::Normal(n) => place.push(n),
            Component::CurDir => {}
            _ => return Err(wrong("a name outside the folder")),
        }
    }
    Ok(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_goes_into_a_file_and_comes_back() {
        let here = std::env::temp_dir().join(format!("larmorx-archive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&here);
        let (from, to) = (here.join("from"), here.join("to"));
        let long = "n".repeat(150);
        std::fs::create_dir_all(from.join("transforms")).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        let files = [
            ("a.mgz", 0),
            ("b.mgz", 511),
            ("c.mgz", 512),
            ("transforms/d.lta", 100_000),
            (&long[..], 7),
        ];
        let old = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for (name, size) in files {
            let text: Vec<u8> = (0..size).map(|k| (k % 251) as u8).collect();
            std::fs::write(from.join(name), &text).unwrap();
            let file = File::options().write(true).open(from.join(name)).unwrap();
            file.set_modified(old).unwrap();
        }
        // (the archive in the folder itself is no part of it)
        let file = from.join("r.tar");
        let mut told = Vec::new();
        write(&from, &file, &mut |n| told.push(n.to_vec())).unwrap();
        assert_eq!(told.len(), 7);
        assert_eq!(told[0], b"./");
        std::fs::write(to.join("a.mgz"), b"another").unwrap();
        read(&file, &to, &mut |_| {}).unwrap();
        for (name, _) in files {
            let (a, b) = (from.join(name), to.join(name));
            assert_eq!(std::fs::read(a).unwrap(), std::fs::read(&b).unwrap());
            assert_eq!(std::fs::metadata(&b).unwrap().modified().unwrap(), old);
        }
        assert!(!to.join("r.tar").exists());
        // what is no archive, and one that ends in the middle
        std::fs::write(here.join("x"), b"no archive\n").unwrap();
        assert!(read(&here.join("x"), &to, &mut |_| {}).is_err());
        let half = std::fs::read(&file).unwrap();
        std::fs::write(here.join("x"), &half[..half.len() / 2]).unwrap();
        assert!(read(&here.join("x"), &to, &mut |_| {}).is_err());
        std::fs::remove_dir_all(&here).unwrap();
    }

    #[test]
    fn a_name_that_leaves_the_folder_is_refused() {
        for name in [&b"../x"[..], b"/x", b"a/../../x"] {
            assert!(inside(Path::new("f"), name).is_err());
        }
        assert_eq!(
            inside(Path::new("f"), b"./a/b").unwrap(),
            Path::new("f/a/b")
        );
    }

    #[test]
    fn large_numbers_and_small_ones() {
        for value in [0, 7, 0o77_777_777_777, 1 << 40] {
            let mut field = [0; 12];
            put_number(&mut field, value);
            assert_eq!(number(&field).unwrap(), value);
        }
    }
}
