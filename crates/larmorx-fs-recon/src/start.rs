// SPDX-License-Identifier: Apache-2.0
//! The checks before anything runs (`specs/recon-all.md` §3), the subject's folders, and what a call sets up before its first step.

use larmorx_core::defects::{FS_1809, FS_1810, FS_1811, FS_1820};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop, system as machine};

use crate::options::{Clean, Options};
use crate::programs::Programs;
use crate::records::{early_exit, threads};
use crate::stage::{Stage, Texts, To};
use crate::steps::Step;
use crate::system::{file, physical, real, uname, whole};
use crate::texts;
use crate::words::{Line, text, words};

/// What the checks leave: the run, ready for its first step.
pub(crate) fn start<'a>(
    p: &'a mut Process,
    programs: &'a dyn Programs,
    mut o: Options,
    args: &[Vec<u8>],
    home: Vec<u8>,
    parameters: [Option<Vec<u8>>; 2],
) -> Result<Stage<'a>, Stop> {
    let reproduce = p.mode().reproduce();
    files(p, &mut o)?;
    if o.t2pial && o.flairpial {
        p.put_out(b"Cannot specify both T2 and FLAIR for pial correction.\n");
        return Err(early_exit(p, o.subject.as_deref()));
    }
    if let Some(group) = o.group.clone() {
        let own = own_group();
        if own != group {
            p.put_out(&text![
                b"ERROR: current group (",
                own,
                b") does not equal specified group ",
                group,
                b"\n"
            ]);
            return Err(early_exit(p, o.subject.as_deref()));
        }
        p.note(
            &FS_1809,
            if reproduce {
                "the group's name is a flag"
            } else {
                "the run goes on"
            },
        );
        if reproduce {
            p.put_out(&text![
                b"ERROR: Flag ",
                group,
                b" unrecognized.\n",
                args.join(&b' '),
                b"\n"
            ]);
            return Err(early_exit(p, o.subject.as_deref()));
        }
    }
    if let Some(mask) = &o.umask {
        let good =
            !mask.is_empty() && mask.len() <= 4 && mask.iter().all(|c| (b'0'..b'8').contains(c));
        if !good {
            p.note(&FS_1820, if reproduce { "status 0" } else { "status 1" });
            p.put_err(b"umask: Improper mask.\n");
            return Err(Stop::Exit(i32::from(!reproduce)));
        }
    }
    let refuse = |p: &mut Process, text: &[u8]| {
        p.put_out(text);
        Err(Stop::Exit(1))
    };
    let Some(subject) = o.subject.clone().filter(|s| !s.is_empty()) else {
        return refuse(p, b"ERROR: must specify a subject id\n");
    };
    let folder = o
        .subjects
        .clone()
        .or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec));
    let Some(folder) = folder else {
        return refuse(
            p,
            b"ERROR: SUBJECTS_DIR is undefined.\n   It can be defined on the command-line\n",
        );
    };
    if !path_of(&folder).exists() {
        return refuse(
            p,
            &text![b"ERROR: SUBJECTS_DIR ", folder, b" does not exist.\n"],
        );
    }
    let subjects = real(&folder);
    let own = text![subjects, b"/", subject];
    conflicts(p, &o, &subjects, &subject)?;
    if !path_of(&own).exists()
        && o.inputs.is_empty()
        && o.base.is_none()
        && o.long.is_none()
        && o.long_samseg.is_none()
    {
        return refuse(p, &text![b"ERROR: cannot find ", own, b"\n"]);
    }
    if path_of(&own).exists() && !o.inputs.is_empty() && !o.force {
        return refuse(p, texts::AGAIN.as_bytes());
    }
    let mut env = p.env.clone();
    let count = threads(&o, p.env.get("FS_OMP_NUM_THREADS"));
    let itk = o.itk_threads.clone().unwrap_or_else(|| count.clone());
    let set = |env: &mut Environment, name: &str, value: &[u8]| env.set(name.as_bytes(), value);
    set(&mut env, "SUBJECTS_DIR", &subjects);
    set(&mut env, "FREESURFER_HOME", &home);
    set(&mut env, "FREESURFER", &home);
    set(&mut env, "OMP_NUM_THREADS", &count);
    set(&mut env, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS", &itk);
    for (name, value) in [
        ("USER", machine::effective_user()),
        ("HOST", machine::host_name()),
    ] {
        if let Some(value) = value.filter(|_| !env.is_set(name)) {
            env.set(name.as_bytes(), &value);
        }
    }
    let begun = p.now();
    let mut s = Stage {
        p,
        programs,
        o,
        subject,
        subjects,
        folder: own.clone(),
        own,
        home,
        texts: Texts::default(),
        env,
        experts: Vec::new(),
        threads: count,
        last: Vec::new(),
        begun,
        parameters,
        running: Vec::new(),
        later: std::cell::RefCell::default(),
    };
    let _ = std::fs::create_dir_all(path_of(&s.own));
    s.version()?;
    s.call()?;

    s.folders();
    s.first_lines(args)?;
    Ok(s)
}

/// `rca-config`: the texts of the parameters and of the arguments that are none, or the end where it refuses the call.
pub(crate) fn parameters(
    p: &mut Process,
    home: &[u8],
    args: &[Vec<u8>],
) -> Result<[Option<Vec<u8>>; 2], Stop> {
    let source = text![home, b"/etc/recon-config.yaml"];
    if !path_of(&source).exists() {
        let all: Vec<u8> = args.iter().flat_map(|a| text![a, b"\n"]).collect();
        return Ok([None, Some(all)]);
    }
    let names = ["config", "unknown"].map(|n| crate::temporary(p, n));
    let argv = [words![source, names.to_vec()], args.to_vec()].concat();
    let mut env = p.env.clone();
    env.set(b"FS_RECON_VERSION", &crate::records::version(home));
    let (_, said, status) = crate::script(&env, p.mode(), "rca-config", &argv);
    let texts = names.map(|n| {
        let text = std::fs::read(path_of(&n)).ok();
        let _ = std::fs::remove_file(path_of(&n));
        text
    });
    if status != 0 {
        p.put_err(&said);
        p.put_out(b"ERROR: could not configure recon-all parameters\n");
        return Err(Stop::Exit(1));
    }
    Ok(texts)
}

/// The files that the call names, by their whole names.
fn files(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let subject = o.subject.clone();
    let mut named: Vec<(&mut Vec<u8>, bool)> = o.inputs.iter_mut().map(|n| (n, true)).collect();
    named.extend(
        [
            &mut o.t2,
            &mut o.flair,
            &mut o.xmask,
            &mut o.emreg_mask,
            &mut o.expert,
            &mut o.twm,
        ]
        .into_iter()
        .flatten()
        .map(|n| (n, false)),
    );
    for (name, image) in named {
        let place = path_of(name);
        if !place.exists() {
            p.put_out(&text![b"ERROR: cannot find ", name, b"\n"]);
            return Err(early_exit(p, subject.as_deref()));
        }
        if image && place.is_dir() {
            p.put_out(texts::FOLDER.as_bytes());
            return Err(early_exit(p, subject.as_deref()));
        }
        *name = physical(name);
    }
    if let Some(name) = &mut o.notify {
        *name = physical(name);
    }
    if o.hires {
        p.put_out(b"INFO: hi-res volumes are conformed to the min voxel size\n");
    } else if o.least {
        p.put_out(b"INFO: all volumes are conformed to the min voxel size\n");
    }
    Ok(())
}

/// The flags that exclude each other, and the rules of the longitudinal stream.
fn conflicts(p: &mut Process, o: &Options, subjects: &[u8], subject: &[u8]) -> Result<(), Stop> {
    let mut refuse = |text: &[u8]| {
        p.put_out(text);
        Err(Stop::Exit(1))
    };
    let within = |name: &[u8]| text![subjects, b"/", name];
    let there = |name: &[u8]| path_of(name).exists();
    if o.conf2hires {
        if o.hires {
            return refuse(b"ERROR: cannot use -hires with -conf2hires\n");
        }
        if o.least {
            return refuse(b"ERROR: cannot use -cm with -conf2hires\n");
        }
        if o.base.is_some() {
            return refuse(b"ERROR: cannot use -base with -conf2hires\n");
        }
    }
    let g = &o.given;
    if g.topofit.is_some() || g.josa {
        return refuse(b"ERROR: cannot use ML routines\n");
    }
    if g.samseg && g.synthseg {
        return refuse(b"ERROR: cannot specify -samseg AND -synthseg\n");
    }
    if let Some((point, base)) = &o.long {
        let (point_folder, base_folder) = (within(point), within(base));
        if !there(&point_folder) {
            return refuse(&text![
                b"\nERROR: Cross sectional tpNid: ",
                point_folder,
                b"\n       does not exist!\n\n"
            ]);
        }
        if !there(&base_folder) {
            return refuse(&text![
                b"ERROR: cannot find base/template dir: ",
                base_folder,
                b"\n\n"
            ]);
        }
        let list = text![base_folder, b"/base-tps"];
        let names = std::fs::read(path_of(&list)).unwrap_or_default();
        if !o.add_point && !names.split(|&c| c == b'\n').any(|l| l == &point[..]) {
            return refuse(&text![b"ERROR: ", point, b" is not in ", list, b"\n\n"]);
        }
    } else if subject.windows(6).any(|w| w == b".long.") {
        return refuse(texts::LONG_NAME.as_bytes());
    }
    let is_base = there(&text![within(subject), b"/base-tps"]);
    if let Some(base) = &o.base {
        if there(&within(base)) && !is_base {
            return refuse(&texts::is_subject(base));
        }
        if o.base_points.is_empty() {
            return refuse(b"ERROR: must specify subjects for base subject using -base-tp\n");
        }
        if o.t2.is_some() || o.flair.is_some() || o.t2pial || o.flairpial {
            return refuse(
                b"ERROR: do not use T2 or FLAIR when creating the longitudinal base image.\n",
            );
        }
    } else if is_base && o.long_samseg.is_none() {
        return refuse(&texts::is_base(subject));
    }
    Ok(())
}

impl Stage<'_> {
    fn refused(&mut self, text: impl AsRef<[u8]>) -> Stop {
        self.p.put_out(&text![text, b"\n"]);
        Stop::Exit(1)
    }

    /// `fs-check-version`: whether this version may work on the subject, its words printed.
    fn version(&mut self) -> Result<(), Stop> {
        if !self.o.check_version || self.o.base.is_some() && !path_of(&self.at("scripts")).exists()
        {
            return Ok(());
        }
        let answer = crate::temporary(self.p, "answer");
        let argv = words![["--s"], &self.subject, "--o", &answer];
        self.p
            .put_out(&text![b"fs-check-version ", argv.join(&b' '), b"\n"]);
        let (text, status) = self.ask("fs-check-version", &argv);
        self.p.put_out(&text);
        let may = std::fs::read(path_of(&answer)).unwrap_or_default();
        let _ = std::fs::remove_file(path_of(&answer));
        if status != 0 || may.first() != Some(&b'1') {
            return Err(self.refused("ERROR: version check failed"));
        }
        Ok(())
    }

    /// The checks of the call itself.
    fn call(&mut self) -> Result<(), Stop> {
        let reproduce = self.mode().reproduce();
        let g = self.o.given.clone();
        self.atlases()?;
        if self.o.experts.cleaned {
            self.p.note(
                &FS_1811,
                if reproduce {
                    "refused"
                } else {
                    "the kept options are removed"
                },
            );
            if reproduce {
                return Err(self.refused("ERROR: cannot specify both -xopts-clean and -xopts-use"));
            }
        }
        if g.fix_ga && !g.fix_ento {
            return Err(self.refused("ERROR: --fix-ento-wm is necessary with --fix-ga"));
        }
        let w = &self.o.watershed;
        if w.less && w.more {
            return Err(self.refused("ERROR: cannot specify both -wsmore and -wsless"));
        }
        if (w.less || w.more) && w.threshold.is_some() {
            return Err(self.refused("ERROR: cannot specify -wsmore or -wsless and -wsthresh"));
        }
        if self.o.washu && self.o.mprage {
            self.p.note(
                &FS_1810,
                if reproduce {
                    "refused"
                } else {
                    "-washu_mprage takes the place of -mprage"
                },
            );
            if reproduce {
                return Err(self.refused("ERROR: cannot specify both -mprage and -washu_mprage"));
            }
            self.o.mprage = false;
        }
        if self.o.steps.is_empty() && !self.asks_more() {
            return Err(self.refused(texts::NOTHING.trim_end()));
        }
        if self.o.parallel && self.o.one_side().is_some() {
            return Err(self.refused("ERROR: cannot use -parallel with a single hemi"));
        }
        if g.synthseg && g.cblum {
            return Err(self.refused("ERROR: cannot -synthseg and -cblum-from-synthseg"));
        }
        if g.synthseg && g.synthseg_surf {
            return Err(self.refused("ERROR: cannot -synthseg and -synthseg-for-surf"));
        }
        self.implied();
        Ok(())
    }

    /// What a call asks for that is no step.
    fn asks_more(&self) -> bool {
        let o = &self.o;
        let files =
            !o.inputs.is_empty() || o.t2.is_some() || o.flair.is_some() || o.xmask.is_some();
        files
            || o.t2pial
            || o.flairpial
            || o.conf2hires
            || o.parallel
            || o.surface_volume
            || o.clean
                .iter()
                .any(|c| !matches!(c, Clean::Lta | Clean::FinalSurfs | Clean::T2 | Clean::Flair))
            || o.super_clean
            || o.show_edits
            || o.versions_only
            || o.long.is_some()
            || o.long_samseg.is_some()
    }

    /// Steps that other flags turn on and off.
    fn implied(&mut self) {
        let g = self.o.given.clone();
        let steps = &mut self.o.steps;
        if steps.has(Step::CaLabel) {
            steps.put(Step::CcSeg, true);
        }
        if steps.has(Step::CcSeg) {
            steps.put(Step::AsegMerge, true);
        }
        if g.samseg || g.synthseg {
            [Step::Talairach, Step::TalCheck, Step::CaReg, Step::CaLabel]
                .into_iter()
                .for_each(|s| steps.put(s, false));
        }
        if g.synthmorph {
            [Step::Talairach, Step::TalCheck, Step::CaReg]
                .into_iter()
                .for_each(|s| steps.put(s, false));
        }
        if g.stop_mask {
            steps.put(Step::StopMask, true);
        }
        if g.skip_nu {
            steps.put(Step::NuCorrect, false);
        }
        if self.o.conf2hires {
            steps.put(Step::White, false);
            steps.put(Step::Pial, false);
        }
    }

    /// The atlases of the call must be there.
    fn atlases(&mut self) -> Result<(), Stop> {
        for name in [self.gca(), self.gca_skull()] {
            if !path_of(&name).exists() {
                return Err(self.refused(text![b"ERROR: cannot find ", name]));
            }
        }
        for h in ["lh", "rh"] {
            let name = self.gcs(h);
            if !path_of(&name).exists() {
                return Err(self.refused(text![b"ERROR: cannot find ", name, b"."]));
            }
        }
        Ok(())
    }

    /// A subject's folders, and the records that stand before the run.
    fn folders(&mut self) {
        for name in [
            "scripts",
            "mri",
            "mri/orig",
            "mri/transforms",
            "mri/transforms/bak",
            "surf",
            "label",
            "stats",
            "touch",
            "tmp",
            "trash",
        ] {
            let _ = std::fs::create_dir_all(path_of(&self.at(name)));
        }
    }

    fn first_lines(&mut self, args: &[Vec<u8>]) -> Result<(), Stop> {
        let build = text![crate::records::build(&self.home), b"\n"];
        let _ = std::fs::write(
            path_of(&self.at("scripts/lastcall.build-stamp.txt")),
            &build,
        );
        let _ = std::fs::write(path_of(&self.at("scripts/patchdir.txt")), b"\n");
        self.parameters_kept();
        let before = crate::system::listed(self.p, &self.at("scripts/recon-all.log"));
        self.p.put_out(&text![
            b"INFO: SUBJECTS_DIR is ",
            self.subjects,
            b"\nActual FREESURFER_HOME ",
            self.home,
            b"\n"
        ]);
        if let Some(line) = before {
            self.p.put_out(&text![line, b"\n"]);
        }
        if self.o.super_clean {
            self.super_clean();
            self.folders();
            self.parameters_kept();
        }
        self.p
            .put_out(&text![uname(), b"\n", file("/etc/os-release")]);
        self.open();
        self.begin(args);
        let now = self.now();
        self.put(
            To::COMMANDS,
            &text![
                b"\n\n#---------------------------------\n# New invocation of recon-all ",
                now,
                b" \n"
            ],
        );
        self.running()?;
        self.open_status();
        for name in ["scripts/recon-all.error", "scripts/recon-all.done"] {
            let _ = std::fs::remove_file(path_of(&self.at(name)));
        }
        self.experts()?;
        self.wait()?;
        if self.o.dry {
            self.say(To::BOTH, texts::DRY.trim_end());
        }
        self.points();
        self.inferior()
    }

    /// The parameters' record, and the arguments that are none.
    fn parameters_kept(&mut self) {
        for (name, text) in ["scripts/recon-config.yaml", "scripts/unknown-args.txt"]
            .into_iter()
            .zip(self.parameters.clone())
        {
            if let Some(text) = text {
                let _ = std::fs::write(path_of(&self.at(name)), text);
            }
        }
    }

    /// The files of expert options: the subjects' folder's, the call's, kept for later runs.
    fn experts(&mut self) -> Result<(), Stop> {
        let kept = self.at("scripts/expert-options");
        let there = path_of(&kept).exists();
        if self.o.experts.cleaned {
            let _ = std::fs::remove_file(path_of(&kept));
        }
        if let Some(given) = self.o.expert.clone() {
            if there && !self.o.experts.overwritten && !self.o.experts.cleaned {
                return Err(self.refused(text![
                    b"ERROR: expert options file ",
                    kept,
                    b" already exists, but no -xopts-* flag"
                ]));
            }
            let text = std::fs::read(path_of(&given)).unwrap_or_default();
            let _ = std::fs::write(path_of(&kept), text);
        }
        let global = text![self.subjects, b"/global-expert-options.txt"];
        for name in [global, kept] {
            if path_of(&name).exists() {
                self.experts.push(name);
            }
        }
        Ok(())
    }

    /// `-waitfor`: another run's file, looked for once a minute.
    fn wait(&mut self) -> Result<(), Stop> {
        let every = To::BOTH.and(To::STATUS);
        for name in self.o.wait_for.clone() {
            let name = physical(&name);
            self.say(every, text![b"Waiting for ", name]);
            self.say(every, "  WaitSleep 1m");
            self.say(every, "  nWaitsMax 1000");
            let mut waits = 0;
            while !path_of(&name).exists() {
                waits += 1;
                if waits > 1000 {
                    return Err(self.refuse("ERROR: timed out waiting for file"));
                }
                std::thread::sleep(std::time::Duration::from_secs(60));
            }
            let now = self.now();
            self.say(every, text![b"Finished Waiting ", now]);
        }
        Ok(())
    }

    /// The points in the white matter below the hippocampus (`-twm`), kept in the subject's folder.
    fn inferior(&mut self) -> Result<(), Stop> {
        let Some(from) = self.o.twm.clone() else {
            return Ok(());
        };
        let (folder, to) = (self.at("tmp"), self.at("tmp/twm.dat"));
        self.put(To::ALL, &text![b"\n mkdir -p ", folder, b"\n"]);
        self.show(&words!["cp", "-vf", &from, &to]);
        match self.copy(&from, &to) {
            Ok(()) => self.say(To::BOTH, text![b"'", from, b"' -> '", to, b"'"]),
            Err(text) => {
                self.put(To::BOTH, &text);
                return Err(self.failed());
            }
        }
        Ok(())
    }

    /// The seed points and the wide field of view, kept for later runs.
    fn points(&mut self) {
        for (k, (file, name)) in [
            ("pons", "Pons"),
            ("cc", "CC"),
            ("lh", "LH"),
            ("rh", "RH"),
            ("ws", "watershed"),
        ]
        .into_iter()
        .enumerate()
        {
            let watershed = self.o.watershed.seeds.last().cloned();
            if let Some(point) = self.o.seeds.get(k).cloned().unwrap_or(watershed) {
                let file = self.at(&format!("scripts/seed-{file}.crs.man.dat"));
                let _ = std::fs::write(
                    path_of(&file),
                    text![
                        b"# Manually specified seed CRS for ",
                        name,
                        b"\n",
                        point.join(&b' '),
                        b"\n"
                    ],
                );
            }
        }
        if self.o.cw256 {
            let _ = std::fs::write(path_of(&self.at("tmp/cw256")), b"");
            self.say(
                To::BOTH,
                "-cw256 option is now persistent (remove with -clean-cw256)",
            );
        }
    }

    // ------------------------------------------------------------------ the atlases' names

    fn average(&self, folder: &Option<Vec<u8>>, name: &[u8]) -> Vec<u8> {
        let folder = folder
            .clone()
            .unwrap_or_else(|| text![self.home, b"/average"]);
        let folder = if whole(&folder) {
            folder
        } else {
            physical(&folder)
        };
        text![folder, b"/", name]
    }

    /// The atlas of the whole brain (another one where the Talairach transform takes the registration's place).
    pub fn gca(&self) -> Vec<u8> {
        let usual: &[u8] = if self.o.emreg_aseg {
            b"RB_all_2020-01-02.gca"
        } else {
            b"RB_all_2019_10_25.talxfm.mni305.gca"
        };
        self.average(
            &self.o.atlas_folder,
            self.o.given.gca.as_deref().unwrap_or(usual),
        )
    }

    /// The atlas with the skull.
    pub fn gca_skull(&self) -> Vec<u8> {
        let usual: &[u8] = if self.o.emreg_strip {
            b"RB_all_withskull_2020_01_02.gca"
        } else {
            b"RB_all_withskull_2019_10_22.talxfm.mni305.gca"
        };
        self.average(
            &self.o.atlas_folder,
            self.o.given.gca_skull.as_deref().unwrap_or(usual),
        )
    }

    /// The first atlas of the cortex's regions.
    pub fn gcs(&self, side: &str) -> Vec<u8> {
        let name = self
            .o
            .cortex_atlas
            .clone()
            .unwrap_or_else(|| b"DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs".to_vec());
        self.average(&self.o.cortex_folder, &text![side, b".", name])
    }
}

/// The name of this process's group.
fn own_group() -> Vec<u8> {
    let status = file("/proc/self/status");
    let status = String::from_utf8_lossy(&status);
    let id = status
        .lines()
        .find_map(|l| l.strip_prefix("Gid:"))
        .and_then(|l| l.split_whitespace().nth(1).map(str::to_owned));
    let table = file("/etc/group");
    let table = String::from_utf8_lossy(&table);
    let named = table.lines().find_map(|l| {
        let mut parts = l.split(':');
        let name = parts.next()?;
        (parts.nth(1).map(str::to_owned) == id).then(|| name.as_bytes().to_vec())
    });
    named
        .or_else(|| id.map(String::into_bytes))
        .unwrap_or_default()
}

/// What `-clean` moves for each kind.
pub(crate) fn cleaned(kind: Clean) -> &'static [&'static str] {
    match kind {
        Clean::Seeds => &["scripts/seed-*.crs.man.dat"],
        Clean::Cw256 => &["tmp/cw256"],
        Clean::Talairach => &["mri/transforms/talairach.xfm", "mri/orig_nu.mgz"],
        Clean::Lta => &["mri/transforms/*.lta"],
        Clean::PreFlood => &[
            "mri/optimal_preflood_height",
            "mri/optimal_skullstrip_invol",
        ],
        Clean::BrainMask => &["mri/brainmask.mgz"],
        Clean::Aseg => &[
            "mri/aseg.mgz",
            "mri/aseg.presurf.mgz",
            "mri/aseg.manedit.mgz",
        ],
        Clean::ControlPoints => &["tmp/control.dat"],
        Clean::WhiteMatter => &["mri/wm.mgz", "mri/wm.seg.mgz"],
        Clean::FinalSurfs => &["mri/brain.finalsurfs.manedit.mgz"],
        Clean::T2 => &["mri/T2.mgz"],
        Clean::Flair => &["mri/FLAIR.mgz"],
        Clean::Experts => &["scripts/expert-options"],
        Clean::Filled => &["mri/filled.mgz"],
        Clean::Inferior => &["tmp/twm.dat"],
    }
}

#[allow(dead_code)]
type Unused = Line;
