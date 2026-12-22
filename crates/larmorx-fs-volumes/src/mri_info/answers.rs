// SPDX-License-Identifier: Apache-2.0
//! The questions `mri_info` answers (`specs/mri_info.md` §3.2), in the order it tests them: the
//! first one asked decides an input's output, but for the scan parameters and the type, which are
//! printed together.

use larmorx_core::defects::FS_1146;
use larmorx_fs_core::labels::ctabtext::table_text;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::geom::DIAG_INFO;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::{mul32, narrow, widen};
use larmorx_fs_core::{Process, Stop};

use super::report::{degrees, orientation};
use super::voxels::{entropy, stats, voxel, voxel_sum};
use super::{Answers, Options, inverted};
use crate::input::is_conformed;
use crate::text::{doubles, floats, four_rows};

/// A question about a volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    Dump,
    Tr,
    Te,
    Ti,
    Fa,
    Fad,
    IsOneMm,
    Conformed,
    ConformedToMin,
    Type,
    Pedir,
    ColumnSize,
    RowSize,
    SliceSize,
    YSize,
    ZSize,
    VoxelVolume,
    Columns,
    Rows,
    Slices,
    Dimensions,
    Sizes,
    SmallestSize,
    Dof,
    Frames,
    MiddleFrame,
    ColumnCosines,
    RowCosines,
    SliceCosines,
    CentreRas,
    Centre,
    FirstVoxel,
    Determinant,
    VoxToRas,
    RasGood,
    RasToVox,
    VoxToTkr,
    TkrToVox,
    TkrToScanner,
    ScannerToTkr,
    VoxToFsl,
    Orientation,
    SliceDirection,
    AutoAlign,
    OrigRasToVox,
    ColourTable,
    VoxelSum,
    Entropy,
    Stats,
    Voxel,
    Commands,
    Format,
}

/// The options that ask, in lower case (`--voxel` takes arguments: the command line's own).
const QUESTIONS: &[(&str, Ask)] = &[
    ("--dump", Ask::Dump),
    ("--tr", Ask::Tr),
    ("--te", Ask::Te),
    ("--ti", Ask::Ti),
    ("--fa", Ask::Fa),
    ("--flip_angle", Ask::Fa),
    ("--fad", Ask::Fad),
    ("--is-1mm-iso", Ask::IsOneMm),
    ("--conformed", Ask::Conformed),
    ("--conformed-to-min", Ask::ConformedToMin),
    ("--type", Ask::Type),
    ("--pedir", Ask::Pedir),
    ("--cres", Ask::ColumnSize),
    ("--xsize", Ask::ColumnSize),
    ("--rres", Ask::RowSize),
    ("--sres", Ask::SliceSize),
    ("--ysize", Ask::YSize),
    ("--zsize", Ask::ZSize),
    ("--voxvol", Ask::VoxelVolume),
    ("--ncols", Ask::Columns),
    ("--width", Ask::Columns),
    ("--nrows", Ask::Rows),
    ("--height", Ask::Rows),
    ("--nslices", Ask::Slices),
    ("--depth", Ask::Slices),
    ("--dim", Ask::Dimensions),
    ("--res", Ask::Sizes),
    ("--min-res", Ask::SmallestSize),
    ("--dof", Ask::Dof),
    ("--nframes", Ask::Frames),
    ("--mid-frame", Ask::MiddleFrame),
    ("--cdc", Ask::ColumnCosines),
    ("--rdc", Ask::RowCosines),
    ("--sdc", Ask::SliceCosines),
    ("--cras", Ask::CentreRas),
    ("--center", Ask::Centre),
    ("--p0", Ask::FirstVoxel),
    ("--det", Ask::Determinant),
    ("--vox2ras", Ask::VoxToRas),
    ("--ras_good", Ask::RasGood),
    ("--ras2vox", Ask::RasToVox),
    ("--vox2ras-tkr", Ask::VoxToTkr),
    ("--ras2vox-tkr", Ask::TkrToVox),
    ("--tkr2scanner", Ask::TkrToScanner),
    ("--scanner2tkr", Ask::ScannerToTkr),
    ("--vox2ras-fsl", Ask::VoxToFsl),
    ("--orientation", Ask::Orientation),
    ("--ori", Ask::Orientation),
    ("--slicedirection", Ask::SliceDirection),
    ("--autoalign", Ask::AutoAlign),
    ("--orig_ras2vox", Ask::OrigRasToVox),
    ("--ctab", Ask::ColourTable),
    ("--voxvolsum", Ask::VoxelSum),
    ("--entropy", Ask::Entropy),
    ("--stats", Ask::Stats),
    ("--cmds", Ask::Commands),
    ("--format", Ask::Format),
];

/// The question an option (in lower case) asks.
pub(super) fn question(option: &[u8]) -> Option<Ask> {
    QUESTIONS
        .iter()
        .find_map(|&(word, ask)| (word.as_bytes() == option).then_some(ask))
}

/// The questions of a command line.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Asked(u64);

impl Asked {
    pub(super) fn add(&mut self, ask: Ask) {
        self.0 |= 1 << ask as u32;
    }

    pub(super) fn has(self, ask: Ask) -> bool {
        self.0 >> ask as u32 & 1 == 1
    }

    pub(super) fn any(self) -> bool {
        self.0 != 0
    }

    /// Whether an answer needs the voxels, not the header alone.
    pub(super) fn needs_voxels(self) -> bool {
        [Ask::Voxel, Ask::Entropy, Ask::Stats, Ask::VoxelSum]
            .iter()
            .any(|&a| self.has(a))
    }

    /// Whether every answer is in the first bytes of the file: none of the scan parameters, the
    /// tags or the voxels.
    pub(super) fn needs_geometry_only(self) -> bool {
        let more = [
            Ask::Dump,
            Ask::Tr,
            Ask::Te,
            Ask::Ti,
            Ask::Fa,
            Ask::Fad,
            Ask::Pedir,
            // (its line ends with TR)
            Ask::Sizes,
            Ask::AutoAlign,
            Ask::OrigRasToVox,
            Ask::ColourTable,
            Ask::Commands,
        ];
        self.any() && !self.needs_voxels() && !more.iter().any(|&a| self.has(a))
    }

    /// The first of `of` that was asked.
    fn first(self, of: &[Ask]) -> Option<Ask> {
        of.iter().copied().find(|&a| self.has(a))
    }
}

/// The questions one `%g` answers.
type Numbers = &'static [(Ask, fn(&Mri) -> f64)];

/// Answers the questions asked: false when none was (the tag report is then next).
pub(super) fn answer(
    p: &mut Process,
    o: &Options,
    m: &Mri,
    to: &mut Answers,
) -> Result<bool, Stop> {
    let (g, asked) = (&m.geom, o.asked);
    let yes = |b: bool| if b { "yes\n" } else { "no\n" };
    if asked.has(Ask::Dump) {
        let text = dump(p, m)?;
        to.put(p, &text);
        return Ok(true);
    }
    let scan: Numbers = &[
        (Ask::Tr, |m| widen(m.tr)),
        (Ask::Te, |m| widen(m.te)),
        (Ask::Fa, |m| m.flip_angle),
        (Ask::Fad, |m| degrees(m.flip_angle)),
    ];
    let mut answered = false;
    for (ask, value) in scan {
        if asked.has(*ask) {
            to.put(p, &doubles("%g\n", &[value(m)]));
            answered = true;
        }
    }
    if asked.has(Ask::IsOneMm) {
        let one = |s: f32| (widen(s) - 1.0).abs() < 0.001;
        to.put(
            p,
            yes(one(g.xsize) && one(g.ysize) && one(g.zsize)).as_bytes(),
        );
        return Ok(true);
    }
    if asked.has(Ask::Conformed) {
        let conformed = is_conformed(p, g);
        to.put(p, yes(conformed).as_bytes());
        return Ok(true);
    }
    if asked.has(Ask::ConformedToMin) {
        let sizes = g.xsize == g.ysize && g.ysize == g.zsize;
        let counts = g.width == g.height && g.height == g.depth;
        to.put(p, yes(sizes && counts).as_bytes());
        return Ok(true);
    }
    if asked.has(Ask::Type) {
        if let Some(name) = precision(m.kind, true) {
            to.put(p, format!("{name}\n").as_bytes());
        }
        return Ok(true);
    }
    if asked.has(Ask::Ti) {
        to.put(p, &floats("%g\n", &[m.ti]));
        answered = true;
    }
    if answered {
        return Ok(true);
    }
    let mut order = &IN_ORDER[..];
    if p.mode().reproduce() && !asked.has(Ask::Pedir) && asked.first(&COLUMN_TOO).is_some() {
        order = &COLUMN_TOO;
    }
    let Some(ask) = asked.first(order) else {
        return Ok(false);
    };
    let text = one_answer(p, o, m, ask)?;
    match ask {
        Ask::Commands => p.put_out(&text),
        _ => to.put(p, &text),
    }
    Ok(true)
}

/// FS-1146: the questions FreeSurfer takes for that of the column size.
const COLUMN_TOO: [Ask; 2] = [Ask::YSize, Ask::ZSize];

/// The questions that are answered alone, in the order they are tested.
const IN_ORDER: [Ask; 41] = [
    Ask::Pedir,
    Ask::ColumnSize,
    Ask::RowSize,
    Ask::YSize,
    Ask::SliceSize,
    Ask::ZSize,
    Ask::VoxelVolume,
    Ask::Columns,
    Ask::Rows,
    Ask::Slices,
    Ask::Dimensions,
    Ask::Sizes,
    Ask::SmallestSize,
    Ask::Dof,
    Ask::Frames,
    Ask::MiddleFrame,
    Ask::ColumnCosines,
    Ask::RowCosines,
    Ask::SliceCosines,
    Ask::CentreRas,
    Ask::Centre,
    Ask::FirstVoxel,
    Ask::Determinant,
    Ask::VoxToRas,
    Ask::RasGood,
    Ask::RasToVox,
    Ask::VoxToTkr,
    Ask::TkrToVox,
    Ask::TkrToScanner,
    Ask::ScannerToTkr,
    Ask::VoxToFsl,
    Ask::Orientation,
    Ask::SliceDirection,
    Ask::AutoAlign,
    Ask::OrigRasToVox,
    Ask::ColourTable,
    Ask::VoxelSum,
    Ask::Entropy,
    Ask::Stats,
    Ask::Voxel,
    Ask::Commands,
];

/// The answer to one question of [`IN_ORDER`].
fn one_answer(p: &mut Process, o: &Options, m: &Mri, ask: Ask) -> Result<Vec<u8>, Stop> {
    let g = &m.geom;
    let number = |v: f32| floats("%g\n", &[v]);
    let three = |v: [f32; 3]| floats("%g %g %g\n", &v);
    let count = |n: i32| format!("{n}\n").into_bytes();
    let matrix = |m: &Matrix| four_rows("%10.5f %10.5f %10.5f %10.5f \n", m);
    let product = |r: Returned<Matrix>| match r {
        Returned::New(m) => Some(m),
        _ => None,
    };
    Ok(match ask {
        Ask::Pedir => [m.pedir.as_deref().unwrap_or(b"UNKNOWN"), b"\n"].concat(),
        Ask::ColumnSize => number(g.xsize),
        Ask::RowSize => number(g.ysize),
        Ask::SliceSize => number(g.zsize),
        Ask::YSize | Ask::ZSize => {
            let own = if ask == Ask::YSize { g.ysize } else { g.zsize };
            let fix = p.mode().fix();
            if [g.ysize, g.zsize] != [g.xsize; 2] {
                let what = if fix {
                    "the size asked for"
                } else {
                    "the column size"
                };
                p.note(&FS_1146, format!("{what} printed"));
            }
            number(if fix { own } else { g.xsize })
        }
        Ask::VoxelVolume => number(mul32(mul32(g.xsize, g.ysize), g.zsize)),
        Ask::Columns => count(g.width),
        Ask::Rows => count(g.height),
        Ask::Slices => count(g.depth),
        Ask::Dimensions => {
            let (w, h, d) = (g.width, g.height, g.depth);
            format!("{w:<3} {h:<3} {d:<3} {:<3}\n", m.nframes).into_bytes()
        }
        Ask::Sizes => floats(
            "%9.7f %9.7f %9.7f %9.7f\n",
            &[g.xsize, g.ysize, g.zsize, m.tr],
        ),
        Ask::SmallestSize => {
            let least = if g.ysize < g.zsize { g.ysize } else { g.zsize };
            let least = if g.xsize < least { g.xsize } else { least };
            floats("%9.7f\n", &[least])
        }
        Ask::Dof => count(m.dof),
        Ask::Frames => count(m.nframes),
        Ask::MiddleFrame => count(p.nint(f64::from(m.nframes / 2))),
        Ask::ColumnCosines => three(g.x),
        Ask::RowCosines => three(g.y),
        Ask::SliceCosines => three(g.z),
        Ask::CentreRas => three(g.c),
        Ask::Centre => {
            let mut middle = Matrix::zeros(4, 1, MATRIX_REAL);
            for (r, n) in [g.width, g.height, g.depth].into_iter().enumerate() {
                middle.set(r as i32 + 1, 1, narrow((f64::from(n) - 1.0) / 2.0));
            }
            middle.set(4, 1, 1.0);
            let t = p.extract_i_to_r(g)?;
            let at = product(p.matrix_multiply(Some(&t), Some(&middle), None)?);
            at.map_or(Vec::new(), |at| three([1, 2, 3].map(|r| at.at(r, 1))))
        }
        Ask::FirstVoxel => {
            let t = p.extract_i_to_r(g)?;
            three([1, 2, 3].map(|r| t.at(r, 4)))
        }
        Ask::Determinant => {
            let t = p.extract_i_to_r(g)?;
            number(p.matrix_determinant(&t))
        }
        Ask::VoxToRas => matrix(&p.extract_i_to_r(g)?),
        Ask::RasGood => count(g.ras_good_flag),
        Ask::RasToVox => {
            let inverse = p.extract_r_to_i(g)?;
            matrix(&inverted(p, inverse, m)?)
        }
        Ask::VoxToTkr => matrix(&p.vox2ras_tkreg(g)?),
        Ask::TkrToVox => {
            let t = p.vox2ras_tkreg(g)?;
            let inverse = p.inverse_of(&t)?;
            matrix(&inverted(p, inverse, m)?)
        }
        Ask::TkrToScanner => {
            let t = product(p.tkreg_to_scanner(g, None)?);
            matrix(&inverted(p, t, m)?)
        }
        Ask::ScannerToTkr => {
            let t = p.scanner_to_tkreg(g)?;
            matrix(&inverted(p, t, m)?)
        }
        Ask::VoxToFsl => matrix(&p.vox2ras_fsl(g)),
        Ask::Orientation => [&orientation(p, g)[..], b"\n"].concat(),
        Ask::SliceDirection => format!("{}\n", p.slice_direction_name(g)).into_bytes(),
        Ask::AutoAlign => stored(m.auto_align.as_ref(), "No auto align matrix present\n"),
        Ask::OrigRasToVox => stored(m.orig_ras2vox.as_ref(), "No orig ras2vox matrix present\n"),
        Ask::ColourTable => match &m.ct {
            None => Vec::new(),
            Some(t) => {
                if p.gdiag & DIAG_INFO != 0 {
                    let n = t.fname.len();
                    p.put_out(
                        &[
                            b"[DEBUG] CTABprintASCII(): fname = '",
                            &t.fname[..],
                            format!("' ({n} bytes)\n").as_bytes(),
                        ]
                        .concat(),
                    );
                }
                table_text(t)
            }
        },
        Ask::VoxelSum => voxel_sum(p, m)?,
        Ask::Entropy => entropy(p, m)?,
        Ask::Stats => stats(p, m)?,
        Ask::Voxel => voxel(p, m, o.voxel)?,
        Ask::Commands => {
            let mut text = b"\n".to_vec();
            for line in &m.cmdlines {
                text.extend_from_slice(line);
                text.extend_from_slice(b"\n\n");
            }
            text
        }
        Ask::Dump
        | Ask::Tr
        | Ask::Te
        | Ask::Ti
        | Ask::Fa
        | Ask::Fad
        | Ask::IsOneMm
        | Ask::Conformed
        | Ask::ConformedToMin
        | Ask::Type
        | Ask::Format => {
            unreachable!("answered before")
        }
    })
}

/// A matrix the header holds, as FreeSurfer's formatted print writes it (two blanks between two
/// numbers), or the line for none.
pub(super) fn stored(m: Option<&Matrix>, none: &str) -> Vec<u8> {
    match m {
        Some(m) => four_rows("%10f  %10f  %10f  %10f\n", m),
        None => none.as_bytes().to_vec(),
    }
}

/// The type's name in `--dump` and, with `complex`, in `--type`.
pub(super) fn precision(kind: i32, complex: bool) -> Option<&'static str> {
    Some(match kind {
        types::UCHAR => "uchar",
        types::FLOAT => "float",
        types::LONG => "long",
        types::SHORT => "short",
        types::USHRT => "ushrt",
        types::INT => "int",
        types::TENSOR => "tensor",
        types::FLOAT_COMPLEX if complex => "float complex",
        _ => return None,
    })
}

/// `--dump`.
fn dump(p: &mut Process, m: &Mri) -> Result<Vec<u8>, Stop> {
    let g = &m.geom;
    let t = p.extract_i_to_r(g)?;
    let det = p.matrix_determinant(&t);
    let mut text = doubles("FA %g\n", &[degrees(m.flip_angle)]);
    text.extend(floats("TR %g\nTE %g\nTI %g\n", &[m.tr, m.te, m.ti]));
    text.extend(format!("Dim {} {} {} {}\n", g.width, g.height, g.depth, m.nframes).bytes());
    let sizes = [g.xsize, g.ysize, g.zsize, m.tr];
    text.extend(floats("Res %5.3f %5.3f %5.3f %5.3f\n", &sizes));
    text.extend(floats("Det %g\n", &[det]));
    text.extend([b"Orientation ", &orientation(p, g)[..], b"\n"].concat());
    text.extend(format!("SliceDir {}\n", p.slice_direction_name(g)).bytes());
    text.extend(b"Precision ");
    if let Some(name) = precision(m.kind, false) {
        text.extend(format!("{name}\n").bytes());
    }
    Ok(text)
}
