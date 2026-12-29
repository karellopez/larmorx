// SPDX-License-Identifier: Apache-2.0
//! `mris_preproc` on a group of subjects made with whole numbers: the hashes of what FreeSurfer's script says and writes too (each compared on
//! Linux x64 by `validation/investigations/freesurfer-cleanroom-cortex/golden.py`), any number of threads and every vector width, a user's own folder, a
//! subject that fails among others, the messages, and the defects' two ways. Every name is absolute (on Windows with its drive).

use std::collections::BTreeMap;
use std::path::Path;

mod made;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use larmorx_fs_core::files::Here;
use sha2::{Digest, Sha256};

use made::Stream;
use made::values::more;

struct Run {
    status: i32,
    out: String,
    err: String,
    files: BTreeMap<String, Vec<u8>>,
}

/// The group: `s`, `t` and `u` (as many vertices as `s`, its sphere turned), `fsaverage` (as `t`), `s` mirrored; the intracranial volumes, a volume's
/// registrations, maps made before, lists of subjects, folders of the user's own.
fn group(at: &Path) {
    more(at);
    let copy = |from: &str, to: &str| {
        let to = at.join(to);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::copy(at.join(from), to).expect("copied");
    };
    let write = |name: &str, text: &str| {
        let to = at.join(name);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::write(to, text).expect("written");
    };
    for f in [
        "surf/lh.sphere.reg",
        "surf/lh.white",
        "surf/lh.orig",
        "label/lh.cortex.label",
    ] {
        copy(&format!("t/{f}"), &format!("fsaverage/{f}"));
        copy(&format!("s/{f}"), &format!("u/{f}"));
        copy(&format!("s/{f}"), &format!("s/xhemi/{f}"));
    }
    copy("t/surf/lh.sphere.reg", "u/surf/lh.sphere.reg");
    copy("t/surf/lh.sphere.reg", "s/xhemi/surf/lh.sphere.reg");
    for s in ["s", "u", "s/xhemi"] {
        copy("s/surf/lh.thickness", &format!("{s}/surf/lh.area"));
        copy("s/surf/lh.thickness", &format!("{s}/surf/lh.size"));
        copy("v.mgh", &format!("{s}/label/lh.codes.mgh"));
        write(
            &format!("{s}/stats/aseg.stats"),
            "# Measure EstimatedTotalIntraCranialVol, eTIV, Estimated Total Intracranial Volume, 1536.0, mm^3\n",
        );
    }
    copy("s/surf/lh.thickness", "u/surf/lh.thickness");
    copy("s/surf/lh.thickness", "s/xhemi/surf/lh.thickness");
    copy("odd.mgh", "s/surf/lh.made.mgh");
    copy("v.mgh", "u/surf/lh.made.mgh");
    let rows = "0 -1 0 0.5\n1 0 0 -1\n0 0 1 0.25\n0 0 0 1\n";
    write("s.dat", &format!("s\n2\n2\n0.1\n{rows}round\n"));
    write("u.dat", &format!("u\n2\n2\n0.1\n{rows}round\n"));
    write("list", "s u\n\n  s\n");
    write("list-windows", "s\r\nu\r\n");
    write(
        "group.fsgd",
        "GroupDescriptorFile 1\nClass Main\nInput s Main 30\nInput u Main 40\n",
    );
    write("table", "fsid age\n# t 3\ns 30\n\nu 40\n");
    write("own/mine.txt", "mine\n");
    write("own/more/mine.txt", "mine\n");
    // (a subject without a surface)
    write("v/surf/none", "");
    write("sources.csh", "");
    write("build-stamp.txt", "a stamp\n");
}

/// What the machine and the moment say.
const OWN: [&str; 6] = [
    "larmorx: ",
    "cd ",
    "sysname ",
    "hostname ",
    "machine ",
    "user ",
];

/// The text without what the machine and the moment say: the system's line (after the empty line after the script's own), dates, the
/// process's number, a file's user and time, the place itself.
fn steady(text: &str) -> String {
    let mut to = String::new();
    let (mut script, mut folder) = (0, false);
    for line in text.split_inclusive('\n') {
        if line.contains("bin/mris_preproc ") {
            script = 3;
            to += "mris_preproc ";
            to += line.split_once("bin/mris_preproc ").expect("the script").1;
            continue;
        }
        script = u32::saturating_sub(script, 1);
        // (the folder the program was started in: the line after the first one of the temporary folder)
        let here = std::mem::replace(&mut folder, line.starts_with("tmpdir is "));
        if here && !line.starts_with("Src ") {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let day = |w: &str| ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].contains(&w);
        if script == 1 || OWN.iter().any(|own| line.starts_with(own)) {
            continue;
        }
        if words.len() == 6 && day(words[0]) {
            to += "<date>\n";
        } else if line.starts_with("#@# ") {
            to += &words[..3].join(" ");
            to += "\n";
        } else if words.len() == 9 && line.starts_with("-r") {
            to += &format!("{} {}\n", words[4], words[8]);
        } else {
            to += line;
        }
    }
    let mut parts = to.split("tmp.mris_preproc.");
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for p in parts {
        plain += "tmp.mris_preproc.*";
        plain += p.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    plain
}

/// The files under a folder, by their names from there.
fn files(at: &Path, from: &str, to: &mut BTreeMap<String, Vec<u8>>) {
    for f in std::fs::read_dir(at).expect("a folder") {
        let f = f.expect("a file");
        let name = format!("{from}{}", f.file_name().to_string_lossy());
        if f.path().is_dir() {
            to.insert(format!("{name}/"), Vec::new());
            files(&f.path(), &format!("{name}/"), to);
        } else {
            to.insert(name, std::fs::read(f.path()).expect("read"));
        }
    }
}

/// A call in a folder of its own, `@` the folder: what it says, and the files it made, changed or took away (`gone`).
fn call(words: &str, mode: UpstreamDefects, threads: usize) -> Run {
    call_from(words, mode, threads, false)
}

/// The same; `inside`: the names without the folder's, from the folder as the program's own.
fn call_from(words: &str, mode: UpstreamDefects, threads: usize, inside: bool) -> Run {
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir.path();
    group(at);
    std::fs::create_dir(at.join("o")).expect("a folder");
    let mut before = BTreeMap::new();
    files(at, "", &mut before);
    let name = at.to_str().expect("a plain name").replace('\\', "/");
    let words: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| match inside {
            true => w.replace("@/", "").into_bytes(),
            false => w.replace('@', &name).into_bytes(),
        })
        .collect();
    let env = Environment::from_pairs([
        ("OMP_NUM_THREADS", threads.to_string().as_str()),
        ("SUBJECTS_DIR", &name),
        ("FREESURFER_HOME", &name),
        ("TZ", "UTC"),
    ]);
    let (o, e) = (Stream::default(), Stream::default());
    let (out, err) = (Box::new(o.clone()), Box::new(e.clone()));
    let here = match inside {
        true => Here::at(name.as_bytes()).expect("the folder"),
        false => Here::default(),
    };
    let status = here.enter(|| larmorx_fs_cortex::run("mris_preproc", &words, env, mode, out, err));
    let plain = |b: &[u8]| {
        steady(
            &String::from_utf8_lossy(b)
                .replace('\0', "")
                .replace(&name, "@"),
        )
    };
    let of = |s: &Stream| plain(&s.0.lock().expect("the text"));
    let mut found = BTreeMap::new();
    files(at, "", &mut found);
    let mut made: BTreeMap<String, Vec<u8>> = found
        .iter()
        .filter(|(n, b)| before.get(*n) != Some(b))
        .map(|(n, b)| match n.ends_with(".log") {
            true => (n.clone(), plain(b).into_bytes()),
            false => (steady(n), b.clone()),
        })
        .collect();
    let gone = before.keys().filter(|n| !found.contains_key(*n));
    made.extend(gone.map(|n| (n.clone(), b"gone".to_vec())));
    Run {
        status: status.expect("the program"),
        out: of(&o),
        err: of(&e),
        files: made,
    }
}

fn hash(r: &Run) -> String {
    let mut h = Sha256::new();
    h.update(r.status.to_le_bytes());
    h.update(&r.out);
    h.update(&r.err);
    for (name, b) in &r.files {
        h.update(name);
        h.update(b);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

const TWO: &str = "--s s --s u --hemi lh --o @/o/a.mgh";

/// The cases, `@` the folder: the options, the hash.
fn cases() -> Vec<(String, &'static str)> {
    let two = |more: &str| format!("{TWO} {more}");
    vec![
        (
            two("--meas thickness"),
            "4c022d1f70362976d4cc9ab98c23985512c3e78b885549c0ac0cd4967af74649",
        ),
        (
            two("--meas area --etiv --mean --fwhm 9 --nolog"),
            "7b805f9cfc25ef31fc8af04289f0605686d5df330bd13bf69731cf83ed036d25",
        ),
        (
            two(
                "--meas thickness --area white --target t --srcsurfreg sphere.reg --niters-src 2 --cache-out k",
            ),
            "63ff2dc207d4995e44ca148466fd5f903b864566c762f89845caaca4785d361a",
        ),
        (
            "--f @/list --hemi lh --meas size --o @/o/a.nii --std --no-cortex-only --nocleanup"
                .into(),
            "71d71dd720f410e5ed35ea015a81e5f6b4cd58c4d8006f6c7c616695e21d848b",
        ),
        (
            "--s s --hemi lh --meas thickness --xhemi --paired-diff-norm --o @/o/deep/a.mgh".into(),
            "bb3ef2e8c20458402fd2c51f5542d5e380fd2cedd596e2417d143eef02a8bd0d",
        ),
        (
            "--iv @/mov.mgh @/s.dat --iv @/mov.mgh @/u.dat --hemi lh --o @/o/a.mgh --projfrac 0.5"
                .into(),
            "78c479b1373e53eac982f3f726095e9c11112dde6c72f3fcfb660bd2b97dde32",
        ),
        (
            two("--cache-in made --paired-diff --niters 3"),
            "13eea9a7bebcfb1c9ee884e574bc9451c319a0f001376fb6716d8e414532be17",
        ),
        (
            two("--label codes.mgh --cache-out k --cache-out-only @/w --log @/o/x.log --mgh"),
            "03561d5c6dde9213494ff19063f383b931ea1b27eb5dd9aff58ebd976286f6a4",
        ),
        (
            two("--is @/v.mgh --is @/odd.mgh --no-prune --log @/o/my.log --tmpdir @/own"),
            "d5764d373bc8ccd6c28617bd581d3e59d3b19a2acd1affcf3c6bedd0816ac36e",
        ),
        (
            "--qdec @/table --hemi lh --meas area --no-jac --o @/o/a.mgh --surfreg none".into(),
            "27fc00c62dbf345c3eb0ba1b3e94fb09d892511e970cddd9a19ffccf44da8d67",
        ),
    ]
}

/// The hashes; `FS_CORTEX_GOLDEN=record` prints them, `FS_CORTEX_GOLDEN_DUMP=<folder>` writes each case for `golden.py`.
#[test]
fn golden() {
    let record = std::env::var_os("FS_CORTEX_GOLDEN").is_some();
    let mut wrong = Vec::new();
    for (k, (words, expected)) in cases().iter().enumerate() {
        let r = call(words, Reproduce, 2);
        let h = hash(&r);
        if let Some(dump) = std::env::var_os("FS_CORTEX_GOLDEN_DUMP") {
            let to = Path::new(&dump).join(format!("p{k:02}"));
            std::fs::create_dir_all(&to).expect("a folder");
            group(&to);
            for (name, b) in &r.files {
                let to = to.join("mine").join(name);
                std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
                match name.ends_with('/') {
                    true if b.is_empty() => std::fs::create_dir_all(to).expect("made"),
                    true => {}
                    false => std::fs::write(to, b).expect("written"),
                }
            }
            let said = format!(
                "{words}\n=====\n{}\n=====\n{}\n=====\n{}",
                r.status, r.out, r.err
            );
            std::fs::write(to.join("said"), said).expect("written");
            std::fs::write(to.join("program"), "mris_preproc").expect("written");
        }
        if record {
            println!("GOLDEN {h}");
        } else if h != *expected {
            wrong.push(format!("{k}: {h}\n{}{}", r.out, r.err));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One answer for every number of threads and every vector width: the lines in the subjects' order too.
#[test]
fn one_answer() {
    for (words, _) in &cases() {
        let one = call(words, Fix, 1);
        let same = |r: &Run| r.status == one.status && r.out == one.out && r.files == one.files;
        for threads in [2, 3, 8] {
            assert!(
                same(&call(words, Fix, threads)),
                "{words}: {threads} threads"
            );
        }
        for width in [Width::Ordinary, Width::Avx2] {
            wide::limit(width);
            let r = call(words, Fix, 1);
            wide::limit(Width::Avx512);
            assert!(same(&r), "{words}: {width:?}");
        }
    }
}

/// Relative names from a folder of the program's own (`files::Here`), whichever thread a subject's steps run on.
#[test]
fn a_folder_of_its_own() {
    for words in [
        "--s s --s u --hemi lh --meas thickness --o @/o/a.mgh --tmpdir @/new",
        "--iv @/mov.mgh @/s.dat --iv @/mov.mgh @/u.dat --hemi lh --o @/o/a.mgh",
    ] {
        let whole = call(words, Fix, 1);
        assert_eq!(whole.status, 0, "{words}: {}{}", whole.out, whole.err);
        for threads in [1, 4] {
            let r = call_from(words, Fix, threads, true);
            assert_eq!(r.status, 0, "{words}, {threads}: {}{}", r.out, r.err);
            assert!(r.files.keys().eq(whole.files.keys()), "{words}, {threads}");
        }
    }
}

/// FS-2396: a folder of the user's own is never removed by default, nor what it holds; the run's own files are. FreeSurfer's script
/// removes it whole.
#[test]
fn the_users_folder_stays() {
    let one = "--s s --hemi lh --meas thickness";
    for words in [
        format!("{one} --o @/o/a.mgh --tmpdir @/own"),
        format!("{one} --o @/o/a.mgh --tmpdir @/own --cleanup --mgz"),
        format!("{one} --cache-out-only @/own --cache-out k --log @/o/a.log"),
        format!("{one} --cache-out-only @/own --log @/o/a.log"),
        "--iv @/mov.mgh @/s.dat --hemi lh --o @/o/a.mgh --tmpdir @/own".into(),
        "--s s --hemi lh --cache-in made --o @/o/a.mgh --tmpdir @/own".into(),
    ] {
        for threads in [1, 4] {
            let r = call(&words, Fix, threads);
            assert_eq!(r.status, 0, "{words}: {}{}", r.out, r.err);
            let own: Vec<&String> = r.files.keys().filter(|n| n.starts_with("own")).collect();
            assert!(own.is_empty(), "{words}: {own:?}");
            assert!(r.err.is_empty(), "{words}: {}", r.err);
            let r = call(&words, Reproduce, threads);
            let gone = ["own/", "own/mine.txt", "own/more/", "own/more/mine.txt"];
            assert!(gone.iter().all(|n| r.files[*n] == b"gone"), "{words}");
        }
    }
    // kept with what the run made where that is asked for; a folder of the run's own is removed
    let r = call(
        &format!("{one} --o @/o/a.mgh --tmpdir @/own --nocleanup"),
        Fix,
        1,
    );
    assert_eq!(
        r.files
            .keys()
            .filter(|n| n.starts_with("own"))
            .collect::<Vec<_>>(),
        ["own/s.1.mgh"]
    );
    let r = call(&format!("{one} --o @/o/a.mgh --tmpdir @/new/deep"), Fix, 1);
    let new: Vec<&String> = r.files.keys().filter(|n| n.starts_with("new")).collect();
    assert_eq!(new, ["new/"]);
}

/// A subject that fails among others: the script ends there, and nothing is left of the subjects after it, on any number of threads.
#[test]
fn a_subject_that_fails() {
    for words in [
        "--s s --s u --s v --s s/xhemi --s s --hemi lh --is @/v.mgh --is @/v.mgh --is @/v.mgh --is @/v.mgh --is @/v.mgh --cache-out k --o @/o/a.mgh",
        "--s s --s v --s u --s s --hemi lh --is @/v.mgh --is @/v.mgh --is @/v.mgh --is @/v.mgh --cache-out made --o @/o/a.mgh",
        "--s u --s t --s s --hemi lh --is @/v.mgh --is @/tk.dat --is @/v.mgh --cache-out made --o @/o/a.mgh",
        "--s u --s t --s s --hemi lh --meas thickness --etiv --o @/o/a.mgh",
        "--iv @/mov.mgh @/s.dat --iv @/tk.dat @/u.dat --iv @/mov.mgh @/s.dat --iv @/mov.mgh @/u.dat --hemi lh --nocleanup --o @/o/a.mgh",
    ] {
        let one = call(words, Fix, 1);
        assert_eq!(one.status, 1, "{words}: {}", one.out);
        for threads in [2, 3, 8] {
            let r = call(words, Fix, threads);
            assert!(
                r.status == 1 && r.out == one.out,
                "{words}: {threads} threads: {}",
                r.out
            );
            let names = |r: &Run| r.files.keys().cloned().collect::<Vec<_>>();
            assert_eq!(names(&r), names(&one), "{words}: {threads} threads");
            assert!(r.files == one.files, "{words}: {threads} threads");
        }
    }
}

/// Each call by default beside FreeSurfer's: the statuses, and whether the files are the same.
#[test]
fn corrected() {
    let one = "--s s --hemi lh --o @/o/a.mgh";
    let iv = "--iv @/mov.mgh @/s.dat --hemi lh --o @/o/a.mgh";
    for (words, statuses) in [
        (format!("{one} --area white"), [0, 1]),
        (format!("{one} --tal-xyz white"), [0, 1]),
        (format!("{iv} --projfrac-max 0 1 0.5"), [0, 1]),
        (format!("{iv} --projfrac-avg 0 1 0.5"), [0, 0]),
        (format!("{one} --label codes --srcfmt mgh"), [1, 1]),
        (format!("{one} --is @/v.mgh --xhemi"), [1, 1]),
        (format!("{iv} --xhemi"), [1, 1]),
        (
            "--f @/list-windows --hemi lh --meas area --o @/o/a.mgh".into(),
            [0, 1],
        ),
    ] {
        let both = [Fix, Reproduce].map(|m| call(&words, m, 1));
        assert_eq!(
            [both[0].status, both[1].status],
            statuses,
            "{words}: {}",
            both[0].out
        );
        assert!(
            both[0].files != both[1].files || statuses == [1, 1],
            "{words}"
        );
    }
    // the maps that are there: passed over
    let words = "--s s --s u --hemi lh --meas thickness --cache-out made --cache-out-update @/w --log @/o/log";
    let [own, all] = [Fix, Reproduce].map(|m| call(words, m, 2).files);
    assert!(!own.contains_key("s/surf/lh.made.mgh") && all.contains_key("s/surf/lh.made.mgh"));
}

#[test]
fn messages() {
    let one = "--s s --hemi lh --o @/o/a.mgh";
    for (words, status, said) in [
        ("", 1, "\nUSAGE: mris_prepoc\n"),
        ("--version", 0, "mris_preproc 8.2.0\n"),
        ("--foo", 1, "ERROR: flag --foo not recognized\n"),
        ("--s", 1, "ERROR: flag --s requires one argument\n"),
        ("--iv a", 1, "ERROR: flag --iv requires two arguments\n"),
        ("--is @/none", 1, "ERROR: cannot find @/none\n"),
        (
            "--o @/o/a.xyz",
            1,
            "ERROR: format for @/o/a.xyz not recognized\n",
        ),
        ("--hemi lh", 1, "ERROR: no subjects specified\n"),
        ("--s s", 1, "ERROR: no source hemi specified\n"),
        ("--s s --hemi lh", 1, "ERROR: no output specified\n"),
        (one, 1, "ERROR: no input specified\n"),
        (
            &format!("{one} --target none"),
            1,
            "ERROR: cannot find none in @\n",
        ),
        (
            &format!("{one} --meas none"),
            1,
            "ERROR: cannot find @/s/surf/lh.none\n",
        ),
        (
            &format!("{one} --meas area --mean --std"),
            1,
            "ERROR: cannot specify both --mean and --std\n",
        ),
        (
            &format!("{one} --meas area --paired-diff"),
            1,
            "ERROR: need an even number of subjects with --paired-diff\n",
        ),
        (
            &format!("{one} --sf @/list --offset"),
            1,
            "ERROR: need to specify --analysis with --sf\n",
        ),
        (
            &format!("{one} --meas area --tmpdir @/v.mgh"),
            1,
            "ERROR: creating @/v.mgh\n",
        ),
        (
            &format!("{one} --meas area --dontrun"),
            0,
            "INFO: turning on jacobican correction\n",
        ),
        (
            &format!("{one} --meas area --log @/none/log"),
            1,
            "tee: @/none/log: ",
        ),
    ] {
        let r = call(words, Fix, 1);
        assert_eq!(r.status, status, "{words}: {}{}", r.out, r.err);
        assert!(
            r.out.contains(said) || r.err.contains(said),
            "{words}: {}{}",
            r.out,
            r.err
        );
    }
}
