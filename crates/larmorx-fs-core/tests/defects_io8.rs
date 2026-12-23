// SPDX-License-Identifier: Apache-2.0
//! fs.io part 8's defects (`specs/freesurfer-io.md` §64.4) in both modes, and what the probe does not
//! reach (§64.5): the HIPS conversions' line for every destination format, a frame's 32-bit byte
//! count, allocations that fail with exceptions on.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::io::image::{Image, format};
use larmorx_fs_core::{Environment, Process, Stop};

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("buffer").extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Buf {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("buffer")).into_owned()
    }
}

fn proc(mode: UpstreamDefects) -> (Process, Buf, Buf) {
    let (o, e) = (Buf::default(), Buf::default());
    let p = Process::new(
        Environment::new(),
        mode,
        Box::new(o.clone()),
        Box::new(e.clone()),
    );
    (p, o, e)
}

fn noted(p: &Process, id: &str) -> bool {
    p.notices().as_slice().iter().any(|n| n.defect.id == id)
}

fn image(p: &mut Process, rows: i32, cols: i32, kind: i32, frames: i32, b: &[u8]) -> Image {
    let mut im = p
        .image_alloc(rows, cols, kind, frames, 0)
        .expect("an image");
    let px = im.image.as_mut().expect("pixels");
    px[..b.len()].copy_from_slice(b);
    im
}

fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn of(im: &Image) -> Vec<f32> {
    im.image
        .as_deref()
        .expect("pixels")
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

/// FS-405: nothing written outside the pixels, 0 read there, noted in both modes.
#[test]
fn outside_the_pixels() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut im = image(&mut p, 2, 2, format::BYTE, 1, &[1, 2, 3, 4]);
        assert_eq!(p.image_clear_area(&mut im, 0, 0, -1, -1, 9.0, 1), 0);
        assert_eq!(im.image.as_deref(), Some(&[1, 2, 3, 4][..]));
        assert!(noted(&p, "FS-405"));
        let (mut p, _, _) = proc(mode);
        let short = p.image_alloc(4, 4, format::FLOAT, 2, 10).expect("an image");
        assert_eq!(short.image.as_ref().map(Vec::len), Some(10));
        assert!(noted(&p, "FS-405"));
        // a source frame the image does not have: zeros
        let (mut p, _, _) = proc(mode);
        let src = image(&mut p, 1, 2, format::FLOAT, 1, &floats(&[1.0, 2.0]));
        let mut to = image(&mut p, 1, 2, format::FLOAT, 2, &floats(&[5.0; 4]));
        assert_eq!(p.image_copy_frames(&src, Some(&mut to), 0, 2, 0), Ok(0));
        assert_eq!(of(&to), [1.0, 2.0, 0.0, 0.0]);
        assert!(noted(&p, "FS-405"));
    }
}

/// FS-406: a float beyond a byte clamped by default, FreeSurfer's low byte with `reproduce`.
#[test]
fn bytes_from_floats() {
    let v = [300.5f32, -200.0, f32::NAN, 1e30, 255.9, -0.9];
    for (mode, want, fill) in [
        (Fix, [255u8, 0, 0, 255, 255, 0], 127u8),
        (Reproduce, [44, 56, 0, 0, 255, 0], 44),
    ] {
        let (mut p, _, _) = proc(mode);
        let mut src = image(&mut p, 1, 6, format::FLOAT, 1, &floats(&v));
        let mut to = image(&mut p, 2, 12, format::BYTE, 1, &[]);
        assert_eq!(p.image_scale_up(&mut src, &mut to, 1.0), Ok(0));
        assert_eq!(&to.image.as_deref().expect("pixels")[..6], &want);
        assert!(noted(&p, "FS-406"));
        // the area's fill is a signed char
        assert_eq!(p.image_clear_area(&mut to, 0, 0, 1, 1, 300.5, 0), 0);
        assert_eq!(to.image.as_deref().expect("pixels")[0], fill);
    }
}

/// FS-407: converted frames at the destination frame by default, at the source frame's number with
/// `reproduce`; integer pixels are unsigned.
#[test]
fn converted_frames() {
    let b: Vec<u8> = [1i32, -1, 3, 4]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let big = 4_294_967_296.0;
    for (mode, want) in [
        (Fix, [0.0, 0.0, 1.0, big, 0.0, 0.0]),
        (Reproduce, [1.0, big, 0.0, 0.0, 0.0, 0.0]),
    ] {
        let (mut p, _, _) = proc(mode);
        let src = image(&mut p, 1, 2, format::INT, 2, &b);
        let mut to = image(&mut p, 1, 2, format::FLOAT, 3, &[]);
        assert_eq!(p.image_copy_frames(&src, Some(&mut to), 0, 1, 1), Ok(0));
        assert_eq!(of(&to), want);
        assert!(noted(&p, "FS-407"));
        // the same frame number: no difference, no notice
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.image_copy_frames(&src, Some(&mut to), 1, 1, 1), Ok(0));
        assert!(!noted(&p, "FS-407"));
    }
}

/// FS-408: every frame reduced by default, the first alone with `reproduce`.
#[test]
fn every_frame_reduced() {
    let mut v = vec![1.0f32; 16];
    v.extend([2.0; 16]);
    for (mode, frames, second) in [(Fix, 2, 2.0), (Reproduce, 1, 0.0)] {
        let (mut p, _, _) = proc(mode);
        let mut src = image(&mut p, 4, 4, format::FLOAT, 2, &floats(&v));
        let mut to = image(&mut p, 2, 2, format::FLOAT, 2, &[]);
        assert_eq!(p.image_scale_down(&mut src, &mut to, 0.5), Ok(0));
        assert_eq!((to.num_frame, to.rows, to.cols), (frames, 2, 2));
        let px = of(&to);
        assert!((px[0] - 1.0).abs() < 1e-6 && (px[4] - second).abs() < 1e-6);
        assert!(noted(&p, "FS-408"));
    }
}

/// FS-409: a scale by 1 into an output too small returns the copy.
#[test]
fn a_small_output_scaled_by_one() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut src = image(&mut p, 1, 3, format::BYTE, 1, &[7, 8, 9]);
        src.xsize = 2.0;
        let to = image(&mut p, 1, 1, format::BYTE, 1, &[]);
        let r = p.image_rescale(&mut src, Some(to), 1.0).expect("the copy");
        assert_eq!(r.image.as_deref(), Some(&[7, 8, 9][..]));
        assert_eq!((r.xsize, r.ysize), (2.0, 0.0));
        assert!(noted(&p, "FS-409"));
    }
}

/// FS-410: an allocation that fails ends with status 254 by default, with the previous error's code
/// (0: success) with `reproduce`; there exceptions let the program go on.
#[test]
#[cfg(target_pointer_width = "64")]
fn a_failed_allocation() {
    let n = 1 << 20;
    for (mode, before, status) in [
        (Fix, 0, 254),
        (Fix, 5, 254),
        (Reproduce, 0, 0),
        (Reproduce, 5, 5),
    ] {
        let (mut p, _, e) = proc(mode);
        p.gerror = before;
        let r = p.image_alloc(n, n, format::DOUBLE, 1024, 0);
        assert_eq!(r, Err(Stop::Exit(status)));
        assert!(e.text().contains("Cannot allocate memory"));
        assert!(
            e.text()
                .contains("ImageAlloc: could not allocate 1048576x1048576 buffer")
        );
        assert!(noted(&p, "FS-410"));
    }
    let (mut p, _, _) = proc(Reproduce);
    p.set_throw_exceptions(true);
    let im = p
        .image_alloc(n, n, format::DOUBLE, 1024, 0)
        .expect("goes on");
    assert!(im.image.is_none() && im.firstpix.is_none());
}

/// FS-412: a scale beyond the int range is refused by default; FreeSurfer goes on.
#[test]
fn a_scale_beyond_the_int_range() {
    for s in [3e9f32, -3e9, f32::NAN, f32::INFINITY] {
        let (mut p, _, e) = proc(Fix);
        let mut src = image(&mut p, 2, 2, format::FLOAT, 1, &[]);
        let mut to = image(&mut p, 2, 2, format::FLOAT, 1, &[]);
        assert_eq!(p.image_scale_up(&mut src, &mut to, s), Ok(-1));
        assert_eq!(p.image_scale_down(&mut src, &mut to, s), Ok(-1));
        assert_eq!((to.rows, to.cols), (2, 2));
        assert!(e.text().contains("gives extents beyond the int range"));
        assert_eq!(
            p.image_rescale(&mut src, None, s),
            Err(Stop::Exit(252)),
            "{s}"
        );
        assert!(noted(&p, "FS-412"));
        let (mut p, _, e) = proc(Reproduce);
        let _ = p.image_scale_down(&mut src, &mut to, s);
        assert!(!e.text().contains("beyond the int range"));
        assert!(noted(&p, "FS-412"));
    }
}

/// §59: the line of the conversions that are gone, one a frame, for the formats FreeSurfer names;
/// another format ends the program.
#[test]
fn conversions_gone() {
    let named = [
        format::DOUBLE,
        format::COMPLEX,
        format::DOUBLE_COMPLEX,
        format::INT,
        format::BYTE,
    ];
    for kind in named {
        let (mut p, _, e) = proc(Fix);
        let mut src = image(&mut p, 2, 2, format::FLOAT, 2, &[]);
        let to = image(&mut p, 2, 2, kind, 2, &[]);
        let r = p.image_copy(&mut src, Some(to)).expect("nothing copied");
        assert_eq!(r.pixel_format, kind);
        assert_eq!(e.text(), "error: hips is not supported\n".repeat(2));
        assert_eq!(p.gerror, 0);
    }
    let (mut p, _, e) = proc(Fix);
    let mut src = image(&mut p, 2, 2, format::FLOAT, 1, &[]);
    let to = image(&mut p, 2, 2, format::RGB, 1, &[]);
    assert_eq!(p.image_copy(&mut src, Some(to)), Err(Stop::Exit(253)));
    assert!(
        e.text()
            .contains("ImageCopy 3-->35, unsupported conversion")
    );
}

/// §59's byte count of a frame is 32-bit signed: a frame of 2 GiB is not copied at all, one of 4 GiB
/// and 8 bytes is copied short (the headers alone tell; no pixels of that size are made).
#[test]
fn a_frame_beyond_32_bits() {
    let (mut p, _, _) = proc(Fix);
    let mut src = image(
        &mut p,
        1,
        4,
        format::FLOAT,
        1,
        &floats(&[1.0, 2.0, 3.0, 4.0]),
    );
    let mut to = image(&mut p, 1, 4, format::FLOAT, 1, &[]);
    for (numpix, copied) in [(1u64 << 29, 0usize), ((1 << 30) + 2, 2)] {
        src.numpix = numpix;
        to.numpix = numpix;
        let r = p.image_copy(&mut src, Some(to)).expect("the copy");
        assert_eq!(of(&r).iter().filter(|v| **v != 0.0).count(), copied);
        to = r;
    }
}

/// §63: the kernel's weights sum to 1; a constant image stays constant.
#[test]
fn the_pyramid() {
    let (mut p, _, _) = proc(Fix);
    let src = image(&mut p, 5, 7, format::FLOAT, 1, &floats(&[3.0; 35]));
    let r = p.image_reduce(&src, None).expect("the reduction");
    assert_eq!((r.rows, r.cols, r.num_frame), (2, 3, 1));
    assert!(of(&r).iter().all(|v| (v - 3.0).abs() < 1e-5));
    assert_eq!(p.image_free(&mut None), Err(Stop::Exit(252)), "of no image");
}
