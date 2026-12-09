// SPDX-License-Identifier: Apache-2.0
//! Part 3's commands of the open fs.io probe (`npy`, `gda`, `gdv`, `bvw`, `psn`, `bcs`) and their
//! encodings (the probe's README, "Commands of part 3").

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_io::gifti::{DataArray, Gifti, GiftiImage};

use super::part2::{cdata, fbits, putmat};
use super::{Line, bad, hexbytes, strtoll};

/// A matrix of part 3: `null`, or `m<rows>/<cols>/<element bits>...` (floats, row by row; no
/// columns allowed).
fn getmat3(p: &mut Process, t: &str) -> Result<Option<Matrix>, Stop> {
    if t == "null" {
        return Ok(None);
    }
    let Some(body) = t.strip_prefix('m') else {
        return Err(bad(p, "a matrix must start with m"));
    };
    let q: Vec<&str> = body.split('/').collect();
    if q.len() < 2 {
        return Err(bad(p, "matrix size"));
    }
    let (r, c) = (strtoll(q[0]) as i32, strtoll(q[1]) as i32);
    if r < 0 || c < 0 || q.len() as i64 != 2 + i64::from(r) * i64::from(c) {
        return Err(bad(p, "matrix elements"));
    }
    let mut m = Matrix::zeros(r, c, MATRIX_REAL);
    for i in 0..r {
        for j in 0..c {
            m.set(i + 1, j + 1, fbits(q[2 + (i * c + j) as usize]));
        }
    }
    Ok(Some(m))
}

/// A volume: `null`, or its width, height, depth, frames, type, bytes per voxel, then its voxels
/// (`novox` without them).
fn putvol(l: &mut Line, m: Option<&Mri>) {
    let Some(m) = m else {
        l.out("null");
        return;
    };
    l.puti(i64::from(m.geom.width));
    l.puti(i64::from(m.geom.height));
    l.puti(i64::from(m.geom.depth));
    l.puti(i64::from(m.nframes));
    l.puti(i64::from(m.kind));
    l.puti(m.bytes_per_vox as i64);
    match &m.voxels {
        Some(v) => l.out(&hexbytes(v)),
        None => l.out("novox"),
    }
}

fn put_f64(l: &mut Line, d: f64) {
    l.putbits(&d.to_bits().to_le_bytes());
}

/// Whether a name is a regular file (`stat`, links followed).
fn stat_regular(name: &[u8]) -> bool {
    std::fs::metadata(path_of(name)).is_ok_and(|m| m.is_file())
}

fn npy(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let name = cdata(p, l)?;
    let v = l.geti(p)?;
    let m = p.npy2mri(&name, v != 0)?;
    putvol(l, m.as_ref());
    Ok(())
}

fn gda(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let v = l.geti(p)? as i32;
    let n = l.geti(p)?;
    let k = l.geti(p)?;
    let mut g = Gifti::new();
    g.set_verb(v);
    let mut im = (n != 0).then(GiftiImage::default);
    let mut last: Option<DataArray> = None;
    for _ in 0..k {
        let da = p
            .gifti_alloc_and_add_darray(&g, im.as_mut())
            .map(|d| d.clone());
        let got = da.is_some();
        l.puti(i64::from(got));
        if let Some(im) = &im {
            l.puti(i64::from(im.num_da));
            // the array given is the image's last
            l.puti(i64::from(got && im.num_da > 0));
        }
        last = da;
    }
    let Some(da) = last else {
        l.out("null");
        return Ok(());
    };
    l.puti(i64::from(da.intent));
    l.puti(i64::from(da.datatype));
    l.puti(i64::from(da.ind_ord));
    l.puti(i64::from(da.num_dim));
    for d in da.dims {
        l.puti(i64::from(d));
    }
    l.puti(i64::from(da.encoding));
    l.puti(i64::from(da.endian));
    match &da.ext_fname {
        Some(s) => l.out(&hexbytes(s)),
        None => l.out("null"),
    }
    l.puti(da.ext_offset);
    l.puti(da.meta.len() as i64);
    l.puti(i64::from(!da.coordsys.is_empty()));
    l.puti(i64::from(da.data.is_some()));
    l.puti(da.nvals);
    l.puti(i64::from(da.nbyper));
    l.puti(i64::from(da.num_cs()));
    l.puti(da.ex_atrs.len() as i64);
    Ok(())
}

fn gdv(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let mut v = [0i32; 8];
    for x in &mut v {
        *x = l.geti(p)? as i32;
    }
    let [a, ord, ndim, d0, d1, kind, row, col] = v;
    let s = l.getx(p)?;
    let da = (a != 0).then(|| {
        let mut d = DataArray {
            ind_ord: ord,
            num_dim: ndim,
            datatype: kind,
            ..DataArray::default()
        };
        d.dims[0] = d0;
        d.dims[1] = d1;
        if a == 2 {
            d.data = Some(if s.is_empty() { vec![0] } else { s.clone() });
        }
        d
    });
    let r = p.gifti_get_da_value_2d(da.as_ref(), row, col)?;
    put_f64(l, r);
    Ok(())
}

fn bvw(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let w = l.tok(p)?;
    let t = l.tok(p)?;
    let m = getmat3(p, &t)?;
    let name = l.getx(p)?;
    let _ = std::fs::remove_file(path_of(b"o.txt"));
    p.errno = 0;
    let r = if w == "v" {
        p.dti_write_bvalues(m.as_ref(), &name)
    } else {
        p.dti_write_bvectors(m.as_ref(), &name)
    };
    l.puti(i64::from(r));
    match std::fs::read(path_of(&name)) {
        Ok(b) if stat_regular(&name) => l.out(&hexbytes(&b)),
        _ => l.out("nofile"),
    }
    Ok(())
}

fn psn(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let s = l.getx(p)?;
    let mut b = f64::from_bits(0x7ff8_dead_beef_0001);
    let mut n = -7777;
    let r = p.dti_parse_pulse_seq_name(&s, &mut b, &mut n);
    l.puti(i64::from(r));
    put_f64(l, b);
    l.puti(i64::from(n));
    Ok(())
}

fn bcs(p: &mut Process, l: &mut Line) -> Result<(), Stop> {
    let cur = l.geti(p)? as i32;
    let des = l.geti(p)? as i32;
    let mut f = [0f32; 9];
    for x in &mut f {
        *x = fbits(&l.tok(p)?);
    }
    let t = l.tok(p)?;
    let m = getmat3(p, &t)?;
    let mut mri = p.mri_alloc_header(1, 1, 1, types::UCHAR, 1)?;
    mri.geom.x = [f[0], f[1], f[2]];
    mri.geom.y = [f[3], f[4], f[5]];
    mri.geom.z = [f[6], f[7], f[8]];
    mri.bvec_space = cur;
    mri.bvecs = m;
    let r = p.dti_bvec_change_space(&mut mri, des)?;
    l.puti(i64::from(r));
    l.puti(i64::from(mri.bvec_space));
    putmat(l, mri.bvecs.as_ref());
    Ok(())
}

/// Part 3's commands: `None` for a command that is not one of them.
pub(super) fn call3(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    Some(match c {
        "npy" => npy(p, l),
        "gda" => gda(p, l),
        "gdv" => gdv(p, l),
        "bvw" => bvw(p, l),
        "psn" => psn(p, l),
        "bcs" => bcs(p, l),
        _ => return None,
    })
}
