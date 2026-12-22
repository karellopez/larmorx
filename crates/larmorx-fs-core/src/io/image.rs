// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's 2-D images (§56 to §63): the image header with its pixels ([`Image`]) made and
//! freed, its sizes, copies, cleared areas, copied frames, scalings and pyramid reductions. FS-405
//! (reads and writes outside the pixels), FS-406 (floats beyond a byte or an int), FS-407 (converted
//! frames' places), FS-408 (only the first frame reduced), FS-409 (a freed output returned), FS-410
//! (an allocation's exit status), FS-412 (a scale beyond the int range).
//!
//! (`crate::volume::image` holds the smaller image of the volume's slice views.)

use larmorx_core::defects::{FS_405, FS_406, FS_407, FS_408, FS_409, FS_410, FS_412};

use super::errno::ENOMEM;
use crate::clib::printf::sprintf_f64;
use crate::process::{Process, Stop, codes};
use crate::sse;

/// The pixel formats (§56).
pub mod format {
    pub const BYTE: i32 = 0;
    pub const SHORT: i32 = 1;
    pub const INT: i32 = 2;
    pub const FLOAT: i32 = 3;
    pub const COMPLEX: i32 = 4;
    pub const DOUBLE: i32 = 6;
    pub const DOUBLE_COMPLEX: i32 = 7;
    pub const RGB: i32 = 35;
}
use format as pf;

/// The axes of the convolution and the reduction (§63).
pub const IMAGE_VERTICAL: i32 = 0;
pub const IMAGE_HORIZONTAL: i32 = 1;

/// The most bytes FreeSurfer's allocation can give (128 TiB, §57).
const MAX_BYTES: u64 = 1 << 47;

/// The bytes of one pixel (§56).
pub fn bytes_per_pixel(kind: i32) -> i32 {
    match kind {
        pf::SHORT => 2,
        pf::INT | pf::FLOAT => 4,
        pf::DOUBLE => 8,
        pf::RGB | 41 => 3,
        36 | 37 | 42 | 43 | 50 | 51 => 4,
        _ => 1,
    }
}

/// An image (`IMAGE`, §56).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Image {
    pub num_frame: i32,
    /// The stored extents.
    pub orows: i32,
    pub ocols: i32,
    /// The extents in use.
    pub rows: i32,
    pub cols: i32,
    pub frow: i32,
    pub fcol: i32,
    pub pixel_format: i32,
    pub numcolor: i32,
    pub numpix: u64,
    pub sizepix: i32,
    /// The bytes of one frame.
    pub sizeimage: u64,
    pub imdealloc: i32,
    /// The first pixel's place in the pixels.
    pub firstpix: Option<u64>,
    pub xsize: f32,
    pub ysize: f32,
    pub image: Option<Vec<u8>>,
}

impl Image {
    fn bytes(&self) -> &[u8] {
        self.image.as_deref().unwrap_or_default()
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        self.image.as_deref_mut().unwrap_or_default()
    }

    /// The first pixel's place set back to the pixels' start (none without pixels).
    fn rewind(&mut self) {
        self.firstpix = self.image.as_ref().map(|_| 0);
    }

    /// A frame's start in bytes, `sizeimage` after the last one's.
    fn frame_at(&self, frame: i32) -> i64 {
        i64::from(frame).wrapping_mul(self.sizeimage as i64)
    }

    /// The first pixel of a frame by the stored extents (`frame x ocols x orows`).
    fn frame_pixel(&self, frame: i32) -> i64 {
        i64::from(frame)
            .wrapping_mul(i64::from(self.ocols))
            .wrapping_mul(i64::from(self.orows))
    }
}

/// The part of `n` bytes from `at` that lies inside `len` bytes, and whether some lie outside.
fn inside(len: usize, at: i64, n: i64) -> (std::ops::Range<usize>, bool) {
    if n <= 0 {
        return (0..0, false);
    }
    let (a, b) = (i128::from(at), i128::from(at) + i128::from(n));
    let (lo, hi) = (a.clamp(0, len as i128), b.clamp(0, len as i128));
    (lo as usize..hi as usize, lo != a || hi != b)
}

/// `N` bytes at a place, those outside read as 0 (`out` set).
#[inline]
fn get<const N: usize>(b: &[u8], at: i64, out: &mut bool) -> [u8; N] {
    if let Ok(a) = usize::try_from(at)
        && let Some(s) = b.get(a..a.saturating_add(N))
        && let Ok(v) = s.try_into()
    {
        return v;
    }
    *out = true;
    let mut v = [0u8; N];
    let (r, _) = inside(b.len(), at, N as i64);
    if !r.is_empty() {
        let from = (r.start as i64 - at) as usize;
        v[from..from + r.len()].copy_from_slice(&b[r]);
    }
    v
}

/// Bytes written at a place, none outside (`out` set).
#[inline]
fn put(b: &mut [u8], at: i64, v: &[u8], out: &mut bool) {
    if let Ok(a) = usize::try_from(at)
        && let Some(s) = b.get_mut(a..a.saturating_add(v.len()))
    {
        s.copy_from_slice(v);
        return;
    }
    *out = true;
    let (r, _) = inside(b.len(), at, v.len() as i64);
    if !r.is_empty() {
        let from = (r.start as i64 - at) as usize;
        let n = r.len();
        b[r].copy_from_slice(&v[from..from + n]);
    }
}

fn float_at(b: &[u8], at: i64, out: &mut bool) -> f32 {
    f32::from_le_bytes(get(b, at, out))
}

/// A run of floats at a place, those outside read as 0 (`out` set).
fn floats_at(b: &[u8], at: i64, into: &mut [f32], out: &mut bool) {
    let (range, outside) = inside(b.len(), at, 4 * into.len() as i64);
    if !outside {
        for (v, c) in into.iter_mut().zip(b[range].as_chunks::<4>().0) {
            *v = f32::from_le_bytes(*c);
        }
        return;
    }
    for (k, v) in into.iter_mut().enumerate() {
        *v = float_at(b, at.wrapping_add(4 * k as i64), out);
    }
}

/// C's `(int) x` of a float: truncated; `None` beyond the int range or for a NaN.
fn to_int(x: f32) -> Option<i32> {
    (-2_147_483_648.0..2_147_483_648.0)
        .contains(&x)
        .then_some(x as i32)
}

/// The output places each input place along an axis fills: from the first to the second, excluded.
struct Blocks(Vec<(i32, i32)>);

impl Process {
    fn outside(&mut self, out: bool, function: &str) {
        if out {
            self.note(
                &FS_405,
                format!(
                    "{function}: pixels the image does not have: nothing written there, 0 read (FreeSurfer reads and writes past the pixels)"
                ),
            );
        }
    }

    /// A float as a pixel byte, truncated towards 0, `lo` to `hi` its range (FS-406): beyond it and
    /// for a NaN the low byte of x86-64's conversion to int with `reproduce`, else clamped (NaN 0).
    fn pixel_byte(&mut self, v: f32, lo: i32, hi: i32) -> u8 {
        let i = to_int(v);
        if let Some(i) = i.filter(|i| (lo..=hi).contains(i)) {
            return i as u8;
        }
        if self.mode().reproduce() {
            self.note(
                &FS_406,
                "a float beyond the byte range (or NaN) became the low byte of its conversion to int",
            );
            return i.unwrap_or(i32::MIN) as u8;
        }
        self.note(&FS_406, "a float beyond the byte range clamped (NaN 0)");
        if v.is_nan() {
            0
        } else if v < 0.0 {
            lo as u8
        } else {
            hi as u8
        }
    }

    /// A pixel's coordinate truncated (FS-406 beyond the int range).
    fn pixel_place(&mut self, v: f32) -> i32 {
        if let Some(i) = to_int(v) {
            return i;
        }
        if self.mode().reproduce() {
            self.note(
                &FS_406,
                "a pixel's coordinate beyond the int range (or NaN) became -2147483648",
            );
            return i32::MIN;
        }
        self.note(
            &FS_406,
            "a pixel's coordinate beyond the int range clamped (NaN 0)",
        );
        v as i32
    }

    /// `nint` of a float (§62).
    fn nint32(&mut self, v: f32) -> i32 {
        self.nint(sse::widen(v))
    }

    // ---- §57 -----------------------------------------------------------------------------------

    /// `ImageAlloc(rows, cols, format, frames, bufsize)` (§57).
    pub fn image_alloc(
        &mut self,
        rows: i32,
        cols: i32,
        kind: i32,
        frames: i32,
        bufsize: u64,
    ) -> Result<Image, Stop> {
        let wide = |v: i32| i64::from(v) as u64;
        let sizepix = bytes_per_pixel(kind);
        let numpix = wide(rows).wrapping_mul(wide(cols));
        let sizeimage = numpix.wrapping_mul(wide(sizepix));
        let mut im = Image {
            num_frame: frames,
            orows: rows,
            ocols: cols,
            rows,
            cols,
            pixel_format: kind,
            numpix,
            sizepix,
            sizeimage,
            ..Image::default()
        };
        if sizeimage == 0 {
            return Ok(im);
        }
        let all = sizeimage.wrapping_mul(wide(frames));
        let n = if bufsize == 0 { all } else { bufsize };
        let room = usize::try_from(n)
            .ok()
            .filter(|&n| n as u64 <= MAX_BYTES && Vec::<u8>::new().try_reserve_exact(n).is_ok());
        let Some(n) = room else {
            self.errno = ENOMEM;
            let message = format!("ImageAlloc: could not allocate {rows}x{cols} buffer\n");
            let mut code = self.gerror;
            if self.mode().reproduce() {
                self.note(
                    &FS_410,
                    format!("the failed allocation ended with the previous error's code {code}"),
                );
            } else {
                self.note(
                    &FS_410,
                    format!(
                        "the failed allocation ends with the code -2 (FreeSurfer's: the previous error's, {code})"
                    ),
                );
                code = codes::NO_MEMORY;
            }
            self.error_exit(code, message.as_bytes())?;
            return Ok(im);
        };
        self.outside((n as u64) < all, "ImageAlloc");
        im.image = Some(vec![0; n]);
        im.imdealloc = 1;
        im.rewind();
        Ok(im)
    }

    /// `ImageFree(&I)` (§57): 0; of no image the program ends.
    pub fn image_free(&mut self, im: &mut Option<Image>) -> Result<i32, Stop> {
        if im.take().is_none() {
            self.error_exit(codes::BAD_PARM, b"ImageFree: null pointer")?;
        }
        Ok(0)
    }

    // ---- §58 -----------------------------------------------------------------------------------

    /// `ImageSetSize(I, rows, cols)` (§58).
    pub fn image_set_size(&mut self, im: &mut Image, rows: i32, cols: i32) -> i32 {
        if check_size(im, Some(im), rows, cols, 0) == 0 {
            return 0;
        }
        (im.orows, im.ocols) = (rows, cols);
        (im.rows, im.cols) = (rows, cols);
        (im.frow, im.fcol) = (0, 0);
        let n = rows.wrapping_mul(cols);
        im.numpix = i64::from(n) as u64;
        im.sizeimage = i64::from(n.wrapping_mul(im.sizepix)) as u64;
        1
    }

    // ---- §59 -----------------------------------------------------------------------------------

    /// `ImageCopy(src, dst)` (§59): the copy, in `dst` when it is large enough (else `dst` is freed
    /// and a new image made).
    pub fn image_copy(&mut self, src: &mut Image, dst: Option<Image>) -> Result<Image, Stop> {
        self.copy_from(src, 0, dst, 0)
    }

    /// [`Process::image_copy`] from the byte `from` of `src`'s pixels to the byte `to` of `dst`'s.
    fn copy_from(
        &mut self,
        src: &mut Image,
        from: i64,
        dst: Option<Image>,
        to: i64,
    ) -> Result<Image, Stop> {
        let kept = dst.filter(|d| d.numpix >= src.numpix && d.num_frame >= src.num_frame);
        let mut dst = match kept {
            Some(d) => d,
            None => self.image_alloc(src.rows, src.cols, src.pixel_format, src.num_frame, 0)?,
        };
        (dst.rows, dst.cols) = (src.rows, src.cols);
        let n = i64::from((src.numpix as i32).wrapping_mul(src.sizepix));
        let mut out = false;
        for f in 0..src.num_frame {
            if src.pixel_format == dst.pixel_format {
                let (a, b) = (
                    from.wrapping_add(src.frame_at(f)),
                    to.wrapping_add(dst.frame_at(f)),
                );
                out |= copy_run(src.bytes(), a, dst.bytes_mut(), b, n);
                continue;
            }
            match dst.pixel_format {
                pf::DOUBLE | pf::FLOAT | pf::COMPLEX | pf::DOUBLE_COMPLEX | pf::INT | pf::BYTE => {
                    self.put_err(b"error: hips is not supported\n");
                }
                other => {
                    let m = format!(
                        "ImageCopy {}-->{other}, unsupported conversion\n",
                        src.pixel_format
                    );
                    self.error_exit(codes::UNSUPPORTED, m.as_bytes())?;
                }
            }
        }
        self.outside(out, "ImageCopy");
        src.rewind();
        dst.rewind();
        dst.num_frame = src.num_frame;
        Ok(dst)
    }

    // ---- §60 -----------------------------------------------------------------------------------

    /// `ImageClearArea(I, r0, c0, rows, cols, val, frame)` (§60): 0, or -3 after its error.
    #[allow(clippy::too_many_arguments)]
    pub fn image_clear_area(
        &mut self,
        im: &mut Image,
        r0: i32,
        c0: i32,
        rows: i32,
        cols: i32,
        val: f32,
        frame: i32,
    ) -> i32 {
        let (r0, c0) = (r0.max(0), c0.max(0));
        let end =
            |first: i32, n: i32, all: i32| all.min(first.wrapping_add(if n < 0 { all } else { n }));
        let (r1, c1) = (end(r0, rows, im.rows), end(c0, cols, im.cols));
        let frames = if frame < 0 {
            0..im.num_frame
        } else {
            frame..frame.saturating_add(1)
        };
        let mut byte = None;
        let mut out = false;
        for f in frames {
            for r in r0..r1 {
                let size = match im.pixel_format {
                    pf::FLOAT => 4,
                    pf::BYTE => 1,
                    other => {
                        self.error_printf(
                            codes::UNSUPPORTED,
                            format!("ImageClearArea: unsupported image format {other}").as_bytes(),
                        );
                        return codes::UNSUPPORTED;
                    }
                };
                if c1 <= c0 {
                    continue;
                }
                let at = im
                    .frame_pixel(f)
                    .wrapping_add(i64::from(r) * i64::from(im.ocols) + i64::from(c0));
                let n = i64::from(c1) - i64::from(c0);
                if size == 1 {
                    let v = match byte {
                        Some(v) => v,
                        None => *byte.insert(self.pixel_byte(val, -128, 127)),
                    };
                    let (range, o) = inside(im.bytes().len(), at, n);
                    out |= o;
                    im.bytes_mut()[range].fill(v);
                } else {
                    let v = val.to_bits().to_le_bytes();
                    let b = im.bytes_mut();
                    for c in 0..n {
                        put(b, at.wrapping_add(c).wrapping_mul(4), &v, &mut out);
                    }
                }
            }
        }
        self.outside(out, "ImageClearArea");
        0
    }

    // ---- §61 -----------------------------------------------------------------------------------

    /// `ImageCopyFrames(in, out, start, n, dst)` (§61): 0, or -1 after its error.
    pub fn image_copy_frames(
        &mut self,
        src: &Image,
        out: Option<&mut Image>,
        start: i32,
        n: i32,
        dst: i32,
    ) -> Result<i32, Stop> {
        let fits = check_size(src, out.as_deref(), 0, 0, dst.wrapping_add(n)) != 0;
        let Some(to) = out.filter(|_| fits) else {
            self.error_printf(
                codes::NO_MEMORY,
                b"ImageCopyFrames: outImage not large enough\n",
            );
            return Ok(-1);
        };
        let reproduce = self.mode().reproduce();
        let pixels = i64::from(src.rows).wrapping_mul(i64::from(src.cols));
        let pair = (src.pixel_format, to.pixel_format);
        let mut outside = false;
        let mut moved = false;
        for k in start..start.saturating_add(n) {
            let from = src.frame_pixel(k);
            let place = to.frame_pixel(dst.wrapping_add(k - start));
            // where FreeSurfer writes a converted frame (FS-407)
            let theirs = match pair.0 {
                pf::BYTE => to.frame_pixel(k),
                _ => i64::from(k).wrapping_mul(pixels),
            };
            let mut converted = || {
                moved |= theirs != place && pixels > 0;
                if reproduce { theirs } else { place }
            };
            let same = |size: i64, run: i64, to: &mut Image| {
                copy_run(
                    src.bytes(),
                    from.wrapping_mul(size),
                    to.bytes_mut(),
                    place.wrapping_mul(size),
                    run.wrapping_mul(size),
                )
            };
            match pair {
                (pf::DOUBLE, pf::DOUBLE) => outside |= same(8, pixels, to),
                (pf::FLOAT, pf::FLOAT) => outside |= same(4, pixels, to),
                (pf::BYTE, pf::BYTE) => outside |= same(1, pixels, to),
                // the whole run of frames at once, again for each frame
                (pf::RGB, pf::RGB) => {
                    outside |= same(3, pixels.wrapping_mul(i64::from(n)), to);
                }
                (pf::BYTE, pf::FLOAT | pf::INT) => {
                    let at = converted();
                    let float = pair.1 == pf::FLOAT;
                    let b = to.bytes_mut();
                    for i in 0..pixels {
                        let [v] = get(src.bytes(), from + i, &mut outside);
                        let v = if float {
                            f32::from(v).to_bits()
                        } else {
                            u32::from(v)
                        };
                        put(b, (at + i).wrapping_mul(4), &v.to_le_bytes(), &mut outside);
                    }
                }
                (pf::INT, pf::FLOAT | pf::INT | pf::BYTE) => {
                    let at = converted();
                    let b = to.bytes_mut();
                    for i in 0..pixels {
                        // a pixel's integer is unsigned (observed: -1 gives 4294967296)
                        let v = u32::from_le_bytes(get(
                            src.bytes(),
                            (from + i).wrapping_mul(4),
                            &mut outside,
                        ));
                        match pair.1 {
                            pf::BYTE => put(b, at + i, &[v as u8], &mut outside),
                            pf::INT => {
                                put(b, (at + i).wrapping_mul(4), &v.to_le_bytes(), &mut outside);
                            }
                            _ => put(
                                b,
                                (at + i).wrapping_mul(4),
                                &(v as f32).to_bits().to_le_bytes(),
                                &mut outside,
                            ),
                        }
                    }
                }
                _ => {
                    let end = match pair.0 {
                        pf::BYTE | pf::INT | pf::RGB => "",
                        _ => "\n",
                    };
                    let m = format!(
                        "ImageCopyFrames: unsupported image pixel format {} -> {}{end}",
                        pair.0, pair.1
                    );
                    self.error_exit(codes::UNSUPPORTED, m.as_bytes())?;
                }
            }
        }
        if moved {
            self.note(
                &FS_407,
                if reproduce {
                    "the converted frames written at the source frames' numbers, not at the destination frame"
                } else {
                    "the converted frames written at the destination frame (FreeSurfer: at the source frames' numbers)"
                },
            );
        }
        self.outside(outside, "ImageCopyFrames");
        self.image_set_size(to, src.rows, src.cols);
        Ok(0)
    }

    // ---- §62 -----------------------------------------------------------------------------------

    /// The scaled extents (rows, cols), or `None` when FS-412's default refuses the scale (its line
    /// printed).
    fn scaled(&mut self, im: &Image, s: f32, function: &str) -> Result<(i32, i32), Vec<u8>> {
        let (r, c) = (sse::mul32(im.rows as f32, s), sse::mul32(im.cols as f32, s));
        let whole = |v: f32| {
            let v = f64::from(v);
            let v = if v < 0.0 { v - 0.5 } else { v + 0.5 };
            v > -2_147_483_649.0 && v < 2_147_483_648.0
        };
        if !(whole(r) && whole(c)) {
            if !self.mode().reproduce() {
                self.note(
                    &FS_412,
                    "a scale whose extents leave the int range (or NaN) refused (FreeSurfer goes on with -2147483648)",
                );
                let mut m = format!("{function}: scale ").into_bytes();
                m.extend_from_slice(&sprintf_f64(b"%g", sse::widen(s)));
                m.extend_from_slice(b" gives extents beyond the int range\n");
                return Err(m);
            }
            self.note(
                &FS_412,
                "a scale whose extents leave the int range (or NaN) went on with extents of -2147483648",
            );
        }
        Ok((self.nint32(r), self.nint32(c)))
    }

    /// `ImageRescale(in, out, s)` (§62).
    pub fn image_rescale(
        &mut self,
        src: &mut Image,
        out: Option<Image>,
        s: f32,
    ) -> Result<Image, Stop> {
        let mut to = match out {
            Some(o) => o,
            None => {
                let (rows, cols) = match self.scaled(src, s, "ImageRescale") {
                    Ok(e) => e,
                    Err(m) => {
                        self.error_exit(codes::BAD_PARM, &m)?;
                        (0, 0)
                    }
                };
                self.image_alloc(rows, cols, src.pixel_format, src.num_frame, 0)?
            }
        };
        if s == 1.0 {
            if to.numpix < src.numpix || to.num_frame < src.num_frame {
                self.note(
                    &FS_409,
                    "the copy returned for an output too small (FreeSurfer returns the output it freed)",
                );
            }
            to = self.image_copy(src, Some(to))?;
        } else if s > 1.0 {
            self.image_scale_up(src, &mut to, s)?;
        } else {
            self.image_scale_down(src, &mut to, s)?;
        }
        to.xsize = sse::div32(src.xsize, s);
        to.ysize = sse::div32(src.ysize, s);
        Ok(to)
    }

    /// For each of `n` input places along an axis, the output places it fills (§62):
    /// `nint(k s)` to `nint(k s + s)`, the last excluded.
    fn blocks(&mut self, n: i32, s: f32) -> Blocks {
        Blocks(
            (0..n)
                .map(|k| {
                    let a = sse::mul32(k as f32, s);
                    (self.nint32(a), self.nint32(sse::add32(a, s)))
                })
                .collect(),
        )
    }

    fn unsupported<T>(&mut self, function: &str, what: &str, kind: i32, result: T) -> T {
        self.error_printf(
            codes::UNSUPPORTED,
            format!("{function}: unsupported {what} format {kind}\n").as_bytes(),
        );
        result
    }

    /// `ImageScaleUp(in, out, s)` (§62): 0, or -1 or -2 after its error.
    pub fn image_scale_up(&mut self, src: &mut Image, to: &mut Image, s: f32) -> Result<i32, Stop> {
        const NAME: &str = "ImageScaleUp";
        let (rows, cols) = match self.scaled(src, s, NAME) {
            Ok(e) => e,
            Err(m) => {
                self.error_printf(codes::BAD_PARM, &m);
                return Ok(-1);
            }
        };
        if check_size(src, Some(to), rows, cols, src.num_frame) == 0 {
            self.error_printf(
                codes::NO_MEMORY,
                format!(
                    "{NAME}: output image not large enough {} x {} -> {} x {}\n",
                    src.rows, src.cols, to.rows, to.cols
                )
                .as_bytes(),
            );
            return Ok(-1);
        }
        (to.rows, to.cols) = (rows, cols);
        let mut outside = false;
        let mut plan: Option<(Blocks, Blocks)> = None;
        let mut nearest: Option<(Vec<i32>, Vec<i32>)> = None;
        for f in 0..src.num_frame {
            let (from, base) = (src.frame_at(f), to.frame_at(f));
            match (src.pixel_format, to.pixel_format) {
                (pf::BYTE, pf::BYTE) => {
                    if nearest.is_none() {
                        let mut along = |n: i32| -> Vec<i32> {
                            (0..n)
                                .map(|k| self.pixel_place(sse::div32(k as f32, s)))
                                .collect()
                        };
                        let c = along(cols);
                        nearest = Some((along(if cols > 0 { rows } else { 0 }), c));
                    }
                    let (rs, cs) = nearest.as_ref().expect("just made");
                    let mut at = base;
                    let b = to.bytes_mut();
                    for &r in rs {
                        let row = from.wrapping_add(i64::from(r) * i64::from(src.ocols));
                        for &c in cs {
                            let v: [u8; 1] =
                                get(src.bytes(), row.wrapping_add(i64::from(c)), &mut outside);
                            put(b, at, &v, &mut outside);
                            at += 1;
                        }
                    }
                }
                (pf::BYTE | pf::FLOAT, pf::BYTE | pf::FLOAT) | (pf::INT, _) => {
                    if plan.is_none() {
                        let r = self.blocks(src.rows, s);
                        plan = Some((r, self.blocks(src.cols, s)));
                    }
                    let (rs, cs) = plan.as_ref().expect("just made");
                    let mut k = 0i64;
                    for &(r0, r1) in &rs.0 {
                        for &(c0, c1) in &cs.0 {
                            let (value, size): ([u8; 4], usize) =
                                match (src.pixel_format, to.pixel_format) {
                                    (pf::BYTE, _) => {
                                        let [v] =
                                            get(src.bytes(), from.wrapping_add(k), &mut outside);
                                        (f32::from(v).to_bits().to_le_bytes(), 4)
                                    }
                                    (_, pf::BYTE) if src.pixel_format == pf::FLOAT => {
                                        let v = float_at(
                                            src.bytes(),
                                            from.wrapping_add(4 * k),
                                            &mut outside,
                                        );
                                        if r1 > r0 && c1 > c0 {
                                            ([self.pixel_byte(v, 0, 255), 0, 0, 0], 1)
                                        } else {
                                            ([0; 4], 1)
                                        }
                                    }
                                    _ => (
                                        get(src.bytes(), from.wrapping_add(4 * k), &mut outside),
                                        4,
                                    ),
                                };
                            k += 1;
                            let ocols = i64::from(to.ocols);
                            let b = to.bytes_mut();
                            for r in r0..r1 {
                                let row = i64::from(r) * ocols;
                                for c in c0..c1 {
                                    let at = base.wrapping_add(
                                        (row + i64::from(c)).wrapping_mul(size as i64),
                                    );
                                    put(b, at, &value[..size], &mut outside);
                                }
                            }
                        }
                    }
                }
                (pf::BYTE | pf::FLOAT, k) => {
                    return Ok(self.unsupported(NAME, "output pixel", k, -1));
                }
                (k, _) => return Ok(self.unsupported(NAME, "input pixel", k, -2)),
            }
        }
        self.outside(outside, NAME);
        src.rewind();
        to.rewind();
        Ok(0)
    }

    /// `ImageScaleDown(in, out, s)` (§62): 0, or -1 or -2 after its error.
    pub fn image_scale_down(
        &mut self,
        src: &mut Image,
        to: &mut Image,
        s: f32,
    ) -> Result<i32, Stop> {
        const NAME: &str = "ImageScaleDown";
        let (rows, cols) = match self.scaled(src, s, NAME) {
            Ok(e) => e,
            Err(m) => {
                self.error_printf(codes::BAD_PARM, &m);
                return Ok(-1);
            }
        };
        if check_size(src, Some(to), rows, cols, src.num_frame) == 0 {
            self.error_printf(
                codes::NO_MEMORY,
                b"ImageScaleDown: output image not big enough\n",
            );
            return Ok(-1);
        }
        self.image_set_size(to, rows, cols);
        let inverse = sse::div32(1.0, s);
        if (src.pixel_format, to.pixel_format) == (pf::FLOAT, pf::FLOAT) && power_of_two(inverse) {
            self.reduce_down(src, to, s)?;
            return Ok(0);
        }
        let mut outside = false;
        let mut nearest: Option<(Vec<i32>, Vec<i32>)> = None;
        for f in 0..src.num_frame {
            let (from, base) = (src.frame_at(f), to.frame_at(f));
            let sizes = match (src.pixel_format, to.pixel_format) {
                (pf::BYTE, pf::FLOAT) => (1, 4),
                (pf::BYTE, pf::BYTE) => (1, 1),
                (pf::FLOAT, pf::BYTE) => (4, 1),
                (pf::FLOAT, pf::FLOAT) => (4, 4),
                (pf::BYTE | pf::FLOAT, k) => {
                    return Ok(self.unsupported(NAME, "output pixel", k, -1));
                }
                (k, _) => return Ok(self.unsupported(NAME, "pixel", k, -2)),
            };
            if nearest.is_none() {
                let mut along = |n: i32| -> Vec<i32> {
                    (0..n)
                        .map(|k| self.nint32(sse::div32(k as f32, s)))
                        .collect()
                };
                let c = along(to.cols);
                nearest = Some((along(if to.cols > 0 { to.rows } else { 0 }), c));
            }
            let (rs, cs) = nearest.as_ref().expect("just made");
            let mut k = 0i64;
            for (r, &ri) in rs.iter().enumerate() {
                for (c, &ci) in cs.iter().enumerate() {
                    let pixel = i64::from(ri) * i64::from(src.ocols) + i64::from(ci);
                    let at = from.wrapping_add(pixel.wrapping_mul(sizes.0));
                    let out_at = base.wrapping_add(k * sizes.1);
                    k += 1;
                    match sizes {
                        (1, 1) => {
                            if ri >= src.rows || ci >= src.cols {
                                self.put_err(
                                    format!("in: {ri}, {ci} --> out: {r}, {c}!\n").as_bytes(),
                                );
                                return Err(Stop::Exit(2));
                            }
                            let v: [u8; 1] = get(src.bytes(), at, &mut outside);
                            put(to.bytes_mut(), out_at, &v, &mut outside);
                        }
                        (1, _) => {
                            let [v] = get(src.bytes(), at, &mut outside);
                            let v = f32::from(v).to_bits().to_le_bytes();
                            put(to.bytes_mut(), out_at, &v, &mut outside);
                        }
                        (_, 1) => {
                            let v = float_at(src.bytes(), at, &mut outside);
                            let v = [self.pixel_byte(v, 0, 255)];
                            put(to.bytes_mut(), out_at, &v, &mut outside);
                        }
                        _ => {
                            let v: [u8; 4] = get(src.bytes(), at, &mut outside);
                            put(to.bytes_mut(), out_at, &v, &mut outside);
                        }
                    }
                }
            }
        }
        self.outside(outside, NAME);
        src.rewind();
        to.rewind();
        Ok(0)
    }

    /// `ImageScaleDown` of floats by a power of two: each frame reduced (§63) and copied (§59).
    /// FS-408: FreeSurfer reduces the first frame only.
    fn reduce_down(&mut self, src: &mut Image, to: &mut Image, s: f32) -> Result<(), Stop> {
        let times = self.nint((1.0 / f64::from(s)).log2());
        let frames = to.num_frame;
        let all = src.num_frame;
        if all > 1 && times > 0 {
            self.note(
                &FS_408,
                if self.mode().reproduce() {
                    "only the first frame reduced, the output left with one frame"
                } else {
                    "every frame reduced (FreeSurfer reduces the first only)"
                },
            );
        }
        for f in 0..all {
            let from = src.frame_at(f);
            let base = to.frame_at(f);
            let whole = std::mem::take(to);
            if times <= 0 {
                // the input's frames from this one on
                *to = self.copy_from(src, from, Some(whole), base)?;
                // FreeSurfer goes on from each later frame, past the last one
                self.outside(all > 1, "ImageScaleDown");
                break;
            }
            let mut last = self.reduce_from(src, from, None)?;
            for _ in 1..times {
                last = self.reduce_from(&last, 0, None)?;
            }
            *to = self.copy_from(&mut last, 0, Some(whole), base)?;
            // one frame in: FreeSurfer's result, an output of one frame
            if all == 1 || self.mode().reproduce() {
                break;
            }
            to.num_frame = frames;
        }
        to.rewind();
        Ok(())
    }

    // ---- §63 -----------------------------------------------------------------------------------

    /// `ImageReduce(src, dst)` (§63): the image at half its extents, in `dst` when it is large
    /// enough (else `dst` is freed and a new image made).
    pub fn image_reduce(&mut self, src: &Image, dst: Option<Image>) -> Result<Image, Stop> {
        self.reduce_from(src, 0, dst)
    }

    fn reduce_from(&mut self, src: &Image, from: i64, dst: Option<Image>) -> Result<Image, Stop> {
        const SIDE: f32 = 0.25 - 0.4 / 2.0;
        const KERNEL: [f32; 5] = [SIDE, 0.25, 0.4, 0.25, SIDE];
        let mut middle = self.image_alloc(src.rows, src.cols, pf::FLOAT, 1, 0)?;
        self.convolve(src, from, &mut middle, &KERNEL, IMAGE_VERTICAL)?;
        let (rows, cols) = (src.rows / 2, src.cols / 2);
        let mut out = match dst {
            Some(mut d) if check_size(src, Some(&d), rows, cols, 0) != 0 => {
                self.image_set_size(&mut d, rows, cols);
                d
            }
            _ => self.image_alloc(rows, cols, pf::FLOAT, 1, 0)?,
        };
        self.image_reduce_1d(&middle, &mut out, &KERNEL, IMAGE_HORIZONTAL);
        Ok(out)
    }

    /// `ImageConvolve1d(I, J, kernel, axis)` (§63).
    pub fn image_convolve_1d(
        &mut self,
        src: &Image,
        to: &mut Image,
        kernel: &[f32],
        axis: i32,
    ) -> Result<(), Stop> {
        self.convolve(src, 0, to, kernel, axis)
    }

    fn convolve(
        &mut self,
        src: &Image,
        from: i64,
        to: &mut Image,
        kernel: &[f32],
        axis: i32,
    ) -> Result<(), Stop> {
        let half = (kernel.len() / 2) as i32;
        let (rows, cols) = (src.rows, src.cols);
        if cols.wrapping_add(2 * half) < 0 || rows.wrapping_add(2 * half) < 0 {
            self.errno = ENOMEM;
            self.error_exit(
                codes::NO_MEMORY,
                b"ImageConvolve1d: could not allocate LUT\n",
            )?;
        }
        if rows <= 0 || cols <= 0 {
            return Ok(());
        }
        let horizontal = axis == IMAGE_HORIZONTAL;
        let stride = i64::from(if horizontal { src.ocols } else { cols });
        let mut outside = false;
        // one row of each image at a time: no copy of the input
        let (w, h) = (cols as usize, rows as usize);
        let clamp = |v: i64, n: usize| v.clamp(0, n as i64 - 1) as usize;
        let mut row = vec![0f32; w];
        let mut line = vec![0f32; w];
        let mut at = 0i64;
        for y in 0..h {
            line.fill(0.0);
            for (i, &k) in kernel.iter().enumerate() {
                let shift = i as i64 - i64::from(half);
                if horizontal {
                    if i == 0 {
                        let place = from.wrapping_add(4 * (y as i64 * stride));
                        floats_at(src.bytes(), place, &mut row, &mut outside);
                    }
                    for (x, t) in line.iter_mut().enumerate() {
                        *t = sse::add32(*t, sse::mul32(k, row[clamp(x as i64 + shift, w)]));
                    }
                } else {
                    let place = clamp(y as i64 + shift, h) as i64 * stride;
                    floats_at(
                        src.bytes(),
                        from.wrapping_add(4 * place),
                        &mut row,
                        &mut outside,
                    );
                    for (t, &p) in line.iter_mut().zip(&row) {
                        *t = sse::add32(*t, sse::mul32(k, p));
                    }
                }
            }
            let b = to.bytes_mut();
            for t in &line {
                put(b, at, &t.to_bits().to_le_bytes(), &mut outside);
                at += 4;
            }
        }
        self.outside(outside, "ImageConvolve1d");
        Ok(())
    }

    /// `ImageReduce1d(I, J, kernel, axis)` (§63).
    pub fn image_reduce_1d(&mut self, src: &Image, to: &mut Image, kernel: &[f32], axis: i32) {
        let half = (kernel.len() as i64 - 1) / 2;
        let horizontal = axis == IMAGE_HORIZONTAL;
        let clamp = |v: i64, n: i32| {
            if v < 0 { 0 } else { v.min(i64::from(n) - 1) }
        };
        let mut outside = false;
        let (ocols, stride) = (i64::from(to.ocols), i64::from(src.ocols));
        for y in 0..i64::from(to.rows) {
            for x in 0..i64::from(to.cols) {
                let mut total = 0f32;
                for (i, &k) in kernel.iter().enumerate() {
                    let shift = i as i64 - half;
                    let (xi, yi) = if horizontal {
                        (clamp(2 * x + shift, src.cols), 2 * y)
                    } else {
                        (2 * x, clamp(2 * y + shift, src.rows))
                    };
                    let p = float_at(src.bytes(), 4 * (yi * stride + xi), &mut outside);
                    total = sse::add32(total, sse::mul32(p, k));
                }
                put(
                    to.bytes_mut(),
                    4 * (y * ocols + x),
                    &total.to_bits().to_le_bytes(),
                    &mut outside,
                );
            }
        }
        self.outside(outside, "ImageReduce1d");
    }
}

/// `ImageCheckSize(in, out, rows, cols, frames)` (§58): whether the output holds that many pixels (0
/// for an argument: the input's).
pub fn check_size(src: &Image, out: Option<&Image>, rows: i32, cols: i32, frames: i32) -> i32 {
    let Some(out) = out else {
        return 0;
    };
    let or = |v: i32, input: i32| i64::from(if v == 0 { input } else { v });
    let needed = or(rows, src.rows)
        .wrapping_mul(or(cols, src.cols))
        .wrapping_mul(or(frames, src.num_frame));
    let has = (out.numpix as i64).wrapping_mul(i64::from(out.num_frame));
    i32::from(has >= needed)
}

/// `n` bytes from one image's place to another's, those both have; whether some lay outside.
fn copy_run(from: &[u8], a: i64, to: &mut [u8], b: i64, n: i64) -> bool {
    let (ra, oa) = inside(from.len(), a, n);
    let (rb, ob) = inside(to.len(), b, n);
    if !oa && !ob {
        to[rb].copy_from_slice(&from[ra]);
        return false;
    }
    // the output's bytes the input does not have are 0
    for at in rb {
        let k = at as i64 - b;
        to[at] = usize::try_from(a.wrapping_add(k))
            .ok()
            .and_then(|i| from.get(i))
            .copied()
            .unwrap_or(0);
    }
    true
}

/// Whether a float is a positive power of two, or 0 (§62).
fn power_of_two(v: f32) -> bool {
    if v == 0.0 {
        return true;
    }
    let bits = v.to_bits();
    let (exponent, fraction) = (bits >> 23, bits & 0x007f_ffff);
    match exponent {
        // subnormal numbers
        0 => fraction.is_power_of_two(),
        1..=254 => fraction == 0,
        _ => false,
    }
}
