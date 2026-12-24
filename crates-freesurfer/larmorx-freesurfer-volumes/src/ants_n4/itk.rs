// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The ITK side of `AntsN4BiasFieldCorrectionFs` (`AntsN4BiasFieldCorrectionFs.cpp` 155-274) and
//! FreeSurfer's two converters (`MRI::toITKImage`, `MRI::loadITKImage`, `utils/mri.cpp`):
//!
//! - [`to_itk_image`]: one frame of a volume as ITK's `Image<float, 3>` (index `(x, y, z)`, the
//!   voxel sizes as its spacing, origin 0, identity direction; `MRIgetVoxVal`'s values);
//!   [`load_itk_image`] the other way (`MRIsetVoxVal`).
//! - [`n4_correct`]: the shrink of the image and its mask (`ShrinkImageFilter`, one factor for
//!   every axis), N4 on them (`N4BiasFieldCorrectionImageFilter` with FreeSurfer's settings: the
//!   levels' iterations, threshold 0, ITK's defaults otherwise), the log field's lattice
//!   evaluated on the full grid (`BSplineControlPointImageFilter`), `ExpImageFilter` (`exp` of
//!   the `double`, as `float`) and `DivideImageFilter` (`FLT_MAX` where the divisor is almost 0).
//!   larmorx-image's ports of ITK 5.4.5 compute these with ITK 4.13.2's arithmetic
//!   (`docs/findings/freesurfer-ants-n4.md` §1), on any thread count with the one-thread result.
//!   The zero and negative voxels N4 uses stay in its log image in both modes (ITK's ANTS-40 kept
//!   for FreeSurfer, FS-1335: rule C until measured); [`N4Settings::correct_zeros`] asks for the
//!   correction larmorx's own N4 makes by default.
//! - [`ItkException`]: what ITK throws on inputs it refuses before or while computing (FS-1330):
//!   a mask whose shrunk grid is elsewhere (`Inputs do not occupy the same physical space!`) or
//!   smaller (`Requested region is (at least partially) outside the largest possible region.`), a
//!   first level of 0 iterations (`Input Primary is required but not set.`), an axis the shrink
//!   leaves 1 voxel long or a voxel size of 0 (`A spacing of 0 is not allowed`).

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1335, UpstreamDefects};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_image::FilterError;
use larmorx_image::bspline::evaluate;
use larmorx_image::grid::ItkGrid;
use larmorx_image::itk_math::almost_equal_f32;
use larmorx_image::n4::{N4Parameters, n4_bias_field};
use larmorx_image::shrink::{ShrinkPlan, shrink, shrink_plan};
use std::io::Write;

/// ITK 4.13.2's header directory as the official build's compiler saw it (the exceptions'
/// locations in a header).
const ITK_INCLUDE: &str = "/usr/pubsw/packages/itk/4.13.2_ubuntu20/include/ITK-4.13";
/// ITK 4.13.2's source tree of the official build (the exceptions' locations in a `.cxx`).
const ITK_SRC: &str = "/home/rd521/4.13.2_ubuntu20/itk/4.13.2/src/ITK/Modules/Core/Common/src";

/// An exception ITK throws, as the official program's uncaught exception reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct ItkException {
    /// The thrown type (`itk::ExceptionObject`, `itk::InvalidRequestedRegionError`).
    pub type_name: &'static str,
    /// `file:line` of the throw in the official build.
    pub location: String,
    /// The class of `itkExceptionMacro`'s object (`None`: a description without the macro's
    /// prefix).
    pub class: Option<&'static str>,
    /// The description after the prefix.
    pub description: String,
}

impl ItkException {
    fn macro_(location: String, class: &'static str, description: String) -> Self {
        ItkException {
            type_name: "itk::ExceptionObject",
            location,
            class: Some(class),
            description,
        }
    }

    /// `ImageBase::ComputeIndexToPhysicalPointMatrices`: `A spacing of 0 is not allowed`.
    pub fn zero_spacing(spacing: &[f64]) -> Self {
        Self::macro_(
            format!("{ITK_INCLUDE}/itkImageBase.hxx:200"),
            "Image",
            format!(
                "A spacing of 0 is not allowed: Spacing is {}",
                bracket(spacing, |v| cfmt::g(v, 6))
            ),
        )
    }

    /// `ProcessObject::VerifyPreconditions` of the reconstruction's B-spline filter without a
    /// lattice.
    pub fn no_lattice() -> Self {
        Self::macro_(
            format!("{ITK_SRC}/itkProcessObject.cxx:1424"),
            "BSplineControlPointImageFilter",
            "Input Primary is required but not set.".to_owned(),
        )
    }

    /// `DataObject::VerifyRequestedRegion`'s exception.
    pub fn outside_region() -> Self {
        ItkException {
            type_name: "itk::InvalidRequestedRegionError",
            location: format!("{ITK_SRC}/itkDataObject.cxx:393"),
            class: None,
            description: "Requested region is (at least partially) outside the largest possible \
                          region."
                .to_owned(),
        }
    }

    /// `what()`: `file:line:`, a new line, `itk::ERROR: <class>(<address>): <description>` (the
    /// object's address, which changes from run to run, as `0x0`).
    pub fn what(&self) -> String {
        match self.class {
            Some(c) => format!(
                "{}:\nitk::ERROR: {c}(0x0): {}",
                self.location, self.description
            ),
            None => format!("{}:\n{}", self.location, self.description),
        }
    }

    /// The message of the default (FS-1330): ITK's words without the build's file or the
    /// object's address.
    pub fn plain(&self) -> String {
        let d = self.description.trim_end_matches('\n');
        match self.class {
            Some(c) => format!("ITK's {c}: {d}"),
            None => format!("ITK: {d}"),
        }
    }
}

/// `[a, b, c]` as ITK prints a point, a vector or a spacing.
fn bracket(v: &[f64], f: impl Fn(f64) -> String) -> String {
    let parts: Vec<String> = v.iter().map(|&x| f(x)).collect();
    format!("[{}]", parts.join(", "))
}

/// An image as ITK's `Image<float, 3>`: its voxels (the first axis fastest) and grid.
#[derive(Clone, Debug, PartialEq)]
pub struct ItkImage {
    pub data: Vec<f32>,
    pub grid: ItkGrid,
}

fn identity() -> Vec<Vec<f64>> {
    vec![
        vec![1.0, 0.0, 0.0],
        vec![0.0, 1.0, 0.0],
        vec![0.0, 0.0, 1.0],
    ]
}

/// `mri->toITKImage(frame)`: frame `frame` (`MRIgetVoxVal`) on a grid of the volume's extent, its
/// voxel sizes as the spacing (a size of 0: [`ItkException::zero_spacing`]), origin 0, identity
/// direction.
pub fn to_itk_image(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    frame: i32,
) -> Result<Result<ItkImage, ItkException>, Fatal> {
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let size = [w.max(0) as usize, h.max(0) as usize, d.max(0) as usize];
    let spacing = [
        f64::from(mri.vg.xsize),
        f64::from(mri.vg.ysize),
        f64::from(mri.vg.zsize),
    ];
    if spacing.contains(&0.0) {
        return Ok(Err(ItkException::zero_spacing(&spacing)));
    }
    let n = size[0] * size[1] * size[2];
    let mut data = larmorx_core::alloc::filled(n, 0.0f32).map_err(|_| Fatal::Exit(1))?;
    let reader = mri.frame_reader(frame);
    let mut i = 0usize;
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                data[i] = match reader.as_ref().and_then(|f| f.get(x, y, z)) {
                    Some(v) => v,
                    None => mri_get_vox_val(g, err, mri, x, y, z, frame, 0)?,
                };
                i += 1;
            }
        }
    }
    Ok(Ok(ItkImage {
        data,
        grid: ItkGrid::new(&size, &spacing, &[0.0; 3], &identity()),
    }))
}

/// `mri->loadITKImage(image, frame)`: each voxel stored with `MRIsetVoxVal` (the type's clipping
/// and rounding). The sizes match by construction here.
pub fn load_itk_image(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    data: &[f32],
    frame: i32,
) -> Result<(), Fatal> {
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let mut i = 0usize;
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                mri_set_vox_val(g, err, mri, x, y, z, frame, data[i], 0)?;
                i += 1;
            }
        }
    }
    Ok(())
}

/// FreeSurfer's N4 settings.
#[derive(Clone, Debug, PartialEq)]
pub struct N4Settings {
    /// `-t`: the iterations of each fitting level (negative counts wrap to `unsigned`).
    pub iterations: Vec<u32>,
    /// `-s`: the shrink factor (`unsigned`; 0 becomes 1).
    pub shrink: u32,
    /// The thread count of the port's own work (the result does not depend on it).
    pub threads: usize,
    /// D13's mode (ANTS-38 and ANTS-39 of larmorx-image's N4).
    pub mode: UpstreamDefects,
    /// The C library's own functions ([`Globals::original_rounding`]), not the correctly rounded
    /// ones.
    pub glibc: bool,
    /// ANTS-40 corrected (the zero and negative voxels left out of N4's log image), with the
    /// default mode only: an explicit opt-in of the Rust interface. `false` (the program's
    /// command line, always): FreeSurfer's behaviour in both modes (FS-1335, rule C until
    /// measured on recon-all's stream).
    pub correct_zeros: bool,
}

fn filter_error(e: FilterError) -> Fatal {
    // larmorx-image's checks never fail on the grids made here; a failure is an allocation
    let _ = e;
    Fatal::Exit(1)
}

/// The shrunk mask the filter reads: the shrink of the whole mask, then the voxels at the shrunk
/// image's indices (ITK asks the mask's shrink for the image's region only).
fn crop(data: &[f32], size: &[usize], want: &[usize]) -> Vec<f32> {
    let mut out = Vec::with_capacity(want.iter().product());
    for z in 0..want[2] {
        for y in 0..want[1] {
            let base = (z * size[1] + y) * size[0];
            out.extend_from_slice(&data[base..base + want[0]]);
        }
    }
    out
}

/// `VerifyInputInformation` of N4 on the shrunk image and mask: their origins and spacings
/// equal within `1e-6` times the image's first spacing.
fn verify_inputs(image: &ShrinkPlan, mask: &ShrinkPlan) -> Option<ItkException> {
    let a = &image.output;
    let b = &mask.output;
    let tol = (1.0e-6 * a.spacing[0]).abs();
    let differs = |x: &[f64], y: &[f64]| x.iter().zip(y).any(|(p, q)| (p - q).abs() > tol);
    let (o, s) = (
        differs(&a.origin, &b.origin),
        differs(&a.spacing, &b.spacing),
    );
    if !o && !s {
        return None;
    }
    let e7 = |v: f64| cfmt::e(v, 7);
    let mut d = String::from("Inputs do not occupy the same physical space! \n");
    if o {
        d.push_str(&format!(
            "InputImage Origin: {}, InputImage_1 Origin: {}\n\tTolerance: {}\n",
            bracket(&a.origin, e7),
            bracket(&b.origin, e7),
            e7(tol)
        ));
    }
    if s {
        d.push_str(&format!(
            "InputImage Spacing: {}, InputImage_1 Spacing: {}\n\tTolerance: {}\n",
            bracket(&a.spacing, e7),
            bracket(&b.spacing, e7),
            e7(tol)
        ));
    }
    Some(ItkException::macro_(
        format!("{ITK_INCLUDE}/itkImageToImageFilter.hxx:241"),
        "N4BiasFieldCorrectionImageFilter",
        d,
    ))
}

/// The spacing of the first fit's lattice (`SetPhiLatticeParametricDomainParameters`: the
/// domain `spacing · (size − 1)` in `float` over its one span), whose 0 ITK refuses.
fn first_lattice_spacing(grid: &ItkGrid) -> Vec<f64> {
    (0..3)
        .map(|i| {
            let domain = (grid.spacing[i] * f64::from((grid.size[i] - 1) as f32)) as f32;
            f64::from(domain / 1.0f32)
        })
        .collect()
}

/// The corrected image at full resolution (`divider`'s output, `float`), or the exception ITK
/// throws on the way; the N4 notices go to `g`.
pub fn n4_correct(
    g: &mut Globals,
    image: &ItkImage,
    mask: Option<&ItkImage>,
    s: &N4Settings,
) -> Result<Result<Vec<f32>, ItkException>, Fatal> {
    let factors = [s.shrink as usize; 3];
    let plan = shrink_plan(&image.grid, &factors).map_err(filter_error)?;
    let small_mask = match mask {
        None => None,
        Some(m) => {
            let mplan = shrink_plan(&m.grid, &factors).map_err(filter_error)?;
            if let Some(e) = verify_inputs(&plan, &mplan) {
                return Ok(Err(e));
            }
            if (0..3).any(|i| mplan.output.size[i] < plan.output.size[i]) {
                return Ok(Err(ItkException::outside_region()));
            }
            let full = shrink(&m.data, &m.grid, &mplan, s.threads).map_err(filter_error)?;
            Some(crop(&full, &mplan.output.size, &plan.output.size))
        }
    };
    if s.iterations.first().is_none_or(|&n| n == 0) {
        return Ok(Err(ItkException::no_lattice()));
    }
    if plan.output.size.contains(&1) {
        return Ok(Err(ItkException::zero_spacing(&first_lattice_spacing(
            &plan.output,
        ))));
    }
    let small = shrink(&image.data, &image.grid, &plan, s.threads).map_err(filter_error)?;
    let mut p = N4Parameters::itk_defaults(3);
    p.iterations = s.iterations.clone();
    p.convergence_threshold = 0.0;
    p.upstream_defects = s.mode;
    p.glibc_math = s.glibc;
    let keep = s.mode.reproduce() || !s.correct_zeros;
    p.keep_nonpositive = Some(keep);
    let result = n4_bias_field(
        &small,
        &plan.output,
        small_mask.as_deref(),
        None,
        &p,
        s.threads,
        None,
    )
    .map_err(filter_error)?;
    g.notices.extend(result.notices);
    if keep && result.nonpositive > 0 {
        g.notices.add(
            &FS_1335,
            format!(
                "AntsN4BiasFieldCorrectionFs: {} of the voxels N4 uses are 0 or negative and stay in \
                 its log image as in FreeSurfer (ITK's ANTS-40): kept",
                result.nonpositive
            ),
        );
    }
    drop(small);
    drop(small_mask);
    // the log field on the full grid, then exp and the division in place
    let mut field = evaluate(
        &result.lattice,
        p.spline_order,
        &image.grid.size,
        &image.grid.spacing,
        s.threads,
    )
    .map_err(filter_error)?;
    let glibc = s.glibc;
    for (f, &a) in field.iter_mut().zip(&image.data) {
        let x = f64::from(*f);
        let b = if glibc {
            larmorx_core::math::exp_glibc(x)
        } else {
            larmorx_core::math::exp(x)
        } as f32;
        *f = if almost_equal_f32(b, 0.0) {
            f32::MAX
        } else {
            a / b
        };
    }
    Ok(Ok(field))
}
