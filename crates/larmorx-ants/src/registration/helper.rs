// SPDX-License-Identifier: Apache-2.0
//! ANTs' `RegistrationHelper` (ANTs v2.6.5, `Examples/itkantsRegistrationHelper.h/.hxx`): the
//! stages, their metrics and settings, and `DoRegistration`, which preprocesses each metric's
//! images, runs ITK's registration method for each stage
//! ([`larmorx_registration::method`]) and accumulates the transforms, logging what ANTs
//! logs with `--verbose 1` (`Logger()`, `PrintState`, the iteration observers).
//!
//! The linear stages are ported; the deformable ones are A5's and are refused before
//! `DoRegistration` runs.

use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

use larmorx_core::IndexFloor;
use larmorx_core::defects::{self, Notice, Notices, UpstreamDefects, push_once};
use larmorx_registration::field::{FieldSmoothing, FieldXfm};
use larmorx_registration::format::OStream;
use larmorx_registration::mask::Mask;
use larmorx_registration::method::{
    self, ImageStageMetric, LevelProblem, MetricKind as MethodMetric, PointSetStageMetric,
    SamplingStrategy, Stage, StageMetric,
};
use larmorx_registration::optimizer::{ConjugateGradientLineSearch, IterationState, Observer};
use larmorx_registration::pointset::{
    IntensityPointSet, PointSetCorrections, PointSetEvents, PointSetInputs, PointSetMetric,
    PointSetMetricKind,
};
use larmorx_registration::transform::{BSplineXfm, Composite, Kind, LinearXfm, Xfm};
use larmorx_registration::{Image, ItkException, Real};

use super::pointsets::{LabeledRead, OutputState};
use super::{MetricKind, XfrmMethod};
use crate::image::Pixel;

/// The computation types of a registration (`double`, or `float` with `--float 1`).
pub trait Compute: Real + Pixel {
    /// `typeid(R).name()` in ITK's printed class names (`double`, `float`).
    const ITK_NAME: &'static str;

    /// `static_cast<R>(v)` (ITK's conversion, as `ItkReal::from_f64`).
    #[inline]
    fn r(v: f64) -> Self {
        <Self as larmorx_core::ItkReal>::from_f64(v)
    }

    /// The image to write.
    fn output(image: crate::AntsImage<Self>) -> crate::image::OutputImage;
}

impl Compute for f64 {
    const ITK_NAME: &'static str = "double";
    fn output(image: crate::AntsImage<f64>) -> crate::image::OutputImage {
        image.into()
    }
}

impl Compute for f32 {
    const ITK_NAME: &'static str = "float";
    fn output(image: crate::AntsImage<f32>) -> crate::image::OutputImage {
        image.into()
    }
}

/// The two output streams of a run and the state of `std::cout`.
pub struct Log<'a> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    /// `--verbose`: `Logger()` writes to `std::cout`; otherwise it writes nowhere.
    pub verbose: bool,
    /// `std::cout`'s format (it keeps ANTs' `std::scientific` after the first iteration line).
    pub cout: OStream,
    /// The program whose refusals larmorx writes ("larmorx: antsRegistration: ...").
    pub program: &'static str,
}

impl<'a> Log<'a> {
    pub fn new(out: &'a mut dyn Write, err: &'a mut dyn Write, verbose: bool) -> Self {
        Log {
            out,
            err,
            verbose,
            cout: OStream::default(),
            program: "antsRegistration",
        }
    }

    /// `Logger() << s`.
    pub fn logger(&mut self, s: &str) {
        if self.verbose {
            let _ = self.out.write_all(s.as_bytes());
        }
    }

    /// `std::cout << s`, verbose or not.
    pub fn cout(&mut self, s: &str) {
        let _ = self.out.write_all(s.as_bytes());
    }

    /// `std::cerr << s`.
    pub fn cerr(&mut self, s: &str) {
        let _ = self.err.write_all(s.as_bytes());
    }

    /// A floating value as the logger's stream prints it now.
    pub fn f(&self, v: f64) -> String {
        self.cout.float(v)
    }
}

/// The metric's sampling strategy (`RegistrationHelper::SamplingStrategy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampling {
    None,
    Regular,
    Random,
}

/// `RegistrationHelper::Metric`.
#[derive(Clone, Debug)]
pub struct Metric<R, const D: usize> {
    /// `None` for an unknown name (`IllegalMetric`).
    pub kind: Option<MetricKind>,
    pub fixed: Option<Arc<Image<R, D>>>,
    pub moving: Option<Arc<Image<R, D>>>,
    pub stage: usize,
    pub weighting: R,
    pub sampling: Sampling,
    pub number_of_bins: i32,
    pub radius: u32,
    pub use_gradient_filter: bool,
    pub use_boundary_points_only: bool,
    pub point_set_sigma: R,
    pub evaluation_k_neighborhood: R,
    pub alpha: R,
    pub use_anisotropic_covariances: bool,
    pub sampling_percentage: R,
    pub intensity_distance_sigma: R,
    pub euclidean_distance_sigma: R,
    /// The labelled point sets (`ICP`, `PSE`, `JHCT`), fixed and moving.
    pub labeled: Option<FixedMoving<LabeledRead<D>>>,
    /// The intensity point sets (`IGDM`), fixed and moving.
    pub intensity: Option<FixedMoving<IntensityPointSet<R, D>>>,
}

/// A metric's fixed and moving point sets.
pub type FixedMoving<T> = (Arc<T>, Arc<T>);

/// `RegistrationHelper::TransformMethod` (the fields `PrintState` shows).
#[derive(Clone, Debug)]
pub struct TransformMethod<R> {
    pub method: XfrmMethod,
    /// The name the stage was given, in lower case (`TransformTypeNames`: it names the stage's
    /// files when the output transforms are not collapsed).
    pub name: String,
    pub gradient_step: R,
    pub update_field_variance: R,
    pub total_field_variance: R,
    pub update_field_time_sigma: R,
    pub total_field_time_sigma: R,
    pub number_of_time_indices: u32,
    /// `BSplineSyN`, `BSplineDisplacementField`: `m_SplineOrder` (default 3).
    pub spline_order: u32,
    /// `BSplineSyN`, `BSplineDisplacementField`: `m_UpdateFieldMeshSizeAtBaseLevel` and
    /// `m_TotalFieldMeshSizeAtBaseLevel` (any length; ANTs checks it against the dimension
    /// when the stage runs).
    pub update_field_mesh: Vec<u32>,
    pub total_field_mesh: Vec<u32>,
    /// `BSpline`: `m_MeshSizeAtBaseLevel`.
    pub mesh_size: Vec<u32>,
    /// `Exponential`: `m_VelocityFieldVarianceInVarianceSpace`.
    pub velocity_field_variance: R,
    /// `BSplineExponential`: `m_VelocityFieldMeshSizeAtBaseLevel`; `TimeVaryingBSplineVelocityField`:
    /// `m_VelocityFieldMeshSize` (space and time).
    pub velocity_field_mesh: Vec<u32>,
    /// `TimeVaryingBSplineVelocityField`: `m_NumberOfTimePointSamples` (default 4).
    pub number_of_time_point_samples: u32,
}

impl<R: Real> TransformMethod<R> {
    /// A linear stage's method (`Add*Transform(gradientStep)`).
    pub fn linear(method: XfrmMethod, gradient_step: R) -> Self {
        TransformMethod {
            method,
            name: method.as_str().to_lowercase(),
            gradient_step,
            update_field_variance: R::ZERO,
            total_field_variance: R::ZERO,
            update_field_time_sigma: R::ZERO,
            total_field_time_sigma: R::ZERO,
            number_of_time_indices: 0,
            spline_order: 3,
            update_field_mesh: Vec::new(),
            total_field_mesh: Vec::new(),
            mesh_size: Vec::new(),
            velocity_field_variance: R::ZERO,
            velocity_field_mesh: Vec::new(),
            number_of_time_point_samples: 4,
        }
    }
}

/// The registration as ANTs' helper holds it.
pub struct RegistrationHelper<R, const D: usize> {
    pub metrics: Vec<Metric<R, D>>,
    pub transforms: Vec<TransformMethod<R>>,
    pub output_prefix: String,
    pub iterations: Vec<Vec<u32>>,
    pub convergence_thresholds: Vec<R>,
    pub convergence_window_sizes: Vec<u32>,
    pub smoothing_sigmas: Vec<Vec<f32>>,
    pub sigmas_in_physical_units: Vec<bool>,
    pub restrict_deformation: Vec<Vec<R>>,
    pub shrink_factors: Vec<Vec<u32>>,
    pub use_histogram_matching: bool,
    pub winsorize: bool,
    pub lower_quantile: R,
    pub upper_quantile: R,
    /// `SetRegistrationRandomSeed` (0: none; larmorx then uses [`RegistrationHelper::default_seed`]).
    pub random_seed: i32,
    /// The seed used where ANTs would seed from the clock.
    pub default_seed: i32,
    pub print_similarity_measure_interval: u32,
    pub write_interval_volumes: u32,
    pub initialize_transforms_per_stage: bool,
    /// `m_CompositeTransform`: the initial moving transforms, then each stage's result.
    pub composite: Option<Vec<Xfm<R, D>>>,
    /// Where each transform of `composite` comes from: `None` for an initial one, else the
    /// stage that computed it (a stage started from the previous transform replaces it).
    pub origins: Vec<Option<usize>>,
    /// `m_FixedInitialTransform`.
    pub fixed_initial: Option<Vec<Xfm<R, D>>>,
    /// `m_RegistrationState`: set by SyN stages (the composite before the stage, then the
    /// fixed-to-middle and moving-to-middle transforms) and by `--restore-state`.
    pub registration_state: Option<Vec<Xfm<R, D>>>,
    pub fixed_masks: Vec<Option<Mask<D>>>,
    pub moving_masks: Vec<Option<Mask<D>>>,
    pub n_threads: usize,
    /// Warnings ITK printed to `std::cerr` (`itkWarningMacro`).
    pub warnings: Vec<String>,
    /// The D13 mode (ANTS-49: a linear stage that throws).
    pub upstream_defects: UpstreamDefects,
    /// The defects that changed this run, or would have.
    pub notices: Vec<Notice>,
}

impl<R: Compute, const D: usize> Default for RegistrationHelper<R, D> {
    fn default() -> Self {
        RegistrationHelper {
            metrics: Vec::new(),
            transforms: Vec::new(),
            output_prefix: String::new(),
            iterations: Vec::new(),
            convergence_thresholds: Vec::new(),
            convergence_window_sizes: Vec::new(),
            smoothing_sigmas: Vec::new(),
            sigmas_in_physical_units: Vec::new(),
            restrict_deformation: Vec::new(),
            shrink_factors: Vec::new(),
            use_histogram_matching: true,
            winsorize: false,
            lower_quantile: R::ZERO,
            upper_quantile: R::ONE,
            random_seed: 0,
            default_seed: DEFAULT_SEED,
            print_similarity_measure_interval: 0,
            write_interval_volumes: 0,
            initialize_transforms_per_stage: false,
            composite: None,
            origins: Vec::new(),
            fixed_initial: None,
            registration_state: None,
            fixed_masks: Vec::new(),
            moving_masks: Vec::new(),
            n_threads: 1,
            warnings: Vec::new(),
            upstream_defects: UpstreamDefects::Fix,
            notices: Vec::new(),
        }
    }
}

/// `InitializeWithPreviousLinearTransform`: the stage's transform `output` (class name without
/// `Transform`: `name`) set from the composite's last transform where ANTs knows how
/// (translation to translation, rigid or affine; rigid to rigid or affine; affine to affine);
/// `false`, after ANTs' messages, otherwise.
pub(crate) fn initialize_with_previous<R: Compute, const D: usize>(
    log: &mut Log<'_>,
    previous: Option<&Xfm<R, D>>,
    name: &str,
    output: &mut Xfm<R, D>,
) -> bool {
    let Some(previous) = previous else {
        log.logger("ERROR: INITIALIZATION RETURNS FALSE. Previous Linear Transform is Null\n");
        return false;
    };
    let previous_class = previous.class();
    log.logger(&format!(
        "Try to initialize the current {name} from previous {previous_class}.\n"
    ));
    let failed = |log: &mut Log<'_>| {
        log.logger("WARNING: Initialization Failed\n");
        false
    };
    let rigid = matches!(previous_class, "Euler3DTransform" | "Euler2DTransform");
    match (name, output) {
        ("Translation", Xfm::Translation { offset }) => match previous {
            Xfm::Translation { offset: o } if previous_class == "TranslationTransform" => {
                *offset = *o;
                true
            }
            _ => failed(log),
        },
        ("Euler2D" | "Euler3D", Xfm::Linear(out)) => {
            *out = LinearXfm::new(out.kind.clone());
            match previous {
                Xfm::Translation { offset } => {
                    out.set_offset(*offset);
                    true
                }
                Xfm::Linear(prev) if rigid => {
                    // SetFixedParameters (the centre, and Euler3D's ZYX flag), SetParameters.
                    let fixed = previous.fixed_parameters();
                    if let larmorx_registration::transform::Kind::Euler3D { zyx } = &mut out.kind {
                        *zyx = fixed.get(3).is_some_and(|&v| v != 0.0);
                    }
                    out.set_center(std::array::from_fn(|i| R::r(fixed[i])));
                    out.set_parameters(&prev.parameters()).is_ok()
                }
                _ => failed(log),
            }
        }
        ("Affine", Xfm::Linear(out)) => {
            *out = LinearXfm::new(out.kind.clone());
            match previous {
                Xfm::Translation { offset } => {
                    out.set_offset(*offset);
                    true
                }
                Xfm::Linear(prev) if rigid => {
                    out.set_center(prev.center);
                    out.set_matrix(prev.matrix);
                    out.set_translation(prev.translation);
                    true
                }
                Xfm::Linear(prev) if previous_class == "AffineTransform" => {
                    let fixed = previous.fixed_parameters();
                    out.set_center(std::array::from_fn(|i| R::r(fixed[i])));
                    out.set_parameters(&prev.parameters()).is_ok()
                }
                _ => failed(log),
            }
        }
        _ => failed(log),
    }
}

/// The seed larmorx uses where ANTs, given no seed, seeds its sampling from the clock (its
/// result then changes from run to run): the Mersenne twister's own default seed in ITK.
pub const DEFAULT_SEED: i32 = 121_212;

/// Why `DoRegistration` failed: what ANTs printed has been logged; the exit status is 1.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct RegistrationFailed(pub String);

/// `ShrinkFactorsPerDimension` (`CalculateShrinkFactorsPerDimension`): the factor for the
/// axis of smallest spacing, and for each other axis the factor (up to it, preferring the
/// smaller on ties) whose shrunk spacing is closest to that axis's.
pub fn shrink_factors_per_dimension<const D: usize>(factor: u32, spacing: &[f64; D]) -> [usize; D] {
    let mut min_spacing = spacing[0];
    let mut min_index = 0;
    for (n, &s) in spacing.iter().enumerate().skip(1) {
        if min_spacing > s {
            min_spacing = s;
            min_index = n;
        }
    }
    let mut out = [0usize; D];
    out[min_index] = factor as usize;
    let new_min = spacing[min_index] * f64::from(factor);
    for n in 0..D {
        if out[n] == 0 {
            let mut best = (spacing[n] * f64::from(factor) - new_min).abs();
            let mut best_factor = factor;
            let mut f = factor;
            while f > 1 {
                f -= 1;
                let d = (spacing[n] * f64::from(f) - new_min).abs();
                if d <= best {
                    best = d;
                    best_factor = f;
                }
            }
            out[n] = best_factor as usize;
        }
    }
    out
}

/// ITK's `Print` of an image (`PrintState`'s "Fixed image = ..."): object addresses and
/// modification times are not reproducible and are printed as 0.
pub fn itk_image_print<R: Compute, const D: usize>(image: &Image<R, D>) -> String {
    let fmt = OStream::default();
    let ints = |v: &[i64]| -> String {
        format!(
            "[{}]",
            v.iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let s = &image.space;
    let size: Vec<i64> = s.size.iter().map(|&n| n as i64).collect();
    let region = |name: &str| -> String {
        format!(
            "  {name}: \n    Dimension: {D}\n    Index: {}\n    Size: {}\n",
            ints(&s.start),
            ints(&size)
        )
    };
    let matrix = |m: &[[f64; D]; D]| -> String {
        let mut out = String::new();
        for row in m {
            let r: Vec<String> = row.iter().map(|&v| fmt.float(v)).collect();
            out.push_str(&r.join(" "));
            out.push('\n');
        }
        out
    };
    let mut out = String::new();
    out.push_str("Image (0x0)\n");
    out.push_str(&format!(
        "  RTTI typeinfo:   itk::Image<{}, {D}u>\n",
        R::ITK_NAME
    ));
    out.push_str("  Reference Count: 2\n  Modified Time: 0\n  Debug: Off\n  Object Name: \n");
    out.push_str("  Observers: \n    none\n  Source: (none)\n  Source output name: (none)\n");
    out.push_str("  Release Data: Off\n  Data Released: False\n  Global Release Data: Off\n");
    out.push_str("  PipelineMTime: 0\n  UpdateMTime: 0\n  RealTimeStamp: 0 seconds \n");
    out.push_str(&region("LargestPossibleRegion"));
    out.push_str(&region("BufferedRegion"));
    out.push_str(&region("RequestedRegion"));
    out.push_str(&format!("  Spacing: {}\n", fmt.array(&s.spacing)));
    out.push_str(&format!("  Origin: {}\n", fmt.array(&s.origin)));
    out.push_str(&format!("  Direction: \n{}\n", matrix(&s.direction)));
    out.push_str(&format!(
        "  IndexToPointMatrix: \n{}\n",
        matrix(&s.index_to_point)
    ));
    out.push_str(&format!(
        "  PointToIndexMatrix: \n{}\n",
        matrix(&s.point_to_index)
    ));
    out.push_str(&format!(
        "  Inverse Direction: \n{}\n",
        matrix(&s.inverse_direction)
    ));
    out.push_str("  PixelContainer: \n    ImportImageContainer (0x0)\n");
    out.push_str(&format!(
        "      RTTI typeinfo:   itk::ImportImageContainer<unsigned long, {}>\n",
        R::ITK_NAME
    ));
    out.push_str("      Reference Count: 1\n      Modified Time: 0\n      Debug: Off\n");
    out.push_str("      Object Name: \n      Observers: \n        none\n      Pointer: 0x0\n");
    out.push_str(&format!(
        "      Container manages memory: true\n      Size: {}\n      Capacity: {}\n\n",
        s.len(),
        s.len()
    ));
    out
}

/// ITK's `Print` of a point set (`PrintState`'s "Fixed labeled point set = ..."): `pixel` is
/// the point data's C++ type; addresses and modification times are printed as 0. `data`: the
/// size of the point data container (`None`: a null container).
pub fn point_set_print<const D: usize>(
    pixel: &str,
    points: usize,
    state: OutputState,
    data: Option<usize>,
) -> String {
    let (regions, region) = match state {
        OutputState::Updated => (1, 0),
        OutputState::Grafted => (0, -1),
    };
    let mut out = String::new();
    out.push_str("PointSet (0x0)\n");
    // The demangled name keeps a blank between closing brackets.
    let last = if pixel.ends_with('>') {
        format!("{pixel} ")
    } else {
        pixel.to_owned()
    };
    out.push_str(&format!(
        "  RTTI typeinfo:   itk::PointSet<{pixel}, {D}u, itk::DefaultStaticMeshTraits<{pixel}, {D}u, {D}u, float, float, {last}> >\n"
    ));
    out.push_str("  Reference Count: 2\n  Modified Time: 0\n  Debug: Off\n  Object Name: \n");
    out.push_str("  Observers: \n    none\n  Source: (none)\n  Source output name: (none)\n");
    out.push_str("  Release Data: Off\n  Data Released: False\n  Global Release Data: Off\n");
    out.push_str("  PipelineMTime: 0\n  UpdateMTime: 0\n  RealTimeStamp: 0 seconds \n");
    out.push_str(&format!("  Number Of Points: {points}\n"));
    out.push_str(&format!(
        "  Requested Number Of Regions: {regions}\n  Requested Region: {region}\n  Buffered Region: -1\n  Maximum Number Of Regions: 1\n"
    ));
    match data {
        Some(n) => out.push_str(&format!(
            "  Point Data Container pointer: 0x0\n  Size of Point Data Container: {n}\n\n"
        )),
        None => {
            out.push_str("  Point Data Container pointer: 0\n  Size of Point Data Container: 0\n\n")
        }
    }
    out
}

/// Where `--write-interval-volumes` writes (the command line's image store): the original moving
/// image resampled onto the original fixed image's grid by the moving transforms, linearly,
/// written as `name`; ANTs' messages if it cannot be written.
pub trait IntervalSink<R, const D: usize> {
    fn write_interval_volume(&mut self, log: &mut Log<'_>, name: &str, moving: &[Xfm<R, D>]);
}

/// The full-scale similarity's inputs (`--print-similarity-measure-interval`).
struct FullScale<R, const D: usize> {
    interval: u32,
    fixed: Arc<Image<R, D>>,
    moving: Arc<Image<R, D>>,
    n_threads: usize,
}

/// The observer's copy of a composite's transforms (`CreateAnother()`, `SetParameters`, then
/// `SetFixedParameters`): a new displacement field transform has no field when its
/// parameters are set, and `SetParameters` throws (ANTS-75). The exception of the first field,
/// if any.
fn field_copy_error<R: Real, const D: usize>(transforms: &[Xfm<R, D>]) -> Option<ItkException> {
    // A new BSplineTransform has a mesh of 1: D·4^D parameters.
    let default_bspline = D * 4usize.pow(D as u32);
    transforms.iter().find_map(|t| match t {
        Xfm::BSpline(b) if b.number_of_parameters() != default_bspline => Some(ItkException::new(
            "Modules/Core/Transform/include/itkBSplineBaseTransform.hxx",
            50,
            "BSplineTransform",
            format!(
                "Mismatch between parameters size {} and expected number of parameters {default_bspline}",
                b.number_of_parameters()
            ),
        )),
        Xfm::Field(f) => Some(ItkException::new(
            "Modules/Filtering/DisplacementField/include/itkDisplacementFieldTransform.h",
            281,
            f.class(),
            format!(
                "Input parameters size ({}) does not match internal size (0).",
                t.number_of_parameters()
            ),
        )),
        _ => None,
    })
}

/// ANTs' iteration observer of a linear stage (`antsRegistrationOptimizerCommandIterationUpdate`).
struct IterationObserver<'l, 'a, 's, 'k, R, const D: usize> {
    log: &'l mut Log<'a>,
    iterations: Vec<u32>,
    current_level: usize,
    clock: Instant,
    last: f64,
    full_scale: Option<FullScale<R, D>>,
    /// `--print-similarity-measure-interval` (0: off).
    full_scale_interval: u32,
    /// The first metric has no images (a point-set metric): ANTs' observer computes the
    /// full-scale similarity and writes the interval volumes from null images, and crashes.
    no_images: bool,
    /// `--write-interval-volumes` (0: off), the stage, the output prefix and the writer.
    write_interval: u32,
    stage: usize,
    prefix: String,
    sink: Option<&'s mut (dyn IntervalSink<R, D> + 'k)>,
    fixed_initial: Option<Composite<R, D>>,
    floor: &'s IndexFloor,
    warnings: Vec<String>,
    /// ANTS-75 reproduced: the transform copies throw on a displacement field.
    reproduce_copies: bool,
    /// ANTS-75's condition met.
    ants_75: bool,
}

impl<R: Compute, const D: usize> IterationObserver<'_, '_, '_, '_, R, D> {
    /// The observer's copies of `transforms` (ANTS-75): ITK's exception when reproduced,
    /// else the transforms used as they are.
    fn copy(&mut self, transforms: &[Xfm<R, D>]) -> Result<(), ItkException> {
        if let Some(e) = field_copy_error(transforms) {
            self.ants_75 = true;
            if self.reproduce_copies {
                return Err(e);
            }
        }
        Ok(())
    }
}

impl<'p, R: Compute, const D: usize> Observer<R, LevelProblem<'p, R, D>>
    for IterationObserver<'_, '_, '_, '_, R, D>
{
    fn iteration(
        &mut self,
        state: &IterationState<R>,
        number_of_iterations: &mut usize,
        _problem: &mut LevelProblem<'p, R, D>,
    ) -> Result<(), ItkException> {
        let current = state.iteration + 1;
        if current == 1 {
            *number_of_iterations = self.iterations[self.current_level] as usize;
            self.current_level += 1;
            if self.full_scale_interval != 0 {
                self.log.logger(&format!(
                    "DIAGNOSTIC,Iteration,metricValue,convergenceValue,ITERATION_TIME_INDEX,SINCE_LAST,FullScaleCCInterval={}\n",
                    self.full_scale_interval
                ));
            } else {
                self.log.logger(
                    "DIAGNOSTIC,Iteration,metricValue,convergenceValue,ITERATION_TIME_INDEX,SINCE_LAST\n",
                );
            }
        }
        // ITK's output window prints the metric's warnings as they happen.
        for w in _problem.warnings.drain(..) {
            self.log.cerr(&w);
            self.warnings.push(w);
        }
        let now = self.clock.elapsed().as_secs_f64();
        let last_iteration = *number_of_iterations as u32;
        let current32 = current as u32;
        let due = |interval: u32| {
            interval != 0
                && (current32 == 1
                    || current32.is_multiple_of(interval)
                    || current32 == last_iteration)
        };
        let mut full_scale_value = R::ZERO;
        if self.no_images && (due(self.full_scale_interval) || due(self.write_interval)) {
            return Err(ItkException::new(
                method::CRASH_FILE,
                0,
                "",
                if due(self.full_scale_interval) {
                    "--print-similarity-measure-interval with a point-set metric first: ANTs' observer computes the full-scale similarity of null images"
                } else {
                    "--write-interval-volumes with a point-set metric first: ANTs' observer resamples a null image"
                },
            ));
        }
        if self.full_scale.as_ref().is_some_and(|f| due(f.interval)) {
            // UpdateFullScaleMetricValue copies the fixed composite's and the moving
            // composite's transforms (CreateAnother, SetParameters, SetFixedParameters): a
            // displacement field has no field yet when its parameters are set, and throws.
            if let Some(fixed) = self.fixed_initial.clone() {
                self.copy(&fixed.transforms)?;
            }
            self.copy(&_problem.moving.transforms)?;
        }
        if let Some(f) = &self.full_scale
            && due(f.interval)
        {
            let mut printed = Vec::new();
            full_scale_value = larmorx_registration::method::full_scale_cc(
                &f.fixed,
                &f.moving,
                self.fixed_initial.clone(),
                &_problem.moving,
                self.floor,
                f.n_threads,
                &mut printed,
            )?;
            for w in printed {
                self.log.cerr(&w);
                self.warnings.push(w);
            }
        }
        if due(self.write_interval) {
            // WriteIntervalVolumes copies the moving composite's transforms first.
            self.copy(&_problem.moving.transforms)?;
            let name = format!(
                "{}Stage{}_level{}_Iter{:04}.nii.gz",
                self.prefix,
                self.stage + 1,
                self.current_level,
                current
            );
            self.log.cout(&format!("*{name}\n"));
            if let Some(sink) = self.sink.as_deref_mut() {
                sink.write_interval_volume(self.log, &name, &_problem.moving.transforms);
            }
        } else {
            self.log.logger(" ");
        }
        let sci12 = OStream {
            scientific: true,
            precision: 12,
        };
        let sci4 = OStream {
            scientific: true,
            precision: 4,
        };
        let mut line = format!(
            "2DIAGNOSTIC, {:>5}, {}, {}, {}, {}, ",
            current,
            sci12.float(state.value.to_f64()),
            sci12.float(state.convergence.to_f64()),
            sci4.float(now),
            sci4.float(now - self.last)
        );
        let printed =
            self.full_scale.is_some() && full_scale_value.to_f64().abs() > R::r(1e-7).to_f64();
        if printed {
            line.push_str(&sci12.float(full_scale_value.to_f64()));
        }
        line.push('\n');
        self.log.logger(&line);
        // The stream keeps the last precision set: 4 (the time since the last line), or 12
        // after the full-scale similarity.
        if self.log.verbose {
            self.log.cout = if printed { sci12 } else { sci4 };
        }
        self.last = now;
        Ok(())
    }
}

impl<R: Compute, const D: usize> RegistrationHelper<R, D> {
    /// `PrintState()`.
    fn print_state(&self, log: &mut Log<'_>) {
        let mut s = format!(
            "Dimension = {D}\nNumber of stages = {}\nUse histogram matching = {}\nWinsorize image intensities = {}\n  Lower quantile = {}\n  Upper quantile = {}\n\n\n",
            self.transforms.len(),
            self.use_histogram_matching,
            self.winsorize,
            log.f(self.lower_quantile.to_f64()),
            log.f(self.upper_quantile.to_f64()),
        );
        for i in 0..self.transforms.len() {
            s.push_str(&format!("Stage {} State\n", i + 1));
            let m = &self.metrics[i];
            let t = &self.transforms[i];
            let name = m.kind.map_or("Illegal", |k| k.as_str());
            if !m.kind.is_some_and(|k| k.is_point_set()) {
                let image = |i: &Option<Arc<Image<R, D>>>| match i {
                    Some(i) => itk_image_print(i),
                    None => "(none)\n".into(),
                };
                s.push_str(&format!(
                    "   Image metric = {name}\n     Fixed image = {}     Moving image = {}     Weighting = {}\n     Sampling strategy = {}\n     Number of bins = {}\n     Radius = {}\n     Sampling percentage  = {}\n",
                    image(&m.fixed),
                    image(&m.moving),
                    log.f(m.weighting.to_f64()),
                    match m.sampling {
                        Sampling::Random => "random",
                        Sampling::Regular => "regular",
                        Sampling::None => "none",
                    },
                    m.number_of_bins,
                    m.radius,
                    log.f(m.sampling_percentage.to_f64()),
                ));
            } else if m.kind == Some(MetricKind::Igdm) {
                let print = |set: Option<&Arc<IntensityPointSet<R, D>>>| match set {
                    Some(set) => point_set_print::<D>(
                        &format!("itk::Array<{}>", R::ITK_NAME),
                        set.points.len(),
                        OutputState::Grafted,
                        Some(set.data.len()),
                    ),
                    None => "0\n".into(),
                };
                let (f, mv) = match &m.intensity {
                    Some((f, mv)) => (Some(f), Some(mv)),
                    None => (None, None),
                };
                s.push_str(&format!(
                    "   Point Set Metric = {name}\n     Fixed intensity point set = {}     Moving intensity point set = {}     Weighting = {}\n     Intensity distance sigma = {}\n     Euclidean distance sigma = {}\n     Evaluation K neighborhood = {}\n",
                    print(f),
                    print(mv),
                    log.f(m.weighting.to_f64()),
                    log.f(m.intensity_distance_sigma.to_f64()),
                    log.f(m.euclidean_distance_sigma.to_f64()),
                    log.f(m.evaluation_k_neighborhood.to_f64()),
                ));
            } else {
                let print = |set: Option<&Arc<LabeledRead<D>>>| match set {
                    Some(r) => point_set_print::<D>(
                        "unsigned int",
                        r.set.points.len(),
                        r.state,
                        r.set.labels.as_ref().map(Vec::len),
                    ),
                    None => "0\n".into(),
                };
                let (f, mv) = match &m.labeled {
                    Some((f, mv)) => (Some(f), Some(mv)),
                    None => (None, None),
                };
                s.push_str(&format!(
                    "   Point Set Metric = {name}\n     Fixed labeled point set = {}     Moving labeled point set = {}     Weighting = {}\n     Use only boundary points = {}\n     Point set sigma = {}\n     Evaluation K neighborhood = {}\n     Alpha = {}\n     Use anisotropic covariances = {}\n     Sampling percentage = {}\n",
                    print(f),
                    print(mv),
                    log.f(m.weighting.to_f64()),
                    m.use_boundary_points_only,
                    log.f(m.point_set_sigma.to_f64()),
                    log.f(m.evaluation_k_neighborhood.to_f64()),
                    log.f(m.alpha.to_f64()),
                    m.use_anisotropic_covariances,
                    log.f(m.sampling_percentage.to_f64()),
                ));
            }
            s.push_str(&format!(
                "   Transform = {}\n     Gradient step = {}\n     Update field sigma (voxel space) = {}\n     Total field sigma (voxel space) = {}\n     Update field time sigma = {}\n     Total field time sigma  = {}\n     Number of time indices = {}\n     Number of time point samples = {}\n",
                t.method.as_str(),
                log.f(t.gradient_step.to_f64()),
                log.f(t.update_field_variance.to_f64()),
                log.f(t.total_field_variance.to_f64()),
                log.f(t.update_field_time_sigma.to_f64()),
                log.f(t.total_field_time_sigma.to_f64()),
                t.number_of_time_indices,
                t.number_of_time_indices,
            ));
        }
        log.logger(&s);
    }

    /// `ValidateParameters()`.
    fn validate(&self, log: &mut Log<'_>) -> Result<(), RegistrationFailed> {
        let n = self.transforms.len();
        let fail = |log: &mut Log<'_>, msg: &str| {
            log.logger(&format!("{msg}\n"));
            Err(RegistrationFailed(msg.into()))
        };
        if n == 0 {
            return fail(log, "No transformations are specified.");
        }
        if self.iterations.len() != n {
            return fail(
                log,
                "The number of iteration sets specified does not match the number of stages.",
            );
        }
        if self.shrink_factors.len() != n {
            return fail(
                log,
                "The number of shrinkFactors specified does not match the number of stages.",
            );
        }
        if self.smoothing_sigmas.len() != n {
            return fail(
                log,
                "The number of smoothing sigma sets specified does not match the number of stages.",
            );
        }
        if self.sigmas_in_physical_units.len() != n {
            return fail(
                log,
                "The number of smoothing sigma in physical units bool values does not match the number of stages.",
            );
        }
        for m in &self.metrics {
            if !m.kind.is_some_and(|k| k.is_point_set())
                && (m.fixed.is_none() || m.moving.is_none())
            {
                return fail(log, "The image metric has no fixed and/or moving image.");
            }
        }
        if self.fixed_masks.len() > 1 && self.fixed_masks.len() != n {
            return fail(
                log,
                "The number of fixed masks must be equal to 1 (use the mask for all stages) or the number of fixed masks must be equal to the number of stages.",
            );
        }
        if self.moving_masks.len() > 1 && self.moving_masks.len() != n {
            return fail(
                log,
                "The number of moving masks must be equal to 1 (i.e., use the mask for all stages) or the number of moving masks must be equal to the number of stages.",
            );
        }
        Ok(())
    }

    /// `DoRegistration()`.
    pub fn do_registration(
        &mut self,
        log: &mut Log<'_>,
        floor: &IndexFloor,
        mut sink: Option<&mut dyn IntervalSink<R, D>>,
    ) -> Result<(), RegistrationFailed> {
        let total = Instant::now();
        self.validate(log)?;
        self.print_state(log);
        let n_stages = self.transforms.len();
        log.logger(&format!("Registration using {n_stages} total stages.\n"));
        if self.composite.is_none() {
            self.composite = Some(Vec::new());
        }
        let initial = self.composite.as_ref().map_or(0, |c| c.len());
        self.origins.resize(initial, None);
        if self.fixed_initial.is_none() {
            self.fixed_initial = Some(Vec::new());
        }
        for stage in 0..n_stages {
            let timer = Instant::now();
            log.logger(&format!("\nStage {stage}\n"));
            let iterations = self.iterations[stage].clone();
            let its: Vec<String> = iterations.iter().map(|i| i.to_string()).collect();
            log.logger(&format!("  iterations = {}\n", its.join("x")));
            let threshold = self.convergence_thresholds[stage];
            log.logger(&format!(
                "  convergence threshold = {}\n",
                log.f(threshold.to_f64())
            ));
            let window = self.convergence_window_sizes[stage];
            log.logger(&format!("  convergence window size = {window}\n"));
            let levels = iterations.len();
            log.logger(&format!("  number of levels = {levels}\n"));
            let fixed_mask = match self.fixed_masks.len() {
                0 => None,
                1 => self.fixed_masks[0].clone(),
                _ => self.fixed_masks[stage].clone(),
            };
            let moving_mask = match self.moving_masks.len() {
                0 => None,
                1 => self.moving_masks[0].clone(),
                _ => self.moving_masks[stage].clone(),
            };
            let stage_metrics: Vec<Metric<R, D>> = self
                .metrics
                .iter()
                .filter(|m| m.stage == n_stages - stage - 1)
                .cloned()
                .collect();
            let mut prepared: Vec<StageMetric<R, D>> = Vec::new();
            for m in &stage_metrics {
                let weight = log.f(m.weighting.to_f64());
                let gradient = u8::from(m.use_gradient_filter);
                let kind = match m.kind {
                    Some(MetricKind::Cc) => {
                        log.logger(&format!(
                            "  using the CC metric (radius = {}, weight = {weight}, use gradient filter = {gradient})\n",
                            m.radius
                        ));
                        MethodMetric::Cc {
                            radius: m.radius as usize,
                        }
                    }
                    Some(MetricKind::Mattes) => {
                        log.logger(&format!(
                            "  using the Mattes MI metric (number of bins = {}, weight = {weight}, use gradient filter = {gradient})\n",
                            m.number_of_bins
                        ));
                        MethodMetric::Mattes {
                            bins: m.number_of_bins.max(0) as usize,
                        }
                    }
                    Some(MetricKind::Mi) => {
                        log.logger(&format!(
                            "  using the joint histogram MI metric (number of bins = {}, weight = {weight}, use gradient filter = {gradient})\n",
                            m.number_of_bins
                        ));
                        let correct_marginals = self.upstream_defects.fix();
                        push_once(
                            &mut self.notices,
                            Notice::new(
                                &defects::ITK_18,
                                self.upstream_defects,
                                if correct_marginals {
                                    "each image's marginal density is its own; ANTs swaps them"
                                } else {
                                    "the marginal densities are swapped, as in ANTs"
                                },
                            ),
                        );
                        MethodMetric::Mi {
                            bins: m.number_of_bins.max(0) as usize,
                            correct_marginals,
                        }
                    }
                    Some(MetricKind::MeanSquares) => {
                        log.logger(&format!(
                            "  using the MeanSquares metric ( weight = {weight}, use gradient filter = {gradient})\n"
                        ));
                        MethodMetric::MeanSquares
                    }
                    Some(MetricKind::Demons) => {
                        log.logger(&format!(
                            "  using the Demons metric ( weight = {weight}, use gradient filter = {gradient})\n"
                        ));
                        MethodMetric::Demons
                    }
                    Some(MetricKind::Gc) => {
                        log.logger(&format!(
                            "  using the global correlation metric ( weight = {weight}, use gradient filter = {gradient})\n"
                        ));
                        MethodMetric::Gc
                    }
                    Some(k) => {
                        log.logger(&format!(
                            "  using the {} metric (weight = {weight})\n",
                            k.as_str()
                        ));
                        let kind = match k {
                            MetricKind::Icp => PointSetMetricKind::Icp,
                            MetricKind::Pse => PointSetMetricKind::Pse {
                                sigma: m.point_set_sigma.to_f64() as f32,
                                k: m.evaluation_k_neighborhood.to_f64() as u32 as usize,
                            },
                            MetricKind::Jhct => PointSetMetricKind::Jhct {
                                sigma: m.point_set_sigma,
                                k: m.evaluation_k_neighborhood.to_f64() as u32 as usize,
                                alpha: m.alpha,
                                anisotropic: m.use_anisotropic_covariances,
                            },
                            _ => PointSetMetricKind::Igdm {
                                intensity_sigma: m.intensity_distance_sigma,
                                euclidean_sigma: m.euclidean_distance_sigma,
                                k: m.evaluation_k_neighborhood.to_f64() as u32 as usize,
                            },
                        };
                        let inputs = match (&m.labeled, &m.intensity) {
                            (Some((f, mv)), _) => PointSetInputs::Labeled {
                                fixed: Arc::new(f.set.clone()),
                                moving: Arc::new(mv.set.clone()),
                            },
                            (None, Some((f, mv))) => PointSetInputs::Intensity {
                                fixed: Arc::clone(f),
                                moving: Arc::clone(mv),
                            },
                            (None, None) => unreachable!("read by the command line"),
                        };
                        prepared.push(StageMetric::PointSet(Box::new(PointSetStageMetric {
                            metric: PointSetMetric::new(
                                kind,
                                inputs,
                                PointSetCorrections::all(self.upstream_defects.fix()),
                            ),
                            fixed_mask: fixed_mask.clone(),
                            weight: m.weighting,
                        })));
                        continue;
                    }
                    None => {
                        log.logger("ERROR: Unrecognized metric. \n");
                        return Err(RegistrationFailed("ERROR: Unrecognized metric. ".into()));
                    }
                };
                let (Some(fixed), Some(moving)) = (&m.fixed, &m.moving) else {
                    unreachable!("validated");
                };
                let mut preprocessing = String::new();
                if self.winsorize {
                    preprocessing.push_str("  preprocessing:  winsorizing the image intensities\n");
                }
                let lq = self.lower_quantile.to_f64() as f32;
                let uq = self.upper_quantile.to_f64() as f32;
                let pf = larmorx_registration::preprocess::preprocess(&fixed.data, lq, uq, None);
                let mut pm =
                    larmorx_registration::preprocess::preprocess(&moving.data, lq, uq, None);
                if self.use_histogram_matching {
                    preprocessing.push_str("  preprocessing:  histogram matching the images\n");
                    pm = larmorx_registration::preprocess::preprocess(
                        &moving.data,
                        lq,
                        uq,
                        Some(&pf),
                    );
                }
                log.logger(&preprocessing);
                prepared.push(StageMetric::Image(ImageStageMetric {
                    kind,
                    fixed: Arc::new(fixed.with_data(pf)),
                    moving: Arc::new(moving.with_data(pm)),
                    fixed_mask: fixed_mask.clone(),
                    moving_mask: moving_mask.clone(),
                    use_gradient_filter: m.use_gradient_filter,
                    weight: m.weighting,
                }));
            }
            let factors = &self.shrink_factors[stage];
            if factors.len() != levels {
                let msg = format!(
                    "\n\n\nERROR:  The number of shrink factors does not match the number of levels.\nShrink Factors: {}\nNumber Of Levels: {levels}\n\n\n\n",
                    factors.len()
                );
                log.logger(&msg);
                return Err(RegistrationFailed(
                    "The number of shrink factors does not match the number of levels.".into(),
                ));
            }
            // The helper's virtual domain image: the first metric's (an image metric's fixed
            // image, a point-set metric's fixed mask). Without one ANTs reads the spacing of a
            // null image and crashes.
            let Some(virtual_spacing) = prepared
                .iter()
                .find_map(|m| m.virtual_domain().map(|s| s.spacing))
            else {
                return Err(self.crash(
                    log,
                    "a stage of point-set metrics needs a fixed mask (-x) to define its virtual domain: ANTs reads the spacing of a null image",
                ));
            };
            let mut per_level = Vec::new();
            for (n, &f) in factors.iter().enumerate() {
                let s = shrink_factors_per_dimension(f, &virtual_spacing);
                let shown: Vec<String> = s.iter().map(|v| v.to_string()).collect();
                log.logger(&format!(
                    "  Shrink factors (level {} out of {levels}): [{}]\n",
                    n + 1,
                    shown.join(", ")
                ));
                per_level.push(s);
            }
            let sigmas = &self.smoothing_sigmas[stage];
            if sigmas.len() != levels {
                log.logger(
                    "ERROR:  The number of smoothing sigmas does not match the number of levels.\n",
                );
                return Err(RegistrationFailed(
                    "The number of smoothing sigmas does not match the number of levels.".into(),
                ));
            }
            let sigmas_r: Vec<R> = sigmas.iter().map(|&s| R::r(f64::from(s))).collect();
            // `itk::Array<R>`'s `operator<<` prints with `ConvertNumberToString` (the
            // shortest round trip), whatever the stream's format.
            let shown: Vec<String> = sigmas_r
                .iter()
                .map(|s| match R::PRECISION {
                    larmorx_core::Precision::Double => {
                        larmorx_io::itk_transform::itk_number(s.to_f64())
                    }
                    larmorx_core::Precision::Float => {
                        larmorx_io::itk_transform::itk_number_f32(s.to_f64() as f32)
                    }
                })
                .collect();
            log.logger(&format!(
                "  smoothing sigmas per level: [{}]\n",
                shown.join(", ")
            ));
            let m0 = &stage_metrics[0];
            let percentage = m0.sampling_percentage.to_f64() as f32;
            let sampling = match m0.sampling {
                Sampling::Random => {
                    log.logger(&format!(
                        "  random sampling (percentage = {})\n",
                        log.f(f64::from(percentage))
                    ));
                    SamplingStrategy::Random
                }
                Sampling::Regular => {
                    log.logger(&format!(
                        "  regular sampling (percentage = {})\n",
                        log.f(f64::from(percentage))
                    ));
                    SamplingStrategy::Regular
                }
                Sampling::None => {
                    log.logger("  Using default NONE metricSamplingStrategy \n");
                    SamplingStrategy::None
                }
            };
            let learning_rate = self.transforms[stage].gradient_step;
            let method = self.transforms[stage].method;
            if matches!(method, XfrmMethod::SyN | XfrmMethod::BSplineSyN) {
                let inputs = super::syn::SynInputs {
                    stage,
                    iterations: iterations.clone(),
                    threshold,
                    window,
                    levels,
                    kinds: stage_metrics.iter().map(|m| m.kind).collect(),
                    prepared,
                    shrink_factors: per_level,
                    sigmas: sigmas_r,
                    sampling,
                    percentage: R::r(f64::from(percentage)),
                };
                if method == XfrmMethod::SyN {
                    self.syn_stage(log, floor, sink.as_deref_mut(), inputs)?;
                } else {
                    self.bspline_syn_stage(log, floor, inputs)?;
                }
                let elapsed = timer.elapsed().as_secs_f64();
                log.logger(&format!(
                    "  Elapsed time (stage {stage}): {}\n\n",
                    log.f(elapsed)
                ));
                continue;
            }
            if method == XfrmMethod::TimeVaryingVelocityField {
                let inputs = super::syn::SynInputs {
                    stage,
                    iterations: iterations.clone(),
                    threshold,
                    window,
                    levels,
                    kinds: stage_metrics.iter().map(|m| m.kind).collect(),
                    prepared,
                    shrink_factors: per_level,
                    sigmas: sigmas_r,
                    sampling,
                    percentage: R::r(f64::from(percentage)),
                };
                self.tvvf_stage(log, floor, inputs)?;
                let elapsed = timer.elapsed().as_secs_f64();
                log.logger(&format!(
                    "  Elapsed time (stage {stage}): {}\n\n",
                    log.f(elapsed)
                ));
                continue;
            }
            if method == XfrmMethod::TimeVaryingBSplineVelocityField {
                let inputs = super::syn::SynInputs {
                    stage,
                    iterations: iterations.clone(),
                    threshold,
                    window,
                    levels,
                    kinds: stage_metrics.iter().map(|m| m.kind).collect(),
                    prepared,
                    shrink_factors: per_level,
                    sigmas: sigmas_r,
                    sampling,
                    percentage: R::r(f64::from(percentage)),
                };
                self.tvbsvf_stage(log, floor, inputs)?;
                let elapsed = timer.elapsed().as_secs_f64();
                log.logger(&format!(
                    "  Elapsed time (stage {stage}): {}\n\n",
                    log.f(elapsed)
                ));
                continue;
            }
            // GaussianDisplacementField, BSplineDisplacementField: ImageRegistrationMethodv4
            // optimising a displacement field with smoothing on update.
            let field_stage = matches!(
                method,
                XfrmMethod::GaussianDisplacementField | XfrmMethod::BSplineDisplacementField
            );
            if field_stage && stage_metrics[0].kind == Some(MetricKind::Igdm) {
                log.logger(
                    "Intensity point set metric is not implemented yet for the specified transform.\n",
                );
                return Err(RegistrationFailed(
                    "Intensity point set metric is not implemented yet for the specified transform."
                        .into(),
                ));
            }
            let bspline_stage = method == XfrmMethod::BSpline;
            // Exponential, BSplineExponential: ImageRegistrationMethodv4 with a gradient descent
            // optimising a constant velocity field.
            let exponential = matches!(
                method,
                XfrmMethod::Exponential | XfrmMethod::BSplineExponential
            );
            let mut output = if field_stage || bspline_stage || exponential {
                // A placeholder until the field is allocated or the B-spline's domain set
                // (after PrepareRegistrationMethod).
                Xfm::Identity
            } else {
                match self.new_transform(method) {
                    Some(t) => t,
                    None => return self.unsupported(log, &format!("{} stages", method.as_str())),
                }
            };
            let class = match method {
                XfrmMethod::GaussianDisplacementField => {
                    "GaussianSmoothingOnUpdateDisplacementFieldTransform"
                }
                XfrmMethod::BSplineDisplacementField => {
                    "BSplineSmoothingOnUpdateDisplacementFieldTransform"
                }
                XfrmMethod::BSpline => "BSplineTransform",
                XfrmMethod::Exponential => "GaussianExponentialDiffeomorphicTransform",
                XfrmMethod::BSplineExponential => "BSplineExponentialDiffeomorphicTransform",
                _ => output.class(),
            };
            // PrepareRegistrationMethod's parametersDimensionSize: the dimension for the
            // displacement fields and the B-spline transform.
            let n_parameters = if field_stage || bspline_stage || exponential {
                D
            } else {
                output.number_of_parameters()
            };
            let percentage_r = R::r(f64::from(percentage));
            if let Err(e) = method::check_sampling_percentage_levels(percentage_r.to_f64(), levels)
            {
                return Err(self.exception_in_main(log, &e));
            }
            let weights = match self.restrict_deformation.get(stage) {
                Some(w) if w.len() == n_parameters => w.clone(),
                _ => Vec::new(),
            };
            let mut optimizer = ConjugateGradientLineSearch {
                learning_rate,
                maximum_step_size: learning_rate,
                number_of_iterations: iterations.first().copied().unwrap_or(0) as usize,
                minimum_convergence_value: threshold,
                convergence_window_size: window as usize,
                lower_limit: R::ZERO,
                upper_limit: R::r(2.0),
                epsilon: R::r(0.2),
                maximum_line_search_iterations: 20,
                weights,
                estimate_learning_rate_at_each_iteration: true,
                estimate_learning_rate_once: false,
                scales: None,
                unit_equal_scales: self.upstream_defects.fix(),
                replaced_scales: None,
            };
            // PrepareRegistrationMethod: with --initialize-transforms-per-stage, the stage starts
            // from the last transform of the composite when it can, and that transform leaves
            // the composite.
            if self.initialize_transforms_per_stage && !exponential {
                let queue = self.composite.as_mut().expect("set above");
                if !queue.is_empty() {
                    log.logger(&format!(
                        "Current number of transforms in the composite transform: {}\n",
                        queue.len()
                    ));
                    for (i, t) in queue.iter().enumerate() {
                        log.logger(&format!("{}) {}\n", i + 1, t.class()));
                    }
                    let name = class.replacen("Transform", "", 1);
                    if initialize_with_previous(log, queue.last(), &name, &mut output) {
                        log.logger("Registration process is run using direct initialization!\n");
                        queue.pop();
                        self.origins.pop();
                    }
                }
            }
            // The displacement field: zero vectors on the stage's first fixed image (a
            // point-set metric first has none: ANTs allocates on a null image).
            let mut field_meshes = None;
            if field_stage {
                let Some(space) = prepared.first().and_then(|m| match m {
                    StageMetric::Image(i) => Some(i.fixed.space.clone()),
                    StageMetric::PointSet(_) => None,
                }) else {
                    return Err(self.crash(
                        log,
                        "a displacement field stage whose first metric is a point-set metric: ANTs allocates the field on the null image of its first metric",
                    ));
                };
                let t = &self.transforms[stage];
                let smoothing = if method == XfrmMethod::GaussianDisplacementField {
                    FieldSmoothing::Gaussian {
                        update_variance: t.update_field_variance,
                        total_variance: t.total_field_variance,
                    }
                } else {
                    if t.update_field_mesh.len() != D || t.total_field_mesh.len() != D {
                        log.logger("ERROR:  The mesh size(s) don't match the ImageDimension.\n");
                        return Err(RegistrationFailed(
                            "The mesh size(s) don't match the ImageDimension.".into(),
                        ));
                    }
                    let (update_mesh, total_mesh) =
                        (t.update_field_mesh.clone(), t.total_field_mesh.clone());
                    let order = t.spline_order;
                    field_meshes = Some(method::FieldMeshes {
                        order,
                        shift: self.ants_78_shift(stage, method, &update_mesh, &total_mesh),
                        update_mesh,
                        total_mesh,
                    });
                    FieldSmoothing::BSpline {
                        order,
                        update_control_points: vec![4; D],
                        total_control_points: vec![0; D],
                    }
                };
                let mut f = FieldXfm::new(
                    larmorx_registration::field::zero_field(&space),
                    None,
                    self.upstream_defects.fix(),
                );
                f.smoothing = Some(smoothing);
                output = Xfm::Field(f);
            }
            if exponential {
                // The constant velocity field: zero vectors on the stage's first preprocessed
                // fixed image, allocated first (a point-set metric first has none: ANTs
                // allocates on a null image).
                let Some(space) = prepared.first().and_then(|m| match m {
                    StageMetric::Image(i) => Some(i.fixed.space.clone()),
                    StageMetric::PointSet(_) => None,
                }) else {
                    return Err(self.crash(
                        log,
                        &format!(
                            "an {} stage whose first metric is a point-set metric: ANTs allocates the velocity field on the null image of its first metric",
                            method.as_str()
                        ),
                    ));
                };
                let t = &self.transforms[stage];
                let integration = larmorx_registration::exponential::Integration::for_stage(
                    t.number_of_time_indices,
                );
                let smoothing = if method == XfrmMethod::Exponential {
                    larmorx_registration::exponential::ExponentialSmoothing::Gaussian {
                        update_variance: t.update_field_variance.to_f64(),
                        velocity_variance: t.velocity_field_variance.to_f64(),
                    }
                } else {
                    if t.update_field_mesh.len() != D || t.velocity_field_mesh.len() != D {
                        log.logger("ERROR:  The mesh size(s) don't match the ImageDimension.\n");
                        return Err(RegistrationFailed(
                            "The mesh size(s) don't match the ImageDimension.".into(),
                        ));
                    }
                    let (update_mesh, total_mesh) =
                        (t.update_field_mesh.clone(), t.velocity_field_mesh.clone());
                    let order = t.spline_order;
                    field_meshes = Some(method::FieldMeshes {
                        order,
                        shift: self.ants_78_shift(stage, method, &update_mesh, &total_mesh),
                        update_mesh,
                        total_mesh,
                    });
                    larmorx_registration::exponential::ExponentialSmoothing::BSpline {
                        order,
                        update_control_points: vec![4; D],
                        velocity_control_points: vec![4; D],
                    }
                };
                let zero = larmorx_registration::field::zero_field(&space);
                let mut f = FieldXfm::new(zero.clone(), None, self.upstream_defects.fix());
                f.smoothing = Some(FieldSmoothing::Exponential(Box::new(
                    larmorx_registration::exponential::Exponential {
                        velocity: Arc::new(zero),
                        integration,
                        smoothing,
                    },
                )));
                output = Xfm::Field(f);
            }
            // ITK-30: GC's derivative with a displacement field being optimised.
            if (field_stage || exponential)
                && prepared
                    .iter()
                    .any(|m| matches!(m, StageMetric::Image(i) if i.kind == MethodMetric::Gc))
            {
                push_once(
                    &mut self.notices,
                    Notice::new(
                        &defects::ITK_30,
                        self.upstream_defects,
                        if self.upstream_defects.fix() {
                            format!(
                                "stage {stage}: GC's derivative is each voxel's own; ITK adds all of it to the first voxel"
                            )
                        } else {
                            format!(
                                "stage {stage}: GC's derivative is all in the first voxel, as in ITK"
                            )
                        },
                    ),
                );
            }
            // The B-spline transform: its domain is the stage's first fixed image (origin,
            // direction, and physical dimensions `spacing·(size − 1)` in R), its mesh the
            // stage's; then the identity. ANTs reads as many mesh sizes as dimensions.
            let mut bspline_mesh = None;
            let mut bspline_failure = None;
            if bspline_stage {
                let Some(space) = prepared.first().and_then(|m| match m {
                    StageMetric::Image(i) => Some(i.fixed.space.clone()),
                    StageMetric::PointSet(_) => None,
                }) else {
                    return Err(self.crash(
                        log,
                        "a BSpline stage whose first metric is a point-set metric: ANTs reads the spacing and size of the null image of its first metric",
                    ));
                };
                let sizes = &self.transforms[stage].mesh_size;
                let mesh: [usize; D] =
                    std::array::from_fn(|d| sizes.get(d).copied().unwrap_or(0) as usize);
                let physical: [f64; D] = std::array::from_fn(|d| {
                    (R::r(space.spacing[d]) * R::r((space.size[d] - 1) as f64)).to_f64()
                });
                if sizes.len() < D || mesh.contains(&0) {
                    bspline_failure = Some(if sizes.len() < D {
                        format!(
                            "{} mesh sizes for {D} dimensions: ANTs reads past the end of its list (a mesh size of 0 when that memory is 0), divides by zero and fails with garbage (ANTS-77)",
                            sizes.len()
                        )
                    } else {
                        "a mesh size of 0: ANTs divides by zero, prints vnl's SVD warnings and fails with an exception on garbage indices (ANTS-77)".to_owned()
                    });
                } else if physical.contains(&0.0) {
                    return Err(self.crash(
                        log,
                        "a BSpline stage on a fixed image of one voxel along an axis: the B-spline grid's spacing is 0, ITK's Matrix::GetInverse throws outside ANTs' try blocks",
                    ));
                } else {
                    let identity = |log: &mut Log<'_>, e: ItkException| -> RegistrationFailed {
                        log.logger(&format!("Exception caught: {}\n", e.print()));
                        RegistrationFailed(e.description)
                    };
                    let mut b = BSplineXfm::<R, D>::new_default();
                    let set = (|| {
                        b.set_domain_origin(space.origin)?;
                        b.set_domain_physical(physical)?;
                        b.set_domain_mesh(mesh)?;
                        b.set_domain_direction(space.direction)?;
                        b.set_identity();
                        Ok::<(), ItkException>(())
                    })();
                    if let Err(e) = set {
                        return Err(identity(log, e));
                    }
                    output = Xfm::BSpline(b);
                }
                bspline_mesh = Some(method::BSplineMesh { mesh, physical });
            }
            let composite = self.composite.as_ref().expect("set above").clone();
            let fixed_initial = self.fixed_initial.as_ref().expect("set above").clone();
            let seed = if self.random_seed != 0 {
                self.random_seed
            } else {
                self.default_seed
            };
            // ANTS-80: the exponential stages never tell their registration method the sigmas'
            // units, so ITK's default, millimetres, applies to sigmas given in voxels.
            let mut sigmas_in_physical_units = self.sigmas_in_physical_units[stage];
            if exponential && !sigmas_in_physical_units && sigmas_r.iter().any(|&s| s > R::ZERO) {
                let fix = self.upstream_defects.fix();
                push_once(
                    &mut self.notices,
                    Notice::new(
                        &defects::ANTS_80,
                        self.upstream_defects,
                        if fix {
                            format!(
                                "stage {stage}: the smoothing sigmas are in voxels, as given; ANTs's {} stage takes them as millimetres",
                                method.as_str()
                            )
                        } else {
                            format!(
                                "stage {stage}: the smoothing sigmas given in voxels are taken as millimetres, as in ANTs"
                            )
                        },
                    ),
                );
                if !fix {
                    sigmas_in_physical_units = true;
                }
            }
            let stage_spec = Stage {
                metrics: prepared,
                shrink_factors: per_level,
                smoothing_sigmas: sigmas_r,
                sigmas_in_physical_units,
                sampling,
                sampling_percentage: percentage_r,
                seed,
                fixed_initial: (!fixed_initial.is_empty()).then(|| Composite::new(fixed_initial)),
                moving_initial: composite.clone(),
                initialize_center: true,
                field_meshes,
                bspline_mesh,
                correct_gc_derivative: self.upstream_defects.fix(),
                correct_bspline_jacobian: self.upstream_defects.fix(),
                outside: larmorx_registration::metric::OutsideDerivatives::new(
                    !self.upstream_defects.fix(),
                ),
                n_threads: self.n_threads,
            };
            if composite.iter().any(Xfm::is_bspline) {
                let fix = self.upstream_defects.fix();
                push_once(
                    &mut self.notices,
                    Notice::new(
                        &defects::ITK_35,
                        self.upstream_defects,
                        if fix {
                            format!(
                                "stage {stage}: the B-spline transform applied after this stage's transform has its Jacobian with respect to position (the derivative of its cubic B-spline sum); ITK throws 'ComputeJacobianWithRespectToPosition not yet implemented for BSplineTransform' at the first derivative and the stage fails"
                            )
                        } else {
                            format!(
                                "stage {stage}: a B-spline transform applied after this stage's transform has no Jacobian with respect to position: the stage fails at its first derivative, as in ITK"
                            )
                        },
                    ),
                );
            }
            let t = &self.transforms[stage];
            match method {
                XfrmMethod::BSpline => {
                    let shown: Vec<u32> = std::array::from_fn::<u32, D, _>(|d| {
                        t.mesh_size.get(d).copied().unwrap_or(0)
                    })
                    .to_vec();
                    log.logger(&format!(
                        "\n*** Running bspline registration (meshSizeAtBaseLevel = {}) ***\n\n",
                        super::bspline_syn::print_array(&shown)
                    ));
                    if let Some(why) = bspline_failure {
                        let msg = format!("larmorx: antsRegistration: stage {stage}: {why}; larmorx stops\n");
                        log.cerr(&msg);
                        return Err(RegistrationFailed(msg));
                    }
                }
                XfrmMethod::GaussianDisplacementField => log.logger(&format!(
                    "\n*** Running gaussian displacement field registration (varianceForUpdateField = {}, varianceForTotalField = {}) ***\n\n",
                    log.f(t.update_field_variance.to_f64()),
                    log.f(t.total_field_variance.to_f64())
                )),
                XfrmMethod::Exponential => {
                    let t = &self.transforms[stage];
                    log.logger(&format!(
                        "\n*** Running gaussian exponential field registration (varianceForUpdateField = {}, varianceForVelocityField = {}) ***\n\n",
                        log.f(t.update_field_variance.to_f64()),
                        log.f(t.velocity_field_variance.to_f64())
                    ))
                }
                XfrmMethod::BSplineExponential => {
                    let t = &self.transforms[stage];
                    log.logger(&format!(
                        "\n*** Running bspline exponential field registration (updateMeshSizeAtBaseLevel = {}, velocityMeshSizeAtBaseLevel = {}) ***\n\n",
                        super::bspline_syn::print_array(&t.update_field_mesh),
                        super::bspline_syn::print_array(&t.velocity_field_mesh)
                    ))
                }
                XfrmMethod::BSplineDisplacementField => log.logger(&format!(
                    "\n*** Running bspline displacement field registration (updateMeshSizeAtBaseLevel = {}, totalMeshSizeAtBaseLevel = {}) ***\n\n",
                    super::bspline_syn::print_array(&t.update_field_mesh),
                    super::bspline_syn::print_array(&t.total_field_mesh)
                )),
                _ => log.logger(&format!("\n*** Running {class} registration ***\n\n")),
            }
            // SetOrigFixedImage/SetOrigMovingImage: the first metric's images, as read.
            let originals = match (&self.metrics[0].fixed, &self.metrics[0].moving) {
                (Some(f), Some(m)) => Some((Arc::clone(f), Arc::clone(m))),
                _ => None,
            };
            let full_scale = match (&originals, self.print_similarity_measure_interval) {
                (Some((f, m)), interval) if interval != 0 => Some(FullScale {
                    interval,
                    fixed: Arc::clone(f),
                    moving: Arc::clone(m),
                    n_threads: self.n_threads,
                }),
                _ => None,
            };
            let mut observer = IterationObserver::<R, D> {
                log,
                iterations: iterations.clone(),
                current_level: 0,
                clock: Instant::now(),
                last: 0.0,
                full_scale,
                full_scale_interval: self.print_similarity_measure_interval,
                no_images: originals.is_none(),
                write_interval: self.write_interval_volumes,
                stage,
                prefix: self.output_prefix.clone(),
                sink: sink.as_deref_mut(),
                fixed_initial: stage_spec.fixed_initial.clone(),
                floor,
                warnings: Vec::new(),
                reproduce_copies: !self.upstream_defects.fix(),
                ants_75: false,
            };
            let mut warnings = Vec::new();
            let mut events = PointSetEvents::default();
            // ANTS-61: ANTs' registration method holds one kind of point set, the intensity
            // sets when the stage's first metric is IGDM and the labelled ones otherwise; a
            // point-set metric of the other kind gets no input.
            let intensity_kind = stage_metrics[0].kind == Some(MetricKind::Igdm);
            let wrong: Vec<bool> = stage_metrics
                .iter()
                .map(|m| {
                    m.kind.is_some_and(|k| k.is_point_set())
                        && ((m.kind == Some(MetricKind::Igdm)) != intensity_kind)
                })
                .collect();
            let mut failed_early = None;
            if wrong.iter().any(|&w| w) {
                // A null input sets nothing: the inputs end at the last metric that has one.
                let pairs = wrong.iter().rposition(|&w| !w).map_or(0, |i| i + 1);
                let mismatch = pairs != stage_metrics.len();
                if self.upstream_defects.fix() {
                    push_once(
                        &mut self.notices,
                        Notice::new(
                            &defects::ANTS_61,
                            self.upstream_defects,
                            format!(
                                "stage {stage} runs with all its metrics; ANTs gives IGDM, or the labelled point sets, no input and {}",
                                if mismatch {
                                    "throws (the stage is dropped)"
                                } else {
                                    "crashes"
                                }
                            ),
                        ),
                    );
                } else if mismatch {
                    push_once(
                        &mut self.notices,
                        Notice::new(
                            &defects::ANTS_61,
                            self.upstream_defects,
                            format!(
                                "stage {stage}: a point-set metric without an input, ITK's exception, as in ANTs"
                            ),
                        ),
                    );
                    failed_early = Some(ItkException::new(
                        "Modules/Registration/RegistrationMethodsv4/include/itkImageRegistrationMethodv4.hxx",
                        306,
                        "ImageRegistrationMethodv4",
                        "Mismatch between number of image pairs and the number of metrics.",
                    ));
                } else {
                    return Err(self.crash(
                        log,
                        "a stage that combines IGDM with ICP, PSE or JHCT, or lists it after an image metric: ANTs casts a point-set metric to the other kind's type",
                    ));
                }
            }
            let result = match failed_early {
                Some(e) => Err(e),
                None if exponential => {
                    // optimizer2: GradientDescentOptimizerv4, no scales estimator.
                    let mut gd = larmorx_registration::optimizer::GradientDescent {
                        learning_rate,
                        number_of_iterations: iterations.first().copied().unwrap_or(0) as usize,
                        minimum_convergence_value: threshold,
                        convergence_window_size: window as usize,
                        weights: optimizer.weights.clone(),
                    };
                    method::run_stage(
                        &stage_spec,
                        output,
                        &mut gd,
                        &mut observer,
                        floor,
                        &mut warnings,
                        &mut events,
                    )
                }
                None => method::run_stage(
                    &stage_spec,
                    output,
                    &mut optimizer,
                    &mut observer,
                    floor,
                    &mut warnings,
                    &mut events,
                ),
            };
            self.point_set_notices(&events);
            if let Some(s) = optimizer.replaced_scales {
                push_once(
                    &mut self.notices,
                    Notice::new(
                        &defects::ITK_42,
                        self.upstream_defects,
                        format!(
                            "stage {stage}: every estimated scale is below epsilon (at most {}: the scales estimator's probe vanished): ones are used, the steps equal scales give (they cancel in the learning rate); ITK throws 'm_Scales values must be > epsilon' and the stage fails",
                            larmorx_registration::format::OStream::default().float(s)
                        ),
                    ),
                );
            }
            if observer.ants_75 {
                let mode = self.upstream_defects;
                push_once(
                    &mut self.notices,
                    Notice::new(
                        &defects::ANTS_75,
                        mode,
                        if mode.fix() {
                            format!(
                                "stage {stage}: the full-scale similarity or the interval volumes use the displacement field as it is; ANTs fails copying it and the stage fails"
                            )
                        } else {
                            format!(
                                "stage {stage}: copying the displacement field for the full-scale similarity or the interval volumes fails, as in ANTs"
                            )
                        },
                    ),
                );
            }
            let observed = std::mem::take(&mut observer.warnings);
            for w in &warnings {
                log.cerr(w);
            }
            self.warnings.extend(observed);
            self.warnings.extend(warnings);
            outside_notices(
                &mut self.notices,
                self.upstream_defects,
                stage,
                &stage_spec.outside,
            );
            match result {
                Ok((mut t, _)) => {
                    // An exponential transform that never integrated (no iteration, no
                    // resampling) keeps its velocity image as its field and has no inverse
                    // field: ITK's inverse then has no field and throws when it maps a point
                    // (ITK-41). Corrected: integrated, exp(v) and exp(-v).
                    if let Xfm::Field(f) = &mut t
                        && let Some(FieldSmoothing::Exponential(e)) = f.smoothing.clone()
                        && f.inverse.is_none()
                    {
                        push_once(
                            &mut self.notices,
                            Notice::new(
                                &defects::ITK_41,
                                self.upstream_defects,
                                if self.upstream_defects.fix() {
                                    format!(
                                        "stage {stage}: the exponential transform never integrated its velocity field; integrated now, so it has an inverse; ITK's inverse has no field and fails when it maps a point"
                                    )
                                } else {
                                    format!(
                                        "stage {stage}: the exponential transform never integrated its velocity field and has no inverse field, as in ITK"
                                    )
                                },
                            ),
                        );
                        if self.upstream_defects.fix() {
                            f.integrate_exponential(&e);
                        }
                    }
                    self.composite.as_mut().expect("set above").push(t);
                    self.origins.push(Some(stage));
                }
                Err(e) if e.file == method::CRASH_FILE => {
                    return Err(self.crash(log, &e.description));
                }
                Err(e) if field_stage || bspline_stage || exponential => {
                    // The displacement field stages return EXIT_FAILURE themselves.
                    log.logger(&format!("Exception caught: {}\n", e.print()));
                    if self.upstream_defects.fix()
                        && matches!(
                            method,
                            XfrmMethod::BSplineDisplacementField | XfrmMethod::BSplineExponential
                        )
                        && e.description.contains("m_Scales values must be > epsilon")
                    {
                        log.cerr(&format!(
                            "larmorx: antsRegistration: stage {stage}: the B-spline update mesh is too coarse for this level: every control point touches the stationary boundary, the update vanishes and the scales fall below epsilon; ANTs doubles base-level meshes (ANTS-78), so twice this mesh gives ANTs' result ({}=reproduce gives it as ANTs does)\n",
                            defects::ENV
                        ));
                    }
                    return Err(RegistrationFailed(e.description));
                }
                Err(e) => {
                    // AddLinearTransformToCompositeTransform logs the exception and returns
                    // EXIT_FAILURE, which DoRegistration ignores (ANTS-49).
                    log.logger(&format!("Exception caught: {}\n", e.print()));
                    if self.upstream_defects.fix() {
                        push_once(
                            &mut self.notices,
                            Notice::new(
                                &defects::ANTS_49,
                                self.upstream_defects,
                                format!(
                                    "stage {stage} failed: an error; ANTs drops the stage and goes on"
                                ),
                            ),
                        );
                        let msg = format!(
                            "larmorx: antsRegistration: stage {stage} failed (the exception above); \
                             {}=reproduce drops the stage and goes on, as ANTs does (ANTS-49)\n",
                            defects::ENV
                        );
                        log.cerr(&msg);
                        return Err(RegistrationFailed(e.description));
                    }
                    push_once(
                        &mut self.notices,
                        Notice::new(
                            &defects::ANTS_49,
                            self.upstream_defects,
                            format!("stage {stage} failed and was dropped, as in ANTs"),
                        ),
                    );
                }
            }
            let elapsed = timer.elapsed().as_secs_f64();
            log.logger(&format!(
                "  Elapsed time (stage {stage}): {}\n\n",
                log.f(elapsed)
            ));
        }
        let elapsed = total.elapsed().as_secs_f64();
        log.logger(&format!("\nTotal elapsed time: {}\n", log.f(elapsed)));
        Ok(())
    }

    /// ANTS-78: the level shift of a B-spline field stage's meshes (`mesh << (level + shift)`):
    /// ANTs' 1 (the base-level mesh doubled already at the base level) reproduced, 0 corrected;
    /// a notice wherever a mesh is positive (the correction changes the result).
    fn ants_78_shift(&mut self, stage: usize, method: XfrmMethod, a: &[u32], b: &[u32]) -> u32 {
        let fix = self.upstream_defects.fix();
        if a.iter().chain(b).any(|&m| m > 0) {
            push_once(
                &mut self.notices,
                Notice::new(
                    &defects::ANTS_78,
                    self.upstream_defects,
                    if fix {
                        format!(
                            "stage {stage}: {}'s meshes are used as given at the base level; ANTs doubles them there",
                            method.as_str()
                        )
                    } else {
                        format!(
                            "stage {stage}: {}'s meshes are doubled already at the base level, as in ANTs",
                            method.as_str()
                        )
                    },
                ),
            );
        }
        if fix { 0 } else { 1 }
    }

    /// The transform a linear stage optimises, as its traits choose it.
    fn new_transform(&self, method: XfrmMethod) -> Option<Xfm<R, D>> {
        let linear = |kind: Kind| Some(Xfm::Linear(LinearXfm::new(kind)));
        match (method, D) {
            (XfrmMethod::Translation, _) => Some(Xfm::Translation {
                offset: [R::ZERO; D],
            }),
            (XfrmMethod::Rigid, 3) => linear(Kind::Euler3D { zyx: false }),
            (XfrmMethod::Rigid, 2) => linear(Kind::Euler2D),
            (XfrmMethod::Similarity, 2) => linear(Kind::Similarity2D),
            (XfrmMethod::Similarity, 3) => linear(Kind::Similarity3D),
            (XfrmMethod::CompositeAffine, 2) => linear(Kind::AntsCenteredAffine2D),
            (XfrmMethod::CompositeAffine, 3) => linear(Kind::AntsAffine3D),
            (XfrmMethod::Affine, _) => linear(Kind::Affine),
            (XfrmMethod::Rigid | XfrmMethod::Similarity | XfrmMethod::CompositeAffine, 4) => {
                linear(Kind::Affine)
            }
            _ => None,
        }
    }

    /// The D13 notices of what a stage's point-set metrics met.
    pub(crate) fn point_set_notices(&mut self, e: &PointSetEvents) {
        let mode = self.upstream_defects;
        let fix = mode.fix();
        let mut add = |d: &'static defects::Defect, fixed: &str, reproduced: &str| {
            push_once(
                &mut self.notices,
                Notice::new(d, mode, if fix { fixed } else { reproduced }),
            );
        };
        if e.uncommon_labels {
            add(
                &defects::ITK_22,
                "fixed points of labels the moving point set lacks take no part; ITK throws 'Label not found in common label set' and the stage fails",
                "a fixed point's label is not in the moving point set: ITK's exception, as in ANTs",
            );
        }
        if e.identity_gaussians {
            add(
                &defects::ITK_23,
                "JHCT's Gaussians of identity covariance have the D-dimensional prefactor; ITK keeps 1/sqrt(2 pi)",
                "JHCT's Gaussians of identity covariance keep the univariate prefactor 1/sqrt(2 pi), as in ITK",
            );
        }
        if e.short_neighbourhood {
            add(
                &defects::ITK_25,
                "a label has fewer points than JHCT's covariance neighbourhood (5): the neighbours there are are used; ITK reads past the end of its list",
                "a label has fewer points than JHCT's covariance neighbourhood (5): ITK reads past the end of its list (undefined); larmorx uses the neighbours there are",
            );
        }
        if e.covariances {
            add(
                &defects::ITK_26,
                "JHCT's local covariances count each diagonal product once; ITK counts it twice",
                "JHCT's local covariances count each diagonal product twice, as in ITK",
            );
        }
        if e.alpha_near_one {
            add(
                &defects::ITK_28,
                "JHCT's alpha is within 4 ulps of 1: its value and prefactor both take it as 1; ITK's prefactor divides by alpha - 1",
                "JHCT's alpha is within 4 ulps of 1: the logarithm and a prefactor divided by alpha - 1, as in ITK",
            );
        }
        if let Some((ants, range)) = e.igdm_sigma {
            let f = OStream::default();
            let fixed = format!(
                "IGDM's intensity sigma is the intensities' range, {}; ANTs estimates {}",
                f.float(range),
                f.float(ants)
            );
            let reproduced = format!(
                "IGDM's intensity sigma is ANTs' estimate, {} (the intensities' range is {})",
                f.float(ants),
                f.float(range)
            );
            add(&defects::ANTS_65, &fixed, &reproduced);
        }
        if e.stale_clones {
            add(
                &defects::ITK_32,
                "the point-set evaluations of SyN and the time-varying velocity field stages use the per-label metrics of their own initialisation; ITK keeps using the stage's first ones (the moving points as the first evaluation mapped them)",
                "the point-set evaluations of SyN and the time-varying velocity field stages use the stage's first per-label metrics, as in ITK (the moving points as the first evaluation mapped them)",
            );
        }
        if let Some((estimate, floor)) = e.igdm_distance_floor {
            let f = OStream::default();
            let fixed = format!(
                "IGDM's estimated distance sigma, {} (the standard deviation of the nearest distances), is below one voxel; larmorx uses {}; ANTs uses the estimate (0 gives NaN parameters)",
                f.float(estimate),
                f.float(floor)
            );
            let reproduced = format!(
                "IGDM's estimated distance sigma, {}, is below one voxel ({}): used as in ANTs",
                f.float(estimate),
                f.float(floor)
            );
            add(&defects::ANTS_70, &fixed, &reproduced);
        }
        if e.igdm_centre {
            add(
                &defects::ANTS_66,
                "IGDM's value reads the neighbourhood's centre intensity; ANTs reads memory before the intensity arrays (a negative index)",
                "IGDM's value: ANTs reads memory before the intensity arrays (undefined); larmorx takes the two intensities as equal",
            );
        }
    }

    /// A case where ANTs crashes (class (a)): larmorx stops with a message.
    pub fn crash(&self, log: &mut Log<'_>, what: &str) -> RegistrationFailed {
        let msg = format!("larmorx: antsRegistration: {what}; ANTs crashes here, larmorx stops\n");
        log.cerr(&msg);
        RegistrationFailed(msg)
    }

    /// A part of `antsRegistration` larmorx does not port yet.
    fn unsupported<T>(&self, log: &mut Log<'_>, what: &str) -> Result<T, RegistrationFailed> {
        let msg = format!("larmorx: antsRegistration: {what} are not supported yet\n");
        log.cerr(&msg);
        Err(RegistrationFailed(msg))
    }

    /// An ITK exception that `main` catches: "Exception Object caught: " and its print.
    pub(crate) fn exception_in_main(
        &self,
        log: &mut Log<'_>,
        e: &ItkException,
    ) -> RegistrationFailed {
        log.cerr(&format!("Exception Object caught: \n{}\n", e.print()));
        RegistrationFailed(e.description.clone())
    }
}

/// D13 and other state a run reports.
pub fn notices_for(_notices: &mut Notices) {}

/// The notices of ITK-97 and ITK-99 for stage `stage`, whose metrics met sample points outside
/// the virtual region (random testing, 2026-10-25).
pub(crate) fn outside_notices(
    notices: &mut Vec<Notice>,
    mode: UpstreamDefects,
    stage: usize,
    outside: &larmorx_registration::metric::OutsideDerivatives,
) {
    let (aliased, beyond) = (outside.aliased(), outside.beyond());
    let stale = outside.stale_bins();
    if stale > 0 {
        push_once(
            notices,
            Notice::new(
                &defects::ITK_100,
                mode,
                if mode.fix() {
                    format!(
                        "stage {stage}: a later level's Mattes analysis region has one intensity (a bin size of 0): an error, as the stage's first level gives; ITK keeps the first level's joint histogram and computes a metric of 0"
                    )
                } else {
                    format!(
                        "stage {stage}: a later level's Mattes bin size of 0 used as ITK uses it ({stale} evaluation(s), the metric 0)"
                    )
                },
            ),
        );
    }
    if aliased > 0 {
        push_once(
            notices,
            Notice::new(
                &defects::ITK_97,
                mode,
                if mode.fix() {
                    format!(
                        "stage {stage}: {aliased} derivative(s) of sample points outside the virtual region dropped; ITK adds them to the parameters of other voxels (the region's linear offset of their index)"
                    )
                } else {
                    format!(
                        "stage {stage}: {aliased} derivative(s) of sample points outside the virtual region added to the parameters of other voxels, as ITK does"
                    )
                },
            ),
        );
    }
    if beyond > 0 {
        push_once(
            notices,
            Notice::new(
                &defects::ITK_99,
                mode,
                format!(
                    "stage {stage}: {beyond} derivative(s) of sample points outside the virtual region dropped; ITK writes them past the end of its derivative array (memory it does not own)"
                ),
            ),
        );
    }
}
