// SPDX-License-Identifier: Apache-2.0
//! recon-all's own work, with programs that only make their files: which steps run and in what order, what is made again, how a run ends.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;
use larmorx_fs_core::files::path_of;
use larmorx_fs_recon::{Call, Ended, Programs, Stream};

/// A folder of the test's own.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let place =
            std::env::temp_dir().join(format!("larmorx-recon-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&place);
        std::fs::create_dir_all(place.join("home/average")).unwrap();
        let parcellation = "DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs";
        for name in [
            "RB_all_2020-01-02.gca".to_owned(),
            "RB_all_withskull_2020_01_02.gca".to_owned(),
            format!("lh.{parcellation}"),
            format!("rh.{parcellation}"),
            "lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif".to_owned(),
            "rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif".to_owned(),
        ] {
            std::fs::write(place.join("home/average").join(name), b"").unwrap();
        }
        std::fs::write(place.join("home/build-stamp.txt"), b"test-8.2.0\n").unwrap();
        std::fs::create_dir_all(place.join("subjects/s/mri/orig")).unwrap();
        std::fs::write(place.join("subjects/s/mri/orig/001.mgz"), b"image\n").unwrap();
        Folder(place)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join("subjects/s").join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Programs that write their names into every file a call names as a result, told to fail by a word of theirs.
#[derive(Default)]
struct Made {
    calls: Mutex<Vec<String>>,
    fails: Option<&'static str>,
    /// Each call takes a time of its own, so that they end in another order than they begin.
    slow: bool,
    /// The threads given out now and at the most, and the programs that ran at once.
    out: Mutex<[usize; 4]>,
    /// The threads that recon-all's own command was asked for with.
    own: Mutex<Vec<Option<usize>>>,
}

/// The names in a call that a program writes: the last word, and what follows a flag for a result.
fn results(argv: &[String]) -> Vec<String> {
    let flags = ["--o", "-o", "--lta", "--sum", "--xfm", "--outlta"];
    let mut names: Vec<String> = argv.last().cloned().into_iter().collect();
    names.extend(
        argv.windows(2)
            .filter(|w| flags.contains(&w[0].as_str()))
            .map(|w| w[1].clone()),
    );
    names
}

impl Programs for Made {
    fn own(&self, _: UpstreamDefects, threads: Option<usize>) -> Vec<Vec<u8>> {
        self.own.lock().unwrap().push(threads);
        vec![b"recon-all".to_vec()]
    }

    fn has(&self, _: &str) -> bool {
        true
    }

    fn run(&self, call: &Call, text: &mut dyn FnMut(Stream, &[u8])) -> io::Result<Ended> {
        let argv: Vec<String> = call
            .argv
            .iter()
            .map(|w| String::from_utf8_lossy(w).into_owned())
            .collect();
        let line = argv.join(" ");
        self.calls.lock().unwrap().push(line.clone());
        let given = call.threads.unwrap_or(4);
        {
            let mut out = self.out.lock().unwrap();
            out[0] += given;
            out[1] += 1;
            out[2] = out[2].max(out[0]);
            out[3] = out[3].max(out[1]);
        }
        if self.slow {
            let sum = line
                .bytes()
                .fold(7_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(1099511628211));
            std::thread::sleep(std::time::Duration::from_millis(sum % 12));
        }
        let ended = self.ended(call, &argv, &line, text);
        let mut out = self.out.lock().unwrap();
        out[0] -= given;
        out[1] -= 1;
        ended
    }
}

impl Made {
    fn ended(
        &self,
        call: &Call,
        argv: &[String],
        line: &str,
        text: &mut dyn FnMut(Stream, &[u8]),
    ) -> io::Result<Ended> {
        let answer: &[u8] = match (argv[0].as_str(), argv.get(1).map(String::as_str)) {
            ("mri_info", Some("--nframes")) => b"1\n",
            ("mri_info", _) => b"100\n",
            _ => b"",
        };
        text(Stream::Out, answer);
        if self.fails.is_some_and(|f| line.contains(f)) {
            text(Stream::Err, b"it failed\n");
            return Ok(Ended {
                status: 3,
                ..Ended::default()
            });
        }
        for name in results(argv) {
            let place = path_of(call.folder).join(&name);
            if !name.starts_with('-') && place.parent().is_some_and(Path::is_dir) && !place.is_dir()
            {
                std::fs::write(place, format!("{}\n", argv[0]))?;
            }
        }
        Ok(Ended::default())
    }
}

#[derive(Clone, Default)]
struct Text(Arc<Mutex<Vec<u8>>>);

impl Write for Text {
    fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(piece);
        Ok(piece.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The status, both streams together, and the calls made.
fn run(
    folder: &Folder,
    words: &str,
    mode: UpstreamDefects,
    fails: Option<&'static str>,
) -> (i32, String, Vec<String>) {
    let (status, said, programs) = run_with(folder, words, mode, fails, None);
    (status, said, programs.calls.into_inner().unwrap())
}

/// [`run`] with so many threads shared by what runs side by side, every program with a time of its own.
fn run_with(
    folder: &Folder,
    words: &str,
    mode: UpstreamDefects,
    fails: Option<&'static str>,
    at_once: Option<&str>,
) -> (i32, String, Made) {
    let made = Made {
        fails,
        slow: at_once.is_some(),
        ..Made::default()
    };
    let more = at_once.map(|n| (larmorx_fs_recon::AT_ONCE, n));
    run_in(folder, words, mode, made, more.as_slice())
}

/// [`run`] of a call with more in its environment.
fn run_in(
    folder: &Folder,
    words: &str,
    mode: UpstreamDefects,
    programs: Made,
    more: &[(&str, &str)],
) -> (i32, String, Made) {
    let mut env = Environment::default();
    let name = |n: &str| folder.0.join(n).to_str().unwrap().as_bytes().to_vec();
    env.set(b"FREESURFER_HOME", &name("home"));
    env.set(b"SUBJECTS_DIR", &name("subjects"));
    env.set(b"FS_TIME_ALLOW", b"0");
    env.set(b"TZ", b"UTC");
    for (name, value) in more {
        env.set(name.as_bytes(), value.as_bytes());
    }
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        // (the test's own folder, whose name may have a blank)
        .map(|w| w.replace("<F>", folder.0.to_str().unwrap()).into_bytes())
        .collect();
    let text = Text::default();
    let status = larmorx_fs_recon::run(
        &args,
        env,
        mode,
        &programs,
        Box::new(text.clone()),
        Box::new(text.clone()),
    );
    let said = String::from_utf8_lossy(&text.0.lock().unwrap()).into_owned();
    (status, said, programs)
}

/// The calls that are no question about an image.
fn worked(calls: &[String]) -> Vec<&str> {
    calls
        .iter()
        .map(String::as_str)
        .filter(|c| !c.starts_with("mri_info"))
        .collect()
}

#[test]
fn the_first_part_of_a_new_subject_in_its_order() {
    let folder = Folder::new("first");
    let (status, said, calls) = run(
        &folder,
        "-s s -no-v8 -autorecon1 -noskullstrip -notal-check",
        UpstreamDefects::Fix,
        None,
    );
    assert_eq!(status, 0, "{said}");
    let names: Vec<&str> = worked(&calls)
        .iter()
        .map(|c| c.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "mri_convert",
            "mri_add_xform_to_header",
            "lta_convert",
            "mri_nu_correct.mni",
            "talairach_avi",
            "lta_convert",
            "mri_nu_correct.mni",
            "mri_add_xform_to_header",
            "mri_normalize"
        ]
    );
    for made in [
        "mri/T1.mgz",
        "scripts/recon-all.done",
        "scripts/recon-all.cmd",
        "touch/inorm1.touch",
    ] {
        assert!(folder.at(made).exists(), "{made}");
    }
    assert!(!folder.at("scripts/IsRunning.lh+rh").exists());
}

#[test]
fn what_is_up_to_date_is_not_made_again() {
    let folder = Folder::new("again");
    let words = "-s s -no-v8 -nuintensitycor -normalization";
    assert_eq!(
        run(
            &folder,
            "-s s -no-v8 -motioncor",
            UpstreamDefects::Fix,
            None
        )
        .0,
        0
    );
    let (_, _, first) = run(&folder, words, UpstreamDefects::Fix, None);
    assert!(first.iter().any(|c| c.starts_with("mri_nu_correct.mni")));
    let (status, _, second) = run(&folder, words, UpstreamDefects::Fix, None);
    assert_eq!(status, 0);
    assert!(
        !second.iter().any(|c| c.starts_with("mri_nu_correct.mni")),
        "{second:?}"
    );
    // (this step has no such rule)
    assert!(second.iter().any(|c| c.starts_with("mri_normalize")));
}

#[test]
fn new_control_points_make_the_brain_again() {
    let folder = Folder::new("points");
    std::fs::create_dir_all(folder.at("tmp")).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    for name in ["aseg.presurf", "brainmask", "norm", "brain"] {
        let name = folder.at(&format!("mri/{name}.mgz"));
        std::fs::write(&name, b"made before\n").unwrap();
        let file = std::fs::File::options().write(true).open(&name).unwrap();
        file.set_modified(old).unwrap();
    }
    let words = "-s s -no-v8 -normalization2";
    let (status, said, calls) = run(&folder, words, UpstreamDefects::Fix, None);
    assert_eq!((status, calls.len()), (0, 0), "{said}");
    std::fs::write(folder.at("tmp/control.dat"), b"1 2 3\n").unwrap();
    let (_, _, calls) = run(&folder, words, UpstreamDefects::Fix, None);
    assert_eq!(calls.len(), 1, "{calls:?}");
    let begun = "mri_normalize -seed 1234 -f ";
    assert!(calls[0].starts_with(begun), "{calls:?}");
}

#[test]
fn a_run_goes_on_from_its_file() {
    let folder = Folder::new("file");
    std::fs::create_dir_all(folder.at("surf")).unwrap();
    for h in ["lh", "rh"] {
        std::fs::write(folder.at(&format!("surf/{h}.orig.nofix")), b"surface\n").unwrap();
    }
    let file = folder.0.join("subjects/state.tar");
    let words =
        "-s s -no-v8 -autorecon1 -careg -canorm -gcareg -smooth1 -restart <F>/subjects/state.tar";
    let (status, said, first) = run(&folder, words, UpstreamDefects::Fix, None);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("Create Restart File "), "{said}");
    let norm = std::fs::read(folder.at("mri/norm.mgz")).unwrap();
    // (what lies there is put back as it was after the labels)
    std::fs::write(folder.at("mri/norm.mgz"), b"spoilt\n").unwrap();
    std::fs::remove_file(folder.at("mri/transforms/talairach.lta")).unwrap();
    let words = format!("{words} -segstats");
    let (status, said, second) = run(&folder, &words, UpstreamDefects::Fix, None);
    assert_eq!(status, 0, "{said}");
    assert_eq!(std::fs::read(folder.at("mri/norm.mgz")).unwrap(), norm);
    assert!(folder.at("mri/transforms/talairach.lta").exists());
    let ran = |calls: &[String], program: &str| calls.iter().any(|c| c.starts_with(program));
    assert!(ran(&first, "mri_ca_register") && !ran(&second, "mri_ca_register"));
    assert!(ran(&second, "mris_smooth") && ran(&second, "mri_segstats"));
    // FreeSurfer's ends at the tables; a dry call and a file that is no archive
    // (its script parts a name with a blank; a relative one is looked for in the subject's folder and in mri)
    for place in ["x.tar", "mri/x.tar"] {
        std::fs::copy(&file, folder.at(place)).unwrap();
    }
    let near = "-s s -no-v8 -smooth1 -segstats -restart x.tar";
    let (status, said, third) = run(&folder, near, UpstreamDefects::Reproduce, None);
    assert_eq!(status, 1, "{said}");
    assert!(ran(&third, "mris_smooth") && !ran(&third, "mri_segstats"));
    std::fs::remove_file(folder.at("scripts/IsRunning.lh+rh")).unwrap();
    std::fs::write(&file, b"no archive\n").unwrap();
    let (status, said, fourth) = run(&folder, &words, UpstreamDefects::Fix, None);
    assert_eq!((status, fourth.len()), (1, 0), "{said}");
    assert!(said.contains("no archive"), "{said}");
    std::fs::remove_file(&file).unwrap();
    let (status, _, _) = run(
        &folder,
        &format!("{words} -dontrun"),
        UpstreamDefects::Fix,
        None,
    );
    assert_eq!((status, file.exists()), (0, false));
}

#[test]
fn a_call_given_to_a_queue() {
    let folder = Folder::new("queue");
    let words = "-s s -no-v8 -all -openmp 3 -sbatch part";
    let (status, said, calls) = run(&folder, words, UpstreamDefects::Fix, None);
    assert_eq!((status, calls.len()), (1, 0));
    assert!(said.starts_with("ERROR: no sbatch account name."), "{said}");
    let words = "-s s -no-v8 -all -openmp 3 -sbatch part -sbatch-account a -sbatch-jobname j";
    for (mode, parts) in [(UpstreamDefects::Fix, 5), (UpstreamDefects::Reproduce, 4)] {
        let (status, said, calls) = run(&folder, words, mode, None);
        assert_eq!((status, calls.len()), (0, 1), "{said}");
        let begun = "sbatch --partition=part --nodes=1 --time=2-0 --ntasks-per-node=1 --cpus-per-task=3 --account=a --job-name=j --output=";
        assert!(calls[0].starts_with(begun), "{calls:?}");
        assert!(calls[0].ends_with(&format!(" --wrap=recon-all {words} -no-sbatch")));
        let name = calls[0].split("/sbatch/sbatch.j.").nth(1).unwrap();
        let name = name.split(' ').next().unwrap();
        assert_eq!(name.split('.').count(), parts, "{name}");
        // (the line that is told is the one that runs, or FreeSurfer's)
        assert_eq!(said.contains("'--wrap="), parts == 5, "{said}");
    }
    assert!(folder.0.join("subjects/sbatch").is_dir());
    assert!(!folder.at("scripts").exists());
}

#[test]
fn a_job_takes_the_threads_that_its_call_does_not_say() {
    let folder = Folder::new("queue-threads");
    for (flags, count, told) in [
        ("", "5", Some(5)),
        ("-openmp 3", "3", None),
        ("-parallel", "4", None),
    ] {
        let words = format!("-s s -no-v8 -all {flags} -sbatch part -sbatch-account a");
        let env = [("FS_OMP_NUM_THREADS", "5")];
        let (status, said, programs) =
            run_in(&folder, &words, UpstreamDefects::Fix, Made::default(), &env);
        let (calls, own) = (
            programs.calls.into_inner().unwrap(),
            programs.own.into_inner().unwrap(),
        );
        assert_eq!((status, calls.len(), own), (0, 1, vec![told]), "{said}");
        assert!(
            calls[0].contains(&format!(" --cpus-per-task={count} ")),
            "{calls:?}"
        );
    }
}

/// FS-1834 and FS-2458: a file of expert options ends FreeSurfer's run at the registration of the surfaces; by default the script that makes it gets
/// the file by the option that it knows.
#[test]
fn the_registration_gets_the_file_of_options() {
    let folder = with_surfaces("expert");
    std::fs::write(folder.0.join("x.txt"), b"mris_inflate -n 50\n").unwrap();
    let words = "-s s -no-v8 -surfreg -force-update -expert <F>/x.txt -xopts-overwrite";
    let (status, said, calls) = run(&folder, words, UpstreamDefects::Fix, None);
    assert_eq!(status, 0, "{said}");
    let call = calls.iter().find(|c| c.starts_with("rca-surfreg"));
    let kept = folder.at("scripts/expert-options");
    let end = format!(" -expert {}", kept.display()).replace('\\', "/");
    let call = call.unwrap().replace('\\', "/");
    assert!(call.ends_with(&end), "{call}");
    let (status, said, calls) = run(&folder, words, UpstreamDefects::Reproduce, None);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("if: Expression Syntax."), "{said}");
    assert!(!calls.iter().any(|c| c.starts_with("rca-surfreg")));
}

#[test]
fn a_program_that_fails_ends_the_run() {
    let folder = Folder::new("fails");
    let (status, said, calls) = run(
        &folder,
        "-s s -no-v8 -motioncor -normalization",
        UpstreamDefects::Fix,
        Some("mri_add_xform_to_header"),
    );
    assert_eq!(status, 1);
    assert!(said.contains("exited with ERRORS"), "{said}");
    assert!(!calls.iter().any(|c| c.starts_with("mri_normalize")));
    let record = std::fs::read_to_string(folder.at("scripts/recon-all.error")).unwrap();
    assert!(record.contains("CMD mri_add_xform_to_header"), "{record}");
}

#[test]
fn both_sides_beside_each_other_with_their_texts_in_order() {
    let folder = Folder::new("sides");
    std::fs::create_dir_all(folder.at("surf")).unwrap();
    for h in ["lh", "rh"] {
        std::fs::write(folder.at(&format!("surf/{h}.orig.nofix")), b"surface\n").unwrap();
    }
    let (status, said, calls) = run(
        &folder,
        "-s s -no-v8 -smooth1 -parallel",
        UpstreamDefects::Fix,
        None,
    );
    assert_eq!(status, 0, "{said}");
    assert_eq!(
        calls
            .iter()
            .filter(|c| c.starts_with("mris_smooth"))
            .count(),
        2
    );
    let place = |h: &str| {
        said.rfind(&format!(
            "mris_smooth -nw -seed 1234 ../surf/{h}.orig.nofix"
        ))
        .unwrap()
    };
    assert!(place("lh") < place("rh"));
}

/// What a run said without its times and process numbers.
fn timeless(said: &str) -> String {
    let own = |l: &&str| {
        !["UTC", "PID", "run-time-hours", "larmorx.answer"]
            .iter()
            .any(|w| l.contains(w))
    };
    let lines: Vec<&str> = said.lines().filter(own).collect();
    lines.join("\n")
}

/// A subject with the files that the surfaces' steps ask for.
fn with_surfaces(name: &str) -> Folder {
    let folder = Folder::new(name);
    for place in ["surf", "label", "stats", "mri/transforms"] {
        std::fs::create_dir_all(folder.at(place)).unwrap();
    }
    std::fs::create_dir_all(folder.0.join("subjects/fsaverage/label")).unwrap();
    std::fs::write(folder.at("mri/filled.mgz"), b"volume\n").unwrap();
    for h in ["lh", "rh"] {
        for n in ["white.H", "inflated.H"] {
            std::fs::write(folder.at(&format!("surf/{h}.{n}")), b"values\n").unwrap();
        }
    }
    folder
}

const SURFACES: &str = "-s s -no-v8 -tessellate -smooth1 -inflate1 -qsphere -autodetgwstats -white-preaparc -smooth2 -inflate2 -sphere -white -pial -cortparc -pctsurfcon -parcstats";

#[test]
fn side_by_side_everything_is_said_in_its_order() {
    for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
        let one = with_surfaces("order-1");
        let (status, said, alone) = run_with(&one, SURFACES, mode, None, Some("1"));
        assert_eq!(status, 0, "{said}");
        assert_eq!(alone.out.lock().unwrap()[3], 1);
        let four = with_surfaces("order-1");
        let (status, side, beside) = run_with(&four, SURFACES, mode, None, Some("4"));
        assert_eq!(status, 0, "{side}");
        assert_eq!(timeless(&said), timeless(&side));
        let out = *beside.out.lock().unwrap();
        assert!(out[3] > 1 && out[2] <= 4, "{out:?}");
        let sorted = |m: Made| {
            let mut calls = m.calls.into_inner().unwrap();
            calls.sort();
            calls
        };
        assert_eq!(sorted(alone), sorted(beside));
    }
}

#[test]
fn a_program_waits_for_what_it_reads() {
    let folder = with_surfaces("waits");
    let (_, _, made) = run_with(&folder, SURFACES, UpstreamDefects::Fix, None, Some("4"));
    let calls = made.calls.into_inner().unwrap();
    let place = |words: &str| calls.iter().position(|c| c.contains(words)).unwrap();
    for h in ["lh", "rh"] {
        // (the first surface's steps, and those of the white surface, which this call has from an earlier one: neither waits for the other)
        let filled = if h == "lh" {
            "255.mgz 255"
        } else {
            "127.mgz 127"
        };
        let chains = [
            vec![
                format!("mri_tessellate ../mri/filled-pretess{filled}"),
                format!("mris_smooth -nw -seed 1234 ../surf/{h}.orig.nofix"),
                format!("mris_inflate -no-save-sulc ../surf/{h}.smoothwm.nofix"),
            ],
            vec![
                format!("mris_autodet_gwstats --o ../surf/autodet.gw.stats.{h}.dat"),
                format!("{h}.white.preaparc --white"),
                format!("mris_smooth -n 3 -nw -seed 1234 ../surf/{h}.white.preaparc"),
                format!("{h}.inflated ../surf/{h}.sphere"),
            ],
            vec![
                format!("{h}.white.preaparc --white"),
                format!("{h}.pial.T1 --pial"),
                format!("mris_place_surface --thickness ../surf/{h}.white"),
                format!("pctsurfcon --s s --{h}-only"),
            ],
        ];
        for chain in chains {
            let places: Vec<usize> = chain.iter().map(|w| place(w)).collect();
            assert!(places.is_sorted(), "{places:?} {chain:#?}");
        }
    }
}

#[test]
fn side_by_side_a_failure_ends_the_run_at_its_place() {
    let words = "mris_inflate -no-save-sulc ../surf/lh.smoothwm.nofix";
    let (one, four) = (with_surfaces("ends"), "ends");
    let (status, said, _) = run_with(&one, SURFACES, UpstreamDefects::Fix, Some(words), Some("1"));
    assert_eq!(status, 1);
    let record = std::fs::read_to_string(one.at("scripts/recon-all.error")).unwrap();
    drop(one);
    let four = with_surfaces(four);
    let (status, side, made) = run_with(
        &four,
        SURFACES,
        UpstreamDefects::Fix,
        Some(words),
        Some("4"),
    );
    assert_eq!(status, 1);
    assert_eq!(timeless(&said), timeless(&side));
    let again = std::fs::read_to_string(four.at("scripts/recon-all.error")).unwrap();
    let kept = |r: &str| {
        r.lines()
            .filter(|l| l.starts_with("CMD") || l.starts_with("PWD"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(kept(&record), kept(&again));
    // (nothing that stands after it is begun once it has failed)
    let calls = made.calls.into_inner().unwrap();
    assert!(!calls.iter().any(|c| c.contains("pctsurfcon")), "{calls:?}");
    assert!(!four.at("touch/lh.sphmorph.touch").exists());
}

#[test]
fn the_newer_stream_and_its_networks_are_refused_before_anything_runs() {
    let folder = Folder::new("newer");
    for words in [
        "-s s -all",
        "-s s -no-v8 -all -synthstrip",
        "-s s -no-v8 -all -samseg",
    ] {
        let (status, said, calls) = run(&folder, words, UpstreamDefects::Fix, None);
        assert_eq!(status, 1);
        assert!(said.contains("replica"), "{said}");
        assert!(calls.is_empty() && !folder.at("scripts").exists());
    }
}

#[test]
fn a_word_inside_a_name_is_no_call_for_help_unless_asked() {
    let folder = Folder::new("name");
    std::fs::rename(
        folder.0.join("subjects/s"),
        folder.0.join("subjects/sub-helpful"),
    )
    .unwrap();
    let words = "-s sub-helpful -no-v8 -motioncor -dontrun";
    let (status, said, _) = run(&folder, words, UpstreamDefects::Fix, None);
    assert_eq!(status, 0, "{said}");
    let (status, said, _) = run(&folder, words, UpstreamDefects::Reproduce, None);
    assert_eq!(status, 1);
    assert!(said.contains("Performs all, or any part of"));
}

#[test]
fn the_subjects_own_folder_is_no_subject() {
    let folder = Folder::new("dots");
    for words in [
        "-s .. -no-v8 -motioncor",
        "-s x/.. -no-v8 -motioncor",
        "-s . -no-v8 -motioncor -dontrun",
        "-base .. -tp s -no-v8 -all",
        "-long s . -no-v8 -all",
    ] {
        let (status, said, calls) = run(&folder, words, UpstreamDefects::Fix, None);
        assert_eq!(status, 1, "{said}");
        assert!(said.contains("a subject cannot be named"), "{said}");
        assert!(calls.is_empty());
    }
    for made in ["scripts", "mri", "subjects/scripts", "subjects/mri"] {
        assert!(!folder.0.join(made).exists(), "{made}");
    }
}

#[test]
fn an_installation_s_own_parameters_count_before_the_call_s() {
    let folder = Folder::new("site");
    std::fs::create_dir_all(folder.0.join("home/etc")).unwrap();
    let parameters = "GCA:\n    value: other.gca\n    flags: -gca\n    descr: a\n\nDoAntsN4:\n    value: No\n    flags: -no-ants-n4\n    action: disable\n    descr: b\n";
    std::fs::write(folder.0.join("home/etc/recon-config.yaml"), parameters).unwrap();
    std::fs::write(folder.0.join("home/average/other.gca"), b"").unwrap();
    std::fs::write(folder.0.join("home/average/mine.gca"), b"").unwrap();
    let words = "-s s -no-v8 -nuintensitycor -gcareg";
    let (status, said, calls) = run(&folder, words, UpstreamDefects::Fix, None);
    assert_eq!(status, 0, "{said}");
    let of =
        |calls: &[String], name: &str| calls.iter().find(|c| c.starts_with(name)).unwrap().clone();
    assert!(of(&calls, "mri_em_register").contains("average/other.gca"));
    assert!(!of(&calls, "mri_nu_correct.mni").contains("--ants-n4"));
    let (_, _, calls) = run(
        &folder,
        &format!("{words} -gca mine.gca"),
        UpstreamDefects::Fix,
        None,
    );
    assert!(of(&calls, "mri_em_register").contains("average/mine.gca"));
}

#[test]
fn a_name_with_a_blank_is_one_name() {
    let folder = Folder::new("blank");
    let run_as = |mode, name: &str| {
        let mut env = Environment::default();
        for (key, place) in [("FREESURFER_HOME", "home"), ("SUBJECTS_DIR", "subjects")] {
            env.set(
                key.as_bytes(),
                folder.0.join(place).to_str().unwrap().as_bytes(),
            );
        }
        let image = folder.at("mri/orig/001.mgz").to_str().unwrap().to_owned();
        let args = ["-s", name, "-i", &image, "-no-v8", "-motioncor", "-dontrun"]
            .map(|w| w.as_bytes().to_vec());
        let (programs, text) = (Made::default(), Text::default());
        let status = larmorx_fs_recon::run(
            &args,
            env,
            mode,
            &programs,
            Box::new(text.clone()),
            Box::new(text.clone()),
        );
        (
            status,
            String::from_utf8_lossy(&text.0.lock().unwrap()).into_owned(),
        )
    };
    let (status, said) = run_as(UpstreamDefects::Fix, "a b");
    assert_eq!(status, 0, "{said}");
    assert!(folder.0.join("subjects/a b/scripts/recon-all.cmd").exists());
    let (status, said) = run_as(UpstreamDefects::Reproduce, "c d");
    assert!(
        status == 1 && said.contains("ERROR: Flag d unrecognized."),
        "{said}"
    );
    let (status, said) = run_as(UpstreamDefects::Fix, "-all");
    assert!(status == 1 && said.contains("no subject's name"), "{said}");
}
