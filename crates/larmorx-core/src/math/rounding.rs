// SPDX-License-Identifier: Apache-2.0
//! `--rounding auto|exact|original`: whose last bits an exact replica's exponentials, logarithms,
//! powers, sines and the like have (the user's decision of 2026-12-23).
//!
//! The C library an original program was built with rounds a few of these functions' results to
//! the neighbour of the nearest number (GLIBC-07). For most programs that moves a last digit; a
//! program that searches (it goes on from the better of two nearly equal results) can end
//! somewhere else. The option says which functions a replica computes with:
//!
//! - [`Rounding::Auto`], the default: the original's own with `--upstream-defects reproduce`; with
//!   `fix` the exactly rounded ones, but for the programs whose result depends on the last bits
//!   so much that they take the original's by default (each says so in its documentation).
//! - [`Rounding::Exact`]: the exactly rounded functions, with `reproduce` too.
//! - [`Rounding::Original`]: the original's own, with `fix` too.
//!
//! It is larmorx's option before the family (`--rounding`), the environment variable [`ENV`], and
//! the Python argument `rounding`. FreeSurfer's exact replicas take it; larmorx's clean rooms keep
//! their own arithmetic.

use std::fmt;

/// The environment variable that `--rounding` replaces.
pub const ENV: &str = "LARMORX_ROUNDING";

/// The values, as messages name them.
pub const VALUES: &str = "auto, exact or original";

/// Which last bits an exact replica's C library functions give (the module's documentation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Rounding {
    /// The program's own choice (the default).
    #[default]
    Auto,
    /// The exactly rounded functions.
    Exact,
    /// The original program's C library functions.
    Original,
}

impl Rounding {
    /// `auto`, `exact` or `original`.
    pub fn parse(name: &str) -> Option<Rounding> {
        match name {
            "auto" => Some(Rounding::Auto),
            "exact" => Some(Rounding::Exact),
            "original" => Some(Rounding::Original),
            _ => None,
        }
    }

    /// The name [`Rounding::parse`] reads.
    pub fn name(self) -> &'static str {
        match self {
            Rounding::Auto => "auto",
            Rounding::Exact => "exact",
            Rounding::Original => "original",
        }
    }

    /// The choice a value of [`ENV`] makes: [`Rounding::Auto`] when unset or empty.
    pub fn from_value(value: Option<&std::ffi::OsStr>) -> Result<Rounding, BadRounding> {
        match value {
            None => Ok(Rounding::Auto),
            Some(v) if v.is_empty() => Ok(Rounding::Auto),
            Some(v) => v
                .to_str()
                .and_then(Rounding::parse)
                .ok_or_else(|| BadRounding(v.to_string_lossy().into_owned())),
        }
    }

    /// Whether the functions are the original's: this choice, or where it is
    /// [`Rounding::Auto`] what the program does by itself (`by_itself`).
    pub fn is_original(self, by_itself: bool) -> bool {
        match self {
            Rounding::Auto => by_itself,
            Rounding::Exact => false,
            Rounding::Original => true,
        }
    }
}

impl fmt::Display for Rounding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// [`ENV`] holds something other than `auto`, `exact` or `original`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadRounding(pub String);

impl fmt::Display for BadRounding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{ENV} must be 'auto', 'exact' or 'original', not '{}'",
            self.0
        )
    }
}

impl std::error::Error for BadRounding {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn names_and_values() {
        for r in [Rounding::Auto, Rounding::Exact, Rounding::Original] {
            assert_eq!(Rounding::parse(r.name()), Some(r));
            assert_eq!(Rounding::from_value(Some(OsStr::new(r.name()))), Ok(r));
            assert!(VALUES.contains(&r.to_string()));
        }
        assert_eq!(Rounding::parse("Exact"), None);
        assert_eq!(Rounding::from_value(None), Ok(Rounding::Auto));
        assert_eq!(
            Rounding::from_value(Some(OsStr::new(""))),
            Ok(Rounding::Auto)
        );
        let e = Rounding::from_value(Some(OsStr::new("glibc"))).unwrap_err();
        assert_eq!(
            e.to_string(),
            "LARMORX_ROUNDING must be 'auto', 'exact' or 'original', not 'glibc'"
        );
    }

    #[test]
    fn an_explicit_choice_wins_over_the_programs_own() {
        for by_itself in [false, true] {
            assert_eq!(Rounding::Auto.is_original(by_itself), by_itself);
            assert!(!Rounding::Exact.is_original(by_itself));
            assert!(Rounding::Original.is_original(by_itself));
        }
    }
}
