// SPDX-License-Identifier: Apache-2.0
//! The grids: the input's header as the command line changes it (`specs/mri_convert.md` §4.4) and
//! the template, the output's (§4.5).

use larmorx_core::defects::{FS_1045, FS_1053, FS_1744};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, types};
use larmorx_fs_core::sse::{add32, div32, div64, mul32, narrow, sub64, widen};
use larmorx_fs_core::{Process, Stop};

use super::options::{Axes, Options};
use super::{Formats, failed, no_volume, say, say_all};
use crate::formats::AnyFormat;
use crate::input::to_int;
use crate::text::floats;

/// A volume's geometry with its `valid` line (FS-1053: a value FreeSurfer never sets).
pub(super) fn print(p: &mut Process, m: &Mri) {
    p.note(&FS_1053, "0");
    let g = larmorx_fs_core::mri::VolGeom {
        valid: 0,
        ..m.geom.clone()
    };
    p.vg_print(&g, true);
}

fn sizes(m: &Mri) -> [f32; 3] {
    [m.geom.xsize, m.geom.ysize, m.geom.zsize]
}

fn set_sizes(m: &mut Mri, [x, y, z]: [f32; 3]) {
    (m.geom.xsize, m.geom.ysize, m.geom.zsize) = (x, y, z);
}

fn extent(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

/// Where the volume starts and ends along its axes, around its middle, and the longest side.
fn set_ends(m: &mut Mri) {
    let sides: Vec<f32> = sizes(m)
        .iter()
        .zip(extent(m))
        .map(|(&s, n)| mul32(s, n as f32))
        .collect();
    let half = [0, 1, 2].map(|k| div32(sides[k], 2.0));
    [m.xend, m.yend, m.zend] = half;
    [m.xstart, m.ystart, m.zstart] = half.map(|v| -v);
    let first = if sides[0] > sides[1] {
        sides[0]
    } else {
        sides[1]
    };
    m.fov = if first > sides[2] { first } else { sides[2] };
}

fn set_directions(m: &mut Mri, axes: &Axes) {
    let g = &mut m.geom;
    for (to, v) in [&mut g.x, &mut g.y, &mut g.z]
        .into_iter()
        .zip(axes.directions)
    {
        if let Some(v) = v {
            *to = v;
            g.ras_good_flag = 1;
        }
    }
}

/// The warning of axes that are not at right angles, and the three axes: always, or after the
/// warning alone.
fn axes(p: &mut Process, m: &Mri, which: &str, always: bool) {
    let g = &m.geom;
    let (i, j, k) = (g.x, g.y, g.z);
    let dot = |a: [f32; 3], b: [f32; 3]| {
        let [x, y, z] = [0, 1, 2].map(|n| mul32(a[n], b[n]));
        add32(add32(x, y), z)
    };
    let (ij, ik, jk) = (dot(i, j), dot(i, k), dot(j, k));
    let far = |v: f32| widen(v).abs() > 0.005;
    let mut warned = far(ij) || far(ik);
    if far(jk) && !warned {
        let fix = p.mode().fix();
        let what = if fix { "the warning" } else { "no warning" };
        p.note(&FS_1045, what);
        warned = fix;
    }
    if warned {
        let line = format!(
            "warning: {which} volume axes are not orthogonal:i_dot_j = %.6f, i_dot_k = %.6f, j_dot_k = %.6f\n"
        );
        p.put_out(&floats(&line, &[ij, ik, jk]));
    }
    if warned || always {
        for (name, v) in [("i", i), ("j", j), ("k", k)] {
            p.put_out(&floats(&format!("{name}_ras = (%g, %g, %g)\n"), &v));
        }
    }
}

/// §4.4: the input's header from the options, and what is told of it.
pub(super) fn from_options(p: &mut Process, o: &Options, m: &mut Mri) -> Result<(), Stop> {
    let axes_given = &o.from;
    let mut size = sizes(m);
    for (s, given) in size.iter_mut().zip(axes_given.sizes) {
        *s = given.unwrap_or(*s);
    }
    set_sizes(m, size);
    set_directions(m, axes_given);
    if o.delete_commands {
        m.cmdlines.clear();
    }
    if let Some(name) = &o.transform_name {
        say_all(p, &[b"Changing xform name to ", name]);
        if name.len() >= 1024 {
            p.note(&larmorx_core::defects::FS_1044, "the whole name");
        }
        m.transform_fname.clone_from(name);
    }
    if let Some(name) = &axes_given.orientation {
        say_all(p, &[b"Setting input orientation to ", name]);
        p.mri_orientation_string_to_dircos(m, name);
        m.geom.ras_good_flag = 1;
    }
    if let Some(c) = axes_given.centre {
        m.geom.c = c;
    }
    if let Some(d) = o.delta_centre {
        for (c, d) in m.geom.c.iter_mut().zip(d) {
            *c = add32(*c, d);
        }
    }
    if let Some(name) = &o.subject {
        m.subject_name.clone_from(name);
    }
    m.tr = o.repetition.unwrap_or(m.tr);
    m.ti = o.inversion.unwrap_or(m.ti);
    m.te = o.echo.unwrap_or(m.te);
    m.flip_angle = o.flip_angle.map_or(m.flip_angle, widen);
    if axes_given.sizes.iter().any(Option::is_some) {
        set_ends(m);
    }
    axes(p, m, "input", true);
    if o.reports.in_info {
        say(p, "input structure:");
        p.mri_dump(m);
    }
    if o.reports.in_matrix {
        say(p, "input ijk -> ras:");
        matrix(p, m)?;
    }
    if o.reports.in_stats {
        p.mri_print_stats(m, false)?;
    }
    Ok(())
}

/// A volume's voxel-to-RAS matrix.
pub(super) fn matrix(p: &mut Process, m: &Mri) -> Result<(), Stop> {
    let to_ras = p.extract_i_to_r(&m.geom)?;
    p.matrix_print(Some(false), Some(&to_ras), 5);
    Ok(())
}

/// The volume's header alone.
fn header(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    match p.mri_copy_header(m, None)? {
        Returned::New(new) => Ok(new),
        _ => Err(no_volume(p, "a header's copy")),
    }
}

/// §4.5: the output's grid.
pub(super) fn template(
    p: &mut Process,
    o: &Options,
    f: &Formats,
    m: &Mri,
    transform: Option<&mut Lta>,
) -> Result<Mri, Stop> {
    let mut t = match &o.reslice_like {
        Some(name) => like(p, o, name, f, transform)?,
        None => made(p, o, m, transform.as_deref())?,
    };
    to_options(p, o, &mut t);
    if let Some(kind) = o.kind {
        t.kind = kind;
    }
    if o.reports.template_info {
        say(p, "template structure:");
        p.mri_dump(&t);
    }
    Ok(t)
}

/// `--reslice_like`: another volume's grid.
fn like(
    p: &mut Process,
    o: &Options,
    name: &[u8],
    f: &Formats,
    transform: Option<&mut Lta>,
) -> Result<Mri, Stop> {
    let read = if let Some(kind) = f.template {
        let head = b"reading template info from (type ";
        say_all(p, &[head, &o.template_type, b") volume ", name, b"..."]);
        p.read_header(name, kind)?
    } else {
        say_all(p, &[b"reading template info from volume ", name, b"..."]);
        p.read_info(name)?
    };
    let Some(t) = read else {
        return Err(failed(p, &[b"error reading from volume ", name]));
    };
    if let (None, Some(lta)) = (f.template, transform) {
        p.lta_change_type(lta, lta_type::LINEAR_RAS_TO_RAS)?;
        p.lta_modify_src_dst_geom(lta, None, Some(&t), 10e-4)?;
    }
    Ok(t)
}

/// The template made from the input's grid (or the transform's destination).
fn made(p: &mut Process, o: &Options, m: &Mri, transform: Option<&Lta>) -> Result<Mri, Stop> {
    let mut t = header(p, m)?;
    if let Some(dst) = transform
        .and_then(|l| l.xforms.first())
        .map(|t| &t.dst)
        .filter(|g| g.valid != 0)
    {
        p.use_vol_geom(dst, &mut t)?;
    }
    if o.conform.on {
        let (size, width) = if o.conform.smallest {
            p.mri_find_min_size(&m.geom)
        } else if o.conform.width_256 {
            (o.conform_size, 256)
        } else {
            (
                o.conform_size,
                p.mri_find_right_size(&m.geom, o.conform_size),
            )
        };
        let keep = o.conform.keep_directions;
        let made = p.mri_conformed_template(m, width, widen(size), keep)?;
        t = made.ok_or_else(|| no_volume(p, "--conform"))?;
        print(p, &t);
    } else if let Some(size) = o.voxel_size {
        t = header(p, m)?;
        let from = sizes(m).into_iter().zip(extent(m)).zip(size);
        let n: Vec<i32> = from
            .map(|((s, n), to)| {
                let count = div32(mul32(s, n as f32), to);
                to_int(p, widen(count).ceil())
            })
            .collect();
        set_extent(&mut t, [n[0], n[1], n[2]]);
        set_sizes(&mut t, size);
        [t.xstart, t.ystart, t.zstart] = [0, 1, 2].map(|k| -(n[k] / 2) as f32);
        [t.xend, t.yend, t.zend] = [0, 1, 2].map(|k| (n[k] / 2) as f32);
    } else if let Some(by) = o.downsample {
        p.put_out(&floats("DownsampleFactor = %f, %f, %f\n", &by));
        t = coarser(p, m, by)?;
        print(p, &t);
    } else if let Some(by) = o.downsample_old {
        t = header(p, m)?;
        let n: Vec<i32> = extent(m)
            .into_iter()
            .zip(by)
            .map(|(n, by)| to_int(p, widen(div32(n as f32, by)).ceil()))
            .collect();
        set_extent(&mut t, [n[0], n[1], n[2]]);
        let from = sizes(m);
        set_sizes(&mut t, [0, 1, 2].map(|k| mul32(from[k], by[k])));
        let to = sizes(&t);
        let sides = [0, 1, 2].map(|k| mul32(to[k], n[k] as f32));
        [t.xstart, t.ystart, t.zstart] = sides.map(|s| div32(-s, 2.0));
        [t.xend, t.yend, t.zend] = sides.map(|s| div32(s, 2.0));
        print(p, &t);
    }
    Ok(t)
}

/// The header of `MRIdownsampleN`'s volume (`specs/freesurfer-volume.md` §25), whose voxels nobody
/// asks for.
fn coarser(p: &mut Process, m: &Mri, by: [f32; 3]) -> Result<Mri, Stop> {
    let of = extent(m);
    // the last block of voxels ends past the volume
    let past = |k: usize| {
        let n = (of[k] as f32 / by[k]).ceil();
        n >= 1.0 && n * by[k] > of[k] as f32
    };
    if (0..3).any(past) {
        p.note(&FS_1744, "they are not read");
    }
    let [w, h, d] = [0, 1, 2].map(|k| to_int(p, widen(div32(of[k] as f32, by[k]).ceil())));
    if w < 0 || h < 0 || d < 0 {
        // (the end of a volume that cannot be)
        p.mri_alloc_sequence(w, h, d, m.kind, m.nframes)?;
    }
    let mut t = p.mri_alloc_header(w, h, d, m.kind, m.nframes)?;
    p.mri_copy_header(m, Some(&mut t))?;
    p.copy_pulse_parameters(m, &mut t);
    t.imnr0 = m.imnr0;
    t.imnr1 = t.imnr0.wrapping_add(d).wrapping_sub(1);
    let from = sizes(m);
    set_sizes(&mut t, [0, 1, 2].map(|k| mul32(from[k], by[k])));
    (t.thick, t.ps) = (mul32(m.thick, by[2]), mul32(m.ps, by[0]));
    let to_ras = p.vox2ras_scanner(&m.geom, 0, true)?;
    let mut at = Matrix::zeros(4, 1, MATRIX_REAL);
    for (r, by) in (1..).zip(by) {
        at.set(r, 1, narrow(sub64(div64(widen(by), 2.0), 0.5)));
    }
    at.set(4, 1, 1.0);
    if let Returned::New(at) = p.matrix_multiply(Some(&to_ras), Some(&at), None)? {
        let [r, a, s] = [1, 2, 3].map(|k| widen(at.at(k, 1)));
        p.p0_to_cras(&mut t.geom, r, a, s)?;
    }
    p.reinit_cache(&mut t.geom)?;
    Ok(t)
}

pub(super) fn set_extent(m: &mut Mri, [w, h, d]: [i32; 3]) {
    (m.geom.width, m.geom.height, m.geom.depth) = (w, h, d);
}

/// What the command line says of the output's grid.
fn to_options(p: &mut Process, o: &Options, t: &mut Mri) {
    let given = &o.to;
    let (mut size, mut n) = (sizes(t), extent(t));
    for k in 0..3 {
        if let Some(to) = given.sizes[k] {
            let scale = div32(size[k], to);
            n[k] = p.nint(widen(mul32(n[k] as f32, scale)));
            size[k] = to;
        }
    }
    for (n, given) in n.iter_mut().zip(given.counts) {
        *n = given.unwrap_or(*n);
    }
    if given.counts[2].is_some() {
        t.imnr1 = t.imnr0.wrapping_add(n[2]).wrapping_sub(1);
    }
    set_extent(t, n);
    set_sizes(t, size);
    set_directions(t, given);
    if let Some(name) = &given.orientation {
        say_all(p, &[b"Setting output orientation to ", name]);
        p.mri_orientation_string_to_dircos(t, name);
    }
    if let Some(c) = given.centre {
        t.geom.c = c;
    }
    if given.sizes.iter().any(Option::is_some) || given.counts.iter().any(Option::is_some) {
        set_ends(t);
    }
    axes(p, t, "output", false);
}

/// Whether two grids differ by more than FreeSurfer lets pass before it resamples.
pub(super) fn differ(a: &Mri, b: &Mri) -> bool {
    let numbers = |m: &Mri| {
        let g = &m.geom;
        [sizes(m), g.x, g.y, g.z, g.c].concat()
    };
    extent(a) != extent(b)
        || numbers(a)
            .into_iter()
            .zip(numbers(b))
            .any(|(a, b)| widen(narrow(widen(a) - widen(b))).abs() > 1e-5)
}

/// FreeSurfer's names of the voxels' types.
pub(super) fn kind_name(kind: i32) -> &'static str {
    match kind {
        types::LONG => "long",
        _ => larmorx_fs_core::volume::info::mri_type2str(kind),
    }
}
