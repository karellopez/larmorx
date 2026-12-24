// SPDX-License-Identifier: Apache-2.0
//! The seeds of the fills without a segmentation (`specs/mri_fill.md` §4.1) and the pons' search (§3.3).

use std::cell::Cell;

use larmorx_core::defects::{FS_1291, FS_1300};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::planes::{byte, smallest_size};
use super::{CRASHED, ON, extents, failed};
use crate::input::Reader;

/// The six neighbours by a face.
const FACES: [[i32; 3]; 6] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
];

/// A volume's bytes with its size.
struct Grid<'a> {
    v: &'a mut [u8],
    e: [i32; 3],
}

impl<'a> Grid<'a> {
    fn of(m: &'a mut Mri) -> Result<Grid<'a>, Stop> {
        let (e, count) = (extents(m), m.vox_per_vol as usize);
        if m.kind != types::UCHAR {
            return Err(CRASHED);
        }
        let v = m.voxels.as_deref_mut().ok_or(CRASHED)?;
        Ok(Grid {
            v: &mut v[..count],
            e,
        })
    }
}

/// `-findrhv`, `-findlhv`: the first voxel whose neighbours are all white matter.
pub(super) fn seed_with_all_neighbours(
    p: &mut Process,
    m: &Mri,
    side: usize,
) -> Result<[i32; 3], Stop> {
    let [w, h, d] = extents(m);
    let e = [w, h, d];
    let on = |at: [i32; 3]| {
        let at = [0, 1, 2].map(|k| at[k].clamp(0, e[k] - 1));
        i32::from(byte(m, at)) > ON
    };
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let all = (0..27).all(|k| on([x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1]));
                if all {
                    let line = format!("seed point found at ({x}, {y}, {z})\n");
                    p.put_out(line.as_bytes());
                    return Ok([x, y, z]);
                }
            }
        }
    }
    let _ = side;
    p.error_exit(codes::BAD_PARM, b"could not find rh seed point")?;
    Err(Stop::Exit(1))
}

/// §4.1: the seed, or the nearest voxel to it with enough white matter around.
pub(super) fn seed_near(
    p: &mut Process,
    m: &Mri,
    at: [i32; 3],
    reach: i32,
    short: &str,
) -> Result<[i32; 3], Stop> {
    let e = extents(m);
    // (FreeSurfer reads past the volume's sides for the neighbours of a voxel there)
    let past = Cell::new(None);
    let near = |at: [i32; 3]| {
        match [0, 1, 2].map(|k| at[k] == 0 || at[k] == e[k] - 1) {
            [_, false, false] if past.get().is_some() => {}
            [true, false, false] => past.set(Some(&FS_1291)),
            [_, false, false] => {}
            _ => past.set(Some(&FS_1300)),
        }
        let around = FACES
            .iter()
            .map(|d| [0, 1, 2].map(|k| (at[k] + d[k]).clamp(0, e[k] - 1)));
        around.filter(|&q| i32::from(byte(m, q)) >= ON).count()
    };
    if i32::from(byte(m, at)) > ON && near(at) >= 5 {
        return Ok(at);
    }
    let mut best: Option<([i32; 3], i32)> = None;
    for dz in -reach..=reach {
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let d = [dx, dy, dz];
                let q = [0, 1, 2].map(|k| (at[k] + d[k]).clamp(0, e[k] - 1));
                if i32::from(byte(m, q)) < ON || near(q) < 5 {
                    continue;
                }
                let far = (0..3).map(|k| (q[k] - at[k]).pow(2)).sum::<i32>();
                if best.is_none_or(|(_, least)| far < least) {
                    best = Some((q, far));
                }
            }
        }
    }
    if let Some(defect) = past.get() {
        p.note(
            defect,
            "a neighbour past the volume is the voxel at its side",
        );
    }
    match best {
        Some((q, _)) => Ok(q),
        None => {
            let [x, y, z] = at;
            let what = format!("could not find {short} seed point around ({x}, {y}, {z})");
            Err(failed(p, codes::BAD_PARM, what.as_bytes()))
        }
    }
}

/// §3.3.2: the voxels of a volume below the callosum's plane, from side to side.
pub(super) fn keep_below(p: &mut Process, callosum: &Mri, m: &mut Mri) -> Result<(), Stop> {
    let mut near = callosum.clone();
    for _ in 0..2 {
        p.mri_dilate(&mut near, Dst::Src)?;
    }
    let grid = Grid::of(&mut near)?;
    let to = Grid::of(m)?;
    let row = grid.e[0] as usize;
    for (line, to) in grid.v.chunks(row).zip(to.v.chunks_mut(row)) {
        if line.iter().all(|&v| v == 0) {
            to.fill(0);
        }
    }
    Ok(())
}

/// `find_pons`: the pons in a volume, in its coordinates, in the column that the callosum has in the
/// Talairach volume (the input's own is taken where FreeSurfer searches the input: FS-1294); none after
/// the line that says so.
pub(super) fn brainstem(
    p: &mut Process,
    m: &mut Mri,
    x: i32,
    closed: bool,
) -> Result<Option<[f64; 3]>, Stop> {
    let v = smallest_size(m);
    let low = |mm: f64| (mm / v).floor() as i32;
    let (thinnest, thickest) = (low(15.0), (35.0 / v).ceil() as i32);
    let (height, delta, least, rows) = (low(25.0), low(6.0), low(8.0), low(3.0));
    let text = format!(
        "brainstem (min, max) thickness = ({thinnest},{thickest})\nbrainstem min height = {height}\n\
         min_delta_thickness = {delta}\nmin_cont_brainstem_thickness = {least}\nmin_cont_brainstem_height = {rows}\n"
    );
    p.put_err(text.as_bytes());
    let made = p.mri_extract_plane(
        m,
        Dst::New,
        larmorx_fs_core::volume::resample::orientation::SAGITTAL,
        x,
    )?;
    let VolOut::New(mut plane) = made else {
        return Err(super::alone::no_volume(p, "the pons' slice"));
    };
    // (the closed slice says where the brainstem begins; its contour is followed in the slice itself)
    let shut = match closed {
        true => match p.mri_close(&mut plane, Dst::New)? {
            VolOut::New(made) => Some(made),
            _ => None,
        },
        false => None,
    };
    // (a plane's columns are the slices, from the back to the front)
    let (w, h) = (plane.geom.width, plane.geom.height);
    let on = |z: i32, y: i32| byte(shut.as_ref().unwrap_or(&plane), [z, y, 0]) != 0;
    let run_at = |y: i32| -> Option<[i32; 2]> {
        let mut z = w - 1;
        while z >= 0 {
            if !on(z, y) {
                z -= 1;
                continue;
            }
            let front = z;
            while z >= 0 && on(z, y) {
                z -= 1;
            }
            let long = front - z;
            let enough = if closed { least } else { thinnest };
            if (enough..=thickest).contains(&long) {
                return Some([z + 1, front]);
            }
        }
        None
    };
    let mut start = None;
    let mut lines = 0;
    for y in (0..h).rev() {
        match run_at(y) {
            Some(run) => {
                lines += 1;
                if !closed || lines >= rows {
                    start = Some((y, run));
                    break;
                }
            }
            None => lines = 0,
        }
    }
    let Some((y0, [back, front])) = start else {
        p.error_printf(codes::BAD_PARM, b"could not find bottom of brainstem");
        return Ok(None);
    };
    let middle = back + (front + 1 - back) / 2;
    let mut n = 0;
    let made = p.mri_fill_fg(&mut plane, Dst::New, [middle, y0, 0], ON, 127, &mut n)?;
    let VolOut::New(blob) = made else {
        return Err(super::alone::no_volume(p, "the brainstem"));
    };
    let edge = |y: i32| (0..w).rev().find(|&z| byte(&blob, [z, y, 0]) != 0);
    // (the first line's front is the closed slice's, and is not itself looked at)
    let (mut y, mut farthest) = (y0, front);
    let front = loop {
        y -= 1;
        if y < 0 {
            p.error_printf(codes::BAD_PARM, b"could not find bottom of brainstem");
            return Ok(None);
        }
        let Some(z) = edge(y) else {
            y += 1;
            break edge(y).unwrap_or(front);
        };
        // (a step forward past every row before: the pons is in the row above, looked for from where the
        // step ends, which can lie outside it)
        if z - farthest >= delta && y0 - y > height {
            y = (y - 1).max(0);
            break z;
        }
        farthest = farthest.max(z);
        if farthest - z >= delta {
            break z;
        }
    };
    // (the thickness is the slice's own, voxels too dark for the brainstem's fill included)
    let mut z = front;
    while z >= 0 && byte(&plane, [z, y, 0]) != 0 && front - z < thickest {
        z -= 1;
    }
    let middle = z + 1 + (front - z) / 2;
    p.voxel_to_world(&mut m.geom, f64::from(x), f64::from(y), f64::from(middle))
        .map(Some)
}

/// `-topofix`: each side's surface without the places where it touches itself.
pub(super) fn fix_topology(
    p: &mut Process,
    _o: &Options,
    _reader: &mut Reader,
    _filled: &mut Mri,
    _norm: Option<&[u8]>,
) -> Result<(), Stop> {
    p.put_err(b"larmorx does not fix the fill's topology (mri_fill -topofix) yet\n");
    Err(Stop::Exit(1))
}
