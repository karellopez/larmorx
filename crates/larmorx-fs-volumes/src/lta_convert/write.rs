// SPDX-License-Identifier: Apache-2.0
//! `lta_convert`'s outputs (`specs/lta_convert.md` §5), in FreeSurfer's order.

use std::io::Write;

use larmorx_core::defects::FS_1169;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, VolGeom};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add32, div32, mul32, sub32};
use larmorx_fs_core::{Process, Stop};

use super::{CRASHED, Options, Output, inverted, stop};
use crate::text::four_rows;
use crate::transform::{apart, inverse, product};

/// Every output the options name.
pub(super) fn write(p: &mut Process, o: &Options, lta: &mut Lta) -> Result<(), Stop> {
    if let Some(name) = o.output(Output::Lta) {
        write_lta(p, lta, name, o.lta_type)?;
    }
    if o.square_root {
        singular_values(p, lta)?;
    }
    if let Some(name) = o.output(Output::Fsl) {
        let one = copy(p, lta, Some(lta_type::FSLREG_TYPE))?;
        library(p, &one, name, "writeFSL")?;
    }
    if let Some(name) = o.output(Output::Minc) {
        if lta.kind != lta_type::LINEAR_RAS_TO_RAS {
            return Err(super::not_ras(p));
        }
        let mut one = copy(p, lta, None)?;
        one.kind = lta_type::MNI_TRANSFORM_TYPE;
        // (the message names another writer)
        library(p, &one, name, "writeFSL")?;
    }
    if let Some(name) = o.output(Output::Register) {
        let one = copy(p, lta, Some(lta_type::REGISTER_DAT))?;
        library(p, &one, name, "writeREG")?;
    }
    if let Some(name) = o.output(Output::NiftyReg) {
        let back = from_target(p, lta, "writeNIFTYREG")?.ok_or(CRASHED)?;
        text(p, name, "writeNIFTYREG error opening ", &numbers(&back, 7))?;
    }
    if let Some(name) = o.output(Output::Itk) {
        let back = from_target(p, lta, "writeITK")?.ok_or(CRASHED)?;
        text(p, name, "writeITK Error opening ", &itk(&back))?;
    }
    if let Some(name) = o.output(Output::Voxels) {
        let back = from_target(p, lta, "writeVOX")?;
        let v = from_voxels(&lta.xforms[0].src);
        let to_voxels = inverse(p, Some(&v))?;
        let right = product(p, back.as_ref(), Some(&v))?;
        let whole = product(p, to_voxels.as_ref(), Some(&right))?;
        text(p, name, "writeVOX error opening ", &numbers(&whole, 17))?;
    }
    Ok(())
}

/// A copy of the array's transform, its geometries, scale and subject, changed to a type.
fn copy(p: &mut Process, lta: &Lta, kind: Option<i32>) -> Result<Lta, Stop> {
    let mut one = p.lta_alloc(1, None)?;
    let (from, to) = (&lta.xforms[0], &mut one.xforms[0]);
    to.m_l.clone_from(&from.m_l);
    to.src = from.src.clone();
    to.dst = from.dst.clone();
    one.kind = lta.kind;
    one.fscale = lta.fscale;
    one.subject.clone_from(&lta.subject);
    if let Some(kind) = kind {
        p.lta_change_type(&mut one, kind)?;
    }
    Ok(one)
}

/// `VGgetVoxelToRasXform`: a geometry's matrix from voxels to scanner coordinates, its last column
/// computed in single precision.
fn from_voxels(g: &VolGeom) -> Matrix {
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    m.set(4, 4, 1.0);
    for r in 0..3 {
        let mut centre = 0.0;
        for a in 0..3 {
            let v = mul32(g.cosine(a)[r], g.size(a));
            m.set(r as i32 + 1, a as i32 + 1, v);
            centre = add32(centre, mul32(v, div32(g.extent(a) as f32, 2.0)));
        }
        m.set(r as i32 + 1, 4, sub32(g.c[r], centre));
    }
    m
}

/// The matrix from the target's scanner coordinates to the source's; none: FS-1164.
fn from_target(p: &mut Process, lta: &Lta, who: &str) -> Result<Option<Matrix>, Stop> {
    let one = copy(p, lta, Some(lta_type::LINEAR_RAS_TO_RAS))?;
    let back = inverse(p, one.xforms[0].m_l.as_ref())?;
    inverted(p, back, who)
}

/// The file created, or `errno`.
fn create(p: &mut Process, name: &[u8]) -> Option<std::fs::File> {
    match std::fs::File::create(path_of(name)) {
        Ok(f) => Some(f),
        Err(e) => {
            p.errno = errno_of(&e);
            None
        }
    }
}

/// `--outlta`: the array changed to its type, which it keeps, printed into the file.
fn write_lta(p: &mut Process, lta: &mut Lta, name: &[u8], kind: i32) -> Result<(), Stop> {
    p.lta_change_type(lta, kind)?;
    p.put_out(&[b"Writing  LTA to file ", name, b"...\n"].concat());
    let Some(mut file) = create(p, name) else {
        let what = [b"lta_convert: can't create file ", name].concat();
        p.error_exit(codes::BAD_FILE, &what)?;
        return Err(Stop::Exit(1));
    };
    if lta.xforms.iter().any(|lt| lt.m_l.is_none()) {
        return Err(CRASHED);
    }
    let (printed, text, _) = apart(p, |q| q.lta_print(lta));
    printed?;
    // (as FreeSurfer, which does not look at what the system says)
    let _ = file.write_all(&text);
    Ok(())
}

/// `--sqrt`: the singular value decomposition, printed. FS-1169: FreeSurfer's outputs after it
/// get `U` for the transform.
fn singular_values(p: &mut Process, lta: &mut Lta) -> Result<(), Stop> {
    let Some(m) = &mut lta.xforms[0].m_l else {
        return Err(CRASHED);
    };
    let before = m.clone();
    let mut values = Matrix::zeros(m.cols, 1, MATRIX_REAL);
    let v = match p.matrix_svd(m, &mut values, None)? {
        Returned::New(v) => Some(v),
        _ => None,
    };
    for shown in [Some(&*m), Some(&values), v.as_ref(), v.as_ref()] {
        p.matrix_print(Some(false), shown, 5);
    }
    if *m != before {
        if p.mode().reproduce() {
            p.note(
                &FS_1169,
                "the outputs after the .lta get U for the transform",
            );
        } else {
            p.note(&FS_1169, "the outputs keep the transform");
            *m = before;
        }
    }
    Ok(())
}

/// A transform written by FreeSurfer's own writer.
fn library(p: &mut Process, one: &Lta, name: &[u8], who: &str) -> Result<(), Stop> {
    if one.xforms[0].m_l.is_none() {
        // FreeSurfer creates the file and crashes
        drop(create(p, name));
        return Err(CRASHED);
    }
    if p.lta_write(one, name)? != codes::NONE {
        let what = format!("ERROR {who}: cannot create file ");
        return Err(stop(p, &[what.as_bytes(), name]));
    }
    Ok(())
}

/// A file written whole, or the message `opening` with its name.
fn text(p: &mut Process, name: &[u8], opening: &str, text: &[u8]) -> Result<(), Stop> {
    let Some(mut file) = create(p, name) else {
        return Err(stop(p, &[opening.as_bytes(), name]));
    };
    let _ = file.write_all(text);
    Ok(())
}

/// Four rows of numbers with that many digits.
fn numbers(m: &Matrix, digits: usize) -> Vec<u8> {
    four_rows(
        &["%.Dg", "%.Dg", "%.Dg", "%.Dg\n"]
            .join(" ")
            .replace('D', &digits.to_string()),
        m,
    )
}

/// ITK's text of the matrix, x and y the other way (LPS).
fn itk(m: &Matrix) -> Vec<u8> {
    let mut out = b"#Insight Transform File V1.0\n#Transform 0\n\
        Transform: AffineTransform_double_3_3\nParameters:"
        .to_vec();
    let at = |r: i32, c: i32| {
        let v = m.at(r, c);
        if (r == 3) != (c == 3) { -v } else { v }
    };
    let rotation = (1..=3).flat_map(|r| [1, 2, 3].map(|c| at(r, c)));
    let shift = [-m.at(1, 4), -m.at(2, 4), m.at(3, 4)];
    for v in rotation.chain(shift) {
        out.extend_from_slice(&crate::text::floats(" %.17g", &[v]));
    }
    out.extend_from_slice(b"\nFixedParameters: 0 0 0\n");
    out
}
