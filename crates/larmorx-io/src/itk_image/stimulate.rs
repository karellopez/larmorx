// SPDX-License-Identifier: Apache-2.0
//! Stimulate files (`.spr` with the voxels in `.sdt`): ITK 5.4.5's `StimulateImageIO`. A header of
//! text lines and big-endian voxels; no direction.
//!
//! - **ITK-128.** `LWORD` (32-bit integers) is read as `WORD` (16-bit): ITK looks for `WORD` in it
//!   first.
//! - **ITK-129.** ITK writes the unsigned types, which the format does not know, with an empty
//!   `dataType:` that nothing can read back.
//! - **ITK-130.** A header without a folder in its own name (`x.spr` in the current folder) looks
//!   for its voxels in the root folder.

use std::path::{Path, PathBuf};

use larmorx_core::cfmt;
use larmorx_core::cscan;
use larmorx_core::defects::{self, Notices};

use super::stream::IStream;
use super::{
    Component, Dictionary, Format, Header, Image, Pixel, Result, Samples, failed, file_bytes,
    has_extension, swap_elements, write_file,
};

pub(super) fn can_read(name: &str, head: &[u8]) -> bool {
    if !has_extension(name, &[".spr"], false) {
        return false;
    }
    let line = IStream::new(head).getline(255);
    let line = String::from_utf8_lossy(&line);
    ["numDim:", "dim:", "dataType:"]
        .iter()
        .any(|k| line.contains(k))
}

struct Parsed {
    header: Header,
    /// The value of `stimFileName:`.
    data: Option<String>,
}

fn parse(path: &Path, bytes: &[u8], notices: &mut Notices) -> Result<Parsed> {
    let mut s = IStream::new(bytes);
    let mut ndim = 4usize;
    let mut dims: Vec<usize> = Vec::new();
    let mut origin: Option<Vec<f32>> = None;
    let mut spacing: Option<Vec<f32>> = None;
    let mut fov: Option<Vec<f32>> = None;
    let mut component = None;
    let mut complex = false;
    let mut data = None;
    // `file.getline(line, 255)` until nothing is read: an empty line counts, its end was read.
    loop {
        let before = s.pos;
        let line = s.getline(255);
        if s.pos == before {
            break;
        }
        let line = String::from_utf8_lossy(&line).into_owned();
        let floats = || -> Vec<f32> {
            line.split_ascii_whitespace()
                .skip(1)
                .map_while(|w| {
                    let (v, used) = cscan::strtof(w.as_bytes());
                    (used > 0).then_some(v)
                })
                .collect()
        };
        if line.contains("numDim") {
            match floats().first() {
                Some(v) if (1.0..=4.0).contains(v) => ndim = *v as usize,
                _ => return failed(Format::Stimulate, "numDim: not 1 to 4 dimensions"),
            }
        } else if line.contains("dim") {
            dims = floats().iter().map(|&v| v.max(0.0) as usize).collect();
            let missing = |i: usize| dims.get(i).is_none_or(|d| *d <= 1);
            if ndim > 3 && missing(3) {
                ndim = 3;
            }
            if ndim > 2 && missing(2) {
                ndim = 2;
            }
        } else if line.contains("origin") {
            origin = Some(floats());
        } else if line.contains("extent") {
        } else if line.contains("fov") {
            fov = Some(floats());
        } else if line.contains("interval") {
            spacing = Some(floats());
        } else if line.contains("dataType") {
            let word = line.split_ascii_whitespace().nth(1).unwrap_or("");
            component = Some(if word.contains("BYTE") {
                Component::I8
            } else if word.contains("LWORD") {
                let name = path.display();
                if notices.reproduce() {
                    notices.add(
                        &defects::ITK_128,
                        format!(
                            "the 32-bit integers of '{name}' are read as 16-bit ones, as in ITK"
                        ),
                    );
                    Component::I16
                } else {
                    notices.add(
                        &defects::ITK_128,
                        format!("'{name}' holds 32-bit integers (LWORD); ITK reads 16-bit ones"),
                    );
                    Component::I32
                }
            } else if word.contains("WORD") {
                Component::I16
            } else if word.contains("REAL") {
                Component::F32
            } else if word.contains("COMPLEX") {
                complex = true;
                Component::F64
            } else {
                return failed(Format::Stimulate, "Unrecognized type");
            });
        } else if ["displayRange", "fidName", "sdtOrient", "dsplyThres"]
            .iter()
            .any(|k| line.contains(k))
        {
        } else if line.contains("endian") {
            if line.contains("ieee-le") {
                return failed(
                    Format::Stimulate,
                    "Little Endian Stimulate files are not handled.",
                );
            }
        } else if line.contains("mapParmFileName") || line.contains("mapTypeName") {
        } else if let Some(i) = line.find("stimFileName:") {
            data = Some(
                line[i + "stimFileName:".len()..]
                    .trim_start_matches(' ')
                    .to_owned(),
            );
        }
        if s.fail {
            // A line of 255 characters and more ends the header.
            break;
        }
    }
    let (Some(component), true) = (component, dims.len() >= ndim) else {
        return failed(
            Format::Stimulate,
            "the header names no dimensions or no data type",
        );
    };
    let mut h = Header::new(Format::Stimulate, component, dims[..ndim].to_vec());
    h.dictionary = Dictionary::new();
    if complex {
        h.pixel = Pixel::Vector;
    }
    let put = |out: &mut [f64], v: &[f32]| {
        for (a, x) in out.iter_mut().zip(v) {
            *a = f64::from(*x);
        }
    };
    if let Some(v) = &spacing {
        put(&mut h.spacing, v);
    }
    if let Some(v) = &origin {
        put(&mut h.origin, v);
    }
    if let Some(fov) = &fov {
        for i in 0..ndim.min(fov.len()) {
            if spacing.is_none() {
                h.spacing[i] = f64::from(fov[i] / dims[i] as f32);
            }
            if origin.is_none() {
                h.origin[i] = (h.spacing[i] - f64::from(fov[i])) / 2.0;
            }
        }
    }
    Ok(Parsed { header: h, data })
}

pub(super) fn read_header(path: &Path, notices: &mut Notices) -> Result<Header> {
    let bytes = file_bytes(path, Format::Stimulate)?;
    parse(path, &bytes, notices).map(|p| p.header)
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let bytes = file_bytes(path, Format::Stimulate)?;
    let Parsed { header: h, data } = parse(path, &bytes, notices)?;
    let name = path.to_string_lossy();
    let data_path: PathBuf = match data.filter(|d| !d.is_empty()) {
        Some(d) if d.contains(['/', '\\']) => PathBuf::from(d),
        Some(d) => {
            let folder = path.parent().unwrap_or(Path::new(""));
            if folder.as_os_str().is_empty() {
                if notices.reproduce() {
                    notices.add(
                        &defects::ITK_130,
                        format!("the voxels of '{name}' are looked for as '/{d}', as in ITK"),
                    );
                    PathBuf::from(format!("/{d}"))
                } else {
                    notices.add(
                        &defects::ITK_130,
                        format!(
                            "the voxels of '{name}' are read from '{d}' beside it; ITK looks for \
                             '/{d}'"
                        ),
                    );
                    PathBuf::from(d)
                }
            } else {
                folder.join(d)
            }
        }
        None => {
            // `name.sdt` after the header's whole name, then in place of `.spr`.
            let long = PathBuf::from(format!("{name}.sdt"));
            if long.exists() {
                long
            } else {
                PathBuf::from(format!("{}sdt", &name[..name.len() - 3]))
            }
        }
    };
    let bytes = file_bytes(&data_path, Format::Stimulate)?;
    let mut out = Samples::zeros(h.component, h.values());
    let n = out.bytes().len();
    if bytes.len() < n {
        return failed(
            Format::Stimulate,
            format!(
                "Read failed: Wanted {n} bytes, but read {} bytes. from file {}",
                bytes.len(),
                data_path.display()
            ),
        );
    }
    out.bytes_mut().copy_from_slice(&bytes[..n]);
    swap_elements(out.bytes_mut(), h.component.size());
    Ok((h, out))
}

pub(super) fn write(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    let n = image.ndim();
    if !(2..=4).contains(&n) {
        return failed(
            Format::Stimulate,
            "Stimulate Writer can only write 2,3 or 4-dimensional images",
        );
    }
    let kind = match image.component {
        Component::I8 => "BYTE",
        Component::I16 => "WORD",
        Component::I32 => "LWORD",
        Component::F32 => "REAL",
        Component::F64 => "COMPLEX",
        _ => {
            let what = "Stimulate files have no unsigned types";
            if notices.fix() {
                notices.add(
                    &defects::ITK_129,
                    format!("'{name}' is not written: {what}; ITK leaves its dataType empty"),
                );
                return failed(Format::Stimulate, what);
            }
            notices.add(
                &defects::ITK_129,
                format!("the dataType of '{name}' is empty, as in ITK: {what}"),
            );
            ""
        }
    };
    let g = image.geometry;
    let list = |v: &mut dyn Iterator<Item = f64>| -> String {
        v.map(|x| format!(" {}", cfmt::ostream(x))).collect()
    };
    let size: String = g.size.iter().map(|s| format!(" {s}")).collect();
    let data_name = format!("{}sdt", &name[..name.len() - 3]);
    let head = format!(
        "numDim: {n}\ndim:{size}\norigin:{}\nfov:{}\ninterval:{}\ndataType: {kind}\n\
         stimFileName: {data_name}\n",
        list(&mut image.origin().into_iter()),
        list(&mut (0..n).map(|i| g.spacing[i] * g.size[i] as f64)),
        list(&mut g.spacing.iter().copied()),
    );
    let mut data = image.data.to_vec();
    if !kind.is_empty() {
        swap_elements(&mut data, image.component.size());
    }
    write_file(Path::new(name), Format::Stimulate, &[head.as_bytes()])?;
    write_file(Path::new(&data_name), Format::Stimulate, &[&data])
}
