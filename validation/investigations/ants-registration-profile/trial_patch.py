# SPDX-License-Identifier: Apache-2.0
"""Turns a copy of larmorx into the program of these trials (README.md): ``python -P trial_patch.py <copy>``."""

import sys
from pathlib import Path

root = Path(sys.argv[1])
f = root / "crates/larmorx-registration/src/field.rs"
s = f.read_text()


def r(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)


# the experiments of ants-registration-profile: what each part of a SyN iteration takes, and what a change does
r(
    """pub fn zero_field<R: Real""",
    """pub mod trial {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub static TIMES: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
    pub static INVERSE_STEPS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    pub static CALLS: AtomicU64 = AtomicU64::new(0);
    pub fn on(name: &str) -> bool {
        std::env::var("TRIAL").is_ok_and(|v| v.split(',').any(|w| w == name))
    }
    pub fn timed<T>(part: usize, f: impl FnOnce() -> T) -> T {
        let start = std::time::Instant::now();
        let out = f();
        TIMES[part].fetch_add(start.elapsed().as_micros() as u64, Relaxed);
        out
    }
    pub fn report(level: usize, iterations: usize) {
        if !on("report") {
            return;
        }
        let t: Vec<f64> = TIMES.iter().map(|v| v.swap(0, Relaxed) as f64 / 1e6).collect();
        let k: Vec<u64> = INVERSE_STEPS.iter().map(|v| v.swap(0, Relaxed)).collect();
        eprintln!(
            "TRIAL level {level} iterations {iterations} seconds: images {:.2} metric {:.2} smoothing {:.2} composing {:.2} inverting {:.2}; inverse steps {k:?}",
            t[0], t[1], t[2], t[3], t[4]
        );
    }
}

pub fn zero_field<R: Real""",
)
r(
    """        iteration += 1;
        if !go {
            break;
        }
""",
    """        iteration += 1;
        if !go {
            break;
        }
        trial::INVERSE_STEPS[(trial::CALLS.load(std::sync::atomic::Ordering::Relaxed) % 4) as usize]
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
""",
)
r(
    """    }
    inverse
}
""",
    """    }
    trial::CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    inverse
}
""",
)
r(
    """            mean_error_tolerance: R::from_f64(0.001),
            max_error_tolerance: R::from_f64(0.1),
""",
    """            mean_error_tolerance: R::from_f64(if trial::on("exact-inverse") { 0.00001 } else { 0.001 }),
            max_error_tolerance: R::from_f64(if trial::on("exact-inverse") { 0.001 } else { 0.1 }),
""",
)
f.write_text(s)
f = root / "crates/larmorx-registration/src/syn.rs"
s = f.read_text()
r(
    """                let fixed_field =
                    invert(&fixed_inverse, Some(&fixed_total), &invert_settings, floor);
""",
    """                let fixed_field = if once {
                    fixed_total.clone()
                } else {
                    invert(&fixed_inverse, Some(&fixed_total), &invert_settings, floor)
                };
""",
)
r(
    """                let moving_field = invert(
                    &moving_inverse,
                    Some(&moving_total),
                    &invert_settings,
                    floor,
                );
""",
    """                let moving_field = if once {
                    moving_total.clone()
                } else {
                    invert(&moving_inverse, Some(&moving_total), &invert_settings, floor)
                };
""",
)
r(
    """    let invert_settings = InvertSettings::<R>::syn();
""",
    """    let invert_settings = InvertSettings::<R>::syn();
    let once = crate::field::trial::on("one-inverse");
""",
)
r(
    """                Ok(finish(fixed_total, moving_total, moving_value, fixed_value))
            };""",
    """                Ok(crate::field::trial::timed(4, || finish(fixed_total, moving_total, moving_value, fixed_value)))
            };""",
)
r(
    """                let fixed_total = smooth_total(&compose(&fixed_update, &f2m.field, floor))?;
                let moving_total = smooth_total(&compose(&moving_update, &m2m.field, floor))?;
""",
    """                let fixed_total = crate::field::trial::timed(3, || smooth_total(&compose(&fixed_update, &f2m.field, floor)))?;
                let moving_total = crate::field::trial::timed(3, || smooth_total(&compose(&moving_update, &m2m.field, floor)))?;
""",
)
r(
    """let (moving_value, fixed_gradient) = call.gradient_field(false, warnings)?;""",
    """let (moving_value, fixed_gradient) = crate::field::trial::timed(1, || call.gradient_field(false, warnings))?;""",
)
r(
    """let (fixed_value, moving_gradient) = call.gradient_field(true, warnings)?;""",
    """let (fixed_value, moving_gradient) = crate::field::trial::timed(1, || call.gradient_field(true, warnings))?;""",
)
r(
    """                let fixed_update = scale_update(
                    &smooth_update(&fixed_gradient, first_fixed_mask, &fixed_composite)?,
                    stage.learning_rate,
                );""",
    """                let fixed_update = crate::field::trial::timed(2, || Ok::<_, ItkException>(scale_update(
                    &smooth_update(&fixed_gradient, first_fixed_mask, &fixed_composite)?,
                    stage.learning_rate,
                )))?;""",
)
r(
    """                let moving_update = scale_update(
                    &smooth_update(&moving_gradient, first_moving_mask, &moving_composite)?,
                    stage.learning_rate,
                );""",
    """                let moving_update = crate::field::trial::timed(2, || Ok::<_, ItkException>(scale_update(
                    &smooth_update(&moving_gradient, first_moving_mask, &moving_composite)?,
                    stage.learning_rate,
                )))?;""",
)
r(
    """                let mut resampled: Vec<Option<Resampled<R, D>>> = level_metrics""",
    """                let made = std::time::Instant::now();
                let mut resampled: Vec<Option<Resampled<R, D>>> = level_metrics""",
)
r(
    """                let mut call = GradientCall {""",
    """                crate::field::trial::TIMES[0].fetch_add(made.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                let mut call = GradientCall {""",
)
f.write_text(s)
f = root / "crates/larmorx-registration/src/syn.rs"
s = f.read_text()
r(
    """        state = Some((f2m, m2m));
    }
""",
    """        crate::field::trial::report(level, iteration);
        state = Some((f2m, m2m));
    }
""",
)
f.write_text(s)
example = root / "crates/larmorx-ants/examples/reg.rs"
example.parent.mkdir(exist_ok=True)
example.write_text(
    """fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let loader = larmorx_ants::cli::FileLoader;
    let code = larmorx_ants::cli::run("antsRegistration", &args, &loader, &mut out, &mut err);
    std::process::exit(i32::from(code.unwrap_or(2)));
}
"""
)
