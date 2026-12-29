// SPDX-License-Identifier: Apache-2.0
//! `rca-base-init`, `longmc` and `seg2cc`'s way for a segmentation that is not conformed, with stand-ins in the place of the programs that they run: the commands, in their order, and the files. (The
//! stand-ins hold for the whole process: these tests have a file of their own.)

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_scripts::Body;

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

/// Every program but the crate's own scripts, and of these `fscalc`, is a stand-in.
fn find(name: &[u8]) -> Option<Body> {
    let others = [&b"mri_"[..], b"tkregister2", b"fscalc"];
    let other = others.iter().any(|begin| name.starts_with(begin));
    other.then_some(standing as Body)
}

/// Writes its call down beside the subjects, and makes the files that it is asked for; `FAIL` names the program that fails.
fn standing(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let line = [&argv.join(&b' ')[..], b"\n"].concat();
    let folder = p.env.get("SUBJECTS_DIR").unwrap().to_vec();
    let calls = path_of(&[&folder[..], b"/calls"].concat());
    let mut add = OpenOptions::new();
    let mut file = add.create(true).append(true).open(calls).unwrap();
    file.write_all(&line).unwrap();
    p.put_out(b"ran\n");
    if p.env.get("FAIL") == Some(&argv[0]) {
        p.put_err(b"failed\n");
        return Ok(3);
    }
    let mut taking = false;
    for word in &argv[1..] {
        if word.starts_with(b"-") {
            let to = [
                &b"--lta"[..],
                b"--template",
                b"--ltaout",
                b"--o",
                b"--halfmov",
            ];
            taking = to.contains(&&word[..]);
        } else if taking {
            fs::write(path_of(word), "made").unwrap();
        }
    }
    let last = argv.iter().rfind(|w| !w.starts_with(b"-")).unwrap().clone();
    if [&b"mri_convert"[..], b"mri_concatenate_lta"].contains(&&argv[0][..]) {
        fs::write(path_of(&last), "made").unwrap();
    }
    Ok(0)
}

/// A script's exit status, its output and the commands that it gave; `@` is the folder.
fn run(
    at: &Path,
    mode: UpstreamDefects,
    env: &[(&str, &str)],
    line: &str,
) -> (i32, String, Vec<String>) {
    larmorx_fs_scripts::stand_in(find);
    let folder = at.to_str().unwrap().replace('\\', "/");
    let named = |w: &str| w.replace('@', &folder).into_bytes();
    let mut words = line.split(' ');
    let script = words.next().unwrap();
    let args: Vec<Vec<u8>> = words.map(named).collect();
    let first = [
        ("SUBJECTS_DIR", "@"),
        ("FREESURFER_HOME", "@"),
        ("TZ", "UTC"),
        ("FS_TIME_ALLOW", "0"),
        // (GitHub's Windows has no /tmp)
        ("FS_TMPDIR", "@"),
    ];
    let all = first.iter().chain(env);
    let all = all.map(|(k, v)| (k.as_bytes().to_vec(), named(v)));
    let (out, err) = (Kept::default(), Kept::default());
    let streams = (Box::new(out.clone()), Box::new(err));
    let env = Environment::from_pairs(all);
    let status = larmorx_fs_scripts::run(script, &args, env, mode, streams.0, streams.1);
    // (macOS' temporary folder is a link: a script says its real name where it asks for one)
    let real = fs::canonicalize(at).unwrap();
    let real = real.to_str().unwrap();
    let real = real
        .strip_prefix(r"\\?\")
        .unwrap_or(real)
        .replace('\\', "/");
    let plain = |text: &[u8]| {
        String::from_utf8_lossy(text)
            .replace('\\', "/")
            .replace(&real, "@")
            .replace(&folder, "@")
    };
    let calls = fs::read(at.join("calls")).unwrap_or_default();
    let _ = fs::remove_file(at.join("calls"));
    let calls = plain(&calls).lines().map(str::to_owned).collect();
    let out = plain(&out.0.lock().unwrap());
    (status.unwrap(), out, calls)
}

/// Every program starts in the subject's `mri` folder, and the names it gets are those from there; only the temporary folder's is whole.
#[test]
fn a_segmentation_that_is_not_conformed() {
    let at = tempfile::tempdir().unwrap();
    let mri = at.path().join("s/mri");
    fs::create_dir_all(&mri).unwrap();
    for name in ["aseg.auto_noCCseg.mgz", "norm.mgz"] {
        fs::write(mri.join(name), "x").unwrap();
    }
    for name in ["FreeSurferColorLUT.txt", "sources.csh"] {
        fs::write(at.path().join(name), "0 no 0 0 0 0\n").unwrap();
    }
    let line = "seg2cc --s s --tmp @/t -lh";
    let (status, out, calls) = run(at.path(), Reproduce, &[], line);
    assert_eq!(status, 0, "{out}");
    let first = [
        "mri_convert @/s/mri/norm.mgz norm.conf.mgz --conform_min",
        "mri_label2vol --seg @/s/mri/aseg.auto_noCCseg.mgz --temp norm.conf.mgz --regheader --o aseg.auto_noCCseg.conf.mgz",
        "mri_cc -norm norm.conf.mgz -aseg aseg.auto_noCCseg.conf.mgz -o aseg.auto.conf.mgz -lta transforms/cc_up.lta -lh s",
        "mri_label2vol --seg aseg.auto.conf.mgz --temp @/s/mri/norm.mgz --regheader --o aseg.auto.noconf.mgz",
        "mri_binarize --i aseg.auto.noconf.mgz --match 251 --o @/t/ccbin.mgh",
    ];
    // (the first of all asks whether the segmentation is conformed; its answer's name is whole)
    assert_eq!(&calls[1..6], first, "{calls:?}");
    let merges: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("mergeseg --src"))
        .collect();
    assert_eq!(merges.len(), 5);
    let end = "--tmpdir @/t/tmp.mergeseg --ctab @/FreeSurferColorLUT.txt";
    let merge = |from: &str, label: u32| {
        format!(
            "mergeseg --src {from}.mgz --merge @/t/ccbin.mgh --o aseg.auto.mgz --segid {label} {end}"
        )
    };
    assert_eq!(merges[0], merge("aseg.auto_noCCseg", 251));
    assert_eq!(merges[4], merge("aseg.auto", 255));
    assert!(mri.join("aseg.auto.noconf.mgz").is_file());
}

/// Two time points with a run each, one of them with two, and a base of theirs.
fn folder() -> tempfile::TempDir {
    let at = tempfile::tempdir().unwrap();
    for name in [
        "one/mri/orig/001.mgz",
        "two/mri/orig/001.mgz",
        "two/mri/orig/001.lta",
        "two/mri/orig/001-iscale.txt",
        "two/mri/orig/002.mgz",
        "two/mri/orig/002.lta",
        "two/mri/orig/002-iscale.txt",
        "b/mri/transforms/one_to_b.lta",
        "b/mri/transforms/two_to_b.lta",
    ] {
        let path = at.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, name).unwrap();
    }
    at
}

#[test]
fn a_base() {
    let at = folder();
    let (status, out, calls) = run(
        at.path(),
        Fix,
        &[],
        "rca-base-init -tp one -tp two -base-affine new",
    );
    let t = "@/new/mri/transforms";
    // (the script goes to the folder of the transforms and names them from there; the program starts there)
    let back = |name: &str| {
        format!("mri_concatenate_lta -invert1 {name}_to_new.lta identity.nofile new_to_{name}.lta")
    };
    let both = |kind: &str| format!("{t}/one_to_new{kind}.lta {t}/two_to_new{kind}.lta");
    let of = |volume: &str| {
        format!("mri_robust_template --mov @/one/mri/{volume}.mgz @/two/mri/{volume}.mgz")
    };
    let whole = [
        "mri_diff --notallow-pix --notallow-geo @/two/mri/rawavg.mgz @/one/mri/rawavg.mgz"
            .to_owned(),
        format!(
            "{} --lta {} --template @/new/mri/norm1_template.mgz --average 1 --sat 4.685",
            of("norm"),
            both("_norm")
        ),
        format!(
            "{} --lta {} --average 1 --template @/new/mri/head_template.mgz --sat 4.685 --ixforms {} --affine",
            of("T1"),
            both("_affine"),
            both("_norm")
        ),
        format!(
            "{} --lta {} --average 1 --template @/new/mri/norm_template.mgz --sat 4.685 --ixforms {}",
            of("norm"),
            both(""),
            both("_affine")
        ),
        format!(
            "{} --average 1 --ixforms {} --noit --template @/new/mri/orig.mgz",
            of("orig"),
            both("")
        ),
        back("one"),
        back("two"),
        format!(
            "{} --average 0 --ixforms {} --noit --finalnearest --template @/new/mri/brainmask_template.mgz",
            of("brainmask"),
            both("")
        ),
    ];
    assert_eq!((status, calls), (0, whole.to_vec()), "{out}");
    for name in ["new_to_one.lta", "new_to_two.lta"] {
        assert!(at.path().join("new/mri/transforms").join(name).is_file());
    }
    assert!(out.contains(
        "\n mri_concatenate_lta -invert1 one_to_new.lta identity.nofile new_to_one.lta \n"
    ));
    let read = |name: &str| fs::read_to_string(at.path().join(name)).unwrap();
    assert_eq!(read("new/base-tps"), "one\ntwo\n");
    assert_eq!(
        read("new/scripts/recon-all.cmd")
            .matches("\n\n mri_")
            .count(),
        8
    );
    assert!(at.path().join("new/touch/base.touch").is_file());
    let own = read("new/scripts/rca-base-init.log");
    assert!(own.contains("Preparing for skull stripping") && !own.contains("rca-base-init Done"));
}

#[test]
fn a_base_of_one_time_point_and_failures() {
    let at = folder();
    let (status, _, calls) = run(
        at.path(),
        Fix,
        &[],
        "rca-base-init -base new -tp one -noskullstrip",
    );
    let names: Vec<&str> = calls.iter().map(|c| c.split(' ').next().unwrap()).collect();
    let whole = [
        "mri_convert",
        "mri_robust_register",
        "mri_convert",
        "mri_concatenate_lta",
    ];
    assert_eq!((status, &names[..]), (0, &whole[..]));
    // make_upright's failure: FreeSurfer goes on to the conversion
    let fail = [("FAIL", "mri_robust_register")];
    for (mode, count, end) in [(Fix, 2, "ERROR:\n"), (Reproduce, 4, "Done\n")] {
        let (status, out, calls) = run(
            at.path(),
            mode,
            &fail,
            "rca-base-init -base new -tp one -noskullstrip",
        );
        assert_eq!((status, calls.len()), (i32::from(mode == Fix), count));
        assert!(out.ends_with(end), "{out}");
    }
    // other grids: a warning, and the work goes on
    let fail = [("FAIL", "mri_diff")];
    let (status, out, calls) = run(
        at.path(),
        Fix,
        &fail,
        "rca-base-init -base new -tp one -tp two",
    );
    assert_eq!((status, calls.len()), (0, 6));
    assert!(out.contains("WARNING: Image parameters differ across time"));
    // a list of commands that cannot be written is said on standard error, a log that cannot ends the script
    let (status, _, calls) = run(
        at.path(),
        Fix,
        &[],
        "rca-base-init -base new -tp one -log @/none/x.log",
    );
    assert_eq!((status, calls.len()), (1, 2));
}

#[test]
fn a_time_point_of_several_runs() {
    let at = folder();
    let (status, _, calls) = run(at.path(), Fix, &[], "longmc -long two b --nolog");
    let r = "@/two/mri/orig";
    let runs = |end: &str| format!("{r}/001{end} {r}/002{end}");
    let whole = [
        format!(
            "mri_concatenate_lta {r}/001.lta @/b/mri/transforms/two_to_b.lta {r}/001-to-base.lta"
        ),
        format!(
            "mri_concatenate_lta {r}/002.lta @/b/mri/transforms/two_to_b.lta {r}/002-to-base.lta"
        ),
        format!(
            "mri_robust_template --mov {} --ixforms {} --average 1 --noit --template @/two.long.b/mri/rawavg.mgz --iscalein {}",
            runs(".mgz"),
            runs("-to-base.lta"),
            runs("-iscale.txt")
        ),
        "mri_convert -odt uchar @/two.long.b/mri/rawavg.mgz @/two.long.b/mri/orig.mgz".to_owned(),
    ];
    assert_eq!((status, calls), (0, whole.to_vec()));
    assert!(at.path().join("two.long.b/mri/002-iscale.txt").is_file());
    let (status, _, calls) = run(
        at.path(),
        Fix,
        &[],
        "longmc -long one b -conf2hires --nolog",
    );
    let names: Vec<&str> = calls.iter().map(|c| c.split(' ').next().unwrap()).collect();
    let whole = [
        "mri_convert",
        "tkregister2_cmdl",
        "mri_concatenate_lta",
        "mri_vol2vol",
    ];
    assert_eq!((status, &names[..]), (0, &whole[..]));
}
