// SPDX-License-Identifier: Apache-2.0
//! What a base and a longitudinal subject do otherwise (`specs/recon-all.md` §9a, `specs/recon-all-steps.md` §6).

use larmorx_core::defects::{FS_1838, FS_1839, FS_2085};
use larmorx_fs_core::Stop;
use larmorx_fs_core::files::path_of;

use crate::stage::{Stage, To};
use crate::steps::Step;
use crate::words::{Line, text, words};

impl Stage<'_> {
    /// Whether the subject is a time point that begins from its base.
    pub fn long(&self) -> bool {
        self.o.long.is_some() || self.o.long_samseg.is_some()
    }

    /// The base's folder.
    pub fn base_folder(&self) -> Vec<u8> {
        let name = self.o.long.as_ref().map(|(_, base)| base.clone());
        let name = name
            .or_else(|| self.o.long_samseg.clone())
            .unwrap_or_default();
        text![self.subjects, b"/", name]
    }

    /// The time point's folder, and the transform from it to its base.
    pub fn point(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        let (point, base) = self.o.long.as_ref()?;
        let lta = text![
            self.base_folder(),
            b"/mri/transforms/",
            point,
            b"_to_",
            base,
            b".lta"
        ];
        Some((text![self.subjects, b"/", point], lta))
    }

    /// The texts of recon-all that its scripts add to.
    fn records(&self) -> Line {
        words![
            "-log",
            &self.texts.log_name,
            "-cf",
            &self.texts.commands_name,
            "-sf",
            &self.texts.status_name
        ]
    }

    /// `rca-base-init`: the average head of the time points.
    pub fn begin_base(&mut self) -> Result<(), Stop> {
        let Some(base) = self
            .o
            .base
            .clone()
            .filter(|_| self.o.steps.has(Step::BaseInit))
        else {
            return Ok(());
        };
        self.title(44, "Longitudinal Base Subject Creation");
        self.go("");
        if self.o.dry {
            return Ok(());
        }
        let points: Line = self
            .o
            .base_points
            .iter()
            .flat_map(|t| words!["-tp", t])
            .collect();
        let reproduce = self.mode().reproduce();
        let more = words![
            self.o.base_affine.then(|| words!["-base-affine", &base]),
            self.o
                .base_volume
                .as_ref()
                .map(|v| words!["-base-invol", v])
        ];
        if !more.is_empty() {
            self.p.note(
                &FS_1838,
                if reproduce {
                    "the script does not get them"
                } else {
                    "the script gets them"
                },
            );
        }
        let more = if reproduce { Vec::new() } else { more };
        let line = words![
            "rca-base-init",
            "-base",
            base,
            points,
            self.records(),
            more,
            self.x("rca-base-init")
        ];
        self.say(To::OUT, line.join(&b' '));
        self.script(&line)
    }

    /// `rca-long-tp-init`: the time point's new subject.
    pub fn begin_point(&mut self) -> Result<(), Stop> {
        let who = match (&self.o.long, &self.o.long_samseg) {
            (Some((point, base)), _) => words!["-long", point, base, "-s", &self.subject],
            (None, Some(base)) => words!["-long-samseg", base, &self.subject],
            (None, None) => return Ok(()),
        };
        if let Some((point, base)) = self.o.long.clone().filter(|_| self.o.add_point) {
            self.step(&words!["mri_add_new_tp", base, point])?;
        }
        let reproduce = self.mode().reproduce();
        let own = self.x("rca-long-tp-init");
        let options = if reproduce {
            self.x("rca-base-init")
        } else {
            own.clone()
        };
        if options != own {
            self.p
                .note(&FS_1839, "the options written for rca-base-init");
        }
        let longmc = self.at("scripts/expert-options");
        let expert =
            (!reproduce && !self.x("longmc").is_empty()).then(|| words!["-expert", longmc]);
        let line = words![
            "rca-long-tp-init",
            who,
            self.records(),
            self.o.base_control.then_some("-uselongbasectrlvol"),
            self.o.one_side().map(|h| words!["-hemi", h]),
            (self.o.conf2hires && !reproduce).then_some("-conf2hires"),
            self.o.dry.then_some("-dontrun"),
            expert,
            options
        ];
        self.say(To::OUT, line.join(&b' '));
        self.enter("");
        self.script(&line)
    }

    /// A script that writes into recon-all's own texts: here it goes to standard output alone.
    fn script(&mut self, line: &Line) -> Result<(), Stop> {
        let name = String::from_utf8_lossy(&line[0]).into_owned();
        if !self.programs.has(&name) {
            return Err(self.lacking(&name));
        }
        self.last = line.join(&b' ');
        let status = self.untimed(line, To::OUT, To::OUT)?.status;
        if status == 0 {
            Ok(())
        } else {
            Err(self.failed())
        }
    }

    /// The base's Talairach transform in the place of one of its own.
    pub fn talairach_of_base(&mut self) -> Result<(), Stop> {
        let base = self.base_folder();
        let own = text![base, b"/mri/transforms/talairach.xfm"];
        let auto = text![base, b"/mri/transforms/talairach.auto.xfm"];
        let from = if path_of(&own).exists() || !path_of(&auto).exists() {
            own
        } else {
            auto
        };
        let to = self.at("mri/transforms/talairach.auto.xfm");
        let line = words!["cp", from, to];
        self.show(&line);
        if !self.o.mritotal {
            self.say(
                To::ALL,
                "talairach_avi log file is transforms/talairach_avi.log...",
            );
        }
        self.clocked(&line)
    }

    /// The bias of a longitudinal subject, before the usual normalization.
    pub fn bias_of_point(&mut self) -> Result<(), Stop> {
        // (its text is written into a file of its own: what stands before it goes into the log first)
        self.settle()?;
        let distance = if self.o.three_tesla { "50" } else { "200" };
        let g = &self.o.given;
        let line = words![
            "mri_nu_correct.mni",
            "--no-rescale",
            [
                "--i",
                "orig.mgz",
                "--o",
                "orig_nu.mgz",
                "--n",
                "1",
                "--proto-iters",
                "1000"
            ],
            "--distance",
            distance,
            g.n3.then_some("--ants-n3"),
            (!g.n3 && !g.no_n4).then_some("--ants-n4"),
            self.x("mri_nu_correct.mni")
        ];
        self.show(&line);
        let log = self.at("mri/orig_nu.log");
        let reproduce = self.mode().reproduce();
        if self.o.dry {
            if reproduce {
                let _ = std::fs::write(path_of(&log), b"");
            }
            return Ok(());
        }
        let clock = crate::system::Clocked::start(self.p, &line);
        let before = self.texts.log.take();
        let (said, ended) = self.overheard(&line)?;
        self.texts.log = before;
        let times = clock.map(|c| c.stop(self.p, &ended)).unwrap_or_default();
        self.p.note(
            &FS_2085,
            if reproduce {
                "the times alone"
            } else {
                "the program's lines, then the times"
            },
        );
        let first = times
            .iter()
            .position(|&c| c == b'\n')
            .map_or(times.len(), |k| k + 1);
        let text = if reproduce {
            times[..first].to_vec()
        } else {
            text![said, times]
        };
        let _ = std::fs::write(path_of(&log), text);
        if ended.status == 0 {
            Ok(())
        } else {
            Err(self.failed())
        }
    }

    /// `-uselongbasectrlvol`: the intensities of a time point by the base's control points.
    pub fn normalize_by_base(&mut self) -> Result<(), Stop> {
        self.settle()?;
        let base = self.base_folder();
        let at = |n: &str| text![base, b"/mri/", n];
        let (control, bias) = (at("ctrl_vol.mgz"), at("bias_vol.mgz"));
        if !path_of(&control).exists() || !path_of(&bias).exists() {
            let name = crate::system::last_part(&base).to_vec();
            self.say(
                To::BOTH,
                text![
                    b"Recompute intensity norm to create ",
                    name,
                    b" ctrl_vol.mgz"
                ],
            );
            let made = at("T1_tmp.mgz");
            let line = words![
                "mri_normalize",
                self.seed(),
                self.times(&self.o.norm1.clone()),
                self.protocol(),
                "-mask",
                at("brain.mgz"),
                "-W",
                &control,
                &bias,
                at("nu.mgz"),
                &made
            ];
            self.step(&line)?;
            self.settle()?;
            if !self.o.dry && !path_of(&control).exists() {
                return Err(self.refuse("ERROR: unable to generate cntl-point volume for longbase"));
            }
        }
        let line = words![
            "mri_normalize",
            self.seed(),
            "-w",
            self.at("mri/ctrl_vol.mgz"),
            self.at("mri/bias_vol.mgz"),
            "-l",
            control,
            bias,
            self.at("mri/nu.mgz"),
            self.at("mri/T1.mgz")
        ];
        self.step(&line)?;
        self.touch("inorm1", &line);
        Ok(())
    }

    /// The mask of a base (`brainmask_template.mgz`) or of a time point (its base's), a person's edits in it.
    pub fn mask_from(&mut self, mask: &[u8]) -> Result<(), Stop> {
        let keep = "-keep_mask_deletion_edits";
        self.step(&words![
            "mri_mask",
            keep,
            "T1.mgz",
            mask.to_vec(),
            "brainmask.auto.mgz"
        ])?;
        let line = words![
            "mri_mask",
            ["-transfer", "255"],
            keep,
            "brainmask.auto.mgz",
            mask.to_vec(),
            "brainmask.auto.mgz"
        ];
        self.step(&line)
    }

    /// The registration of a time point to the atlas begins from its base's.
    pub fn of_base(&self) -> Line {
        let warp = text![self.base_folder(), b"/mri/transforms/talairach.m3z"];
        words![["-levels", "2", "-A", "1"], "-l", warp, "identity.nofile"]
    }

    /// `mri_fuse_segmentations`: the time points' segmentations in the base's space; the options that `mri_ca_label` gets.
    pub fn fused(&mut self) -> Result<Line, Stop> {
        let base = self.base_folder();
        let first = text![base, b"/mri/aseg.auto_noCCseg.mgz"];
        let table = text![base, b"/mri/aseg.auto_noCCseg.label_intensities.txt"];
        let mut options = Vec::new();
        if self.o.fuse {
            let list = std::fs::read(path_of(&text![base, b"/base-tps"])).unwrap_or_default();
            let points = crate::words::split(&list);
            let name = crate::system::last_part(&base).to_vec();
            let file = |t: &Vec<u8>, n: &str| text![self.subjects, b"/", t, b"/mri/", n];
            let presurf = points
                .iter()
                .all(|t| path_of(&file(t, "aseg.presurf.mgz")).exists());
            let aseg = if presurf {
                "aseg.presurf.mgz"
            } else {
                "aseg.mgz"
            };
            let each = |n: &str| points.iter().map(|t| file(t, n)).collect::<Line>();
            let transforms: Line = points
                .iter()
                .map(|t| text![base, b"/mri/transforms/", t, b"_to_", name, b".lta"])
                .collect();
            let line = words![
                "mri_fuse_segmentations",
                "-a",
                each(aseg),
                "-c",
                each("aseg.auto_noCCseg.mgz"),
                "-n",
                each("norm.mgz"),
                "-t",
                transforms,
                ["norm.mgz", "aseg.fused.mgz"]
            ];
            self.step(&line)?;
            options.extend(words!["-r", self.at("mri/aseg.fused.mgz")]);
        }
        if self.o.aseg_base {
            options.extend(words!["-r", first]);
        }
        options.extend(words!["-ri", table]);
        Ok(options)
    }

    /// Another run's edits of a volume, where the time point has none of its own.
    pub fn edits_of_others(&mut self, volume: &str, of: &str, base: bool) -> Result<bool, Stop> {
        let Some((point, lta)) = self.point() else {
            return Ok(false);
        };
        let (from, transform) = if base {
            (text![self.base_folder(), b"/mri/", of], Vec::new())
        } else {
            (text![point, b"/mri/", of], words!["-xform", lta])
        };
        if !base && !path_of(&from).exists() {
            return Ok(false);
        }
        let line = words![
            "mri_mask",
            ["-transfer", "255", "-keep_mask_deletion_edits"],
            transform,
            volume,
            from,
            volume
        ];
        self.step(&line)?;
        Ok(true)
    }

    /// The base's filled volume, in every call.
    pub fn filled_of_base(&mut self) -> Result<(), Stop> {
        let own = self.at("mri/filled.mgz");
        if !self.long() || self.there(&own) {
            return Ok(());
        }
        let from = text![self.base_folder(), b"/mri/filled.mgz"];
        let line = words!["cp", "-p", from, own];
        self.last = line.join(&b' ');
        if self.o.dry {
            return Ok(());
        }
        self.say(To::BOTH, line.join(&b' '));
        self.work(&line)
    }

    /// The base's regions, from which a time point's begin.
    pub fn regions_of_base(&self, h: &str, name: &str) -> Line {
        if !self.long() {
            return Vec::new();
        }
        let annot = text![self.base_folder(), format!("/label/{h}.{name}.annot")];
        words![["-long", "-R"], annot]
    }

    /// The second image as it was converted: the subject's own, or its time point's.
    pub fn second_raw(&mut self, kind: &str) -> Result<Vec<u8>, Stop> {
        let name = format!("mri/orig/{kind}raw.mgz");
        let own = self.at(&name);
        let Some((point, _)) = self.point().filter(|_| !path_of(&own).exists()) else {
            return Ok(own);
        };
        let theirs = text![point, b"/", name];
        if path_of(&theirs).exists() {
            return Ok(theirs);
        }
        Err(self.refuse(format!("ERROR: {name} missing in long and cross.")))
    }

    /// The time point's registration of its second image, moved into the base's space: whether it had one.
    pub fn second_long(&mut self, kind: &str, lta: &[u8]) -> Result<bool, Stop> {
        let Some((point, to_base)) = self.point() else {
            return Ok(false);
        };
        let theirs = text![point, format!("/mri/transforms/{kind}raw.lta")];
        if !path_of(&theirs).exists() {
            return Ok(false);
        }
        self.step(&words![
            "mri_concatenate_lta",
            theirs,
            to_base,
            lta.to_vec()
        ])?;
        Ok(true)
    }
}
