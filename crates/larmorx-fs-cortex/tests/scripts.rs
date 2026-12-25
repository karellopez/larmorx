// SPDX-License-Identifier: Apache-2.0
//! `bbregister` and `tkregister2_cmdl` on a subject made with whole numbers: a whole script on any number of threads, the steps in its log, the
//! messages and statuses, and the defects' two ways.

use std::collections::BTreeMap;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::Environment;

mod made;

use made::{Stream, made};

struct Run {
    status: i32,
    out: String,
    err: String,
    files: BTreeMap<String, Vec<u8>>,
}

/// The files under a folder, by their names from there.
fn files(at: &Path, from: &str, to: &mut BTreeMap<String, Vec<u8>>) {
    let Ok(list) = std::fs::read_dir(at) else {
        return;
    };
    for f in list {
        let f = f.expect("a file");
        let name = format!("{from}{}", f.file_name().to_string_lossy());
        if f.path().is_dir() {
            files(&f.path(), &format!("{name}/"), to);
        } else {
            to.insert(name, std::fs::read(f.path()).expect("read"));
        }
    }
}

/// A program with its words in a folder of its own, `@` the folder.
fn run(program: &str, words: &str, mode: UpstreamDefects, threads: usize) -> Run {
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir.path();
    made(at);
    std::fs::rename(at.join("s/mri/orig.mgh"), at.join("orig.mgh")).expect("moved");
    std::fs::create_dir(at.join("o")).expect("a folder");
    std::fs::create_dir(at.join("fs")).expect("a folder");
    std::fs::write(at.join("fs/sources.csh"), "").expect("written");
    let name = at.to_str().expect("a plain name").replace('\\', "/");
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.replace('@', &name).into_bytes())
        .collect();
    let env = Environment::from_pairs([
        ("FS_OMP_NUM_THREADS", threads.to_string()),
        ("SUBJECTS_DIR", name.clone()),
        ("FREESURFER_HOME", format!("{name}/fs")),
        ("FSLOUTPUTTYPE", "NIFTI_GZ".into()),
        ("TZ", "UTC".into()),
    ]);
    let (o, e) = (Stream::default(), Stream::default());
    let (out, err) = (Box::new(o.clone()), Box::new(e.clone()));
    let status = larmorx_fs_cortex::run(program, &args, env, mode, out, err);
    let text =
        |s: &Stream| String::from_utf8_lossy(&s.0.lock().expect("the text")).replace(&name, "@");
    let mut found = BTreeMap::new();
    files(&at.join("o"), "", &mut found);
    Run {
        status: status.expect("the program"),
        out: text(&o),
        err: text(&e),
        files: found,
    }
}

const BBR: &str = "--s s --mov @/mov.mgh --bold --reg @/o/r.dat --target-volume @/orig.mgh";
const QUICK: &str = "--nmax 1 --tol 1e-3 --tol1d 1e-2";

/// The registration, the costs and the array of a whole script do not depend on the threads; the log holds every step in its order.
#[test]
fn a_whole_script() {
    let words = format!(
        "{BBR} {QUICK} --init-reg @/start.dat --s s --lta @/o/r.lta --fslmat @/o/r.mat --initcost @/o/first --surf-cost @/o/cost --tmp @/o/tmp"
    );
    let one = run("bbregister", &words, Fix, 1);
    let end = one.out.len().saturating_sub(900);
    assert_eq!(one.status, 0, "{}{}", &one.out[end..], one.err);
    let log = String::from_utf8_lossy(&one.files["r.log"]).into_owned();
    let steps: Vec<&str> = log
        .lines()
        .filter(|l| !l.ends_with(' ') && l.contains(" --"))
        .filter_map(|l| l.split(' ').next())
        .filter(|w| w.starts_with("mri_") || w.starts_with("tkregister2"))
        .collect();
    assert_eq!(
        steps,
        [
            "mri_segreg",
            "mri_segreg",
            "tkregister2_cmdl",
            "tkregister2_cmdl"
        ]
    );
    assert!(log.starts_with("Logfile for bbregister\n"));
    assert!(log.contains("\nMinCost: ") && log.contains("\nbbregister Done\n"));
    let results = [
        "r.dat",
        "r.dat.mincost",
        "r.dat.param",
        "r.mat",
        "first",
        "tmp/bbr.pass1.dat",
        "tmp/reg.curopt.dat",
    ];
    for threads in [2, 5] {
        let r = run("bbregister", &words, Fix, threads);
        for f in results {
            assert!(r.files[f] == one.files[f], "{f} on {threads} threads");
        }
    }
}

#[test]
fn messages_of_the_script() {
    for (words, status, said) in [
        ("", 1, "Usage: bbregister --s <subj>"),
        ("--s x --version", 0, "bbregister 8.2.0\n"),
        ("--foo", 1, "ERROR: Flag --foo unrecognized.\n--foo\n"),
        ("--mov", 1, "ERROR: flag --mov requires one argument\n"),
        ("--mask a", 1, "ERROR: flag --mask requires two arguments\n"),
        ("--mov @/none", 1, "ERROR: cannot find @/none\n"),
        ("--mov @/mov.mgh --t2", 1, "ERROR: must spec a subject id\n"),
        (
            "--s none --mov @/mov.mgh --t2",
            1,
            "ERROR: cannot find none in @\n",
        ),
        ("--s s --t2", 1, "ERROR: must spec an movput vol\n"),
        (
            "--s s --mov @/mov.mgh",
            1,
            "ERROR: you must specify a contrast.\n use --bold",
        ),
        (
            "--s s --mov @/mov.mgh --t2",
            1,
            "ERROR: must spec an output reg file",
        ),
        (
            "--s s --mov @/mov.mgh --t2 --reg r --frame 1 --mid-frame",
            1,
            "ERROR: cannot --frame AND",
        ),
        (
            "--s s --mov @/mov.mgh --t2 --reg r --init-best --init-best-coreg",
            1,
            "ERROR: must use more",
        ),
    ] {
        for mode in [Fix, Reproduce] {
            let r = run("bbregister", words, mode, 1);
            assert_eq!(r.status, status, "{words}: {}", r.out);
            assert!(r.out.starts_with(said), "{words}: {}", r.out);
        }
    }
    let r = run("bbregister", &format!("{BBR} --init-spm"), Fix, 1);
    assert!(
        r.status == 1
            && r.err
                .contains("larmorx does not have a clean room of spmregister yet")
    );
    assert!(r.files.is_empty());
}

/// Each defect's two ways: the statuses by default and with `reproduce`.
#[test]
fn the_script_corrected() {
    let header = format!("{BBR} --t1 {QUICK} --init-reg @/start.dat --s s --no-pass1 --subsamp 5");
    for (words, fix, reproduce) in [
        ("--cost-fail 1e-3", 1, 0),
        ("--cost-fail 0.001", 1, 1),
        ("--cost-fail 1e3", 0, 0),
        ("--label @/none-version", 1, 0),
    ] {
        let both = [Fix, Reproduce].map(|m| run("bbregister", &format!("{header} {words}"), m, 1));
        assert_eq!(both.map(|r| r.status), [fix, reproduce], "{words}");
    }
    let zeros = |mode| {
        let r = run(
            "bbregister",
            &format!("{header} --no-include-zero-voxels"),
            mode,
            1,
        );
        r.out.contains("--include-zero-voxels --target-volume")
    };
    assert_eq!([Fix, Reproduce].map(zeros), [false, true]);
}

/// The numbers after a title, row by row.
fn matrix(text: &str, title: &str) -> Vec<f64> {
    let at = text
        .find(title)
        .unwrap_or_else(|| panic!("no {title} in {text}"));
    let rows = text[at..].lines().skip(1).take(4);
    rows.flat_map(|l| {
        l.trim_end_matches(';')
            .split_whitespace()
            .map(|w| w.parse().expect("a number"))
            .collect::<Vec<f64>>()
    })
    .collect()
}

/// A registration written in every form and read again is the same registration.
#[test]
fn every_form_leads_back() {
    let given = "--mov @/mov.mgh --targ @/orig.mgh --s s";
    let forms =
        "--reg @/o/r.dat --ltaout @/o/r.lta --fslregout @/o/r.mat --xfmout @/o/r.xfm --det @/o/det";
    let first = run(
        "tkregister2_cmdl",
        &format!("{given} --int @/map.mgh @/start.dat {forms}"),
        Fix,
        1,
    );
    assert_eq!(first.status, 0, "{}{}", first.out, first.err);
    let r = matrix(&first.out, "RegMat");
    assert!(
        r.iter()
            .zip([1.0, 0.0, 0.0, 1.25, 0.0, 0.0, 1.0, -0.5])
            .all(|(a, b)| (a - b).abs() < 1e-4)
    );
    assert_eq!(first.files["det"], b"1.000000\n");
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir
        .path()
        .to_str()
        .expect("a plain name")
        .replace('\\', "/");
    for (name, option) in [("r.lta", "--lta"), ("r.mat", "--fsl"), ("r.xfm", "--xfm")] {
        std::fs::write(dir.path().join(name), &first.files[name]).expect("written");
        let words = format!("{given} {option} {at}/{name} --reg @/o/again.dat");
        let again = run("tkregister2_cmdl", &words, Fix, 1);
        assert_eq!(again.status, 0, "{name}: {}{}", again.out, again.err);
        let same = matrix(&again.out, "RegMat")
            .iter()
            .zip(&r)
            .all(|(a, b)| (a - b).abs() < 2e-4);
        assert!(same, "{name}: {}", again.out);
    }
}

#[test]
fn messages_of_tkregister2() {
    let given = "--mov @/mov.mgh --targ @/orig.mgh";
    for (words, fix, reproduce, said) in [
        ("", 1, 1, "USAGE: tkregister2_cmdl"),
        ("--foo", 255, 255, "ERROR: Option --foo unknown"),
        ("-mov", 255, 255, "Did you really mean --mov ?"),
        ("--rot 1", 255, 255, "ERROR: --rot flag needs 3 arguments"),
        ("--size", 255, 139, ""),
        ("G", 1, 1, "ERROR: no registration file specified"),
        ("G --reg @/none.dat", 1, 1, "ERROR: reading @/none.dat"),
        (
            "G --regheader --reg @/none/r.dat",
            1,
            0,
            "register: ### can't create file @/none/r.dat",
        ),
        ("G --regheader --reg @/o/r.dat --det @/none/d", 1, 139, ""),
        (
            "G --regheader --reg @/o/r.dat --rot 1 2 3",
            0,
            252,
            "Applying rotation matrix (R=M*R)",
        ),
        (
            "G --regheader --reg @/o/r.dat --plane x",
            1,
            1,
            "ERROR: orientation x unrecognized",
        ),
    ] {
        let words = words.replace('G', given);
        for (mode, status) in [(Fix, fix), (Reproduce, reproduce)] {
            let r = run("tkregister2_cmdl", &words, mode, 1);
            assert_eq!(r.status, status, "{words}: {}{}", r.out, r.err);
            assert!(
                (r.out.clone() + &r.err).contains(said),
                "{words}: {}{}",
                r.out,
                r.err
            );
        }
    }
}
