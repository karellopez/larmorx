// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's cortical surfaces (`scripts/recon-all` 3895-4004, 4397-4743): the places the white surface
//! must not pass (`-stopmask`'s volume), the first white surface (`-white-preaparc`), the label of
//! the cortex (`-cortex-label`), and, once the cortex is parcellated, the white and the pial surface
//! (`-white`, `-pial`), the pial one again on a T2-weighted or FLAIR image (`-T2pial`,
//! `-FLAIRpial`), or both on the image's own voxels (`-conf2hires`).

use larmorx_core::defects::FS_1832;
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, words};

const VOLUME: &str = "brain.finalsurfs.mgz";
const WHITE: &str = "wm.mgz";

/// What a surface is placed for, and how recon-all speaks of it.
struct Placed<'a> {
    /// The surface and what it is made from.
    to: &'a str,
    sources: Vec<String>,
    /// The end of its file in `touch/`.
    touch: &'a str,
}

impl Recon<'_, '_> {
    /// `$mdir`, where the surfaces are placed.
    fn in_volumes(&mut self) -> Flow {
        let mri = self.v.text("mdir");
        self.cd(&mri)
    }

    /// The volume that stops the white surface at the lateral ventricles and at a person's edits of the
    /// filled hemispheres.
    pub(super) fn stop_mask(&mut self) -> Flow {
        self.v.clear("stopmaskscm");
        if !self.v.on("UseStopMaskSCM") || !self.v.any(&["DoWhitePreAparc", "DoWhiteSurfs"]) {
            return Ok(());
        }
        let mri = self.v.text("mdir");
        let to = format!("{mri}/stopmask.scm.mgz");
        self.v.one("stopmaskscm", to.as_str());
        self.quiet_title("StopMaskSCM");
        let auto = if self.v.on("longitudinal") {
            let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
            format!(
                "{subjects}/{}/mri/filled.auto.mgz",
                self.v.text("longbaseid")
            )
        } else {
            format!("{mri}/filled.auto.mgz")
        };
        let [filled, white, volume] = ["filled.mgz", WHITE, VOLUME].map(|f| format!("{mri}/{f}"));
        let labels = format!("{mri}/{}", self.v.text("AsegForSurf"));
        let needed = self.needs_update(&to, &[&auto, &filled, &white, &volume, &labels]);
        if needed {
            let expert = self.expert("StopMaskSCM");
            let mut c = words("mri_stopmask --o");
            c.extend([to, "--aseg".into(), labels, "--filled".into(), auto, filled]);
            c.extend(["--wm".into(), white, "--bfs".into(), volume]);
            c.extend(words("--lv --wmsa 1"));
            c.extend(expert);
            self.v.put("cmd", c);
            self.go(Timed::Asked)?;
            if self.v.on("RunIt") {
                self.touched("stopmask.scm.txt")?;
            }
            if !self.sh.reproduce() {
                self.sh.notice(
                    &FS_1832,
                    "recon-all: the stop mask is made again (FreeSurfer's log says also that it needs no update)",
                );
                return Ok(());
            }
            self.sh.notice(
                &FS_1832,
                "recon-all: the log says that the stop mask needs no update after it was made, as in FreeSurfer",
            );
        }
        self.log("LF CF", "  StopMaskSCM update not needed");
        Ok(())
    }

    /// The options of `mris_place_surface` that depend on the call's flags.
    fn placing_options(&mut self, c: &mut Vec<String>, options: &[&str]) {
        for o in options {
            match *o {
                "restore" if self.v.any(&["FixEntoWM", "FixACJ"]) => {
                    c.push("--restore-255".into());
                }
                "averages" => self.with_value(c, "--n_averages", "mps_n_averages"),
                "stop" if self.v.on("UseStopMaskSCM") => {
                    self.with_value(c, "--stopmask", "stopmaskscm");
                }
                "peak" if self.v.on("CBVfindFirstPeakD1") => c.push("--first-peak-d1".into()),
                "wmsa" if self.v.on("RipWMSA") => c.push("--rip-wmsa".into()),
                "lesion" if self.v.on("RipLesion") => c.push("--rip-lesion".into()),
                "far" if self.v.on("longitudinal") => c.extend(words("--max-cbv-dist 3.5")),
                _ => {}
            }
        }
    }

    /// Prints a surface's command and runs it when the surface is missing or older than a source.
    /// Whether it ran.
    fn place(&mut self, c: Vec<String>, placed: &Placed) -> Flow<bool> {
        self.placed_command(c);
        let sources: Vec<&str> = placed.sources.iter().map(String::as_str).collect();
        let needed = self.needs_update(placed.to, &sources);
        self.run_if(needed, "   Update not needed", placed.touch)?;
        Ok(needed && self.v.on("RunIt"))
    }

    /// The volumes and labels every surface is placed on.
    fn grounds(&self, hemi: &str) -> [String; 2] {
        [
            format!("../surf/autodet.gw.stats.{hemi}.dat"),
            self.v.text("AsegForSurf"),
        ]
    }

    /// `-white-preaparc`: the white surface before the cortex is parcellated.
    pub(super) fn first_white(&mut self) -> Flow {
        if !self.v.on("DoWhitePreAparc") {
            return Ok(());
        }
        self.in_volumes()?;
        for hemi in self.hemispheres() {
            self.quiet_title(&format!("WhitePreAparc {hemi}"));
            let [limits, labels] = self.grounds(&hemi);
            let orig = format!("../surf/{hemi}.orig");
            let to = format!("../surf/{hemi}.white.preaparc");
            let mut c = words(&format!(
                "mris_place_surface --adgws-in {limits} --wm {WHITE}"
            ));
            c.extend(["--threads".into(), self.threads()]);
            c.extend(words(&format!(
                "--invol {VOLUME} --{hemi} --i {orig} --o {to} --white"
            )));
            let with_labels = self.v.on("UseAseg");
            if with_labels {
                c.extend(["--seg".into(), labels.clone()]);
            }
            self.placing_options(&mut c, &["restore"]);
            c.extend(words(if self.v.on("longitudinal") {
                "--max-cbv-dist 3.5"
            } else {
                "--nsmooth 5"
            }));
            self.placing_options(&mut c, &["averages", "stop"]);
            c.extend(self.expert("WhitePreAparc"));
            let mut sources = vec![limits, VOLUME.into(), WHITE.into(), orig];
            if with_labels {
                sources.push(labels);
            }
            sources.extend_from_slice(self.v.words("stopmaskscm"));
            let placed = Placed {
                to: &to,
                sources,
                touch: &format!("{hemi}.white.preaparc.touch"),
            };
            self.place(c, &placed)?;
        }
        Ok(())
    }

    /// `-cortex-label`: the cortex on the surface, without and with the hippocampus and the amygdala.
    pub(super) fn cortex_labels(&mut self) -> Flow {
        if !self.v.on("DoCortexLabel") {
            return Ok(());
        }
        self.in_volumes()?;
        for hemi in self.hemispheres() {
            self.quiet_title(&format!("CortexLabel {hemi}"));
            let mut c = words("label-cortex --s");
            c.extend([self.v.text("subjid"), format!("--{hemi}")]);
            for (switch, flag) in [
                ("FixGA", "--fix-ga"),
                ("UseGifti", "--gii"),
                ("ForceUpdate", "--force-update"),
            ] {
                if self.v.on(switch) {
                    c.push(flag.into());
                }
            }
            c.extend(self.expert("CortexLabel"));
            self.v.put("cmd", c);
            // (with -dontrun the script says so, whatever the label's age)
            let run = self.v.on("RunIt");
            self.run_if(run, "   Update not needed", &format!("{hemi}.cortex.touch"))?;
            self.quiet_title(&format!("CortexLabel+HipAmyg {hemi}"));
            let labels = self.v.text("AsegForSurf");
            let from = format!("../surf/{hemi}.white.preaparc");
            let to = format!("../label/{hemi}.cortex+hipamyg.label");
            let mut c = words(&format!(
                "mri_label2label --label-cortex {from} {labels} 1 {to}"
            ));
            c.extend(self.expert("CortexLabelHA"));
            let placed = Placed {
                to: &to,
                sources: vec![from, labels],
                touch: &format!("{hemi}.cortex+hipamyg.touch"),
            };
            self.place(c, &placed)?;
        }
        Ok(())
    }

    /// `-conf2hires`: the surfaces on the image's own voxels.
    pub(super) fn own_voxels(&mut self) -> Flow {
        if !self.v.on("DoConf2Hires") || self.v.on("LongSamseg") {
            return Ok(());
        }
        let mut c = words("conf2hires --threads");
        c.push(self.threads());
        for (switch, flag) in [("DoT2pial", "--T2"), ("DoFLAIRpial", "--FLAIR")] {
            if self.v.on(switch) {
                c.push(flag.into());
            }
        }
        self.placing_options(&mut c, &["peak"]);
        if self.v.on("UseHighMyelin") {
            c.push("--high-myelin".into());
            c.extend_from_slice(self.v.words("HighMyelinFactor"));
        }
        self.placing_options(&mut c, &["stop"]);
        if self.v.on("longitudinal") {
            c.push("--longitudinal".into());
            c.extend_from_slice(self.v.words("tpNid"));
            c.extend_from_slice(self.v.words("longbaseid"));
        } else {
            c.extend(["--s".into(), self.v.text("subjid")]);
        }
        c.push(if self.v.on("UseCubic") {
            "--cubic".into()
        } else {
            "--trilin".into()
        });
        if self.v.on("ForceUpdate") {
            c.push("--force-update".into());
        }
        c.extend(self.expert("conf2hires"));
        self.plain_command("LF", c);
        self.go(Timed::Asked)?;
        self.touched("conf2hires")
    }

    /// `-white`, then `-pial`.
    pub(super) fn white_and_pial(&mut self) -> Flow {
        if self.v.on("DoConf2Hires") {
            return Ok(());
        }
        if self.v.on("DoWhiteSurfs") {
            self.in_volumes()?;
            for hemi in self.hemispheres() {
                self.white_surface(&hemi)?;
            }
        }
        if self.v.on("DoPialSurfs") {
            self.in_volumes()?;
            for hemi in self.hemispheres() {
                self.pial_surface(&hemi)?;
            }
        }
        Ok(())
    }

    /// A person's points for a surface (`surf/repos.<hemisphere>.<surface>.json`), when they are there.
    fn points(&self, hemi: &str, surface: &str) -> Option<String> {
        let f = format!("{}/repos.{hemi}.{surface}.json", self.v.text("sdir"));
        self.sh.exists(&f).then_some(f)
    }

    /// The surface moved to a person's points.
    fn repositioned(&mut self, surface: &str, points: &str, key: &str, touch: &str) -> Flow {
        let mut c = words(&format!(
            "mris_reposition_surface -s {surface} -v {VOLUME} -p {points} -o {surface}"
        ));
        c.extend(self.expert(key));
        self.placed_command(c);
        self.go(Timed::Asked)?;
        self.touched(touch)
    }

    fn white_surface(&mut self, hemi: &str) -> Flow {
        self.quiet_title(&format!("WhiteSurfs {hemi}"));
        let [limits, labels] = self.grounds(hemi);
        let from = if self.v.on("longitudinal") {
            format!("../surf/{hemi}.orig_white")
        } else {
            format!("../surf/{hemi}.white.preaparc")
        };
        let cortex = format!("../label/{hemi}.cortex.label");
        let to = format!("../surf/{hemi}.white");
        let mut c = words(&format!(
            "mris_place_surface --adgws-in {limits} --seg {labels}"
        ));
        c.extend(["--threads".into(), self.threads()]);
        c.extend(words(&format!(
            "--wm {WHITE} --invol {VOLUME} --{hemi} --i {from} --o {to} --white --nsmooth 0 --rip-label \
             {cortex} --rip-bg --rip-surf {from} --aparc ../label/{hemi}.aparc.annot"
        )));
        self.placing_options(
            &mut c,
            &[
                "wmsa", "lesion", "peak", "far", "averages", "stop", "restore",
            ],
        );
        let mut sources = vec![from, limits, VOLUME.into(), WHITE.into(), cortex];
        if self.v.on("UseHighMyelin") {
            let myelin = format!("{}/{hemi}.high-myelin.label", self.v.text("ldir"));
            c.extend(["--alt-border-low".into(), myelin.clone()]);
            c.extend_from_slice(self.v.words("HighMyelinFactor"));
            sources.push(myelin);
        }
        c.extend(self.expert("PlaceWhiteSurf"));
        let points = self.points(hemi, "white");
        sources.extend(points.clone());
        sources.push(labels);
        sources.extend_from_slice(self.v.words("stopmaskscm"));
        let placed = Placed {
            to: &to,
            sources,
            touch: &format!("{hemi}.white.touch"),
        };
        let ran = self.place(c, &placed)?;
        match points {
            Some(p) if ran => self.repositioned(
                &to,
                &p,
                "ReposWhiteSurf",
                &format!("repos.{hemi}.white.touch"),
            ),
            _ => Ok(()),
        }
    }

    fn pial_surface(&mut self, hemi: &str) -> Flow {
        self.quiet_title(&format!("T1PialSurf {hemi}"));
        let [limits, labels] = self.grounds(hemi);
        let longitudinal = self.v.on("longitudinal");
        let white = format!("../surf/{hemi}.white");
        let from = if longitudinal {
            format!("../surf/{hemi}.orig_pial")
        } else {
            white.clone()
        };
        let cortex = format!("../label/{hemi}.cortex.label");
        let wider = format!("../label/{hemi}.cortex+hipamyg.label");
        let to = format!("../surf/{hemi}.pial.T1");
        let mut c = words(&format!(
            "mris_place_surface --adgws-in {limits} --seg {labels}"
        ));
        c.extend(["--threads".into(), self.threads()]);
        c.extend(words(&format!(
            "--wm {WHITE} --invol {VOLUME} --{hemi} --i {from} --o {to} --pial --nsmooth 0 --rip-label {wider} \
             --pin-medial-wall {cortex} --aparc ../label/{hemi}.aparc.annot --repulse-surf {white} \
             --white-surf {white}"
        )));
        self.placing_options(&mut c, &["peak", "restore", "far"]);
        if longitudinal {
            c.extend(["--blend-surf".into(), ".25".into(), white]);
        }
        self.placing_options(&mut c, &["averages"]);
        c.extend(self.expert("PlaceT1PialSurf"));
        // (with a second image its pial surface is the one that is moved)
        let last = !self.v.any(&["DoT2pial", "DoFLAIRpial"]);
        let points = self.points(hemi, "pial").filter(|_| last);
        let mut sources = vec![from, limits, VOLUME.into(), WHITE.into(), cortex, wider];
        sources.extend(points.clone());
        sources.push(labels);
        let placed = Placed {
            to: &to,
            sources,
            touch: &format!("{hemi}.pial.touch"),
        };
        if !self.place(c, &placed)? || !last {
            return Ok(());
        }
        self.pial_link(hemi, "T1")?;
        match points {
            Some(p) => self.repositioned(
                &to,
                &p,
                "ReposPialSurf",
                &format!("repos.{hemi}.pial.touch"),
            ),
            None => Ok(()),
        }
    }

    /// `pial`: a link to the pial surface of one image.
    fn pial_link(&mut self, hemi: &str, image: &str) -> Flow {
        let gii = self.sh.var("FS_GII").unwrap_or_default();
        self.cd("../surf")?;
        self.link(
            &format!("{hemi}.pial.{image}{gii}"),
            &format!("{hemi}.pial{gii}"),
        );
        self.cd("../mri")
    }

    /// `-T2pial`, `-FLAIRpial`: the pial surface where the second image shows the dura and the vessels.
    pub(super) fn second_image(&mut self) -> Flow {
        if !self.v.any(&["DoT2pial", "DoFLAIRpial"]) || self.v.on("DoConf2Hires") {
            return Ok(());
        }
        self.title("Refine Pial Surfs w/ T2/FLAIR");
        let folder = self.of_subject("scripts");
        self.cd(&folder)?;
        let image = if self.v.on("DoFLAIRpial") {
            "FLAIR"
        } else {
            "T2"
        };
        let mri = self.v.text("mdir");
        if !self.sh.exists(&format!("{mri}/{image}.mgz")) {
            self.second_image_ready(image, &mri)?;
        }
        let old = self.sh.var("FS_RCA_T2_MASK_71").unwrap_or_default();
        let how = if crate::common::truth(self.sh, &old)? {
            "-transfer 255 -keep_mask_deletion_edits"
        } else {
            "-T 1"
        };
        let c = words(&format!(
            "mri_mask {how} {mri}/{image}.norm.mgz {mri}/{VOLUME} {mri}/{image}.mgz"
        ));
        self.aside_command(c, true)?;
        for hemi in self.hemispheres() {
            self.in_volumes()?;
            self.pial_of_second_image(&hemi, image)?;
        }
        Ok(())
    }

    /// The second image registered to the T1-weighted one, on its grid, its intensities normalized.
    fn second_image_ready(&mut self, image: &str, mri: &str) -> Flow {
        let mut raw = format!("{mri}/orig/{image}raw.mgz");
        let lta = format!("{mri}/transforms/{image}raw.lta");
        if self.v.on("longitudinal") {
            let subjects = self.sh.var("SUBJECTS_DIR").unwrap_or_default();
            let cross = format!("{subjects}/{}/mri", self.v.text("tpNid"));
            if !self.sh.exists(&raw) {
                raw = format!("{cross}/orig/{image}raw.mgz");
            }
            if !self.sh.exists(&raw) {
                self.log(
                    "LF",
                    &format!("ERROR: mri/orig/{image}raw.mgz missing in long and cross."),
                );
                return self.error_exit();
            }
            let known = format!("{cross}/transforms/{image}raw.lta");
            if self.sh.exists(&known) {
                let mut c = vec!["mri_concatenate_lta".to_owned(), known];
                c.extend_from_slice(self.v.words("tpNtobase_regfile"));
                c.push(lta.clone());
                self.step(Timed::Asked, c)?;
            } else {
                self.boundary_registration(&raw, &lta)?;
            }
        } else {
            // a person may have edited the transform: it stays then
            let auto = format!("{mri}/transforms/{image}raw.auto.lta");
            let edited = self.sh.exists(&auto) && self.sh.exists(&lta) && self.differ(&auto, &lta);
            self.boundary_registration(&raw, &auto)?;
            if !edited {
                self.step(Timed::Asked, vec!["cp".into(), auto, lta.clone()])?;
            }
        }
        let before = format!("{mri}/{image}.prenorm.mgz");
        let mut c = words("mri_convert -odt float -at");
        c.push(lta);
        if self.v.on("UseCubic") {
            c.extend(words("-rt cubic -ns 1"));
        }
        c.extend(["-rl".into(), format!("{mri}/orig.mgz"), raw, before.clone()]);
        // (its line is not printed)
        self.aside_command(c, false)?;
        let mut c = words("mri_normalize");
        self.seed(&mut c);
        c.extend(words("-sigma 0.5 -nonmax_suppress 0 -min_dist 1 -aseg"));
        c.push(format!("{mri}/aseg.presurf.mgz"));
        for hemi in self.hemispheres() {
            c.extend([
                "-surface".into(),
                format!("{}/{hemi}.white", self.v.text("sdir")),
                "identity.nofile".into(),
            ]);
        }
        c.extend([before, format!("{mri}/{image}.norm.mgz")]);
        self.aside_command(c, true)
    }

    /// A command that is not the script's `$cmd`: what the error file and a touch file name is the one before.
    fn aside_command(&mut self, c: Vec<String>, shown: bool) -> Flow {
        let before = self.v.words("cmd").to_vec();
        if shown {
            self.command(c);
        } else {
            self.v.put("cmd", c);
        }
        if self.run_step(Timed::Asked) != 0 {
            return self.other_command_failed(before);
        }
        self.v.put("cmd", before);
        Ok(())
    }

    /// Whether two files differ (the script counts the lines `diff` prints but those of comments and of file
    /// names; the ones that say where the files differ always count).
    fn differ(&self, a: &str, b: &str) -> bool {
        std::fs::read(self.sh.path(a)).ok() != std::fs::read(self.sh.path(b)).ok()
    }

    /// `bbregister` of the second image.
    fn boundary_registration(&mut self, raw: &str, to: &str) -> Flow {
        let mut expert = self.expert("bbregister");
        self.hemisphere_flags(&mut expert, "--lh-only", "--rh-only");
        let mut c = words("bbregister --s");
        c.extend([self.v.text("subjid"), "--mov".into(), raw.to_owned()]);
        c.extend(["--lta".into(), to.to_owned()]);
        c.push(format!("--init-{}", self.v.text("BBRInit")));
        c.extend(words("--T2 --gm-proj-abs 2 --wm-proj-abs 1"));
        c.extend(expert);
        // (its result would change once aparc+aseg.mgz is there)
        c.push("--no-coreg-ref-mask".into());
        self.aside_command(c, true)
    }

    fn pial_of_second_image(&mut self, hemi: &str, image: &str) -> Flow {
        self.quiet_title(&format!("MMPialSurf {hemi}"));
        let [limits, labels] = self.grounds(hemi);
        let white = format!("../surf/{hemi}.white");
        let cortex = format!("../label/{hemi}.cortex.label");
        let wider = format!("../label/{hemi}.cortex+hipamyg.label");
        let first = format!("../surf/{hemi}.pial.T1");
        let to = format!("../surf/{hemi}.pial.{image}");
        let volume = format!("{image}.mgz");
        let mut c = words(&format!(
            "mris_place_surface --adgws-in {limits} --seg {labels} --wm {WHITE}"
        ));
        c.extend(["--threads".into(), self.threads()]);
        c.extend(words(&format!(
            "--invol {VOLUME} --{hemi} --i {first} --o {to} --pial --nsmooth 0 --rip-label {wider} \
             --pin-medial-wall {cortex} --white-surf {white} --aparc ../label/{hemi}.aparc.annot \
             --repulse-surf {white} --mmvol {volume} {image}"
        )));
        self.placing_options(&mut c, &["averages"]);
        c.extend(self.expert("PlaceMMPialSurf"));
        self.placed_command(c);
        let points = self.points(hemi, "pial");
        let mut sources = vec![
            first,
            VOLUME.into(),
            cortex,
            wider,
            white,
            limits,
            WHITE.into(),
        ];
        sources.extend(points.clone());
        sources.push(volume);
        let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
        if !self.needs_update(&to, &sources) {
            self.log("LF CF", "   Update not needed");
            return Ok(());
        }
        self.go(Timed::Asked)?;
        if !self.v.on("RunIt") {
            return Ok(());
        }
        self.pial_link(hemi, image)?;
        match points {
            Some(p) => self.repositioned(
                &to,
                &p,
                "ReposPialSurf",
                &format!("repos.{hemi}.pial.touch"),
            ),
            None => Ok(()),
        }
    }
}
