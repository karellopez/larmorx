// SPDX-License-Identifier: Apache-2.0
//! Whole series against dcm2niix v1.0.20241211 itself: folders the test makes (`shared/series.rs`), the
//! images they give, with their names, gradients and everything printed. The constants for `reproduce` are
//! the hashes of the program's own output, made with `validation/investigations/dcm2niix/golden.py`:
//!
//! `LARMORX_DCM_KEEP=<folder> cargo test --release -p larmorx-dcm2niix --test series_golden`
//!
//! The program is given each folder's files as a list, so that no disk's order plays a part.

#[path = "shared/made.rs"]
#[allow(dead_code)]
mod made;
#[path = "shared/series.rs"]
mod series;
#[path = "shared/show.rs"]
#[allow(dead_code)]
mod show;
#[path = "shared/told.rs"]
mod told;

use std::borrow::Cow;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use larmorx_core::defects::UpstreamDefects;
use larmorx_dcm2niix::series::{
    Conflict, Converted, Folder, Gradients, Memory, Options, Output, Range16, Series, Sidecar,
    Stack, convert,
};
use larmorx_dcm2niix::{Image, Messages, NiftiHeader, Prefs, Stream};
use sha2::{Digest, Sha256};

const FOLDERS: usize = 120;

/// Defects whose answer is memory the program never set, or a crash.
const MEMORY: [&str; 8] = [
    "DCM-11", "DCM-18", "DCM-21", "DCM-43", "DCM-46", "DCM-51", "DCM-69", "DCM-73",
];

/// The options of each run, as the program takes them (`golden.py`) and here.
fn runs() -> [(&'static str, Options); 5] {
    let prefs = Prefs {
        defects: UpstreamDefects::Reproduce,
        ..Prefs::default()
    };
    let usual = Options {
        name: "%f_%p_%t_%s".into(),
        single_file: true,
        prefs,
        ..Options::default()
    };
    [
        ("series", usual.clone()),
        (
            // -m y -y n -v 1 -f %s_%4r_%d
            "series stacked",
            Options {
                stack: Stack::Always,
                turn_rows: false,
                name: "%s_%4r_%d".into(),
                prefs: Prefs {
                    verbose: 1,
                    ..prefs
                },
                ..usual.clone()
            },
        ),
        (
            // -m o -x i -l y -p n -z 3 -f %s_%m_%z
            "series apart",
            Options {
                stack_varying: false,
                turn_3d: false,
                range16: Range16::Stretched,
                philips_precise: false,
                volumes_apart: true,
                name: "%s_%m_%z".into(),
                ..usual.clone()
            },
        ),
        (
            // -b o -ba n -f %s_%r
            "sidecars",
            Options {
                sidecar: Sidecar::Only,
                anonymous: false,
                name: "%s_%r".into(),
                ..usual.clone()
            },
        ),
        (
            // -b y -y n -m y -c seen_twice -f %h
            "sidecars guessed",
            Options {
                sidecar: Sidecar::Beside,
                turn_rows: false,
                stack: Stack::Always,
                comment: "seen_twice".into(),
                name: "%h".into(),
                ..usual
            },
        ),
    ]
}

fn hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// What a conversion printed and wrote, its folders masked.
fn listing(i: usize, folder: &Path, out: &Path, done: &Converted) -> String {
    let mut text = format!("=== {i:03}\nstatus {}\n", done.status);
    for stream in [Stream::Out, Stream::Err] {
        let printed = done.messages.bytes(stream);
        let printed = String::from_utf8_lossy(&printed)
            .replace(&*out.to_string_lossy(), "OUT")
            .replace(&*folder.to_string_lossy(), "IN")
            .replace('\\', "/"); // the separator, and every other one alike
        text += &printed;
        if !printed.is_empty() && !printed.ends_with('\n') {
            text.push('\n');
        }
    }
    let mut files = Vec::new();
    below(out, &mut files);
    let named = |path: &PathBuf| {
        let name = path.strip_prefix(out).unwrap().to_string_lossy();
        name.replace('\\', "/")
    };
    files.sort_by_key(named);
    for path in files {
        let name = named(&path);
        let mut bytes = std::fs::read(&path).unwrap();
        if name.ends_with(".json") || name.ends_with(".md") {
            // (Larmorx's own version is not the test's.)
            let text = String::from_utf8(bytes).unwrap();
            bytes = text.replace(env!("CARGO_PKG_VERSION"), "VERSION").into();
        }
        writeln!(text, "{name} {} {:016x}", bytes.len(), show::mixed(&bytes)).unwrap();
    }
    text
}

fn below(folder: &Path, files: &mut Vec<PathBuf>) {
    for file in std::fs::read_dir(folder).unwrap().flatten() {
        if file.path().is_dir() {
            below(&file.path(), files);
        } else {
            files.push(file.path());
        }
    }
}

fn make(folder: &Path, i: usize) {
    write(folder, series::folder(i));
}

fn write(folder: &Path, files: Vec<(String, Vec<u8>)>) {
    std::fs::create_dir(folder).unwrap();
    let mut list = String::new();
    for (name, bytes) in files {
        let path = folder.join(name);
        std::fs::write(&path, bytes).unwrap();
        writeln!(list, "{}", path.display()).unwrap();
    }
    std::fs::write(folder.join("list.txt"), list).unwrap();
}

#[test]
fn the_program_and_the_port_give_the_same_series() {
    let scratch = tempfile::tempdir().unwrap();
    let mut found = String::new();
    let folder = |i: usize| scratch.path().join(format!("in{i:03}"));
    (0..FOLDERS).for_each(|i| make(&folder(i), i));
    for (name, options) in runs() {
        if name == "sidecars" {
            for i in 0..FOLDERS {
                std::fs::remove_dir_all(folder(i)).unwrap();
                write(&folder(i), series::told_folder(i));
            }
        }
        let (mut text, mut listed) = (String::new(), 0);
        for i in 0..FOLDERS {
            let out = scratch.path().join("out");
            std::fs::create_dir(&out).unwrap();
            let list = folder(i).join("list.txt");
            let done = convert(&list, &options, &mut Folder::new(&out));
            let noted = |id: &&str| done.notices.iter().any(|n| n.defect.id == *id);
            if !MEMORY.iter().any(noted) {
                text += &listing(i, &folder(i), &out, &done);
                listed += 1;
            }
            std::fs::remove_dir_all(&out).unwrap();
        }
        writeln!(found, "{name} {listed} {}", hash(&text)).unwrap();
        if let Some(keep) = std::env::var_os("LARMORX_DCM_KEEP") {
            let keep = Path::new(&keep).join(name);
            for i in 0..FOLDERS {
                let to = keep.join(format!("in{i:03}"));
                std::fs::create_dir_all(&to).unwrap();
                for file in std::fs::read_dir(folder(i)).unwrap().flatten() {
                    std::fs::copy(file.path(), to.join(file.file_name())).unwrap();
                }
            }
            std::fs::write(keep.join(format!("{name}.txt")), &text).unwrap();
        }
    }
    // Corrected: the folders themselves, whose files come by name.
    let mut text = String::new();
    for i in 0..FOLDERS {
        let out = scratch.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let options = Options {
            sidecar: Sidecar::Beside,
            anonymous: i % 2 == 0,
            ..Options::default()
        };
        let done = convert(&folder(i), &options, &mut Folder::new(&out));
        text += &listing(i, &folder(i), &out, &done);
        std::fs::remove_dir_all(&out).unwrap();
    }
    writeln!(found, "corrected {FOLDERS} {}", hash(&text)).unwrap();
    assert_eq!(found, EXPECTED);
}

/// The same images on any number of threads, in memory as in files.
#[test]
fn threads_and_memory() {
    let scratch = tempfile::tempdir().unwrap();
    let mut images = 0;
    for i in 0..24 {
        let folder = scratch.path().join(format!("in{i}"));
        make(&folder, i);
        let one = Options::default();
        let four = Options {
            n_threads: 4,
            ..Options::default()
        };
        let mut memory = [Memory::default(), Memory::default()];
        let first = convert(&folder, &one, &mut memory[0]);
        let second = convert(&folder, &four, &mut memory[1]);
        assert_eq!(
            (first.status, &first.messages),
            (second.status, &second.messages)
        );
        let out = scratch.path().join(format!("out{i}"));
        std::fs::create_dir(&out).unwrap();
        convert(&folder, &one, &mut Folder::new(&out));
        assert_eq!(memory[0].images.len(), memory[1].images.len());
        for (a, b) in memory[0].images.iter().zip(&memory[1].images) {
            assert_eq!((&a.name, &a.image), (&b.name, &b.image));
            let file = std::fs::read(out.join(format!("{}.nii", a.name))).unwrap();
            assert_eq!(file[..348], a.image.header.to_bytes());
            assert_eq!(file[352..], a.image.voxels);
            images += 1;
        }
    }
    assert!(images > 24);
}

/// Files whose study date is no number are not even like themselves (the program crashes).
#[test]
fn a_date_that_is_no_number() {
    let scratch = tempfile::tempdir().unwrap();
    let mut files = 0;
    for (name, mut bytes) in series::folder(0) {
        let at = bytes.windows(4).position(|w| w == [8, 0, 0x20, 0]).unwrap() + 8;
        bytes[at..at + 8].copy_from_slice(b"nan     ");
        std::fs::write(scratch.path().join(name), bytes).unwrap();
        files += 1;
    }
    for defects in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
        let prefs = Prefs {
            defects,
            ..Prefs::default()
        };
        let options = Options {
            prefs,
            ..Options::default()
        };
        let mut memory = Memory::default();
        let done = convert(scratch.path(), &options, &mut memory);
        assert_eq!((done.status, memory.images.len()), (0, files));
        assert!(done.notices.iter().any(|n| n.defect.id == "DCM-62"));
    }
}

/// Fails for the first image it is given.
#[derive(Default)]
struct Faulty(Memory, bool);

impl Output for Faulty {
    fn place(&mut self, name: &str, conflict: Conflict, log: &mut Messages) -> Option<PathBuf> {
        self.0.place(name, conflict, log)
    }
    fn image(&mut self, path: &Path, h: &NiftiHeader, voxels: Cow<'_, [u8]>) -> io::Result<()> {
        assert!(std::mem::replace(&mut self.1, true), "the first image");
        self.0.image(path, h, voxels)
    }
    fn gradients(&mut self, _: &Path, _: &Gradients, _: char) -> io::Result<()> {
        Ok(())
    }
    fn series(&mut self, _: Series, _: Option<Image>) {}
}

/// A fault of larmorx ends the series it happens in; the others are converted.
#[test]
fn a_fault_is_one_series() {
    let scratch = tempfile::tempdir().unwrap();
    for i in 1..3 {
        make(&scratch.path().join(format!("in{i}")), i);
    }
    let mut memory = Memory::default();
    let whole = convert(scratch.path(), &Options::default(), &mut memory);
    let mut faulty = Faulty::default();
    let done = convert(scratch.path(), &Options::default(), &mut faulty);
    let told =
        |done: &Converted| String::from_utf8_lossy(&done.messages.bytes(Stream::Err)).into_owned();
    assert!(!told(&whole).contains("please report it"));
    assert_eq!(done.status, 8);
    let told = told(&done);
    assert!(told.contains("please report it"), "{told}");
    assert!(told.contains("the first image"), "{told}");
    assert!(!faulty.0.images.is_empty() && faulty.0.images.len() < memory.images.len());
}

/// All but the last: the program's own.
const EXPECTED: &str = "\
series 120 0f0bf2dc06c668a8afdf2753d76ef1e59477413aa58a041cd79c632ce61d3338
series stacked 120 6130c7c72392ade66e80cf3dac8084817a7f7ba0baa479f4a4ebbe169076707e
series apart 120 29a3f2415a82dedf6ae4e7b9838426bbe54797ac0d41e3fc1e08dcb320528095
sidecars 120 6208812ff6320b52e2545e02ab081e7cc8a2797eff672967bbf6d61b822cf0c5
sidecars guessed 120 7ec72c0c9ed11ac205462cb09ec89cdb8abcda756f4d520c92ba28185ea7007c
corrected 120 467d9a90638293a851eeb67ca0ef4cd181c2a34d44a42fa79547d75cc271ccfa
";
