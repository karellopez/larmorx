// SPDX-License-Identifier: Apache-2.0
//! `MultiplyImages` with its original arguments (ANTs v2.6.5, `Examples/MultiplyImages.cxx`):
//!
//! ```text
//! MultiplyImages ImageDimension img1.nii img2.nii product.nii
//! MultiplyImages ImageDimension img1.nii 2.5 product.nii
//! ```
//!
//! As in ANTs:
//! - fewer than three arguments print the usage (exit 0 for `--help`/`-h`, else 1);
//! - the second operand is read as an image if it can be, else taken as a number with
//!   `atof`; **a missing file therefore multiplies by 0**, silently (ANTS-27: larmorx refuses
//!   an argument that is neither a readable image nor a number, unless
//!   `LARMORX_UPSTREAM_DEFECTS=reproduce`);
//! - the product is computed at the first image's voxel indices, in float, and written with
//!   the first image's geometry (the second image's is ignored);
//! - no output name (`MultiplyImages 3 a.nii b.nii`) aborts ANTs ("missing output filename",
//!   then `throw;`); larmorx exits 1.
//!
//! Images of several components (vectors, tensors) are multiplied component by component where ANTs
//! has them: 2 or 3 components in 2D, 3, 6 or 7 in 3D, 2, 3, 4, 6 or 7 in 4D; any other number is
//! read as one gray value (ITK-124: refused by default). 2, 3 or 4 dimensions (ANTs also accepts 1).

use std::io::Write;

use larmorx_core::cli::Overrides;
use larmorx_core::defects::{self, EXIT_BAD_MODE, Notices, UpstreamDefects};

use super::cstd::{StrictNumber, atof, stoi, strict_f32};
use larmorx_io::nifti::itk::{ItkComponents, ItkImage};

use crate::image::{
    AntsImage, FileStore, ImageStore, ReadError, Writing, component_order, components,
    convert_voxels, converted, default_alpha, from_itk, geometry_in, planes,
};
use crate::image_math::Operand;
use crate::multiply_images::multiply_images;

const USAGE: &str = "\
Usage:
MultiplyImages ImageDimension img1.nii img2.nii product.nii {smoothing}
 2nd image file may also be floating point numerical value, and program will act accordingly -- i.e. read as a number.
 Program handles vector and tensor images as well 
";

/// Runs `MultiplyImages` on files, in the D13 mode of `LARMORX_UPSTREAM_DEFECTS`; returns the
/// exit code.
pub fn main(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    main_given(args, &Overrides::default(), out, err)
}

/// [`main`] with larmorx's own options (`larmorx --n-threads N --upstream-defects MODE ants
/// ...`): each one given wins over the variables it replaces (ITK's thread variables,
/// `LARMORX_UPSTREAM_DEFECTS`).
pub fn main_given(
    args: &[String],
    given: &Overrides,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    match given.upstream_defects() {
        Ok(mode) => run(
            args,
            &mut FileStore,
            given.n_threads_or(super::itk_threads),
            mode,
            out,
            err,
        ),
        Err(e) => {
            let _ = writeln!(err, "larmorx: {e}");
            EXIT_BAD_MODE
        }
    }
}

/// Runs `MultiplyImages` with images from `store` in the D13 mode `mode`.
pub fn run(
    args: &[String],
    store: &mut dyn ImageStore,
    n_threads: usize,
    mode: UpstreamDefects,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut argv = vec!["MultiplyImages".to_owned()];
    argv.extend(args.iter().cloned());
    if argv.len() < 4 {
        let _ = out.write_all(USAGE.as_bytes());
        let help = matches!(argv.get(1).map(String::as_str), Some("--help" | "-h"));
        return if help { 0 } else { 1 };
    }
    let mut notices = Notices::new(mode);
    let code = match multiply(&argv, store, n_threads, &mut notices, out) {
        Ok(()) => 0,
        Err(message) => {
            if !message.is_empty() {
                let _ = writeln!(err, "{message}");
            }
            1
        }
    };
    notices.print(err);
    code
}

fn multiply(
    argv: &[String],
    store: &mut dyn ImageStore,
    n_threads: usize,
    notices: &mut Notices,
    out: &mut dyn Write,
) -> Result<(), String> {
    let dim = stoi(&argv[1]).ok_or_else(|| {
        format!(
            "larmorx: MultiplyImages: the dimension '{}' is not a number (ANTs aborts: std::stoi throws)",
            argv[1]
        )
    })?;
    // ANTs opens the first image (`CreateImageIO`) before checking the dimension; a missing
    // or unreadable one crashes it.
    let raw = match store.load(&argv[2], n_threads, notices) {
        Ok(i) => i,
        Err(ReadError::Unsupported { name, message }) => {
            return Err(format!("larmorx: {name}: {message}"));
        }
        Err(_) => {
            return Err(format!(
                "larmorx: MultiplyImages: cannot read image '{}' (ANTs crashes here)",
                argv[2]
            ));
        }
    };
    if !(2..=4).contains(&dim) {
        if dim == 1 {
            return Err("larmorx: MultiplyImages: dimension 1 is not supported yet".into());
        }
        let _ = writeln!(out, " not supported {dim}");
        return Err(String::new());
    }
    let dim = dim as usize;
    if argv.len() < 5 {
        let _ = writeln!(out, "missing output filename");
        return Err(
            "larmorx: MultiplyImages: missing output filename (ANTs aborts: throw without an exception)"
                .into(),
        );
    }
    let per_voxel = components(&raw);
    if matches!(
        (dim, per_voxel),
        (_, 3) | (2 | 4, 2) | (4, 4) | (3 | 4, 6 | 7)
    ) {
        return multiply_components(argv, &raw, dim, store, n_threads, notices);
    }
    let first: AntsImage<f32> =
        from_itk(raw, &argv[2], dim, n_threads, notices).map_err(|e| e.to_string())?;
    // The second operand: an image if ITK's reader reads it, else a number (`atof`).
    let second: Option<AntsImage<f32>> = match store.load(&argv[3], n_threads, notices) {
        Ok(raw) => {
            Some(from_itk(raw, &argv[3], dim, n_threads, notices).map_err(|e| e.to_string())?)
        }
        Err(ReadError::Unsupported { name, message })
            if strict_f32(&argv[3]) == StrictNumber::NotANumber =>
        {
            return Err(format!("larmorx: {name}: {message}"));
        }
        Err(_) => None,
    };
    let mut number = atof(&argv[3]) as f32;
    if second.is_none() && strict_f32(&argv[3]) == StrictNumber::NotANumber {
        number = not_a_number(&argv[3], notices)?;
    }
    let operand = match &second {
        Some(i) => Operand::Image {
            data: &i.data,
            size: i.size(),
        },
        None => Operand::Scalar(number),
    };
    let (product, product_notices) = multiply_images(
        &first.data,
        first.size(),
        operand,
        n_threads,
        notices.mode(),
    )
    .map_err(|e| format!("larmorx: MultiplyImages: {e}"))?;
    notices.extend(product_notices);
    let output = first.derived(product);
    store
        .save(&argv[4], &output.into(), Writing::plain(n_threads), notices)
        .map_err(|e| format!("larmorx: cannot write '{}': {e}", argv[4]))
}

/// The components `order` of `image` (the file `name`) as `dim`-dimensional float images.
fn component_images(
    image: &ItkImage,
    name: &str,
    dim: usize,
    notices: &mut Notices,
) -> Result<Vec<AntsImage<f32>>, String> {
    let geometry = geometry_in(&image.geometry, name, dim, notices).map_err(|e| e.to_string())?;
    let whole: usize = image.geometry.size.iter().product();
    let count: usize = geometry.size.iter().product();
    Ok(component_order(image)
        .into_iter()
        .map(|c| AntsImage {
            data: convert_voxels::<f32>(
                planes(&image.voxels, whole, count, &[c]),
                count,
                notices.mode(),
            )
            .0,
            geometry: geometry.clone(),
            meta: Default::default(),
        })
        .collect())
}

/// The product of a vector or tensor image, component by component (`itk::Vector<float, N>`), with
/// an image of as many components, with one image or with a number.
///
/// ANTs reads the second image into the first one's pixel type: a scalar image multiplies every
/// component of 2 or 3, but of 4 the last one by ITK's default alpha (1, or the largest value of
/// an integer type), and of 6 or 7 none can be read, so the file's name is taken for a number, 0
/// (ANTS-214). By default a scalar image multiplies every component, and another number of
/// components than the first image's is an error.
fn multiply_components(
    argv: &[String],
    raw: &ItkImage,
    dim: usize,
    store: &mut dyn ImageStore,
    n_threads: usize,
    notices: &mut Notices,
) -> Result<(), String> {
    let first = component_images(raw, &argv[2], dim, notices)?;
    let n = first.len();
    let mut number = atof(&argv[3]) as f32;
    let second: Option<Vec<AntsImage<f32>>> = match store.load(&argv[3], n_threads, notices) {
        Ok(other) => {
            let m = components(&other);
            let differ = m != n && !(m == 1 && n <= 3);
            if differ {
                let what = format!(
                    "'{}' has {m} value(s) per voxel, '{}' {n}",
                    argv[3], argv[2]
                );
                if notices.fix() && m != 1 {
                    notices.add(
                        &defects::ANTS_214,
                        format!("{what}: an error; ANTs converts them as colours, or multiplies by the name as a number"),
                    );
                    return Err(format!("larmorx: MultiplyImages: {what} (ANTS-214)"));
                }
                notices.add(
                    &defects::ANTS_214,
                    if notices.fix() {
                        format!("{what}: every component is multiplied by it; ANTs multiplies the last by its default alpha, or all by 0")
                    } else {
                        format!("{what}: converted as colours, or the name taken for a number, as in ANTs")
                    },
                );
            }
            if m == n {
                Some(component_images(&other, &argv[3], dim, notices)?)
            } else if m == 1 && notices.fix() {
                let one = component_images(&other, &argv[3], dim, notices)?;
                Some(vec![one[0].clone(); n])
            } else if n <= 4 {
                let whole: usize = other.geometry.size.iter().product();
                let order = component_order(&other);
                let voxels = converted(
                    &planes(&other.voxels, whole, whole, &order),
                    whole,
                    m,
                    n,
                    default_alpha(&argv[3]),
                );
                let as_first = ItkImage {
                    voxels,
                    intent_code: 0,
                    ..other
                };
                Some(component_images(&as_first, &argv[3], dim, notices)?)
            } else {
                None
            }
        }
        Err(ReadError::Unsupported { name, message })
            if strict_f32(&argv[3]) == StrictNumber::NotANumber =>
        {
            return Err(format!("larmorx: {name}: {message}"));
        }
        Err(_) => {
            if strict_f32(&argv[3]) == StrictNumber::NotANumber {
                number = not_a_number(&argv[3], notices)?;
            }
            None
        }
    };
    let mut data = Vec::with_capacity(n * first[0].len());
    for (c, image) in first.iter().enumerate() {
        let operand = match &second {
            Some(s) => Operand::Image {
                data: &s[c].data,
                size: s[c].size(),
            },
            None => Operand::Scalar(number),
        };
        let (product, more) = multiply_images(
            &image.data,
            image.size(),
            operand,
            n_threads,
            notices.mode(),
        )
        .map_err(|e| format!("larmorx: MultiplyImages: {e}"))?;
        if c == 0 {
            notices.extend(more);
        }
        data.extend(product);
    }
    let output = AntsImage {
        data,
        geometry: first[0].geometry.clone(),
        meta: Default::default(),
    };
    store
        .save_components(
            &argv[4],
            &output.into(),
            n,
            ItkComponents::Vector,
            Writing::plain(n_threads),
            notices,
        )
        .map_err(|e| format!("larmorx: cannot write '{}': {e}", argv[4]))
}

/// ANTS-27: a second argument that is neither a readable image nor a number. ANTs multiplies by
/// `atof` of the name.
fn not_a_number(name: &str, notices: &mut Notices) -> Result<f32, String> {
    let value = atof(name) as f32;
    if notices.fix() {
        notices.add(
            &defects::ANTS_27,
            format!(
                "'{name}' is neither a readable image nor a number: an error; ANTs multiplies by \
                 {value}"
            ),
        );
        return Err(format!(
            "larmorx: MultiplyImages: cannot read '{name}' as an image, and it is not a number \
             ({}=reproduce multiplies by {value}, as ANTs does)",
            defects::ENV
        ));
    }
    notices.add(
        &defects::ANTS_27,
        format!(
            "'{name}' is neither a readable image nor a number: multiplied by {value}, as ANTs does"
        ),
    );
    Ok(value)
}
