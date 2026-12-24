// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on diffusion tensors on the command line (`ImageMath_Templates.hxx`,
//! `TensorFunctions` and `SmoothTensorImage`, ANTs v2.6.5); the computations are in
//! [`crate::image_math::tensors`].

use larmorx_core::defects;
use larmorx_io::nifti::itk::ItkComponents;

use super::fields::{Voxel, fused};
use super::{Context, OpError, Operation, null_image};
use crate::cli::cstd::{stof, stoi};
use crate::image::{AntsImage, ReadError, Writing, vnl_determinant};
use crate::image_math::fields::Field;
use crate::image_math::tensors::{self, Computed, Frame, Measure};
use crate::reorient;

const THREE: &[usize] = &[3];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "4DTensorTo3DTensor", dims: THREE, usage: "4DTensorTo3DTensor 4D_DTImage.ext : a tensor image from a 4D image of its upper triangle (6 volumes, or 7 with b0 first)", run: run_from_volumes },
    Operation { name: "ComponentTo3DTensor", dims: THREE, usage: "ComponentTo3DTensor component_image_prefix[xx,xy,xz,yy,yz,zz] extension : a tensor image from its elements' images", run: run_from_elements },
    Operation { name: "FSLTensorToITK", dims: THREE, usage: "FSLTensorToITK 4D_DTImage.ext : a tensor image from FSL's 4D format, mirrored in x where the image's determinant is positive", run: run_from_fsl },
    Operation { name: "ITKTensorToFSL", dims: THREE, usage: "ITKTensorToFSL 3D_DTImage.ext : FSL's 4D format from a tensor image", run: run_to_fsl },
    Operation { name: "ExtractComponentFrom3DTensor", dims: THREE, usage: "ExtractComponentFrom3DTensor dtImage.ext which={xx,xy,xz,yy,yz,zz}", run: run_element },
    Operation { name: "SmoothTensorImage", dims: THREE, usage: "SmoothTensorImage DTImage.ext sigma : the tensors' logarithms smoothed by a Gaussian (mm)", run: run_smooth },
    Operation { name: "TensorColor", dims: THREE, usage: "TensorColor DTImage.ext [mask.ext] : RGB values identifying principal directions", run: run_colour },
    Operation { name: "TensorFA", dims: THREE, usage: "TensorFA DTImage.ext : the fractional anisotropy", run: run_measure },
    Operation { name: "TensorFADenominator", dims: THREE, usage: "TensorFADenominator DTImage.ext", run: run_measure },
    Operation { name: "TensorFANumerator", dims: THREE, usage: "TensorFANumerator DTImage.ext", run: run_measure },
    Operation { name: "TensorIOTest", dims: THREE, usage: "TensorIOTest DTImage.ext : writes the image it read", run: run_copy },
    Operation { name: "TensorMeanDiffusion", dims: THREE, usage: "TensorMeanDiffusion DTImage.ext : Mean of the eigenvalues", run: run_measure },
    Operation { name: "TensorRadialDiffusion", dims: THREE, usage: "TensorRadialDiffusion DTImage.ext : Mean of the two smallest eigenvalues", run: run_measure },
    Operation { name: "TensorAxialDiffusion", dims: THREE, usage: "TensorAxialDiffusion DTImage.ext : Largest eigenvalue", run: run_measure },
    Operation { name: "TensorEigenvalue", dims: THREE, usage: "TensorEigenvalue DTImage.ext WhichInd : a single eigenvalue 0-2, 0 = smallest, 2 = largest", run: run_measure },
    Operation { name: "TensorToVector", dims: THREE, usage: "TensorToVector DTImage.ext WhichVec : one of the principal directions, 2 = largest eigenvalue", run: run_vector },
    Operation { name: "TensorToVectorComponent", dims: THREE, usage: "TensorToVectorComponent DTImage.ext WhichVec : 0 to 2 a component of the principal direction, 3 to 8 an element of the tensor", run: run_vector_component },
    Operation { name: "TensorMask", dims: THREE, usage: "TensorMask DTImage.ext mask.ext [ backgroundMD = 0 ] : tensors outside the mask 0, or isotropic with this diffusivity", run: run_mask },
    Operation { name: "TensorToPhysicalSpace", dims: THREE, usage: "TensorToPhysicalSpace DTImage.ext : from the image's axes to the physical ones", run: run_reframe },
    Operation { name: "TensorToLocalSpace", dims: THREE, usage: "TensorToLocalSpace DTImage.ext : from the physical axes to the image's", run: run_reframe },
    Operation { name: "ValidTensor", dims: THREE, usage: "ValidTensor DTImage.ext : the tensors with their eigenvalues' absolute values", run: run_reframe },
];

/// The end of an operation that ANTs ends by throwing.
fn thrown(ctx: &mut Context<'_>, message: &str) -> OpError {
    let _ = writeln!(ctx.out, "{message}");
    OpError::crash(format!(
        "larmorx: ImageMath {}: nothing is written (ANTs aborts here)",
        ctx.op()
    ))
}

impl Context<'_> {
    /// `ReadTensorImage`: a name of any length is read.
    fn read_tensors(&mut self, name: &str) -> Result<Field, OpError> {
        self.read_field(name, Voxel::Tensor)
    }

    /// `WriteTensorImage(image, name, false)`.
    fn write_tensors(&mut self, name: &str, field: Field) -> Result<(), OpError> {
        let how = Writing::compressed(self.n_threads);
        self.store
            .save_components(
                name,
                &field.image.into(),
                field.components,
                ItkComponents::SecondRankTensor,
                how,
                &mut self.notices,
            )
            .map_err(|e| OpError::crash(format!("larmorx: cannot write '{name}': {e}")))
    }

    /// The optional arguments every operation from `TensorIOTest` on reads before the image: a
    /// number for `which` (2 when it is none: a file's name) and the background's diffusivity.
    fn tensor_arguments(&mut self) -> Result<(u32, f32), OpError> {
        let mut which = 2u32;
        if let Some(text) = self.arg(5) {
            // `std::stoi`, whose `invalid_argument` ANTs catches.
            if let Some(n) = stoi(text) {
                which = n as u32;
            }
        }
        let background = match self.arg(6) {
            None => 0.0,
            Some(text) => stof(text).ok_or_else(|| {
                OpError::crash(format!(
                    "larmorx: ImageMath {}: '{text}' is not a number (ANTs aborts: std::stof throws)",
                    self.op()
                ))
            })?,
        };
        Ok((which, background))
    }

    /// The notices of an operation on every tensor.
    fn tensor_notices<T>(&mut self, c: &Computed<T>) {
        if c.taken_for_background > 0 {
            let n = c.taken_for_background;
            self.notices.add(
                &defects::ANTS_220,
                if self.fix() {
                    format!("{n} tensors along the image's axes, or near 0, are computed; ANTs takes them for background")
                } else {
                    format!("{n} tensors along the image's axes, or near 0, are taken for background, as in ANTs")
                },
            );
        }
        if c.beyond > 0 {
            let n = c.beyond;
            self.notices.add(
                &defects::ANTS_06,
                if self.fix() {
                    format!("{n} colours are clamped to 255; in ANTs they wrap around")
                } else {
                    format!("{n} colours beyond 255 wrap around, as in ANTs")
                },
            );
        }
    }
}

/// The three axes of a 4D image's grid, and its number of volumes.
fn volumes(image: &AntsImage<f32>) -> (larmorx_io::nifti::itk::ItkGeometry, usize) {
    let g = &image.geometry;
    let mut three = crate::image_math::grids::default_geometry(&g.size[..3]);
    three.spacing.copy_from_slice(&g.spacing[..3]);
    three.origin.copy_from_slice(&g.origin[..3]);
    for i in 0..3 {
        three.direction[i].copy_from_slice(&g.direction[i][..3]);
    }
    (three, g.size[3])
}

/// The dimensions ITK's reader finds in the file `name`.
fn dimensions(ctx: &mut Context<'_>, name: &str) -> Result<usize, OpError> {
    match ctx.store.load_geometry(name, &mut ctx.notices) {
        Ok(g) => Ok(g.ndim),
        Err(ReadError::Unsupported { name, message }) => {
            Err(OpError::unsupported(format!("larmorx: {name}: {message}")))
        }
        Err(_) => Err(null_image(name)),
    }
}

/// `4DTensorTo3DTensor`: `ImageMath 3 out 4DTensorTo3DTensor volumes`.
fn run_from_volumes(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let _ = writeln!(
        ctx.out,
        " Convert a 4D tensor to a 3D tensor --- if there are 7 components to the tensor, we throw away the first component b/c its probably b0 "
    );
    let d = dimensions(ctx, &name)?;
    if d != 4 {
        return Err(OpError::Reported {
            message: format!(
                "larmorx: 4DTensorTo3DTensor: '{name}' has {d} dimensions, not 4: nothing is written"
            ),
            to_stderr: true,
        });
    }
    let image = four_dimensional(ctx, &name)?;
    let (geometry, count) = volumes(&image);
    if count != 6 && count != 7 {
        return Err(thrown(
            ctx,
            " This function is only for tensor data. \n Input data should either have six tensor \
             components or seven for b0 followed by the six tensor components. ",
        ));
    }
    let one: usize = geometry.size.iter().product();
    let field = Field {
        image: AntsImage {
            data: image.data[(count - 6) * one..].to_vec(),
            geometry,
            meta: Default::default(),
        },
        components: 6,
    };
    ctx.write_tensors(&output, field)
}

/// `ReadImage<itk::Image<float, 4>>`.
fn four_dimensional(ctx: &mut Context<'_>, name: &str) -> Result<AntsImage<f32>, OpError> {
    let d = std::mem::replace(&mut ctx.dim, 4);
    let image = ctx.read(name);
    ctx.dim = d;
    image
}

/// Whether the direction turns right-handed axes into right-handed ones; ANTs' line when so.
fn mirrors(ctx: &mut Context<'_>, direction: &[Vec<f64>]) -> bool {
    let mirror = vnl_determinant(direction) > 0.0;
    if mirror {
        let _ = writeln!(
            ctx.out,
            " image direction has positive determinant, reflecting tensor coordinate system along x-axis "
        );
    }
    mirror
}

/// `FSLTensorToITK`: `ImageMath 3 out FSLTensorToITK volumes`.
fn run_from_fsl(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    if dimensions(ctx, &name)? != 4 {
        return Err(thrown(
            ctx,
            &format!(" cannot convert --- input image not 4D --- {name}"),
        ));
    }
    let image = four_dimensional(ctx, &name)?;
    let (geometry, count) = volumes(&image);
    if count != 6 {
        return Err(thrown(
            ctx,
            " Input data does not have six components. This function is only for 4D FSL tensors. ",
        ));
    }
    let mirror = mirrors(ctx, &geometry.direction);
    let mut field = Field {
        image: AntsImage {
            data: image.data,
            geometry,
            meta: Default::default(),
        },
        components: 6,
    };
    if mirror {
        field.image.data = tensors::mirrored(&field, ctx.n_threads)?;
    }
    ctx.write_tensors(&output, field)
}

/// `ITKTensorToFSL`: `ImageMath 3 out ITKTensorToFSL tensors`.
///
/// **ANTS-226.** ANTs never sets the fourth coordinate of the output's origin (memory): 0 here.
fn run_to_fsl(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let field = ctx.read_field(&name, Voxel::Tensor)?;
    let geometry = field.image.geometry.clone().with_axis(6, 1.0, 0.0);
    let data = if mirrors(ctx, &field.image.geometry.direction) {
        tensors::mirrored(&field, ctx.n_threads)?
    } else {
        field.image.data
    };
    let image = AntsImage {
        data,
        geometry,
        meta: Default::default(),
    };
    ctx.write(&output, image)?;
    Ok(())
}

const ELEMENTS: [&str; 6] = ["xx", "xy", "xz", "yy", "yz", "zz"];

/// `ComponentTo3DTensor`: `ImageMath 3 out ComponentTo3DTensor prefix [extension=.nii.gz]`.
fn run_from_elements(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let prefix = ctx.required(4)?.to_owned();
    let extension = ctx.arg(5).unwrap_or(".nii.gz").to_owned();
    let names = ELEMENTS.map(|e| format!("{prefix}{e}{extension}"));
    let mut images = Vec::with_capacity(6);
    for name in &names {
        images.push(ctx.read(name)?);
    }
    let field = fused(ctx, &images, &names)?;
    ctx.write_tensors(&output, field)
}

/// `ExtractComponentFrom3DTensor`: `ImageMath 3 out ExtractComponentFrom3DTensor tensors which`.
fn run_element(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let field = ctx.read_field(&name, Voxel::Tensor)?;
    let Some(word) = ctx.arg(5) else {
        return Err(ctx.too_few("a component: xx, xy, xz, yy, yz or zz"));
    };
    let Some(which) = ELEMENTS.iter().position(|e| word.contains(e)) else {
        // ANTs prints no end of line.
        let _ = write!(
            ctx.out,
            "Unrecognized component.  Need to specify xx, xy, xz, yy, yz, or zz"
        );
        return Err(OpError::Reported {
            message: String::new(),
            to_stderr: true,
        });
    };
    let out = field.scalar(field.component(which).to_vec());
    ctx.write(&output, out)?;
    Ok(())
}

/// `SmoothTensorImage`: `ImageMath 3 out SmoothTensorImage tensors sigma`.
fn run_smooth(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let sigma = f64::from(ctx.number(5)? as f32);
    let mut field = ctx.read_tensors(&name)?;
    let _ = writeln!(
        ctx.out,
        "Returning Log(D) for log-euclidean math ops"
    );
    let mode = ctx.notices.mode();
    ctx.notices.add(
        &defects::ANTS_223,
        if mode.fix() {
            "the tensors are smoothed along all three axes; ANTs smooths along the first only"
        } else {
            "the tensors are smoothed along the first axis only, as in ANTs"
        },
    );
    tensors::smooth(&mut field, sigma, mode, ctx.n_threads)
        .map_err(|e| OpError::crash(format!("larmorx: SmoothTensorImage: {e}")))?;
    let _ = writeln!(ctx.out, "Taking Exp(D) before writing");
    let how = Writing::compressed(ctx.n_threads);
    // The filters' output: the image's geometry, no dictionary.
    let out = AntsImage {
        meta: Default::default(),
        ..field.image
    };
    ctx.store
        .save_components(
            &output,
            &out.into(),
            6,
            ItkComponents::SymmetricMatrix,
            how,
            &mut ctx.notices,
        )
        .map_err(|e| OpError::crash(format!("larmorx: cannot write '{output}': {e}")))
}

/// `TensorFA`, `TensorFANumerator`, `TensorFADenominator`, `TensorMeanDiffusion`,
/// `TensorRadialDiffusion`, `TensorAxialDiffusion` and `TensorEigenvalue`:
/// `ImageMath 3 out op tensors [which]`.
fn run_measure(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let op = ctx.op().to_owned();
    let name = ctx.required(4)?.to_owned();
    let (which, _) = ctx.tensor_arguments()?;
    let field = ctx.read_tensors(&name)?;
    let what = match op.as_str() {
        "TensorFA" => Measure::Anisotropy,
        "TensorFANumerator" => Measure::Numerator,
        "TensorFADenominator" => Measure::Denominator,
        "TensorMeanDiffusion" => Measure::Mean,
        "TensorRadialDiffusion" => Measure::Radial,
        "TensorAxialDiffusion" => Measure::Eigenvalue(2),
        _ => {
            check_which(ctx, which, 3)?;
            // `GetTensorADC(tensor, 3 + which)`, an unsigned sum: 0 to 2 are other measures.
            match which.wrapping_add(3) {
                0 | 1 => Measure::Mean,
                2 => Measure::Radial,
                k @ 3..=5 => Measure::Eigenvalue(k as usize - 3),
                _ => Measure::MeanEigenvalue,
            }
        }
    };
    let c = tensors::measure(&field, what, ctx.notices.mode(), ctx.n_threads)?;
    ctx.tensor_notices(&c);
    ctx.write(&output, field.scalar(c.data))?;
    Ok(())
}

/// ANTS-224: a rank or an element beyond the operation's: an error by default.
fn check_which(ctx: &mut Context<'_>, which: u32, count: u32) -> Result<(), OpError> {
    if which < count {
        return Ok(());
    }
    let given = which as i32;
    if ctx.fix() {
        ctx.notices.add(
            &defects::ANTS_224,
            format!("{given} is none of 0 to {}: an error; ANTs computes another number, or reads memory", count - 1),
        );
        return Err(OpError::crash(format!(
            "larmorx: ImageMath {}: {given} is not between 0 and {} (ANTS-224)",
            ctx.op(),
            count - 1
        )));
    }
    ctx.notices.add(
        &defects::ANTS_224,
        format!("{given} is none of 0 to {}: another number is computed, as in ANTs", count - 1),
    );
    Ok(())
}

/// ANTs reads a column that is not there.
fn no_vector(ctx: &Context<'_>, which: u32) -> OpError {
    OpError::crash(format!(
        "larmorx: ImageMath {}: there is no eigenvector {} (ANTs reads memory here, ANTS-224)",
        ctx.op(),
        which as i32
    ))
}

/// `TensorToVector`: `ImageMath 3 out TensorToVector tensors [which=2]`.
fn run_vector(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let (which, _) = ctx.tensor_arguments()?;
    let field = ctx.read_tensors(&name)?;
    if which > 2 {
        check_which(ctx, which, 3)?;
        return Err(no_vector(ctx, which));
    }
    let c = tensors::eigenvectors(&field, which as usize, ctx.notices.mode(), ctx.n_threads)?;
    ctx.tensor_notices(&c);
    ctx.write_field(&output, field.derived(c.data, 3), ItkComponents::Vector)
}

/// `TensorToVectorComponent`: `ImageMath 3 out TensorToVectorComponent tensors [which=2]`.
fn run_vector_component(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let (which, _) = ctx.tensor_arguments()?;
    let field = ctx.read_tensors(&name)?;
    let out = match which {
        0..=2 => {
            let c = tensors::eigenvectors(&field, 2, ctx.notices.mode(), ctx.n_threads)?;
            ctx.tensor_notices(&c);
            let n = field.voxels();
            c.data[which as usize * n..(which as usize + 1) * n].to_vec()
        }
        3..=8 => field.component(which as usize - 3).to_vec(),
        _ => {
            check_which(ctx, which, 9)?;
            return Err(no_vector(ctx, which));
        }
    };
    ctx.write(&output, field.scalar(out))?;
    Ok(())
}

/// A mask on the tensors' grid.
fn mask_of(ctx: &mut Context<'_>, field: &Field) -> Result<Vec<f32>, OpError> {
    let name = ctx.required(5)?.to_owned();
    let mask: AntsImage<f32> = ctx.read(&name)?;
    Ok(ctx
        .aligned(&name, &mask, field.image.size())?
        .into_owned())
}

/// `TensorColor`: `ImageMath 3 out TensorColor tensors [mask]`: an image of RGB bytes.
fn run_colour(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    ctx.tensor_arguments()?;
    let field = ctx.read_tensors(&name)?;
    let mask = if ctx.argc() > 5 {
        Some(mask_of(ctx, &field)?)
    } else {
        None
    };
    let c = tensors::colours(&field, mask.as_deref(), ctx.notices.mode(), ctx.n_threads)?;
    ctx.tensor_notices(&c);
    let image = AntsImage {
        data: c.data,
        geometry: field.image.geometry.clone(),
        meta: Default::default(),
    };
    let how = Writing::plain(ctx.n_threads);
    ctx.write_components(&output, image, 3, ItkComponents::Rgb, how)
}

/// `TensorIOTest`: `ImageMath 3 out TensorIOTest tensors`.
fn run_copy(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    ctx.tensor_arguments()?;
    let field = ctx.read_tensors(&name)?;
    ctx.write_tensors(&output, field)
}

/// `TensorMask`: `ImageMath 3 out TensorMask tensors mask [backgroundMD=0]`.
fn run_mask(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let (_, background) = ctx.tensor_arguments()?;
    let field = ctx.read_tensors(&name)?;
    let mask = mask_of(ctx, &field)?;
    let background = if background > 0.0 { background } else { 0.0 };
    let mut data = field.image.data.clone();
    for (c, plane) in data.chunks_mut(mask.len()).enumerate() {
        let outside = if matches!(c, 0 | 3 | 5) {
            background
        } else {
            0.0
        };
        for (v, &m) in plane.iter_mut().zip(&mask) {
            if m.is_nan() || m <= 0.0 {
                *v = outside;
            }
        }
    }
    ctx.write_tensors(&output, field.derived(data, 6))
}

/// `TensorToPhysicalSpace`, `TensorToLocalSpace`, `ValidTensor`: `ImageMath 3 out op tensors`.
fn run_reframe(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let op = ctx.op().to_owned();
    let name = ctx.required(4)?.to_owned();
    ctx.tensor_arguments()?;
    let field = ctx.read_tensors(&name)?;
    let space = crate::image_math::fields::space::<3>(&field.image.geometry)?;
    let frame = match op.as_str() {
        "TensorToPhysicalSpace" => Frame::Physical(space.direction),
        "TensorToLocalSpace" => Frame::Local(space.inverse_direction),
        _ => Frame::Same,
    };
    let mode = ctx.notices.mode();
    let out = tensors::reframed(&field, frame, mode, ctx.n_threads)?;
    let (defect, fixed, kept) = if frame == Frame::Same {
        (
            &defects::ANTS_222,
            "the tensors have their eigenvalues' absolute values; ANTs writes zeros",
            "every tensor is 0, as in ANTs",
        )
    } else {
        (
            &defects::ANTS_221,
            "the tensors are turned with the image's axes; ANTs turns their matrices' columns for their eigenvectors",
            "the tensors' columns are turned for their eigenvectors, as in ANTs",
        )
    };
    let other = tensors::reframed(
        &field,
        frame,
        if mode.fix() {
            larmorx_core::UpstreamDefects::Reproduce
        } else {
            larmorx_core::UpstreamDefects::Fix
        },
        ctx.n_threads,
    )?;
    let far = |a: f32, b: f32| (a - b).abs() > 1.0e-4 * (a.abs() + b.abs());
    if out.iter().zip(&other).any(|(&a, &b)| far(a, b)) {
        ctx.notices
            .add(defect, if mode.fix() { fixed } else { kept });
    }
    ctx.write_tensors(&output, field.derived(out, reorient::TENSOR))
}
