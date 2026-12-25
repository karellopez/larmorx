// SPDX-License-Identifier: Apache-2.0
//! The space in the middle of the inputs (`specs/mri_robust_template.md` §4.2, §4.4): the mean of the
//! transforms that lead to it, and the grid of the template in it.

use larmorx_core::math::acos;
use larmorx_core::vnl_fixed::{det3, inverse3};
use larmorx_core::vnl_matrix::{VnlMatrix, matlab_print_long};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::Input;
use crate::robust::images::covering;
use crate::robust::matrices::{
    IDENTITY, M4, applied, block, complain, of_matrix, polar, product, say, short,
};
use crate::robust::models::Quaternion;
use larmorx_core::math::Libm;

type M3 = [[f64; 3]; 3];

fn three(m: &VnlMatrix) -> M3 {
    std::array::from_fn(|r| std::array::from_fn(|c| m.at(r, c)))
}

fn vnl(m: &M3) -> VnlMatrix {
    VnlMatrix {
        rows: 3,
        cols: 3,
        data: m.iter().flatten().copied().collect(),
    }
}

/// A transform of a linear map and a translation.
fn whole(m: &M3, t: [f64; 3]) -> M4 {
    let mut to = IDENTITY;
    for r in 0..3 {
        to[r][..3].copy_from_slice(&m[r]);
        to[r][3] = t[r];
    }
    to
}

/// A rotation matrix as an axis times its angle.
fn turn_of(m: &M3) -> [f64; 3] {
    let q = Quaternion::of_matrix(m);
    let length = (q.a * q.a + q.b * q.b + q.c * q.c + q.d * q.d).sqrt();
    let angle = 2.0 * acos(q.a / length);
    let axis = [q.b, q.c, q.d];
    let size = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if size == 0.0 {
        return [0.0; 3];
    }
    axis.map(|v| v / size * angle)
}

/// The mean of the inputs' maps from the target to each of them (the target's own is no map).
pub(super) fn mean_of(
    p: &mut Process,
    maps: &[M4],
    affine: bool,
    threshold: f64,
) -> Result<M4, Stop> {
    let n = maps.len() as f64 + 1.0;
    let mut t = [0f64; 3];
    for m in maps {
        (0..3).for_each(|r| t[r] += m[r][3]);
    }
    let t = t.map(|v| v * (1.0 / n));
    let linear = if affine {
        let all: Vec<VnlMatrix> = std::iter::once(VnlMatrix::identity(3))
            .chain(maps.iter().map(block))
            .collect();
        three(&super::logm::geometric_mean(p, &all)?)
    } else {
        let mut most = 0f64;
        for m in maps {
            let r = block(m);
            let off = r
                .mul(&r.transpose())
                .sub(&VnlMatrix::identity(3))
                .fro_norm();
            most = if off > most { off } else { most };
        }
        say(
            p,
            &format!(
                "Input rotation's max deviation from rotation is: {}",
                short(most)
            ),
        );
        if most > threshold {
            complain(p, " MyMatrix::RotationMean input(s) not rotation");
            let threshold = short(threshold);
            say(
                p,
                &format!(
                    " The threshold is: {threshold}. This can be adjusted using --frobnorm-thresh <>."
                ),
            );
            return Err(Stop::Exit(1));
        }
        let mut turn = [0f64; 3];
        for m in maps {
            let v = turn_of(&three(&block(m)));
            (0..3).for_each(|k| turn[k] += v[k]);
        }
        let turn = turn.map(|v| v / n);
        Quaternion::of_vector(turn, &Libm::quiet(p.mode())).matrix()
    };
    Ok(whole(&linear, t))
}

/// The direction cosines of an image as the columns of a matrix.
fn cosines(m: &Mri) -> M3 {
    let g = &m.geom;
    let columns = [g.x, g.y, g.z];
    std::array::from_fn(|r| std::array::from_fn(|c| f64::from(columns[c][r])))
}

/// The template's grid (`createTemplateGeo`): its header, the centre still the inputs' mean centre.
pub(super) fn grid(p: &mut Process, inputs: &[Input]) -> Result<Mri, Stop> {
    let smallest = |m: &Mri| {
        let g = &m.geom;
        let mut side = g.xsize.abs().min(g.ysize.abs());
        if g.depth > 1 {
            side = side.min(g.zsize.abs());
        }
        side
    };
    let size = inputs
        .iter()
        .map(|i| smallest(&i.image))
        .fold(0f32, |a, b| if b > a { b } else { a });
    let mut extent = [0; 3];
    for i in inputs {
        let of = covering(p, &i.image, size);
        (0..3).for_each(|k| extent[k] = extent[k].max(of[k]));
    }
    let flat = inputs.iter().filter(|i| i.image.geom.depth == 1).count();
    if flat != 0 && flat != inputs.len() {
        let what = " ERROR (createTemplateGeo) : mixing 2d and 3d input images not possible!";
        complain(p, what);
        return Err(Stop::Exit(1));
    }
    let first = cosines(&inputs[0].image);
    let mut same = true;
    for i in &inputs[1..] {
        let other = cosines(&i.image);
        for r in 0..3 {
            for c in 0..3 {
                if (first[r][c] - other[r][c]).abs() > 1e-9 {
                    same = false;
                    say(p, " Cosines of input transforms not identical !");
                }
            }
        }
    }
    let axes = if same { first } else { mean_axes(p, inputs)? };
    let mut centre = [0f64; 3];
    for i in inputs {
        (0..3).for_each(|k| centre[k] += f64::from(i.image.geom.c[k]));
    }
    let [w, h, d] = extent;
    let mut to = p.mri_alloc_header(w, h, d, types::UCHAR, 1)?;
    (to.geom.xsize, to.geom.ysize, to.geom.zsize) = (size, size, size);
    let column = |c: usize| [0, 1, 2].map(|r: usize| axes[r][c] as f32);
    (to.geom.x, to.geom.y, to.geom.z) = (column(0), column(1), column(2));
    to.geom.c = centre.map(|v| (v / inputs.len() as f64) as f32);
    to.geom.ras_good_flag = 1;
    to.geom.valid = 1;
    p.reinit_cache(&mut to.geom)?;
    Ok(to)
}

/// The mean of the inputs' axes, each input's turned to the first's order.
fn mean_axes(p: &mut Process, inputs: &[Input]) -> Result<M3, Stop> {
    let first = cosines(&inputs[0].image);
    let back = vnl(&inverse3(&first));
    let mut sum = first;
    for i in &inputs[1..] {
        let other = cosines(&i.image);
        let by = three(&back.mul(&vnl(&other)));
        // which axis of the input follows each axis of the first
        let mut order = [(0usize, 1f64); 3];
        for (r, to) in order.iter_mut().enumerate() {
            let v = [0, 1, 2].map(|c: usize| by[r][c].abs());
            let mut c = 0;
            if v[1] > v[c] {
                c = 1;
            }
            if v[2] > v[c] {
                c = 2;
            }
            *to = (c, if by[r][c] < 0.0 { -1.0 } else { 1.0 });
        }
        let places = order.map(|(c, sign)| (c as i32 + 1) * sign as i32);
        let [x, y, z] = places;
        if (x * y * z).abs() != 6 {
            say(p, "WARNING: reorder not clear ...");
            p.put_out((matlab_print_long(&vnl(&by), "v2v") + "\n").as_bytes());
            say(p, &format!(" xd: {x} yd: {y} zd: {z}"));
            let det = det3(&by);
            if det < 0.0 {
                say(p, &format!("ERROR: vox2vox det: {} < 0", short(det)));
                say(
                    p,
                    "Something might be wrong with one of the inputs' orientation",
                );
                say(p, "");
                return Err(Stop::Exit(1));
            }
        }
        for r in 0..3 {
            for (k, (c, sign)) in order.iter().enumerate() {
                sum[r][k] += sign * other[r][*c];
            }
        }
    }
    let n = inputs.len() as f64;
    let mean = sum.map(|r| r.map(|v| v / n));
    let (turn, _) = polar(p, &vnl(&mean))?;
    Ok(three(&turn))
}

/// A transform into the mean space made a rigid one again.
pub(super) fn rigid(p: &mut Process, m: &M4, j: usize) -> Result<M4, Stop> {
    let a = block(m);
    let (r, s) = polar(p, &a)?;
    if (0..3).any(|k| s.at(k, k) < 0.0) {
        p.error_exit(
            codes::OUT_OF_BOUNDS,
            b"Internal Error:  produced reflection.\n",
        )?;
    }
    let off = s.sub(&VnlMatrix::identity(3)).fro_norm();
    if off > 0.0001 {
        let text = [
            format!("Internal Error for tp {j} -> template"),
            format!(" Rotation should not scale ( {} )", short(off)),
            " Debug Info: ".to_string(),
            matlab_print_long(&a, "A"),
            matlab_print_long(&r, "R"),
            matlab_print_long(&s, "S"),
            " Make sure input voxel sizes are identical for all images!".to_string(),
        ];
        complain(p, &text.join("\n"));
        p.error_exit(
            codes::OUT_OF_BOUNDS,
            b"Internal Error: Rotation should not scale.\n",
        )?;
    }
    let err = r.sub(&a).fro_norm();
    say(p, &format!("   mapping back to rot, err = {}", short(err)));
    Ok(whole(&three(&r), [m[0][3], m[1][3], m[2][3]]))
}

/// A map of voxels as one of the coordinates of two images: FreeSurfer's matrices of the grids and their
/// inverses, in single precision, and products in double.
pub(super) fn of_coordinates(p: &mut Process, m: &M4, from: &Mri, to: &Mri) -> Result<M4, Stop> {
    let out = p.extract_i_to_r(&to.geom)?;
    let into = p.extract_r_to_i(&from.geom)?.ok_or(Stop::Exit(1))?;
    Ok(product(&product(&of_matrix(&out), m), &of_matrix(&into)))
}

/// ... and the other way.
pub(super) fn of_voxels(p: &mut Process, m: &M4, from: &Mri, to: &Mri) -> Result<M4, Stop> {
    let out = p.extract_r_to_i(&to.geom)?.ok_or(Stop::Exit(1))?;
    let into = p.extract_i_to_r(&from.geom)?;
    let first = product(&of_matrix(&out), m);
    Ok(product(&first, &of_matrix(&into)))
}

/// Where a point of an image's voxels goes.
pub(super) fn point(p: &mut Process, m: &M4, image: &Mri, at: [f64; 3]) -> Result<[f64; 3], Stop> {
    let to_ras = of_matrix(&p.extract_i_to_r(&image.geom)?);
    let [x, y, z] = at;
    let [x, y, z, _] = applied(m, &applied(&to_ras, &[x, y, z, 1.0]));
    Ok([x, y, z])
}
