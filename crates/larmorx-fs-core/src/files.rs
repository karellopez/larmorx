// SPDX-License-Identifier: Apache-2.0
//! File names as bytes, and the file helpers of spec §10 that need the file system.

use std::path::PathBuf;

/// A path from a C string's bytes (Unix: as they are; elsewhere: its UTF-8 reading, lossily).
pub fn path_of(name: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(name))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(name).into_owned())
    }
}

/// Whether a byte of a name parts its folders: `/`, and `\\` too on Windows, where paths are written with it
/// (FreeSurfer runs on neither).
pub fn is_separator(b: u8) -> bool {
    b == b'/' || (cfg!(windows) && b == b'\\')
}

/// The place of a name's last separator.
pub fn last_separator(name: &[u8]) -> Option<usize> {
    name.iter().rposition(|&b| is_separator(b))
}

/// Whether a name says its folder: it holds a separator, or on Windows a drive (`C:name`).
pub fn has_folder(name: &[u8]) -> bool {
    last_separator(name).is_some() || (cfg!(windows) && name.get(1) == Some(&b':'))
}

/// `FileExists`: whether the file opens for reading (a directory does, on Linux; a file without
/// read permission does not). FreeSurfer's `errno` is left unchanged.
pub fn file_exists(name: &[u8]) -> bool {
    !name.is_empty() && std::fs::File::open(path_of(name)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_of_names() {
        assert!(has_folder(b"a/b.mgz") && !has_folder(b"b.mgz"));
        assert_eq!(last_separator(b"a/b/c"), Some(3));
        let windows = cfg!(windows);
        for name in [&b"C:\\data\\b.mgz"[..], b"data\\b.mgz", b"C:b.mgz"] {
            assert_eq!(has_folder(name), windows);
        }
    }
}
