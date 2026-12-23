// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's Talairach steps (`scripts/recon-all` 1737-2042): the linear registration of the head to
//! an average of 305 subjects (`-talairach`: Washington University's `talairach_avi`, or samseg's, or
//! MNI's), its transform as an LTA, the links that stand for `mri_em_register`'s transforms, the check of
//! the registration (`-tal-check`), which starts it again with another atlas and then with another
//! program when it fails, and the registration of a network (`-synthmorph`).

use larmorx_core::defects::FS_1824;
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, words};
use crate::runner;

/// The registration's transform, and the one a person may edit.
const AUTO: &str = "transforms/talairach.auto.xfm";
const XFM: &str = "transforms/talairach.xfm";

/// What the check of the registration says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    Passed,
    /// The registration must be made again (the settings say how).
    Again,
}

impl Recon<'_, '_> {
    /// The registration, until its check passes or nothing is left to try.
    pub(super) fn talairach_steps(&mut self) -> Flow {
        loop {
            if self.v.on("DoTalairach") {
                self.talairach()?;
                if !self.v.on("UseSynthMorph") {
                    self.talairach_lta()?;
                }
            }
            self.atlas_links()?;
            if !self.v.on("DoTalCheck") || self.check_talairach()? == Check::Passed {
                break;
            }
        }
        self.synthmorph()
    }

    /// `-talairach`.
    fn talairach(&mut self) -> Flow {
        self.title("Talairach");
        self.in_mri()?;
        self.folder();
        let cmd = self.registration()?;
        self.command(cmd);
        if !self.v.any(&["UseMincMritotal", "DoSamsegReg"]) {
            self.log(
                "LF CF",
                "talairach_avi log file is transforms/talairach_avi.log...",
            );
        }
        self.go(Timed::Asked)?;
        let clean = self.v.on("DoCleanTal");
        let there = self.sh.exists(XFM);
        if there && !clean {
            self.log_text(
                "LF CF",
                &format!(
                    "\nINFO: {XFM} already exists!\nThe new {AUTO} will not be copied to {XFM}\nThis is \
                     done to retain any edits made to {XFM}\nAdd the -clean-tal flag to recon-all to \
                     overwrite {XFM}\n\n"
                ),
            );
        } else {
            if there {
                let kept = self.v.text("DateString");
                let kept = format!("transforms/bak/talairach.xfm.{kept}");
                crate::common::cp(self.sh, XFM, &kept);
            }
            self.copy_later(AUTO, XFM, 2)?;
        }
        self.touched("talairach.touch")
    }

    /// `cp from to`, `seconds` later: the copy is newer than the file it comes from on every file
    /// system.
    pub(super) fn copy_later(&mut self, from: &str, to: &str, seconds: u64) -> Flow {
        self.command(vec!["cp".into(), from.into(), to.into()]);
        self.wait(seconds);
        self.go(Timed::No)
    }

    /// `sleep`, when the commands run.
    pub(super) fn wait(&mut self, seconds: u64) {
        if self.v.on("RunIt") && !runner::stand_in() {
            std::thread::sleep(std::time::Duration::from_secs(seconds));
        }
    }

    /// What comes before the registration (the head without its bias), and the registration's command.
    fn registration(&mut self) -> Flow<Vec<String>> {
        if self.v.on("longitudinal") {
            // the base's: the time point is in its space
            let base = self.v.text("longbasedir");
            let own = if self.sh.exists(&format!("{base}/mri/{XFM}")) {
                XFM
            } else {
                AUTO
            };
            return Ok(vec![
                "cp".into(),
                format!("{base}/mri/{own}"),
                self.of_subject(&format!("mri/{AUTO}")),
            ]);
        }
        if self.v.on("DoSamsegReg") {
            self.step(
                Timed::Asked,
                words("run_samseg -i orig.mgz -o samseg --reg-only"),
            )?;
            let mut c = words("lta_convert --inlta samseg/samseg.talairach.lta --outmni");
            c.push(AUTO.into());
            return Ok(c);
        }
        let input = if self.v.on("DoTalairachUseNu") {
            "nu.mgz"
        } else {
            let mut c = words("mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz");
            self.ants_bias(&mut c);
            c.extend(words("--n 1 --proto-iters 1000 --distance 50"));
            c.extend(self.expert("mri_nu_correct.mni"));
            self.step(Timed::Asked, c)?;
            "orig_nu.mgz"
        };
        let mut c;
        if self.v.on("UseMincMritotal") {
            c = words("talairach --i");
            c.extend([input.into(), "--xfm".into(), AUTO.into()]);
            c.extend(self.expert("talairach"));
        } else {
            let expert = self.expert("talairach_avi");
            c = words("talairach_avi --i");
            c.extend([input.into(), "--xfm".into(), AUTO.into()]);
            let atlas = self.v.text("CustomTalAtlas");
            if !atlas.is_empty() {
                c.extend(["--atlas".into(), atlas]);
            } else if self.v.on("UseYa3tTalAtlas") {
                // young adults at 3 T
                c.extend(words("--atlas 3T18yoSchwartzReactN32_as_orig"));
            }
            c.extend(expert);
        }
        Ok(c)
    }

    /// `-ants-n3`, `-ants-n4`: the program that takes the bias away.
    pub(super) fn ants_bias(&mut self, c: &mut Vec<String>) {
        for (switch, flag) in [("DoAntsN3", "--ants-n3"), ("DoAntsN4", "--ants-n4")] {
            if self.v.on(switch) {
                c.push(flag.into());
            }
        }
    }

    /// The transform as an LTA, for the programs that read one.
    fn talairach_lta(&mut self) -> Flow {
        self.in_mri()?;
        let lta = "transforms/talairach.xfm.lta";
        if self.sh.update_needed(lta, &[XFM.to_owned()]).0 == "0" {
            return Ok(());
        }
        let mut c = words("lta_convert --src orig.mgz --trg");
        c.push(format!("{}/average/mni305.cor.mgz", self.home()));
        c.extend(["--inxfm", XFM, "--outlta", lta].map(str::to_owned));
        c.extend(words("--subject fsaverage --ltavox2vox"));
        self.plain_command("LF CF", c);
        self.go(Timed::No)
    }

    /// Without `mri_em_register` (`-no-emreg-strip`, `-no-emreg-aseg`) the Talairach transform stands
    /// for its result: a link of its name.
    fn atlas_links(&mut self) -> Flow {
        let dir = self.of_subject("mri/transforms");
        self.sh.pushd(&dir, true)?;
        for (switch, link) in [
            ("EMRegStrip", "talairach_with_skull.lta"),
            ("EMRegAseg", "talairach.lta"),
        ] {
            if self.v.on(switch) {
                continue;
            }
            let c = words(&format!("ln -sf talairach.xfm.lta {link}"));
            self.plain_command("LF CF", c);
            if self.v.on("RunIt") {
                self.link("talairach.xfm.lta", link);
            }
        }
        self.sh.popd(true)
    }

    /// `-tal-check`: the transform against the ones of 40 subjects (`talairach_afd`), then how well the
    /// registration's own log says the head fits the atlas.
    fn check_talairach(&mut self) -> Flow<Check> {
        self.title("Talairach Failure Detection");
        self.in_mri()?;
        let mut c = words("talairach_afd -T 0.005 -xfm");
        c.push(XFM.into());
        c.extend(self.expert("talairach_afd"));
        self.folder();
        self.command(c);
        if self.run_step(Timed::Asked) != 0 {
            return self.failed_talairach();
        }
        let log = self.of_subject("mri/transforms/talairach_avi.log");
        if self.v.on("UseMincMritotal") || !self.sh.exists(&log) {
            return Ok(Check::Passed);
        }
        let awk = format!("{}/bin/extract_talairach_avi_QA.awk", self.home());
        let line = format!("awk -f {awk} {log}");
        self.command(words(&line));
        self.log_command("LF CF", &format!("tal_QC_AZS {log}"));
        if !self.v.on("RunIt") {
            return Ok(Check::Passed);
        }
        let [quality, second] =
            ["", "2"].map(|n| self.of_subject(&format!("mri/transforms/talairach_avi_QA{n}.log")));
        self.sh.rm_f(&quality);
        self.sh.rm_f(&second);
        let (status, text) = runner::output(self.sh, "extract_talairach_avi_QA.awk", &[log]);
        let text = String::from_utf8_lossy(&text).into_owned();
        crate::common::write_file(self.sh, &quality, &text)?;
        if status != 0 {
            self.log(
                "LF",
                &format!("ERROR: {line} failed!  See logfile {quality}"),
            );
            return self.error_exit();
        }
        let value: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("TalAviQA"))
            .map(|l| l.split_whitespace().nth(1).unwrap_or(""))
            .filter(|w| !w.is_empty())
            .collect();
        let value = value.join(" ");
        self.log("LF", &format!("TalAviQA: {value}"));
        let Some(score) = z_score(&value) else {
            // (the table always holds a number)
            self.log("LF", "z-score: ");
            return self.failed_talairach();
        };
        self.log("LF", &format!("z-score: {score}"));
        if score >= WORST_Z {
            return Ok(Check::Passed);
        }
        self.log_text(
            "LF",
            &format!(
                "WARNING: Talairach QA check failed!\nz-score of {score} is <= threshold of {WORST_Z}\n\n"
            ),
        );
        self.failed_talairach()
    }

    /// A check failed: once more with the atlas of young adults, then with MNI's program, then the
    /// error exit.
    fn failed_talairach(&mut self) -> Flow<Check> {
        self.log_text(
            "LF",
            "\nManual Talairach alignment may be necessary, or\ninclude the -notal-check flag to skip \
             this test,\nmaking sure the -notal-check flag follows -all\nor -autorecon1 in the command \
             string.\nSee:\n\nhttp://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Talairach\n\n",
        );
        let more = self.v.on("DoTalairach") && !self.v.any(&["UseMincMritotal", "longitudinal"]);
        if !more {
            self.log_text("LF", "\nERROR: Talairach failed!\n\n");
            return self.error_exit();
        }
        self.v.switch("DoCleanTal", true);
        if self.v.on("UseYa3tTalAtlas") {
            self.log_text(
                "LF",
                "INFO: Trying MINC mritotal to perform Talairach align...\n\n",
            );
            self.v.switch("UseMincMritotal", true);
        } else {
            self.log_text(
                "LF",
                "INFO: Retrying Talairach align using 3T-based atlas...\n\n",
            );
            self.v.switch("UseYa3tTalAtlas", true);
        }
        Ok(Check::Again)
    }

    /// `-synthmorph`: the affine and the nonlinear registration of a network.
    fn synthmorph(&mut self) -> Flow {
        self.v.clear("synthmorphdir");
        if !self.v.on("UseSynthMorph") {
            return Ok(());
        }
        let (subject, threads) = (self.v.text("subjid"), self.threads());
        let mut c = words("rca-talairach --s");
        c.extend([subject.clone(), "--threads".into(), threads.clone()]);
        if self.v.on("ForceUpdate") {
            c.push("--force".into());
        }
        self.step(Timed::Asked, c)?;
        let dir = format!("{}/transforms/synthmorph.1.0mm.1.0mm", self.v.text("mdir"));
        self.v.one("synthmorphdir", dir);
        let expert = self.expert("fs-synthmorph-reg");
        let mut c = words("fs-synthmorph-reg --s");
        c.extend([subject, "--threads".into(), threads, "--i".into()]);
        c.extend([self.of_subject("mri/orig.mgz"), "--test".into()]);
        if !expert.is_empty() {
            let list = expert.join(" ");
            if self.sh.reproduce() {
                self.sh.notice(
                    &FS_1824,
                    format!("recon-all: fs-synthmorph-reg does not get its expert options ({list}), as in FreeSurfer"),
                );
            } else {
                self.sh.notice(
                    &FS_1824,
                    format!("recon-all: fs-synthmorph-reg gets its expert options ({list}); FreeSurfer's script leaves them out"),
                );
                c.extend(expert);
            }
        }
        self.step(Timed::Asked, c)
    }
}

/// The z-score under which a registration has failed.
const WORST_Z: i64 = -9;

/// How far a registration's agreement with its atlas is from 40 subjects' (mean 0.9781, standard
/// deviation 0.0044), as `bc` gives it without decimals: cut towards zero; `nan` and `inf` are names to it, of
/// variables that hold 0. `None` for what it cannot read.
fn z_score(value: &str) -> Option<i64> {
    if matches!(value.trim_start_matches('-'), "nan" | "inf") {
        return z_score("0");
    }
    let (sign, digits) = match value.strip_prefix('-') {
        Some(d) => (-1, d),
        None => (1, value),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let every = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !every(whole) || !every(part) || whole.len() + part.len() == 0 {
        return None;
    }
    // everything in units of the last decimal (four at least, eighteen at most)
    let part = &part[..part.len().min(18)];
    let places = part.len().max(4);
    let number: i128 = format!("0{whole}{part:0<places$}").parse().ok()?;
    let unit = 10i128.pow(places as u32 - 4);
    let score = (sign * number - 9781 * unit) / (44 * unit);
    i64::try_from(score).ok()
}

#[cfg(test)]
mod tests {
    use super::z_score;

    /// `echo "scale=0;(x - 0.9781) / 0.0044" | bc` (bc 1.07.1).
    #[test]
    fn scores() {
        for (x, z) in [
            ("0.97810", Some(0)),
            ("0.98245", Some(0)),
            ("0.98251", Some(1)),
            ("0.93", Some(-10)),
            ("0.93850", Some(-9)),
            ("0.9385001", Some(-8)),
            (".5", Some(-108)),
            ("1", Some(4)),
            ("-1.5", Some(-563)),
            ("0", Some(-222)),
            ("", None),
            ("nan", Some(-222)),
            ("-nan", Some(-222)),
            ("0,97123", None),
            ("0.9 0.8", None),
        ] {
            assert_eq!(z_score(x), z, "{x}");
        }
    }
}
