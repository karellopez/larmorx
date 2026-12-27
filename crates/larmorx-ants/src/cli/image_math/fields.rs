// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on images of vectors on the command line (`ImageMath_Templates.hxx`,
//! ANTs v2.6.5), and how all operations read and write images of several values per voxel; the
//! computations are in [`crate::image_math::fields`].

use larmorx_core::IndexFloor;
use larmorx_core::defects;
use larmorx_io::itk_transform::{ItkTransformParts, Parameters};
use larmorx_io::nifti::itk::{ItkComponents, ItkGeometry, ItkImage};
use larmorx_registration::moments;

use super::grids::check_spacing;
use super::labels::other_size;
use super::{Context, OpError, Operation, null_image};
use crate::cli::cstd::from_string_f32;
use crate::image::{
    AntsImage, INTENT_DISPVECT, ReadError, Writing, component_order, components, convert_voxels,
    converted, default_alpha, geometry_in, load_with, planes,
};
use crate::image_math::fields::{self, Field, Strain};
use crate::image_math::grids::gathered;

const ALL: &[usize] = &[2, 3, 4];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "vm", dims: ALL, usage: "vm VectorImage1 VectorImage2 or a number : multiplied, component by component", run: run_arithmetic },
    Operation { name: "v+", dims: ALL, usage: "v+ VectorImage1 VectorImage2 or a number : added", run: run_arithmetic },
    Operation { name: "v-", dims: ALL, usage: "v- VectorImage1 VectorImage2 or a number : subtracted", run: run_arithmetic },
    Operation { name: "vmresample", dims: ALL, usage: "vmresample VectorImage1 VectorImage2 : the second image stretched over the first's extent and resampled to its grid", run: run_resample },
    Operation { name: "ExtractVectorComponent", dims: ALL, usage: "ExtractVectorComponent VecImage WhichVec : one component of a vector image", run: run_extract_component },
    Operation { name: "ComponentToVector", dims: ALL, usage: "ComponentToVector *components.nii.gz : a vector image from its components", run: run_compose },
    Operation { name: "FuseNImagesIntoNDVectorField", dims: &[3], usage: "FuseNImagesIntoNDVectorField imagex imagey imagez : a vector field from its components", run: run_fuse },
    Operation { name: "SetTimeSpacingWarp", dims: ALL, usage: "SetTimeSpacingWarp Warp.ext tspacing : sets the spacing of the last axis", run: run_set_time_spacing },
    Operation { name: "ReplicateDisplacement", dims: ALL, usage: "ReplicateDisplacement VectorFieldName TimeDims TimeSpacing TimeOrigin : replicate a ND displacement to a ND+1 image", run: run_replicate },
    Operation { name: "InvId", dims: ALL, usage: "InvId VectorFieldName VectorFieldName : how far the second field is from undoing the first (mm)", run: run_inverse_identity },
    Operation { name: "Lipschitz", dims: ALL, usage: "Lipschitz VectorFieldName : the largest stretching of any distance from each voxel", run: run_lipschitz },
    Operation { name: "KinematicTensor", dims: &[2, 3], usage: "KinematicTensor displacementField whichTensor ['d'=DeformationFieldGradient, 'l'=Lagrangian, 'e'=Eulerian, 'rc'=RightCauchyGreen, 'lc'=LeftCauchyGreen, 'rs'=RightStretch, 'ls'=LeftStretch]", run: run_kinematic },
    Operation { name: "ReflectionMatrix", dims: ALL, usage: "ReflectionMatrix image_in axis : an affine transform that reflects about the image's centre of mass", run: run_reflection },
    Operation { name: "MakeAffineTransform", dims: ALL, usage: "MakeAffineTransform 1 : the identity as an affine transform", run: run_identity },
];

/// What a file's voxels become where an operation reads several values per voxel.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Voxel {
    /// `itk::Vector<float, D>`: a scalar image gives the same value in every component.
    Vector,
    /// `itk::SymmetricSecondRankTensor<float, 3>`: 6 values, or the 9 of a matrix.
    Tensor,
    /// `itk::VectorImage<float, D>`: what the file has.
    Channels,
}

impl Context<'_> {
    /// The file `name` as it is stored, or `None` after ANTs' message.
    fn load(&mut self, name: &str) -> Result<Option<ItkImage>, OpError> {
        match load_with(self.store, name, self.n_threads, &mut self.notices) {
            Ok(image) => Ok(Some(image)),
            Err(ReadError::Unsupported { name, message }) => {
                Err(OpError::unsupported(format!("larmorx: {name}: {message}")))
            }
            Err(e) => {
                if let Some(m) = e.ants_message() {
                    let _ = writeln!(self.err, "{m}");
                }
                Ok(None)
            }
        }
    }

    /// `ReadImage` of an image of vectors or tensors: `None` where ANTs leaves the image null.
    pub(super) fn try_read_field(
        &mut self,
        name: &str,
        voxel: Voxel,
    ) -> Result<Option<Field>, OpError> {
        let Some(image) = self.load(name)? else {
            return Ok(None);
        };
        self.field_of(image, name, voxel).map(Some)
    }

    /// [`Context::try_read_field`] for an image the operation then uses unconditionally.
    pub(super) fn read_field(&mut self, name: &str, voxel: Voxel) -> Result<Field, OpError> {
        self.try_read_field(name, voxel)?
            .ok_or_else(|| null_image(name))
    }

    /// `ConvertPixelBuffer` of a read image into the voxels an operation wants.
    ///
    /// **ANTS-216.** ITK makes vectors of any number of values as it makes colours of them: a
    /// scalar image gives the same value in 2 or 3 components, but with an alpha as the last of
    /// 4, and other numbers are cut or multiplied, without a word. By default a scalar image gives
    /// the same value in every component, and another number than the vector's is an error.
    fn field_of(&mut self, image: ItkImage, name: &str, voxel: Voxel) -> Result<Field, OpError> {
        let d = self.dim;
        let found = components(&image);
        let whole: usize = image.geometry.size.iter().product();
        let geometry = geometry_in(&image.geometry, name, d, &mut self.notices)
            .map_err(|e| OpError::crash(e.to_string()))?;
        let one: usize = geometry.size.iter().product();
        let mut order = component_order(&image);
        let wanted = match voxel {
            Voxel::Channels => found,
            Voxel::Vector => d,
            Voxel::Tensor => 6,
        };
        if voxel == Voxel::Tensor && found == 9 {
            // `ConvertTensor9ToTensor6`: the upper triangle of a 3 × 3 matrix.
            order = vec![0, 1, 2, 4, 5, 8];
        } else if voxel == Voxel::Tensor && found != 6 {
            return Err(OpError::crash(format!(
                "larmorx: ImageMath {}: '{name}' has {found} value(s) per voxel, not a tensor's 6 \
                 (ITK: No conversion available from {found} components to: 6 components; ANTs \
                 crashes)",
                self.op()
            )));
        }
        let mut voxels = planes(&image.voxels, whole, one, &order);
        if voxel == Voxel::Vector && found != d {
            if self.fix() && found != 1 {
                self.notices.add(
                    &defects::ANTS_216,
                    format!(
                        "'{name}' has {found} values per voxel, not {d}: an error; ANTs makes \
                         vectors of them as of colours"
                    ),
                );
                return Err(OpError::crash(format!(
                    "larmorx: ImageMath {}: '{name}' has {found} values per voxel, and {d} are \
                     needed (ANTS-216)",
                    self.op()
                )));
            }
            if found != 1 || d == 4 {
                self.notices.add(
                    &defects::ANTS_216,
                    if self.fix() {
                        format!(
                            "'{name}' gives its value to all {d} components; ANTs takes the last \
                             one for a colour's alpha"
                        )
                    } else {
                        format!(
                            "the {found} value(s) per voxel of '{name}' become {d} as a colour's, \
                             as in ANTs"
                        )
                    },
                );
            }
            voxels = if self.fix() {
                planes(&voxels, one, one, &vec![0; d])
            } else {
                converted(&voxels, one, found, d, default_alpha(name))
            };
        }
        let mode = self.notices.mode();
        Ok(Field {
            image: AntsImage {
                data: convert_voxels::<f32>(voxels, one * wanted, mode).0,
                geometry,
                meta: image.meta,
            },
            components: wanted,
        })
    }

    /// `ANTs::WriteImage` of an image of several values per voxel.
    pub(super) fn write_field(
        &mut self,
        name: &str,
        field: Field,
        kind: ItkComponents,
    ) -> Result<(), OpError> {
        let how = Writing::compressed(self.n_threads);
        self.write_components(name, field.image, field.components, kind, how)
    }

    /// Writes `image` (its components one after the other) to `name`.
    pub(super) fn write_components<T>(
        &mut self,
        name: &str,
        image: AntsImage<T>,
        components: usize,
        kind: ItkComponents,
        how: Writing,
    ) -> Result<(), OpError>
    where
        crate::image::OutputImage: From<AntsImage<T>>,
    {
        if how.compress && name.len() < 3 && self.notices.reproduce() {
            self.notices.add(
                &defects::ANTS_03,
                format!("nothing is written to '{name}' (ANTs writes no name of fewer than 3 characters)"),
            );
            return Ok(());
        }
        self.store
            .save_components(
                name,
                &image.into(),
                components,
                kind,
                how,
                &mut self.notices,
            )
            .map_err(|e| OpError::crash(format!("larmorx: cannot write '{name}': {e}")))
    }

    /// Writes one linear transform to `name`.
    fn write_transform(&mut self, name: &str, part: ItkTransformParts) -> Result<(), OpError> {
        self.store
            .save_transform(name, &[part], &mut self.notices)
            .map_err(|e| {
                OpError::crash(format!(
                    "larmorx: cannot write '{name}': {e} (ANTs aborts: ITK throws)"
                ))
            })
    }
}

/// `vm`, `v+`, `v-`: `ImageMath d out op vectors1 [vectors2 | number]`.
fn run_arithmetic(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let op = ctx.op().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.arg(5).unwrap_or("").to_owned();
    let number = from_string_f32(&fn2);
    // How many of the two are displacement fields by their files.
    let mut displacements = 0;
    let second = if number.is_number {
        None
    } else if let Some(image) = ctx.load(&fn2)? {
        displacements += usize::from(image.intent_code == INTENT_DISPVECT);
        Some(ctx.field_of(image, &fn2, Voxel::Vector)?)
    } else {
        None
    };
    let image = ctx.load(&fn1)?.ok_or_else(|| null_image(&fn1))?;
    displacements += usize::from(image.intent_code == INTENT_DISPVECT);
    let first = ctx.field_of(image, &fn1, Voxel::Vector)?;
    let (n, d) = (first.voxels(), first.components);
    let mut data = Vec::with_capacity(first.image.data.len());
    for c in 0..d {
        let x = first.component(c);
        let combine = |a: f32, b: f32| match op.as_str() {
            "vm" => a * b,
            "v+" => a + b,
            _ => a - b,
        };
        if number.is_number {
            let b = number.value.unwrap_or(1.0);
            data.extend(x.iter().map(|&a| combine(a, b)));
            continue;
        }
        let Some(second) = &second else {
            return Err(OpError::crash(format!(
                "larmorx: '{fn2}' is neither a number nor a readable image (ANTs crashes here: it uses the null image)"
            )));
        };
        let component = second.scalar(second.component(c).to_vec());
        let y = ctx.aligned(&fn2, &component, first.image.size())?;
        data.extend(x.iter().zip(y.iter()).map(|(&a, &b)| combine(a, b)));
    }
    debug_assert_eq!(data.len(), n * d);
    if op == "vm" && displacements == 2 {
        // Two wrong signs make a right one.
        ctx.notices.withdraw(&defects::ITK_168);
    }
    let out = first.derived(data, d);
    if output.len() == 3 && ctx.notices.reproduce() {
        // `if (outname.length() > 3)`.
        ctx.notices.add(
            &defects::ANTS_03,
            format!("nothing is written to '{output}' (this ImageMath operation writes no name of 3 characters or fewer)"),
        );
        return Ok(());
    }
    ctx.write_field(&output, out, ItkComponents::Vector)
}

/// `vmresample`: `ImageMath d out vmresample vectors1 vectors2`.
///
/// **ANTS-217.** ANTs looks for the name `mresample` here, so `vmresample` meets no branch and
/// writes vectors of zeros. By default it does for vectors what `mresample` does for a scalar
/// image.
fn run_resample(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let fn2 = ctx.arg(5).unwrap_or("").to_owned();
    let number = from_string_f32(&fn2).is_number;
    let second = if number {
        None
    } else {
        Some(ctx.read_field(&fn2, Voxel::Vector)?)
    };
    let first = ctx.read_field(&fn1, Voxel::Vector)?;
    let d = first.components;
    if !ctx.fix() {
        if let Some(second) = &second {
            let size = first.image.size().to_vec();
            let component = second.scalar(second.component(0).to_vec());
            ctx.aligned(&fn2, &component, &size)?;
        }
        ctx.notices.add(
            &defects::ANTS_217,
            "vmresample writes vectors of zeros, as in ANTs",
        );
        let zeros = vec![0.0f32; first.image.data.len()];
        return ctx.write_field(&output, first.derived(zeros, d), ItkComponents::Vector);
    }
    let Some(second) = second else {
        ctx.notices.add(
            &defects::ANTS_217,
            "vmresample with a number: an error; ANTs writes vectors of zeros",
        );
        return Err(OpError::crash(
            "larmorx: vmresample needs a second image, not a number",
        ));
    };
    ctx.notices.add(
        &defects::ANTS_217,
        "the second image is resampled to the first's grid; ANTs writes vectors of zeros",
    );
    let g = &first.image.geometry;
    let mut stretched = g.clone();
    stretched.size = second.image.size().to_vec();
    for k in 0..ctx.dim {
        stretched.spacing[k] = g.spacing[k] * g.size[k] as f64 / second.image.size()[k] as f64;
    }
    let mut data = Vec::with_capacity(first.image.data.len());
    let floor = IndexFloor::new(ctx.notices.mode());
    for c in 0..d {
        data.extend(
            crate::resample::resample_identity(
                second.component(c),
                &stretched,
                g,
                &larmorx_interp::Interpolation::Linear,
                first.component(c)[0],
                <f32 as crate::image::Pixel>::from_f64_bounded,
                &floor,
                ctx.n_threads,
            )
            .map_err(|e| OpError::crash(format!("larmorx: vmresample: {e}")))?,
        );
    }
    floor.notice(&mut ctx.notices, "output values");
    ctx.write_field(&output, first.derived(data, d), ItkComponents::Vector)
}

/// `ExtractVectorComponent`: `ImageMath d out ExtractVectorComponent vectors which`.
fn run_extract_component(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let which = ctx.integer(5)? as u32 as usize;
    let field = ctx.read_field(&name, Voxel::Channels)?;
    if which >= field.components {
        return Err(OpError::Reported {
            message: format!(
                " input image {name} only has {} components ",
                field.components
            ),
            to_stderr: false,
        });
    }
    let out = field.scalar(field.component(which).to_vec());
    ctx.write(&output, out)?;
    Ok(())
}

/// Whether two images occupy the same physical space for ITK's filters of several inputs
/// (`IsCongruentImageGeometry`: the origins and spacings within a millionth of the first
/// spacing, the directions within a millionth).
fn congruent(a: &ItkGeometry, b: &ItkGeometry) -> bool {
    let near = |x: f64, y: f64, tolerance: f64| (x - y).abs() <= tolerance;
    let coordinate = (1.0e-6 * a.spacing[0]).abs();
    (0..a.ndim).all(|i| {
        near(a.origin[i], b.origin[i], coordinate)
            && near(a.spacing[i], b.spacing[i], coordinate)
            && (0..a.ndim).all(|j| near(a.direction[i][j], b.direction[i][j], 1.0e-6))
    })
}

/// `ComponentToVector`: `ImageMath d out ComponentToVector images...` (one of the two operations
/// whose failures ANTs exits with).
fn run_compose(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let names = ctx.argv[4..].to_vec();
    let mut images: Vec<AntsImage<f32>> = Vec::with_capacity(names.len());
    let failed =
        |why: String| OpError::crash(format!("Failed to compose vector image: larmorx: {why}"));
    for (i, name) in names.iter().enumerate() {
        let Some(image) = ctx.try_read(name)? else {
            return Err(failed(format!("Input {i} not set! ('{name}')")));
        };
        images.push(image);
    }
    let first = &images[0];
    for (image, name) in images.iter().zip(&names).skip(1) {
        if !congruent(&first.geometry, &image.geometry) {
            return Err(failed(format!(
                "Inputs do not occupy the same physical space! ('{name}' and '{}')",
                names[0]
            )));
        }
        if image.size() != first.size() {
            return Err(failed(format!(
                "All Inputs must have the same dimensions. ('{name}' {:?}, '{}' {:?})",
                image.size(),
                names[0],
                first.size()
            )));
        }
    }
    let mut data = Vec::with_capacity(first.len() * images.len());
    for image in &images {
        data.extend_from_slice(&image.data);
    }
    let field = Field {
        image: AntsImage {
            data,
            geometry: first.geometry.clone(),
            meta: Default::default(),
        },
        components: images.len(),
    };
    ctx.write_field(&output, field, ItkComponents::Channels)
}

/// `FuseNImagesIntoNDVectorField`: `ImageMath 3 out FuseNImagesIntoNDVectorField x y z`.
fn run_fuse(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let mut images: Vec<AntsImage<f32>> = Vec::with_capacity(ctx.dim);
    let mut names = Vec::with_capacity(ctx.dim);
    for k in 0..ctx.dim {
        let name = ctx.required(4 + k)?.to_owned();
        images.push(ctx.read_long_required(&name)?);
        names.push(name);
    }
    let size = images[0].size().to_vec();
    let mut data = images[0].data.clone();
    for (image, name) in images.iter().zip(&names).skip(1) {
        let component = ctx.aligned(name, image, &size)?;
        data.extend_from_slice(&component);
    }
    let field = Field {
        image: AntsImage {
            data,
            geometry: images[0].geometry.clone(),
            meta: Default::default(),
        },
        components: images.len(),
    };
    ctx.write_field(&output, field, ItkComponents::Vector)
}

/// `SetTimeSpacingWarp`: `ImageMath d out SetTimeSpacingWarp vectors [spacing=1]`; writes the
/// image it read, a displacement field's intent and its direction of the axes kept.
fn run_set_time_spacing(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let spacing = f64::from(ctx.number_or(5, 1.0) as f32);
    let Some(image) = ctx.load(&name)? else {
        return Err(null_image(&name));
    };
    let displacement = image.intent_code == INTENT_DISPVECT;
    let mut field = ctx.field_of(image, &name, Voxel::Vector)?;
    check_spacing("SetTimeSpacingWarp", spacing)?;
    field.image.geometry.spacing[ctx.dim - 1] = spacing;
    let kind = if displacement {
        ItkComponents::Displacement { as_itk: !ctx.fix() }
    } else {
        ItkComponents::Vector
    };
    ctx.write_field(&output, field, kind)
}

/// `ReplicateDisplacement`: `ImageMath d out ReplicateDisplacement vectors n spacing origin`.
///
/// **ANTS-218.** ANTs never sets the vectors' component along the new axis (memory); here it is
/// 0: the field does not move in time.
fn run_replicate(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() <= 6 {
        return Err(
            ctx.too_few("a vector image, a number of replications, a spacing and an origin")
        );
    }
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let count = ctx.integer(5)? as u32 as usize;
    let spacing = f64::from(ctx.number(6)? as f32);
    let origin = f64::from(ctx.number(7)? as f32);
    let field = ctx.read_field(&name, Voxel::Vector)?;
    check_spacing("ReplicateDisplacement", spacing)?;
    if count == 0 {
        return Err(OpError::crash(
            "larmorx: ReplicateDisplacement: no replication (ANTs aborts: an image of no voxel)",
        ));
    }
    let n = field.voxels();
    let mut data = Vec::with_capacity(n * count * (field.components + 1));
    for c in 0..field.components {
        for _ in 0..count {
            data.extend_from_slice(field.component(c));
        }
    }
    data.resize(n * count * (field.components + 1), 0.0);
    let out = Field {
        image: AntsImage {
            data,
            geometry: field.image.geometry.with_axis(count, spacing, origin),
            meta: Default::default(),
        },
        components: field.components + 1,
    };
    ctx.write_field(&output, out, ItkComponents::Vector)
}

/// `InvId`: `ImageMath d out InvId field1 field2`.
fn run_inverse_identity(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let (fn1, fn2) = (ctx.required(4)?.to_owned(), ctx.required(5)?.to_owned());
    let first = ctx.read_field(&fn1, Voxel::Vector)?;
    let second = ctx.read_field(&fn2, Voxel::Vector)?;
    let floor = IndexFloor::new(ctx.notices.mode());
    let error = fields::inverse_identity(&first, &second, &floor, ctx.n_threads)?;
    floor.notice(&mut ctx.notices, "output voxels");
    ctx.write(&output, first.scalar(error))?;
    Ok(())
}

/// `Lipschitz`: `ImageMath d out Lipschitz field`.
fn run_lipschitz(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let field = ctx.read_field(&name, Voxel::Vector)?;
    let largest = fields::lipschitz(&field, ctx.n_threads)?;
    ctx.write_if_long(&output, field.scalar(largest))?;
    Ok(())
}

/// `KinematicTensor`: `ImageMath d out KinematicTensor field which`.
fn run_kinematic(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let field = ctx.read_field(&name, Voxel::Vector)?;
    let word = ctx.required(5)?.to_owned();
    let Some(strain) = Strain::from_name(&word) else {
        return Err(OpError::Reported {
            message: format!(
                "larmorx: KinematicTensor: '{word}' is none of d, l, e, rc, lc, rs and ls"
            ),
            to_stderr: true,
        });
    };
    let mode = ctx.notices.mode();
    let tensors = fields::kinematic_tensor(&field, strain, mode, ctx.n_threads)?;
    ctx.notices.add(
        &defects::ANTS_225,
        if ctx.fix() {
            "the derivatives are along the physical axes, and the tensor is the one named; ANTs takes the image's axes for them, and mixes the tensors up"
        } else {
            "the derivatives are along the image's axes, and some tensors are others than named, as in ANTs"
        },
    );
    let d = field.components;
    let out = field.derived(tensors, d * (d + 1) / 2);
    let how = Writing::plain(ctx.n_threads);
    ctx.write_components(
        &output,
        out.image,
        out.components,
        ItkComponents::SecondRankTensor,
        how,
    )
}

/// An affine transform of `d` dimensions.
fn affine(d: usize, matrix: &[f64], center: &[f64]) -> ItkTransformParts {
    let mut parameters = matrix.to_vec();
    parameters.extend(std::iter::repeat_n(0.0, d));
    ItkTransformParts {
        name: format!("AffineTransform_double_{d}_{d}"),
        parameters: Parameters::F64(parameters),
        fixed_parameters: center.to_vec(),
    }
}

fn identity_matrix(d: usize) -> Vec<f64> {
    (0..d * d)
        .map(|k| if k % (d + 1) == 0 { 1.0 } else { 0.0 })
        .collect()
}

/// `MakeAffineTransform`: `ImageMath d out.mat MakeAffineTransform 1`.
fn run_identity(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let d = ctx.dim;
    ctx.write_transform(&output, affine(d, &identity_matrix(d), &vec![0.0; d]))
}

/// The image's centre of mass (`ImageMomentsCalculator`), 0 where its total is 0.
fn centre<const D: usize>(image: &AntsImage<f32>) -> Result<Vec<f64>, OpError> {
    let space = fields::space::<D>(&image.geometry)?;
    let m0: f64 = image.data.iter().map(|&v| f64::from(v)).sum();
    if m0 == 0.0 {
        return Ok(vec![0.0; D]);
    }
    let image = larmorx_registration::Image::new(space, image.data.clone());
    match moments::compute::<f32, D>(&image) {
        Ok(m) => Ok(m.center_of_gravity.to_vec()),
        Err(moments::MomentsError::ZeroMass(_)) => Ok(vec![0.0; D]),
        Err(e) => Err(OpError::crash(format!("larmorx: ReflectionMatrix: {e}"))),
    }
}

/// `ReflectionMatrix`: `ImageMath d out.mat ReflectionMatrix image axis`.
///
/// **ANTS-219.** An axis the image does not have gives the identity without a word; an error by
/// default.
fn run_reflection(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let axis = ctx.integer(5)? as u32 as usize;
    let d = ctx.dim;
    let image: AntsImage<f32> = ctx.read(&name)?;
    let center = match d {
        2 => centre::<2>(&image),
        3 => centre::<3>(&image),
        _ => centre::<4>(&image),
    }?;
    let mut matrix = identity_matrix(d);
    if axis < d {
        matrix[axis * (d + 1)] = -1.0;
    } else if ctx.fix() {
        ctx.notices.add(
            &defects::ANTS_219,
            "the axis is none of the image's: an error; ANTs writes the identity",
        );
        return Err(OpError::crash(format!(
            "larmorx: ReflectionMatrix: the axis must be 0 to {} (ANTS-219)",
            d - 1
        )));
    } else {
        ctx.notices.add(
            &defects::ANTS_219,
            "the axis is none of the image's: the transform is the identity, as in ANTs",
        );
    }
    ctx.write_transform(&output, affine(d, &matrix, &center))
}

/// The six images of a tensor's elements as one, read at the first one's voxels.
pub(super) fn fused(
    ctx: &mut Context<'_>,
    images: &[AntsImage<f32>],
    names: &[String],
) -> Result<Field, OpError> {
    let size = images[0].size().to_vec();
    let mut data = Vec::with_capacity(images[0].len() * images.len());
    for (image, name) in images.iter().zip(names) {
        if other_size(ctx, name, image.size(), &size)? {
            data.extend(gathered(&image.data, image.size(), &size).0);
        } else {
            data.extend_from_slice(&image.data);
        }
    }
    Ok(Field {
        image: AntsImage {
            data,
            geometry: images[0].geometry.clone(),
            meta: Default::default(),
        },
        components: images.len(),
    })
}
