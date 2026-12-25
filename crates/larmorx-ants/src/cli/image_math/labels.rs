// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on label images on the command line (`ImageMath_Templates.hxx`, ANTs
//! v2.6.5); the computations are in [`crate::image_math::labels`].

use larmorx_core::defects::{self, UpstreamDefects};

use super::values::{file_start, split_name};
use super::{Context, OpError, Operation};
use crate::cli::cstd::{atof, format_g, format_g_precision};
use crate::image::AntsImage;
use crate::image_math::confounds::invalid_nan;
use crate::image_math::grids::{self, gathered, offsets_at};
use crate::image_math::labels;

const ALL: &[usize] = &[2, 3, 4];
const FLAT: &[usize] = &[2, 3];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "LabelStats", dims: ALL, usage: "LabelStats labelimage.ext valueimage.nii : volumes and masses of the labels, to a text file", run: run_label_stats },
    Operation { name: "ROIStatistics", dims: ALL, usage: "ROIStatistics LabelNames.txt labelimage.ext valueimage.nii : positions, cluster sizes and masses of the named labels, to a text file", run: run_roi_statistics },
    Operation { name: "LabelThickness", dims: ALL, usage: "LabelThickness ImageIn : each label's thickness, twice its volume over its surface", run: run_thickness },
    Operation { name: "LabelSurfaceArea", dims: ALL, usage: "LabelSurfaceArea ImageIn {MaxRad-Default=1} : a local area of the labels in each voxel", run: run_surface_area },
    Operation { name: "DiceAndMinDistSum", dims: ALL, usage: "DiceAndMinDistSum LabelImage1.ext LabelImage2.ext OptionalDistImage : the labels' overlaps (and distances), to a text log, a .csv and images", run: run_overlaps },
    Operation { name: "RemoveLabelInterfaces", dims: ALL, usage: "RemoveLabelInterfaces ImageIn : 0 where two labels touch", run: run_remove_interfaces },
    Operation { name: "EnumerateLabelInterfaces", dims: ALL, usage: "EnumerateLabelInterfaces ImageIn ColoredImageOutname NeighborFractionToIgnore : the interfaces between the labels, numbered", run: run_enumerate_interfaces },
    Operation { name: "ClusterThresholdVariate", dims: ALL, usage: "ClusterThresholdVariate image mask MinClusterSize : without the clusters smaller than that", run: run_cluster_threshold },
    Operation { name: "STAPLE", dims: FLAT, usage: "STAPLE confidence-weighting LabelImages* : the probability of each label (an image each) by STAPLE", run: run_staple },
    Operation { name: "CorrelationVoting", dims: ALL, usage: "CorrelationVoting Template.ext IntensityImages* LabelImages* {Optional-Radius=5} : the label with the largest local correlation weights", run: run_correlation_voting },
    Operation { name: "Check3TissueLabeling", dims: FLAT, usage: "Check3TissueLabeling priorWarped1 priorWarped2 priorWarped3 posteriorWarped1 posteriorWarped2 posteriorWarped3 : renames the labels 1, 2 and 3 of the output image, and its posteriors, as the priors have them", run: run_check_tissues },
    Operation { name: "PureTissueN4WeightMask", dims: ALL, usage: "PureTissueN4WeightMask probImage1 probImage2 ... probImageN : where one tissue alone is probable", run: run_pure_tissue },
];

/// `data` in the image an operation read from `image`'s file and writes over: with the file's texts,
/// unlike an image it makes ([`AntsImage::derived`]).
fn read_again(image: &AntsImage<f32>, data: Vec<f32>) -> AntsImage<f32> {
    AntsImage {
        data,
        geometry: image.geometry.clone(),
        meta: image.meta.clone(),
    }
}

/// Images an operation compares voxel by voxel: ANTs reads the others at the first one's indices,
/// so another size is a shifted reading or one outside the image (ANTS-07): an error in both modes.
/// Where the reading can be reproduced: [`read_at_indices`], [`other_size`].
pub(super) fn same_size(
    ctx: &mut Context<'_>,
    name: &str,
    size: &[usize],
    first: &[usize],
) -> Result<(), OpError> {
    if size == first {
        return Ok(());
    }
    let sizes = format!("'{name}' is {size:?}, the first image {first:?}");
    ctx.notices.add(
        &defects::ANTS_07,
        format!("{sizes}: an error; ANTs reads it at the other's indices, or outside its voxels"),
    );
    not_the_same(ctx, &sizes)
}

fn not_the_same(ctx: &Context<'_>, sizes: &str) -> Result<(), OpError> {
    Err(OpError::crash(format!(
        "larmorx: ImageMath {}: {sizes}: not the same grid (ANTS-07)",
        ctx.op()
    )))
}

/// An image that ANTs reads at the voxel indices of another, of size `first`: whether its size is
/// another. That is an error by default; when reproducing, the notice says how many of the reads lie
/// beyond the image's memory, where the values here are 0 and ANTs' whatever it finds.
pub(super) fn other_size(
    ctx: &mut Context<'_>,
    name: &str,
    size: &[usize],
    first: &[usize],
) -> Result<bool, OpError> {
    if size == first {
        return Ok(false);
    }
    if ctx.fix() {
        same_size(ctx, name, size, first)?;
    }
    let n: usize = size.iter().product();
    let beyond = offsets_at(size, first).filter(|&at| at >= n).count();
    let detail = format!(
        "'{name}' is {size:?} and is read at the indices of an image of {first:?}, as in ANTs; {beyond} of these reads lie beyond its memory: there 0, in ANTs whatever it finds"
    );
    // Of several images, one read beyond its memory is the one to tell of.
    if beyond > 0 {
        ctx.notices.replace(&defects::ANTS_07, detail);
    } else {
        ctx.notices.add(&defects::ANTS_07, detail);
    }
    Ok(true)
}

/// The image as [`other_size`] says ANTs reads it.
pub(super) fn read_at_indices<T: Copy + Default>(
    ctx: &mut Context<'_>,
    name: &str,
    image: AntsImage<T>,
    first: &[usize],
) -> Result<AntsImage<T>, OpError> {
    if !other_size(ctx, name, image.size(), first)? {
        return Ok(image);
    }
    let mut geometry = image.geometry.clone();
    geometry.size = first.to_vec();
    Ok(AntsImage {
        data: gathered(&image.data, image.size(), first).0,
        geometry,
        meta: image.meta,
    })
}

/// `LabelStats`: `ImageMath d out.txt LabelStats labels [values]`.
fn run_label_stats(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let values: Option<AntsImage<f32>> = match ctx.arg(5).map(str::to_owned) {
        Some(name) => {
            let size = image.size().to_vec();
            match ctx.read_long(&name)? {
                Some(v) => Some(read_at_indices(ctx, &name, v, &size)?),
                None => None,
            }
        }
        None => None,
    };
    let mode = ctx.notices.mode();
    let v = values.as_ref().map(|v| v.data.as_slice());
    let [double, single] = labels::label_stats(&image.data, v, &image.geometry);
    let (rows, other) = if mode.fix() {
        (double, single)
    } else {
        (single, double)
    };
    let shown = |r: &labels::LabelRow| [r.mass, r.volume, r.count].map(|v| format_g(f64::from(v)));
    let changed = rows
        .iter()
        .zip(&other)
        .filter(|(a, b)| shown(a) != shown(b))
        .count();
    if changed > 0 {
        ctx.notices.add(
            &defects::ANTS_206,
            if mode.fix() {
                format!(
                    "{changed} labels' sums are in double precision; ANTs' lose digits in single"
                )
            } else {
                format!("{changed} labels' sums lose digits in single precision, as in ANTs")
            },
        );
    }
    let mut text = String::from("x,y,z,t,label,mass,volume,count\n");
    for r in &rows {
        let mut fields: Vec<f64> = r.center.clone();
        fields.resize(4, 0.0);
        fields.extend([r.label, r.mass, r.volume, r.count].map(f64::from));
        let line: Vec<String> = fields.into_iter().map(format_g).collect();
        text.push_str(&line.join(","));
        text.push('\n');
    }
    ctx.write_text(&output, &text)
}

pub(super) fn other(mode: UpstreamDefects) -> UpstreamDefects {
    if mode.fix() {
        UpstreamDefects::Reproduce
    } else {
        UpstreamDefects::Fix
    }
}

/// `ROIStatistics`: `ImageMath d out.csv ROIStatistics names.txt labels [values ...]`.
fn run_roi_statistics(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 6 {
        let _ = writeln!(
            ctx.out,
            " not enough parameters --- usage example 1 :\nImageMath ImageMath  3 output.csv ROIStatistics roinames.txt LabelImage.nii.gz ValueImage.nii.gz  "
        );
        return Err(OpError::crash(
            "larmorx: ROIStatistics needs a file of names and a label image (ANTs aborts here)",
        ));
    }
    let output = ctx.output().to_owned();
    let list = ctx.required(4)?.to_owned();
    // `file >> word`: the words of the file; none when there is no such file.
    let names: Vec<String> = ctx
        .store
        .load_text(&list)
        .map(|t| t.split_ascii_whitespace().map(str::to_owned).collect())
        .unwrap_or_default();
    let fn1 = ctx.required(5)?.to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let mut values: Option<AntsImage<f32>> = None;
    for i in 6..ctx.argc().min(10) {
        let name = ctx.required(i)?.to_owned();
        let v = ctx.read_long(&name)?;
        // ANTs reads three more images and uses none of them. The first is interpolated at the
        // positions of the labels' voxels: its grid may be another.
        if i == 6 {
            values = v;
        }
    }
    let v = values.as_ref().unwrap_or(&image);
    let run = |mode| {
        labels::roi_statistics(
            &image.data,
            &v.data,
            &image.geometry,
            &v.geometry,
            names.len(),
            mode,
        )
    };
    let mode = ctx.notices.mode();
    let rows = run(mode)?;
    let ants = run(other(mode))?;
    let shown = |r: &labels::RoiRow| [format_g(r.size), format_g(r.mass)];
    let changed = rows
        .iter()
        .zip(&ants)
        .filter(|(a, b)| shown(a) != shown(b))
        .count();
    if changed > 0 {
        ctx.notices.add(
            &defects::ANTS_213,
            if mode.fix() {
                format!("{changed} regions count and sum their own voxels' values; ANTs mixes in a millionth of the neighbours', so voxels of 0 count too")
            } else {
                format!("{changed} regions' voxels take a millionth of their neighbours' values, and those of 0 count too, as in ANTs")
            },
        );
    }
    let mut text = String::from("ROIName,ROINumber,ClusterSize,Mass,Mean,comX,comY,comZ,comT\n");
    for (k, (r, name)) in rows.iter().zip(&names).enumerate() {
        let mean = if r.size == 0.0 {
            invalid_nan()
        } else {
            r.mass / r.size
        };
        let mut fields = vec![r.size, r.mass, mean];
        fields.extend(&r.center);
        fields.resize(7, 0.0);
        let line: Vec<String> = fields.into_iter().map(format_g).collect();
        text.push_str(&format!("{name},{},{}\n", k + 1, line.join(",")));
    }
    ctx.write_text(&output, &text)
}

/// `LabelThickness`: `ImageMath d out LabelThickness labels`.
fn run_thickness(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let mode = ctx.notices.mode();
    let (data, notices) = labels::thickness(image.view(), ctx.n_threads, mode)?;
    let (ants, _) = labels::thickness(image.view(), ctx.n_threads, other(mode))?;
    ctx.notices.extend(notices);
    if data != ants {
        ctx.notices.add(
            &defects::ANTS_207,
            if mode.fix() {
                "each label has its own border voxels, and the voxel's size is the root of its volume for the image's dimensions; ANTs counts some for another label and takes the power 0.3333"
            } else {
                "border voxels where two labels touch count for another label, and the voxel's size is its volume to the power 0.3333, as in ANTs"
            },
        );
    }
    ctx.write(&output, image.derived(data))?;
    Ok(())
}

/// `LabelSurfaceArea`: `ImageMath d out LabelSurfaceArea labels [radius=1]`.
fn run_surface_area(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let radius = ctx.integer_or(5, 1)?;
    if !(1..=50).contains(&radius) {
        return Err(OpError::crash(format!(
            "larmorx: LabelSurfaceArea: a radius of {radius} (1 to 50; ANTs divides by 0 or runs out of memory)"
        )));
    }
    let data = labels::surface_area(image.view(), radius as usize, ctx.n_threads)?;
    ctx.write(&output, image.derived(data))?;
    Ok(())
}

/// `DiceAndMinDistSum`: `ImageMath d out DiceAndMinDistSum labels1 labels2 [distances]`: writes
/// the log `out`, the table `out.csv`, and the values as square images `<prefix>mds.nii.gz` and
/// `<prefix>dice.nii.gz` (the prefix is the name up to its last dot).
fn run_overlaps(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let names = [ctx.required(4)?.to_owned(), ctx.required(5)?.to_owned()];
    let first: AntsImage<f32> = ctx.read(&names[0])?;
    let second: AntsImage<f32> = ctx.read_long_required(&names[1])?;
    let size = first.size().to_vec();
    same_size(ctx, &names[1], second.size(), &size)?;
    let distances = ctx
        .arg(6)
        .map(str::to_owned)
        .filter(|n| n.len() > 3 || (ctx.fix() && !n.is_empty()));
    let mode = ctx.notices.mode();
    let far = distances.is_some();
    let (rows, surface) = labels::overlaps(first.view(), &second.data, far, ctx.n_threads, mode)?;
    let count = |l: f32| {
        let of = |d: &[f32]| d.iter().filter(|&&v| v == l).count() as u64;
        of(&first.data).max(of(&second.data))
    };
    if first.data.len() as u64 > labels::FLOAT_COUNT
        && rows.iter().any(|r| count(r.label) > labels::FLOAT_COUNT)
    {
        ctx.notices.add(
            &defects::ANTS_206,
            if mode.fix() {
                "labels of more than 2^24 voxels are counted; ANTs' counts stop there"
            } else {
                "the counts of labels of more than 2^24 voxels stop there, as in ANTs"
            },
        );
    }
    if let (Some(name), Some(surface), false) = (&distances, surface, rows.is_empty()) {
        ctx.write(name, read_again(&first, surface))?;
    }
    if !rows.is_empty() {
        let mut csv = String::from(if far {
            "Label Name,Min_Distance,Dice\n"
        } else {
            "Label Name,Dice,RO,Percent_of_Region_1_In_Overlap,Percent_of_Region_2_In_Overlap\n"
        });
        for r in &rows {
            let fields = if far {
                vec![r.distance, r.dice]
            } else {
                vec![r.dice, r.union, r.of_first, r.of_second]
            };
            let fields: Vec<String> = fields.iter().map(|&v| format_g_precision(v, 15)).collect();
            csv.push_str(&format!(
                "Label_{},{}\n",
                two_digits(r.label as i32),
                fields.join(",")
            ));
        }
        ctx.write_text(&format!("{output}.csv"), &csv)?;
    }
    let mean = |f: fn(&labels::Overlap) -> f64| {
        let sum = rows.iter().fold(0.0f32, |s, r| s + f(r) as f32);
        format_g(f64::from(sum / rows.len().max(1) as f32))
    };
    let dice = mean(|r| r.dice);
    let log = if far {
        format!(
            " AvgMinDist  : {} AvgDice  : {dice} AvgRO  : {}\n",
            mean(|r| r.distance),
            mean(|r| r.union)
        )
    } else {
        format!(" AvgDice  : {dice}\n")
    };
    ctx.write_text(&output, &log)?;
    let side = ((rows.len() as f32).sqrt() + 1.0) as usize;
    let prefix = output
        .rfind('.')
        .map_or(output.as_str(), |i| &output[..i])
        .to_owned();
    for (end, value) in [
        ("mds", (|r| r.distance) as fn(&labels::Overlap) -> f64),
        ("dice", |r| r.dice),
    ] {
        let mut data = vec![0.0f32; side * side];
        for (o, r) in data.iter_mut().zip(&rows) {
            *o = value(r) as f32;
        }
        let image = AntsImage {
            data,
            geometry: grids::default_geometry(&[side, side]),
            meta: Default::default(),
        };
        ctx.write(&format!("{prefix}{end}.nii.gz"), image)?;
    }
    Ok(())
}

/// `%.2d`.
fn two_digits(v: i32) -> String {
    let digits = format!("{:02}", v.unsigned_abs());
    if v < 0 { format!("-{digits}") } else { digits }
}

/// `RemoveLabelInterfaces`: `ImageMath d out RemoveLabelInterfaces labels`.
fn run_remove_interfaces(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let mode = ctx.notices.mode();
    let (data, differ) = labels::remove_interfaces(&image.data, image.size(), ctx.n_threads, mode)?;
    if differ {
        ctx.notices.add(
            &defects::ANTS_208,
            if mode.fix() {
                "both sides of an interface are removed; ANTs removes the one it meets first"
            } else {
                "only the side of an interface met first is removed, as in ANTs"
            },
        );
    }
    ctx.write(&output, read_again(&image, data))?;
    Ok(())
}

/// Labels an operation takes as indices: ANTs reads outside its memory for the others.
fn check_labels(ctx: &Context<'_>, name: &str, labels: &[f32]) -> Result<(), OpError> {
    if labels.iter().all(|&l| l > -1.0 && l < 65_536.0) {
        return Ok(());
    }
    Err(OpError::crash(format!(
        "larmorx: ImageMath {}: '{name}' has labels below 0 or above 65535 (ANTs reads outside its memory)",
        ctx.op()
    )))
}

/// `EnumerateLabelInterfaces`: `ImageMath d out EnumerateLabelInterfaces labels [colors]
/// [fraction=0.1]`: also writes the interfaces' shares to `face<out>`.
fn run_enumerate_interfaces(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let colors = ctx.arg(5).map(str::to_owned);
    let fraction = ctx.arg(6).map_or(0.1f32, |s| atof(s) as f32);
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    check_labels(ctx, &fn1, &image.data)?;
    let out = labels::enumerate_interfaces(&image.data, image.size(), fraction);
    ctx.write(&output, read_again(&image, out.pairs))?;
    let start = file_start(&output);
    let mut face = format!("{}face{}", &output[..start], &output[start..]);
    if start > 0 {
        if ctx.fix() {
            ctx.notices.add(
                &defects::ANTS_211,
                format!("the interfaces' shares are written to '{face}'; ANTs puts 'face' before the folder's name and aborts"),
            );
        } else {
            face = format!("face{output}");
            ctx.notices.add(
                &defects::ANTS_211,
                format!("the interfaces' shares go to '{face}', as in ANTs"),
            );
            let folder = &face[..file_start(&face)];
            if !std::path::Path::new(folder).is_dir() {
                return Err(OpError::crash(format!(
                    "larmorx: EnumerateLabelInterfaces: there is no folder '{folder}' (ANTs aborts here: 'face' stands before the folder's name, ANTS-211)"
                )));
            }
        }
    }
    let mut geometry = grids::default_geometry(&[out.n, out.n]);
    geometry.origin = vec![((out.n - 1) / 2) as f64; 2];
    ctx.write(
        &face,
        AntsImage {
            data: out.shares,
            geometry,
            meta: Default::default(),
        },
    )?;
    if let Some(name) = colors.filter(|n| n.len() > 3 || ctx.fix()) {
        ctx.write_if_long(&name, read_again(&image, out.colors))?;
    }
    Ok(())
}

/// `ClusterThresholdVariate`: `ImageMath d out ClusterThresholdVariate image mask [size=50]`.
fn run_cluster_threshold(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let names = [ctx.required(4)?.to_owned(), ctx.required(5)?.to_owned()];
    let smallest = ctx.integer_or(6, 50)? as u32;
    let image: AntsImage<f32> = ctx.read(&names[0])?;
    let mask: AntsImage<f32> = ctx.read(&names[1])?;
    let size = image.size().to_vec();
    let mask_size = mask.size().to_vec();
    // ANTs walks over the mask and reads (and writes) the image at its indices.
    other_size(ctx, &names[1], &size, &mask_size)?;
    let run = |mode| {
        let mask = (mask.data.as_slice(), mask_size.as_slice());
        labels::cluster_threshold(&image.data, &size, mask, smallest, ctx.n_threads, mode)
    };
    let mode = ctx.notices.mode();
    let data = run(mode)?;
    let none = mask.data.first().is_some_and(|v| v.is_nan() || *v < 0.0);
    if data == run(other(mode))? {
    } else if none {
        ctx.notices.add(
            &defects::ANTS_236,
            if mode.fix() {
                "the clusters are removed where the mask is above 0; ANTs looks at the mask's first voxel, which is below 0, and removes none"
            } else {
                "no cluster is removed, as the mask's first voxel is below 0, as in ANTs"
            },
        );
    } else {
        ctx.notices.add(
            &defects::ANTS_210,
            if mode.fix() {
                format!("clusters of {smallest} voxels stay; ANTs removes them too")
            } else {
                format!("clusters of {smallest} voxels, the smallest size asked for, are removed too, as in ANTs")
            },
        );
    }
    ctx.write_if_long(&output, read_again(&image, data))?;
    Ok(())
}

/// `STAPLE`: `ImageMath d out.nii.gz STAPLE confidence labels...`: writes `out0001.nii.gz` and so
/// on, one image per label.
fn run_staple(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let Some((stem, extension)) = split_name(ctx, &output) else {
        return Err(super::series::no_extension("STAPLE", &output));
    };
    let confidence = f64::from(ctx.number(4)? as f32);
    let names: Vec<String> = ctx.argv.get(5..).unwrap_or_default().to_vec();
    let mut images: Vec<AntsImage<i32>> = Vec::with_capacity(names.len());
    for name in &names {
        images.push(ctx.read(name)?);
    }
    let largest = images
        .iter()
        .flat_map(|i| i.data.iter().copied())
        .max()
        .unwrap_or(0);
    if largest <= 0 {
        return Ok(()); // no label: nothing to write, in ANTs too
    }
    for (name, i) in names.iter().zip(&images) {
        if i.size() != images[0].size() {
            return Err(OpError::crash(format!(
                "larmorx: STAPLE: '{name}' is {:?}, the first image {:?}: not the same size (ANTs aborts)",
                i.size(),
                images[0].size()
            )));
        }
    }
    let data: Vec<&[i32]> = images.iter().map(|i| i.data.as_slice()).collect();
    let mode = ctx.notices.mode();
    for label in 1..=largest {
        let w = labels::staple(&data, label, confidence, ctx.n_threads, mode)?;
        let drawn = data
            .iter()
            .flat_map(|d| d.iter())
            .filter(|&&l| l == label)
            .count();
        if drawn == 0 || drawn == data.len() * data[0].len() {
            ctx.notices.add(
                &defects::ANTS_195,
                if mode.fix() {
                    format!("label {label}, in no voxel or in all, has the probability 0 or 1; ANTs writes NaN")
                } else {
                    format!("label {label}, in no voxel or in all, makes NaN, as in ANTs")
                },
            );
        }
        ctx.write(
            &format!("{stem}{label:04}{extension}"),
            images[0].derived(w),
        )?;
    }
    Ok(())
}

/// `CorrelationVoting`: `ImageMath d out CorrelationVoting target images... labels... [radius=5]`.
fn run_correlation_voting(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 6 {
        return Err(ctx.too_few("a target image, images and their labels"));
    }
    let output = ctx.output().to_owned();
    let n = (ctx.argc() - 5) / 2;
    let radius = ctx.integer_or(5 + 2 * n, 5)?;
    if n == 0 || !(0..=50).contains(&radius) {
        return Err(OpError::crash(format!(
            "larmorx: CorrelationVoting: {n} images and a radius of {radius} (ANTs crashes or runs out of memory)"
        )));
    }
    let names: Vec<String> = ctx.argv[4..5 + 2 * n].to_vec();
    let target: AntsImage<f32> = ctx.read(&names[0])?;
    let size = target.size().to_vec();
    let mut images: Vec<AntsImage<f32>> = Vec::with_capacity(n);
    let mut apart = false;
    for name in &names[1..=n] {
        let i: AntsImage<f32> = ctx.read(name)?;
        apart |= other_size(ctx, name, i.size(), &size)?;
        images.push(i);
    }
    // The voxels voted on are the first image's.
    let voted = images[0].size().to_vec();
    let mut votes: Vec<AntsImage<i32>> = Vec::with_capacity(n);
    for name in &names[n + 1..] {
        let i: AntsImage<i32> = ctx.read(name)?;
        let i = read_at_indices(ctx, name, i, &voted)?;
        if i.data.iter().any(|&l| l < 0) {
            return Err(OpError::crash(format!(
                "larmorx: CorrelationVoting: '{name}' has a label below 0 (ANTs counts its votes outside its memory)"
            )));
        }
        votes.push(i);
    }
    let i: Vec<&[f32]> = images.iter().map(|i| i.data.as_slice()).collect();
    let l: Vec<&[i32]> = votes.iter().map(|i| i.data.as_slice()).collect();
    let mode = ctx.notices.mode();
    if apart {
        let grids: Vec<(&[f32], &[usize])> = images
            .iter()
            .map(|i| (i.data.as_slice(), i.size()))
            .collect();
        let data = labels::correlation_vote_apart(
            (&target.data, &size),
            &grids,
            &l,
            radius as usize,
            ctx.n_threads,
        )?;
        ctx.write(&output, images[0].derived(data))?;
        return Ok(());
    }
    let (data, changed) = labels::correlation_vote(
        &target.data,
        &i,
        &l,
        &size,
        radius as usize,
        ctx.n_threads,
        mode,
    )?;
    if changed > 0 {
        ctx.notices.add(
            &defects::ANTS_209,
            if mode.fix() {
                format!("{changed} voxels take the label of the largest correlations; ANTs leaves the neighbourhood's first voxel out of their products")
            } else {
                format!("{changed} voxels take another label than the largest correlations', which leave out the neighbourhood's first voxel's product, as in ANTs")
            },
        );
    }
    ctx.write(&output, images[0].derived(data))?;
    Ok(())
}

/// `Check3TissueLabeling`: `ImageMath d labels Check3TissueLabeling prior1 prior2 prior3
/// posterior1 posterior2 posterior3`: the output is the segmentation, read and written again.
fn run_check_tissues(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.argc() < 8 {
        return Err(ctx.too_few("three priors and three posteriors"));
    }
    let output = ctx.output().to_owned();
    ctx.required(9)?;
    let segmentation: AntsImage<u32> = ctx.read(&output)?;
    let size = segmentation.size().to_vec();
    let mut priors: Vec<AntsImage<f64>> = Vec::with_capacity(3);
    let mut posteriors: Vec<AntsImage<f64>> = Vec::with_capacity(3);
    for d in 0..3 {
        let names = [
            ctx.required(4 + d)?.to_owned(),
            ctx.required(7 + d)?.to_owned(),
        ];
        let prior: AntsImage<f64> = ctx.read(&names[0])?;
        priors.push(read_at_indices(ctx, &names[0], prior, &size)?);
        posteriors.push(ctx.read(&names[1])?);
    }
    if segmentation.data.iter().any(|&l| l > 3) {
        return Err(OpError::crash(format!(
            "larmorx: Check3TissueLabeling: '{output}' has a label above 3 (ANTs reads outside its memory)"
        )));
    }
    let given = [0, 1, 2].map(|d| priors[d].data.as_slice());
    let Some(order) = labels::tissue_order(&segmentation.data, given) else {
        return Err(OpError::Reported {
            message: "Unexpected problem.".into(),
            to_stderr: true,
        });
    };
    if order == [1, 2, 3] {
        return Ok(());
    }
    let names: Vec<String> = ctx.argv[7..10].to_vec();
    let swap = (0..3).all(|d| order[order[d] as usize - 1] as usize == d + 1);
    if !swap || order[0] == 1 {
        ctx.notices.add(
            &defects::ANTS_212,
            if ctx.fix() {
                "the labels and the posteriors are all renamed; ANTs mixes the posteriors up when all three change, and leaves the labels when the first one stays"
            } else {
                "the posteriors are mixed up when all three labels change, and the labels are left when the first one stays, as in ANTs"
            },
        );
    }
    let renamed = || {
        let name = |&l: &u32| if l == 0 { 0 } else { order[l as usize - 1] };
        segmentation.derived(segmentation.data.iter().map(name).collect::<Vec<u32>>())
    };
    if ctx.fix() {
        for (d, posterior) in posteriors.into_iter().enumerate() {
            let to = order[d] as usize - 1;
            if to != d {
                ctx.write(&names[to], posterior)?;
            }
        }
        ctx.write(&output, renamed())?;
        return Ok(());
    }
    let mut moving = order.map(|l| l as usize);
    for d in 0..3 {
        if moving[d] == d + 1 {
            continue;
        }
        let at = moving[d];
        ctx.write(&names[d], posteriors[at - 1].clone())?;
        ctx.write(&names[at - 1], posteriors[moving[at - 1] - 1].clone())?;
        moving[d] = moving[at - 1];
        moving[at - 1] = at;
        if d == 0 {
            ctx.write(&output, renamed())?;
        }
    }
    Ok(())
}

/// `PureTissueN4WeightMask`: `ImageMath d out PureTissueN4WeightMask probabilities...`.
fn run_pure_tissue(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let names: Vec<String> = ctx.argv[4..].to_vec();
    let mut images: Vec<AntsImage<f32>> = Vec::with_capacity(names.len());
    for name in &names {
        images.push(ctx.read(name)?);
    }
    let size = images[0].size().to_vec();
    let mut data = Vec::with_capacity(images.len());
    for (name, i) in names.iter().zip(&images) {
        data.push(ctx.aligned(name, i, &size)?);
    }
    let data: Vec<&[f32]> = data.iter().map(|d| d.as_ref()).collect();
    let out = labels::pure_tissue(&data, ctx.n_threads)?;
    ctx.write(&output, images[0].derived(out))?;
    Ok(())
}
