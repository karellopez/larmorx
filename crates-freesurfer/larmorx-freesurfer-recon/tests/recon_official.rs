// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all, its helpers and `mri_seg_diff` against FreeSurfer 8.2.0's official programs: the SHA-256
//! of the official runs' canonical texts (`fs_recon/cases.rs`), recorded by
//! `validation/probes/fs-recon-all/check.py` (whole runs) and `variables.py` (recon-all's variables
//! once its arguments are checked) on Linux x64, against the port's texts with `reproduce`; the
//! default's texts, the same on every system.

#[path = "fs_recon/cases.rs"]
mod cases;

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use cases::{Case, Whole};
use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use sha2::{Digest, Sha256};

type Run = fn(&Case, UpstreamDefects) -> (String, Vec<String>);

/// The cases' texts and the defects each names; real runs with stand-ins wait more than they work: several at
/// a time.
fn texts(cases: &[Case], mode: UpstreamDefects, run: Run) -> Texts {
    let threads = if cases.iter().any(cases::replaced) {
        8
    } else {
        1
    };
    let next = AtomicUsize::new(0);
    let done = Mutex::new(vec![(String::new(), Vec::new()); cases.len()]);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(c) = cases.get(k) else { break };
                    let one = run(c, mode);
                    done.lock().expect("no fault")[k] = one;
                }
            });
        }
    });
    done.into_inner().expect("no fault")
}

type Texts = Vec<(String, Vec<String>)>;

/// The digest of the cases' texts, a case with a form the port does not reproduce as `UNMODELLED`.
fn digest(texts: &Texts, mode: UpstreamDefects) -> String {
    let mut h = Sha256::new();
    for (t, ids) in texts {
        if mode == Reproduce && ids.iter().any(|i| i == "UNMODELLED") {
            h.update(b"UNMODELLED\n");
        } else {
            h.update(t.as_bytes());
            h.update(b"\n");
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Keeps the texts of a set in `folder`, and says where.
fn keep(texts: &Texts, folder: &Path, name: &str) -> String {
    let all: Vec<&str> = texts.iter().map(|t| t.0.as_str()).collect();
    let path = folder.join(name);
    let kept =
        std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&path, all.join("\n=====\n")));
    match kept {
        Ok(()) => path.display().to_string(),
        Err(e) => format!("not kept: {e}"),
    }
}

/// The first line in which two runs of a set differ, with its case.
fn first_change(cases: &[Case], a: &Texts, b: &Texts) -> Option<String> {
    let mut all = cases.iter().zip(a.iter().zip(b)).enumerate();
    all.find_map(|(k, (case, ((a, _), (b, _))))| {
        let mut lines = a.lines().zip(b.lines()).enumerate();
        let (at, (x, y)) = lines.find(|(_, (x, y))| x != y).or_else(|| {
            let short = a.lines().count().min(b.lines().count());
            let line = |t| str::lines(t).nth(short).unwrap_or("(no line)");
            (a != b).then(|| (short, (line(a), line(b))))
        })?;
        let args = case.args.join(" ");
        Some(format!("case {k} ({args}), line {at}:\n  {x}\n  {y}"))
    })
}

/// The set's digest is `expected`. Where it is not, the set runs again up to three times and its texts are
/// kept: a run on a busy machine once gave another text, and what it was has to stand in the failure
/// (`FS_RECON_TEXTS=<folder>` keeps the texts of every run).
fn same(cases: &[Case], mode: UpstreamDefects, run: Run, expected: &str) {
    let first = cases.first().map_or(String::new(), |c| c.args.join("_"));
    let name = format!("{}-{mode:?}-{}", cases.len(), first.replace('/', "+"));
    let one = texts(cases, mode, run);
    if let Some(d) = std::env::var_os("FS_RECON_TEXTS") {
        keep(&one, Path::new(&d), &name);
    }
    let got = digest(&one, mode);
    if got == expected {
        return;
    }
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("recon-texts");
    let mut told = format!(
        "{got} instead of {expected}\ntexts: {}",
        keep(&one, &folder, &name)
    );
    for again in 1..4 {
        let two = texts(cases, mode, run);
        let digest = digest(&two, mode);
        told += &format!("\nrun again: {digest}");
        if digest != got {
            let place = keep(&two, &folder, &format!("{name}-{again}"));
            let change = first_change(cases, &one, &two).unwrap_or_default();
            told += &format!(", texts: {place}\nUNSTABLE, {change}");
        }
        if digest == expected {
            break;
        }
    }
    panic!("{told}");
}

/// The digests of a set, as the probe's scripts print them.
struct Digests {
    official: &'static str,
    official_quick: &'static str,
    fix: &'static str,
    fix_quick: &'static str,
}

/// `reproduce` against the official programs (where FreeSurfer runs), then the default against its
/// text on Linux; the whole set in an optimised build on Linux, else its quick cases.
fn check(cases: Vec<Case>, run: Run, d: &Digests) {
    let linux = cfg!(target_os = "linux");
    let whole = linux && !cfg!(debug_assertions);
    let n = cases.len();
    let some: Vec<Case> = cases
        .into_iter()
        .enumerate()
        .filter(|(k, c)| (whole || cases::quick(c, *k, n)) && !cases::outside(c))
        .map(|(_, c)| c)
        .collect();
    // (the script asks for the calculator bc, which a small system may not have)
    if linux && Path::new("/usr/bin/bc").exists() {
        let expected = if whole { d.official } else { d.official_quick };
        same(&some, Reproduce, run, expected);
    }
    let some: Vec<Case> = some.into_iter().filter(cases::portable).collect();
    same(&some, Fix, run, if whole { d.fix } else { d.fix_quick });
}

// recorded 2026-12-23 from the official programs
const HELPERS: Digests = Digests {
    official: "e939752c0754ae5e7fe02fe94657fd8561015e8f5ad478ce8f86b5f1fcb2363a",
    official_quick: "586a76884c93bf6e75207ea28f3bbca6936cbbcde35ab877f23f664548897feb",
    fix: "0f9b118fe11255e1adcdc040327918025550b721f30c0dd2af056fe22140029a",
    fix_quick: "64bba5b38c80610a93b1c7e7104f7627918906b1c1645cea35e00b77f73a1ccc",
};
const RECORDS: Digests = Digests {
    official: "53d4f3b8cb3830b1b24051e56da89ad619735d799d4741124e21b33b0fdf0463",
    official_quick: "b72e882c5f084661b93aebe00e6204f0f820affd61cf609976861604204b67fa",
    fix: "92899acaeb386055fea07914b959c25e0ff429b10c5fb234db18df5218c6be2b",
    fix_quick: "b72e882c5f084661b93aebe00e6204f0f820affd61cf609976861604204b67fa",
};
const STEPS: Digests = Digests {
    official: "084b91b3c0fb1963c0e4309fa73013b03dcb0fae52f355bfd5c76ed02297c3a0",
    official_quick: "168c449ed7f70f4b298b39418b0e9a59946e908f06b254d917971be66962444e",
    fix: "3f40c67201ab7ccaa903b253d4f0c977a008d0bdf8f0f484cf2625f57edf64d6",
    fix_quick: "509d0ec7d0be9a6ee335613c511be071417a9bbac24588fbea9d0ccbecafa932",
};
const VOLUMES: Digests = Digests {
    official: "207dd4418552a2954ed6611e072210feaa36b5efb0a2a35dd8f312614686ac72",
    official_quick: "3afa8c804d3cd58b4725116eb0a9618420500a8934a2e90bf6d70c6985b946ea",
    fix: "e32ff8758d4063d80730fd757da334aadadaa098767b40901c3034ac4df779e5",
    fix_quick: "ab20d5a4a0f21e5a100667f270fbe8bdcbe32768e4511ccf3cdee210cd23ee17",
};
const EDITS: Digests = Digests {
    official: "5df694c6f2025a30e13ac51083de1c65b714239328e2bf11b4198eb4a97314ea",
    official_quick: "b9a9987b7303634e51201a462603ab99958757eef12e075bf5768092a6ea5034",
    fix: "b6e9e167c46569f81a57f9eb5094f74dc9d6c9f975cf76f1d983fe4f3686cae8",
    fix_quick: "680124ed441fe0389afcb3ef2fa8dd0ca6c75ec1387546028877873bb36886e7",
};
// recorded 2026-12-30 (a stand-in for the queue's program, a Unix shell's: no case of it is the same everywhere)
const QUEUE: Digests = Digests {
    official: "b4e8122826efdc601026f85ba427932a7d0e050c82b78cb048fef712c8eb75bd",
    official_quick: "eb54559fe058f5aab33c84c7da5efe1e995ebded105b9eba8aa4e0da0c8599c3",
    fix: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    fix_quick: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
};
const RUNS: Digests = Digests {
    official: "81a082a045786a0bb469f167189ce1bb10156a1145e95304ff9b9aa1a425a584",
    official_quick: "fe66e588bfadb7d479882cc0bc4fbbb312d856d9401399dbe0405da5624315d6",
    fix: "4c5bd7362757422e67b918250b2a27efd5d87e5b271ea06cf565fe8b009de70a",
    fix_quick: "fe66e588bfadb7d479882cc0bc4fbbb312d856d9401399dbe0405da5624315d6",
};
const RANDOM_RUNS: Digests = Digests {
    official: "a19d2c3b4ab4baf01837b69bf177f5ca8ea910e5df2e740cc2d3cc8c834dd6d1",
    official_quick: "8ffd17e56aceab5c3acd17d6c6aea4780fca6e252e3e855110ed34218aed1cfd",
    fix: "e1013c1278b0338786b65e4e074b7f15b205beb504b8ac699cf203aac247465e",
    fix_quick: "a47dd272957ecee23dd9ca44aabe9cbd1d8adce87cdd87d22c21f5b82c11286d",
};
const SURFACES: Digests = Digests {
    official: "7522c3de3bdccd1e63219315cba499984b8d2bb0a556962bbc987e2e2c459296",
    official_quick: "ed64f942d857c0372910d05c4c28fcea69eba4f11543ffafd21a25f178c16c0c",
    fix: "2a23ff2b51cdd89dce34449fc3d2c8c6178657b6cb8b29618d8ef7275c6b742c",
    fix_quick: "2e89f8682c4779d37996302be8e7de7904e7f497c83a72b8934b9d4c9bd7f748",
};
const SURFACE_RUNS: Digests = Digests {
    official: "85d7ef08589b68baf727bf6e6995490e7d6d05d01c44ceb158e52bef1aad1439",
    official_quick: "e5db198710e120023b5903d69210067556a431403e73456b068c275a4a343479",
    fix: "f32628f723c4bf6836d1626bf1612b67410aa6432376d10276ecbfefb6224941",
    fix_quick: "e3ef077a178813827f47ad299a5de8c9146a0dd07a025e05d6f8af3454e52844",
};
const RANDOM_SURFACES: Digests = Digests {
    official: "3480f72666f5d340a5e785c9623638f19e5b1e4c7cd83882749c052b3ccedf08",
    official_quick: "0960aae7617100fc24dc12f611f41bc1ca6b0c9a02f22743909612e0487f679f",
    fix: "883cc1a80a3da4f7afdc8ca1699a4f609516b3ca4c736b85ca9ec4385410c6e3",
    fix_quick: "0960aae7617100fc24dc12f611f41bc1ca6b0c9a02f22743909612e0487f679f",
};
const LAST: Digests = Digests {
    official: "00822375838f00eacc7705dfc2e250c6c68225151dde0d466471c28b463b72f4",
    official_quick: "f8fc1d3634b1f038e17c1855e93991c427b86f6917401c67a4b565da915d58fc",
    fix: "a9440a57a5cb304ef7978d737ee53428a19fe032e91274c6539424dca87c76cf",
    fix_quick: "b4e9843f902e386037543b8573c03da51de4beea8af355b478396997286c896d",
};
const LAST_RUNS: Digests = Digests {
    official: "dec36b951d6b5727dc7fdf4f950739eff6a871a9a99efde2f3008fb8e8fbd4f4",
    official_quick: "49b21ce18fcec66bb663a076d5d7c737c503d7c159f7d346b6264e5422f48edd",
    fix: "4716a839f39de8661b6a0b1ffe071670c8c51ef9c8bf3161378240e7e590a20b",
    fix_quick: "5a14208743495061cc3f223badb3dd8c715b5d813da9d6732d844ec501884ec4",
};
const RANDOM_LAST: Digests = Digests {
    official: "a51d9fe8f0c7df352f5e181fa936087cb1a4ae0d6308274b661068d753c910c4",
    official_quick: "9e716f8c65d8b59019d9e687f1b69d028bd57d06b2d60e4e64102e82dec16944",
    fix: "15f245cad21b9ad8812e605aeb7394aebecffd89fa7116d40bbb4fa008962997",
    fix_quick: "9e716f8c65d8b59019d9e687f1b69d028bd57d06b2d60e4e64102e82dec16944",
};
const LONG: Digests = Digests {
    official: "42ee7fce418716ab127c890e064eb4cdf74f85a69a0c0c5b3f17e5cc6285259b",
    official_quick: "6f84f96c6070872d968bf8dab043c02243e6eb5cad28c869100ccf33a272cbb2",
    fix: "47498cef523e0875248f8dd16e1160fa2dd8ef322f3865d505750997dacff0c0",
    fix_quick: "bcb968ea65b3bef0b47f2db5e1b1b26fa880de3ca73b2946b6a4fad35df0f0ce",
};
const LONG_RUNS: Digests = Digests {
    official: "083919270940709432c5de3de42292535ed6b9d6a83e16330297e43cac2ee324",
    official_quick: "6f3f88292673f4ae472b254f2ba7a1164b050d3f505ef47b89bf629e1b0d5d71",
    fix: "a472b9dc5e822230233574a76ac4a69a163a4bcfc432c50d0eb21033460a9b4d",
    fix_quick: "a3b09803c66279ba250791ea41bc4de5ee103783721ee7fe1d0249971843c571",
};
const RANDOM_LONG: Digests = Digests {
    official: "251902362ff28812e4b2d8eb127d1294496340f25713873bfd051acc4c2bd16f",
    official_quick: "c0fa141e8b789339dbf9ddab5102642127d48166976f67cbb7c1010052b125ca",
    fix: "ddd815ba9ba534c6d6ddaf74145973c96d2c78d06d34d7e92eb2836214f45d7b",
    fix_quick: "cdd02980b5ba8e329c1289daf758486dfd6e986accdcd729b0adb7fc381da2db",
};
const CALLS: Digests = Digests {
    official: "4205f614df620b1a6c2392a83d437ea21c82a1d764f8c7967de86a852db7840f",
    official_quick: "ac2f32cb3d1d04df482cf1e6ddbca8a77ad18dea6933544dd89c267328f3841d",
    fix: "b76099406ecf9b637e97142a2bd437a74839f44d44b4319aa7334d2b04951416",
    fix_quick: "ea5cdffd8d166cc70e45ede5f5917f58b68b61421b74b998fb5861988bae25ee",
};
const FLAGS: Digests = Digests {
    official: "6d743e7e39c9b45bf87778404bc311e6b8974a7a09c74c5282d0728ea97e2d23",
    official_quick: "fa8a22bd91320dbd77fe8bb7773cbf43ae24a6966c75215c9b8b7b0cc291c119",
    fix: "19db8b0c778e366fb23b73b3a7a08c457fbdc62258fe0890066dd41d1248b9ed",
    fix_quick: "fa8a22bd91320dbd77fe8bb7773cbf43ae24a6966c75215c9b8b7b0cc291c119",
};
const RANDOM: Digests = Digests {
    official: "28bdcedea5f8e8fd78cf283bb5b0ccaa47079bacbef146df50230279eee99b99",
    official_quick: "a27342155a398fe233306f430e0036bc7ae4b5bf644a2f73a5e370e351049ea4",
    fix: "0d7db187f205e42dcb8f9ee772874bbe5405c4c25bb1a11f414782178f47effe",
    fix_quick: "a27342155a398fe233306f430e0036bc7ae4b5bf644a2f73a5e370e351049ea4",
};

#[test]
fn helpers() {
    check(cases::helper_cases(), cases::run_case, &HELPERS);
}

#[test]
fn whole_runs() {
    check(cases::record_cases(), cases::run_case, &RECORDS);
}

#[test]
fn first_steps() {
    check(cases::step_cases(), cases::run_case, &STEPS);
}

#[test]
fn volume_steps() {
    check(cases::volume_cases(), cases::run_case, &VOLUMES);
}

/// Whole streams, with stand-ins in the programs' places.
#[test]
fn whole_streams() {
    check(cases::run_cases(), cases::run_case, &RUNS);
}

#[test]
fn random_streams() {
    check(cases::random_run_cases(82), cases::run_case, &RANDOM_RUNS);
}

#[test]
fn surface_steps() {
    check(cases::surface_cases(), cases::run_case, &SURFACES);
}

#[test]
fn surface_streams() {
    check(cases::surface_run_cases(), cases::run_case, &SURFACE_RUNS);
}

#[test]
fn random_surface_streams() {
    check(
        cases::random_surface_cases(83),
        cases::run_case,
        &RANDOM_SURFACES,
    );
}

#[test]
fn last_steps() {
    check(cases::last_cases(), cases::run_case, &LAST);
}

#[test]
fn last_streams() {
    check(cases::last_run_cases(), cases::run_case, &LAST_RUNS);
}

#[test]
fn random_last_streams() {
    check(cases::random_last_cases(84), cases::run_case, &RANDOM_LAST);
}

#[test]
fn longitudinal_scripts() {
    check(cases::long_cases(), cases::run_case, &LONG);
}

#[test]
fn longitudinal_streams() {
    check(cases::long_run_cases(), cases::run_case, &LONG_RUNS);
}

#[test]
fn random_longitudinal_streams() {
    check(cases::random_long_cases(85), cases::run_case, &RANDOM_LONG);
}

#[test]
fn edits_by_hand_and_the_systems_files() {
    check(cases::edit_cases(), cases::run_case, &EDITS);
}

#[test]
fn given_to_the_queue() {
    check(cases::sbatch_cases(), cases::run_case, &QUEUE);
}

#[test]
fn calls() {
    check(cases::call_cases(), cases::variables_case, &CALLS);
}

#[test]
fn every_flag() {
    check(cases::flag_cases(), cases::variables_case, &FLAGS);
}

#[test]
fn random_calls() {
    check(cases::random_cases(), cases::variables_case, &RANDOM);
}

/// The files a call names, whole and as Windows writes them (`C:\folder\t1.mgz`, `\\server\share\t1.mgz`): the
/// outcome of the same names with `/`, for every flag of recon-all and every script that takes one. Until 2026-12-30
/// such a name was taken as one in the folder recon-all starts in. Elsewhere `\` is a letter of a name.
#[test]
fn names_as_windows_writes_them() {
    if !cfg!(windows) {
        return;
    }
    let modes = if cfg!(debug_assertions) {
        &[Fix][..]
    } else {
        &[Fix, Reproduce]
    };
    let short = |c: &Case| !c.args.iter().any(|a| a == "-v8");
    let read = cases::flag_cases().into_iter().filter(short);
    let read = read.chain(cases::call_cases()).map(|c| (c, true));
    let run = cases::helper_cases().into_iter().chain(cases::long_cases());
    let run = run.filter(|c| !cases::replaced(c)).map(|c| (c, false));
    let (mut n, mut shares, mut wrong) = (0, 0, Vec::new());
    for (case, reading) in read.chain(run) {
        let Some(slashes) = cases::whole_names(&case, Whole::Slashes) else {
            continue;
        };
        for &mode in modes {
            let outcome = |named: &Case| {
                if reading {
                    cases::read_as(&case, named, mode)
                } else {
                    Some(cases::run_as(&case, named, mode))
                }
            };
            let a = outcome(&slashes).expect("no share");
            for how in [Whole::Drive, Whole::Share] {
                if how == Whole::Share && !reading {
                    continue;
                }
                let named = cases::whole_names(&case, how).expect("the same names");
                let Some(b) = outcome(&named) else { continue };
                n += 1;
                shares += usize::from(how == Whole::Share);
                if a != b {
                    let mut lines = a.lines().zip(b.lines());
                    let (x, y) = lines.find(|(x, y)| x != y).unwrap_or(("(shorter)", ""));
                    let call = format!("{} {} ({mode:?})", case.prog, named.args.join(" "));
                    wrong.push(format!("{call}:\n  {x}\n  {y}"));
                }
            }
        }
    }
    println!("{n} calls, {shares} of them by a share's name");
    let k = wrong.len();
    assert!(n > 100, "{n} calls");
    assert!(k == 0, "{k} of {n} calls:\n{}", wrong.join("\n"));
}
