// SPDX-License-Identifier: Apache-2.0
//! ImageMath's blobs and landmark files on the command line (`ImageMath_Templates.hxx`, ANTs
//! v2.6.5; `Utilities/itkLabeledPointSetFileWriter.hxx`); the computations are in
//! [`crate::image_math::features`].

use std::fmt::Write as _;

use larmorx_core::defects;

use super::matrices::SEED;
use super::{Context, OpError, Operation};
use crate::cli::cstd::{format_g, format_g_precision};
use crate::image::AntsImage;
use crate::image_math::features::{self, Blob, Candidates, Pair};
use crate::registration::pointsets::{PointSetError, ReadNotes, read_labeled};

const ALL: &[usize] = &[2, 3, 4];

/// The operations of this group.
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "BlobDetector", dims: ALL, usage: "BlobDetector Image1.ext NumberOfBlobsToExtract  Optional-Input-Image2 Blob-2-out.nii.gz N-Blobs-To-Match [patch-radius=20] [distance-tolerance=0.02] : blobs, and the pairs of two images' blobs", run: run_detector },
    Operation { name: "MatchBlobs", dims: ALL, usage: "MatchBlobs Image1.ext Image1LM.ext Image2.ext [N-to-match] [patch-radius=5] [distance-tolerance=0.02] : the landmarks of Image1 found in Image2", run: run_match },
    Operation { name: "ConvertLandmarkFile", dims: &[3, 4], usage: "ConvertLandmarkFile InFile.txt : points with labels from a .txt, .vtk or image file to a .txt or .vtk file", run: run_convert_landmarks },
];

/// The mode's correlations, naming ANTS-116 where the two choices of orientation part.
fn oriented(
    ctx: &mut Context<'_>,
    c: crate::ai_blobs::Correspondence,
    pairs: impl Fn(&[f32]) -> Vec<Pair>,
) -> Vec<f32> {
    let key =
        |p: Vec<Pair>| -> Vec<(usize, usize)> { p.iter().map(|p| (p.first, p.second)).collect() };
    if c.ants != c.oriented && key(pairs(&c.ants)) != key(pairs(&c.oriented)) {
        ctx.notices.add(
            &defects::ANTS_116,
            if ctx.fix() {
                "the patches are compared in the orientation that matches best: other pairs than ANTs'"
            } else {
                "the patches are compared in the orientation their axes' signs give, as in ANTs"
            },
        );
    }
    if ctx.fix() { c.oriented } else { c.ants }
}

fn exhausted_notice(ctx: &mut Context<'_>, repeated: bool) {
    if repeated {
        ctx.notices.add(
            &defects::ANTS_111,
            if ctx.fix() {
                "the pairing stops when no correlation is left; ANTs pairs the first two blobs again and again"
            } else {
                "with no correlation left the first two blobs are paired again and again, as in ANTs"
            },
        );
    }
}

/// `BlobDetector`: `ImageMath d out BlobDetector image n [image2 out2 matches [radius] [tolerance]]`.
fn run_detector(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let fn1 = ctx.required(4)?.to_owned();
    let count = ctx.integer(5)? as u32;
    let fn2 = ctx.arg(6).unwrap_or("").to_owned();
    let output2 = ctx.arg(7).unwrap_or("temp.nii.gz").to_owned();
    let wanted = ctx.number_or(8, 0.0) as f32;
    let radius = i64::from(ctx.integer_or(9, 20)? as u32);
    let tolerance = ctx.number_or(10, f64::from(0.02f64 as f32)) as f32;
    if count == 0 {
        return Err(OpError::crash(
            "larmorx: BlobDetector: a number of blobs of 0 (ANTs crashes here)",
        ));
    }
    check_radius(ctx, radius)?;
    let image: AntsImage<f32> = ctx.read(&fn1)?;
    let n_threads = ctx.n_threads;
    let failed = |e: larmorx_image::FilterError| {
        OpError::crash(format!(
            "larmorx: BlobDetector: {e} (ANTs aborts: ITK throws)"
        ))
    };
    let blobs = features::detect_blobs(&image, count, "first", &mut ctx.notices, n_threads)
        .map_err(failed)?;
    ctx.write(&output, radii(&image, &blobs))?;
    if fn2.is_empty() {
        return Ok(());
    }
    let Some(image2) = ctx.read_long::<f32>(&fn2)? else {
        if fn2.len() <= 3 {
            return Ok(());
        }
        return Err(super::null_image(&fn2));
    };
    let blobs2 = features::detect_blobs(&image2, count, "second", &mut ctx.notices, n_threads)
        .map_err(failed)?;
    ctx.write(&output2, radii(&image2, &blobs2))?;
    if blobs.is_empty() || blobs2.is_empty() {
        return Ok(());
    }
    let both = features::correspondence(&image, &image2, (&blobs, &blobs2), radius, n_threads)
        .map_err(failed)?;
    let candidates = Candidates {
        images: [&image, &image2],
        blobs: [&blobs, &blobs2],
    };
    let reproduce = !ctx.fix();
    let choose =
        |m: &[f32], exhausted: bool| features::best_pairs(candidates, m, wanted, exhausted);
    let m = oriented(ctx, both, |m| choose(m, reproduce));
    let most = m.iter().fold(m[0], |a, &v| if v > a { v } else { a });
    let _ = writeln!(
        ctx.out,
        " now compute pairwise matching {} reducing to {}",
        format_g(f64::from(most)),
        format_g(f64::from(wanted))
    );
    let pairs = choose(&m, reproduce);
    exhausted_notice(ctx, choose(&m, true).len() != choose(&m, false).len());
    for (k, p) in pairs.iter().enumerate() {
        let _ = writeln!(
            ctx.out,
            " best correlation {} rad1 {} rad2 {} : {}",
            format_g(f64::from(p.correlation)),
            format_g(blobs[p.first].object_radius()),
            format_g(blobs2[p.second].object_radius()),
            k + 1
        );
    }
    let ratios = features::distance_ratios(candidates, &pairs);
    let kept = features::consistent(&ratios, pairs.len(), tolerance, 3.0);
    let mut marked = [vec![0.0f32; image.len()], vec![0.0f32; image2.len()]];
    let voxel = |p: &Pair| {
        [
            features::voxel_of(&blobs[p.first], image.size()),
            features::voxel_of(&blobs2[p.second], image2.size()),
        ]
    };
    for (k, p) in pairs.iter().enumerate() {
        for (m, v) in marked.iter_mut().zip(voxel(p)) {
            m[v] = (k + 1) as f32;
        }
    }
    for (p, kept) in pairs.iter().zip(kept) {
        if !kept {
            for (m, v) in marked.iter_mut().zip(voxel(p)) {
                m[v] = 0.0;
            }
        }
    }
    let [first, second] = marked;
    ctx.write(&output, image.derived(first))?;
    ctx.write(&output2, image2.derived(second))?;
    Ok(())
}

/// A patch of one voxel has no correlation and no direction: ANTs' eigensystem of NaN never ends.
fn check_radius(ctx: &Context<'_>, radius: i64) -> Result<(), OpError> {
    if radius == 0 {
        return Err(OpError::crash(format!(
            "larmorx: {}: a patch radius of 0 (ANTs goes on for ever)",
            ctx.op()
        )));
    }
    Ok(())
}

/// The detector's image: each blob's σ, rounded, at its centre.
fn radii(image: &AntsImage<f32>, blobs: &[Blob]) -> AntsImage<f32> {
    let mut data = vec![0.0f32; image.len()];
    for b in blobs {
        data[features::voxel_of(b, image.size())] = (0.5 + b.sigma) as i32 as f32;
    }
    image.derived(data)
}

/// `MatchBlobs`: `ImageMath d prefix MatchBlobs image landmarks image2 [n] [radius] [tolerance]`:
/// `prefix` + `lm1.nii.gz`, `lm2.nii.gz` and `conf2.nii.gz`, and the correlations and the ratios
/// of the distances as tables.
///
/// **ANTS-234.** ANTs writes the tables as `temp_corrmat.csv` and `temp_distmat2.csv` into the
/// working folder, so two runs at once overwrite each other's; by default these names follow the
/// prefix.
///
/// The candidates in the second image are a tenth of its voxels, drawn at random: ANTs takes the
/// seed from the clock, so no two of its runs agree; here the same every time (or
/// `ANTS_RANDOM_SEED`'s).
fn run_match(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let prefix = ctx.output().to_owned();
    let names = [
        ctx.required(4)?.to_owned(),
        ctx.required(5)?.to_owned(),
        ctx.required(6)?.to_owned(),
    ];
    let image: AntsImage<f32> = ctx.read(&names[0])?;
    let landmarks: AntsImage<f32> = ctx.read(&names[1])?;
    let image2: AntsImage<f32> = ctx.read(&names[2])?;
    let size = image.size().to_vec();
    super::labels::same_size(ctx, &names[1], landmarks.size(), &size)?;
    let largest = landmarks
        .data
        .iter()
        .fold(-f32::MAX, |m, &v| if v > m { v } else { m });
    let as_count = <u32 as crate::image::Pixel>::from_f64;
    let wanted = match ctx.arg(7) {
        Some(_) => as_count(ctx.number(7)?),
        None => as_count(f64::from(largest)).wrapping_mul(100),
    };
    let radius = i64::from(as_count(ctx.number_or(8, 5.0)));
    let tolerance = ctx.number_or(9, f64::from(0.02f64 as f32)) as f32;
    check_radius(ctx, radius)?;
    let blobs = features::landmark_blobs(&landmarks);
    let blobs2 = features::random_blobs(&image2, ctx.seed.unwrap_or(SEED));
    if blobs.is_empty() || blobs2.is_empty() {
        return Err(OpError::crash(
            "larmorx: MatchBlobs: no landmark above 0, or a second image of fewer than 10 voxels (ANTs crashes here)",
        ));
    }
    let n_threads = ctx.n_threads;
    let both = features::correspondence(&image, &image2, (&blobs, &blobs2), radius, n_threads)
        .map_err(|e| {
            OpError::crash(format!(
                "larmorx: MatchBlobs: {e} (ANTs aborts: ITK throws)"
            ))
        })?;
    let candidates = Candidates {
        images: [&image, &image2],
        blobs: [&blobs, &blobs2],
    };
    let fix = ctx.fix();
    let choose =
        |m: &[f32], exhausted: bool| features::many_pairs(candidates, m, wanted, exhausted);
    let m = oriented(ctx, both, |m| choose(m, false).unwrap_or_default());
    let most = m.iter().fold(m[0], |a, &v| if v > a { v } else { a });
    let _ = writeln!(
        ctx.out,
        " now compute pairwise matching {} reducing to {wanted}",
        format_g(f64::from(most))
    );
    let corrected = choose(&m, false).unwrap_or_default();
    exhausted_notice(ctx, (corrected.len() as u32) < wanted);
    let pairs = if !fix {
        choose(&m, true).ok_or_else(|| {
            OpError::crash(
                "larmorx: MatchBlobs: fewer pairs than asked for: ANTs goes on for ever (ANTS-111)",
            )
        })?
    } else {
        corrected
    };
    let ratios = features::distance_ratios(candidates, &pairs);
    let kept = features::consistent(&ratios, pairs.len(), tolerance, largest);
    // A blob paired again holds the correlation of its last pair.
    let mut confidence = vec![0.0f32; blobs2.len()];
    for p in &pairs {
        confidence[p.second] = p.correlation;
    }
    let mut marked = [
        vec![0.0f32; image.len()],
        vec![0.0f32; image2.len()],
        vec![0.0f32; image2.len()],
    ];
    for (p, _) in pairs.iter().zip(kept).filter(|(_, kept)| *kept) {
        let label = blobs[p.first].value;
        marked[0][features::voxel_of(&blobs[p.first], image.size())] = label;
        let v = features::voxel_of(&blobs2[p.second], image2.size());
        marked[1][v] = label;
        marked[2][v] = confidence[p.second];
    }
    let table = |m: &[f32], columns: usize| {
        let mut text = String::new();
        for row in m.chunks(columns.max(1)) {
            let row: Vec<String> = row
                .iter()
                .map(|&v| format_g_precision(f64::from(v), 6))
                .collect();
            text.push_str(&row.join(","));
            text.push('\n');
        }
        text
    };
    ctx.notices.add(
        &defects::ANTS_234,
        if fix {
            "the two tables are named after the prefix; ANTs writes them into the working folder"
        } else {
            "the two tables are written into the working folder, as in ANTs"
        },
    );
    let tables = if fix { prefix.as_str() } else { "" };
    ctx.write_text(
        &format!("{tables}temp_corrmat.csv"),
        &table(&m, blobs2.len()),
    )?;
    if pairs.is_empty() {
        return Err(OpError::crash(
            "larmorx: MatchBlobs: no pair of blobs (ANTs aborts here: an empty table)",
        ));
    }
    ctx.write_text(
        &format!("{tables}temp_distmat2.csv"),
        &table(&ratios, pairs.len()),
    )?;
    let [first, second, conf] = marked;
    ctx.write(&format!("{prefix}lm1.nii.gz"), image.derived(first))?;
    ctx.write(&format!("{prefix}lm2.nii.gz"), image2.derived(second))?;
    ctx.write(&format!("{prefix}conf2.nii.gz"), image2.derived(conf))?;
    Ok(())
}

/// `ConvertLandmarkFile`: `ImageMath d out ConvertLandmarkFile in`.
fn run_convert_landmarks(ctx: &mut Context<'_>) -> Result<(), OpError> {
    if ctx.dim == 4 {
        convert_landmarks::<4>(ctx)
    } else {
        convert_landmarks::<3>(ctx)
    }
}

/// The points and labels of a text or VTK file.
fn read_landmarks<const D: usize>(
    ctx: &mut Context<'_>,
    name: &str,
) -> Result<(Vec<[f32; D]>, Vec<i32>), OpError> {
    let fix = ctx.fix();
    let mut warnings = Vec::new();
    let mut notes = ReadNotes::default();
    let read = read_labeled::<D>(
        ctx.store,
        name,
        false,
        1.0,
        0,
        fix,
        ctx.n_threads,
        &mut ctx.notices,
        &mut warnings,
        &mut notes,
    )
    .map_err(|e| {
        let (PointSetError::Null(m) | PointSetError::Abort(m) | PointSetError::Refused(m)) = e;
        OpError::crash(format!(
            "larmorx: ConvertLandmarkFile: cannot read '{name}': {} (ANTs aborts here)",
            m.trim()
        ))
    })?;
    for w in warnings {
        let _ = write!(ctx.err, "{w}");
    }
    if notes.text_extra_record {
        ctx.notices.add(
            &defects::ANTS_62,
            if fix {
                format!(
                    "'{name}' ends with a newline: no extra point; ANTs reads the last one twice"
                )
            } else {
                format!("'{name}' ends with a newline: the last point is read twice, as in ANTs")
            },
        );
    }
    if let Some(n) = notes.vtk_binary_scalars {
        ctx.notices.add(
            &defects::ANTS_63,
            if fix {
                format!("every label of '{name}' read; ANTs reads only the first {n}")
            } else {
                format!("only the first {n} labels of '{name}' read, as in ANTs; the others 0")
            },
        );
    }
    // Labels are `long` here; the reader keeps their low 32 bits.
    let labels = read.set.labels.unwrap_or_default();
    Ok((read.set.points, labels.iter().map(|&l| l as i32).collect()))
}

/// The points and their labels, written as text or as a VTK file.
///
/// **ANTS-233.** ANTs' VTK files begin with `#vtk DataFile` for `# vtk DataFile`, so no VTK program
/// reads them; and points of four coordinates are written with two of them and no end of line.
/// Corrected in both. An image as the output fails in ANTs, too: it has no size.
fn convert_landmarks<const D: usize>(ctx: &mut Context<'_>) -> Result<(), OpError> {
    let output = ctx.output().to_owned();
    let name = ctx.required(4)?.to_owned();
    let fix = ctx.fix();
    let is_text = |n: &str| n.ends_with(".txt") || n.ends_with(".vtk");
    let (points, labels) = if is_text(&name) {
        read_landmarks::<D>(ctx, &name)?
    } else {
        // Every voxel whose label is not 0.
        let image: AntsImage<i32> = ctx.read(&name)?;
        let space = crate::image_math::fields::space::<D>(&image.geometry)?;
        (0..image.len())
            .filter(|&v| image.data[v] != 0)
            .map(|v| {
                let p = space.index_to_point(&space.index_of(v));
                (p.map(|c| c as f32), image.data[v])
            })
            .unzip()
    };
    let number = |v: f32| format_g(f64::from(v));
    let extension = output.rsplit('.').next().unwrap_or("");
    let mut text = String::new();
    // ANTs knows two and three coordinates.
    let coordinates = |p: &[f32; D]| -> String {
        let shown = if D == 4 && !fix { 2 } else { D };
        p[..shown]
            .iter()
            .map(|&v| number(v))
            .collect::<Vec<_>>()
            .join(" ")
    };
    match extension {
        "txt" => {
            text.push_str("0 0 0 0\n");
            for (p, l) in points.iter().zip(&labels) {
                let space = if D == 4 && !fix { "" } else { " " };
                let _ = writeln!(text, "{}{space}{l}", coordinates(p));
            }
            text.push_str("0 0 0 0\n");
        }
        "vtk" => {
            text.push_str(if fix {
                "# vtk DataFile Version 2.0\n"
            } else {
                "#vtk DataFile Version 2.0\n"
            });
            text.push_str(
                "File written by itkLabeledPointSetFileWriter\nASCII\nDATASET POLYDATA\n",
            );
            let _ = writeln!(text, "POINTS {} float", points.len());
            for p in &points {
                text.push_str(&coordinates(p));
                if D == 3 || fix {
                    text.push_str(" \n");
                }
            }
            if !labels.is_empty() {
                let _ = writeln!(text, "\nPOINT_DATA {}", points.len());
                text.push_str("SCALARS pointLabels float 1\nLOOKUP_TABLE default\n");
                for l in &labels {
                    let _ = write!(text, "{l} ");
                }
                text.push('\n');
            }
        }
        other => {
            return Err(OpError::crash(format!(
                "larmorx: ConvertLandmarkFile: Unknown extension: {other} (.txt or .vtk; ANTs aborts here)"
            )));
        }
    }
    if D == 4 || extension == "vtk" {
        ctx.notices.add(
            &defects::ANTS_233,
            match (fix, D) {
                (true, 4) => "all four coordinates are written, a point a line; ANTs writes two of them, all on one line",
                (true, _) => "the file begins with VTK's own first line; no VTK program reads ANTs'",
                (false, 4) => "two of the four coordinates are written, as in ANTs",
                (false, _) => "the file's first line is not VTK's, as in ANTs",
            },
        );
    }
    ctx.write_text(&output, &text)
}
