// SPDX-License-Identifier: Apache-2.0
//! The options of `mri_binarize` that are programs of their own (`specs/mri_binarize.md` §1.2):
//! each ends the program where it stands.

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_982, FS_983, FS_1024};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::messages::exit_status;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{add64, mul64, widen};
use larmorx_fs_core::strings::stricmp;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::Shape;

use super::options::{no_number, number_or_end};
use crate::input::Reader;
use crate::text::doubles;
use crate::transform::{self, Kind};

fn write(p: &mut Process, m: &mut Mri, name: &[u8]) -> Stop {
    match p.mri_write(m, name, -1) {
        Ok(status) => Stop::Exit(exit_status(status)),
        Err(stop) => stop,
    }
}

/// `--ohe`: a segmentation's labels as frames of 0 and 1.
pub(super) fn one_hot(p: &mut Process, seg: &[u8], out: &[u8], labels: &[Vec<u8>]) -> Stop {
    let labels: Vec<i32> = labels.iter().map(|w| atoi(w)).collect();
    let made = Reader::default().read_named(p, seg).and_then(|seg| {
        let seg = seg.ok_or(Stop::Exit(1))?;
        p.mri_one_hot_encode(&seg, &labels, 1)
    });
    match made {
        Ok(mut m) => write(p, &mut m, out),
        Err(stop) => stop,
    }
}

/// `--crop-around-ras`: a box around a point of the scanner's space.
pub(super) fn crop_around(p: &mut Process, words: &[Vec<u8>]) -> Stop {
    crop(p, words).unwrap_or_else(|stop| stop)
}

fn crop(p: &mut Process, words: &[Vec<u8>]) -> Result<Stop, Stop> {
    const OPTION: &[u8] = b"--crop-around-ras";
    let [out, input, lta, centre @ ..] = words else {
        return Err(Stop::Exit(1));
    };
    let mut reader = Reader::default();
    let Some(mut m) = reader.read_named(p, input)? else {
        return Err(Stop::Exit(1));
    };
    let lta = if stricmp(lta, b"nolta") == 0 {
        None
    } else {
        Some(transform::read(p, lta, Kind::Named, false)?.ok_or(Stop::Exit(1))?)
    };
    let ras = if stricmp(&centre[0], b"cras") == 0 {
        p.put_out(&[b"Getting cras from ", &centre[1][..], b"\n"].concat());
        let of = reader.read_named(p, &centre[1])?.ok_or(Stop::Exit(1))?;
        of.geom.c.map(f64::from)
    } else {
        let mut ras = [0.0; 3];
        for (v, w) in ras.iter_mut().zip(centre) {
            *v = sscanf_f64(w).ok_or_else(|| no_number(p, OPTION, w))?;
        }
        ras
    };
    let mut fov = [0; 3];
    for (v, w) in fov.iter_mut().zip(&centre[3..]) {
        *v = number_or_end(p, OPTION, w)?;
    }
    let mut keep = Vec::new();
    for w in &centre[6..] {
        keep.push(number_or_end(p, OPTION, w)?);
    }
    let cropped = p.mri_crop_around_ras(&mut m, ras, fov, lta.as_ref(), &keep)?;
    let mut cropped = cropped.ok_or(Stop::Exit(1))?;
    Ok(write(p, &mut cropped, out))
}

/// `--dilate-vertex` and `--dilate-vertex-sum`: the vertices around one of a surface, as many as a
/// sum of a measure or of their areas asks for, written as a mask.
pub(super) fn dilate_vertex(p: &mut Process, option: &[u8], after: &[Vec<u8>]) -> Stop {
    let sum = stricmp(option, b"--dilate-vertex-sum") == 0;
    if after.len() < if sum { 5 } else { 4 } {
        let what = if sum {
            "--dilate-vertex-sum vno surf measure target outmask"
        } else if p.mode().fix() {
            p.note(&FS_1024, "the usage of --dilate-vertex");
            "--dilate-vertex vno surf radius outmask"
        } else {
            p.note(&FS_1024, "the usage of --dilate-vertex-sum");
            "--dilate-vertex-sum vno surf radius outmask"
        };
        p.put_out(format!("USAGE: {what}\n").as_bytes());
        return Stop::Exit(1);
    }
    around(p, option, sum, after).unwrap_or_else(|stop| stop)
}

fn around(p: &mut Process, option: &[u8], sum: bool, words: &[Vec<u8>]) -> Result<Stop, Stop> {
    let vertex = number_or_end(p, option, &words[0])?;
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let shape = match mris_read(p, &words[1], true)? {
        Some(s) => Shape::measured(p, &s, threads)?,
        None => return Err(Stop::Exit(1)),
    };
    let mut measure = None;
    if sum && stricmp(&words[2], b"nofile") != 0 && stricmp(&words[2], b"area") != 0 {
        let read = Reader::default().read_named(p, &words[2])?;
        measure = Some(read.ok_or(Stop::Exit(1))?);
    }
    let word = &words[if sum { 3 } else { 2 }];
    let number = sscanf_f64(word).ok_or_else(|| no_number(p, option, word))?;
    let target = if sum {
        number
    } else {
        mul64(mul64(std::f64::consts::PI, number), number)
    };
    let mask = to_sum(p, &shape, vertex, measure.as_ref(), target)?;
    let mut mask = mask.ok_or(Stop::Exit(1))?;
    Ok(write(p, &mut mask, &words[if sum { 4 } else { 3 }]))
}

/// `MRISdilateVertexToSum` (`specs/freesurfer-surfio.md` §142.4): 1 at the vertices within as many
/// links of one as their sum needs to reach the target.
fn to_sum(
    p: &mut Process,
    s: &Shape,
    vertex: i32,
    measure: Option<&Mri>,
    target: f64,
) -> Result<Option<Mri>, Stop> {
    const WHO: &str = "MRISdilateVertexToSum():";
    let line = format!("{WHO} vno={vertex}, targetSum = %g\n");
    p.put_out(&doubles(&line, &[target]));
    let error = |p: &mut Process, what: &[u8]| {
        p.put_out(&[b"ERROR: ", WHO.as_bytes(), b" ", what, b"\n"].concat());
        Ok(None)
    };
    let n = s.vertices();
    let Some(first) = usize::try_from(vertex).ok().filter(|&v| v < n) else {
        return error(p, format!("vno={vertex} out of range 0 to {n}").as_bytes());
    };
    if let Some(m) = measure.filter(|m| m.geom.width as usize != n) {
        let w = m.geom.width;
        return error(
            p,
            format!("measure->width={w} != nvertices = {n}").as_bytes(),
        );
    }
    let of = |v: usize| match measure {
        Some(m) => m.inside_vox_val(v as i32, 0, 0, 0).map_or(0.0, widen),
        None => widen(s.area[v]),
    };
    // no pass is needed: FreeSurfer refuses it for the areas alone
    if target.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        let crash = measure.is_some() || target.is_nan();
        if crash && p.mode().reproduce() {
            p.note(&FS_983, "FreeSurfer's crash");
            return Err(super::CRASHED);
        }
        if crash {
            p.note(&FS_983, "an error");
        }
        let end = if measure.is_none() { " with area" } else { "" };
        let what = doubles(&format!("targetSum = %g, must be > 0{end}"), &[target]);
        return error(p, &what);
    }
    let reproduce = p.mode().reproduce();
    let mut listed = vec![false; n];
    listed[first] = true;
    let (mut all, mut last) = (vec![first as u32], 0..1);
    let (mut sum, mut told, mut hop) = (0.0, 0usize, 0);
    while sum < target {
        hop += 1;
        if hop > 1 {
            // the neighbours of the last ring that no ring holds
            let from = all.len();
            for k in last {
                for &v in s.mesh.neighbours().of(all[k] as usize) {
                    if !std::mem::replace(&mut listed[v as usize], true) {
                        all.push(v);
                    }
                }
            }
            last = from..all.len();
        }
        for &v in &all[last.clone()] {
            sum = add64(sum, of(v as usize));
        }
        told += all.len();
        let theirs = told >= n;
        let ours = all.len() >= n || last.is_empty();
        if theirs != ours {
            let what = if reproduce {
                "the count over every pass"
            } else {
                "each pass's own count"
            };
            p.note(&FS_982, what);
        }
        if if reproduce { theirs } else { ours } {
            let what = doubles("not possible to achieve target sum %g", &[target]);
            return error(p, &what);
        }
        p.put_out(&doubles(&format!("hop {hop:3} %8.3f {told:6}\n"), &[sum]));
    }
    let mut mask = p.mri_alloc_sequence(n as i32, 1, 1, types::FLOAT, 1)?;
    if let Some(voxels) = mask.voxels.as_deref_mut() {
        let voxels = voxels.as_chunks_mut::<4>().0;
        all.iter()
            .for_each(|&v| voxels[v as usize] = 1f32.to_le_bytes());
    }
    Ok(Some(mask))
}
