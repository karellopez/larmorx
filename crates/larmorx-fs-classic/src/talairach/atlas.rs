// SPDX-License-Identifier: Apache-2.0
//! The target atlas and its mask (spec §3.2): where they are, the check of their SHA-256, and the
//! only values the registration uses: the atlas at the lattice points of §4.5.
//!
//! The two files hold 128 MB of single-precision numbers; the similarity reads the atlas at 5, 9
//! and 12 mm lattices only (24,389 points at most), so they are read plane by plane, hashed, and
//! only those values are kept.
//!
//! Another atlas (`--atlas`) is read with its `.4dfp.ifh` header, on any grid (spec §4.4): the
//! lattice's points then fall between its voxels.
//!
//! Nothing is downloaded here: [`to_fetch`] says what to fetch, from where and into which folder,
//! and larmorx's Python package does it at the first use.

use std::io::Read;
use std::path::{Path, PathBuf};

use larmorx_fs_core::Environment;
use larmorx_fs_core::files::path_of;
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

/// The grid of an atlas's image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub dims: [usize; 3],
    /// The voxel sizes (mm).
    pub mm: [f64; 3],
    /// Whether the numbers are stored with their most significant byte first.
    pub big_endian: bool,
}

/// FreeSurfer's atlases': 256³ voxels of 1 mm.
pub const STANDARD: Grid = Grid {
    dims: [SIDE; 3],
    mm: [1.0; 3],
    big_endian: false,
};

impl Grid {
    /// The registration's frame of the grid (spec §4.2).
    pub fn frame(&self) -> Affine {
        mat::frame(self.dims, self.mm)
    }

    /// The grid's voxels to MNI305's scanner coordinates: a conformed volume centred at the origin,
    /// as `mni305.cor.mgz` is for the standard grid (spec §4.6).
    pub fn scanner(&self) -> Affine {
        let ([nx, ny, nz], [dx, dy, dz]) = (self.dims.map(|n| n as f64 / 2.0), self.mm);
        [
            [-dx, 0.0, 0.0, dx * nx],
            [0.0, 0.0, dz, -dz * nz],
            [0.0, -dy, 0.0, dy * ny],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    /// Whether it is FreeSurfer's atlases' grid, whatever the byte order.
    fn is_standard(&self) -> bool {
        self.dims == STANDARD.dims && self.mm == STANDARD.mm
    }
}

/// The atlas as the registration uses it.
#[derive(Clone, Debug)]
pub struct Atlas {
    /// Its image's grid.
    pub at: Grid,
    /// The translation grids' lattice (9 mm): the whole grid, and inside the mask.
    pub grid: Lattice,
    pub grid_masked: Lattice,
    /// The rigid search's lattice (12 mm) in the mask.
    pub rigid: Lattice,
    /// The affine search's lattice (5 mm) in the mask.
    pub local: Lattice,
}

/// The environment variable that names larmorx's data cache (every tool's).
pub const CACHE_ENV: &str = "LARMORX_DATA_DIR";

/// The folder of FreeSurfer 8.2.0's atlases in larmorx's data cache: `$LARMORX_DATA_DIR`, else the
/// platform's user cache folder (`$XDG_CACHE_HOME` or `~/.cache` on Linux, `~/Library/Caches` on
/// macOS, `%LOCALAPPDATA%` on Windows) with `larmorx` in it.
pub fn data_folder(env: &Environment) -> Option<PathBuf> {
    let var = |n: &str| env.non_empty(n).map(path_of);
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
    Some(base.join("freesurfer-8.2.0").join("average"))
}

/// The folders an atlas is looked for in: `given` alone, else `$FREESURFER_HOME/average` and
/// larmorx's data cache.
fn places(env: &Environment, given: Option<&Path>) -> Vec<PathBuf> {
    match given {
        Some(d) => vec![d.to_path_buf()],
        None => env
            .non_empty("FREESURFER_HOME")
            .map(|h| path_of(h).join("average"))
            .into_iter()
            .chain(data_folder(env))
            .collect(),
    }
}

/// The first of [`places`] that holds `atlas` and the mask.
fn found(env: &Environment, given: Option<&Path>, atlas: &str) -> Option<PathBuf> {
    let has = |d: &PathBuf| [atlas, MASK].iter().all(|n| image_path(d, n).is_file());
    places(env, given).into_iter().find(has)
}

/// A file of FreeSurfer's distribution that larmorx fetches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToFetch {
    /// Its name in the folder.
    pub name: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: &'static str,
}

/// What a run with FreeSurfer's own atlas lacks: larmorx's data cache folder and the files to
/// fetch into it; `None` when the atlas is there, is another one, or has no folder to go to.
pub fn to_fetch(
    env: &Environment,
    given: Option<&Path>,
    atlas: &str,
) -> Option<(PathBuf, Vec<ToFetch>)> {
    if atlas != ATLAS || given.is_some() || found(env, given, atlas).is_some() {
        return None;
    }
    let folder = data_folder(env)?;
    let files = KNOWN
        .iter()
        .filter(|k| !image_path(&folder, k.name).is_file())
        .map(|k| ToFetch {
            name: format!("{}.4dfp.img", k.name),
            url: k.url(),
            bytes: BYTES as u64,
            sha256: k.sha256,
        })
        .collect();
    Some((folder, files))
}

/// The folder holding `atlas` and the mask: `given`, `$FREESURFER_HOME/average`, larmorx's data
/// cache; else a message saying what to fetch, from where, into which folder.
pub fn find_folder(
    env: &Environment,
    given: Option<&Path>,
    atlas: &str,
) -> Result<PathBuf, String> {
    if let Some(d) = found(env, given, atlas) {
        return Ok(d);
    }
    let mut m = format!("the atlas {atlas} and its mask {MASK} were not found in");
    for d in places(env, given) {
        m.push_str(&format!(" {}", d.display()));
    }
    if KNOWN.iter().any(|k| k.name == atlas) {
        m.push_str(
            "\nFreeSurfer distributes them; larmorx's Python package (pip install larmorx) fetches \
             them at the first use. By hand, save",
        );
        for k in &KNOWN {
            m.push_str(&format!("\n  {}\n    as {}.4dfp.img", k.url(), k.name));
        }
        match given.map(Path::to_path_buf).or_else(|| data_folder(env)) {
            Some(d) => m.push_str(&format!("\nin {}", d.display())),
            None => m.push_str(&format!("\nin a folder that {CACHE_ENV} names")),
        }
        m.push_str(", or set FREESURFER_HOME to an installed FreeSurfer 8.2.0");
    }
    Err(m)
}

/// The image file of the 4dfp root `name` in `folder`.
pub fn image_path(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.4dfp.img"))
}

/// The grid that the header `<name>.4dfp.ifh` in `folder` gives (Interfile text, `key := value`).
fn read_grid(folder: &Path, name: &str) -> Result<Grid, String> {
    let path = folder.join(format!("{name}.4dfp.ifh"));
    let bad = |e: String| format!("{}: {e}", path.display());
    let text = std::fs::read(&path).map_err(|e| bad(e.to_string()))?;
    let text = String::from_utf8_lossy(&text);
    let value = |key: &str| {
        text.lines()
            .filter_map(|l| l.split_once(":="))
            .find(|(k, _)| k.split_whitespace().eq(key.split_whitespace()))
            .map(|(_, v)| v.trim())
    };
    let mut g = STANDARD;
    for a in 0..3 {
        let (size, mm) = (
            format!("matrix size [{}]", a + 1),
            format!("scaling factor (mm/pixel) [{}]", a + 1),
        );
        g.dims[a] = value(&size)
            .and_then(|v| v.parse().ok())
            .filter(|n| (1..=1 << 12).contains(n))
            .ok_or_else(|| bad(format!("no '{size}'")))?;
        g.mm[a] = value(&mm)
            .and_then(|v| v.parse().ok())
            .filter(|d: &f64| d.is_finite() && *d > 0.0)
            .ok_or_else(|| bad(format!("no '{mm}'")))?;
    }
    if !matches!(value("number format"), None | Some("float"))
        || !matches!(value("number of bytes per pixel"), None | Some("4"))
    {
        return Err(bad("not single-precision numbers".to_string()));
    }
    g.big_endian = value("imagedata byte order") == Some("bigendian");
    // where the image stands: the frame's origin at the grid's middle, as every 4dfp image has it
    // unless its header says otherwise
    if let Some(c) = value("center") {
        let c: Vec<f64> = c
            .split_whitespace()
            .filter_map(|v| v.parse().ok())
            .collect();
        let beyond = |a: usize| -g.mm[a] * (g.dims[a] / 2 + 1) as f64;
        let usual = [g.mm[0] * g.dims[0].div_ceil(2) as f64, beyond(1), beyond(2)];
        if c.len() != 3 || c.iter().zip(usual).any(|(c, u)| (c - u).abs() > 0.01) {
            return Err(bad(format!(
                "its center {c:?} is not its grid's middle ({usual:?}): larmorx reads atlases \
                 centred in their grid only"
            )));
        }
    }
    Ok(g)
}

/// The voxel positions along each axis of the lattice of `h` mm (the frame's points at whole
/// multiples of `h`, spec §4.5) in a grid, increasing: whole numbers in the standard one.
pub(super) fn lattice(grid: &Grid, h: usize) -> [Vec<f64>; 3] {
    let f = grid.frame();
    [0, 1, 2].map(|a| {
        let last = (grid.dims[a] - 1) as f64;
        let reach = (grid.dims[a] as f64 * grid.mm[a] / h as f64).ceil() as i64;
        let mut at: Vec<f64> = (-reach..=reach)
            .map(|k| {
                let v = ((k * h as i64) as f64 - f[a][3]) / f[a][a];
                if (v - v.round()).abs() < 1e-6 {
                    v.round()
                } else {
                    v
                }
            })
            .filter(|v| (0.0..=last).contains(v))
            .collect();
        at.sort_by(f64::total_cmp);
        at
    })
}

/// The frame of FreeSurfer's atlases.
pub fn atlas_frame() -> Affine {
    STANDARD.frame()
}

/// The values of an image of the standard grid at `points` (per axis the positions, whole numbers,
/// first axis fastest) for every set of points, and the file's SHA-256.
fn read_at(path: &Path, sets: &[[Vec<f64>; 3]]) -> Result<(Vec<Vec<f32>>, String), String> {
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
            if !s[2].contains(&(z as f64)) {
                continue;
            }
            for &y in &s[1] {
                for &x in &s[0] {
                    let b = (y as usize * SIDE + x as usize) * 4;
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

/// The values of an image of any grid at the lattices' points (spec §4.4): the atlas sampled
/// trilinearly, the mask at the voxel above the position along the first and the third axis and
/// below it along the second.
fn sample_at(
    path: &Path,
    grid: &Grid,
    sets: &[[Vec<f64>; 3]],
    mask: bool,
) -> Result<Vec<Vec<f32>>, String> {
    let bad = |e: String| format!("{}: {e}", path.display());
    let bytes = std::fs::read(path).map_err(|e| bad(e.to_string()))?;
    let [nx, ny, nz] = grid.dims;
    if bytes.len() < nx * ny * nz * 4 {
        return Err(bad(format!(
            "{} bytes instead of {}",
            bytes.len(),
            nx * ny * nz * 4
        )));
    }
    let at = |p: [usize; 3]| {
        let o = ((p[2] * ny + p[1]) * nx + p[0]) * 4;
        let b = [bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]];
        if grid.big_endian {
            f32::from_be_bytes(b)
        } else {
            f32::from_le_bytes(b)
        }
    };
    let value = |p: [f64; 3]| {
        if mask {
            return at([p[0].ceil(), p[1].floor(), p[2].ceil()].map(|v| v as usize));
        }
        let low = p.map(|v| v as usize);
        let part = [0, 1, 2].map(|a| p[a] - low[a] as f64);
        let mut sum = 0.0;
        for corner in 0..8 {
            let (mut c, mut w) = (low, 1.0);
            for a in 0..3 {
                if corner >> a & 1 == 1 {
                    c[a] += 1;
                    w *= part[a];
                } else {
                    w *= 1.0 - part[a];
                }
            }
            // (a corner of no weight may lie beyond the grid)
            if w != 0.0 {
                sum += w * f64::from(at(c));
            }
        }
        sum as f32
    };
    let mut out = Vec::with_capacity(sets.len());
    for s in sets {
        let mut v = Vec::with_capacity(s[0].len() * s[1].len() * s[2].len());
        for &z in &s[2] {
            for &y in &s[1] {
                v.extend(s[0].iter().map(|&x| value([x, y, z])));
            }
        }
        out.push(v);
    }
    Ok(out)
}

/// Reads `atlas` and the mask in `folder`; FreeSurfer's own files are checked by their SHA-256.
pub fn load(folder: &Path, atlas: &str) -> Result<Atlas, String> {
    // FreeSurfer's own images need no header (it is not in the store they are fetched from)
    let grid = |name: &str| {
        let known = KNOWN.iter().any(|k| k.name == name);
        if known && (atlas == ATLAS || !folder.join(format!("{name}.4dfp.ifh")).is_file()) {
            Ok(STANDARD)
        } else {
            read_grid(folder, name)
        }
    };
    let (at, over) = (grid(atlas)?, grid(MASK)?);
    if (at.dims, at.mm) != (over.dims, over.mm) {
        // (imgreg_4dfp's words)
        let root = |n: &str| folder.join(n).display().to_string();
        return Err(format!("{} {} mismatch", root(atlas), root(MASK)));
    }
    let sets = [5, 9, 12].map(|h| lattice(&at, h));
    let read = |name: &str, g: &Grid| {
        let path = image_path(folder, name);
        if !g.is_standard() || g.big_endian {
            return sample_at(&path, g, &sets, name == MASK);
        }
        let (values, sha) = read_at(&path, &sets)?;
        match KNOWN.iter().find(|k| k.name == name) {
            Some(k) if k.sha256 != sha => Err(format!(
                "{}: its SHA-256 is {sha}, FreeSurfer's file has {}; delete it and fetch it again \
                 (from {})",
                path.display(),
                k.sha256,
                k.url()
            )),
            _ => Ok(values),
        }
    };
    let (target, mask) = rayon::join(|| read(atlas, &at), || read(MASK, &over));
    let (target, mask) = (target?, mask?);
    let lattice = |i: usize, masked: bool| {
        Lattice::new(&sets[i], &target[i], masked.then_some(mask[i].as_slice()))
    };
    Ok(Atlas {
        at,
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
        let s = lattice(&STANDARD, 9);
        assert_eq!([s[0].len(), s[1].len(), s[2].len()], [29, 29, 29]);
        assert!(s[0].contains(&128.0) && s[1].contains(&128.0) && s[2].contains(&127.0));
        let s = lattice(&STANDARD, 5);
        assert!(s[0].contains(&3.0) && !s[0].contains(&4.0));
        assert!(s.iter().flatten().all(|v| v.fract() == 0.0));
        // a grid of 8 mm: its points fall between the voxels
        let g = Grid {
            dims: [32; 3],
            mm: [8.0; 3],
            big_endian: false,
        };
        let s = lattice(&g, 5);
        assert_eq!((s[0][0], s[0][1], s[2][0]), (0.375, 1.0, 0.0));
        assert!(s.iter().all(|a| a.is_sorted()));
        assert_eq!(STANDARD.scanner(), super::super::program::MNI305);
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
        let env = Environment::from_pairs([(CACHE_ENV, "/nowhere")]);
        let e = find_folder(&env, None, ATLAS).unwrap_err();
        assert!(
            e.contains("6f3/e34") && e.contains("10c/52c") && e.contains("average"),
            "{e}"
        );
        let (folder, files) = to_fetch(&env, None, ATLAS).unwrap();
        assert_eq!(folder, data_folder(&env).unwrap());
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].name, "711-2C_as_mni_average_305.4dfp.img");
        assert!(files.iter().all(|f| f.url.contains(f.sha256)));
        // another atlas, or a folder of the caller's, is never fetched
        assert!(to_fetch(&env, None, "nosuch").is_none());
        assert!(to_fetch(&env, Some(Path::new("/other")), ATLAS).is_none());
        let e = find_folder(&env, None, "nosuch").unwrap_err();
        assert!(!e.contains("https"), "{e}");
    }
}
