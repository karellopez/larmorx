// SPDX-License-Identifier: Apache-2.0
//! Slices of GE's Signa scanners, versions 4.x and 5.x (Genesis): ITK 5.4.5's `GE4ImageIO` and `GE5ImageIO` over their
//! base `IPLCommonImageIO`. Any of a volume's files names the volume: the others are the files beside it of the same
//! series, echo (or exam, for CT) and size, by their slice's place.

use std::path::{Path, PathBuf};

use super::{Component, Dictionary, Format, Header, Result, Samples, Value, failed};

/// What ITK takes from a file's header (`GEImageHeader`).
#[derive(Clone, Debug)]
struct Slice {
    file: PathBuf,
    offset: i64,
    size: [i16; 2],
    /// The voxels' width and height.
    step: [f32; 2],
    /// The slice's place, and its thickness with the gap.
    place: f32,
    thick: f32,
    series: i16,
    /// The echo's number, or the exam's for CT.
    key: i16,
    axes: [[f64; 3]; 3],
    patient: Vec<u8>,
    date: Vec<u8>,
    /// Version 5's corners (top left, top right, bottom right) and normal, right, anterior, superior.
    corners: Option<[[f32; 3]; 4]>,
}

/// The planes' axes: right, superior, posterior for a coronal slice (or any other), and so on.
const CORONAL: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]];
const SAGITTAL: [[f64; 3]; 3] = [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
const AXIAL: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn wrong<T>(path: &Path, format: Format, reason: impl std::fmt::Display) -> Result<T> {
    failed(
        format,
        format!(
            "could not open file {} for reading.\nReason: {reason}",
            path.display()
        ),
    )
}

fn part<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at + N)
        .map(|v| v.try_into().expect("as many bytes"))
}

fn short(b: &[u8], at: usize) -> Option<i16> {
    part(b, at).map(i16::from_be_bytes)
}

fn int(b: &[u8], at: usize) -> Option<i32> {
    part(b, at).map(i32::from_be_bytes)
}

fn float(b: &[u8], at: usize) -> Option<f32> {
    part(b, at).map(f32::from_be_bytes)
}

/// A C string in a field of `size` bytes.
fn text(b: &[u8], at: usize, size: usize) -> Option<&[u8]> {
    let b = b.get(at..at + size)?;
    Some(&b[..b.iter().position(|c| *c == 0).unwrap_or(size)])
}

/// `std::stoi`; nothing where it throws.
pub(super) fn number(b: &[u8]) -> Option<i32> {
    let b = b.trim_ascii_start();
    let (sign, digits) = match b.first()? {
        b'-' => (-1, &b[1..]),
        b'+' => (1, &b[1..]),
        _ => (1, b),
    };
    let n = digits.iter().take_while(|c| c.is_ascii_digit()).count();
    let v = (n > 0).then(|| {
        digits[..n]
            .iter()
            .fold(0i64, |v, c| (v * 10 + i64::from(c - b'0')).min(1 << 40))
    })?;
    i32::try_from(sign * v).ok()
}

// ---------------------------------------------------------------------------------------------------------------------
// Version 4

/// Where the headers of the study, the series and the image start, in bytes.
const STUDY: usize = 3072;
const SERIES: usize = 4096;
const IMAGE: usize = 5120;

pub(super) fn is_version4(b: &[u8]) -> bool {
    plane(b).is_some_and(|p| {
        let has = |word: &[u8]| p.windows(word.len()).any(|w| w == word);
        has(b"CORONAL") || has(b"SAGITTAL") || has(b"AXIAL") || has(b"OBLIQUE")
    })
}

/// The name of the plane.
fn plane(b: &[u8]) -> Option<&[u8]> {
    text(b, SERIES + 278, 16)
}

/// `GE4ImageIO::MvtSunf`: a number of Data General's computers (base 16) as one of IEEE's.
fn data_general(b: &[u8], at: usize) -> Option<f32> {
    let v = u32::from_be_bytes(part(b, at)?);
    let mut exponent = 4 * ((v >> 24 & 0x7f) as i32 - 64);
    let mut mantissa = (v & 0x00ff_ffff) << 8;
    while mantissa != 0 && mantissa & 0x8000_0000 == 0 {
        exponent -= 1;
        mantissa <<= 1;
    }
    let exponent = (exponent + 126).clamp(0, 255) as u32;
    mantissa <<= 1;
    Some(f32::from_bits(
        v & 0x8000_0000 | exponent << 23 | mantissa >> 9,
    ))
}

/// `GE4ImageIO::ReadHeader`.
fn version4(path: &Path, b: &[u8]) -> Option<Slice> {
    if !is_version4(b) {
        return None;
    }
    let name = plane(b)?;
    let has = |word: &[u8]| name.windows(word.len()).any(|w| w == word);
    let axes = if has(b"CORONAL") {
        CORONAL
    } else if has(b"SAGITTAL") {
        SAGITTAL
    } else if has(b"AXIAL") {
        AXIAL
    } else {
        CORONAL
    };
    let field = |at: usize| data_general(b, IMAGE + 2 * at);
    // The numbers ITK reads and drops must be numbers too.
    number(text(b, IMAGE + 88, 3)?)?;
    let echoes = text(b, IMAGE + 600, 3)?;
    if !echoes.is_empty() {
        number(echoes)?;
    }
    let size = [short(b, IMAGE + 274)?, short(b, IMAGE + 276)?];
    Some(Slice {
        file: path.to_owned(),
        offset: b.len() as i64 - i64::from(size[0]) * i64::from(size[1]) * 2,
        size,
        step: [field(139)?; 2],
        place: field(73)?,
        thick: field(77)? + field(79)?,
        series: number(text(b, SERIES + 62, 3)?)? as i16,
        key: short(b, IMAGE + 198)?,
        axes,
        patient: text(b, STUDY + 140, 12)?.to_vec(),
        date: text(b, STUDY + 78, 10)?.to_vec(),
        corners: None,
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Version 5

/// `GE5ImageIO::CheckGE5xImages`.
pub(super) fn is_version5(b: &[u8], length: u64) -> bool {
    length >= 5000 && (b.starts_with(b"IMGF") || text(b, 7, 13) == Some(b"SIGNA"))
}

/// `GE5ImageIO::ReadHeader`.
fn version5(path: &Path, b: &[u8]) -> Option<Slice> {
    if !is_version5(b, b.len() as u64) {
        return None;
    }
    let own = b.starts_with(b"IMGF");
    let old = short(b, 52)? == 2;
    // The headers of the exam, the series and the image.
    let bounds = match (own, old) {
        (false, _) => [(114, 1024), (1138, 1020), (2158, 1022)],
        (true, true) => [(240, 1040), (1280, 1028), (2308, 1044)],
        (true, false) => {
            let at = |k: usize| {
                Some((
                    usize::try_from(int(b, k)?).ok()?,
                    usize::try_from(int(b, k + 4)?).ok()?,
                ))
            };
            [at(132)?, at(140)?, at(148)?]
        }
    };
    let part = |k: usize| b.get(bounds[k].0..bounds[k].0.checked_add(bounds[k].1)?);
    let (exam, series, image) = (part(0)?, part(1)?, part(2)?);
    let or = |new: usize, first: usize| if old { first } else { new };

    let ct = exam.get(or(305, 309)..)?.starts_with(b"CT");
    let patient = exam.get(or(84, 88)..or(84, 88) + 13)?;
    let patient: Vec<u8> = patient.iter().copied().filter(|c| *c != b'-').collect();
    let end = patient
        .iter()
        .position(|c| *c == 0)
        .unwrap_or(patient.len());
    let three = |at: usize| {
        Some([
            float(image, at)?,
            float(image, at + 4)?,
            float(image, at + 8)?,
        ])
    };
    let size = [short(image, or(30, 32))?, short(image, or(32, 34))?];
    let normal = [
        float(image, or(142, 146))?,
        float(image, or(146, 152))?,
        float(image, or(150, 156))?,
    ];
    Some(Slice {
        file: path.to_owned(),
        offset: if own {
            i64::from(int(b, 4)?)
        } else {
            b.len() as i64 - i64::from(size[0]) * i64::from(size[1]) * 2
        },
        size,
        step: [float(image, or(50, 52))?, float(image, or(54, 56))?],
        place: float(image, or(126, 132))?,
        thick: float(image, or(26, 28))?,
        series: short(series, 10)?,
        key: if ct {
            short(exam, 8)?
        } else {
            short(image, or(212, 218))?
        },
        axes: match short(image, or(114, 116))? {
            2 => AXIAL,
            4 => SAGITTAL,
            _ => CORONAL,
        },
        patient: patient[..end].to_vec(),
        date: moment(int(series, 12)?).into_bytes(),
        corners: Some([
            three(or(154, 160))?,
            three(or(166, 172))?,
            three(or(178, 184))?,
            normal,
        ]),
    })
}

/// `ctime` of a moment, at Greenwich (ITK: in the machine's own time zone).
fn moment(seconds: i32) -> String {
    let (days, rest) = (
        i64::from(seconds).div_euclid(86400),
        i64::from(seconds).rem_euclid(86400),
    );
    // From the days since 1970 to the date (Howard Hinnant's `civil_from_days`).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, (mp + 2) % 12);
    let year = yoe + era * 400 + i64::from(month < 2);
    let week = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
    let months = "JanFebMarAprMayJunJulAugSepOctNovDec";
    let month = &months[3 * month as usize..][..3];
    let (h, m, s) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!("{week} {month} {day:>2} {h:02}:{m:02}:{s:02} {year}")
}

// ---------------------------------------------------------------------------------------------------------------------
// The volume

fn slice(path: &Path, format: Format) -> Option<Slice> {
    let b = std::fs::read(path).ok()?;
    if format == Format::Ge4 {
        version4(path, &b)
    } else {
        version5(path, &b)
    }
}

/// `itk::Math::AlmostEquals`: within four of the numbers there are, or a tenth of their precision.
fn alike(a: f32, b: f32) -> bool {
    let place = |v: f32| {
        let v = v.to_bits() as i32;
        i64::from(if v < 0 { i32::MIN.wrapping_sub(v) } else { v })
    };
    (a - b).abs() <= 0.1 * f32::EPSILON
        || a.is_sign_negative() == b.is_sign_negative() && (place(a) - place(b)).abs() <= 4
}

/// `IPLCommonImageIO::ReadImageInformation` and `GE5ImageIO::ModifyImageInformation`: the volume's header and its files
/// in their order.
fn volume(path: &Path, format: Format) -> Result<(Header, Vec<Slice>)> {
    let Ok(path) = std::path::absolute(path) else {
        return wrong(path, format, "its folder is not known");
    };
    let Some(first) = slice(&path, format) else {
        return wrong(&path, format, "its header is not whole");
    };
    let mut all = vec![first.clone()];
    let Some(Ok(folder)) = path.parent().map(std::fs::read_dir) else {
        return wrong(&path, format, "its folder cannot be read");
    };
    for entry in folder.flatten() {
        let file = entry.path();
        if file == path || !file.is_file() {
            continue;
        }
        let Some(s) = slice(&file, format) else {
            continue;
        };
        let same = s.key == first.key
            && s.series == first.series
            && s.size == first.size
            && alike(s.step[0], first.step[0])
            && alike(s.step[1], first.step[1]);
        if same {
            all.push(s);
        }
    }
    all.sort_by(|a, b| {
        a.place
            .total_cmp(&b.place)
            .then_with(|| a.file.cmp(&b.file))
    });

    let size = first.size.map(|n| usize::try_from(n).unwrap_or(0));
    if size.contains(&0) {
        return wrong(&path, format, "an image without voxels");
    }
    let mut h = Header::new(format, Component::I16, vec![size[0], size[1], all.len()]);
    h.spacing = vec![
        f64::from(first.step[0]),
        f64::from(first.step[1]),
        f64::from(first.thick),
    ];
    h.direction = first.axes.iter().map(|a| a.to_vec()).collect();
    if let Some(corners) = first.corners {
        let [left, right, below, normal] = corners;
        let unit = |v: [f64; 3]| {
            let square = v.iter().fold(0.0, |s, x| s + x * x);
            if square == 0.0 {
                return v;
            }
            let scale = 1.0 / square.sqrt();
            v.map(|x| scale * x)
        };
        // From right, anterior, superior to left, posterior, superior.
        let turned = |a: [f32; 3], b: [f32; 3]| {
            [
                -f64::from(a[0] - b[0]),
                -f64::from(a[1] - b[1]),
                f64::from(a[2] - b[2]),
            ]
        };
        let (x, y) = (unit(turned(right, left)), unit(turned(below, right)));
        let mut z = unit([
            -f64::from(normal[0]),
            -f64::from(normal[1]),
            f64::from(normal[2]),
        ]);
        let across = [
            x[1] * y[2] - x[2] * y[1],
            x[2] * y[0] - x[0] * y[2],
            x[0] * y[1] - x[1] * y[0],
        ];
        if across.iter().zip(&z).fold(0.0, |s, (a, b)| s + a * b) < 0.0 {
            z = across;
            all.reverse();
        }
        h.direction = vec![x.to_vec(), y.to_vec(), z.to_vec()];
        let corner = |s: &Slice| s.corners.map_or([0.0; 3], |c| c[0]);
        let mut from = left;
        if all.len() > 1 {
            let (a, b) = (corner(&all[0]), corner(&all[1]));
            from = a;
            let square = |k: usize| (a[k] - b[k]) * (a[k] - b[k]);
            h.spacing[2] = f64::from((square(0) + square(1) + square(2)).sqrt());
        }
        h.origin = vec![-f64::from(from[0]), -f64::from(from[1]), f64::from(from[2])];
    }
    let mut d = Dictionary::new();
    d.text("ITK_InputFilterName", format.class());
    d.text("ITK_OnDiskStorageTypeName", "SHORT");
    d.set("ITK_OnDiskBitPerPixel", Value::Short(16));
    d.text("ITK_PatientID", first.patient);
    d.text("ITK_ExperimentDate", first.date);
    h.dictionary = d;
    Ok((h, all))
}

pub(super) fn read_header(path: &Path, format: Format) -> Result<Header> {
    Ok(volume(path, format)?.0)
}

pub(super) fn read(path: &Path, format: Format) -> Result<(Header, Samples)> {
    let (h, all) = volume(path, format)?;
    let mut out = vec![0i16; h.values()];
    for (s, to) in all.iter().zip(out.chunks_exact_mut(h.size[0] * h.size[1])) {
        let data = std::fs::read(&s.file).ok().and_then(|b| {
            let at = usize::try_from(s.offset).ok()?;
            b.get(at..at.checked_add(2 * to.len())?).map(<[u8]>::to_vec)
        });
        let Some(data) = data else {
            return wrong(&s.file, format, "its voxels are not all there");
        };
        for (v, b) in to.iter_mut().zip(data.as_chunks::<2>().0.iter()) {
            *v = i16::from_be_bytes([b[0], b[1]]);
        }
    }
    Ok((h, Samples::I16(out)))
}
