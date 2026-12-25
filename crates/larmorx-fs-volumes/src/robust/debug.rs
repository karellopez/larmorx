// SPDX-License-Identifier: Apache-2.0
//! What `--debug` writes and says while the images are registered (`specs/mri_robust_register.md` §6). It is written
//! from the text alone: FreeSurfer's programs are never run with such an option, as they print their licence.

use std::io::Read;

use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::images::{mapped, scale};
use super::matrices::{M4, inverse, long, say};
use super::registration::Images;
use crate::formats::AnyFormat;
use crate::voxels::Reading;

fn put(p: &mut Process, m: &mut Mri, name: &str) -> Result<(), Stop> {
    p.write_named(m, name.as_bytes()).map(|_| ())
}

/// A key press: the first character that is no white space.
pub fn key(p: &mut Process, what: &str) {
    p.put_out(what.as_bytes());
    p.flush();
    let mut one = [0u8];
    let mut from = std::io::stdin().lock();
    while matches!(from.read(&mut one), Ok(1)) {
        if !matches!(one[0], b' ' | 9..=13) {
            break;
        }
    }
}

/// The source moved onto the target by the first guess.
pub fn first(
    p: &mut Process,
    name: &str,
    images: &mut Images,
    m: &M4,
    ratio: f64,
    threads: usize,
) -> Result<(), Stop> {
    say(p, " Debug: writing inital MOV resampled to DST ...");
    p.put_out(long(m, "Minit").as_bytes());
    let mut to = moved(p, &mut images.source, &images.target, m, ratio, threads)?;
    let file = format!("{name}-mapmov-init.mgz");
    say(p, &format!("    Filename: {file}"));
    put(p, &mut to, &file)
}

/// The levels of the two pyramids, and the coarsest source moved onto the coarsest target.
pub fn levels(p: &mut Process, images: &mut Images) -> Result<(), Stop> {
    for (k, letter) in ["S", "T"].into_iter().enumerate() {
        say(p, &format!("  Saving Pyramid pyramid{letter}"));
        for r in 0..images.count() {
            let of = images.level(r);
            put(p, of[k], &format!("pyramid{letter}-r{r}.mgz"))?;
        }
    }
    Ok(())
}

pub fn coarsest(
    p: &mut Process,
    name: &str,
    images: &mut Images,
    m: &M4,
    ratio: f64,
    threads: usize,
) -> Result<(), Stop> {
    say(
        p,
        " Debug: writing inital MOV (lowres) resampled to DST (lowres)...",
    );
    let last = images.count() - 1;
    let [s, t] = images.level(last);
    let mut to = moved(p, s, t, m, ratio, threads)?;
    put(p, &mut to, &format!("{name}-mapmov-low-init.mgz"))?;
    put(p, t, &format!("{name}-mriT-low.mgz"))
}

fn moved(
    p: &mut Process,
    s: &mut Mri,
    t: &Mri,
    m: &M4,
    ratio: f64,
    threads: usize,
) -> Result<Mri, Stop> {
    let mut to = mapped(p, s, t, m, None, threads)?;
    scale(p, &mut to, ratio, 0.0, threads)?;
    Ok(to)
}

/// The images in the space half-way, before a step.
pub fn before(p: &mut Process, name: &str, [s, t]: [&mut Mri; 2]) -> Result<(), Stop> {
    let names = ["S", "T"].map(|k| format!("{name}-mri{k}-hw.mgz"));
    put(p, s, &names[0])?;
    put(p, t, &names[1])?;
    say(p, "HW inputs written as");
    names.iter().for_each(|n| say(p, n));
    key(p, "Press a key to run registration: ");
    Ok(())
}

/// The voxels' weights, after a step.
pub fn after(p: &mut Process, name: &str, weights: &mut Mri) -> Result<(), Stop> {
    put(p, weights, &format!("{name}-mriS-hw-weights.mgz"))?;
    say(p, "Weights written for this iteration");
    key(p, "Press a key to continue iterations: ");
    Ok(())
}

/// The last images, the source once more by the last step's `update`, and the last weights.
pub fn last(
    p: &mut Process,
    name: &str,
    [s, t]: [&mut Mri; 2],
    (grid, update): (&Mri, &M4),
    weights: Option<Mri>,
    threads: usize,
) -> Result<(), Stop> {
    put(p, s, &format!("{name}-mriS-mapped.mgz"))?;
    put(p, t, &format!("{name}-mriT-mapped.mgz"))?;
    let mut to = mapped(p, s, grid, update, None, threads)?;
    put(p, &mut to, &format!("{name}-mriS-align.mgz"))?;
    if let Some(mut w) = weights {
        put(p, &mut w, &format!("{name}-mriS-weights.mgz"))?;
    }
    Ok(())
}

/// The images that the first evaluation of a measure compares.
pub fn compared(
    p: &mut Process,
    images: [&Mri; 2],
    maps: &[M4; 2],
    threads: usize,
) -> Result<(), Stop> {
    for ((m, map), name) in images.into_iter().zip(maps).zip(["shw.mgz", "thw.mgz"]) {
        let mut from = m.clone();
        let mut to = mapped(p, &mut from, images[1], &inverse(map), None, threads)?;
        put(p, &mut to, name)?;
    }
    Ok(())
}

/// The means of an image half-way over the weights there.
pub fn means(
    p: &mut Process,
    m: &Mri,
    weights: &Mri,
    number: impl Fn(f64) -> String,
) -> Result<(), Stop> {
    let (values, by) = (Reading::of(p, m, 0)?, Reading::of(p, weights, 0)?);
    let (mut all, mut some, mut whole, mut parts) = ([0f64; 2], [0f64; 2], [0f64; 2], [0f64; 2]);
    for k in 0..values.count().min(by.count()) {
        let (v, w) = (values.at(k), by.at(k));
        let add = |to: &mut [f64; 2], v: f64, n: f64| {
            to[0] += v;
            to[1] += n;
        };
        add(&mut all, f64::from(v), 1.0);
        if w.abs() > 0.0001 {
            add(&mut some, f64::from(v), 1.0);
        }
        if (f64::from(w) - 1.0).abs() < 0.0001 {
            add(&mut whole, f64::from(v), 1.0);
        }
        add(&mut parts, f64::from(v * w), f64::from(w));
    }
    let mean = |[sum, n]: [f64; 2]| number(sum / n);
    let text = format!(
        " mov int means: {} ( {} )  w0: {} ( {} ) w1: {} ( {} )  weighted: {} ( {} )",
        mean(all),
        all[1],
        mean(some),
        some[1],
        mean(whole),
        whole[1],
        mean(parts),
        number(parts[1])
    );
    say(p, &text);
    Ok(())
}
