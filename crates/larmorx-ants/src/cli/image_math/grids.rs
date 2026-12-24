// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on image grids and headers on the command line
//! (`ImageMath_Templates.hxx`, ANTs v2.6.5); the computations are in
//! [`crate::image_math::grids`].

use larmorx_core::IndexFloor;
use larmorx_core::defects;
use larmorx_io::nifti::itk::ItkGeometry;

use super::{Context, OpError, Operation};
use crate::cli::cstd::{format_g, from_string_f32};
use crate::image::{AntsImage, x86_to_i32, x86_to_i64};
use crate::image_math::grids::{self, Projection, TriPlanarOptions};
use crate::resample::resample_translated;

const ALL: &[usize] = &[2, 3, 4];

macro_rules! op {
    ($name:literal, $dims:expr, $run:ident, $usage:literal) => {
        Operation {
            name: $name,
            dims: $dims,
            usage: $usage,
            run: $run,
        }
    };
}

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    op!("mresample", ALL, run_mresample, "mresample Image1 Image2 : Image2 stretched over Image1's extent and resampled to its grid"),
    op!("ExtractSlice", ALL, run_extract_slice, "ExtractSlice volume.nii.gz slicetoextract : Extracts slice number from last dimension of volume (2,3,4) dimensions"),
    op!("SetTimeSpacing", ALL, run_set_time_spacing, "SetTimeSpacing Image {spacing=1} : the spacing of the last axis"),
    op!("ClosestSimplifiedHeaderMatrix", ALL, run_simplified_header, "ClosestSimplifiedHeaderMatrix Image : the direction rounded to -1, 0 and 1, the origin to two decimals"),
    op!("CoordinateComponentImages", ALL, run_coordinates, "CoordinateComponentImages domainImage : the physical coordinates of the voxels, one image per axis (outputPrefix0.nii.gz, ...)"),
    op!("MakeImage", ALL, run_make_image, "MakeImage SizeX SizeY {SizeZ} {SizeT} : an image of zeros"),
    op!("stack", ALL, run_stack, "stack Image1 Image2 ... : the images one after the other along the last axis (their headers must match)"),
    op!("stack2", ALL, run_stack2, "stack2 Image1 Image2 : Will put these 2 images in the same volume"),
    op!("TileImages", &[2], run_tile, "TileImages NumColumns ImageList* : Assume images are the same size"),
    op!("TriPlanarView", &[3, 4], run_tri_planar, "TriPlanarView Image {PercentageToClampLowIntensity=0.1} {PercentageToClampHiIntensity=0.1} {x-slice} {y-slice} {z-slice}"),
    op!("Project", ALL, run_project, "Project Image1.ext axis-a which-projection : Project an image along axis a, which-projection=0(sum, 1=max, 2=min)"),
    op!("Translate", ALL, run_translate, "Translate InImage.ext x [ y z ]"),
    op!("CenterImage2inImage1", ALL, run_center, "CenterImage2inImage1 Image1 Image2 : Image2 with its centre of mass in the middle of Image1's grid"),
    op!("ReplicateImage", ALL, run_replicate, "ReplicateImage in3D.nii.gz nreplications time-spacing time-origin : replicate a ND image to ND+1 dimensions"),
    op!("ShiftImageSlicesInTime", ALL, run_shift, "ShiftImageSlicesInTime image.nii.gz {shift-amount=1} {shift-dim=last-dim} : the slices moved, wrapping around"),
    op!("ConvertVectorToImage", ALL, run_vector_to_image, "ConvertVectorToImage Mask.nii.gz vector.nii.gz : the vector contains image content extracted from a mask - here the vector is returned to its spatial origins as image content"),
    op!("ConvertImageToFile", ALL, run_image_to_file, "ConvertImageToFile imagevalues.nii.gz {Optional-ImageMask.nii.gz} : will write voxel values to a file"),
];

/// ITK's refusal of a spacing that is not positive (`ImageBase::SetSpacing` throws).
pub(super) fn check_spacing(op: &str, spacing: f64) -> Result<(), OpError> {
    if spacing <= 0.0 {
        let kind = if spacing == 0.0 {
            "Zero-valued"
        } else {
            "Negative"
        };
        return Err(OpError::crash(format!(
            "larmorx: {op}: {kind} spacing is not supported and may result in undefined behavior. (ANTs aborts: ITK throws)"
        )));
    }
    Ok(())
}

/// `mresample`: `ImageMath d out mresample image1 image2`: the second image, its voxels
/// stretched to fill the first's extent from the same corner, resampled linearly to the
/// first's grid; beyond it, the first image's first voxel.
fn run_mresample(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.arg(5).unwrap_or("").to_owned();
    if from_string_f32(&fn2).is_number {
        // ANTs goes on to its arithmetic, where no branch is mresample's: a result of 0.
        let image1: AntsImage<f32> = ctx.read(&fn1)?;
        if ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_176,
                "mresample with a number: an error; ANTs writes an image of zeros",
            );
            return Err(OpError::crash(
                "larmorx: mresample needs a second image, not a number",
            ));
        }
        ctx.notices.add(
            &defects::ANTS_176,
            "mresample with a number writes an image of zeros, as in ANTs",
        );
        let zeros = vec![0.0f32; image1.len()];
        ctx.write_if_long(&output, image1.derived(zeros))?;
        return Ok(());
    }
    let image2: AntsImage<f32> = ctx.read(&fn2)?;
    let image1: AntsImage<f32> = ctx.read(&fn1)?;
    let mut stretched = image1.geometry.clone();
    stretched.size = image2.size().to_vec();
    for k in 0..ctx.dim {
        stretched.spacing[k] =
            image1.geometry.spacing[k] * image1.size()[k] as f64 / image2.size()[k] as f64;
    }
    let floor = IndexFloor::new(ctx.notices.mode());
    let data = crate::resample::resample_identity(
        &image2.data,
        &stretched,
        &image1.geometry,
        &larmorx_interp::Interpolation::Linear,
        image1.data[0],
        <f32 as crate::image::Pixel>::from_f64_bounded,
        &floor,
        ctx.n_threads,
    )
    .map_err(|e| OpError::crash(format!("larmorx: mresample: {e}")))?;
    floor.notice(&mut ctx.notices, "output voxels");
    ctx.write(&output, image1.derived(data))?;
    Ok(())
}

/// `ExtractSlice`: `ImageMath d out ExtractSlice image slice`.
fn run_extract_slice(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let slice = ctx.integer(5)? as u32 as usize;
    if fn1.len() <= 3 && !ctx.fix() {
        return Err(ctx.too_few("an image name of more than 3 characters (ANTS-03)"));
    }
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let n = image.size()[ctx.dim - 1];
    if slice >= n {
        return Err(OpError::Reported {
            message: format!(
                "larmorx: ExtractSlice: slice {slice} of an image with {n} slices (0 to {})",
                n - 1
            ),
            to_stderr: true,
        });
    }
    let out = grids::extract(&image, slice).map_err(|e| collapsed("ExtractSlice", &e))?;
    ctx.write_if_long(&output, out)?;
    Ok(())
}

/// The end of an operation that takes a volume out of an image turned out of its plane.
pub(super) fn collapsed(op: &str, e: &larmorx_image::FilterError) -> OpError {
    OpError::crash(format!("larmorx: {op}: {e} (ANTs aborts: ITK throws)"))
}

/// `SetTimeSpacing`: `ImageMath d out SetTimeSpacing image [spacing=1]`; writes the image it
/// read.
fn run_set_time_spacing(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let spacing = f64::from(ctx.number_or(5, 1.0) as f32);
    let mut image: AntsImage<f32> = ctx.read(&fn1)?;
    check_spacing("SetTimeSpacing", spacing)?;
    image.geometry.spacing[ctx.dim - 1] = spacing;
    ctx.write(&output, image)?;
    Ok(())
}

/// `ClosestSimplifiedHeaderMatrix`: `ImageMath d out ClosestSimplifiedHeaderMatrix image`;
/// writes the image it read with its direction's elements rounded (to no direction in ANTs
/// when the image is turned by 30 to 60 degrees, ANTS-185) and its origin rounded to two
/// decimals (a negative one towards zero in ANTs, ANTS-174).
fn run_simplified_header(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let mut image: AntsImage<f32> = ctx.read(&fn1)?;
    let g = &mut image.geometry;
    let rounded: Vec<Vec<f64>> = g
        .direction
        .iter()
        .map(|row| {
            row.iter()
                .map(|&v| {
                    let r = x86_to_i64(v.abs() + 0.5);
                    (if v < 0.0 { -r } else { r }) as f64
                })
                .collect()
        })
        .collect();
    // ANTS-185: between 30 and 60 degrees two elements of a row round to 1.
    let nearest = grids::nearest_axes(&g.direction);
    if rounded != nearest {
        ctx.notices.add(
            &defects::ANTS_185,
            if ctx.notices.fix() {
                format!("the direction becomes {nearest:?}, the nearest axes; ANTs gives {rounded:?}, which is no direction")
            } else {
                format!("the direction becomes {rounded:?}, as in ANTs, which is no direction")
            },
        );
    }
    let direction = if ctx.notices.fix() { nearest } else { rounded };
    if crate::image::vnl_determinant(&direction) == 0.0 {
        return Err(OpError::crash(
            "larmorx: ClosestSimplifiedHeaderMatrix: Bad direction, determinant is 0. (ANTs aborts: ITK throws)",
        ));
    }
    // `SetDirection` changes the elements that compare unequal: a −0 stays one.
    for (v, new) in g
        .direction
        .iter_mut()
        .flatten()
        .zip(direction.iter().flatten())
    {
        if *v != *new {
            *v = *new;
        }
    }
    let ants: Vec<f64> = g
        .origin
        .iter()
        .map(|o| f64::from(x86_to_i32(o * 100.0 + 0.5)) / 100.0)
        .collect();
    let own: Vec<f64> = g
        .origin
        .iter()
        .map(|o| (o * 100.0).round() / 100.0 + 0.0)
        .collect();
    // Compared as NIfTI's header holds them.
    if ants.iter().zip(&own).any(|(a, b)| *a as f32 != *b as f32) {
        ctx.notices.add(
            &defects::ANTS_174,
            if ctx.notices.fix() {
                format!("the origin is rounded to {own:?}; ANTs gives {ants:?}")
            } else {
                format!("the origin is rounded to {ants:?}, as in ANTs ({own:?} is nearer)")
            },
        );
    }
    let origin = if ctx.fix() { own } else { ants };
    if image.geometry.origin != origin {
        image.geometry.origin = origin;
    }
    ctx.write(&output, image)?;
    Ok(())
}

/// `CoordinateComponentImages`: `ImageMath d prefix CoordinateComponentImages image`: writes
/// `prefix0.nii.gz` and so on.
fn run_coordinates(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let prefix = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let image: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    for (k, out) in grids::coordinates(&image, ctx.n_threads)?
        .into_iter()
        .enumerate()
    {
        ctx.write(&format!("{prefix}{k}.nii.gz"), out)?;
    }
    Ok(())
}

/// `MakeImage`: `ImageMath d out MakeImage x y [z] [t]`: zeros, spacing 1, origin 0. A size
/// that is missing is 0 in ANTs, and ITK cannot write such an image.
fn run_make_image(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let mut size = Vec::with_capacity(ctx.dim);
    for k in 0..ctx.dim {
        let n = ctx.integer_or(4 + k, 0)?;
        size.push(usize::try_from(n).unwrap_or(0));
    }
    let voxels = size.iter().try_fold(1usize, |a, &n| a.checked_mul(n));
    let Some(voxels @ 1..) = voxels else {
        return Err(OpError::crash(format!(
            "larmorx: MakeImage: sizes {size:?}: it needs {} positive sizes (ANTs aborts: it cannot allocate or write the image)",
            ctx.dim
        )));
    };
    let data = larmorx_core::alloc::filled(voxels, 0.0f32)
        .map_err(|e| OpError::crash(format!("larmorx: MakeImage: {e}")))?;
    let image = AntsImage {
        data,
        geometry: grids::default_geometry(&size),
        meta: Default::default(),
    };
    ctx.write(&output, image)?;
    Ok(())
}

/// `StackImage`: `ImageMath d out stack image1 image2...`; images whose headers do not match
/// the first's end it silently in ANTs (exit 0, ANTS-04).
fn run_stack(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let names: Vec<String> = ctx.argv[4..].to_vec();
    let mut stack: AntsImage<f32> = ctx.read(&names[0])?;
    for name in &names[1..] {
        let image: AntsImage<f32> = ctx.read(name)?;
        if let Some(why) = grids::stack_mismatch(&stack.geometry, &image.geometry) {
            return Err(OpError::Reported {
                message: format!("larmorx: stack: {why} ('{name}')"),
                to_stderr: true,
            });
        }
        grids::stack_on(&mut stack, &image);
    }
    stack.meta = Default::default(); // a new image
    ctx.write(&output, stack)?;
    Ok(())
}

/// `Stack2Images`: `ImageMath d out stack2 image1 image2`.
fn run_stack2(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let (fn1, fn2) = (ctx.required(4)?.to_owned(), ctx.required(5)?.to_owned());
    let images: [AntsImage<f32>; 2] =
        [ctx.read_long_required(&fn1)?, ctx.read_long_required(&fn2)?];
    let (out, notices) = grids::tile_along_last(&images, ctx.notices.mode());
    ctx.notices.extend(notices);
    ctx.write(&output, out)?;
    Ok(())
}

/// `TileImages`: `ImageMath 2 out TileImages columns image1 image2...`; prints the argument
/// number of the image that set the largest size last, and that size.
fn run_tile(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let columns = ctx.integer(4)?;
    let names: Vec<String> = ctx.argv[5..].to_vec();
    if names.is_empty() {
        return Err(OpError::crash(
            "larmorx: TileImages needs at least one image (ANTs crashes here: it uses the null image)",
        ));
    }
    let Ok(columns @ 1..) = usize::try_from(columns) else {
        return Err(OpError::crash(format!(
            "larmorx: TileImages: {columns} columns (ANTs crashes: it needs at least 1)"
        )));
    };
    let mut images: Vec<AntsImage<f32>> = Vec::with_capacity(names.len());
    for name in &names {
        images.push(ctx.read(name)?);
    }
    let (mut largest, mut size) = (0, [0usize; 2]);
    for (k, image) in images.iter().enumerate() {
        for (s, &n) in size.iter_mut().zip(image.size()) {
            if n > *s {
                *s = n;
                largest = k;
            }
        }
    }
    let _ = writeln!(
        ctx.out,
        " bigimage {} size [{}, {}]",
        largest + 5,
        size[0],
        size[1]
    );
    let geometry: ItkGeometry = images[largest].geometry.clone();
    let (out, notices) = grids::tile(&images, columns, &geometry, ctx.notices.mode());
    ctx.notices.extend(notices);
    ctx.write(&output, out)?;
    Ok(())
}

/// `TriPlanarView`: `ImageMath d out TriPlanarView image [low=0.1] [high=0.1] [x] [y] [z]`.
fn run_tri_planar(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let clamp = [5, 6].map(|i| {
        // 0.1 is a double constant in a float; above 1 it is 1.
        let v = ctx.number_or(i, 0.1) as f32;
        if v > 1.0 { 1.0 } else { v }
    });
    let mut slices = [None; 3];
    for (k, s) in slices.iter_mut().enumerate() {
        if ctx.arg(7 + k).is_some() {
            *s = Some(ctx.integer(7 + k)? as u32);
        }
    }
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let options = TriPlanarOptions { clamp, slices };
    let out = grids::tri_planar(&image, &options, ctx.n_threads)?;
    ctx.write(&output, out)?;
    Ok(())
}

/// `Project`: `ImageMath d out Project image axis which`.
fn run_project(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let axis = ctx.integer(5)? as u32;
    let which = ctx.integer(6)?;
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let which = match which {
        0 => Projection::Sum,
        1 => Projection::Maximum,
        2 => Projection::Minimum,
        other => {
            if ctx.fix() {
                ctx.notices.add(
                    &defects::ANTS_179,
                    format!("projection {other}: an error; ANTs writes nothing and exits 0"),
                );
                return Err(OpError::crash(format!(
                    "larmorx: Project: projection {other} is not 0 (sum), 1 (maximum) or 2 (minimum)"
                )));
            }
            ctx.notices.add(
                &defects::ANTS_179,
                format!("projection {other} writes nothing, as in ANTs"),
            );
            return Ok(());
        }
    };
    let mode = ctx.notices.mode();
    let (out, notices) = grids::project(&image, axis as usize, which, ctx.n_threads, mode)
        .map_err(|e| OpError::crash(format!("larmorx: Project: {e} (ANTs aborts: ITK throws)")))?;
    ctx.notices.extend(notices);
    ctx.write(&output, out)?;
    Ok(())
}

/// `Translate`: `ImageMath d out Translate image x y [z] [t]`: the image resampled linearly on
/// its own grid, each voxel from the position `(x, y, ...)` mm further.
fn run_translate(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < ctx.dim + 4 {
        return Err(ctx.too_few("an image and one translation per axis"));
    }
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let mut offset = Vec::with_capacity(ctx.dim);
    for k in 0..ctx.dim {
        offset.push(ctx.number(5 + k)?);
    }
    let floor = IndexFloor::new(ctx.notices.mode());
    let g = &image.geometry;
    let data = resample_translated(&image.data, g, g, &offset, &floor, ctx.n_threads)
        .map_err(|e| OpError::crash(format!("larmorx: Translate: {e}")))?;
    floor.notice(&mut ctx.notices, "output voxels");
    ctx.write(&output, image.derived(data))?;
    Ok(())
}

/// `CenterImage2inImage1`: `ImageMath d out CenterImage2inImage1 image1 image2`; writes the
/// first image it read, with the second's voxels in it.
fn run_center(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.required(5)?.to_owned();
    let target: AntsImage<f32> = ctx.read_long_required(&fn1)?;
    let image: AntsImage<f32> = ctx.read_long_required(&fn2)?;
    let data = grids::center_on(&target.geometry, &image)?;
    ctx.write(&output, target.with_data(data))?;
    Ok(())
}

/// `ReplicateImage`: `ImageMath d out ReplicateImage image count spacing origin`.
fn run_replicate(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() <= 6 {
        return Err(ctx.too_few("an image, a number of copies, a spacing and an origin"));
    }
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let count = ctx.integer(5)?;
    let spacing = f64::from(ctx.number(6)? as f32);
    let origin = f64::from(ctx.number(7)? as f32);
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    check_spacing("ReplicateImage", spacing)?;
    let Ok(count @ 1..) = usize::try_from(count) else {
        return Err(OpError::crash(format!(
            "larmorx: ReplicateImage: {count} copies (ANTs aborts: it cannot allocate or write the image)"
        )));
    };
    let bytes = image
        .len()
        .checked_mul(count)
        .and_then(|n| n.checked_mul(4));
    if bytes.is_none_or(|b| b > isize::MAX as usize) {
        return Err(OpError::crash(format!(
            "larmorx: ReplicateImage: {count} copies need more memory than there is"
        )));
    }
    ctx.write(&output, grids::replicate(&image, count, spacing, origin))?;
    Ok(())
}

/// `ShiftImageSlicesInTime`: `ImageMath d out ShiftImageSlicesInTime image [shift=1]
/// [axis=last]`. ANTs reads a negative shift as an unsigned number (ANTS-175).
fn run_shift(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let shift = ctx.integer_or(5, 1)?;
    let axis = ctx.integer_or(6, ctx.dim as i32 - 1)?;
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let Some(axis) = usize::try_from(axis).ok().filter(|&a| a < ctx.dim) else {
        return Err(OpError::crash(format!(
            "larmorx: ShiftImageSlicesInTime: axis {axis} of a {}-dimensional image (ANTs writes outside its memory)",
            ctx.dim
        )));
    };
    let n = image.size()[axis] as i64;
    let (own, ants) = (i64::from(shift), i64::from(shift as u32));
    let shift = if ctx.fix() { own } else { ants };
    let out = grids::cyclic_shift(&image, axis, shift, ctx.n_threads)?;
    // The other reading changes nothing in an image that repeats along the axis.
    let other = if ctx.fix() { ants } else { own };
    if own.rem_euclid(n) != ants.rem_euclid(n)
        && grids::cyclic_shift(&image, axis, other, ctx.n_threads)?.data != out.data
    {
        let detail = if ctx.fix() {
            format!(
                "a shift of {own}; ANTs shifts by {} instead",
                ants.rem_euclid(n)
            )
        } else {
            format!(
                "a shift of {own} is one of {}, as in ANTs",
                ants.rem_euclid(n)
            )
        };
        ctx.notices.add(&defects::ANTS_175, detail);
    }
    ctx.write(&output, out)?;
    Ok(())
}

/// `ConvertVectorToImage`: `ImageMath d out ConvertVectorToImage mask vector`: the values of a
/// 2D image, in memory order, in the voxels where the mask is at least 0.5; writes the mask
/// image it read.
fn run_vector_to_image(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.required(5)?.to_owned();
    let mask: AntsImage<f32> = ctx.read(&fn1)?;
    // The vector is a 2D image whatever the dimension.
    let vector =
        crate::image::read_with::<f32, _>(ctx.store, &fn2, 2, ctx.n_threads, &mut ctx.notices)
            .map_err(|e| {
                if let Some(m) = e.ants_message() {
                    let _ = writeln!(ctx.err, "{m}");
                }
                OpError::crash(format!(
                    "larmorx: cannot read image '{fn2}' (ANTs crashes here: it uses the null image)"
                ))
            })?;
    let inside = mask.data.iter().filter(|&&m| m >= 0.5).count();
    if inside > vector.len() {
        ctx.notices.add(
            &defects::ANTS_07,
            "the vector is shorter than the mask: an error; ANTs reads outside it",
        );
        return Err(OpError::crash(format!(
            "larmorx: ConvertVectorToImage: the mask has {inside} voxels, the vector {} values (ANTs reads past them: an error, ANTS-07)",
            vector.len()
        )));
    }
    let mut values = vector.data.iter();
    let data: Vec<f32> = mask
        .data
        .iter()
        .map(|&m| {
            if m >= 0.5 {
                values.next().copied().unwrap_or(0.0)
            } else {
                0.0
            }
        })
        .collect();
    ctx.write(&output, mask.with_data(data))?;
    Ok(())
}

/// `ConvertImageToFile`: `ImageMath d out.txt ConvertImageToFile image [mask]`: the values
/// where the mask is at least 0.5, on one line. ANTs crashes without a mask (ANTS-177).
fn run_image_to_file(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.arg(5).unwrap_or("").to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let mask: Option<AntsImage<f32>> = if fn2.is_empty() {
        if !ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_177,
                "ConvertImageToFile stops without a mask, as in ANTs",
            );
            return Err(OpError::crash(
                "larmorx: ConvertImageToFile: no mask (ANTs crashes here: it uses the null image, ANTS-177)",
            ));
        }
        ctx.notices.add(
            &defects::ANTS_177,
            "every voxel is written; ANTs crashes without a mask",
        );
        None
    } else {
        Some(ctx.read_long_required(&fn2)?)
    };
    let mask = match &mask {
        Some(m) => Some(ctx.aligned(&fn2, m, image.size())?),
        None => None,
    };
    let mut text = String::new();
    for (i, &v) in image.data.iter().enumerate() {
        // `mask < 0.5` leaves a voxel out, so a NaN stays.
        if mask.as_ref().is_none_or(|m| m[i] >= 0.5 || m[i].is_nan()) {
            text.push(' ');
            text.push_str(&format_g(f64::from(v)));
        }
    }
    text.push('\n');
    ctx.write_text(&output, &text)
}
