// SPDX-License-Identifier: Apache-2.0
//! The angles between a surface's normals and the axes of its volume and of space (`mris_convert --angle`, `specs/mris_convert.md` §3).

use larmorx_core::defects::FS_1970;
use larmorx_core::math::{Libm, acos};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::shape::{Four, fours};
use larmorx_fs_surf::threads::filled;

const CAUTION: &[u8] = b"\
************************************* CAUTION **************************************
If you are running \"mris_convert --angle\" on an original surface (i.e. has not
been transformed by mris_surf2surf), then you can ignore this message.
However, if you need to calculate orientation angles of a TRANSFOMRED surface you 
will need to convert the .lta/.dat registration file first and force the original 
volume as the source. Otherwise important header information will be lost and the 
angles will be incorrect (do not be fooled, they might appear close, but they won't
be exact). A detailed description and example can be found on the freesurfer wiki.
************************************************************************************
";

fn unit([x, y, z]: [f32; 3]) -> ([f32; 3], f32) {
    let l = ((x * x + y * y) + z * z).sqrt();
    let v = if l > 0.0 {
        [x / l, y / l, z / l]
    } else {
        [x, y, z]
    };
    (v, l)
}

/// The number that a vertex's place is moved by in the look for a normal (`specs/freesurfer-surfio.md` §40).
fn nudge(round: u32, v: u32, k: &mut u32) -> f32 {
    let mut h = 0x811c_9dc5u64;
    for word in [round, v, *k] {
        for b in word.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(16_777_619);
        }
    }
    *k += 1;
    let f = f64::from(h as u32) / 4_294_967_295.0;
    (0.002 * f - 0.001) as f32
}

/// The vertices' unit normals from those of their corners, each weighted with its angle's sine (the faces' normals not made of unit
/// length).
fn normals(s: &Surface, threads: usize) -> Vec<[f32; 3]> {
    let mesh = &s.mesh;
    let mut at: Vec<Four> = fours(&s.position);
    let mut n = vec![[0f32; 3]; at.len()];
    let mut left: Vec<u32> = (0..at.len() as u32).collect();
    let corners_of = mesh.corners();
    for round in 0..5 {
        // each vertex's normal, and whether it has one or needs none
        let made = filled(threads, left.len(), |k| {
            let v = left[k];
            let corners = corners_of.of(v as usize);
            let mut sum = [0f32; 3];
            for c in corners {
                let (f, k) = (mesh.faces()[c.face()], c.place());
                let [before, own, after] = [k + 2, k, k + 1].map(|k| at[f[k % 3] as usize]);
                let way = |p: Four, q: Four| unit(std::array::from_fn(|i| q[i] - p[i])).0;
                let (a, b) = (way(before, own), way(own, after));
                sum[0] += a[1] * b[2] - b[1] * a[2];
                sum[1] += b[0] * a[2] - a[0] * b[2];
                sum[2] += a[0] * b[1] - b[0] * a[1];
            }
            let (u, l) = unit(sum);
            (u, l > 0.0 || corners.is_empty())
        });
        let mut kept = Vec::new();
        for (&v, (u, well)) in left.iter().zip(made) {
            if well {
                n[v as usize] = u;
            } else {
                kept.push(v);
            }
        }
        left = kept;
        for &v in &left {
            let mut k = 0;
            let mut push = |at: &mut Four| {
                at[..3]
                    .iter_mut()
                    .for_each(|c| *c += nudge(round, v, &mut k));
            };
            push(&mut at[v as usize]);
            for &u in mesh.neighbours().of(v as usize) {
                push(&mut at[u as usize]);
            }
        }
    }
    n
}

/// Six angles for each vertex, in degrees, one after the other: with the volume's columns, rows and slices, then with x, y and z.
pub(super) fn angles(p: &mut Process, s: &Surface) -> Result<Option<Vec<Vec<f32>>>, Stop> {
    p.put_out(CAUTION);
    let own = p.vox2ras_scanner(&s.geometry, 0, false)?;
    let Some(m) = p.inverse_of(&own)? else {
        if p.mode().reproduce() {
            p.note(&FS_1970, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1970, "an error");
        return Ok(None);
    };
    let axis = |c: i32| {
        let v = [1, 2, 3].map(|r| f64::from(m.at(r, c)));
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|x| x / l)
    };
    let axes = [1, 2, 3].map(axis);
    let n = normals(s, p.io_threads());
    let degrees = 180.0 / std::f64::consts::PI;
    let mut all = Vec::with_capacity(6);
    for a in axes {
        let of = |q: &[f32; 3]| {
            let [x, y, z] = q.map(f64::from);
            (acos(x * a[0] + y * a[1] + z * a[2]) * degrees) as f32
        };
        all.push(n.iter().map(of).collect());
    }
    let maths = Libm::of(p.mode().reproduce(), !p.glibc07_noted());
    for k in 0..3 {
        let of =
            |q: &[f32; 3]| (f64::from(maths.acosf(q[k]) * 180.0) / std::f64::consts::PI) as f32;
        all.push(n.iter().map(of).collect());
    }
    if maths.differed() {
        p.note_glibc07("acosf");
    }
    Ok(Some(all))
}
