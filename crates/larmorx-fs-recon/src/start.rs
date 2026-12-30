// SPDX-License-Identifier: Apache-2.0
//! The checks before anything runs (`specs/recon-all.md` §3), the subject's folders, and what a call sets up before its first step.

use larmorx_core::defects::{
    FS_1809, FS_1810, FS_1811, FS_1812, FS_1813, FS_1815, FS_1820, FS_2450, FS_2452,
};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop, system as machine};

use crate::options::{Clean, Options};
use crate::programs::Programs;
use crate::records::{early_exit, threads};
use crate::stage::{Stage, Texts, To};
use crate::steps::Step;
use crate::system::{file, physical, real, uname, whole};
use crate::texts;
use crate::words::{text, words};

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
    let subjects = o
        .subjects
        .clone()
        .or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec))
        .unwrap_or_default();
    if o.t2pial && o.flairpial {
        p.put_out(b"Cannot specify both T2 and FLAIR for pial correction.\n");
        return Err(early_exit(p, o.subject.as_deref(), Some(&subjects)));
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
            return Err(early_exit(p, o.subject.as_deref(), None));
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
            return Err(early_exit(p, o.subject.as_deref(), None));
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
    if o.subjects.is_some() && !p.env.is_set("SUBJECTS_DIR") {
        let told = if reproduce {
            "the shell's end"
        } else {
            "-sd's folder"
        };
        p.note(&FS_1812, told);
        if reproduce {
            p.put_err(b"SUBJECTS_DIR: Undefined variable.\n");
            return Err(Stop::Exit(1));
        }
    }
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
    no_dots(p, &o, &subject)?;
    let subjects = real(&folder);
    let mut own = text![subjects, b"/", subject];
    if subject == b"." || subject == b".." {
        own = real(&own);
    }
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
    if env.get("FS_GII") == Some(b".gii") {
        o.given.gii = true;
    }
    if o.given.gii {
        set(&mut env, "FS_GII", b".gii");
    }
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
        engine: crate::engine::Engine::default(),
        theirs: std::cell::RefCell::default(),
        threads: count,
        // (the last program whose version was asked for, FS-1829)
        last: if reproduce {
            b"tkregister2_cmdl".to_vec()
        } else {
            Vec::new()
        },
        begun,
        parameters,
        running: Vec::new(),
        later: std::cell::RefCell::default(),
    };
    s.programs_there()?;
    let _ = std::fs::create_dir_all(path_of(&s.own));
    s.version()?;
    s.call()?;

    s.first_lines(args)?;
    Ok(s)
}

const NETWORKS: [(&str, &str); 13] = [
    ("-synthstrip", "mri_synthstrip"),
    ("-synthseg", "mri_synthseg"),
    ("-cblum-from-synthseg", "mri_synthseg"),
    ("-synthseg-for-surf", "mri_synthseg"),
    ("-synthsr", "mri_synthsr"),
    ("-synthmorph", "fs-synthmorph-reg"),
    ("-samseg", "samseg"),
    ("-samseg-reg", "run_samseg"),
    ("-topofit", "topofit"),
    ("-josareg", "mris_register_josa"),
    ("-fix-ento-wm", "mri_entowm_seg"),
    ("-fix-mca-dura", "mri_mcadura_seg"),
    ("-fix-vsinus", "mri_vsinus_seg"),
];
const WHERE: &str = "FreeSurfer's networks run with larmorx's exact replica (--implementation replica, the package larmorx-freesurfer), which looks for them in your own FreeSurfer";

/// One of FreeSurfer 8's networks among the flags.
pub(crate) fn lacking_network(args: &[Vec<u8>]) -> Option<String> {
    if let Some((flag, program)) = NETWORKS
        .iter()
        .find(|(f, _)| args.iter().any(|a| a == f.as_bytes()))
    {
        return Some(format!(
            "recon-all {flag}: larmorx has no clean room of {program} yet. {WHERE}"
        ));
    }
    None
}

/// What a call asks for that larmorx has no clean room of: FreeSurfer 8's own stream, which is what recon-all runs without `-no-v8`, and its
/// neural networks one by one.
pub(crate) fn lacking(p: &Process, args: &[Vec<u8>]) -> Option<String> {
    let last = |words: [&[u8]; 2]| args.iter().rposition(|a| words.contains(&&a[..]));
    let (new, old) = (last([b"-v8", b"--v8"]), last([b"-no-v8", b"--no-v8"]));
    let stream = match (new, old) {
        (None, None) => p.env.get("FS_V8_XOPTS") != Some(b"0"),
        (new, old) => new > old,
    };
    if stream {
        return Some(format!(
            "recon-all runs FreeSurfer 8's own stream unless -no-v8 is given, and larmorx has no clean room of its neural networks yet: add -no-v8 for the classic stream. {WHERE}"
        ));
    }
    if let Some(text) = lacking_network(args) {
        return Some(text);
    }
    if args.iter().any(|a| a == b"-sbatch") && !args.iter().any(|a| a == b"-no-sbatch") {
        return Some("recon-all -sbatch: larmorx submits no jobs: put the call without -sbatch into a job script of your own".to_owned());
    }
    let restart = args.iter().any(|a| a == b"-restart");
    restart.then(|| "recon-all -restart, a flag of FreeSurfer's developers, is not there: without it a call goes on where the last one stopped (-autorecon2, -autorecon3, single steps)".to_owned())
}

/// The options that the subjects' folder gives every call: the `recon-all` line of its `global-expert-options.txt`.
pub(crate) fn given_by_folder(p: &mut Process, args: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let named = args
        .iter()
        .rposition(|a| a == b"-sd")
        .and_then(|k| args.get(k + 1))
        .cloned();
    let usual = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    let file = |folder: &Option<Vec<u8>>| {
        folder
            .as_ref()
            .map(|f| text![f, b"/global-expert-options.txt"])
            .filter(|n| path_of(n).exists())
    };
    let options = |p: &Process, name: Option<Vec<u8>>| {
        name.map_or_else(Vec::new, |n| {
            let argv = words!["recon-all", n];
            let (said, _, _) = crate::script(&p.env, p.mode(), "fsr-getxopts", &argv);
            crate::words::split(&said)
        })
    };
    let first = options(p, file(&usual));
    if named.is_none() || named == usual {
        return first;
    }
    let own = options(p, file(&named));
    if own == first {
        return own;
    }
    let reproduce = p.mode().reproduce();
    let told = if reproduce {
        "SUBJECTS_DIR's file"
    } else {
        "the file of -sd's folder"
    };
    p.note(&FS_1813, told);
    if reproduce { first } else { own }
}

/// `-onlyversions` prints the versions and writes nothing; FreeSurfer's makes a subject's files, so it needs one.
pub(crate) fn versions_only(p: &mut Process, home: &[u8], args: &[Vec<u8>]) -> bool {
    if !args.iter().any(|a| a == b"-onlyversions") {
        return false;
    }
    let reproduce = p.mode().reproduce();
    let told = if reproduce {
        "a subject's files made"
    } else {
        "nothing written"
    };
    p.note(&FS_1815, told);
    if reproduce {
        return false;
    }
    p.put_out(&text![crate::records::version(home), b"\n"]);
    true
}

/// `-skip-done`: the subject's folder where it is finished already.
pub(crate) fn done_already(p: &Process, args: &[Vec<u8>]) -> Option<Vec<u8>> {
    args.iter().find(|a| *a == b"-skip-done")?;
    let after = |flags: &[&[u8]]| {
        args.iter()
            .rposition(|a| flags.contains(&&a[..]))
            .and_then(|k| args.get(k + 1))
            .cloned()
    };
    let subject = after(&[b"-s", b"-sid", b"-subjid", b"-subject"])?;
    let subjects = after(&[b"-sd"]).or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec))?;
    let folder = text![subjects, b"/", crate::system::last_part(&subject)];
    let there = |n: &str| path_of(&text![folder, b"/scripts/recon-all.", n]).exists();
    (there("done") && !there("error")).then_some(folder)
}

/// FreeSurfer's folder: `FREESURFER_HOME`; where that is not set, the files that a run reads from larmorx's data cache, laid out as FreeSurfer's own
/// and, with `fetch`, brought there first. With `reproduce` nothing is looked for: FreeSurfer's script then has no folder either.
pub(crate) fn home(p: &mut Process, home: Vec<u8>, fetch: bool) -> Result<Vec<u8>, String> {
    use larmorx_core::assets;
    if !home.is_empty() || p.mode().reproduce() {
        return Ok(home);
    }
    let own = p.env.clone();
    let env = |n: &str| own.non_empty(n).map(|v| path_of(v).into_os_string());
    let mut say = |line: &str| p.put_err(&text![b"larmorx: ", line, b"\n"]);
    let found = if fetch {
        assets::freesurfer_home(&[], &env, &mut say).map_err(|missing| missing.to_string())?
    } else {
        let set = assets::table::FREESURFER_TALAIRACH;
        let folder = assets::Service::new(&env, &mut say).folder_of(&set);
        folder.map_err(|e| e.to_string())?
    };
    let found = larmorx_fs_core::env::os_bytes(found.as_os_str());
    p.env.set(b"FREESURFER_HOME", &found);
    Ok(found)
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

/// The parameters of `recon-config.yaml` (`specs/recon-all-steps.md` §3): the key, its flag, and the value that FreeSurfer 8.2.0 installs.
const KEYS: [(&str, &str, &str); 37] = [
    ("GCA", "-gca", "RB_all_2020-01-02.gca"),
    ("GCASkull", "-gca-skull", "RB_all_withskull_2020_01_02.gca"),
    ("DoAntsN3", "-ants-n3", "False"),
    ("SkipNuIntensityCor", "-skip-nu-intensity-cor", "False"),
    ("DoAntsN4", "-no-ants-n4", "True"),
    ("DoAntsDenoising", "-no-ants-denoise", "True"),
    ("DoRemesh", "-no-remesh", "True"),
    ("DoDecimation", "-decimate", "False"),
    ("DecimationFaceArea", "-decimation-area", "0.5"),
    ("RipWMSA", "-rip-wmsa", "False"),
    ("RipLesion", "-rip-lesion", "False"),
    ("CBVfindFirstPeakD1", "-first-peak-d1", "False"),
    ("DefectsCortex", "-no-defects-cortex", "True"),
    ("UseSamseg", "-samseg", "False"),
    ("UseSynthSeg", "-synthseg", "False"),
    ("CblumFromSynthSeg", "-cblum-from-synthseg", "False"),
    ("SynthSegForSurf", "-synthseg-for-surf", "False"),
    ("DoSynthSR", "-synthsr", "False"),
    ("UseSynthMorph", "-synthmorph", "False"),
    ("TopoFitLevel", "-topofit", "0"),
    ("JosaReg", "-josareg", "0"),
    ("UseGPU", "-gpu", "0"),
    ("SynthStrip", "-synthstrip", "False"),
    ("LongTransferBaseBFS", "-transfer-base-bfs", "False"),
    ("UseStopMaskSCM", "-stopmask-scm", "False"),
    ("FixEntoWM", "-fix-ento-wm", "False"),
    ("NoFixEntoWM", "-no-fix-ento-wm", "False"),
    ("FixGA", "-fix-ga", "False"),
    ("NoFixGA", "-no-fix-ga", "False"),
    ("FixACJ", "-fix-acj", "False"),
    ("NoFixACJ", "-no-fix-acj", "False"),
    ("FixMCADura", "-fix-mca-dura", "False"),
    ("NoFixMCADura", "-no-fix-mca-dura", "False"),
    ("FixVSinus", "-fix-vsinus", "False"),
    ("NoFixVSinus", "-no-fix-vsinus", "False"),
    ("SkipDone", "-skip-done", "False"),
    ("UseGifti", "-gii", "False"),
];

/// What an installation's own `recon-config.yaml` asks for beside FreeSurfer's: the flags that say the same, to be read before the call's.
pub(crate) fn given_by_site(p: &Process, home: &[u8]) -> Vec<Vec<u8>> {
    let file = text![home, b"/etc/recon-config.yaml"];
    if !path_of(&file).exists() {
        return Vec::new();
    }
    let (said, _, _) = crate::script(&p.env, p.mode(), "rca-config2csh", &[file]);
    let mut flags = Vec::new();
    for line in said.split(|&c| c == b'\n') {
        let line = String::from_utf8_lossy(line);
        let Some((name, value)) = line
            .trim()
            .strip_prefix("set ")
            .and_then(|l| l.split_once('='))
        else {
            continue;
        };
        let value = value
            .trim()
            .trim_matches(|c| c == '"' || c == '\'' || c == ';');
        let Some((_, flag, usual)) = KEYS.iter().find(|(k, ..)| *k == name.trim()) else {
            continue;
        };
        let on = |v: &str| match v {
            "True" | "true" | "1" => Some(true),
            "False" | "false" | "0" => Some(false),
            _ => None,
        };
        let valued = ["-gca", "-gca-skull", "-decimation-area", "-topofit"].contains(flag);
        let same = if valued {
            value == *usual
        } else {
            on(value) == on(usual)
        };
        if same || value.is_empty() {
            continue;
        }
        flags.push(flag.as_bytes().to_vec());
        if valued {
            flags.push(value.as_bytes().to_vec());
        }
    }
    flags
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
        ]
        .into_iter()
        .flatten()
        .map(|n| (n, false)),
    );
    for (name, image) in named {
        let place = path_of(name);
        if !place.exists() {
            p.put_out(&text![b"ERROR: cannot find ", name, b"\n"]);
            return Err(early_exit(p, subject.as_deref(), None));
        }
        if image && place.is_dir() {
            p.put_out(texts::FOLDER.as_bytes());
            return Err(early_exit(p, subject.as_deref(), None));
        }
        *name = physical(name);
    }
    if let Some(name) = o.twm.clone() {
        if !path_of(&name).exists() {
            p.put_out(&text![b"ERROR: cannot find ", name, b"\n"]);
            return Err(early_exit(p, subject.as_deref(), None));
        }
        if !whole(&name) {
            let reproduce = p.mode().reproduce();
            let told = if reproduce {
                "looked for from the subject's folder"
            } else {
                "from the folder of the call"
            };
            p.note(&FS_2452, told);
        }
        if !p.mode().reproduce() {
            o.twm = Some(physical(&name));
        }
    }
    if let Some(name) = &mut o.notify {
        *name = physical(name);
    }

    Ok(())
}

/// `.` and `..` for a subject are the folder of the subjects itself and the one above it: FreeSurfer's script makes `mri`, `surf`, `scripts` ...
/// there (FS-2450); refused.
fn no_dots(p: &mut Process, o: &Options, subject: &[u8]) -> Result<(), Stop> {
    let long = o.long.iter().flat_map(|(point, base)| [point, base]);
    let mut names = std::iter::once(subject)
        .chain(o.base.as_deref())
        .chain(o.base_points.iter().map(Vec::as_slice))
        .chain(long.map(Vec::as_slice));
    let Some(name) = names.find(|n| matches!(crate::system::last_part(n), b"." | b"..")) else {
        return Ok(());
    };
    let reproduce = p.mode().reproduce();
    let told = if reproduce {
        "taken for a subject"
    } else {
        "refused"
    };
    p.note(&FS_2450, told);
    if reproduce {
        return Ok(());
    }
    p.put_out(&text![
        b"ERROR: a subject cannot be named ",
        name,
        b": that is the subjects' own folder or the one above it\n"
    ]);
    Err(Stop::Exit(1))
}

/// The flags that exclude each other, and the rules of the longitudinal stream, in the script's order.
fn conflicts(p: &mut Process, o: &Options, subjects: &[u8], subject: &[u8]) -> Result<(), Stop> {
    let mut refuse = |text: &[u8]| {
        p.put_out(text);
        Err(Stop::Exit(1))
    };
    let within = |name: &[u8]| text![subjects, b"/", name];
    let there = |name: &[u8]| path_of(name).exists();
    let long_name = |name: &[u8]| name.windows(6).any(|w| w == b".long.");
    if o.conf2hires {
        if o.hires {
            return refuse(b"ERROR: cannot use -hires with -conf2hires\n");
        }
        if o.least {
            return refuse(b"ERROR: cannot use -cm with -conf2hires\n");
        }
        if o.base.is_some() {
            return refuse(b"ERROR: do not use -conf2hires with -base (it is unneeded)\n");
        }
    } else {
        let mark = text![within(subject), b"/scripts/DoConf2Hires"];
        if there(&mark) && (o.steps.has(Step::Pial) || o.t2pial || o.flairpial) {
            return refuse(&text![
                b"ERROR: previous calls to recon-all included -conf2hires but this one does not.\nIf you want to run without conf2hires, delete file ",
                mark,
                b"\n"
            ]);
        }
    }
    let second = o.t2.is_some() || o.flair.is_some() || o.t2pial || o.flairpial;
    if o.base.is_some() && second {
        return refuse(
            b"ERROR: do not use T2 or FLAIR when creating the longitudinal base image.\n",
        );
    }
    if let Some((point, base)) = &o.long {
        if long_name(point) {
            return refuse(texts::LONG_POINT.as_bytes());
        }
        let (point_folder, base_folder) = (within(point), within(base));
        if !there(&point_folder) {
            return refuse(&text![
                b"\nERROR: Cross sectional tpNid: ",
                point_folder,
                b"\n       does not exist!\n\n"
            ]);
        }
        if long_name(base) {
            return refuse(texts::LONG_BASE.as_bytes());
        }
        if !there(&base_folder) {
            return refuse(&text![
                b"ERROR: cannot find base/template dir: ",
                base_folder,
                b"\n\n"
            ]);
        }
        let list = text![base_folder, b"/base-tps"];
        let Ok(names) = std::fs::read(path_of(&list)) else {
            return refuse(&text![b"ERROR: file ", list, b" does not exist!\n\n"]);
        };
        let names = crate::words::split(&names);
        if !o.add_point && !names.contains(point) {
            return refuse(&text![b"ERROR: ", point, b" is not in ", list, b"\n\n"]);
        }
        if names.contains(base) {
            return refuse(&texts::own_list(&list));
        }
        return Ok(());
    }
    if long_name(subject) && subject != b"xhemi" {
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
        if o.base_points.contains(base) {
            return refuse(texts::OWN_POINT.as_bytes());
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

    /// The programs behind the rarer flags: where one is missing the call ends before anything is written, not after an hour.
    fn programs_there(&mut self) -> Result<(), Stop> {
        if self.o.dry {
            return Ok(());
        }
        let (o, steps) = (&self.o, &self.o.steps);
        let place = |h: &str, s: &str| self.at(&format!("surf/repos.{h}.{s}.json"));
        let placed = ["lh", "rh"].iter().any(|h| {
            ["white", "pial"]
                .iter()
                .any(|s| path_of(&place(h, s)).exists())
        });
        let fields = steps.has(Step::Subfields);
        let stripped = steps.has(Step::SkullStrip);
        let asked = [
            (steps.has(Step::Deface), "-deface", "mri_deface"),
            (
                o.mritotal && steps.has(Step::Talairach),
                "-use-mritotal",
                "talairach",
            ),
            (o.gcut && stripped, "-gcut", "mri_gcut"),
            (
                o.multistrip && stripped,
                "-multistrip",
                "mri_log_likelihood",
            ),
            (steps.has(Step::RmNeck), "-rmneck", "mri_remove_neck"),
            (o.given.stop_mask, "-stopmask-scm", "mri_stopmask"),
            (o.high_myelin.is_some(), "-high-myelin", "mris_apply_reg"),
            (o.conf2hires, "-conf2hires", "conf2hires"),
            (
                placed && (steps.has(Step::White) || steps.has(Step::Pial)),
                "surf/repos.*.json",
                "mris_reposition_surface",
            ),
            (steps.has(Step::Lgi), "-lgi", "mris_compute_lgi"),
            (steps.has(Step::LabelV1), "-label-v1", "predict_v1.sh"),
            (
                steps.has(Step::ExvivoEcAvg),
                "-label-exvivo-ec-avg",
                "mris_spherical_average",
            ),
            (fields, "-subfields", "segmentHA_T1.sh"),
        ];
        let lacking: Vec<String> = asked
            .iter()
            .filter(|(on, _, program)| *on && !self.programs.has(program))
            .map(|(_, flag, program)| format!("{program} ({flag})"))
            .collect();
        if lacking.is_empty() {
            return Ok(());
        }
        let text = format!(
            "larmorx: no clean room yet of {}: --implementation replica (the package larmorx-freesurfer) runs it\n",
            lacking.join(", ")
        );
        self.p.put_err(text.as_bytes());
        Err(Stop::Exit(1))
    }

    /// The checks of the call itself, in the script's order.
    fn call(&mut self) -> Result<(), Stop> {
        let reproduce = self.mode().reproduce();
        let g = self.o.given.clone();
        self.atlases()?;
        if self.o.experts.cleaned {
            let told = if reproduce {
                "refused"
            } else {
                "the kept options are removed"
            };
            self.p.note(&FS_1811, told);
            if reproduce {
                return Err(self.refused("ERROR: cannot specify both -xopts-clean and -xopts-use"));
            }
        }
        if self.o.washu && self.o.mprage {
            let told = if reproduce {
                "refused"
            } else {
                "-washu_mprage takes the place of -mprage"
            };
            self.p.note(&FS_1810, told);
            if reproduce {
                return Err(self.refused("ERROR: cannot specify both -mprage and -washu_mprage"));
            }
            self.o.mprage = false;
        }
        self.experts()?;
        if self.o.conf2hires {
            let _ = std::fs::create_dir_all(path_of(&self.at("scripts")));
            let _ = std::fs::write(path_of(&self.at("scripts/DoConf2Hires")), b"");
        }
        if let Some(name) = &self.o.notify {
            let _ = std::fs::remove_file(path_of(name));
            if let Some(folder) = path_of(name).parent() {
                let _ = std::fs::create_dir_all(folder);
            }
        }
        let auto = self.at("mri/filled.auto.mgz");
        if self.o.steps.has(Step::Fill) && !self.o.filled_edit && path_of(&auto).exists() {
            self.p.put_out(&texts::filled(&auto));
            return Err(Stop::Exit(1));
        }
        if g.fix_ga && !g.fix_ento {
            return Err(self.refused("ERROR: --fix-ento-wm is necessary with --fix-ga"));
        }
        self.implied();
        let mut steps = self.o.steps;
        steps.put(Step::StopMask, false);
        steps.put(Step::BaseInit, false);
        if steps.is_empty() && !self.asks_more() {
            return Err(self.refused(texts::NOTHING.trim_end()));
        }
        let w = &self.o.watershed;
        if w.less && w.more {
            return Err(self.refused("ERROR: cannot specify both -wsmore and -wsless"));
        }
        if (w.less || w.more) && w.threshold.is_some() {
            return Err(self.refused("ERROR: cannot specify -wsmore or -wsless and -wsthresh"));
        }
        if self.o.parallel && self.o.one_side().is_some() {
            return Err(self.refused("ERROR: cannot use -parallel with a single hemi"));
        }
        Ok(())
    }

    /// What a call asks for that is no step.
    fn asks_more(&self) -> bool {
        let o = &self.o;
        let files = !o.inputs.is_empty() || o.t2.is_some() || o.flair.is_some();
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
            || o.base.is_some()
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
        let _ = std::fs::create_dir_all(path_of(&self.at("scripts")));
        let _ = std::fs::write(
            path_of(&self.at("scripts/lastcall.build-stamp.txt")),
            &build,
        );
        let _ = std::fs::write(path_of(&self.at("scripts/patchdir.txt")), b"\n");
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
            self.super_clean()?;
        }
        if self.o.versions_only {
            // (the texts of the log on standard output, and no more files)
            self.p
                .put_out(b"\n\n\n#New# invocation of recon-all \n\n\n\n");
            self.texts.told = true;
            self.begin(args);
            return Ok(());
        }
        self.folders();
        self.parameters_kept();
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
        for name in [self.at("scripts/recon-all.error"), self.done_name()] {
            let _ = std::fs::remove_file(path_of(&name));
        }
        self.wait()?;
        if self.o.dry {
            self.say(To::BOTH, texts::DRY.trim_end());
        }
        self.clean()?;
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
        if self.o.experts.cleaned {
            let _ = std::fs::remove_file(path_of(&kept));
        }
        if let Some(given) = self.o.expert.clone() {
            if path_of(&kept).exists() && !self.o.experts.overwritten {
                self.p.put_out(&texts::experts(&given));
                return Err(Stop::Exit(1));
            }
            let text = std::fs::read(path_of(&given)).unwrap_or_default();
            let _ = std::fs::create_dir_all(path_of(&self.at("scripts")));
            let _ = std::fs::write(path_of(&kept), text);
        }
        let global = text![self.subjects, b"/global-expert-options.txt"];
        if path_of(&global).exists() {
            let _ = std::fs::create_dir_all(path_of(&self.at("scripts")));
            let copy = self.at("scripts/global-expert-options.copy");
            let _ = std::fs::copy(path_of(&global), path_of(&copy));
        }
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
        Clean::T2 => &[
            "mri/T2.mgz",
            "mri/transforms/T2raw.lta",
            "mri/transforms/T2raw.auto.lta",
        ],
        Clean::Flair => &[
            "mri/FLAIR.mgz",
            "mri/transforms/FLAIRraw.lta",
            "mri/transforms/FLAIRraw.auto.lta",
        ],
        Clean::Experts => &["scripts/expert-options"],
        Clean::Filled => &["mri/filled.mgz"],
        Clean::Inferior => &["tmp/twm.dat"],
    }
}
