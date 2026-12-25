// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Where a DICOM image lies and what its values mean: spacing, position, directions, slope and
//! intercept, by the storage class of the file (`gdcm::ImageHelper`).
//!
//! Translated, modified, from GDCM 3.0 as ITK 5.4.5 bundles it (`gdcmImageHelper`,
//! `gdcmDirectionCosines`, `gdcmAttribute`, `gdcmElement`; Copyright (c) 2006-2016 Mathieu
//! Malaterre, 1993-2005 CREATIS), with the settings ITK gives it: the slope and intercept always
//! count, and a secondary capture may hold a plane.

use super::super::stream::IStream;
use super::element::{DataSet, Element, Item};
use super::file::File;
use super::storage::Storage;
use super::stream::{Fault, Parsed};
use super::vr::{Tag, Vr, entry};

const SHARED: Tag = Tag(0x5200, 0x9229);
const PER_FRAME: Tag = Tag(0x5200, 0x9230);
const SPACING: Tag = Tag(0x0028, 0x0030);
const POSITION: Tag = Tag(0x0020, 0x0032);
const ORIENTATION: Tag = Tag(0x0020, 0x0037);
const INTERCEPT: Tag = Tag(0x0028, 0x1052);
const SLOPE: Tag = Tag(0x0028, 0x1053);
const BETWEEN_SLICES: Tag = Tag(0x0018, 0x0088);

const AXES: [f64; 6] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// `EncodingImplementation<VR::VRASCII>::Read` of numbers: a character between two of them is
/// passed over whatever it is; a number that is missing keeps its value.
pub(super) fn decimals(text: &[u8], out: &mut [f64]) {
    let mut s = IStream::new(text);
    for (i, v) in out.iter_mut().enumerate() {
        if i > 0 && s.next_character().is_none() {
            return;
        }
        match s.next_f64() {
            Some(x) => *v = x,
            None => return,
        }
    }
}

/// `Attribute<...>::SetFromDataElement` of decimal strings.
fn decimals_of(de: Option<&Element<'_>>, out: &mut [f64]) {
    if let Some(b) = de.and_then(Element::bytes) {
        decimals(b, out);
    }
}

/// The first 16-bit number of an element, or `default`.
pub(super) fn short(data: &DataSet<'_>, tag: Tag, default: u16) -> u16 {
    match data.get(tag).and_then(Element::bytes) {
        Some([a, b, ..]) => u16::from_le_bytes([*a, *b]),
        Some([a]) => default & 0xff00 | u16::from(*a),
        _ => default,
    }
}

/// `VR::Compatible`: an element that does not say what it is may be anything.
fn compatible(wanted: Vr, found: Vr) -> bool {
    matches!(found, Vr::INVALID | Vr::UN) || wanted.any(found)
}

/// `ImageHelper::GetDimensionsValue`: columns, rows and frames.
pub(super) fn dimensions(data: &DataSet<'_>) -> [u32; 3] {
    let mut frames = 0;
    if let Some(b) = data.get(Tag(0x0028, 0x0008)).and_then(Element::bytes)
        && !b.is_empty()
    {
        frames = IStream::new(b).read_int(i32::MIN.into(), i32::MAX.into());
    }
    let mut dims = [
        u32::from(short(data, Tag(0x0028, 0x0011), 0)),
        u32::from(short(data, Tag(0x0028, 0x0010), 0)),
        frames.max(1) as u32,
    ];
    let known = data.get(Tag(0x0028, 0x0005));
    if known.is_some_and(|d| compatible(Vr::US, d.vr)) && short(data, Tag(0x0028, 0x0005), 0) == 3 {
        dims[2] = short(data, Tag(0x0028, 0x0012), 0).into();
    }
    dims
}

/// The first item of a sequence. A sequence without one ends GDCM's reading where it does not
/// look (`must`).
fn first_item<'b, 'a>(
    data: &'b DataSet<'a>,
    tag: Tag,
    must: bool,
) -> Parsed<Option<std::borrow::Cow<'b, Item<'a>>>> {
    use std::borrow::Cow;
    let Some(de) = data.get(tag) else {
        return Ok(None);
    };
    let item = match de.sequence() {
        Some(Cow::Borrowed(q)) => q.items.first().map(Cow::Borrowed),
        Some(Cow::Owned(mut q)) if !q.items.is_empty() => Some(Cow::Owned(q.items.swap_remove(0))),
        _ => None,
    };
    if item.is_none() && must {
        return Err(Fault::Other);
    }
    Ok(item)
}

/// An element two sequences deep: `outer`'s first item holds `inner`, whose first item holds it.
fn deep<'a>(data: &DataSet<'a>, outer: Tag, inner: Tag, must: bool) -> Parsed<Option<DataSet<'a>>> {
    let Some(item) = first_item(data, outer, false)? else {
        return Ok(None);
    };
    let found = first_item(&item.nested, inner, must)?;
    Ok(found.map(|i| i.into_owned().nested))
}

/// Whether a file of this class holds its geometry in functional groups.
fn has_groups(storage: Option<Storage>) -> bool {
    use Storage::*;
    matches!(
        storage,
        Some(
            EnhancedCTImageStorage
                | EnhancedMRImageStorage
                | EnhancedMRColorImageStorage
                | EnhancedPETImageStorage
                | MultiframeSingleBitSecondaryCaptureImageStorage
                | MultiframeGrayscaleByteSecondaryCaptureImageStorage
                | MultiframeGrayscaleWordSecondaryCaptureImageStorage
                | MultiframeTrueColorSecondaryCaptureImageStorage
                | XRay3DAngiographicImageStorage
                | XRay3DCraniofacialImageStorage
                | SegmentationStorage
                | IVOCTForProcessing
                | IVOCTForPresentation
                | BreastTomosynthesisImageStorage
                | BreastProjectionXRayImageStorageForPresentation
                | BreastProjectionXRayImageStorageForProcessing
                | LegacyConvertedEnhancedMRImageStorage
                | LegacyConvertedEnhancedCTImageStorage
                | LegacyConvertedEnhancedPETImageStorage
        )
    )
}

/// `ImageHelper::GetOriginValue`.
pub(super) fn origin(file: &File<'_>, storage: Option<Storage>) -> Parsed<[f64; 3]> {
    let data = &file.data;
    let mut at = [0.0; 3];
    if has_groups(storage) || storage == Some(Storage::OphthalmicTomographyImageStorage) {
        for group in [SHARED, PER_FRAME] {
            if let Some(plane) = deep(data, group, Tag(0x0020, 0x9113), false)?
                && let Some(de) = plane.get(POSITION)
            {
                decimals_of(Some(de), &mut at);
                return Ok(at);
            }
        }
        return Ok(at);
    }
    if storage == Some(Storage::NuclearMedicineImageStorage) {
        if let Some(item) = first_item(data, Tag(0x0054, 0x0022), false)? {
            decimals_of(item.nested.get(POSITION), &mut at);
        }
        return Ok(at);
    }
    decimals_of(data.get(POSITION), &mut at);
    Ok(at)
}

/// `DirectionCosines::IsValid`.
fn are_cosines(c: &[f64; 6]) -> bool {
    let dot = |a: &[f64], b: &[f64]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    (dot(c, c) - 1.0).abs() < 1e-3
        && (dot(&c[3..], &c[3..]) - 1.0).abs() < 1e-3
        && dot(c, &c[3..]).abs() < 1e-3
}

/// `DirectionCosines::Normalize`.
fn normalized(v: [f64; 3]) -> [f64; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length == 0.0 {
        return v;
    }
    v.map(|x| x / length)
}

/// `ImageHelper::GetDirectionCosinesFromDataSet`: `None` where there are none, or none that make a
/// right angle.
fn plain_cosines(data: &DataSet<'_>) -> Option<[f64; 6]> {
    let de = data.get(ORIENTATION)?;
    let mut c = AXES;
    decimals_of(Some(de), &mut c);
    if are_cosines(&c) {
        return Some(c);
    }
    let x = normalized([c[0], c[1], c[2]]);
    let y = normalized([c[3], c[4], c[5]]);
    let c = [x[0], x[1], x[2], y[0], y[1], y[2]];
    are_cosines(&c).then_some(c)
}

/// The cosines of the functional groups.
fn grouped_cosines(data: &DataSet<'_>) -> Parsed<Option<[f64; 6]>> {
    for group in [SHARED, PER_FRAME] {
        if let Some(plane) = deep(data, group, Tag(0x0020, 0x9116), false)?
            && let Some(de) = plane.get(ORIENTATION)
        {
            let mut c = [0.0; 6];
            decimals_of(Some(de), &mut c);
            return Ok(Some(c));
        }
    }
    Ok(None)
}

/// `ImageHelper::GetDirectionCosinesValue`.
pub(super) fn cosines(file: &File<'_>, storage: Option<Storage>) -> Parsed<[f64; 6]> {
    let data = &file.data;
    if has_groups(storage)
        && let Some(c) = grouped_cosines(data)?
    {
        return Ok(c);
    }
    if storage == Some(Storage::NuclearMedicineImageStorage)
        && let Some(item) = first_item(data, Tag(0x0054, 0x0022), false)?
    {
        return Ok(plain_cosines(&item.nested).unwrap_or(AXES));
    }
    Ok(plain_cosines(data).unwrap_or(AXES))
}

/// `ComputeZSpacingFromIPP`: the distance between the frames along their normal, 1 where they lie
/// in one place, `None` where it is not the same between all of them.
fn frame_distance(data: &DataSet<'_>) -> Parsed<Option<f64>> {
    let c = match grouped_cosines(data)? {
        Some(c) => c,
        None => plain_cosines(data).unwrap_or(AXES),
    };
    let Some(frames) = data.get(PER_FRAME).and_then(Element::sequence) else {
        return Ok(None);
    };
    if frames.items.len() <= 1 {
        let measures = deep(data, SHARED, Tag(0x0028, 0x9110), true)?;
        let Some(de) = measures.as_ref().and_then(|m| m.get(BETWEEN_SLICES)) else {
            return Ok(Some(1.0));
        };
        let mut z = [0.0];
        decimals_of(Some(de), &mut z);
        return Ok(Some(z[0]));
    }
    let normal = normalized([
        c[1] * c[5] - c[2] * c[4],
        c[2] * c[3] - c[0] * c[5],
        c[0] * c[4] - c[1] * c[3],
    ]);
    let mut distances = Vec::with_capacity(frames.items.len());
    for frame in &frames.items {
        let Some(plane) = first_item(&frame.nested, Tag(0x0020, 0x9113), true)? else {
            return Ok(None);
        };
        let Some(de) = plane.nested.get(POSITION) else {
            return Ok(None);
        };
        let mut p = [0.0; 3];
        decimals_of(Some(de), &mut p);
        distances.push((0..3).fold(0.0, |d, i| d + normal[i] * p[i]));
    }
    let steps = || distances.windows(2).map(|w| w[1] - w[0]);
    let mean = steps().fold(0.0, |a, b| a + b) / (distances.len() - 1) as f64;
    if mean == 0.0 {
        return Ok(Some(1.0));
    }
    Ok(steps().all(|d| (d - mean).abs() <= 1e-3).then_some(mean))
}

/// `ImageHelper::GetSpacingValue`.
pub(super) fn spacing(file: &File<'_>, storage: Option<Storage>) -> Parsed<[f64; 3]> {
    let data = &file.data;
    if has_groups(storage) || storage == Some(Storage::OphthalmicTomographyImageStorage) {
        // A group whose frames are not evenly spaced leaves its two numbers behind.
        let mut found = Vec::new();
        for group in [SHARED, PER_FRAME] {
            let Some(measures) = deep(data, group, Tag(0x0028, 0x9110), true)? else {
                continue;
            };
            let Some(de) = measures.get(SPACING) else {
                continue;
            };
            let mut v = [0.0; 2];
            decimals_of(Some(de), &mut v);
            found.extend([v[1], v[0]]);
            if let Some(z) = frame_distance(data)? {
                found.push(z);
                return Ok([found[0], found[1], found[2]]);
            }
        }
        return Ok([1.0; 3]);
    }
    if matches!(
        storage,
        Some(Storage::UltrasoundMultiFrameImageStorage | Storage::UltrasoundImageStorage)
    ) {
        let region = match data.get(Tag(0x0018, 0x6011)).map(Element::sequence) {
            Some(Some(_)) => first_item(data, Tag(0x0018, 0x6011), true)?,
            _ => None,
        };
        let delta = |tag: Tag| -> f64 {
            let de = region.as_ref().and_then(|r| r.nested.get(tag));
            let bytes = de.and_then(Element::bytes).and_then(|b| b.first_chunk());
            bytes.map_or(0.0, |b| f64::from_le_bytes(*b))
        };
        return Ok(match region {
            Some(_) => [delta(Tag(0x0018, 0x602c)), delta(Tag(0x0018, 0x602e)), 1.0],
            None => [1.0; 3],
        });
    }
    let tag = if storage == Some(Storage::SecondaryCaptureImageStorage) {
        [SPACING, Tag(0x0018, 0x2010)]
            .into_iter()
            .find(|t| data.get(*t).is_some())
    } else {
        plane_tag(storage)
    };
    let mut out = [1.0; 3];
    if let Some(b) = tag.and_then(|t| data.filled(t)?.bytes()) {
        let or_one = |v: f64| if v == 0.0 { 1.0 } else { v };
        if b.contains(&b'\\') {
            let mut v = [0.0; 2];
            decimals(b, &mut v);
            out = [or_one(v[1]), or_one(v[0]), 1.0];
        } else {
            let mut v = [0.0];
            decimals(b, &mut v);
            out = [or_one(v[0]), or_one(v[0]), 1.0];
        }
    }
    let dims = dimensions(data);
    let between = depth_tag(storage).and_then(|t| data.get(t));
    if let Some(de) = between {
        let bytes = de.bytes().unwrap_or_default();
        if bytes.is_empty() {
            out[2] = 1.0;
        } else if entry(de.tag).values == 1 {
            let mut v = [0.0];
            decimals(bytes, &mut v);
            out[2] = v[0];
        } else {
            // The planes of a dose.
            let mut v = [0.0; 2];
            decimals(bytes, &mut v);
            out[2] = v[1] - v[0];
        }
    } else if let Some(de) = data.get(Tag(0x0028, 0x0009)) {
        // What makes the frames differ: a time counts as the distance between them.
        let pointed = de.bytes().and_then(|b| b.first_chunk()).map(|b: &[u8; 4]| {
            Tag(
                u16::from_le_bytes([b[0], b[1]]),
                u16::from_le_bytes([b[2], b[3]]),
            )
        });
        let time = Tag(0x0018, 0x1063);
        if pointed == Some(time)
            && let Some(de) = data.get(time)
        {
            let mut v = [0.0];
            decimals_of(Some(de), &mut v);
            out[2] = match (dims[2] > 1, v[0] != 0.0) {
                (true, _) => v[0],
                (false, true) => 0.0,
                (false, false) => 1.0,
            };
        }
    }
    Ok(out)
}

/// `GetSpacingTagFromMediaStorage`: where a class keeps the distance between pixels.
fn plane_tag(storage: Option<Storage>) -> Option<Tag> {
    use Storage::*;
    match storage? {
        EnhancedUSVolumeStorage
        | CTImageStorage
        | MRImageStorage
        | RTDoseStorage
        | NuclearMedicineImageStorage
        | PETImageStorage
        | GeneralElectricMagneticResonanceImageStorage
        | PhilipsPrivateMRSyntheticImageStorage
        | VLPhotographicImageStorage
        | VLMicroscopicImageStorage => Some(SPACING),
        ComputedRadiographyImageStorage
        | DigitalXRayImageStorageForPresentation
        | DigitalXRayImageStorageForProcessing
        | DigitalMammographyImageStorageForPresentation
        | DigitalMammographyImageStorageForProcessing
        | DigitalIntraoralXrayImageStorageForPresentation
        | DigitalIntraoralXRayImageStorageForProcessing
        | XRayAngiographicImageStorage
        | XRayRadiofluoroscopingImageStorage
        | XRayAngiographicBiPlaneImageStorageRetired
        | FujiPrivateMammoCRImageStorage => Some(Tag(0x0018, 0x1164)),
        RTImageStorage => Some(Tag(0x3002, 0x0011)),
        HardcopyGrayscaleImageStorage | HardcopyColorImageStorage => Some(Tag(0x0018, 0x2010)),
        UltrasoundImageStorageRetired | UltrasoundMultiFrameImageStorageRetired => {
            Some(Tag(0x0028, 0x0034))
        }
        _ => None,
    }
}

/// `GetZSpacingTagFromMediaStorage`: where a class keeps the distance between slices.
fn depth_tag(storage: Option<Storage>) -> Option<Tag> {
    use Storage::*;
    match storage? {
        EnhancedUSVolumeStorage
        | MRImageStorage
        | NuclearMedicineImageStorage
        | GeneralElectricMagneticResonanceImageStorage
        | PETImageStorage
        | CTImageStorage
        | RTImageStorage
        | ComputedRadiographyImageStorage
        | DigitalXRayImageStorageForPresentation
        | DigitalXRayImageStorageForProcessing
        | DigitalMammographyImageStorageForPresentation
        | DigitalMammographyImageStorageForProcessing
        | DigitalIntraoralXrayImageStorageForPresentation
        | DigitalIntraoralXRayImageStorageForProcessing
        | XRayAngiographicImageStorage
        | XRayRadiofluoroscopingImageStorage
        | XRayAngiographicBiPlaneImageStorageRetired
        | UltrasoundImageStorageRetired
        | UltrasoundMultiFrameImageStorageRetired
        | SecondaryCaptureImageStorage => Some(BETWEEN_SLICES),
        RTDoseStorage => Some(Tag(0x3004, 0x000c)),
        _ => None,
    }
}

/// `GetRescaleInterceptSlopeValueFromDataSet`: into `out`, and whether either is there.
fn plain_rescale(data: &DataSet<'_>, out: &mut [f64; 2]) -> bool {
    if data.filled(INTERCEPT).is_some() {
        let mut v = [0.0];
        decimals_of(data.get(INTERCEPT), &mut v);
        out[0] = v[0];
    }
    if data.filled(SLOPE).is_some() {
        let mut v = [0.0];
        decimals_of(data.get(SLOPE), &mut v);
        out[1] = if v[0] == 0.0 { 1.0 } else { v[0] };
    }
    data.get(INTERCEPT).is_some() || data.get(SLOPE).is_some()
}

/// `ImageHelper::GetRescaleInterceptSlopeValue`: intercept and slope.
pub(super) fn rescale(file: &File<'_>, storage: Option<Storage>) -> Parsed<[f64; 2]> {
    let data = &file.data;
    let grouped = has_groups(storage)
        && !matches!(
            storage,
            Some(
                Storage::EnhancedMRColorImageStorage
                    | Storage::MultiframeSingleBitSecondaryCaptureImageStorage
                    | Storage::MultiframeGrayscaleByteSecondaryCaptureImageStorage
                    | Storage::MultiframeGrayscaleWordSecondaryCaptureImageStorage
                    | Storage::MultiframeTrueColorSecondaryCaptureImageStorage
                    | Storage::IVOCTForProcessing
                    | Storage::IVOCTForPresentation
            )
        );
    if grouped {
        // A group with an intercept and no slope leaves the intercept behind.
        let mut found = Vec::new();
        for group in [SHARED, PER_FRAME] {
            let Some(change) = deep(data, group, Tag(0x0028, 0x9145), true)? else {
                continue;
            };
            for tag in [INTERCEPT, SLOPE] {
                let Some(de) = change.get(tag) else { break };
                let mut v = [0.0];
                decimals_of(Some(de), &mut v);
                found.push(v[0]);
                if tag == SLOPE {
                    return Ok([found[0], found[1]]);
                }
            }
        }
        if storage == Some(Storage::XRay3DAngiographicImageStorage)
            && let Some(item) = first_item(data, Tag(0x0018, 0x9530), false)?
            && let (Some(i), Some(s)) = (item.nested.get(INTERCEPT), item.nested.get(SLOPE))
        {
            for de in [i, s] {
                let mut v = [0.0];
                decimals_of(Some(de), &mut v);
                found.push(v[0]);
            }
            return Ok([found[0], found[1]]);
        }
    }
    let mut out = [0.0, 1.0];
    plain_rescale(data, &mut out);
    Ok(out)
}

/// The geometry of an ACR-NEMA image (`ImageReader::ReadACRNEMAImage`): its spacing stays in the
/// order of the file, rows first.
pub(super) fn acr_nema(data: &DataSet<'_>) -> ([f64; 3], [f64; 3], [f64; 6]) {
    let mut spacing = [1.0; 3];
    let mut origin = [0.0; 3];
    let mut cosines = AXES;
    decimals_of(data.get(SPACING), &mut spacing[..2]);
    decimals_of(data.get(Tag(0x0020, 0x0030)), &mut origin);
    decimals_of(data.get(Tag(0x0020, 0x0035)), &mut cosines);
    (spacing, origin, cosines)
}
