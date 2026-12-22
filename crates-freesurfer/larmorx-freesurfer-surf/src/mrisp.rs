// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! fs.surf's `utils/mrisp.cpp` (queue item 3.4-01's, track F's part): a map on the sphere stored
//! as an image, read from a file and sampled at a surface's vertices, for `mrisp_paint` and
//! `mris_curvature -param`: `MRISPread` (lines 2126-2166), `MRISfromParameterization` (755-816),
//! `MRISfromParameterizationBarycentric` (407-466: the same computation; the official build
//! folds the two into one function), `MRISnormalizeFromParameterization` (939-1004),
//! `MRIScoordsFromParameterizationBarycentric` (469-497), `makeCenteredSphere` and
//! `resetCenteredSphere` (61-83). The rest of the file (the way from a surface to the map, the
//! blurs and the combinations) comes with `mris_register`.
//!
//! The image: `cols` steps of the angle from the +z pole (`phi`, 0 to pi), `rows` steps of the
//! angle around z (`theta`, 0 to 2 pi), one frame per map. A vertex of a sphere about the origin
//! with mean radius `r`: `theta = atan2f(y / r, x / r)` (2 pi added below 0), `phi =
//! atan2f(sqrtf(r r - z z), z)` (the root of a negative number 0), all in `float`; its column
//! `cols phi / pi` and row `rows theta / 2 pi` (divided in `double`, stored as `float`); the four
//! pixels around it weighted by the fractions, a column past the last folded back on it and a row
//! past the last wrapped to the first. The arctangents are glibc's with `reproduce`, correctly
//! rounded by default (named nowhere, as every FreeSurfer computation that takes `Libm`'s quiet
//! choice).
//!
//! Defects (`larmorx_core::defects`):
//! - **FS-1614** (memory): a frame the image does not have (or, normalizing, its next one) is read
//!   outside the image's memory. The default refuses it; `reproduce` reads zeros there, noted (what
//!   lies there in FreeSurfer depends on the process: values, or a crash far from the image), but
//!   ends as the official build does for a negative frame of an image of 128 KiB or more (its own
//!   memory mapping, nothing below it: signal 11).
//! - **FS-1615** (memory): an image that is not `float` (an 8-bit or colour TIFF, a JPEG, an SGI
//!   image) is read as if it were: 4 bytes a pixel where it holds 1 or 3, past its end. The
//!   default refuses it; `reproduce` reads the bytes that exist, zeros past them, noted.
//! - **FS-1616** (crash): a vertex position that is NaN or infinite, or a surface of one point on
//!   an axis (a mean radius of 0), gives a NaN angle, whose pixel is far outside the image: signal
//!   11. The default refuses the surface; `reproduce` ends with status 139.

use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1614, FS_1615, FS_1616};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::dev_finite;
use larmorx_freesurfer_io::identify::{MRI_MGH_FILE, NII_FILE, mri_identify};
use larmorx_freesurfer_io::image::{Image, PFFLOAT, image_alloc};
use larmorx_freesurfer_io::imageio::{Read, image_read};
use larmorx_freesurfer_io::mriio;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;

use crate::coords::{Io, compute_surface_dimensions, move_origin};
use crate::metric::{average_radius, extract_curvature_vector};
use crate::mris::Mris;
use crate::positions::restore_vertex_positions;
use crate::valcopy::import_curvature_vector;
use crate::views::WHITE_VERTICES;

/// `DEFAULT_UDIM`: the columns of a map of scale 1.
const DEFAULT_UDIM: f32 = 256.0;
/// `FSMALL`: the variance that stands for one of 0.
const FSMALL: f32 = 0.00001;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// glibc's `M_MMAP_THRESHOLD`: a block of that many bytes or more is a mapping of its own.
const OWN_MAPPING: usize = 128 * 1024;

/// `MRI_SURFACE_PARAMETERIZATION` (`MRI_SP`): the map's image and its scale (its surface, its
/// blurring scale and its radius are set by the way from a surface to the map).
pub struct MrisP {
    /// `Ip`.
    pub ip: Image,
    pub scale: f32,
}

/// `MRISPread(fname)`: the map in `fname`: a volume for an MGH or NIfTI file (`reading MRISP from
/// mgh file` on standard output; its columns, rows and slices the map's columns, rows and frames,
/// a voxel that is not finite 0, its scale the columns over 256), else an image ([`image_read`]:
/// every frame of a TIFF). `None` after `MRISPread(<name>): could not read MGH file` or `... could
/// not open file`.
pub fn mrisp_read(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    fname: &str,
) -> Result<Option<MrisP>, Fatal> {
    let ty = mri_identify(g, dir, io.env, io.out, io.err, fname)?;
    if ty != MRI_MGH_FILE && ty != NII_FILE {
        return Ok(
            match image_read(g, io.out, io.err, io.env, dir, fname, 0, -1)? {
                Read::Image(ip) => Some(MrisP { ip, scale: 0.0 }),
                Read::Null => {
                    let m = format!("MRISPread({fname}): could not open file");
                    log::error_printf(g, io.err, ERROR_NOFILE, &m);
                    None
                }
            },
        );
    }
    let _ = writeln!(io.out, "reading MRISP from mgh file");
    let Some(mri) = mriio::mri_read_volume(g, io.out, io.err, io.env, dir, fname)? else {
        let m = format!("MRISPread({fname}): could not read MGH file");
        log::error_printf(g, io.err, ERROR_NOFILE, &m);
        return Ok(None);
    };
    let mut ip = image_alloc(g, io.err, mri.height, mri.width, PFFLOAT, mri.depth, 0)?;
    let mut at = 0usize;
    for f in 0..ip.num_frame {
        for r in 0..ip.rows {
            for c in 0..ip.cols {
                let mut val = mri_get_vox_val(g, io.err, &mri, c, r, f, 0, 0)?;
                if dev_finite(val) == 0 {
                    val = 0.0;
                }
                if let Some(b) = ip.image.as_mut().and_then(|b| b.get_mut(at..at + 4)) {
                    b.copy_from_slice(&val.to_le_bytes());
                }
                at += 4;
            }
        }
    }
    let scale = sse::div(mri.width as f32, DEFAULT_UDIM);
    Ok(Some(MrisP { ip, scale }))
}

/// The positions and the bounding box [`with_centered_sphere`] puts back.
type Place = (Vec<[f32; 3]>, [f32; 9]);

/// `makeCenteredSphere(surf)`: the surface's bounding box computed; with its centre more than
/// 0.1 from the origin, `Sphere is not centered (distance = <d>). Moving center to origin - this
/// might be unstable.` (`fs::warning`) and FreeSurfer goes on with a copy moved to the origin,
/// whose curvatures it copies back (`resetCenteredSphere`). Here the surface itself is moved; the
/// answer puts its positions and its box back ([`reset_centered_sphere`]).
fn make_centered_sphere(io: &mut Io, mris: &mut Mris) -> Option<Place> {
    compute_surface_dimensions(mris);
    let (x, y, z) = (mris.xctr, mris.yctr, mris.zctr);
    let distance = sse::sqrt(sse::add(
        sse::mul(z, z),
        sse::add(sse::mul(x, x), sse::mul(y, y)),
    ));
    if f64::from(distance) <= 0.1 || distance.is_nan() {
        return None;
    }
    // (a message through `std::cerr` flushes the standard output)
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
    Some((xyz, dims))
}

/// `resetCenteredSphere(orig, centered)`: the surface's own positions again ([`Place`]).
fn reset_centered_sphere(mris: &mut Mris, place: Option<Place>) {
    let Some((xyz, dims)) = place else { return };
    for (vno, p) in xyz.into_iter().enumerate() {
        let v = mris.vertex_mut(vno);
        [v.x, v.y, v.z] = p;
    }
    [
        mris.xlo, mris.ylo, mris.zlo, mris.xhi, mris.yhi, mris.zhi, mris.xctr, mris.yctr, mris.zctr,
    ] = dims;
}

/// The four pixels around a vertex on the map and their weights' fractions.
struct Cell {
    u0: i64,
    u1: i64,
    v0: i64,
    v1: i64,
    du: f32,
    dv: f32,
}

/// `floor` and `ceil` of a finite coordinate as `int`s, with the fraction above the `floor`.
fn split(f: f32) -> (i64, i64, f32) {
    let (lo, hi) = (f.floor(), f.ceil());
    (lo as i64, hi as i64, sse::sub(f, lo))
}

/// The cell of the map around the position `(x, y, z)` on a sphere of radius `c` about the
/// origin (the module's text); `None` for an angle that is NaN (FS-1616).
fn cell(libm: &Libm, ip: &Image, c: f32, [x, y, z]: [f32; 3]) -> Option<Cell> {
    let mut theta = libm.atan2f(sse::div(y, c), sse::div(x, c));
    if theta < 0.0 {
        theta = (f64::from(theta) + 2.0 * std::f64::consts::PI) as f32;
    }
    let mut d = sse::sub(sse::mul(c, c), sse::mul(z, z));
    if d < 0.0 {
        d = 0.0;
    }
    let phi = libm.atan2f(sse::sqrt(d), z);
    if theta.is_nan() || phi.is_nan() {
        return None;
    }
    let (cols, rows) = (i64::from(ip.cols), i64::from(ip.rows));
    let uf = (f64::from(phi * ip.cols as f32) / std::f64::consts::PI) as f32;
    let vf = (f64::from(ip.rows as f32 * theta) / (2.0 * std::f64::consts::PI)) as f32;
    let ((u0, u1, du), (v0, v1, dv)) = (split(uf), split(vf));
    // the sphere's topology: a column past the last folded back, a row past the last wrapped
    let fold = |u: i64| if u >= cols { cols - (u - cols + 1) } else { u };
    let wrap = |v: i64| if v >= rows { v - rows } else { v };
    Some(Cell {
        u0: fold(u0),
        u1: fold(u1),
        v0: wrap(v0),
        v1: wrap(v1),
        du,
        dv,
    })
}

/// `*IMAGEFseq_pix(ip, u, v, fno)`: the `float` there, 0 where the image holds none (FS-1614 and
/// FS-1615 with `reproduce`).
fn pixel(ip: &Image, u: i64, v: i64, fno: i32) -> f32 {
    let (rows, cols) = (i64::from(ip.orows), i64::from(ip.ocols));
    let at = ((i64::from(fno) * rows + v) * cols + u) * 4;
    usize::try_from(at)
        .ok()
        .and_then(|o| ip.image.as_ref()?.get(o..o + 4))
        .map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The bilinear sample of frame `fno`: the four weighted pixels summed in the official build's
/// order (its object code; the order decides which NaN two NaN pixels give): the pixel above in
/// both, the one above in `v` alone, the cell's own, the one above in `u` alone. The two samples
/// [`normalize_from_parameterization`] takes differ in it: `variance` puts the second term first,
/// and the last before the sum.
fn sample(ip: &Image, c: &Cell, fno: i32, order: Order) -> f32 {
    let (du, dv) = (c.du, c.dv);
    let (eu, ev) = (sse::sub(1.0, du), sse::sub(1.0, dv));
    let t = |w: f32, u: i64, v: i64| sse::mul(w, pixel(ip, u, v, fno));
    let a = t(sse::mul(du, dv), c.u1, c.v1);
    let b = t(sse::mul(eu, dv), c.u0, c.v1);
    let d = t(sse::mul(eu, ev), c.u0, c.v0);
    let e = t(sse::mul(du, ev), c.u1, c.v0);
    match order {
        Order::Plain => sse::add(sse::add(sse::add(b, a), d), e),
        Order::Mean => sse::add(sse::add(sse::add(a, b), d), e),
        Order::Variance => sse::add(e, sse::add(sse::add(b, a), d)),
    }
}

/// Which of the official build's sums [`sample`] follows.
#[derive(Clone, Copy)]
enum Order {
    /// `MRISfromParameterization`'s.
    Plain,
    /// `MRISnormalizeFromParameterization`'s `curv`.
    Mean,
    /// Its `var`.
    Variance,
}

/// FS-1614 and FS-1615 before the first vertex: the frames `first` to `last` of `mrisp` for the
/// caller `what`. `Err`: the default's refusal (a message, status 1), or the crash FreeSurfer ends
/// with for a negative frame of a large image (`reproduce`).
fn check_map(
    g: &mut Globals,
    io: &mut Io,
    what: &str,
    ip: &Image,
    first: i32,
    last: i32,
) -> Result<(), Fatal> {
    let refuse = |g: &mut Globals, io: &mut Io, m: String| -> Result<(), Fatal> {
        if g.notices.reproduce() {
            return Ok(());
        }
        let _ = writeln!(io.err, "{what}: {m}");
        Err(Fatal::Exit(1))
    };
    if ip.pixel_format != PFFLOAT {
        g.notices.add(
            &FS_1615,
            format!(
                "{what}: an image of {} bytes a pixel read as float (FreeSurfer reads past its end)",
                ip.sizepix
            ),
        );
        refuse(
            g,
            io,
            "the map's image does not hold float values".to_owned(),
        )?;
    }
    if first < 0 || last >= ip.num_frame {
        let asked = if first < 0 { first } else { last };
        g.notices.add(
            &FS_1614,
            format!(
                "{what}: frame {asked} of a map of {} frames (FreeSurfer reads outside the image's memory)",
                ip.num_frame
            ),
        );
        refuse(
            g,
            io,
            format!(
                "the map has no frame {asked} (it has {} frames)",
                ip.num_frame
            ),
        )?;
        if first < 0 && ip.image.as_ref().map_or(0, Vec::len) >= OWN_MAPPING {
            return Err(Fatal::Exit(SEGFAULT));
        }
    }
    Ok(())
}

/// FS-1616: the vertex whose angle is NaN.
fn no_angle(g: &mut Globals, io: &mut Io, what: &str, vno: usize) -> Fatal {
    g.notices.add(
        &FS_1616,
        format!("{what}: vertex {vno} has no angle on the sphere (NaN): FreeSurfer reads far outside the image and crashes (status 139)"),
    );
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    let _ = writeln!(
        io.err,
        "{what}: vertex {vno} has no angle on the sphere (its position or the mean radius is not usable)"
    );
    Fatal::Exit(1)
}

/// Every vertex's curvature (ripped ones too) from `value` on its cell of the map, on the
/// surface about the origin ([`make_centered_sphere`]).
fn each_vertex(
    g: &mut Globals,
    io: &mut Io,
    what: &str,
    ip: &Image,
    mris: &mut Mris,
    value: impl Fn(&Cell) -> f32,
) -> Result<(), Fatal> {
    let place = make_centered_sphere(io, mris);
    let c = average_radius(mris) as f32;
    let libm = Libm::quiet(g.mode());
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..n {
        let v = mris.vertex_mut(vno);
        match cell(&libm, ip, c, [v.x, v.y, v.z]) {
            Some(at) => v.curv = value(&at),
            None => return Err(no_angle(g, io, what, vno)),
        }
    }
    reset_centered_sphere(mris, place);
    Ok(())
}

/// `MRISfromParameterization(mrisp, mris, fno)` and `MRISfromParameterizationBarycentric(mrisp,
/// mris, fno)` (one function in the official build): each vertex's curvature the bilinear sample
/// of the map's frame `fno` at its angles (the module's text). FS-1614 to FS-1616.
pub fn from_parameterization(
    g: &mut Globals,
    io: &mut Io,
    mrisp: &MrisP,
    mris: &mut Mris,
    fno: i32,
) -> Result<(), Fatal> {
    let (what, ip) = ("MRISfromParameterization", &mrisp.ip);
    check_map(g, io, what, ip, fno, fno)?;
    each_vertex(g, io, what, ip, mris, |c| sample(ip, c, fno, Order::Plain))
}

/// `MRISnormalizeFromParameterization(mrisp, mris, fno)`: each vertex's curvature the sample of
/// frame `fno` over the square root (`float`) of the sample of frame `fno + 1`, a variance of 0
/// (`FZERO`) taken as 0.00001. FS-1614 to FS-1616.
pub fn normalize_from_parameterization(
    g: &mut Globals,
    io: &mut Io,
    mrisp: &MrisP,
    mris: &mut Mris,
    fno: i32,
) -> Result<(), Fatal> {
    let (what, ip) = ("MRISnormalizeFromParameterization", &mrisp.ip);
    let next = fno.wrapping_add(1);
    check_map(g, io, what, ip, fno.min(next), next.max(fno))?;
    each_vertex(g, io, what, ip, mris, |c| {
        let curv = sample(ip, c, fno, Order::Mean);
        let mut var = sample(ip, c, next, Order::Variance);
        if var.abs() < f32::EPSILON {
            var = FSMALL;
        }
        sse::div(curv, sse::sqrt(var))
    })
}

/// `MRIScoordsFromParameterizationBarycentric(mris, mrisp, which_vertices)`: the vertices' white
/// positions from the map's frames 0, 1 and 2, then the surface at them
/// (`MRISrestoreVertexPositions`), its curvatures as before. Another set than the white one: the
/// program ends (`ERROR_UNSUPPORTED`, `MRIScoordsToParameterizationBarycentric: unsupported
/// which_vertices <n>`, FreeSurfer's wording).
pub fn coords_from_parameterization_barycentric(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    mrisp: &MrisP,
    which: i32,
) -> Result<(), Fatal> {
    if which != WHITE_VERTICES {
        let m =
            format!("MRIScoordsToParameterizationBarycentric: unsupported which_vertices {which}");
        log::error_exit(g, io.err, ERROR_UNSUPPORTED, &m)?;
    }
    let curvs = extract_curvature_vector(mris);
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    for axis in 0..3 {
        from_parameterization(g, io, mrisp, mris, axis)?;
        for vno in 0..n {
            let v = mris.vertex_mut(vno);
            match axis {
                0 => v.whitex = v.curv,
                1 => v.whitey = v.curv,
                _ => v.whitez = v.curv,
            }
        }
    }
    restore_vertex_positions(g, io, mris, WHITE_VERTICES)?;
    import_curvature_vector(g, mris, &curvs);
    Ok(())
}
