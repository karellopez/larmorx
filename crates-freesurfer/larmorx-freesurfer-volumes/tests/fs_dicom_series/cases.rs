// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The cases of `fs_dicom_series_official.rs` and of the example `fs_dicom_series_probe`: folders of
//! small DICOM series made from seeded whole numbers (`larmorx-dcm2niix`'s own test data: the same files
//! everywhere), each read by one call of `mri_convert` or `mri_info`. A call names its files in a list
//! (`in/list.txt`), so that no disk's order plays a part.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_volumes::{mri_convert, mri_info};

use super::series;

/// Never a debug or diagnostic setting: the official programs run these calls, and print the licence file with one.
///
/// `@` is the DICOM file, `@1` the same with no other file beside it; `NAME=value` before the program
/// sets a variable.
pub const CALLS: [&str; 24] = [
    "mri_convert --dcm2niix-dicom-flist in/list.txt @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-no-ForceStackSameSeries @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-opts v=1 @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-info-dump i.txt -siemens-ascii-dump -siemens-ascii-alt-dump @ o.mgh",
    "mri_info @1",
    "mri_convert --dcm2niix-dicom-flist in/list.txt -createBIDS --dcm2niix-outdir . @ o.mgh",
    "mri_convert --dcm2niix-singlefile @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-opts m=2,i=y,p=n @ o.mgh",
    "NII_RESCALE_OFF=1 mri_convert --dcm2niix-dicom-flist in/list.txt @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --no-rescale-dicom --bvec-scanner @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --first-dicom f.txt @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt -nth 0 @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt -it dicom --split @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-opts b=y,ba=n,t=y,f=%f_%p_%s,zz=1,o=. @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-opts m=n,b=i @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-opts v @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/none.txt @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.lst --dcm2niix-info-dump i.txt @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt -dicomread0 --auto-slice-res -ot nii @ o.nii",
    "mri_convert --dcm2niix-singlefile --dcm2niix-opts v=1 --dcm2niix-info-dump i.txt @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-no-ForceStackSameSeries -odt float @ o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt -it siemens_dicom --dcm2niix-opts x=y,v=n,m=o @ o.mgh",
    "mri_convert --in_like @1 @1 o.mgh",
    "mri_convert --dcm2niix-dicom-flist in/list.txt --dcm2niix-outdir a,b @ o.mgh",
];

/// Defects after which FreeSurfer's answer is memory contents (dcm2niix's and its own part's), and
/// crashes.
pub const MEMORY: [&str; 15] = [
    "CRASH", "DCM-11", "DCM-13", "DCM-17", "DCM-18", "DCM-19", "DCM-21", "DCM-22", "DCM-26",
    "DCM-43", "DCM-46", "DCM-51", "DCM-69", "DCM-73", "FS-2123",
];

/// Case `k`: its folder's files and its arguments (the first the program), `NAME=value` before it.
pub struct Case {
    pub files: Vec<(String, Vec<u8>)>,
    pub call: Vec<String>,
}

pub fn case(k: usize) -> Case {
    let mut files = if k % 5 == 4 {
        series::told_folder(k)
    } else {
        series::folder(k)
    };
    files.sort_by_key(|f| (f.0.len() + usize::from(f.0.as_bytes()[2])) % 7); // (an order of its own)
    let call = CALLS[k % CALLS.len()];
    let (name, _) = &files[k * 7 % files.len()];
    let file = format!("in/{name}");
    let words = call.split(' ').map(|w| match w {
        "@" | "@1" => file.clone(),
        w => w.to_owned(),
    });
    let words = words.collect();
    if call.contains("@1") {
        let name = name.clone();
        files.retain(|f| f.0 == name);
    }
    Case { files, call: words }
}

/// Makes the case's folder: the files in `in/`, their list.
pub fn make(case: &Case, dir: &Path) {
    std::fs::create_dir_all(dir.join("in")).expect("a folder");
    let mut list = String::new();
    for (name, bytes) in &case.files {
        std::fs::write(dir.join("in").join(name), bytes).expect("a file");
        let _ = writeln!(list, "{}/in/{name}", dir.display());
    }
    if case.call.iter().any(|w| w.starts_with("in/list.")) {
        for name in ["in/list.txt", "in/list.lst"] {
            std::fs::write(dir.join(name), &list).expect("the list");
        }
    }
}

fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, &c| {
        (h ^ u64::from(c)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// An MGH volume without the command lines it keeps.
fn volume(data: &[u8]) -> Vec<u8> {
    if data.len() < 284 {
        return data.to_vec(); // (a crash left it)
    }
    let int = |at: usize| i32::from_be_bytes(data[at..at + 4].try_into().expect("4 bytes"));
    let size = match int(20) {
        0 => 1,
        1 | 3 => 4,
        _ => 2,
    };
    let voxels: i32 = (1..5).map(|i| int(4 * i)).product();
    let mut at = 284 + (voxels * size) as usize + 20;
    let mut kept = data[..at.min(data.len())].to_vec();
    while at + 12 <= data.len() {
        let n = i64::from_be_bytes(data[at + 4..at + 12].try_into().expect("8 bytes")) as usize;
        let end = (at + 12).saturating_add(n).min(data.len());
        if int(at) != 3 {
            kept.extend_from_slice(&data[at..end]);
        }
        at = end;
    }
    kept
}

/// A NIfTI file's header and voxels: FreeSurfer writes the machine, its system and the moment between
/// them.
fn timeless(data: &[u8]) -> Vec<u8> {
    let offset = f32::from_le_bytes(data[108..112].try_into().expect("4 bytes")) as usize;
    [&data[..108], &data[112..348], &data[offset..]].concat()
}

fn below(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a folder").flatten() {
        let path = e.path();
        if path.is_dir() {
            below(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Text as the lines hold it: the case's folder, larmorx's version and the separators masked.
fn shown(text: &[u8], dir: &Path) -> String {
    let text = String::from_utf8_lossy(text)
        .replace(&*dir.to_string_lossy(), "<DIR>")
        .replace(env!("CARGO_PKG_VERSION"), "<V>")
        .replace("larmorx (dcm2niix)", "dcm2niix")
        .replace(" (larmorx <V>)", "");
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' => out.push('/'),
            ' '..='~' => out.push(c),
            c => {
                let _ = write!(out, "<{:x}>", u32::from(c));
            }
        }
    }
    out
}

/// What the case gives in its folder `dir`: `EXIT <status> | <standard output> | <standard error> |
/// <files>`, and the defects noted (`CRASH` for a status that stands for one).
pub fn run(case: &Case, mode: UpstreamDefects, dir: &Path) -> (String, Vec<String>) {
    make(case, dir);
    let sets = case.call.iter().take_while(|w| w.contains('=')).count();
    let mut env: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| k == "FREESURFER_HOME" || k == "FS_LICENSE")
        .collect();
    env.push(("USER".into(), "probe".into()));
    for set in &case.call[..sets] {
        let (k, v) = set.split_once('=').expect("NAME=value");
        env.push((k.into(), v.into()));
    }
    let settings = Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs(env),
        dir: Some(dir.to_path_buf()),
    };
    let args = &case.call[sets + 1..];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = if case.call[sets] == "mri_info" {
        mri_info::main::run(args, &settings, &mut out, &mut err)
    } else {
        mri_convert::main::run(args, &settings, &mut out, &mut err)
    };
    let mut ids = Vec::new();
    let mut own = Vec::new();
    // (an error of FreeSurfer's may end without a line's end, and larmorx's notes follow it)
    let note = b"larmorx: upstream defect ";
    let notes = err.windows(note.len()).position(|w| w == note);
    let (errors, notes) = err.split_at(notes.unwrap_or(err.len()));
    own.extend_from_slice(errors);
    for line in String::from_utf8_lossy(notes).lines() {
        if let Some(rest) = line.strip_prefix("larmorx: upstream defect ") {
            ids.push(rest.split(' ').next().unwrap_or_default().to_owned());
        }
    }
    if matches!(status, 134 | 139) {
        ids.push("CRASH".into());
    }
    (line(&i32::from(status).to_string(), &out, &own, dir), ids)
}

/// The line of a run, larmorx's or the official program's.
pub fn line(status: &str, out: &[u8], err: &[u8], dir: &Path) -> String {
    let mut files = Vec::new();
    below(dir, &mut files);
    let named = |p: &PathBuf| {
        let name = p.strip_prefix(dir).expect("below the folder");
        name.to_string_lossy().replace('\\', "/")
    };
    files.sort_by_key(named);
    let mut wrote = String::new();
    for path in &files {
        let name = named(path);
        if name.starts_with("in/") {
            continue;
        }
        let data = std::fs::read(path).expect("a file");
        let is = |e: &str| name.ends_with(e);
        let data = match () {
            () if is(".mgh") => volume(&data),
            () if is(".nii") => timeless(&data),
            () => {
                let _ = write!(wrote, " {name} [{}]", shown(&data, dir));
                continue;
            }
        };
        let _ = write!(wrote, " {name} {:016x} {}", fnv(&data), data.len());
    }
    format!(
        "EXIT {status} | {} | {} |{wrote}",
        shown(out, dir),
        shown(err, dir)
    )
}
