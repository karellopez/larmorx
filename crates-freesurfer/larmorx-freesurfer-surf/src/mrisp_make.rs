// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Maps on the sphere made from a surface, blurred and sampled at several rotations at once, from
//! FreeSurfer 8.2.0's `utils/mrisp.cpp` (queue items 3.5-13 and 3.5-14; relay 78 of track C, for
//! `mris_register`): `MRISPalloc` (lines 1954-1973), `MRISPclone` (1403-1413),
//! `MRIStoParameterization` (93-299), `MRISPblur` (`MRISPblur_new`, 1570-1812),
//! `MRISPsetFrameVal` (2814-2823), `MRISPfunctionVal_radiusR` (1256-1358) with
//! `MRISPfunctionValTraceable`'s projection (1361-1390). The map itself ([`MrisP`]), its reader and
//! `MRISfromParameterization` are [`crate::mrisp`]'s.
//!
//! The arithmetic is the official build's (`-O3`, SSE2: every `float` step rounded to `float`; the
//! object code's `atan2f`, `sqrtf`, `sin` and `exp`). A surface's own positions are finite here
//! (FS-1616's check), so the plain operations make no NaN.
//!
//! Threads: FreeSurfer blurs on its OpenMP threads and makes a map on one; here both use the run's
//! threads, each value computed whole by one thread and the sums over vertices made on one thread
//! in vertex order, so a map is the same at any thread count.

use std::fmt;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1582, FS_1586, FS_1614, FS_1616};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADFILE, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::utils::fast_approx_atan2f_value;
use larmorx_freesurfer_io::image::{Image, PFFLOAT, image_alloc};

use crate::coords::{Io, compute_surface_dimensions, move_origin};
use crate::metric::average_radius;
use crate::mris::Mris;
use crate::mrisp::MrisP;
use crate::par;

const PI: f64 = std::f64::consts::PI;
/// `DEFAULT_UDIM`: the columns of a map of scale 1.
const DEFAULT_UDIM: f32 = 256.0;
/// `BIG`: the inverse squared width that stands for a width of 0.
const BIG: f64 = 100_000.0;
/// `MAX_LEN`: a row's kernel is at most this many times the kernel's length.
const MAX_LEN: i32 = 4;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

/// A map kept in a structure whose `Debug` must not print its pixels.
pub struct Map(pub MrisP);

impl fmt::Debug for Map {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Map({} x {}, {} frames)",
            self.0.ip.cols, self.0.ip.rows, self.0.ip.num_frame
        )
    }
}

/// `nint`'s value in `double` (a coordinate on the map: far inside `int`'s range).
fn nint(f: f32) -> i32 {
    let f = f64::from(f);
    (if f < 0.0 { f - 0.5 } else { f + 0.5 }) as i32
}

/// The map's columns and rows (`U_DIM`, `V_DIM`).
fn dims(ip: &Image) -> (i32, i32) {
    (ip.cols, ip.rows)
}

/// `MRISPalloc(scale, nfuncs)`: a map of zeros, `nint(scale * 256)` columns (a scale of 0 taken as
/// 1), twice as many rows, `nfuncs` frames of `float`.
pub fn mrisp_alloc(g: &mut Globals, io: &mut Io, scale: f32, nfuncs: i32) -> Result<MrisP, Fatal> {
    let scale = if fzero(f64::from(scale)) { 1.0 } else { scale };
    let u = nint(scale * DEFAULT_UDIM);
    let v = 2 * u;
    if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        let _ = writeln!(io.err, "allocating {u} by {v} parameterization");
    }
    let ip = image_alloc(g, io.err, v, u, PFFLOAT, nfuncs, 0)?;
    Ok(MrisP { ip, scale })
}

/// `MRISPclone(mrisp)`: a copy of every frame.
pub fn mrisp_clone(src: &MrisP) -> MrisP {
    MrisP {
        ip: src.ip.clone(),
        scale: src.scale,
    }
}

/// The bytes of frame `fno` in the image's buffer; `None` when the image does not hold it whole.
fn frame_range(ip: &Image, fno: i32) -> Option<std::ops::Range<usize>> {
    let n = usize::try_from(i64::from(ip.orows) * i64::from(ip.ocols) * 4).ok()?;
    let lo = usize::try_from(fno).ok()?.checked_mul(n)?;
    let hi = lo.checked_add(n)?;
    (ip.pixel_format == PFFLOAT && hi <= ip.image.as_ref()?.len()).then_some(lo..hi)
}

/// Frame `fno` of `mrisp` for `what`: FS-1614's error when the map does not have it (FreeSurfer
/// reads or writes outside the image's memory), in both modes.
pub(crate) fn need_frame(
    g: &mut Globals,
    io: &mut Io,
    what: &str,
    ip: &Image,
    fno: i32,
) -> Result<std::ops::Range<usize>, Fatal> {
    if let Some(r) = frame_range(ip, fno) {
        return Ok(r);
    }
    g.notices.add(
        &FS_1614,
        format!(
            "{what}: frame {fno} of a map of {} frames (FreeSurfer uses memory outside the image)",
            ip.num_frame
        ),
    );
    let _ = io.out.flush();
    let _ = writeln!(
        io.err,
        "{what}: the map has no frame {fno} (it has {} frames)",
        ip.num_frame
    );
    Err(Fatal::Exit(1))
}

/// FS-1616: a position whose angles are not numbers: FreeSurfer reads far outside the map (a
/// crash, status 139, with `reproduce`); an error naming it by default.
pub fn no_angle(g: &mut Globals, io: &mut Io, what: &str, vno: usize) -> Fatal {
    g.notices.add(
        &FS_1616,
        format!("{what}: vertex {vno} has no angle on the sphere: FreeSurfer reads far outside the map and crashes (status 139)"),
    );
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    let _ = io.out.flush();
    let _ = writeln!(
        io.err,
        "{what}: vertex {vno} has no angle on the sphere (its position or the radius is not usable)"
    );
    Fatal::Exit(1)
}

#[inline(always)]
pub(crate) fn px(frame: &[u8], o: usize) -> f32 {
    let b = &frame[4 * o..4 * o + 4];
    f32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// `MRISPsetFrameVal(mrisp, frame, val)`: every pixel of a frame set.
pub fn set_frame_val(
    g: &mut Globals,
    io: &mut Io,
    mrisp: &mut MrisP,
    frame: i32,
    val: f32,
) -> Result<(), Fatal> {
    let r = need_frame(g, io, "MRISPsetFrameVal", &mrisp.ip, frame)?;
    let bytes = val.to_le_bytes();
    let (pixels, _) = mrisp.ip.image.as_mut().expect("frame_range")[r].as_chunks_mut::<4>();
    pixels.fill(bytes);
    Ok(())
}

/// The positions of a surface about another centre than the origin, to be put back.
struct Moved {
    xyz: Vec<[f32; 3]>,
    dims: [f32; 9],
}

/// The distance of the bounding box's centre from the origin when it is more than 0.1 (the
/// bounding box computed).
pub(crate) fn off_centre(mris: &mut Mris) -> Option<f32> {
    compute_surface_dimensions(mris);
    let (x, y, z) = (mris.xctr, mris.yctr, mris.zctr);
    let distance = (z * z + (x * x + y * y)).sqrt();
    (f64::from(distance) > 0.1).then_some(distance)
}

/// `makeCenteredSphere` (lines 61-73), as [`crate::mrisp`] does it for the way back: a surface
/// whose bounding box's centre lies more than 0.1 from the origin is moved there, with a warning.
fn centre(io: &mut Io, mris: &mut Mris) -> Option<Moved> {
    let distance = off_centre(mris)?;
    let _ = io.out.flush();
    log::warning(
        io.err,
        &format!(
            "Sphere is not centered (distance = {}). Moving center to origin - this might be unstable.",
            cfmt::g(f64::from(distance), 6)
        ),
    );
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let xyz = (0..n)
        .map(|vno| {
            let v = mris.vertex(vno);
            [v.x, v.y, v.z]
        })
        .collect();
    let m = &*mris;
    let dims = [
        m.xlo, m.ylo, m.zlo, m.xhi, m.yhi, m.zhi, m.xctr, m.yctr, m.zctr,
    ];
    move_origin(mris, 0.0, 0.0, 0.0);
    Some(Moved { xyz, dims })
}

/// `resetCenteredSphere`: the surface where it was.
fn put_back(mris: &mut Mris, moved: Option<Moved>) {
    let Some(m) = moved else { return };
    for (vno, p) in m.xyz.into_iter().enumerate() {
        let v = mris.vertex_mut(vno);
        [v.x, v.y, v.z] = p;
    }
    [
        mris.xlo, mris.ylo, mris.zlo, mris.xhi, mris.yhi, mris.zhi, mris.xctr, mris.yctr, mris.zctr,
    ] = m.dims;
}

/// A vertex's angles and the pixel nearest to them; the angles are not numbers for a position
/// that is not finite or a radius of 0.
struct Nearest {
    phi: f32,
    theta: f32,
    u: i32,
    v: i32,
}

/// The pixel nearest to `(x, y, z)` on a map of `ud` columns and `vd` rows, for a sphere of radius
/// `c`: `theta = atan2f(y / c, x / c)` (2 pi added below 0), `phi = atan2f(sqrtf(c c - z z), z)`;
/// `cols phi / pi` and `rows theta / 2 pi` (divided in `double`, stored as `float`) rounded by
/// `nint`; a column past the last folded back, a row past the last wrapped.
fn nearest(libm: &Libm, (ud, vd): (i32, i32), c: f32, [x, y, z]: [f32; 3]) -> Nearest {
    let mut theta = libm.atan2f(y / c, x / c);
    if theta < 0.0 {
        theta = (2.0 * PI + f64::from(theta)) as f32;
    }
    let mut d = c * c - z * z;
    if d < 0.0 {
        d = 0.0;
    }
    let phi = libm.atan2f(d.sqrt(), z);
    let uf = (f64::from(ud as f32 * phi) / PI) as f32;
    let vf = (f64::from(vd as f32 * theta) / (2.0 * PI)) as f32;
    let (mut u, mut v) = (nint(uf), nint(vf));
    if u < 0 {
        u = -u;
    }
    if u >= ud {
        u = ud - (u - ud + 1);
    }
    if v < 0 {
        v += vd;
    }
    if v >= vd {
        v -= vd;
    }
    Nearest { phi, theta, u, v }
}

/// `MRIStoParameterization(mris, mrisp, 1, fno)` into the map given: frame `fno` cleared, then
/// each pixel the mean of the curvatures of the vertices nearest to it (each vertex's curvature
/// over their count added in vertex order, `float`), the surface about the origin (moved there and
/// back with a warning when its centre is not); each vertex's `theta` and `phi` kept unless the
/// surface was moved. The pixels no vertex falls on are then filled in passes: each takes the mean
/// of its filled neighbours among the eight around it (the columns folded at the poles without the
/// half turn, the rows wrapped), all from the pass before, until none is left; past 1,000 passes
/// the program ends (`MRISPtoParameterization: could not fill parameterization`).
pub fn to_parameterization(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    mrisp: &mut MrisP,
    fno: i32,
) -> Result<(), Fatal> {
    let what = "MRIStoParameterization";
    let moved = centre(io, mris);
    let verbose = g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g);
    if verbose {
        let _ = write!(io.err, "computing parameterization...");
    }
    let range = need_frame(g, io, what, &mrisp.ip, fno)?;
    let c = average_radius(mris) as f32;
    let (ud, vd) = dims(&mrisp.ip);
    let (uw, vw) = (ud as usize, vd as usize);
    let libm = Libm::quiet(g.mode());
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let keep = moved.is_none();
    // the frame as [v][u], the count of each pixel's vertices, each vertex's pixel
    let mut map = vec![0.0f32; uw * vw];
    let mut count = vec![0.0f32; uw * vw];
    let mut at: Vec<u32> = vec![0; n];
    let mut bad: Option<usize> = None;
    par::map_store(
        g.threads.max(1),
        n,
        mris,
        |m: &Mris, vno| {
            let v = m.vertex(vno);
            nearest(&libm, (ud, vd), c, [v.x, v.y, v.z])
        },
        |m, vno, p| {
            if !p.phi.is_finite() || !p.theta.is_finite() {
                bad = bad.or(Some(vno));
                return;
            }
            if keep {
                let v = m.vertex_mut(vno);
                (v.phi, v.theta) = (p.phi, p.theta);
            }
            let o = p.v as usize * uw + p.u as usize;
            count[o] += 1.0;
            at[vno] = o as u32;
        },
    );
    if let Some(vno) = bad {
        return Err(no_angle(g, io, what, vno));
    }
    if g.gdiag_no >= 0 && (g.gdiag_no as usize) < n && fno == 0 {
        // (the vertex -v names)
        let vno = g.gdiag_no as usize;
        let v = mris.vertex(vno);
        let p = nearest(&libm, (ud, vd), c, [v.x, v.y, v.z]);
        let f1 = |x: f32| larmorx_freesurfer_core::cstd::fmt_f(f64::from(x), 2, 1);
        let _ = writeln!(
            io.out,
            "v {vno} --> [{}, {}] ({}, {})",
            p.u,
            p.v,
            f1(p.theta),
            f1(p.phi)
        );
    }
    for (vno, &o) in at.iter().enumerate() {
        let o = o as usize;
        map[o] += mris.vertex(vno).curv / count[o];
    }
    let (nfilled, npasses) = fill(&mut map, &count, (ud, vd)).or_else(|()| {
        log::error_exit(
            g,
            io.err,
            ERROR_BADFILE,
            "MRISPtoParameterization: could not fill parameterization",
        )?;
        Ok::<_, Fatal>((0, 0))
    })?;
    if verbose {
        let _ = writeln!(
            io.err,
            "filling {nfilled} elements took {npasses} passes\ndone."
        );
    }
    let frame = &mut mrisp.ip.image.as_mut().expect("need_frame")[range];
    for (b, p) in frame.as_chunks_mut::<4>().0.iter_mut().zip(&map) {
        *b = p.to_le_bytes();
    }
    put_back(mris, moved);
    Ok(())
}

/// The pixels without a vertex filled in passes ([`to_parameterization`]): how many, and the
/// passes taken; `Err` where FreeSurfer gives up (more than 1,001 passes, or a map without one
/// filled pixel). FreeSurfer looks at every pixel in every pass; a pixel can only be filled in the
/// pass after one of its neighbours was, so only those are looked at here.
fn fill(map: &mut [f32], count: &[f32], (ud, vd): (i32, i32)) -> Result<(usize, i32), ()> {
    let uw = ud as usize;
    let at = |u: i32, v: i32| v as usize * uw + u as usize;
    // the pixel (u + uk, v + vk) with the columns folded at the poles and the rows wrapped
    let near = |(u, v): (i32, i32), uk: i32, vk: i32| {
        let mut u1 = u + uk;
        if u1 < 0 {
            u1 = -u1;
        } else if u1 >= ud {
            u1 = ud - (u1 - ud + 1);
        }
        let mut v1 = v + vk;
        if v1 < 0 {
            v1 += vd;
        } else if v1 >= vd {
            v1 -= vd;
        }
        (u1, v1)
    };
    const RING: [(i32, i32); 9] = [
        (-1, -1),
        (-1, 0),
        (-1, 1),
        (0, -1),
        (0, 0),
        (0, 1),
        (1, -1),
        (1, 0),
        (1, 1),
    ];
    let mut filled: Vec<bool> = count.iter().map(|&c| c > 0.0).collect();
    let mut left = filled.iter().filter(|&&f| !f).count();
    // the pixels to look at in a pass, each once
    let mut listed = vec![false; filled.len()];
    let mut open: Vec<(i32, i32)> = Vec::new();
    let list = |p: (i32, i32), filled: &[bool], listed: &mut [bool], open: &mut Vec<_>| {
        for (uk, vk) in RING {
            let q = near(p, uk, vk);
            let o = at(q.0, q.1);
            if !filled[o] && !listed[o] {
                listed[o] = true;
                open.push(q);
            }
        }
    };
    for v in 0..vd {
        for u in 0..ud {
            if filled[at(u, v)] {
                list((u, v), &filled, &mut listed, &mut open);
            }
        }
    }
    let nfilled = left;
    let mut npasses = 0i32;
    loop {
        let new: Vec<((i32, i32), f32)> = open
            .drain(..)
            .map(|p| {
                let (mut total, mut n) = (0.0f32, 0i32);
                for (uk, vk) in RING {
                    let q = near(p, uk, vk);
                    let o = at(q.0, q.1);
                    if filled[o] {
                        total += map[o];
                        n += 1;
                    }
                }
                (p, total / n as f32)
            })
            .collect();
        for &((u, v), t) in &new {
            map[at(u, v)] = t;
            filled[at(u, v)] = true;
        }
        left -= new.len();
        if npasses > 1000 || (new.is_empty() && left > 0) {
            return Err(());
        }
        npasses += 1;
        if left == 0 {
            return Ok((nfilled, npasses));
        }
        for &(p, _) in &new {
            list(p, &filled, &mut listed, &mut open);
        }
    }
}

/// `MRISPblur`'s tables (its function's `static`s): each column's half length of the kernel, and
/// the weights `exp(-(uk^2 + sin^2(phi) vk^2) / sigma^2)` by column, `|uk|` and `|vk|`.
#[derive(Debug, Default)]
pub struct BlurTables {
    /// `(U_DIM, PHI_DIM, cart_klen)`, FreeSurfer's key.
    key: Option<(i32, i32, i32)>,
    /// What the weights were made with besides.
    width: (f64, bool),
    khalf: Vec<i32>,
    khi: usize,
    weights: Vec<f64>,
}

impl BlurTables {
    fn make(&mut self, libm: &Libm, (ud, vd): (i32, i32), klen: i32, width: (f64, bool)) {
        let (inv, no_sphere) = width;
        let sin_sq = |u: i32| {
            if no_sphere {
                1.0
            } else {
                let s = libm.sin(f64::from(u) * PI / f64::from(ud));
                s * s
            }
        };
        self.khalf = (0..ud)
            .map(|u| {
                let s = sin_sq(u);
                let mut k = if no_sphere {
                    klen
                } else if !fzero(s) {
                    let k = klen.wrapping_mul(klen);
                    ((f64::from(k) + f64::from(k) / s).sqrt() as i32).min(MAX_LEN * klen)
                } else {
                    MAX_LEN * klen
                };
                k = if k >= ud { ud - 1 } else { k };
                (if k >= vd { vd - 1 } else { k }) / 2
            })
            .collect();
        let khi = self.khalf.first().copied().unwrap_or(0) as usize + 1;
        self.khi = khi;
        self.weights = Vec::with_capacity(ud as usize * khi * khi);
        for u in 0..ud {
            let s = sin_sq(u);
            for uk in 0..khi {
                for vk in 0..khi {
                    let (du, dv) = ((uk * uk) as f64, (vk * vk) as f64);
                    self.weights.push(libm.exp(-((du + s * dv) * inv)));
                }
            }
        }
    }
}

/// `MRISPblur(mrisp_src, mrisp_dst, sigma, fno)`: frame `fno` of `src` (every frame below 0)
/// blurred into `dst` (a copy of `src` when there is none), which is returned: each pixel the mean
/// of the pixels around it, up to a half length of the column's kernel in both directions, weighted
/// by `exp(-(uk^2 + sin^2(phi) vk^2) / sigma^2)`, summed in `double` (the columns' offsets
/// outside, the rows' inside). The kernel's length is `nint(6 sigma) + 1` made odd; towards the
/// poles it grows to four times that; a column past a pole is folded back with its rows moved by
/// half a turn. With `NO_SPHERE` in the environment (`disabling spherical geometry`) every column
/// uses the plain length and weights.
///
/// FS-1582: FreeSurfer keeps the weights until the map's size or the kernel's length changes, not
/// the width, so a width whose length is the one before blurs with the other's weights; the
/// default makes the weights anew, `reproduce` keeps them. `FREESUREFER_MRISPblur_old` (so
/// spelled) in the environment asks for FreeSurfer's earlier blur, which makes them every time.
pub fn blur(
    g: &mut Globals,
    io: &mut Io,
    tables: &mut BlurTables,
    src: &MrisP,
    dst: Option<MrisP>,
    sigma: f32,
    fno: i32,
) -> Result<MrisP, Fatal> {
    let what = "MRISPblur";
    let no_sphere = io.env.get("NO_SPHERE").is_some();
    if no_sphere {
        let _ = writeln!(io.err, "disabling spherical geometry");
    }
    let mut dst = dst.unwrap_or_else(|| mrisp_clone(src));
    let mut klen = nint(6.0 * sigma) + 1;
    if klen % 2 == 0 {
        klen += 1;
    }
    if g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g) {
        let _ = writeln!(
            io.err,
            "blurring surface, sigma = {}, cartesian klen = {klen}",
            larmorx_freesurfer_core::cstd::fmt_f(f64::from(sigma), 2, 3)
        );
    }
    let inv = if fzero(f64::from(sigma)) {
        BIG
    } else {
        f64::from(1.0 / (sigma * sigma))
    };
    let (ud, vd) = dims(&src.ip);
    let (key, width) = ((ud, ud, klen), (inv, no_sphere));
    if io.env.get("FREESUREFER_MRISPblur_old").is_some() {
        // FreeSurfer's earlier blur (`MRISPblur_old`): the same sums, the weights never kept
        tables.key = None;
    }
    let mut make = tables.key != Some(key);
    if !make && tables.width != width {
        g.notices.add(
            &FS_1582,
            format!(
                "{what}: the width {} blurred with the weights of the width before (the same kernel length, {klen})",
                cfmt::g(f64::from(sigma), 6)
            ),
        );
        make = !g.notices.reproduce();
    }
    if make {
        tables.make(&Libm::quiet(g.mode()), (ud, vd), klen, width);
        (tables.key, tables.width) = (Some(key), width);
    }
    let frames = if fno < 0 {
        0..src.ip.num_frame
    } else {
        fno..fno + 1
    };
    for f in frames {
        let from = need_frame(g, io, what, &src.ip, f)?;
        let to = need_frame(g, io, what, &dst.ip, f)?;
        let new = blur_frame(
            tables,
            (ud as usize, vd as usize),
            &src.ip.image.as_ref().expect("need_frame")[from],
            g.threads.max(1),
        );
        let out = &mut dst.ip.image.as_mut().expect("need_frame")[to];
        for (u, column) in new {
            for (v, p) in column.iter().enumerate() {
                let o = 4 * (v * ud as usize + u);
                out[o..o + 4].copy_from_slice(&p.to_le_bytes());
            }
        }
    }
    Ok(dst)
}

/// Columns of a map with their numbers.
type Columns = Vec<(usize, Vec<f32>)>;

/// One frame blurred: each column's new pixels. The sum of one pixel takes its neighbours in
/// FreeSurfer's order; the pixels of a column are summed side by side, so the processor's vectors
/// do several at once.
fn blur_frame(t: &BlurTables, (uw, vw): (usize, usize), frame: &[u8], threads: usize) -> Columns {
    // the frame by column, in double
    let mut columns = vec![0.0f64; uw * vw];
    for v in 0..vw {
        for u in 0..uw {
            columns[u * vw + v] = f64::from(px(frame, v * uw + u));
        }
    }
    let columns = &columns;
    let column = |u: usize| -> Vec<f32> {
        let khalf = t.khalf[u] as i64;
        let (ud, vd) = (uw as i64, vw as i64);
        let weights = &t.weights[u * t.khi * t.khi..(u + 1) * t.khi * t.khi];
        let mut total = vec![0.0f64; vw];
        let mut ktotal = 0.0f64;
        for uk in -khalf..=khalf {
            let mut u1 = u as i64 + uk;
            let mut voff = 0;
            if u1 < 0 {
                (u1, voff) = (-u1, vd / 2);
            } else if u1 >= ud {
                (u1, voff) = (ud - (u1 - ud + 1), vd / 2);
            }
            let c = &columns[u1 as usize * vw..(u1 as usize + 1) * vw];
            let w = &weights[uk.unsigned_abs() as usize * t.khi..];
            for vk in -khalf..=khalf {
                let k = w[vk.unsigned_abs() as usize];
                ktotal += k;
                let s = (vk + voff).rem_euclid(vd) as usize;
                let (head, tail) = total.split_at_mut(vw - s);
                for (a, &p) in head.iter_mut().zip(&c[s..]) {
                    *a += k * p;
                }
                for (a, &p) in tail.iter_mut().zip(&c[..s]) {
                    *a += k * p;
                }
            }
        }
        total.iter().map(|&a| (a / ktotal) as f32).collect()
    };
    let column = &column;
    let nt = threads.min(uw).max(1);
    let jobs: Vec<par::Job<'_, Columns>> = (0..nt)
        .map(|k| {
            Box::new(move || {
                (k..uw)
                    .step_by(nt)
                    .map(|u| (u, column(u)))
                    .collect::<Vec<_>>()
            }) as par::Job<'_, _>
        })
        .collect();
    par::run_all(nt, jobs).into_iter().flatten().collect()
}

/// A frame of a map and the one after it, to be sampled at positions
/// (`MRISPfunctionVal_radiusR`).
pub struct Sampler<'a> {
    grid: Grid,
    lo: &'a [u8],
    /// Frame `fno + 1`, when the map has it.
    hi: Option<&'a [u8]>,
}

/// The map's sizes and the arctangents a sample uses.
struct Grid {
    cols: i32,
    rows: i32,
    use_atan2f: bool,
    libm: Libm,
}

/// A frame of a map and the one after it side by side in memory of their own, for many samples of
/// both (relay 79 of track C; speed: a sample's four pixels then lie in two pieces of memory
/// instead of four). The values are [`Sampler`]'s.
pub struct PairSampler {
    grid: Grid,
    pairs: Vec<[f32; 2]>,
    sphere: Sphere,
}

/// The sphere positions are projected onto ([`onto_sphere`]) with the inverses of its radius's
/// powers.
struct Sphere {
    r: f64,
    inv2: f64,
    inv3: f64,
    inv4: f64,
    r6: f64,
}

impl Sphere {
    fn new(r: f64) -> Sphere {
        let r2 = r * r;
        Sphere {
            r,
            inv2: 1.0 / r2,
            inv3: 1.0 / (r2 * r),
            inv4: 1.0 / (r2 * r2),
            r6: r2 * r2 * r2,
        }
    }

    /// [`onto_sphere`]'s values with one division for its thirteen (speed). FreeSurfer solves
    /// `f d^2 + g d + h = 0` with `f = s / r^6`, `g = 2 s / r^4`, `h = s / r^2 - 1` (`s` the
    /// squared length), so the discriminant is `4 s / r^6` and its root `2 sqrt(s) / r^3`: these
    /// are computed directly, in `double`, with an error far below what the two roundings to
    /// `float` that follow can see (the root's, then the coordinates'). Where a value lies so near
    /// the middle between two `float`s that the error could matter, or the position is far from the
    /// sphere, [`onto_sphere`] itself is used: the result is always its.
    #[inline(always)]
    fn onto(&self, p: [f32; 3]) -> (f64, [f32; 3]) {
        let [x, y, z] = p;
        let len = f64::from((x * x + y * y + z * z).sqrt());
        if (len - self.r).abs() < f64::from(f32::EPSILON) {
            return (len, p);
        }
        // `x` rounded to `float` when an error of `e` cannot change it
        let round = |x: f64, e: f64| {
            let (a, b) = ((x - e) as f32, (x + e) as f32);
            (a, a == b)
        };
        let s = (f64::from(x * x) + f64::from(y * y)) + f64::from(z * z);
        let q = s * self.inv2;
        let root = 2.0 * s.sqrt() * self.inv3;
        let (root, sure) = round(root, root * 1e-13);
        let d = (f64::from(root) - 2.0 * s * self.inv4) * (0.5 * self.r6 / s) * self.inv2;
        let to = |c: f32| {
            let c = f64::from(c);
            round(c + d * c, c.abs() * 1e-13)
        };
        let ((x, a), (y, b), (z, c)) = (to(x), to(y), to(z));
        if q > 0.5 && q < 2.0 && sure && a && b && c {
            return (self.r, [x, y, z]);
        }
        onto_sphere(self.r, p)
    }
}

/// A sample whose angles are not numbers ([`no_angle`] tells it).
#[derive(Clone, Copy, Debug)]
pub struct NoAngle;

/// The column of a position on the map: the two columns around it, whether each was folded past a
/// pole, the fraction, and the azimuth before the rotation.
struct Column {
    u0: usize,
    u1: usize,
    off0: i32,
    off1: i32,
    du: f32,
    theta: f32,
}

impl<'a> Sampler<'a> {
    /// The sampler of frames `fno` and (`next`) `fno + 1`; FS-1614's error when the map does not
    /// have them. `use_atan2f`: `fastApproxAtan2f`'s choice
    /// ([`larmorx_freesurfer_core::utils::fast_approx_atan2f_choice`]).
    pub fn new(
        g: &mut Globals,
        io: &mut Io,
        what: &str,
        mrisp: &'a MrisP,
        fno: i32,
        next: bool,
        use_atan2f: bool,
    ) -> Result<Sampler<'a>, Fatal> {
        let lo = need_frame(g, io, what, &mrisp.ip, fno)?;
        let hi = if next {
            Some(need_frame(g, io, what, &mrisp.ip, fno + 1)?)
        } else {
            None
        };
        let image = mrisp.ip.image.as_ref().expect("need_frame");
        Ok(Sampler {
            grid: Grid {
                cols: mrisp.ip.cols,
                rows: mrisp.ip.rows,
                use_atan2f,
                libm: Libm::quiet(g.mode()),
            },
            lo: &image[lo],
            hi: hi.map(|r| &image[r]),
        })
    }

    #[inline]
    fn value(frame: &[u8], (o, w): &([usize; 4], [f32; 4])) -> f64 {
        f64::from(
            w[0] * px(frame, o[0])
                + w[1] * px(frame, o[1])
                + w[2] * px(frame, o[2])
                + w[3] * px(frame, o[3]),
        )
    }

    /// `MRISPfunctionVal_radiusR(mrisp, out, r, x, y, z, fno, true, alphas, ...)`: for each angle
    /// of `alphas` the two frames' values in the direction of the position (on the sphere of radius
    /// `r`) turned by minus the angle around z.
    #[inline]
    pub fn radius_r(
        &self,
        r: f32,
        p: [f32; 3],
        alphas: &[f32],
        out: &mut [(f64, f64)],
    ) -> Result<(), NoAngle> {
        let c = self.grid.column(r, p)?;
        let hi = self.hi.unwrap_or(self.lo);
        for (o, &alpha) in out.iter_mut().zip(alphas) {
            let cell = self.grid.cell(&c, alpha);
            *o = (Self::value(self.lo, &cell), Self::value(hi, &cell));
        }
        Ok(())
    }

    /// `MRISPfunctionValTraceable`'s projection onto the sphere of radius `desired`
    /// ([`onto_sphere`]), with the radius used.
    #[inline]
    fn projected(desired: f32, p: [f32; 3]) -> (f32, [f32; 3]) {
        let (r, p) = onto_sphere(f64::from(desired), p);
        (r as f32, p)
    }

    /// `MRISPfunctionVal(mrisp, desired_radius, x, y, z, fno)`: the frame's value in the
    /// position's direction.
    #[inline]
    pub fn function_val(&self, desired: f32, p: [f32; 3]) -> Result<f64, NoAngle> {
        let (r, p) = Self::projected(desired, p);
        let c = self.grid.column(r, p)?;
        Ok(Self::value(self.lo, &self.grid.cell(&c, 0.0)))
    }

    /// [`Self::function_val`] of the frame and of the next one at the same position.
    #[inline]
    pub fn function_vals(&self, desired: f32, p: [f32; 3]) -> Result<(f64, f64), NoAngle> {
        let (r, p) = Self::projected(desired, p);
        let mut out = [(0.0, 0.0)];
        self.radius_r(r, p, &[0.0], &mut out)?;
        Ok(out[0])
    }
}

impl Grid {
    /// The part of a sample that does not depend on the rotation around z.
    #[inline]
    fn column(&self, r: f32, [x, y, z]: [f32; 3]) -> Result<Column, NoAngle> {
        let mut d = r * r - z * z;
        if d < 0.0 {
            d = 0.0;
        }
        let phi = self.libm.atan2f(d.sqrt(), z);
        let uf = (f64::from(self.cols as f32 * phi) / PI) as f32;
        let (theta, note) = fast_approx_atan2f_value(self.use_atan2f, y, x);
        if note || !uf.is_finite() || !theta.is_finite() {
            return Err(NoAngle);
        }
        let (u0, u1) = around(uf);
        let du = uf - u0 as f32;
        let half = self.rows / 2;
        let fold = |u: i32| {
            if u >= self.cols {
                ((self.cols - (u - self.cols + 1)) as usize, half)
            } else {
                (u as usize, 0)
            }
        };
        let ((u0, off0), (u1, off1)) = (fold(u0), fold(u1));
        Ok(Column {
            u0,
            u1,
            off0,
            off1,
            du,
            theta,
        })
    }

    /// The four pixels around a column's position turned by `-alpha` around z, as offsets into a
    /// frame, with their weights: `(u1, v1)`, `(u0, v1)`, `(u0, v0)`, `(u1, v0)`.
    #[inline]
    fn cell(&self, c: &Column, alpha: f32) -> ([usize; 4], [f32; 4]) {
        let mut theta = c.theta - alpha;
        while theta < 0.0 {
            theta = (f64::from(theta) + 2.0 * PI) as f32;
        }
        while f64::from(theta) >= 2.0 * PI {
            theta = (f64::from(theta) - 2.0 * PI) as f32;
        }
        let vf = (f64::from(self.rows as f32 * theta) / (2.0 * PI)) as f32;
        let (v0, v1) = around(vf);
        let dv = vf - v0 as f32;
        let row = |v: i32, off: i32| {
            let mut w = if v >= self.rows { v - self.rows } else { v };
            w += off;
            while w >= self.rows {
                w -= self.rows;
            }
            w as usize * self.cols as usize
        };
        let du = c.du;
        (
            [
                row(v1, c.off1) + c.u1,
                row(v1, c.off0) + c.u0,
                row(v0, c.off0) + c.u0,
                row(v0, c.off1) + c.u1,
            ],
            [
                du * dv,
                (1.0 - du) * dv,
                (1.0 - du) * (1.0 - dv),
                du * (1.0 - dv),
            ],
        )
    }
}

impl PairSampler {
    /// The two frames of a sampler copied, for positions on a sphere of radius `desired`; `None`
    /// when it has one frame only.
    pub fn of(s: Sampler, desired: f32) -> Option<PairSampler> {
        let hi = s.hi?.as_chunks::<4>().0;
        let lo = s.lo.as_chunks::<4>().0;
        let pairs = lo
            .iter()
            .zip(hi)
            .map(|(&a, &b)| [f32::from_le_bytes(a), f32::from_le_bytes(b)])
            .collect();
        Some(PairSampler {
            grid: s.grid,
            pairs,
            sphere: Sphere::new(f64::from(desired)),
        })
    }

    #[inline]
    fn cell(&self, p: [f32; 3]) -> Result<([usize; 4], [f32; 4]), NoAngle> {
        let (r, p) = self.sphere.onto(p);
        let c = self.grid.column(r as f32, p)?;
        Ok(self.grid.cell(&c, 0.0))
    }

    /// [`Sampler::radius_r`].
    #[inline]
    pub fn radius_r(
        &self,
        r: f32,
        p: [f32; 3],
        alphas: &[f32],
        out: &mut [(f64, f64)],
    ) -> Result<(), NoAngle> {
        let c = self.grid.column(r, p)?;
        for (o, &alpha) in out.iter_mut().zip(alphas) {
            *o = self.both(&self.grid.cell(&c, alpha));
        }
        Ok(())
    }

    /// The two frames' values in a cell.
    #[inline]
    fn both(&self, (o, w): &([usize; 4], [f32; 4])) -> (f64, f64) {
        let v = o.map(|o| self.pairs[o]);
        let at =
            |k: usize| f64::from(w[0] * v[0][k] + w[1] * v[1][k] + w[2] * v[2][k] + w[3] * v[3][k]);
        (at(0), at(1))
    }

    /// [`Sampler::function_val`].
    #[inline]
    pub fn function_val(&self, p: [f32; 3]) -> Result<f64, NoAngle> {
        let (o, w) = self.cell(p)?;
        let v = o.map(|o| self.pairs[o][0]);
        Ok(f64::from(
            w[0] * v[0] + w[1] * v[1] + w[2] * v[2] + w[3] * v[3],
        ))
    }

    /// [`Sampler::function_vals`].
    #[inline]
    pub fn function_vals(&self, p: [f32; 3]) -> Result<(f64, f64), NoAngle> {
        Ok(self.both(&self.cell(p)?))
    }
}

/// The whole numbers around a coordinate that is not below 0: `floor` and `ceil` as `int`s.
#[inline(always)]
pub(crate) fn around(f: f32) -> (i32, i32) {
    let lo = f as i32;
    (lo, lo + i32::from(f > lo as f32))
}

/// The projection of a sampled position onto the sphere of radius `desired` (through `double`),
/// when its distance from the origin (`float`) differs from it by `FLT_EPSILON` or more; with the
/// radius used.
#[inline]
pub(crate) fn onto_sphere(desired: f64, [mut x, mut y, mut z]: [f32; 3]) -> (f64, [f32; 3]) {
    let mut r = f64::from((x * x + y * y + z * z).sqrt());
    if (r - desired).abs() >= f64::from(f32::EPSILON) {
        r = desired;
        let r2 = r * r;
        let r4 = r2 * r2;
        let r6 = r2 * r4;
        let (x2, y2, z2) = (f64::from(x * x), f64::from(y * y), f64::from(z * z));
        let f = x2 / r6 + y2 / r6 + z2 / r6;
        let g = 2.0 * (x2 / r4 + y2 / r4 + z2 / r4);
        let h = x2 / r2 + y2 / r2 + z2 / r2 - 1.0;
        let d = (-g + f64::from((g * g - 4.0 * f * h).sqrt() as f32)) / (2.0 * f);
        x = (f64::from(x) + d * f64::from(x) / r2) as f32;
        y = (f64::from(y) + d * f64::from(y) / r2) as f32;
        z = (f64::from(z) + d * f64::from(z) / r2) as f32;
    }
    (r, [x, y, z])
}

/// `MRISnonmaxSuppress(mris)` (`utils/mrisurf_metricProperties.cpp` lines 2612-2710): meant to
/// leave the curvature's local maxima and minima only, it computes them and then stores the
/// curvature as sampled: each unripped vertex takes the value of the surface's own map in its
/// direction (FS-1586). The map's blur (sigma 20) and the gradient only serve the values it drops,
/// so they are not computed; the blur's kept weights are forgotten, as FreeSurfer's blur replaces
/// them (FS-1582).
pub fn nonmax_suppress(
    g: &mut Globals,
    io: &mut Io,
    tables: &mut BlurTables,
    mris: &mut Mris,
) -> Result<(), Fatal> {
    let what = "MRISnonmaxSuppress";
    g.notices.add(
        &FS_1586,
        format!("{what}: no value is suppressed: every vertex takes the curvature map's value"),
    );
    let mut map = mrisp_alloc(g, io, 1.0, 1)?;
    to_parameterization(g, io, mris, &mut map, 0)?;
    // the tables of the blur it makes (their key is what a later blur meets)
    tables.key = None;
    let atan2f = larmorx_freesurfer_core::utils::fast_approx_atan2f_choice(g, io.env, io.out);
    let s = Sampler::new(g, io, what, &map, 0, false, atan2f)?;
    let radius = mris.radius as f32;
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut bad = None;
    par::map_store(
        g.threads.max(1),
        n,
        mris,
        |m: &Mris, vno| {
            let v = m.vertex(vno);
            (v.ripflag == 0).then(|| s.function_val(radius, [v.x, v.y, v.z]))
        },
        |m, vno, src| match src {
            None => {}
            Some(Ok(src)) => m.vertex_mut(vno).curv = src as f32,
            Some(Err(NoAngle)) => bad = bad.or(Some(vno)),
        },
    );
    match bad {
        Some(vno) => Err(no_angle(g, io, what, vno)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The short way onto the sphere gives [`onto_sphere`]'s bits, near the sphere, far from it,
    /// and at the origin.
    #[test]
    fn the_short_way_onto_the_sphere() {
        let mut state = 88172645463325252u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let n = if cfg!(debug_assertions) {
            40_000
        } else {
            2_000_000
        };
        for k in 0..n {
            let r = [100.0, 1.0, 37.5, 99.99999][k % 4];
            let mut u = || (next() >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
            let v = [u(), u(), u()];
            let len = v.iter().map(|c| c * c).sum::<f64>().sqrt();
            let off = match k % 5 {
                0 => 1.0,
                1 => 1.0 + 1e-6 * u(),
                2 => 1.0 + 1e-3 * u(),
                3 => 1.0 + 0.2 * u(),
                _ => 3.0 * u(),
            };
            let p = v.map(|c| (c / len * r * off) as f32);
            let s = Sphere::new(r);
            let (a, b) = (s.onto(p), onto_sphere(r, p));
            assert_eq!(a.0.to_bits(), b.0.to_bits(), "{p:?}");
            assert_eq!(a.1.map(f32::to_bits), b.1.map(f32::to_bits), "{p:?} {r}");
        }
        let (a, b) = (
            Sphere::new(100.0).onto([0.0; 3]),
            onto_sphere(100.0, [0.0; 3]),
        );
        assert_eq!(a.1.map(f32::to_bits), b.1.map(f32::to_bits));
    }
}
