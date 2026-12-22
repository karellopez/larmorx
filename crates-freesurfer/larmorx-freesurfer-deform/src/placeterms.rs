// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The forces of the surface placement and their errors (queue item 3.5-08; relay 79 of track D):
//! `utils/mrisurf_compute_dxyz.cpp`'s `mrisComputeIntensityTerm`, `mrisComputeRepulsiveTerm`,
//! `mrisComputeSurfaceRepulsionTerm`, `mrisComputeTargetLocationTerm`, with the spring terms it adds
//! to them ([`crate::dxyz`]'s, one vertex at a time here), and `utils/mrisurf_sseTerms.cpp`'s
//! `IntensityError`, `RepulsiveEnergy`, `TargetLocationError`.
//!
//! Each of FreeSurfer's loops visits the vertices in turn and writes only the vertex's own gradient,
//! from positions and normals no loop changes, so one pass over the vertices adds a vertex's terms
//! in FreeSurfer's order, on the run's threads, with one answer for any count. The sums of the
//! errors are taken in vertex order on one thread. The buckets of the hash tables FreeSurfer builds
//! are made here by counting the vertices of each voxel ([`Cells`]): the same vertices in the same
//! (increasing) order.
//!
//! Plain arithmetic: these terms give FreeSurfer's bits wherever no NaN arises (a surface with a NaN
//! coordinate has no placement worth its bits).

use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::cols::Ring;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::props3::{Set, compute_set_normal};
use larmorx_freesurfer_surf::sras::{mris_load_ras2voxel_map, mris_surface_ras_to_voxel_cached};
use larmorx_freesurfer_surf::views::{CURRENT_VERTICES, ORIGINAL_VERTICES};
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume};

/// `REPULSE_K`, `REPULSE_E` (`include/mrisurf_base.h`).
const REPULSE_K: f64 = 1.0;
const REPULSE_E: f64 = 0.25;
/// The vertices of one block of the ordered sums.
pub(crate) const BLOCK: usize = 1024;

pub(crate) type P = [f32; 3];

/// The surface's columns the terms read: positions, normals, rip flags, and whether a vertex takes
/// no spring term (a border vertex with a positive area).
#[derive(Debug, Default)]
pub struct Cols {
    pub pos: Vec<P>,
    pub nrm: Vec<P>,
    pub rip: Vec<bool>,
    pub rim: Vec<bool>,
}

impl Cols {
    /// The columns filled from `mris` on `threads` threads.
    pub fn fill(&mut self, mris: &Mris, threads: usize) {
        let n = usize::try_from(mris.nvertices).unwrap_or(0);
        let vs = &mris.vertices.as_deref().unwrap_or(&[])[..n];
        self.pos.resize(n, [0.0; 3]);
        self.nrm.resize(n, [0.0; 3]);
        self.rip.resize(n, false);
        self.rim.resize(n, false);
        let ps = par::parts(threads, n);
        let items: Vec<_> = par::cut(&mut self.pos, &ps)
            .into_iter()
            .zip(par::cut(&mut self.nrm, &ps))
            .zip(par::cut(&mut self.rip, &ps))
            .zip(par::cut(&mut self.rim, &ps))
            .collect();
        par::run_parts(&ps, items, |lo, hi, (((p, m), r), b)| {
            for (i, v) in vs[lo..hi].iter().enumerate() {
                p[i] = [v.x, v.y, v.z];
                m[i] = [v.nx, v.ny, v.nz];
                r[i] = v.ripflag != 0;
                b[i] = v.border != 0 && v.neg == 0;
            }
        });
    }
}

/// The neighbours in use of every vertex (`vtotal` of them), in one array.
pub(crate) fn all_neighbours(mris: &Mris) -> Ring {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut off = Vec::with_capacity(n + 1);
    let mut nbr = Vec::new();
    off.push(0u32);
    for vno in 0..n {
        let t = mris.topology(vno);
        let k = usize::try_from(t.vtotal).unwrap_or(0);
        if k > 0 {
            nbr.extend_from_slice(&t.v.as_deref().expect("VERTEX_TOPOLOGY::v is NULL")[..k]);
        }
        off.push(nbr.len() as u32);
    }
    Ring { off, nbr }
}

/// The vertices in each voxel of a hash table of vertices (`MHTcreateVertexTable_Resolution`),
/// unripped ones in increasing number.
#[derive(Debug)]
pub enum Cells {
    /// Counted over the voxels of the surface's bounding box.
    Counted {
        res: f32,
        lo: [i32; 3],
        dims: [i32; 3],
        off: Vec<u32>,
        items: Vec<u32>,
    },
    /// The hash table itself (coordinates out of the ordinary).
    Table(Box<Mht>),
}

/// A bucket per vertex (`None`: none there).
pub(crate) type Buckets = Vec<Option<Vec<u32>>>;

/// `WORLD_TO_VOXEL(x)`: `(int)(x / res + 1000)` in `float`, inside the table.
#[inline]
fn voxel(x: f32, res: f32) -> Option<i32> {
    let v = x / res + 1000.0;
    (v >= 0.0 && v < 2000.0).then_some(v as i32)
}

impl Cells {
    /// The table of the positions `pos` (the set `which` of `mris`) at the resolution `res`.
    pub fn new(
        g: &mut Globals,
        io: &mut Io,
        mris: &Mris,
        pos: &[P],
        rip: &[bool],
        which: i32,
        res: f32,
    ) -> Result<Cells, Fatal> {
        match Cells::counted(pos, rip, res, g.threads) {
            Some(c) => Ok(c),
            None => Ok(Cells::Table(Box::new(
                Mht::create_vertex_table_resolution(g, io.err, mris, which, res)?,
            ))),
        }
    }

    fn counted(pos: &[P], rip: &[bool], res: f32, threads: usize) -> Option<Cells> {
        let ordinary = res.is_finite() && res > 1e-3;
        if !ordinary {
            return None;
        }
        let ps = par::parts(threads, pos.len());
        let mut vox = vec![[i32::MIN; 3]; pos.len()];
        let ends = par::run_parts(&ps, par::cut(&mut vox, &ps), |a, _, vs| {
            let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
            for (i, v) in vs.iter_mut().enumerate() {
                if rip[a + i] {
                    continue;
                }
                for k in 0..3 {
                    let x = voxel(pos[a + i][k], res)?;
                    v[k] = x;
                    lo[k] = lo[k].min(x);
                    hi[k] = hi[k].max(x);
                }
            }
            Some((lo, hi))
        });
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for e in ends {
            let (a, b) = e?;
            for k in 0..3 {
                lo[k] = lo[k].min(a[k]);
                hi[k] = hi[k].max(b[k]);
            }
        }
        if lo[0] == i32::MAX {
            (lo, hi) = ([0; 3], [0; 3]);
        }
        let dims: [i32; 3] = std::array::from_fn(|k| hi[k] - lo[k] + 1);
        let cells = dims.iter().map(|&d| d as usize).product::<usize>();
        if cells > 1 << 27 {
            return None;
        }
        let at = |v: &[i32; 3]| {
            (((v[0] - lo[0]) * dims[1] + (v[1] - lo[1])) as usize) * dims[2] as usize
                + (v[2] - lo[2]) as usize
        };
        let mut off = vec![0u32; cells + 1];
        for v in vox.iter().filter(|v| v[0] != i32::MIN) {
            off[at(v) + 1] += 1;
        }
        let mut sum = 0;
        for o in &mut off {
            sum += *o;
            *o = sum;
        }
        let mut next = off.clone();
        let mut items = vec![0u32; sum as usize];
        for (i, v) in vox.iter().enumerate().filter(|(_, v)| v[0] != i32::MIN) {
            let c = at(v);
            items[next[c] as usize] = i as u32;
            next[c] += 1;
        }
        Some(Cells::Counted {
            res,
            lo,
            dims,
            off,
            items,
        })
    }

    /// The buckets of the points `pos` where the hash table must be asked with the program's state
    /// (`None`: they are read straight, [`Cells::bucket`]).
    pub(crate) fn asked(
        &self,
        g: &mut Globals,
        io: &mut Io,
        pos: &[P],
        rip: &[bool],
    ) -> Result<Option<Buckets>, Fatal> {
        let Cells::Table(t) = self else {
            return Ok(None);
        };
        let mut all = Vec::with_capacity(pos.len());
        for (p, &r) in pos.iter().zip(rip) {
            if r {
                all.push(None);
                continue;
            }
            let b = t.acq_bucket(g, io.err, p[0], p[1], p[2])?;
            all.push(b.map(|(_, l)| l.iter().map(|&v| v as u32).collect()));
        }
        Ok(Some(all))
    }

    /// The bucket of the voxel `p` is in; `None` when no vertex is there.
    #[inline]
    pub(crate) fn bucket(&self, p: P) -> Option<&[u32]> {
        let Cells::Counted {
            res,
            lo,
            dims,
            off,
            items,
        } = self
        else {
            return None;
        };
        let mut c = 0usize;
        for k in 0..3 {
            let v = voxel(p[k], *res)? - lo[k];
            if v < 0 || v >= dims[k] {
                return None;
            }
            c = c * dims[k] as usize + v as usize;
        }
        let l = &items[off[c] as usize..off[c + 1] as usize];
        (!l.is_empty()).then_some(l)
    }
}

/// `mrisComputeRepulsiveTerm`'s push on vertex `vno` from the vertices of its bucket that are not
/// its neighbours: along the line from each, `4 K / (distance + E)^7`, their mean times
/// `l_repulse`; and, for the diagnostic vertex, the nearest of them within its line.
#[inline]
pub(crate) fn repulsion(
    c: &Cols,
    nbrs: &[i32],
    vno: usize,
    bucket: &[u32],
    l_repulse: f64,
    mut near: Option<&mut (u32, f32, f32)>,
) -> P {
    let x = c.pos[vno];
    let mut s = [0f32; 3];
    let mut num = 0i32;
    for &u in bucket {
        if u as usize == vno || nbrs.contains(&(u as i32)) || c.rip[u as usize] {
            continue;
        }
        let y = c.pos[u as usize];
        let mut d = [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let dist = (f64::from(len) + REPULSE_E) as f32;
        let scale =
            4.0 * REPULSE_K / f64::from(dist * dist * dist * dist * dist * dist * dist);
        if let Some(n) = near.as_deref_mut() {
            let gap = (f64::from(dist) - REPULSE_E) as f32;
            if f64::from(dist) - REPULSE_E < f64::from(n.1) {
                *n = (u, gap, scale as f32);
            }
        }
        let norm = if fzero(f64::from(len)) { 1.0 } else { len };
        d = d.map(|v| v / norm);
        for k in 0..3 {
            s[k] = (f64::from(s[k]) + scale * f64::from(d[k])) as f32;
        }
        num += 1;
    }
    if num != 0 {
        let scale = l_repulse / f64::from(num);
        s = s.map(|v| (f64::from(v) * scale) as f32);
    }
    s
}

/// `mrisComputeRepulsiveEnergy`'s sum of a vertex: `K / (distance + E)^6` over the same vertices.
#[inline]
pub(crate) fn repulsion_energy(c: &Cols, nbrs: &[i32], vno: usize, bucket: &[u32]) -> f64 {
    let x = c.pos[vno];
    let mut e = 0.0f64;
    for &u in bucket {
        if u as usize == vno || nbrs.contains(&(u as i32)) || c.rip[u as usize] {
            continue;
        }
        let y = c.pos[u as usize];
        let d = [y[0] - x[0], y[1] - x[1], y[2] - x[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let dist = (f64::from(len) + REPULSE_E) as f32;
        let d3 = dist * dist * dist;
        e += REPULSE_K / f64::from(d3 * d3);
    }
    e
}

/// The surface the repulsion from another surface starts from: the original positions, their
/// normals (`mrisComputeOrigNormal`) and their table at 1 mm. They do not change while a surface
/// is positioned.
#[derive(Debug)]
pub struct Repeller {
    pos: Vec<P>,
    nrm: Vec<P>,
    cells: Cells,
}

impl Repeller {
    /// The original surface of `mris`.
    pub fn new(g: &mut Globals, io: &mut Io, mris: &Mris) -> Result<Repeller, Fatal> {
        let n = usize::try_from(mris.nvertices).unwrap_or(0);
        let mut pos = vec![[0f32; 3]; n];
        let mut nrm = vec![[0f32; 3]; n];
        let mut rip = vec![false; n];
        let ps = par::parts(g.threads, n);
        let items: Vec<_> = par::cut(&mut pos, &ps)
            .into_iter()
            .zip(par::cut(&mut nrm, &ps))
            .zip(par::cut(&mut rip, &ps))
            .collect();
        par::run_parts(&ps, items, |lo, hi, ((p, m), r)| {
            for vno in lo..hi {
                let v = mris.vertex(vno);
                p[vno - lo] = [v.origx, v.origy, v.origz];
                m[vno - lo] = compute_set_normal(mris, vno, Set::Original).1;
                r[vno - lo] = v.ripflag != 0;
            }
        });
        let cells = Cells::new(g, io, mris, &pos, &rip, ORIGINAL_VERTICES, 1.0)?;
        Ok(Repeller { pos, nrm, cells })
    }

    pub(crate) fn cells(&self) -> &Cells {
        &self.cells
    }

    /// `mrisComputeSurfaceRepulsionTerm`'s push on an unripped, uncropped vertex: along its normal,
    /// `l_repulse (1 - d)^4` for each vertex of its bucket, `d` the vertex's height above that one's
    /// tangent plane (at most 1; cut to `-max_neg_ratio`); and the strongest of them.
    #[inline]
    pub(crate) fn push(
        &self,
        libm: &Libm,
        c: &Cols,
        vno: usize,
        bucket: &[u32],
        l_repulse: f64,
        max_ratio: f64,
    ) -> (P, (u32, f32, f32)) {
        let (x, n) = (c.pos[vno], c.nrm[vno]);
        let mut s = [0f32; 3];
        let mut top = (0u32, 0f32, 0f32);
        for &u in bucket {
            let u = u as usize;
            if c.rip[u] {
                continue;
            }
            let (o, m) = (self.pos[u], self.nrm[u]);
            let d = [x[0] - o[0], x[1] - o[1], x[2] - o[2]];
            let mut dot = d[0] * m[0] + d[1] * m[1] + d[2] * m[2];
            if dot > 1.0 {
                continue;
            }
            if f64::from(dot) > max_ratio {
                dot = max_ratio as f32;
            } else if f64::from(dot) < -max_ratio {
                dot = -max_ratio as f32;
            }
            let scale = l_repulse * libm.pow(1.0 - f64::from(dot), 4.0);
            if scale > f64::from(top.1) {
                top = (u as u32, scale as f32, dot);
            }
            for k in 0..3 {
                s[k] = (f64::from(s[k]) + scale * f64::from(n[k])) as f32;
            }
        }
        (s, top)
    }
}

/// A volume read at the surface's points through the program's map
/// (`MRISsurfaceRASToVoxelCached` and `MRIsampleVolume`).
pub struct Reader<'a> {
    pub mri: &'a Mri,
    sampler: Option<VolumeSampler<'a>>,
    rows: Option<[[f32; 4]; 4]>,
}

impl<'a> Reader<'a> {
    /// The map loaded for `mri` and `mris`.
    pub fn new(
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        mri: &'a Mri,
    ) -> Result<Reader<'a>, Fatal> {
        mris_load_ras2voxel_map(g, io, &mut sg.sras_map, mri, mris)?;
        Ok(Reader {
            mri,
            sampler: VolumeSampler::new(mri),
            rows: sg.sras_map.sras2vox.as_ref().and_then(rows4x4),
        })
    }

    /// The volume at a point; `None` where the general functions must read it ([`read_general`]).
    #[inline]
    pub(crate) fn at(&self, p: [f64; 3]) -> Option<f64> {
        let (rows, s) = (self.rows.as_ref()?, self.sampler.as_ref()?);
        let v = mul_rows4(rows, [p[0] as f32, p[1] as f32, p[2] as f32, 1.0]);
        s.try_sample(
            self.mri,
            f64::from(v[0]),
            f64::from(v[1]),
            f64::from(v[2]),
            0,
        )
    }
}

/// The volume at a point through the general functions.
pub(crate) fn read_general(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    mri: &Mri,
    p: [f64; 3],
) -> Result<f64, Fatal> {
    let [x, y, z] = mris_surface_ras_to_voxel_cached(g, sg, io, mris, mri, p[0], p[1], p[2])?;
    let mut v = 0.0;
    sample_volume(g, io.err, mri, x, y, z, &mut v);
    Ok(v)
}

/// The smallest of `a` and `b` as macros.h's `MIN` takes it.
fn min(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

/// The scale of one vertex's intensity gradient and its samples' distances and weights.
#[derive(Debug, Default)]
pub(crate) struct Weights {
    sigma: f64,
    k: Vec<(f64, f64)>,
}

/// What `mrisComputeIntensityTerm` finds at a vertex, for its line.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pull {
    pub(crate) d: P,
    val0: f64,
    outside: f64,
    inside: f64,
    del_v: f64,
    del_i: f64,
    sigma: f64,
}

/// `mrisComputeIntensityTerm`'s step of a vertex at `x` with the normal `n`, the target `val` and the
/// scale `val2` (0: the global `sigma`, or 0.25): along the normal, `l_intensity` times the target
/// less the volume there (at most 5) times the sign of the volume's slope along the normal, taken from
/// Gaussian-weighted samples up to twice the scale outside and inside. `read` reads the volume.
#[allow(clippy::too_many_arguments)]
#[inline]
pub(crate) fn intensity<E>(
    libm: &Libm,
    w: &mut Weights,
    x: P,
    n: P,
    val: f32,
    val2: f32,
    sigma_global: f64,
    voxel: f64,
    l_intensity: f64,
    mut read: impl FnMut([f64; 3]) -> Result<f64, E>,
) -> Result<Pull, E> {
    let wide = |p: P| p.map(f64::from);
    let val0 = read(wide(x))?;
    let mut sigma = f64::from(val2);
    if fzero(sigma) {
        sigma = sigma_global;
    }
    if fzero(sigma) {
        sigma = 0.25;
    }
    if w.k.is_empty() || w.sigma.to_bits() != sigma.to_bits() {
        w.sigma = sigma;
        w.k.clear();
        let step = min(sigma / 2.0, voxel * 0.5);
        let mut dist = step;
        while dist <= 2.0 * sigma {
            w.k.push((dist, libm.exp(-dist * dist / (2.0 * sigma * sigma))));
            dist += step;
        }
    }
    let (x64, n64) = (wide(x), wide(n));
    let (mut outside, mut inside, mut k_total) = (0.0f64, 0.0f64, 0.0f64);
    for &(d, k) in &w.k {
        k_total += k;
        outside += k * read([
            x64[0] + d * n64[0],
            x64[1] + d * n64[1],
            x64[2] + d * n64[2],
        ])?;
        inside += k * read([
            x64[0] - d * n64[0],
            x64[1] - d * n64[1],
            x64[2] - d * n64[2],
        ])?;
    }
    if k_total > 0.0 {
        inside /= k_total;
        outside /= k_total;
    }
    let mut del_v = f64::from(val) - val0;
    if del_v > 5.0 {
        del_v = 5.0;
    } else if del_v < -5.0 {
        del_v = -5.0;
    }
    let mut del_i = (outside - inside) / 2.0;
    if fzero(del_i) {
        del_i = -1.0;
    } else {
        del_i /= del_i.abs();
    }
    let del = l_intensity * del_v * del_i;
    Ok(Pull {
        d: n64.map(|v| (v * del) as f32),
        val0,
        outside,
        inside,
        del_v,
        del_i,
        sigma,
    })
}

/// The two lines `mrisComputeIntensityTerm` prints for the diagnostic vertex. `vox` takes a point
/// of the surface to the volume `mri_smooth`, whose voxels are `size` mm.
pub(crate) fn intensity_lines(
    out: &mut dyn Write,
    vno: usize,
    (x, n, target): (P, P, f32),
    p: &Pull,
    size: P,
    mut vox: impl FnMut([f64; 3]) -> Result<[f64; 3], Fatal>,
) -> Result<(), Fatal> {
    // (`x + mri_smooth->xsize * nx` in `float`)
    let along = |s: f32| -> [f64; 3] {
        std::array::from_fn(|k| f64::from(x[k] + s * (size[k] * n[k])))
    };
    let o = vox(along(1.0))?;
    let i = vox(along(-1.0))?;
    let h = vox(x.map(f64::from))?;
    let f1 = |v: f64| fmt_f(v, 2, 1);
    let at = |v: [f64; 3]| format!("({},{},{})", f1(v[0]), f1(v[1]), f1(v[2]));
    let _ = writeln!(
        out,
        "I{}={}, Io{}={}, Ii{}={}",
        at(h),
        f1(p.val0),
        at(o),
        f1(p.outside),
        at(i),
        f1(p.inside)
    );
    let _ = writeln!(
        out,
        "v {vno} intensity term:      {}, delV={}, delI={}, sigma={}, target={}",
        triple(p.d),
        f1(p.del_v),
        fmt_f(p.del_i, 2, 0),
        f1(p.sigma),
        f1(f64::from(target))
    );
    Ok(())
}

/// `(%2.3f, %2.3f, %2.3f)`.
pub(crate) fn triple(d: P) -> String {
    let f = |v: f32| fmt_f(f64::from(v), 2, 3);
    format!("({}, {}, {})", f(d[0]), f(d[1]), f(d[2]))
}

/// `mrisComputeTargetLocationTerm`'s step of a vertex at `x` towards its target `t`: the whole way,
/// or `longest` mm of it, times `l_location`, added to the gradient `d`; and the step before the
/// weight with the way's length.
#[inline]
pub(crate) fn location(
    d: &mut P,
    x: P,
    t: P,
    l_location: f64,
    longest: f64,
) -> ([f64; 3], f64) {
    let mut s: [f64; 3] = std::array::from_fn(|k| f64::from(t[k] - x[k]));
    let norm = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
    if norm > longest {
        s = s.map(|v| v / norm * longest);
    }
    for k in 0..3 {
        d[k] = (f64::from(d[k]) + l_location * s[k]) as f32;
    }
    (s, norm)
}

/// `TargetLocationError`'s part of a vertex: its squared distance from its target (`double`, the
/// differences in `float`).
#[inline]
pub(crate) fn location_error(x: P, t: P) -> f64 {
    let d: [f64; 3] = std::array::from_fn(|k| f64::from(x[k] - t[k]));
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// The mean offset of a vertex to its unripped neighbours (`float`, neighbour by neighbour), as
/// the spring terms take it: the sum and the count.
#[inline]
pub(crate) fn offsets(c: &Cols, ring: &[i32], vno: usize) -> (P, i32) {
    let x = c.pos[vno];
    let mut s = [0f32; 3];
    let mut n = 0;
    for &u in ring {
        let u = u as usize;
        if !c.rip[u] {
            let y = c.pos[u];
            for k in 0..3 {
                s[k] += y[k] - x[k];
            }
            n += 1;
        }
    }
    (s, n)
}

/// `mrisAverageSignedGradients`' passes over the gradients `d` (the diagnostic vertex's line is
/// the caller's): each unripped vertex's gradient becomes the mean of its own and those of its
/// unripped neighbours that do not point away from it (sums in `double`).
pub(crate) fn average_signed(d: &mut Vec<P>, c: &Cols, ring: &Ring, passes: i32, threads: usize) {
    let mut other = d.clone();
    let ps = par::parts(threads, d.len());
    for _ in 0..passes.max(0) {
        let from = &*d;
        par::run_parts(&ps, par::cut(&mut other, &ps), |lo, _, to| {
            for (i, t) in to.iter_mut().enumerate() {
                let vno = lo + i;
                let own = from[vno];
                if c.rip[vno] {
                    *t = own;
                    continue;
                }
                let mut s = own.map(f64::from);
                let mut num = 0i32;
                for &u in ring.list(vno) {
                    let u = u as usize;
                    if c.rip[u] {
                        continue;
                    }
                    let e = from[u];
                    if e[0] * own[0] + e[1] * own[1] + e[2] * own[2] < 0.0 {
                        continue;
                    }
                    num += 1;
                    for k in 0..3 {
                        s[k] += f64::from(e[k]);
                    }
                }
                num += 1;
                let m = f64::from(num as f32);
                *t = s.map(|v| (v / m) as f32);
            }
        });
        std::mem::swap(d, &mut other);
    }
}

/// `MRIScomputeTotalVertexSpacingStats`' mean: over the unripped vertices, the distances to their
/// neighbours in use, summed in order.
pub(crate) fn mean_spacing(c: &Cols, all: &Ring, threads: usize) -> f64 {
    let n = c.pos.len();
    let (mut total, mut count) = (0.0f64, 0u64);
    let block = |b: usize| -> Vec<f32> {
        let mut out = Vec::with_capacity(BLOCK * 20);
        for vno in b * BLOCK..n.min((b + 1) * BLOCK) {
            if c.rip[vno] {
                continue;
            }
            let x = c.pos[vno];
            for &u in all.list(vno) {
                let y = c.pos[u as usize];
                let d = [y[0] - x[0], y[1] - x[1], y[2] - x[2]];
                out.push((d[2] * d[2] + (d[0] * d[0] + d[1] * d[1])).sqrt());
            }
        }
        out
    };
    par::map_blocks_ordered(threads, n.div_ceil(BLOCK), block, |ds| {
        count += ds.len() as u64;
        for d in ds {
            total += f64::from(d);
        }
    });
    total / count as f64
}

/// The current positions' table at `res`.
pub(crate) fn current_cells(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    c: &Cols,
    res: f32,
) -> Result<Cells, Fatal> {
    Cells::new(g, io, mris, &c.pos, &c.rip, CURRENT_VERTICES, res)
}
