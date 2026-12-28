// SPDX-License-Identifier: Apache-2.0
//! `mri_fuse_segmentations` (`specs/freesurfer-longitudinal.md` §3): the first segmentation of a longitudinal run, voted by
//! all time points, each voice by how near the time point's intensity is to the input's (Sabuncu et al., MICCAI 2009).

use std::time::Instant;

use larmorx_core::defects::{FS_2088, FS_2093, FS_2094, FS_2095};
use larmorx_core::math::{exp, exp_glibc};
use larmorx_fs_core::clib::atof;
use larmorx_fs_core::io::transform::{Map, Transform};
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{div64, mul64, sub64, widen};
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::ends::failed;
use crate::formats::AnyFormat;
use crate::regrid;
use crate::segmentation::parallel;
use crate::small::Volumes;
use crate::text::doubles;
use crate::transform::apart;
use crate::voxels::{Reading, like, store};

const HELP: &[u8] = include_bytes!("mri_fuse_segmentations.help.txt");
/// The labels of the corpus callosum, and the two of white matter.
const CALLOSUM: std::ops::RangeInclusive<i32> = 251..=255;
const WHITE: [i32; 2] = [2, 41];
/// The largest label FreeSurfer has room for.
const LARGEST: i32 = 5307;
/// How far apart two volumes may be for one place.
const PLACE: f64 = 0.001;
/// How the values of a volume are taken between its voxels.
const NEAREST: i32 = 0;
const LINEAR: i32 = 1;
/// The voxels voted on at once.
const SOME: usize = 4096;

/// The command line's settings.
#[derive(Default)]
struct Options {
    segmentations: Vec<Vec<u8>>,
    /// Those without the corpus callosum.
    plain: Vec<Vec<u8>>,
    norms: Vec<Vec<u8>>,
    transforms: Vec<Vec<u8>>,
    sigma: f64,
}

/// One time point on the input's grid: its segmentation, the one without the corpus callosum, its intensities.
type Point = [Mri; 3];

fn stop<T>(p: &mut Process, code: i32, what: &[&[u8]]) -> Result<T, Stop> {
    p.error_exit(code, &[b"ERROR: ", &what.concat()[..]].concat())?;
    Err(Stop::Exit(1))
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let began = Instant::now();
    let (versions, argv) = p.handle_version_option(argv, b"mri_fuse_segmentations");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    if args.is_empty() {
        p.put_out(HELP);
        return Ok(1);
    }
    let Some((words, [input, output])) = args
        .split_last_chunk()
        .filter(|(_, l)| l.iter().all(|w| !w.starts_with(b"-")))
    else {
        return stop(p, codes::BAD_PARM, &[b"positional arguments not specified"]);
    };
    p.put_out(
        &[
            b"Input volume: ",
            &input[..],
            b"\nOutput aseg: ",
            output,
            b"\n",
        ]
        .concat(),
    );
    let o = options(p, words)?;
    if o.transforms.is_empty() {
        p.put_out(b"No transforms: assuming images are in same space\n");
    }
    let mut reader = Volumes::default();
    let first = reader.need(p, input)?;
    let mut points = Vec::new();
    for k in 0..o.segmentations.len() {
        points.push(point(p, &mut reader, &o, k, &first)?);
    }
    p.put_out(b"Fusing...\n");
    p.put_out(&doubles(
        "Smoothing temporal bias field with sigma = %2.1f\n",
        &[o.sigma],
    ));
    let run = Run {
        first,
        points,
        sigma: o.sigma,
        output,
        began,
    };
    // (labels of volumes of bytes stay bytes)
    if run.points.iter().flatten().all(|m| m.kind == types::UCHAR) {
        run.finish::<u8>(p)
    } else {
        run.finish::<u16>(p)
    }
}

/// A label in memory.
trait Label: Copy + Default + Send + Sync + Into<i32> {
    fn of(label: u16) -> Self;
}

impl Label for u8 {
    fn of(label: u16) -> u8 {
        label as u8
    }
}

impl Label for u16 {
    fn of(label: u16) -> u16 {
        label
    }
}

/// What is fused, and into which file.
struct Run<'a> {
    first: Mri,
    points: Vec<Point>,
    sigma: f64,
    output: &'a [u8],
    began: Instant,
}

impl Run<'_> {
    fn finish<L: Label>(self, p: &mut Process) -> Result<i32, Stop> {
        let Run {
            first,
            points,
            sigma,
            output,
            began,
        } = self;
        let (mut labels, mut relabelled) = voted::<L>(p, &first, &points, sigma)?;
        drop(points);
        let mut kind = first.kind;
        if first.kind == types::UCHAR && labels.par_iter().any(|&l| l.into() > 255) {
            if p.mode().fix() {
                p.note(&FS_2095, "whole numbers written");
                kind = types::INT;
            } else {
                p.note(&FS_2095, "the labels above 255 written as 255");
                labels
                    .iter_mut()
                    .filter(|l| (**l).into() > 255)
                    .for_each(|l| *l = L::of(255));
            }
        }
        relabelled += without_callosum(p, &first, &mut labels);
        p.put_out(format!("Relabeled {relabelled} CC labels\n").as_bytes());
        p.put_out(&[b"Writing fused segmentation to ", output, b"\n"].concat());
        let mut out = like(p, &first, kind, first.nframes)?;
        drop(first);
        let threads = p.io_threads();
        store(
            p,
            &mut out,
            0,
            (threads, SOME),
            || (),
            |(), k, to| {
                for (to, &l) in to.iter_mut().zip(&labels[k..]) {
                    *to = l.into() as f32;
                }
            },
        )?;
        drop(labels);
        let written = p.write_named(&mut out, output)? == 0;
        let took = began.elapsed().as_secs();
        p.put_out(
            format!(
                "Fusing took {} minutes and {} seconds\n",
                took / 60,
                took % 60
            )
            .as_bytes(),
        );
        let peak = p.vm_peak();
        p.put_out(
            format!("#VMPC# mri_fuse_segmentations VmPeak  {peak}\nmri_fuse_segmentations done\n")
                .as_bytes(),
        );
        if !written {
            let fix = p.mode().fix();
            p.note(&FS_2088, if fix { "status 1" } else { "status 0" });
            return Ok(i32::from(fix));
        }
        Ok(0)
    }
}

fn options(p: &mut Process, words: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        sigma: 3.0,
        ..Default::default()
    };
    let mut rest = words;
    while let Some((word, after)) = rest.split_first() {
        rest = after;
        let count = rest.iter().take_while(|w| !w.starts_with(b"-")).count();
        let to = match &word[..] {
            b"--aseg" | b"-a" => &mut o.segmentations,
            b"--nocc" | b"-c" => &mut o.plain,
            b"--norm" | b"-n" => &mut o.norms,
            b"--trx" | b"-t" => &mut o.transforms,
            b"--sigma" | b"-s" => {
                if count == 0 {
                    return stop(p, codes::BAD_PARM, &[b"no cross-time sigma specified"]);
                }
                o.sigma = atof(&rest[0]);
                rest = &rest[1..];
                continue;
            }
            b"--debug" | b"-d" => {
                if count < 3 {
                    return stop(p, codes::BAD_PARM, &[b"no debug voxel specified"]);
                }
                rest = &rest[3..];
                continue;
            }
            _ => return stop(p, codes::BAD_PARM, &[b"unknown argument ", word]),
        };
        to.extend_from_slice(&rest[..count]);
        rest = &rest[count..];
    }
    let n = o.segmentations.len();
    let wrong = if n == 0 {
        "no asegs specified"
    } else if o.norms.len() != n {
        "number of asegs and norm volumes do not match"
    } else if o.plain.len() != n {
        "number of asegs and no-CC-label asegs do not match"
    } else if !o.transforms.is_empty() && o.transforms.len() != n {
        "number of asegs and transforms do not match"
    } else {
        return Ok(o);
    };
    stop(p, codes::BAD_PARM, &[wrong.as_bytes()])
}

/// A time point's three volumes, in the input's space.
fn point(
    p: &mut Process,
    reader: &mut Volumes,
    o: &Options,
    k: usize,
    input: &Mri,
) -> Result<Point, Stop> {
    p.put_out(format!("Loading data for TP {}\n", k + 1).as_bytes());
    let names = [&o.segmentations[k][..], &o.plain[k], &o.norms[k]];
    let [mut labels, mut plain, mut norm] = reader.need_all(p, names)?;
    if let Some(name) = o.transforms.get(k) {
        if name == b"identity.nofile" {
            p.put_out(format!("Passing on identity.nofile for TP {}\n", k + 1).as_bytes());
        } else {
            p.put_out(format!("Resampling data for TP {}\n", k + 1).as_bytes());
            let mut t = transform(p, name, &norm, input)?;
            // (the intensities between voxels are kept as they come out, not rounded to the volume's own type)
            norm = as_floats(p, norm)?;
            for (m, how) in [
                (&mut labels, NEAREST),
                (&mut plain, NEAREST),
                (&mut norm, LINEAR),
            ] {
                *m = moved(p, &mut t, m, how)?;
            }
        }
    }
    let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    if [&labels, &plain, &norm]
        .iter()
        .any(|m| size(m) != size(input))
    {
        if p.mode().fix() {
            p.note(&FS_2093, "an error");
            let what = format!(
                "ERROR: the volumes of TP {} have another size than the input",
                k + 1
            );
            return Err(failed(p, &[what.as_bytes()]));
        }
        p.note(&FS_2093, "the voxels where the volumes have them");
    }
    Ok([labels, plain, norm])
}

/// The volume with its values in single precision.
fn as_floats(p: &mut Process, m: Mri) -> Result<Mri, Stop> {
    if m.kind == types::FLOAT {
        return Ok(m);
    }
    let threads = p.io_threads();
    let mut out = like(p, &m, types::FLOAT, m.nframes)?;
    for f in 0..m.nframes {
        let from = Reading::of(p, &m, f)?;
        store(
            p,
            &mut out,
            f,
            (threads, SOME),
            || (),
            |(), k, to| from.read(k, to),
        )?;
    }
    Ok(out)
}

/// A volume's first frame on the input's grid.
fn on<'a>(p: &mut Process, m: &'a Mri, input: &Mri) -> Result<Reading<'a>, Stop> {
    let g = &input.geom;
    if [m.geom.width, m.geom.height, m.geom.depth] == [g.width, g.height, g.depth] {
        return Reading::of(p, m, 0);
    }
    let mut out = Vec::new();
    for z in 0..g.depth {
        for y in 0..g.height {
            out.extend((0..g.width).map(|x| m.inside_vox_val(x, y, z, 0).unwrap_or_default()));
        }
    }
    Ok(Reading::of_floats(out))
}

/// The time point's transform, to the input's space.
fn transform(p: &mut Process, name: &[u8], norm: &Mri, input: &Mri) -> Result<Transform, Stop> {
    let Some(mut t) = p.transform_read(name)? else {
        return stop(p, codes::NO_FILE, &[b"could not read transform ", name]);
    };
    if let Map::Array(a) = &mut t.map
        && let Some(one) = p.lta_reduce(a)?
    {
        *a = one;
    }
    let (src, dst) = (p.transform_src_geometry(&t)?, p.transform_dst_geometry(&t)?);
    let same = |p: &mut Process, m: &Mri, g: &VolGeom| {
        let own = VolGeom {
            valid: 1,
            ..m.geom.clone()
        };
        p.vg_is_equal(&own, g, PLACE) != 0
    };
    if same(p, norm, &src) && same(p, input, &dst) {
        return Ok(t);
    }
    if same(p, norm, &dst) && same(p, input, &src) {
        p.put_out(b"Inverting transform to match MRI geometries\n");
        let (done, out, err) = apart(p, |q| q.transform_invert_replace(&mut t, Some(input)));
        p.put_out(&out);
        // (the library's line about a morph's inverse has no end yet)
        if out.ends_with(b"explicitely! ") {
            p.put_out(b"\n");
        }
        p.put_err(&err);
        done?;
        return Ok(t);
    }
    stop(p, codes::BAD_PARM, &[b"transform geometry does not match"])
}

/// A volume brought into the input's space.
fn moved(p: &mut Process, t: &mut Transform, m: &mut Mri, how: i32) -> Result<Mri, Stop> {
    let threads = p.io_threads();
    let out = match &mut t.map {
        Map::Array(a) => regrid::by_array(p, m, None, a, how, threads)?,
        Map::Morph(_) => p.transform_apply_type(t, m, None, how)?,
    };
    match out {
        VolOut::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// What the time points say of some voxels: each one's labels, and how far its intensities are from the input's.
struct Voices {
    labels: Vec<u16>,
    apart: Vec<f64>,
}

/// The label with the largest voice above 0, the smallest of several; 0 without one. `votes`: each time point's label and
/// voice, in their order.
fn winner(votes: impl Iterator<Item = (u16, f64)> + Clone) -> u16 {
    let mut best = (0, 0.0);
    let mut first = true;
    let mut rest = votes;
    while let Some((label, voice)) = rest.next() {
        // (a label that has been counted from an earlier time point on has a larger voice there, or the same)
        let mut sum = voice;
        let mut alone = true;
        for (other, more) in rest.clone() {
            if other == label {
                sum += more;
            } else {
                alone = false;
            }
        }
        if sum > best.1 || (sum == best.1 && sum > 0.0 && label < best.0) {
            best = (label, sum);
        }
        if first && alone {
            break;
        }
        first = false;
    }
    best.0
}

/// The vote at every voxel, and how many labels of the corpus callosum gave way to the segmentation without it.
fn voted<L: Label>(
    p: &mut Process,
    input: &Mri,
    points: &[Point],
    sigma: f64,
) -> Result<(Vec<L>, usize), Stop> {
    let values = Reading::of(p, input, 0)?;
    let threads = p.io_threads();
    let mut sides = Vec::new();
    for point in points {
        let [labels, plain, norm] = point;
        sides.push([
            on(p, labels, input)?,
            on(p, plain, input)?,
            on(p, norm, input)?,
        ]);
    }
    if !sides
        .iter()
        .all(|[labels, ..]| labels.all_of(threads, |v| (0..=LARGEST).contains(&(v as i32))))
    {
        p.note(&FS_2094, "an error (FreeSurfer writes past its table)");
        let what = format!("ERROR: only labels from 0 to {LARGEST} can be fused");
        return Err(failed(p, &[what.as_bytes()]));
    }
    let power = if p.mode().reproduce() { exp_glibc } else { exp };
    let sharp = sigma.abs() < 1e-7;
    let twice = mul64(mul64(2.0, sigma), sigma);
    // (below this distance, squared, a voice is above 0 for certain: C's `exp` gives 0 from about -745.13 on)
    let heard = if sharp { 0.0 } else { mul64(740.0, twice) };
    let mut out = vec![L::default(); values.count()];
    let room = || Voices {
        labels: vec![0; SOME * sides.len()],
        apart: vec![0.0; SOME * sides.len()],
    };
    let some = |room: &mut Voices, (k, to): (usize, &mut [L])| -> usize {
        let start = k * SOME;
        let n = to.len();
        let Voices { labels, apart } = room;
        let mut read = [0f32; SOME];
        let mut changed = 0;
        for ([segmentation, plain, _], labels) in sides.iter().zip(labels.chunks_mut(SOME)) {
            segmentation.read(start, &mut read[..n]);
            let mut callosum = false;
            for (to, v) in labels.iter_mut().zip(&read[..n]) {
                *to = *v as i32 as u16;
                callosum |= CALLOSUM.contains(&i32::from(*to));
            }
            if callosum {
                plain.read(start, &mut read[..n]);
                for (label, plain) in labels.iter_mut().zip(&read[..n]) {
                    let plain = *plain as i32;
                    if CALLOSUM.contains(&i32::from(*label)) && WHITE.contains(&plain) {
                        *label = plain as u16;
                        changed += 1;
                    }
                }
            }
        }
        // where every time point has the same label it wins if any is heard, and 0 wins in any case
        let mut disputed = [false; SOME];
        let (first, others) = labels.split_at(SOME);
        for other in others.chunks(SOME) {
            for ((d, a), b) in disputed[..n].iter_mut().zip(first).zip(other) {
                *d |= a != b;
            }
        }
        if !disputed[..n].contains(&true) && first[..n].iter().all(|&l| l == 0) {
            return changed;
        }
        let mut v = [0f32; SOME];
        values.read(start, &mut v[..n]);
        let mut near = [false; SOME];
        for ([_, _, norm], apart) in sides.iter().zip(apart.chunks_mut(SOME)) {
            norm.read(start, &mut read[..n]);
            for (((d, near), n), v) in apart.iter_mut().zip(&mut near[..n]).zip(&read).zip(&v) {
                *d = sub64(widen(*n), widen(*v));
                *near |= mul64(*d, *d) < heard;
            }
        }
        for (i, to) in to.iter_mut().enumerate() {
            *to = L::of(if !disputed[i] && (near[i] || first[i] == 0) {
                first[i]
            } else {
                winner((0..sides.len()).map(|point| {
                    let d = apart[point * SOME + i];
                    let voice = if sharp {
                        f64::from(u8::from(d.abs() < 1e-7))
                    } else if d == 0.0 {
                        1.0
                    } else {
                        power(div64(-mul64(d, d), twice))
                    };
                    (labels[point * SOME + i], voice)
                }))
            });
        }
        changed
    };
    let changed = parallel(threads, || {
        out.par_chunks_mut(SOME)
            .enumerate()
            .map_init(room, some)
            .sum()
    });
    Ok((out, changed))
}

/// The corpus callosum's voxels that are left made the white matter that most of their neighbours are, x outermost and
/// each seen by the next; how many.
fn without_callosum<L: Label>(p: &mut Process, input: &Mri, labels: &mut [L]) -> usize {
    let [w, h, d] =
        [input.geom.width, input.geom.height, input.geom.depth].map(|n| n.max(0) as usize);
    let place = |[x, y, z]: [usize; 3]| x + w * (y + h * z);
    let mut left: Vec<[usize; 3]> = labels
        .iter()
        .enumerate()
        .filter(|(_, l)| CALLOSUM.contains(&(**l).into()))
        .map(|(k, _)| [k % w, k / w % h, k / w / h])
        .collect();
    left.sort_unstable();
    let (mut changed, mut said) = (0, Vec::new());
    for at in left {
        let near = |v: usize, n: usize| [v.saturating_sub(1), v, (v + 1).min(n - 1)];
        let mut sides = [0usize; 2];
        for x in near(at[0], w) {
            for y in near(at[1], h) {
                for z in near(at[2], d) {
                    let l: i32 = labels[place([x, y, z])].into();
                    for (n, white) in sides.iter_mut().zip(WHITE) {
                        *n += usize::from(l == white);
                    }
                }
            }
        }
        let l = &mut labels[place(at)];
        if sides[0] > sides[1] {
            *l = L::of(WHITE[0] as u16);
        } else if sides[1] > 0 {
            *l = L::of(WHITE[1] as u16);
        } else {
            let [x, y, z] = at;
            said.extend_from_slice(b"ERROR: could not determine a label for relabeling\n");
            let l: i32 = (*l).into();
            said.extend_from_slice(format!("CC label ({l}) at xyz {x} {y} {z}\n").as_bytes());
            continue;
        }
        changed += 1;
    }
    p.put_out(&said);
    changed
}
