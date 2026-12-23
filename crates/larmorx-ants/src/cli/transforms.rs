// SPDX-License-Identifier: Apache-2.0
//! What the command lines of `antsRegistration` and `antsApplyTransforms` share (ANTs v2.6.5):
//! the parser's conversions and ITK's exceptions as the programs print them, `ReadImage`, and
//! the transforms of an option such as `-t` or `-r`
//! (`GetCompositeTransformFromParserOption`, `Examples/itkantsRegistrationHelper.h`): files
//! ([`load_transform`], `itk::ants::ReadTransform`), the identity, inverses, and transforms
//! derived from two images; in 2, 3 and 4 dimensions, in double or float.

use std::path::Path;

use larmorx_core::Precision;
use larmorx_core::defects::{Notices, UpstreamDefects};
use larmorx_io::itk_transform::{
    ItkTransformParts, Parameters, transform_from_parts, transform_to_parts,
};
use larmorx_registration::initializer::{Feature, initialize};
use larmorx_registration::transform::{BSplineXfm, Kind, LinearXfm, Xfm};
use larmorx_registration::{Image, ItkException, Space};

use super::cstd::{
    parser_convert_bool, parser_convert_f32, parser_convert_f64, parser_convert_i32,
    parser_convert_u16, parser_convert_u32, parser_convert_vector_f32, parser_convert_vector_f64,
    parser_convert_vector_u32,
};
use super::parser::{OptionValue, Parsed};
use crate::image::{AntsImage, ImageStore, ReadError, read_with};
use crate::registration::helper::{Compute, Log};

/// What ends a run early: the exit status (the messages are already printed).
pub(super) type Exit = u8;

/// An ITK exception `main` catches: printed as "Exception Object caught: ...", exit 1.
pub(super) fn caught(log: &mut Log<'_>, e: &ItkException) -> Exit {
    log.cerr(&format!("Exception Object caught: \n{}\n", e.print()));
    1
}

/// The exception `CommandLineParser::Convert<T>` throws for `text` (`antsCommandLineParser.h:133`).
pub(crate) fn convert_exception(text: &str, code: &str, human: &str) -> ItkException {
    ItkException::new(
        "Utilities/antsCommandLineParser.h",
        133,
        "CommandLineParser",
        format!(
            "ERROR: Parse error occured during command line argument processing\nERROR: Unable to convert '{}' to type '{code}' as {human}\n",
            text.trim_end_matches([' ', '\n', '\r', '\t'])
        ),
    )
}

/// The parser's conversions, which throw where ANTs' do.
pub(crate) struct Conv;

impl Conv {
    pub(crate) fn bool(s: &str) -> Result<bool, ItkException> {
        parser_convert_bool(s).ok_or_else(|| convert_exception(s, "b", "Unmapped Type"))
    }
    pub(crate) fn u32(s: &str) -> Result<u32, ItkException> {
        parser_convert_u32(s).ok_or_else(|| convert_exception(s, "j", "unsigned int"))
    }
    pub(crate) fn u16(s: &str) -> Result<u16, ItkException> {
        parser_convert_u16(s).ok_or_else(|| convert_exception(s, "t", "unsigned int"))
    }
    pub(crate) fn i32(s: &str) -> Result<i32, ItkException> {
        parser_convert_i32(s).ok_or_else(|| convert_exception(s, "i", "signed int"))
    }
    pub(crate) fn f32(s: &str) -> Result<f32, ItkException> {
        parser_convert_f32(s).ok_or_else(|| convert_exception(s, "f", "float"))
    }
    pub(crate) fn f64(s: &str) -> Result<f64, ItkException> {
        parser_convert_f64(s).ok_or_else(|| convert_exception(s, "d", "double"))
    }
    /// `Convert<RealType>`.
    pub(crate) fn real<R: Compute>(s: &str) -> Result<R, ItkException> {
        match R::PRECISION {
            Precision::Double => Ok(R::r(Self::f64(s)?)),
            Precision::Float => Ok(R::r(f64::from(Self::f32(s)?))),
        }
    }
    /// `ConvertVector<unsigned int>`: the first piece that throws names itself.
    pub(crate) fn vec_u32(s: &str) -> Result<Vec<u32>, ItkException> {
        match parser_convert_vector_u32(s) {
            Some(v) => Ok(v),
            None => Err(convert_exception(
                &first_bad(s, |p| parser_convert_u32(p).is_some()),
                "j",
                "unsigned int",
            )),
        }
    }
    pub(crate) fn vec_f32(s: &str) -> Result<Vec<f32>, ItkException> {
        match parser_convert_vector_f32(s) {
            Some(v) => Ok(v),
            None => Err(convert_exception(
                &first_bad(s, |p| parser_convert_f32(p).is_some()),
                "f",
                "float",
            )),
        }
    }
    pub(crate) fn vec_real<R: Compute>(s: &str) -> Result<Vec<R>, ItkException> {
        match R::PRECISION {
            Precision::Double => match parser_convert_vector_f64(s) {
                Some(v) => Ok(v.into_iter().map(R::r).collect()),
                None => Err(convert_exception(
                    &first_bad(s, |p| parser_convert_f64(p).is_some()),
                    "d",
                    "double",
                )),
            },
            Precision::Float => Ok(Self::vec_f32(s)?
                .into_iter()
                .map(|v| R::r(f64::from(v)))
                .collect()),
        }
    }
}

/// The first piece of `ConvertVector`'s split (`getline(·, 'x')`) that does not convert.
pub(crate) fn first_bad(s: &str, ok: impl Fn(&str) -> bool) -> String {
    let t = s.trim_end_matches([' ', '\n', '\r', '\t']);
    let mut pieces: Vec<&str> = t.split('x').collect();
    if t.ends_with('x') {
        pieces.pop();
    }
    pieces.into_iter().find(|p| !ok(p)).unwrap_or("").to_owned()
}

/// `GetParameter(i)`: the parameter, or "" past the end.
pub(crate) fn param(v: &OptionValue, i: usize) -> &str {
    v.parameters.get(i).map_or("", String::as_str)
}

/// The option's functions newest first, then its default (`GetFunction(i)`).
pub(super) fn functions(p: &Parsed, long: &str, default: Option<&'static str>) -> Vec<OptionValue> {
    let mut v: Vec<OptionValue> = p.all(long).iter().rev().cloned().collect();
    if let Some(d) = default {
        v.push(OptionValue {
            name: d.to_owned(),
            parameters: Vec::new(),
        });
    }
    v
}

/// `if (verbose) std::cerr << message`: larmorx explains it in any case (ANTS-45).
pub(super) fn explain_err(log: &mut Log<'_>, message: &str) {
    log.cerr(message);
}

/// `if (verbose) std::cout << message`; without `--verbose` larmorx explains it on standard
/// error (ANTS-45).
pub(super) fn explain_out(log: &mut Log<'_>, message: &str) {
    if log.verbose {
        log.cout(message);
    } else {
        log.cerr(message);
    }
}

/// What `DoRegistration` reads from.
pub(super) struct Context<'a, 'n> {
    pub(super) p: &'a Parsed,
    pub(super) store: &'a mut dyn ImageStore,
    pub(super) n_threads: usize,
    pub(super) env_seed: &'a Option<String>,
    pub(super) notices: &'n mut Notices,
}

/// A refusal for what ANTs runs and larmorx does not (yet).
pub(super) fn refuse(log: &mut Log<'_>, message: &str) -> Exit {
    let program = log.program;
    log.cerr(&format!("larmorx: {program}: {message}\n"));
    1
}

/// `ReadImage<ImageType>`: the image, or ANTs' message and `None`.
pub(super) fn read_image<R: Compute, const D: usize>(
    ctx: &mut Context<'_, '_>,
    log: &mut Log<'_>,
    name: &str,
) -> Option<Image<R, D>> {
    match read_with::<R, _>(ctx.store, name, D, ctx.n_threads, ctx.notices) {
        Ok(img) => match to_image(img) {
            Ok(i) => Some(i),
            Err(e) => {
                let program = log.program;
                log.cerr(&format!("larmorx: {program}: {name}: {}\n", e.description));
                None
            }
        },
        Err(e) => {
            if let Some(m) = e.ants_message() {
                log.cerr(&format!("{m}\n"));
            }
            if let ReadError::Unsupported { .. } = e {
                log.cerr(&format!("{e}\n"));
            }
            None
        }
    }
}

/// An image as the registration holds it.
pub fn to_image<T: Copy, const D: usize>(img: AntsImage<T>) -> Result<Image<T, D>, ItkException> {
    let g = &img.geometry;
    let space = Space::new(
        std::array::from_fn(|k| g.size[k]),
        [0; D],
        std::array::from_fn(|k| g.spacing[k]),
        std::array::from_fn(|k| g.origin[k]),
        std::array::from_fn(|i| std::array::from_fn(|j| g.direction[i][j])),
    )?;
    Ok(Image::new(space, img.data))
}

/// One transform of an initial composite, with the name ANTs lists it under.
pub(super) struct Initial<R, const D: usize> {
    pub(super) transform: Xfm<R, D>,
    pub(super) name: String,
    #[allow(dead_code)]
    pub(super) derived: bool,
}

/// A transform made from two images (`[fixed,moving,feature]`; feature 0 aligns the images'
/// centres, 1 their centres of mass, any other their origins), and the name ANTs lists it under.
pub(super) fn derived_transform<R: Compute, const D: usize>(
    ctx: &mut Context<'_, '_>,
    log: &mut Log<'_>,
    f: &OptionValue,
) -> Result<(Xfm<R, D>, String), Exit> {
    let fixed_name = param(f, 0).to_owned();
    let moving_name = param(f, 1).to_owned();
    let fixed = read_image::<R, D>(ctx, log, &fixed_name);
    let moving = if fixed.is_some() {
        read_image::<R, D>(ctx, log, &moving_name)
    } else {
        None
    };
    let feature = Conv::u16(param(f, 2)).map_err(|e| caught(log, &e))?;
    let (kind, feature) = match feature {
        0 => ("Image center alignment using ", Feature::Geometry),
        1 => ("Center of mass alignment using ", Feature::Moments),
        _ => ("Image origin alignment using ", Feature::Origins),
    };
    let (Some(fixed), Some(moving)) = (fixed, moving) else {
        if feature == Feature::Origins {
            return Err(refuse(
                log,
                "an image of the initial transform could not be read (ANTs crashes here: it uses the missing image)",
            ));
        }
        let e = ItkException::new(
            "Modules/Registration/Common/include/itkCenteredTransformInitializer.hxx",
            if f.parameters.is_empty() { 38 } else { 32 },
            "CenteredTransformInitializer",
            "Fixed Image has not been set",
        );
        return Err(caught(log, &e));
    };
    let (center, translation) =
        initialize(&fixed, &moving, feature).map_err(|e| caught(log, &e))?;
    let mut t = rigid_transform::<R, D>();
    if let Xfm::Linear(l) = &mut t {
        l.set_center(center);
        l.set_translation(translation);
    }
    Ok((
        t,
        format!("{kind}fixed image: {fixed_name} and moving image: {moving_name}"),
    ))
}

/// `GetCompositeTransformFromParserOption`: the option's functions newest first; each a file
/// (maybe inverted), the identity, or a transform derived from two images.
pub(super) fn initial_composite<R: Compute, const D: usize>(
    ctx: &mut Context<'_, '_>,
    log: &mut Log<'_>,
    long: &str,
) -> Result<(Vec<Initial<R, D>>, Vec<bool>), Exit> {
    let functions = functions(ctx.p, long, None);
    let mut out: Vec<Initial<R, D>> = Vec::new();
    let mut derived = vec![false; functions.len()];
    for (n, f) in functions.iter().enumerate() {
        if f.parameters.len() > 2 {
            let (transform, name) = derived_transform::<R, D>(ctx, log, f)?;
            derived[n] = true;
            out.push(Initial {
                transform,
                name,
                derived: true,
            });
            continue;
        }
        let (name, invert) = if f.parameters.is_empty() {
            (f.name.clone(), false)
        } else {
            let invert = if f.parameters.len() > 1 {
                Conv::bool(param(f, 1)).map_err(|e| caught(log, &e))?
            } else {
                false
            };
            (param(f, 0).to_owned(), invert)
        };
        derived[n] = false;
        let mut transforms: Vec<Xfm<R, D>> = if name == "identity" || name == "Identity" {
            vec![Xfm::Linear(LinearXfm::new(Kind::MatrixOffset))]
        } else {
            match load_transform::<R, D>(ctx, &name) {
                Ok(t) => t,
                Err(LoadError::Report(report)) => {
                    log.cerr(&report);
                    explain_out(log, &format!("Can't read initial transform {name}\n"));
                    return Err(1);
                }
                Err(LoadError::Unsupported(why)) => {
                    explain_out(log, &format!("Can't read initial transform {name}\n"));
                    return Err(refuse(log, &why));
                }
            }
        };
        let mut shown = name.clone();
        if invert {
            let mut inverted = Vec::new();
            for t in transforms.iter().rev() {
                match invert_xfm(t, ctx.notices.mode()) {
                    Some(i) => inverted.push(i),
                    None => {
                        explain_out(log, &format!("Inverse does not exist for {name}\n"));
                        return Err(1);
                    }
                }
            }
            transforms = inverted;
            shown = format!("inverse of {name}");
        }
        let composite = transforms.len() > 1 || is_composite_file(&name);
        for (i, t) in transforms.into_iter().enumerate() {
            let entry_name = if composite {
                format!("{shown}[{i}]")
            } else {
                shown.clone()
            };
            out.push(Initial {
                transform: t,
                name: entry_name,
                derived: false,
            });
        }
    }
    if log.verbose {
        let mut s = String::from(
            "=============================================================================\nThe composite transform comprises the following transforms (in order): \n",
        );
        for (n, t) in out.iter().enumerate() {
            s.push_str(&format!(
                "  {}. {} (type = {})\n",
                n + 1,
                t.name,
                t.transform.class()
            ));
        }
        s.push_str(
            "=============================================================================\n",
        );
        log.cout(&s);
    }
    Ok((out, derived))
}

/// `RigidTransformTraits<R, D>::TransformType::New()`: `Euler2DTransform`, `Euler3DTransform`,
/// or `AffineTransform` in 4D.
pub(super) fn rigid_transform<R: Compute, const D: usize>() -> Xfm<R, D> {
    let kind = match D {
        2 => Kind::Euler2D,
        3 => Kind::Euler3D { zyx: false },
        _ => Kind::Affine,
    };
    Xfm::Linear(LinearXfm::new(kind))
}

/// Whether a file holds a composite (`.h5` composites, the transforms ANTs lists with `[i]`).
pub(super) fn is_composite_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".h5") || n.ends_with(".hdf5") || n.ends_with(".hdf")
}

pub(super) enum LoadError {
    /// ANTs' report for the failure.
    Report(String),
    /// Something ANTs reads that larmorx does not yet.
    Unsupported(String),
}

/// `itk::ants::ReadTransform` of `name`, flattened (a composite's transforms in order).
///
/// ITK's reader creates each stored transform in the dimension its class name gives; ANTs
/// then `dynamic_cast`s it to a transform of the registration's dimension, which gives a null
/// pointer for another dimension: "Can't read initial transform", with no other message.
pub(super) fn load_transform<R: Compute, const D: usize>(
    ctx: &mut Context<'_, '_>,
    name: &str,
) -> Result<Vec<Xfm<R, D>>, LoadError> {
    // `itk::ants::ReadTransform`: a name whose last extension is not a transform file's is read
    // first as a displacement field image (`ImageFileReader<Image<Vector<R, D>, D>>`).
    let last_extension = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.rfind('.').map(|i| n[i..].to_owned()))
        .unwrap_or_default();
    let recognized = matches!(
        last_extension.as_str(),
        ".h5" | ".hdf5" | ".hdf4" | ".mat" | ".txt" | ".xfm"
    );
    if !recognized && Path::new(name).exists() {
        match read_field_image::<R, D>(ctx, name) {
            Ok(Some(field)) => {
                return Ok(vec![Xfm::Field(
                    larmorx_registration::field::FieldXfm::new(field, None, ctx.notices.fix()),
                )]);
            }
            Ok(None) => {}
            Err(why) => return Err(LoadError::Unsupported(why)),
        }
    }
    let parts = larmorx_io::itk_transform::read_itk_transform_parts(
        Path::new(name),
        R::PRECISION,
        ctx.notices,
    )
    .map_err(|e| match e.ants_report() {
        Some(r) => LoadError::Report(r),
        None => LoadError::Report(format!("{e}\n")),
    })?;
    // ITK's reader creates each transform by its class name, corrected to the reader's
    // precision, through the factory: antsRegistration registers its own
    // MatrixOffsetTransformBase on top of ITK's classes.
    let lower = name.to_ascii_lowercase();
    let io = if larmorx_io::itk_hdf5::can_read(Path::new(name)).is_ok() {
        None
    } else if lower.ends_with(".mat") {
        Some("MatlabTransformIOTemplate")
    } else if lower.ends_with(".txt") || lower.ends_with(".tfm") {
        Some("TxtTransformIOTemplate")
    } else {
        None
    };
    if let Some(io) = io {
        let (own, other) = match R::PRECISION {
            Precision::Double => ("double", "float"),
            Precision::Float => ("float", "double"),
        };
        let matrix_offset = format!("MatrixOffsetTransformBase_{own}_{D}_{D}");
        for part in &parts {
            let corrected = if part.name.contains(own) {
                part.name.clone()
            } else {
                part.name.replacen(other, own, 1)
            };
            if let Some(f) =
                larmorx_io::itk_hdf5::unregistered_class(name, io, &corrected, &matrix_offset)
            {
                return Err(LoadError::Report(f.ants_report));
            }
        }
    }
    let dimension = format!("_{D}_{D}");
    if parts
        .iter()
        .any(|p| !p.name.ends_with(&dimension) && !p.name.is_empty())
    {
        return Err(LoadError::Report(String::new()));
    }
    let exact_floor = ctx.notices.fix();
    if D != 3 {
        return parts
            .iter()
            .filter(|p| !p.name.starts_with("CompositeTransform"))
            .map(|p| {
                if p.name.starts_with("DisplacementFieldTransform") {
                    field_from_part::<R, D>(name, p, exact_floor)
                } else if p.name.starts_with("BSplineTransform") {
                    bspline_from_part::<R, D>(name, p)
                } else {
                    xfm_from_part::<R, D>(name, p)
                }
            })
            .collect();
    }
    if !parts.iter().any(|p| {
        p.name.starts_with("DisplacementFieldTransform") || p.name.starts_with("BSplineTransform")
    }) {
        let t = transform_from_parts(&parts).map_err(|e| LoadError::Report(format!("{e}\n")))?;
        let mut flat = Vec::new();
        flatten::<R, D>(&t, ctx.notices.mode(), &mut flat)?;
        return Ok(flat);
    }
    let mut flat = Vec::new();
    for p in parts
        .iter()
        .filter(|p| !p.name.starts_with("CompositeTransform"))
    {
        if p.name.starts_with("DisplacementFieldTransform") {
            flat.push(field_from_part::<R, D>(name, p, exact_floor)?);
            continue;
        }
        if p.name.starts_with("BSplineTransform") {
            flat.push(bspline_from_part::<R, D>(name, p)?);
            continue;
        }
        let t = transform_from_parts(std::slice::from_ref(p))
            .map_err(|e| LoadError::Report(format!("{e}\n")))?;
        flatten::<R, D>(&t, ctx.notices.mode(), &mut flat)?;
    }
    Ok(flat)
}

/// A displacement field read as `ImageFileReader<Image<Vector<R, D>, D>>` reads it: `None` for
/// a file that is not a NIfTI image (ANTs then tries the transform readers); an error for an
/// image that is not a `D`-dimensional field of `D` components (ITK converts its pixels as
/// gray, RGB or complex values and ANTs goes on with them; larmorx refuses).
pub(super) fn read_field_image<R: Compute, const D: usize>(
    ctx: &mut Context<'_, '_>,
    name: &str,
) -> Result<Option<larmorx_registration::field::Field<R, D>>, String> {
    let lower = name.to_ascii_lowercase();
    if !(lower.ends_with(".nii")
        || lower.ends_with(".nii.gz")
        || lower.ends_with(".hdr")
        || lower.ends_with(".img")
        || lower.ends_with(".img.gz"))
    {
        return Ok(None);
    }
    let image = match larmorx_io::nifti::itk::read_itk_image(name, ctx.n_threads) {
        Ok(i) => i,
        Err(_) => return Ok(None),
    };
    let g = &image.geometry;
    let n: usize = g.size.iter().product();
    let components = image.voxels.len() / n.max(1);
    let reproduce = !ctx.notices.fix();
    let mismatch = g.ndim < D || components != D;
    if g.ndim <= D && components != 0 && mismatch && !reproduce {
        ctx.notices.add(
            &larmorx_core::defects::ANTS_73,
            format!(
                "'{name}' ({} dimensions, {components} values per voxel) is not a {D}-dimensional field of {D}-component vectors: refused; ANTs converts its pixels and registers with them",
                g.ndim
            ),
        );
    }
    if g.ndim > D || components == 0 || (mismatch && !reproduce) {
        return Err(format!(
            "'{name}' is read as a displacement field but it is not a {D}-dimensional image of {D}-component vectors ({} dimensions, {components} values per voxel): ANTs converts its voxels to vectors (as gray, RGB or complex pixels) and registers with that field (ANTS-73); larmorx refuses{}",
            g.ndim,
            if g.ndim <= D && components != 0 {
                " (LARMORX_UPSTREAM_DEFECTS=reproduce converts them as ANTs does)"
            } else {
                ""
            }
        ));
    }
    let raw = |i: usize| -> f64 {
        match &image.voxels {
            larmorx_io::nifti::itk::ItkVoxels::F32(v) => f64::from(v[i]),
            larmorx_io::nifti::itk::ItkVoxels::F64(v) => v[i],
        }
    };
    // NIfTI stores the components as the slowest axis; ITK interleaves them per voxel.
    let voxel = |v: usize| -> Vec<f64> { (0..components).map(|c| raw(c * n + v)).collect() };
    let data: Vec<[R; D]> = if !mismatch {
        (0..n)
            .map(|v| std::array::from_fn(|c| R::r(raw(c * n + v))))
            .collect()
    } else {
        // ANTS-73 reproduced: ITK's ConvertPixelBuffer from `components` values to `D`.
        let alpha = default_alpha(name);
        let mut out: Vec<[R; D]> = (0..n)
            .map(|v| {
                let x = voxel(v);
                let converted = convert_pixel(&x, D, alpha);
                std::array::from_fn(|c| R::r(converted[c]))
            })
            .collect();
        if D == 4 && components == 2 {
            // ConvertMultiComponentToRGBA with two components never advances its output: the
            // first pixel holds the last voxel's conversion, the others are left unset
            // (uninitialised memory); larmorx sets them to zero.
            let last = out[n - 1];
            for v in out.iter_mut() {
                *v = [R::r(0.0); D];
            }
            out[0] = last;
            ctx.notices.add(
                &larmorx_core::defects::ANTS_73,
                    format!(
                        "'{name}' (two values per voxel) read as a 4D field: ITK sets only the first vector and leaves the others uninitialised; larmorx sets them to zero"
                    ),
            );
        } else {
            ctx.notices.add(
                &larmorx_core::defects::ANTS_73,
                    format!(
                        "'{name}' ({} dimensions, {components} values per voxel) read as a {D}-dimensional field of {D}-component vectors, converted as ITK converts pixels, as in ANTs",
                        g.ndim
                    ),
            );
        }
        out
    };
    // An image of fewer dimensions: ImageFileReader gives the missing axes size 1, spacing
    // 1, origin 0 and the identity direction.
    let m = g.ndim;
    let space = Space::new(
        std::array::from_fn(|k| if k < m { g.size[k] } else { 1 }),
        [0; D],
        std::array::from_fn(|k| if k < m { g.spacing[k] } else { 1.0 }),
        std::array::from_fn(|k| if k < m { g.origin[k] } else { 0.0 }),
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                if i < m && j < m {
                    g.direction[i][j]
                } else if i == j {
                    1.0
                } else {
                    0.0
                }
            })
        }),
    )
    .map_err(|e| format!("'{name}': {}", e.description))?;
    Ok(Some(Image::new(space, data)))
}

/// `ConvertPixelBuffer` of one voxel's values into one gray value: the luminance of the first
/// three (RGB; the products and their sum in double), times the fourth where there is one (its
/// alpha, over a maximum of 1 for output types of more than two bytes); two values multiplied.
fn gray_value(x: &[f64]) -> f64 {
    let luminance = |x: &[f64]| (2125.0 * x[0] + 7154.0 * x[1] + 721.0 * x[2]) / 10000.0;
    match x.len() {
        1 => x[0],
        2 => x[0] * x[1],
        3 => luminance(x),
        _ => luminance(x) * x[3] / 1.0,
    }
}

/// `ConvertPixelBuffer::Convert` of one voxel's `x.len()` values into `d` components (ITK
/// treats 2 components as complex, 3 as RGB, 4 as RGBA): gray to all colour components (and
/// both complex parts), gray and alpha multiplied for RGB, the first components otherwise;
/// `alpha` the default alpha of the file's component type.
pub(super) fn convert_pixel(x: &[f64], d: usize, alpha: f64) -> Vec<f64> {
    let c = x.len();
    match (d, c) {
        (1, _) => vec![gray_value(x)],
        (2, 1) => vec![x[0], x[0]],
        (2, _) => vec![x[0], x[1]],
        (3, 1) => vec![x[0]; 3],
        (3, 2) => vec![x[0] * x[1]; 3],
        (3, _) => vec![x[0], x[1], x[2]],
        (4, 1) => vec![x[0], x[0], x[0], alpha],
        (4, 2) => vec![x[0], x[0], x[0], x[1]],
        (4, 3) => vec![x[0], x[1], x[2], alpha],
        (4, _) => vec![x[0], x[1], x[2], x[3]],
        _ => x.to_vec(),
    }
}

/// `DefaultAlphaValue<T>()` of a NIfTI file's component type: 1 for floating-point data (and
/// for scaled data, which ITK reads as float), the type's maximum for integers.
pub(super) fn default_alpha(name: &str) -> f64 {
    let Ok(h) = larmorx_io::nifti::read_header(name) else {
        return 1.0;
    };
    let scaled =
        h.scl_slope.is_finite() && h.scl_slope != 0.0 && (h.scl_slope != 1.0 || h.scl_inter != 0.0);
    if scaled {
        return 1.0;
    }
    match h.datatype {
        2 => f64::from(u8::MAX),
        4 => f64::from(i16::MAX),
        8 => f64::from(i32::MAX),
        256 => f64::from(i8::MAX),
        512 => f64::from(u16::MAX),
        768 => f64::from(u32::MAX),
        1024 => i64::MAX as f64,
        1280 => u64::MAX as f64,
        _ => 1.0,
    }
}

/// A `DisplacementFieldTransform` read from a transform file (`SetFixedParameters`: size,
/// origin, spacing and direction; `SetParameters`: the vectors), without an inverse field.
pub(super) fn field_from_part<R: Compute, const D: usize>(
    file: &str,
    part: &ItkTransformParts,
    exact_floor: bool,
) -> Result<Xfm<R, D>, LoadError> {
    let fixed = &part.fixed_parameters;
    if fixed.len() != D * (D + 3) {
        return Err(LoadError::Report(format!(
            "Transform reader for {file} caught an ITK exception:\n{}: {} fixed parameters, {} expected\n",
            part.name,
            fixed.len(),
            D * (D + 3)
        )));
    }
    let size: [usize; D] = std::array::from_fn(|k| fixed[k] as usize);
    let space = Space::new(
        size,
        [0; D],
        std::array::from_fn(|k| fixed[2 * D + k]),
        std::array::from_fn(|k| fixed[D + k]),
        std::array::from_fn(|i| std::array::from_fn(|j| fixed[3 * D + i * D + j])),
    )
    .map_err(|e| LoadError::Report(format!("{}\n", e.description)))?;
    let p = part.parameters.to_f64();
    if p.len() != D * space.len() {
        return Err(LoadError::Report(format!(
            "Transform reader for {file} caught an ITK exception:\n{}: {} parameters, {} expected\n",
            part.name,
            p.len(),
            D * space.len()
        )));
    }
    let data = p
        .as_chunks::<D>()
        .0
        .iter()
        .map(|c| std::array::from_fn(|k| R::r(c[k])))
        .collect();
    Ok(Xfm::Field(larmorx_registration::field::FieldXfm::new(
        Image::new(space, data),
        None,
        exact_floor,
    )))
}

/// A `BSplineTransform` (of order 3) read from a transform file as ITK's readers build it:
/// `SetFixedParameters` (the grid), then `SetParametersByValue` (the coefficients).
pub(super) fn bspline_from_part<R: Compute, const D: usize>(
    file: &str,
    part: &ItkTransformParts,
) -> Result<Xfm<R, D>, LoadError> {
    let report = |e: ItkException| {
        LoadError::Report(format!(
            "Transform reader for {file} caught an ITK exception:\n{}",
            e.print()
        ))
    };
    let p: Vec<R> = match &part.parameters {
        Parameters::F64(v) => v.iter().map(|&x| R::r(x)).collect(),
        Parameters::F32(v) => v.iter().map(|&x| R::r(f64::from(x))).collect(),
    };
    let mut b = BSplineXfm::<R, D>::new_default();
    b.set_fixed_parameters(&part.fixed_parameters)
        .map_err(report)?;
    b.set_parameters_by_value(&p).map_err(report)?;
    Ok(Xfm::BSpline(b))
}

/// One stored transform in 2 or 4 dimensions, as ITK's reader builds it (`SetParameters`,
/// `SetFixedParameters`): the classes ITK's transform factory knows there and larmorx has
/// (identity, translation, affine, matrix-offset; in 2D Euler, rigid and similarity).
pub(super) fn xfm_from_part<R: Compute, const D: usize>(
    file: &str,
    part: &ItkTransformParts,
) -> Result<Xfm<R, D>, LoadError> {
    let class = part.name.split('_').next().unwrap_or("");
    let p: Vec<R> = match &part.parameters {
        Parameters::F64(v) => v.iter().map(|&x| R::r(x)).collect(),
        Parameters::F32(v) => v.iter().map(|&x| R::r(f64::from(x))).collect(),
    };
    let mismatch = |n: usize| {
        LoadError::Report(format!(
            "Transform reader for {file} caught an ITK exception:\n{}: {n} parameters expected, {} stored\n",
            part.name,
            p.len()
        ))
    };
    let numbers = |v: &[R]| -> Vec<f64> { v.iter().map(|x| x.to_f64()).collect() };
    let centre: [R; D] =
        std::array::from_fn(|i| part.fixed_parameters.get(i).map_or(R::ZERO, |&c| R::r(c)));
    let kind = match (class, D) {
        ("IdentityTransform", _) => return Ok(Xfm::Identity),
        ("ScaleTransform", _) => {
            if p.len() < D {
                return Err(mismatch(D));
            }
            return Ok(Xfm::Linear(LinearXfm::scale_about(
                class,
                std::array::from_fn(|i| p[i]),
                numbers(&p[..D]),
                part.fixed_parameters.clone(),
                centre,
            )));
        }
        // Their centre is among the parameters.
        ("CenteredAffineTransform", 2)
        | ("CenteredRigid2DTransform", 2)
        | ("CenteredSimilarity2DTransform", 2) => {
            let (base, before) = match class {
                "CenteredAffineTransform" => (Kind::Affine, D * D),
                "CenteredRigid2DTransform" => (Kind::Rigid2D, 1),
                _ => (Kind::Similarity2D, 2),
            };
            let n = before + 2 * D;
            if p.len() < n {
                return Err(mismatch(n));
            }
            let mut inner: Vec<R> = p[..before].to_vec();
            inner.extend_from_slice(&p[before + D..n]);
            let mut x = LinearXfm::<R, D>::new(base);
            x.set_parameters(&inner)
                .map_err(|e| LoadError::Report(e.print()))?;
            x.set_center(std::array::from_fn(|i| p[before + i]));
            // `SetFixedParameters` of the 2D classes ignores its argument.
            let fixed = if class == "CenteredAffineTransform" {
                let mut f = part.fixed_parameters.clone();
                f.resize(f.len().max(D), 0.0);
                for (i, c) in x.center.iter().enumerate() {
                    f[i] = c.to_f64();
                }
                f
            } else {
                vec![0.0; D]
            };
            x.kind = Kind::Other {
                class: class.to_owned(),
                parameters: numbers(&p[..n]),
                fixed,
            };
            return Ok(Xfm::Linear(x));
        }
        ("TranslationTransform", _) => {
            if p.len() < D {
                return Err(mismatch(D));
            }
            return Ok(Xfm::Translation {
                offset: std::array::from_fn(|i| p[i]),
            });
        }
        ("AffineTransform", _) => Kind::Affine,
        ("MatrixOffsetTransformBase", _) => Kind::MatrixOffset,
        ("Euler2DTransform", 2) => Kind::Euler2D,
        ("Rigid2DTransform", 2) => Kind::Rigid2D,
        ("Similarity2DTransform", 2) => Kind::Similarity2D,
        _ => {
            return Err(LoadError::Unsupported(format!(
                "{} transforms among the initial transforms are not supported yet in {D} dimensions",
                part.name
            )));
        }
    };
    let n = kind.number_of_parameters(D);
    if p.len() < n {
        return Err(mismatch(n));
    }
    if part.fixed_parameters.len() < D {
        return Err(LoadError::Report(format!(
            "Transform reader for {file} caught an ITK exception:\n{}: {} fixed parameters, at least {D} expected\n",
            part.name,
            part.fixed_parameters.len()
        )));
    }
    let mut x = LinearXfm::<R, D>::new(kind);
    x.set_parameters(&p[..n])
        .map_err(|e| LoadError::Report(e.print()))?;
    x.set_center(std::array::from_fn(|i| R::r(part.fixed_parameters[i])));
    x.extra_fixed = part.fixed_parameters[D..].to_vec();
    Ok(Xfm::Linear(x))
}

/// A linear transform as the 3D reader holds it, as one of the registration's.
fn linear_object<R: Compute, const D: usize>(
    o: larmorx_transform::itk_object::LinearObject<R>,
) -> Xfm<R, D> {
    let Some(state) = o.state else {
        return Xfm::Identity;
    };
    if o.translation_only {
        return Xfm::Translation {
            offset: std::array::from_fn(|i| state.offset[i]),
        };
    }
    let mut x = LinearXfm::frozen(
        o.class,
        o.parameters,
        o.fixed_parameters,
        std::array::from_fn(|i| std::array::from_fn(|j| state.matrix[i][j])),
        std::array::from_fn(|i| state.offset[i]),
        std::array::from_fn(|i| state.center[i]),
    );
    // `m_Translation` as the reader set it (not recomputed from the offset).
    x.translation = std::array::from_fn(|i| state.translation[i]);
    x.point_scales = o.scales.map(|s| std::array::from_fn(|i| s[i]));
    x.known_inverse = o.inverse_matrix.map(|m| {
        (
            x.matrix,
            std::array::from_fn(|i| std::array::from_fn(|j| m[i][j])),
        )
    });
    Xfm::Linear(x)
}

pub(super) fn flatten<R: Compute, const D: usize>(
    t: &larmorx_transform::Transform,
    mode: UpstreamDefects,
    out: &mut Vec<Xfm<R, D>>,
) -> Result<(), LoadError> {
    use larmorx_transform::itk_object::LinearObject;
    match t {
        larmorx_transform::Transform::Composite(ts) => {
            for s in ts {
                flatten::<R, D>(s, mode, out)?;
            }
            Ok(())
        }
        larmorx_transform::Transform::DisplacementField(_) => Err(LoadError::Unsupported(
            "displacement fields among the initial transforms are not supported yet".into(),
        )),
        larmorx_transform::Transform::BSpline(_) => {
            for part in larmorx_io::itk_transform::transform_to_parts(t) {
                out.push(bspline_from_part::<R, D>("", &part)?);
            }
            Ok(())
        }
        larmorx_transform::Transform::Linear(l) => {
            let o = LinearObject::<R>::read(l, mode)
                .map_err(|e| LoadError::Report(format!("{e}\n")))?;
            out.push(linear_object(o));
            Ok(())
        }
    }
}

/// `GetInverseTransform()` of an initial transform.
pub(super) fn invert_xfm<R: Compute, const D: usize>(
    t: &Xfm<R, D>,
    mode: UpstreamDefects,
) -> Option<Xfm<R, D>> {
    match t {
        Xfm::Identity => Some(Xfm::Identity),
        Xfm::Translation { offset } => Some(Xfm::Translation {
            offset: std::array::from_fn(|i| -offset[i]),
        }),
        Xfm::Linear(l) => l.inverse_with(mode.fix()).map(Xfm::Linear),
        Xfm::Field(f) => f.inverse_transform().map(Xfm::Field),
        // BSplineBaseTransform::GetInverse returns false: no inverse.
        Xfm::BSpline(_) => None,
    }
}

/// A 3D chain as ITK's queue in `R`, for the computations that need the transforms' Jacobians
/// (`D` is 3: the parameter lets callers written for any dimension use it).
pub(super) fn queue_of_chain<R: Compute, const D: usize>(
    chain: &larmorx_transform::TransformChain,
    mode: UpstreamDefects,
) -> Result<Vec<Xfm<R, D>>, String> {
    use larmorx_transform::FieldData;
    use larmorx_transform::itk_object::ChainObject;
    let objects = chain.objects::<R>(mode).map_err(|e| e.to_string())?;
    objects
        .into_iter()
        .map(|o| {
            Ok(match o {
                ChainObject::Linear(l) => linear_object(l),
                ChainObject::Field(f) => {
                    let g = &f.grid;
                    let space = Space::new(
                        std::array::from_fn(|k| g.size[k]),
                        [0; D],
                        std::array::from_fn(|k| g.spacing[k]),
                        std::array::from_fn(|k| g.origin[k]),
                        std::array::from_fn(|i| std::array::from_fn(|j| g.direction[i][j])),
                    )
                    .map_err(|e| e.description)?;
                    let data: Vec<[R; D]> = match &f.data {
                        FieldData::F32(v) => v
                            .chunks_exact(D)
                            .map(|c| std::array::from_fn(|k| R::r(f64::from(c[k]))))
                            .collect(),
                        FieldData::F64(v) => v
                            .chunks_exact(D)
                            .map(|c| std::array::from_fn(|k| R::r(c[k])))
                            .collect(),
                    };
                    Xfm::Field(larmorx_registration::field::FieldXfm::new(
                        Image::new(space, data),
                        None,
                        mode.fix(),
                    ))
                }
                ChainObject::BSpline(b) => {
                    let part =
                        transform_to_parts(&larmorx_transform::Transform::BSpline(b.clone()))
                            .remove(0);
                    bspline_from_part::<R, D>("", &part).map_err(|e| match e {
                        LoadError::Report(m) | LoadError::Unsupported(m) => m,
                    })?
                }
            })
        })
        .collect()
}

/// `itk::ants::WriteTransform`'s parts for one transform of the composite.
pub(crate) fn xfm_parts<R: Compute, const D: usize>(t: &Xfm<R, D>) -> ItkTransformParts {
    let parameters: Vec<R> = t.parameters();
    let parameters = match R::PRECISION {
        Precision::Double => Parameters::F64(parameters.iter().map(|v| v.to_f64()).collect()),
        Precision::Float => Parameters::F32(parameters.iter().map(|v| v.to_f64() as f32).collect()),
    };
    ItkTransformParts {
        name: format!("{}_{}_{D}_{D}", t.class(), R::ITK_NAME),
        parameters,
        fixed_parameters: t.fixed_parameters(),
    }
}
