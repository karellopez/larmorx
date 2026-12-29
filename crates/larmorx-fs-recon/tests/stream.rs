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
        for name in results(&argv) {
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
    let mut env = Environment::default();
    let name = |n: &str| folder.0.join(n).to_str().unwrap().as_bytes().to_vec();
    env.set(b"FREESURFER_HOME", &name("home"));
    env.set(b"SUBJECTS_DIR", &name("subjects"));
    env.set(b"FS_TIME_ALLOW", b"0");
    env.set(b"TZ", b"UTC");
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.as_bytes().to_vec())
        .collect();
    let (programs, text) = (
        Made {
            fails,
            ..Made::default()
        },
        Text::default(),
    );
    let status = larmorx_fs_recon::run(
        &args,
        env,
        mode,
        &programs,
        Box::new(text.clone()),
        Box::new(text.clone()),
    );
    let said = String::from_utf8_lossy(&text.0.lock().unwrap()).into_owned();
    (status, said, programs.calls.into_inner().unwrap())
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
