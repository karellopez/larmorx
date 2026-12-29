// SPDX-License-Identifier: Apache-2.0
//! A diagnostic outside FreeSurfer's behaviour (`LARMORX_CAREG_PROFILE=1`, relay 37): the wall
//! time of the program's parts summed over the whole run, printed on standard error at its end.
//! Off, it costs one relaxed load per timed part.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// The timed parts.
pub const PARTS: [&str; 16] = [
    "gradient: the label term",
    "gradient: the Jacobian term",
    "gradient: the terms' pass (likelihood, smoothness, Jacobian added)",
    "gradient: the smoothing",
    "search: the smoothness along the line",
    "search: the starting energy",
    "search: the trial energies",
    "step: moved, folds counted and undone",
    "step: unfolding",
    "step: the energy after the step (and an undone step's)",
    "descent: the energy at its start",
    "the descents (whole)",
    "the registrations",
    "the program",
    "search: the places' rounding",
    "search: the sizes past the best",
];

static ON: OnceLock<bool> = OnceLock::new();
static NS: [AtomicU64; PARTS.len()] = [const { AtomicU64::new(0) }; PARTS.len()];

/// Whether the profile is on.
#[inline]
pub fn on() -> bool {
    *ON.get_or_init(|| crate::diag::on("LARMORX_CAREG_PROFILE"))
}

/// The start of a timed part (`None` when the profile is off).
#[inline]
pub fn start() -> Option<Instant> {
    on().then(Instant::now)
}

/// Adds the time since `t` to part `k`.
#[inline]
pub fn add(k: usize, t: Option<Instant>) {
    if let Some(t) = t {
        NS[k].fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

/// The profile's lines on standard error.
pub fn print() {
    if !on() {
        return;
    }
    for (k, name) in PARTS.iter().enumerate() {
        let s = NS[k].load(Ordering::Relaxed) as f64 * 1e-9;
        eprintln!("profile {s:>10.3} s  {name}");
    }
}
