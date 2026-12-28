// SPDX-License-Identifier: Apache-2.0
//! The computer's name in a run's lines: what the variable `HOST` says, never the system's own name.

use larmorx_fs_core::Environment;

/// The word after `host=` in the lines about a run's settings: five bytes of `HOST` (blanks before a shorter one), `unkno`
/// without it.
pub(crate) fn word(env: &Environment) -> Vec<u8> {
    let name = env.get("HOST").unwrap_or(b"unknown");
    let name = &name[..name.len().min(5)];
    [&b"     "[name.len()..], name].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_bytes_of_the_variable() {
        let with = |v: Option<&str>| word(&Environment::from_pairs(v.map(|v| ("HOST", v))));
        assert_eq!(with(None), b"unkno");
        assert_eq!(with(Some("workstation")), b"works");
        assert_eq!(with(Some("ab")), b"   ab");
        assert_eq!(with(Some("")), b"     ");
        // (a letter of two bytes may be cut)
        assert_eq!(with(Some("abcdé")), b"abcd\xc3");
    }
}
