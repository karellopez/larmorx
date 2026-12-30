// SPDX-License-Identifier: Apache-2.0
//! Upstream defects: D13, "correct by default, faithful on request" (`docs/api/upstream-defects.md`).
//!
//! When an original program (AFNI, FSL, ANTs, SciPy, fMRIPrep, ...) has a deterministic defect
//! that changes its results, larmorx corrects it by default and says so when it changed a
//! result; a compatibility switch reproduces the original bit for bit. The defects are listed
//! in `docs/findings/upstream-defects.md`, each with an ID (`FSL-01`, `PIPE-03`, ...).
//!
//! - [`UpstreamDefects`] is the switch: [`UpstreamDefects::Fix`] (the default) or
//!   [`UpstreamDefects::Reproduce`]. Every affected tool takes it in its options; on the
//!   command line it comes from the environment variable [`ENV`]
//!   (`LARMORX_UPSTREAM_DEFECTS=fix|reproduce`), so that no flag can clash with the original's
//!   arguments.
//! - [`Defect`] is a register entry; [`DEFECTS`] lists every entry larmorx has a switch for.
//! - [`Notice`] says that a defect changed this result (when fixed) or would have (when
//!   reproduced); of a defect that is not corrected by default, that the result has it in either
//!   mode (kept). Tools return notices; the command lines print [`Notice::line`] on standard
//!   error and the Python wrappers raise `larmorx.UpstreamDefectWarning`.
//!
//! The descriptions of the AFNI, FSL and FreeSurfer entries describe observable behaviour only, as the
//! register's summary does, so that the clean-room implementations may use them.

use std::fmt;

/// The environment variable that sets the [`UpstreamDefects`] mode of the command line.
pub const ENV: &str = "LARMORX_UPSTREAM_DEFECTS";

/// D13's compatibility switch: correct an upstream defect (the default) or reproduce it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UpstreamDefects {
    /// larmorx's corrected behaviour (the default).
    #[default]
    Fix,
    /// The original program's behaviour, bit for bit (the parity suites use it).
    Reproduce,
}

impl UpstreamDefects {
    /// `fix` or `reproduce`.
    pub fn parse(name: &str) -> Option<UpstreamDefects> {
        match name {
            "fix" => Some(UpstreamDefects::Fix),
            "reproduce" => Some(UpstreamDefects::Reproduce),
            _ => None,
        }
    }

    /// The name [`UpstreamDefects::parse`] reads.
    pub fn name(self) -> &'static str {
        match self {
            UpstreamDefects::Fix => "fix",
            UpstreamDefects::Reproduce => "reproduce",
        }
    }

    /// Whether defects are corrected.
    pub fn fix(self) -> bool {
        self == UpstreamDefects::Fix
    }

    /// Whether defects are reproduced.
    pub fn reproduce(self) -> bool {
        self == UpstreamDefects::Reproduce
    }

    /// The mode of the command line: [`ENV`], `fix` when unset or empty.
    pub fn from_env() -> Result<UpstreamDefects, BadMode> {
        Self::from_value(std::env::var_os(ENV).as_deref())
    }

    /// [`UpstreamDefects::from_env`] for a given value of [`ENV`].
    pub fn from_value(value: Option<&std::ffi::OsStr>) -> Result<UpstreamDefects, BadMode> {
        match value {
            None => Ok(UpstreamDefects::Fix),
            Some(v) if v.is_empty() => Ok(UpstreamDefects::Fix),
            Some(v) => v
                .to_str()
                .and_then(UpstreamDefects::parse)
                .ok_or_else(|| BadMode(v.to_string_lossy().into_owned())),
        }
    }
}

impl fmt::Display for UpstreamDefects {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// [`ENV`] holds something other than `fix` or `reproduce`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadMode(pub String);

impl fmt::Display for BadMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{ENV} must be 'fix' or 'reproduce', not '{}'", self.0)
    }
}

impl std::error::Error for BadMode {}

/// The exit code of a command line whose [`ENV`] is invalid (a usage error).
pub const EXIT_BAD_MODE: u8 = 2;

/// An entry of the defect register (`docs/findings/upstream-defects.md`).
#[derive(Debug, PartialEq, Eq)]
pub struct Defect {
    /// The register's ID (`FSL-01`).
    pub id: &'static str,
    /// The original program.
    pub tool: &'static str,
    /// What the original does, by its observable behaviour.
    pub what: &'static str,
    /// Whether [`UpstreamDefects::Fix`] corrects it. `false` for a defect kept as the original
    /// has it in both modes (rule C, or rule D before its measurement), whether or not a switch of
    /// the library corrects it on request (FSL-02; [`Defect::on_request`]).
    pub fixed_by_default: bool,
}

impl Defect {
    /// This entry as the program `tool` meets it: a defect several programs share (FSL-09,
    /// FSL-11), its notices naming the program that ran. Not in [`DEFECTS`]: the same ID.
    pub const fn of(&self, tool: &'static str) -> Defect {
        Defect {
            id: self.id,
            tool,
            what: self.what,
            fixed_by_default: self.fixed_by_default,
        }
    }

    /// This entry where a switch of the library, not the mode, corrects a defect that is kept
    /// otherwise (ITK-103, FS-120, FS-368): its notice says `corrected`. Not in [`DEFECTS`]: the
    /// same ID.
    pub const fn on_request(&self) -> Defect {
        Defect {
            id: self.id,
            tool: self.tool,
            what: self.what,
            fixed_by_default: true,
        }
    }
}

macro_rules! defects {
    ($($name:ident = $id:literal, $tool:literal, $default:literal, $what:literal;)*) => {
        $(
            #[doc = concat!("`", $id, "` (", $tool, "): ", $what, ".")]
            pub const $name: Defect = Defect {
                id: $id,
                tool: $tool,
                what: $what,
                fixed_by_default: $default,
            };
        )*
        /// Every register entry larmorx has a switch for, in register order.
        pub const DEFECTS: &[&Defect] = &[$(&$name),*];
    };
}

defects! {
    ANTS_03 = "ANTS-03", "ANTs", true,
        "file names of fewer than 3 characters are neither read nor written (ImageMath writes only names longer than 3), and the program exits 0";
    ANTS_04 = "ANTS-04", "ImageMath", true,
        "the program exits 0 after an operation that failed and wrote nothing";
    ANTS_05 = "ANTS-05", "ImageMath", true,
        "an operand that is not exactly a number is read as a file (7 with a trailing blank), as 0 (1e, -) or as FLT_MAX (1e40), and a missing operand is the number 1";
    ANTS_06 = "ANTS-06", "ANTs", true,
        "values out of an integer pixel type's range, and NaN, are converted as x86-64 converts them: they wrap around (C++ leaves the conversion undefined)";
    ANTS_07 = "ANTS-07", "ImageMath, MultiplyImages", true,
        "a second image smaller than the first is read at the first image's indices, outside its own voxels";
    ANTS_08 = "ANTS-08", "ImageMath", true,
        "/ divides only where the divisor is positive; every other voxel gets the previous voxel's result";
    ANTS_09 = "ANTS-09", "ImageMath", true,
        "total and mean write the running sum into each voxel";
    ANTS_10 = "ANTS-10", "ImageMath", true,
        "vtotal writes an image of zeros: ANTs implements nothing for it";
    ANTS_11 = "ANTS-11", "ImageMath", true,
        "Neg finds the range with else-if, so a voxel that raises the maximum is never compared with the minimum";
    ANTS_12 = "ANTS-12", "ImageMath", true,
        "TruncateImageIntensity finds the histogram's range with else-if, so the brightest voxel can fall outside the histogram";
    ANTS_13 = "ANTS-13", "ImageMath", true,
        "Normalize finds the range from a maximum of 0 and a minimum of 1e9";
    ANTS_14 = "ANTS-14", "ImageMath", true,
        "G with a variance above about 709 voxels squared gives NaN everywhere (the Gaussian kernel's Bessel function overflows)";
    ANTS_15 = "ANTS-15", "ImageMath, SmoothImage", true,
        "a sigma list of the wrong length is not an error: G filters with variance 0 and SmoothImage with 1 mm, exit 0";
    ANTS_16 = "ANTS-16", "ImageMath", true,
        "Laplacian reads its normalize flag from the sigma's argument";
    ANTS_17 = "ANTS-17", "ImageMath", true,
        "MO with the foreground 0 sets the voxels its erosion removes to 0, the foreground itself, so it only dilates the zeros; ME makes 1 every voxel above 0.5 that its erosion keeps, other labels included, and 0 a remaining foreground of 0.5 or less";
    ANTS_19 = "ANTS-19", "ImageMath", true,
        "FillHoles with holeparam at most 1 reads neighbours outside the image";
    ANTS_20 = "ANTS-20", "ImageMath", true,
        "GetLargestComponent turns every voxel into 1 when no component is kept";
    ANTS_22 = "ANTS-22", "ImageMath", true,
        "PadImage with a fractional pad p grows each axis by the truncated 2p but shifts the image by the truncated p, so the padding (or cropping) is uneven: 2.5 adds 2 voxels before and 3 after";
    ANTS_23 = "ANTS-23", "ImageMath", true,
        "ExtractContours takes each voxel's value truncated to an unsigned integer as its label: 1.2 and 1.7 are one label with no contour between them, values below 1 are background, and contour voxels hold the truncated value";
    ANTS_24 = "ANTS-24", "ThresholdImage", true,
        "a mode other than Otsu or Kmeans is a range threshold whose lower bound is the mode's name read with atof";
    ANTS_25 = "ANTS-25", "ThresholdImage", true,
        "Otsu with a mask finds the range from FLT_MIN with else-if";
    ANTS_27 = "ANTS-27", "MultiplyImages", true,
        "a second argument that cannot be read as an image is read as a number with atof, so a missing file multiplies by 0";
    ANTS_28 = "ANTS-28", "ResampleImageBySpacing, SmoothImage", true,
        "a smoothed axis of fewer than 4 voxels makes the smoothing fail, and the program resamples the smoothing's buffer, which was never written";
    ANTS_29 = "ANTS-29", "ResampleImage", true,
        "a size of 1 gives an infinite spacing and an image of zeros";
    ANTS_30 = "ANTS-30", "ResampleImage", true,
        "the seventh argument is read both as the pixel type and as the interpolator's parameter";
    ANTS_31 = "ANTS-31", "ResampleImageBySpacing", true,
        "the nn flag is read from the addvox argument in 2D and whenever there are more than 9 arguments in 4D, and dimensions other than 2 to 4 do nothing";
    ANTS_32 = "ANTS-32", "ResampleImageBySpacing", true,
        "the smoothing sigma out/in - 1, meant in voxels, is taken in millimetres (half a voxel for 2 to 4 mm), and output voxels beyond the input get the input's value at index (1, 1, ...) instead of 0";
    ANTS_33 = "ANTS-33", "antsApplyTransforms", true,
        "an unknown -u type keeps the default type, MultiLabel ignores its alpha and GenericLabel its interpolator";
    ANTS_35 = "ANTS-35", "N4BiasFieldCorrection", true,
        "-c, -b and -t without brackets set nothing";
    ANTS_36 = "ANTS-36", "N4BiasFieldCorrection", true,
        "a mask that cannot be read becomes an image of ones, and -r does nothing without a mask";
    ANTS_38 = "ANTS-38", "N4BiasFieldCorrection", true,
        "the histogram's range is found with else-if, so a first included voxel that is the unique minimum is left out of the histogram";
    ANTS_39 = "ANTS-39", "N4BiasFieldCorrection", true,
        "256 histogram bins give a 1024-point FFT instead of 512 (a float logarithm divided by a double one)";
    ANTS_40 = "ANTS-40", "N4BiasFieldCorrection", true,
        "the voxels N4 uses whose value is 0 or negative stay in its log image as they are (0, the log of an intensity of 1), inside the histogram it sharpens and the bias field's fit: without a mask, a zero background or zero-filled voxels pull the field";
    ANTS_43 = "ANTS-43", "DenoiseImage", true,
        "the Rician correction factor overflows at high signal-to-noise ratios and the bias becomes 0";
    ANTS_44 = "ANTS-44", "DenoiseImage", true,
        "with a mask and the Rician model, voxels outside the mask that patches reach are corrected with the raw noise estimate of a centre in the mask, not with the smoothed and corrected bias every other voxel gets";
    ANTS_47 = "ANTS-47", "DenoiseImage", true,
        "a mask that cannot be read is no mask: the whole image is denoised, exit 0";
    ANTS_50 = "ANTS-50", "antsRegistration", true,
        "--save-state after linear stages only: no state, exit 1 without a message, no transform written";
    ANTS_51 = "ANTS-51", "antsRegistration", true,
        "transform files without collapsing: the initial transforms skipped by counting the -r options (not the transforms they hold, nor --restore-state's), each file named after the next stage in order: a transform written under another's name, or the names run out (a read past the end of a list, then a crash)";
    ANTS_49 = "ANTS-49", "antsRegistration", true,
        "a linear stage that throws (an ITK exception) is dropped: the next stages run without it, the outputs are written and the program exits 0";
    ANTS_52 = "ANTS-52", "antsAI", true,
        "the translation search grid is ignored for Rigid and Similarity in 2D and for Similarity in 3D: every translation gives the same start point";
    ANTS_53 = "ANTS-53", "antsAI", true,
        "AlignGeometricCenters and AlignCentersOfMass with iterations above 0 run a search that lists no start point and write no transform: an empty .mat file, exit 0 (a .txt or .h5 output crashes)";
    ANTS_54 = "ANTS-54", "antsAffineInitializer", true,
        "the local-search argument is never read: every start point runs 20 iterations of the local optimizer, whatever it says";
    ANTS_55 = "ANTS-55", "antsAI", true,
        "a translation search grid with fewer extents than dimensions is read past the end of its vector";
    ANTS_56 = "ANTS-56", "antsAffineInitializer", true,
        "a dimension other than 2, 3 or 4 runs as 2D";
    ANTS_61 = "ANTS-61", "antsRegistration", true,
        "a stage that combines IGDM with ICP, PSE or JHCT, or lists it after an image metric, registers only one kind of point set: ITK finds fewer inputs than metrics and throws (the stage is dropped), or crashes";
    ANTS_62 = "ANTS-62", "ANTs", true,
        "a text point set that ends with a newline gets one more point from uninitialised variables (in the oracle's build, a copy of the last point)";
    ANTS_63 = "ANTS-63", "ANTs", true,
        "a binary VTK point set's labels are read only as far as one point's components: the other labels are uninitialised memory";
    ANTS_65 = "ANTS-65", "antsRegistration", true,
        "IGDM's estimated intensity sigma ignores both point sets' minima (they are never updated) and subtracts the moving maximum: it is the difference of the two maxima, or the larger maximum";
    ANTS_66 = "ANTS-66", "antsRegistration", true,
        "IGDM's value (the line search's) computes the neighbourhood's centre from a negative number for neighbourhoods of more than one voxel and reads memory before the intensity arrays";
    ANTS_71 = "ANTS-71", "antsRegistration", true,
        "--print-similarity-measure-interval in a SyN stage crashes unless the registration has an initial fixed transform (-q), a moving transform before the stage and a single image metric: the full-scale similarity's composites get a null transform, or the stage's metric is cast to an image metric and read through a null pointer";
    ITK_01 = "ITK-01", "ITK", true,
        "Math::Floor gives 0 instead of -1 for negative values closer to 0 than 2^-26 (float) or 2^-55 (double)";
    ITK_02 = "ITK-02", "ITK", true,
        "a file with more dimensions than the program reads is read with an identity direction";
    ITK_18 = "ITK-18", "ITK", true,
        "the joint-histogram mutual information (ANTs' MI) swaps its marginal densities: each image's marginal is the other's";
    ITK_19 = "ITK-19", "ITK", true,
        "MultiStartOptimizerv4 counts a start point that threw with the previous one's metric value (0 for the first), so a first start point that throws stays the best unless another one's value is below 0";
    ITK_20 = "ITK-20", "ITK", true,
        "the Mattes metric refuses its joint histogram's spacing when the analysis region has one intensity or none, and is then left without the histogram's buffer: the next evaluation of the metric crashes";
    ITK_21 = "ITK-21", "ITK", true,
        "MultiStartOptimizerv4 without a scales estimator (antsAffineInitializer) starts each start point's local optimization at the learning rate the previous start point's line search left, so each start point's result depends on the one before it";
    ITK_22 = "ITK-22", "ITK", true,
        "LabeledPointSetToPointSetMetricv4 throws 'Label not found in common label set' for a fixed point whose label the moving set lacks (after warning that the label sets are not bijective)";
    ITK_23 = "ITK-23", "ITK", true,
        "GaussianMembershipFunction keeps the univariate prefactor 1/sqrt(2 pi) when its covariance is set to the identity, in any dimension (JHCT with a point-set sigma of 1)";
    ITK_25 = "ITK-25", "ITK", true,
        "ManifoldParzenWindowsPointSetFunction reads past the end of its list of neighbours when a point set has fewer points than the covariance neighbourhood";
    ITK_26 = "ITK-26", "ITK", true,
        "ManifoldParzenWindowsPointSetFunction adds each product to a local covariance's diagonal twice";
    ITK_28 = "ITK-28", "ITK", true,
        "JHCT tests alpha = 1 with != for its prefactor and with AlmostEquals for its value: an alpha within 4 ulps of 1 takes the logarithm and divides by alpha - 1";
    ANTS_73 = "ANTS-73", "ANTs", true,
        "an image given as an initial transform whose voxels are not vectors of the registration's dimension (a scalar image, a 2D field in 3D) is read as a displacement field anyway: ITK converts the pixels as gray, complex, RGB or RGBA values and ANTs registers with the result";
    ANTS_74 = "ANTS-74", "ANTs", true,
        "--save-state after linear stages that follow a SyN stage (or a restored state) saves that SyN stage's state, without the later stages, although the option's description says the state is the composite transform unless the last transform is SyN's";
    ANTS_76 = "ANTS-76", "ANTs", true,
        "collapsing the output transforms (-z 1, the default) around B-spline transforms (BSpline stages) loses transforms: one that follows only B-spline transforms, and a B-spline transform that follows another after a linear or field run (at the end of the queue; before more linear transforms or fields it joins their run and ANTs crashes)";
    ANTS_77 = "ANTS-77", "ANTs", true,
        "a BSpline stage with a mesh size of 0, or fewer mesh sizes than dimensions (read past the end of the list), divides by zero: NaN grid geometry, vnl SVD warnings and an exception on garbage indices";
    ANTS_75 = "ANTS-75", "ANTs", true,
        "--print-similarity-measure-interval and --write-interval-volumes copy the stage's transforms by setting each copy's parameters before its fixed parameters, which a displacement field refuses, and a B-spline transform whose number of parameters is not a new one's (a mesh of 1): with such a transform among the stage's (an initial transform, or a GaussianDisplacementField, BSplineDisplacementField or BSpline stage) the stage fails at its first iteration";
    ANTS_67 = "ANTS-67", "antsRegistration", true,
        "IGDM's kNeighborhood and gradientSigma are read and never used: one nearest point, central-difference gradients";
    ANTS_68 = "ANTS-68", "antsRegistration", true,
        "IGDM's derivative lacks the Gaussians' 1/sigma^2 factors, so it is not the gradient of IGDM's value";
    ANTS_70 = "ANTS-70", "antsRegistration", true,
        "IGDM's estimated distance sigma is the standard deviation of the nearest distances, 0 when they are all equal (an image registered to itself), and the parameters become NaN";
    ANTS_78 = "ANTS-78", "antsRegistration", true,
        "BSplineDisplacementField and BSplineExponential take their meshes 'at the base level' but double them already at the base level (mesh << (level + 1))";
    ANTS_79 = "ANTS-79", "antsRegistration", true,
        "TimeVaryingVelocityField's number of time indices and TimeVaryingBSplineVelocityField's mesh are read from the last -t option on the command line, not the stage's own";
    ANTS_80 = "ANTS-80", "antsRegistration", true,
        "Exponential and BSplineExponential stages take their smoothing sigmas as millimetres even when they are given in voxels (the stage never passes the sigmas' units to its registration method, whose default is millimetres)";
    ANTS_81 = "ANTS-81", "antsRegistration", true,
        "without collapsing, an Exponential stage given the short name Exp writes no InverseWarp file: the list of transforms with an inverse has only the long name";
    ITK_24 = "ITK-24", "ITK", true,
        "JHCT's total number of points leaves out the fixed points (counted only after it is used): the prefactors use the moving points alone";
    ITK_29 = "ITK-29", "ITK", true,
        "ManifoldParzenWindowsPointSetFunction uses its kernel sigma as a variance (identity times sigma), where the regularisation sigma is squared";
    ITK_35 = "ITK-35", "ITK", true,
        "BSplineTransform has no Jacobian with respect to position: a stage after a BSpline stage, or with a B-spline initial transform, fails at its first derivative unless its metric works on identity fields";
    ITK_36 = "ITK-36", "ITK", true,
        "TimeVaryingBSplineVelocityFieldImageRegistrationMethod sets each metric's transforms on the whole multi-metric, so every metric is evaluated through the transforms the last metric set: point-set metrics listed before an image metric see identity fields (never the deformation), image metrics after a point-set metric are warped twice (their resampled images through the flows again)";
    ITK_37 = "ITK-37", "ITK", true,
        "TimeVaryingBSplineVelocityFieldImageRegistrationMethod zeroes the flow's displacement field at the first time sample (and at the last) but keeps the previous integration's inverse field, which the point-set metrics use to map their points";
    ITK_38 = "ITK-38", "ITK", true,
        "TimeVaryingBSplineVelocityFieldImageRegistrationMethod with a single point-set metric fits the points (and the domain's boundary points) at their physical positions in the B-spline's parametric domain, which leaves out the domain's direction: with any direction but the identity (an image stored in RAS order, as NIfTI files are) the points fall outside it and the fit throws";
    ITK_39 = "ITK-39", "ITK", true,
        "TimeVaryingVelocityFieldImageRegistrationMethodv4 resamples the fixed images through the flow alone: the fixed initial transforms (antsRegistration's -q) are ignored";
    ITK_40 = "ITK-40", "ITK", true,
        "the time-varying velocity field registration methods resample the fixed and moving images through the flows but give the metric the stage's masks unchanged (with identity transforms), so the masks no longer cover the images they belong to";
    ITK_41 = "ITK-41", "ITK", true,
        "a velocity field transform that never integrated its velocity field (a stage of no iteration and no resampling) is incomplete: a time-varying one's displacement field has no interpolator input (the next point it maps crashes), an exponential one keeps its velocity image as its field and has no inverse field (its inverse throws 'No displacement field is specified.')";
    ITK_42 = "ITK-42", "ITK", true,
        "the scales estimator probes a transform of local support with a unit change of the central voxel's parameters; where a B-spline-smoothed update field pins every control point to its stationary boundary (a coarse mesh at a shrunken level), the probe vanishes and the scales, all below epsilon (equal but for rounding), make the optimizer throw 'm_Scales values must be > epsilon', although equal scales cancel in the estimated learning rate";
    ITK_32 = "ITK-32", "ITK", true,
        "the labelled point-set metric (ANTs' ICP, PSE, JHCT) appends new per-label metrics at every Initialize and keeps using the first ones: in SyN, which initialises the metric twice per iteration, every evaluation compares with the moving points as the stage's first evaluation mapped them (in the moving-to-middle update, with the moving points themselves)";
    ITK_33 = "ITK-33", "ITK", true,
        "SyN with several metrics gives every metric identity displacement field transforms after setting the point-set metrics' transforms, so a point-set metric among several metrics never sees the initial transforms or the deformation: its points are compared where they were read";
    ITK_31 = "ITK-31", "ITK", true,
        "SyN sets the metric's resampled masks only for the roles that have one: with a fixed mask and no moving mask (or the reverse), the role without one keeps the mask of the previous evaluation, which from the second iteration of a level is the previous iteration's resampled mask";
    ITK_30 = "ITK-30", "ITK", true,
        "the global correlation metric (ANTs' GC) with a displacement field transform (SyN) adds every point's derivative into the first voxel's entries, so only that voxel's update is not zero (the check meant to refuse such transforms is in the constructor and never fires)";
    ITK_03 = "ITK-03", "ITK", true,
        "components relabelled in a float image stop getting new labels at 2^24";
    ITK_08 = "ITK-08", "nifti_clib", true,
        "asked for x.nii.gz, the reader takes the header from x.nii.gz but the voxels from x.nii when that file exists";
    ITK_10 = "ITK-10", "ITK", true,
        "a versor whose axis has a norm of at least 1 can fail to load in single precision";
    ITK_12 = "ITK-12", "ITK", true,
        "an HDF5 transform file whose TransformType is a fixed-length string (as h5py writes numpy bytes) cannot be read: ITK reads only variable-length strings";
    ITK_14 = "ITK-14", "ITK", true,
        "HDF5 transform parameters stored in a floating-point type wider than 8 bytes (long double, quadruple precision) are read through float, losing their precision";
    ITK_15 = "ITK-15", "ITK", true,
        "a transform without parameters (IdentityTransform) cannot be written to HDF5 with compression, which ANTs always asks for: the zero chunk size fails (H5Pset_chunk failed), leaving a file without that transform's parameters that ITK cannot read";
    HDF_01 = "HDF-01", "HDF5", true,
        "converting floating-point data of a non-native format (half, quadruple, VAX, custom), HDF5 1.12 keeps state from one element to the next: after a denormalized value every later value of the same conversion buffer rounds as a denormal, an unnormalized zero takes the previous value's mantissa width, and a denormal that rounds up to the smallest normal loses the carry";
    PIPE_03 = "PIPE-03", "fMRIPrep ResampleSeries", true,
        "the Jacobian of the field map is taken along the target grid's axis with the source's phase-encoding index, in target voxels";
    PIPE_04 = "PIPE-04", "nitransforms", true,
        "the transforms of an ITK composite .h5 file are read in name order, so a composite of 10 or more transforms is misordered";
    PIPE_17 = "PIPE-17", "nitransforms", true,
        "the first group of an ITK .h5 file is skipped as if it were a composite: a file of one transform cannot be loaded (IndexError), a file of several transforms without a composite loses its first, and an empty composite fails";
    PIPE_18 = "PIPE-18", "niworkflows IntraModalMerge", true,
        "grand_mean_scaling indexes the series with a mask of the wrong shape, so every series of two or more volumes fails with numpy's IndexError";
    PIPE_19 = "PIPE-19", "niworkflows IntraModalMerge", true,
        "a 6- or 7-dimensional image passes the check for more than four dimensions and is averaged over its fourth axis";
    PIPE_20 = "PIPE-20", "fMRIPrep DistortionParameters", true,
        "a missing readout time or phase-encoding direction becomes undefined outputs, so the BOLD run is resampled without its field map although one is assigned to it (and the report still names the correction)";
    PIPE_21 = "PIPE-21", "fMRIPrep ReconstructFieldmap", true,
        "the field evaluated directly on a target is returned on the target projected into the field map's space and made positive (its voxels reversed along an axis that runs against its world axis), while the resampler reads it voxel for voxel on the target's own grid: a mirrored field";
    PIPE_23 = "PIPE-23", "nipype is_outlier", true,
        "a median absolute deviation of 0 (more than half of the values equal) makes the values at the median 0/0, NaN, which fail the threshold test and count as outliers, so NonsteadyStatesDetector calls every leading volume non-steady";
    PIPE_24 = "PIPE-24", "niworkflows ValidateImage", true,
        "the report names the translation's unit with nibabel's get_xyzt_units, which raises KeyError for a spatial unit code 4 to 7";
    PIPE_25 = "PIPE-25", "fMRIPrep", true,
        "a BOLD run whose B0FieldSource names an estimator by another of its sources' B0FieldIdentifier values (aliases) gets no field map, or not, as a Python set orders them";
    PIPE_26 = "PIPE-26", "niworkflows DerivativesDataSink", true,
        "with two or more list-valued entity inputs the files are matched to the names in the order of a Python set of the entity names, which changes between processes";
    PIPE_27 = "PIPE-27", "niworkflows DerivativesDataSink", true,
        "its warning about a changed data type names the original type twice";
    PIPE_28 = "PIPE-28", "niworkflows DerivativesDataSink", true,
        "compress with fewer values than files (but more than one) fails with Python's IndexError";
    PIPE_29 = "PIPE-29", "niworkflows DerivativesDataSink", true,
        "the data type coercion casts values out of the integer type's range and NaN with numpy's cast (undefined in C; on x86-64 a wrapped or arbitrary value)";
    PIPE_30 = "PIPE-30", "niworkflows DerivativesDataSink", true,
        "a RepetitionTime input for an image that is not 4-D makes the header fix set four voxel sizes on it, and nibabel's HeaderDataError stops the sink";
    PIPE_31 = "PIPE-31", "fMRIPrep", true,
        "a precomputed field map whose derivatives lack its field map, reference or coefficients file stops the graph's construction with a bare KeyError";
    PIPE_32 = "PIPE-32", "fMRIPrep", true,
        "every participant's field-map estimators go into sdcflows' one registry, so a second participant with a B0FieldIdentifier an earlier one used (BIDS asks it to be unique only within a participant) stops the run with KeyError";
    PIPE_33 = "PIPE-33", "niworkflows IntensityClip", true,
        "an image constant between its percentiles is divided by its maximum, 0: a NaN image, converted to int16 or uint8 by an undefined conversion (0 on x86-64)";
    PIPE_34 = "PIPE-34", "niworkflows RobustAverage", true,
        "a gathered volume whose mean is 0 after the clipping is divided by it: NaN or infinite voxels, registered and averaged";
    PIPE_37 = "PIPE-37", "pybids BIDSLayout", true,
        "the index matches the entity patterns against each file's absolute path, so the folders above the dataset give its files entities: below a folder named func, sub-pilot or run-2 every file gets datatype func, subject pilot or run 2, and with the derivatives configuration (whose den-, res-, desc-, ... patterns have no separator before them) below golden-x or andres-lab every file gets den or res";
    PIPE_40 = "PIPE-40", "niworkflows IntraModalMerge", true,
        "with to_ras the series is reoriented to RAS but in_mask is not, so grand_mean_scaling indexes the RAS series with the mask on the input's grid: numpy's IndexError when the shapes differ, a mirrored or permuted mask when they agree";
    PIPE_41 = "PIPE-41", "fMRIPrep init_bold_confs_wf", true,
        "merge_confound_metadata's third input is set to the tissue signals' metadata (Method: Mean for global_signal, csf, white_matter, csf_wm and tcompcor) and then connected to the crown's metadata, which replaces it: the confounds' JSON never describes those five columns";
    PIPE_43 = "PIPE-43", "niworkflows parse_formula", true,
        "the variables of each group of a model formula, and the columns others stands for, are ordered as a Python set of strings, whose order changes between processes (the per-process hash seed), so ExpandModel writes the expansion's columns of a variable in another order from one run to the next (x_power2 before or after x_derivative1_power2); never reproduced";
    PIPE_44 = "PIPE-44", "nipype compute_noise_components", true,
        "a mask that gives no component (an empty mask with components_criterion 'all') ends the loop over the masks (break): the masks after it are skipped, their components and metadata lost, and when no component was found failure_mode='NaN' stops with ValueError: need at least one array to concatenate instead of returning";
    PIPE_45 = "PIPE-45", "nipype compute_noise_components", true,
        "only the voxels whose float sum over time is NaN are zeroed: a voxel holding an infinity (and no NaN) reaches the pre-filter and the SVD, which then fails, so every component of the mask is NaN with failure_mode='NaN' (or ValueError: array must not contain infs or NaNs), while a finite voxel whose float32 sum overflows both ways is zeroed";
    PIPE_46 = "PIPE-46", "nipype compute_dvars", true,
        "the voxel-wise standardisation, which runs whatever DVARS the caller asked for, turns numpy's floating-point warnings into errors: a voxel whose predicted difference SD is 0 (a robust SD of 0, kept by remove_zerovariance=False, or an AR(1) estimate of exactly 1) stops the whole computation with RuntimeWarning: divide by zero (or invalid value) encountered in divide, and every DVARS series is lost";
    PIPE_47 = "PIPE-47", "nipype compute_dvars", true,
        "an AR(1) estimate above 1, which the float32 FFT's rounding gives for a series whose lag-1 autocorrelation is just below 1, makes the predicted difference SD the square root of a negative number: NaN, so every standardised and voxel-wise DVARS value is NaN, without an error";
    PIPE_50 = "PIPE-50", "nipype compute_dvars", true,
        "a voxel whose demeaned series is all zeros (a constant voxel, kept by remove_zerovariance=False) has the AR(1) Yule-Walker equation 0 a = 0: with SciPy 1.15 nitime's solve returns NaN, which makes every standardised and voxel-wise DVARS value NaN without an error; with SciPy 1.18 it stops with LinAlgError (\"A singular matrix detected.\")";
    PIPE_51 = "PIPE-51", "nipype TSNR", true,
        "the maps of a series stored as integers (tSNR, mean, standard deviation, the detrended series) are written in that integer type, quantized by nibabel's scaling (256 levels for uint8, 65,536 for int16): the check meant to switch the header to float32 for integer data never fires, as the data are float32 by then";
    PIPE_52 = "PIPE-52", "nipype regress_poly", true,
        "the non-constant regressors it returns (CompCor's Legendre pre-filter file) are X[:, :-1], the constant and every polynomial but the highest, not the polynomials of degree 1 to d";
    PIPE_53 = "PIPE-53", "nipype regress_poly, cosine_filter", true,
        "an axis other than the last takes that axis' length as the series' length but reshapes the data in memory order to rows of that length, so the series regressed are runs of consecutive values across voxels and volumes, without an error";
    PIPE_54 = "PIPE-54", "nipype compute_noise_components", true,
        "a components_criterion of 0 ends the loop over the masks at the first one, and a negative one other than -1 ('all') slices columns off the end of each mask's components (u[:, :-2]) while marking none retained in the metadata; a count given as a float (6.0) stops with TypeError when an SVD fails with failure_mode='NaN'";
    PIPE_55 = "PIPE-55", "nipype compute_noise_components", true,
        "an empty mask with a failure_mode other than 'error' returns an empty pre-filter basis, so when it is the last mask the cosine or polynomial basis is lost (CompCor's pre-filter file then holds no basis column)";
    PIPE_56 = "PIPE-56", "nipype CompCor", true,
        "the repetition time read from the header is converted from milliseconds but not from microseconds (xyzt_units usec): it is taken as that many seconds, which gives a cosine basis of millions of columns";
    PIPE_57 = "PIPE-57", "nipype compute_noise_components", true,
        "a filter_type other than 'cosine', 'polynomial' and False silently filters nothing, not even the mean, and a float32 series is then decomposed in single precision";
    PIPE_58 = "PIPE-58", "nipype compute_noise_components", true,
        "mask_names shorter than the masks silently drops the masks without a name (zip): their components and metadata are not computed";
    PIPE_59 = "PIPE-59", "nipype compute_noise_components", true,
        "an SVD that fails with failure_mode='NaN' is replaced by T NaN singular values whatever the decomposition's size min(T, N), and with components_criterion 'all' by one NaN component while all T values are marked retained (CompCor's metadata then names every one after the first component)";
    PIPE_60 = "PIPE-60", "nipy rotation_vec2mat", true,
        "the angle of a rotation vector given as integers is the square root of its sum of squares computed in the vector's own type, which wraps around silently (a component of an int8 vector from 12, int16 from 182, int32 from 46,341; an int64 vector when the sum passes 2^63, from about 1.75e9 per component), so nipype's normalize_mc_params(params, 'NIPY') of such a row is another rotation or numpy's LinAlgError";
    PIPE_61 = "PIPE-61", "niworkflows AddTSVHeader", true,
        "numpy's loadtxt squeezes a table of one row to a vector, which savetxt writes as one column (the row's values one under the other), and a table of one value to a scalar, which savetxt refuses (ValueError: Expected 1D or 2D array, got 0D array instead)";
    PIPE_62 = "PIPE-62", "niworkflows AddTSVHeader", true,
        "a header with another number of names than the table's columns is written as given, so the file's header and rows disagree";
    PIPE_63 = "PIPE-63", "fMRIPrep GatherConfounds", true,
        "a shorter table is aligned with the last rows (its missing rows first), but pandas' concat joins the row labels without sorting them: when an earlier table is the shorter one (no signals table, a DVARS table first), the first volume's row is written last and every other row one volume early";
    PIPE_64 = "PIPE-64", "niworkflows parse_formula", true,
        "the shorthands (wm, gsr, rps, fd, acc, tcc, dv, dvall, nss, spikes, others) are replaced as text, anywhere and again inside every group: a name that holds one is rewritten (std_dvars becomes std_std_dvarsars), dvall becomes std_dvarsall (dv is replaced first), a shorthand that matches no column leaves an empty term (IndexError: string index out of range), and the names others leaves out lose every d<digits> and ^<digits> in them";
    PIPE_65 = "PIPE-65", "niworkflows parse_formula", true,
        "a term's operators are read with regular expressions over the whole term: text around a group other than a derivative before it and an exponent after it is ignored (foo(a), (a)b and d1x(a) give a's columns), an exponent after a group that holds another single-caret exponent fails with TypeError (((a)^2)^3), and a name that starts like a derivative or ends like an exponent (d1a, a^2) is taken for an operator without its group (TypeError)";
    PIPE_66 = "PIPE-66", "niworkflows parse_formula", true,
        "a variable reached by two terms of the formula (a + (a)^^2) is repeated: twice in parse_formula's table and four times in ExpandModel's file (pandas selects every column of a repeated name each time it is named), and a group that repeats one fails with pandas' ValueError (Shape of passed values ...)";
    PIPE_67 = "PIPE-67", "niworkflows spike_regressors", true,
        "each lag is added to the volumes the earlier lags flagged, so lags [1, 2] (or [0, 1, 2]) flag the third volume after a spike too";
    PIPE_68 = "PIPE-68", "niworkflows spike_regressors", true,
        "minimum_contiguous counts the last run of unflagged volumes one volume longer than it is (its end is taken one past the table), so a final run one volume shorter than the minimum is not flagged";
    PIPE_69 = "PIPE-69", "niworkflows spike_regressors", true,
        "a criterion other than '<' and '>' is skipped without an error (when every criterion is: TypeError: reduce() of empty iterable with no initial value)";
    PIPE_70 = "PIPE-70", "niworkflows NormalizeMotionParams", true,
        "numpy's loadtxt squeezes a table of one row to a vector, which numpy's apply_along_axis refuses (AxisError: axis 1 is out of bounds for array of dimension 1)";
    PIPE_71 = "PIPE-71", "nitransforms load", true,
        "a transform file of one transform is loaded as one Affine, whose 4 x 4 matrix fMRIPrep's FSLMotionParams and FSLRMSDeviation then take as a series of four (its rows): a one-volume series stops with numpy's AxisError (axis2: axis 1 is out of bounds for array of dimension 1)";
    PIPE_72 = "PIPE-72", "fMRIPrep FSLMotionParams", true,
        "a reference image whose centre of gravity is undefined (a constant image under 25.2.7, whose weights value - min are all zero; a sum of zero under 25.2.6; a NaN or infinite voxel) gives NaN or infinite translations in every row without an error, which FramewiseDisplacement turns into n/a everywhere";
    PIPE_73 = "PIPE-73", "nitransforms ITKLinearTransform", true,
        "every ITK text transform is read in single precision (numpy's genfromtxt with dtype f4), the double-precision ones (AffineTransform_double_3_3) too, so their parameters are rounded to float32";
    PIPE_74 = "PIPE-74", "fMRIPrep _binary_union", true,
        "the masks are cast to int64 with numpy's cast, undefined in C for NaN, infinities and values beyond int64's range: on x86-64 they become the most negative int64, so a voxel of +inf or 1e19 (or a uint64 value from 2**63) is outside the union";
    PIPE_75 = "PIPE-75", "fMRIPrep _binary_union", true,
        "masks of different shapes are broadcast without an error (a mask of shape (X, Y, 1) is taken for every slice of an (X, Y, Z) one)";
    PIPE_76 = "PIPE-76", "fMRIPrep acompcor_masks", true,
        "with is_aseg the grey-matter map is cast to uint8 with numpy's cast before the test > 0: integers wrap (-1 is 255, inside; 256 is 0, outside) and floats out of int32's range or NaN are undefined in C (on x86-64 0, outside; a float in range keeps its truncated int32's low byte: 300.0 is 44)";
    PIPE_77 = "PIPE-77", "niworkflows BinaryDilation", true,
        "a negative radius (traits.Int takes it) dilates with scikit-image's ball of that radius, an arbitrary footprint: -1 is one false element, so the dilated mask is empty; -2 the cross of radius 1";
    PIPE_78 = "PIPE-78", "niworkflows SignalExtraction", true,
        "a class label holding a tab or a line break is written as it is, which breaks the table's columns or rows";
    PIPE_80 = "PIPE-80", "nipype command lines", true,
        "some file names are written into the command line unquoted (the files inside ANTs' bracketed arguments: ApplyTransforms' --transform [ f, 1 ] and --output, Registration's --metric, --masks, --initial-moving-transform and --output, N4BiasFieldCorrection's and DenoiseImage's [ out, extra ]; ApplyTransforms' --transform f, MultiImageMaths' operands, TOPUP's --datain file), and the line runs through the shell, so a file name with a blank is split into several words (one with a quote breaks the line); BET's input name is made relative after it is quoted, so a name that needs quotes is taken relative to the process's folder: the program gets other file names and fails";
    PIPE_81 = "PIPE-81", "nipype command line", true,
        "nipypecli run gives an input of a compound trait (traits.Either) the argparse type of the input before it in name order, a variable left from the loop's previous iteration (CompCor's num_components reads text, so a number of components is refused; save_pre_filter and save_metadata read a float, so a file name or True is refused), and cannot build the parser of an interface whose first input is compound (UnboundLocalError: niworkflows' TSV2JSON) or that has a list of compound items (AttributeError: niworkflows' DictMerge, fMRIPrep's FMRISummary)";
    PIPE_82 = "PIPE-82", "nipype command line", true,
        "nipypecli run reads an input's text by the type of its default value, not by its trait: a float input whose default is an integer reads only integers (CompCor's high_pass_cutoff, FramewiseDisplacement's radius), and the texts of a tuple (aCompCorMasks' bold_zooms, RegridToZooms' zooms, the plots' figsize), an optional dictionary or an enumeration's values that are not text (CompCor's pre_filter False, GenerateSamplingReference's xform_code) reach the trait unconverted and are refused whatever is given; a list of booleans reads every text but the empty one as true";
    PIPE_91 = "PIPE-91", "niworkflows create_cfm", true,
        "the lesion mask is subtracted from a mask of ones in the lesion mask's own type, so in an unsigned type a lesion marked with a value above 1 (255, or a label) wraps to a large number and the registration to the template uses the lesion it was told to leave out";
    PIPE_92 = "PIPE-92", "niworkflows Conform", true,
        "when the matrix grows, the image's origin is moved by a whole number of millimetres in proportion to its own scanner coordinates: with voxels that are not 1 mm or an oblique image that is no whole number of voxels, so the image is interpolated for nothing; an image whose origin has a positive coordinate loses its first slices, and one far from 0 lies outside its new grid (nilearn's BoundingBoxError)";
    PIPE_93 = "PIPE-93", "niworkflows init_n4_only_wf", true,
        "the brain mask of an image that comes without its skull is every voxel above 2, whatever the image's units: empty for an image scaled to 0-1";
    PIPE_94 = "PIPE-94", "sMRIPrep _bids_relative", true,
        "the RawSources of the brain mask's JSON file are the raw images' absolute paths on the computer that ran the pipeline: the function builds the relative ones and returns its input";
    PIPE_95 = "PIPE-95", "sMRIPrep init_anat_template_wf", true,
        "several T1w images are averaged as mri_robust_template registered them and nothing looks at the result: an image it turned away from the others (two versions of one MP2RAGE scan by 29 degrees) spoils the T1w reference and everything made from it, without a message";
    PIPE_96 = "PIPE-96", "fMRIPrep _create_processing_groups", true,
        "fMRIPrep 25.2 asks for the images of a participant's sessions (--track-sessions, its default), so an image that names no session, a T1w beside the sessions' folders for instance, is not found and the participant fails";
    PIPE_97 = "PIPE-97", "niworkflows init_enhance_and_skullstrip_bold_wf", true,
        "N4 is meant to fit the functional reference's bias field on an image shrunk by 2, but the number is given to nipype's node, not to N4, which shrinks by its own 4 and follows the field less closely";
    PIPE_98 = "PIPE-98", "fMRIPrep roi", true,
        "any mask of the anat folder (*_roi) is taken for a lesion and left out of the registration to the template, whatever its label says it is; two masks stop the participant";
    PIPE_99 = "PIPE-99", "sMRIPrep init_ds_template_wf", true,
        "the JSON file of the preprocessed T1w says \"SkullStripped\": false also for an image that came without its skull and was taken as it is";
    PIPE_100 = "PIPE-100", "niworkflows CopyXForm", true,
        "the slice-timing corrected series is read and written again to fix its header, in the type of 3dTshift's file, so a series stored as integers with a scale is rounded a second time, to other steps";
    PIPE_101 = "PIPE-101", "niworkflows init_enhance_and_skullstrip_bold_wf", true,
        "the template's brain laid on the functional reference by an affine registration is N4's weight, and nothing looks whether it lies on the head: in images that cover a part of the head it often lies elsewhere, and the bias field is fitted there";
    PIPE_102 = "PIPE-102", "sMRIPrep _is_skull_stripped", true,
        "with --skull-strip-t1w auto an image whose borders are empty is taken for a brain: a whole head on a background of 0, a defaced one for instance, then keeps its skull and scalp in the brain mask";
    PIPE_103 = "PIPE-103", "fMRIPrep init_bold_wf", true,
        "--fallback-total-readout-time reaches the resampling into the run's own space and the T1w's, not the one into the templates: where the metadata give no readout time, the series there keep their distortion, without a message";
    PIPE_105 = "PIPE-105", "sdcflows init_fmap_derivatives_wf", true,
        "the RawSources of a field map's JSON file are the raw images' absolute paths on the computer that ran the pipeline";
    PIPE_106 = "PIPE-106", "sMRIPrep init_gifti_surfaces_wf", true,
        "the GIFTI files of the surfaces keep what FreeSurfer and Workbench wrote about the computer that made them: the account's and the computer's name, folders, command lines and times";
    PIPE_107 = "PIPE-107", "niworkflows grow_mask", true,
        "a voxel around FreeSurfer's brain is taken into the refined mask when it is as bright as the grey matter in a box around it; within seven voxels of the image's first planes the box comes out empty (its negative start counts from the other end) and the voxel is never taken in";
    PIPE_108 = "PIPE-108", "fMRIPrep init_bbreg_wf", true,
        "with FreeSurfer the way of a functional run to the T1w is made of two, to FreeSurfer's space and from there to the T1w's, and the two are multiplied in the wrong order: nothing when recon-all was given this T1w, an error of the size of the second when the reconstruction was made from another image";
    PIPE_109 = "PIPE-109", "niworkflows GenerateCifti", true,
        "the CIFTI file of a functional run and its JSON file name the cortex' surfaces CIFTI_STRUCTURE_LEFT_CORTEX and CIFTI_STRUCTURE_RIGHT_CORTEX, which are no structures of the format (CIFTI_STRUCTURE_CORTEX_LEFT and _RIGHT)";
    PIPE_110 = "PIPE-110", "sMRIPrep init_ds_surface_masks_wf", true,
        "the Sources of the cortex mask's JSON file are absolute paths on the computer that ran the pipeline";
    PIPE_111 = "PIPE-111", "niworkflows medial_wall_to_nan", true,
        "--medial-surface-nan does nothing: the step that should put NaN on the middle wall of the functional images on FreeSurfer's surfaces looks for the surface's name in the second word of the file's path, where the run's name stands";
    PIPE_112 = "PIPE-112", "fMRIPrep init_bold_wf", true,
        "the functional images on other templates' surfaces (--output-spaces onavg:den-10k, fsLR:den-32k) are written only when --cifti-output is given too, and left out in silence without it";
    PIPE_113 = "PIPE-113", "sMRIPrep init_surface_recon_wf", true,
        "a head with voxels under 0.95 mm is given recon-all's -hires in its first call alone, so its first surfaces are not remeshed to triangles of 0.5 mm2 as that option asks (sMRIPrep 0.19.2)";
    PIPE_114 = "PIPE-114", "sMRIPrep init_anat_fit_wf", true,
        "the T2w image's way to the T1w, made of bbregister's to FreeSurfer's space and the head's from there, is multiplied in the wrong order (as PIPE-108's)";
    PIPE_115 = "PIPE-115", "fMRIPrep init_bold_wf", true,
        "--cifti-output 170k: below the cortex the functional images are interpolated twice, onto voxels of 1 mm in MNI152NLin6Asym and from these onto the CIFTI file's voxels of 1.6 mm";
    PIPE_116 = "PIPE-116", "niworkflows GenerateCifti", true,
        "--cifti-output 170k: the CIFTI file and its JSON file describe their volume space by an address where TemplateFlow never had a file (tpl-MNI152NLin6Asym_res-06_T1w.nii.gz)";
    PD_01 = "PD-01", "pandas read_csv", true,
        "the default float parser (precise_xstrtod) keeps at most 17 digit characters, the leading zeros of 0.00... included, accumulates them in a double and divides by one power of ten, so most values to_csv writes (their shortest repr, up to 17 significant digits) are read back as another double, one or more units in the last place off";
    PD_02 = "PD-02", "pandas to_json", true,
        "the 10-decimal formatting of doubles (ujson) multiplies the fraction by 1e10 in floating point, truncates it and rounds the remainder, ties of an even last digit down and of a last digit 0 up, so some values are written with another 10th decimal than the correctly rounded one";
    PD_03 = "PD-03", "pandas read_csv", true,
        "an integer column with missing values marks them with int64's minimum before turning them into NaN, so a value equal to -9223372036854775808 in it is read as NaN";
    SCI_02 = "SCI-02", "SciPy ndimage", true,
        "NaN and out-of-range values written to an integer output are converted as x86-64 converts them (C leaves the conversion undefined)";
    SCI_03 = "SCI-03", "SciPy ndimage", true,
        "the spline prefilter's reflect boundary (modes reflect, grid-mirror and nearest) reads a coefficient it has already updated, so the splines do not interpolate on short axes";
    SCI_09 = "SCI-09", "SciPy ndimage", true,
        "on a 1-D input the rank, median and percentile filters take the footprint's whole window, its false elements included (the rank counted from the true ones), so a footprint with holes filters another neighbourhood";
    SCI_10 = "SCI-10", "SciPy ndimage", true,
        "a binary erosion, dilation or propagation of more than one pass reads the mask's truth in the first pass and the mask cast to int8 in the later ones (0.5 and 256 are false there)";
    SCI_13 = "SCI-13", "SciPy watershed_ift", true,
        "neighbours are found by adding the structure's offsets to the C-order index, checked only against the array's size, so the last element of a row neighbours the first of the next and an axis of length 1 has neighbours along it";
    SCI_14 = "SCI-14", "SciPy watershed_ift", true,
        "an element whose cost drops is taken out of its queue only when it has a neighbour there, so an element alone in its queue stays: queues join, elements are cut off every queue (never processed) or processed at the wrong level";
    SCI_15 = "SCI-15", "SciPy watershed_ift", true,
        "markers and labels are read as 32-bit C ints: an int64 marker 2**32 + 5 is 5, 2**31 a background marker";
    SCI_16 = "SCI-16", "SciPy watershed_ift", true,
        "the byte offsets are 32-bit C ints: above 2 GiB of input or output it reads and writes outside its arrays";
    SCI_18 = "SCI-18", "SciPy linalg.inv", true,
        "SciPy 1.18's inverse of a general matrix whose norm overflows (its largest row sum is infinite) returns the LU factors: the condition estimate (LAPACK gecon) stops with info -5 and the inverse (getri) is skipped without an error";
    SCI_21 = "SCI-21", "SciPy ndimage", true,
        "the 1-D rank, median and percentile filters of a float32, float64 or int64 input write the input type's values into an output of another type or byte order (its bytes reinterpreted), past the output's end when its items are smaller (the heap corrupted: a crash or a hang)";
    SCI_22 = "SCI-22", "SciPy ndimage", true,
        "the 1-D rank, median and percentile filters refuse a big-endian float32 or float64 input (RuntimeError), numpy's longlong and, where it has 8 bytes (Windows, macOS on Apple silicon), numpy's long double (TypeError), which the n-dimensional filters take";
    SCI_23 = "SCI-23", "SciPy ndimage", true,
        "the 1-D rank, median and percentile filters into a non-contiguous output of the input's type never resolve numpy's write-back copy: numpy warns (RuntimeWarning) when the copy is freed";
    SCI_25 = "SCI-25", "SciPy ndimage", true,
        "a binary erosion of more than one pass (the propagation strategy: the structure's centre true, no brute_force) with a mask into a float32 or float64 output array erodes elements outside the mask in its later passes, as it marks them by the first byte of each output element, which is 0 for both 0.0 and 1.0 (binary_closing too)";
    SCI_26 = "SCI-26", "SciPy ndimage", true,
        "a binary erosion or dilation of more than one pass (the propagation strategy; binary_propagation and binary_fill_holes too) into a byte-swapped or misaligned output array never resolves numpy's write-back copy of it: numpy warns (RuntimeWarning) when the copy is freed";
    SCI_27 = "SCI-27", "SciPy ndimage", true,
        "label refuses a big-endian input or output (Cython's ValueError: Big-endian buffer not supported on little-endian compiler), which every other function of ndimage takes";
    SCI_28 = "SCI-28", "SciPy ndimage", true,
        "label writes the labels into a read-only output array";
    SCI_29 = "SCI-29", "SciPy ndimage", true,
        "label into a bool output writes the labels as their bytes (2, 3, ... up to 255): an invalid bool array, where labels that do not fit any other type are refused (RuntimeError)";
    SCI_30 = "SCI-30", "SciPy ndimage", true,
        "sum_labels (sum, center_of_mass) with a sequence index fails on a 0-d index array (TypeError: numpy.int64 does not support item assignment) and on an empty input (ValueError of labels.min(), or IndexError for uint64 labels)";
    SCI_31 = "SCI-31", "SciPy ndimage", true,
        "a binary erosion or dilation of more than one pass (the propagation strategy: the structure's centre true, no brute_force; binary_opening, binary_closing and binary_propagation too) with an int8 mask array uses the caller's mask as its scratch, as SciPy's cast to int8 does not copy it: the mask is left -1 where it was true and the first pass's output where it was false, and binary_closing's erosion then reads that overwritten mask, so its result differs";
    SCI_41 = "SCI-41", "SciPy linalg.solve", true,
        "SciPy 1.15 solves a diagonal system (every 1 x 1 system) by dividing, so a singular one gives inf or NaN with RuntimeWarnings only (its general path raises LinAlgError: Matrix is singular.), and checks only the matrix for infinities and NaNs, not the right-hand side; SciPy 1.18 raises LinAlgError: A singular matrix detected. and checks both";
    NP_03 = "NP-03", "numpy", true,
        "numpy's float32 log on x86-64 CPUs with AVX2 and FMA3 or AVX-512 is numpy's own kernel, which is not correctly rounded (10,947,841 of the 201,326,593 floats in [1, 2^24] get a result up to 3 units in the last place from the exact value; 78.4 million of all positive floats, up to 4), and the C library's logf on other CPUs: tedana's t2smap takes it for its log-linear T2* and S0 fit (the logarithm of float32 data plus 1), so its maps' last bits, and the curve fit started from them, depend on the CPU";
    SDC_01 = "SDC-01", "sdcflows", true,
        "grid_bspline_weights gives a sampling position beyond the first or the last control point (within distance 2 of it) the end interval's polynomial continued (SciPy's BSpline extrapolation) instead of the cubic B-spline's value: at 1.5 control spacings beyond the grid the weight is -3.27 instead of 0.0208, so a field evaluated there (B0FieldTransform.fit's grid of an oblique target, a target larger than the field map) is wrong by up to the field's own size";
    SDC_02 = "SDC-02", "sdcflows", true,
        "grid_bspline_weights on a sampling grid rotated relative to the control grid warns that the grids are not aligned and still multiplies per-axis weights, each taken from one index of the voxel, which is not the B-spline field at the voxel (measured on a real field rotated 0.5 degrees: 2.3 Hz RMS, 40 Hz at most; at 5 degrees: 20 Hz RMS, 345 Hz); B0FieldTransform.fit meets it on the projected grid of any rotating registration (fMRIPrep's registrations of the oracle runs, about 1 degree: 1.5 to 4.6 Hz RMS, up to 49 Hz, in the brain)";
    SDC_04 = "SDC-04", "sdcflows", true,
        "au2rads (PhaseMap2rads) rescales a constant phase map to NaN everywhere (0 / 0) without an error";
    SDC_05 = "SDC-05", "sdcflows", true,
        "B0FieldTransform.apply accepts a readout time only as a Python float or a list: an integer or a numpy float32 readout time fails with a TypeError";
    SDC_06 = "SDC-06", "sdcflows", true,
        "bspline_grid (and BSplineApprox) divide the affine by every header zoom, so a field map stored as a 4D image with one volume (as fMRIPrep writes its desc-preproc_fieldmap) fails with numpy's broadcasting ValueError";
    SDC_07 = "SDC-07", "sdcflows", true,
        "TOPUPCoeffReorient negates TOPUP's field coefficients (a field in Hz) when the phase-encoding direction, reoriented to RAS, is written with BIDS' letter i, which inverts the field (measured r = -0.999 with the true field; FSL's letter x, which fMRIPrep passes, is not negated)";
    SDC_08 = "SDC-08", "sdcflows", true,
        "B0FieldTransform.apply (and ApplyCoeffsField) fails with an AttributeError on a series read from a file whose axes already run to R, A and S (no reorientation): numpy's rollaxis is given nibabel's ArrayProxy, which has no transpose";
    SDC_09 = "SDC-09", "sdcflows", true,
        "SubtractPhases fails with Python's TypeError of a comparison with None when a phase map's metadata have no EchoTime";
    SDC_10 = "SDC-10", "sdcflows", true,
        "B0FieldTransform.fit with approx (the default of ApplyCoeffsField and of sdcflows' unwarping workflow), on a target not aligned with the coefficients, builds its intermediate grid around the target as given and resamples it at the target's own coordinates, so the data-to-field-map transform is ignored: the field is taken where the target lies before the registration (measured on ds002603's BOLD references, registrations of 2.5 to 3.7 mm: 7.7 to 8.5 Hz RMS, up to 87 Hz in the brain)";
    SDC_11 = "SDC-11", "sdcflows", true,
        "resample_to_zooms (BSplineApprox's resize to zooms_min) onto a grid of a single voxel fails with nitransforms' bare AssertionError (assert targets.ndim == 2 after numpy's squeeze of the one target point), so a field map whose whole extent is below zooms_min cannot be fitted";
    TED_01 = "TED-01", "tedana", true,
        "t2smap's adaptive mask (dropout) takes the 33rd percentile of the first echo's non-zero temporal means, which is NaN when one of them is NaN (a NaN sample, or no volume left), so no voxel equals it and t2smap fails with ValueError: attempt to get argmax of an empty sequence";
    TED_02 = "TED-02", "tedana", true,
        "t2smap --exclude accepts an index equal to the number of volumes (its check is greater than, not greater than or equal), then fails with numpy's IndexError";
    TED_03 = "TED-03", "tedana", true,
        "t2smap without --mask computes one with nilearn's compute_epi_mask; when that finds no voxel (nilearn's MaskWarning: Computed an empty mask) t2smap goes on and fails in the adaptive mask with IndexError: index -1 is out of bounds for axis 0 with size 0, and an image with too few voxels for its threshold fails with ValueError: attempt to get argmax of an empty sequence";
    TED_04 = "TED-04", "tedana", true,
        "t2smap applies a user mask by voxel index without comparing its affine with the data's, so a mask of the same shape in another space is used silently";
    TED_05 = "TED-05", "tedana", true,
        "t2smap caps only the limited T2* map (values above ten times its 99.5th percentile set to it); the full map, from which the optimal combination is weighted and which fMRIPrep keeps as its T2* map, holds the fit's largest values (up to 239,794 s on fMRIPrep's ds003592 call, in 2 to 34 voxels of its four multi-echo calls), where tedana 25.0.1's t2smap capped the full map too";
    TED_07 = "TED-07", "tedana", true,
        "t2smap --fittype curvefit --verbose writes the variance of S0 as the T2* variance map and the variance of T2* as the S0 variance map (curve_fit's covariance diagonal unpacked in the wrong order)";
    TED_08 = "TED-08", "tedana", true,
        "t2smap --fittype curvefit fits a voxel with one good echo with two echoes and keeps its estimate in the full maps, but a failure of that fit is not marked in the failures map, nor are its variances in the --verbose maps";
    TED_09 = "TED-09", "tedana", true,
        "t2smap's log-linear fit (also the start of curvefit) solves every voxel with the same number of good echoes as one least-squares problem, so one infinite sample (an infinite value, or an integer scaled beyond float32) makes the T2* and S0 of all those voxels NaN";
    TED_10 = "TED-10", "tedana", true,
        "t2smap accepts an infinite echo time (-e inf ...: all values at least 1, so taken as milliseconds) and fails in numpy's least squares with LinAlgError: SVD did not converge in Linear Least Squares";
    TED_11 = "TED-11", "tedana", true,
        "t2smap --n-independent-echos 0 fails with Python's ZeroDivisionError";
    TED_12 = "TED-12", "tedana", true,
        "t2smap accepts a single echo (one echo time) and fails later with an unrelated numpy error: IndexError: invalid index to scalar variable (dropout) or a ValueError of numpy's column_stack (log-linear fit)";
    TED_13 = "TED-13", "tedana", true,
        "t2smap --dummy-scans accepts a count that removes every volume (then fails with ValueError: attempt to get argmax of an empty sequence after numpy's 'Mean of empty slice' warnings) and a negative count (which shifts --exclude's indices up instead of removing volumes)";
    TED_14 = "TED-14", "tedana", true,
        "t2smap --debug's message on the T2* floor counts echoes times voxels as voxels (T2* values for N/E·V voxels), so its count and percentage are wrong for more than one echo";
    TED_15 = "TED-15", "tedana", true,
        "t2smap --combmode paid weights each echo by its temporal signal-to-noise ratio, 0 where the echo's standard deviation over time is 0, so a voxel whose good echoes are constant (and every voxel of a one-volume series) has weights summing to zero and t2smap fails with numpy's ZeroDivisionError: Weights sum to zero, can't be normalized";
    TED_16 = "TED-16", "tedana", true,
        "t2smap --exclude accepts a list that removes every volume (with or without --dummy-scans): the adaptive mask is then made from no volume and the log-linear fit solves no rows, so every voxel's T2* is 1/0 (infinite, then set to 500 ms) and S0 is 1, and t2smap writes these maps and the combination they weight with exit status 0 (the curve fit fails with numpy's ValueError of an empty minimum, the dropout method with the argmax of an empty sequence)";
    TED_17 = "TED-17", "tedana", true,
        "t2smap fails with IndexError: too many indices for array: array is 0-dimensional, but 1 were indexed when a single voxel is left for the fit (a one-voxel mask, or one voxel with good signal), with both fit types and both fit modes";
    TED_18 = "TED-18", "tedana", true,
        "t2smap caps the limited T2* map at its 99.5th percentile, which is 0 when more than 99.5 % of its values are 0 (the voxels with one good echo, which the limited map sets to 0): every positive limited T2* is then set to 0, so the limited map holds no estimate and the RMSE is computed with T2* = 0 (numpy's divide-by-zero warning)";
    TED_31 = "TED-31", "tedana", true,
        "t2smap fails with IndexError: index 0 is out of bounds for axis 1 with size 0 when the adaptive mask removes every voxel of the mask (no voxel left for the fit), with both fit types and both fit modes, after writing the adaptive mask image";
    TED_46 = "TED-46", "tedana", true,
        "t2smap's log-linear fit (also the start of curvefit) solves each echo-count group as one batched least-squares problem, so a voxel whose observations have no slope (all equal: no decay, e.g. saturated samples) gets the batch's rounding noise as its slope instead of 0: T2* 1 ms where the noise is negative, 1e16 ms and more where it is positive (the cap can move with them), decided by the voxel's place in the batch and the LAPACK and BLAS builds, never the 500 ms an exact zero slope gives";
    WB_01 = "WB-01", "wb_command", true,
        "every argument is rewritten before it is read, in Unicode's composed form and with every dash as '-', file names included: a file whose name is written otherwise is not found, and an output gets another name";
    WB_02 = "WB-02", "wb_command", true,
        "GIFTI outputs lose every character that is not ASCII from their metadata, column names and label names, each of its bytes with a warning";
    WB_03 = "WB-03", "wb_command", true,
        "a metadata text, column name or label name that holds ']]>' ends its CDATA section early in a GIFTI output, which is then no XML and cannot be read again";
    WB_04 = "WB-04", "wb_command", true,
        "a surface whose arrays are ASCII text and say BigEndian is written with little-endian bytes that still say BigEndian: every program that reads it, Workbench too, swaps them into wrong numbers";
    WB_05 = "WB-05", "wb_command", true,
        "a GIFTI array in base64 with blanks or line breaks inside its text is refused: the decoder stops at the first one";
    WB_06 = "WB-06", "wb_command", true,
        "a GIFTI array of triangles or labels stored as floating point numbers is converted without a check: NaN and numbers outside the 32-bit range give -2147483648 on x86-64";
    WB_07 = "WB-07", "wb_command", true,
        "a GIFTI output whose name has characters that are not ASCII is written under another name, with '_' for each of their bytes and none after the last ASCII character, and an existing file of the given name is deleted";
    WB_08 = "WB-08", "wb_command", true,
        "-metric-mask crashes (a segmentation fault) when neither metric file has a column";
    WB_09 = "WB-09", "wb_command", true,
        "a GIFTI array in base64 without compression is decoded past the end of its memory, by one or two bytes when its size is no multiple of three, by all that is left when its text holds more than its dimensions say: the program aborts or not by what lies there";
    WB_10 = "WB-10", "wb_command", true,
        "a metric file whose array says it has a negative number of rows is refused with the C++ library's words alone (vector::_M_default_append)";
    WB_11 = "WB-11", "wb_command", true,
        "a triangle whose first two vertices are at one place counts as the whole half-line through its third vertex when the nearest point of a surface is looked for, so -surface-sphere-project-unproject moves a vertex to a far place or to NaN, -create-signed-distance-volume gives wrong distances and the resampling commands wrong weights";
    WB_12 = "WB-12", "wb_command", true,
        "NaN in a volume written as INT32, INT64 or UINT64 (-nifti-output-datatype) is converted without a check and gives -2^31, -2^63 or 2^63 on x86-64; 2^63 in INT64 gives -2^63, 2^64 in UINT64 gives 0";
    WB_13 = "WB-13", "wb_command", true,
        "a volume whose axes are not at right angles gets a qform that says they are (with the sform's code) when two of them are more than 90 degrees apart: only angles below 90 degrees are looked for";
    WB_14 = "WB-14", "wb_command", true,
        "-create-signed-distance-volume -winding NORMALS gives a voxel the distance 0 when the nearest vertex belongs to triangles without area alone and no other triangle stands in the way";
    WB_15 = "WB-15", "wb_command", true,
        "-create-signed-distance-volume -winding NORMALS reads memory that was never written for a voxel nearest to an edge of a single triangle (the border of an open surface): it crashes, or adds the normal of another triangle, by what lies there";
    WB_16 = "WB-16", "wb_command", true,
        "a command that writes an affine deletes an empty folder that has the output's name and writes the file in its place";
    WB_17 = "WB-17", "wb_command", true,
        "-surface-affine-regression with a source surface that lies in a plane, or with vertices that are no numbers, writes an affine of unrelated numbers or NaN and succeeds";
    WB_18 = "WB-18", "wb_command", true,
        "the ADAP_BARY_AREA method divides by 0 where a vertex goes only to new vertices whose area is 0: every new vertex that gets a part of it is NaN";
    WB_19 = "WB-19", "wb_command", true,
        "a surface with 50 or more triangles at one place crashes every command that looks for the nearest point of it (a segmentation fault: its search tree divides that place without end)";
    WB_20 = "WB-20", "wb_command", true,
        "-metric-fill-holes and -metric-remove-islands cut every area but the first one's down to whole square millimetres before they look for the largest: a smaller one that comes first is taken when the two differ by less than that, always when all are below 1 mm2";
    WB_21 = "WB-21", "wb_command", true,
        "-metric-dilate -bad-vertex-roi ... -match-maps without -column takes the region's map number -1: it crashes, or reads memory that is no map";
    WB_22 = "WB-22", "wb_command", true,
        "-metric-dilate -match-maps never compares the region's number of maps with the data's: its check stands behind the statement that ends the command; a map the region does not have is read all the same";
    WB_23 = "WB-23", "wb_command", true,
        "-volume-to-surface-mapping converts the ends of the box of voxels around a vertex to 32-bit integers without a check: beyond 2147483647 voxels the box is empty and the vertex gets 0";
    WB_24 = "WB-24", "wb_command", true,
        "-volume-to-surface-mapping -myelin-style does not compare the thickness metric's number of vertices with the surface's: missing ones are read from the memory behind it";
    WB_25 = "WB-25", "wb_command", true,
        "a triangle whose corners lie on one line can get an inside from the rounding of single precision: it then counts as a half-plane, and points far from it get its distance, side or weights";
    WB_26 = "WB-26", "wb_command", true,
        "distances along a surface from a vertex that lies on the line of the edge across from it, straight over that edge, count only their part along the edge: the vertex beyond it seems nearer than it is";
    WB_27 = "WB-27", "wb_command", true,
        "-metric-dilate -linear takes the mean length of the surface's edges for the ways along a line: one edge without a length (a vertex without a place, an area below 0 or that is no number) leaves every cost without a number, and which vertices hide others is then the order of a heap, all over the surface";
    WB_40 = "WB-40", "wb_command", true,
        "voxels that -create-signed-distance-volume itself counts as not computed (0 in -roi-out) keep what a step of its approximation offered them, often with the other side's sign, instead of the fill value: one voxel in six when the approximate limit is close to the exact one";
    SDC_12 = "SDC-12", "sdcflows", true,
        "ReorientImageAndMetadata checks the upper-cased orientation code but reorients to the code as given, so a lower-case one fails in nibabel";
    SDC_14 = "SDC-14", "sdcflows", true,
        "_norm_lap of an image with no positive (or no negative) value after the median's subtraction fails with numpy's IndexError";
    SDC_16 = "SDC-16", "sdcflows", true,
        "the fieldmap-less registration's restriction puts the weight 1.0 at the position of the phase-encoding axis among the fixed image's voxel axes, while ANTs weighs the physical axes: a sagittal or coronal grid frees another axis and holds the phase encoding at 0.1";
    SDC_17 = "SDC-17", "sdcflows", true,
        "2.17.1 lacks three corrections of 2.15.2's estimator search: bids_filters also restrict the fieldmap-less estimation's anatomical reference and targets, no sessionless anatomical reference serves sessioned runs, and the acquisition and ceagent filters never reach the EPI field maps";
    SDC_20 = "SDC-20", "sdcflows", true,
        "get_identifier's KeyError for an unknown index table is the literal text '{by}'";
    SDC_21 = "SDC-21", "sdcflows", true,
        "the files whose B0FieldIdentifier is a list are found by a case-insensitive regular-expression search of every filter, so other subjects' (01 matches 010) or identifiers' files join the estimator";
    SDC_22 = "SDC-22", "sdcflows", true,
        "get_workflow and init_fmap_preproc_wf pass every keyword argument on to the estimator's workflow, which ignores the ones it does not take: a misspelt option is ignored without a word";
    SDC_24 = "SDC-24", "sdcflows", true,
        "_qwarp2ants squeezes every axis of length one before it adds the vector axis, so the warp of a one-slice image loses that spatial axis and is not a displacement field ANTs reads";
    SDC_26 = "SDC-26", "sdcflows", true,
        "init_unwarp_wf given both fmap2data_xfm and data2fmap_xfm, which ApplyCoeffsField declares exclusive, uses data2fmap_xfm and ignores the other without a word";
    SDC_27 = "SDC-27", "sdcflows", true,
        "match_histogram assigns the matched values into an integer image with numpy's cast: values its type cannot hold and NaN have an undefined conversion (on x86-64 a wrapped value)";
    SDC_28 = "SDC-28", "sdcflows", true,
        "epi_mask casts its watershed levels to uint16: a flat residual (0 / 0), a NaN or an infinity, or an overflow, gives an undefined conversion (0 on x86-64)";
    SDC_29 = "SDC-29", "sdcflows", true,
        "its BIDS app builds the fieldmap-less estimators of a participant without field maps without their inputs: they fail when run, after the other estimators' work has started";
    SDC_30 = "SDC-30", "sdcflows", true,
        "its BIDS app records --session-label and never uses it: every session is estimated";
    SDC_31 = "SDC-31", "sdcflows", true,
        "its BIDS app reads --bids-filter-file and never uses it";
    SDC_32 = "SDC-32", "sdcflows", true,
        "its BIDS app records --sloppy and --debug and builds every estimator without them";
    SDC_33 = "SDC-33", "sdcflows", true,
        "its BIDS app accepts option values it then fails on with a Python traceback: a --mem-gb unit it cannot look up, a --bids-filter-file that does not exist or is not JSON, a --use-plugin file that does not exist";
    SDC_35 = "SDC-35", "sdcflows", true,
        "its BIDS app reads --use-plugin's file with PyYAML's load without the Loader argument PyYAML 6 requires, so the option always stops the app with TypeError";
    SDC_36 = "SDC-36", "sdcflows", true,
        "its BIDS app records every participant's estimators in one registry, so two participants that share a B0FieldIdentifier stop it with KeyError";
    SDC_37 = "SDC-37", "sdcflows", true,
        "brain_masker's rough mask without a connected component makes the background the largest component, so the whole image is taken as the brain (a constant image divides 0 by 0)";
    SDC_38 = "SDC-38", "sdcflows", true,
        "brain_masker with no brain seed left after the rough mask's erosion takes the background's probability as the brain's";
    SDC_45 = "SDC-45", "sdcflows", true,
        "FieldmapFile takes its entities from the file's absolute path, where pybids' derivatives patterns (den-, res-, desc-, label-, ...) have no separator before them: a dataset below a folder such as golden-clone or andres-lab gives every file den or res, and the fieldmap-less search queries the layout with them and stops (ValueError: 'den' is not a recognized entity)";
    SDC_46 = "SDC-46", "sdcflows", true,
        "brain_masker with padding=0 crops its random walker's probabilities with [..., 0:-0, 0:-0, 0:-0], an empty slice: the probability and the mask are written as empty (0 x 0 x 0) images and the brain is written unmasked (an empty boolean index changes nothing)";
    SKI_01 = "SKI-01", "scikit-image random_walker", true,
        "with a mask (negative labels or isolated seeds) the Laplacian's nodes are numbered by the remaining edges' ends but the labels by the mask, so a mask pixel without a neighbour in it shifts every later node and the system pairs labels with the wrong pixels";
    SKI_02 = "SKI-02", "scikit-image match_histograms", true,
        "an unsigned-integer image's reference values are counted with numpy's bincount, which refuses a reference with non-integer or negative values, and a uint64 image";
    SKI_03 = "SKI-03", "scikit-image random_walker", true,
        "labels that are not consecutive come back as their consecutive renumbering from 1, not the labels given";
    SKI_04 = "SKI-04", "scikit-image random_walker", true,
        "return_full_prob with no pixel to segment returns the seeds' boolean masks concatenated along the last axis, not the (nlabels, ...) probabilities";
    GLIBC_05 = "GLIBC-05", "glibc 2.35", true,
        "cbrtf is not correctly rounded: about one float in ten (10.6 %) gets a result one unit in the last place from the exact cube root, and 3dUnifize -EPI takes its radius from it (18.3 mm over the cube root of the voxel volume), so on some voxel sizes its ball of neighbours or the radius it prints is another than the exact cube root gives";
    GLIBC_06 = "GLIBC-06", "glibc 2.35", true,
        "tanh (double precision) is not correctly rounded: about one argument in five gets a result one unit in the last place from the exact value, and FSL's bet2 takes its surface's smoothness weight from it at every step, so where such a last bit survives (most of all where a self-intersecting surface is rerun, which amplifies it) the surface and the brain mask are other than the exact tanh gives";
    GLIBC_07 = "GLIBC-07", "glibc 2.35", true,
        "the mathematical functions FSL's and AFNI's programs call are not correctly rounded: the double-precision sin, cos, tan, asin, acos, atan, exp, log and pow (on image intensities, between 0.02 % (log) and 0.21 % (tan) of the arguments get a result one unit in the last place from the exact value) and the single-precision sinf, cosf, atan2f, expf, logf and powf; so fslmaths' -sin, -cos, -tan, -asin, -acos, -atan, -exp, -log and -pow of a double image (-dt double) differ in that last place on those voxels (a float image, the default, keeps the same values), its kernels, -bptf, -tfce and -roc, fslstats' -e and -E and 3dTshift's -wsinc5 and -wsinc9 weights (about 1 % of them) can take another last bit, and the iterative programs (FLIRT and its programs, mcflirt's mutual-information costs, FAST, topup's smoothing, bet2's powers, betsurf's blurring) another path; nor is sincos, which gives the twiddle factors of fslmaths' FFT convolution (through cexp): of the transform lengths 1 to 256, 80 hold a factor one unit in the last place from the exact one, so a few voxels of such a convolution differ in their last place; and numpy's float64 exp and log are the C library's on x86-64 CPUs without AVX-512 (and SciPy's powers C's pow), which tedana's t2smap takes for its S0, its curve fit's model, the T2* floor, the RMSE and the combination's weights; and FreeSurfer's matrices and histograms call cosf and sinf (rotations), expf (Gaussian matrices), exp, pow and log (the histograms' smoothing, robust fit and entropy), log (Gaussian draws) and log2 (the Powell registration's mutual-information costs)";
    AFNI_01 = "AFNI-01", "AFNI", true,
        "a negative scl_slope is dropped where a voxel's series is read (THD_extract_array) but applied elsewhere: 3dTshift's shifted slices come out sign-flipped and scaled, 3dAutomask averages several sub-bricks without the factor, 3dUnifize -EPI's median volume has the wrong sign";
    AFNI_02 = "AFNI-02", "AFNI", true,
        "float32 data with a slope and an intercept are scaled when read and keep the slope in the output header, so they are scaled twice";
    AFNI_03 = "AFNI-03", "AFNI", true,
        "header slice code 2 (sequential decreasing) gives every slice time 0: 3dTshift shifts nothing, and 3dAutomask and 3dUnifize write no slice timing";
    AFNI_05 = "AFNI-05", "3dTshift", true,
        "-no_detrend removes and restores the mean of only the first voxel of each pair; the second is shifted as raw values";
    AFNI_07 = "AFNI-07", "AFNI", true,
        "metre and micron units: the voxel sizes and directions are converted to millimetres but the origin is not (and an oblique matrix is not converted at all)";
    AFNI_08 = "AFNI-08", "AFNI", true,
        "a copy of the input whose slice times are all within 0.003 of 0 is written with slice_end 0";
    AFNI_11 = "AFNI-11", "AFNI", true,
        "an output file that exists already is not written, and the program exits with status 0";
    AFNI_12 = "AFNI-12", "AFNI", true,
        "a -prefix with blanks, shell metacharacters or non-ASCII characters anywhere in its path is refused";
    AFNI_16 = "AFNI-16", "AFNI", true,
        "a voxel-to-world matrix within about 0.01 to 0.024 degrees of plumb (a single-precision test; the angle depends on the voxel size) is written as the exactly plumb matrix of its axes, its tilt discarded";
    AFNI_18 = "AFNI-18", "AFNI", true,
        "an input name with a blank is read as a list of datasets to join in time (unless AFNI_PATH_SPACES_OK is YES), so an input in a directory whose name has a blank cannot be opened";
    AFNI_19 = "AFNI-19", "3dTshift", true,
        "with AFNI_ALLOW_MILLISECONDS set and -TR in milliseconds, the time offset (toffset) is written in milliseconds while the TR is written in seconds, both labelled seconds";
    AFNI_20 = "AFNI-20", "AFNI", true,
        "a dataset of one row (one voxel along y and z) is written as a 1D text file under the NIfTI output name (unless AFNI_WRITE_1D_AS_PREFIX is YES)";
    AFNI_22 = "AFNI-22", "AFNI", true,
        "a -Dname=value global option whose value has blanks, or a blank around its '=', sets another value (-DX=a b sets X to 'a=b'), and one longer than 255 or 1023 characters is cut";
    AFNI_23 = "AFNI-23", "AFNI", true,
        "with AFNI_NIFTI_SCALE=NO, uint8 and int16 data with both a slope and an intercept stay integers with the slope as their scale factor and lose the intercept, so the values written are off by it";
    AFNI_26 = "AFNI-26", "AFNI", true,
        "an output that cannot be written (its directory is missing or cannot be written) is not written, and the program exits with status 0";
    AFNI_41 = "AFNI-41", "3dAutomask", true,
        "-nbhrs outside 6..26 (the range its help gives) is silently replaced: the peeling acts as with 17";
    AFNI_43 = "AFNI-43", "3dAutomask", true,
        "-peels 0 peels once: the help says that 0 turns the peeling off, but the peel count is set to 1 for any value below 1";
    AFNI_45 = "AFNI-45", "3dUnifize", true,
        "with -T2up at or near 100, the contrast is inverted about the value one past the sorted mask values (whatever the memory there holds; usually 0, which zeroes the output)";
    AFNI_47 = "AFNI-47", "3dUnifize", true,
        "a volume of more than a million voxels with an axis of 2 or 3 voxels: its half-size scale image expands back to a grid of another size, which AFNI reads as if it were the input's, past its end";
    AFNI_48 = "AFNI-48", "3dUnifize", true,
        "-T2 given three or more times (the help documents once and twice) leaves the output inverted: neither inverted back nor edge-clipped";
    AFNI_75 = "AFNI-75", "3dUnifize", true,
        "-EPI sets the neighbourhood's radius to 18.3 mm over the voxels' geometric mean size, in voxels, with no upper bound: on micrometre (or otherwise tiny) voxels the ball of neighbours has trillions of points, built before any is used, which fills the machine until the process is stopped";
    AFNI_86 = "AFNI-86", "3dvolreg", true,
        "-nocoarserot matches -noclip's first four letters, which the option scan tests first: it turns the clipping of the registered bricks off and leaves the coarse rotation search on";
    AFNI_87 = "AFNI-87", "3dvolreg", true,
        "a byte dataset's registered sub-bricks are written through mri_to_byte, which stretches each to 0..255.9 from its own minimum and maximum";
    AFNI_88 = "AFNI-88", "3dvolreg", true,
        "an option that needs a value, given last on the command line, reads past the arguments (a crash; -savedisp's check is off by one)";
    AFNI_89 = "AFNI-89", "3dvolreg", true,
        "a base whose least squares cannot be set up (all-zero weights, or a rotated or shifted copy that equals the base under the weight: a constant volume, a dimension below 2) prints lsqfit's errors and crashes at the first registered sub-brick";
    AFNI_90 = "AFNI-90", "3dvolreg", true,
        "-prefix, -dfile and -1Dfile longer than 255 bytes, and a -weight dataset name longer than 255, overflow fixed buffers; -maxdisp1D names are cut to their first 997 bytes";
    AFNI_92 = "AFNI-92", "3dvolreg", true,
        "-maxdisp (the default) sets the automask's clip fraction to 0.333 for the rest of the run, so -nomaxdisp changes -twopass's coarse rotation search (its mask with 0.5): an output-only option changes the registration";
    AFNI_93 = "AFNI-93", "3dvolreg", true,
        "the coarse search of -twopass on a volume too thin for its edge (n - edge <= edge on an axis) sums over no voxel, so every shift scores 0 and the first candidate wins: a start shifted by -2 steps along z and rotated by -9, -18, -9 degrees";
    AFNI_94 = "AFNI-94", "3dvolreg", true,
        "-twopass with -coarse 1 on a volume of 120 or more voxels along every axis halves the coarse step to 0 for the subsampled search, which never ends";
    AFNI_95 = "AFNI-95", "3dvolreg", true,
        "a second -base is refused only when the first was a dataset or an index above 0: -base 0 -base 3 registers to brick 3";
    AFNI_96 = "AFNI-96", "3dvolreg", true,
        "a -rotparent dataset with VOLREG_MATVEC_000000 but without VOLREG_CENTER_OLD or VOLREG_CENTER_BASE (or with fewer than 3 numbers in one) is read through a NULL pointer or past the attribute (a crash or garbage)";
    AFNI_97 = "AFNI-97", "3dvolreg", true,
        "a Fourier rotation whose shear shifts the last of an odd count of rows, and the previous pair's second row, beyond the row length clears the missing second row through a NULL pointer (fft_shift2): a crash";
    AFNI_98 = "AFNI-98", "3dvolreg", true,
        "with -input, the messages about a base index beyond the volumes and a weight of another size print the argument after the options instead of the dataset: (null) when there is none";
    AFNI_99 = "AFNI-99", "3dvolreg", true,
        "-maxdisp and -savedisp convert the matrix to the dataset's axes with their signs but leave the voxel positions unsigned: for an axis stored L2R, P2A or S2I the displacements are those of the mirrored position";
    FSL_01 = "FSL-01", "mcflirt", true,
        "the last volume of the series starts its first stage from the identity, not from the previous volume's result";
    FSL_02 = "FSL-02", "mcflirt", false,
        "the normalised correlation's count N is a running sum of running sums of the weights, so the correlation is effectively uncentred";
    FSL_03 = "FSL-03", "mcflirt", true,
        "the in-plane mode pads the first stage's reference grid twice";
    FSL_04 = "FSL-04", "mcflirt", true,
        "-gdt registers each volume's gradient image to the reference's plain image (the reference's gradient is computed and discarded), and aborts when -out names a directory";
    FSL_05 = "FSL-05", "mcflirt", true,
        "-scaling and -hist are accepted and ignored";
    FSL_06 = "FSL-06", "mcflirt", true,
        "an unknown -cost silently keeps normcorr";
    FSL_07 = "FSL-07", "mcflirt", true,
        "numbers are read with C's atoi and atof (text reads as 0, 1.5 as 1); -help alone exits 1";
    FSL_08 = "FSL-08", "mcflirt", true,
        "the -stats images leave the first and last slices at 0, and their names keep the -out extension inside";
    FSL_09 = "FSL-09", "mcflirt", true,
        "int8 input is written as uint8, and integer outputs are truncated toward zero instead of rounded";
    FSL_10 = "FSL-10", "mcflirt", true,
        "output units are always millimetres and seconds, so a TR in milliseconds is labelled seconds";
    FSL_11 = "FSL-11", "FSL", true,
        "with FSLOUTPUTTYPE unset the programs stop with an error at their first image (exit 1), after the outputs written before it";
    FSL_13 = "FSL-13", "mcflirt", true,
        "-rmsrel and -rmsabs create the .mat directory without -mats (holding only the reference's identity)";
    FSL_14 = "FSL-14", "mcflirt", true,
        "one NaN or infinite voxel makes the volume's centre of mass, and so its matrix, NaN";
    FSL_21 = "FSL-21", "mcflirt", true,
        "with a histogram cost (corratio, mutualinfo, normmi, woods) and -bins below 8, the first stage's histogram has no bins (-bins divided by the 8 mm scale): the costs are degenerate and the matrices arbitrary, and corratio writes before its arrays and aborts";
    FSL_20 = "FSL-20", "mcflirt", true,
        "when the .mat directory cannot be created for another reason than its permissions (a missing parent directory), mcflirt prints an error and exits with status 0, writing neither the matrices, the .par and .rms files nor the corrected series";
    FSL_22 = "FSL-22", "FSL", true,
        "the background value sorts the 2-voxel border with std::sort and operator<: with NaN voxels the order is undefined in C++, so the padding value of a resampled volume is arbitrary";
    FSL_40 = "FSL-40", "bet2", true,
        "the input and output names lose their first '.hdr' wherever it stands (a directory named x.hdr is read as x), and a name with '.img' but no '.hdr' aborts the program";
    FSL_41 = "FSL-41", "bet2", true,
        "with no voxel strictly between the 2nd and 98th percentiles inside the initial sphere (a constant or binary image), the median brain intensity is read from the end of an empty list: FSL crashes";
    FSL_42 = "FSL-42", "bet2", true,
        "numeric options without meaning are used as given: a NaN threshold (-f, -g), a negative, NaN or infinite radius (-r), a smoothness of 0 or less (-w), a centre (-c) or search depth (--parameter_d1/d2) that is not finite";
    FSL_43 = "FSL-43", "bet2, betsurf", true,
        "the fill of a surface's mask starts at the vertices' centroid without a bounds check: a centroid outside the image (a single slice, a surface leaving the grid) writes and reads outside the volume";
    FSL_44 = "FSL-44", "bet", true,
        "the script expands its arguments unquoted: a name with a blank is split into words (an input with a blank is reported not valid, an output with a blank writes other files), and an empty argument ends the options";
    FSL_45 = "FSL-45", "bet", true,
        "-Z crops its outputs back with imglob, called without ${FSLDIR}/bin: with FSL's programs off the PATH the outputs stay padded, and with them on every other image whose name starts with the output's is cropped too";
    FSL_46 = "FSL-46", "bet", true,
        "the cleanup removes every file whose name starts with <output>_tmp, also files the run did not create";
    FSL_47 = "FSL-47", "betsurf", true,
        "--t1only fills the scalp mask from the centre of the outer skull surface, taken in the padded working grid, instead of the scalp surface's";
    FSL_48 = "FSL-48", "betsurf", true,
        "a T2 image on another grid than the T1 (other dimensions or voxel sizes) is sampled at the T1's voxel coordinates";
    FSL_50 = "FSL-50", "betsurf", true,
        "one skull profile whose search range is empty ends the program with status 255 and no message, before any output is written";
    FSL_51 = "FSL-51", "betsurf", true,
        "a profile search can read past the profile's last sample, into memory FSL never set, and use it";
    FSL_52 = "FSL-52", "betsurf", true,
        "mesh files are read without checks: a number that does not read leaves values never set, and a face naming a vertex the file does not have reads past the vertices";
    FSL_53 = "FSL-53", "betsurf", true,
        "a matrix file with fewer than the 12 numbers betsurf uses leaves the missing entries at values never set (the first that does not read is 0)";
    FSL_54 = "FSL-54", "betsurf", true,
        "--t1only exits with status 0 also when it fails (too few arguments, a matrix file it cannot open)";
    FSL_55 = "FSL-55", "betsurf", true,
        "a NaN in the T1 inside the brain surface makes the 98th percentile (std::nth_element) undefined";
    FSL_58 = "FSL-58", "betsurf", true,
        "with no voxel of the T1 inside the brain surface, the 98th percentile of the brain's intensities is read from an empty list (std::nth_element, then the element before the list's start): FSL crashes or uses memory it never wrote";
    FSL_59 = "FSL-59", "mcflirt", true,
        "-sinc_final and -nn_final resample the series with trilinear interpolation (FSL 6.0.7.23: newimage 2601.0 keeps the interpolation method each volume of a series had when it was first accessed, so the method set for the final resampling never reaches it)";
    FSL_60 = "FSL-60", "FSL", true,
        "an image name holding '.img' before its extension (in a directory or in the file's own stem) is opened under another name (FSL 6.0.7.23: NewNifti 5.0.0 replaces the name's last '.img' with '.hdr'): another file is read or written, or the program aborts";
    FSL_61 = "FSL-61", "bet2", true,
        "--binaryMask with an input on another grid than the mask: the brain mask made on the mask's grid is applied over the input's dimensions, reading and writing outside it (FSL 6.0.7.23)";
    FSL_62 = "FSL-62", "bet2", true,
        "--ct with --binaryMask converts the mask instead of the CT image and writes the mask, masked, as the brain image (FSL 6.0.7.23)";
    FSL_63 = "FSL-63", "bet", true,
        "bet -R (and -B with -s) passes bet2's options through bash's echo, which takes leading words made of -n, -e and -E as its own options: a leading -e (bet2's mesh) is dropped, and the other options' backslashes are read as escapes";
    FSL_56 = "FSL-56", "FSL", true,
        "an image saved with two or more NIfTI extensions of different sizes gets the wrong vox_offset (FSL counts the first extension's size once per extension): the data start inside the extensions or after a gap";
    FSL_65 = "FSL-65", "mcflirt", true,
        "an output text file that cannot be opened (its name a directory, its directory missing or not writable): -plots' .par file ends the run at volume 0's line with \"error: unable to open output file!\" and exit status 0, after the first matrix and the .rms files (no other matrix, no corrected series); an .rms file is silently not written";
    FSL_66 = "FSL-66", "mcflirt", true,
        "a negative -bins: each stage has -bins / scale bins (truncated toward zero), prepared for every cost function; with -1 bins the process is killed by SIGFPE (an integer division by zero), with -2 or fewer it aborts with std::bad_array_new_length; nothing is written";
    FSL_68 = "FSL-68", "flirt", true,
        "every error after the command line (an image or matrix file that cannot be read, a matrix of the wrong size, an unknown -bbrtype) ends the program with exit status 0: its main catches every exception and returns 0 after printing the message, with no output written";
    FSL_78 = "FSL-78", "midtrans", true,
        "an error after the transforms are read (a matrix that is not 4 x 4, a singular product, an image that cannot be read) ends the program with exit status 0: its main catches the exception, prints its message and returns 0, with no output written";
    FSL_79 = "FSL-79", "applyxfm4D", true,
        "spline interpolation of an integer image (char, short or int) keeps the spline coefficients in the image's integer type (each filtering pass's results rounded half up, toward zero below -0.5) and converts each interpolated value to the type before the output's own conversion: the values of a coarser, shifted spline";
    FSL_80 = "FSL-80", "applyxfm4D", true,
        "a sinc kernel asked for after another one was defined is replaced by the earlier one whatever their windows and widths: applyxfm4D -3D's rectangular sinc kernel of width 9 becomes the default blackman kernel of width 7 defined just before it";
    FSL_81 = "FSL-81", "aff2rigid", true,
        "aff2rigid stops with NameError: name 'mat' is not defined (FSL 6.0.7.23 runs it on numpy 2.4.6, and numpy 2 removed the mat alias): it never writes its matrix";
    FSL_76 = "FSL-76", "makerot", true,
        "the axis is divided by the square root of its length instead of its length: for an axis that is not of unit length the rotation is by the angle times the square root of the axis's length (30 degrees about 0,0,4 give 60)";
    FSL_77 = "FSL-77", "makerot", true,
        "an axis or centre of fewer than three values reads past the vector's values (what its buffer still holds: the default's zeros or an earlier value of the same option), and values beyond the third are ignored";
    FSL_75 = "FSL-75", "flirt", true,
        "the background value (the 10th percentile of the 2-voxel border) sizes its buffer too small for a volume 3 voxels wide along x (2 or more along y or z) or along y (2 or more along z, x not 2 or 4), as FLIRT's pyramid levels can be: it writes the rest past the buffer (heap corruption: FLIRT may abort or crash later, or finish) and takes the percentile of the values that fit; a 1 x 1 x 1 volume reads an empty buffer; fslmaths' -subsamp2 and -subsamp2offc compute the same value for such sizes (an image 3 voxels wide, as halving a 6-voxel axis makes it), which they never use: fslmaths may abort with glibc's double free or corruption";
    FSL_90 = "FSL-90", "flirt", true,
        "with -anglerep quaternion the search's starting points, which hold Euler angles, are composed as quaternions: the three angles are read as a quaternion's vector part, so a starting point whose angles' squares sum above 1 loses its rotation (FLIRT prints Parameters do not form a valid axis - greater than unity) and the others start from another rotation than the search found";
    FSL_91 = "FSL-91", "flirt", true,
        "a -refweight or -inweight with no voxel of at least 0.01 (an empty weighting mask, such as an image of zeros) is accepted: the weighted images are filtered to zeros and every weight is 0, so every cost is constant (NaN for bbr), and FLIRT writes the matrix its search happens to end at (an arbitrary rotation of its grid)";
    FSL_92 = "FSL-92", "flirt", true,
        "an input or reference of one voxel (1 x 1 x 1) is registered: one value cannot measure an alignment, and FLIRT writes the matrix its search happens to end at (an arbitrary rotation of its grid)";
    FSL_93 = "FSL-93", "flirt", true,
        "a voxel size of 0 in the input's or reference's header (which reading the image counts as 1) makes the base scale 0: every voxel size divided by it is infinite, the initial matrix NaN, and FLIRT never finishes; -basescale 0 the same";
    FSL_96 = "FSL-96", "fast", true,
        "-p's probability maps are never written outside the brain mask (the voxels of value 0 or below), nor anywhere with --nopve when FAST runs no k-means iteration (-W 0 -O 0) or initialises from priors (-a): FAST saves whatever its memory held there, zeros or other values depending on how the memory was reused";
    FSL_97 = "FSL-97", "fast", true,
        "with several channels and -N, the bias field -b saves and -B applies is never computed: FAST saves whatever its memory held (infinite fields and zero images were seen)";
    FSL_98 = "FSL-98", "fast", true,
        "with several channels, sorting the classes by channel 1's means gives each sorted class the covariance, posteriors and other channels' means of another class (the inverse of the sorting permutation): right only when the permutation is its own inverse (no change, a swap, -t 2's reversal), wrong when classes move in a cycle (for example -s means given in a cyclic order)";
    FSL_99 = "FSL-99", "fast", true,
        "numeric options without meaning are used as given: a smoothness (-H, -f, -R) that is not a finite number (a NaN -H passes the check for a negative one and estimates the smoothness against a table of zeros, or with several channels of memory never written), a bias field smoothing extent (-l) of 0 or less or not finite (every voxel ends in class 1), fewer than one class (-n; FAST aborts)";
    FSL_100 = "FSL-100", "fast", true,
        "with FSLDIR unset FAST aborts (std::logic_error) before it segments, even when no priors are asked for (-A avoids it)";
    FSL_101 = "FSL-101", "fast", true,
        "when FLIRT cannot register the priors (-a naming a matrix FLIRT cannot read, a prior it cannot resample), FAST prints that the priors are not used, then initialises from priors it never allocated and crashes";
    FSL_102 = "FSL-102", "fast", true,
        "-a registers the priors by running FLIRT through the shell with the names unquoted: a name with a blank is split into words and the shell's special characters in names are interpreted; with FSLDIR unset and -A the command starts with the text (null), a syntax error of the shell's";
    FSL_103 = "FSL-103", "fast", true,
        "the brain mask (every voxel above 0) leaves out the voxels equal to the image's maximum when the maximum is 2^24 or more (the upper bound maximum + 1 rounds to the maximum in single precision)";
    FSL_104 = "FSL-104", "fast", true,
        "-S n with images of different sizes reads and writes the smaller images past their ends (over channel 1's grid)";
    FSL_111 = "FSL-111", "applyxfm4D", true,
        "a uint8 image is read into a char image, signed on x86-64: its values 128 to 255 are read as v - 256 (255 as -1), so interpolating across 127 and 128, the background value (the border's 10th percentile) and the spline's coefficients are those of the negative values; the output's own conversion wraps a signed char back to its byte";
    FSL_117 = "FSL-117", "topup", true,
        "with --regmod=membrane_energy, Levenberg-Marquardt's steps use a Hessian of the membrane energy measured in mm (each first derivative divided by the voxel size) while the cost and its gradient measure it in voxels: the regularisation's curvature is underestimated by the squared voxel size, so the steps do not follow the cost being minimised";
    FSL_118 = "FSL-118", "topup", true,
        "with --regrid=1 (the default), subsamplings whose largest does not divide the others (3 and 2) stop topup at the first level with the smaller one with \"invalid subsampling factor\", although each divides the image and the command line's check accepted them: the grid is the image grown by the largest subsampling, which the smaller one does not divide";
    FSL_119 = "FSL-119", "topup", true,
        "--fout and --featout's field maps carry the input's intent parameters shifted by one place: the first is written as 0, the second and third as the input's first and second (its third lost)";
    FSL_120 = "FSL-120", "topup", true,
        "with --acqp, an acquisition-parameter file whose number of rows differs from the number of volumes is reported as a mismatch between the image and an empty name (the --datain value, which is not set)";
    FSL_121 = "FSL-121", "topup", true,
        "with FSLDIR unset, a --config name that is not found where topup runs stops topup with the C++ library's text basic_string: construction from null is not valid, which does not say what is missing";
    FSL_122 = "FSL-122", "topup", true,
        "a line of a --config file whose text after its first word is longer than 1023 characters (a long comment) ends the reading of the file there: every setting after it is silently ignored and its defaults used";
    FSL_123 = "FSL-123", "topup", true,
        "a negative --miter at a level runs no iteration there (the level's estimation is skipped silently): the number of iterations is compared as a signed number below an unsigned maximum";
    FSL_124 = "FSL-124", "topup", true,
        "a negative --warpres gives a knot spacing of about four billion voxels (a negative number converted to unsigned): the spline field's kernels need more memory than any machine has, so topup is killed or stops with an allocation failure";
    FSL_125 = "FSL-125", "topup", true,
        "a negative --fwhm is accepted and acts as no smoothing (a kernel of a width that is not positive is the identity), which is not what a smoothing width asks for";
    FSL_126 = "FSL-126", "topup", true,
        "a negative --lambda is accepted: the regularisation rewards a rough field, so the minimisation drives the field to large values and the cost below zero";
    FSL_132 = "FSL-132", "applytopup", true,
        "--interp=spline (the default) is not applied to the first volume of the first --imain image: that volume is resampled by trilinear interpolation (the image's interpolation as read) and every other volume by splines, so with --method=jac the first image's first volume, and with --method=lsr its movement correction, differ from the method asked for";
    FSL_133 = "FSL-133", "applytopup", true,
        "--method=lsr reads the field's displacement just before a line's first voxel from the wrong place when the line's length (the image's size along the phase encoding) does not divide 2^32 (30, 96, 100, ... voxels; powers of two are right): the line is not wrapped around circularly, so the first rows of each line's restoration matrix use the displacement of a voxel in the middle of the line instead of its last voxel";
    FSL_134 = "FSL-134", "applytopup", true,
        "a --topup field other than topup's coefficients on the images' grid: with a field image (topup's --fout or another field map in Hz) --method=jac computes the Jacobian determinant with the y displacements in units of the x voxel size (wrong when the phase encoding is along y and the voxels are not square in x and y); and a field on another grid is not refused: with --method=jac a field with as many voxels as the images but another shape is laid on the images' grid as it is stored (its displacement, and its Jacobian determinant at the same voxel indices, 0 beyond the field's own grid), one with another number of voxels stops applytopup with an internal message; with --method=lsr the field's lines are read past their end";
    FSL_135 = "FSL-135", "applytopup", true,
        "an unknown --method writes no output and exits with status 0 without a message; --method=lsr (and the undocumented vb2D, vb3D and vb4D) with a --topup that gives no movement parameters (a field image, or coefficients without their _movpar.txt) aborts with an internal index error";
    FSL_141 = "FSL-141", "applytopup", true,
        "the undocumented --method=vb2D, vb3D and vb4D count the data points of the noise and regularisation priors (half the number of values) in 32-bit integers: beyond about two billion values (very large 4D images with vb4D) the counts wrap around to wrong, even negative, numbers";
    FSL_142 = "FSL-142", "applytopup", true,
        "the undocumented --method=vb3D and vb4D count two images' data points for the noise prior whatever the number of images restored together: with three or more images of one phase-encoding axis the noise precision is estimated from too few data points (vb2D counts them right)";
    FSL_143 = "FSL-143", "applytopup", true,
        "the undocumented --method=vb3D and vb4D regularise with a smoothness prior whose coupling between a voxel and the voxels next to its neighbours in the adjacent slices (one step along the phase encoding and one slice away) is half what the squared second-difference operator it is built from gives (the coupling within a slice is right)";
    FSL_144 = "FSL-144", "applytopup", true,
        "--method=jac with a phase encoding that has a z component (an acquisition row whose third element is not 0, which topup refuses: it estimates no field for one) silently leaves that component out: the image is displaced along x and y only, so an image encoded along z alone is written uncorrected";
    FSL_145 = "FSL-145", "topup", true,
        "with --splineorder=2, an axis of n voxels shorter than one knot spacing k gets one B-spline coefficient, and one shorter than two spacings two when k is 3 voxels or more, where the general count is ceil((2n + k - 4) / (2k)) + 2 (every other axis): the field's support ends inside the axis, so the field is forced towards 0 at its far end (exactly 0 from 1.5 spacings on) whatever the images show, and a level that refits a field of a single coefficient along an axis stops topup with an internal index error";
    FSL_146 = "FSL-146", "topup", true,
        "with volumes whose phase encodings run along different axes (for example AP, PA, LR and RL), the cost's gradient leaves out of each axis' Jacobian term the volumes not encoded along that axis (their share of the mean prediction's derivative): the gradient is not the cost's, so the minimisers step in a wrong direction (a first Levenberg-Marquardt step can raise the cost) and end where this false gradient vanishes rather than at the cost's minimum";
    FSL_151 = "FSL-151", "fslmaths", true,
        "a value converted to an integer type outside its range, or NaN, wraps around or becomes the most negative integer: values of an integer output type (-odt char, short, int), -rem's integer remainder, numbers and results under -dt char, short or int";
    FSL_152 = "FSL-152", "fslmaths", true,
        "-thr, -thrp, -thrP, -uthr, -uthrp, -uthrP, -bin, -binv and -mas bound their range by the image's maximum plus 1 (or minimum minus 1), which wraps around under -dt char and int and rounds back to the maximum for values from 2^24 (and infinity): the largest (or smallest) voxels are zeroed";
    FSL_153 = "FSL-153", "fslmaths", true,
        "a NaN first voxel makes the image's minimum and maximum NaN: -thr, -uthr, -bin, -binv and -mas then zero every voxel, and -range writes a NaN display range; NaN voxels also count in the lowest bin of the robust range of -thrp, -thrP, -uthrp and -uthrP; along a dimension (-Tmax, -Tmin, -Tmaxn and their X, Y and Z forms) a NaN first value makes the maximum and minimum NaN and the index of the maximum 0, while NaN values elsewhere are left out";
    FSL_154 = "FSL-154", "fslmaths", true,
        "-dt char and -dt input on a uint8 image compute in signed 8-bit values, so the voxels from 128 to 255 are read as negative: -thr, -bin, the comparisons, divisions and conversions to other types treat them as negative (additions keep the right low byte)";
    FSL_155 = "FSL-155", "fslmaths", true,
        "-dt input on an image stored as int8, uint16, uint32, int64, uint64 or float128 computes nothing, writes no output and exits with status 0";
    FSL_156 = "FSL-156", "fslmaths", true,
        "an integer division by zero crashes fslmaths (a floating-point exception): -rem by a number or an image value whose integer part is 0, -div by such a number under -dt char, short or int, -grid with a spacing of 0, and the most negative int divided by -1 under -dt int";
    FSL_157 = "FSL-157", "fslmaths", true,
        "-odt input on an int8 or uint16 image truncates the result toward zero instead of rounding it as the other integer outputs are, and writes an int8 output as uint8: a negative value becomes another (its byte read as unsigned)";
    FSL_158 = "FSL-158", "fslmaths", true,
        "an operation that takes more arguments than remain before the output name reads past the end of the command line: it crashes, or reads the environment";
    FSL_159 = "FSL-159", "fslmaths", true,
        "-div, -rem, -max and -min with an image of another size are not refused: -div and -rem take the values of the image's own corner of the same voxel indices (0 outside it), -max and -min read the second image's values at misplaced positions, or past its end when it is smaller";
    FSL_160 = "FSL-160", "fslmaths", true,
        "a Gaussian kernel of zero width (-s 0, -kernel gauss 0, or a sigma so small that twice its square is 0 in single precision) divides 0 by 0 at its centre: -s, -fmean and -fmeanu then make every voxel NaN instead of leaving the image as it is";
    FSL_161 = "FSL-161", "fslmaths", true,
        "-kernel and -s accept a kernel without voxels (a size of 0 or below along an axis, a negative sigma or radius, or an unknown kernel type) and filter with it: the dilations, erosions and median leave the image as it is, -fmean and -fmeanu make it NaN or 0, -s makes it 0, with the message ERROR:: Empty mask image";
    FSL_162 = "FSL-162", "fslmaths", true,
        "-fmedian, and -dilD at a zero voxel, stop the program (an uncaught exception: sort(): detected NaN) when a NaN lies under the kernel, instead of filtering the other values; -rank and -ranknorm stop it the same way at a voxel whose time series holds a NaN, instead of ranking the other values";
    FSL_163 = "FSL-163", "fslmaths", true,
        "-subsamp2 and -subsamp2offc of a 4D image stop the program (an uncaught exception: 3D only method called by higher-dimensional volume), except -subsamp2offc of even sizes, which keeps the first volume only";
    FSL_164 = "FSL-164", "fslmaths", true,
        "-dog_edge of a 4D image filters the first volume only: the zero crossings of the other volumes are taken from their unfiltered values";
    FSL_165 = "FSL-165", "fslmaths", true,
        "-fillh and -fillh26 of an image with a size of 1 along an axis (a single slice) crash (an integer division by zero in the test for the image's edge)";
    FSL_166 = "FSL-166", "fslmaths", true,
        "-tensor_decomp stops the program (an uncaught exception: Mat::operator(): index out of bounds) at a voxel whose tensor holds a NaN or an infinite value, instead of leaving that voxel at 0";
    FSL_167 = "FSL-167", "fslmaths", true,
        "the standard deviation along a dimension (-Tstd, -Xstd, -Ystd, -Zstd) and -ranknorm's take the variance as (n / (n - 1)) (mean of squares - squared mean) without the clamp at 0 and the guard for one value that the masked variance has: a nearly constant series whose variance rounds below 0 gives NaN, and a dimension of size 1 (-Tstd of a 3D image) gives NaN instead of 0";
    FSL_168 = "FSL-168", "fslmaths", true,
        "the percentiles along a dimension (-Tmedian, -Tperc and their X, Y and Z forms) sort values holding NaN with a comparison NaN breaks: the order is not sorted, so the value taken is arbitrary, and the sort can read and write outside the values (a crash)";
    FSL_169 = "FSL-169", "fslmaths", true,
        "-pval, -pval0 and -cpval with NaN statistics: a NaN statistic gets a p-value (the smallest, 1/T, from -pval; 0 from -cpval), a NaN permutation value counts as smaller than the statistic, and -cpval's maximum of each permutation volume is the maximum of the voxels after its last NaN in storage order";
    FSL_170 = "FSL-170", "fslmaths", true,
        "-ztop of an infinite z gives NaN instead of 0 (for +inf) or 1 (for -inf)";
    FSL_171 = "FSL-171", "fslmaths", true,
        "-bptf with a sigma whose filter half-width is not a valid int (+inf, or a sigma above about 3.6e8 volumes for the high-pass, 5.4e7 for the low-pass): either filter crashes or stops the program (an uncaught exception: std::bad_array_new_length)";
    FSL_172 = "FSL-172", "fslmaths", true,
        "-ptoz of a p-value so small that 1 - p rounds to 1 (below about 1.1e-16) gives an infinite z and prints ndtri domain error for each such voxel, instead of the z of that p-value";
    FSL_173 = "FSL-173", "fslmaths", true,
        "-tfce reads one element past the end of its list of voxels above the lowest threshold in both of its loops over that list (each tests the element before the bound); the element read never changes the result, but the read may fall outside the program's memory when the list fills its allocation to the end of a page";
    FSL_174 = "FSL-174", "fslmaths", true,
        "-tfce and -tfceS with a threshold step that cannot advance the thresholds (a step below the precision of the float threshold it is added to, a NaN step, and for -tfceS a negative one): -tfce never ends, or with a NaN step returns zeros; -tfceS stops (an uncaught exception: std::out_of_range) once its arrays are full";
    FSL_175 = "FSL-175", "fslmaths", true,
        "-tfce of a volume whose maximum is 0 or below (an all-zero statistic image, for example) stops with tfce requires a positive deltaT input when the step is automatic, where no voxel is above the lowest threshold and the enhancement is 0 everywhere";
    FSL_176 = "FSL-176", "fslmaths", true,
        "-tfce and -tfceS accept any connectivity: -tfce joins the neighbours of the largest of 6, 18 and 26 not above it (none below 6), -tfceS none at all unless it is exactly 6, 18 or 26";
    FSL_177 = "FSL-177", "fslmaths", true,
        "-tfceS sizes its arrays of cluster sizes and thresholds from the voxel's value over the step, leaving out the lowest threshold (-tfce_minT) and the rounding of the accumulated float thresholds: with a negative lowest threshold, or one step more than planned, the program stops (an uncaught exception: std::out_of_range), and where the arrays have no element (the voxel's value over the step below 0) or the voxel's volume has no cluster at all it divides by zero (SIGFPE)";
    FSL_178 = "FSL-178", "fslmaths", true,
        "-tfceS with a voxel outside the image reads the image and the cluster labels at the voxel's offset from their start (another voxel, or memory outside the image)";
    FSL_179 = "FSL-179", "fslmaths", true,
        "-roc with a noise image of another size than the input indexes the noise image with the input's sizes: its log transform misses volumes (whose raw values then set the thresholds' range) or reaches voxels twice, and a smaller noise image is read and written outside its memory";
    FSL_180 = "FSL-180", "fslmaths", true,
        "-roc with a truth image without true voxels (or, without a noise image, without zero voxels) divides 0 by 0 for the true (false) positive rates, writes them as NaN to the curve and stops in its quartiles' sort (an uncaught exception: sort(): detected NaN)";
    FSL_181 = "FSL-181", "fslstats", true,
        "NaN values among the voxels counted: -R takes the minimum and maximum from the first value, so a NaN first value makes both NaN (and -x and -X give the first voxel's coordinates); -p and -P sort values holding NaN with a comparison NaN breaks, so the value taken is arbitrary and the sort can read and write outside the values (a crash); -r, -h, -H, -e and -E count NaN values in the lowest bin of their histograms";
    FSL_182 = "FSL-182", "fslstats", true,
        "without a mask, -s takes the variance as (n / (n - 1)) (mean of squares - squared mean) without the clamp at 0 and the guard for one value that the masked variance has (a constant image whose variance rounds below 0 gives NaN, a single voxel NaN), and -S squares each nonzero value in single precision before adding it and does not clamp at 0: a nearly constant image gets a standard deviation of a few parts in ten thousand of its values instead of 0, and a variance rounded below 0 gives NaN";
    FSL_183 = "FSL-183", "fslstats", true,
        "with -t, a 4D -k mask is refused (Mask and image must be the same size) and a -d image stops fslstats at the second time point when it is 3D (an uncaught index error: Invalid t index) or at the first when it is 4D (Image must be the same size as the base image): the volume for the time point is picked but never used";
    FSL_184 = "FSL-184", "fslstats", true,
        "-x and -X with a mask (or thresholds) that selects no voxel read the coordinates of an empty list: fslstats crashes";
    FSL_185 = "FSL-185", "fslstats", true,
        "-e and -E of an image whose robust range is empty (a constant image, after the thresholds and masks) crash fslstats (an integer division by zero indexing the empty histogram) instead of giving the entropy 0";
    FSL_186 = "FSL-186", "fslstats", true,
        "-H with a maximum that is not above the minimum prints no histogram, without a message";
    FSL_187 = "FSL-187", "FSL", true,
        "a value more than about two billion bin widths above a histogram's range is counted in its first bin instead of its last (its bin number does not fit in an int): in fslstats' histograms (-H, -e, -E), and in the robust range of fslstats (-r, -e, -E), fslmaths (-thrp, -thrP, -uthrp, -uthrP), bet2 and flirt, whose 2 % and 98 % limits move when most values are packed far below one value above them";
    FSL_188 = "FSL-188", "fslstats", true,
        "-w of a 4D image without nonzero voxels gives the time range as a first volume of tsize - 1 with a size of 2 - tsize (negative for three or more volumes), while the x, y and z ranges cover the whole image";
    FSL_189 = "FSL-189", "fslstats", true,
        "with -json, -v and -V write the number of voxels in single precision: above 16,777,216 voxels (a 4D series, a large 3D image) the count is rounded";
    FSL_191 = "FSL-191", "fslmaths", true,
        "-fmean and -fmeanu with a kernel large enough for FSL's FFT convolution (nvox * nker > 44 * 2 nvox * log2(2 nvox)) make every voxel of a volume NaN when one of its voxels is NaN or infinite, where the direct sum FSL uses for smaller kernels leaves NaN only within the kernel's reach of that voxel";
    FSL_192 = "FSL-192", "fslmaths", true,
        "-fmean and -fmeanu with a kernel large enough for FSL's FFT convolution (nvox * nker > 44 * 2 nvox * log2(2 nvox)) apply the kernel mirrored along every axis (a true convolution), where the direct sum FSL uses for smaller kernels or larger images applies it as stored (a correlation): for a kernel that is not point-symmetric, or of an even size, the result depends on the kernel's and the image's sizes";
    FSL_193 = "FSL-193", "fslmaths", true,
        "-roc with a curve file that cannot be written (a folder that does not exist, no permission) writes no curve and says nothing: the run goes on and exits 0";
    FSL_201 = "FSL-201", "topup", true,
        "with --estmov=1, the derivatives of the predicted volumes with respect to the rotations are forward differences (a step of 1e-5 rad) of rotation matrices built with a single-precision angle, cosine and sine and an axis entry slightly different from 1: their rounding, divided by the small step, adds a false scaling along the rotation's axis and errors of about 1 % to the matrix' derivative, so the gradient and the Gauss-Newton Hessian of the movements are not the cost's (the rotations' entries 0.4 to 40 % off on real images) and the minimisers end where this false gradient vanishes rather than at the cost's minimum";
    FSL_202 = "FSL-202", "fast", true,
        "with one channel, each class's variance (in the log domain) subtracts the single-precision square of the single-precision mean from the mean of the squares: the two nearly cancel, so the variances of classes with a small spread (white matter) are off by up to about 0.3 % (a few % for intensities above 2^24), which moves the labels and partial volumes (up to hundreds of voxels from those of the exactly computed statistics)";
    FSL_203 = "FSL-203", "fast", true,
        "an input whose first voxel is NaN has a NaN minimum and maximum (they start from the first voxel and NaN never replaces them): the negative values are not cleared and, with one channel, the brain mask (every voxel between 0 and the maximum + 1) is empty, so FAST stops with an exception (exit 255) or segments nothing";
    FSL_204 = "FSL-204", "pointflirt", true,
        "with two coordinate files that are both empty or missing (no points), pointflirt crashes (a segmentation fault) after its messages instead of saying that there are no points to fit";
    FSL_211 = "FSL-211", "standard_space_roi", true,
        "the script expands its arguments unquoted: a name with a blank is split into words (an input, reference or mask with a blank is reported not valid, an output with a blank writes and removes other files, an option with a blank ends the options with a message of the shell), and FLIRT's options given after the script's are split again";
    FSL_212 = "FSL-212", "standard_space_roi", true,
        "the cleanup removes every file whose name starts with <output>_tmp, also files the run did not create (a missing one makes rm fail and the script exit 1)";
    FSL_213 = "FSL-213", "standard_space_roi", true,
        "a variable maskthr in the environment is applied, as fslmaths options, to the standard-space mask transformed into the input's space (the script sets it only for -b)";
    FSL_214 = "FSL-214", "standard_space_roi", true,
        "a program that fails (FLIRT refusing an option, an image FSL cannot read or write) does not stop the script: the next steps run on what is missing, and the script exits with the status of its cleanup, 0 when nothing else went wrong, mostly without an output";
    FSL_215 = "FSL-215", "fslroi", true,
        "fslroi exits with status 0 after the errors it reports (an image that cannot be read, an invalid region, a time index outside the series), without writing an output";
    FSL_216 = "FSL-216", "bet", true,
        "bet -S computes its eye threshold (3.5 standard deviations above the brain's mean) with dc from the numbers fslstats prints, which dc misreads when a number is printed with an exponent (its e and sign are taken as commands), with a minus sign (a subtraction), or as nan or inf (commands): the threshold is wrong or empty";
    FSL_217 = "FSL-217", "fslroi", true,
        "fslroi and fslmerge (and bet -F and -Z, which run them) write an int8 image as uint8 with the same bytes: every negative value becomes another (128 to 255), and bet2 then runs on those values";
    FSL_241 = "FSL-241", "midtrans", true,
        "transforms whose values reach beyond double precision in its averages (a scale of 1e200, a translation of 1e300) make midtrans write rows of NaN, or report its failed singular value decomposition as a matrix-size error, and exit 0, instead of saying that the transforms cannot be averaged";
    FSL_242 = "FSL-242", "topup", true,
        "with --minmet=1 (scaled conjugate gradients), a level whose last iteration's step is rejected (its cost above the current point's) ends at that rejected point, not at the lowest cost the level found: the next level, or the outputs, start from a worse field (and movements) than the level had";
    FSL_261 = "FSL-261", "prelude", true,
        "--removeramps estimates, removes and restores the linear phase ramps without the voxels of the image's last column, row and slice: their differences do not count in the ramps and their phase keeps the ramp while the rest loses it; an image of one slice gets no ramp removed at all";
    FSL_262 = "FSL-262", "prelude", true,
        "with several volumes, --savemask and --labels write each volume's mask and labels to the same file in turn: only the last volume's are kept";
    FSL_263 = "FSL-263", "prelude", true,
        "-c with an image that is not complex takes the file's bytes as single-precision floats (right only for float32 data, without its scaling; other types give other values or are read past their end) and takes every imaginary value from memory that was never written";
    FSL_264 = "FSL-264", "prelude", true,
        "-c with a complex image stored in the other byte order (big-endian) exchanges its real and imaginary parts (each value's 8 bytes are swapped as one), so the phase is wrong";
    FSL_265 = "FSL-265", "prelude", true,
        "-c with a complex128 (double-precision) image reads none of its values: every value comes from memory past the empty data buffer";
    FSL_266 = "FSL-266", "prelude", true,
        "-v with --removeramps writes the ramp-free phase to an image named grot in the working directory, replacing any file of that name";
    FSL_268 = "FSL-268", "prelude", true,
        "NaN values in the magnitude (or mask) image enter the sort of the percentiles that set the default mask threshold (their place undefined), and a NaN first voxel makes the image's maximum NaN, so the mask is empty and the unwrapped phase all zeros";
    FSL_269 = "FSL-269", "prelude", true,
        "NaN phase values inside the mask enter the labels: their constraints are NaN, merged last from the most negative integer as their offset, so a region labelled together with a NaN voxel, or merged into one through a NaN constraint, is moved by about 2^31 cycles (the phase written is of the order of 1e10), and with -s NaN differences between slices are sorted in an undefined order";
    FSL_270 = "FSL-270", "prelude", true,
        "--end before --start processes no volume and writes no unwrapped output, yet exits 0 (the raw phase output, if asked for, is written)";
    FSL_271 = "FSL-271", "prelude", true,
        "a magnitude or mask image of another size than the phase image is not refused: it is read by the phase image's voxel indices, outside its own extent by its extrapolation, so the mask does not correspond to the phase";
    FSL_272 = "FSL-272", "prelude", true,
        "the phase range check (more than 3 pi refused) and the rewrap to [-pi, pi] (beyond 1.001 pi) take the image's maximum and minimum from its first value on: a NaN first value (the first voxel of a masked or divided phase map) makes both NaN, so a phase from 0 to 2 pi is not rewrapped and is unwrapped with whole cycles wrong in some regions, and a phase of any range is not refused";
    FSL_273 = "FSL-273", "applytopup", true,
        "--method=jac divides the field's derivatives by the field's own voxel sizes (a coefficient field's intent parameters, a field image's header) while the displacement it applies is laid at the images' voxel indices in the images' voxel sizes: a field of the images' shape whose voxel sizes differ from the images' gets a Jacobian determinant scaled along each phase-encoded axis by the ratio of the voxel sizes, not the Jacobian of the displacement applied, so the intensities are modulated wrongly";
    ITK_50 = "ITK-50", "ITK", true,
        "KdTreeBasedKmeansEstimator never counts the point a k-d tree node is split at when it divides the node between centres: those points are left out of the pass's new centres";
    ITK_51 = "ITK-51", "ITK", true,
        "TDistribution's density divides Gamma((n+1)/2) by Gamma(n/2), both infinite above about 340 degrees of freedom: the density and InverseCDF are NaN, so GrubbsRosnerListSampleFilter finds no outlier in a sample of more than about 342 values";
    ANTS_90 = "ANTS-90", "Atropos", true,
        "KMeans with several intensity images starts its second k-means (on every image) from the mask's mean instead of the first k-means' class means, and then keeps the first k-means' labels: only the first image decides the initial labelling";
    ANTS_91 = "ANTS-91", "Atropos", true,
        "Otsu finds the first image's range from FLT_MIN with else-if, so the histogram can miss the brightest voxel and, for negative images, extends to 0";
    ANTS_92 = "ANTS-92", "Atropos", true,
        "Random labels every voxel, outside the mask too, and those voxels enter the first estimates of the classes";
    ANTS_93 = "ANTS-93", "Atropos", true,
        "the adaptive smoothing weights of several -a options are applied in reverse order (the first image gets the last option's weight)";
    ANTS_94 = "ANTS-94", "Atropos", true,
        "the outlier filters keep their previous output: BoxPlot computes its replacement values from a histogram that also holds the previous call's values, and GrubbsRosner gives the second and later images the first image's values";
    ANTS_95 = "ANTS-95", "Atropos", true,
        "ManifoldParzenWindows evaluates every class without its posterior weights, so all classes have the same likelihood up to a constant";
    ANTS_96 = "ANTS-96", "Atropos", true,
        "partial-volume classes are never re-estimated: their Gaussians keep the initial labelling's means";
    ANTS_97 = "ANTS-97", "Atropos", true,
        "with --minimize-memory-usage the prior probability images are stored with their voxel numbers in float, so in images of more than 2^24 voxels prior values land on rounded voxel numbers";
    ANTS_98 = "ANTS-98", "Atropos", true,
        "KMeans takes the first image's range from the voxels labelled 1 in the mask only: a mask with other values gives infinite initial centres";
    ANTS_99 = "ANTS-99", "ANTs", true,
        "without -d every image is taken as 3D (Atropos, N4BiasFieldCorrection, DenoiseImage): the program asks the image reader for the dimension before the reader has read the header, and NIfTI's reader answers 3";
    ANTS_100 = "ANTS-100", "Atropos", true,
        "prior probability images given as one vector image (without --minimize-memory-usage) all hold the last component: every class gets the last class's prior";
    ANTS_101 = "ANTS-101", "Atropos", true,
        "-p with a name other than Socrates, Plato, Aristotle or Sigmoid silently keeps Socrates";
    ANTS_102 = "ANTS-102", "Atropos", true,
        "--icm in its documented bracketed form ([async,iterations,codeImage]) aborts: the option's empty name is converted to a bool";
    ANTS_103 = "ANTS-103", "Atropos", true,
        "JointShapeAndOrientationProbability evaluates its histograms at the raw tensor components, at a point whose second coordinate is never set (uninitialized memory)";
    ANTS_104 = "ANTS-104", "Atropos", true,
        "ManifoldParzenWindows' local covariances (a covariance neighbourhood above 0) double the running diagonal sums at every neighbour and add the running upper values to the lower triangle";
    ANTS_105 = "ANTS-105", "Atropos", true,
        "--minimize-memory-usage with prior probability images and a mask crashes: the check of the priors against the mask rebuilds a prior on the first intensity image before any is read";
    ANTS_106 = "ANTS-106", "Atropos", true,
        "partial-volume classes with their likelihoods and an MRF never win a voxel: the MRF compares the tissue labels of each partial-volume set but never the partial-volume label itself, so a partial-volume label costs +1 against every neighbour and Atropos stops";
    ANTS_107 = "ANTS-107", "Atropos", true,
        "with GrubbsRosner, whose output keeps growing (ANTS-94), Atropos weighs the samples beyond the masked voxels with weights it never sets (uninitialized memory): the class parameters depend on what the memory held";
    ITK_60 = "ITK-60", "ITK", true,
        "LandmarkBasedTransformInitializer's 2D rigid fit takes the angle -pi/2 whenever the landmarks' summed dot product is within 5e-5 of 0, whatever the sign of their cross product (a quarter turn the other way gives the opposite rotation)";
    ITK_95 = "ITK-95", "ITK", true,
        "the grayscale dilation, erosion, opening and closing with a radius of 0, and in four dimensions with any, and ImageMath's NeighborhoodStats give values of another place in the first plane of an image one voxel wide, and on one of two voxels in another axis than the first and last";
    ITK_96 = "ITK-96", "ITK", true,
        "the HDF5 transform writer (with compression) cannot write a transform without parameters (a chunk of 0 values): an IdentityTransform, or the inverse a displacement field without an inverse field gives, stops the file part-written with HDF5's error";
    ITK_97 = "ITK-97", "ITK", true,
        "a sampled metric's derivative at a sample point outside the virtual region (a shrink factor: the samples are drawn on the fixed image) is added at the region's linear offset of its index, another voxel's parameters (StorePointDerivativeResult checks nothing)";
    ITK_100 = "ITK-100", "ITK", true,
        "MattesMutualInformationImageToImageMetricv4 keeps its joint histogram images from a stage's first level, so a later level whose analysis region has one intensity (a bin size of 0) never reaches ImageBase::SetSpacing's exception, as the first level does: the bin size is used silently, the bin indices are NaN or infinite and clamped, the metric is 0";
    ITK_99 = "ITK-99", "ITK", true,
        "a sampled metric's derivative at a sample point outside the virtual region whose linear offset falls outside the derivative array is written past its end: memory it does not own";
    ITK_98 = "ITK-98", "ITK", true,
        "B-spline interpolation mirrors a support index only once at each end of an axis: on an axis too short for the spline's support (2 voxels for orders 3 and 4, 2 or 3 for order 5) it reads the coefficient image outside its buffer, memory it never wrote";
    ITK_103 = "ITK-103", "VXL", false,
        "VXL's L-BFGS (netlib's lbfgs translated by f2c) steps its line search's first stage from the unmodified function values where Nocedal's Fortran passes the modified ones (FXM, FYM), and then rebuilds them from stale values";
    ITK_104 = "ITK-104", "VXL", true,
        "VXL's L-BFGS resets ys to 0 on every call (a local of the C function, saved in the Fortran), so a caller that supplies the diagonal (DIAGCO) gets an infinite 1/ys";
    ITK_105 = "ITK-105", "VXL", true,
        "VXL's L-BFGS prints its vectors (IPRINT(2) of 1 and above) scaled from the signed value that last exceeded the running maximum in magnitude rather than from the largest magnitude, and divides a vector of zeros by 0";
    ITK_106 = "ITK-106", "VXL", true,
        "VXL's L-BFGS prints its vectors X and G (IPRINT(2) of 1 and above) from the double before each array, memory it does not own, and drops their last element (lb1 passes write50 the pointers it decremented for Fortran's indexing)";
    ITK_107 = "ITK-107", "VXL", true,
        "vnl_inverse of a 2 x 2, 3 x 3 or 4 x 4 matrix whose determinant is 0 returns an uninitialised vnl_matrix_fixed (its assertion is compiled out): memory contents";
    ITK_108 = "ITK-108", "VXL", true,
        "vnl_cholesky never initialises rcond_ and LINPACK's dpoco leaves it unset for a matrix that is not positive definite: rcond(), and the estimate_condition mode's message, give memory contents";
    ITK_109 = "ITK-109", "VXL", true,
        "vnl_cholesky::determinant (LINPACK's dpodi) keeps its mantissa in [1, 10) with loops that never end when it is not finite: a factor with an infinite or NaN diagonal entry, or one whose square overflows the mantissa";
    ITK_110 = "ITK-110", "VXL", true,
        "vnl_real_eigensystem never writes Vreal's columns of a complex eigenvalue pair (the matrix is allocated uninitialised): those columns are memory contents";
    ITK_111 = "ITK-111", "VXL", true,
        "when EISPACK's hqr2 fails (30 n iterations), vnl_real_eigensystem reads the eigenvalues it had not found from uninitialised vectors: D and the columns built from them depend on memory contents";
    ITK_112 = "ITK-112", "VXL", true,
        "EISPACK's balanc (vnl_real_eigensystem) never returns on a matrix with an infinite or NaN entry, or entries so large that a row's or column's scaled sum overflows, in the part it balances";
    ITK_113 = "ITK-113", "VXL", true,
        "vnl_qr::solve (and inverse) of a matrix with one row whose entry is 0 never writes the solution (LINPACK's info is 1 and VNL's vector is uninitialised): memory contents";
    ITK_114 = "ITK-114", "VXL", true,
        "vnl_brent_minimizer (and vnl_brent and vnl_powell, which use it) can loop for ever, coming back to the same points: on a bracket with an infinite end where the cost is NaN or not lower than at the best point (the golden-section step lands on that end again and again), or whose ends are so large that their sum overflows (the midpoint is infinite, the stopping test never passes, two points take turns)";
    ITK_115 = "ITK-115", "VXL", true,
        "vnl_symmetric_eigensystem never returns on many matrices with an infinite or NaN entry: EISPACK's pythag loops for ever when its second argument is NaN or both are infinite (its iteration starts from a NaN ratio and never meets its stopping test), and tql2 makes such calls, once after reading and writing one element past its arrays (when a NaN is left at the end of the subdiagonal)";
    ITK_116 = "ITK-116", "VXL", true,
        "vnl_svd (LINPACK's svdc) can loop for ever on a matrix with an infinite or NaN entry: its deflation and splitting steps do not count towards the iteration limit, and they can come back to the same singular values and superdiagonal again and again";
    ITK_117 = "ITK-117", "VXL", true,
        "vnl_real_eigensystem takes an eigenvalue whose imaginary part is not 0 for the first of a complex pair; when the last eigenvalue's imaginary part is NaN it reads the eigenvector's imaginary part from one row past its eigenvector matrix and writes the conjugate one element past its eigenvalues: memory contents, and the program can crash";
    ANTS_110 = "ANTS-110", "antsAI", true,
        "the blob alignment keeps the blob pairs whose displacements have about the same length as the others' (the squared distance between a pair's fixed and moving blob over another pair's), not those whose distances to the other blobs are preserved between the images, as its comment and ImageMath's MatchBlobs say";
    ANTS_111 = "ANTS-111", "ANTs", true,
        "once no blob pair with a positive patch correlation is left, the pairing takes the first fixed and the first moving blob again at every step (an uncorrelated and repeated pair) until it has as many pairs as asked or has tried every fixed blob";
    ANTS_112 = "ANTS-112", "ANTs", true,
        "the blob detector does not keep the N strongest maxima: after each scale it drops every later maximum below the weakest one kept even while fewer than N are kept, and when a heap has just filled it lets a weaker maximum push out the heap's weakest one";
    ANTS_114 = "ANTS-114", "antsAI", true,
        "a rigid or similarity blob alignment that keeps no landmark writes a transform of NaNs (ITK's rigid landmark fits divide the landmark sums by their count, 0)";
    ANTS_116 = "ANTS-116", "ANTs", true,
        "the blob alignment compares two blobs' patches after turning the moving one with a rotation built from the patches' principal axes, whose signs are arbitrary, without checking its determinant: identical patches can be compared reflected or turned by 180 degrees";
    ANTS_160 = "ANTS-160", "ResampleImage", true,
        "Gaussian interpolation given fewer sigmas than dimensions reads the missing sigmas past the end of their list: the result depends on memory the program never wrote";
    ANTS_162 = "ANTS-162", "ANTs", true,
        "N4BiasFieldCorrection's B-spline lattice and padding, and ResampleImage's and ResampleImageBySpacing's output grids, are sized from the image's physical extent with no check: a header in metres or micrometres, or a 4D image's time axis, can make a tiny input need more memory than any machine has, which fills the machine until the process is stopped";
    ANTS_163 = "ANTS-163", "ImageMath", true,
        "Normalize pairs the voxels of a mask on another grid with the image's in memory order, and reads outside the image when the mask is larger";
    ANTS_164 = "ANTS-164", "ImageMath", true,
        "MinMaxMean, Where, nvols and SetOrGetPixel's Get compute their answer and print nothing (their output lines are commented out), and exit 0";
    ANTS_165 = "ANTS-165", "ImageMath", true,
        "SetOrGetPixel with a position outside the image writes nothing, silently, and exits 0";
    ANTS_166 = "ANTS-166", "ImageMath", true,
        "Finite reads its replacement value from the image's name (0 unless the name begins with a number) and ignores the value given";
    ANTS_167 = "ANTS-167", "ImageMath", true,
        "PValueImage gives a t value between 0 and 1 one minus its p-value (0.5 to 0.84): it takes the upper tail only from t = 1 on";
    ANTS_168 = "ANTS-168", "ImageMath", true,
        "MajorityVoting with a fraction names its second image by counting back from the last '.', 'n' or 'i' of the output's name: right for .nii.gz only (out.nii gives ou_Maskt.nii), and it aborts for short names of other formats";
    ANTS_169 = "ANTS-169", "ImageMath", true,
        "AverageLabels crashes at the first label above 0: it never stores the images it averages into";
    ANTS_170 = "ANTS-170", "ImageMath", true,
        "the numbered outputs of AverageLabels, STAPLE, TimeSeriesSubset and SplitAlternatingTimeSeries are named by splitting the whole path at its first dot, so a dot in a folder's name puts them elsewhere";
    ANTS_171 = "ANTS-171", "ImageMath", true,
        "PValueImage takes 0 or a negative number of degrees of freedom (which wraps around to about 4.3 billion) and writes a step or the normal distribution's values";
    ANTS_172 = "ANTS-172", "ImageMath", true,
        "PearsonCorrelation and CountVoxelDifference sum in single precision, so on a whole-head image the third digit of what they print is wrong";
    ANTS_173 = "ANTS-173", "ImageMath", true,
        "WindowImage with a window whose minimum is not below its maximum writes NaN or the output's ends the wrong way round, and exits 0";
    ANTS_174 = "ANTS-174", "ImageMath", true,
        "ClosestSimplifiedHeaderMatrix rounds a negative origin towards zero at the second decimal (adds 0.5 and truncates), up to 0.01 mm off";
    ANTS_175 = "ANTS-175", "ImageMath", true,
        "ShiftImageSlicesInTime reads a negative shift as an unsigned number (-1 is 4294967295), so it shifts by that number modulo the axis' length instead of backwards";
    ANTS_176 = "ANTS-176", "ImageMath", true,
        "mresample with a number in place of its second image writes an image of zeros, and exits 0";
    ANTS_177 = "ANTS-177", "ImageMath", true,
        "ConvertImageToFile crashes without its mask, which its help calls optional";
    ANTS_178 = "ANTS-178", "ImageMath", true,
        "TileImages places every tile by the size of the last image instead of the largest, so tiles of different sizes overlap or leave gaps at the wrong places";
    ANTS_179 = "ANTS-179", "ImageMath", true,
        "Project with a projection other than 0 (sum), 1 (maximum) and 2 (minimum) writes nothing, silently, and exits 0";
    ANTS_180 = "ANTS-180", "ImageMath", true,
        "the mean along an axis (AverageOverDimension, the mean of TimeSeriesSimpleSubtraction) divides the sum of n values by n + 1";
    ANTS_181 = "ANTS-181", "ImageMath", true,
        "TimeSeriesAssemble copies every volume by its voxels' indices without comparing sizes: a smaller one leaves zeros, a larger one lands in other voxels or outside the memory";
    ANTS_182 = "ANTS-182", "ImageMath", true,
        "PCASLQuantifyCBF does nothing and exits 0: its call is commented out";
    ANTS_183 = "ANTS-183", "ImageMath", true,
        "TimeSeriesSubset asked for 0 volumes writes nothing, silently, and exits 0";
    ANTS_184 = "ANTS-184", "ImageMath", true,
        "SplitAlternatingTimeSeries aborts for every series: its filter has no method for ITK 5's threading (and, as written, would give each half the series' repetition time, though its volumes are two apart)";
    ANTS_185 = "ANTS-185", "ImageMath", true,
        "ClosestSimplifiedHeaderMatrix rounds each element of the direction by itself: turned by 30 to 60 degrees about an axis, two elements of a row become 1 and the header holds no direction (ITK then refuses to read the image)";
    ANTS_186 = "ANTS-186", "ImageMath", true,
        "MajorityVoting counts the votes for a negative label outside its array, in memory it does not own: a crash, or a result that depends on it";
    ANTS_187 = "ANTS-187", "antsApplyTransforms", true,
        "antsApplyTransforms turns the vectors of a vector image (-e vector, physical-vector) by the rotations of a chain of transforms in the opposite order of the mapping: wrong directions wherever the rotations do not commute";
    ANTS_188 = "ANTS-188", "antsApplyTransforms", true,
        "antsApplyTransforms -e five-dimensional keeps only the last volume along the fourth axis when it has more than one, and crashes with -d 2 and -d 4 (it writes a fourth index into three-dimensional indices, and leaves the fifth unset)";
    ANTS_189 = "ANTS-189", "antsApplyTransforms", true,
        "antsApplyTransforms ignores the output type (-u) of a tensor image";
    ANTS_190 = "ANTS-190", "antsApplyTransforms", true,
        "antsApplyTransforms checks the file's dimensions and components for scalar images only: with another -e, a file of another kind has its first block read and the rest dropped, or its components mixed into the ones expected, without a word";
    ANTS_191 = "ANTS-191", "antsApplyTransforms", true,
        "antsApplyTransforms -d 4 with a tensor image or a time series writes nothing and ends with exit status 0 (it says why only with --verbose 1)";
    ANTS_192 = "ANTS-192", "antsApplyTransforms", true,
        "antsApplyTransforms -d 2 checks --time-index against memory after the image's size (it reads the size of a fourth axis from a three-dimensional image)";
    ANTS_193 = "ANTS-193", "antsApplyTransforms", true,
        "antsApplyTransforms without -o does all its work, writes nothing and ends with exit status 0";
    ANTS_194 = "ANTS-194", "ImageMath", true,
        "TimeSeriesToMatrix takes its output's extension from the first dot of the name: a name with another dot (run-1.bold.csv) writes nothing, without a word";
    ANTS_195 = "ANTS-195", "ImageMath", true,
        "STAPLE makes NaN of the whole image for a label nobody drew (one skipped between 1 and the largest), or that everybody drew everywhere";
    ANTS_196 = "ANTS-196", "ImageMath", true,
        "ComputeTimeSeriesLeverage leaves out the last of the k neighbours of each volume, and gives NaN for a volume left without any";
    ANTS_197 = "ANTS-197", "ImageMath", true,
        "TimeSeriesInterpolationSubtraction places the label volumes one repetition time too late, so it subtracts label values of another time than the control's";
    ANTS_198 = "ANTS-198", "ImageMath", true,
        "TimeSeriesInterpolationSubtraction writes the last volume of an odd number outside its memory (a crash), and aborts when the control series is asked for without the label's";
    ANTS_199 = "ANTS-199", "ImageMath", true,
        "SliceTimingCorrection writes nothing for any series and exits 0 (its filter has no method for ITK 5's threading)";
    ANTS_200 = "ANTS-200", "ImageMath", true,
        "PASL and pCASL do not use the values of the M0 image they are given: 2800 stands for every voxel that is not 0";
    ANTS_201 = "ANTS-201", "ImageMath", true,
        "PASL takes a slice's delay from the number of the volume, so the decay grows along the series; pCASL computes another formula than the model it states, and its sign does not follow which volume is the control";
    ANTS_202 = "ANTS-202", "ImageMath", true,
        "PASL and pCASL write NaN where nothing is computed (M0 is 0), MTR where both images are 0";
    ANTS_203 = "ANTS-203", "ImageMath", true,
        "PASLQuantifyCBF aborts for every image (its filter has no method for ITK 5's threading); as written it would also take the bolus' time from the inversion time, give the first slice a negative delay and count lambda twice";
    ANTS_204 = "ANTS-204", "ImageMath", true,
        "CompCorrAuto writes the voxels of other labels than 1 outside its memory, and fills the voxels that never change with random numbers seeded by the clock";
    ANTS_205 = "ANTS-205", "ImageMath", true,
        "SliceTimingCorrection, TimeSeriesInterpolationSubtraction, PASLQuantifyCBF, PASL and pCASL ignore words they do not know (an interpolation, a parameter), without a word";
    ANTS_206 = "ANTS-206", "ImageMath", true,
        "LabelStats and DiceAndMinDistSum count voxels in single precision, up to 2^24, and LabelStats sums the values in it: a large label's mass loses digits";
    ANTS_207 = "ANTS-207", "ImageMath", true,
        "LabelThickness counts a border voxel for the difference of its label and its smallest neighbour's, so for another label where two touch at the border, and takes the voxel's size as its volume to the power 0.3333 in every dimension";
    ANTS_208 = "ANTS-208", "ImageMath", true,
        "RemoveLabelInterfaces changes the image while it reads it: only the side of an interface it meets first is removed";
    ANTS_209 = "ANTS-209", "ImageMath", true,
        "CorrelationVoting leaves the product of the neighbourhood's first voxel out of its correlations, which can decide the wrong label, and divides by 0 where an image is constant, so that its label wins";
    ANTS_210 = "ANTS-210", "ImageMath", true,
        "ClusterThresholdVariate also removes the clusters of exactly the smallest size asked for";
    ANTS_211 = "ANTS-211", "ImageMath", true,
        "EnumerateLabelInterfaces puts 'face' before the whole path of its output, so it aborts for an output in another folder";
    ANTS_212 = "ANTS-212", "ImageMath", true,
        "Check3TissueLabeling writes one posterior in the place of another when all three labels change, and does not rename the labels when the first one stays";
    ANTS_213 = "ANTS-213", "ImageMath", true,
        "ROIStatistics reads the values at positions in single precision: each takes about a millionth of its neighbours', so voxels of value 0 are counted among the region's voxels with a value";
    ANTS_214 = "ANTS-214", "MultiplyImages", true,
        "MultiplyImages with a vector or tensor image and a scalar one: of four components the last is multiplied by ITK's default alpha, and of six or seven all are multiplied by 0 (the image's name taken for a number)";
    ANTS_215 = "ANTS-215", "ImageMath", true,
        "oldPropagateLabelsThroughMask labels the voxels its topology check refuses all the same (their negative arrival time comes before every other)";
    ANTS_216 = "ANTS-216", "ImageMath", true,
        "ImageMath's operations on vectors take the values of any image for a colour's: a scalar image gives its value to 2 or 3 components but a default alpha to the last of 4, two values are multiplied, further ones cut, without a word";
    ANTS_217 = "ANTS-217", "ImageMath", true,
        "vmresample writes vectors of zeros: its branch looks for another operation's name (mresample)";
    ANTS_218 = "ANTS-218", "ImageMath", true,
        "ReplicateDisplacement never sets the vectors' component along the new axis: memory";
    ANTS_219 = "ANTS-219", "ImageMath", true,
        "ReflectionMatrix with an axis the image does not have writes the identity, without a word";
    ANTS_220 = "ANTS-220", "ImageMath", true,
        "TensorRadialDiffusion, TensorAxialDiffusion, TensorEigenvalue, TensorColor, TensorToVector and TensorToVectorComponent take a tensor whose elements off the diagonal are 0 (one along the image's axes), or whose norm is below 1e-9, for background and give 0; TensorFA one whose trace is below 1.2e-8";
    ANTS_221 = "ANTS-221", "ImageMath", true,
        "TensorToPhysicalSpace and TensorToLocalSpace turn the columns of the matrix whose rows are the eigenvectors: the tensors come out in the wrong directions (unchanged in an image in RAS+)";
    ANTS_222 = "ANTS-222", "ImageMath", true,
        "ValidTensor writes zeros: the matrix of the eigenvalues is never filled";
    ANTS_223 = "ANTS-223", "ImageMath", true,
        "SmoothTensorImage smooths along the first axis only";
    ANTS_224 = "ANTS-224", "ImageMath", true,
        "TensorEigenvalue with a rank above 2 gives the mean of the eigenvalues, and with -1 the radial diffusivity; TensorToVector and TensorToVectorComponent read memory";
    ANTS_225 = "ANTS-225", "ImageMath", true,
        "KinematicTensor differentiates along the image's axes instead of the physical ones, halves the gradient at the image's border, takes the gradient's transpose for the gradient (Lagrangian and Eulerian strain, left Cauchy-Green), and computes the right stretch for the left";
    ANTS_226 = "ANTS-226", "ImageMath", true,
        "ITKTensorToFSL never sets the fourth coordinate of the output's origin (the header's time offset): memory";
    ANTS_227 = "ANTS-227", "ImageMath", true,
        "Canny takes its sigma for a variance: a sigma of 2 smooths with one of 1.4";
    ANTS_228 = "ANTS-228", "ImageMath", true,
        "PoissonDiffusion compares the change of the mean with its threshold without its absolute value: it stops at the first iteration that lowers the mean";
    ANTS_229 = "ANTS-229", "ImageMath", true,
        "Demons returns before it computes anything: nothing is printed, exit 0";
    ANTS_230 = "ANTS-230", "ImageMath", true,
        "PH (print header) prints nothing: its output lines are commented out";
    ANTS_231 = "ANTS-231", "ImageMath", true,
        "ConvertImageSetToEigenvectors crashes for every input: the lines that size its matrix are commented out";
    ANTS_232 = "ANTS-232", "ImageMath", true,
        "NeighborhoodCorrelation with a radius of 0 prints a number made of rounding errors (-3.5, 379): a window of one voxel has no correlation";
    ANTS_233 = "ANTS-233", "ImageMath", true,
        "ConvertLandmarkFile's VTK files begin with '#vtk DataFile' for '# vtk DataFile', so no VTK program reads them; points of four coordinates are written with two of them, all on one line";
    ANTS_234 = "ANTS-234", "ImageMath", true,
        "MatchBlobs writes its two tables into the working folder under fixed names (temp_corrmat.csv, temp_distmat2.csv): two runs at once overwrite each other's";
    ANTS_235 = "ANTS-235", "ImageMath", true,
        "NeighborhoodCorrelation, NormalizedCorrelation and Mattes end the program when the second image has fewer than 4 voxels along an axis, for a gradient their value does not use";
    ANTS_236 = "ANTS-236", "ImageMath", true,
        "ClusterThresholdVariate removes no cluster at all when the mask's first voxel is below 0";
    ANTS_237 = "ANTS-237", "ImageMath", true,
        "ThreeTissueConfounds and CompCorrAuto write outside their histogram and die when a voxel's variance over time is beyond single precision";
    ANTS_238 = "ANTS-238", "ImageMath", true,
        "CorrelationUpdate writes zeros, and ends well, without having read its second image, where the first is too thin for its neighbourhoods";
    ITK_118 = "ITK-118", "ImageMath", true,
        "ITK's projection filters move the origin along the projected axis by half a voxel times the axis' number minus one (billions of mm for the first axis, an unsigned integer that wraps) instead of to the middle of the projected range";
    ITK_119 = "ITK-119", "ImageMath", true,
        "ITK's tile filter writes the identity direction instead of its first input's (ImageMath stack2)";
    ITK_120 = "ITK-120", "antsApplyTransforms", true,
        "ITK's composite transform turns a diffusion tensor by its transforms' rotations in the opposite order of the mapping: wrong directions wherever the rotations do not commute";
    ITK_121 = "ITK-121", "ITK", true,
        "ITK applies the scale of a NIfTI file (scl_slope, scl_inter) with several components per voxel to the first part of its values only";
    ITK_122 = "ITK-122", "ITK", true,
        "the inverse ITK makes of a ScaleTransform has the inverse scales but the identity matrix: right for points, wrong for everything that uses its matrix (a collapsed affine, tensors, vectors in a chain)";
    ITK_123 = "ITK-123", "ITK", true,
        "ITK cannot read a Rigid3DTransform file, which it writes: the class is missing from its list of transforms";
    ITK_124 = "ITK-124", "ITK", true,
        "an image of several values per voxel (vectors, tensors) read where a scalar image is expected gives, without a word, one gray value of the first three or four of them";
    ITK_125 = "ITK-125", "ITK", true,
        "an AzimuthElevationToCartesianTransform read from a file maps through a default spherical grid: its geometry is not among the parameters a file holds";
    ITK_126 = "ITK-126", "ITK", true,
        "a MetaImage whose voxels are stored as text with several channels gets one value per voxel only, the rest of its memory unwritten; with BinaryDataByteOrderMSB = True the bytes of the values read from the text are swapped; and a program of another dimension than the file's crashes on such a file";
    ITK_127 = "ITK-127", "ITK", true,
        "a VTK file whose SCALARS line stands without a LOOKUP_TABLE line, which the format allows, is refused when its binary data hold no end of a line";
    ITK_128 = "ITK-128", "ITK", true,
        "the 32-bit integers (LWORD) of a Stimulate file are read as 16-bit ones: other values";
    ITK_129 = "ITK-129", "ITK", true,
        "an image of an unsigned type is written to a Stimulate file, which has none, with an empty dataType: nothing can read it back";
    ITK_130 = "ITK-130", "ITK", true,
        "a Stimulate file named without a folder looks for its voxels in the root folder, so a file written in the current folder cannot be read there";
    ITK_131 = "ITK-131", "ITK", true,
        "a 4D image written as MGH or MGZ holds its first volume and then the computer's memory, under a header of one frame; a 2D one has a depth of 0 and memory instead of its voxels";
    ITK_132 = "ITK-132", "ITK", true,
        "the frames of an MGH or MGZ file (the volumes of a series) are read as channels of one 3D image: a scalar program gets one gray value of the first three or four volumes";
    ITK_133 = "ITK-133", "ITK", true,
        "a file name with another dot before .mgh (sub-01.mean.mgh) is not written: ITK finds no writer for it and the program aborts";
    ITK_134 = "ITK-134", "ITK", true,
        "images of 32-bit integers can be neither written to nor read from GIPL files, which have the types: the program aborts after the header";
    ITK_135 = "ITK-135", "ITK", true,
        "an image written to a format without a place for the direction (VTK, GIPL, MRC, Stimulate, TIFF, PNG, JPEG, BMP) loses it without a word: read back, it lies elsewhere";
    ITK_136 = "ITK-136", "ITK", true,
        "a VTK, GIPL, MRC or MGH file that ends before its last voxel is read without a word: the missing voxels are whatever the memory holds";
    ITK_137 = "ITK-137", "ITK", true,
        "a big-endian MRC file read into an image of fewer dimensions swaps bytes beyond the image: the program crashes";
    ITK_138 = "ITK-138", "ITK", true,
        "the spacing written to a JPEG file as dots per centimetre has no unit: read back, the spacing is 1";
    ITK_139 = "ITK-139", "ITK", true,
        "the palette of a BMP file with the old header of 12 bytes is read with four bytes an entry instead of three: other colours";
    ITK_140 = "ITK-140", "ITK", true,
        "a TIFF file of 32-bit integers is never read: the image holds what was in the memory";
    ITK_141 = "ITK-141", "ITK", true,
        "in a TIFF file with thumbnails or masks among its pages, each page after one is placed a page too far, the last ones outside the image: memory is overwritten";
    ITK_142 = "ITK-142", "ITK", true,
        "a gray TIFF image with an alpha channel gives the first half of each row, gray and alpha values in turn";
    ITK_143 = "ITK-143", "ITK", true,
        "a 2D image written as LSM lacks the block of its format, and with it the spacing: it is read back as a TIFF file with spacing 1";
    ITK_144 = "ITK-144", "ITK", true,
        "16-bit voxels are written to a BioRad file with their bytes swapped: read back, by ITK too, they are other numbers";
    ITK_145 = "ITK-145", "ITK", true,
        "the voxel sizes in the notes of a BioRad stack are looked for inside the voxels, and dropped when the note of another variable follows them";
    ITK_146 = "ITK-146", "ITK", true,
        "a volume written as a PNG file, or a series as an LSM file, keeps its first slice only, and nothing says so";
    ITK_147 = "ITK-147", "ITK", true,
        "JPEG 2000 files laid out otherwise than ITK's own are misread or refused: one whose image does not start at the first point of its grid, or has fewer samples than points, is read as large as the grid (the other pixels are whatever the memory holds); one with tiles in several parts crashes the program; one with a precinct without code-blocks, or its packet headers in the main header, is refused; and writing a picture of one row or column crashes the program";
    ITK_148 = "ITK-148", "ITK", true,
        "a DICOM file that ends within its pixels, or holds fewer than its size needs, is read without a word: the missing voxels are 0 or what the memory holds";
    ITK_149 = "ITK-149", "ITK", true,
        "a DICOM file of signed values whose intercept makes all of them positive is refused: 'Pixel type larger than output type'";
    ITK_150 = "ITK-150", "ITK", true,
        "a DICOM file whose darkest value is highest (MONOCHROME1), in 12 or 32 bits, gives what was in the memory";
    ITK_151 = "ITK-151", "ITK", true,
        "signed values of a DICOM file that take 12 bits lose their sign: 4096 is added to the negative ones";
    ITK_152 = "ITK-152", "ITK", true,
        "in a DICOM image of single bits whose voxels do not fill whole bytes, the last ones are what the memory holds";
    ITK_153 = "ITK-153", "ITK", true,
        "a DICOM file whose 32-bit pixels use fewer bits, or whose 12-bit pixels end with a byte that makes their number even, is refused: 'Failed to get the buffer!'";
    ITK_154 = "ITK-154", "ITK", true,
        "the colours of a DICOM file written as run lengths in two bytes a sample are other colours: their bytes are mixed";
    ITK_155 = "ITK-155", "ITK", true,
        "a DICOM file whose JPEG frames stand in several fragments, as the standard allows, is refused: 'Failed to change to Implicit Transfer Syntax'";
    ITK_156 = "ITK-156", "ITK", true,
        "the time points of a MINC file are read as channels of one 3D image: a scalar program gets one gray value of the first three or four volumes; a file with a single time point (or component) is refused after a read past the end of an array";
    ITK_157 = "ITK-157", "ITK", true,
        "a MINC file in the format of HDF5 1.10 or later is refused: 'Could not open file'";
    ITK_158 = "ITK-158", "ITK", true,
        "any file beside one named visu_pars, a NIfTI image too, is read as the raw voxels of Bruker's 2dseq; a Bruker image of one dimension is read without its slope and offset; and an image of Bruker's crashes the writer of MetaImage files, at an empty list among its parameters";
    ITK_159 = "ITK-159", "ITK", true,
        "signed samples of a JPEG 2000 file are read as unsigned ones, and the bytes of colours of 16 bits are mixed; an image of any other type than unsigned 8-bit or 16-bit integers, or a picture of a few pixels whose code is longer than its samples, is written as a file without a picture";
    ITK_160 = "ITK-160", "ITK", true,
        "ITK's fast marching never moves from a voxel at either end of an axis along that axis: a front does not leave the image's border (PropagateLabelsThroughMask, FastMarchingExtension)";
    ITK_161 = "ITK-161", "ITK", true,
        "ITK's fast marching without handles (topology 2) gives no component to the voxels its fronts reach, nor to the ones they start from: separate parts of a region are taken for one and never merge";
    ITK_162 = "ITK-162", "ITK", true,
        "ITK's fast marching extension never writes the values of the voxels behind the front, nor of those it does not reach: the inside of the label holds memory (FastMarchingExtension)";
    ITK_163 = "ITK-163", "ITK", true,
        "ITK's Laplacian sharpening divides 0 by 0 where the Laplacian is the same in every voxel: a constant image becomes NaN (ImageMath Sharpen)";
    ITK_164 = "ITK-164", "ITK", true,
        "a series written as DICOM becomes one volume whose frames are every n-th slice of the series, n the number of volumes, and its position along the third axis is 0";
    ITK_165 = "ITK-165", "ITK", true,
        "a volume whose axes are left-handed (every NIfTI file in LAS) is written as DICOM with the slices' positions running the other way: read back, the slices are mirrored in space";
    ITK_166 = "ITK-166", "ITK", true,
        "a DICOM file of a few pixels, whose compressed code is longer than four bytes a pixel, or of one row or column, is refused ('Could not change the Transfer Syntax for Compression') or ends the program";
    ITK_168 = "ITK-168", "ITK", true,
        "a displacement field with the NIfTI intent for one (1006) in two or four dimensions is read, and written again, with the signs of two of every three values changed, as if each vector had three components: wrong displacements";
    ITK_170 = "ITK-170", "ITK", true,
        "NaN in a four-dimensional image, or with a radius of 0, makes the grayscale dilation, erosion, opening and closing count wrong: values that are nowhere in the ball";
    ITK_171 = "ITK-171", "ITK", true,
        "a TIFF picture in tiles, in separate planes or stored turned round is read as 8-bit colours with an alpha channel, whatever its samples: 16-bit values lose their low byte, 32-bit ones are refused; and one of 1 to 4 bits, or of another colour space, gets an alpha channel of 255, by which its gray value is multiplied";
    ITK_172 = "ITK-172", "ITK", true,
        "a TIFF picture in tiles that its right edge cuts off has the pixels of those tiles from a wrong place when it is gray of 16 bits, or gray or a palette with further samples (libtiff's RGBA interface)";
    ITK_173 = "ITK-173", "ITK", true,
        "a DICOM file of several colour frames in JPEG-LS whose colours follow each other has them taken for colours side by side: scrambled frames";
    ITK_174 = "ITK-174", "ITK", true,
        "a big-endian TIFF picture one pixel wide, compressed with a predictor, is read with the bytes of its 16- or 32-bit values in the wrong order";
    ITK_175 = "ITK-175", "ITK", true,
        "a TIFF picture of 1 bit in CCITT's codes whose rows begin at 16-bit words (compression 32771) loses a word after some rows: wrong rows, or a file refused";
    ITK_176 = "ITK-176", "ITK", true,
        "a TIFF picture packed with PackBits whose runs go on from one row to the next is read with every run cut at the row's end: wrong values, or a file refused";
    ITK_177 = "ITK-177", "ITK", true,
        "a damaged tile in CCITT's codes in a TIFF picture is taken for a whole one: what follows the damage stays empty, without an error";
    ITK_167 = "ITK-167", "ITK", true,
        "a slice of 32-bit integers written as DICOM cannot be read again ('Failed to change to Implicit Transfer Syntax'), and its unsigned values are half their range off, its signed ones beyond 2^25 without their highest bits";
    FS_01 = "FS-01", "FreeSurfer", true,
        "the error messages most of FreeSurfer's library prints (its C-style errors: ErrorPrintf, ErrorExit, ErrorReturn) end with a NUL byte before their newline, on standard error and in the error log, so recon-all.log and other logs that capture them read as binary files to grep and text tools";
    FS_02 = "FS-02", "FreeSurfer", true,
        "a PROFILE environment variable beyond the 32-bit integer range, or NaN, sets the profiling level -2147483648";
    FS_03 = "FS-03", "FreeSurfer", true,
        "a failed internal assertion ends the program with a segmentation fault (exit status 139) after its message; with FREESURFER_HANG_ON_ASSERT set it first waits for ever";
    FS_04 = "FS-04", "FreeSurfer", true,
        "a program that draws random numbers before setting a seed (or after setting seed 0), with FREESURFER_SEED unset, takes its seed from the clock: no two runs agree";
    FS_05 = "FS-05", "FreeSurfer", true,
        "a FREESURFER_SEED that is not an integer, or is beyond a 64-bit integer, ends the program with an abort (exit status 134, after the C++ library's terminate message) at its first random number";
    FS_06 = "FS-06", "FreeSurfer", true,
        "the fast arctangent (fastApproxAtan2f) returns memory contents, or crashes, when an argument is NaN, both are infinite, or 100,000 times the smaller magnitude overflows a float";
    FS_07 = "FS-07", "FreeSurfer", true,
        "the --version and --all-info handling skips the argument that follows each option it removes and examines the last arguments again: a second version option can be missed, another handled twice";
    FS_08 = "FS-08", "FreeSurfer", true,
        "FSENVgetenv returns memory contents for the b-vector space when FS_DESIRED_BVEC_SPACE holds no number, and for the working directory when it cannot be read";
    FS_09 = "FS-09", "FreeSurfer", true,
        "the median (and quick_select) of an empty list returns memory contents";
    FS_10 = "FS-10", "FreeSurfer", true,
        "the unique-integer helpers (count, list and most frequent value of a list) given an empty list report one item, whose value is memory contents";
    FS_11 = "FS-11", "FreeSurfer", true,
        "the case-insensitive string comparison (stricmp) and the file-name extension helper crash or corrupt memory when given a string of more than 1,023 bytes";
    FS_12 = "FS-12", "FreeSurfer", true,
        "nint and nint2 (FreeSurfer's rounding to an integer) give -2147483648 for values beyond the 32-bit integer range and for NaN";
    FS_13 = "FS-13", "FreeSurfer", true,
        "MatrixAlloc of a negative size, or of more numbers than an int holds: for some negative sizes an empty matrix (whose stored numbers can show the matrix's own record, two memory addresses included), for the others a crash, or (with the old allocator) a message that it uses an mmap'd file and an exit";
    FS_14 = "FS-14", "FreeSurfer", true,
        "MatrixCopy of a complex matrix copies, of each row, only as many floats as the row has columns, starting one float before the row's first pair, into the same places of the copy: half the values are missing and the rest are misplaced";
    FS_15 = "FS-15", "FreeSurfer", true,
        "MatrixMultiply and MatrixMultiplyD of complex matrices add the product onto the output's earlier contents: a given output, or one that is also an input, gives a wrong product";
    FS_16 = "FS-16", "FreeSurfer", true,
        "matrix functions given an output whose type or size differs from the result's (a complex product into a real matrix) write outside the output: memory the program does not own";
    FS_17 = "FS-17", "FreeSurfer", true,
        "FreeSurfer's matrices and histograms give -2147483648 where a float or double beyond the 32-bit integer range, or NaN, becomes an integer (bin numbers, counts compared as integers, the floor of a vector)";
    FS_18 = "FS-18", "FreeSurfer", true,
        "HISTOclearCounts resets only the first count of the histogram (and, making a new histogram, copies only the first bin's value): the counts it is meant to reset keep accumulating";
    FS_19 = "FS-19", "FreeSurfer", true,
        "HISTOaddSample places a sample outside the histogram's range by the range's lower intensity: below a negative lower intensity the sample is dropped, above the range with a lower intensity beyond the bin count it is counted in the first bin; a NaN sample is counted in the first bin";
    FS_20 = "FS-20", "FreeSurfer", true,
        "HISTOaddSample gives a sample exactly at a bin's value the weight 0 in both neighbouring bins, so it is not counted at all (with a bin size of 1 and integer intensities, no sample is counted)";
    FS_21 = "FS-21", "FreeSurfer", true,
        "HISTOcopy, HISTOadd, HISTOsubtract and HISTOcumsum given an output histogram with fewer bins allocated than the result write past its arrays: memory the program does not own";
    FS_22 = "FS-22", "FreeSurfer", true,
        "FreeSurfer's histogram searches and helpers read and write outside the histogram's bins when given a start bin outside it (-1 included), when a peak window reaches past an end, and for histograms of 0 or 1 bins: memory the program does not own";
    FS_23 = "FS-23", "FreeSurfer", true,
        "HISTOmakePDF given an output histogram other than its source normalises the output's own counts instead of the source's";
    FS_24 = "FS-24", "FreeSurfer", true,
        "HISTOrobustGaussianFit of a histogram of one bin never returns";
    FS_25 = "FS-25", "FreeSurfer", true,
        "FreeSurfer's real-only matrix operations (identity, transpose, sums, differences, scalar products, squares, diagonals, constants, reshapes, traces, element sums, symmetry and zero tests, column norms, vector lengths and products) give a complex matrix the results of a real matrix of its numbers, and MatrixClear clears only part of a complex matrix: wrong values, no message";
    FS_26 = "FS-26", "FreeSurfer", true,
        "MatrixCopyRealRegion into a complex destination copies the source's imaginary parts instead of its real parts";
    FS_27 = "FS-27", "FreeSurfer", true,
        "MatrixCopyRealRegion and MatrixCopyImagRegion of a real source take each value from the next element (the last one from beyond the array: memory contents), and MatrixCopyRegion between a real and a complex matrix copies the wrong numbers";
    FS_28 = "FS-28", "FreeSurfer", true,
        "matrix functions that fill a caller's output do not check that it fits (the region copies' destination region, MatrixTranspose's and MatrixRealToComplex's output, MatrixIdentity's given matrix, MatrixDiag's and MatrixNormalizeColScale's): elements land in other rows or outside the array";
    FS_29 = "FS-29", "FreeSurfer", true,
        "PDFtodSeed's seed comes from the clock (seconds plus microseconds): a run that takes its seed from it when no seed is given never repeats";
    FS_30 = "FS-30", "FreeSurfer", true,
        "PDFgaussian returns NaN (zero divided by zero) when its two uniform draws are both exactly 0.5";
    FS_32 = "FS-32", "FreeSurfer", true,
        "GetClosestPrimeFactor and GetClosestPrimeFactorLess of 1, which has no prime factor, return memory contents (0 in practice) as the factor";
    FS_33 = "FS-33", "FreeSurfer", true,
        "MatrixInverse and MatrixDeterminant of a 0 x 0 matrix read memory that was never allocated (the inverse also writes 16 numbers past its output; the determinant returns memory contents), and MatrixInverse of a singular complex matrix crashes";
    FS_31 = "FS-31", "FreeSurfer", true,
        "FreeSurfer's vector functions do not check their vectors' lengths (VectorCrossProduct and VectorTripleProduct accept column vectors of one or two elements and never check the other vectors; VectorDot and VectorDistance take the second vector to the first's length): values are read from outside the vectors";
    FS_34 = "FS-34", "FreeSurfer", true,
        "OpenPowell and OpenPowell2 called with no initial directions crash at the end of the minimization";
    FS_35 = "FS-35", "FreeSurfer", false,
        "OpenPowell and OpenPowell2 never report too many iterations: at the iteration limit OpenPowell does not end the program, and OpenPowell2 neither prints its message nor returns 1 (kept: FreeSurfer's change keeps programs from exiting at the limit)";
    FS_36 = "FS-36", "FreeSurfer", false,
        "OpenPowell's tolerance argument has no effect: every call stops at a relative tolerance of 1e-10 on the cost (kept: the programs' results depend on it)";
    FS_37 = "FS-37", "FreeSurfer", true,
        "OpenDFPMin's L-BFGS passes never take the starting point as the best one: when no evaluation improves on it, a successful pass gives empty parameters (OpenDFPMin then crashes) and a failed one the line search's last trial point with the previous pass's end value; and the end value a pass reports is the last one evaluated, which can be a worse point's";
    FS_38 = "FS-38", "FreeSurfer", true,
        "OpenDFPMin repeats its minimization while the cost is better than the caller's starting value by more than the tolerance, never comparing with the previous pass's, so it repeats until a pass fails or crashes (FS-37)";
    FS_39 = "FS-39", "FreeSurfer", true,
        "OpenDFPMin returns FAILED_USER_REQUEST without writing the parameters, the iteration count or the final value when an L-BFGS pass reaches its evaluation limit: the progress made is lost and the caller's count is left unset";
    FS_40 = "FS-40", "FreeSurfer", true,
        "MatrixSVDEigenValues and MatrixConditionNumber of a matrix with more rows than columns read values past the singular values (memory the program does not own), so the eigenvalues and the condition number (1e8 where that memory holds 0) are arbitrary";
    FS_41 = "FS-41", "FreeSurfer", true,
        "OpenNonSymmetricEigenSystem of a non-symmetric matrix of about a thousand rows or more crashes under the default 8 MiB stack limit";
    FS_42 = "FS-42", "FreeSurfer", true,
        "OpenEigenSystem reports success with eigenvectors that are memory contents when the eigensystem does not converge (as for a matrix with NaN entries)";
    FS_43 = "FS-43", "FreeSurfer", true,
        "MatrixSVD gives V as many rows and columns as the matrix has rows where the decomposition's V has as many as its columns (with more rows than columns V's numbers land in the wrong places), and a failed decomposition (fewer rows than columns, or no convergence) leaves V unchanged (zeros for a new one), with no message";
    FS_44 = "FS-44", "FreeSurfer", true,
        "MatrixSVDInverse of a matrix with more rows than columns crashes or ends the program";
    FS_45 = "FS-45", "FreeSurfer", true,
        "MatrixPseudoInverse of a matrix with fewer rows than columns crashes for a zero matrix and for a caller's output it cannot fill (one of the other shape), and given an output of the transposed shape it fills it, frees it and returns a new matrix";
    FS_46 = "FS-46", "FreeSurfer", true,
        "MatrixSVDPseudoInverse never writes a given output (it returns a new matrix), returns a matrix of NaNs when the decomposition fails, and crashes for a zero matrix with fewer rows than columns";
    FS_47 = "FS-47", "FreeSurfer", true,
        "MatrixEigenSystem of a symmetric matrix with infinite entries, and MatrixCalculateEigenSystemHelper's symmetric case of a matrix with infinite or NaN entries in its upper triangle, never return on many such matrices (VNL's ITK-115), and on the others return the values VNL computes, though such a matrix has no eigensystem";
    FS_48 = "FS-48", "FreeSurfer", true,
        "the SVD functions (MatrixSVD, the SVD inverses and pseudo-inverses, the condition numbers) never return for some matrices with infinite or NaN entries";
    FS_49 = "FS-49", "FreeSurfer", true,
        "freadInt and freadDouble at the end of a file keep, for the bytes they could not read, bytes of the number read before them (memory contents where none was read just before; freadInt prints nothing): MatrixReadFrom of a file that ends early fills the matrix's type, sizes or elements with them, and so do an old-style transform tag's length and a binary colour table's numbers cut by the end of the file";
    FS_50 = "FS-50", "FreeSurfer", true,
        "HISTOabs of a histogram whose absolute bin values span an infinite range, or whose bin size is 0 or NaN, ends the program with 'could not allocate histogram' (the bin count it needs is beyond the int range)";
    FS_51 = "FS-51", "FreeSurfer", true,
        "HISTOrobustGaussianFit never returns for an infinite bin size, or one so small that a tenth of it rounds to 0";
    FS_52 = "FS-52", "FreeSurfer", true,
        "MRIgetVoxVal and MRIsetVoxVal do not check that a voxel index lies in the volume (but for negative columns, rows and slices when reading): a column, row, slice or frame beyond the volume reads or writes another voxel of it (a column past the end of a row is the next row's first voxel), and writing at a negative index writes an earlier voxel";
    FS_53 = "FS-53", "FreeSurfer", true,
        "MRIgetVoxVal and MRIsetVoxVal at an index beyond the volume's whole buffer read memory contents or write outside the volume (a crash or another object's corruption), and so do writes and complex-voxel accesses at a row or slice index outside the volume";
    FS_54 = "FS-54", "FreeSurfer", true,
        "MRIsetVoxVal of an MRI_LONG volume rounds the value to an int (-2147483648 beyond the int range) and also stores it as a 4-byte int into half of another voxel of the row (the voxel at half its column), corrupting that voxel";
    FS_55 = "FS-55", "FreeSurfer", true,
        "a volume of a type MRIsizeof does not size (MRI_BITMAP, MRI_DOUBLE_COMPLEX, unknown type codes) is not refused as an unsupported type: its allocation fails with 'could not allocate memory for slice 1 out of N' (or, with no voxels, succeeds with impossible sizes)";
    FS_56 = "FS-56", "FreeSurfer", true,
        "MRIcopyHeader onto a volume without a registration matrix does not copy the source's: the copy has none";
    FS_57 = "FS-57", "FreeSurfer", true,
        "CTABdeepCopy does not copy a colour table's idbase (the copy has 0) nor its entries' voxel counts (memory contents)";
    FS_58 = "FS-58", "FreeSurfer", true,
        "reading or writing a voxel of a volume made without voxels (MRIallocHeader, a header read alone) crashes, but for reads at negative indices (outside_val) and the types without a value (tensor, bitmap, double complex: -1e10 read, nothing written, as with voxels)";
    FS_59 = "FS-59", "FreeSurfer", true,
        "assigning a geometry (VOL_GEOM) that has no cached voxel-to-RAS matrices onto one that has them keeps the destination's old matrices, computed from its old geometry";
    FS_60 = "FS-60", "FreeSurfer", true,
        "MRIcopyHeader onto a volume that owns a transform, from a volume without one, frees that transform yet the destination still shows it as its own: its matrices are then freed memory (using them, or the volume's end, crashes or reads garbage)";
    FS_71 = "FS-71", "MINC volume_io", true,
        "a compressed input (.gz, .Z, .z, or a missing name whose compressed file exists) is decompressed by running gunzip -c, then bunzip2 -c, through the shell with the file name unquoted: a name with a blank or shell syntax fails, reads other files or runs commands";
    FS_72 = "FS-72", "MINC volume_io", true,
        "a thin-plate spline's Points or Displacements list that reaches the end of the .xfm file after white space without its ';' is read forever (the same pushed-back character each time), the list growing until memory runs out";
    FS_73 = "FS-73", "MINC volume_io", true,
        "a thin-plate spline's Number_Dimensions of 0 divides by zero (the program crashes) and a negative one sizes its arrays negatively";
    FS_74 = "FS-74", "MINC volume_io", true,
        "a thin-plate spline with an empty Points list frees a pointer that was never set (a crash or heap damage), and the writer writes such a list with no ';', so the file cannot be read back";
    FS_75 = "FS-75", "MINC volume_io", true,
        "a file name that starts with a $VAR (or ~) whose value is empty writes through a null pointer (expand_filename has not allocated its result yet): the program crashes";
    FS_76 = "FS-76", "nifticlib", true,
        "znzread or znzwrite on a compressed file with a member size of 0 divides by zero (nmemb - remain/size): a crash, or whatever the compiled code makes of it";
    FS_77 = "FS-77", "nifticlib", true,
        "znzread on a compressed file that ends inside a member counts that member as read (nmemb - remain/size rounds the missing members down): a caller checking the count takes a short read for a complete one";
    FS_78 = "FS-78", "zlib 1.2.11", true,
        "gzseek forward (or gzflush or gzclose after it) before the first gzwrite fills the gap with memory zlib never set instead of zeros: gz_zero clears its buffer once, before allocating it";
    FS_79 = "FS-79", "MINC volume_io", true,
        "a backslash in a file name is an escape that expand_filename drops, and only '/' separates directories: a Windows path (C:\\Users\\...) loses its separators, its directory, base name and extension are misread, and a file next to it is never found";
    FS_80 = "FS-80", "gifticlib", true,
        "a label table whose Labels carry colours for some labels only leaves holes in its colour array (or makes it shorter than the table), and a Label whose Key attribute is missing or wrong is given no key: the writer, the validity check and the display read memory never written";
    FS_81 = "FS-81", "gifticlib", true,
        "Base64 data whose character data hold characters outside the alphabet (skipped and counted, the default) take the bytes carried to the next piece from the wrong place when a group of four is cut at the piece's end: the values after it are decoded from earlier text or from memory never written";
    FS_82 = "FS-82", "gifticlib", true,
        "NIFTI_TYPE_FLOAT128 is 6 bytes per value in gifticlib's type table (a long double takes 16): its arrays are allocated, decoded and written with 6 bytes per value, and the ASCII writer reads 16 per value, past the data";
    FS_83 = "FS-83", "gifticlib", true,
        "the ASCII decoder's count of a value's pieces (COMPLEX64, COMPLEX128, RGB24) persists from one array to the next, even of another file: after an array whose last value is incomplete the next array of that type starts in the middle of a value";
    FS_84 = "FS-84", "gifticlib", true,
        "a metadata entry without a name (an MD whose Name has no text) is compared through a null pointer by gifti_get_meta_value and, at verbosity 2 and below, gifti_add_to_meta: the program crashes";
    FS_85 = "FS-85", "gifticlib", true,
        "a GIFTI element outside the element it belongs to (Data, MatrixData, a coordinate system outside a DataArray, a Name or Value outside an MD, a dimension past Dim7 when writing) is read or written through a null or out-of-range pointer: the program crashes or reads memory it never wrote";
    FS_86 = "FS-86", "gifticlib", true,
        "character data (white space included) after a CDATA section or a child element inside a GIFTI Name, Value, Label, DataSpace or TransformedSpace, or inside one of them outside its parent, is written through a null pointer: the program crashes";
    FS_88 = "FS-88", "expat", true,
        "a UTF-16 document of an odd length whose last token is cut by its odd byte (white space, a name or a ']' at the end of the prolog or the content) is converted past its end: the program crashes or never returns";
    FS_89 = "FS-89", "expat", true,
        "an error reported inside a multibyte character (a non-ASCII character in an XML declaration's pseudo-attribute) makes the line count step over the error position and read past the document: the program crashes";
    FS_87 = "FS-87", "gifticlib", true,
        "at verbosity 6 and 7 the GIFTI reader's messages about a MatrixData buffer show the Data element's buffer and length instead, including memory never written";
    GIFTI_01 = "GIFTI-01", "gifticlib", true,
        "a GIFTI file with its numbers as text (Encoding=\"ASCII\"): where a piece of the file (20 to 40 kB at a time) ends right behind the minus sign that begins a line, the number is written over the one before it, every later number of the array stands one place too early and the last one is lost, without a message (complex and RGB values cut anywhere too); larmorx reads every number into its own place by default, noted (reproduce: gifticlib's numbers)";
    FS_90 = "FS-90", "CTN", true,
        "a condition message of 1,024 bytes or more (a long file name in it) overflows the buffer it is formatted in, and a file name of 1,024 bytes or more overflows the object's copy of it: the program crashes or its memory is corrupted";
    FS_91 = "FS-91", "CTN", true,
        "an element of undefined length that is neither a sequence nor pixel data (a sequence the 2002 dictionary types otherwise, a stray item) is read with a count of -1, which fails, and the failure is taken for a complete read: the element is kept with a value never written, the remaining length grows by one and the value's bytes are read as the next elements (an item's delimiter there ends the data set early)";
    FS_92 = "FS-92", "CTN", true,
        "Bits Allocated, Pixel Representation, the file meta group's length, the transfer syntax and the Waveform Data Representation are read from their values whatever their length and representation: a shorter value, a sequence or a transfer syntax without its zero byte is read past its end, from memory never written";
    FS_93 = "FS-93", "CTN", true,
        "a group length element shorter than 4 bytes is given the group's 4-byte length, and a Waveform Data Representation longer than 16 bytes is copied into a 17-byte field: both write past their memory";
    FS_94 = "FS-94", "CTN (FreeSurfer's copy)", true,
        "FreeSurfer's copy swaps the 4-byte integers (UL, SL) of big-endian data in 2-byte pairs instead of reversing them: every such value read from a big-endian file is wrong";
    FS_95 = "FS-95", "CTN", true,
        "a UL or SL value of big-endian data whose length is not a multiple of 4 is swapped 4 bytes at a time past its end, its 32-bit count wrapping: the program crashes";
    FS_96 = "FS-96", "CTN", true,
        "FD and FL values (64- and 32-bit floating point) of big-endian data are left in the file's byte order: every such value read from a big-endian file is wrong";
    FS_97 = "FS-97", "CTN", true,
        "sequences are read by recursion, one level per nesting: a file nesting them deeply enough exhausts the stack and the program crashes";
    FS_98 = "FS-98", "CTN", true,
        "a fragment of encapsulated pixel data whose length is odd (or over the remaining count) closes the object, and the reader then writes through the closed object: the program crashes";
    FS_99 = "FS-99", "nlohmann/json", true,
        "the pretty printer's indent string (512 characters) is doubled once, with spaces, when an indent passes it (past 512 characters a tab indent becomes spaces; an indent more than twice the string's length is read past its memory), and the writer and the value's destructor recurse once per nesting level: a value nested deeply enough exhausts the stack";
    FS_281 = "FS-281", "miniz 1.15", true,
        "a deflate stream that ends early, read with no more input to come (the zlib stream API's MZ_FINISH, mz_uncompress), is padded with zero bytes, which are decoded as if they were the stream's: a truncated stream can be accepted with bytes it never held";
    FS_282 = "FS-282", "miniz 1.15", true,
        "the length symbols 286 and 287 and the distance symbols 30 and 31, which deflate does not define, are accepted: such a length copies 3 bytes and moves the output by 3 (past the end of the buffer when fewer than 3 bytes are left), such a distance copies the byte under the cursor";
    FS_283 = "FS-283", "miniz 1.15", true,
        "a Huffman code with no codes or a single code is accepted whatever its length, and a bit pattern it gives no symbol to is decoded as symbol 0 (from the lookup table without taking any bits)";
    FS_284 = "FS-284", "miniz 1.15", true,
        "in the zlib-style stream API, a match farther back than the output so far (or of distance 0 before 32 KiB were output) copies from the 32 KiB dictionary where nothing was written yet: memory never written";
    FS_100 = "FS-100", "FreeSurfer", true,
        "the gamma draw converts its shape's integer part to a 32-bit unsigned integer, which C leaves undefined outside [0, 2^32): a shape of 2^32 or more gives a value of the wrong size, NaN and +inf the value of a shape below 1, and a negative shape or -inf a draw that does not return in practice";
    FS_101 = "FS-101", "FreeSurfer", true,
        "a seed whose 24 seeded values are all 0 (2147483563, -2147483563 and other multiples of 2147483563) makes the random generator give 0 for ever (its initial carry is 0): flat draws are constant and most other draws never return";
    FS_103 = "FS-103", "FreeSurfer", true,
        "the cubic spline's check that the knots increase strictly is false for a NaN knot, so a NaN knot is accepted and the spline's values become NaN";
    FS_111 = "FS-111", "FreeSurfer", true,
        "setting the inflated surface's name (mris_register -inflated) builds the name of its curvature file in a buffer of 1,024 bytes: a name of 1,022 bytes or more ends the program with a buffer-overflow abort (signal 6)";
    FS_112 = "FS-112", "FreeSurfer", true,
        "adding a command line to a surface that already holds 1,000 prints an error and then stores the line past the end of the list, over the count of lines, which becomes a memory address";
    FS_113 = "FS-113", "FreeSurfer", true,
        "scaling a surface by a negative factor (and the scale-then-translate operation with a negative factor) leaves its bounding box upside down: the low end above the high end";
    FS_114 = "FS-114", "FreeSurfer", true,
        "centring a spherical surface that has no vertex never returns: the search for its centre keeps halving its step without end";
    FS_115 = "FS-115", "FreeSurfer", true,
        "restoring the target or layer-IV coordinates of a spherical patch sets its canonical coordinates to the temporary coordinates, not to the restored ones";
    FS_116 = "FS-116", "FreeSurfer", true,
        "reading a face's original area while it is still marked to be computed later prints NYI and crashes the program on purpose (a segmentation fault)";
    FS_117 = "FS-117", "FreeSurfer", true,
        "reallocating a surface to no faces (also a surface that already has none) fails an assertion and ends the program, and reallocating to no vertices a surface with room for none leaves it without its vertex array (or, the next time, without its other per-vertex arrays) and reports a failure";
    FS_118 = "FS-118", "FreeSurfer", true,
        "the progress bar over a surface's vertices (discrete curvatures, the faces' geometric order) ends the program with an arithmetic exception (signal 8) for a surface of fewer than 20 vertices";
    FS_119 = "FS-119", "FreeSurfer", true,
        "column printing of a status text of 16,378 bytes or more (mris_curvature_stats' and mris_calc's messages, which show file and surface names) ends the program with a buffer-overflow abort (signal 6) before anything is printed";
    FS_120 = "FS-120", "FreeSurfer", false,
        "after the default computation of a surface's metric properties (at every surface read and every deformation step) the faces' angles are not updated: they keep the values they had before (0 for a new surface), while the older and the faster computations update them (kept until its effect on mris_register's results is measured: mris_sphere's default results never read the angles; the correction is on request)";
    FS_121 = "FS-121", "FreeSurfer", true,
        "the default computation of a surface's metric properties gives a vertex whose normal cannot be computed (its faces' normals sum to no length even after five small random moves, as with NaN or infinite coordinates) a normal of memory contents, and for a plane adds memory contents to the area of every vertex next to a ripped face";
    FS_122 = "FS-122", "FreeSurfer", true,
        "computing the metric properties of a surface with a NaN white or pial coordinate, a NaN white normal or a NaN radius prints, every time, up to 11 lines such as 'no:<vertex>  v->whitex  nan != nan  during count_MRIScomputeMetricProperties_calls:<n>' (and once 'b <file>:335  needed'), as if the value had changed";
    FS_123 = "FS-123", "FreeSurfer", true,
        "the faster computation of the metric properties (FS_FASTER_MP set) adds memory contents to the areas and normals of the vertices next to a ripped face, and takes the bounding box of a surface with no vertex from memory it does not own";
    FS_124 = "FS-124", "FreeSurfer", false,
        "the faster computation of the metric properties (FS_FASTER_MP set) gives a vertex whose normal cannot be computed in five rounds an area of -1 (and an original area of 1 when it had none) and a normal of no length";
    FS_125 = "FS-125", "FreeSurfer", true,
        "the faster computation of the metric properties (FS_FASTER_MP set) with several threads sums the faces' areas in an order that depends on the threads' timing, so the total area can change from run to run in its last bits";
    FS_126 = "FS-126", "FreeSurfer", true,
        "the surface library's distance, area-error, triangle-property, curvature, float and area files take their names in 1,024-byte buffers: a name of 1,024 bytes or more (1,020 or more for the GIFTI alternatives of FS_GII) ends the program with a buffer-overflow abort (signal 6), or is cut to 1,023 bytes after the message '<function>: Truncation on line <n>', so another file is written or read";
    FS_127 = "FS-127", "FreeSurfer", true,
        "MRISreadTriangleProperties reads the vertex and face counts at the start of a triangle-property file as floats where MRISwriteTriangleProperties writes them as integers, so it refuses every file the writer wrote (but one of a surface without vertices) with 'incompatible vertex number in file <file>'";
    FS_128 = "FS-128", "FreeSurfer", true,
        "MRISwriteTriangleProperties writes, for every face, the three angles of the place after the surface's last face (a spare place's, or memory past the faces) instead of each face's own angles";
    FS_129 = "FS-129", "FreeSurfer", true,
        "MRISreadTriangleProperties and MRISwriteTriangleProperties with a surface name whose last dot is its first or second character take the two letters of the hemisphere from memory before the name";
    FS_130 = "FS-130", "FreeSurfer", true,
        "MRISwriteAngleError divides a vertex's running sum of angle differences by three times its face count after every face, so a vertex of more than one face gets less than the mean difference of its angles";
    FS_131 = "FS-131", "FreeSurfer", true,
        "MRISwriteAngleError writes an angle error that is NaN or beyond the 32-bit integer range (in hundredths of a degree) as -32767, as if it were the most negative error";
    FS_132 = "FS-132", "FreeSurfer", true,
        "MRISmaxMarked starts from vertex 0's mark even when vertex 0 is ripped, and reads it for a surface without vertices (a value from memory)";
    FS_133 = "FS-133", "FreeSurfer", true,
        "MRISreadTriangleProperties reads as many faces as a triangle-property file says, even more than the surface has: they go into its spare face places or past its arrays (memory corruption or a crash)";
    FS_134 = "FS-134", "FreeSurfer", true,
        "MRISreadTriangleProperties and MRISwriteTriangleProperties with a surface name of 1,024 bytes or more write its folder's name past a 1,024-byte buffer (the program can end with '*** stack smashing detected ***' or go on with corrupted names)";
    FS_136 = "FS-136", "FreeSurfer", true,
        "mrisReadAsciiCurvatureFile, when it cannot open its file, prints 25 bytes of binary data in place of its own name in the message '<name> could not open file <file>.'";
    FS_137 = "FS-137", "FreeSurfer", true,
        "mrisReadAsciiCurvatureFile with a file of fewer curvature lines than the surface has unripped vertices stops at the file's end and reports success, the remaining vertices keeping the curvatures they had";
    FS_138 = "FS-138", "FreeSurfer", true,
        "MRISreadNewCurvatureIntoArray and MRISreadNewCurvatureVector, when they cannot open their file, end the program with a segmentation fault (signal 11) instead of the message 'MRISreadNewCurvatureIntoArray(<file>): fopen failed'";
    FS_139 = "FS-139", "FreeSurfer", true,
        "MRISreadDecimation with a file that ends, or whose numbers stop, before every vertex has its value takes the missing values as decimated (a binary file) or as the last number read (a text file) and reports success";
    FS_140 = "FS-140", "FreeSurfer", true,
        "MRISreadDecimation with a text file whose vertex count cannot be read compares memory contents with the surface's vertex count";
    FS_141 = "FS-141", "FreeSurfer", true,
        "MRISwriteGeo and MRISwriteICO write an unripped face that has a ripped vertex: MRISwriteGeo writes a vertex number from memory contents for it (and, for a surface of more than 300,000 vertices, writes past a 300,000-entry buffer), MRISwriteICO a number that names another vertex or none";
    FS_142 = "FS-142", "FreeSurfer", true,
        "MRISwriteICO numbers the vertices it writes without the ripped ones but writes each face's vertices by their numbers on the surface plus one, so once a vertex is ripped the faces after it name the wrong vertices";
    FS_143 = "FS-143", "FreeSurfer", true,
        "MRISreadVTK with a vertex whose three coordinates cannot be read gives it the coordinates read before (those of the vertex before it) and goes on, reporting success when the rest of the file can be read";
    FS_144 = "FS-144", "FreeSurfer", true,
        "MRISreadVTK with a first vertex whose coordinates cannot be read gives it coordinates from memory contents";
    FS_145 = "FS-145", "FreeSurfer", true,
        "MRISreadVTK with a file that ends after its POINT_DATA line or before all the lines its FIELD line announces ends the program with a segmentation fault (signal 11)";
    FS_146 = "FS-146", "FreeSurfer", true,
        "MRISreadVTK with a file that ends before a field's values takes the missing values as 0 and reports success";
    FS_147 = "FS-147", "FreeSurfer", true,
        "MRISreadVTK and the ASCII, movie.byu and GIFTI surface readers count a vertex's faces in one byte: a vertex of more than 255 faces gets its count modulo 256";
    FS_148 = "FS-148", "FreeSurfer", true,
        "MRISbuildFileName_read with a name whose first dot is its first character, or its second after an h, and the curvature reader's file-name choice with a name whose first dot is its first or second character, read one or two bytes before the name to decide whether it names a hemisphere";
    FS_149 = "FS-149", "FreeSurfer", true,
        "MRISbuildFileName_read (a name with a slash, or without a hemisphere when FS_POSIX is unset) and __MRISapplyFSGIIwrite (FS_GII set to .gii) write a file name of 1,024 bytes or more past their caller's 1,024-byte buffer";
    FS_150 = "FS-150", "FreeSurfer", true,
        "the ASCII and movie.byu surface readers (and the movie.byu positions reader) given a file with no line that is not blank or a comment end the program with a segmentation fault (signal 11)";
    FS_151 = "FS-151", "FreeSurfer", true,
        "the ASCII surface reader given a first line whose two counts cannot be read, the ASCII and movie.byu surface and position readers given a first vertex whose numbers cannot be read, and the text STL reader given a first vertex or facet line whose numbers cannot be read, take the missing values from memory contents";
    FS_152 = "FS-152", "FreeSurfer", true,
        "the ASCII and movie.byu surface and position readers and the text STL reader given a vertex, face or facet whose numbers cannot be read (the file ends early, or holds something else there) give it the values read before it (the previous vertex's coordinates, the last rip flag read, an ASCII face's vertex 0; in an STL file the numbers of the line before, vertex or facet) and report success";
    FS_153 = "FS-153", "FreeSurfer", true,
        "the movie.byu surface and position readers given a first line with a face count of 0 end the program with an arithmetic exception (signal 8)";
    FS_154 = "FS-154", "FreeSurfer", true,
        "the movie.byu surface reader given a face whose vertex number is not one of the surface's (below 1 or above the vertex count, a number it cannot read, or a last vertex not written negative) changes memory outside the surface's vertex arrays (a crash or corrupted memory later)";
    FS_155 = "FS-155", "FreeSurfer", true,
        "the movie.byu positions reader takes coordinates from a file of another surface (other vertex and face counts) without a message: the first vertices of a larger surface, or of a smaller one the last coordinates repeated";
    FS_156 = "FS-156", "FreeSurfer", true,
        "the vertex-positions reader of a binary triangle file given a negative vertex count returns a surface of that count with no vertices, as if it had read it";
    FS_157 = "FS-157", "FreeSurfer", true,
        "the STL reader given a vertex of more than 255 faces writes its face lists past their allocation (memory corruption or a crash)";
    FS_158 = "FS-158", "FreeSurfer", true,
        "the STL reader given a vertex with a NaN or infinite coordinate (one or three of them) reads memory it does not own to find it: a crash, or a wrong vertex";
    FS_159 = "FS-159", "FreeSurfer", true,
        "the STL reader given a facet of fewer than three vertices ends the program with a segmentation fault (signal 11)";
    FS_160 = "FS-160", "FreeSurfer", true,
        "the STL reader takes a file for binary when its triangle count times 50, wrapped around 2^32, plus 84 is its size, and then reads the triangles past the file's end from memory contents";
    FS_161 = "FS-161", "FreeSurfer", true,
        "MRIcopy of a tensor or complex volume into one of the same type copies only the first width bytes of each row (a quarter or an eighth of its voxels' bytes), leaving the rest of the destination as it was";
    FS_162 = "FS-162", "FreeSurfer", true,
        "MRIcopy from float to short, unsigned short or unsigned char, and from short to unsigned char, wraps values outside the destination type's range around (40000 becomes -25536 in short, -5 becomes 251 in unsigned char) where the rest of FreeSurfer clips them";
    FS_163 = "FS-163", "FreeSurfer", true,
        "MRIcopy into a given volume of another extent or frame count puts the source's rows in other places, or writes past the destination (a crash or another object's corruption)";
    FS_164 = "FS-164", "FreeSurfer", true,
        "MRItkReg2Native of a registration matrix that cannot be inverted (singular) returns the uninverted native product, or a matrix of infinities, with no message";
    FS_165 = "FS-165", "FreeSurfer", true,
        "MRIfixTkReg of a registration matrix with four columns and another number of rows crashes";
    FS_166 = "FS-166", "FreeSurfer", true,
        "MRIcopy of a tensor volume copies every row from the source's first voxel onto the destination's first voxel: only the destination's first row changes, and it becomes the source's first row";
    FS_261 = "FS-261", "FreeSurfer", true,
        "the byte-order swap of a buffer of n items of 2, 4 or 8 bytes (ByteSwapBuf) reverses only the first n/2, n/4 or n/8 items (rounded up) and leaves the rest as they were";
    FS_263 = "FS-263", "FreeSurfer", true,
        "with exceptions switched on, a fatal error with a nonzero code aborts the program (exit status 134, after the C++ library's terminate message) instead of passing the code to the program's handler";
    FS_264 = "FS-264", "FreeSurfer", true,
        "the 4 x 4 matrix helpers (MRImatrixOfDirectionCosines, MRImatrixOfVoxelSizes, MRImatrixOfTranslations, a geometry's toMatrix and RASFromSurfaceRAS_ given a matrix to fill; MRIsetVox2RASFromMatrix given its matrix) given a matrix with fewer than 4 rows or columns write or read past its elements: a crash, memory contents, or other elements of the matrix changed";
    FS_265 = "FS-265", "FreeSurfer", true,
        "MRIvalRangeRegion given no region crashes, where MRIextractRegion takes a missing region as the whole volume";
    FS_266 = "FS-266", "FreeSurfer", true,
        "raising each frame of a volume to its power (mri_framepower) given fewer powers than the volume has frames reads past the powers given: the later frames are raised to whatever memory holds there";
    FS_267 = "FS-267", "FreeSurfer", true,
        "mapping a segmentation onto another grid with a tissue-type vote (MRIaseg2vol with a colour table) whose tissue-type table has no places takes, as the vote's tissue type, the one an earlier vote of the same program chose (0 in its first): a later call's labels depend on the earlier calls";
    FS_268 = "FS-268", "FreeSurfer", true,
        "cropping around an RAS point (MRIcropAroundRAS) gives the fields of view, which it documents in RAS order (left-right, front-back, up-down), to the voxel axes the other way round: for an orientation that moves all three axes (SRA, ASR, PIL, ASL and the like) each axis gets another axis's field of view";
    FS_269 = "FS-269", "FreeSurfer", true,
        "the bounding box of a mask (REGIONgetBoundingBox, REGIONgetBoundingBoxM) is one voxel smaller on each axis than the voxels it should bound: without a pad after the mask (or a negative one) it leaves out the mask's last voxels on that axis, corrected by default for REGIONgetBoundingBox (mri_binarize --bb, mri_mask -BBEQ); with a pad of 1 or more only the far side's last padding voxel, outside the mask, is missing, kept in both modes; REGIONgetBoundingBoxM (mri_mask -bb, -crop, -crop-crs, -BBM) keeps the original's box in both modes for every pad (pipelines rely on it: recon-all's SynthMorph crop and its venous-sinus network's crop, which the corrected box moves by a voxel)";
    FS_270 = "FS-270", "FreeSurfer", true,
        "mapping a segmentation onto another grid with upsampling (MRIaseg2volMU with an upsampling factor) when the segmentation is at neither end of the registration crashes the program after the concatenation's refusal";
    FS_271 = "FS-271", "FreeSurfer", true,
        "mri_ca_register given an option with fewer arguments than it takes reads past the arguments: a crash for a number or a file it reads at once, (null) for a name it only keeps; larmorx ends with 'mri_ca_register: option <argument> needs more arguments' (status 1) by default; reproduce keeps FreeSurfer's (null) and what follows for a kept name, and the message where FreeSurfer crashes (the replica: FreeSurfer's crash, status 139)";
    FS_272 = "FS-272", "FreeSurfer", false,
        "mri_ca_register's Jacobian barrier gives nothing for a first parallelepiped inverted beyond -10 times its original volume but 200 for the second: kept in both modes until measured";
    FS_273 = "FS-273", "FreeSurfer", true,
        "mri_ca_register given more than 100 -ri files writes the 101st name past its table and the count's check then does not fire; larmorx ends with 'too many intensity files specified (max 100)' (status 253) in both modes";
    FS_274 = "FS-274", "FreeSurfer", false,
        "mri_ca_register's renormalisation places each bin of its MR histogram one bin above the values it counts, so its windows keep one value lower than they name and the peak printed is one above: kept in both modes until measured";
    FS_275 = "FS-275", "FreeSurfer", false,
        "mri_ca_register's label term takes the right white matter's class for every white-matter-like node label other than 2, left ones included, so those left nodes are skipped: kept in both modes until measured";
    FS_276 = "FS-276", "FreeSurfer", false,
        "mri_ca_register's label term gives a label whose prior weights sum to 0 undefined (NaN) means and covariances in its regional classifier: such a class never wins, or wins every comparison when it is the first; kept in both modes until measured";
    FS_277 = "FS-277", "FreeSurfer", false,
        "mri_ca_register's label term sets a label node's displacement to the weight times its distance with no limit, discarding the +-1 limit of its earlier step: kept in both modes until measured";
    FS_278 = "FS-278", "FreeSurfer", false,
        "mri_ca_register's label term's anterior/posterior check leaves a removed node the displacement its earlier steps added, and its exemption of manual points reads a flag that is never set: kept in both modes until measured";
    FS_279 = "FS-279", "FreeSurfer", true,
        "mri_ca_register's renormalisation (and mri_ca_label's) builds every input frame's atlas histogram from the classes' first-frame means, so a second frame is fitted against the first frame's intensities; corrected: each frame's own means (reproduce: the first frame's); for an image of bytes the frames after the first never reach a fit in either mode (only the first frame survives the structures' erosion)";
    FS_280 = "FS-280", "FreeSurfer", true,
        "mri_ca_register -VF with a file that cannot be made writes the vector field through no stream, a crash after the last registration, before the morph is written; larmorx ends there with 'could not open vector field file <file> for writing' (status 255) in both modes";
    FS_1483 = "FS-1483", "FreeSurfer", true,
        "mri_ca_register -ri: a line whose label, scale and offset do not all read keeps the previous line's values for the fields not read (on a file's first line, values never set: memory contents), and a label outside 0 to 5,307 is written outside the tables; corrected: a clear error, status 1 (reproduce keeps the previous line's values on a later line)";
    FS_1484 = "FS-1484", "FreeSurfer", false,
        "mri_ca_register -scale_smoothness 0 divides the distance weight by 16 after each pass but the last while the smoothness and elastic weights are divided by 4, and does not restore the distance weight at the registration's end, so each later registration starts from the reduced weight (only with -DIST): kept in both modes until measured";
    FS_1486 = "FS-1486", "FreeSurfer", true,
        "mri_ca_register never blurs a 16-bit unsigned input: its Gaussian convolution into the input's type refuses the type in each of its three passes ('MRIconvolve1d: unsupported dst pixel format 10' on standard error, three lines per blur) and leaves the input as it was, so the registrations' blurs give the unblurred input and -B does nothing; corrected: blurred as the other integer inputs are, each pass rounded to the nearest integer (reproduce: FreeSurfer's lines and the unblurred input)";
    FS_331 = "FS-331", "FreeSurfer", true,
        "RASFromSurfaceRAS_ (and VGtkreg2RAS) given a matrix larger than 4 x 4 to fill computes the tkregister matrix's inverse into it as if it were 4 x 4 and the product into it again: a 4 x N matrix (N > 4) gets the numbers laid out across its rows, the program ends when one of the matrix's first 4 x 4 numbers left unwritten is not finite, and one of more than 4 rows gives nothing after a size-mismatch error";
    FS_332 = "FS-332", "FreeSurfer", true,
        "MRIclone given the source itself as its destination frees the source's colour table before copying it: the volume loses its colour table after an error that no table could be copied";
    FS_333 = "FS-333", "FreeSurfer", true,
        "mri_em_register -example gives a label that has 1 to 10 voxels in the example segmentation the sum of the example's intensities there as its intensity in the atlas (8 voxels of about 32 make 254), where the program means to leave such a label out (more voxels: their mean or their most frequent value); larmorx leaves the atlas's own intensity by default (reproduce: the sum), noted";
    FS_334 = "FS-334", "FreeSurfer", true,
        "the T2 mask (mri_em_register's, mri_ca_register's and mri_ca_normalize's -t2mask and -amask) with a T2 volume that is not of bytes reads its working mask's neighbours as bytes, one per voxel: in a volume of 32-bit reals half of each voxel's bytes are 0 whatever it holds, so nearly every bright voxel far from the brain counts as beside an erased one and is erased in the first of the five passes; larmorx tests the neighbours themselves by default (reproduce: the bytes), noted";
    FS_335 = "FS-335", "FreeSurfer", true,
        "mri_em_register crashes when the samples' spacing falls below the distance of the atlas's own points (2 mm in FreeSurfer's atlases): -spacing 1, or the fourth pass of -scales 4 from the default 8 mm; larmorx samples every point of the atlas there by default (reproduce: status 139), noted";
    FS_336 = "FS-336", "FreeSurfer", true,
        "mri_em_register -baby and -exvivo with an atlas of several inputs write past the array that holds a tissue class's modes: '*** stack smashing detected ***: terminated', status 134; larmorx takes the mode over all the inputs' means by default (reproduce: the message and the status), noted";
    FS_337 = "FS-337", "FreeSurfer", true,
        "mri_em_register -d and -r with several inputs move the first and leave the others empty (0 everywhere), and the registration goes on with them; larmorx moves every input by default (reproduce: the first alone), noted";
    FS_338 = "FS-338", "FreeSurfer", true,
        "an opening in place (MRIopen, MRIopenN: the white matter mask of mri_ca_normalize -seg and -aseg, the T2 mask's dark voxels) dilates into the mask it began with, and a dilation writes only the box of its source: what the mask held outside the eroded voxels' box stays (a mask that the erosions empty is not opened at all, but dilated); corrected: the opening";
    FS_339 = "FS-339", "FreeSurfer", true,
        "mri_ca_label given a file that is no atlas in the atlas's place (another volume, a text) takes its first numbers for an atlas of an old layout without prior points, and crashes in its own first steps; larmorx says that the file holds no prior points and ends with FreeSurfer's message for an atlas it cannot read, noted; reproduce: the crash's status, 139 (what FreeSurfer prints before it depends on the file's bytes)";
    FS_340 = "FS-340", "FreeSurfer", true,
        "mris_ca_label -aseg with a surface that reaches outside the segmentation's volume: the vertices outside it take their structure from memory the volume does not own (two runs of one call label some of them differently); larmorx takes them as part of no structure, in both modes, noted";
    FS_341 = "FS-341", "FreeSurfer", true,
        "renormalising an atlas of several inputs by structure alignment (mri_ca_label -align) with images of bytes: the structures of the second input and of the later ones are eroded away whole (the erosion of a volume of bytes writes its first frame alone), so none of their labels is ever fitted to the image";
    FS_342 = "FS-342", "FreeSurfer", true,
        "an atlas of several images with their derivatives (its flags 2, 4 and 8) crashes mri_ca_label where the derivatives are made (one image's derivatives are)";
    FS_343 = "FS-343", "FreeSurfer", true,
        "mri_ca_register -GSMOOTH with -INSERT: where the inserted label is new to a point of the smoothed atlas FreeSurfer writes past the point's classes and aborts ('corrupted size vs. prev_size in fastbins', 'free(): invalid size'; status 134); larmorx inserts it by default (reproduce: the status), noted";
    FS_167 = "FS-167", "FreeSurfer", true,
        "the binary readers of one number (fread1, fread2, freadLong, freadFloat, and znzread1, znzreadShort, znzreadInt, znzreadLong, znzreadFloat, znzreadDouble) at the end of a file return a number whose missing bytes are memory contents; freadLong, znzreadInt, znzreadFloat, znzreadLong and znzreadDouble keep there, within one reading function, bytes of the numbers read just before them, as freadInt does (FS-49): a tag's length cut by the end of a C stream or of a compressed or plain volume file, a binary colour table's numbers in such a file, and the numbers of the tags after a volume's data";
    FS_168 = "FS-168", "FreeSurfer", true,
        "fio_dirname of a name of one character (a, or a/ with trailing slashes) can return / instead of ., depending on what the memory allocator left in memory it had just been given back";
    FS_169 = "FS-169", "FreeSurfer", true,
        "fio_DirIsWritable of a directory name of 1,982 bytes or more (1,983 when it names a file) overflows a 2,000-byte buffer: the program aborts with *** buffer overflow detected ***";
    FS_170 = "FS-170", "FreeSurfer", true,
        "TSV::read of an empty file takes its column names from memory contents";
    FS_171 = "FS-171", "FreeSurfer", true,
        "TSV::read of a file whose first line is empty reads, and can change, a byte of memory outside the line it read";
    FS_172 = "FS-172", "FreeSurfer", true,
        "TSV::read of a table with an entry that is not a number stores the previous number (memory contents for the first) in its place and, unless the characters it passes over lead to a number, never returns: it reads empty rows until memory runs out";
    FS_173 = "FS-173", "FreeSurfer", true,
        "TSV::print and TSV::write with a format that does not print exactly one double (a conversion of another type, or more than one) print register or memory contents or crash, and with a format of more than 998 bytes the program aborts with *** buffer overflow detected ***";
    FS_174 = "FS-174", "FreeSurfer", true,
        "an allocation that fails in lcalloc ends the program with exit status 0, as if it had succeeded, after printing Cannot calloc()";
    FS_176 = "FS-176", "FreeSurfer", true,
        "the byte-order swap of a 64-bit integer (swapLong64) and the readers and writers of a 64-bit integer (freadLong, fwriteLong, znzreadLong, znzwriteLong) round it to a double's 53 significant bits: a number swapped or read comes back rounded (-2^63 where the rounding reaches 2^63), and a number written is stored with the low bits of its first bytes changed, whenever its byte-reversed form needs more than 53 bits (most negative numbers, and numbers whose last bytes are not zero)";
    FS_175 = "FS-175", "FreeSurfer", true,
        "byteswapbufshort, byteswapbuffloat and byteswapbufdouble given a byte count that is not a multiple of the number's size reverse the bytes of a whole last number past the count: past the end of a buffer that ends at the count (memory the program does not own)";
    FS_177 = "FS-177", "FreeSurfer", true,
        "TAGskip, znzTAGskip and FStagsIO::skip_tag, when they cannot allocate a tag's data length (a negative length always), end the program with a message that shows the length's low 32 bits as an unsigned number (-1 shows as 4294967295)";
    FS_178 = "FS-178", "FreeSurfer", true,
        "the readers that skip a tag's data (TAGskip, znzTAGskip, FStagsIO::skip_tag, and FStagsIO::read_mri_frames' bytes after the frames) given a tag length beyond the machine's memory end the program, or crash the frames' reader, even where the file holds only a few bytes: the outcome depends on the machine's memory";
    FS_179 = "FS-179", "FreeSurfer", true,
        "the readers of a matrix tag (TAGreadMatrix, znzReadMatrix, FStagsIO::read_matrix) given a text whose first word has 1,600 bytes or more (TAGreadMatrix) or 100 bytes or more (the other two) corrupt the program's memory: a crash or wrong results";
    FS_180 = "FS-180", "FreeSurfer", true,
        "znzReadMatrix and FStagsIO::read_matrix, when the 1,600 bytes of a matrix tag hold no NUL byte (or the file ends inside them and the bytes it gives hold none), read the matrix's text on past them: numbers that reach the end of those bytes continue with memory contents";
    FS_181 = "FS-181", "FreeSurfer", true,
        "the matrix tag writers (TAGwriteMatrix, znzWriteMatrix, FStagsIO::write_matrix in both forms) given a matrix smaller than 4 x 4 write numbers read from outside it";
    FS_182 = "FS-182", "FreeSurfer", true,
        "TAGmakeCommandLineString given a command line longer than the space its caller has for it (4,096 bytes in mri_segment) corrupts the program's memory";
    FS_183 = "FS-183", "FreeSurfer", true,
        "FStagsIO::read_scan_parameters given a tag length below the parameters' 20 bytes, or one beyond the machine's memory, crashes, overwrites the program's memory with the rest of the file, or gives no phase-encoding direction";
    FS_184 = "FS-184", "FreeSurfer", true,
        "the length FStagsIO gives a GCA morph's label tag wraps at 2^31: a volume whose voxel count times 4 reaches 2^31 gets a wrong length";
    FS_185 = "FS-185", "FreeSurfer", true,
        "VOL_GEOM::read of a geometry in FreeSurfer's NIfTI extension given a name length beyond about 8 MiB (Linux's default stack size) crashes the program";
    FS_186 = "FS-186", "FreeSurfer", true,
        "VOL_GEOM::read does not end the name it reads: in a geometry that held a longer name, a name read from FreeSurfer's NIfTI extension (or the end of a file inside it) keeps the earlier name's rest after it, a name of length 0 leaves the earlier name, and a name of 512 bytes or more read from an .mgz continues with the earlier name's bytes after its first 512";
    FS_187 = "FS-187", "FreeSurfer", true,
        "the binary colour table readers take a name whose bytes in the file hold no NUL byte (a name length of 0, a name the file ends inside, or 1,023 bytes or more copied into an entry) with memory contents after it";
    FS_188 = "FS-188", "FreeSurfer", true,
        "the first version's binary colour table readers given a structure name length of 1,024 or more write a zero byte past the name: no visible effect below 1,064, another object's memory corrupted beyond";
    FS_189 = "FS-189", "FreeSurfer", true,
        "the second version's binary colour table readers given a structure number at or beyond the table's entry count read and write the table's list of entries outside it: a table (with the entry stored outside it), the error `Duplicate structure <s>` or a crash, as the memory after the list holds (another object's corruption)";
    FS_190 = "FS-190", "FreeSurfer", true,
        "znzCTABreadFromBinaryV2 reads at most 1,023 bytes of a name (the table's file name or an entry's) and does not skip the rest: the other bytes of a longer name are read as the numbers that follow";
    FS_191 = "FS-191", "FreeSurfer", true,
        "the binary colour table readers given an entry count or a name length beyond the machine's memory give an error message, a crash (the first version's), or a table, depending on the machine's memory";
    FS_192 = "FS-192", "FreeSurfer", true,
        "the binary colour table readers given a file that ends inside the table take the missing numbers from memory contents (the first version reads as many entries as its count says) and return a table";
    FS_194 = "FS-194", "FreeSurfer", false,
        "the first version's binary colour table writers store the table's entry count, empty places included, but only its non-empty entries: a table with empty places is read back with its last entries taken from what follows it (kept: the first version's format, which FreeSurfer writes only for tables read from first-version files, has no empty places)";
    FS_193 = "FS-193", "FreeSurfer", true,
        "the length FStagsIO gives a GCA morph's geometry tag in FreeSurfer's NIfTI extension counts the two file names whole, while the geometry's writer stores at most 512 bytes of each: with a longer name the extension's lengths are wrong";
    FS_195 = "FS-195", "FreeSurfer", true,
        "copying a linear transform array (LTAcopy) does not copy each transform's own type and label: a new copy's transforms have type -1 (unknown) and label 0, a given destination keeps its own";
    FS_196 = "FS-196", "FreeSurfer", true,
        "copying a linear transform array onto one whose transforms lack a matrix, or have smaller ones, loses that matrix's copy: the destination keeps no matrix, or its old numbers";
    FS_197 = "FS-197", "FreeSurfer", true,
        "freeing no linear transform array (LTAfree of a null array) crashes";
    FS_198 = "FS-198", "FreeSurfer", true,
        "copying a linear transform array from one whose transforms lack a matrix onto one that has it leaves the destination's matrix unusable: using or freeing the copy later crashes or reads garbage";
    FS_199 = "FS-199", "FreeSurfer", true,
        "npy2mri (reading a NumPy .npy file) reads the header length of a file of format version 3.0 from 3 bytes instead of NumPy's 4: the header text starts a byte early and lacks its last byte, and the reading runs on past it (a crash or a header from memory contents); versions 3.1 and later crash";
    FS_200 = "FS-200", "FreeSurfer", true,
        "npy2mri of a .npy file of format version 0 or 4 to 255 reads its header length with a size taken from memory contents: a crash or a header read from memory contents";
    FS_201 = "FS-201", "FreeSurfer", true,
        "npy2mri of a .npy file whose header length is about 8 MiB or more (the program's default stack size; version 2 headers may give up to 4 GiB) crashes";
    FS_202 = "FS-202", "FreeSurfer", true,
        "npy2mri of a .npy file that ends inside its header takes the header's missing bytes from memory contents";
    FS_203 = "FS-203", "FreeSurfer", true,
        "npy2mri reads past a .npy header that has no newline, or whose descr, fortran_order or shape value or a key without a colon runs to its end: memory contents beyond the header (a crash, or a type, order or shape read from memory)";
    FS_204 = "FS-204", "FreeSurfer", true,
        "npy2mri crashes on a shape with an empty element: every one-dimensional array as NumPy writes it, (3,), and shapes such as (3, ) or (3,,4)";
    FS_205 = "FS-205", "FreeSurfer", true,
        "npy2mri crashes on an array whose extents are all 1 (a single value of any number of dimensions) or that has none";
    FS_206 = "FS-206", "FreeSurfer", true,
        "a volume made from fewer than 3 extents (a two- or one-dimensional .npy array, or one whose leading or trailing extents of 1 npy2mri drops) gets its missing extents from memory: for an array whose extents of 1 were dropped, a dropped or earlier extent (an array of shape (1, 3, 4, 1) becomes a volume of 3 x 4 x 4 voxels, (1, 1, 2) one of 2 x 2 x 2), otherwise memory contents (often 0: a volume without voxels)";
    FS_207 = "FS-207", "FreeSurfer", true,
        "npy2mri of a .npy header without a descr or a fortran_order entry takes the data type or the order from memory contents, and of one without a shape entry crashes";
    FS_208 = "FS-208", "FreeSurfer", true,
        "npy2mri reverses the bytes of a big-endian array of 8-byte integers in 4-byte halves: every value is wrong";
    FS_209 = "FS-209", "FreeSurfer", true,
        "npy2mri's verbose output for a C-order array prints memory addresses, which differ from run to run";
    FS_210 = "FS-210", "FreeSurfer", true,
        "npy2mri takes any fortran_order value other than False (such as 0, false or a misspelling) as True: the voxels are placed transposed";
    FS_211 = "FS-211", "FreeSurfer", true,
        "npy2mri reads a slice of 2 GiB or more wrongly or past the volume's memory (its byte count does not fit 32 bits)";
    FS_212 = "FS-212", "FreeSurfer", true,
        "npy2mri of a .npy file shorter than its array leaves the missing voxels 0 without a message";
    FS_213 = "FS-213", "FreeSurfer", true,
        "npy2mri of a .npy header whose length does not make the data start at a multiple of 16 bytes skips the bytes up to the next multiple: the voxels are shifted by those bytes (NumPy reads the data right after the header)";
    FS_214 = "FS-214", "FreeSurfer", true,
        "gifti_get_DA_value_2D's message for a GIFTI data array without data prints the array's memory address as data= (it differs from run to run), not the data's (nil)";
    FS_215 = "FS-215", "FreeSurfer", true,
        "gifti_get_DA_value_2D reads a COMPLEX64 array's values as 8-byte doubles: each value is a meaningless number made of a value's real and imaginary parts";
    FS_216 = "FS-216", "FreeSurfer", true,
        "gifti_get_DA_value_2D reads the elements of an array of more than 2^31 values beyond the 2^31st from the wrong place";
    FS_217 = "FS-217", "FreeSurfer", true,
        "DTIwriteBValues and DTIwriteBVectors given no matrix create (or empty) the file and crash";
    FS_218 = "FS-218", "FreeSurfer", true,
        "DTIwriteBVectors of a matrix with fewer than 3 columns, and DTIwriteBValues of one without columns, write the next rows' numbers in each row's missing columns and, past the matrix's last number, memory contents";
    FS_219 = "FS-219", "FreeSurfer", true,
        "DTIparsePulseSeqName of a name with 100 characters or more before or after its # overflows a buffer: a crash or wrong values";
    FS_220 = "FS-220", "FreeSurfer", true,
        "DTIbvecChangeSpace of gradient directions with fewer than 3 columns reads and writes past each row: it changes the next rows' numbers, and past the matrix's last number it reads memory contents and writes outside the matrix";
    FS_346 = "FS-346", "FreeSurfer", true,
        "the binary triangle and quadrangle surface readers given a command-line tag whose length is -1 read the rest of the file into a block of no bytes: memory corruption or a crash when more than a few bytes follow";
    FS_347 = "FS-347", "FreeSurfer", true,
        "the binary triangle and quadrangle surface readers given more than 1,000 command-line tags store the 1,001st past the surface's list of command lines, over its command-line count and group-average area (values from a memory address, then wrong command lines or a crash)";
    FS_348 = "FS-348", "FreeSurfer", true,
        "the quadrangle surface reader given a command-line tag whose length cannot be allocated (below -1, or 2^63 - 1) writes through the failed allocation: a segmentation fault";
    FS_349 = "FS-349", "FreeSurfer", true,
        "the quadrangle surface reader given room for fewer faces than its quadrangles make (a size multiplier below 1) writes the others past its face array before its own check ends the program";
    FS_350 = "FS-350", "FreeSurfer", true,
        "the binary triangle and quadrangle surface writers given a surface whose command-line count is larger than the command lines it holds end the program with a segmentation fault (signal 11), leaving a partial file";
    FS_351 = "FS-351", "FreeSurfer", true,
        "the quadrangle surface reader accepts a quadrangle vertex number at or above the surface's vertex count (within its room for vertices): the surface's faces then refer to a vertex it does not have";
    FS_352 = "FS-352", "FreeSurfer", true,
        "the quadrangle surface reader given a quadrangle vertex number beyond the surface's room for vertices counts the face in memory outside its vertex arrays (memory corruption or a crash)";
    FS_353 = "FS-353", "FreeSurfer", true,
        "the quadrangle surface reader drops both triangles of a quadrangle whose first triangle (by the split it chooses) has two equal vertices: a single triangle the quadrangle writer stored as v0 v1 v1 v2 is lost on reading for about half of the vertex pairs";
    FS_354 = "FS-354", "FreeSurfer", true,
        "the binary triangle surface readers given a creator's line of more than 199 bytes (a long user name or creation date in the file's first line) read its remaining bytes as the vertex and face counts: the file's surface cannot be read";
    FS_355 = "FS-355", "FreeSurfer", true,
        "the surface library's annotation reader, given an annotation name without a folder that starts with the surface's hemisphere letters (lh.aparc.annot for a left surface), adds the hemisphere again (label/lh.lh.aparc.annot), so it does not find the file the annotation writer wrote for the same name; it takes a name as naming the hemisphere only when the name is the two letters alone, in any case";
    FS_356 = "FS-356", "FreeSurfer", true,
        "the surface library's file-type test and the curvature and annotation name builders, given a name (or a surface name) whose folder or last part is 1,024 bytes or more, write past a 1,024-byte buffer (the program can end with '*** stack smashing detected ***' or go on with corrupted names); the surface reader (MRISread), looking for the subject's Talairach transform beside a surface name of 300 bytes or more, writes past a 300-byte buffer; the GIFTI surface reader copies a file name of 1,024 bytes or more past the surface's 1,024-byte name";
    FS_357 = "FS-357", "FreeSurfer", true,
        "the surface library's neighbourhood search (the 2- and 3-hop neighbours MRISread and others compute), given a vertex with a ripped vertex among its known neighbours, reads its neighbour list past the part it filled: the vertex's neighbourhood then depends on memory contents (MRISread then ends with a failed assertion at the ripped vertex)";
    FS_358 = "FS-358", "FreeSurfer", true,
        "the surface library's older neighbourhood search (taken when MRISfindNeighborsAtVertex_old is set), given a vertex with more than 1,024 vertices within the hops asked for, writes past its caller's 1,024-entry list";
    FS_359 = "FS-359", "FreeSurfer", true,
        "the surface reader (MRISread) given a quadrangle surface file in the old format (no magic number) reads each vertex's face list past its end (its count is the file's count plus the faces found): the surface's neighbours depend on memory contents";
    FS_360 = "FS-360", "FreeSurfer", true,
        "the surface reader (MRISread), given a surface file with a vertex of more than 255 faces whose one-byte count wrapped around (FS-147 reproduced), writes the vertex's face list past its end";
    FS_361 = "FS-361", "FreeSurfer", true,
        "the icosahedron reader (ICOread, and MRISread of a .tri or .ico file), given a surface that is not closed (a vertex with more neighbours than faces) or a vertex of more than 255 faces, writes past the vertex's neighbour or face list (memory corruption or a crash)";
    FS_362 = "FS-362", "FreeSurfer", true,
        "the icosahedron reader (ICOread, and MRISread of a .tri or .ico file), given a vertex or face count it cannot read, a vertex or face number outside the counts, or a face whose vertices are not all among the file's vertices (a face line missing, or holding 0), writes or reads outside its arrays (memory corruption or a crash)";
    FS_363 = "FS-363", "FreeSurfer", true,
        "the surface library's plane fit (mrisComputeOptimalPlane) fits its plane through the origin instead of the vertices' mean, includes ripped vertices, and returns the centre (0, 0, 0)";
    FS_364 = "FS-364", "FreeSurfer", true,
        "MRIShistoThresholdCurvature (mris_curvature's outlier removal) of a surface whose unripped curvatures are all equal, or one of which is not finite (NaN, infinite), writes far outside its 1,000-bin histogram: a segmentation fault";
    FS_365 = "FS-365", "FreeSurfer", true,
        "MRIShistoThresholdCurvature of a surface with no unripped vertex reads memory before its histogram (no effect on the result)";
    FS_366 = "FS-366", "FreeSurfer", true,
        "the barycentric coordinates of a point on a surface face (face_barycentric_coords; MRISsampleFace's value) are 0, 0, 0 for a face whose projected triangle is degenerate (twice its area below 1e-15) instead of a third each, as the function gives for a face whose edges have no length";
    FS_367 = "FS-367", "FreeSurfer", true,
        "the brute-force distance from a point to a triangle (MinDistToTriangleBF) with a step below 2^-52 (zero or negative included) can loop for ever";
    FS_368 = "FS-368", "FreeSurfer", false,
        "the averaged surface normals of a coordinate set other than the current one (MRIScomputeSurfaceNormals of the white, pial or original positions) leave the surface's current positions at that set's positions instead of the positions it had (kept until the effect on its callers is measured; the correction is on request)";
    FS_369 = "FS-369", "FreeSurfer", true,
        "the averaged surface normals (MRIScomputeSurfaceNormals) give a vertex whose faces are all ripped the normal of the vertex processed before it (0 for the first)";
    FS_371 = "FS-371", "FreeSurfer", true,
        "the topology fixer's point-in-spherical-triangle test (containsAnotherVertexOnSphere) lists the triangle's neighbours in 1,000 places: more than 1,000 write past the list (memory corruption or a crash)";
    FS_370 = "FS-370", "FreeSurfer", true,
        "the closest-vertex searches across the cortex and the cortical thickness (MRISfindClosestOrigVertices, MRISfindClosestPialVerticesCanonicalCoords, MRISmeasureCorticalThickness) with a neighbourhood size of 100 or more, or a search reaching more than 100,000 vertices, read and write outside their arrays (wrong counts or a crash)";
    FS_372 = "FS-372", "FreeSurfer", true,
        "the discrete curvatures (MRIScomputeSecondFundamentalFormDiscrete, mris_curvature's), at a vertex whose faces do not form one fan around it (a vertex on the surface's border, two fans meeting at one vertex), read before the vertex's face list and can write past their own list (an undefined result or a crash) before reporting the vertex";
    FS_373 = "FS-373", "FreeSurfer", true,
        "the discrete curvatures' sign of two faces (FACES_Hcurvature_determineSign), given a face that names one vertex twice, read the vertex before the surface's first (an undefined sign)";
    FS_374 = "FS-374", "FreeSurfer", true,
        "the area errors as a surface's curvature (MRISuseAreaErrors) divide each vertex's area change by zero instead of its face count: every vertex's value is infinite or not a number";
    FS_375 = "FS-375", "FreeSurfer", true,
        "the principal curvatures and their functions as a surface's curvature (MRISuseK1Curvature, MRISuseK2Curvature, MRISusePrincipalCurvatureFunction; mris_curvature_stats) give a range that includes the first vertex's previous curvature value, which no vertex has any more (a range wider than the values, or not a number)";
    FS_376 = "FS-376", "FreeSurfer", true,
        "the principal curvatures and their functions as a surface's curvature (MRISuseK1Curvature, MRISuseK2Curvature, MRISusePrincipalCurvatureFunction), on a surface without vertices, read memory outside the surface (an undefined range)";
    FS_377 = "FS-377", "FreeSurfer", true,
        "the principal curvatures' outlier removal (MRIScomputeSecondFundamentalFormThresholded with a threshold of 0 or more; mris_curvature -thresh) of a surface whose unripped principal curvatures k1 (or k2) are all equal, or one of which is not finite (NaN, infinite), writes far outside its 1,000-bin histogram: a segmentation fault";
    FS_378 = "FS-378", "FreeSurfer", true,
        "the principal curvatures' outlier removal (MRIScomputeSecondFundamentalFormThresholded with a threshold of 0 or more) of a surface with no unripped vertex reads memory before its histograms (no effect on the result)";
    FS_379 = "FS-379", "FreeSurfer", true,
        "the averaging of a surface's gradients (MRISaverageGradients), on a surface whose neighbour lists are not symmetric (an unripped neighbour whose own neighbours are all ripped), averages a vertex with other vertices' neighbours and reads past its list (an undefined result)";
    FS_380 = "FS-380", "FreeSurfer", true,
        "the vertex report (MRISprintVertexInfo) lists a vertex's neighbours by its face count, so for a vertex with more faces than room in its neighbour list it reads past the list (undefined numbers or a crash)";
    FS_381 = "FS-381", "FreeSurfer", true,
        "the GIFTI surface reader (mrisReadGIFTIfile; MRISread of a .gii surface) copies the coordinates' VolGeomFname metadata into the surface's 1,024-byte volume-geometry name as 1,024 bytes whatever its length: past a shorter name it copies memory outside the metadata (bytes that the surface's writers later write), and a name of 1,024 bytes or more is left without its end";
    FS_382 = "FS-382", "FreeSurfer", true,
        "the GIFTI surface reader, given a NUM_TAG_CMDLINE above 1,000 in the coordinates' metadata, says it keeps the last 1,000 command lines and then never returns";
    FS_383 = "FS-383", "FreeSurfer", true,
        "the GIFTI surface reader takes the face array's vertex numbers unchecked: a face naming a vertex the surface does not have (negative, or past the coordinates) is counted in memory outside the surface (an undefined result or a crash, then or later)";
    FS_384 = "FS-384", "FreeSurfer", true,
        "the GIFTI reader's sparse storage (a NIFTI_INTENT_NODE_INDEX array) takes its vertex numbers unchecked: a number the surface does not have stores the value in memory outside the surface";
    FS_385 = "FS-385", "FreeSurfer", true,
        "the GIFTI reader reads a NIFTI_INTENT_LABEL array's values as 32-bit unsigned integers whatever the array's data type: the keys of a FLOAT32 array are its numbers' bit patterns, and an array of 8- or 16-bit integers is read four bytes per value, past its data";
    FS_386 = "FS-386", "FreeSurfer", true,
        "the GIFTI reader looks a label array's keys up in the surface's colour table by key: a key the table has no entry for (a table the caller gives, or one made from a colour array read before the labels) is read outside the table or through an empty entry (a crash)";
    FS_387 = "FS-387", "FreeSurfer", true,
        "the GIFTI surface reader compares a coordinate system's DataSpace (and, for NIFTI_XFORM_UNKNOWN, its TransformedSpace) without checking that the file gave one: a coordinate system without it crashes the program";
    FS_388 = "FS-388", "FreeSurfer", true,
        "the GIFTI reader, asked for one data array by number (an annotation's data array), does not check the number against the file's arrays: a number past them, or negative, reads outside the image's array list (a crash)";
    FS_389 = "FS-389", "FreeSurfer", true,
        "the GIFTI label-table reader uses each label's key as its place in the colour table without checking its sign: a negative key writes its entry before the table (the table then holds fewer entries than labels and the reader refuses the file, or the program crashes)";
    FS_390 = "FS-390", "FreeSurfer", false,
        "the GIFTI reader's sparse storage (a NIFTI_INTENT_NODE_INDEX array) is refused unless it lists every vertex: the data arrays that follow it must hold one value per vertex of the surface, not one per listed vertex as the GIFTI format's sparse storage has them";
    FS_391 = "FS-391", "FreeSurfer", true,
        "the GIFTI reader's shape overlays (NIFTI_INTENT_SHAPE arrays read as overlays) take their data type from the array's ShapeDataType metadata: an array without it gets a data type of memory contents, and one of 256 bytes or more is written past the overlay's 256-byte field";
    FS_392 = "FS-392", "FreeSurfer", true,
        "the GIFTI reader's shape overlays copy the array's Name metadata as 1,024 bytes: a name of 1,024 bytes or more is left without its end and read past";
    FS_393 = "FS-393", "FreeSurfer", true,
        "the colour table the GIFTI reader makes from a NIFTI_INTENT_RGB_VECTOR or RGBA_VECTOR array takes each colour's alpha from memory past the three components it stored (an undefined alpha)";
    FS_394 = "FS-394", "FreeSurfer", true,
        "the GIFTI reader's statistics overlays (data arrays of the other intents read as overlays) keep only the first array of each run of one intent, never add the last run to the overlay list, and write the third and later arrays of a run outside their one-frame volume: a file of statistics arrays gives no statistics overlay, or one with only its first array; corrected: an overlay for each run, with a frame for each array";
    FS_395 = "FS-395", "FreeSurfer", true,
        "the GIFTI readers (of surfaces, of volumes, and the count of a file's overlays) compare the file's Version with \"1\" without checking that the file gave one: a GIFTI file without a Version attribute crashes the program (gifticlib itself accepts it)";
    FS_396 = "FS-396", "FreeSurfer", true,
        "the GIFTI reader reads a NIFTI_INTENT_LABEL array's values without checking that gifticlib gave it any (an array gifticlib could not decode, such as ASCII UINT32 values): the program crashes";
    FS_397 = "FS-397", "FreeSurfer", true,
        "the GIFTI label writer sizes its label table by the colour table's entries but fills it only with the entries that have a name: a colour table with an unnamed entry gives a label table with unnamed places, the file is found invalid and is not written";
    FS_398 = "FS-398", "FreeSurfer", true,
        "the GIFTI label writer reads the surface's colour table without checking that it has one: writing labels of a surface without a colour table crashes the program";
    FS_399 = "FS-399", "FreeSurfer", true,
        "the GIFTI shape and statistics writers that take their values from a volume place each voxel by its column only: a volume of more than one row or slice has its values overwritten by the last row and slice (and columns past the surface's vertices are refused with a message)";
    FS_400 = "FS-400", "FreeSurfer", true,
        "the GIFTI statistics writer that takes its values from a volume writes a single data array whatever the volume's frames: a volume of several frames gives only its last frame, one of no frames an array without attributes (the file is refused as invalid)";
    FS_521 = "FS-521", "FreeSurfer", true,
        "the GIFTI reader of volumes (MRIread of a .gii file) chooses the data arrays to read correctly only when every array of the file has the same intent: in a file that mixes intents it counts the arrays of every intent it knows and then reads an intent from memory it never wrote, so the volume's frames, type and values are undefined (usually every value 0)";
    FS_522 = "FS-522", "FreeSurfer", true,
        "the GIFTI writer of volumes (MRIwrite to a .gii file) writes the first row of the first slice of each frame only: the other rows and slices of a volume are lost";
    FS_523 = "FS-523", "FreeSurfer", true,
        "the combined GIFTI writer (a surface with its overlays) reads each shape or statistics overlay's volume without checking that it has one: an overlay without its values crashes the program";
    FS_524 = "FS-524", "FreeSurfer", true,
        "the combined GIFTI writer looks an overlay's GIFTI intent up by its overlay type, and the generic statistics type (the one the GIFTI reader gives its statistics overlays) has none: such overlays are dropped from the file without a message";
    FS_525 = "FS-525", "FreeSurfer", true,
        "the surface autocorrelation and kernel smoothing functions (MRISar1, MRISarN, MRISsmoothKernel) read their input volume's voxels, and write an output volume the caller gives, as 32-bit floats whatever the volume's type: a volume of another type gives values made of other voxels' bytes (or of memory past the volume)";
    FS_526 = "FS-526", "FreeSurfer", true,
        "MRISsmoothKernel given a per-vertex kernel volume weighs every neighbour by the global kernel instead, which is then all zeros: every smoothed value is 0/0 (NaN)";
    FS_527 = "FS-527", "FreeSurfer", true,
        "MRISsmoothKernel's closing message prints the output's value at column 1031 of its first row whatever the output's size: for a surface of fewer than 1,032 vertices it prints another voxel's value or memory outside the volume";
    FS_528 = "FS-528", "FreeSurfer", true,
        "MRIScrsLUT, for a surface whose vertex count differs from the volume's voxels, does not free the table it began (a small memory leak; the result is not changed)";
    FS_529 = "FS-529", "FreeSurfer", false,
        "MRISsmoothKernel given an output volume does not clear it: the vertices it skips (ripped, masked, or without neighbours) keep the caller's values";
    FS_530 = "FS-530", "FreeSurfer", true,
        "the surface hop lists (SetSurfHopList) and their users MRISarN and MRISsmoothKernel accept fewer than one hop and then write into empty lists: the program crashes at the first vertex they handle";
    FS_531 = "FS-531", "FreeSurfer", true,
        "mriSurfaceRASToVoxel with FREESURFER_mriSurfaceRASToVoxel_both set checks its two computations the wrong way round: it reports \"not same answer\" and crashes the program whenever they agree (in any coordinate)";
    FS_532 = "FS-532", "FreeSurfer", true,
        "mriSurfaceRASToVoxel uses a surface-RAS-to-voxel matrix that nothing in FreeSurfer sets: called without one, or with one whose product with a point is refused (a matrix of other than four columns) or has fewer than three rows, it crashes the program or reads memory outside the product";
    FS_533 = "FS-533", "FreeSurfer", true,
        "MRISsmoothKernel given hop lists made by an earlier call for fewer hops than its kernel has reads past the lists (memory contents)";
    FS_534 = "FS-534", "FreeSurfer", true,
        "with FS-525, a volume of a type smaller than a float has its later voxels read and written past the end of its memory: the values read are memory contents, and the writes corrupt the program's memory (it can crash later)";
    FS_535 = "FS-535", "FreeSurfer", true,
        "the surface's corner table (used by the corner-angle statistics and the surface-quality summaries) on a surface with an edge not shared by exactly two triangles (an open or non-manifold surface): the edge table stops at that edge with an error, the later edges are left as zero-length edges of vertex 0, and building the corners then crashes the program";
    FS_536 = "FS-536", "FreeSurfer", true,
        "the surface-quality summaries (one line, or the Area/Corner/Edge/Hinge table) crash the program when a statistic has nothing to summarise (every vertex ripped, or no triangle, edge or corner left)";
    FS_537 = "FS-537", "FreeSurfer", true,
        "the corner-angle statistics use the edges' directions from the last edge measurement, not from the surface's current coordinates: after the vertices move they describe the old surface, and before any edge measurement every corner reads 90 degrees";
    FS_538 = "FS-538", "FreeSurfer", true,
        "the edge statistics (lengths, hinge dot products and angles) and the one-line surface-quality summary use the triangles' normals from their last computation: after the vertices move the hinge values describe the old surface, and with no normals computed yet the program crashes";
    FS_539 = "FS-539", "FreeSurfer", true,
        "the fast-marching distance maps (MRIextractDistanceMap, MRIdistanceTransform) of a volume one voxel wide take the voxel that follows in memory (the first voxel of the next row) as each voxel's neighbour beyond the edge, so the distances depend on the next row's labels";
    FS_540 = "FS-540", "FreeSurfer", true,
        "the fast-marching distance maps of a volume one voxel high or deep, and of the last voxel of a volume one voxel wide, read memory outside the volume as a neighbour beyond the edge: the distances depend on memory contents, or the program crashes";
    FS_541 = "FS-541", "FreeSurfer", true,
        "with a mask, the fast-marching distance maps first set the masked voxels from a distance limit not yet set (memory never written): the values are replaced before the map is returned, but in a volume one voxel wide (FS-539) a neighbour's distance can be read from them";
    FS_542 = "FS-542", "FreeSurfer", true,
        "the fast-marching distance maps turn a label-volume or mask value that is NaN or beyond the 32-bit integer range into -2147483648: such voxels never match the label, and the mask never excludes them";
    FS_543 = "FS-543", "FreeSurfer", true,
        "MRIdistanceTransform with DTRANS_MODE_INSIDE computes the unsigned distances on both sides of the label (DTRANS_MODE_UNSIGNED's map) instead of the distances inside it";
    FS_544 = "FS-544", "FreeSurfer", true,
        "the fast-marching distance maps given a mode they do not know (MRIextractDistanceMap's 1 to 4, MRIdistanceTransform's DTRANS_MODE_* 1 to 4, mris_distance_to_label's -mode) return a map of zeros without a message";
    FS_545 = "FS-545", "FreeSurfer", true,
        "the one-dimensional convolution (MRIconvolve1d) of a volume of a type other than uchar or float into a float volume takes the volume's outside value before the first voxel of a row and the next row's voxels past its last, where uchar and float volumes (and the integer-typed convolutions) repeat the edge voxel";
    FS_546 = "FS-546", "FreeSurfer", true,
        "the one-dimensional convolutions (MRIconvolve1d and its uchar, short and int forms) given a destination smaller than the source, or a source or destination frame the volume does not have, read and write other voxels or memory outside the volumes (a crash, memory corruption or memory contents)";
    FS_547 = "FS-547", "FreeSurfer", true,
        "the one-dimensional convolution into a uchar volume reads a float source's memory byte by byte as uchar voxels, and into a short or int volume reads a source of another type as shorts or ints: the values are other voxels' bytes, and for a narrower source type memory past the volume";
    FS_548 = "FS-548", "FreeSurfer", true,
        "the separable Gaussian convolution (MRIconvolveGaussian) given a kernel volume that is not float reads its memory as floats: wrong weights, or memory past the kernel";
    FS_549 = "FS-549", "FreeSurfer", true,
        "the one-dimensional convolutions with a kernel longer than 1,001 taps read past the volume's boundary index tables near the edges: memory contents as voxel indices (a crash or wrong voxels)";
    FS_550 = "FS-550", "FreeSurfer", true,
        "the separable Gaussian convolution (MRIconvolveGaussian) of a volume without frames crashes (an integer division by zero)";
    FS_551 = "FS-551", "FreeSurfer", true,
        "the Gaussian smoothing (MRIgaussianSmoothNI, MRIgaussianSmooth, MRImaskedGaussianSmooth) of a volume with an extent of 0 along a smoothed axis writes outside a matrix (memory corruption)";
    FS_552 = "FS-552", "FreeSurfer", true,
        "the masked Gaussian smoothing (MRImaskedGaussianSmooth) given a target whose extent or frames differ from the source's prints the smoother's dimension-mismatch error and then crashes";
    FS_553 = "FS-553", "FreeSurfer", true,
        "the pyramid reduction (MRIreduce) of a volume of one slice, without a destination, returns a volume of depth 0 (no voxels) instead of the reduced slice";
    FS_554 = "FS-554", "FreeSurfer", true,
        "the six-neighbour Laplacian (MRIlaplacian) of a volume of several frames takes the centre voxel of every frame from the first frame";
    FS_555 = "FS-555", "FreeSurfer", true,
        "the Sobel derivatives (MRIxSobel, MRIySobel, MRIzSobel, MRIsobel and its gradient magnitude) given a destination smaller than the source or without the frame they write, or, for a source that is not uchar, a destination that is not float, write floats into other voxels' bytes or into memory outside it (memory corruption, a crash), and read a gradient volume without its three frames outside its memory";
    FS_556 = "FS-556", "FreeSurfer", true,
        "the divergence (MRIdivergence) ignores the destination it is given: it returns a new volume and leaves the given one unchanged";
    FS_557 = "FS-557", "FreeSurfer", true,
        "the white-matter border classification (MRImarkBorderVoxels, MRIborderClassifyVoxel, MRIreclassify, MRIcomputeClassStatistics) turns a voxel value that is NaN or beyond the 32-bit integer range into -2147483648, and squares the neighbourhood's integer values in 32 bits (wrapping beyond 46,340)";
    FS_558 = "FS-558", "FreeSurfer", false,
        "the border voxel classifier (MRIborderClassifyVoxel, used by MRIreclassify) computes the gray-matter likelihood with the white matter's variance, and when both likelihoods are 0 divides the white one by 0 (its probability NaN, the voxel taken as white)";
    FS_559 = "FS-559", "FreeSurfer", true,
        "MRImarkBorderVoxels of a uchar volume given a destination that is not uchar, or smaller than the source, writes its labels as bytes into other voxels or outside the destination (memory corruption)";
    FS_561 = "FS-561", "FreeSurfer", true,
        "the region growing of the connected components (GrassFire6, GrassFire18) given a label that its label volume stores as 0 (0 itself, or a value the volume's type clamps or rounds to 0) never ends when two object voxels of the region touch: the program hangs while its memory grows";
    FS_560 = "FS-560", "FreeSurfer", true,
        "the white and gray class statistics (MRIcomputeClassStatistics) of an intensity volume with negative values or NaNs count them in a histogram bin before its start (memory corruption)";
    FS_562 = "FS-562", "FreeSurfer", true,
        "the temporal covariance and AR(1) maps (fMRIcovariance, fMRItemporalAR1) given an output volume that is not float, or smaller than the input, write floats into other voxels' bytes or outside the output (memory corruption)";
    FS_563 = "FS-563", "FreeSurfer", true,
        "the temporal AR(1) map (fMRItemporalAR1) of a voxel whose variance is 0 is its lag-1 covariance divided by 0 (NaN, or plus or minus infinity) instead of 0";
    FS_564 = "FS-564", "FreeSurfer", true,
        "the temporal AR(1) map and the time-course normalisation (fMRItemporalAR1, MRIframeNorm) of a series whose covariance cannot be computed (one frame, or a degrees-of-freedom adjustment that leaves none) print the covariance's error and then crash, unless every voxel is masked out";
    FS_565 = "FS-565", "FreeSurfer", true,
        "the temporal covariance (fMRIcovariance) with a degrees-of-freedom adjustment that is NaN or leaves a count outside the 32-bit integer range, and the frame subsampling (fMRIsubSample) with a frame count outside that range, convert the number undefinedly (x86-64: -2147483648; the covariance then divides by about 2^31 for a lag of 1 or more)";
    FS_566 = "FS-566", "FreeSurfer", true,
        "the ASL control-interpolation matrix (ASLinterpMatrix) of one time point writes one element past the matrix (memory outside it; the returned matrix is not changed)";
    FS_567 = "FS-567", "FreeSurfer", true,
        "the volume-to-matrix conversion (fMRItoMatrix) given a matrix with fewer rows than frames or fewer columns than voxels writes into other elements and outside the matrix (memory corruption)";
    FS_568 = "FS-568", "FreeSurfer", true,
        "the matrix-to-volume conversion (fMRIfromMatrix) with a mask that selects no voxel and a matrix with columns crashes (an integer division by zero)";
    FS_569 = "FS-569", "FreeSurfer", true,
        "the frame subsampling (fMRIsubSample) with a negative step from a start below the stop, or a step that carries the frame number past the 32-bit integer range, reads frames before the volume's memory without end (a crash)";
    FS_570 = "FS-570", "FreeSurfer", true,
        "the volume clusters' member coordinates (x, y, z) are left unset (memory contents) unless a transform is given when the clusters are found; pruning the clusters by distance then compares memory contents";
    FS_571 = "FS-571", "FreeSurfer", true,
        "the volume clusters' coordinates computed with a transform that is not 4 x 4 crash after the matrix product's error message (fewer than 3 rows: memory outside the product is read)";
    FS_572 = "FS-572", "FreeSurfer", false,
        "the non-parametric white matter and cortex classification (MRIreclassifyWMCtxNonPar, MRIclassifyAmbiguousNonPar, used by mri_segment with a segmentation) ends both class histograms at the smaller of the two classes' maxima (leaving the brighter white matter out of its distribution), and searches the upper ambiguity threshold from the first bin rather than from the classes' crossing";
    FS_573 = "FS-573", "FreeSurfer", true,
        "the ambiguity thresholds of MRIclassifyAmbiguousNonPar, when no histogram bin satisfies the probability ratio, are read from one bin before or after the histogram (memory contents)";
    FS_574 = "FS-574", "FreeSurfer", false,
        "MRIclassifyAmbiguousNonPar dilates the white matter and cortex masks NdilWM and NdilCtx times, but each dilation starts again from the undilated mask, so any count above 1 dilates by one voxel only";
    FS_575 = "FS-575", "FreeSurfer", true,
        "MRIclassifyAmbiguousNonPar with a dilation count of 0 or less crashes (it reads a dilated mask it never made)";
    FS_577 = "FS-577", "FreeSurfer", true,
        "the connected segments (MRIsegment, MRImaxsegment) record each scanned voxel's segment number in a 16-bit map: a segment numbered above 32,767 is not seen by the voxels next to it, which start or join other segments, so one connected region can be split";
    FS_578 = "FS-578", "FreeSurfer", true,
        "MRImaxsegment (mri_watershed), when it removes small segments during its scan, renumbers the segments it keeps but not the voxels already scanned: the voxels scanned next join the wrong segment or start a new one, so a connected region can be split or joined to another";
    FS_579 = "FS-579", "FreeSurfer", true,
        "MRIsetSegmentValue with a segment number outside the segment table reads memory outside it (memory contents, or a crash)";
    FS_581 = "FS-581", "FreeSurfer", true,
        "the connected segments of a volume with more than 32,768 columns, rows or slices keep voxel coordinates in 16 bits: they wrap, and the label map is then written outside the volume (memory corruption)";
    FS_582 = "FS-582", "FreeSurfer", true,
        "the segment dilations (MRIsegmentDilate, MRIsegmentDilateThreshold) of a segment voxel more than 500 voxels outside the volume read outside the volume's index tables (memory contents, or a crash)";
    FS_583 = "FS-583", "FreeSurfer", true,
        "the Voronoi diagram of the control points (MRIbuildVoronoiDiagram) of a 16-bit volume without a destination volume crashes (it reads the type of a destination it has not made yet)";
    FS_584 = "FS-584", "FreeSurfer", true,
        "the float soap bubble (MRIsoapBubble of a float volume, mri_normalize's bias field) runs its passes on several threads that update the largest change without synchronisation, so the pass after which it stops can change from run to run";
    FS_585 = "FS-585", "FreeSurfer", true,
        "the Voronoi diagram and the soap bubble read a control or destination volume of a wider type (an int control volume for a 16-bit source, a 16-bit or int volume where bytes are expected) byte by byte, so the control points and the averaged values are not the volume's values";
    FS_586 = "FS-586", "FreeSurfer", true,
        "the Voronoi diagram and the soap bubble given a destination or control volume smaller than the source (or with fewer frames, or a destination of another type for a float or 16-bit source) read and write outside that volume (memory corruption)";
    FS_587 = "FS-587", "FreeSurfer", true,
        "the intensity normalisation given a control volume (or a bias picture, or a 16-bit spline normalisation's destination) of another type than bytes (16-bit numbers) reads and writes that volume's memory byte by byte (16 bits at a time), so the control points and the written values are not the volume's values";
    FS_588 = "FS-588", "FreeSurfer", true,
        "the intensity normalisation given a control volume (or a bias picture, or a 16-bit spline normalisation's destination) smaller than the source reads and writes outside that volume (memory contents or corruption)";
    FS_589 = "FS-589", "FreeSurfer", true,
        "the intensity normalisation's windows (the control-point searches, the CSF search) of a volume whose voxel size is tiny, zero or not a number reach past the volume's index tables (memory contents, or a crash)";
    FS_590 = "FS-590", "FreeSurfer", true,
        "the one-dimensional normalisation's peak check (MRInormCheckPeaks) chooses its starting peak among the windows above the Talairach origin even when fewer peaks were found: it then reads entries that are not peaks (in mri_normalize, memory never written) and can drop good peaks";
    FS_591 = "FS-591", "FreeSurfer", true,
        "the one-dimensional normalisation with more than 80 windows writes past its window and histogram arrays, and its peak check with fewer than 7 windows above the Talairach origin reads before its peak arrays (memory corruption or contents)";
    FS_592 = "FS-592", "FreeSurfer", true,
        "the gentle control-point search (MRInormGentlyFindControlPoints, mri_normalize -gentle, mri_ca_normalize) wraps its intensity thresholds below 0 or above 255 around modulo 256 (a high threshold of 260 becomes 4), so the search finds other control points or none";
    FS_593 = "FS-593", "FreeSurfer", true,
        "MRI3dUseFileControlPoints with an FS_THRESH_CTRL that is not a number uses a threshold never written (memory contents)";
    FS_594 = "FS-594", "FreeSurfer", true,
        "MRI3dUseFileControlPoints with FS_THRESH_CTRL removes the control points below the threshold but keeps each one that directly follows a removed one";
    FS_595 = "FS-595", "FreeSurfer", true,
        "MRInormAddFileControlPoints' message on rejected control points prints a number that is not the number of rejected points (whatever the machine holds at that moment)";
    FS_596 = "FS-596", "FreeSurfer", true,
        "the intensity normalisation uses values never written: the number in the rejected control points' message, the bias of a bias field whose type the sampler refuses (memory contents)";
    FS_597 = "FS-597", "FreeSurfer", true,
        "the tissue intensities of the three-dimensional normalisation (MRInormFindControlPoints, MRI3dNormalize: mri_normalize's white matter, grey matter and CSF levels) are read from a smoothed histogram bin outside the histogram when a peak or valley is not found (a white matter peak without voxels near the labelled one, a grey matter valley or peak searched below the first bin): the levels, the thresholds made from them and the printed values are memory contents; a search started below the 32-bit integer range crashes";
    FS_598 = "FS-598", "FreeSurfer", true,
        "the three-dimensional normalisation's second control-point search (MRInormFindControlPoints) widens its intensity window until one pass finds 10 new control points, without end when fewer than 10 voxels can still become control points (rare: the first search, which must have succeeded, rounds its window differently, so only a white matter target with a fraction can leave the second short)";
    FS_600 = "FS-600", "FreeSurfer", true,
        "the one-dimensional normalisation (MRInormalize, mri_normalize without an aseg) checks its peaks against entries of its peak arrays past the peaks found, which it never wrote (memory contents): it can keep or drop peaks, or find none, by what the memory holds";
    FS_599 = "FS-599", "FreeSurfer", true,
        "the three-dimensional normalisation's first control-point search (MRInormFindControlPoints) gives up after its eleventh pass even when that pass found enough control points (the error 'could not find enough control points')";
    FS_601 = "FS-601", "FreeSurfer", true,
        "the high-signal control-point search of mri_normalize's -snr normalisation (MRInormFindHighSignalLowStdControlPoints, MRInormalizeHighSignalLowStd) prints, when fewer than two regions pass its signal-to-noise threshold, the missing region's voxel count and centroid from memory outside its table in the message 'using segments ...' (memory contents); with no region at all FreeSurfer also writes into that memory and restores it";
    FS_602 = "FS-602", "FreeSurfer", true,
        "the high-signal control-point search (MRInormFindHighSignalLowStdControlPoints) prints the largest region's voxel count rounded to single precision in its message 'using segments ...': a count above 16,777,216 voxels can be printed wrong (its control points are not changed)";
    FS_603 = "FS-603", "FreeSurfer", true,
        "the high-signal control-point search (MRInormFindHighSignalLowStdControlPoints) sizes its window of about 7 mm in voxels as an int that overflows for a slice thickness below about 3.3e-9 mm: the window wraps to no voxels or a negative size (its local means are not computed and its spreads are 0)";
    FS_604 = "FS-604", "FreeSurfer", true,
        "the surface library's cached conversion from a surface's tkregister RAS to a volume's voxels (MRISsurfaceRASToVoxelCached and the maps MRISfillInterior uses; the ribbon and shell volumes, mris_volmask, mris_place_surface, mri_surf2volseg) keeps the matrix it made for an earlier call while the new volume's header compares equal: a second surface whose volume geometry differs, a volume of another extent whose header was copied from the first (its centre voxel elsewhere) or one differing by less than 1.2e-7 in a header value gets the earlier matrix, so its points land in other voxels";
    FS_605 = "FS-605", "FreeSurfer", true,
        "the cached conversion from a volume's voxels to a surface's tkregister RAS (MRISsurfaceRASFromVoxelCached; mri_mc) makes its matrix at its first call and keeps it for every later surface and volume, so later conversions use the first pair's geometry";
    FS_606 = "FS-606", "FreeSurfer", false,
        "the surface shell and interior volumes (MRISshell, MRISfillInterior; mris_volmask's ribbon, mris_place_surface, mri_surf2volseg) draw nothing for a face whose first two corners are at one point (the face is a segment, or a point when all three coincide); its edges are drawn by the neighbouring faces of a closed surface";
    FS_607 = "FS-607", "FreeSurfer", true,
        "the bounding volume (MRISmakeBoundingVolume; mris_place_surface's T2 and FLAIR steps) of a surface whose bounding box spans more than 2^31 voxels of the surface's volume geometry gets a garbage extent (an integer overflow)";
    FS_608 = "FS-608", "FreeSurfer", true,
        "the interior of a surface (MRISfillInterior; mris_place_surface, mri_surf2volseg, mris_volmask's callers) in a given volume that the surface does not cross (no voxel of its shell inside the volume) ends the program with the misleading messages 'volume size must be greater than 0 in every dimension' and 'could not allocate memory for -999996 slices'";
    FS_609 = "FS-609", "FreeSurfer", true,
        "the outside distance map of a surface (MRISextractOutsideDistanceMap) reads its label volume as bytes: a label volume of another type is compared by one byte of each voxel's value, and a point of the map outside the label volume reads another voxel's byte while it stays in the volume's memory";
    FS_614 = "FS-614", "FreeSurfer", true,
        "the outside distance map of a surface (MRISextractOutsideDistanceMap) reads memory outside its label volume for a point of the map beyond the volume's memory (a crash or another program's data)";
    FS_610 = "FS-610", "FreeSurfer", true,
        "the outside distance map of a surface (MRISextractOutsideDistanceMap) whose label volume has no voxel of the label ends the program with 'No labels 0 could be found in the volume', naming 0 instead of the label";
    FS_611 = "FS-611", "FreeSurfer", true,
        "masking a surface's values by a label (MRISmaskLabel, MRISmaskNotLabel) writes outside the surface's vertices for a label point that names no vertex (a volume label's points, vertex -1) or a vertex beyond the surface's";
    FS_612 = "FS-612", "FreeSurfer", false,
        "masking a surface's values outside a label (MRISmaskNotLabel) leaves the values of the vertices that were already marked before the call, and clears the marks of the label's vertices";
    FS_613 = "FS-613", "FreeSurfer", true,
        "the laminar volume fractions of a surface pair (MRIcomputeLaminarVolumeFractions) compute the white surface's interior at the program's first call only and reuse it for every later call, whatever its surface, volume or resolution";
    FS_615 = "FS-615", "FreeSurfer", true,
        "the T2 mask of mri_em_register, mri_ca_register and mri_ca_normalize (MRImask_with_T2_and_aparc_aseg) given a T2 volume without an aparc+aseg (their option -T2MASK) crashes the program in its step that erases T2-bright voxels next to the dark exterior, the step that uses the aparc+aseg to stay out of the brain (as soon as one voxel lies outside the largest dark region)";
    FS_616 = "FS-616", "FreeSurfer", true,
        "the T2 mask (MRImask_with_T2_and_aparc_aseg) given a destination other than its source masks the destination's own voxels and ignores the source (every FreeSurfer caller passes one volume as both)";
    FS_617 = "FS-617", "FreeSurfer", true,
        "the T2 mask (MRImask_with_T2_and_aparc_aseg) asked to erase no layer of bright exterior voxels (a distance of 0 or less) prints the error 'MRIfree: null pointer' at its end (its result is not changed; every FreeSurfer caller asks for 5 layers)";
    FS_618 = "FS-618", "FreeSurfer", true,
        "the T2 mask (MRImask_with_T2_and_aparc_aseg) without a destination crashes the program at its end, after its messages (every FreeSurfer caller gives one)";
    FS_619 = "FS-619", "FreeSurfer", true,
        "writing one field of a surface's vertices into a new volume (MRISwriteIntoVolume given no volume) makes a volume of 1 x 1 x <vertices>, so a surface of two vertices or more is refused with 'nvertices <n> doesn't match' and no volume is given (the diagnostic dx, dy, dz volumes of the surface deformations then crash the program)";
    FS_620 = "FS-620", "FreeSurfer", true,
        "reading a surface's values from a volume (MRISreadValues) at a frame the volume does not have crashes the program (signal 11) instead of printing its 'attempted to read frame' error";
    FS_621 = "FS-621", "FreeSurfer", true,
        "reading a surface's values from a w file (MRISreadValues) with a vertex number outside the surface skips that entry without reading its value, so every later entry is read three bytes out of step (other vertex numbers and values), and its 'vertex index out of range' line prints the previous entry's value";
    FS_622 = "FS-622", "FreeSurfer", true,
        "reading a surface's values (MRISreadValues) from a file name of 1,023 bytes or more: FreeSurfer's copy of the name has no end, so the volume format test reads memory past it (an undefined answer)";
    FS_623 = "FS-623", "FreeSurfer", true,
        "reading a surface's values from a volume (MRISreadValues) whose width x height x depth overflows a 32-bit int to the vertex count writes past the values (a crash or memory corruption)";
    FS_624 = "FS-624", "FreeSurfer", true,
        "reading a surface segmentation (an MGH or NIfTI file of one value per vertex) as an annotation (MRISreadAnnotation) maps its numbers through the first colour table the program used for that, not through the file's own, when an earlier one was used (a second segmentation with another colour table gets the first table's colours)";
    FS_625 = "FS-625", "FreeSurfer", true,
        "reading a surface segmentation as an annotation (MRISreadAnnotation of an MGH or NIfTI file) with a colour table given by the caller frees that table, so a later use of it (another read with it, or the surface's table when it came from it) reads freed memory: a crash or garbage";
    FS_626 = "FS-626", "FreeSurfer", true,
        "the normal-dot and principal-curvature distributions mris_fix_topology learns its retessellation from (mrisComputeNormalDotDistribution, mrisComputePrincipalCurvatureDistributions) accept histograms of too few bins: the normal-dot one divides its bin size by the bin count minus 2 (zero or negative below 3 bins; with one bin its largest dots are counted one past the last bin, outside its counts), a curvature histogram without bins counts every vertex one before its first bin (memory corrupted); every caller passes 100 bins";
    FS_627 = "FS-627", "FreeSurfer", false,
        "the normal-dot distribution of mris_fix_topology (mrisComputeNormalDotDistribution) takes each edge's dot product with the vertex normal as dx nx + dy ny dz nz, a product where the sum dx nx + dy ny + dz nz is meant, so the histogram is not that of the edges' normal components; kept in both modes (measured on 345 defects of 16 recorded hemispheres: the sum finds other patches, not better ones), noted";
    FS_628 = "FS-628", "FreeSurfer", true,
        "the principal-curvature distribution of mris_fix_topology (mrisComputePrincipalCurvatureDistributions) floors and normalises the first 100 x 100 voxels of its k1-k2 volume whatever the volume's size: a larger volume keeps its other voxels as raw counts outside the normalisation, and a smaller one, or one not of floats, is read and written outside its voxels (every caller passes 100 x 100 floats)";
    FS_629 = "FS-629", "FreeSurfer", true,
        "moving a surface to Talairach space (MRIStalairachTransform) crashes the program for a surface that has a Talairach transform but no surface-RAS-to-Talairach matrix, and writes past the destination's vertices when the destination surface has fewer vertices than the source (every caller moves one surface in place)";
    FS_630 = "FS-630", "FreeSurfer", true,
        "the label functions on a surface (LabelMark, LabelMark2, LabelUnmark, LabelArea, LabelFillMarked, and through them LabelErode and LabelDilate) read or write outside the surface's vertices for a label point that names no vertex (-1, a volume label's points) or a vertex beyond the surface's, and outside the label's vertex index table when it is shorter than the surface";
    FS_631 = "FS-631", "FreeSurfer", true,
        "dilating a label on a surface (LabelDilate) writes its new points past the label's places when the label is full and its growth by half does not enlarge it: a label without places (half of nothing is nothing), which gains points when a ripped vertex keeps a mark (the marks' clearing skips ripped vertices), or a growth beyond the 2^26 places larmorx allocates (FS-426)";
    FS_632 = "FS-632", "FreeSurfer", true,
        "inverting a label on a surface (MRISlabelInvert, and LabelRemoveHolesSurf through it) crashes the program when the label has a point beyond the surface's vertices (its mask is refused and then read)";
    FS_633 = "FS-633", "FreeSurfer", true,
        "writing a surface's area error as a value file (MRISwriteAreaErrorToValFile) takes each vertex's original area from the surface's first faces (as many as the vertex has) instead of from the vertex's own faces, so the values written are not the vertices' area errors";
    FS_634 = "FS-634", "FreeSurfer", true,
        "writing a surface's area error as a value file (MRISwriteAreaErrorToValFile) reads the face-normal cache past the surface's faces for a vertex that lists more faces than the surface has (a face listed twice): a crash or another array's data";
    FS_901 = "FS-901", "FreeSurfer", true,
        "growing a cluster on a surface (sclustMapSurfClusters, sclustGrowSurfCluster, sclustGrowByDist; mri_surfcluster, mri_glmfit's simulations, label hole and island removal, mris_remove_intersection's hole filling, mri_fieldsign) crashes the program (a stack overflow, signal 11) when the cluster is large enough: its growth's path through the vertices passes what the program's 8 MiB stack holds (about 104,000 vertices; a whole hemisphere's cluster on a surface of 120,000 to 150,000 vertices goes 71,000 to 87,000 deep, so high-resolution surfaces of more than about 175,000 vertices crash)";
    FS_902 = "FS-902", "FreeSurfer", true,
        "removing a surface label's islands (LabelRemoveIslandsSurf; also its hole removal, LabelRemoveHolesSurf, and both, LabelRemoveHolesAndIslandsSurf; mri_label2label --annot-fill-holes) crashes the program for a label without points, and so the hole removal for a label that covers every vertex of the surface";
    FS_903 = "FS-903", "FreeSurfer", true,
        "the surface cluster functions (the cluster summary, the renumbering after sorting, the clusterwise-p pruning and its map of values, the cluster annotation, the cluster growths' seeds) read or write outside their arrays for a vertex whose cluster number is negative or beyond the cluster list, or for a seed that is not one of the surface's vertices; every caller gives the numbers the cluster growth made";
    FS_904 = "FS-904", "FreeSurfer", true,
        "pruning surface clusters by their clusterwise p-value (sclustPruneByCWPval; mri_surfcluster --cwpvalthresh) writes past its renumbering table for more than 10,000 clusters: memory corrupted";
    FS_905 = "FS-905", "FreeSurfer", true,
        "pruning surface clusters by their clusterwise p-value (sclustPruneByCWPval) neither keeps nor removes a cluster whose p-value is NaN: the cluster is left out of the list, but its vertices keep their values and get a cluster number from memory never written";
    FS_906 = "FS-906", "FreeSurfer", true,
        "saving surface clusters as a point set (sclustSaveAsPointSet; mri_surfcluster --pointset) crashes the program when the file cannot be created";
    FS_907 = "FS-907", "FreeSurfer", true,
        "growing a cluster by distance (sclustGrowByDist) continued by a later call reads the earlier call's seed vertex, which may belong to a surface already freed or with fewer vertices; every caller starts each growth anew";
    FS_908 = "FS-908", "FreeSurfer", true,
        "importing a surface's values or curvatures from a vector or a matrix column (MRISimportValVector, MRISimportCurvatureVector, MRISimportValFromMatrixColumn) reads outside the vector or the matrix when it holds fewer values than the surface has vertices, or for a column the matrix does not have; every caller passes one value per vertex";
    FS_909 = "FS-909", "FreeSurfer", true,
        "the surface hash table of faces (mrisMarkIntersections, the intersection removal of mris_fix_topology, mris_place_surface, mris_remesh and mris_remove_intersection, the self-intersection tests) given a resolution that is not above 0, or a surface coordinate that is not finite or so far from the origin that its voxel number passes the int range, stores the faces in the table's first bucket and looks them up nowhere: intersections are missed without a word; a closest-vertex or closest-face search from a point that is not finite or that far finds nothing";
    FS_910 = "FS-910", "FreeSurfer", true,
        "the surface hash table of faces misses every intersection of faces more than 1,000 voxels from the origin along an axis (1,000 mm at its default resolution of 1 mm): such faces are stored at the table's edge but looked for beyond it";
    FS_911 = "FS-911", "FreeSurfer", true,
        "the surface hash table of faces lists a face that touches more than 10,000 of its voxels in the first 10,000 only, with two error messages (complete list too big!) for each voxel left out, so intersections with the rest of the face are missed";
    FS_912 = "FS-912", "FreeSurfer", true,
        "the surface hash table's intersection test ends the program (MHT_MAX_FACES exceeded!, exit status 1) when more than 10,000 faces lie in the voxels of the face tested";
    FS_913 = "FS-913", "FreeSurfer", true,
        "the surface hash table of faces runs for hours on a face whose sampling takes hundreds of millions of steps (a corner that is not finite next to finite ones, a face kilometres across), printing two error messages for each voxel past the 10,000th";
    FS_914 = "FS-914", "FreeSurfer", false,
        "the hole counts printed when holes are filled are not the number of holes: marking a surface's intersections with hole filling (mrisMarkIntersections, mris_remove_intersection --fill-holes) prints Found N holes counting the unmarked region around the holes as one, and MRISfillHoles prints found -1 holes when no vertex is below its threshold";
    FS_915 = "FS-915", "FreeSurfer", true,
        "filling the holes of a surface map (MRISfillHoles, and the hinge removal's hole filling through MRISmarkEdge) treats a vertex whose value equals the threshold, or is NaN, as neither in the map nor in a hole: it stays out of the map even inside a hole, and it separates the holes around it";
    FS_916 = "FS-916", "FreeSurfer", false,
        "marking a surface's intersections (mrisMarkIntersections) leaves the marks of ripped vertices as they were, and its hole filling counts a ripped vertex as marked or not by that old mark; the programs' surfaces have no ripped vertices there";
    FS_917 = "FS-917", "FreeSurfer", true,
        "ripping a surface's vertices by a label (MRISripLabel, MRISripNotLabel: mris_place_surface's label option) writes outside the surface's vertices for a label point that names no vertex (-1, a volume label's points) or a vertex beyond the surface's";
    FS_978 = "FS-978", "FreeSurfer", true,
        "the mode filter of a surface's annotations (MRISmodeFilterAnnotations, mris_ca_label) filters through the program's annotation table, which it sets from the surface's colour table only when the program has none and only after it has sized its counts: a surface whose annotations come from its own colour table is filtered through another table (the default table file's, or one the program used before), and when the program has no table and the default file cannot be read the filter changes nothing but the annotations it does not know (mris_ca_label sets the table from the same colour table first, so its results are not changed)";
    FS_979 = "FS-979", "FreeSurfer", true,
        "in FS-978's second case (no annotation table and no default table file), the mode filter of a surface's annotations counts every annotation of the surface's colour table outside its counts of one entry: memory is corrupted and the program may crash";
    FS_980 = "FS-980", "FreeSurfer", true,
        "the vector registration's value setters (MRISsetCurvaturesToValues, MRISsetCurvaturesToOrigValues, MRISsetOrigValuesToCurvatures, MRISsetOrigValuesToValues, MRISsetValuesToCurvatures) read or write outside a vertex's value arrays for a field number outside them";
    FS_981 = "FS-981", "FreeSurfer", true,
        "the vector registration's value setters crash the program for an unripped vertex that has no value arrays";
    FS_982 = "FS-982", "FreeSurfer", true,
        "dilating a vertex to a target sum (MRISdilateVertexToSum, mri_binarize --dilate-vertex-sum) counts the vertices of all its passes together, so it reports the target as not possible once its passes together have counted as many vertices as the surface has, though the last pass's disk holds fewer (a disk of a few hundred vertices on a whole hemisphere is still found; on a small surface the dilation stops early); when the vertex's part of the surface is used up before the target is reached it goes on with a pass for every vertex it counted, each pass over the whole part";
    FS_983 = "FS-983", "FreeSurfer", true,
        "dilating a vertex to a target sum (MRISdilateVertexToSum) with a target that needs no pass (not above 0 with a measure given, or not a number) builds its mask from hop lists of no hops: the program crashes";
    FS_984 = "FS-984", "FreeSurfer", true,
        "ripping a surface's unknown vertices (MRISripUnknown: mri_gtmpvc's surfaces) and the confined dilation of a surface mask with an annotation to stay in (MRISdilateConfined), for a surface without a colour table, decide each vertex by a colour-table index the program never computed (memory contents): the vertices ripped or dilated are arbitrary";
    FS_985 = "FS-985", "FreeSurfer", true,
        "the confined dilation of a surface mask with a new annotation (MRISdilateConfined) and the label of an annotation (MRISannotation_to_label: mris_hausdorff_dist) take the annotation of a colour-table index the table does not hold (no table, an index outside it or an empty place) from memory never written: the dilated vertices get an arbitrary annotation, and the label holds the vertices of an arbitrary one (or the program crashes)";
    FS_986 = "FS-986", "FreeSurfer", true,
        "removing a surface's ripped vertices from its lists (MRISremoveRipped: MRISreadPatch, mris_flatten, the label rips of mri_surf2surf and others) never updates the neighbour lists of the vertices that are kept: they keep the ripped vertices, and their distances, among their neighbours";
    FS_987 = "FS-987", "FreeSurfer", true,
        "renumbering a surface without its ripped faces and vertices (MRISrenumberRemovingRippedFacesAndVertices: mris_inflate's tearing) pairs each vertex's kept faces after a removed one with the vertex's place in the face before: the vertex's place in its faces is wrong from there";
    FS_988 = "FS-988", "FreeSurfer", true,
        "renumbering a surface without its ripped faces and vertices gives each kept vertex that moves the neighbour and face lists of the vertex that had its new number before (filtered by the rip flags of the moved vertices, a neighbour ripped with a flag other than 1 kept as -1): the renumbered surface's topology is wrong";
    FS_989 = "FS-989", "FreeSurfer", false,
        "removing an edge or a triangle link of a surface (MRISremoveTriangleLinks for quadrangle surfaces, the edge and link removals) leaves the counts of the 2- and 3-hop neighbours as they were, and removing an edge also the count of neighbours in use, so the last immediate neighbour is counted again after them; FreeSurfer's programs remove the links of quadrangle surfaces at one hop, where only the immediate counts are read";
    FS_990 = "FS-990", "FreeSurfer", false,
        "removing a link between two vertices (the tearing of mris_inflate and mris_flatten) rips the faces that hold both but removes no other link of those faces, so a link no face holds any more stays; removing a face removes a link that a face of the other direction still holds";
    FS_991 = "FS-991", "FreeSurfer", true,
        "the surface check of mris_topo_fixer (MRISisSurfaceValid) starts each vertex's corner check from its first neighbour, also for a vertex without neighbours: it marks a vertex named by memory never written, or crashes for a vertex without a neighbour list";
    FS_992 = "FS-992", "FreeSurfer", true,
        "removing a neighbour from a vertex's lists when the vertex has fewer neighbours in use than the neighbour's place (a neighbourhood size of 0) moves a negative count of entries: the memory around the vertex's list is overwritten (other vertices' lists corrupted) or the program crashes";
    FS_993 = "FS-993", "FreeSurfer", true,
        "the neighbours of a vertex in order around it (MRISgetSpatOrderedNeighbors: mris_skeletonize) read memory never written for a vertex without faces, and past a face's three vertices for a vertex its first face does not hold";
    FS_994 = "FS-994", "FreeSurfer", true,
        "renumbering a surface without its ripped faces and vertices copies each moved face's normal matrices and each moved vertex's user data without moving them: two places share them, and releasing the surface releases them twice";
    FS_995 = "FS-995", "FreeSurfer", true,
        "renumbering a surface without its ripped faces and vertices, when unripped faces hold ripped vertices or vertices have neighbours ripped with a flag other than 1, writes the vertex number -1 into those faces and neighbour lists: the program's later reads of them go outside the surface's vertices (memory contents or a crash)";
    FS_996 = "FS-996", "FreeSurfer", true,
        "the soap-bubble smoothing of a surface's positions (MRISsoapBubbleVertexPositions: mris_fix_topology, mris_make_surfaces, mris_smooth; the weighted one) reads the diagnostic vertex (Gdiag_no) before each pass without checking that the surface has it: a diagnostic vertex beyond the surface's vertices reads memory outside them (its report printed from there, or a crash)";
    FS_997 = "FS-997", "FreeSurfer", false,
        "the closest-vertex search of the surface hash table within one voxel (MHTfindClosestVertexNoXYZ: mri_surf2volseg, mri_vol2surf, mri_label2label, mris_ca_label, mris_place_surface, mris_register) returns no vertex (-1, at 1000 mm) for a point with no vertex within one voxel of the table, although its description promises a full search then; the programs take that answer as far from the surface, so it is kept";
    FS_998 = "FS-998", "FreeSurfer", true,
        "a closest-vertex search of the surface hash table on a table of faces (MHTfindClosestVertexGeneric, MHTfindClosestVertexNo2, MHTfindClosestVertex2, MHTfindClosestVertexSet2, MHTfindClosestVertexInTable), or a closest-face search on a table of vertices (MHTfindClosestFaceGeneric), is not refused: the face numbers are read as vertex numbers (or the other way round), and those beyond the surface's vertices (faces) read memory outside them";
    FS_576 = "FS-576", "FreeSurfer", true,
        "a closest search of the surface hash table on a table of the other kind (FS-998) reads, for a face number beyond the surface's vertices (or a vertex number beyond its faces), memory outside the surface's vertices (faces): its answer depends on memory contents, or the program crashes";
    FS_999 = "FS-999", "FreeSurfer", true,
        "the closest-vertex and closest-face searches of the surface hash table look for nothing beyond the table (1,000 of its voxels from the origin), although a vertex or face beyond the table is stored at its edge: a point at such a vertex does not find it";
    FS_1001 = "FS-1001", "FreeSurfer", true,
        "projecting a surface of the pial status back onto its pial positions (the surface deformation's projection step) crashes the program when the surface carries no face table, or when a vertex has no face within 1,000 mm (a vertex at NaN, a table without faces)";
    FS_1002 = "FS-1002", "FreeSurfer", true,
        "flattening a patch (MRISflattenPatch: mris_flatten) with DIAG_SHOW reports the diagnostic vertex (Gdiag_no) without checking that the surface has it: beyond the surface's vertices it reads memory outside them (a report printed from there, or a crash)";
    FS_1003 = "FS-1003", "FreeSurfer", true,
        "the flattening's report of the diagnostic vertex prints that vertex's original area on every neighbour's line instead of the neighbour's own";
    FS_1004 = "FS-1004", "FreeSurfer", true,
        "flattening a patch (MRISflattenPatch: mris_flatten) whose vertex normals sum to zero turns every unripped vertex's position into NaN";
    FS_1005 = "FS-1005", "FreeSurfer", true,
        "flattening a patch (MRISflattenPatch: mris_flatten) with DIAG_SHOW and a diagnostic vertex (Gdiag_no) that has neighbours crashes the program when the surface holds no vertex distances";
    FS_1006 = "FS-1006", "FreeSurfer", true,
        "reading a patch from a GIFTI file name (MRISreadPatch, MRISreadPatchNoRemove: mris_convert, mri_surf2surf, mris_curvature and other programs given a patch) reads the file as a new surface that it never returns: the program's surface is left whole (not a patch) and the read reports success; a GIFTI file that cannot be read crashes the program";
    FS_1007 = "FS-1007", "FreeSurfer", true,
        "reading an ASCII patch file (MRISreadPatch, MRISreadPatchNoRemove) that holds no line but comments and blank lines crashes the program";
    FS_1008 = "FS-1008", "FreeSurfer", true,
        "reading an ASCII patch file (MRISreadPatch, MRISreadPatchNoRemove) whose point line holds no vertex number, or whose coordinate line holds fewer than three numbers, silently takes the previous point's vertex number or coordinates for the missing values";
    FS_1009 = "FS-1009", "FreeSurfer", false,
        "the patch readers' messages (MRISreadPatch, MRISreadPatchNoRemove) print a bad vertex number of a patch file one below the file's (zero-based), and a label or volume vertex number equal to the surface's vertex count as greater than it; the messages are kept";
    FS_1010 = "FS-1010", "FreeSurfer", true,
        "reading an ASCII patch file (MRISreadPatch, MRISreadPatchNoRemove) whose first line holds no vertex count, or whose first point holds no vertex number or fewer than three coordinates, uses memory the program never wrote for the missing values";
    FS_1011 = "FS-1011", "FreeSurfer", true,
        "sampling a surface's coordinates at a point through its canonical (spherical) positions (MRISsampleFaceCoordsCanonical and the sampled energies of the surface deformation: mris_expand, mris_inflate, mris_place_surface, mris_register, mris_sphere) crashes the program when the point has no face within 1,000 mm (a point that is not finite, a face table without faces)";
    FS_1012 = "FS-1012", "FreeSurfer", true,
        "the sampled spring and parallel energies of the surface deformation (mris_expand, mris_register, mris_sphere, mris_place_surface) sample a face whose number is outside the surface's faces when no face is found within 1,000 mm, or when a vertex's assigned face is unset (-1) or beyond the faces; the walks through a face table's buckets (the ray along a vertex's normal: mris_expand, mris_sphere; the faces overlapping a face: mris_fix_topology, mris_topo_fixer) given a table of vertices read its vertex numbers as faces: they read memory outside the faces (memory contents or a crash)";
    FS_1013 = "FS-1013", "FreeSurfer", true,
        "finding the faces that overlap a face (mris_fix_topology, mris_topo_fixer) walks the face's bounding box in half-millimetre steps: a face kilometres across, or with a coordinate that is infinite, runs for hours or never ends";
    FS_1014 = "FS-1014", "FreeSurfer", true,
        "mri_normalize's removal of white-matter outliers (with -aseg, and with -L's longitudinal control points) reads the white-matter intensity peak from memory outside its histogram when the control volume holds no control point: the threshold is memory contents (0 with the C library's usual heap)";
    FS_1015 = "FS-1015", "FreeSurfer", true,
        "mri_normalize -T2 with -surface walks from each control point along the distance map's gradient in steps of half a voxel's size: an input volume whose voxel size is 0 or not a number never ends that walk when it meets no edge";
    FS_1016 = "FS-1016", "FreeSurfer", true,
        "mri_normalize given an option with fewer arguments than it takes (the option last on the command line) crashes when the missing argument is a number or a file it opens (-sigma, -seed, -atlas, -label, ...), and for an option of two or three arguments given none takes the missing ones after the first from the process's environment (printed, or read as numbers)";
    FS_1017 = "FS-1017", "FreeSurfer", true,
        "mri_normalize crashes when a step it relies on gives no volume: -conform's conforming or a resampling of -aseg's or -renorm's volume that fails, -mask_orig's volume that cannot be read, -no1d with -surface_interior after a one-dimensional normalisation that failed, or -r and -l without their volume names";
    FS_1018 = "FS-1018", "FreeSurfer", true,
        "mri_binarize --match (and its preset lists: --wm, --gm, --ventricles, ...) on more than one thread (--threads above 1, or OMP_NUM_THREADS above 1 or unset) shares one counter of the match values between its threads: voxels can be matched or missed at random";
    FS_1019 = "FS-1019", "FreeSurfer", true,
        "mri_binarize --rmax prints `Setting max thresh to` with the minimum threshold instead of the maximum it sets";
    FS_1020 = "FS-1020", "FreeSurfer", true,
        "mri_binarize --fdr goes on when no false-discovery-rate threshold can be computed (an input that is not float, no voxel in the mask or of the sign asked for): it prints and thresholds with a number it never set (memory contents)";
    FS_1021 = "FS-1021", "FreeSurfer", true,
        "mri_binarize --fix-vol-topo crashes when the binarised volume is already topologically correct (its surface's Euler number is 2): the volume it then writes has been freed";
    FS_1022 = "FS-1022", "FreeSurfer", true,
        "mri_binarize --fix-vol-topo can remove the binarised volume's first voxel (in column, row, slice order) while it erodes the filled volume back: every other voxel of the binarisation is kept, as the fix intends";
    FS_1023 = "FS-1023", "FreeSurfer", true,
        "mri_binarize keeps at most 1,000 match values, replacements and nearest-neighbour replacements: more (--match-ctab with FreeSurfer's whole colour table, long --match lists) are written over its other settings: other options change, or the program crashes";
    FS_1024 = "FS-1024", "FreeSurfer", true,
        "mri_binarize --dilate-vertex with fewer than four arguments prints the usage line of --dilate-vertex-sum";
    FS_1025 = "FS-1025", "FreeSurfer", true,
        "mri_binarize crashes when a step gives no volume and the program goes on with it: --remove-islands or --fill-holes with a binary value of 0 (--inv, --gm, --binval 0), --fix-vol-topo after more dilations than it allows (a binarisation without any voxel)";
    FS_1026 = "FS-1026", "FreeSurfer", true,
        "mri_binarize --crop-around-ras, --dilate-vertex(-sum) and --match-ctab take a number that cannot be read (the centre, the field of view, a value kept or left out, the vertex, the radius or target) from memory contents";
    FS_1027 = "FS-1027", "FreeSurfer", true,
        "mri_binarize --surf and --fix-vol-topo keep about 1.25 GB of address space per tessellation of the volume that they never release: --fix-vol-topo, which tessellates at each of its steps, ends after some tens to hundreds of steps (the address space or the memory limit decides) with `Cannot calloc()` and exit status 0 without writing anything, or with a crash";
    FS_1101 = "FS-1101", "FreeSurfer", true,
        "mri_segstats cuts a file name it builds of 1,000 bytes or more (eTIV's talairach.xfm or --talxfm's transform, --euler's lh.orig.nofix) at 999 bytes and prints `main: Truncation on line <n>` on standard error: the shorter name is then read; larmorx reads the whole name";
    FS_1102 = "FS-1102", "FreeSurfer", true,
        "mri_segstats writes a file name of 1,000 bytes or more that it builds from the subjects' folder or FREESURFER_HOME (--annot, --slabel, --euler's rh.orig.nofix, the ribbon, --ctab-default; --qa-stats's names of 4,000 bytes or more) past the memory it sets aside for it (undefined behaviour); larmorx uses the whole name";
    FS_1103 = "FS-1103", "FreeSurfer", true,
        "mri_segstats --mul, --div and --rescale-by-seg (its target mean or an id) take a number that cannot be read from memory contents";
    FS_1104 = "FS-1104", "FreeSurfer", true,
        "mri_segstats --vox with one or two numbers reads past the command line and crashes";
    FS_1105 = "FS-1105", "FreeSurfer", true,
        "mri_segstats --annot and --xfm2etiv with too few arguments say that they need 1 argument (they need 3 and 2)";
    FS_1106 = "FS-1106", "FreeSurfer", true,
        "mri_segstats --mask writes the mask's frame (--maskframe) on the summary file's MaskInvert line instead of whether the mask was inverted (--maskinvert)";
    FS_1107 = "FS-1107", "FreeSurfer", true,
        "mri_segstats --gtm-default-seg-merge-choroid leaves out the default merge list's last two replacements, 62 and 80 into 0 (the right vessel and the non-white-matter hypointensities), as if they were the choroid plexus's, which the list no longer holds: those two labels stay unmerged";
    FS_1108 = "FS-1108", "FreeSurfer", true,
        "mri_segstats --replace-file after other replacements (--replace, --gtm-default-seg-merge) counts the earlier ones twice: it prints their total as the number it read, accepts a file of none, and adds as many replacements of 0 into 0 (or of what --gtm-default-seg-merge-choroid left out)";
    FS_1109 = "FS-1109", "FreeSurfer", true,
        "mri_segstats keeps at most 1,000 ids (--id), excluded ids (--exclude, --excl-ctxgmwm) and replacements (--replace, --replace-file, --gtm-default-seg-merge): more are written over its other settings (undefined behaviour)";
    FS_1110 = "FS-1110", "FreeSurfer", true,
        "mri_segstats --slabel reports segmentation 0 (the surface's vertices outside the label) though it is meant to exclude it: the summary lists it and its ExcludeSegId line names no id";
    FS_1111 = "FS-1111", "FreeSurfer", true,
        "mri_segstats crashes when a file it writes cannot be opened: --ctab-out, --sfavg and --qa-stats's file";
    FS_1112 = "FS-1112", "FreeSurfer", true,
        "mri_segstats --qa-stats crashes when the subject's aparc+aseg.mgz or norm.mgz cannot be read";
    FS_1113 = "FS-1113", "FreeSurfer", true,
        "mri_segstats aborts (std::logic_error) where it reads the brain volume statistics without a subject's name or SUBJECTS_DIR: the surface volumes or --brain-vol-from-seg without --subject (when (null)/(null)/mri/ribbon.mgz exists), --qa-stats without SUBJECTS_DIR";
    FS_1114 = "FS-1114", "FreeSurfer", true,
        "mri_segstats --annot of an annotation without a colour table crashes";
    FS_1115 = "FS-1115", "FreeSurfer", true,
        "mri_segstats crashes when a step gives no volume and the program goes on with it: --seg-from-input with an input whose header cannot be read";
    FS_1116 = "FS-1116", "FreeSurfer", true,
        "mri_segstats --id with a colour table: an id outside the table given first is accepted or refused by memory contents; larmorx refuses it (ERROR: cannot find seg id)";
    FS_1117 = "FS-1117", "FreeSurfer", true,
        "mri_segstats --ctab-gca writes a GCA label of 1,000 or more past the list it marks labels in (undefined behaviour), and crashes on a label that FreeSurferColorLUT.txt does not hold; larmorx keeps every label and ends with an error for one the table lacks";
    FS_1118 = "FS-1118", "FreeSurfer", true,
        "mri_segstats --id with a colour table: an id outside the table after other ids is accepted or refused by the answer for the id before it (an accepted one is reported with an empty name and colour); larmorx refuses it (ERROR: cannot find seg id)";
    FS_1119 = "FS-1119", "FreeSurfer", true,
        "mris_calc ends with a buffer-overflow abort (signal 6) where a name or a message built from one passes 65,535 bytes (the output or label name, an input name that is no file, the type and write messages); larmorx uses the name whole";
    FS_1120 = "FS-1120", "FreeSurfer", true,
        "mris_calc ends with status 0 when its output (volume, curvature, ascii or statistic file) cannot be written, after a [ error ] mark, an ERROR or Write error line, or nothing at all; larmorx ends with could not establish write access (status 252)";
    FS_1121 = "FS-1121", "FreeSurfer", true,
        "mris_calc combines two volumes of other dimensions holding as many values value by value in its packing order and writes the second volume's dimensions; larmorx refuses them with the size mismatch (status 10)";
    FS_1122 = "FS-1122", "FreeSurfer", true,
        "mris_calc with an operation of two values (add, mul, set, masked, ...) and no second input crashes (signal 11); larmorx ends with a message (status 10)";
    FS_1123 = "FS-1123", "FreeSurfer", true,
        "mris_calc with an option that takes a value (-o, -l, --verbosity, threads) given last crashes (signal 11); larmorx ends with a message (status 1)";
    FS_1124 = "FS-1124", "FreeSurfer", true,
        "mris_calc threads (nthreads) with a value that is no number prints a thread count from memory never written (measured 0); larmorx prints 0";
    FS_1125 = "FS-1125", "FreeSurfer", true,
        "mris_calc --label with a point whose vertex number is outside input 1's values writes outside its mask (memory corruption; such points never count); larmorx refuses the label (status 10)";
    FS_1126 = "FS-1126", "FreeSurfer", true,
        "mris_calc prints the index of the minimum and the negative, zero and positive counts through a float, and keeps a label's indices as floats: beyond 16,777,216 values they are rounded (a label's values then land at a rounded index); larmorx keeps them exact";
    FS_1127 = "FS-1127", "FreeSurfer", true,
        "mri_make_uchar given only an input volume and a transform (no output name) converts the whole volume, then crashes writing it (signal 11; what it printed to a file or pipe is lost): larmorx prints the usage and ends with status 1 before reading anything";
    FS_1128 = "FS-1128", "FreeSurfer", true,
        "mri_make_uchar's -f, -w or -r given as the last argument, without its value, crashes (signal 11): larmorx prints the usage and ends with status 1, as for -h and -v given last";
    FS_1129 = "FS-1129", "FreeSurfer", true,
        "mri_make_uchar ends with status 0 when its output volume, the ball volume of -v or the histogram file of -h cannot be written: larmorx ends with status 1 after the writer's messages";
    FS_1130 = "FS-1130", "FreeSurfer", true,
        "mri_make_uchar given a volume whose slices are not coronal prints the error 'MRIvoxelToTalairachVoxel: unsupported slice direction' (after the last system error's message) once for every voxel, although the point it fails to compute is never used and the result is right: larmorx prints none";
    FS_1131 = "FS-1131", "FreeSurfer", true,
        "mri_make_uchar whose ball around the Talairach origin gives both percentiles in histogram bins of one value (no voxel in the ball, one intensity in it) or whose percentile is not a number divides by zero: its intensity line is not finite and it writes a volume of zeros with status 0: larmorx ends with an error (status 1) and writes no output";
    FS_1132 = "FS-1132", "FreeSurfer", true,
        "mri_mask given an option that takes numbers or a file (-dilate, -erode, -T, -threshold, -crop-to-fov, -crop-to-fov-mm, -BB, -crop-crs, -BBM, -BBMM, -BBEQ, -transfer, -oval, -lta_src, -lta_dst, -DEBUG_VOXEL, -bgnoise) as its last arguments, without all its values, reads past its arguments and crashes (signal 11): larmorx prints that the option needs its values and the help, status 1";
    FS_1133 = "FS-1133", "FreeSurfer", true,
        "mri_mask -BBEQ whose bounding box cannot be made square with an odd number of slices (its columns more than the volume's rows, its rows more than the volume's columns, or an even number of slices spanning the whole depth from the first) prints its ERROR line and crashes (signal 11; what it printed to a file or pipe is lost): larmorx ends with an error, status 1";
    FS_1134 = "FS-1134", "FreeSurfer", true,
        "mri_mask -xform with a transform file of several transforms that do not chain (each one's source or destination the previous one's destination) prints 'ERROR: LTAreduce(): LTs <n> and <n+1> do not match' and crashes (signal 11): larmorx ends with an error, status 1";
    FS_1135 = "FS-1135", "FreeSurfer", true,
        "mri_mask -xform with a transform that inverts but whose voxel-to-voxel form for the two volumes is singular in single precision prints 'MRIlinearTransform: xform is singular' and goes on without a mask: it crashes (signal 11) with -T, -threshold, -invert, -samseg, -lh, -rh, the crops or -dilate, else ends with 'must have a valid MRI (src)' (status 252): larmorx ends with an error at once, status 1";
    FS_1201 = "FS-1201", "FreeSurfer", true,
        "mri_cc on an aseg whose hemispheres' white matter spans more than 500 columns between them (a volume about 500 voxels wide or more) writes past its table of slices: larmorx ends with an error in both modes";
    FS_1202 = "FS-1202", "FreeSurfer", true,
        "mri_cc removing the fornix from a sagittal slice in which it finds no fornix (it prints 'WARNING: min_x_fornix not set') computes the callosum's maximum thickness from no measurement and can shave callosum voxels of the slice's last columns: larmorx shaves nothing there";
    FS_1203 = "FS-1203", "FreeSurfer", true,
        "mri_cc given an option that takes a value (-sdir, -DEBUG_VOXEL, -aseg, -norm, -lta, -m, -d, -s, -a, -o, -t) as its last argument, without its value, reads past its arguments and crashes (signal 11): larmorx prints that the option needs its values and the help, status 1";
    FS_1204 = "FS-1204", "FreeSurfer", true,
        "mri_cc ends with status 0 when its output aseg, the transform of -lta or (with -a 0) cc_org.mgz cannot be written: larmorx ends with status 1 after the writer's messages";
    FS_1205 = "FS-1205", "FreeSurfer", true,
        "mri_cc -a 0 (the white-matter path) whose mri/wm does not read (it is not there, or it is a file whose format is not found without a suffix: recon-all writes wm.mgz) goes on and crashes (signal 11) once its Talairach transform is read: larmorx ends with 'could not read white matter volume from <file>', the status of a missing input";
    FS_1206 = "FS-1206", "FreeSurfer", true,
        "mri_cc -a 0 on voxels smaller than 0.5 mm makes more sagittal slices than its tables hold (42) and writes past them: larmorx ends with an error in both modes";
    FS_1207 = "FS-1207", "FreeSurfer", true,
        "mri_cc -a 0 on voxels larger than 1.3125 mm makes fewer sagittal slices (fewer than 17) than its choice of the midline reads, and reads areas it never computed (memory contents): larmorx reads them as 0 in both modes, with a notice";
    FS_1208 = "FS-1208", "FreeSurfer", true,
        "mri_cc -a 0's cut of the fornix compares the width of its first row with that of the row before it, which it never measured (memory contents): larmorx takes that width as 0 in both modes, with a notice";
    FS_1209 = "FS-1209", "FreeSurfer", true,
        "mri_cc -a 0 on a volume taller than 258 voxels or of more than 257 slices never ends (the cut of the fornix searches its sagittal slices only up to voxel 256): larmorx ends with an error in both modes";
    FS_1211 = "FS-1211", "FreeSurfer", true,
        "mri_cc -d with more than 50 divisions crashes (signal 11) in its own error message, which reads the count as text, and loses the messages before it: larmorx prints 'too many CC divisions specified (max = 50)', the status of an unsupported request";
    FS_1212 = "FS-1212", "FreeSurfer", true,
        "mri_cc given a name of 1,024 bytes or more (-sdir, -aseg, -norm, -lta, -o, or SUBJECTS_DIR) aborts in its checked copy into a 1,024-byte buffer (*** buffer overflow detected ***, signal 6) and loses its messages: larmorx keeps the name whole";
    FS_1213 = "FS-1213", "FreeSurfer", true,
        "mri_cc -d 0 or a negative count counts each callosum voxel into the element before its table of divisions (memory outside it) and labels the whole callosum with one label: larmorx refuses such a count by default";
    FS_1214 = "FS-1214", "FreeSurfer", true,
        "mri_cc's volume measurement file (written only with the diagnostic flags DIAG_WRITE and DIAG_VERBOSE) prints five divisions; with fewer than five (-d 1 to 4) it prints counts it never made (memory contents): larmorx prints 0 for them in both modes, with a notice";
    FS_1215 = "FS-1215", "FreeSurfer", true,
        "mri_cc -t with a half thickness that takes the callosum's slab past the volume's last column reads other voxels of the volume as the slab's (the next rows') and, further out, memory past the volume, where it crashes (a large -t: signal 11): larmorx refuses such a thickness by default";
    FS_1216 = "FS-1216", "FreeSurfer", true,
        "mri_segment -polvlen with more than 200 positions along a voxel's normal (a length above 24.75; a position every 0.25) writes past FreeSurfer's tables at the first ambiguous voxel it does not decide at the centre (memory corruption): larmorx refuses such a length by default and, with reproduce, ends with an error where FreeSurfer writes past them";
    FS_1217 = "FS-1217", "FreeSurfer", true,
        "mri_segment -polvwsize even or negative (from -16 to 16) takes each plane's median from more values than it samples, the rest memory contents: larmorx refuses such a window by default; with reproduce the values never sampled are read as 0";
    FS_1218 = "FS-1218", "FreeSurfer", true,
        "mri_segment -polvwsize of 17 or more (or -17 or less) writes or reads past FreeSurfer's table of a plane's 256 values at the first ambiguous voxel: larmorx refuses such a window by default and, with reproduce, ends with an error there";
    FS_1219 = "FS-1219", "FreeSurfer", true,
        "mri_segment given an option that takes values (-slope, -pslope, -nslope, -debug_voxel, -ghi, -glo, -wlo, -wm_low_factor, -whi, -nseg, -thicken, -seg, -polvwsize, -min-wm-mask, -polvlen, -wsizemm, -diagno, -n, -t, -p, -x, -w and the other options of those first letters) as its last arguments, without all its values, reads past its arguments and crashes (signal 11): larmorx prints that the option needs its values and the help, status 1";
    FS_1220 = "FS-1220", "FreeSurfer", true,
        "mri_segment -b <sigma> (any option starting with b) takes the sigma of the smoothing before the removal of voxels of the wrong direction from the option's own name (0) instead of its value: larmorx uses the value";
    FS_1221 = "FS-1221", "FreeSurfer", true,
        "mri_segment -seg <aseg> Qwm Qctx NdilWM NdilCtx reads aseg.presurf.mgz of the working folder whatever name it is given (it prints the name given): larmorx reads the named file";
    FS_1222 = "FS-1222", "FreeSurfer", true,
        "mri_segment -seg with an aseg whose dimensions differ from the input's reads the two volumes at each other's voxels (other voxels, memory outside them): larmorx ends with an error in both modes";
    FS_1223 = "FS-1223", "FreeSurfer", true,
        "mri_segment -min-wm-mask with a mask whose dimensions differ from the input's labels the input's voxels in the mask (past its voxels when it is smaller: memory corruption): larmorx ends with an error in both modes";
    FS_1224 = "FS-1224", "FreeSurfer", false,
        "mri_segment -min-wm-mask does not change the segmentation: FreeSurfer sets every voxel of the mask to 1 and then writes its first labels over it, so the mask's contents are never used (kept: the option has no effect, as in FreeSurfer)";
    FS_1225 = "FS-1225", "FreeSurfer", true,
        "mri_segment -min-wm-mask with a mask that is not a volume of bytes reads and writes the labels written into it byte by byte (other voxels' bytes): larmorx does not use the mask by default (it has no effect, FS-1224); with reproduce the labels are read and written as FreeSurfer does";
    FS_1226 = "FS-1226", "FreeSurfer", true,
        "mri_segment ends with status 0 when its output cannot be written: larmorx ends with status 1 after the writer's messages";
    FS_1227 = "FS-1227", "FreeSurfer", true,
        "mri_segment -fillv on a volume in which it finds no ventricle (no segment of 100 voxels or more over 7 slices or more) crashes (signal 11): larmorx adds no ventricle";
    FS_1228 = "FS-1228", "FreeSurfer", true,
        "mri_segment -fillbg or -fillv on a volume whose slices are not coronal uses Talairach coordinates it never computed (memory contents), after the message MRIvoxelToTalairachVoxel: unsupported slice direction: larmorx refuses such a volume by default; with reproduce the coordinates are 0";
    FS_1229 = "FS-1229", "FreeSurfer", false,
        "mri_segment --VERSION (its own version option, in any case other than --version) prints the placeholder Version: ##version## on standard error and ends: kept";
    FS_1230 = "FS-1230", "FreeSurfer", false,
        "mri_segment -thickenonly (or -thicken with a value above 1) does not thicken: it writes the input with its one-dimensional strands removed (the thickening is switched off in FreeSurfer): kept";
    FS_1231 = "FS-1231", "FreeSurfer", true,
        "mri_segment -seg whose relabelled aseg holds no white matter (it prints ERROR: could not find any WM voxels) goes on with the white matter's statistics 0 and the cortex's taken from memory it never set: larmorx ends with an error by default; with reproduce the cortex's are 0 too";
    FS_1232 = "FS-1232", "FreeSurfer", false,
        "mri_segment -wm_low_factor f sets the bottom of the white matter range to (1 - f) gray_mean + f white_mean without -seg but to f gray_mean + (1 - f) white_mean (its help's formula) with -seg: kept";
    FS_1233 = "FS-1233", "FreeSurfer", true,
        "finding bright voxels outside the white matter (MRIfindBrightNonWM) with a T1 or white-matter volume that is not of bytes (mris_make_surfaces' T1, mris_place_surface's --invol and --wm) reads both, and writes and dilates its labels, as the bytes of the volumes' rows: the labels land on other voxels or are lost (a float T1 never shows a bright voxel); larmorx takes the T1's values as bytes (FS-802) and the white matter's values, and writes the labels (100, 130) in the T1's type";
    FS_1234 = "FS-1234", "FreeSurfer", false,
        "mri_edit_wm_with_aseg's search for paths from the hippocampus, amygdala and inferior lateral ventricle to cortex marks its working volumes, made like the segmentation, through their bytes, and reads them by their bytes on the right and by their values on the left (its region's lateral border is also taken anew for each column, so that trim removes nothing): with a segmentation that is not of bytes (recon-all's aseg.presurf.mgz: int in the classic stream, float in v8) the search finds no path and adds no voxel ('0 voxels added to wm to prevent paths from MTL structures to cortex' on every recorded head); kept: with the segmentation as bytes (the search then runs as written) it adds no voxel on two recorded heads either";
    FS_1236 = "FS-1236", "FreeSurfer", true,
        "mri_edit_wm_with_aseg reads and writes voxels outside the white-matter and T1 volumes (the slice before the first or after the last, a column past a row's end) when the structures it edits touch the volume's border, and walks past its index tables for volumes wider than 500 voxels: memory it does not own; larmorx reads 0 there and writes nowhere (a column past a row's end: FreeSurfer's next or previous row with reproduce, the row's border voxel by default)";
    FS_1237 = "FS-1237", "FreeSurfer", true,
        "mri_edit_wm_with_aseg's second spackling of the hippocampus, for a voxel whose lateral-inferior neighbour at x + 1 is off and brighter, turns on the voxel at x - 1 instead (its other three neighbours are handled as intended); larmorx turns on the x + 1 neighbour";
    FS_1238 = "FS-1238", "FreeSurfer", true,
        "mri_edit_wm_with_aseg -keep-hailvcp lh rh reads its two values but does not take them from the arguments, so they become the input file names (or, when negative, unknown options): the option cannot be used; larmorx takes the two values";
    FS_1239 = "FS-1239", "FreeSurfer", true,
        "mri_edit_wm_with_aseg with an option given without all its values (-fillven, -fix-scm-ha, -fix-scm-ha-only, -fix-ento-wm, -sa-fix-ento-wm, -label-acj, -fix-acj, -sa-fix-acj, -keep-hailvcp, -debug_voxel) reads past its arguments and crashes (exit status 139); larmorx prints a clear error and the help, exit status 1";
    FS_1240 = "FS-1240", "FreeSurfer", true,
        "mri_edit_wm_with_aseg ends with exit status 0 when its output cannot be written (a folder that does not exist): larmorx ends with 1";
    FS_1281 = "FS-1281", "FreeSurfer", true,
        "mri_pretess -debug_voxel given as its last arguments, without its three values, reads past its arguments and crashes (exit status 139; what it printed to a file or pipe is lost): larmorx prints that the option needs its values and the help, exit status 1";
    FS_1282 = "FS-1282", "FreeSurfer", true,
        "mri_pretess given a label number outside 0 to 255 (the segmentation is read as bytes) finds no voxel of it, writes the segmentation unchanged and prints the share of modified voxels as -nan, except -1, which it takes as wm: larmorx ends with an error (exit status 1) by default";
    FS_1283 = "FS-1283", "FreeSurfer", false,
        "mri_pretess on a segmentation without a voxel of the label prints the share of modified voxels as -nan (0 out of 0): kept";
    FS_1284 = "FS-1284", "FreeSurfer", false,
        "mri_pretess changes a segmentation that is not of bytes to bytes before it starts (its values rounded and clamped to 0 to 255; above 255 the warning about forced scaling) and writes its output as bytes, so the labels above 255 of an int or float segmentation are lost: kept";
    FS_1285 = "FS-1285", "FreeSurfer", true,
        "mri_pretess ends with exit status 0 when its output cannot be written (a folder that does not exist): larmorx ends with 1";
    FS_1286 = "FS-1286", "FreeSurfer", false,
        "mri_pretess's (and mri_fill -topofix's) removal of the background's corner configurations does not require the voxel next to the first background voxel along z to be of the label (it looks at the neighbour along x twice), so it also fills a configuration whose two background voxels are joined at an edge, choosing between them by other voxels' intensities than the edge removal would: kept";
    FS_1287 = "FS-1287", "FreeSurfer", true,
        "mri_fill -topofix prints 'removing component' for each component of the background (but the largest) that touches only one hemisphere's label but leaves it as it is, and its count of removed components includes the kept ones (those touching both): larmorx fills such a component with that label and counts only the filled ones";
    FS_1288 = "FS-1288", "FreeSurfer", true,
        "mri_fill -topofix prints the left hemisphere's total of modified voxels with the right hemisphere's added to it: larmorx prints the left's own";
    FS_1289 = "FS-1289", "FreeSurfer", false,
        "mri_fill -topofix's counts of configurations it could not resolve without the other hemisphere's voxels (pbm) are almost always 0: an edge or background configuration is counted only when the label is the other hemisphere's, a corner direction reports its last configuration's flag (kept from the previous pass when a pass finds none): kept";
    FS_1290 = "FS-1290", "FreeSurfer", false,
        "mri_fill -topofix corrects each hemisphere's volume for both labels, so each of its two calls prints the share of modified voxels of the hemisphere that is not in it as -nan (0 out of 0): kept";
    FS_1291 = "FS-1291", "FreeSurfer", true,
        "mri_fill reads and writes voxels past the end or the start of an image's rows (a seed's face neighbours at the border, the degenerate locations' diagonal checks of the last columns): FreeSurfer uses the neighbouring row's voxel there; larmorx reads the row's border voxel and writes nothing";
    FS_1301 = "FS-1301", "FreeSurfer", true,
        "mri_fill -lhonly or -rhonly without a segmentation always crashes: after the degenerate locations it refills both hemispheres, also the one it left out, from that one's seed (-1, -1, -1), outside the volume: larmorx refills only the hemisphere it filled";
    FS_1302 = "FS-1302", "FreeSurfer", true,
        "mri_fill fills from a seed outside the volume (-fillonly with -rhv or -lhv outside it, or a volume of fewer slices than the seed's): FreeSurfer writes the seed into its buffer's neighbouring row, or crashes when that is memory it does not own: larmorx ends with an error";
    FS_1300 = "FS-1300", "FreeSurfer", true,
        "mri_fill reads and writes rows and slices its volumes do not have (the degenerate locations' diagonal checks of the last rows and slices, the cutting plane's columns on volumes of other heights than widths, seeds far outside the volume) and runs past the end of a volume of a single slice, row or column, which crashes: memory it does not own; larmorx reads 0 and writes nothing there in both modes, and ends the fill of such a volume with an error";
    FS_1292 = "FS-1292", "FreeSurfer", true,
        "mri_fill with an option given without all its values reads past its arguments: -rval, -lval, -debug_voxel, -fillven, -lh, -rh, -lhv, -rhv, -PV, -CV, -P, -C, -T, -F and -auto-man crash (exit status 139), -segmentation, -topofix and -atlas print (null) and the help (exit status 0), -xform, -a, -L and -ctab fail to open '(null)': larmorx prints that the option needs its values, exit status 1";
    FS_1293 = "FS-1293", "FreeSurfer", true,
        "mri_fill on volumes of voxels smaller than 0.5 mm looks at more cutting-plane slices than it has room for (memory it does not own), and with voxels of 15 mm or more reads a slice it never made: larmorx ends with an error in both modes";
    FS_1294 = "FS-1294", "FreeSurfer", false,
        "mri_fill without a segmentation, when its first search for the pons fails, searches again in the input volume's own space with Talairach coordinates (the brainstem's backup search, then the plane at Talairach (-2, -15, -17)): kept";
    FS_1295 = "FS-1295", "FreeSurfer", true,
        "mri_fill -D (the cutting planes' statistics appended to cc.log and pons.log in the working folder) crashes when such a file cannot be opened: larmorx ends with an error, exit status 1";
    FS_1296 = "FS-1296", "FreeSurfer", true,
        "mri_fill never ends where a filling counts voxels and changes none: equal fill values for the two hemispheres when they overlap (or two that differ by 1: the voxels of both get the value between them), a fill value that does not change a voxel stored as a byte where degenerate locations are filled, -T 27 or more where no voxel near the holes is on (a fill value of 0 in a very small volume; elsewhere -T 27 or more ends once the box around the matter is full); larmorx ends with an error there in both modes";
    FS_1297 = "FS-1297", "FreeSurfer", true,
        "mri_fill without a segmentation looks for voxels joined diagonally along x and y only: its test along z compares each voxel with itself; larmorx tests along z too by default (measured on five heads: 3 of 237 holes fewer in the surfaces made of the fill, none more; reproduce: FreeSurfer's fill), noted";
    FS_1298 = "FS-1298", "FreeSurfer", true,
        "mri_fill goes on without a volume where a step gives none (a white matter of a type that cannot be made bytes; -auto-man's two volumes of different extents) and crashes: larmorx ends with an error, exit status 1";
    FS_1299 = "FS-1299", "FreeSurfer", true,
        "mri_fill ends with exit status 0 when its output cannot be written (also -fillonly's output and the planes.mgz of -F): larmorx ends with 1";
    FS_1210 = "FS-1210", "FreeSurfer", true,
        "mri_cc -a 0 whose search for the callosum's seed fails (no column of the callosum's thickness near Talairach's origin, or 'could not find valid seed for the cc') uses the seed's Talairach millimetres as a voxel position (only the printed centre and the division counts depend on it): larmorx uses the seed's voxel";
    FS_974 = "FS-974", "FreeSurfer", true,
        "sampling a surface's long-range neighbours (MRISsampleDistances: mris_register, mris_sphere, mris_curvature) with the progress report on (Gdiag's heartbeat bit) divides by zero on a surface of fewer than 10 vertices: the program crashes (signal 8)";
    FS_975 = "FS-975", "FreeSurfer", true,
        "sampling long-range neighbours at each distance (MRISsampleAtEachDistance) writes its counts past its array of 200 for a neighbourhood of 200 or more (MRISsampleDistances then stops at 100)";
    FS_976 = "FS-976", "FreeSurfer", true,
        "sampling long-range neighbours (MRISsampleDistances) with counts that sum below 0, or more than 32,767 neighbours stored for one vertex, reads and writes outside the vertex's neighbour list: the program crashes or computes garbage";
    FS_977 = "FS-977", "FreeSurfer", true,
        "sampling long-range neighbours (MRISsampleDistances) with a diagnostic vertex (Gdiag_no) beyond the surface's vertices, or a ripped one without original distances, reads outside them for its log file";
    FS_971 = "FS-971", "FreeSurfer", true,
        "the median filters of a surface's values (MRISmedianFilterVals, MRISmedianFilterVal2s, MRISmedianFilterVal2baks, MRISmedianFilterCurvature, MRISmedianFilterD) write past their list of 1,024 values for a vertex with more than 1,023 unripped neighbours in use";
    FS_972 = "FS-972", "FreeSurfer", true,
        "the mode filters of a surface's values (MRISmodeFilterVals, MRISmodeFilterZeroVals) count a neighbour whose value rounds above the largest value truncated (2.6 next to a largest value of 2.6: 3 above 2) outside their table, so that value is never chosen, and the program may crash";
    FS_973 = "FS-973", "FreeSurfer", true,
        "the mode filter of a surface's zero values (MRISmodeFilterZeroVals) never ends when a vertex's value is not a number and a vertex of value 0 next to it keeps being processed: the value changes at every pass, as NaN is never equal to itself, and the program prints a line per pass for ever";
    FS_221 = "FS-221", "FreeSurfer", true,
        "the volume format probe (mri_identify, the format tests and the volume-name helpers) misbehaves for a file name of 1,024 bytes or more (a Bruker study's file names of 512 or more, the stem helpers' names of 2,000 or more): its answer is undefined and the program can crash";
    FS_222 = "FS-222", "FreeSurfer", true,
        "is_mnc, for a name whose only dot is its first character followed by gz (.gz), reads one byte of memory outside the name (its answer is not changed)";
    FS_223 = "FS-223", "FreeSurfer", true,
        "is_mgh compares the whole file name with .mgh, .mgz and .mgh.gz instead of the name's end, so no ordinary name is recognised as MGH (no program calls it)";
    FS_224 = "FS-224", "FreeSurfer", true,
        "is_signa leaves a file shorter than a GE Signa header (14,336 bytes) open: a program that probes many such files runs out of file descriptors";
    FS_225 = "FS-225", "FreeSurfer", true,
        "a GE Signa header's 16-bit integer whose low byte is 0x80 or more reads as that byte minus 256 whatever its high byte (a matrix of 128 reads as -128), so such Signa files are not recognised and their fields are wrong";
    FS_226 = "FS-226", "FreeSurfer", true,
        "IDextensionFromName takes a name's last letters as its volume extension without the dot before them: a name ending in nii, mgz, mgh, img, bhdr or nii.gz without a dot (brainnii) is taken for a volume of that format, so a surface file so named is read or written as a volume";
    FS_227 = "FS-227", "FreeSurfer", true,
        "IsSiemensDICOM, for a DICOM file whose Manufacturer element (0008,0070) is stored with a numeric representation (US, SS, UL, SL, FL, FD, AT) and holds more bytes than one such number, corrupts memory: the answer depends on memory contents and the program can crash";
    FS_228 = "FS-228", "FreeSurfer", true,
        "IsSiemensDICOM crashes on a DICOM file whose Manufacturer element (0008,0070) has a representation it does not handle (OT, UT, DD, a retired, context or delimiter representation) or an undefined length";
    FS_249 = "FS-249", "FreeSurfer", true,
        "reading a volume (MRIread, MRIreadEx, mri_read, MRIreadHeader) whose name is 1,024 bytes or more (for mri_read and MRIreadHeader, once the working directory is put before it) writes past FreeSurfer's name buffers: the result is undefined and the program can crash";
    FS_253 = "FS-253", "FreeSurfer", true,
        "reading an MGH or MGZ volume that holds the NIfTI header extension's RAS-transform tag (tag 9) crashes";
    FS_254 = "FS-254", "FreeSurfer", true,
        "reading an MGH or MGZ volume whose talairach-transform tag holds 1,024 bytes or more, or whose folder's name is 975 bytes or more, writes past FreeSurfer's name buffers: the transform's name and the volume after it are undefined and the program can crash";
    FS_255 = "FS-255", "FreeSurfer", true,
        "reading only the header of a float volume (MRIreadHeader, MRIreadInfo) with a frame list (name#0) crashes";
    FS_256 = "FS-256", "FreeSurfer", true,
        "with FS_MGZIO_USEVOXELBUFREAD set, reading one frame after the first of an MGH volume writes past the one-frame volume FreeSurfer makes for it, and reading a volume without slices (no frames, or a depth of 0) crashes";
    FS_257 = "FS-257", "FreeSurfer", true,
        "an MGH volume's command-line or phase-encoding tag whose length is negative or larger than the machine can allocate crashes FreeSurfer or corrupts its memory";
    FS_258 = "FS-258", "FreeSurfer", true,
        "regio_read_register writes past its buffer for a subject or method name of 1,000 bytes or more in a register.dat, and gives sizes from memory contents for an .lta without transforms";
    FS_259 = "FS-259", "FreeSurfer", true,
        "reading a Bruker study, a parameter line (##name=value in acqp, reco or d3proc) whose name is 256 bytes or more or whose value is 128 bytes or more writes past FreeSurfer's buffers: memory corruption, a crash or wrong values";
    FS_260 = "FS-260", "FreeSurfer", true,
        "reading a Bruker study leaves its reco file open (and d3proc or reco on an unsupported data type, 2dseq on an unknown one): a program that reads many studies runs out of file descriptors";
    FS_401 = "FS-401", "FreeSurfer", true,
        "reading a Bruker study whose files lack a value FreeSurfer uses (the sizes in d3proc; the transposition, field of view, sizes, data type in reco; TR, TE, TI, the flip angle, the offsets or the gradient matrix in acqp) takes it from memory contents: the volume's size, type, times or geometry are undefined";
    FS_402 = "FS-402", "FreeSurfer", true,
        "reading a Bruker study's voxels takes 2 bytes per voxel whatever the data type: a 32-bit volume (RECO_wordtype _32BIT_SGN_INT) gets only the first half of each row from the file and zeros after it";
    FS_403 = "FS-403", "FreeSurfer", true,
        "reading a Bruker study whose 2dseq file is shorter than the volume crashes FreeSurfer";
    FS_404 = "FS-404", "FreeSurfer", true,
        "reading a Bruker study ignores RECO_byte_order: a big-endian 2dseq is read in the machine's byte order, so its values are wrong";
    FS_405 = "FS-405", "FreeSurfer", true,
        "FreeSurfer's 2-D image functions (allocating, clearing an area, copying frames, scaling, the pyramid reduction) read and write outside an image's pixels when given a frame, an area, a size or a buffer the image does not have: memory corruption, a crash or memory contents";
    FS_406 = "FS-406", "FreeSurfer", true,
        "FreeSurfer's 2-D image functions turn a float beyond the target type's range, or NaN, into a pixel byte or a pixel coordinate without a check: a fill value or a float pixel beyond the byte range becomes the low byte of -2147483648 or of its integer part, a coordinate -2147483648";
    FS_407 = "FS-407", "FreeSurfer", true,
        "ImageCopyFrames, converting frames (bytes into floats or integers, integers into anything), writes each frame into the output frame of the same number, not into the destination frame it was given";
    FS_408 = "FS-408", "FreeSurfer", true,
        "ImageScaleDown of a float image of more than one frame by a power of two (0.5, 0.25, ...) reduces only the first frame: the output's other frames are left as they were";
    FS_409 = "FS-409", "FreeSurfer", true,
        "ImageRescale by 1 with a given output smaller than its input returns that output after freeing it, without the copy: memory contents or a crash";
    FS_410 = "FS-410", "FreeSurfer", true,
        "ImageAlloc, when the pixels cannot be allocated, ends the program with the code of FreeSurfer's previous error, 0 when there was none: a program that ran out of memory exits with status 0 (success)";
    FS_411 = "FS-411", "FreeSurfer", true,
        "a newer-style FreeSurfer program without a help text (mri_brainvol_stats) run without a required input prints, before its error, a help line chosen by memory never written: No xml string passed. when that memory holds 0, otherwise an XML parser's message";
    FS_412 = "FS-412", "FreeSurfer", true,
        "ImageScaleUp, ImageScaleDown and ImageRescale with a scale that makes the image's rows or columns beyond the 32-bit integer range (or NaN) go on with extents of -2147483648: nothing is scaled, or the image cannot be allocated, with no message about the scale";
    FS_413 = "FS-413", "FreeSurfer", true,
        "reading a text colour table, an entry line whose structure number is negative, or is the table's largest while its name holds a #, is stored outside the table: memory corruption, a crash or another object's values (a smaller number with a # in its name is read as an entry)";
    FS_414 = "FS-414", "FreeSurfer", true,
        "reading a text colour table's tissue-type lines (#ctTType): a line of vertical tabs, form feeds or carriage returns only, or a #ctTType line with nothing after the keyword, crashes FreeSurfer; a #ctTType line whose structure number, name, colour or transparency does not read takes that value from an earlier such line or from memory never written, and one whose structure number is negative or does not read can be stored outside the table";
    FS_415 = "FS-415", "FreeSurfer", true,
        "reading a text colour table without tissue-type lines leaves the file open: a program that reads many tables runs out of file descriptors";
    FS_416 = "FS-416", "FreeSurfer", true,
        "reading the default colour table (CTABreadDefault), and adding a tissue-type schema without a table, crash when FreeSurfer's environment cannot be read: FREESURFER_HOME not set, its FreeSurferColorLUT.txt missing or unreadable, or a wrong FS_DESIRED_BVEC_SPACE";
    FS_417 = "FS-417", "FreeSurfer", true,
        "a table of random colours of no entries (CTABalloc of 0), and drawing new colours for or counting the repeated colours of a table with empty places, crash FreeSurfer";
    FS_418 = "FS-418", "FreeSurfer", true,
        "merging a colour table with more places into a smaller one (CTABmerge) writes past the smaller table: memory corruption or a crash";
    FS_419 = "FS-419", "FreeSurfer", false,
        "the tissue-type schemas' table of tissue classes keeps the random float colours it was made with: its float colours do not match its integer ones (kept: no FreeSurfer program reads them)";
    FS_420 = "FS-420", "FreeSurfer", true,
        "a text colour table whose largest structure number (or tissue-type number) is beyond the machine's memory, or a table of random colours of such a count, gives an error message, a crash or a table depending on the machine's memory";
    FS_421 = "FS-421", "FreeSurfer", true,
        "reading an MGH volume whose talairach tag's text has no NUL byte (and fewer than 1,024 bytes) takes the transform's name on past the text from memory never written: a garbled name, so the transform is not found or another file is read";
    FS_422 = "FS-422", "FreeSurfer", true,
        "reading an MNI transform file (regio_read_mincxfm) whose first line is not MNI Transform File leaves the file open: a program that reads many runs out of file descriptors";
    FS_423 = "FS-423", "FreeSurfer", true,
        "reading a label file whose first line's text after vox2ras= is 100 bytes or more writes the text past the label's coordinate-space field: memory corruption, wrong label fields or a crash when the label is freed";
    FS_424 = "FS-424", "FreeSurfer", true,
        "reading a label file whose point count is 0 while point lines follow writes those points outside the label's memory: memory corruption or a crash (the label returned has no points)";
    FS_425 = "FS-425", "FreeSurfer", true,
        "reading a label file whose point count is larger than its point lines gives a label whose missing points are vertex 0 at (0, 0, 0) with statistic 0, without a message";
    FS_426 = "FS-426", "FreeSurfer", true,
        "a label of more points than the machine's memory holds (a point count read from a file, or a label allocated or enlarged to it) gives an error message, a crash or a label depending on the machine's memory";
    FS_427 = "FS-427", "FreeSurfer", true,
        "reading, writing or making a label, a label name, subject name or subjects directory longer than FreeSurfer's 1,024-byte name buffers is written past them, or read on past its end: memory corruption, a garbled name or a crash";
    FS_428 = "FS-428", "FreeSurfer", true,
        "writing a label, a write error (a full disk) closes the file twice: a crash or memory corruption after the error message";
    FS_429 = "FS-429", "FreeSurfer", true,
        "copying a label into a given label with fewer places than the source's points writes the points past the given label's memory: memory corruption or a crash";
    FS_430 = "FS-430", "FreeSurfer", true,
        "the annotation tables (a table file, or one set from a colour table): a name of 100 bytes or more, or a table path of 1,024 bytes or more, is written past its buffer or read on past its end: memory corruption, a garbled name or a crash";
    FS_431 = "FS-431", "FreeSurfer", true,
        "removing a point outside a point set (fsPointSet::remove) is undefined behaviour: memory corruption or a crash";
    FS_433 = "FS-433", "FreeSurfer", true,
        "loading a point set (a JSON file) that is not JSON, or whose vox2ras, points, coordinates or values have other types, ends the program with an uncaught exception: an abort (status 134) instead of an error message";
    FS_434 = "FS-434", "FreeSurfer", true,
        "printing a program's help, an element of the help text without text (an empty section or argument), or a comment, processing instruction or CDATA section between its sections or arguments, crashes the program (a null pointer)";
    FS_435 = "FS-435", "FreeSurfer", true,
        "printing a program's help, a word longer than a line (70 characters, 62 in an explanation) is cut at the line's end and its next character is dropped";
    FS_436 = "FS-436", "FreeSurfer", true,
        "printing a program's help, a comment or processing instruction among the kinds of arguments is printed as a section of that name in capitals followed by ARGUMENTS";
    FS_437 = "FS-437", "FreeSurfer", true,
        "converting a label of a surface from voxel coordinates to tkregister (surface) RAS converts each point the other way, as a tkregister RAS point to a voxel: wrong coordinates";
    FS_438 = "FS-438", "FreeSurfer", true,
        "writing one frame of a volume to a file reports success when the file could not be written (an unknown format, a missing folder)";
    FS_439 = "FS-439", "FreeSurfer", true,
        "writing an MGH volume of a type the MGH writer does not handle (long, RGB, tensor, bitmap, double complex), or whose byte rows fail to write, ends with an error but leaves the file open: a compressed .mgz file stays empty and an uncompressed .mgh file holds only what was written before the error";
    FS_440 = "FS-440", "FreeSurfer", true,
        "writing an MGH volume reports success when the file could not be written in full (a full disk, a failed compression): only a byte volume's rows are checked";
    FS_441 = "FS-441", "FreeSurfer", true,
        "writing an MGH volume (or FreeSurfer's NIfTI header extension) of a volume without frames reads a first frame the volume does not have: memory contents decide whether a frames tag is written";
    FS_442 = "FS-442", "FreeSurfer", true,
        "writing one chosen frame of a volume of several frames to an MGH file writes the volume's whole frame count in the header: the file holds fewer frames than its header says and cannot be read back";
    FS_443 = "FS-443", "FreeSurfer", true,
        "writing an MGH volume with FS_MGZIO_USEVOXELBUFWRITE set leaves the volume's own voxels byte-swapped in memory: the program's volume is wrong after the write";
    FS_444 = "FS-444", "FreeSurfer", true,
        "writing one chosen frame that the volume does not have to an MGH file reads memory outside the volume";
    FS_445 = "FS-445", "FreeSurfer", true,
        "writing an MGH volume with FS_MGZIO_USEVOXELBUFWRITE set crashes for a volume without slices (a depth or a frame count of 0)";
    FS_446 = "FS-446", "FreeSurfer", true,
        "a volume made without voxels (a header read alone) leaves its contiguous-buffer flag unset (memory contents): writing it as an MGH file with FS_MGZIO_USEVOXELBUFWRITE set then crashes or not depending on memory";
    FS_447 = "FS-447", "FreeSurfer", true,
        "writing a volume of 64-bit integers (long) as NIfTI declares 32-bit integers and stores the first half of each row's bytes: wrong values";
    FS_448 = "FS-448", "FreeSurfer", true,
        "writing a NIfTI volume ignores the file's close: a compressed file whose last bytes could not be written (a full disk) is reported as written";
    FS_449 = "FS-449", "FreeSurfer", true,
        "writing a NIfTI volume of exactly 32,768 rows, slices or frames passes the size check and stores -32,768 in the header's 16-bit field: a header readers reject or misread";
    FS_450 = "FS-450", "FreeSurfer", true,
        "the singular value decomposition of a matrix without columns (MatrixSVD, MatrixSVDEigenValues; any row count) crashes";
    FS_451 = "FS-451", "FreeSurfer", true,
        "writing a NIfTI pair (.hdr and .img) under a name of 1,020 to 1,023 bytes without the .img or .hdr extension writes the files under names cut to 1,023 bytes, with a message (from 1,022 bytes the header and the image share one name and the header is lost), and under a name of 1,024 bytes or more the program aborts (buffer overflow detected)";
    FS_452 = "FS-452", "FreeSurfer", true,
        "writing a NIfTI pair (.hdr and .img) ignores both files' close: files whose last bytes could not be written (a full disk) are reported as written";
    FS_453 = "FS-453", "FreeSurfer", true,
        "reading a NIfTI pair (.hdr and .img) under a name of 1,020 to 1,023 bytes without the .img or .hdr extension opens files under names cut to 1,023 bytes, with a message";
    FS_454 = "FS-454", "FreeSurfer", true,
        "reading a scaled NIfTI volume of unsigned 32-bit values (a nonzero slope other than slope 1 with intercept 0) fails with 'error reading' unless the file holds the data twice, and then gives the second copy's values";
    FS_455 = "FS-455", "FreeSurfer", true,
        "reading an unscaled big-endian NIfTI volume of doubles swaps each value's two 4-byte halves separately instead of its 8 bytes: wrong values";
    FS_456 = "FS-456", "FreeSurfer", true,
        "reading an unscaled big-endian NIfTI volume of complex values leaves the values unswapped: wrong values";
    FS_457 = "FS-457", "FreeSurfer", false,
        "reading an unscaled NIfTI volume, or an ANALYZE volume, of unsigned 32-bit values gives an int volume: values above 2,147,483,647 become negative (kept: FreeSurfer's volume type)";
    FS_458 = "FS-458", "FreeSurfer", true,
        "reading a NIfTI volume of 1 or 2 dimensions, the header's extents past its number of dimensions are used as the volume's rows or slices instead of 1: an extent of 0 gives an empty volume, a larger one a read past the data";
    FS_459 = "FS-459", "FreeSurfer", true,
        "reading a big-endian NIfTI file never reads its header extensions, FreeSurfer's own included, and prints a warning that no valid extension was read";
    FS_460 = "FS-460", "FreeSurfer", true,
        "reading a NIfTI file whose first header extension is another program's does not find FreeSurfer's extension after it, and may take other bytes of the file for one";
    FS_641 = "FS-641", "FreeSurfer", true,
        "reading a NIfTI file that ends within 4 bytes after its 348-byte header decides from memory contents whether a header extension follows";
    FS_642 = "FS-642", "FreeSurfer", true,
        "printing a NIfTI header (debug output) prints its text fields as C strings: a field without a NUL byte runs on into the following fields, and past the header's end into memory";
    FS_643 = "FS-643", "FreeSurfer", true,
        "reading a big-endian NIfTI volume whose column count is not positive takes the columns from the header's glmin field without swapping its bytes: a wrong extent";
    FS_644 = "FS-644", "FreeSurfer", true,
        "reading a NIfTI pair (.hdr and .img) of the ico7 surface's shape (163,842 voxels) whose header gives 0 frames prints that the number of elements cannot change and then crashes";
    FS_645 = "FS-645", "FreeSurfer", true,
        "reading an ANALYZE file or SPM series with SPM_START_FRAME set to a text that does not start with a number uses memory contents as the first frame's number (the default is 1)";
    FS_646 = "FS-646", "FreeSurfer", true,
        "reading or writing ANALYZE files (.img and .hdr, SPM series) under names too long for FreeSurfer's buffers (about 1,000 bytes when reading, 1,024 when writing) ends the program (buffer overflow detected)";
    FS_647 = "FS-647", "FreeSurfer", true,
        "reading an ANALYZE header of an unsupported data type prints the type after FreeSurfer has released the header's memory (the number printed is still the header's)";
    FS_648 = "FS-648", "FreeSurfer", true,
        "reading an ANALYZE volume without a usable .mat file whose header's orientation code is not one of -1 to 5 prints a line with an unreadable orientation name and then crashes";
    FS_649 = "FS-649", "FreeSurfer", true,
        "reading an ANALYZE volume of double values with several frames puts every frame's values into the first frame: the first frame holds the last frame's values and the others stay 0";
    FS_650 = "FS-650", "FreeSurfer", true,
        "reading an ANALYZE volume whose .mat file holds a matrix that is not 4 columns wide, or has fewer than 3 rows, prints a matrix error and crashes";
    FS_651 = "FS-651", "FreeSurfer", true,
        "reading an SPM series of NIfTI pairs (zero-padded frame names) whose first frame's pair cannot be read as NIfTI crashes after the reader's message";
    FS_652 = "FS-652", "FreeSurfer", true,
        "reading a big-endian ANALYZE header, its extents field is byte-swapped as a 16-bit number and dim[5] to dim[7] are not swapped: the header dump prints wrong values";
    FS_653 = "FS-653", "FreeSurfer", true,
        "writing an ANALYZE volume with exactly 32,768 columns, rows, slices or frames writes that extent as -32,768 (larger extents are refused)";
    FS_654 = "FS-654", "FreeSurfer", true,
        "writing an ANALYZE volume of long (64-bit) values writes 32-bit ints, but from the first half of each row's bytes: the values come out as pieces of the longs";
    FS_655 = "FS-655", "FreeSurfer", true,
        "writing ANALYZE files ignores the files' close: files whose last bytes could not be written (a full disk) are reported as written";
    FS_656 = "FS-656", "FreeSurfer", true,
        "an ANALYZE voxel offset, or a written volume's smallest and largest value or origin, outside the integer range it is converted to (a NaN included) becomes the lowest int (the offset is then ignored), or wraps around 16 bits for the origin";
    FS_657 = "FS-657", "FreeSurfer", true,
        "a COR volume's header (COR-.info) whose required field (imnr0, imnr1, ptype, x, y, thick, psiz, strtx to endz) has no number after its name counts the field as given and uses memory contents for it";
    FS_658 = "FS-658", "FreeSurfer", true,
        "a COR header's flip-angle line is read eleven characters in, where the writer's 'flip angle ' ends: a shorter line gives a number from an earlier, longer line of the file or from memory contents";
    FS_659 = "FS-659", "FreeSurfer", true,
        "writing a volume that is not 8-bit as COR writes the first bytes of each row (a quarter of a float row) as the slice's voxels, after only a warning";
    FS_660 = "FS-660", "FreeSurfer", true,
        "writing COR slices from imnr0 to imnr1 when that range is longer than the volume's depth writes the next frames' slices as further slices, then crashes past the voxels";
    FS_661 = "FS-661", "FreeSurfer", true,
        "a bshort or bfloat volume's geometry file (<stem>.bhdr) that opens but cannot be read (a folder of that name) is read again for ever, printing an error each time";
    FS_662 = "FS-662", "FreeSurfer", true,
        "a bshort or bfloat slice header (<stem>_000.hdr) without its four numbers leaves the rows, columns, frames or byte order it lacks as memory contents (an error is printed, the reading goes on)";
    FS_663 = "FS-663", "FreeSurfer", true,
        "writing a bvolume for a subject warns 'overwriting file register.dat' whether or not register.dat exists";
    FS_664 = "FS-664", "FreeSurfer", true,
        "writing a bshort or bfloat volume writes its geometry to <stem>.hdr, while reading looks for <stem>.bhdr: a written volume read back loses its orientation, sizes and timing (the coronal 1 mm default)";
    FS_665 = "FS-665", "FreeSurfer", true,
        "writing as bshort or bfloat a volume of another type that names a subject, with SUBJECTS_DIR unset, crashes after the slices are written";
    FS_666 = "FS-666", "FreeSurfer", true,
        "writing a volume with the bhdr type to a name that does not end in .bhdr writes the files (null)_000.bshort or .bfloat and their headers in the working folder";
    FS_667 = "FS-667", "FreeSurfer", false,
        "writing a bvolume for a subject builds both volumes' direction matrices for register.dat from the R components alone (their A and S rows repeat them), so the matrices are singular and register.dat is written only when rounding hides that (kept: the geometry file is written instead, as always)";
    FS_668 = "FS-668", "FreeSurfer", true,
        "a bshort or bfloat geometry file's last line is ignored when it does not end with a newline";
    FS_669 = "FS-669", "FreeSurfer", true,
        "a bshort or bfloat geometry file's line that starts with a NUL byte makes the reader read, and possibly change, the byte before its line buffer";
    FS_670 = "FS-670", "FreeSurfer", true,
        "a bshort or bfloat volume in the root folder (/<stem>_000.bshort) is read from the working folder instead";
    FS_671 = "FS-671", "FreeSurfer", true,
        "writing as bshort or bfloat a volume of another type with two or more frames ends by freeing the converted copy as if it had a frame table for every frame (it has one): the program may crash after the files are written";
    FS_672 = "FS-672", "FreeSurfer", true,
        "a volume whose Talairach transform (named by a COR header or an MGH tag) fails to load keeps it marked as the volume's own; freeing the volume then frees a transform that was never written: memory contents, usually ending the program with 'delete_general_transform' and status 1";
    FS_673 = "FS-673", "FreeSurfer", true,
        "a Varian SDT volume's header (.spr) whose last line does not end with a newline has that line ignored";
    FS_674 = "FS-674", "FreeSurfer", true,
        "an SDT header (.spr) that opens but cannot be read (a folder of that name) is read again for ever, printing an error each time";
    FS_675 = "FS-675", "FreeSurfer", true,
        "an SDT volume whose name has no extension but sits in a folder whose name has a '.' (x.d/vol) gets its header's name from the folder's ('x.spr'), not 'x.d/vol.spr'";
    FS_676 = "FS-676", "FreeSurfer", true,
        "a GDF header line without its value (IMAGE_FILE_PATH, IP_RES, SL_THICK, UNITS, SIZE, the FS_?_RAS axes, ORIENTATION, MIN_CROP, MAX_CROP alone) counts the field as given and uses memory contents for it";
    FS_677 = "FS-677", "FreeSurfer", true,
        "a GDF DATA_TYPE line shorter than 'DATA_TYPE ' takes its type from the characters past its end: an earlier, longer line's or memory contents";
    FS_678 = "FS-678", "FreeSurfer", true,
        "a GDF header's units 'cm' leave the voxel sizes as they are and 'm' divides them by 100, where millimetres need them multiplied by 10 and 1,000";
    FS_679 = "FS-679", "FreeSurfer", true,
        "a GDF crop box (MIN_CROP, MAX_CROP, with mri_convert's cropping) outside the integer range, or NaN, becomes the lowest integer";
    FS_680 = "FS-680", "FreeSurfer", true,
        "reading GE Genesis files (I.001, or names ending NNN.MR) and GE Signa LX files (names like e1s2i3) always ends with a crash (signal 11) once the series' file names are found: no such volume can be read";
    FS_681 = "FS-681", "FreeSurfer", true,
        "reading GE Genesis files named I.<number> prints a second 'fname_format2 :' line from memory never written, or none (kept: no such line)";
    FS_682 = "FS-682", "FreeSurfer", true,
        "reading GE Genesis, GE LX or GE XIMG files, a % in the folder's or the series' name is taken as a C conversion when the other files' names are made: wrong names, a crash or an abort";
    FS_683 = "FS-683", "FreeSurfer", true,
        "a GE Genesis series of several echoes (their count in the file's header) is read as a volume with one slice per file in every echo: the slices past the file count divided by the echoes stay 0, and the centre is computed for the larger depth";
    FS_684 = "FS-684", "FreeSurfer", false,
        "reading GE LX or GE XIMG files the error messages name genesisRead, and reading GE Signa files is_signa and read_signa (kept)";
    FS_685 = "FS-685", "FreeSurfer", true,
        "reading a GE Genesis series of several echoes, FreeSurfer frees a header whose frame count it raised after allocating one frame: it reads past the frame table, and depending on memory contents crashes (signal 11 or an abort) or goes on";
    FS_686 = "FS-686", "FreeSurfer", true,
        "a GE Signa series of several echoes is read as a volume of (files - 1) / 2 + 1 slices whatever the echo count, each file's slice advanced as for two echoes: with three or more echoes files land in the wrong slices and frames and past the volume (memory corruption or a crash); with GE_ODD or GE_EVEN the volume has one frame while the files are read as echoes (the same, or every file into the first slice)";
    FS_687 = "FS-687", "FreeSurfer", true,
        "a GE Signa slice file shorter than its slice gives a slice of the bytes it holds and zeros (or an earlier file's bytes), byte-swapped, without a message";
    FS_688 = "FS-688", "FreeSurfer", true,
        "reading an old Siemens .ima header shorter than 4,998 bytes, the header reader frees a stack address when a field read runs past the end of the file and aborts the program (signal 6)";
    FS_689 = "FS-689", "FreeSurfer", true,
        "reading an old Siemens .ima header between 4,998 and 5,016 bytes, the pixel-size fields are read past the end of the file and keep whatever the stack held (memory contents)";
    FS_691 = "FS-691", "FreeSurfer", true,
        "an old Siemens .ima volume's field of view is read from the height's value (the width read overwrites the same variable) and byte-swapped a second time, so the width is ignored and only pathological bytes change the result from the height";
    FS_692 = "FS-692", "FreeSurfer", true,
        "reading an old Siemens .ima mosaic whose file has more rows than columns, the raw volume is allocated with the columns and rows exchanged, so the pixel read writes past the voxels (memory corruption or a crash)";
    FS_693 = "FS-693", "FreeSurfer", true,
        "an AFNI header (.HEAD) that opens but cannot be read (a folder of that name) is read again for ever, printing an error each time";
    FS_694 = "FS-694", "FreeSurfer", true,
        "an AFNI header (.HEAD) whose last line does not end with a newline has that line ignored: a count line there is lost, a line of numbers ends the reading with 'hit EOF while reading'";
    FS_695 = "FS-695", "FreeSurfer", true,
        "an AFNI header attribute whose count line comes before any type line or name line takes the missing type or name from memory contents";
    FS_696 = "FS-696", "FreeSurfer", true,
        "an AFNI header line 'count' with no number takes its count from the characters past the line's end: an earlier, longer line's or memory contents";
    FS_697 = "FS-697", "FreeSurfer", true,
        "an AFNI header number that does not read as one (a word, a decimal number in an integer attribute, a comma) makes FreeSurfer write numbers past its buffer until it crashes";
    FS_698 = "FS-698", "FreeSurfer", true,
        "an AFNI header attribute with more numbers than its count keeps the extra numbers past the count (read where the reader reads past the count: DATASET_RANK, SCENE_DATA) while they fit its allocation";
    FS_699 = "FS-699", "FreeSurfer", true,
        "an AFNI header attribute with a negative count fails without a message (numbers; errno ENOMEM), or crashes (a string of count -2 and below, or 2,147,483,647: signal 11)";
    FS_700 = "FS-700", "FreeSurfer", true,
        "an AFNI header attribute DATASET_RANK, TYPESTRING, SCENE_DATA, IDCODE_STRING, BRICK_STATS, BRICK_TYPES or BRICK_FLOAT_FACS given with another type (a string for numbers, numbers of the other kind) crashes the reader (signal 11) instead of an error";
    FS_701 = "FS-701", "FreeSurfer", true,
        "an AFNI header attribute with fewer values than the reader uses (DATASET_RANK under 2, SCENE_DATA under 3, BRICK_TYPES empty, an odd BRICK_STATS count, frames beyond BRICK_STATS's pairs or BRICK_FLOAT_FACS's values) gives memory contents for the missing ones";
    FS_702 = "FS-702", "FreeSurfer", true,
        "an AFNI TYPESTRING of 16 characters or more, or a BYTEORDER_STRING of 10 or more, is copied over the header's next fields (the scene data, orientation codes, origin and voxel sizes, then the header's other values: wrong values, memory contents or a crash)";
    FS_703 = "FS-703", "FreeSurfer", true,
        "an AFNI IDCODE_STRING whose last character is not '~' is copied one byte past its buffer, within its allocation (nothing visible)";
    FS_704 = "FS-704", "FreeSurfer", true,
        "the AFNI header's printout names the brick types wrongly: type 2 (int) as 'float', type 3 (float) as 'complex'";
    FS_705 = "FS-705", "FreeSurfer", true,
        "reading the voxels of an AFNI dataset whose header has no BRICK_FLOAT_FACS crashes (signal 11) before the first row; without BRICK_STATS it crashes (signal 11) after the first frame";
    FS_706 = "FS-706", "FreeSurfer", true,
        "an AFNI dataset whose frames have different scale factors (BRICK_FLOAT_FACS) takes the volume's type from the first frame's factor alone: a scaled frame after an unscaled first is written as floats into a byte or short volume, an unscaled frame (or one of factor 1) after a scaled first as bytes or shorts into a float volume: wrong values";
    FS_707 = "FS-707", "FreeSurfer", true,
        "an AFNI dataset with a dimension or frame count of 0 (or whose voxel count wraps to 0) crashes the reader with a division by zero (signal 8)";
    FS_708 = "FS-708", "FreeSurfer", true,
        "the AFNI reader's messages name the header when the BRIK cannot be opened, and cut the BRIK's length and voxel count to 32 bits";
    FS_709 = "FS-709", "FreeSurfer", true,
        "an AFNI dataset with a folder in the BRIK's place takes the folder's length from the file system (tmpfs, ext4 and others answer differently): an error or a read failure as the file system decides";
    FS_710 = "FS-710", "FreeSurfer", true,
        "an AFNI header attribute with more numbers than its allocation holds has them written past it: memory corruption or a crash";
    FS_711 = "FS-711", "FreeSurfer", true,
        "the AFNI header's printout names brick types 4 and above (and negative ones) with bytes from past its table of names: memory contents";
    FS_712 = "FS-712", "FreeSurfer", true,
        "an AFNI dataset whose later frame is scaled while the first is not writes that frame's floats past the end of the byte or short volume: memory corruption or a crash";
    FS_713 = "FS-713", "FreeSurfer", true,
        "the AFNI reader's message when the BRIK's size does not match the brick type prints a number from memory contents in place of the voxel count";
    FS_714 = "FS-714", "FreeSurfer", true,
        "an AFNI header string attribute of count -1 gives a string of memory contents (and an IDCODE_STRING of count -1 crashes the reader)";
    FS_715 = "FS-715", "FreeSurfer", true,
        "an AFNI header attribute with a count beyond what the machine's memory holds (above about 67 million numbers or 268 million characters) fails or crashes as the machine decides";
    FS_716 = "FS-716", "FreeSurfer", true,
        "an AFNI IDCODE_STRING of 24, 40, 56 ... characters whose last is not '~' is copied one byte past its allocation, over the memory allocator's records: memory corruption";
    FS_717 = "FS-717", "FreeSurfer", true,
        "reading the header of a volume of several frames with a frame list (name#n, without the voxels), as of an AFNI dataset, frees a copy whose frame table has one entry as if it had one per frame: memory contents, a crash or not";
    FS_718 = "FS-718", "FreeSurfer", true,
        "reading an image file as a volume (a .mat, .rgb, .pgm, .ppm, .pbm name, or the image type) whose reader fails (the file is missing or unreadable, a MATLAB file that cannot be read, a frame of a HIPS image, any PGM, PPM or PBM file, an SGI image of more than three planes) crashes (signal 11) after the reader's message";
    FS_719 = "FS-719", "FreeSurfer", true,
        "reading a complex MATLAB matrix as an image volume writes its numbers past the image's memory (8 bytes a pixel into 1) before the program ends on the complex format: memory corruption or a crash";
    FS_720 = "FS-720", "FreeSurfer", true,
        "reading an SGI image (.rgb) whose header is in the big-endian order (SGI's standard and FreeSurfer's own files) converts 8 bytes past the header's memory";
    FS_721 = "FS-721", "FreeSurfer", true,
        "reading a run-length SGI image in the little-endian order takes its tables' entries as 8 bytes: the row lengths come from the image data, so rows are wrong, cut or read from elsewhere";
    FS_722 = "FS-722", "FreeSurfer", true,
        "writing an SGI image (.rgb) stores the program's file descriptor number and a memory address in the file's header: bytes that change from run to run";
    FS_723 = "FS-723", "FreeSurfer", true,
        "reading an SGI image of 2-byte pixels whose rows have 16,384 to 32,767 pixels fails on the first row (getrow: error on read of row, status 1) after reading the rest of the file into the row's buffer";
    FS_724 = "FS-724", "FreeSurfer", true,
        "reading an SGI image of 2-byte pixels whose rows have 16,384 to 32,767 pixels, with more of the file left than the row holds, writes the rest of the file past the row's buffer: memory corruption or a crash before the read fails";
    FS_725 = "FS-725", "FreeSurfer", true,
        "writing an SGI image (.rgb) that cannot be created prints iopen: can't open output file (null), without the file's name";
    FS_726 = "FS-726", "FreeSurfer", true,
        "reading a run-length SGI image whose row is longer than the reader's buffer, or whose runs go past the row's width or the buffer's end, reads and writes past the reader's memory: memory corruption, wrong pixels or a crash";
    FS_727 = "FS-727", "FreeSurfer", true,
        "reading an SGI image can leave pixels that no read gave (a run-length row of length -1 or shorter than the width, a row of 32,768 or more 2-byte pixels, runs expanded from bytes no read gave): their values are memory contents";
    FS_728 = "FS-728", "FreeSurfer", true,
        "reading an SGI image of 2-byte pixels whose rows have 32,768 pixels or more reads only part of each row; the rest of the row is what the reader's buffer held before";
    FS_729 = "FS-729", "FreeSurfer", true,
        "reading a run-length SGI image in the big-endian order (SGI's standard files) converts its tables past their memory: memory corruption, a crash or a hang";
    FS_730 = "FS-730", "FreeSurfer", true,
        "writing an image volume as an SGI image (.rgb) wider or taller than 65,535 pixels stores its sizes modulo 65,536: a wrong file, or img_seek: row number out of range (status 1)";
    FS_731 = "FS-731", "FreeSurfer", true,
        "writing a volume as an image file reports success (0) when the image is not written: the file cannot be opened, the format refuses the image (PGM, PPM, a JPEG or MATLAB name of a volume that is not of bytes), or a HIPS name, which writes nothing";
    FS_732 = "FS-732", "FreeSurfer", true,
        "writing a volume of a type image files do not take (16-bit, 64-bit, RGB and other types, with at least one row) as an image file goes on after MRItoImage's error: a crash (signal 11), or for PGM and PPM names the format's refusal and ImageFree: null pointer";
    FS_733 = "FS-733", "FreeSurfer", true,
        "writing a volume 32,768 voxels wide or wider as an ITK warp (a NIfTI displacement field) stores its width in the header's 16-bit field modulo 65,536 (negative, or a smaller width): a file ITK misreads";
    FS_734 = "FS-734", "FreeSurfer", true,
        "reading a NRRD volume of signed 8-bit, unsigned 16-bit or unsigned 32-bit samples stores them in a voxel type that cannot hold every value (unsigned bytes, signed 16-bit, signed 32-bit): negative 8-bit samples read as 256 plus the value, unsigned samples past the signed range read as negative numbers";
    FS_735 = "FS-735", "FreeSurfer", true,
        "reading a NRRD volume of unsigned 64-bit samples stores them as signed 64-bit voxels: samples past 2^63 - 1 read as negative numbers";
    FS_736 = "FS-736", "FreeSurfer", true,
        "reading a NRRD volume takes the file's space origin (the first voxel's position) as the volume's centre, the voxel sizes from the diagonal of the space directions alone and the axes' directions from the space's name alone (RAS, LAS or LPS; another space keeps the default coronal axes), and keeps LPS and LAS coordinates unconverted: every NRRD volume lies half its extent off, and oblique or flipped volumes get wrong axes and zero or negative voxel sizes";
    FS_737 = "FS-737", "FreeSurfer", true,
        "reading a NRRD volume without a space origin gives the volume a NaN centre";
    FS_738 = "FS-738", "FreeSurfer", true,
        "reading a NRRD volume one of whose first three axes has no space direction (none, or no space directions at all) gives NaN voxel sizes";
    FS_739 = "FS-739", "FreeSurfer", true,
        "reading a NRRD volume of 2^31 samples or more, or with an axis of 2^31 samples or more, indexes the samples in 32-bit arithmetic (and cuts the axis to 32 bits): reads outside the data, a crash";
    FS_740 = "FS-740", "FreeSurfer", true,
        "refusing a NRRD file that is not a volume (other than three or four axes in a three-dimensional space), the element count and element size it prints are cut to 32 bits (wrong, or negative, from 2^31 on)";
    FS_741 = "FS-741", "FreeSurfer", true,
        "reading a NRRD volume of signed or unsigned 64-bit samples stores each sample's low 32 bits as a 32-bit number, one after another from the start of its row, in a volume of 64-bit voxels: the voxels hold pairs of other samples' low halves, and the second half of every row zeros";
    FS_742 = "FS-742", "FreeSurfer", true,
        "reading a MINC volume of signed bytes stores its values as unsigned bytes: a negative value reads as 256 plus the value";
    FS_743 = "FS-743", "FreeSurfer", true,
        "reading a MINC volume of unsigned 16-bit integers stores its values as signed 16-bit voxels: values above 32,767 read as the value minus 65,536";
    FS_744 = "FS-744", "FreeSurfer", true,
        "reading a MINC volume of 32-bit integers stores each value as a 32-bit number, one after another from the start of its row, in a volume of 64-bit voxels: the voxels hold pairs of other values, the second half of every row zeros, and unsigned values above 2^31 - 1 negative";
    FS_745 = "FS-745", "FreeSurfer", true,
        "reading a MINC file of five or more dimensions reads the names of its dimensions past the four the reader gives (memory contents): a crash, or the file refused after a read of what memory names";
    FS_746 = "FS-746", "FreeSurfer", true,
        "writing a volume of 64-bit integers (long) as MINC writes the 32-bit numbers in the first half of each row's bytes, one to a voxel: the halves of other voxels, wrong values";
    FS_747 = "FS-747", "FreeSurfer", true,
        "writing a volume of 32-bit integers as MINC takes the file's valid range from the values rounded to floats: past 2^24 the values lie outside the file's valid range, and with values near the 32-bit limits the range passes them and every voxel is written as -2147483648";
    FS_748 = "FS-748", "FreeSurfer", true,
        "writing a float volume as MINC whose first voxel is NaN gives the file a valid range of NaN (with volume_io's message: Volume has invalid min and max voxel value), whatever the other voxels hold";
    FS_749 = "FS-749", "FreeSurfer", true,
        "reading a GCA atlas (.gca, .gcz) whose node grid or prior grid sizes, as the file stores them, differ from the sizes its spacings give (a spacing that is not a whole number, a training volume whose width is not a multiple of the node spacing) reads the file's nodes and priors with the sizes the spacings give: every value after the first difference is read from the wrong place";
    FS_750 = "FS-750", "FreeSurfer", true,
        "reading a GCA atlas that ends inside its nodes, priors or tagged parameters takes the missing numbers from memory contents (label counts among them, so the reading can go on far past the end)";
    FS_751 = "FS-751", "FreeSurfer", true,
        "reading a GCA atlas keeps a prior's label count, a classifier's neighbour label counts and every label in 16 bits: a count or label of 32,768 or more (65,536 or more for a label) becomes another number, and a count read so reads the rest of the file from the wrong place";
    FS_752 = "FS-752", "FreeSurfer", true,
        "reading a GCA atlas of 101 to 109 inputs whose file holds the MR parameters (TR, flip angle, TE per input) writes them past the room for 100: other inputs' parameters and the atlas's direction cosines, centre, sizes and voxel sizes are overwritten (unless the file gives the direction cosines after the parameters)";
    FS_753 = "FS-753", "FreeSurfer", true,
        "reading a GCA atlas of more than 46,340 inputs computes the number of covariance values per class in 32 bits, which overflows: an allocation error that prints the wrong count, or a smaller allocation the reading writes past (memory corruption, a crash)";
    FS_754 = "FS-754", "FreeSurfer", true,
        "a GCA atlas whose prior grid has a voxel-to-RAS matrix with no inverse (a prior spacing or voxel size of 0, direction cosines of length 0 or linearly dependent, NaN among them) crashes the program that reads it";
    FS_755 = "FS-755", "FreeSurfer", true,
        "reading a GCA atlas with a negative neighbour label count ends the program with an allocation error whose count is part of a memory address, not the count";
    FS_756 = "FS-756", "FreeSurfer", true,
        "reading a GCA atlas allocates a node's classes before reading them: a class count, or a count of inputs, beyond the machine's memory gives an allocation error or the reading of a file that ends (memory contents), depending on the machine";
    FS_757 = "FS-757", "FreeSurfer", true,
        "reading a GCA atlas whose node grid reaches past its prior grid (a prior spacing larger than its sizes allow, or the sizes FS-749 reads) reads priors outside the prior grid for the class weights: memory contents or a crash";
    FS_759 = "FS-759", "FreeSurfer", true,
        "reading a GCA atlas of more than 109 inputs whose file holds the MR parameters overwrites the atlas's internal references with them: the program crashes";
    FS_760 = "FS-760", "FreeSurfer", true,
        "reading a volume whose header asks for millions of frames (or making a volume of that many): FreeSurfer keeps and fills about 1.6 kB of memory for each frame before it reads a voxel (3.2 GB for 2,000,000 frames of one voxel each), so past the machine's memory it ends at once (MRIalloc: could not allocate <n> frame, status 254; 449,657,401 frames) and below it fills the memory (12,000,000 frames: more than 12 GiB): the outcome depends on the machine";
    FS_841 = "FS-841", "FreeSurfer", true,
        "reading a float volume with non-finite voxels (NaN or infinite) through MRIread, MRIreadEx or MRIremoveNaNs on several threads: the voxel its 'NaN found at voxel' line names, and how many such lines it prints, depend on the threads' timing when those voxels lie in more than one column of x (the count and the voxels' new values do not)";
    FS_842 = "FS-842", "FreeSurfer", true,
        "adding a command line to a volume that already records 1,000 (MRIaddCommandLine, which every program calls on the volume it writes): after its error message FreeSurfer writes past the volume's table of command lines, so the count of lines becomes memory contents and a later line or the volume's writing can crash or write garbage";
    FS_843 = "FS-843", "FreeSurfer", true,
        "reordering a volume's axes (MRIreorder, mri_convert -r): dimension numbers other than 1, 2 and 3 whose sizes' product and sum both come to 6 in 32-bit arithmetic pass FreeSurfer's check and crash the program";
    FS_844 = "FS-844", "FreeSurfer", true,
        "reordering a volume's axes into a given volume with fewer frames than the source reads memory past that volume's slices: a crash or memory corruption";
    FS_845 = "FS-845", "FreeSurfer", true,
        "reordering a volume's axes into a given volume of another voxel type writes the source's voxels with the source's voxel size at the destination's rows: the values misplaced, and past the destination's voxels for a smaller type";
    FS_846 = "FS-846", "FreeSurfer", true,
        "a selective-average volume (FS-FAST's selxavg) whose name with .dat takes 1,000 bytes or more: FreeSurfer writes the header's name past its buffer: memory corruption or a crash";
    FS_847 = "FS-847", "FreeSurfer", true,
        "reading a selective-average header with more than 10 gamma functions: FreeSurfer writes their parameters over the header's other values (the null condition, the noise order, the arrays' places) and past the header beyond 20";
    FS_848 = "FS-848", "FreeSurfer", true,
        "a selective-average header whose counts ask for more than 2^31 numbers (its matrices of estimates, or its frames' powers): FreeSurfer's sizes wrap around in 32 bits, its numbers are written outside its arrays (a crash), and reading tries billions of numbers";
    FS_849 = "FS-849", "FreeSurfer", true,
        "writing a selective-average header whose lists hold fewer numbers than its counts reads past them: memory contents written, or a crash";
    FS_850 = "FS-850", "FreeSurfer", false,
        "removing a label's overlap with another (LabelRemoveOverlap, mri_label2label and mri_cor2label --ring): points without a surface vertex match each other, so every such point is removed when the other label has one (kept: the programs that call it pass surface labels, whose points all have vertices)";
    FS_851 = "FS-851", "FreeSurfer", true,
        "reading a GCA morph (.m3z, .m3d) or warp volume whose header asks for millions of nodes: FreeSurfer keeps and fills 264 bytes of memory for each node before it reads one (550 MB for 128 x 128 x 128 nodes), so past the machine's memory it ends (GCAMalloc: could not allocate ...) or the system ends it, and below it fills the memory: the outcome depends on the machine";
    FS_852 = "FS-852", "FreeSurfer", true,
        "reading a GCA morph with SHOW_NEG set on several threads: its lines naming each node whose volume turned negative come in the threads' order when those nodes lie in more than one column of x (which lines are printed does not depend on the threads)";
    FS_853 = "FS-853", "FreeSurfer", true,
        "reading a GCA morph whose spacing is 1,291 or more (or -1,291 or less): the cube of the spacing, which sets every node's original volume, is computed in 32 bits and wraps around: wrong volumes, Jacobians and negative-node counts";
    FS_854 = "FS-854", "FreeSurfer", true,
        "reading a compressed GCA morph (.m3z) whose compressed data is damaged after its nodes: the reading of its tags never ends, or ends as memory contents decide";
    FS_855 = "FS-855", "FreeSurfer", true,
        "reading an MGH or NIfTI warp volume as a GCA morph when the volume has no morph geometries (its geometry tag missing): the geometries' validity and sizes are memory contents, which the RAS warp formats and the node-coordinate frames use and which writing the morph carries into its outputs (the sizes printed, an .m3z's geometry tag, a warp volume's tags); and those frames of a morph whose image geometry has a size of 0 or less crash the program";
    FS_856 = "FS-856", "FreeSurfer", true,
        "writing a three-frame volume as a GCA morph (an .m3z or .m3d name, or the morph type asked for): success is reported whatever the morph's writer did: a file that cannot be made, a warp volume whose write fails, or a name of another format, for which nothing is written and nothing is said";
    FS_857 = "FS-857", "FreeSurfer", true,
        "the inverse sample of a GCA morph whose spacing is 0 (an atlas voxel to the image, as the atlas programs ask it) divides by the spacing in integers: the program crashes";
    FS_858 = "FS-858", "FreeSurfer", true,
        "reading a linear transform file (.lta) whose type is 11, the GCA morph's type, as a transform: every later use treats the linear transform as a morph: memory contents or a crash";
    FS_859 = "FS-859", "FreeSurfer", true,
        "using a linear transform file that holds no transform (nxforms = 0) as a transform (sampling a point, its geometries): the first transform is read past the array: memory contents or a crash";
    FS_860 = "FS-860", "FreeSurfer", true,
        "freeing a transform that was never read (a transform file that could not be read): the program crashes";
    FS_861 = "FS-861", "FreeSurfer", true,
        "the inverse sample of a GCA morph with no nodes (a grid of size 0) reads a node past the grid: memory contents or a crash";
    FS_862 = "FS-862", "FreeSurfer", true,
        "the nearest-voxel sample of a GCA morph's inverse (an image voxel to the atlas, as the atlas programs ask it) at a point within half a voxel of the image's far face reads one voxel past the inverse: another voxel's value, or memory contents past the last slice";
    FS_863 = "FS-863", "FreeSurfer", true,
        "reading a TIFF image whose last page's link to the next cannot be read, or asking for pages past those read: FreeSurfer writes and reads its memory past the pages it counted (a crash or wrong frames)";
    FS_864 = "FS-864", "FreeSurfer", true,
        "reading a TIFF image with frames outside its pages (a frame number past the last page, or a range ending past it): FreeSurfer reads memory contents for the missing pages, or makes an image of no frames or of a negative number of frames (the program then ends on its allocation)";
    FS_865 = "FS-865", "FreeSurfer", true,
        "reading or writing a TIFF image whose pages do not fit the image FreeSurfer makes for them (a later page larger than the first, rows longer than the image's at its last row, 1-bit rows at the image's end, grey tiles, 4-sample rows of fewer than 8 bits a sample, a width of 0): FreeSurfer reads or writes past the image's memory (a crash or memory corruption)";
    FS_866 = "FS-866", "FreeSurfer", true,
        "reading a 1-bit TIFF image: each row is unpacked to a whole number of bytes, so up to 7 pixels past the width spill into the next row (for top-left images the row already read), and a fill order of low bit first is applied a second time (the pixels of each byte mirrored)";
    FS_867 = "FS-867", "FreeSurfer", true,
        "reading a TIFF image: whether a page of separate planes is refused, and whether a 1-bit image's fill order of low bit first is taken into account, depends on memory contents (the same file is refused or read as contiguous planes from one call to another)";
    FS_868 = "FS-868", "FreeSurfer", true,
        "reading a TIFF image with a page of separate planes: after its message (PLANARCONFIG_SEPARATE unsupported) the program ends on an allocation of 2^64 - 3 bytes with that error's code (status 253), or goes on with an image of no pixels";
    FS_869 = "FS-869", "FreeSurfer", true,
        "reading several pages of a TIFF image: each page is placed after width x height x samples x (bits / 8) bytes for each page before it, so 1-bit pages all land on the first frame and 4-sample pages a third past their frames; the check that the pages have the same size misses the last page and pages of the same size but another shape";
    FS_870 = "FS-870", "FreeSurfer", true,
        "reading a tiled TIFF image: the tiles of a row are counted as width / tile width + 1, one too many when the width is a multiple of the tile width (every tile after the first row misplaced or dropped); every tile is placed as 3-byte pixels whatever its samples and bits, and a bottom-left orientation is read as top-left";
    FS_871 = "FS-871", "FreeSurfer", true,
        "reading a tiled TIFF image whose tile cannot be read, whose tiles have a width or length of 0, or whose tiles cannot be held in memory: FreeSurfer copies memory contents, divides by zero, never ends, or reads into no memory (a crash)";
    FS_872 = "FS-872", "FreeSurfer", true,
        "reading a TIFF image of samples FreeSurfer's image cannot hold (grey samples of other than 1, 8, 16, 32 or 64 bits, colour samples of other than 8 bits): the rows are stored as they come in an image of bytes or of 3-byte pixels, packed or past the rows: wrong pixels";
    FS_873 = "FS-873", "FreeSurfer", true,
        "reading a TIFF image: a field the page does not hold and libtiff gives no default for (the photometric interpretation, the compression, the size of a page that could not be read) is printed (Gdiag's verbose lines) or used as the image's size from memory contents";
    FS_874 = "FS-874", "FreeSurfer", true,
        "writing a TIFF image: images of bytes are labelled signed (SampleFormat 2) and floating-point images are labelled as signed integers (a second SampleFormat replaces the first): other readers take bytes above 127 as negative and floats as integers";
    FS_875 = "FS-875", "FreeSurfer", true,
        "copying a GCA morph into a new one (a transform copied, as concatenating transforms does): the copy keeps neither the morph's inverse (its index volumes) nor its affine matrix, so the copy has no inverse and is written without its affine";
    FS_876 = "FS-876", "FreeSurfer", true,
        "copying a transform into one of the other kind (a linear transform array into a GCA morph, or the reverse): FreeSurfer copies into the other structure's memory (a crash or memory corruption)";
    FS_877 = "FS-877", "FreeSurfer", true,
        "reading a stacked autoencoder (.ae, .sae, .csae) whose first line does not hold its five numbers (window half-width, layer count, scale, type, levels): after a warning the reading goes on with memory contents for the numbers missing";
    FS_878 = "FS-878", "FreeSurfer", true,
        "reading a stacked autoencoder whose file ends before a layer it announces, whose layer matrices cannot be read or made, or whose check of a one-voxel window has no first layer: FreeSurfer crashes";
    FS_879 = "FS-879", "FreeSurfer", true,
        "reading a stacked autoencoder whose window, input count, frame count or later layer's kernel does not fit a 32-bit integer: the sizes wrap around";
    FS_880 = "FS-880", "FreeSurfer", true,
        "reading a stacked autoencoder as a volume when a layer's weight matrix has fewer inputs than the window (or the kernel through the layer before) needs: the voxels take the next hidden units' weights";
    FS_921 = "FS-921", "FreeSurfer", true,
        "reading a later layer of a stacked autoencoder as a volume (frame #1 and on): the volume's header takes the extent of the autoencoder's training volume while its voxels are the kernel's, so the header and the voxels disagree (reads past the voxels, and the next layer's kernel sized from that extent)";
    FS_922 = "FS-922", "FreeSurfer", true,
        "reading a stacked autoencoder whose window is one voxel and whose levels are 0 or fewer: the check run on reading writes its first input outside the layer's memory (memory corruption or a crash)";
    FS_923 = "FS-923", "FreeSurfer", true,
        "reading a stacked autoencoder whose window is one voxel, with one level and no hidden units: the check run on reading reads the first weight of a matrix that has none (a crash)";
    FS_924 = "FS-924", "FreeSurfer", true,
        "reading a binary matrix (MatrixReadFrom: the layers of an autoencoder file) from a file that ends early, when the matrix's size asks for a million numbers or more past the end (a size read from misaligned bytes asks for up to two billion): an error line for each number and a matrix of that size filled from memory contents (billions of lines, gigabytes of memory)";
    FS_925 = "FS-925", "FreeSurfer", true,
        "reading a stacked autoencoder as a volume when a layer's weight matrix has fewer inputs than the window (or the kernel through the layer before) needs: the last hidden unit's voxels take memory contents past the matrix";
    FS_926 = "FS-926", "FreeSurfer", true,
        "allocating a matrix of many rows (a size read from a damaged or misaligned file, such as a billion rows of no numbers): FreeSurfer asks for 8 bytes per row before any number (gigabytes), so whether it goes on or crashes depends on the machine's memory";
    FS_927 = "FS-927", "FreeSurfer", true,
        "reading a later layer of a stacked autoencoder as a volume (frame #1 and on) when the autoencoder's stored extent is larger than the layer's kernel (as for any autoencoder trained on a volume): the volume's header names more voxels than its memory holds, so the reading goes on with memory contents or crashes";
    FS_928 = "FS-928", "FreeSurfer", true,
        "converting a linear transform from RAS to voxels without a source volume, composing a linear transform into a destination that holds a GCA morph, or making the density map of a linear transform that cannot be applied (a singular matrix): FreeSurfer dereferences a null pointer or writes into the morph's memory (a crash or memory corruption)";
    FS_929 = "FS-929", "FreeSurfer", true,
        "writing a warp volume (MGH or NIfTI) whose morph geometries were never given: one read without its geometry tag (an MGH warp volume, or a NIfTI displacement field without FreeSurfer's header extension), or a GCA morph read from such a volume and written as a warp volume: the geometries' validity and sizes written into the file's tags, and a NIfTI output's displacements when FreeSurfer converts them to RAS through those geometries, are memory contents";
    FS_930 = "FS-930", "FreeSurfer", true,
        "resampling a volume through a GCA morph (onto the atlas, or back onto the image) with an interpolation the sampler does not support (sinc), or a volume type it does not read: each voxel whose sample fails (one error line each) takes the value of the voxel before it instead of a value of its own";
    FS_931 = "FS-931", "FreeSurfer", true,
        "resampling a volume through a GCA morph when the first voxel sampled fails (an unsupported interpolation such as sinc, or an unsupported volume type): that voxel, and those after it until one is sampled, take memory contents";
    FS_932 = "FS-932", "FreeSurfer", true,
        "resampling a volume of more than one slice onto a GCA morph's atlas: every atlas voxel whose point falls at or below the volume's first slice (between -1 and 0, the first slice itself included) is 0, while points down to -1 along the other two axes take the edge voxels' values (an identity morph loses the first slice)";
    FS_933 = "FS-933", "FreeSurfer", true,
        "resampling a volume through a GCA morph of spacing 0 (or sampling it at a point that is not a number) whose grid has no nodes along one of its axes: FreeSurfer reads outside the morph's nodes (a crash)";
    FS_934 = "FS-934", "FreeSurfer", true,
        "composing a GCA morph with a linear transform array whose transforms do not chain (one's destination is not the next one's source or destination): after the error line FreeSurfer reads the reduced array it did not get (a crash)";
    FS_935 = "FS-935", "FreeSurfer", true,
        "composing a GCA morph of spacing 0 with linear transforms: FreeSurfer divides the atlas extent by the spacing as integers (a division by zero: a crash)";
    FS_936 = "FS-936", "FreeSurfer", true,
        "replacing a GCA morph by its inverse when the morph has no inverse yet and the volume its image geometry names cannot be read: after the error line FreeSurfer keeps no morph in the transform, and its next use crashes";
    FS_937 = "FS-937", "FreeSurfer", true,
        "reordering all four dimensions of a volume (mri_convert --reorder4) with an order value outside 1 to 4: FreeSurfer reads memory outside its arrays for the result's extents and the voxels' places (undefined behaviour: memory contents or a crash)";
    FS_938 = "FS-938", "FreeSurfer", true,
        "reordering all four dimensions of a volume (mri_convert --reorder4) with an order that repeats a dimension: FreeSurfer silently makes a volume with that dimension twice, each voxel at the place its repeated index gives (a place reached several times keeps the last value, the others stay 0)";
    FS_939 = "FS-939", "FreeSurfer", true,
        "moving a surface through a GCA morph (mri_normalize -surface with a morph): a vertex outside the morph's grid, or next to a node of invalid position, silently gets the position of the last vertex the morph moved";
    FS_940 = "FS-940", "FreeSurfer", true,
        "moving a surface through a GCA morph: a vertex outside the morph's grid, or next to a node of invalid position, before any vertex the morph could move gets a position from memory contents";
    FS_941 = "FS-941", "FreeSurfer", true,
        "moving a surface through a RAS-to-RAS linear transform with a volume given (mris_sphere's transform option): the warning that the volume's centre differs from the centre of the volume the surface was made on never appears for different centres (only for a centre that is not a finite number), though the surface is then shifted";
    FS_942 = "FS-942", "FreeSurfer", true,
        "moving a surface through a linear transform of a type other than voxel-to-voxel or RAS-to-RAS (a physical-voxel or coronal transform file): the program crashes at the first vertex that is not ripped";
    FS_943 = "FS-943", "FreeSurfer", false,
        "moving a surface through a RAS-to-RAS linear transform with a volume given: the warning that the volume's centre differs from the transform's source volume never appears for different centres (only for a centre that is not a finite number); kept, as a RAS-to-RAS transform does not depend on its source's centre (the warning would be wrong for the usual transform from the raw volume to the conformed one)";
    FS_944 = "FS-944", "FreeSurfer", true,
        "reading a GE ROI series (mri_convert --roi): a named file that ends before the image's width or height (shorter than 16 bytes) gives a width or height from memory contents";
    FS_945 = "FS-945", "FreeSurfer", true,
        "reading a GE ROI series: the first slice file read that ends before its pixel data offset (shorter than 8 bytes) reads its pixels from an offset made of memory contents";
    FS_946 = "FS-946", "FreeSurfer", true,
        "reading a GE ROI series: a slice file that ends before its pixel data offset after another slice was read takes the offset's missing bytes from the earlier slice's offset, in reversed byte order: its pixels are read from an unrelated place";
    FS_947 = "FS-947", "FreeSurfer", true,
        "reading a GE ROI series whose named file asks for a volume of more than 16 GiB: FreeSurfer clears the whole volume before reading a slice, so it goes on or exhausts the machine's memory depending on the machine";
    FS_948 = "FS-948", "FreeSurfer", false,
        "counting the items of a stats table's first line reads past the end of the line, through memory the program does not use, up to the next blank or tab: the count is the same";
    FS_949 = "FS-949", "FreeSurfer", true,
        "mri_convert --in_stats_table reads a .csv table twice, as CSV and then in FreeSurfer's own table format, and keeps the second: a CSV table fails to load or gives another table";
    FS_950 = "FS-950", "FreeSurfer", true,
        "mri_convert --in_stats_table of a .tsv or .tac table writes the table's volume to junk.mgz in the working directory (replacing a file of that name)";
    FS_1031 = "FS-1031", "FreeSurfer", true,
        "mri_convert --in_stats_table of a file name without an extension crashes";
    FS_1032 = "FS-1032", "FreeSurfer", true,
        "a stats table in FreeSurfer's format, or the template of --out_stats_table, that is empty (or cannot be read) has its columns counted from memory contents";
    FS_1033 = "FS-1033", "FreeSurfer", true,
        "the stats tables in FreeSurfer's format, and the template of --out_stats_table, count as rows the pieces of at most 99,999 bytes their lines are read in: a blank line counts as a row (a table with a trailing blank line fails to load), a longer line counts as several, and the columns are counted from the first line's first 99,999 bytes only";
    FS_1034 = "FS-1034", "FreeSurfer", true,
        "a word of more than 99,999 bytes in a stats table in FreeSurfer's format, or in the template of --out_stats_table, is written past the reader's buffer (a crash or corrupted memory)";
    FS_1035 = "FS-1035", "FreeSurfer", true,
        "mri_convert --in_stats_table of an empty .csv table (no line) crashes";
    FS_1036 = "FS-1036", "FreeSurfer", true,
        "mri_convert --in_stats_table of a .csv table with a row of fewer fields than its first line reads past the row (a crash or memory contents read as numbers)";
    FS_1037 = "FS-1037", "FreeSurfer", true,
        "mri_convert --in_stats_table of a .tac table of one column reads a second column's name from memory contents (a crash or a comparison of memory)";
    FS_1038 = "FS-1038", "FreeSurfer", true,
        "mri_convert's --rescale, -sc (--scale), -osc (--out-scale), --rescale-voxel and -dcm2niix-opts crash when the command line ends before their arguments";
    FS_1039 = "FS-1039", "FreeSurfer", true,
        "mri_convert copies a name argument of 1,024 bytes or more (2,000 or more for --new-transform-fname) past the end of its buffer (a crash or corrupted memory)";
    FS_1040 = "FS-1040", "FreeSurfer", true,
        "mri_convert --rescale-voxel with an index that is not a number uses memory contents for that index";
    FS_1041 = "FS-1041", "FreeSurfer", true,
        "mri_convert -f (--frame) with more than 2,000 frame numbers writes them past the end of its list (a crash or corrupted memory)";
    FS_1042 = "FS-1042", "FreeSurfer", true,
        "mri_convert --debug crashes when debug.gdb cannot be created in the working directory";
    FS_1043 = "FS-1043", "FreeSurfer", true,
        "mri_convert --left-right-reverse crashes when no axis of the input volume points left or right";
    FS_1044 = "FS-1044", "FreeSurfer", true,
        "mri_convert --new-transform-fname with a name of 1,024 bytes or more writes it past the volume's transform-name field (corrupted memory or a crash)";
    FS_1045 = "FS-1045", "FreeSurfer", true,
        "mri_convert's warning that a volume's axes are not orthogonal never checks the second against the third axis (it checks the first against the third twice): a volume whose only non-orthogonal pair is the second and third gets no warning";
    FS_1046 = "FS-1046", "FreeSurfer", true,
        "mri_convert --invert_transform of a linear transform without a source geometry and with a name of 505 bytes or more writes the name of the volume it then looks for past its buffer (corrupted memory or a crash)";
    FS_1047 = "FS-1047", "FreeSurfer", true,
        "mri_convert --like (--out_like) crashes when the volume it names cannot be read, where the input is resampled into it (with or without a transform)";
    FS_1048 = "FS-1048", "FreeSurfer", true,
        "mri_convert applying a nonlinear morph inverted (-ait) writes the result also to t.mgz in the working directory (replacing a file of that name)";
    FS_1049 = "FS-1049", "FreeSurfer", true,
        "mri_convert --ascii, --ascii+crsf and --ascii-fcol crash when the output file cannot be created";
    FS_1050 = "FS-1050", "FreeSurfer", true,
        "mri_convert --out_stats_table crashes after creating the output file when no table can be made from the volume (its --like template cannot be read or does not fit the volume)";
    FS_1051 = "FS-1051", "FreeSurfer", true,
        "mri_convert --split writes a frame's file name of 1,024 bytes or more past its buffer (corrupted memory or a crash)";
    FS_1052 = "FS-1052", "FreeSurfer", true,
        "mri_convert crashes when a step gives no volume and the program goes on with it (an upper threshold, upsampling, a label swap, a reduction, a crop, a downsampled template, a morph that cannot be applied, a frame copy)";
    FS_1053 = "FS-1053", "FreeSurfer", true,
        "mri_convert --upsample, --conform and --downsample (-ds, -dsold) print the new volume's geometry with a validity flag (valid) that FreeSurfer never sets: the printed value is memory contents";
    FS_1054 = "FS-1054", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series whose slice file does not start with GDF FILE VERSION (an empty file or a folder included) crashes while it prints its error message (a segmentation fault); corrected: the message otl slice <n> does not appear to be a GDF file and status 1";
    FS_1055 = "FS-1055", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series with an outline of the colour table's entry 5307 (rh-unc in FreeSurferColorLUT.txt): that entry's score is never reset from one voxel to the next, so it adds up over the slice (scanned column by column) and the label takes every voxel scanned after its sum passes their own scores; its value before the first voxel is memory never written (0 under reproduce); corrected: each voxel scored afresh";
    FS_1056 = "FS-1056", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series: an outline point of a known label with a coordinate outside 0 to 511 is written outside a 512 x 512 array of FreeSurfer's (undefined behaviour; the array is never read, and the official build leaves it and its writes out, so its results do not change); not written in larmorx";
    FS_1057 = "FS-1057", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series into a volume less than 171 voxels wide or high (its size from --in_like) reads the labels of the voxels whose place in the outlines' 512 x 512 space falls outside the outline field (twice the volume's width by twice its height) from memory FreeSurfer does not own (arbitrary labels or a crash); 0 there in larmorx";
    FS_1058 = "FS-1058", "FreeSurfer", false,
        "mri_convert reading an outline (.otl) series into a volume whose width (height) does not divide 512 samples the outlines' 512 x 512 space at whole steps of 512 divided by the width, rounded down: a width of 300 samples the first 300 columns only, and a width above 512 samples the first column for every voxel; kept until measured on real outline files (rule D)";
    FS_1059 = "FS-1059", "FreeSurfer", false,
        "mri_convert reading an outline (.otl) series weighs a voxel's diagonal neighbours as its side neighbours (0.5) when it chooses the voxel's label from the outlines' claims, though FreeSurfer defines a diagonal weight of 0.707 for them; kept until measured on real outline files (rule D)";
    FS_1060 = "FS-1060", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series checks for an exterior or cortex label that follows other labels with an inverted condition: its warning (label ... following non-exterior labels in slice <n>) is printed for a label that follows one holding all four words Exterior, exterior, Cortex and cortex, never where it is meant; corrected: printed when a label holding Exterior, exterior, Cortex or cortex follows another label";
    FS_1141 = "FS-1141", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series of ascii points: a point line that does not hold two numbers leaves the coordinates it lacks as memory never written; 0 in larmorx";
    FS_1142 = "FS-1142", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series with a slice count below 1 (--in_k_count 0) prints its error couldn't find any file between <first> and <last> with a first name never written (memory contents); printed empty in larmorx";
    FS_1143 = "FS-1143", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series keeps every slice file open: past the process's limit of open files (1,024 by default) the later slices are left empty, without a message; every slice read in larmorx";
    FS_1144 = "FS-1144", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series fills each outline's region with a recursion as deep as the region is large: a region of more than about 170,000 places of the outline field (twice the volume's width by twice its height; an outline whose seed lies outside it, or an outline of no points, in a volume 256 voxels wide or more) overflows a default 8 MiB stack and the program crashes; filled in larmorx";
    FS_1145 = "FS-1145", "FreeSurfer", true,
        "mri_convert reading an outline (.otl) series into a volume whose outline field (twice its width by twice its height, 75 bytes a place) passes the machine's memory: FreeSurfer's outcome depends on the machine (an error, or the program killed); refused in larmorx as by a machine without that memory (error allocating claim field)";
    FS_1146 = "FS-1146", "FreeSurfer", true,
        "mri_info --ysize and --zsize print the column voxel size (the same as --xsize and --cres), not the row and slice sizes; corrected: --ysize prints the row size as --rres does, --zsize the slice size as --sres does";
    FS_1147 = "FS-1147", "FreeSurfer", true,
        "mri_info -it (--in_type) has no effect: each volume is read as the type its name gives; corrected: read as the type given";
    FS_1148 = "FS-1148", "FreeSurfer", true,
        "mri_info crashes on a morph whose extension mixes upper and lower case (.M3z, .m3D): its type is a morph, but its report is that of a volume never read (the --format report aside); corrected: reported as a morph, as .m3z and .M3Z are";
    FS_1149 = "FS-1149", "FreeSurfer", true,
        "mri_info with more than 100 input volumes writes the names past the 100th over other settings of the program: its result then depends on its build (other options turned on, more messages, or a crash past about a thousand); larmorx reports every input";
    FS_1150 = "FS-1150", "FreeSurfer", true,
        "mri_info crashes when -it (--in_type) is the last argument, and when --otags is the last argument and the tag report is reached (no file name follows them)";
    FS_1151 = "FS-1151", "FreeSurfer", true,
        "mri_info --otags with a file that cannot be created writes nothing and says nothing: the report follows as if the tags were saved; corrected: ERROR: could not open <file> and status 1";
    FS_1152 = "FS-1152", "FreeSurfer", true,
        "mri_info --ras2vox and --ras2vox-tkr crash on a volume whose voxel-to-RAS matrix (or tkregister matrix) cannot be inverted, as with a voxel size of 0";
    FS_1153 = "FS-1153", "FreeSurfer", true,
        "mri_info --stats divides each frame's sum by the voxel count of a frame in a 32-bit integer, which wraps past 2,147,483,647 voxels: a wrong (or negative, or infinite) mean; corrected: the count in 64 bits";
    FS_1154 = "FS-1154", "FreeSurfer", true,
        "mri_add_xform_to_header with a transform name of 1,024 bytes or more passes the room the volume's header has for it: the official build stops with *** buffer overflow detected ***: terminated (status 134, nothing written); corrected: the whole name written";
    FS_1155 = "FS-1155", "FreeSurfer", true,
        "mri_add_xform_to_header ends with exit status 0 when its output cannot be written (a folder that does not exist, a file it may not write, an unknown format): only the writer's messages tell; corrected: status 1 after them";
    FS_1156 = "FS-1156", "FreeSurfer", true,
        "mri_add_xform_to_header writing a COR folder's COR-.info whose path (the folder's name with /COR-.info) has 1,024 bytes or more passes FreeSurfer's buffer: the official build stops with *** buffer overflow detected ***: terminated (status 134, nothing written); corrected: the file written";
    FS_1157 = "FS-1157", "FreeSurfer", true,
        "mri_add_xform_to_header writing a COR folder's COR-.info writes the pixel size as the slice thickness (thick): a volume whose slices are thicker or thinner than its pixels reads back with the pixel size as its thickness; corrected: the slice thickness";
    FS_1158 = "FS-1158", "FreeSurfer", true,
        "mri_add_xform_to_header writing a COR folder's COR-.info writes the transform's name (its xform line) only when a transform was loaded: with -c (copy the name only) the name is lost unless the folder's own transform had loaded, and an empty name gives the line xform with nothing after it; corrected: the line is written whenever the name is not empty";
    FS_1159 = "FS-1159", "FreeSurfer", true,
        "lta_convert with an option that takes a value given last aborts (an option naming a file or the subject: basic_string::_M_construct null not valid, status 134) or crashes (--srcupsample, --srcdownsample, --trgupsample, --trgdownsample, --srcconform-size, --trgconform-size: status 139); corrected: ERROR: Option: <option> needs a value, status 1";
    FS_1160 = "FS-1160", "FreeSurfer", true,
        "lta_convert --srcconform-size and --trgconform-size read their value but do not step over it: the reading of the options stops at the value, and every option after it is ignored without a message (an --outlta after it writes nothing, and the program says successful); corrected: the value is stepped over";
    FS_1161 = "FS-1161", "FreeSurfer", true,
        "lta_convert --initk (ITK text transforms) takes the end of a file that ends with white space (the usual new line after the last line) as a repeat of its last line: a last FixedParameters line with a centre other than 0 applies the centre twice (a wrong translation), a last Parameters line rewrites the matrix with the last three numbers, a last Transform line or comment ends the program as an unknown line; corrected: the reading ends at the end of the file";
    FS_1162 = "FS-1162", "FreeSurfer", true,
        "lta_convert --initk never ends when a number of a Parameters or FixedParameters line is not a number and is not at the end of the file: the program repeats the line for ever; larmorx ends with ERROR readITK: cannot read <file>, status 1";
    FS_1163 = "FS-1163", "FreeSurfer", true,
        "lta_convert --inniftyreg, --inniftyreg2d, --initk and --invox given a file with fewer numbers than they need, or with text that is not a number, go on: a number not read keeps the value read before it (a row repeats the row before it), one before any number read is memory contents; corrected: ERROR <reader>: cannot read <file>, status 1";
    FS_1164 = "FS-1164", "FreeSurfer", true,
        "lta_convert with a transform that cannot be inverted (a singular NiftyReg, ITK or voxel-space input, --invert, --outniftyreg, --outitk, --outvox) goes on without its matrix and crashes where it writes it (status 139), or prints MatrixPrint: mat = NULL! and says successful when nothing is written; a singular voxel-space input gives the inverse's leftovers silently; corrected: ERROR <step>: the matrix cannot be inverted, status 1";
    FS_1165 = "FS-1165", "FreeSurfer", true,
        "lta_convert --infsl and --inreg given a file that does not read, and an .lta without a transform, go on and crash (status 139) after reading both volumes; corrected: ERROR <reader>: cannot read <file>, status 1";
    FS_1166 = "FS-1166", "FreeSurfer", true,
        "lta_convert's --srcupsample, --srcdownsample, --trgupsample and --trgdownsample accept factors that make no sense: a downsampling factor of 0 divides by 0 (status 136), a factor below 1 or one that makes a size pass 2,147,483,647 writes a geometry of sizes 0 or below, and a downsampling factor that does not divide every size prints ERROR: MRIdownsampleN: ... and goes on with the geometry unchanged (status 0); corrected: ERROR, status 1";
    FS_1167 = "FS-1167", "FreeSurfer", true,
        "lta_convert --srcconform-dc and --trgconform-dc on a geometry whose orientation does not give each axis its own main direction (an unknown orientation ???, as a transform without its volume's geometry has, or two axes along the same direction) read memory past the geometry's three axes: the conformed geometry holds memory contents; corrected: ERROR, status 1";
    FS_1168 = "FS-1168", "FreeSurfer", true,
        "lta_convert --subject with a name of 1,024 bytes or more copies it past the room the transform has for it (memory corruption: names of a few thousand bytes crash the program); larmorx keeps the whole name";
    FS_1169 = "FS-1169", "FreeSurfer", true,
        "lta_convert --sqrt (which prints the matrix's singular value decomposition, MATRIX SQRT not supported yet) puts the decomposition's left factor in place of the transform: every output written after the .lta (--outfsl, --outmni, --outreg, --outniftyreg, --outitk, --outvox) holds that factor instead of the transform; corrected: the outputs keep the transform";
    FS_1170 = "FS-1170", "FreeSurfer", true,
        "lta_convert stops reading its options at the first argument that does not start with a dash, without a message: that argument and every option after it are ignored, and the program goes on with what it read; corrected: ERROR: Option: <argument> unknown, status 1";
    FS_1171 = "FS-1171", "FreeSurfer", true,
        "fs_temp_file --base with a folder that does not exist, cannot be written or is empty makes its file elsewhere without a message: in the folder of the next of TMPDIR, TMP, TEMP and TEMPDIR that is set and writable, else in /tmp; corrected: Can not write to temporary directory <base>, status 1";
    FS_1173 = "FS-1173", "FreeSurfer", true,
        "getfullpath reads its name again as shell words: blanks split it (the first word is used, the next ones are taken as variable assignments or end the program with set: Variable name must begin with a letter. or ... must contain alphanumeric characters.), patterns (*, ?, [...], {...}) are matched against the files (set: No match., or if: Expression Syntax. for several), a leading ~ or =N is a home folder or the directory stack, a folder named +N is taken as the directory stack (pushd: Directory stack not that deep.), and an empty name ends with dirname's and if's errors, status 1; corrected: the name as given";
    FS_1174 = "FS-1174", "FreeSurfer", true,
        "getfullpath prints its result through tcsh's echo, which reads backslash sequences in it: a name or folder holding \\t, \\n, \\c, \\0nnn and the like prints a tab, a new line, nothing after it, a byte; corrected: the path as it is";
    FS_1175 = "FS-1175", "FreeSurfer", true,
        "getfullpath given a name that starts with a dash (other than - alone) passes it to dirname as options: dirname: invalid option, unrecognized option or missing operand, then if: Missing file name., status 1; corrected: the name as given";
    FS_1176 = "FS-1176", "FreeSurfer", true,
        "getfullpath reads the physical path of the name's folder again as shell words: several blanks or a tab in it print as one space, and pattern characters in it are matched against the files (echo: No match., status 1, when nothing matches); corrected: the path as it is";
    FS_1177 = "FS-1177", "FreeSurfer", true,
        "mri_vol2vol --crop without a target volume, an LTA or --downsample stops with ERROR: No target volume supplied. (status 1), although --crop makes its own target; corrected: the crop is made";
    FS_1178 = "FS-1178", "FreeSurfer", true,
        "mri_vol2vol: a target or registration name built from SUBJECTS_DIR, FSLDIR or FREESURFER_HOME (--fstarg, --tal, --mni152reg) of 2,000 bytes or more, or a --save-reg output name of 996 bytes or more: the official build aborts (*** buffer overflow detected ***: terminated, status 134); corrected: the whole name is used";
    FS_1179 = "FS-1179", "FreeSurfer", true,
        "mri_vol2vol --downsample with a factor of 0 for the second or third axis ends with a floating-point exception (status 136); a factor below 0 makes a grid of negative size, refused by the allocation's messages (status 1); corrected: ERROR: --downsample's factors must be 1 or more, status 1";
    FS_1180 = "FS-1180", "FreeSurfer", true,
        "mri_vol2vol --inv with an LTA and no --mov crashes (status 139) where it reads the moving volume's header (with --keep-precision, or with --targ); corrected: an error naming the missing --mov, status 1";
    FS_1181 = "FS-1181", "FreeSurfer", true,
        "mri_vol2vol --crop cuts the moving volume to one voxel more than the box of its voxels above 0 on each axis (the output one voxel per axis larger, times the scale), and crashes (status 139) when the box reaches the volume's last voxel on any axis; corrected: the box itself";
    FS_1183 = "FS-1183", "FreeSurfer", true,
        "mri_vol2vol --reg with a tkregister register.dat (not an .lta) and a target (--targ or --fstarg) always stops with LTAchangeType: src geometry must be valid (status 252): the register.dat's matrix is never applied; corrected: the register.dat's matrix maps the target to the moving volume";
    FS_1182 = "FS-1182", "FreeSurfer", true,
        "mri_vol2vol --crop with a scale that leaves no voxel (0, or so small that a size rounds to 0) writes an empty volume with status 0, and a negative scale stops with the allocation's messages (status 1); corrected: ERROR: --crop's scale <s> leaves no voxel, status 1";
    FS_1184 = "FS-1184", "FreeSurfer", true,
        "mri_vol2vol --map-point with a coordinate or a coordinate kind that is not a number maps memory contents (the number is never read); corrected: ERROR: --map-point: <argument> is not a number, status 1";
    FS_1185 = "FS-1185", "FreeSurfer", true,
        "mri_vol2vol --cost with a regseg segmentation smaller than the resampled volume reads past the segmentation (memory contents); corrected: ERROR: SegRegCost(): regseg and f differ in size, and the cost line is not written";
    FS_1186 = "FS-1186", "FreeSurfer", true,
        "mri_vol2vol --cost with a cost file that cannot be opened for appending (a folder that does not exist or cannot be written) crashes (status 139) after the resampling; corrected: ERROR: could not open <file>, status 1";
    FS_1187 = "FS-1187", "FreeSurfer", true,
        "mri_vol2vol --cost when the cost is refused (ERROR: SegRegCost(): regseg type must be int, uchar, or float, or f type must be float, as with --precision other than float) still appends a line of eight numbers that were never computed (memory contents); corrected: no line is written and the program ends with status 1";
    FS_1188 = "FS-1188", "FreeSurfer", true,
        "mri_vol2vol --gcam with a source LTA and no morph (gcam 0) stops with ERROR: MRIvol2volGCAM(): neither src nor dst of Dest LTA matches the src vol geom of the Source LTA when the destination LTA's destination (not its source) is the source LTA's source, the case the check is meant to accept; corrected: the destination LTA is used as it is";
    FS_1189 = "FS-1189", "FreeSurfer", true,
        "mri_vol2vol --gcam with a voxel shift map and a phase-encoding direction (--vsm-pedir before --gcam) other than 1, 2 or 3: a negative direction squares the shift and writes outside the point's coordinates (a crash or memory corruption), 0 crashes, 4 changes the point's homogeneous coordinate (no effect), others write past it; corrected: -1, -2, -3 shift along that axis in the negative direction, others end with ERROR: MRIvol2volGCAM: pedir=<p>, must be +/-1, +/-2, +/-3, status 1";
    FS_1190 = "FS-1190", "FreeSurfer", true,
        "mri_vol2vol --gcam0 (and --gcam with MY_MORPHS_DO_NOT_CONFORM_DEAL_WITH_IT set) without a destination LTA (0, or a file that does not read) crashes (status 139); corrected: ERROR: MRIvol2volGCAM0(): a destination LTA is needed, status 1";
    FS_1191 = "FS-1191", "FreeSurfer", true,
        "mri_vol2vol --morph and --inv-morph with a morph name of 1,000 bytes or more (SUBJECTS_DIR/<subject>/mri/transforms/<m3z>, or the --m3z name with --noDefM3zPath): the official build aborts (*** buffer overflow detected ***: terminated, status 134); corrected: the whole name is used";
    FS_1192 = "FS-1192", "FreeSurfer", true,
        "mri_vol2vol --morph --filter (the mode filter of the morphed volume) on values below -0.5, or not a number, counts them outside its histogram (memory contents or a crash); corrected: they are counted as values of their own";
    FS_1193 = "FS-1193", "FreeSurfer", true,
        "mri_vol2vol --cost without a segmentation SUBJECTS_DIR/<subject>/mri/regseg (.nii, .nii.gz, .mgh, .mgz, .img and the like) crashes (status 139) after the resampling; corrected: ERROR: --cost: cannot find the segmentation <name>, status 1";
    FS_1194 = "FS-1194", "FreeSurfer", true,
        "mri_concat --f: a word of the list file of 2,000 bytes or more names an input whose name runs on into the next words (its first 2,000 bytes followed by the next input's name); corrected: each word is its own input";
    FS_1195 = "FS-1195", "FreeSurfer", true,
        "mri_concat --f with a list file name holding white space opens only the name's first word; corrected: the whole name is opened";
    FS_1196 = "FS-1196", "FreeSurfer", true,
        "mri_concat --f with an empty argument (or only white space) opens a name taken from memory contents; corrected: the empty name is opened (ERROR: opening , status 1)";
    FS_1197 = "FS-1197", "FreeSurfer", true,
        "mri_concat --f with a list file name of 2,009 bytes or more that opens (a name past its buffer of 2,000 bytes): the official build stops when the command line has been read (*** stack smashing detected ***: terminated, status 134); corrected: the whole name is used";
    FS_1198 = "FS-1198", "FreeSurfer", true,
        "mri_concat --f lists that bring the inputs past 400,000 are stored past the program's tables: it crashes (status 139); corrected: ERROR: ninputs > 400000, status 1, as for the command line's inputs";
    FS_1199 = "FS-1199", "FreeSurfer", true,
        "a colour image (a JPEG, TIFF or SGI picture) converted to float is 0 in every voxel, and to int or long its colours (red + 256 green + 65536 blue in one number) are scaled to the type's whole range; larmorx keeps the numbers by default, as FreeSurfer does with an int volume (reproduce: FreeSurfer's), noted";
    FS_1200 = "FS-1200", "FreeSurfer", true,
        "mri_concat --rms with an input whose header reads but whose voxels do not crashes (status 139) after the reader's messages; corrected: status 1";
    FS_1241 = "FS-1241", "FreeSurfer", true,
        "mri_concat --no-check with an input of other dimensions than the first, or with more frames in all than inputs, reads and writes past the volumes (other voxels, memory contents, a crash); corrected: ERROR: dimension mismatch between <first> and <input> (or ERROR: <input> has more frames than counted), status 1";
    FS_1242 = "FS-1242", "FreeSurfer", true,
        "mri_concat frame counts past 2,147,483,647 wrap around (the inputs' frames in all, --mean-div-n's frames squared from 46,341 frames, --rep's frames times replications): wrong scale factors and wrong output sizes; corrected: ERROR: <what> passes 2147483647 frames, status 1";
    FS_1243 = "FS-1243", "FreeSurfer", true,
        "mri_concat --no-check --w with more frames than inputs weights the frames past the weight file's rows with memory contents; corrected: refused with FS-1241's error";
    FS_1244 = "FS-1244", "FreeSurfer", true,
        "mri_concat --pca with an output stem of 1,990 bytes or more: the official build aborts naming its matrix files (*** buffer overflow detected ***: terminated, status 134); corrected: the whole name is used";
    FS_1245 = "FS-1245", "FreeSurfer", true,
        "mri_concat --pca with an output name without a volume extension (.mgz, .mgh, .nii, .nii.gz, .img, ...) writes its matrices as (null).u.mtx and (null).stats.dat (before the output itself is refused: unknown file type); corrected: <output>.u.mtx and <output>.stats.dat";
    FS_1246 = "FS-1246", "FreeSurfer", true,
        "mri_concat --mtx with a matrix whose columns are not the frame count prints the matrix's row count in ERROR: dimension mismatch between inputs (<n>) and matrix (<rows>); corrected: its column count, the one compared";
    FS_1248 = "FS-1248", "FreeSurfer", true,
        "mri_concat --mask of other dimensions than the inputs is read at the inputs' voxels by --sort, --vote, --first-non-zero and --cumsum (other voxels of the mask, memory contents, a crash); corrected: ERROR: --mask's dimensions differ from the volume's, status 1";
    FS_1247 = "FS-1247", "FreeSurfer", true,
        "mri_concat --zconcat with a slice count to skip that is not a number skips a count taken from memory contents; corrected: ERROR: --zconcat: nskip <x> is not a number, status 1";
    FS_1249 = "FS-1249", "FreeSurfer", true,
        "mri_label2vol --defects with a negative offset names colour-table entries before the table's first (a write through memory contents, a crash); corrected: ERROR: the offset is negative, status 1";
    FS_1250 = "FS-1250", "FreeSurfer", true,
        "mri_label2vol --defects with defect numbers and an offset whose sum passes 2147483647: the colour table's size wraps below 0 and the program crashes; corrected: ERROR: the defect numbers plus the offset pass 2147483647, status 1";
    FS_1251 = "FS-1251", "FreeSurfer", true,
        "mri_label2vol --defects takes its seventh word as the label whenever the surface's name is not an option, even when that word is the next option (which then fails to read as a label), and drops the label when the surface's name starts with --; corrected: the seventh word is the label when it is not an option";
    FS_1252 = "FS-1252", "FreeSurfer", true,
        "mri_label2vol --defects with an offset or merge flag that is not a number uses a value from memory contents; corrected: ERROR: --defects: the offset (or merge flag) is not a number, status 1";
    FS_1253 = "FS-1253", "FreeSurfer", true,
        "mri_label2vol --defects with a label whose points name vertices the surface does not have: the label's mask is refused and the program then crashes; corrected: ERROR: the label does not fit the surface, status 1";
    FS_1254 = "FS-1254", "FreeSurfer", true,
        "mri_label2vol --pvf with labels or an annotation writes the partial-volume file, then ends with exit status 1 without writing the output volume; corrected: the output written too, status 0";
    FS_1255 = "FS-1255", "FreeSurfer", true,
        "mri_label2vol counts a label's hits in a voxel in a 16-bit integer: from the 32,768th label point in one voxel the count wraps to -32,768 and the voxel loses the label; corrected: the count stops at 32,767";
    FS_1256 = "FS-1256", "FreeSurfer", true,
        "mri_label2vol --proj none never sets the projected points: every point lands at a position taken from memory contents; corrected: ERROR: --proj none projects nothing, status 1";
    FS_1257 = "FS-1257", "FreeSurfer", true,
        "mri_label2vol --proj whose stop is infinite, or whose step is too small for the depth ever to pass the stop, never ends; both modes: ERROR: --proj never reaches its end, status 1";
    FS_1258 = "FS-1258", "FreeSurfer", true,
        "mri_label2vol --proj with a label point at a vertex the surface does not have (other than -1) reads the point's position from outside the surface's vertices (memory contents; measured: the point lands nowhere); corrected: ERROR: the label point is not one of the surface's vertices, status 1";
    FS_1259 = "FS-1259", "FreeSurfer", true,
        "mri_label2vol with more than 100 --label options writes the extra labels past its table, into memory the program uses for something else (measured: no visible effect); both modes take every label";
    FS_1260 = "FS-1260", "FreeSurfer", true,
        "mri_label2vol with a segmentation (--seg or --aparc+aseg) and --fill-ribbon but no --temp maps the segmentation onto a template it never read and crashes; corrected: ERROR: a segmentation needs a template volume, status 1";
    FS_1262 = "FS-1262", "FreeSurfer", true,
        "mri_label2vol --offset large enough that a label's code (its number plus the offset) passes the int range writes a wrapped code; corrected: ERROR: the label codes pass the range of an int, status 1";
    FS_1261 = "FS-1261", "FreeSurfer", true,
        "mri_label2vol --fill-ribbon with a label that is not in tkregister coordinates (and --tkr-template given) crashes after 'Converting to TkRegister RAS'; corrected: the label is converted and mapped (only its vertices and stats are used)";
    FS_1263 = "FS-1263", "FreeSurfer", true,
        "mri_label2vol --new-aseg2vol with a segmentation holding labels below 0 keeps their frames in memory it does not own (memory contents: a wrong frame, damaged memory or a crash); corrected: each such label has its own frame, as every other label";
    FS_1264 = "FS-1264", "FreeSurfer", true,
        "mri_label2vol --new-aseg2vol --ttype (or --ttype+head) with a segmentation label that the colour table of $FREESURFER_HOME does not hold crashes at the first output voxel whose label no fraction of 0.5 or more decides; corrected: ERROR: MRIseg2SegPVF(): the segmentation's label <n> is not in the colour table, status 1";
    FS_1265 = "FS-1265", "FreeSurfer", true,
        "mri_label2vol --new-aseg2vol --ttype with a segmentation label that has no tissue type in the schema adds its fraction outside the tissue types' votes (memory contents) at output voxels no fraction of 0.5 or more decides; corrected: such a label does not vote";
    FS_1266 = "FS-1266", "FreeSurfer", true,
        "mri_label2vol --new-aseg2vol with an upsampling factor that rounds to 0 (a --resmm between -0.5 and 0, or by default a segmentation whose column size is below 0.5 mm) samples no point of an output voxel: the fractions are 0 (with --ttype every voxel takes the first label); corrected: one sample per voxel";
    FS_1267 = "FS-1267", "FreeSurfer", true,
        "mri_label2vol --new-aseg2vol with a --resmm whose samples per voxel side, upsampling factor or samples per voxel (the three sides' counts multiplied) pass 2,147,483,647 (--resmm -inf, 1e-300, ...) counts no sample (an int's lowest value) or divides by a wrapped number; corrected: ERROR: MRIseg2SegPVF(): resmm <r> asks for <the count>, status 1";
    FS_1268 = "FS-1268", "FreeSurfer", true,
        "mri_label2vol --fill-ribbon --annot with an annotation index (below the largest) that no vertex has crashes after 'Mapping'; corrected: the index maps nothing";
    FS_1269 = "FS-1269", "FreeSurfer", true,
        "mri_label2vol --fill-ribbon with a label point at a vertex the surface does not have (-1 for a volume label, or past its vertices) writes outside the surface's values (memory the program does not own); corrected: ERROR: label point <n> is at vertex <v>, not one of the surface's <n> vertices, status 1";
    FS_1270 = "FS-1270", "FreeSurfer", true,
        "mri_label2vol --fill-ribbon --lta with a transform whose source and destination are both other than the ribbon prints 'ERROR: MRIsurf2VolOpt(): ribbon is neither source nor target' and crashes; corrected: status 1 after the message";
    FS_1271 = "FS-1271", "FreeSurfer", true,
        "mri_label2vol --fill-ribbon with a ribbon voxel (3 or 42) farther from the surface than its quick search reaches (a search of the neighbouring cells of a 16 mm grid) prints 'ERROR: MRIsurf2VolOpt(): No Match', the search's details and crashes; corrected: the voxel takes the value of the surface's closest vertex (a full search), as every other ribbon voxel";
    FS_1272 = "FS-1272", "FreeSurfer", true,
        "mri_label2vol --fill-ribbon without FREESURFER_HOME (or without its FreeSurferColorLUT.txt) prints the environment's message and crashes; corrected: status 1 after the message";
    FS_1273 = "FS-1273", "FreeSurfer", true,
        "mri_label2vol --fill-ribbon reads the ribbon from the environment's SUBJECTS_DIR even when --sd names another subjects folder (the surface comes from --sd's): the ribbon of another folder, or none ('(null)' in its name when SUBJECTS_DIR is not set); corrected: the ribbon from the subjects folder the program uses (--sd's, else the environment's)";
    FS_1274 = "FS-1274", "FreeSurfer", true,
        "seg2cc, mergeseg and fscalc print their usage (status 1) when any argument holds the text -help, and their version (status 0, nothing done) when any holds -version: a subject or file name such as sub-helper; corrected: only the arguments -help and --help (-version and --version) do";
    FS_1275 = "FS-1275", "FreeSurfer", true,
        "seg2cc --expert always fails: with an expert-options file that passes the check it ends with 'XOptsFiles: Undefined variable.', with one that fails it after the check's message with 'cmd: Undefined variable.' (status 1); corrected: the file is checked (the check's message and status 1 when it fails) and seg2cc goes on (the file is not used, as the option's comment says)";
    FS_1276 = "FS-1276", "FreeSurfer", true,
        "seg2cc --ctab is accepted and ignored: for a segmentation not conformed to its smallest voxel, the merged corpus callosum labels always get $FREESURFER_HOME/FreeSurferColorLUT.txt; corrected: the colour table --ctab names";
    FS_1277 = "FS-1277", "FreeSurfer", true,
        "seg2cc, mergeseg and fscalc read their arguments and some names (SUBJECTS_DIR, FREESURFER_HOME, the output's folder) again as shell words: blanks split a name, patterns (*, ?, [...]) are matched against files, braces, a leading ~ or =N expand, an empty argument vanishes: other files and folders, or the shell's errors; corrected: every name as given (D13 gap: the shell's reading is not reproduced, both modes take the names as given, with a notice)";
    FS_1278 = "FS-1278", "FreeSurfer", true,
        "seg2cc, mergeseg and fscalc print their lines through the shell's echo: a first word -n drops the line's end (an unrecognized flag -n, an operation -n), backslash sequences in a name (\\t, \\c, \\0nnn) become other characters or end the line; corrected: the lines as written";
    FS_1279 = "FS-1279", "FreeSurfer", true,
        "seg2cc with a relative --log or --tmpdir (or a relative SUBJECTS_DIR, which its default names come from) reads the name from two folders: the folder it starts in and the subject's mri folder it then enters: the log is split between two files (or lines are lost with 'tee: ... No such file or directory'), and the conformation check's answer is not found, which takes the path for a volume not conformed; corrected: the names from the folder seg2cc starts in";
    FS_1280 = "FS-1280", "FreeSurfer", true,
        "seg2cc with a relative SUBJECTS_DIR runs mri_cc (and for a segmentation not conformed to its smallest voxel also mri_label2vol's merge steps) inside the subject's mri folder, where the relative name does not lead to the subject: they fail; corrected: the programs get the subjects folder's absolute name";
    FS_1341 = "FS-1341", "FreeSurfer", true,
        "mergeseg stops with 'SUBJECTS_DIR: Undefined variable.' (status 1) when SUBJECTS_DIR is not set, after making its temporary folder, although it never uses the subjects folder; corrected: its log line 'setenv SUBJECTS_DIR' is left empty and the merge is made";
    FS_1342 = "FS-1342", "FreeSurfer", true,
        "reading a volume whose header asks for extents of hundreds of millions of voxels (or making a volume of them), with no voxels to read (a depth or frame count of 0) or few: FreeSurfer keeps and fills 4 bytes of memory for each voxel of each extent before it reads a voxel (8 GiB for an extent of 2,147,000,000; besides the frames' records, FS-760), so past the machine's memory it ends at once (could not allocate <n> elt index array, status 254) and below it fills the memory: the outcome depends on the machine";
    FS_1343 = "FS-1343", "FreeSurfer", true,
        "mri_nu_correct.mni stops ('ERROR: OS is missing bc (binary calculator) utility', status 1) when the system has no bc on its PATH, a calculator larmorx does not need (it computes the rescale's ratio itself, as bc prints it); corrected: the script goes on";
    FS_1344 = "FS-1344", "FreeSurfer", true,
        "mri_nu_correct.mni prints its version and stops (status 1, nothing done) when any argument holds the text --version, such as a file name sub-01--version.mgz; corrected: only the argument --version does";
    FS_1401 = "FS-1401", "FreeSurfer", false,
        "mri_ca_register's Jacobian gradient term is meant to be limited where one node's gradient grows much larger than the largest one, but the limit never applies in the official build: kept (to be measured)";
    FS_1402 = "FS-1402", "FreeSurfer", true,
        "mri_ca_register's smoothness energy (the deformation's roughness it minimises) is summed in groups whose number follows the thread count, so its last bits depend on the number of threads: larmorx gives the one-thread value for any count";
    FS_1403 = "FS-1403", "FreeSurfer", true,
        "mri_ca_register's label term reads past the deformation's grid (memory contents) when it removes an outlying label distance at a node of the grid's first or last row; larmorx takes the missing neighbour as absent, with a notice";
    FS_1404 = "FS-1404", "FreeSurfer", false,
        "mri_ca_register's label term clears label nodes whose medial and lateral (or front and back) neighbours pull the other way, and means to spare the nodes placed by hand (the -twm temporal white matter points), but clears them too: no effect without -twm (not ported yet); kept";
    FS_1405 = "FS-1405", "FreeSurfer", true,
        "mri_ca_register's step search has a diagnostic line ('#FOTS# QuadFit found better minimum ...') that never prints: the diagnostics are off during the search and the line is tested before they come back; larmorx prints nothing either";
    FS_1407 = "FS-1407", "FreeSurfer", false,
        "mri_ca_register: when smoothing the deformation leaves folds, the descent that removes the rest starts each of its later steps' time-step search from 0 instead of its first step's 0.1 (searched from 1e-6 with the message 'orig dt = 0 in gcamFindOptimalTimeStep') in the registrations before negative nodes are allowed (the first two in recon-all's call); with recon-all's arguments those registrations leave no folds, so no recon-all call reaches it; kept";
    FS_1409 = "FS-1409", "FreeSurfer", true,
        "mri_ca_register's message for a T2 volume it cannot read (-t2mask, -amask) names the -mask volume (or (null)) instead of the T2 volume; corrected";
    FS_1410 = "FS-1410", "FreeSurfer", true,
        "mri_ca_register -vf with a file it cannot open (a missing folder, no permission) writes the vector field through a null stream and crashes; corrected: a clear error, status 1";
    FS_1411 = "FS-1411", "FreeSurfer", true,
        "mri_ca_register's -TR, -TE and -alpha change the inputs' parameters after the program has kept the files' values for the FLASH model of a parameter or FLASH atlas, so the model uses the files' values; corrected: the given values (as mri_ca_normalize uses them)";
    FS_1412 = "FS-1412", "FreeSurfer", true,
        "mri_ca_register -align-after (and mri_ca_label) renormalizing the atlas by structure on an image of a type whose value range FreeSurfer does not compute (64-bit integers, for one) builds the image's histograms from a range of memory contents; corrected: the image's own range";
    FS_1413 = "FS-1413", "FreeSurfer", true,
        "mri_ca_register -align-after (and mri_ca_label) with FS_USE_HISTO_COMBOS set: a combined histogram or a label's atlas histogram without a peak is read before its first bin (memory contents); larmorx reads 0 there, so the label's fit is rejected";
    FS_1414 = "FS-1414", "FreeSurfer", true,
        "mri_ca_register -align-after (and mri_ca_label) with DIAG_VERBOSE: a label outside the label table in the file norm_offset.plt is written outside FreeSurfer's tables; larmorx stops with a clear error, status 1";
    FS_1415 = "FS-1415", "FreeSurfer", true,
        "mri_ca_register -align-after (and mri_ca_label) with DIAG_VERBOSE: reading the file norm_offset.plt (which the same step writes) ends the program at the end of the file ('Did not fscanf 3 items', status 1) unless the file's last line is the last label; corrected: the reading stops at the end of the file";
    FS_1416 = "FS-1416", "FreeSurfer", true,
        "mri_ca_register -align-after (and mri_ca_label) with DIAG_VERBOSE: a file norm_offset.plt that cannot be opened for writing is written through a null stream (a crash); corrected: a clear stop, status 1";
    FS_1418 = "FS-1418", "FreeSurfer", true,
        "mri_ca_register -align -read_lta with an array holding a structure's transform that cannot be inverted: the structure's moved volume is missing and FreeSurfer uses it (a crash); corrected: a clear stop, status 1";
    FS_1419 = "FS-1419", "FreeSurfer", true,
        "mri_ca_register with an atlas whose inputs include image gradients (x, y or z): the gradients are never added to the input (FreeSurfer prints 'MRIcopyFrame: dst frame #<n> out of range (nframes=<n>)' for each) and the registration reads past the input's frames (memory contents); corrected: the input gets the gradient frames, as mri_ca_train builds them; reproduce: the messages, then zeros where FreeSurfer reads past the frames";
    FS_1420 = "FS-1420", "FreeSurfer", true,
        "mri_ca_register -align with -W or -write_grad and -bigventricles: the registration after the ventricles' alignment writes its log through a log file already closed and closes it again; depending on memory its lines are lost and FreeSurfer goes on, or it aborts at the registration's end ('free(): double free detected in tcache 2', status 134; no morph written) or crashes (status 139); corrected: the lines appended to <base>.log; reproduce: the lines lost, the program goes on";
    FS_1421 = "FS-1421", "FreeSurfer", true,
        "mri_ca_register with several inputs and an atlas with gradient inputs: the gradient of every input is filtered from the first input and written past a one-frame volume (memory corruption); corrected: each input's own gradient";
    FS_1422 = "FS-1422", "FreeSurfer", true,
        "mri_ca_register -W with GCAM_WRITE_SAMPLES or GCAM_WRITE_LABELS and an input whose voxels are not bytes: each node's label is written as one byte inside the row's values (the wrong voxel, part of another value) in the label samples volume; corrected: the label as the voxel's value";
    FS_1423 = "FS-1423", "FreeSurfer", true,
        "mri_ca_register -renorm_map, -cross-sequence-new or -align with a previous morph (-X, -L) in a file whose name is not a morph's (a warp field named .mgh: read by its contents): the morph is taken for a linear transform by its name; -renorm_map and -align crash (status 139), -cross-sequence-new stops ('GCAsourceVoxelToPrior: needs vox-to-vox transform'); corrected: the morph used as such";
    FS_1424 = "FS-1424", "FreeSurfer", true,
        "smoothing an atlas's class means over its grid (mri_ca_label -align and -a): a class whose priors around it add up to about 0 is given the mean of another label (the last one smoothed at that place, or 0); corrected: the class keeps its own mean";
    FS_1425 = "FS-1425", "FreeSurfer", true,
        "mri_ca_label -align with an atlas that has no neighbour statistics (built without them): the program crashes after the second labelling (status 139), although nothing of the step it crashes in is used; corrected: the labelling goes on, as it does without -align";
    FS_1426 = "FS-1426", "FreeSurfer", true,
        "inserting a white matter segmentation (mri_ca_label -wm and -fwm) reads the segmentation, and marks its fixed voxels, as bytes whatever the volume's type: a segmentation that is not a byte volume (integers, floats) is taken from other places";
    FS_1427 = "FS-1427", "FreeSurfer", true,
        "checking for focal cortical dysplasias (mri_ca_label -fcd) gives every white matter hypointensity the label of the left side's non-white-matter hypointensities, the right side's and those of no side too";
    FS_1428 = "FS-1428", "FreeSurfer", true,
        "checking for focal cortical dysplasias (mri_ca_label -fcd) compares a white matter voxel with the left cortex's class twice, in place of its own side's cortex and white matter: where the atlas has that class nothing is ever found";
    FS_1429 = "FS-1429", "FreeSurfer", true,
        "inserting labels from a segmentation smaller than the labelled volume (mri_ca_label -insert-from-seg, -cblum-from-seg) reads outside it";
    FS_1430 = "FS-1430", "FreeSurfer", true,
        "writing the ordered label probabilities (mri_ca_label -write_probs) with an atlas without neighbour statistics crashes after the labels are written; corrected: each neighbour counts as never seen";
    FS_1431 = "FS-1431", "FreeSurfer", true,
        "expanding the cortex (mri_ca_label -e): while a voxel's neighbours are looked at its own label is replaced by a neighbour's, and the voxel is then compared with that label's class in place of its own";
    FS_1432 = "FS-1432", "FreeSurfer", true,
        "expanding the cortex (mri_ca_label -e): an unknown voxel without cortex or white matter around it counts as the left side's, so left labels appear away from any tissue, right ones never; corrected: such a voxel is left as it is";
    FS_1433 = "FS-1433", "FreeSurfer", true,
        "giving an atlas the means of another (mri_ca_label -tl after a renormalization) goes to the grid's width along all three axes: parts of a grid that is not a cube are missed or read outside it";
    FS_1434 = "FS-1434", "FreeSurfer", true,
        "mri_ca_label -sa-insert-wm-bet-putctx with a neighbourhood that is not a number uses one that is never set (memory contents)";
    FS_1435 = "FS-1435", "FreeSurfer", true,
        "finding white matter hypointensities (mri_ca_label -wmsa): the white matter's likelihood and distance use the caudate's covariance in place of the white matter's own";
    FS_1436 = "FS-1436", "FreeSurfer", true,
        "finding white matter hypointensities (mri_ca_label -wmsa): a voxel outside the atlas surrounded by white matter crashes the program; corrected: it keeps its label";
    FS_1437 = "FS-1437", "FreeSurfer", true,
        "putting white matter between the putamen and the cortex (mri_ca_label -insert-wm-bet-putctx and -sa-insert-wm-bet-putctx) loses the labels' colour table";
    FS_1438 = "FS-1438", "FreeSurfer", true,
        "segmenting the aqueduct (mri_ca_label -sa-aqueduct) in labels without a third or a fourth ventricle crashes; corrected: the aqueduct is not continued to the third ventricle";
    FS_1439 = "FS-1439", "FreeSurfer", true,
        "segmenting the aqueduct (mri_ca_label -sa-aqueduct) in labels with a colour table of fewer than 541 entries writes the aqueduct's entry outside the table; corrected: the table is made longer";
    FS_1440 = "FS-1440", "FreeSurfer", true,
        "labelling the thin white matter of the temporal lobe (mri_ca_label -tl) always crashes: the means and covariances of its samples have no memory; corrected: the step is done";
    FS_2190 = "FS-2190", "FreeSurfer", true,
        "smoothing an atlas by a Gaussian (mri_ca_label and mri_ca_register -gsmooth) loses the training count of every prior point: a label a point does not list then has the prior 1e-10 in place of 0.1 over the count";
    FS_2191 = "FS-2191", "FreeSurfer", true,
        "the image of the hypointensities' priors (mri_ca_label -wmsa_probs) holds the prior of the last hypointensity class of a voxel's node alone, not the sum over them";
    FS_2192 = "FS-2192", "FreeSurfer", true,
        "the most likely image under an atlas (mri_ca_label -mri) keeps the input's own values where the atlas has no class of the place's likeliest label (after -lh and -rh), and at a place without labels; corrected: 0";
    FS_2198 = "FS-2198", "FreeSurfer", true,
        "growing the ventricles with an atlas of several inputs (mri_ca_label -bigventricles) takes for a label's deviation the root of the mean of its first covariance row's sum: the first input's variance plus its covariances with the other inputs";
    FS_2199 = "FS-2199", "FreeSurfer", true,
        "looking for focal dysplasias with an atlas of three inputs or more (mri_ca_label -fcd) writes the third input's means and the later ones' past two tables of its own";
    FS_758 = "FS-758", "FreeSurfer", true,
        "reading a compressed GCA atlas (.gcz) whose compressed data is damaged: damaged at its start, the version is taken from memory contents; damaged after the nodes and priors, the reading never ends";
    FS_432 = "FS-432", "FreeSurfer", true,
        "writing several volumes at once (the echoes of a multi-echo series) under one name, a name of 1,024 bytes or more with its suffix is written past FreeSurfer's buffer: memory corruption or a crash";
    FS_285 = "FS-285", "FreeSurfer", true,
        "reading a volume-geometry block (the text block of linear transform and surface files) whose line starts with a word of 64 bytes or more writes past the memory FreeSurfer sets aside for that word (undefined behaviour; no effect on the official build's results)";
    FS_286 = "FS-286", "FreeSurfer", true,
        "reading a volume-geometry block whose line has a second word of 2 bytes or more (not the usual =) writes past the memory FreeSurfer sets aside for that word: the official build then takes the line's key from that word's third byte on instead of the line's first word (a line 'valid == 1' is not counted)";
    FS_287 = "FS-287", "FreeSurfer", true,
        "reading a volume-geometry block, a blank line counts as a repeat of the line before it and takes one of the block's eight places: the block's last line (the centre, cras) is then not read and the line after the block is";
    FS_288 = "FS-288", "FreeSurfer", true,
        "reading a volume-geometry block whose first line is blank compares memory contents with the block's keys";
    FS_289 = "FS-289", "FreeSurfer", true,
        "the volume operations that walk a second volume (or the destination, or a frame they are given) with the first volume's extent and frames read and write other voxels of a smaller volume";
    FS_290 = "FS-290", "FreeSurfer", true,
        "the same operations read and write memory outside a volume whose extent or frames are smaller than the first's, or outside a frame it does not have";
    FS_291 = "FS-291", "FreeSurfer", true,
        "MRIinvertContrast and MRIscaleAndMultiply, written for volumes of bytes, take the first bytes of each row of a volume of another type as byte voxels: meaningless values";
    FS_292 = "FS-292", "FreeSurfer", true,
        "MRIdivide of three byte volumes does not move on in the first volume and the destination after a voxel whose divisor is 0: the rest of the row is divided with the wrong voxels and written one place early";
    FS_293 = "FS-293", "FreeSurfer", true,
        "MRIextractInto given a destination of another type than the source frees the caller's volume, which the caller then still uses";
    FS_294 = "FS-294", "FreeSurfer", true,
        "MRIextractInto with a start at or past the source's extent copies rows of a negative length (a huge size): the program crashes";
    FS_295 = "FS-295", "FreeSurfer", true,
        "MRIextractInto sets a new volume's start and end positions (xstart, xend and the others) with the voxel sizes truncated to integers: sub-millimetre voxels give 0, 1.5 mm voxels 1";
    FS_296 = "FS-296", "FreeSurfer", true,
        "MRIscalarMulFrame stores a NaN product into a byte volume as a value the C language leaves undefined (0 in the official build)";
    FS_297 = "FS-297", "FreeSurfer", true,
        "MRIextractInto of a volume of 64-bit integers (long) copies each row of the box from half its first column in the source to half its first column in the destination: the box's voxels come from the wrong place, half voxels included";
    FS_298 = "FS-298", "FreeSurfer", true,
        "the trilinear, cubic and sinc samplers read a volume of 64-bit integers (long) as 32-bit integers at the voxel's index: they sample halves of other voxels";
    FS_299 = "FS-299", "FreeSurfer", true,
        "MRIcubicSampleVolume (cubic sampling) divides its weighted sum by the number of points it added (64 inside the volume) where its weights sum to 8: a constant volume samples to an eighth of its value, other volumes likewise too dark";
    FS_300 = "FS-300", "FreeSurfer", true,
        "MRIcubicSampleVolumeFrame (cubic sampling of a frame) near the volume's edge adds window points it never read: memory contents";
    FS_301 = "FS-301", "FreeSurfer", true,
        "MRItranslate and MRIrotate_I (and the rotations about an axis) write each sample as a byte at the voxel's byte place whatever the volume's type: a volume of another type gets bytes inside its voxels";
    FS_303 = "FS-303", "FreeSurfer", true,
        "MRItranslate and MRIrotate_I on a volume of a type the trilinear sampler refuses store a value never set (memory contents) or the sample before";
    FS_304 = "FS-304", "FreeSurfer", true,
        "MRIrotateX_I, MRIrotateY_I and MRIrotateZ_I with an angle whose rotation cannot be inverted (NaN, infinite) crash after the error message";
    FS_305 = "FS-305", "FreeSurfer", true,
        "MRIfindApproximateSkullBoundingBox of a volume whose centre of mass is not a number (infinite voxels) walks about two billion voxels outside the volume and, when its first box is narrow, never returns";
    FS_306 = "FS-306", "FreeSurfer", true,
        "reading a transform whose file name has 500 bytes or more writes past the memory FreeSurfer sets aside for classifying the name (memory corruption)";
    FS_307 = "FS-307", "FreeSurfer", true,
        "reading a MINC transform (.xfm) whose last line starts with % after a second % comment line never returns";
    FS_308 = "FS-308", "FreeSurfer", true,
        "reading an .lta whose first two lines are not type = <n> and nxforms = <n> takes the type or the number of transforms from memory contents";
    FS_309 = "FS-309", "FreeSurfer", true,
        "reading an .lta of a single line crashes";
    FS_310 = "FS-310", "FreeSurfer", true,
        "reading a MINC transform (.xfm) whose %Generated by comment ends with a word containing src or dst crashes";
    FS_302 = "FS-302", "FreeSurfer", true,
        "the sinc samplers with a half-width whose window holds more than 128 voxels on an axis write past the memory FreeSurfer sets aside for an axis's 128 weights: memory corruption or a crash";
    FS_229 = "FS-229", "FreeSurfer", true,
        "VolSS2MosSS and MosSS2VolSS (a volume's voxel to a mosaic's pixel and back) crash with a division by zero for an image of no columns or rows, VolSS2MosSS also for a mosaic of no columns, and both for sizes of -2147483648 with -1";
    FS_230 = "FS-230", "FreeSurfer", true,
        "the .mat readers take every version 4 matrix that is not of little-endian doubles (the type code not 0) for the other byte order: its sizes and numbers are read byte-swapped (wrong sizes, a failed read or an exit)";
    FS_231 = "FS-231", "FreeSurfer", true,
        "the .mat readers fail on every matrix of 16-bit integers (could not read val[0, 0]); a file ending one byte into such a number reads it with its other byte from memory";
    FS_232 = "FS-232", "FreeSurfer", true,
        "the .mat readers read 8 bytes for each 32-bit integer: the numbers combine two of the file's (or one byte-swapped), and the read fails half-way";
    FS_233 = "FS-233", "FreeSurfer", true,
        "the .mat readers read unsigned 8-, 16- and 32-bit integers as signed: values of 128, 32768 or 2147483648 and above come out negative";
    FS_234 = "FS-234", "FreeSurfer", true,
        "the .mat readers convert single-precision numbers of the other byte order to integers before swapping their bytes: the values are wrong";
    FS_235 = "FS-235", "FreeSurfer", true,
        "the .mat readers read the imaginary part of a complex matrix only for doubles: for other types it is memory contents (or 1) instead of the file's numbers";
    FS_236 = "FS-236", "FreeSurfer", true,
        "MatlabRead never sees the complex flag of a version 5 matrix (it tests another bit): a complex matrix comes back real, and its imaginary part is read without skipping its element's tag";
    FS_237 = "FS-237", "FreeSurfer", true,
        "MatlabRead does not recognise numbers MATLAB stores in a version 5 small element (4 bytes or fewer: one single-precision number, one 32-bit integer, up to four bytes): unsupported matlab format and zeros";
    FS_238 = "FS-238", "FreeSurfer", true,
        "MatlabRead skips 8 bytes too many after a version 5 variable name whose length is a multiple of 8 (an empty name included): the matrix's type and numbers are read from the wrong place";
    FS_239 = "FS-239", "FreeSurfer", true,
        "MatlabRead's verbose messages show a version 5 variable name of 4 characters or fewer cut to its first character, and a longer one followed by memory contents";
    FS_240 = "FS-240", "FreeSurfer", true,
        "MatlabRead reads compressed (MATLAB 7, the default save format) variables wrongly: the rows, type and complex flag come from the wrong bytes, the byte order from memory never written, numbers from a fixed place and past the variable, and the decoding stops at 100 times the compressed size";
    FS_241 = "FS-241", "FreeSurfer", true,
        "MatlabRead, given a version 5 file that ends inside a variable's header, goes on with sizes, type and flags from memory never written";
    FS_242 = "FS-242", "FreeSurfer", true,
        "MatlabRead and MatFileRead leave the .mat file open (a compressed one twice): a program reading many files runs out of file descriptors";
    FS_243 = "FS-243", "FreeSurfer", true,
        "the .mat readers allocate whatever sizes a file states before reading it: a negative or huge size crashes the program or depends on the machine's memory";
    FS_244 = "FS-244", "FreeSurfer", true,
        "MatFileRead's bytes of numbers outside -128 to 127 wrap (300 gives 44), and of numbers beyond the 32-bit range or NaN are 0";
    FS_245 = "FS-245", "FreeSurfer", true,
        "the .mat readers' results depend on memory contents for some files (a 16-bit number cut by the file's end, the imaginary part of a matrix that is not of doubles, a compressed variable, a version 5 header cut by the file's end, a name printed past its end): values taken from memory never written or read past their buffers";
    FS_246 = "FS-246", "FreeSurfer", true,
        "MatlabRead, given a version 5 array of three or more dimensions, reads its name and type from the third dimension's place: wrong results";
    FS_247 = "FS-247", "FreeSurfer", true,
        "MatlabWrite of a complex matrix writes its real and imaginary parts interleaved as the first half of a real matrix";
    FS_248 = "FS-248", "FreeSurfer", true,
        "ReadMatlabFileContents of a file of more than 1,000 variables writes past its lists (a crash or corruption)";
    FS_250 = "FS-250", "FreeSurfer", false,
        "MatFileRead goes on after a header it could not read, with the sizes read so far (or 0)";
    FS_251 = "FS-251", "FreeSurfer", false,
        "the .mat readers take a byte 0xff for the end of the file: a version 5 file with 0xff in its first four bytes is refused, a version 4 variable whose first byte is 0xff ends the reading";
    FS_252 = "FS-252", "FreeSurfer", true,
        "MRIcopyHeader crashes when the source volume's voxel-to-RAS matrix has not been computed (FreeSurfer's own volumes always have it)";
    FS_311 = "FS-311", "FreeSurfer", true,
        "the segmentation functions (left-right label swaps, the ribbon fix, one-hot encoding, the brain volume corrections) turn a voxel value or a label list entry that is NaN or beyond the 32-bit integer range into the label -2147483648";
    FS_312 = "FS-312", "FreeSurfer", true,
        "the supratentorial and cortical gray matter volume corrections count each thalamus voxel twice";
    FS_313 = "FS-313", "FreeSurfer", true,
        "the cortical gray matter volume correction subtracts the left vessel label's voxels in the ribbon but not the right vessel label's";
    FS_314 = "FS-314", "FreeSurfer", true,
        "reading the cached brain volume statistics (stats/brainvol.stats) aborts on a line that names a measure, holds no number and ends in white space";
    FS_315 = "FS-315", "FreeSurfer", true,
        "the left-right swap of a segmentation by label lists reads the lists past their end when they hold fewer numbers than rows";
    FS_316 = "FS-316", "FreeSurfer", true,
        "the flood fill of a byte volume from a seed clamps a seed row or slice at or past the volume's height or depth to the volume's width minus one";
    FS_317 = "FS-317", "FreeSurfer", true,
        "downsampling by factors and the change of a volume's type with rescaling convert a number beyond the 32-bit integer range, or NaN, to the integer -2147483648 (the extent, the windows, the histogram's bins and counts)";
    FS_318 = "FS-318", "FreeSurfer", true,
        "the mean of a frame's voxels not below a threshold is the mean of frame 0's whatever the frame asked for";
    FS_319 = "FS-319", "FreeSurfer", true,
        "upsampling with the sum conserved goes on with no volume when its change to floats fails, and would crash; no input makes that change fail (its clipping fractions are 0), so both implementations keep only a guard";
    FS_320 = "FS-320", "FreeSurfer", true,
        "trilinear splatting of a value into an integer volume (MRIinterpolateIntoVolume) adds each corner's rounded share to the voxel in the voxel's type: a sum beyond the type's range wraps around (bytes, shorts, unsigned shorts, 32-bit integers)";
    FS_321 = "FS-321", "FreeSurfer", true,
        "trilinear splatting of a value into a volume of 64-bit integers (long) adds into 32-bit integers at the voxel's index: it changes halves of other voxels";
    FS_322 = "FS-322", "FreeSurfer", true,
        "the directional derivatives and gradients of a volume of a type the trilinear sampler refuses (RGB, complex) use sample values never written: memory contents";
    FS_323 = "FS-323", "FreeSurfer", true,
        "the neighbour counts of a voxel more than 500 voxels outside the volume read its boundary index tables past their ends: memory contents";
    FS_324 = "FS-324", "FreeSurfer", true,
        "the directional derivative at a scale (MRIsampleVolumeDerivativeScale) with an infinite scale, or one so large that twice it overflows (2^1023 or more), never returns";
    FS_325 = "FS-325", "FreeSurfer", true,
        "the linear transform of a volume (MRIlinearTransformInterp) stores, where a sample fails (sinc sampling, a type the trilinear sampler refuses), the last sample that succeeded, and before the first a value never written: memory contents";
    FS_326 = "FS-326", "FreeSurfer", true,
        "resampling a volume by voting (MRIresample with SAMPLE_VOTE) counts each label's votes for a voxel in a byte, which stops at 255: a label with more votes ties with one of 255 and the lower label wins";
    FS_327 = "FS-327", "FreeSurfer", true,
        "resampling a volume by voting onto a template whose orientation is unknown (no good RAS and no principal slice direction) or whose voxel-to-RAS matrix does not invert crashes";
    FS_328 = "FS-328", "FreeSurfer", true,
        "resampling a volume of 64-bit integers (long) onto a template writes each voxel as a 32-bit integer at the voxel's index: it changes halves of other voxels";
    FS_329 = "FS-329", "FreeSurfer", true,
        "the statistics of a volume of 64-bit integers (MRIstats, MRIprintStats) read 32-bit integers at the voxels' indices: halves of the first voxels instead of the voxels";
    FS_330 = "FS-330", "FreeSurfer", true,
        "the printed statistics (MRIprintStats) of a volume without voxels, or of a type the statistics do not read (bitmap, tensor, RGB, complex), are values never written: memory contents";
    FS_461 = "FS-461", "FreeSurfer", true,
        "replacing a value in a byte volume (MRIreplaceValues, MRIreplaceValuesUchar) replaces it in the first frame only; the other frames of a new or other destination are not written";
    FS_462 = "FS-462", "FreeSurfer", true,
        "the centre of a volume sampled by a whole factor (MRIcalcCRASforSampledVolume) divides by the sampled volume's extent: an extent of 0 ends the program";
    FS_463 = "FS-463", "FreeSurfer", true,
        "the check of an orientation string (MRIcheckOrientationString, MRIorientationStringToDircos) reads three characters, past the end of a string of fewer than two: memory contents";
    FS_464 = "FS-464", "FreeSurfer", true,
        "setting a volume's geometry from a voxel-to-RAS matrix (MRIsetVoxelToRasXform) reads rows 1 to 3 and columns 1 to 4, past the elements of a smaller matrix: memory contents";
    FS_465 = "FS-465", "FreeSurfer", true,
        "the conversions between a volume's slice and a 2-D image (MRItoImage, MRItoImageView, ImageToMRI) write or read past the image's pixels when a given image is smaller than the slice or of a narrower pixel format, or when the image holds fewer frames or pixels than its header counts: memory contents";
    FS_466 = "FS-466", "FreeSurfer", true,
        "an RGB image's frames after the first are read into a volume (ImageToMRI) one byte per pixel from the start instead of three: they overlap the first frame";
    FS_467 = "FS-467", "FreeSurfer", true,
        "the smoothing of a parcellation (MRIsmoothParcellation) counts its neighbours' labels in an array indexed by the label: a negative label is counted outside the array: memory contents";
    FS_468 = "FS-468", "FreeSurfer", true,
        "the clipping of bright white matter (MRIclipBrightWM) stores every voxel through a byte: a value below 0 or above 255, or NaN, becomes the low byte of its 32-bit truncation (0 for NaN and beyond the 32-bit range)";
    FS_469 = "FS-469", "FreeSurfer", true,
        "the partial-volume count of a label (MRIvoxelsInLabelWithPartialVolumeEffects) weighs a voxel on the label's border whose own label is negative or not below the label limit with a mean taken from memory contents";
    FS_470 = "FS-470", "FreeSurfer", true,
        "the partial-volume count of a label (MRIvoxelsInLabelWithPartialVolumeEffects) given no intensity volume reads the first border voxel's intensity from no volume: the program crashes";
    FS_471 = "FS-471", "FreeSurfer", true,
        "the partial-volume count of a label (MRIvoxelsInLabelWithPartialVolumeEffects) crashes the program for a negative label limit (at a voxel on the label's border, and from -4 down at any voxel it counts; -1 to -3 count the voxels off the border as usual), and for a very large one (from about 699,000 labels with Linux's default 8 MiB stack)";
    FS_472 = "FS-472", "FreeSurfer", true,
        "a constant fill (MRIconst) or a normalisation of each voxel's frames (MRInormalizeSequence) of a byte, short or unsigned short volume stores a value past the type's range as the low bits of its integer: it wraps";
    FS_473 = "FS-473", "FreeSurfer", true,
        "the reversal of a volume's slices (MRIreverseSliceOrder) copies one b-value and b-vector per frame from tables of fewer rows than frames past their rows: a crash or memory contents";
    FS_474 = "FS-474", "FreeSurfer", true,
        "the order of a volume's voxels by value (MRIorderIndices) keeps each voxel's coordinates and value in bytes: a coordinate past 255 wraps, and a value outside 0 to 255 or NaN becomes the low byte of its 32-bit truncation";
    FS_475 = "FS-475", "FreeSurfer", true,
        "the partial-volume fractions of a segmentation (MRIcomputeVolumeFractions) count a voxel of label 0 into the frame before the first (labels are frame plus 1): FreeSurfer reads and writes outside the volume: a crash or memory contents";
    FS_476 = "FS-476", "FreeSurfer", true,
        "the partial-volume fractions of a segmentation (MRIcomputeVolumeFractions) never mark the last label in their second pass (voxels no segmentation voxel reached), which accepts labels below the frame count only";
    FS_477 = "FS-477", "FreeSurfer", true,
        "the application of a list of voxel differences (MRIapplyDiffVect) accepts a column, row or slice equal to the volume's extent and writes past the volume";
    FS_478 = "FS-478", "FreeSurfer", true,
        "a list of voxel differences applied in place (MRIapplyDiffVect) frees the volume's colour table before copying it: the volume loses it, with the error 'CTABdeepCopy: ct was NULL'";
    FS_479 = "FS-479", "FreeSurfer", true,
        "the intracranial volume estimate from a transform file (MRIestimateTIV) reads the first linear transform of a file that holds none: the program crashes";
    FS_480 = "FS-480", "FreeSurfer", true,
        "the vote over each voxel's sorted frames (MRIvote) told to exclude zeros still takes a last run of zeros when it is the longest";
    FS_481 = "FS-481", "FreeSurfer", true,
        "the reshape of a volume of 64-bit integers (mri_reshape) copies 32-bit integers at the voxels' indices: halves of the first voxels, the rest left 0";
    FS_482 = "FS-482", "FreeSurfer", true,
        "the resampling with a voxel-shift map (MRIvol2VolVSM) shifts by the last value the map's sampler wrote; for a map of a type the sampler refuses, at the first voxel a value never written: memory contents";
    FS_483 = "FS-483", "FreeSurfer", true,
        "the frame covariance and PCA of a masked volume (MRIcovarianceMatrix, MRIpca) count the mask voxels above 0.5 but sum every voxel not below 0.5: a mask voxel of exactly 0.5 (or NaN) enters the sums and not the count";
    FS_484 = "FS-484", "FreeSurfer", true,
        "the frame PCA of a volume without frames (MRIpca) crashes in the singular value decomposition of its empty covariance";
    FS_485 = "FS-485", "FreeSurfer", true,
        "the gradient-direction measure of a voxel (MRIvoxelDirection) cuts its window at the volume's far faces but reads it back as a full cube: the gradients pair with the wrong offsets and the last entries were never written (memory contents)";
    FS_487 = "FS-487", "FreeSurfer", true,
        "the Talairach point conversions (MRIvoxelToTalairachEx and its siblings) crash on the point when their matrix could not be made without ending the program (a transform matrix that is not 4 x 4); and the Talairach-to-voxel matrix of a transform array that holds no transform is read past the array: memory contents";
    FS_488 = "FS-488", "FreeSurfer", true,
        "the resampling of a volume out of Talairach space (MRIfromTalairachEx) without a target volume uses the target before its own check and crashes";
    FS_489 = "FS-489", "FreeSurfer", true,
        "the mask of listed labels (MRImatchSegs) made in the segmentation itself clears each voxel before reading its label: every voxel is matched as label 0";
    FS_490 = "FS-490", "FreeSurfer", true,
        "the histogram of a segment's intensities (HISTOseg) with a bin count of 0 counts each matching voxel in the bin before the first: memory it does not own";
    FS_491 = "FS-491", "FreeSurfer", true,
        "the conformed template that keeps a volume's direction cosines, for a volume whose orientation has no left-right, inferior-superior or anterior-posterior axis (cosines not good, or two axes along one direction), reads a voxel size and a field of view that are not the volume's: memory contents";
    FS_492 = "FS-492", "FreeSurfer", true,
        "the conformed template that keeps a volume's direction cosines converts a field of view beyond the 32-bit integer range, or NaN, to the integer -2147483648, and the difference of two fields of view wraps around";
    FS_493 = "FS-493", "FreeSurfer", true,
        "the erosion of a segmentation (MRIerodeSegmentation) with a count of erosions of 0 or below, and its dilation (MRIdilateSegmentation) with a count of 0 or below -1, never end (the count is lowered until it reaches 1)";
    FS_494 = "FS-494", "FreeSurfer", true,
        "the threshold mask of byte volumes (MRIthresholdMask) stores a replacement value beyond 0 to 255, or NaN, as the low byte of its truncation to a 32-bit integer";
    FS_495 = "FS-495", "FreeSurfer", true,
        "the percentile threshold of a volume (MRIpercentThresh) for a percentage that rounds to the end of the sorted voxels or past it returns 0 from the unused part of its list, not the largest value";
    FS_496 = "FS-496", "FreeSurfer", true,
        "the percentile threshold of a volume (MRIpercentThresh) for a percentage that rounds past the list's allocation, below 0, or NaN reads memory it does not own";
    FS_497 = "FS-497", "FreeSurfer", true,
        "the dilation of a segmentation until it stops changing (MRIdilateSegmentation with -1) never ends when a step's new labels do not reach the next step's copy (a complex volume, of whose rows FreeSurfer's copy holds only the first width bytes, an eighth of a float complex row): the same changes are counted forever";
    FS_498 = "FS-498", "FreeSurfer", true,
        "the histograms of a whole volume (MRIhistogram), of a region of bytes and of a label in a region (MRIhistogramLabelRegion) count a voxel whose bin falls outside the histogram (a NaN voxel or bin size, a rounding past the last bin) in memory they do not own, or crash";
    FS_499 = "FS-499", "FreeSurfer", true,
        "the histogram equalisation (MRIgetEqualizeHisto, MRIhistoEqualize) indexes the histograms by intensity from the low to the high limit, outside their bins when the low limit is below 0 or an intensity is beyond the last bin: memory contents read and memory it does not own written";
    FS_500 = "FS-500", "FreeSurfer", true,
        "the cumulative histogram for equalisation (MRIgetEqualizeHisto) leaves the values of its bins from the low to the high limit unset (0, or the given histogram's)";
    FS_501 = "FS-501", "FreeSurfer", true,
        "the histogram segmentation of white matter (MRIhistoSegment) crashes on a volume of integers or longs (no region histogram to smooth) and on a region whose range needs 2^31 bins or more";
    FS_502 = "FS-502", "FreeSurfer", true,
        "the histogram segmentation of white matter (MRIhistoSegment) never ends when its search for the gray-matter peak comes back to a peak it has found (a gray-matter limit below -1 once both peaks are found)";
    FS_503 = "FS-503", "FreeSurfer", true,
        "the thresholded region histogram (MRIhistogramRegionWithThreshold) with several threads adds per-thread histograms of fractional counts, whose sums depend on the number of threads";
    FS_504 = "FS-504", "FreeSurfer", true,
        "the transform-array functions (LTAconcat, LTAreduce, LTAmriIsSource, LTAmriIsTarget, LTAprint, LTAchangeType's diagnostic print, the writers LTAwrite and LTAwriteEx, LTAtransformAtPoint, LTAvoxelTransformToCoronalRasTransform, DevolveXFM) given no array, an array without transforms or a transform without a 4 x 4 matrix read memory they do not own or crash";
    FS_505 = "FS-505", "FreeSurfer", true,
        "filling a transform array's inverses (LTAfillInverse, and every function that calls it) computes the inverse of a transform whose inverse has no matrix and loses it: the inverse stays without a matrix";
    FS_506 = "FS-506", "FreeSurfer", true,
        "changing a transform array from physical-voxel to RAS-to-RAS (LTAchangeType, and every change that passes through it) converts the matrix as if it were RAS-to-RAS before scaling it: the result is not the RAS-to-RAS transform";
    FS_507 = "FS-507", "FreeSurfer", true,
        "changing a transform array of several transforms from a tkregister registration to RAS-to-RAS (LTAchangeType) converts the first transform once for every transform and leaves the others unconverted";
    FS_508 = "FS-508", "FreeSurfer", true,
        "changing a transform array to FSL's type (LTAchangeType, directly or through RAS-to-RAS) when FSL's conversion gives no matrix (a registration that cannot be inverted) frees the transform's matrix and goes on using it: memory it no longer owns read";
    FS_509 = "FS-509", "FreeSurfer", true,
        "mapping a segmentation onto another grid with a tissue-type vote (MRIaseg2vol with a colour table) reads the table at a label it does not hold (outside it or an empty place), and counts tissue types of 100 or more and more than 1,000 labels in one voxel past its arrays";
    FS_510 = "FS-510", "FreeSurfer", true,
        "mapping a segmentation onto another grid with a tissue-type vote (MRIaseg2vol with a colour table) decides whether a voxel has a clear winner from the hits of its highest label instead of the label with the most hits, so a label with half or more of the voxel can lose to the tissue-type vote";
    FS_511 = "FS-511", "FreeSurfer", true,
        "applying an SPM warp field (MRIapplySpmWarp) stores, where a trilinear sample of a volume type it cannot read fails before any sample of the call gave a value, a value never written";
    FS_512 = "FS-512", "FreeSurfer", true,
        "concatenating two volumes along the slices (MRIzconcat) copies as many rows as the volumes have columns: rows past the width stay 0, and where the width is larger it reads and writes rows the volumes do not have";
    FS_513 = "FS-513", "FreeSurfer", true,
        "shifting a volume along its rows or slices (MRIshiftDim) wraps and drops the shifted indices by the number of columns instead of the number of rows or slices";
    FS_514 = "FS-514", "FreeSurfer", true,
        "labelling the amygdala-cortex junction (LabelAmygalaCortalJunction) with several threads writes the left and the right label into a cortex voxel next to both amygdalae in an order that depends on the threads";
    FS_515 = "FS-515", "FreeSurfer", true,
        "cropping around an RAS point (MRIcropAroundRAS) of a volume whose orientation names an axis twice, or is unknown, crops to a field of view that is never set: memory contents";
    FS_516 = "FS-516", "FreeSurfer", true,
        "cropping around an RAS point through an LTA (MRIcropAroundRAS) decides the LTA's direction backwards (it inverts the LTA when the volume is its destination, goes on when the volume is neither end, refuses when it is both) and compares the volume's validity flag, which no volume constructor sets";
    FS_517 = "FS-517", "FreeSurfer", true,
        "cropping around a voxel (MRIcropAroundCRS) whose last voxel lies beyond the int range or at its maximum (a centre too far away, or one that is not a number) overflows the crop's limits or its loop counter: as the official build compiles it, the crop crashes the program or returns a volume holding none of the volume's voxels, depending on the axis";
    FS_518 = "FS-518", "NrrdIO", true,
        "a NRRD space named 3D-left-handed or 3Drighthanded is not recognised (the read fails), 3D-right-handed-time is read as 3D-left-handed and 3D-left-handed-time as 3D-right-handed-time (two names of its table run together)";
    FS_519 = "FS-519", "NrrdIO", true,
        "an axis kind given as none resets that axis's centering (the centers field) to unknown instead of the kind";
    FS_520 = "FS-520", "NrrdIO", true,
        "a NRRD file with an axis of kind 3-gradient ends the program after reading its data (nrrdKindSize: PANIC: nrrdKind 20 not implemented!, exit status 1)";
    FS_761 = "FS-761", "NrrdIO", true,
        "a NRRD comment line holding a character that is neither printable nor white space (a control character, or any byte of 0x80 or above, such as UTF-8 text) makes the reader loop forever";
    FS_762 = "FS-762", "NrrdIO", true,
        "an error message longer than 256 bytes (a long file name, a long header line or value) overflows the reader's message buffer: the program aborts instead of printing it";
    FS_763 = "FS-763", "NrrdIO", true,
        "the last line of a NRRD header, a data file list or a skipped line that ends at the end of the file without a newline is dropped (a detached header ending in its data file line reads as having none)";
    FS_764 = "FS-764", "NrrdIO", true,
        "the message for a space dimension beyond 8 shows the array's dimension instead of the space dimension";
    FS_765 = "FS-765", "NrrdIO", true,
        "a sizes, spacings, thicknesses, axis mins or axis maxs line with more than 16 values for a 16-dimensional array is parsed one value past the reader's array (memory beside it is written) before the read fails";
    FS_766 = "FS-766", "NrrdIO", true,
        "a data file name template (data file: name%03d.raw ...) holding a second conversion (another %d, %s) formats it from no argument, and one wider than ten digits writes past the name's buffer";
    FS_767 = "FS-767", "NrrdIO", true,
        "an ASCII-encoded value longer than 1,024 bytes overflows the reader's token buffer";
    FS_768 = "FS-768", "NrrdIO", true,
        "a NRRD whose sample count times sample size passes 2^64 bytes allocates the wrapped size and reads its data past it";
    FS_769 = "FS-769", "NrrdIO", true,
        "a byte of 0x80 or above in hex-encoded data is read as the character of its low 7 bits (0xb1 as 1, 0xa0 as a space) instead of ending the read as an invalid character";
    FS_770 = "FS-770", "NrrdIO", true,
        "a detached NRRD header in the root directory (/name.nhdr) whose data file name is relative fails (need nio->path for header-relative datafiles)";
    FS_771 = "FS-771", "NrrdIO", true,
        "a NRRD header that gives its data file before its dimension reads an axis far outside its array (the program crashes)";
    FS_772 = "FS-772", "NrrdIO", true,
        "the message for a data file list that fails its check shows the reader's line buffer at the field's offset: bytes of earlier header lines, or memory never written when the buffer grew";
    FS_773 = "FS-773", "NrrdIO", true,
        "on Windows a header name whose directories are separated by backslashes, and data file names that start with a drive or a backslash, are taken as relative to the current directory: detached data files are not found";
    FS_774 = "FS-774", "MINC", true,
        "a compressed MINC file (.gz, .bz, .bz2, .Z, .z, .zip, or a missing name whose compressed file exists) is decompressed by running gunzip -c (or bunzip2 -c, zcat, pcat) through the shell with the file name unquoted: a name with a blank or shell syntax fails, reads other files or runs commands";
    FS_775 = "FS-775", "FreeSurfer", true,
        "a MINC image of type double cannot be read: the program ends with bad data type (exit status 1)";
    FS_776 = "FS-776", "netCDF", true,
        "a variable of a version 1 netCDF file whose data offset is 2 GiB or more is read at a negative offset: memory beside the reader's buffer, or an Invalid argument error";
    FS_777 = "FS-777", "netCDF", true,
        "a netCDF variable whose dimension sizes multiply to a multiple of 2^64 crashes the reader (a division by zero)";
    FS_778 = "FS-778", "netCDF", true,
        "a netCDF header whose dimension, attribute or variable list (or an attribute's values) announces more entries than the file holds is read on through zeros until memory runs out";
    FS_779 = "FS-779", "MINC volume_io", true,
        "a MINC file without an image variable, or with more dimensions than the volume can have, makes the volume input use a dimension count it never set and go on with no volume (a crash or an error, by memory contents)";
    FS_780 = "FS-780", "MINC volume_io", true,
        "a time dimension whose variable has no spacing attribute is read as regular or irregular by memory contents";
    FS_781 = "FS-781", "MINC volume_io", true,
        "a MINC image of type char (or of a type netCDF does not know) leaves the volume's type unset: the read fails or goes on by memory contents (an allocation message, then an ICV is not attached to an image variable error that ends the program)";
    FS_782 = "FS-782", "MINC volume_io", true,
        "a MINC dimension name longer than 64 bytes overflows the volume input's name buffer";
    FS_783 = "FS-783", "MINC volume_io", true,
        "a MINC image of more than 512 dimensions overflows the volume input's and MINC's dimension arrays";
    FS_784 = "FS-784", "MINC", true,
        "an empty string attribute (signtype, spacetype, spacing) is checked one byte before MINC's buffer and read as an empty string or as what the buffer held";
    FS_785 = "FS-785", "MINC", true,
        "an image-max or image-min variable over a dimension the image does not have is read at an index never set (memory contents)";
    FS_786 = "FS-786", "MINC", true,
        "a value that is not a number (a slice range of NaN) converted to an integer voxel gives x86's undefined conversion (INT_MIN for an int image, 0 otherwise)";
    FS_787 = "FS-787", "MINC", true,
        "a valid range outside its integer type's range (or not a number) is converted to the type with C's undefined conversion (x86's value)";
    FS_788 = "FS-788", "FreeSurfer", true,
        "a compressed MINC file (.mnc.gz and the other compressed endings) cannot be read: the program ends with Cannot uncompress the file (exit status 1)";
    FS_789 = "FS-789", "MINC volume_io", true,
        "a MINC volume of 2^32 voxels or more counts its voxels in 32 bits: its data are allocated too small and read past their end";
    FS_790 = "FS-790", "MINC volume_io", true,
        "a MINC volume with a dimension of size 0 (a time dimension without records) is read into no data";
    FS_791 = "FS-791", "MINC volume_io", true,
        "a direction_cosines attribute of fewer than three values takes its missing values from the dimension read before it";
    FS_793 = "FS-793", "netCDF", true,
        "values of a netCDF file shorter than its header are read past its end as bytes of an earlier block of the reader's buffer where netCDF means zeros";
    FS_794 = "FS-794", "MINC volume_io", true,
        "a MINC volume with a dimension of size 1 whose order differs from the volume's (one x slice of a zspace, yspace, xspace file read as x, y, z) is read with each slab written as one run from its first voxel: slabs overwrite each other and the rest of the volume is never written";
    FS_795 = "FS-795", "MINC volume_io", true,
        "... such a run that passes the end of the volume's array writes memory beside it";
    FS_796 = "FS-796", "MINC volume_io", true,
        "... and the voxels no slab wrote keep the memory the volume's array was given";
    FS_792 = "FS-792", "MINC volume_io", true,
        "a direction_cosines attribute of fewer than three values on the first dimension read with direction cosines takes its missing values from memory never written";
    FS_798 = "FS-798", "MINC volume_io", true,
        "a volume with a dimension of size 0 is allocated with its pointers set up into an allocation of no bytes: allocating it or writing it as MINC crashes or reads memory";
    FS_799 = "FS-799", "MINC volume_io", true,
        "a volume whose voxels were never allocated, written as MINC, is read through a null or unset pointer (a crash) unless its conversion fails first";
    FS_800 = "FS-800", "MINC volume_io", true,
        "a volume without spatial axes whose geometry was changed gets its voxel-to-world transform from memory never written (compute_world_transform returns without one): written as MINC, its output reports a transform that is not linear and deleting it an internal error";
    FS_801 = "FS-801", "MINC volume_io", true,
        "a volume created without a type (MI_ORIGINAL_TYPE) has a voxel range and sign that were never written: written as MINC, its valid range, image range and conversion come from memory contents";
    FS_797 = "FS-797", "FreeSurfer", true,
        "a MINC volume with a time dimension (more than one frame) cannot be written: the program ends with convert_spatial_axis_to_dim_name, bad axis (exit status 1) before the file is created";
    FS_802 = "FS-802", "FreeSurfer", true,
        "finding bright voxels outside the white matter (MRIfindBrightNonWM) takes each T1 value as the low byte of its truncation to an integer: a value above 255, below 0 or not a number wraps (300 is not bright, 400 is)";
    FS_803 = "FS-803", "FreeSurfer", true,
        "binarizing a frame range that does not start at frame 0 (BinarizeMRI with a first frame above 0) writes the off value of the voxels outside the mask or on a zeroed edge into the input's frame number instead of the output's: the output's first frames keep 0 there, and frames past its end are written outside it";
    FS_804 = "FS-804", "FreeSurfer", true,
        "dilating or eroding a binary volume (DEMorphBinVol) with a frame other than 0 reads each voxel's own value from that frame of its one-frame working copy (memory outside it), its neighbours from frame 0";
    FS_805 = "FS-805", "FreeSurfer", true,
        "dilating or eroding a thresholded or label-matched volume (DEMorphBinVol's thresholds and match lists) with a frame other than 0 selects that frame again from the one-frame binarized volume: frame 1 reads past it, a later frame gives no output";
    FS_806 = "FS-806", "FreeSurfer", true,
        "DEMorphBinVol accepts a frame equal to the number of frames (its checks allow one past the last) and reads that frame past the volume";
    FS_807 = "FS-807", "FreeSurfer", true,
        "dilating or eroding a binary volume (DEMorphBinVol) with a neighbourhood other than 1 to 3, a morphology type other than 1 or 2, or a frame out of range prints its error and goes on: a result is made with those settings";
    FS_808 = "FS-808", "FreeSurfer", true,
        "dilating or eroding a thresholded or label-matched volume of several frames (DEMorphBinVol's thresholds and match lists) with no working type chosen (its default) copies the chosen frame into bytes first (values rounded and clamped to 0 to 255), so its thresholds and labels compare with the bytes; a one-frame volume is compared as it is, and a chosen working type is the copy's type";
    FS_809 = "FS-809", "zlib 1.2.11", true,
        "deflatePrime called while compressed bytes wait to be handed out behind some already handed out (a deflate call that ran out of output space) puts its bits at the position given by the number of waiting bytes instead of after them: it overwrites bytes already handed out, and the next deflate call hands out bytes it never wrote (memory contents)";
    FS_810 = "FS-810", "zlib 1.2.11", true,
        "deflatePrime does not check that its bits fit in the output buffer behind the waiting bytes: repeated calls while bytes wait write past the buffer, and the next deflate call reads past it";
    FS_812 = "FS-812", "zlib 1.2.11", true,
        "deflateGetDictionary after a switch to storing (deflateParams to level 0 right after deflateResetKeep, which does not flush, keeping bytes read ahead) copies from past the end of its window: the dictionary's last bytes are memory contents";
    FS_811 = "FS-811", "zlib 1.2.11", true,
        "storing (level 0) can slide the window down while more bytes wait to be hashed than lie before the current position; after a switch to a compressing level (deflateParams) the next fill of the window reads far before its start and the program crashes (zlib 1.2.12 limits the count to the position)";
    FS_813 = "FS-813", "IJG libjpeg 6b", true,
        "a JPEG file whose scan names one component twice (two frame components with one identifier, or an identifier repeated in the scan's list) is decoded without a complaint: in a file of one scan the component left out keeps the memory contents of the decoder's sample buffer, so its colour comes from whatever that memory held; in a file of several scans the second copy decides that component's coefficients (libjpeg 9 refuses such a scan)";
    FS_814 = "FS-814", "libtiff 3.6.1", true,
        "counting the directories of a TIFF file whose chain of directories loops back (a directory's link points to an earlier one) never returns; corrected, the count stops at the first directory seen again";
    FS_815 = "FS-815", "libtiff 3.6.1", true,
        "a directory entry or a strip count whose size in bytes does not fit 32 bits is allocated with its size cut to 32 bits and then written past (a crash); refused as an allocation failure, with libtiff's No space message";
    FS_816 = "FS-816", "libtiff 3.6.1", true,
        "a directory with a second Compression field that names another codec with private tags (LZW, Deflate, the CCITT codecs, PixarLog, SGILog) keeps the first codec's tag methods after freeing it: the next TIFFSetField or TIFFGetField runs them on freed or another codec's state (a crash or an endless recursion); the current codec's methods are used";
    FS_817 = "FS-817", "libtiff 3.6.1", true,
        "decoders read past a strip's data: a PackBits run or literal at the end of the data takes bytes an earlier strip left in libtiff's buffer, and the test for old-style LZW codes looks at two bytes of a one-byte strip; corrected as libtiff 4 does, decoding stops at the end of the data and a strip under two bytes is never old-style";
    FS_818 = "FS-818", "libtiff 3.6.1", true,
        "LZW decoding of damaged data uses table entries the decoder never writes (codes 256 and 257 right after a Clear code: memory contents), the decoder for old-style LZW codes follows null links (a crash) and writes before the start of its row, and a table entry linked to itself is followed for ever (a hang); read as zeros, decoding stopped, nothing written there";
    FS_819 = "FS-819", "libtiff 3.6.1", true,
        "a decoder that reads past a strip's data reads bytes of libtiff's raw buffer that no read has written since the buffer was allocated (memory contents); read as 0";
    FS_820 = "FS-820", "libtiff 3.6.1", true,
        "the type check of a directory entry whose type matches none of its field's entries, when that field is the last of its table, reads the memory after the table, and checks no later entry of the directory: those are read without their type and count checked, and an unknown tag among them crashes the reader; corrected, every entry is checked";
    FS_821 = "FS-821", "libtiff 3.6.1", true,
        "a directory of no strips (an image length of 0) without StripByteCounts: estimating the counts divides by zero (a crash) or trims the strip at index 65535 of empty arrays (memory outside them); nothing is estimated";
    FS_822 = "FS-822", "libtiff 3.6.1", true,
        "per-sample fields (BitsPerSample, Compression, MinSampleValue, MaxSampleValue, SampleFormat) given as LONG values for several samples are read as the 16-bit halves of the values, so they differ (Cannot handle different per-sample values), and past five samples the reader writes past its buffer; corrected, they are read as LONG values";
    FS_823 = "FS-823", "libtiff 3.6.1", true,
        "an SMinSampleValue or SMaxSampleValue of type ASCII, UNDEFINED or an unknown type: libtiff's error message passes no type, so its number and its field name come from memory never given (garbage or a crash); the message is written with the type";
    FS_824 = "FS-824", "libtiff 3.6.1", true,
        "ExtraSamples of more than four BYTE values are read as half as many 16-bit values, the rest of the array being memory never written, so the samples are refused or set from that memory; corrected, the bytes are the values";
    FS_825 = "FS-825", "libtiff 3.6.1", true,
        "a one-character ASCII or UNDEFINED value of a field that passes its count (an unknown tag, InkNames) is passed with the string where the count goes: the count is an address (an allocation of any size) and the copy reads a pointer never given (a crash or a failure); set as one value";
    FS_826 = "FS-826", "libtiff 3.6.1", true,
        "reading a strip or tile of a directory whose strip arrays were never read (a TIFFReadDirectory that failed) or past their end reads a null pointer or memory outside the arrays (a crash); refused";
    FS_827 = "FS-827", "libtiff 3.6.1", true,
        "writing a rational value that is NaN, infinite or above 4294967295 converts it to an unsigned 32-bit integer out of range (undefined; x86-64 gives 0 or its low 32 bits); clamped to 0 or 4294967295";
    FS_828 = "FS-828", "libtiff 3.6.1", true,
        "a directory that counts more entries than it fills writes the rest as memory never written; written as zeros";
    FS_829 = "FS-829", "libtiff 3.6.1", true,
        "the PixarLog decoder sizes its row buffer by the rows per strip in 32 bits and never checks the allocation: where it fails (the default of 2^32 - 1 rows per strip asks for about 8 GiB), zlib is given a null output and every row fails with a zlib error; corrected, the buffer is what a row needs";
    FS_830 = "FS-830", "libtiff 3.6.1", true,
        "after a TIFFReadDirectory that fails, the scanline and tile sizes of the previous directory are kept: TIFFReadScanline and TIFFReadTile write that many bytes into a buffer sized for the new directory (memory past it); only the buffer is written";
    FS_831 = "FS-831", "libtiff 3.6.1", true,
        "when a strip's start fails in the codec's setup (an unsupported predictor), reading the next row of that strip calls the LZW or Deflate decoder without a start: its input pointers were never set (a crash); nothing is decoded";
    FS_832 = "FS-832", "libtiff 3.6.1", true,
        "the predictor's horizontal differencing works by whole pixels while bytes are left, so a row whose byte count is not a multiple of the pixel's (a scanline size left from another directory) is processed past its end; past the caller's buffer nothing is touched";
    FS_833 = "FS-833", "libtiff 3.6.1", true,
        "a negative strip or tile size (TIFFTileSize of a stripped image overflows 32 bits; kept after a TIFFReadDirectory that failed) makes the None decoder copy, the Deflate decoder inflate into, and the byte swap of 16-, 32- and 64-bit samples swap, about 2^64 bytes (memory past the buffers); nothing is written";
    FS_834 = "FS-834", "libtiff 3.6.1", true,
        "a SamplesPerPixel of several values, of a floating-point type or of a string type (and such an entry left unchecked by FS-820) is passed as an array's or a string's address, or as a floating-point argument, where one integer goes: the field takes an address's low bits or a register never set (nondeterministic); ignored with libtiff's incorrect-count or wrong-type warning";
    FS_835 = "FS-835", "libtiff 3.6.1", true,
        "the NeXT, ThunderScan and CCITT decoders write past the buffer they are given when the data asks for more pixels than a row holds (a span or a run past the row, a row size larger than the buffer): memory after the buffer; only the buffer is written";
    FS_836 = "FS-836", "libtiff 3.6.1", true,
        "the NeXT decoder reads a row's code byte and a literal span's four-byte header without checking that the strip still has them, does not check a span against its row, lets a run of pixels go past the image width, and counts a tile's pixels by the image's width; corrected as libtiff 4.0.10 does: the reads and spans checked, runs stopped at the row's end, a tile's width used";
    FS_837 = "FS-837", "libtiff 3.6.1", true,
        "the ThunderScan decoder writes a run of pixels, and the deltas of a byte, in full when they go past the row's pixel count: the pixels land in the next row or past the buffer; corrected, nothing is written past the row (the pixel count and its error message unchanged)";
    FS_838 = "FS-838", "libtiff 3.6.1", true,
        "the CCITT decoders keep the runs of the current and the reference line in one block that damaged data makes them read or write outside (a crash or memory contents) or read where nothing was written (memory contents), and a row size of 0 bytes never returns; corrected as libtiff 4 does: the block cleared, the row stopped at the first access outside it with a Buffer overflow error, nothing decoded for a row size of 0";
    FS_839 = "FS-839", "libtiff 3.6.1", true,
        "the CCITT RLE/W decoder aligns each row to a 16-bit word by the bits it holds, not by the row's position: a row that ends with the decoder holding bits read from the next word loses them, and the next row starts a word late (Premature EOF or wrong rows of a valid image); corrected, each row starts at the next 16-bit boundary of the strip";
    FS_840 = "FS-840", "libtiff 3.6.1", true,
        "the PixarLog decoder inflates past its row buffer when a call needs more than the rows per strip gave it, looks the first codes of a row up through its tables without masking them to 11 bits (memory past the tables), and for 11- and 12-bit samples, whose scanline holds fewer codes than a row, reads codes never inflated (memory contents) and writes past the caller's buffer; corrected as libtiff 4.0.10 does: the buffer what a row needs, the first codes masked, the codes cut to whole rows with its warning";
    FS_881 = "FS-881", "libtiff 3.6.1", true,
        "the PixarLog decoder for 12-bit samples (PICIO's) with one, two or more than four samples per pixel gives each pixel the next pixel's value, so the second pixel's value is lost and the row's last values come from past the row; corrected, each pixel gets its own value, as the 8-bit, 16-bit and floating-point decoders give it";
    FS_882 = "FS-882", "libtiff 3.6.1", true,
        "the SGILog decoders size their translation buffer by the image width times the rows per strip in an int: the default of 2^32 - 1 rows per strip makes it negative, so every LogL or LogLuv image without RowsPerStrip (and every tiled one) fails with No space for SGILog translation buffer, and a product past 2^31 gives a buffer smaller than a row; corrected as libtiff 4.0.10 does: a strip's (the rows per strip at most the image length) or a tile's pixels";
    FS_883 = "FS-883", "libtiff 3.6.1", true,
        "the SGILog decoders' run and literal loops do not stop at the row's pixel count (they write on past it and the row fails as short by a negative count), a run reads its two bytes and a 24-bit LogLuv pixel its three when fewer are left, and rows of 0 bytes never end; corrected as libtiff 4.0.10 does: the loops stop at the row's end and at the data's";
    FS_884 = "FS-884", "libtiff 3.6.1", true,
        "the SGILog decoders write pixels past their translation buffer when it is smaller than a row (FS-882's sizes) or a run goes past the row (FS-883): memory past the buffer; not written";
    FS_885 = "FS-885", "libtiff 3.6.1", true,
        "a CCITT file whose FaxSubAddress entry comes before its Compression entry: the reader registers the tag as an unknown one that passes its count before the codec registers its own, and then hands the codec's tag method the count where the string's address goes (a crash); set from the string";
    FS_886 = "FS-886", "FreeSurfer", true,
        "a transform array's weighted transform at a point (LTAtransformAtPoint, and LTAtransformInterp of several transforms) keeps the weights of at most 4,096 transforms: an array of more writes past them";
    FS_887 = "FS-887", "FreeSurfer", true,
        "making a subject's transform work with tkregister's coordinates (DevolveXFM, DevolveXFMWithSubjectsDir) builds the paths of the subject's folder, original volume and transform in 2,000 bytes: a longer path writes past them";
    FS_888 = "FS-888", "FreeSurfer", true,
        "a voxel list of a range's border voxels (VLSTcreate with border_only) counts the voxels whose six neighbours all lie in the range and then stores the border voxels: the list's count is the interior's, its last voxels zeros, or its arrays too short for the border's (writes past them); corrected: the border voxels are counted";
    FS_889 = "FS-889", "FreeSurfer", true,
        "a voxel list made with a negative skip (VLSTcreate) never ends (skip -1) or reads frames before the first";
    FS_890 = "FS-890", "FreeSurfer", true,
        "the voxel-list functions (VLSTcreate, VLSTsort, VLSTcopy, VLSTcopyInto, VLSTadd, VLSTinList, VLSTcomputeStats, VLSTaddWithValue) read or write past a list's arrays when a count or an index goes beyond what was allocated, and a sort of a destination list of more voxels than its source writes past its sort table";
    FS_891 = "FS-891", "FreeSurfer", true,
        "sorting a voxel list (VLSTsort) moves each voxel's indices, coordinates and values but not its frame index: after the sort the voxels of a list of several frames carry other voxels' frames; corrected: the frames move with their voxels";
    FS_892 = "FS-892", "FreeSurfer", false,
        "a voxel list made from a volume (VLSTcreate) keeps its maximum count at 0 (a new list) or the given list's: adding a voxel to it (VLSTadd) is refused as too many voxels; kept (no program adds to such a list)";
    FS_893 = "FS-893", "FreeSurfer", false,
        "copying a voxel list with spline slopes (VLSTcopy, VLSTcopyInto) gives the copy slope arrays of zeros instead of the source's slopes, and ends the program when the source has its first slope array and the copy then lacks one of the three slope arrays or the parameterisation (the source without it and the destination too); kept (no program copies a spline list)";
    FS_894 = "FS-894", "CTN", false,
        "the messages of an element that is not found name the routine DCM_GetElementVM for a request of DCM_GetElement, and DCM_GetElementValue's message for a group that holds no element (a group whose only element was its group length, read with DCM_NOGROUPLENGTH) shows the group's number where the element's goes; kept (messages only)";
    FS_951 = "FS-951", "CTN", true,
        "the value of a sequence asked for with another representation (DCM_GetElementValue refuses only a request that itself says SQ) is copied from the memory that holds the sequence's list of items: memory contents, or a crash past it; refused as for a sequence (Cannot retrieve value of element with SQ representation)";
    FS_952 = "FS-952", "CTN", true,
        "a request of 4,294,967,295 bytes of pixel data left in the file (an encapsulated value, whose length is undefined, asked for whole) reads nothing, the read failing, and the failure is taken for a complete read: the request succeeds with nothing written into the caller's buffer (memory never written); corrected: the read is reported as failed (DCM failed to access file)";
    FS_953 = "FS-953", "CTN", true,
        "an odd number of bytes of 16-bit pixel data in the reverse byte order (big endian) asked for (a request of an odd length) is swapped two bytes at a time past its end until the 32-bit count wraps: the program crashes; the whole pairs are swapped and the last byte is kept";
    FS_954 = "FS-954", "FreeSurfer", true,
        "converting a transform array from RAS to voxel coordinates (LTArasToVoxelXform) stores every converted matrix in the first transform: an array of several transforms ends with the first holding the last one's matrix converted and the others unconverted; corrected: each transform converted in place";
    FS_955 = "FS-955", "FreeSurfer", false,
        "converting a transform array from voxel to RAS coordinates without volumes (LTAvoxelToRasXform from the transforms' own geometries) applies the conversion from RAS to voxel coordinates (the destination's RAS-to-voxel matrix times the matrix times the source's voxel-to-RAS matrix), as before FreeSurfer's 2018 change, which kept this output on purpose; with volumes the conversion is the right one; kept (a deliberate choice of the original)";
    FS_956 = "FS-956", "FreeSurfer", true,
        "composing a transform with a matrix on the left and one on the right into another array (LTAcompose) gives only the right product: the left one is computed and then overwritten (composing in place gives both); corrected: the right matrix multiplies the left product";
    FS_957 = "FS-957", "FreeSurfer", true,
        "converting a transform array from RAS to voxel coordinates with no destination volume (LTArasToVoxelXform) converts the matrices with the source as the destination, then copies the geometry of the missing volume: the program crashes; corrected: the source's geometry for both";
    FS_958 = "FS-958", "libtiff 3.6.1", true,
        "a scanline or tile of more than 0 bytes read into no buffer (TIFFReadScanline or TIFFReadTile given a null pointer): the codecs other than Deflate write the decoded bytes through the null pointer (a crash) once they decode any (Deflate's zlib refuses it: `zlib error`, -1), and the byte swap of 16-, 32- and 64-bit samples of a file of the other byte order swaps them there (also after a codec that is not implemented, whose -1 is taken as success); decoded and dropped";
    FS_959 = "FS-959", "libtiff 3.6.1", true,
        "starting a strip or tile divides by a count of 0 (the strips per image, from a strip count that overflows 32 bits; the tiles across or down, from a tile width or length near 2^32 whose rounding overflows): the program ends with SIGFPE; corrected: row, column and sample 0";
    FS_960 = "FS-960", "FreeSurfer", true,
        "the volume operations that walk a volume's rows directly (MRIinvertContrast and MRIscaleAndMultiply on another type than bytes, MRItranslate and MRIrotate_I into another type, mri_framepower, the byte walks of the set and label operations) find every row of a tensor volume, of every slice and frame, at the volume's first voxel: each row reads the same first values, and each row written replaces them, the rest of the volume unchanged; corrected: each row at its own place";
    FS_961 = "FS-961", "FreeSurfer", true,
        "downsampling a volume by a negative or infinite factor goes on with extents of 0 or below: the new volume's allocation then fails with memory errors, an infinite factor makes a volume 0 voxels wide, and a given destination is refused as a dimension mismatch; refused with a clear error by default";
    FS_962 = "FS-962", "FreeSurfer", true,
        "doubling a volume's resolution with cubic B-splines (MRIupsample2BSpline) on a volume one row high or one slice deep copies the source's own voxels over the rows (slices) the earlier steps doubled: each output row (slice) gets the source's voxels at the doubled columns, read past the source's extent (other voxels of the source or memory it does not own); corrected: the doubled rows (slices) are kept";
    FS_963 = "FS-963", "FreeSurfer", false,
        "halving or doubling a volume's resolution with cubic B-splines (MRIdownsample2BSpline, MRIupsample2BSpline) changes the voxel size of an axis of one voxel, which neither resamples: halving doubles it and moves the voxel's centre by half a source voxel, doubling halves it; kept until measured with the two-dimensional registration that reaches it (rule D)";
    FS_964 = "FS-964", "FreeSurfer", true,
        "sampling a B-spline (one allocated and never computed, as the computation refuses degrees other than 2 to 9) whose degree is above 9, or below 0 on a volume of one voxel, writes interpolation indices past their arrays or reads indices never set: memory contents or a crash; refused with a clear error (degrees 0 and 1 on a volume of one voxel read its coefficient, as FreeSurfer does); under `reproduce`, a degree above 9 on coefficients with an axis longer than one voxel ends as FreeSurfer does after its stray writes (`Invalid spline degree` on standard output, status 1; a crash where the writes reach past the stack's top, at degrees 30,000 to 1,000,000 in the probe, not at 2,147,483,647)";
    FS_965 = "FS-965", "FreeSurfer", true,
        "a histogram whose bin count is taken from the values' range (one bin per unit, asked for with 0 bins or fewer) of values spanning more than 67,108,864 asks for that many bins: gigabytes of memory allocated and filled, the program slow or killed; refused with a clear error";
    FS_966 = "FS-966", "FreeSurfer", true,
        "the principal axes of an image's intensities (the robust registration's initial orientation) are sorted by finding the largest and the smallest eigenvalue; when none is above another (all equal, or NaN) both are the first and the middle axis is read from a fourth column of the 3 x 3 eigenvector matrix: two numbers of the first column and one past the matrix (memory it does not own); corrected: the eigensystem's own order";
    FS_967 = "FS-967", "FreeSurfer", true,
        "the principal axes of an image with an infinite or NaN voxel have no covariance: the eigensystem then never returns (the program hangs) or stops without eigenvectors, which are read all the same (memory never written); refused with a clear error by default";
    FS_968 = "FS-968", "FreeSurfer", true,
        "the distance between two rigid transforms (the robust registration's convergence test) inverts the first with a singular value decomposition; on a matrix with an infinite or NaN entry the decomposition can stop without converging (a warning on standard error), and the distance is computed from the decomposition reached all the same (an arbitrary number); refused with a clear error by default";
    FS_969 = "FS-969", "FreeSurfer", true,
        "the matrix square root of the robust registration (and the complex Schur form it is computed from) of a matrix with an infinite or NaN element: the Schur form's QR iteration does not converge (`info = 2, something went wrong` and `the QR iteration failed` on standard error) or the result is NaN, and the NaN matrix is returned all the same, the checks of the result never failing on NaNs; refused with a clear error by default";
    FS_970 = "FS-970", "FreeSurfer", true,
        "the matrix square root of the robust registration of an empty (0 x 0) matrix: ` ** On entry to ZGEES parameter number  6 had an illegal value` on standard output and the end of the program with status 0; refused with a clear error and status 1 by default";
    FS_1061 = "FS-1061", "FreeSurfer", false,
        "a robust registration step of an image with more than 2,147,483,647 voxels and frames gives some voxels the weights of others; unreachable in practice (it needs more than 60 GB of memory), noted, computed as FreeSurfer computes it";
    FS_1062 = "FS-1062", "FreeSurfer", true,
        "mri_robust_register and mri_robust_template with --subsample estimate a step's rotation, scale and shear as if every voxel's place were halved; by default each voxel's own place in the image (on nine pairs of heads nearer to the registration without subsampling every time: 0.0003 to 0.26 degrees from it instead of 0.0019 to 0.42)";
    FS_1063 = "FS-1063", "FreeSurfer", true,
        "the robust registration in double precision with an intensity scale (`--doubleprec --iscale`) builds each step's transformation from memory contents instead of the step's solution, and the Powell registration (`--cost` other than ROB) with an intensity scale (`--iscale`) builds each evaluation's transformation of some models (translation 3-D, rigid 2-D, isotropic scale 3-D) from memory contents instead of its parameters; larmorx uses the solution, and the parameters, in both modes";
    FS_1064 = "FS-1064", "FreeSurfer", true,
        "the robust registration's median and median absolute deviation of an empty list return memory contents; NaN in both modes";
    FS_1065 = "FS-1065", "FreeSurfer", true,
        "the robust location estimate of a set of values (Tukey's biweight, `mri_robust_template --average 2`) crashes unless the values are all almost equal; larmorx computes it in both modes";
    FS_1066 = "FS-1066", "FreeSurfer", true,
        "the least-squares estimate of a single location returns memory contents instead of the mean; larmorx returns the mean in both modes (no program reaches it)";
    FS_1067 = "FS-1067", "FreeSurfer", true,
        "a robust registration step with fewer usable voxels than the transformation has parameters gives memory contents (the robust solve) or an arbitrary solution (least squares); refused with a clear error and status 1 by default";
    FS_1068 = "FS-1068", "FreeSurfer", true,
        "the half-way maps of a robust registration that ran no iteration (the finest level skipped with no coarser one) are read from empty matrices: a crash or memory contents; an error in both modes";
    FS_1069 = "FS-1069", "FreeSurfer", true,
        "a robust registration step of two images of different sizes (intensity scaling only, without symmetry, of images of different extents) reads past the smaller one: a crash or memory contents; an error in both modes";
    FS_1070 = "FS-1070", "FreeSurfer", true,
        "mri_robust_register given an option that takes an argument as its last argument crashes: it aborts (an uncaught std::logic_error, status 134) for a name and dies of a segmentation fault for a number; by default an error naming the option, status 1";
    FS_1071 = "FS-1071", "FreeSurfer", true,
        "mri_robust_register given an --lta name of 1,024 bytes or more aborts (*** buffer overflow detected ***, status 134) after printing its results, without writing the transform; by default the name is used";
    FS_1073 = "FS-1073", "FreeSurfer", true,
        "the robust registration in double precision with an intensity scale (`--doubleprec --iscale`), and the Powell registration (`--cost` other than ROB) with an intensity scale (`--iscale`), of a rigid 3-D, affine 2-D or 3-D, isotropic-scale 2-D or translation 2-D model builds each step's (each evaluation's) transformation with its first two parameters replaced by memory contents (with glibc's allocator: a tiny positive number and 0: the translation along x and y lost); by default the step's solution (the evaluation's parameters)";
    FS_1072 = "FS-1072", "FreeSurfer", true,
        "mri_robust_register given a non-linear initial transform (--ixform of a morph) reads the morph as a linear transform array: memory it does not own; an error in both modes";
    FS_1074 = "FS-1074", "FreeSurfer", true,
        "mri_robust_register's entropy images (--cost ROBENT) with an --entradius below 0 abort (an uncaught std::bad_array_new_length, status 134) for a 3-D image and give an image of zeros for a 2-D one; a radius whose box of weights holds 2^31 or more entries aborts or writes past its weights; by default an error, status 1";
    FS_1075 = "FS-1075", "FreeSurfer", true,
        "mri_robust_register's half-way outputs (--halfmov, --halfdst, --halfmovlta, --halfdstlta, --halfweights) after a registration with a cost other than ROB and ROBENT take the half-way space's geometry from memory the program has already released: the half-way transforms' target geometry and the half-way images' grids are memory contents (garbage sizes, voxel sizes and directions, which may change from run to run; a size that cannot be allocated, status 1, or that exhausts the memory); larmorx uses the registration's target (the destination as the registration resampled it, at the last resolution it registered), in both modes";
    FS_1076 = "FS-1076", "FreeSurfer", true,
        "mri_robust_register's test mode (--test) on an image of 16 to 31 voxels along its smallest axis reads past the end of its one-level image pyramid (it takes the level it dropped, smaller than 16 voxels); by default an error, status 1";
    FS_1077 = "FS-1077", "FreeSurfer", true,
        "mri_robust_register's test mode (--test) on an image that does not read prints that it was read successfully, then dies of a segmentation fault; an error in both modes";
    FS_1078 = "FS-1078", "FreeSurfer", true,
        "mri_robust_register's test modes 5 and 6 (--test 5, --test 6) write their pattern of integers as bytes into an image of floating-point numbers, so the bytes of the first voxels of each row change instead of the pattern's voxels; by default the pattern's values are written as voxel values";
    FS_1079 = "FS-1079", "FreeSurfer", true,
        "mri_robust_register --debug with a half-way image (--halfmov, --halfdst) after a registration with a cost other than ROB and ROBENT writes the image, then dies of a segmentation fault where it would print the image's means over the registration's weights (that registration has no weights); by default the means are not printed";
    FS_1080 = "FS-1080", "FreeSurfer", true,
        "mri_robust_template with an option that takes an argument or a list given last dies of a segmentation fault (--template aborts instead); by default an error naming the option";
    FS_1081 = "FS-1081", "FreeSurfer", true,
        "mri_robust_template runs the inputs' registrations on several threads when it may: its printed lines and the sums of the inputs' centres then depend on the run; larmorx always gives the one-thread order";
    FS_1082 = "FS-1082", "FreeSurfer", true,
        "mri_robust_template's seed from the images' centres (no --seed and no --inittp) is converted to an unsigned integer without a range check: a sum of 2^32 or more gives an arbitrary seed; by default the largest unsigned integer";
    FS_1083 = "FS-1083", "FreeSurfer", true,
        "mri_robust_template takes the clock as the random target's seed when the images' centres are all 0 (no --seed and no --inittp), so the target and the printed seed change from run to run; by default the seed stays 0";
    FS_1084 = "FS-1084", "FreeSurfer", true,
        "mri_robust_template with fewer --masks than inputs reads the missing masks' names from memory past the list; larmorx ends with an error at the first input without a mask in both modes";
    FS_1085 = "FS-1085", "FreeSurfer", true,
        "mri_robust_template with one 4-D input and a mask that does not read checks the input instead of the mask and dies of a segmentation fault; by default the error of an input that does not read, naming the mask";
    FS_1086 = "FS-1086", "FreeSurfer", true,
        "mri_robust_template with one 4-D input and more than one mask reads none of them and dies of a segmentation fault on the first frame; by default an error";
    FS_1087 = "FS-1087", "FreeSurfer", true,
        "mri_robust_template with an --ixforms file that does not read dies of a segmentation fault; by default the error 'could not read transform file'";
    FS_1088 = "FS-1088", "FreeSurfer", true,
        "mri_robust_template with a morph (.m3z) as --ixforms reads the morph as a linear transform (memory contents); larmorx ends with an error in both modes";
    FS_1089 = "FS-1089", "FreeSurfer", true,
        "mri_robust_template with one 4-D input and fewer --ixforms than frames applies the missing transforms through no transform and dies of a segmentation fault; by default an error";
    FS_1090 = "FS-1090", "FreeSurfer", true,
        "mri_robust_template --mapmov with one name writes the mapped inputs as one 4-D image whose header is a default one (1 mm voxels, a default orientation and centre), not the template's; by default the template's header";
    FS_1091 = "FS-1091", "FreeSurfer", false,
        "mri_robust_template --conform does not write a conformed template (256^3, 1 mm): it prints 'not implemented, yet' for each input and writes the template resampled trilinearly in its own space; kept, noted";
    FS_1092 = "FS-1092", "FreeSurfer", true,
        "mri_robust_template --inittp with a number larger than the number of inputs reads past its list of images (memory contents); larmorx ends with an error in both modes";
    FS_1093 = "FS-1093", "FreeSurfer", true,
        "mri_robust_template --inittp 0 without --ixforms, with --noit or with two inputs, maps the inputs with no transform and dies of a segmentation fault; by default an error";
    FS_1094 = "FS-1094", "FreeSurfer", true,
        "mri_robust_template --weights with --leastsquares and the global iterations stores each input's weights past the end of a list it never sized (heap memory); larmorx keeps no weights in both modes";
    FS_1095 = "FS-1095", "FreeSurfer", true,
        "mri_robust_template --average 3 builds a matrix of (inputs x voxels) rows and voxels columns, which no image of a useful size fits in memory; larmorx ends with an error above 2,048 voxels in both modes";
    FS_1096 = "FS-1096", "FreeSurfer", true,
        "mri_robust_template ends with status 0 when the template or one of its outputs (transforms, intensity factors, mapped inputs, weights) could not be written; by default status 1 after the program's messages";
    FS_1097 = "FS-1097", "FreeSurfer", false,
        "mri_robust_template with one 4-D input and no --inittp draws its random initial target among one name, so it always starts from frame 1; kept, noted";
    FS_1098 = "FS-1098", "FreeSurfer", true,
        "mri_robust_template --debug writes its debug files into the template's folder name cut two bytes short (out/t.mgz: into the working folder with the prefix 'ou'); by default into the template's folder";
    FS_1099 = "FS-1099", "FreeSurfer", true,
        "the matrix logarithm of mri_robust_template's affine mean space (--affine without --fixtp), of a transform with an eigenvalue on the nonpositive real axis (a reflection, or a zero eigenvalue): FreeSurfer prints that the principal logarithm is not defined and goes on to a logarithm that is not the principal one, which nearly always ends in its 'Result too imaginary to ignore!' error; refused with the message and status 1 by default";
    FS_1100 = "FS-1100", "FreeSurfer", true,
        "the matrix logarithm of mri_robust_template's affine mean space, of a transform whose eigenvalues fall into separate groups (more than 0.1 apart) one of which holds two or more eigenvalues: a term is left out of the equations that connect the groups, so the logarithm is wrong (and FreeSurfer then usually ends with 'Result too imaginary to ignore!'), and so is the mean space; computed correctly by default";
    FS_1311 = "FS-1311", "FreeSurfer", true,
        "the matrix exponential of mri_robust_template's affine mean space (--affine without --fixtp) computes with numbers it reads from memory it does not own (uninitialized memory in the official build): its result is NaN or arbitrary, and so is the mean space (memory contents); the numbers the method defines in both modes, noted";
    FS_1312 = "FS-1312", "FreeSurfer", true,
        "the matrix logarithm of mri_robust_template's affine mean space ends the program ('Result too imaginary to ignore!') when the imaginary part of its complex intermediate result passes 10 n 2^-52 times the result's one-norm, a bound below the rounding of its own complex arithmetic: about one ordinary near-identity transform in twenty is refused; by default refused only above sqrt(2^-52) times the norm";
    FS_1313 = "FS-1313", "FreeSurfer", true,
        "mri_coreg with more than 10 --sep options writes past the 10 spatial scales it keeps (memory corruption); a clear error in both modes";
    FS_1314 = "FS-1314", "FreeSurfer", true,
        "mri_coreg --threads (or --nthreads) with an argument that is no number sets the thread count from a value never written (memory contents); the count is left as it was, noted";
    FS_1315 = "FS-1315", "FreeSurfer", true,
        "mri_coreg --s crashes when it cannot form the subject's file names: no FreeSurfer environment (FREESURFER_HOME or its colour table missing), or a name of 3,000 bytes or more; a clear error by default";
    FS_1316 = "FS-1316", "FreeSurfer", true,
        "mri_coreg's --par2mat parameters and --rms radius that are no number: the program goes on with values never written (memory contents); taken as 0, noted";
    FS_1317 = "FS-1317", "FreeSurfer", true,
        "mri_coreg --rms with two or three arguments reads the missing registration names past the command line and crashes, as it does when its output file does not open or a registration holds no matrix; a clear error by default";
    FS_1318 = "FS-1318", "FreeSurfer", true,
        "mri_coreg --lrrev of a transform whose source volume has no left-right axis (an orientation without L or R) writes outside its vector (memory corruption); a clear error in both modes";
    FS_1319 = "FS-1319", "FreeSurfer", true,
        "mri_coreg's brute-force search never ends when its step does not advance the parameter (--bf-lim 0, a negative --bf-nsamp, a step below the parameter's precision); a clear error in both modes";
    FS_1320 = "FS-1320", "FreeSurfer", true,
        "mri_coreg's saturation percentile reads past its sorted values when the percentile's place rounds to the last value or beyond (--sat 100, or the default 99.99 on a volume of fewer than 5,000 voxels: memory contents); the last value by default, 0 with reproduce, noted";
    FS_1321 = "FS-1321", "FreeSurfer", true,
        "mri_coreg samples outside a volume's voxels where a mapped coordinate is not a number (parameters or matrices that are NaN); a clear error in both modes";
    FS_1322 = "FS-1322", "FreeSurfer", true,
        "mri_coreg --dof above 12 (with the default parameter schema) reads and writes past its 12 parameters (memory corruption: a result that depends on memory); a clear error in both modes";
    FS_1323 = "FS-1323", "FreeSurfer", true,
        "mri_coreg --sep 0 divides by zero (a crash) and a negative --sep never ends; a clear error in both modes";
    FS_1324 = "FS-1324", "FreeSurfer", true,
        "mri_coreg's --init-cost-only, --params and --final-cost files that do not open: the program writes through no file and crashes; a clear error by default";
    FS_1325 = "FS-1325", "FreeSurfer", true,
        "mri_coreg with a singular final voxel-to-voxel matrix writes a registration without a matrix, and --conf-ref goes on with no volume when the reference does not conform; a clear error in both modes";
    FS_1326 = "FS-1326", "FreeSurfer", true,
        "mri_coreg --landmarks with a pair file whose first line does not hold every number uses values never written (memory contents); taken as 0, noted";
    FS_1327 = "FS-1327", "FreeSurfer", true,
        "mri_coreg --landmarks with points whose least-squares system is singular (fewer than four points in general position, three for --landmarks-2d) goes on with no matrix: it crashes with RAS coordinates (the output LTA left empty) and ends with an error with VOX and TKR ones; a clear error by default";
    FS_1328 = "FS-1328", "FreeSurfer", true,
        "AntsN4BiasFieldCorrectionFs with an input or mask volume that cannot be read goes on without it and crashes (status 139) after the reader's message; with --rescale-only an unreadable mask is not used, without a message; a clear error by default";
    FS_1329 = "FS-1329", "FreeSurfer", true,
        "AntsN4BiasFieldCorrectionFs --rescale with --mask: the voxels outside the mask are first set to 0 and then given the rescaled value like the others, so the mask changes only the mean; by default they stay 0, noted";
    FS_1330 = "FS-1330", "FreeSurfer", true,
        "AntsN4BiasFieldCorrectionFs and AntsDenoiseImageFs end with an uncaught ITK exception (an abort, status 134, the message naming the official build's source files and an object's address) on inputs ITK refuses: a mask whose shrunk grid lies elsewhere or is smaller, a first fitting level of 0 iterations, an axis the shrink leaves 1 voxel long (a single slice, a shrink factor larger than an axis or negative), a voxel size of 0; a clear error by default";
    FS_1331 = "FS-1331", "FreeSurfer", true,
        "AntsN4BiasFieldCorrectionFs takes a negative --iters count as about 4.3 billion iterations, which with its convergence threshold of 0 end only if the bias field stops changing exactly; a clear error by default";
    FS_1332 = "FS-1332", "FreeSurfer", true,
        "AntsN4BiasFieldCorrectionFs --threads-nondetermistic above 1 gives an output that depends on the thread count (the bias field's fit adds its points' contributions per thread); larmorx gives the one-thread output for any thread count, in both modes, noted";
    FS_1333 = "FS-1333", "FreeSurfer", true,
        "AntsDenoiseImageFs with an input that cannot be read goes on without it and crashes (status 139) after the reader's message; a clear error by default";
    FS_1334 = "FS-1334", "FreeSurfer", true,
        "AntsDenoiseImageFs ends with status 0 when its output cannot be written (only the writer's message tells); by default the writer's status, noted";
    FS_1335 = "FS-1335", "FreeSurfer", false,
        "AntsN4BiasFieldCorrectionFs keeps the zero and negative voxels it uses in N4's log image as they are (ITK's ANTS-40: without a mask, the zero voxels of the conformed head take part in the bias field's histogram and fit as an intensity of 1); kept in both modes (rule C until its effect on recon-all's later steps is measured), noted; larmorx's own N4 corrects ANTS-40 by default, and the program's Rust interface can ask for that correction";
    FS_1336 = "FS-1336", "FreeSurfer", true,
        "mri_robust_register's Powell registration (every --cost but ROB and ROBENT) adds its cost's partial sums from OpenMP's threads in the order the threads finish: with more than one thread its printed costs, and at times its transform, change from run to run; larmorx gives the one-thread result for any thread count, in both modes, noted";
    FS_1371 = "FS-1371", "FreeSurfer", false,
        "mri_em_register runs an EM alignment after each of its searches and then discards its result (the search's transform is kept), and runs it with a likelihood clamp of 0, so its printed -log(p) values there are those of a nearly flat criterion; kept in both modes (no effect on the transform: rule C)";
    FS_1372 = "FS-1372", "FreeSurfer", false,
        "mri_em_register's choice of stable atlas samples reads a value before its label counts (memory it does not own) at grid points that have no label; nothing depends on it (such a point is skipped either way); larmorx skips the point without the read, in both modes";
    FS_1373 = "FS-1373", "FreeSurfer", false,
        "mri_em_register's choice of stable atlas samples means to keep an unknown-label sample only where the region's mean intensity lies outside the atlas's intensity bounds, but its test compares memory addresses and the official build always passes it; kept in both modes (rule C)";
    FS_1374 = "FS-1374", "FreeSurfer", true,
        "mri_em_register with an output transform whose name, without its folder and extension, is 100 characters or longer aborts at once (the official build's check of a fixed 100-byte buffer: '*** buffer overflow detected ***: terminated', status 134); larmorx uses the whole name by default (reproduce: the abort)";
    FS_1375 = "FS-1375", "FreeSurfer", true,
        "mri_em_register with an option missing its value(s) reads past its arguments: a crash (status 139) where the value is a number or a file read at once; a name it only keeps is printed as (null), and the program goes on to its help (status 1; -diag: its message for a file that cannot be opened, status 255); -lscale with a label outside the label table writes past it; a clear error by default (status 1)";
    FS_1376 = "FS-1376", "FreeSurfer", false,
        "mri_em_register's -skull option only widens the neighbourhood that admits unknown-label samples (to 5); the behaviour meant for an atlas with skull (brain labels left out of the samples, the neck removed before the translation search, a stronger intensity threshold) never runs; kept in both modes (rule C: recon-all's classic stream relies on it)";
    FS_1377 = "FS-1377", "FreeSurfer", true,
        "mri_em_register's -baby and -renorm find the mode of an atlas label or tissue class by counting each class mean into 256 bins of whole intensities; a mean outside 0 to 255 is counted outside those bins (memory the program does not own); larmorx leaves such a mean out, in both modes, noted";
    FS_1378 = "FS-1378", "FreeSurfer", true,
        "mri_em_register's -baby and -renorm take as the mode of a label or tissue class that no atlas class counts (a label the atlas lacks) a value read from before its bins (memory the program does not own; 0 with glibc's allocator, so -renorm then falls back to the left lateral ventricle's mean); larmorx uses 0, in both modes, noted";
    FS_1379 = "FS-1379", "FreeSurfer", true,
        "mri_em_register -lh or -rh with an atlas node that holds no class where the removed hemisphere's label is the most likely one writes through an empty class and crashes; larmorx leaves that node without classes by default, noted (reproduce: status 139)";
    FS_1380 = "FS-1380", "FreeSurfer", true,
        "mri_em_register -t2mask or -amask with a T2 volume that cannot be read names the -mask volume in its message (or (null) without -mask); larmorx names the T2 volume by default";
    FS_1381 = "FS-1381", "FreeSurfer", true,
        "mri_em_register -t with a transform that is not voxel to voxel prints, as the transform's type, a number taken from the memory address of the file's name; larmorx prints the type, in both modes, noted";
    FS_1382 = "FS-1382", "FreeSurfer", true,
        "mri_em_register -t or -l given a nonlinear morph (.m3z and the other morph files) reads the morph as a linear transform (memory contents, or a crash); a clear error in both modes, noted";
    FS_1383 = "FS-1383", "FreeSurfer", true,
        "mri_em_register -contrast says that its contrast samples are no longer supported and then crashes on the missing samples (status 139); a clear error (status 1) by default";
    FS_1384 = "FS-1384", "FreeSurfer", true,
        "mri_em_register -renorm with a line after the first that does not hold a label and an intensity keeps the values of the line before; a clear error by default (reproduce: the values before)";
    FS_1385 = "FS-1385", "FreeSurfer", true,
        "mri_em_register -rh (an atlas without the left hemisphere) prints, as the white matter mean it then resets, a value it never set (memory contents); larmorx prints the right hemisphere's white matter mean by default (reproduce: 0), noted";
    FS_1386 = "FS-1386", "FreeSurfer", true,
        "mri_em_register -renorm with a first line that does not hold a label and an intensity uses values never set (memory contents); a clear error by default (reproduce: 0), noted";
    FS_1387 = "FS-1387", "FreeSurfer", true,
        "mri_em_register -samples writes its samples once before it has chosen any and crashes; by default only each scale's samples are written (reproduce: status 139)";
    FS_1388 = "FS-1388", "FreeSurfer", true,
        "mri_em_register -norm with an input of odd extent reads its smoothed bias field one voxel past each row's end (the next row's first voxel; past the field's end, memory it does not own); by default the nearest voxel of the field, noted";
    FS_1389 = "FS-1389", "FreeSurfer", true,
        "mri_em_register -norm with an input of type int or long says it cannot normalize that type and then crashes writing no volume; a clear error by default (reproduce: status 139)";
    FS_1390 = "FS-1390", "FreeSurfer", true,
        "mri_em_register -example reads its example segmentation's slices up to the segmentation's number of rows, not its number of slices: fewer slices are counted when there are fewer rows, and slices it does not have are read when there are more; larmorx reads every slice by default (reproduce: the rows' number where it is the smaller), noted";
    FS_1391 = "FS-1391", "FreeSurfer", true,
        "mri_em_register -example with a negative label in its example segmentation counts it before its tables (memory it does not own); larmorx skips it as a bad label, in both modes, noted";
    FS_1392 = "FS-1392", "FreeSurfer", true,
        "mri_em_register -insert with a cube reaching more than 500 voxels past the volume reads past the volume's index tables (memory it does not own); larmorx clamps to the volume, in both modes, noted";
    FS_1393 = "FS-1393", "FreeSurfer", true,
        "mri_em_register -insert at an atlas node whose label list is full (or a prior point without one) writes the new label past the list's end (memory it does not own); larmorx grows the list, in both modes, noted";
    FS_1394 = "FS-1394", "FreeSurfer", true,
        "mri_em_register's nine-parameter search never ends when its criterion is not a number (seen with -var at a second scale: a label variance below 0 by rounding); larmorx takes such an iteration as one that did not improve, so the search ends, by default (reproduce: a clear error)";
    FS_1441 = "FS-1441", "FreeSurfer", true,
        "mri_em_register -exvivo takes each atlas label's new mean from the image at the atlas nodes mapped into it through the registration's inverse, but that inverse is never computed: the identity (or the inverse of a transform read with -t) is used, so the medians come from the wrong voxels; larmorx uses the registration's own inverse by default (reproduce: the stale inverse), noted";
    FS_1442 = "FS-1442", "FreeSurfer", true,
        "mri_em_register -exvivo crashes when an atlas node maps to an image voxel whose own place in the atlas lies outside the atlas's prior grid; larmorx leaves such a node out of the new means by default, noted (reproduce: status 139)";
    FS_1443 = "FS-1443", "FreeSurfer", false,
        "mri_em_register -exvivo writes the edited atlas to exvivo.gca in the working folder whatever the output's folder, and keeps its search criterion (a sum of squared differences of tissue means) for the whole run; kept in both modes (rule C)";
    FS_1444 = "FS-1444", "FreeSurfer", true,
        "mri_em_register -w (snapshots) changes the transform it finds: writing a snapshot makes the program's transform share the search's working matrix, so each pass keeps the EM alignment's result that it otherwise discards (that alignment runs with a clamp of 0, FS-1371, and did not move on the probe's heads); larmorx's snapshots leave the transform as without -w by default (reproduce: each pass's EM result kept), noted when it changes it";
    FS_1445 = "FS-1445", "FreeSurfer", true,
        "mri_em_register with a parameter or FLASH atlas that has no neighbour statistics crashes mapping it to the input's sequences (it copies neighbour lists the atlas does not have); larmorx maps it without them by default, noted (reproduce: status 139)";
    FS_1446 = "FS-1446", "FreeSurfer", true,
        "mri_em_register mapping a FLASH atlas to other sequences crashes at a class whose source sequences' Jacobian has no pseudo-inverse; larmorx gives that class the identity covariance (as for a short T1) by default, noted (reproduce: status 139)";
    FS_1447 = "FS-1447", "FreeSurfer", true,
        "mri_em_register -flash_parms with a tissue file of more than 1000 lines writes past its tables (memory it does not own); larmorx keeps every line, in both modes, noted";
    FS_1448 = "FS-1448", "FreeSurfer", true,
        "mri_em_register -debug_label with a FLASH mapping prints the label's mean intensities from sums that start from memory never written; larmorx's start from 0, in both modes, noted";
    FS_1449 = "FS-1449", "FreeSurfer", true,
        "mri_em_register mapping a FLASH atlas whose sequences give a signal of 0 (a flip angle of 0) prints a message and stops with status 0, as if it had succeeded; larmorx stops with status 1 by default (reproduce: 0)";
    FS_1450 = "FS-1450", "FreeSurfer", true,
        "with several inputs (multispectral atlases), the atlas samples' covariance matrices are loaded with their lower triangle left 0, so the samples' determinants and Mahalanobis distances (mri_em_register's log probability, its well-fitting count, the sample posteriors it writes) ignore half the covariances; larmorx uses the symmetric matrix by default (reproduce: FreeSurfer's), noted";
    FS_1337 = "FS-1337", "FreeSurfer", true,
        "mri_tessellate -seed, -maxv or -max_vertices given as its last argument, without its value, reads past its arguments and crashes (exit status 139; what it printed to a file or pipe is lost): larmorx prints that the option needs its value and the help, exit status 1";
    FS_1338 = "FS-1338", "FreeSurfer", true,
        "mri_tessellate without a label value takes the hemisphere from the letter before the first 'h.' of the output's file name; when the name starts with 'h.' it reads the byte before the name (memory the name does not own); larmorx takes it as neither letter, in both modes: the error that the output must name a hemisphere";
    FS_1339 = "FS-1339", "FreeSurfer", true,
        "mri_tessellate given a label value that is not a number tessellates the label 0 (the background) without a word: larmorx ends with an error (exit status 1) by default (reproduce: FreeSurfer's)";
    FS_1340 = "FS-1340", "FreeSurfer", true,
        "mri_tessellate sizes two of its tables as 600 and 800 times a slice's voxels in int arithmetic: for slices of more than 3,579,139 voxels the size wraps, so the program stops with 'Cannot calloc()' (a negative size) or writes past a table too small (a crash); larmorx's tables are what the program uses by default, noted (reproduce: FreeSurfer's end)";
    FS_1136 = "FS-1136", "FreeSurfer", true,
        "mris_smooth -g: a vertex whose Gaussian curvature lies 2^31 or more histogram bins above the smallest is never marked for smoothing (its bin number, past the range of int, becomes INT_MIN on x86-64): larmorx marks it by default (reproduce: unmarked), noted";
    FS_1137 = "FS-1137", "FreeSurfer", true,
        "mris_smooth -g with a count of smoothing steps whose halving never gives exactly 2 (3, 5, 6, 7, ..., 0, 1 or a negative count) never ends: larmorx takes a count below 2 as the last stage by default; reproduce ends with an error where FreeSurfer loops forever";
    FS_1138 = "FS-1138", "FreeSurfer", true,
        "mris_smooth given an option without its value (the last argument) reads past its arguments and crashes (signal 11): larmorx names the option and prints the help (status 1) by default; reproduce: the crash's status";
    FS_1139 = "FS-1139", "FreeSurfer", true,
        "mris_smooth copies a curvature or area name (-c, -b) or a -g snapshot's name into a 1,024-byte buffer that the official build checks: 1,024 bytes or more abort it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: FreeSurfer's abort), noted";
    FS_1303 = "FS-1303", "FreeSurfer", true,
        "a surface deformation that weighs the distance error (mris_inflate's) ends after more than 100 original distances of 0 beyond its allowance, first listing up to 31 of them; FreeSurfer's list reads each vertex's entries at the position of the distance that failed rather than its own, so it names wrong entries and reads past the end of a vertex's shorter list: larmorx lists each vertex's own zero distances by default (reproduce: FreeSurfer's positions, a position past a vertex's list taken as no zero distance), noted";
    FS_1305 = "FS-1305", "FreeSurfer", true,
        "mris_inflate given an option without its value (the last argument) reads past its arguments and crashes (signal 11; -rusage alone ends with the help instead): larmorx names the option and prints the help (status 1) by default; reproduce: the crash's status";
    FS_1306 = "FS-1306", "FreeSurfer", false,
        "a surface deformation's quadratic curvature weight (mris_inflate -curv) never counts in its error sum: the curvature's error is computed and then dropped (0 is added), so a step chosen by the error sum (mris_inflate -lm -curv) ignores the curvature: kept (rule D: measured when the programs that weigh the curvature in their steps are ported)";
    FS_1307 = "FS-1307", "FreeSurfer", true,
        "mris_inflate -explode stops at its first step with a failed assertion (exit status 139, after the tear's report): the torn surface is renumbered while it still holds its vertex distances, which the renumbering refuses, so the exploding inflation never produces a surface unless no step runs (-n 0, a negative -a): larmorx stops at the same place with status 1 by default (FS-03), noted; reproduce: 139";
    FS_1308 = "FS-1308", "FreeSurfer", true,
        "mris_inflate -explode removes only every other link of each vertex it tears (its first neighbour's, its third's, ...: the list shortens under the walk): larmorx removes all of them by default (reproduce: every other), noted";
    FS_1309 = "FS-1309", "FreeSurfer", true,
        "mris_inflate with a diagnostic vertex (-V) writes that vertex's distance log (v<vno>_dist_<call>.log) and, with -curv, its fit (qcurv.dat) in the current folder without checking that the file could be created: where it cannot, the program crashes (signal 11): larmorx writes nothing there by default, noted (reproduce: the crash's status)";
    FS_1310 = "FS-1310", "FreeSurfer", true,
        "mris_inflate copies its -name value into a 1,024-byte buffer that the official build checks: a name of 1,024 bytes or more aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: FreeSurfer's abort), noted";
    FS_1531 = "FS-1531", "FreeSurfer", true,
        "mris_sphere given an option without its value (the last argument) reads past its arguments and crashes (signal 11; -rusage, -T and -O alone end with the help instead): larmorx names the option and prints the help (status 1) by default; reproduce: the crash's status";
    FS_1532 = "FS-1532", "FreeSurfer", true,
        "mris_sphere -vnum (or -distances) converts its two sizes from decimal numbers to integers without a range check: a value beyond the 32-bit integer range, or not a number, gives -2147483648 on x86-64 (C leaves it undefined); larmorx clamps it to the range (NaN: 0) by default with a notice (reproduce: x86-64's value)";
    FS_1533 = "FS-1533", "FreeSurfer", true,
        "mris_sphere copies its -name value into a 1,024-byte buffer that the official build checks: a name of 1,024 bytes or more aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: FreeSurfer's abort), noted";
    FS_1534 = "FS-1534", "FreeSurfer", true,
        "a surface deformation's error sum taken while the surface's current distances are freed (mris_sphere -adaptive without -q: the adaptive step's error after its momentum step) reads the missing distances and crashes (signal 11); larmorx computes them first by default (the correction FREESURFER_fix_mrisComputeDistanceError gives), with a notice; reproduce: the crash's status";
    FS_1535 = "FS-1535", "FreeSurfer", true,
        "a surface deformation's error sum with a nonlinear distance weight (mris_sphere -NLDIST) counts the tangential spring energy in place of the nonlinear distance error (the error's routine returns the other term), so the steps chosen by the error sum ignore the distances it weighs: larmorx counts the nonlinear distance error by default (rule A); reproduce: the tangential spring energy";
    FS_1536 = "FS-1536", "FreeSurfer", true,
        "mris_sphere -expand: the expansion before the inflation has no target weight, so its step count is not a number (-2147483648 on x86-64), and with no inflation averages (the default) its spring weight becomes NaN (0 x sqrt(0/0)): the inflation then moves every vertex to NaN and the program crashes (signal 11); with -iavgs of 1 or more the step count wraps the start time and the next round runs 2^31 steps (practically endless): larmorx takes no expansion step and keeps the spring weight by default (rule A), noted; reproduce: FreeSurfer's numbers, the crash's status, an error where the endless round begins";
    FS_1537 = "FS-1537", "FreeSurfer", true,
        "mris_sphere -T: when the transform or the volume cannot be read, the error message's format has two %s but is given only the file's name, so the second prints whatever the next argument's register holds ((null) in every observed run: <file>: could not load (null)): larmorx prints mris_sphere: could not load <file> by default, noted (reproduce: the observed message)";
    FS_1538 = "FS-1538", "FreeSurfer", true,
        "mris_sphere -vnum with 200 rings or more: the official build writes the per-ring sample counts past the end of a 200-entry table; from 458 rings the quick sphere (-q) without -dist computes the whole sphere and then aborts (*** stack smashing detected ***, exit status 134, no output surface), and from 2,110 rings (2,118 with -dist; 2,112 without -q, where 100 rings or more otherwise end in the sampling's own error) it crashes (signal 11) before the computation (observed with a count of 4; other counts can change the crash); larmorx runs the sphere by default (rule A: the ring counts beyond the array change nothing below those sizes), noted; reproduce: the abort and the crash at those sizes";
    FS_1539 = "FS-1539", "FreeSurfer", true,
        "mris_sphere without -name takes the base name from the output file's name after its first dot, copied into a 1,024-byte buffer that the official build checks: a base name of 1,024 bytes or more aborts it before the surface is read (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (the output's own name then fails as FS-126 says), noted; reproduce: the abort";
    FS_1540 = "FS-1540", "FreeSurfer", true,
        "mris_sphere without -name copies the output file's last name part into a 1,024-byte buffer with no check: a part of 1,024 bytes or more overruns it; below about 2,400 bytes nothing observed changes (the run continues, and the output's name then fails as FS-126 says), beyond that (a length that depends on the environment and the other arguments) the program crashes (signal 11) or aborts; larmorx copies the name whole, and reproduce gives the shorter names' outcome, noted";
    FS_1541 = "FS-1541", "FreeSurfer", true,
        "mris_topo_fixer with an option that takes a value given last, without it: the numeric options (-mri, -curv, -qcurv, -unmri, -pct, -nmin, -loop_pct, -smooth, -match, -seed, -V) crash (signal 11), and -orig_name or -out_name take no name and the program goes on with the environment's first variables as its subject and hemisphere; larmorx gives a clear error by default (mris_topo_fixer: option <opt> needs a value, status 1); reproduce: the crash, and for the two names the same clear error with a notice (the environment's order is not known)";
    FS_1542 = "FS-1542", "FreeSurfer", true,
        "mris_topo_fixer with no subject and no hemisphere after its options takes the environment's first variable as the hemisphere (and (null) as the subject), so its error names a surface such as <SUBJECTS_DIR>/(null)/surf/<variable>.orig; larmorx names (null) for both by default and in reproduce (the environment's order is not known), noted";
    FS_1543 = "FS-1543", "FreeSurfer", true,
        "mris_topo_fixer copies SUBJECTS_DIR into a 1,024-byte buffer that the official build checks: a value of 1,024 bytes or more aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the value whole by default (reproduce: FreeSurfer's abort), noted";
    FS_1544 = "FS-1544", "FreeSurfer", true,
        "mris_topo_fixer writes a defect found after its first 25,000 past the end of its defect list (memory it does not own); larmorx keeps every defect, in both modes, noted";
    FS_1545 = "FS-1545", "FreeSurfer", true,
        "mris_topo_fixer, when a defect lies inside a later one (the later defect's region, made simply connected, holds the earlier defect's vertices), prints -removing defect <j> (overlapping defect <i>) and should drop only defect j; unless j is the first defect, it drops every defect, so no defect is corrected and the surface keeps its topology (an empty <hemi>.defects); larmorx keeps the other defects by default (rule A), noted; reproduce: every defect dropped";
    FS_1546 = "FS-1546", "FreeSurfer", true,
        "mris_topo_fixer, when it finds no face across an edge of the corrected patch where it expects one (fn1=-1 in defect- should not happen, or ... in source-), takes the normal of the other surface's face that has the same number as the face itself (an unrelated face, or one past that surface's faces); larmorx takes the face's own normal by default (rule A), noted; reproduce: the other surface's face when it has one";
    FS_1547 = "FS-1547", "FreeSurfer", true,
        "mris_topo_fixer's search for a loop to cut grows a front over the patch's faces and, when the front closes round a region, takes that region's faces in at once; a face taken in that way gets no way back to the front's start, so a loop traced back through it follows whatever its record held: an earlier search's number, or, in the first search of a cut, unset memory (the result can then differ from build to build, and the search can go round for ever); larmorx gives such a face its way back through the region by default (rule A), noted when a loop runs through one; reproduce: the earlier search's number, 0 for unset memory, and no loop where the search would never end";
    FS_1548 = "FS-1548", "FreeSurfer", true,
        "mris_topo_fixer orders a loop's faces one after the other; when the loop is not one ring it prints e and leaves the end of the ordered list unset (memory never written), so the cut that follows uses arbitrary face numbers (and usually fails); larmorx tries another loop by default (rule A), noted; reproduce: face 0 in the unset places";
    FS_1140 = "FS-1140", "FreeSurfer", true,
        "mris_place_surface prints its working folder from a buffer of 2,000 bytes: a longer name does not fit, and memory contents follow cd; larmorx prints the whole name by default, noted (reproduce: nothing after cd)";
    FS_1235 = "FS-1235", "FreeSurfer", true,
        "mris_place_surface --rip-projection with a step of 0 or less never ends (the search along a normal does not advance); larmorx ends with an error, in both modes (rule B)";
    FS_1464 = "FS-1464", "FreeSurfer", true,
        "mris_place_surface --fill-lat-vents takes a neighbourhood (1 faces, 2 edges, 3 corners) for its growth and never uses it: the growth is always over the faces; larmorx uses the one given by default (rule A), noted when it is not 1 (reproduce: the faces)";
    FS_1478 = "FS-1478", "FreeSurfer", true,
        "mris_place_surface --adgws-in reads the 40 statistics by their order without checking them: a file cut short, or of another kind, leaves the rest at 0 (the surfaces' intensity limits among them) and the placement goes on; larmorx ends with an error naming the count by default (rule B)";
    FS_1479 = "FS-1479", "FreeSurfer", true,
        "a label given to mris_place_surface --alt-border-low with a vertex number the surface does not have is written outside its map (memory); larmorx leaves such points out, in both modes, noted";
    FS_1480 = "FS-1480", "FreeSurfer", true,
        "mris_place_surface adds its segmentation numbers to a list of 100 again at every scale: with more scales (--n_averages) and --rip-wmsa or --rip-lesion it writes past the list (memory); larmorx keeps them all, in both modes, noted (a number met twice changes nothing)";
    FS_1549 = "FS-1549", "FreeSurfer", true,
        "mris_place_surface's midline freeze never freezes a vertex of the entorhinal cortex; with an annotation whose colour table has no entorhinal (another parcellation than Desikan-Killiany's), it takes every vertex whose colour the table does not hold for entorhinal and never freezes those; larmorx freezes them by default (rule A), noted (reproduce: FreeSurfer's)";
    FS_1550 = "FS-1550", "FreeSurfer", true,
        "mris_place_surface's midline freeze keeps the frozen clusters that are at least 60 % unknown; with an annotation whose colour table has no unknown it compares the vertices with a colour never written (memory); larmorx counts only the vertices without a colour as unknown, in both modes, noted";
    FS_1551 = "FS-1551", "FreeSurfer", true,
        "mris_place_surface's search for the target intensity keeps its samples along a vertex's normal, one every 0.1 mm, in arrays of 1,000: a search over more than 100 mm (a very large --max-cbv-dist) writes past them (memory); larmorx keeps them all, in both modes, noted";
    FS_1552 = "FS-1552", "FreeSurfer", true,
        "mris_place_surface --first-peak-d2 keeps a peak of the second difference only when the sample after the peak's window is not 0, and that sample can be one past the last: it is then what an earlier vertex left in the array, or memory never written, so FreeSurfer's targets can change with the number of threads and from run to run (one vertex of a small surface in either case, and some 80 of its 866 vertices once the targets are averaged); larmorx takes such a peak by default (rule A), noted (reproduce: the sample the array holds in a run on one thread, 0 where none was written)";
    FS_1553 = "FS-1553", "FreeSurfer", true,
        "some options of mris_place_surface (--mm-min-p-grey, --mm-refine, --location-mov-len, --n_averages, --subiters, --shrink) are not checked for their values: given last, FreeSurfer reads a missing argument and crashes (status 139); larmorx ends with an error naming the option by default (status 1)";
    FS_1554 = "FS-1554", "FreeSurfer", true,
        "a number of mris_place_surface's --curv-map (the averages), --thickness (the neighbourhood, the maximum), --fit (the iterations) or --location-mov-len that does not read as a number is used unset (memory contents); larmorx ends with an error by default (rule B); reproduce: 0";
    FS_1555 = "FS-1555", "FreeSurfer", true,
        "mris_place_surface takes the white surface's lowest border intensity from its factor between the gray and white means (1 by default: the gray mean): the value --white_border_low gives is never used, and without a statistics file (--adgws-in) the limit is 0 instead of the one it has just computed, a given --white_border_low_factor being replaced too; larmorx uses the given value, the given factor and the computed limit by default (rule A), noted when they differ (reproduce: FreeSurfer's)";
    FS_1556 = "FS-1556", "FreeSurfer", true,
        "mris_place_surface passes over --outvol, --outvol-only and --fill-lat-vents when the intensity volume is not preprocessed (no --wm, or --no-intensity-proc after it): no volume is written and --outvol-only places the surface; larmorx ends with an error by default (rule B)";
    FS_1557 = "FS-1557", "FreeSurfer", true,
        "mris_place_surface --fill-lat-vents writes two working volumes, bin0.mgz and bin.mgz, into the current folder (a leftover of its development), over any file of that name; larmorx does not write them by default (reproduce: written)";
    FS_1558 = "FS-1558", "FreeSurfer", true,
        "mris_place_surface ends with status 0 when a second output (--ripflag-out, --local-max, --target, the --tps files), or --fit's surface, cannot be written; larmorx ends with status 1 after the writer's messages by default (reproduce: 0)";
    FS_1559 = "FS-1559", "FreeSurfer", true,
        "mris_place_surface does not check that it was given an input volume (--invol) and a hemisphere (--lh or --rh): without the first, or without the second where the midline is frozen, it crashes (status 139); larmorx ends with an error by default (status 1)";
    FS_1560 = "FS-1560", "FreeSurfer", true,
        "a path of 2,000 bytes or more that mris_place_surface makes from --s does not fit its buffer: the official build aborts (*** buffer overflow detected ***, status 134); larmorx keeps the whole path by default, noted";
    FS_1860 = "FS-1860", "FreeSurfer", true,
        "mris_place_surface --shrink reads as many faces of a vertex as it has neighbours: at a surface's open edge a vertex has one more neighbour than faces, and FreeSurfer reads past its list (memory); larmorx takes the vertex's own faces, in both modes, noted";
    FS_1861 = "FS-1861", "FreeSurfer", true,
        "a surface placement's step moves the vertices part by part of the surface's bounding box, then those between the parts; when a neighbour closer than 0.01 mm turns a vertex's step so that it would leave its part, FreeSurfer moves the part's later vertices twice and none of those between the parts; larmorx moves each vertex once by default (reproduce: FreeSurfer's result on one thread), noted";
    FS_1862 = "FS-1862", "FreeSurfer", false,
        "a surface placement's step tried again after its error rose looks for meeting faces where the rejected try had put them, until they move again, so two faces can be moved through each other; kept in both modes (the end of the placement removes the faces that meet either way: looking where they are brings nothing on whole heads), noted where it matters";
    FS_1863 = "FS-1863", "FreeSurfer", true,
        "mris_place_surface --location-mov-len has no effect in FreeSurfer: the force towards the target locations keeps its own longest step, 0.25 mm; larmorx uses the length given by default (reproduce: 0.25), noted";
    FS_1864 = "FS-1864", "FreeSurfer", true,
        "a surface placement towards target locations writes past a list of 500,000 entries for a surface of more vertices (memory); larmorx keeps no such list, in both modes, noted";
    FS_1865 = "FS-1865", "FreeSurfer", true,
        "mris_place_surface --cover-seg frees the volume the surface is then positioned on, except for a pial surface with --wm: FreeSurfer crashes or ends with an error of memory contents; larmorx keeps the volume by default (reproduce: status 139 at the first positioning), noted";
    FS_1866 = "FS-1866", "FreeSurfer", true,
        "mris_place_surface prints the weights --repulse and --surf-repulse give and then places the white surface with 5 and 0 all the same, and the pial one with 5 for --surf-repulse 0; larmorx uses the weights given by default (reproduce: FreeSurfer's), noted";
    FS_1867 = "FS-1867", "FreeSurfer", false,
        "mris_place_surface with --hinge or --spring_nzr (and --fit): an edge without length or a face without area gives its vertices no number for a gradient (the cost printed is -nan), and they stay where they are while the others move; kept in both modes, noted";
    FS_1868 = "FS-1868", "FreeSurfer", true,
        "mris_place_surface --fit goes on without the input surface or the volume when one does not read, and crashes (status 139); larmorx ends with status 1 after the reader's messages by default (reproduce: status 139)";
    FS_1869 = "FS-1869", "FreeSurfer", false,
        "mris_place_surface --fit never reads the target surface it is given: the location's force pulls each vertex back to where it started; kept in both modes (an unfinished option of FreeSurfer's), noted";
    FS_1870 = "FS-1870", "FreeSurfer", true,
        "mris_place_surface --tps with a file that is not JSON, or whose points, coordinates or vox2ras are not what they must be, ends with an uncaught exception (an abort, status 134), for the coordinates only at the first positioning; larmorx ends with an error naming what is wrong and status 1 by default (reproduce: status 134)";
    FS_1871 = "FS-1871", "FreeSurfer", true,
        "mris_place_surface --tps pulls the neighbours of the vertex nearest to each point; when another vertex becomes the nearest one while the surface moves, FreeSurfer goes on pulling the neighbours of the first one; larmorx those of the vertex nearest now by default (reproduce: as FreeSurfer), noted";
    FS_1872 = "FS-1872", "FreeSurfer", true,
        "mris_place_surface --tps crashes (status 139) with a weight below 0, and when it writes --tps-vector for points in the surface's own coordinates (tkreg) or --tps-mask, --tps-vector or --tps-patch with a weight of 0; larmorx writes these files by default and refuses a weight below 0 (reproduce: status 139)";
    FS_1873 = "FS-1873", "FreeSurfer", true,
        "mris_place_surface --tps with a point farther than 10 m from every vertex (or a surface with every vertex frozen) pulls the vertex -1, in memory it does not own, and aborts in the end (status 134); larmorx ends with an error by default (status 1; reproduce: status 134 at the first positioning)";
    FS_1874 = "FS-1874", "FreeSurfer", true,
        "mris_place_surface --mmvol: where a limit of the cortex's intensities lies below the darkest one within 7 mm of a vertex (or no cortex is that near), FreeSurfer reads the number before its histogram's list, which holds the list's size: 0, or a number next to it; larmorx takes the same number, in both modes, noted";
    FS_1875 = "FS-1875", "FreeSurfer", true,
        "mris_place_surface --mmvol does not check that it was given a segmentation (--seg), that the volumes are of the same size and that the T2 or FLAIR volume is of bytes, shorts or floats: it crashes (status 139) or reads outside them; larmorx ends with an error by default (status 1)";
    FS_1876 = "FS-1876", "FreeSurfer", true,
        "mris_place_surface --mmvol with a FLAIR volume fits a Gaussian to the intensities around each vertex that nothing reads; where the histogram ends before the fit's search does, it reads memory past the lists and, by what that memory holds, may crash or never end (seen on a small synthetic head: 13 of 20 identical runs); larmorx does not make that fit, in both modes";
    FS_1877 = "FS-1877", "FreeSurfer", true,
        "mris_place_surface --mm-refine does not check that it was given a segmentation (--seg), that every volume was read and that they are of the input volume's size: it crashes (status 139) or reads outside them; larmorx ends with an error by default (status 1)";
    FS_1878 = "FS-1878", "FreeSurfer", true,
        "mris_place_surface --mm-refine keeps the labels, the white matter and the vessels along each vertex's normal in lists it does not clear: a vertex's search that looks past what was read for it finds there what the vertices before it left; larmorx finds nothing there by default (reproduce: FreeSurfer's), noted";
    FS_1879 = "FS-1879", "FreeSurfer", false,
        "mris_place_surface --mm-refine freezes a vertex when another fold lies just ahead of it, looking only at the vertices not frozen so far: of two folds that touch, the one whose vertices come first in the surface is frozen and the other moves; kept in both modes, noted";
    FS_1880 = "FS-1880", "FreeSurfer", true,
        "mris_place_surface --mm-refine prints, for each volume, the two numbers before a list (the line ` ah <x> 0`): what the memory there holds, a number next to 0 that changes with what the program did before; larmorx prints the one the list's size gives, in both modes";
    FS_1881 = "FS-1881", "FreeSurfer", false,
        "mris_place_surface --mm-refine compares an intensity with the cortex around a vertex by exp(-d^2 / (2 s)), s the standard deviation where the variance belongs, so the likeness falls off much faster than the intensities' spread says; kept in both modes (its threshold, --mm-min-p-grey, was chosen with it)";
    FS_1882 = "FS-1882", "FreeSurfer", true,
        "mris_sphere -expand with -debug and then -w crashes (status 139): the expansion writes its status line into a log that is opened only later; larmorx writes no line there by default (reproduce: the crash), noted";
    FS_1883 = "FS-1883", "FreeSurfer", true,
        "mris_inflate whose inflated surface or sulcal depths cannot be written (a folder that is not there) prints the writers' messages, then its usual last lines, and ends with status 0: a script goes on without the file; larmorx prints the same lines and ends with status 1 by default (reproduce: status 0)";
    FS_1884 = "FS-1884", "FreeSurfer", true,
        "mris_smooth whose smoothed surface, curvature or area cannot be written (a folder that is not there) prints the writers' messages and ends with status 0: a script goes on without the file; larmorx prints the same lines and ends with status 1 by default (reproduce: status 0)";
    FS_2195 = "FS-2195", "FreeSurfer", false,
        "mris_place_surface --mmvol with --intensity above 0 takes the vertices' target values from the second volume and pulls the first volume's intensities towards them: one image against the other's values; kept in both modes, noted (recon-all gives the weight 0 with a second volume)";
    FS_2250 = "FS-2250", "FreeSurfer", true,
        "mris_place_surface --area-map ends with status 0 when its map cannot be written (--curv-map and --thickness end with 1); larmorx ends with status 1 by default (reproduce: 0)";
    FS_2251 = "FS-2251", "FreeSurfer", true,
        "mris_place_surface --rip-overlay does not check that the overlay holds a value for every vertex: a smaller one is read past its end (memory); larmorx ends with an error, in both modes, noted";
    FS_2252 = "FS-2252", "FreeSurfer", true,
        "mris_place_surface --spring_nzr crashes (status 139) before the first scale when no edge has all four corners free (every vertex frozen, on a small surface); larmorx takes the mean length of all edges for the resting one by default (reproduce: status 139)";
    FS_2253 = "FS-2253", "FreeSurfer", true,
        "mris_place_surface --rip-label takes the vertices of faces that still cross for vertices of the label when the input surface's crossings could not all be removed: outside the label they stay free (for the first scale with --rip-midline of a white surface, for all of them otherwise); larmorx freezes them by default";
    FS_2254 = "FS-2254", "FreeSurfer", true,
        "mris_place_surface --mmvol: where the search from a vertex passes the end of the volume, FreeSurfer reads the label of another voxel (past a row's end the next row's first), and past the last voxel of all what lies in memory; larmorx finds no label there by default (reproduce: FreeSurfer's voxel, 0 past the last), noted";
    FS_2196 = "FS-2196", "FreeSurfer", true,
        "mris_place_surface --tps-vector writes scanner millimetres where a TrackVis file holds voxels, and a header without a matrix, version and size: other readers refuse the file, and with voxels other than 1 mm the lines stand beside the surface; larmorx writes a file of version 2 that every reader places alike by default (reproduce: FreeSurfer's bytes), noted";
    FS_2255 = "FS-2255", "FreeSurfer", true,
        "mris_place_surface without --adgws-in detects the intensities' statistics after its options are read, so the limits given one by one (--white_border_hi and the nine others) are lost without a word; larmorx keeps the given ones by default (reproduce: lost), noted";
    FS_2256 = "FS-2256", "FreeSurfer", true,
        "mris_place_surface --tps crashes (status 139) with 0 rings or fewer around the vertices nearest to a point; larmorx pulls those vertices alone by default (reproduce: status 139), noted";
    FS_2257 = "FS-2257", "FreeSurfer", true,
        "mris_place_surface --shrink with a limit so near the faces' mean area that they cannot all lie below it (0 deviations) shrinks one face after another and never ends; larmorx stops after 1,000 times as many as the surface has faces, in both modes, noted";
    FS_2258 = "FS-2258", "FreeSurfer", true,
        "mris_place_surface --s takes the subject's own intensity volume, white matter, segmentation and parcellation in place of those --invol, --wm, --seg and --aparc name, without a word, but for the surface of --rip-surf, which gets the parcellation --aparc names or none; larmorx uses the files given by default, the subject's own where none is, for both surfaces (reproduce: FreeSurfer's), noted";
    FS_2259 = "FS-2259", "FreeSurfer", true,
        "mris_place_surface --shrink with every face beside a frozen vertex (--mm-refine freezes them all where the surface lies on the white one) takes the mean area of no face, 0, for its limit, draws the whole surface to points and crashes (status 139); larmorx shrinks nothing by default (reproduce: status 139), noted";
    FS_2260 = "FS-2260", "FreeSurfer", true,
        "mris_curvature -stretch without the smoothwm surface beside the input crashes (status 139) after the reader's messages; larmorx ends with status 1 there by default (reproduce: status 139)";
    FS_2261 = "FS-2261", "FreeSurfer", true,
        "mris_curvature -distance without the sphere beside the input goes on: every vertex lies at the origin, is moved a little for want of a normal, and the neighbours are those that chance puts near; larmorx ends with the message for a sphere that does not read and its status by default (reproduce: FreeSurfer's neighbours)";
    FS_1395 = "FS-1395", "FreeSurfer", true,
        "mri_tessellate copies the output's file name into a 1,024-byte buffer that the official build checks: a name of 1,024 bytes or more aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: FreeSurfer's abort), noted";
    FS_1396 = "FS-1396", "FreeSurfer", true,
        "mris_extract_main_component ends with status 0 (after its last message, done) when its output surface cannot be written: larmorx ends with status 1 after the writer's messages by default (reproduce: 0)";
    FS_1397 = "FS-1397", "FreeSurfer", true,
        "mris_extract_main_component numbers a surface's connected components in 16-bit vertex marks: from the 32,768th component on the numbers do not fit, so no further vertex joins a component (each later vertex is printed as a component of its own with nothing counted, X=0 at (-nan, -nan, -nan)), and from the 65,537th the numbers wrap onto earlier ones, whose vertices may then be kept with the main component; larmorx numbers them in full by default (reproduce: FreeSurfer's), noted when a surface has more than 32,767 components";
    FS_1398 = "FS-1398", "FreeSurfer", true,
        "mris_defects_pointset counts the defects by each vertex's defect number truncated toward zero, but places a vertex by its number minus 1 (in single precision) truncated: a number between 0 and 1 then joins defect 1 (and with no number of 1 or more the program crashes, status 139), and a number of 2^24 or more whose single-precision value minus 1 rounds back up is placed past the last defect and left out; larmorx places every vertex by its truncated number by default (reproduce: FreeSurfer's places, the crash and the vertex left out), noted";
    FS_1399 = "FS-1399", "FreeSurfer", true,
        "mris_defects_pointset with a label holding a vertex number beyond the surface's vertices prints the mask's error and then crashes (status 139); larmorx gives a clear error by default (status 1)";
    FS_1400 = "FS-1400", "FreeSurfer", true,
        "mris_defects_pointset ends with status 0 (after its last message, done) when its point set cannot be written: larmorx ends with status 1 and an error by default (reproduce: 0)";
    FS_1451 = "FS-1451", "FreeSurfer", true,
        "mri_label2label --label-cortex crashes (status 139) when no vertex of the surface lies on cortex by the segmentation; larmorx gives a clear error by default (status 1)";
    FS_1452 = "FS-1452", "FreeSurfer", true,
        "mri_label2label --label-cortex crashes (status 139) when, after its cortex label is eroded and dilated, no connected piece of the label has an area of 1 mm2 or more; larmorx gives a clear error by default (status 1)";
    FS_1453 = "FS-1453", "FreeSurfer", true,
        "mri_label2label reports a source label point whose vertex number equals the surface's vertex count as unassigned (it builds its lookup table and says it is assigning vertex numbers) but leaves it as it is, then stops at it with its error for a vertex the surface does not have (status 1); larmorx assigns it the closest vertex as the other unassigned points by default (reproduce: FreeSurfer's), noted";
    FS_1454 = "FS-1454", "FreeSurfer", true,
        "mri_label2label --to-scanner reads its template volume but never converts the label to scanner coordinates; larmorx converts it by default as the option's help says (reproduce: unconverted), noted";
    FS_1455 = "FS-1455", "FreeSurfer", true,
        "mri_label2label --label-cortex with a hippocampus-and-amygdala switch that is not a number uses a value it never set; larmorx gives a clear error by default (status 1; reproduce: 0, noted)";
    FS_1456 = "FS-1456", "FreeSurfer", true,
        "mri_label2label --paint leaves out the points farther than its distance but keeps the source label's point count, so the target label is written with an extra point at vertex -1 (0, 0, 0), and gives each painted point the statistic of the source point at its own place in the shorter list; larmorx writes only the painted points, each with its own statistic, by default (reproduce: FreeSurfer's), noted";
    FS_1457 = "FS-1457", "FreeSurfer", true,
        "mri_label2label --paint onto a surface with more vertices than the source registration surface (or with no vertex found) reads outside the registration surface's vertices; larmorx gives a clear error by default (status 1; reproduce: status 139)";
    FS_1458 = "FS-1458", "FreeSurfer", true,
        "mri_label2label --sample with a surface that cannot be read prints its error message with an argument missing (the surface's name in the program's place, then what the missing argument reads); larmorx prints the program's name and the surface's by default (status 255 in both modes)";
    FS_1459 = "FS-1459", "FreeSurfer", true,
        "mri_label2label ends with status 0 (after ERROR: writing label file and its last message) when the target label cannot be written; larmorx ends with status 1 by default (reproduce: 0)";
    FS_1460 = "FS-1460", "FreeSurfer", true,
        "mri_label2label crashes (status 139) when a transform, mask or label its next step needs is missing: an --xfm file that cannot be read, a --surf-label2mask or --outmask label with a vertex beyond the surface, an inversion or --annot-fill-holes label that cannot be made; larmorx gives a clear error by default (status 1)";
    FS_1488 = "FS-1488", "FreeSurfer", true,
        "mri_em_register ends with status 0 (after its last lines) when its output transform cannot be written: larmorx ends with status 1 after the same messages by default (reproduce: 0)";
    FS_1491 = "FS-1491", "FreeSurfer", true,
        "mri_label2label --usepathfiles with a path whose point line does not read (or ends the file) frees the path twice and glibc aborts the program (status 134, its double-free message, the program's buffered output lost) before the error message; larmorx prints the error and ends with status 1 by default (reproduce: the abort)";
    FS_1492 = "FS-1492", "FreeSurfer", true,
        "mri_label2label --usepathfiles with a path of a negative point count prints an error message whose line number is the low bits of an address (it changes from run to run); larmorx prints the line number, in both modes, noted";
    FS_1493 = "FS-1493", "FreeSurfer", true,
        "mri_label2label --usepathfiles with a path before any VERSION line reads the path with a version it never set; larmorx gives a clear error by default (status 1; reproduce: the official build's reading), noted";
    FS_1494 = "FS-1494", "FreeSurfer", true,
        "mri_label2label --usepathfiles with a path file that is empty checks a line buffer it never wrote, and with a folder in its place reads it forever (an error line each time); larmorx takes the empty buffer as empty and stops a folder with a clear error (status 1), in both modes, noted";
    FS_1495 = "FS-1495", "FreeSurfer", true,
        "mri_label2label --srcmask without its format crashes (status 139) while loading the mask; larmorx reads the mask in the format its file's name says by default (reproduce: the crash), noted";
    FS_1496 = "FS-1496", "FreeSurfer", true,
        "mri_label2label --srcmask <name> <thresh> curv looks for the curvature file under a folder named (null) instead of the subjects folder; larmorx looks in SUBJECTS_DIR by default (reproduce: (null)), noted";
    FS_1497 = "FS-1497", "FreeSurfer", true,
        "mri_label2label --srcmask <file> <thresh> paint (or w) with a values file that cannot be read goes on with the vertices' values as they were (zeros), so the mask is built from them; larmorx gives a clear error by default (status 1; reproduce: the zeros), noted";
    FS_1498 = "FS-1498", "FreeSurfer", true,
        "mri_label2label --srcmask gives each point it keeps the position and statistic of the source label's point at the kept count (its vertex number its own), so after a point is left out the kept points carry other points' positions and statistics; larmorx keeps each point's own by default (reproduce: FreeSurfer's), noted when they differ";
    FS_1499 = "FS-1499", "FreeSurfer", true,
        "mri_label2label --usepathfiles prints WARNING: Multiple paths read, only using first one. for any path file with one path or more, and crashes (status 139) on a path file with no path; larmorx prints the warning only for more than one path by default (reproduce: always) and gives a clear error for no path (status 1; reproduce: the crash)";
    FS_1500 = "FS-1500", "FreeSurfer", true,
        "mri_label2label --baryfill prints its delta but always fills the faces at barycentric steps of 0.1; larmorx fills them at steps of delta by default (reproduce: 0.1), noted when they differ; a delta that is not above 0 is an error in both modes";
    FS_1501 = "FS-1501", "FreeSurfer", true,
        "mri_label2label --baryfill with a delta that is not a number prints delta = and a value it never set; larmorx gives a clear error by default (status 1; reproduce: 0.000000 printed, noted)";
    FS_1502 = "FS-1502", "FreeSurfer", true,
        "mri_label2label --baryfill with a label point at a negative vertex (a volume label's) writes into the memory before its vertex mask, and glibc aborts the program when the mask is freed (status 134, double free or corruption (out) measured for a surface of fewer than 32,768 vertices; the program's buffered output lost); larmorx leaves such points out of the mask by default (reproduce: the abort)";
    FS_1503 = "FS-1503", "FreeSurfer", true,
        "defect2seg --cortex without --s cannot work: no option names the segmentation the cortex label is made from, so the cortex step runs without one and fails (ERROR:, status 1) after the output and temporary folders and the log are made; larmorx gives a clear error first by default";
    FS_1504 = "FS-1504", "FreeSurfer", true,
        "defect2seg's log line Defect2seg-Run-Time-Min gives the run's seconds divided by 50, not 60; larmorx divides by 60 by default";
    FS_1505 = "FS-1505", "FreeSurfer", true,
        "defect2seg without --s stops with 'SUBJECTS_DIR: Undefined variable.' (status 1) when SUBJECTS_DIR is not set, after making its output folder, temporary folder and the log's first lines, although it never uses the subjects folder; larmorx leaves the log line 'setenv SUBJECTS_DIR' empty and goes on by default";
    FS_1506 = "FS-1506", "FreeSurfer", true,
        "defect2seg --sd <dir> always ends the script with 'setenv: Too many arguments.' and exit status 0, before anything is done: a caller sees success and no outputs; larmorx sets SUBJECTS_DIR to <dir> by default";
    FS_1507 = "FS-1507", "FreeSurfer", true,
        "defect2seg --lh and --rh with fewer than their four words say 'requires three arguments'; larmorx says four by default";
    FS_1508 = "FS-1508", "FreeSurfer", true,
        "defect2seg --s ignores --log and --nolog: the log is always <subject>/scripts/defect2seg.log; larmorx honours them by default";
    FS_1509 = "FS-1509", "FreeSurfer", true,
        "mris_remove_intersection ends with status 0 (after its last message) when its output surface cannot be written: larmorx ends with status 1 after the writer's messages by default (reproduce: 0)";
    FS_1510 = "FS-1510", "FreeSurfer", true,
        "mris_remove_intersection's options -V, -map, -notches and -remove-hah given fewer values than they read: FreeSurfer reads past its arguments and crashes (status 139) or, past the end of the list, takes the process's environment strings as names; larmorx gives a clear error by default (status 1; reproduce: the crash, a name past the list's end taken as missing, noted)";
    FS_1511 = "FS-1511", "FreeSurfer", true,
        "mris_remove_intersection -notches and -remove-hah with a number that does not parse (a distance, threshold, cluster size, dilation or smoothing count) use a value that was never set; larmorx gives a clear error by default (status 1; reproduce: 0, noted)";
    FS_1512 = "FS-1512", "FreeSurfer", true,
        "mris_remove_intersection -notches and -remove-hah end with status 0 when an output (the point set, the cluster volume, the hinge mask) cannot be written: larmorx ends with status 1 after the same messages by default (reproduce: 0)";
    FS_1513 = "FS-1513", "FreeSurfer", true,
        "mris_remove_intersection -notches with a label holding a vertex number beyond the surface's vertices prints the mask's error and goes on as if no label were given; larmorx gives a clear error by default (status 1; reproduce: FreeSurfer's)";
    FS_1514 = "FS-1514", "FreeSurfer", true,
        "mris_remove_intersection -notches with a pial surface of fewer vertices than the white surface reads past the pial surface's vertices for a notch's centroid; larmorx gives a clear error by default (status 1; reproduce: those coordinates taken as 0, noted)";
    FS_1515 = "FS-1515", "FreeSurfer", true,
        "mris_remove_intersection -remove-hah with an STL output surface writes it and ends with status 1 without its last lines (the STL writer answers 1 when it succeeds); larmorx ends with status 0 after them by default (reproduce: 1)";
    FS_1516 = "FS-1516", "FreeSurfer", true,
        "mris_euler_number -t without its threshold (the last argument) crashes (status 139); larmorx gives a clear error by default (status 1; reproduce: the crash)";
    FS_1517 = "FS-1517", "FreeSurfer", true,
        "mris_euler_number -o with a file that cannot be opened for writing crashes (status 139) after its counts, which a pipe then loses; larmorx gives a clear error by default (status 1, the counts kept; reproduce: the crash)";
    FS_1518 = "FS-1518", "FreeSurfer", true,
        "mris_euler_number -p ends with status 0 when the patch cannot be written: larmorx ends with status 1 after the same messages by default (reproduce: 0)";
    FS_1519 = "FS-1519", "FreeSurfer", true,
        "mris_euler_number -p with a surface name of 1,019 bytes or more aborts (status 134) before the patch, its name too long for a 1,024-byte buffer; larmorx takes the name whole by default (reproduce: the abort)";
    FS_1520 = "FS-1520", "FreeSurfer", true,
        "mris_remesh aborts (status 134, its output lines not yet written out lost) when one of its remesher's internal checks fails (seen: a --nvert target the edge contractions cannot reach, --nvert with --iters 0); larmorx ends with status 1 after the same message by default (reproduce: the abort)";
    FS_1521 = "FS-1521", "FreeSurfer", true,
        "mris_remesh --desired-face-area with an area of 0, a negative zero, NaN or one so small that the vertex count it asks for is outside the int range converts that count without a defined result (x86-64 gives INT_MIN, so the remesher stops with its message about the target vertex count, status 1); larmorx gives a clear error by default (reproduce: FreeSurfer's message)";
    FS_1522 = "FS-1522", "FreeSurfer", true,
        "mris_remesh ends with status 0 and mris_remesh done when its output surface cannot be written; larmorx ends with status 1 after the write's message by default (reproduce: status 0)";
    FS_1523 = "FS-1523", "FreeSurfer", true,
        "mris_fix_topology -sphere_smooth with a negative count smooths the sphere for about four billion rounds (the count runs down past its smallest value), so the program never ends in practice; larmorx gives a clear error by default (reproduce: an error at the endless loop)";
    FS_1524 = "FS-1524", "FreeSurfer", true,
        "mris_fix_topology writes a defect found after its first 25,000 past the end of its defect list (memory it does not own); larmorx keeps every defect, in both modes, noted";
    FS_1525 = "FS-1525", "FreeSurfer", true,
        "mris_fix_topology with an option's value missing at the end of its arguments (or the hemisphere missing after the subject) uses a missing name, printed and used as (null), or crashes converting a missing number (status 139); larmorx gives a clear error by default";
    FS_1526 = "FS-1526", "FreeSurfer", true,
        "mris_fix_topology with an -sdir folder, an -suffix or a SUBJECTS_DIR of 1,024 bytes or more aborts (status 134) on its 1,024-byte buffer; larmorx gives a clear error by default";
    FS_1527 = "FS-1527", "FreeSurfer", true,
        "mris_fix_topology aborts (status 134) when the brain or white-matter volume's name it builds is 1,020 bytes or more long before .mgz is added (its 1,024-byte buffer); larmorx uses the whole name by default";
    FS_1528 = "FS-1528", "FreeSurfer", true,
        "mris_fix_topology's per-defect white, gray, border and gradient histograms count a value whose bin is just past the last (a white or gray value of 255.5 or more, a gradient rounded past the range) one place past their counts (memory the program does not own); larmorx counts it in the last bin by default (reproduce: dropped), noted";
    FS_1529 = "FS-1529", "FreeSurfer", true,
        "mris_fix_topology's genetic search reads its white and gray intensity histograms outside their 256 bins when a defect's volume holds an intensity below -0.5 (or a mean past the last bin): memory the program does not own; larmorx reads the nearest bin, in both modes, noted";
    FS_1530 = "FS-1530", "FreeSurfer", true,
        "mris_fix_topology's genetic search stores each sampled intensity of a defect's volume as a byte without a range check: an intensity outside 0 to 255 after truncation (a float volume) is a conversion C leaves undefined, the low byte on x86-64; larmorx clamps it to 0 to 255 by default (reproduce: the low byte), noted";
    FS_1561 = "FS-1561", "FreeSurfer", true,
        "mris_fix_topology's messages for the weights set through FS_QCURV, FS_CURV, FS_MRI and FS_UNMRI (setting <name> = <value>) print the weight in force before the setting (1.000), not the value set; larmorx prints the value set by default (reproduce: 1.000), noted";
    FS_1562 = "FS-1562", "FreeSurfer", true,
        "mris_fix_topology's genetic search clusters the defect's crossing edges in fixed-size lists (room for 25 more edges at a vertex than its neighbours in the corrected surface, 40 clusters around an edge) and writes past them when a vertex or an edge has more (memory the program does not own); larmorx's lists grow, in both modes, noted";
    FS_1563 = "FS-1563", "FreeSurfer", false,
        "mris_fix_topology's genetic search smooths a candidate patch (smoothing types 2 and above, -ga's type 2) from the offsets of every other neighbour of a vertex, divided by the neighbour count rounded up to even (about half the mean offset): kept in both modes (rule C: on 749 defects of 24 recorded hemispheres the full mean found a better patch 345 times and a worse one 395)";
    FS_1564 = "FS-1564", "FreeSurfer", false,
        "mris_fix_topology's genetic search draws the parents of the crossovers left after each selected patch's share from weights of the patches' fitnesses not taken relative to the best patch's (their exponentials nearly 0, or overflowing), so nearly every such draw picks the last selected patch: kept in both modes (rule C: on 749 defects of 24 recorded hemispheres weights relative to the best found a better patch 361 times and a worse one 352)";
    FS_1565 = "FS-1565", "FreeSurfer", true,
        "mris_fix_topology's genetic search with 1 patch (-patches 1), or with patches whose fitnesses are equal within FLT_EPSILON only pairwise, reads a rank of the patches that was never given (memory never written); larmorx reads the first patch there, in both modes, noted";
    FS_1566 = "FS-1566", "FreeSurfer", true,
        "mris_fix_topology's genetic search loops forever when every parent chosen for the crossovers is the same patch (with 2 patches, -patches 2, at the first generation); larmorx ends with an error in both modes, named";
    FS_1567 = "FS-1567", "FreeSurfer", false,
        "mris_fix_topology's genetic search discards the defect's vertices no patch has used and then, with fewer than 10 vertices left, reports none discarded: the vertex elimination ends and they are left out of the count of eliminated vertices: kept in both modes (rule C: counting them changed no patch of 749 defects of 24 recorded hemispheres)";
    FS_1568 = "FS-1568", "FreeSurfer", false,
        "mris_fix_topology's genetic search ends a vertex elimination early by comparing the worst vertex's place in the defect, not its fitness, with a threshold that halves at every elimination of the run: kept in both modes (rule C: on 749 defects of 24 recorded hemispheres the comparison by fitness found a better patch 194 times and a worse one 187)";
    FS_1569 = "FS-1569", "FreeSurfer", true,
        "mris_fix_topology's genetic search with more than 1,000 patches (-patches) writes past its room for 1,000 (memory the program does not own); larmorx's room grows, in both modes, noted";
    FS_1570 = "FS-1570", "FreeSurfer", true,
        "mris_fix_topology's genetic search with a negative number of patches (-patches) makes no patch and then retessellates the defect with an order never made (memory never written); larmorx ends with an error, in both modes, named";
    FS_1571 = "FS-1571", "CTN", true,
        "a condition message of 256 to 1,023 bytes (a file name of about 215 bytes or more in a message, as when an existing file that is not DICOM is identified) is copied into the condition stack's 256-byte text with its ending zero one byte past it: FreeSurfer's official build ends there (*** buffer overflow detected ***, status 134); larmorx keeps the first 256 bytes by default, noted (reproduce: the program's end)";
    FS_1572 = "FS-1572", "FreeSurfer", true,
        "mris_fix_topology's random search with a negative number of iterations (USE_RANDOM_TOPOLOGY_CORRECTION in the environment without -random) scores no patch and then retessellates the defect with an order never made (memory never written: the official build ended with a segmentation fault, status 139, on every measured run); larmorx ends with an error, in both modes, named";
    FS_1573 = "FS-1573", "FreeSurfer", true,
        "mris_fix_topology -retessellation_mode: when a new triangle drops more of a vertex's neighbours than its walk over them had passed, the walk steps back before the start of the neighbour list and reads the places there (memory the program does not own); larmorx skips those places, in both modes, noted";
    FS_1574 = "FS-1574", "FreeSurfer", true,
        "mris_fix_topology -variable 1: the crossing test's arc-set callback reads the neighbour of every arc it visits through the arc's vertex's neighbour list, which a vertex removed from the retessellation no longer has (a null pointer): FreeSurfer ends with a segmentation fault (status 139) when it visits such an arc; larmorx goes on by default (the value read decides nothing), reproduce: status 139, noted";
    FS_1575 = "FS-1575", "FreeSurfer", true,
        "mris_fix_topology -variable 1: a triangle closed by a new edge is added (mrisAddFace) without checking that its vertices can take it, so mrisAddFace's assertion (mrisCanAttachFaceToVertices) ends the program on real surfaces; larmorx keeps the assertion (its message; status 1 by default, 139 with reproduce, as FS-03), the mode's triangles not corrected (rule D: not measured; no pipeline uses -variable)";
    FS_1576 = "FS-1576", "FreeSurfer", true,
        "mris_fix_topology -edge_table 1: when an edge whose list of crossing edges is incomplete (more than 1,000) is tested after another edge was added in the same pass, the crossing test revises its arc set before it was ever made (a null pointer): FreeSurfer ends with a segmentation fault (status 139); larmorx makes the set by default (the test then answers as on any other edge), reproduce: status 139, noted";
    FS_1577 = "FS-1577", "FreeSurfer", true,
        "mris_fix_topology with FREESURFER_intersectDefectEdges_old and _new both set checks its two crossing tests against each other and, when they disagree, prints a message and crashes on purpose (status 139; its further diagnostic lines, which print memory addresses, are not reproduced); larmorx keeps the one-by-one test's answer by default, reproduce: the message and status 139, noted";
    FS_1749 = "FS-1749", "FreeSurfer", true,
        "mri_coreg --ras2ras writes the matrix between the two volumes' voxels into a file that says it is one between scanner coordinates (and makes --regdat's from it): a wrong registration; larmorx writes the matrix between scanner coordinates";
    FS_1756 = "FS-1756", "FreeSurfer", true,
        "mris_fix_topology's last step takes the faces that cut each other out of other positions than those it writes: it reports none left and its file keeps them (14 to 754 pairs in recon-all's recorded files); corrected: taken out of the surface that is written (reproduce: FreeSurfer's file)";
    FS_2206 = "FS-2206", "FreeSurfer", true,
        "mris_fix_topology -wi writes the original surface's positions (the patches' where they were moved to) under the inflated surface's name; corrected: the inflated surface's own positions of the vertices that are left";
    FS_2207 = "FS-2207", "FreeSurfer", true,
        "mris_fix_topology takes an obtuse corner of a face for a right one where it weighs the faces around a vertex by their angles there (the cosine is cut to 0..1): which side of the surface some voxels lie on; corrected: the corner's own angle";
    FS_2208 = "FS-2208", "FreeSurfer", true,
        "mris_fix_topology's two lines about the corrected surface's face areas hold no numbers (-nan +- -nan (1000.00-->-1.00)): it divides by an area that was never set; corrected: the areas' mean, spread, least and largest";
    FS_2209 = "FS-2209", "FreeSurfer", true,
        "mris_fix_topology -correct_defect ends with an error's status (252) though it did what it was asked; corrected: status 0";
    FS_2399 = "FS-2399", "FreeSurfer", true,
        "mri_watershed's analysis of the basins beside the brain's: a basin that is not taken for brain, but whose first voxel was marked as looking like white matter, goes into the brain's basin from that voxel on in the order of the voxels, its voxels before it do not; larmorx leaves the whole basin outside by default (rule A), noted; reproduce: the part that FreeSurfer takes";
    FS_2400 = "FS-2400", "FreeSurfer", true,
        "mris_fix_topology's greedy search (without -ga), where no defect keeps a vertex, writes a surface with as many vertices as the given one had: those of the defects lie at the coordinates' origin, without a face; corrected: they are left out";
    FS_2401 = "FS-2401", "FreeSurfer", true,
        "mri_tessellate -new to an STL file (<name>.stl) writes the file and ends with status 1, without its last line, as if it had failed; corrected: status 0 and the line";
    FS_1759 = "FS-1759", "FreeSurfer", true,
        "mri_em_register -trans 0, -max_angle 0 and fewer than one step (-steps, -s) make a search that never ends; larmorx looks at a range of one value once, and fewer than one step is an error, in both modes";
    FS_1800 = "FS-1800", "FreeSurfer", true,
        "labelling the thin white matter of the temporal lobe (mri_ca_label -tl): a sheet of white matter that reaches a face of the volume is continued outside it, in other memory";
    FS_1801 = "FS-1801", "FreeSurfer", true,
        "mri_ca_label -debug_voxel with an atlas without neighbour statistics crashes at the voxel's report; corrected: the report leaves them out";
    FS_1802 = "FS-1802", "FreeSurfer", true,
        "mri_ca_label with USE_PARTIAL_VOLUME_STUFF set: a pair of labels of which the atlas has only one there counts as nearly certain, wins over every other and crashes the program; corrected: such a pair is left out";
    FS_1803 = "FS-1803", "FreeSurfer", true,
        "mri_ca_label -r with a segmentation of another size than the input reads and writes outside its memory; an error in both modes";
    FS_1804 = "FS-1804", "FreeSurfer", true,
        "aligning enlarged ventricles (mri_ca_label -bigventricles -align with a linear transform) scales the atlas's distances by a number that is never written (0 in the official program); corrected: by 1";
    FS_1805 = "FS-1805", "FreeSurfer", true,
        "fsr-checkxopts (recon-all's check of an expert-options file) takes two blank lines for a command given twice and stops (ERROR: multiple occurrences of a command in expert options file ..., status 1), so recon-all refuses the file; corrected: blank lines count for nothing";
    FS_1806 = "FS-1806", "FreeSurfer", true,
        "fs-check-os without --check or --no-check, and FS_CHECK_OS not set, ends with 'setenv: Too many arguments.' (status 1) instead of the check its help promises; corrected: the check is made";
    FS_1807 = "FS-1807", "FreeSurfer", true,
        "mri_seg_diff does not compare the sizes of its two volumes: the voxels one of them does not have are read from other memory, or crash the program; corrected: an error, status 1 (reproduce reads those voxels as 0)";
    FS_1808 = "FS-1808", "FreeSurfer", true,
        "mri_seg_diff ends with status 0 when its output volume cannot be written; corrected: status 1 after the writer's messages";
    FS_1809 = "FS-1809", "FreeSurfer", true,
        "recon-all -grp <group>, the check of the process's group, always stops: when the group is right, its name is read again as a flag (ERROR: Flag <group> unrecognized.); corrected: recon-all goes on";
    FS_1810 = "FS-1810", "FreeSurfer", true,
        "recon-all -washu_mprage is always refused (ERROR: cannot specify both -mprage and -washu_mprage) unless -no-mprage is given too, because -mprage is on by itself; corrected: -washu_mprage takes its place";
    FS_1811 = "FS-1811", "FreeSurfer", true,
        "recon-all -xopts-clean, which removes the expert options kept from an earlier run, is always refused (ERROR: cannot specify both -xopts-clean and -xopts-use), because -xopts-use is on by itself and no flag turns it off; corrected: the kept options are removed";
    FS_1812 = "FS-1812", "FreeSurfer", true,
        "recon-all with -sd <folder> stops with 'SUBJECTS_DIR: Undefined variable.' (status 1) when the environment does not set SUBJECTS_DIR, although -sd gives it and its own message says so; corrected: -sd's folder is used";
    FS_1813 = "FS-1813", "FreeSurfer", true,
        "recon-all with -sd <folder> reads the recon-all line of global-expert-options.txt from the environment's SUBJECTS_DIR, and every other line of it from -sd's folder; corrected: all of it from -sd's folder";
    FS_1814 = "FS-1814", "FreeSurfer", true,
        "recon-all stops with 'FREESURFER: Undefined variable.' (status 1) when only FREESURFER_HOME is set, not FREESURFER (its set-up script sets both; the call without -no-v8); corrected: FREESURFER_HOME is used";
    FS_1815 = "FS-1815", "FreeSurfer", true,
        "recon-all -onlyversions stops without a subject (recon-all: version check failed) and with one makes a subject's folders and files in /tmp; corrected: it prints the versions and writes nothing";
    FS_1816 = "FS-1816", "FreeSurfer", true,
        "recon-all -csurfdir <installation> goes on in that installation's folder, so names given relative to the starting folder after it are not found, and keeps the atlases of the first installation; corrected: names from the starting folder, the atlases of the installation given";
    FS_1817 = "FS-1817", "FreeSurfer", true,
        "recon-all -watershed without its argument stops with 'argv: Subscript out of range.' instead of its message for it (both status 1); corrected: ERROR: flag -watershed requires one argument";
    FS_1818 = "FS-1818", "FreeSurfer", true,
        "recon-all reads names given relative to the starting folder (-log, -status, -done, -license, -twm, -gca-dir, -gcs-dir, -avgcurvtifpath, -patch, -measuredir, -restart) from the folder of each step: logs are split between folders, atlases and points not found; corrected: every name from the starting folder";
    FS_1819 = "FS-1819", "FreeSurfer", true,
        "recon-all -superclean stops with 'set: No match.' (status 1) when the subject's mri folder is empty or missing; corrected: there is nothing to remove and it goes on";
    FS_1820 = "FS-1820", "FreeSurfer", true,
        "recon-all -umask with a value that is no file mask stops before any work ('umask: Improper mask.') with status 0, as if it had finished; corrected: status 1";
    FS_1821 = "FS-1821", "FreeSurfer", true,
        "recon-all stops with 'if: Expression Syntax.', without its error exit (no error file, the running mark left behind, so the next run refuses to start), when an input it made in mri/orig cannot be read; with -dontrun and two or more inputs, always; corrected: the error exit, and with -dontrun the next command";
    FS_1822 = "FS-1822", "FreeSurfer", true,
        "recon-all -samseg with -force-update always fails: samseg2recon is given the word force-update without its dashes and refuses it; corrected: --force-update";
    FS_1824 = "FS-1824", "FreeSurfer", true,
        "recon-all -synthmorph reads the expert options of fs-synthmorph-reg and does not give them to it; corrected: it gets them";
    FS_1825 = "FS-1825", "FreeSurfer", true,
        "recon-all -fix-vsinus gives mri_vsinus_seg the expert options of the program recon-all ran before it (mri_mcadura_seg's or mri_normalize's), besides its own; corrected: its own only";
    FS_1826 = "FS-1826", "FreeSurfer", true,
        "recon-all -fix-ento-wm stops with 'vols: Subscript out of range.', without its error exit, when stats/entowm.stats is missing or has no volumes; with -dontrun on a new subject, always; corrected: the error exit, and with -dontrun the next command";
    FS_1827 = "FS-1827", "FreeSurfer", true,
        "recon-all -calabel does not notice when mri_ca_label fails: it goes on, and with an aseg.auto_noCCseg.mgz of an earlier run it finishes without an error on the old labels; corrected: the error exit";
    FS_1828 = "FS-1828", "FreeSurfer", true,
        "recon-all -long -normalization gives mri_normalize the expert options meant for mri_nu_correct.mni, and not its own; corrected: its own";
    FS_1829 = "FS-1829", "FreeSurfer", true,
        "recon-all's error file names another command than the one that failed: mri_watershed for the mri_em_register before it (-skullstrip), the command before for bbregister, mri_convert, mri_normalize and mri_mask on a second image (-T2pial, -FLAIRpial); corrected: the command that failed";
    FS_1830 = "FS-1830", "FreeSurfer", true,
        "csvprint ends with a Python error (IndexError) on a row that is one value too short for a field asked for, and takes shorter rows for missing data; corrected: every short row is missing data";
    FS_1831 = "FS-1831", "FreeSurfer", true,
        "recon-all -multistrip does not notice when mri_log_likelihood fails: it takes the last line it printed for the likelihood and mostly stops there with 'if: Expression Syntax.', without its error exit; corrected: the error exit";
    FS_1832 = "FS-1832", "FreeSurfer", true,
        "recon-all's log says 'StopMaskSCM update not needed' after the stop mask was made as well as when it was not; corrected: only when it was not";
    FS_1833 = "FS-1833", "FreeSurfer", true,
        "recon-all -curvHK -parallel (-all, -autorecon2) removes the links lh.white.H, lh.white.K (rh.) and makes them again at the same time: now and then one is lost, and the run ends with 'Cannot find lh.white.H' or without the link (a race); larmorx removes them first, in both modes, noted";
    FS_1834 = "FS-1834", "FreeSurfer", true,
        "recon-all -surfreg (-all, -autorecon3) with an expert-options file stops with 'if: Expression Syntax.', without its error exit, before the surface registration; corrected: rca-surfreg gets the file";
    FS_1835 = "FS-1835", "FreeSurfer", true,
        "recon-all loses the expert options of a program when they are -n alone (mri_tessellate -n, mri_watershed -n): the program runs without them; corrected: it gets -n";
    FS_1836 = "FS-1836", "FreeSurfer", true,
        "recon-all -wmparc gives mri_segstats (stats/wmparc.stats) the expert options meant for mri_surf2volseg-wmparc, not its own, and prints the command without them; corrected: its own, printed";
    FS_1837 = "FS-1837", "FreeSurfer", true,
        "rca-long-tp-init, rca-base-init and longmc end at their option -sd with 'setenv: Too many arguments.' and status 0, nothing done: the subjects folder can only be given by SUBJECTS_DIR; corrected: -sd sets it";
    FS_1838 = "FS-1838", "FreeSurfer", true,
        "recon-all accepts -base-affine and -base-invol with -base, and -conf2hires with -long, and gives none of them to the script that makes the base or starts the time point: the base is made with rigid registrations from orig.mgz, and the time point's rawavg.mgz is resampled where -conf2hires needs its own voxels; corrected: they are given on";
    FS_1839 = "FS-1839", "FreeSurfer", true,
        "recon-all -long gives rca-long-tp-init the expert options written for rca-base-init, and neither its own nor the expert-options file, so the options for longmc are lost; corrected: its own, and the file when it has options for longmc";
    FS_2080 = "FS-2080", "FreeSurfer", true,
        "rca-long-tp-init and rca-base-init without a subject (rca-base-init also with -tp before -base) end with the shell's 'subjid: Undefined variable.' and never reach their own message; corrected: the message, and -tp and -base in any order";
    FS_2081 = "FS-2081", "FreeSurfer", true,
        "longmc takes the several runs of a time point in the order in which its folder lists them, which depends on the file system and on when they were written: the first one's grid and the order of the average change with it; corrected: the names' order (001, 002, ...)";
    FS_2082 = "FS-2082", "FreeSurfer", true,
        "make_upright does not notice when mri_convert or mri_robust_register fails: it prints 'make_upright done' and ends with status 0, so recon-all -base goes on without the transform; corrected: the failed program's status";
    FS_2083 = "FS-2083", "FreeSurfer", true,
        "mri_add_new_tp looks for the new time point's norm.mgz twice and never for the base's: without it the first registration fails instead; corrected: ERROR: cannot find <base>/mri/norm.mgz";
    FS_2084 = "FS-2084", "FreeSurfer", true,
        "fname2stem stops with 'Division by 0.' for a file in the root folder, and knows its extensions in small letters only: longmc with several runs, which takes 001.MGZ for a run, stops there with a message of the shell's; corrected: both are taken";
    FS_2085 = "FS-2085", "FreeSurfer", true,
        "recon-all -long -normalization writes the output of mri_nu_correct.mni into mri/orig_nu.log and then the run's times over it: the log of the correction is lost; -dontrun empties the file; corrected: the program's lines, then the times, and nothing written with -dontrun";
    FS_1823 = "FS-1823", "FreeSurfer", true,
        "recon-all -show-edits does not count the edits of the volumes when one of the volumes it looks at is not there: the message of the missing one makes grep take the log for a binary file; larmorx counts them by default (reproduce: grep's message and the smaller number), noted";
    FS_2086 = "FS-2086", "FreeSurfer", true,
        "mri_concatenate_lta of a transform file that cannot be read crashes (status 139) after the reader's message; larmorx says that the file cannot be read, status 1 (reproduce: status 139), noted";
    FS_2087 = "FS-2087", "FreeSurfer", true,
        "mri_concatenate_lta takes a morph (.m3z, .mgz, .nii) for a linear transform: memory contents or a crash; larmorx says that it is not a linear transform (reproduce: status 139), noted";
    FS_2088 = "FS-2088", "FreeSurfer", true,
        "mri_concatenate_lta (a .xfm output), mri_map_cpdat, mri_fuse_segmentations, mri_compile_edits and mri_diff end as if an output had been written that could not be (status 0, or a crash for some of their text files); larmorx ends with status 1 (reproduce: FreeSurfer's end), noted";
    FS_2089 = "FS-2089", "FreeSurfer", true,
        "mri_concatenate_lta -rmsdiff crashes (status 139) with identity.nofile as the second transform or a file that cannot be written; larmorx ends with a clear error, status 1 (reproduce: status 139), noted";
    FS_2090 = "FS-2090", "FreeSurfer", true,
        "an option of mri_concatenate_lta or mri_compile_edits without its value at the end of the arguments crashes the program (status 139); larmorx says what the option needs, status 1 (reproduce: status 139), noted";
    FS_2091 = "FS-2091", "FreeSurfer", true,
        "names longer than the room for them: mri_compile_edits cuts a file name at 1,023 bytes and goes on with it, mri_map_cpdat -slf writes past its 2,000 bytes (memory corruption); larmorx keeps the name whole (reproduce: the cut one in mri_compile_edits), noted";
    FS_2092 = "FS-2092", "FreeSurfer", true,
        "mri_map_cpdat -slf takes control points in scanner coordinates (useRealRAS 1 in the file) for the surfaces' coordinates, so they land away from their place; corrected by default (reproduce: FreeSurfer's places), noted";
    FS_2093 = "FS-2093", "FreeSurfer", true,
        "mri_fuse_segmentations of time points whose volumes have another size than the input (no transform given) takes other voxels, or memory outside the volume; larmorx ends with a clear error, status 1 (reproduce: FreeSurfer's voxels where they are inside the volume), noted";
    FS_2094 = "FS-2094", "FreeSurfer", true,
        "mri_fuse_segmentations of labels below 0 or above 5307 (the cortical labels of aparc.a2009s+aseg among them) writes past its table (memory corruption); larmorx ends with a clear error in both modes, noted";
    FS_2095 = "FS-2095", "FreeSurfer", true,
        "mri_fuse_segmentations writes its labels in the input volume's type: with bytes (recon-all's norm.mgz) a label above 255 becomes 255, a part of the corpus callosum, and then white matter; larmorx writes integers there by default (reproduce: bytes), noted";
    FS_2098 = "FS-2098", "FreeSurfer", true,
        "mri_diff decides by the largest signed difference with --no-absdiff and --diffpct, and always starts from the first voxel's plain one: a volume that is smaller everywhere counts as the same (status 0); larmorx decides by the largest without the sign by default (reproduce: FreeSurfer's), noted";
    FS_2100 = "FS-2100", "FreeSurfer", true,
        "mri_diff --avg-diff counts the values in 32 bits: a wrong mean (even of the wrong sign) for more than 2,147,483,647 values; larmorx counts them whole by default (reproduce: FreeSurfer's), noted";
    FS_2101 = "FS-2101", "FreeSurfer", true,
        "mri_diff of two morphs (.m3z) of which one cannot be read crashes (status 139) after the reader's message; larmorx ends with status 1 (reproduce: status 139), noted";
    FS_2102 = "FS-2102", "FreeSurfer", true,
        "mri_diff --merge-edits of volumes of different sizes takes other voxels, or memory outside the smaller one; larmorx ends with a clear error, status 1 (reproduce: FreeSurfer's voxels where they are inside the volume), noted";
    FS_2103 = "FS-2103", "FreeSurfer", true,
        "mri_convert of a DICOM series that gives several images (the echoes, phases or scales of one enhanced file, or --dcm2niix-no-ForceStackSameSeries) writes the images as they were read: the options that change an image reach the last one only, and one that makes a new volume (-c, --out_orientation, -odt, ...) ends in memory contents or a crash; larmorx applies the options to every image by default (reproduce: the images as read, and status 139 where FreeSurfer writes freed memory), noted";
    FS_2104 = "FS-2104", "FreeSurfer", true,
        "the names mri_convert gives the several images of a DICOM series: two images with the same ending are written into one file, the second over the first; a folder's name with .gz or a name without an extension gives a wrong name; larmorx numbers equal names and looks at the file's own name only (reproduce: FreeSurfer's names), noted";
    FS_2105 = "FS-2105", "FreeSurfer", false,
        "every program but mri_convert that reads a DICOM file whose series gives several images takes the last one without a word (of an enhanced file with magnitude and phase images, the phase); kept in both modes, noted: convert the series with mri_convert and choose the file";
    FS_2106 = "FS-2106", "FreeSurfer", true,
        "a program that reads a second DICOM series in one run takes the first one's images again after freeing them: it crashes or reads memory contents; larmorx reads each series by itself (reproduce: status 134), noted";
    FS_2107 = "FS-2107", "FreeSurfer", true,
        "the scale factor MGH's scanners put in the comment of a DICOM file is not undone for a series of one file, and goes to other slices when the factors told are not one for each slice; larmorx gives every slice its own file's factor by default (reproduce: FreeSurfer's), noted";
    FS_2108 = "FS-2108", "FreeSurfer", true,
        "an option in mri_convert's --dcm2niix-opts without '=', or a comma in the folder of --dcm2niix-outdir, crashes the program (status 139); larmorx says which option has no value, status 1, and takes the folder's name whole (reproduce: status 139), noted";
    FS_2109 = "FS-2109", "FreeSurfer", true,
        "mri_convert --dcm2niix-singlefile ignores every other option of dcm2niix without a word (--dcm2niix-opts, --dcm2niix-outdir, -dcm2niix-createBIDS, --dcm2niix-no-ForceStackSameSeries, --dcm2niix-info-dump); larmorx follows them by default (reproduce: ignored), noted";
    FS_2110 = "FS-2110", "FreeSurfer", true,
        "a DICOM file whose series gives no image ends every program with status 1 and no error message (mri_convert --in_info -ro, where the converter ended well: a crash, status 139); larmorx says that no image could be made from it, status 1 (reproduce: FreeSurfer's end), noted";
    FS_2111 = "FS-2111", "FreeSurfer", true,
        "mri_convert --dcm2niix-info-dump of a DICOM series that gives no image crashes (status 139) and leaves an empty file; larmorx ends with an error, status 1 (reproduce: status 139), noted";
    FS_2112 = "FS-2112", "FreeSurfer", true,
        "mri_convert --first-dicom ends with 'ERROR: there is no first dicom file', status 1, for every DICOM file: the default reader never tells the first file; larmorx writes it by default (reproduce: the error), noted";
    FS_2113 = "FS-2113", "FreeSurfer", true,
        "mri_convert's options for FreeSurfer's older DICOM loaders (-dicomread0, -dicomread2, --sdcmlist, --auto-slice-res, --swap-slice-res, ...) do nothing without --no-dcm2niix, and nothing says so: with --sdcmlist the whole folder's series is read, not the files of the list; larmorx reads the files of the list by default (reproduce: the folder's), the other options are kept in both modes, noted";
    FS_2114 = "FS-2114", "FreeSurfer", true,
        "mri_convert --dcm2niix-dicom-flist with a list whose name does not end in .txt ends with 'Unable to find any DICOM images in <list>'; larmorx reads the list whatever its name by default (reproduce: FreeSurfer's message), noted";
    FS_2115 = "FS-2115", "FreeSurfer", false,
        "the name of a DICOM folder, or a value of --dcm2niix-opts, of 512 bytes or more is written past its room (memory corruption); larmorx takes it whole in both modes, noted";
    FS_2116 = "FS-2116", "FreeSurfer", true,
        "one of several images of a DICOM series that no FreeSurfer volume can hold (colour): mri_convert crashes (status 139) when it writes them, or writes none at all when it is the last; larmorx leaves that image out, with the reader's message (reproduce: FreeSurfer's end), noted";
    FS_2117 = "FS-2117", "FreeSurfer", true,
        "mri_convert --dcm2niix-info-dump says 'AcquisitionType unknown' for a series that tells it is 2D; larmorx says 2D by default (reproduce: unknown), noted";
    FS_2118 = "FS-2118", "FreeSurfer", true,
        "a Siemens DICOM series that tells no inversion time gets a TI of -1 ms, the other makers' 0; larmorx gives 0 to all by default (reproduce: -1), noted";
    FS_2119 = "FS-2119", "FreeSurfer", true,
        "the gradient directions of a Philips DICOM series are given as scanner directions (<name>.scanner_space.bvecs) though they are along the image's axes, as every other maker's: a program that turns them turns them twice; larmorx says voxel space by default (reproduce: scanner), noted";
    FS_2120 = "FS-2120", "FreeSurfer", true,
        "mri_convert --no-rescale-dicom (or FS_RESCALE_DICOM=0) does nothing for the default DICOM reader: the values come out scaled all the same, and only NII_RESCALE_OFF, which no text names, turns it off; larmorx leaves the values as they are by default (reproduce: scaled), noted";
    FS_2121 = "FS-2121", "FreeSurfer", true,
        "mri_convert --bvec-scanner (or FS_DESIRED_BVEC_SPACE=1) does nothing for the default DICOM reader: the gradient directions stay along the image's axes; larmorx gives scanner directions by default (reproduce: the image's), noted";
    FS_2122 = "FS-2122", "FreeSurfer", true,
        "mri_convert --dcm2niix-opts f=<pattern>: %f, the name of the folder of the files, gives nothing; larmorx gives the folder's name by default (reproduce: nothing), noted";
    FS_2123 = "FS-2123", "FreeSurfer", true,
        "a DICOM series with fewer scale factors of MGH's scanners than slices (files without one, or files that hold a volume each): the slices past the last factor are divided by memory contents; larmorx gives every slice its own file's factor by default (reproduce: 1 there), noted";
    FS_2124 = "FS-2124", "FreeSurfer", true,
        "a NIfTI image (or a DICOM series) whose sform has other voxel sizes than its pixdim, as a sheared or scaled one has: FreeSurfer warns ('voxels sizes are inconsistent') and takes the directions of the one with the sizes of the other, so the voxels lie elsewhere than the sform says; larmorx takes the sform's own sizes by default (reproduce: pixdim's), noted";
    FS_2125 = "FS-2125", "FreeSurfer", true,
        "FreeSurfer's own reading of a DICOM series (mri_convert --no-dcm2niix) sorts two files of one place and number by their acquisition time, but reads the series time (0008,0031) for it: the same for both, or, where the file has none, memory never set; corrected: the acquisition time (0008,0032)";
    FS_2126 = "FS-2126", "FreeSurfer", false,
        "FreeSurfer's oldest reading of a DICOM series (mri_convert --no-dcm2niix -dicomread0) of a first file without its place (0020,0032), or with fewer than three numbers in it: the volume's centre is computed from memory never set; larmorx takes 0 for each number the file does not tell in both modes, noted";
    FS_2193 = "FS-2193", "FreeSurfer", true,
        "mri_convert --left-right-swap-label-table: a second table that cannot be read crashes the swap of the labels (status 139), a first one gives the built-in swap in place of the tables; larmorx names the table and ends with an error";
    FS_2194 = "FS-2194", "FreeSurfer", true,
        "mri_vol2vol --soap with --inv smooths the moving volume, of which it has read the header alone, and crashes (status 139); larmorx ends with an error";
    FS_2200 = "FS-2200", "FreeSurfer", true,
        "longmc -conf2hires with -no-force-update (or RCA_LONGMC_FORCE_UPDATE=0) does not look at the base's transform to decide whether rawavg.mgz is up to date: when that transform is newer, orig.mgz is made again and rawavg.mgz stays in the old place; corrected: the transform counts for both";
    FS_2201 = "FS-2201", "FreeSurfer", true,
        "mri_add_new_tp keeps the last / of a name (a folder's name completed by the shell) in the files' names (three_to_b/.lta, two/_to_b.lta): the first registration's transform cannot be written, and a time point that is in the base already is not found there; corrected: the names without their last /";
    FS_2202 = "FS-2202", "FreeSurfer", true,
        "mri_add_new_tp adds the time point's name to the base's list before its last step: when mri_concatenate_lta fails, the next try is refused (already contained in base); corrected: the name last";
    FS_2300 = "FS-2300", "FreeSurfer", true,
        "recon-all -sbatch names the file for the job's output by the year, the month, the hour and the minute, without the day: a job of the same subject begun in the same minute of another day of the month writes over it; by default the day stands in the name";
    FS_1578 = "FS-1578", "FreeSurfer", true,
        "mris_fix_topology -save builds each file name (the folder, a slash and the file's own name) in a 500-byte buffer: a folder name long enough to make a name of 500 bytes or more overflows it (undefined behaviour); larmorx writes the whole name in both modes, noted";
    FS_1579 = "FS-1579", "FreeSurfer", true,
        "mris_fix_topology -mappings with a genetic or random search: after the first search of the first defect FreeSurfer always ends with a segmentation fault (status 139), and with that fault removed its mappings leave a hole in the surface; larmorx ends with a clear error before that search, reproduce: FreeSurfer's messages up to there and status 139, noted";
    FS_1580 = "FS-1580", "FreeSurfer", true,
        "mris_fix_topology -ga with the diagnostic bit 0x1000000 writes a snapshot of each defect's first patch and then leaves some of the original edges marked as in use, so the next patch does without them: asking for a diagnostic file can change the corrected surface; larmorx puts the edges back by default (reproduce: FreeSurfer's), noted";
    FS_1581 = "FS-1581", "FreeSurfer", true,
        "mris_register -sigma: the widths given on the command line are used for the first blur only; after the first epoch FreeSurfer puts its own list back (4, 2, 1 and 0.5), so every other width given is ignored; larmorx uses the widths given throughout by default (reproduce: FreeSurfer's list after the first epoch), noted";
    FS_1582 = "FS-1582", "FreeSurfer", true,
        "a blur of a map on the sphere (mris_register) keeps its weights while the map's size and the kernel's length stay the same, whatever the width: a width whose kernel has the length of the one before (such as 2 and 2.05) is blurred with the other width's weights; larmorx makes the weights for each width by default (reproduce: the weights kept), noted";
    FS_1583 = "FS-1583", "FreeSurfer", true,
        "mris_register's rigid search never ends when the largest angle is at most as many times the smallest as the number of angles (such as -min_degrees 8 with -max_degrees 64 and 8 angles): its step across the grid is 0; larmorx takes a step of 1 there, in both modes, noted";
    FS_1584 = "FS-1584", "FreeSurfer", true,
        "mris_register with an option missing its value at the end of the arguments reads a NULL argument and crashes (status 139); larmorx names the option, prints the help and ends with status 1 by default (reproduce: status 139)";
    FS_1585 = "FS-1585", "FreeSurfer", true,
        "mris_register copies some names (the output's last part, -C's file, -infname's surface) into 1,024-byte buffers that the official build checks: a longer name aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the name whole by default (reproduce: the abort)";
    FS_1586 = "FS-1586", "FreeSurfer", false,
        "mris_register -nonmax suppresses nothing: after finding the curvature's local maxima and minima it stores the curvature again, as its map on the sphere gives it, so the option only smooths the curvature a little; kept in both modes (what the suppression would do to a registration is not measured), noted";
    FS_1587 = "FS-1587", "FreeSurfer", true,
        "mris_register -vnum with 200 rings or more writes past its list of 200 rings (memory the program does not own); larmorx ends with an error, in both modes, named";
    FS_1588 = "FS-1588", "FreeSurfer", true,
        "mris_register -annot with an annotation that has no colour table looks for the medial wall with entries never set, so the vertices it leaves out depend on memory; larmorx ends with an error, in both modes, named";
    FS_1589 = "FS-1589", "FreeSurfer", true,
        "mris_register -keep-label with a label that holds a vertex the surface does not have prints an error and then crashes (status 139); larmorx ends with the message and status 1 by default (reproduce: status 139)";
    FS_1590 = "FS-1590", "FreeSurfer", true,
        "mris_register -inflated (or -infname) with a number of averages other than 256, 1,024, 4,096, ... (such as -a 512) never ends: its rounds take a quarter of the averages each time and wait for exactly 256; larmorx ends after the last round with at least 256 averages (or the first), in both modes, noted";
    FS_1760 = "FS-1760", "FreeSurfer", true,
        "mris_register with long-range distances (-vnum above 3 rings, or -multi_scale) keeps each vertex's current distances in a list too short for the neighbours it sampled: they are written over other vertices' distances and over the memory between them. On a small surface it crashes (status 134 or 139), on a whole hemisphere it ends with a result that depends on where its memory lies; larmorx gives every neighbour its place, in both modes, noted";
    FS_1761 = "FS-1761", "FreeSurfer", true,
        "mris_register -vsmooth: the rigid search writes each vertex's error into one place past the end of the list it was given (memory the program does not own), so on a small surface the program aborts at its end (munmap_chunk(): invalid pointer, status 134) after writing its result; larmorx writes nothing there, in both modes, noted";
    FS_1762 = "FS-1762", "FreeSurfer", false,
        "mris_register -vsmooth weighs each vertex's distance error by a smoothness that varies over the surface, but not the distances' pull on the vertex (the weight is computed and not used); the step taken is still the one that lowers the weighted error; kept in both modes, noted";
    FS_1763 = "FS-1763", "FreeSurfer", true,
        "mris_register with several fields (-addframe, -overlay, -distance) takes the sphere itself for the original surface, so every original distance is lost: with a distance weight (5 unless -dist changes it) the program ends with 'mrisComputeDistanceError: Too many errors!'; larmorx keeps the original surface and its distances by default, as the registration by one field does (reproduce: FreeSurfer's end), noted";
    FS_1764 = "FS-1764", "FreeSurfer", true,
        "mris_register with several fields crashes (status 139) when the sphere's bounding box is centred more than 0.1 from the origin: the fields are looked for in a copy of the surface that has none; larmorx samples the sphere moved to the origin, as with one field, by default (reproduce: the crash), noted";
    FS_1765 = "FS-1765", "FreeSurfer", true,
        "mris_register -overlay and -distance: the averages asked for an overlay are announced and never made (the count is read from the field after the last); larmorx averages each overlay as often as asked by default (reproduce: none), noted";
    FS_1766 = "FS-1766", "FreeSurfer", true,
        "mris_register -addframe with a field computed from a surface (0, the inflated surface's curvature, and 2, the smoothed white surface's) stops with a failed assertion (status 139); larmorx computes the curvature over the neighbourhood of 3, as the registration by one field does, by default (reproduce: FreeSurfer's end)";
    FS_1767 = "FS-1767", "FreeSurfer", false,
        "mris_register -addframe with a polar weight (l_pcorr above 0) replaces the pull of every other term on every vertex by one and the same vector, the angles of a turn of the whole sphere read as a shift; kept in both modes (nothing tells what a corrected term should weigh), noted";
    FS_1768 = "FS-1768", "FreeSurfer", true,
        "mris_register with more than 50 fields (-addframe, -overlay, -distance) writes past its table of 50 (memory the program does not own); larmorx ends with an error, in both modes, named";
    FS_1769 = "FS-1769", "FreeSurfer", false,
        "mris_register's older search for the best rotation (FREESURFER_MRISrigidBodyAlignGlobal_useOld in the environment) adds the centre of its grid of angles twice, so from the second level on it looks around twice the rotation it found; kept in both modes (a variable for looking for errors; the search in use does not), noted";
    FS_1770 = "FS-1770", "FreeSurfer", true,
        "tkregister2_cmdl's --sd has no effect: the program keeps the SUBJECTS_DIR of its environment, and stops when that is not set even if --sd is given; larmorx uses --sd's folder by default (from the option on: before --gca and --gca-skull)";
    FS_1771 = "FS-1771", "FreeSurfer", true,
        "tkregister2_cmdl's --rot and --trans work only with a registration read from the --reg file or --identity: with one computed from the headers, an .xfm, an .lta, an FSL matrix, a vox2vox matrix, an intermediate volume or --fstal the program stops with an error (status 1); larmorx applies them to the registration computed by default";
    FS_1772 = "FS-1772", "FreeSurfer", true,
        "tkregister2_cmdl ends with status 0 when a file it writes (--reg, --fslregout, --freeview, --ltaout, --xfmout, --fstal's talairach.xfm) cannot be created, after its message; larmorx ends with status 1 by default, after the same messages and the other files";
    FS_1773 = "FS-1773", "FreeSurfer", true,
        "tkregister2_cmdl --int with a target of another orientation than the coronal one of a conformed volume writes a registration that is wrong by the turn between the two; larmorx writes the right one by default";
    FS_1774 = "FS-1774", "FreeSurfer", true,
        "tkregister2_cmdl --vox2vox with a target that is not 256 x 256 x 256 voxels of 1 mm in the coronal orientation takes the matrix as one from the voxels of such a grid, not of the target as its help says; larmorx takes it as the target's by default";
    FS_1775 = "FS-1775", "FreeSurfer", true,
        "tkregister2_cmdl --targ-orientation with a target that is not 256 x 256 x 256 voxels of 1 mm in the coronal orientation: the geometry of the target written into --reg's .lta and --ltaout, and the matrices of --xfmout and --freeview, are the ones of the file's own orientation; larmorx uses the orientation given by default";
    FS_1776 = "FS-1776", "FreeSurfer", true,
        "tkregister2_cmdl --fstal with --ltaout, --xfmout, --freeview or a --reg .lta writes the target's centre as 0, and with a target or an atlas that is not in the conformed coronal orientation, or --no-zero-cras, writes the talairach.xfm's matrix (between scanner coordinates) as if it were a tkregister one into every other output; larmorx writes the registration the .xfm stands for, and the target's own centre, by default (reproduce: FreeSurfer's)";
    FS_1777 = "FS-1777", "FreeSurfer", true,
        "tkregister2_cmdl --gca-skull, a check, writes over the subject's talairach_with_skull.lta at once (the program has no window to save from), and writes the inverse registration, from the atlas to the subject; larmorx keeps the file's direction by default";
    FS_1778 = "FS-1778", "FreeSurfer", true,
        "tkregister2_cmdl --gca-skull falls back, when the atlas the transform names is not there, on an atlas that FreeSurfer 8.2.0 no longer installs (RB_all_withskull_2008-03-26.gca), and stops; larmorx takes 8.2.0's (RB_all_withskull_2020_01_02.gca) when the older one is missing, by default";
    FS_1779 = "FS-1779", "FreeSurfer", true,
        "tkregister2_cmdl's --conf-targ (the registration is one to the conformed target) has no effect: this build never conforms the target; larmorx uses the conformed target's geometry by default";
    FS_1780 = "FS-1780", "FreeSurfer", true,
        "tkregister2_cmdl --ixfm, --lta-inv, --gca and --gca-skull with a matrix that has no inverse go on without it, writing the registration of the headers alone; larmorx stops with an error by default (status 1)";
    FS_1781 = "FS-1781", "FreeSurfer", true,
        "tkregister2_cmdl crashes (status 139) for --size without its value, for a --det file that cannot be created and for --fstal's touch file when it cannot be created; larmorx gives a clear error by default (status 1, --size: 255)";
    FS_1782 = "FS-1782", "FreeSurfer", true,
        "tkregister2_cmdl builds names in buffers of 1,000 and 2,000 bytes, which the official build checks: a subject's name or a path beyond them ends the program ('*** buffer overflow detected ***: terminated', status 134), and the target's and talairach.xfm's paths are cut (with a message) and then not found; larmorx uses the whole names by default";
    FS_1783 = "FS-1783", "FreeSurfer", true,
        "tkregister2_cmdl keeps an existing registration file as <name>~ with a command of the shell that holds the name as it is: a name with blanks or signs the shell reads is not kept (the shell reads another command); larmorx keeps every name by default, and never runs a shell (reproduce: such a name is not kept, and nothing is run)";
    FS_1784 = "FS-1784", "FreeSurfer", true,
        "tkregister2_cmdl --fsl-targ and --fsl-targ-lr end with status 1 without a word when FSL's template is not under FSLDIR, and --feat goes on with a FreeSurfer subject's orig volume as the target; larmorx gives a clear error by default (status 1)";
    FS_1785 = "FS-1785", "FreeSurfer", true,
        "tkregister2_cmdl --fstal with a transforms folder that cannot be written waits for a character of its standard input before it goes on; larmorx prints the same text and does not wait by default";
    FS_1786 = "FS-1786", "FreeSurfer", true,
        "tkregister2_cmdl --fslregout with a registration that has no inverse crashes (status 139); larmorx gives a clear error by default (status 1)";
    FS_1787 = "FS-1787", "FreeSurfer", true,
        "tkregister2_cmdl --lta, --lta-inv, --gca and --gca-skull with a nonlinear morph, or with an .lta that holds no transform, read memory that is not a linear transform (garbage or a crash); larmorx gives a clear error in both modes";
    FS_1788 = "FS-1788", "FreeSurfer", true,
        "tkregister2_cmdl --freeview with --int writes 0 for the movable volume's voxel sizes in the file's second and third lines; larmorx writes the movable's by default";
    FS_1789 = "FS-1789", "FreeSurfer", true,
        "tkregister2_cmdl --reg with a name ending in .xfm writes an MNI transform without its matrix, and --ltaout with a name ending in .dat or .reg writes the matrix between voxels into a register.dat, where a tkregister one belongs; larmorx writes the registration in the file's own form by default";
    FS_2020 = "FS-2020", "FreeSurfer", true,
        "mris_register -L with a name its classifier does not have: the error names the classifier's file instead of the name; larmorx names both by default; reproduce: FreeSurfer's message";
    FS_2021 = "FS-2021", "FreeSurfer", true,
        "mris_register -L with a classifier that has no colour table: FreeSurfer prints two errors and goes on with the label numbered 0, whatever name was given; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's registration";
    FS_2022 = "FS-2022", "FreeSurfer", true,
        "mris_register -L with a label that holds a vertex the surface does not have (or one far from the classifier's sphere): FreeSurfer reads outside its tables; larmorx ends with an error that names the vertex by default (rule B), noted; reproduce: a crash's status, 139";
    FS_2023 = "FS-2023", "FreeSurfer", true,
        "FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1)";
    FS_2024 = "FS-2024", "FreeSurfer", true,
        "mri_segreg --out-reg with an .lta: FreeSurfer writes the anatomical volume as the transform's source and the registered volume as its destination, the wrong way round for a registration of tkregister's type, so a program that reads the file mirrors the image; larmorx writes them the right way round by default (rule A), noted; reproduce: FreeSurfer's order";
    FS_1461 = "FS-1461", "FreeSurfer", true,
        "mri_ca_normalize moves a control point whose neighbourhood is not uniform to the first uniform neighbour it finds, but gives the point the neighbour's row offset as its slice offset, so the point lands on another voxel than the one found uniform (and the region's intensity peak is taken there); larmorx moves it to the neighbour found by default (reproduce: FreeSurfer's voxel), noted when they differ";
    FS_1462 = "FS-1462", "FreeSurfer", true,
        "mri_ca_normalize counts the control points' intensities in histograms sized by the volume's range of values, not by its largest value: an intensity at or above that size (a volume whose smallest value is above 0, or a point outside the volume) is counted past the histogram (memory the program does not own); larmorx's region histograms grow to hold it by default (reproduce: the count dropped), noted";
    FS_1463 = "FS-1463", "FreeSurfer", true,
        "mri_ca_normalize reads a histogram bin outside the histogram when a histogram of the control points' intensities has no peak (the bin before the first: memory the program does not own), and with several inputs leaves the region means of the later inputs as an earlier region set them (never set at first); larmorx uses 0 for both, in both modes, noted";
    FS_1465 = "FS-1465", "FreeSurfer", true,
        "mri_ca_normalize with an option missing its value at the end of the arguments reads the end of its arguments: a name prints as (null) before the usage message, a number crashes (status 139); larmorx gives a clear error by default";
    FS_1466 = "FS-1466", "FreeSurfer", true,
        "mri_ca_normalize's atlas normalization of a volume of odd extent pads its smoothed bias field (a voxel short in that direction) with 0 before the last smoothing, so the last plane is made 0 and its neighbours darkened; larmorx repeats the field's last plane by default (reproduce: 0), noted";
    FS_1467 = "FS-1467", "FreeSurfer", true,
        "mri_ca_normalize -long with an atlas that holds a label of 1000 or more writes past its tables of label means (memory the program does not own); larmorx's tables hold every label, in both modes, noted";
    FS_1468 = "FS-1468", "FreeSurfer", true,
        "mri_ca_normalize -long with -seg regularizes an atlas it has not read and crashes; larmorx skips the regularization (the segmentation's normalization uses no atlas) by default (reproduce: status 139)";
    FS_1469 = "FS-1469", "FreeSurfer", true,
        "mri_ca_normalize -fsamples marks a control point rejected as an outlier at the voxel of another point of its region (the point of the same rank in the region's order rather than in the likelihood order); larmorx marks the outlier's own voxel by default (reproduce: FreeSurfer's), noted";
    FS_1470 = "FS-1470", "FreeSurfer", true,
        "mri_ca_normalize's message for a -t2mask or -amask T2 volume that cannot be read names -mask's volume ((null) without one); larmorx names the T2 volume by default (reproduce: FreeSurfer's message)";
    FS_1471 = "FS-1471", "FreeSurfer", true,
        "mri_ca_normalize -renorm with a line after the first that does not hold a label and an intensity keeps the numbers of the line before; larmorx gives a clear error by default (reproduce: the previous numbers)";
    FS_1472 = "FS-1472", "FreeSurfer", true,
        "mri_ca_normalize with an atlas of several inputs copies as many class means into each control point as the class has covariances, past the point's and the class's means (memory the program does not own); larmorx copies the means, in both modes, noted";
    FS_1473 = "FS-1473", "FreeSurfer", true,
        "mri_ca_normalize given an odd number of arguments after its options reads one input more than it has outputs for: it runs, writes the first outputs and crashes writing the last (a name past its arguments); larmorx stops at once with a clear error by default (reproduce: the run and the crash, status 139)";
    FS_1474 = "FS-1474", "FreeSurfer", true,
        "mri_ca_normalize with an option missing two or more values at the end of the arguments reads the environment's strings past its arguments' end as the later values (what it prints and uses then depends on the environment); larmorx gives a clear error by default (reproduce: empty strings)";
    FS_1475 = "FS-1475", "FreeSurfer", true,
        "mri_ca_normalize -seg or -aseg on a volume of odd extent reads its bias field (a voxel short in that direction after it is down- and upsampled) past its end; larmorx uses the field's nearest voxel by default (reproduce: the value read in the field's memory, 1000 past it), noted";
    FS_1477 = "FS-1477", "FreeSurfer", true,
        "mri_ca_normalize -renorm with a first line that does not hold a label and an intensity uses numbers never set (memory contents); larmorx gives a clear error by default (reproduce: 0 and 0)";
    FS_1476 = "FS-1476", "FreeSurfer", true,
        "mri_ca_normalize -seg or -aseg on a volume of another type than bytes, shorts, unsigned shorts or floats prints 'unsupported input type' and crashes; larmorx stops with a clear error by default (reproduce: status 139)";
    FS_1346 = "FS-1346", "FreeSurfer", true,
        "mri_ca_register with several input volumes on several threads: the intensity energy's distances share their working memory between the threads, so the morph changes from run to run; larmorx gives the one-thread result for any thread count";
    FS_1347 = "FS-1347", "FreeSurfer", true,
        "mri_ca_register -nobright crashes (signal 11) when the transform takes an image voxel outside the atlas, as it does for most images; larmorx takes such a voxel as non-brain by default (reproduce: the crash)";
    FS_1348 = "FS-1348", "FreeSurfer", true,
        "mri_ca_register -nobright on an image whose histogram has no peak (only zeros) takes its brightness threshold from memory contents; larmorx uses 0, with a notice";
    FS_1349 = "FS-1349", "FreeSurfer", true,
        "mri_ca_register -X or -L with a previous morph whose grid is larger than the atlas's prior grid reads past the atlas's priors (memory contents); larmorx ends with a clear error (status 1) in both modes";
    FS_1350 = "FS-1350", "FreeSurfer", true,
        "mri_ca_register -gsmooth with an atlas flagged as holding no classes (GCA_NO_GCS, the flag 0x10 in its header): a prior point whose smoothed neighbourhood keeps no label crashes the program (signal 11); larmorx gives it label 0 with prior 1, as every other such point, with a notice (reproduce: the crash)";
    FS_1351 = "FS-1351", "FreeSurfer", true,
        "mri_ca_register's smoothness energy leaves out every node of a column (fixed x and y) whose first node (z = 0) has an invalid position (a node mapped outside the image), as a centre and as a neighbour, so the energy, the printed RMS and the time steps change; corrected: only the nodes of invalid positions are left out (reproduce: the column)";
    FS_1352 = "FS-1352", "FreeSurfer", true,
        "mri_ca_register -renorm_map and -cross-sequence (the atlas's means renormalized by each label's histogram peak) crash (signal 11) unless the atlas holds a label above 100 with enough data: every recon-all atlas does not; larmorx ends the label loop after the last label and renormalizes, with a notice (reproduce: the crash, after the lines of every label)";
    FS_1353 = "FS-1353", "FreeSurfer", true,
        "mri_ca_register -renorm_map and -cross-sequence: the scale of a label the label loop never reached (an atlas label above the label above 100 that ended it, in the first frame) and the mode printed for an inferior lateral ventricle the atlas has no class of are values FreeSurfer never computed (memory contents); larmorx scales such a label by 1 and prints the label's mode over the atlas, with a notice";
    FS_1354 = "FS-1354", "FreeSurfer", true,
        "mri_ca_register -histo-norm (the atlas renormalized by matching label histograms of a library of subjects): the labels without a histogram in the library get a scale and an offset FreeSurfer never computed (memory contents), which it writes into the label intensities file (those lines differ from run to run) and applies to the atlas's classes of those labels (recon-all's atlas has six such labels); larmorx gives them scale 1 and offset 0 (no renormalization), with a notice (reproduce: 0 and 0, what FreeSurfer's runs show for those labels)";
    FS_1355 = "FS-1355", "FreeSurfer", true,
        "choosing the acquisition whose subjects are most like the input (mri_ca_label and mri_ca_register -histo-norm): the first subject of the list is left out of its acquisition's average";
    FS_1356 = "FS-1356", "FreeSurfer", true,
        "mri_ca_register -histo-norm with a label histogram library (label_scales.dat) that ends early or does not parse: FreeSurfer reads through a null pointer or keeps values it never read; larmorx stops with a clear error in both modes";
    FS_1357 = "FS-1357", "FreeSurfer", true,
        "mri_ca_register -cross-sequence-new (the atlas renormalized by tissue class): a label of the atlas's classes above its largest prior label is scaled by a value FreeSurfer never computed (memory contents); larmorx scales it by 1, with a notice";
    FS_1358 = "FS-1358", "FreeSurfer", true,
        "mri_ca_register -cross-sequence-new with a previous morph (-X or -L): the morph is used to look up each voxel's place in the atlas without being inverted, so every lookup fails (\"TransformSample: gcam has not been inverted!\" twice per voxel and tissue class) and nothing is renormalized; larmorx inverts the morph first, as the -renorm_map path with a previous morph does, with a notice (reproduce: FreeSurfer's lines and no renormalization)";
    FS_1359 = "FS-1359", "FreeSurfer", true,
        "mri_ca_register -twm with control points outside the input volume: the message '!!!!! <n> control points rejected for being out of bounds !!!!!!' prints a number it was never given (different in each run); larmorx prints the number of points rejected, with a notice, in both modes";
    FS_1360 = "FS-1360", "FreeSurfer", true,
        "mri_ca_register -twm without -T: a control point inside the volume is looked up in the atlas through a transform that does not exist yet, and the program crashes (a segmentation fault); larmorx uses the identity transform, as the program does later without -T, with a notice (reproduce: the crash)";
    FS_1361 = "FS-1361", "FreeSurfer", true,
        "mri_ca_register -twm with a control point inside the volume whose atlas position falls outside the atlas's prior grid: the program reads the point's hemisphere through a missing prior and crashes (a segmentation fault); larmorx uses the nearest prior point on the grid, with a notice (reproduce: the crash)";
    FS_1362 = "FS-1362", "FreeSurfer", true,
        "mri_ca_register -twm with a control point file that does not read (missing, or a label that does not load): the number of points is memory the program never wrote (its runs: no point; it continues after the reader's error); larmorx reads no point, with a notice, in both modes";
    FS_1363 = "FS-1363", "FreeSurfer", true,
        "mri_ca_register -W with several inputs: the atlas's most likely volume (its target) has one frame, and FreeSurfer writes the other inputs' means into frames it does not have (memory the program does not own; its runs crash with a segmentation fault); larmorx writes the first input's means only, with a notice (reproduce: the crash)";
    FS_1485 = "FS-1485", "FreeSurfer", true,
        "reading one frame, or the first frames, of a multi-frame MGH or MGZ volume takes its scan parameters (TR, flip angle, TE, TI, field of view) and its tags from the bytes of the frames not read: wrong values, or a tag length from voxel bytes that ends the program; corrected: the frames not read are passed over first";
    FS_1489 = "FS-1489", "FreeSurfer", true,
        "reading a frame below -1 of a volume (MRIreadEx, which programs call with a number of their own; no name gives one) takes voxels before the volume's own: a crash; an error as for a negative frame in a name, in both modes";
    FS_1490 = "FS-1490", "FreeSurfer", true,
        "lta_convert --initk of an ITK text file of several transforms: the numbers of a later one replace the others' without a message, status 0; larmorx says that the file holds more than one transform and ends with an error";
    FS_1730 = "FS-1730", "FreeSurfer", true,
        "talairach_avi registers the voxel array as if its axes were the conformed ones (left, inferior, anterior) whatever the header says: the same head stored in another voxel order (RAS, for one) gives a mirrored or turned, wrong transform with exit status 0; corrected: the volume is taken in the conformed order its header gives (recon-all always passes a conformed volume)";
    FS_1731 = "FS-1731", "FreeSurfer", true,
        "talairach_avi given an input it cannot read ends with exit status 1 and nothing on standard output, the reason only in its log; corrected: the reason on standard output too";
    FS_1736 = "FS-1736", "FreeSurfer", true,
        "talairach_avi --atlas given an atlas on another grid than MNI305's 256 x 256 x 256 voxels of 1 mm (with a mask on the same grid) takes the atlas's voxels as MNI305's: the transform is scaled and shifted by the grids' ratio (a grid of 8 mm: one eighth of the head's size) with exit status 0; corrected: the atlas's own grid, centred as MNI305's (the default atlas is on MNI305's grid)";
    FS_1600 = "FS-1600", "FreeSurfer", true,
        "the class modes of mris_autodet_gwstats (the intensities 1 mm inside and outside a surface counted in histograms of the volume's range, whose minimum is at most 10000) count a sample below that range (a volume whose voxels are all above 10000: its white matter, clipped to 110, samples far below the minimum) or a NaN sample in memory outside the histograms, and the result depends on that memory; larmorx leaves the sample out, in both modes, noted";
    FS_1601 = "FS-1601", "FreeSurfer", true,
        "mris_autodet_gwstats in a working folder of 2,000 bytes or more prints 'cd' followed by memory contents (a few bytes unrelated to the folder) instead of the folder's name; larmorx prints the whole name by default and nothing after 'cd' in reproduce, noted";
    FS_1602 = "FS-1602", "FreeSurfer", true,
        "mris_autodet_gwstats --s with a subject path of 2,000 bytes or more aborts (a checked buffer of 2,000 bytes); larmorx keeps the whole path by default (reproduce: the abort)";
    FS_1603 = "FS-1603", "FreeSurfer", true,
        "mris_autodet_gwstats ends with status 0 and 'done' when its output file cannot be opened, having written nothing; larmorx ends with an error message and status 1 by default (reproduce: status 0)";
    FS_1604 = "FS-1604", "FreeSurfer", true,
        "mris_curvature -distance with a neighbourhood that reaches 5,000 vertices goes on writing neighbours past its room for 5,000 (memory the program does not own); larmorx stops the list at 5,000, in both modes, noted";
    FS_1605 = "FS-1605", "FreeSurfer", true,
        "mris_curvature on a surface name without a dot ends with the message 'could not scan hemisphere from' followed by memory contents instead of the name; larmorx names the input by default and leaves the name empty in reproduce, noted";
    FS_1606 = "FS-1606", "FreeSurfer", true,
        "mris_curvature -p with a patch name whose first dot is its first or second character takes the hemisphere from memory before the name (memory contents) to find the surface beside it; larmorx takes the part before the dot, in both modes, noted";
    FS_1607 = "FS-1607", "FreeSurfer", true,
        "mris_curvature ends with status 0 when an output other than the mean curvature (.K, .diff, .ratio, .contrast, .neg, .max, .min, .stretch, .param) cannot be written, after the writer's messages; larmorx ends with status 1 there by default (reproduce: goes on)";
    FS_1608 = "FS-1608", "FreeSurfer", true,
        "mris_curvature with an option missing a numeric value (-distances, -distance, -thresh, -nbrs, -seed, -a, -v, -nparam, -curvs and its kin) at the end of the arguments reads a NULL argument and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1609 = "FS-1609", "FreeSurfer", true,
        "mris_curvature -curvs (and -H, -K, -k1, -k2, -k1k2) with a neighbourhood size that is not a number uses a value never set (memory contents); larmorx ends with a message and status 1 by default and uses 0 in reproduce, noted";
    FS_1610 = "FS-1610", "FreeSurfer", true,
        "mris_curvature -curvs (and its kin) with an output name of 2,000 bytes or more aborts (a checked buffer of 2,000 bytes); larmorx uses the whole name by default (reproduce: the abort)";
    FS_1611 = "FS-1611", "FreeSurfer", true,
        "mris_jacobian ends with status 0 when its output curvature cannot be written, after the writer's messages; larmorx ends with status 1 by default (reproduce: status 0)";
    FS_1612 = "FS-1612", "FreeSurfer", true,
        "mris_jacobian -v without its vertex number at the end of the arguments reads a NULL argument and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1613 = "FS-1613", "FreeSurfer", true,
        "mris_jacobian with a mapped surface holding a coordinate that is not finite (NaN or infinity; the reader of positions does not refuse them as the surface reader does) crashes (signal 11) when it computes the surface's areas; larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1614 = "FS-1614", "FreeSurfer", true,
        "a map on the sphere (mrisp_paint's template, mris_curvature -param's file) sampled at a frame it does not have (a number after # or -f outside it, or, with -n, the one after the last) is read outside the image's memory: values that depend on the process, or a crash for a negative or a far frame; larmorx ends with a message and status 1 by default (reproduce: zeros there, noted, and status 139 for a negative frame of a map of 128 KiB or more)";
    FS_1615 = "FS-1615", "FreeSurfer", true,
        "a map on the sphere (mrisp_paint, mris_curvature -param) whose image does not hold float values (an 8-bit or colour TIFF or JPEG image) is read as if it did, past its end; larmorx ends with a message and status 1 by default (reproduce: the bytes that exist, zeros past them, noted)";
    FS_1616 = "FS-1616", "FreeSurfer", true,
        "a surface without usable angles on the sphere (every vertex at one place, coordinates so large that their squares overflow) given to mrisp_paint or mris_curvature -param makes the sampling read far outside the map: a crash (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1617 = "FS-1617", "FreeSurfer", true,
        "mrisp_paint with an option missing its value (-coords, -SDIR, -NFRAMES, -a, -f, -v, -variance's field number) at the end of the arguments reads a NULL argument and crashes (signal 11); -variance with fewer values takes the environment's strings for them and ends with the help; larmorx ends with a message and status 1 by default (reproduce: status 139, or the help)";
    FS_1618 = "FS-1618", "FreeSurfer", true,
        "mrisp_paint -variance with a field computed from the surface (0, the inflated surface's mean curvature, or 2, the smoothed white surface's) always stops with a failed assertion (signal 11); larmorx computes it on the surface's largest neighbourhood, as the program means to, by default (reproduce: the assertion)";
    FS_1619 = "FS-1619", "FreeSurfer", true,
        "mrisp_paint -variance with a subject's file that cannot be read crashes (signal 11) while it writes its error message, which names a value never given; larmorx writes the message with the file's name and ends with status 252 by default (reproduce: status 139)";
    FS_1620 = "FS-1620", "FreeSurfer", true,
        "mrisp_paint ends with status 0 when its output (the curvature file, or -coords' surface) cannot be written, after the writer's messages; larmorx ends with status 1 by default (reproduce: status 0)";
    FS_1621 = "FS-1621", "FreeSurfer", true,
        "mrisp_paint with a subjects folder of 1,024 bytes or more (-SDIR, or SUBJECTS_DIR with -variance) aborts (a checked buffer of 1,024 bytes); larmorx keeps the whole name by default (reproduce: the abort)";
    FS_1622 = "FS-1622", "FreeSurfer", true,
        "mris_curvature -param with a file that cannot be read goes on without a map after the reader's messages and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1623 = "FS-1623", "FreeSurfer", true,
        "mris_curvature_stats with an option missing its value at the end of the arguments reads a NULL argument and crashes (signal 11; -h prints the help instead); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1624 = "FS-1624", "FreeSurfer", true,
        "mris_curvature_stats -b (the size of a histogram's bins) has no effect: the size is always the range over the number of bins; larmorx uses the size given by default, and refuses one that is not above 0 or whose bins pass the range's end, as the help says (reproduce: the range over the number)";
    FS_1625 = "FS-1625", "FreeSurfer", true,
        "mris_curvature_stats' filters (--lowPassFilter and its kin) are not applied to the map at hand, as the help says: with -G alone they test curvatures that are all 0, after curvature files they keep the vertices those files left (each file adding to the last one's), and the Gaussian filters test values not yet computed; the filtered count and area reported also hold the vertices just left out. larmorx filters each map by its own values and by the Gaussian curvature by default (reproduce: FreeSurfer's order and counts)";
    FS_1626 = "FS-1626", "FreeSurfer", true,
        "mris_curvature_stats -z (a vertex's curvatures set to 0) is lost with -G, which computes the Gaussian and mean curvatures after it, and never used without a curvature file; larmorx sets the vertex's curvature, Gaussian and mean curvature to 0 after they are computed too by default (reproduce: only the curvature files')";
    FS_1627 = "FS-1627", "FreeSurfer", true,
        "mris_curvature_stats -z with the number of vertices or a negative number writes outside the surface's memory; larmorx ends with FreeSurfer's message for a vertex out of range and its status 250 by default (reproduce: status 139 for a negative number; nothing set for the number of vertices, noted)";
    FS_1628 = "FS-1628", "FreeSurfer", true,
        "mris_curvature_stats with a label or a filter starts the extremes from the surface's first vertex even when it is left out, and counts the vertices left out in the histograms; larmorx takes only the region's vertices by default (reproduce: FreeSurfer's)";
    FS_1629 = "FS-1629", "FreeSurfer", true,
        "mris_curvature_stats reports the mean and the area-normalized integral over exactly one vertex as 0; larmorx reports them by default (reproduce: 0)";
    FS_1630 = "FS-1630", "FreeSurfer", true,
        "mris_curvature_stats -o with -h or -p does not write a curvature file's histogram: <stem>.<hemi>.<surface>.raw.hist is never created, and the norm.hist and scaled.hist of -n, -c, -d and -e stay empty; larmorx writes it to the file of the last step asked for by default (reproduce: FreeSurfer's)";
    FS_1631 = "FS-1631", "FreeSurfer", true,
        "mris_curvature_stats ends with status 0 when a curvature or label file cannot be written, after the writer's messages; larmorx finishes the report and ends with status 1 by default (reproduce: status 0)";
    FS_1632 = "FS-1632", "FreeSurfer", true,
        "mris_curvature_stats with a surface or label file name of 65,536 bytes or more aborts (a checked buffer), and with more than 1,000 maps writes past an array; larmorx keeps the names whole and needs no such array by default (reproduce: the abort; the maps past 1,000 as the others, noted)";
    FS_1633 = "FS-1633", "FreeSurfer", true,
        "mris_curvature_stats -p with a number of bins below 1 reports a histogram without bins (-h refuses it); larmorx ends with -h's message and status 252 by default (reproduce: no bins)";
    FS_1634 = "FS-1634", "FreeSurfer", true,
        "mris_curvature_stats -h and -p refuse a histogram whose last bin ends a rounding error above the largest value (Invalid <binSize> and <bins> combination, status 250): values above about 1e5, as the folding index of a real surface has, meet it by chance; larmorx checks only a size given by -b, with room for the rounding, by default (reproduce: the refusal)";
    FS_1635 = "FS-1635", "FreeSurfer", true,
        "mris_anatomical_stats with an option missing its value (or -i its second one) at the end of the arguments reads a NULL argument and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1636 = "FS-1636", "FreeSurfer", true,
        "mris_anatomical_stats goes on when the thickness file cannot be read, after the reader's message, and reports every thickness and volume as 0 with status 0; larmorx ends with a message and status 255 by default (reproduce: the zeros)";
    FS_1637 = "FS-1637", "FreeSurfer", true,
        "mris_anatomical_stats -log with more than one structure (-a) closes the log after the first structure and goes on writing to it: a crash or an abort at the second structure; larmorx writes a line for each structure by default (reproduce: the abort, status 134)";
    FS_1638 = "FS-1638", "FreeSurfer", true,
        "mris_anatomical_stats -i <low> <high> (only thicknesses in that range) has no effect; larmorx takes the mean thickness and its deviation from the vertices whose thickness lies in the range by default (reproduce: from all)";
    FS_1639 = "FS-1639", "FreeSurfer", true,
        "a subject whose white and pial surfaces have different numbers of vertices (mris_anatomical_stats' vertex volumes), or whose segmentation, ribbon and brain mask have different sizes (the brain volume statistics), is read outside its memory; larmorx refuses the surfaces with a message and status 1 by default (reproduce: the origin for the vertices that do not exist, noted) and takes the voxels outside a volume as 0 in both modes, noted";
    FS_1640 = "FS-1640", "FreeSurfer", true,
        "mris_anatomical_stats with a subjects folder of 1,024 bytes or more (SUBJECTS_DIR or -sdir) aborts (a checked buffer of 1,024 bytes); larmorx keeps the whole name by default (reproduce: the abort)";
    FS_1641 = "FS-1641", "FreeSurfer", true,
        "mris_anatomical_stats -a with an annotation file that holds no colour table reports an error for every vertex and crashes or ends without a result; larmorx ends with the program's own message for it (no color table loaded) and status 251 by default (reproduce: FreeSurfer's end)";
    FS_1642 = "FS-1642", "FreeSurfer", true,
        "mris_anatomical_stats ends with status 0 when -c's colour table cannot be written; larmorx finishes and ends with status 1 by default (reproduce: status 0)";
    FS_1643 = "FS-1643", "FreeSurfer", true,
        "mri_relabel_hypointensities without its output argument relabels the segmentation and then crashes (signal 11); larmorx ends with the usage and status 1 by default (reproduce: FreeSurfer's run, status 139)";
    FS_1644 = "FS-1644", "FreeSurfer", true,
        "mri_relabel_hypointensities ends with status 0 when its output cannot be written, after the writer's messages; larmorx ends with status 1 by default (reproduce: status 0)";
    FS_1645 = "FS-1645", "FreeSurfer", true,
        "mri_relabel_hypointensities -debug_voxel without its three numbers at the end of the arguments reads a NULL argument and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1646 = "FS-1646", "FreeSurfer", true,
        "mri_relabel_hypointensities with a surface's name of 1,024 bytes or more aborts (a checked buffer of 1,024 bytes); larmorx keeps the whole name by default (reproduce: the abort)";
    FS_1647 = "FS-1647", "FreeSurfer", true,
        "mri_relabel_hypointensities means to make a hypointensity of a cortex voxel deep inside the white surface, without a vertex near it, and never does (its distance, negative inside, is asked to be above 1); larmorx does by default when the voxel is more than 1 mm inside (reproduce: left as cortex)";
    FS_1650 = "FS-1650", "FreeSurfer", true,
        "mri_watershed with a brain radius (estimated, or given with -r) too large for the volume's size: the white matter statistics are taken in a cube that starts outside the volume, and FreeSurfer reads outside it (memory it does not own); larmorx stops with an error by default and in reproduce (mri_watershed Error: the brain radius is too large for the volume's size (use -r), status 1), noted";
    FS_1651 = "FS-1651", "FreeSurfer", true,
        "mri_watershed -s with -brain_atlas: the atlas's seeds (up to 20) are added after the user's in a table of 30, so from 11 of the user's on they can be written past it, over the seeds' count and the other parameters; larmorx keeps every seed in both modes, noted";
    FS_1652 = "FS-1652", "FreeSurfer", true,
        "mri_watershed -s with a seed beyond the volume's size (only negative coordinates are refused): FreeSurfer writes outside the volume (memory it does not own); larmorx stops with an error by default and in reproduce (mri_watershed Error: seed point outside the volume, status 1), noted";
    FS_1653 = "FS-1653", "FreeSurfer", true,
        "mri_watershed without -T1 on a volume whose white matter histogram puts the low end of its line fit below the histogram's first value: FreeSurfer reads the memory beside the histogram; larmorx takes those values as 0 in both modes, noted";
    FS_1654 = "FS-1654", "FreeSurfer", true,
        "mri_watershed with an option that takes values given last (or before too few arguments): FreeSurfer reads past its arguments and crashes (status 139); larmorx gives a clear error by default (mri_watershed: option <opt> needs <n> value(s), then the help, status 1); reproduce: the crash";
    FS_1655 = "FS-1655", "FreeSurfer", true,
        "mri_watershed with more than 50 -mask options: FreeSurfer's error message is built with a number where it expects text and the program crashes (status 139); larmorx prints mri_watershed: too many mask volumes specified (max=50) and ends with status 1 by default; reproduce: the crash";
    FS_1656 = "FS-1656", "FreeSurfer", true,
        "mri_watershed with seed points (the atlas's, -brain_atlas, or -s): the main basin's size it prints after the watershed's analysis adds, for each seed, a number read from memory that is not a size (about 10^14, changing from run to run), and its later test for a main basin too small then never succeeds; larmorx counts the main basin's voxels by default (rule A), noted; reproduce: each seed adds the fixed stand-in 93824992251904";
    FS_1657 = "FS-1657", "FreeSurfer", true,
        "mri_watershed, when the main basin found by the watershed is under a fifth of the brain's estimated size (possible only without seed points): the search for a complementary basin reads each basin's own voxel wrongly, so it passes over those voxels, and a basin whose intensity depth is 1 or 2 makes FreeSurfer crash (status 139); larmorx looks at every voxel of the search box by default (rule A), noted; reproduce: FreeSurfer's reading and the crash";
    FS_1658 = "FS-1658", "FreeSurfer", true,
        "mri_watershed on a volume whose brain lies near an edge, or a volume wider than 256 voxels: the search for a complementary main basin, the border search of -wat (with coordinates kept in bytes) and its growth can reach voxels outside the volume, which FreeSurfer reads and writes (memory it does not own); larmorx passes over those voxels in both modes, noted";
    FS_1659 = "FS-1659", "FreeSurfer", true,
        "mri_watershed -no_ta, -no_seedpt and -no_wta never change anything: with -brain_atlas the program turns the template's region parameters, the atlas's seed points and the template's weighting on whatever these options said, and without an atlas they are off anyway; larmorx turns the feature off with the atlas when its option is given by default (rule A), noted; reproduce: no effect";
    FS_1660 = "FS-1660", "FreeSurfer", true,
        "mri_watershed: the counts it prints after the cerebrospinal fluid's values (nb = <n>) start from memory FreeSurfer never wrote: 0 in every recorded run, but not defined; larmorx counts from 0 in both modes, not noted";
    FS_1661 = "FS-1661", "FreeSurfer", true,
        "mri_watershed with -brain_atlas where the atlas does not cover the head's surface (a wrong registration): a vertex near which the first point has no atlas label is given no region, and FreeSurfer then counts its intensities and reads its bounds outside its tables; the brain it finds changes; larmorx by default looks further inside for a region, as FreeSurfer does past unnamed labels (rule A), noted; reproduce: what FreeSurfer's official program computes";
    FS_1662 = "FS-1662", "FreeSurfer", true,
        "mri_watershed: when the cerebrospinal fluid's value is 0 or 1 FreeSurfer reads the histogram values around it from before its tables; larmorx counts them as 0 by default (rule A), noted; reproduce: the values the official program finds there where they are defined, else 0";
    FS_1663 = "FS-1663", "FreeSurfer", true,
        "mri_watershed: a brain region without cerebrospinal fluid around the fluid's value makes the correction of its grey matter histogram a division of 0 by 0: every count becomes 2^63 and the region's grey matter bounds come from that; larmorx leaves such a histogram as it is by default (rule A), noted; reproduce: FreeSurfer's bounds";
    FS_1664 = "FS-1664", "FreeSurfer", false,
        "mri_watershed checks the brain surface's shape against a template, but its erosion of the wrong vertices averages them with zeros and clears them all (0.00% of inaccurate vertices after it, whatever came before): a wrong shape is always accepted, and -atlas never corrects one (kept, rule C: with the marks themselves eroded and dilated the brain of five recorded heads is the same, and that of the sixth, whose strip fails either way, comes no nearer to another method's)";
    FS_1665 = "FS-1665", "FreeSurfer", true,
        "mri_watershed -LABEL without -useSRAS on a volume whose centre is not at the scanner's origin: the surfaces are written in scanner coordinates, read back in tkregister coordinates and used as if they were still in scanner coordinates: every label is shifted by the volume's centre; larmorx uses the read coordinates as what they are by default (rule A), noted; reproduce: FreeSurfer's shifted labels";
    FS_1666 = "FS-1666", "FreeSurfer", true,
        "mri_watershed -brainsurf, -surf, -shk_br_surf or -LABEL with a surface name that reaches 512 bytes with its ending: FreeSurfer writes it into 512 bytes and is stopped (buffer overflow detected, status 134) after the skull strip, without an output; larmorx writes the surfaces by default, noted; reproduce: the stop";
    FS_1667 = "FS-1667", "FreeSurfer", true,
        "mri_watershed -keep with edited volumes that are not as deep as they are high: the slices are counted by the height, so edits in later slices are lost, or slices past the last are read; larmorx uses the depth by default (rule A), noted; reproduce: the height";
    FS_1668 = "FS-1668", "FreeSurfer", true,
        "mri_watershed -brain_atlas with a transform between scanner coordinates (not voxel to voxel): FreeSurfer sets the centre of the atlas's space from the transform's target, then copies the input's header over it, so the atlas lies off by the difference of the two centres; larmorx keeps the target's centre by default (rule A), noted; reproduce: the input's centre";
    FS_1669 = "FS-1669", "FreeSurfer", true,
        "mri_watershed -brain_atlas with a nonlinear morph (.m3z) as the transform: FreeSurfer reads it as a linear transform and crashes; larmorx ends with an error by default, noted; reproduce: the crash's status, 139";
    FS_1670 = "FS-1670", "FreeSurfer", true,
        "mri_watershed -dark with a negative number: the last iterations count down from it and go on for hours; larmorx ends with an error in both modes (rule B), noted";
    FS_1671 = "FS-1671", "FreeSurfer", true,
        "mri_watershed with more than 20 exclusion masks (-xmask, or -sa-xmask's): FreeSurfer writes past its table of 20 and crashes when it applies them; larmorx applies them all by default, noted; reproduce: the crash's status, 139";
    FS_1672 = "FS-1672", "FreeSurfer", true,
        "talairach_afd with a transform that is only found under SUBJECTS_DIR (-subj with a subject's name from another folder): FreeSurfer looks for it there after it has failed to read it, so it always ends with could not parse; larmorx reads it there by default (rule A), noted; reproduce: the failure";
    FS_1673 = "FS-1673", "FreeSurfer", true,
        "talairach_afd with -T (or -threshold) as its last argument: the missing number is read past the arguments and the program crashes; larmorx ends with an error by default, noted; reproduce: the crash's status, 139";
    FS_1674 = "FS-1674", "FreeSurfer", true,
        "talairach_afd with a transform's or a training folder's name of 1,000 bytes or more: FreeSurfer is stopped (buffer overflow detected, status 134), or cuts a training file's name and does not find it; larmorx uses the whole name by default, noted; reproduce: FreeSurfer's ends";
    FS_1675 = "FS-1675", "FreeSurfer", true,
        "mri_matrix_multiply with a .xfm input: the file holds three rows, and FreeSurfer leaves the fourth as the last matrix read had it, zeros for the first: the translations of the matrices before it are lost from the product, and it cannot be inverted (-iim); larmorx takes the fourth row as 0 0 0 1 by default (rule A), noted; reproduce: FreeSurfer's product";
    FS_1676 = "FS-1676", "FreeSurfer", true,
        "mri_matrix_multiply with a matrix that cannot be inverted: FreeSurfer's message names what lies before its arguments in memory instead of the file, and it ends with status 0 without an output; larmorx names the file and ends with status 1 by default, noted; reproduce: status 0";
    FS_1677 = "FS-1677", "FreeSurfer", true,
        "mri_matrix_multiply with -im, -iim or -om as its last argument (a crash), or with more than 100 inputs or outputs (written past its tables); larmorx ends with an error, or takes them all, by default, noted; reproduce: the crash's status, 139, for the missing file";
    FS_1678 = "FS-1678", "FreeSurfer", true,
        "mri_matrix_multiply with a file that does not hold a whole matrix (an empty one, say): the numbers it lacks stay those of the matrix read before it, and a wrong product is written with status 0; avi2talxfm then writes a wrong talairach.xfm when its vox2vox file is missing; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's product";
    FS_1679 = "FS-1679", "FreeSurfer", true,
        "extract_talairach_avi_QA.awk (recon-all's Talairach quality number) on a machine whose language writes decimals with a comma: the system's awk reads every number up to its point and prints 0,00000; larmorx reads and prints the numbers with a point in both modes, noted";
    FS_1680 = "FS-1680", "FreeSurfer", true,
        "talairach_afd with a training file (-afd) that holds more numbers than it should: FreeSurfer writes the extra ones past its tables and crashes or aborts for the covariance's and the probabilities' file; larmorx ends with the message FreeSurfer has for a wrong count by default, noted; reproduce: the crash's or the abort's status";
    FS_1720 = "FS-1720", "FreeSurfer", true,
        "a version 4 .mat file whose name length is -1 (a damaged header): FreeSurfer allocates no memory for the name and reads up to 4,076 bytes of the file into it, so a file with more than a few bytes left crashes or aborts; larmorx refuses the file in both modes with the message FreeSurfer gives for a shorter one (only read <n> bytes of name (4294967295 specified)), noted";
    FS_1681 = "FS-1681", "FreeSurfer", true,
        "mris_ca_label -ml-annot (an atlas's most likely labels on an icosahedron): FreeSurfer always ends with a failed assertion, before it writes anything; larmorx writes the annotation by default, noted; reproduce: the assertion's lines and the crash's status, 139";
    FS_1682 = "FS-1682", "FreeSurfer", true,
        "a surface atlas (.gcs) that ends early: FreeSurfer reads on from memory: it crashes, never ends or labels the surface with nothing; larmorx ends with an error that says where the file stops by default, noted; reproduce: the crash's status, 139";
    FS_1683 = "FS-1683", "FreeSurfer", true,
        "a surface atlas (.gcs) whose sizes do not fit (no input or more than 10, an input's name of more than 1,024 bytes, means or covariances of another size): FreeSurfer writes outside its tables; larmorx ends with an error by default (rule B), noted; reproduce: the crash's status, 139";
    FS_1684 = "FS-1684", "FreeSurfer", true,
        "a surface atlas (.gcs): the test for a covariance without an inverse reads another class's matrix, the last one with enough training examples, and an atlas without such a class ends the program with an error; larmorx tests each class's own by default, noted; reproduce: FreeSurfer's test";
    FS_1685 = "FS-1685", "FreeSurfer", true,
        "mris_ca_label's small islands: each vertex of an island takes the most likely of its neighbours' labels, but FreeSurfer compares the likelihoods' logarithms cut to whole numbers, so of two labels within one unit the first neighbour's wins; larmorx compares the numbers themselves by default (rule A), noted when a vertex's label differs; reproduce: FreeSurfer's labels";
    FS_1686 = "FS-1686", "FreeSurfer", true,
        "a surface atlas (.gcs) with a colour table that cannot be read, or without one where a name is looked up in it: FreeSurfer crashes (mris_ca_label -l), or prints an error for every vertex and leaves the midline as it was (-aseg); larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's ends";
    FS_1687 = "FS-1687", "FreeSurfer", true,
        "a surface atlas (.gcs) that asks for averages of its second or third input: FreeSurfer says it does not do that and labels the surface with that input at 0, with status 0; larmorx ends with the message and status 1 by default (rule B), noted; reproduce: FreeSurfer's labels";
    FS_1688 = "FS-1688", "FreeSurfer", true,
        "mris_ca_label with a spherical surface a vertex of which is far from the atlas's sphere: FreeSurfer reads before its tables and crashes; larmorx ends with an error that names the vertex by default (rule B), noted; reproduce: the crash's status, 139";
    FS_1689 = "FS-1689", "FreeSurfer", true,
        "mris_ca_label with an option as its last argument, its value missing: FreeSurfer reads past its arguments and crashes, or takes '(null)' for the value and prints the help; larmorx names the option and ends with status 1 by default, noted; reproduce: FreeSurfer's ends";
    FS_1690 = "FS-1690", "FreeSurfer", true,
        "mris_ca_label with a name of 1,024 bytes or more (the subjects' folder, the surface built from it, a snapshot's): FreeSurfer is stopped (buffer overflow detected, status 134), or cuts the surface's name and does not find it; larmorx uses the whole name by default, noted; reproduce: FreeSurfer's ends";
    FS_1691 = "FS-1691", "FreeSurfer", true,
        "mris_ca_label -V with a vertex the surface does not have: FreeSurfer reads outside the vertices; larmorx ends with an error by default (rule B), noted; reproduce: the crash's status, 139";
    FS_1692 = "FS-1692", "FreeSurfer", true,
        "mris_ca_label -R with an annotation that cannot be read: FreeSurfer goes on as if every vertex had none and writes an annotation with status 0; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's annotation";
    FS_1693 = "FS-1693", "FreeSurfer", true,
        "mris_ca_label -P (the labels' probabilities) with -R (an annotation that is read): none is computed, and FreeSurfer crashes after it wrote the annotation; larmorx refuses the two together by default (rule B), noted; reproduce: the annotation, then the crash's status, 139";
    FS_1694 = "FS-1694", "FreeSurfer", true,
        "mris_ca_label -P with a volume that cannot be written: FreeSurfer ends with status 0; larmorx ends with an error by default, noted; reproduce: status 0";
    FS_1695 = "FS-1695", "FreeSurfer", true,
        "mris_ca_label -ml-annot with an order that is not a number: FreeSurfer goes on with what its memory held; larmorx ends with an error by default (rule B), noted; reproduce: order 0";
    FS_1696 = "FS-1696", "FreeSurfer", true,
        "mris_ca_label with a spherical surface that is not there: FreeSurfer looks for it as GIFTI, takes that failure for a success, with every vertex at the origin, and crashes; larmorx ends with FreeSurfer's own message for a surface it cannot read by default, noted; reproduce: the crash's status, 139";
    FS_1697 = "FS-1697", "FreeSurfer", true,
        "mris_ca_label -V with a vertex one of whose labels has no likelihood in the atlas: FreeSurfer reads the means of a class that is not there and crashes; larmorx prints 'none' for them by default, noted; reproduce: the crash's status, 139";
    FS_1698 = "FS-1698", "FreeSurfer", true,
        "mris_volmask --rh-only: FreeSurfer makes no mask for the right hemisphere and crashes when it writes the result; larmorx makes and writes it by default, noted; reproduce: the crash's status, 139";
    FS_1699 = "FS-1699", "FreeSurfer", true,
        "mris_volmask with --lh-only and --rh-only: FreeSurfer goes on with the right hemisphere only, or with --edit_aseg writes the segmentation unchanged; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's choice";
    FS_1900 = "FS-1900", "FreeSurfer", true,
        "mris_volmask --label_background with a label above 0: FreeSurfer writes the mask, then takes the background at the first voxel for an error (status 1); larmorx ends with status 0 by default when the first voxel holds the background's label, noted; reproduce: the error";
    FS_1901 = "FS-1901", "FreeSurfer", true,
        "mris_volmask: an output that cannot be written: FreeSurfer goes on and ends with status 0; larmorx ends with an error by default, noted; reproduce: status 0";
    FS_1902 = "FS-1902", "FreeSurfer", true,
        "mris_volmask: a label that is not a whole number from 0 to 255: FreeSurfer writes the number modulo 256 (0 for a text); larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's label";
    FS_1903 = "FS-1903", "FreeSurfer", true,
        "mris_volmask --cap_distance with a number not above 0, or none: FreeSurfer writes a mask without the surfaces; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's mask";
    FS_1904 = "FS-1904", "FreeSurfer", true,
        "mris_volmask: an option without its value: FreeSurfer crashes (a number) or prints a library's message about a string made from nothing (a text); larmorx says which option needs a value by default, noted; reproduce: the crash's status, 139, or the message";
    FS_1905 = "FS-1905", "FreeSurfer", true,
        "mris_volmask: a surface or a volume that cannot be read: FreeSurfer's own message about it is lost and 'std::exception' printed; larmorx prints the message by default, noted; reproduce: 'std::exception'";
    FS_1906 = "FS-1906", "FreeSurfer", true,
        "mris_volmask: an output whose name has 256 bytes or more: FreeSurfer's buffer ends the run (status 134); larmorx writes the file by default, noted; reproduce: the abort's status";
    FS_1907 = "FS-1907", "FreeSurfer", true,
        "mris_volmask without a subject: FreeSurfer goes on and looks for files without a name; larmorx says that no subject is given by default, noted; reproduce: FreeSurfer's messages";
    FS_1908 = "FS-1908", "FreeSurfer", true,
        "mris_volmask: a voxel for which the surface's first face gives no crossing (a face almost without area): FreeSurfer leaves it at distance 0, outside; larmorx aims at the next face by default, noted; reproduce: distance 0";
    FS_1909 = "FS-1909", "FreeSurfer", false,
        "mris_volmask: whether the diagnostic output of --verbose is printed when the option is not given depends on what FreeSurfer's memory held; larmorx prints none in both modes";
    FS_1910 = "FS-1910", "FreeSurfer", true,
        "mris_volmask: the message about faces without area names one of the face's vertices twice; larmorx names the three by default, noted; reproduce: FreeSurfer's message";
    FS_1911 = "FS-1911", "FreeSurfer", true,
        "mri_surf2surf --reg with an LTA that cannot be read: FreeSurfer stops reading its options there and goes on without the registration; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's way on";
    FS_1912 = "FS-1912", "FreeSurfer", true,
        "mri_surf2surf --sval with a volume that cannot be read: FreeSurfer crashes before its own message; larmorx ends with that message by default, noted; reproduce: the crash's status, 139";
    FS_1913 = "FS-1913", "FreeSurfer", true,
        "mri_surf2surf --srchemi without --trghemi: FreeSurfer crashes; larmorx says that the target's hemisphere is missing by default, noted; reproduce: the crash's status, 139";
    FS_1915 = "FS-1915", "FreeSurfer", true,
        "mri_surf2surf --proj-surf without the output's name: FreeSurfer crashes when it writes the surface; larmorx says that the option needs 4 arguments by default, noted; reproduce: the crash's status, 139";
    FS_1916 = "FS-1916", "FreeSurfer", true,
        "mri_surf2surf with a source .w file that cannot be read: FreeSurfer goes on with zeros; larmorx ends with an error by default (rule B), noted; reproduce: the zeros";
    FS_1917 = "FS-1917", "FreeSurfer", true,
        "mri_surf2surf: an output (a .w or curvature file, a surface, an annotation, a patch, the RMS) that cannot be written: FreeSurfer ends with status 0, or crashes (the RMS); larmorx ends with an error by default, noted; reproduce: FreeSurfer's status";
    FS_1918 = "FS-1918", "FreeSurfer", true,
        "mri_surf2surf with the source subject ico and no order given: without a values file FreeSurfer crashes, and with an empty or cut .w file it reads outside its table; larmorx ends with an error by default, noted; reproduce: the crash's status for the first, for an empty file the memory filled with 0, for a cut one an error";
    FS_1919 = "FS-1919", "FreeSurfer", true,
        "mri_surf2surf --rms-mask with a mask without vertices: FreeSurfer writes a value that is not a number; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's value";
    FS_1920 = "FS-1920", "FreeSurfer", true,
        "mri_surf2surf with a label that names vertices the surface does not have, or --frame with a frame the values do not have: FreeSurfer says so and goes on without the mask, or writes other values; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's result";
    FS_1921 = "FS-1921", "FreeSurfer", true,
        "mri_surf2surf --prune with smoothing of the output on another surface: FreeSurfer prunes the output's mask with the source's values (another surface's vertices), or does not smooth when the counts differ; larmorx takes the output's values by default (rule A), noted; reproduce: FreeSurfer's result";
    FS_1922 = "FS-1922", "FreeSurfer", true,
        "mri_surf2surf --prune_thr: FreeSurfer prints the threshold and prunes the values of 0 only; larmorx uses it by default (rule A), noted; reproduce: the values of 0";
    FS_1923 = "FS-1923", "FreeSurfer", true,
        "mri_surf2surf --conv with a number of averages instead of a width: FreeSurfer's Gaussian has no width and its values are not numbers; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's values";
    FS_1924 = "FS-1924", "FreeSurfer", true,
        "mri_surf2surf --rms without a registration of a surface's positions and without --tval: FreeSurfer computes no RMS and ends with a message about a file type; larmorx says what is missing by default, noted; reproduce: FreeSurfer's messages";
    FS_1925 = "FS-1925", "FreeSurfer", true,
        "mri_segreg --seed with --rot-rand, --trans-rand or --noise: FreeSurfer has taken its random numbers' seed from the clock before it reads --seed, which changes only what it prints; larmorx uses it by default (rule A), noted; reproduce: the clock's seed";
    FS_1926 = "FS-1926", "FreeSurfer", true,
        "mri_segreg --penalty-abs, --ignore-neg and --init-surf-cost-only take no value, but FreeSurfer leaves out the word after them (bbregister's --mask or --no-cortex-label, for instance); larmorx reads it by default when it is an option (rule A), noted; reproduce: FreeSurfer's reading";
    FS_1927 = "FS-1927", "FreeSurfer", true,
        "mri_segreg --version or --all-info among other options: FreeSurfer prints the version and then reads the last word of the command line once more; larmorx goes on with the words given by default (rule A), noted; reproduce: FreeSurfer's reading";
    FS_1928 = "FS-1928", "FreeSurfer", true,
        "mri_segreg --sd: FreeSurfer looks for the cortex labels in the environment's SUBJECTS_DIR, not in the folder given (it warns and goes on without them, or takes another subject's); larmorx takes the folder given by default (rule A), noted; reproduce: FreeSurfer's folder";
    FS_1929 = "FS-1929", "FreeSurfer", true,
        "mri_segreg crashes when a text file it writes (the summary, --mincost, --param, --rms, --initcost, --relcost, --cost-eval, --preopt-file, --cf) cannot be opened; larmorx ends with an error, noted (reproduce: the crash's exit status, 139)";
    FS_1930 = "FS-1930", "FreeSurfer", true,
        "mri_segreg ends with status 0 when its registration or a volume could not be written; larmorx ends with an error by default (rule B), noted; reproduce: status 0";
    FS_1931 = "FS-1931", "FreeSurfer", true,
        "mri_segreg --interp with --brute or --brute_trans: after the search FreeSurfer goes on with the trilinear interpolation whatever was asked (bbregister's --nearest among them); larmorx keeps the one asked by default (rule A), noted; reproduce: the trilinear one";
    FS_1932 = "FS-1932", "FreeSurfer", true,
        "mri_segreg --lh-only: FreeSurfer reports 0 for the standard deviation of the surfaces' displacement; larmorx computes it by default (rule A), noted; reproduce: 0";
    FS_1933 = "FS-1933", "FreeSurfer", true,
        "mri_segreg --surf-cost-diff: without --surf-cost FreeSurfer writes 0 at every vertex, without --init-surf-cost it crashes; larmorx writes the difference in the first case and ends with an error in the second by default, noted; reproduce: FreeSurfer's zeros, the crash's exit status";
    FS_1934 = "FS-1934", "FreeSurfer", true,
        "mri_segreg --surf-cost with --init-surf-cost and a subsampling (--nsub): FreeSurfer leaves the initial cost at the vertices it does not evaluate among the final ones; larmorx writes 0 there by default (rule A), noted; reproduce: FreeSurfer's values";
    FS_1935 = "FS-1935", "FreeSurfer", true,
        "mri_segreg --mask: FreeSurfer looks for the right hemisphere's regions in the left annotation's colour table and crashes when the left hemisphere has none (--rh-only, --lh-mask); larmorx takes the right annotation's own by default (rule A), noted; reproduce: the left's, the crash's exit status";
    FS_1936 = "FS-1936", "FreeSurfer", true,
        "mri_segreg with a mask or a contrast volume of fewer values than the surface has vertices: FreeSurfer reads past its end; larmorx ends with an error by default, noted (reproduce: 0 for the values missing)";
    FS_1937 = "FS-1937", "FreeSurfer", true,
        "mri_segreg --targ-con with a volume that cannot be read: FreeSurfer goes on without it for that hemisphere; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's result";
    FS_1938 = "FS-1938", "FreeSurfer", true,
        "mri_segreg --dof other than 3, 6, 9 and 12: FreeSurfer gives the parameters left of a group of three (three rotations, three scales, three shears) what its memory held; larmorx keeps their starting values, noted; below 0 or above 12 it ends with an error by default";
    FS_1939 = "FS-1939", "FreeSurfer", true,
        "mri_segreg --frame with a frame the volume does not have: FreeSurfer crashes; larmorx ends with an error, noted (reproduce: the crash's exit status, 139)";
    FS_2050 = "FS-2050", "FreeSurfer", true,
        "mri_segreg never ends with --nsub 0, a search with a step of 0 or --brute_trans without --brute (it turns by 0 degrees in steps of 0), and crashes with a negative --nsub; larmorx ends with an error, and searches the translations alone for --brute_trans, by default, noted";
    FS_2051 = "FS-2051", "FreeSurfer", true,
        "mri_segreg when no vertex of the surfaces has a value in the volume (zeros, surfaces outside it): FreeSurfer writes the registration it began with and ends with status 0; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's result";
    FS_2052 = "FS-2052", "FreeSurfer", true,
        "mri_segreg --preopt-dim with a parameter the registration does not have: FreeSurfer searches nothing, or writes outside its table; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's search";
    FS_2053 = "FS-2053", "FreeSurfer", true,
        "mri_segreg --label or --surf as the last word, without its value: FreeSurfer crashes, or looks for the surface (null); larmorx says what is missing by default, noted; reproduce: FreeSurfer's end";
    FS_2054 = "FS-2054", "FreeSurfer", true,
        "bbregister --no-include-zero-voxels includes them (the same setting as --include-zero-voxels); larmorx leaves them out by default (rule A), noted; reproduce: FreeSurfer's setting";
    FS_2055 = "FS-2055", "FreeSurfer", true,
        "bbregister --cost-fail with --init-best: FreeSurfer says 'MinCostFile: Undefined variable.' and never fails, whatever the cost; larmorx compares the cost of the registration kept by default (rule A), noted; reproduce: FreeSurfer's messages, status 0";
    FS_2056 = "FS-2056", "FreeSurfer", true,
        "bbregister --cost-fail with a threshold bc does not read (1e-3, +1): FreeSurfer prints bc's syntax error and never fails, whatever the cost; larmorx reads the number by default (rule A), noted; reproduce: FreeSurfer's end";
    FS_2057 = "FS-2057", "FreeSurfer", true,
        "mris_expand -thickness (or -tmap) reads FreeSurfer's icosahedron of 163,842 vertices, which it never uses, and stops when it is not there; larmorx does not ask for it by default (reproduce: FreeSurfer's messages and status 1)";
    FS_2058 = "FS-2058", "FreeSurfer", true,
        "mris_expand -thickness (or -tmap) of a surface without volume information crashes: it sorts the sphere's faces into voxels of 0 mm and finds none; larmorx takes voxels of 1 mm by default (reproduce: status 139), noted";
    FS_2059 = "FS-2059", "FreeSurfer", true,
        "mris_expand -label with -thickness (or -tmap) expands the whole surface: the marks of the vertices outside the label are taken back before the expansion; larmorx leaves them where they are by default (reproduce: FreeSurfer's surface), noted";
    FS_2060 = "FS-2060", "FreeSurfer", true,
        "mris_expand -navgs 0 0 makes the spring's weight and the count of its rounds from a logarithm and a quotient of 0: a distance in mm is then not expanded at all, a share of the thickness gives coordinates that are not numbers; larmorx makes its one round without averages by default (reproduce: FreeSurfer's), noted";
    FS_2061 = "FS-2061", "FreeSurfer", false,
        "mris_expand takes -R, -surf_repulse, -nltspring and -pangle, and prints their weights, but none of them changes the expansion; kept in both modes, noted";
    FS_2062 = "FS-2062", "FreeSurfer", true,
        "an option of mris_expand given fewer values than it reads crashes it (a NULL argument); larmorx says what is missing by default, status 1 (reproduce: status 139), noted";
    FS_2063 = "FS-2063", "FreeSurfer", true,
        "mris_expand -N with 0 or fewer surfaces expands nothing, writes no surface and ends with status 0; larmorx says so and ends with status 1 by default (reproduce: status 0), noted";
    FS_2064 = "FS-2064", "FreeSurfer", true,
        "mris_expand ends with status 0 when its surface cannot be written; larmorx ends with status 1 by default (reproduce: status 0), noted";
    FS_2065 = "FS-2065", "FreeSurfer", true,
        "mris_expand -intensity with a volume it cannot read prints its message from one argument too few (memory); larmorx names the program and the volume, in both modes, noted";
    FS_2066 = "FS-2066", "FreeSurfer", true,
        "mris_expand -thickness with a sphere that has no face within a metre of a vertex (every face left out by -label) reads memory before its list of faces and crashes; larmorx stops with a message by default, status 1 (reproduce: status 139), noted";
    FS_2067 = "FS-2067", "FreeSurfer", false,
        "mris_expand -thickness replaces the pial position of each vertex in turn while the later ones still read their neighbours': a few vertices' targets are made from positions already replaced; kept in both modes (on a whole head 125 of 123,004 vertices, 0.00001 mm on average), noted";
    FS_2068 = "FS-2068", "FreeSurfer", true,
        "mris_expand -n (several surfaces) with -a and a distance in mm starts from positions it never read, all 0: the surface is lost and the program does not end; larmorx smooths the surface given by default, noted";
    FS_2070 = "FS-2070", "FreeSurfer", true,
        "mri_fill -atlas goes on with memory it never read when its 3D morph file ends before its last node, and crashes when the morph has no nodes; larmorx says so and ends as for a morph it cannot read, status 255 (reproduce: FreeSurfer's messages, the missing numbers the last one with its bytes reversed in turn, or the crash), noted";
    FS_2071 = "FS-2071", "FreeSurfer", true,
        "mri_fill -atlas with a T1 or an atlas volume of another extent than the white matter, or not of bytes, reads its bytes as if it were one, or crashes; larmorx ends with a message and status 1 by default (reproduce: FreeSurfer's result, or status 139), noted";
    FS_2072 = "FS-2072", "FreeSurfer", true,
        "mri_fill -atlas aborts (checked buffers) when a folder, the subject and the atlas's name make a file name of 1,024 bytes or more; larmorx takes the whole name by default (reproduce: the abort, or the name cut short), noted";
    FS_2073 = "FS-2073", "FreeSurfer", true,
        "mri_fill -atlas with -lhonly or -rhonly crashes: the side left out has no seed, and its seed is marked outside the volume; larmorx leaves that side out by default (reproduce: status 139), noted";
    FS_2074 = "FS-2074", "FreeSurfer", true,
        "mri_fwhm --synth draws the same noise whatever --seed says: the seed is printed and never used; larmorx draws from the seed given by default (reproduce: FreeSurfer's one sequence, which larmorx also takes without --seed), noted";
    FS_2075 = "FS-2075", "FreeSurfer", true,
        "mri_fwhm --mb-rad and --mb-tan blur nothing unless --smooth-only is given: the blur's centre and step are set only there; larmorx blurs by default (reproduce: FreeSurfer's, the volume as it was, or with its voxels moved within a slice where they are not square; --mb-tan loses the first column of the first row), noted";
    FS_2076 = "FS-2076", "FreeSurfer", true,
        "a median filter of an even width (mri_fwhm --median) takes a window one voxel wider and writes past its list of values; larmorx asks for an odd width by default (reproduce: the median of the values its list holds), noted";
    FS_2077 = "FS-2077", "FreeSurfer", true,
        "mri_fwhm --smooth-only without --o smooths and then crashes; larmorx says that --o is missing by default, status 1 (reproduce: status 139), noted";
    FS_2078 = "FS-2078", "FreeSurfer", true,
        "mri_fwhm ends with status 0 when a volume it was asked for could not be written, and crashes when the file of --fwhmdat or --fwhmvolmn does not open; larmorx ends with status 1 by default (reproduce: FreeSurfer's end), noted";
    FS_2079 = "FS-2079", "FreeSurfer", false,
        "mri_fwhm --inorm does nothing unless --smooth-only is given with a smoothing, and --smooth-only without a smoothing measures the smoothness as if it were not given; kept in both modes, noted";
    FS_2230 = "FS-2230", "FreeSurfer", true,
        "mri_fwhm --soap with a volume it cannot read goes on without it and crashes; larmorx ends after the reader's message by default, status 1 (reproduce: status 139), noted";
    FS_2231 = "FS-2231", "FreeSurfer", true,
        "mri_fwhm --median of a series that is not of floats takes, for the last slices of a frame, the first slices of the next frame into its window (after the last frame, memory outside the volume); larmorx repeats the frame's last slice, as for every other face, by default (reproduce: FreeSurfer's window; after the last frame the last slice), noted";
    FS_2232 = "FS-2232", "FreeSurfer", true,
        "mri_fwhm --ar2 of a volume of one frame has no variance, goes on without it and crashes; larmorx ends after the message by default, status 1 (reproduce: status 139), noted";
    FS_2233 = "FS-2233", "FreeSurfer", true,
        "mri_nu_correct.mni --mask with N4 (--ants-n4, recon-all's way) always ends with status 1: its script names the mask in a way AntsN4BiasFieldCorrectionFs does not know; larmorx gives it the mask by default (reproduce: FreeSurfer's end), noted";
    FS_2234 = "FS-2234", "FreeSurfer", true,
        "fslregister warns of a possible left-right reversal by the subject's name, not by the registration: a name with a dash and a number (sub-01) always gives the warning, one with a capital letter an error message of bc's; larmorx looks at the registration and at how the volume is stored by default (reproduce: at the name), noted";
    FS_2235 = "FS-2235", "FreeSurfer", true,
        "fslregister --bbr-no-mask has no effect, and the script goes on as if it had worked when the refinement of --bbr fails; larmorx gives the option on and ends with an error by default, noted";
    FS_2236 = "FS-2236", "FreeSurfer", true,
        "fslregister --betmov without the user's own FSL goes on with the whole head as if its brain had been extracted (FreeSurfer's bet.fsl starts FSL's programs, does nothing without them and reports success), and --betref asks for a program FreeSurfer does not ship; larmorx takes the BET it finds, its own included, by default, and ends with an error without any, noted";
    FS_1737 = "FS-1737", "FreeSurfer", true,
        "talairach_avi given a volume of 32-bit integers or of unsigned 16-bit integers ends with ERROR: mpr2mni305 failed and exit status 1 (its Analyze reader: unrecognized data type), although the volume is a head like any other; corrected: the volume is registered";
    FS_1738 = "FS-1738", "FreeSurfer", true,
        "talairach_avi --xfm with a transform in the current folder deletes its voxel map (talsrcimg_to_<atlas>_t4_vox2vox.txt) with its intermediate files instead of leaving it beside the transform as for any other folder; corrected: the voxel map is left";
    FS_1739 = "FS-1739", "FreeSurfer", true,
        "talairach_avi reads its --i, --xfm and --log values again as shell words: a name with a blank ends the run with set: Variable name must contain alphanumeric characters. and exit status 0, nothing registered and no file made; a pattern is matched against the files; corrected: the names as given";
    FS_1740 = "FS-1740", "FreeSurfer", true,
        "mri_edit_wm_with_aseg's search for paths from the hippocampus, amygdala and inferior lateral ventricle to cortex never ends on some segmentations of the left hemisphere that are not of bytes: its marks are written as bytes and read as values (FS-1234), so a sweep marks the same voxels again and again; larmorx ends that search without a path, in both modes";
    FS_1741 = "FS-1741", "FreeSurfer", true,
        "mri_segstats --reg and --regheader put the input into a volume of the segmentation's type: with a segmentation of whole numbers (every aseg) its values are rounded, with one of bytes also cut at 0 and 255, before their statistics";
    FS_1742 = "FS-1742", "FreeSurfer", true,
        "mri_concat --paired-* crashes where an earlier step (--combine, --mtx, --gmean, --asl, --rms) left an odd number of frames; larmorx ends with the program's own message for one, status 1";
    FS_1743 = "FS-1743", "FreeSurfer", true,
        "mri_convert --like of a volume of several frames makes a volume of one frame on the other's grid and writes the later frames past its end (a crash); larmorx gives every frame";
    FS_1744 = "FS-1744", "FreeSurfer", true,
        "mri_convert --downsample with a factor that does not divide the volume's extent reads voxels past the volume's end (a crash, or nothing seen: the values are not used); larmorx does not read them";
    FS_1745 = "FS-1745", "FreeSurfer", true,
        "mri_convert --like without a transform puts the input where its file says it lies: what the command line says of the input's voxel sizes, directions and centre (-iis, -iid, -io, -ic, -dic, --left-right-reverse, ...) is not seen; larmorx uses it";
    FS_1746 = "FS-1746", "FreeSurfer", true,
        "mri_normalize -surface with -r writes its control points and its bias field over the two volumes that -r names to be read; larmorx leaves them as they are";
    FS_1747 = "FS-1747", "FreeSurfer", true,
        "mri_vol2vol --crop, or --soap, with --disp and no --o writes to no name and crashes (status 139) after its work; corrected: ERROR: No output volume supplied., status 1, before it";
    FS_1748 = "FS-1748", "FreeSurfer", true,
        "mri_binarize --surf <name>.stl with --surf-smooth writes beside the smoothed triangles the normals that they had before the smoothing; larmorx writes the normals of the triangles written";
    FS_1840 = "FS-1840", "FreeSurfer", true,
        "mri_robust_template --inittp 0 without --ixforms puts its first template where the first input's voxel-to-scanner matrix leads the mean of the inputs' centroids, which are places in the scanner already: the template and its transforms lie some 200 mm away from the heads; larmorx puts it at the mean of the centroids";
    FS_1841 = "FS-1841", "FreeSurfer", true,
        "mri_robust_template --average 3 (one robust regression of all voxels): without --sat, or with --satit, its saturation is -1 and the template is 0 at every voxel, after VNL's line that the matrix is rank-deficient; with a --sat one voxel brighter than it in every image is enough to spoil the solution; larmorx computes the robust mean that the option names, for images of any size";
    FS_1842 = "FS-1842", "FreeSurfer", true,
        "mri_robust_register --satit with a --wlimit below 0 looks for a saturation that leaves out less than nothing of the images, doubling it without end; an error in both modes";
    FS_1843 = "FS-1843", "FreeSurfer", true,
        "mri_robust_register --whitebgmov and --whitebgdst have no effect: the images go on in black outside their field of view all the same, in the registration and in every resampled output; by default they go on in white";
    FS_1844 = "FS-1844", "FreeSurfer", true,
        "mri_robust_template --masks takes a mask on another grid than its image by its voxels' numbers in the file (and, past the mask's end, whatever the memory holds) instead of laying it where its voxels are";
    FS_1845 = "FS-1845", "FreeSurfer", true,
        "mri_robust_template --leastsquares says that it uses least squares and registers robustly all the same; by default the registrations are least squares";
    FS_1846 = "FS-1846", "FreeSurfer", true,
        "mri_robust_register and mri_robust_template --iscaleonly on images whose grids differ compare them voxel by voxel, not where they lie, and lose the transform between them; by default they are compared where they lie, and the transform stays";
    FS_1847 = "FS-1847", "FreeSurfer", true,
        "mri_robust_register --cost NCC and --cost LNCC with --nosym on two images of different extents take the moving image on a grid of its own size and read it by the reference's voxel places: voxels of other rows, and memory past its end; by default both images are taken at the same places";
    FS_1848 = "FS-1848", "FreeSurfer", true,
        "mri_robust_register and mri_robust_template with an intensity scale on images of 32-bit integers do not scale them (MRIvalScale: unsupported type 1): the factor that is found is wrong, and with --iscaleonly the images compared are zeros; by default they are scaled";
    FS_1849 = "FS-1849", "FreeSurfer", true,
        "mri_segstats --annot with a --segbase below 0 writes a colour table with negative numbers and cannot read it: a crash (status 139) while an entry's number stays above 0, else a message about a badly formed file; an error by default";
    FS_1850 = "FS-1850", "FreeSurfer", true,
        "mri_fill -topofix with intensities of another extent than the fill's reads them at the fill's voxels: other voxels' values, memory that is not the volume's, or a crash; an error in both modes";
    FS_1851 = "FS-1851", "FreeSurfer", true,
        "mri_watershed on a volume that it has to conform first: the surfaces are fitted and written in coordinates in which the conformed volume's centre lies at the scanner's origin, so the files of -surf, -brainsurf, -shk_br_surf lie off by the volume's centre (their voxels are the right ones, the brain differs by last bits); larmorx writes them in the volume's own scanner space by default (rule A), noted; reproduce: FreeSurfer's coordinates";
    FS_1852 = "FS-1852", "FreeSurfer", true,
        "mri_segstats --annot writes the regions' colours into a new file tmp.XXXXXX.ctab of the temporary folder and leaves it there, one for every call (recon-all's pctsurfcon makes two); larmorx removes it at its end by default (rule A), not noted, as no result changes; reproduce: it stays";
    FS_1853 = "FS-1853", "FreeSurfer", true,
        "mri_watershed -brain_atlas on a volume that it has to conform first: the matrix from the conformed volume to the input and the transform from the input to the atlas are multiplied the wrong way round, so the atlas lies elsewhere than the transform says (a head turned by its scanner, or stored in other axes, gets another brain, without a word); larmorx takes a conformed voxel to the input's, then to the atlas's by default (rule A), noted; reproduce: FreeSurfer's product";
    FS_1648 = "FS-1648", "FreeSurfer", true,
        "mris_label2annot takes a label's vertex number equal to the surface's number of vertices (one past the last) for a vertex and writes outside its memory (an abort, or what it holds of the first vertex changed, as its memory falls); larmorx ends with the program's own message for a vertex out of range and status 1 by default (reproduce: the point left out)";
    FS_1649 = "FS-1649", "FreeSurfer", true,
        "mris_label2annot with more than 1,000 label files writes over its own settings (the 1,001st label is read as the subjects folder, the next two as the hemisphere and the subject) and fails; larmorx reads every label by default (reproduce: FreeSurfer's failure)";
    FS_1721 = "FS-1721", "FreeSurfer", true,
        "HISTOrobustGaussianFit of a histogram with bins of size 1 whose peak lies nearer to an end than the fit's window reaches takes in bins that are not there: the width found depends on what the memory beside the histogram holds (0.1 to 1.4 in two runs of one call, or a crash); larmorx's window ends with the histogram by default (reproduce: the bins that are not there counted as empty, which is what the memory mostly holds)";
    FS_1751 = "FS-1751", "FreeSurfer", true,
        "mris_sphere whose output surface cannot be written (a folder that is not there) prints the writer's messages, then its usual last lines (mris_sphere done), and ends with status 0: a script goes on without the file; larmorx prints the same lines and ends with status 1 by default (reproduce: status 0)";
    FS_1752 = "FS-1752", "FreeSurfer", true,
        "mris_register whose curvature file cannot be read (?h.sulc missing) says so, writes no surface and ends with status 0: a script goes on without the registration; larmorx prints the same message and ends with status 1 by default (reproduce: status 0)";
    FS_2320 = "FS-2320", "FreeSurfer", true,
        "mri_ca_register names the volume of -mask, or (null) without one, where the volume of -T2MASK or -AMASK cannot be read";
    FS_2321 = "FS-2321", "FreeSurfer", true,
        "mri_ca_register -cross-sequence-new with -L or -X asks the earlier morph where each voxel lies in the atlas before its inverse was made: an error a voxel (100 million lines on a head), and every scale stays 1";
    FS_2322 = "FS-2322", "FreeSurfer", true,
        "mri_ca_register -TWM with points but without -T (with -L or -X too, so in recon-all's longitudinal call) crashes where it looks for the points in the atlas";
    FS_2323 = "FS-2323", "FreeSurfer", true,
        "mri_ca_register -TL registers the atlas of the temporal lobe first and throws the result away: the whole brain's registration starts from the affine transform as without it";
    FS_2324 = "FS-2324", "FreeSurfer", true,
        "mri_ca_register -NOBRIGHT crashes once the atlas is read, whatever the image";
    FS_2325 = "FS-2325", "FreeSurfer", true,
        "mri_ca_register -INSERT with an atlas of several images gives the structure a covariance of 25 in every place, which has no inverse: the registration ends with 'singular covariance matrix!'";
    FS_2326 = "FS-2326", "FreeSurfer", true,
        "mri_ca_register with an output name that is no morph's (no .m3z, .m3d, .mgz, .mgh, .nii or .nii.gz at its end) runs the whole registration, writes nothing and ends with status 0";
    FS_2327 = "FS-2327", "FreeSurfer", true,
        "mri_ca_register -LIKELIHOOD takes the slope at a node near a first face of the image from another place, and none near a last face (its window of blurred voxels is moved inside the image, or not made)";
    FS_2328 = "FS-2328", "FreeSurfer", true,
        "mri_ca_register with an atlas that holds the image's derivatives does not make them: it registers with the first image's values alone, or crashes with several images";
    FS_2460 = "FS-2460", "FreeSurfer", true,
        "mri_ca_register -align (without -no-re-init) draws the nodes to where their structures' affines put them, but loses those places after its first linear step: a tenth of one affine is all the new start makes; larmorx keeps them by default (reproduce: loses them)";
    FS_2464 = "FS-2464", "FreeSurfer", true,
        "vertexvol --th3 with an absolute name in --o asks for that name inside the subject's surf folder (<surf folder>/<absolute name>), which mris_convert cannot write: status 1; corrected: the volume is written where the name says, and looked for there";
    FS_2465 = "FS-2465", "FreeSurfer", true,
        "mri_ca_register with an earlier morph (-L, -X): the nodes on the grid's six faces have no volume but an original one, so every unfolding takes them for folded and draws the border inwards round after round; larmorx leaves them where they are by default (reproduce: draws them in), noted";
    FS_2335 = "FS-2335", "FreeSurfer", true,
        "mris_register -sreg with a file that cannot be read ends without a message of its own, writes no surface and ends with status 0; larmorx names the file and ends with status 1 by default (reproduce: status 0)";
    FS_2336 = "FS-2336", "FreeSurfer", true,
        "mris_register with a template that is neither a TIFF nor a volume says 'hips is not supported', goes on without a map and crashes (a segmentation fault); larmorx ends with an error that names the template by default (reproduce: status 139)";
    FS_2337 = "FS-2337", "FreeSurfer", true,
        "mris_register -addframe with a place the average brain's file does not hold (three frames a place) reads frames that are not there and crashes (a segmentation fault); larmorx ends with an error that names the place and status 1 by default (reproduce: FreeSurfer's end, status 139)";
    FS_2338 = "FS-2338", "FreeSurfer", true,
        "mris_register with two fields at one place of the average brain's file (-addframe 1 0 1 0 -overlay x 0: an overlay's places are counted from 0, whatever -addframe said) adds the two fields' numbers up in one map and compares both with it; larmorx keeps each field's own by default";
    FS_2197 = "FS-2197", "FreeSurfer", true,
        "mris_sphere and mris_register -adaptive judge a step by an energy that still has the areas of before the step, so a bad step is seldom undone and the step's length hardly changes; larmorx measures the moved surface first by default (reproduce: as FreeSurfer)";
    FS_2339 = "FS-2339", "FreeSurfer", true,
        "mris_register told to use no feature at all (-nosulc -nocurv, or -nsurfaces 1) crashes (a segmentation fault) when the sphere has folded faces: their removal compares with a map nobody made; larmorx takes the folds out without a map by default (reproduce: status 139)";
    FS_2340 = "FS-2340", "FreeSurfer", true,
        "mris_register -nonmax with a label (-keep-label) of which no two vertices are neighbours crashes (status 139): the mean distance between neighbours, by which it looks for a curvature's peaks, is then 0 divided by 0; larmorx goes on by default, as with any other label (rule A), noted; reproduce: a crash's status";
    FS_2341 = "FS-2341", "FreeSurfer", true,
        "mris_remesh moves each point along the plane its triangles' normals give; where these cancel out (their sum has no length) the point gets no place (NaN), its neighbours after it, and the program crashes on the surface it has made; larmorx leaves such a point where it is by default (reproduce: status 139)";
    FS_2342 = "FS-2342", "FreeSurfer", true,
        "mris_register with a template of fewer frames than the features it compares need (three a feature: eight are read of an atlas's nine; a volume of fewer slices, a TIFF's name with #n) reads memory past the map: a message about a delta that is not finite, an abort, or a sphere from whatever lay there; larmorx ends with an error that names the template, its frames and those needed, status 251, in both modes (rule B)";
    FS_1940 = "FS-1940", "FreeSurfer", true,
        "mris_label2annot aborts (checked buffers) for a file's name of 1,000 bytes or more, a hemisphere's name of 15 or more and a line of its report of 1,024 or more (a vertex of some 200 labels), skips a label file found through the colour table whose name is that long, and prints no working folder of 2,000 bytes or more; larmorx keeps the whole text by default (reproduce: the aborts)";
    FS_1941 = "FS-1941", "FreeSurfer", true,
        "mris_label2annot without --l, when every entry of the colour table has its label file (the first, unknown, too), crashes (signal 11): its table of the labels has no place for the last; larmorx makes room by default (reproduce: status 139)";
    FS_1942 = "FS-1942", "FreeSurfer", true,
        "mris_label2annot --dilate-into-unknown without its value, or with a name the colour table does not hold, goes on and dilates nothing (after 1,001 passes for the unknown name), status 0; larmorx ends with a message and status 255 or 1 by default (reproduce: FreeSurfer's run)";
    FS_1943 = "FS-1943", "FreeSurfer", true,
        "mris_label2annot --offset, whose number is used by nothing, turns the threshold of the labels' values on at 0: vertices of negative values lose their label, and --do-unknown-stat's step is skipped; larmorx leaves the threshold as --thresh sets it by default (reproduce: turned on)";
    FS_1944 = "FS-1944", "FreeSurfer", true,
        "mris_label2annot --dilate-into-unknown dilates nothing when the colour table's entry 0 (unknown) has a colour, as every parcellation table of FreeSurfer has, because it looks for vertices without any annotation; larmorx dilates into the vertices of that entry too by default (reproduce: nothing)";
    FS_1945 = "FS-1945", "FreeSurfer", true,
        "mris_label2annot ends with status 0 when its annotation, its count of labels (--nhits) or its colour table (--prn-ctab) cannot be written, after the writer's messages; larmorx finishes and ends with status 1 by default (reproduce: status 0)";
    FS_1946 = "FS-1946", "FreeSurfer", true,
        "mris_label2annot without --l writes a colour table with random entries, named cluster<n> and of colours drawn from the clock, for the entries of the table without a label file: another annotation file in every run; larmorx writes the table of the labels alone by default (reproduce: the random entries, fixed by FREESURFER_SEED as in FreeSurfer)";
    FS_1947 = "FS-1947", "FreeSurfer", true,
        "mri_surf2volseg without --src crashes (signal 11) when its input segmentation cannot be read, after the reader's message; larmorx ends with status 1 by default (reproduce: status 139)";
    FS_1948 = "FS-1948", "FreeSurfer", true,
        "mri_surf2volseg ends with status 0 when its output cannot be written, after the writer's messages; larmorx ends with status 1 by default (reproduce: status 0)";
    FS_1949 = "FS-1949", "FreeSurfer", true,
        "mri_surf2volseg with a ribbon or a --src volume smaller than the segmentation, or a white and a pial surface of different numbers of vertices, reads and writes outside its memory; larmorx refuses them with a message and status 1 by default (reproduce: what lies outside taken as 0 or left out)";
    FS_1950 = "FS-1950", "FreeSurfer", true,
        "mri_surf2volseg always prints 0 as its number of relabelled voxels (nrelabeled); larmorx prints the voxels whose label changed by default (reproduce: 0)";
    FS_1951 = "FS-1951", "FreeSurfer", true,
        "mri_surf2volseg --lh or --rh with --label-cortex or --label-wm makes the other hemisphere's cortex unknown (0) and its white matter unlabelled (5001, 5002); larmorx leaves the hemisphere not asked for as it is by default (reproduce: made unknown)";
    FS_1952 = "FS-1952", "FreeSurfer", true,
        "mri_surf2volseg's test of the side of the surface a voxel lies on divides by a length written wrongly (sqrt(dx^2 + dy^2 dz^2)): the side is right but for a voxel with the same x as its closest vertex and the same y or z, taken as on the right side always; larmorx uses the length by default (reproduce: as FreeSurfer)";
    FS_1953 = "FS-1953", "FreeSurfer", true,
        "mri_surf2volseg --label-wm followed by --no-hypo-as-wm makes the white matter hypointensities unknown (0) instead of leaving them; larmorx leaves them by default (reproduce: made unknown)";
    FS_1954 = "FS-1954", "FreeSurfer", true,
        "mri_surf2volseg --debug prints memory contents as the new angle of a voxel of the right hemisphere when no vertex has it on its right side, and as the hemisphere, surface and distance of a voxel that needs no search; larmorx prints nan and the last search's values (0 at first)";
    FS_1955 = "FS-1955", "FreeSurfer", true,
        "mri_cor2label --surf-path goes on by as many arguments as the option before it took: right only after an option of one value; after --stat its surface is an unknown option, after --m or --surf the next argument is lost, as the first option it is read for ever; larmorx goes on after its value by default (reproduce: as FreeSurfer; the endless case ends with status 1)";
    FS_1956 = "FS-1956", "FreeSurfer", true,
        "mri_cor2label --surf without its hemisphere at the end of the arguments looks for a surface without a name, and --surf-path without its value crashes (signal 11); larmorx ends with the option's message and status 255 by default (reproduce: FreeSurfer's end)";
    FS_1957 = "FS-1957", "FreeSurfer", true,
        "mri_cor2label --ring and --m without a surface are ignored, where --dilate, --erode and --remove-holes-islands are refused; larmorx refuses them too, status 1, by default (reproduce: ignored)";
    FS_1958 = "FS-1958", "FreeSurfer", true,
        "mri_cor2label crashes (signal 11) when its input cannot be read, after the reader's message; larmorx ends with status 1 by default (reproduce: status 139)";
    FS_1959 = "FS-1959", "FreeSurfer", true,
        "mri_cor2label --opt with a step that is not above 0 never ends, and with a map smaller than the input reads outside its memory; larmorx ends with a message and status 1 (the step in both modes; reproduce: 0 outside the map)";
    FS_1960 = "FS-1960", "FreeSurfer", true,
        "mri_cor2label ends with status 0 when its label or its binary overlay (--m) cannot be written, after the writer's messages; larmorx finishes and ends with status 1 by default (reproduce: status 0)";
    FS_1961 = "FS-1961", "FreeSurfer", true,
        "mri_cor2label with a surface's name of 2,000 bytes or more aborts (a checked buffer); larmorx keeps the whole name by default (reproduce: the abort)";
    FS_1962 = "FS-1962", "FreeSurfer", true,
        "mris_convert crashes (signal 11) for an option whose value is missing at the end of the arguments (--da_num, --upsample, --to-surf, --vol-geom, -s and the options that end the program: --volume, --volume2, --area, --angle, --label2mask, --max-edge-stat, --to-curv); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1963 = "FS-1963", "FreeSurfer", true,
        "mris_convert -c with an overlay that cannot be read writes zeros in its place and ends with status 0, after the reader's message; larmorx ends with a message and status 1 by default (reproduce: the zeros)";
    FS_1964 = "FS-1964", "FreeSurfer", true,
        "mris_convert ends with status 0 when its output cannot be written, after the writer's messages (a crash, signal 11, for the coordinates alone, -a); larmorx ends with status 1 by default (reproduce: FreeSurfer's end)";
    FS_1965 = "FS-1965", "FreeSurfer", true,
        "mris_convert --label crashes (signal 11) when the label cannot be read, and writes outside its memory for a vertex outside the surface; larmorx ends with a message and status 1 by default (reproduce: status 139; the vertex left out)";
    FS_1966 = "FS-1966", "FreeSurfer", true,
        "mris_convert --parcstats takes a line without a name and a number (an empty one too) with what the line before gave, or memory contents for the first; larmorx passes over it by default (reproduce: the line before)";
    FS_1967 = "FS-1967", "FreeSurfer", true,
        "mris_convert --splitgifti crashes (signal 11) for a GIFTI file without a surface that can be read; larmorx ends with the message of a surface that cannot be read and status 255 by default (reproduce: status 139)";
    FS_1968 = "FS-1968", "FreeSurfer", true,
        "mris_convert -p with a patch's name of 100 bytes or more writes outside a buffer, and with no two letters before the name's first dot reads memory before the name for the hemisphere; larmorx keeps the name and takes the letters there are (both modes)";
    FS_1969 = "FS-1969", "FreeSurfer", true,
        "mris_convert of a text into a paint file (.w) crashes (signal 11) for a text of fewer than two lines, and writes the vertex of the line before (memory contents for the first) for a line without one; larmorx ends with a message for the first by default (reproduce: status 139), the second noted in both modes (0 for the first)";
    FS_1970 = "FS-1970", "FreeSurfer", true,
        "mris_convert --angle of a surface whose volume geometry cannot be inverted reads a matrix that was not made and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139)";
    FS_1971 = "FS-1971", "FreeSurfer", true,
        "mris_convert --upsample gives the finer surface the name of a temporary file, another in every run, and no hemisphere: a GIFTI or text output names it so; larmorx keeps the input's name and hemisphere by default (reproduce: the temporary name)";
    FS_1972 = "FS-1972", "FreeSurfer", true,
        "mri_mergelabels says 'getpwdcmd: Command not found.' on standard error in every run without FreeSurfer's fsfast/bin on the PATH (it asks for a program of that folder, and does not use the answer); corrected: nothing said";
    FS_1973 = "FS-1973", "FreeSurfer", true,
        "mri_mergelabels joins the last line of a label file that ends without a new line and the first vertex of the next one in one line: one vertex wrong and one lost; corrected: each file's lines start on their own line";
    FS_1974 = "FS-1974", "FreeSurfer", true,
        "mri_mergelabels merges a file that is not a label (its second line no number of vertices, one line, a folder): the shell's calculator complains, the output's number of vertices is empty or wrong, the end is Done with status 0; corrected: an error that names the file, nothing written (status 1)";
    FS_1975 = "FS-1975", "FreeSurfer", true,
        "mri_mergelabels with an output that is one of its inputs empties the file before it reads it: that label's vertices are lost and still counted; corrected: every input is read first";
    FS_1976 = "FS-1976", "FreeSurfer", true,
        "vertexvol with a relative SUBJECTS_DIR runs mris_convert inside the subject's surf folder, where the relative name does not lead to the subject: it fails (status 1); corrected: the subjects folder's absolute name";
    FS_1977 = "FS-1977", "FreeSurfer", true,
        "vertexvol --no-th3 without --o adds the extension of FS_GII twice to its output (lh.volume.gii.gii); corrected: lh.volume.gii";
    FS_1978 = "FS-1978", "FreeSurfer", true,
        "mri_vol2surf --interp sinc on a volume of several frames gives every frame the first one's values; corrected: each frame sampled";
    FS_1979 = "FS-1979", "FreeSurfer", true,
        "mri_vol2surf --interp cubic without --use-new writes 0 at every vertex; corrected: cubic B-splines, as with --use-new";
    FS_1980 = "FS-1980", "FreeSurfer", true,
        "mri_vol2surf --frame 0 writes every frame (a later frame alone is kept as asked); corrected: the first frame alone";
    FS_1981 = "FS-1981", "FreeSurfer", true,
        "mri_vol2surf with --use-new or --vsm takes --projfrac's values for millimetres and --projdist's for parts of the thickness (which it then has not read: the surface itself is sampled); corrected: each as its name says, as without these options";
    FS_1982 = "FS-1982", "FreeSurfer", true,
        "mri_vol2surf --nvox and --srchit count the voxels of the last sampled point of the normals only when several are averaged; corrected: of every point (without these options the count printed stays FreeSurfer's, the last point's)";
    FS_1983 = "FS-1983", "FreeSurfer", true,
        "mri_vol2surf --trghits crashes (it reads a surface it does not have yet); corrected: the target's counts are written";
    FS_1984 = "FS-1984", "FreeSurfer", true,
        "mri_vol2surf --reshape3d without another target subject crashes; corrected: the subject's own vertices are reshaped when there are 163842";
    FS_1985 = "FS-1985", "FreeSurfer", true,
        "mri_vol2surf with a range along the normal whose step does not lead on (0 or below) never ends, one without a point (the first above the last) crashes; corrected: an error (status 1; the endless one in both modes)";
    FS_1986 = "FS-1986", "FreeSurfer", true,
        "mri_vol2surf --v, --ref and --v2slabel without all their values read a missing argument: a crash, or a volume named (null); corrected: an error that names the option";
    FS_1987 = "FS-1987", "FreeSurfer", true,
        "mri_vol2surf ends with a buffer overflow (status 134) when a file's name made from the subjects folder reaches 2000 bytes; corrected: the whole name is used";
    FS_1988 = "FS-1988", "FreeSurfer", true,
        "mri_vol2surf --closest-vertex with a transform of another volume than the surface's says ERROR and goes on with the point as it is: a wrong vertex, status 0; corrected: an error (status 1)";
    FS_1989 = "FS-1989", "FreeSurfer", true,
        "mri_vol2surf --norm-pointset with a vertex the surface does not have reads memory it does not own; an error in both modes, noted";
    FS_1990 = "FS-1990", "FreeSurfer", true,
        "mri_vol2surf --projopt notes the voxels it has taken in bytes: from the 255th vertex on a voxel counts once for each sampled point in it, which weighs the fit; corrected: once per vertex";
    FS_1991 = "FS-1991", "FreeSurfer", true,
        "mri_vol2surf --projopt cuts the volume's values to whole numbers before the fit; corrected: the values as they are";
    FS_1992 = "FS-1992", "FreeSurfer", true,
        "mri_vol2surf --projopt samples points outside the volume (the voxels it reads there are others, or memory it does not own: mostly a crash); corrected: they are left out";
    FS_1993 = "FS-1993", "FreeSurfer", true,
        "mri_vol2surf --mask with a label of another surface (a vertex number the surface does not have) stops marking there and sets the rest of the label's vertices to 0, status 0; corrected: an error (status 1)";
    FS_1994 = "FS-1994", "FreeSurfer", true,
        "mri_vol2surf --v2slabel, --profile and --norm-pointset never end with a step that does not lead on (0 or below); an error in both modes, noted";
    FS_1995 = "FS-1995", "FreeSurfer", true,
        "label-cortex ends with 'FREESURFER: Undefined variable.' (status 1) when the environment does not set FREESURFER, which only the v8 options (FS_V8_XOPTS) need; corrected: FREESURFER_HOME taken for it";
    FS_1996 = "FS-1996", "FreeSurfer", true,
        "label-cortex --hip-amyg with the v8 options (FS_V8_XOPTS) and their file missing gives the message 'ERROR: cannot find ...' to mri_label2label as its next arguments, which then fails on a volume named ERROR:; corrected: the message, status 1";
    FS_1997 = "FS-1997", "FreeSurfer", true,
        "mri_volsynth --tr (--TR) never changes the volume: FreeSurfer reads it before the option is known, and with a template sets it on the template after its header was copied; corrected: the volume's repetition time";
    FS_1998 = "FS-1998", "FreeSurfer", true,
        "mri_volsynth --vox-size takes three sizes and drops the argument after them (the next option, which is lost); corrected: three, and a fourth only when it is a number";
    FS_1999 = "FS-1999", "FreeSurfer", true,
        "mri_volsynth without something an option needs (--no-output without --o, --checker, --offset or --cp without a template, --hsynth without its output or with an input that does not read): FreeSurfer reads through a NULL and crashes (status 139); by default an error, status 1";
    FS_2000 = "FS-2000", "FreeSurfer", true,
        "mri_volsynth --nframes with a template and a distribution that makes its own number of frames (voxcrs and crs 3, boundingbox, sliceno and indexno 1): FreeSurfer gives the volume the larger number and reads outside its memory; by default an error, status 1, and in reproduce FreeSurfer's crash (status 139)";
    FS_2001 = "FS-2001", "FreeSurfer", true,
        "mri_volsynth --spike 0 does nothing (only time points above 0 are looked at); corrected: every value at time point 0 set to 1e9";
    FS_2002 = "FS-2002", "FreeSurfer", true,
        "mri_volsynth --spike with a time point past the last frame is refused only with a template: without one FreeSurfer writes outside the volume (status 139); by default the same error as with a template, status 1";
    FS_2003 = "FS-2003", "FreeSurfer", true,
        "mri_volsynth --pdf delta with --delta-crsf outside the volume: FreeSurfer writes the value at another voxel, or outside the volume's memory; by default an error, status 1";
    FS_2004 = "FS-2004", "FreeSurfer", true,
        "mri_volsynth --grid with a spacing of 0 never ends, with a negative one writes before the volume (status 139); larmorx ends with an error, status 1 (a spacing of 0 in both modes)";
    FS_2005 = "FS-2005", "FreeSurfer", true,
        "a random field drawn from an F distribution, or as a ratio (mri_volsynth --pdf F, tr, Fr), rescaled after smoothing (--rescale) to the mean and standard deviation of another distribution (for F those of a t distribution, infinite at 2 numerator degrees of freedom; for a ratio those of its denominator); corrected: its own distribution's";
    FS_2006 = "FS-2006", "FreeSurfer", true,
        "Gaussian smoothing with the Fourier transform (mri_volsynth --fft): the kernel is not normalised (a standard deviation of 1.3 multiplies the image by about 19) and its width is taken in voxels, not in mm; corrected: normalised, in mm, as the smoothing without --fft";
    FS_2007 = "FS-2007", "FreeSurfer", true,
        "a Fourier transform of a volume whose sizes are different powers of 2 (mri_volsynth --fft on 16 x 32 x 32 voxels): FreeSurfer does not put it into a cube, as it does any other volume, and reads outside it (status 139, or a wrong image); larmorx puts it into a cube in both modes, noted";
    FS_2008 = "FS-2008", "FreeSurfer", true,
        "mri_volsynth --hsynth ends with status 0 when its mask does not read (it goes on without one) and when its output cannot be written; by default status 1";
    FS_2009 = "FS-2009", "FreeSurfer", true,
        "mri_volsynth without a template and without --dim (or with a size of 0) writes a volume without voxels, status 0; by default an error, status 1";
    FS_2010 = "FS-2010", "FreeSurfer", true,
        "mri_volsynth goes on after a step that failed (smoothing with --nogmnnorm, --offset with a volume of another size, --curv with a thickness file of another surface): the output lacks the step and the status is 0; by default an error, status 1";
    FS_2011 = "FS-2011", "FreeSurfer", true,
        "mri_volsynth --cp with a control point file that does not read writes a volume of zeros, status 0; by default an error, status 1";
    FS_2012 = "FS-2012", "FreeSurfer", true,
        "mri_volsynth --curv with a subjects folder, subject and hemisphere too long for its 1000-byte names: FreeSurfer writes past them and aborts (status 134); by default the whole names";
    FS_2013 = "FS-2013", "FreeSurfer", true,
        "fscalc with a negative number as its first input ends with 'ERROR: cannot find -2.5' (the test for a file name takes it for an option); corrected: a constant volume, as for any other number";
    FS_2014 = "FS-2014", "FreeSurfer", true,
        "fscalc with a first input that is neither a file nor a number (a misspelled name without an extension) computes with a volume of 1s, status 0; by default the error of a missing file, status 1";
    FS_2015 = "FS-2015", "FreeSurfer", true,
        "FreeSurfer's own reading of a Siemens DICOM series (mri_convert --no-dcm2niix) with a file whose header does not read (its diffusion direction missing): FreeSurfer goes on without the list and crashes (status 139); by default an error, no volume";
    FS_2016 = "FS-2016", "FreeSurfer", true,
        "FreeSurfer's own reading of one frame (mri_convert -nth) of a Siemens DICOM series with fewer files than that number: FreeSurfer reads past its list and crashes; by default the error of a frame that is not there, no volume";
    FS_2017 = "FS-2017", "FreeSurfer", true,
        "FreeSurfer's own reading of one frame (mri_convert -nth) of a Siemens mosaic series: every frame is written, into a volume of one frame (memory it does not own from the second on); by default the frame asked for";
    FS_2018 = "FS-2018", "FreeSurfer", true,
        "a Siemens DICOM file whose name holds a blank or another character the shell reads: FreeSurfer runs a command on the name and finds no protocol in the file (no slice direction, an error for a mosaic); corrected: the file's protocol";
    FS_2019 = "FS-2019", "FreeSurfer", true,
        "a Siemens DICOM file with fewer pixels than its rows and columns say: FreeSurfer reads past them (memory it does not own); larmorx takes 0 there in both modes, noted";
    FS_2130 = "FS-2130", "FreeSurfer", true,
        "a Siemens DICOM file with pixels of 8 or 32 bits: FreeSurfer reads them as 16-bit numbers, an image of noise; by default an error, no volume";
    FS_2131 = "FS-2131", "FreeSurfer", true,
        "a Siemens diffusion mosaic without lRepetitions: the volumes expected are twice the directions less one, not the directions and the volumes without diffusion weighting; corrected (only the warning of a truncated run and its error flag depend on it)";
    FS_2132 = "FS-2132", "FreeSurfer", true,
        "a Siemens DICOM file without its echo time, repetition time, field strength or echo number: FreeSurfer gives the number it read before it (the flip angle, the echo time, ...); corrected: 0";
    FS_2133 = "FS-2133", "FreeSurfer", true,
        "a Siemens DICOM series of one position without the text protocol: the slice direction is 0 / 0 (not a number); corrected: the cross product of the image's two directions";
    FS_2134 = "FS-2134", "FreeSurfer", true,
        "a Siemens DICOM file with compressed pixel data (JPEG, run lengths), read by FreeSurfer's own loader: its command to decompress them is one the system's sh does not accept (Syntax error: Bad fd number), so the run always ends with '<temporary file> is not a dicom file', status 1; larmorx says that the pixel data are compressed, status 1, in both modes";
    FS_2135 = "FS-2135", "FreeSurfer", true,
        "a random field rescaled in place (mri_volsynth --rescale) on a template that records command lines: FreeSurfer copies the volume's header onto itself and reads the lines after freeing them (they come out empty, or as other memory); larmorx keeps them in both modes, noted";
    FS_2136 = "FS-2136", "FreeSurfer", true,
        "rca-surfreg outside recon-all takes the v8 options (FS_V8_XOPTS not set counts as 1) and then ends with 'FREESURFER: Undefined variable.' (status 1), as only recon-all sets FREESURFER; corrected: FREESURFER_HOME taken for it";
    FS_2137 = "FS-2137", "FreeSurfer", true,
        "rca-surfreg with the v8 options and their file missing gives the message 'ERROR: cannot find ...' to mris_register as its next arguments, which then fails on a surface or an atlas named so; corrected: the message, status 1";
    FS_2138 = "FS-2138", "FreeSurfer", true,
        "rca-surfreg puts the options an expert-options file gives mris_register after the sphere's name, where mris_register takes the first for the atlas (could not open template file -..., status 1): no such file has ever an effect; corrected: before the names";
    FS_2139 = "FS-2139", "FreeSurfer", true,
        "FreeSurfer's own reading of a DICOM series (mri_convert --no-dcm2niix) of GE without diffusion elements, or of a maker it does not know: an error for every file (ERROR: GetDICOMInfo(): dcmGetDWIParams()), and the b-value and field of view are memory never written (or the last file's); corrected: no diffusion weighting";
    FS_2140 = "FS-2140", "FreeSurfer", true,
        "FreeSurfer's own reading of a DICOM series with signed pixels (0028,0103): numbers below 0 become large ones (cut to 32767); corrected: read by their sign";
    FS_2141 = "FS-2141", "FreeSurfer", true,
        "FreeSurfer's own reading of a DICOM series with values above 32767: they are cut to 32767 (with -dicomread0 they become negative); corrected: a volume of floats";
    FS_2142 = "FS-2142", "FreeSurfer", true,
        "FreeSurfer's own reading of DICOM files that hold several images each (enhanced, multi-frame): only the first of each is read, as a volume with status 0; by default an error, no volume";
    FS_2143 = "FS-2143", "FreeSurfer", true,
        "mri_convert -dicomread0 on a folder of several studies: the file asked for is never found among them (its name is compared with one that has two slashes), so the first study is always read; corrected: the file's own";
    FS_2144 = "FS-2144", "FreeSurfer", true,
        "FreeSurfer's own reading of a DICOM file without its image orientation: the directions of the columns and rows are those of the file read before it (with -dicomread0 memory never written: 0 in both modes); corrected: 0";
    FS_2145 = "FS-2145", "FreeSurfer", true,
        "mris_convert --splitgifti writes each statistics overlay of a GIFTI file to <folder>/<the whole name of that file>.gii, one over the other, and without its values (the kind of statistics is not passed on); corrected: <folder>/<the file's name>.<kind>.gii (.<kind>-2.gii and on where a kind comes again), with every value and its kind";
    FS_1914 = "FS-1914", "FreeSurfer", true,
        "a surface registration with a vertex no vertex of the other surface is near (farther than 10000 from all, or not a number): FreeSurfer writes before its tables; larmorx ends with an error in both modes, noted";
    FS_2350 = "FS-2350", "FreeSurfer", true,
        "mri_segreg --label with a vertex the surface does not have (a label of one hemisphere, which FreeSurfer applies to both): FreeSurfer writes past its memory and goes on, or crashes; larmorx leaves such a vertex out in both modes, noted";
    FS_2351 = "FS-2351", "FreeSurfer", true,
        "mri_segreg --mask with an annotation that has no colour table (a file cut short): FreeSurfer crashes; larmorx ends with an error by default (rule B), noted (reproduce: the crash's exit status, 139)";
    FS_2352 = "FS-2352", "FreeSurfer", true,
        "bbregister --feat asks for FSL's first registration but leaves the default way on: FreeSurfer runs fslregister (which needs FSL) and then the default's program, whose registration replaces the other; larmorx leaves fslregister out in both modes, noted: the same registration, without fslregister's lines";
    FS_2353 = "FS-2353", "FreeSurfer", true,
        "bbregister --target-volume with --fslmat: FreeSurfer makes FSL's matrix for the subject's orig.mgz, not for the volume the registration is to (another matrix wherever the two grids differ, and an error where the subject has none); larmorx makes it for the volume given by default (rule A), noted; reproduce: FreeSurfer's matrix";
    FS_2354 = "FS-2354", "FreeSurfer", true,
        "tkregister2_cmdl --fslregout and --fsl (and bbregister --fslmat, after all its work) end with an error where FSLOUTPUTTYPE is not set, that is without FSL; larmorx takes FSL's own default, NIFTI_GZ, noted; reproduce: FreeSurfer's error, status 1";
    FS_2355 = "FS-2355", "FreeSurfer", true,
        "mri_vol2surf keeps the first kind of points along the normal once another one follows: --projdist and then --projfrac takes the part of the thickness for millimetres, --projdist-max or --projfrac-max and then -avg or a single point gives the largest value; corrected: the last option's kind (reproduce: the first's)";
    FS_2356 = "FS-2356", "FreeSurfer", true,
        "mri_vol2surf --projfrac-avg and its like add the step in single precision and stop once the sum passes the end: from 0 to 1 by 0.1 the point at 1 is left out (by 0.2 it is there); corrected: the last point is the end of the range where the steps lead to it (reproduce: left out)";
    FS_2357 = "FS-2357", "FreeSurfer", true,
        "mri_vol2surf --projopt fits the first frame alone: a volume of several frames gives one, and --frame with a later one ends with an error after all the work; corrected: every frame, or the one asked for (reproduce: FreeSurfer's)";
    FS_2358 = "FS-2358", "FreeSurfer", true,
        "mri_vol2surf --profile, --v2slabel, --vol2surf, --norm-pointset and --closest-vertex with a word that is no number where one must stand go on with what their memory held (a distance of 1e-310, a coordinate system of 32690); larmorx ends with an error in both modes, noted";
    FS_2359 = "FS-2359", "FreeSurfer", true,
        "mri_vol2surf --profile and --v2slabel with a range that holds no point (its first distance above its last) sample nothing and write a volume without frames, or 0 at every vertex, with status 0; corrected: an error (status 1)";
    FS_2360 = "FS-2360", "FreeSurfer", true,
        "mri_vol2surf --vol2surf with a kind of projection other than 0 and 1 samples the surface itself, whatever distance is given, status 0; corrected: an error (status 1)";
    FS_2361 = "FS-2361", "FreeSurfer", true,
        "mri_vol2surf --profile with a sigma of 0 or more takes the derivative per voxel along the normal and divides it by the columns' size: wrong per millimetre where the voxels are not cubes; corrected: by the length each normal has in voxels (the same where the voxels are cubes)";
    FS_2362 = "FS-2362", "FreeSurfer", true,
        "mri_vol2surf --reg with a transform that lacks the geometry of one of its two volumes (an .xfm, an .lta without them) takes its matrix for a register.dat's, whatever kind and direction it has: wrong places, status 0; corrected: an error (status 1)";
    FS_2363 = "FS-2363", "FreeSurfer", true,
        "mri_vol2surf --srchit, --nvox, --srchits and --trghits whose file cannot be written say so and end with status 0; corrected: status 1, once the output is written";
    FS_2364 = "FS-2364", "FreeSurfer", true,
        "mri_vol2surf --closest-vertex with a surface that holds no volume's geometry ends with the library's error (status 252) even for a point in the surface's own coordinates, which need none; corrected: the vertex is found (a point in scanner coordinates: an error, status 1)";
    FS_2365 = "FS-2365", "FreeSurfer", true,
        "mri_vol2surf --mask or --cortex with a paint file on another subject's vertices looks the label up on the subject's own surface too and says ERROR when that one has fewer vertices (the values are right, status 0); corrected: nothing said";
    FS_2366 = "FS-2366", "FreeSurfer", true,
        "mri_surf2surf --sval-tal-xyz with --reg, --reg-inv or --reg-inv-lrrev: the registration given is not used, the Talairach transform is applied twice; corrected: the registration after the Talairach transform";
    FS_2367 = "FS-2367", "FreeSurfer", true,
        "mri_surf2surf with a file <values>.dat beside the values that is no header of their selective average (a registration, for example): FreeSurfer ends with an error about the number of frames, or crashes with a .w or curvature file; larmorx leaves that file alone by default, noted; reproduce: FreeSurfer's end";
    FS_2368 = "FS-2368", "FreeSurfer", true,
        "mri_surf2surf --cavtx: with a vertex the surface does not have FreeSurfer prints memory (larmorx ends with an error in both modes), and with a registration surface that cannot be read it crashes before its message; larmorx ends with that message by default, noted; reproduce: the crash's status, 139";
    FS_2369 = "FS-2369", "FreeSurfer", true,
        "mri_surf2surf --frame below 0 with a .w or curvature file as output: FreeSurfer writes memory that lies before its values; larmorx ends with an error in both modes, noted";
    FS_2370 = "FS-2370", "FreeSurfer", true,
        "mri_surf2surf leaves out files that were asked for, without a word: every report of the mapping (--srchits, --srcdist, --trghits, --trgdist, --vtxmap) with --new, and --vtxmap with --jac; corrected: written";
    FS_2371 = "FS-2371", "FreeSurfer", true,
        "mri_surf2surf --patch with another choice of values (--sval-xyz, --sval-area, --projabs, ...): FreeSurfer takes them of the registration surface that the patch cuts, whatever surface was named, and may write them as a patch; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's output";
    FS_2372 = "FS-2372", "FreeSurfer", true,
        "mri_surf2surf --jac with --trgdist: FreeSurfer writes the sum of a target vertex' distances to the source vertices it was mapped with, not their mean as without --jac; corrected: the mean";
    FS_2373 = "FS-2373", "FreeSurfer", true,
        "mris_preproc --f and --fsgd with a file whose lines end in carriage returns (a file written on Windows): the names keep them and no subject is found; larmorx lets a carriage return end a line by default, as FreeSurfer does for --qdec's tables, noted";
    FS_2374 = "FS-2374", "FreeSurfer", true,
        "mris_preproc with a registration .lta whose first line names the subject: FreeSurfer's reader crashes, and the words of that line are taken for subjects; larmorx takes the subject named by default, noted";
    FS_2375 = "FS-2375", "FreeSurfer", true,
        "mris_preproc --xhemi with volumes (--iv, --sf) or files (--is): the mirrored subjects are counted, but nothing is asked for them, so files are taken for the wrong ones until the shell ends with 'Subscript out of range.', after the first subjects' work; larmorx ends with an error before it by default (rule B), noted";
    FS_2376 = "FS-2376", "FreeSurfer", true,
        "mri_surfcluster --csd with a file that holds no simulation (or its header alone): the probabilities are divided by 0 (inf, nan in the table) under messages of a mathematical library; larmorx ends with an error by default (rule B), noted; reproduce: the same numbers";
    FS_2377 = "FS-2377", "FreeSurfer", true,
        "mri_surfcluster --fwhm (random fields): when the probabilities put the clusters in another order than their areas did, only the table is sorted again: the numbers of --ocn, the annotation and the labels are those of the first order, --cwsig gives a cluster another's significance, a label has another's vertices; corrected: one numbering, the table's, noted; reproduce: the two orders";
    FS_2378 = "FS-2378", "FreeSurfer", true,
        "mri_surfcluster --olab after FS-2377's two orders: a label of more vertices than the table's cluster of that number has is written past its memory: mostly a crash (status 134), by the C library's own messages, now and then a label cut short; larmorx's labels are whole by default (one order); reproduce: status 134 at such a label";
    FS_2379 = "FS-2379", "FreeSurfer", true,
        "mri_fwhm's motion blurs (--mb-rad, --mb-tan) take a voxel's angle in voxels and its distance in millimetres, so that where a slice's voxels are not square the samples lie beside the voxel, and --mb-tan's lie half a step beside where their weights say; larmorx takes both in millimetres, around the voxel, by default (reproduce: FreeSurfer's samples), noted";
    FS_2381 = "FS-2381", "FreeSurfer", true,
        "mri_surfcluster --csd: the lower limit of the probability of a cluster that every simulation passes (a probability of 1) is -1 over the number of simulations, a number below 0; corrected: 1, noted; reproduce: the number below 0";
    FS_2382 = "FS-2382", "FreeSurfer", true,
        "mri_surfcluster --maxcwpval writes 1.0 when exactly one cluster is found, however certain that cluster is; corrected: its own probability, noted; reproduce: 1.0";
    FS_2383 = "FS-2383", "FreeSurfer", true,
        "mri_surfcluster --maxareafile without any cluster writes an area read from memory that is not the program's (mostly 0); larmorx writes 0 in both modes, noted";
    FS_2384 = "FS-2384", "FreeSurfer", true,
        "mri_surfcluster --cwsig without simulations (--csd) or a smoothness (--fwhm): every cluster gets the significance 50 (or -50), as if it were certain; larmorx ends with an error by default (rule B), noted; reproduce: the map of 50";
    FS_2385 = "FS-2385", "FreeSurfer", true,
        "mri_surfcluster --mask-sign pos or neg has no effect: the mask's values are always taken by their size; corrected: by their sign, noted; reproduce: by their size";
    FS_2386 = "FS-2386", "FreeSurfer", true,
        "mri_surfcluster --surfpath with a file that cannot be read: the message names memory never written instead of the file; larmorx names the file in both modes, noted";
    FS_2387 = "FS-2387", "FreeSurfer", true,
        "mri_surfcluster --clabel or --mask with a vertex that the surface does not have (a label of another subject, a label's points without vertices): the program writes outside the surface; larmorx ends with an error that names the vertex in both modes, noted";
    FS_2388 = "FS-2388", "FreeSurfer", true,
        "mri_surfcluster --olab after --ocn or --cwsig: the labels' statistic is not the map's value but the cluster's number or its significance, by which other output was asked for; corrected: always the value, noted; reproduce: the other output's";
    FS_2389 = "FS-2389", "FreeSurfer", true,
        "mri_surfcluster --csd with a file whose simulations come before their count (nrepetitions) or outnumber it: the program writes where it owns no memory (a crash, or numbers from elsewhere); larmorx ends with an error by default, noted; reproduce: status 139 without a count, the simulations beyond the count left out";
    FS_2390 = "FS-2390", "FreeSurfer", true,
        "mri_surfcluster ends with status 0 although an output could not be written (--csdpdf, --o, --ocn, --cwsig, --vwsig, --olab, --oannot), or crashes (--maxcwpval, --maxareafile, --vwsigmax in a folder that is not there); corrected: the message and status 1, noted; reproduce: FreeSurfer's end";
    FS_2391 = "FS-2391", "FreeSurfer", true,
        "mri_surfcluster --vwsig: a vertex whose value is beyond every simulation gets an infinite significance (a probability of 0), while a cluster's probability is at least that of one simulation; kept in both modes (rule C), noted";
    FS_2392 = "FS-2392", "FreeSurfer", true,
        "mri_surfcluster with --surfpath alone (no subject, so no transform): every place in the table is 0.0 0.0 0.0; corrected: the places on the surface itself, noted; reproduce: zeros";
    FS_2393 = "FS-2393", "FreeSurfer", true,
        "mri_surfcluster --fwhm: with a threshold below 0.30103 (a probability above a half) the formula gives numbers without a meaning (far below 0), and the doubling for a two-sided test can pass 1; corrected: an error for such a threshold, at most 1 after the doubling, noted; reproduce: FreeSurfer's numbers";
    FS_2394 = "FS-2394", "FreeSurfer", true,
        "mris_preproc --area and --tal-xyz alone always end with an error: a measure without a name is looked for; larmorx measures the surface by default, as the usage says, noted";
    FS_2395 = "FS-2395", "FreeSurfer", true,
        "mris_preproc --projfrac-avg has no effect (the volume is read on the white surface), and --projfrac-max always ends with an error of the program that reads the volume: an option too much is passed on; larmorx passes both on as they are asked for by default, noted";
    FS_2396 = "FS-2396", "FreeSurfer", true,
        "mris_preproc removes the folder of --tmpdir and of --cache-out-only at its end with everything it held before, although the usage says that --tmpdir implies --nocleanup; larmorx removes the run's own files by default and keeps a folder that was there, noted";
    FS_2397 = "FS-2397", "FreeSurfer", true,
        "mris_preproc --cache-out-update looks for a subject's kept map without its ending: every map is made again, or none where a file of that bare name is there; larmorx looks for the map itself by default, noted";
    FS_2398 = "FS-2398", "FreeSurfer", true,
        "mris_preproc --label with a name whose file ends in .annot or .mgz: not found, although the usage promises both; larmorx finds it by default, noted";
    FS_2380 = "FS-2380", "FreeSurfer", true,
        "mris_expand -thickness (or -tmap) goes on when there is no sphere beside the surface: its positions were never set (all 0), and the surface ends millimetres from where it belongs, status 0; larmorx says that the sphere is missing by default, status 1 (reproduce: FreeSurfer's surface), noted";
    FS_2430 = "FS-2430", "FreeSurfer", true,
        "mris_volmask --cap_distance with a number of 2^31 or more (or inf): no voxel gets a distance and the masks are empty, with status 0; larmorx measures the distances by default, noted; reproduce: the empty masks";
    FS_2431 = "FS-2431", "FreeSurfer", false,
        "mris_volmask on a small surface (some thousand faces or fewer) with a face without area: FreeSurfer mostly ends with an error about a face (status 1), sometimes not, by how its boxes fall; larmorx labels the voxels, in both modes, noted";
    FS_2432 = "FS-2432", "FreeSurfer", true,
        "mri_label2label --annot-fill-holes with an annotation (or volume) of another number of vertices than the surface's: with fewer FreeSurfer crashes, with more it takes the first ones, status 0; corrected: an error, status 1; reproduce: the crash, or the first vertices";
    FS_2433 = "FS-2433", "FreeSurfer", true,
        "mri_surf2volseg with a cortex mask (--lh-cortex-mask, --rh-cortex-mask) that has a point at a vertex the surface does not have writes outside its memory and crashes (signal 11); corrected: an error, status 1; reproduce: the crash";
    FS_2434 = "FS-2434", "FreeSurfer", true,
        "mri_surf2volseg with an annotation without a colour table, when FreeSurfer's own (Simple_surface_labels2009.txt) cannot be read, takes every region for unknown (0, 5001, 5002), with status 0 and a message for every colour looked up; corrected: an error, status 1; reproduce: as FreeSurfer";
    FS_2436 = "FS-2436", "FreeSurfer", true,
        "mris_curvature_stats -G with no vertex to look at (an empty label, filters that leave none) stops with a failed assertion about distances (signal 11); corrected: an error, status 1; reproduce: the assertion";
    FS_2437 = "FS-2437", "FreeSurfer", true,
        "mris_convert --upsample and --max-edge-stat on a surface with a border: FreeSurfer's table of edges ends at the first edge that has one face only, so the few edges before it are cut or looked at and the others taken for edges of no length (status 0, after 'ERROR: MRISedges(): not enough faces'); corrected: every edge, one of the border with its one face";
    FS_2438 = "FS-2438", "FreeSurfer", true,
        "mris_convert --annot --ctab with a colour table that cannot be read goes on with the annotation's own after the reader's message, status 0; corrected: status 1 and nothing written";
    FS_2439 = "FS-2439", "FreeSurfer", true,
        "an annotation read from a GIFTI file that holds a surface too (mris_convert --annot and every program that reads an annotation by its name): the labels go to the file's own surface, so every vertex gets region 0 and no table, with status 0 (a crash when they are written to a GIFTI file); corrected: the file's labels";
    FS_2440 = "FS-2440", "FreeSurfer", true,
        "mris_convert -p --upsample: the finer surface of a patch is made of the faces that were taken out as well, and FreeSurfer stops at a face that no vertex has (status 252, with numbers from memory in its message) or crashes; corrected: an error before anything is made, status 1";
    FS_2441 = "FS-2441", "FreeSurfer", true,
        "mris_convert --volume2 with two surfaces of different numbers of vertices: a second one with more gives numbers of its first vertices, status 0, one with fewer crashes; corrected: an error, status 1";
    FS_2442 = "FS-2442", "FreeSurfer", true,
        "mris_convert --upsample gives a surface that no longer says that its coordinates are scanner coordinates, nor its group's area and the command lines that made it; corrected: they are kept";
    FS_2443 = "FS-2443", "FreeSurfer", true,
        "mris_convert --parcstats with an annotation without a colour table crashes (signal 11); corrected: an error, status 1";
    FS_2444 = "FS-2444", "FreeSurfer", true,
        "mris_convert --max-edge-stat with a measure's number other than 0, 1 and 2 crashes (signal 11) after its message; corrected: the message and status 1";
    FS_2445 = "FS-2445", "FreeSurfer", true,
        "mris_convert -p to a GIFTI or STL file writes every face that is not of the patch as a triangle of vertex 0 three times; corrected: the patch's faces alone (every vertex of the surface stays in the file, as in FreeSurfer)";
    FS_2446 = "FS-2446", "FreeSurfer", true,
        "a patch that is read (mris_convert -p) and holds vertex 0 has it marked as a vertex on the cut, whatever its file says; corrected: as the file says";
    FS_2447 = "FS-2447", "FreeSurfer", true,
        "mris_convert never measures the surface of --splitgifti's file, nor two surfaces as one (--combinesurfs): the normals it writes (-n, an STL file) are zeros, and with the first a change that needs its measures (--to-scanner, --to-tkr, -s, --upsample) crashes; corrected: as for any surface";
    FS_2448 = "FS-2448", "FreeSurfer", true,
        "mris_convert writes the normals (-n, an STL file) of the place where the surface was before -t, --left-right-rev, --to-surf or, for a patch, -o: not those of the surface it writes; corrected: the surface's own";
    FS_2449 = "FS-2449", "FreeSurfer", true,
        "recon-all -dontrun in a subjects folder without fsaverage tells the link to FreeSurfer's fsaverage and does not make it, then misses the average subject's labels behind it and ends with an error ('ERROR: Label BA1_exvivo does not exist in SUBJECTS_DIR fsaverage!', status 1) before the last steps are listed; corrected: the list goes on to its end";
    FS_2450 = "FS-2450", "FreeSurfer", true,
        "recon-all takes '.' and '..' for subjects' names: it makes a subject's folders and files (mri, surf, scripts, ...) in SUBJECTS_DIR itself or in the folder above it, and works on what lies there; corrected: an error, status 1, before anything is written (rule B)";
    FS_2451 = "FS-2451", "FreeSurfer", true,
        "recon-all parts every argument at its blanks and loses an empty one (-s 'a b' ends with 'ERROR: Flag b unrecognized.', -s '' takes the next flag for the subject), and a subject's name that begins with a dash gives an empty one after basename's own message; corrected: each argument as it was given, and an error for a name that is missing";
    FS_2452 = "FS-2452", "FreeSurfer", true,
        "recon-all -twm <file> looks for a name given relative to the starting folder from the subject's folder, where it is not: 'cp: cannot stat', the error exit; corrected: from the starting folder, as its other files";
    FS_2453 = "FS-2453", "FreeSurfer", true,
        "recon-all with one hemisphere and then the other in a call (-hemi lh -autorecon-hemi rh): the surface steps run the last one, mri_ca_label, mri_em_register, seg2cc and mri_relabel_hypointensities get both flags (-lh -rh); corrected: the last one's alone";
    FS_2454 = "FS-2454", "FreeSurfer", true,
        "recon-all -sbatch names the text of the job by the year, the month, the hour and the minute (sbatch.<name>.2026.12.10.44) and leaves the day out: a subject given to the queue again at the same minute of another day of the month writes over its first text; corrected: with the day";
    FS_2455 = "FS-2455", "FreeSurfer", true,
        "recon-all -restart <file> puts the folder of the last step before the corpus callosum into its file: with no step of the volumes in the call that is the whole subject, which the next call unpacks into the subject's mri; corrected: the folder mri";
    FS_2456 = "FS-2456", "FreeSurfer", true,
        "recon-all -restart <file> that goes on from its file ends at the first table of mri_segstats (-wmparc, -segstats, -aparc+aseg-stats, so -all) with the shell's 'synthsegtiv: Undefined variable.', status 1, and leaves IsRunning behind; corrected: the tables are made";
    FS_2457 = "FS-2457", "FreeSurfer", true,
        "recon-all -restart <file> with -dontrun writes or unpacks the file for real, and a file that is no archive is passed over: the run goes on with what lies in the folder and ends with status 0; corrected: nothing is written with -dontrun, and a file that cannot be read is an error";
    FS_2458 = "FS-2458", "FreeSurfer", true,
        "recon-all -surfreg gives rca-surfreg the expert-options file as --expert, which that script does not know (it takes -expert: 'ERROR: Flag --expert unrecognized.', status 1), so that a run which gets past FS-1834 ends there; corrected: -expert (reproduce: FS-1834's end comes first)";
    FS_2462 = "FS-2462", "FreeSurfer", true,
        "mris_convert --combinesurfs to a FreeSurfer surface file writes the old quadrangle format, which loses faces when it is read again (7,669 of 10,240 of two surfaces come back); corrected: the triangle file, as every other output of this program";
    FS_2467 = "FS-2467", "FreeSurfer", true,
        "recon-all takes the points of an earlier -twm (tmp/twm.dat) for control points in every later call: mri_normalize is asked for a tmp/control.dat that is not there and ends the run, and mri_ca_register is not given the points; corrected: they count for mri_ca_register alone, as in the call that gave them";
    FS_2490 = "FS-2490", "FreeSurfer", true,
        "mri_fwhm --mask with a mask of several frames counts the voxels of all of them as the search region and works with the first frame, so that the region and the count of resels are several times too large; larmorx counts the first frame's by default (reproduce: FreeSurfer's count), noted";
    FS_2491 = "FS-2491", "FreeSurfer", true,
        "mri_fwhm's motion blurs make a voxel 0 where the blur's width (--mb-rad's or --mb-tan's first number and its growth with the distance) falls below 0; larmorx leaves the voxel as it is by default, as for a width of 0 (reproduce: 0), noted";
    FS_2492 = "FS-2492", "FreeSurfer", true,
        "mri_fwhm smooths within a mask by dividing by the smoothed mask, and smooths the mask by the voxel size that the mask's own file says: where it is another than the input's, every smoothed value is wrong; larmorx takes the input's by default (reproduce: the mask's own), noted";
    FS_2510 = "FS-2510", "FreeSurfer", true,
        "rca-surfreg --threads with anything but a number above 0: mris_register's thread library takes it for a count of billions and ends the program ('libgomp: Out of memory allocating ...', then ERROR:, status 1) after the log was begun; larmorx says so before anything is written, in both modes (rule B)";
    FS_2511 = "FS-2511", "FreeSurfer", true,
        "rca-surfreg -expert with a file that is there and cannot be read (a folder, no permission): messages of grep and cat, and the registration is made without the file's options, status 0; corrected: an error, status 1 (rule B)";
    FS_2512 = "FS-2512", "FreeSurfer", true,
        "rca-surfreg --long with a base that is not there ends with 'ERROR: cannot find <subject>', the name of the subject, which is there; corrected: the base's name";
    FS_2513 = "FS-2513", "FreeSurfer", true,
        "rca-surfreg with a relative SUBJECTS_DIR (or --sd) or a relative --log reads the log's name again from the subject's surf folder, where it makes the link: with the first it ends there with ERROR: (status 1) after the first hemisphere, the second never registered; with the second some of the log's lines go to a file of that name in surf; corrected: the log's name from the folder the script starts in";
    FS_2514 = "FS-2514", "FreeSurfer", true,
        "label-cortex --o with --hip-amyg looks only at the cortex labels to see whether anything is left to do: where those are newer than what they are made from, the label with the hippocampus and the amygdala is not made though it is not there ('Cortex label update not needed', status 0); corrected: it is made";
    FS_2515 = "FS-2515", "FreeSurfer", true,
        "mri_cor2label --surf-path after --surf: the subject's name is lost and the surface's file is not looked at: it reads <SUBJECTS_DIR>//surf/<hemi>.<surface> and ends with status 1; corrected: the file that --surf-path names";
    FS_2516 = "FS-2516", "FreeSurfer", true,
        "mri_cor2label --surf-path without SUBJECTS_DIR ends with 'no subject's directory specified in environment (SUBJECTS_DIR)', status 252, though the surface and the label are named by their files and nothing of a subject is read; corrected: the label is made";
    FS_2517 = "FS-2517", "FreeSurfer", true,
        "mri_volsynth --pdf tr and Fr with several frames: only the first frame is a ratio, the others are its numerator (the normal draws times the root of the degrees of freedom, or the first chi2 draws times the ratio of the degrees of freedom); corrected: every frame";
    FS_2518 = "FS-2518", "FreeSurfer", true,
        "mri_volsynth --hsynth with a norm and a mask that holds values between 0 and 0.5: such a voxel counts, but its standard deviation is taken for 0, so every frame's variance and the whole volume are no numbers; corrected: it lies outside the mask";
    FS_2519 = "FS-2519", "FreeSurfer", true,
        "mri_volsynth --cp with a control point outside the volume: FreeSurfer counts it in memory that is not the volume's (status 139, or a count at another voxel); corrected: it is left out";
    FS_2520 = "FS-2520", "FreeSurfer", true,
        "mri_volsynth --pdf sphere with a --sphere-center more than 46340 voxels away: FreeSurfer's squared distance is more than its 32 bits hold, and voxels far outside are in the sphere; corrected: the distance as it is";
    FS_2203 = "FS-2203", "FreeSurfer", true,
        "fs_temp_dir --base (which fscalc, mergeseg and defect2seg run on their output's folder) with a folder that does not exist, cannot be written or is a file makes its folder elsewhere without a message: in the next of TMPDIR, TMP, TEMP and TEMPDIR that is set and writable, else in /tmp; corrected: Can not write to temporary directory <base>, status 1";
    DCM_01 = "DCM-01", "dcm2niix", true,
        "dcm2niix takes RF spoiling (0018,9016 = RF) for RF and gradient spoiling, which its sidecar then tells; corrected: RF is RF (reproduce: both)";
    DCM_02 = "DCM-02", "dcm2niix", true,
        "dcm2niix reads a signed number of two bytes of a big-endian file as its low byte alone, without its sign (GE's shim gradients and image kind); corrected: the number";
    DCM_03 = "DCM-03", "dcm2niix", true,
        "dcm2niix takes the first bytes of the element that follows for the value of an empty element (rows, columns, bits, sex, phase-encoding axis and others), and 0 for an empty number written as text (a rescale slope of 0): it means to pass empty elements over; corrected: an empty element tells nothing";
    DCM_04 = "DCM-04", "dcm2niix", true,
        "dcm2niix takes the percent sampling (0018,0093) for the percent phase field of view too, until that element (0018,0094) follows; corrected: a file without it tells none";
    DCM_05 = "DCM-05", "dcm2niix", true,
        "dcm2niix takes the first of several Philips repetition times (2005,1030) for the volume's number, a number of about a thousand million, and then keeps it; corrected: the number of the volume's own elements";
    DCM_06 = "DCM-06", "dcm2niix", true,
        "dcm2niix never finds United Imaging's private elements (group 0065) in a file whose archive moved them to another block; corrected: it follows the block's creator, as for the other makers";
    DCM_07 = "DCM-07", "dcm2niix", true,
        "dcm2niix never finds Siemens' private elements of group 0019 in a file whose archive moved them to another block; corrected: it follows the block's creator, as for the other groups";
    DCM_08 = "DCM-08", "dcm2niix", true,
        "dcm2niix looks for Siemens' series header (0029,1020; 0021,1019), and for voxels stored under an unexpected element, at a place counted from the last multiple of its reading piece: wrong when they lie past the first 1,000,000 bytes of the file; corrected: their place in the file";
    DCM_09 = "DCM-09", "dcm2niix", true,
        "dcm2niix never recognises a Siemens phase map by its image history (the step CC:ComplexAdd): it compares the first four characters; corrected: the image is a phase image";
    DCM_10 = "DCM-10", "dcm2niix", true,
        "dcm2niix takes every Philips prepulse but the inversion (2001,101c = INV) for an inversion, and INV for none; corrected: INV is an inversion";
    DCM_11 = "DCM-11", "dcm2niix", true,
        "dcm2niix tells a GE table position from memory never set when a file has the table's shift (0019,107f) but not its position (0043,10b2); corrected: no position (reproduce: the shift from 0)";
    DCM_12 = "DCM-12", "dcm2niix", true,
        "dcm2niix leaves the name of a file of 65 characters or more without an end, so what follows it in memory can come into names made from it (-f %b); larmorx keeps the first 65 characters, in both modes";
    DCM_13 = "DCM-13", "dcm2niix", true,
        "dcm2niix reads a file in pieces of 1,000,000 bytes, and a header value that lies across the end of a piece, or of the file, is read past the program's memory (its last bytes lost, or a crash); larmorx reads the whole value, or what the file holds of it, in both modes, noted";
    DCM_14 = "DCM-14", "dcm2niix", true,
        "dcm2niix keeps 1,024 slice times and writes further ones past its table (memory the program does not own); larmorx keeps 1,024, in both modes, noted";
    DCM_15 = "DCM-15", "dcm2niix", true,
        "dcm2niix adds _MoCo to the protocol name of a motion-corrected series beyond the name's room when it has more than 60 characters: its end lands in the sequence variant (0018,0021), whose text is lost; corrected: the whole name, the variant as it is";
    DCM_16 = "DCM-16", "dcm2niix", true,
        "dcm2niix, after a Philips file's deep-learning element (2005,1110), passes over the image component (0008,9208) and takes positions for private ones until a sequence's item ends; corrected: the element tells the reconstruction only";
    DCM_17 = "DCM-17", "dcm2niix", true,
        "dcm2niix crashes on Siemens ICE dimensions (0021,1106) of a single item; larmorx leaves the echo number as it is, in both modes, noted";
    DCM_18 = "DCM-18", "dcm2niix", true,
        "dcm2niix sorts the frames of a multi-frame file without dimension indices (0020,9157) by their position, but leaves each frame's scale and echo time to memory never set; larmorx takes them as 0 (not told), in both modes, noted";
    DCM_19 = "DCM-19", "dcm2niix", true,
        "dcm2niix reads on past the end of a Siemens image header (0029,1010) that ends within its tags, and past a tag that holds fewer numbers than it wants into the next one; larmorx stops at the header's end, noted, and by default at the tag's";
    DCM_20 = "DCM-20", "dcm2niix", true,
        "dcm2niix compares an image orientation (0020,0037) told again with fewer than six numbers with memory never set, finds that the slices' orientation varies and refuses the file; corrected: the missing numbers are as before (reproduce: 0)";
    DCM_21 = "DCM-21", "dcm2niix", true,
        "dcm2niix takes slice times that a Siemens image header (0029,1010) leaves empty, and the slices' order where only the first time is told, from memory never set; larmorx takes the times as 0 and leaves that order unknown, in both modes, noted";
    DCM_22 = "DCM-22", "dcm2niix", true,
        "dcm2niix reads a number or the ICE dimensions of a Siemens image header (0029,1010) that has no end mark on into the memory after it; larmorx stops at the end of the item, in both modes";
    DCM_23 = "DCM-23", "dcm2niix", true,
        "dcm2niix reads a number of a list as 0 when a blank stands before the separator in front of it (a pixel spacing of 0.5 \\0.5, a position of -10 \\-20 \\30: DICOM allows the blanks); corrected: the number";
    DCM_24 = "DCM-24", "dcm2niix", true,
        "dcm2niix loses the in-plane acceleration of a Siemens image accelerated in the plane and between slices (0021,1009 or 0051,1011 = p2s4): it takes a factor only with nothing after it; corrected: both factors";
    DCM_25 = "DCM-25", "dcm2niix", true,
        "dcm2niix joins GE's internal sequence name (0019,109e) to itself when a file tells it more than once (EPIEPI), past 65 characters into the text after it; corrected: the name once";
    DCM_26 = "DCM-26", "dcm2niix", true,
        "dcm2niix decodes only a part of a compressed file of several frames: the first frame of a lossy JPEG file, the first volume of a lossless one, and run lengths on through the bytes of the next frames; the rest of the image is memory never set, or the program crashes; corrected: every frame";
    DCM_27 = "DCM-27", "dcm2niix", true,
        "dcm2niix takes an image in Philips' run lengths (PMSCT_RLE1) for an uncompressed one when its compressed bytes happen to be as many as the image's: noise; corrected: decoded, where the bytes hold exactly the image";
    DCM_28 = "DCM-28", "dcm2niix", true,
        "dcm2niix takes uncompressed, run-length and lossless JPEG colours stored as luminance and chrominance (0028,0004: YBR_FULL) for red, green and blue, and refuses uncompressed ones of which two pixels share a chrominance (YBR_FULL_422); corrected: red, green and blue";
    DCM_29 = "DCM-29", "dcm2niix", true,
        "dcm2niix leaves the colours of a run-length or lossy JPEG image as triplets when the file calls them planar (0028,0006: 1), and then takes them for planes: the colours are mixed up; corrected: planes";
    DCM_30 = "DCM-30", "dcm2niix", true,
        "dcm2niix does not look whether a JPEG image has the size, colours and bits its file tells: another size gives a garbled image and memory past its end, 8 bits in a file of 16 half an image; corrected: 8 bits made 16, an error for the rest";
    DCM_31 = "DCM-31", "dcm2niix", true,
        "dcm2niix reads a damaged lossless JPEG image (no end mark, data that end too soon, more than four Huffman tables, a negative length) past its memory: garbage, a crash or no end; larmorx stops at the data's end in both modes, noted";
    DCM_32 = "DCM-32", "dcm2niix", true,
        "dcm2niix ignores the point transform of a lossless JPEG image (its lowest bits left out): the values are too small and begin at a wrong level; corrected: shifted back";
    DCM_33 = "DCM-33", "dcm2niix", true,
        "dcm2niix takes the Huffman tables of a lossless JPEG image in the order they come, not as its scan says, and colours stored one after the other for interleaved ones: garbage; corrected: the scan's tables, an error for separate colours";
    DCM_34 = "DCM-34", "dcm2niix", true,
        "dcm2niix reads run lengths that end too soon past their memory, and writes Philips' own that decode to more than the image past its image; larmorx stops at the data's end in both modes and leaves 0, noted";
    DCM_35 = "DCM-35", "dcm2niix", true,
        "dcm2niix makes the voxels of an image of twelve bits a voxel (0028,0100: 12) sixteen times too large, with four bits of the voxel beside them, and of every first of two only the lowest eight bits; corrected: as DICOM lays the bits out";
    DCM_36 = "DCM-36", "dcm2niix", true,
        "dcm2niix keeps an image of more than 32767 voxels in a direction with a negative size and a garbled matrix; corrected: an error, as NIfTI cannot hold it";
    DCM_37 = "DCM-37", "dcm2niix", true,
        "dcm2niix does not turn voxels of one byte stored as big-endian words (OW in an explicit big-endian file): each two neighbours are exchanged; corrected";
    DCM_38 = "DCM-38", "dcm2niix", true,
        "dcm2niix makes floats of memory never set of a colour image whose series' scales differ; corrected: the colours stay";
    DCM_39 = "DCM-39", "dcm2niix", true,
        "dcm2niix puts only the first of a file's several mosaics into an image that has room for all (the rest is memory never set), and makes an image without voxels of a mosaic too small for its slices; corrected: every mosaic, an error for the second";
    DCM_40 = "DCM-40", "dcm2niix", true,
        "dcm2niix takes the colours of every lossy JPEG image for luminance and chrominance, also where the image says they are red, green and blue (its components' names, Adobe's mark): wrong colours; corrected";
    DCM_41 = "DCM-41", "dcm2niix", true,
        "dcm2niix takes the missing number of a pixel spacing (0028,0030) of one number, or none, from memory never set; larmorx takes it as not told (0, which the program then calls a voxel size to check) in both modes, noted";
    DCM_42 = "DCM-42", "dcm2niix", true,
        "dcm2niix takes a file into an image although another image has it already, when the first file of the second image is like it; larmorx leaves it in the first";
    DCM_43 = "DCM-43", "dcm2niix", true,
        "dcm2niix sorts more slices than there are files by their place, when each file of a series holds one slice at several times; larmorx keeps the files' order, in both modes, noted";
    DCM_44 = "DCM-44", "dcm2niix", true,
        "dcm2niix takes a folder's files as the disk lists them: which of two files with the same numbers is used, which series comes first and which image's name gets a letter change from disk to disk; larmorx takes them by name";
    DCM_45 = "DCM-45", "dcm2niix", true,
        "dcm2niix sorts and scales the slices of every series by the frames of the folder's last file, when that is a multi-frame file; larmorx uses each file's own";
    DCM_46 = "DCM-46", "dcm2niix", true,
        "dcm2niix ends (a division by 0) when it stretches the values of an image that has none above 0 (-l y); larmorx leaves the image as it is, in both modes, noted";
    DCM_47 = "DCM-47", "dcm2niix", true,
        "dcm2niix sets the slices of a tilted gantry straight by a rule of signs that fails for descending and feet-first series, and puts an image tilted the other way some millimetres off; larmorx moves each slice by what its position says";
    DCM_48 = "DCM-48", "dcm2niix", true,
        "dcm2niix rounds the values of an image of floats to whole numbers when it straightens its slices or makes them even; larmorx keeps them";
    DCM_49 = "DCM-49", "dcm2niix", true,
        "dcm2niix writes the new distance of slices it made even into the matrix's third row where its third column is meant, so sagittal and coronal images keep the old distance; larmorx writes the column";
    DCM_50 = "DCM-50", "dcm2niix", true,
        "dcm2niix applies the scales of one part of a multi-frame file (an echo, a phase) to the file's first slices, which may be other parts', where every slice has a scale of its own; larmorx applies each slice's";
    DCM_51 = "DCM-51", "dcm2niix", true,
        "dcm2niix copies as many bytes from every file of a series as the first one has, past the end of a file with fewer volumes; larmorx says that the dimensions differ";
    DCM_52 = "DCM-52", "dcm2niix", true,
        "dcm2niix deletes the images of the series that are not converted when it is told to convert some or to list them (-n) and to overwrite (-w 1); larmorx deletes only what it replaces";
    DCM_53 = "DCM-53", "dcm2niix", true,
        "dcm2niix converts the multi-frame files of a folder it is only to search (-q); larmorx converts none";
    DCM_54 = "DCM-54", "dcm2niix", true,
        "dcm2niix does not say when an image cannot be written (its name is too long, the disk is full); larmorx says it and ends with an error";
    DCM_55 = "DCM-55", "dcm2niix", true,
        "dcm2niix gives the image of a tilted gantry a matrix whose slices follow one another at the distance between their planes, which is shorter than the bed's step, so only the first slice lies in its place; larmorx writes the step the slices' positions tell";
    DCM_56 = "DCM-56", "dcm2niix", true,
        "dcm2niix leaves the image of regions drawn on a series (_ROI) empty when the series has several volumes; larmorx fills it, one volume each";
    DCM_57 = "DCM-57", "dcm2niix", true,
        "dcm2niix scales a Philips series twice when its files have scales of their own: each file by its shown scale, then all by the precise scale of the first; larmorx applies each file's precise scale";
    DCM_58 = "DCM-58", "dcm2niix", true,
        "dcm2niix gives the gantry tilt it finds from the slices' positions to the first file only, so the distances of a series whose files do not tell their tilt seem uneven and its slices are sorted anew and misplaced; larmorx gives it to every file";
    DCM_59 = "DCM-59", "dcm2niix", true,
        "dcm2niix writes a 4D image with the slices of its volumes mixed when a series' numbers run by slice or in no order (it puts them right for GE and Philips when they run by slice); larmorx puts each file at its place, its volume by its time";
    DCM_60 = "DCM-60", "dcm2niix", true,
        "dcm2niix drops the rest of a Siemens CT series from the first slice that lies nearer than the one before it (a rule for slices with drawings, which the scanner appends), also where the slices are in another order; larmorx drops only slices whose place is taken";
    DCM_61 = "DCM-61", "dcm2niix", true,
        "dcm2niix, as FreeSurfer builds it, adds the name endings of all images of one file together (the second echo is _e1_e2) and hands the first image's gradients on to the others; larmorx gives each image its own";
    DCM_62 = "DCM-62", "dcm2niix", true,
        "dcm2niix crashes on a series whose study date or time is \"nan\": such a file is not even like itself, and an image is made of an empty list; larmorx converts each of these files alone, in both modes, noted";
    DCM_63 = "DCM-63", "dcm2niix", true,
        "dcm2niix gives the values shown, not Philips' precise ones that it is asked for (-p y, its default), without a word when the slices of a multi-frame file have scales of their own; larmorx gives the precise ones";
    DCM_64 = "DCM-64", "dcm2niix", true,
        "dcm2niix writes a sidecar that is no JSON where a text holds a tabulator or another control character, or a list (ImageType, DeidentificationMethod) a quote or a character that is not ASCII; larmorx escapes them as JSON asks";
    DCM_65 = "DCM-65", "dcm2niix", true,
        "dcm2niix takes every text for ISO 8859-1, so the sidecar garbles the accents of files whose texts are UTF-8; larmorx keeps texts that are UTF-8";
    DCM_66 = "DCM-66", "dcm2niix", true,
        "dcm2niix writes past its room, and may crash, on a text of the sidecar of more than 2,047 characters (WipMemBlock); larmorx writes it, in both modes, noted";
    DCM_67 = "DCM-67", "dcm2niix", true,
        "dcm2niix writes the seconds of AcquisitionTime and AcquisitionDateTime without their leading zero (10:11:5.5) and rounds them to five decimals, which ISO 8601 readers refuse; and a birth date that is no date from memory never set; larmorx writes 10:11:05.500000, and no date that cannot be";
    DCM_68 = "DCM-68", "dcm2niix", true,
        "dcm2niix writes a key of the sidecar twice when two sources tell it (a labelled perfusion series' LabelingDuration and InversionTime, two shim settings), with other values; larmorx writes it once: the value readers of JSON take, or for LabelingDuration of tgse_pcasl the one the protocol tells";
    DCM_69 = "DCM-69", "dcm2niix", true,
        "dcm2niix writes a sidecar that is no JSON where a value is no number (nan, inf) or a list or a code ends early, and prints memory it never set where a protocol does not tell the labelling plane or an image has more volumes than its files tell of; larmorx leaves such a value out";
    DCM_70 = "DCM-70", "dcm2niix", true,
        "dcm2niix gives RepetitionTimePreparation of Siemens' labelled perfusion series in milliseconds, where BIDS asks for seconds; larmorx gives seconds";
    DCM_71 = "DCM-71", "dcm2niix", true,
        "dcm2niix never finds the longer names VPFXS and VPHD-S of GE's reconstructions (it takes them for VPFX and VPHD) and no more than 32 iterations and 31 subsets (34 subsets are told as 4); larmorx does";
    DCM_72 = "DCM-72", "dcm2niix", true,
        "dcm2niix makes folders of the study's description as it stands in the file for names of %v, with characters some systems refuse, and leaves the output's folder where it holds two points; larmorx takes its parts for names";
    DCM_73 = "DCM-73", "dcm2niix", true,
        "dcm2niix takes the acceleration between slices of a GE file whose element (0043,1083) holds only one number from memory never set; larmorx takes it as not told, in both modes, noted";
    DCM_74 = "DCM-74", "dcm2niix", true,
        "dcm2niix leaves the phase-encoding direction of echo-planar 3D series (3D EPI, 3D GRASE) out of the sidecar, without which their distortion cannot be corrected; larmorx tells it";
    DCM_75 = "DCM-75", "dcm2niix", true,
        "dcm2niix gives the time between two excitations for the repetition time of a 3D series whose files hold a volume each (3D EPI: 0.046 s for 1.01 s), in the image and the sidecar; larmorx gives the time between two volumes, from their times of measurement, and the other as RepetitionTimeExcitation";
    DCM_76 = "DCM-76", "dcm2niix", true,
        "dcm2niix does not tell the multiband factor of a series that only its slices' times tell (Siemens XA, one volume); larmorx tells it";
    DCM_77 = "DCM-77", "dcm2niix", true,
        "dcm2niix says that slice times are corrupted (longer than the repetition time) and writes them into the sidecar all the same; larmorx takes the order the protocol tells, or leaves them out";
    DCM_78 = "DCM-78", "dcm2niix", true,
        "dcm2niix takes slice times from the files' times of day (Siemens' files of one slice, United Imaging) through numbers of seven digits, up to 8 ms off, gives a volume that passes midnight times of a day, compares seconds with a repetition time in milliseconds, and mixes them with times an XA scanner's files do not tell; larmorx counts in microseconds, across midnight";
    DCM_79 = "DCM-79", "dcm2niix", true,
        "dcm2niix writes the sidecars of two images of one name into the same file when it makes no images (-b o); larmorx keeps them apart as it does with images, by a letter";
    DCM_80 = "DCM-80", "dcm2niix", true,
        "dcm2niix never clears the number of GE's diffusion volumes without weighting (0019,10df): a file that does not tell it gets the one of a file read before; larmorx takes it as not told, in both modes, noted";
    DCM_81 = "DCM-81", "dcm2niix", true,
        "dcm2niix writes .mgz files that are damaged: the scan's times that end an MGH file are missing, and the check sum counts them, so gzip and every reader that checks refuses the file; larmorx writes them whole";
    DCM_82 = "DCM-82", "dcm2niix", true,
        "dcm2niix writes the flip angle of an MGH file in degrees, where FreeSurfer keeps radians (9 degrees read as 516); larmorx writes radians";
    DCM_83 = "DCM-83", "dcm2niix", true,
        "dcm2niix leaves the voxels of an MGH file without their slope and intercept when those are no whole numbers or the values do not fit (Philips' scales, -l y), and the file has no place for them; larmorx writes the scaled values as floats";
    DCM_84 = "DCM-84", "dcm2niix", true,
        "dcm2niix writes no gradients at all for a diffusion series in MGH or JNIfTI files, which cannot hold them, nor for a single volume in an NRRD file, without a word; larmorx writes the .bval and .bvec files as beside NIfTI";
    DCM_85 = "DCM-85", "dcm2niix", true,
        "dcm2niix does not see MGH and JNIfTI files when it looks whether an image's name is taken, so the second of two images of one name replaces the first; larmorx gives it a letter as it does for NIfTI (-w)";
    DCM_86 = "DCM-86", "dcm2niix", true,
        "dcm2niix gives an NRRD file of a colour image one thickness less than it has axes, and readers refuse the file (ITK: \"parsed 3 values, but dimension is 4\"); larmorx writes one for each axis";
    DCM_87 = "DCM-87", "dcm2niix", true,
        "dcm2niix divides the rows of an NRRD file's measurement frame by the voxel's size, not its columns, so the gradients of an oblique image whose voxels are no cubes point elsewhere; and it leaves the handedness of FSL's gradients out (-y n: the first axis turned round); larmorx's frame gives the scanner's directions";
    DCM_88 = "DCM-88", "dcm2niix", true,
        "dcm2niix calls a series that tells one b-value for all its volumes a diffusion image in its NRRD file, with the gradients of the file read last; larmorx tells no gradients where there are none";
    DCM_89 = "DCM-89", "dcm2niix", true,
        "dcm2niix writes the voxels of a colour image into JNIfTI files as triplets, where the sizes it writes with them say planes, counts a third of the numbers, and its binary file (.bnii) ends in the middle for a reader; larmorx writes the planes and their number";
    DCM_90 = "DCM-90", "dcm2niix", true,
        "dcm2niix tells the place of the voxels in the DICOM file as the NIfTI file's in JNIfTI files (NIIByteOffset), names NIfTI's unused field 'regular' as another one (A75DataTypeName) and copies a comment that is no UTF-8 into the JSON text; larmorx leaves the place out, names the field A75Regular and writes UTF-8";
    DCM_91 = "DCM-91", "dcm2niix", true,
        "dcm2niix leaves NIfTI images of 4 GB and more uncompressed when compression is asked for, compresses a part of them only in JNIfTI files, and turns the bytes of none of more than 2,147,483,647 voxels (--big-endian); larmorx does what is asked";
    DCM_92 = "DCM-92", "dcm2niix", true,
        "dcm2niix forgets where its settings file is when it is asked to set the settings back and keep them (-g o), and writes none, without a word; larmorx writes it";
    DCM_93 = "DCM-93", "dcm2niix", true,
        "dcm2niix counts a file that it did not copy because one of that name is there, or that it could not read, among the converted ones (-r y, 'Converted 200 DICOMs'); larmorx counts what it copied";
    DCM_94 = "DCM-94", "dcm2niix", true,
        "dcm2niix stops copying files under new names (-r y) at the first link that leads nowhere, with no word unless -v is given; larmorx goes on without the link";
    DCM_95 = "DCM-95", "dcm2niix", true,
        "dcm2niix does not say in uncompressed binary JNIfTI files (.bnii) that the first axis runs fastest, and readers of the format, which take the last, mix the image's axes; larmorx says it";
    DCM_96 = "DCM-96", "dcm2niix", true,
        "dcm2niix ends with status 0 when an option's value is none it knows, goes on without an option it does not know or whose value is missing, and takes '-n name' for series 0, and may take a folder that is not there for a file of the current one (a memory never set decides); larmorx says what is wrong and ends with status 1";
    DCM_97 = "DCM-97", "dcm2niix", true,
        "dcm2niix makes the folders of a name, and with %h and %v a data set's files, in the current folder when it only shows an example of the names; larmorx makes none";
    DCM_98 = "DCM-98", "dcm2niix", true,
        "dcm2niix leaves the quotes out of the first line of --xml, which is no XML then; larmorx writes them";
    DCM_99 = "DCM-99", "dcm2niix", true,
        "dcm2niix built with GCC, the usual compiler on Linux, writes MGH files with the lowest byte of every number first, where the format wants the highest: FreeSurfer cannot read them; larmorx writes the format's order on every platform";
    DCM_100 = "DCM-100", "dcm2niix", true,
        "dcm2niix takes every byte of a text for a letter of ISO 8859-1 in a file's name: a letter in UTF-8 becomes two or more others; larmorx writes one plain letter for each, and _ for one that has none";
    DCM_101 = "DCM-101", "dcm2niix", true,
        "dcm2niix writes O for the letters U with an accent and _ for a sharp s in a file's name (Obersicht for the German word for an overview); larmorx writes U and ss";
    DCM_102 = "DCM-102", "dcm2niix", true,
        "dcm2niix estimates a gantry's tilt from the first and the last file of a series: with files in another order, or slices that run down the bed, the angle is another one (152.5 degrees for -27.5) and its image is set straight by it; larmorx takes the slice farthest from the first, whichever way they run";
    DCM_103 = "DCM-103", "dcm2niix", true,
        "dcm2niix keeps 32 bits of a series' number that is filled up with zeros in a file's name (-f %5s): 2614947004 becomes -1680020292, where %s gives it whole; larmorx writes it whole";
    DCM_104 = "DCM-104", "dcm2niix", true,
        "dcm2niix tells an image of several volumes from a Philips PAR/REC file no repetition time (it takes it from memory it never set: 0, as a rule), though it read or measured it; larmorx tells it";
    DCM_105 = "DCM-105", "dcm2niix", true,
        "dcm2niix keeps the scan's technique (FEEPI) as the patient's ID of a Philips PAR/REC file, in names (-f %i) and sidecars; larmorx keeps none: the file tells none";
    DCM_106 = "DCM-106", "dcm2niix", true,
        "dcm2niix keeps the first five words of a name in a PAR file, doubles the end of a word of 50 letters or more, and writes a name of more than 65 letters on into the texts behind it (the sequence's variant, the accession number); larmorx keeps every word, up to 65 letters, and leaves the others alone";
    DCM_107 = "DCM-107", "dcm2niix", true,
        "dcm2niix does not find the number of b-values in a PAR file of Philips' release 11, which spells it Diffusion with a capital letter: a diffusion scan's volumes all fall on one, and nothing is converted; larmorx reads both spellings";
    DCM_108 = "DCM-108", "dcm2niix", true,
        "dcm2niix gives two volumes of a PAR file one place when its count of them does not fit (several b-values in several dynamic scans, a diffusion scan of version 4.0 or before, several mixes, a number too small at the file's top): nothing is converted; larmorx orders volumes by all that their lines tell, and takes slices that come again for the next volume";
    DCM_109 = "DCM-109", "dcm2niix", true,
        "dcm2niix turns the image of a PAR file by the direction it tells for its slices even where they lie across it (coronal scans that Philips' release 11 calls transverse): every voxel but the middle at a wrong place; larmorx takes the direction the slices' own positions show";
    DCM_110 = "DCM-110", "dcm2niix", true,
        "dcm2niix puts the image of a PAR file around the centre of the scan's whole stack, though the file holds a part of its slices: moved by up to half the stack; larmorx puts every slice where its line tells";
    DCM_111 = "DCM-111", "dcm2niix", true,
        "dcm2niix makes one image of the stacks of several directions in a PAR file (a survey), as if all slices were parallel; larmorx makes an image of each stack";
    DCM_112 = "DCM-112", "dcm2niix", true,
        "dcm2niix puts every kind of image it has no name for into the place of the real ones: with two of them (T1 and T2 maps) in a PAR file nothing is converted; larmorx makes an image of each kind";
    DCM_113 = "DCM-113", "dcm2niix", true,
        "dcm2niix never ends on a PAR file with a line that begins with a zero byte, crashes on one that tells no number of volumes, takes a version without its V from the PAR file before it, and a line of the file's top that has lost its point for a slice; larmorx reads on, in both modes, and by default leaves that line out, noted";
    DCM_114 = "DCM-114", "dcm2niix", true,
        "dcm2niix forgets --ignore_trigger_times for a PAR/REC file: the volumes of different trigger times become images of their own; larmorx joins them as asked";
    DCM_115 = "DCM-115", "dcm2niix", true,
        "dcm2niix measures the distance and the direction of the slices of a PAR file from its first line, though another slice may come first (versions 3 and 4.0): a wrong or no thickness; larmorx measures from the first slice";
    DCM_116 = "DCM-116", "dcm2niix", true,
        "dcm2niix fills the volumes of a PAR file of a scan that was stopped with the slices of the next ones when all together make whole volumes: slices at wrong places; larmorx says that slices are missing";
    DCM_117 = "DCM-117", "dcm2niix", true,
        "dcm2niix never ends on an ECAT file whose last list of frames is full (31, 62, ... frames); larmorx stops at the last frame, in both modes";
    DCM_118 = "DCM-118", "dcm2niix", true,
        "dcm2niix takes the frames of an ECAT file as its list has them, the deleted ones too; larmorx takes them by their numbers and leaves the deleted ones out";
    DCM_119 = "DCM-119", "dcm2niix", true,
        "dcm2niix says nothing of an ECAT file that ends before its last frame: no image and no word; larmorx says so";
    DCM_120 = "DCM-120", "dcm2niix", true,
        "dcm2niix reads the gantry's tilt of an ECAT file with its bytes in the wrong order and warns of a number that is none; larmorx tells the right one";
    DCM_121 = "DCM-121", "dcm2niix", true,
        "dcm2niix converts every ECAT file it finds, also in a search alone (-q) and when other series are asked for (-n), and forgets the comment (-c), the file for each volume (-z 3) and what an NRRD file tells of the scanner; larmorx does as asked";
    DCM_122 = "DCM-122", "dcm2niix", true,
        "dcm2niix tells the mean time between the frames of an ECAT file as the duration of every one in its sidecar (from memory it never set), and not when they begin; larmorx tells each frame's own duration and beginning";
    DCM_123 = "DCM-123", "dcm2niix", true,
        "dcm2niix reads an accession number in the header of an ECAT file, which has none, and all that follows 16 bytes too late: the first half of the patient's name as that number, the second as the name, the study's description without its first 16 letters, another number as the dose; larmorx reads each at its place";
    DCM_124 = "DCM-124", "dcm2niix", true,
        "dcm2niix loses the images beyond the 26th of one name (a Philips series whose volumes have scales of their own makes one of each): it has the letters a to y for them, then an error; larmorx goes on with z, aa, ab";
    DCM_125 = "DCM-125", "dcm2niix", true,
        "dcm2niix refuses a compressed image that lies in several pieces of its file, as DICOM allows (JPEG, JPEG 2000, JPEG-LS); larmorx puts them together";
    DCM_126 = "DCM-126", "dcm2niix", true,
        "dcm2niix takes the values below 0 of a JPEG-LS image of 9 to 15 bits (but 12) for large ones: -1 in ten bits is 1023; larmorx gives them their sign";
    DCM_127 = "DCM-127", "dcm2niix", true,
        "dcm2niix -v 2 prints a GE scanner's protocol without its end (the text has none in the file): what memory held may follow it; larmorx prints the protocol alone, in both modes, noted";
    DCM_128 = "DCM-128", "dcm2niix", true,
        "dcm2niix given a PAR or REC file whose extension has large and small letters (x.Par, x.Rec) ends without an image, and without a word; larmorx finds both files";
    DCM_129 = "DCM-129", "dcm2niix", true,
        "dcm2niix looks for the frames of an ECAT 7 file that lie behind its first 2 GiB (a long dynamic scan) at another place, for it reckons with 32 bits: nothing is converted, or a frame has another one's scale and time; corrected: at their places";
    DCM_130 = "DCM-130", "dcm2niix", false,
        "a diffusion series in which no file lies at the first one's place (a position that is no number): dcm2niix looks for its b-values among none and takes what memory holds, so its messages and its gradient files change from run to run; larmorx writes no gradients, in both modes, noted";
}

/// The register entry with ID `id`.
pub fn lookup(id: &str) -> Option<&'static Defect> {
    DEFECTS.iter().copied().find(|d| d.id == id)
}

/// A defect that changed a result ([`UpstreamDefects::Fix`]: larmorx corrected it), or would
/// have ([`UpstreamDefects::Reproduce`]: larmorx reproduced the original).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub defect: &'static Defect,
    pub mode: UpstreamDefects,
    /// What it did to this result, in a few words.
    pub detail: String,
}

impl Notice {
    pub fn new(
        defect: &'static Defect,
        mode: UpstreamDefects,
        detail: impl Into<String>,
    ) -> Notice {
        Notice {
            defect,
            mode,
            detail: detail.into(),
        }
    }

    /// Whether the result has the defect as the original's does, in either mode (a defect that is
    /// not corrected by default).
    pub fn kept(&self) -> bool {
        !self.defect.fixed_by_default
    }

    /// `corrected` or `reproduced`; `kept` for a defect that neither mode corrects.
    pub fn verb(&self) -> &'static str {
        match self.mode {
            _ if self.kept() => "kept",
            UpstreamDefects::Fix => "corrected",
            UpstreamDefects::Reproduce => "reproduced",
        }
    }

    /// What Python's warning calls its mode: `fix` or `reproduce`; `kept` for a defect that
    /// neither corrects.
    pub fn mode_name(&self) -> &'static str {
        if self.kept() {
            "kept"
        } else {
            self.mode.name()
        }
    }

    /// The detail as the notice gives it: of a kept defect without a closing `(kept)` or `: kept`,
    /// which the verb says.
    pub fn detail_text(&self) -> &str {
        let d = self.detail.as_str();
        if !self.kept() {
            return d;
        }
        [" (kept)", ": kept", "; kept"]
            .iter()
            .find_map(|end| d.strip_suffix(end))
            .unwrap_or(d)
    }

    /// `<ID> (<tool>) corrected: <detail>` (or `reproduced`, or `kept`).
    pub fn message(&self) -> String {
        format!(
            "{} ({}) {}: {}",
            self.defect.id,
            self.defect.tool,
            self.verb(),
            self.detail_text()
        )
    }

    /// The line the command lines print on standard error:
    /// `upstream defect <ID> (<tool>) corrected: <detail> [<ENV>=reproduce gives <tool>'s
    /// result]`, or for a defect neither mode corrects `... kept: <detail> [as the original]`. The
    /// Python wrappers recognise it in a replica's output (`larmorx._defects`). One line always: a
    /// detail may hold a damaged file's text, whose control characters are written out.
    pub fn line(&self) -> String {
        if self.kept() {
            return format!("upstream defect {} [as the original]", self.message());
        }
        let hint = match self.mode {
            UpstreamDefects::Fix => format!("{ENV}=reproduce gives {}'s result", self.defect.tool),
            UpstreamDefects::Reproduce => format!("{ENV}=fix corrects it"),
        };
        let mut told = String::new();
        for c in self.message().chars() {
            match c {
                '\t' => told.push(c),
                c if c.is_control() => told.extend(c.escape_default()),
                c => told.push(c),
            }
        }
        format!("upstream defect {told} [{hint}]")
    }
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

/// FSL-11's notice for a run of the FSL program `tool` with `FSLOUTPUTTYPE` unset whose images
/// were written as `NIFTI_GZ` (the default; with `reproduce` the run does what FSL's does). The
/// one text both implementations print: the clean-room originals' (`larmorx_mri::hmc::image::
/// fsl11_notice` re-exports it) and the `larmorx-nc` replicas'. It says what FSL's `tool` does
/// with the variable unset ([`fsl11_what_fsl_does`]).
pub fn fsl11_notice(tool: &str) -> Notice {
    Notice::new(
        &FSL_11,
        UpstreamDefects::Fix,
        format!(
            "FSLOUTPUTTYPE is not set: the images are written as NIFTI_GZ (.nii.gz); {}",
            fsl11_what_fsl_does(tool)
        ),
    )
}

/// What FSL 6.0.7.23's `tool` does when `FSLOUTPUTTYPE` is not set (observed, black box:
/// `validation/investigations/easy-cli/fsl11_probe.py`): its programs stop with an error at
/// their first image (exit 1); `standard_space_roi`, a script, goes on after its steps stop
/// there and exits 0 without writing an image.
pub fn fsl11_what_fsl_does(tool: &str) -> String {
    match tool {
        "standard_space_roi" => "FSL's standard_space_roi writes no image (its steps stop with \
                                 an error at their first image) and exits 0"
            .to_owned(),
        _ => format!("FSL's {tool} stops with an error at its first image (exit 1)"),
    }
}

/// Adds `notice` to `notices` unless the same defect is already there (one notice per defect
/// and result).
pub fn push_once(notices: &mut Vec<Notice>, notice: Notice) {
    if !notices.iter().any(|n| n.defect.id == notice.defect.id) {
        notices.push(notice);
    }
}

/// The mode of one call and the notices it collects: what a tool with many code paths (an
/// ANTs program reading, converting and writing several images) passes along.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notices {
    mode: UpstreamDefects,
    list: Vec<Notice>,
}

impl Notices {
    pub fn new(mode: UpstreamDefects) -> Notices {
        Notices {
            mode,
            list: Vec::new(),
        }
    }

    /// The mode.
    pub fn mode(&self) -> UpstreamDefects {
        self.mode
    }

    /// Whether defects are corrected.
    pub fn fix(&self) -> bool {
        self.mode.fix()
    }

    /// Whether defects are reproduced.
    pub fn reproduce(&self) -> bool {
        self.mode.reproduce()
    }

    /// Notes that `defect` changed this result (or, reproduced, would have): one notice per
    /// defect, the first detail kept ([`push_once`]).
    pub fn add(&mut self, defect: &'static Defect, detail: impl Into<String>) {
        push_once(&mut self.list, Notice::new(defect, self.mode, detail));
    }

    /// Takes back every notice of `defect`: what it changed was undone by a later step.
    pub fn withdraw(&mut self, defect: &Defect) {
        self.list.retain(|n| n.defect.id != defect.id);
    }

    /// [`Notices::add`], in place of the defect's notice where there is one: a later detail that
    /// says more than the first.
    pub fn replace(&mut self, defect: &'static Defect, detail: impl Into<String>) {
        self.list.retain(|n| n.defect.id != defect.id);
        self.add(defect, detail);
    }

    /// Adds notices collected elsewhere (one per defect).
    pub fn extend(&mut self, notices: impl IntoIterator<Item = Notice>) {
        for n in notices {
            push_once(&mut self.list, n);
        }
    }

    /// The notices, in the order they were added.
    pub fn as_slice(&self) -> &[Notice] {
        &self.list
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Whether `defect` was noted.
    pub fn contains(&self, defect: &Defect) -> bool {
        self.list.iter().any(|n| n.defect.id == defect.id)
    }

    pub fn into_vec(self) -> Vec<Notice> {
        self.list
    }

    /// Prints each notice as the command lines do: `larmorx: <Notice::line>`.
    pub fn print(&self, err: &mut dyn std::io::Write) {
        for n in &self.list {
            let _ = writeln!(err, "larmorx: {}", n.line());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn modes() {
        for m in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            assert_eq!(UpstreamDefects::parse(m.name()), Some(m));
        }
        assert_eq!(UpstreamDefects::default(), UpstreamDefects::Fix);
        assert_eq!(UpstreamDefects::parse("Fix"), None);
        assert_eq!(UpstreamDefects::from_value(None), Ok(UpstreamDefects::Fix));
        assert_eq!(
            UpstreamDefects::from_value(Some(OsStr::new(""))),
            Ok(UpstreamDefects::Fix)
        );
        assert_eq!(
            UpstreamDefects::from_value(Some(OsStr::new("reproduce"))),
            Ok(UpstreamDefects::Reproduce)
        );
        let e = UpstreamDefects::from_value(Some(OsStr::new("faithful"))).unwrap_err();
        assert!(e.to_string().contains("LARMORX_UPSTREAM_DEFECTS"), "{e}");
    }

    #[test]
    fn the_registry_has_unique_well_formed_ids() {
        for (i, d) in DEFECTS.iter().enumerate() {
            let (family, number) = d.id.split_once('-').unwrap();
            assert!(family.chars().all(|c| c.is_ascii_uppercase()), "{}", d.id);
            // Two digits, three once a family passes 99 (ANTs, with Atropos),
            // four once it passes 999 (FreeSurfer's FS-1001 onwards).
            assert!((2..=4).contains(&number.len()), "{}", d.id);
            assert!(number.chars().all(|c| c.is_ascii_digit()), "{}", d.id);
            assert!(DEFECTS[..i].iter().all(|e| e.id != d.id), "{}", d.id);
            assert!(!d.what.ends_with('.'), "{}", d.id);
            assert_eq!(lookup(d.id), Some(*d));
        }
        assert!(lookup("NONE-01").is_none());
    }

    #[test]
    fn notice_lines() {
        let n = Notice::new(
            &FSL_01,
            UpstreamDefects::Fix,
            "volume 9 starts from volume 8",
        );
        assert_eq!(
            n.line(),
            "upstream defect FSL-01 (mcflirt) corrected: volume 9 starts from volume 8 \
             [LARMORX_UPSTREAM_DEFECTS=reproduce gives mcflirt's result]"
        );
        let r = Notice::new(&FSL_01, UpstreamDefects::Reproduce, "x");
        assert!(
            r.line()
                .ends_with("[LARMORX_UPSTREAM_DEFECTS=fix corrects it]")
        );
        let damaged = Notice::new(&FSL_01, UpstreamDefects::Fix, "a name of \n\u{1}\u{e9}");
        assert!(damaged.line().contains("a name of \\n\\u{1}\u{e9} ["));
        let mut all = vec![n.clone()];
        push_once(&mut all, r);
        assert_eq!(all, vec![n]);
    }

    /// A defect that neither mode corrects: one line for both, which promises no other result.
    #[test]
    fn a_kept_defect_says_so() {
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for detail in ["3 offsets", "3 offsets (kept)", "3 offsets: kept"] {
                let n = Notice::new(&FS_627, mode, detail);
                assert!(n.kept());
                assert_eq!(n.mode_name(), "kept");
                assert_eq!(n.detail_text(), "3 offsets");
                assert_eq!(
                    n.line(),
                    "upstream defect FS-627 (FreeSurfer) kept: 3 offsets [as the original]"
                );
            }
        }
        // a switch of the library that corrects one: the words of a correction
        let n = Notice::new(
            const { &FS_368.on_request() },
            UpstreamDefects::Fix,
            "restored (kept)",
        );
        assert!(!n.kept());
        assert_eq!(n.mode_name(), "fix");
        assert!(n.line().starts_with(
            "upstream defect FS-368 (FreeSurfer) corrected: restored (kept) [LARMORX_UPSTREAM_DEFECTS=reproduce gives "
        ));
        assert!(lookup("FS-368").is_some_and(|d| !d.fixed_by_default));
    }

    #[test]
    fn collected_notices() {
        let mut notices = Notices::new(UpstreamDefects::Reproduce);
        assert!(notices.reproduce() && !notices.fix() && notices.is_empty());
        notices.add(&ANTS_08, "first");
        notices.add(&ANTS_08, "second");
        notices.add(&ITK_02, "x");
        assert_eq!(notices.as_slice().len(), 2);
        assert_eq!(notices.as_slice()[0].detail, "first");
        assert_eq!(notices.as_slice()[0].mode, UpstreamDefects::Reproduce);
        assert!(notices.contains(&ITK_02) && !notices.contains(&ANTS_09));
        let mut printed = Vec::new();
        notices.print(&mut printed);
        let text = String::from_utf8(printed).unwrap();
        assert!(
            text.starts_with("larmorx: upstream defect ANTS-08 (ImageMath) reproduced: first"),
            "{text}"
        );
        assert_eq!(text.lines().count(), 2);
    }

    #[test]
    fn fsl11_says_what_fsl_does() {
        // FSL's programs stop at their first image; standard_space_roi's script goes on
        assert_eq!(
            fsl11_notice("fslmaths").line(),
            "upstream defect FSL-11 (FSL) corrected: FSLOUTPUTTYPE is not set: the images are \
             written as NIFTI_GZ (.nii.gz); FSL's fslmaths stops with an error at its first image \
             (exit 1) [LARMORX_UPSTREAM_DEFECTS=reproduce gives FSL's result]"
        );
        assert_eq!(
            fsl11_notice("standard_space_roi").line(),
            "upstream defect FSL-11 (FSL) corrected: FSLOUTPUTTYPE is not set: the images are \
             written as NIFTI_GZ (.nii.gz); FSL's standard_space_roi writes no image (its steps \
             stop with an error at their first image) and exits 0 \
             [LARMORX_UPSTREAM_DEFECTS=reproduce gives FSL's result]"
        );
    }
}
