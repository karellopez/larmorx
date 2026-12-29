// SPDX-License-Identifier: Apache-2.0
//! The steps on the surfaces (`specs/recon-all.md` §9, 1 to 7).

use larmorx_fs_core::Stop;
use larmorx_fs_core::files::path_of;

use crate::stage::{Stage, To, Together};
use crate::steps::Step;
use crate::words::{Line, text, words};

/// The rule above a step's name.
const LONG: usize = 44;
const LABELS: usize = 41;
/// The atlas of the cortex's folds.
pub(crate) const FOLDS: &str = "folding.atlas.acfb40.noaparc.i12.2016-08-02.tif";

impl Stage<'_> {
    pub fn surfaces(&mut self) -> Result<(), Stop> {
        self.first_surfaces()?;
        self.topology()?;
        self.white_first()?;
        self.second_surfaces()?;
        self.spheres()?;
        self.regions(Step::CortParc, "Cortical Parc", "DKaparc", "aparc", "aparc")?;
        self.final_surfaces()?;
        if self.o.conf2hires {
            self.fine_surfaces()?;
        }
        self.second_image()?;
        self.measures()
    }

    fn sides(&self) -> Vec<&'static str> {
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
        let brain = if self.o.normed { "../mri/norm.mgz" } else { "../mri/brain.mgz" };
        self.step(&words!["mri_pretess", self.x("mri_pretess"), "../mri/filled.mgz", value, brain, &*filled])?;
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
        let (mut failed, first) = if self.o.new_fixer { (sides.clone(), Vec::new()) } else { (Vec::new(), sides.clone()) };
        let mut both = Together::default();
        for h in &first {
            self.title(0, &format!("Fix Topology {h}"));
            let line = words![
                "mris_fix_topology",
                ["-threads", "1"],
                "-mgz",
                ["-sphere", "qsphere.nofix"],
                ["-inflated", "inflated.nofix"],
                ["-orig", "orig.nofix"],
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
            let line = words!["mris_euler_number", format!("../surf/{h}.{out}")];
            self.show(&line);
            if self.o.dry {
                continue;
            }
            let (defects, said, status) = self.defects(&line)?;
            if defects != 0 {
                self.say(To::BOTH, format!("mris_fix_topology failed on {h}! (euler number != 2)"));
                self.say(To::BOTH, format!("Trying new mris_topo_fixer on {h}..."));
                self.step(&words!["cp", format!("../surf/{h}.orig.nofix"), format!("../surf/{h}.{out}")])?;
                failed.push(h);
            }
            self.put(To::BOTH, &said);
            if status != 0 {
                return Err(self.failed());
            }
        }
        if !self.o.dry && !self.o.new_fixer {
            let line = words!["defect2seg", "--s", &self.subject, self.o.one_side().map(|h| format!("--{h}-only")),
                (!self.o.given.no_defects_cortex).then_some("--cortex")
            ];
            self.work(&line)?;
        }
        for h in failed {
            for name in ["qsphere", "smoothwm"] {
                self.step(&words!["cp", format!("../surf/{h}.{name}.nofix"), format!("../surf/{h}.{name}")])?;
            }
            let line = words![
                "mris_topo_fixer", ["-orig_name", "orig.nofix"], "-out_name", out, "-mgz", "-warnings", self.seed(), self.x("mris_topo_fixer"), &self.subject, h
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
                    surf("orig")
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
    fn made(&mut self, target: &str, sources: &[Vec<u8>], line: &Line, touch: &str) -> Result<(), Stop> {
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
                let surf = if self.o.given.no_remesh {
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
        if self.o.steps.has(Step::StopMask) {
            self.stop_mask()?;
        }
        if self.o.steps.has(Step::WhitePreaparc) {
            for h in &sides {
                self.quiet_title(&format!("WhitePreAparc {h}"));
                let g = &self.o.given;
                let (limits, orig, made) = (
                    format!("../surf/autodet.gw.stats.{h}.dat"),
                    format!("../surf/{h}.orig"),
                    format!("../surf/{h}.white.preaparc"),
                );
                let aseg = self
                    .o
                    .use_aseg
                    .then(|| words!["--seg", self.segmentation()]);
                let line = words![
                    "mris_place_surface",
                    "--adgws-in",
                    &*limits,
                    ["--wm", "wm.mgz"],
                    "--threads",
                    &self.threads,
                    ["--invol", "brain.finalsurfs.mgz"],
                    format!("--{h}"),
                    "--i",
                    &*orig,
                    "--o",
                    &*made,
                    "--white",
                    aseg.clone(),
                    (g.fix_ento || g.fix_acj).then_some("--restore-255"),
                    ["--nsmooth", "5"],
                    g.stop_mask
                        .then(|| words!["--stopmask", self.at("mri/stopmask.scm.mgz")])
                ];
                let line = words![line, self.x("mris_place_surface")];
                let mut from = words![limits, "wm.mgz", "brain.finalsurfs.mgz", orig];
                from.extend(aseg.into_iter().flatten().skip(1));
                if self.o.given.stop_mask {
                    from.push(self.at("mri/stopmask.scm.mgz"));
                }
                self.made(&made, &from, &line, &format!("{h}.white.preaparc"))?;
            }
        }
        if self.o.steps.has(Step::CortexLabel) {
            for h in &sides {
                self.cortex(h)?;
            }
        }
        Ok(())
    }

    fn segmentation(&self) -> &'static str {
        if self.o.given.synthseg_surf {
            "synthseg.rca.mgz"
        } else {
            "aseg.presurf.mgz"
        }
    }

    fn stop_mask(&mut self) -> Result<(), Stop> {
        self.quiet_title("StopMaskSCM");
        let at = |n: &str| self.at(&format!("mri/{n}"));
        let (made, aseg, wm, brain) = (at("stopmask.scm.mgz"), at("aseg.presurf.mgz"), at("wm.mgz"), at("brain.finalsurfs.mgz"));
        let filled = [at("filled.auto.mgz"), at("filled.mgz")];
        let sources = words![&aseg, filled.to_vec(), &wm, &brain];
        if !self.o.dry && self.needed(&made, &sources) {
            let line = words![
                "mri_stopmask", "--o", &made, "--aseg", aseg, "--filled", filled.to_vec(), "--wm", wm, "--bfs", brain, "--lv", ["--wmsa", "1"], self.x("mri_stopmask")
            ];
            self.enter("");
            self.work(&line)?;
            let _ = std::fs::write(path_of(&self.at("touch/stopmask.scm.txt")), text![line.join(&b' '), b"\n"]);
        }
        self.say(To::ALL, "  StopMaskSCM update not needed");
        Ok(())
    }

    fn cortex(&mut self, h: &str) -> Result<(), Stop> {
        self.quiet_title(&format!("CortexLabel {h}"));
        self.enter("mri");
        if self.o.dry {
            self.say(To::ALL, "   Update not needed");
        } else {
            let line = words![
                "label-cortex", "--s", &self.subject, format!("--{h}"), self.o.given.fix_ga.then_some("--fix-ga"), self.o.force.then_some("--force-update")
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
            "aseg.presurf.mgz",
            "1",
            &*label
        ];
        self.made(
            &label,
            &words![white, "aseg.presurf.mgz"],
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
            let line = words!["mris_curvature", "-w", self.seed(), self.x("mris_curvature"), format!("{h}.white.preaparc")];
            self.beside(&mut both, &line)?;
            self.touch(&format!("{h}.white.H.K"), &line);
            names.push(format!("mris_curvature_white_{h}.cmd"));
            for kind in ["H", "K"] {
                let (name, to) = (format!("{h}.white.{kind}"), format!("{h}.white.preaparc.{kind}"));
                for (line, what) in [(words!["rm", "-f", &*name], "rm"), (words!["ln", "-s", to, &*name], "ln")] {
                    self.say(To::BOTH, line.join(&b' '));
                    // (side by side FreeSurfer removes the links and makes them at once, FS-1833: here they are made before the programs start)
                    self.work(&line)?;
                    self.next(&mut both);
                    self.beside_untold(&mut both, &line);
                    names.push(format!("{what}_curvature_white_{h}.{kind}.cmd"));
                }
            }
            let line = words![
                "mris_curvature", self.seed(), ["-thresh", ".999"], "-n", ["-a", "5"], "-w", ["-distances", "10", "10"], self.x("mris_curvature"),
                format!("{h}.inflated")
            ];
            self.next(&mut both);
            self.beside(&mut both, &line)?;
            self.touch(&format!("{h}.inflate.H.K"), &line);
            names.push(format!("mris_curvature_inflated_{h}.cmd"));
        }
        if self.o.parallel && !self.o.dry {
            self.p.note(&larmorx_core::defects::FS_1833, "the links are made before the programs start");
            let (folder, log) = (self.at("surf"), self.texts.log_name.clone());
            self.say(To::BOTH, text![b"cd ", folder]);
            self.say(To::BOTH, text![b"reconbatchjobs ", log, b" ", names.join(" ")]);
        }
        self.all(both)?;
        if self.o.dry {
            return Ok(());
        }
        for h in self.sides() {
            for name in [format!("{h}.white.H"), format!("{h}.inflated.H")] {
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
                let line = words![
                    "mris_sphere",
                    "-threads",
                    &self.threads,
                    self.seed(),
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
            self.title(0, "Surf Reg ");
            self.enter("scripts");
            if !self.o.dry {
                let average = text![self.home, b"/average"];
                let expert = path_of(&self.at("scripts/expert-options"))
                    .exists()
                    .then(|| words!["--expert", self.at("scripts/expert-options")]);
                let line = words![
                    "rca-surfreg",
                    "--s",
                    &self.subject,
                    "--threads",
                    &self.threads,
                    "--tif-path",
                    average,
                    ["--tif-name", FOLDS],
                    self.o.one_side().map(|h| format!("--{h}")), expert, self.o.force.then_some("--force")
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
                let atlas = text![self.home, b"/average/", h, b".", FOLDS];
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
                "mris_ca_label", self.o.use_aseg.then(|| words!["-l", format!("../label/{h}.cortex.label"), "-aseg", "../mri/aseg.presurf.mgz"]),
                self.seed(),
                self.x("mris_ca_label"),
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
            b".atlas.acfb40.noaparc.i12.2016-08-02.gcs"
        ]
    }

    // ------------------------------------------------------------------ 6: the white and the outer surface

    fn final_surfaces(&mut self) -> Result<(), Stop> {
        let bright = self.o.high_myelin.clone();
        let label = |s: &Stage, h: &str| s.at(&format!("label/{h}.high-myelin.label"));
        for h in self.sides().into_iter().filter(|_| bright.is_some()) {
            let line = text![b"#@# HighMyelinLabel ", h, b" ", self.now()];
            self.say(To::ALL, line);
            if !self.o.dry {
                let average = |n: &str| text![self.home, b"/subjects/fsaverage/", n];
                let line = words![
                    "mris_apply_reg", "--src-label", average(&format!("label/{h}.high-myelin.label")), "--streg", average(&format!("surf/{h}.sphere.reg")),
                    self.at(&format!("surf/{h}.sphere.reg")), "--trg", label(self, h)
                ];
                self.work(&line)?;
            }
        }
        let (white, pial) = (self.o.steps.has(Step::White), self.o.steps.has(Step::Pial));
        let g = &self.o.given;
        let peak = g.first_peak.then_some("--first-peak-d1");
        let restored = (g.fix_ento || g.fix_acj).then_some("--restore-255");
        let mask = g
            .stop_mask
            .then(|| words!["--stopmask", self.at("mri/stopmask.scm.mgz")]);
        let ripped = words![
            g.rip_wmsa.then_some("--rip-wmsa"),
            g.rip_lesion.then_some("--rip-lesion")
        ];
        let aseg = Some(words!["--seg", self.segmentation()]);
        let labels = |h: &str| {
            (
                format!("../label/{h}.cortex.label"),
                format!("../label/{h}.aparc.annot"),
            )
        };
        if white {
            for h in self.sides() {
                self.quiet_title(&format!("WhiteSurfs {h}"));
                let (cortex, regions) = labels(h);
                let surf = |n: &str| format!("../surf/{h}.{n}");
                let (limits, from, made) = (
                    format!("../surf/autodet.gw.stats.{h}.dat"),
                    surf("white.preaparc"),
                    surf("white"),
                );
                let line = words![
                    "mris_place_surface",
                    "--adgws-in",
                    &*limits,
                    aseg.clone(),
                    "--threads",
                    &self.threads,
                    ["--wm", "wm.mgz"],
                    ["--invol", "brain.finalsurfs.mgz"],
                    format!("--{h}"),
                    "--i",
                    &*from,
                    "--o",
                    &*made,
                    "--white",
                    ["--nsmooth", "0"],
                    "--rip-label",
                    &*cortex,
                    "--rip-bg",
                    "--rip-surf",
                    &*from,
                    "--aparc", &*regions, bright.as_ref().map(|v| words!["--alt-border-low", label(self, h), v]), &ripped, peak, restored, mask.clone()
                ];
                let line = words![line, self.x("mris_place_surface")];
                let sources = words![
                    limits,
                    aseg.clone().map(|a| a[1].clone()),
                    "wm.mgz",
                    "brain.finalsurfs.mgz", from, cortex];
                self.made(&made, &sources, &line, &format!("{h}.white"))?;
            }
        }
        if pial {
            for h in self.sides() {
                self.quiet_title(&format!("T1PialSurf {h}"));
                let (cortex, regions) = labels(h);
                let surf = |n: &str| format!("../surf/{h}.{n}");
                let (limits, white, made) = (
                    format!("../surf/autodet.gw.stats.{h}.dat"),
                    surf("white"),
                    surf("pial.T1"),
                );
                let wide = format!("../label/{h}.cortex+hipamyg.label");
                let line = words![
                    "mris_place_surface",
                    "--adgws-in",
                    &*limits,
                    aseg.clone(),
                    "--threads",
                    &self.threads,
                    ["--wm", "wm.mgz"],
                    ["--invol", "brain.finalsurfs.mgz"],
                    format!("--{h}"),
                    "--i",
                    &*white,
                    "--o",
                    &*made,
                    "--pial",
                    ["--nsmooth", "0"],
                    "--rip-label",
                    &*wide,
                    "--pin-medial-wall",
                    &*cortex,
                    "--aparc",
                    &*regions,
                    "--repulse-surf",
                    &*white,
                    "--white-surf", &*white, peak, restored
                ];
                let line = words![line, self.x("mris_place_surface")];
                let sources = words![
                    limits,
                    aseg.clone().map(|a| a[1].clone()),
                    "wm.mgz",
                    "brain.finalsurfs.mgz", white, wide, cortex];
                self.made(&made, &sources, &line, &format!("{h}.pial"))?;
                if !self.o.dry {
                    self.enter("surf");
                    let _ = self.link(
                        format!("{h}.pial.T1").as_bytes(),
                        format!("{h}.pial").as_bytes(),
                        true,
                    );
                }
            }
        }
        Ok(())
    }

    /// `-conf2hires`: the white and the outer surface from the image at its own voxels.
    fn fine_surfaces(&mut self) -> Result<(), Stop> {
        let _ = std::fs::write(path_of(&self.at("scripts/DoConf2Hires")), b"");
        let image = if self.o.t2pial { Some("--t2") } else { self.o.flairpial.then_some("--flair") };
        let line = words!["conf2hires", "--threads", &self.threads, "--s", &self.subject, "--trilin", image, self.x("conf2hires")];
        self.enter("");
        self.say(To::BOTH, line.join(&b' '));
        self.work(&line)?;
        let _ = std::fs::write(path_of(&self.at("touch/conf2hires")), text![line.join(&b' '), b"\n"]);
        Ok(())
    }

    /// `-T2pial`, `-FLAIRpial`: the outer surface with the help of a second image.
    fn second_image(&mut self) -> Result<(), Stop> {
        if !self.o.t2pial && !self.o.flairpial {
            return Ok(());
        }
        let kind = if self.o.t2pial { "T2" } else { "FLAIR" };
        self.title(LONG, "Refine Pial Surfs w/ T2/FLAIR");
        self.enter("scripts");
        let at = |s: &Stage, name: String| s.at(&name);
        let (made, norm) = (at(self, format!("mri/{kind}.mgz")), at(self, format!("mri/{kind}.norm.mgz")));
        if self.o.dry || !path_of(&made).exists() {
            let raw = at(self, format!("mri/orig/{kind}raw.mgz"));
            let auto = at(self, format!("mri/transforms/{kind}raw.auto.lta"));
            let lta = at(self, format!("mri/transforms/{kind}raw.lta"));
            let line = words![
                "bbregister", "--s", &self.subject, "--mov", &raw, "--lta", &auto, "--init-coreg", "--T2", ["--gm-proj-abs", "2"], ["--wm-proj-abs", "1"],
                self.o.one_side().map(|h| format!("--{h}-only")),
                "--no-coreg-ref-mask",
                self.x("bbregister")
            ];
            self.step(&line)?;
            if !path_of(&lta).exists() || self.o.dry {
                let line = words!["cp", &auto, &lta];
                self.show(&line);
                self.clocked(&line)?;
            }
            let orig = self.at("mri/orig.mgz");
            let pre = at(self, format!("mri/{kind}.prenorm.mgz"));
            let line = words!["mri_convert", ["-odt", "float"], "-at", &lta, "-rl", orig, &raw, &pre];
            self.work(&line)?;
            let white = |s: &Stage, h: &str| {
                words![
                    "-surface",
                    s.at(&format!("surf/{h}.white")),
                    "identity.nofile"
                ]
            };
            let line = words![
                "mri_normalize",
                self.seed(),
                ["-sigma", "0.5"],
                ["-nonmax_suppress", "0"],
                ["-min_dist", "1"],
                "-aseg",
                self.at("mri/aseg.presurf.mgz"),
                self.sides().into_iter().flat_map(|h| white(self, h)).collect::<Line>(), self.x("mri_normalize"), &pre, &norm
            ];
            self.step(&line)?;
        }
        let brain = self.at("mri/brain.finalsurfs.mgz");
        self.step(&words!["mri_mask", ["-transfer", "255"], "-keep_mask_deletion_edits", norm, brain, made])?;
        for h in self.sides() {
            self.quiet_title(&format!("MMPialSurf {h}"));
            let surf = |n: &str| format!("../surf/{h}.{n}");
            let (limits, from, white, out) = (
                format!("../surf/autodet.gw.stats.{h}.dat"),
                surf("pial.T1"),
                surf("white"),
                surf(&format!("pial.{kind}")),
            );
            let (wide, cortex, regions) = (
                format!("../label/{h}.cortex+hipamyg.label"),
                format!("../label/{h}.cortex.label"),
                format!("../label/{h}.aparc.annot"),
            );
            let image = format!("{kind}.mgz");
            let line = words![
                "mris_place_surface",
                "--adgws-in",
                &*limits,
                ["--seg", "aseg.presurf.mgz"],
                ["--wm", "wm.mgz"],
                "--threads",
                &self.threads,
                ["--invol", "brain.finalsurfs.mgz"],
                format!("--{h}"),
                "--i",
                &*from,
                "--o",
                &*out,
                "--pial",
                ["--nsmooth", "0"],
                "--rip-label",
                &*wide,
                "--pin-medial-wall",
                &*cortex,
                "--white-surf",
                &*white,
                "--aparc",
                &*regions,
                "--repulse-surf",
                &*white,
                "--mmvol",
                &*image,
                kind
            ];
            let line = words![line, self.x("mris_place_surface")];
            let sources = words![
                limits,
                "aseg.presurf.mgz",
                "wm.mgz",
                "brain.finalsurfs.mgz",
                from,
                wide,
                cortex,
                regions,
                white,
                image
            ];
            self.made(&out, &sources, &line, "")?;
            if !self.o.dry {
                self.enter("surf");
                let _ = self.link(format!("{h}.pial.{kind}").as_bytes(),
                    format!("{h}.pial").as_bytes(),
                    true,
                );
            }
        }
        Ok(())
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
            let surf = |n: &str| format!("../surf/{h}.{n}");
            let (white, pial) = (surf("white"), surf("pial"));
            let maps = [
                (
                    "white curv",
                    &white,
                    words!["--curv-map", &*white, ["2", "10"], surf("curv")],
                ),
                (
                    "white area",
                    &white,
                    words!["--area-map", &*white, surf("area")],
                ),
                (
                    "pial curv",
                    &pial,
                    words!["--curv-map", &*pial, ["2", "10"], surf("curv.pial")],
                ),
                (
                    "pial area",
                    &pial,
                    words!["--area-map", &*pial, surf("area.pial")],
                ),
            ];
            for (name, from, words) in maps {
                self.enter("mri");
                let made = words.last().cloned().unwrap_or_default();
                if self.there(&**from) {
                    self.title(0, &format!("{name} {h}"));
                    self.told_folder("mri");
                    self.fresh(&made, &[from.clone().into_bytes()], &words!["mris_place_surface", words])?;
                }
            }
            if !self.there(&*white) || !self.there(&*pial) {
                continue;
            }
            let sources = words![&*white, &*pial];
            let made = surf("thickness");
            self.title(0, &format!("thickness {h}"));
            self.told_folder("mri");
            let line = words!["mris_place_surface", "--thickness", &*white, &*pial, ["20", "5"], &*made];
            self.fresh(made.as_bytes(), &sources, &line)?;
            self.title(0, &format!("area and vertex vol {h}"));
            self.told_folder("mri");
            if self.needed(surf("volume"), &sources) || self.needed(surf("area.mid"), &sources) {
                let line = words!["vertexvol", "--s", &self.subject, format!("--{h}"), "--th3"];
                self.work(&line)?;
            } else {
                self.say(To::ALL, "   Update not needed");
            }
        }
        Ok(())
    }
}
