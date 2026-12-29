// SPDX-License-Identifier: Apache-2.0
//! The steps from the finished surfaces to the tables, and the labels of the average subject (`specs/recon-all.md` §9, 8 to 12).

use larmorx_fs_core::Stop;
use larmorx_fs_core::files::path_of;

use crate::stage::{Stage, To, Together};
use crate::steps::Step;
use crate::words::{Line, text, words};

const LABELS: usize = 41;
const LONG: usize = 44;

const NO_ETIV: &str =
    "INFO: mri_segstats will not calculate eTIV\n      due to missing talairach.xfm file\n";
/// The labels of the average subject that `mri_label2label` brings to the subject, in the groups that run side by side.
const GROUPS: [&[&str]; 4] = [
    &[
        "BA1_exvivo",
        "BA2_exvivo",
        "BA3a_exvivo",
        "BA3b_exvivo",
        "BA4a_exvivo",
    ],
    &["BA4p_exvivo", "BA6_exvivo", "BA44_exvivo", "BA45_exvivo"],
    &[
        "V1_exvivo",
        "V2_exvivo",
        "MT_exvivo",
        "entorhinal_exvivo",
        "perirhinal_exvivo",
    ],
    &[
        "FG1.mpm.vpnl",
        "FG2.mpm.vpnl",
        "FG3.mpm.vpnl",
        "FG4.mpm.vpnl",
        "hOc1.mpm.vpnl",
        "hOc2.mpm.vpnl",
        "hOc3v.mpm.vpnl",
        "hOc4v.mpm.vpnl",
    ],
];
/// The areas in the order in which the annotations take them.
const AREAS: [&str; 14] = [
    "BA1_exvivo",
    "BA2_exvivo",
    "BA3a_exvivo",
    "BA3b_exvivo",
    "BA4a_exvivo",
    "BA4p_exvivo",
    "BA6_exvivo",
    "BA44_exvivo",
    "BA45_exvivo",
    "V1_exvivo",
    "V2_exvivo",
    "MT_exvivo",
    "perirhinal_exvivo",
    "entorhinal_exvivo",
];

impl Stage<'_> {
    pub fn tables(&mut self) -> Result<(), Stop> {
        self.folding()?;
        self.ribbon()?;
        self.regions(
            Step::CortParc2,
            "Cortical Parc 2",
            "CDaparc",
            "aparc.a2009s",
            "aparc2",
        )?;
        self.regions(
            Step::CortParc3,
            "Cortical Parc 3",
            "DKTaparc",
            "aparc.DKTatlas",
            "aparc2",
        )?;
        self.contrast()?;
        self.hypointensities()?;
        self.segmentations()?;
        self.region_tables()?;
        self.volume_tables()?;
        if self.o.steps.has(Step::BaLabels) {
            self.areas()?;
        }
        self.rest()
    }

    fn each(&self) -> Vec<&'static str> {
        self.o.sides.clone()
    }

    fn folding(&mut self) -> Result<(), Stop> {
        if !self.o.steps.has(Step::CurvStats) {
            return Ok(());
        }
        for h in self.each() {
            self.say(To::ALL, "");
            self.title(LABELS, &format!("Curvature Stats {h}"));
            self.go("surf");
            let line = words![
                "mris_curvature_stats",
                ["-m", "--writeCurvatureFiles", "-G"],
                "-o",
                format!("../stats/{h}.curv.stats"),
                ["-F", "smoothwm"],
                self.x("mris_curvature_stats"),
                &self.subject,
                h,
                "curv",
                "sulc"
            ];
            self.step(&line)?;
            self.touch(&format!("{h}.curvstats"), &line);
        }
        Ok(())
    }

    fn ribbon(&mut self) -> Result<(), Stop> {
        if !self.o.steps.has(Step::CortRibbon) {
            return Ok(());
        }
        self.title(LONG, "Cortical ribbon mask");
        self.go("mri");
        let line = words![
            "mris_volmask",
            ["--aseg_name", "aseg.presurf"],
            ["--label_left_white", "2"],
            ["--label_left_ribbon", "3"],
            ["--label_right_white", "41"],
            ["--label_right_ribbon", "42"],
            "--save_ribbon",
            "--parallel",
            self.o.one_side().map(|h| format!("--{h}-only")),
            self.x("mris_volmask"),
            &self.subject
        ];
        self.step(&line)?;
        self.touch("cortical_ribbon", &line);
        Ok(())
    }

    fn contrast(&mut self) -> Result<(), Stop> {
        if !self.o.steps.has(Step::PctSurfCon) || self.o.base.is_some() {
            return Ok(());
        }
        let mut both = Together::default();
        for h in self.each() {
            self.title(LABELS, &format!("WM/GM Contrast {h}"));
            self.go("scripts");
            let line = words!["pctsurfcon", "--s", &self.subject, format!("--{h}-only")];
            self.next(&mut both);
            self.beside(&mut both, &line)?;
            self.touch(&format!("{h}.pctsurfcon"), &line);
        }
        self.all(both)
    }

    fn hypointensities(&mut self) -> Result<(), Stop> {
        if !self.o.steps.has(Step::HypoRelabel) {
            return Ok(());
        }
        self.title(LABELS, "Relabel Hypointensities");
        self.go("mri");
        let line = if self.o.hypos {
            words![
                "mri_relabel_hypointensities",
                self.side_option(),
                self.x("mri_relabel_hypointensities"),
                "aseg.presurf.mgz",
                "../surf",
                "aseg.presurf.hypos.mgz"
            ]
        } else {
            words!["cp", "aseg.presurf.mgz", "aseg.presurf.hypos.mgz"]
        };
        self.show(&line);
        if line[0] == b"cp" {
            self.clocked(&line)?;
        } else {
            self.work(&line)?;
        }
        self.touch("relabelhypos", &line);
        Ok(())
    }

    /// The segmentations with the cortex: `mri_surf2volseg` and what a table needs of the surfaces.
    fn segmentations(&mut self) -> Result<(), Stop> {
        if self.o.steps.has(Step::Apas2Aseg) {
            self.title(LABELS, "APas-to-ASeg");
            self.go("mri");
            let ribbon = self.at("mri/ribbon.mgz");
            let line = words![
                ["--o", "aseg.mgz"],
                ["--i", "aseg.presurf.hypos.mgz"],
                "--fix-presurf-with-ribbon",
                ribbon
            ];
            self.volume(line, "aseg.mgz", "aseg.presurf.hypos.mgz", None)?;
        }
        let tables = [
            Step::SegStats,
            Step::WmParc,
            Step::ParcStats,
            Step::ParcStats2,
            Step::ParcStats3,
        ];
        if tables.iter().any(|&s| self.o.steps.has(s)) && self.o.one_side().is_none() {
            self.step(&words!["mri_brainvol_stats", "--subject", &self.subject])?;
        }
        if self.o.steps.has(Step::Aparc2Aseg) {
            for (name, first) in [
                ("aparc", [1000, 2000]),
                ("aparc.a2009s", [11100, 12100]),
                ("aparc.DKTatlas", [1000, 2000]),
            ] {
                self.title(LABELS, &format!("AParc-to-ASeg {name}"));
                self.go("mri");
                let made = format!("{name}+aseg.mgz");
                self.volume(
                    words!["--o", &*made, "--label-cortex", ["--i", "aseg.mgz"]],
                    &made,
                    "aseg.mgz",
                    Some((name, first)),
                )?;
            }
        }
        if self.o.steps.has(Step::WmParc) {
            self.title(LABELS, "WMParc");
            self.go("mri");
            let line = words![
                ["--o", "wmparc.mgz"],
                "--label-wm",
                ["--i", "aparc+aseg.mgz"]
            ];
            self.volume(
                line,
                "wmparc.mgz",
                "aparc+aseg.mgz",
                Some(("aparc", [3000, 4000])),
            )?;
            self.wmparc_table()?;
        }
        Ok(())
    }

    fn volume(
        &mut self,
        first: Line,
        made: &str,
        from: &str,
        labels: Option<(&str, [i32; 2])>,
    ) -> Result<(), Stop> {
        let mut sources = words![from];
        let mut line = words!["mri_surf2volseg", first, "--threads", &self.threads];
        for (k, h) in ["lh", "rh"]
            .into_iter()
            .enumerate()
            .filter(|(_, h)| self.o.sides.contains(h))
        {
            let file = |n: String| self.at(&n);
            if let Some((name, first)) = labels {
                let annot = file(format!("label/{h}.{name}.annot"));
                line.extend(words![format!("--{h}-annot"), &annot, first[k].to_string()]);
                sources.push(annot);
            }
            for (option, name) in [
                ("cortex-mask", format!("label/{h}.cortex.label")),
                ("white", format!("surf/{h}.white")),
                ("pial", format!("surf/{h}.pial")),
            ] {
                line.extend(words![format!("--{h}-{option}"), file(name.clone())]);
                sources.push(file(name));
            }
        }
        let key = format!("mri_surf2volseg-{}", made.trim_end_matches(".mgz"));
        line.extend(words![
            self.o.one_side().map(|h| format!("--{h}")),
            self.x(&key)
        ]);
        if self.needed(made, &sources) {
            self.step(&line)?;
            self.touch("apas2aseg", &line);
        } else {
            let word = if made == "wmparc.mgz" { "for" } else { "forf" };
            self.say(To::BOTH, format!("Updated not needed {word} {made}"));
        }
        Ok(())
    }

    /// The estimate of the head's size needs the Talairach transform.
    fn etiv(&mut self) -> Option<&'static str> {
        if self.there(self.at("mri/transforms/talairach.xfm")) {
            return Some("--etiv");
        }
        self.put(To::BOTH, &text![b"\n", NO_ETIV]);
        None
    }

    fn wmparc_table(&mut self) -> Result<(), Stop> {
        self.enter("");
        let etiv = self
            .there(self.at("mri/transforms/talairach.xfm"))
            .then_some("--etiv");
        if etiv.is_none() {
            self.put(To::BOTH, NO_ETIV.as_bytes());
        }
        let table = text![self.home, b"/WMParcStatsLUT.txt"];
        let line = words![
            "mri_segstats",
            self.seed(),
            ["--seg", "mri/wmparc.mgz"],
            ["--sum", "stats/wmparc.stats"],
            ["--pv", "mri/norm.mgz"],
            ["--excludeid", "0"],
            ["--brainmask", "mri/brainmask.mgz"],
            ["--in", "mri/norm.mgz"],
            ["--in-intensity-name", "norm"],
            ["--in-intensity-units", "MR"],
            "--subject",
            &self.subject,
            "--surf-wm-vol",
            "--ctab",
            table,
            etiv,
            self.wmparc_options(),
            self.o.one_side().map(|_| "--no-global-stats")
        ];
        let line = long_seed(line);
        self.step(&line)?;
        self.touch("wmaparc.stats", &line);
        Ok(())
    }

    /// The options of the table of the white matter's regions: FreeSurfer gives it those of `mri_surf2volseg-wmparc` and does not tell them (FS-1836).
    fn wmparc_options(&mut self) -> Line {
        let (own, theirs) = (self.x("mri_segstats"), self.x("mri_surf2volseg-wmparc"));
        if own == theirs {
            return own;
        }
        let reproduce = self.mode().reproduce();
        self.p.note(
            &larmorx_core::defects::FS_1836,
            if reproduce {
                "the options of mri_surf2volseg-wmparc"
            } else {
                "the options of mri_segstats"
            },
        );
        if reproduce { theirs } else { own }
    }

    // ------------------------------------------------------------------ the tables

    fn region_tables(&mut self) -> Result<(), Stop> {
        #[allow(clippy::type_complexity)]
        let all: [(Step, &str, &str, &[(&str, &str)], &str); 3] = [
            (
                Step::ParcStats,
                "Parcellation Stats",
                "aparc",
                &[("aparc.stats", "white"), ("aparc.pial.stats", "pial")],
                "aparcstats",
            ),
            (
                Step::ParcStats2,
                "Parcellation Stats 2",
                "aparc.a2009s",
                &[("aparc.a2009s.stats", "white")],
                "aparcstats2",
            ),
            (
                Step::ParcStats3,
                "Parcellation Stats 3",
                "aparc.DKTatlas",
                &[("aparc.DKTatlas.stats", "white")],
                "aparcstats3",
            ),
        ];
        for (step, name, annot, tables, touch) in all {
            if !self.o.steps.has(step) {
                continue;
            }
            let mut both = Together::default();
            for h in self.each() {
                self.title(LABELS, &format!("{name} {h}"));
                self.go("scripts");
                let colours = match annot.strip_prefix("aparc") {
                    Some(rest) => format!("../label/aparc.annot{rest}.ctab"),
                    None => String::new(),
                };
                let mut last = Vec::new();
                for (table, surface) in tables {
                    last = words![
                        "mris_anatomical_stats",
                        self.th3(),
                        "-mgz",
                        self.o.one_side().map(|_| "-noglobal"),
                        self.o
                            .use_aseg
                            .then(|| words!["-cortex", format!("../label/{h}.cortex.label")]),
                        "-f",
                        format!("../stats/{h}.{table}"),
                        "-b",
                        "-a",
                        format!("../label/{h}.{annot}.annot"),
                        "-c",
                        &*colours,
                        self.x("mris_anatomical_stats"),
                        &self.subject,
                        h,
                        *surface
                    ];
                    self.next(&mut both);
                    self.beside(&mut both, &last)?;
                }
                self.touch(&format!("{h}.{touch}"), &last);
            }
            self.all(both)?;
        }
        Ok(())
    }

    fn th3(&self) -> &'static str {
        if self.o.th3 { "-th3" } else { "-no-th3" }
    }

    fn volume_tables(&mut self) -> Result<(), Stop> {
        if self.o.steps.has(Step::SegStats) {
            self.title(LONG, "ASeg Stats");
            self.go("");
            let there = |s: &Stage, n: &str| s.there(s.at(n));
            let ribbon = there(self, "mri/ribbon.mgz");
            if !ribbon {
                self.put(To::BOTH, b"\nINFO: mri_segstats will not calculate Supratentorial\n      due to missing ribbon.mgz file\n");
            }
            let etiv = self.etiv();
            let both = |s: &Stage, n: &str| {
                ["lh", "rh"]
                    .iter()
                    .all(|h| there(s, &s.gii(&format!("surf/{h}.{n}"))))
            };
            let surfaces = both(self, "white");
            if !surfaces {
                self.put(
                    To::ALL.and(To::STATUS),
                    format!(
                        "\nINFO: {} surfaces not available to mri_segstats.\n\n",
                        self.gii("?h.white")
                    )
                    .as_bytes(),
                );
            }
            let outer = both(self, "pial");
            if surfaces && !outer {
                self.put(
                    To::ALL.and(To::STATUS),
                    format!(
                        "\nINFO: {} surfaces not available to mri_segstats.\n\n",
                        self.gii("?h.pial")
                    )
                    .as_bytes(),
                );
            }
            let holes = both(self, "orig.nofix");
            let table = text![self.home, b"/ASegStatsLUT.txt"];
            let line = words![
                "mri_segstats",
                self.seed(),
                ["--seg", "mri/aseg.mgz"],
                ["--sum", "stats/aseg.stats"],
                ["--pv", "mri/norm.mgz"],
                "--empty",
                ["--brainmask", "mri/brainmask.mgz"],
                "--brain-vol-from-seg",
                ["--excludeid", "0"],
                "--excl-ctxgmwm",
                ribbon.then_some("--supratent"),
                "--subcortgray",
                ["--in", "mri/norm.mgz"],
                ["--in-intensity-name", "norm"],
                ["--in-intensity-units", "MR"],
                etiv
            ];
            let line = words![
                line,
                surfaces.then_some("--surf-wm-vol"),
                (surfaces && outer)
                    .then_some(vec![b"--surf-ctx-vol".to_vec(), b"--totalgray".to_vec()]),
                holes.then_some("--euler"),
                "--ctab",
                table,
                "--subject",
                &self.subject,
                self.x("mri_segstats"),
                self.o.one_side().map(|_| "--no-global-stats")
            ];
            let line = long_seed(line);
            self.step(&line)?;
            self.touch("segstats", &line);
        }
        if self.o.steps.has(Step::AparcAsegStats) {
            self.title(LONG, "AParcASeg Stats");
            let etiv = self
                .there(self.at("mri/transforms/talairach.xfm"))
                .then_some("--etiv");
            if etiv.is_none() {
                self.put(To::BOTH, NO_ETIV.as_bytes());
            }
            self.go("");
            let line = words![
                "mri_segstats",
                self.seed(),
                ["--seg", "mri/aparc+aseg.mgz"],
                ["--sum", "stats/aparc+aseg.stats"],
                ["--pv", "mri/norm.mgz"],
                ["--excludeid", "0"],
                "--ctab-default",
                "--empty",
                "--brain-vol-from-seg",
                ["--brainmask", "mri/brainmask.mgz"],
                ["--in", "mri/norm.mgz"],
                ["--in-intensity-name", "norm"],
                ["--in-intensity-units", "MR"],
                "--subject",
                &self.subject,
                etiv,
                self.x("mri_segstats"),
                self.o.one_side().map(|_| "--no-global-stats")
            ];
            let line = long_seed(line);
            self.step(&line)?;
            self.touch("aparc+aseg.stats", &line);
        }
        Ok(())
    }

    // ------------------------------------------------------------------ the labels of the average subject

    /// `fsaverage` in the subjects' folder: a link to FreeSurfer's where it is missing.
    fn average_subject(&mut self) -> Result<(), Stop> {
        self.linked_subject("fsaverage")
    }

    fn linked_subject(&mut self, name: &str) -> Result<(), Stop> {
        let place = text![self.subjects, b"/", name];
        if path_of(&place).exists() {
            return Ok(());
        }
        let from = text![self.home, b"/subjects/", name];
        self.say(
            To::ALL,
            format!("INFO: {name} subject does not exist in SUBJECTS_DIR"),
        );
        self.say(
            To::ALL,
            format!("INFO: Creating symlink to {name} subject..."),
        );
        self.last = text![b"ln -s ", from];
        self.put(
            To::ALL,
            &text![b"\n cd ", self.subjects, b"; ln -s ", from, b"; cd - \n\n"],
        );
        if self.o.dry {
            return Ok(());
        }
        match self.link(&from, &place, false) {
            Ok(()) => Ok(()),
            Err(text) => {
                self.put(To::BOTH, &text);
                Err(self.failed())
            }
        }
    }

    fn areas(&mut self) -> Result<(), Stop> {
        self.go("label");
        self.average_subject()?;
        for h in self.each() {
            self.title(LONG, &format!("BA_exvivo Labels {h}"));
            for group in GROUPS {
                self.average_labels(h, group, "")?;
            }
            let colours = |s: &mut Stage,
                           table: &str,
                           name: &str,
                           end: &str,
                           first: bool|
             -> Result<(), Stop> {
                let table = text![s.home, b"/average/", table];
                let areas: &[&str] = if first { GROUPS[3] } else { &AREAS };
                let labels: Line = areas
                    .iter()
                    .flat_map(|a| words!["--l", format!("{h}.{a}{end}.label")])
                    .collect();
                let line = if first {
                    words![
                        "mris_label2annot",
                        "--s",
                        &s.subject,
                        "--ctab",
                        table,
                        "--hemi",
                        h,
                        "--a",
                        name,
                        "--maxstatwinner",
                        "--noverbose",
                        labels
                    ]
                } else {
                    words![
                        "mris_label2annot",
                        "--s",
                        &s.subject,
                        "--hemi",
                        h,
                        "--ctab",
                        table,
                        labels,
                        "--a",
                        name,
                        "--maxstatwinner",
                        "--noverbose"
                    ]
                };
                s.step(&line)
            };
            // (without a word, unlike the two below)
            if !self.o.dry {
                self.aside(&words!["rm", "-f", format!("{h}.mpm.vpnl.annot")]);
            }
            colours(self, "colortable_vpnl.txt", "mpm.vpnl", "", true)?;
            for group in [GROUPS[0], GROUPS[1], GROUPS[2]] {
                self.average_labels(h, group, ".thresh")?;
            }
            self.without(&format!("./{h}.BA_exvivo.annot"))?;
            colours(self, "colortable_BA.txt", "BA_exvivo", "", false)?;
            self.without(&format!("./{h}.BA_exvivo.thresh.annot"))?;
            colours(
                self,
                "colortable_BA_thresh.txt",
                "BA_exvivo.thresh",
                ".thresh",
                false,
            )?;
            for name in ["BA_exvivo", "BA_exvivo.thresh"] {
                let alone = |first: bool| {
                    self.o
                        .one_side()
                        .filter(|_| first == (name == "BA_exvivo"))
                        .map(|_| "-noglobal")
                };
                let line = words![
                    "mris_anatomical_stats",
                    self.th3(),
                    "-mgz",
                    alone(true),
                    "-f",
                    format!("../stats/{h}.{name}.stats"),
                    alone(false),
                    "-b",
                    "-a",
                    format!("./{h}.{name}.annot"),
                    "-c",
                    format!("./{name}.ctab"),
                    self.x("mris_anatomical_stats"),
                    &self.subject,
                    h,
                    "white"
                ];
                self.step(&line)?;
            }
        }
        Ok(())
    }

    /// An annotation of an earlier run goes before it is made again.
    fn without(&mut self, name: &str) -> Result<(), Stop> {
        if self.o.dry {
            return Ok(());
        }
        self.free(name.as_bytes())?;
        if std::fs::remove_file(path_of(&self.here(name.as_bytes()))).is_ok() {
            self.put(To::OUT, format!("removed '{name}'\n").as_bytes());
        }
        Ok(())
    }

    /// Labels of the average subject on the subject's own surface.
    fn average_labels(&mut self, h: &str, names: &[&str], end: &str) -> Result<(), Stop> {
        let mut together = Together::default();
        for name in names {
            let label = text![
                self.subjects,
                b"/fsaverage/label/",
                h,
                b".",
                name,
                end,
                b".label"
            ];
            let missing = !path_of(&label).exists();
            // (the average subject's link is only told with `-dontrun`: FreeSurfer's script then misses the labels behind it)
            let told = self.o.dry && !path_of(&text![self.subjects, b"/fsaverage"]).exists();
            if missing && told {
                let reproduce = self.mode().reproduce();
                let what = if reproduce {
                    "the end at the average subject's first label"
                } else {
                    "the list of commands goes on"
                };
                self.p.note(&larmorx_core::defects::FS_2449, what);
            }
            if missing && !(told && !self.mode().reproduce()) {
                let text = text![
                    b"ERROR: Label ", name, b" does not exist in SUBJECTS_DIR fsaverage!\n       The fsaverage link probably points to an older freesurfer version\n ", label
                ];
                let rule = "-".repeat(73);
                self.put(To::BOTH, &text![rule, b"\n"]);
                self.say(To::ALL, text);
                self.put(To::BOTH, &text![rule, b"\n"]);
                return Err(self.failed());
            }
            let line = words![
                "mri_label2label",
                ["--srcsubject", "fsaverage"],
                "--srclabel",
                label,
                "--trgsubject",
                &self.subject,
                "--trglabel",
                format!("./{h}.{name}{end}.label"),
                "--hemi",
                h,
                ["--regmethod", "surface"],
                self.x("mri_label2label")
            ];
            self.next(&mut together);
            self.beside(&mut together, &line)?;
        }
        self.all(together)
    }

    /// `-termscript`: each in the subjects' folder with the subject as its argument.
    pub fn last_scripts(&mut self) -> Result<(), Stop> {
        if self.o.term.is_empty() {
            return Ok(());
        }
        self.say(To::BOTH, "Running termination scripts ---------------");
        for script in self.o.term.clone() {
            self.folder = self.subjects.clone();
            self.say(
                To::BOTH,
                text![b"Termination script ", script, b" --------------"],
            );
            let now = self.now();
            self.say(To::BOTH, now);
            self.say(To::BOTH, text![b"cd ", self.subjects]);
            let line = words![script, &self.subject];
            self.say(To::BOTH, line.join(&b' '));
            self.work(&line)?;
        }
        self.say(To::BOTH, "---------------------------------");
        self.say(To::BOTH, "Done with termination scripts ");
        Ok(())
    }

    /// What few calls ask for.
    fn rest(&mut self) -> Result<(), Stop> {
        if self.o.steps.has(Step::LabelV1) {
            self.primary()?;
        }
        if self.o.steps.has(Step::ExvivoEcAvg) {
            self.entorhinal()?;
        }
        if self.o.steps.has(Step::Lgi) {
            self.gyrification()?;
        }
        if self.o.steps.has(Step::Qcache) {
            self.cache()?;
        }
        if self.o.steps.has(Step::VnoCheck) {
            let mut both = Together::default();
            for h in self.each() {
                self.title(LABELS, &format!("Vno Match Check {h}"));
                self.go("scripts");
                self.next(&mut both);
                let line = words!["vno_match_check", &self.subject, h];
                self.beside(&mut both, &line)?;
                self.touch(&format!("{h}.vnomatchcheck"), &line);
            }
            self.all(both)?;
        }
        if self.o.steps.has(Step::Subfields) {
            self.subfields()?;
        }
        Ok(())
    }

    /// `-label-v1`: the primary visual cortex, predicted from the folds.
    fn primary(&mut self) -> Result<(), Stop> {
        for h in self.each() {
            self.title(LABELS, &format!("Label V1 {h}"));
            self.enter("label");
            if !path_of(&text![self.subjects, b"/V1_average"]).exists() {
                self.enter("mri");

                self.say(
                    To::OUT,
                    "ERROR: V1_average subject does not exist in SUBJECTS_DIR!",
                );
                return Err(self.failed());
            }
            let line = words!["predict_v1.sh", &self.subject, h];
            self.step(&line)?;
        }
        Ok(())
    }

    /// `-label-exvivo-ec-avg`: the entorhinal cortex of the average of heads that were scanned after death.
    fn entorhinal(&mut self) -> Result<(), Stop> {
        self.go("label");
        for h in self.each() {
            self.title(LONG, &format!("Ex-vivo Entorhinal Cortex Label {h}"));
            let name = format!("{h}.EC_average");
            self.linked_subject(&name)?;
            let line = words![
                "mris_spherical_average",
                ["-erode", "1"],
                ["-orig", "white"],
                ["-t", "0.4"],
                "-o",
                &self.subject,
                "label",
                format!("{h}.entorhinal"),
                h,
                "sphere.reg",
                name,
                format!("{h}.EC_exvivo_average.label")
            ];
            self.step(&line)?;
            let line = words![
                "mris_anatomical_stats",
                self.th3(),
                "-mgz",
                "-f",
                format!("../stats/{h}.EC_exvivo_average.stats"),
                "-b",
                "-l",
                format!("./{h}.EC_exvivo_average.label"),
                &self.subject,
                h,
                "white"
            ];
            self.step(&line)?;
        }
        Ok(())
    }

    /// `-lgi`: how folded the outer surface is around each point.
    fn gyrification(&mut self) -> Result<(), Stop> {
        self.go("surf");
        let mut both = Together::default();
        for h in self.each() {
            self.title(LONG, &format!("Local Gyrification Index {h}"));
            self.next(&mut both);
            self.beside(
                &mut both,
                &words!["mris_compute_lgi", "--i", format!("{h}.pial")],
            )?;
        }
        self.all(both)
    }

    /// `-qcache`: every measure on the average subject, smoothed at several widths.
    fn cache(&mut self) -> Result<(), Stop> {
        let c = self.o.cache.clone();
        let usual = [
            "thickness",
            "area",
            "area.pial",
            "volume",
            "curv",
            "sulc",
            "white.K",
            "white.H",
            "jacobian_white",
            "w-g.pct.mgh",
        ];
        let measures = if c.measures.is_empty() {
            words![usual]
        } else {
            c.measures.clone()
        };
        let widths = c.widths.last().map_or_else(
            || words![["0", "5", "10", "15", "20", "25"]],
            |w| vec![w.clone()],
        );
        let target = c.target.clone().unwrap_or_else(|| b"fsaverage".to_vec());
        if c.target.is_none() {
            self.average_subject()?;
        }
        let folder = c.folder.clone();
        let mut both = Together::default();
        for h in self.each() {
            for measure in &measures {
                let name = String::from_utf8_lossy(&text![
                    b"Qdec Cache preproc ",
                    h,
                    b" ",
                    measure,
                    b" ",
                    target
                ])
                .into_owned();
                self.title(LONG, &name);
                self.go("surf");
                let made = text![h, b".", measure, b".", target, b".mgh"];
                let line = words![
                    "mris_preproc",
                    "--s",
                    &self.subject,
                    "--hemi",
                    h,
                    folder.as_ref().map(|f| words!["--measdir", f]),
                    "--meas",
                    measure,
                    "--target",
                    &target,
                    "--out",
                    made
                ];
                self.next(&mut both);
                self.beside(&mut both, &line)?;
            }
        }
        self.all(both)?;
        let mut both = Together::default();
        let (mut done, mut last) = (Vec::new(), Vec::new());
        for h in self.each() {
            for measure in &measures {
                for width in &widths {
                    let name = String::from_utf8_lossy(&text![
                        b"Qdec Cache surf2surf ",
                        h,
                        b" ",
                        measure,
                        b" fwhm",
                        width,
                        b" ",
                        target
                    ])
                    .into_owned();
                    self.title(LONG, &name);
                    self.enter("surf");
                    let from = text![h, b".", measure, b".", target, b".mgh"];
                    let made = text![h, b".", measure, b".fwhm", width, b".", target, b".mgh"];
                    let line = words![
                        "mri_surf2surf",
                        "--prune",
                        "--s",
                        &target,
                        "--hemi",
                        h,
                        "--fwhm",
                        width,
                        "--sval",
                        from,
                        "--tval",
                        made,
                        (!c.everywhere).then_some("--cortex")
                    ];
                    self.next(&mut both);
                    self.beside(&mut both, &line)?;
                    done.push(text![h, b".", measure, b".", width, b".qcache"]);
                    last = line;
                }
            }
        }
        self.all(both)?;
        for name in done {
            self.touch(&String::from_utf8_lossy(&name), &last);
        }
        Ok(())
    }

    fn subfields(&mut self) -> Result<(), Stop> {
        self.say(
            To::BOTH,
            "Running subfield segmentation scripts ---------------",
        );
        for script in [
            "segmentHA_T1.sh",
            "segmentThalamicNuclei.sh",
            "segmentBS.sh",
        ] {
            let now = self.now();
            self.say(
                To::BOTH,
                text![b"#@# ", script, b" ", now, b" --------------"],
            );
            self.say(To::BOTH, now);
            self.enter("mri");
            let folder = self.at("mri");
            self.say(To::BOTH, text![b"cd ", folder]);
            let line = words![script, &self.subject];
            self.say(To::BOTH, line.join(&b' '));
            self.work(&line)?;
        }
        self.say(To::BOTH, "---------------------------------");
        self.say(To::BOTH, "Done with subfield scripts ");
        Ok(())
    }
}

/// `mri_segstats` has its seed after two dashes.
fn long_seed(mut line: Line) -> Line {
    for word in line.iter_mut().take(2).filter(|w| *w == b"-seed") {
        *word = b"--seed".to_vec();
    }
    line
}
