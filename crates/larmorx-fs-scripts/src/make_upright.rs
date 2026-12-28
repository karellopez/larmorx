// SPDX-License-Identifier: Apache-2.0
//! `make_upright` (`specs/freesurfer-small-scripts.md` §6): a head turned upright, registered to its own left-right mirror and moved half of the way.

use larmorx_core::defects::{FS_1277, FS_2082};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use crate::frame::{as_given, lacking, make_folder, programs, unused, words};
use crate::shell::folder_of;
use crate::steps::{Stream, launch};

const USAGE: &[u8] = include_bytes!("make_upright.txt");

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let [_, given, turned, transform, ..] = argv else {
        p.put_out(USAGE);
        return Ok(1);
    };
    as_given(p, &argv[1..4]);
    if !cfg!(windows) && argv[1..4].iter().any(|name| name.contains(&b'\\')) {
        // (the shell reads the names again, and a backslash is lost)
        p.note(&FS_1277, "every name as given");
    }
    let own = format!("/tmp.make_upright.{}", std::process::id());
    let folder = unused([folder_of(turned), own.as_bytes()].concat());
    make_folder(p, &folder);
    let within = |name: &str| [&folder[..], name.as_bytes()].concat();
    let mirrored = within("/tmp_reverse.mgz");

    let mut mirror = words(&["mri_convert", "--left-right-reverse-pix"]);
    mirror.extend([given.clone(), mirrored.clone()]);
    let mut halfway = words(&["mri_robust_register", "--mov"]);
    halfway.extend([given.clone(), b"--dst".to_vec(), mirrored]);
    halfway.extend(words(&["--satit", "--lta"]));
    halfway.extend([within("/tmp_reverse.lta"), b"--halfmov".to_vec()]);
    halfway.extend([turned.clone(), b"--halfmovlta".to_vec(), transform.clone()]);

    let mut failed = step(p, &mirror)?;
    if failed == 0 || p.mode().reproduce() {
        // (the line has another blank before each option but one)
        let mut said = Vec::new();
        for word in &halfway {
            if word.starts_with(b"--") && word != b"--satit" {
                said.push(&b""[..]);
            }
            said.push(word);
        }
        // (printed as it is: no character of a name is read as another here)
        p.put_out(&[&said.join(&b' ')[..], b"\n"].concat());
        let status = step(p, &halfway)?;
        failed = if failed == 0 { status } else { failed };
    }
    let _ = std::fs::remove_dir_all(path_of(&folder));
    if failed != 0 {
        let reproduce = p.mode().reproduce();
        let told = [
            format!("the end with its status {failed}"),
            "the end as if it had not".to_owned(),
        ];
        let told = format!("a program failed: {}", told[usize::from(reproduce)]);
        p.note(&FS_2082, told);
        if !reproduce {
            return Ok(failed);
        }
    }
    p.put_out(b"make_upright done\n\n");
    Ok(0)
}

/// A program run with the script's own streams: its status.
fn step(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (env, mode) = (programs(p), p.mode());
    p.flush();
    let ended = launch(argv, &env, mode, |from, text| {
        match from {
            Stream::Out => p.put_out(text),
            Stream::Err => p.put_err(text),
        }
        p.flush();
    });
    let Some(ended) = ended else {
        return Err(lacking(p, argv));
    };
    for n in ended.notices {
        p.note(n.defect, n.detail);
    }
    Ok(ended.status)
}
