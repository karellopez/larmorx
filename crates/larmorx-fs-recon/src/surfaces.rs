// SPDX-License-Identifier: Apache-2.0
//! The steps on the surfaces (`specs/recon-all.md` §9, 1 to 7).

use larmorx_core::defects::{FS_1832, FS_1834, FS_2458};
use larmorx_fs_core::Stop;
use larmorx_fs_core::files::path_of;

use crate::stage::{Stage, To, Together};
use crate::steps::Step;
use crate::words::{Line, text, words};

/// The rule above a step's name.
pub(crate) const LONG: usize = 44;
const LABELS: usize = 41;
/// The atlas of the cortex's folds.
pub(crate) const FOLDS: &str = "folding.atlas.acfb40.noaparc.i12.2016-08-02.tif";

impl Stage<'_> {
    pub fn surfaces(&mut self) -> Result<(), Stop> {
        if !self.long() {
            self.first_surfaces()?;
            self.topology()?;
        }
        self.white_first()?;
        self.second_surfaces()?;
        self.spheres()?;
        self.regions(Step::CortParc, "Cortical Parc", "DKaparc", "aparc", "aparc")?;
        self.final_surfaces()?;
        self.second_image()?;
        self.measures()
    }

    pub fn sides(&self) -> Vec<&'static str> {
        self.o.sides.clone()
    }

    /// The folder of a step that tells it, with its command, only when it has something to do.
    fn told_folder(&mut self, name: &str) {
        self.enter(name);
        let folder = self.at(name);
        self.say(To::ALL, text![b"cd ", folder]);
    }

    // ------------------------------------------------------------------ 1: from the filled volume to the sphere of the first surface

    fn first_surfaces(&mut self) -> Result<(), Stop> {
        if self.o.steps.has(Step::Tessellate) {
            for (h, value) in [("lh", "255"), ("rh", "127")] {
                if self.sides().contains(&h) {
                    self.tessellate(h, value)?;
                }
            }
        }
        let steps = [
            (Step::Smooth1, "Smooth1"),
            (Step::Inflate1, "Inflation1"),
            (Step::QSphere, "QSphere"),
        ];
        for (step, name) in steps {
            if !self.o.steps.has(step) {
                continue;
            }
            let mut both = Together::default();
            for h in self.sides() {
                self.title(LONG, &format!("{name} {h}"));
                self.go("scripts");
                let surf = |n: &str| format!("../surf/{h}.{n}");
                let (line, touch) = match step {
                    Step::Smooth1 => (
                        words![
                            "mris_smooth",
                            "-nw",
                            self.seed(),
                            self.x("mris_smooth"),
                            surf("orig.nofix"),
                            surf("smoothwm.nofix")
                        ],
                        "smoothwm1",
                    ),
                    Step::Inflate1 => (
                        words![
                            "mris_inflate",
                            "-no-save-sulc",
                            self.x("mris_inflate"),
                            surf("smoothwm.nofix"),
                            surf("inflated.nofix")
                        ],
                        "inflate1",
                    ),
                    _ => (
                        words![
                            "mris_sphere",
                            ["-q", "-p", "6", "-a", "128"],
                            self.seed(),
                            self.x("mris_sphere"),
                            surf("inflated.nofix"),
                            surf("qsphere.nofix")
                        ],
                        "qsphere",
                    ),
                };
                self.next(&mut both);
                self.beside(&mut both, &line)?;
                self.touch(&format!("{h}.{touch}"), &line);
            }
            self.all(both)?;
        }
        Ok(())
    }

    fn tessellate(&mut self, h: &str, value: &str) -> Result<(), Stop> {
        self.title(LONG, &format!("Tessellate {h}"));
        self.go("scripts");
        let filled = format!("../mri/filled-pretess{value}.mgz");
        let brain = if self.o.normed {
            "../mri/norm.mgz"
        } else {
            "../mri/brain.mgz"
        };
        self.step(&words![
            "mri_pretess",
            self.x("mri_pretess"),
            "../mri/filled.mgz",
            value,
            brain,
            &*filled
        ])?;
        let fine = format!("../surf/{h}.orig.nofix");
        let made = if self.o.given.decimate {
            format!("{fine}.predec")
        } else {
            fine.clone()
        };
        self.step(&words![
            "mri_tessellate",
            self.x("mri_tessellate"),
            &*filled,
            value,
            &*made
        ])?;
        self.step(&words!["rm", "-f", &*filled])?;
        let mut line = words![
            "mris_extract_main_component",
            self.x("mris_extract_main_component"),
            &*made,
            &*made
        ];
        self.step(&line)?;
        if self.o.given.decimate {
            let area = self
                .o
                .given
                .face_area
                .clone()
                .unwrap_or_else(|| b"0.5".to_vec());
            line = words![
                "mris_remesh",
                "--desired-face-area",
                area,
                "--input",
                made,
                "--output",
                fine
            ];
            self.step(&line)?;
        }
        self.touch(&format!("{h}.tessellate"), &line);
        Ok(())
    }

    // ------------------------------------------------------------------ 2: the topology

    fn topology(&mut self) -> Result<(), Stop> {
        if !self.o.steps.has(Step::Fix) {
            return Ok(());
        }
        let out = if self.o.given.no_remesh {
            "orig"
        } else {
            "orig.premesh"
        };
        let sides = self.sides();

        self.enter("scripts");
        let (mut failed, first) = if self.o.new_fixer {
            (sides.clone(), Vec::new())
        } else {
            (Vec::new(), sides.clone())
        };
        let mut both = Together::default();
        for h in &first {
            self.title(0, &format!("Fix Topology {h}"));
            let line = words![
                "mris_fix_topology",
                ["-threads", "1"],
                "-mgz",
                "-sphere",
                self.gii("qsphere.nofix"),
                "-inflated",
                self.gii("inflated.nofix"),
                "-orig",
                self.gii("orig.nofix"),
                "-out",
                out,
                self.o.genetic.then_some("-ga"),
                self.o.diagonal_only.then_some("-diagnose"),
                self.seed(),
                self.x("mris_fix_topology"),
                &self.subject,
                *h
            ];
            self.next(&mut both);
            self.beside(&mut both, &line)?;
        }
        self.all(both)?;
        for h in &first {
            let line = words!["mris_euler_number", self.gii(&format!("../surf/{h}.{out}"))];
            self.show(&line);
            if self.o.dry {
                continue;
            }
            let (defects, said, status) = self.defects(&line)?;
            if defects != 0 {
                self.say(
                    To::BOTH,
                    format!("mris_fix_topology failed on {h}! (euler number != 2)"),
                );
                self.say(To::BOTH, format!("Trying new mris_topo_fixer on {h}..."));
                self.step(&words![
                    "cp",
                    self.gii(&format!("../surf/{h}.orig.nofix")),
                    self.gii(&format!("../surf/{h}.{out}"))
                ])?;
                failed.push(h);
            }
            self.put(To::BOTH, &said);
            if status != 0 {
                return Err(self.failed());
            }
        }
        if !self.o.dry && !self.o.new_fixer {
            let line = words![
                "defect2seg",
                "--s",
                &self.subject,
                self.o.one_side().map(|h| format!("--{h}-only")),
                (!self.o.given.no_defects_cortex).then_some("--cortex")
            ];
            self.work(&line)?;
        }
        for h in failed {
            for name in ["qsphere", "smoothwm"] {
                self.step(&words![
                    "cp",
                    format!("../surf/{h}.{name}.nofix"),
                    format!("../surf/{h}.{name}")
                ])?;
            }
            let line = words![
                "mris_topo_fixer",
                ["-orig_name", "orig.nofix"],
                "-out_name",
                out,
                "-mgz",
                "-warnings",
                self.seed(),
                self.x("mris_topo_fixer"),
                &self.subject,
                h
            ];
            self.step(&line)?;
        }
        if !self.o.given.no_remesh {
            for h in &sides {
                let surf = |n: &str| self.at(&format!("surf/{h}.{n}"));
                let line = words![
                    "mris_remesh",
                    "--remesh",
                    ["--iters", "3"],
                    "--input",
                    surf("orig.premesh"),
                    "--output",
                    surf("orig"),
                    self.x("mris_remesh-quality")
                ];
                self.step(&line)?;
            }
        }
        for h in &sides {
            self.go("scripts");
            let orig = format!("../surf/{h}.orig");
            self.step(&words![
                "mris_remove_intersection",
                self.x("mris_remove_intersection"),
                &*orig,
                &*orig
            ])?;
            let line = words!["rm", "-f", format!("../surf/{h}.inflated")];
            self.step(&line)?;
            self.touch(&format!("{h}.topofix"), &line);
        }
        Ok(())
    }

    /// `mris_euler_number`: the surface's defects.
    fn defects(&mut self, line: &Line) -> Result<(i64, Vec<u8>, i32), Stop> {
        let (said, status) = self.heard(line)?;
        let text = String::from_utf8_lossy(&said).into_owned();
        let count = text
            .lines()
            .find_map(|l| l.strip_prefix("total defect index = "))
            .and_then(|w| w.trim().parse().ok());
        Ok((count.unwrap_or(0), said, status))
    }

    // ------------------------------------------------------------------ 3: the first white surface

    /// The folder and the command, told in any case; run where the file is old.
    pub fn made(
        &mut self,
        target: &str,
        sources: &[Vec<u8>],
        line: &Line,
        touch: &str,
    ) -> Result<(), Stop> {
        self.told_folder("mri");
        let needed = self.needed(target, sources);
        if !needed && line[0] == b"mris_autodet_gwstats" {
            self.tell(line);
            self.say(To::ALL, "  Update not needed");
            return Ok(());
        }
        self.fresh(target.as_bytes(), sources, line)?;
        if needed && !touch.is_empty() && !self.o.dry {
            self.touch(touch, line);
        }
        Ok(())
    }

    fn white_first(&mut self) -> Result<(), Stop> {
        let sides = self.sides();
        if self.o.steps.has(Step::AutoDetect) {
            for h in &sides {
                self.quiet_title(&format!("AutoDetGWStats {h}"));
                let surf = if self.o.given.no_remesh || self.long() {
                    "orig"
                } else {
                    "orig.premesh"
                };
                let (limits, surf) = (
                    format!("../surf/autodet.gw.stats.{h}.dat"),
                    format!("../surf/{h}.{surf}"),
                );
                let option =
                    |flag: &str, value: &Option<Vec<u8>>| value.as_ref().map(|v| words![flag, v]);
                let line = words![
                    "mris_autodet_gwstats",
                    "--o",
                    &*limits,
                    ["--i", "brain.finalsurfs.mgz"],
                    ["--wm", "wm.mgz"],
                    "--surf",
                    &*surf,
                    option("-wlo", &self.o.wlo),
                    option("-ghi", &self.o.ghi),
                    self.x("mris_autodet_gwstats")
                ];
                let from = words!["brain.finalsurfs.mgz", "wm.mgz", surf];
                self.made(&limits, &from, &line, &format!("{h}.autodet.gw.stats"))?;
            }
        }
        let placed = self.o.steps.has(Step::WhitePreaparc) || self.o.steps.has(Step::White);
        if self.o.steps.has(Step::StopMask) && placed {
            self.stop_mask()?;
        }
        if self.o.steps.has(Step::WhitePreaparc) {
            for h in &sides {
                self.first_white(h)?;
            }
        }
        if self.o.steps.has(Step::CortexLabel) {
            for h in &sides {
                self.cortex(h)?;
            }
        }
        Ok(())
    }

    pub fn segmentation(&self) -> &'static str {
        if self.o.given.synthseg_surf {
            "synthseg.rca.mgz"
        } else {
            "aseg.presurf.mgz"
        }
    }

    fn stop_mask(&mut self) -> Result<(), Stop> {
        self.quiet_title("StopMaskSCM");
        let at = |n: &str| self.at(&format!("mri/{n}"));
        let (made, aseg, wm, brain) = (
            at("stopmask.scm.mgz"),
            at("aseg.presurf.mgz"),
            at("wm.mgz"),
            at("brain.finalsurfs.mgz"),
        );
        // (a longitudinal subject has its base's filled volume)
        let auto = if self.long() {
            text![self.base_folder(), b"/mri/filled.auto.mgz"]
        } else {
            at("filled.auto.mgz")
        };
        let filled = [auto, at("filled.mgz")];
        let sources = words![&aseg, filled.to_vec(), &wm, &brain];
        let (reproduce, due) = (
            self.mode().reproduce(),
            !self.o.dry && self.needed(&made, &sources),
        );
        if due {
            let line = words![
                "mri_stopmask",
                "--o",
                &made,
                "--aseg",
                aseg,
                "--filled",
                filled.to_vec(),
                "--wm",
                wm,
                "--bfs",
                brain,
                "--lv",
                ["--wmsa", "1"],
                self.x("StopMaskSCM")
            ];
            self.work(&line)?;
            self.noted("touch/stopmask.scm.txt", text![line.join(&b' '), b"\n"]);
        }
        if due {
            let told = if reproduce {
                "told as not needed"
            } else {
                "no such line"
            };
            self.p.note(&FS_1832, told);
        }
        if !due || reproduce {
            self.say(To::ALL, "  StopMaskSCM update not needed");
        }
        Ok(())
    }

    fn cortex(&mut self, h: &str) -> Result<(), Stop> {
        self.quiet_title(&format!("CortexLabel {h}"));
        self.enter("mri");
        if self.o.dry {
            self.say(To::ALL, "   Update not needed");
        } else {
            let line = words![
                "label-cortex",
                "--s",
                &self.subject,
                format!("--{h}"),
                self.o.given.gii.then_some("--gii"),
                self.o.given.fix_ga.then_some("--fix-ga"),
                self.o.force.then_some("--force-update"),
                self.x("CortexLabel")
            ];
            self.work(&line)?;
            self.touch(&format!("{h}.cortex"), &line);
        }
        self.quiet_title(&format!("CortexLabel+HipAmyg {h}"));
        let (white, label) = (
            format!("../surf/{h}.white.preaparc"),
            format!("../label/{h}.cortex+hipamyg.label"),
        );
        let line = words![
            "mri_label2label",
            "--label-cortex",
            &*white,
            self.segmentation(),
            "1",
            &*label,
            self.x("CortexLabelHA")
        ];
        self.made(
            &label,
            &words![white, self.segmentation()],
            &line,
            &format!("{h}.cortex+hipamyg"),
        )
    }

    // ------------------------------------------------------------------ 4: its smooth and inflated forms

    fn second_surfaces(&mut self) -> Result<(), Stop> {
        for (step, name) in [(Step::Smooth2, "Smooth2"), (Step::Inflate2, "Inflation2")] {
            if !self.o.steps.has(step) {
                continue;
            }
            let mut both = Together::default();
            for h in self.sides() {
                self.title(LONG, &format!("{name} {h}"));
                self.go("scripts");
                let surf = |n: &str| format!("../surf/{h}.{n}");
                let (line, touch) = if step == Step::Smooth2 {
                    (
                        words![
                            "mris_smooth",
                            ["-n", "3"],
                            "-nw",
                            self.seed(),
                            self.x("mris_smooth"),
                            surf("white.preaparc"),
                            surf("smoothwm")
                        ],
                        "smoothwm2",
                    )
                } else {
                    (
                        words![
                            "mris_inflate",
                            self.x("mris_inflate"),
                            surf("smoothwm"),
                            surf("inflated")
                        ],
                        "inflate2",
                    )
                };
                self.next(&mut both);
                self.beside(&mut both, &line)?;
                self.touch(&format!("{h}.{touch}"), &line);
            }
            self.all(both)?;
        }
        if self.o.steps.has(Step::CurvHK) {
            self.curvatures()?;
        }
        Ok(())
    }

    fn curvatures(&mut self) -> Result<(), Stop> {
        let mut both = Together::default();
        let mut names = Vec::new();
        for h in self.sides() {
            self.title(LONG, &format!("Curv .H and .K {h}"));
            self.go("surf");
            self.next(&mut both);
            let line = words![
                "mris_curvature",
                "-w",
                self.seed(),
                self.x("mris_curvature"),
                format!("{h}.white.preaparc")
            ];
            self.beside(&mut both, &line)?;
            self.touch(&format!("{h}.white.H.K"), &line);
            names.push(format!("mris_curvature_white_{h}.cmd"));
            for kind in ["H", "K"] {
                let (name, to) = (
                    self.gii(&format!("{h}.white.{kind}")),
                    self.gii(&format!("{h}.white.preaparc.{kind}")),
                );
                for (line, what) in [
                    (words!["rm", "-f", &*name], "rm"),
                    (words!["ln", "-s", to, &*name], "ln"),
                ] {
                    self.say(To::BOTH, line.join(&b' '));
                    // (side by side FreeSurfer removes the links and makes them at once, FS-1833: here they are made before the programs start)
                    self.work(&line)?;
                    self.next(&mut both);
                    self.beside_untold(&mut both, &line);
                    names.push(format!("{what}_curvature_white_{h}.{kind}.cmd"));
                }
            }
            let line = words![
                "mris_curvature",
                self.seed(),
                ["-thresh", ".999"],
                "-n",
                ["-a", "5"],
                "-w",
                ["-distances", "10", "10"],
                self.x("mris_curvature"),
                format!("{h}.inflated")
            ];
            self.next(&mut both);
            self.beside(&mut both, &line)?;
            self.touch(&format!("{h}.inflate.H.K"), &line);
            names.push(format!("mris_curvature_inflated_{h}.cmd"));
        }
        if self.o.parallel && !self.o.dry {
            self.p.note(
                &larmorx_core::defects::FS_1833,
                "the links are made before the programs start",
            );
            let (folder, log) = (self.at("surf"), self.texts.log_name.clone());
            self.say(To::BOTH, text![b"cd ", folder]);
            self.say(
                To::BOTH,
                text![b"reconbatchjobs ", log, b" ", names.join(" ")],
            );
        }
        self.all(both)?;
        if self.o.dry {
            return Ok(());
        }
        for h in self.sides() {
            for name in ["white.H", "inflated.H"].map(|n| self.gii(&format!("{h}.{n}"))) {
                if !self.there(&*name) {
                    return Err(self.refuse(format!("ERROR: cannot find {name}")));
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------ 5: the sphere, its registration and the first regions

    fn spheres(&mut self) -> Result<(), Stop> {
        if self.o.steps.has(Step::Sphere) {
            let mut both = Together::default();
            for h in self.sides() {
                self.title(LONG, &format!("Sphere {h}"));
                self.go("scripts");
                if self.long() {
                    // (the base's sphere is the time point's)
                    continue;
                }
                let line = words![
                    "mris_sphere",
                    "-threads",
                    &self.threads,
                    self.seed(),
                    self.o
                        .no_negative
                        .then(|| words![["-remove_negative", "1"]]),
                    self.x("mris_sphere"),
                    format!("../surf/{h}.inflated"),
                    format!("../surf/{h}.sphere")
                ];
                self.next(&mut both);
                self.beside_told(&mut both, &line)?;
                self.touch(&format!("{h}.sphmorph"), &line);
            }
            self.all(both)?;
        }
        if self.o.steps.has(Step::SurfReg) {
            let theirs = self.at("scripts/expert-options");
            let kept = path_of(&theirs).exists();
            if kept {
                let end = self.mode().reproduce();
                let told = if end {
                    "FreeSurfer's end"
                } else {
                    "the registration gets the file"
                };
                self.p.note(&FS_1834, told);
                if end {
                    self.put(To::ERR, b"if: Expression Syntax.\n");
                    return Err(Stop::Exit(1));
                }
            }
            self.title(0, "Surf Reg ");
            if !self.o.dry {
                // (one dash: with FreeSurfer's two rca-surfreg does not know its option, FS-2458)
                let expert = kept.then(|| words!["-expert", theirs]);
                if kept {
                    self.p.note(&FS_2458, "-expert, which rca-surfreg knows");
                }
                let line = words![
                    "rca-surfreg",
                    "--s",
                    &self.subject,
                    "--threads",
                    &self.threads,
                    "--tif-path",
                    self.folds_folder(),
                    "--tif-name",
                    self.folds(),
                    self.o.one_side().map(|h| format!("--{h}")),
                    self.long().then(|| words![
                        "--long",
                        crate::system::last_part(&self.base_folder()).to_vec()
                    ]),
                    self.o.no_negative.then_some("--usenoneg"),
                    self.o.force.then_some("--force"),
                    expert
                ];

                self.say(To::BOTH, line.join(&b' '));
                self.work(&line)?;
            }
        }
        for (step, name) in [
            (Step::JacobianWhite, "Jacobian white"),
            (Step::JacobianDist0, "Jacobian dist0"),
            (Step::AvgCurv, "AvgCurv"),
        ] {
            if !self.o.steps.has(step) {
                continue;
            }
            let mut both = Together::default();
            for h in self.sides() {
                self.title(LONG, &format!("{name} {h}"));
                self.go("scripts");
                let surf = |n: &str| format!("../surf/{h}.{n}");
                let atlas = text![self.folds_folder(), b"/", h, b".", self.folds()];
                let (line, touch) = match step {
                    Step::JacobianWhite => (
                        words![
                            "mris_jacobian",
                            self.x("mris_jacobian"),
                            surf("white.preaparc"),
                            surf("sphere.reg"),
                            surf("jacobian_white")
                        ],
                        "jacobian_white",
                    ),
                    Step::JacobianDist0 => (
                        words![
                            "mris_register",
                            ["-curv", "-norot"],
                            "-jacobian",
                            surf("jacobian_dist0"),
                            ["-dist", "0"],
                            self.x("mris_register"),
                            surf("sphere.reg"),
                            atlas,
                            surf("sphere.dist0.jacobian.reg")
                        ],
                        "jacobian_dist0",
                    ),
                    _ => (
                        words![
                            "mrisp_paint",
                            ["-a", "5"],
                            self.x("mrisp_paint"),
                            text![atlas, b"#6"],
                            surf("sphere.reg"),
                            surf("avg_curv")
                        ],
                        "avgcurv",
                    ),
                };
                self.next(&mut both);
                self.beside(&mut both, &line)?;
                self.touch(&format!("{h}.{touch}"), &line);
            }
            self.all(both)?;
        }
        Ok(())
    }

    /// The cortex's regions from an atlas.
    pub fn regions(
        &mut self,
        step: Step,
        name: &str,
        atlas: &str,
        made: &str,
        touch: &str,
    ) -> Result<(), Stop> {
        if !self.o.steps.has(step) {
            return Ok(());
        }
        let mut both = Together::default();
        for h in self.sides() {
            self.title(LABELS, &format!("{name} {h}"));
            self.go("scripts");
            let gcs = if step == Step::CortParc {
                self.gcs(h)
            } else {
                self.other_gcs(h, atlas)
            };
            let line = words![
                "mris_ca_label",
                self.o.use_aseg.then(|| words![
                    "-l",
                    format!("../label/{h}.cortex.label"),
                    "-aseg",
                    "../mri/aseg.presurf.mgz"
                ]),
                self.seed(),
                self.x("mris_ca_label"),
                self.regions_of_base(h, made),
                &self.subject,
                h,
                format!("../surf/{h}.sphere.reg"),
                gcs,
                format!("../label/{h}.{made}.annot")
            ];
            self.next(&mut both);
            self.beside(&mut both, &line)?;
            self.touch(&format!("{h}.{touch}"), &line);
        }
        self.all(both)
    }

    /// The atlas of the cortex's folds: its folder and its name without the hemisphere.
    pub fn folds_folder(&self) -> Vec<u8> {
        self.o
            .folds_folder
            .clone()
            .unwrap_or_else(|| text![self.home, b"/average"])
    }

    pub fn folds(&self) -> Vec<u8> {
        self.o
            .folds
            .clone()
            .unwrap_or_else(|| FOLDS.as_bytes().to_vec())
    }

    fn other_gcs(&self, h: &str, atlas: &str) -> Vec<u8> {
        let folder = self
            .o
            .cortex_folder
            .clone()
            .unwrap_or_else(|| text![self.home, b"/average"]);
        text![
            folder,
            b"/",
            h,
            b".",
            atlas,
            b".atlas.acfb40.noaparc.i12.",
            if self.o.dkt2020 && atlas == "DKTaparc" {
                "2020-05-13"
            } else {
                "2016-08-02"
            },
            b".gcs"
        ]
    }

    /// A command that is told in any case and runs where its file is old.
    fn fresh(&mut self, made: &[u8], sources: &[Vec<u8>], line: &Line) -> Result<(), Stop> {
        self.tell(line);
        if self.needed(made, sources) {
            return self.work(line);
        }
        self.say(To::ALL, "   Update not needed");
        Ok(())
    }

    // ------------------------------------------------------------------ 7: the measures of the surfaces that are there

    fn measures(&mut self) -> Result<(), Stop> {
        for h in self.sides() {
            self.enter("mri");
            let end = self.gii("");
            let surf = |n: &str| format!("../surf/{h}.{n}{end}");
            let (white, pial) = (surf("white"), surf("pial"));
            let maps = [
                (
                    "white curv",
                    &white,
                    words!["--curv-map", &*white, ["2", "10"], surf("curv")],
                    "whitecurv",
                ),
                (
                    "white area",
                    &white,
                    words!["--area-map", &*white, surf("area")],
                    "whitearea",
                ),
                (
                    "pial curv",
                    &pial,
                    words!["--curv-map", &*pial, ["2", "10"], surf("curv.pial")],
                    "pialcurv",
                ),
                (
                    "pial area",
                    &pial,
                    words!["--area-map", &*pial, surf("area.pial")],
                    "pialarea",
                ),
            ];
            for (name, from, words, key) in maps {
                self.enter("mri");
                let made = words.last().cloned().unwrap_or_default();
                if self.there(&**from) {
                    self.title(0, &format!("{name} {h}"));
                    self.told_folder("mri");
                    self.fresh(
                        &made,
                        &[from.clone().into_bytes()],
                        &words!["mris_place_surface", words, self.x(key)],
                    )?;
                }
            }
            if !self.there(&*white) || !self.there(&*pial) {
                continue;
            }
            let sources = words![&*white, &*pial];
            let made = surf("thickness");
            self.title(0, &format!("thickness {h}"));
            self.told_folder("mri");
            let line = words![
                "mris_place_surface",
                "--thickness",
                &*white,
                &*pial,
                ["20", "5"],
                &*made
            ];
            self.fresh(made.as_bytes(), &sources, &line)?;
            self.title(0, &format!("area and vertex vol {h}"));
            self.told_folder("mri");
            let areas = words![surf("area"), surf("area.pial")];
            let line = words![
                "vertexvol",
                "--s",
                &self.subject,
                format!("--{h}"),
                "--th3",
                self.x("vertexvol")
            ];
            self.last = line.join(&b' ');
            if self.needed(surf("volume"), &sources) || self.needed(surf("area.mid"), &areas) {
                self.work(&line)?;
            } else {
                self.say(To::ALL, "   Update not needed");
            }
        }
        Ok(())
    }
}
