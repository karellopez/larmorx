// SPDX-License-Identifier: Apache-2.0
//! `--edit_aseg` (`specs/mris_volmask.md` §6): the cortex of a segmentation set from the surfaces.
//!
//! Which voxels are cortex is asked here of surfaces drawn into the volume (`specs/freesurfer-filter.md` §33), not of distances: each
//! face's voxels, and what a flood from the volume's corners does not reach.

use larmorx_core::defects::{FS_604, FS_606, FS_608};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;

use super::bits::Bits;
use super::near::{dot, order};
use super::sides::Far;
use super::{Files, Head, save, to_voxels};

/// The structures whose neighbours stay as they are: hippocampus, amygdala, ventral diencephalon, brain stem, ventricles, thalamus,
/// choroid plexus, corpus callosum.
const BESIDE: [i32; 20] = [
    17, 53, 18, 54, 28, 60, 16, 4, 43, 5, 44, 10, 49, 31, 63, 251, 252, 253, 254, 255,
];
/// White matter and cortex of the left and the right hemisphere.
const MATTER: [[i32; 2]; 2] = [[2, 3], [41, 42]];

/// `nint` of a coordinate; none for one beyond every volume.
fn nint(v: f64) -> Option<usize> {
    let r = if v < 0.0 { v - 0.5 } else { v + 0.5 };
    (r > -1.0 && r < 2e9).then_some(r as usize)
}

/// A point through a matrix of three rows in single precision.
fn through(m: &[[f32; 4]; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    m.map(|r| 0.0 + r[0] * x + r[1] * y + r[2] * z + r[3])
}

/// The voxel of a point in RAS, when it is in the volume.
fn voxel(m: &[[f32; 4]; 3], at: [f32; 3], dims: [usize; 3]) -> Option<[usize; 3]> {
    let [x, y, z] = through(m, at).map(|v| nint(v.into()));
    let v = [x?, y?, z?];
    (0..3).all(|k| v[k] < dims[k]).then_some(v)
}

/// A face's samples along its two ways: `2 length / size` of the longest of its sides, rounded up; none when it draws nothing.
fn steps(length: [f64; 3]) -> Option<(usize, usize)> {
    let [a, b, c] = length;
    let most = if a >= b && a >= c {
        a
    } else if b >= a && b >= c {
        b
    } else {
        c
    };
    let whole = |v: f64| (0.0..2_147_483_647.0).contains(&v).then_some(v as usize);
    Some((whole((2.0 * a).ceil())?, whole((2.0 * most).ceil())?))
}

/// A surface to be drawn: its faces turned round or not, and its way into the volume's voxels.
#[derive(Clone, Copy)]
struct Drawn<'a> {
    s: &'a Surface,
    turned: bool,
    m: &'a [[f32; 4]; 3],
}

/// Every voxel that a face goes through (`MRISshell`).
fn shell(p: &mut Process, s: Drawn, volume: &Mri) -> Bits {
    let Drawn { s, turned, m } = s;
    let g = &volume.geom;
    let dims = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let size = [g.xsize, g.ysize, g.zsize];
    let mut bits = Bits::new(dims, false);
    for &f in s.mesh.faces() {
        let [a, b, c] = order(f, turned).map(|v| s.position.at(v as usize));
        let long = |a: [f32; 3], b: [f32; 3], by: f32| {
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / by
        };
        let lengths = [
            long(a, b, size[0]),
            long(b, c, size[1]),
            long(c, a, size[2]),
        ];
        // (twice a float is exact)
        let Some((along, across)) = steps(lengths.map(f64::from)) else {
            continue;
        };
        if along == 0 || across == 0 {
            p.note(
                &FS_606,
                "a face whose first two corners are one point draws nothing",
            );
            continue;
        }
        for v in 0..=across {
            let (v, n) = (v as f32, across as f32);
            let q: [[f32; 3]; 2] =
                [a, b].map(|e| [0, 1, 2].map(|k| e[k] + ((c[k] - e[k]) * v) / n));
            for u in 0..=along {
                let (u, n) = (u as f32, along as f32);
                let at = [0, 1, 2].map(|k| q[0][k] + ((q[1][k] - q[0][k]) * u) / n);
                if let Some([x, y, z]) = voxel(m, at, dims) {
                    bits.set(x, y, z);
                }
            }
        }
    }
    bits
}

/// What a flood from the volume's eight corners reaches; the corners always.
fn outside(walls: &Bits) -> Bits {
    let [w, h, d] = walls.dims;
    let mut open = walls.clone();
    let ends = |n: usize| [0, n - 1];
    for x in ends(w) {
        for y in ends(h) {
            for z in ends(d) {
                open.clear(x, y, z);
            }
        }
    }
    let groups = Far::new(&open);
    let mut wet = vec![false; groups.begins.len()];
    for y in ends(h) {
        for z in ends(d) {
            let row = groups.of(z * h + y);
            for run in [row.first(), row.last()].into_iter().flatten() {
                wet[run.group as usize] = true;
            }
        }
    }
    let mut out = Bits::new(walls.dims, false);
    let words = out.words;
    for (r, row) in out.data.chunks_exact_mut(words).enumerate() {
        for run in groups.of(r) {
            if wet[run.group as usize] {
                super::bits::fill(row, run.from as usize, run.to as usize);
            }
        }
    }
    out
}

/// The voxels from the outer surface's shell to the inner surface's, both included (`MRISribbon`).
fn ribbon(p: &mut Process, inner: Drawn, outer: Drawn, volume: &Mri) -> Bits {
    let mut out = outside(&shell(p, outer, volume));
    let walls = shell(p, inner, volume);
    let beyond = outside(&walls);
    for ((o, w), b) in out.data.iter_mut().zip(&walls.data).zip(&beyond.data) {
        *o = !*o & (w | b);
    }
    out
}

/// The voxels inside a surface (`MRISfillInterior`): those that its shell keeps from the flood, and of the shell's own those whose centre
/// is inwards of the nearest sample.
fn interior(
    p: &mut Process,
    s: &Surface,
    turned: bool,
    m: &Matrix,
    volume: &Mri,
) -> Result<Bits, Stop> {
    let g = &volume.geom;
    let dims @ [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let size = [g.xsize, g.ysize, g.zsize].map(f64::from);
    let to = rows(m);
    let back = p.inverse_of(m)?.map(|m| rows(&m));
    let normals = s.face_normals();
    // of the shell's voxels: the least distance of a sample to the centre, and the cosine there
    let mut walls = Bits::new(dims, false);
    let mut nearest = std::collections::HashMap::<usize, (f32, f32)>::new();
    for (&f, normal) in s.mesh.faces().iter().zip(&normals) {
        let [a, b, c] = order(f, turned).map(|v| s.position.at(v as usize).map(f64::from));
        let long = |a: [f64; 3], b: [f64; 3]| {
            let d = [0, 1, 2].map(|k| (b[k] - a[k]) / size[k]);
            dot(d, d).sqrt()
        };
        let Some((along, across)) = steps([long(a, b), long(b, c), long(c, a)]) else {
            continue;
        };
        if along == 0 || across == 0 {
            p.note(
                &FS_606,
                "a face whose first two corners are one point draws nothing",
            );
            continue;
        }
        let normal = normal.map(|v| f64::from(if turned { -v } else { v }));
        for v in 0..=across {
            let (v, n) = (v as f64, across as f64);
            let q: [[f64; 3]; 2] =
                [a, b].map(|e| [0, 1, 2].map(|k| e[k] + ((c[k] - e[k]) * v) / n));
            for u in 0..=along {
                let (u, n) = (u as f64, along as f64);
                let at = [0, 1, 2].map(|k| q[0][k] + ((q[1][k] - q[0][k]) * u) / n);
                let Some(there @ [x, y, z]) = voxel(&to, at.map(|v| v as f32), dims) else {
                    continue;
                };
                walls.set(x, y, z);
                let Some(back) = &back else { continue };
                let centre = through(back, there.map(|v| v as f32)).map(f64::from);
                let way = [0, 1, 2].map(|k| at[k] - centre[k]);
                let far = dot(way, way).sqrt();
                let kept = nearest.entry((z * h + y) * w + x).or_insert((10.0, 0.0));
                if far <= f64::from(kept.0) {
                    *kept = (far as f32, dot(way.map(|v| v / far), normal) as f32);
                }
            }
        }
    }
    // the box around the shell, two voxels more
    let mut lo = dims;
    let mut hi = [0; 3];
    for z in 0..d {
        for y in 0..h {
            let row = walls.row(y, z);
            let Some(first) = row.iter().position(|&b| b != 0) else {
                continue;
            };
            let last = row.iter().rposition(|&b| b != 0).unwrap_or(first);
            let from = first * 64 + row[first].trailing_zeros() as usize;
            let to = last * 64 + 63 - row[last].leading_zeros() as usize;
            for (k, (a, b)) in [(from, to), (y, y), (z, z)].into_iter().enumerate() {
                lo[k] = lo[k].min(a);
                hi[k] = hi[k].max(b);
            }
        }
    }
    if lo[0] > hi[0] {
        return Err(no_shell(p));
    }
    let start = lo.map(|v| v.saturating_sub(2));
    let count = [0, 1, 2].map(|k| (hi[k] - lo[k] + 4).min(dims[k] - start[k]));
    let mut cut = Bits::new(count, false);
    for z in 0..count[2] {
        for y in 0..count[1] {
            for x in 0..count[0] {
                if walls.has(start[0] + x, start[1] + y, start[2] + z) {
                    cut.set(x, y, z);
                }
            }
        }
    }
    let beyond = outside(&cut);
    let mut out = Bits::new(dims, false);
    for z in 0..count[2] {
        for y in 0..count[1] {
            for x in 0..count[0] {
                let wall = cut.has(x, y, z) && !beyond.has(x, y, z);
                if beyond.has(x, y, z) {
                    continue;
                }
                let at = [start[0] + x, start[1] + y, start[2] + z];
                let inwards = !wall
                    || nearest
                        .get(&((at[2] * h + at[1]) * w + at[0]))
                        .is_none_or(|n| n.1 >= 0.0);
                if inwards {
                    out.set(at[0], at[1], at[2]);
                }
            }
        }
    }
    Ok(out)
}

/// FS-608: a surface that does not cross the volume.
fn no_shell(p: &mut Process) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_608, "FreeSurfer's messages");
        for _ in 0..3 {
            p.put_out(
                b"MRI::Shape::Shape(): volume size must be greater than 0 in every dimension\n",
            );
        }
        p.error(b"could not allocate memory for -999996 slices");
    } else {
        p.note(&FS_608, "what is wrong");
        p.error(b"MRISfillInterior: the surface does not cross the volume (no voxel of its shell is inside it)");
    }
    Stop::Exit(1)
}

fn rows(m: &Matrix) -> [[f32; 4]; 3] {
    [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)))
}

/// The matrix that FreeSurfer keeps from the first surface it draws (FS-604).
struct Kept(Option<Matrix>);

impl Kept {
    fn of(&mut self, p: &mut Process, own: &Matrix) -> Matrix {
        let Some(kept) = &self.0 else {
            self.0 = Some(own.clone());
            return own.clone();
        };
        if rows(kept) == rows(own) {
            return own.clone();
        }
        if p.mode().reproduce() {
            p.note(&FS_604, "the first surface's geometry");
            return kept.clone();
        }
        p.note(&FS_604, "each surface's own geometry");
        own.clone()
    }
}

/// The segmentation edited and written.
pub(super) fn edit(p: &mut Process, files: &Files, mut head: Head) -> Result<(), Stop> {
    let table = p.ctab_read_default();
    let mut kept = Kept(None);
    for h in 0..2 {
        // (both hemispheres refused: FreeSurfer reads the right one and leaves the segmentation)
        let Some(pair) = &head.surfaces[h] else {
            continue;
        };
        if files.o.only == [true; 2] {
            continue;
        }
        p.put_out(format!("inserting {} into aseg...\n", ["LH", "RH"][h]).as_bytes());
        let [white, pial] = pair;
        let own = [
            to_voxels(p, white, &head.volume)?,
            to_voxels(p, pial, &head.volume)?,
        ];
        let outer = kept.of(p, &own[1]);
        let inner = kept.of(p, &own[0]);
        let turned = head.turned[h];
        let (outer, inner) = (rows(&outer), rows(&inner));
        let drawn = |s, m| Drawn { s, turned, m };
        let cortex = ribbon(p, drawn(white, &inner), drawn(pial, &outer), &head.volume);
        let within = interior(p, white, turned, &own[0], &head.volume)?;
        set(p, &mut head.volume, &cortex, &within, MATTER[h])?;
    }
    let name = files.of("mri", b"aseg.ribbon.mgz");
    p.put_out(&[b"writing output to ", &name[..], b"\n"].concat());
    if let Some(t) = table {
        head.volume.ct = Some(t);
    }
    save(p, &mut head.volume, &name)
}

/// One hemisphere's cortex in the segmentation.
fn set(
    p: &mut Process,
    seg: &mut Mri,
    cortex: &Bits,
    within: &Bits,
    [white, grey]: [i32; 2],
) -> Result<(), Stop> {
    let [w, h, d] = cortex.dims;
    let value = |p: &mut Process, seg: &Mri, [x, y, z]: [usize; 3]| {
        p.mri_get_vox_val(seg, x as i32, y as i32, z as i32, 0, 0)
    };
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                // (a voxel's own label is rounded, 2.5 is cortex; its neighbours' lose their fraction, 3.5 is no ventricle: observed)
                let before = value(p, seg, [x, y, z])?;
                let before = p.nint(before.into());
                let after = if cortex.has(x, y, z) {
                    if !MATTER.as_flattened().contains(&before) {
                        continue;
                    }
                    let around = |v: usize, n: usize| [v.saturating_sub(1), v, (v + 1).min(n - 1)];
                    let mut beside = false;
                    for x in around(x, w) {
                        for y in around(y, h) {
                            for z in around(z, d) {
                                beside =
                                    beside || BESIDE.contains(&(value(p, seg, [x, y, z])? as i32));
                            }
                        }
                    }
                    if beside {
                        continue;
                    }
                    grey
                } else if before == grey {
                    if within.has(x, y, z) { white } else { 0 }
                } else {
                    continue;
                };
                p.mri_set_vox_val(seg, x as i32, y as i32, z as i32, 0, after as f32, 0)?;
            }
        }
    }
    Ok(())
}
