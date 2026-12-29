// SPDX-License-Identifier: Apache-2.0
//! `--to-fwhm` (spec §3.4): by which width the volume must be smoothed to be as smooth as asked, by a golden section search.

use larmorx_fs_core::Stop;

use super::course::{Steps, Trend};
use super::grid::Mask;
use super::options::per_deviation;
use super::report::Look;
use super::{Run, six};
use crate::speech::{number, refuse, say};
use larmorx_fs_core::clib::printf::sprintf_f64;

/// The golden section's smaller part.
fn golden() -> f64 {
    (3.0 - 5f64.sqrt()) / 2.0
}

/// What the search came to.
pub(super) struct Found {
    /// The width smoothed by (mm), and the one measured then.
    pub by: f64,
    pub to: f64,
    pub trials: i32,
    /// The last measurement, where it is that of the width found.
    pub look: Option<Look>,
}

/// A width smoothed by, and the width measured then.
#[derive(Clone, Copy)]
struct Point {
    by: f64,
    to: f64,
}

/// Smooths the series to the width `to` within the tolerance; `steps` gets the smoothing that does it.
pub(super) fn to_width(
    run: &mut Run,
    mask: &Mask,
    trend: &Trend,
    odd: bool,
    steps: &mut Steps,
    to: f64,
) -> Result<Found, Stop> {
    let (tolerance, most) = (run.o.tolerance, run.o.most_trials);
    let limit = most.to_string();
    let text = [
        b"Attempting to smooth to ",
        &number(to)[..],
        b" +/- ",
        &number(tolerance),
        b" mm fwhm (nitersmax=",
        limit.as_bytes(),
        b")",
    ];
    say(run.p, &text);
    let mut look = Look::new(run, steps, 1);
    let own = trial(run, trend, odd, steps, &mut look);
    if own > to {
        let text = [
            b"ERROR: MRImaskedGaussianSmoothTo(): the inherent smoothness\nof the data set is about fwhm=",
            &number(own)[..],
            b"mm, which is more than the\namount that you want to smooth it to (",
            &number(to),
            b"mm). It is impossible\nto 'unsmooth' the data.",
        ];
        return Err(refuse(run.p, &text));
    }
    say(run.p, &[b"Unsmoothed actual fwhm is ", &number(own)]);
    let mut a = Point { by: 0.0, to: own };
    let done = |found: Point, trials: i32, look: Look| Found {
        by: found.by,
        to: found.to,
        trials,
        look: Some(look),
    };
    let near = |x: f64| (x - to).abs() < tolerance;
    if near(own) {
        return finish(run, done(a, 0, look));
    }
    let kept = steps.list.len();
    let mut smooth =
        |run: &mut Run, by: f64, look: &mut Look, indent: &str| -> Result<Point, Stop> {
            let text = [
                indent.as_bytes(),
                b"Trying smoothing by fwhm ",
                &number(by),
                b"  ",
            ];
            run.p.put_out(&text.concat());
            run.p.flush();
            steps.list.truncate(kept);
            run.add_smoothing(steps, mask, by / per_deviation(), mask.given)?;
            let to = trial(run, trend, odd, steps, look);
            say(run.p, &[b"results in actual fwhm of ", &number(to)]);
            Ok(Point { by, to })
        };
    let mut b = smooth(run, (to * to - own * own).sqrt(), &mut look, "")?;
    if near(b.to) {
        return finish(run, done(b, 1, look));
    }
    let mut c = smooth(run, 2.0 * b.by, &mut look, "")?;
    if near(c.to) {
        return finish(run, done(c, 2, look));
    }
    if c.to < to {
        return Err(refuse(run.p, &[b"ERROR: did not step far enough out"]));
    }
    say(run.p, &[b"Beginning golden section search."]);
    let ratio = 1.0 - golden();
    let rounds =
        (larmorx_core::math::log(tolerance / c.by) / larmorx_core::math::log(ratio)).ceil();
    let text = format!(
        "Expecting roughly {} iterations will be needed.",
        match rounds.abs() < 2147483648.0 {
            true => rounds as i32,
            // (what an x86-64 processor makes of a number no `int` holds)
            false => i32::MIN,
        }
    );
    say(run.p, &[text.as_bytes()]);
    let away = |p: Point| (p.to - to).abs();
    // (where a width is no number the last one is taken)
    let nearest = |a: Point, b: Point, c: Point| {
        if away(a) < away(b) && away(a) < away(c) {
            a
        } else if away(b) < away(c) {
            b
        } else {
            c
        }
    };
    let mut n = 0;
    let mut best = nearest(a, b, c);
    while away(best) > tolerance {
        if n > most {
            let text = format!("ERROR: searched timed out at niters={n}");
            return Err(refuse(run.p, &[text.as_bytes()]));
        }
        let two =
            |x: f64, y: f64, z: f64| [x, y, z].map(|v| sprintf_f64(b"%4.2f", v)).join(&b","[..]);
        let round = format!("n={n} by=(");
        let text = [
            round.as_bytes(),
            &two(a.by, b.by, c.by),
            b") to=(",
            &two(a.to, b.to, c.to),
            b") err=",
            &number(away(best)),
        ];
        say(run.p, &text);
        let first = b.by - a.by > c.by - b.by;
        let by = match first {
            true => a.by + ratio * (b.by - a.by),
            false => b.by + golden() * (c.by - b.by),
        };
        let x = smooth(run, by, &mut look, "   ")?;
        if away(x) < away(b) {
            if first {
                c = b;
            } else {
                a = b;
            }
            b = x;
        } else if first {
            a = x;
        } else {
            c = x;
        }
        best = nearest(a, b, c);
        n += 1;
    }
    let four = |v: f64| sprintf_f64(b"%6.4f", v);
    let rounds = format!("niters={n:3}  by=");
    let text = [
        rounds.as_bytes(),
        &four(best.by),
        b"  to=",
        &four(best.to),
        b" targ=",
        &four(to),
        b"  err=",
        &number(away(best)),
    ];
    say(run.p, &text);
    finish(run, done(best, n + 2, look))
}

/// A trial's measurement: the width.
fn trial(run: &mut Run, trend: &Trend, odd: bool, steps: &Steps, look: &mut Look) -> f64 {
    look.measure(run, trend, odd, steps);
    look.told(run);
    look.width().whole
}

fn finish(run: &mut Run, found: Found) -> Result<Found, Stop> {
    let trials = found.trials.to_string();
    let text = [
        b"Smoothed by ",
        &number(found.by)[..],
        b" to ",
        &number(found.to),
        b" in ",
        trials.as_bytes(),
        b" iterations",
    ];
    say(run.p, &text);
    if let Some(name) = &run.o.to_file {
        let t = lines(run, &found);
        run.text_file(name, &t)?;
    }
    Ok(found)
}

/// `--to-fwhm-file`'s lines.
fn lines(run: &Run, found: &Found) -> Vec<u8> {
    let o = run.o;
    let mut t = Vec::new();
    for (name, v) in [
        ("tofwhm    ", six(o.to.unwrap_or_default()[0])),
        ("tofwhmtol ", six(o.tolerance)),
        ("tofwhmact ", six(found.to)),
        ("byfwhm    ", six(found.by)),
        ("niters    ", found.trials.to_string().into_bytes()),
        ("nitersmax ", o.most_trials.to_string().into_bytes()),
    ] {
        t.extend_from_slice(&[name.as_bytes(), &v, b"\n"].concat());
    }
    t
}
