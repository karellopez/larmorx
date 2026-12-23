// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The text protocol inside a Siemens DICOM file (`### ASCCONV BEGIN ... ### ASCCONV END ###`,
//! lines `name = value`): `SiemensAsciiTagEx` and `SiemensAsciiTag` (`utils/DICOMRead.cpp` 1524
//! and 1712). The first reads the output of the system's `strings` command on the file, the second
//! the file itself; the port finds the text lines in the file as GNU `strings` does and runs no
//! command. FS-2018: a file name with a blank or another character the shell reads.

use larmorx_core::defects::FS_2018;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::utils::resolve;

use super::object::{Reader, c_text};

const BEGIN: &[u8] = b"### ASCCONV BEGIN";
const END: &[u8] = b"### ASCCONV END ###";

/// The protocol's lines of the last file asked, as each function sees them.
#[derive(Default)]
pub struct Protocol {
    file: String,
    /// `SiemensAsciiTagEx`' list.
    strings: Vec<Vec<u8>>,
    /// The lines from the first `BEGIN` on that `SiemensAsciiTag` walks; `None` without one.
    lines: Option<Vec<Vec<u8>>>,
}

/// GNU `strings`' lines: runs of at least four printable characters or tabs.
fn strings(b: &[u8]) -> impl Iterator<Item = &[u8]> {
    b.split(|&c| !(c == b'\t' || (0x20..0x7f).contains(&c)))
        .filter(|s| s.len() >= 4)
}

/// The words of a line as `sscanf`'s `%s` takes them.
fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    c_text(line)
        .split(|c| matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'))
        .filter(|w| !w.is_empty())
}

/// The third word of the lines whose first is `tag`.
fn values<'a>(lines: &'a [Vec<u8>], tag: &'a str) -> impl Iterator<Item = Vec<u8>> + 'a {
    lines.iter().filter_map(move |l| {
        let mut w = words(l);
        (w.next() == Some(tag.as_bytes())).then(|| w.nth(1).unwrap_or(b"").to_vec())
    })
}

impl Protocol {
    fn read(r: &mut Reader, file: &str) -> Result<Protocol, Fatal> {
        let Ok(b) = std::fs::read(resolve(r.dir, file)) else {
            r.say(&format!("ERROR: could not open dicom file {file}"));
            return Err(Fatal::Exit(1));
        };
        let mut p = Protocol {
            file: file.to_owned(),
            ..Protocol::default()
        };
        let mut inside = false;
        // (`fgets` with 1,024 bytes: a longer line in pieces)
        for piece in strings(&b).flat_map(|s| s.chunks(1023)) {
            if piece.starts_with(BEGIN) {
                inside = true;
            } else if piece.starts_with(END) {
                inside = false;
            }
            if inside {
                p.strings.push(piece.to_vec());
            }
        }
        if let Some(at) = b.windows(BEGIN.len()).position(|w| w == BEGIN) {
            let mut lines = Vec::new();
            for piece in b[at..]
                .split_inclusive(|&c| c == b'\n')
                .flat_map(|s| s.chunks(3999))
            {
                if piece.starts_with(END) {
                    break;
                }
                lines.push(piece.to_vec());
            }
            p.lines = Some(lines);
        }
        // the shell reads the name in `strings <file>` (its round and square brackets are escaped)
        let special = |c: char| c.is_ascii_whitespace() || "\"'`$&;|<>*?!~#\\{}".contains(c);
        if file.contains(special) {
            r.g.notices.add(
                &FS_2018,
                format!("SiemensAsciiTagEx: the protocol of {file}: FreeSurfer finds none"),
            );
            if r.g.notices.reproduce() {
                p.strings.clear();
            }
        }
        Ok(p)
    }
}

impl Reader<'_, '_> {
    fn protocol(&mut self, file: &str) -> Result<&Protocol, Fatal> {
        if self.protocol.file != file {
            self.protocol = Protocol::read(self, file)?;
        }
        Ok(&self.protocol)
    }

    /// `SiemensAsciiTagEx(file, tag, 0)`: the value of the last line that names `tag`, of the whole
    /// file's protocols.
    pub fn ascii_ex(&mut self, file: &str, tag: &str) -> Result<Option<Vec<u8>>, Fatal> {
        if self.env.get("USE_SIEMENSASCIITAG").is_some() {
            return self.ascii(file, tag);
        }
        Ok(values(&self.protocol(file)?.strings, tag).last())
    }

    /// `SiemensAsciiTag(file, tag, 0)`: the value of the first line that names `tag` in the first
    /// protocol.
    pub fn ascii(&mut self, file: &str, tag: &str) -> Result<Option<Vec<u8>>, Fatal> {
        let p = self.protocol(file)?;
        Ok(p.lines.as_ref().and_then(|l| values(l, tag).next()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_words() {
        let b = b"\0\x01abc\0abcd\n\tx=1 \xff### ASCCONV BEGIN\0a = 1\n";
        let s: Vec<&[u8]> = strings(b).collect();
        assert_eq!(s, [&b"abcd"[..], b"\tx=1 ", b"### ASCCONV BEGIN", b"a = 1"]);
        let l = vec![b"a = 1\n".to_vec(), b"b =\n".to_vec(), b"a = 2 3".to_vec()];
        assert_eq!(values(&l, "a").collect::<Vec<_>>(), [b"1", b"2"]);
        assert_eq!(values(&l, "b").next().as_deref(), Some(&b""[..]));
    }
}
