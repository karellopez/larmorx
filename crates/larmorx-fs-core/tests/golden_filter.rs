// SPDX-License-Identifier: Apache-2.0
//! Golden cases of fs.filter's clean room (`specs/freesurfer-filter.md` §41 to §44, CLAUDE.md rule 10): the commands of
//! the open probe (`tests/volume_cmd/filter.rs`) on seeded volumes, in both defect modes, one SHA-256 per group over every
//! result line (the values, both streams, the notices; NaN bits included), recorded on Linux x86-64 and
//! checked on every platform. The volumes come from a seeded generator and plain arithmetic; at most 22 voxels a side.
//!
//! The same lines run on 1 and on 3 threads and in every vector width of the machine: the answers must be the same.
//!
//! Record: `FS_CORE_GOLDEN_RECORD=1 cargo test -p larmorx-fs-core --test golden_filter -- --nocapture` prints `GOLDEN
//! <case> <sha256>` for each case instead of checking it (`FS_CORE_GOLDEN_DUMP=<dir>` also writes each group's lines).

mod volume_cmd;

use std::fmt::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::wide;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

const GOLDEN: &[(&str, &str)] = &[
    (
        "convolve.fix",
        "e1c943c376d4b50d2c20540f10b64e76b112a5cbf341fbf14b5d041e6957634f",
    ),
    (
        "convolve.reproduce",
        "740258615735a354e278d3937d8312bf9bad7aae443da903f4e752a2538cf6d2",
    ),
    (
        "classes.fix",
        "40d95b4105dd9627cc6e3be2c2c7ef43413e5f6227b0b0c49d7bc26d1848c581",
    ),
    (
        "classes.reproduce",
        "e165cfdfe79b9391ac6ee0be0e4d0bfcc64a5f99a681f96dfb4d8f8d9281d146",
    ),
    (
        "regions.fix",
        "0c23bec902ea015c33d3fc6ae79f3d0f2e8e8671ef1b443fe269d19f1b95d219",
    ),
    (
        "regions.reproduce",
        "5fe7faa2d8d910ecd5c7a648863bac0002cfb87034e13dfb44a6d62fd4175842",
    ),
    (
        "strands.fix",
        "44824e22cebed631dbef7bf22d0762146c0bd8b71ad2f5ee2159132578b7c9df",
    ),
    (
        "strands.reproduce",
        "44824e22cebed631dbef7bf22d0762146c0bd8b71ad2f5ee2159132578b7c9df",
    ),
    (
        "smooth.fix",
        "cfeca1ff9ee8ea7dc4c7efa16c9b00504ca0a509277dd3f422f58a208f28e96c",
    ),
    (
        "smooth.reproduce",
        "d1077f06da4311db67db760edb424ec62cdd04d4f39aa5bd796da14a9733d6a7",
    ),
    (
        "diagram.fix",
        "e0ea68bb327d670022033bbafb38c19a339375f1540f9fe22ebdceed3f47c297",
    ),
    (
        "diagram.reproduce",
        "8fc3b55059da958431378790bc9d10e2436d0fc0e0a4d9653bc664ab6157b79f",
    ),
    (
        "normalize.fix",
        "0941936bfe65633b859d88a60830be85321c80df9b5cbf33f8558beafc63e15d",
    ),
    (
        "normalize.reproduce",
        "520f1d2259304150466087c892d29e73cc0e8f8ae2c85525e0128b072c6a1400",
    ),
];

/// A linear congruential generator (Knuth's MMIX constants).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn of<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.below(v.len() as u64) as usize]
    }

    /// A number in `lo..hi`, a multiple of 1/1024 of the range.
    fn real(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (self.below(1024) as f32 / 1024.0)
    }
}

const UCHAR: i32 = 0;
const INT: i32 = 1;
const FLOAT: i32 = 3;
const SHORT: i32 = 4;

fn f(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn d(v: f64) -> String {
    format!("{:016x}", v.to_bits())
}

/// B: a volume of 1 mm voxels with these values.
fn vol(e: [usize; 3], v: &[f32], kind: i32) -> String {
    let mut s = String::from("b x");
    for &v in v {
        let b: Vec<u8> = match kind {
            UCHAR => vec![v as u8],
            SHORT => (v as i16).to_le_bytes().to_vec(),
            INT => (v as i32).to_le_bytes().to_vec(),
            _ => v.to_le_bytes().to_vec(),
        };
        for b in b {
            let _ = write!(s, "{b:02x}");
        }
    }
    let (one, zero) = ("3f800000", "00000000");
    let _ = write!(
        s,
        " {} {} {} {kind} 1 0 0 {one} {one} {one} 1 {one} {zero} {zero} {zero} {one} {zero} {zero} {zero} {one}",
        e[0], e[1], e[2]
    );
    let _ = write!(s, "{}", format!(" {zero}").repeat(6));
    let _ = write!(
        s,
        " 1 {}{} {one}{} 0000000000000000 0 {zero} {zero} 0 1 null null",
        e[2],
        format!(" {zero}").repeat(6),
        format!(" {zero}").repeat(4)
    );
    s
}

/// A folded ball: how far each voxel lies inside it (above 0 inside), with a bump from its place.
fn ball(r: &mut Rng, e: [usize; 3]) -> Vec<f32> {
    let bump = r.real(0.0, 0.3);
    let mut v = Vec::new();
    for z in 0..e[2] {
        for y in 0..e[1] {
            for x in 0..e[0] {
                let c = |k: usize, n: usize| (2 * k + 1) as f32 / n as f32 - 1.0;
                let (a, b, g) = (c(x, e[0]), c(y, e[1]), c(z, e[2]));
                let fold = ((x * 5 + y * 3 + z * 7) % 11) as f32 / 11.0 - 0.5;
                v.push(0.9 - (a * a + b * b + g * g) + bump * fold);
            }
        }
    }
    v
}

/// Intensities of a ball: white inside, gray around it, dark outside, noise.
fn head(r: &mut Rng, s: &[f32]) -> Vec<f32> {
    s.iter()
        .map(|&s| {
            let base = if s > 0.45 {
                110.0
            } else if s > 0.2 {
                75.0
            } else {
                12.0
            };
            (base + r.real(-6.0, 6.0)).floor().max(0.0)
        })
        .collect()
}

fn side(r: &mut Rng, lo: u64, hi: u64) -> [usize; 3] {
    std::array::from_fn(|_| (lo + r.below(hi - lo + 1)) as usize)
}

fn random(r: &mut Rng, e: [usize; 3], values: &[f32]) -> Vec<f32> {
    (0..e[0] * e[1] * e[2]).map(|_| r.of(values)).collect()
}

const ODD: [f32; 10] = [
    0.0,
    1.5,
    -2.25,
    100.0,
    254.6,
    300.0,
    f32::NAN,
    f32::INFINITY,
    -0.0,
    3e9,
];

fn lines() -> Vec<(&'static str, Vec<String>)> {
    let mut r = Rng(20_261_223);
    let mut out = Vec::new();
    // §9
    let mut l = vec![
        format!("g1d {} -1", f(0.0)),
        format!("g1d {} 11", f(3.0)),
        format!("g1d {} -1", f(1.27)),
        format!("g1d {} 6", f(2.0)),
    ];
    for _ in 0..24 {
        let e = side(&mut r, 1, 7);
        let t = r.of(&[UCHAR, FLOAT, SHORT, INT]);
        let v = random(&mut r, e, &ODD);
        let k: Vec<String> = (0..r.of(&[1, 3, 4, 5, 7]))
            .map(|_| f(r.real(-0.2, 0.6)))
            .collect();
        let to = r.of(&["new", "new", ""]);
        let to = if to.is_empty() {
            vol(e, &vec![0.0; v.len()], r.of(&[UCHAR, FLOAT, SHORT, INT]))
        } else {
            to.to_owned()
        };
        l.push(format!(
            "{} {} {to} {} {} {} 0 0",
            r.of(&["cv1", "cv1", "cvb", "cvs"]),
            vol(e, &v, t),
            k.len(),
            k.join(" "),
            r.below(3)
        ));
        l.push(format!(
            "cvg {} {} g {} -1",
            vol(e, &v, t),
            r.of(&["new", "self"]),
            f(r.of(&[0.5, 1.0, 2.0]))
        ));
    }
    out.push(("convolve", l));
    // §14, §20
    let mut l = Vec::new();
    for _ in 0..8 {
        let e = side(&mut r, 7, 11);
        let s = ball(&mut r, e);
        let v = head(&mut r, &s);
        let q: Vec<f32> = s
            .iter()
            .map(|&s| {
                if r.below(4) == 0 {
                    128.0
                } else if s > 0.4 {
                    255.0
                } else {
                    1.0
                }
            })
            .collect();
        let t = r.of(&[UCHAR, UCHAR, FLOAT]);
        l.push(format!("+gdiag=40 mbv {} new", vol(e, &q, t)));
        l.push(format!(
            "bcv {} {} {} {} {} {}",
            vol(e, &v, t),
            vol(e, &q, UCHAR),
            r.of(&[3, 5, 13]),
            r.below(7),
            r.below(7),
            r.below(7)
        ));
        l.push(format!(
            "rcl {} {} {} {} {} 5",
            vol(e, &v, t),
            vol(e, &q, UCHAR),
            r.of(&["other", "new"]),
            f(79.0),
            f(125.0)
        ));
        l.push(format!(
            "ccs {} {} {} {}",
            vol(e, &v, t),
            vol(e, &q, UCHAR),
            f(30.0),
            f(96.0)
        ));
        let seg: Vec<f32> = s
            .iter()
            .map(|&s| {
                if s > 0.45 {
                    2.0
                } else if s > 0.2 {
                    3.0
                } else {
                    0.0
                }
            })
            .collect();
        l.push(format!("rwc {} {} 6 new", vol(e, &v, t), vol(e, &seg, INT)));
        l.push(format!(
            "amb {} {} same {} {} 1 2",
            vol(e, &v, UCHAR),
            vol(e, &seg, INT),
            d(3.0),
            d(3.0)
        ));
        l.push(format!("css {} {}", vol(e, &v, t), vol(e, &seg, UCHAR)));
    }
    out.push(("classes", l));
    // §15, §19, §22
    let mut l = Vec::new();
    for _ in 0..14 {
        let e = side(&mut r, 1, 9);
        let v = random(&mut r, e, &[0.0, 0.0, 0.0, 1.0, 5.0, 200.0, 255.0]);
        let t = r.of(&[UCHAR, FLOAT, INT]);
        let a = vol(e, &v, t);
        l.push(format!("{} {a}", r.of(&["rmh", "lc6", "l18"])));
        l.push(format!(
            "sgm {a} {} {} dil self put rms 2 img 0 new ers self 3 max mxn",
            f(1.0),
            f(255.0)
        ));
        l.push(format!(
            "sgm {a} {} {} dth self self 1 100 ign 0 max clr fil 0 new {} cmp",
            f(5.0),
            f(200.0),
            f(7.0)
        ));
        let signed: Vec<f32> = v
            .iter()
            .map(|&v| if r.below(3) == 0 { -v } else { v })
            .collect();
        l.push(format!(
            "clu {} null 0 {} {} {} {} {} null psz {} {} vol self 0 0",
            vol(e, &signed, FLOAT),
            f(1.0),
            f(r.of(&[-1.0, 100.0])),
            r.of(&[-1, 0, 1]),
            f(r.of(&[0.0, 3.0])),
            r.below(2),
            f(1.0),
            f(2.0)
        ));
        l.push(format!("isl {a} {} {} new", d(0.5), 1 + r.below(3)));
        l.push(format!("hol {a} {} 1 {} new", d(0.5), d(9.0)));
    }
    l.push(format!(
        "cvr {} {} 0 {} {} {} {}",
        f(1.0),
        f(4.0),
        f(-2.0),
        f(4.0),
        f(4.5),
        f(f32::NAN)
    ));
    out.push(("regions", l));
    // §39
    let mut l = Vec::new();
    for _ in 0..6 {
        let e = side(&mut r, 9, 13);
        let s = ball(&mut r, e);
        let v = head(&mut r, &s);
        let q: Vec<f32> = v
            .iter()
            .map(|&v| {
                if v < 80.0 {
                    1.0
                } else if v < 108.0 {
                    128.0
                } else {
                    255.0
                }
            })
            .collect();
        let (a, b) = (vol(e, &v, UCHAR), vol(e, &q, UCHAR));
        l.push(format!(
            "pcs {a} {b} {} {} {} {}",
            r.of(&[5, 3]),
            f(3.0),
            f(98.0),
            f(79.0)
        ));
        l.push(format!("plv {a} 5 3 1 2 3 4 4 4 8 8 0"));
        l.push(format!(
            "pmd {a} 5 2 7 {} {} {} 21 {} {} {}",
            f(4.25),
            f(4.0),
            f(5.5),
            f(0.5),
            f(8.0),
            f(3.0)
        ));
        l.push(format!(
            "pcv {a} {b} 7 {} {} {} 2 4 4 4 3 5 2",
            f(1.0),
            f(98.0),
            f(79.0)
        ));
        l.push(format!(
            "isg {} null {} {} {}",
            vol(e, &v, r.of(&[UCHAR, FLOAT])),
            f(90.0),
            f(125.0),
            f(100.0)
        ));
        l.push(format!("msk {a} {b} {}", r.of(&["new", "self"])));
        l.push(format!(
            "ris {} {} {}",
            vol(
                e,
                &q.iter()
                    .map(|q| if *q > 1.0 { *q } else { 0.0 })
                    .collect::<Vec<_>>(),
                r.of(&[UCHAR, INT])
            ),
            r.of(&[3, 5]),
            r.of(&[14, 24])
        ));
        // a sheet one or two voxels thick, with holes, and a stalk
        let y0 = e[1] / 2;
        let thick = 1 + r.below(2) as usize;
        let mut sheet = Vec::new();
        for i in 0..v.len() {
            let (x, y, z) = (i % e[0], i / e[0] % e[1], i / e[0] / e[1]);
            let on = (y0..y0 + thick).contains(&y)
                && (2..e[0] - 2).contains(&x)
                && (2..e[2] - 2).contains(&z)
                && r.below(12) > 0;
            let stalk = y > y0 && x == e[0] / 2 && z == e[2] / 2 && y + 2 < e[1];
            sheet.push(if on || stalk { 110.0 } else { 0.0 });
        }
        let t1: Vec<f32> = sheet
            .iter()
            .map(|&s| {
                if s > 0.0 {
                    110.0
                } else {
                    r.of(&[85.0, 95.0, 130.0])
                }
            })
            .collect();
        l.push(format!(
            "pmw {} 5 2 4 {y0} 4 5 {} 5",
            vol(e, &sheet, UCHAR),
            y0 + 1
        ));
        l.push(format!(
            "paq {} 5 2 4 {y0} 4 17 5 {y0} 5 3",
            vol(e, &sheet, UCHAR)
        ));
        l.push(format!(
            "thk {} {} 4 {} {}",
            vol(e, &t1, UCHAR),
            vol(e, &sheet, UCHAR),
            r.of(&[20, 2]),
            f(125.0)
        ));
    }
    out.push(("strands", l));
    // §2 to §6, §10, §11, §13
    let mut l = Vec::new();
    for _ in 0..14 {
        let e = side(&mut r, 1, 9);
        let v = random(&mut r, e, &[0.0, 0.0, 1.0, 2.0]);
        let c = r.of(&["dtr", "edm"]);
        let m = if r.below(3) == 0 {
            vol(e, &random(&mut r, e, &[0.0, 1.0, 1.0]), UCHAR)
        } else {
            "null".to_owned()
        };
        l.push(format!(
            "{c} {} new 1 {} {} {m}",
            vol(e, &v, r.of(&[UCHAR, FLOAT])),
            f(r.of(&[0.0, 2.5, 20.0])),
            1 + r.below(4)
        ));
        let v = random(&mut r, e, &ODD);
        let t = r.of(&[UCHAR, FLOAT, FLOAT, SHORT]);
        let a = vol(e, &v, t);
        l.push(format!("gsm {a} new {} 1", d(r.of(&[0.3, 1.0, 5.0]))));
        l.push(format!("gsn {a} new {} {} {}", d(1.27), d(0.0), d(2.0)));
        l.push(format!("mea {a} new {}", r.of(&[1, 3, 5])));
        l.push(format!(
            "std {a} new {} {}",
            vol(e, &random(&mut r, e, &[0.0, 5.0, 90.5]), FLOAT),
            r.of(&[3, 5])
        ));
        l.push(format!(
            "sob {a} null {}",
            vol(e, &vec![0.0; v.len()], FLOAT)
        ));
    }
    out.push(("smooth", l));
    // §24
    let mut l = Vec::new();
    for _ in 0..16 {
        let e = side(&mut r, 1, 11);
        let v = random(&mut r, e, &[0.0, 10.25, 99.0, 150.5, 200.0]);
        let mut k = random(&mut r, e, &[0.0; 30]);
        for _ in 0..1 + r.below(4) {
            let i = r.below(k.len() as u64) as usize;
            k[i] = r.of(&[1.0, 1.0, 1.0, 2.0, 3.0]);
        }
        let t = r.of(&[FLOAT, FLOAT, UCHAR, SHORT]);
        l.push(format!(
            "vor {} {} {}",
            vol(e, &v, t),
            vol(e, &k, r.of(&[UCHAR, INT])),
            vol(e, &vec![5.0; v.len()], t)
        ));
        l.push(format!(
            "+gdiag=10000040 sbb {} {} self {} {}",
            vol(e, &v, t),
            vol(e, &k, UCHAR),
            1 + r.below(6),
            f(r.of(&[-1.0, 0.5, 5.0]))
        ));
    }
    out.push(("diagram", l));
    // §26, §28, §30
    let mut l = Vec::new();
    for k in 0..3 {
        let e = side(&mut r, 20, 22);
        let s = ball(&mut r, e);
        let v = head(&mut r, &s);
        let a = vol(e, &v, r.of(&[UCHAR, FLOAT]));
        let points = format!(
            "l 2 {} {} {} {} {} {}",
            f(10.0),
            f(11.0),
            f(9.5),
            f(4.0),
            f(30.0),
            f(2.0)
        );
        let cp = r.of(&["none", ""]);
        let cp = if cp.is_empty() { points.as_str() } else { cp };
        let (hi, lo) = (f(r.of(&[25.0, 10.0])), f(r.of(&[10.0, 5.0])));
        l.push(format!("nin {a} 0 0 {} 0 {}", r.of(&[0, 7]), f(0.0)));
        l.push(format!("gcp {a} {cp} {} {hi} {lo} null null", f(110.0)));
        l.push(format!(
            "fcp {a} {cp} {} {hi} {lo} null {} 0 null",
            f(110.0),
            k % 3
        ));
        l.push(format!(
            "n3d {a} orig {cp} {} self {hi} {lo} 0 {} {} 0 null",
            f(110.0),
            k % 2,
            f(8.0)
        ));
        l.push(format!(
            "n3g {a} null {cp} {} new {hi} {lo} 0 {} null",
            f(110.0),
            f(2.0)
        ));
        l.push(format!(
            "afc {} null {points} 255 1",
            vol(e, &vec![0.0; v.len()], UCHAR)
        ));
        l.push(format!("hsc {a} null"));
    }
    out.push(("normalize", l));
    out
}

fn run(lines: &[String], mode: UpstreamDefects) -> Vec<u8> {
    let env = Environment::new();
    let mut all = Vec::new();
    for line in lines {
        let toks: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        all.extend_from_slice(volume_cmd::run_line(&toks, mode, &env).as_bytes());
        all.push(b'\n');
    }
    all
}

/// (One test: some commands write into the working folder, which the program moves to a folder of its own.)
#[test]
fn the_filters() {
    let folder = std::env::temp_dir().join(format!("larmorx-golden-filter-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a temporary folder");
    std::env::set_current_dir(&folder).expect("a working folder");
    let record = std::env::var_os("FS_CORE_GOLDEN_RECORD").is_some();
    let dump = std::env::var_os("FS_CORE_GOLDEN_DUMP").map(std::path::PathBuf::from);
    let mut wrong = Vec::new();
    for (name, lines) in lines() {
        if let Some(d) = &dump {
            std::fs::write(d.join(format!("{name}.lines")), lines.join("\n"))
                .expect("the lines written");
        }
        for (mode, tag) in [
            (UpstreamDefects::Fix, "fix"),
            (UpstreamDefects::Reproduce, "reproduce"),
        ] {
            volume_cmd::filter::set_threads(1);
            let one = run(&lines, mode);
            volume_cmd::filter::set_threads(3);
            for width in wide::widths() {
                // (every width in one mode is enough: the arithmetic is the same)
                if mode == UpstreamDefects::Fix || width == wide::Width::Avx512 {
                    wide::limit(width);
                    assert!(
                        run(&lines, mode) == one,
                        "{name}.{tag}: another answer on 3 threads with {width:?} vectors"
                    );
                }
            }
            wide::limit(wide::Width::Avx512);
            let hash = Sha256::digest(&one).iter().fold(String::new(), |mut s, b| {
                let _ = write!(s, "{b:02x}");
                s
            });
            let case = format!("{name}.{tag}");
            if record {
                println!("GOLDEN {case} {hash}");
            } else if GOLDEN.iter().find(|g| g.0 == case).map(|g| g.1) != Some(hash.as_str()) {
                wrong.push(format!("{case} {hash}"));
            }
        }
    }
    let _ = std::env::set_current_dir(std::env::temp_dir());
    let _ = std::fs::remove_dir_all(&folder);
    assert!(wrong.is_empty(), "other hashes: {wrong:#?}");
}
