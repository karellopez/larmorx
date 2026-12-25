// SPDX-License-Identifier: Apache-2.0
//! What a call asks for that tells whom an image shows, for `--personal-details remove`
//! ([`larmorx_core::personal`]): what an anonymous sidecar (`-ba y`) leaves out, asked for in another
//! way.

use super::Options;
use super::name::pattern;

/// The images' names where none are asked for: the program's own without the examination's date.
pub const NAME_WITHOUT_DATE: &str = "%f_%p_%s";

/// The codes of a name that stand for something an anonymous sidecar leaves out.
const CODES: [(u8, &str); 10] = [
    (b'G', "the accession number"),
    (b'I', "the person's number"),
    (b'J', "the series' UID"),
    (b'K', "the study's UID"),
    (b'N', "the person's name"),
    (b'O', "the image's UID"),
    (b'T', "the examination's date and time"),
    (b'V', "the person's number as a folder"),
    (b'W', "the person's birth date, sex and weight"),
    (b'X', "the study's number"),
];

/// The codes of a pattern (`%n`), each as it is written.
fn codes(pattern: &[u8]) -> impl Iterator<Item = u8> {
    let mut bytes = pattern.iter().copied();
    std::iter::from_fn(move || {
        bytes.find(|&b| b == b'%')?;
        bytes.next()
    })
}

/// What the options ask for of the person, one text for each.
pub fn personal(options: &Options) -> Vec<String> {
    let mut asked: Vec<String> = Vec::new();
    // (An empty name stands for one with the person's.)
    for code in codes(pattern(&options.name).0) {
        let its = CODES.iter().find(|(c, _)| *c == code.to_ascii_uppercase());
        if let Some((_, what)) = its {
            let text = format!("%{} in the images' names ({what})", char::from(code));
            if !asked.contains(&text) {
                asked.push(text);
            }
        }
    }
    for (is, what) in [
        (
            !options.anonymous && options.sidecar.written(),
            "sidecars that are not anonymous (-ba n)",
        ),
        (
            options.text,
            "text files with the person's name and birth date (-t y)",
        ),
        (
            options.rename,
            "copies of the DICOM files with all they tell (-r y)",
        ),
    ] {
        if is {
            asked.push(what.to_owned());
        }
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::series::Sidecar;

    #[test]
    fn what_a_call_asks_for() {
        let of = |name: &str| {
            personal(&Options {
                name: name.into(),
                ..Options::default()
            })
        };
        for harmless in [NAME_WITHOUT_DATE, "%4s.%d", "a%", "%4n", "%%n"] {
            assert_eq!(of(harmless), [""; 0], "{harmless}");
        }
        assert_eq!(
            of("%p_%N/%t%n%N"),
            [
                "%N in the images' names (the person's name)",
                "%t in the images' names (the examination's date and time)",
                "%n in the images' names (the person's name)",
            ]
        );
        assert_eq!(of(""), of("%t%n"));
        assert_eq!(of(".dcm").len(), 2);
        let mut options = Options {
            name: "%s".into(),
            anonymous: false,
            ..Options::default()
        };
        assert!(personal(&options).is_empty());
        options.sidecar = Sidecar::Beside;
        (options.text, options.rename) = (true, true);
        assert_eq!(personal(&options).len(), 3);
    }
}
