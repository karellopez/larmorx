// SPDX-License-Identifier: Apache-2.0
//! The programs that write volumes and transforms on small files made here. The whole comparison with FreeSurfer's programs is the parity suites'
//! (`freesurfer-lta-convert`, `freesurfer-add-xform`, `freesurfer-make-uchar`, `freesurfer-mask`,
//! `freesurfer-pretess`, `freesurfer-edit-wm`, `freesurfer-calc`, `freesurfer-binarize`, `freesurfer-ants-n4`, `freesurfer-ants-denoise`,
//! `freesurfer-vol2vol`, `freesurfer-coreg`, `freesurfer-robust-register`, `freesurfer-robust-template`, `freesurfer-rare-formats`); these are their rules in short, for every
//! platform.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::Environment;

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A folder of files, where programs run on files named in it.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> String {
        self.0.path().join(name).to_str().unwrap().to_owned()
    }

    fn text(&self, name: &str, text: &str) {
        std::fs::write(self.path(name), text).unwrap();
    }

    fn read(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.path(name)).unwrap()
    }

    /// A coronal volume of 1 mm bytes.
    fn volume(&self, name: &str, sizes: [usize; 3], voxel: impl Fn([usize; 3]) -> u8) {
        let mut b = Vec::new();
        for n in [1, sizes[0], sizes[1], sizes[2], 1, 0, 0] {
            b.extend((n as i32).to_be_bytes());
        }
        b.extend(1i16.to_be_bytes());
        let geometry = [
            1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        ];
        b.extend(geometry.iter().flat_map(|v| v.to_be_bytes()));
        b.resize(284, 0);
        let [w, h, d] = sizes;
        b.extend((0..w * h * d).map(|k| voxel([k % w, k / w % h, k / w / h])));
        std::fs::write(self.path(name), b).unwrap();
    }

    /// The volume's voxels made cubes of `size` mm.
    fn sized(&self, name: &str, size: f32) {
        let mut b = self.read(name);
        for k in 0..3 {
            b[30 + 4 * k..34 + 4 * k].copy_from_slice(&size.to_be_bytes());
        }
        std::fs::write(self.path(name), b).unwrap();
    }

    /// A surface of eight faces around the middle of a coronal volume of 1 mm, `r` mm to each corner.
    fn octahedron(&self, name: &str, r: f32) {
        let mut b = b"\xff\xff\xfemade\n\n".to_vec();
        for n in [6i32, 8] {
            b.extend(n.to_be_bytes());
        }
        for corner in 0..6 {
            let sign = if corner % 2 == 0 { r } else { -r };
            let at = (0..3).map(|k| if k == corner / 2 { sign } else { 0.0 });
            at.for_each(|v| b.extend(v.to_be_bytes()));
        }
        for side in 0..8 {
            let [x, y, z] = [side & 1, 2 + (side >> 1 & 1), 4 + (side >> 2)];
            // (seen from outside, the corners go round against the clock)
            let odd = (side & 1) + (side >> 1 & 1) + (side >> 2);
            let face = if odd % 2 == 0 { [x, y, z] } else { [x, z, y] };
            face.iter().for_each(|v: &i32| b.extend(v.to_be_bytes()));
        }
        std::fs::write(self.path(name), b).unwrap();
    }

    /// A program's exit status, standard output and standard error; `@name` is a file here.
    fn run(&self, program: &str, line: &str, mode: UpstreamDefects) -> (i32, String, String) {
        self.run_on(1, program, line, mode)
    }

    /// [`Folder::run`] on so many threads.
    fn run_on(
        &self,
        threads: usize,
        program: &str,
        line: &str,
        mode: UpstreamDefects,
    ) -> (i32, String, String) {
        let args: Vec<Vec<u8>> = line
            .split_whitespace()
            .map(|w| match w.strip_prefix('@') {
                Some(name) => self.path(name).into_bytes(),
                None => w.as_bytes().to_vec(),
            })
            .collect();
        let (out, err) = (Sink::default(), Sink::default());
        let streams = (Box::new(out.clone()), Box::new(err.clone()));
        let threads = threads.to_string();
        let mut variables = vec![("FSLOUTPUTTYPE", "NIFTI_GZ"), ("OMP_NUM_THREADS", &threads)];
        // (a computer without FreeSurfer, but where its own answer is asked for)
        let folder = self.0.path().to_str().unwrap().to_owned();
        if ["mri_vol2vol", "mri_coreg"].contains(&program) {
            if mode == Reproduce {
                variables.push(("FREESURFER_HOME", &folder));
            }
            variables.push(("SUBJECTS_DIR", &folder));
        }
        // (where `mri_segstats --annot` writes its colour table)
        variables.push(("TMPDIR", &folder));
        let env = Environment::from_pairs(variables);
        let status = larmorx_fs_volumes::run(program, &args, env, mode, streams.0, streams.1);
        let text = |s: Sink| String::from_utf8_lossy(&s.0.lock().unwrap()).replace('\0', "");
        (status.unwrap(), text(out), text(err))
    }

    fn voxels(&self, name: &str, count: usize) -> Vec<u8> {
        self.read(name)[284..284 + count].to_vec()
    }
}

const XFM: &str = "MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n\
                   1 0 0 2\n0 1 0 3\n0 0 1 4;\n";

#[test]
fn a_transform_in_every_format() {
    let f = Folder::new();
    f.volume("a.mgh", [4, 5, 6], |_| 0);
    f.text("t.xfm", XFM);
    let line = "--inxfm @t.xfm --src @a.mgh --trg @a.mgh --outlta @o.lta --outitk @o.txt \
                --outniftyreg @o.nr --outvox @o.vox --outfsl @o.mat --subject bert";
    let (status, out, err) = f.run("lta_convert", line, Fix);
    assert_eq!((status, err.as_str()), (0, ""), "{out}");
    assert!(out.starts_with("8.2.0\n\n--inmni: ") && out.ends_with("lta_convert successful.\n"));
    let text = |name: &str| String::from_utf8(f.read(name)).unwrap();
    assert!(text("o.lta").contains("\nsubject bert\nfscale 0.100000\n"));
    assert_eq!(text("o.nr"), "1 0 0 -2\n0 1 0 -3\n0 0 1 -4\n0 0 0 1\n");
    let itk = text("o.txt");
    let parameters = itk.lines().nth(3).unwrap();
    assert_eq!(parameters, "Parameters: 1 0 -0 0 1 -0 -0 -0 1 2 3 -4");
    // columns go left, rows down, slices forward
    assert_eq!(text("o.vox").lines().next(), Some("1 0 0 2"));
    // and back
    let back = "--initk @o.txt --src @a.mgh --trg @a.mgh --outmni @b.xfm";
    let (status, out, _) = f.run("lta_convert", back, Fix);
    assert!(
        status == 0 && out.contains(" 1.00000   0.00000   0.00000   2.00000;\n"),
        "{out}"
    );
}

#[test]
fn itk_text_at_its_end() {
    let f = Folder::new();
    f.volume("a.mgh", [4, 5, 6], |_| 0);
    f.text(
        "t.txt",
        "Parameters: 1 0 0 0 1 0 0 0 1 0 0 0\nFixedParameters: 1 2 3\n",
    );
    f.text(
        "half.txt",
        "Parameters: 2 0 0 0 2 0 0 0 2 0 0 0\nFixedParameters: 1 2 3\n",
    );
    f.text("word.txt", "Parameters: 1 0 x\n");
    let run = |name: &str, mode| {
        f.run(
            "lta_convert",
            &format!("--initk @{name} --src @a.mgh --trg @a.mgh"),
            mode,
        )
    };
    // the centre of a turn that does nothing: the same both ways
    let (_, fixed, err) = run("t.txt", Fix);
    assert!(
        !err.contains("FS-1161") && fixed.contains(" 1.00000   0.00000   0.00000   0.00000;\n")
    );
    // FreeSurfer takes the centre twice
    let (_, fixed, err) = run("half.txt", Fix);
    let (_, theirs, _) = run("half.txt", Reproduce);
    assert!(err.contains("FS-1161") && fixed.contains("0.50000   0.00000   0.00000  -0.50000;"));
    assert!(
        theirs.contains("0.50000   0.00000   0.00000  -1.00000;"),
        "{theirs}"
    );
    let (status, _, err) = run("word.txt", Reproduce);
    assert!(status == 1 && err.contains("FS-1162"), "{err}");
}

#[test]
fn a_transform_named_in_a_header() {
    let f = Folder::new();
    f.volume("a.mgh", [3, 4, 5], |[x, y, z]| (x + 3 * y + 12 * z) as u8);
    f.text("t.xfm", XFM);
    let program = "mri_add_xform_to_header";
    let (status, out, err) = f.run(program, "-v @t.xfm @a.mgh @b.mgh", Fix);
    assert_eq!((status, out.as_str()), (0, "INFO: extension is mgh\n"));
    // (on Windows the folder's name holds backslashes: the transform's reader says how it takes them)
    let backslashes = |line: &&str| line.starts_with("larmorx: upstream defect FS-79 ");
    let lines = err.split_inclusive('\n');
    let err: String = lines
        .filter(|line| !(cfg!(windows) && backslashes(line)))
        .collect();
    assert!(
        err.starts_with("reading from ") && err.ends_with("...done.\n"),
        "{err}"
    );
    let (before, after) = (f.read("a.mgh"), f.read("b.mgh"));
    assert_eq!(before[..284 + 60], after[..284 + 60]);
    let name = f.path("t.xfm").into_bytes();
    assert!(after.windows(name.len()).any(|w| w == name));
    // a folder: its COR-.info, with the transform's name (FreeSurfer's only once it is read)
    std::fs::create_dir(f.path("cor")).unwrap();
    for (mode, named) in [(Fix, true), (Reproduce, false)] {
        assert_eq!(f.run(program, "-c some.xfm @a.mgh @cor", mode).0, 0);
        let info = String::from_utf8(f.read("cor/COR-.info")).unwrap();
        assert!(
            info.starts_with("imnr0 1\nimnr1 5\nptype 2\nx 3\ny 4\n"),
            "{info}"
        );
        assert_eq!(info.contains("\nxform some.xfm\n"), named, "{info}");
    }
    assert_eq!(f.run(program, "@t.xfm", Fix).0, 252);
    assert_eq!(f.run(program, "@t.xfm @none.mgh", Fix).0, 255);
}

#[test]
fn a_volume_as_bytes() {
    let f = Folder::new();
    // brighter towards the middle
    let bright = |[x, y, z]: [usize; 3]| {
        let far: usize = [x, y, z].iter().map(|&v| v.abs_diff(8).pow(2)).sum();
        150u8.saturating_sub(far as u8 / 2 * 2)
    };
    f.volume("a.mgh", [16, 16, 16], bright);
    f.text("t.xfm", XFM);
    let (status, out, err) = f.run("mri_make_uchar", "-r 6 -h @h.txt @a.mgh @t.xfm @o.mgh", Fix);
    assert_eq!(status, 0, "{err}");
    assert!(
        err.ends_with("seconds.\n") && out.contains("\n#mri_make_uchar# mapping "),
        "{out}"
    );
    assert_eq!(f.read("h.txt").iter().filter(|&&c| c == b'\n').count(), 100);
    // one line for every voxel: equal voxels stay equal, brighter ones brighter
    let (before, after) = (f.voxels("a.mgh", 4096), f.voxels("o.mgh", 4096));
    let mut pairs: Vec<_> = before.iter().zip(&after).collect();
    pairs.sort_unstable();
    assert!(pairs.windows(2).all(|w| w[0].1 <= w[1].1));
    f.volume("dark.mgh", [2, 3, 4], |_| 0);
    let (status, _, err) = f.run("mri_make_uchar", "@dark.mgh @t.xfm @o.mgh", Fix);
    assert!(
        status == 1 && err.contains("no finite mapping") && err.contains("FS-1131"),
        "{err}"
    );
    let (status, _, _) = f.run("mri_make_uchar", "@a.mgh @t.xfm", Reproduce);
    assert_eq!(status, 139);
}

#[test]
fn a_mask() {
    let f = Folder::new();
    f.volume("a.mgh", [5, 4, 3], |[x, y, z]| {
        (1 + x + 5 * y + 20 * z) as u8
    });
    f.volume("m.mgh", [5, 4, 3], |[x, y, z]| {
        u8::from((1..4).contains(&x) && y == 2 && z == 1) * 9
    });
    let mask = |line: &str, mode| {
        let (status, out, err) = f.run("mri_mask", &format!("{line} @a.mgh @m.mgh @o.mgh"), mode);
        assert_eq!(status, 0, "{line}: {out} {err}");
        (out, err)
    };
    mask("", Fix);
    let kept = [(31, 32u8), (32, 33), (33, 34)];
    let mut want = vec![0u8; 60];
    kept.iter().for_each(|&(k, v)| want[k] = v);
    assert_eq!(f.voxels("o.mgh", 60), want);
    let (out, _) = mask("-T 8.5 -oval 255", Fix);
    assert!(
        out.contains("Found 3 voxels in mask (pct=  5.00)\nmaskval=0, outval=255\n"),
        "{out}"
    );
    assert!(
        want.iter()
            .zip(f.voxels("o.mgh", 60))
            .all(|(&w, v)| v == if w == 0 { 255 } else { w })
    );
    // FreeSurfer's box is one voxel short on each axis, in both modes
    for mode in [Fix, Reproduce] {
        let (out, err) = mask("-BB 0", mode);
        assert!(
            out.contains("\n1 2 1  2 0 0\n") && err.contains("FS-269"),
            "{out} {err}"
        );
        let (out, err) = mask("-BB 1", mode);
        assert!(
            out.contains("\n0 1 0  4 2 2\n") && err.is_empty(),
            "{out} {err}"
        );
        assert_eq!(f.voxels("o.mgh", 16)[..4], [0; 4]);
        assert_eq!(f.voxels("o.mgh", 16)[12..], [0, 32, 33, 34]);
    }
    let (status, _, err) = f.run("mri_mask", "-dilate", Fix);
    assert!(status == 1 && err.starts_with("mri_mask: option -dilate needs 1 value(s)\n"));
    assert_eq!(f.run("mri_mask", "-dilate", Reproduce).0, 139);
    let (status, out, _) = f.run("mri_mask", "@a.mgh", Fix);
    assert!(status == 1 && out.starts_with("Incorrect number of arguments, argc = 2\n"));
}

/// One tissue, brighter to one side.
fn uneven([x, y, z]: [usize; 3]) -> u8 {
    (100 * (30 + x) / 35 + (x * 7 + y * 3 + z) % 4) as u8
}

#[test]
fn a_volume_without_its_bias() {
    let f = Folder::new();
    f.volume("a.mgh", [16, 14, 12], uneven);
    f.volume("mask.mgh", [16, 14, 12], |[x, ..]| u8::from(x > 2));
    f.volume("less.mgh", [16, 14, 9], |_| 1);
    f.volume("slice.mgh", [16, 14, 1], uneven);
    let n4 = |line: &str, mode| {
        let line = format!("-i @a.mgh -o @o.mgh {line}");
        f.run("AntsN4BiasFieldCorrectionFs", &line, mode)
    };
    let done = "AntsN4BiasFieldCorrectionFs done\n";
    let spread = |v: &[u8]| {
        // one side against the other
        let bright = |x: usize| f64::from(v.iter().skip(x).step_by(16).copied().max().unwrap());
        bright(14) / bright(1)
    };
    let before = f.voxels("a.mgh", 16 * 14 * 12);
    for mode in [Fix, Reproduce] {
        let (status, out, _) = n4("-s 2 -t 20 20 -d uchar", mode);
        assert_eq!((status, out.as_str()), (0, done));
        let after = f.voxels("o.mgh", 16 * 14 * 12);
        assert!(
            (spread(&after) - 1.0).abs() < 0.5 * (spread(&before) - 1.0),
            "{}",
            spread(&after)
        );
        // any number of threads gives the same, and says so
        let (_, out, err) = n4("-s 2 -t 20 20 -d uchar -e 3", mode);
        assert!(out.starts_with("threads 3 > 1 -- ") && err.contains("FS-1332"));
        assert_eq!(f.voxels("o.mgh", 16 * 14 * 12), after);
    }
    // ITK's refusals: a message by default, FreeSurfer's abort
    let small = "-s 2 -t 1 -m @less.mgh";
    let (status, _, err) = n4(small, Fix);
    assert!(
        status == 1 && err.starts_with("error: ITK's N4BiasFieldCorrectionImageFilter: "),
        "{err}"
    );
    let (status, _, err) = n4(small, Reproduce);
    assert!(
        status == 134 && err.contains("\n\tTolerance: 2.0000000e-06\n"),
        "{err}"
    );
    let (status, _, err) = n4("-i @slice.mgh", Fix);
    assert!(
        status == 1 && err.contains("Spacing is [12, 8, 0]"),
        "{err}"
    );
    // a negative count of iterations, one that is no number
    assert_eq!(n4("-t 3 -2", Fix).0, 1);
    assert_eq!(n4("-t 3 x", Fix).0, 2);
    // the scaling alone: the mean of a label becomes 50, and 0 stays outside the mask (FS-1329)
    let scale = "--rescale-only -c 50 @mask.mgh 1 -m @mask.mgh -d uchar";
    let (status, out, err) = n4(scale, Fix);
    assert_eq!(status, 0, "{err}");
    assert!(out.contains("MRIrescaleBySeg() nhits=2184\n") && err.contains("FS-1329"));
    let v = f.voxels("o.mgh", 16 * 14 * 12);
    let kept: Vec<f64> = (0..v.len())
        .filter(|k| k % 16 > 2)
        .map(|k| f64::from(v[k]))
        .collect();
    assert!((kept.iter().sum::<f64>() / 2184.0 - 50.0).abs() < 0.5);
    assert!((0..v.len()).filter(|k| k % 16 <= 2).all(|k| v[k] == 0));
}

#[test]
fn a_volume_denoised() {
    let f = Folder::new();
    f.volume("a.mgh", [12, 11, 10], |[x, y, z]| {
        100 + ((x * 31 + y * 17 + z * 7) % 9) as u8
    });
    let run = |line: &str, mode| f.run("AntsDenoiseImageFs", line, mode);
    // (inside: towards the faces the patches leave the volume)
    let range = |v: &[u8]| {
        let inside = |k: &usize| {
            (3..9).contains(&(k % 12))
                && (3..8).contains(&(k / 12 % 11))
                && (3..7).contains(&(k / 132))
        };
        let kept: Vec<u8> = (0..v.len()).filter(inside).map(|k| v[k]).collect();
        kept.iter().max().unwrap() - kept.iter().min().unwrap()
    };
    for line in ["-i @a.mgh -o @o.mgh", "--rician -i @a.mgh -o @o.mgh"] {
        let (status, out, _) = run(line, Fix);
        assert_eq!((status, out.as_str()), (0, ""));
        let [before, after] = ["a.mgh", "o.mgh"].map(|n| range(&f.voxels(n, 12 * 11 * 10)));
        assert!(after < before, "{after} {before}");
    }
    // an output that cannot be written (FS-1334), an input that is not there (FS-1333)
    assert_ne!(run("-i @a.mgh -o @no/o.mgh", Fix).0, 0);
    assert_eq!(run("-i @a.mgh -o @no/o.mgh", Reproduce).0, 0);
    assert_eq!(run("-i @none.mgh -o @o.mgh", Fix).0, 1);
    assert_eq!(run("-i @none.mgh -o @o.mgh", Reproduce).0, 139);
}

#[test]
fn a_label_joined_by_faces() {
    let f = Folder::new();
    // two voxels that touch at an edge, two at a corner, two empty ones at a corner in a block;
    // the last pair in columns 63 and 64
    let on = [
        [2, 2, 2],
        [3, 3, 2],
        [8, 2, 2],
        [9, 3, 3],
        [63, 2, 5],
        [64, 3, 5],
    ];
    let sizes = [70, 8, 9];
    let is_on = |v: &[usize; 3]| on.contains(v);
    f.volume("wm.mgh", sizes, |v| if is_on(&v) { 110 } else { 0 });
    f.volume("norm.mgh", sizes, |[x, y, z]| (10 * y + z + x % 7) as u8);
    let (status, out, err) = f.run("mri_pretess", "@wm.mgh wm @norm.mgh @o.mgh", Fix);
    assert_eq!(status, 0, "{err}");
    assert!(out.ends_with("mri_pretess done\n\n"), "{out}");
    let v = f.voxels("o.mgh", 70 * 8 * 9);
    let at = |[x, y, z]: [usize; 3]| v[x + 70 * (y + 8 * z)];
    // the brighter of the two voxels between, 215; the voxels that were there as they were
    assert!(on.iter().all(|&p| at(p) == 110));
    assert_eq!([at([2, 3, 2]), at([3, 2, 2])], [215, 0]);
    assert_eq!([at([63, 3, 5]), at([64, 2, 5])], [215, 0]);
    // the corner: the brightest way, two voxels
    assert_eq!([at([8, 3, 2]), at([8, 3, 3])], [215, 215]);
    assert!(
        err.contains("Total Number of Modified Voxels = 4 (out of 10: 40.000000)\n"),
        "{err}"
    );
    // the corner left alone, and a label
    let (_, _, err) = f.run(
        "mri_pretess",
        "-nocorners @wm.mgh 110 @norm.mgh @o.mgh",
        Fix,
    );
    assert!(err.contains("Voxels = 2 (out of 8: "), "{err}");
    // an output that cannot be written (FS-1285), a label that no byte is (FS-1282)
    let line = "@wm.mgh wm @norm.mgh @no/o.mgh";
    assert_eq!(f.run("mri_pretess", line, Fix).0, 1);
    assert_eq!(f.run("mri_pretess", line, Reproduce).0, 0);
    assert_eq!(
        f.run("mri_pretess", "@wm.mgh 256 @norm.mgh @o.mgh", Fix).0,
        1
    );
    let (status, _, err) = f.run("mri_pretess", "@wm.mgh 256 @norm.mgh @o.mgh", Reproduce);
    assert!(status == 0 && err.contains("(out of 0: -nan)"), "{err}");
}

#[test]
fn a_mask_of_a_range_or_of_labels() {
    let f = Folder::new();
    // labels 0 to 4 by columns; an island and a block with a hole
    f.volume("seg.mgh", [5, 4, 3], |[x, ..]| x as u8);
    f.volume("ones.mgh", [5, 4, 3], |_| 1);
    f.volume("block.mgh", [9, 7, 7], |[x, y, z]| {
        let inside = (1..6).contains(&x) && (1..6).contains(&y) && (1..6).contains(&z);
        u8::from((inside && [x, y, z] != [3, 3, 3]) || [x, y, z] == [8, 0, 0]) * 9
    });
    let run = |line: &str, mode| {
        let line = format!("--noverbose --o @o.mgh --uchar {line}");
        f.run("mri_binarize", &line, mode)
    };
    let row = |line: &str| {
        let (status, out, err) = run(&format!("--i @seg.mgh {line}"), Fix);
        assert_eq!(status, 0, "{out}{err}");
        f.voxels("o.mgh", 5)
    };
    assert_eq!(row("--min 1 --max 3"), [0, 1, 1, 1, 0]);
    assert_eq!(row("--match 4 0 --binval 7 --binvalnot 2"), [7, 2, 2, 2, 7]);
    assert_eq!(row("--max 1 --merge @ones.mgh --binval 5"), [5, 5, 1, 1, 1]);
    assert_eq!(row("--rmin 1"), [0, 0, 1, 1, 1]);
    assert_eq!(row("--replaceonly 1 2 --replaceonly 2 3"), [0, 3, 3, 3, 4]);
    assert_eq!(row("--replaceonly-nn 1 3"), [0, 0, 2, 3, 4]);
    assert_eq!(row("--min 0 --bincol"), [0, 1, 2, 3, 4]);
    // the largest island with its hole filled
    let line = "--i @block.mgh --min 1 --remove-islands --fill-holes";
    assert_eq!(run(line, Fix).0, 0);
    let v = f.voxels("o.mgh", 9 * 7 * 7);
    assert_eq!(v.iter().map(|&v| usize::from(v)).sum::<usize>(), 125);
    assert_eq!([v[8], v[3 + 9 * (3 + 7 * 3)]], [0, 1]);
    // the box of the voxels, one short on each axis in FreeSurfer (FS-269)
    let size = |mode| {
        let (_, out, err) = run("--i @block.mgh --min 1 --bb 0 --remove-islands", mode);
        assert!(err.contains("FS-269"), "{err}");
        out.lines().nth(1).unwrap().to_owned()
    };
    assert_eq!(size(Fix), "1 0 0  8 6 6");
    assert_eq!(size(Reproduce), "1 0 0  7 5 5");
    // a value of 0 to keep islands of (FS-1025), and what is wrong with a line
    assert_eq!(
        run("--i @block.mgh --match 9 --remove-islands --binval 0", Fix).0,
        1
    );
    assert_eq!(
        run(
            "--i @block.mgh --match 9 --remove-islands --binval 0",
            Reproduce
        )
        .0,
        139
    );
    let (status, out, _) = run("--i @seg.mgh --min 1 --match 2", Fix);
    assert_eq!(
        (status, out.as_str()),
        (1, "ERROR: cannot specify threshold and match values\n")
    );
    assert_eq!(run("--i @seg.mgh --min", Fix).0, 255);
}

#[test]
fn white_matter_edited_by_the_labels() {
    let f = Folder::new();
    let sizes = [30, 26, 24];
    // a left hemisphere: white matter in cortex, a ventricle, a hippocampus with the amygdala in front of
    // it over unknown voxels, cerebellum below
    let labels = |[x, y, z]: [usize; 3]| match (x, y, z) {
        (4..=6, 13..=15, 4..=14) => 17,
        (4..=6, 13..=15, 15..=18) => 18,
        (8..=10, 5..=7, 5..=15) => 4,
        (3..=8, 16..=17, 3..=19) => 0,
        (3..=20, 21..=23, 2..=8) => 7,
        (2..=20, 3..=20, 2..=20) => 2,
        (1..=22, 2..=24, 1..=22) => 3,
        _ => 0,
    };
    f.volume("aseg.mgh", sizes, |v| labels(v) as u8);
    f.volume("wm.mgh", sizes, |v| match labels(v) {
        2 | 7 => 110,
        3 if v == [22, 20, 20] => 255,
        _ => 0,
    });
    f.volume("t1.mgh", sizes, |[x, y, z]| (100 + x + y + z) as u8);
    let line = "-keep-in @wm.mgh @t1.mgh @aseg.mgh @o.mgh";
    let (status, out, err) = f.run("mri_edit_wm_with_aseg", line, Fix);
    assert_eq!(status, 0, "{err}");
    let v = f.voxels("o.mgh", 30 * 26 * 24);
    let at = |[x, y, z]: [usize; 3]| v[x + 30 * (y + 26 * z)];
    // the ventricle filled, the cerebellum away from the cortex out, white matter and an edit as they were
    assert_eq!([at([9, 6, 10]), at([10, 22, 5])], [250, 0]);
    assert_eq!([at([15, 10, 10]), at([22, 20, 20])], [110, 255]);
    let counts = |out: &str| {
        let n = out.split("SEG EDIT: ").nth(1)?;
        let mut words = n.split(' ');
        Some((
            words.next()?.parse::<i32>().ok()?,
            words.nth(3)?.parse::<i32>().ok()?,
        ))
    };
    assert!(
        counts(&out).is_some_and(|(on, off)| on >= 99 && off > 0),
        "{out}"
    );
    // the junction of the amygdala and the cortex: none here
    let (status, out, _) = f.run(
        "mri_edit_wm_with_aseg",
        "-sa-fix-acj @aseg.mgh 9 8 @t1.mgh @o.mgh",
        Fix,
    );
    assert_eq!(status, 0);
    assert!(
        out.contains("nhits = 0\n") && out.contains("MRIfixEntoWM(): 9 8 Level=3\n"),
        "{out}"
    );
    // an output that cannot be written (FS-1240), an option without its values (FS-1239)
    let line = "@wm.mgh @t1.mgh @aseg.mgh @no/o.mgh";
    assert_eq!(f.run("mri_edit_wm_with_aseg", line, Fix).0, 1);
    assert_eq!(f.run("mri_edit_wm_with_aseg", line, Reproduce).0, 0);
    assert_eq!(f.run("mri_edit_wm_with_aseg", "-fix-acj", Fix).0, 1);
    assert_eq!(f.run("mri_edit_wm_with_aseg", "-fix-acj", Reproduce).0, 139);
}

#[test]
fn arithmetic_on_values() {
    let f = Folder::new();
    let sizes = [5, 4, 3];
    f.volume("a.mgh", sizes, |[x, y, z]| (x + 5 * y + 20 * z) as u8);
    f.volume("b.mgh", sizes, |[x, _, _]| x as u8);
    let floats = |name: &str, start: usize| {
        let b = f.read(name);
        let numbers = b[start..].as_chunks::<4>().0.iter();
        let numbers = numbers.map(|b| f32::from_be_bytes(*b));
        numbers.take(60).collect::<Vec<f32>>()
    };
    // a division by 0 gives 0
    let (status, out, err) = f.run("mris_calc", "-o @o.mgh @a.mgh div @b.mgh", Fix);
    assert_eq!(status, 0, "{err}");
    assert!(
        out.starts_with(
            "Packing\nDone packing\nPacking\nDone packing\nUnpacking\n#VMPC# mris_calc"
        )
    );
    let v = floats("o.mgh", 284);
    assert_eq!([v[0], v[1], v[7], v[58]], [0.0, 1.0, 3.5, 58.0 / 3.0]);
    // the statistics count with the slices fastest
    let (_, _, err) = f.run("mris_calc", "@a.mgh stats", Fix);
    let said = |text: &str| {
        err.lines()
            .any(|l| l.split_whitespace().eq(text.split(' ')))
    };
    assert!(
        said("Size [ 60 ]") && said("Max@(index) [ 59.000000 (59) ]"),
        "{err}"
    );
    assert!(
        said("Mean [ 29.500000 ]") && said("zeroCount [ 1.000000 ]"),
        "{err}"
    );
    // a curvature file inside a label
    let values = [1.5f32, -2.0, 4.0, f32::NAN];
    let mut b = vec![0xff; 3];
    for n in [4i32, 9, 1] {
        b.extend(n.to_be_bytes());
    }
    b.extend(values.iter().flat_map(|v| v.to_be_bytes()));
    std::fs::write(f.path("c.crv"), b).unwrap();
    f.text("l.label", "#!ascii label\n2\n1 0 0 0 0\n2 0 0 0 0\n");
    let (status, _, err) = f.run("mris_calc", "-l @l.label -o @o.crv @c.crv sqr", Fix);
    assert_eq!(status, 0, "{err}");
    assert_eq!(floats("o.crv", 15), [0.0, 4.0, 16.0, 0.0]);
    // an action that needs a second input (FS-1122), an output that cannot be written (FS-1120)
    assert_eq!(f.run("mris_calc", "@c.crv mul", Fix).0, 10);
    assert_eq!(f.run("mris_calc", "@c.crv mul", Reproduce).0, 139);
    assert_eq!(f.run("mris_calc", "-o @no/o.crv @c.crv abs", Fix).0, 252);
    assert_eq!(
        f.run("mris_calc", "-o @no/o.crv @c.crv abs", Reproduce).0,
        0
    );
}

#[test]
fn labels_their_volumes_and_statistics() {
    let f = Folder::new();
    // two labels side by side, a voxel of the border half way between their intensities
    f.volume("seg.mgh", [8, 6, 5], |[x, ..]| if x < 4 { 2 } else { 3 });
    f.volume("in.mgh", [8, 6, 5], |[x, ..]| match x {
        0..=2 => 100,
        3 => 60,
        _ => 20,
    });
    let line = "--seg @seg.mgh --sum @x --in @in.mgh --pv @in.mgh";
    let (status, out, err) = f.run("mri_segstats", line, Fix);
    assert_eq!((status, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("\nnhits = 60, maxlabel=3\n") && out.ends_with("mri_segstats done\n"));
    let text = String::from_utf8(f.read("x")).unwrap();
    let rows: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    let words: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.split_whitespace().collect())
        .collect();
    assert_eq!(words[0][1..5], ["2", "120", "106.0", "Seg0002"], "{text}");
    assert_eq!(
        words[0][5..9],
        ["90.0000", "17.3931", "60.0000", "100.0000"]
    );
    assert_eq!(words[1][1..5], ["3", "120", "134.0", "Seg0003"]);
    // the volume is shared out, not changed
    let line = "--seg @seg.mgh --sum @x --in @in.mgh --regheader --excludeid 2";
    assert_eq!(f.run("mri_segstats", line, Reproduce).0, 0);
}

/// The areas of a surface: a parcellation's, and a label's.
#[test]
fn areas_of_a_surface() {
    let f = Folder::new();
    for folder in ["s/surf", "s/label"] {
        std::fs::create_dir_all(f.path(folder)).unwrap();
    }
    f.octahedron("s/surf/lh.white", 2.0);
    // two colours on six vertices, and their table
    let colours = [("one", [10i32, 20, 30]), ("two", [40, 50, 60])];
    let number = |[r, g, b]: [i32; 3]| r + (g << 8) + (b << 16);
    let mut b = 6i32.to_be_bytes().to_vec();
    for v in 0..6i32 {
        b.extend(v.to_be_bytes());
        b.extend(number(colours[usize::from(v > 3)].1).to_be_bytes());
    }
    let word = |b: &mut Vec<u8>, w: &str| {
        b.extend((w.len() as i32 + 1).to_be_bytes());
        b.extend(w.as_bytes());
        b.push(0);
    };
    for n in [1i32, -2, 2] {
        b.extend(n.to_be_bytes());
    }
    word(&mut b, "made");
    b.extend(2i32.to_be_bytes());
    for (k, (name, rgb)) in colours.into_iter().enumerate() {
        b.extend((k as i32).to_be_bytes());
        word(&mut b, name);
        rgb.iter()
            .chain(&[0])
            .for_each(|v| b.extend(v.to_be_bytes()));
    }
    std::fs::write(f.path("s/label/lh.made.annot"), b).unwrap();
    f.text(
        "s/label/lh.top.label",
        "#!ascii label\n2\n0 0 0 0 0\n3 0 0 0 0\n",
    );
    let all = f.path("");
    let areas = ("--annot s lh made", &["4", "2"][..]);
    let label = ("--slabel s lh @s/label/lh.top.label", &["2"][..]);
    for (what, wanted) in [areas, label] {
        let line = format!("--sd {all} {what} --sum @out.txt");
        let (status, out, err) = f.run("mri_segstats", &line, Fix);
        assert_eq!(status, 0, "{what}: {out}{err}");
        let text = String::from_utf8(f.read("out.txt")).unwrap();
        let table = text.lines().filter(|l| !l.starts_with('#'));
        let counts = table.map(|l| l.split_whitespace().nth(2).unwrap());
        assert_eq!(counts.collect::<Vec<_>>(), wanted, "{text}");
    }
    // the file of the regions' colours goes with the program; FreeSurfer leaves it
    let left = || {
        let files = std::fs::read_dir(f.path("")).unwrap();
        let names = files.map(|e| e.unwrap().file_name().into_string().unwrap());
        names.filter(|n| n.starts_with("tmp.")).count()
    };
    assert_eq!(left(), 0);
    let line = format!("--sd {all} --annot s lh made --sum @out.txt");
    assert_eq!(f.run("mri_segstats", &line, Reproduce).0, 0);
    assert_eq!(left(), 1);
}

#[test]
fn frames_of_several_volumes() {
    let f = Folder::new();
    f.volume("a.mgh", [5, 4, 3], |[x, y, z]| (x + 10 * y + z) as u8);
    f.volume("b.mgh", [5, 4, 3], |[x, ..]| (3 * x) as u8);
    let run = |line: &str, mode| f.run("mri_concat", line, mode);
    let floats = |name: &str, count: usize| -> Vec<f32> {
        let bytes = f.read(name)[284..284 + 4 * count].to_vec();
        let words = bytes.as_chunks::<4>().0;
        words.iter().map(|b| f32::from_be_bytes(*b)).collect()
    };
    let (status, out, err) = run("@a.mgh @b.mgh --paired-diff --mul 2 --o @o.mgh", Fix);
    assert_eq!((status, err.as_str()), (0, ""), "{out}");
    // the voxel [4, 3, 2]: 36 less 12, twice
    assert_eq!(floats("o.mgh", 60)[59], 48.0);
    assert_eq!(run("@a.mgh @b.mgh --max-index --o @o.mgh", Fix).0, 0);
    let (status, _, err) = run("@a.mgh @b.mgh --mean --o @o.mgh", Fix);
    assert_eq!((status, err.as_str()), (0, ""));
    assert_eq!(floats("o.mgh", 60)[59], 24.0);
    let (status, out, err) = run("@a.mgh @b.mgh --combine --paired-diff --o @o.mgh", Fix);
    assert!(
        status == 1 && out.ends_with("odd number of frames\n"),
        "{out}"
    );
    assert!(err.contains("FS-1742"));
    let (status, ..) = run(
        "@a.mgh @b.mgh --combine --paired-diff --o @o.mgh",
        Reproduce,
    );
    assert_eq!(status, 139);
    let (_, _, _) = run("@a.mgh --rusage @u --o @o.mgh", Fix);
    let usage = String::from_utf8(f.read("u")).unwrap();
    assert!(usage.starts_with("utimesec    ") && usage.lines().count() == 16);
}

/// A ball of white matter in one of grey matter, brighter towards the last row, with a strand and a
/// voxel of a vessel.
fn head([x, y, z]: [usize; 3]) -> u8 {
    let far = [x, y, z]
        .map(|c| (2 * c as i32 - 39).pow(2))
        .iter()
        .sum::<i32>();
    let noise = ((x * 7 + y * 13 + z * 29) % 5) as i32;
    let level = match far {
        _ if [x, y, z] == [20, 20, 20] => 190,
        0..460 => 100,
        _ if (y, z) == (20, 20) && far < 900 => 96,
        460..900 => 66,
        900..1300 => 20,
        _ => 0,
    };
    let bright = if level > 0 {
        y as i32 / 4 + noise - 5
    } else {
        0
    };
    (level + bright) as u8
}

/// The same voxels in `o.mgh` in the copy of the loops for every width of vectors there is.
fn same_at_every_width(f: &Folder, program: &str, line: &str) {
    let made = larmorx_core::wide::widths().map(|width| {
        larmorx_core::wide::limit(width);
        assert_eq!(f.run(program, line, Fix).0, 0);
        f.voxels("o.mgh", 64_000)
    });
    let made: Vec<_> = made.collect();
    assert!(made.iter().all(|m| *m == made[0]), "{line}");
}

#[test]
fn a_head_made_even() {
    let f = Folder::new();
    f.volume("t1.mgh", [40; 3], head);
    let white = |v: [usize; 3]| if (95..120).contains(&head(v)) { 41 } else { 0 };
    f.volume("aseg.mgh", [40; 3], white);
    let line = "-seed 1 -mprage -aseg @aseg.mgh @t1.mgh @o.mgh";
    let (status, out, err) = f.run("mri_normalize", line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    assert!(
        out.contains("control points removed\nBuilding bias image\n"),
        "{out}"
    );
    // the white matter, from the first row of it to the last
    let made = f.voxels("o.mgh", 64_000);
    let at = |y: usize| f64::from(made[(20 * 40 + y) * 40 + 18]);
    for y in [11, 16, 24, 28] {
        assert!((at(y) - 110.0).abs() <= 5.0, "{y}: {}", at(y));
    }
    // one answer for any number of threads, and by the library's functions (a voxel to tell of)
    for more in ["", "-d 1000 0 0 "] {
        for line in [
            "-no1d -mprage",
            "-no1d -gentle -n 1",
            "-mprage -aseg @aseg.mgh",
        ] {
            let line = format!("{more}-seed 1 {line} @t1.mgh @o.mgh");
            assert_eq!(f.run("mri_normalize", &line, Fix).0, 0);
            let one = f.read("o.mgh")[..284 + 64_000].to_vec();
            let four = f.run_on(4, "mri_normalize", &line.replace("-d 1000 0 0 ", ""), Fix);
            assert_eq!(four.0, 0);
            assert!(one == f.read("o.mgh")[..284 + 64_000], "{line}");
        }
    }
    same_at_every_width(
        &f,
        "mri_normalize",
        "-seed 1 -aseg @aseg.mgh @t1.mgh @o.mgh",
    );
    // by the inside of a surface, and of the same one moved out of the way
    f.octahedron("lh.s", 9.0);
    let shift = "type = 1\nnxforms = 1\nmean = 0 0 0\nsigma = 1\n1 4 4\n1 0 0 300\n0 1 0 0\n0 0 1 0\n0 0 0 1\n";
    let grid = "valid = 1\nfilename = x\nvolume = 40 40 40\nvoxelsize = 1 1 1\nxras = -1 0 0\nyras = 0 0 -1\nzras = 0 1 0\ncras = 0 0 0\n";
    f.text(
        "far.lta",
        &format!("{shift}src volume info\n{grid}dst volume info\n{grid}"),
    );
    let inside = "-sigma 1 -nonmax_suppress 0 -min_dist 1 -surface @lh.s";
    let line = format!("{inside} identity.nofile @t1.mgh @o.mgh");
    let (status, out, err) = f.run("mri_normalize", &line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    let made = f.voxels("o.mgh", 64_000);
    let middle = (16..25).map(|x| f64::from(made[(20 * 40 + 24) * 40 + x]));
    assert!(
        middle.clone().all(|v| (v - 110.0).abs() <= 4.0),
        "{:?}",
        middle.collect::<Vec<_>>()
    );
    assert_eq!(f.run_on(4, "mri_normalize", &line, Fix).0, 0);
    assert!(made == f.voxels("o.mgh", 64_000));
    // (the control volume asked for: the library's functions)
    let more = format!("-w @c.mgh @b.mgh {line}");
    assert_eq!(f.run("mri_normalize", &more, Fix).0, 0);
    assert!(made == f.voxels("o.mgh", 64_000));
    let points = f.voxels("c.mgh", 64_000);
    assert!(points[(20 * 40 + 20) * 40 + 20] == 1 && points[(20 * 40 + 20) * 40 + 30] == 0);
    let line = format!("{inside} @far.lta @t1.mgh @o.mgh");
    let (status, _, err) = f.run("mri_normalize", &line, Fix);
    assert!(status == 1 && err.contains("FS-608"), "{err}");
    assert_eq!(f.run("mri_normalize", "-sigma", Reproduce).0, 1);
}

/// What `mri_normalize` says of the voxel of `-d` at the end of each search: one line a search, whichever
/// part of larmorx writes it (the answers are FreeSurfer's program's, for the same volumes).
#[test]
fn a_voxel_told_of_once_a_search() {
    let f = Folder::new();
    f.volume("t1.mgh", [40; 3], head);
    let white = |v: [usize; 3]| if (95..120).contains(&head(v)) { 41 } else { 0 };
    f.volume("aseg.mgh", [40; 3], white);
    // (a voxel of white matter: whether it is a point, and its value then)
    let of_white: [(&str, &[(&str, u8)]); 6] = [
        ("-no1d -gentle -n 0", &[("NOT ", 101)]),
        ("-no1d -n 0", &[("NOT ", 101)]),
        ("-gentle", &[("NOT ", 101), ("NOT ", 110), ("NOT ", 110)]),
        ("-no1d -n 2", &[("NOT ", 101), ("NOT ", 110), ("", 110)]),
        ("-no1d -aseg @aseg.mgh -n 0", &[("NOT ", 109)]),
        ("-no1d -gentle -aseg @aseg.mgh", &[("NOT ", 109); 3]),
    ];
    for (way, theirs) in of_white {
        for ([x, y, z], outside) in [([18, 20, 20], false), ([1, 1, 1], true)] {
            let line = format!("-seed 1 -mprage -d {x} {y} {z} {way} @t1.mgh @o.mgh");
            let (status, out, err) = f.run("mri_normalize", &line, Fix);
            assert_eq!(status, 0, "{line}: {err}");
            let told = out.lines().filter(|l| l.contains("a control point (T1="));
            let mut told: Vec<_> = told.map(str::to_owned).collect();
            let theirs = theirs.iter().map(|&(not, value)| {
                // (outside the head no voxel is a point)
                let (not, value) = if outside { ("NOT ", 0) } else { (not, value) };
                format!("({x}, {y}, {z}) is {not}a control point (T1={value:2})")
            });
            let mut theirs: Vec<_> = theirs.collect();
            told.sort_unstable();
            theirs.sort_unstable();
            assert_eq!(told, theirs, "{line}");
        }
    }
    let line = "-seed 1 -mprage -no1d -gentle -d 100 0 0 @t1.mgh @o.mgh";
    let (_, out, _) = f.run("mri_normalize", line, Fix);
    assert!(!out.contains("a control point (T1="), "{out}");
}

#[test]
fn the_white_matter_of_a_head() {
    let f = Folder::new();
    f.volume("t1.mgh", [40; 3], head);
    let line = "-wsizemm 9 -mprage -dat @d @t1.mgh @o.mgh";
    let (status, out, err) = f.run("mri_segment", line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    let made = f.voxels("o.mgh", 64_000);
    let at = |[x, y, z]: [usize; 3]| made[(z * 40 + y) * 40 + x];
    // white matter keeps its value; the vessel, the grey matter and the rim are none
    assert_eq!(at([18, 18, 18]), head([18, 18, 18]));
    assert_eq!([at([20, 20, 20]), at([20, 6, 20]), at([1, 1, 1])], [0; 3]);
    let said = String::from_utf8(f.read("d")).unwrap();
    assert!(
        said.starts_with("WM: ") && said.lines().count() == 4,
        "{said}"
    );
    let four = f.run_on(4, "mri_segment", line, Fix);
    assert_eq!((four.0, f.voxels("o.mgh", 64_000)), (0, made));
    // the library's histograms (diagnostics asked for) give the same labels
    let made = f.voxels("o.mgh", 64_000);
    same_at_every_width(&f, "mri_segment", line);
    let line = "-diag-write -wsizemm 9 -mprage -dat @d @t1.mgh @o.mgh";
    assert_eq!(f.run("mri_segment", line, Fix).0, 0);
    assert_eq!(f.voxels("o.mgh", 64_000), made);
    let (status, _, err) = f.run("mri_segment", "-nseg", Fix);
    assert!(status == 1 && err.contains("FS-1219"), "{err}");
    assert_eq!(f.run("mri_segment", "-nseg", Reproduce).0, 139);
}

/// White matter of two halves joined by a bridge, and what a stem below them is: 0 none, 1 right,
/// 2 left, 3 bridge, 4 stem.
fn halves([x, y, z]: [usize; 3]) -> usize {
    let within = |v: usize, a: usize, b: usize| (a..b).contains(&v);
    let half = within(y, 4, 22) && within(z, 5, 27);
    match x {
        3..13 if half => 1,
        19..29 if half => 2,
        13..19 if within(y, 8, 13) && within(z, 7, 25) => 3,
        13..19 if within(y, 17, 30) && within(z, 12, 22) => 4,
        11..21 if within(y, 23, 30) && within(z, 12, 22) => 4,
        _ => 0,
    }
}

#[test]
fn the_white_matter_as_two_hemispheres() {
    let f = Folder::new();
    let near = |v: [usize; 3]| {
        let white = |x: usize, y: usize, z: usize| matches!(halves([x, y, z]), 1 | 2);
        let [x, y, z] = v;
        (x.max(1) - 1..=x + 1).any(|x| white(x, y, z)) || white(x, y + 1, z) || white(x, y, z + 1)
    };
    // a voxel added by hand, one taken out, a hole
    f.volume("wm.mgh", [32; 3], |v| match v {
        [6, 10, 10] | [24, 9, 9] => 0,
        [2, 10, 12] => 255,
        [28, 12, 12] => 1,
        _ if halves(v) > 0 => 100 + ((v[0] * 7 + v[1] * 5 + v[2]) % 20) as u8,
        _ => 0,
    });
    f.volume("aseg.mgh", [32; 3], |v| match halves(v) {
        1 => 41,
        2 => 2,
        3 if (15..17).contains(&v[0]) => 251 + (v[2] / 7) as u8,
        3 if v[0] < 16 => 41,
        3 => 2,
        4 => 16,
        _ if near(v) && v[0] < 16 => 42,
        _ if near(v) => 3,
        _ => 0,
    });
    // (the hemispheres' seeds are looked for 18 mm from the middle)
    f.sized("wm.mgh", 2.0);
    f.sized("aseg.mgh", 2.0);
    let line = "-a @cut.log -segmentation @aseg.mgh @wm.mgh @o.mgh";
    let (status, out, err) = f.run("mri_fill", line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    let made = f.voxels("o.mgh", 32_768);
    let at = |[x, y, z]: [usize; 3]| made[(z * 32 + y) * 32 + x];
    // the sides, the hole filled, the voxel added and the one taken out, no stem
    let voxels = [
        [8, 12, 12],
        [24, 12, 12],
        [6, 10, 10],
        [2, 10, 12],
        [28, 12, 12],
        [15, 26, 16],
    ];
    assert_eq!(voxels.map(at), [127, 255, 127, 127, 0, 0]);
    let said = String::from_utf8(f.read("cut.log")).unwrap();
    assert!(
        said.starts_with("# ") && said.contains("\nCC-CRS "),
        "{said}"
    );
    let four = f.run_on(4, "mri_fill", line, Fix);
    assert_eq!((four.0, f.voxels("o.mgh", 32_768)), (0, made.clone()));

    // two planes: the same sides without the labels
    let line = "-C 0 0 12 -P 0 0 -20 @wm.mgh @o.mgh";
    let (status, out, err) = f.run("mri_fill", line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    let cut = f.voxels("o.mgh", 32_768);
    let differ = made.iter().zip(&cut).filter(|(a, b)| **a > 0 && a != b);
    assert!(differ.count() < 100);
    let four = f.run_on(4, "mri_fill", line, Fix);
    assert_eq!((four.0, f.voxels("o.mgh", 32_768)), (0, cut.clone()));

    // voxels taken out so that the sides' surfaces have fewer holes
    let (status, out, err) = f.run("mri_fill", &format!("-topofix @wm.mgh {line}"), Fix);
    assert_eq!(status, 0, "{out}{err}");
    let fixed = f.voxels("o.mgh", 32_768);
    let differ = fixed.iter().zip(&cut).filter(|(a, b)| a != b);
    assert!(differ.count() < 2_000);
    let (status, _, err) = f.run("mri_fill", "-T", Fix);
    assert!(status == 1 && err.contains("FS-1292"), "{err}");
}

#[test]
fn a_mask_whose_surface_is_one_sphere() {
    let f = Folder::new();
    // a ball with a tunnel, a hollow and two voxels that meet at an edge
    f.volume("m.mgh", [14; 3], |[x, y, z]| {
        let far = [x, y, z]
            .map(|c| (2 * c as i32 - 13).pow(2))
            .iter()
            .sum::<i32>();
        let hole = (x, y) == (6, 6) || [x, y, z] == [9, 6, 6];
        u8::from((far < 90 && !hole) || [x, y, z] == [6, 1, 1])
    });
    let line = "--noverbose --i @m.mgh --match 1 --fix-vol-topo --o @o.mgh";
    let (status, out, err) = f.run("mri_binarize", line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    let made = f.read("o.mgh");
    let four = f.run_on(4, "mri_binarize", line, Fix);
    assert_eq!(four.0, 0);
    let end = 284 + 4 * 14 * 14 * 14;
    assert!(made[..end] == f.read("o.mgh")[..end]);
    // its surface: V - E + F = 2, so that F = 2 V - 4 of triangles
    let line = "--noverbose --i @o.mgh --match 1 --surf @s";
    let (status, out, err) = f.run("mri_binarize", line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    let surface = f.read("s");
    let text = surface.windows(2).position(|w| w == b"\n\n").unwrap() + 2;
    let number = |k: usize| i32::from_be_bytes(surface[text + k..text + k + 4].try_into().unwrap());
    assert_eq!(number(4), 2 * number(0) - 4);
    // as STL: the normal beside each triangle is its own, FreeSurfer's the one before the smoothing (FS-1748)
    let line = "--noverbose --i @o.mgh --match 1 --surf @s.stl --surf-smooth 2";
    let far = |mode| {
        let (status, _, err) = f.run("mri_binarize", line, mode);
        assert!(status == 0 && err.contains("FS-1748"), "{err}");
        let stl = f.read("s.stl");
        let numbers = |b: &[u8]| -> Vec<f64> {
            let four = b.as_chunks::<4>().0.iter();
            four.map(|v| f64::from(f32::from_le_bytes(*v))).collect()
        };
        let faces = stl[84..].as_chunks::<50>().0.iter().map(|face| {
            let v = numbers(&face[..48]);
            let side = |to: usize| [0, 1, 2].map(|k| v[to + k] - v[3 + k]);
            let (a, b) = (side(6), side(9));
            let turned = [1, 2, 0].map(|k| a[k] * b[(k + 1) % 3] - a[(k + 1) % 3] * b[k]);
            let long = turned.iter().map(|v| v * v).sum::<f64>().sqrt();
            let own = (0..3).map(|k| (v[k] - turned[k] / long).abs());
            own.fold(0.0, f64::max)
        });
        faces.fold(0.0, f64::max)
    };
    assert!(far(Fix) < 1e-5 && far(Reproduce) > 0.1);
    // as GIFTI: the points and the triangles, with the volume's place
    let line = "--noverbose --i @o.mgh --match 1 --surf @s.gii";
    let (status, _, err) = f.run("mri_binarize", line, Fix);
    assert_eq!(status, 0, "{err}");
    let gii = String::from_utf8(f.read("s.gii")).unwrap();
    for part in [
        "NIFTI_INTENT_POINTSET",
        "NIFTI_INTENT_TRIANGLE",
        &format!("Dim0=\"{}\"", number(0)),
        &format!("Dim0=\"{}\"", number(4)),
        "<![CDATA[14]]>",
        "NIFTI_XFORM_SCANNER_ANAT",
    ] {
        assert!(gii.contains(part), "{part}");
    }
}

#[test]
fn the_callosum_between_two_hemispheres() {
    let f = Folder::new();
    std::fs::create_dir_all(f.path("s/mri")).unwrap();
    // FreeSurfer turns the head upright around voxel 128
    let size = [140, 136, 138];
    let at = |v: [usize; 3]| [v[0] as i32 - 70, v[1] as i32 - 70, v[2] as i32 - 69];
    let label = |v: [usize; 3]| {
        let [x, y, z] = at(v);
        let far = 4 * y * y + 3 * z * z;
        let bridge = x.abs() < 8 && (-8..0).contains(&(y - z * z / 60)) && z.abs() < 23;
        // the sides run into each other in the callosum
        let mixed = if bridge {
            (y * 7 + z * 5).rem_euclid(3) - 1
        } else {
            0
        };
        match x + mixed > 0 {
            left if bridge || (x.abs() >= 3 && x.abs() < 18 && far < 2700) => {
                [41, 2][left as usize]
            }
            left if x.abs() < 22 && far < 4096 => [42, 3][left as usize],
            _ => 0,
        }
    };
    f.volume("s/mri/aseg.mgz", size, label);
    f.volume("s/mri/norm.mgz", size, |v| match label(v) {
        0 => 0,
        2 | 41 => 110,
        _ => 60,
    });
    let line = "-m 1 -lta @up.lta -o ../../o.mgh -sdir @ s".replace("@ ", &(f.path("") + " "));
    let (status, out, err) = f.run("mri_cc", &line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    let count = size.iter().product();
    let made = f.voxels("o.mgh", count);
    let voxel = |[x, y, z]: [usize; 3]| made[(z * size[1] + y) * size[0] + x];
    // five parts from the back to the front, five columns wide; the rest as it was
    assert!((252..255).contains(&voxel([70, 66, 69])));
    let parts: std::collections::BTreeSet<u8> = made.iter().copied().filter(|&v| v > 250).collect();
    assert_eq!(
        parts.into_iter().collect::<Vec<_>>(),
        [251, 252, 253, 254, 255]
    );
    let wide = (0..size[0]).filter(|&x| voxel([x, 66, 69]) > 250).count();
    assert_eq!((wide, voxel([60, 66, 69]), voxel([80, 66, 69])), (5, 41, 2));
    assert!(
        String::from_utf8(f.read("up.lta"))
            .unwrap()
            .contains("type      = 0")
    );
    let four = f.run_on(4, "mri_cc", &line, Fix);
    assert_eq!((four.0, f.voxels("o.mgh", count) == made), (0, true));
    let (status, _, err) = f.run("mri_cc", "-d", Fix);
    assert!(status == 1 && err.contains("FS-1203"), "{err}");
    assert_eq!(f.run("mri_cc", "-d 51", Reproduce).0, 139);
}

#[test]
fn a_volume_converted() {
    let f = Folder::new();
    let ramp = |[x, y, z]: [usize; 3]| (x + 10 * y + 50 * z) as u8;
    f.volume("a.mgh", [5, 4, 3], ramp);
    f.volume("b.mgh", [5, 4, 3], |v| ramp(v) + 100);
    let run = |line: &str, mode| f.run("mri_convert", line, mode);
    let done = |line: &str| {
        let (status, out, err) = run(line, Fix);
        assert_eq!((status, err.as_str()), (0, ""), "{line}: {out}");
        out
    };
    let sizes = |name: &str| {
        let b = f.read(name);
        [1, 2, 3, 4].map(|k| i32::from_be_bytes(b[4 * k..4 * k + 4].try_into().unwrap()))
    };
    // the same bytes, whatever the order of the arguments; the image's text as the program writes it
    let out = done("-i @a.mgh -o @o.mgh");
    assert!(out.contains("i_ras = (-1, 0, 0)\n"), "{out}");
    assert_eq!(f.voxels("o.mgh", 60), f.voxels("a.mgh", 60));
    // cut, and every second voxel
    done("@a.mgh @o.mgh --crop 2 2 1 --cropsize 3 2 1");
    assert_eq!(sizes("o.mgh"), [3, 2, 1, 1]);
    done("@a.mgh @o.mgh --slice-reverse");
    assert_eq!(f.voxels("o.mgh", 1), [100]);
    // two files of one frame, then the second alone, on the grid of another volume
    assert_eq!(f.run("mri_concat", "@a.mgh @b.mgh --o @two.mgh", Fix).0, 0);
    done("@two.mgh @o.mgh -f 1 -odt uchar --no_scale 1");
    assert_eq!(f.voxels("o.mgh", 60), f.voxels("b.mgh", 60));
    // several frames onto another grid: FreeSurfer's program crashes
    let line = "@two.mgh @o.mgh --like @b.mgh";
    let (status, _, err) = run(line, Fix);
    assert!(status == 0 && err.contains("FS-1743"), "{err}");
    assert_eq!(sizes("o.mgh"), [5, 4, 3, 2]);
    assert_eq!(run(line, Reproduce).0, 139);
    // moved by whole voxels: scanner x is -x of the voxels, y is z, z is -y
    f.text(
        "t.xfm",
        &XFM.replace("0 0 2\n", "0 0 -1\n")
            .replace("0 3\n", "0 1\n")
            .replace("1 4;", "1 0;"),
    );
    assert_eq!(run("@a.mgh @o.mgh -at @t.xfm -rt nearest", Fix).0, 0);
    let moved = f.voxels("o.mgh", 60);
    assert_eq!((moved[0], moved[20 + 6]), (0, ramp([0, 1, 0])));
    // one line a voxel
    done("@a.mgh @o.txt --ascii+crsf");
    let text = String::from_utf8(f.read("o.txt")).unwrap();
    assert_eq!(text.lines().count(), 60);
    let (status, _, err) = run("@a.mgh @o.mgh -rt foo", Fix);
    assert!(
        status == 1 && err.contains("unknown resample type \"foo\""),
        "{err}"
    );
}

#[test]
fn a_head_converted_at_every_width() {
    let f = Folder::new();
    f.volume("h.mgh", [40, 40, 40], head);
    f.text(
        "t.xfm",
        "MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n\
                     1 0.125 0 2\n-0.125 1 0.0625 3\n0 -0.0625 1 4;\n",
    );
    let ways = ["", "-rt nearest", "-rt weighted"];
    for way in ways {
        same_at_every_width(
            &f,
            "mri_convert",
            &format!("@h.mgh @o.mgh -at @t.xfm {way}"),
        );
    }
    for line in [
        "-rl @h.mgh -oni 40",
        "--fwhm 3",
        "-odt uchar -sc 0.7",
        "--erode-seg 1",
        "--dil-seg 1",
    ] {
        same_at_every_width(&f, "mri_convert", &format!("@h.mgh @o.mgh {line}"));
        let one = f.voxels("o.mgh", 64_000);
        let line = format!("@h.mgh @o.mgh {line}");
        assert_eq!(f.run_on(3, "mri_convert", &line, Fix).0, 0);
        assert_eq!(f.voxels("o.mgh", 64_000), one, "{line}");
    }
}

/// Two halves on a stem, cut by the planes given.
#[test]
fn hemispheres_that_touch_themselves() {
    let f = Folder::new();
    // (a strand that hangs on one half meets it by an edge alone; a voxel beside both is filled)
    let white = |[x, y, z]: [usize; 3]| {
        let half = (4..15).contains(&x) || (17..28).contains(&x);
        let body = half && (6..16).contains(&y) && (6..26).contains(&z);
        let bridge = (13..19).contains(&x) && (9..12).contains(&y) && (8..24).contains(&z);
        let stem = (12..20).contains(&x) && (14..28).contains(&y) && (12..20).contains(&z);
        let strand = (x, y) == (28, 16) && (10..15).contains(&z) || (x, y, z) == (28, 15, 14);
        // (a loop above the half meets it by a corner alone: seen along the slices only)
        let looped = matches!(
            (x, y, z),
            (28, 16, 26 | 27) | (28, 14 | 15, 27) | (27, 14, 26 | 27)
        );
        if body || bridge || stem || strand || looped {
            110
        } else {
            0
        }
    };
    f.volume("w.mgh", [32, 32, 32], white);
    f.sized("w.mgh", 2.0);
    let line = "-C 0 0 11 -P 0 0 -20 @w.mgh @o.mgh";
    let (status, _, err) = f.run("mri_fill", line, Reproduce);
    assert_eq!(status, 0, "{err}");
    let side = f.voxels("o.mgh", 32_768);
    let at = |x: usize, y: usize, z: usize| side[(z * 32 + y) * 32 + x];
    assert!(at(28, 16, 11) == at(27, 15, 11) && at(28, 16, 11) != 0);
    assert!(at(27, 16, 11) != 0 || at(28, 15, 11) != 0, "{err}");
    let corner = |side: &[u8]| {
        let block = (0..8).map(|n| [27 + (n & 1), 15 + (n >> 1 & 1), 25 + (n >> 2)]);
        block
            .filter(|&[x, y, z]| side[(z * 32 + y) * 32 + x] != 0)
            .count()
    };
    assert_eq!(corner(&side), 2);
    let (status, _, err) = f.run("mri_fill", line, Fix);
    assert!(status == 0 && err.contains("FS-1297"), "{err}");
    assert_eq!(corner(&f.voxels("o.mgh", 32_768)), 4);
}

#[test]
fn a_volume_on_another_grid() {
    let f = Folder::new();
    let size = [18, 7, 6];
    let count = size.iter().product::<usize>();
    f.volume("a.mgh", size, |[x, y, z]| (10 * x + 3 * y + z + 1) as u8);
    let onto = |line: &str, threads: usize, mode| {
        let line = format!("--mov @a.mgh {line} --o @x.mgh");
        let (status, out, err) = f.run_on(threads, "mri_vol2vol", &line, mode);
        assert_eq!(status, 0, "{line}: {out}{err}");
        f.read("x.mgh")
    };
    let itself = "--targ @a.mgh --regheader --precision uchar";
    let voxels = f.voxels("a.mgh", count);
    for how in ["--nearest", "", "--cubic", "--inv"] {
        for threads in [1, 3] {
            let x = onto(&format!("{itself} {how}"), threads, Fix);
            assert_eq!(x[284..284 + count], voxels, "{how}");
        }
    }
    // (a fill's volume is one of floats, whatever type is asked for)
    for threads in [1, 3] {
        let line = format!("{itself} --fill-average --fill-upsample 1");
        let x = onto(&line, threads, Fix);
        let floats = x[284..284 + 4 * count].as_chunks::<4>().0.iter();
        let values: Vec<u8> = floats.map(|b| f32::from_be_bytes(*b) as u8).collect();
        assert_eq!((x[23], values), (3, voxels.clone()));
    }
    // (tkregister's first axis runs against the columns)
    let at = |x: &[u8], [i, j, k]: [usize; 3]| x[284 + (k * 7 + j) * 18 + i];
    let x = onto(&format!("{itself} --nearest --trans 2 0 0"), 1, Reproduce);
    assert_eq!([0, 1, 2, 17].map(|i| at(&x, [i, 4, 3])), [0, 0, 16, 166]);
    let x = onto(&format!("{itself} --trans -0.5 0 0"), 1, Reproduce);
    assert_eq!([0, 5, 16].map(|i| at(&x, [i, 0, 0])), [6, 56, 166]);
    // the header alone: the voxels stay, the place moves
    let x = onto(
        "--targ @a.mgh --regheader --trans 2 0 0 --no-resample",
        1,
        Fix,
    );
    assert_eq!(x[284..284 + count], voxels);
    let centre = |x: &[u8]| f32::from_be_bytes([x[78], x[79], x[80], x[81]]);
    assert_eq!(centre(&x).abs(), 2.0);
    // the box of the voxels above 0, which FreeSurfer cuts one voxel larger (FS-1181)
    let within = |[x, y, z]: [usize; 3]| (2..5).contains(&x) && (1..3).contains(&y) && z == 2;
    f.volume("a.mgh", size, |p| if within(p) { 9 } else { 0 });
    let columns = |x: &[u8]| [7, 11, 15].map(|k| x[k]);
    let line = "--crop 1 --downsample 1 1 1";
    assert_eq!(columns(&onto(line, 1, Fix)), [3, 2, 1]);
    assert_eq!(columns(&onto(line, 1, Reproduce)), [4, 3, 2]);
    // the soap bubble of fewer than no passes: beside a control point, in floats, the control points' mean
    let points = |[x, y, z]: [usize; 3]| u8::from([[5, 3, 3], [8, 3, 3]].contains(&[x, y, z]));
    f.volume("points.mgh", size, points);
    f.volume("a.mgh", size, |[x, y, z]| (10 * x + 3 * y + z + 1) as u8);
    let (status, out, err) = f.run("mri_convert", "@a.mgh @f.mgh -odt float", Fix);
    assert_eq!(status, 0, "{out}{err}");
    let line = "--mov @f.mgh --targ @f.mgh --regheader --soap @points.mgh -1 --o @x.mgh";
    let (status, out, err) = f.run("mri_vol2vol", line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    let x = f.read("x.mgh");
    let value = |[i, j, k]: [usize; 3]| {
        let at = 284 + 4 * ((k * 7 + j) * 18 + i);
        f32::from_be_bytes(x[at..at + 4].try_into().unwrap())
    };
    // (63 and 93 at the two points; both are near column 6, one is near column 4, none near column 11)
    let found = [[5, 3, 3], [6, 3, 3], [4, 3, 3], [11, 3, 3]].map(value);
    assert_eq!(found, [63.0, 78.0, 63.0, 123.0]);
    let (status, _, err) = f.run("mri_vol2vol", &format!("{line} --inv"), Fix);
    assert!(status == 1 && err.contains("FS-2194"), "{err}");
    // what cannot be done (FreeSurfer's folder is asked for where a file of it is read: FS-2023)
    let run = |line: &str, mode| f.run("mri_vol2vol", line, mode);
    let atlas = run("--mov @a.mgh --s s --tal --o @x.mgh", Fix);
    assert_eq!(
        (atlas.0, &atlas.1[..]),
        (1, "ERROR: FREESURFER_HOME undefined.\n")
    );
    let (status, out, _) = run("--mov @a.mgh --regheader --o @x.mgh", Fix);
    assert_eq!(status, 1);
    assert!(
        out.ends_with("ERROR: No target volume supplied.\n"),
        "{out}"
    );
    let (status, _, err) = run("--mov @a.mgh --foo", Fix);
    assert_eq!((status, &err[..]), (255, "ERROR: Option --foo unknown\n"));
    let alone = "--mov @a.mgh --crop 1 --downsample 1 1 1 --disp @x.mgh";
    assert_eq!(run(alone, Reproduce).0, 139);
    assert_eq!(run(alone, Fix).0, 1);
}

#[test]
fn two_volumes_of_a_head_registered() {
    let f = Folder::new();
    // the same head, moved by two voxels along the columns, in another contrast
    f.volume("ref.mgh", [40; 3], head);
    let moved = |[x, y, z]: [usize; 3]| 200 - head([(x + 2).min(39), y, z]);
    f.volume("mov.mgh", [40; 3], moved);
    f.text("FreeSurferColorLUT.txt", "0 Unknown 0 0 0 0\n");
    let ends = "--mov @mov.mgh --ref @ref.mgh --lta @o.lta";
    let quick = "--sep 4 --bf-lim 6 --bf-nsamp 6 --nitersmax 2 --ftol 0.001 --linmintol 0.05";
    let register = |line: &str, threads: usize, mode| {
        let (status, out, err) = f.run_on(threads, "mri_coreg", line, mode);
        assert_eq!(status, 0, "{line}: {out}{err}");
        // (the seconds, the folder and the count of threads are not the result)
        let told = |l: &&str| {
            !["Opt", "mri_coreg Run", "cwd", "nthreads", "user"]
                .iter()
                .any(|s| l.starts_with(s))
        };
        let out: Vec<String> = out.lines().filter(told).map(str::to_owned).collect();
        let text = String::from_utf8(f.read("o.lta")).unwrap();
        let rows = text.lines().skip_while(|l| *l != "1 4 4").skip(1).take(4);
        let numbers = rows.flat_map(|l| l.split_whitespace().map(|v| v.parse::<f64>().unwrap()));
        (out, numbers.collect::<Vec<f64>>())
    };
    let (out, m) = register(&format!("{ends} {quick}"), 1, Fix);
    // (the head is round, so its turn is free: its middle is looked for)
    let maps = |m: &[f64], from: [f64; 3], to: [f64; 3]| {
        let at = |r: usize| (0..3).map(|c| m[4 * r + c] * from[c]).sum::<f64>() + m[4 * r + 3];
        let near = (0..3).all(|r| (at(r) - to[r]).abs() < 0.6);
        assert!(near, "{m:?}");
    };
    maps(&m, [18.0, 20.0, 20.0], [20.0; 3]);
    // the same on every count of threads and in every width of vectors
    assert_eq!(
        register(&format!("{ends} {quick}"), 3, Fix),
        (out.clone(), m.clone())
    );
    for width in larmorx_core::wide::widths() {
        larmorx_core::wide::limit(width);
        assert_eq!(
            register(&format!("{ends} {quick}"), 1, Fix),
            (out.clone(), m.clone())
        );
    }
    // between scanner coordinates, where FreeSurfer writes the voxels' matrix (FS-1749): the columns run
    // from the head's right to its left
    let line = format!("{ends} {quick} --ras2ras");
    assert_eq!(
        register(&line, 1, Reproduce).1,
        register(&format!("{ends} {quick}"), 1, Reproduce).1
    );
    let scanner = register(&line, 1, Fix).1;
    maps(&scanner, [2.0, 0.0, 0.0], [0.0; 3]);
    // its parameters back from the file, one of a mirror's, the distance between two
    let (status, out, _) = f.run("mri_coreg", "--mat2par @o.lta", Fix);
    assert!(status == 0 && out.split_whitespace().count() == 12, "{out}");
    let (status, out, _) = f.run("mri_coreg", "--rms 50 nofile @o.lta @o.lta", Fix);
    assert_eq!((status, &out[..]), (0, "rms         0.0000000000\n"));
    // against a subject's volumes, without FreeSurfer's folder (its program crashes there: FS-1315)
    std::fs::create_dir_all(f.path("s/mri")).unwrap();
    f.volume("s/mri/brainmask.mgz", [40; 3], head);
    f.volume("s/mri/aparc+aseg.mgz", [40; 3], |v| u8::from(head(v) > 30));
    let (status, out, err) = f.run(
        "mri_coreg",
        &format!("--mov @mov.mgh --s s --lta @o.lta {quick}"),
        Fix,
    );
    assert!(status == 0 && err.contains("FS-1315"), "{out}{err}");
    // what cannot be done
    let run = |line: &str| f.run("mri_coreg", line, Fix);
    assert!(
        run("--mov @mov.mgh --lta @o.lta")
            .1
            .ends_with("ERROR: must spec --ref\n")
    );
    assert_eq!(run("--ftol").0, 255);
    let (status, out, _) = run(&format!("{ends} --trans 500 0 0 --sep 4"));
    assert_eq!(status, 1);
    assert!(
        out.ends_with("ERROR: mov and ref do not overlap\n"),
        "{out}"
    );
    let (status, _, err) = run(&format!("{ends} --sep 0"));
    assert!(status == 1 && err.contains("FS-1323"), "{err}");
}

/// The numbers of a transform's file, a row of four after the other.
fn matrix(f: &Folder, name: &str) -> Vec<f64> {
    let text = String::from_utf8(f.read(name)).unwrap();
    let rows = text.lines().skip_while(|l| *l != "1 4 4").skip(1).take(4);
    rows.flat_map(|l| l.split_whitespace().map(|v| v.parse::<f64>().unwrap()))
        .collect()
}

/// A head of ellipsoids moved by `by` voxels along the columns, one of its scans with something bright in it.
fn scan(by: usize, bright: bool) -> impl Fn([usize; 3]) -> u8 {
    move |[x, y, z]| {
        let [x, y, z] = [x + by, y, z].map(|v| v as i64 - 20);
        let blob = bright && (x + 8).pow(2) + (y - 5).pow(2) + z * z < 9;
        let inside = |a: i64, b: i64, c: i64, r: i64| x * x * a + y * y * b + z * z * c < r;
        let level = 70 * i64::from(inside(9, 7, 11, 1900)) + 60 * i64::from(inside(6, 9, 8, 900));
        let spot = 50 * i64::from((x - 6).pow(2) + (y + 6).pow(2) + (z - 4).pow(2) < 14);
        (level - spot * i64::from(level > 0) + 120 * i64::from(blob)).clamp(0, 255) as u8
    }
}

#[test]
fn two_scans_of_a_head_registered_robustly() {
    let f = Folder::new();
    f.volume("ref.mgh", [40; 3], scan(0, false));
    f.volume("mov.mgh", [40; 3], scan(2, true));
    let ends = "--mov @mov.mgh --dst @ref.mgh --lta @o.lta --vox2vox";
    let register = |line: &str, threads: usize, mode| {
        let line = format!("{ends} {line}");
        let (status, out, err) = f.run_on(threads, "mri_robust_register", &line, mode);
        assert_eq!(status, 0, "{line}: {out}{err}");
        let told = |l: &&str| !l.starts_with("Registration took") && !l.contains("o.lta");
        let out: Vec<String> = out.lines().filter(told).map(str::to_owned).collect();
        (out, matrix(&f, "o.lta"))
    };
    let near = |m: &[f64], x: f64, by: f64| {
        let to = [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let off = m.iter().zip(to).map(|(a, b)| (a - b).abs());
        assert!(off.fold(0.0, f64::max) < by, "{m:?}");
    };
    // what is in one scan alone does not pull the other along
    let robust = register("--satit --iscale", 1, Fix);
    near(&robust.1, 2.0, 0.05);
    // one answer for any number of threads, in every width of vectors and in both modes
    assert_eq!(register("--satit --iscale", 3, Fix), robust);
    assert_eq!(register("--satit --iscale", 1, Reproduce), robust);
    for width in larmorx_core::wide::widths() {
        larmorx_core::wide::limit(width);
        assert_eq!(register("--satit --iscale", 1, Fix), robust);
    }
    // by another measure; without the space half-way; no movement at all
    let other = register("--cost NMI --transonly --powelltol 0.01", 1, Fix);
    near(&other.1, 2.0, 0.3);
    assert_eq!(
        register("--cost NMI --transonly --powelltol 0.01", 3, Fix),
        other
    );
    near(&register("--sat 6 --nosym", 1, Fix).1, 2.0, 0.1);
    near(&register("--sat 6 --iscaleonly", 1, Fix).1, 0.0, 1e-9);
    // what cannot be done
    let run = |line: &str, mode| f.run("mri_robust_register", line, mode);
    assert_eq!(run(ends, Fix).0, 1);
    let endless = format!("{ends} --satit --wlimit -1");
    let (status, _, err) = run(&endless, Fix);
    assert!(status == 1 && err.contains("FS-1842"), "{err}");
}

#[test]
fn one_volume_out_of_several_scans() {
    let f = Folder::new();
    for (k, by) in [1, 0, 2].into_iter().enumerate() {
        f.volume(&format!("{k}.mgh"), [40; 3], scan(by, k == 0));
    }
    let ends = "--mov @0.mgh @1.mgh @2.mgh --template @t.mgh --lta @0.lta @1.lta @2.lta --vox2vox";
    let made = |line: &str, threads: usize| {
        let line = format!("{ends} {line}");
        let (status, out, err) = f.run_on(threads, "mri_robust_template", &line, Fix);
        assert_eq!(status, 0, "{line}: {out}{err}");
        let maps = [0, 1, 2].map(|k| matrix(&f, &format!("{k}.lta")));
        (maps, f.voxels("t.mgh", 64_000))
    };
    // in the first scan's place: the others lie a voxel before it and a voxel past it
    let line = "--sat 6 --inittp 1 --fixtp --noit";
    let (maps, voxels) = made(line, 1);
    let shifts = maps.each_ref().map(|m| m[3]);
    let off = shifts.iter().zip([0.0, -1.0, 1.0]).map(|(a, b)| a - b);
    assert!(off.map(f64::abs).fold(0.0, f64::max) < 0.1, "{shifts:?}");
    // the median leaves out what is bright in one scan alone
    let at = 11 + 40 * (25 + 40 * 20);
    let first = f.voxels("0.mgh", 64_000);
    assert!(
        first[at] > 180 && voxels[at] < 150,
        "{} {}",
        first[at],
        voxels[at]
    );
    // the rounds over all scans, on any number of threads
    let line = "--satit --inittp 1 --iscale --maxit 2";
    let round = made(line, 1);
    assert_eq!(made(line, 3), round);
    // between the scans' places: they lie as far from one another as before
    let shifts = round.0.each_ref().map(|m| m[3]);
    assert!((shifts[2] - shifts[1] - 2.0).abs() < 0.1, "{shifts:?}");
    // the volumes on the way beside the template, in the folder that its whole name says (on Windows with `\` alone)
    let line = "--mov @0.mgh @1.mgh @2.mgh --template @t.mgh --sat 6 --inittp 1 --maxit 1 --debug";
    let (status, out, err) = f.run("mri_robust_template", line, Fix);
    assert_eq!(status, 0, "{out}{err}");
    assert!(!f.read("template-it0.mgz").is_empty(), "{out}");
    // no transforms from FreeSurfer's first place among the coordinates (FS-1840)
    let (status, _, err) = f.run(
        "mri_robust_template",
        "--mov @0.mgh @1.mgh @2.mgh --template @t.mgh --sat 6 --inittp 0 --maxit 0",
        Fix,
    );
    assert!(status == 0 && err.contains("FS-1840"), "{err}");
}

#[test]
fn a_volume_in_the_rare_formats() {
    let f = Folder::new();
    let size = [7, 6, 4];
    let count = size.iter().product::<usize>();
    f.volume("a.mgh", size, |[x, y, z]| (x * 31 + y * 7 + z * 3) as u8);
    let voxels = f.voxels("a.mgh", count);
    let convert = |line: &str| {
        let (status, out, err) = f.run("mri_convert", line, Fix);
        assert_eq!(status, 0, "{line}: {out}{err}");
    };
    for (made, more) in [("m.gii", ""), ("m.mnc", ""), ("m.gdf", "-gis @m")] {
        convert(&format!("@a.mgh @{made} {more}"));
        convert(&format!("@{made} @x.mgh -odt uchar --no_scale 1"));
        assert_eq!(f.voxels("x.mgh", count), voxels, "{made}");
    }
    let nrrd = "NRRD0004\ntype: uint8\ndimension: 3\nspace: left-posterior-superior\n\
                sizes: 7 6 4\nspace directions: (1,0,0) (0,1,0) (0,0,1)\n\
                space origin: (0,0,0)\nencoding: raw\n\n";
    std::fs::write(f.path("m.nrrd"), [nrrd.as_bytes(), &voxels].concat()).unwrap();
    convert("@m.nrrd @x.mgh -odt uchar --no_scale 1");
    assert_eq!(f.voxels("x.mgh", count), voxels);
    // a surface as text: the corners' count first in a list of triangles
    let line = "--noverbose --i @a.mgh --min 100 --surf @s.tri";
    assert_eq!(f.run("mri_binarize", line, Fix).0, 0);
    let text = String::from_utf8(f.read("s.tri")).unwrap();
    let corners: usize = text.lines().next().unwrap().trim().parse().unwrap();
    assert!(corners > 20 && text.lines().count() > corners);
}

/// An output into a folder that is not there yet, named in full with the computer's own separators.
#[test]
fn a_volume_into_a_new_folder() {
    let f = Folder::new();
    f.volume("in.mgh", [4, 5, 6], uneven);
    let name: std::path::PathBuf = [&f.path("new"), "out.mgh"].iter().collect();
    let name = name.to_str().unwrap();
    for (k, mode) in [Fix, Reproduce].into_iter().enumerate() {
        // (the second time the folder is there)
        let line = format!("--mov @in.mgh --targ @in.mgh --regheader --o {name} --no-save-reg");
        let (status, out, err) = f.run("mri_vol2vol", &line, mode);
        assert_eq!(status, 0, "{k}: {out}{err}");
        let made = std::fs::read(name).unwrap()[284..284 + 480].to_vec();
        let made = made
            .chunks(4)
            .map(|b| f32::from_be_bytes(b.try_into().unwrap()) as u8);
        assert!(made.eq(f.voxels("in.mgh", 120)), "{k}");
    }
}

/// The holes of a subject's surfaces, whose transform to Talairach space beside them cannot be read.
#[test]
fn a_transform_beside_a_surface() {
    let f = Folder::new();
    for folder in ["s/surf", "s/mri/transforms"] {
        std::fs::create_dir_all(f.path(folder)).unwrap();
    }
    f.volume("seg.mgh", [4, 5, 6], uneven);
    f.octahedron("s/surf/lh.orig.nofix", 2.0);
    f.octahedron("s/surf/rh.orig.nofix", 2.0);
    f.text("s/mri/transforms/talairach.xfm", "nothing\n");
    let all = f.path("");
    let line = format!("--seg @seg.mgh --sd {all} --subject s --euler --sum @out.txt");
    let (status, out, err) = f.run("mri_segstats", &line, Reproduce);
    assert_eq!(status, 0, "{out}{err}");
    let said = "mrisReadTransform: could not read xform file '";
    assert_eq!(err.matches(said).count(), 2, "{err}");
    let table = String::from_utf8(f.read("out.txt")).unwrap();
    assert!(table.contains("SurfaceHoles"), "{table}");
}

/// `mri_watershed` on a ball of white matter in grey matter, fluid, bone and skin: the options that end the program
/// at once, and the watershed alone, which leaves the ball and the grey matter.
#[test]
fn a_head_without_its_skull() {
    let f = Folder::new();
    let far = |[x, y, z]: [usize; 3]| {
        [x, y, z]
            .iter()
            .map(|&v| (v as i32 - 128) * (v as i32 - 128))
            .sum::<i32>()
    };
    f.volume("head.mgh", [256; 3], |at| match far(at) {
        r if r < 34 * 34 => 110,
        r if r < 38 * 38 => 70,
        r if r < 42 * 42 => 18,
        r if r < 45 * 45 => 8,
        r if r < 49 * 49 => 95,
        _ => 0,
    });
    let run = |words: &str, mode| f.run("mri_watershed", words, mode);
    let (status, said, _) = run("-T1 -wat @head.mgh @out.mgh", Reproduce);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("Main component: "));
    let brain = f.voxels("out.mgh", 1 << 24);
    let kept = |r: std::ops::Range<i32>| {
        let there = (0..1 << 24).filter(|&k| r.contains(&far([k % 256, k / 256 % 256, k >> 16])));
        let (mut on, mut n) = (0, 0);
        for k in there {
            n += 1;
            on += usize::from(brain[k] != 0);
        }
        on as f64 / f64::from(n)
    };
    assert_eq!(kept(0..34 * 34), 1.0);
    assert!(kept(34 * 34..38 * 38) > 0.99);
    assert_eq!(kept(46 * 46..60 * 60), 0.0);
    // whole names, whatever a system writes between their parts
    let (status, ..) = run("-copy @head.mgh @same.mgh", Fix);
    assert_eq!(
        (status, f.voxels("same.mgh", 1 << 24)),
        (0, f.voxels("head.mgh", 1 << 24))
    );
    f.volume("mask.mgh", [256; 3], |[x, ..]| u8::from(x < 128));
    let (status, said, _) = run("-sa-xmask @head.mgh @out.mgh @mask.mgh", Fix);
    assert_eq!(status, 0);
    assert!(said.contains(&format!("Reading 4 {}\n", f.path("mask.mgh"))));
    assert!(
        f.voxels("out.mgh", 1 << 24)
            .chunks(256)
            .all(|row| row[..128].iter().all(|&v| v == 0))
    );
    // values that are missing: FreeSurfer's crash, or an error
    assert_eq!(run("-man 3", Reproduce).0, 139);
    let (status, said, error) = run("-man 3", Fix);
    assert_eq!(status, 1);
    assert!(error.contains("option -man needs 3 values"));
    assert!(said.contains("mri_watershed"));
    let (status, said, _) = run("-T1 -s 1 2 300 @head.mgh @out.mgh", Fix);
    assert_eq!(status, 1);
    assert!(said.contains("seed point outside the volume"));
}
