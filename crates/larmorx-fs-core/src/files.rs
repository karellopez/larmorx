// SPDX-License-Identifier: Apache-2.0
//! File names as bytes, and the file helpers of spec §10 that need the file system.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

thread_local! {
    static HERE: RefCell<Here> = const { RefCell::new(Here(None)) };
}

/// Where a program's relative names start: the process's working folder, or a folder of the program's own. FreeSurfer's scripts go into a
/// subject's folder and name files from there, and such names stand in the outputs; several programs of one process can each have a folder
/// this way. It belongs to a thread: one that starts others and has them open files hands it on ([`Here::now`] before, [`Here::enter`] in
/// the new thread; `larmorx_fs_surf::threads` and the readers do).
#[derive(Clone, Debug, Default)]
pub struct Here(Option<Arc<Path>>);

impl Here {
    /// The folder of this name, from the one in use, as `cd` finds it: the whole physical path.
    pub fn at(folder: &[u8]) -> std::io::Result<Here> {
        let there = path_of(folder);
        // (Windows: the form of a path that every program takes)
        let whole = if cfg!(windows) {
            std::path::absolute(&there)?
        } else {
            std::fs::canonicalize(&there)?
        };
        if !std::fs::metadata(&whole)?.is_dir() {
            return Err(std::io::ErrorKind::NotADirectory.into());
        }
        Ok(Here(Some(whole.into())))
    }

    /// This thread's.
    pub fn now() -> Here {
        HERE.with_borrow(Here::clone)
    }

    /// `work` with the relative names from here.
    pub fn enter<T>(&self, work: impl FnOnce() -> T) -> T {
        struct Back(Here);
        impl Drop for Back {
            fn drop(&mut self) {
                HERE.set(std::mem::take(&mut self.0));
            }
        }
        let _back = Back(HERE.replace(self.clone()));
        work()
    }

    /// The relative names from here for as long as this thread lives: for one of a team that works for this program alone.
    pub fn stay(&self) {
        HERE.set(self.clone());
    }

    /// The folder, when it is not the process's.
    pub fn folder(&self) -> Option<&Path> {
        self.0.as_deref()
    }
}

/// The path of a file a program names: a relative name starts from [`Here`].
pub fn path_of(name: &[u8]) -> PathBuf {
    let path = as_path(name);
    match HERE.with_borrow(|h| h.0.clone()) {
        // (no name stays none)
        Some(here) if !name.is_empty() => here.join(path),
        _ => path,
    }
}

/// A path from a C string's bytes, whatever it is for (Unix: as they are; elsewhere: its UTF-8 reading, lossily).
pub fn as_path(name: &[u8]) -> PathBuf {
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
    fn a_folder_of_its_own_for_each_thread() {
        let mut top = std::env::temp_dir();
        top.push(format!("larmorx-here-{}", std::process::id()));
        std::fs::create_dir_all(top.join("two/deep")).expect("folders");
        let name = |p: &Path| crate::env::os_bytes(p.as_os_str());
        let here = Here::at(&name(&top)).expect("the folder");
        let before = crate::system::working_directory();
        std::thread::scope(|s| {
            for sub in ["two", "two/deep"] {
                let here = &here;
                s.spawn(move || {
                    here.enter(|| {
                        // (a name of a folder starts from the one in use)
                        let own = Here::at(sub.as_bytes()).expect("the folder");
                        own.enter(|| std::fs::write(path_of(b"a.txt"), sub).expect("a file"));
                        assert!(!path_of(b"a.txt").exists());
                        let read = std::fs::read(path_of(format!("{sub}/a.txt").as_bytes()));
                        assert_eq!(read.expect("the file"), sub.as_bytes());
                        let whole = own.folder().expect("a folder");
                        let of = own.enter(crate::system::working_directory);
                        assert_eq!(of, Some(name(whole)));
                        assert_eq!(path_of(&name(whole)), whole);
                    });
                });
            }
        });
        // (no name is no file, and what is no name stays as it is)
        here.enter(|| {
            assert_eq!(path_of(b""), PathBuf::new());
            assert_eq!(as_path(b"a.txt"), PathBuf::from("a.txt"));
        });
        assert_eq!(crate::system::working_directory(), before);
        assert!(Here::at(&name(&top.join("none"))).is_err());
        assert!(Here::at(&name(&top.join("two/a.txt"))).is_err());
        std::fs::remove_dir_all(&top).expect("its own files");
    }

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
