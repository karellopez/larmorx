// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations that make matrices of images, and the two that look at headers, on the
//! command line (`ImageMath_Templates.hxx`, ANTs v2.6.5); the computations are in
//! [`crate::image_math::matrices`].

use larmorx_core::defects;
use larmorx_image::itk_math::{almost_equal_f32, almost_equal_f64};

use super::labels::{read_at_indices, same_size};
use super::values::file_start;
use super::{Context, OpError, Operation};
use crate::cli::cstd::format_g;
use crate::image::AntsImage;
use crate::image_math::grids::default_geometry;
use crate::image_math::matrices::{self, matrix_text, voxel_names};

const ALL: &[usize] = &[2, 3, 4];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "ConvertImageSetToMatrix", dims: ALL, usage: "ConvertImageSetToMatrix rowcoloption Mask.nii *images.nii : the images' values in the mask, a row of voxels per image (1) or a column (0), as an image or a .csv file", run: run_matrix },
    Operation { name: "RandomlySampleImageSetToCSV", dims: ALL, usage: "RandomlySampleImageSetToCSV N_samples *images.nii : N random samples of each image, to a .csv file", run: run_samples },
    Operation { name: "ConvertImageSetToEigenvectors", dims: ALL, usage: "ConvertImageSetToEigenvectors N_Evecs Mask.nii *images.nii : for each label the images' means and the first eigenvectors between them, to .csv files", run: run_eigenvectors },
    Operation { name: "TimeSeriesRegionCorr", dims: &[2], usage: "TimeSeriesRegionCorr labels.nii timeSeries.nii {minimum-region-size=3} : the correlations of the regions' mean time courses", run: run_region_correlations },
    Operation { name: "TimeSeriesRegionSCCA", dims: &[2], usage: "TimeSeriesRegionSCCA labels.nii timeSeries.nii : for one region zeros; ANTs crashes for more (it asks for canonical correlations it never computes)", run: run_region_cca },
    Operation { name: "CompareHeadersAndImages", dims: ALL, usage: "CompareHeadersAndImages Image1 Image2 : Image2 with the errors of its header repaired by Image1's", run: run_compare_headers },
    Operation { name: "PH", dims: ALL, usage: "PH Image : Print Header", run: run_print_header },
];

/// Whether ANTs writes a table: `GetFilenameExtension`, from the first dot of the file's name, is
/// `.csv` (ANTS-170 where the name has another dot).
fn is_table(ctx: &mut Context<'_>, output: &str) -> bool {
    let name = &output[file_start(output)..];
    let ants = name.find('.').map(|p| &name[p..]) == Some(".csv");
    let own = name.ends_with(".csv");
    if ants != own {
        ctx.notices.add(
            &defects::ANTS_170,
            if ctx.fix() {
                "the output is a table; ANTs takes everything from the name's first dot for its extension"
            } else {
                "the output's extension is everything from the name's first dot, as in ANTs"
            },
        );
    }
    if ctx.fix() { own } else { ants }
}

/// A table of no value: ITK's writer throws, ANTs catches it and writes nothing.
fn empty_table(ctx: &Context<'_>) -> OpError {
    OpError::Reported {
        message: format!(
            "larmorx: ImageMath {}: no value to write (an empty mask, or no image)",
            ctx.op()
        ),
        to_stderr: true,
    }
}

/// `ConvertImageSetToMatrix`: `ImageMath d out ConvertImageSetToMatrix 0|1 mask images...`.
fn run_matrix(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let option = ctx.integer(4)?;
    let mask_name = ctx.required(5)?.to_owned();
    if option != 0 && option != 1 {
        return Err(OpError::crash(format!(
            "larmorx: ConvertImageSetToMatrix: the row or column option is 0 or 1, not {option} (ANTs writes outside its matrix)"
        )));
    }
    let mask: AntsImage<f32> = ctx.read(&mask_name)?;
    let voxels: Vec<usize> = (0..mask.len()).filter(|&v| mask.data[v] >= 0.5).collect();
    let size = mask.size().to_vec();
    let names = ctx.argv[6..].to_vec();
    let mut images: Vec<Vec<f32>> = Vec::with_capacity(names.len());
    for name in &names {
        let image: AntsImage<f32> = ctx.read(name)?;
        let image = read_at_indices(ctx, name, image, &size)?;
        images.push(voxels.iter().map(|&v| image.data[v]).collect());
    }
    if is_table(ctx, &output) {
        if voxels.is_empty() || images.is_empty() {
            return Err(empty_table(ctx));
        }
        let headers = voxel_names(voxels.len());
        let headers = Some(headers.as_slice());
        let text = if option == 0 {
            matrix_text(None, headers, (voxels.len(), images.len()), |r, c| {
                f64::from(images[c][r])
            })
        } else {
            matrix_text(headers, None, (images.len(), voxels.len()), |r, c| {
                f64::from(images[r][c])
            })
        };
        return ctx.write_text(&output, &text);
    }
    let (size, data) = if option == 0 {
        (
            [voxels.len(), images.len()],
            images.into_iter().flatten().collect(),
        )
    } else {
        let data = (0..voxels.len())
            .flat_map(|v| images.iter().map(move |i| i[v]))
            .collect();
        ([images.len(), voxels.len()], data)
    };
    let matrix = AntsImage {
        data,
        geometry: default_geometry(&size),
        meta: Default::default(),
    };
    ctx.write(&output, matrix)?;
    Ok(())
}

/// The seed of the operations that draw random voxels: ANTs takes it from the clock, so no two of
/// its runs agree; here the same every time, or `ANTS_RANDOM_SEED`.
pub(super) const SEED: i32 = 19_650_218;

/// `RandomlySampleImageSetToCSV`: `ImageMath d out.csv RandomlySampleImageSetToCSV n images...`.
fn run_samples(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let count = ctx.integer(4)? as u32 as usize;
    if !is_table(ctx, &output) {
        return Err(OpError::Reported {
            message: format!(
                "larmorx: RandomlySampleImageSetToCSV writes a .csv file only, not '{output}'"
            ),
            to_stderr: true,
        });
    }
    let names = ctx.argv[5..].to_vec();
    let mut rows: Vec<Vec<f32>> = Vec::with_capacity(names.len());
    for (k, name) in names.iter().enumerate() {
        let image: AntsImage<f32> = ctx.read(name)?;
        // Each image's generator has the next seed, as in ITK.
        let seed = ctx.seed.unwrap_or(SEED).wrapping_add(k as i32);
        let voxels = matrices::random_voxels(image.size(), count, seed);
        rows.push(voxels.iter().map(|&v| image.data[v]).collect());
    }
    if rows.is_empty() || count == 0 {
        return Err(empty_table(ctx));
    }
    let headers = voxel_names(count);
    let text = matrix_text(Some(&headers), None, (rows.len(), count), |r, c| {
        f64::from(rows[r][c])
    });
    ctx.write_text(&output, &text)
}

/// `ConvertImageSetToEigenvectors`: `ImageMath d prefix ConvertImageSetToEigenvectors n mask
/// images...`: `prefix` + `evecs_for_label1.csv` (the images' means, then the eigenvectors), and
/// `prefix` + `avg_for_labels.csv`.
///
/// **ANTS-231.** The two lines that size ANTs' matrix are commented out, so it writes outside an
/// empty one and crashes; and it writes the means one column too far. By default it does what its
/// help says.
fn run_eigenvectors(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let count = ctx.integer(4)? as u32 as usize;
    let mask_name = ctx.required(5)?.to_owned();
    let mask: AntsImage<f32> = ctx.read(&mask_name)?;
    let mut largest = 0u64;
    for &v in &mask.data {
        if v > largest as f32 {
            largest = v as u64;
        }
    }
    if largest == 0 {
        return Err(OpError::crash(
            "larmorx: ConvertImageSetToEigenvectors: no label above 0 in the mask (ANTs aborts here)",
        ));
    }
    if !ctx.fix() {
        ctx.notices.add(
            &defects::ANTS_231,
            "ConvertImageSetToEigenvectors crashes in ANTs, and is an error here",
        );
        return Err(OpError::crash(
            "larmorx: ConvertImageSetToEigenvectors: ANTs writes outside its matrix and crashes (ANTS-231)",
        ));
    }
    let size = mask.size().to_vec();
    let names = ctx.argv[6..].to_vec();
    if count > names.len() {
        return Err(OpError::crash(format!(
            "larmorx: ConvertImageSetToEigenvectors: {count} eigenvectors of {} images",
            names.len()
        )));
    }
    let mut images: Vec<AntsImage<f32>> = Vec::with_capacity(names.len());
    for name in &names {
        let image: AntsImage<f32> = ctx.read(name)?;
        same_size(ctx, name, image.size(), &size)?;
        images.push(image);
    }
    ctx.notices.add(
        &defects::ANTS_231,
        "ConvertImageSetToEigenvectors computes what its help says; ANTs crashes",
    );
    let mut means: Vec<Vec<f64>> = Vec::new();
    for label in 1..=largest {
        let voxels: Vec<usize> = (0..mask.len())
            .filter(|&v| almost_equal_f32(mask.data[v], label as f32))
            .collect();
        if voxels.is_empty() {
            means.push(vec![0.0; images.len()]);
            continue;
        }
        let values: Vec<Vec<f64>> = images
            .iter()
            .map(|i| voxels.iter().map(|&v| f64::from(i.data[v])).collect())
            .collect();
        let l = matrices::label_vectors(&values, count);
        for (k, e) in l.explained.iter().enumerate() {
            let _ = writeln!(ctx.out, " variance-explained-eval {k} = {}", format_g(*e));
        }
        let text = matrix_text(None, None, (images.len(), count + 1), |r, c| {
            if c == 0 {
                l.mean[r]
            } else {
                l.vectors[c - 1][r]
            }
        });
        ctx.write_text(&format!("{output}evecs_for_label{label}.csv"), &text)?;
        means.push(l.mean);
    }
    let text = matrix_text(None, None, (images.len(), means.len()), |r, c| means[c][r]);
    ctx.write_text(&format!("{output}avg_for_labels.csv"), &text)
}

/// `TimeSeriesRegionCorr`: `ImageMath 2 out TimeSeriesRegionCorr labels series [smallest=3]`: the
/// labels are the first row of a 2D image, the series one row (time along x) per voxel.
fn run_region_correlations(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 6 {
        return Err(ctx.too_few("a label image and a time series"));
    }
    let output = ctx.output().to_owned();
    let (labels_name, series_name) = (ctx.argv[4].clone(), ctx.argv[5].clone());
    let smallest = ctx.integer_or(6, 3)? as u32;
    let labels: AntsImage<u32> = ctx.read(&labels_name)?;
    let series: AntsImage<f32> = ctx.read(&series_name)?;
    let voxels = labels.size()[0];
    let (times, rows) = (series.size()[0], series.size()[1]);
    // The largest label anywhere in the image sizes ANTs' matrix; the first row's are counted.
    let largest = labels.data.iter().copied().max().unwrap_or(0) as usize;
    if voxels > rows && labels.data[rows..voxels].iter().any(|&l| l > 0) {
        return Err(OpError::crash(format!(
            "larmorx: TimeSeriesRegionCorr: {voxels} labelled voxels and a series of {rows} rows (ANTs reads outside the series)"
        )));
    }
    if largest == 0 {
        return Err(OpError::crash(
            "larmorx: TimeSeriesRegionCorr: no label above 0 (ANTs aborts: an image of no voxel)",
        ));
    }
    let first = &labels.data[..voxels.min(rows)];
    let (regions, matrix) = matrices::region_correlations(&series.data, times, first, smallest);
    let mut data = vec![-1.0f32; largest * largest];
    for (i, row) in matrix.chunks(regions.max(1)).enumerate() {
        data[i * largest..i * largest + row.len()].copy_from_slice(row);
    }
    let out = AntsImage {
        data,
        geometry: default_geometry(&[largest, largest]),
        meta: Default::default(),
    };
    ctx.write(&output, out)?;
    Ok(())
}

/// `TimeSeriesRegionSCCA`: `ImageMath 2 out TimeSeriesRegionSCCA labels series`.
///
/// ANTs asks for the canonical correlations of each pair of regions and never computes them, so it
/// reads an empty vector and crashes; without a pair it writes a matrix of zeros. Its help does not
/// name the operation, and its settings (a sparsity of 1, 20 iterations, no regularisation given)
/// do not say what the result should be: with more voxels than time points every canonical
/// correlation is 1. So a pair is an error here (rule B).
fn run_region_cca(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 6 {
        return Err(ctx.too_few("a label image and a time series"));
    }
    let output = ctx.output().to_owned();
    let (labels_name, series_name) = (ctx.argv[4].clone(), ctx.argv[5].clone());
    let labels: AntsImage<u32> = ctx.read(&labels_name)?;
    let _series: AntsImage<f32> = ctx.read(&series_name)?;
    let largest = labels.data.iter().copied().max().unwrap_or(0) as usize;
    if largest == 0 {
        return Err(OpError::crash(
            "larmorx: TimeSeriesRegionSCCA: no label above 0 (ANTs aborts: an image of no voxel)",
        ));
    }
    let mut regions: Vec<u32> = labels.data[..labels.size()[0]].to_vec();
    regions.retain(|&l| l > 0);
    regions.sort_unstable();
    regions.dedup();
    if regions.len() > 1 {
        return Err(OpError::crash(format!(
            "larmorx: TimeSeriesRegionSCCA: {} regions: ANTs crashes here (it never computes the canonical correlations it reads)",
            regions.len()
        )));
    }
    let out = AntsImage {
        data: vec![0.0f32; largest * largest],
        geometry: default_geometry(&[largest, largest]),
        meta: Default::default(),
    };
    ctx.write(&output, out)?;
    Ok(())
}

/// `CompareHeadersAndImages`: `ImageMath d out CompareHeadersAndImages image1 image2`: the second
/// image, the signs of its origin made the first's where they differ, and with the first's
/// direction where the two are far apart; its values that are not finite 0 if the images have one
/// size.
fn run_compare_headers(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let (fn1, fn2) = (
        ctx.required(4)?.to_owned(),
        ctx.arg(5).unwrap_or("").to_owned(),
    );
    let mut second: AntsImage<f32> = ctx.read(&fn2)?;
    let first: AntsImage<f32> = ctx.read(&fn1)?;
    let (a, b) = (&first.geometry, &mut second.geometry);
    let mut apart = 0.0f32;
    for (x, y) in a
        .direction
        .iter()
        .flatten()
        .zip(b.direction.iter().flatten())
    {
        let d = (x - y) as f32;
        apart += d * d;
    }
    if a.size == b.size {
        for v in &mut second.data {
            if !v.is_finite() {
                *v = 0.0;
            }
        }
    }
    let wrong_sign = |x: f64, y: f64| (x > 0.0 && y <= 0.0) || (x < 0.0 && y >= 0.0);
    if a.origin
        .iter()
        .zip(&b.origin)
        .any(|(&x, &y)| wrong_sign(x, y))
    {
        for (&x, y) in a.origin.iter().zip(&mut b.origin) {
            if (x > 0.0 && *y < 0.0) || (x < 0.0 && *y > 0.0) {
                *y *= -1.0;
            } else if x != 0.0 && almost_equal_f64(*y, 0.0) {
                *y = x;
            }
        }
    }
    if f64::from(apart.sqrt()) >= 0.7 {
        b.direction.clone_from(&a.direction);
    }
    ctx.write(&output, second)?;
    Ok(())
}

/// `PH`: `ImageMath d any PH image`: the image's header, printed.
///
/// **ANTS-230.** The lines that print are commented out: ANTs reads the image and says nothing. By
/// default they are printed as written there.
fn run_print_header(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let name = ctx.required(4)?.to_owned();
    let Some(image) = ctx.try_read::<f32>(&name)? else {
        return Err(OpError::Reported {
            message: format!("larmorx: PH: cannot read image '{name}'"),
            to_stderr: true,
        });
    };
    if !ctx.fix() {
        ctx.notices
            .add(&defects::ANTS_230, "PH prints nothing, as in ANTs");
        return Ok(());
    }
    ctx.notices.add(
        &defects::ANTS_230,
        "PH prints the image's spacing, origin, direction and size; ANTs prints nothing",
    );
    let g = &image.geometry;
    let list = |v: &[f64]| {
        let v: Vec<String> = v.iter().map(|&x| format_g(x)).collect();
        format!("[{}]", v.join(", "))
    };
    let _ = writeln!(ctx.out, " Spacing {}", list(&g.spacing));
    let _ = writeln!(ctx.out, " Origin {}", list(&g.origin));
    let _ = writeln!(ctx.out, " Direction ");
    for row in &g.direction {
        let row: Vec<String> = row.iter().map(|&x| format_g(x)).collect();
        let _ = writeln!(ctx.out, "{}", row.join(" "));
    }
    let size: Vec<f64> = g.size.iter().map(|&n| n as f64).collect();
    let _ = writeln!(ctx.out, "\n Size \n{}", list(&size));
    Ok(())
}
