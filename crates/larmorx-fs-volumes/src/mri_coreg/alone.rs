// SPDX-License-Identifier: Apache-2.0
//! `mri_coreg`'s options that are programs of their own (`specs/mri_coreg.md` §8): a transform's
//! parameters, a transform from them, its rotation alone, its mirror image, the difference between two
//! and the one that two sets of points give.

use larmorx_core::cscan::{is_c_space, sscanf_f64, strtod, strtol10};
use larmorx_core::defects::{FS_1316, FS_1317, FS_1318, FS_1326, FS_1327};
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::pointset::{Point, PointSet};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri};
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::search::matrix_of;
use super::{CRASHED, error, failed, say, tell, written};
use crate::formats::AnyFormat;
use crate::input::{Reader, contents};
use crate::text::doubles;
use crate::transform::{self, Kind, inverse, product};

/// The coordinates a transform is turned to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Between {
    Scanner,
    Voxels,
}

/// A transform's file read, between the coordinates asked for.
pub fn array(p: &mut Process, name: &[u8], between: Between) -> Result<Lta, Stop> {
    let mut lta = transform::read(p, name, Kind::Named, true)?.ok_or(Stop::Exit(1))?;
    let kind = match between {
        Between::Scanner => lta_type::LINEAR_RAS_TO_RAS,
        Between::Voxels => lta_type::LINEAR_VOX_TO_VOX,
    };
    p.lta_change_type(&mut lta, kind)?;
    Ok(lta)
}

fn first(lta: &Lta) -> Option<&Matrix> {
    lta.xforms.first().and_then(|t| t.m_l.as_ref())
}

/// The twelve parameters of a transform's inverse.
fn parameters_of(p: &mut Process, lta: &mut Lta) -> Result<[f64; 12], Stop> {
    p.lta_invert(lta, LtaInto::Itself)?;
    let mut out = [0.0; 12];
    p.tranform_extract_affine_params(first(lta), &mut out)?;
    Ok(out)
}

fn list(values: &[f64]) -> Vec<u8> {
    let mut line: Vec<u8> = values.iter().flat_map(|&v| doubles("%g ", &[v])).collect();
    line.push(b'\n');
    line
}

/// `--mat2par`, `--mat2par-vox`.
pub fn parameters(p: &mut Process, name: &[u8], between: Between) -> Stop {
    let mut work = || {
        let mut lta = array(p, name, between)?;
        let values = parameters_of(p, &mut lta)?;
        p.put_out(&list(&values));
        Ok(0)
    };
    work().map_or_else(|stop| stop, Stop::Exit)
}

/// `--mat2rot reg.lta out.lta`.
pub fn rotation(p: &mut Process, name: &[u8], output: &[u8]) -> Stop {
    let mut work = || {
        let mut lta = transform::read(p, name, Kind::Named, true)?.ok_or(Stop::Exit(1))?;
        p.lta_mat2_rot_mat(&mut lta)?;
        written(p, &lta, output)
    };
    work().map_or_else(|stop| stop, Stop::Exit)
}

/// `--par2mat p1 .. p12 src trg reg.lta`.
pub fn from_parameters(p: &mut Process, o: &Options, words: &[Vec<u8>]) -> Stop {
    let mut work = || {
        let mut values = [0.0; 12];
        for (v, word) in values.iter_mut().zip(words) {
            if let Some(read) = sscanf_f64(word) {
                *v = read;
            } else {
                p.note(&FS_1316, "0");
            }
            p.put_out(&doubles("%f\n", &[*v]));
        }
        let mut reader = Reader::default();
        let mut volume =
            |p: &mut Process, name: &[u8]| reader.read_named(p, name)?.ok_or(Stop::Exit(1));
        let src = volume(p, &words[12])?;
        let dst = volume(p, &words[13])?;
        let m = matrix_of(p, &values)?;
        let back = in_place_inverse(p, m)?;
        let kind = lta_type::LINEAR_RAS_TO_RAS;
        let mut lta = p.lta_create(Some(&src), Some(&dst), Some(&back), kind)?;
        lta.subject = subject(o);
        written(p, &lta, &words[14])
    };
    work().map_or_else(|stop| stop, Stop::Exit)
}

/// The subject's name that a transform's file holds.
pub fn subject(o: &Options) -> Vec<u8> {
    let mut name = o.subject.clone().unwrap_or(b"unknown".to_vec());
    name.truncate(1023);
    name
}

/// `MatrixInverse(m, m)`: a matrix without an inverse keeps what the attempt left in it.
pub fn in_place_inverse(p: &mut Process, m: Matrix) -> Result<Matrix, Stop> {
    let mut out = m.clone();
    p.matrix_inverse(Some(&m), Some(&mut out))?;
    Ok(out)
}

/// `--lrrev reg.lta out.lta`: the transform of the image whose left and right voxels changed places.
pub fn reversed(p: &mut Process, name: &[u8], output: &[u8]) -> Stop {
    let mut work = || {
        let mut lta = transform::read(p, name, Kind::Named, true)?.ok_or(Stop::Exit(1))?;
        let kind = lta.kind;
        p.lta_change_type(&mut lta, lta_type::LINEAR_RAS_TO_RAS)?;
        let back = inverse(p, first(&lta))?.ok_or(Stop::Exit(1))?;
        let Some(mut src) = lta.xforms.first().map(|t| t.src.clone()) else {
            return Err(Stop::Exit(1));
        };
        src.ras_good_flag = src.valid;
        let to_scanner = p.vox2ras_scanner(&src, 0, false)?;
        let to_voxels = inverse(p, Some(&to_scanner))?;
        // (a matrix that is not there ends the program, after the library's message)
        let times = |p: &mut Process, a: Option<&Matrix>, b: &Matrix| match p.matrix_multiply(
            a,
            Some(b),
            None,
        )? {
            Returned::New(m) => Ok(m),
            _ => Err(Stop::Exit(1)),
        };
        let m = times(p, to_voxels.as_ref(), &back)?;
        let mut letters = [0u8; 4];
        p.dircos_to_orientation_string(&src, &mut letters);
        let shown = [b"Orientation ", &letters[..3], b"\n"].concat();
        p.put_out(&shown);
        let axis = letters[..3].iter().rposition(|c| b"LR".contains(c));
        let n = axis.map_or(0, |k| [src.width, src.height, src.depth][k]);
        let k = axis.map_or(0, |k| k as i32 + 1);
        p.put_out(format!("k={k} ndim={n}\n").as_bytes());
        if k == 0 {
            p.note(&FS_1318, "an error");
            return Err(failed(p, "ERROR: the volume has no left-right axis"));
        }
        let mut at = Matrix::zeros(4, 1, MATRIX_REAL);
        (1..=4).for_each(|r| at.set(r, 1, m.at(r, 4)));
        at.set(k, 1, (n - 1) as f32 - at.at(k, 1));
        let shift = times(p, Some(&to_scanner), &at)?;
        let mut values = parameters_of(p, &mut lta)?;
        p.put_out(b"Input Parameters: ");
        p.put_out(&list(&values));
        values[0] = f64::from(shift.at(1, 1));
        [4, 5, 9, 10].iter().for_each(|&k| values[k] = -values[k]);
        p.put_out(b"New Parameters:   ");
        p.put_out(&list(&values));
        let m = matrix_of(p, &values)?;
        if let Some(t) = lta.xforms.first_mut() {
            t.m_l = Some(m);
        }
        p.lta_invert(&mut lta, LtaInto::Itself)?;
        p.lta_change_type(&mut lta, kind)?;
        written(p, &lta, output)
    };
    work().map_or_else(|stop| stop, Stop::Exit)
}

/// `--rms radius file reg1 reg2`: the distance between two registrations, by Jenkinson's formula.
pub fn difference(p: &mut Process, words: &[Vec<u8>]) -> Result<i32, Stop> {
    if words[0].first().is_some_and(u8::is_ascii_alphabetic) {
        say(p, "ERROR: first arg to --rms must be the radius");
        return Ok(1);
    }
    let radius = sscanf_f64(&words[0]).unwrap_or_else(|| {
        p.note(&FS_1316, "0");
        0.0
    });
    if radius <= 0.0 {
        p.put_out(&doubles("ERROR: radius is %f, must be > 0\n", &[radius]));
        return Ok(1);
    }
    let crash = |p: &mut Process, what: &str| {
        if tell(p, &FS_1317, "FreeSurfer's crash", "an error") {
            CRASHED
        } else {
            failed(p, what)
        }
    };
    let mut both = Vec::new();
    for k in [2, 3] {
        let Some(name) = words.get(k) else {
            return Err(crash(p, "ERROR: --rms needs two registrations"));
        };
        let mut lta = transform::read(p, name, Kind::Named, true)?.ok_or(Stop::Exit(1))?;
        p.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
        both.push(lta);
    }
    let [Some(a), Some(b)] = [&both[0], &both[1]].map(first) else {
        return Err(crash(p, "ERROR: a registration without a matrix"));
    };
    let rms = p.rms_reg_diff_mj(a, b, radius)?;
    if words[1] != b"nofile" {
        let Ok(mut file) = CFile::open(&words[1], b"w") else {
            return Err(crash(
                p,
                "ERROR: could not open the file for the difference",
            ));
        };
        file.write_bytes(&doubles("%20.10f\n", &[rms]));
        let _ = file.close();
    }
    p.put_out(&doubles("rms %20.10f\n", &[rms]));
    Ok(0)
}

/// The points of a pair file: on each line up to the first empty one `n sx sy sz m tx ty tz`.
fn pairs(p: &mut Process, name: &[u8]) -> Result<[Vec<[f64; 3]>; 2], Stop> {
    let text = match contents(name) {
        Ok(text) => text,
        Err(e) => {
            let head = format!("ReadSTVPairFile(): {} ", strerror(e));
            return Err(error(p, &[head.as_bytes(), name]));
        }
    };
    let mut out = [Vec::new(), Vec::new()];
    let mut line_of: [Option<f64>; 8] = [None; 8];
    for line in text.split_inclusive(|&c| c == b'\n') {
        if line.iter().all(|&c| is_c_space(c)) {
            break;
        }
        let mut rest = line;
        for (k, to) in line_of.iter_mut().enumerate() {
            let (v, used) = if k % 4 == 0 {
                let (v, used) = strtol10(rest);
                (v as f64, used)
            } else {
                strtod(rest)
            };
            if used == 0 {
                break;
            }
            *to = Some(v);
            rest = &rest[used..];
        }
        if line_of.iter().any(Option::is_none) {
            p.note(&FS_1326, "0");
        }
        for (side, points) in out.iter_mut().enumerate() {
            points.push([1, 2, 3].map(|k| line_of[4 * side + k].unwrap_or_default()));
        }
    }
    Ok(out)
}

/// `--landmarks sxyz txyz coords mov targ outlta [pointset]`: the transform that brings the first
/// points nearest to the second ones.
pub fn landmarks(
    p: &mut Process,
    o: &Options,
    words: &[Vec<u8>],
    plane: bool,
) -> Result<i32, Stop> {
    let header = |p: &mut Process, k: usize| -> Result<Mri, Stop> {
        p.read_header(&words[k], ftype::UNKNOWN)?
            .ok_or(Stop::Exit(1))
    };
    let (src, dst) = (header(p, 3)?, header(p, 4)?);
    let kind = match &words[2][..] {
        b"RAS" => lta_type::LINEAR_RAS_TO_RAS,
        b"VOX" => lta_type::LINEAR_VOX_TO_VOX,
        b"TKR" => lta_type::REGISTER_DAT,
        other => {
            let what = b"ERROR: unrecognized coord type name ";
            let more = b"\n   Expecting RAS, VOX, or TKR";
            return Err(error(p, &[what, other, more]));
        }
    };
    let [from, to] = if words[1] == b"stvp" {
        pairs(p, &words[0])?
    } else {
        if words[..2].iter().any(|w| w.starts_with(b"json")) {
            let what = b"ERROR: reglandmarks only accepts stvp files right now";
            return Err(error(p, &[what]));
        }
        let mut read = |k: usize| -> Result<Vec<[f64; 3]>, Stop> {
            let set = p.load_fs_point_set(&words[k])?;
            Ok(set.points.iter().map(|q| [q.x, q.y, q.z]).collect())
        };
        let both = [read(0)?, read(1)?];
        let [a, b] = [&both[0], &both[1]].map(Vec::len);
        if a != b {
            let what = format!("ERROR: RegLandmarks::ReadJsonPair(): dim mismatch {a} {b}");
            return Err(error(p, &[what.as_bytes()]));
        }
        both
    };
    let m = fitted(p, &from, &to, plane)?;
    let Some(m) = m else {
        if p.mode().reproduce() {
            p.note(&FS_1327, "FreeSurfer's end");
            return match kind {
                lta_type::LINEAR_RAS_TO_RAS => {
                    let _ = CFile::open(&words[5], b"w").map(CFile::close);
                    Err(CRASHED)
                }
                lta_type::REGISTER_DAT => inverse(p, None).map(|_| 252),
                _ => {
                    let made = p.lta_create(Some(&src), Some(&dst), None, kind)?;
                    p.lta_change_type(&mut { made }, lta_type::LINEAR_RAS_TO_RAS)?;
                    Err(CRASHED)
                }
            };
        }
        p.note(&FS_1327, "an error");
        let what = "ERROR: the landmarks do not determine a transform";
        return Err(failed(p, what));
    };
    let m = if kind == lta_type::REGISTER_DAT {
        in_place_inverse(p, m)?
    } else {
        m
    };
    let mut lta = p.lta_create(Some(&src), Some(&dst), Some(&m), kind)?;
    p.lta_change_type(&mut lta, lta_type::LINEAR_RAS_TO_RAS)?;
    lta.subject = subject(o);
    let status = written(p, &lta, &words[5])?;
    if words.len() == 7 {
        let mut set = PointSet::default();
        for at in &from {
            let mut v = Matrix::zeros(4, 1, MATRIX_REAL);
            (1..).zip(at).for_each(|(r, &x)| v.set(r, 1, narrow(x)));
            v.set(4, 1, 1.0);
            let q = product(p, first(&lta), Some(&v))?;
            let [x, y, z] = [1, 2, 3].map(|r| f64::from(q.at(r, 1)));
            set.add(Point::new(x, y, z, 1.0));
        }
        set.save(&words[6]);
    }
    Ok(status)
}

/// The least-squares map of points onto others, in single precision; none when they do not determine
/// it.
fn fitted(
    p: &mut Process,
    from: &[[f64; 3]],
    to: &[[f64; 3]],
    plane: bool,
) -> Result<Option<Matrix>, Stop> {
    let axes = if plane { 2 } else { 3 };
    let n = from.len() as i32;
    let (mut x, mut y) = (
        Matrix::zeros(n, axes + 1, MATRIX_REAL),
        Matrix::zeros(n, axes, MATRIX_REAL),
    );
    for (r, (a, b)) in (1..).zip(from.iter().zip(to)) {
        for k in 0..axes {
            x.set(r, k + 1, narrow(a[k as usize]));
            y.set(r, k + 1, narrow(b[k as usize]));
        }
        x.set(r, axes + 1, 1.0);
    }
    let new = |m| match m {
        Returned::New(m) => Some(m),
        _ => None,
    };
    let Some(scaled) = new(p.matrix_normalize_col(&x, None, None)?) else {
        return Ok(None);
    };
    let condition = p.matrix_ns_condition_number(&scaled)?;
    p.put_out(&doubles("normalized condition = %g\n", &[condition.into()]));
    let turned = new(p.matrix_transpose(&x, None)?);
    let square = new(p.matrix_multiply(turned.as_ref(), Some(&x), None)?);
    let Some(back) = inverse(p, square.as_ref())? else {
        return Ok(None);
    };
    let half = new(p.matrix_multiply(Some(&back), turned.as_ref(), None)?);
    let Some(beta) = new(p.matrix_multiply(half.as_ref(), Some(&y), None)?) else {
        return Ok(None);
    };
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    for r in 1..=axes {
        for c in 1..=axes {
            m.set(r, c, beta.at(c, r));
        }
        m.set(r, 4, beta.at(axes + 1, r));
    }
    if plane {
        m.set(3, 3, 1.0);
    }
    m.set(4, 4, 1.0);
    Ok(Some(m))
}
