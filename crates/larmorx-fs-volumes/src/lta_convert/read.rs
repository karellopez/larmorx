// SPDX-License-Identifier: Apache-2.0
//! `lta_convert`'s inputs (`specs/lta_convert.md` §2): each file as one transform from scanner
//! coordinates to scanner coordinates, with the geometry of its two volumes.

use larmorx_core::defects::{Defect, FS_1161, FS_1162, FS_1163, FS_1165};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, VolGeom};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::itk::{self, Trouble};
use super::{CRASHED, Input, Options, inverted, stop};
use crate::cxx::Stream;
use crate::input::read_geometry;
use crate::transform::{self, Kind, inverse, product};

/// The transform the options name.
pub(super) fn read(p: &mut Process, o: &Options) -> Result<Lta, Stop> {
    let name = &o.input_name[..];
    match o.input {
        None => {
            p.error_exit(codes::BAD_FILE, b"lta_convert: can't read input file ")?;
            Err(Stop::Exit(1))
        }
        Some(Input::Lta) => lta(p, name, o),
        Some(Input::Fsl) => typed(p, name, o, Kind::Fsl, "readFSL"),
        Some(Input::Register) => typed(p, name, o, Kind::RegisterDat, "readREG"),
        Some(Input::Minc) => minc(p, name, o),
        Some(Input::NiftyReg) => niftyreg(p, name, o),
        Some(Input::Itk) => itk(p, name, o),
        Some(Input::Voxels) => voxels(p, name, o),
    }
}

/// The header of the source's or the target's volume; its reader's message with the reader's
/// name `who` when there is none.
fn header(p: &mut Process, name: &[u8], who: &str, side: &str) -> Result<VolGeom, Stop> {
    match read_geometry(p, name, ftype::UNKNOWN)? {
        Some(m) => Ok(m.geom),
        None => {
            let what = format!("ERROR {who}: cannot read {side} MRI");
            Err(stop(p, &[what.as_bytes(), name]))
        }
    }
}

/// Both volumes' headers.
fn headers(p: &mut Process, o: &Options, who: &str) -> Result<[VolGeom; 2], Stop> {
    let src = header(p, &o.src.volume, who, "src")?;
    Ok([src, header(p, &o.trg.volume, who, "trg")?])
}

/// Both geometries of the transform taken from the volumes.
fn set_geometries(p: &mut Process, lta: &mut Lta, [src, trg]: &[VolGeom; 2]) {
    for lt in &mut lta.xforms {
        p.get_vol_geom(src, &mut lt.src);
        p.get_vol_geom(trg, &mut lt.dst);
    }
}

/// A new array of one transform with the matrix (none: FS-1164) and the volumes' geometries.
fn array(p: &mut Process, matrix: Option<Matrix>, volumes: &[VolGeom; 2]) -> Result<Lta, Stop> {
    let mut lta = p.lta_alloc(1, None)?;
    lta.kind = lta_type::LINEAR_RAS_TO_RAS;
    let lt = &mut lta.xforms[0];
    lt.sigma = 1.0;
    (lt.x0, lt.y0, lt.z0) = (0.0, 0.0, 0.0);
    lt.m_l = matrix;
    set_geometries(p, &mut lta, volumes);
    Ok(lta)
}

fn matrix(rows: &[[f32; 4]; 4]) -> Matrix {
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    for (r, row) in (1..).zip(rows) {
        for (c, &v) in (1..).zip(row) {
            m.set(r, c, v);
        }
    }
    m
}

/// §2.1: an `.lta`, or what its name says.
fn lta(p: &mut Process, name: &[u8], o: &Options) -> Result<Lta, Stop> {
    const WHO: &str = "readLTA";
    let Some(mut lta) = transform::read(p, name, Kind::Named, true)? else {
        return Err(stop(p, &[b"ERROR readLTA: cannot read ", name]));
    };
    if lta.kind != lta_type::LINEAR_RAS_TO_RAS {
        p.lta_change_type(&mut lta, lta_type::LINEAR_RAS_TO_RAS)?;
        if lta.kind != lta_type::LINEAR_RAS_TO_RAS {
            let what = b"ERROR readLTA: cannot change type to RAS_TO_RAS.";
            return Err(stop(p, &[what]));
        }
    }
    let src = &o.src.volume;
    let given = if src.is_empty() {
        None
    } else {
        Some(header(p, src, WHO, "src")?)
    };
    let trg = &o.trg.volume;
    let wanted = if trg.is_empty() {
        None
    } else {
        // (its message names another reader)
        Some(header(p, trg, "readFSL", "trg")?)
    };
    if lta.xforms.is_empty() {
        return Err(no_transform(p, name, WHO));
    }
    let lt = &mut lta.xforms[0];
    if let Some(g) = given {
        p.vg_assign(&mut lt.src, &g);
        lt.src.valid = 1;
    }
    if let Some(g) = wanted {
        p.vg_assign(&mut lt.dst, &g);
        lt.dst.valid = 1;
    }
    Ok(lta)
}

/// FS-1165: a file that gives no transform.
fn no_transform(p: &mut Process, name: &[u8], who: &str) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_1165, "FreeSurfer's crash (status 139)");
        return CRASHED;
    }
    p.note(&FS_1165, "an error");
    let what = format!("ERROR {who}: cannot read ");
    stop(p, &[what.as_bytes(), name])
}

/// §2.2: an FSL matrix or a `register.dat`.
fn typed(p: &mut Process, name: &[u8], o: &Options, kind: Kind, who: &str) -> Result<Lta, Stop> {
    let read = transform::read(p, name, kind, true)?;
    if read.is_none() && p.mode().fix() {
        return Err(no_transform(p, name, who));
    }
    let volumes = headers(p, o, who)?;
    let Some(mut lta) = read else {
        return Err(no_transform(p, name, who));
    };
    set_geometries(p, &mut lta, &volumes);
    p.lta_change_type(&mut lta, lta_type::LINEAR_RAS_TO_RAS)?;
    Ok(lta)
}

/// §2.3: an `.xfm`.
fn minc(p: &mut Process, name: &[u8], o: &Options) -> Result<Lta, Stop> {
    let Some(mut lta) = transform::read(p, name, Kind::Minc, true)? else {
        p.error_exit(codes::BAD_FILE, &[b"can't read input file ", name].concat())?;
        return Err(Stop::Exit(1));
    };
    let volumes = headers(p, o, "readMNI")?;
    set_geometries(p, &mut lta, &volumes);
    Ok(lta)
}

/// Rows of numbers read until the file's end was met, into the columns named: whether every number
/// asked for was read (one that was not keeps its column's number of the row before).
fn rows(
    p: &mut Process,
    text: &[u8],
    m: &mut [[f32; 4]; 4],
    count: usize,
    columns: &[usize],
) -> bool {
    let mut stream = Stream::new(text);
    let (mut numbers, mut whole) = ([0.0; 4], true);
    for row in m.iter_mut().take(count) {
        if stream.ended() {
            break;
        }
        for (v, &c) in numbers.iter_mut().zip(columns) {
            whole &= stream.float(v);
            row[c] = *v;
        }
    }
    p.errno = stream.errno().unwrap_or(p.errno);
    whole
}

/// FS-1163 of [`rows`]: an error, or FreeSurfer's numbers.
fn all_read(p: &mut Process, whole: bool, who: &str, name: &[u8]) -> Result<(), Stop> {
    if whole {
        return Ok(());
    }
    if p.mode().fix() {
        p.note(&FS_1163, "an error");
        let head = format!("ERROR {who}: cannot read ");
        let tail = b": a number is missing or is not a number";
        return Err(stop(p, &[head.as_bytes(), name, tail]));
    }
    p.note(
        &FS_1163,
        "a number not read is its column's of the row before (0 in the first row)",
    );
    Ok(())
}

const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// §2.4: NiftyReg's matrix, from the target's coordinates to the source's.
fn niftyreg(p: &mut Process, name: &[u8], o: &Options) -> Result<Lta, Stop> {
    const WHO: &str = "readNIFTYREG";
    let Ok(text) = transform::read_now(p, name) else {
        return Err(stop(p, &[b"readNIFTYREG Error opening ", name]));
    };
    let mut m = IDENTITY;
    let whole = if o.flat {
        rows(p, &text, &mut m, 2, &[0, 1, 3])
    } else {
        rows(p, &text, &mut m, 4, &[0, 1, 2, 3])
    };
    all_read(p, whole, WHO, name)?;
    let matrix = inverse(p, Some(&matrix(&m)))?;
    let matrix = inverted(p, matrix, WHO)?;
    let volumes = headers(p, o, WHO)?;
    array(p, matrix, &volumes)
}

/// §2.6: the matrix between the source's voxels.
fn voxels(p: &mut Process, name: &[u8], o: &Options) -> Result<Lta, Stop> {
    const WHO: &str = "readVOX";
    let volumes = headers(p, o, WHO)?;
    let Ok(text) = transform::read_now(p, name) else {
        return Err(stop(p, &[b"readVOX error opening ", name]));
    };
    let mut m = [[0.0; 4]; 4];
    let whole = rows(p, &text, &mut m, 4, &[0, 1, 2, 3]);
    all_read(p, whole, WHO, name)?;
    // (the array's own matrix, the identity, stays where there is no inverse)
    let mut lta = array(p, Some(matrix(&IDENTITY)), &volumes)?;
    let v = p.vg_i_to_r(&lta.xforms[0].src)?;
    let back = inverse(p, Some(&v))?;
    let right = product(p, Some(&matrix(&m)), back.as_ref())?;
    let whole = product(p, Some(&v), Some(&right))?;
    let into = lta.xforms[0].m_l.as_mut();
    if matches!(
        p.matrix_inverse(Some(&whole), into)?,
        larmorx_fs_core::maths::Returned::Nothing
    ) {
        inverted(p, None, WHO)?;
    }
    Ok(lta)
}

/// §2.5: ITK's text.
fn itk(p: &mut Process, name: &[u8], o: &Options) -> Result<Lta, Stop> {
    const WHO: &str = "readITK";
    let volume = |p: &mut Process, side: &str, name: &[u8]| {
        let read = read_geometry(p, name, ftype::UNKNOWN)?;
        read.map(|m| m.geom).ok_or_else(|| {
            let what = format!("ERROR readITK: cannot read {side} MRI ");
            stop(p, &[what.as_bytes(), name])
        })
    };
    let volumes = [
        volume(p, "src", &o.src.volume)?,
        volume(p, "trg", &o.trg.volume)?,
    ];
    let sizes = |axis: usize| volumes.each_ref().map(|g| g.extent(axis));
    let deep = |g: &VolGeom| (0..3).all(|a| g.extent(a) > 1);
    let mut plane = None;
    if !volumes.iter().any(deep) {
        let Some(flat) = (0..3).find(|&a| sizes(a) == [1, 1]) else {
            let what = b"ERROR readITK: 2D images but plane does not agree. ";
            return Err(stop(p, &[what, &o.trg.volume]));
        };
        plane = Some([[1, 2], [0, 2], [0, 1]][flat]);
    }
    let Ok(text) = transform::read_now(p, name) else {
        return Err(stop(p, &[b"ERROR readITK:  opening ", name]));
    };
    let (theirs, ours) = (
        itk::parse(&text, plane, true),
        itk::parse(&text, plane, false),
    );
    let mut note = |defect: &'static Defect, fix: &str, reproduce: &str| {
        let fixed = p.mode().fix();
        p.note(defect, if fixed { fix } else { reproduce });
    };
    let same = theirs == ours;
    match &ours.end {
        Err(Trouble::NoNumber(_)) => note(&FS_1162, "an error", "an error: FreeSurfer never ends"),
        Err(Trouble::Missing(_)) => note(&FS_1163, "an error", "the numbers read before it kept"),
        _ if !same => note(
            &FS_1161,
            "the reading ends with the file's last section",
            "the last word is read again at the end of the file",
        ),
        _ => {}
    }
    let read = if p.mode().fix() { ours } else { theirs };
    p.errno = read.errno.unwrap_or(p.errno);
    p.put_out(&read.said);
    let m = match read.end {
        Ok(m) => m,
        Err(Trouble::Said) => return Err(Stop::Exit(1)),
        Err(Trouble::NoNumber(section) | Trouble::Missing(section)) => {
            let what = match read.end {
                Err(Trouble::Missing(_)) => "is missing",
                _ => "is not a number (or beyond a float's range)",
            };
            let tail = format!(": a number of {section} {what}");
            let head = b"ERROR readITK: cannot read ";
            return Err(stop(p, &[head, name, tail.as_bytes()]));
        }
    };
    let matrix = inverse(p, Some(&matrix(&m)))?;
    let matrix = inverted(p, matrix, WHO)?;
    array(p, matrix, &volumes)
}
