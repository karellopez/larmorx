// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's flags that do more than set variables (`scripts/recon-all` 6033-8198): the files and
//! subjects they name, checked and made full names, and the flags with rules of their own.

use larmorx_core::defects::{FS_1809, FS_1810, FS_1811, FS_1816, FS_1817, FS_1820};
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_volumes::csh::{basename, dirname, inside, split_output};
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::parse::Special;
use crate::common::raw;
use crate::fsr_checkxopts;

/// The steps `-autorecon-hemi` runs, and those it leaves out.
const HEMI_ON: &[&str] = &[
    "DoTessellate",
    "DoSmooth1",
    "DoInflate1",
    "DoQSphere",
    "DoFix",
    "DoSmooth2",
    "DoInflate2",
    "DoAutoDetGWStats",
    "DoWhitePreAparc",
    "DoCortexLabel",
    "DoCurvHK",
    "DoCurvStats",
    "DoSphere",
    "DoSurfReg",
    "DoAvgCurv",
    "DoJacobianWhite",
    "DoCortParc",
    "DoWhiteSurfs",
    "DoPialSurfs",
    "DoParcStats",
    "DoCortParc2",
    "DoParcStats2",
    "DoCortParc3",
    "DoParcStats3",
    "DoPctSurfCon",
    "DoRelabelHypos",
    "DoBaLabels",
];
const HEMI_OFF: &[&str] = &[
    "DoCortRibbonVolMask",
    "DoAParc2ASeg",
    "DoAPas2ASeg",
    "DoWMParc",
    "DoSegStats",
];

const SUBFIELDS: &str = " 
ERROR: the hippocampal subfield module is now in separate scripts:
  segmentHA_T1.sh
  segmentHA_T2.sh
  segmentHA_T1_long.sh
 
For help, please execute the corresponding script  with the flag --help: 
 
     segmentHA_T1.sh --help
     segmentHA_T2.sh --help
     segmentHA_T1_long.sh --help
 
or visit the following page: 
 
https://surfer.nmr.mgh.harvard.edu/fswiki/HippocampalSubfieldsAndNucleiOfAmygdala
 
";

impl Recon<'_, '_> {
    /// What the script does for one of these flags.
    pub(super) fn special(&mut self, what: Special) -> Flow {
        match what {
            // (a limit of the shell's own; the port writes no core file)
            Special::Allowcoredump => {}
            Special::AutoreconHemi => {
                let hemi = self.hemisphere()?;
                self.v
                    .one("LF_DEFAULT_NAME", format!("recon-all-{hemi}.log"));
                self.v
                    .one("SF_DEFAULT_NAME", format!("recon-all-status-{hemi}.log"));
                self.v
                    .one("CF_DEFAULT_NAME", format!("recon-all-{hemi}.cmd"));
                self.v.switches(HEMI_ON, true);
                self.v.switches(HEMI_OFF, false);
            }
            Special::Hemi => {
                self.hemisphere()?;
            }
            Special::Base | Special::BaseAffine => {
                if what == Special::BaseAffine {
                    self.v.switch("DoAffineBase", true);
                }
                let s = self.take()?;
                self.v.one("subjid", basename(&s));
                self.v.switches(&["DoCreateBaseSubj", "NoRandomness"], true);
            }
            Special::BaseTp => self.base_time_point()?,
            Special::Conf2hires => {
                self.v.switches(&["DoConf2Hires", "DoSurfVolume"], true);
                self.v
                    .switches(&["HiRes", "ConformMin", "UseCubic", "DoPialSurfs"], false);
            }
            Special::Csurfdir => self.other_installation()?,
            Special::Done => {
                let f = self.take()?;
                self.sh.rm_f(&f);
                self.v.one("DoneFile", f);
            }
            Special::Emregmask => {
                let f = self.take()?;
                self.must_exist(&f, false)?;
                let full = self.full_path(&f);
                self.v.one("EMRegMaskArg", full);
            }
            Special::Expert => {
                let f = self.take()?;
                if fsr_checkxopts::check(self.sh, &f).is_err() {
                    return self.error_exit();
                }
                let full = self.full_path(&f);
                self.v.one("XOptsFile", full);
            }
            Special::GcatrainIter => {
                if self.args.len() - self.at < 2 {
                    return self.too_few(2);
                }
                let f = self.take()?;
                self.must_exist(&f, false)?;
                let full = self.full_path(&f);
                self.v.one("GCA", basename(&full));
                self.v.one("GCADIR", dirname(&full));
                let out = self.take()?;
                self.v.one("GCAOutputName", out);
                self.v
                    .switches(&["DoGCAReg", "DoCANormalize", "DoCAReg"], true);
                self.v.switches(
                    &["DoRemoveNeck", "DoSkullLTA", "DoCALabel", "DoSegStats"],
                    false,
                );
            }
            Special::Grp => self.group()?,
            Special::HippoSubfields => {
                raw(self.sh, SUBFIELDS);
                return Err(1);
            }
            Special::I => {
                let f = self.image(true)?;
                let mut list = self.v.words("InputList").to_vec();
                list.push(f);
                self.v.put("InputList", list);
                self.v.switch("DoConvertInput", true);
            }
            Special::T2 => {
                let f = self.image(false)?;
                self.v.one("InputT2Vol", f);
                self.v.switches(&["DoConvertT2Input", "DoT2pial"], true);
            }
            Special::Flair => {
                let f = self.image(false)?;
                self.v.one("InputFlairVol", f);
                self.v
                    .switches(&["DoConvertFlairInput", "DoFLAIRpial"], true);
            }
            Special::License => {
                let f = self.take()?;
                self.sh.env.set("FS_LICENSE", f.as_str());
                self.must_exist(&f, false)?;
            }
            Special::Long => {
                self.v.switches(&["longitudinal", "NoRandomness"], true);
                if self.args.len() - self.at < 2 {
                    return self.too_few(1);
                }
                let (tp, base) = (self.take()?, self.take()?);
                let (tp, base) = (basename(&tp), basename(&base));
                self.v.one("subjid", format!("{tp}.long.{base}"));
                self.v.one("tpNid", tp);
                self.v.one("longbaseid", base);
            }
            Special::LongSamseg => {
                self.v
                    .switches(&["LongSamseg", "longitudinal", "NoRandomness"], true);
                if self.args.len() - self.at < 2 {
                    return self.too_few(1);
                }
                let (base, subject) = (self.take()?, self.take()?);
                self.v.one("longbaseid", basename(&base));
                self.v.one("subjid", subject);
            }
            Special::Make => {
                raw(self.sh, "ERROR: -make is no longer supported\n");
                return Err(1);
            }
            Special::Measure => {
                let m = self.take()?;
                let mut list = if self.v.on("UserMeasureList") {
                    self.v.words("measurelist").to_vec()
                } else {
                    Vec::new()
                };
                list.push(m);
                self.v.put("measurelist", list);
                self.v.switch("UserMeasureList", true);
            }
            Special::Openmp => {
                let n = self.take()?;
                self.sh.env.set("OMP_NUM_THREADS", n.as_str());
                self.sh.env.set("FS_OMP_NUM_THREADS", n);
                self.v.switch("OMP_NUM_SET", true);
            }
            Special::Parallel => {
                self.v.switch("DoParallel", true);
                if !self.v.on("OMP_NUM_SET") {
                    self.sh.env.set("OMP_NUM_THREADS", "4");
                    self.sh.env.set("FS_OMP_NUM_THREADS", "4");
                }
                self.sh.env.set("ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS", "4");
            }
            Special::Patch => {
                let d = self.take()?;
                if !self.sh.exists(&d) {
                    self.sh.say(&format!("ERROR: cannot find patch {d}"));
                    return Err(1);
                }
                let path = self.sh.var("PATH").unwrap_or_default();
                let sep = if cfg!(windows) { ';' } else { ':' };
                self.sh.env.set("PATH", format!("{d}{sep}{path}"));
                self.v.one("PatchDir", d);
            }
            Special::Subject => {
                let s = self.take()?;
                self.v.one("subjid", basename(&s));
            }
            Special::Termscript => {
                let s = self.take()?;
                let there = if pathsep::has_sep_str(&s) {
                    self.sh.exists(&s)
                } else {
                    self.sh.which_line(&s).0 || crate::runner::stand_in()
                };
                if !there {
                    self.sh.say(&format!(
                        "ERROR: termination script {s} does not exist in your path"
                    ));
                    return Err(1);
                }
                let mut list = self.v.words("TermScriptList").to_vec();
                list.push(s);
                self.v.put("TermScriptList", list);
            }
            Special::Twm => {
                self.v.switch("UseTWMControlPoints", true);
                let f = self.take()?;
                self.v.one("TWMControlPointsFile", f.as_str());
                self.must_exist(&f, true)?;
            }
            Special::Umask => {
                let m = self.take()?;
                let mask = u32::from_str_radix(&m, 8).ok().filter(|&n| n <= 0o777);
                let Some(mask) = mask.filter(|_| !m.starts_with('+')) else {
                    let how = if self.sh.reproduce() {
                        "status 0, as in FreeSurfer"
                    } else {
                        "status 1 (FreeSurfer ends with 0)"
                    };
                    self.sh.notice(
                        &FS_1820,
                        format!("recon-all: -umask {m} is no file mask: recon-all stops, {how}"),
                    );
                    let _ = writeln!(self.sh.err, "umask: Improper mask.");
                    return Err(u8::from(!self.sh.reproduce()));
                };
                if !super::system::umask(mask) {
                    let _ = writeln!(
                        self.sh.err,
                        "larmorx: recon-all: -umask {m} does nothing here: the files get the mask of the process"
                    );
                }
            }
            Special::Watershed => self.watershed()?,
            Special::Xmask => {
                let f = self.take()?;
                self.v.one("CustomMaskInput", f.as_str());
                self.must_exist(&f, true)?;
                let full = self.in_folder(&f)?;
                self.v.one("CustomMaskInput", full);
            }
        }
        Ok(())
    }

    /// `-hemi`'s and `-autorecon-hemi`'s hemisphere.
    fn hemisphere(&mut self) -> Flow<String> {
        let h = self.take()?;
        self.v.one("hemilist", h.as_str());
        match h.as_str() {
            "lh" => self.v.switch("LHonly", true),
            "rh" => self.v.switch("RHonly", true),
            _ => {
                self.sh
                    .say(&format!("ERROR: hemi = {h}, must be either lh or rh"));
                return self.error_exit();
            }
        }
        Ok(h)
    }

    /// `ERROR: cannot find <name>` when there is no such file: the end of the script, through its
    /// error exit with `reported`.
    fn must_exist(&mut self, name: &str, reported: bool) -> Flow {
        if self.sh.exists(name) {
            return Ok(());
        }
        self.sh.say(&format!("ERROR: cannot find {name}"));
        if reported { self.error_exit() } else { Err(1) }
    }

    /// `getfullpath <name>`.
    fn full_path(&mut self, name: &str) -> String {
        let (_, out) = self.sh.run("getfullpath", &[name.to_owned()]);
        split_output(&String::from_utf8_lossy(&out)).join(" ")
    }

    /// The name with its folder's physical name.
    fn in_folder(&mut self, name: &str) -> Flow<String> {
        self.sh.pushd(&dirname(name), false)?;
        let dir = self.sh.pwd();
        self.sh.popd(false)?;
        Ok(inside(&dir, &basename(name)))
    }

    /// An image's name (`-i`, `-T2`, `-FLAIR`), checked; `files_only`: a folder is refused.
    fn image(&mut self, files_only: bool) -> Flow<String> {
        let name = self.take()?;
        self.must_exist(&name, true)?;
        let path = self.sh.path(&name);
        if files_only && path.is_dir() {
            raw(
                self.sh,
                "ERROR: You cannot give recon-all a folder as input. It must be an image file.\n\
                 If you have multiple files, you need multiple -i flags.\n",
            );
            return self.error_exit();
        }
        if !path.is_dir() && std::fs::File::open(&path).is_err() {
            self.sh
                .say(&format!("ERROR: {name} exists but is not readable"));
            return self.error_exit();
        }
        self.in_folder(&name)
    }

    /// `-base-tp`: one more time point of a longitudinal base.
    fn base_time_point(&mut self) -> Flow {
        let tp = self.take()?;
        let tp = basename(&tp);
        let mut list = self.v.words("BaseSubjsList").to_vec();
        list.push(tp.clone());
        self.v.put("BaseSubjsList", list);
        if self.v.on("DoCreateBaseSubj") && self.v.text("subjid") == tp {
            raw(
                self.sh,
                "ERROR: you need to specify a new ID for the base/template. \n\
                 It cannot be one of the time points.\nFind more info at:\n\
                 http://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing\n",
            );
            return Err(1);
        }
        self.v.one("basetpid", tp);
        Ok(())
    }

    /// `-csurfdir`: another FreeSurfer installation. FreeSurfer stays in its folder afterwards
    /// (FS-1816), so a relative name after the flag is looked for there, and keeps the first
    /// installation's atlases.
    fn other_installation(&mut self) -> Flow {
        let d = self.take()?;
        self.sh.env.set("FREESURFER_HOME", d.as_str());
        self.must_exist(&d, true)?;
        self.sh.pushd(&d, false)?;
        let home = self.sh.pwd();
        self.sh.env.set("FREESURFER_HOME", home.as_str());
        if self.sh.reproduce() {
            self.sh.notice(
                &FS_1816,
                "recon-all: -csurfdir: later relative names are read from the installation's folder, and the atlases stay the first installation's, as in FreeSurfer",
            );
            return Ok(());
        }
        self.sh.popd(false)?;
        let old = format!("{}/average", self.first_home);
        let mut moved = Vec::new();
        for name in ["GCADIR", "AvgCurvTifPath", "GCSDIR"] {
            if self.v.text(name) == old {
                self.v.one(name, format!("{home}/average"));
                moved.push(name);
            }
        }
        self.sh.notice(
            &FS_1816,
            format!(
                "recon-all: -csurfdir: the atlases come from {home}/average, and later relative names are read from the folder recon-all started in (FreeSurfer keeps the first installation's atlases and changes the folder)"
            ),
        );
        Ok(())
    }

    /// `-grp`: the process's group must be this one. FreeSurfer reads the group's name again as a
    /// flag (FS-1809).
    fn group(&mut self) -> Flow {
        let g = self.take()?;
        let out = crate::common::external(self.sh, "id").arg("-gn").output();
        let now = match &out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_owned(),
            Err(_) => String::new(),
        };
        if g != now {
            self.sh.say(&format!(
                "ERROR: current group ({now}) does not equal specified group {g}"
            ));
            return self.error_exit();
        }
        if self.sh.reproduce() {
            self.sh.notice(
                &FS_1809,
                format!("recon-all: -grp {g}: the group's name is read again as a flag, as in FreeSurfer"),
            );
            self.at -= 1;
        } else {
            self.sh.notice(
                &FS_1809,
                format!("recon-all: -grp {g}: the group is the process's: recon-all goes on (FreeSurfer reads the name again as a flag and stops)"),
            );
        }
        Ok(())
    }

    /// `-watershed`: how the skull is stripped.
    fn watershed(&mut self) -> Flow {
        let Some(kind) = self.args.get(self.at).cloned() else {
            if self.sh.reproduce() {
                self.sh.notice(
                    &FS_1817,
                    "recon-all: -watershed without its argument: ends as in FreeSurfer",
                );
                return self.sh.stop("argv: Subscript out of range.");
            }
            self.sh.notice(
                &FS_1817,
                "recon-all: -watershed without its argument: the script's own message for it (FreeSurfer: argv: Subscript out of range.)",
            );
            return self.too_few(1);
        };
        self.sh.say(&kind);
        let n = match kind.as_str() {
            "nowatershed" => "0",
            "normal" => "1",
            "watershedonly" => "2",
            "watershedtemplate" => "3",
            "atlas" => "4",
            _ => {
                self.sh
                    .say(&format!("ERROR: -watershed argument {kind} unrecognized."));
                raw(
                    self.sh,
                    "Valid arguments are: atlas, nowatershed, normal, watershedonly,\n\
                     and watershedtemplate.\n",
                );
                return self.error_exit();
            }
        };
        self.v.one("WaterShed", n);
        self.at += 1;
        Ok(())
    }

    /// The two pairs of flags that FreeSurfer refuses although only one of them was given:
    /// `-washu_mprage` against the `-mprage` that is on from the start (FS-1810), `-xopts-clean` against
    /// the `-xopts-use` that is (FS-1811). By default the flag given wins.
    pub(super) fn given_against_default(&mut self) {
        let given = |r: &Self, f: &str| r.args.iter().any(|a| a == f);
        let one = |on: &str, other: &str, flag: &str, against: &str, defect, r: &mut Self| {
            if !r.v.on(on) || !r.v.on(other) || given(r, against) {
                return;
            }
            let how = if r.sh.reproduce() {
                "refused, as in FreeSurfer"
            } else {
                "taken (FreeSurfer refuses it)"
            };
            r.sh.notice(
                defect,
                format!("recon-all: {flag} against {against}, which is on by itself: {how}"),
            );
            if !r.sh.reproduce() {
                r.v.switch(other, false);
            }
        };
        one(
            "IsWashuMPRAGE",
            "IsMPRAGE",
            "-washu_mprage",
            "-mprage",
            &FS_1810,
            self,
        );
        one(
            "XOptsClean",
            "XOptsUse",
            "-xopts-clean",
            "-xopts-use",
            &FS_1811,
            self,
        );
    }
}
