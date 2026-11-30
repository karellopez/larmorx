// SPDX-License-Identifier: Apache-2.0
//! Golden cases of fs.io's clean room, part 1 (`specs/freesurfer-io.md` §9.5, CLAUDE.md rule 10):
//! the open probe's commands (`tests/io_cmd/`, the comparison's candidate commands) on seeded
//! arguments, in both defect modes, one SHA-256 per group over every result line (the printed
//! values, both streams and the notices), recorded on Linux x86-64 and checked on every platform.
//! The commands read and write their files in a temporary folder of their own, which holds the
//! file `f` and the folder `d` (no file modes, no links: those cases are the probe comparison's,
//! on Linux); the arguments come from a seeded generator and plain arithmetic (special values
//! written as their bits); every case is small.
//!
//! Record: `FS_CORE_GOLDEN_RECORD=1 cargo test -p larmorx-fs-core --test golden_io --
//! --nocapture` prints `GOLDEN <case> <sha256>` for each case instead of checking it
//! (`FS_CORE_GOLDEN_DUMP=<dir>` also writes each case's lines). One test: the commands use the
//! working folder, which this test binary alone changes.

mod io_cmd;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

const GOLDEN: &[(&str, &str)] = &[
    (
        "cread.fix",
        "ceac16170840baf96371fa3a2f92c5e026472e1d89019bded53676e7f6278a31",
    ),
    (
        "cread.reproduce",
        "26ab3a3009188be22421ad15bb3b4a841e7bfeeaf610a316dbdf9ffe7b6fef76",
    ),
    (
        "zread.fix",
        "22d91bff8a32e2895f18153255a4908e6fcccdafb4b2be2575f5e69da4ebb91f",
    ),
    (
        "zread.reproduce",
        "4d1e73cfccd4e3ef66a50deb04dadfd54cc608fc73ab03711ebb51b4e9521c8b",
    ),
    (
        "write.fix",
        "c0be59000348f4fd07cf66c6696f2439e0d2e088794510124938dc92403dea33",
    ),
    (
        "write.reproduce",
        "87f14adb5d3a6eb2a392a4f7cfd2bc28739de812c295588cf2886ec0bedc0721",
    ),
    (
        "names.fix",
        "f53ba58942329750e013cf901ca49c18e7fba9fb8c312b8939f9216e759ee92f",
    ),
    (
        "names.reproduce",
        "c4ead50e8422508013d7cff960c8ba07f01e8fc3c2dcafd935c11f3fbd75dbaa",
    ),
    (
        "files.fix",
        "792957f65c19e899004ad715fa7b6e4401098988a8cdde6c3b2b744d6b34e87f",
    ),
    (
        "files.reproduce",
        "8306193bdbff2d9dba031a3c3324ef98627ad98608029e697b37f0f17729ac6b",
    ),
    (
        "tsv.fix",
        "075ffa9c5e1b917a161104be8bb89e83d5759fd8f1d7d0c3e2de33b1e179ca51",
    ),
    (
        "tsv.reproduce",
        "986d4f36a35c36a08f7f43ccf4ea9eb8b4f39c16cb87831ebb320f9b20f9a319",
    ),
    (
        "swap.fix",
        "cb77c2b0e247f614a6b7c9e2edb8ed149fb1c8a3e40ae98c4e55c09b2d5d14f9",
    ),
    (
        "swap.reproduce",
        "a31f1fd084c98e6cddffedffb0e1b701763737a84f06f44c0953fcd901719f34",
    ),
];

/// The case's hash checked (or recorded); a mismatch's name.
fn check(name: &str, bytes: &[u8]) -> Option<String> {
    if let Some(dir) = std::env::var_os("FS_CORE_GOLDEN_DUMP") {
        let _ = std::fs::write(
            std::path::Path::new(&dir).join(format!("{name}.txt")),
            bytes,
        );
    }
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if std::env::var_os("FS_CORE_GOLDEN_RECORD").is_some() {
        println!("GOLDEN {name} {hex}");
        return None;
    }
    let want = GOLDEN.iter().find(|(n, _)| *n == name).map(|(_, h)| *h);
    if want == Some(hex.as_str()) {
        None
    } else {
        Some(format!("{name}: {hex}"))
    }
}

/// A group's lines from the generator.
type Make = fn(&mut G) -> Vec<String>;

/// splitmix64: the cases' seeded arguments.
struct G(u64);

impl G {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// An integer in [lo, hi].
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next().is_multiple_of(n)
    }
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[self.int(0, v.len() as i64 - 1) as usize]
    }
    /// `n` bytes as `x<hex>`: small numbers, special bytes or any.
    fn data(&mut self, n: usize) -> String {
        let k = self.next() % 3;
        let b: Vec<u8> = (0..n)
            .map(|_| match k {
                0 => (self.next() % 10) as u8,
                1 => [0u8, 0xff, 0x7f, 0x80, 1][(self.next() % 5) as usize],
                _ => self.next() as u8,
            })
            .collect();
        io_cmd::hexbytes(&b)
    }
}

const FBITS: [u32; 8] = [
    0,
    0x8000_0000,
    1,
    0x7f80_0000,
    0x7fc0_0000,
    0xffc0_0000,
    0x7fc1_2345,
    0x3f80_0000,
];
const DBITS: [u64; 8] = [
    0,
    0x8000_0000_0000_0000,
    1,
    0x7ff0_0000_0000_0000,
    0x7ff8_0000_0000_0000,
    0xfff8_0000_0000_0000,
    0x7ff0_0000_0000_0001,
    0x3ff0_0000_0000_0000,
];
const LONGS: [i64; 10] = [
    0,
    -1,
    255,
    1 << 53,
    (1 << 53) + 1,
    (1 << 53) + 3,
    -(1 << 53) - 1,
    i64::MAX,
    i64::MIN,
    0x0102_0304_0506_0708,
];

/// A reader's operation (an `Ex` one with its variable's starting bits).
fn read_op(g: &mut G, ops: &[&str]) -> String {
    let op = g.pick(ops);
    let width = match op {
        "xi" | "xf" | "zxi" | "zxf" => 8,
        "xd" | "zxd" => 16,
        "xs" | "zxs" => 4,
        _ => return op.to_owned(),
    };
    let bits = g.next()
        & if width == 16 {
            u64::MAX
        } else {
            (1u64 << (4 * width)) - 1
        };
    format!("{op}:{bits:0width$x}")
}

fn write_op(g: &mut G, ops: &[&str]) -> String {
    let op = g.pick(ops);
    match op {
        "wf" | "pf" | "zwf" => format!("{op}:{:08x}", FBITS[g.int(0, 7) as usize]),
        "wd" | "zwd" => format!("{op}:{:016x}", DBITS[g.int(0, 7) as usize]),
        "wl" | "zwl" => format!("{op}:{}", LONGS[g.int(0, 9) as usize]),
        _ => {
            let v = [
                0,
                1,
                -1,
                127,
                128,
                255,
                256,
                32767,
                32768,
                -32768,
                -32769,
                0x7fffff,
                0x1000000,
                i32::MAX as i64,
                i32::MIN as i64,
            ][g.int(0, 14) as usize];
            let v = match op {
                "ws" | "zws" => ((v + 32768).rem_euclid(65536)) - 32768,
                "zwu" => v.rem_euclid(65536),
                _ => v,
            };
            format!("{op}:{v}")
        }
    }
}

const C_READS: [&str; 14] = [
    "r1", "r2", "r3", "r4", "ri", "rl", "rd", "rf", "rs", "gf", "xi", "xf", "xd", "xs",
];
const Z_READS: [&str; 13] = [
    "z1", "z2", "z3", "z4", "zs", "zi", "zl", "zd", "zf", "zxi", "zxf", "zxd", "zxs",
];

fn cread(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for i in 0..40 {
        let src = match i % 10 {
            0 => "@f".to_owned(),
            1 => "@d".to_owned(),
            2 => "@missing".to_owned(),
            _ => {
                let n = g.int(0, 20) as usize;
                g.data(n)
            }
        };
        let ops: Vec<String> = (0..g.int(1, 6)).map(|_| read_op(g, &C_READS)).collect();
        let pre = if g.one_in(4) { "+gdiagno=0 " } else { "" };
        v.push(format!("{pre}cread {src} {}", ops.join(" ")));
    }
    v
}

fn zread(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for i in 0..48 {
        let mode = match i % 6 {
            0 => "0".to_owned(),
            1 => "1".to_owned(),
            2 => format!("1c{}", g.int(1, 12)),
            3 => format!("1x{}", g.int(1, 30)),
            4 => "2".to_owned(),
            _ => g.pick(&["0", "1"]).to_owned(),
        };
        let src = if i % 12 == 11 {
            "@d".to_owned()
        } else {
            let n = g.int(0, 20) as usize;
            g.data(n)
        };
        let ops: Vec<String> = (0..g.int(1, 6)).map(|_| read_op(g, &Z_READS)).collect();
        let pre = if g.one_in(2) { "+gdiagno=0 " } else { "" };
        v.push(format!("{pre}zread {mode} {src} {}", ops.join(" ")));
    }
    v
}

fn write(g: &mut G) -> Vec<String> {
    let c = ["w1", "w2", "w3", "w4", "wi", "wl", "ws", "wf", "pf", "wd"];
    let z = [
        "zw1", "zw2", "zw3", "zw4", "zwi", "zwl", "zws", "zwu", "zwf", "zwd",
    ];
    let mut v = Vec::new();
    for i in 0..30 {
        let n = g.int(1, 8);
        if i % 2 == 0 {
            let ops: Vec<String> = (0..n).map(|_| write_op(g, &c)).collect();
            v.push(format!(
                "cwrite {} {}",
                i64::from(i % 10 == 4),
                ops.join(" ")
            ));
        } else {
            let ops: Vec<String> = (0..n).map(|_| write_op(g, &z)).collect();
            v.push(format!("zwrite {} {}", g.int(0, 1), ops.join(" ")));
        }
    }
    v
}

fn names(g: &mut G) -> Vec<String> {
    let pieces = [
        "a", "b", "/", "/", ".", "x", "\u{e9}", "mgz", ".mgz", "..", "//",
    ];
    let name = |g: &mut G| -> String {
        let s: String = (0..g.int(0, 6)).map(|_| g.pick(&pieces)).collect();
        io_cmd::hexbytes(s.as_bytes())
    };
    let mut v = Vec::new();
    for _ in 0..40 {
        let s = if g.one_in(20) {
            "null".to_owned()
        } else {
            name(g)
        };
        match g.int(0, 2) {
            0 => v.push(format!("dirname {s}")),
            1 => {
                let e = match g.int(0, 3) {
                    0 => "null".to_owned(),
                    1 => io_cmd::hexbytes(b".mgz"),
                    2 => io_cmd::hexbytes(b""),
                    _ => name(g),
                };
                v.push(format!("basename {s} {e}"));
            }
            _ => v.push(format!("extension {s}")),
        }
    }
    v
}

fn files(_g: &mut G) -> Vec<String> {
    // names whose results are the same on every platform (a file used as a folder, file modes,
    // links and long names are the probe comparison's, on Linux)
    let mut v = Vec::new();
    for s in ["f", "d", "d/i", "missing", "", "d/", "./f", "d/../f"] {
        let x = io_cmd::hexbytes(s.as_bytes());
        v.push(format!("exists {x}"));
        v.push(format!("isdir {x}"));
        if !s.is_empty() && s != "missing" {
            v.push(format!("dirwritable {x} 1"));
        }
    }
    for s in ["d", "d/", "missing"] {
        v.push(format!("dirwritable {} 0", io_cmd::hexbytes(s.as_bytes())));
    }
    v.push("lcalloc 4 4".to_owned());
    v.push("lcalloc 0 5".to_owned());
    v.push(format!("lcalloc {} 2", 1u64 << 63));
    v.push(format!("lcalloc {} 1", u64::MAX));
    v
}

fn number(g: &mut G) -> String {
    match g.int(0, 3) {
        0 => g.int(-1000, 1000).to_string(),
        1 => format!("{}.{}", g.int(-999, 999), g.int(0, 99999)),
        2 => format!("{}e{}", g.int(1, 9), g.int(-30, 30)),
        _ => g
            .pick(&[
                "0x1p3", "inf", "-INF", "nan", "NaN(1)", "1e999", "1e-400", "4.9e-324", "-0", "+5",
                ".5", "5.", "1e", "0x.8", "00012", "x", "-",
            ])
            .to_owned(),
    }
}

fn tsv(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..30 {
        let nc = g.int(1, 3);
        let mut text = String::new();
        for c in 0..nc {
            text.push_str(g.pick(&["a", "bc", "", "x y", "c\r"]));
            text.push_str(if c + 1 < nc {
                g.pick(&["\t", "\t\t", " \t"])
            } else {
                g.pick(&["\n", "\r\n", "\t\n"])
            });
        }
        for _ in 0..g.int(0, 3) {
            let row: Vec<String> = (0..nc).map(|_| number(g)).collect();
            text.push_str(&row.join(g.pick(&["\t", " ", "\n"])));
            text.push_str(g.pick(&["\n", "\r\n", ""]));
        }
        v.push(format!(
            "tsvread {} {} {}",
            io_cmd::hexbytes(b"t.tsv"),
            io_cmd::hexbytes(text.as_bytes()),
            g.int(0, 1)
        ));
    }
    v.push(format!("tsvread {} null 0", io_cmd::hexbytes(b"d")));
    v.push(format!(
        "tsvread {} null 0",
        io_cmd::hexbytes(b"missing.tsv")
    ));
    for i in 0..20 {
        let nc = g.int(0, 3);
        let nr = g.int(0, 2);
        let names: Vec<String> = (0..nc)
            .map(|_| io_cmd::hexbytes(g.pick(&["a", "b c", "", "x\ty"]).as_bytes()))
            .collect();
        let rows: Vec<String> = (0..nc * nr)
            .map(|_| format!("{:016x}", DBITS[g.int(0, 7) as usize] ^ (g.next() & 0xffff)))
            .collect();
        let fmt = g.pick(&[
            "%g", "%#0.1G", "%-12.4e", "%+f", "% .3lF", "[%g]", "%g%%", "%d", "%g %g", "x",
        ]);
        let t = format!("{nc} {} {nr} {}", names.join(" "), rows.join(" "));
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        let f = io_cmd::hexbytes(fmt.as_bytes());
        if i % 3 == 2 {
            v.push(format!("tsvwrite {} {t} {f}", io_cmd::hexbytes(b"o.tsv")));
        } else {
            v.push(format!("tsvprint {t} {f}"));
        }
    }
    v
}

fn swap(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..30 {
        let k = g.pick(&["2", "4", "8"]);
        let n = g.int(0, 17);
        let c = if g.one_in(3) {
            g.int(-2, n + 9)
        } else {
            g.int(0, n)
        };
        v.push(format!("bswap {k} {c} {}", g.data(n as usize)));
    }
    v
}

#[test]
fn io_part1() {
    let base = std::env::temp_dir().join(format!("larmorx-golden-io-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("d")).expect("the test's folder");
    std::fs::write(base.join("f"), b"0123456789abcdef").expect("the test's file");
    std::fs::write(base.join("d").join("i"), b"i").expect("the test's file");
    let back = std::env::current_dir().expect("the working folder");
    std::env::set_current_dir(&base).expect("into the test's folder");
    let env = Environment::new();
    let groups: [(&str, Make); 7] = [
        ("cread", cread),
        ("zread", zread),
        ("write", write),
        ("names", names),
        ("files", files),
        ("tsv", tsv),
        ("swap", swap),
    ];
    let mut failed = Vec::new();
    for (name, make) in groups {
        let seed = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        });
        let lines = make(&mut G(seed));
        for (mode, tag) in [
            (UpstreamDefects::Fix, "fix"),
            (UpstreamDefects::Reproduce, "reproduce"),
        ] {
            let mut all = Vec::new();
            for line in &lines {
                let toks: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
                let res = io_cmd::run_line(&toks, mode, &env);
                all.extend_from_slice(line.as_bytes());
                all.push(b'\n');
                all.extend_from_slice(res.as_bytes());
                all.push(b'\n');
            }
            if let Some(f) = check(&format!("{name}.{tag}"), &all) {
                failed.push(f);
            }
        }
    }
    std::env::set_current_dir(back).expect("back to the working folder");
    let _ = std::fs::remove_dir_all(&base);
    assert!(failed.is_empty(), "golden cases that differ: {failed:?}");
}
