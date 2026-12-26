// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Philips' PAR/REC files (`nii_readParRec`, `nii_dicom.cpp`): a text file (`.PAR`) that tells the scan
//! and one line for each slice, and the slices' voxels one after the other in a second one
//! (`.REC`). Versions 3 to 4.2.
//!
//! [`text`] reads the lines; [`table`] puts the slices of one image in order; [`place`] finds where
//! it lies.

mod place;
mod table;
mod text;

use std::path::{Path, PathBuf};

use larmorx_core::defects::{self, Notice, Notices};

use crate::message::{Messages, text};
use crate::{DicomHeader, Prefs, Volumes};
use table::Table;
use text::{Row, Scan};

/// An image of a PAR file.
#[derive(Clone, Debug)]
pub struct Par {
    pub header: DicomHeader,
    pub volumes: Volumes,
}

/// What reading a PAR file gives. No images: the messages say why.
#[derive(Clone, Debug, Default)]
pub struct ParRead {
    /// One, or one for each stack of a scan of several directions.
    pub images: Vec<Par>,
    /// The file with their voxels.
    pub voxels: PathBuf,
    pub messages: Messages,
    pub notices: Vec<Notice>,
}

/// `path` with another extension (`changeExt`: a path without a dot stays as it is).
pub(crate) fn with_extension(path: &Path, extension: &str) -> PathBuf {
    if path.as_os_str().as_encoded_bytes().contains(&b'.') {
        path.with_extension(extension)
    } else {
        path.into()
    }
}

/// The file `path`, or the one beside it that has its name, with the extension `extension` in whatever
/// letters.
pub(crate) fn beside(path: &Path, extension: &str) -> Option<PathBuf> {
    let its = |p: &Path| {
        p.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    };
    if its(path) {
        return Some(path.into());
    }
    let above = path.parent().filter(|p| !p.as_os_str().is_empty());
    let files = std::fs::read_dir(above.unwrap_or(Path::new("."))).ok()?;
    let names = files
        .flatten()
        .map(|file| path.with_file_name(file.file_name()));
    names
        .filter(|p| its(p) && p.file_stem() == path.file_stem() && p.is_file())
        .min()
}

/// The voxels' file of a PAR file.
fn voxels_of(path: &Path, notices: &mut Notices) -> PathBuf {
    let upper = with_extension(path, "REC");
    if cfg!(windows) || upper.exists() {
        return upper;
    }
    let lower = with_extension(path, "rec");
    if !lower.exists()
        && let Some(file) = beside(path, "rec")
    {
        notices.add(
            &defects::DCM_128,
            "a REC file with an extension of large and small letters",
        );
        if notices.fix() {
            return file;
        }
    }
    lower
}

/// Reads a PAR file.
pub fn read_par(path: &Path, prefs: &Prefs) -> ParRead {
    let mut notices = Notices::new(prefs.defects);
    let mut out = ParRead {
        voxels: voxels_of(path, &mut notices),
        ..ParRead::default()
    };
    let Ok(bytes) = std::fs::read(path) else {
        return out;
    };
    let mut reader = Reader {
        name: path.as_os_str().as_encoded_bytes(),
        voxels: out.voxels.as_os_str().as_encoded_bytes(),
        prefs,
        log: Messages::default(),
        notices,
    };
    out.images = reader.images(&bytes).unwrap_or_default();
    out.messages = reader.log;
    out.notices = reader.notices.into_vec();
    out
}

/// A file being read.
struct Reader<'a> {
    name: &'a [u8],
    voxels: &'a [u8],
    prefs: &'a Prefs,
    log: Messages,
    notices: Notices,
}

/// A stack: slices of one direction.
#[derive(Clone, Copy, PartialEq)]
struct Stack {
    orient: i32,
    angulation: [f32; 3],
}

impl Reader<'_> {
    fn images(&mut self, bytes: &[u8]) -> Option<Vec<Par>> {
        self.log.warning(text![
            "dcm2niix PAR is not actively supported (hint: use dicm2nii)\n"
        ]);
        let (scan, rows) = self.lines(bytes)?;
        let mut stacks: Vec<(Stack, Vec<usize>)> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let its = Stack {
                orient: row.orient,
                angulation: row.angulation,
            };
            match stacks.iter_mut().find(|(stack, _)| *stack == its) {
                Some((_, rows)) => rows.push(i),
                None => stacks.push((its, vec![i])),
            }
        }
        if self.apart(&stacks) {
            self.notices
                .add(&defects::DCM_111, "a PAR file of several directions");
            if self.notices.fix() {
                let its = stacks.into_iter().map(|(_, its)| its);
                return its.map(|its| self.image(&scan, &rows, Some(its))).collect();
            }
        }
        Some(vec![self.image(&scan, &rows, None)?])
    }

    /// Whether stacks are images of their own: not the angles of one that moved, which differ little.
    fn apart(&self, stacks: &[(Stack, Vec<usize>)]) -> bool {
        let far = |a: &Stack, b: &Stack| {
            let angles = a.angulation.iter().zip(b.angulation);
            a.orient != b.orient || angles.into_iter().any(|(a, b)| (a - b).abs() > 5.0)
        };
        stacks
            .iter()
            .enumerate()
            .any(|(i, (a, _))| stacks[..i].iter().any(|(b, _)| far(a, b)))
    }

    /// The image of the slices `its` (`None`: all).
    fn image(&mut self, scan: &Scan, rows: &[Row], its: Option<Vec<usize>>) -> Option<Par> {
        let mut table = Table::new(scan, its.is_some());
        match &its {
            Some(its) => {
                for &i in its {
                    self.add(&mut table, &rows[i])?;
                }
            }
            None => {
                for row in rows {
                    self.add(&mut table, row)?;
                }
            }
        }
        let (mut header, mut volumes) = self.finish(table)?;
        if let Some(its) = its
            && its.len() < rows.len()
        {
            volumes.stored = its.into_iter().map(|i| i as u32).collect();
        }
        header.is_valid = true;
        Some(Par { header, volumes })
    }
}
