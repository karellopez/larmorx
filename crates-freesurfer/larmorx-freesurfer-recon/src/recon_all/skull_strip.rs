// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's brain mask (`scripts/recon-all` 2219-2650): the arteries, the dura and the venous sinuses
//! found by networks (`-fix-mca-dura`, `-fix-vsinus`), the skull stripped by the mask of a network
//! (`-synthstrip`), by `mri_watershed` with the atlas's help (`-skullstrip`), once or with twelve
//! settings of which the likeliest is kept (`-multistrip`), then graph cuts (`-gcut`), or by the user's
//! own mask (`-xmask`).

use larmorx_core::defects::{FS_1825, FS_1829, FS_1831};
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, Title, words};
use crate::common::{words_of, write_file};

const MASK: &str = "brainmask.mgz";
const AUTO: &str = "brainmask.auto.mgz";

/// One of the settings `-multistrip` tries: the image and the height before the flood.
type Setting = (String, String);

impl Recon<'_, '_> {
    /// `-fix-mca-dura` and `-fix-vsinus`: what the surfaces must not run into.
    pub(super) fn vessels(&mut self) -> Flow {
        for (switch, name, file, what) in [
            ("FixMCADura", "mcadura", "mca-dura.mgz", "MCADura"),
            ("FixVSinus", "vsinus", "vsinus.mgz", "VSinus"),
        ] {
            let mri = self.v.text("mdir");
            let (to, nu) = (format!("{mri}/{file}"), format!("{mri}/nu.mgz"));
            self.v.one(name, to.as_str());
            if !self.v.on(switch) {
                continue;
            }
            let title = format!("{what} Segmentation");
            self.title_as(Title::Apart, &title);
            if !self.needs_update(&to, &[&nu]) {
                self.log("SF LF CF", &format!("{title} does not need to be updated"));
                continue;
            }
            let mut c;
            let prog;
            if name == "mcadura" {
                prog = "mri_mcadura_seg";
                c = words("mri_mcadura_seg --i");
                c.extend([nu, "--o".into(), to, "--threads".into(), self.threads()]);
            } else {
                prog = "mri_vsinus_seg";
                c = words("mri_vsinus_seg --s");
                c.extend([self.v.text("subjid"), "--rca-synthseg".into()]);
                c.extend(["--threads".into(), self.threads()]);
                self.leftover_options(&mut c);
            }
            self.with_value(&mut c, "--synthmorphdir", "synthmorphdir");
            c.extend(self.expert(prog));
            self.plain_command("LF", c);
            self.go(Timed::No)?;
        }
        Ok(())
    }

    /// The script gives `mri_vsinus_seg` the expert options of the program before it, too.
    fn leftover_options(&mut self, c: &mut Vec<String>) {
        let left = self.v.words("xopts").to_vec();
        if left.is_empty() {
            return;
        }
        let list = left.join(" ");
        if self.sh.reproduce() {
            self.sh.notice(
                &FS_1825,
                format!("recon-all: mri_vsinus_seg gets the expert options of another program ({list}), as in FreeSurfer"),
            );
            c.extend(left);
        } else {
            self.sh.notice(
                &FS_1825,
                format!("recon-all: mri_vsinus_seg gets its own expert options only (FreeSurfer's script adds another program's: {list})"),
            );
        }
    }

    /// `-skullstrip`: `brainmask.mgz`.
    pub(super) fn skull_strip(&mut self) -> Flow {
        if !self.v.on("DoSkullStrip") {
            return Ok(());
        }
        if self.v.on("SynthStrip") {
            let mri = self.v.text("mdir");
            let (t1, mask) = (format!("{mri}/T1.mgz"), format!("{mri}/{MASK}"));
            let of_network = self.v.text("synthstrip");
            if self.needs_update(&mask, &[&t1, &of_network]) {
                self.step(Timed::No, vec!["mri_mask".into(), t1, of_network, mask])?;
            }
            return Ok(());
        }
        self.title("Skull Stripping");
        self.in_mri()?;
        self.folder();
        if self.v.any(&["longitudinal", "DoCreateBaseSubj"]) {
            self.mask_of_template()?;
        } else if !self.sh.exists("orig/rawmask.mgz") {
            self.watershed_mask()?;
            if self.v.on("DoGcut") {
                self.graph_cuts()?;
            }
        }
        self.final_mask()
    }

    /// The mask of a base (`-base`: the average of its time points') or of a time point (`-long`: the
    /// base's), with a person's edits.
    fn mask_of_template(&mut self) -> Flow {
        let of = if self.v.on("longitudinal") {
            format!("brainmask_{}.mgz", self.v.text("longbaseid"))
        } else {
            "brainmask_template.mgz".to_owned()
        };
        for (options, from) in [
            ("-keep_mask_deletion_edits", "T1.mgz"),
            ("-transfer 255 -keep_mask_deletion_edits", AUTO),
        ] {
            let c = words(&format!("mri_mask {options} {from} {of} {AUTO}"));
            self.step(Timed::Asked, c)?;
        }
        Ok(())
    }

    /// `mri_watershed`, with the options of recon-all's flags.
    fn watershed_mask(&mut self) -> Flow {
        let expert = self.expert("mri_watershed");
        let mut options: Vec<String> = Vec::new();
        match self.v.text("WaterShed").as_str() {
            "0" => options.push("-n".into()),
            "2" => options.push("-wat".into()),
            "3" => options.push("-wat+temp".into()),
            "4" => options.push("-atlas".into()),
            _ => {}
        }
        for (switch, flag) in [
            ("WSLess", "-less"),
            ("WSMore", "-more"),
            ("WSAtlas", "-atlas"),
            ("WSCopy", "-copy"),
        ] {
            if self.v.on(switch) {
                options.push(flag.into());
            }
        }
        self.with_value(&mut options, "-s", "WSSeedPoint");
        let known = "optimal_preflood_height";
        let given = !self.v.words("WSPctPreFlood").is_empty();
        if given || self.sh.exists(known) {
            if !given {
                let height = words_of(self.sh, known);
                self.v.put("WSPctPreFlood", height);
            }
            options.push("-h".into());
            options.extend_from_slice(self.v.words("WSPctPreFlood"));
            self.v.switch("DoMultiStrip", false);
            if !given {
                let height = self.v.text("WSPctPreFlood");
                self.log("LF", &format!("Using optimal preflood height of {height}"));
            }
        }
        let atlas = format!("{}/{}", self.v.text("GCADIR"), self.v.text("GCASkull"));
        let with_skull = "transforms/talairach_with_skull.lta";
        let own = self.v.on("WSUseTalXfm");
        if self.v.any(&["WSGcaAtlas", "DoMultiStrip"]) && !own {
            self.skull_registration(&atlas, with_skull)?;
        }
        if self.v.on("WSGcaAtlas") {
            let xfm = if own {
                "transforms/talairach.xfm"
            } else {
                with_skull
            };
            let mut all = vec!["-brain_atlas".to_owned(), atlas, xfm.to_owned()];
            all.extend(options);
            options = all;
        }
        if self.v.on("DoMultiStrip") {
            self.multi_strip(&options, &expert, with_skull)
        } else {
            self.single_strip(options, expert)
        }
    }

    /// The registration of the head to an atlas with a skull, unless it is there.
    fn skull_registration(&mut self, atlas: &str, to: &str) -> Flow {
        if (self.sh.exists(to) && !self.v.on("DoCleanLta")) || !self.v.on("EMRegStrip") {
            return Ok(());
        }
        let expert = self.expert("mri_em_register");
        let mut c = words("mri_em_register");
        c.extend_from_slice(self.v.words("nocerebellum"));
        self.hemisphere_flags(&mut c, "-lh", "-rh");
        c.push("-skull".into());
        c.extend(expert);
        c.extend(["nu.mgz".into(), atlas.to_owned(), to.to_owned()]);
        self.command(c);
        if self.run_step(Timed::Asked) != 0 {
            // (the script's `cmd2`; its error exit names `cmd`)
            let how = if self.sh.reproduce() {
                self.v.one("cmd", "mri_watershed");
                "names mri_watershed, as in FreeSurfer"
            } else {
                "names it (FreeSurfer's names mri_watershed)"
            };
            self.sh.notice(
                &FS_1829,
                format!("recon-all: mri_em_register failed: the error file {how}"),
            );
            return self.error_exit();
        }
        self.touched("skull.lta.touch")
    }

    /// The options for one hemisphere only.
    pub(super) fn hemisphere_flags(&self, c: &mut Vec<String>, left: &str, right: &str) {
        for (switch, flags) in [("LHonly", left), ("RHonly", right)] {
            if self.v.on(switch) {
                c.extend(words(flags));
            }
        }
    }

    /// `-keep <old> <edited> <new>`: a person's edits of an older mask.
    fn keep_edits(&mut self, c: &mut Vec<String>, to: &str) {
        if self.sh.exists(AUTO) && self.sh.exists(MASK) && !self.v.on("DoCleanBM") {
            c.extend(["-keep", AUTO, MASK, to].map(str::to_owned));
        }
    }

    /// One mask (what recon-all does unless `-multistrip`).
    fn single_strip(&mut self, options: Vec<String>, expert: Vec<String>) -> Flow {
        let mut c = words("mri_watershed");
        self.keep_edits(&mut c, MASK);
        let known = "optimal_skullstrip_invol";
        let input = if self.sh.exists(known) {
            words_of(self.sh, known).join(" ")
        } else {
            "T1".to_owned()
        };
        if input == "T1" {
            c.push("-T1".into());
        }
        c.extend(options);
        c.extend(expert);
        c.extend([format!("{input}.mgz"), AUTO.to_owned()]);
        self.step(Timed::Asked, c)?;
        if input == "orig" {
            // the mask holds the intensities of T1.mgz, whatever image gave it
            self.step(
                Timed::Asked,
                words(&format!("mri_mask T1.mgz {AUTO} {AUTO}")),
            )?;
        }
        self.touched("skull_strip.touch")
    }

    /// `-multistrip`: twelve masks side by side, and the one with the greatest likelihood.
    fn multi_strip(&mut self, options: &[String], expert: &[String], lta: &str) -> Flow {
        let heights = match self.sh.var("WATERSHED_PREFLOOD_HEIGHTS") {
            Some(h) => words(&h),
            None => words("5 10 20 30"),
        };
        let settings: Vec<Setting> = ["orig", "orig_nu", "T1"]
            .iter()
            .flat_map(|v| heights.iter().map(|h| ((*v).to_owned(), h.clone())))
            .collect();
        if self.sh.var("GOTO_LL_CALC").is_none() {
            let mut files = Vec::new();
            for (volume, height) in &settings {
                let to = mask_of(volume, height);
                let mut c = words("mri_watershed");
                self.keep_edits(&mut c, &to);
                c.extend_from_slice(options);
                c.extend(["-h".into(), height.clone()]);
                c.extend_from_slice(expert);
                c.extend([format!("{volume}.mgz"), to]);
                let f = format!("mri_watershed_{volume}_PFH{height}.cmd");
                files.push(self.command_file(f, c)?);
            }
            if self.v.on("RunIt") && self.batch(&files) != 0 {
                self.log(
                    "LF CF",
                    "WARNING: Some multi-skullstrip operations may have failed!",
                );
                self.log(
                    "LF CF",
                    "         Continuing multi-skullstrip with the others...",
                );
            }
            let mut files = Vec::new();
            for height in &heights {
                let to = mask_of("orig", height);
                if self.sh.exists(&to) {
                    let c = words(&format!("mri_mask T1.mgz {to} {to}"));
                    files.push(self.command_file(format!("mri_mask_PFH{height}.cmd"), c)?);
                }
            }
            if self.v.on("RunIt") && !files.is_empty() && self.batch(&files) != 0 {
                return self.error_exit();
            }
            self.touched("skull_strip.touch")?;
        }
        self.likeliest(&settings, lta)
    }

    /// A command printed and written into a file of its own.
    fn command_file(&mut self, file: String, cmd: Vec<String>) -> Flow<String> {
        let line = format!("{}\n", cmd.join(" "));
        self.command(cmd);
        write_file(self.sh, &file, &line)?;
        Ok(file)
    }

    /// The likelihood of each mask under the atlas; the best one becomes `brainmask.auto.mgz`, and its
    /// setting is kept for the next run.
    fn likeliest(&mut self, settings: &[Setting], lta: &str) -> Flow {
        let expert = self.expert("mri_log_likelihood");
        let atlas = format!("{}/{}", self.v.text("GCADIR"), self.v.text("GCA"));
        let mut best: Option<(i64, &Setting)> = None;
        for setting in settings {
            let mask = mask_of(&setting.0, &setting.1);
            if !self.sh.exists(&mask) {
                continue;
            }
            let mut c = words("mri_log_likelihood -orig T1.mgz");
            c.push(mask.clone());
            c.extend_from_slice(&expert);
            c.extend([atlas.clone(), lta.to_owned()]);
            self.command(c);
            if !self.v.on("RunIt") {
                continue;
            }
            let cmd = self.v.words("cmd").to_vec();
            let (status, text) = self.run_here(&cmd[0], &cmd[1..]);
            let text = String::from_utf8_lossy(&text).into_owned();
            self.log_text("LF", &text);
            if status != 0 {
                self.unnoticed_failure(status)?;
            }
            let found = text.lines().last().unwrap_or("").trim().to_owned();
            self.log("LF", &format!("{mask} log_likelihood= {found}"));
            let Ok(found) = found.parse::<i64>() else {
                if self.sh.reproduce() && found != "nan" {
                    let number = found.starts_with(|c: char| c == '-' || c.is_ascii_digit());
                    return self.sh.stop(if number && !found.contains(' ') {
                        "if: Badly formed number."
                    } else {
                        "if: Expression Syntax."
                    });
                }
                continue;
            };
            if best.is_none_or(|(b, _)| found > b) {
                best = Some((found, setting));
                self.sh.rm_f(AUTO);
                if crate::common::cp(self.sh, &mask, AUTO) != 0 {
                    return self.error_exit();
                }
            }
        }
        if self.v.on("RunIt") {
            let Some((found, (volume, height))) = best else {
                self.log(
                    "LF",
                    "ERROR: failure in calculating best preflood height param.",
                );
                return self.error_exit();
            };
            crate::common::raw(self.sh, "\n");
            self.log(
                "LF",
                &format!("Optimal input vol: {volume}, pre-flood height= {height}, results in log_likelihood= {found}"),
            );
            write_file(self.sh, "optimal_skullstrip_invol", &format!("{volume}\n"))?;
            write_file(self.sh, "optimal_preflood_height", &format!("{height}\n"))?;
        }
        self.touched("log_likelihood.touch")
    }

    /// `mri_log_likelihood` failed: the script looks at the status of the command after it, and then for a
    /// number in the last line it printed.
    fn unnoticed_failure(&mut self, status: u8) -> Flow {
        let line = format!("recon-all: mri_log_likelihood ended with status {status}");
        if self.sh.reproduce() {
            self.sh
                .notice(&FS_1831, format!("{line}: goes on, as in FreeSurfer"));
            return Ok(());
        }
        self.sh.notice(
            &FS_1831,
            format!("{line}: recon-all stops (FreeSurfer goes on to its output)"),
        );
        self.error_exit()
    }

    /// `-gcut`: what is left of the dura, by graph cuts.
    fn graph_cuts(&mut self) -> Flow {
        let cuts = "brainmask.gcuts.mgz";
        self.command(words(&format!("rm -f {cuts}")));
        self.run_step(Timed::No);
        let mut c = words("mri_gcut");
        c.extend(self.expert("mri_gcut"));
        c.extend(words(&format!("-110 -mult {AUTO} T1.mgz {AUTO} {cuts}")));
        self.command(c);
        self.log_text(
            "LF",
            "\nINFO: Care must be taken to thoroughly inspect your data\n      when using mri_gcut. In \
             particular, inspect the edges of\n      gm and cerebellum for over-aggressive cutting.\n      \
             Add -segmentation brainmask.gcuts.mgz to the tkmedit\n      command string to view the \
             voxels which gcut has removed.\n\n",
        );
        self.go(Timed::Asked)?;
        if self.sh.exists(cuts) {
            let c = format!("mri_binarize --i {cuts} --o {cuts} --binval 999 --min 1");
            self.step(Timed::Asked, words(&c))?;
        }
        Ok(())
    }

    /// `brainmask.mgz` from the mask made above, or from the user's; one a person edited stays.
    fn final_mask(&mut self) -> Flow {
        if self.sh.exists(MASK) && !self.v.on("DoCleanBM") {
            self.log_text(
                "LF CF",
                "\nINFO: brainmask.mgz already exists!\nIt will not be overwritten.\nThis is done to \
                 retain any edits made to brainmask.mgz.\nAdd the -clean-bm flag to recon-all to \
                 overwrite brainmask.mgz.\n\n",
            );
            return Ok(());
        }
        if self.sh.exists("orig/rawmask.mgz") {
            self.log("LF", "Masking T1 with external brain mask");
            self.step(
                Timed::No,
                words("mri_vol2vol --mov orig/rawmask.mgz --targ orig.mgz --regheader --o mask.mgz --nearest"),
            )?;
            self.command(words(&format!("mri_mask T1.mgz mask.mgz {MASK}")));
            self.wait(1);
            return self.go(Timed::No);
        }
        self.copy_later(AUTO, MASK, 1)
    }
}

/// The mask of one of `-multistrip`'s settings.
fn mask_of(volume: &str, height: &str) -> String {
    format!("brainmask_{volume}_PFH{height}.auto.mgz")
}
