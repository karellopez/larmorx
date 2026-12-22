// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `extract_talairach_avi_QA.awk` (`scripts/extract_talairach_avi_QA.awk`, queue item 3.6-21): the
//! quality numbers in a Talairach registration's log (`awk -f extract_talairach_avi_QA.awk <log>
//! ...`; without a file, standard input is not read here: the program asks for one). After each line
//! that says `second partial in parameter space`, the next two lines of six words give twelve
//! numbers, a line with `eta,q` its second word; at the end the first twelve (`%5.0f`) and the
//! thirteenth (`%10.5f`), then `TalAviQA: ` and the thirteenth.
//!
//! **FS-1679** (the machine's language): where the locale's decimal mark is a comma the system's `awk`
//! reads `0.98` as 0 and prints `0,00000` (recon-all's log then holds no quality number); the numbers
//! are read and printed with a point here, in both modes.

pub mod main {
    use std::io::Write;

    use larmorx_core::cfmt;
    use larmorx_core::cscan::strtod;
    use larmorx_core::defects::FS_1679;
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_core::log::Fatal;
    use larmorx_freesurfer_core::run::Settings;

    use crate::small::{Run, run_main};

    /// The script's name.
    pub const NAME: &str = "extract_talairach_avi_QA.awk";

    /// The script's entry point: its files.
    pub fn run(
        args: &[String],
        settings: &Settings,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> u8 {
        run_main(args, settings, out, err, main)
    }

    /// `awk`'s number of a word: what `strtod` reads at its start, 0 without one.
    fn number(w: &str) -> f64 {
        strtod(w.as_bytes()).0
    }

    /// The script on its files' lines, one file after the other.
    fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<u8, Fatal> {
        let locale = ["LC_ALL", "LC_NUMERIC", "LANG"]
            .iter()
            .filter_map(|v| r.env.get(v))
            .map(|v| v.to_string_lossy().into_owned())
            .find(|v| !v.is_empty())
            .unwrap_or_default();
        if !(locale.is_empty()
            || locale == "C"
            || locale.starts_with("C.")
            || locale == "POSIX"
            || locale.starts_with("en"))
        {
            g.notices.add(
                &FS_1679,
                format!(
                    "{NAME}: with the locale {locale} the system's awk may take the decimal mark \
                     for a comma and read every quality number as a whole one"
                ),
            );
        }
        if args.is_empty() {
            let _ = writeln!(r.err, "usage: {NAME} <talairach_avi log> ...");
            return Err(Fatal::Exit(1));
        }
        let mut p: Vec<f64> = Vec::new();
        let (mut go, mut k) = (0, 0usize);
        let mut status = 0;
        for name in args {
            let path = larmorx_freesurfer_core::utils::resolve(r.dir, name);
            let Ok(text) = std::fs::read(path) else {
                let _ = writeln!(
                    r.err,
                    "{NAME}: cannot open {name} (No such file or directory)"
                );
                status = 2;
                continue;
            };
            for line in String::from_utf8_lossy(&text).lines() {
                let w: Vec<&str> = line.split([' ', '\t']).filter(|w| !w.is_empty()).collect();
                let mut put = |k: &mut usize, x: f64| {
                    if p.len() <= *k {
                        p.resize(*k + 1, 0.0);
                    }
                    p[*k] = x;
                    *k += 1;
                };
                if w.len() == 6 && go > 0 {
                    for x in &w {
                        put(&mut k, number(x));
                    }
                    go += 1;
                    if go == 3 {
                        go = 0;
                    }
                }
                if line.contains("eta,q") {
                    put(&mut k, w.get(1).map_or(0.0, |x| number(x)));
                }
                if line.contains("second partial in parameter space") {
                    go += 1;
                    k = 0;
                }
            }
        }
        let at = |k: usize| p.get(k).copied().unwrap_or(0.0);
        for k in 0..12 {
            let _ = write!(r.out, "{:>5}", cfmt::f(at(k), 0));
        }
        let q = cfmt::f(at(12), 5);
        let _ = writeln!(r.out, "{q:>10}\nTalAviQA: {q:>10}");
        Ok(status)
    }
}
