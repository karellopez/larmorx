// SPDX-License-Identifier: Apache-2.0
//! A surface's filled interior on a volume's grid (`specs/freesurfer-filter.md` §33, `MRISfillInterior` into a
//! volume that is given; `specs/freesurfer-surfio.md` §118, §154.7), and the signed distance to it.
//!
//! Every face is drawn as points half a voxel apart. A voxel that holds one is the surface's **shell**; the point
//! nearest to its centre says on which side of the surface that centre lies. What the outside cannot reach through
//! the shell is the interior, with the shell's voxels whose centres lie inside.
//!
//! The volume is cut into layers of slices, a job each: it draws the faces that touch its layer, in the file's order,
//! into its own voxels, so that nothing is joined afterwards and the result is the same for any number of threads. Only
//! the box around the surface has numbers.

use std::ops::Range;

use larmorx_core::defects::{FS_606, FS_608};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Shape, fours};
use larmorx_fs_surf::surface::Surface;

use crate::bits::{Bits, share};

/// The first three rows of a matrix of points.
type Rows = [[f32; 4]; 3];
type Point = [f64; 3];

/// A point (its coordinates in single precision) through a matrix.
#[inline(always)]
fn through(m: &Rows, [x, y, z]: [f32; 3]) -> [f32; 3] {
    m.map(|[a, b, c, d]| 0.0 + a * x + b * y + c * z + d)
}

/// The nearest whole number, a half away from 0; none for what no volume has.
#[inline(always)]
fn nearest(v: f32) -> i32 {
    let v = f64::from(v);
    // (a NaN and what lies beyond an `int` are outside every volume)
    let n = if v < 0.0 { v - 0.5 } else { v + 0.5 };
    if n.is_nan() { i32::MIN } else { n as i32 }
}

fn less(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// A face's points: how many steps along its first edge, and from there to its third corner.
fn steps([a, b, c]: &[Point; 3], sizes: Point) -> [i32; 2] {
    let length = |from: Point, to: Point| {
        let d = less(to, from);
        let [x, y, z] = [d[0] / sizes[0], d[1] / sizes[1], d[2] / sizes[2]];
        (x * x + y * y + z * z).sqrt()
    };
    let [first, second, third] = [length(*a, *b), length(*b, *c), length(*c, *a)];
    let most = if first >= second && first >= third {
        first
    } else if second >= first && second >= third {
        second
    } else {
        third
    };
    // (no number, or beyond an `int`: no point)
    let whole = |v: f64| {
        let v = v.ceil();
        if v.is_nan() || v >= f64::from(i32::MAX) {
            -1
        } else {
            v as i32
        }
    };
    [whole(2.0 * first), whole(2.0 * most)]
}

/// A layer of slices: its part of the box's numbers.
struct Layer<'a> {
    slices: Range<i32>,
    /// The nearest point's distance from a voxel's centre, and the cosine between its direction and the face's normal.
    nearest: &'a mut [[f32; 2]],
    shell: &'a mut [u64],
}

/// A surface on a volume's grid.
struct Drawing<'a> {
    at: &'a [[f32; 4]],
    faces: &'a [[u32; 3]],
    normals: &'a [[f32; 4]],
    to_voxel: Rows,
    to_ras: Rows,
    sizes: Point,
    /// The box that holds the surface: columns, rows, slices.
    within: [Range<i32>; 3],
    /// The first and the last slice of each face.
    slices: Vec<[i32; 2]>,
    /// Words of a row of the shell.
    words: usize,
}

impl Drawing<'_> {
    fn draw(&self, layer: &mut Layer<'_>) {
        let [columns, rows, _] = &self.within;
        let (wide, high) = (columns.len(), rows.len());
        for (f, face) in self.faces.iter().enumerate() {
            let [low, high_slice] = self.slices[f];
            if high_slice < layer.slices.start || low >= layer.slices.end {
                continue;
            }
            let corners = face.map(|v| {
                let [x, y, z, _] = self.at[v as usize];
                [x, y, z].map(f64::from)
            });
            let [a, b, c] = corners;
            let [nx, ny, nz, _] = self.normals[f].map(f64::from);
            let [along, across] = steps(&corners, self.sizes);
            let (ca, cb) = (less(c, a), less(c, b));
            for v in 0..=across {
                let (v, n) = (f64::from(v), f64::from(across));
                let p: Point = std::array::from_fn(|k| a[k] + ca[k] * v / n);
                let q: Point = std::array::from_fn(|k| b[k] + cb[k] * v / n);
                let pq = less(q, p);
                for u in 0..=along {
                    let (u, n) = (f64::from(u), f64::from(along));
                    let s: Point = std::array::from_fn(|k| p[k] + pq[k] * u / n);
                    let [x, y, z] = through(&self.to_voxel, s.map(|v| v as f32)).map(nearest);
                    let inside = columns.contains(&x) & rows.contains(&y);
                    if !(inside & layer.slices.contains(&z)) {
                        continue;
                    }
                    let centre = through(&self.to_ras, [x, y, z].map(|v| v as f32));
                    let [dx, dy, dz] = less(s, centre.map(f64::from));
                    let far = (dx * dx + dy * dy + dz * dz).sqrt();
                    let slice = (z - layer.slices.start) as usize;
                    let (x, y) = ((x - columns.start) as usize, (y - rows.start) as usize);
                    let row = slice * high + y;
                    layer.shell[row * self.words + x / 64] |= 1 << (x % 64);
                    let kept = &mut layer.nearest[row * wide + x];
                    // (a point on the centre has no direction: its cosine is no number)
                    if far <= f64::from(kept[0]) {
                        let cosine = dx / far * nx + dy / far * ny + dz / far * nz;
                        *kept = [far as f32, cosine as f32];
                    }
                }
            }
        }
    }
}

/// A new volume's matrix from a surface's coordinates to its voxels, and back.
fn matrices(p: &mut Process, s: &Surface, m: &Mri) -> Result<[Rows; 2], Stop> {
    let rows = |m: &Matrix| [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
    let to_scanner = if s.geometry.valid == 1 {
        p.vg_tkreg_to_ras(&s.geometry)?
    } else {
        match p.tkreg_to_scanner(&m.geom, None)? {
            Returned::New(m) => Some(m),
            _ => None,
        }
    };
    let from_scanner = p.extract_r_to_i(&m.geom)?;
    let made = p.matrix_multiply(from_scanner.as_ref(), to_scanner.as_ref(), None)?;
    let Returned::New(to_voxel) = made else {
        return Err(Stop::Exit(codes::BAD_PARM & 0xff));
    };
    let Some(to_ras) = p.inverse_of(&to_voxel)? else {
        // (FreeSurfer's product of the first point then ends its program)
        p.matrix_multiply(None, Some(&to_voxel), None)?;
        return Err(Stop::Exit(codes::BAD_PARM & 0xff));
    };
    Ok([rows(&to_voxel), rows(&to_ras)])
}

/// `MRISfillInterior(surface, <the volume's voxel size>, volume)`: the volume's voxels inside a surface.
pub fn interior(p: &mut Process, s: &Surface, m: &Mri, threads: usize) -> Result<Bits, Stop> {
    let size = [m.geom.width, m.geom.height, m.geom.depth];
    let [to_voxel, to_ras] = matrices(p, s, m)?;
    // (the faces' unit normals)
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.threads = threads.max(1);
    shape.measure_triangles(p);
    let faces = s.mesh.faces();
    let places: Vec<[i32; 3]> = shape
        .at
        .iter()
        .map(|&[x, y, z, _]| through(&to_voxel, [x, y, z]).map(nearest))
        .collect();
    // (a point between vertices can round one voxel farther than they do)
    let mut within = [0, 1, 2].map(|k| {
        let used = places.iter().map(|q| q[k]);
        let ends = used.fold([i32::MAX, i32::MIN], |[a, b], v| [a.min(v), b.max(v)]);
        ends[0].saturating_sub(1).clamp(0, size[k])..ends[1].saturating_add(2).clamp(0, size[k])
    });
    if within.iter().any(Range::is_empty) {
        within = [0..0, 0..0, 0..0];
    }
    let slices = faces.iter().map(|f| {
        let z = f.map(|v| places[v as usize][2]);
        let [low, high] = [z.iter().min(), z.iter().max()].map(|v| v.copied().unwrap_or(0));
        [low.saturating_sub(1), high.saturating_add(1)]
    });
    let extent = within.clone().map(|r| r.len());
    let drawing = Drawing {
        at: &shape.at,
        faces,
        normals: &shape.face,
        to_voxel,
        to_ras,
        sizes: [m.geom.xsize, m.geom.ysize, m.geom.zsize].map(f64::from),
        slices: slices.collect(),
        words: extent[0].div_ceil(64),
        within: within.clone(),
    };
    let slice = extent[0] * extent[1];
    // (where no point is nearer: ten away, beside the face)
    let mut numbers = vec![[10f32, 0.0]; slice * extent[2]];
    let mut shell = vec![0u64; drawing.words * extent[1] * extent[2]];
    if slice > 0 {
        let deep = match threads {
            0 | 1 => extent[2],
            n => extent[2].div_ceil(4 * n),
        };
        let parts = numbers.chunks_mut(slice * deep);
        let parts = parts.zip(shell.chunks_mut(drawing.words * extent[1] * deep));
        let first = within[2].start;
        let layers: Vec<Layer<'_>> = parts
            .enumerate()
            .map(|(k, (nearest, shell))| Layer {
                slices: first + (k * deep) as i32
                    ..(first + ((k + 1) * deep) as i32).min(within[2].end),
                nearest,
                shell,
            })
            .collect();
        share(threads, layers, |mut layer| drawing.draw(&mut layer));
    }
    let flat = faces
        .iter()
        .any(|f| f[0] == f[1] || shape.at[f[0] as usize][..3] == shape.at[f[1] as usize][..3]);
    if flat {
        p.note(
            &FS_606,
            "a face whose first two corners are one point draws nothing",
        );
    }
    drop((places, shape));
    fill(p, size, &within, &numbers, &shell)
}

/// The interior from the shell and its voxels' cosines.
fn fill(
    p: &mut Process,
    size: [i32; 3],
    within: &[Range<i32>; 3],
    numbers: &[[f32; 2]],
    shell: &[u64],
) -> Result<Bits, Stop> {
    let extent = within.clone().map(|r| r.len());
    let words = extent[0].div_ceil(64).max(1);
    // the shell's own box, in the whole volume
    let (mut low, mut high) = ([i32::MAX; 3], [i32::MIN; 3]);
    let place = |r: usize| {
        let (y, z) = (r % extent[1].max(1), r / extent[1].max(1));
        [y as i32 + within[1].start, z as i32 + within[2].start]
    };
    let rows = || shell.chunks(words).enumerate();
    for (r, line) in rows().filter(|(_, line)| line.iter().any(|&w| w != 0)) {
        let first = line.iter().position(|&w| w != 0).unwrap_or(0);
        let last = line.iter().rposition(|&w| w != 0).unwrap_or(0);
        let ends = [
            64 * first as i32 + line[first].trailing_zeros() as i32,
            64 * last as i32 + 63 - line[last].leading_zeros() as i32,
        ];
        let [y, z] = place(r);
        let ends = [ends.map(|x| x + within[0].start), [y, y], [z, z]];
        for k in 0..3 {
            (low[k], high[k]) = (low[k].min(ends[k][0]), high[k].max(ends[k][1]));
        }
    }
    if low[0] > high[0] {
        if p.mode().reproduce() {
            p.note(&FS_608, "FreeSurfer's messages");
            let text =
                "MRI::Shape::Shape(): volume size must be greater than 0 in every dimension\n";
            p.put_out(text.repeat(3).as_bytes());
            p.error_exit(
                codes::NO_MEMORY,
                b"could not allocate memory for -999996 slices\n",
            )?;
            return Err(Stop::Exit(1));
        }
        p.note(&FS_608, "its own message");
        p.put_err(b"MRISfillInterior: the surface does not cross the volume (no voxel of its shell is inside it)\n");
        return Err(Stop::Exit(1));
    }
    // (two voxels before the shell, one after it)
    let bounds = [0, 1, 2].map(|k| {
        let from = (low[k] - 2).max(0);
        from..from + (high[k] - low[k] + 4).min(size[k] - from)
    });
    let mut walls = Bits::none(size);
    let mut inside = Bits::none(size);
    for (r, line) in rows().filter(|(_, line)| line.iter().any(|&w| w != 0)) {
        let [y, z] = place(r);
        for (k, &word) in line.iter().enumerate() {
            let mut left = word;
            while left != 0 {
                let x = 64 * k + left.trailing_zeros() as usize;
                left &= left - 1;
                let at = [x as i32 + within[0].start, y, z];
                walls.set(at);
                if numbers[r * extent[0] + x][1] >= 0.0 {
                    inside.set(at);
                }
            }
        }
    }
    let mut free = walls.clone().others();
    free.keep_within(&bounds);
    let mut outside = Bits::none(size);
    for n in 0..8 {
        let at = [0, 1, 2].map(|k| match n >> k & 1 {
            0 => bounds[k].start,
            _ => bounds[k].end - 1,
        });
        outside.set(at);
    }
    outside.reach(&free);
    free.leave_out(&outside);
    inside.join(&free);
    Ok(inside)
}

/// `MRIScomputeDistanceToSurface` for a volume at its voxel size: the signed distance to a surface, mm, negative
/// inside, up to ten voxels of 1 mm (or as many as make 10 mm).
pub fn distance(p: &mut Process, s: &Surface, m: &Mri, threads: usize) -> Result<Mri, Stop> {
    let inside = interior(p, s, m, threads)?;
    let mut mask = crate::voxels::like(p, m, types::FLOAT, 1)?;
    let voxels = mask.voxels.as_deref_mut().unwrap_or_default();
    let voxels = voxels.as_chunks_mut::<4>().0;
    inside.places().for_each(|k| voxels[k] = 1f32.to_le_bytes());
    drop(inside);
    let most = p.nint(f64::from(10.0 / m.geom.xsize)) as f32;
    let made = p.mri_distance_transform(&mut mask, Dst::New, 1, most, 1, None)?;
    match made {
        VolOut::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}
