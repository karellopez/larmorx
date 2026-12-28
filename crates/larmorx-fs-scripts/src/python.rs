// SPDX-License-Identifier: Apache-2.0
//! What FreeSurfer's Python scripts say when Python itself ends them: the last line of a traceback, on standard error, status 1. (The lines before it
//! quote the script; larmorx has none.)

use larmorx_core::defects::FS_2023;
use larmorx_core::python::argparse::py_repr_str;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::{Process, Stop};

use crate::frame::there;
use crate::shell::why;

/// Python's `repr` of a text: the characters that are not printed (blanks of other kinds, marks without a form) by their numbers.
pub(crate) fn repr(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for c in py_repr_str(text).chars() {
        // (the first character's rule is another one in Rust)
        let hidden = || ['a', c].iter().collect::<String>().escape_debug().nth(1) == Some('\\');
        out += &match u32::from(c) {
            n if n < 0x80 || !hidden() => String::from(c),
            n if n < 0x100 => format!("\\x{n:02x}"),
            n if n < 0x1_0000 => format!("\\u{n:04x}"),
            n => format!("\\U{n:08x}"),
        };
    }
    out
}

/// The end at an error of Python's.
pub(crate) fn end(p: &mut Process, text: &str) -> Stop {
    p.put_err(format!("{text}\n").as_bytes());
    Stop::Exit(1)
}

/// FreeSurfer's own Python, which is started from FreeSurfer's folder; larmorx needs neither (FS-2023).
pub(crate) fn sourced(p: &mut Process) -> Result<(), Stop> {
    let home = p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec);
    if p.mode().fix() || home.is_some_and(|h| !h.is_empty() && there(&h)) {
        return Ok(());
    }
    p.note(&FS_2023, "FreeSurfer's end");
    p.put_out(b"error: freesurfer has not been properly sourced\n");
    Err(Stop::Exit(1))
}

/// The end where the script asks for an argument that was not given.
pub(crate) fn too_few(p: &mut Process) -> Stop {
    end(p, "IndexError: list index out of range")
}

/// Python's words for a file that cannot be opened or read.
pub(crate) fn os_error(name: &[u8], e: &std::io::Error) -> String {
    let number = errno_of(e);
    let class = match number {
        1 | 13 => "PermissionError",
        2 => "FileNotFoundError",
        17 => "FileExistsError",
        20 => "NotADirectoryError",
        21 => "IsADirectoryError",
        _ => "OSError",
    };
    let name = repr(&String::from_utf8_lossy(name));
    format!("{class}: [Errno {number}] {}: {name}", why(e))
}

/// A file's text, or Python's error: a file that cannot be read, bytes that are no UTF-8.
pub(crate) fn text_of(name: &[u8]) -> Result<String, String> {
    let bytes = std::fs::read(path_of(name)).map_err(|e| os_error(name, &e))?;
    String::from_utf8(bytes).map_err(|e| {
        let (at, bytes) = (e.utf8_error().valid_up_to(), e.as_bytes());
        let first = bytes[at];
        let long = e.utf8_error().error_len();
        let reason = match long {
            None => "unexpected end of data",
            Some(_) if !(0xc2..0xf5).contains(&first) => "invalid start byte",
            Some(_) => "invalid continuation byte",
        };
        let last = at + long.unwrap_or(bytes.len() - at) - 1;
        let which = if last > at {
            format!("bytes in position {at}-{last}")
        } else {
            format!("byte 0x{first:02x} in position {at}")
        };
        format!("UnicodeDecodeError: 'utf-8' codec can't decode {which}: {reason}")
    })
}

/// Python's `['a', "it's"]`.
pub(crate) fn listed(words: &[String]) -> String {
    let words: Vec<String> = words.iter().map(|w| repr(w)).collect();
    format!("[{}]", words.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_that_are_not_printed() {
        assert_eq!(
            repr("\u{feff}a é\u{301}\u{a0}\n"),
            "'\\ufeffa é\u{301}\\xa0\\n'"
        );
        assert_eq!(repr("\u{e000}\u{10ffff}"), "'\\ue000\\U0010ffff'");
    }

    #[test]
    fn python_errors() {
        let at = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = at.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            larmorx_fs_core::env::os_bytes(path.as_os_str())
        };
        assert_eq!(text_of(&file("a", "é".as_bytes())).unwrap(), "é");
        for (bytes, end) in [
            (
                &b"ab\xe9\n"[..],
                "byte 0xe9 in position 2: invalid continuation byte",
            ),
            (b"\xff", "byte 0xff in position 0: invalid start byte"),
            (
                b"a\xe2\x82",
                "bytes in position 1-2: unexpected end of data",
            ),
        ] {
            let said = text_of(&file("b", bytes)).unwrap_err();
            assert_eq!(
                said,
                format!("UnicodeDecodeError: 'utf-8' codec can't decode {end}")
            );
        }
        let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
        let said = os_error(b"x/y", &missing);
        assert!(said.starts_with("FileNotFoundError: [Errno 2] ") && said.ends_with(": 'x/y'"));
        assert_eq!(listed(&["a".into(), "it's".into()]), "['a', \"it's\"]");
    }
}
