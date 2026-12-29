// SPDX-License-Identifier: Apache-2.0
//! `-param` (`specs/mris_curvature.md` §6, `specs/mrisp_paint.md` §3): the numbers of a map on the sphere at a surface's vertices.

use larmorx_core::defects::{FS_1614, FS_1615, FS_1616, FS_1622};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::map::{Map, sample};
use larmorx_fs_surf::shape::Shape;

const PROGRAM: &str = "mris_curvature";
/// The status of a crash.
const CRASH: i32 = 139;
/// An image of this many bytes lies in memory of its own: FreeSurfer's reading before its first byte is a crash then.
const ALONE: usize = 128 << 10;

fn refused(p: &mut Process, text: &str) -> Stop {
    p.put_err(format!("{PROGRAM}: {text}\n").as_bytes());
    Stop::Exit(1)
}

/// Frame 0 of the map `name` at the vertices, or frame `over` over the root of the next one.
pub(super) fn numbers(
    p: &mut Process,
    s: &mut Shape,
    name: &[u8],
    over: Option<i32>,
) -> Result<Vec<f32>, Stop> {
    p.gerror = 0;
    let read = Map::read(p, name)?;
    let Some(map) = read else {
        if p.gerror == codes::UNSUPPORTED {
            return Err(refused(p, "the map's image does not hold float values"));
        }
        let reproduce = p.mode().reproduce();
        let how = if reproduce {
            "FreeSurfer's crash"
        } else {
            "refused"
        };
        p.note(&FS_1622, how);
        if reproduce {
            return Err(Stop::Exit(CRASH));
        }
        let name = String::from_utf8_lossy(name).into_owned();
        return Err(refused(
            p,
            &format!("could not read the parameterization {name}"),
        ));
    };
    if map.cols * map.rows == 0 {
        // (a file that only HIPS's reader could read)
        if p.mode().reproduce() {
            p.note(&FS_1615, "FreeSurfer's crash");
            return Err(Stop::Exit(CRASH));
        }
        p.note(&FS_1615, "refused");
        return Err(refused(p, "the map's image does not hold float values"));
    }
    let v = frame(p, s, &map, over.unwrap_or(0))?;
    let Some(n) = over else {
        return Ok(v);
    };
    let by = frame(p, s, &map, n.wrapping_add(1))?;
    let over = |(a, b): (f32, f32)| {
        let b = if b.abs() < f32::EPSILON { 0.00001 } else { b };
        sse::div32(a, sse::sqrt32(b))
    };
    Ok(v.into_iter().zip(by).map(over).collect())
}

fn frame(p: &mut Process, s: &mut Shape, map: &Map, n: i32) -> Result<Vec<f32>, Stop> {
    let there = usize::try_from(n).ok().filter(|&n| n < map.frames.len());
    let Some(n) = there else {
        let bytes = 4 * map.cols * map.rows * map.frames.len();
        if !p.mode().reproduce() {
            p.note(&FS_1614, "refused");
            let t = format!(
                "the map has no frame {n} (it has {} frames)",
                map.frames.len()
            );
            return Err(refused(p, &t));
        }
        if n < 0 && bytes >= ALONE {
            p.note(&FS_1614, "FreeSurfer's crash");
            return Err(Stop::Exit(CRASH));
        }
        p.note(&FS_1614, "zeros for memory outside the image");
        return Ok(vec![0.0; s.vertices()]);
    };
    let v = sample(p, s, map, n);
    if v.iter().any(|v| v.is_nan()) {
        // (a map of ones gives a number wherever the vertex has a place on it)
        let ones = Map {
            cols: map.cols,
            rows: map.rows,
            frames: vec![vec![1.0; map.cols * map.rows]],
        };
        let mut quiet = Process::silent(larmorx_fs_core::Environment::default(), p.mode());
        let lost = sample(&mut quiet, s, &ones, 0);
        if let Some(v) = lost.iter().position(|v| v.is_nan()) {
            let reproduce = p.mode().reproduce();
            let how = if reproduce {
                "FreeSurfer's crash"
            } else {
                "refused"
            };
            p.note(&FS_1616, how);
            if reproduce {
                return Err(Stop::Exit(CRASH));
            }
            return Err(refused(
                p,
                &format!(
                    "vertex {v} has no angle on the sphere (its position or the mean radius is not usable)"
                ),
            ));
        }
    }
    Ok(v)
}
