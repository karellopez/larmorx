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
#[allow(dead_code)]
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
    Conflict, Converted, Folder, Format, Gradients, Memory, Options, Output, Range16, Series,
    Sidecar, Stack, convert, convert_files,
};
use larmorx_dcm2niix::{Image, Messages, NiftiHeader, Prefs, Stream};
use sha2::{Digest, Sha256};

const FOLDERS: usize = 120;
/// The folders of a run in another format.
const FEWER: usize = 40;

/// Defects whose answer is memory the program never set, or a crash.
const MEMORY: [&str; 9] = [
    "DCM-11", "DCM-18", "DCM-21", "DCM-43", "DCM-46", "DCM-51", "DCM-69", "DCM-73", "DCM-88",
];

/// The options of each run, as the program takes them (`golden.py`) and here.
fn runs() -> Vec<(&'static str, Options)> {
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
    let form = |format, gzip| Options {
        format,
        gzip,
        name: "%s_%d_%r".into(),
        ..usual.clone()
    };
    vec![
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
        ("nrrd", form(Format::Nrrd, None)),               // -e y
        ("nrrd packed", form(Format::Nrrd, Some(6))),     // -e y -z y
        ("mgh", form(Format::Mgh, None)),                 // -e o
        ("mgh packed", form(Format::Mgh, Some(1))),       // -e o -z y -1
        ("jnifti", form(Format::Jnifti, None)),           // -e j
        ("jnifti packed", form(Format::Jnifti, Some(9))), // -e j -z y -9
        ("bjnifti", form(Format::Bjnifti, None)),         // -e b
        ("bjnifti packed", form(Format::Bjnifti, Some(11))), // -e b -z y -11
        (
            // --big-endian y -z i -3
            "big endian",
            Options {
                big_endian: true,
                ..form(Format::Nifti, Some(3))
            },
        ),
        (
            // -r y -v 1 -f %t/%s_%p/%4r_%u.dcm
            "renamed",
            Options {
                rename: true,
                name: "%t/%s_%p/%4r_%u.dcm".into(),
                prefs: Prefs {
                    verbose: 1,
                    ..prefs
                },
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
        // (Larmorx's own version is not the test's.)
        let version = env!("CARGO_PKG_VERSION").as_bytes();
        while let Some(at) = bytes.windows(version.len()).position(|w| w == version) {
            bytes.splice(at..at + version.len(), *b"VERSION");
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
        let other = options.format != Format::Nifti || options.big_endian || options.rename;
        for i in 0..if other { FEWER } else { FOLDERS } {
            let out = scratch.path().join("out");
            std::fs::create_dir(&out).unwrap();
            let list = if options.rename {
                std::fs::remove_file(folder(i).join("list.txt")).unwrap();
                folder(i)
            } else {
                folder(i).join("list.txt")
            };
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
    let (mut text, mut others) = (String::new(), String::new());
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
        // The same in one of the other formats.
        std::fs::create_dir(&out).unwrap();
        let formats = [Format::Nrrd, Format::Mgh, Format::Jnifti, Format::Bjnifti];
        let options = Options {
            format: formats[i % 4],
            gzip: (i % 8 > 3).then_some(6),
            ..Options::default()
        };
        let done = convert(&folder(i), &options, &mut Folder::new(&out));
        others += &listing(i, &folder(i), &out, &done);
        std::fs::remove_dir_all(&out).unwrap();
    }
    writeln!(found, "corrected {FOLDERS} {}", hash(&text)).unwrap();
    writeln!(found, "corrected formats {FOLDERS} {}", hash(&others)).unwrap();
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

/// Files given one by one are the list's.
#[test]
fn files_one_by_one() {
    let scratch = tempfile::tempdir().unwrap();
    let folder = scratch.path().join("in");
    make(&folder, 7);
    let list = folder.join("list.txt");
    let names = std::fs::read_to_string(&list).unwrap();
    let mut files: Vec<PathBuf> = names.lines().map(PathBuf::from).collect();
    let options = Options {
        single_file: true,
        ..Options::default()
    };
    let mut memory = [Memory::default(), Memory::default(), Memory::default()];
    let listed = convert(&list, &options, &mut memory[0]);
    let given = convert_files(&files, list.as_os_str(), &options, &mut memory[1]);
    assert_eq!(
        (given.status, &given.messages),
        (listed.status, &listed.messages)
    );
    assert!(!memory[0].images.is_empty());
    for (a, b) in memory[0].images.iter().zip(&memory[1].images) {
        assert_eq!((&a.name, &a.image), (&b.name, &b.image));
    }
    files.push("nowhere".into());
    let given = convert_files(&files, "mine".as_ref(), &options, &mut memory[2]);
    let told = given.messages.bytes(Stream::Err);
    assert_eq!(
        (given.status, &*told),
        (1, &b"Error: Problem with file 'nowhere'\n"[..])
    );
    assert!(memory[2].images.is_empty());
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

/// All but the last two: the program's own.
const EXPECTED: &str = "\
series 120 0f0bf2dc06c668a8afdf2753d76ef1e59477413aa58a041cd79c632ce61d3338
series stacked 120 6130c7c72392ade66e80cf3dac8084817a7f7ba0baa479f4a4ebbe169076707e
series apart 120 29a3f2415a82dedf6ae4e7b9838426bbe54797ac0d41e3fc1e08dcb320528095
nrrd 40 7d67a7d0fbb490f68fb91eea6d55c1bdfd1c0944924af09ff09368f39717a731
nrrd packed 40 abf018fca49eac49f6edf574a8d9153912beab916ff0171a6e16ad1e3356c0f6
mgh 40 837340d7dbff3b931223db13ea9f015c340a09d9277d7a4a5796e26e113bfd5e
mgh packed 40 99e692075f79ab30ff1fa5cd40d760dec5bf60d2185355637ff946bdd675983b
jnifti 40 8507e597250c2b1794c66084ed247f02315a41bd1f011be6dedb447961a467f2
jnifti packed 40 88d9cd42f7d1dd8e63caddc332e7ce654e36b3cf7142810c5e532ade407d7307
bjnifti 40 cc42e42572f537a3c8ca522f4adc883462e710b26318ff9030d0229caeaa0542
bjnifti packed 40 7ac151f9f12ad23d937f9b53077a6c9a891a1e1419019f72b7e360477c24245b
big endian 40 6637c12a5eaab11c8e706467d225b5113a53656aeb3887b076292c3261871395
renamed 40 19159eb80932949ce7d190461f324ad32f50a31d091c5782af75002a49d76d51
sidecars 120 6208812ff6320b52e2545e02ab081e7cc8a2797eff672967bbf6d61b822cf0c5
sidecars guessed 120 7ec72c0c9ed11ac205462cb09ec89cdb8abcda756f4d520c92ba28185ea7007c
corrected 120 467d9a90638293a851eeb67ca0ef4cd181c2a34d44a42fa79547d75cc271ccfa
corrected formats 120 500a74470f67685bd3fdc375d49138b036a18cf1391b9bc3e48bbc4edbca2484
";
