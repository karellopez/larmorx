// SPDX-License-Identifier: Apache-2.0
//! `--test` of the two programs (`specs/mri_robust_register.md` §2.4): an image moved, turned, scaled or
//! made noisy by a known amount, and registered onto itself.

use larmorx_core::defects::{FS_1076, FS_1077, FS_1078};
use larmorx_core::math::Libm;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use super::images::{blurred, mapped, scale, subsampled};
use super::matrices::{IDENTITY, M4, end, of_matrix, say, to_matrix};
use super::models::Shape;
use super::registration::{Options, Wanted, multiresolution, prepare};
use crate::formats::AnyFormat;
use crate::input::Reader;

const SMALLEST: i32 = 16;

pub fn run(p: &mut Process, number: i32, name: &[u8], threads: usize) -> Result<i32, Stop> {
    p.put_out(
        &[
            b" testRobust ",
            name,
            format!("  testno: {number}\n").as_bytes(),
        ]
        .concat(),
    );
    let image = Reader::default().read_named(p, name)?;
    p.put_out(&[b" Read MRI ", name, b" successfully!\n"].concat());
    say(p, "   - Build Gaussian Pyramid ( min: 16 max: -1 ) ");
    let Some(image) = image else {
        p.note(&FS_1077, "an error");
        let what = "Registration::buildGaussianPyramid: no image (FreeSurfer crashes here)";
        return Err(end(p, what));
    };
    let levels = levels(p, image, threads)?;
    let title = match number {
        0 => "Identity",
        1 => "Translation",
        2 => "Rotation",
        3 => "Intensity",
        4 | 9 => "Rotation and Translation",
        5 => "Translation and Noise",
        6 => "Rotation and Noise",
        7 => "Scaling",
        30 => "Save GP lowest",
        _ => {
            say(p, &format!("Test {number}unknown!"));
            return Err(Stop::Exit(1));
        }
    };
    say(p, &format!("Test {number} : {title}"));
    let mut levels = levels;
    if number == 30 {
        // (the level that was dropped is no level)
        levels.truncate(levels.len() - 1);
        if let Some(last) = levels.last_mut() {
            p.write_named(last, b"gps-low.mgz")?;
        }
        return Ok(0);
    }
    if levels.len() < 3 {
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_1076,
            if reproduce {
                "the level that was dropped"
            } else {
                "an error"
            },
        );
        if !reproduce {
            let what = "Registration::testRobust: the image's pyramid has one level, the test needs two (FreeSurfer reads past it)";
            return Err(end(p, what));
        }
    }
    let mut from = levels.swap_remove(1);
    drop(levels);
    let by = moves(p, number);
    let mut pair = match number {
        0 | 3 => [from.clone(), from],
        _ => {
            let grid = super::images::kept_header(p, &from)?;
            let first = mapped(p, &mut from, &grid, &by, None, threads)?;
            // (the inverse in single precision)
            let back = match p.matrix_inverse(Some(&to_matrix(&by)), None)? {
                Returned::New(m) => of_matrix(&m),
                _ => IDENTITY,
            };
            [first, mapped(p, &mut from, &grid, &back, None, threads)?]
        }
    };
    match number {
        3 => scale(p, &mut pair[0], 0.8, 0.0, threads)?,
        4 | 9 => scale(p, &mut pair[1], 0.8, 0.0, threads)?,
        5 | 6 => spoiled(p, &mut pair[0])?,
        _ => {}
    }
    let name = match number {
        0 => "id",
        1 => "trans",
        2 => "rot",
        3 => "iscale",
        4 => "rottrans",
        9 => "rottransint",
        5 => "junktrans",
        6 => "junkrot",
        _ => "scale",
    };
    for (m, letter) in pair.iter_mut().zip(["S", "T"]) {
        p.write_named(m, format!("{name}{letter}.mgz").as_bytes())?;
    }
    say(p, " Transformed , now registering ...");
    let o = Options {
        shape: Shape::Nothing,
        intensity: true,
        // (the images are moved all the same)
        intensity_only: false,
        verbose: 2,
        threads,
        ..Options::default()
    };
    let [s, t] = &pair;
    let mut images = prepare(p, [s, t], false, None, &o)?;
    multiresolution(
        p,
        &mut images,
        (None, 1.0),
        (0, 5, 0.01),
        &o,
        Wanted::Transform,
    )?;
    Ok(0)
}

/// The test's own pyramid, with the first level that is too small.
fn levels(p: &mut Process, mut image: Mri, threads: usize) -> Result<Vec<Mri>, Stop> {
    let small = |m: &Mri| {
        let g = &m.geom;
        g.width < SMALLEST || g.height < SMALLEST || g.depth < SMALLEST
    };
    if small(&image) {
        let g = &image.geom;
        let (w, h, d) = (g.width, g.height, g.depth);
        say(p, " Input image is smaller than min dimension: 16");
        say(
            p,
            &format!(" Input dimensions (after conformalizing): {w} {h} {d}"),
        );
        say(p, " Specify larger minimum ...");
        return Err(Stop::Exit(1));
    }
    say(p, " downsample2 ");
    let first = blurred(p, &mut image, threads)?;
    let mut to = vec![subsampled(p, &first)?];
    while let Some(last) = to.last_mut().filter(|m| !small(m)) {
        let smooth = blurred(p, last, threads)?;
        to.push(subsampled(p, &smooth)?);
    }
    to.insert(0, first);
    to.iter_mut()
        .for_each(|m| m.outside_val = image.outside_val);
    Ok(to)
}

/// The test's transform.
fn moves(p: &Process, number: i32) -> M4 {
    let m = Libm::quiet(p.mode());
    let turn = |angle: f32| {
        let [c, s] = [m.cosf(angle), m.sinf(angle)].map(f64::from);
        let mut to = IDENTITY;
        (to[0][0], to[0][1], to[1][0], to[1][1]) = (c, s, -s, c);
        to
    };
    let place = |mut to: M4, t: [f32; 3]| {
        (0..3).for_each(|k| to[k][3] = f64::from(t[k]));
        to
    };
    const FAR: [f32; 3] = [2.2, 0.3, 1.4];
    match number {
        1 => place(IDENTITY, FAR),
        2 => turn(0.08),
        4 | 9 => place(turn(0.08), FAR),
        5 => place(IDENTITY, [0.2, 0.3, 0.4]),
        6 => turn(0.02),
        7 => {
            let mut to = IDENTITY;
            for (k, v) in [1.01f32, 1.04, 1.06].into_iter().enumerate() {
                to[k][k] = f64::from(v);
            }
            to
        }
        _ => IDENTITY,
    }
}

/// A pattern written into a corner of the image.
fn spoiled(p: &mut Process, m: &mut Mri) -> Result<(), Stop> {
    let g = &m.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n / 3);
    let row = g.width as usize * m.bytes_per_vox as usize;
    let height = g.height as usize;
    let as_bytes = m.kind != types::UCHAR && p.mode().reproduce();
    if m.kind != types::UCHAR {
        p.note(
            &FS_1078,
            if as_bytes {
                "the pattern's bytes"
            } else {
                "the pattern's values"
            },
        );
    }
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let v = x + y + z + 1;
                if as_bytes {
                    let at = (z as usize * height + y as usize) * row + x as usize;
                    if let Some(b) = m.voxels.as_deref_mut().and_then(|b| b.get_mut(at)) {
                        *b = v as u8;
                    }
                } else {
                    p.mri_set_vox_val(m, x, y, z, 0, v as f32, 0)?;
                }
            }
        }
    }
    Ok(())
}
