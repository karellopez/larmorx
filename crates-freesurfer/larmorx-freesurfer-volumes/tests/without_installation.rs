// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_vol2vol`, `mri_coreg --s` and `mri_label2vol --fill-ribbon` without `FREESURFER_HOME`, and
//! `mri_vol2vol` and `mri_label2vol --seg` without `SUBJECTS_DIR` too (FS-2023):
//! by default they give what they give with it; with `reproduce` they end as FreeSurfer's programs. The
//! cases are those of the three programs' own tests that end with status 0. (The scripts' tests:
//! `fs_scripts_official.rs`, `fs_nucorrect_official.rs`; the surface programs': beside theirs.)

// (the programs' cases share helpers, which each takes for itself)
#![allow(clippy::duplicate_mod)]

#[path = "fs_coreg/cases.rs"]
mod coreg;
#[path = "fs_label2vol/cases.rs"]
mod label2vol;
#[path = "fs_vol2vol/cases.rs"]
mod vol2vol;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};

type Run = fn(&str, UpstreamDefects) -> (String, Vec<&'static str>);

const HOME: &str = "FREESURFER_HOME";

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

/// The case `line` with the variables `names` taken out of its environment (the line's second word, in
/// hexadecimal, its assignments separated by `;`).
fn without(line: &str, names: &[&str]) -> String {
    let mut words = line.splitn(3, ' ');
    let mut next = || words.next().expect("a word").to_owned();
    let (tag, env, rest) = (next(), next(), next());
    let env: String = (0..env.len() / 2)
        .map(|k| u8::from_str_radix(&env[2 * k..2 * k + 2], 16).expect("hexadecimal") as char)
        .collect();
    let kept: Vec<&str> = env
        .split(';')
        .filter(|a| !names.contains(&a.split('=').next().unwrap_or("")))
        .collect();
    let env = if kept.is_empty() {
        "-".to_owned()
    } else {
        hex(&kept.join(";"))
    };
    format!("{tag} {env} {rest}")
}

/// The first `most` of `lines` that hold the argument `word` and end with status 0: the same text
/// without the variables `names` by default, another status with `reproduce`. How many.
fn check(lines: Vec<String>, word: &str, most: usize, run: Run, names: &[&str]) -> usize {
    let word = hex(word);
    let mut n = 0;
    for line in lines.iter().filter(|l| l.split(' ').any(|w| w == word)) {
        let (with, _) = run(line, Fix);
        if !with.starts_with("EXIT 0 ") {
            continue;
        }
        let line = without(line, names);
        assert_eq!(run(&line, Fix).0, with);
        let (ends, _) = run(&line, Reproduce);
        if ends.starts_with("EXIT 0 ") {
            continue; // (a call that ends before FreeSurfer's program asks)
        }
        n += 1;
        if n == most {
            break;
        }
    }
    n
}

#[test]
fn mri_vol2vol_asks_for_no_installation() {
    for names in [&[HOME][..], &["SUBJECTS_DIR"], &[HOME, "SUBJECTS_DIR"]] {
        let lines = vol2vol::golden_cases();
        let n = check(lines, "--mov", 8, vol2vol::run_line, names);
        assert!(n > 3, "{names:?}: {n}");
    }
}

#[test]
fn mri_coreg_finds_the_subject_without_an_installation() {
    let n = check(coreg::prelude(), "bert", 2, coreg::run_line, &[HOME]);
    assert!(n > 0, "{n}");
}

/// A case of `mri_label2vol`, the line that says the folder left empty and the one that says there is none
/// left out.
fn label2vol_without_the_folder(line: &str, mode: UpstreamDefects) -> (String, Vec<&'static str>) {
    let (text, ids) = label2vol::run_line(line, mode);
    let text = text.replacen("SUBJECTS_DIR not defined\\x0a", "", 1);
    let said = "setenv SUBJECTS_DIR ";
    let Some(start) = text.find(said).map(|i| i + said.len()) else {
        return (text, ids);
    };
    let end = start + text[start..].find('\\').expect("the line's end");
    (format!("{}{}", &text[..start], &text[end..]), ids)
}

#[test]
fn mri_label2vol_of_a_segmentation_asks_for_no_subjects() {
    let lines = label2vol::generate(1, 600);
    let run = label2vol_without_the_folder;
    let n = check(lines, "--seg", 6, run, &["SUBJECTS_DIR"]);
    assert!(n > 3, "{n}");
}

#[test]
fn mri_label2vol_finds_the_ribbon_without_an_installation() {
    let lines = label2vol::generate(1, 600);
    let n = check(lines, "--fill-ribbon", 4, label2vol::run_line, &[HOME]);
    assert!(n > 0, "{n}");
}
