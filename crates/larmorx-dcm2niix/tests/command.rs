// SPDX-License-Identifier: Apache-2.0
//! The command's arguments, messages, exit status and settings file (`larmorx dcm2niix`), corrected and as the
//! program has them. Random calls against the program itself:
//! `validation/investigations/dcm2niix/compare_command.py`.

#[path = "shared/made.rs"]
#[allow(dead_code)]
mod made;
#[path = "shared/series.rs"]
#[allow(dead_code)]
mod series;
#[path = "shared/told.rs"]
#[allow(dead_code)]
mod told;

use std::path::{MAIN_SEPARATOR_STR as SEP, Path};

use larmorx_dcm2niix::cli::{Settings, run};

/// A folder with a home, files to convert (`in`) and a place for the images (`out`).
struct Place(tempfile::TempDir);

struct Answer {
    status: u8,
    out: String,
    err: String,
}

impl Place {
    fn new() -> Place {
        let at = tempfile::tempdir().unwrap();
        for folder in ["home", "in", "out"] {
            std::fs::create_dir(at.path().join(folder)).unwrap();
        }
        for (name, bytes) in series::folder(3) {
            std::fs::write(at.path().join("in").join(name), bytes).unwrap();
        }
        Place(at)
    }

    fn at(&self, name: &str) -> String {
        self.0.path().join(name).to_string_lossy().into_owned()
    }

    /// The command's answer; `IN` and `OUT` in its arguments stand for the folders.
    fn call(&self, mode: &str, args: &[&str]) -> Answer {
        self.call_for(mode, "", args)
    }

    /// The same with `--personal-details`.
    fn call_for(&self, mode: &str, details: &str, args: &[&str]) -> Answer {
        let vars = [
            ("LARMORX_PERSONAL_DETAILS", details.to_owned()),
            ("HOME", self.at("home")),
            ("LARMORX_UPSTREAM_DEFECTS", mode.to_owned()),
            ("OMP_NUM_THREADS", "2".to_owned()),
        ];
        let settings = Settings {
            vars: vars.map(|(k, v)| (k.to_owned(), v)).into(),
            program: "larmorx dcm2niix".into(),
        };
        let place = |a: &&str| match *a {
            "IN" => self.at("in"),
            "OUT" => self.at("out"),
            a => a.to_owned(),
        };
        let args: Vec<String> = args.iter().map(place).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(&args, &settings, &mut out, &mut err);
        let text = |bytes| String::from_utf8(bytes).unwrap();
        // (The first line tells the version and the system.)
        let out = text(out);
        let out = out.split_once('\n').map_or("", |(_, rest)| rest);
        Answer {
            status,
            out: out.to_owned(),
            err: text(err),
        }
    }

    fn settings(&self) -> Option<String> {
        std::fs::read_to_string(Path::new(&self.at("home")).join(".dcm2nii.ini")).ok()
    }

    fn images(&self) -> Vec<String> {
        let all = std::fs::read_dir(self.at("out")).unwrap().flatten();
        let mut names: Vec<_> = all.map(|e| e.file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

const BOTH: [&str; 2] = ["fix", "reproduce"];

#[test]
fn answers_without_images() {
    let place = Place::new();
    for mode in BOTH {
        for args in [
            &["-v"][..],
            &["--version"],
            &["-f", "%s", "--version", "IN"],
        ] {
            let answer = place.call(mode, args);
            assert_eq!((answer.status, &*answer.out), (3, "v1.0.20241211\n"));
        }
        let help = place.call(mode, &[]);
        assert_eq!(help.status, 0);
        assert!(
            help.out
                .starts_with("usage: larmorx dcm2niix [options] <in_folder>\n")
        );
        assert!(
            help.out.contains("default '%f_%p_%t_%s')\n"),
            "{}",
            help.out
        );
        let help = place.call(mode, &["-z", "y", "-3", "-f", "%d", "-ba", "n", "-h"]);
        for line in [
            "default 3)",
            "default '%d')",
            "anonymize BIDS (y/n, default n)",
        ] {
            assert!(help.out.contains(line), "{line}");
        }
        let name = help.out.lines().last();
        assert_eq!(name, Some("Example output filename: 'T1_mprage.nii.gz'"));
        for (format, ending) in [("y", "nrrd"), ("o", "mgh"), ("j", "jnii"), ("4", "bnii")] {
            let answer = place.call(mode, &["-e", format, "-f", "%s"]);
            let want = format!("Example output filename: '1.{ending}'\n");
            assert_eq!((answer.status, answer.out), (0, want));
        }
        assert!(place.images().is_empty());
        let answer = place.call(mode, &["-q", "y", "IN"]);
        assert_eq!(answer.status, 0);
        assert!(answer.out.starts_with("Found "), "{}", answer.out);
        assert!(!answer.out.contains("Conversion required"));
        let answer = place.call(mode, &["-o", "missing", "IN"]);
        assert_eq!(answer.status, 6);
        assert!(
            answer
                .err
                .starts_with("Error: Output folder invalid: missing\n")
        );
    }
    let xml = |mode| place.call(mode, &["--xml"]).out;
    assert!(xml("fix").starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<executable>\n"));
    assert!(xml("reproduce").starts_with("<?xml version=1.0 encoding=utf-8?>\n"));
}

/// What the program tells and goes on from, or ends well with.
#[test]
fn wrong_arguments() {
    let place = Place::new();
    for (args, line) in [
        (&["-b", "q", "IN"][..], " Error: invalid option '-b q'\n"),
        (
            &["-n", "word", "-o", "OUT", "IN"],
            " Error: invalid option '-n word'\n",
        ),
        (
            &["-k", "y", "-o", "OUT", "IN"],
            " Error: invalid option '-k'\n",
        ),
        (
            &["-bx", "-o", "OUT", "IN"],
            "Error: Unknown command line argument: '-bx'\n",
        ),
        (
            &["-x"],
            " Error: invalid option '-x': its value is missing\n",
        ),
    ] {
        let answer = place.call("fix", args);
        assert_eq!((answer.status, &*answer.out), (1, line), "{args:?}");
        assert!(answer.err.contains("DCM-96"));
        assert!(place.images().is_empty());
        let answer = place.call("reproduce", args);
        assert_eq!(answer.status, 0, "{args:?}: {}", answer.out);
        for name in place.images() {
            std::fs::remove_file(place.0.path().join("out").join(name)).unwrap();
        }
    }
    let answer = place.call("reproduce", &["-x"]);
    assert!(
        answer
            .out
            .starts_with(" Error: invalid option '-x (null)'\nExample output")
    );
    // An empty value counts for one; two folders: the last.
    let answer = place.call("fix", &["-o", "OUT", "-b", "", "-f", "%s", "nowhere", "IN"]);
    assert_eq!(answer.status, 0, "{}", answer.err);
    assert!(
        answer
            .out
            .starts_with("Warning: only processing last of 2 input files (")
    );
    assert!(place.images().iter().any(|n| n.ends_with(".json")));
}

#[test]
fn the_settings_file() {
    let place = Place::new();
    let file = Path::new(&place.at("home")).join(".dcm2nii.ini");
    let saved = |gz, range, bids, name| {
        format!("isGZ={gz}\nisMaximize16BitRange={range}\nisBIDS={bids}\nfilename={name}\n")
    };
    let answer = place.call(
        "fix",
        &["-g", "y", "-z", "y", "-l", "n", "-b", "n", "-f", "%s x"],
    );
    assert!(
        answer.out.starts_with("Saving defaults file "),
        "{}",
        answer.out
    );
    assert!(answer.out.ends_with("'1_x.nii.gz'\n"));
    assert_eq!(place.settings(), Some(saved(1, 0, 0, "%s x")));
    // They hold from now on, unless told otherwise.
    assert!(
        place
            .call("fix", &["-v", "n"])
            .out
            .ends_with("'1_x.nii.gz'\n")
    );
    assert!(place.call("fix", &["-z", "n"]).out.ends_with("'1_x.nii'\n"));
    let answer = place.call("fix", &["-f", "%d", "-g", "i"]);
    assert_eq!(
        answer.out,
        "Defaults ignored\nExample output filename: 'T1_mprage.nii'\n"
    );
    assert_eq!(place.settings(), Some(saved(1, 0, 0, "%s x")));
    // Set back and kept, the options around `-g o` too; the program keeps nothing.
    let args = ["-f", "%d", "-g", "o", "-l", "y"];
    let answer = place.call("reproduce", &args);
    assert_eq!(
        answer.out,
        "Defaults reset\nExample output filename: 'T1_mprage.nii'\n"
    );
    assert_eq!(place.settings(), Some(saved(1, 0, 0, "%s x")));
    assert!(answer.err.contains("DCM-92"));
    place.call("fix", &args);
    assert_eq!(place.settings(), Some(saved(0, 1, 1, "%d")));
    // A value of its own kind, and the end at a line of another form.
    std::fs::write(
        &file,
        "isMaximize16BitRange=7\nisGZ= 1x\nfilename=\nisGZ=0\n",
    )
    .unwrap();
    let help = place.call("fix", &["-h"]).out;
    assert!(help.contains("o=original], default n)"), "{help}");
    assert!(help.ends_with(".nii.gz'\n"));
}

#[test]
fn renaming_and_progress() {
    let place = Place::new();
    let files = series::folder(3).len();
    let line = format!("Converted {files} DICOMs\n");
    let args = ["-r", "y", "-f", "%4r_%o.dcm", "-o", "OUT", "IN"];
    let answer = place.call("fix", &args);
    assert_eq!(answer.status, 0);
    assert!(answer.out.starts_with(&line), "{}", answer.out);
    assert_eq!(place.images().len(), files);
    for (name, bytes) in series::folder(3) {
        let copies = place.images();
        let same = |copy: &String| std::fs::read(place.0.path().join("out").join(copy)).unwrap();
        assert!(copies.iter().any(|copy| same(copy) == bytes), "{name}");
    }
    // Once more: every name is taken.
    let answer = place.call("fix", &args);
    assert!(
        answer
            .out
            .contains("Warning: Naming conflict (duplicates?): '")
    );
    assert!(answer.out.contains("\nConverted 0 DICOMs\n"));
    assert!(place.call("reproduce", &args).out.contains(&line));
    let answer = place.call("fix", &["-r", "y", "-o", "OUT", "IN"]);
    let assumed = format!("assuming '-f %t{SEP}%s_%p{SEP}%4r_%o.dcm'\n");
    assert!(
        answer
            .out
            .starts_with(&format!("renaming without output filename, {assumed}"))
    );
    let answer = place.call("fix", &["--progress", "2", "-b", "n", "-o", "OUT", "IN"]);
    let steps = answer
        .out
        .lines()
        .filter_map(|l| l.strip_prefix("Progress: "));
    let steps: Vec<f64> = steps.map(|s| s.parse().unwrap()).collect();
    assert_eq!((steps[0], steps[steps.len() - 1]), (0.0, 1.0));
    assert!(steps.is_sorted() && steps.len() > 4, "{steps:?}");
    assert_eq!(answer.out.matches(" required ").count(), 4);
}

/// An example of the names leaves nothing behind.
#[test]
fn an_example_makes_no_folder() {
    let place = Place::new();
    let answer = place.call("fix", &["-f", "larmorx_example/%h"]);
    let name = format!("larmorx_example{SEP}Unknown{SEP}1_MPRAGE.nii");
    assert!(
        answer.out.ends_with(&format!("'{name}'\n")),
        "{}",
        answer.out
    );
    assert!(!Path::new("larmorx_example").exists());
}

/// `--personal-details remove`: no name, date or number of the person in the names and files; what asks for
/// them is refused before a file is made. `keep` changes nothing.
#[test]
fn personal_details_are_removed() {
    let place = Place::new();
    let whole = ["-o", "OUT", "IN"];
    for mode in BOTH {
        let empty = |place: &Place| {
            for name in place.images() {
                std::fs::remove_file(Path::new(&place.at("out")).join(name)).unwrap();
            }
        };
        let mut left = Vec::new();
        for details in ["", "keep", "remove"] {
            let answer = place.call_for(mode, details, &whole);
            assert_eq!(answer.status, 0, "{}{}", answer.out, answer.err);
            left.push(place.images());
            for name in place.images().iter().filter(|n| n.ends_with(".json")) {
                let sidecar = std::fs::read_to_string(Path::new(&place.at("out")).join(name));
                let sidecar = sidecar.unwrap();
                assert!(!sidecar.contains("PatientName") && !sidecar.contains("PatientID"));
            }
            empty(&place);
        }
        assert_eq!(left[0], left[1]);
        // (the study's date and time)
        let day = "_20240102101010";
        assert!(left[0].iter().all(|name| name.contains(day)));
        let without: Vec<String> = left[0].iter().map(|n| n.replace(day, "")).collect();
        assert_eq!(left[2], without);
        for (args, said) in [
            (
                &["-f", "%s_%N"][..],
                "%N in the images' names (the person's name)",
            ),
            (
                &["-f", "%p%i"],
                "%i in the images' names (the person's number)",
            ),
            (&["-f", "%t"], "%t in the images' names"),
            (&["-ba", "n"], "sidecars that are not anonymous (-ba n)"),
            (&["-t", "y"], "text files with the person's name"),
            (&["-r", "y"], "copies of the DICOM files"),
        ] {
            let answer = place.call_for(mode, "remove", &[args, &whole[..]].concat());
            assert_eq!(answer.status, 1, "{args:?}");
            assert!(answer.err.contains(said), "{}", answer.err);
            assert_eq!(
                answer
                    .err
                    .lines()
                    .filter(|l| l.starts_with("error: "))
                    .count(),
                1
            );
            assert_eq!(place.images(), [""; 0]);
        }
        // The settings file's names too, and the sentence says where they come from.
        let ini = Path::new(&place.at("home")).join(".dcm2nii.ini");
        std::fs::write(&ini, "filename=%n_%s\n").unwrap();
        let answer = place.call_for(mode, "remove", &whole);
        assert_eq!(answer.status, 1);
        assert!(answer.err.contains(".dcm2nii.ini"), "{}", answer.err);
        let answer = place.call_for(mode, "remove", &["-f", "%s", "-o", "OUT", "IN"]);
        assert_eq!(answer.status, 0, "{}", answer.err);
        empty(&place);
        std::fs::remove_file(ini).unwrap();
    }
    let answer = place.call_for("fix", "hide", &whole);
    assert_eq!(answer.status, 1);
    assert!(
        answer.err.contains("LARMORX_PERSONAL_DETAILS must be"),
        "{}",
        answer.err
    );
}
