// SPDX-License-Identifier: Apache-2.0
//! The first steps and the steps on the volumes (`specs/recon-all.md` §7, §8).

use larmorx_fs_core::Stop;
use larmorx_fs_core::files::path_of;

use crate::stage::{Stage, To};
use crate::start::cleaned;
use crate::steps::Step;
use crate::system::{last_part, minute, why};
use crate::texts;
use crate::words::{text, words};

/// The rules above a step's name.
const LONG: usize = 44;
const EM: usize = 37;
const CA: usize = 38;

const TAL: &str = "transforms/talairach.xfm";

impl Stage<'_> {
    pub fn volumes(&mut self) -> Result<(), Stop> {
        self.clean()?;
        self.inputs()?;
        if self.o.steps.has(Step::MotionCor) {
            self.motion()?;
        }
        self.networks()?;
        if self.o.steps.has(Step::Deface) {
            self.title(LONG, "Deface");
            self.enter("mri");
            let average = |n: &str| text![self.home, b"/average/", n];
            let line = words![
                "mri_deface",
                "orig.mgz",
                average("talairach_mixed_with_skull.gca"),
                average("face.gca"),
                "orig_defaced.mgz"
            ];
            self.step(&line)?;
        }
        self.talairach_steps()?;
        self.intensities()?;
        self.skull()?;
        self.atlas()?;
        self.labels()?;
        self.white_matter()
    }

    // ------------------------------------------------------------------ what a person edited

    fn clean(&mut self) -> Result<(), Stop> {
        if self.o.super_clean {
            self.super_clean();
        }
        for kind in self.o.clean.clone() {
            for name in cleaned(kind) {
                let (from, to) = (self.at(name), self.at("trash"));
                self.show(&words!["mv", "-f", &from, &to]);
                if self.o.dry {
                    continue;
                }
                let found = matching(&from);
                if name.contains('*') && found.is_empty() {
                    self.put(To::BOTH, b"mv: No match.\n");
                }
                let names = if name.contains('*') {
                    found
                } else {
                    vec![from]
                };
                for from in names {
                    let place = text![to, b"/", last_part(&from)];
                    if let Err(e) = std::fs::rename(path_of(&from), path_of(&place)) {
                        self.put(
                            To::BOTH,
                            &text![b"mv: cannot stat '", from, b"': ", why(&e), b"\n"],
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Everything goes but the images as they were converted.
    fn super_clean(&mut self) {
        let keep = path_of(&self.at("mri/orig"));
        for name in [
            "label",
            "mri",
            "mri/transforms",
            "scripts",
            "stats",
            "surf",
            "tmp",
            "touch",
            "trash",
        ] {
            let Ok(all) = std::fs::read_dir(path_of(&self.at(name))) else {
                continue;
            };
            for file in all
                .flatten()
                .map(|f| f.path())
                .filter(|f| !f.is_dir() && *f != keep)
            {
                let _ = std::fs::remove_file(file);
            }
        }
    }

    // ------------------------------------------------------------------ §7

    fn inputs(&mut self) -> Result<(), Stop> {
        let images = std::mem::take(&mut self.o.inputs);
        let mut first: Option<[Vec<u8>; 3]> = None;
        for (k, image) in images.iter().enumerate() {
            self.go("");
            let made = self.at(&format!("mri/orig/{:03}.mgz", k + 1));
            self.step(&words!["mri_convert", image, &made])?;
            if self.o.dry {
                continue;
            }
            let size = [
                self.asked("--nrows", &made)?,
                self.asked("--ncols", &made)?,
                self.asked("--nslices", &made)?,
            ];
            let one = first.get_or_insert_with(|| size.clone());
            if *one != size {
                let (one, two) = (one.join(&b' '), size.join(&b' '));
                self.say(To::BOTH, "ERROR: inputs have mismatched dimensions!");
                self.say(To::BOTH, text![self.at("mri/orig/001.mgz"), b" is ", one]);
                return Err(self.refuse(text![made, b" is ", two]));
            }
        }
        self.o.inputs = images;
        for (image, title, name) in [
            (self.o.t2.clone(), "T2/FLAIR Input", "T2raw"),
            (self.o.flair.clone(), "T2/FLAIR Input", "FLAIRraw"),
            (self.o.xmask.clone(), "Brain Mask Input", "rawmask"),
        ] {
            let Some(image) = image else { continue };
            self.title(LONG, title);
            self.go("");
            let made = self.at(&format!("mri/orig/{name}.mgz"));
            self.step(&words!["mri_convert", ["--no_scale", "1"], image, made])?;
        }
        Ok(())
    }

    /// The runs of a subject, by their names.
    fn runs(&self) -> Vec<Vec<u8>> {
        let found = |folder: &str| -> Vec<Vec<u8>> {
            let place = self.at(folder);
            let names = std::fs::read_dir(path_of(&place))
                .into_iter()
                .flatten()
                .flatten();
            let names = names.map(|f| larmorx_fs_core::env::os_bytes(&f.file_name()));
            let run = |n: &Vec<u8>| {
                n.len() == 7 && n[..3].iter().all(u8::is_ascii_digit) && &n[3..] == b".mgz"
            };
            let mut names: Vec<Vec<u8>> =
                names.filter(run).map(|n| text![place, b"/", n]).collect();
            names.sort();
            names
        };
        let runs = found("mri/orig");
        if runs.is_empty() { found("mri") } else { runs }
    }

    fn motion(&mut self) -> Result<(), Stop> {
        self.title(LONG, "MotionCor");
        self.enter("");
        let runs = self.runs();
        let raw = self.at("mri/rawavg.mgz");
        if runs.is_empty() {
            return Err(self.refuse("ERROR: no run data found in ".to_owned() + &String::from_utf8_lossy(&self.at("mri")) + ". Make sure to\nhave a volume called 001.mgz in  " + &String::from_utf8_lossy(&self.at("mri/orig")) + ".\nIf you have a second run of data call it 002.mgz, etc.\nSee also: http://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Conversion"));
        }
        if !self.o.dry {
            self.say(To::BOTH, format!("Found {} runs", runs.len()));
            for run in &runs {
                self.say(To::BOTH, run);
            }
        }
        for run in &runs {
            self.say(To::BOTH, "Checking for (invalid) multi-frame inputs...");
            let frames = if self.o.dry {
                b"1".to_vec()
            } else {
                self.asked("--nframes", run)?
            };
            if frames != b"1" {
                let text = text![
                    b"ERROR: input(s) cannot have multiple frames!\n",
                    run,
                    b" has ",
                    frames,
                    b" frames"
                ];
                return Err(self.refuse(text));
            }
        }
        if let [run] = &runs[..] {
            self.put(To::BOTH, texts::RUNS.as_bytes());
            self.step(&words!["cp", run, &raw])?;
        } else {
            let beside = |name: &Vec<u8>, end: &str| text![name[..name.len() - 4], end];
            let each = |end: &str| runs.iter().map(|r| beside(r, end)).collect::<Vec<_>>();
            let line = words![
                "mri_robust_template",
                "--mov",
                &runs,
                ["--average", "1"],
                "--template",
                &raw,
                "--satit",
                ["--inittp", "1"],
                "--fixtp",
                "--noit",
                "--iscale",
                "--iscaleout",
                each("-iscale.txt"),
                ["--subsample", "200"],
                "--lta",
                each(".lta")
            ];
            self.go("");
            self.step(&line)?;
        }
        self.told_header(&raw)?;
        self.go("");
        let orig = self.at("mri/orig.mgz");
        let wide = path_of(&self.at("tmp/cw256")).exists();
        let to = if self.o.least {
            "--conform_min"
        } else {
            "--conform"
        };
        let cubic = self
            .o
            .cubic
            .then_some(vec![b"-rt".to_vec(), b"cubic".to_vec()]);
        let line = words![
            "mri_convert",
            &raw,
            &orig,
            cubic,
            self.o.conform_dc.then_some("--conform-dc"),
            (!self.o.conf2hires || !self.o.least).then_some(to),
            wide.then_some("--cw256")
        ];
        self.step(&line)?;
        if !self.o.dry {
            self.touch("conform", &line);
        }
        let transform = self.at("mri/transforms/talairach.xfm");
        self.step(&words![
            "mri_add_xform_to_header",
            "-c",
            transform,
            &orig,
            &orig
        ])?;
        let header = self.told_header(&orig)?;
        let view = field_of_view(&header).filter(|v| *v > 256.0 && !wide && !self.o.least);
        if let Some(view) = view {
            let rule = "*".repeat(40);
            self.put(To::BOTH, &text![b"\n", rule, format!("\nERROR! FOV={view:.3} > 256\nInclude the flag -cw256 with recon-all!\nInspect orig.mgz to ensure the head is fully visible.\n"), rule, b"\n\n"]);
            return Err(self.failed());
        }
        if !self.o.dry {
            let lta = self.at("mri/rawavg2orig.lta");
            let line = words![
                "lta_convert",
                ["--inlta", "identity.nofile"],
                "--src",
                raw,
                "--trg",
                orig,
                "--outlta",
                lta,
                "--subject",
                &self.subject
            ];
            self.say(To::BOTH, line.join(&b' '));
            self.work(&line)?;
        }
        Ok(())
    }

    /// `mri_info`'s answer to one question about a volume.
    fn asked(&mut self, question: &str, name: &[u8]) -> Result<Vec<u8>, Stop> {
        let line = words!["mri_info", question, name.to_vec()];
        let (programs, env, folder, mode) = (
            self.programs,
            self.env.clone(),
            self.folder.clone(),
            self.p.mode(),
        );
        let call = crate::programs::Call {
            argv: &line,
            folder: &folder,
            env: &env,
            mode,
        };
        let mut said = Vec::new();
        let ended = programs.run(&call, &mut |from, text| {
            if from == crate::programs::Stream::Out {
                said.extend_from_slice(text);
            }
        });
        if ended.is_ok_and(|e| e.status == 0) {
            Ok(crate::words::split(&said).join(&b' '))
        } else {
            Err(self.failed())
        }
    }

    /// What `mri_info` says of a volume, under a line of its own.
    fn told_header(&mut self, name: &[u8]) -> Result<Vec<u8>, Stop> {
        let line = words!["mri_info", name.to_vec()];
        self.show(&line);
        if self.o.dry {
            return Ok(Vec::new());
        }
        self.say(
            To::BOTH,
            text![
                last_part(name),
                b" ========================================"
            ],
        );
        let (said, status) = self.listen(&line)?;
        if status == 0 {
            Ok(said)
        } else {
            Err(self.failed())
        }
    }

    /// The steps by neural networks: larmorx has none of them.
    fn networks(&mut self) -> Result<(), Stop> {
        let g = self.o.given.clone();
        let asked = [
            (g.synthstrip, "mri_synthstrip"),
            (g.synthseg || g.cblum || g.synthseg_surf, "mri_synthseg"),
            (g.synthsr, "mri_synthsr"),
            (g.synthmorph, "fs-synthmorph-reg"),
            (g.fix_mca, "mri_mcadura_seg"),
            (g.fix_vsinus, "mri_vsinus_seg"),
            (g.fix_ento, "mri_entowm_seg"),
            (g.samseg || self.o.samseg_reg, "samseg"),
        ];
        match asked
            .iter()
            .find(|(on, program)| *on && !self.programs.has(program))
        {
            Some((_, program)) => Err(self.lacking(program)),
            None => Ok(()),
        }
    }

    pub fn lacking(&mut self, program: &str) -> Stop {
        let text = format!(
            "larmorx does not have a clean room of {program} yet: larmorx-freesurfer's recon-all (--implementation replica) runs it from your own FreeSurfer"
        );
        self.refuse(text)
    }

    // ------------------------------------------------------------------ the Talairach transform

    fn talairach_steps(&mut self) -> Result<(), Stop> {
        let (make, check) = (
            self.o.steps.has(Step::Talairach),
            self.o.steps.has(Step::TalCheck),
        );
        // (a check that fails tries another atlas, then another program)
        let mut tries = 0;
        loop {
            if make {
                self.talairach(tries)?;
            }
            self.linked()?;
            if !check {
                return Ok(());
            }
            let again = make && tries < 2 && !(tries == 1 && self.o.mritotal);
            if self.talairach_check(tries, again)? {
                return Ok(());
            }
            tries += 1;
        }
    }

    fn talairach(&mut self, tries: usize) -> Result<(), Stop> {
        self.title(LONG, "Talairach");
        self.go("mri");
        let auto = "transforms/talairach.auto.xfm";
        let total = self.o.mritotal || tries == 2;
        let from = if self.o.tal_nu {
            "nu.mgz"
        } else {
            "orig_nu.mgz"
        };
        if !self.o.tal_nu && !self.o.samseg_reg {
            let line = words![
                "mri_nu_correct.mni",
                "--no-rescale",
                ["--i", "orig.mgz"],
                ["--o", "orig_nu.mgz"],
                self.bias(),
                ["--n", "1"],
                ["--proto-iters", "1000"],
                ["--distance", "50"],
                self.x("mri_nu_correct.mni")
            ];
            self.step(&line)?;
        }
        if self.o.samseg_reg {
            self.step(&words![
                "run_samseg",
                ["-i", "orig.mgz"],
                ["-o", "samseg"],
                "--reg-only"
            ])?;
            self.step(&words![
                "lta_convert",
                ["--inlta", "samseg/samseg.talairach.lta"],
                "--outmni",
                auto
            ])?;
        } else if total {
            self.step(&words![
                "talairach",
                "--i",
                from,
                "--xfm",
                auto,
                self.x("talairach")
            ])?;
        } else {
            let young = self.o.young || tries == 1;
            let atlas = self
                .o
                .tal_atlas
                .clone()
                .filter(|_| tries == 0)
                .or_else(|| young.then(|| b"3T18yoSchwartzReactN32_as_orig".to_vec()));
            let atlas = atlas.map(|a| words!["--atlas", a]);
            self.show(&words![
                "talairach_avi",
                "--i",
                from,
                "--xfm",
                auto,
                atlas.clone().unwrap_or_default(),
                self.x("talairach_avi")
            ]);
            self.say(
                To::ALL,
                "talairach_avi log file is transforms/talairach_avi.log...",
            );
            let line = words![
                "talairach_avi",
                "--i",
                from,
                "--xfm",
                auto,
                atlas.unwrap_or_default(),
                self.x("talairach_avi")
            ];
            self.work(&line)?;
        }
        let clean = tries > 0 || self.o.clean.contains(&crate::options::Clean::Talairach);
        let line = words!["cp", auto, TAL];
        if self.there(TAL) && !clean {
            self.put(To::BOTH, texts::TALAIRACH_KEPT.as_bytes());
        } else {
            if self.there(TAL) {
                let to = format!("transforms/bak/talairach.xfm.{}", minute(self.p));
                self.work(&words!["cp", TAL, to])?;
            }
            self.step(&line)?;
        }
        self.touch("talairach", &line);
        let lta = "transforms/talairach.xfm.lta";
        if self.o.dry || self.needed(lta, &[TAL.into()]) {
            let to = text![self.home, b"/average/mni305.cor.mgz"];
            let line = words![
                "lta_convert",
                ["--src", "orig.mgz"],
                "--trg",
                to,
                "--inxfm",
                TAL,
                "--outlta",
                lta,
                ["--subject", "fsaverage"],
                "--ltavox2vox"
            ];
            self.plain_untimed(&line)?;
        }
        Ok(())
    }

    /// A command told on its line, whose program runs without the clock.
    fn plain_untimed(&mut self, line: &crate::words::Line) -> Result<(), Stop> {
        self.tell(line);
        if self.o.dry {
            return Ok(());
        }
        if self.untimed(line, To::BOTH, To::BOTH)?.status == 0 {
            Ok(())
        } else {
            Err(self.failed())
        }
    }

    /// `--ants-n4`, `--ants-n3` or neither.
    fn bias(&self) -> Option<&'static str> {
        let g = &self.o.given;
        if g.n3 {
            Some("--ants-n3")
        } else {
            (!g.no_n4).then_some("--ants-n4")
        }
    }

    /// The Talairach transform in the place of a registration, for the flags that ask so.
    fn linked(&mut self) -> Result<(), Stop> {
        let before = self.folder.clone();
        self.enter("mri/transforms");
        let (inner, outer) = (
            crate::system::real(&self.folder),
            crate::system::real(&before),
        );
        self.say(To::OUT, text![inner, b" ", outer, b" "]);
        for (on, name) in [
            (!self.o.emreg_strip, "talairach_with_skull.lta"),
            (!self.o.emreg_aseg, "talairach.lta"),
        ] {
            if on {
                let line = words!["ln", "-sf", "talairach.xfm.lta", name];
                self.say(To::BOTH, line.join(&b' '));
                self.work(&line)?;
            }
        }
        self.folder = before;
        self.say(To::OUT, text![outer, b" "]);
        Ok(())
    }

    /// The check: whether it passed; one that failed is an error unless something else can be tried.
    fn talairach_check(&mut self, tries: usize, again: bool) -> Result<bool, Stop> {
        self.title(LONG, "Talairach Failure Detection");
        self.go("mri");
        let line = words![
            "talairach_afd",
            ["-T", "0.005"],
            "-xfm",
            TAL,
            self.x("talairach_afd")
        ];
        self.show(&line);
        let log = self.at("mri/transforms/talairach_avi.log");
        let mut good = true;
        if !self.o.dry {
            good = self.run(&line)?.status == 0;
        }
        let total = self.o.mritotal || tries == 2;
        if good && !total && path_of(&log).exists() {
            let awk = text![self.home, b"/bin/extract_talairach_avi_QA.awk"];
            self.show(&words!["awk", "-f", awk, &log]);
            self.show(&words!["tal_QC_AZS", &log]);
            let (value, text) = quality(&std::fs::read(path_of(&log)).unwrap_or_default());
            let _ = std::fs::write(
                path_of(&self.at("mri/transforms/talairach_avi_QA.log")),
                text,
            );
            let score = ((value - 0.9781) / 0.0044) as i64;
            self.say(To::BOTH, format!("TalAviQA: {value:.5}"));
            self.say(To::BOTH, format!("z-score: {score}"));
            if score < -9 {
                self.say(To::BOTH, "WARNING: Talairach QA check failed!");
                self.say(
                    To::BOTH,
                    format!("z-score of {score} is <= threshold of -9"),
                );
                good = false;
            }
        }
        if good {
            return Ok(true);
        }
        self.put(To::BOTH, texts::TALAIRACH_FAILED.as_bytes());
        if !again {
            return Err(self.failed());
        }
        let next = if tries == 0 {
            "INFO: Retrying Talairach align using 3T-based atlas...\n\n"
        } else {
            "INFO: Trying MINC mritotal to perform Talairach align...\n\n"
        };
        self.put(To::BOTH, next.as_bytes());
        Ok(false)
    }

    // ------------------------------------------------------------------ the intensities

    fn intensities(&mut self) -> Result<(), Stop> {
        if self.o.steps.has(Step::NuCorrect) {
            self.title(LONG, "Nu Intensity Correction");
            self.enter("mri");
            if self.needed("nu.mgz", &["orig.mgz".into()]) {
                let fast = self.o.three_tesla.then_some(vec![
                    b"--proto-iters".to_vec(),
                    b"1000".to_vec(),
                    b"--distance".to_vec(),
                    b"50".to_vec(),
                ]);
                let times = if self.o.three_tesla {
                    b"1".to_vec()
                } else {
                    self.o.nu_iterations.clone()
                };
                let bytes = self.o.to_bytes && (self.o.dry || self.there(TAL));
                let line = words![
                    "mri_nu_correct.mni",
                    ["--i", "orig.mgz"],
                    ["--o", "nu.mgz"],
                    bytes.then_some(vec![b"--uchar".to_vec(), TAL.into()]),
                    self.o.least.then_some("--cm"),
                    fast,
                    "--n",
                    times,
                    self.bias(),
                    self.x("mri_nu_correct.mni")
                ];
                self.step(&line)?;
                let transform = self.at("mri/transforms/talairach.xfm");
                self.step(&words![
                    "mri_add_xform_to_header",
                    "-c",
                    transform,
                    "nu.mgz",
                    "nu.mgz"
                ])?;
                let now = text![self.now(), b"\n"];
                let _ = std::fs::write(path_of(&self.at("touch/nu.touch")), now);
            }
        }
        if self.o.given.skip_nu {
            self.enter("mri");
            let here = crate::system::real(&self.folder);
            self.say(To::OUT, text![here, b" ", here, b" "]);
            let _ = self.link(b"orig.mgz", b"nu.mgz", true);
            self.say(To::OUT, text![here, b" "]);
        }
        if self.o.steps.has(Step::Normalization) {
            self.title(LONG, "Intensity Normalization");
            self.go("mri");
            let points = self.at("tmp/control.dat");
            let points = path_of(&points).exists().then(|| words!["-f", points]);
            let line = words![
                "mri_normalize",
                "-g",
                &self.o.gradient,
                self.seed(),
                points,
                self.times(&self.o.norm1),
                self.protocol(),
                self.o.least.then_some("-noconform"),
                self.x("mri_normalize"),
                "nu.mgz",
                "T1.mgz"
            ];
            self.step(&line)?;
            self.touch("inorm1", &line);
        }
        Ok(())
    }

    /// `-n` and `-b` of `mri_normalize`.
    fn times(&self, values: &[Option<Vec<u8>>; 2]) -> crate::words::Line {
        let mut line = Vec::new();
        for (flag, value) in ["-n", "-b"].into_iter().zip(values) {
            if let Some(value) = value {
                line.extend(words![flag, value]);
            }
        }
        line
    }

    /// `-mprage` or `-washu_mprage`.
    fn protocol(&self) -> Option<&'static str> {
        if self.o.washu {
            Some("-washu_mprage")
        } else {
            self.o.mprage.then_some("-mprage")
        }
    }

    // ------------------------------------------------------------------ the skull

    fn skull(&mut self) -> Result<(), Stop> {
        if !self.o.steps.has(Step::SkullStrip) {
            return Ok(());
        }
        self.title(LONG, "Skull Stripping");
        self.go("mri");
        let w = self.o.watershed.clone();
        let (atlas, lta) = (self.gca_skull(), "transforms/talairach_with_skull.lta");
        let made = !self.there(lta) || self.o.clean.contains(&crate::options::Clean::Lta);
        if !w.no_gca && !w.from_talairach && self.o.emreg_strip && made {
            let line = words![
                "mri_em_register",
                self.side_option(),
                "-skull",
                self.x("mri_em_register"),
                "nu.mgz",
                &atlas,
                lta
            ];
            self.step(&line)?;
            self.touch("skull.lta", &line);
        }
        if self.o.multistrip {
            return self.multistrip(&atlas, lta);
        }
        let clean = self.o.clean.contains(&crate::options::Clean::BrainMask);
        let keep = (self.there("brainmask.auto.mgz") && self.there("brainmask.mgz") && !clean)
            .then(|| {
                words![
                    "-keep",
                    "brainmask.auto.mgz",
                    "brainmask.mgz",
                    "brainmask.mgz"
                ]
            });
        let with = (!w.no_gca).then(|| {
            words![
                "-brain_atlas",
                &atlas,
                if w.from_talairach { TAL } else { lta }
            ]
        });
        let mut how = Vec::new();
        for (on, flag) in [(w.atlas, "-atlas"), (w.less, "-less"), (w.more, "-more")] {
            how.extend(words![on.then_some(flag)]);
        }
        if let Some(height) = &w.threshold {
            how.extend(words!["-h", height]);
        }
        for seed in &w.seeds {
            how.extend(words!["-s", seed.to_vec()]);
        }
        let line = words![
            "mri_watershed",
            keep,
            "-T1",
            with,
            how,
            self.x("mri_watershed"),
            "T1.mgz",
            "brainmask.auto.mgz"
        ];
        self.step(&line)?;
        self.touch("skull_strip", &line);
        self.cut()?;
        self.masked()
    }

    /// `mri_gcut`: what is left of the skull is cut away.
    fn cut(&mut self) -> Result<(), Stop> {
        if !self.o.gcut {
            return Ok(());
        }
        self.step(&words!["rm", "-f", "brainmask.gcuts.mgz"])?;
        let line = words![
            "mri_gcut",
            self.x("mri_gcut"),
            ["-110", "-mult"],
            [
                "brainmask.auto.mgz",
                "T1.mgz",
                "brainmask.auto.mgz",
                "brainmask.gcuts.mgz"
            ]
        ];
        self.step(&line)?;
        self.put(To::BOTH, texts::GCUT.as_bytes());
        Ok(())
    }

    /// The mask that a person may edit.
    fn masked(&mut self) -> Result<(), Stop> {
        let clean = self.o.clean.contains(&crate::options::Clean::BrainMask);
        if self.there("brainmask.mgz") && !clean {
            self.put(To::BOTH, texts::MASK_KEPT.as_bytes());
            return Ok(());
        }
        self.step(&words!["cp", "brainmask.auto.mgz", "brainmask.mgz"])
    }

    fn multistrip(&mut self, _atlas: &[u8], _lta: &str) -> Result<(), Stop> {
        Err(self.lacking("mri_log_likelihood"))
    }

    // ------------------------------------------------------------------ the atlas

    fn atlas(&mut self) -> Result<(), Stop> {
        let (atlas, lta) = (self.gca(), "transforms/talairach.lta");
        let mut mask = "brainmask.mgz";
        if let Some(own) = self.o.emreg_mask.clone() {
            mask = "extern.emreg.mask.mgz";
            let (orig, made) = (
                self.at("mri/orig.mgz"),
                self.at("mri/extern.emreg.mask.mgz"),
            );
            self.enter("mri");
            self.step(&words![
                "mri_vol2vol",
                "--mov",
                own,
                "--targ",
                orig,
                "--regheader",
                ["--interp", "nearest"],
                "--o",
                made
            ])?;
        }
        let side = self.side_option();
        if self.o.steps.has(Step::GcaReg) && self.o.emreg_aseg {
            self.title(EM, "EM Registration");
            self.go("mri");
            let one = side
                .clone()
                .map(|h| words![h, ["-spacing", "4", "-s", "7"]]);
            let line = words![
                "mri_em_register",
                one,
                ["-uns", "3"],
                "-mask",
                mask,
                self.x("mri_em_register"),
                "nu.mgz",
                &atlas,
                lta
            ];
            self.step(&line)?;
            self.touch("em_register", &line);
        }
        if self.o.steps.has(Step::CaNorm) {
            self.title(CA, "CA Normalize");
            self.go("mri");
            let points = self
                .o
                .ca_points
                .then(|| words!["-f", self.at("tmp/control.dat")]);
            let line = words![
                "mri_ca_normalize",
                side.clone(),
                points,
                ["-c", "ctrl_pts.mgz"],
                "-mask",
                "brainmask.mgz",
                self.x("mri_ca_normalize"),
                "nu.mgz",
                &atlas,
                lta,
                "norm.mgz"
            ];
            self.step(&line)?;
            self.touch("ca_normalize", &line);
        }
        if self.o.steps.has(Step::CaReg) {
            self.title(CA, "CA Reg");
            self.go("mri");
            let o = &self.o;
            let ventricles = if o.ventricles {
                vec![
                    b"-bigventricles".to_vec(),
                    b"-smoothness".to_vec(),
                    b"0.5".to_vec(),
                ]
            } else {
                words!["-nobigventricles"]
            };
            let option =
                |flag: &str, value: &Option<Vec<u8>>| value.as_ref().map(|v| words![flag, v]);
            let line = words![
                "mri_ca_register",
                side,
                option("-n", &o.iterations),
                option("-tol", &o.tol),
                o.uncompressed.then_some("-uncompress"),
                ventricles,
                o.renorm.then_some("-secondpassrenorm"),
                option("-twm", &o.twm),
                "-T",
                lta,
                o.align_after.then_some("-align-after"),
                "-mask",
                "brainmask.mgz"
            ];
            let line = words![
                line,
                self.x("mri_ca_register"),
                "norm.mgz",
                &atlas,
                "transforms/talairach.m3z"
            ];
            self.step(&line)?;
            self.touch("ca_register", &line);
        }
        if self.o.steps.has(Step::RmNeck) {
            self.title(CA, "Remove Neck");
            self.enter("mri");
            let mut transform = "transforms/talairach.m3z";
            if !self.there(transform) {
                transform = lta;
                self.say(
                    To::BOTH,
                    "INFO: transforms/talairach.m3z not found, using talairach.lta instead",
                );
            }
            let line = words![
                "mri_remove_neck",
                ["-radius", "25"],
                self.x("mri_remove_neck"),
                "nu.mgz",
                transform,
                &atlas,
                "nu_noneck.mgz"
            ];
            self.step(&line)?;
            self.touch("mri_remove_neck", &line);
        }
        if self.o.steps.has(Step::SkullLta) {
            self.title(CA, "SkullLTA");
            self.enter("mri");
            let skull = self.gca_skull();
            let line = words![
                "mri_em_register",
                "-skull",
                ["-t", lta],
                self.x("mri_em_register"),
                "nu_noneck.mgz",
                skull,
                "transforms/talairach_with_skull_2.lta"
            ];
            self.step(&line)?;
            self.touch("skull_2.lta", &line);
        }
        Ok(())
    }

    fn labels(&mut self) -> Result<(), Stop> {
        let atlas = self.gca();
        if self.o.steps.has(Step::CaLabel) {
            self.title(CA, "SubCort Seg");
            self.enter("mri");
            self.edits()?;
            let line = words![
                "mri_ca_label",
                ["-relabel_unlikely", "9", ".3"],
                ["-prior", "0.5"],
                self.o.align.then_some("-align"),
                self.side_option(),
                (!self.o.hypos).then_some("-nowmsa"),
                self.x("mri_ca_label"),
                "norm.mgz",
                "transforms/talairach.m3z",
                atlas,
                "aseg.auto_noCCseg.mgz"
            ];
            self.step(&line)?;
        }
        if self.o.steps.has(Step::CcSeg) {
            self.title(CA, "CC Seg");
            self.enter("mri");
            self.step(&words!["seg2cc", "--s", &self.subject])?;
        }
        if self.o.steps.has(Step::AsegMerge) {
            self.title(CA, "Merge ASeg");
            self.enter("mri");
            let edited = self.there("aseg.manedit.mgz");
            let from = if edited {
                words!["aseg.auto.mgz", "aseg.manedit.mgz"]
            } else {
                words!["aseg.auto.mgz"]
            };
            if self.o.dry || self.needed("aseg.presurf.mgz", &from) {
                let line = if edited {
                    words![
                        "mri_seg_diff",
                        ["--seg", "aseg.auto.mgz"],
                        ["--merged", "aseg.presurf.mgz"],
                        ["--diff-in", "aseg.manedit.mgz"]
                    ]
                } else {
                    words!["cp", "aseg.auto.mgz", "aseg.presurf.mgz"]
                };
                self.step(&line)?;
                self.touch("asegmerge", &line);
            }
        }
        Ok(())
    }

    /// What a person changed in the segmentation is kept before it is made again.
    fn edits(&mut self) -> Result<(), Stop> {
        if self.o.clean.contains(&crate::options::Clean::Aseg) {
            self.step(&words!["rm", "-f", "aseg.presurf.mgz", "aseg.manedit.mgz"])?;
        }
        if self.there("aseg.auto.mgz") && self.there("aseg.presurf.mgz") && !self.o.dry {
            let line = words![
                "mri_seg_diff",
                ["--seg1", "aseg.auto.mgz"],
                ["--seg2", "aseg.presurf.mgz"],
                ["--diff", "aseg.manedit.mgz"]
            ];
            self.step(&line)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------ the white matter

    fn white_matter(&mut self) -> Result<(), Stop> {
        let segmentation = if self.o.given.synthseg_surf {
            "synthseg.rca.mgz"
        } else {
            "aseg.presurf.mgz"
        };
        if self.o.steps.has(Step::Normalization2) {
            self.title(LONG, "Intensity Normalization2");
            self.go("mri");
            let points = self.at("tmp/control.dat");
            let points = path_of(&points).exists().then(|| words!["-f", points]);
            let aseg =
                (self.o.use_aseg && self.o.inorm2_aseg).then_some(["-aseg", "aseg.presurf.mgz"]);
            let from = if self.o.use_aseg || self.there("norm.mgz") || self.o.dry {
                "norm.mgz"
            } else {
                "brainmask.mgz"
            };
            let line = words![
                "mri_normalize",
                points,
                self.seed(),
                self.times(&self.o.norm2),
                self.protocol(),
                self.o.least.then_some("-noconform"),
                aseg.map(|a| words![a]),
                "-mask",
                "brainmask.mgz",
                self.x("mri_normalize"),
                from,
                "brain.mgz"
            ];
            self.step(&line)?;
            self.touch("inorm2", &line);
        }
        if self.o.steps.has(Step::MaskBfs) {
            self.mask_brain()?;
        }
        if self.o.steps.has(Step::Segmentation) {
            self.separate(segmentation)?;
        }
        if self.o.steps.has(Step::Fill) {
            self.fill(segmentation)?;
        }
        Ok(())
    }

    fn mask_brain(&mut self) -> Result<(), Stop> {
        self.title(LONG, "Mask BFS");
        self.go("mri");
        self.step(&words![
            "mri_mask",
            ["-T", "5"],
            self.x("mri_mask"),
            "brain.mgz",
            "brainmask.mgz",
            "brain.finalsurfs.mgz"
        ])?;
        if self.there("brain.finalsurfs.manedit.mgz") {
            let line = words![
                "mri_mask",
                ["-transfer", "255"],
                "-keep_mask_deletion_edits",
                "brain.finalsurfs.mgz",
                "brain.finalsurfs.manedit.mgz",
                "brain.finalsurfs.mgz"
            ];
            return self.step(&line);
        }
        if self.o.given.fix_acj {
            let line = words![
                "mri_edit_wm_with_aseg",
                ["-sa-fix-acj", "aseg.presurf.mgz", "255", "255"],
                "brain.finalsurfs.mgz",
                "brain.finalsurfs.mgz"
            ];
            self.step(&line)?;
        }
        let line = words!["cp", "brain.finalsurfs.mgz", "brain.finalsurfs.manedit.mgz"];
        self.say(To::BOTH, line.join(&b' '));
        self.work(&line)
    }

    fn separate(&mut self, segmentation: &str) -> Result<(), Stop> {
        self.title(LONG, "WM Segmentation");
        self.enter("mri");
        let clean = self.o.clean.contains(&crate::options::Clean::WhiteMatter);
        let there = self.there("wm.mgz") && !clean;
        if self.o.wm_from_aseg {
            self.step(&words![
                "mri_binarize",
                ["--i", "aseg.presurf.mgz"],
                ["--match", "2", "41"],
                ["--o", "wm.mask-from-aseg.presurf.mgz"]
            ])?;
            self.step(&words![
                "mri_mask",
                "brain.mgz",
                "wm.mask-from-aseg.presurf.mgz",
                "wm.seg.mgz"
            ])?;
            self.step(&words![
                "mri_convert",
                "wm.seg.mgz",
                ["-odt", "uchar"],
                ["--no_scale", "1"],
                "wm.seg.mgz"
            ])?;
        } else {
            let mut from = "brain.mgz";
            if !self.o.given.no_denoise {
                from = "antsdn.brain.mgz";
                if self.o.dry || self.needed(from, &["brain.mgz".into()]) {
                    self.step(&words![
                        "AntsDenoiseImageFs",
                        ["-i", "brain.mgz"],
                        "-o",
                        from,
                        self.x("AntsDenoiseImageFs")
                    ])?;
                }
            }
            let o = &self.o;
            let option =
                |flag: &str, value: &Option<Vec<u8>>| value.as_ref().map(|v| words![flag, v]);
            let line = words![
                "mri_segment",
                ["-wsizemm", "13"],
                (!o.thicken).then_some(vec![b"-thicken".to_vec(), b"0".to_vec()]),
                self.protocol(),
                option("-wlo", &o.wlo),
                option("-ghi", &o.ghi)
            ];
            let line = words![line, self.x("mri_segment"), from, "wm.seg.mgz"];
            self.step(&line)?;
        }
        let mut last = "wm.seg.mgz";
        if self.o.use_aseg {
            last = "wm.asegedit.mgz";
            let acj = self
                .o
                .given
                .fix_acj
                .then_some(["-fix-acj", "aseg.presurf.mgz", "255", "255"])
                .map(|a| words![a]);
            let hypos = self
                .o
                .given
                .synthseg_surf
                .then(|| words!["-wmsa", "aseg.presurf.mgz"]);
            let line = words![
                "mri_edit_wm_with_aseg",
                (!clean).then_some("-keep-in"),
                acj,
                hypos,
                self.x("mri_edit_wm_with_aseg"),
                "wm.seg.mgz",
                "brain.mgz",
                segmentation,
                last
            ];
            self.step(&line)?;
        }
        let line = words![
            "mri_pretess",
            there.then_some("-keep"),
            self.x("mri_pretess"),
            last,
            "wm",
            "norm.mgz",
            "wm.mgz"
        ];
        self.step(&line)?;
        self.touch("wmsegment", &line);
        if self.o.given.fix_acj {
            self.say(To::BOTH, "Fixing ACJ in wm.mgz");
            self.step(&words![
                "mri_edit_wm_with_aseg",
                ["-sa-fix-acj", "aseg.presurf.mgz", "255", "255"],
                "wm.mgz",
                "wm.mgz"
            ])?;
        }
        Ok(())
    }

    /// The seed points of `mri_fill`, of this call or an earlier one.
    fn seeds(&self) -> crate::words::Line {
        let mut line = Vec::new();
        for (name, flag) in [
            ("pons", "-Pv"),
            ("cc", "-Cv"),
            ("lh", "-lhv"),
            ("rh", "-rhv"),
        ] {
            let file = self.at(&format!("scripts/seed-{name}.crs.man.dat"));
            let Ok(text) = std::fs::read(path_of(&file)) else {
                continue;
            };
            let rows = text.split(|&c| c == b'\n').filter(|l| !l.starts_with(b"#"));
            line.extend(words![
                flag,
                rows.flat_map(crate::words::split).collect::<Vec<_>>()
            ]);
        }
        line
    }

    fn fill(&mut self, segmentation: &str) -> Result<(), Stop> {
        self.title(LONG, "Fill");
        self.go("mri");
        let lta = "transforms/talairach.lta";
        let xform = self.there(lta).then(|| words!["-xform", lta]);
        let both = self.there("filled.mgz") && self.there("filled.auto.mgz");
        let table = text![self.home, b"/SubCorticalMassLUT.txt"];
        let edited = self.o.filled_edit.then(|| {
            words![
                "-ctab",
                table,
                (both).then(|| words![
                    "-auto-man",
                    "filled.auto.mgz",
                    "filled.mgz",
                    "../tmp/filled.edits.txt"
                ])
            ]
        });
        let line = words![
            "mri_fill",
            ["-a", "../scripts/ponscc.cut.log"],
            self.seeds(),
            xform,
            self.o
                .use_aseg
                .then(|| words!["-segmentation", segmentation]),
            self.o
                .new_fixer
                .then_some(vec![b"-topofix".to_vec(), b"norm.mgz".to_vec()]),
            edited,
            self.x("mri_fill"),
            "wm.mgz",
            "filled.mgz"
        ];
        self.step(&line)?;
        let mut last = line;
        if self.o.filled_edit && !both && !self.o.dry {
            last = words!["cp", "filled.mgz", "filled.auto.mgz"];
            self.put(To::ALL, &text![b" ", last.join(&b' '), b"\n"]);
            self.work(&last)?;
        }
        self.touch("fill", &last);
        Ok(())
    }
}

/// The field of view that `mri_info` tells.
fn field_of_view(header: &[u8]) -> Option<f64> {
    let text = String::from_utf8_lossy(header);
    text.lines().find_map(|l| {
        l.trim_start()
            .strip_prefix("fov: ")
            .and_then(|v| v.trim().parse().ok())
    })
}

/// `extract_talairach_avi_QA.awk` (`specs/freesurfer-classic-small.md` §5): the last fit that `talairach_avi` logged, 0 without one.
fn quality(log: &[u8]) -> (f64, String) {
    let number = |word: &[u8]| larmorx_core::cscan::strtod(word).0;
    let mut p = [0.0; 64];
    let (mut rows, mut at) = (0, 0);
    let mut put = |at: &mut usize, value: f64| {
        if let Some(place) = p.get_mut(*at) {
            *place = value;
        }
    };
    for line in log.split(|&c| c == b'\n') {
        let words = crate::words::split(line);
        if rows > 0 && words.len() == 6 {
            for word in &words {
                put(&mut at, number(word));
                at += 1;
            }
            rows = (rows + 1) % 3;
        }
        if line.windows(5).any(|w| w == b"eta,q") {
            put(&mut at, words.get(1).map_or(0.0, |w| number(w)));
        }
        if line
            .windows(34)
            .any(|w| w == b"second partial in parameter space:")
            || line
                .windows(33)
                .any(|w| w == b"second partial in parameter space")
        {
            rows += 1;
            at = 0;
        }
    }
    let shown: String = p[..12].iter().map(|v| format!("{v:5.0}")).collect();
    (
        p[12],
        format!("{shown}{:10.5}\nTalAviQA: {:10.5}\n", p[12], p[12]),
    )
}

/// The files that a name with one `*` stands for.
fn matching(name: &[u8]) -> Vec<Vec<u8>> {
    let Some(at) = name.iter().position(|&c| c == b'*') else {
        return Vec::new();
    };
    let folder = name[..at]
        .iter()
        .rposition(|&c| c == b'/')
        .map_or(0, |k| k + 1);
    let (first, end) = (&name[folder..at], &name[at + 1..]);
    let all = std::fs::read_dir(path_of(&name[..folder]))
        .into_iter()
        .flatten()
        .flatten();
    let names = all.map(|f| larmorx_fs_core::env::os_bytes(&f.file_name()));
    let mut found: Vec<Vec<u8>> = names
        .filter(|n| n.len() >= first.len() + end.len() && n.starts_with(first) && n.ends_with(end))
        .map(|n| text![name[..folder], n])
        .collect();
    found.sort();
    found
}
