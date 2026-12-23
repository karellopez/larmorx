// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Stand-ins for the programs recon-all's steps run (larmorx's own code): each writes down how it was
//! called (`calls.txt` in the case's folder: its arguments, its folder, its thread counts), makes the
//! files its program would make, each a line that names the call, and ends as the case says. The official
//! script and the port run with the same stand-ins, so whole runs of every step, the ones no
//! one waits an hour for and the ones that fail among them, are compared in seconds.
//!
//! The case's files: `fail.txt` (`<program> <n> <status>`: its n-th call ends with that status and makes
//! nothing), `eta.txt` (the agreement of each call of `talairach_avi` with its atlas), `counts.txt` (the voxels
//! each call of `mri_binarize --count` finds), `ento.txt` (`mri_entowm_seg`'s table).

use std::io::Write;
use std::path::Path;

/// The programs that are replaced.
pub const PROGRAMS: &[&str] = &[
    "AntsDenoiseImageFs",
    "fs-synthmorph-reg",
    "lta_convert",
    "mri_add_xform_to_header",
    "mri_binarize",
    "mri_ca_label",
    "mri_ca_normalize",
    "mri_ca_register",
    "mri_convert",
    "mri_deface",
    "mri_edit_wm_with_aseg",
    "mri_em_register",
    "mri_entowm_seg",
    "mri_fill",
    "mri_gcut",
    "mri_log_likelihood",
    "mri_mask",
    "mri_mcadura_seg",
    "mri_motion_correct.fsl",
    "mri_normalize",
    "mri_nu_correct.mni",
    "mri_pretess",
    "mri_remove_neck",
    "mri_robust_template",
    "mri_seg_diff",
    "mri_segment",
    "mri_synthseg",
    "mri_synthsr",
    "mri_synthstrip",
    "mri_vol2vol",
    "mri_vsinus_seg",
    "mri_watershed",
    "rca-talairach",
    "run_samseg",
    "samseg",
    "samseg2recon",
    "seg2cc",
    "talairach",
    "talairach_afd",
    "talairach_avi",
];

/// `mri_entowm_seg`'s table of a head.
pub const ENTO: &str = "# ColHeaders Index SegId NVoxels Volume_mm3 StructName\n1 3006 1201 1201.2 wm-lh-ento\n\
                        2 3201 420 420.1 wm-lh-ambiens\n3 4006 1188 1188.0 wm-rh-ento\n4 4201 377 377.5 wm-rh-ambiens\n";
/// `mri_synthseg`'s table.
pub const VOLUMES: &str =
    "subject,total intracranial,left cerebral white matter\norig,1500123.5,230000.1\n";
/// How every file a stand-in makes begins.
pub const MADE_BY: &str = "made by ";

/// Longer than a tick of the clock that files get their times from: a program's files are newer than what was
/// there before it, and older than what comes after it, as those of a program that works for minutes.
const TICK: std::time::Duration =
    std::time::Duration::from_millis(if cfg!(windows) { 16 } else { 6 });

/// A call: the case's folder, the call's own, its environment.
pub struct Call<'a> {
    pub case: &'a Path,
    pub cwd: &'a Path,
    pub env: &'a dyn Fn(&str) -> String,
    pub prog: &'a str,
    pub args: &'a [String],
}

impl Call<'_> {
    fn told(&self, name: &str) -> String {
        std::fs::read_to_string(self.case.join(name)).unwrap_or_default()
    }

    /// Writes the file `name` (relative to the call's folder) if its folder is there.
    fn write(&self, name: &str, text: &str) {
        let _ = std::fs::write(self.cwd.join(name), text);
    }

    fn after(&self, flag: &str) -> Option<&str> {
        let k = self.args.iter().position(|a| a == flag)?;
        self.args.get(k + 1).map(String::as_str)
    }

    /// Plays the program: its status and what it prints.
    pub fn play(&self) -> (u8, Vec<u8>) {
        std::thread::sleep(TICK);
        let end = self.played();
        std::thread::sleep(TICK);
        end
    }

    fn played(&self) -> (u8, Vec<u8>) {
        let line = format!("{} {}", self.prog, self.args.join(" "));
        let before = self
            .told("calls.txt")
            .lines()
            .filter(|l| l.split(' ').next() == Some(self.prog))
            .count();
        let record = format!(
            "{line} | {} | {} {}\n",
            self.cwd.to_string_lossy(),
            (self.env)("OMP_NUM_THREADS"),
            (self.env)("ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS")
        );
        let calls = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(self.case.join("calls.txt"));
        if let Ok(mut f) = calls {
            let _ = f.write_all(record.as_bytes());
        }
        for l in self.told("fail.txt").lines() {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() == 3 && w[0] == self.prog && w[1] == (before + 1).to_string() {
                let text = format!("{} fails\n", self.prog).into_bytes();
                return (w[2].parse().expect("a status"), text);
            }
        }
        // the n-th word of a file, the last one for later calls
        let nth = |name: &str, other: &str| {
            let t = self.told(name);
            let w: Vec<&str> = t.split_whitespace().collect();
            let k = before.min(w.len().saturating_sub(1));
            w.get(k)
                .map_or_else(|| other.to_owned(), |w| (*w).to_owned())
        };
        let text = format!("{MADE_BY}{line}\n");
        self.outputs(&text, &nth);
        let mut said = format!("a stand-in for {}\n", self.prog);
        if self.prog == "mri_log_likelihood" {
            let n: u32 = self.args[2].bytes().map(u32::from).sum();
            said.push_str(&format!("-{}\n", n % 97 + 100));
        }
        (0, said.into_bytes())
    }

    /// The files the program makes.
    fn outputs(&self, text: &str, nth: &dyn Fn(&str, &str) -> String) {
        let subject = self.after("--s").map(|s| {
            let d = (self.env)("SUBJECTS_DIR");
            format!("{d}/{s}")
        });
        let of_subject = |name: &str| {
            let to = format!("{}/{name}", subject.as_deref().unwrap_or("."));
            if let Some(d) = Path::new(&to).parent() {
                let _ = std::fs::create_dir_all(self.cwd.join(d));
            }
            to
        };
        match self.prog {
            "talairach_afd" | "mri_log_likelihood" => {}
            "mri_convert" => {
                // a real volume stays one: recon-all asks for its size
                let from = std::fs::read(self.cwd.join(&self.args[0])).unwrap_or_default();
                let names: Vec<&String> =
                    self.args.iter().filter(|a| a.ends_with(".mgz")).collect();
                let to = names.last().expect("a volume to write");
                if from.starts_with(&[0x1f, 0x8b]) {
                    let _ = std::fs::write(self.cwd.join(to), from);
                } else {
                    self.write(to, text);
                }
            }
            "mri_add_xform_to_header" => {
                let to = self.cwd.join(self.args.last().expect("a volume"));
                if let Ok(b) = std::fs::read(&to) {
                    let _ = std::fs::write(to, b);
                }
            }
            "seg2cc" => self.write(&of_subject("mri/aseg.auto.mgz"), text),
            "mri_vsinus_seg" => self.write(&of_subject("mri/vsinus.mgz"), text),
            "samseg2recon" => self.write(&of_subject("mri/samseg2recon.mgz"), text),
            "fs-synthmorph-reg" => {
                self.write(
                    &of_subject("mri/transforms/synthmorph.1.0mm.1.0mm/warp.mgz"),
                    text,
                );
            }
            "rca-talairach" => {
                self.write(&of_subject("mri/transforms/talairach.xfm"), text);
                self.write(&of_subject("mri/transforms/talairach.xfm.lta"), text);
            }
            "mri_entowm_seg" => {
                self.write(&of_subject("mri/entowm.mgz"), text);
                let t = self.told("ento.txt");
                let t = if t.is_empty() { ENTO } else { &t };
                self.write(&of_subject("stats/entowm.stats"), t);
            }
            "samseg" | "run_samseg" => {
                let to = self.after("--o").or(self.after("-o")).expect("a folder");
                let _ = std::fs::create_dir_all(self.cwd.join(to));
                self.write(&format!("{to}/seg.mgz"), text);
                self.write(&format!("{to}/samseg.talairach.lta"), text);
            }
            _ => {
                let mut any = false;
                for f in [
                    "--o", "-o", "--outlta", "--xfm", "--outmni", "--diff", "--merged",
                ] {
                    if let Some(to) = self.after(f) {
                        self.write(to, text);
                        any = true;
                    }
                }
                if let Some(to) = self.after("--count") {
                    let n = nth("counts.txt", "0");
                    self.write(to, &format!("{n} 100 {n}.0 0.5\n"));
                }
                if let Some(to) = self.after("--vol") {
                    self.write(to, VOLUMES);
                }
                if !any && let Some(to) = self.args.last().filter(|a| !a.starts_with('-')) {
                    self.write(to, text);
                }
                if self.prog == "talairach_avi" {
                    let eta = nth("eta.txt", "0.97123");
                    self.write(
                        "transforms/talairach_avi.log",
                        &format!(
                            "eta,q 0.1 0.2\nsecond partial in parameter space\n1 2 3 4 5 6\n\
                             7 8 9 10 11 12\neta,q {eta} 0.3\n"
                        ),
                    );
                }
            }
        }
    }
}
