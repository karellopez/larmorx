// SPDX-License-Identifier: Apache-2.0
//! Part 5's commands of the open fs.io probe (`mvm`, `mmv`, `mck`, `mip`, `mlw`, `mfw`, `mlr`,
//! `mfr`, `mrc`) and their encodings (the probe's README, "Commands of
//! part 5").

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::MatData;
use larmorx_fs_core::maths::matrix::{MATRIX_COMPLEX, Matrix};
use larmorx_fs_core::{Process, Stop};

use super::part2::{fbits, getmat};
use super::{Line, bad, hexbytes, spit, strtoll};

/// A matrix to write: `m<rows>/<cols>/<bits>...` (real) or `c<rows>/<cols>/<re>/<im>...`.
fn getanymat(p: &mut Process, t: &str) -> Result<Option<Matrix>, Stop> {
    let Some(body) = t.strip_prefix('c') else {
        return getmat(p, t);
    };
    let q: Vec<&str> = body.split('/').collect();
    if q.len() < 2 {
        return Err(bad(p, "matrix size"));
    }
    let (r, c) = (strtoll(q[0]) as i32, strtoll(q[1]) as i32);
    if r < 1 || c < 1 || q.len() as i64 != 2 + 2 * i64::from(r) * i64::from(c) {
        return Err(bad(p, "matrix elements"));
    }
    let mut m = Matrix::zeros(r, c, MATRIX_COMPLEX);
    let mut k = 2;
    for i in 1..=r {
        for j in 1..=c {
            m.set_pair(i, j, fbits(q[k]), fbits(q[k + 1]));
            k += 2;
        }
    }
    Ok(Some(m))
}

/// A written file's bytes (`nofile` when it is not a regular file); `o.mat` removed afterwards.
fn putwritten(l: &mut Line, f: &[u8]) {
    let path = path_of(f);
    match std::fs::metadata(&path) {
        Ok(m) if m.is_file() => {
            let b = std::fs::read(&path).unwrap_or_default();
            l.out(&hexbytes(&b));
            if f == b"o.mat" {
                let _ = std::fs::remove_file(&path);
            }
        }
        _ => l.out("nofile"),
    }
}

fn mosaic(p: &mut Process, l: &mut Line, to_mosaic: bool) -> Result<(), Stop> {
    let mut a = [0i32; 7];
    for v in &mut a {
        *v = l.geti(p)? as i32;
    }
    let flag = l.geti(p)? == 1;
    let m = if to_mosaic {
        p.vol_ss2_mos_ss(a[0], a[1], a[2], a[3], a[4], a[5], a[6])
    } else {
        p.mos_ss2_vol_ss(a[0], a[1], a[2], a[3], a[4], a[5], a[6])
    };
    let out = m.out.unwrap_or([-7; 3]);
    l.puti(i64::from(m.ret));
    l.puti(i64::from(out[0]));
    l.puti(i64::from(out[1]));
    if !to_mosaic {
        l.puti(i64::from(out[2]));
    }
    l.puti(if flag && m.out.is_some() {
        i64::from(m.oob)
    } else {
        7
    });
    Ok(())
}

fn mlw(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let name = l.getxn(p)?;
    let t = l.tok(p)?;
    let m = getanymat(p, &t)?;
    let f = l.getx(p)?;
    if f == b"o.mat" {
        let _ = std::fs::remove_file(path_of(&f));
    }
    p.errno = 0;
    let Some(m) = m else {
        return Err(bad(p, "a matrix to write"));
    };
    let r = p.matlab_write(&m, &f, name.as_deref());
    l.puti(i64::from(r));
    l.puti(i64::from(p.errno));
    putwritten(l, &f);
    Ok(())
}

fn mfw(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let name = l.getx(p)?;
    let rows = l.geti(p)? as i32;
    let cols = l.geti(p)? as i32;
    let n = i64::from(rows) * i64::from(cols);
    let mut d = vec![0f32; n.max(1) as usize];
    for v in d.iter_mut().take(n.max(0) as usize) {
        *v = fbits(&l.tok(p)?);
    }
    let f = l.getx(p)?;
    if f == b"o.mat" {
        let _ = std::fs::remove_file(path_of(&f));
    }
    p.errno = 0;
    let r = p.mat_file_write(&f, &d, rows, cols, &name);
    l.puti(i64::from(r));
    l.puti(i64::from(p.errno));
    putwritten(l, &f);
    Ok(())
}

/// The probe's FNV-1a 64 (its start value).
const FNV: u64 = 1_469_598_103_934_665_603;

fn fnv(b: &[u8], mut h: u64) -> u64 {
    for x in b {
        h = (h ^ u64::from(*x)).wrapping_mul(1_099_511_628_211);
    }
    h
}

/// A matrix of either kind printed (`putanymat`).
pub(super) fn putanymat(l: &mut Line, m: Option<&Matrix>) {
    let Some(m) = m else {
        l.out("null");
        return;
    };
    l.puti(i64::from(m.kind));
    l.puti(i64::from(m.rows));
    l.puti(i64::from(m.cols));
    let many = i64::from(m.rows) * i64::from(m.cols) > 65536;
    let mut h = FNV;
    for i in 1..=m.rows {
        for j in 1..=m.cols {
            let (re, im) = if m.is_complex() {
                let (a, b) = m.pair(i, j);
                (a, Some(b))
            } else {
                (m.at(i, j), None)
            };
            for v in std::iter::once(re).chain(im) {
                let b = v.to_bits().to_le_bytes();
                if many {
                    h = fnv(&b, h);
                } else {
                    l.putbits(&b);
                }
            }
        }
    }
    if many {
        l.out(&format!("fnv{h:016x}"));
    }
}

/// A data file: `@<fixture name>`, or `x<hex>` written to `d.bin`.
fn datafile(p: &mut Process, l: &mut Line) -> Result<Vec<u8>, Stop> {
    let t = l.tok(p)?;
    if let Some(n) = t.strip_prefix('@') {
        return Ok(n.as_bytes().to_vec());
    }
    l.p -= 1;
    let data = l.getx(p)?;
    spit(b"d.bin", &data);
    Ok(b"d.bin".to_vec())
}

fn mlr(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let k = l.geti(p)?;
    let f = datafile(p, l)?;
    p.errno = 0;
    let m = if k == 1 {
        p.matlab_read(&f)?
    } else {
        p.matlab_read2(&f)?
    };
    putanymat(l, m.as_ref());
    l.puti(i64::from(p.errno));
    Ok(())
}

fn mfr(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let t = l.geti(p)? as i32;
    let f = datafile(p, l)?;
    p.errno = 0;
    match p.mat_file_read(&f, t)? {
        None => l.out("null"),
        Some(m) => {
            for v in [m.kind, m.mrows, m.ncols, m.imagf, m.namlen, m.version] {
                l.puti(i64::from(v));
            }
            let bytes = match &m.data {
                MatData::None => None,
                MatData::Bytes(b) => Some(b.clone()),
                MatData::Floats(f) => {
                    Some(f.iter().flat_map(|v| v.to_bits().to_le_bytes()).collect())
                }
            };
            match bytes {
                None => l.out("null"),
                Some(b) if b.len() > 65536 => l.out(&format!("fnv{:016x}", fnv(&b, FNV))),
                Some(b) => l.out(&hexbytes(&b)),
            }
        }
    }
    l.puti(i64::from(p.errno));
    Ok(())
}

fn mrc(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let var = l.getxn(p)?;
    let f = datafile(p, l)?;
    p.errno = 0;
    let mut all = p.read_matlab_file_contents(&f)?;
    match &all {
        None => l.out("null"),
        Some(a) => {
            l.puti(a.vars.len() as i64);
            let r = p.mlfc_print(a);
            l.puti(i64::from(r));
            let r = p.mlfc_free(&mut all);
            l.puti(i64::from(r));
        }
    }
    if let Some(v) = var {
        let m = p.read_matlab_file_variable(&f, &v)?;
        putanymat(l, m.as_ref());
    }
    l.puti(i64::from(p.errno));
    Ok(())
}

pub(super) fn call5(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    Some(match c {
        "mvm" => mosaic(p, l, true),
        "mmv" => mosaic(p, l, false),
        "mck" => {
            let r = p.check_mosaic();
            l.puti(i64::from(r));
            Ok(())
        }
        "mip" => {
            let r = p.matlab_install_printf();
            l.puti(i64::from(r));
            Ok(())
        }
        "mlw" => mlw(p, l),
        "mfw" => mfw(p, l),
        "mlr" => mlr(p, l),
        "mfr" => mfr(p, l),
        "mrc" => mrc(p, l),
        _ => return None,
    })
}
