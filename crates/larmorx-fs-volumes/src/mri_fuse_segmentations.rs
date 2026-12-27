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
use crate::input::Reader;
use crate::segmentation::parallel;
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

/// One time point: its two segmentations and its intensities on the input's grid.
struct Point {
    labels: Vec<i32>,
    plain: Vec<i32>,
    norm: Vec<f32>,
}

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
    let mut reader = Reader::default();
    let first = reader.read_named(p, input)?.ok_or(Stop::Exit(1))?;
    let mut points = Vec::new();
    for k in 0..o.segmentations.len() {
        points.push(point(p, &mut reader, &o, k, &first)?);
    }
    p.put_out(b"Fusing...\n");
    p.put_out(&doubles(
        "Smoothing temporal bias field with sigma = %2.1f\n",
        &[o.sigma],
    ));
    let (mut labels, mut relabelled) = voted(p, &first, &points, o.sigma)?;
    let bytes = first.kind == types::UCHAR;
    let mut kind = first.kind;
    if bytes && labels.iter().any(|&l| l > 255) {
        if p.mode().fix() {
            p.note(&FS_2095, "whole numbers written");
            kind = types::INT;
        } else {
            p.note(&FS_2095, "the labels above 255 written as 255");
            labels.iter_mut().for_each(|l| *l = (*l).min(255));
        }
    }
    relabelled += without_callosum(p, &first, &mut labels);
    p.put_out(format!("Relabeled {relabelled} CC labels\n").as_bytes());
    p.put_out(&[b"Writing fused segmentation to ", &output[..], b"\n"].concat());
    let mut out = like(p, &first, kind, first.nframes)?;
    let threads = p.io_threads();
    store(
        p,
        &mut out,
        0,
        (threads, SOME),
        || (),
        |(), k, to| {
            for (to, &l) in to.iter_mut().zip(&labels[k..]) {
                *to = l as f32;
            }
        },
    )?;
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
    reader: &mut Reader,
    o: &Options,
    k: usize,
    input: &Mri,
) -> Result<Point, Stop> {
    p.put_out(format!("Loading data for TP {}\n", k + 1).as_bytes());
    let mut read = |p: &mut Process, name: &[u8]| reader.read_named(p, name)?.ok_or(Stop::Exit(1));
    let mut labels = read(p, &o.segmentations[k])?;
    let mut plain = read(p, &o.plain[k])?;
    let mut norm = read(p, &o.norms[k])?;
    if let Some(name) = o.transforms.get(k) {
        if name == b"identity.nofile" {
            p.put_out(format!("Passing on identity.nofile for TP {}\n", k + 1).as_bytes());
        } else {
            p.put_out(format!("Resampling data for TP {}\n", k + 1).as_bytes());
            let mut t = transform(p, name, &norm, input)?;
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
    Ok(Point {
        labels: on(p, &labels, input)?
            .into_iter()
            .map(|v| v as i32)
            .collect(),
        plain: on(p, &plain, input)?
            .into_iter()
            .map(|v| v as i32)
            .collect(),
        norm: on(p, &norm, input)?,
    })
}

/// A volume's first frame on the input's grid.
fn on(p: &mut Process, m: &Mri, input: &Mri) -> Result<Vec<f32>, Stop> {
    let g = &input.geom;
    if [m.geom.width, m.geom.height, m.geom.depth] == [g.width, g.height, g.depth] {
        let threads = p.io_threads();
        return crate::voxels::frame(p, m, 0, threads);
    }
    let mut out = Vec::new();
    for z in 0..g.depth {
        for y in 0..g.height {
            out.extend((0..g.width).map(|x| m.inside_vox_val(x, y, z, 0).unwrap_or_default()));
        }
    }
    Ok(out)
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
    let out = p.transform_apply_type(t, m, None, how)?;
    match out {
        VolOut::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// The voices of the labels at a voxel, few and mostly one.
#[derive(Default)]
struct Voices(Vec<(i32, f64)>);

impl Voices {
    fn add(&mut self, label: i32, p: f64) {
        match self.0.iter_mut().find(|v| v.0 == label) {
            Some(v) => v.1 += p,
            None => self.0.push((label, p)),
        }
    }

    /// The label with the largest voice above 0, the smallest of several; 0 without one.
    fn winner(&mut self) -> i32 {
        let mut best = (0, 0.0);
        for (label, p) in self.0.drain(..) {
            if p > best.1 || (p == best.1 && p > 0.0 && label < best.0) {
                best = (label, p);
            }
        }
        best.0
    }
}

/// The vote at every voxel, and how many labels of the corpus callosum gave way to the segmentation without it.
fn voted(
    p: &mut Process,
    input: &Mri,
    points: &[Point],
    sigma: f64,
) -> Result<(Vec<i32>, usize), Stop> {
    let values = Reading::of(p, input, 0)?;
    let odd = points
        .iter()
        .flat_map(|t| &t.labels)
        .find(|l| !(0..=LARGEST).contains(*l));
    if let Some(l) = odd {
        p.note(&FS_2094, "an error (FreeSurfer writes past its table)");
        return Err(failed(
            p,
            &[format!("ERROR: a label of {l}: only 0 to {LARGEST} can be fused").as_bytes()],
        ));
    }
    let power = if p.mode().reproduce() { exp_glibc } else { exp };
    let sharp = sigma.abs() < 1e-7;
    let twice = mul64(mul64(2.0, sigma), sigma);
    let threads = p.io_threads();
    let mut out = vec![0i32; values.count()];
    let some = |(k, to): (usize, &mut [i32])| -> usize {
        let start = k * SOME;
        let mut v = [0f32; SOME];
        values.read(start, &mut v[..to.len()]);
        let (mut voices, mut changed) = (Voices::default(), 0);
        for (i, to) in to.iter_mut().enumerate() {
            for t in points {
                let mut label = t.labels[start + i];
                let plain = t.plain[start + i];
                if CALLOSUM.contains(&label) && WHITE.contains(&plain) {
                    label = plain;
                    changed += 1;
                }
                let d = sub64(widen(t.norm[start + i]), widen(v[i]));
                let voice = if sharp {
                    f64::from(u8::from(d.abs() < 1e-7))
                } else if d == 0.0 {
                    1.0
                } else {
                    power(div64(-mul64(d, d), twice))
                };
                voices.add(label, voice);
            }
            *to = voices.winner();
        }
        changed
    };
    let changed = parallel(threads, || {
        out.par_chunks_mut(SOME).enumerate().map(some).sum()
    });
    Ok((out, changed))
}

/// The corpus callosum's voxels that are left made the white matter that most of their neighbours are, x outermost and
/// each seen by the next; how many.
fn without_callosum(p: &mut Process, input: &Mri, labels: &mut [i32]) -> usize {
    let [w, h, d] =
        [input.geom.width, input.geom.height, input.geom.depth].map(|n| n.max(0) as usize);
    let place = |[x, y, z]: [usize; 3]| x + w * (y + h * z);
    let mut left: Vec<[usize; 3]> = labels
        .iter()
        .enumerate()
        .filter(|(_, l)| CALLOSUM.contains(*l))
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
                    let l = labels[place([x, y, z])];
                    for (n, white) in sides.iter_mut().zip(WHITE) {
                        *n += usize::from(l == white);
                    }
                }
            }
        }
        let l = &mut labels[place(at)];
        if sides[0] > sides[1] {
            *l = WHITE[0];
        } else if sides[1] > 0 {
            *l = WHITE[1];
        } else {
            let [x, y, z] = at;
            said.extend_from_slice(b"ERROR: could not determine a label for relabeling\n");
            said.extend_from_slice(format!("CC label ({l}) at xyz {x} {y} {z}\n").as_bytes());
            continue;
        }
        changed += 1;
    }
    p.put_out(&said);
    changed
}
