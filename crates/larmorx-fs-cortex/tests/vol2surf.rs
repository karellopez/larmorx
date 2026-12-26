// SPDX-License-Identifier: Apache-2.0
//! `mri_vol2surf` on subjects made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux x64 by
//! `validation/investigations/freesurfer-cleanroom-cortex/golden.py`), every number of threads and every vector width, the programs of their own,
//! the messages, and the defects' two ways.

use std::collections::BTreeMap;
use std::path::Path;

mod made;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

use made::{Stream, made};

struct Run {
    status: i32,
    out: String,
    err: String,
    files: BTreeMap<String, Vec<u8>>,
}

/// The frames of the series: past sixteen, so that both of the sampler's loops run.
const FRAMES: i32 = 19;

/// The crate's made subject `s`; beside it a sphere for its left side (its right side's surface), a subject `t` whose sphere is another
/// one's, a series of the functional volume, and parts of the grey and white matter.
fn more(at: &Path) {
    made(at);
    let read = |n: &str| std::fs::read(at.join(n)).expect("a file");
    let write = |n: &str, b: &[u8]| {
        let to = at.join(n);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::write(to, b).expect("written");
    };
    write("s/surf/lh.sphere.reg", &read("s/surf/lh.white"));
    write(
        "t/surf/lh.sphere.reg",
        &moved(&read("s/surf/rh.white"), 36.0),
    );
    write("t/surf/lh.white", &read("s/surf/rh.white"));
    write("far/surf/lh.sphere.reg", &read("s/surf/rh.white"));
    write("t/label/lh.cortex.label", &read("s/label/rh.cortex.label"));
    let one = read("mov.mgh");
    let (head, rest) = one.split_at(284);
    let (voxels, tail) = rest.split_at(rest.len() - 20);
    let mut series = head.to_vec();
    series[16..20].copy_from_slice(&FRAMES.to_be_bytes());
    let numbers = |b: &[u8]| -> Vec<f32> {
        let four = b.as_chunks::<4>().0;
        four.iter().map(|&b| f32::from_be_bytes(b)).collect()
    };
    let bytes = |v: Vec<f32>| -> Vec<u8> { v.into_iter().flat_map(f32::to_be_bytes).collect() };
    let first = numbers(voxels);
    for f in 0..FRAMES {
        let mut next = first.clone();
        next.rotate_left(7 * f as usize);
        series.extend(bytes(
            next.into_iter().map(|v| v - 3.0 * f as f32).collect(),
        ));
    }
    series.extend(tail);
    write("series.mgh", &series);
    // (numbers that are none, infinite ones and zeros below 0, here and there)
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.0, -0.0];
    let strange = first.iter().enumerate();
    let strange = strange.map(|(k, &v)| if k % 23 == 7 { odd[k / 23 % 5] } else { v });
    write("odd.mgh", &[head, &bytes(strange.collect()), tail].concat());
    let part = |low: f32, high: f32| {
        let v = first
            .iter()
            .map(|&v| f32::from(u8::from(v >= low && v < high)));
        let more = first.iter().map(|&v| (v as i32 % 4) as f32 / 8.0);
        let v = v.zip(more).map(|(a, b)| 0.5 * a + b).collect();
        [head, &bytes(v), tail].concat()
    };
    write("p.gm.mgz", &part(110.0, 200.0));
    write("p.wm.mgz", &part(10.0, 110.0));
    write("p.csf.mgz", &part(-90.0, 10.0));
    let end = |name: &str, n: [i32; 3], size: i32, axes: [&str; 3], centre: &str| {
        let [w, h, d] = n;
        let [x, y, z] = axes;
        format!(
            "valid = 1\nfilename = {name}\nvolume = {w} {h} {d}\nvoxelsize = {size} {size} {size}\nxras = {x}\nyras = {y}\nzras = {z}\ncras = {centre}\n"
        )
    };
    let own = end(
        "mov.mgh",
        [28, 16, 15],
        3,
        ["-1 0 0", "0 1 0", "0 0 1"],
        "2.5 -2 2",
    );
    let anatomy = end(
        "orig.mgh",
        [32; 3],
        2,
        ["-1 0 0", "0 0 -1", "0 1 0"],
        "1 -2 3",
    );
    let rows = "1 0 0 0.5\n0 1 0 -1\n0 0 1 0.25\n0 0 0 1\n";
    let text = format!(
        "type = 1\nnxforms = 1\nmean = 0 0 0\nsigma = 1\n1 4 4\n{rows}src volume info\n{own}dst volume info\n{anatomy}subject s\nfscale 0.1\n"
    );
    write("arr.lta", text.as_bytes());
}

/// A surface with its first coordinates less `by`.
fn moved(b: &[u8], by: f32) -> Vec<u8> {
    let mut b = b.to_vec();
    let at = b
        .windows(2)
        .position(|w| w == b"\n\n")
        .expect("the end of the title")
        + 2;
    let n = i32::from_be_bytes(*b[at..].first_chunk().expect("a count")) as usize;
    for v in 0..n {
        let x = b[at + 8 + 12 * v..]
            .first_chunk_mut::<4>()
            .expect("a number");
        *x = (f32::from_be_bytes(*x) - by).to_be_bytes();
    }
    b
}

/// A call in a folder of its own, `@` the folder.
fn call(words: &str, mode: UpstreamDefects, threads: usize) -> Run {
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir.path();
    more(at);
    std::fs::create_dir(at.join("o")).expect("a folder");
    let name = at.to_str().expect("a plain name").replace('\\', "/");
    let words: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.replace('@', &name).into_bytes())
        .collect();
    let env = Environment::from_pairs([
        ("OMP_NUM_THREADS", threads.to_string().as_str()),
        ("SUBJECTS_DIR", &name),
    ]);
    let (o, e) = (Stream::default(), Stream::default());
    let (out, err) = (Box::new(o.clone()), Box::new(e.clone()));
    let status = larmorx_fs_cortex::run("mri_vol2surf", &words, env, mode, out, err);
    let of = |s: &Stream| {
        let b = s.0.lock().expect("the text");
        let text = String::from_utf8_lossy(&b).replace(&name, "@");
        let own = |l: &&str| !l.starts_with("larmorx: ");
        text.split_inclusive('\n').filter(own).collect::<String>()
    };
    let files = std::fs::read_dir(at.join("o"))
        .expect("the folder")
        .map(|f| {
            let f = f.expect("a file");
            let name = f.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(f.path()).expect("read"))
        });
    Run {
        status: status.expect("the program"),
        out: of(&o),
        err: of(&e),
        files: files.collect(),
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

const REF: &str = "--ref orig.mgh --hemi lh";

/// The cases, `@` the folder: the options (after [`REF`]), the hash.
const GOLDEN: &[(&str, &str)] = &[
    (
        "--mov @/series.mgh --regheader s --interp trilinear --projfrac-avg 0 1 0.2 --trgsubject t --o @/o/a.mgh --srchits @/o/h",
        "070808151c9afe046e3519bda2763992462c6eeb2d45997e0e071f24edf824f0",
    ),
    (
        "--mov @/series.mgh --reg @/start.dat --projfrac-max 0 1 0.25 --o @/o/a.mgh --srchit @/o/h.mgh --nvox @/o/n --rot 1 2 -3 --trans 0.5 0 -1",
        "06db8f3f1994f09fcdb0103da5197832045aaf369edbaef3bf19e2c9665538dc",
    ),
    (
        "--mov @/series.mgh --reg @/start.dat --surf-fwhm 6 --interp trilinear --projdist -0.5 --cortex --scale 0.7 --o @/o/a.mgh",
        "4d37b7807e1c5c53bd49e97c217dc168b50f48a65cee6aa63f59901c0cb38ea4",
    ),
    (
        "--mov @/series.mgh --regheader s --frame 17 --fwhm 5 --trgsubject far --mapmethod nnf --out_type w --o @/o/a",
        "22f7463c1464e51d2b6496eec3211ed9370b8900294a915a9288e31994ef002d",
    ),
    (
        "--mov @/mov.mgh --reg @/start.dat --vsm @/map.mgh -2 --interp trilinear --o @/o/a.mgh --reshape --rf 2",
        "c460152ac02e3014240903ff47efdc9e4c5cc730d3b5a2c5142dc7a023658e3a",
    ),
    (
        "--mov @/series.mgh --reg @/start.dat --interp cubic --use-new --projdist-avg -1 1 1 --o @/o/a.mgh",
        "3bdc4689ca6c382bd06eacc9b3aa2e0e98b205094f55e8cad39c2701c8f5deea",
    ),
    (
        "--mov @/series.mgh --reg @/start.dat --interp sinc --float2int floor --o @/o/a.mgh",
        "398f02bc882dcf4b80f0ceed8a4ac11a31867f860efa7dec8554f4acf2206b38",
    ),
    (
        "--mov @/mov.mgh --reg @/start.dat --projopt @/p --o @/o/a.mgh",
        "bac1d90df20e509b64ba8edad9290deee8951096367e8fb6607a1c7e57aab53a",
    ),
    (
        "--mov @/mov.mgh --regheader s --srcsynth 12 --float2int tkreg --fixtkreg --o @/o/a.mgh",
        "0baeffb44f97b93dc23d4897fff14bf994f5851233dde2ae937315d98c5a9269",
    ),
    (
        "--profile @/s/surf/lh.white @/mov.mgh 1.5 0.5 1 trilinear @/o/a.mgh",
        "3115b3f1cca9d4e9df6e28c1d3bd3253063702c8ed407c707a1e87b8150dfce8",
    ),
    (
        "--profile @/s/surf/lh.white @/mov.mgh 1 0.5 -1 cubic @/o/a.mgh",
        "e3636605500899465ee9b43c68f353a2ac126648566de7bd5b3f36c12534764c",
    ),
    (
        "--vol2surf @/series.mgh @/s/surf/lh.white 1 0.5 @/s/surf/lh.thickness @/arr.lta @/map.mgh 1 @/o/a.mgh",
        "d04831d7aebd67879cf7a67471bc84c07d0b74a8a5192283ad6228e6a527fecf",
    ),
    (
        "--v2slabel @/mov.mgh @/s/surf/lh.white 1 1.5 0.5 @/s/surf/lh.thickness @/o/a.mgh @/o/p.mgh",
        "5732a324225cd28b8fbb10022364ecee1e0a91dd43eb7d3a90d9d0d12e09c510",
    ),
    (
        "--norm-pointset @/s/surf/lh.white 77 1 0.25 @/o/a",
        "081ba884b0c934133853af04cde5dc7fba4d14ddd8166c1e517808e94f13ad9a",
    ),
    (
        "--closest-vertex -20 3.5 4 2 nofile @/s/surf/lh.white @/o/a",
        "d02c2f801a607a618db4a0bd65e5f0c897a1a9cbeb723bba17d294188809e31e",
    ),
    (
        "--mov @/odd.mgh --reg @/start.dat --interp trilinear --projfrac-avg 0 1 0.2 --surf-fwhm 4 --trgsubject t --o @/o/a.mgh",
        "8f426302f4364546bfd65dc37c54651e9907fb17b794e8e29387501f7f2e1dff",
    ),
    (
        "--mov @/odd.mgh --reg @/start.dat --interp trilinear --projdist-max -1 1 1 --scale -2 --out_type w --o @/o/a",
        "239ca5d0402c1dbca6a04e37ee7026f3e6c766a4b901b2c04698c8956d1f020c",
    ),
    (
        "--mov @/odd.mgh --reg @/start.dat --projfrac-avg 0 1 0.5 --o @/o/a.mgh",
        "6cb7fd354e642c74fdfad0021cc8727c6fbb0240956c82bd625c6b6c0639aa65",
    ),
    (
        "--mov @/odd.mgh --reg @/start.dat --interp sinc --projfrac-avg 0 1 0.5 --o @/o/a.mgh",
        "384c027b9c3abbcb28a0df6303e593098cd6548e184ffee132a6115c8bca248c",
    ),
    (
        "--mov @/odd.mgh --reg @/start.dat --interp cubic --use-new --o @/o/a.mgh",
        "47e03d123ac4e8eb47dac9a6d49481eba0106b0abd1bd3d3ce1108f930df8d75",
    ),
    (
        "--mov @/odd.mgh --reg @/start.dat --trgsubject t --o @/o/a.mgh",
        "095a61592198e12582ed2686ce3db59beda5994ab599ad15b3090d0fa8fcb55a",
    ),
];

/// A case's whole line.
fn line(words: &str) -> String {
    if words.starts_with("--mov") {
        format!("{REF} {words}")
    } else {
        words.to_owned()
    }
}

#[test]
fn golden() {
    let record = std::env::var_os("FS_CORTEX_GOLDEN_RECORD").is_some();
    let mut wrong = Vec::new();
    for (k, (words, expected)) in GOLDEN.iter().enumerate() {
        let words = line(words);
        let r = call(&words, Reproduce, 2);
        let h = hash(&r);
        if let Some(dump) = std::env::var_os("FS_CORTEX_GOLDEN_DUMP") {
            let to = Path::new(&dump).join(format!("v{k:02}"));
            std::fs::create_dir_all(to.join("mine")).expect("a folder");
            more(&to);
            for (name, b) in &r.files {
                std::fs::write(to.join("mine").join(name), b).expect("written");
            }
            let said = format!(
                "{words}\n=====\n{}\n=====\n{}\n=====\n{}",
                r.status, r.out, r.err
            );
            std::fs::write(to.join("said"), said).expect("written");
            std::fs::write(to.join("program"), "mri_vol2surf").expect("written");
        }
        if record {
            println!("GOLDEN {h}");
        } else if h != *expected {
            wrong.push(format!("{k}: {h}\n{}{}", r.out, r.err));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One answer for every number of threads and every vector width.
#[test]
fn one_answer() {
    for (words, _) in &GOLDEN[..8] {
        let words = line(words);
        let one = call(&words, Fix, 1);
        assert_eq!(one.status, 0, "{}{}", one.out, one.err);
        for threads in [3, 8] {
            let r = call(&words, Fix, threads);
            assert!(
                r.out == one.out && r.files == one.files,
                "{words}: {threads} threads"
            );
        }
        for width in [Width::Ordinary, Width::Avx2] {
            wide::limit(width);
            let r = call(&words, Fix, 1);
            wide::limit(Width::Avx512);
            assert!(
                r.out == one.out && r.files == one.files,
                "{words}: {width:?}"
            );
        }
    }
}

/// A series as a GIFTI file holds the numbers of its MGH file, by both compressors.
#[test]
fn a_series_as_gifti() {
    let words = |o: &str| {
        line(&format!(
            "--mov @/series.mgh --regheader s --interp trilinear --o @/o/a.{o}"
        ))
    };
    let volume = call(&words("mgh"), Fix, 2)
        .files
        .remove("a.mgh")
        .expect("a volume");
    let n = i32::from_be_bytes(*volume[4..].first_chunk().expect("a count")) as usize;
    let numbers: Vec<f32> = volume[284..284 + 4 * n * FRAMES as usize]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&b| f32::from_be_bytes(b))
        .collect();
    for (mode, threads) in [(Fix, 1), (Fix, 3), (Reproduce, 3)] {
        let r = call(&words("gii"), mode, threads);
        let text = String::from_utf8(r.files["a.gii"].clone()).expect("text");
        let frames: Vec<&str> = text.split("<Data>").skip(1).collect();
        assert_eq!(frames.len(), FRAMES as usize);
        for (f, frame) in frames.iter().zip(numbers.chunks(n)) {
            let letters = f.split("</Data>").next().expect("the numbers");
            let held = inflated(&unlettered(letters.as_bytes()), 4 * n);
            let same = held.as_chunks::<4>().0.iter().zip(frame);
            assert!(
                same.clone().count() == n && { same }.all(|(b, v)| f32::from_le_bytes(*b) == *v)
            );
        }
        assert!(text.contains("<Name><![CDATA[TimeStep]]></Name>"));
    }
}

fn unlettered(b: &[u8]) -> Vec<u8> {
    let of = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let mut to = Vec::new();
    for four in b.chunks(4) {
        let given = four.iter().filter(|&&c| c != b'=').count();
        let v = four.iter().fold(0u32, |v, &c| {
            v << 6 | u32::from(if c == b'=' { 0 } else { of(c) })
        });
        to.extend_from_slice(&v.to_be_bytes()[1..given]);
    }
    to
}

fn inflated(b: &[u8], n: usize) -> Vec<u8> {
    let mut to = vec![0; n];
    let mut d = flate2::Decompress::new(true);
    d.decompress(b, &mut to, flate2::FlushDecompress::Finish)
        .expect("a zlib stream");
    assert_eq!(d.total_out(), n as u64);
    to
}

/// Each call's end by default beside FreeSurfer's.
#[test]
fn corrected() {
    let common = format!("{REF} --mov @/series.mgh --reg @/start.dat --o @/o/a.mgh");
    for (words, fix, reproduce) in [
        (format!("{common} --projfrac-avg 1 0 0.1"), 1, 139),
        (format!("{common} --projfrac-avg 0 1 0"), 1, 1),
        (format!("{common} --trgsubject t --trghits @/o/h"), 0, 139),
        (format!("{common} --reshape3d"), 1, 139),
        (format!("{common} --ref"), 255, 139),
        (format!("{common} --v"), 255, 139),
        (format!("{common} --nvox @/none/n"), 1, 0),
        (format!("{common} --srchit @/none/h.mgh"), 1, 0),
        (format!("{common} --projopt @/p --frame 3"), 0, 1),
        ("--v2slabel @/mov.mgh @/s/surf/lh.white 1".into(), 1, 139),
        (
            "--v2slabel @/mov.mgh @/s/surf/lh.white 1 -2 0.5 ignore @/o/a.mgh ignore".into(),
            1,
            0,
        ),
        (
            "--v2slabel @/mov.mgh @/s/surf/lh.white 1 2 0 ignore @/o/a.mgh ignore".into(),
            1,
            1,
        ),
        ("--norm-pointset @/s/surf/lh.white 5 1 0 @/o/a".into(), 1, 1),
        (
            "--norm-pointset @/s/surf/lh.white 99999 1 1 @/o/a".into(),
            1,
            1,
        ),
        (
            "--profile @/s/surf/lh.white @/mov.mgh x 1 1 nearest @/o/a.mgh".into(),
            1,
            1,
        ),
        (
            "--vol2surf @/mov.mgh @/s/surf/lh.white 3 1 x @/arr.lta novsm 0 @/o/a.mgh".into(),
            1,
            0,
        ),
        (
            "--closest-vertex 1 2 3 1 @/start.dat @/s/surf/lh.white nofile".into(),
            1,
            0,
        ),
        (
            "--closest-vertex 1 2 3 1 nofile @/s/surf/lh.white nofile".into(),
            1,
            252,
        ),
        (
            "--closest-vertex 1 2 3 2 nofile @/s/surf/lh.white @/o/a".into(),
            0,
            252,
        ),
    ] {
        let both = [Fix, Reproduce].map(|m| call(&words, m, 1).status);
        assert_eq!(both, [fix, reproduce], "{words}");
    }
    let files = |words: &str| {
        let words = format!("{common} {words}");
        [Fix, Reproduce].map(|m| call(&words, m, 1).files.remove("a.mgh").expect("a volume"))
    };
    let frames = |b: &[u8]| i32::from_be_bytes(*b[16..].first_chunk().expect("a count"));
    let [fix, reproduce] = files("--frame 0");
    assert_eq!([frames(&fix), frames(&reproduce)], [1, FRAMES]);
    let [fix, reproduce] = files("--projopt @/p");
    assert_eq!([frames(&fix), frames(&reproduce)], [FRAMES, 1]);
    // a point at the end of the range that the steps' rounding passes
    let [with, without] = files("--projdist-avg 0 1 0.1");
    let [even, same] = files("--projdist-avg 0 1 0.25");
    assert!(with != without && even == same);
    // the last kind of points asked for
    let [last, first] = files("--projdist 1 --projfrac 0.5");
    let [part, _] = files("--projfrac 0.5");
    let [distance, _] = files("--projdist 0.5");
    assert!(last == part && first == distance && part != distance);
    // cubic by the first sampler
    let [cubic, nothing] = files("--interp cubic");
    assert!(nothing[284..284 + 4000].iter().all(|&b| b == 0) && cubic != nothing);
}

/// `--v`: what is said of one vertex. FreeSurfer's lines are not asked for (its watched vertex prints the licence).
#[test]
fn a_vertex_told() {
    let words =
        line("--mov @/mov.mgh --regheader s --interp trilinear --projdist 1 --o @/o/a.mgh --v 77");
    let r = call(&words, Fix, 1);
    let told = r.out.lines().filter(|l| l.starts_with("vertex 77: "));
    assert_eq!((r.status, told.count()), (0, 1), "{}", r.out);
}

#[test]
fn messages() {
    for (words, status, said) in [
        ("", 1, "USAGE: mri_vol2surf \n"),
        ("--version", 0, "mri_vol2surf freesurfer 8.2.0\n"),
        ("--foo", 255, "ERROR: Option --foo unknown\n"),
        ("-mov x", 255, "       Did you really mean --mov ?\n"),
        ("--rot 1", 255, "ERROR: --rot flag needs 3 arguments\n"),
        ("--hemi lh", 1, "A source volume path must be supplied\n"),
        (
            "--mov a.mgh",
            1,
            "ERROR: must specify a source registration file or --regheader\n",
        ),
        (
            "--mov a.mgh --regheader s",
            1,
            "ERROR: no output file specified\n",
        ),
        (
            "--mov a.mgh --regheader s --o b.mgh",
            1,
            "ERROR: no hemifield specified\n",
        ),
        (
            "--surf inflated",
            1,
            "ERROR: you have chosen the inflated surface.\n",
        ),
        (
            "--closest-vertex 1",
            1,
            "ERROR: --closest-vertex requires  7 args (1)\n",
        ),
    ] {
        let r = call(words, Fix, 1);
        assert_eq!(r.status, status, "{words}");
        assert!(
            r.out.contains(said) || r.err.contains(said),
            "{words}: {}{}",
            r.out,
            r.err
        );
    }
}
