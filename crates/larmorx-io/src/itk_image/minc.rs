// SPDX-License-Identifier: Apache-2.0
//! MINC 2 images (`.mnc`, `.mnc2`): ITK 5.4.5's `MINCImageIO` over the libminc 2.4.06 it bundles, here over
//! [`larmorx_hdf5`]. A MINC 2 file is an HDF5 file: the voxels are the dataset `/minc-2.0/image/0/image`, its attribute
//! `dimorder` names the dimensions, the slowest first, and each has its length, start, step and direction in the attributes
//! of a dataset under `/minc-2.0/dimensions`. The voxels may be stored as integers, scaled for the whole file or slice by
//! slice (`image-min`, `image-max`, `valid_range`).
//!
//! ITK builds libminc without MINC 1 (netCDF) files, and reads no compressed `.mnc.gz`. The names of the person, the
//! machine and the process that libminc stores in every file (`ident`) are fixed words here ([`IDENT`]).

use std::collections::BTreeMap;
use std::path::Path;

use larmorx_core::defects::{self, Notices};
use larmorx_core::vnl_svd::vnl_inverse;
use larmorx_hdf5::datatype::Order;
use larmorx_hdf5::write::{AttributeValue, Dataset, Element, GroupId, ObjectId, Writer};
use larmorx_hdf5::{Attribute, Block, DatasetInfo, Datatype, File, FloatType, ObjectKind};

use super::{
    Component, Dictionary, Format, Frames, Header, Image, Pixel, Result, Samples, Value, failed,
    write_with,
};

const IMAGE: &str = "/minc-2.0/image/0/image";
/// `MI2_CHAR_LENGTH`: the room for a name or a class.
const ROOM: usize = 128;
/// `_MI1_MAX_VAR_BUFFER_SIZE`: the bytes a chunk holds at most.
const CHUNK: u64 = 1_000_000;
const LEVEL: u32 = 4;
/// The names of the axes, x first, as in space and in frequency.
const AXES: [[&str; 2]; 3] = [
    ["xspace", "xfrequency"],
    ["yspace", "yfrequency"],
    ["zspace", "zfrequency"],
];
const TIME: [&str; 2] = ["time", "tfrequency"];
const VECTOR: &str = "vector_dimension";
/// What stands in a written file's `ident`, where libminc has the user, the machine, the time, the process and a count.
const IDENT: &[u8] = b"larmorx:larmorx:2000.01.01.00.00.00:0:1";

fn wrong<T>(path: &Path, message: impl std::fmt::Display) -> Result<T> {
    failed(Format::Minc, format!("{}: {message}", path.display()))
}

// ---------------------------------------------------------------------------------------------------------------------
// Reading

/// A dimension of the file, as its attributes describe it.
struct Axis {
    name: String,
    length: usize,
    start: f64,
    step: f64,
    cosines: [f64; 3],
}

/// Where a file's dimension goes in the image: how far apart its steps lie in the buffer, and whether it runs backwards.
struct Place {
    length: usize,
    stride: usize,
    flipped: bool,
}

struct Volume {
    header: Header,
    info: DatasetInfo,
    places: Vec<Place>,
    /// The real values of the least and the greatest valid voxel, slice by slice, the dimensions of the slices, and the
    /// valid voxels; nothing where the values are the voxels.
    scaling: Option<Scaling>,
}

struct Scaling {
    low: Vec<f64>,
    high: Vec<f64>,
    dims: Vec<u64>,
    valid: (f64, f64),
}

/// The attribute `name` of the object at `path`, or nothing (`H5Aopen_name` behind `H5E_BEGIN_TRY`).
fn attribute(f: &File, path: &str, name: &str) -> Option<Attribute> {
    let all = f.attributes(f.resolve(path).ok()?).ok()?;
    all.into_iter().find(|a| a.name == name.as_bytes())
}

/// `miget_attribute(..., MI_TYPE_STRING, room)`.
fn text_of(f: &File, path: &str, name: &str) -> Option<String> {
    let a = attribute(f, path, name)?;
    Some(String::from_utf8_lossy(a.text(ROOM)?).into_owned())
}

/// `miget_attribute(..., MI_TYPE_DOUBLE, room)`: at most `room` numbers.
fn numbers_of(f: &File, path: &str, name: &str, room: usize) -> Option<Vec<f64>> {
    let a = attribute(f, path, name)?;
    (a.len() <= room).then(|| a.doubles()).flatten()
}

/// `_miget_file_dimension`.
fn axis(f: &File, name: &str) -> Option<Axis> {
    let path = format!("/minc-2.0/dimensions/{name}");
    let one = |what: &str| numbers_of(f, &path, what, 1).and_then(|v| v.first().copied());
    let length = one("length")?.clamp(0.0, f64::from(u32::MAX)) as usize;
    let vector = name == VECTOR;
    let mut cosines = [0.0; 3];
    match numbers_of(f, &path, "direction_cosines", 3) {
        Some(v) => cosines[..v.len()].copy_from_slice(&v),
        None => {
            if let Some(k) = AXES.iter().position(|a| a[0] == name) {
                cosines[k] = 1.0;
            }
        }
    }
    Some(Axis {
        name: name.to_owned(),
        length,
        start: if vector {
            0.0
        } else {
            one("start").unwrap_or(0.0)
        },
        step: if vector {
            0.0
        } else {
            one("step").unwrap_or(1.0)
        },
        cosines,
    })
}

/// The type of the stored voxels, those of a label volume in the type its labels are stored in.
fn stored(t: &Datatype) -> &Datatype {
    match t {
        Datatype::Enum { base } => base,
        t => t,
    }
}

fn component_of(t: &Datatype) -> Option<Component> {
    let native = |f: &FloatType, of: FloatType| *f == of || *f == of.with_order(Order::Be);
    Some(match t {
        Datatype::Integer { size, signed, .. } => match (size, signed) {
            (1, false) => Component::U8,
            (1, true) => Component::I8,
            (2, false) => Component::U16,
            (2, true) => Component::I16,
            (4, false) => Component::U32,
            (4, true) => Component::I32,
            _ => return None,
        },
        Datatype::Float(f) if native(f, FloatType::NATIVE_FLOAT) => Component::F32,
        Datatype::Float(f) if native(f, FloatType::NATIVE_DOUBLE) => Component::F64,
        _ => return None,
    })
}

/// `typeid(...).name()` of the stored type: the dictionary's `storage_data_type`.
const LETTERS: [(Component, &str); 8] = [
    (Component::I8, "c"),
    (Component::U8, "h"),
    (Component::I16, "s"),
    (Component::U16, "t"),
    (Component::I32, "i"),
    (Component::U32, "j"),
    (Component::F32, "f"),
    (Component::F64, "d"),
];

/// `miinit_default_range`: the valid voxels where the file does not say.
fn default_range(c: Component) -> (f64, f64) {
    match c {
        Component::I8 => (f64::from(i8::MIN), f64::from(i8::MAX)),
        Component::U8 => (0.0, f64::from(u8::MAX)),
        Component::I16 => (f64::from(i16::MIN), f64::from(i16::MAX)),
        Component::U16 => (0.0, f64::from(u16::MAX)),
        Component::I32 => (f64::from(i32::MIN), f64::from(i32::MAX)),
        Component::U32 => (0.0, f64::from(u32::MAX)),
        Component::F32 => (f64::from(-f32::MAX), f64::from(f32::MAX)),
        _ => (-f64::MAX, f64::MAX),
    }
}

/// A dataset's numbers as doubles, and its dimensions.
fn doubles(f: &File, name: &str) -> Option<(Vec<u64>, Vec<f64>)> {
    let info = f.dataset(f.resolve(name).ok()?).ok()?;
    let data = f.read_raw(&info, 1).ok()?;
    let dims = info.space.dims().to_vec();
    let a = Attribute {
        name: Vec::new(),
        dtype: info.dtype,
        space: info.space,
        data,
    };
    Some((dims, a.doubles()?))
}

/// `miopen_volume` and `MINCImageIO::ReadImageInformation`.
fn parse(f: &File, path: &Path) -> Result<Volume> {
    let Ok(info) = f.resolve(IMAGE).and_then(|a| f.dataset(a)) else {
        return wrong(path, "Could not open file: a file without a MINC 2 image");
    };
    let rank = info.space.rank();
    let Some(order) = text_of(f, IMAGE, "dimorder").filter(|_| rank > 0) else {
        return wrong(path, "Could not open file: the image names no dimensions");
    };
    let Some(component) = component_of(stored(&info.dtype)) else {
        return wrong(path, "Bad data type");
    };
    let mut axes = Vec::with_capacity(rank);
    for name in order.split(',').take(rank) {
        let Some(a) = axis(f, name) else {
            return wrong(path, format!("the dimension '{name}' has no length"));
        };
        axes.push(a);
    }
    if axes.len() != rank {
        return wrong(
            path,
            format!("{} dimensions are named, the image has {rank}", axes.len()),
        );
    }

    // Where x, y, z, the time and the components stand among the file's dimensions.
    let mut dictionary = Dictionary::new();
    let mut spatial = [None; 3];
    let (mut time, mut vector) = (None, None);
    let mut signs = String::new();
    for (i, a) in axes.iter().enumerate() {
        let sign = if a.step < 0.0 { '-' } else { '+' };
        let (at, sign, letter) =
            if let Some(k) = AXES.iter().position(|n| n.contains(&a.name.as_str())) {
                (&mut spatial[k], sign, ['X', 'Y', 'Z'][k])
            } else if a.name == VECTOR {
                (&mut vector, '+', 'V')
            } else if TIME.contains(&a.name.as_str()) {
                (&mut time, sign, 'T')
            } else {
                return wrong(path, format!("Unsupported MINC dimension:{}", a.name));
            };
        if at.replace(i).is_some() {
            return wrong(path, format!("the dimension '{}' twice", a.name));
        }
        signs.extend([sign, letter]);
    }
    let n = spatial.iter().flatten().count();
    if n == 0 {
        return wrong(
            path,
            " minc files without spatial dimensions are not supported!",
        );
    }
    if vector.is_some() && time.is_some() {
        return wrong(
            path,
            " 4D minc files vector dimension are not supported currently",
        );
    }
    if let Some(k) = (n..3).find(|&k| spatial[k].is_some()) {
        return wrong(
            path,
            format!("Index: {k} is out of bounds, expected maximum is {}", n - 1),
        );
    }
    if let Some(a) = axes
        .iter()
        .find(|a| a.name != VECTOR && (a.step == 0.0 || a.length == 0))
    {
        return wrong(
            path,
            format!("the dimension '{}' has no step or no length", a.name),
        );
    }

    // `miset_dimension_apparent_voxel_order(..., MI_POSITIVE)`: every dimension runs forwards.
    let forwards = |a: &Axis| {
        if a.step > 0.0 {
            (a.start, a.step)
        } else {
            (a.start + a.step * (a.length as f64 - 1.0), -a.step)
        }
    };
    let size = (0..n)
        .map(|k| axes[spatial[k].expect("counted")].length)
        .collect();
    let mut h = Header::new(Format::Minc, component, size);
    let mut start = [0.0; 3];
    let mut cosines = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for k in 0..n {
        let a = &axes[spatial[k].expect("counted")];
        (start[k], h.spacing[k]) = forwards(a);
        cosines[k] = a.cosines;
        h.direction[k] = a.cosines.to_vec();
    }
    h.origin = (0..n)
        .map(|r| (0..3).fold(0.0, |sum, c| sum + cosines[c][r] * start[c]))
        .collect();
    let last = vector.or(time);
    h.components = last.map_or(1, |i| axes[i].length);
    if h.components == 0 {
        return wrong(path, "an image without components");
    }
    if h.components > 1 {
        h.pixel = Pixel::Vector;
    }
    match text_of(f, "/minc-2.0", "class").as_deref() {
        Some("complex" | "array__") => return wrong(path, "Bad data class "),
        _ => {}
    }

    // Each dimension's place in the image: x the fastest, after the components.
    let mut places: Vec<Place> = axes
        .iter()
        .map(|a| Place {
            length: a.length,
            stride: 1,
            flipped: a.step < 0.0,
        })
        .collect();
    let mut stride = h.components;
    for at in spatial.iter().flatten() {
        places[*at].stride = stride;
        stride *= axes[*at].length;
    }

    let valid = numbers_of(f, IMAGE, "valid_range", 2)
        .filter(|v| v.len() == 2)
        .map_or(default_range(component), |v| {
            if v[0] < v[1] {
                (v[0], v[1])
            } else {
                (v[1], v[0])
            }
        });
    let scaling = scaling(f, path, &places, valid)?;
    let floating = matches!(component, Component::F32 | Component::F64);
    if scaling.is_some() && !floating {
        h.component = Component::F32;
    }

    if let Some(v) = attribute(f, "/minc-2.0", "history")
        .as_ref()
        .and_then(|a| a.text(usize::MAX))
    {
        dictionary.text("history", v);
    }
    if let Some(i) = time {
        let (start, step) = forwards(&axes[i]);
        dictionary.set("tstart", Value::Double(start));
        dictionary.set("tstep", Value::Double(step));
    }
    dictionary.text("dimension_order", signs);
    let letter = LETTERS
        .iter()
        .find(|(c, _)| *c == component)
        .expect("every stored type has one")
        .1;
    dictionary.text("storage_data_type", letter);
    notes(f, path, &mut dictionary)?;
    h.dictionary = dictionary;
    Ok(Volume {
        header: h,
        info,
        places,
        scaling: scaling.filter(|_| !floating),
    })
}

/// The scaling between the stored voxels and the real values, or nothing where they are the same.
fn scaling(f: &File, path: &Path, places: &[Place], valid: (f64, f64)) -> Result<Option<Scaling>> {
    let read = |name: &str| doubles(f, &format!("/minc-2.0/image/0/{name}"));
    let shape = f
        .resolve("/minc-2.0/image/0/image-max")
        .and_then(|a| f.dataset(a))
        .map_or(0, |i| i.space.rank());
    if shape == 0 {
        let one = |name: &str, other: f64| match read(name) {
            Some((dims, v)) if dims.is_empty() => v.first().copied().unwrap_or(other),
            _ => other,
        };
        let (low, high) = (one("image-min", 0.0), one("image-max", 1.0));
        return Ok(((low, high) != valid).then(|| Scaling {
            low: vec![low],
            high: vec![high],
            dims: Vec::new(),
            valid,
        }));
    }
    let (Some((dims, high)), Some((other, low))) = (read("image-max"), read("image-min")) else {
        return wrong(path, " Can not get real value hyperslab!!\n");
    };
    let fits = dims.iter().zip(places).all(|(&d, p)| d >= p.length as u64);
    if dims != other || dims.len() > places.len() || !fits {
        return wrong(path, " Can not get real value hyperslab!!\n");
    }
    Ok(Some(Scaling {
        low,
        high,
        dims,
        valid,
    }))
}

/// The attributes of the variables under `/minc-2.0/info`, as `variable:attribute`.
fn notes(f: &File, path: &Path, dictionary: &mut Dictionary) -> Result<()> {
    let Ok(links) = f.resolve("/minc-2.0/info").and_then(|a| f.links(a)) else {
        return Ok(());
    };
    for link in links {
        let Ok(at) = f.resolve(&format!(
            "/minc-2.0/info/{}",
            String::from_utf8_lossy(&link.name)
        )) else {
            continue;
        };
        if !matches!(f.kind(at), Ok(ObjectKind::Group | ObjectKind::Dataset)) {
            continue;
        }
        let attributes = match f.attributes(at) {
            Ok(a) => a,
            Err(e) => return wrong(path, e),
        };
        for a in attributes {
            let mut key = link.name.clone();
            key.push(b':');
            key.extend_from_slice(&a.name);
            if a.space.rank() > 1 {
                return wrong(path, "Problem reading attribute info ");
            }
            let value = match &a.dtype {
                Datatype::String { .. } => {
                    Value::Text(a.text(usize::MAX).unwrap_or_default().to_vec())
                }
                Datatype::VarLen { string: true, .. } => continue,
                Datatype::Float(t) if t.size == 4 => match a.doubles() {
                    Some(v) if v.len() == 1 => Value::Float(v[0] as f32),
                    Some(v) => {
                        Value::Array(Samples::F32(v.into_iter().map(|x| x as f32).collect()))
                    }
                    None => continue,
                },
                Datatype::Float(_) => match a.doubles() {
                    Some(v) if v.len() == 1 => Value::Double(v[0]),
                    Some(v) => Value::Array(Samples::F64(v)),
                    None => continue,
                },
                Datatype::Integer { .. } => match a.ints() {
                    Some(v) if v.len() == 1 => Value::Int(v[0]),
                    Some(v) => Value::Array(Samples::I32(v)),
                    None => continue,
                },
                _ => return wrong(path, "Problem reading attribute info "),
            };
            dictionary.set(key, value);
        }
    }
    Ok(())
}

fn open(path: &Path, notices: &mut Notices) -> Result<File> {
    let f = open_any(path)?;
    // libminc bounds the format's version (`H5Pset_libver_bounds(..., H5F_LIBVER_V18, H5F_LIBVER_V18)`).
    let version = f.superblock().version;
    if version > 2 {
        let what = format!(
            "'{}' is in the format of HDF5 1.10 or later",
            path.display()
        );
        notices.add(
            &defects::ITK_157,
            format!("{what}, which ITK's MINC reader refuses"),
        );
        if notices.reproduce() {
            return failed(
                Format::Minc,
                format!("Could not open file \"{}\".", path.display()),
            );
        }
    }
    Ok(f)
}

fn open_any(path: &Path) -> Result<File> {
    File::open(path).or_else(|_| {
        failed(
            Format::Minc,
            format!("Could not open file \"{}\".", path.display()),
        )
    })
}

/// By the file's name alone.
pub(super) fn can_read(name: &str) -> bool {
    super::has_extension(name, &[".mnc", ".MNC", ".mnc2", ".MNC2"], false)
}

pub(super) fn read_header(path: &Path, notices: &mut Notices) -> Result<Header> {
    Ok(parse(&open(path, notices)?, path)?.header)
}

/// The volumes of a file with a time dimension, which ITK gives as the image's components.
pub(super) fn frames(h: &Header) -> Option<Frames> {
    let double = |key| h.dictionary.get_double(key).filter(|v| v.is_finite());
    let step = double("tstep")?;
    Some(Frames {
        step: if step > 0.0 { step } else { 1.0 },
        start: double("tstart").unwrap_or(0.0),
        defect: &defects::ITK_156,
        what: "time points",
    })
}

/// One stored number, exactly.
fn number(t: &Datatype, b: &[u8]) -> f64 {
    fn bytes<const N: usize>(b: &[u8], order: Order) -> [u8; N] {
        let mut v = [0; N];
        v.copy_from_slice(&b[..N]);
        if order == Order::Be {
            v.reverse();
        }
        v
    }
    match *t {
        Datatype::Integer {
            size: 1,
            signed: false,
            ..
        } => f64::from(b[0]),
        Datatype::Integer { size: 1, .. } => f64::from(b[0] as i8),
        Datatype::Integer {
            size: 2,
            signed: false,
            order,
        } => f64::from(u16::from_le_bytes(bytes(b, order))),
        Datatype::Integer { size: 2, order, .. } => f64::from(i16::from_le_bytes(bytes(b, order))),
        Datatype::Integer {
            signed: false,
            order,
            ..
        } => f64::from(u32::from_le_bytes(bytes(b, order))),
        Datatype::Integer { order, .. } => f64::from(i32::from_le_bytes(bytes(b, order))),
        Datatype::Float(FloatType { size: 4, order, .. }) => {
            f64::from(f32::from_le_bytes(bytes(b, order)))
        }
        Datatype::Float(FloatType { order, .. }) => f64::from_le_bytes(bytes(b, order)),
        _ => f64::NAN,
    }
}

/// Calls `run` with each run of voxels of a block: where it starts in the block, its coordinates in the file, where it starts
/// in the image, how far apart its voxels lie there, and their number.
fn runs(
    b: &Block<'_>,
    dims: &[u64],
    places: &[Place],
    mut run: impl FnMut(usize, &[usize], usize, isize, usize),
) {
    let rank = dims.len();
    let mut at = vec![0; rank];
    b.rows(dims, |source, target, length| {
        let mut rest = target as u64;
        for k in (0..rank).rev() {
            at[k] = (rest % dims[k]) as usize;
            rest /= dims[k];
        }
        if at.iter().zip(places).any(|(&c, p)| c >= p.length) {
            return;
        }
        let place = |c: usize, p: &Place| {
            if p.flipped {
                (p.length - 1 - c) * p.stride
            } else {
                c * p.stride
            }
        };
        let start = at.iter().zip(places).map(|(&c, p)| place(c, p)).sum();
        let last = &places[rank - 1];
        let step = if last.flipped {
            -(last.stride as isize)
        } else {
            last.stride as isize
        };
        run(
            source,
            &at,
            start,
            step,
            length.min(last.length - at[rank - 1]),
        );
    });
}

/// `miget_real_value_hyperslab`.
pub(super) fn read(path: &Path, notices: &mut Notices) -> Result<(Header, Samples)> {
    let f = open(path, notices)?;
    let Volume {
        header: h,
        info,
        places,
        scaling,
    } = parse(&f, path)?;
    let dims = info.space.dims().to_vec();
    if dims.iter().zip(&places).any(|(&d, p)| d < p.length as u64) {
        return wrong(path, " Can not get real value hyperslab!!\n");
    }
    if h.components == 1 && places.len() > h.size.len() {
        // ITK gives the start and the length of the image's dimensions; libminc takes one more of each.
        let what = format!(
            "'{}' has a time or vector dimension of one step",
            path.display()
        );
        notices.add(
            &defects::ITK_156,
            format!("{what}, with which ITK reads past an array and fails"),
        );
        if notices.reproduce() {
            return wrong(path, " Can not get real value hyperslab!!\n");
        }
    }
    let mut out = Samples::zeros(h.component, h.values());
    let size = info.dtype.size();
    let threads = rayon::current_num_threads();
    let kind = stored(&info.dtype).clone();
    let read = if let Some(s) = &scaling {
        // `APPLY_DESCALING` on 32-bit floats.
        let Samples::F32(out) = &mut out else {
            return wrong(path, "a scaled image of another type than float");
        };
        let slope: Vec<(f64, f64)> = s
            .low
            .iter()
            .zip(&s.high)
            .map(|(low, high)| {
                let scale = (high - low) / (s.valid.1 - s.valid.0);
                (scale, low - s.valid.0 * scale)
            })
            .collect();
        f.read_blocks(&info, threads, |b| {
            runs(&b, &dims, &places, |source, at, start, step, length| {
                let of = |last: usize| {
                    let whole = |k: usize| if k + 1 == dims.len() { last } else { at[k] };
                    slope[(0..s.dims.len()).fold(0, |i, k| i * s.dims[k] as usize + whole(k))]
                };
                let inner = s.dims.len() == dims.len();
                let (mut scale, mut offset) = of(at[dims.len() - 1]);
                let mut target = start as isize;
                for i in 0..length {
                    if inner {
                        (scale, offset) = of(at[dims.len() - 1] + i);
                    }
                    let v = number(&kind, &b.data[(source + i) * size..]) as f32;
                    out[target as usize] = (f64::from(v) * scale + offset) as f32;
                    target += step;
                }
            });
        })
    } else {
        let swap = match &kind {
            Datatype::Integer { order, .. } => *order == Order::Be,
            Datatype::Float(t) => t.order == Order::Be,
            _ => false,
        } && size > 1;
        let bytes = out.bytes_mut();
        f.read_blocks(&info, threads, |b| {
            runs(&b, &dims, &places, |source, _, start, step, length| {
                if step == 1 && !swap {
                    bytes[start * size..(start + length) * size]
                        .copy_from_slice(&b.data[source * size..(source + length) * size]);
                    return;
                }
                let mut target = start as isize;
                for v in b.data[source * size..].chunks_exact(size).take(length) {
                    let to = &mut bytes[target as usize * size..][..size];
                    to.copy_from_slice(v);
                    if swap {
                        to.reverse();
                    }
                    target += step;
                }
            });
        })
    };
    match read {
        Ok(()) => Ok((h, out)),
        Err(e) => wrong(path, e),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Writing

/// A dimension of the file to write.
struct Written {
    name: &'static str,
    length: usize,
    start: f64,
    step: f64,
    cosines: Option<[f64; 3]>,
    /// How far apart its steps lie in the image's buffer, and whether the file has them backwards.
    stride: usize,
    flipped: bool,
}

/// The dimensions as `MINCImageIO::WriteImageInformation` makes them, the slowest first, the components last.
fn dimensions(name: &str, image: &Image<'_>) -> Result<Vec<Written>> {
    let n = image.ndim();
    if n > 3 {
        return failed(
            Format::Minc,
            format!("{name}: Unfortunately, only up to 3D volume are supported now."),
        );
    }
    let d = &image.meta.dictionary;
    // The rows are the axes; the origin goes into their frame ("transform to minc convention").
    let rows: Vec<f64> = (0..n).flat_map(|k| image.axis(k)).collect();
    let inverse = vnl_inverse(&rows, n).unwrap_or_else(|| vec![0.0; n * n]);
    let origin = image.origin();
    let start = |k: usize| (0..n).fold(0.0, |sum, i| sum + origin[i] * inverse[i * n + k]);
    let mut out = Vec::with_capacity(n + 1);
    let mut stride = image.components;
    for k in 0..n {
        let mut cosines = [0.0; 3];
        cosines[..n].copy_from_slice(&rows[k * n..(k + 1) * n]);
        out.push(Written {
            name: AXES[k][0],
            length: image.geometry.size[k],
            start: start(k),
            step: image.geometry.spacing[k],
            cosines: Some(cosines),
            stride,
            flipped: false,
        });
        stride *= image.geometry.size[k];
    }
    out.reverse();
    if image.components > 1 {
        let time = image.components > 3;
        out.push(Written {
            name: if time { TIME[0] } else { VECTOR },
            length: image.components,
            start: d.get_double("tstart").filter(|_| time).unwrap_or(0.0),
            step: d.get_double("tstep").filter(|_| time).unwrap_or(1.0),
            cosines: None,
            stride: 1,
            flipped: false,
        });
    }
    let order = d.get_text("dimension_order").unwrap_or_default().to_vec();
    if order.len() != 2 * out.len() {
        return Ok(out);
    }
    // The order and the signs of the file the image was read from.
    let many = usize::from(image.components > 1);
    let mut places = Vec::with_capacity(out.len());
    for pair in order.chunks_exact(2) {
        let back = match pair[1].to_ascii_uppercase() {
            b'V' | b'T' if many == 1 => 0,
            b'X' => many,
            b'Y' => many + 1,
            b'Z' => many + 2,
            _ => return Ok(out),
        };
        let Some(j) = (out.len() - 1).checked_sub(back) else {
            return failed(
                Format::Minc,
                format!("{name}: a dimension order of more dimensions than the image"),
            );
        };
        if pair[0] != b'+' && !pair[1].eq_ignore_ascii_case(&b'V') {
            let a = &mut out[j];
            a.start += (a.length as f64 - 1.0) * a.step;
            a.step = -a.step;
            a.flipped = !a.flipped;
        }
        places.push(j);
    }
    let mut seen = vec![false; out.len()];
    if places
        .iter()
        .any(|&j| std::mem::replace(&mut seen[j], true))
    {
        return failed(
            Format::Minc,
            format!("{name}: Could not open file: a dimension twice in the order"),
        );
    }
    let mut all: Vec<Option<Written>> = out.into_iter().map(Some).collect();
    Ok(places.into_iter().filter_map(|j| all[j].take()).collect())
}

/// `get_buffer_min_max`: a value that is no number counts only when it is the first.
fn least_and_greatest(s: impl Iterator<Item = f64>) -> (f64, f64) {
    let mut s = s.peekable();
    let first = s.peek().copied().unwrap_or(0.0);
    s.fold((first, first), |(low, high), v| {
        (
            if v < low { v } else { low },
            if v > high { v } else { high },
        )
    })
}

/// A number stored as `c`, converted as HDF5 converts it: beyond the type's range at its end, else cut off.
fn put(c: Component, v: f64, out: &mut Vec<u8>) {
    // x86-64's conversion of what is no number: the least 32-bit integer, whose low bytes are 0.
    let int = if v.is_nan() {
        i64::from(i32::MIN)
    } else {
        v as i64
    };
    match c {
        Component::I8 => out.push((if v.is_nan() { 0 } else { int.clamp(-128, 127) }) as i8 as u8),
        Component::U8 => out.push((if v.is_nan() { 0 } else { int.clamp(0, 255) }) as u8),
        Component::I16 => {
            let v = if v.is_nan() {
                0
            } else {
                int.clamp(i16::MIN.into(), i16::MAX.into())
            };
            out.extend_from_slice(&(v as i16).to_le_bytes());
        }
        Component::U16 => {
            let v = if v.is_nan() {
                0
            } else {
                int.clamp(0, u16::MAX.into())
            };
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
        Component::I32 => {
            out.extend_from_slice(
                &(int.clamp(i32::MIN.into(), i32::MAX.into()) as i32).to_le_bytes(),
            );
        }
        Component::U32 => {
            let v = if v.is_nan() {
                0
            } else {
                int.clamp(0, u32::MAX.into())
            };
            out.extend_from_slice(&(v as u32).to_le_bytes());
        }
        Component::F32 => {
            let limit = f64::from(f32::MAX);
            let v = if v > limit {
                f32::INFINITY
            } else if v < -limit {
                f32::NEG_INFINITY
            } else {
                v as f32
            };
            out.extend_from_slice(&v.to_le_bytes());
        }
        _ => out.extend_from_slice(&v.to_le_bytes()),
    }
}

fn element(c: Component) -> Element {
    let int = |size, signed| Element::Int { size, signed };
    match c {
        Component::U8 => int(1, false),
        Component::I8 => int(1, true),
        Component::U16 => int(2, false),
        Component::I16 => int(2, true),
        Component::U32 => int(4, false),
        Component::I32 => int(4, true),
        Component::F32 => Element::F32,
        _ => Element::F64,
    }
}

/// The voxels as they are stored: in the file's order, scaled when integers stand for floats.
fn voxels(
    image: &Image<'_>,
    axes: &[Written],
    to: Component,
    scale: Option<(f64, f64)>,
) -> Option<Vec<u8>> {
    let from = image.component;
    let mut strides: Vec<usize> = vec![1; axes.len()];
    for k in (0..axes.len() - 1).rev() {
        strides[k] = strides[k + 1] * axes[k + 1].length;
    }
    let as_it_is = axes
        .iter()
        .zip(&strides)
        .all(|(a, &s)| a.stride == s && !a.flipped);
    if as_it_is && from == to {
        return None;
    }
    let size = from.size();
    let count = image.data.len() / size;
    let mut out = Vec::with_capacity(count * to.size());
    let mut at = vec![0; axes.len()];
    let kind = match from {
        Component::F32 => Datatype::Float(FloatType::NATIVE_FLOAT),
        _ => Datatype::Float(FloatType::NATIVE_DOUBLE),
    };
    for _ in 0..count {
        let place: usize = at
            .iter()
            .zip(axes)
            .map(|(&c, a)| {
                if a.flipped {
                    (a.length - 1 - c) * a.stride
                } else {
                    c * a.stride
                }
            })
            .sum();
        let b = &image.data[place * size..][..size];
        if from == to {
            out.extend_from_slice(b);
        } else {
            let mut v = number(&kind, b);
            if let Some((scale, offset)) = scale {
                v = (v * scale - offset).round_ties_even();
                if from == Component::F32 {
                    v = f64::from(v as f32);
                }
            }
            put(to, v, &mut out);
        }
        for k in (0..axes.len()).rev() {
            at[k] += 1;
            if at[k] < axes[k].length {
                break;
            }
            at[k] = 0;
        }
    }
    Some(out)
}

/// `micreate_volume`'s chunks: whole dimensions, the fastest first, while a chunk stays under a million bytes.
fn chunks(axes: &[Written], size: u64) -> Vec<u64> {
    let mut out = vec![0; axes.len()];
    let mut cells = 1;
    for (k, a) in axes.iter().enumerate().rev() {
        let n = a.length as u64;
        let room = CHUNK / (cells * size);
        out[k] = if CHUNK > n * cells * size || n < room {
            n
        } else {
            room
        };
        cells *= out[k];
    }
    out
}

type Notes = BTreeMap<String, OwnedValue>;

/// A value of an attribute to write.
enum OwnedValue {
    Text(Vec<u8>),
    F64(Vec<f64>),
    F32(Vec<f32>),
    I32(Vec<i32>),
}

impl OwnedValue {
    fn of(v: &Value) -> Option<Self> {
        Some(match v {
            // `length() + 1`: the end of the string is stored too.
            Value::Text(t) => OwnedValue::Text(t.iter().copied().chain([0]).collect()),
            Value::Double(v) => OwnedValue::F64(vec![*v]),
            Value::Float(v) => OwnedValue::F32(vec![*v]),
            Value::Int(v) => OwnedValue::I32(vec![*v]),
            Value::Array(Samples::F64(v)) => OwnedValue::F64(v.clone()),
            Value::Array(Samples::F32(v)) => OwnedValue::F32(v.clone()),
            Value::Array(Samples::I32(v)) => OwnedValue::I32(v.clone()),
            _ => return None,
        })
    }

    fn text(t: impl AsRef<[u8]>) -> Self {
        OwnedValue::Text(t.as_ref().to_vec())
    }

    fn value(&self) -> AttributeValue<'_> {
        match self {
            OwnedValue::Text(v) => AttributeValue::Text(v),
            OwnedValue::F64(v) => AttributeValue::F64(v),
            OwnedValue::F32(v) => AttributeValue::F32(v),
            OwnedValue::I32(v) => AttributeValue::I32(v),
        }
    }
}

/// `add_standard_minc_attributes`, or only the type of a variable of another name (`add_minimal_minc_attributes`).
fn standard(all: bool) -> Notes {
    let mut a = Notes::new();
    a.insert("vartype".into(), OwnedValue::text("group________"));
    if all {
        a.insert("varid".into(), OwnedValue::text("MINC standard variable"));
        a.insert("version".into(), OwnedValue::text("MINC Version    2.0"));
    }
    a
}

fn put_all(w: &mut Writer, object: impl Into<ObjectId>, notes: &Notes) -> larmorx_hdf5::Result<()> {
    let object = object.into();
    notes
        .iter()
        .try_for_each(|(name, v)| w.attribute(object, name, v.value()))
}

/// The dictionary's entries by the object they are stored at: the variables of `/minc-2.0/info`, and `history`.
struct Entries {
    variables: BTreeMap<String, Notes>,
    root: Notes,
    info: Notes,
    image: Notes,
}

/// `MINCImageIO::WriteImageInformation`'s last part and `miset_attr_values`: the entries `variable:attribute`.
fn entries(d: &Dictionary) -> Entries {
    let mut out = Entries {
        variables: BTreeMap::new(),
        root: Notes::new(),
        info: Notes::new(),
        image: Notes::new(),
    };
    for (key, value) in d.iter() {
        let key = String::from_utf8_lossy(key);
        let Some((variable, attribute)) = key.split_once(':') else {
            if let ("history", Some(v @ OwnedValue::Text(_))) =
                (key.as_ref(), OwnedValue::of(value))
            {
                out.root.insert("history".into(), v);
            }
            continue;
        };
        let Some(v) = OwnedValue::of(value) else {
            continue;
        };
        let attribute = attribute.to_owned();
        if variable == "image" {
            out.image.insert(attribute, v);
            continue;
        }
        let variable = variable.strip_prefix('/').unwrap_or(variable);
        let made = variable.rsplit('/').next().unwrap_or(variable);
        if made.is_empty() {
            let whole = ["history", "ident", "minc_version"].contains(&attribute.as_str());
            if whole { &mut out.root } else { &mut out.info }.insert(attribute, v);
            continue;
        }
        let known = ["acquisition", "patient", "study"].contains(&made);
        let notes = out
            .variables
            .entry(made.to_owned())
            .or_insert_with(|| standard(known));
        // A variable within another is not found: libminc makes one of its last name, without the attribute.
        if made == variable {
            notes.insert(attribute, v);
        }
    }
    out
}

fn group(w: &mut Writer, parent: GroupId, name: &str) -> larmorx_hdf5::Result<GroupId> {
    w.create_group(parent, name)
}

pub(super) fn write(name: &str, image: &Image<'_>) -> Result<()> {
    let from = image.component;
    if matches!(from, Component::U64 | Component::I64) {
        return failed(Format::Minc, format!("{name}: Could not read datatype"));
    }
    let axes = dimensions(name, image)?;
    let floating = matches!(from, Component::F32 | Component::F64);
    let asked = image
        .meta
        .dictionary
        .get_text("storage_data_type")
        .filter(|_| floating);
    let to = LETTERS
        .iter()
        .find(|(_, l)| Some(l.as_bytes()) == asked)
        .map_or(from, |(c, _)| *c);
    let kind = match from {
        Component::F32 => Datatype::Float(FloatType::NATIVE_FLOAT),
        Component::F64 => Datatype::Float(FloatType::NATIVE_DOUBLE),
        c => Datatype::Integer {
            size: c.size(),
            order: Order::Le,
            signed: matches!(c, Component::I8 | Component::I16 | Component::I32),
        },
    };
    let range = least_and_greatest(
        image
            .data
            .chunks_exact(from.size())
            .map(|b| number(&kind, b)),
    );
    let valid = match to {
        c if c == from => range,
        // "Special hack to deal with rounding errors"
        Component::I32 if from == Component::F32 => {
            (f64::from(i32::MIN / 2), f64::from(i32::MAX / 2))
        }
        Component::U32 if from == Component::F32 => (0.0, f64::from(u32::MAX / 2)),
        c => default_range(c),
    };
    let integers = !matches!(to, Component::F32 | Component::F64);
    let scale = (floating && integers).then(|| {
        let scale = (valid.1 - valid.0) / (range.1 - range.0);
        (scale, range.0 * scale - valid.0)
    });
    let path = Path::new(name);
    let mut stored = Ok(());
    write_with(path, Format::Minc, |f| {
        let mut w = Writer::into_file(0, f.get_ref().try_clone()?);
        stored = layout(&mut w, image, &axes, to, range, valid, scale);
        w.finish_file()
    })?;
    stored.or_else(|e| wrong(path, e))
}

fn layout(
    w: &mut Writer,
    image: &Image<'_>,
    axes: &[Written],
    to: Component,
    range: (f64, f64),
    valid: (f64, f64),
    scale: Option<(f64, f64)>,
) -> larmorx_hdf5::Result<()> {
    let entries = entries(&image.meta.dictionary);
    let root = w.root();
    let minc = group(w, root, "minc-2.0")?;
    let dimensions = group(w, minc, "dimensions")?;
    let info = group(w, minc, "info")?;
    let images = group(w, minc, "image")?;
    let full = group(w, images, "0")?;

    let mut notes = Notes::new();
    notes.insert("ident".into(), OwnedValue::text(IDENT));
    notes.insert("minc_version".into(), OwnedValue::text("2.4.06"));
    notes.insert("class".into(), OwnedValue::text("real___"));
    notes.extend(entries.root);
    put_all(w, minc, &notes)?;
    put_all(w, info, &entries.info)?;

    let double = |v: f64| OwnedValue::F64(vec![v]);
    let nothing = Dataset {
        element: Element::F64,
        dims: &[],
        chunks: None,
        fill: None,
        data: None,
    };
    for a in axes {
        let mut notes = Notes::new();
        if a.name != VECTOR {
            let time = a.name == TIME[0];
            notes = standard(true);
            notes.insert("spacing".into(), OwnedValue::text("regular__"));
            notes.insert(
                "class".into(),
                OwnedValue::text(if time { "time___" } else { "spatial" }),
            );
            notes.insert("step".into(), double(a.step));
            notes.insert("start".into(), double(a.start));
            notes.insert(
                "alignment".into(),
                OwnedValue::text(if time { "start_" } else { "centre" }),
            );
            notes.insert(
                "units".into(),
                OwnedValue::text(if time { "s" } else { "mm" }),
            );
            notes.insert("width".into(), double(1.0));
        }
        notes.insert("length".into(), OwnedValue::I32(vec![a.length as i32]));
        if let Some(c) = a.cosines {
            notes.insert("direction_cosines".into(), OwnedValue::F64(c.to_vec()));
        }
        let comment = match a.name {
            "xspace" => Some("X increases from patient left to right"),
            "yspace" => Some("Y increases from patient posterior to anterior"),
            "zspace" => Some("Z increases from patient inferior to superior"),
            _ => None,
        };
        if let Some(c) = comment {
            notes.insert("comments".into(), OwnedValue::text(c));
        }
        let at = w.dataset(dimensions, a.name, &nothing)?;
        put_all(w, at, &notes)?;
    }

    let order: Vec<&str> = axes.iter().map(|a| a.name).collect();
    let mut notes = standard(true);
    notes.insert("dimorder".into(), OwnedValue::text(order.join(",")));
    notes.extend(entries.image);
    notes.insert(
        "valid_range".into(),
        OwnedValue::F64(vec![valid.0, valid.1]),
    );
    let dims: Vec<u64> = axes.iter().map(|a| a.length as u64).collect();
    let voxels = voxels(image, axes, to, scale);
    let empty = vec![0; to.size()];
    let chunks = chunks(axes, to.size() as u64);
    let at = w.dataset(
        full,
        "image",
        &Dataset {
            element: element(to),
            dims: &dims,
            chunks: image.compress.then_some((&chunks, LEVEL)),
            fill: Some(&empty),
            data: Some(voxels.as_deref().unwrap_or(image.data)),
        },
    )?;
    put_all(w, at, &notes)?;
    for (name, fill, value) in [("image-min", 0.0f64, range.0), ("image-max", 1.0, range.1)] {
        let at = w.dataset(
            full,
            name,
            &Dataset {
                fill: Some(&fill.to_le_bytes()),
                data: Some(&value.to_le_bytes()),
                ..nothing
            },
        )?;
        put_all(w, at, &standard(true))?;
    }
    let int = Element::Int {
        size: 4,
        signed: true,
    };
    for (name, notes) in &entries.variables {
        let at = w.dataset(
            info,
            name,
            &Dataset {
                element: int,
                ..nothing
            },
        )?;
        put_all(w, at, notes)?;
    }
    Ok(())
}
