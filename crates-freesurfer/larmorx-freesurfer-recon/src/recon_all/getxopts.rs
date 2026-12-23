// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The options an expert-options file gives a program, as recon-all's steps take them (what
//! `fsr-getxopts <program> <files>` prints): the words after the program's name on every line that
//! starts with it and holds no `#`.

/// The options of `key` in the file's text.
pub fn options(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.contains('#'))
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            (w.next() == Some(key)).then(|| w.map(str::to_owned).collect::<Vec<_>>())
        })
        .flatten()
        .collect()
}
