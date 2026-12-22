// SPDX-License-Identifier: Apache-2.0
//! Part 5's commands of the open fs.io probe (`mvm`, `mmv`, `mck`, `mip`, `mlw`, `mfw`, and the
//! readers `mlr`, `mfr`, `mrc` once built) and their encodings (the probe's README, "Commands of
//! part 5").

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::maths::matrix::{MATRIX_COMPLEX, Matrix};
use larmorx_fs_core::{Process, Stop};

use super::part2::{fbits, getmat};
use super::{Line, bad, hexbytes, strtoll};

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
        _ => return None,
    })
}
