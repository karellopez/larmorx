// SPDX-License-Identifier: Apache-2.0
//! The target atlas and its mask (spec §3.2): where they are, the check of their SHA-256, and the
//! only values the registration uses: the atlas at the lattice points of §4.5.
//!
//! The two files hold 128 MB of single-precision numbers; the similarity reads the atlas at 5, 9
//! and 12 mm lattices only (24,389 points at most), so they are read plane by plane, hashed, and
//! only those values are kept.

use std::io::Read;
use std::path::{Path, PathBuf};

use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

use super::mat::{self, Affine};
use super::similarity::Lattice;

/// The default atlas (`--atlas`'s default).
pub const ATLAS: &str = "711-2C_as_mni_average_305";
/// The mask of every atlas.
pub const MASK: &str = "711-2B_as_mni_average_305_mask";
/// The atlas's grid: 256³ voxels of 1 mm.
pub const SIDE: usize = 256;

/// FreeSurfer's public content store (spec §3.2), where the fetched files come from.
const STORE: &str =
    "https://surfer.nmr.mgh.harvard.edu/pub/dist/freesurfer/repo/annex.git/annex/objects/";

/// A file FreeSurfer distributes: its name, size, SHA-256 and folder in the store.
struct Known {
    name: &'static str,
    sha256: &'static str,
    folder: &'static str,
}

const KNOWN: [Known; 2] = [
    Known {
        name: ATLAS,
        sha256: "c3b831fa24ac7962f32437ce52c44eb495dd3583fafb287ea1970b3d195eed5d",
        folder: "6f3/e34",
    },
    Known {
        name: MASK,
        sha256: "07fd8fd7f95492b2aed699864b0524241ca661bbe92cb302f365a1a0700f4fe7",
        folder: "10c/52c",
    },
];

/// The size of a 256³ single-precision image.
const BYTES: usize = SIDE * SIDE * SIDE * 4;

impl Known {
    fn url(&self) -> String {
        let key = format!("SHA256E-s{BYTES}--{}.4dfp.img", self.sha256);
        format!("{STORE}{}/{key}/{key}", self.folder)
    }
}

/// The atlas as the registration uses it.
#[derive(Clone, Debug)]
pub struct Atlas {
    /// The translation grids' lattice (9 mm): the whole grid, and inside the mask.
    pub grid: Lattice,
    pub grid_masked: Lattice,
    /// The rigid search's lattice (12 mm) in the mask.
    pub rigid: Lattice,
    /// The affine search's lattice (5 mm) in the mask.
    pub local: Lattice,
}

/// larmorx's data folder for FreeSurfer 8.2.0's atlases: `$LARMORX_DATA`, else the platform's
/// cache folder.
pub fn data_folder(env: &Environment) -> Option<PathBuf> {
    let var = |n: &str| {
        env.non_empty(n)
            .map(|v| PathBuf::from(String::from_utf8_lossy(v).into_owned()))
    };
    let base = var("LARMORX_DATA").or_else(|| {
        if cfg!(windows) {
            var("LOCALAPPDATA").map(|d| d.join("larmorx"))
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|d| d.join("Library").join("Caches").join("larmorx"))
        } else {
            var("XDG_CACHE_HOME")
                .or_else(|| var("HOME").map(|d| d.join(".cache")))
                .map(|d| d.join("larmorx"))
        }
    })?;
    Some(base.join("freesurfer-8.2.0").join("average"))
}

/// The folder holding `atlas` and the mask: `given`, `$FREESURFER_HOME/average`, larmorx's data
/// folder; else a message saying what to fetch, from where, into which folder.
pub fn find_folder(
    env: &Environment,
    given: Option<&Path>,
    atlas: &str,
) -> Result<PathBuf, String> {
    let data = data_folder(env);
    let installed = env
        .non_empty("FREESURFER_HOME")
        .map(|h| PathBuf::from(String::from_utf8_lossy(h).into_owned()).join("average"));
    let has = |d: &Path| [atlas, MASK].iter().all(|n| image_path(d, n).is_file());
    let candidates: Vec<PathBuf> = match given {
        Some(d) => vec![d.to_path_buf()],
        None => installed.into_iter().chain(data.clone()).collect(),
    };
    if let Some(d) = candidates.iter().find(|d| has(d)) {
        return Ok(d.clone());
    }
    let mut m = format!("the atlas {atlas} and its mask {MASK} were not found in");
    for d in &candidates {
        m.push_str(&format!(" {}", d.display()));
    }
    if KNOWN.iter().any(|k| k.name == atlas) {
        m.push_str("; FreeSurfer distributes them:");
        for k in &KNOWN {
            m.push_str(&format!("\n  {}.4dfp.img  {}", k.name, k.url()));
        }
        if let Some(d) = data {
            m.push_str(&format!("\nsave them under these names in {}", d.display()));
        }
    }
    Err(m)
}

/// The image file of the 4dfp root `name` in `folder`.
pub fn image_path(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.4dfp.img"))
}

/// The voxel indices along each axis of the lattice of `h` mm (the frame's points at whole
/// multiples of `h`, spec §4.5) in the atlas's grid, increasing.
pub(super) fn lattice_indices(h: usize) -> [Vec<usize>; 3] {
    let f = atlas_frame();
    [0, 1, 2].map(|a| {
        (0..SIDE)
            .filter(|&v| (f[a][a] * v as f64 + f[a][3]) as i64 % h as i64 == 0)
            .collect()
    })
}

/// The atlas's frame.
pub fn atlas_frame() -> Affine {
    mat::frame([SIDE; 3], [1.0; 3])
}

/// The values of the image at `points` (per axis the indices, first axis fastest) for every set of
/// points, and the file's SHA-256.
fn read_at(path: &Path, sets: &[[Vec<usize>; 3]]) -> Result<(Vec<Vec<f32>>, String), String> {
    let bad = |e: String| format!("{}: {e}", path.display());
    let mut file = std::fs::File::open(path).map_err(|e| bad(e.to_string()))?;
    let size = file.metadata().map_err(|e| bad(e.to_string()))?.len();
    if size != BYTES as u64 {
        return Err(bad(format!("{size} bytes instead of {BYTES}")));
    }
    let mut hash = Sha256::new();
    let mut plane = vec![0u8; SIDE * SIDE * 4];
    let mut out: Vec<Vec<f32>> = sets
        .iter()
        .map(|s| Vec::with_capacity(s[0].len() * s[1].len() * s[2].len()))
        .collect();
    for z in 0..SIDE {
        file.read_exact(&mut plane)
            .map_err(|e| bad(e.to_string()))?;
        hash.update(&plane);
        for (s, o) in sets.iter().zip(&mut out) {
            if s[2].binary_search(&z).is_err() {
                continue;
            }
            for &y in &s[1] {
                for &x in &s[0] {
                    let b = (y * SIDE + x) * 4;
                    o.push(f32::from_le_bytes([
                        plane[b],
                        plane[b + 1],
                        plane[b + 2],
                        plane[b + 3],
                    ]));
                }
            }
        }
    }
    let digest = hash.finalize();
    Ok((
        out,
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
    ))
}

/// Reads and checks `atlas` and the mask in `folder`.
pub fn load(folder: &Path, atlas: &str) -> Result<Atlas, String> {
    let sets = [5, 9, 12].map(lattice_indices);
    let read = |name: &str| {
        let path = image_path(folder, name);
        let (values, sha) = read_at(&path, &sets)?;
        match KNOWN.iter().find(|k| k.name == name) {
            Some(k) if k.sha256 != sha => Err(format!(
                "{}: its SHA-256 is {sha}, FreeSurfer's file has {}; fetch it again from {}",
                path.display(),
                k.sha256,
                k.url()
            )),
            _ => Ok(values),
        }
    };
    let (target, mask) = rayon::join(|| read(atlas), || read(MASK));
    let (target, mask) = (target?, mask?);
    let lattice = |i: usize, masked: bool| {
        Lattice::new(&sets[i], &target[i], masked.then_some(mask[i].as_slice()))
    };
    Ok(Atlas {
        local: lattice(0, true),
        grid: lattice(1, false),
        grid_masked: lattice(1, true),
        rigid: lattice(2, true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lattices_of_the_atlas_grid() {
        // spec §4.5: 29^3 points of 9 mm in the grid
        let s = lattice_indices(9);
        assert_eq!([s[0].len(), s[1].len(), s[2].len()], [29, 29, 29]);
        assert!(s[0].contains(&128) && s[1].contains(&128) && s[2].contains(&127));
        assert!(lattice_indices(5)[0].contains(&3) && !lattice_indices(5)[0].contains(&4));
    }

    #[test]
    fn the_store_s_addresses() {
        assert_eq!(
            KNOWN[1].url(),
            "https://surfer.nmr.mgh.harvard.edu/pub/dist/freesurfer/repo/annex.git/annex/objects/\
             10c/52c/SHA256E-s67108864--07fd8fd7f95492b2aed699864b0524241ca661bbe92cb302f365a1a0700f4fe7.4dfp.img/\
             SHA256E-s67108864--07fd8fd7f95492b2aed699864b0524241ca661bbe92cb302f365a1a0700f4fe7.4dfp.img"
        );
    }

    #[test]
    fn a_missing_atlas_says_what_to_fetch() {
        let env = Environment::from_pairs([("LARMORX_DATA", "/nowhere")]);
        let e = find_folder(&env, None, ATLAS).unwrap_err();
        assert!(
            e.contains("6f3/e34") && e.contains("10c/52c") && e.contains("average"),
            "{e}"
        );
        let e = find_folder(&env, None, "nosuch").unwrap_err();
        assert!(!e.contains("https"), "{e}");
    }
}
