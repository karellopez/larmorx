// SPDX-License-Identifier: Apache-2.0
//! The Rust API of ImageMath's operations (ANTs v2.6.5, `Examples/ImageMath_Templates.hxx`),
//! one module per operation group. Each function reproduces the ANTs function it is named
//! after: voxel-wise operations work on voxel slices in Fortran order, spatial ones on a
//! [`larmorx_image::VolumeRef`] of the image's own dimensions. The command line
//! (`cli::image_math`) reads and writes the images around them.

pub mod arithmetic;
pub mod components;
pub mod confounds;
pub mod features;
pub mod fields;
pub mod filters;
pub mod fronts;
pub mod gaussian;
pub mod grids;
pub mod intensity;
pub mod labels;
pub mod matrices;
pub mod metrics;
pub mod morphology;
pub mod perfusion;
pub mod series;
pub mod tensors;
pub mod timing;
pub mod values;

pub use arithmetic::{Arithmetic, ArithmeticOutput, Operand, arithmetic, negative};
pub use components::{
    distance_map, extract_contours, largest_component, maurer_distance, x86_f32_to_u64,
};
pub use gaussian::{
    UnsharpMaskOptions, gradient_magnitude, laplacian, smooth_discrete, unsharp_mask,
};
pub use intensity::{
    Normalization, TruncateOptions, Truncated, normalize, replace_voxel_value, rescale,
    threshold_at_mean, truncate_image_intensity,
};
pub use morphology::{
    FillHolesError, Morphology, PadImageError, fill_holes, float_labels,
    grayscale_morphological_owned, morphological, pad_image, radius_from_f32,
};
