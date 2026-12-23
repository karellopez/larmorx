// SPDX-License-Identifier: Apache-2.0
//! `mri_make_uchar` (`specs/mri_make_uchar.md`): a volume as bytes, by the line that puts white
//! matter near 110. White matter is the top of the intensities inside a ball around the centre of
//! the Talairach space, mostly brain.
//!
//! FreeSurfer goes through the volume twice, column by column, with a matrix product for each
//! voxel. Here a row of voxels meets the ball in one piece, whose ends come from the row's line:
//! only the voxels near an end are tested as FreeSurfer tests every voxel; and the intensities are
//! mapped in the memory's order.

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_1127, FS_1128, FS_1129, FS_1130, FS_1131};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::maths::{Output, matrix::Matrix};
use larmorx_fs_core::mri::{Lta, Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add64, div32, div64, mul64, narrow, sub64, widen};
use larmorx_fs_core::timedate::Timer;
use larmorx_fs_core::volume::geometry::MRI_CORONAL;
use larmorx_fs_core::{Process, Stop};

use crate::input::Reader;
use crate::text::doubles;
use crate::transform::{self, Kind};
use crate::voxels::{Values, to_byte};

const PROGRAM: &str = "mri_make_uchar";
/// The intensity of white matter.
const WHITE: f64 = 110.0;
/// The histogram's bins.
const BINS: i32 = 100;
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

#[derive(Debug)]
struct Options {
    /// The percentiles of the lower end and of white matter.
    first: f64,
    white: f64,
    /// The ball's radius in mm.
    radius: f64,
    histogram: Option<Vec<u8>>,
    ball: Option<Vec<u8>>,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, PROGRAM.as_bytes());
    let timer = Timer::new();
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    let (o, names) = parse(p, args)?;
    let (input, xfm, out) = match names {
        [] | [_] => return Err(usage(p, &o, 1)),
        [input, xfm] => {
            if p.mode().fix() {
                p.note(&FS_1127, "the usage");
                return Err(usage(p, &o, 1));
            }
            (input, xfm, None)
        }
        [input, xfm, out, ..] => (input, xfm, Some(out)),
    };
    run(p, &o, [input, xfm], out, timer)
}

fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options {
        first: 0.01,
        white: 0.9,
        radius: 50.0,
        histogram: None,
        ball: None,
    };
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let letter = name.first().map(u8::to_ascii_lowercase);
        match letter {
            Some(b'n') => {}
            Some(b'u' | b'?') => return Err(usage(p, &o, 0)),
            Some(b'f' | b'w' | b'r' | b'h' | b'v') => {
                let value = rest.first();
                rest = rest.get(1..).unwrap_or_default();
                let to = match letter {
                    Some(b'h') => {
                        o.histogram = value.cloned();
                        continue;
                    }
                    Some(b'v') => {
                        o.ball = value.cloned();
                        continue;
                    }
                    Some(b'f') => &mut o.first,
                    Some(b'w') => &mut o.white,
                    _ => &mut o.radius,
                };
                if let Some(text) = value {
                    *to = sscanf_f64(text).unwrap_or(*to);
                } else if p.mode().fix() {
                    p.note(&FS_1128, "the usage");
                    return Err(usage(p, &o, 1));
                } else {
                    p.note(&FS_1128, "FreeSurfer's crash");
                    return Err(CRASHED);
                }
            }
            _ => {
                p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok((o, rest))
}

fn usage(p: &mut Process, o: &Options, status: i32) -> Stop {
    let text = "Uses the Tal xform to find a ball of voxels that are mostly brain.
The top of the intensity histogram in this ball will then be white
matter, which allows us to center it at the desired value,
approximately (110).

usage: mri_make_uchar [options] <input volume> <talairach xform> <output volume>
-f FIRST_PERCENTILE (default %g)
-w WM_PERCENTILE (default %g)
-r MAX_R (default %g)
-h cumulative histo file
-v vradvol : volume with everthing outside of MAX_R set to 0
";
    p.put_out(&doubles(text, &[o.first, o.white, o.radius]));
    Stop::Exit(status)
}

/// §2: what the program does.
fn run(
    p: &mut Process,
    o: &Options,
    [input, xfm]: [&[u8]; 2],
    out: Option<&Vec<u8>>,
    timer: Timer,
) -> Result<i32, Stop> {
    let settings = "FIRST_PERCENTILE %f\nWM_PERCENTILE    %f\nMAX_R %f\n";
    p.put_out(&doubles(settings, &[o.first, o.white, o.radius]));
    let gone = |p: &mut Process, what: &str, name: &[u8]| {
        let text = [format!("{PROGRAM}: {what} ").as_bytes(), name].concat();
        p.error_exit(codes::NO_FILE, &text)?;
        Err(Stop::Exit(1))
    };
    let Some(mut m) = Reader::default().read_named(p, input)? else {
        return gone(p, "could not read input volume", input);
    };
    let quiet = p.gerror == 0;
    let Some(lta) = transform::read(p, xfm, Kind::Named, quiet)? else {
        return gone(p, "could not read", xfm);
    };
    let mut bytes = p.mri_clone_different_type(&m, types::UCHAR)?;
    ball(p, &lta, &mut m, o.radius, &mut bytes)?;
    let mut failed = false;
    if let Some(name) = &o.ball {
        failed |= p.mri_write(&mut bytes, name, -1)? != 0;
    }

    let mut h = histogram(p, &bytes)?;
    p.histo_clear_zero_bin(&mut h);
    p.histo_make_pdf(&mut h, Output::First)?;
    let Returned::New(cdf) = p.histo_make_cdf(&mut h, Output::New)? else {
        return Err(Stop::Exit(1));
    };
    if let Some(name) = &o.histogram {
        failed |= p.histo_write_txt(&cdf, name) != 0;
    }
    let bins = [o.first, o.white].map(|f| p.histo_find_bin_with_count(&cdf, narrow(f)));
    p.put_out(format!("i1 = {}, i2 = {}\n", bins[0], bins[1]).as_bytes());

    let [x1, x2] = bins.map(|b| widen(cdf.bin(b)));
    let y1 = mul64(255.0, o.first);
    let slope = div64(sub64(WHITE, y1), sub64(x2, x1));
    let start = sub64(WHITE, mul64(x2, slope));
    if !slope.is_finite() || !start.is_finite() {
        if p.mode().fix() {
            p.note(&FS_1131, "an error");
            let head = format!(
                "{PROGRAM}: no finite mapping to uchar (bins {} and {}",
                bins[0], bins[1]
            );
            p.put_err(&doubles(
                &(head + ": %g and %g; slope %g): nothing written\n"),
                &[x1, x2, slope],
            ));
            return Ok(1);
        }
        p.note(&FS_1131, "FreeSurfer's volume of zeros");
    }
    let [low, high] = map(p, &m, slope, start, &mut bytes)?;
    drop(m);
    let line =
        "#mri_make_uchar# mapping %2.0f %2.0f to %2.0f %2.0f  :  b %g m %g : thresh %g maxsat %g";
    let zero = div64(-start, slope);
    let top = div64(sub64(255.0, start), slope);
    p.put_out(&doubles(
        line,
        &[x1, x2, y1, WHITE, start, slope, zero, top],
    ));
    p.put_out(format!(" : nzero {low} nsat {high}\n").as_bytes());

    let Some(out) = out else {
        p.note(&FS_1127, "FreeSurfer's crash");
        return Err(CRASHED);
    };
    failed |= p.mri_write(&mut bytes, out, -1)? != 0;
    if failed {
        if p.mode().fix() {
            p.note(&FS_1129, "exit status 1");
            return Ok(1);
        }
        p.note(&FS_1129, "exit status 0");
    }
    let seconds = p.nint(widen(div32(timer.milliseconds() as f32, 1000.0)));
    let (minutes, seconds) = (seconds / 60, seconds % 60);
    p.put_err(format!("type change took {minutes} minutes and {seconds} seconds.\n").as_bytes());
    Ok(0)
}

// ---------------------------------------------------------------- the ball

/// The way from a voxel to its distance from the centre of the Talairach space, in single
/// precision.
struct Distance {
    /// Voxel to scanner coordinates, and those to the Talairach space, row by row.
    voxel: [[f32; 4]; 3],
    talairach: [[f32; 4]; 3],
}

fn row(m: [[f32; 4]; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    m.map(|[a, b, c, d]| x * a + y * b + z * c + d)
}

impl Distance {
    fn of(&self, voxel: [f32; 3]) -> f64 {
        let q = row(self.talairach, row(self.voxel, voxel)).map(f64::from);
        (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt()
    }

    /// The voxels of a row inside the ball: the ends of the piece that is inside for certain, and
    /// of the one that is not outside for certain (both half open).
    fn piece(&self, y: usize, z: usize, width: usize, radius: f64) -> [usize; 4] {
        // in double precision, the row is the line `at + x along`
        let wide = |m: [[f32; 4]; 3]| m.map(|r| r.map(f64::from));
        let (v, t) = (wide(self.voxel), wide(self.talairach));
        let (y, z) = (y as f64, z as f64);
        let (mut at, mut along, mut size) = ([0.0; 3], [0.0; 3], 0.0f64);
        let p = v.map(|r| [r[0], r[1] * y + r[2] * z + r[3]]);
        let most = v.map(|r| {
            (r[0] * width as f64).abs() + (r[1] * y).abs() + (r[2] * z).abs() + r[3].abs()
        });
        for k in 0..3 {
            at[k] = t[k][3];
            let mut total = t[k][3].abs();
            for c in 0..3 {
                along[k] += t[k][c] * p[c][0];
                at[k] += t[k][c] * p[c][1];
                total += t[k][c].abs() * most[c];
            }
            size = size.max(total);
        }
        // single precision's rounding is far below this part of the numbers' size
        let margin = 1e-5 * size;
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (a, b, c) = (dot(along, along), dot(at, along), dot(at, at));
        if a < 1e-12 * (1.0 + size) {
            // the row is one point, or as good as one
            return [0, 0, 0, width];
        }
        let ends = |r: f64| {
            let d = b * b - a * (c - r * r);
            (r > 0.0 && d > 0.0).then(|| [(-b - d.sqrt()) / a, (-b + d.sqrt()) / a])
        };
        // (a number of voxels: `as` keeps it at 0 or more)
        let place = |x: f64| (x as usize).min(width);
        let Some(outer) = ends(radius + margin) else {
            return [0; 4];
        };
        let [first, last] = [place(outer[0].floor()), place(outer[1].floor() + 2.0)];
        match ends(radius - margin) {
            Some(inner) => {
                let start = place(inner[0].ceil() + 1.0).clamp(first, last);
                [
                    first,
                    start,
                    place(inner[1].floor()).clamp(start, last),
                    last,
                ]
            }
            None => [first, first, first, last],
        }
    }
}

/// §2.4: the input's voxels closer than `radius` to the centre of the Talairach space, in the
/// first frame of `out`.
fn ball(p: &mut Process, lta: &Lta, m: &mut Mri, radius: f64, out: &mut Mri) -> Result<(), Stop> {
    let direction = p.get_slice_direction(&m.geom);
    let sizes = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize);
    if direction != MRI_CORONAL {
        p.note(
            &FS_1130,
            if p.mode().fix() {
                "no error for a volume that is not coronal: nothing is computed from what it is about"
            } else {
                "an error for every voxel"
            },
        );
    }
    let says = direction != MRI_CORONAL && p.mode().reproduce();
    let plain = !says && radius < 1e6;
    let Some(quick) = (if plain { quick(p, lta, m)? } else { None }) else {
        return voxel_by_voxel(p, lta, m, radius, out, says.then_some(direction));
    };
    let [w, h, d] = sizes;
    let (Some(from), Some(to)) = (Values::of(m), out.voxels.as_deref_mut()) else {
        return Ok(());
    };
    let mut values = vec![0f32; w];
    for (r, to) in to.chunks_exact_mut(w).take(h * d).enumerate() {
        let (y, z) = (r % h, r / h);
        let [first, start, end, last] = quick.piece(y, z, w, radius);
        if first == last {
            continue;
        }
        let values = &mut values[first..last];
        from.read(r * w + first, values);
        for (x, (v, b)) in (first..).zip(values.iter().zip(&mut to[first..last])) {
            let sure = (start..end).contains(&x);
            if sure || quick.of([x as f32, y as f32, z as f32]) < radius {
                *b = to_byte(*v);
            }
        }
    }
    Ok(())
}

/// The distances' matrices, for one transform and numbers with nothing special about them. The
/// weights' `exp` sets `errno` where it underflows, first at the voxels farthest from the
/// transform's centre: the corners.
fn quick(p: &mut Process, lta: &Lta, m: &mut Mri) -> Result<Option<Distance>, Stop> {
    let [lt] = &lta.xforms[..] else {
        return Ok(None);
    };
    let sizes = [m.geom.width, m.geom.height, m.geom.depth];
    let plain = |v: f32| v.is_finite() && v.abs() < 1e6;
    let Some(l) = lt.m_l.as_ref().filter(|l| l.rows == 4 && l.cols == 4) else {
        return Ok(None);
    };
    p.voxel_to_world(&mut m.geom, 0.0, 0.0, 0.0)?;
    let cache = m
        .geom
        .i_to_r
        .map(|a| [0, 1, 2].map(|r| [0, 4, 8, 12].map(|c| a[r + c])));
    let Some(voxel) = cache else {
        return Ok(None);
    };
    let talairach = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| l.at(r, c)));
    let all = voxel.iter().chain(&talairach).flatten().copied();
    let centre = [lt.x0, lt.y0, lt.z0];
    if !all.chain(centre).all(plain)
        || !(lt.sigma.abs() > 1e-3 && plain(lt.sigma))
        || sizes.iter().any(|&n| n <= 0)
        || Values::of(m).is_none()
    {
        return Ok(None);
    }
    let distance = Distance { voxel, talairach };
    for corner in 0..8 {
        let at: [f32; 3] =
            std::array::from_fn(|a| (corner >> a & 1) as f32 * (sizes[a] - 1) as f32);
        let [x, y, z] = row(distance.voxel, at);
        p.lta_transform_at_point(lta, x, y, z, None)?;
    }
    Ok(Some(distance))
}

/// [`ball`] in FreeSurfer's order and by its functions, for whatever it may meet: several
/// transforms, numbers that are not finite, other types of voxels; with its error for every voxel
/// of a volume of slice direction `said`.
fn voxel_by_voxel(
    p: &mut Process,
    lta: &Lta,
    m: &mut Mri,
    radius: f64,
    out: &mut Mri,
    said: Option<i32>,
) -> Result<(), Stop> {
    let (mut at, mut geom) = (Matrix::zeros(4, 1, 1), m.geom.clone());
    at.set(4, 1, 1.0);
    for x in 0..geom.width {
        for y in 0..geom.height {
            for z in 0..geom.depth {
                if let Some(d) = said {
                    let what = format!("MRIvoxelToTalairachVoxel: unsupported slice direction {d}");
                    p.error_printf(codes::UNSUPPORTED, what.as_bytes());
                }
                let ras = p.voxel_to_world(&mut geom, x.into(), y.into(), z.into())?;
                let ras = ras.map(narrow);
                let l = match p.lta_transform_at_point(lta, ras[0], ras[1], ras[2], None)? {
                    Returned::New(l) => l,
                    _ => return Err(Stop::Exit(1)),
                };
                for (r, &v) in (1..).zip(&ras) {
                    at.set(r, 1, v);
                }
                let Returned::New(q) = p.matrix_multiply(Some(&l), Some(&at), None)? else {
                    return Err(Stop::Exit(1));
                };
                let [a, b, c] = [1, 2, 3].map(|r| widen(q.at(r, 1))).map(|v| mul64(v, v));
                if add64(add64(a, b), c).sqrt() < radius {
                    let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
                    p.mri_set_vox_val(out, x, y, z, 0, v, 0)?;
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the histogram and the mapping

/// `MRIhistogram(bytes, 100)`: every voxel of a volume of bytes, counted by its value first.
fn histogram(p: &mut Process, bytes: &Mri) -> Result<Histogram, Stop> {
    let mut counts = [0u64; 256];
    for piece in bytes.voxels.iter().flat_map(|v| v.chunks(1 << 16)) {
        // four counts, so that equal bytes that follow each other do not wait for one another
        let mut part = [[0u32; 256]; 4];
        let (fours, rest) = piece.as_chunks::<4>();
        for four in fours {
            for (n, &b) in part.iter_mut().zip(four) {
                n[usize::from(b)] += 1;
            }
        }
        for &b in rest {
            part[0][usize::from(b)] += 1;
        }
        for (b, n) in counts.iter_mut().enumerate() {
            *n += part.iter().map(|c| u64::from(c[b])).sum::<u64>();
        }
    }
    let used = |b: &usize| counts[*b] > 0;
    let (Some(low), Some(high)) = ((0..256).find(used), (0..256).rev().find(used)) else {
        return p.mri_histogram(bytes, BINS);
    };
    let (low, high) = (low as f32, high as f32);
    let high = if high == low { 255.0 } else { high };
    let made = p.histo_init(None, BINS, low.into(), high.into())?;
    let Returned::New(mut h) = made else {
        return p.mri_histogram(bytes, BINS);
    };
    for (b, &n) in counts.iter().enumerate().filter(|(_, n)| **n > 0) {
        let bin = p.nint(widen(div32(b as f32 - low, h.bin_size)));
        if !(0..h.nbins).contains(&bin) {
            return p.mri_histogram(bytes, BINS);
        }
        // a count in single precision that grows by 1 stays at 2^24
        let sum = f64::from(h.count(bin)) + n as f64;
        h.set_count(bin, sum.min(16_777_216.0) as f32);
    }
    Ok(h)
}

/// §2.9: `v slope + start` of every voxel of the first frame, kept within 0 and 255 and rounded;
/// how many were below and above.
fn map(p: &mut Process, m: &Mri, slope: f64, start: f64, out: &mut Mri) -> Result<[u64; 2], Stop> {
    let mut ends = [0u64; 2];
    let one = |v: f32, ends: &mut [u64; 2]| -> u8 {
        let v = f64::from(v) * slope + start;
        ends[0] += u64::from(v < 0.0);
        ends[1] += u64::from(v > 255.0);
        // (what is below 0, above 255 or no number is what `to_byte` makes of it)
        to_byte(v as f32)
    };
    let count = m.vox_per_vol as usize;
    match (Values::of(m), out.voxels.as_deref_mut()) {
        (Some(from), Some(to)) => {
            let mut values = [0f32; 1024];
            for (k, to) in to[..count].chunks_mut(values.len()).enumerate() {
                let values = &mut values[..to.len()];
                from.read(k * 1024, values);
                for (v, b) in values.iter().zip(to) {
                    *b = one(*v, &mut ends);
                }
            }
        }
        _ => {
            let g = m.geom.clone();
            for x in 0..g.width {
                for y in 0..g.height {
                    for z in 0..g.depth {
                        let v = one(p.mri_get_vox_val(m, x, y, z, 0, 0)?, &mut ends);
                        p.mri_set_vox_val(out, x, y, z, 0, v.into(), 0)?;
                    }
                }
            }
        }
    }
    Ok(ends)
}
