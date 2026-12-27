// SPDX-License-Identifier: Apache-2.0
//! `--projopt` (spec §4): the grey matter's own value at every vertex. The voxels around a vertex hold known parts of grey matter,
//! white matter and fluid; the three tissues' values that explain the voxels' best are found by least squares, and the grey matter's
//! is the vertex's.

use std::sync::Mutex;

use larmorx_core::defects::{FS_1990, FS_1991, FS_1992, FS_2357};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};
use larmorx_fs_surf::{Rings, Surface};

use crate::apart::each_apart;

use super::sample::{Rounding, Rows, along, moved, place};
use crate::speech::{CRASHED, say, told};

/// The points of a vertex along its normal.
const POINTS: usize = 10;
/// How far they begin inside the white surface and end beyond the thickness, in millimetres.
const INSIDE: f32 = 1.0;
const BEYOND: f32 = 0.1;
/// The voxels a fit needs, and those with grey matter among them.
const ENOUGH: usize = 6;
const ENOUGH_GREY: usize = 3;
/// The vertex from which FreeSurfer's marks no longer tell the voxels it has taken.
const MARKS_END: usize = 255;
const PIECE: usize = 256;

/// Everything a vertex' fit reads.
struct Fit<'a> {
    /// The voxels of every vertex' points, [`usize::MAX`] outside.
    points: &'a [[usize; POINTS]],
    rings: &'a Rings,
    parts: [Vec<f32>; 3],
    /// The volume, frame after frame.
    values: Vec<f32>,
    /// A frame's voxels, and the frames.
    size: usize,
    frames: usize,
    /// FreeSurfer's marks (FS-1990).
    marks_end: bool,
}

impl Fit<'_> {
    /// The voxels of a vertex' fit: its own points' and its neighbours', to three links; none when there are too few.
    fn voxels(&self, v: usize, list: &mut Vec<usize>) -> bool {
        list.clear();
        let again = self.marks_end && v >= MARKS_END;
        let mut grey = 0;
        for hops in 1..=3u8 {
            let own = [v as u32];
            for &j in own.iter().chain(self.rings.within(v, hops)) {
                for &c in &self.points[j as usize] {
                    if c == usize::MAX || !again && list.contains(&c) {
                        continue;
                    }
                    list.push(c);
                    grey += usize::from(self.parts[0][c] > 0.0);
                }
            }
            if hops > 1 && list.len() >= ENOUGH && grey >= ENOUGH_GREY {
                return true;
            }
        }
        false
    }

    /// The grey matter's value in every frame, into `to`; whether there is one.
    fn solve(&self, p: &mut Process, list: &[usize], to: &mut [f32]) -> Result<bool, Stop> {
        let any = |k: usize| list.iter().any(|&c| self.parts[k][c] > 0.0);
        let unknowns = match (any(1), any(2)) {
            (false, _) => 1,
            (true, false) => 2,
            _ => 3,
        };
        let mut parts = Matrix::zeros(list.len() as i32, unknowns, MATRIX_REAL);
        let mut values = Matrix::zeros(list.len() as i32, self.frames as i32, MATRIX_REAL);
        for (r, &c) in (1..).zip(list) {
            for k in 0..unknowns {
                parts.set(r, k + 1, self.parts[k as usize][c]);
            }
            for f in 0..self.frames {
                values.set(r, f as i32 + 1, self.values[f * self.size + c]);
            }
        }
        let Returned::New(inverse) = p.matrix_svd_pseudo_inverse(&parts, None)? else {
            return Ok(false);
        };
        let Returned::New(m) = p.matrix_multiply(Some(&inverse), Some(&values), None)? else {
            return Ok(false);
        };
        for (f, x) in (1..).zip(to) {
            *x = m.at(1, f);
        }
        Ok(true)
    }
}

/// A volume of one frame as `float`s.
fn floats(p: &mut Process, m: &Mri) -> Result<Vec<f32>, Stop> {
    if m.kind == types::FLOAT {
        return Ok(crate::files::first_frame(m));
    }
    let to = p.mri_change_type(m, types::FLOAT, 0.0, 0.999, 1)?;
    Ok(crate::files::first_frame(&to.ok_or(Stop::Exit(1))?))
}

/// What the fit needs of the surface.
pub(crate) struct Skin<'a> {
    pub surface: &'a Surface,
    pub normal: &'a [Four],
    pub thickness: &'a [f32],
}

/// The values of every frame, a vertex each. `volume` holds `float`s.
pub(crate) fn values(
    p: &mut Process,
    stem: &[u8],
    volume: &Mri,
    skin: &Skin,
    m: &Rows,
    threads: usize,
) -> Result<Mri, Stop> {
    let n = skin.surface.position.len();
    let mut parts = [const { Vec::new() }; 3];
    let extent = [0, 1, 2].map(|k| volume.geom.extent(k).max(0) as usize);
    for (to, tissue) in parts.iter_mut().zip(["gm", "wm", "csf"]) {
        let file = [stem, b".", tissue.as_bytes(), b".mgz"].concat();
        let what = format!("{tissue} volume fraction from ").into_bytes();
        say(p, &[b"reading ", &what, &file]);
        let Some(m) = p.mri_read_whole(&file)? else {
            let text = [b"could not read ", &what[..], &file].concat();
            p.error_exit(codes::NO_FILE, &text)?;
            return Err(Stop::Exit(255));
        };
        *to = floats(p, &m)?;
        if to.len() < extent.iter().product() {
            p.note(
                &FS_1992,
                "an error: the parts' volume is smaller than the volume",
            );
            let text = [b"ERROR: ", &file[..], b" is smaller than the volume\n"].concat();
            p.put_err(&text);
            return Err(Stop::Exit(1));
        }
    }
    // the voxels of every vertex' points
    let mut points = vec![[usize::MAX; POINTS]; n];
    each(threads, pieces(&mut points, PIECE), |(first, piece)| {
        for (k, to) in piece.iter_mut().enumerate() {
            let v = first + k;
            let (low, high) = (-INSIDE, skin.thickness[v] + BEYOND);
            let step = (high - low) / (POINTS - 1) as f32;
            let mut d = low;
            for c in to.iter_mut() {
                let at = moved(m, along(&skin.surface.position, skin.normal, v, d));
                *c = place(extent, Rounding::Round, at).voxel;
                d += step;
            }
        }
    });
    if points.iter().flatten().any(|&c| c == usize::MAX)
        && told(p, &FS_1992, "FreeSurfer's crash", "they are left out")
    {
        return Err(CRASHED);
    }
    let mut frames = volume.nframes.max(1) as usize;
    if frames > 1 && told(p, &FS_2357, "the first frame alone", "every frame") {
        frames = 1;
    }
    let bytes = volume
        .voxels
        .as_deref()
        .unwrap_or_default()
        .as_chunks::<4>()
        .0;
    let size: usize = extent.iter().product();
    let all = &bytes[..size * frames];
    let mut own: Vec<f32> = all.iter().map(|&b| f32::from_le_bytes(b)).collect();
    if own.iter().any(|v| v.fract() != 0.0)
        && told(
            p,
            &FS_1991,
            "cut to whole numbers",
            "the values as they are",
        )
    {
        own.iter_mut().for_each(|v| *v = v.trunc());
    }
    let marks_end = n > MARKS_END
        && told(
            p,
            &FS_1990,
            "a voxel again for each point",
            "a voxel once for each vertex",
        );
    skin.surface.mesh.neighbours();
    let fit = Fit {
        points: &points,
        rings: &Rings::new(&skin.surface.mesh, threads),
        parts,
        values: own,
        size,
        frames,
        marks_end,
    };
    // (a vertex' frames side by side)
    let mut to = vec![0f32; n * frames];
    let failed = Mutex::new(Vec::new());
    let jobs = pieces(&mut to, PIECE * frames);
    each_apart(p, threads, jobs, |quiet, (first, piece)| {
        let mut list = Vec::new();
        for (v, x) in (first / frames..).zip(piece.chunks_mut(frames)) {
            let enough = fit.voxels(v, &mut list);
            if !(enough && fit.solve(quiet, &list, x)?) {
                x.fill(-1.0);
                failed.lock().unwrap_or_else(|e| e.into_inner()).push(v);
            }
        }
        Ok(())
    })?;
    let mut failed = failed.into_inner().unwrap_or_else(|e| e.into_inner());
    failed.sort_unstable();
    for v in failed {
        let text = format!("GM estimation at vno {v} couldn't find enough samples");
        p.error_printf(codes::BAD_PARM, text.as_bytes());
    }
    let mut made = p.mri_alloc_sequence(n as i32, 1, 1, types::FLOAT, frames as i32)?;
    let bytes = made.voxels.as_deref_mut().unwrap_or_default();
    for (k, x) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *x = to[k % n * frames + k / n].to_le_bytes();
    }
    Ok(made)
}
