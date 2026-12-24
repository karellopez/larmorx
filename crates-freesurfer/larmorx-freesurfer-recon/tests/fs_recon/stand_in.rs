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
//! nothing; `/<text>` for `<n>`: each call with that text in its arguments, for programs that run side by side),
//! `euler.txt` (the defect index `mris_euler_number` finds at each call), `eta.txt` (the agreement of each call of `talairach_avi` with its atlas), `counts.txt` (the voxels
//! each call of `mri_binarize --count` finds), `ento.txt` (`mri_entowm_seg`'s table).

use std::io::Write;
use std::path::Path;

/// The programs that are replaced.
pub const PROGRAMS: &[&str] = &[
    "AntsDenoiseImageFs",
    "bbregister",
    "conf2hires",
    "defect2seg",
    "fs-synthmorph-reg",
    "label-cortex",
    "lta_convert",
    "mri_add_xform_to_header",
    "mri_binarize",
    "mri_brainvol_stats",
    "mri_ca_label",
    "mri_ca_normalize",
    "mri_ca_register",
    "mri_concatenate_lta",
    "mri_convert",
    "mri_deface",
    "mri_edit_wm_with_aseg",
    "mri_em_register",
    "mri_entowm_seg",
    "mri_fill",
    "mri_gcut",
    "mri_label2label",
    "mri_log_likelihood",
    "mri_mask",
    "mri_mcadura_seg",
    "mri_motion_correct.fsl",
    "mri_normalize",
    "mri_nu_correct.mni",
    "mri_pretess",
    "mri_relabel_hypointensities",
    "mri_remove_neck",
    "mri_robust_template",
    "mri_seg_diff",
    "mri_segment",
    "mri_segstats",
    "mri_stopmask",
    "mri_surf2surf",
    "mri_surf2volseg",
    "mri_synthseg",
    "mri_synthsr",
    "mri_synthstrip",
    "mri_tessellate",
    "mri_vol2vol",
    "mri_vsinus_seg",
    "mri_watershed",
    "mris_anatomical_stats",
    "mris_apply_reg",
    "mris_autodet_gwstats",
    "mris_ca_label",
    "mris_compute_lgi",
    "mris_curvature",
    "mris_curvature_stats",
    "mris_euler_number",
    "mris_extract_main_component",
    "mris_fix_topology",
    "mris_inflate",
    "mris_jacobian",
    "mris_label2annot",
    "mris_place_surface",
    "mris_preproc",
    "mris_register",
    "mris_remesh",
    "mris_remove_intersection",
    "mris_reposition_surface",
    "mris_smooth",
    "mris_sphere",
    "mris_spherical_average",
    "mris_topo_fixer",
    "mris_volmask",
    "mrisp_paint",
    "my-script",
    "pctsurfcon",
    "predict_v1.sh",
    "rca-surfreg",
    "rca-talairach",
    "run_samseg",
    "samseg",
    "samseg2recon",
    "seg2cc",
    "segmentBS.sh",
    "segmentHA_T1.sh",
    "segmentThalamicNuclei.sh",
    "talairach",
    "talairach_afd",
    "talairach_avi",
    "topofit",
    "vertexvol",
    "vno_match_check",
];

/// The programs of the longitudinal stream's start that are replaced too.
pub const LONGITUDINAL: &[&str] = &[
    "mri_diff",
    "mri_fuse_segmentations",
    "mri_map_cpdat",
    "mri_robust_register",
    "tkregister2_cmdl",
];

/// Whether `prog` is replaced.
pub fn plays(prog: &str) -> bool {
    PROGRAMS.contains(&prog) || LONGITUDINAL.contains(&prog)
}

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
            let this = |n: &str| match n.strip_prefix('/') {
                Some(t) => line.contains(t),
                None => n == (before + 1).to_string(),
            };
            if w.len() == 3 && w[0] == self.prog && this(w[1]) {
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
        if self.prog == "mris_euler_number" {
            said.push_str(&format!("total defect index = {}\n", nth("euler.txt", "0")));
        }
        if self.prog == "mri_diff" {
            said.push_str("12.5 sum of squared differences\n");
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
            "talairach_afd" | "mri_log_likelihood" | "mris_euler_number" | "vno_match_check"
            | "my-script" | "mri_diff" => {}
            // (a transform and a scale for each image)
            "mri_robust_template" => {
                for flag in ["--lta", "--iscaleout"] {
                    let after = self.args.iter().skip_while(|a| *a != flag).skip(1);
                    for to in after.take_while(|a| !a.starts_with("--")) {
                        self.write(to, text);
                    }
                }
                // (a real volume when its first image is one: recon-all asks for its size)
                let from = self.after("--mov").expect("a volume");
                let from = std::fs::read(self.cwd.join(from)).unwrap_or_default();
                let to = self.after("--template").expect("a volume");
                if from.starts_with(&[0x1f, 0x8b]) {
                    let _ = std::fs::write(self.cwd.join(to), from);
                } else {
                    self.write(to, text);
                }
            }
            "mri_robust_register" => {
                for f in ["--lta", "--halfmov", "--halfmovlta"] {
                    if let Some(to) = self.after(f) {
                        self.write(to, text);
                    }
                }
            }
            "mri_map_cpdat" => self.write(self.after("-out").expect("a file"), text),
            "tkregister2_cmdl" => {
                self.write(self.after("--reg").expect("a file"), text);
                self.write(self.after("--ltaout").expect("a file"), text);
            }
            "mris_anatomical_stats" => {
                self.write(self.after("-f").expect("a table"), text);
            }
            "mris_curvature_stats" => self.write(self.after("-o").expect("a table"), text),
            "mris_volmask" => {
                let d = (self.env)("SUBJECTS_DIR");
                let s = self.args.last().expect("a subject");
                self.write(&format!("{d}/{s}/mri/ribbon.mgz"), text);
            }
            "mri_brainvol_stats" => {
                let d = (self.env)("SUBJECTS_DIR");
                self.write(&format!("{d}/{}/stats/brainvol.stats", self.args[1]), text);
            }
            "mris_label2annot" => {
                let of = |f: &str| self.after(f).expect("a word").to_owned();
                self.write(
                    &of_subject(&format!("label/{}.{}.annot", of("--hemi"), of("--a"))),
                    text,
                );
            }
            "pctsurfcon" => {
                let h = self.args[2].trim_matches('-').trim_end_matches("-only");
                self.write(&of_subject(&format!("surf/{h}.w-g.pct.mgh")), text);
            }
            "predict_v1.sh" => {
                let h = self.after("-h").expect("a hemisphere");
                self.write(&format!("{h}.v1.prob.label"), text);
            }
            "mris_compute_lgi" => {
                self.write(&format!("{}_lgi", self.args[1]), text);
            }
            "segmentBS.sh" | "segmentHA_T1.sh" | "segmentThalamicNuclei.sh" => {
                let d = (self.env)("SUBJECTS_DIR");
                self.write(&format!("{d}/{}/mri/{}.mgz", self.args[0], self.prog), text);
            }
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
            "vertexvol" => {
                let h = if self.args.iter().any(|a| a == "--lh") {
                    "lh"
                } else {
                    "rh"
                };
                self.write(&of_subject(&format!("surf/{h}.area.mid")), text);
                self.write(&of_subject(&format!("surf/{h}.volume")), text);
            }
            "label-cortex" => {
                let hemi = self.args[2].trim_start_matches('-');
                self.write(&of_subject(&format!("label/{hemi}.cortex.label")), text);
            }
            "defect2seg" => self.write(&of_subject("mri/surface.defects.mgz"), text),
            "rca-surfreg" | "topofit" | "conf2hires" => {
                let one = ["lh", "rh"].map(|h| self.args.iter().any(|a| a == &format!("--{h}")));
                let name = match self.prog {
                    "rca-surfreg" => "sphere.reg",
                    "topofit" => "orig",
                    _ => "white",
                };
                for (k, h) in ["lh", "rh"].iter().enumerate() {
                    if one[k] || one == [false, false] {
                        self.write(&of_subject(&format!("surf/{h}.{name}")), text);
                    }
                }
            }
            "mris_fix_topology" | "mris_topo_fixer" => {
                let name = self.after("-out").or(self.after("-out_name"));
                let [.., subject, hemi] = self.args else {
                    return;
                };
                let d = (self.env)("SUBJECTS_DIR");
                self.write(
                    &format!("{d}/{subject}/surf/{hemi}.{}", name.expect("a name")),
                    text,
                );
            }
            "mris_curvature" => {
                let of = self.args.last().expect("a surface");
                let gii = (self.env)("FS_GII");
                self.write(&format!("{of}.H{gii}"), text);
                self.write(&format!("{of}.K{gii}"), text);
            }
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
                    // (lta_convert's target volume first: never newer than the transform)
                    "--trg",
                    "--o",
                    "-o",
                    "--outlta",
                    "--xfm",
                    "--outmni",
                    "--diff",
                    "--merged",
                    "--output",
                    "--lta",
                    "-jacobian",
                    "--trglabel",
                    "--sum",
                    "--tval",
                    "--out",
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
