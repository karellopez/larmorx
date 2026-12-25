// SPDX-License-Identifier: Apache-2.0
//! The intensities of gray and white matter around a surface (`specs/mris_autodet_gwstats.md` §5, §6): the classes' means and spreads at
//! the white matter's border, their modes 1 mm inside and outside the surface, and the limits the placement of the surfaces searches
//! between.

use larmorx_core::defects::FS_1600;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::threads::{each, pieces};

use crate::mris_place_surface::grid::{Grid, Way};
use crate::mris_place_surface::stats::{Stats, at};

/// The white matter's volume from this number on is white matter.
const WHITE_FROM: f32 = 5.0;
/// The intensities a class may have.
const DARKEST: f32 = 30.0;
const BRIGHTEST: f32 = 110.0;
/// How many deviations the darkest intensities lie from the gray mean.
const SPREADS: f32 = 3.0;
/// The brightest inside the white surface, the darkest outside the pial one and of the fluid.
const INSIDE_WHITE: f64 = 120.0;
const OUTSIDE_PIAL: f64 = 10.0;
/// A limit is never less than this share of its usual value.
const LEAST: f64 = 0.2;
/// How wide a peak is at half its height, in deviations.
const FWHM: f64 = 2.3;

/// The limits an option gave.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Given {
    pub min_border_white: Option<f32>,
    pub max_border_white: Option<f32>,
    pub min_gray_at_white_border: Option<f32>,
    pub max_gray: Option<f32>,
    pub max_gray_at_csf_border: Option<f32>,
    pub min_gray_at_csf_border: Option<f32>,
    pub max_csf: Option<f32>,
}

/// The surfaces the modes are taken along.
pub(crate) enum Sides<'a> {
    /// One, and the code of its hemisphere (1 left, 2 right, -1 unknown).
    One(&'a Surface, i32),
    Two {
        left: Option<&'a Surface>,
        right: Option<&'a Surface>,
    },
}

fn text(format: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(format.as_bytes(), v)).into_owned()
}

fn say(p: &mut Process, line: String) {
    p.put_out(line.as_bytes());
    p.put_out(b"\n");
}

/// The statistics; `t1` has its bright white matter clipped afterwards.
pub(crate) fn detect(
    p: &mut Process,
    t1: &mut Mri,
    wm: &mut Mri,
    sides: &Sides,
    given: &Given,
    threads: usize,
) -> Result<Stats, Stop> {
    let g = |v: f32| text("%g", v.into());
    p.put_out(b"Auto detecting stats\n");
    p.mri_clip_bright_wm(t1, wm)?;
    p.put_out(b"Binarizing thresholding at 5\n");
    let VolOut::New(mut classes) = p.mri_binarize(wm, Dst::New, WHITE_FROM, 1.0, 255.0)? else {
        return Err(Stop::Exit(1));
    };
    say(
        p,
        format!(
            "computing class statistics... low=30, hi={}",
            text("%f", BRIGHTEST.into())
        ),
    );
    let c = p.mri_compute_class_statistics(t1, &mut classes, DARKEST, BRIGHTEST, threads)?;
    drop(classes);
    say(
        p,
        format!(
            "white_mean = {} +/- {}, gray_mean = {} +/- {}\nusing class modes intead of means, discounting robust sigmas....",
            g(c.white_mean),
            g(c.white_std),
            g(c.gray_mean),
            g(c.gray_std)
        ),
    );
    let volume = Grid::new(p, t1, |v| v)?;
    let (side, [white_mode, gray_mode]) = match sides {
        Sides::One(surface, code) => (*code, modes(p, t1, &volume, surface, threads)?),
        Sides::Two { left, right } => {
            let mut found = [None; 2];
            for ((surface, name), found) in [(left, "lh"), (right, "rh")].iter().zip(&mut found) {
                if let Some(surface) = surface {
                    let m = modes(p, t1, &volume, surface, threads)?;
                    say(
                        p,
                        format!(
                            "{name}_white_mode = {}, {name}_gray_mode = {}",
                            g(m[0]),
                            g(m[1])
                        ),
                    );
                    *found = Some(m);
                }
            }
            match found {
                [Some(l), Some(r)] => (3, [0, 1].map(|k| (f64::from(l[k] + r[k]) / 2.0) as f32)),
                [Some(l), None] => (1, l),
                [_, r] => (2, r.unwrap_or_default()),
            }
        }
    };
    say(
        p,
        format!(
            "white_mode = {}, gray_mode = {}\nstd_scale = 1",
            g(white_mode),
            g(gray_mode)
        ),
    );
    let (white_mean, gray_mean, white_std, gray_std) =
        (white_mode, gray_mode, c.white_std, c.gray_std);

    let mut gray_at_white = given
        .min_gray_at_white_border
        .unwrap_or(gray_mean - gray_std);
    let mut white_most = given.max_border_white.unwrap_or(white_mean + white_std);
    let further = f64::from(SPREADS - 1.0).max(0.5);
    let mut fluid = given
        .max_csf
        .unwrap_or((f64::from(gray_mean) - further * f64::from(gray_std)) as f32);
    let mut white_least = given.min_border_white.unwrap_or(gray_mean);
    // a limit that makes no sense: a share of its usual value
    p.put_out(b"Applying sanity checks, max_scale_down = 0.2\n");
    let least = |p: &mut Process, v: &mut f32, usual: f64| {
        if f64::from(*v) < LEAST * usual {
            *v = p.nint(LEAST * usual) as f32;
        }
    };
    least(p, &mut gray_at_white, 70.0);
    least(p, &mut white_most, 105.0);
    least(p, &mut white_least, 85.0);
    if f64::from(fluid) < LEAST * 40.0 {
        fluid = (LEAST * 40.0) as f32;
    }
    let tell = |p: &mut Process, name: &str, v: f32, usual: f64| {
        say(
            p,
            format!(
                "setting {name} to {} (was {})",
                text("%2.1f", v.into()),
                text("%f", usual)
            ),
        );
    };
    tell(p, "MIN_GRAY_AT_WHITE_BORDER", gray_at_white, 70.0);
    tell(p, "MAX_BORDER_WHITE", white_most, 105.0);
    tell(p, "MIN_BORDER_WHITE", white_least, 85.0);
    tell(p, "MAX_CSF", fluid, 40.0);
    let mut gray_most = given.max_gray.unwrap_or(white_mean - white_std);
    let mut gray_most_at_fluid = given
        .max_gray_at_csf_border
        .unwrap_or((f64::from(gray_mean) - 1.0 * f64::from(gray_std)) as f32);
    let mut gray_least_at_fluid = given
        .min_gray_at_csf_border
        .unwrap_or(gray_mean - SPREADS * gray_std);
    least(p, &mut gray_most, 95.0);
    least(p, &mut gray_most_at_fluid, 75.0);
    least(p, &mut gray_least_at_fluid, 40.0);
    tell(p, "MAX_GRAY", gray_most, 95.0);
    tell(p, "MAX_GRAY_AT_CSF_BORDER", gray_most_at_fluid, 75.0);
    tell(p, "MIN_GRAY_AT_CSF_BORDER", gray_least_at_fluid, 40.0);
    // (limits may be given without end: what is then no number has x86-64's sign)
    let middle = (f64::from(sse::add32(gray_most, gray_least_at_fluid)) / 2.0) as f32;

    let mut stats = Stats::default();
    let n = &mut stats.numbers;
    n[at::SIDE] = side.into();
    let white = [
        ("border_hi  ", white_most.into()),
        ("border_low ", white_least.into()),
        ("outside_low", gray_at_white.into()),
        ("inside_hi  ", INSIDE_WHITE),
        (
            "outside_hi ",
            // (of two that are no numbers the product's: observed)
            sse::add64(sse::mul64(0.0, gray_most.into()), white_most.into()) / (0.0 + 1.0),
        ),
    ];
    let pial = [
        ("border_hi  ", gray_most_at_fluid.into()),
        ("border_low ", gray_least_at_fluid.into()),
        ("outside_low", OUTSIDE_PIAL),
        ("inside_hi  ", gray_most.into()),
        (
            "outside_hi ",
            f64::from(sse::add32(fluid, gray_most_at_fluid) / 2.0),
        ),
    ];
    for (name, first, five) in [("white", at::WHITE, white), ("pial", at::PIAL, pial)] {
        say(p, format!("When placing the {name} surface"));
        for (k, (what, v)) in five.into_iter().enumerate() {
            n[first + k] = v;
            say(p, format!("  {name}_{what} = {};", text("%g", v)));
        }
    }
    n[at::MIDDLE_GRAY] = middle.into();
    let singles = [
        white_mean,
        white_mode,
        white_std,
        gray_mean,
        gray_mode,
        gray_std,
        white_least,
        white_most,
        gray_at_white,
        gray_most,
        gray_least_at_fluid,
        gray_most_at_fluid,
    ];
    for (to, v) in n[at::WHITE_MEAN..].iter_mut().zip(singles) {
        *to = v.into();
    }
    n[at::MOST_FLUID] = fluid.into();
    stats.read = true;
    stats.detected = true;
    Ok(stats)
}

/// The commonest intensities 1 mm inside and 1 mm outside a surface.
fn modes(
    p: &mut Process,
    t1: &Mri,
    volume: &Grid<f32>,
    surface: &Surface,
    threads: usize,
) -> Result<[f32; 2], Stop> {
    let (mut low, mut high) = (0.0, 0.0);
    p.mri_val_range(t1, &mut low, &mut high)?;
    let bins = ((high - low).ceil() + 1.0) as i32;
    say(
        p,
        format!(
            "MRIScomputeClassModes(): min={} max={} nbins={bins}",
            text("%g", low.into()),
            text("%g", high.into())
        ),
    );
    let mut counted: Vec<Histogram> = Vec::with_capacity(2);
    for _ in 0..2 {
        let mut h = p.histo_alloc(bins)?;
        h.bin_size = 1.0;
        (h.min, h.max) = (low, high);
        for (b, v) in h.bins.iter_mut().enumerate() {
            *v = low + b as f32;
        }
        counted.push(h);
    }
    let shape = Shape::measured(p, surface, threads)?;
    let way = Way::new(p, &surface.geometry, t1)?;
    // the two intensities of every vertex, then their counts
    let mut seen = vec![[0f64; 2]; shape.vertices()];
    each(threads, pieces(&mut seen, 4096), |(first, seen)| {
        for (i, seen) in seen.iter_mut().enumerate() {
            let (at, n) = (&shape.at[first + i], &shape.normal[first + i]);
            let point = |by: f64| std::array::from_fn(|k| f64::from(at[k]) + by * f64::from(n[k]));
            *seen = [-1.0, 1.0].map(|by| volume.at(way.of(point(by))));
        }
    });
    let mut outside = 0;
    for two in &seen {
        for (h, v) in counted.iter_mut().zip(two) {
            let b = p.nint(v - f64::from(low));
            match usize::try_from(b).ok().filter(|_| b < bins) {
                Some(b) => h.counts[b] += 1.0,
                None => outside += 1,
            }
        }
    }
    if outside > 0 {
        p.note(
            &FS_1600,
            format!("{outside} samples beyond the histograms left out"),
        );
    }
    let mut found = [0f32; 2];
    let mut said = Vec::new();
    for (h, (found, name)) in counted.iter_mut().zip(found.iter_mut().zip(["WM", "GM"])) {
        p.histo_clear_zero_bin(h);
        let peak = p.histo_find_highest_peak_in_region(h, 0, h.nbins);
        // (without a peak FreeSurfer reads the number before the first bin's, 0: FS-22)
        *found = usize::try_from(peak).map_or(0.0, |b| h.bins[b]);
        let spread = (f64::from(p.histo_compute_fwhm(h, peak)) / FWHM) as f32;
        let mode = p.nint((*found).into());
        said.push(format!("{name}={mode}+-{}", text("%2.1f", spread.into())));
    }
    say(
        p,
        format!("intensity peaks found at {},    {}", said[0], said[1]),
    );
    Ok(found)
}
