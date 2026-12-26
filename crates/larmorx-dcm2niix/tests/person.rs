// SPDX-License-Identifier: Apache-2.0
//! `--personal-details remove`: nothing of the elements that identify a person (the one list of every
//! program, `larmorx_io::itk_image::identifies_person`) is printed or written, however much the command is
//! asked to tell. Every element of the list stands in the files here, each with a value found again.

#[path = "shared/foreign.rs"]
#[allow(dead_code)]
mod foreign;
#[path = "shared/made.rs"]
#[allow(dead_code)]
mod made;
#[path = "shared/series.rs"]
#[allow(dead_code)]
mod series;
#[path = "shared/told.rs"]
#[allow(dead_code)]
mod told;

use std::collections::BTreeMap;
use std::path::Path;

use larmorx_dcm2niix::cli::{Settings, run};
use larmorx_io::itk_image::identifying_elements;

use foreign::{Pet, Scan};
use made::Rng;
use series::Detail;

/// What the values below look like where they are told, as they stand or as a sidecar writes them.
const TOKENS: [&str; 9] = [
    "Zqxj",
    "1.98765.",
    "1957110",
    "1957-11-0",
    "23185",
    "23:18:5",
    "73.61",
    "073Y",
    " 61973 ",
];

/// An element with a value of its representation; `day`: this one's differs from another day's
/// (but not the UIDs, which hold a series together).
fn detail(group: u16, element: u16, vr: &str, day: u8) -> Detail {
    let text = |t: String| t.into_bytes();
    let its = format!("{group:04x}{element:04x}{day}");
    let (vr, value) = match vr {
        "UI" => ("UI", text(format!("1.98765.{group}.{element}"))),
        "DA" => ("DA", text(format!("1957110{day}"))),
        "TM" => ("TM", text(format!("23185{day}.25"))),
        "DT" => ("DT", text(format!("1957110{day}231857"))),
        "AS" => ("AS", text("073Y".into())),
        "DS" => ("DS", text("73.61".into())),
        "IS" => ("IS", text("736190".into())),
        "US" | "us" => ("US", 61973u16.to_le_bytes().to_vec()),
        "SQ" => {
            // (0008,0104), a code's meaning, is not on the list, but it is in here.
            let inner = [
                (0x0008, 0x0104, *b"LO", text(format!("Zqxj{its}"))),
                (0x0010, 0x0020, *b"LO", text(format!("Zqxj{its}"))),
            ];
            ("SQ", series::item(&inner))
        }
        "UT" | "UC" | "UR" => ("LT", text(format!("Zqxj{its}"))),
        "AE" | "CS" | "SH" | "LO" | "ST" | "LT" | "PN" => (vr, text(format!("Zqxj{its}"))),
        _ => ("UN", text(format!("Zqxj{its}"))),
    };
    let vr = vr.as_bytes().try_into().unwrap();
    (group.into(), element.into(), vr, value)
}

/// Every element of the list a file's data set can have, and two private ones.
fn details(day: u8) -> Vec<Detail> {
    let all = identifying_elements().into_iter();
    // (0000 is messages between machines, 0002 the file's own top, 0004 a disc's directory; x000 lengths)
    let all = all.filter(|&(group, element, _)| group > 4 && element != 0);
    let mut out: Vec<Detail> = all.map(|(g, e, vr)| detail(g, e, vr, day)).collect();
    let texts = out.iter().filter(|d| &d.2 != b"UN" && &d.2 != b"SQ");
    assert!(texts.count() > 200);
    out.push((0x0009, 0x0010, *b"LO", b"Zqxj maker".to_vec()));
    out.push((0x0009, 0x1077, *b"LO", b"Zqxj of its own".to_vec()));
    out
}

/// The command's answer on `files`: what it printed, and the files it left.
fn call(
    files: &[(String, Vec<u8>)],
    mode: &str,
    choice: &str,
    args: &[&str],
) -> (String, BTreeMap<String, Vec<u8>>) {
    let at = tempfile::tempdir().unwrap();
    let place = |name: &str| at.path().join(name);
    for folder in ["home", "in", "out"] {
        std::fs::create_dir(place(folder)).unwrap();
    }
    for (name, bytes) in files {
        std::fs::write(place("in").join(name), bytes).unwrap();
    }
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let vars = [
        ("HOME", text(&place("home"))),
        ("LARMORX_UPSTREAM_DEFECTS", mode.to_owned()),
        ("LARMORX_PERSONAL_DETAILS", choice.to_owned()),
        ("OMP_NUM_THREADS", "2".to_owned()),
    ];
    let settings = Settings {
        vars: vars.map(|(k, v)| (k.to_owned(), v)).into(),
        program: "larmorx dcm2niix".into(),
    };
    let mut all: Vec<String> = args.iter().map(|&a| a.to_owned()).collect();
    all.extend(["-o".into(), text(&place("out")), text(&place("in"))]);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run(&all, &settings, &mut out, &mut err);
    out.extend(err);
    let left = std::fs::read_dir(place("out")).unwrap().flatten();
    let left = left.map(|e| {
        let bytes = std::fs::read(e.path()).unwrap();
        (e.file_name().to_string_lossy().into_owned(), bytes)
    });
    (String::from_utf8_lossy(&out).into_owned(), left.collect())
}

fn holds(bytes: &[u8], token: &str) -> bool {
    bytes.windows(token.len()).any(|w| w == token.as_bytes())
}

/// Every token found, each with where: `printed`, a file's name.
fn found(
    tokens: &[&str],
    printed: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for &token in tokens {
        for line in printed.lines().filter(|l| l.contains(token)) {
            out.push((token.to_owned(), format!("printed: {line}")));
        }
        for (name, bytes) in files {
            // (numbers of their own may stand among voxels: the letters of a text do not)
            let texts = name.ends_with(".json") || name.ends_with(".jnii") || token.len() > 6;
            if name.contains(token) || (texts || token == "Zqxj") && holds(bytes, token) {
                out.push((token.to_owned(), format!("in {name}")));
            }
        }
    }
    out
}

const TELL: [&[&str]; 6] = [
    &["-b", "y"],
    &["-b", "y", "-v", "1"],
    &["-b", "y", "-v", "2"],
    &["-b", "y", "-v", "2", "-e", "y"],
    &["-b", "y", "-v", "2", "-e", "j"],
    &["-b", "o", "-v", "2", "-m", "n"],
];

#[test]
fn nothing_on_the_list_is_told() {
    let [details, others] = [3, 4].map(details);
    let (mut images, mut shown) = (0, std::collections::BTreeSet::new());
    let mut differ = false;
    for i in 0..60 {
        // In every other folder the files of a series differ, which messages tell.
        let sets = [&details[..], &others];
        let files = series::folder_of(i, &sets[..1 + i % 2]);
        let args = [&["-z", "n", "-f", "x%s"], TELL[i / 2 % TELL.len()]].concat();
        for mode in ["fix", "reproduce"] {
            let (printed, left) = call(&files, mode, "remove", &args);
            let told = found(&TOKENS, &printed, &left);
            differ |= printed.contains("varies removed");
            assert!(told.is_empty(), "folder {i} {mode} {args:?}: {told:#?}");
            images += left.len();
            // The same call without the option tells them: the check above can find them.
            let named = [&args[..], &["-ba", "n"]].concat();
            let (printed, left) = call(&files, mode, "keep", &named);
            let kept = found(&TOKENS, &printed, &left);
            shown.extend(kept.into_iter().map(|(token, _)| token));
            if args.contains(&"2") {
                for (group, element, vr, value) in &details {
                    let short = value.len() <= 128 && vr != b"SQ" && vr != b"UN" && vr != b"US";
                    let text = String::from_utf8_lossy(value).into_owned();
                    let line = format!("{group:04x},{element:04x}");
                    let has = |l: &str| l.contains(&line) && l.contains(&text);
                    assert!(!short || printed.lines().any(has), "{line} {text}");
                }
            }
        }
    }
    assert!(images > 100 && differ, "{images} {differ}");
    assert_eq!(shown.len(), TOKENS.len(), "{shown:?}");
}

/// The other formats' texts: an emission image's and a PAR file's.
#[test]
fn nor_in_other_files() {
    let pet = Pet {
        frames: vec![1, 2, 3],
        deleted: None,
        scales: false,
        size: [4, 3, 2],
        tilt: 0.0,
    };
    let [text, voxels] = Scan::default().files(&mut Rng(5));
    let names = String::from_utf8_lossy(&text).into_owned();
    let of = |key: &str| {
        let line = names.lines().find(|l| l.contains(key)).unwrap();
        line.split_once(':').unwrap().1.trim().to_owned()
    };
    let (patient, protocol) = (of("Patient name"), of("Protocol name"));
    assert!(patient.len() > 2 && protocol.len() > 2);
    let par = [("a.par".into(), text), ("a.rec".into(), voxels)];
    let ecat = [("p.v".into(), pet.file(&mut Rng(9)))];
    let words = ["phantom", "halves", "study_of", "brain", "id_12"];
    for mode in ["fix", "reproduce"] {
        for args in [["-v", "2", "-f", "x%s"], ["-v", "0", "-f", "x%s"]] {
            let (printed, left) = call(&ecat, mode, "remove", &args);
            assert!(
                left.len() > 1 && found(&words, &printed, &left).is_empty(),
                "{printed}"
            );
            let its = [patient.as_str(), &protocol];
            let (printed, left) = call(&par, mode, "remove", &args);
            assert!(
                left.len() > 1 && found(&its, &printed, &left).is_empty(),
                "{printed}"
            );
        }
        let (printed, left) = call(&ecat, mode, "keep", &["-v", "1", "-f", "x%s"]);
        let told = found(&words, &printed, &left);
        assert!(told.len() > 4, "{told:?} {printed}");
    }
}
