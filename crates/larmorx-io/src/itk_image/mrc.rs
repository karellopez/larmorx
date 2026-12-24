// SPDX-License-Identifier: Apache-2.0
//! MRC files of electron microscopy (`.mrc`, `.rec`): ITK 5.4.5's `MRCImageIO` and
//! `MRCHeaderObject`. A header of 1,024 bytes, an extended header, and the voxels; always three
//! dimensions when read, no direction.

use std::borrow::Cow;
use std::path::Path;

use larmorx_core::defects::Notices;

use super::{
    Component, Format, Header, Image, Pixel, Result, Samples, Value, copy_voxels, failed,
    file_bytes, has_extension, swap_elements, write_file,
};

const HEADER: usize = 1024;
pub(super) const EXTENSIONS: [&str; 2] = [".mrc", ".rec"];

/// By its name alone, or by `MAP ` at byte 208.
pub(super) fn can_read(name: &str, head: &[u8]) -> bool {
    has_extension(name, &EXTENSIONS, true) || (head.len() >= 216 && &head[208..212] == b"MAP ")
}

/// Bytes of the header by the places of its fields (`MRCHeaderObject::Header`).
struct Fields<'a> {
    b: &'a [u8],
    big: bool,
}

impl Fields<'_> {
    fn i32(&self, at: usize) -> i32 {
        let v: [u8; 4] = self.b[at..at + 4].try_into().expect("four bytes");
        if self.big {
            i32::from_be_bytes(v)
        } else {
            i32::from_le_bytes(v)
        }
    }

    fn f32(&self, at: usize) -> f32 {
        f32::from_bits(self.i32(at) as u32)
    }
}

/// The header, whether the data are big-endian, and where they start.
fn parse(b: &[u8]) -> Result<(Header, bool, usize)> {
    if b.len() < HEADER {
        return failed(
            Format::Mrc,
            format!(
                "Header Read failed: Wanted {HEADER} bytes, but read {} bytes.",
                b.len()
            ),
        );
    }
    let unrecognized = || failed(Format::Mrc, "Unrecognized header");
    if !matches!(&b[208..212], b"MAP " | [0, 0, 0, 0]) {
        return unrecognized();
    }
    let maps = |f: &Fields<'_>| [64, 68, 72].map(|at| f.i32(at));
    let mut f = Fields {
        b,
        big: match b[212] {
            17 => true,
            68 => false,
            0 if b[212..216] == [0; 4] => false,
            _ => return unrecognized(),
        },
    };
    if b[212] == 0 && maps(&f).iter().any(|m| !(1..=3).contains(m)) {
        f.big = true;
    }
    let size = [0, 4, 8].map(|at| f.i32(at));
    let start = [16, 20, 24].map(|at| f.i32(at));
    if size.iter().any(|n| !(1..=65535).contains(n))
        || maps(&f).iter().any(|m| !(1..=3).contains(m))
        || size.iter().zip(start).any(|(n, s)| s >= *n)
    {
        return unrecognized();
    }
    let (amin, amax) = (f.f32(76), f.f32(80));
    let (component, components, pixel) = match f.i32(12) {
        0 if amin < 0.0 && amax >= amin => (Component::I8, 1, Pixel::Scalar),
        0 => (Component::U8, 1, Pixel::Scalar),
        1 => (Component::I16, 1, Pixel::Scalar),
        2 => (Component::F32, 1, Pixel::Scalar),
        3 => (Component::I16, 2, Pixel::Complex),
        4 => (Component::F32, 2, Pixel::Complex),
        6 => (Component::U16, 1, Pixel::Scalar),
        16 => (Component::U8, 3, Pixel::Rgb),
        _ => return failed(Format::Mrc, "Unrecognized mode"),
    };
    let mut h = Header::new(
        Format::Mrc,
        component,
        size.iter().map(|&n| n as usize).collect(),
    );
    h.components = components;
    h.pixel = pixel;
    for i in 0..3 {
        let len = f.f32(40 + 4 * i);
        if len != 0.0 {
            h.spacing[i] = f64::from(len / f.i32(28 + 4 * i) as f32);
        }
        h.origin[i] = f64::from(f.f32(196 + 4 * i));
    }
    h.dictionary.set(
        "MRCHeader",
        Value::Other("N3itk12SmartPointerIKNS_15MRCHeaderObjectEEE"),
    );
    let extended = f.i32(92).max(0) as usize;
    if b.len() < HEADER + extended {
        return failed(Format::Mrc, "Extended Header Read failed.");
    }
    Ok((h, f.big, HEADER + extended))
}

pub(super) fn read_header(path: &Path) -> Result<Header> {
    file_bytes(path, Format::Mrc).and_then(|b| Ok(parse(&b)?.0))
}

pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let b = file_bytes(path, Format::Mrc)?;
    let (h, big, at) = parse(&b)?;
    let mut out = Samples::zeros(h.component, h.values());
    copy_voxels(out.bytes_mut(), &b[at..], path, Format::Mrc, notices)?;
    if big {
        swap_elements(out.bytes_mut(), h.component.size());
    }
    Ok((h, out))
}

/// `min_max_element` (pairs compared first, so a NaN is met as ITK meets it) and the mean, as the
/// floats of the header.
fn statistics<T: super::Sample + PartialOrd + Into<f64>>(data: &[u8]) -> [f32; 3] {
    // (The bytes are an image's own values, in place; copied only if they do not stand as such.)
    let v: Cow<'_, [T]> = match bytemuck::try_cast_slice(data) {
        Ok(v) => Cow::Borrowed(v),
        Err(_) => data
            .chunks_exact(size_of::<T>())
            .map(bytemuck::pod_read_unaligned)
            .collect(),
    };
    let (mut lo, mut hi) = (v[0], v[0]);
    let (pairs, last) = v[1..].as_chunks::<2>();
    for p in pairs {
        let (small, large) = if p[1] < p[0] {
            (p[1], p[0])
        } else {
            (p[0], p[1])
        };
        if small < lo {
            lo = small;
        }
        if hi < large {
            hi = large;
        }
    }
    if let [x] = last {
        if *x < lo {
            lo = *x;
        }
        if hi < *x {
            hi = *x;
        }
    }
    let sum = v.iter().fold(0.0f64, |s, &x| s + x.into());
    [lo.into(), hi.into(), sum / v.len() as f64].map(|x: f64| x as f32)
}

pub(super) fn write(name: &str, image: &Image<'_>) -> Result<()> {
    let n = image.ndim();
    if n > 3 {
        return failed(
            Format::Mrc,
            "MRC Writer can not write more than 3-dimensional images",
        );
    }
    let mode = match (image.components, image.component, image.pixel) {
        (1, Component::U8, _) => 0,
        (1, Component::I16, _) => 1,
        (1, Component::F32, _) => 2,
        (1, Component::U16, _) => 6,
        (2, Component::I16, Pixel::Complex) => 3,
        (2, Component::F32, Pixel::Complex) => 4,
        (3, Component::U8, _) => 16,
        _ => {
            return failed(
                Format::Mrc,
                "Unsupported pixel type\nSupported pixel types include unsigned byte, unsigned \
                 short, short, float, rgb unsigned char, float complex",
            );
        }
    };
    let stats = match mode {
        0 => statistics::<u8>(image.data),
        1 => statistics::<i16>(image.data),
        2 => statistics::<f32>(image.data),
        6 => statistics::<u16>(image.data),
        16 => [0.0, 255.0, 127.5],
        _ => [-1.0, 1.0, 0.0],
    };
    let g = image.geometry;
    let origin = image.origin();
    let mut head = vec![0u8; HEADER];
    let mut put = |at: usize, v: [u8; 4]| head[at..at + 4].copy_from_slice(&v);
    for (i, statistic) in stats.iter().enumerate() {
        let size = *g.size.get(i).unwrap_or(&1) as i32;
        put(4 * i, size.to_le_bytes());
        put(28 + 4 * i, size.to_le_bytes());
        let len = match g.spacing.get(i) {
            Some(s) => (s * f64::from(size as f32)) as f32,
            None => 1.0,
        };
        put(40 + 4 * i, len.to_le_bytes());
        put(52 + 4 * i, 90.0f32.to_le_bytes());
        put(64 + 4 * i, (i as i32 + 1).to_le_bytes());
        put(76 + 4 * i, statistic.to_le_bytes());
        put(
            196 + 4 * i,
            (*origin.get(i).unwrap_or(&0.0) as f32).to_le_bytes(),
        );
    }
    put(12, i32::to_le_bytes(mode));
    put(208, *b"MAP ");
    put(212, [68, 68, 0, 0]);
    write_file(Path::new(name), Format::Mrc, &[&head, image.data])
}
