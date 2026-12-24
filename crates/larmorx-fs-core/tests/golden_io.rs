// SPDX-License-Identifier: Apache-2.0
//! Golden cases of fs.io's clean room, parts 1 to 5 (`specs/freesurfer-io.md` §9.5, §18.5,
//! §24.5, §33.5 and §39.5, CLAUDE.md rule 10): the open probe's commands (`tests/io_cmd/`, the comparison's
//! candidate commands) on seeded arguments, in both defect modes, one SHA-256 per group over every
//! result line (the printed values, both streams and the notices), recorded on Linux x86-64 and
//! checked on every platform. Part 2's groups write tags, tables and geometries and read them back
//! from the file just written (`@o.bin`), and read streams cut at their numbers (§17.1). Part 3's
//! groups read `.npy` files (NumPy's form, changed), use the two GIFTI helpers and write, parse and
//! move diffusion gradients (NaN and infinite floats given as their bits). Part 4's groups name
//! formats and volumes, identify case files made for the formats' tests (files and folders
//! only), run the stem helpers and Bruker's check, and probe DICOM files built here. Part 5's
//! group converts mosaic places, prints `CheckMosaic` and writes `.mat` files.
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
        "02d550c2c49a2448c6764f3dce08668cffd361f8d796f3021a20a29f317fd6fd",
    ),
    (
        "tags.reproduce",
        "1bfa66615da2033ed4a3aa1eab518d159742f2026b26f517c6fb8b422d4b7749",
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
        "3569cb79c82a661244ab4ed900b9f97014ca0188000fcaac834f7180b221f14b",
    ),
    (
        "fst.reproduce",
        "59611714feb581ed660d7d585e5ffb23a075a0172521cbf6f4836d17a355b605",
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
    (
        "fmt4.fix",
        "8a768c826f788e23c1f3cef4fe9dd255dd14d7d517b6af62587f5fd35992fe7e",
    ),
    (
        "fmt4.reproduce",
        "8a768c826f788e23c1f3cef4fe9dd255dd14d7d517b6af62587f5fd35992fe7e",
    ),
    (
        "ident4.fix",
        "4116de821f5e38b329608243597154e0128641d8ae126de35e6f1e024adf851b",
    ),
    (
        "ident4.reproduce",
        "4116de821f5e38b329608243597154e0128641d8ae126de35e6f1e024adf851b",
    ),
    (
        "dcm4.fix",
        "bcf7221ba5f1e50f9cebfa3064f3162e58f1a2a1b4ba92523e97e3bf64aaf996",
    ),
    (
        "dcm4.reproduce",
        "38795d6f2a3c3f29a82f8dbf650ad0cb30389b7423351995eac3d61ae5f0cab9",
    ),
    (
        "mat5w.fix",
        "ba7be36ba6e59d99f07fb8e8fef9be64874152805f625b0834af415d300dbb97",
    ),
    (
        "mat5w.reproduce",
        "927fac89339eb29a2c36cfd90be44b17c93e43cc2f8cf7792129ef26c038c9c6",
    ),
    (
        "mat5r.fix",
        "6be32742a674357e8453d3278c7ed30778af1b7aef6a8de94e7e50778595dd1a",
    ),
    (
        "mat5r.reproduce",
        "f271b59987dcd4ffa127edf0c5374f68e195642be9d1038531e35c60f1ea771b",
    ),
    (
        "mgh6.fix",
        "76d9233eeacae8585bba1633692a4843b93209a2c26d6daf33a21cd9bb86069d",
    ),
    (
        "mgh6.reproduce",
        "37c04688f019e56f53f20b764f216f60b61484b9d89f697a8f9aeb94c591de22",
    ),
    (
        "reg6.fix",
        "3fa6e117fef68fac6bf95b325d7fe5b284d3c42b8f5fa77a3dcf38162b96002f",
    ),
    (
        "reg6.reproduce",
        "3fa6e117fef68fac6bf95b325d7fe5b284d3c42b8f5fa77a3dcf38162b96002f",
    ),
    (
        "bruk7.fix",
        "d0c209542686530966a89eb2cbd380916ff779fc2b6d80fd58f889af02338d01",
    ),
    (
        "bruk7.reproduce",
        "929ed508ebf15a19ea1125e80277679dfd9d64ea9bf2f6318836970f045c5a1f",
    ),
    (
        "img8.fix",
        "43080313b66c076b1e049c2cf6b21490833b2233dc964e3105269f693cd0d0fb",
    ),
    (
        "img8.reproduce",
        "9895b7848f7e093334a1e4db364de366c0f78e967cdf73c976bcd495441e5d86",
    ),
    (
        "ctab9.fix",
        "a72e1c5ee451ea619cc03a81d7765044acc0493e04813df6a355668e3a75641a",
    ),
    (
        "ctab9.reproduce",
        "71a9f71d401c851917000fdaa247c14ac530c3f10bca8b4e266e5b2815f57bf8",
    ),
    (
        "mgh13.fix",
        "d265b204f0eeeb99d3ae5d903ccef638ec9b6c29a2099141a4de958b0a021942",
    ),
    (
        "mgh13.reproduce",
        "cdb5d0d55b570f65e8c59fd0ae1875adb9e9a1e775c1ec29fcb356a55713bba4",
    ),
    (
        "nii14.fix",
        "31bc6059f8e290e50a16f9fafc8a2cf4d437f0143b6ea5f2d7b26f063ac53243",
    ),
    (
        "nii14.reproduce",
        "415bf63cf36fbe45e516acc511ddf77d422391f1dcad9389dbeb1645c8ada938",
    ),
    (
        "nii15.fix",
        "56d2f61b2ea3e53cfc398cdb52c2f44a1d8be9a1d7c4cc862a0028712b4dbf41",
    ),
    (
        "nii15.reproduce",
        "b1f50158614abde3a9ab14d1f9ab999383120cd0f68ee3e53f7fa6c3e4af0500",
    ),
    (
        "lab10.fix",
        "23c1dd7c1ed333f5d1f95056aa8b93df8371803add2d19f9f4d48190cbe44937",
    ),
    (
        "lab10.reproduce",
        "856510eb489dd72ac898c908463d48e892f8ab11aaf12e1894d6dfa57073adf4",
    ),
    (
        "read30.fix",
        "c3652ea506fd9968c645a5c6f06ad6aea8730920c034b60c0bc547abf5a2bd5e",
    ),
    (
        "read30.reproduce",
        "bfe95a953b5c378dca9c1cfce32eb72734099c37f41249628842238b73fde45b",
    ),
    (
        "ana16.fix",
        "92d79ddd8e948dfd136469a065023146d2bf0f62425ff17af0f49483b6a3b10a",
    ),
    (
        "ana16.reproduce",
        "1357da0e7a0549551ef972c42f1177a8812999312372846e56cd5af038d3beaf",
    ),
    (
        "cor19.fix",
        "e2756ee60c46c90ef8451ad075d605ec22965ead369f00e95ed2761f5daf8f4e",
    ),
    (
        "cor19.reproduce",
        "183f8647170af70e1fe477d2e4f00ef65706cdedbfdd7fe063edaa75ac18d53a",
    ),
    (
        "morph33.fix",
        "52819bdd80faa6215c6802f125aa3c9ebeacee41e79279cfab6f12515fcba226",
    ),
    (
        "values24.fix",
        "7d2352394b494268e334d3ac9c237a01dabd7d9af210b62c625ff1ad5a61e635",
    ),
    (
        "values24.reproduce",
        "d703c1e74abb4d7efd2ef60b5aded528f0e1efa985b40ad479186c6ec1d5f107",
    ),
    (
        "dims32.fix",
        "dbb3d3c2a30b327db0c1510cbee1c0ddf8b0b1756ee75dfde4e2b10840d0649b",
    ),
    (
        "dims32.reproduce",
        "0864b5c59011ba7a566f47d682b4f9b9fe3ca5411553a84927b9cfd24397bb4d",
    ),
    (
        "trans34.fix",
        "39b15571278a13e09bb4ef732f2f44ba466eb7269ccfa19a61c469c6f7f7c68e",
    ),
    (
        "trans34.reproduce",
        "104e77424a8f2aa164b3d7516956eefbc47841e8720885c70436325f48430687",
    ),
    (
        "morph34.fix",
        "b5ae14c8071926fb2349c50f2364b74a2127787b1239fa954c1b5b8991ec3180",
    ),
    (
        "morph34.reproduce",
        "daea63cb0e696b9da0f99aaebe15a61ba9a8a49b6f174dd803693788f1b29de0",
    ),
    (
        "other-seeds.fix",
        "f28caf6c08d55bbc545bba86e047434764457f5e5b2aa3fda5ed8f45dbaee9bd",
    ),
    (
        "other-seeds.reproduce",
        "a13da0c436612b01a3210278cc1202914ce2587fe46eae42a0481aa39ad164b9",
    ),
    (
        "morph33.reproduce",
        "189573523983ede20adbf35ec3ad157eecded4fae32e5a0906ed595d5146e65f",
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

/// Part 4's case entry: a file of `size` zero bytes with `bytes` at `off` (names as hex).
fn fent(name: &str, size: usize, writes: &[(usize, Vec<u8>)]) -> String {
    let mut s = format!("F{}:{size}", &io_cmd::hexbytes(name.as_bytes())[1..]);
    for (off, b) in writes {
        s.push_str(&format!("+{off}:{}", &io_cmd::hexbytes(b)[1..]));
    }
    s
}

fn dent(name: &str) -> String {
    format!("D{}", &io_cmd::hexbytes(name.as_bytes())[1..])
}

const FMT_WORDS: [&str; 24] = [
    "mgz", "MGH", "nii", "gz", "img", "hdr", "mnc", "Signa", "dicom", "ima", "bshort", "bfloat",
    "bhdr", "nrrd", "curv", "gii", "npy", "label", "m3z", "ae", "COR", "brik", "lx", "x",
];

/// §26: the format words, numbers and volume names.
fn fmt4(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for w in FMT_WORDS {
        v.push(format!("sty {}", io_cmd::hexbytes(w.as_bytes())));
    }
    for _ in 0..30 {
        let n = g.int(0, 8) as usize;
        let s: Vec<u8> = (0..n)
            .map(|_| b"aimgnzx.AIMGNZ_\xe9 "[g.int(0, 15) as usize])
            .collect();
        v.push(format!("sty {}", io_cmd::hexbytes(&s)));
    }
    for t in -3..38 {
        v.push(format!("tts {t}"));
    }
    for _ in 0..40 {
        let n = g.int(0, 10) as usize;
        let s: String = (0..n)
            .map(|_| g.pick(&["a", ".", "@", "#", "/", "m"]))
            .collect();
        v.push(format!(
            "mgvn {} {}",
            g.int(0, 1),
            io_cmd::hexbytes(s.as_bytes())
        ));
    }
    v
}

/// A Data General float (§31) of `k * 1000` for a small integer `k`, big-endian.
fn dg(k: i64) -> Vec<u8> {
    if k == 0 {
        return vec![0; 4];
    }
    let s = if k < 0 { 0x8000_0000u32 } else { 0 };
    let a = k.unsigned_abs() * 1000;
    // the exponent: the hexadecimal digits of a (a = f / 2^24 * 16^(e - 64), f in 24 bits)
    let mut digits = 0u32;
    while a >> (4 * digits) != 0 {
        digits += 1;
    }
    let f = ((u128::from(a) << 24) >> (4 * digits)) as u32 & 0x00ff_ffff;
    (s | ((64 + digits) << 24) | f).to_be_bytes().to_vec()
}

/// A file's content for a format kind (one byte changed now and then, or cut).
fn content4(g: &mut G, kind: &str) -> (usize, Vec<(usize, Vec<u8>)>) {
    let cut = g.one_in(6);
    let (size, mut w): (usize, Vec<(usize, Vec<u8>)>) = match kind {
        "nii" => (400, vec![(344, b"n+1\0".to_vec())]),
        "nifti1" => (348, vec![(344, b"ni1\0".to_vec())]),
        "analyze" => (
            348,
            vec![
                (0, 348i32.to_be_bytes().to_vec()),
                (32, 16384i32.to_be_bytes().to_vec()),
                (38, b"r".to_vec()),
            ],
        ),
        "genesis" => (64, vec![(0, b"IMGF".to_vec())]),
        "gelx" => (3232, vec![(3228, b"IMGF".to_vec())]),
        "minc" => (64, vec![(0, b"CDF\x01".to_vec())]),
        "nrrd" => (64, vec![(0, b"NRRD0004".to_vec())]),
        "curv" => (64, vec![(0, vec![0xff, 0xff, 0xff])]),
        "siemens" => (
            6000,
            vec![
                (5790, b"SL".to_vec()),
                (5802, b"SP".to_vec()),
                (5838, b"FoV".to_vec()),
            ],
        ),
        "signa" => {
            let mut w = vec![
                (2 * 2697, 256i16.to_be_bytes().to_vec()),
                (2 * 2698, (g.int(-300, 300) as i16).to_be_bytes().to_vec()),
                (2 * 2250, vec![0u8, [0x10u8, 0x80][g.int(0, 1) as usize]]),
            ];
            for (wd, k) in [
                (2642, 2000),
                (2646, 30),
                (2648, 900),
                (2699, 1),
                (2199, 240),
                (2612, -120),
                (2614, 95),
                (2616, -120),
                (2618, 95),
                (2620, g.int(-2, 2)),
                (2622, 95),
            ] {
                w.push((2 * wd, dg(k)));
            }
            (14336, w)
        }
        "text" => (g.int(0, 40) as usize, vec![(0, b"abc NRRD IMGF".to_vec())]),
        _ => (g.int(0, 400) as usize, Vec::new()),
    };
    if g.one_in(5) && !w.is_empty() {
        let i = g.int(0, w.len() as i64 - 1) as usize;
        if let Some(b) = w[i].1.first_mut() {
            *b ^= 0x20;
        }
    }
    (if cut { size / 2 } else { size }, w)
}

const KINDS4: [&str; 12] = [
    "nii", "nifti1", "analyze", "genesis", "gelx", "minc", "nrrd", "curv", "siemens", "signa",
    "text", "zero",
];

/// §27 to §31: `mri_identify`, the tests, the stem helpers and Bruker's check on portable case
/// files (files and folders only).
fn ident4(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    let exts = [
        "", ".mgz", ".nii", ".nii.gz", ".mgh.gz", ".img", ".hdr", ".mnc", ".MR", ".ima", ".signa",
        ".bshort", ".bhdr", ".curv", ".gz", ".nrrd", ".dcm", ".IMG", ".lx", ".ge",
    ];
    for _ in 0..120 {
        let stem = g.pick(&["w/a", "w/b.c", "w/s.d/a", "w/COR-1", "w/I.5"]);
        let name = format!("{stem}{}", g.pick(&exts));
        let mut ents = Vec::new();
        if name.starts_with("w/s.d/") {
            ents.push(dent("w/s.d"));
        }
        if g.one_in(8) {
            ents.push(dent(&name));
        } else if !g.one_in(8) {
            let kind = g.pick(&KINDS4);
            let (size, w) = content4(g, kind);
            ents.push(fent(&name, size, &w));
            if g.one_in(3) {
                let base = name.rsplit_once('.').map_or(name.as_str(), |(a, _)| a);
                let kind = g.pick(&["analyze", "nifti1"]);
                let (size, w) = content4(g, kind);
                ents.push(fent(&format!("{base}.hdr"), size, &w));
            }
        }
        let case = if ents.is_empty() {
            "-".to_owned()
        } else {
            ents.join(",")
        };
        let cmd = if g.one_in(2) {
            "mid".to_owned()
        } else {
            format!(
                "isx {}",
                g.pick(&[
                    "cor", "brik", "siemens", "genesis", "gelx", "analyze", "mnc", "mgh", "bshort",
                    "sdt", "nifti1", "nii", "nrrd", "curv", "signa", "bruker",
                ])
            )
        };
        v.push(format!(
            "{cmd} {} {case}",
            io_cmd::hexbytes(name.as_bytes())
        ));
    }
    for _ in 0..60 {
        let h = g.pick(&[
            "stem", "ext", "name", "type", "bstem", "bfirst", "bprecs", "bprec",
        ]);
        let s = format!(
            "{}{}",
            g.pick(&["w/a", "a", "ab", "brainnii", "x.w", "w/a_000"]),
            g.pick(&[
                "",
                ".nii",
                ".nii.gz",
                ".mgz",
                ".bhdr",
                ".w",
                "_000.bfloat",
                "nii"
            ])
        );
        let mut ents = Vec::new();
        for suf in [".nii", ".mgh", "_000.bshort", "_000.bfloat", ".w"] {
            if g.one_in(3) {
                ents.push(fent(&format!("w/a{suf}"), 4, &[(0, b"data".to_vec())]));
            }
        }
        let case = if ents.is_empty() {
            "-".to_owned()
        } else {
            ents.join(",")
        };
        v.push(format!("idf {h} {} {case}", io_cmd::hexbytes(s.as_bytes())));
    }
    for _ in 0..30 {
        let mut ents = vec![dent("w/b"), dent("w/b/pdata"), dent("w/b/pdata/1")];
        for f in [
            "method",
            "acqp",
            "pdata/1/2dseq",
            "pdata/1/d3proc",
            "pdata/1/reco",
        ] {
            if !g.one_in(4) {
                ents.push(fent(&format!("w/b/{f}"), 2, &[]));
            }
        }
        let cmd = g.pick(&["idf bruk0", "idf bruk1", "mid", "isx bruker"]);
        v.push(format!(
            "{cmd} {} {}",
            io_cmd::hexbytes(b"w/b"),
            ents.join(",")
        ));
    }
    v
}

/// One explicit little-endian DICOM element.
fn dcm_el(g0: u16, e0: u16, vr: &str, val: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&g0.to_le_bytes());
    b.extend_from_slice(&e0.to_le_bytes());
    b.extend_from_slice(vr.as_bytes());
    if matches!(vr, "OB" | "OW" | "SQ" | "UT" | "UN") {
        b.extend_from_slice(&[0, 0]);
        b.extend_from_slice(&(val.len() as u32).to_le_bytes());
    } else {
        b.extend_from_slice(&(val.len() as u16).to_le_bytes());
    }
    b.extend_from_slice(val);
    b
}

/// §32: the DICOM probe on part-10 files (or their data sets alone) with Manufacturers of
/// several representations, cut or not, with and without debugging.
fn dcm4(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..50 {
        let vr = g.pick(&["LO", "LO", "SH", "CS", "US", "UL", "FD", "UN", "OT"]);
        let val: &[u8] = match g.int(0, 3) {
            0 => b"SIEMENS ",
            1 => b"SIEMENS\0",
            2 => b"GE MEDICAL SYSTEMS",
            _ => b"SIEM",
        };
        let mut ds = dcm_el(0x0008, 0x0016, "UI", b"1.2.840.10008.5.1.4.1.1.4\0");
        ds.extend(dcm_el(0x0008, 0x0060, "CS", b"MR"));
        if !g.one_in(6) {
            ds.extend(dcm_el(0x0008, 0x0070, vr, val));
        }
        ds.extend(dcm_el(0x0010, 0x0010, "PN", b"A^B "));
        let mut meta = dcm_el(0x0002, 0x0001, "OB", b"\0\x01");
        meta.extend(dcm_el(0x0002, 0x0010, "UI", b"1.2.840.10008.1.2.1\0"));
        let mut b = vec![0u8; 128];
        b.extend_from_slice(b"DICM");
        b.extend(dcm_el(
            0x0002,
            0x0000,
            "UL",
            &(meta.len() as u32).to_le_bytes(),
        ));
        b.extend(meta);
        b.extend(ds.clone());
        let mut file = if g.one_in(4) { ds } else { b };
        if g.one_in(5) {
            let n = g.int(1, file.len() as i64 - 1) as usize;
            file.truncate(n);
        }
        let case = fent("w/i", file.len(), &[(0, file)]);
        let q: String = (0..g.int(1, 3)).map(|_| g.pick(&["d", "s", "m"])).collect();
        let pre = if g.one_in(3) {
            "+env=FS_DICOM_DEBUG=1 "
        } else {
            ""
        };
        v.push(format!("{pre}dcm {q} {} {case}", io_cmd::hexbytes(b"w/i")));
    }
    v
}

/// §35 and §36: the mosaics' conversions (sizes of 1 to 12, 0, -1 and -2147483648; whole tiles or
/// not), `CheckMosaic`, `Matlab_Install_printf`, and the `.mat` writers into `o.mat` (or a missing
/// folder) of real and complex matrices and float arrays of any bits.
fn mat5w(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    let size = |g: &mut G| -> i64 {
        if g.one_in(6) {
            [0, -1, i64::from(i32::MIN), 2147483647][g.int(0, 3) as usize]
        } else {
            g.int(1, 12)
        }
    };
    for _ in 0..80 {
        let (ncv, nrv) = (size(g), size(g));
        let (ncm, nrm) = if g.one_in(3) {
            (size(g), size(g))
        } else {
            (ncv.wrapping_mul(g.int(1, 6)), nrv.wrapping_mul(g.int(1, 6)))
        };
        let k = g.int(0, 1);
        if g.one_in(2) {
            let (c, r, s) = (g.int(-1, 12), g.int(-1, 12), g.int(-1, 30));
            v.push(format!("mvm {c} {r} {s} {ncv} {nrv} {ncm} {nrm} {k}"));
        } else {
            let (c, r, nsv) = (g.int(-1, 40), g.int(-1, 40), size(g));
            v.push(format!("mmv {c} {r} {ncm} {nrm} {ncv} {nrv} {nsv} {k}"));
        }
    }
    v.push("mck".to_owned());
    v.push("mip".to_owned());
    for _ in 0..40 {
        let dest = io_cmd::hexbytes(
            g.pick(&["o.mat", "o.mat", "o.mat", "missing/o.mat"])
                .as_bytes(),
        );
        let name = g.pick(&["null", "x61", "x", "x6d79766172"]);
        if g.one_in(2) {
            let (rows, cols) = (g.int(1, 3), g.int(1, 3));
            let cplx = g.one_in(3);
            let n = rows * cols * if cplx { 2 } else { 1 };
            let el: Vec<String> = (0..n).map(|_| format!("{:08x}", fbit(g))).collect();
            let k = if cplx { 'c' } else { 'm' };
            v.push(format!(
                "mlw {name} {k}{rows}/{cols}/{} {dest}",
                el.join("/")
            ));
        } else {
            let (rows, cols) = (g.int(-1, 3), g.int(-1, 3));
            let el: Vec<String> = (0..(rows * cols).max(0))
                .map(|_| format!("{:08x}", fbit(g)))
                .collect();
            let nm = g.pick(&["x", "x62", "x616263"]);
            let mut line = format!("mfw {nm} {rows} {cols}");
            for e in el {
                line.push(' ');
                line.push_str(&e);
            }
            line.push(' ');
            line.push_str(&dest);
            v.push(line);
        }
    }
    v
}

/// A 32-bit number in a byte order.
fn w32(big: bool, v: i64) -> [u8; 4] {
    let v = v as u32;
    if big {
        v.to_be_bytes()
    } else {
        v.to_le_bytes()
    }
}

/// A `.mat` data element (small when it fits and `small` allows).
fn mat_el(big: bool, typ: i64, data: &[u8], small: bool) -> Vec<u8> {
    let mut b = Vec::new();
    if small && !data.is_empty() && data.len() <= 4 {
        b.extend(w32(big, ((data.len() as i64) << 16) | typ));
    } else {
        b.extend(w32(big, typ));
        b.extend(w32(big, data.len() as i64));
    }
    b.extend_from_slice(data);
    b.resize(b.len().next_multiple_of(8), 0);
    b
}

/// §37 and §38: `.mat` files of version 4, version 5 and compressed version 5, every number type
/// in both byte orders, real and complex, short, long and empty names, one to three variables,
/// some cut or with a byte changed, through every reader.
fn mat5r(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for k in 0..220 {
        let big = g.one_in(2);
        let cplx = g.one_in(4);
        let (rows, cols) = (g.int(1, 4), g.int(1, 4));
        let len = [0, 1, 1, 3, 4, 5, 8, 9][g.int(0, 7) as usize];
        let name: Vec<u8> = (0..len).map(|_| b'a' + g.int(0, 25) as u8).collect();
        let size_of = |typ: i64| match typ {
            9 => 8,
            5..=7 => 4,
            3 | 4 => 2,
            _ => 1,
        };
        let count = (rows * cols) as usize;
        let part = |g: &mut G, typ: i64| -> Vec<u8> {
            let mut b = Vec::new();
            for _ in 0..count {
                let mut one = match size_of(typ) {
                    8 => {
                        let f = f32::from_bits(fbit(g));
                        // a double from a single's bits: a NaN keeps no payload here
                        let d = if f.is_nan() { f64::NAN } else { f64::from(f) };
                        d.to_bits().to_be_bytes().to_vec()
                    }
                    4 if typ == 7 => fbit(g).to_be_bytes().to_vec(),
                    n => (0..n).map(|_| g.int(0, 255) as u8).collect(),
                };
                if !big {
                    one.reverse();
                }
                b.extend(one);
            }
            b
        };
        let mut file = Vec::new();
        if k % 3 == 0 {
            for _ in 0..g.int(1, 3) {
                let code = g.int(0, 5);
                let typ = [9, 7, 5, 3, 4, 2][code as usize];
                let thousands = if big { 1000 } else { 0 };
                for w in [
                    thousands + 10 * code,
                    rows,
                    cols,
                    i64::from(cplx),
                    i64::from(len) + 1,
                ] {
                    file.extend(w32(big, w));
                }
                file.extend_from_slice(&name);
                file.push(0);
                for _ in 0..if cplx { 2 } else { 1 } {
                    file.extend(part(g, typ));
                }
            }
        } else {
            let typ = [1, 2, 3, 4, 5, 6, 7, 9][g.int(0, 7) as usize];
            let mut flags = w32(big, 6 + if cplx { 0x800 } else { 0 }).to_vec();
            flags.extend([0; 4]);
            let mut dims = [w32(big, rows), w32(big, cols)].concat();
            if g.one_in(12) {
                dims.extend(w32(big, 1));
            }
            let mut e = mat_el(big, 6, &flags, false);
            e.extend(mat_el(big, 5, &dims, false));
            e.extend(mat_el(big, 1, &name, true));
            for _ in 0..if cplx { 2 } else { 1 } {
                let b = part(g, typ);
                e.extend(mat_el(big, typ, &b, true));
            }
            let mut m = [w32(big, 14), w32(big, e.len() as i64)].concat();
            m.extend(e);
            if k % 3 == 2 {
                let z = larmorx_core::zlib::compress_vec(&m, 6).expect("a stream");
                m = [w32(big, 15), w32(big, z.len() as i64)].concat();
                m.extend(z);
            }
            file.resize(124, b'M');
            file.extend_from_slice(if big { b"\x01\x00MI" } else { b"\x00\x01IM" });
            file.extend(m);
        }
        if g.one_in(6) {
            let n = g.int(0, file.len() as i64 - 1) as usize;
            file.truncate(n);
        } else if g.one_in(8) && k % 3 != 2 {
            // any byte but the sizes' (large matrices would take seconds in a debug build)
            let n = g.int(0, file.len() as i64 - 1) as usize;
            let sizes = if k % 3 == 0 { 4..12 } else { 160..168 };
            if !sizes.contains(&n) {
                file[n] = g.int(0, 255) as u8;
            }
        }
        let pre = g.pick(&["", "", "+gdiag=10000000 ", "+gdiagno=1 "]);
        let data = io_cmd::hexbytes(&file);
        let which = if k % 3 == 0 { g.int(0, 4) } else { 0 };
        v.push(match which {
            1 => format!("{pre}mfr 4 {data}"),
            2 => format!("{pre}mfr 0 {data}"),
            3 | 4 => format!("{pre}mrc {} {data}", io_cmd::hexbytes(&name)),
            _ => format!("{pre}mlr {} {data}", g.int(1, 2)),
        });
    }
    v
}

/// A case file's entry: `F`, or `G` (compressed) with its last `cut` bytes removed.
fn case_file(name: &str, b: &[u8], gz: bool, cut: i64) -> String {
    let hex = |b: &[u8]| io_cmd::hexbytes(b)[1..].to_owned();
    if gz {
        format!("G{}:{cut}:{}+0:{}", hex(name.as_bytes()), b.len(), hex(b))
    } else {
        format!("F{}:{}+0:{}", hex(name.as_bytes()), b.len(), hex(b))
    }
}

/// §43 and §44: MGH and MGZ volumes of every type, with and without the RAS flag, 1 to 3 frames,
/// scan parameters and tags of most kinds, some cut; read whole, by frames, by their header, with
/// frames and formats after the name.
fn mgh6(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..160 {
        let e = [g.int(1, 3), g.int(1, 3), g.int(1, 3), g.int(1, 3)];
        let kind = [0, 1, 3, 3, 4, 6, 7, 10, 2, 9][g.int(0, 9) as usize];
        let version = [1, 257, 513][g.int(0, 2) as usize];
        let flag = g.int(-1, 2);
        let mut b: Vec<u8> = [version, e[0], e[1], e[2], e[3], kind, g.int(0, 9)]
            .iter()
            .flat_map(|x| (*x as i32).to_be_bytes())
            .collect();
        b.extend((flag as i16).to_be_bytes());
        if flag > 0 {
            for _ in 0..15 {
                b.extend(fbit(g).to_be_bytes());
            }
        }
        b.resize(284, 0);
        let bpv = match kind {
            0 => 1,
            4 | 10 => 2,
            2 | 7 => 8,
            _ => 4,
        };
        let frames = if kind == 6 { 9 } else { e[3] };
        let words = e[0] * e[1] * e[2] * frames * bpv;
        if kind == 3 && !g.one_in(4) {
            for _ in 0..words / 4 {
                b.extend((g.int(-300, 300) as f32).to_be_bytes());
            }
        } else {
            b.extend((0..words).map(|_| g.int(0, 255) as u8));
        }
        for _ in 0..5 {
            b.extend(fbit(g).to_be_bytes());
        }
        let text = |g: &mut G, b: &mut Vec<u8>, t: i32| {
            let n = g.int(1, 12);
            b.extend(t.to_be_bytes());
            b.extend((n + 1).to_be_bytes());
            b.extend((0..n).map(|_| b'a' + g.int(0, 25) as u8));
            b.push(0);
        };
        for _ in 0..g.int(0, 4) {
            match g.int(0, 6) {
                0 => text(g, &mut b, 3),
                1 => text(g, &mut b, 41),
                2 => {
                    b.extend(43i32.to_be_bytes());
                    b.extend(4i64.to_be_bytes());
                    b.extend(fbit(g).to_le_bytes());
                }
                3 => {
                    let t = [33i32, 44, 14][g.int(0, 2) as usize];
                    b.extend(t.to_be_bytes());
                    b.extend(1600i64.to_be_bytes());
                    let m: Vec<String> = (0..16).map(|_| g.int(-9, 9).to_string()).collect();
                    let mut m = format!("Matrix {}", m.join(" ")).into_bytes();
                    m.resize(1600, 0);
                    b.extend(m);
                }
                4 => {
                    b.extend(13i32.to_be_bytes());
                    b.extend(12i64.to_be_bytes());
                    b.extend((g.int(0, 3) as i32).to_be_bytes());
                    b.extend((g.int(1, 5) as i32).to_be_bytes());
                    b.extend(fbit(g).to_be_bytes());
                }
                5 => {
                    // tag 31: the case's transform, or a missing file
                    let name = g.pick(&["w/t.xfm", "w/no.xfm"]);
                    b.extend(31i32.to_be_bytes());
                    b.extend((name.len() as i64 + 1).to_be_bytes());
                    b.extend_from_slice(name.as_bytes());
                    b.push(0);
                }
                _ => {
                    b.extend(12i32.to_be_bytes());
                    for _ in 0..e[0] * e[1] * e[2] {
                        b.extend((g.int(-5, 5) as i32).to_be_bytes());
                    }
                }
            }
        }
        if g.one_in(8) {
            b.truncate(g.int(24, b.len() as i64 - 1) as usize);
        }
        let gz = g.one_in(2);
        let file = if gz { "w/a.mgz" } else { "w/a.mgh" };
        let cut = if gz && g.one_in(8) { g.int(1, 12) } else { 0 };
        let case = format!(
            "{},{}",
            case_file(file, &b, gz, cut),
            case_file("w/t.xfm", xfm_text(g, false).as_bytes(), false, 0)
        );
        let pre = g.pick(&["", "", "+gdiag=10000 ", "+env=FS_MGZIO_USEVOXELBUFREAD=1 "]);
        let after = g.pick(&["", "", "#0", "#1", "#0:1", "@mgh"]);
        let name = io_cmd::hexbytes(format!("{file}{after}").as_bytes());
        let plain = io_cmd::hexbytes(file.as_bytes());
        v.push(match g.int(0, 4) {
            0 => format!("{pre}mgr 1 {} {plain} {case}", g.int(-2, 1)),
            1 => format!("{pre}mgr 0 -1 {plain} {case}"),
            2 => format!("{pre}mrh -1 1 {name} {case}"),
            _ => format!("{pre}mrd -1 1 {name} {case}"),
        });
    }
    v
}

/// An `.xfm` text of one or two linear transforms; `odd`: at times cut or damaged.
fn xfm_text(g: &mut G, odd: bool) -> String {
    let mut s = "MNI Transform File\n% made by a test\n\n".to_owned();
    for _ in 0..g.int(1, 2) {
        s.push_str("Transform_Type = Linear;\n");
        if g.one_in(4) {
            s.push_str("Invert_Flag = True;\n");
        }
        s.push_str("Linear_Transform =");
        for _ in 0..3 {
            s.push('\n');
            for _ in 0..4 {
                s.push_str(&format!(" {}.{}", g.int(-9, 9), g.int(0, 999)));
            }
        }
        s.push_str(";\n");
    }
    if odd {
        if g.one_in(4) {
            s.truncate(g.int(0, s.len() as i64 - 1) as usize);
        } else if g.one_in(4) {
            s = s.replacen("Linear;", g.pick(&["Bogus;", "Grid_Transform;", ";"]), 1);
        } else if g.one_in(4) {
            s = s.replacen(" 1", g.pick(&[" 1x", " nan", " inf", " 0x1p3"]), 2);
        }
    }
    s
}

/// §45 and §46: `.xfm` files (whole, damaged, cut, missing) and `register.dat` files of every
/// method word, some cut.
fn reg6(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for k in 0..120 {
        if k % 2 == 0 {
            let name = g.pick(&["w/t.xfm", "w/t"]);
            let text = xfm_text(g, true);
            let asked = if g.one_in(8) { "w/no.xfm" } else { name };
            v.push(format!(
                "xfm {} {}",
                io_cmd::hexbytes(asked.as_bytes()),
                case_file(name, text.as_bytes(), false, 0)
            ));
        } else {
            let mut s = format!("{}\n", g.pick(&["bert", "fsaverage", "s"]));
            for i in 0..19 {
                let x = g.int(-99, 99);
                let end = if i < 3 || i % 4 == 2 { "\n" } else { " " };
                s.push_str(&format!("{x}.{}{end}", g.int(0, 999)));
            }
            let words = ["", "round", "tkregister", "FLOOR", "rint", "other", "tkreg"];
            s.push_str(g.pick(&words));
            if g.one_in(4) {
                s.truncate(g.int(0, s.len() as i64 - 1) as usize);
            }
            v.push(format!(
                "rrr {} {}",
                io_cmd::hexbytes(b"w/r.dat"),
                case_file("w/r.dat", s.as_bytes(), false, 0)
            ));
        }
    }
    v
}

/// §49 to §54: parameter lines, the three parameter files (whole, with odd numbers, values missing,
/// cut), the geometry of records with NaNs and infinities, studies of both word types in both byte
/// orders with `2dseq` files of several lengths, and the voxels' reader on every type.
fn bruk7(g: &mut G) -> Vec<String> {
    const NUM: [&str; 12] = [
        "1", "2.5", "-30", "0.125", "", "abc", "nan", "-inf", "1e400", "0x1p3", " 7", "1e",
    ];
    let hex = |s: &str| io_cmd::hexbytes(s.as_bytes());
    let mut v = Vec::new();
    for _ in 0..40 {
        let line = [
            g.pick(&["", "$$ ", "ab", "#"]),
            g.pick(&["##", "##", "#", "###"]),
            g.pick(&["$IM_SIX", "END", "", "a b"]),
            g.pick(&["=", "=", "==", ""]),
            g.pick(&["( 3 )", "ip_short", " a ( b ) c ", "x=y"]),
            g.pick(&["\n", "\r\n", "", "\nmore\n"]),
        ]
        .concat();
        v.push(format!("bsp {}", hex(&line)));
    }
    let texts = |g: &mut G, dims: [i64; 3], word: &str, big: bool, whole: bool| {
        let num = |g: &mut G, good: &str| {
            if whole || !g.one_in(5) {
                good.to_owned()
            } else {
                g.pick(&NUM).to_owned()
            }
        };
        let mut d3 = String::from("##TITLE=x\n");
        for (k, name) in ["$IM_SIX", "$IM_SIY", "$IM_SIZ"].iter().enumerate() {
            d3 += &format!("##{name}={}\n", num(g, &dims[k].to_string()));
        }
        d3 += &format!(
            "##$DATTYPE={}\n##END=\n",
            if whole {
                "ip_short"
            } else {
                g.pick(&["ip_short", "ip_int", "ip_byte"])
            }
        );
        let dim = if whole { 3 } else { g.int(1, 3) };
        let mut rc = format!("##$RECO_transposition=( 1 )\n{}\n", num(g, g_pick(dims[0])));
        for name in ["$RECO_fov", "$RECO_size", "$RECO_ft_size"] {
            let n: Vec<String> = dims.iter().map(|d| num(g, &d.to_string())).collect();
            rc += &format!("##{name}=( {dim} )\n{}\n", n.join(" "));
        }
        let order = if big { "bigEndian" } else { "littleEndian" };
        rc += &format!(
            "##$RECO_wordtype={word}\n##$RECO_mode=FT_MODE\n##ORIGIN=Bruker\n##$RECO_byte_order={order}\n##END=\n"
        );
        let mut aq = format!(
            "##OWNER=nmrsu\n$$ one\n$$ two\n##$ACQ_dim={}\n##$ACQ_flip_angle={}\n",
            num(g, "3"),
            num(g, "30")
        );
        for (name, good) in [
            ("repetition_time", "2000"),
            ("echo_time", "7.5"),
            ("inversion_time", "900"),
            ("read_offset", "1.5"),
            ("phase1_offset", "-0.5"),
            ("slice_offset", "3"),
        ] {
            aq += &format!("##$ACQ_{name}=( 1 )\n{}\n", num(g, good));
        }
        aq += "##$ACQ_grad_matrix=( 1, 3, 3 )\n0.866 0.5 0 -0.5 0.866 0 0 0 1\n";
        (d3, rc, aq)
    };
    fn g_pick(k: i64) -> &'static str {
        ["0", "1", "2", "-1"][(k % 4) as usize]
    }
    let cut_text = |g: &mut G, s: String| {
        if g.one_in(5) {
            let n = g.int(0, s.len() as i64) as usize;
            s[..n].to_owned()
        } else {
            s
        }
    };
    for k in 0..60 {
        let dims = [g.int(1, 4), g.int(1, 4), g.int(1, 3)];
        let word = g.pick(&["_16BIT_SGN_INT", "_32BIT_SGN_INT", "_8BIT_UNSGN_INT"]);
        let (d3, rc, aq) = texts(g, dims, word, false, false);
        let (c, text) = [("bd3", d3), ("brc", rc), ("bacq", aq)][k % 3].clone();
        let text = cut_text(g, text);
        v.push(format!(
            "{c} {} {}",
            hex("w/f"),
            case_file("w/f", text.as_bytes(), false, 0)
        ));
    }
    for _ in 0..40 {
        let mut f = vec![
            g.int(0, 2).to_string(),
            if g.one_in(3) { "2" } else { "3" }.to_owned(),
        ];
        for _ in 0..18 {
            let x = if g.one_in(8) {
                DBITS[g.int(0, 7) as usize]
            } else {
                (g.int(-16, 16) as f64 / 8.0).to_bits()
            };
            f.push(format!("{x:016x}"));
        }
        let e = [g.int(0, 6), g.int(0, 6), g.int(0, 6)];
        v.push(format!("bvx {} {} {} {}", e[0], e[1], e[2], f.join(",")));
    }
    for k in 0..40 {
        let dims = [g.int(1, 4), g.int(1, 3), g.int(1, 3)];
        let n = (dims[0] * dims[1] * dims[2]) as usize;
        let (word, size) = [("_16BIT_SGN_INT", 2), ("_32BIT_SGN_INT", 4)][k % 2];
        let whole = !g.one_in(4);
        let (d3, rc, aq) = texts(g, dims, word, k % 5 == 0, whole);
        let len = [n * size, n * size, n * size + 3, n * 2, n * 2 - 1][g.int(0, 4) as usize];
        let voxels: Vec<u8> = (0..len).map(|_| g.next() as u8).collect();
        let mut f = vec![dent("w/s"), dent("w/s/pdata"), dent("w/s/pdata/1")];
        for (name, b) in [
            ("w/s/method", &b"x"[..]),
            ("w/s/acqp", aq.as_bytes()),
            ("w/s/pdata/1/2dseq", &voxels),
            ("w/s/pdata/1/d3proc", d3.as_bytes()),
            ("w/s/pdata/1/reco", rc.as_bytes()),
        ] {
            if !g.one_in(40) {
                f.push(case_file(name, b, false, 0));
            }
        }
        let c = g.pick(&["bkr 1", "bkr 1", "bkr 0", "mrd 18 0", "mrd -1 0"]);
        v.push(format!("{c} {} {}", hex("w/s"), f.join(",")));
    }
    for t in [0, 1, 2, 3, 4, 10] {
        for n in [16, 8, 64] {
            let b: Vec<u8> = (1..=n).collect();
            v.push(format!(
                "brv {t} 2 2 1 {} {}",
                hex("w/v"),
                case_file("w/v", &b, false, 0)
            ));
        }
    }
    v
}

/// §57 to §63: images of every format made, freed, copied, cleared, sized, their frames copied,
/// scaled both ways, reduced and convolved; buffers short or long and extents in use one off now and
/// then, scales of every kind.
fn img8(g: &mut G) -> Vec<String> {
    const KINDS: [i64; 8] = [0, 3, 2, 3, 0, 6, 35, 1];
    let size = |k: i64| match k {
        0 => 1,
        1 => 2,
        6 => 8,
        35 => 3,
        _ => 4,
    };
    let token = |g: &mut G, kinds: usize, rows: i64, cols: i64| {
        let k = KINDS[g.int(0, kinds as i64 - 1) as usize];
        let frames = g.int(1, 3);
        let n = (rows * cols * size(k) * frames) as usize;
        let short = if g.one_in(20) { n / 2 + 1 } else { 0 };
        let mut b = Vec::with_capacity(n);
        while b.len() < n {
            if k == 3 {
                let v = if g.one_in(8) {
                    FBITS[g.int(0, 7) as usize]
                } else {
                    (g.int(-4000, 40_000) as f32 / 64.0).to_bits()
                };
                b.extend(v.to_le_bytes());
            } else {
                b.push(g.next() as u8);
            }
        }
        let used = if g.one_in(8) {
            (rows + g.int(-1, 1), cols + g.int(-1, 1))
        } else {
            (-7, -7)
        };
        format!(
            "{rows},{cols},{k},{frames},{short},{},{},3f800000,40200000,{}",
            used.0,
            used.1,
            io_cmd::hexbytes(&b[..if short == 0 { n } else { short.min(n) }])
        )
    };
    let scale = |g: &mut G| {
        let v = [
            0.5f32,
            0.25,
            0.75,
            1.0,
            1.5,
            2.0,
            3.0,
            0.3,
            -1.0,
            0.0,
            1e30,
            f32::NAN,
            f32::INFINITY,
        ][g.int(0, 12) as usize];
        format!("{:08x}", v.to_bits())
    };
    let mut v = Vec::new();
    for k in 0..240 {
        let before = if g.one_in(5) { -4 } else { 0 };
        let (r, c) = (g.int(1, 6), g.int(1, 6));
        let c0 = [
            "ial", "ifr", "icp", "ica", "ick", "iss", "icf", "irs", "isd", "isu", "ird", "ic1",
            "ir1",
        ][k % 13];
        let rest = match c0 {
            "ial" => format!(
                "{} {} {} {} {}",
                g.int(-2, 4),
                g.int(0, 4),
                [0, 1, 2, 3, 6, 35, 36, 50, 4, 99][g.int(0, 9) as usize],
                g.int(0, 3),
                if g.one_in(4) { g.int(1, 400) } else { 0 }
            ),
            "ifr" => token(g, 8, r, c),
            "icp" => {
                let a = token(g, 4, r, c);
                let (r, c) = (g.int(1, 6), g.int(1, 6));
                let b = if g.one_in(3) {
                    "N".to_owned()
                } else {
                    token(g, 4, r, c)
                };
                format!("{a} {b}")
            }
            "ica" => format!(
                "{} {} {} {} {} {:08x} {}",
                token(g, 2, r, c),
                g.int(-1, 3),
                g.int(-1, 3),
                g.int(-1, 7),
                g.int(-1, 7),
                [300.5f32, -1.5, -200.0, 7.0, f32::NAN, 3e9][g.int(0, 5) as usize].to_bits(),
                g.int(-1, 3)
            ),
            "ick" => format!(
                "{} {} {} {} {}",
                token(g, 2, r, c),
                token(g, 2, c, r),
                g.int(0, 8),
                g.int(0, 8),
                g.int(0, 3)
            ),
            "iss" => format!("{} {} {}", token(g, 2, r, c), g.int(-1, 8), g.int(-1, 8)),
            "icf" => format!(
                "{} {} {} {} {}",
                token(g, 7, r, c),
                token(g, 7, r, c),
                g.int(0, 2),
                g.int(0, 2),
                g.int(0, 2)
            ),
            "irs" => {
                let a = token(g, 2, r, c);
                let b = if g.one_in(2) {
                    "N".to_owned()
                } else {
                    token(g, 2, 9, 9)
                };
                format!("{a} {b} {}", scale(g))
            }
            "isd" | "isu" => format!("{} {} {}", token(g, 6, r, c), token(g, 6, 9, 9), scale(g)),
            "ird" => {
                let a = token(g, 4, r, c);
                let b = if g.one_in(2) {
                    "N".to_owned()
                } else {
                    token(g, 4, 3, 3)
                };
                format!("{a} {b}")
            }
            _ => {
                let taps: Vec<String> = (0..g.int(1, 5))
                    .map(|_| format!("{:08x}", (g.int(-64, 64) as f32 / 64.0).to_bits()))
                    .collect();
                format!(
                    "{} {} {} {}",
                    token(g, 2, r, c),
                    token(g, 2, r, c),
                    g.int(0, 1),
                    taps.join(",")
                )
            }
        };
        v.push(format!("{c0} {before} {rest}"));
    }
    v
}

/// §66 to §73: text colour tables (entries, comments, long and broken lines, tissue-type lines) read
/// with and without the duplicate names, the default table, random colours from a seed, every lookup,
/// tables written and printed, the schemas and merges.
fn ctab9(g: &mut G) -> Vec<String> {
    const NAMES: [&str; 12] = [
        "Unknown",
        "wm",
        "WM",
        "cortex",
        "a",
        "A",
        "x#y",
        "ctx-lh-bankssts",
        "with space",
        "t\tb",
        "a-name-longer-than-thirty-bytes-in-all",
        "",
    ];
    let hex = |b: &[u8]| io_cmd::hexbytes(b);
    let table = |g: &mut G, max: i64| {
        let n = g.int(0, max);
        let mut t = format!(
            "k2,{n},{},{},x",
            [0, 0, 1000, -2, i64::from(i32::MAX) - 1][g.int(0, 4) as usize],
            hex(b"tables/t.txt")
        );
        for i in 0..n {
            if g.one_in(5) {
                continue;
            }
            let c = if g.one_in(3) {
                [1, 2, 3]
            } else {
                [g.int(0, 255), g.int(0, 255), g.int(-1, 256)]
            };
            t += &format!(",{i}/{}", hex(g.pick(&NAMES).as_bytes()));
            let alpha = [255, 0, 100, 300, -5][g.int(0, 4) as usize];
            t += &format!("/{}/{}/{}/{alpha}", c[0], c[1], c[2]);
            for v in [c[0], c[1], c[2], alpha] {
                t += &format!("/{:08x}", (v as f32 / 256.0).to_bits());
            }
            t += &format!("/{}/{}", g.int(-1, 4), g.int(0, 9));
        }
        t
    };
    let file = |g: &mut G| {
        let mut b: Vec<u8> = Vec::new();
        for _ in 0..g.int(0, 12) {
            let n = g.int(0, 9);
            let name = g.pick(&["Unknown", "wm", "a", "A", "x#y", "b"]);
            let mut line = match g.int(0, 11) {
                0 => "# a comment".to_owned(),
                1 => String::new(),
                2 | 3 => format!("#ctTType {n} {name} 1 {n} 3 {n}"),
                4 => ["#ctTType", "#ctTType 2 c 1", "\u{b}\u{c}", "-2 b 1 2 3 0"]
                    [g.int(0, 3) as usize]
                    .to_owned(),
                5 => format!("{n} {} 1 2 3 0", "n".repeat(1010 + g.int(0, 9) as usize)),
                _ => format!(
                    "{n}\t{name}  {} {} 2147483648 {}",
                    g.int(0, 255),
                    n * 9,
                    g.int(0, 255)
                ),
            };
            if g.one_in(4) {
                line += " 3";
            }
            b.extend(line.as_bytes());
            b.extend(if g.one_in(8) { &b"\r\n"[..] } else { b"\n" });
        }
        b
    };
    let mut v = Vec::new();
    for k in 0..90 {
        let t = file(g);
        v.push(match k % 3 {
            0 => format!("crt 0 {}", hex(&t)),
            1 => format!("cra 0 {} 1", hex(&t)),
            _ => format!("cra {} {} {}", g.int(-4, 0), hex(&t), g.pick(&["0", "a"])),
        });
    }
    v.push("cra 0 @missing 1".to_owned());
    v.push("crt 0 @missing".to_owned());
    for seed in [1, 7, -5] {
        for n in [0, 1, 5, 40, 300] {
            v.push(format!("cal 0 {seed} {n}"));
        }
    }
    let lut = b"0 Unknown 0 0 0 0\n2 WM 245 245 245 0\n3 GM 205 62 78 0\n3 GM 1 1 1 1\n258 Head 1 2 3 0\n";
    for home in [hex(lut), "-".to_owned(), "null".to_owned()] {
        for space in ["null", "x31", "x39"] {
            v.push(format!("ctd 0 {home} {} {space}", i64::from(!g.one_in(4))));
        }
    }
    for schema in ["default-jan-2014", "default-jan-2014+head", "other"] {
        v.push(format!(
            "cts 0 7 null {} {} 1 null",
            hex(schema.as_bytes()),
            hex(lut)
        ));
        let mut t = "k2,12400,0,x74,x".to_owned();
        for i in (0..12_400).step_by(31) {
            t += &format!(",{i}/x61/1/2/3/255/00000000/00000000/00000000/3f800000/9/0");
        }
        v.push(format!(
            "cts 0 13 {t} {} null 0 null",
            hex(schema.as_bytes())
        ));
    }
    for k in 0..60 {
        let t = table(g, 9);
        v.push(match k % 6 {
            0 => format!("cun 0 {} {t} {}", g.int(1, 9), g.int(-1, 3)),
            1 => format!("ccr 0 {t} {}", g.int(0, 1)),
            2 => format!("cme 0 {t} {}", table(g, 9)),
            3 => format!("{}cps 0 {t}", if g.one_in(2) { "+gdiag=10000 " } else { "" }),
            _ => {
                let name = hex(g.pick(&NAMES).to_uppercase().as_bytes());
                let i = g.int(-1, 9);
                format!(
                    "cq 0 {t} nv nt iv:{i} he:{i} rgb:{i} cn:{i}:{} ra:{i}:300:7 ni:{name} na:{name} ai:{i} fa:197121 fi:-1 fr:1:2:3 fr:1:2:256 fn:{name} fd",
                    g.int(0, 40)
                )
            }
        });
        v.push(format!("cpw 0 {} -", table(g, 5)));
    }
    v
}

/// A frame of 44 fields with a label and a threshold's bits, the others 0.
fn frame13(label: i64, thresh: u32) -> String {
    let mut f = vec!["0".to_owned(); 44];
    f[19] = label.to_string();
    f[20] = "x6c".to_owned();
    f[22] = "null".to_owned();
    f[23] = format!("{thresh:08x}");
    format!("f{}", f.join(","))
}

/// A volume given with its fields: `types` its voxel types, `warp` whether a morph's fields may
/// come (as displacements in RAS only for the NIfTI writers).
fn vol13(g: &mut G, types: &[i64], warp: &[i64]) -> String {
    let e = [g.int(1, 5), g.int(1, 3), g.int(1, 2), g.int(1, 3)];
    let t = types[g.int(0, types.len() as i64 - 1) as usize];
    let mut v = format!(
        "V{}/{}/{}/{}/{t}/{}/-/{}",
        e[0],
        e[1],
        e[2],
        e[3],
        g.int(0, 255),
        g.pick(&["-", "-", "1:2", "2:1", "0:3"])
    );
    if !g.one_in(4) {
        // an axis permutation with signs, at times any bits
        let bits = |x: f32| format!("{:08x}", x.to_bits());
        let mut f: Vec<String> = (0..3).map(|_| bits(g.int(1, 12) as f32 / 4.0)).collect();
        let first = g.int(0, 2) as usize;
        let turn = if g.one_in(2) { 1 } else { 2 };
        for k in 0..3 {
            for i in 0..3 {
                let one = if g.one_in(2) { 1.0 } else { -1.0 };
                f.push(bits(if (first + turn * k) % 3 == i {
                    one
                } else {
                    0.0
                }));
            }
        }
        for _ in 0..3 {
            f.push(bits(g.int(-300, 300) as f32 / 8.0));
        }
        if g.one_in(6) {
            f[g.int(3, 14) as usize] = format!("{:08x}", fbit(g));
        }
        v.push_str(&format!(" geo:{}", f.join(",")));
    }
    if g.one_in(3) {
        v.push_str(&format!(" ras:{}", g.int(-1, 2)));
    }
    if !g.one_in(3) {
        let d = f64::from(f32::from_bits(fbit(g) & 0x3fff_ffff));
        v.push_str(&format!(
            " scn:{:08x},{:016x},{:08x},{:08x},{:08x}",
            fbit(g),
            d.to_bits(),
            fbit(g),
            fbit(g),
            fbit(g)
        ));
    }
    if g.one_in(2) {
        v.push_str(&format!(" dof:{} fld:{:08x}", g.int(-2, 40), fbit(g)));
    }
    if g.one_in(4) {
        v.push_str(&format!(" ver:{}", [1, 257, 513, -1][g.int(0, 3) as usize]));
    }
    if g.one_in(3) {
        v.push_str(g.pick(&[" xfm:x742e78666d", " xfm:x"]));
    }
    if g.one_in(3) {
        v.push_str(g.pick(&[" ped:x524f57", " ped:x"]));
    }
    for _ in 0..g.int(0, 2) {
        v.push_str(g.pick(&[" cmd:x6d72695f782061", " cmd:x"]));
    }
    if g.one_in(3) {
        let thresh = [0, 0x3400_0000, 0x33ff_ffff, 0x7fc0_0000][g.int(0, 3) as usize];
        v.push_str(&format!(" frm:0:{}", frame13(g.int(0, 2), thresh)));
    }
    if g.one_in(5) {
        v.push_str(&format!(" aal:{}", mtok3(g, 4, 4)));
    }
    if g.one_in(6) {
        v.push_str(&format!(" orv:{}", mtok3(g, 4, 4)));
    }
    if g.one_in(4) {
        let version = [1, 2][g.int(0, 1) as usize];
        v.push_str(&format!(" ctb:{}", ctok(g, version, 3)));
    }
    if g.one_in(5) {
        let f = warp[g.int(0, warp.len() as i64 - 1) as usize];
        v.push_str(&format!(
            " wrp:{f},{},{:016x} ivg:{} avg:{}",
            g.int(1, 3),
            (g.int(-9, 9) as f64 / 8.0).to_bits(),
            gtok(g),
            gtok(g)
        ));
        if g.one_in(2) {
            v.push_str(&format!(" aff:{} lbl:{}", mtok3(g, 4, 4), g.int(0, 99)));
        }
    }
    v
}

/// §84, §88, §90 and §91: MGH and MGZ volumes of every type and field written whole, by frames and
/// from the voxel block, their tags alone, by name (one volume or several) and by type, b-values
/// beside them, refused names and formats.
fn mgh13(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    let types = [0, 0, 1, 3, 3, 4, 10, 7, 2, 9, 6];
    for _ in 0..90 {
        let vol = vol13(g, &types, &[-1, 0, 1, 3]);
        let pre = g.pick(&[
            "",
            "",
            "",
            "+gdiag=10000 ",
            "+env=FS_MGZIO_USEVOXELBUFWRITE=1 ",
        ]);
        let name = io_cmd::hexbytes(
            g.pick(&["w/a.mgz", "w/a.mgh", "w/a.mgh.gz", "w/a.b", "w/m/a.mgz"])
                .as_bytes(),
        );
        let frame = [-1, -1, -1, 0, 1, 7][g.int(0, 5) as usize];
        v.push(format!("{pre}mgw {frame} {} {name} - {vol}", g.int(-1, 3)));
    }
    for _ in 0..40 {
        let vol = vol13(g, &[0, 3], &[-1, 0, 3]);
        let pre = g.pick(&["", "", "+gdiag=10000 "]);
        v.push(format!("{pre}mtw {} {} {vol}", g.int(0, 1), g.int(0, 1)));
    }
    let vol11 = |g: &mut G| {
        format!(
            "V{}/{}/{}/{}/{}/{}/{}/{}",
            g.int(1, 4),
            g.int(1, 3),
            g.int(1, 2),
            g.int(1, 3),
            [0, 1, 3, 4][g.int(0, 3) as usize],
            g.int(0, 255),
            g.pick(&["-", "-", "x5f6531", "x"]),
            g.pick(&["-", "1:2", "2:1", "3:2"])
        )
    };
    for _ in 0..50 {
        let name = g.pick(&[
            "w/a.mgz",
            "w/a.mgh",
            "w/a.gz.x.mgz",
            "w/a.nii",
            "w/a.nii.gz",
            "w/a.ima",
            "w/a.xyz",
            "w/a.m3z",
            "w/m/a.mgh",
        ]);
        let name = io_cmd::hexbytes(name.as_bytes());
        let one = vol11(g);
        v.push(match g.int(0, 3) {
            0 => format!("mwr 0 {} {name} - {one}", g.int(-1, 2)),
            1 => format!("mwr 1 -1 {name} - {one} {}", vol11(g)),
            2 => format!("mwf {} {name} - {one}", g.int(0, 2)),
            _ => {
                let t = [3, 24, 20, 6, 11, 25, 99, 29, 31, 21][g.int(0, 9) as usize];
                let one = if t == 21 { "V1/1/2/1/0/1/-/-" } else { &one };
                format!("mwt {t} {} {name} - {one}", g.int(-1, 5))
            }
        });
    }
    v
}

/// §93 and §95: NIfTI files and pairs written: every type, orientation, tag of the extension and
/// name.
fn nii14(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    let types = [0, 1, 2, 3, 3, 4, 7, 10, 9];
    for _ in 0..110 {
        let mut vol = vol13(g, &types, &[3]);
        if vol.contains(" wrp:3") && g.one_in(2) {
            vol.push_str(" itn:3");
        }
        let pair = g.one_in(3);
        let name = if pair {
            g.pick(&["w/a.img", "w/a.hdr", "w/a", "w/a.img.gz", "w/m/a.img"])
        } else {
            g.pick(&["w/a.nii", "w/a.nii.gz", "w/az", "w/m/a.nii"])
        };
        let pre = if pair {
            ""
        } else {
            g.pick(&["", "", "+gdiag=10000 "])
        };
        v.push(format!(
            "{pre}mwx {} {} {} - {vol}",
            if pair { 20 } else { 24 },
            [-1, -1, 0, 2, 5, 65539][g.int(0, 5) as usize],
            io_cmd::hexbytes(name.as_bytes())
        ));
    }
    v
}

/// §97 and §98: NIfTI files and pairs read: every data type in both byte orders, scaled and not,
/// the forms, the units, the extension, odd headers and cut files.
fn nii15(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..200 {
        let big = g.one_in(5);
        let pair = g.one_in(3);
        let d0 = [3, 3, 4, 4, 5, 2, 7, 0][g.int(0, 7) as usize];
        let d0 = if pair && d0 == 5 { 4 } else { d0 };
        let e = [g.int(1, 4), g.int(1, 3), g.int(1, 3)];
        let nf = if d0 >= 4 { g.int(1, 3) } else { 1 };
        let (dt, size) = [
            (2, 1),
            (4, 2),
            (8, 4),
            (16, 4),
            (16, 4),
            (64, 8),
            (512, 2),
            (768, 4),
            (256, 1),
            (32, 8),
            (128, 3),
            (0, 0),
        ][g.int(0, 11) as usize];
        let mut h = [0u8; 348];
        // `n` bytes of a number in the file's order
        let mut put = |at: usize, x: u64, n: usize| {
            let b = x.to_le_bytes();
            for k in 0..n {
                h[at + k] = if big { b[n - 1 - k] } else { b[k] };
            }
        };
        let f = |x: f32| u64::from(x.to_bits());
        put(0, 348, 4);
        for (k, d) in [d0, e[0], e[1], e[2], nf, 1, 1, 1].iter().enumerate() {
            put(40 + 2 * k, *d as u64, 2);
        }
        if g.one_in(12) {
            put(68, 1006, 2);
        }
        put(70, dt, 2);
        put(72, 8 * size as u64, 2);
        put(76, f([1.0, -1.0][g.int(0, 1) as usize]), 4);
        for k in 1..4 {
            put(76 + 4 * k, f(g.int(1, 12) as f32 / 4.0), 4);
        }
        put(92, f(g.int(0, 8) as f32 / 4.0), 4);
        let (slope, inter) =
            [(0.0, 0.0), (0.0, 5.0), (1.0, 0.0), (0.5, -10.0), (1.0, 3.0)][g.int(0, 4) as usize];
        put(112, f(slope), 4);
        put(116, f(inter), 4);
        put(252, g.int(0, 1) as u64, 2);
        put(254, g.int(0, 1) as u64, 2);
        let q = [
            [0.0, 0.0, 0.0],
            [0.6, 0.0, 0.0],
            [0.5, 0.5, 0.5],
            [0.0, 0.0, 1.0],
        ][g.int(0, 3) as usize];
        for (k, x) in q.iter().enumerate() {
            put(256 + 4 * k, f(*x), 4);
            put(268 + 4 * k, f(g.int(-300, 300) as f32 / 8.0), 4);
        }
        for k in 0..12 {
            let x = if k % 5 == 0 || k % 4 == 3 {
                g.int(1, 80) as f32 / 8.0
            } else {
                0.0
            };
            put(280 + 4 * k, f(x), 4);
        }
        h[123] = [10, 10, 10, 0, 1, 3, 27, 4][g.int(0, 7) as usize];
        h[344..348].copy_from_slice(if pair { b"ni1\0" } else { b"n+1\0" });
        // the extension: none, FreeSurfer's with some tags, another program's
        let mut ext = Vec::new();
        if !pair {
            ext.extend_from_slice(&[u8::from(!g.one_in(3)), 0, 0, 0]);
            if ext[0] == 1 {
                let int = |x: i32| {
                    if big {
                        x.to_be_bytes()
                    } else {
                        x.to_le_bytes()
                    }
                };
                if g.one_in(4) {
                    ext.extend(int(24));
                    ext.extend(int(6));
                    ext.extend([b'c'; 16]);
                }
                let mut t = vec![b'>', 0, g.int(0, 3) as u8, 1];
                let tag = |t: &mut Vec<u8>, n: i32, b: &[u8]| {
                    t.extend(n.to_be_bytes());
                    t.extend((b.len() as i64).to_be_bytes());
                    t.extend_from_slice(b);
                };
                if g.one_in(2) {
                    tag(&mut t, 7, &(g.int(0, 9) as i32).to_be_bytes());
                }
                if g.one_in(2) {
                    let b: Vec<u8> = (0..12).flat_map(|k| (k as f32).to_be_bytes()).collect();
                    tag(&mut t, 8, &b);
                }
                if g.one_in(2) {
                    tag(&mut t, 3, b"cmd x\0");
                }
                tag(&mut t, -1, b"*");
                while (t.len() + 8) % 16 != 0 {
                    t.push(0);
                }
                ext.extend(int(t.len() as i32 + 8));
                ext.extend(int(14));
                ext.extend(t);
            }
        }
        let mut put = |at: usize, x: u64, n: usize| {
            let b = x.to_le_bytes();
            for k in 0..n {
                h[at + k] = if big { b[n - 1 - k] } else { b[k] };
            }
        };
        put(108, f((348 + ext.len()) as f32), 4);
        let n = (e[0] * e[1] * e[2] * nf) as usize;
        let mut data = Vec::new();
        for _ in 0..n {
            let b: Vec<u8> = match dt {
                16 => (g.int(-300, 300) as f32 / 8.0).to_le_bytes().to_vec(),
                32 => [fbit(g), fbit(g)]
                    .iter()
                    .flat_map(|x| x.to_le_bytes())
                    .collect(),
                64 => (g.int(-900, 900) as f64 / 7.0).to_le_bytes().to_vec(),
                _ => (0..size).map(|_| g.int(0, 255) as u8).collect(),
            };
            if big && dt == 32 {
                data.extend(b[..4].iter().rev().chain(b[4..].iter().rev()));
            } else if big {
                data.extend(b.iter().rev());
            } else {
                data.extend(b);
            }
        }
        let cut = g.one_in(12) && !data.is_empty();
        if cut {
            data.truncate(data.len() / 2);
        }
        let pre = g.pick(&["", "", "", "+gdiag=10000 ", "+env=FS_SKIP_TAGS=1 "]);
        let read = if g.one_in(5) { "mrh" } else { "mrd" };
        if pair {
            let files = format!(
                "{},{}",
                case_file("w/a.hdr", &h, false, 0),
                case_file("w/a.img", &data, false, 0)
            );
            let name = io_cmd::hexbytes(g.pick(&["w/a.img", "w/a.hdr", "w/a"]).as_bytes());
            v.push(format!("{pre}{read} 20 1 {name} {files}"));
            continue;
        }
        let gz = g.one_in(2);
        let file = if gz { "w/a.nii.gz" } else { "w/a.nii" };
        let whole = [&h[..], &ext, &data].concat();
        let name = format!("{file}{}", g.pick(&["", "", "", "#0", "@nii"]));
        v.push(format!(
            "{pre}{read} -1 1 {} {}",
            io_cmd::hexbytes(name.as_bytes()),
            case_file(file, &whole, gz, 0)
        ));
    }
    v
}

/// §101 and §102: ANALYZE pairs and SPM series of every data type in both byte orders, with orientation codes,
/// `.mat` files, scale factors and voxel offsets, read; volumes written as pairs, series and 4D pairs.
fn ana16(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    for _ in 0..120 {
        let big = g.one_in(3);
        let (code, size) = [
            (2, 1),
            (4, 2),
            (512, 2),
            (8, 4),
            (768, 4),
            (16, 4),
            (64, 8),
            (32, 8),
        ][g.int(0, 7) as usize];
        let e = [g.int(1, 4), g.int(1, 3), g.int(1, 3), g.int(1, 2)];
        let mut h = vec![0u8; 348];
        let mut put = |at: usize, b: &[u8]| {
            for (k, x) in b.iter().enumerate() {
                h[at + if big { b.len() - 1 - k } else { k }] = *x;
            }
        };
        put(0, &348i32.to_le_bytes());
        for (i, n) in [4, e[0], e[1], e[2], e[3]].into_iter().enumerate() {
            put(40 + 2 * i, &(n as i16).to_le_bytes());
        }
        put(70, &(code as i16).to_le_bytes());
        let offset = [0.0f32, 0.0, 0.0, 4.0, -2.0, 1e10, f32::NAN][g.int(0, 6) as usize];
        put(108, &offset.to_bits().to_le_bytes());
        let scale = [1.0f32, 0.0, 0.5, -3.0][g.int(0, 3) as usize];
        put(112, &scale.to_bits().to_le_bytes());
        for i in 1..5 {
            put(
                76 + 4 * i,
                &(g.int(-8, 24) as f32 / 8.0).to_bits().to_le_bytes(),
            );
        }
        h[252] = [0, 1, 2, 3, 4, 5, 255, 6][g.int(0, 7) as usize];
        let count = (e[0] * e[1] * e[2]) as usize;
        let mut data: Vec<u8> = Vec::new();
        for _ in 0..count * e[3] as usize {
            let b: Vec<u8> = match code {
                16 => (g.int(-300, 300) as f32 / 8.0).to_le_bytes().to_vec(),
                64 => (g.int(-900, 900) as f64 / 7.0).to_le_bytes().to_vec(),
                _ => (0..size).map(|_| g.int(0, 255) as u8).collect(),
            };
            if big {
                data.extend(b.iter().rev());
            } else {
                data.extend(b);
            }
        }
        if g.one_in(8) {
            data.truncate(data.len() / 2);
        }
        let read = if g.one_in(5) { "mrh" } else { "mrd" };
        let series = g.one_in(3);
        let (stem, pre) = if series {
            let first = g.pick(&["", "+env=SPM_START_FRAME=1 "]);
            ("w/a001", format!("+zpi=3 {first}"))
        } else {
            ("w/a", g.pick(&["", "", "+gdiag=10000 "]).to_owned())
        };
        let mut files = vec![
            case_file(&format!("{stem}.hdr"), &h, false, 0),
            case_file(&format!("{stem}.img"), &data, false, 0),
        ];
        if series && g.one_in(2) {
            files.push(case_file("w/a002.img", &data, false, 0));
        }
        if g.one_in(3) {
            // a version 4 file of one 4 x 4 matrix
            let mut m = Vec::new();
            for n in [0i32, 4, 4, 0, 2] {
                m.extend(n.to_le_bytes());
            }
            m.extend(b"M\0");
            for _ in 0..16 {
                m.extend((g.int(-16, 16) as f64 / 4.0).to_le_bytes());
            }
            files.push(case_file(&format!("{stem}.mat"), &m, false, 0));
        }
        let name = if series { "w/a" } else { "w/a.img" };
        v.push(format!(
            "{pre}{read} 2 1 {} {}",
            io_cmd::hexbytes(name.as_bytes()),
            files.join(",")
        ));
    }
    let types = [0, 1, 2, 3, 3, 4, 7, 10];
    for _ in 0..70 {
        let vol = vol13(g, &types, &[1, 2]);
        let name = g.pick(&["w/o.img", "w/o.img", "w/o", "w/o.dat", "w/m/o.img"]);
        v.push(format!(
            "+zpo={} mwx {} -1 {} - {vol}",
            g.int(-1, 4),
            [2, 16][g.int(0, 1) as usize],
            io_cmd::hexbytes(name.as_bytes())
        ));
    }
    v
}

/// The lines that other seeds of the open loop showed (its `ioseeds`).
fn other_seeds(_: &mut G) -> Vec<String> {
    include_str!("../../../validation/investigations/freesurfer-io-probe/seed_lines.txt")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// §104 and §105: COR folders and bshort and bfloat volumes, with and without their geometry files, read and
/// written.
fn cor19(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    let eighth = |g: &mut G| g.int(-64, 64) as f64 / 8.0;
    for _ in 0..60 {
        let (w, h, n, first) = (g.int(1, 4), g.int(1, 3), g.int(1, 3), g.int(-1, 2));
        let mut lines = vec![
            format!("imnr0 {first}"),
            format!("imnr1 {}", first + n - 1),
            "ptype 2".to_owned(),
            format!("x {w}"),
            format!("y {h}"),
            format!("fov {}", eighth(g)),
            "thick 0.001".to_owned(),
            format!("psiz {}", g.pick(&["0.001", "0.002"])),
            "locatn 0".to_owned(),
        ];
        for k in [
            "strtx", "endx", "strty", "endy", "strtz", "endz", "tr", "te", "ti",
        ] {
            lines.push(format!("{k} {}", eighth(g)));
        }
        lines.push(
            g.pick(&["flip angle 30", "flip 7", "flip_angle 90.5"])
                .to_owned(),
        );
        if !g.one_in(4) {
            lines.push(format!("ras_good_flag {}", g.int(0, 1)));
            for k in ["x_ras", "y_ras", "z_ras", "c_ras"] {
                lines.push(format!("{k} {} {} {}", eighth(g), eighth(g), eighth(g)));
            }
        }
        if g.one_in(5) {
            let k = g.int(0, lines.len() as i64 - 1) as usize;
            lines.remove(k);
        }
        let mut files = vec![dent("w/c")];
        let info = lines.join("\n") + "\n";
        files.push(case_file("w/c/COR-.info", info.as_bytes(), false, 0));
        for k in 0..n {
            let len = if g.one_in(12) { 0 } else { w * h };
            let b: Vec<u8> = (0..len).map(|_| g.int(0, 255) as u8).collect();
            files.push(case_file(
                &format!("w/c/COR-{:03}", first + k),
                &b,
                false,
                0,
            ));
        }
        let name = g.pick(&["w/c", "w/c/", "w/c/COR-001"]);
        let read = if g.one_in(4) { "mrh" } else { "mrd" };
        let pre = g.pick(&["", "", "+gdiag=10000040 "]);
        v.push(format!(
            "{pre}{read} -1 1 {} {}",
            io_cmd::hexbytes(name.as_bytes()),
            files.join(",")
        ));
    }
    for _ in 0..60 {
        let float = g.one_in(2);
        let ext = if float { "bfloat" } else { "bshort" };
        let (w, h, n, nf) = (g.int(1, 3), g.int(1, 3), g.int(1, 3), g.int(1, 2));
        let little = g.int(0, 1);
        let mut files = Vec::new();
        for k in 0..n {
            let head = format!("{h} {w} {nf} {little}\n");
            files.push(case_file(
                &format!("w/b_{k:03}.hdr"),
                head.as_bytes(),
                false,
                0,
            ));
            let mut b = Vec::new();
            for _ in 0..w * h * nf {
                let x = if float {
                    (g.int(-900, 900) as f32 / 16.0).to_le_bytes().to_vec()
                } else {
                    (g.int(-9000, 9000) as i16).to_le_bytes().to_vec()
                };
                if little == 1 {
                    b.extend(x);
                } else {
                    b.extend(x.iter().rev());
                }
            }
            if g.one_in(15) {
                b.pop();
            }
            files.push(case_file(&format!("w/b_{k:03}.{ext}"), &b, false, 0));
        }
        if g.one_in(2) {
            let mut t = format!(
                "  cols: {w}\nrows: {h}\n nslices: {n}\nslice_thick: 2.5\nimage_tr: 1.5\nflip_angle: 9\n"
            );
            for c in ["top_left", "top_right", "bottom_right", "normal"] {
                for k in ["r", "a", "s"] {
                    t += &format!("{c}_{k}: {}\n", eighth(g));
                }
            }
            t += g.pick(&["", "image_te: 0.5", "other: 1\n"]);
            files.push(case_file("w/b.bhdr", t.as_bytes(), false, 0));
        }
        let name = g
            .pick(&["w/b_000.EXT", "w/b.EXT", "w/b.bhdr", "w/b_001.EXT"])
            .replace("EXT", ext);
        let read = if g.one_in(4) { "mrh" } else { "mrd" };
        v.push(format!(
            "{read} -1 1 {} {}",
            io_cmd::hexbytes(name.as_bytes()),
            files.join(",")
        ));
    }
    for _ in 0..60 {
        let (kind, name) = [
            (0, "w/c"),
            (0, "w/m/c"),
            (8, "w/o_000.bshort"),
            (8, "w/o.bshort"),
            (9, "w/o_000.bfloat"),
            (9, "w/o_001"),
            (23, "w/o.bhdr"),
        ][g.int(0, 6) as usize];
        let types: &[i64] = if kind == 0 {
            &[0, 0, 0, 3]
        } else {
            &[0, 1, 3, 4, 4, 10]
        };
        let vol = vol13(g, types, &[1, 1, 2]);
        let pre = g.pick(&["", "", "+env=BFILE_LITTLE_ENDIAN=1 "]);
        v.push(format!(
            "{pre}mwx {kind} -1 {} - {vol}",
            io_cmd::hexbytes(name.as_bytes())
        ));
    }
    v
}

/// §142: GCA morphs with their tags, plain and compressed, some cut, and MGH warp volumes of each format: the
/// displacements and the nodes' fields.
fn morph33(g: &mut G) -> Vec<String> {
    let mut v = Vec::new();
    let be = |n: i64| (n as i32).to_be_bytes();
    let geometry = |g: &mut G, b: &mut Vec<u8>, e: [i64; 3]| {
        b.extend(be(1));
        for n in e {
            b.extend(be(n));
        }
        for s in [1.0f32, 1.5, 0.5] {
            b.extend(s.to_be_bytes());
        }
        let turned = g.one_in(2);
        let cos: [f32; 9] = if turned {
            [-1., 0., 0., 0., 0., -1., 0., 1., 0.]
        } else {
            [0.6, 0.8, 0., -0.8, 0.6, 0., 0., 0., 1.]
        };
        for c in cos {
            b.extend(c.to_be_bytes());
        }
        for _ in 0..3 {
            b.extend((g.int(-40, 40) as f32 / 4.0).to_be_bytes());
        }
    };
    for _ in 0..90 {
        let e = [g.int(1, 5), g.int(1, 4), g.int(1, 4)];
        let mut b = 1.0f32.to_be_bytes().to_vec();
        for n in [e[0], e[1], e[2], g.int(1, 3)] {
            b.extend(be(n));
        }
        b.extend(20.0f32.to_be_bytes());
        for x in 0..e[0] {
            for y in 0..e[1] {
                for z in 0..e[2] {
                    let nowhere = g.one_in(12);
                    for k in 0..6 {
                        let own = [x, y, z][k % 3] as f32 * 2.0 + 1.0;
                        let moved = if k > 2 {
                            g.int(-12, 12) as f32 / 8.0
                        } else {
                            0.0
                        };
                        let v = if nowhere { 0.0 } else { own + moved };
                        b.extend(v.to_be_bytes());
                    }
                    for n in [x, y, z] {
                        b.extend(be(n));
                    }
                }
            }
        }
        if g.one_in(2) {
            b.extend(be(12));
            for _ in 0..e[0] * e[1] * e[2] {
                b.extend(be([0, 2, 17, 41, 53][g.int(0, 4) as usize]));
            }
        }
        if g.one_in(2) {
            b.extend(be(10));
            for _ in 0..2 {
                let size = [g.int(2, 9), g.int(2, 9), g.int(2, 9)];
                geometry(g, &mut b, size);
                b.extend([0u8; 512]);
            }
            b.extend(be(11));
            b.extend(be(g.int(1, 2)));
        }
        let gz = g.one_in(2);
        if g.one_in(12) {
            b.truncate(b.len() - g.int(1, 40) as usize);
        }
        let file = if gz { "w/a.m3z" } else { "w/a.m3d" };
        let fields = [
            -1, -1, -1, 0, 3, 4, 10, 14, 16, 17, 18, 19, 20, 21, 22, 23, 24, 12,
        ];
        let f = fields[g.int(0, fields.len() as i64 - 1) as usize];
        let name = if f < 0 {
            file.to_owned()
        } else {
            format!("{file}#{f}")
        };
        let pre = g.pick(&["", "", "", "+env=SHOW_NEG=1 ", "+gdiag=10000040 "]);
        v.push(format!(
            "{pre}mrd -1 1 {} {}",
            io_cmd::hexbytes(name.as_bytes()),
            case_file(file, &b, gz, 0)
        ));
    }
    v
}

/// Labels, control points, annotation tables, point sets, registration files and a label's coordinates
/// (parts 10 to 12).
fn lab10(g: &mut G) -> Vec<String> {
    let hex = |b: &[u8]| io_cmd::hexbytes(b);
    fn real(g: &mut G) -> f64 {
        match g.int(0, 9) {
            0 => 0.0,
            1 => -0.0,
            2 => 0.5 / 1024.0,
            3 => 1e10,
            _ => g.int(-4096, 4096) as f64 / 64.0,
        }
    }
    let fb = |v: f64| format!("{:08x}", (v as f32).to_bits());
    let db = |v: f64| format!("{:016x}", v.to_bits());
    let label = |g: &mut G, max: i64, coords: i64| {
        let n = g.int(0, max);
        let mut t = format!(
            "L{n},{},{coords},{},{},{},{},-",
            g.int(0, n),
            hex(b"w/n.label"),
            if g.one_in(3) { "x62657274" } else { "x" },
            hex(g.pick(&["TkReg", "", "scanner", "voxel", "a b"]).as_bytes()),
            db(1.5)
        );
        for _ in 0..n {
            let near = |g: &mut G| fb(g.int(-1, 1) as f64 + g.int(0, 3) as f64 / 16_777_216.0);
            let (x, y, z) = if g.one_in(2) {
                (near(g), near(g), near(g))
            } else {
                (fb(real(g)), fb(real(g)), fb(real(g)))
            };
            t += &format!(
                ",{}/{x}/{y}/{z}/{}/0/-1/{}/{}",
                g.int(-2, 6),
                g.int(0, 9),
                i64::from(g.one_in(5)),
                fb(real(g))
            );
        }
        t
    };
    // LIA, RAS and an oblique geometry
    let volume = |g: &mut G| {
        let v = [
            [1., 1., 1., -1., 0., 0., 0., 0., -1., 0., 1., 0., 0., 0., 0.],
            [
                2., 0.5, 1.5, 1., 0., 0., 0., 1., 0., 0., 0., 1., 1.5, -2., 10.,
            ],
            [
                1., 2., 1., 0.6, 0.8, 0., -0.8, 0.6, 0., 0., 0., 1., 3., 0., -7.,
            ],
        ][g.int(0, 2) as usize];
        v.map(fb).join(" ")
    };
    let text = |g: &mut G| {
        let n = g.int(0, 6);
        let first = g.pick(&[
            "#!ascii label  , from subject  vox2ras=TkReg",
            "#!ascii label a , from subject b vox2ras=scanner",
            "vox2ras=voxel",
            "scanner",
            "",
        ]);
        let mut b = format!("{first}\n{}\n", if g.one_in(4) { g.int(0, 8) } else { n });
        for i in 0..n {
            if g.one_in(6) {
                b += "\n  # between\n";
            }
            b += &i.to_string();
            for k in 0..4 {
                let v = real(g);
                b += &match g.int(0, 7) {
                    0 => format!("\t{v:e}"),
                    1 if k == 3 || g.one_in(9) => format!(" {v}#"),
                    2 => " 0x1.8p1".to_owned(),
                    _ => format!("  {v:.3}"),
                };
            }
            b += g.pick(&["\n", "\n", "\r\n", " 7\n", "# after\n"]);
        }
        b.into_bytes()
    };
    let put = |name: &str, b: &[u8]| fent(name, b.len(), &[(0, b.to_vec())]);
    let mut v = Vec::new();
    for _ in 0..40 {
        let t = text(g);
        v.push(format!(
            "lrd null {} null {}",
            hex(b"w/a.label"),
            put("w/a.label", &t)
        ));
    }
    v.push(format!("lrd null {} null -", hex(b"w/missing")));
    v.push("lrd x62657274 x61 null -".to_owned());
    for _ in 0..15 {
        let a = label(g, 12, 1);
        let to = g.pick(&["w/o", "w/o.LABEL", "w/o.label.label", "w/m/o", "lh.x"]);
        v.push(format!(
            "lwr {a} {} {} -",
            hex(to.as_bytes()),
            ["null", "x77"][g.int(0, 1) as usize]
        ));
        v.push(format!("+gdiag=40 ldu {}", label(g, 20, 1)));
        v.push(format!("lhv {} -2 0 3 9", label(g, 9, 1)));
        let (a, b) = (label(g, 9, 2), label(g, 12, 1));
        v.push(format!(
            "lcp {a} {} {}",
            if g.one_in(3) { "null" } else { &b },
            ["null", "x77"][g.int(0, 1) as usize]
        ));
        v.push(format!(
            "lre {} {}",
            if g.one_in(4) { "null" } else { &a },
            g.int(0, 14)
        ));
    }
    v.push("lal -1 null x61 null".to_owned());
    v.push("lal 3 x62657274 x61 x77".to_owned());
    for _ in 0..40 {
        let system = [0, 1, 2, 3, 3, 7][g.int(0, 5) as usize];
        let a = label(g, 6, system);
        let f = g.pick(&["s", "t", "v", "x"]);
        let e = [g.int(1, 9), g.int(1, 9), g.int(1, 9)];
        v.push(format!(
            "lcv {f} {a} same null {} {} {} 0 {} null",
            e[0],
            e[1],
            e[2],
            volume(g)
        ));
    }
    let points = |g: &mut G| {
        let n = g.int(1, 4);
        let one = |g: &mut G| [real(g), real(g), real(g)].map(db).join("/");
        let all: Vec<String> = (0..n).map(|_| one(g)).collect();
        (n, format!("p{}", all.join(";")))
    };
    for _ in 0..12 {
        let (n, p) = points(g);
        v.push(format!("cwr {p} {n} {} {} -", g.int(0, 2), hex(b"w/c.dat")));
        let mut t = String::new();
        for _ in 0..g.int(0, 5) {
            t += &match g.int(0, 4) {
                0 => "useRealRAS 1\n".to_owned(),
                1 => "info\nnumpoints 9 # x\n".to_owned(),
                _ => format!("{} {:.4} {:e}\n", real(g), real(g), real(g)),
            };
        }
        v.push(format!(
            "+gdiag=40 crd {} {}",
            hex(b"w/c.dat"),
            put("w/c.dat", t.as_bytes())
        ));
        let (n, p) = points(g);
        v.push(format!(
            "cfp 4 5 3 {} 9 {} {} {n} {} {p}",
            [0, 1, 3, 4][g.int(0, 3) as usize],
            volume(g),
            [0, 7, 300, -5][g.int(0, 3) as usize],
            g.int(0, 1)
        ));
    }
    let table = b"0 Unknown 0 0 0 0\n\n4 b.c 255 0 255 0\n# no\n5 d 1 2\nx\n6 e 25 5 25 0\n";
    for home in [
        "null",
        "-",
        &format!("h{}", hex(table)),
        &format!("c{}", hex(table)),
    ] {
        v.push(format!(
            "atr {home} null ai:16711935 rd ia:5 in:6 an:1639705 an:3 pt pc sc:null rn:{}",
            hex(b"other.txt")
        ));
    }
    for _ in 0..12 {
        let mut t = "pss".to_owned();
        for _ in 0..g.int(1, 6) {
            let q = [real(g), real(g), real(g), real(g)].map(db).join(":");
            t += &match g.int(0, 3) {
                0 => format!(" ad:{q}"),
                1 => format!(" st:{}:{q}", g.int(-1, 3)),
                _ => format!(
                    " ap:{q}:{}:{}:{}",
                    g.int(0, 12_000),
                    g.int(0, 2),
                    hex(g.pick(&["", "a", "a name of more than ten"]).as_bytes())
                ),
            };
        }
        t += &format!(
            " zc:{} zi:{} np gt:0 gt:9 pr pc sv: sc: wc: wt::{}",
            g.int(0, 1),
            g.int(0, 1),
            hex(b"r.lta")
        );
        t += &format!(" wt:{}:x rm:0 np", hex(b"w/m/o"));
        v.push(t);
    }
    for t in [
        "{\"vox2ras\": \"v\", \"points\": [{\"legacy_stat\": 1, \"coordinates\": {\"x\": 1.5, \"y\": -2, \"z\": 4.9e-324}}]} rest",
        "{\"vox2ras\": \"v\", \"points\": {\"b\": {\"legacy_stat\": 18446744073709551616, \"coordinates\": {\"x\": 0, \"y\": 0, \"z\": 0}}}}",
        "{\"points\": 3}",
        "{\"vox2ras\": \"v\", \"points\": [3]}",
        "{\"vox2ras\": \"v\", \"points\": [{}]}",
        "[1, 2",
        "",
    ] {
        v.push(format!(
            "lps {} {}",
            hex(b"w/p.json"),
            put("w/p.json", t.as_bytes())
        ));
    }
    v.push(format!("lps {} -", hex(b"w/missing")));
    let matrix = |g: &mut G| {
        let m: Vec<String> = (0..16).map(|_| fb(real(g))).collect();
        format!("m4/4/{}", m.join("/"))
    };
    for k in 0..12 {
        let m = matrix(g);
        let three = [real(g), real(g), real(g)].map(fb).join(" ");
        let subject = if g.one_in(4) { "null" } else { "x62657274" };
        v.push(format!("rpr {subject} {three} {m} {}", k % 4));
        v.push(format!(
            "rwr {} {subject} {three} {m} {} -",
            hex(b"w/r.dat"),
            k % 3
        ));
        v.push(format!(
            "rwx {} {m} {} -",
            hex(b"w/r.xfm"),
            ["null", "x6120"][k % 2]
        ));
        let mut t = String::new();
        for line in ["MNI Transform File", "%made", "", "Linear_Transform ="] {
            t += if g.one_in(9) { "  " } else { "" };
            t += line;
            t += "\n";
        }
        for _ in 0..12 {
            t += &format!("{} ", real(g));
            t += if g.one_in(3) { "\n" } else { "" };
        }
        v.push(format!(
            "rrx {} {} {}",
            hex(b"w/r.xfm"),
            k % 2,
            put("w/r.xfm", t.as_bytes())
        ));
        let d = format!(
            "bert\n1\n2\n0.15\n{}tkregister\n",
            "1 0.5 0 2\n".repeat(if k == 3 { 3 } else { 4 })
        );
        v.push(format!(
            "rrm {} {}",
            hex(b"w/r.dat"),
            put("w/r.dat", d.as_bytes())
        ));
    }
    v
}

/// Parts 30 and 31: volumes read whole (patterns, frames, several in one process) with voxels that are not finite,
/// the same removed from volumes in memory, the conformed-size checks, command lines, the labels' names.
/// §119: a surface's value files read by name: whole, cut, of two values a vertex, the older format, no vertex.
fn values24(g: &mut G) -> Vec<String> {
    let name = |n: &str| io_cmd::hexbytes(n.as_bytes());
    let file = |v: &[f32], n: i32, each: i32| {
        let mut b = vec![0xff, 0xff, 0xff];
        for k in [n, 9, each] {
            b.extend(k.to_be_bytes());
        }
        b.extend(v.iter().flat_map(|x| x.to_be_bytes()));
        b
    };
    let v: Vec<f32> = (0..12).map(|_| g.int(-96, 96) as f32 / 32.0).collect();
    let good = file(&v, 12, 1);
    let mut l = Vec::new();
    for b in [
        good.clone(),
        file(&[], 0, 1),
        file(&v, 12, 2),
        file(&v, 14, 1),
        file(&v, -3, 1),
        file(&[1.0, f32::NAN, f32::INFINITY, -0.0], 4, 1),
        good[..good.len() - 2].to_vec(),
        vec![0, 0, 5, 0, 0, 2, 0, 100, 1, 44],
    ] {
        for c in ["mrd -1", "mrh 25"] {
            let f = case_file("w/lh.thickness", &b, false, 0);
            l.push(format!("{c} 1 {} {f}", name("w/lh.thickness")));
        }
    }
    for s in ["@curv", "#0", "#1"] {
        let f = case_file("w/lh.area", &good, false, 0);
        l.push(format!("mrd -1 1 {} {f}", name(&format!("w/lh.area{s}"))));
    }
    l
}

/// §138, §140, §160: a volume's axes and dimensions reordered, a label's overlap with another removed.
fn dims32(g: &mut G) -> Vec<String> {
    let mut l = Vec::new();
    for _ in 0..24 {
        let e = [g.int(1, 5), g.int(1, 4), g.int(1, 3)];
        let kind = g.pick(&["0", "1", "3", "4", "10"]);
        let v = format!("R{}/{}/{}/{}/{kind}", e[0], e[1], e[2], g.int(1, 2));
        let mut o = [1i64, 2, 3];
        for i in 0..2 {
            o.swap(i, g.int(i as i64, 2) as usize);
        }
        let o = o.map(|k| if g.one_in(2) { -k } else { k });
        l.push(format!(
            "reo {} {} {} {} {v} null",
            g.int(0, 1),
            o[0],
            o[1],
            o[2]
        ));
        let mut o = [1i64, 2, 3, 4];
        for i in 0..3 {
            o.swap(i, g.int(i as i64, 3) as usize);
        }
        if g.one_in(8) {
            o[0] = o[1];
        }
        l.push(format!("ro4 {} {} {} {} {v}", o[0], o[1], o[2], o[3]));
    }
    for o in ["1 1 3", "0 0 0", "99577 2147399842 2147467883", "1 2 3"] {
        l.push(format!("reo 0 {o} R2/3/4/1/3 R3/2/4/1/3"));
        l.push(format!("reo 0 {o} R2/3/4/1/3 R2/3/4/1/1"));
    }
    l
}

/// §144, §150, §154, §158: linear transforms read by name and used in every way there is.
fn trans34(g: &mut G) -> Vec<String> {
    let name = |n: &str| io_cmd::hexbytes(n.as_bytes());
    let block = |g: &mut G, valid: i64, own: &str| {
        let e = g.pick(&["4 5 3", "3 3 3", "6 2 4"]);
        let turn = g.pick(&[
            "xras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0",
            "xras   = 1 0 0\nyras   = 0 1 0\nzras   = 0 0 1",
        ]);
        format!(
            "valid = {valid}\nfilename = {own}\nvolume = {e}\nvoxelsize = {} 1 1.5\n{turn}\ncras   = {} 0.5 -2\n",
            g.pick(&["1", "2", "0.75"]),
            g.int(-3, 3)
        )
    };
    let mut l = Vec::new();
    for i in 0..48 {
        let kind = g.pick(&["0", "0", "1", "1", "2", "14", "21"]);
        let valid = i64::from(!g.one_in(8));
        let mut rows = String::new();
        for r in 0..3 {
            for c in 0..4 {
                let v = if c == 3 {
                    g.int(-8, 8) as f64 / 4.0
                } else {
                    f64::from(u8::from(r == c)) + g.int(-4, 4) as f64 / 32.0
                };
                rows += &format!("{v} ");
            }
            rows += "\n";
        }
        let (a, b) = (block(g, valid, "a.mgz"), block(g, valid, "b.mgz"));
        let text = format!(
            "type      = {kind}\nnxforms   = 1\nmean      = 1 2 3\nsigma     = 10000\n1 4 4\n{rows}0 0 0 1\nsrc volume info\n{a}dst volume info\n{b}subject bert\nfscale 0.15\n"
        );
        let f = case_file("w/t.lta", text.as_bytes(), false, 0);
        let at = format!("{},{},{}", g.int(-2, 6), g.int(-2, 6), g.int(-2, 6));
        let bits = |g: &mut G| {
            [(); 3]
                .map(|()| format!("{:08x}", (g.int(-8, 40) as f32 / 8.0).to_bits()))
                .join(",")
        };
        let ops = match i % 8 {
            0 => format!("smp:{} smr:{} prt", bits(g), bits(g)),
            1 => format!("smi:{at} inv:s smi:{at} smv:4,4,4,{at} smf:{}", bits(g)),
            2 => format!("dir:{},{} s2a:{at} geo mgs", bits(g), bits(g)),
            3 => "apl:R4/5/3/2/3 den:R3/3/3/1/3".to_owned(),
            4 => "apt:0:R4/5/3/1/0 api:1:R3/3/3/1/3".to_owned(),
            5 => "v2r:s:d r2v:s:d cpy".to_owned(),
            6 => "swp cct:0,0 ivr:- prt".to_owned(),
            _ => format!("cmp:{}:null:null wrt:{}", i / 8 % 2, name("w/o.lta")),
        };
        l.push(format!("trn 1 {} {f} {ops}", name("w/t.lta")));
    }
    for n in ["identity.nofile", "w/none.lta", "w/none.dat"] {
        l.push(format!("trn 1 {} - prt", name(n)));
    }
    l.push("tal 1 R4/4/4/1/0".to_owned());
    l.push("tal 11 null".to_owned());
    l
}

/// §144, §145, §150, §154, §157, §158: GCA morphs read as transforms and used in every way there is, written and composed.
fn morph34(g: &mut G) -> Vec<String> {
    let name = |n: &str| io_cmd::hexbytes(n.as_bytes());
    let be = |n: i64| (n as i32).to_be_bytes();
    let mut l = Vec::new();
    let geometry = |g: &mut G, e: [i64; 3]| {
        let mut b = be(1).to_vec();
        e.iter().for_each(|n| b.extend(be(*n)));
        let turned = g.one_in(2);
        let cos: [f32; 9] = if turned {
            [-1., 0., 0., 0., 0., -1., 0., 1., 0.]
        } else {
            [0.6, 0.8, 0., -0.8, 0.6, 0., 0., 0., 1.]
        };
        let c = [0; 3].map(|_| g.int(-40, 40) as f32 / 4.0);
        for v in [1.0f32, 1.5, 0.5].into_iter().chain(cos).chain(c) {
            b.extend(v.to_be_bytes());
        }
        b.extend(b"o.mgz\0rest");
        b.resize(b.len() + 502, 0);
        b
    };
    for i in 0..72 {
        let spacing = g.int(1, 2);
        let image = [g.int(3, 6), g.int(3, 6), g.int(3, 6)];
        let atlas = [g.int(2, 6), g.int(2, 6), g.int(2, 6)];
        let e = atlas.map(|n| (n + spacing - 1) / spacing);
        let mut b = 1.0f32.to_be_bytes().to_vec();
        for n in [e[0], e[1], e[2], spacing] {
            b.extend(be(n));
        }
        b.extend(20.0f32.to_be_bytes());
        for x in 0..e[0] {
            for y in 0..e[1] {
                for z in 0..e[2] {
                    let nowhere = g.one_in(20);
                    let own = [x, y, z].map(|n| (n * spacing) as f32);
                    let mut now = own.map(|v| v + g.int(-6, 8) as f32 / 8.0);
                    if g.one_in(40) {
                        now[1] = f32::from_bits(0x7fc0_1234);
                    }
                    for v in own.into_iter().chain(now) {
                        b.extend(if nowhere { 0.0 } else { v }.to_be_bytes());
                    }
                    for n in [x, y, z] {
                        b.extend(be(n));
                    }
                }
            }
        }
        b.extend(be(10));
        let (a, c) = (geometry(g, image), geometry(g, atlas));
        b.extend(a);
        b.extend(c);
        b.extend(be(11));
        b.extend(be(if g.one_in(8) { 1 } else { 2 }));
        if g.one_in(2) {
            b.extend(be(12));
            for _ in 0..e.iter().product::<i64>() {
                b.extend(be([0, 2, 17, 41, 53][g.int(0, 4) as usize]));
            }
        }
        let gz = g.one_in(2);
        let file = if gz { "w/t.m3z" } else { "w/t.m3d" };
        let f = case_file(file, &b, gz, 0);
        let bits = |g: &mut G| {
            [(); 3]
                .map(|()| format!("{:08x}", (g.int(-4, 50) as f32 / 8.0).to_bits()))
                .join(",")
        };
        let at = format!("{},{},{}", g.int(-2, 6), g.int(-2, 6), g.int(-2, 6));
        let kind = g.pick(&["0", "1", "3", "4", "10"]);
        let [w, h, d] = image;
        let v = format!("R{w}/{h}/{d}/{}/{kind}", g.int(1, 2));
        let [w, h, d] = atlas;
        let back = format!("R{w}/{h}/{d}/1/{kind}");
        let ops = match i % 12 {
            0 => format!(
                "smp:{} inv:s smp:{} smr:{} sm2:{} prt",
                bits(g),
                bits(g),
                bits(g),
                bits(g)
            ),
            1 => format!(
                "smi:{at} smf:{} smv:4,4,4,{at} inv:s dir:{},{} s2a:{at} geo mgs mgd mgc",
                bits(g),
                bits(g),
                bits(g)
            ),
            2 => format!("apl:{v} apl:R4/5/1/1/{kind}"),
            3 => format!("apt:{}:{v} apt:1:{v}:R{w}/{h}/{d}/3/{kind}", g.int(0, 5)),
            4 => format!("gxy:0,0,0 den:{v}"),
            5 => format!("apb:{back} api:1:{back} api:2:{back}"),
            6 => "v2r:-:- r2v:s:d cpy inv:s cpy swp".to_owned(),
            7 => "cct:0,0 cmp:0:null:null".to_owned(),
            8 => "inv:s ivr:- prt".to_owned(),
            9 => format!("wrt:{} wrt:{}", name("w/o.m3z"), name("w/o.mgz")),
            10 => String::new(),
            _ => format!("r2v:-:- den:{v} cct:0,0"),
        };
        let env = if i % 24 == 2 { "+env=MGH_TAL=1 " } else { "" };
        if i % 12 == 10 {
            let to = name(g.pick(&["w/o.m3d", "w/o.mgz", "w/o.nii", "w/o.txt"]));
            l.push(format!("gcw {} {} {to} {f}", g.int(0, 3), name(file)));
        } else {
            l.push(format!("{env}trn 1 {} {f} {ops}", name(file)));
        }
    }
    for (to, frames) in [
        ("w/o.m3z", 3),
        ("w/o.mgz", 3),
        ("w/o.nii", 3),
        ("w/o.m3d", 2),
    ] {
        l.push(format!(
            "mwx 29 -1 {} - V3/4/2/{frames}/3/7/-/- ras:1",
            name(to)
        ));
    }
    l
}

fn read30(g: &mut G) -> Vec<String> {
    let hex = |b: &[u8]| io_cmd::hexbytes(b);
    const ODD: [u32; 8] = [
        0x7fc0_0000,
        0xffc0_1234,
        0x7f80_0001,
        0xffbf_ffff,
        0x7f80_0000,
        0xff80_0000,
        0x7f7f_ffff,
        1,
    ];
    let value = |g: &mut G, some: bool| {
        if some && g.one_in(4) {
            ODD[g.int(0, 7) as usize]
        } else {
            (g.int(-300, 300) as f32 / 4.0).to_bits()
        }
    };
    let mut v = Vec::new();
    for k in 0..60 {
        let mut files = String::new();
        for name in ["w/a.mgh", "w/ab.mgh", "w/s/a.mgh"] {
            let e = [g.int(1, 3), g.int(1, 3), g.int(1, 2), g.int(1, 3)];
            let kind = if g.one_in(5) { 0 } else { 3 };
            let mut b: Vec<u8> = [1, e[0], e[1], e[2], e[3], kind, 0]
                .iter()
                .flat_map(|x| (*x as i32).to_be_bytes())
                .collect();
            b.resize(284, 0);
            let some = !g.one_in(3);
            for _ in 0..e.iter().product::<i64>() {
                if kind == 0 {
                    b.push(g.int(0, 255) as u8);
                } else {
                    b.extend(value(g, some).to_be_bytes());
                }
            }
            if name == "w/s/a.mgh" {
                files += &format!("D{},", &hex(b"w/s")[1..]);
            }
            files += &format!(
                "F{}:{}+0:{},",
                &hex(name.as_bytes())[1..],
                b.len(),
                &hex(&b)[1..]
            );
        }
        files.pop();
        let pre = g.pick(&["", "", "+env=FS_LEAVE_NANS= ", "+env=FS_LEAVE_NANS=1 "]);
        let name = |g: &mut G| {
            hex(g
                .pick(&[
                    "w/a.mgh",
                    "w/ab.mgh",
                    "w/*.mgh",
                    "w/a*b.mgh",
                    "w/*/a.mgh",
                    "w/?b*",
                    "w/?.mgh",
                    "w/none*",
                    "w/a.mgh#0",
                    "w/ab.mgh#1:2",
                ])
                .as_bytes())
        };
        if k % 3 == 0 {
            v.push(format!("{pre}mrx 1 {} {} {files}", g.int(-3, 3), name(g)));
        } else {
            let n = g.int(1, 3);
            let names: Vec<String> = (0..n).map(|_| name(g)).collect();
            v.push(format!("{pre}mrr 1 {n} {} {files}", names.join(" ")));
        }
    }
    for _ in 0..60 {
        let e = [g.int(1, 3), g.int(1, 3), g.int(1, 2), g.int(1, 2)];
        let kind = [3, 3, 3, 7, 7, 0, 1, 6][g.int(0, 7) as usize];
        let mut t = format!(
            "V{}/{}/{}/{}/{kind}/{}/-/-",
            e[0],
            e[1],
            e[2],
            e[3],
            g.int(0, 200)
        );
        if matches!(kind, 3 | 7) {
            let n = e.iter().product::<i64>() * if kind == 7 { 2 } else { 1 };
            let b: Vec<u8> = (0..n).flat_map(|_| value(g, true).to_le_bytes()).collect();
            t += &format!(" vox:0:{}", hex(&b));
        }
        if g.one_in(2) {
            t += &format!(" nam:{}", hex(b"/data/x y.mgh"));
        }
        let pre = g.pick(&["", "", "+env=FS_LEAVE_NANS= "]);
        v.push(format!("{pre}rnn {} {t}", g.int(0, 1)));
    }
    let fb = |v: f32| format!("{:08x}", v.to_bits());
    for _ in 0..120 {
        let extent = |g: &mut G| {
            [256, 256, 256, 255, 257, 280, 281, 282, 0, -1, 2_000_000][g.int(0, 10) as usize]
        };
        let size = |g: &mut G| match g.int(0, 9) {
            0 => fb(f32::from_bits(0x7fa0_0001)),
            1 => fb(f32::INFINITY),
            2 => fb(0.0),
            3 => fb(0.99995),
            4 => fb(1.00005),
            5 => fb(g.int(1, 400) as f32 / 100.0),
            _ => fb(1.0),
        };
        // coronal, sagittal, turned
        let axes = g.pick(&[
            "bf800000 00000000 00000000 00000000 00000000 bf800000 00000000 3f800000 00000000",
            "00000000 3f800000 00000000 00000000 00000000 bf800000 bf800000 00000000 00000000",
            "bf800000 00000000 00000000 00000000 3f800000 00000000 00000000 00000000 3f800000",
        ]);
        v.push(format!(
            "cnf {} {} {} {} {} {} {} {axes} {}",
            extent(g),
            extent(g),
            extent(g),
            i64::from(!g.one_in(6)),
            size(g),
            size(g),
            size(g),
            size(g)
        ));
    }
    for (n, a) in [(0, "x"), (1, "x61"), (3, "x610062"), (1000, "x632d")] {
        v.push(format!("acl {n} {a} x2065"));
    }
    v.push("cma -5 1100".to_owned());
    v.push("cma 1990 5400".to_owned());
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
    let groups: [(&str, Make); 37] = [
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
        ("fmt4", fmt4),
        ("ident4", ident4),
        ("dcm4", dcm4),
        ("mat5w", mat5w),
        ("mat5r", mat5r),
        ("mgh6", mgh6),
        ("reg6", reg6),
        ("bruk7", bruk7),
        ("img8", img8),
        ("ctab9", ctab9),
        ("mgh13", mgh13),
        ("nii14", nii14),
        ("nii15", nii15),
        ("lab10", lab10),
        ("read30", read30),
        ("ana16", ana16),
        ("cor19", cor19),
        ("morph33", morph33),
        ("values24", values24),
        ("dims32", dims32),
        ("trans34", trans34),
        ("morph34", morph34),
        ("other-seeds", other_seeds),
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
