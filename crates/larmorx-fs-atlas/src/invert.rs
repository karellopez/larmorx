// SPDX-License-Identifier: Apache-2.0
//! `-invert-and-save <morph> <inverse>` (spec §2.5 with §4.10's last paragraph): a morph file read,
//! its inverse computed on the grid of its image geometry and written as a morph.

use std::io::Read;

use larmorx_fs_core::Process;

use crate::mgh::{Geometry, Place};
use crate::reg::P3;
use crate::renorm::inverse_volumes;

/// A morph file read (§3.5's layout): its grid, positions and geometries.
pub struct MorphFile {
    pub dims: [usize; 3],
    pub spacing: i32,
    pub pos: Vec<P3>,
    pub orig: Vec<P3>,
    pub image: (Geometry, Vec<u8>),
    pub atlas: (Geometry, Vec<u8>),
    /// The affine the morph started from, where the file keeps it.
    pub affine: Option<[[f32; 4]; 4]>,
}

/// A matrix's text (`Matrix` and sixteen numbers, zeros after them).
fn matrix_of(text: &[u8]) -> Option<[[f32; 4]; 4]> {
    let text = text.strip_prefix(b"Matrix")?;
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    let mut m = [[0.0f32; 4]; 4];
    let mut numbers = std::str::from_utf8(&text[..end]).ok()?.split_whitespace();
    for v in m.iter_mut().flatten() {
        *v = numbers.next()?.parse().ok()?;
    }
    Some(m)
}

fn geometry_at(b: &[u8], o: usize) -> (Geometry, Vec<u8>) {
    let i = |k: usize| i32::from_be_bytes([b[o + k], b[o + k + 1], b[o + k + 2], b[o + k + 3]]);
    let f = |k: usize| f32::from_be_bytes([b[o + k], b[o + k + 1], b[o + k + 2], b[o + k + 3]]);
    let g = Geometry {
        width: i(4),
        height: i(8),
        depth: i(12),
        sizes: [f(16), f(20), f(24)],
        cosines: [
            [f(28), f(32), f(36)],
            [f(40), f(44), f(48)],
            [f(52), f(56), f(60)],
        ],
        centre: [f(64), f(68), f(72)],
    };
    let name = &b[o + 76..o + 588];
    let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
    (g, name[..end].to_vec())
}

/// Reads a morph file (`.m3z` compressed, `.m3d` plain); `None` when it does not read.
pub fn read_morph(name: &[u8], place: &Place) -> Option<MorphFile> {
    let raw = std::fs::read(place.path(name)).ok()?;
    let b = if name.windows(4).any(|w| w == b".m3z") {
        let mut out = Vec::new();
        flate2::read::MultiGzDecoder::new(&raw[..])
            .read_to_end(&mut out)
            .ok()?;
        out
    } else {
        raw
    };
    let i =
        |o: usize| -> Option<i32> { Some(i32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?)) };
    let f =
        |o: usize| -> Option<f32> { Some(f32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?)) };
    let dims = [i(4)?, i(8)?, i(12)?];
    if dims.iter().any(|&d| d <= 0) {
        return None;
    }
    let spacing = i(16)?;
    let dims = dims.map(|d| d as usize);
    let n = dims[0] * dims[1] * dims[2];
    let mut pos = Vec::with_capacity(n);
    let mut orig = Vec::with_capacity(n);
    for k in 0..n {
        let o = 24 + 36 * k;
        orig.push([f(o)? as f64, f(o + 4)? as f64, f(o + 8)? as f64]);
        pos.push([f(o + 12)? as f64, f(o + 16)? as f64, f(o + 20)? as f64]);
    }
    let mut o = 24 + 36 * n;
    let mut geoms = None;
    let mut affine = None;
    while let Some(tag) = i(o) {
        o += 4;
        match tag {
            10 => {
                if b.len() < o + 1176 {
                    return None;
                }
                geoms = Some((geometry_at(&b, o), geometry_at(&b, o + 588)));
                o += 1176;
            }
            11 => o += 4,
            12 => o += 4 * n,
            31 => {
                // its own number, the length, the text
                affine = b.get(o + 12..o + 12 + 1600).and_then(matrix_of);
                o += 12 + 1600;
            }
            _ => break,
        }
    }
    let (image, atlas) = geoms?;
    Some(MorphFile {
        dims,
        spacing,
        pos,
        orig,
        image,
        atlas,
        affine,
    })
}

fn geometry_block(g: &Geometry, name: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(&1i32.to_be_bytes());
    for v in [g.width, g.height, g.depth] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in g
        .sizes
        .iter()
        .chain(g.cosines.iter().flatten())
        .chain(g.centre.iter())
    {
        out.extend_from_slice(&v.to_be_bytes());
    }
    let mut nm = [0u8; 512];
    let k = name.len().min(511);
    nm[..k].copy_from_slice(&name[..k]);
    out.extend_from_slice(&nm);
}

/// `-invert-and-save` (§2.5): returns the exit status.
pub fn invert_and_save(p: &mut Process, morph: &[u8], inverse: &[u8], place: &Place) -> i32 {
    let line = |p: &mut Process, t: &str| {
        p.put_out(t.as_bytes());
        p.put_out(b"\n");
    };
    line(p, "Loading gcam");
    let Some(m) = read_morph(morph, place) else {
        line(
            p,
            &format!(
                "ERROR: cannot find or read {}",
                String::from_utf8_lossy(morph)
            ),
        );
        return 1;
    };
    line(p, "Computing inverse of GCAM");
    let img = [m.image.0.width, m.image.0.height, m.image.0.depth].map(|v| v.max(1) as usize);
    let vals = inverse_volumes(&m.pos, m.dims, img);
    line(p, "Filling inverse of GCAM");
    line(
        p,
        &format!("Allocating inv_gcam...({}, {}, {})", img[0], img[1], img[2]),
    );
    line(
        p,
        &format!("Saving inverse to {}", String::from_utf8_lossy(inverse)),
    );
    line(
        p,
        &format!("GCAMwrite({})", String::from_utf8_lossy(inverse)),
    );
    let n = img[0] * img[1] * img[2];
    let mut out = Vec::with_capacity(24 + 40 * n + 2048);
    out.extend_from_slice(&1.0f32.to_be_bytes());
    for v in img {
        out.extend_from_slice(&(v as i32).to_be_bytes());
    }
    out.extend_from_slice(&1i32.to_be_bytes());
    out.extend_from_slice(&0.0f32.to_be_bytes());
    // nodes x outermost: node (x, y, z) is voxel (x, y, z) of the volumes (x fastest there)
    for x in 0..img[0] {
        for y in 0..img[1] {
            for z in 0..img[2] {
                let v = vals[x + img[0] * (y + img[1] * z)];
                for _ in 0..2 {
                    for c in v {
                        out.extend_from_slice(&c.to_be_bytes());
                    }
                }
                for c in v {
                    out.extend_from_slice(&(c.trunc() as i32).to_be_bytes());
                }
            }
        }
    }
    out.extend_from_slice(&10i32.to_be_bytes());
    geometry_block(&m.atlas.0, &m.atlas.1, &mut out);
    geometry_block(&m.image.0, &m.image.1, &mut out);
    out.extend_from_slice(&11i32.to_be_bytes());
    out.extend_from_slice(&2i32.to_be_bytes());
    out.extend_from_slice(&12i32.to_be_bytes());
    out.resize(out.len() + 4 * n, 0);
    let _ = m.spacing;
    match crate::morph::write_m3z(inverse, &out, place) {
        Ok(()) => 0,
        Err(_) => {
            p.errno = 0;
            let mut t = b"GCAMwrite(".to_vec();
            t.extend_from_slice(inverse);
            t.extend_from_slice(b"): could not open file");
            p.error_printf(larmorx_fs_core::process::codes::BAD_PARM, &t);
            larmorx_fs_core::messages::exit_status(larmorx_fs_core::process::codes::BAD_PARM)
        }
    }
}
