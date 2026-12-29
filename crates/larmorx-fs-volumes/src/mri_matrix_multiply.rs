// SPDX-License-Identifier: Apache-2.0
//! `mri_matrix_multiply` (`specs/freesurfer-classic-small.md` §2): the product of matrices from files, written to files.

use larmorx_core::cscan::{is_c_space, strtof};
use larmorx_core::defects::{FS_1675, FS_1676, FS_1677, FS_1678};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::{Process, Stop};

use crate::ends::{CRASHED, crash};
use crate::input::contents;
use crate::text::{floats, four_rows};
use crate::transform::inverse;

const USAGE: &[u8] = include_bytes!("mri_matrix_multiply.help.txt");
const WHO: &[u8] = b"mri_matrix_multiply: ";
/// The first line of MINC's text that is followed by the numbers starts so.
const NUMBERS_FOLLOW: &[u8] = b"Linear_Transform";

/// The command line's settings.
#[derive(Default)]
struct Options<'a> {
    verbose: bool,
    fsl: bool,
    signs: bool,
    subject: Option<&'a [u8]>,
    /// The matrices, and whether each is inverted (no name: a last word without its value).
    inputs: Vec<(Option<&'a [u8]>, bool)>,
    outputs: Vec<Option<&'a [u8]>>,
}

/// A register.dat's first four words.
#[derive(Clone, Default)]
struct Registration {
    subject: Vec<u8>,
    numbers: [f32; 3],
}

/// A matrix's kind of file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Register,
    Minc,
    Fsl,
    Other,
}

/// The matrices as FreeSurfer has them, whose files' gaps keep the numbers of the matrix before, and as they should be.
#[derive(Clone)]
struct Held {
    theirs: Matrix,
    ours: Matrix,
}

fn say(p: &mut Process, what: &[&[u8]]) {
    p.put_err(&[WHO, &what.concat(), b"\n"].concat());
}

/// A message and the end of the program.
fn leave(p: &mut Process, what: &[&[u8]]) -> Stop {
    say(p, what);
    exiting(p)
}

fn exiting(p: &mut Process) -> Stop {
    say(p, &[b"exiting..."]);
    Stop::Exit(1)
}

fn usage(p: &mut Process) -> Stop {
    p.put_err(USAGE);
    Stop::Exit(1)
}

fn square() -> Matrix {
    Matrix::zeros(4, 4, MATRIX_REAL)
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, b"mri_matrix_multiply");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    if args.is_empty() {
        return Err(usage(p));
    }
    let o = options(p, args);
    if o.inputs.is_empty() {
        say(p, &[b"no input files specified"]);
        return Err(usage(p));
    }
    if o.outputs.is_empty() {
        say(p, &[b"no output files specified"]);
        return Err(usage(p));
    }
    let lacking = |k: usize| [&b"-im"[..], b"-iim"][k];
    let mut held = Held {
        theirs: square(),
        ours: square(),
    };
    let mut product = Held {
        theirs: identity(),
        ours: identity(),
    };
    let mut registration = None;
    for &(name, inverted) in &o.inputs {
        let Some(name) = name else {
            let what = [WHO, lacking(usize::from(inverted)), b" needs a file"];
            return Err(crash(p, &FS_1677, &what));
        };
        read(p, &o, name, &mut held, &mut registration)?;
        let mut factor = held.clone();
        if inverted {
            if o.verbose {
                p.put_out(b"inverting matrix\n");
            }
            factor = turned(p, &held, name)?;
            // (inverted in place: the next file's gaps keep the inverse's numbers)
            held.theirs = factor.theirs.clone();
        }
        product.theirs = times(p, &product.theirs, &factor.theirs)?;
        product.ours = times(p, &product.ours, &factor.ours)?;
    }
    if o.signs {
        signs(&mut product.theirs);
        signs(&mut product.ours);
    }
    for name in &o.outputs {
        let Some(name) = name else {
            return Err(crash(p, &FS_1677, &[WHO, b"-om needs a file"]));
        };
        write(p, &o, name, &product, registration.as_ref());
    }
    Ok(0)
}

/// The options; a word that is none is told and passed over.
fn options<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Options<'a> {
    let mut o = Options::default();
    let mut rest = args.iter();
    while let Some(word) = rest.next() {
        match &word[..] {
            b"-v" => o.verbose = true,
            b"-fsl" => o.fsl = true,
            b"-bin" => o.signs = true,
            b"-s" => o.subject = rest.next().map(Vec::as_slice),
            b"-im" | b"-iim" => o
                .inputs
                .push((rest.next().map(Vec::as_slice), word.len() > 3)),
            b"-om" => o.outputs.push(rest.next().map(Vec::as_slice)),
            _ => say(p, &[b"unknown option ", word]),
        }
    }
    o
}

fn identity() -> Matrix {
    let mut m = square();
    for i in 1..=4 {
        m.set(i, i, 1.0);
    }
    m
}

fn form(o: &Options, name: &[u8]) -> Form {
    if o.fsl {
        return Form::Fsl;
    }
    match name.last_chunk::<4>() {
        Some(b".dat" | b".reg") => Form::Register,
        Some(b".xfm") => Form::Minc,
        _ => Form::Other,
    }
}

/// A file's matrix into `held`.
fn read(
    p: &mut Process,
    o: &Options,
    name: &[u8],
    held: &mut Held,
    registration: &mut Option<Registration>,
) -> Result<(), Stop> {
    let form = form(o, name);
    if form == Form::Other {
        return matlab(p, o, name, held);
    }
    let Ok(text) = contents(name) else {
        return Err(leave(p, &[b"error opening file ", name]));
    };
    if o.verbose {
        let what: &[u8] = match form {
            Form::Register => b"reading transform from .dat file ",
            Form::Minc => b"reading transform from .xfm file ",
            _ => b"reading matrix from fsl file ",
        };
        p.put_out(&[what, name, b"\n"].concat());
    }
    parse(p, form, name, &text, held, registration)
}

/// The numbers of a file's text; those it lacks stay the last matrix's (FS-1678: an error by default).
fn parse(
    p: &mut Process,
    form: Form,
    name: &[u8],
    text: &[u8],
    held: &mut Held,
    registration: &mut Option<Registration>,
) -> Result<(), Stop> {
    let mut rest = text;
    let mut whole = true;
    let rows = if form == Form::Minc { 3 } else { 4 };
    if form == Form::Register {
        let r = registration.get_or_insert_default();
        rest = rest.trim_ascii_start();
        let end = rest
            .iter()
            .position(|&c| is_c_space(c))
            .unwrap_or(rest.len());
        if end > 0 {
            r.subject = rest[..end].to_vec();
        }
        whole &= end > 0;
        rest = &rest[end..];
        for v in &mut r.numbers {
            whole &= number(&mut rest, v);
        }
    } else if form == Form::Minc {
        loop {
            if rest.is_empty() {
                return Err(leave(p, &[b"premature EOF in file ", name]));
            }
            let end = rest
                .iter()
                .position(|&c| c == b'\n')
                .map_or(rest.len(), |k| k + 1);
            let (line, after) = rest.split_at(end);
            rest = after;
            if line.starts_with(NUMBERS_FOLLOW) {
                break;
            }
        }
    }
    for r in 1..=rows {
        for c in 1..=4 {
            let mut v = held.theirs.at(r, c);
            whole &= number(&mut rest, &mut v);
            held.theirs.set(r, c, v);
        }
    }
    held.ours = held.theirs.clone();
    if rows == 3 {
        // FS-1675
        for (c, v) in (1..).zip([0.0, 0.0, 0.0, 1.0]) {
            held.ours.set(4, c, v);
        }
    }
    partial(p, whole, name)
}

/// The next number of a text, as C's `%f` reads it; what is none stays, and so do the ones after it.
fn number(rest: &mut &[u8], to: &mut f32) -> bool {
    let text = &rest[rest
        .iter()
        .position(|&c| !is_c_space(c))
        .unwrap_or(rest.len())..];
    let (v, used) = strtof(text);
    if used > 0 {
        *to = v;
        *rest = &text[used..];
    }
    used > 0
}

/// FS-1678: a file that does not hold a whole matrix.
fn partial(p: &mut Process, whole: bool, name: &[u8]) -> Result<(), Stop> {
    if whole {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(
            &FS_1678,
            "the numbers a file lacks are those of the matrix read before it",
        );
        return Ok(());
    }
    p.note(&FS_1678, "an error");
    Err(leave(p, &[b"no whole matrix in file ", name]))
}

/// A matrix from a MATLAB file.
fn matlab(p: &mut Process, o: &Options, name: &[u8], held: &mut Held) -> Result<(), Stop> {
    let Some(m) = p.matlab_read(name)? else {
        let what = b"unknown input matrix file type for file ";
        p.put_out(&[WHO, what, name, b"\n"].concat());
        return Err(exiting(p));
    };
    if o.verbose {
        p.put_out(&[b"---------- ", name, b" ------------\n"].concat());
        p.matrix_print(Some(false), Some(&m), 5);
    }
    // (a larger one is passed over, the last matrix kept)
    if m.rows <= 4 && m.cols <= 4 {
        for r in 1..=m.rows {
            for c in 1..=m.cols {
                held.theirs.set(r, c, m.at(r, c));
            }
        }
    }
    held.ours = held.theirs.clone();
    partial(p, (m.rows, m.cols) == (4, 4), name)
}

/// A matrix's text for [`fsl_product`].
pub(crate) struct Given<'a> {
    pub name: &'a [u8],
    pub text: &'a [u8],
    pub inverted: bool,
}

/// `mri_matrix_multiply -fsl` of texts: the product's four rows; none (with `reproduce`) where a matrix has no inverse.
pub(crate) fn fsl_product(p: &mut Process, files: &[Given]) -> Result<Option<Vec<u8>>, Stop> {
    let mut held = Held {
        theirs: square(),
        ours: square(),
    };
    let mut product = identity();
    for f in files {
        parse(p, Form::Fsl, f.name, f.text, &mut held, &mut None)?;
        if f.inverted {
            match turned(p, &held, f.name) {
                Ok(inverse) => held = inverse,
                Err(Stop::Exit(0)) => return Ok(None),
                Err(stop) => return Err(stop),
            }
        }
        product = times(p, &product, &held.theirs)?;
    }
    Ok(Some(four_rows("%f %f %f %f\n", &product)))
}

/// The inverses of a file's matrix; FS-1676 for one without.
fn turned(p: &mut Process, held: &Held, name: &[u8]) -> Result<Held, Stop> {
    let mut pair = [None, None];
    for (to, m) in pair.iter_mut().zip([&held.theirs, &held.ours]) {
        *to = inverse(p, Some(m))?;
    }
    if p.mode().reproduce() && pair[0].is_none() {
        p.note(
            &FS_1676,
            "status 0 (FreeSurfer's message names what lies in its memory)",
        );
        say(p, &[b"couldn't invert matrix from file (null)"]);
        return Err(Stop::Exit(0));
    }
    let [theirs, Some(ours)] = pair else {
        if p.mode().reproduce() {
            // (not met by FreeSurfer)
            let theirs = pair[0].take().ok_or(CRASHED)?;
            return Ok(Held {
                ours: theirs.clone(),
                theirs,
            });
        }
        p.note(&FS_1676, "an error that names the file");
        say(p, &[b"couldn't invert matrix from file ", name]);
        return Err(Stop::Exit(1));
    };
    if theirs.is_none() {
        // FS-1675's fourth row: FreeSurfer ends here
        p.note(&FS_1675, "the fourth row 0 0 0 1");
    }
    Ok(Held {
        theirs: theirs.unwrap_or_else(|| ours.clone()),
        ours,
    })
}

fn times(p: &mut Process, a: &Matrix, b: &Matrix) -> Result<Matrix, Stop> {
    match p.matrix_multiply(Some(a), Some(b), None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// `-bin`: 1, -1 or 0 for each number of the first three rows and columns.
fn signs(m: &mut Matrix) {
    for r in 1..=3 {
        for c in 1..=3 {
            let v = m.at(r, c);
            m.set(
                r,
                c,
                if v > 0.5 {
                    1.0
                } else if v < -0.5 {
                    -1.0
                } else {
                    0.0
                },
            );
        }
    }
}

/// The product written to a file.
fn write(
    p: &mut Process,
    o: &Options,
    name: &[u8],
    product: &Held,
    registration: Option<&Registration>,
) {
    let form = form(o, name);
    let register = matches!(name.last_chunk::<4>(), Some(b".dat"));
    if form == Form::Other || (form == Form::Register && !register) {
        say(p, &[b"unknown output matrix file type for file ", name]);
        return;
    }
    let Ok(mut file) = CFile::open(name, b"w") else {
        say(p, &[b"error opening file ", name]);
        return;
    };
    if o.verbose {
        let what: &[u8] = match form {
            Form::Register => b"writing transform to .dat file ",
            Form::Minc => b"writing transform to .xfm file ",
            _ => b"writing transform to fsl file ",
        };
        p.put_out(&[what, name, b"\n"].concat());
    }
    let mut head = Vec::new();
    if form == Form::Register {
        let Some(r) = registration else {
            say(
                p,
                &[b"extra parameters for .dat file ", name, b" undefined"],
            );
            say(p, &[b"(not writing this file)"]);
            let _ = file.close();
            return;
        };
        head.extend_from_slice(o.subject.unwrap_or(&r.subject));
        head.extend_from_slice(&floats("\n%f\n%f\n%f\n", &r.numbers));
    }
    let [theirs, ours] = [&product.theirs, &product.ours].map(|m| match form {
        Form::Minc => minc(m),
        Form::Register => [four_rows("%f %f %f %f\n", m), b"round\n".to_vec()].concat(),
        _ => four_rows("%f %f %f %f\n", m),
    });
    let fix = p.mode().fix();
    if theirs != ours {
        let how = if fix {
            "the fourth row 0 0 0 1"
        } else {
            "the fourth row of the matrix read before (0 0 0 0 for the first)"
        };
        p.note(&FS_1675, how);
    }
    file.write_bytes(&[&head[..], if fix { &ours } else { &theirs }].concat());
    let _ = file.close();
}

/// MINC's text of the first three rows.
fn minc(m: &Matrix) -> Vec<u8> {
    let mut out = b"MNI Transform File\n% Generated by mri_matrix_multiply\n\nTransform_Type = Linear;\nLinear_Transform =\n".to_vec();
    for r in 1..=3 {
        out.extend_from_slice(&floats("   %e %e %e %e", &[1, 2, 3, 4].map(|c| m.at(r, c))));
        out.extend_from_slice(if r == 3 { b";\n" } else { b"\n" });
    }
    out
}
