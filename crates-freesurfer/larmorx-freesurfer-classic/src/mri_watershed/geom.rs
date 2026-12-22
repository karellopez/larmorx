// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What the template deformation's steps share (`mri_watershed/mri_watershed.cpp`): the map from
//! surface coordinates to voxels (`myWorldToVoxel`: `MRIworldToVoxel`, or `MRIsurfaceRASToVoxel`
//! with `-useSRAS`), the 26 directions and `find_normal` (5020-5081), `mean` (6810-6824), the
//! surfaces' 1-hop neighbour lists laid out flat, the mean of a vertex's neighbours and the
//! convergence test every deformation loop repeats.
//!
//! The arithmetic is the official build's (GCC 8.4.0, `-O3`, SSE2, no fused operations): plain
//! `float` and `double` operations in the source's order, `sqrtf` for `sqrt` of a `float`.

use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::rows4x4;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::vol_geom::{voxel_to_world, world_to_voxel};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_volume::coords::{
    surface_ras_to_voxel, voxel_from_surface_ras, voxel_to_surface_ras,
};

use larmorx_freesurfer_core::globals::Globals;

use super::main::Run;

/// `(int)(t + 0.5)` as x86-64 converts it: the truncation of the sum, `INT_MIN` for what an `int`
/// cannot hold and for a NaN (so such a point is outside every volume).
#[inline(always)]
pub fn vi(t: f64) -> i32 {
    let v = t + 0.5;
    if v > -2147483649.0 && v < 2147483648.0 {
        v as i32
    } else {
        i32::MIN
    }
}

/// `(int) x` as x86-64 converts it.
#[inline(always)]
pub fn cvt(x: f64) -> i32 {
    if x > -2147483649.0 && x < 2147483648.0 {
        x as i32
    } else {
        i32::MIN
    }
}

/// `(unsigned long) x` as GCC 8.4.0's x86-64 code converts it: below 2^63 `cvttss2si`'s 64 bits (a
/// negative number wraps, a NaN gives 2^63), from 2^63 on the same of `x - 2^63` with the top
/// bit flipped.
#[inline]
pub fn cvt_ulong(x: f64) -> u64 {
    const TOP: f64 = 9_223_372_036_854_775_808.0;
    let s = |v: f64| -> i64 {
        if v >= -TOP && v < TOP {
            v as i64
        } else {
            i64::MIN
        }
    };
    if x >= TOP {
        (s(x - TOP) as u64) ^ (1 << 63)
    } else {
        s(x) as u64
    }
}

/// `myWorldToVoxel` of the volumes' shared geometry: its matrix's rows and the dimensions.
#[derive(Clone, Copy, Debug, Default)]
pub struct ToVox {
    m: [[f32; 4]; 3],
    pub w: i32,
    pub h: i32,
    pub d: i32,
    /// The voxels from one row to the next (`vox_per_row`).
    row: usize,
}

impl ToVox {
    /// The map of `mri` (every volume of the skull strip has its geometry), `sras` with
    /// `-useSRAS`. A geometry that cannot be inverted ends the program as FreeSurfer's first
    /// conversion does.
    pub fn new(g: &mut Globals, r: &mut Run, mri: &Mri, sras: bool) -> Result<ToVox, Fatal> {
        let mut vg = mri.vg.clone();
        let m = if sras {
            surface_ras_to_voxel(g, r.out, r.err, &mut vg, 0.0, 0.0, 0.0)?;
            voxel_from_surface_ras(g, r.out, r.err, &mut vg)?
        } else {
            world_to_voxel(g, r.out, r.err, &mut vg, 0.0, 0.0, 0.0)?;
            vg.r_to_i.clone()
        };
        let rows = m.as_ref().and_then(rows4x4).expect("a 4 x 4 real matrix");
        Ok(ToVox {
            m: [rows[0], rows[1], rows[2]],
            w: vg.width,
            h: vg.height,
            d: vg.depth,
            row: mri.vox_per_row.max(0) as usize,
        })
    }

    /// Whether the two maps' matrices differ.
    pub fn differs(&self, o: &ToVox) -> bool {
        self.m != o.m
    }

    /// The voxel position of a surface point (`MatrixMultiply`'s `float` sums).
    #[inline(always)]
    pub fn at(&self, x: f32, y: f32, z: f32) -> [f64; 3] {
        let f = |m: &[f32; 4]| f64::from(0.0 + x * m[0] + y * m[1] + z * m[2] + m[3]);
        [f(&self.m[0]), f(&self.m[1]), f(&self.m[2])]
    }

    /// The voxel a surface point falls in, each coordinate `(int)(t + 0.5)`; `None` outside the
    /// volume.
    #[inline(always)]
    pub fn voxel(&self, x: f32, y: f32, z: f32) -> Option<[i32; 3]> {
        let t = self.at(x, y, z);
        let v = [vi(t[0]), vi(t[1]), vi(t[2])];
        (v[0] >= 0 && v[0] < self.w && v[1] >= 0 && v[1] < self.h && v[2] >= 0 && v[2] < self.d)
            .then_some(v)
    }

    /// The offset of a voxel in a volume's buffer.
    #[inline(always)]
    pub fn off(&self, v: [i32; 3]) -> usize {
        (v[2] as usize * self.h as usize + v[1] as usize) * self.row + v[0] as usize
    }

    /// The byte of `data` a surface point falls in, `None` outside the volume.
    #[inline(always)]
    pub fn byte(&self, data: &[u8], x: f32, y: f32, z: f32) -> Option<u8> {
        self.voxel(x, y, z).map(|v| data[self.off(v)])
    }
}

/// `myVoxelToWorld(mri, x, y, z)`.
pub fn to_world(
    g: &mut Globals,
    r: &mut Run,
    mri: &Mri,
    sras: bool,
    p: [f64; 3],
) -> Result<[f64; 3], Fatal> {
    let mut vg = mri.vg.clone();
    if sras {
        let (_, p) = voxel_to_surface_ras(g, r.out, r.err, &mut vg, p[0], p[1], p[2])?;
        Ok(p)
    } else {
        let (x, y, z) = voxel_to_world(g, r.out, r.err, &mut vg, p[0], p[1], p[2])?;
        Ok([x, y, z])
    }
}

/// `init_direction(MRI_var)`: the 26 unit vectors to a voxel's neighbours.
pub fn init_direction() -> [[f32; 3]; 26] {
    let mut d = [[0.0f32; 3]; 26];
    let mut p = 0;
    for i in -1i32..2 {
        for j in -1i32..2 {
            for k in -1i32..2 {
                if i != 0 || j != 0 || k != 0 {
                    // `sqrt` of an `int`: in double, kept as a float
                    let norm = f64::from(i * i + j * j + k * k).sqrt() as f32;
                    d[p] = [i as f32 / norm, j as f32 / norm, k as f32 / norm];
                    p += 1;
                }
            }
        }
    }
    d
}

/// `find_normal(nx, ny, nz, n1, n2, direction)`: `n1` the direction the least aligned with `n`,
/// `n2` the unit vector along `n x n1`; `None` where that product is zero (FreeSurfer's
/// ` Problem in find normal ` error).
#[inline]
pub fn find_normal(
    nx: f32,
    ny: f32,
    nz: f32,
    direction: &[[f32; 3]; 26],
) -> Option<([f32; 3], [f32; 3])> {
    let mut k = 0;
    let mut ps = 10.0f32;
    for (p, d) in direction.iter().enumerate() {
        let mut b = d[0] * nx + d[1] * ny + d[2] * nz;
        if b < 0.0 {
            b = -b;
        }
        if b < ps {
            ps = b;
            k = p;
        }
    }
    let n1 = direction[k];
    let mut n2 = [
        ny * n1[2] - nz * n1[1],
        nz * n1[0] - nx * n1[2],
        nx * n1[1] - ny * n1[0],
    ];
    let ps = (n2[0] * n2[0] + n2[1] * n2[1] + n2[2] * n2[2]).sqrt();
    if ps == 0.0 {
        return None;
    }
    for v in &mut n2 {
        *v /= ps;
    }
    Some((n1, n2))
}

/// The message of [`find_normal`]'s failure.
pub const NORMAL_PROBLEM: &str = "\n Problem in find normal ";

/// `mean(tab, moy)`: each of the four layers' mean, its centre weighted twice, its four
/// neighbours once.
#[inline]
pub fn mean(tab: &[[f32; 9]; 4]) -> [f32; 4] {
    std::array::from_fn(|p| {
        let t = &tab[p];
        (2.0 * t[4] + t[1] + t[3] + t[5] + t[7]) / 6.0
    })
}

/// A surface's 1-hop neighbours (`vt->v[0 .. vt->vnum]`), one flat list.
#[derive(Clone, Debug, Default)]
pub struct Nbrs {
    start: Vec<u32>,
    list: Vec<u32>,
}

impl Nbrs {
    pub fn new(mris: &Mris) -> Nbrs {
        let n = nverts(mris);
        let mut start = Vec::with_capacity(n + 1);
        let mut list = Vec::with_capacity(6 * n);
        start.push(0);
        for k in 0..n {
            let t = mris.topology(k);
            let v = t.v.as_deref().unwrap_or(&[]);
            list.extend(
                v.iter()
                    .take(t.vnum.max(0) as usize)
                    .map(|&v| v.max(0) as u32),
            );
            start.push(list.len() as u32);
        }
        Nbrs { start, list }
    }

    /// The neighbours of vertex `k`.
    #[inline(always)]
    pub fn of(&self, k: usize) -> &[u32] {
        &self.list[self.start[k] as usize..self.start[k + 1] as usize]
    }
}

/// `mris->nvertices`.
pub fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// The mean vector to a vertex's neighbours, split along its normal (every deformation loop's
/// first lines, in `float`).
#[derive(Clone, Copy, Debug)]
pub struct Tension {
    /// The mean difference (`sx`, `sy`, `sz`) and the mean distance (`sd`).
    pub s: [f32; 3],
    pub sd: f32,
    /// The difference's component along the normal (`nc`), as a vector (`sxn`, ...) and the rest
    /// (`sxt`, ...).
    pub nc: f32,
    pub sn: [f32; 3],
    pub st: [f32; 3],
}

/// [`Tension`] of the vertex at `p` with the normal `n` (`pos` the positions the pass began with).
#[inline(always)]
pub fn tension(pos: &[[f32; 3]], nb: &[u32], p: [f32; 3], n: [f32; 3]) -> Tension {
    let mut s = [0.0f32; 3];
    let mut sd = 0.0f32;
    for &m in nb {
        let q = pos[m as usize];
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        s[0] += d[0];
        s[1] += d[1];
        s[2] += d[2];
        sd += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    }
    let c = nb.len() as f32;
    for v in &mut s {
        *v /= c;
    }
    sd /= c;
    let nc = s[0] * n[0] + s[1] * n[1] + s[2] * n[2];
    let sn = [nc * n[0], nc * n[1], nc * n[2]];
    let st = [s[0] - sn[0], s[1] - sn[1], s[2] - sn[2]];
    Tension { s, sd, nc, sn, st }
}

/// A vector shortened to length 1 where it is longer (`if ((d = sqrt(...)) > 1.0)`).
#[inline(always)]
pub fn limit(mut v: [f32; 3]) -> [f32; 3] {
    let d = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if d > 1.0 {
        for x in &mut v {
            *x /= d;
        }
    }
    v
}

/// The step a deformation keeps from one pass to the next: `decay * previous + update * new`
/// (0.8 and 0.9), limited to 1 mm.
#[inline(always)]
pub fn momentum(od: [f32; 3], d: [f32; 3]) -> [f32; 3] {
    const DECAY: f32 = 0.8;
    const UPDATE: f32 = 0.9;
    limit(std::array::from_fn(|i| DECAY * od[i] + UPDATE * d[i]))
}

/// The last four positions of a vertex (`dist[k]`), one pass's written, and their spread (the
/// `dbuff` of the deformation loops: the squared distances to their mean, summed).
#[inline(always)]
pub fn spread(hist: &mut [[f32; 3]; 4], iter: i32, p: [f32; 3]) -> f64 {
    hist[(iter % 4) as usize] = p;
    let mut m = [0.0f64; 3];
    for h in hist.iter() {
        for i in 0..3 {
            m[i] += f64::from(h[i] / 4.0);
        }
    }
    let mut b = 0.0f64;
    for h in hist.iter() {
        let d: [f64; 3] = std::array::from_fn(|i| f64::from(h[i]) - m[i]);
        b += d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    }
    b
}

/// The convergence measure of the deformation loops: the variances of the last ten passes' mean
/// neighbour distance and mean position spread, smoothed over two passes.
#[derive(Clone, Debug, Default)]
pub struct Convergence {
    mean_sd: [f32; 10],
    mean_dist: [f32; 10],
    prev: f32,
}

impl Convergence {
    /// `cout` after pass `iter` with the means `lm` and `d10`.
    pub fn push(&mut self, iter: i32, lm: f64, d10: f64) -> f32 {
        let at = (iter % 10) as usize;
        self.mean_sd[at] = lm as f32;
        self.mean_dist[at] = d10 as f32;
        let var = |t: &[f32; 10]| {
            let mut m = 0.0f32;
            for v in t {
                m += v / 10.0;
            }
            let mut s = 0.0f32;
            for v in t {
                s += (v - m) * (v - m);
            }
            s
        };
        let mut cout = var(&self.mean_sd);
        cout += 10.0 * var(&self.mean_dist);
        let keep = cout;
        cout = (self.prev + cout) / 2.0;
        self.prev = keep;
        cout
    }
}

/// `f(k)` for every vertex, on the run's threads, in order.
pub fn map<T: Send, F: Fn(usize) -> T + Sync>(threads: usize, n: usize, f: F) -> Vec<T> {
    let parts = par::parts(threads, n);
    if parts.len() <= 1 {
        return (0..n).map(f).collect();
    }
    let f = &f;
    let v = par::run_parts(&parts, vec![(); parts.len()], |lo, hi, ()| {
        (lo..hi).map(f).collect::<Vec<T>>()
    });
    let mut out = Vec::with_capacity(n);
    for p in v {
        out.extend(p);
    }
    out
}

/// The positions of a surface.
pub fn positions(mris: &Mris) -> Vec<[f32; 3]> {
    (0..nverts(mris))
        .map(|k| {
            let v = mris.vertex(k);
            [v.x, v.y, v.z]
        })
        .collect()
}

/// The normals of a surface.
pub fn normals(mris: &Mris) -> Vec<[f32; 3]> {
    (0..nverts(mris))
        .map(|k| {
            let v = mris.vertex(k);
            [v.nx, v.ny, v.nz]
        })
        .collect()
}
