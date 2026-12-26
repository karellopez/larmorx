// SPDX-License-Identifier: Apache-2.0
//! ImageMath's metrics between two images as they lie in space (ANTs v2.6.5,
//! `Examples/ImageMath_Templates.hxx`, `ImageMetrics`): `NeighborhoodCorrelation`,
//! `NormalizedCorrelation`, `Mattes` and `Demons`, on [`larmorx_registration::metric`]: the value
//! of ITK's image metrics v4 with identity transforms, in double over `float` images, the
//! moving image read linearly at the fixed image's voxels.

use std::sync::Arc;

use larmorx_core::IndexFloor;
use larmorx_image::FilterError;
use larmorx_registration::mask::Mask;
use larmorx_registration::metric::mattes::Mattes;
use larmorx_registration::metric::neighborhood_correlation::NeighborhoodCorrelation;
use larmorx_registration::metric::{ImageMetricv4, MetricImage, correlation, demons};
use larmorx_registration::transform::{Composite, Kind, LinearXfm, Xfm};
use larmorx_registration::{Image, ItkException};

use super::fields::space;
use crate::image::AntsImage;

/// Which metric.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    /// ANTs' `CC`: minus the mean local correlation in a window of this radius.
    Neighborhood { radius: usize },
    /// ITK's `CorrelationImageToImageMetricv4`: minus the correlation of the two images.
    Normalized,
    /// Mattes' mutual information (its negative) with this number of bins.
    Mattes { bins: usize },
    /// The mean squared difference (`DemonsImageToImageMetricv4`'s value).
    Demons,
}

/// The value of `metric` between `fixed` and `moving`, over the voxels whose points are inside
/// `mask`, and what ITK prints on standard error.
pub fn image_metric(
    fixed: &AntsImage<f32>,
    moving: &AntsImage<f32>,
    mask: Option<&AntsImage<u8>>,
    metric: Metric,
    floor: &IndexFloor,
    n_threads: usize,
) -> Result<(f32, Vec<String>), FilterError> {
    let run = match fixed.dim() {
        2 => image_metric_in::<2>,
        3 => image_metric_in::<3>,
        4 => image_metric_in::<4>,
        d => return Err(FilterError::Invalid(format!("{d} dimensions"))),
    };
    run(fixed, moving, mask, metric, floor, n_threads)
}

fn image_metric_in<const D: usize>(
    fixed: &AntsImage<f32>,
    moving: &AntsImage<f32>,
    mask: Option<&AntsImage<u8>>,
    metric: Metric,
    floor: &IndexFloor,
    n_threads: usize,
) -> Result<(f32, Vec<String>), FilterError> {
    let image = |i: &AntsImage<f32>| -> Result<Arc<Image<f32, D>>, FilterError> {
        Ok(Arc::new(Image::new(
            space::<D>(&i.geometry)?,
            i.data.clone(),
        )))
    };
    let (fixed, moving) = (image(fixed)?, image(moving)?);
    let mask = mask
        .map(|m| -> Result<Mask<D>, FilterError> {
            Ok(Mask::new(Image::new(
                space::<D>(&m.geometry)?,
                m.data.clone(),
            )))
        })
        .transpose()?;
    let m: ImageMetricv4<f64, D> = ImageMetricv4 {
        virtual_space: fixed.space.clone(),
        fixed: MetricImage::Float(fixed),
        moving: MetricImage::Float(moving),
        fixed_mask: mask.clone(),
        moving_mask: mask,
        fixed_transform: None,
        samples: None,
        fixed_gradient_image: None,
        moving_gradient_image: None,
        pixel_f32: true,
        // The demons metric takes a displacement field only.
        local_support: metric == Metric::Demons,
        outside: Default::default(),
        n_threads: Some(n_threads),
    };
    let identity = Composite::new(vec![Xfm::Linear(LinearXfm::<f64, D>::new(Kind::Affine))]);
    let mut warnings = Vec::new();
    let itk = |e: ItkException| FilterError::Invalid(e.description);
    let value = match metric {
        Metric::Neighborhood { radius } => {
            NeighborhoodCorrelation { radius }
                .evaluate(&m, &identity, false, floor)
                .map_err(itk)?
                .value
        }
        Metric::Normalized => {
            correlation::evaluate(&m, &identity, false, floor, &mut warnings)
                .map_err(itk)?
                .0
        }
        Metric::Mattes { bins } => {
            Mattes::initialize(bins, &m)
                .and_then(|mi| mi.evaluate(&m, &identity, false, floor, &mut warnings))
                .map_err(itk)?
                .0
        }
        Metric::Demons => {
            demons::evaluate(&m, &identity, false, floor)
                .map_err(itk)?
                .value
        }
    };
    Ok((value as f32, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_math::grids::default_geometry;
    use larmorx_core::UpstreamDefects;

    #[test]
    fn metrics_of_known_images() {
        let image = |f: &dyn Fn(usize) -> f32| AntsImage {
            data: (0..12 * 10 * 8).map(f).collect(),
            geometry: default_geometry(&[12, 10, 8]),
            meta: Default::default(),
        };
        let wave = |v: usize| ((v * 37) % 101) as f32;
        let a = image(&wave);
        let b = image(&|v| 3.0 * wave(v) + 2.0);
        let c = image(&|v| wave(v) + if v % 2 == 0 { 2.0 } else { -1.0 });
        let floor = IndexFloor::new(UpstreamDefects::Fix);
        let value = |x, y, m| image_metric(x, y, None, m, &floor, 2).unwrap().0;
        assert!((value(&a, &b, Metric::Normalized) + 1.0).abs() < 1e-6);
        assert!((value(&a, &b, Metric::Neighborhood { radius: 2 }) + 1.0).abs() < 1e-5);
        assert!((value(&a, &c, Metric::Demons) - 2.5).abs() < 1e-5);
        assert!(value(&a, &a, Metric::Mattes { bins: 16 }) < -1.0);
    }
}
