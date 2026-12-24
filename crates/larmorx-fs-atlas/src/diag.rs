// SPDX-License-Identifier: Apache-2.0
//! The developers' switches (`LARMORX_CAREG_*`: traces, a registration started from a given morph,
//! a former formulation kept for a comparison; `LARMORX_EMREG_*` and `LARMORX_CALABEL_*`: the time of the
//! parts, a scan's, a map written). They are read from the process's environment in
//! builds with the feature `diagnostics` only (the candidate program's); in larmorx they do not
//! exist, so nothing outside the call's own arguments and environment changes a result.

use std::ffi::OsString;

/// The value of the switch `name`; `None` without the feature.
pub fn switch(name: &str) -> Option<OsString> {
    if cfg!(feature = "diagnostics") {
        std::env::var_os(name)
    } else {
        None
    }
}

/// The switch's value as text.
pub fn text(name: &str) -> Option<String> {
    switch(name).and_then(|v| v.into_string().ok())
}

/// Whether the switch is set and not empty.
pub fn on(name: &str) -> bool {
    switch(name).is_some_and(|v| !v.is_empty())
}

/// The time of a program's parts, on standard error, where the switch `name` is set.
pub struct Marks(Option<std::time::Instant>);

impl Marks {
    pub fn new(name: &str) -> Marks {
        Marks(switch(name).map(|_| std::time::Instant::now()))
    }

    /// The time since the last mark.
    pub fn mark(&mut self, what: &str) {
        if let Some(since) = &mut self.0 {
            eprintln!("TIME {:8.1} ms {what}", since.elapsed().as_secs_f64() * 1e3);
            *since = std::time::Instant::now();
        }
    }
}
