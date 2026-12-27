// SPDX-License-Identifier: Apache-2.0
//! The programs of their own among `mri_vol2surf`'s options (spec §5): each runs where it is read and ends the program.

use std::io::Write;

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{
    FS_1986, FS_1988, FS_1989, FS_1994, FS_2358, FS_2359, FS_2360, FS_2361, FS_2364,
};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, VolGeom, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, fours};
use larmorx_fs_surf::threads::pieces;
use larmorx_fs_surf::{Shape, Surface, names, read};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::apart::each_apart;
use crate::files;
use crate::mri_segreg::product;
use crate::nearest::{Cells, Search};

use super::options::{Interpolation, Options};
use super::reading::{How, Source};
use super::sample::{self, Gather, Rounding};
use crate::speech::{CRASHED, fail, number, refuse, say, told};

/// The vertices of a job.
const PIECE: usize = 1024;
/// `MRISsampleProfile`'s most points: a step that small does not lead anywhere in any time.
const MOST: usize = 1_000_000;

const PROFILE: &[u8] = b"USAGE: --profile surf vol dist delta sigma interp output";
const VOL2SURF: &[u8] =
    b"USAGE: --vol2surf vol surf projtype projdist projmap reg vsm interp output
 projtype 0=absdist, 1=frac (if 0, projmap arg will be ignored)
 projmap : map to get the values for projection (usually thickness)
 reg : LTA registration file (or 'regheader', surf must have vol geom) 
   LTA files can go in either direction if surf has a valid vol geom
 vsm : voxel shift map for B0 correction (or 'novsm')
 interp 0=nearest, 1=trilin, 5=cubicbspline
 To include a vsmlta, spec --vsm-reg before --vol2surf";
const POINT_SET: &[u8] = b"USAGE: --norm-pointset surf vtxno dist delta output";
const CLOSEST: &[u8] = b"USAGE: --closest-vertex x y z coords ltafile surf outfile\n  coords: 1=scanner,2=tkreg, ltafile=nofile for not using lta, outfile can be nofile too";

/// The program `name` with the words after it: how it ends.
pub(crate) fn run(p: &mut Process, o: &Options, name: &[u8], after: &[Vec<u8>]) -> Stop {
    let needs = |p: &mut Process, n: usize, usage: &[u8], more: &str| {
        if after.len() >= n {
            return None;
        }
        let text = format!(" requires {n} args{more}\n");
        p.put_out(&[b"ERROR: ", name, text.as_bytes(), usage].concat());
        if name != b"--vol2surf" {
            p.put_out(b"\n");
        }
        Some(Stop::Exit(1))
    };
    let ended = match name {
        b"--v2slabel" => labels(p, after),
        b"--profile" => match needs(p, 7, PROFILE, "") {
            Some(stop) => Err(stop),
            None => profile(p, after),
        },
        b"--vol2surf" => match needs(p, 9, VOL2SURF, "") {
            Some(stop) => Err(stop),
            None => alternative(p, o, after),
        },
        b"--norm-pointset" => match needs(p, 5, POINT_SET, "") {
            Some(stop) => Err(stop),
            None => point_set(p, after),
        },
        _ => {
            let many = format!(" ({})", after.len());
            if after.len() < 7 {
                p.put_out(format!("ERROR: --closest-vertex requires  7 args{many}\n").as_bytes());
                say(p, &[CLOSEST]);
                Err(Stop::Exit(1))
            } else {
                closest(p, after)
            }
        }
    };
    ended.map_or_else(|stop| stop, Stop::Exit)
}

/// Words that must be numbers: FreeSurfer goes on with what its memory held (FS-2358).
fn numbers<const N: usize>(p: &mut Process, words: &[Vec<u8>]) -> Result<[f64; N], Stop> {
    let mut to = [0.0; N];
    for (x, w) in to.iter_mut().zip(words) {
        *x = match sscanf_f64(w) {
            Some(v) => v,
            None => {
                p.note(&FS_2358, "an error");
                return Err(fail(p, &[b"ERROR: ", w, b" is no number"]));
            }
        };
    }
    Ok(to)
}

fn whole(p: &mut Process, word: &[u8]) -> Result<i32, Stop> {
    match sscanf_i32(word) {
        Some(v) => Ok(v),
        None => {
            p.note(&FS_2358, "an error");
            Err(fail(p, &[b"ERROR: ", word, b" is no number"]))
        }
    }
}

/// A surface with its vertices' normals.
fn skin(p: &mut Process, name: &[u8]) -> Result<(Surface, Vec<Four>), Stop> {
    let s = read::mris_read(p, name, true)?.ok_or(Stop::Exit(1))?;
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    shape.measure_normals_alone(p);
    Ok((s, shape.normal))
}

fn inverse(p: &mut Process, m: &Matrix) -> Result<Matrix, Stop> {
    match p.matrix_inverse(Some(m), None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// From a surface's coordinates to a volume's voxels by the geometry both hold (`specs/freesurfer-io.md` §87).
fn to_voxels(p: &mut Process, s: &Surface, volume: &VolGeom) -> Result<Matrix, Stop> {
    let g = if s.geometry.valid != 0 {
        &s.geometry
    } else {
        volume
    };
    let from = p.vox2ras_tkreg(g)?;
    let from = inverse(p, &from)?;
    let scanner = p.vox2ras_scanner(g, 0, false)?;
    let scanner = product(&scanner, &from);
    let to = p.vox2ras_scanner(volume, 0, false)?;
    let to = inverse(p, &to)?;
    Ok(product(&to, &scanner))
}

/// A point through a matrix, the sums in `float`.
fn through(m: &Matrix, at: [f64; 3]) -> [f64; 3] {
    let at = at.map(narrow);
    std::array::from_fn(|r| {
        let r = r as i32 + 1;
        let row = [1, 2, 3, 4].map(|c| m.at(r, c));
        f64::from(row[0] * at[0] + row[1] * at[1] + row[2] * at[2] + row[3])
    })
}

/// What `MRISsampleProfile` samples.
struct Profile<'a> {
    from: f64,
    to: f64,
    step: f64,
    sigma: f64,
    /// FreeSurfer's number of the interpolation.
    how: i32,
    /// The distances' factors, one a vertex.
    by: Option<&'a [f32]>,
}

/// The points of a range, each the one before and the step in `double`.
fn distances(p: &mut Process, from: f64, to: f64, step: f64) -> Result<Vec<f64>, Stop> {
    let mut list = Vec::new();
    let mut d = from;
    while d <= to {
        list.push(d);
        let next = d + step;
        if next.partial_cmp(&d) != Some(std::cmp::Ordering::Greater) || list.len() > MOST {
            p.note(&FS_1994, "an error: the step does not lead on");
            return Err(fail(p, &[b"ERROR: the step must be above 0"]));
        }
        d = next;
    }
    Ok(list)
}

/// The values of a volume along the vertices' normals, a frame a distance.
fn sampled(
    p: &mut Process,
    s: &Surface,
    normal: &[Four],
    volume: &Mri,
    w: &Profile,
) -> Result<Mri, Stop> {
    let list = distances(p, w.from, w.to, w.step)?;
    if list.is_empty() && !told(p, &FS_2359, "nothing sampled", "an error") {
        return Err(fail(
            p,
            &[b"ERROR: no point from the first distance to the last"],
        ));
    }
    let mut line = b"MRISsampleProfile(): ".to_vec();
    for v in [w.from, w.to, w.step, w.sigma] {
        line.extend(number(v));
        line.push(b' ');
    }
    line.extend(format!("{} {}", w.how, list.len()).as_bytes());
    say(p, &[&line]);
    let n = s.position.len();
    let mut to = p.mri_alloc_sequence(n as i32, 1, 1, types::FLOAT, list.len() as i32)?;
    let m = to_voxels(p, s, &volume.geom)?;
    let extent = [0, 1, 2].map(|k| volume.geom.extent(k).max(0) as usize);
    let g = &volume.geom;
    let uneven = g.xsize != g.ysize || g.xsize != g.zsize;
    let by_length = w.sigma >= 0.0
        && uneven
        && !told(
            p,
            &FS_2361,
            "the derivative by the columns' size",
            "the derivative by each normal's own length in voxels",
        );
    let per_mm = (!by_length).then_some(f64::from(g.xsize));
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let bytes = to.voxels.as_deref_mut().unwrap_or_default();
    let jobs: Vec<_> = (bytes.as_chunks_mut::<4>().0.chunks_mut(n.max(1)).zip(&list))
        .flat_map(|(frame, &d)| pieces(frame, PIECE).into_iter().map(move |j| (d, j)))
        .collect();
    each_apart(p, threads, jobs, |quiet, (d, (first, piece))| {
        for (k, to) in piece.iter_mut().enumerate() {
            let v = first + k;
            let d = d * w.by.map_or(1.0, |b| f64::from(b[v]));
            let (at, normal) = (s.position.at(v), &normal[v]);
            let at: [f64; 3] = std::array::from_fn(|k| f64::from(at[k]) + d * f64::from(normal[k]));
            let c = through(&m, at);
            let single = c.map(|c| c as f32);
            let mut value = 0.0;
            let [x, y, z] = c;
            let done = if w.sigma >= 0.0 {
                // (a point outside too: its values are the volume's edge's)
                let end = std::array::from_fn(|k| at[k] + f64::from(normal[k]));
                let end = through(&m, end);
                let u: [f64; 3] = std::array::from_fn(|k| end[k] - c[k]);
                let length = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
                let [a, b, c] = u.map(|u| u / length);
                let sigma = w.sigma;
                let done = quiet.mri_sample_volume_derivative_scale(
                    volume, x, y, z, a, b, c, &mut value, sigma,
                );
                // from a voxel's length along the normal to a millimetre's
                match per_mm {
                    Some(size) => value /= size,
                    None => value *= length,
                }
                done
            } else if sample::place(extent, Rounding::Round, single).inside() {
                quiet.mri_sample_volume_type(volume, x, y, z, &mut value, w.how)
            } else {
                continue;
            };
            done?;
            *to = narrow(value).to_le_bytes();
        }
        Ok(())
    })?;
    Ok(to)
}

/// `--profile`.
fn profile(p: &mut Process, w: &[Vec<u8>]) -> Result<i32, Stop> {
    let (s, normal) = skin(p, &w[0])?;
    let volume = p.mri_read_whole(&w[1])?.ok_or(Stop::Exit(1))?;
    let [dist, mut step, sigma] = numbers(p, &w[2..5])?;
    if step <= 0.0 {
        step = f64::from(volume.geom.xsize) / 2.0;
    }
    let Some(how) = Interpolation::of(&w[5]) else {
        let tail = b" not recog, use nearest, trilinear, tli, sinc, or cubic0";
        return Err(refuse(p, &[b"Interp string ", &w[5], tail]));
    };
    let how = match how {
        // (this sampler's cubic is not the B-splines')
        Interpolation::Cubic => 3,
        h => h as i32,
    };
    let [a, b, c] = [dist, step, sigma].map(number);
    let tail = format!(" {how}");
    let text: [&[u8]; 9] = [
        b"dist ",
        &a,
        b", delta=",
        &b,
        b", sigma=",
        &c,
        b", interp ",
        &w[5],
        tail.as_bytes(),
    ];
    say(p, &text);
    let want = Profile {
        from: -dist,
        to: dist,
        step,
        sigma,
        how,
        by: None,
    };
    let mut to = sampled(p, &s, &normal, &volume, &want)?;
    to.tr = step as f32;
    let status = p.write_named(&mut to, &w[6])?;
    if status != 0 {
        return Ok(status & 0xff);
    }
    say(p, &[b"freeview -f ", &w[0], b":overlay=", &w[6]]);
    p.put_out(b"mri_vol2surf --profile done\n");
    Ok(0)
}

/// `--v2slabel`: the segment each vertex lies next to.
fn labels(p: &mut Process, w: &[Vec<u8>]) -> Result<i32, Stop> {
    let short = w.len() < 8;
    if short && !told(p, &FS_1986, "FreeSurfer's crash", "an error") {
        return Err(refuse(p, &[b"ERROR: --v2slabel requires 8 args"]));
    }
    // (FreeSurfer reads what there is before it misses the others)
    let read = |k: usize| w.get(k).ok_or(CRASHED);
    let seg = p.mri_read_whole(read(0)?)?.ok_or(Stop::Exit(1))?;
    let (s, normal) = skin(p, read(1)?)?;
    if short {
        return Err(CRASHED);
    }
    let [inwards, outwards, step] = numbers(p, &w[2..5])?;
    let n = s.position.len();
    let map = if w[5] == b"ignore" {
        None
    } else {
        let m = p.mri_read_whole(&w[5])?.ok_or(Stop::Exit(1))?;
        Some(files::first_frame(&m))
    };
    let want = Profile {
        from: -inwards,
        to: outwards,
        step,
        sigma: -1.0,
        how: 0,
        by: map.as_deref(),
    };
    let mut values = sampled(p, &s, &normal, &seg, &want)?;
    let list = distances(p, want.from, want.to, step)?;
    // the step nearest to the surface
    let (mut near, mut least) = (0, f64::INFINITY);
    for (k, &d) in list.iter().enumerate() {
        if d.abs() < least {
            (near, least) = (k, d.abs());
        }
        let [a, b] = [d, least].map(number);
        let (first, last) = (format!("n={k} d="), format!(" nd0={near}"));
        say(p, &[first.as_bytes(), &a, b" dmin=", &b, last.as_bytes()]);
    }
    let bytes = values
        .voxels
        .as_deref()
        .unwrap_or_default()
        .as_chunks::<4>()
        .0;
    let at = |k: usize, v: usize| f32::from_le_bytes(bytes[k * n + v]);
    let mut to = p.mri_alloc_sequence(n as i32, 1, 1, types::INT, 1)?;
    p.mri_copy_header(&seg, Some(&mut to))?;
    let mut found = 0;
    for (v, x) in to
        .voxels
        .as_deref_mut()
        .unwrap_or_default()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let outside = near..list.len();
        let inside = (1..near.min(list.len())).rev();
        if let Some(k) = outside.chain(inside).find(|&k| at(k, v) > 0.0) {
            *x = (at(k, v) as i32).to_le_bytes();
            found += 1;
        }
    }
    p.put_out(format!("nfound tot {found}, nd0 = {near}\n").as_bytes());
    if p.write_named(&mut to, &w[6])? != 0 {
        return Ok(1);
    }
    let profile = w[7] != b"ignore" && p.write_named(&mut values, &w[7])? != 0;
    Ok(i32::from(profile))
}

/// `--norm-pointset`: a vertex and the points of its normal.
fn point_set(p: &mut Process, w: &[Vec<u8>]) -> Result<i32, Stop> {
    let (s, normal) = skin(p, &w[0])?;
    let vertex = whole(p, &w[1])?;
    let [dist, step] = numbers(p, &w[2..4])?;
    let known = usize::try_from(vertex)
        .ok()
        .filter(|&v| v < s.position.len());
    let Some(v) = known else {
        p.note(&FS_1989, format!("vertex {vertex}: an error"));
        let text = format!(" has no vertex {vertex}");
        return Err(fail(p, &[b"ERROR: ", &w[0], text.as_bytes()]));
    };
    let [a, b] = [dist, step].map(number);
    let first = format!("vtxno = {vertex}, dist ");
    let title: [&[u8]; 4] = [first.as_bytes(), &a, b", delta=", &b];
    let (at, out) = (s.position.at(v), normal[v]);
    let three = |x: [f64; 3]| {
        let [a, b, c] = x.map(number);
        [&a[..], b" ", &b, b" ", &c].concat()
    };
    let list = distances(p, -dist, dist, step)?;
    let Ok(mut file) = std::fs::File::create(path_of(&w[4])) else {
        return Err(refuse(p, &[b"ERROR: opening ", &w[4], b" for writing"]));
    };
    say(p, &title);
    let mut set = Vec::new();
    let mut lines = Vec::new();
    for (k, d) in [0.0].into_iter().chain(list.iter().copied()).enumerate() {
        let x: [f64; 3] = std::array::from_fn(|k| f64::from(at[k]) + d * f64::from(out[k]));
        let own = three(at.map(f64::from));
        let along = three([out[0], out[1], out[2]].map(f64::from));
        lines.extend(format!("{vertex} {k:3} ").as_bytes());
        lines.extend(sprintf_f64(b"%6.4f ", d));
        lines.extend([&own[..], b"   ", &along, b"  ", &three(x), b"\n"].concat());
        set.extend(three(x));
        set.push(b'\n');
    }
    set.extend(format!("info\nnumpoints {}\nuseRealRAS 0\n", list.len() + 1).as_bytes());
    p.put_out(&lines);
    if file.write_all(&set).is_err() {
        return Err(refuse(p, &[b"ERROR: opening ", &w[4], b" for writing"]));
    }
    p.put_out(b"mri_vol2surf --norm-pointset done\n");
    Ok(0)
}

/// Which end of a transform a geometry is.
fn end(p: &mut Process, lta: &Lta, g: &VolGeom, threshold: f64) -> [bool; 2] {
    let ends = [
        lta.xforms.first().map(|t| &t.src),
        lta.xforms.last().map(|t| &t.dst),
    ];
    ends.map(|e| {
        e.is_some_and(|e| {
            let mut own = VolGeom::default();
            p.get_vol_geom(g, &mut own);
            p.vg_is_equal(&own, e, threshold) != 0
        })
    })
}

/// `--closest-vertex`: the vertex nearest to a point.
fn closest(p: &mut Process, w: &[Vec<u8>]) -> Result<i32, Stop> {
    let point: [f64; 3] = numbers(p, &w[..3])?;
    let space = whole(p, &w[3])?;
    let mut lta = None;
    if w[4] != b"nofile" {
        lta = Some(
            p.lta_read_ex(&w[4], &mut FileSystem)?
                .ok_or(Stop::Exit(1))?,
        );
    }
    let s = read::mris_read(p, &w[5], true)?.ok_or(Stop::Exit(1))?;
    let g = s.geometry.clone();
    // from the point's coordinates to the surface's
    let (mut tkregister, mut scanner) = (None, None);
    match &mut lta {
        None if g.valid != 1 && !told(p, &FS_2364, "FreeSurfer's end", "none is needed") => {
            if space == 1 {
                let text = b" holds no volume's geometry, which scanner coordinates need";
                return Err(fail(p, &[b"ERROR: ", &w[5], text]));
            }
        }
        None => {
            let from = p.vox2ras_scanner(&g, 0, false)?;
            let from = match p.matrix_inverse(Some(&from), None)? {
                Returned::New(m) => Some(m),
                _ => None,
            };
            let to = p.vox2ras_tkreg(&g)?;
            // (a geometry of nothing: the library's end of the program, and its lines for a matrix FreeSurfer makes twice)
            if from.is_none() {
                p.vox2ras_tkreg(&g)?;
            }
            let m = p.matrix_multiply(Some(&to), from.as_ref(), None)?;
            let Returned::New(m) = m else {
                return Err(Stop::Exit(1));
            };
            scanner = Some(m);
        }
        Some(l) => {
            let is = end(p, l, &g, 1e-3);
            let mut between = l.clone();
            if is[0] && !is[1] {
                p.put_out(b"ClosestVertex::InitMatrices(): inverting LTA\n");
                p.lta_invert(&mut between, LtaInto::Itself)?;
            }
            if is == [false; 2] {
                p.put_out(b"ERROR: ClosestVertex::InitMatrices(): surf volgeom does not match either LTA src or dst\n");
                if !told(p, &FS_1988, "the point as it is", "an error") {
                    return Err(Stop::Exit(1));
                }
            } else {
                // (the orders of the products are FreeSurfer's: the last printed digits hang on them)
                let mut register = between.clone();
                p.lta_change_type(&mut register, lta_type::REGISTER_DAT)?;
                let m = register.xforms.first().and_then(|t| t.m_l.clone());
                tkregister = Some(inverse(p, &m.ok_or(Stop::Exit(1))?)?);
                p.lta_change_type(&mut between, lta_type::LINEAR_RAS_TO_RAS)?;
                p.lta_change_type(&mut between, lta_type::LINEAR_VOX_TO_VOX)?;
                let first = between.xforms.first().ok_or(Stop::Exit(1))?;
                let source = first.src.clone();
                let voxels = first.m_l.clone().ok_or(Stop::Exit(1))?;
                let to = product(&p.vox2ras_tkreg(&g)?, &voxels);
                let from = p.vox2ras_tkreg(&source)?;
                let m = product(&to, &inverse(p, &from)?);
                let native = p.vox2ras_scanner(&source, 0, false)?;
                scanner = Some(product(&product(&m, &from), &inverse(p, &native)?));
            }
        }
    }
    p.put_out(b"Closest Vertex\n");
    match &lta {
        None => p.put_out(b"LTA is NULL\n"),
        Some(l) => {
            p.put_out(b"LTA -----------------------------\n");
            p.lta_print(l)?;
        }
    }
    for (name, m) in [("Tkreg2Tkreg", &tkregister), ("Scanner2Tkreg", &scanner)] {
        match m {
            None => p.put_out(format!("{name} is NULL\n").as_bytes()),
            Some(m) => {
                p.put_out(format!("{name} -----------------------------\n").as_bytes());
                p.matrix_print(Some(false), Some(m), 5);
            }
        }
    }
    let by = match space {
        1 => &scanner,
        2 => &tkregister,
        _ => {
            let text = format!("ERROR: coordtype = {space}, must be 1 or 2");
            return Err(refuse(p, &[text.as_bytes()]));
        }
    };
    let moved = by.as_ref().map_or(point, |m| through(m, point));
    for (what, v) in [("Input: ", point), ("Xformed: ", moved)] {
        let [a, b, c] = v.map(|v| sprintf_f64(b"%6.2f", v));
        say(
            p,
            &[b"Closest(): ", what.as_bytes(), &a, b" ", &b, b" ", &c],
        );
    }
    let single = moved.map(|c| c as f32);
    let found = Cells::new(&s.position).and_then(|c| c.nearest(single, Search::Table));
    let (vertex, far, at) = match found {
        Some(v) => {
            let at = s.position.at(v as usize);
            let d: [f32; 3] = std::array::from_fn(|k| at[k] - single[k]);
            let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            (i64::from(v), far, at)
        }
        None => (-1, 10_000.0, [0.0; 3]),
    };
    let mut line = format!("{vertex:8}  ").into_bytes();
    line.extend(sprintf_f64(b"%8.4f ", f64::from(far)));
    for c in at {
        line.extend(sprintf_f64(b" %8.4f", f64::from(c)));
    }
    line.push(b'\n');
    p.put_out(&line);
    if w[6] != b"nofile" && std::fs::write(path_of(&w[6]), &line).is_err() {
        return Err(refuse(
            p,
            &[b"ERROR: could not open ", &w[6], b" for writing"],
        ));
    }
    Ok(0)
}

/// `--vol2surf`: the second sampler without a subject's folder.
fn alternative(p: &mut Process, o: &Options, w: &[Vec<u8>]) -> Result<i32, Stop> {
    let volume = p.mri_read_whole(&w[0])?.ok_or(Stop::Exit(1))?;
    let (s, normal) = skin(p, &w[1])?;
    let kind = whole(p, &w[2])?;
    let [distance] = numbers(p, &w[3..4])?;
    let by = if kind == 1 {
        let name = names::beside(p, &s, &w[4]);
        let read = files::values(p, &name, s.position.len())?;
        Some(read.ok_or(Stop::Exit(1))?)
    } else {
        None
    };
    let registration = if w[5] == b"regheader" {
        if s.geometry.valid != 1 {
            let text =
                b"ERROR: volume geometry of input surface is not valid, cannot use regheader";
            return Err(refuse(p, &[text]));
        }
        let r = p.tkreg_from_native(&s.geometry, &volume.geom, None)?;
        r.ok_or(Stop::Exit(1))?
    } else {
        let read = p.lta_read_ex(&w[5], &mut FileSystem)?;
        let mut lta = read.ok_or(Stop::Exit(1))?;
        let is = end(p, &lta, &volume.geom, 1e-3);
        if is == [false; 2] {
            let text = b"ERRRO: input volume VG does not match LTA source or target VG";
            return Err(refuse(p, &[text]));
        }
        if !is[0] {
            p.put_out(b"INFO: input volume VG matches LTA target VG, inverting \n");
            p.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
            p.lta_invert(&mut lta, LtaInto::Itself)?;
        }
        p.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
        let m = lta.xforms.first().and_then(|t| t.m_l.clone());
        m.ok_or(Stop::Exit(1))?
    };
    let map = match &w[6][..] {
        b"novsm" => None,
        name => Some(p.mri_read_whole(name)?.ok_or(Stop::Exit(1))?),
    };
    let how = whole(p, &w[7])?;
    let far = number(distance);
    let text = format!("projtype {kind}, projdist ");
    let tail = format!(", interp {how}");
    say(p, &[text.as_bytes(), &far, tail.as_bytes()]);
    if !(0..=1).contains(&kind) && !told(p, &FS_2360, "the surface itself", "an error") {
        let text = format!("ERROR: --vol2surf: projtype {kind}, must be 0 or 1");
        return Err(fail(p, &[text.as_bytes()]));
    }
    let point = [distance as f32];
    let mut reading = How {
        points: &point,
        distance: kind == 0,
        gather: Gather::Mean,
        interpolation: Interpolation::Nearest,
        rounding: Rounding::Round,
        new_way: true,
        axis: o.shift_axis,
        then: o.shift_reg.as_ref(),
        threads: thread_count(p.env.get("OMP_NUM_THREADS")),
    };
    reading.checked(p, &volume, map.as_ref())?;
    reading.interpolation = match how {
        0 => Interpolation::Nearest,
        1 => Interpolation::Trilinear,
        2 => Interpolation::Sinc,
        5 => Interpolation::Cubic,
        _ => {
            let text = format!("ERROR: MRIvol2surfVSM: interpolation method {how} unknown");
            return Err(refuse(p, &[text.as_bytes()]));
        }
    };
    if how == 5 {
        p.put_out(b"MRItoBSpline degree 3\n");
    }
    let source = Source {
        table: None,
        volume: &volume,
        map: map.as_ref(),
        registration: &registration,
        surface: &s,
        normal: &normal,
        thickness: by.as_deref(),
    };
    let (mut to, _) = reading.read(p, &source)?;
    let ended = p.write_named(&mut to, &w[8])?;
    p.put_out(b"mri_vol2surf --volsurf done\n");
    Ok(ended & 0xff)
}
