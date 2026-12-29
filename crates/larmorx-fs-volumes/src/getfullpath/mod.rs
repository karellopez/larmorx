// SPDX-License-Identifier: Apache-2.0
//! `getfullpath` (`specs/getfullpath.md`): the full name of a file, its folder's physical path (every
//! link resolved), `/` and its last component.
//!
//! The name is taken as given (§2). FreeSurfer's program is a tcsh script that reads the name again
//! as shell words (§3): `reproduce` gives its answer ([`tcsh`], on Unix), and a notice names the
//! cause when the two differ.

#[cfg(unix)]
mod pattern;
#[cfg(unix)]
mod tcsh;

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use larmorx_core::defects::{Defect, FS_1173, FS_1174, FS_1175, FS_1176};
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::{Here, as_path};
use larmorx_fs_core::{Process, Stop};

/// What a run prints, and its exit status.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Answer {
    status: i32,
    out: Vec<u8>,
    err: Vec<u8>,
}

/// Why a name has no full name; the message FreeSurfer's script prints ([`Failure::message`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The name is empty.
    NoName,
    /// Its folder does not exist.
    NotFound(Vec<u8>),
    /// Its folder is a file.
    NotAFolder(Vec<u8>),
    /// Its folder cannot be entered.
    Denied(Vec<u8>),
}

impl Failure {
    /// The message, and whether it goes to standard output.
    pub fn message(&self) -> (Vec<u8>, bool) {
        match self {
            Failure::NoName => (b"getfullpath filename".to_vec(), true),
            Failure::NotFound(d) => ([b"ERROR: cannot find ", &d[..]].concat(), true),
            Failure::NotAFolder(d) => ([&d[..], b": Not a directory."].concat(), false),
            Failure::Denied(d) => ([&d[..], b": Permission denied."].concat(), false),
        }
    }
}

/// The command line: the first argument is the name, the others are not read.
pub(crate) fn program(process: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let name = argv.get(1).map_or(&b""[..], Vec::as_slice);
    let folder = Here::now().folder().map_or_else(
        || std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        PathBuf::from,
    );
    let mut answer = plain(name, &folder);
    if argv.len() > 1 {
        answer = with_tcsh(process, name, argv.len() - 1, &folder, answer);
    }
    process.put_out(&answer.out);
    process.put_err(&answer.err);
    Ok(answer.status)
}

fn plain(name: &[u8], folder: &Path) -> Answer {
    let line = |text: &[u8]| [text, b"\n"].concat();
    match full_path(name, folder) {
        Ok(path) => Answer {
            out: line(&path),
            ..Answer::default()
        },
        Err(failure) => {
            let (text, to_out) = failure.message();
            let (out, err) = if to_out {
                (line(&text), Vec::new())
            } else {
                (Vec::new(), line(&text))
            };
            let status = 1;
            Answer { status, out, err }
        }
    }
}

fn is_separator(b: u8) -> bool {
    b == b'/' || (cfg!(windows) && b == b'\\')
}

/// The name without its trailing separators, and where its last component starts.
fn last_component(name: &[u8]) -> (&[u8], usize) {
    let end = name.iter().rposition(|b| !is_separator(*b));
    let name = &name[..end.map_or(0, |e| e + 1)];
    let start = name.iter().rposition(|b| is_separator(*b));
    (name, start.map_or(0, |s| s + 1))
}

/// GNU `dirname` of a name that is not empty.
fn dirname(name: &[u8]) -> &[u8] {
    let (whole, start) = last_component(name);
    if start == 0 {
        // no separator left: `/` for a name of separators only
        return if whole.is_empty() && !name.is_empty() {
            &name[..1]
        } else {
            b"."
        };
    }
    let folder = &whole[..start];
    match folder.iter().rposition(|b| !is_separator(*b)) {
        Some(end) => &folder[..=end],
        None => &folder[..1],
    }
}

/// GNU `basename` of a name.
fn basename(name: &[u8]) -> &[u8] {
    let (whole, start) = last_component(name);
    if whole.is_empty() {
        &name[..name.len().min(1)]
    } else {
        &whole[start..]
    }
}

/// The physical path of the folder `name` (relative to `from`), as `pwd` prints it once there.
fn enter(name: &[u8], from: &Path) -> Result<PathBuf, Failure> {
    let folder = from.join(as_path(name));
    let kind = std::fs::metadata(&folder).map_err(|_| Failure::NotFound(name.to_vec()))?;
    if !kind.is_dir() {
        return Err(Failure::NotAFolder(name.to_vec()));
    }
    // a folder without the search permission exists but cannot be entered
    let refused = |e: std::io::Error| match e.kind() {
        ErrorKind::PermissionDenied => Failure::Denied(name.to_vec()),
        _ => Failure::NotFound(name.to_vec()),
    };
    std::fs::metadata(folder.join(".")).map_err(refused)?;
    std::fs::canonicalize(&folder).map_err(refused)
}

/// A physical path's bytes; on Windows without the `\\?\` form and with `/` between folders.
fn printed(path: &Path) -> Vec<u8> {
    let bytes = os_bytes(path.as_os_str());
    if !cfg!(windows) {
        return bytes;
    }
    let (start, rest) = match bytes.strip_prefix(br"\\?\") {
        Some(rest) => match rest.strip_prefix(br"UNC\") {
            Some(share) => (&b"//"[..], share),
            None => (&b""[..], rest),
        },
        None => (&b""[..], &bytes[..]),
    };
    let rest = rest.iter().map(|b| if *b == b'\\' { b'/' } else { *b });
    start.iter().copied().chain(rest).collect()
}

/// The full name of `name`, a relative one taken in `folder`.
pub fn full_path(name: &[u8], folder: &Path) -> Result<Vec<u8>, Failure> {
    if name.is_empty() {
        return Err(Failure::NoName);
    }
    let path = printed(&enter(dirname(name), folder)?);
    Ok([&path[..], b"/", basename(name)].concat())
}

/// The answer in the process's mode: `plain`, or tcsh's in `reproduce`; a notice when they differ.
#[cfg(unix)]
fn with_tcsh(p: &mut Process, name: &[u8], args: usize, folder: &Path, plain: Answer) -> Answer {
    let theirs = tcsh::answer(name, args, &p.env, folder);
    if theirs.as_ref() == Ok(&plain) {
        return plain;
    }
    let (defect, cause) = cause(name, folder);
    match theirs {
        Err(tcsh::NotReproduced) => {
            let detail = "the name as given: FreeSurfer's script reads this name as shell words in \
                          a way larmorx does not reproduce";
            p.note(&FS_1173, detail);
            plain
        }
        Ok(theirs) if p.mode().reproduce() => {
            p.note(
                defect,
                format!("{cause} read as FreeSurfer's script reads it"),
            );
            theirs
        }
        Ok(_) => {
            p.note(defect, format!("{cause} taken as given"));
            plain
        }
    }
}

#[cfg(not(unix))]
fn with_tcsh(_: &mut Process, _: &[u8], _: usize, _: &Path, plain: Answer) -> Answer {
    plain
}

/// Which defect makes the script's answer differ, and in what (§4).
#[cfg(unix)]
fn cause(name: &[u8], folder: &Path) -> (&'static Defect, &'static str) {
    let words = |b: &u8| b" \t*?[{".contains(b);
    if name.starts_with(b"-") && name != b"-" {
        return (&FS_1175, "a name that starts with a dash");
    }
    let stack = dirname(name)
        .strip_prefix(b"+")
        .is_some_and(|n| !n.is_empty() && n.iter().all(u8::is_ascii_digit));
    let start = matches!(name.first(), None | Some(b'~' | b'='));
    if start || stack || name.iter().any(words) {
        return (&FS_1173, "a name with blanks, patterns or a shell's marks");
    }
    let path = enter(dirname(name), folder).map_or(Vec::new(), |p| printed(&p));
    if path.iter().any(words) {
        return (&FS_1176, "a folder's path with blanks or patterns");
    }
    if name.contains(&b'\\') || path.contains(&b'\\') {
        return (&FS_1174, "a name or a folder's path with backslashes");
    }
    (&FS_1173, "a name with a shell's marks")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirname_and_basename_are_gnus() {
        for (name, folder, base) in [
            ("a", ".", "a"),
            ("a/b", "a", "b"),
            ("a//b//", "a", "b"),
            ("/a", "/", "a"),
            ("//a", "/", "a"),
            ("/", "/", "/"),
            ("///", "/", "/"),
            ("a/.", "a", "."),
            ("/.", "/", "."),
            ("d1/", ".", "d1"),
        ] {
            let got = (dirname(name.as_bytes()), basename(name.as_bytes()));
            assert_eq!(got, (folder.as_bytes(), base.as_bytes()), "{name}");
        }
    }

    #[test]
    fn the_name_as_given() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir(root.join("a b")).unwrap();
        std::fs::write(root.join("file"), "").unwrap();
        let path = |name: &str| full_path(name.as_bytes(), &root);
        let start = String::from_utf8(printed(&root)).unwrap();
        assert_eq!(path("a b/x y"), Ok(format!("{start}/a b/x y").into_bytes()));
        assert_eq!(path("a b/../q"), Ok(format!("{start}/q").into_bytes()));
        assert_eq!(path("a b"), Ok(format!("{start}/a b").into_bytes()));
        assert_eq!(path(""), Err(Failure::NoName));
        assert_eq!(path("no/x"), Err(Failure::NotFound(b"no".to_vec())));
        assert_eq!(path("file/x"), Err(Failure::NotAFolder(b"file".to_vec())));
    }

    /// A name of each of the script's rules, and what it answers (observed on FreeSurfer 8.2.0's
    /// script; the whole comparison: the parity suite `freesurfer-file-names`).
    #[cfg(unix)]
    #[test]
    fn the_name_as_tcsh_reads_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        for d in ["d1", "real", "+1", "t  b"] {
            std::fs::create_dir(root.join(d)).unwrap();
        }
        for f in ["d1/x.mgz", "a", "B", "t  b/z"] {
            std::fs::write(root.join(f), "").unwrap();
        }
        let env = larmorx_fs_core::Environment::from_pairs(
            [("HOME", root.join("real").as_os_str())].map(|(k, v)| (k, os_bytes(v))),
        );
        let here = printed(&root);
        let ask = |name: &str| {
            let a = tcsh::answer(name.as_bytes(), 1, &env, &root).unwrap();
            let text = [&a.out[..], b"|", &a.err].concat();
            let text = String::from_utf8(text).unwrap();
            (
                a.status,
                text.replace(std::str::from_utf8(&here).unwrap(), "<D>"),
            )
        };
        for (name, status, text) in [
            ("d1/x.mgz", 0, "<D>/d1/x.mgz\n|"),
            ("d1/x*", 0, "<D>/d1/x.mgz\n|"),
            ("d1/q y=3 z", 0, "<D>/d1/q\n|"),
            ("d1/q fname = real/r", 0, "<D>/real/r\n|"),
            ("~/x", 0, "<D>/real/x\n|"),
            ("=0/x", 0, "<D>/x\n|"),
            ("a{}b", 0, "<D>/ab\n|"),
            ("d1/\\t", 0, "<D>/d1/\t\n|"),
            ("t??b/z", 1, "|if: Expression Syntax.\n"),
            (
                "d1/q 9",
                1,
                "|set: Variable name must begin with a letter.\n",
            ),
            (
                "d1/q x.y",
                1,
                "|set: Variable name must contain alphanumeric characters.\n",
            ),
            ("d1/q v[1]=2", 1, "|v: Undefined variable.\n"),
            ("nosuch*", 1, "|set: No match.\n"),
            ("{a,B}", 1, "|if: Expression Syntax.\n"),
            ("a{", 1, "|Missing '}'.\n"),
            ("=1/x", 1, "|Directory stack not that deep.\n"),
            ("+1/f", 1, "|pushd: Directory stack not that deep.\n"),
            ("%/x", 1, "|if: Missing file name.\n"),
            ("( a / )", 1, "|Division by 0.\n"),
            ("nosuch/x", 1, "ERROR: cannot find nosuch\n|"),
            ("a/x", 1, "|a: Not a directory.\n"),
        ] {
            assert_eq!(ask(name), (status, text.to_owned()), "{name}");
        }
        let (status, text) = ask("-x");
        assert!(
            status == 1 && text.starts_with("|dirname: invalid option -- 'x'\n"),
            "{text}"
        );
        assert!(tcsh::answer(b"[a-c]", 1, &env, &root).is_err());
    }
}
