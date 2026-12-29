// SPDX-License-Identifier: Apache-2.0
//! `mris_calc` (`specs/mris_calc.md`): arithmetic on the values of one or two volumes or curvature files,
//! and their statistics.
//!
//! [`program`] reads the command line (§1) and follows FreeSurfer's steps; [`values`] holds the inputs,
//! [`actions`] what is done to each value, [`statistics`] what is said of all.

mod actions;
mod statistics;
mod values;

use std::sync::atomic::Ordering;

use larmorx_core::cscan::{sscanf_i32, strtof};
use larmorx_core::defects::{
    FS_17, FS_119, FS_1119, FS_1120, FS_1121, FS_1122, FS_1123, FS_1124, FS_1125, FS_1126, GLIBC_07,
};
use larmorx_core::math::Libm;
use larmorx_fs_core::clib::{atof, atoi, strerror};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::io::format::type_to_string;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::text::doubles;
use crate::voxels::{PIECE, Reading, in_pieces, like as like_it};
use actions::{ACTIONS, Action, Work};
use statistics::{Statistics, range};
use values::{Kind, Values, place, shape_of};

const PROGRAM: &str = "mris_calc";
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash, and by an abort.
const CRASHED: Stop = Stop::Exit(139);
const ABORTED: Stop = Stop::Exit(134);
/// The program's buffers for a text.
const BUFFER: usize = 65_536;
/// The magic number of a curvature file.
const CURVATURE: i32 = 16_777_215;
/// `EINVAL` and `ERANGE`.
const INVALID: i32 = 22;
const OUT_OF_RANGE: i32 = 34;

#[derive(Default)]
struct Options {
    output: Option<Vec<u8>>,
    label: Option<Vec<u8>>,
    strict: bool,
    verbose: bool,
}

/// One of the program's inputs.
struct Input {
    kind: Option<Kind>,
    values: Values,
}

/// What the output keeps of the files read last.
#[derive(Default)]
struct Last {
    /// A volume without its voxels.
    volume: Option<Box<Mri>>,
    /// A curvature file's faces and values per vertex.
    faces: (i32, i32),
    /// The one reader of all the volumes: it names a voxel that is no number once.
    reader: Reader,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && words.len() <= 1 {
        return Ok(0);
    }
    p.diag_init();
    let (o, names) = parse(p, words.get(1..).unwrap_or_default())?;
    let (first, action, second) = match names {
        [first, action] => (first, action, None),
        [first, action, second] => (first, action, Some(second)),
        _ => {
            let text = b"mris_calc: Insufficient number of arguments.\nYou should specify '<input1> <ACTION> [<input2> | <floatNumber>]'\nUse a '-u' for full usage instructions.";
            p.error_exit(10, text)?;
            return Err(Stop::Exit(10));
        }
    };
    let status = run(p, &o, first, action, second.map(Vec::as_slice))?;
    let peak = p.vm_peak();
    p.put_out(format!("#VMPC# mris_calc VmPeak  {peak}\n").as_bytes());
    Ok(status)
}

/// §1: the options, and the arguments after them.
fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let mut value = |p: &mut Process| -> Result<&'a [u8], Stop> {
            if let Some((value, after)) = rest.split_first() {
                rest = after;
                return Ok(value);
            }
            if p.mode().reproduce() {
                p.note(&FS_1123, "FreeSurfer's crash");
                return Err(CRASHED);
            }
            p.note(&FS_1123, "an error");
            p.put_err(&[b"mris_calc: option '", &arg[..], b"' needs a value\n"].concat());
            Err(Stop::Exit(1))
        };
        let name = name.to_ascii_lowercase();
        match &name[..] {
            b"-output" | [b'o', ..] => o.output = Some(value(p)?.to_vec()),
            b"threads" | b"nthreads" => {
                let n = sscanf_i32(value(p)?).unwrap_or_else(|| {
                    p.note(&FS_1124, "0, in both modes");
                    0
                });
                p.put_out(format!("nthreads {n}\n").as_bytes());
            }
            b"-strictextensions" | [b'e', ..] => o.strict = true,
            b"-version" | [b'v', ..] => {
                p.put_err(b"8.2.0\n");
                return Err(Stop::Exit(1));
            }
            b"-verbosity" => o.verbose = atoi(value(p)?) != 0,
            b"-label" | [b'l', ..] => o.label = Some(value(p)?.to_vec()),
            b"-help" | b"-usage" | [b'u' | b'h' | b'?', ..] => {
                p.put_out(HELP);
                return Err(Stop::Exit(1));
            }
            [b't' | b'-', ..] => {}
            _ => {
                let text = [
                    b"Unknown option '",
                    &arg[..],
                    b"'. Looking for help? Use '-u' instead.\n",
                ];
                p.put_err(&text.concat());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok((o, rest))
}

/// The column printer: the left text to the 50th byte, the right one in brackets to the 30th after it.
fn columns(p: &mut Process, left: &[u8], right: &[u8]) -> Result<(), Stop> {
    let mut line = Vec::new();
    let mut put = |text: &[u8], width: usize| {
        line.resize(line.len() + width.saturating_sub(text.len()), b' ');
        line.extend_from_slice(text);
    };
    if !left.is_empty() {
        put(left, 50);
    }
    if !right.is_empty() {
        if right.len() >= 16_378 && p.mode().reproduce() {
            p.note(&FS_119, "FreeSurfer's abort");
            overflow(p);
            return Err(ABORTED);
        }
        put(&[b" [ ", right, b" ]\n"].concat(), 30);
    }
    p.put_err(&line);
    Ok(())
}

fn overflow(p: &mut Process) {
    p.put_err(b"*** buffer overflow detected ***: terminated\n");
}

/// FreeSurfer's abort for a text longer than its buffer (FS-1119); by default it is used whole.
fn buffer(p: &mut Process, length: usize) -> Result<(), Stop> {
    if length < BUFFER {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1119, "FreeSurfer's abort");
        overflow(p);
        return Err(ABORTED);
    }
    p.note(&FS_1119, "the text is used whole");
    Ok(())
}

/// The program's own error, and its end.
fn failed(p: &mut Process, action: &[u8], error: &str) -> Stop {
    let text = [
        &b"\nmris_calc:\n\tSorry, but I seem to have encountered an error.\n\tWhile "[..],
        action,
        b",\n\t",
        error.as_bytes(),
        b"\n\n",
    ];
    p.put_err(&text.concat());
    Stop::Exit(10)
}

/// FreeSurfer's fatal error `mris_calc: <before>'<name>'<after>`.
fn fatal(p: &mut Process, code: i32, before: &str, name: &[u8], after: &str) -> Stop {
    let text = [before.as_bytes(), name, after.as_bytes()].concat();
    match p.error_exit(code, &text) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(code & 0xff),
    }
}

/// What a name is (§2.1).
enum Named {
    Number,
    File(Kind, i32),
    Unknown,
}

fn identify(p: &mut Process, name: &[u8]) -> Named {
    match std::fs::metadata(larmorx_fs_core::files::path_of(name)) {
        Ok(_) => {}
        Err(e) => {
            p.errno = larmorx_fs_core::io::errno_of(&e);
            let (v, read) = strtof(name);
            if range_error(
                name,
                v == 0.0 || v.is_subnormal(),
                v.is_infinite(),
                f64::from(v),
            ) {
                p.errno = OUT_OF_RANGE;
            }
            if read == name.len() {
                return Named::Number;
            }
        }
    }
    let kind = p.mri_identify(name);
    match kind {
        ftype::UNKNOWN => Named::Unknown,
        ftype::CURV => Named::File(Kind::Curvature, kind),
        _ => Named::File(Kind::Volume, kind),
    }
}

/// Whether the C library sets `errno` for a number read: past the largest one, or below the smallest
/// normal one and rounded.
fn range_error(text: &[u8], tiny: bool, infinite: bool, value: f64) -> bool {
    let word = text.iter().any(|c| matches!(c, b'n' | b'N'));
    let exact = atof(text);
    !word && (infinite || tiny && exact != value)
}

/// §2: an input read. The first one that cannot be read ends the program.
fn read(
    p: &mut Process,
    o: &Options,
    name: &[u8],
    first: bool,
    last: &mut Last,
) -> Result<Input, Stop> {
    let named = identify(p, name);
    let unread = |p: &mut Process| -> Result<Values, Stop> {
        if first {
            let before = "\nmris_calc: could not establish read access to '";
            return Err(fatal(p, -4, before, name, "'.\n"));
        }
        Ok(Values::None)
    };
    let (kind, values) = match named {
        Named::Number if first => (Kind::Number, Values::None),
        Named::Number => {
            let v = atof(name);
            if range_error(name, v == 0.0 || v.is_subnormal(), v.is_infinite(), v) {
                p.errno = OUT_OF_RANGE;
            }
            (Kind::Number, Values::Number(narrow(v)))
        }
        Named::Unknown => {
            buffer(p, name.len() + 17)?;
            let what = [b"accessing file '", name, b"'"].concat();
            let why = "I was unable to identify this file type. Does it exist?";
            return Err(failed(p, &what, why));
        }
        Named::File(Kind::Curvature, _) => {
            let values = match read_curvature(p, o, name, last)? {
                Ok(values) => Values::Curvature(values),
                Err(true) if first => {
                    let (before, after) = (
                        "\nmris_calc: curvature file '",
                        "' has wrong magic number.\n",
                    );
                    return Err(fatal(p, -4, before, name, after));
                }
                Err(_) => unread(p)?,
            };
            (Kind::Curvature, values)
        }
        Named::File(..) => {
            if o.verbose {
                columns(p, b"Reading...", b"")?;
            }
            let read = last.reader.read_named(p, name)?;
            let values = match read {
                None => unread(p)?,
                Some(mut m) => {
                    if o.verbose {
                        columns(p, b"", b"ok")?;
                    }
                    p.put_out(b"Packing\nDone packing\n");
                    p.flush();
                    let voxels = m.voxels.take();
                    last.volume = Some(Box::new(m.clone()));
                    m.voxels = voxels;
                    Values::Volume(Box::new(m))
                }
            };
            (Kind::Volume, values)
        }
    };
    Ok(Input {
        kind: Some(kind),
        values,
    })
}

/// A progress bar's part for the value `i` of `count`.
fn bar(p: &mut Process, o: &Options, title: &[u8], i: usize, count: usize) {
    if !o.verbose {
        return;
    }
    let every = (count as f64 * 0.05) as usize;
    if i == 0 {
        let pad = vec![b' '; 50usize.saturating_sub(title.len())];
        p.put_out(&[&pad[..], title, b" ["].concat());
    }
    if every > 0 && i % every == every - 1 {
        p.put_out(b"#");
    }
    if i + 1 == count {
        p.put_out(b"] [ ok ]\n");
    }
}

/// §2.3: a curvature file's values; what is wrong where it cannot be read: true, its magic number.
fn read_curvature(
    p: &mut Process,
    o: &Options,
    name: &[u8],
    last: &mut Last,
) -> Result<Result<Vec<f32>, bool>, Stop> {
    let mut file = match CFile::open(name, b"r") {
        Ok(file) => file,
        Err(errno) => {
            p.errno = errno;
            return Ok(Err(false));
        }
    };
    let mut magic = 0;
    p.fread3(&mut magic, &mut file);
    if magic != CURVATURE {
        return Ok(Err(true));
    }
    let count = p.fread_int(&mut file);
    last.faces = (p.fread_int(&mut file), p.fread_int(&mut file));
    let Ok(count) = usize::try_from(count) else {
        p.errno = 12;
        let text = b"mris_calc: virtual memory exhausted.";
        p.error_exit(10, text)?;
        return Err(Stop::Exit(10));
    };
    let title = [b"Reading ", name].concat();
    let mut values = Vec::new();
    for i in 0..count {
        values.push(p.fread_float(&mut file));
        bar(p, o, &title, i, count);
    }
    Ok(Ok(values))
}

/// The file `LabelRead` opens for a name, and why it cannot; none when it can.
fn missing_label(name: &[u8]) -> Option<(Vec<u8>, i32)> {
    let there = |name: &[u8]| larmorx_fs_core::files::path_of(name).exists();
    let mut file = name.to_vec();
    if !name.windows(6).any(|w| w == b".label") {
        file.extend_from_slice(b".label");
        if !there(&file) && there(name) {
            file = name.to_vec();
        }
    }
    CFile::open(&file, b"r").err().map(|errno| (file, errno))
}

/// The indices of input 1's values that a label marks (§4.3), and where their results go.
struct Marked {
    from: Vec<usize>,
    to: Vec<usize>,
}

fn read_label(p: &mut Process, o: &Options, name: &[u8], count: usize) -> Result<Marked, Stop> {
    buffer(p, name.len())?;
    if o.verbose {
        columns(p, b"Reading label...", b"")?;
    }
    let label = match missing_label(name) {
        // (the C library's `perror`, the first to write on a standard error open for writing alone, leaves
        // its own `errno` behind: the lines after it name that one)
        Some((file, errno)) if !o.verbose => {
            p.put_err(format!("{}\n", strerror(errno)).as_bytes());
            p.errno = INVALID;
            let text = [b"mris_calc: could not open label file ", &file[..]].concat();
            p.error_printf(codes::NO_FILE, &text);
            None
        }
        _ => p.label_read(None, name)?,
    };
    if o.verbose {
        columns(p, b"", b"ok")?;
    }
    let Some(label) = label else {
        return Err(fatal(
            p,
            -1,
            "mris_calc: could not read label file ",
            name,
            "",
        ));
    };
    let mut marks = vec![false; count];
    let mut outside = false;
    for point in label.points() {
        match usize::try_from(point.vno)
            .ok()
            .and_then(|v| marks.get_mut(v))
        {
            Some(mark) => *mark = true,
            None => outside = true,
        }
    }
    if outside {
        if p.mode().fix() {
            p.note(&FS_1125, "an error");
            let why = "a label point is outside input 1's values.";
            return Err(failed(p, b"reading the label", why));
        }
        p.note(&FS_1125, "such points do not count");
    }
    let from: Vec<usize> = (0..count).filter(|&i| marks[i]).collect();
    let mut to = from.clone();
    if from.last().is_some_and(|&i| i > 1 << 24) {
        if p.mode().reproduce() {
            p.note(&FS_1126, "the indices rounded as FreeSurfer's");
            to.iter_mut().for_each(|i| *i = (*i as f32) as usize);
        } else {
            p.note(&FS_1126, "every index as it is");
        }
    }
    Ok(Marked { from, to })
}

/// §2 to §5.
fn run(
    p: &mut Process,
    o: &Options,
    first: &[u8],
    action: &[u8],
    second: Option<&[u8]>,
) -> Result<i32, Stop> {
    let mut name = o.output.clone();
    if let Some(name) = &name {
        buffer(p, name.len())?;
    }
    if o.verbose {
        columns(p, b"Input file 1:", first)?;
        columns(p, b"ACTION:", action)?;
        if let Some(second) = second {
            columns(p, b"Input file 2:", second)?;
        }
        columns(p, b"Output file:", name.as_deref().unwrap_or(b"out"))?;
    }
    let mut last = Last::default();
    let one = read(p, o, first, true, &mut last)?;
    let mut two = Input {
        kind: None,
        values: Values::None,
    };
    if let Some(second) = second {
        two = read(p, o, second, false, &mut last)?;
    }
    let count = one.values.count();
    let count_of_two = match two.values {
        Values::Number(_) => count,
        _ => two.values.count(),
    };
    if o.verbose {
        for (which, input, count) in [("1", &one, count), ("2", &two, count_of_two)] {
            let kind: &[u8] = match input.kind {
                Some(Kind::Volume) => b"Volume",
                Some(Kind::Curvature) => b"Curvature",
                Some(Kind::Number) => b"FloatArg",
                None => b"Unknown",
            };
            let line = |what: &str| format!("{what} of input{which}: ").into_bytes();
            columns(p, &line("Size"), (count as i32).to_string().as_bytes())?;
            columns(p, &line("Type"), kind)?;
            if which == "1" {
                columns(p, b"ACTION:", action)?;
            }
        }
    }
    // §3
    if count == 0 {
        let why = "it seems that the input file has no contents.";
        return Err(failed(p, b"checking input 1", why));
    }
    let mut apart = false;
    if second.is_some() {
        let mut same = count_of_two == count;
        if let (Values::Volume(a), Values::Volume(b)) = (&one.values, &two.values)
            && same
            && shape_of(a) != shape_of(b)
        {
            if p.mode().reproduce() {
                p.note(&FS_1121, "the values combined in FreeSurfer's order");
                apart = true;
            } else {
                p.note(&FS_1121, "an error");
                same = false;
            }
        }
        if !same {
            let why = "I found a size mismatch, i.e. len(input1)!=len(input2)";
            return Err(failed(p, b"checking on input filetype sizes", why));
        }
        if two.kind != Some(Kind::Number) && two.kind != one.kind {
            let why = "it seems that you specified incompatible types.";
            return Err(failed(p, b"checking on input filetypes", why));
        }
    }
    let kind = one.kind.unwrap_or(Kind::Volume);
    let ending: &[u8] = if kind == Kind::Volume {
        b".mgz"
    } else {
        b".crv"
    };
    let named = name.is_some();
    let mut name = name.take().unwrap_or_else(|| [b"out", ending].concat());

    let marked = match &o.label {
        Some(label) => Some(read_label(p, o, label, count)?),
        None => None,
    };
    let known = ACTIONS.iter().find(|(n, _)| *n == action);
    let says = matches!(
        action,
        b"stats" | b"size" | b"min" | b"max" | b"mean" | b"std" | b"sum" | b"prod"
    );
    let status = match known {
        _ if says => {
            let s = statistics_of(p, &one.values, marked.as_ref())?;
            say(p, &s, action, named.then_some(&name[..]))?
        }
        _ if action == b"ascii" => {
            if !named {
                name.extend_from_slice(b".ascii");
            }
            write_text(p, o, &one.values, marked.as_ref(), &name)?
        }
        None => {
            if o.verbose {
                p.put_out(b"\n");
            }
            return Err(fatal(p, -4, "Unknown operation ", action, " failed.\n"));
        }
        Some(&(_, act)) => {
            if act.takes_two() && second.is_none() {
                if p.mode().reproduce() {
                    p.note(&FS_1122, "FreeSurfer's crash");
                    return Err(CRASHED);
                }
                p.note(&FS_1122, "an error");
                let why = "this operation needs a second input.";
                return Err(failed(p, b"checking inputs", why));
            }
            if act == Action::Set {
                name = first.to_vec();
            }
            let act = match act {
                Action::Norm(..) => {
                    let s = statistics_of(p, &one.values, marked.as_ref())?;
                    let (least, range) = range(&s);
                    Action::Norm(least, range)
                }
                act => act,
            };
            let output = output_kind(p, o, name, kind)?;
            compute(p, o, act, (one, two), marked, last, output, apart)?
        }
    };
    if o.verbose {
        p.put_out(b"\n");
    }
    Ok(status)
}

fn statistics_of(
    p: &mut Process,
    values: &Values,
    marked: Option<&Marked>,
) -> Result<Statistics, Stop> {
    let mut s = Statistics::new();
    match marked {
        None => values.packed(p, |v| s.add(v))?,
        Some(marked) => s.add(&at(p, values, &marked.from)?),
    }
    Ok(s)
}

/// The values at some of FreeSurfer's indices.
fn at(p: &mut Process, values: &Values, indices: &[usize]) -> Result<Vec<f32>, Stop> {
    Ok(match values {
        Values::Volume(m) => {
            let shape = shape_of(m);
            let whole = shape[0] * shape[1] * shape[2];
            let frames: Result<Vec<Reading>, Stop> =
                (0..shape[3] as i32).map(|f| Reading::of(p, m, f)).collect();
            let frames = frames?;
            let places = indices.iter().map(|&i| place(shape, i));
            places.map(|k| frames[k / whole].at(k % whole)).collect()
        }
        Values::Curvature(v) => indices.iter().map(|&i| v[i]).collect(),
        Values::Number(v) => vec![*v; indices.len()],
        Values::None => Vec::new(),
    })
}

/// §4.4: the statistics said, and each written to `file`.
fn say(p: &mut Process, s: &Statistics, action: &[u8], file: Option<&[u8]>) -> Result<i32, Stop> {
    let mut unwritten = false;
    let mut write = |p: &mut Process, v: f64| {
        let Some(name) = file else {
            return;
        };
        let written = CFile::open(name, b"w").map_err(|errno| p.errno = errno);
        match written {
            Ok(mut f) => {
                put(&mut f, &doubles("%f\n", &[v]));
                let _ = f.close();
            }
            Err(()) => {
                p.put_out(&[b"ERROR: opening ", name, b"\n"].concat());
                unwritten = true;
            }
        }
    };
    let index = |p: &mut Process, i: i64| {
        let rounded = (i as f32) as i64;
        if rounded == i {
            return i;
        }
        if p.mode().reproduce() {
            p.note(&FS_1126, "rounded as FreeSurfer's");
            rounded
        } else {
            p.note(&FS_1126, "every index and count as it is");
            i
        }
    };
    let every = action == b"stats";
    let is = |name: &[u8]| every || action == name;
    let number = |v: f32| doubles("%f", &[f64::from(v)]);
    if is(b"size") {
        // (the one that is written to no file)
        columns(p, b"Size", (s.count as i32).to_string().as_bytes())?;
    }
    for (name, title, (v, i)) in [
        (&b"min"[..], &b"Min@(index)"[..], s.min),
        (b"max", b"Max@(index)", s.max),
    ] {
        if is(name) {
            let i = if name == b"min" { index(p, i) } else { i };
            let text = [&number(v)[..], format!(" ({i})").as_bytes()].concat();
            columns(p, title, &text)?;
            write(p, f64::from(v));
        }
    }
    if is(b"mean") {
        columns(p, b"Mean", &number(s.mean()))?;
        write(p, f64::from(s.mean()));
    }
    if is(b"std") {
        columns(p, b"Std", &number(s.deviation()))?;
        write(p, f64::from(s.deviation()));
    }
    if is(b"sum") {
        columns(p, b"Sum", &number(narrow(s.sum)))?;
        for (title, n) in [
            ("negCount", s.negative),
            ("zeroCount", s.zero),
            ("posCount", s.positive),
        ] {
            let n = index(p, n as i64);
            columns(p, title.as_bytes(), &doubles("%f", &[n as f64]))?;
        }
        write(p, s.sum);
    }
    if is(b"prod") {
        columns(p, b"Prod", &number(narrow(s.product())))?;
        write(p, s.product());
    }
    if unwritten {
        return Ok(not_written(p, file.unwrap_or_default())?.unwrap_or(0));
    }
    Ok(0)
}

/// `fprintf` of a text.
fn put(file: &mut CFile, text: &[u8]) {
    file.fwrite(text, 1, text.len());
}

/// FS-1120: an output that could not be written; none: FreeSurfer goes on.
fn not_written(p: &mut Process, name: &[u8]) -> Result<Option<i32>, Stop> {
    if p.mode().reproduce() {
        p.note(&FS_1120, "exit status 0");
        return Ok(None);
    }
    p.note(&FS_1120, "an error");
    let before = "\nmris_calc: could not establish write access to '";
    Err(fatal(p, -4, before, name, "'.\n"))
}

/// `ascii`: the values, a line each.
fn write_text(
    p: &mut Process,
    o: &Options,
    values: &Values,
    marked: Option<&Marked>,
    name: &[u8],
) -> Result<i32, Stop> {
    let all = match marked {
        None => values.all_packed(p)?,
        Some(marked) => at(p, values, &marked.from)?,
    };
    let title = [b"Saving result to '", name, b"' (type = ASCII)"].concat();
    let mut file = match CFile::open(name, b"w") {
        Ok(file) => file,
        Err(errno) => {
            p.errno = errno;
            p.put_out(&[b"Write error: ", name].concat());
            not_written(p, name)?;
            return Ok(0);
        }
    };
    columns(p, &title, b"")?;
    for (i, &v) in all.iter().enumerate() {
        put(&mut file, &doubles("%f\n", &[f64::from(v)]));
        bar(p, o, &title, i, all.len());
    }
    let _ = file.close();
    columns(p, b"", b"ok")?;
    Ok(0)
}

/// The output: its name, and the type FreeSurfer names.
struct Output {
    name: Vec<u8>,
    kind: i32,
}

/// §5: the output's name with its ending, once it is of the input's kind.
fn output_kind(
    p: &mut Process,
    o: &Options,
    mut name: Vec<u8>,
    input: Kind,
) -> Result<Output, Stop> {
    let own: &[u8] = if input == Kind::Volume {
        b"mgz"
    } else {
        b"crv"
    };
    let add = |name: &mut Vec<u8>, ending: &[u8]| name.extend_from_slice(&[b".", ending].concat());
    let mut ending = p.fio_extension(Some(&name));
    if ending.is_none() {
        add(&mut name, own);
        ending = Some(own.to_vec());
    }
    let ending = ending.unwrap_or_default();
    let input_type = if input == Kind::Volume {
        ftype::MGH
    } else {
        ftype::CURV
    };
    let (mut kind, mut is) = (Some(input), input_type);
    if ending == b"crv" {
        (kind, is) = (Some(Kind::Curvature), ftype::CURV);
    } else {
        let found = match identify(p, &name) {
            Named::Number => Some((Kind::Number, &b"dummy"[..], ftype::UNKNOWN)),
            Named::File(Kind::Curvature, t) => Some((Kind::Curvature, &b"crv"[..], t)),
            Named::File(_, t) => Some((Kind::Volume, &b"mgz"[..], t)),
            Named::Unknown => None,
        };
        match found {
            Some((_, its, t)) if o.strict && its != ending => {
                add(&mut name, its);
                is = t;
            }
            Some((k, _, t)) => (kind, is) = (Some(k), t),
            None if o.strict => add(&mut name, own),
            None => {}
        }
    }
    if kind != Some(input) {
        let why = "it seems there is a type mismatch to the input type.";
        return Err(failed(p, b"checking on output filetype", why));
    }
    Ok(Output { name, kind: is })
}

/// §4.1 and §5: the action on every value, and the output written.
#[allow(clippy::too_many_arguments)]
fn compute(
    p: &mut Process,
    o: &Options,
    action: Action,
    (one, two): (Input, Input),
    marked: Option<Marked>,
    last: Last,
    output: Output,
    apart: bool,
) -> Result<i32, Stop> {
    let work = Work::new(Libm::new(p.mode()), p.mode().reproduce());
    let count = one.values.count();
    let mut volume = match &last.volume {
        Some(like) if matches!(one.values, Values::Volume(_)) => {
            Some(like_it(p, like, types::FLOAT, like.nframes)?)
        }
        _ => None,
    };
    let mut curve = Vec::new();
    // in the memory's order where nothing asks for FreeSurfer's
    match (&one.values, volume.as_mut()) {
        (Values::Volume(a), Some(m)) if marked.is_none() && !apart => {
            let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
            let whole = m.vox_per_vol as usize;
            let mut voxels = m.voxels.take().unwrap_or_default();
            for (f, to) in voxels.chunks_mut((4 * whole).max(1)).enumerate() {
                let a = Reading::of(p, a, f as i32)?;
                let (b, fill) = match &two.values {
                    _ if !action.takes_two() => (None, 0.0),
                    Values::Volume(b) => (Some(Reading::of(p, b, f as i32)?), 0.0),
                    Values::Number(v) => (None, *v),
                    Values::Curvature(_) | Values::None => (None, 0.0),
                };
                in_pieces(threads, to.as_chunks_mut::<4>().0, |start, to| {
                    let n = to.len();
                    let (mut first, mut second) = ([0f32; PIECE], [fill; PIECE]);
                    a.read(start, &mut first[..n]);
                    if let Some(b) = &b {
                        b.read(start, &mut second[..n]);
                    }
                    let mut result = [0f32; PIECE];
                    work.apply(action, &first[..n], &second[..n], &mut result[..n]);
                    for (to, v) in to.iter_mut().zip(&result) {
                        *to = v.to_le_bytes();
                    }
                });
            }
            m.voxels = Some(voxels);
        }
        (_, volume) => {
            let indices = |p: &mut Process, v: &Values| match (&marked, v) {
                (Some(marked), v) => at(p, v, &marked.from),
                (None, Values::Number(v)) => Ok(vec![*v; count]),
                (None, v) => v.all_packed(p),
            };
            let first = indices(p, &one.values)?;
            let second = if action.takes_two() {
                indices(p, &two.values)?
            } else {
                Vec::new()
            };
            let mut result = vec![0f32; first.len()];
            work.apply(action, &first, &second, &mut result);
            if let Some(marked) = &marked {
                let mut all = vec![0f32; count];
                for (&i, &v) in marked.to.iter().zip(&result) {
                    if let Some(to) = all.get_mut(i) {
                        *to = v;
                    }
                }
                result = all;
            }
            match volume {
                Some(m) => {
                    let shape = shape_of(m);
                    let to = m.voxels.as_deref_mut().unwrap_or_default();
                    let to = to.as_chunks_mut::<4>().0;
                    for (i, v) in result.iter().enumerate() {
                        to[place(shape, i)] = v.to_le_bytes();
                    }
                }
                None => curve = result,
            }
        }
    }
    if work.libm.differed() {
        let what = if p.mode().reproduce() {
            "glibc's last bits"
        } else {
            "correctly rounded"
        };
        p.note(&GLIBC_07, what);
    }
    if work.too_large.load(Ordering::Relaxed) {
        p.note(
            &FS_17,
            "a value no 32-bit integer holds in a bitwise action",
        );
    }
    drop((one, two));
    match volume {
        Some(m) => write_volume(p, m, &output),
        None => write_curvature(p, o, &curve, last.faces, &output),
    }
}

fn write_volume(p: &mut Process, mut m: Mri, output: &Output) -> Result<i32, Stop> {
    p.put_out(b"Unpacking\n");
    p.flush();
    let name = &output.name;
    buffer(p, name.len() + 40)?;
    let of = type_to_string(output.kind);
    let title = [b"Saving result to '", &name[..], b"' (type = ", of, b" )"].concat();
    columns(p, &title, b"")?;
    if p.write_named(&mut m, name)? != 0 {
        columns(p, b"", b"error")?;
        not_written(p, name)?;
        return Ok(0);
    }
    columns(p, b"", b"ok")?;
    Ok(0)
}

/// A curvature file of the new format.
fn write_curvature(
    p: &mut Process,
    o: &Options,
    values: &[f32],
    (faces, per_vertex): (i32, i32),
    output: &Output,
) -> Result<i32, Stop> {
    let name = &output.name;
    let mut file = match CFile::open(name, b"w") {
        Ok(file) => file,
        Err(errno) => {
            p.errno = errno;
            not_written(p, name)?;
            return Ok(0);
        }
    };
    p.fwrite3(CURVATURE, &mut file);
    for n in [values.len() as i32, faces, per_vertex] {
        p.fwrite_int(n, &mut file);
    }
    let title = [
        b"Saving result to '",
        &name[..],
        b"' (type = MRI_CURV_FILE)",
    ]
    .concat();
    columns(p, &title, b"")?;
    for (i, &v) in values.iter().enumerate() {
        p.fwrite_float(v, &mut file);
        bar(p, o, &title, i, values.len());
    }
    let _ = file.close();
    columns(p, b"", b"ok")?;
    Ok(0)
}
