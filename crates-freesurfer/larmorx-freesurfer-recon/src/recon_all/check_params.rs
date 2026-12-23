// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's checks before it starts (`scripts/recon-all` 8222-8806, `check_params`): the subject and
//! its folder, flags that exclude each other, the longitudinal stream's names, the version and system
//! checks, the atlases, the expert-options files, and that there is something to do.

use larmorx_core::defects::FS_1815;
use larmorx_freesurfer_core::utils::make_temp_file;
use larmorx_freesurfer_volumes::csh::{basename, dirname};
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use crate::common::{cp, raw, words_of};
use crate::fsr_checkxopts;

/// The switches of which one at least must be on.
const SOMETHING_TO_DO: &[&str] = &[
    "DoCleanTal",
    "DoCleanCP",
    "DoCleanBM",
    "DoConvertInput",
    "DoCleanASeg",
    "DoCleanWM",
    "DoCleanFilled",
    "DoCleanSeed",
    "DoCleanCW256",
    "DoCortParc",
    "DoCortParc2",
    "DoGCAReg",
    "DoMotionCor",
    "DoTalairach",
    "DoTalCheck",
    "DoCleanXopts",
    "DoNormalization",
    "DoNormalization2",
    "DoParcStats",
    "DoParcStats2",
    "DoVersionsOnly",
    "DoDeface",
    "DoCleanPFH",
    "DoSkullStrip",
    "DoSegmentation",
    "DoNuIntensityCor",
    "DoFill",
    "DoTessellate",
    "DoAParc2ASeg",
    "DoWMParc",
    "DoSmooth1",
    "DoInflate1",
    "DoQSphere",
    "DoRemoveNeck",
    "DoFix",
    "DoSmooth2",
    "DoInflate2",
    "DoSphere",
    "DoSkullLTA",
    "DoQdecCache",
    "DoVnoMatchCheck",
    "DoSurfReg",
    "DoAvgCurv",
    "DoSegStats",
    "DoMorphRGB",
    "DoAutoDetGWStats",
    "DoWhitePreAparc",
    "DoWhiteSurfs",
    "DoCortexLabel",
    "DoCortRibbonVolMask",
    "DoJacobianWhite",
    "DoJacobianDist0",
    "DoCANormalize",
    "DoCAReg",
    "DoCALabel",
    "DoMaskBFS",
    "DoAParcASegStats",
    "DoLocalGyriIndex",
    "DoMakefile",
    "DoParallel",
    "DoRelabelHypos",
    "DoCurvHK",
    "DoSurfVolume",
    "DoASegMerge",
    "DoCCSeg",
    "DoCurvStats",
    "DoLabelV1",
    "DoCreateBaseSubj",
    "DoBaLabels",
    "DoShowEdits",
    "DoLabelExvivoEC",
    "DoPialSurfs",
    "DoConf2Hires",
    "DoSubfields",
    "DoPctSurfCon",
    "DoT2pial",
    "DoFLAIRpial",
    "DoConvertT2Input",
    "DoConvertFlairInput",
    "DoSuperClean",
    "DoCortParc3",
    "DoParcStats3",
    "DoAPas2ASeg",
    "UseHighMyelin",
];

const LONG_NAME: &str = "
ERROR: Detected \\'.long.\\' in a subject id!

       If you are trying to run or re-run a longitudinal time point
       please specify the following parameters:

       \\' -long <tpNid> <templateid> \\'

       where <tpNid> is the time point id (SAME as cross sectional
       ID) and <templateid> is the ID created in the -base run.
       The directory <tpNid>.long.<templateid> will be created
       automatically or used for output, if it already exists.

       If you are running a \\'-base\\' please specify a different name.
       Usage of \\'.long.\\' is reserved for the automatically created
       longitudinal output.

";
const LONG_BASE_NAME: &str = "
ERROR: The <templateid> may not contain .long. (reserved for
       automatic output of a longitudinal time point).
       Specify the <templateid> for this subject template 
       (created during the -base run):

       \\' -long  <tpNid> <templateid> \\'

";
const CROSS_LONG_NAME: &str = "
ERROR: Are you trying to run or re-run a longitudinal time point?
       If so, please specify the following parameters:

       \\' -long <tpNid> <templateid> \\'

       where <tpNid> is the time point id (SAME as cross sectional
       ID) and <templateid> is the ID created in the -base run.
       The directory <tpNid>.long.<templateid> will be created
       automatically or used for output, if it already exists.

";
const INPUT_AGAIN: &str = "ERROR: You are trying to re-run an existing subject with (possibly)
 new input data (-i). If this is truly new input data, you should delete
 the subject folder and re-run, or specify a different subject name.
 If you are just continuing an analysis of an existing subject, then 
 omit all -i flags.
";
const NOTHING: &str = "ERROR: nothing to do. You must specify an operation to perform by adding
flags. Eg, -all, -autorecon1, -autorecon2, -autorecon3, etc.
";

impl Recon<'_, '_> {
    /// A message and the end of the script (status 1).
    fn refuse<T>(&mut self, line: &str) -> Flow<T> {
        self.sh.say(line);
        Err(1)
    }

    /// The same for the script's own text.
    fn refuse_text<T>(&mut self, text: &str) -> Flow<T> {
        raw(self.sh, text);
        Err(1)
    }

    pub(super) fn check_params(&mut self) -> Flow {
        self.given_against_default();
        if self.v.on("UseGifti") {
            self.sh.env.set("FS_GII", ".gii");
        }
        if self.v.on("DoT2pial") && self.v.on("DoFLAIRpial") {
            raw(
                self.sh,
                "Cannot specify both T2 and FLAIR for pial correction.\n",
            );
            return self.error_exit();
        }
        let versions_only = self.v.on("DoVersionsOnly");
        if versions_only {
            self.v.one("subjdir", "/tmp");
        } else {
            self.check_subject()?;
        }
        self.check_versions(versions_only)?;
        self.check_atlases()?;
        self.expert_options()?;
        if self.v.on("DoConf2Hires") {
            let f = format!("{}/scripts/DoConf2Hires", self.v.text("subjdir"));
            self.touch(&f);
        }
        for name in ["NotifyFile", "WaitForFile"] {
            if self.v.words(name).is_empty() {
                continue;
            }
            let f = self.v.text(name);
            if name == "NotifyFile" {
                self.sh.rm_f(&f);
            }
            let dir = dirname(&f);
            self.sh.mkdir_p(&dir);
            self.sh.pushd(&dir, false)?;
            let full = format!("{}/{}", self.sh.pwd(), basename(&f));
            self.v.one(name, full);
            self.sh.popd(false)?;
        }
        self.check_filled()?;
        self.settle_fixes()?;
        if !self.v.any(SOMETHING_TO_DO) {
            return self.refuse_text(NOTHING);
        }
        if self.v.on("WSMore") && self.v.on("WSLess") {
            return self.refuse_text("ERROR: cannot specify both -wsmore and -wsless\n");
        }
        if self.v.any(&["WSMore", "WSLess"]) {
            let pct = self.v.text("WSPctPreFlood");
            if crate::common::truth(self.sh, &pct)? {
                return self
                    .refuse_text("ERROR: cannot specify -wsmore or -wsless and -wsthresh\n");
            }
        }
        if self.v.on("DoParallel") && self.v.words("hemilist").len() == 1 {
            return self.refuse_text("ERROR: cannot use -parallel with a single hemi\n");
        }
        if self.v.on("UseSynthSeg") && self.v.on("CblumFromSynthSeg") {
            return self.refuse_text("ERROR: cannot -synthseg and -cblum-from-synthseg\n");
        }
        if self.v.on("UseSynthSeg") && self.v.on("SynthSegForSurf") {
            return self.refuse_text("ERROR: cannot -synthseg and -synthseg-for-surf\n");
        }
        Ok(())
    }

    /// The subject, its folder, and what its flags and files exclude.
    fn check_subject(&mut self) -> Flow {
        if self.v.words("subjid").len() != 1 {
            return self.refuse_text("ERROR: must specify a subject id\n");
        }
        let subject = self.v.text("subjid");
        let Some(subjects) = self.sh.var("SUBJECTS_DIR") else {
            return self.refuse_text(
                "ERROR: environment variable SUBJECTS_DIR not set\n  this can be done by setting \
                 it in the shell before\n  executing recon-all or by using the -sd flag\n",
            );
        };
        if !self.sh.exists(&subjects) {
            return self.refuse(&format!("ERROR: SUBJECTS_DIR {subjects} does not exist."));
        }
        self.sh.pushd(&subjects, false)?;
        let subjects = self.sh.pwd();
        self.sh.env.set("SUBJECTS_DIR", subjects.as_str());
        self.sh.popd(false)?;
        let dir = format!("{subjects}/{subject}");
        self.v.one("subjdir", dir.as_str());
        for (name, below) in [
            ("mdir", "mri"),
            ("sdir", "surf"),
            ("ldir", "label"),
            ("tdir", "touch"),
        ] {
            self.v.one(name, format!("{dir}/{below}"));
        }
        let th3 = if self.v.on("TH3Flag") {
            "-th3"
        } else {
            "-no-th3"
        };
        self.v.one("TH3Opt", th3);
        self.check_conf2hires(&dir)?;
        let aseg = if self.v.on("SynthSegForSurf") {
            "synthseg.rca.mgz"
        } else {
            "aseg.presurf.mgz"
        };
        self.v.one("AsegForSurf", aseg);
        if self.sh.exists(&format!("{dir}/mri/rawavg.synthsr.mgz")) && !self.v.on("DoSynthSR") {
            return self.refuse(&format!(
                "ERROR: {dir}/mri/rawavg.synthsr.mgz exists but -synthsr not specified"
            ));
        }
        self.settle_networks()?;
        self.settle_atlas_steps();
        if self.v.on("DoCreateBaseSubj") && self.v.any(&["DoT2pial", "DoFLAIRpial"]) {
            return self.refuse_text(
                "ERROR: do not use T2 or FLAIR when creating the longitudinal base image.\n",
            );
        }
        self.check_longitudinal(&subjects, &subject)?;
        self.check_folder(&dir, &subject)
    }

    /// `-conf2hires` against the other high-resolution flags and against earlier runs.
    fn check_conf2hires(&mut self, dir: &str) -> Flow {
        if self.v.on("DoConf2Hires") {
            self.v.switch("DoPialSurfs", false);
            for (name, why) in [
                ("HiRes", "ERROR: cannot use -hires with -conf2hires\n"),
                ("ConformMin", "ERROR: cannot use -cm with -conf2hires\n"),
                (
                    "DoCreateBaseSubj",
                    "ERROR: do not use -conf2hires with -base (it is unneeded)\n",
                ),
            ] {
                if self.v.on(name) {
                    return self.refuse_text(why);
                }
            }
            return Ok(());
        }
        let mark = format!("{dir}/scripts/DoConf2Hires");
        if self.sh.exists(&mark) && self.v.any(&["DoPialSurfs", "DoT2pial", "DoFLAIRpial"]) {
            raw(
                self.sh,
                "ERROR: previous calls to recon-all included -conf2hires but this one does not.\n",
            );
            return self.refuse(&format!(
                "If you want to run without conf2hires, delete file {mark}"
            ));
        }
        Ok(())
    }

    /// `-topofit`, `-josareg`: the network steps in the place of others.
    fn settle_networks(&mut self) -> Flow {
        let level = self.v.text("TopoFitLevel");
        let Ok(level) = level.parse::<i64>() else {
            return self.sh.stop("if: Expression Syntax.");
        };
        if level >= 1 || self.v.on("JosaReg") {
            let deep = self.sh.var("FS_ALLOW_DEEP").unwrap_or_else(|| "0".into());
            self.sh.env.set("FS_ALLOW_DEEP", deep.as_str());
            if !crate::common::truth(self.sh, &deep)? {
                return self.refuse_text("ERROR: cannot use ML routines\n");
            }
        }
        if level >= 1 {
            if self.v.on("DoConf2Hires") {
                return self.refuse_text("ERROR: topofit not testd with conf2hires\n");
            }
            self.v.switches(
                &[
                    "DoFill",
                    "DoTessellate",
                    "DoSmooth1",
                    "DoInflate1",
                    "DoQSphere",
                    "DoFix",
                    "DoWhitePreAparc",
                    "DoWhiteSurfs",
                    "DoSmooth2",
                    "UseStopMaskSCM",
                    "DoPialSurfs",
                ],
                false,
            );
            if level >= 2 {
                self.v.switch("DoSphere", false);
            }
            self.v.one("IntensityBFS", "110");
        }
        if self.v.on("JosaReg") {
            self.v.switch("DoSurfReg", true);
        }
        if self.v.on("UseSamseg") && self.v.on("UseSynthSeg") {
            return self.refuse_text("ERROR: cannot specify -samseg AND -synthseg\n");
        }
        if self.v.on("xhemi") {
            self.v.switches(
                &[
                    "DoASegMerge",
                    "UseSynthStrip",
                    "UseSynthMorph",
                    "UseSynthSeg",
                    "CblumFromSynthSeg",
                    "SynthSegForSurf",
                    "FixVSinus",
                    "FixEntoWM",
                    "FixGA",
                    "FixMCADura",
                ],
                false,
            );
        }
        Ok(())
    }

    /// Which atlas steps run: with a segmentation network the atlas's labelling does not, with a
    /// registration network the atlas's registration does not.
    fn settle_atlas_steps(&mut self) {
        if self.v.on("DoCALabel") {
            self.v.switches(&["DoCCSeg", "DoASegMerge"], true);
        }
        if self.v.any(&["UseSamseg", "UseSynthSeg"]) {
            self.v.switches(&["DoCALabel", "DoSamsegReg"], false);
            self.v.switch("UseSynthMorph", true);
        }
        if self.v.on("UseSynthMorph") {
            self.v.switches(
                &["DoTalairach", "DoTalCheck", "DoCAReg", "DoSamsegReg"],
                false,
            );
        }
        if !self.v.on("EMRegStrip") {
            self.v
                .one("GCASkull", "RB_all_withskull_2019_10_22.talxfm.mni305.gca");
        }
        if !self.v.on("EMRegAseg") {
            self.v.one("GCA", "RB_all_2019_10_25.talxfm.mni305.gca");
        }
    }

    /// The names of the longitudinal stream: a time point, its base and the base's list.
    fn check_longitudinal(&mut self, subjects: &str, subject: &str) -> Flow {
        self.v.clear("longbasedir");
        let long = self.v.on("longitudinal");
        let samseg = self.v.on("LongSamseg");
        if !long || samseg {
            if long || samseg {
                let base = self.v.text("longbaseid");
                self.v.one("longbasedir", format!("{subjects}/{base}"));
            }
            if subject.contains(".long.") && !subject.contains("xhemi") {
                return self.refuse_text(&plain_quotes(CROSS_LONG_NAME));
            }
            return Ok(());
        }
        let tp = self.v.text("tpNid");
        let base = self.v.text("longbaseid");
        let base_dir = format!("{subjects}/{base}");
        self.v.one("longbasedir", base_dir.as_str());
        if tp.contains(".long.") {
            return self.refuse_text(&plain_quotes(LONG_NAME));
        }
        if !self.sh.exists(&format!("{subjects}/{tp}")) {
            raw(self.sh, "\n");
            self.sh
                .say(&format!("ERROR: Cross sectional tpNid: {subjects}/{tp}"));
            return self.refuse_text("       does not exist!\n\n");
        }
        if base.contains(".long.") {
            return self.refuse_text(&plain_quotes(LONG_BASE_NAME));
        }
        if !self.sh.exists(&base_dir) {
            self.sh
                .say(&format!("ERROR: cannot find base/template dir: {base_dir}"));
            return self.refuse_text("\n");
        }
        let list = format!("{base_dir}/{}", self.v.text("BaseSubjsListFname"));
        if !self.sh.exists(&list) {
            self.sh.say(&format!("ERROR: file {list} does not exist!"));
            return self.refuse_text("\n");
        }
        let names = words_of(self.sh, &list);
        if !names.contains(&tp) && !self.v.on("DoAddTp") {
            self.sh.say(&format!("ERROR: {tp} is not in {list}"));
            return self.refuse_text("\n");
        }
        if names.contains(&base) {
            raw(
                self.sh,
                "ERROR: Template/base ID cannot be the same as a time point ID\n",
            );
            self.sh.say(&format!("       (in {list})"));
            return self.refuse_text(
                "\n       Find more info at:\n       \
                 http://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing\n\n",
            );
        }
        Ok(())
    }

    /// The subject's folder: there for a subject without an input, not there with one.
    fn check_folder(&mut self, dir: &str, subject: &str) -> Flow {
        let is_base = self
            .sh
            .exists(&format!("{dir}/{}", self.v.text("BaseSubjsListFname")));
        let base = self.v.on("DoCreateBaseSubj");
        if !base && is_base {
            raw(
                self.sh,
                "\nERROR: It appears that this subject ID is an existing\n       base/template from \
                 longitudinal processing (-base):\n",
            );
            self.sh.say(&format!("       {subject}"));
            return self.refuse_text(
                "       If you are trying to re-run a -base template you\n       need to pass the \
                 -base and all -tp flags: \n\n       ' -base <templateid> -tp <tpNid> ... -all '\n\n       (Instead of -all you can pass other flags, such\n       as -autorecon2 \
                 -autorecon3 to run only parts.)\n",
            );
        }
        if base && self.sh.exists(dir) && !is_base {
            raw(
                self.sh,
                "\nERROR: It appears that the -base templateID that you passed:\n",
            );
            self.sh.say(&format!("       -base {subject}"));
            return self.refuse_text(
                "       is an existing regular (cross sectional) run!\n       Please make sure you \
                 pass a new name (not one of\n       the time points) for the template with \
                 -base.\n       For example, if you are trying to create a -base:\n\n       ' -base \
                 BertTemplate -tp Bert1 -tp Bert2 ... '\n\n",
            );
        }
        if base && self.v.words("BaseSubjsList").is_empty() {
            return self
                .refuse_text("ERROR: must specify subjects for base subject using -base-tp\n");
        }
        if !self.v.words("InputList").is_empty() {
            if self.sh.exists(dir) {
                return self.refuse_text(INPUT_AGAIN);
            }
            self.sh.mkdir_p(dir);
        } else if !base {
            if self.v.on("longitudinal") {
                self.sh.mkdir_p(dir);
            }
            if !self.sh.exists(dir) {
                return self.refuse(&format!("ERROR: cannot find {dir}"));
            }
            if !self.sh.dir_writable(dir) {
                return self.refuse(&format!("ERROR: you do not have write permission to {dir}"));
            }
        }
        Ok(())
    }

    /// `fs-check-version` and `fs-check-os`.
    fn check_versions(&mut self, versions_only: bool) -> Flow {
        let dir = self.v.text("subjdir");
        let base = self.v.on("DoCreateBaseSubj");
        if base && !self.sh.path(&dir).is_dir() {
            return Ok(());
        }
        let env = self.sh.env.clone();
        let here = self.sh.pwd();
        let file = make_temp_file(
            &mut self.sh.g,
            &env,
            Some(std::path::Path::new(&here)),
            &mut *self.sh.err,
            "",
        )
        .map_err(|e| e.status())?;
        let mut args = vec!["--s".to_owned()];
        args.extend_from_slice(self.v.words("subjid"));
        args.extend(["--o".to_owned(), file.clone()]);
        if versions_only {
            // FS-1815: the script checks a subject it does not have, and works in /tmp
            let how = if self.sh.reproduce() {
                "as in FreeSurfer"
            } else {
                "no subject is checked and nothing written (FreeSurfer checks the subject, stops without one, and writes its folders and logs into /tmp)"
            };
            self.sh
                .notice(&FS_1815, format!("recon-all: -onlyversions: {how}"));
            if !self.sh.reproduce() {
                self.sh.rm_f(&file);
                return Ok(());
            }
        }
        let mut cmd = vec![crate::fs_check_version::NAME.to_owned()];
        cmd.extend_from_slice(&args);
        self.sh.echo(&cmd);
        let (_, out) = self.run_here(crate::fs_check_version::NAME, &args);
        let _ = self.sh.out.write_all(&out);
        let answer = words_of(self.sh, &file).join(" ");
        self.sh.rm_f(&file);
        if !crate::common::truth(self.sh, &answer)? {
            raw(self.sh, "recon-all: version check failed\n");
            self.sh.echo(&cmd);
            return self.refuse_text("\n");
        }
        let check = ["--check".to_owned()];
        let (status, out) = self.run_here(crate::fs_check_os::NAME, &check);
        let _ = self.sh.out.write_all(&out);
        if status != 0 {
            let loud = ["--v".to_owned(), "--check".to_owned()];
            let (_, out) = self.run_here(crate::fs_check_os::NAME, &loud);
            let _ = self.sh.out.write_all(&out);
            return Err(1);
        }
        Ok(())
    }

    /// The installation and its atlases.
    fn check_atlases(&mut self) -> Flow {
        let home = self.sh.var("FREESURFER_HOME").unwrap_or_default();
        if !self.sh.exists(&home) {
            return self.refuse(&format!("ERROR: FREESURFER_HOME {home} does not exist."));
        }
        let gca = format!("{}/{}", self.v.text("GCADIR"), self.v.text("GCA"));
        if !self.sh.exists(&gca) {
            self.log("LF", &format!("ERROR: cannot find {gca}"));
            return Err(1);
        }
        let skull = format!("{}/{}", self.v.text("GCADIR"), self.v.text("GCASkull"));
        if !self.sh.exists(&skull) && self.v.any(&["DoSkullLTA", "DoSkullStrip"]) {
            self.log("LF", &format!("ERROR: cannot find {skull}"));
            return Err(1);
        }
        for hemi in self.v.words("hemilist").to_vec() {
            for (dir, file) in [("AvgCurvTifPath", "AvgCurvTif"), ("GCSDIR", "GCS")] {
                let f = format!("{}/{hemi}.{}", self.v.text(dir), self.v.text(file));
                if !self.sh.exists(&f) {
                    return self.refuse(&format!("ERROR: cannot find {f}."));
                }
            }
        }
        Ok(())
    }

    /// The expert options: the file of the command line or of an earlier run, kept in the subject's
    /// folder, and the subjects folder's own.
    fn expert_options(&mut self) -> Flow {
        let clean = self.v.on("XOptsClean");
        if self.v.on("XOptsUse") && clean {
            return self.refuse_text("ERROR: cannot specify both -xopts-clean and -xopts-use\n");
        }
        if self.v.on("IsMPRAGE") && self.v.on("IsWashuMPRAGE") {
            return self.refuse_text("ERROR: cannot specify both -mprage and -washu_mprage\n");
        }
        let dir = self.v.text("subjdir");
        if self.v.on("DoVersionsOnly") && !self.sh.reproduce() {
            self.v.clear("GlobXOptsFile");
            return Ok(());
        }
        self.sh.mkdir_p(&format!("{dir}/scripts"));
        let kept = format!("{dir}/scripts/expert-options");
        self.v.one("XOptsPreExist", kept.as_str());
        let given = self.v.words("XOptsFile").first().cloned();
        match (self.sh.exists(&kept), given) {
            // (the script asks for -xopts-use here, which is always on)
            (true, None) if clean => {
                self.sh.rm_f(&kept);
            }
            (true, None) => self.v.one("XOptsFile", kept),
            (true, Some(f)) => {
                if !self.v.on("XOptsOverwrite") {
                    raw(
                        self.sh,
                        "ERROR: there is a pre-existing expert options file and\nyou have \
                         specified an expert options file on the command-line.\nIf you want to use \
                         the file specified on the command-line,\nyou must run with \
                         -xopts-overwrite, or you may edit the \n",
                    );
                    return self.refuse(&format!(
                        "existing file {f} (and not use the -expert option)."
                    ));
                }
                self.sh.rm_f(&kept);
                if cp(self.sh, &f, &kept) != 0 {
                    return self.error_exit();
                }
            }
            (false, Some(f)) => {
                if cp(self.sh, &f, &kept) != 0 {
                    return self.error_exit();
                }
            }
            (false, None) => {}
        }
        let Some(subjects) = self.sh.var("SUBJECTS_DIR") else {
            self.v.clear("GlobXOptsFile");
            return Ok(());
        };
        let global = format!("{subjects}/global-expert-options.txt");
        if self.sh.exists(&global) {
            self.v.one("GlobXOptsFile", global.as_str());
            if fsr_checkxopts::check(self.sh, &global).is_err() {
                return self.error_exit();
            }
            cp(
                self.sh,
                &global,
                &format!("{dir}/scripts/global-expert-options.copy"),
            );
        } else {
            self.v.clear("GlobXOptsFile");
        }
        Ok(())
    }

    /// `-no-allow-filled-edit` after a run with the edits allowed.
    fn check_filled(&mut self) -> Flow {
        let allowed = self.sh.var("FS_ALLOW_FILLED_EDIT").unwrap_or_default();
        if !self.v.on("DoFill") || crate::common::truth(self.sh, &allowed)? {
            return Ok(());
        }
        let auto = format!("{}/mri/filled.auto.mgz", self.v.text("subjdir"));
        if !self.sh.exists(&auto) {
            return Ok(());
        }
        self.sh.say(&format!(
            "ERROR: {auto} exists but option is not turned on for this run"
        ));
        raw(
            self.sh,
            "This probably means that you ran with the option turned on at some point\nIf you do \
             not want to use this option, then delete the auto file with\n",
        );
        self.sh.say(&format!("  rm -f {auto}"));
        self.refuse_text(
            "  Note that if you have made edits to filled.mgz, they will be lost when you \
             re-run\nIf you want to run with this option, then add -allow-filled-edit or run\n  \
             setenv FS_ALLOW_FILLED_EDIT 1\n\n",
        )
    }

    /// The parameters that take each other's place (`-no-fix-...`, `-ants-n3`).
    fn settle_fixes(&mut self) -> Flow {
        for (no, off) in [
            ("NoFixMCADura", &["FixMCADura"][..]),
            ("NoFixVSinus", &["FixVSinus"]),
            ("NoFixEntoWM", &["FixEntoWM", "FixGA"]),
            ("NoFixGA", &["FixGA"]),
        ] {
            if self.v.on(no) {
                self.v.switches(off, false);
            }
        }
        if self.v.on("FixGA") && !self.v.on("FixEntoWM") {
            return self.refuse_text("ERROR: --fix-ento-wm is necessary with --fix-ga\n");
        }
        if self.v.on("SkipNuIntensityCor") {
            self.v.switch("DoNuIntensityCor", false);
        }
        if self.v.on("DoAntsN3") {
            self.v.switch("DoAntsN4", false);
        }
        Ok(())
    }
}

/// tcsh's `echo` keeps the backslash before a quote: the texts above hold it as the script writes it.
fn plain_quotes(text: &str) -> String {
    text.to_owned()
}
