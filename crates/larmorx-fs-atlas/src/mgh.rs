// SPDX-License-Identifier: Apache-2.0
//! The input volumes and the mask (spec §3.1, §3.2): MGH and MGZ files as `specs/freesurfer-io.md`
//! §43 describes them, read whole into one `f32` array per frame (x fastest, then y, then z).
//!
//! Only what the program uses is kept: the extents, the voxel type, the geometry (voxel sizes,
//! direction cosines, centre), the scan parameters and the voxels. The tags after the voxels are
//! not read (spec §3.1: the linear transform a volume's tags name is not used; FREE).

use std::io::Read;
use std::path::PathBuf;

/// FreeSurfer's voxel types used here (`specs/freesurfer-mri.md`).
pub mod kind {
    pub const UCHAR: i32 = 0;
    pub const INT: i32 = 1;
    pub const FLOAT: i32 = 3;
    pub const SHORT: i32 = 4;
    pub const USHRT: i32 = 10;
}

/// A volume's geometry: what the morph file's geometry blocks hold (spec §3.5 item 3).
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    /// The voxel sizes (x, y, z).
    pub sizes: [f32; 3],
    /// The direction cosines of the x, y and z axes, each `(r, a, s)`.
    pub cosines: [[f32; 3]; 3],
    /// The centre `(c_r, c_a, c_s)`.
    pub centre: [f32; 3],
}

impl Geometry {
    /// The voxel-to-RAS matrix (`specs/freesurfer-mri.md` §3, base 0, no shear), row-major, in
    /// `f64` from the `f32` geometry.
    pub fn vox2ras(&self) -> [[f64; 4]; 4] {
        let mut m = [[0.0f64; 4]; 4];
        for (j, col) in self.cosines.iter().enumerate() {
            for (i, &c) in col.iter().enumerate() {
                m[i][j] = (c as f64 * self.sizes[j] as f64) as f32 as f64;
            }
        }
        let p = [
            self.width as f64 / 2.0,
            self.height as f64 / 2.0,
            self.depth as f64 / 2.0,
        ];
        for i in 0..3 {
            let mp = m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2];
            m[i][3] = self.centre[i] as f64 - mp;
        }
        m[3][3] = 1.0;
        m
    }
}

/// A volume read from an MGH or MGZ file.
#[derive(Clone, Debug)]
pub struct Volume {
    pub geometry: Geometry,
    pub frames: usize,
    /// The voxel type (`kind`).
    pub kind: i32,
    /// TR, flip angle (radians), TE, TI.
    pub tr: f32,
    pub flip: f32,
    pub te: f32,
    pub ti: f32,
    /// The voxels, frame after frame (x fastest).
    pub data: Vec<f32>,
}

impl Volume {
    /// The voxels of one frame.
    pub fn voxels(&self) -> usize {
        self.geometry.width as usize * self.geometry.height as usize * self.geometry.depth as usize
    }

    /// Frame `f`'s voxels.
    pub fn frame(&self, f: usize) -> &[f32] {
        let n = self.voxels();
        &self.data[f * n..(f + 1) * n]
    }
}

/// Why a volume did not read: the reader's message (printed as a C-style error).
#[derive(Clone, Debug)]
pub struct ReadError(pub Vec<u8>);

/// The folder a call's relative names start in: the process's current one unless the caller gives
/// another.
#[derive(Clone, Debug, Default)]
pub struct Place(pub Option<PathBuf>);

impl Place {
    /// Where the file `name` is.
    pub fn path(&self, name: &[u8]) -> PathBuf {
        let name = path_of(name);
        match &self.0 {
            Some(folder) => folder.join(name),
            None => name,
        }
    }
}

/// The name the reader reports: relative names are made absolute from the working folder (the
/// official program's messages name `<working folder>/<name>`, spec §2.7).
fn absolute_name(name: &[u8], place: &Place) -> Vec<u8> {
    if name.first() == Some(&b'/') || path_of(name).is_absolute() {
        return name.to_vec();
    }
    match place.0.clone().map_or_else(std::env::current_dir, Ok) {
        Ok(d) => {
            let mut v = d.to_string_lossy().as_bytes().to_vec();
            v.push(b'/');
            v.extend_from_slice(name);
            v
        }
        Err(_) => name.to_vec(),
    }
}

/// The path of a byte name.
pub fn path_of(name: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(name).into_owned())
}

fn be_i32(b: &[u8], o: usize) -> i32 {
    i32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn be_f32(b: &[u8], o: usize) -> f32 {
    f32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

/// Whether a name is a compressed MGH (`.mgz`, or `mgh.gz` in it).
fn compressed(name: &[u8]) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(b".mgz") || lower.windows(6).any(|w| w == b"mgh.gz")
}

/// Reads an MGH or MGZ volume, all frames.
pub fn read(name: &[u8], place: &Place) -> Result<Volume, ReadError> {
    let abs = absolute_name(name, place);
    let fail = |what: &str| {
        let mut m = b"mghRead(".to_vec();
        m.extend_from_slice(&abs);
        m.extend_from_slice(what.as_bytes());
        ReadError(m)
    };
    let lower = name.to_ascii_lowercase();
    if !(compressed(name) || lower.ends_with(b".mgh")) {
        return Err(fail(
            ", -1): could not open file.\nFilename extension must be .mgh, .mgh.gz or .mgz",
        ));
    }
    let raw = std::fs::read(place.path(name)).map_err(|_| fail(", -1): could not open file"))?;
    let bytes = if compressed(name) {
        let mut out = Vec::with_capacity(raw.len() * 4);
        flate2::read::MultiGzDecoder::new(&raw[..])
            .read_to_end(&mut out)
            .map_err(|_| fail(", -1): read error"))?;
        out
    } else {
        raw
    };
    if bytes.len() < 30 {
        return Err(fail(", -1): read error"));
    }
    let (w, h, d, frames, kind) = (
        be_i32(&bytes, 4),
        be_i32(&bytes, 8),
        be_i32(&bytes, 12),
        be_i32(&bytes, 16),
        be_i32(&bytes, 20),
    );
    let ras_flag = i16::from_be_bytes([bytes[28], bytes[29]]);
    let mut g = Geometry {
        width: w,
        height: h,
        depth: d,
        sizes: [1.0; 3],
        cosines: [[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        centre: [0.0; 3],
    };
    if ras_flag > 0 {
        if bytes.len() < 90 {
            return Err(fail(", -1): read error"));
        }
        for i in 0..3 {
            g.sizes[i] = be_f32(&bytes, 30 + 4 * i);
        }
        for (a, col) in g.cosines.iter_mut().enumerate() {
            for (i, c) in col.iter_mut().enumerate() {
                *c = be_f32(&bytes, 42 + 12 * a + 4 * i);
            }
        }
        for i in 0..3 {
            g.centre[i] = be_f32(&bytes, 78 + 4 * i);
        }
    }
    if w <= 0 || h <= 0 || d <= 0 || frames <= 0 {
        return Err(fail(", -1): read error"));
    }
    let size = match kind {
        kind::UCHAR => 1,
        kind::SHORT | kind::USHRT => 2,
        kind::INT | kind::FLOAT => 4,
        _ => {
            let mut m = b"mghRead: unsupported type ".to_vec();
            m.extend_from_slice(kind.to_string().as_bytes());
            return Err(ReadError(m));
        }
    };
    let n = w as usize * h as usize * d as usize;
    let total = n * frames as usize;
    let start = 284usize;
    let end = start + total * size;
    if bytes.len() < end {
        let slice = w as usize * h as usize * size;
        let z = (bytes.len().saturating_sub(start)) / slice.max(1);
        let mut m = b"mghRead(".to_vec();
        m.extend_from_slice(&abs);
        m.extend_from_slice(format!("): could not read {slice} bytes at slice {z}").as_bytes());
        return Err(ReadError(m));
    }
    let src = &bytes[start..end];
    let data: Vec<f32> = match kind {
        kind::UCHAR => src.iter().map(|&v| v as f32).collect(),
        kind::SHORT => src
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_be_bytes(*c) as f32)
            .collect(),
        kind::USHRT => src
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c) as f32)
            .collect(),
        kind::INT => src
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| i32::from_be_bytes(*c) as f32)
            .collect(),
        _ => src
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_be_bytes(*c))
            .collect(),
    };
    let p = end;
    let f = |o: usize| {
        if bytes.len() >= p + o + 4 {
            be_f32(&bytes, p + o)
        } else {
            0.0
        }
    };
    let flip = if bytes.len() >= p + 8 { f(4) } else { 0.0 };
    Ok(Volume {
        geometry: g,
        frames: frames as usize,
        kind,
        tr: f(0),
        flip,
        te: f(8),
        ti: f(12),
        data,
    })
}
