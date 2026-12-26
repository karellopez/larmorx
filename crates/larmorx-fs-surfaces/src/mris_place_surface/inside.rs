// SPDX-License-Identifier: Apache-2.0
//! How far a point is from a surface, below 0 inside it: the surface's interior drawn on a fine grid and that grid's distances
//! (`specs/freesurfer-filter.md` §33, §6; `specs/freesurfer-mris-place-surface.md` §9.2).

use larmorx_core::defects::FS_608;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape};

use super::grid::{Grid, Way};

/// A map of signed distances, mm, and the way to it.
pub(crate) struct Distances {
    pub grid: Grid<f32>,
    pub way: Way,
}

/// What a place outside a map samples as, mm.
const FAR: f64 = 100.0;

impl Distances {
    fn new(p: &mut Process, surface: &VolGeom, map: &Mri) -> Result<Distances, Stop> {
        let mut grid = Grid::new(p, map, |v| v)?;
        grid.outside = FAR;
        Ok(Distances {
            way: Way::new(p, surface, map)?,
            grid,
        })
    }

    /// The distance at a point; far outside of everything where the map ends.
    #[inline(always)]
    pub fn at(&self, q: [f64; 3]) -> f64 {
        self.grid.at(self.way.of(q))
    }

    /// Whether a point's voxel is one of the map's.
    #[inline(always)]
    pub fn holds(&self, q: [f64; 3]) -> bool {
        let q = self.way.of(q);
        (0..3).all(|k| {
            let c = nint(q[k]);
            c >= 0 && c < self.grid.size[k] as i64
        })
    }
}

fn nint(v: f64) -> i64 {
    (if v < 0.0 { v - 0.5 } else { v + 0.5 }) as i64
}

/// The distances to the voxels of a volume that hold `label`, no farther than `most` voxels, negative inside.
pub(crate) fn from_label(
    p: &mut Process,
    surface: &VolGeom,
    m: &mut Mri,
    label: i32,
    most: f32,
) -> Result<Distances, Stop> {
    const SIGNED: i32 = 1;
    let VolOut::New(map) = p.mri_distance_transform(m, Dst::New, label, most, SIGNED, None)? else {
        return Err(Stop::Exit(1));
    };
    Distances::new(p, surface, &map)
}

/// The distances to a surface on a grid of `resolution` mm with `margin` voxels around it.
pub(crate) fn of_surface(
    p: &mut Process,
    surface: &VolGeom,
    s: &Shape,
    resolution: f64,
    margin: i32,
    most: f32,
) -> Result<Distances, Stop> {
    let mut m = bounding_volume(p, surface, s, resolution)?;
    fill(p, surface, s, &mut m)?;
    tell_box(p, [m.geom.width, m.geom.height, m.geom.depth]);
    // (in a process of its own: what the library notes about a header's fields that nothing reads here is no news of this program)
    let mut q = Process::silent(p.env.clone(), p.mode());
    let Some(mut wide) = q.mri_extract_region_and_pad(&mut m, None, margin)? else {
        return Err(Stop::Exit(1));
    };
    drop(m);
    from_label(p, surface, &mut wide, 1, most)
}

/// The lines about a map of a surface.
pub(crate) fn tell_box(p: &mut Process, [x, y, z]: [i32; 3]) {
    let region = format!("(region->dx, region->dy, region->dz) = ({x}, {y}, {z})\n");
    p.put_out(format!("(box.dx, box.dy, box.dz) = ({x}, {y}, {z})\n{region}{region}").as_bytes());
}

/// A volume of bytes that holds the surface, its voxels `resolution` mm wide along the axes of the surface's own volume.
fn bounding_volume(
    p: &mut Process,
    surface: &VolGeom,
    s: &Shape,
    resolution: f64,
) -> Result<Mri, Stop> {
    let way = Way::to(p, surface, surface)?;
    let ([a, b], sizes) = (
        [s.bounds.low, s.bounds.high].map(|c| way.single(c).map(f64::from)),
        [surface.xsize, surface.ysize, surface.zsize],
    );
    let mut size = [0i32; 3];
    let mut middle = [0f32; 4];
    middle[3] = 1.0;
    for k in 0..3 {
        let least = if b[k] < a[k] { b[k] } else { a[k] };
        let most = if a[k] < b[k] { b[k] } else { a[k] };
        let (low, high) = (least.floor() as i32, most.ceil() as i32);
        let n = high - low + 1;
        size[k] = (f64::from(n as f32 * sizes[k]) / resolution).ceil() as i32;
        middle[k] = (f64::from(low) + f64::from(n) * 0.5) as f32;
    }
    let to_scanner = p.extract_i_to_r(surface)?;
    let mut m = p.mri_alloc(size[0], size[1], size[2], types::UCHAR, 1, true)?;
    let g = &mut m.geom;
    (g.x, g.y, g.z) = (surface.x, surface.y, surface.z);
    (g.xsize, g.ysize, g.zsize) = (resolution as f32, resolution as f32, resolution as f32);
    g.c = std::array::from_fn(|r| {
        let r = r as i32 + 1;
        (0..4).fold(0.0, |sum, c| {
            sum + to_scanner.at(r, c + 1) * middle[c as usize]
        })
    });
    (g.ras_good_flag, g.valid) = (1, 1);
    (g.i_to_r, g.r_to_i) = (None, None);
    Ok(m)
}

/// Sets the voxels inside a surface, and those it passes whose middle lies inside of it, to 1.
fn fill(p: &mut Process, surface: &VolGeom, s: &Shape, m: &mut Mri) -> Result<(), Stop> {
    let way = Way::new(p, surface, m)?;
    let rows = way.rows();
    let mut whole = Matrix::zeros(4, 4, MATRIX_REAL);
    for (r, row) in rows.iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            whole.set(r as i32 + 1, c as i32 + 1, *v);
        }
    }
    whole.set(4, 4, 1.0);
    let Returned::New(back) = p.matrix_inverse(Some(&whole), None)? else {
        return Err(Stop::Exit(1));
    };
    let back: [[f32; 4]; 3] =
        std::array::from_fn(|r| std::array::from_fn(|c| back.at(r as i32 + 1, c as i32 + 1)));
    let size = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n as usize);
    let voxel = [m.geom.xsize, m.geom.ysize, m.geom.zsize].map(f64::from);
    let n = size.iter().product::<usize>();
    const SHELL: u8 = 2;
    let mut mark = vec![0u8; n];
    // (the nearest sample of each voxel on the shell, and the cosine of the way to it with the face's normal)
    let mut near: std::collections::HashMap<u32, (f32, f32)> = std::collections::HashMap::new();
    let (mut low, mut high) = ([usize::MAX; 3], [0usize; 3]);
    for (f, face) in s.mesh.faces().iter().enumerate() {
        let at = |k: usize| -> [f64; 3] {
            let p: &Four = &s.at[face[k] as usize];
            [p[0], p[1], p[2]].map(f64::from)
        };
        let (a, b, c) = (at(0), at(1), at(2));
        let long = |a: &[f64; 3], b: &[f64; 3]| {
            let d: [f64; 3] = std::array::from_fn(|k| (b[k] - a[k]) / voxel[k]);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        };
        let (d0, d1, d2) = (long(&a, &b), long(&b, &c), long(&c, &a));
        let most = if d0 >= d1 && d0 >= d2 {
            d0
        } else if d1 >= d0 && d1 >= d2 {
            d1
        } else {
            d2
        };
        let (nu, nv) = ((2.0 * d0).ceil(), (2.0 * most).ceil());
        let normal = [s.face[f][0], s.face[f][1], s.face[f][2]].map(f64::from);
        let along = |a: &[f64; 3], b: &[f64; 3], i: f64, n: f64| -> [f64; 3] {
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * i / n)
        };
        for v in 0..=nv as i64 {
            let (from, to) = (along(&a, &c, v as f64, nv), along(&b, &c, v as f64, nv));
            for u in 0..=nu as i64 {
                let q = along(&from, &to, u as f64, nu);
                let at = way.of(q).map(|c| if c.is_nan() { -1 } else { nint(c) });
                if (0..3).any(|k| at[k] < 0 || at[k] >= size[k] as i64) {
                    continue;
                }
                let place = at.map(|c| c as usize);
                let i = (place[2] * size[1] + place[1]) * size[0] + place[0];
                if mark[i] == 0 {
                    mark[i] = SHELL;
                    for k in 0..3 {
                        low[k] = low[k].min(place[k]);
                        high[k] = high[k].max(place[k]);
                    }
                }
                let [x, y, z] = at.map(|c| c as f32);
                let middle = back.map(|r| f64::from(((r[0] * x + r[1] * y) + r[2] * z) + r[3]));
                let d: [f64; 3] = std::array::from_fn(|k| q[k] - middle[k]);
                let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let kept = near.entry(i as u32).or_insert((10.0, 0.0));
                if far > f64::from(kept.0) {
                    continue;
                }
                let d = d.map(|c| c / far);
                let cosine = (d[0] * normal[0] + d[1] * normal[1]) + d[2] * normal[2];
                *kept = (far as f32, cosine as f32);
            }
        }
    }
    if low[0] == usize::MAX {
        if p.mode().reproduce() {
            p.note(&FS_608, "the end of the program at the empty box");
        }
        p.error_exit(
            codes::BAD_PARM,
            b"MRISfillInterior: the surface does not cross the volume (no voxel of its shell is inside it)",
        )?;
    }
    // what is reached from the box's corners without crossing the shell is outside
    const MARGIN: usize = 2;
    let low = low.map(|c| c.saturating_sub(MARGIN));
    let high: [usize; 3] = std::array::from_fn(|k| (high[k] + MARGIN).min(size[k] - 1));
    const OUTSIDE: u8 = 1;
    let row = |y: usize, z: usize| (z * size[1] + y) * size[0];
    let mut open: Vec<[u32; 3]> = Vec::new();
    for corner in 0..8 {
        let at: [usize; 3] = std::array::from_fn(|k| {
            if corner >> k & 1 == 0 {
                low[k]
            } else {
                high[k]
            }
        });
        // (a corner is outside whatever lies there)
        mark[row(at[1], at[2]) + at[0]] = OUTSIDE;
        open.push(at.map(|c| c as u32));
    }
    while let Some(at) = open.pop() {
        let [x, y, z] = at.map(|c| c as usize);
        // along the row both ways, the rows beside it looked at on the way
        let first = row(y, z);
        let (mut from, mut to) = (x, x);
        while from > low[0] && mark[first + from - 1] == 0 {
            from -= 1;
            mark[first + from] = OUTSIDE;
        }
        while to < high[0] && mark[first + to + 1] == 0 {
            to += 1;
            mark[first + to] = OUTSIDE;
        }
        let mut beside = |y: usize, z: usize| {
            let first = row(y, z);
            let mut run = false;
            for x in from..=to {
                let free = mark[first + x] == 0;
                if free && !run {
                    mark[first + x] = OUTSIDE;
                    open.push([x, y, z].map(|c| c as u32));
                }
                run = free;
            }
        };
        if y > low[1] {
            beside(y - 1, z);
        }
        if y < high[1] {
            beside(y + 1, z);
        }
        if z > low[2] {
            beside(y, z - 1);
        }
        if z < high[2] {
            beside(y, z + 1);
        }
    }
    let Some(voxels) = &mut m.voxels else {
        return Err(Stop::Exit(1));
    };
    voxels.fill(0);
    for z in low[2]..=high[2] {
        for y in low[1]..=high[1] {
            for i in row(y, z) + low[0]..=row(y, z) + high[0] {
                voxels[i] = match mark[i] {
                    OUTSIDE => 0,
                    SHELL => u8::from(near.get(&(i as u32)).is_some_and(|k| k.1 >= 0.0)),
                    _ => 1,
                };
            }
        }
    }
    Ok(())
}
