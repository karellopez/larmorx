// SPDX-License-Identifier: Apache-2.0
//! The first steps and the steps on the volumes (`specs/recon-all.md` §7, §8).

use larmorx_core::defects::{FS_1819, FS_1821, FS_1827, FS_1828, FS_1831, FS_2467};
use larmorx_fs_core::Stop;
use larmorx_fs_core::files::path_of;

use crate::options::Clean;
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

/// What a person changed in the segmentation.
const EDITS: &str = "aseg.manedit.mgz";

const TAL: &str = "transforms/talairach.xfm";

impl Stage<'_> {
    pub fn volumes(&mut self) -> Result<(), Stop> {
        if !self.restarts() {
            self.until_labels()?;
        }
        self.restart_place()?;
        self.labels()?;
        self.white_matter()
    }

    /// From the images to the atlas' labels.
    fn until_labels(&mut self) -> Result<(), Stop> {
        if self.o.show_edits {
            self.show_edits()?;
        }
        self.begin_point()?;
        self.inputs()?;
        self.begin_base()?;
        if self.o.steps.has(Step::MotionCor) && (self.o.base.is_some() || self.long()) {
            // (both have their images from their own scripts)
            self.title(LONG, "MotionCor");
        } else if self.o.steps.has(Step::MotionCor) {
            self.motion()?;
        }
        self.conformed()?;

        if let Some(own) = self.o.emreg_mask.clone() {
            let (orig, made) = (
                self.at("mri/orig.mgz"),
                self.at("mri/extern.emreg.mask.mgz"),
            );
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
            self.touch("deface", &Vec::new());
        }
        self.talairach_steps()?;
        self.intensities()?;
        self.skull()?;
        self.atlas()?;
        self.atlas_labels()
    }

    // ------------------------------------------------------------------ what a person edited

    pub fn clean(&mut self) -> Result<(), Stop> {
        let asked = self.o.clean.clone();
        let order = [&crate::options::ALL[..], &[Clean::T2, Clean::Flair]].concat();
        for kind in order.into_iter().filter(|k| asked.contains(k)) {
            for name in cleaned(kind) {
                let (from, to) = (self.at(name), self.at("trash"));
                let second = matches!(kind, Clean::T2 | Clean::Flair);
                if second && !path_of(&from).exists() {
                    continue;
                }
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

    /// `-show-edits`: what a person gave or changed.
    fn show_edits(&mut self) -> Result<(), Stop> {
        let mut count = 0;
        self.say(To::BOTH, "-".repeat(47));
        self.say(
            To::BOTH,
            text![b"Subject ", self.subject, b" has the following edits..."],
        );
        let points = self.at("tmp/control.dat");
        if let Ok(text) = std::fs::read(path_of(&points)) {
            let number = text
                .split(|&c| c == b'\n')
                .find_map(|l| l.strip_prefix(b"numpoints"))
                .map(crate::words::split)
                .unwrap_or_default()
                .join(&b' ');
            self.say(
                To::BOTH,
                text![number, b" control points declared in file ", points],
            );
            count += 1;
        }
        for (file, name) in [
            ("pons", "Pons"),
            ("cc", "CC"),
            ("lh", "LH"),
            ("rh", "RH"),
            ("ws", "watershed"),
        ] {
            let file = self.at(&format!("scripts/seed-{file}.crs.man.dat"));
            if path_of(&file).exists() {
                self.say(
                    To::BOTH,
                    text![
                        b"Manually specified seed CRS for ",
                        name,
                        b" in file ",
                        file
                    ],
                );
                count += 1;
            }
        }
        let own = self.o.expert.clone();
        for name in [
            own.unwrap_or_else(|| self.at("scripts/expert-options")),
            text![self.subjects, b"/global-expert-options.txt"],
        ] {
            if path_of(&name).exists() {
                self.say(To::BOTH, text![b"Expert options declared in file ", name]);
                count += 1;
            }
        }
        let transform =
            |s: &Stage, n: &str| std::fs::read(path_of(&s.at(&format!("mri/transforms/{n}")))).ok();
        if let (Some(own), Some(auto)) = (
            transform(self, "talairach.xfm"),
            transform(self, "talairach.auto.xfm"),
        ) && own != auto
        {
            self.say(
                To::BOTH,
                "The talairach.xfm file appears to have been edited",
            );
            count += 1;
        }
        if path_of(&self.at("tmp/cw256")).exists() {
            self.say(To::BOTH, "The -cw256 option is in use");
            count += 1;
        }
        if !self.o.dry {
            let line = words!["mri_compile_edits", &self.subject, self.at("mri/edits.mgz")];
            let (said, _) = self.listen(&line)?;
            let _ = std::fs::write(path_of(&self.at("tmp/compile_edits")), &said);
            let text = String::from_utf8_lossy(&said).into_owned();
            count += text
                .lines()
                .filter_map(|l| {
                    l.split_whitespace()
                        .next()
                        .filter(|_| l.contains("edits were found"))
                        .and_then(|w| w.parse::<i64>().ok())
                })
                .sum::<i64>();
        }
        self.say(
            To::BOTH,
            text![
                count.to_string(),
                b" edits were found for subject ",
                self.subject
            ],
        );
        Ok(())
    }

    /// Everything goes but the images as they were converted.
    pub fn super_clean(&mut self) -> Result<(), Stop> {
        let folders = [
            "label",
            "scripts",
            "stats",
            "surf",
            "tmp",
            "touch",
            "trash",
            "mri/transforms",
        ]
        .map(|n| self.at(n));
        self.p.put_out(&text![
            b"super-cleaning...\nrm -Rfv ",
            folders.join(&b' '),
            b"\n"
        ]);
        for folder in folders.iter().filter(|_| !self.o.dry) {
            let _ = std::fs::remove_dir_all(path_of(folder));
        }
        let found = std::fs::read_dir(path_of(&self.at("mri")))
            .into_iter()
            .flatten()
            .flatten();
        let mut names: Vec<Vec<u8>> = found
            .map(|f| larmorx_fs_core::env::os_bytes(f.path().as_os_str()))
            .collect();
        names.sort();
        if names.is_empty() {
            let reproduce = self.mode().reproduce();
            let told = if reproduce {
                "the shell's end"
            } else {
                "nothing to remove"
            };
            self.p.note(&FS_1819, told);
            if reproduce {
                self.p.put_err(b"set: No match.\n");
                return Err(Stop::Exit(1));
            }
            return Ok(());
        }
        self.p.put_out(&text![b"rm -v ", names.join(&b' '), b"\n"]);
        for name in names.into_iter().filter(|_| !self.o.dry) {
            if let Err(e) = std::fs::remove_file(path_of(&name)) {
                let why = if path_of(&name).is_dir() {
                    "Is a directory".to_owned()
                } else {
                    why(&e)
                };
                self.p
                    .put_err(&text![b"rm: cannot remove '", name, b"': ", why, b"\n"]);
            }
        }
        Ok(())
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
            let number = |s: &Vec<u8>| !s.is_empty() && s.iter().all(u8::is_ascii_digit);
            if k > 0 && !size.iter().chain(one.iter()).all(number) {
                let reproduce = self.mode().reproduce();
                let told = if reproduce {
                    "the shell's end"
                } else {
                    "the error exit"
                };
                self.p.note(&FS_1821, told);
                if reproduce {
                    self.put(To::ERR, b"if: Expression Syntax.\n");
                    return Err(Stop::Exit(1));
                }
                return Err(self.refuse(text![b"ERROR: cannot read the size of ", made]));
            }
            if *one != size {
                let (one, two) = (one.join(&b" x "[..]), size.join(&b" x "[..]));
                let text = text![
                    b"ERROR: inputs have mismatched dimensions!\n",
                    self.at("mri/orig/001.mgz"),
                    b" is\n",
                    one,
                    b" while\n",
                    made,
                    b" is\n",
                    two
                ];
                return Err(self.refuse(text));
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
    pub fn runs(&self) -> Vec<Vec<u8>> {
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
        let fresh = !self.needed(&raw, &runs);
        if runs.is_empty() && !self.o.dry {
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
            let frames = self.asked("--nframes", run)?;
            if frames != b"1" {
                self.last.clear();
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
        if runs.is_empty() {
            // (`-dontrun` with an image that is not converted yet)
        } else if fresh {
            self.say(To::BOTH, text![b"INFO: ", &raw, b" does not need updating"]);
        } else if let [run] = &runs[..] {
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
            let line = if self.o.flirt {
                words!["mri_motion_correct.fsl", "-o", &raw, "-wild", &runs]
            } else {
                line
            };
            self.say(To::OUT, format!("#{}", "-".repeat(47)));
            self.go("");
            self.step(&line)?;
            if !self.o.dry {
                self.touch("motion_correct", &line);
            }
        }
        self.told_header(&raw)?;
        let orig = self.at("mri/orig.mgz");
        if !self.needed(&orig, std::slice::from_ref(&raw)) {
            self.say(
                To::BOTH,
                text![b"INFO: ", &orig, b" does not need updating"],
            );
            self.told_header(&orig)?;
            return Ok(());
        }
        self.go("");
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
        Ok(())
    }

    /// The transform from the average to the conformed image, in every call that finds them.
    fn conformed(&mut self) -> Result<(), Stop> {
        let (raw, orig) = (self.at("mri/rawavg.mgz"), self.at("mri/orig.mgz"));
        let lta = self.at("mri/rawavg2orig.lta");
        if !self.there(&raw) || !self.needed(&lta, &[raw.clone(), orig.clone()]) {
            return Ok(());
        }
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
        self.work(&line)
    }

    /// `mri_info`'s answer to one question about a volume.
    fn asked(&mut self, question: &str, name: &[u8]) -> Result<Vec<u8>, Stop> {
        let line = words!["mri_info", question, name.to_vec()];
        let (said, _) = self.answered(&line)?;
        let out = said
            .into_iter()
            .filter(|(from, _)| *from == crate::programs::Stream::Out);
        let said = out.flat_map(|(_, text)| text).collect::<Vec<u8>>();
        // (a volume that cannot be read answers nothing)
        if !said.is_empty() {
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

    /// The end at a program that has no clean room yet.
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
            if tries == 0 && self.o.young {
                // (the other atlas was the call's already)
                tries = 1;
            }
            let again = make && !self.long() && tries < 2 && !(tries == 1 && self.o.mritotal);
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
        let mut last = Vec::new();
        if self.long() {
            self.talairach_of_base()?;
        }
        if !self.long() && !self.o.tal_nu && !self.o.samseg_reg {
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
        if self.long() {
        } else if self.o.samseg_reg {
            self.step(&words![
                "run_samseg",
                ["-i", "orig.mgz"],
                ["-o", "samseg"],
                "--reg-only"
            ])?;
            last = words![
                "lta_convert",
                ["--inlta", "samseg/samseg.talairach.lta"],
                "--outmni",
                auto
            ];
            self.step(&last)?;
        } else if total {
            last = words!["talairach", "--i", from, "--xfm", auto, self.x("talairach")];
            self.step(&last)?;
        } else {
            let young = self.o.young || tries == 1;
            // (an atlas of the call's own is tried again, as the script does)
            let atlas = self
                .o
                .tal_atlas
                .clone()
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
            last = words![
                "talairach_avi",
                "--i",
                from,
                "--xfm",
                auto,
                atlas.unwrap_or_default(),
                self.x("talairach_avi")
            ];
            self.work(&last)?;
        }
        let clean = tries > 0 || self.o.clean.contains(&Clean::Talairach);
        if self.there(TAL) && !clean {
            self.put(To::ALL, texts::TALAIRACH_KEPT.as_bytes());
        } else {
            if self.there(TAL) {
                let to = format!("transforms/bak/talairach.xfm.{}", minute(self.p));
                self.aside(&words!["cp", TAL, to]);
            }
            last = words!["cp", auto, TAL];
            self.step(&last)?;
        }
        self.touch("talairach", &last);
        let lta = "transforms/talairach.xfm.lta";
        if self.outdated(lta, &[TAL.into()]) {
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
                self.last = line.join(&b' ');
                self.say(To::ALL, line.join(&b' '));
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
        self.ready(&log)?;
        if good && !total && path_of(&log).exists() {
            let awk = text![self.home, b"/bin/extract_talairach_avi_QA.awk"];
            self.show(&words!["awk", "-f", awk, &log]);
            let last = self.last.clone();
            self.show(&words!["tal_QC_AZS", &log]);
            self.last = last;
            if self.o.dry {
                return Ok(true);
            }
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
                    format!("z-score of {score} is <= threshold of -9\n"),
                );
                good = false;
            }
        }
        if good {
            return Ok(true);
        }
        self.put(To::BOTH, texts::TALAIRACH_FAILED.as_bytes());
        if !again {
            self.say(To::BOTH, "\nERROR: Talairach failed!\n");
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
                if self.o.to_bytes && !bytes {
                    self.say(
                        To::BOTH,
                        "WARNING: transforms/talairach.xfm does not exist!",
                    );
                    self.say(To::BOTH, "It will not be used by mri_nu_correct.mni.");
                }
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
            }
            let name = self.at("touch/nu.touch");
            self.later(move |s| {
                let now = text![s.now(), b"\n"];
                let _ = std::fs::write(path_of(&name), now);
            });
        }
        if self.o.given.skip_nu {
            self.enter("mri");
            let here = crate::system::real(&self.folder);
            self.say(To::OUT, text![here, b" ", here, b" "]);
            self.aside(&words!["ln", "-sf", "orig.mgz", "nu.mgz"]);
            self.say(To::OUT, text![here, b" "]);
        }
        if self.o.steps.has(Step::Normalization) && self.long() && self.o.base_control {
            self.title(LONG, "Intensity Normalization");
            self.go("mri");
            self.normalize_by_base()?;
        } else if self.o.steps.has(Step::Normalization) {
            self.title(LONG, "Intensity Normalization");
            self.go("mri");
            if self.long() {
                self.bias_of_point()?;
            }
            let kept = self
                .o
                .base
                .as_ref()
                .map(|_| words![["-W", "ctrl_vol.mgz", "bias_vol.mgz"]]);
            let points = self.control_points().map(|n| words!["-f", n]);
            let mut own = self.x("mri_normalize");
            if self.long() {
                let theirs = self.x("mri_nu_correct.mni");
                if own != theirs {
                    let reproduce = self.mode().reproduce();
                    let told = if reproduce {
                        "the options of mri_nu_correct.mni"
                    } else {
                        "its own options"
                    };
                    self.p.note(&FS_1828, told);
                    if reproduce {
                        own = theirs;
                    }
                }
            }
            let line = words![
                "mri_normalize",
                "-g",
                &self.o.gradient,
                self.seed(),
                points,
                self.times(&self.o.norm1),
                self.protocol(),
                self.o.least.then_some("-noconform"),
                kept,
                own,
                "nu.mgz",
                "T1.mgz"
            ];
            self.step(&line)?;
            self.touch("inorm1", &line);
        }
        Ok(())
    }

    /// `-n` and `-b` of `mri_normalize`.
    pub fn times(&self, values: &[Option<Vec<u8>>; 2]) -> crate::words::Line {
        let mut line = Vec::new();
        for (flag, value) in [
            ("-n", &self.o.norm3d),
            ("-b", &values[1]),
            ("-n", &values[0]),
        ] {
            if let Some(value) = value {
                line.extend(words![flag, value]);
            }
        }
        line
    }

    /// `-mprage` or `-washu_mprage`.
    pub fn protocol(&self) -> Option<&'static str> {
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
        let theirs = match (&self.o.base, self.long()) {
            (Some(_), _) => Some(b"brainmask_template.mgz".to_vec()),
            (None, true) => Some(text![
                b"brainmask_",
                last_part(&self.base_folder()),
                b".mgz"
            ]),
            _ => None,
        };
        if let Some(mask) = theirs {
            self.mask_from(&mask)?;
            return self.masked();
        }
        if self.there("orig/rawmask.mgz") {
            return self.own_mask();
        }
        let (atlas, lta) = (self.gca_skull(), "transforms/talairach_with_skull.lta");
        let made = !self.there(lta) || self.o.clean.contains(&Clean::Lta);
        let mut em = None;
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
            em = Some(line);
        }
        let mut height = w.threshold.clone();
        if height.is_none() {
            let name = self.at("mri/optimal_preflood_height");
            let text = std::fs::read(path_of(&name)).unwrap_or_default();
            height = crate::words::split(&text).into_iter().next();
            if let Some(h) = &height {
                self.say(To::BOTH, text![b"Using optimal preflood height of ", h]);
            }
        }
        if self.o.multistrip && height.is_none() {
            if let Some(line) = em {
                self.step(&line)?;
                self.touch("skull.lta", &line);
            }
            return self.multistrip(&atlas, lta);
        }
        let clean = self.o.clean.contains(&Clean::BrainMask);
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
        let mut how = self.watershed_flags();
        how.extend(words![height.map(|h| words!["-h", h])]);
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
        if let Some(em) = em {
            // (FreeSurfer's script has the next command's line by then, for the record of an error)
            self.step_named(&em, &words!["mri_watershed"])?;
            self.touch("skull.lta", &em);
        }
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
        self.show(&line);
        self.put(To::BOTH, texts::GCUT.as_bytes());
        self.work(&line)?;
        if self.o.dry {
            return Ok(());
        }
        self.step(&words![
            "mri_binarize",
            ["--i", "brainmask.gcuts.mgz"],
            ["--o", "brainmask.gcuts.mgz"],
            ["--binval", "999"],
            ["--min", "1"]
        ])
    }

    /// The mask of `-xmask` in the place of a mask of the skull's.
    fn own_mask(&mut self) -> Result<(), Stop> {
        let clean = self.o.clean.contains(&Clean::BrainMask);
        if self.there("brainmask.mgz") && !clean {
            self.put(To::ALL, texts::OWN_MASK_KEPT.as_bytes());
            return Ok(());
        }
        self.say(To::BOTH, "Masking T1 with external brain mask");
        let place = words![
            "mri_vol2vol",
            ["--mov", "orig/rawmask.mgz"],
            ["--targ", "orig.mgz"],
            "--regheader",
            ["--o", "mask.mgz"],
            "--nearest"
        ];
        for line in [
            place,
            words!["mri_mask", "T1.mgz", "mask.mgz", "brainmask.mgz"],
        ] {
            self.show(&line);
            if self.o.dry {
                continue;
            }
            if self.listen(&line)?.1 != 0 {
                return Err(self.failed());
            }
        }
        Ok(())
    }

    /// The mask that a person may edit.
    fn masked(&mut self) -> Result<(), Stop> {
        let clean = self.o.clean.contains(&Clean::BrainMask);
        if self.there("brainmask.mgz") && !clean {
            self.put(To::ALL, texts::OWN_MASK_KEPT.as_bytes());
            return Ok(());
        }
        self.step(&words!["cp", "brainmask.auto.mgz", "brainmask.mgz"])
    }

    /// The flags of `mri_watershed` but the height.
    fn watershed_flags(&self) -> crate::words::Line {
        let w = &self.o.watershed;
        let mut how = words![w.mode];
        for (on, flag) in [
            (w.less, "-less"),
            (w.more, "-more"),
            (w.atlas, "-atlas"),
            (w.copy, "-copy"),
        ] {
            how.extend(words![on.then_some(flag)]);
        }
        if let Ok(text) = std::fs::read(path_of(&self.at("scripts/seed-ws.crs.man.dat"))) {
            let rows = text.split(|&c| c == b'\n').filter(|l| !l.starts_with(b"#"));
            how.extend(words![
                "-s",
                rows.flat_map(crate::words::split).collect::<Vec<_>>()
            ]);
        }
        how
    }

    /// `-multistrip`: twelve masks side by side, of three volumes and four heights each; the likeliest is kept.
    fn multistrip(&mut self, atlas: &[u8], lta: &str) -> Result<(), Stop> {
        self.settle()?;
        let given = self
            .p
            .env
            .get("WATERSHED_PREFLOOD_HEIGHTS")
            .map(crate::words::split);
        let heights = given.unwrap_or_else(|| words![["5", "10", "20", "30"]]);
        let volumes = ["orig", "orig_nu", "T1"];
        let mask = |v: &str, h: &[u8]| text![b"brainmask_", v, b"_PFH", h, b".auto.mgz"];
        let clean = self.o.clean.contains(&Clean::BrainMask);
        let keep = self.there("brainmask.auto.mgz") && self.there("brainmask.mgz") && !clean;
        let how = self.watershed_flags();
        let with = (!self.o.watershed.no_gca).then(|| words!["-brain_atlas", atlas.to_vec(), lta]);
        let mut together = crate::stage::Together::default();
        for v in volumes {
            for h in &heights {
                let made = mask(v, h);
                let keep =
                    keep.then(|| words!["-keep", "brainmask.auto.mgz", "brainmask.mgz", &made]);
                let line = words![
                    "mri_watershed",
                    keep,
                    with.clone(),
                    how.clone(),
                    "-h",
                    h,
                    self.x("mri_watershed"),
                    format!("{v}.mgz"),
                    &made
                ];
                self.next_always(&mut together);
                self.beside_always(&mut together, &line);
            }
        }
        if self.o.dry {
            let last = crate::words::split(&self.last.clone());
            for name in ["log_likelihood", "skull_strip"] {
                self.touch(name, &last);
            }
            return self.masked();
        }
        self.all_told(together, To::OUT)?;
        let mut together = crate::stage::Together::default();
        for h in &heights {
            let made = mask("orig", h);
            self.next_always(&mut together);
            self.beside_always(&mut together, &words!["mri_mask", "T1.mgz", &made, &made]);
        }
        self.all_told(together, To::OUT)?;
        let last = crate::words::split(&self.last);
        self.touch("skull_strip", &last);
        let gca = self.gca();
        #[allow(clippy::type_complexity)]
        let mut best: Option<(f64, Vec<u8>, &str, Vec<u8>, Vec<u8>)> = None;
        for v in volumes {
            for h in &heights {
                let made = mask(v, h);
                if !self.o.dry && !self.there(&made) {
                    continue;
                }
                let own = self.x("mri_log_likelihood");
                let line = words![
                    "mri_log_likelihood",
                    ["-orig", "T1.mgz"],
                    &made,
                    own,
                    &gca,
                    lta
                ];
                self.show(&line);
                if self.o.dry {
                    continue;
                }
                if !self.programs.has("mri_log_likelihood") {
                    return Err(self.lacking("mri_log_likelihood"));
                }
                let (said, status) = self.listen(&line)?;
                let last = said
                    .split(|&c| c == b'\n')
                    .rfind(|l| !l.is_empty())
                    .map(<[u8]>::to_vec)
                    .unwrap_or_default();
                let value = larmorx_core::cscan::strtod(&last).0;
                self.say(To::BOTH, text![&made, b" log_likelihood= ", &last]);
                if status != 0 {
                    let reproduce = self.mode().reproduce();
                    let told = if reproduce {
                        "its last line taken for the likelihood"
                    } else {
                        "the error exit"
                    };
                    self.p.note(&FS_1831, told);
                    if !reproduce {
                        return Err(self.failed());
                    }
                }
                let number =
                    last == b"nan" || !last.is_empty() && !last.iter().any(u8::is_ascii_alphabetic);
                if self.mode().reproduce() && !number {
                    self.put(To::ERR, b"if: Expression Syntax.\n");
                    return Err(Stop::Exit(1));
                }
                if self.mode().reproduce() && last.contains(&b'.') {
                    // (the shell compares whole numbers alone)
                    self.put(To::ERR, b"if: Badly formed number.\n");
                    return Err(Stop::Exit(1));
                }
                let better = best.as_ref().is_none_or(|b| value > b.0);
                if better && value > -9_999_999_999.0 {
                    best = Some((value, made, v, h.clone(), last));
                }
            }
        }
        let Some((_, made, v, h, value)) = best else {
            return Err(self.refuse("ERROR: failure in calculating best preflood height param."));
        };
        {
            let _ = std::fs::write(
                path_of(&self.at("mri/optimal_preflood_height")),
                text![h, b"\n"],
            );
            let _ = std::fs::write(
                path_of(&self.at("mri/optimal_skullstrip_invol")),
                text![v, b"\n"],
            );
            self.step(&words!["cp", made, "brainmask.auto.mgz"])?;
            self.say(
                To::BOTH,
                text![
                    b"Optimal input vol: ",
                    v,
                    b", pre-flood height= ",
                    h,
                    b", results in log_likelihood= ",
                    value
                ],
            );
            let last = crate::words::split(&self.last);
            self.touch("log_likelihood", &last);
        }
        self.cut()?;
        self.masked()
    }

    // ------------------------------------------------------------------ the atlas

    fn atlas(&mut self) -> Result<(), Stop> {
        let atlas = self.gca();
        // (`-gcatrain-iter`: a name of the results' own, before their endings)
        let more = match &self.o.trained {
            Some((_, name)) => format!(".{}", String::from_utf8_lossy(name)),
            None => String::new(),
        };
        let lta = &format!("transforms/talairach{more}.lta");
        let (norm, warp) = (
            &format!("norm{more}.mgz"),
            &format!("transforms/talairach{more}.m3z"),
        );
        let mask = if self.o.emreg_mask.is_some() {
            "extern.emreg.mask.mgz"
        } else {
            "brainmask.mgz"
        };
        let side = self.side_option();
        if self.o.steps.has(Step::GcaReg) {
            self.title(EM, "EM Registration");
            self.go("mri");
        }
        if self.o.steps.has(Step::GcaReg) && !self.o.emreg_aseg && !self.long() {
            let (inner, outer) = (
                crate::system::real(&self.at("mri/transforms")),
                crate::system::real(&self.folder),
            );
            if !self.o.dry {
                self.say(To::OUT, text![inner, b" ", outer, b" "]);
                self.enter("mri/transforms");
                self.aside(&words!["ln", "-sf", "talairach.xfm.lta", "talairach.lta"]);
                self.enter("mri");
                self.say(To::OUT, text![outer, b" "]);
            }
            self.touch("em_register", &Vec::new());
        }
        if self.o.steps.has(Step::GcaReg) && self.o.emreg_aseg && !self.long() {
            let base = self.o.base.is_some();
            let one = side
                .clone()
                .into_iter()
                .flat_map(|h| words![h, ["-spacing", "4", "-s", "7"]]);
            let one: crate::words::Line = one.collect();
            let from = if base { "norm_template.mgz" } else { "nu.mgz" };
            let line = words![
                "mri_em_register",
                self.cerebellum(),
                one,
                (!base).then_some(["-uns", "3"]).map(|w| words![w]),
                "-mask",
                if base { "brainmask.mgz" } else { mask },
                self.x("mri_em_register"),
                from,
                &atlas,
                &lta[..]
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
            let own = if self.long() {
                words![
                    "-long",
                    text![b"aseg_", last_part(&self.base_folder()), b".mgz"]
                ]
            } else {
                words!["-c", format!("ctrl_pts{more}.mgz")]
            };
            let from = if self.o.base.is_some() {
                "norm_template.mgz"
            } else {
                "nu.mgz"
            };
            let line = words![
                "mri_ca_normalize",
                points,
                self.cerebellum(),
                side.clone(),
                own,
                "-mask",
                "brainmask.mgz",
                self.x("mri_ca_normalize"),
                from,
                &atlas,
                &lta[..],
                &norm[..]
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
            let points = self.at("tmp/twm.dat");
            let twm = (o.twm.is_some() || (!self.mode().reproduce() && path_of(&points).exists()))
                .then(|| words!["-twm", points]);
            let (begun, twm) = if self.long() {
                (words![twm, self.of_base()], None)
            } else {
                (words!["-T", &lta[..]], twm)
            };
            let line = words![
                "mri_ca_register",
                self.cerebellum(),
                side,
                option("-n", &o.iterations),
                option("-tol", &o.tol),
                o.uncompressed.then_some("-uncompress"),
                ventricles,
                o.renorm.then_some("-secondpassrenorm"),
                begun,
                twm,
                o.align_after.then_some("-align-after"),
                "-mask",
                "brainmask.mgz"
            ];
            let line = words![
                line,
                self.x("mri_ca_register"),
                &norm[..],
                &atlas,
                &warp[..]
            ];
            self.step(&line)?;
            self.touch("ca_register", &line);
        }
        if self.o.steps.has(Step::RmNeck) {
            self.title(CA, "Remove Neck");
            self.enter("mri");
            let mut transform = "transforms/talairach.m3z";
            let lta = "transforms/talairach.lta";
            if !self.there(transform) {
                transform = lta;
                self.say(
                    To::ALL,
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
                ["-t", "transforms/talairach.lta"],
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

    fn atlas_labels(&mut self) -> Result<(), Stop> {
        let atlas = self.gca();
        if self.o.steps.has(Step::CaLabel) {
            self.title(CA, "SubCort Seg");
            self.enter("mri");
            self.edits()?;
            if self.long() {
                self.go("mri");
            }
            let fused = if self.long() {
                self.fused()?
            } else {
                Vec::new()
            };
            let line = words![
                "mri_ca_label",
                ["-relabel_unlikely", "9", ".3"],
                ["-prior", "0.5"],
                self.o.align.then_some("-align"),
                self.cerebellum(),
                self.side_option(),
                (!self.o.hypos).then_some("-nowmsa"),
                fused,
                self.x("mri_ca_label"),
                "norm.mgz",
                "transforms/talairach.m3z",
                atlas,
                "aseg.auto_noCCseg.mgz"
            ];
            self.show(&line);
            if !self.o.dry && !self.programs.has("mri_ca_label") {
                return Err(self.lacking("mri_ca_label"));
            }
            if !self.o.dry && self.run(&line)?.status != 0 {
                let reproduce = self.mode().reproduce();
                let told = if reproduce {
                    "the run goes on"
                } else {
                    "the error exit"
                };
                self.p.note(&FS_1827, told);
                if !reproduce {
                    return Err(self.failed());
                }
            }
        }
        Ok(())
    }

    /// The corpus callosum, and what a person changed.
    fn labels(&mut self) -> Result<(), Stop> {
        if self.o.steps.has(Step::CcSeg) {
            self.title(CA, "CC Seg");
            let side = self.side_option();
            self.step(&words!["seg2cc", "--s", &self.subject, side])?;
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
            if edited {
                self.compared(&words![
                    "mri_seg_diff",
                    ["--seg", "aseg.auto.mgz"],
                    ["--diff-in", EDITS],
                    ["--merged", "aseg.presurf.mgz"]
                ])?;
            } else if self.needed("aseg.presurf.mgz", &from) {
                self.step(&words!["cp", "aseg.auto.mgz", "aseg.presurf.mgz"])?;
            }
            let last = crate::words::split(&self.last);
            self.touch("asegmerge", &last);
        }
        Ok(())
    }

    /// What a person changed in the segmentation is kept before it is made again.
    fn edits(&mut self) -> Result<(), Stop> {
        if self.o.clean.contains(&Clean::Aseg) {
            self.step(&words!["rm", "-f", "aseg.presurf.mgz", "aseg.manedit.mgz"])?;
        }
        if !self.there("aseg.auto.mgz") || !self.there("aseg.presurf.mgz") {
            return Ok(());
        }
        // (edits that are kept already: today's are put on top of them)
        let more = self.there(EDITS);
        let made = if more { "aseg.manedit.tmp.mgz" } else { EDITS };
        self.compared(&words![
            "mri_seg_diff",
            ["--seg1", "aseg.auto.mgz"],
            ["--seg2", "aseg.presurf.mgz"],
            "--diff",
            made
        ])?;
        if more && self.there(made) {
            self.compared(&words![
                "mri_seg_diff",
                "--seg",
                EDITS,
                "--diff-in",
                made,
                "--merged",
                EDITS
            ])?;
            self.aside(&words!["rm", made]);
        }
        Ok(())
    }

    /// A step of `mri_seg_diff`: its words after it, and with `-dontrun` what that means for the rest.
    fn compared(&mut self, line: &crate::words::Line) -> Result<(), Stop> {
        self.show(line);
        if self.o.dry {
            self.say(To::BOTH, texts::NOT_COMPARED);
        } else if self.listen(line)?.1 != 0 {
            return Err(self.failed());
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
            self.enter("mri");
            let sources = words![
                ["aseg.presurf.mgz", "brainmask.mgz"],
                self.control_points(),
                self.o.normed.then_some("norm.mgz")
            ];
            if self.needed("brain.mgz", &sources) {
                self.normalize_again()?;
            }
        }
        if self.o.steps.has(Step::MaskBfs) {
            self.mask_brain()?;
        }
        if self.o.steps.has(Step::Segmentation) {
            self.separate(segmentation)?;
        }

        if self.o.steps.has(Step::Fill) && !self.long() {
            self.fill(segmentation)?;
        }
        self.filled_of_base()
    }

    /// The file of a person's control points where they count: it is there, or `-usecontrolpoints` says so. FreeSurfer's script takes the points of an
    /// earlier `-twm` for them too (FS-2467).
    fn control_points(&mut self) -> Option<Vec<u8>> {
        let there = |n: Vec<u8>| path_of(&n).exists();
        if self.o.points || there(self.at("tmp/control.dat")) {
            return Some(self.at("tmp/control.dat"));
        }
        if self.o.twm.is_some() || !there(self.at("tmp/twm.dat")) {
            return None;
        }
        let reproduce = self.mode().reproduce();
        let told = if reproduce {
            "taken for control points"
        } else {
            "the points of the registration to the atlas"
        };
        self.p.note(&FS_2467, told);
        reproduce.then(|| self.at("tmp/control.dat"))
    }

    fn normalize_again(&mut self) -> Result<(), Stop> {
        self.go("mri");
        let points = self.control_points().map(|n| words!["-f", n]);
        let aseg = (self.o.use_aseg && self.o.inorm2_aseg).then_some(["-aseg", "aseg.presurf.mgz"]);
        let from = if self.o.normed {
            "norm.mgz"
        } else {
            "brainmask.mgz"
        };
        let line = words![
            "mri_normalize",
            self.seed(),
            points,
            self.times(&self.o.norm2),
            self.protocol(),
            self.o.least.then_some("-noconform"),
            aseg.map(|a| words![a]),
            self.o.normed.then(|| words![["-mask", "brainmask.mgz"]]),
            self.x("mri_normalize"),
            from,
            "brain.mgz"
        ];
        self.step(&line)?;
        self.touch("inorm2", &line);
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
        if self.long() {
            self.edits_of_others(
                "brain.finalsurfs.mgz",
                "brain.finalsurfs.manedit.mgz",
                self.o.given.base_bfs,
            )?;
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
        let clean = self.o.clean.contains(&Clean::WhiteMatter);
        let there = self.there("wm.mgz") && !clean;
        let edited = there && self.edited_white_matter()?;
        let keep = there && self.there("wm.seg.mgz");
        if edited {
            self.step(&words!["cp", "wm.mgz", "wm.seg.mgz"])?;
        }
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
            self.noted("scripts/wmseg-from-aseg", Vec::new());
        } else {
            let mut from = "brain.mgz";
            if !self.o.given.no_denoise {
                from = "antsdn.brain.mgz";
                if self.needed(from, &["brain.mgz".into()]) {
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
                "-wsizemm",
                &o.window,
                (!o.thicken).then_some(vec![b"-thicken".to_vec(), b"0".to_vec()]),
                keep.then_some("-keep"),
                self.protocol(),
                option("-wlo", &o.wlo),
                option("-ghi", &o.ghi)
            ];
            let line = words![line, self.x("mri_segment"), from, "wm.seg.mgz"];
            if self.needed("wm.seg.mgz", &[from.into()]) {
                self.step(&line)?;
            }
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
            if self.o.normed {
                "norm.mgz"
            } else {
                "brain.mgz"
            },
            "wm.mgz"
        ];
        self.step(&line)?;
        let mut last = line;
        if self.o.given.fix_acj {
            self.say(To::ALL, "Fixing ACJ in wm.mgz");
            last = words![
                "mri_edit_wm_with_aseg",
                ["-sa-fix-acj", "aseg.presurf.mgz", "255", "255"],
                "wm.mgz",
                "wm.mgz"
            ];
            self.step(&last)?;
        }
        if self.long()
            && !edited
            && (self.o.base_edits || !there)
            && self.edits_of_others("wm.mgz", "wm.mgz", self.o.base_edits)?
        {
            last = crate::words::split(&self.last);
        }
        self.touch("wmsegment", &last);
        Ok(())
    }

    /// Whether a person changed the white matter: voxels of 255 were filled, those of 1 deleted.
    fn edited_white_matter(&mut self) -> Result<bool, Stop> {
        let mut found = Vec::new();
        for value in ["255", "1"] {
            let (volume, count) = (format!("wm{value}.mgz"), format!("wm{value}.txt"));
            let line = words![
                "mri_binarize",
                ["--i", "wm.mgz"],
                "--min",
                value,
                "--max",
                value,
                "--o",
                volume,
                "--count",
                &*count
            ];
            self.show(&line);
            if self.o.dry {
                continue;
            }
            if self.listen(&line)?.1 != 0 {
                return Err(self.failed());
            }
            let count = self.here(count.as_bytes());
            let text = std::fs::read(path_of(&count)).unwrap_or_default();

            found.push(
                crate::words::split(&text)
                    .into_iter()
                    .next()
                    .unwrap_or_default(),
            );
        }
        let line = words!["rm", "wm1.mgz", "wm255.mgz"];
        self.step(&line)?;
        found.resize(2, Vec::new());
        let some = |n: &Vec<u8>| n != b"0";
        let edited = found.iter().any(some);
        if edited {
            self.say(
                To::BOTH,
                text![
                    b"Found wm edits: ",
                    found[1],
                    b" deletes, ",
                    found[0],
                    b" fills"
                ],
            );
        }
        Ok(edited)
    }

    /// `-nocerebellum`.
    fn cerebellum(&self) -> Option<&'static str> {
        self.o.no_cerebellum.then_some("-nocerebellum")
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
        let first = !self.there("filled.auto.mgz");
        let both = self.there("filled.mgz") && !first;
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
        let only: crate::words::Line = self
            .side_option()
            .into_iter()
            .map(|h| text![h, b"only"])
            .collect();
        let line = words![
            "mri_fill",
            ["-a", "../scripts/ponscc.cut.log"],
            self.seeds(),
            xform,
            only,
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
        if self.o.filled_edit && first && !self.o.dry {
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
