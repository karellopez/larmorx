// SPDX-License-Identifier: Apache-2.0
//! `mri_compile_edits` (`specs/freesurfer-longitudinal.md` §4): one volume of every edit made by hand to a subject.

use larmorx_core::defects::{FS_04, FS_2088, FS_2090, FS_2091};
use larmorx_fs_core::mri::ctab::{ColorTable, ColorTableEntry};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::ends::crash;
use crate::formats::AnyFormat;
use crate::segmentation::parallel;
use crate::small::Volumes;
use crate::voxels::{PIECE, Reading, like, store};

const USAGE: &[u8] = b"usage: mri_compile_edits [options] <subject name> <output volume>
program to create a single volume showing
all the volumetric edits made to a subject
";
/// The room FreeSurfer has for a name, with its end.
const NAME: usize = 1024;
/// The name of the program as the system keeps it.
const PROGRAM: &str = "mri_compile_edi";
/// What a voxel of the output says: the name and the colour of each kind.
const KINDS: [(&str, [i32; 3]); 9] = [
    ("Unknown", [0, 0, 0]),
    ("wm-OFF", [0, 0, 255]),
    ("wm-ON", [255, 0, 0]),
    ("brain-OFF", [0, 255, 255]),
    ("brain-ON", [255, 255, 0]),
    ("brainmask-CHANGED", [0, 64, 255]),
    ("brain.finalsurf-OFF", [0, 128, 255]),
    ("brain.finalsurfs-ON", [255, 128, 0]),
    ("aseg-CHANGED", [255, 255, 128]),
];

/// How a volume tells of its edits.
#[derive(Clone, Copy)]
enum Edits {
    /// By the values 1 (off) and 255 (on): the kinds of the two.
    Marked(u8, u8),
    /// By another volume that was made without them: the kind.
    Against(&'static str, u8),
}

/// The volumes looked at, in turn.
const VOLUMES: [(&str, Edits); 5] = [
    ("brain", Edits::Marked(3, 4)),
    ("wm", Edits::Marked(1, 2)),
    ("brainmask", Edits::Against("brainmask.auto", 5)),
    ("brain.finalsurfs", Edits::Marked(6, 7)),
    ("aseg", Edits::Against("aseg.auto", 8)),
];

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, b"mri_compile_edits");
    p.diag_init();
    let mut rest = argv.get(1..).unwrap_or_default();
    if rest.is_empty() && versions > 0 {
        return Ok(0);
    }
    let mut folder = None;
    while let Some((word, after)) = rest.split_first() {
        let Some(name) = word.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        if name.eq_ignore_ascii_case(b"sdir") {
            let Some((value, after)) = rest.split_first() else {
                return Err(crash(p, &FS_2090, &[b"ERROR: ", word, b" needs a folder"]));
            };
            p.put_out(&[b"using ", &value[..], b" as SUBJECTS_DIR\n"].concat());
            (folder, rest) = (Some(value.clone()), after);
        } else if matches!(name.first(), Some(b'u' | b'U' | b'?')) {
            p.put_out(USAGE);
            return Ok(0);
        } else {
            p.put_err(&[b"unknown option ", &word[..], b"\n"].concat());
            return Ok(1);
        }
    }
    let Some((subject, after)) = rest.split_first() else {
        p.put_out(USAGE);
        return Ok(1);
    };
    let Some(folder) = folder.or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec)) else {
        let what = b": SUBJECTS_DIR must be defined in the env or on cmdline with -sdir";
        let what = [&p.progname[..], what].concat();
        p.error_exit(codes::BAD_PARM, &what)?;
        return Err(Stop::Exit(1));
    };
    let output = after.first().map_or(&b"edits.mgz"[..], |w| &w[..]);
    p.put_out(
        &[
            b"Compiling volume edits for subject ",
            &subject[..],
            b"...\n",
        ]
        .concat(),
    );
    let mri = [&folder[..], b"/", subject, b"/mri"].concat();
    let mut run = Run {
        mri,
        kinds: Vec::new(),
        first: None,
        total: 0,
        reader: Volumes::default(),
    };
    for (name, edits) in VOLUMES {
        run.volume(p, name, edits)?;
    }
    run.finish(p, subject, output)
}

/// What has been found so far.
struct Run {
    /// The subject's folder of volumes.
    mri: Vec<u8>,
    /// Each voxel's kind.
    kinds: Vec<u8>,
    /// The first volume read without its voxels: the output's grid, type and header.
    first: Option<Mri>,
    total: usize,
    reader: Volumes,
}

impl Run {
    /// A file in the subject's folder; FS-2091: FreeSurfer's cut names.
    fn name(&self, p: &mut Process, file: &str) -> Vec<u8> {
        let mut name = [&self.mri[..], b"/", file.as_bytes()].concat();
        if name.len() >= NAME {
            let fix = p.mode().fix();
            p.note(
                &FS_2091,
                if fix {
                    "the whole name kept"
                } else {
                    "the name cut at 1,023 bytes"
                },
            );
            if !fix {
                name.truncate(NAME - 1);
            }
        }
        name
    }

    fn read(&mut self, p: &mut Process, name: &str) -> Result<Option<Mri>, Stop> {
        let name = self.name(p, &format!("{name}.mgz"));
        self.reader.read(p, &name)
    }

    /// The edits in one volume.
    fn volume(&mut self, p: &mut Process, name: &str, edits: Edits) -> Result<(), Stop> {
        let Some(mut m) = self.read(p, name)? else {
            return Ok(());
        };
        // (the output's header is the first volume's, though the one it is compared with is not there)
        if self.first.is_none() {
            let voxels = m.voxels.take();
            self.first = Some(m.clone());
            m.voxels = voxels;
        }
        let before = match edits {
            Edits::Against(auto, _) => match self.read(p, auto)? {
                Some(m) => Some(m),
                None => return Ok(()),
            },
            Edits::Marked(..) => None,
        };
        if let Some(first) = &self.first {
            for other in [Some(&m), before.as_ref()].into_iter().flatten() {
                same_size(p, other, first)?;
            }
        }
        let threads = p.io_threads();
        let counts = match edits {
            // (the first volume's own bytes become the kinds: no memory beside it)
            Edits::Marked(off, on) if self.kinds.is_empty() && m.kind == types::UCHAR => {
                self.kinds = m.voxels.take().unwrap_or_default();
                self.kinds.truncate(m.vox_per_vol as usize);
                counted(threads, &mut self.kinds, |_, to| {
                    for v in to {
                        *v = match *v {
                            1 => off,
                            255 => on,
                            _ => 0,
                        };
                    }
                })
            }
            _ => self.others(p, &m, before.as_ref(), edits)?,
        };
        let said: &[(u8, &str)] = match edits {
            Edits::Marked(off, on) => &[(off, "OFF "), (on, "ON ")],
            Edits::Against(_, kind) => &[(kind, "")],
        };
        for &(kind, how) in said {
            let n = counts[usize::from(kind)];
            self.total += n;
            if n > 0 {
                p.put_out(format!("Found {n} {how}edits in {name}.mgz\n").as_bytes());
            }
        }
        Ok(())
    }

    /// The edits in a volume beside those found before: how many of each kind.
    fn others(
        &mut self,
        p: &mut Process,
        m: &Mri,
        before: Option<&Mri>,
        edits: Edits,
    ) -> Result<Counts, Stop> {
        let a = Reading::of(p, m, 0)?;
        let b = match before {
            Some(b) => Some(Reading::of(p, b, 0)?),
            None => None,
        };
        self.kinds.resize(a.count(), 0);
        let threads = p.io_threads();
        let some = |(k, to): (usize, &mut [u8])| -> Counts {
            let mut values = [[0f32; PIECE]; 2];
            a.read(k * PIECE, &mut values[0][..to.len()]);
            if let Some(b) = &b {
                b.read(k * PIECE, &mut values[1][..to.len()]);
            }
            let mut counts = Counts::default();
            for (i, to) in to.iter_mut().enumerate() {
                let kind = match edits {
                    Edits::Marked(off, _) if values[0][i] == 1.0 => off,
                    Edits::Marked(_, on) if values[0][i] == 255.0 => on,
                    Edits::Against(_, kind) if values[0][i] != values[1][i] => kind,
                    _ => continue,
                };
                counts[usize::from(kind)] += 1;
                *to = kind;
            }
            counts
        };
        Ok(parallel(threads, || {
            let pieces = self.kinds.par_chunks_mut(PIECE).enumerate();
            pieces.map(some).reduce(Counts::default, both)
        }))
    }

    /// The volume of all edits, with its colour table.
    fn finish(self, p: &mut Process, subject: &[u8], output: &[u8]) -> Result<i32, Stop> {
        if self.first.is_some() {
            // (FreeSurfer draws the colours of its new table, and then sets them: the first draw tells when no seed was given)
            if p.env.non_empty("FREESURFER_SEED").is_some() {
                p.random_number(0.0, 0.0)?;
            } else if p.random_seed() == 0 {
                p.put_err(
                    format!("{PROGRAM} supposed to be reproducible but seed not set\n").as_bytes(),
                );
                p.note(&FS_04, "no number of chance is in the result");
            }
        }
        let Some(first) = self.first.as_ref().filter(|_| self.total > 0) else {
            p.put_out(b"0 mri_compile_edits_found\n");
            return Ok(0);
        };
        let line = format!("{} mri_compile_edits_found, saving results to ", self.total);
        p.put_out(&[line.as_bytes(), output, b"\n"].concat());
        let mut out = like(p, first, first.kind, first.nframes)?;
        let threads = p.io_threads();
        store(
            p,
            &mut out,
            0,
            (threads, PIECE),
            || (),
            |(), k, to| {
                for (to, &kind) in to.iter_mut().zip(&self.kinds[k..]) {
                    *to = f32::from(kind);
                }
            },
        )?;
        let table = table();
        out.ct = Some(table.clone());
        let mut unwritten = p.write_named(&mut out, output)? != 0;
        let name = self.name(p, "mri_compile_edits_LUT");
        unwritten |= p.ctab_write_file_ascii(&table, &name) != 0;
        p.put_out(&[b"Colortable saved to ", &name[..], b" :\n"].concat());
        p.ctab_print_ascii(&table);
        p.put_out(b"Edits can be viewed with command:\n");
        p.put_out(
            &[
                b"tkmedit ",
                subject,
                b" T1.mgz -segmentation ",
                output,
                b" ",
                &name,
                b"\n",
            ]
            .concat(),
        );
        if unwritten {
            let fix = p.mode().fix();
            p.note(&FS_2088, if fix { "status 1" } else { "status 0" });
            return Ok(i32::from(fix));
        }
        Ok(0)
    }
}

/// How many voxels each kind has.
type Counts = [usize; KINDS.len()];

fn both(a: Counts, b: Counts) -> Counts {
    std::array::from_fn(|k| a[k] + b[k])
}

/// `each` on every piece of the kinds, and how many there are then of each.
fn counted(threads: usize, kinds: &mut [u8], each: impl Fn(usize, &mut [u8]) + Sync) -> Counts {
    let some = |(k, to): (usize, &mut [u8])| -> Counts {
        each(k * PIECE, to);
        let mut counts = Counts::default();
        to.iter().for_each(|&kind| counts[usize::from(kind)] += 1);
        counts
    };
    parallel(threads, || {
        let pieces = kinds.par_chunks_mut(PIECE).enumerate();
        pieces.map(some).reduce(Counts::default, both)
    })
}

/// Every volume must have the first one's size.
fn same_size(p: &mut Process, m: &Mri, first: &Mri) -> Result<(), Stop> {
    let size = |m: &Mri| {
        [
            ("height", m.geom.height),
            ("width", m.geom.width),
            ("depth", m.geom.depth),
        ]
    };
    for ((what, a), (_, b)) in size(m).into_iter().zip(size(first)) {
        if a != b {
            let head = format!("-MRIcheckVolDims: volume1 {what}={a} != volume2 {what}={b}.\n");
            let what = [b"ERROR: ", &p.progname[..], head.as_bytes()].concat();
            p.error_exit(codes::BAD_PARM, &what)?;
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}

/// The colour table of the kinds.
fn table() -> ColorTable {
    let entry = |(name, [r, g, b]): (&str, [i32; 3])| {
        let rgbai = [r, g, b, 255];
        Some(ColorTableEntry {
            name: name.into(),
            rgbai,
            rgbaf: rgbai.map(|v| narrow(f64::from(v) / 255.0)),
            ..Default::default()
        })
    };
    ColorTable {
        entries: KINDS.into_iter().map(entry).collect(),
        fname: b"none".to_vec(),
        version: 2,
        ..Default::default()
    }
}
