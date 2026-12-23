// SPDX-License-Identifier: Apache-2.0
//! `lta_convert`'s changes of a volume's geometry (`specs/lta_convert.md` §3): conformed, sampled
//! more finely or more coarsely.

use larmorx_core::defects::{FS_1166, FS_1167};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::sse::{add64, div32, div64, mul32, mul64, narrow, sub64, widen};
use larmorx_fs_core::{Process, Stop};

use super::{DIVIDED_BY_ZERO, Side, stop};
use crate::input::{find_min_size, find_right_size, to_int};
use crate::text::doubles;
use crate::transform::{inverse, product};

/// §3's options of one volume, applied to its geometry.
pub(super) fn change(p: &mut Process, o: &Side, g: &mut VolGeom) -> Result<(), Stop> {
    if o.conform {
        conform(p, o, g)?;
    }
    match (o.finer, o.coarser) {
        (Some(n), _) => finer(p, g, n),
        (None, Some(n)) => coarser(p, g, n),
        (None, None) => Ok(()),
    }
}

fn conform(p: &mut Process, o: &Side, g: &mut VolGeom) -> Result<(), Stop> {
    let (size, width);
    if o.min_size {
        (size, width) = find_min_size(p, g);
    } else if o.size != 0.0 || o.keep_directions {
        size = o.size;
        width = find_right_size(p, g, size);
    } else {
        p.put_out(b"ERROR: conformGeom(): all conform options are False\n");
        return Ok(());
    }
    let old = g.clone();
    (g.width, g.height, g.depth) = (width, width, width);
    (g.xsize, g.ysize, g.zsize) = (size, size, size);
    if o.keep_directions {
        return keep_directions(p, &old, g, width, size);
    }
    (g.x, g.y, g.z) = ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
    Ok(())
}

/// The conformed grid along the old one's axes, both grids' centres in one place.
fn keep_directions(
    p: &mut Process,
    old: &VolGeom,
    g: &mut VolGeom,
    width: i32,
    size: f32,
) -> Result<(), Stop> {
    let mut letters = [0; 4];
    p.dircos_to_orientation_string(old, &mut letters);
    let letters = &letters[..3];
    // the axis of each kind and whether it points to the first of the two letters
    let kinds = [*b"LR", *b"IS", *b"AP"];
    let axes = kinds.map(|two| letters.iter().position(|l| two.contains(l)));
    let shown = axes.map(|a| a.unwrap_or(3));
    let ostr = String::from_utf8_lossy(letters);
    if axes.contains(&None) {
        if p.mode().fix() {
            p.note(&FS_1167, "an error");
            let what = format!(
                "ERROR: lta_convert: the geometry's orientation {ostr} does not give each axis its \
                 own main direction: its direction cosines cannot be kept"
            );
            return Err(stop(p, &[what.as_bytes()]));
        }
        p.note(
            &FS_1167,
            "the voxel size and extent of an axis that is missing are 0",
        );
    }
    let [lr, is, ap] = shown;
    p.put_out(format!("keeping DC {lr} {is} {ap}\nostr {ostr}, width {width}").as_bytes());
    p.put_out(&doubles(", size %g\n", &[widen(size)]));
    let size = widen(size);
    let field = to_int(p, widen(mul32(width as f32, narrow(size))));
    let mut k = Matrix::zeros(4, 4, MATRIX_REAL);
    k.set(4, 4, 1.0);
    for (row, (axis, two)) in (1..).zip(axes.into_iter().zip(kinds)) {
        let (delta, n) = axis.map_or((0.0, 0), |a| (widen(old.size(a)), old.extent(a)));
        let theirs = to_int(p, mul64(f64::from(n), delta));
        let margin = f64::from(field.wrapping_sub(theirs));
        let pad = div64(div64(margin, 2.0), size).round();
        let step = div64(delta, size);
        let first = axis.is_some_and(|a| letters[a] == two[0]);
        let (step, start) = if first {
            (step, pad)
        } else {
            (-step, sub64(f64::from(width), pad))
        };
        k.set(row, shown[row as usize - 1] as i32 + 1, narrow(step));
        k.set(row, 4, narrow(start));
    }
    let back = inverse(p, Some(&k))?;
    let s = p.vg_i_to_r(old)?;
    let new = product(p, Some(&s), back.as_ref())?;
    p.set_vox2ras_from_matrix(g, &new)?;
    let parts = [
        ("K", Some(&k)),
        ("Kinv", back.as_ref()),
        ("Smri", Some(&s)),
        ("Stemp", Some(&new)),
    ];
    for (name, m) in parts {
        p.put_out(format!("{name} ---------------\n").as_bytes());
        p.matrix_print(Some(false), m, 5);
    }
    p.put_out(b"----------------------\n");
    Ok(())
}

/// The first voxel of a new grid put where the voxel `(c, c, c)` of the old one is.
fn start_at(p: &mut Process, old: &VolGeom, g: &mut VolGeom, c: f64) -> Result<(), Stop> {
    let v = p.vg_i_to_r(old)?;
    let mut at = Matrix::zeros(4, 1, MATRIX_REAL);
    for r in 1..=3 {
        at.set(r, 1, narrow(c));
    }
    at.set(4, 1, 1.0);
    let ras = match p.matrix_multiply(Some(&v), Some(&at), None)? {
        larmorx_fs_core::maths::Returned::New(m) => [1, 2, 3].map(|r| widen(m.at(r, 1))),
        _ => return Err(Stop::Exit(1)),
    };
    p.p0_to_cras(g, ras[0], ras[1], ras[2])?;
    Ok(())
}

/// FS-1166: a factor that gives no grid. By default an error.
fn factor(p: &mut Process, what: &str, n: i32, sizes: [i32; 3]) -> Result<(), Stop> {
    let beyond = what == "up" && sizes.iter().any(|&s| s.checked_mul(n).is_none());
    if n >= 1 && !beyond {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1166, "the grid FreeSurfer makes with this factor");
        return Ok(());
    }
    p.note(&FS_1166, "an error");
    let [w, h, d] = sizes;
    let text = format!(
        "ERROR: lta_convert: the {what}sample factor must be at least 1 and give at most 2147483647 \
         voxels a side: {n} for {w} x {h} x {d} voxels"
    );
    Err(stop(p, &[text.as_bytes()]))
}

fn finer(p: &mut Process, g: &mut VolGeom, n: i32) -> Result<(), Stop> {
    let old = g.clone();
    factor(p, "up", n, [old.width, old.height, old.depth])?;
    let c = add64(-0.5, div64(1.0, f64::from(n.wrapping_mul(2))));
    for s in [&mut g.width, &mut g.height, &mut g.depth] {
        *s = s.wrapping_mul(n);
    }
    for s in [&mut g.xsize, &mut g.ysize, &mut g.zsize] {
        *s = div32(*s, n as f32);
    }
    start_at(p, &old, g, c)
}

fn coarser(p: &mut Process, g: &mut VolGeom, n: i32) -> Result<(), Stop> {
    let old = g.clone();
    let sizes = [old.width, old.height, old.depth];
    factor(p, "down", n, sizes)?;
    if n == 0 {
        return Err(DIVIDED_BY_ZERO);
    }
    let names = ["width", "height", "depth"];
    for (s, name) in sizes.into_iter().zip(names) {
        if s.wrapping_rem(n) != 0 {
            p.put_out(format!("ERROR: MRIdownsampleN: {name}={s}, N={n}\n").as_bytes());
            if p.mode().reproduce() {
                p.note(&FS_1166, "the geometry kept as it was");
                return Ok(());
            }
            p.note(&FS_1166, "an error");
            return Err(Stop::Exit(1));
        }
    }
    let c = add64(-0.5, div64(f64::from(n), 2.0));
    for s in [&mut g.width, &mut g.height, &mut g.depth] {
        *s = s.wrapping_div(n);
    }
    for s in [&mut g.xsize, &mut g.ysize, &mut g.zsize] {
        *s = mul32(*s, n as f32);
    }
    start_at(p, &old, g, c)
}
