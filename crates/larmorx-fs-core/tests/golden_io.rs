// SPDX-License-Identifier: Apache-2.0
//! Golden cases of fs.io's clean room, parts 1 to 3 (`specs/freesurfer-io.md` §9.5, §18.5 and
//! §24.5, CLAUDE.md rule 10): the open probe's commands (`tests/io_cmd/`, the comparison's
//! candidate commands) on seeded arguments, in both defect modes, one SHA-256 per group over every
//! result line (the printed values, both streams and the notices), recorded on Linux x86-64 and
//! checked on every platform. Part 2's groups write tags, tables and geometries and read them back
//! from the file just written (`@o.bin`), and read streams cut at their numbers (§17.1). Part 3's
//! groups read `.npy` files (NumPy's form, changed), use the two GIFTI helpers and write, parse and
//! move diffusion gradients (NaN and infinite floats given as their bits).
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
    (
        "tags.fix",
        "dbc25d31f7a1b189d23628e72a89dd41649a57079d5906ae488667023a728604",
    ),
    (
        "tags.reproduce",
        "684c57b1b93e86252a6fffc255f27a21a03da63d0e850b9e43df672182ec7330",
    ),
    (
        "ctab.fix",
        "7492c894dcf868a4e573709f5f52e3facd4e63d61d248fb90ecce8b1dfa6d4e6",
    ),
    (
        "ctab.reproduce",
        "72b780073cf2a65154c2b789d328a393004893c73ea233760ba5e6854771d41b",
    ),
    (
        "vgs.fix",
        "6da5ffc0de8ec8a99647d289c2a50109b0fd1ad2a4c53a6af75dab6f2ffc0d40",
    ),
    (
        "vgs.reproduce",
        "b078a129dea62bc14f61aa39aebe5e63b8b8caa87addfe8830a444f0a96a69ca",
    ),
    (
        "fst.fix",
        "fdd2a6678230b3c690325518d40a3ec65c5a3d3ce38b5ed539993343cab15bc7",
    ),
    (
        "fst.reproduce",
        "0052da330009b590c40ef161f50c659ab26e82ae89946ee21139b60e9784c0e5",
    ),
    (
        "npy.fix",
        "3276d12df05b0761d415ba615f61a0e0f5b5d83a786d4847cbc7885ee7abaebb",
    ),
    (
        "npy.reproduce",
        "b59d7890d85bf14d3bf836c0a926b0a726eefb69b6cb286754932da413f30a74",
    ),
    (
        "gii.fix",
        "421def88b9eda9a184cdcccdb998696e0370dfc39262fbec6c25820533b05800",
    ),
    (
        "gii.reproduce",
        "5eee51dc027c5a797745c65ab4fad0c7bde9bdc604d564e52ecf1b4f1ff6662a",
    ),
    (
        "dti.fix",
        "84314c04296fe7a6032fbd588b9d50052a712ecee301ea09bf233c15571c59d2",
    ),
    (
        "dti.reproduce",
        "337b5d937e36d74ee24308f5df5d02ab26b9bd01d9bfb2752e609e384021e9bb",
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

// ---- part 2 (§10 to §18) -----------------------------------------------------------------------

fn be32(v: i32) -> String {
    format!("{:08x}", v as u32)
}

fn be64(v: i64) -> String {
    format!("{:016x}", v as u64)
}

/// A float's bits from the special ones or a small number.
fn fbit(g: &mut G) -> u32 {
    if g.one_in(4) {
        FBITS[g.int(0, 7) as usize]
    } else {
        (g.int(-300, 300) as f32 * 0.25).to_bits()
    }
}

/// A matrix token: 4 x 4 mostly, rarely another size (FS-181).
fn mtok(g: &mut G) -> String {
    let (r, c) = if g.one_in(8) {
        [(3, 4), (4, 3), (2, 2), (5, 5)][g.int(0, 3) as usize]
    } else {
        (4, 4)
    };
    let bits: Vec<String> = (0..r * c).map(|_| format!("{:08x}", fbit(g))).collect();
    format!("m{r}/{c}/{}", bits.join("/"))
}

/// A name field token: a name, sometimes over an earlier, longer one.
fn field(g: &mut G) -> String {
    let names: [&[u8]; 4] = [b"", b"orig.mgz", b"/a/b/T1.mgz", b"a b"];
    let mut f = vec![0u8; 0];
    if g.one_in(3) {
        f = vec![b'q'; [100usize, 511, 512, 600][g.int(0, 3) as usize]];
        f.push(0);
    }
    let n = names[g.int(0, 3) as usize];
    if f.len() < n.len() + 1 {
        f.resize(n.len() + 1, 0);
    }
    f[..n.len()].copy_from_slice(n);
    f[n.len()] = 0;
    while f.last() == Some(&0) {
        f.pop();
    }
    io_cmd::hexbytes(&f)
}

/// A geometry token.
fn gtok(g: &mut G) -> String {
    let ints = [
        [1, 1, 0, -1][g.int(0, 3) as usize],
        [256, 1, 32, 0][g.int(0, 3) as usize],
        [256, 2, 17][g.int(0, 2) as usize],
        [256, 3, 1][g.int(0, 2) as usize],
    ];
    let mut fl: Vec<u32> = (0..15).map(|_| fbit(g)).collect();
    if g.one_in(2) {
        let unit = [
            1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0,
        ];
        for (k, v) in unit.iter().enumerate() {
            fl[k] = v.to_bits();
        }
    }
    let sh: Vec<u32> = match g.int(0, 2) {
        0 => vec![0; 3],
        1 => vec![0.3f32.to_bits(), 0, 0],
        _ => (0..3).map(|_| fbit(g)).collect(),
    };
    let f: Vec<String> = fl.iter().chain(&sh).map(|b| format!("{b:08x}")).collect();
    format!(
        "g{},{},{},{},{},{}",
        ints[0],
        ints[1],
        ints[2],
        ints[3],
        f.join(","),
        field(g)
    )
}

/// A colour table token of `version` (1, 2 or another), with `n` places.
fn ctok(g: &mut G, version: i32, n: i64) -> String {
    let fname = ["lut.txt", "", "FreeSurferColorLUT.txt"][g.int(0, 2) as usize];
    let mut t = format!("c{version},{n},{}", io_cmd::hexbytes(fname.as_bytes()));
    for i in 0..n {
        if version != 1 && g.one_in(3) {
            continue;
        }
        let nm = ["", "Left-Cerebral-White-Matter", "x", "\u{e9}"][g.int(0, 3) as usize];
        t.push_str(&format!(
            ",{i}/{}/{}/{}/{}/{}",
            io_cmd::hexbytes(nm.as_bytes()),
            g.int(0, 255),
            g.int(0, 255),
            g.int(0, 255),
            [0, 255, 1][g.int(0, 2) as usize]
        ));
    }
    t
}

/// A frame token (44 fields): its type 0 or 1.
fn frtok(g: &mut G) -> String {
    let mut v = vec![g.int(0, 1).to_string()];
    for _ in 0..5 {
        v.push(format!("{:08x}", fbit(g)));
    }
    v.push(format!("{:016x}", (g.int(-50, 50) as f64 * 0.5).to_bits()));
    v.push(g.int(0, 3).to_string());
    for _ in 0..11 {
        v.push(format!("{:08x}", fbit(g)));
    }
    v.push(["0", "5", "-1"][g.int(0, 2) as usize].to_owned());
    v.push(field(g));
    v.push(g.int(0, 7).to_string());
    v.push(match g.int(0, 4) {
        0 => "null".to_owned(),
        1 => "m0/4".to_owned(),
        _ => mtok(g),
    });
    v.push(format!("{:08x}", fbit(g)));
    v.push(g.int(0, 3).to_string());
    for _ in 0..7 {
        v.push(format!("{:016x}", DBITS[g.int(0, 7) as usize]));
    }
    for _ in 0..4 {
        v.push(LONGS[g.int(0, 9) as usize].to_string());
        v.push(g.int(-7, 5).to_string());
        v.push(format!("{:016x}", (g.int(-8, 8) as f64 * 0.125).to_bits()));
    }
    format!("f{}", v.join(","))
}

/// The text of a matrix tag: `Matrix` and numbers in plain spellings, sometimes fewer or odd.
fn mtext(g: &mut G) -> String {
    let nums: Vec<&str> = (0..g.int(10, 17))
        .map(|_| {
            g.pick(&[
                "1", "-0", "1e3", "0x1p2", "inf", "nan", "1e40", ".5", "x", "1,5",
            ])
        })
        .collect();
    let word = g.pick(&["Matrix", "AutoAlign", "", "M"]);
    let sep = g.pick(&[" ", "\n", "\t"]);
    format!("{word} {}", nums.join(sep))
}

fn cut(g: &mut G, hex: String) -> String {
    // `x` and two digits per byte: cut at a byte
    let n = (hex.len() - 1) / 2;
    if n > 0 && g.one_in(3) {
        let k = g.int(0, n as i64 - 1) as usize;
        hex[..1 + 2 * k].to_owned()
    } else {
        hex
    }
}

fn tags(g: &mut G) -> Vec<String> {
    let tagn = [1, 2, 3, 7, 10, 12, 20, 30, 31, 42, 45, -1, 0, 99];
    let mut v = Vec::new();
    for i in 0..36 {
        match i % 6 {
            0 => {
                let mut ops = Vec::new();
                for _ in 0..g.int(1, 4) {
                    match g.int(0, 3) {
                        0 => ops.push(format!(
                            "s {} {}",
                            tagn[g.int(0, 13) as usize],
                            [0i64, 5, -1, 1 << 31, (1 << 53) + 1][g.int(0, 4) as usize]
                        )),
                        1 => ops.push("e 0".to_owned()),
                        2 => {
                            let n = g.int(0, 8);
                            let k = g.int(0, n) as usize;
                            ops.push(format!(
                                "w {} {n} {}",
                                tagn[g.int(0, 13) as usize],
                                g.data(k)
                            ));
                        }
                        _ => ops.push(format!("m {} {}", tagn[g.int(0, 13) as usize], mtok(g))),
                    }
                }
                v.push(format!("tagwc {}", ops.join(" ")));
            }
            1 => v.push(format!(
                "tagwz {} m 31 {} s 7 3 m 0 {}",
                g.int(0, 1),
                mtok(g),
                mtok(g)
            )),
            2 => {
                // the last file read back on a znz file (as written: plain or compressed)
                let gz = v.last().is_some_and(|l: &String| l.starts_with("tagwz 1"));
                v.push(format!(
                    "tagrz {} @o.bin t 0 m t 0 k 7 3 t 0 m t 0",
                    i64::from(gz)
                ));
            }
            3 => {
                // a stream of tags read on a C stream: starts, skips, data, matrix texts
                let mut b = String::from("x");
                let mut ops = Vec::new();
                for _ in 0..g.int(1, 3) {
                    let t = tagn[g.int(0, 13) as usize];
                    b.push_str(&be32(t));
                    if t == 30 {
                        b.push_str(&be32(3));
                        b.push_str(&g.data(2)[1..]);
                        ops.push("t".to_owned());
                        ops.push("k 30 2".to_owned());
                    } else if matches!(t, 1 | 2 | 20) {
                        ops.push("t".to_owned());
                    } else if g.one_in(3) {
                        let text = mtext(g);
                        b.push_str(&be64(text.len() as i64));
                        b.push_str(&io_cmd::hexbytes(text.as_bytes())[1..]);
                        ops.push("t".to_owned());
                        ops.push("m".to_owned());
                    } else {
                        let n = g.int(0, 6);
                        b.push_str(&be64(n));
                        b.push_str(&g.data(n as usize)[1..]);
                        ops.push("t".to_owned());
                        ops.push(format!("{} {n}", g.pick(&["k 40", "d"])));
                    }
                }
                ops.push("t".to_owned());
                let pre = if g.one_in(3) { "+gdiagno=0 " } else { "" };
                v.push(format!("{pre}tagrc {} {}", cut(g, b), ops.join(" ")));
            }
            4 => {
                // a stream on a znz file: length-less tags, tag 30, tagwithzerolen, cut
                let mut b = String::from("x");
                let mut ops = Vec::new();
                for _ in 0..g.int(1, 3) {
                    let t = tagn[g.int(0, 13) as usize];
                    b.push_str(&be32(t));
                    if t == 30 {
                        b.push_str(&be32(1));
                    } else if !matches!(t, 1 | 2 | 10 | 12 | 20) {
                        b.push_str(&be64(2));
                        b.push_str("abcd");
                    }
                    ops.push(format!("t {}", g.pick(&["0", "0", "31"])));
                }
                ops.push("t 0".to_owned());
                let mode = g.pick(&["0", "1", "1c3", "2"]);
                let pre = if g.one_in(2) { "+gdiagno=0 " } else { "" };
                v.push(format!("{pre}tagrz {mode} {} {}", cut(g, b), ops.join(" ")));
            }
            _ => {
                let args: Vec<String> = (0..g.int(0, 4))
                    .map(|_| io_cmd::hexbytes(g.pick(&["mri_segment", "-a", "", "x y"]).as_bytes()))
                    .collect();
                v.push(format!("cmdl {}", args.join(" ")));
            }
        }
    }
    // FS-177: a skip of a negative length ends the program
    v.push(format!("tagrc x{}{}61 t k 40 -1", be32(40), be64(-1)));
    v
}

fn ctab(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for i in 0..30 {
        let version = [1, 2, 2, 0][g.int(0, 3) as usize];
        let n = g.int(1, 5);
        let s = ["0", "1", "2", "0n", "1n"][g.int(0, 4) as usize];
        let diag = ["", "+gdiag=40 ", "+gdiag=10000 "][g.int(0, 2) as usize];
        v.push(format!("{diag}ctw {s} {}", ctok(g, version, n)));
        if i % 2 == 0 {
            // the table written read back on the stream it was written to
            v.push(match s {
                "0" => format!("{diag}ctr 0 @o.bin"),
                "1" => format!("{diag}ctr 1 0 @o.bin"),
                "2" => format!("{diag}ctr 1 1 @o.bin"),
                _ => "ctr 0n".to_owned(),
            });
        }
    }
    // tables cut at their numbers (FS-192) and with odd counts and lengths (FS-187 to FS-191)
    let v2 = format!(
        "x{}{}{}6c757400{}{}{}6100{}{}{}{}",
        be32(-2),
        be32(3),
        be32(4),
        be32(1),
        be32(2),
        be32(2),
        be32(10),
        be32(20),
        be32(30),
        be32(0)
    );
    for k in [0usize, 5, 12, 20, 29, 37, 45, 50] {
        let c = &v2[..(1 + 2 * k).min(v2.len())];
        v.push(format!("ctr 0 {c}"));
        v.push(format!("ctr 1 0 {c}"));
    }
    for (n, nl) in [(1, 0), (1, 1100), ((1 << 20) + 1, 2), (2, -1)] {
        let b = format!(
            "x{}{}6c757400{}{}",
            be32(n),
            be32(4),
            be32(nl),
            "6e".repeat(nl.clamp(0, 1100) as usize)
        );
        v.push(format!("ctr 0 {b}"));
        v.push(format!("ctr 1 0 {b}"));
    }
    v.push(format!(
        "ctr 1 0 x{}{}{}6c757400{}{}{}",
        be32(-2),
        be32(3),
        be32(4),
        be32(1),
        be32(3),
        be32(2)
    ));
    v.push("ctr 0n".to_owned());
    v.push("ctw 1 null".to_owned());
    v
}

fn vgs(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..24 {
        let gz = g.int(0, 1);
        let nifti = g.int(0, 1);
        let sl = g.int(0, 1);
        v.push(format!("vgw {gz} {nifti} {sl} {}", gtok(g)));
        v.push(format!("vgr {gz} @o.bin {nifti} {sl} {}", gtok(g)));
    }
    // extension names of odd lengths over a longer name (FS-185, FS-186)
    let base = format!(
        "x{}{}{}{}{}",
        be32(1),
        be32(3),
        be32(4),
        be32(5),
        "00".repeat(60)
    );
    let over = format!(
        "g0,7,7,7,{},x{}",
        vec!["40800000"; 18].join(","),
        "71".repeat(900)
    );
    for (ln, tail) in [
        (0, String::new()),
        (3, "616263".to_owned()),
        (600, "6e".repeat(600)),
        (9_000_000, "6162".to_owned()),
    ] {
        v.push(format!("vgr 0 {base}{}{tail} 1 1 {over}", be32(ln)));
    }
    v
}

/// One FStagsIO writer and the reader operations that take back what it wrote (`nifti`: the
/// extension's form).
fn fst_pair(g: &mut G, nifti: bool) -> (String, String) {
    match g.int(0, 11) {
        0 => {
            let n = g.int(0, 6);
            let k = g.int(0, n) as usize;
            let t = [3, 31, 40][g.int(0, 2) as usize];
            (format!("tag {t} {n} {}", g.data(k)), format!("t 0 d {n}"))
        }
        1 => (format!("mat 31 {}", mtok(g)), "t 0 m".to_owned()),
        2 => {
            let vv = [1, 2][g.int(0, 1) as usize];
            let n = g.int(1, 3);
            (format!("ctab {}", ctok(g, vv, n)), "t 0 c".to_owned())
        }
        3 => {
            let n = g.int(1, 2);
            let frames: Vec<String> = (0..n).map(|_| frtok(g)).collect();
            let len = if nifti { 1032 * n } else { 12_880 * n };
            (
                format!("frames {n} {}", frames.join(" ")),
                format!("t 0 f {n} {len}"),
            )
        }
        4 => {
            let sl = g.int(0, 1);
            (
                format!("geom {sl} {} {}", gtok(g), gtok(g)),
                format!("t 0 g {sl} {} {}", gtok(g), gtok(g)),
            )
        }
        5 => (
            format!(
                "meta {} {} {:016x}",
                g.int(0, 1),
                g.int(1, 2),
                DBITS[g.int(0, 7) as usize]
            ),
            "t 0 e".to_owned(),
        ),
        6 => {
            let (x, y, z) = (g.int(1, 2), g.int(1, 2), g.int(1, 3));
            let l: Vec<String> = (0..x * y * z).map(|_| g.int(-1, 41).to_string()).collect();
            (
                format!("labels {x} {y} {z} {}", l.join(" ")),
                format!("t 0 l {x} {y} {z}"),
            )
        }
        7 => (format!("dof {}", g.int(-1, 9)), "t 0 o".to_owned()),
        8 => {
            let pe = g.pick(&["null", "x524f57", "x"]);
            let dlen = match pe {
                "null" => 27,
                "x" => 21,
                _ => 24,
            };
            (
                format!(
                    "scan {:08x} {:08x} {:016x} {:08x} {pe}",
                    fbit(g),
                    fbit(g),
                    DBITS[g.int(0, 7) as usize],
                    fbit(g)
                ),
                format!("t 0 s {dlen}"),
            )
        }
        9 => (format!("ras {}", gtok(g)), format!("t 0 r {}", gtok(g))),
        10 => (format!("rasx {}", gtok(g)), format!("t 0 x {}", gtok(g))),
        _ => ("end".to_owned(), "t 0 d 1".to_owned()),
    }
}

fn fst(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for i in 0..30 {
        let gz = g.int(0, 1);
        let nifti = g.int(0, 1);
        let pairs: Vec<(String, String)> =
            (0..g.int(1, 3)).map(|_| fst_pair(g, nifti == 1)).collect();
        let diag = ["", "+gdiag=10000 ", "+gdiag=40 "][g.int(0, 2) as usize];
        let ws: Vec<&str> = pairs.iter().map(|p| p.0.as_str()).collect();
        let rs: Vec<&str> = pairs.iter().map(|p| p.1.as_str()).collect();
        v.push(format!("{diag}fsw {gz} {nifti} {}", ws.join(" ")));
        v.push(format!(
            "{diag}fsr {gz} @o.bin {nifti} {} t 0",
            rs.join(" ")
        ));
        if i % 3 == 0 {
            v.push(format!(
                "fsl tag {} {} {nifti} {}",
                [1, 10, 12, 3][g.int(0, 3) as usize],
                g.int(0, 9),
                g.int(0, 1)
            ));
            v.push(format!("fsl frames {} {nifti} 1", g.int(0, 3)));
            v.push(format!(
                "fsl geom x61 x{} {nifti} 1 {}",
                "71".repeat(g.int(0, 600) as usize),
                g.int(0, 1)
            ));
            v.push(format!("fsl labels 1024 1024 512 4 {nifti} 1"));
            v.push(format!("fsl scan {} 1", g.pick(&["null", "x524f57"])));
            v.push(format!("fsl ctab {} {nifti} 1", ctok(g, 2, 3)));
        }
    }
    // §17.1: tags cut at their numbers (the shared bytes and the double bytes)
    let scan = format!(
        "{}{}{}{}524f5700",
        be32(0x4020_0000),
        be32(0x4100_0000),
        be64(0x3fd0_0000_0000_0000),
        be32(0x4040_0000)
    );
    for (t, body, op) in [
        (
            13,
            format!("{}{}{}", be32(1), be32(2), be32(0x3f00_0000)),
            "e",
        ),
        (
            12,
            format!("{}{}{}{}", be32(1), be32(-1), be32(41), be32(7)),
            "l 1 2 2",
        ),
        (45, scan, "s 24"),
        (7, be32(77), "o"),
    ] {
        let n = body.len() / 2;
        for k in (0..=n).step_by(3) {
            for nifti in [0, 1] {
                let head = if nifti == 0 && t == 12 {
                    be32(t)
                } else {
                    format!("{}{}", be32(t), be64(n as i64))
                };
                v.push(format!("fsr 0 x{head}{} {nifti} t 0 {op}", &body[..2 * k]));
            }
        }
    }
    v.push(format!(
        "fsr 1 x{}{}616263 0 t 0 k 40 -3",
        be32(40),
        be64(-3)
    ));
    v
}

// ---- part 3 (§19 to §24) -----------------------------------------------------------------------

/// The type strings of `.npy` files: every one read, in both byte orders, and others.
const NPY_DESCR: [(&str, usize); 16] = [
    ("<f4", 4),
    (">f4", 4),
    ("|u1", 1),
    ("<i2", 2),
    (">i2", 2),
    ("<i4", 4),
    ("<i8", 8),
    (">i8", 8),
    ("<u2", 2),
    ("|u2", 2),
    ("=f4", 4),
    ("<f8", 8),
    ("|b1", 1),
    ("<c8", 8),
    ("<f", 4),
    ("<i4294967300", 4),
];

/// A `.npy` file as NumPy writes it (its dictionary, padding, a newline, the data), sometimes
/// changed: other versions and alignments, a key missing or repeated, an odd order value, a
/// shape of NumPy's one-dimensional form or with extents of 1, the file cut or longer.
fn npy_file(g: &mut G) -> String {
    let ndim = g.int(0, 5) as usize;
    let mut shape: Vec<i64> = (0..ndim)
        .map(|_| if g.one_in(5) { 1 } else { g.int(1, 3) })
        .collect();
    if g.one_in(12) && !shape.is_empty() {
        let i = g.int(0, shape.len() as i64 - 1) as usize;
        shape[i] = 0;
    }
    let (descr, size) = NPY_DESCR[g.int(0, NPY_DESCR.len() as i64 - 1) as usize];
    let fo = if g.one_in(10) {
        g.pick(&["0", "Tru", "False "])
    } else if g.one_in(3) {
        "True"
    } else {
        "False"
    };
    let parts: Vec<String> = shape.iter().map(|v| v.to_string()).collect();
    let shape_text = match parts.len() {
        0 => "()".to_owned(),
        1 => format!("({},)", parts[0]),
        _ => format!("({})", parts.join(", ")),
    };
    let mut items = vec![
        format!("'descr': '{descr}'"),
        format!("'fortran_order': {fo}"),
        format!("'shape': {shape_text}"),
    ];
    match g.int(0, 9) {
        0 => {
            let i = g.int(0, 2) as usize;
            items.remove(i);
        }
        1 => items.swap(0, 2),
        2 => items.insert(1, "'foo': 7".to_owned()),
        _ => {}
    }
    let dict = format!("{{{}, }}", items.join(", "));
    let (major, minor) = match g.int(0, 19) {
        0 => (3u8, 0u8),
        1 => (3, 1),
        2 => (4, 0),
        3 | 4 => (2, 0),
        _ => (1, 0),
    };
    let lb = if major == 1 { 2 } else { 4 };
    let align = [64usize, 64, 16, 1, 7][g.int(0, 4) as usize];
    let mut body = dict.into_bytes();
    let base = 6 + 2 + lb + body.len() + 1;
    body.extend(std::iter::repeat_n(b' ', (align - base % align) % align));
    body.push(b'\n');
    let mut f = b"\x93NUMPY".to_vec();
    f.extend_from_slice(&[major, minor]);
    f.extend_from_slice(&(body.len() as u64).to_le_bytes()[..lb]);
    f.extend_from_slice(&body);
    let n: i64 = shape.iter().product();
    let data = g.data(n.max(0) as usize * size);
    f.extend_from_slice(&io_cmd::unhex(&data[1..]));
    match g.int(0, 9) {
        0 => {
            let k = g.int(0, f.len() as i64) as usize;
            f.truncate(k);
        }
        1 => {
            let k = g.int(1, 9) as usize;
            f.truncate(f.len().saturating_sub(k));
        }
        2 => f.extend_from_slice(&[0xab; 5]),
        _ => {}
    }
    io_cmd::hexbytes(&f)
}

fn npy(g: &mut G) -> Vec<String> {
    let mut v: Vec<String> = ["@missing", "@d", "@f"]
        .iter()
        .map(|n| format!("npy {n} 1"))
        .collect();
    for _ in 0..60 {
        let verbose = i32::from(g.one_in(4));
        v.push(format!("npy {} {verbose}", npy_file(g)));
    }
    v
}

fn gii(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..12 {
        v.push(format!(
            "gda {} {} {}",
            g.int(0, 7),
            i32::from(!g.one_in(6)),
            g.int(1, 3)
        ));
    }
    const TYPES: [(i64, usize); 14] = [
        (2, 1),
        (4, 2),
        (8, 4),
        (16, 4),
        (64, 8),
        (256, 1),
        (512, 2),
        (768, 4),
        (32, 8),
        (128, 3),
        (1024, 8),
        (0, 4),
        (7, 4),
        (-1, 4),
    ];
    for _ in 0..80 {
        let a = if g.one_in(15) {
            0
        } else if g.one_in(12) {
            1
        } else {
            2
        };
        let ord = [1, 1, 1, 1, 2, 2, 2, 2, 0, 3][g.int(0, 9) as usize];
        let ndim = [1, 1, 1, 2, 2, 2, 2, 2, 0, 3][g.int(0, 9) as usize];
        let (d0, d1) = if g.one_in(8) {
            (g.int(0, 4), g.int(0, 4))
        } else {
            (g.int(1, 4), g.int(1, 4))
        };
        let (t, size) = if g.one_in(3) {
            TYPES[g.int(0, TYPES.len() as i64 - 1) as usize]
        } else {
            TYPES[g.int(0, 7) as usize]
        };
        let row = if g.one_in(6) {
            g.int(-1, d0)
        } else {
            g.int(0, (d0 - 1).max(0))
        };
        let col = match (ndim, g.one_in(6)) {
            (2, false) => g.int(0, (d1 - 1).max(0)),
            (_, false) => 0,
            (_, true) => g.int(-1, d1),
        };
        let n = d0 as usize * if ndim == 2 { d1 as usize } else { 1 } * size;
        let data = if g.one_in(3) {
            // floats and doubles of every class as their bits
            let b: Vec<u8> = (0..n.div_ceil(4))
                .flat_map(|_| fbit(g).to_le_bytes())
                .take(n)
                .collect();
            io_cmd::hexbytes(&b)
        } else {
            g.data(n)
        };
        v.push(format!(
            "gdv {a} {ord} {ndim} {d0} {d1} {t} {row} {col} {data}"
        ));
    }
    v
}

/// A part-3 matrix token (`null` or rows by columns of float bits, columns 0 allowed).
fn mtok3(g: &mut G, rows: i64, cols: i64) -> String {
    if rows < 0 {
        return "null".to_owned();
    }
    let bits: Vec<String> = (0..rows * cols)
        .map(|_| format!("{:08x}", fbit(g)))
        .collect();
    let mut s = format!("m{rows}/{cols}");
    for b in bits {
        s.push('/');
        s.push_str(&b);
    }
    s
}

fn dti(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..30 {
        let w = g.pick(&["v", "g"]);
        let rows = if g.one_in(12) { -1 } else { g.int(0, 3) };
        let cols = g.int(0, 4);
        let name = g.pick(&["o.txt", "o.txt", "o.txt", "d", "nowhere/x"]);
        v.push(format!(
            "bvw {w} {} {}",
            mtok3(g, rows, cols),
            io_cmd::hexbytes(name.as_bytes())
        ));
    }
    for _ in 0..30 {
        let head = g.pick(&["ep_b", "ep_b", "xx_y", "ep_", ""]);
        let b = g.pick(&["1000", "5.5", "", "x", "1e400", "-nan", "0x1p3", " 7"]);
        let hash = if g.one_in(8) { "" } else { "#" };
        let n = g.pick(&["3", "-2", "99999999999", "", "12abc", "+5"]);
        let mut s = format!("{head}{b}{hash}{n}");
        if g.one_in(10) {
            s.insert_str(s.len().min(4), &"5".repeat(g.int(98, 120) as usize));
        }
        v.push(format!("psn {}", io_cmd::hexbytes(s.as_bytes())));
    }
    for _ in 0..40 {
        let pre = g.pick(&["", "", "+gdiagno=1 "]);
        let cur = g.int(-1, 3);
        let des = g.int(-1, 3);
        let cos: Vec<String> = (0..9)
            .map(|_| {
                if g.one_in(10) {
                    format!("{:08x}", fbit(g))
                } else {
                    format!("{:08x}", (g.int(-8, 8) as f32 * 0.25).to_bits())
                }
            })
            .collect();
        let rows = if g.one_in(10) { -1 } else { g.int(0, 3) };
        let cols = [3, 3, 3, 1, 2, 4, 0][g.int(0, 6) as usize];
        v.push(format!(
            "{pre}bcs {cur} {des} {} {}",
            cos.join(" "),
            mtok3(g, rows, cols)
        ));
    }
    v
}

#[test]
fn io_cases() {
    let base = std::env::temp_dir().join(format!("larmorx-golden-io-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("d")).expect("the test's folder");
    std::fs::write(base.join("f"), b"0123456789abcdef").expect("the test's file");
    std::fs::write(base.join("d").join("i"), b"i").expect("the test's file");
    let back = std::env::current_dir().expect("the working folder");
    std::env::set_current_dir(&base).expect("into the test's folder");
    let env = Environment::new();
    let groups: [(&str, Make); 14] = [
        ("cread", cread),
        ("zread", zread),
        ("write", write),
        ("names", names),
        ("files", files),
        ("tsv", tsv),
        ("swap", swap),
        ("tags", tags),
        ("ctab", ctab),
        ("vgs", vgs),
        ("fst", fst),
        ("npy", npy),
        ("gii", gii),
        ("dti", dti),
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
