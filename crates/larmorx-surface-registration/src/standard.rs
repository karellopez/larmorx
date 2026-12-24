// SPDX-License-Identifier: Apache-2.0
//! The standards known by name: their files in larmorx's data cache, where they are fetched from, and
//! the check of their SHA-256 when they are read.
//!
//! `fsLR` is the sphere fMRIPrep's CIFTI files use, on its mesh of 164,000 vertices, with the average
//! sulcal depth of the Human Connectome Project's people: the two files a side that fMRIPrep gives
//! MSM. They belong to the HCP pipelines (their licence, of the BSD kind, allows copies with its
//! notice); larmorx holds no copy of them. The same bytes are in sMRIPrep's package.
//!
//! Nothing is downloaded here: [`missing`] says what to fetch, from where and into which folder,
//! and larmorx's Python package does it at the first use.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Error;
use crate::surface::{Surface, read_map};

/// The names.
pub const NAMES: &[&str] = &["fsLR"];

/// The environment variable that names larmorx's data cache (every tool's).
pub const CACHE_ENV: &str = "LARMORX_DATA_DIR";

const FOLDER: &str = "fsLR-164k";
const SOURCE: &str = "https://raw.githubusercontent.com/Washington-University/HCPpipelines/v5.0.0/global/templates/standard_mesh_atlases/";

/// A half of the brain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hemisphere {
    Left,
    Right,
}

impl Hemisphere {
    /// `L`, `lh`, `left` or `R`, `rh`, `right`, in any case.
    pub fn from_word(word: &str) -> Option<Hemisphere> {
        match word.to_ascii_lowercase().as_str() {
            "l" | "lh" | "left" => Some(Hemisphere::Left),
            "r" | "rh" | "right" => Some(Hemisphere::Right),
            _ => None,
        }
    }

    /// What a surface says of itself: the part of the brain its file names, else its file's name
    /// (`lh.sphere`, `sub-01_hemi-L_...`).
    pub fn of(surface: &Surface, path: Option<&Path>) -> Option<Hemisphere> {
        match surface.structure.as_str() {
            "CortexLeft" => return Some(Hemisphere::Left),
            "CortexRight" => return Some(Hemisphere::Right),
            _ => {}
        }
        let name = path?.file_name()?.to_str()?;
        let entity = |s: &str| s.contains("_hemi-") || s.starts_with("hemi-");
        let word = if entity(name) {
            let after = &name[name.find("hemi-")? + 5..];
            after.split(['_', '.']).next()?
        } else {
            name.split('.').next()?
        };
        match word {
            "lh" | "L" => Some(Hemisphere::Left),
            "rh" | "R" => Some(Hemisphere::Right),
            _ => None,
        }
    }

    /// The name GIFTI files give it.
    pub fn structure(self) -> &'static str {
        match self {
            Hemisphere::Left => "CortexLeft",
            Hemisphere::Right => "CortexRight",
        }
    }
}

struct Known {
    name: &'static str,
    bytes: u64,
    sha256: &'static str,
}

/// Each half's sphere and its sulcal map.
const KNOWN: [[Known; 2]; 2] = [
    [
        Known {
            name: "fsaverage.L_LR.spherical_std.164k_fs_LR.surf.gii",
            bytes: 3_614_784,
            sha256: "6968ef7d9638de54ade78cdbb7f0c6f25025c60477f72456ab2fb77c53a85cfa",
        },
        Known {
            name: "L.refsulc.164k_fs_LR.shape.gii",
            bytes: 846_142,
            sha256: "10f5e3fd775bb2f77278b0b69126f6f67abefb3c76de6f1233128d9914ddcb5c",
        },
    ],
    [
        Known {
            name: "fsaverage.R_LR.spherical_std.164k_fs_LR.surf.gii",
            bytes: 3_492_005,
            sha256: "85e718e424a1d87521fb0f3942538db16d8c745fe5b9ee20405baac2aff1dbb1",
        },
        Known {
            name: "R.refsulc.164k_fs_LR.shape.gii",
            bytes: 847_311,
            sha256: "4eefc7807cdd9076cfc9ffc933da3d0c100a4770d5359c3e5f4fb37d71097520",
        },
    ],
];

/// A file to fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToFetch {
    /// Its name in the folder.
    pub name: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: &'static str,
}

/// The folder of the files in larmorx's data cache: `$LARMORX_DATA_DIR`, else the platform's
/// user cache folder (`$XDG_CACHE_HOME` or `~/.cache` on Linux, `~/Library/Caches` on macOS,
/// `%LOCALAPPDATA%` on Windows) with `larmorx` in it. `env` reads the environment.
pub fn folder(env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let var = |n: &str| env(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = var(CACHE_ENV).or_else(|| {
        if cfg!(windows) {
            var("LOCALAPPDATA").map(|d| d.join("larmorx").join("cache"))
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|d| d.join("Library").join("Caches").join("larmorx"))
        } else {
            var("XDG_CACHE_HOME")
                .or_else(|| var("HOME").map(|d| d.join(".cache")))
                .map(|d| d.join("larmorx"))
        }
    })?;
    Some(base.join(FOLDER))
}

/// The files that are not in `folder` yet, both halves'.
pub fn missing(folder: &Path) -> Vec<ToFetch> {
    KNOWN
        .iter()
        .flatten()
        .filter(|k| !folder.join(k.name).is_file())
        .map(|k| ToFetch {
            name: k.name.to_owned(),
            url: format!("{SOURCE}{}", k.name),
            bytes: k.bytes,
            sha256: k.sha256,
        })
        .collect()
}

/// `name`'s sphere and sulcal map of one half, from `folder`; each file is checked against its
/// SHA-256.
pub fn read(
    name: &str,
    half: Hemisphere,
    folder: Option<&Path>,
) -> Result<(Surface, Vec<f64>), Error> {
    if !NAMES.contains(&name) {
        return Err(Error::Input(format!(
            "no standard is named '{name}': {}",
            NAMES.join(", ")
        )));
    }
    let folder = folder.ok_or_else(|| {
        Error::Input(format!(
            "no folder for larmorx's data cache: set {CACHE_ENV}"
        ))
    })?;
    let [sphere, map] = &KNOWN[half as usize];
    let mut paths = [sphere, map].map(|k| (k, folder.join(k.name)));
    for (known, path) in &mut paths {
        let Ok(bytes) = std::fs::read(&*path) else {
            return Err(Error::Input(format!(
                "{name}'s file {} is not in {}: larmorx's Python package fetches it at the first \
                 use; without it save {SOURCE}{} there",
                known.name,
                folder.display(),
                known.name,
            )));
        };
        let sum: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if sum != known.sha256 {
            return Err(Error::File(
                path.display().to_string(),
                format!("its SHA-256 is {sum}, not {}: remove it", known.sha256),
            ));
        }
    }
    let mut surface = Surface::read(&paths[0].1)?;
    surface.structure = half.structure().to_owned();
    Ok((surface, read_map(&paths[1].1)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_says_which_half_it_is() {
        let unsaid = Surface::default();
        let of = |name: &str| Hemisphere::of(&unsaid, Some(Path::new(name)));
        assert_eq!(of("/a/rh.b/lh.sphere"), Some(Hemisphere::Left));
        assert_eq!(of("rh.sphere.surf.gii"), Some(Hemisphere::Right));
        assert_eq!(
            of("sub-01_hemi-R_desc-x_sphere.surf.gii"),
            Some(Hemisphere::Right)
        );
        assert_eq!(of("hemi-L_sphere.surf.gii"), Some(Hemisphere::Left));
        assert_eq!(of("sphere.surf.gii"), None);
        assert_eq!(Hemisphere::of(&unsaid, None), None);
        let said = Surface {
            structure: "CortexRight".to_owned(),
            ..Surface::default()
        };
        assert_eq!(
            Hemisphere::of(&said, Some(Path::new("lh.sphere"))),
            Some(Hemisphere::Right)
        );
        assert_eq!(Hemisphere::from_word("LH"), Some(Hemisphere::Left));
        assert_eq!(Hemisphere::from_word("both"), None);
    }

    #[test]
    fn the_files_are_named_and_checked() {
        let cache = tempfile::tempdir().unwrap();
        let env = |n: &str| (n == CACHE_ENV).then(|| cache.path().as_os_str().to_owned());
        let at = folder(&env).unwrap();
        assert!(at.starts_with(cache.path()) && at.ends_with("fsLR-164k"));
        assert!(folder(&|_| None).is_none());
        let all = missing(&at);
        assert_eq!(all.len(), 4);
        assert!(
            all.iter()
                .all(|f| f.url.ends_with(&f.name) && f.sha256.len() == 64)
        );
        let said = read("fsLR", Hemisphere::Left, Some(&at)).unwrap_err();
        assert!(said.to_string().contains("fetches it at the first use"));
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join(&all[0].name), "something else").unwrap();
        assert_eq!(missing(&at).len(), 3);
        let said = read("fsLR", Hemisphere::Left, Some(&at)).unwrap_err();
        assert!(said.to_string().contains("its SHA-256 is"), "{said}");
        let said = read("fsaverage", Hemisphere::Left, Some(&at)).unwrap_err();
        assert_eq!(said.to_string(), "no standard is named 'fsaverage': fsLR");
        let said = read("fsLR", Hemisphere::Left, None).unwrap_err();
        assert!(said.to_string().ends_with("set LARMORX_DATA_DIR"));
    }
}
