// SPDX-License-Identifier: Apache-2.0
//! `AntsN4BiasFieldCorrectionFs` (`specs/AntsN4BiasFieldCorrectionFs.md`): a volume without its slow
//! intensity variation, by ITK's N4 filter on a subsampled copy.
//!
//! The filter is larmorx's own ([`larmorx_image::n4`], ITK 5.4.5's, whose arithmetic here is ITK
//! 4.13.2's); this module is FreeSurfer's program around it: the command line, the images, the
//! bias field on the whole grid, and the program's own steps (the zeros replaced by noise, the
//! intensities scaled by a segment's mean).

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_12, FS_1328, FS_1329, FS_1331, FS_1332, FS_1335};
use larmorx_core::math::{exp_glibc, exp_in_place};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::messages::exit_status;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::div32;
use larmorx_fs_core::{Process, Stop};
use larmorx_image::bspline::Reconstruction;
use larmorx_image::itk_math::almost_equal_f32;
use larmorx_image::n4::{N4Parameters, n4_lattice};
use larmorx_image::shrink::{ShrinkPlan, shrink, shrink_plan};
use larmorx_image::{FilterError, ItkGrid};

use crate::argparse::{Flag, Kind, Parsed, Takes, parse};
use crate::input::Reader;
use crate::itk_image::{Exception, HEADERS, SOURCE, grid, list, no_spacing};
use crate::text::doubles;
use crate::voxels::{PIECE, Values, frame, store};

const PROGRAM: &str = "AntsN4BiasFieldCorrectionFs";
const HELP: &[u8] = include_bytes!("ants_n4.help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

const FLAGS: [Flag; 10] = [
    Flag::new(Some(b"-i"), b"--input", Takes::One(Kind::Text)).required(),
    Flag::new(Some(b"-o"), b"--output", Takes::One(Kind::Text)).required(),
    Flag::new(Some(b"-m"), b"--mask", Takes::One(Kind::Text)),
    Flag::new(Some(b"-s"), b"--shrink", Takes::One(Kind::Int)),
    Flag::new(Some(b"-t"), b"--iters", Takes::Several(Kind::Int)),
    Flag::new(Some(b"-d"), b"--dtype", Takes::One(Kind::Text)),
    Flag::new(
        Some(b"-r"),
        b"--replace-zeros",
        Takes::Exactly(3, Kind::Float),
    ),
    Flag::new(
        Some(b"-e"),
        b"--threads-nondetermistic",
        Takes::One(Kind::Int),
    ),
    Flag::new(Some(b"-c"), b"--rescale", Takes::Several(Kind::Text)),
    Flag::new(None, b"--rescale-only", Takes::No),
];
// (their places in the list)
const INPUT: usize = 0;
const OUTPUT: usize = 1;
const MASK: usize = 2;
const SHRINK: usize = 3;
const ITERATIONS: usize = 4;
const TYPE: usize = 5;
const ZEROS: usize = 6;
const THREADS: usize = 7;
const RESCALE: usize = 8;
const RESCALE_ONLY: usize = 9;

/// `--rescale`: the mean that the voxels of some of a segmentation's labels get.
struct Target {
    mean: f64,
    labels: Vec<i32>,
    segmentation: Mri,
}

/// A mask's voxels and its size.
struct Mask {
    on: Vec<bool>,
    size: [usize; 3],
}

impl Mask {
    /// The voxels of the first frame that pass a test.
    fn of(
        p: &mut Process,
        m: &Mri,
        threads: usize,
        test: impl Fn(f32) -> bool,
    ) -> Result<Mask, Stop> {
        let on = frame(p, m, 0, threads)?.into_iter().map(test).collect();
        Ok(Mask {
            on,
            size: size(&m.geom),
        })
    }

    /// The voxels at the places of a grid of another size (false beyond the mask).
    fn at(&self, size: [usize; 3]) -> Vec<bool> {
        let mut out = Vec::with_capacity(size.iter().product());
        for z in 0..size[2] {
            for y in 0..size[1] {
                let held = y < self.size[1] && z < self.size[2];
                let width = if held { size[0].min(self.size[0]) } else { 0 };
                let start = self.size[0] * (y + self.size[1] * z);
                let row = self.on.get(start..start + width).unwrap_or_default();
                out.extend_from_slice(row);
                out.extend(std::iter::repeat_n(false, size[0] - row.len()));
            }
        }
        out
    }
}

fn size(g: &VolGeom) -> [usize; 3] {
    [g.width, g.height, g.depth].map(|n| n.max(0) as usize)
}

/// What the correction is asked for.
struct Settings {
    /// 0 is 1; a negative one counts as FreeSurfer's `unsigned`.
    shrink: i32,
    iterations: Vec<i32>,
    threads: usize,
}

/// The command line and the program's steps (§3).
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let Parsed::Run(given) = parse(p, argv, &FLAGS, HELP)? else {
        return Ok(0);
    };
    let mut reader = Reader::default();
    let rescale_only = given.has(RESCALE_ONLY);
    if rescale_only && !given.has(RESCALE) {
        p.put_out(b"ERROR: --rescale-only specified but --rescale options not set\n");
        return Ok(1);
    }
    let target = match given.texts(RESCALE) {
        [] => None,
        words => match target(p, &mut reader, words)? {
            Some(t) => Some(t),
            None => return Ok(1),
        },
    };
    let mut threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    if let [n] = given.ints(THREADS)[..] {
        if n > 1 {
            let line = format!("threads {n} > 1 -- ITK routines may be non-deterministic\n");
            p.put_out(line.as_bytes());
            p.note(&FS_1332, "the output of one thread, in both modes");
        }
        threads = usize::try_from(n)
            .ok()
            .filter(|&n| n > 0)
            .unwrap_or(threads);
    }
    p.set_io_threads(threads);
    let kind = given.text(TYPE).unwrap_or(b"float").to_ascii_lowercase();
    let kind = match &kind[..] {
        b"float" => types::FLOAT,
        b"uchar" => types::UCHAR,
        b"int" => types::INT,
        _ => {
            let text = [b"unrecognized target dtype '", &kind[..], b"'"].concat();
            p.fatal(1, &text)?;
            return Ok(1);
        }
    };
    let settings = Settings {
        shrink: given.ints(SHRINK).first().copied().unwrap_or(4),
        iterations: match given.ints(ITERATIONS) {
            none if none.is_empty() => vec![50; 4],
            some => some,
        },
        threads,
    };

    let mask = match given.text(MASK) {
        None => None,
        Some(name) => match reader.read_named(p, name)? {
            None if p.mode().fix() || !rescale_only => return Err(unread(p, "the mask")),
            None => {
                p.note(&FS_1328, "no mask");
                None
            }
            some => some,
        },
    };
    let input = given.text(INPUT).unwrap_or_default();
    let output = given.text(OUTPUT).unwrap_or_default();
    let Some(mut m) = reader.read_named(p, input)? else {
        return Err(unread(p, "the input"));
    };

    if let (true, Some(target)) = (rescale_only, &target) {
        let mask = match &mask {
            None => None,
            // (a NaN is not below a half)
            Some(mask) => Some(Mask::of(p, mask, threads, |v| v >= 0.5 || v.is_nan())?),
        };
        let Some(mut scaled) = rescale(p, &m, target, mask.as_ref(), threads)? else {
            return Ok(1);
        };
        let status = p.mri_write(&mut scaled, output, -1)?;
        if status != 0 {
            return Ok(exit_status(status));
        }
        p.put_out(b"Input rescaled. Rescaling only specified, so exiting now\n");
        p.put_out(format!("{PROGRAM} done\n").as_bytes());
        return Ok(0);
    }

    let zeros = match given.floats(ZEROS)[..] {
        [offset, scale, remask, ..] => Some((remask, replace_zeros(p, &mut m, offset, scale)?)),
        _ => None,
    };
    if m.nframes > 1 {
        let text = format!("input cannot be 4D (has {} frames)", m.nframes);
        p.fatal(1, text.as_bytes())?;
    }
    let (mut out, mask) = correct(p, m, mask, kind, &settings)?;

    if let Some((remask, (count, zero))) = zeros {
        if count == 0 {
            p.put_out(b"No voxels to remask\n");
        } else if remask == 0.0 {
            p.put_out(b"Not remasking\n");
        } else {
            p.put_out(format!("Remasking {count}\n").as_bytes());
            keep(&mut out, |k| !zero[k]);
        }
    }
    if let Some(target) = &target {
        let Some(scaled) = rescale(p, &out, target, mask.as_ref(), threads)? else {
            return Ok(1);
        };
        out = scaled;
    }
    let status = p.mri_write(&mut out, output, -1)?;
    if status != 0 {
        return Ok(exit_status(status));
    }
    p.put_out(format!("{PROGRAM} done\n").as_bytes());
    Ok(0)
}

/// FS-1328: the end of the program after a volume that could not be read.
fn unread(p: &mut Process, what: &str) -> Stop {
    if p.mode().fix() {
        p.note(&FS_1328, format!("an error: {what} could not be read"));
        return Stop::Exit(1);
    }
    p.note(&FS_1328, "FreeSurfer's crash");
    CRASHED
}

/// §3.2: `--rescale`'s values; none after the message when they are too few or their
/// segmentation cannot be read.
fn target(p: &mut Process, reader: &mut Reader, words: &[Vec<u8>]) -> Result<Option<Target>, Stop> {
    let [mean, name, labels @ ..] = words else {
        p.put_out(b"--rescale requires at least 3 options\n");
        return Ok(None);
    };
    if labels.is_empty() {
        p.put_out(b"--rescale requires at least 3 options\n");
        return Ok(None);
    }
    let mean = sscanf_f64(mean).unwrap_or(0.0);
    let Some(segmentation) = reader.read_named(p, name)? else {
        return Ok(None);
    };
    let labels: Vec<i32> = labels.iter().map(|w| atoi(w)).collect();
    let mut line = doubles("Rescaling %f ", &[mean]);
    line.extend([&name[..], b" "].concat());
    for l in &labels {
        line.extend(format!("{l} ").as_bytes());
    }
    line.push(b'\n');
    p.put_out(&line);
    Ok(Some(Target {
        mean,
        labels,
        segmentation,
    }))
}

// ---------------------------------------------------------------- the correction

/// §4: the volume without its bias field, as voxels of `kind`, and the mask as 0 and 1 (true)
/// on its own grid.
fn correct(
    p: &mut Process,
    mut m: Mri,
    mask: Option<Mri>,
    kind: i32,
    s: &Settings,
) -> Result<(Mri, Option<Mask>), Stop> {
    if s.iterations.iter().any(|&n| n < 0) {
        if p.mode().fix() {
            p.note(&FS_1331, "an error");
            let n = s.iterations.iter().find(|&&n| n < 0).unwrap_or(&0);
            let text = format!("--iters {n}: the number of iterations cannot be negative");
            p.fatal(1, text.as_bytes())?;
        }
        p.note(&FS_1331, "about 4.3 billion iterations");
    }
    let threads = s.threads;
    if Values::of(&m).is_none() {
        // (a type that has to be read voxel by voxel)
        let values = frame(p, &m, 0, 1)?;
        m.voxels = Some(values.iter().flat_map(|v| v.to_le_bytes()).collect());
        m.kind = types::FLOAT;
        m.bytes_per_vox = 4;
    }
    let mask = match mask {
        None => None,
        Some(mask) => {
            let on = Mask::of(p, &mask, threads, |v| v > 0.0)?;
            Some((on, mask.geom))
        }
    };
    let whole = grid(&m.geom).map_err(|e| e.end(p))?;
    let factors = [(s.shrink as u32).max(1) as usize; 3];
    let failed = |p: &mut Process, e: FilterError| p.fatal(1, format!("N4: {e}").as_bytes());

    let plan = match shrink_plan(&whole, &factors) {
        Ok(plan) => plan,
        Err(e) => return Err(failed(p, e).err().unwrap_or(CRASHED)),
    };
    let small = &plan.output;
    let mut inside: Option<Vec<f32>> = None;
    if let Some((mask, geom)) = &mask {
        let its = grid(geom).map_err(|e| e.end(p))?;
        let shrunk = shrink_plan(&its, &factors)
            .and_then(|plan| Ok((shrink(&mask.on, &its, &plan, threads)?, plan.output)));
        match shrunk {
            Err(e) => return Err(failed(p, e).err().unwrap_or(CRASHED)),
            Ok((on, its)) => {
                if let Some(e) = apart(small, &its) {
                    return Err(e.end(p));
                }
                let [size, image] = [&its, small].map(|g| [g.size[0], g.size[1], g.size[2]]);
                let on = Mask { on, size }.at(image);
                inside = Some(on.iter().map(|&on| f32::from(u8::from(on))).collect());
            }
        }
    }
    if s.iterations.first() == Some(&0) {
        let place = format!("{SOURCE}itkProcessObject.cxx:1424");
        let text = "Input Primary is required but not set.".to_owned();
        return Err(Exception::of("BSplineControlPointImageFilter", place, text).end(p));
    }
    if small.size.contains(&1) {
        // the first fit's lattice has no extent along such an axis
        let spacing: Vec<f64> = (0..3)
            .map(|a| f64::from((small.spacing[a] * (small.size[a] - 1) as f64) as f32))
            .collect();
        return Err(no_spacing(&spacing).end(p));
    }

    let reproduce = p.mode().reproduce();
    let parameters = N4Parameters {
        iterations: s.iterations.iter().map(|&n| n as u32).collect(),
        convergence_threshold: 0.0,
        upstream_defects: p.mode(),
        // (what two images of the whole grid take, of which FreeSurfer's program holds seven)
        factor_budget: Some(whole.len().saturating_mul(2 * size_of::<f32>())),
        glibc_math: reproduce,
        // FS-1335: kept in both modes
        keep_nonpositive: Some(true),
        ..N4Parameters::itk_defaults(3)
    };
    let Some(image) = Values::of(&m) else {
        return Err(CRASHED);
    };
    let voxels = subsample(&image, &whole, &plan);
    let odd = unusual(&voxels, inside.as_deref());
    let fitted = n4_lattice(
        &voxels,
        small,
        inside.as_deref(),
        None,
        &parameters,
        threads,
    );
    drop(voxels);
    let fitted = match fitted {
        Ok(f) => f,
        Err(e) => return Err(failed(p, e).err().unwrap_or(CRASHED)),
    };
    for n in &fitted.notices {
        p.note(n.defect, n.detail.clone());
    }
    if odd {
        let what = format!(
            "{} of the voxels used are 0 or less (or NaN) and stay in the log image as they are, \
             in both modes",
            fitted.nonpositive
        );
        p.note(&FS_1335, what);
    }

    let order = parameters.spline_order;
    let field = Reconstruction::new(&fitted.lattice, order, &whole.size, &whole.spacing);
    let field = match field {
        Ok(f) => f,
        Err(e) => return Err(failed(p, e).err().unwrap_or(CRASHED)),
    };
    let g = &m.geom;
    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, kind, 1)?;
    p.mri_copy_header(&m, Some(&mut out))?;
    let plane = field.plane_len();
    let work = || (vec![0f32; plane], Vec::new());
    store(
        p,
        &mut out,
        0,
        (threads, plane),
        work,
        |(log, work), k, to| {
            field.plane(k / plane, log, work);
            image.read(k, to);
            for (to, log) in to.chunks_mut(PIECE).zip(log.chunks(PIECE)) {
                divide(to, log, reproduce);
            }
        },
    )?;
    Ok((out, mask.map(|(on, _)| on)))
}

/// Whether FS-1335 is worth a notice. The background of an ordinary head is 0, and about half of the voxels
/// used are it: with a mask, whether more than one in a hundred of its voxels is 0 or less; without one,
/// whether as many are below 0 (or no number).
fn unusual(voxels: &[f32], inside: Option<&[f32]>) -> bool {
    let (odd, used) = match inside {
        Some(inside) => {
            let used = || voxels.iter().zip(inside).filter(|(_, on)| **on != 0.0);
            let odd = used().filter(|(v, _)| v.is_nan() || **v <= 0.0);
            (odd.count(), used().count())
        }
        None => {
            let odd = voxels.iter().filter(|v| v.is_nan() || **v < 0.0);
            (odd.count(), voxels.len())
        }
    };
    100 * odd > used
}

/// The voxels that ITK's shrink filter copies.
fn subsample(image: &Values, whole: &ItkGrid, plan: &ShrinkPlan) -> Vec<f32> {
    let [nx, ny, nz] = [0, 1, 2].map(|a| plan.output.size[a]);
    let place = |a: usize, k: usize| k * plan.factors[a] + plan.offset[a] as usize;
    let mut row = vec![0f32; whole.size[0]];
    let mut out = Vec::with_capacity(nx * ny * nz);
    for z in 0..nz {
        for y in 0..ny {
            let r = place(1, y) + whole.size[1] * place(2, z);
            image.read(r * row.len(), &mut row);
            out.extend((0..nx).map(|x| row[place(0, x)]));
        }
    }
    out
}

/// Values divided by the bias field whose logarithm is given.
fn divide(values: &mut [f32], log: &[f32], glibc: bool) {
    let mut bias = [0f64; PIECE];
    let bias = &mut bias[..log.len()];
    for (b, &l) in bias.iter_mut().zip(log) {
        *b = f64::from(l);
    }
    if glibc {
        bias.iter_mut().for_each(|b| *b = exp_glibc(*b));
    } else {
        exp_in_place(bias);
    }
    for (v, &b) in values.iter_mut().zip(&*bias) {
        let (b, from) = (b as f32, *v);
        *v = if almost_equal_f32(b, 0.0) {
            f32::MAX
        } else {
            from / b
        };
        if v.is_nan() {
            // (the bits of the processor FreeSurfer runs on)
            *v = div32(from, b);
        }
    }
}

/// ITK's refusals of a mask (§4): one that lies elsewhere than the image, then one that is
/// smaller.
fn apart(image: &ItkGrid, mask: &ItkGrid) -> Option<Exception> {
    let tolerance = (1e-6 * image.spacing[0]).abs();
    let differ = |a: &[f64], b: &[f64]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > tolerance);
    let mut text = String::new();
    for (what, a, b) in [
        ("Origin", &image.origin, &mask.origin),
        ("Spacing", &image.spacing, &mask.spacing),
    ] {
        if differ(a, b) {
            let [a, b] = [a, b].map(|v| list(b"%.7e", v));
            let t = String::from_utf8(doubles("%.7e", &[tolerance])).unwrap_or_default();
            text +=
                &format!("InputImage {what}: {a}, InputImage_1 {what}: {b}\n\tTolerance: {t}\n");
        }
    }
    if !text.is_empty() {
        let place = format!("{HEADERS}itkImageToImageFilter.hxx:241");
        let head = "Inputs do not occupy the same physical space! \n".to_owned();
        let class = "N4BiasFieldCorrectionImageFilter";
        return Some(Exception::of(class, place, head + &text));
    }
    (0..3)
        .any(|a| mask.size[a] < image.size[a])
        .then(|| Exception {
            kind: "itk::InvalidRequestedRegionError",
            place: format!("{SOURCE}itkDataObject.cxx:393"),
            class: None,
            description:
                "Requested region is (at least partially) outside the largest possible region."
                    .to_owned(),
        })
}

// ---------------------------------------------------------------- the program's own steps

/// The voxels some test picks, in the order of FreeSurfer's loops over a volume (columns
/// outermost, slices innermost), while the volume is read in the memory's order.
struct Order {
    /// Columns, rows.
    plane: [usize; 2],
    /// The rank of the first picked voxel of each column and row, columns outermost.
    first: Vec<u32>,
    count: usize,
}

impl Order {
    fn of([w, h]: [usize; 2], picked: &[bool]) -> Order {
        let mut first = vec![0u32; w * h];
        for (k, _) in picked.iter().enumerate().filter(|(_, on)| **on) {
            first[k % w * h + k / w % h] += 1;
        }
        let mut count = 0;
        for f in &mut first {
            count += std::mem::replace(f, count);
        }
        Order {
            plane: [w, h],
            first,
            count: count as usize,
        }
    }

    /// Calls `each` with the place in memory and the rank of every picked voxel.
    fn visit(&self, picked: &[bool], mut each: impl FnMut(usize, usize)) {
        let [w, h] = self.plane;
        let mut next = self.first.clone();
        for (r, row) in picked.chunks_exact(w).enumerate() {
            for (x, _) in row.iter().enumerate().filter(|(_, on)| **on) {
                let rank = &mut next[x * h + r % h];
                each(r * w + x, *rank as usize);
                *rank += 1;
            }
        }
    }
}

/// §3.7: the voxels of the first frame that are 0 or less replaced by noise: their count and
/// which they are. The volume becomes one of floats.
fn replace_zeros(
    p: &mut Process,
    m: &mut Mri,
    offset: f32,
    scale: f32,
) -> Result<(usize, Vec<bool>), Stop> {
    let [offset, scale] = [offset, scale].map(f64::from);
    let line = "Replacing zeros: offset=%f scale=%f\n";
    p.put_out(&doubles(line, &[offset, scale]));
    if m.kind != types::FLOAT {
        let line = format!("Changing type from {} to MRI_FLOAT\n", m.kind);
        p.put_out(line.as_bytes());
        match p.mri_change_type(m, types::FLOAT, 0.0, 1.0, 1)? {
            Some(floats) => *m = floats,
            None => return Err(CRASHED),
        }
    }
    let values = frame(p, m, 0, 1)?;
    let zero: Vec<bool> = values
        .iter()
        .map(|&v| f64::from(v) < f64::from(1e-6f32))
        .collect();
    let plane = [m.geom.width as usize, m.geom.height as usize];
    let order = Order::of(plane, &zero);
    let random = p.drand48_state();
    random.srand48(53);
    let noise: Vec<f32> = (0..order.count)
        .map(|_| (offset + scale * random.drand48()) as f32)
        .collect();
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    order.visit(&zero, |k, rank| {
        voxels[4 * k..4 * k + 4].copy_from_slice(&noise[rank].to_le_bytes());
    });
    p.put_out(format!("Replaced {} voxels\n", order.count).as_bytes());
    Ok((order.count, zero))
}

/// The voxels of every frame that `inside` does not hold set to 0.
fn keep(m: &mut Mri, inside: impl Fn(usize) -> bool) {
    let (count, size) = (m.vox_per_vol as usize, m.bytes_per_vox as usize);
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    for frame in voxels.chunks_exact_mut((count * size).max(1)) {
        for (k, v) in frame.chunks_exact_mut(size).enumerate() {
            if !inside(k) {
                v.fill(0);
            }
        }
    }
}

/// `MRIrescaleBySeg` (§5): the volume scaled, frame by frame, so that the voxels of the target's
/// labels inside the mask have its mean; none after the message where that cannot be.
fn rescale(
    p: &mut Process,
    m: &Mri,
    target: &Target,
    mask: Option<&Mask>,
    threads: usize,
) -> Result<Option<Mri>, Stop> {
    let (g, its) = (&m.geom, &target.segmentation.geom);
    if [g.width, g.height, g.depth] != [its.width, its.height, its.depth] {
        p.put_out(b"ERROR: MRIrescaleBySeg() input/seg dimension mismatch\n");
        return Ok(None);
    }
    let inside = mask.map(|mask| mask.at(size(g)));
    let inside = inside.as_deref();
    let labels = frame(p, &target.segmentation, 0, threads)?;
    let (fix, mut beyond) = (p.mode().fix(), false);
    let picked: Vec<bool> = labels
        .iter()
        .enumerate()
        .map(|(k, &v)| {
            if !inside.is_none_or(|on| on[k]) {
                return false;
            }
            let holds = (-2_147_483_648.0..2_147_483_648.0).contains(&v);
            beyond |= !holds;
            let label = if holds || fix { v as i32 } else { i32::MIN };
            target.labels.contains(&label)
        })
        .collect();
    drop(labels);
    if beyond {
        let what = if fix {
            "a label beyond the integers' range taken as the nearest one (NaN: 0)"
        } else {
            "a label beyond the integers' range taken as -2147483648"
        };
        p.note(&FS_12, what);
    }
    let order = Order::of([g.width as usize, g.height as usize], &picked);
    if order.count == 0 {
        p.put_out(b"ERROR: MRIrescaleBySeg() no voxels found\n");
        return Ok(None);
    }
    p.put_out(format!("MRIrescaleBySeg() nhits={}\n", order.count).as_bytes());

    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, m.kind, m.nframes)?;
    p.mri_copy_header(m, Some(&mut out))?;
    p.copy_pulse_parameters(m, &mut out);
    let mut values = vec![0f32; order.count];
    let mut scales = Vec::new();
    for f in 0..m.nframes {
        let from = frame(p, m, f, threads)?;
        order.visit(&picked, |k, rank| values[rank] = from[k]);
        let sum = values.iter().fold(0f64, |s, &v| s + f64::from(v));
        if sum.abs() < 10e-10 {
            let line = format!("ERROR: MRIrescaleBySeg(): frame {f} has 0 mean\n");
            p.put_out(line.as_bytes());
            return Ok(None);
        }
        scales.push(target.mean / (sum / order.count as f64));
    }
    for (f, scale) in (0..).zip(scales) {
        let from = frame(p, m, f, threads)?;
        store(
            p,
            &mut out,
            f,
            (threads, PIECE),
            || (),
            |(), k, to| {
                for (to, &v) in to.iter_mut().zip(&from[k..]) {
                    *to = (f64::from(v) * scale) as f32;
                }
            },
        )?;
    }
    if let Some(on) = inside.filter(|on| on.contains(&false)) {
        if fix {
            p.note(&FS_1329, "the voxels outside the mask stay 0");
            keep(&mut out, |k| on[k]);
        } else {
            p.note(
                &FS_1329,
                "the voxels outside the mask scaled like the others",
            );
        }
    }
    Ok(Some(out))
}
