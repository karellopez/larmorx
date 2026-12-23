// SPDX-License-Identifier: Apache-2.0
//! `lta_convert` (`specs/lta_convert.md`): converts a linear transform between FreeSurfer's,
//! FSL's, MINC's, NiftyReg's, ITK's and tkregister's files and a matrix between voxels.
//!
//! [`program`] reads the command line (§1), [`read`] the input (§2; ITK's text: [`itk`]),
//! [`geometry`] conforms or samples a volume's grid anew (§3) and [`write`] writes the outputs
//! (§5).

mod geometry;
mod itk;
mod read;
mod write;

use larmorx_core::defects::{FS_1159, FS_1160, FS_1164, FS_1168, FS_1170};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::sse::{narrow, widen};
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};

use crate::text::doubles;
use crate::transform::inverse;

/// The end of FreeSurfer's program by an abort, a division by 0 and a crash.
const ABORTED: Stop = Stop::Exit(134);
const DIVIDED_BY_ZERO: Stop = Stop::Exit(136);
const CRASHED: Stop = Stop::Exit(139);

/// What the input file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Lta,
    Fsl,
    Minc,
    Register,
    NiftyReg,
    Itk,
    Voxels,
}

/// The outputs, in the order they are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Output {
    Lta,
    Fsl,
    Minc,
    Register,
    NiftyReg,
    Itk,
    Voxels,
}

/// The options of one of the two volumes.
#[derive(Clone, Debug, Default)]
struct Side {
    volume: Vec<u8>,
    conform: bool,
    keep_directions: bool,
    min_size: bool,
    size: f32,
    /// The factors given: a finer grid goes before a coarser one.
    finer: Option<i32>,
    coarser: Option<i32>,
}

impl Side {
    /// Without options: conformed, it would be to voxels of 1 mm.
    fn new() -> Self {
        Self {
            size: 1.0,
            ..Self::default()
        }
    }
}

/// The command line's settings.
#[derive(Clone, Debug)]
struct Options {
    input: Option<Input>,
    input_name: Vec<u8>,
    /// `--inniftyreg2d`.
    flat: bool,
    outputs: [Vec<u8>; 7],
    src: Side,
    trg: Side,
    subject: Vec<u8>,
    lta_type: i32,
    invert: bool,
    square_root: bool,
}

impl Options {
    /// The file of an output that was asked for.
    fn output(&self, which: Output) -> Option<&[u8]> {
        Some(&self.outputs[which as usize][..]).filter(|n| !n.is_empty())
    }
}

/// What an option does.
#[derive(Clone, Copy)]
enum Act {
    In(Input),
    /// `--inniftyreg2d`.
    InFlat,
    Out(Output),
    Subject,
    Volume,
    Conform,
    ConformDirections,
    ConformMin,
    ConformSize,
    Finer,
    Coarser,
    LtaType(i32),
    Identity,
    Sqrt,
    Invert,
    Help,
}

/// The options: their names without dashes, what they do and, for those with a value, what is
/// printed before and after it. `S` stands for `src` and `trg`, `SIDE` for `source` and `target`.
const OPTIONS: &[(&str, Act, &str, &str)] = &[
    (
        "INLTA",
        Act::In(Input::Lta),
        "--inlta: ",
        " input LTA transform.",
    ),
    (
        "INFSL",
        Act::In(Input::Fsl),
        "--infsl: ",
        " input FSL transform.",
    ),
    (
        "INMNI",
        Act::In(Input::Minc),
        "--inmni: ",
        " input MNI/XFM transform.",
    ),
    (
        "INXFM",
        Act::In(Input::Minc),
        "--inmni: ",
        " input MNI/XFM transform.",
    ),
    (
        "INREG",
        Act::In(Input::Register),
        "--inreg: ",
        " input TK REG transform.",
    ),
    (
        "INNIFTYREG",
        Act::In(Input::NiftyReg),
        "--inniftyreg: ",
        " input NiftyReg transform.",
    ),
    (
        "INRAS",
        Act::In(Input::NiftyReg),
        "--inniftyreg: ",
        " input NiftyReg transform.",
    ),
    (
        "INNIFTYREG2D",
        Act::InFlat,
        "--inniftyreg2d: ",
        " input NiftyReg transform.",
    ),
    (
        "INITK",
        Act::In(Input::Itk),
        "--initk: ",
        " input ITK txt transform.",
    ),
    (
        "INLPS",
        Act::In(Input::Itk),
        "--initk: ",
        " input ITK txt transform.",
    ),
    (
        "INVOX",
        Act::In(Input::Voxels),
        "--invox: ",
        " input source voxel space transform.",
    ),
    ("SUBJECT", Act::Subject, "--s: ", " subject name"),
    (
        "OUTLTA",
        Act::Out(Output::Lta),
        "--outlta: ",
        " output LTA.",
    ),
    (
        "OUTFSL",
        Act::Out(Output::Fsl),
        "--outfsl: ",
        " output FSL matrix.",
    ),
    (
        "OUTMNI",
        Act::Out(Output::Minc),
        "--outmni: ",
        " output MNI/XFM matrix.",
    ),
    (
        "OUTREG",
        Act::Out(Output::Register),
        "--outreg: ",
        " output reg.dat matrix.",
    ),
    (
        "OUTNIFTYREG",
        Act::Out(Output::NiftyReg),
        "--outniftyreg: ",
        " output NiftyReg matrix.",
    ),
    (
        "OUTRAS",
        Act::Out(Output::NiftyReg),
        "--outniftyreg: ",
        " output NiftyReg matrix.",
    ),
    (
        "OUTITK",
        Act::Out(Output::Itk),
        "--outitk: ",
        " output ITK txt matrix.",
    ),
    (
        "OUTLPS",
        Act::Out(Output::Itk),
        "--outitk: ",
        " output ITK txt matrix.",
    ),
    (
        "OUTVOX",
        Act::Out(Output::Voxels),
        "--outvox: ",
        " output source voxel space matrix.",
    ),
    ("REGHEADER", Act::Identity, "--regheader", ""),
    (
        "SQRT",
        Act::Sqrt,
        " !!!!!!! WARNING !!!!!!!!!!\n !!!! MATRIX SQRT not supported yet !!!!!!!!!!\n--sqrt: True ",
        "",
    ),
    (
        "LTAVOX2VOX",
        Act::LtaType(lta_type::LINEAR_VOX_TO_VOX),
        "--ltavox2vox: output LTA as VOX_TO_VOX transform.",
        "",
    ),
    (
        "LTATKREG",
        Act::LtaType(lta_type::REGISTER_DAT),
        "--ltatkreg: output LTA as REGISTER_DAT transform.",
        "",
    ),
    (
        "INVERT",
        Act::Invert,
        "--invert: will invert transform.",
        "",
    ),
    ("HELP", Act::Help, "", ""),
];

/// The options of either volume, after `SRC` or `TRG`.
const SIDE_OPTIONS: &[(&str, Act)] = &[
    ("", Act::Volume),
    ("CONFORM", Act::Conform),
    ("CONFORM-DC", Act::ConformDirections),
    ("CONFORM-MIN", Act::ConformMin),
    ("CONFORM-SIZE", Act::ConformSize),
    ("UPSAMPLE", Act::Finer),
    ("DOWNSAMPLE", Act::Coarser),
];

/// A message on standard error, a line, and the end of the program with status 1.
fn stop(p: &mut Process, message: &[&[u8]]) -> Stop {
    let mut line = message.concat();
    line.push(b'\n');
    p.put_err(&line);
    Stop::Exit(1)
}

fn not_ras(p: &mut Process) -> Stop {
    stop(p, &[b"ERROR: lta should be RAS_TO_RAS by now!!!"])
}

/// FS-1164: a matrix without an inverse. By default an error that names the step.
fn inverted(p: &mut Process, m: Option<Matrix>, step: &str) -> Result<Option<Matrix>, Stop> {
    if m.is_none() {
        if p.mode().fix() {
            p.note(&FS_1164, "an error");
            let what = format!("ERROR {step}: the matrix cannot be inverted");
            return Err(stop(p, &[what.as_bytes()]));
        }
        p.note(&FS_1164, "FreeSurfer goes on without a matrix");
    }
    Ok(m)
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    p.put_out(format!("{VERSION}\n\n").as_bytes());
    let (versions, argv) = p.handle_version_option(argv, b"lta_convert");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    if args.is_empty() {
        p.put_out(include_bytes!("help.txt"));
        return Ok(1);
    }
    let o = parse(p, args)?;
    let mut lta = read::read(p, &o)?;
    if lta.kind != lta_type::LINEAR_RAS_TO_RAS {
        return Err(not_ras(p));
    }
    p.put_out(b" LTA read, type : 1\n");
    p.matrix_print(Some(false), lta.xforms[0].m_l.as_ref(), 5);
    let lt = &mut lta.xforms[0];
    geometry::change(p, &o.src, &mut lt.src)?;
    geometry::change(p, &o.trg, &mut lt.dst)?;
    if o.invert {
        let back = inverse(p, lt.m_l.as_ref())?;
        lt.m_l = inverted(p, back, "--invert")?;
        if lt.src.valid == 0 || lt.dst.valid == 0 {
            let line = "WARNING:********************************************************\n";
            let what = "WARNING: dst or src volume is invalid.  Inverse likely wrong.\n";
            p.put_err([line, what, line].concat().as_bytes());
        }
        let was = lt.dst.clone();
        let src = lt.src.clone();
        p.vg_assign(&mut lt.dst, &src);
        p.vg_assign(&mut lt.src, &was);
    }
    if !o.subject.is_empty() {
        p.put_out(&[b"setting subject to ", &o.subject[..], b"\n"].concat());
        if o.subject.len() >= 1024 {
            p.note(&FS_1168, "the whole name kept");
        }
        lta.subject.clone_from(&o.subject);
    }
    lta.fscale = 0.1;
    write::write(p, &o, &mut lta)?;
    p.put_out(b"lta_convert successful.\n");
    Ok(0)
}

/// An option by its name in capitals, and whether it is the target's.
fn option(name: &[u8]) -> Option<(Act, &'static str, &'static str, bool)> {
    if let Some(&(_, act, before, after)) = OPTIONS.iter().find(|o| o.0.as_bytes() == name) {
        return Some((act, before, after, false));
    }
    let (side, rest) = name.split_at_checked(3)?;
    let target = match side {
        b"SRC" => false,
        b"TRG" => true,
        _ => return None,
    };
    let found = SIDE_OPTIONS.iter().find(|o| o.0.as_bytes() == rest)?;
    Some((found.1, "", "", target))
}

/// §1: the options.
fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        input: None,
        input_name: Vec::new(),
        flat: false,
        outputs: Default::default(),
        src: Side::new(),
        trg: Side::new(),
        subject: Vec::new(),
        lta_type: lta_type::LINEAR_RAS_TO_RAS,
        invert: false,
        square_root: false,
    };
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            if p.mode().fix() {
                p.note(&FS_1170, "an error");
                return Err(unknown(p, arg));
            }
            p.note(&FS_1170, "it and what follows it ignored");
            break;
        };
        rest = after;
        let name = name.strip_prefix(b"-").unwrap_or(name).to_ascii_uppercase();
        let arg = arg.to_ascii_uppercase();
        let Some((act, before, end, target)) = option(&name) else {
            return Err(unknown(p, &arg));
        };
        let (side, s, long) = if target {
            (&mut o.trg, "trg", "target")
        } else {
            (&mut o.src, "src", "source")
        };
        // what is printed, for an option with a value: what comes before and after it
        let said = match act {
            Act::In(_) | Act::InFlat | Act::Out(_) | Act::Subject | Act::Volume => {
                let value = value(p, &arg, &mut rest, ABORTED)?;
                match act {
                    Act::Volume => side.volume.clone_from(value),
                    Act::Subject => o.subject.clone_from(value),
                    Act::Out(which) => o.outputs[which as usize].clone_from(value),
                    _ => {
                        o.input_name.clone_from(value);
                        o.input = Some(match act {
                            Act::In(input) => input,
                            _ => Input::NiftyReg,
                        });
                        o.flat |= matches!(act, Act::InFlat);
                    }
                }
                if matches!(act, Act::Volume) {
                    let end = format!(" {s} image (geometry).");
                    [format!("--{s}: ").as_bytes(), value, end.as_bytes()].concat()
                } else {
                    [before.as_bytes(), value, end.as_bytes()].concat()
                }
            }
            Act::ConformSize => {
                let before = rest;
                let size = narrow(atof(value(p, &arg, &mut rest, CRASHED)?));
                (side.conform, side.size) = (true, size);
                if p.mode().reproduce() {
                    p.note(&FS_1160, "the size is read again as an option");
                    rest = before;
                } else if !rest.is_empty() || before[0].starts_with(b"-") {
                    p.note(&FS_1160, "the options after the size are read");
                }
                let text = format!("--{s}conform-size: %g input {s} conform size.");
                doubles(&text, &[widen(size)])
            }
            Act::Finer | Act::Coarser => {
                let n = atoi(value(p, &arg, &mut rest, CRASHED)?);
                let up = matches!(act, Act::Finer);
                *(if up {
                    &mut side.finer
                } else {
                    &mut side.coarser
                }) = Some(n);
                let which = if up { "up" } else { "down" };
                format!("--{s}{which}sample: {n} input {s} {which}sample factor.").into_bytes()
            }
            Act::Conform => {
                side.conform = true;
                let colons = if target { ":" } else { "::" };
                format!("--{s}conform{colons} will conform {long} geometry.").into_bytes()
            }
            Act::ConformDirections => {
                (side.conform, side.keep_directions) = (true, true);
                format!("--{s}conform-dc:: will keep {long} geometry dc.").into_bytes()
            }
            Act::ConformMin => {
                (side.conform, side.min_size) = (true, true);
                format!("--{s}conform-min:: will conform {long} geometry to min direction size.")
                    .into_bytes()
            }
            Act::LtaType(kind) => {
                o.lta_type = kind;
                before.into()
            }
            Act::Identity => {
                (o.input, o.input_name) = (Some(Input::Lta), b"identity.nofile".to_vec());
                before.into()
            }
            Act::Sqrt => {
                o.square_root = true;
                before.into()
            }
            Act::Invert => {
                o.invert = true;
                before.into()
            }
            Act::Help => {
                p.put_out(include_bytes!("help.txt"));
                return Err(Stop::Exit(1));
            }
        };
        p.put_out(&[&said[..], b"\n"].concat());
    }
    Ok(o)
}

fn unknown(p: &mut Process, arg: &[u8]) -> Stop {
    let line = [
        b"\n\nERROR: Option: ",
        arg,
        b" unknown (see --help) !! \n\n",
    ]
    .concat();
    p.put_err(&line);
    Stop::Exit(1)
}

/// The value of an option, taken from the arguments left; FS-1159 when there is none.
fn value<'a>(
    p: &mut Process,
    arg: &[u8],
    rest: &mut &'a [Vec<u8>],
    end: Stop,
) -> Result<&'a Vec<u8>, Stop> {
    if let Some((v, after)) = rest.split_first() {
        *rest = after;
        return Ok(v);
    }
    if p.mode().fix() {
        p.note(&FS_1159, "an error");
        let what = b" needs a value (see --help) !! \n\n";
        p.put_err(&[b"\n\nERROR: Option: ", arg, what].concat());
        return Err(Stop::Exit(1));
    }
    p.note(&FS_1159, "FreeSurfer's abort or crash");
    if end == ABORTED {
        p.put_err(b"terminate called after throwing an instance of 'std::logic_error'\n");
        p.put_err(b"  what():  basic_string::_M_construct null not valid\n");
    }
    Err(end)
}
