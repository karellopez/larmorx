// SPDX-License-Identifier: Apache-2.0
//! ITK's HDF5 images (`.h5`, `.hdf5` and six other names): ITK 5.4.5's `HDF5ImageIO` over the
//! HDF5 1.12.1 it bundles, here over [`larmorx_hdf5`]. The image is the group `/ITKImage/0`: its
//! origin, directions, spacing and size, the voxels in chunks of one step of the slowest axis
//! (deflate at level 5), and the dictionary, one dataset an entry.
//!
//! The times HDF5 stores in every object are 0 here; the dictionary's entries of the types `bool`
//! and `long` are read as the numbers they are stored as (ITK marks them with an attribute).

use std::path::Path;

use larmorx_hdf5::datatype::Order;
use larmorx_hdf5::write::{Element, Writer};
use larmorx_hdf5::{Datatype, File, FloatType};

use super::{
    Component, Dictionary, Format, Header, Image, Result, Samples, Value, failed, write_with,
};

const VERSION: &str = "5.4.5";
const HDF5_VERSION: &str = "HDF5 library version: 1.12.1";
const LEVEL: u32 = 5;

/// Whatever its name: an HDF5 file with the group `/ITKImage`.
pub(super) fn can_read(path: &Path, head: &[u8]) -> bool {
    // The signature stands at 0, 512, 1024, 2048, ...
    let signed = std::iter::once(0)
        .chain((9..16).map(|k| 1usize << k))
        .any(|at| {
            head.get(at..at + 8)
                .is_some_and(|b| b == larmorx_hdf5::superblock::SIGNATURE)
        });
    signed && File::open(path).is_ok_and(|f| f.exists("/ITKImage").unwrap_or(false))
}

fn wrong<T>(path: &Path, e: impl std::fmt::Display) -> Result<T> {
    failed(Format::Hdf5, format!("{}: {e}", path.display()))
}

/// The component type of a stored type. ITK compares with the machine's own types, so big-endian
/// numbers are refused.
fn component_of(t: &Datatype) -> Option<Component> {
    match t {
        Datatype::Integer {
            size,
            order: Order::Le,
            signed,
        } => Some(match (size, signed) {
            (1, false) => Component::U8,
            (1, true) => Component::I8,
            (2, false) => Component::U16,
            (2, true) => Component::I16,
            (4, false) => Component::U32,
            (4, true) => Component::I32,
            (8, false) => Component::U64,
            (8, true) => Component::I64,
            _ => return None,
        }),
        Datatype::Float(f) if *f == FloatType::NATIVE_FLOAT => Some(Component::F32),
        Datatype::Float(f) if *f == FloatType::NATIVE_DOUBLE => Some(Component::F64),
        _ => None,
    }
}

/// A dataset's numbers in its own type, and its dimensions.
fn numbers(f: &File, path: &Path, name: &str, n_threads: usize) -> Result<(Vec<u64>, Samples)> {
    let run = || -> larmorx_hdf5::Result<Option<(Vec<u64>, Samples)>> {
        let info = f.dataset(f.resolve(name)?)?;
        let Some(component) = component_of(&info.dtype) else {
            return Ok(None);
        };
        let raw = f.read_raw(&info, n_threads)?;
        let count = raw.len() / component.size();
        let s = Samples::from_bytes(component, count, &raw);
        Ok(Some((info.space.dims().to_vec(), s)))
    };
    match run() {
        Ok(Some(v)) => Ok(v),
        Ok(None) => wrong(path, format!("{name}: unsupported HDF5 data type")),
        Err(e) => wrong(path, e),
    }
}

/// The values as doubles.
fn doubles(s: Samples) -> Vec<f64> {
    match s.into_voxels(1) {
        crate::nifti::itk::ItkVoxels::F32(v) => v.into_iter().map(f64::from).collect(),
        crate::nifti::itk::ItkVoxels::F64(v) => v,
    }
}

fn parse(f: &File, path: &Path) -> Result<Header> {
    let base = "/ITKImage/0";
    let vector = |name: &str| numbers(f, path, &format!("{base}/{name}"), 1);
    let (dims, directions) = vector("Directions")?;
    let [columns, n] = dims[..] else {
        return wrong(path, " Wrong # of dims for Image Directions in HDF5 File");
    };
    let (columns, n) = (columns as usize, n as usize);
    let directions = doubles(directions);
    let origin = doubles(vector("Origin")?.1);
    let spacing = doubles(vector("Spacing")?.1);
    let size: Vec<usize> = doubles(vector("Dimension")?.1)
        .into_iter()
        .map(|v| v as usize)
        .collect();
    if origin.len() < n || spacing.len() < n || size.len() < n || columns != n || n == 0 {
        return wrong(
            path,
            "the origin, spacing or size of another number of dimensions",
        );
    }
    let data = format!("{base}/VoxelData");
    let info = match f.resolve(&data).and_then(|a| f.dataset(a)) {
        Ok(i) => i,
        Err(e) => return wrong(path, e),
    };
    let Some(component) = component_of(&info.dtype) else {
        return wrong(path, "unsupported HDF5 data type");
    };
    let mut h = Header::new(Format::Hdf5, component, size[..n].to_vec());
    h.origin = origin[..n].to_vec();
    h.spacing = spacing[..n].to_vec();
    h.direction = directions
        .chunks_exact(columns)
        .map(<[f64]>::to_vec)
        .collect();
    // `HDF5ImageIO` leaves the pixel type a scalar's, whatever the components.
    if info.space.rank() > n {
        h.components = info.space.dims()[info.space.rank() - 1] as usize;
    }
    h.dictionary = Dictionary::new();
    let group = format!("{base}/MetaData");
    if let Ok(links) = f.resolve(&group).and_then(|a| f.links(a)) {
        for l in links {
            let name = String::from_utf8_lossy(&l.name).into_owned();
            if let Some(v) = entry(f, path, &format!("{group}/{name}")) {
                h.dictionary.set(l.name.clone(), v);
            }
        }
    }
    Ok(h)
}

/// One entry of the dictionary: a string or a number.
fn entry(f: &File, path: &Path, name: &str) -> Option<Value> {
    let info = f.dataset(f.resolve(name).ok()?).ok()?;
    if info.space.rank() != 1 {
        return None;
    }
    if info.dtype.is_variable_string() {
        let v = f.read_strings(&info).ok()?;
        return Some(Value::Text(v.into_iter().next()??));
    }
    let (_, s) = numbers(f, path, name, 1).ok()?;
    if s.len() != 1 {
        return Some(Value::Array(s));
    }
    Some(match s {
        Samples::U8(v) => Value::UnsignedChar(v[0]),
        Samples::I8(v) => Value::Char(v[0]),
        Samples::U16(v) => Value::UnsignedShort(v[0]),
        Samples::I16(v) => Value::Short(v[0]),
        Samples::U32(v) => Value::UnsignedInt(v[0]),
        Samples::I32(v) => Value::Int(v[0]),
        Samples::U64(v) => Value::UnsignedLong(v[0]),
        Samples::I64(v) => Value::Long(v[0]),
        Samples::F32(v) => Value::Float(v[0]),
        Samples::F64(v) => Value::Double(v[0]),
    })
}

fn open(path: &Path) -> Result<File> {
    File::open(path).or_else(|e| wrong(path, e))
}

pub(super) fn read_header(path: &Path) -> Result<Header> {
    parse(&open(path)?, path)
}

pub(super) fn read(path: &Path) -> Result<(Header, Samples)> {
    let f = open(path)?;
    let h = parse(&f, path)?;
    let threads = rayon::current_num_threads();
    let (_, s) = numbers(&f, path, "/ITKImage/0/VoxelData", threads)?;
    if s.len() != h.values() {
        return wrong(path, "the voxels are not as many as the header says");
    }
    Ok((h, s))
}

/// `ComponentToString` and the type the values are stored in.
fn stored(c: Component) -> (&'static str, Element) {
    let int = |size, signed| Element::Int { size, signed };
    match c {
        Component::U8 => ("UCHAR", int(1, false)),
        Component::I8 => ("CHAR", int(1, true)),
        Component::U16 => ("USHORT", int(2, false)),
        Component::I16 => ("SHORT", int(2, true)),
        Component::U32 => ("UINT", int(4, false)),
        Component::I32 => ("INT", int(4, true)),
        Component::U64 => ("ULONG", int(8, false)),
        Component::I64 => ("LONG", int(8, true)),
        Component::F32 => ("FLOAT", Element::F32),
        Component::F64 => ("DOUBLE", Element::F64),
    }
}

pub(super) fn write(name: &str, image: &Image<'_>) -> Result<()> {
    let path = Path::new(name);
    let mut stored = Ok(());
    write_with(path, Format::Hdf5, |f| {
        let mut w = Writer::into_file(0, f.get_ref().try_clone()?);
        stored = layout(&mut w, image);
        w.finish_file()
    })?;
    stored.or_else(|e| wrong(path, e))
}

fn layout(w: &mut Writer, image: &Image<'_>) -> larmorx_hdf5::Result<()> {
    let g = image.geometry;
    let n = image.ndim() as u64;
    let le = |v: &[f64]| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
    let (type_name, element) = stored(image.component);
    let root = w.root();
    w.write_string(root, "ITKVersion", VERSION.as_bytes())?;
    w.write_string(root, "HDFVersion", HDF5_VERSION.as_bytes())?;
    let images = w.create_group(root, "ITKImage")?;
    let group = w.create_group(images, "0")?;
    let f64s = |w: &mut Writer, name: &str, dims: &[u64], v: &[f64]| {
        w.write_array(group, name, Element::F64, dims, &le(v), None)
    };
    f64s(w, "Origin", &[n], &image.origin())?;
    let axes: Vec<f64> = (0..image.ndim()).flat_map(|i| image.axis(i)).collect();
    f64s(w, "Directions", &[n, n], &axes)?;
    f64s(w, "Spacing", &[n], &g.spacing)?;
    let size: Vec<u8> = g
        .size
        .iter()
        .flat_map(|s| (*s as u64).to_le_bytes())
        .collect();
    let long = Element::Int {
        size: 8,
        signed: false,
    };
    w.write_array(group, "Dimension", long, &[n], &size, None)?;
    w.write_string(group, "VoxelType", type_name.as_bytes())?;
    let mut dims: Vec<u64> = g.size.iter().rev().map(|s| *s as u64).collect();
    if image.components > 1 {
        dims.push(image.components as u64);
    }
    w.write_array(group, "VoxelData", element, &dims, image.data, Some(LEVEL))?;

    let entries: Vec<(&[u8], &Value)> = image
        .meta
        .dictionary
        .iter()
        .filter(|(_, v)| {
            !matches!(
                v,
                Value::Doubles(_)
                    | Value::Lists(_)
                    | Value::Matrix(_)
                    | Value::Other(_)
                    | Value::Bool(_)
            )
        })
        .collect();
    let names: Vec<&[u8]> = entries.iter().map(|(k, _)| *k).collect();
    let meta = w.create_group_for(group, "MetaData", &names)?;
    for (key, value) in entries {
        let key = String::from_utf8_lossy(key);
        let int = |size: u8, signed: bool| Element::Int { size, signed };
        let (element, bytes) = match value {
            Value::Text(t) => {
                w.write_string(meta, &key, t)?;
                continue;
            }
            Value::Char(v) => (int(1, true), v.to_le_bytes().to_vec()),
            Value::UnsignedChar(v) => (int(1, false), v.to_le_bytes().to_vec()),
            Value::Short(v) => (int(2, true), v.to_le_bytes().to_vec()),
            Value::UnsignedShort(v) => (int(2, false), v.to_le_bytes().to_vec()),
            Value::Int(v) => (int(4, true), v.to_le_bytes().to_vec()),
            Value::UnsignedInt(v) => (int(4, false), v.to_le_bytes().to_vec()),
            Value::Long(v) => (int(4, true), (*v as i32).to_le_bytes().to_vec()),
            Value::UnsignedLong(v) => (int(4, false), (*v as u32).to_le_bytes().to_vec()),
            Value::Float(v) => (Element::F32, v.to_le_bytes().to_vec()),
            Value::Double(v) => (Element::F64, v.to_le_bytes().to_vec()),
            Value::Array(s) => {
                let element = stored(s.component()).1;
                w.write_array(meta, &key, element, &[s.len() as u64], s.bytes(), None)?;
                continue;
            }
            _ => continue,
        };
        w.write_array(meta, &key, element, &[1], &bytes, None)?;
    }
    Ok(())
}
