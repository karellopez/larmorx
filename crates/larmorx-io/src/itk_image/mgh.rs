// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's MGH volumes (`.mgh`, `.mgz`, `.mgh.gz`) as ITK 5.4.5's remote module `MGHIO`
//! reads and writes them: a header of 284 big-endian bytes with the direction cosines and the
//! centre, the frames one after the other, and up to five scan parameters after them. ITK holds
//! the frames as the components of a 3D image's voxels.
//!
//! - **ITK-131.** A 4D image is written with a header of one frame, its first volume, and memory
//!   beyond it instead of the others; a 2D image with a depth of 0 and memory instead of voxels.
//! - **ITK-132.** The frames of a volume are read as channels, so a series (or a
//!   segmentation's probabilities) read as a scalar image gives one gray value of the first
//!   frames.
//! - **ITK-133.** A name with another dot before `.mgh` (`sub-01.mean.mgh`) is not written.

use std::path::Path;

use larmorx_core::defects::{self, Notices};

use super::{
    Component, Dictionary, Error, Format, Header, Image, Pixel, Result, Samples, Value,
    copy_voxels, failed, gz_bytes, last_extension, swap_elements, write_file,
};

/// The bytes before the voxels.
const HEADER: usize = 284;

/// `.mgz`, `.mgh.gz`.
fn compressed(name: &str) -> bool {
    match last_extension(name) {
        ".mgz" => true,
        ".gz" => last_extension(&name[..name.len() - 3]) == ".mgh",
        _ => false,
    }
}

pub(super) fn has_name(name: &str) -> bool {
    last_extension(name) == ".mgh" || compressed(name)
}

/// ITK-133: whether ITK's writer takes the name (`GetFilenameExtension`: from the first dot of the
/// file's name on).
fn itk_writes(name: &str) -> bool {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    compressed(name) || file.find('.').is_some_and(|i| &file[i..] == ".mgh")
}

type M33 = [[f64; 3]; 3];

/// vnl's product, row by row.
fn matmul(a: &M33, b: &M33) -> M33 {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let mut s = a[i][0] * b[0][j];
            for k in 1..3 {
                s += a[i][k] * b[k][j];
            }
            s
        })
    })
}

/// `itk::Matrix` times `itk::Vector`: the sum starts at 0, so it is never -0 (a product of matrices starts with its first
/// term).
fn matvec(a: &M33, v: &[f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| {
        let mut s = 0.0;
        for k in 0..3 {
            s += a[i][k] * v[k];
        }
        s
    })
}

const RAS_TO_LPS: M33 = [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];

fn scale(s: [f64; 3], diagonal: f64) -> M33 {
    std::array::from_fn(|i| std::array::from_fn(|j| if i == j { s[i] * diagonal } else { 0.0 }))
}

const TAGS: [&str; 5] = ["TR", "FlipAngle", "TE", "TI", "FoV"];

fn parse(b: &[u8]) -> Result<Header> {
    if b.len() < 90 {
        return failed(Format::Mgh, "the header ends early");
    }
    let i32_at = |at: usize| i32::from_be_bytes(b[at..at + 4].try_into().expect("four bytes"));
    let f64_at = |at: usize| f64::from(f32::from_bits(i32_at(at) as u32));
    let size: Vec<usize> = [4, 8, 12].map(|at| i32_at(at).max(0) as usize).to_vec();
    let mut frames = i32_at(16).max(0) as usize;
    let component = match i32_at(20) {
        0 => Component::U8,
        1 => Component::I32,
        3 => Component::F32,
        4 => Component::I16,
        6 => {
            frames = 9;
            Component::F32
        }
        t => {
            return failed(
                Format::Mgh,
                format!(" Unknown data type {t} using float by default."),
            );
        }
    };
    let mut h = Header::new(Format::Mgh, component, size);
    h.dictionary = Dictionary::new();
    h.components = frames.max(1);
    if frames > 1 {
        // (ITK leaves the pixel type unset.)
        h.pixel = Pixel::VariableLengthVector;
    }
    if i16::from_be_bytes([b[28], b[29]]) != 0 {
        let spacing: [f64; 3] = std::array::from_fn(|i| f64_at(30 + 4 * i));
        // Columns are the axes.
        let ras: M33 =
            std::array::from_fn(|r| std::array::from_fn(|c| f64_at(42 + 4 * (3 * c + r))));
        let direction = matmul(&RAS_TO_LPS, &ras);
        let centre = matvec(&RAS_TO_LPS, &std::array::from_fn(|i| f64_at(78 + 4 * i)));
        let half: [f64; 3] = std::array::from_fn(|i| h.size[i] as f64 * 0.5);
        let shift = matvec(&matmul(&direction, &scale(spacing, 1.0)), &half);
        h.spacing = spacing.to_vec();
        for c in 0..3 {
            h.direction[c] = (0..3).map(|r| direction[r][c]).collect();
            h.origin[c] = centre[c] - shift[c];
        }
    }
    let mut at = HEADER + h.values() * component.size();
    for tag in TAGS {
        if b.len() < at + 4 {
            break;
        }
        let v = f32::from_bits(i32_at(at) as u32);
        h.dictionary.set(tag, Value::Float(v));
        at += 4;
    }
    Ok(h)
}

fn bytes(path: &Path) -> Result<Vec<u8>> {
    gz_bytes(path).or_else(|_| {
        failed(
            Format::Mgh,
            format!("Can't find/open file: {}", path.display()),
        )
    })
}

pub(super) fn read_header(path: &Path) -> Result<Header> {
    parse(&bytes(path)?)
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let b = bytes(path)?;
    let h = parse(&b)?;
    let n = h.voxels() * h.component.size();
    let c = h.components;
    let mut out = Samples::zeros(h.component, h.values());
    let size = h.component.size();
    let data = b.get(HEADER..).unwrap_or(&[]);
    if c == 1 {
        copy_voxels(out.bytes_mut(), data, path, Format::Mgh, notices)?;
    } else {
        let mut frames = vec![0u8; n * c];
        copy_voxels(&mut frames, data, path, Format::Mgh, notices)?;
        for (v, voxel) in out.bytes_mut().chunks_exact_mut(c * size).enumerate() {
            for (f, value) in voxel.chunks_exact_mut(size).enumerate() {
                let at = f * n + v * size;
                value.copy_from_slice(&frames[at..at + size]);
            }
        }
    }
    drop(b);
    swap_elements(out.bytes_mut(), size);
    Ok((h, out))
}

pub(super) fn write(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    if !itk_writes(name) {
        if notices.reproduce() {
            notices.add(
                &defects::ITK_133,
                format!(
                    "'{name}' is not written: ITK takes '.mgh' only after the name's first dot"
                ),
            );
            return Err(Error::Itk(format!(
                "Could not create IO object for writing file {name}"
            )));
        }
        notices.add(
            &defects::ITK_133,
            format!("'{name}' is written; ITK takes '.mgh' only after the name's first dot"),
        );
    }
    let kind: i32 = match image.component {
        Component::U8 => 0,
        Component::I32 => 1,
        Component::F32 => 3,
        Component::I16 => 4,
        _ => {
            return failed(
                Format::Mgh,
                "MGHImageIO supports unsigned char, int, float and short",
            );
        }
    };
    let g = image.geometry;
    let n = image.ndim();
    let whole = g.size.iter().product::<usize>() * image.components;
    let volume: usize = g.size.iter().take(3).product();
    let mut frames = image.components;
    let mut depth = g.size.get(2).copied().unwrap_or(1);
    if n != 3 {
        if n > 4 || (n > 3 && image.components > 1) {
            return failed(
                Format::Mgh,
                "an MGH volume has three dimensions and frames, not more",
            );
        }
        if notices.fix() {
            if n == 4 {
                frames = g.size[3];
            }
            notices.add(
                &defects::ITK_131,
                format!(
                    "'{name}' holds the whole {n}D image ({}); ITK writes memory in place of {}",
                    if n == 4 {
                        "a frame for each volume"
                    } else {
                        "one slice deep"
                    },
                    if n == 4 {
                        "every volume after the first"
                    } else {
                        "the voxels"
                    }
                ),
            );
        } else {
            if n < 3 {
                depth = 0;
            }
            notices.add(
                &defects::ITK_131,
                format!(
                    "'{name}' has the header ITK writes for a {n}D image ({}), and zeros where ITK \
                     writes memory",
                    if n == 4 { "one frame" } else { "a depth of 0" }
                ),
            );
        }
    }
    let spacing: [f64; 3] = std::array::from_fn(|i| g.spacing.get(i).copied().unwrap_or(1.0));
    let origin = image.origin();
    let origin: [f64; 3] = std::array::from_fn(|i| origin.get(i).copied().unwrap_or(0.0));
    let direction: M33 = std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            if r < n && c < n {
                g.direction[r][c]
            } else {
                f64::from(u8::from(r == c))
            }
        })
    });
    let sizes = [
        g.size[0],
        g.size.get(1).copied().unwrap_or(1),
        depth,
        frames,
    ];
    let half: [f64; 3] = std::array::from_fn(|i| sizes[i] as f64 * 0.5);
    let ras = matmul(&RAS_TO_LPS, &direction);
    let shift = matvec(&matmul(&direction, &scale(spacing, 1.0)), &half);
    let centre = matvec(&RAS_TO_LPS, &std::array::from_fn(|i| origin[i] + shift[i]));

    let mut out: Vec<u8> = Vec::with_capacity(HEADER + image.data.len() + 20);
    out.extend_from_slice(&1i32.to_be_bytes());
    for s in sizes {
        out.extend_from_slice(&(s as i32).to_be_bytes());
    }
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(&1i32.to_be_bytes());
    out.extend_from_slice(&1i16.to_be_bytes());
    let mut float = |v: f64| out.extend_from_slice(&(v as f32).to_be_bytes());
    spacing.into_iter().for_each(&mut float);
    for c in 0..3 {
        for row in &ras {
            float(row[c]);
        }
    }
    centre.into_iter().for_each(&mut float);
    out.resize(HEADER, 0);
    let size = image.component.size();
    let c = image.components;
    let from = out.len();
    if c > 1 {
        out.resize(from + image.data.len(), 0);
        let data = &mut out[from..];
        for (v, voxel) in image.data.chunks_exact(c * size).enumerate() {
            for (f, value) in voxel.chunks_exact(size).enumerate() {
                let at = (f * volume + v) * size;
                data[at..at + size].copy_from_slice(value);
            }
        }
    } else if notices.reproduce() && n != 3 {
        let written = if n == 4 { volume * size } else { 0 };
        out.extend_from_slice(&image.data[..written]);
        out.resize(from + whole * size, 0);
    } else {
        out.extend_from_slice(image.data);
    }
    swap_elements(&mut out[from..], size);
    // The scan parameters the image was read with; a series' time step where there is none.
    for (i, tag) in TAGS.iter().enumerate() {
        let v = match image.meta.dictionary.get(tag) {
            Some(Value::Float(v)) => *v,
            _ if i == 0 && n == 4 && notices.fix() => (g.spacing[3] * 1000.0) as f32,
            _ => continue,
        };
        out.extend_from_slice(&v.to_be_bytes());
    }
    if compressed(name) {
        return super::write_with(Path::new(name), Format::Mgh, |f| {
            super::gzip_into(f, &out, 6)
        });
    }
    write_file(Path::new(name), Format::Mgh, &[&out])
}
