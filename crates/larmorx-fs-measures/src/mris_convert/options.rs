// SPDX-License-Identifier: Apache-2.0
//! The command line of `mris_convert` (`specs/mris_convert.md` §1).

use larmorx_core::defects::FS_1962;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::surface::no_geometry;

use super::{HELP, PROGRAM, at_once};

/// A place's way to scanner coordinates or back by the volume's centre alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Centre {
    Added,
    Subtracted,
}

#[derive(Default)]
pub(super) struct Options {
    pub overlays: Vec<Vec<u8>>,
    pub merge: bool,
    pub split: bool,
    pub folder: Option<Vec<u8>>,
    pub annotation: Option<Vec<u8>>,
    pub table: Option<Vec<u8>>,
    pub array: Option<i32>,
    pub no_table: bool,
    pub statistics: Option<Vec<u8>>,
    pub label: Option<(Vec<u8>, Vec<u8>)>,
    pub label_values: Option<Vec<u8>>,
    pub volume: Option<Vec<u8>>,
    pub patch: bool,
    pub original: Option<Vec<u8>>,
    pub normals: bool,
    pub neighbours: bool,
    pub places: bool,
    pub to_scanner: bool,
    pub to_tkregister: bool,
    pub centre: Option<Centre>,
    pub other: Option<Box<Surface>>,
    pub geometry: Option<Box<VolGeom>>,
    pub no_geometry: bool,
    pub center: bool,
    pub reversed: bool,
    pub upsample: Option<[i32; 2]>,
    pub scale: f32,
    pub rescale: bool,
    pub talairach: Option<Vec<u8>>,
    pub no_commands: bool,
    pub union: bool,
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// FS-1962: a value that is read at once and is not there.
pub(super) fn lacking(p: &mut Process, option: &[u8], what: &str) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_1962, "FreeSurfer's crash");
        return Stop::Exit(139);
    }
    p.note(&FS_1962, "an error");
    let t = [
        PROGRAM,
        b": option ",
        option,
        b" needs ",
        what.as_bytes(),
        b"\n",
    ]
    .concat();
    p.put_err(&t);
    Stop::Exit(1)
}

/// The options, and the files after them.
pub(super) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first()
        && arg.starts_with(b"-")
    {
        rest = after;
        // (a value that is looked at later may be missing)
        let mut later = || {
            let v = rest.first().cloned();
            rest = rest.get(1..).unwrap_or_default();
            v
        };
        let name = arg.to_ascii_lowercase();
        match &name[..] {
            b"--help" => return Err(help(p)),
            b"--version" => {
                let line = Process::version_line(PROGRAM);
                p.put_err(&[&line[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
            b"--annot" => o.annotation = later(),
            b"--ctab" => o.table = later(),
            b"--parcstats" => o.statistics = later(),
            b"--labelstats" => o.label_values = later(),
            b"--giftioutdir" => o.folder = later(),
            b"--label" => o.label = later().zip(later()),
            b"--mergegifti" => o.merge = true,
            b"--splitgifti" => o.split = true,
            b"--no-writect" => o.no_table = true,
            b"--combinesurfs" => o.union = true,
            b"--delete-cmds" => o.no_commands = true,
            b"--remove-vol-geom" => o.no_geometry = true,
            b"--left-right-rev" => o.reversed = true,
            b"--center" => {
                o.center = true;
                p.put_out(b"centering surface\n");
            }
            b"--to-scanner" | b"--userealras" => {
                o.to_scanner = true;
                o.centre = None;
            }
            b"--to-tkr" | b"--usesurfras" => {
                o.to_tkregister = true;
                o.centre = None;
            }
            b"--cras_add" | b"--cras_correction" => {
                (o.to_scanner, o.to_tkregister) = (false, false);
                o.centre = Some(Centre::Added);
            }
            b"--cras_subtract" | b"--cras_remove" => {
                (o.to_scanner, o.to_tkregister) = (false, false);
                o.centre = Some(Centre::Subtracted);
            }
            b"--da_num" => {
                let v = later().ok_or_else(|| lacking(p, arg, "a number"))?;
                o.array = Some(atoi(&v));
            }
            b"--upsample" => {
                let (Some(n), Some(k)) = (later(), later()) else {
                    return Err(lacking(p, arg, "how many times, and an order"));
                };
                o.upsample = Some([atoi(&n), atoi(&k)]);
            }
            b"--to-surf" => {
                let v = later().ok_or_else(|| lacking(p, arg, "a surface"))?;
                let Some(s) = mris_read(p, &v, true)? else {
                    return Err(Stop::Exit(1));
                };
                o.other = Some(Box::new(s));
            }
            b"--vol-geom" => {
                let v = later().ok_or_else(|| lacking(p, arg, "a volume"))?;
                let Some(m) = p.mri_read_header(&v, ftype::UNKNOWN)? else {
                    return Err(Stop::Exit(1));
                };
                let mut g = no_geometry();
                p.copy_vol_geom_from_mri(&m, &mut g);
                o.geometry = Some(Box::new(g));
            }
            _ if at_once::is(&name) => return Err(Stop::Exit(at_once::run(p, arg, &name, rest)?)),
            _ if name.starts_with(b"--") => return Err(unknown(p, arg)),
            _ => match name.get(1) {
                Some(b'c') => {
                    let end = rest.iter().position(|w| w.starts_with(b"--"));
                    let n = end.unwrap_or(usize::MAX).min(rest.len().saturating_sub(2));
                    o.overlays.extend_from_slice(&rest[..n]);
                    rest = &rest[n..];
                }
                Some(b'f') => o.volume = later(),
                Some(b'o') => o.original = later(),
                Some(b't') => o.talairach = later(),
                Some(b'p') => o.patch = true,
                Some(b'n') => o.normals = true,
                Some(b'v') => o.neighbours = true,
                Some(b'a') => o.places = true,
                Some(b'r') => o.rescale = true,
                Some(b's') => {
                    let v = later().ok_or_else(|| lacking(p, arg, "a number"))?;
                    o.scale = atof(&v) as f32;
                }
                Some(b'?' | b'u' | b'h') => return Err(help(p)),
                _ => return Err(unknown(p, arg)),
            },
        }
    }
    Ok((o, rest))
}

fn unknown(p: &mut Process, arg: &[u8]) -> Stop {
    p.put_err(&[b"unknown option ", arg, b"\n"].concat());
    Stop::Exit(1)
}

fn is_gifti(name: &[u8]) -> bool {
    name.to_ascii_lowercase().ends_with(b".gii")
}

impl Options {
    /// What does not go together: the message about it (§1).
    pub fn against(&self, input: &[u8], output: &[u8]) -> Option<&'static str> {
        let list = [
            (
                self.overlays.len() > 1 && !self.merge,
                "more than one overlay are specified. Use --mergegifti to combine them into single GIFTI output.",
            ),
            (
                self.merge && !is_gifti(output),
                "--mergegifti only works with GIFTI output",
            ),
            (
                self.split && !is_gifti(input),
                "--splitgifti only works with GIFTI input",
            ),
            (
                self.split && self.folder.is_none(),
                "use --giftioutdir to specify output directory for generated GIFTI files",
            ),
            (
                self.union && !self.overlays.is_empty(),
                "--combinesurf and -c are mutually exclusive. ",
            ),
            (
                self.to_scanner && self.to_tkregister,
                "--to-scanner/--userealras and --to-tkr/--usesurfras are mutually exclusive. ",
            ),
            (
                self.talairach.is_some() && !self.overlays.is_empty(),
                "cannot specify -t and -c",
            ),
            (
                self.label_values.is_some() && self.label.is_none(),
                "cannot specify --labelstats without --label",
            ),
            (
                self.statistics.is_some() && self.annotation.is_none(),
                "cannot specify --parcstats without --annot",
            ),
        ];
        list.into_iter().find(|q| q.0).map(|q| q.1)
    }
}
