// SPDX-License-Identifier: Apache-2.0
//! The white and the outer surface (`specs/recon-all-steps.md` §5, 29 and 39 to 43; a longitudinal subject's: §6).

use larmorx_fs_core::Stop;
use larmorx_fs_core::files::path_of;

use crate::stage::{Stage, To};
use crate::steps::Step;
use crate::surfaces::LONG;
use crate::words::{Line, text, words};

impl Stage<'_> {
    /// `--n_averages <n>`.
    fn averages(&self) -> Line {
        let given = self.o.averages.as_ref();
        given.map(|n| words!["--n_averages", n]).unwrap_or_default()
    }

    /// `--stopmask <the mask>`.
    fn stopped(&self) -> Line {
        if self.o.given.stop_mask {
            words!["--stopmask", self.at("mri/stopmask.scm.mgz")]
        } else {
            Vec::new()
        }
    }

    /// `--restore-255`: the voxels that were filled for the surfaces.
    fn restored(&self) -> Option<&'static str> {
        (self.o.given.fix_ento || self.o.given.fix_acj).then_some("--restore-255")
    }

    /// How far a longitudinal subject's surface may move.
    fn kept_near(&self) -> Line {
        if self.long() {
            words![["--max-cbv-dist", "3.5"]]
        } else {
            Vec::new()
        }
    }

    /// The first lines of `mris_place_surface`: the limits, the volumes, the hemisphere.
    fn placed(&self, h: &str) -> Line {
        words![
            "mris_place_surface",
            "--adgws-in",
            limits(h),
            "--seg",
            self.segmentation(),
            "--threads",
            &self.threads,
            ["--wm", "wm.mgz", "--invol", "brain.finalsurfs.mgz"],
            format!("--{h}")
        ]
    }

    /// The white surface before the regions are known.
    pub fn first_white(&mut self, h: &str) -> Result<(), Stop> {
        self.quiet_title(&format!("WhitePreAparc {h}"));
        let surf = |n: &str| format!("../surf/{h}.{n}");
        let (orig, made) = (surf("orig"), surf("white.preaparc"));
        let aseg = self.o.use_aseg.then(|| self.segmentation());
        let line = words![
            "mris_place_surface",
            "--adgws-in",
            limits(h),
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
            aseg.map(|a| words!["--seg", a])
        ];
        let line = if self.long() {
            words![line, self.restored(), self.kept_near(), self.averages()]
        } else {
            words![line, self.restored(), ["--nsmooth", "5"], self.averages()]
        };
        let line = words![line, self.stopped(), self.x("WhitePreAparc")];
        let sources = words![
            limits(h),
            ["wm.mgz", "brain.finalsurfs.mgz"],
            orig,
            aseg,
            self.stopped().into_iter().nth(1)
        ];
        self.made(&made, &sources, &line, &format!("{h}.white.preaparc"))
    }

    pub fn final_surfaces(&mut self) -> Result<(), Stop> {
        let bright = self.o.high_myelin.clone();
        for h in self.sides().into_iter().filter(|_| bright.is_some()) {
            self.high_myelin(h)?;
        }
        if self.o.conf2hires {
            return self.fine_surfaces();
        }
        if self.o.steps.has(Step::White) {
            for h in self.sides() {
                self.white(h)?;
            }
        }
        if self.o.steps.has(Step::Pial) {
            for h in self.sides() {
                self.pial(h)?;
            }
        }
        Ok(())
    }

    /// `-high-myelin`: the average subject's label of the highly myelinated cortex on the subject.
    fn high_myelin(&mut self, h: &str) -> Result<(), Stop> {
        let line = text![b"#@# HighMyelinLabel ", h, b" ", self.now()];
        self.say(To::ALL, line);
        if self.o.dry {
            return Ok(());
        }
        let average = |n: String| text![self.home, b"/subjects/fsaverage/", n];
        let (label, sphere) = (
            average(format!("label/{h}.high-myelin.label")),
            average(format!("surf/{h}.sphere.reg")),
        );
        let own = self.at(&format!("surf/{h}.sphere.reg"));
        let made = self.at(&format!("label/{h}.high-myelin.label"));
        if !self.needed(&made, &[sphere.clone(), label.clone(), own.clone()]) {
            self.say(
                To::ALL,
                format!("   {h}.high-myelin.label update not needed"),
            );
            return Ok(());
        }
        self.work(&words![
            "mris_apply_reg",
            "--src-label",
            label,
            "--streg",
            sphere,
            own,
            "--trg",
            made
        ])
    }

    fn white(&mut self, h: &str) -> Result<(), Stop> {
        self.quiet_title(&format!("WhiteSurfs {h}"));
        let surf = |n: &str| format!("../surf/{h}.{n}");
        let (from, made) = (
            surf(if self.long() {
                "orig_white"
            } else {
                "white.preaparc"
            }),
            surf("white"),
        );
        let cortex = format!("../label/{h}.cortex.label");
        let g = &self.o.given;
        let label = self.at(&format!("label/{h}.high-myelin.label"));
        let bright = self.o.high_myelin.as_ref();
        let line = words![
            self.placed(h),
            "--i",
            &*from,
            "--o",
            &*made,
            ["--white", "--nsmooth", "0"],
            "--rip-label",
            &*cortex,
            ["--rip-bg", "--rip-surf"],
            &*from,
            "--aparc",
            format!("../label/{h}.aparc.annot"),
            g.rip_wmsa.then_some("--rip-wmsa"),
            g.rip_lesion.then_some("--rip-lesion"),
            g.first_peak.then_some("--first-peak-d1"),
            self.kept_near(),
            self.averages(),
            self.stopped(),
            self.restored(),
            bright.map(|v| words!["--alt-border-low", &label, v]),
            self.x("PlaceWhiteSurf")
        ];
        let points = format!("../surf/repos.{h}.white.json");
        let sources = words![
            limits(h),
            self.segmentation(),
            ["wm.mgz", "brain.finalsurfs.mgz"],
            from,
            cortex,
            bright.map(|_| label.clone()),
            self.stopped().into_iter().nth(1),
            self.there(&*points).then_some(&*points)
        ];
        if self.placed_anew(&made, &sources, &line, &format!("{h}.white"))? {
            self.repositioned(h, &made, &points, "white", "ReposWhiteSurf")?;
        }
        Ok(())
    }

    fn pial(&mut self, h: &str) -> Result<(), Stop> {
        self.quiet_title(&format!("T1PialSurf {h}"));
        let surf = |n: &str| format!("../surf/{h}.{n}");
        let (white, made) = (surf("white"), surf("pial.T1"));
        let from = if self.long() {
            surf("orig_pial")
        } else {
            white.clone()
        };
        let (cortex, wide) = (
            format!("../label/{h}.cortex.label"),
            format!("../label/{h}.cortex+hipamyg.label"),
        );
        let blend = self
            .long()
            .then(|| words![["--blend-surf", ".25"], &*white]);
        let line = words![
            self.placed(h),
            "--i",
            &*from,
            "--o",
            &*made,
            ["--pial", "--nsmooth", "0"],
            "--rip-label",
            &*wide,
            "--pin-medial-wall",
            &*cortex,
            "--aparc",
            format!("../label/{h}.aparc.annot"),
            "--repulse-surf",
            &*white,
            "--white-surf",
            &*white,
            self.o.given.first_peak.then_some("--first-peak-d1"),
            self.restored(),
            self.kept_near(),
            blend,
            self.averages(),
            self.x("PlaceT1PialSurf")
        ];
        let second = self.o.t2pial || self.o.flairpial;
        let points = format!("../surf/repos.{h}.pial.json");
        let sources = words![
            limits(h),
            self.segmentation(),
            ["wm.mgz", "brain.finalsurfs.mgz"],
            from,
            white,
            wide,
            cortex,
            (!second && self.there(&*points)).then_some(&*points)
        ];
        let ran = self.placed_anew(&made, &sources, &line, &format!("{h}.pial"))?;
        if ran && !second {
            self.outer(h, "T1");
            self.repositioned(h, &surf("pial"), &points, "pial", "ReposPialSurf")?;
        }
        Ok(())
    }

    /// [`Stage::made`], and whether the surface was made.
    fn placed_anew(
        &mut self,
        made: &str,
        sources: &[Vec<u8>],
        line: &Line,
        touch: &str,
    ) -> Result<bool, Stop> {
        self.enter("mri");
        let needed = !self.o.dry && self.needed(made, sources);
        self.made(made, sources, line, touch)?;
        Ok(needed)
    }

    /// `<h>.pial`: a link to the outer surface that counts.
    fn outer(&mut self, h: &str, kind: &str) {
        self.enter("surf");
        let (to, name) = (
            self.gii(&format!("{h}.pial.{kind}")),
            self.gii(&format!("{h}.pial")),
        );
        let _ = self.link(to.as_bytes(), name.as_bytes(), true);
        self.enter("mri");
    }

    /// The points that a person set move a surface once it is made.
    fn repositioned(
        &mut self,
        h: &str,
        surface: &str,
        points: &str,
        touch: &str,
        key: &str,
    ) -> Result<(), Stop> {
        if !self.there(points) {
            return Ok(());
        }
        let line = words![
            "mris_reposition_surface",
            "-s",
            surface,
            ["-v", "brain.finalsurfs.mgz"],
            "-p",
            points,
            "-o",
            surface,
            self.x(key)
        ];
        self.tell(&line);
        self.work(&line)?;
        self.touch(&format!("repos.{h}.{touch}"), &line);
        Ok(())
    }

    /// `-conf2hires`: the white and the outer surface from the image at its own voxels.
    fn fine_surfaces(&mut self) -> Result<(), Stop> {
        let _ = std::fs::write(path_of(&self.at("scripts/DoConf2Hires")), b"");
        let g = &self.o.given;
        let bright = self.o.high_myelin.as_ref();
        let line = words![
            "conf2hires",
            "--threads",
            &self.threads,
            self.o.t2pial.then_some("--T2"),
            self.o.flairpial.then_some("--FLAIR"),
            g.first_peak.then_some("--first-peak-d1"),
            bright.map(|v| words!["--high-myelin", v]),
            self.stopped(),
            "--s",
            &self.subject,
            if self.o.cubic { "--cubic" } else { "--trilin" },
            self.o.force.then_some("--force-update"),
            self.x("conf2hires")
        ];
        self.enter("");
        self.say(To::BOTH, line.join(&b' '));
        self.work(&line)?;
        let text = text![line.join(&b' '), b"\n"];
        let _ = std::fs::write(path_of(&self.at("touch/conf2hires")), text);
        Ok(())
    }

    /// `-T2pial`, `-FLAIRpial`: the outer surface with the help of a second image.
    pub fn second_image(&mut self) -> Result<(), Stop> {
        if (!self.o.t2pial && !self.o.flairpial) || self.o.conf2hires {
            return Ok(());
        }
        let kind = if self.o.t2pial { "T2" } else { "FLAIR" };
        self.title(LONG, "Refine Pial Surfs w/ T2/FLAIR");
        self.enter("scripts");
        let made = self.at(&format!("mri/{kind}.mgz"));
        let norm = self.at(&format!("mri/{kind}.norm.mgz"));
        if self.o.dry || !path_of(&made).exists() {
            self.second_volume(kind, &norm)?;
        }
        let brain = self.at("mri/brain.finalsurfs.mgz");
        let whole = self.env.get("FS_RCA_T2_MASK_71") == Some(b"0");
        let how = if whole {
            words![["-T", "1"]]
        } else {
            words![["-transfer", "255", "-keep_mask_deletion_edits"]]
        };
        self.step(&words!["mri_mask", how, norm, brain, made])?;
        for h in self.sides() {
            self.second_pial(h, kind)?;
        }
        Ok(())
    }

    /// The second image on the subject's grid, its intensities those of the first.
    fn second_volume(&mut self, kind: &str, norm: &[u8]) -> Result<(), Stop> {
        let raw = self.second_raw(kind)?;
        let auto = self.at(&format!("mri/transforms/{kind}raw.auto.lta"));
        let lta = self.at(&format!("mri/transforms/{kind}raw.lta"));
        if !self.second_long(kind, &lta)? {
            let edited = path_of(&auto).exists() && path_of(&lta).exists() && !alike(&auto, &lta);
            let made = if self.long() { &lta } else { &auto };
            let line = words![
                "bbregister",
                "--s",
                &self.subject,
                "--mov",
                &raw,
                "--lta",
                made,
                ["--init-coreg", "--T2"],
                ["--gm-proj-abs", "2", "--wm-proj-abs", "1"],
                self.x("bbregister"),
                self.o.one_side().map(|h| format!("--{h}-only")),
                "--no-coreg-ref-mask"
            ];
            self.step(&line)?;
            if !edited && !self.long() {
                let line = words!["cp", &auto, &lta];
                self.show(&line);
                self.clocked(&line)?;
            }
        }
        let (orig, before) = (
            self.at("mri/orig.mgz"),
            self.at(&format!("mri/{kind}.prenorm.mgz")),
        );
        let cubic = self.o.cubic.then(|| words![["-rt", "cubic", "-ns", "1"]]);
        let line = words![
            "mri_convert",
            ["-odt", "float"],
            "-at",
            &lta,
            cubic,
            "-rl",
            orig,
            &raw,
            &before
        ];
        self.work(&line)?;
        let white = |h: &str| {
            words![
                "-surface",
                self.at(&format!("surf/{h}.white")),
                "identity.nofile"
            ]
        };
        let surfaces: Line = self.sides().into_iter().flat_map(white).collect();
        let line = words![
            "mri_normalize",
            self.seed(),
            ["-sigma", "0.5", "-nonmax_suppress", "0", "-min_dist", "1"],
            "-aseg",
            self.at("mri/aseg.presurf.mgz"),
            surfaces,
            before,
            norm.to_vec()
        ];
        self.step(&line)
    }

    fn second_pial(&mut self, h: &str, kind: &str) -> Result<(), Stop> {
        self.quiet_title(&format!("MMPialSurf {h}"));
        let surf = |n: &str| format!("../surf/{h}.{n}");
        let (from, white, made) = (
            surf("pial.T1"),
            surf("white"),
            surf(&format!("pial.{kind}")),
        );
        let (cortex, wide) = (
            format!("../label/{h}.cortex.label"),
            format!("../label/{h}.cortex+hipamyg.label"),
        );
        let image = format!("{kind}.mgz");
        let line = words![
            "mris_place_surface",
            "--adgws-in",
            limits(h),
            "--seg",
            self.segmentation(),
            ["--wm", "wm.mgz"],
            "--threads",
            &self.threads,
            ["--invol", "brain.finalsurfs.mgz"],
            format!("--{h}"),
            "--i",
            &*from,
            "--o",
            &*made,
            ["--pial", "--nsmooth", "0"],
            "--rip-label",
            &*wide,
            "--pin-medial-wall",
            &*cortex,
            "--white-surf",
            &*white,
            "--aparc",
            format!("../label/{h}.aparc.annot"),
            "--repulse-surf",
            &*white,
            "--mmvol",
            &*image,
            kind,
            self.averages(),
            self.x("PlaceMMPialSurf")
        ];
        let points = format!("../surf/repos.{h}.pial.json");
        let sources = words![
            from,
            ["brain.finalsurfs.mgz", "wm.mgz"],
            wide,
            cortex,
            white,
            limits(h),
            self.there(&*points).then_some(&*points),
            image
        ];
        let ran = self.placed_anew(&made, &sources, &line, "")?;
        if ran {
            self.outer(h, kind);
            self.repositioned(h, &surf("pial"), &points, "pial", "ReposPialSurf")?;
        }
        Ok(())
    }
}

/// The limits of the intensities at the borders.
fn limits(h: &str) -> String {
    format!("../surf/autodet.gw.stats.{h}.dat")
}

/// Whether two transform files say the same (their first lines and the files that they name apart).
fn alike(a: &[u8], b: &[u8]) -> bool {
    let read = |name: &[u8]| -> Vec<Vec<u8>> {
        let text = std::fs::read(path_of(name)).unwrap_or_default();
        let lines = text.split(|&c| c == b'\n');
        let counts = |l: &&[u8]| !l.contains(&b'#') && !l.windows(8).any(|w| w == b"filename");
        lines.filter(counts).map(<[u8]>::to_vec).collect()
    };
    read(a) == read(b)
}
