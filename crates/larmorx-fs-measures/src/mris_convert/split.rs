// SPDX-License-Identifier: Apache-2.0
//! The overlays of a GIFTI file, each written into a file of its own (`mris_convert --splitgifti`, `specs/mris_convert.md` §2, step 2, and
//! §4: FS-394, FS-2145).

use std::collections::HashMap;

use larmorx_core::defects::{FS_394, FS_1967, FS_2145};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::gifti_parts::{
    Overlay, SHAPE_INTENT, intent_name, read_overlays, write_nothing, write_overlay,
};
use larmorx_fs_surf::names;

use super::PROGRAM;

/// The file's surface, its overlays written into `folder`; false when one could not be.
pub(super) fn split(p: &mut Process, input: &[u8], folder: &[u8]) -> Result<(Surface, bool), Stop> {
    let Some((s, overlays)) = read_overlays(p, input)? else {
        if p.mode().reproduce() {
            p.note(&FS_1967, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1967, "a surface that cannot be read");
        let t = [PROGRAM, b": could not read surface file ", input].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Err(Stop::Exit(255));
    };
    let written = if p.mode().reproduce() {
        as_freesurfer(p, input, folder, overlays)
    } else {
        each(p, input, folder, overlays)
    };
    Ok((s, written))
}

fn file(folder: &[u8], name: &[u8]) -> Vec<u8> {
    [folder, b"/", name, b".gii"].concat()
}

/// A shape's file: named as the overlay, or by its number.
fn shape(p: &mut Process, folder: &[u8], mut o: Overlay, k: usize) -> bool {
    let unnamed = || format!("intent-dataarray-{k}").into_bytes();
    let name = o.name.take().unwrap_or_else(unnamed);
    let to = file(folder, &name);
    // (the name in the file is the file's)
    o.name = Some(to.clone());
    write_overlay(p, &o, &to) == 0
}

fn each(p: &mut Process, input: &[u8], folder: &[u8], overlays: Vec<Overlay>) -> bool {
    let last = names::last_part(input);
    let cut = last.len() - 4 * usize::from(last.to_ascii_lowercase().ends_with(b".gii"));
    let base = &last[..cut];
    let mut kinds: HashMap<i32, usize> = HashMap::new();
    for (k, o) in overlays.into_iter().enumerate() {
        let written = if o.intent == SHAPE_INTENT {
            shape(p, folder, o, k)
        } else {
            p.note(&FS_2145, "each kind of statistic in a file of its own");
            p.note(&FS_394, "every array, a frame each");
            let n = kinds.entry(o.intent).or_insert(0);
            *n += 1;
            let name = intent_name(o.intent);
            let mut kind = name
                .strip_prefix("NIFTI_INTENT_")
                .unwrap_or(&name)
                .to_lowercase();
            if *n > 1 {
                kind += &format!("-{n}");
            }
            let to = file(folder, &[base, b".", kind.as_bytes()].concat());
            write_overlay(p, &o, &to) == 0
        };
        if !written {
            return false;
        }
    }
    true
}

/// FreeSurfer's files: a statistic is known when the next begins, the last never, and its file, under the input's whole name, holds nothing.
fn as_freesurfer(p: &mut Process, input: &[u8], folder: &[u8], overlays: Vec<Overlay>) -> bool {
    let mut list: Vec<Option<Overlay>> = Vec::new();
    let mut run = None;
    for o in overlays {
        if o.intent == SHAPE_INTENT {
            list.push(Some(o));
        } else {
            p.note(&FS_394, "the last kind of statistic lost");
            if run.is_some_and(|r| r != o.intent) {
                list.push(None);
            }
            run = Some(o.intent);
        }
    }
    for (k, o) in list.into_iter().enumerate() {
        let written = match o {
            Some(o) => shape(p, folder, o, k),
            None => {
                p.note(
                    &FS_2145,
                    "a file without its numbers, under the input's whole name",
                );
                write_nothing(p, &file(folder, input)) == 0
            }
        };
        if !written {
            return false;
        }
    }
    true
}
