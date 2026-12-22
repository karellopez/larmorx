// SPDX-License-Identifier: Apache-2.0
//! Part 8's commands of the open fs.io probe (2-D images: `ial`, `ifr`, `icp`, `ica`, `ick`, `iss`,
//! `icf`, `irs`, `isd`, `isu`, `ird`, `ic1`, `ir1`) and their print forms (the probe's README,
//! "Commands of part 8").

use larmorx_fs_core::io::image::{Image, check_size};
use larmorx_fs_core::{Process, Stop};

use super::part5::fnv;
use super::{Line, bad, hexbytes, unhex};

/// An image with the bytes of its pixels to print (none: every one).
struct Given {
    im: Image,
    len: Option<u64>,
}

fn bits(t: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(t, 16).unwrap_or(0))
}

/// The bytes the probe knows its image's pixels to have.
fn known(im: &Image, bufsize: u64) -> Option<u64> {
    let all = im.sizeimage.wrapping_mul(i64::from(im.num_frame) as u64);
    Some(match (&im.image, bufsize) {
        (None, _) => 0,
        (_, 0) => all,
        (_, b) => b,
    })
}

fn getimg(p: &mut Process, l: &mut Line) -> Result<Option<Given>, Stop> {
    let t = l.tok(p)?;
    if t == "N" {
        return Ok(None);
    }
    let v: Vec<&str> = t.split(',').collect();
    if v.len() != 10 {
        return Err(bad(p, "an image has 10 fields"));
    }
    let n = |k: usize| v[k].parse::<i32>().unwrap_or(0);
    let bufsize: u64 = v[4].parse().unwrap_or(0);
    let mut im = p.image_alloc(n(0), n(1), n(2), n(3), bufsize)?;
    let len = known(&im, bufsize);
    if n(5) != -7 {
        im.rows = n(5);
    }
    if n(6) != -7 {
        im.cols = n(6);
    }
    im.xsize = bits(v[7]);
    im.ysize = bits(v[8]);
    let b = unhex(&v[9][1..]);
    if let Some(px) = &mut im.image {
        let k = b.len().min(px.len());
        px[..k].copy_from_slice(&b[..k]);
    }
    Ok(Some(Given { im, len }))
}

fn putimg(l: &mut Line, im: Option<&Image>, len: Option<u64>) {
    let Some(im) = im else {
        l.out("N");
        return;
    };
    for v in [
        im.num_frame,
        im.orows,
        im.ocols,
        im.rows,
        im.cols,
        im.frow,
        im.fcol,
        im.pixel_format,
        im.numcolor,
    ] {
        l.puti(i64::from(v));
    }
    l.puti(im.numpix as i64);
    l.puti(i64::from(im.sizepix));
    l.puti(im.sizeimage as i64);
    l.puti(i64::from(im.imdealloc));
    match im.firstpix {
        None => l.out("N"),
        Some(v) => l.puti(v as i64),
    }
    for v in [im.xsize, im.ysize] {
        l.putbits(&v.to_bits().to_le_bytes());
    }
    let Some(px) = &im.image else {
        l.out("B-");
        return;
    };
    let mut n = im.sizeimage.wrapping_mul(i64::from(im.num_frame) as u64);
    if let Some(len) = len {
        n = n.min(len);
    }
    let b = &px[..px.len().min(n.min(1 << 40) as usize)];
    if n <= 128 {
        l.out(&hexbytes(b));
    } else {
        l.out(&format!("fnv{:016x}", fnv(b, 0xcbf2_9ce4_8422_2325)));
    }
}

fn putgiven(l: &mut Line, g: Option<&Given>) {
    putimg(l, g.map(|g| &g.im), g.and_then(|g| g.len));
}

fn need(p: &mut Process, g: Option<Given>) -> Result<Given, Stop> {
    g.ok_or_else(|| bad(p, "an image is needed"))
}

fn run(p: &mut Process, l: &mut Line, c: &str) -> Result<(), Stop> {
    p.gerror = l.geti(p)? as i32;
    match c {
        "ial" => {
            let mut a = [0i32; 4];
            for v in &mut a {
                *v = l.geti(p)? as i32;
            }
            let bufsize = l.getu(p)?;
            let im = p.image_alloc(a[0], a[1], a[2], a[3], bufsize)?;
            let len = known(&im, bufsize);
            putimg(l, Some(&im), len);
        }
        "ifr" => {
            let mut im = getimg(p, l)?.map(|g| g.im);
            let r = p.image_free(&mut im)?;
            l.puti(i64::from(r));
            l.out(if im.is_some() { "set" } else { "null" });
        }
        "icp" => {
            let a = getimg(p, l)?;
            let mut a = need(p, a)?;
            let d = getimg(p, l)?;
            // the probe knows an image it made, unless the call frees it
            let len = d
                .as_ref()
                .filter(|d| d.im.numpix >= a.im.numpix && d.im.num_frame >= a.im.num_frame)
                .and_then(|d| d.len);
            let r = p.image_copy(&mut a.im, d.map(|d| d.im))?;
            putgiven(l, Some(&a));
            putimg(l, Some(&r), len);
        }
        "ica" => {
            let a = getimg(p, l)?;
            let mut a = need(p, a)?;
            let mut e = [0i32; 4];
            for v in &mut e {
                *v = l.geti(p)? as i32;
            }
            let val = bits(&l.tok(p)?);
            let frame = l.geti(p)? as i32;
            let r = p.image_clear_area(&mut a.im, e[0], e[1], e[2], e[3], val, frame);
            l.puti(i64::from(r));
            putgiven(l, Some(&a));
        }
        "ick" => {
            let a = getimg(p, l)?;
            let a = need(p, a)?;
            let b = getimg(p, l)?;
            let mut e = [0i32; 3];
            for v in &mut e {
                *v = l.geti(p)? as i32;
            }
            let r = check_size(&a.im, b.as_ref().map(|b| &b.im), e[0], e[1], e[2]);
            l.puti(i64::from(r));
        }
        "iss" => {
            let a = getimg(p, l)?;
            let mut a = need(p, a)?;
            let (rows, cols) = (l.geti(p)? as i32, l.geti(p)? as i32);
            let r = p.image_set_size(&mut a.im, rows, cols);
            l.puti(i64::from(r));
            putgiven(l, Some(&a));
        }
        "icf" => {
            let a = getimg(p, l)?;
            let a = need(p, a)?;
            let mut b = getimg(p, l)?;
            let mut e = [0i32; 3];
            for v in &mut e {
                *v = l.geti(p)? as i32;
            }
            let r = p.image_copy_frames(&a.im, b.as_mut().map(|b| &mut b.im), e[0], e[1], e[2])?;
            l.puti(i64::from(r));
            putgiven(l, b.as_ref());
        }
        "irs" => {
            let a = getimg(p, l)?;
            let mut a = need(p, a)?;
            let b = getimg(p, l)?;
            let s = bits(&l.tok(p)?);
            let len = b.as_ref().and_then(|b| b.len);
            let r = p.image_rescale(&mut a.im, b.map(|b| b.im), s)?;
            putgiven(l, Some(&a));
            putimg(l, Some(&r), len);
        }
        "isd" | "isu" => {
            let a = getimg(p, l)?;
            let mut a = need(p, a)?;
            let b = getimg(p, l)?;
            let mut b = need(p, b)?;
            let s = bits(&l.tok(p)?);
            let r = if c == "isd" {
                p.image_scale_down(&mut a.im, &mut b.im, s)?
            } else {
                p.image_scale_up(&mut a.im, &mut b.im, s)?
            };
            l.puti(i64::from(r));
            putgiven(l, Some(&a));
            putgiven(l, Some(&b));
        }
        "ird" => {
            let a = getimg(p, l)?;
            let a = need(p, a)?;
            let b = getimg(p, l)?;
            let len = b
                .as_ref()
                .filter(|b| check_size(&a.im, Some(&b.im), a.im.rows / 2, a.im.cols / 2, 0) != 0)
                .and_then(|b| b.len);
            let r = p.image_reduce(&a.im, b.map(|b| b.im))?;
            putimg(l, Some(&r), len);
        }
        _ => {
            let a = getimg(p, l)?;
            let a = need(p, a)?;
            let b = getimg(p, l)?;
            let mut b = need(p, b)?;
            let axis = l.geti(p)? as i32;
            let k: Vec<f32> = l.tok(p)?.split(',').map(bits).collect();
            if c == "ic1" {
                p.image_convolve_1d(&a.im, &mut b.im, &k, axis)?;
            } else {
                p.image_reduce_1d(&a.im, &mut b.im, &k, axis);
            }
            putgiven(l, Some(&b));
        }
    }
    l.puti(i64::from(p.gerror));
    Ok(())
}

pub(super) fn call8(p: &mut Process, l: &mut Line, c: &str) -> Option<Result<(), Stop>> {
    matches!(
        c,
        "ial"
            | "ifr"
            | "icp"
            | "ica"
            | "ick"
            | "iss"
            | "icf"
            | "irs"
            | "isd"
            | "isu"
            | "ird"
            | "ic1"
            | "ir1"
    )
    .then(|| run(p, l, c))
}
