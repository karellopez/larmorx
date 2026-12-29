// SPDX-License-Identifier: Apache-2.0
//! The scripts in a folder of their own: what they print, what they leave, in both modes, and the same files for any number of threads.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::Environment;

#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Write for Kept {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Kept {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

/// A script's exit status and its two streams; `@` in an argument or a variable is the folder.
fn run(
    at: &Path,
    mode: UpstreamDefects,
    env: &[(&str, &str)],
    line: &str,
) -> (i32, String, String) {
    let folder = at.to_str().unwrap().replace('\\', "/");
    let named = |w: &str| w.replace('@', &folder).into_bytes();
    let mut words = line.split(' ').filter(|w| !w.is_empty());
    let script = words.next().unwrap();
    let args: Vec<Vec<u8>> = words.map(named).collect();
    let first = [
        ("SUBJECTS_DIR", "@"),
        ("FREESURFER_HOME", "@/fs"),
        ("FREESURFER", "@/fs"),
        ("TZ", "UTC"),
        ("HOST", "here"),
        ("FS_TIME_ALLOW", "0"),
    ];
    let all = first
        .iter()
        .chain(env)
        .map(|(k, v)| (k.as_bytes().to_vec(), named(v)));
    let (out, err) = (Kept::default(), Kept::default());
    let streams = (Box::new(out.clone()), Box::new(err.clone()));
    let status = larmorx_fs_scripts::run(
        script,
        &args,
        Environment::from_pairs(all),
        mode,
        streams.0,
        streams.1,
    );
    let plain = |k: Kept| k.text().replace(&folder, "@");
    (status.unwrap(), plain(out), plain(err))
}

/// A folder with a subject `s` that has empty surfaces, FreeSurfer's own as `fs`.
fn folder() -> tempfile::TempDir {
    let at = tempfile::tempdir().unwrap();
    for d in [
        "s/surf",
        "s/scripts",
        "s/mri",
        "s/label",
        "fs/etc",
        "b/surf",
    ] {
        fs::create_dir_all(at.path().join(d)).unwrap();
    }
    for side in ["lh", "rh"] {
        for name in ["curv", "sulc", "smoothwm", "sphere", "white.preaparc"] {
            fs::write(at.path().join(format!("s/surf/{side}.{name}")), "x").unwrap();
        }
    }
    fs::write(at.path().join("s/mri/aseg.presurf.mgz"), "x").unwrap();
    fs::write(
        at.path().join("fs/etc/global-expert-options.v8.txt"),
        "mris_register -n 1\n",
    )
    .unwrap();
    fs::write(at.path().join("fs/sources.csh"), "").unwrap();
    at
}

/// The lines that hold a text.
fn lines<'a>(text: &'a str, with: &str) -> Vec<&'a str> {
    text.lines().filter(|l| l.contains(with)).collect()
}

#[test]
fn surfreg_commands() {
    let at = folder();
    let call = "rca-surfreg --s s --lh --dontrun --tif-path a --tif-name t";
    let (status, out, err) = run(at.path(), Fix, &[], call);
    let own =
        " mris_register -curv -threads 1 -n 1 @/s/surf/lh.sphere a/lh.t @/s/surf/lh.sphere.reg ";
    assert_eq!((status, lines(&out, "mris_register")), (0, vec![own]));
    assert!(err.contains("FS-2138") && !err.contains("FS-2136"), "{err}");
    let (_, out, err) = run(at.path(), Reproduce, &[], call);
    let theirs =
        " mris_register -curv -threads 1 @/s/surf/lh.sphere -n 1 a/lh.t @/s/surf/lh.sphere.reg ";
    assert_eq!(lines(&out, "mris_register"), [theirs]);
    assert!(err.contains("reproduced"), "{err}");
    // (the time point of a base: from the base's registration on; without version 8's options)
    let (_, out, _) = run(
        at.path(),
        Fix,
        &[("FS_V8_XOPTS", "0"), ("OMP_NUM_THREADS", "3")],
        &format!("{call} --long b --usenoneg"),
    );
    let long = " mris_register -curv -threads 3 -remove_negative 1 -nosulc -norot @/b/surf/lh.sphere.reg a/lh.t @/s/surf/lh.sphere.reg ";
    assert_eq!(lines(&out, "mris_register"), [long]);
    let logs = fs::read_dir(at.path().join("s/scripts")).unwrap().count();
    assert!(logs >= 1);
}

#[test]
fn surfreg_ends_before_it_writes() {
    let at = folder();
    let ends = [
        ("rca-surfreg", Fix, 1, "register surface to fsaverage"),
        ("rca-surfreg --lh", Fix, 1, "ERROR: must spec subject\n"),
        ("rca-surfreg --s none", Fix, 1, "ERROR: cannot find none\n"),
        (
            "rca-surfreg --s s --long none",
            Fix,
            1,
            "ERROR: cannot find none\n",
        ),
        (
            "rca-surfreg --s s --long none",
            Reproduce,
            1,
            "ERROR: cannot find s\n",
        ),
        (
            "rca-surfreg --s s --threads x",
            Fix,
            1,
            "ERROR: --threads x: not a number of threads\n",
        ),
        ("rca-surfreg --s -version", Fix, 0, "$Id$\n"),
        (
            "rca-surfreg --bogus 1",
            Fix,
            1,
            "ERROR: Flag --bogus unrecognized.\n--bogus 1\n",
        ),
    ];
    for (line, mode, status, text) in ends {
        let (code, out, _) = run(at.path(), mode, &[], line);
        assert!(
            code == status && out.contains(text),
            "{line}: {code}, {out}"
        );
    }
    assert_eq!(
        fs::read_dir(at.path().join("s/scripts")).unwrap().count(),
        0
    );
    let (code, _, err) = run(at.path(), Fix, &[], "rca-surfreg --s s --josa --lh --nolog");
    assert!(
        code == 1 && err.contains("does not have a clean room of josareg yet"),
        "{err}"
    );
}

/// Without FreeSurfer's folder the atlases are asked of larmorx's data cache; nothing is fetched here, so the script says what is missing and
/// writes nothing. With `reproduce` it ends as FreeSurfer's does.
#[test]
fn surfreg_without_freesurfer() {
    let at = folder();
    let env = [
        ("FREESURFER_HOME", ""),
        ("LARMORX_OFFLINE", "1"),
        ("LARMORX_DATA_DIR", "@/data"),
    ];
    let (code, out, err) = run(at.path(), Fix, &env, "rca-surfreg --s s --rh --threads 1");
    assert_eq!((code, &out[..]), (1, ""), "{err}");
    let atlas = "average/rh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif";
    assert!(err.contains(&format!("ERROR: {atlas}")), "{err}");
    assert!(err.contains("`larmorx fetch`"), "{err}");
    let logs = fs::read_dir(at.path().join("s/scripts")).unwrap();
    assert_eq!(logs.count(), 0);
}

#[test]
fn cortex_commands() {
    let at = folder();
    let (status, out, _) = run(
        at.path(),
        Fix,
        &[],
        "label-cortex --s s --rh --dontrun --hip-amyg --o @/o",
    );
    let own = |k: u8, name: &str| {
        format!(
            "mri_label2label --label-cortex @/s/surf/rh.white.preaparc @/s/mri/aseg.presurf.mgz {k} @/o/rh.{name}.label"
        )
    };
    // (the labels' folder by its real name, which may be another; macOS's holds the given one, which `run` has made `@`
    // already where it stands with these separators: on Windows it is made `@` here, in both texts)
    let given = at.path().to_str().unwrap().replace('\\', "/");
    let real = fs::canonicalize(at.path().join("o")).unwrap();
    let real = real
        .to_str()
        .unwrap()
        .replace(r"\\?\", "")
        .replace('\\', "/")
        .replace(&given, "@");
    let out = out.replace('\\', "/").replace(&given, "@");
    let out = out.replace(&real, "@/o");
    assert_eq!(
        (status, lines(&out, "mri_label2label")),
        (
            0,
            vec![&own(1, "cortex+hipamyg")[..], &own(0, "cortex")[..]]
        )
    );
    // everything made: nothing to do, and no log
    for name in ["lh.cortex.label", "rh.cortex.label"] {
        fs::write(at.path().join("s/label").join(name), "made").unwrap();
    }
    let (status, out, _) = run(at.path(), Fix, &[], "label-cortex --s s");
    assert!(
        status == 0 && out.ends_with("INFO: label-cortex: no changes made\n"),
        "{out}"
    );
    assert_eq!(
        fs::read_dir(at.path().join("s/scripts/log"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn labels_merged() {
    let at = folder();
    let label = |name: &str, text: &str| fs::write(at.path().join(name), text).unwrap();
    label("la", "#!ascii   label , a\n2\n1  0 0 0 0\n2  0 0 0 0\n");
    label("lb", "b\n1\n3  0 0 0 0");
    label("lc", "c\nword\n4  0 0 0 0\n");
    let merged = |mode, line: &str| {
        let answer = run(
            at.path(),
            mode,
            &[],
            &format!("mri_mergelabels {line} -o @/sub/m"),
        );
        (
            answer.0,
            fs::read_to_string(at.path().join("sub/m")).unwrap_or_default(),
        )
    };
    assert_eq!(merged(Fix, "-i @/lc -i @/la"), (1, String::new()));
    let whole = "b\n3\n3  0 0 0 0\n1  0 0 0 0\n2  0 0 0 0\n";
    assert_eq!(merged(Fix, "-i @/lb -i @/la"), (0, whole.to_owned()));
    let joined = whole.replace("0 0 0 0\n1", "0 0 0 01");
    assert_eq!(merged(Reproduce, "-i @/lb -i @/la"), (0, joined));
    let counted = "#!ascii label , a\n2\n1  0 0 0 0\n2  0 0 0 0\n4  0 0 0 0\n";
    assert_eq!(
        merged(Reproduce, "-i @/la -i @/lc"),
        (0, counted.to_owned())
    );
}

/// FS-1972: the message about a program that is not on the `PATH`, and none where it is.
#[test]
fn a_program_that_is_not_there() {
    let at = folder();
    let said = |mode, path: &str| run(at.path(), mode, &[("PATH", path)], "mri_mergelabels").2;
    let message = |text: String| text.contains("getpwdcmd: Command not found.");
    assert!(message(said(Reproduce, "@/fs/bin")));
    assert!(!message(said(Fix, "@/fs/bin")));
    fs::create_dir_all(at.path().join("fs/bin")).unwrap();
    fs::write(at.path().join("fs/bin/getpwdcmd"), "").unwrap();
    assert!(!message(said(Reproduce, "@/fs/bin")));
}

/// Without FreeSurfer's folder (FS-2023): its end with `reproduce`, the work by default.
#[test]
fn without_freesurfer() {
    let at = tempfile::tempdir().unwrap();
    let mut head = Vec::new();
    for n in [1i32, 2, 2, 2, 1, 0, 0] {
        head.extend(n.to_be_bytes());
    }
    head.resize(284, 0);
    head.extend([0u8, 1, 2, 3, 4, 5, 6, 7]);
    fs::write(at.path().join("a.mgh"), &head).unwrap();
    for (script, line) in [
        ("fscalc", "fscalc @/a.mgh mul 2 -o @/out.mgh"),
        (
            "mergeseg",
            "mergeseg --src @/a.mgh --merge @/a.mgh --o @/out.mgh",
        ),
    ] {
        let folder = [("FREESURFER_HOME", "@/none")];
        let (status, _, err) = run(at.path(), Reproduce, &folder, line);
        assert_eq!(status, 1, "{script}");
        assert!(
            err.contains("/none/sources.csh: No such file or directory."),
            "{err}"
        );
        let (status, out, err) = run(at.path(), Fix, &folder, line);
        assert_eq!(status, 0, "{script}: {out}{err}");
        // (the voxels: twice each; the volume itself)
        let made = fs::read(at.path().join("out.mgh")).unwrap();
        let factor = if script == "fscalc" { 2.0 } else { 1.0 };
        let want: Vec<u8> = (0..8)
            .flat_map(|v| (v as f32 * factor).to_be_bytes())
            .collect();
        assert_eq!(made[284..316], want, "{script}");
    }
}

/// What a program that FreeSurfer has compiled still held when it crashed is not seen; what it says before another end is.
#[test]
fn a_crash_loses_what_was_held() {
    let at = folder();
    let line = "mri_volsynth --o @/o.mgz --dim 4 4 4 1 --pdf checker --offset";
    let (status, out, _) = run(at.path(), Reproduce, &[], line);
    assert_eq!((status, &out[..]), (139, ""));
    let (status, out, err) = run(at.path(), Fix, &[], line);
    assert_eq!(status, 1);
    assert!(out.contains("Synthesizing") && err.contains("needs --template"));
}

/// Where a program's two streams meet in a script's log: standard output is held until the program writes it out, and what comes after that
/// is held again.
#[test]
fn the_order_of_a_log() {
    let at = folder();
    let made = "mri_volsynth --o @/v.mgz --dim 4 4 4 1 --pdf const --val-a 1";
    assert_eq!(run(at.path(), Fix, &[], made).0, 0);
    let name = |n: &str| at.path().join(n).to_str().unwrap().replace('\\', "/");
    let argv = [
        "mri_cor2label",
        "--i",
        &name("v.mgz"),
        "--id",
        "1",
        "--l",
        &name("v.label"),
    ];
    let argv = argv.map(|w| w.as_bytes().to_vec());
    let mut log = Vec::new();
    let env = Environment::from_pairs([(b"SUBJECTS_DIR".to_vec(), name("").into_bytes())]);
    let status = larmorx_fs_scripts::as_step(&argv, &env, Reproduce, &mut log);
    assert_eq!(status, Some(0));
    let log = String::from_utf8(log).unwrap();
    let said = [
        "Loading mri",
        "8.2.0",
        "Vox2RAS",
        "Scanning",
        "SUCCESSFULLY",
        "Found 64",
        "Writing label",
        "Centroid",
    ];
    let places = said.map(|what| log.find(what).unwrap_or_else(|| panic!("{what}: {log}")));
    assert!(places.is_sorted(), "{log}");
}
