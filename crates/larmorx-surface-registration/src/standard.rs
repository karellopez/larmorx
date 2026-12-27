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
//! and the `larmorx` command and larmorx's Python package do it at the first use, by the library's one
//! service ([`larmorx_core::assets`], whose table has the files' addresses, sizes and SHA-256).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use larmorx_core::assets::{self, table};
pub use larmorx_core::assets::{CACHE_ENV, ToFetch};

use crate::Error;
use crate::surface::{Surface, read_map};

/// The names.
pub const NAMES: &[&str] = &["fsLR"];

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

    /// The part of the brain a surface says it is.
    pub fn of(surface: &Surface) -> Option<Hemisphere> {
        match surface.structure.as_str() {
            "CortexLeft" => Some(Hemisphere::Left),
            "CortexRight" => Some(Hemisphere::Right),
            _ => None,
        }
    }

    /// What a file's name says: `lh.sphere`, `sub-01_hemi-L_...`.
    pub fn of_name(path: &Path) -> Option<Hemisphere> {
        let name = path.file_name()?.to_str()?;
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

/// The folder of the files in larmorx's data cache ([`assets::cache_dir`]). `env` reads the environment.
pub fn folder(env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    Some(assets::cache_dir(env)?.join(table::FSLR.folder))
}

/// The files that are not in `folder` yet, both halves'.
pub fn missing(folder: &Path) -> Vec<ToFetch> {
    assets::to_fetch(&table::FSLR, folder, |_| true)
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
    // (the table's files: the left half's sphere and sulcal map, then the right half's)
    let k = 2 * half as usize;
    let mut paths = [k, k + 1].map(|k| {
        (
            &table::FSLR.files[k],
            folder.join(table::FSLR.files[k].path),
        )
    });
    for (known, path) in &mut paths {
        let Ok(bytes) = std::fs::read(&*path) else {
            return Err(Error::Input(format!(
                "{name}'s file {} is not in {}: larmorx fetches it at the first use (`larmorx fetch \
                 {}` ahead of it); by hand, save {} there",
                known.path,
                folder.display(),
                table::FSLR.name,
                known.url().unwrap_or_default(),
            )));
        };
        let sum = assets::sha256(&bytes);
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
        let of = |name: &str| Hemisphere::of_name(Path::new(name));
        assert_eq!(of("/a/rh.b/lh.sphere"), Some(Hemisphere::Left));
        assert_eq!(of("rh.sphere.surf.gii"), Some(Hemisphere::Right));
        assert_eq!(
            of("sub-01_hemi-R_desc-x_sphere.surf.gii"),
            Some(Hemisphere::Right)
        );
        assert_eq!(of("hemi-L_sphere.surf.gii"), Some(Hemisphere::Left));
        assert_eq!(of("sphere.surf.gii"), None);
        assert_eq!(Hemisphere::of(&Surface::default()), None);
        let said = Surface {
            structure: "CortexRight".to_owned(),
            ..Surface::default()
        };
        assert_eq!(Hemisphere::of(&said), Some(Hemisphere::Right));
        assert_eq!(Hemisphere::from_word("LH"), Some(Hemisphere::Left));
        assert_eq!(Hemisphere::from_word("both"), None);
    }

    #[test]
    fn the_files_are_named_and_checked() {
        let cache = tempfile::tempdir().unwrap();
        let env = |n: &str| (n == CACHE_ENV).then(|| cache.path().as_os_str().to_owned());
        let at = folder(&env).unwrap();
        assert!(at.starts_with(cache.path()) && at.ends_with("fsLR-164k"));
        for (half, k) in [("L", 0), ("R", 2)] {
            let [sphere, map] = [k, k + 1].map(|k| table::FSLR.files[k].path);
            assert!(
                sphere.starts_with(&format!("fsaverage.{half}_LR.spherical")),
                "{sphere}"
            );
            assert!(map.starts_with(&format!("{half}.refsulc.")), "{map}");
        }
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
