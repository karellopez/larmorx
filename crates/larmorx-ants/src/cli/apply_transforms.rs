// SPDX-License-Identifier: Apache-2.0
//! `antsApplyTransforms` with its original arguments (ANTs v2.6.5,
//! `Examples/antsApplyTransforms.cxx`), in 2, 3 and 4 dimensions, double and `--float 1`.
//!
//! - **Input kinds** (`-e`): scalar images, vector images (`vector`, `physical-vector`), 3D
//!   diffusion tensors, time series (also `--time-index`), multichannel and five-dimensional
//!   images; every interpolator (`-n`) and output type (`-u`).
//! - **Transforms** (`-t`): files (inverted with `[file,1]`), `identity`, and transforms made
//!   from two images (`[fixed,moving,feature]`: [`super::transforms`]).
//! - **Outputs** (`-o`): the resampled image, `Linear[file,<invert>]` (the chain collapsed to
//!   one affine transform), `CompositeTransform[file]` (the chain as ANTs holds it) and
//!   `DisplacementField[file]` (or `[file,1]`: the chain as a displacement field on the
//!   reference grid), in ITK's text, MATLAB and HDF5 transform formats and as NIfTI vector
//!   images. Not supported (an error says so): MINC transform files (`.xfm`).
//!
//! The options are read, checked and converted in ANTs' order, with its messages on its streams
//! under `--verbose 1`; larmorx explains an error on standard error without it too, where ANTs
//! says nothing (ANTS-45).
//!
//! **Resampling.** 3D images go through [`crate::apply_transforms`], 2D and 4D ones through
//! [`crate::apply_transforms_nd`]. Every kind is a set of images on one grid: the volumes of a
//! series, the channels or components of a voxel, the six elements of a tensor (its matrix
//! logarithm); all of them share the reference's points mapped once. Vectors and tensors are
//! then turned by the chain ([`crate::reorient`]).
//!
//! **Transform outputs** ([`crate::transform_output`]) follow `antsApplyTransforms.cxx`: the
//! chain is built as `GetCompositeTransformFromParserOption` builds it (an identity
//! `MatrixOffsetTransformBase` is added when it has no parameters), each transform keeping the
//! class ITK reads it as, an inverted one the class ITK's `GetInverseTransform` makes
//! ([`larmorx_transform::itk_object`]). An input image, when given, is read but not resampled:
//! ANTs resamples it and discards the result.
//!
//! `--float 1` computes in single precision exactly as ANTs' float pipeline does
//! ([`crate::apply_transforms`]): the input is read as float, text transforms are read in
//! float, and the output defaults to float.
//!
//! **Upstream defects (D13).** By default larmorx refuses an unknown `-u` type, honours
//! `MultiLabel[sigma,alpha]`'s alpha and `GenericLabel[interpolator]`'s interpolator (Linear
//! or NearestNeighbor; ANTS-33), clamps `-u` integer outputs to their range (ANTS-06), turns
//! vectors and tensors by the chain in the order of the mapping (ANTS-187, ITK-120), resamples
//! every volume of a five-dimensional image in every dimension (ANTS-188), writes a tensor
//! image in the type `-u` names (ANTS-189), refuses a file that is not of the kind `-e` says
//! (ANTS-190), and corrects ITK-01, ITK-10 and ITK-35 ([`crate::apply_transforms`]). With
//! `LARMORX_UPSTREAM_DEFECTS=reproduce` ([`main_with`]) each of them behaves as in ANTs.
//! Defects met are reported on standard error (`larmorx: upstream-defect ...`).

use std::io::Write;
use std::path::Path;

use larmorx_core::array::DynArray;
use larmorx_core::cli::Overrides;
use larmorx_core::defects::{self, EXIT_BAD_MODE, Notices, UpstreamDefects};
use larmorx_core::ndarray::{ArrayD, IxDyn, ShapeBuilder};
use larmorx_core::{Grid3, IndexFloor, Precision};
use larmorx_interp::nd::InterpolationNd;
use larmorx_interp::{Interpolation, Window};
use larmorx_io::itk_transform::{Parameters, transform_from_parts, write_itk_transform_parts};
use larmorx_io::nifti::itk::{
    ItkComponents, ItkGeometry, ItkImage, ItkMeta, ItkVoxels, upper_to_lower_order,
};
use larmorx_registration::resample::Interpolator;
use larmorx_registration::transform::{Kind as LinearKind, LinearXfm, Xfm};
use larmorx_registration::{ItkException, Space};
use larmorx_transform::{Transform, TransformChain};

use super::menu::{MenuOption, print_menu};
use super::parser::{self, OptionValue, ParseFailure, Parsed};
use super::transforms::{
    Context, Conv, Exit, convert_pixel, default_alpha, derived_transform, explain_err, explain_out,
    initial_composite, param, queue_of_chain, refuse, xfm_parts,
};
use super::{TransformLoader, itk_threads};
use crate::apply_transforms_nd::{NdProblem, apply_transforms_nd};
use crate::image::{
    AntsImage, FileStore, ImageStore, OutputImage, ReadError, geometry_in, load_with, write_with,
};
use crate::registration::helper::{Compute, Log};
use crate::reorient;
use crate::transform_output::{
    TransformOutput, transform_output, transform_output_nd, with_identity_if_empty,
};
use crate::{ApplyTransformsOptions, OutputType, apply_transforms};

const NAME: &str = "antsApplyTransforms";

const DESCRIPTION: &str = "antsApplyTransforms, applied to an input image, transforms it according to a reference image and a transform (or a set of transforms). The output image is resliced into the space of the reference image. Tensor and vector images are reoriented to preserve the principal directions.\nAs well as applying warps to images, antsApplyTransforms can also compose multiple transforms into a composite transform file, or collapse them into a single affine transform or displacement field.";

/// The options as `antsApplyTransformsInitializeCommandLineOptions` declares them.
const OPTIONS: &[MenuOption] = &[
    MenuOption {
        long: "dimensionality",
        short: Some('d'),
        usage: &["2/3/4"],
        description: "Sets the dimensionality of transforms and scalar inputs.dimensional image.  This will be the same dimension as used in antsRegistration. This does not change for multi-valued inputs, use the -e option for time series and other multi-component images.",
        defaults: &[],
    },
    MenuOption {
        long: "input-image-type",
        short: Some('e'),
        usage: &[
            "0/1/2/3/4/5/6",
            "scalar/vector/tensor/time-series/multichannel/five-dimensional/physical-vector",
        ],
        description: "Option specifying the input image type of scalar (default), vector (spatial vectors in index space), tensor (3D diffusion tensor in index space), time-series, multichannel, five-dimensional, or physical-vector (spatial vectors in ITK LPS+ physical space).  A time-series image is a scalar image defined by an additional dimension for the time component whereas a multi-channel image is a vector image with only spatial dimensions.  Five-dimensional images are e.g., AFNI stats image.",
        defaults: &["0"],
    },
    MenuOption {
        long: "time-index",
        short: None,
        usage: &["<timeIndex>"],
        description: "Time index to extract from time series input (-e 3). This selects a single slice from time series input without reading the entire dataset into memory.",
        defaults: &[],
    },
    MenuOption {
        long: "input",
        short: Some('i'),
        usage: &["inputFileName"],
        description: "Currently, the only input objects supported are image objects.  However, the current framework allows for warping of other objects such as meshes and point sets. ",
        defaults: &[],
    },
    MenuOption {
        long: "reference-image",
        short: Some('r'),
        usage: &["imageFileName"],
        description: "For warping input images, the reference image defines the spacing, origin, size, and direction of the output warped image. ",
        defaults: &[],
    },
    MenuOption {
        long: "output",
        short: Some('o'),
        usage: &[
            "warpedOutputFileName",
            "DisplacementField[compositeDFFileName]",
            "CompositeTransform[compositeTransformFileName]",
            "Linear[collapsedAffine.mat, invert=0]",
            "[collapsedDisplacementField,1]",
        ],
        description: "The default output is the warped input image, resliced into the space of the reference image. Alternatively, one can output the composite transform containing all input transforms, or a collapsed affine or displacement field created from the input transforms. If all input transforms are linear, they can be collapsed and (if boolean is set) inverted, then written to an ITK transform file. If the input transforms contain displacement fields, they can be collapsed into a single displacement field with DisplacementField[collapsedDFFileName]. This replaces the usage '-o [collapsedDFFileName, 1]', which is deprecated but still allowed for backwards compatibility. To write a non-collapsed composite transform, use CompositeTransform[compositeTransform.h5].",
        defaults: &[],
    },
    MenuOption {
        long: "interpolation",
        short: Some('n'),
        usage: &[
            "Linear",
            "NearestNeighbor",
            "MultiLabel[<sigma=imageSpacing>,<alpha=4.0>]",
            "Gaussian[<sigma=imageSpacing>,<alpha=1.0>]",
            "BSpline[<order=3>]",
            "CosineWindowedSinc",
            "WelchWindowedSinc",
            "HammingWindowedSinc",
            "LanczosWindowedSinc",
            "GenericLabel[<interpolator=Linear>]",
        ],
        description: "Several interpolation options are available via ITK. For tensor data, NearestNeighbor or linear interpolation are recommended. The interpolation is done on log-transformed tensors, which reduces interpolation artifacts. Vector data is interpolated component-wise. Vector data that has arbitrary sign (eg, diffusion tensor eigenvectors) should use NearestNeighbor interpolation.",
        defaults: &[],
    },
    MenuOption {
        long: "output-data-type",
        short: Some('u'),
        usage: &[
            "char", "uchar", "short", "int", "float", "double", "default",
        ],
        description: "Output image data type. This is a direct typecast; output values are not rescaled. Default is to use the internal data type (float or double). uchar is unsigned char; others are signed. WARNING: Outputs will be incorrect (overflowed/reinterpreted) if values exceed the range allowed by your choice. Note that some pixel types are not supported by some image formats. e.g. int is not supported by jpg. ",
        defaults: &[],
    },
    MenuOption {
        long: "transform",
        short: Some('t'),
        usage: &["transformFileName", "[transformFileName,useInverse]"],
        description: "Several transform options are supported including all those defined in the ITK library in addition to a deformation field transform.  The ordering of the transformations follows the ordering specified on the command line.  An identity transform is pushed onto the transformation stack. Each new transform encountered on the command line is also pushed onto the transformation stack. Then, to warp the input object, each point comprising the input object is warped first according to the last transform pushed onto the stack followed by the second to last transform, etc. until the last transform encountered which is the identity transform. Also, it should be noted that the inverse transform can be accommodated with the usual caveat that such an inverse must be defined by the specified transform class ",
        defaults: &[],
    },
    MenuOption {
        long: "default-value",
        short: Some('f'),
        usage: &["value"],
        description: "Default voxel value to be used with input images only. Specifies the voxel value when the input point maps outside the output domain. With tensor input images, specifies the default voxel eigenvalues. Default tensor eigenvalues are also are used in voxels where the tensor data is all zero.",
        defaults: &[],
    },
    MenuOption {
        long: "static-cast-for-R",
        short: Some('z'),
        usage: &["value"],
        description: "forces static cast in ReadTransform (for R)",
        defaults: &[],
    },
    MenuOption {
        long: "float",
        short: None,
        usage: &[],
        description: "Use 'float' instead of 'double' for computations.",
        defaults: &["0"],
    },
    MenuOption {
        long: "verbose",
        short: Some('v'),
        usage: &["(0)/1"],
        description: "Verbose output.",
        defaults: &[],
    },
    MenuOption {
        long: "",
        short: Some('h'),
        usage: &[],
        description: "Print the help menu (short version).",
        defaults: &[],
    },
    MenuOption {
        long: "help",
        short: None,
        usage: &[],
        description: "Print the help menu.",
        defaults: &[],
    },
];

const SPECS: &[parser::OptionSpec] = &specs();

const fn specs() -> [parser::OptionSpec; OPTIONS.len()] {
    let mut out = [parser::OptionSpec {
        long: "",
        short: None,
    }; OPTIONS.len()];
    let mut i = 0;
    while i < OPTIONS.len() {
        out[i] = OPTIONS[i].spec();
        i += 1;
    }
    out
}

/// Runs `antsApplyTransforms` with `args`, in the D13 mode of `LARMORX_UPSTREAM_DEFECTS`;
/// returns the exit code.
pub fn main(
    args: &[String],
    loader: &dyn TransformLoader,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    main_given(args, loader, &Overrides::default(), out, err)
}

/// [`main`] with larmorx's own options (`larmorx --n-threads N --upstream-defects MODE ants
/// ...`): each one given wins over the variables it replaces (ITK's thread variables,
/// `LARMORX_UPSTREAM_DEFECTS`).
pub fn main_given(
    args: &[String],
    loader: &dyn TransformLoader,
    given: &Overrides,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    match given.upstream_defects() {
        Ok(mode) => main_with_threads(args, loader, mode, given.n_threads, out, err),
        Err(e) => {
            let _ = writeln!(err, "larmorx: {e}");
            EXIT_BAD_MODE
        }
    }
}

/// [`main`] in the D13 mode `mode`.
pub fn main_with(
    args: &[String],
    loader: &dyn TransformLoader,
    mode: UpstreamDefects,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    main_with_threads(args, loader, mode, None, out, err)
}

/// [`main_with`] on `n_threads` threads (`None`: ITK's default from the environment, as
/// `antsApplyTransforms` reads it). The result never depends on the thread count.
pub fn main_with_threads(
    args: &[String],
    loader: &dyn TransformLoader,
    mode: UpstreamDefects,
    n_threads: Option<usize>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    run(
        args,
        &mut FileStore,
        loader,
        n_threads.unwrap_or_else(itk_threads),
        mode,
        out,
        err,
    )
}

/// [`run`] for in-memory images, transform files read by [`super::FileLoader`]: the Python
/// wrapper's entry point.
pub fn run_store(
    args: &[String],
    store: &mut dyn ImageStore,
    n_threads: usize,
    mode: UpstreamDefects,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    run(args, store, &super::FileLoader, n_threads, mode, out, err)
}

/// Runs `antsApplyTransforms` with images from `store` and transforms from `loader`.
pub fn run(
    args: &[String],
    store: &mut dyn ImageStore,
    loader: &dyn TransformLoader,
    n_threads: usize,
    mode: UpstreamDefects,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut notices = Notices::new(mode);
    let code = {
        let mut log = Log::new(out, err, false);
        log.program = NAME;
        match program(args, store, loader, n_threads, &mut log, &mut notices) {
            Ok(code) | Err(code) => code,
        }
    };
    notices.print(err);
    code
}

/// An ITK exception ANTs does not catch (`antsApplyTransforms` has no `try` around its work: the
/// program ends with an abort): larmorx explains it and ends with exit status 1.
fn thrown(log: &mut Log<'_>, e: &ItkException) -> Exit {
    refuse(log, e.description.trim_end())
}

/// What `-e` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Scalar,
    Vector,
    Tensor,
    TimeSeries,
    Multichannel,
    FiveDimensional,
    PhysicalVector,
}

impl Kind {
    fn parse(name: &str) -> Option<Kind> {
        Some(match name {
            "scalar" | "0" => Kind::Scalar,
            "vector" | "1" => Kind::Vector,
            "tensor" | "2" => Kind::Tensor,
            "time-series" | "3" => Kind::TimeSeries,
            "multichannel" | "4" => Kind::Multichannel,
            "five-dimensional" | "5" => Kind::FiveDimensional,
            "physical-vector" | "6" => Kind::PhysicalVector,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Scalar => "scalar",
            Kind::Vector => "vector",
            Kind::Tensor => "tensor",
            Kind::TimeSeries => "time-series",
            Kind::Multichannel => "multichannel",
            Kind::FiveDimensional => "five-dimensional",
            Kind::PhysicalVector => "physical-vector",
        }
    }

    fn is_vector(self) -> bool {
        matches!(self, Kind::Vector | Kind::PhysicalVector)
    }

    /// The kinds ANTs resamples as the volumes of a series, naming each one.
    fn is_series(self) -> bool {
        matches!(
            self,
            Kind::TimeSeries | Kind::Multichannel | Kind::FiveDimensional
        )
    }
}

/// `antsApplyTransforms`' entry point (`antsApplyTransforms.cxx`, from `Parse` on).
fn program(
    args: &[String],
    store: &mut dyn ImageStore,
    loader: &dyn TransformLoader,
    n_threads: usize,
    log: &mut Log<'_>,
    notices: &mut Notices,
) -> Result<Exit, Exit> {
    let p = match parser::parse_ants(args, SPECS) {
        Ok(p) => p,
        Err(ParseFailure::Regroup(message)) => return Err(refuse(log, message.trim_end())),
        Err(ParseFailure::InvalidFlags(flags)) => {
            for f in flags {
                log.cout(&format!("ERROR:  Invalid flag provided {f}\n"));
            }
            log.cerr("ERROR:  Invalid command line flags found! Aborting execution.\n");
            return Err(1);
        }
    };
    if let Some(v) = p.last("verbose") {
        log.verbose = Conv::bool(&v.name).map_err(|e| thrown(log, &e))?;
    }
    let menu = |log: &mut Log<'_>, short: bool| {
        print_menu(log.out, NAME, DESCRIPTION, OPTIONS, Some(&p), 5, short);
    };
    if args.is_empty() {
        menu(log, false);
        return Err(1);
    }
    for (long, short) in [("help", false), ("", true)] {
        if let Some(h) = p.last(long)
            && Conv::bool(&h.name).map_err(|e| thrown(log, &e))?
        {
            menu(log, short);
            return Ok(0);
        }
    }
    let kind = p
        .last("input-image-type")
        .map_or("0", |v| v.name.as_str())
        .to_owned();
    let dimension = match p.last("dimensionality") {
        Some(v) => Conv::u32(&v.name).map_err(|e| thrown(log, &e))?,
        None => 3,
    };
    let single = match p.last("float") {
        Some(v) => Conv::bool(&v.name).map_err(|e| thrown(log, &e))?,
        None => false,
    };
    log.logger(if single {
        "Using single precision for computations.\n"
    } else {
        "Using double precision for computations.\n"
    });
    let Some(kind) = Kind::parse(&kind) else {
        explain_err(
            log,
            "Unrecognized input image type (cf --input-image-type option).\n",
        );
        return Err(1);
    };
    let output_type = output_type(&p, log, notices)?;
    match (dimension, kind) {
        (2, Kind::Tensor) => {
            explain_err(
                log,
                "antsApplyTransforms is not implemented for 2-D tensor images.\n",
            );
            return Err(1);
        }
        (4, Kind::Tensor | Kind::TimeSeries) => {
            explain_err(
                log,
                if kind == Kind::Tensor {
                    "antsApplyTransforms is not implemented for 4-D tensor images.\n"
                } else {
                    "antsApplyTransforms is not implemented for 4-D + time images.\n"
                },
            );
            notices.add(
                &defects::ANTS_191,
                if notices.fix() {
                    "nothing is written: exit status 1; ANTs ends with exit status 0"
                } else {
                    "nothing is written, and the exit status is 0, as ANTs ends"
                },
            );
            return if notices.fix() { Err(1) } else { Ok(0) };
        }
        (2..=4, _) => {}
        _ => {
            explain_err(log, "Unsupported dimension\n");
            return Err(1);
        }
    }
    let none = None;
    let job = Job {
        ctx: Context {
            p: &p,
            store,
            n_threads,
            env_seed: &none,
            notices,
        },
        loader,
        output_type,
    };
    match (dimension, single) {
        (2, false) => apply::<f64, 2>(job, log, kind),
        (2, true) => apply::<f32, 2>(job, log, kind),
        (3, false) => apply::<f64, 3>(job, log, kind),
        (3, true) => apply::<f32, 3>(job, log, kind),
        (4, false) => apply::<f64, 4>(job, log, kind),
        _ => apply::<f32, 4>(job, log, kind),
    }
}

/// The type `-u` names, `None` for the computation type. ANTS-33: ANTs takes an unknown name
/// for the default type.
fn output_type(
    p: &Parsed,
    log: &mut Log<'_>,
    notices: &mut Notices,
) -> Result<Option<OutputType>, Exit> {
    let Some(v) = p.last("output-data-type") else {
        return Ok(None);
    };
    let name = v.name.to_lowercase();
    if let Some(t) = OutputType::from_name(&name) {
        return Ok(Some(t));
    }
    if name == "default" {
        return Ok(None);
    }
    if notices.fix() {
        notices.add(
            &defects::ANTS_33,
            format!("-u {name}: an error; ANTs writes its default type"),
        );
        return Err(refuse(
            log,
            &format!(
                "unknown output data type '{name}' (-u char, uchar, short, int, float, double or \
                 default; {}=reproduce writes the default type, as ANTs does)",
                defects::ENV
            ),
        ));
    }
    notices.add(
        &defects::ANTS_33,
        format!("-u {name} is unknown: the default type is written, as in ANTs"),
    );
    Ok(None)
}

/// What [`apply`] works with.
struct Job<'a, 'n> {
    ctx: Context<'a, 'n>,
    loader: &'a dyn TransformLoader,
    /// `-u`, `None` for the computation type.
    output_type: Option<OutputType>,
}

/// The images to resample: `volumes` images on one `D`-dimensional grid, one after the other
/// (x fastest).
struct Input<R> {
    voxels: Voxels<R>,
    volumes: usize,
    /// The grid of one image.
    geometry: ItkGeometry,
    /// The geometry of the file's axes beyond the grid's (a series, a five-dimensional image).
    whole: ItkGeometry,
}

/// Voxels as the file holds them, or in the computation type.
enum Voxels<R> {
    Read(ItkVoxels),
    Computed(Vec<R>),
}

impl<R: Compute> Voxels<R> {
    /// The voxels in the computation type (`static_cast`).
    fn into_computed(self) -> Vec<R> {
        match self {
            Voxels::Read(ItkVoxels::F32(v)) => v.into_iter().map(|x| R::r(f64::from(x))).collect(),
            Voxels::Read(ItkVoxels::F64(v)) => v.into_iter().map(R::r).collect(),
            Voxels::Computed(v) => v,
        }
    }
}

/// A read image's components per voxel.
fn components(image: &ItkImage) -> usize {
    let n: usize = image.geometry.size.iter().product();
    image.voxels.len().checked_div(n).unwrap_or(0)
}

const INTENT_SYMMATRIX: i32 = 1005;
const INTENT_DISPVECT: i32 = 1006;
const INTENT_VECTOR: i32 = 1007;

/// The components of `image` in ITK's order: NIfTI stores a symmetric matrix as its lower
/// triangle row by row, ITK holds the upper one.
fn component_order(image: &ItkImage) -> Vec<usize> {
    let n = components(image);
    if image.intent_code == INTENT_SYMMATRIX
        && let Some(stored) = upper_to_lower_order(n)
    {
        let mut order = vec![0; n];
        for (c, &itk) in stored.iter().enumerate() {
            order[itk] = c;
        }
        return order;
    }
    (0..n).collect()
}

/// The planes `order` of `voxels` (each of `n` values), one after the other, keeping the first
/// `keep` values of each.
fn planes(voxels: &ItkVoxels, n: usize, keep: usize, order: &[usize]) -> ItkVoxels {
    fn pick<T: Copy>(v: &[T], n: usize, keep: usize, order: &[usize]) -> Vec<T> {
        let mut out = Vec::with_capacity(keep * order.len());
        for &c in order {
            out.extend_from_slice(&v[c * n..c * n + keep]);
        }
        out
    }
    match voxels {
        ItkVoxels::F32(v) => ItkVoxels::F32(pick(v, n, keep, order)),
        ItkVoxels::F64(v) => ItkVoxels::F64(pick(v, n, keep, order)),
    }
}

/// The first `n` values.
fn truncated(voxels: ItkVoxels, n: usize) -> ItkVoxels {
    match voxels {
        ItkVoxels::F32(mut v) => {
            v.truncate(n);
            ItkVoxels::F32(v)
        }
        ItkVoxels::F64(mut v) => {
            v.truncate(n);
            ItkVoxels::F64(v)
        }
    }
}

/// `ReadImage`'s failure as the program shows it; ANTs goes on without the image and crashes.
fn unread(log: &mut Log<'_>, name: &str, e: &ReadError) -> Exit {
    match e.ants_message() {
        Some(m) => {
            log.cerr(&format!("{m}\n"));
            1
        }
        None => refuse(
            log,
            &format!("'{name}' is not read (ANTs reads no name of fewer than 3 characters)"),
        ),
    }
}

/// The first `dim` axes of a geometry with the rest left out, its direction their submatrix
/// (`ExtractImageFilter` with `SetDirectionCollapseToSubmatrix`; ITK throws for a singular one).
fn collapsed(g: &ItkGeometry, dim: usize) -> Result<ItkGeometry, String> {
    let direction: Vec<Vec<f64>> = g.direction[..dim]
        .iter()
        .map(|r| r[..dim].to_vec())
        .collect();
    if crate::image::vnl_determinant(&direction) == 0.0 {
        return Err("Invalid submatrix extracted for collapsed direction.".into());
    }
    Ok(ItkGeometry {
        ndim: dim,
        size: g.size[..dim].to_vec(),
        spacing: g.spacing[..dim].to_vec(),
        origin: g.origin[..dim].to_vec(),
        direction,
        source: g.source,
        flipped: vec![false; dim],
    })
}

/// A file that is not of the kind `-e` says (ANTS-190): with `fix` an error; with `reproduce` a
/// notice saying what ANTs makes of it.
fn wrong_kind(
    log: &mut Log<'_>,
    notices: &mut Notices,
    name: &str,
    kind: Kind,
    found: &str,
    reproduced: &str,
) -> Result<(), Exit> {
    if notices.fix() {
        notices.add(
            &defects::ANTS_190,
            format!("'{name}' is {found}: refused; ANTs {reproduced}"),
        );
        return Err(refuse(
            log,
            &format!(
                "'{name}' is {found}, not what -e {} reads (-e 0 reads a scalar image, 1 and 6 \
                 vectors, 2 tensors, 3 a time series, 4 channels, 5 a five-dimensional image)",
                kind.name()
            ),
        ));
    }
    notices.add(
        &defects::ANTS_190,
        format!("'{name}' is {found}: as ANTs, larmorx {reproduced}"),
    );
    Ok(())
}

/// What a file holds, in words.
fn described(image: &ItkImage) -> String {
    let c = components(image);
    let what = match (image.intent_code, c) {
        (INTENT_SYMMATRIX, _) => format!("image of symmetric matrices ({c} values per voxel)"),
        (INTENT_VECTOR | INTENT_DISPVECT, _) => format!("image of {c}-component vectors"),
        (_, 1) => "scalar image".to_owned(),
        _ => format!("image of {c} values per voxel"),
    };
    format!("a {}D {what}", image.geometry.ndim)
}

/// Reads the input image as its kind says, printing what ANTs prints.
fn read_input<R: Compute, const D: usize>(
    ctx: &mut Context<'_, '_>,
    log: &mut Log<'_>,
    kind: Kind,
    time_index: Option<usize>,
    default_value: R,
) -> Result<Input<R>, Exit> {
    let name = ctx.p.last("input").expect("checked").name.clone();
    log.logger(&match kind {
        Kind::FiveDimensional => format!("Input 5-dimensional image: {name}\n"),
        Kind::Multichannel => format!("Input multichannel image: {name}\n"),
        Kind::TimeSeries => format!("Input time-series image: {name}\n"),
        Kind::Tensor => format!("Input tensor image: {name}\n"),
        Kind::Scalar => format!("Input scalar image: {name}\n"),
        Kind::Vector | Kind::PhysicalVector => format!("Input vector image: {name}\n"),
    });
    if let (Kind::TimeSeries, Some(t)) = (kind, time_index) {
        log.logger(&format!("Extracting time index: {t}\n"));
    }
    let image =
        load_with(ctx.store, &name, ctx.n_threads, ctx.notices).map_err(|e| match kind {
            Kind::Vector | Kind::PhysicalVector => {
                explain_err(log, &format!("Unable to read vector image {name}\n"));
                unread(log, &name, &e)
            }
            _ => unread(log, &name, &e),
        })?;
    let n: usize = image.geometry.size.iter().product();
    let per_voxel = components(&image);
    let failed = |log: &mut Log<'_>, e: ReadError| unread(log, &name, &e);
    match kind {
        Kind::Scalar => {
            if image.geometry.ndim != D {
                explain_out(
                    log,
                    &format!(
                        "Input image dimension does not match. Expected: {D}, but got: {}\nSee -e \
                         option for available input types.\n",
                        image.geometry.ndim
                    ),
                );
                return Err(1);
            }
            if per_voxel != 1
                || matches!(
                    image.intent_code,
                    INTENT_SYMMATRIX | INTENT_DISPVECT | INTENT_VECTOR
                )
            {
                explain_out(
                    log,
                    "Image pixel type is not scalar.\nSee -e option for available input types.\n",
                );
                return Err(1);
            }
            let geometry =
                geometry_in(&image.geometry, &name, D, ctx.notices).map_err(|e| failed(log, e))?;
            Ok(Input {
                voxels: Voxels::Read(image.voxels),
                volumes: 1,
                whole: geometry.clone(),
                geometry,
            })
        }
        Kind::TimeSeries => {
            if per_voxel != 1 {
                // ITK turns the components of a pixel into one gray value.
                let found = described(&image);
                wrong_kind(
                    log,
                    ctx.notices,
                    &name,
                    kind,
                    &found,
                    "makes one gray value of each voxel's components",
                )?;
            } else if image.geometry.ndim > D + 1 {
                let found = described(&image);
                wrong_kind(
                    log,
                    ctx.notices,
                    &name,
                    kind,
                    &found,
                    &format!("reads its first {}-dimensional block only", D + 1),
                )?;
            }
            let whole = geometry_in(&image.geometry, &name, D + 1, ctx.notices)
                .map_err(|e| failed(log, e))?;
            let geometry = collapsed(&whole, D).map_err(|e| refuse(log, &e))?;
            let voxels = if per_voxel == 1 {
                image.voxels
            } else {
                gray(&image, &name)
            };
            let one: usize = geometry.size.iter().product();
            let frames = whole.size[D];
            let Some(t) = time_index else {
                return Ok(Input {
                    voxels: Voxels::Read(truncated(voxels, one * frames)),
                    volumes: frames,
                    geometry,
                    whole,
                });
            };
            if t >= frames {
                explain_err(
                    log,
                    &format!(
                        "Error: time index to extract is out of range [0, {}]\n",
                        frames - 1
                    ),
                );
                return Err(1);
            }
            let voxels = match voxels {
                ItkVoxels::F32(v) => ItkVoxels::F32(v[t * one..(t + 1) * one].to_vec()),
                ItkVoxels::F64(v) => ItkVoxels::F64(v[t * one..(t + 1) * one].to_vec()),
            };
            Ok(Input {
                voxels: Voxels::Read(voxels),
                volumes: 1,
                whole: geometry.clone(),
                geometry,
            })
        }
        Kind::FiveDimensional => five_dimensional::<R, D>(ctx, log, &name, image),
        Kind::Multichannel => {
            if image.geometry.ndim > D {
                let found = described(&image);
                wrong_kind(
                    log,
                    ctx.notices,
                    &name,
                    kind,
                    &found,
                    &format!("reads its first {D}-dimensional block only"),
                )?;
            }
            let geometry =
                geometry_in(&image.geometry, &name, D, ctx.notices).map_err(|e| failed(log, e))?;
            let one: usize = geometry.size.iter().product();
            let order = component_order(&image);
            Ok(Input {
                voxels: Voxels::Read(planes(&image.voxels, n, one, &order)),
                volumes: per_voxel,
                whole: geometry.clone(),
                geometry,
            })
        }
        Kind::Vector | Kind::PhysicalVector => {
            if image.geometry.ndim > D || per_voxel != D {
                let found = described(&image);
                wrong_kind(
                    log,
                    ctx.notices,
                    &name,
                    kind,
                    &found,
                    "converts its voxels to vectors (as gray, RGB or complex pixels)",
                )?;
            }
            let geometry =
                geometry_in(&image.geometry, &name, D, ctx.notices).map_err(|e| failed(log, e))?;
            let one: usize = geometry.size.iter().product();
            let order = component_order(&image);
            let voxels = planes(&image.voxels, n, one, &order);
            let voxels = if per_voxel == D {
                voxels
            } else {
                converted(&voxels, one, per_voxel, D, default_alpha(&name))
            };
            Ok(Input {
                voxels: Voxels::Read(voxels),
                volumes: D,
                whole: geometry.clone(),
                geometry,
            })
        }
        Kind::Tensor => {
            let order: Vec<usize> = match per_voxel {
                6 => component_order(&image),
                // `ConvertTensor9ToTensor6`: the upper triangle of a 3 × 3 matrix.
                9 => vec![0, 1, 2, 4, 5, 8],
                k => {
                    return Err(refuse(
                        log,
                        &format!(
                            "'{name}' has {k} values per voxel, not the 6 of a tensor (or the 9 of \
                             a 3 x 3 matrix): No conversion available from {k} components to: 6 \
                             components (ANTs crashes)"
                        ),
                    ));
                }
            };
            if image.geometry.ndim > D {
                let found = described(&image);
                wrong_kind(
                    log,
                    ctx.notices,
                    &name,
                    kind,
                    &found,
                    "reads its first 3-dimensional block only",
                )?;
            }
            let geometry =
                geometry_in(&image.geometry, &name, D, ctx.notices).map_err(|e| failed(log, e))?;
            let one: usize = geometry.size.iter().product();
            // ReadTensorImage: the background's diffusivity, then the matrix logarithm.
            let read = Voxels::<R>::Read(planes(&image.voxels, n, one, &order));
            drop(image);
            let mut tensors = read.into_computed();
            larmorx_core::parallel::with_threads(ctx.n_threads, || {
                if default_value.to_f64() > 0.0 {
                    reorient::set_background(&mut tensors, default_value.to_f64());
                }
                reorient::log_tensors(&mut tensors);
            })
            .map_err(|e| refuse(log, &e.to_string()))?;
            log.cout("Returning Log(D) for log-euclidean math ops\n");
            Ok(Input {
                voxels: Voxels::Computed(tensors),
                volumes: reorient::TENSOR,
                whole: geometry.clone(),
                geometry,
            })
        }
    }
}

/// `ConvertPixelBuffer` to one value per voxel of an image of several components.
fn gray(image: &ItkImage, name: &str) -> ItkVoxels {
    let n: usize = image.geometry.size.iter().product();
    let order = component_order(image);
    let v = planes(&image.voxels, n, n, &order);
    converted(&v, n, order.len(), 1, default_alpha(name))
}

/// `ConvertPixelBuffer` from `from` to `to` components per voxel, planar.
fn converted(v: &ItkVoxels, n: usize, from: usize, to: usize, alpha: f64) -> ItkVoxels {
    let at = |i: usize| match v {
        ItkVoxels::F32(v) => f64::from(v[i]),
        ItkVoxels::F64(v) => v[i],
    };
    let mut out = vec![0.0f64; n * to];
    for i in 0..n {
        let x: Vec<f64> = (0..from).map(|c| at(c * n + i)).collect();
        for (c, y) in convert_pixel(&x, to, alpha).into_iter().enumerate() {
            out[c * n + i] = y;
        }
    }
    ItkVoxels::F64(out)
}

/// `ReadImage<Image<T, 5>>` and `ConvertFiveDimensionalImageToTimeSeriesImage` (ANTS-188): each
/// block of the grid's axes over the axes after them. ANTs takes the fifth axis only, writing
/// every volume of the fourth over the one before, and crashes in 2 and 4 dimensions.
fn five_dimensional<R: Compute, const D: usize>(
    ctx: &mut Context<'_, '_>,
    log: &mut Log<'_>,
    name: &str,
    image: ItkImage,
) -> Result<Input<R>, Exit> {
    let kind = Kind::FiveDimensional;
    let per_voxel = components(&image);
    if per_voxel != 1 {
        let found = described(&image);
        wrong_kind(
            log,
            ctx.notices,
            name,
            kind,
            &found,
            "makes one gray value of each voxel's components",
        )?;
    } else if image.geometry.ndim > 5 {
        let found = described(&image);
        wrong_kind(
            log,
            ctx.notices,
            name,
            kind,
            &found,
            "reads its first 5-dimensional block only",
        )?;
    }
    let mut whole =
        geometry_in(&image.geometry, name, 5, ctx.notices).map_err(|e| unread(log, name, &e))?;
    let geometry = collapsed(&whole, D).map_err(|e| refuse(log, &e))?;
    let count: usize = whole.size.iter().product();
    let voxels = truncated(
        if per_voxel == 1 {
            image.voxels
        } else {
            gray(&image, name)
        },
        count,
    );
    let one: usize = geometry.size.iter().product();
    if D == 3 && whole.size[3] == 1 {
        return Ok(Input {
            voxels: Voxels::Read(voxels),
            volumes: whole.size[4],
            geometry,
            whole,
        });
    }
    if ctx.notices.fix() {
        ctx.notices.add(
            &defects::ANTS_188,
            if D == 3 {
                format!(
                    "all {} volumes along the fourth axis of '{name}' are resampled; ANTs keeps \
                     the last one only",
                    whole.size[3]
                )
            } else {
                format!("every {D}-dimensional block of '{name}' is resampled; ANTs crashes")
            },
        );
        return Ok(Input {
            voxels: Voxels::Read(voxels),
            volumes: count / one,
            geometry,
            whole,
        });
    }
    if D != 3 {
        return Err(refuse(
            log,
            &format!(
                "a five-dimensional image with -d {D}: ANTs crashes (it writes outside its \
                 indices, ANTS-188)"
            ),
        ));
    }
    ctx.notices.add(
        &defects::ANTS_188,
        format!(
            "only the last of the {} volumes along the fourth axis of '{name}' is kept, as in ANTs",
            whole.size[3]
        ),
    );
    let last: Vec<usize> = (0..whole.size[4])
        .map(|t| t * whole.size[3] + whole.size[3] - 1)
        .collect();
    whole.size[3] = 1;
    Ok(Input {
        voxels: Voxels::Read(planes(&voxels, one, one, &last)),
        volumes: last.len(),
        geometry,
        whole,
    })
}

/// The interpolator `-n` names (`make_interpolator_snip.tmpl`); Gaussian sigmas default to
/// the input spacing. ANTS-33: ANTs ignores `MultiLabel`'s alpha (always 4) and
/// `GenericLabel`'s interpolator (always linear); larmorx honours them unless reproducing.
fn interpolation<const D: usize>(
    p: &Parsed,
    input_spacing: Option<[f64; D]>,
    log: &mut Log<'_>,
    notices: &mut Notices,
) -> Result<Interpolator<D>, Exit> {
    let default = OptionValue {
        name: "linear".into(),
        parameters: Vec::new(),
    };
    let v = p.last("interpolation").unwrap_or(&default);
    let name = v.name.to_lowercase();
    let sigma = |log: &mut Log<'_>| -> Result<[f64; D], Exit> {
        let Some(spacing) = input_spacing else {
            return Err(refuse(
                log,
                "a Gaussian or MultiLabel interpolator needs an input image (-i) for its default \
                 sigmas; ANTs crashes",
            ));
        };
        let Some(s) = v.parameters.first() else {
            return Ok(spacing);
        };
        let s = Conv::vec_real::<f64>(s).map_err(|e| thrown(log, &e))?;
        match (s.len(), s.first()) {
            (n, _) if n == D => Ok(std::array::from_fn(|d| s[d])),
            (_, Some(&one)) => Ok([one; D]),
            _ => Err(refuse(
                log,
                "an empty sigma (ANTs reads memory it does not own)",
            )),
        }
    };
    let number = |log: &mut Log<'_>, i: usize| -> Result<Option<f64>, Exit> {
        v.parameters
            .get(i)
            .map(|a| Conv::f64(a).map_err(|e| thrown(log, &e)))
            .transpose()
    };
    let sinc = |w: Window| Ok(Interpolator::Other(InterpolationNd::WindowedSinc(w)));
    match name.as_str() {
        "linear" => Ok(Interpolator::Linear),
        "nearestneighbor" => Ok(Interpolator::NearestNeighbor),
        "bspline" => {
            let order = match v.parameters.first() {
                Some(o) => Conv::u32(o).map_err(|e| thrown(log, &e))?,
                None => 3,
            };
            Ok(Interpolator::Other(InterpolationNd::BSpline { order }))
        }
        "gaussian" => Ok(Interpolator::Other(InterpolationNd::Gaussian {
            sigma: sigma(log)?,
            alpha: number(log, 1)?.unwrap_or(1.0),
        })),
        // ANTs reads no alpha for MultiLabel: it is always 4 (ANTS-33).
        "multilabel" => {
            let sigma = sigma(log)?;
            let given = if notices.fix() {
                number(log, 1)?
            } else {
                v.parameters.get(1).map(|a| parser::atof(a))
            };
            let alpha = match given {
                Some(a) if a.to_bits() != 4.0f64.to_bits() => {
                    if notices.fix() {
                        notices.add(
                            &defects::ANTS_33,
                            format!("MultiLabel's alpha is {a}, as given; ANTs always uses 4"),
                        );
                        a
                    } else {
                        notices.add(
                            &defects::ANTS_33,
                            format!("MultiLabel's alpha {a} is ignored: 4, as in ANTs"),
                        );
                        4.0
                    }
                }
                _ => 4.0,
            };
            Ok(Interpolator::Other(InterpolationNd::MultiLabel {
                sigma,
                alpha,
            }))
        }
        "cosinewindowedsinc" => sinc(Window::Cosine),
        "hammingwindowedsinc" => sinc(Window::Hamming),
        "lanczoswindowedsinc" => sinc(Window::Lanczos),
        "blackmanwindowedsinc" => sinc(Window::Blackman),
        "welchwindowedsinc" => sinc(Window::Welch),
        // ANTs ignores the interpolator GenericLabel names: always linear (ANTS-33).
        "genericlabel" => match v.parameters.first().map(|s| s.trim().to_lowercase()) {
            None => Ok(Interpolator::GenericLabel),
            Some(inner) if inner == "linear" => Ok(Interpolator::GenericLabel),
            Some(inner) if notices.reproduce() => {
                notices.add(
                    &defects::ANTS_33,
                    format!("GenericLabel[{inner}] interpolates linearly, as in ANTs"),
                );
                Ok(Interpolator::GenericLabel)
            }
            // Label-wise nearest-neighbour interpolation is nearest-neighbour interpolation.
            Some(inner) if inner == "nearestneighbor" => {
                notices.add(
                    &defects::ANTS_33,
                    "GenericLabel[NearestNeighbor] interpolates by nearest neighbour; ANTs \
                     interpolates linearly",
                );
                Ok(Interpolator::NearestNeighbor)
            }
            Some(inner) => {
                notices.add(
                    &defects::ANTS_33,
                    format!(
                        "GenericLabel[{inner}]: an error; ANTs ignores the interpolator and \
                         interpolates linearly"
                    ),
                );
                Err(refuse(
                    log,
                    &format!(
                        "GenericLabel[{inner}] is not supported (Linear or NearestNeighbor; \
                         {}=reproduce interpolates linearly, as ANTs does)",
                        defects::ENV
                    ),
                ))
            }
        },
        _ => {
            explain_out(
                log,
                &format!("Error:  Unrecognized interpolation option. {name}\n"),
            );
            Err(1)
        }
    }
}

/// `GetNameOfClass()` of ITK's interpolator, printed with `--verbose 1`.
fn interpolator_class<const D: usize>(i: &Interpolator<D>) -> &'static str {
    match i {
        Interpolator::Linear => "LinearInterpolateImageFunction",
        Interpolator::NearestNeighbor => "NearestNeighborInterpolateImageFunction",
        Interpolator::GenericLabel => "LabelImageGenericInterpolateImageFunction",
        Interpolator::Other(m) => match m {
            InterpolationNd::BSpline { .. } | InterpolationNd::BSplineCoefficients { .. } => {
                "BSplineInterpolateImageFunction"
            }
            InterpolationNd::Gaussian { .. } => "GaussianInterpolateImageFunction",
            InterpolationNd::MultiLabel { .. } => "LabelImageGaussianInterpolateImageFunction",
            InterpolationNd::WindowedSinc(_) | InterpolationNd::WindowedSincEdge(_) => {
                "WindowedSincInterpolateImageFunction"
            }
        },
    }
}

/// The interpolator of the 3D path ([`crate::apply_transforms`]).
fn in_3d<const D: usize>(i: &Interpolator<D>) -> Interpolation {
    let three = |s: &[f64; D]| -> [f64; 3] { std::array::from_fn(|d| s[d]) };
    match i {
        Interpolator::Linear => Interpolation::Linear,
        Interpolator::NearestNeighbor => Interpolation::NearestNeighbor,
        Interpolator::GenericLabel => Interpolation::GenericLabel,
        Interpolator::Other(m) => match m {
            InterpolationNd::BSpline { order } | InterpolationNd::BSplineCoefficients { order } => {
                Interpolation::BSpline { order: *order }
            }
            InterpolationNd::Gaussian { sigma, alpha } => Interpolation::Gaussian {
                sigma: three(sigma),
                alpha: *alpha,
            },
            InterpolationNd::MultiLabel { sigma, alpha } => Interpolation::MultiLabel {
                sigma: three(sigma),
                alpha: *alpha,
            },
            InterpolationNd::WindowedSinc(w) => Interpolation::WindowedSinc(*w),
            InterpolationNd::WindowedSincEdge(w) => Interpolation::WindowedSincEdge(*w),
        },
    }
}

/// The notice of ITK-122, for a result that uses the matrix of an inverted scale transform.
fn scale_notice(notices: &mut Notices, what: &str) {
    let detail = if notices.fix() {
        format!("{what} takes an inverted scale transform's own matrix; ITK leaves it the identity")
    } else {
        format!("{what} takes the identity for an inverted scale transform's matrix, as in ITK")
    };
    notices.add(&defects::ITK_122, detail);
}

/// The chain of `-t`'s transforms: in 3D as the 3D path takes it, else as ITK's queue.
enum Chain<R, const D: usize> {
    Three(TransformChain),
    Queue(Vec<Xfm<R, D>>),
}

impl<R: Compute, const D: usize> Chain<R, D> {
    /// `CompositeTransform::GetNumberOfParameters`.
    fn is_without_parameters(&self) -> bool {
        match self {
            Chain::Three(c) => crate::transform_output::chain_parameters(c) == 0,
            Chain::Queue(q) => q.iter().map(Xfm::number_of_parameters).sum::<usize>() == 0,
        }
    }

    /// Whether the chain inverts a scale transform (ITK-122).
    fn inverts_a_scale(&self, inverted: bool) -> bool {
        match self {
            Chain::Three(c) => c.inverts_a_scale(),
            // ITK's queue does not say which transforms were inverted: `inverted` does.
            Chain::Queue(q) => {
                inverted
                    && q.iter()
                        .any(|t| matches!(t, Xfm::Linear(l) if l.point_scales.is_some()))
            }
        }
    }

    /// The identity `MatrixOffsetTransformBase` ANTs adds to a chain without parameters.
    fn with_identity(self) -> Result<Self, String> {
        Ok(match self {
            Chain::Three(c) => {
                Chain::Three(with_identity_if_empty(c).map_err(|e| e.to_string())?.0)
            }
            Chain::Queue(mut q) => {
                q.push(Xfm::Linear(LinearXfm::new(LinearKind::MatrixOffset)));
                Chain::Queue(q)
            }
        })
    }
}

/// `-t`'s transforms in 3D (`GetCompositeTransformFromParserOption`), each file read by
/// `loader` in the computation type's precision, listed as ANTs lists them.
fn chain_3d<R: Compute, const D: usize>(
    job: &mut Job<'_, '_>,
    log: &mut Log<'_>,
) -> Result<TransformChain, Exit> {
    let mut items: Vec<(Transform, bool)> = Vec::new();
    let mut listed: Vec<(String, String)> = Vec::new();
    // ANTs hands the options back newest first; the chain takes them in command-line order.
    for f in job.ctx.p.all("transform").iter().rev() {
        if f.parameters.len() > 2 {
            let (t, name) = derived_transform::<R, D>(&mut job.ctx, log, f)?;
            listed.push((name, t.class().to_owned()));
            let part = xfm_parts(&t);
            let t = transform_from_parts(&[part]).map_err(|e| refuse(log, &e.to_string()))?;
            items.push((t, false));
            continue;
        }
        let (name, invert) = match f.parameters.len() {
            0 => (f.name.as_str(), false),
            1 => (param(f, 0), false),
            _ => (
                param(f, 0),
                Conv::bool(param(f, 1)).map_err(|e| thrown(log, &e))?,
            ),
        };
        let t = if name == "identity" || name == "Identity" {
            Transform::Linear(larmorx_transform::LinearTransform::identity_matrix_offset())
        } else {
            match job
                .loader
                .load_with(Path::new(name), R::PRECISION, job.ctx.notices)
            {
                Ok(t) => t,
                Err(e) => {
                    match e.ants_report() {
                        Some(report) => {
                            log.cerr(&report);
                            log.logger(&format!("Can't read initial transform {name}\n"));
                        }
                        None => {
                            log.logger(&format!("Can't read initial transform {name}\n"));
                            log.cerr(&format!("Can't read initial transform {name}: {e}\n"));
                        }
                    }
                    return Err(1);
                }
            }
        };
        let mut read = Vec::new();
        classes(std::slice::from_ref(&t), &mut read);
        if read.iter().any(|c| c == "Rigid3DTransform") {
            if job.ctx.notices.reproduce() {
                job.ctx.notices.add(
                    &defects::ITK_123,
                    format!("'{name}' holds a Rigid3DTransform: not read, as in ITK"),
                );
                log.logger(&format!("Can't read initial transform {name}\n"));
                return Err(refuse(
                    log,
                    &format!(
                        "{name}: Could not create an instance of \"Rigid3DTransform\" (not a \
                         transform class ITK registers)"
                    ),
                ));
            }
            job.ctx.notices.add(
                &defects::ITK_123,
                format!("'{name}' holds a Rigid3DTransform and is read; ITK cannot read it"),
            );
        }
        if invert && let Err(e) = t.inverse() {
            log.logger(&format!("Inverse does not exist for {name}\n"));
            log.cerr(&format!("Inverse does not exist for {name}: {e}\n"));
            return Err(1);
        }
        let shown = if invert {
            format!("inverse of {name}")
        } else {
            name.to_owned()
        };
        match &t {
            Transform::Composite(ts) => {
                let mut flat = Vec::new();
                classes(ts, &mut flat);
                if invert {
                    flat.reverse();
                }
                for (i, class) in flat.into_iter().enumerate() {
                    let class = if invert { inverse_class(&class) } else { class };
                    listed.push((format!("{shown}[{i}]"), class));
                }
            }
            one => {
                let mut flat = Vec::new();
                classes(std::slice::from_ref(one), &mut flat);
                let class = flat.pop().unwrap_or_default();
                let class = if invert { inverse_class(&class) } else { class };
                listed.push((shown, class));
            }
        }
        items.push((t, invert));
    }
    if log.verbose {
        let line = "=".repeat(77);
        let mut s = format!(
            "{line}\nThe composite transform comprises the following transforms (in order): \n"
        );
        for (n, (name, class)) in listed.iter().enumerate() {
            s.push_str(&format!("  {}. {name} (type = {class})\n", n + 1));
        }
        s.push_str(&format!("{line}\n"));
        log.cout(&s);
    }
    items.reverse();
    TransformChain::new(items).map_err(|e| refuse(log, &e.to_string()))
}

/// The classes of transforms, composites expanded.
fn classes(ts: &[Transform], out: &mut Vec<String>) {
    use larmorx_transform::itk_object::class_base;
    for t in ts {
        match t {
            Transform::Linear(l) => out.push(class_base(&l.itk_name).to_owned()),
            Transform::DisplacementField(f) => out.push(class_base(&f.itk_name).to_owned()),
            Transform::BSpline(_) => out.push("BSplineTransform".to_owned()),
            Transform::Composite(c) => classes(c, out),
        }
    }
}

/// The class `GetInverseTransform` gives ([`larmorx_transform::itk_object`]).
fn inverse_class(class: &str) -> String {
    match class {
        "AffineTransform"
        | "TranslationTransform"
        | "IdentityTransform"
        | "CenteredAffineTransform"
        | "CenteredEuler3DTransform"
        | "ScalableAffineTransform"
        | "ScaleTransform" => class,
        "ScaleLogarithmicTransform" => "ScaleTransform",
        "FixedCenterOfRotationAffineTransform" => "ScalableAffineTransform",
        _ => "MatrixOffsetTransformBase",
    }
    .to_owned()
}

/// A geometry of `D` axes as the registration holds it.
fn space<const D: usize>(g: &ItkGeometry) -> Result<Space<D>, String> {
    Space::new(
        std::array::from_fn(|k| g.size[k]),
        [0; D],
        std::array::from_fn(|k| g.spacing[k]),
        std::array::from_fn(|k| g.origin[k]),
        std::array::from_fn(|i| std::array::from_fn(|j| g.direction[i][j])),
    )
    .map_err(|e| e.description)
}

fn grid3(g: &ItkGeometry) -> Result<Grid3, String> {
    g.grid3().ok_or_else(|| "singular image grid".to_owned())
}

/// The images of `input` resampled onto `reference` through `chain`, one after the other, and
/// the notices of the defects met.
#[allow(clippy::too_many_arguments)]
fn resample<R: Compute, const D: usize>(
    voxels: Voxels<R>,
    geometry: &ItkGeometry,
    reference: &ItkGeometry,
    chain: &Chain<R, D>,
    interpolation: &Interpolator<D>,
    default_value: R,
    n_threads: usize,
    notices: &mut Notices,
) -> Result<Vec<f64>, String> {
    match chain {
        Chain::Three(chain) => {
            let options = ApplyTransformsOptions {
                interpolation: in_3d(interpolation),
                default_value: default_value.to_f64(),
                n_threads,
                precision: R::PRECISION,
                upstream_defects: notices.mode(),
            };
            let (from, to) = (grid3(geometry)?, grid3(reference)?);
            let (values, met) = match voxels {
                // `ImageFileReader<Image<float>>`: double data cast to float.
                Voxels::Read(ItkVoxels::F64(v)) if R::PRECISION == Precision::Double => {
                    apply_transforms(&v, &from, &to, chain, &options)
                }
                Voxels::Read(ItkVoxels::F32(v)) => {
                    apply_transforms(&v, &from, &to, chain, &options)
                }
                other => apply_transforms(&other.into_computed(), &from, &to, chain, &options),
            }
            .map_err(|e| e.to_string())?;
            notices.extend(met);
            Ok(values)
        }
        Chain::Queue(queue) => {
            let (from, to) = (space::<D>(geometry)?, space::<D>(reference)?);
            let (values, met) = apply_transforms_nd(
                &voxels.into_computed(),
                &NdProblem {
                    input: &from,
                    reference: &to,
                    queue,
                    interpolation,
                    default_value,
                    n_threads,
                    upstream_defects: notices.mode(),
                },
            )?;
            notices.extend(met);
            Ok(values.into_iter().map(|v| v.to_f64()).collect())
        }
    }
}

/// What `-o` asks for (`antsApplyTransforms.cxx`, the output section).
#[derive(Clone, Debug, PartialEq)]
enum Output {
    /// The warped image (`-o file`, `-o [file,0]`).
    Image(String),
    /// `-o Linear[file,<invert=0>]`: the chain collapsed to one `AffineTransform`.
    Linear { path: String, invert: bool },
    /// `-o CompositeTransform[file]`: the chain's transforms.
    Composite(String),
    /// `-o DisplacementField[file]` or `-o [file,1]`: the chain as a displacement field.
    Field(String),
}

/// The output `-o` names.
fn output(p: &Parsed, log: &mut Log<'_>) -> Result<Output, Exit> {
    let Some(v) = p.last("output") else {
        return Err(refuse(
            log,
            "an output (-o) is required (ANTs resamples and writes nothing)",
        ));
    };
    let name = v.name.to_lowercase();
    let path = param(v, 0).to_owned();
    let flag = |log: &mut Log<'_>| -> Result<Option<bool>, Exit> {
        if v.parameters.len() < 2 {
            return Ok(None);
        }
        Conv::u32(param(v, 1))
            .map(|n| Some(n != 0))
            .map_err(|e| thrown(log, &e))
    };
    match name.as_str() {
        "linear" => {
            return Ok(Output::Linear {
                path,
                invert: flag(log)?.unwrap_or(false),
            });
        }
        "compositetransform" => return Ok(Output::Composite(path)),
        "displacementfield" => {
            // ANTs writes to GetParameter(0), the empty string when there is none, and ITK's
            // writer throws an uncaught exception.
            if path.is_empty() {
                return Err(refuse(
                    log,
                    "-o DisplacementField needs a file name (DisplacementField[file]); ANTs aborts",
                ));
            }
            return Ok(Output::Field(path));
        }
        "" if flag(log)? == Some(true) => return Ok(Output::Field(path)),
        _ => {}
    }
    if flag(log)? == Some(false) {
        return Ok(Output::Image(path));
    }
    Ok(Output::Image(v.name.clone()))
}

/// `antsApplyTransforms<T, Dimension, OT>`.
fn apply<R: Compute, const D: usize>(
    mut job: Job<'_, '_>,
    log: &mut Log<'_>,
    kind: Kind,
) -> Result<Exit, Exit> {
    let p = job.ctx.p;
    // `Convert<PixelType>`: the text is rounded once to the computation type.
    let default_value: R = match p.last("default-value") {
        Some(v) => Conv::real(&v.name).map_err(|e| thrown(log, &e))?,
        None => R::r(0.0),
    };
    let shown = log.f(default_value.to_f64());
    log.logger(&if kind == Kind::Tensor {
        format!("Default pixel mean diffusivity: {shown}\n")
    } else {
        format!("Default pixel value: {shown}\n")
    });
    let time_index = match p.last("time-index") {
        Some(v) => Some(Conv::u32(&v.name).map_err(|e| thrown(log, &e))? as usize),
        None => None,
    };
    // ANTs checks `-o` where it uses it; larmorx reads it once, before the work.
    let has_input = p.has("input");
    if !has_input
        && let Some(o) = p.last("output")
        && o.parameters.len() > 1
        && Conv::u32(param(o, 1)).map_err(|e| thrown(log, &e))? == 0
        && !o.name.eq_ignore_ascii_case("linear")
    {
        explain_err(log, "An input image is required.\n");
        return Err(1);
    }
    let input = if has_input {
        Some(read_input::<R, D>(
            &mut job.ctx,
            log,
            kind,
            time_index,
            default_value,
        )?)
    } else {
        None
    };
    let mut needs_reference = true;
    if let Some(o) = p.last("output")
        && (o.name.eq_ignore_ascii_case("linear")
            || o.name.eq_ignore_ascii_case("compositetransform"))
    {
        if o.parameters.is_empty() {
            explain_err(
                log,
                "An output parameter is required with -o Linear or -o CompositeTransform, see \
                 usage\n",
            );
            return Err(1);
        }
        needs_reference = false;
    }
    let reference = match p.last("reference-image") {
        Some(v) => {
            log.logger(&format!("Reference image: {}\n", v.name));
            Some(read_reference::<D>(&mut job.ctx, log, &v.name)?)
        }
        None if needs_reference => {
            explain_err(log, "A reference image is required.\n");
            return Err(1);
        }
        None => None,
    };
    let chain: Chain<R, D> = if D == 3 {
        Chain::Three(chain_3d::<R, D>(&mut job, log)?)
    } else {
        let (transforms, _) = initial_composite::<R, D>(&mut job.ctx, log, "transform")?;
        Chain::Queue(transforms.into_iter().map(|t| t.transform).collect())
    };
    let chain = if chain.is_without_parameters() {
        log.logger("WARNING: No transforms found, using identify transform\n");
        chain.with_identity().map_err(|e| refuse(log, &e))?
    } else {
        chain
    };
    let inverted = p
        .all("transform")
        .iter()
        .any(|f| f.parameters.len() == 2 && param(f, 1).trim() != "0");
    let scale = chain.inverts_a_scale(inverted);
    // The interpolator is set up whatever the output; Gaussian and MultiLabel sigmas default to
    // the input's spacing, which ANTs reads from the first input image even when there is none.
    let spacing = input
        .as_ref()
        .map(|i| std::array::from_fn(|d| i.geometry.spacing[d]));
    let interpolation = interpolation::<D>(p, spacing, log, job.ctx.notices)?;
    if let Some(i) = &input {
        log.logger(&format!(
            "Interpolation type: {}\n",
            interpolator_class(&interpolation)
        ));
        if kind.is_series() && time_index.is_none_or(|_| kind != Kind::TimeSeries) {
            for n in 0..i.volumes {
                log.logger(&format!(
                    "  Applying transform(s) to timePoint/channel/dimension5 {n} (out of {}).\n",
                    i.volumes
                ));
            }
        }
    }
    let path = match output(p, log)? {
        Output::Image(path) => path,
        transform => {
            if has_input && reference.is_none() {
                return Err(refuse(
                    log,
                    "an input image (-i) is resampled onto the reference (-r), which is missing; \
                     ANTs crashes",
                ));
            }
            if scale && matches!(transform, Output::Linear { .. }) {
                scale_notice(job.ctx.notices, "the collapsed affine transform");
            }
            return write_transform_output::<R, D>(
                &mut job,
                log,
                transform,
                &chain,
                reference.as_ref(),
            );
        }
    };
    let Some(input) = input else {
        explain_err(
            log,
            "Output is not a transform, and there is no input image. Exiting\n",
        );
        return Err(1);
    };
    let reference = reference.expect("needed for an image");
    log.logger(&format!("Output warped image: {path}\n"));
    let alone = p.all("transform").len() == 1;
    if scale && (kind == Kind::Tensor || (kind.is_vector() && !alone)) {
        scale_notice(job.ctx.notices, "the turning of the image");
    }
    let result = if kind.is_vector() || kind == Kind::Tensor {
        oriented::<R, D>(
            &mut job,
            log,
            kind,
            input,
            &reference,
            &chain,
            &interpolation,
            default_value,
            &path,
        )
    } else {
        images::<R, D>(
            &mut job,
            kind,
            time_index,
            input,
            &reference,
            &chain,
            &interpolation,
            default_value,
            &path,
        )
    };
    match result {
        Ok(()) => Ok(0),
        Err(e) => Err(refuse(log, &e)),
    }
}

/// `ReadImage<ImageType>` of the reference: its geometry (ANTs reads the voxels too and never
/// uses them).
fn read_reference<const D: usize>(
    ctx: &mut Context<'_, '_>,
    log: &mut Log<'_>,
    name: &str,
) -> Result<ItkGeometry, Exit> {
    let g = ctx
        .store
        .load_geometry(name, ctx.notices)
        .map_err(|e| unread(log, name, &e))?;
    if name.len() < 3 {
        if ctx.notices.reproduce() {
            ctx.notices.add(
                &defects::ANTS_03,
                format!(
                    "the image '{name}' is not read (ANTs reads no name of fewer than 3 characters)"
                ),
            );
            return Err(unread(log, name, &ReadError::TooShort));
        }
        ctx.notices.add(
            &defects::ANTS_03,
            format!("the image '{name}' is read like any other name; ANTs reads no name of fewer than 3 characters and goes on without it"),
        );
    }
    geometry_in(&g, name, D, ctx.notices).map_err(|e| unread(log, name, &e))
}

/// The notice of ANTS-06 for the output cast.
fn cast_notice(notices: &mut Notices, undefined: usize, ty: OutputType) {
    if undefined == 0 {
        return;
    }
    let name = ty.name();
    let detail = if notices.fix() {
        format!(
            "{undefined} value(s) are NaN or outside the range of -u {name}: clamped to the \
             range (NaN to 0); ANTs on x86-64 wraps them around"
        )
    } else {
        format!(
            "{undefined} value(s) are NaN or outside the range of -u {name}: wrapped around as \
             ANTs on x86-64 converts them"
        )
    };
    notices.add(&defects::ANTS_06, detail);
}

/// The values cast to the output type (`CastImageFilter`), on `geometry`.
fn cast_image(
    values: Vec<f64>,
    geometry: ItkGeometry,
    ty: OutputType,
    notices: &mut Notices,
) -> OutputImage {
    let n = values.len();
    let (data, undefined) = cast_output(values, &[n], ty, notices.mode());
    cast_notice(notices, undefined, ty);
    let meta = ItkMeta::default();
    macro_rules! image {
        ($a:expr) => {
            AntsImage {
                data: $a.into_raw_vec_and_offset().0,
                geometry,
                meta,
            }
            .into()
        };
    }
    match data {
        DynArray::F64(a) => image!(a),
        DynArray::F32(a) => image!(a),
        DynArray::I32(a) => image!(a),
        DynArray::I16(a) => image!(a),
        DynArray::U8(a) => image!(a),
        DynArray::I8(a) => image!(a),
        _ => unreachable!("cast_output makes only these types"),
    }
}

/// The computation type as an output type (`-u default`).
fn computed_type<R: Compute>() -> OutputType {
    match R::PRECISION {
        Precision::Double => OutputType::Double,
        Precision::Float => OutputType::Float,
    }
}

/// Scalar images, series, channels and five-dimensional images: every volume resampled, cast
/// and written.
#[allow(clippy::too_many_arguments)]
fn images<R: Compute, const D: usize>(
    job: &mut Job<'_, '_>,
    kind: Kind,
    time_index: Option<usize>,
    input: Input<R>,
    reference: &ItkGeometry,
    chain: &Chain<R, D>,
    interpolation: &Interpolator<D>,
    default_value: R,
    path: &str,
) -> Result<(), String> {
    let n_threads = job.ctx.n_threads;
    let values = resample(
        input.voxels,
        &input.geometry,
        reference,
        chain,
        interpolation,
        default_value,
        n_threads,
        job.ctx.notices,
    )?;
    let ty = job.output_type.unwrap_or_else(computed_type::<R>);
    let on_reference = output_geometry(reference);
    match kind {
        Kind::Multichannel => {
            let image = cast_image(values, on_reference, ty, job.ctx.notices);
            // ANTs::WriteImage: nothing for a name of fewer than 3 characters (ANTS-03).
            if path.len() < 3 {
                return write_with(job.ctx.store, path, image, n_threads, job.ctx.notices)
                    .map(|_| ());
            }
            job.ctx.store.save_components(
                path,
                &image,
                input.volumes,
                ItkComponents::Vector,
                n_threads,
            )
        }
        Kind::TimeSeries if time_index.is_none() => {
            // The series' geometry, its grid replaced by the reference's.
            let mut g = input.whole;
            for i in 0..D {
                g.size[i] = on_reference.size[i];
                g.spacing[i] = on_reference.spacing[i];
                g.origin[i] = on_reference.origin[i];
                g.direction[i][..D].copy_from_slice(&on_reference.direction[i]);
            }
            let image = cast_image(values, g, ty, job.ctx.notices);
            write_with(job.ctx.store, path, image, n_threads, job.ctx.notices).map(|_| ())
        }
        Kind::FiveDimensional => {
            // ConvertTimeSeriesImageToFiveDimensionalImage: spacing 1, origin 0 and the identity
            // direction beyond the grid; a file whose other axes ANTs cannot keep (ANTS-188) keeps
            // their spacing and origin.
            let plain = D == 3 && input.whole.size[3] == 1;
            let mut g = on_reference;
            for axis in D..5 {
                let (spacing, origin) = if plain {
                    (1.0, 0.0)
                } else {
                    (input.whole.spacing[axis], input.whole.origin[axis])
                };
                g = g.with_axis(input.whole.size[axis], spacing, origin);
            }
            let image = cast_image(values, g, ty, job.ctx.notices);
            write_with(job.ctx.store, path, image, n_threads, job.ctx.notices).map(|_| ())
        }
        _ => {
            let image = cast_image(values, on_reference, ty, job.ctx.notices);
            write_with(job.ctx.store, path, image, n_threads, job.ctx.notices).map(|_| ())
        }
    }
}

/// The reference's geometry as an output image takes it.
fn output_geometry(reference: &ItkGeometry) -> ItkGeometry {
    ItkGeometry {
        source: larmorx_io::nifti::itk::GeometrySource::Default,
        flipped: vec![false; reference.ndim],
        ..reference.clone()
    }
}

/// Vector and tensor images: turned into the reference's index space, resampled component by
/// component, turned by the chain, written.
#[allow(clippy::too_many_arguments)]
fn oriented<R: Compute, const D: usize>(
    job: &mut Job<'_, '_>,
    log: &mut Log<'_>,
    kind: Kind,
    input: Input<R>,
    reference: &ItkGeometry,
    chain: &Chain<R, D>,
    interpolation: &Interpolator<D>,
    default_value: R,
    path: &str,
) -> Result<(), String> {
    let n_threads = job.ctx.n_threads;
    let mode = job.ctx.notices.mode();
    let tensor = kind == Kind::Tensor;
    let (from, to) = (space::<D>(&input.geometry)?, space::<D>(reference)?);
    let queue: Vec<Xfm<R, D>> = match chain {
        Chain::Three(c) => queue_of_chain(c, mode)?,
        Chain::Queue(q) => q.clone(),
    };
    if queue.iter().any(Xfm::is_bspline) {
        if mode.reproduce() {
            return Err(
                "a vector or tensor image through a B-spline transform: ANTs aborts \
                 (ComputeJacobianWithRespectToPosition not yet implemented for \
                 BSplineTransform, ITK-35)"
                    .into(),
            );
        }
        job.ctx.notices.add(
            &defects::ITK_35,
            "the image's vectors or tensors are turned by the derivative of the B-spline \
             transform's sum; ITK has none and ANTs aborts",
        );
    }
    let mut voxels = input.voxels.into_computed();
    let in_pool = |f: &mut (dyn FnMut() + Send)| {
        larmorx_core::parallel::with_threads(n_threads, f).map_err(|e| e.to_string())
    };
    if tensor {
        in_pool(&mut || {
            reorient::turn_tensors::<R, D>(&mut voxels, &from.direction, &to.direction);
        })?;
    } else if kind == Kind::Vector {
        in_pool(&mut || {
            reorient::turn_vectors::<R, D>(&mut voxels, &from.direction, &to.direction);
        })?;
    }
    let one = from.len();
    let run = |voxels: Vec<R>, default: R, notices: &mut Notices| {
        resample(
            Voxels::Computed(voxels),
            &input.geometry,
            reference,
            chain,
            interpolation,
            default,
            n_threads,
            notices,
        )
    };
    let mut out: Vec<R> = if tensor {
        // The diagonal of the logarithm takes log(diffusivity) outside the input, the rest 0.
        let background = if default_value.to_f64() > 0.0 {
            R::r(larmorx_core::math::log(default_value.to_f64()))
        } else {
            R::r(0.0)
        };
        let m = to.len();
        let mut out = vec![R::r(0.0); m * reorient::TENSOR];
        for (elements, default) in [([0usize, 3, 5], background), ([1, 2, 4], R::r(0.0))] {
            let mut part = Vec::with_capacity(3 * one);
            for c in elements {
                part.extend_from_slice(&voxels[c * one..(c + 1) * one]);
            }
            let values = run(part, default, job.ctx.notices)?;
            for (k, c) in elements.into_iter().enumerate() {
                for (o, v) in out[c * m..(c + 1) * m].iter_mut().zip(&values[k * m..]) {
                    *o = R::r(*v);
                }
            }
        }
        out
    } else {
        run(voxels, default_value, job.ctx.notices)?
            .into_iter()
            .map(R::r)
            .collect()
    };
    let floor = IndexFloor::new(mode);
    let mut changed = 0usize;
    if tensor {
        log.logger("Computing Exp(D) after resampling\n");
        log.logger("Applying tensor reorientation: preservation of principal direction\n");
        in_pool(&mut || {
            reorient::exp_tensors(&mut out);
            changed = reorient::reorient_tensors(
                &mut out,
                &reorient::Reorientation {
                    space: &to,
                    queue: &queue,
                    ants_order: mode.reproduce(),
                },
                &floor,
            );
        })?;
    } else {
        log.logger("Applying vector reorientation \n");
        log.logger(if kind == Kind::Vector {
            "Reorienting vectors, output in reference index space\n"
        } else {
            "Reorienting displacement vectors, output in physical space\n"
        });
        in_pool(&mut || {
            changed = reorient::reorient_vectors(
                &mut out,
                &reorient::Reorientation {
                    space: &to,
                    queue: &queue,
                    ants_order: mode.reproduce(),
                },
                kind == Kind::PhysicalVector,
                &floor,
            );
        })?;
    }
    reorient::order_notice(job.ctx.notices, changed, tensor);
    let computed = computed_type::<R>();
    let mut ty = job.output_type.unwrap_or(computed);
    if tensor && ty != computed {
        // WriteTensorImage<TensorImageType>: the computation type, whatever -u says.
        if mode.fix() {
            job.ctx.notices.add(
                &defects::ANTS_189,
                format!("the tensors are written as {}; ANTs ignores -u", ty.name()),
            );
        } else {
            job.ctx.notices.add(
                &defects::ANTS_189,
                format!(
                    "-u {} is ignored for a tensor image, as in ANTs: written as {}",
                    ty.name(),
                    computed.name()
                ),
            );
            ty = computed;
        }
    }
    let values: Vec<f64> = out.into_iter().map(|v| v.to_f64()).collect();
    let image = cast_image(values, output_geometry(reference), ty, job.ctx.notices);
    let (count, pixel) = if tensor {
        (reorient::TENSOR, ItkComponents::SymmetricMatrix)
    } else {
        (D, ItkComponents::Vector)
    };
    job.ctx
        .store
        .save_components(path, &image, count, pixel, n_threads)
}

/// The transform outputs (`-o Linear[...]`, `-o CompositeTransform[...]`,
/// `-o DisplacementField[...]`).
fn write_transform_output<R: Compute, const D: usize>(
    job: &mut Job<'_, '_>,
    log: &mut Log<'_>,
    output: Output,
    chain: &Chain<R, D>,
    reference: Option<&ItkGeometry>,
) -> Result<Exit, Exit> {
    let (kind, path) = match output {
        Output::Image(_) => unreachable!("written by apply"),
        Output::Linear { path, invert } => {
            log.logger(&format!("Output collapsed affine transform: {path}\n"));
            (TransformOutput::Linear { invert }, path)
        }
        Output::Composite(path) => {
            log.logger(&format!("Output composite transform: {path}\n"));
            (TransformOutput::Composite, path)
        }
        Output::Field(path) => {
            log.logger(&format!(
                "Output collapsed transform displacement field: {path}\n"
            ));
            (TransformOutput::DisplacementField, path)
        }
    };
    // A displacement field goes to a transform file only for these extensions (compared case
    // for case); any other name is an image (`ImageFileWriter`).
    let extension = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .and_then(|n| n.rfind('.').map(|i| n[i..].to_string()))
        .unwrap_or_default();
    let field = kind == TransformOutput::DisplacementField;
    if field && extension == ".xfm" {
        return Err(refuse(
            log,
            &format!("{path}: MINC transform files (.xfm) are not supported"),
        ));
    }
    let mode = job.ctx.notices.mode();
    let n_threads = job.ctx.n_threads;
    let made = match chain {
        Chain::Three(c) => {
            let grid = reference
                .map(grid3)
                .transpose()
                .map_err(|e| refuse(log, &e))?;
            transform_output(c, kind, grid.as_ref(), R::PRECISION, mode, n_threads)
        }
        Chain::Queue(q) => {
            let grid = reference
                .map(space::<D>)
                .transpose()
                .map_err(|e| refuse(log, &e))?;
            transform_output_nd(q, kind, grid.as_ref(), mode, n_threads)
        }
    };
    let (parts, met) = made.map_err(|e| {
        log.cerr(&format!("{e}\n"));
        1
    })?;
    job.ctx.notices.extend(met);
    if field && extension != ".h5" && extension != ".hdf5" {
        let geometry =
            output_geometry(reference.expect("a displacement field needs the reference"));
        let n: usize = geometry.size.iter().product();
        // ITK interleaves the vectors, the file holds one component after the other.
        fn planar<T: Copy>(v: &[T], n: usize, d: usize) -> Vec<T> {
            (0..d)
                .flat_map(|c| (0..n).map(move |i| v[i * d + c]))
                .collect()
        }
        let meta = ItkMeta::default();
        let image: OutputImage = match &parts[0].parameters {
            Parameters::F64(v) => AntsImage {
                data: planar(v, n, D),
                geometry,
                meta,
            }
            .into(),
            Parameters::F32(v) => AntsImage {
                data: planar(v, n, D),
                geometry,
                meta,
            }
            .into(),
        };
        return job
            .ctx
            .store
            .save_components(&path, &image, D, ItkComponents::Vector, n_threads)
            .map(|()| 0)
            .map_err(|e| refuse(log, &e));
    }
    let options = larmorx_io::itk_hdf5::WriteOptions::default();
    write_itk_transform_parts(Path::new(&path), &parts, &options, job.ctx.notices)
        .map(|()| 0)
        .map_err(|e| {
            let text = e
                .ants_report()
                .map(|r| r.trim_end().to_string())
                .unwrap_or_else(|| e.to_string());
            log.cerr(&format!("{text}\n"));
            1
        })
}

/// ANTs' output cast (`CastImageFilter`, a `static_cast`): floats round to nearest, integers
/// truncate toward zero. Out of range, the C++ cast is undefined (ANTS-06); x86-64 builds
/// (where ANTs and fMRIPrep usually run) convert through a 32-bit integer (`cvttsd2si`, which
/// gives `i32::MIN` for NaN and values beyond its range) and keep the low bits, so `-u uchar`
/// wraps 400.7 to 144: [`UpstreamDefects::Reproduce`] gives that, on every platform.
/// [`UpstreamDefects::Fix`] clamps such values to the type's range, NaN to 0. Returns the
/// array and how many conversions were undefined.
pub fn cast_output(
    values: Vec<f64>,
    shape: &[usize],
    ty: OutputType,
    mode: UpstreamDefects,
) -> (DynArray, usize) {
    fn array<T>(v: Vec<T>, shape: &[usize]) -> ArrayD<T> {
        ArrayD::from_shape_vec(IxDyn(shape).f(), v).expect("shape matches the data")
    }
    /// x86-64's `cvttsd2si` to a 32-bit integer.
    fn to_i32(v: f64) -> i32 {
        if v.is_nan() || v >= 2_147_483_648.0 || v <= -2_147_483_649.0 {
            i32::MIN
        } else {
            v as i32
        }
    }
    /// Whether C++ defines the conversion of `v` to an integer type with range `[min, max]`.
    fn defined(v: f64, min: f64, max: f64) -> bool {
        v > min - 1.0 && v < max + 1.0
    }
    let fix = mode.fix();
    macro_rules! int {
        ($t:ty, $variant:ident) => {{
            let (min, max) = (f64::from(<$t>::MIN), f64::from(<$t>::MAX));
            let undefined = values.iter().filter(|&&v| !defined(v, min, max)).count();
            let data = values
                .iter()
                .map(|&v| {
                    if fix && !defined(v, min, max) {
                        v as $t
                    } else {
                        to_i32(v) as $t
                    }
                })
                .collect();
            (DynArray::$variant(array(data, shape)), undefined)
        }};
    }
    match ty {
        OutputType::Double => (DynArray::F64(array(values, shape)), 0),
        OutputType::Float => (
            DynArray::F32(array(values.iter().map(|&v| v as f32).collect(), shape)),
            0,
        ),
        OutputType::Int => int!(i32, I32),
        OutputType::Short => int!(i16, I16),
        OutputType::UChar => int!(u8, U8),
        OutputType::Char => int!(i8, I8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_casts_follow_x86_64() {
        let values = vec![400.7, -3.7, 255.9, 1e12, f64::NAN, -128.5];
        let r = UpstreamDefects::Reproduce;
        let (DynArray::U8(u), n) = cast_output(values.clone(), &[6], OutputType::UChar, r) else {
            panic!()
        };
        assert_eq!(
            u.as_slice_memory_order().unwrap(),
            [144, 253, 255, 0, 0, 128]
        );
        assert_eq!(n, 5);
        let (DynArray::I32(i), n) = cast_output(values.clone(), &[6], OutputType::Int, r) else {
            panic!()
        };
        assert_eq!(
            i.as_slice_memory_order().unwrap(),
            [400, -3, 255, i32::MIN, i32::MIN, -128]
        );
        assert_eq!(n, 2);
        // ANTS-06 corrected: clamped, NaN to 0.
        let f = UpstreamDefects::Fix;
        let (DynArray::U8(u), _) = cast_output(values.clone(), &[6], OutputType::UChar, f) else {
            panic!()
        };
        assert_eq!(u.as_slice_memory_order().unwrap(), [255, 0, 255, 255, 0, 0]);
        let (DynArray::I32(i), _) = cast_output(values, &[6], OutputType::Int, f) else {
            panic!()
        };
        assert_eq!(
            i.as_slice_memory_order().unwrap(),
            [400, -3, 255, i32::MAX, 0, -128]
        );
    }
}
