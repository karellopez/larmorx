// SPDX-License-Identifier: Apache-2.0
//! `mri_nu_correct.mni` (`specs/mri_nu_correct.mni.md`): a volume without its slow variation of intensity, by the
//! programs around ANTs' N4 that this crate has, each as FreeSurfer's script calls it, in one process.

use larmorx_core::defects::{FS_1343, FS_1344, FS_2023, FS_2233};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::{as_path, file_exists, path_of};
use larmorx_fs_core::{Process, Stop};

use crate::script::{Script, Through, dirname, folder_here, number, uname, words};

const PROGRAM: &str = "mri_nu_correct.mni";
const HELP: &[u8] = include_bytes!("mri_nu_correct.help.txt");
/// The variable that asks for zeros to be replaced (§2 item 1).
const ZEROS: &str = "FS_ANTS_N4_REPLACE_ZEROS";
/// The flag of `--mask`'s volume that N4 does not know (FS-2233).
const UNKNOWN: &[u8] = b"-x";

/// An option of MNI's N3: the script's flag, N3's own, the value given.
type Passed = (&'static [u8], &'static [u8], Option<Vec<u8>>);

/// What the command line asks for (§2).
struct Settings {
    input: Option<Vec<u8>>,
    output: Option<Vec<u8>>,
    mask: Option<Vec<u8>>,
    dilate: Option<Vec<u8>>,
    n4: bool,
    n3: bool,
    bytes: bool,
    /// The replace-zeros flag's word.
    zeros: Vec<u8>,
    threads: Option<Vec<u8>>,
    repetitions: Vec<u8>,
    /// MNI N3's own options, with their names there, in the script's order.
    passed: [Passed; 6],
    uchar: Option<Vec<u8>>,
    smallest: bool,
    float: bool,
    rescale: bool,
    folder: Option<Vec<u8>>,
    cleanup: bool,
    log: Option<Vec<u8>>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            input: None,
            output: None,
            mask: None,
            dilate: None,
            n4: false,
            n3: false,
            bytes: true,
            zeros: b"0".to_vec(),
            threads: None,
            repetitions: b"1".to_vec(),
            passed: [
                (b"--proto-iters", b"-iterations", None),
                (b"--stop", b"-stop", None),
                (b"--distance", b"-distance", None),
                (b"--fwhm", b"-fwhm", None),
                (b"--shrink", b"-shrink", None),
                (b"--lambda", b"-lambda", None),
            ],
            uchar: None,
            smallest: false,
            float: true,
            rescale: true,
            folder: None,
            cleanup: true,
            log: None,
        }
    }
}

/// A run's end before its last line: the exit status.
type Ended<T> = Result<T, i32>;

/// The program: its exit status.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    if !p.env.is_set(ZEROS) {
        p.env.set(ZEROS.as_bytes(), b"0");
    }
    let mut s = Script::new(p);
    Ok(run(&mut s, &argv[1..]).unwrap_or_else(|status| status))
}

fn run(s: &mut Script<'_>, args: &[Vec<u8>]) -> Ended<i32> {
    let zeros = zeros_flag(s)?;
    if args.is_empty() {
        s.p.put_out(HELP);
        return Err(1);
    }
    version(s, args)?;
    sources(s)?;
    let set = parse(s, args, zeros)?;
    let (input, output) = checked(s, &set)?;

    // set-up (§3)
    let folder = dirname(output);
    s.make_folder(&folder);
    let log = set
        .log
        .clone()
        .unwrap_or_else(|| [&folder[..], b"/", PROGRAM.as_bytes(), b".log"].concat());
    old_log_aside(s, &log);
    s.log = Some(log);
    let here = s.name(folder_here());
    s.say(here);
    let own = own_name(s.p);
    let own = s.name(own);
    s.say(own);
    s.say(args.join(&b' '));
    s.say([b"nIters ", &set.repetitions[..]].concat());
    s.say(format!("{PROGRAM} 8.2.0"));
    s.say(uname());
    let date = s.date();
    s.say(date);
    let tmp = set.folder.clone().unwrap_or_else(|| {
        let own = format!("/tmp.{PROGRAM}.{}", std::process::id());
        [&folder[..], own.as_bytes()].concat()
    });
    let tmp = s.name(tmp);
    s.make_folder(&tmp);
    s.say([b"tmpdir is ", &tmp[..]].concat());

    let within = |name: &str| [&tmp[..], b"/", name.as_bytes()].concat();
    let corrected = if set.n4 || set.n3 {
        by_ants(s, &set, input, &within)?
    } else {
        by_mni(s, &set, input, &within)?
    };
    finish(s, &set, [input, output], &corrected, &within)?;

    if set.cleanup {
        let _ = std::fs::remove_dir_all(path_of(&tmp));
    }
    s.say(" ");
    s.say(" ");
    let date = s.date();
    s.say(date);
    s.say(format!("{PROGRAM} done"));
    Ok(0)
}

/// §2 item 3.
fn version(s: &mut Script<'_>, args: &[Vec<u8>]) -> Ended<()> {
    const ASKED: &[u8] = b"--version";
    let asked = args.iter().any(|a| a == ASKED);
    let inside = args.join(&b' ').windows(ASKED.len()).any(|w| w == ASKED);
    if inside && !asked {
        s.p.note(&FS_1344, "a name that holds the text --version is a name");
    }
    if asked || (inside && s.p.mode().reproduce()) {
        s.line(format!("{PROGRAM} 8.2.0"));
        return Err(1);
    }
    Ok(())
}

/// §2 item 4: FreeSurfer's script wants `sources.csh`, whatever it goes on to do.
fn sources(s: &mut Script<'_>) -> Ended<()> {
    if s.p.mode().fix() {
        return Ok(());
    }
    let text = match s.p.env.get("FREESURFER_HOME") {
        None => b"FREESURFER_HOME: Undefined variable.\n".to_vec(),
        Some(home) => {
            let file = [home, b"/sources.csh"].concat();
            if file_exists(&file) {
                return Ok(());
            }
            [&file[..], b": No such file or directory.\n"].concat()
        }
    };
    s.p.note(&FS_2023, "FreeSurfer's end without its folder");
    s.p.put_err(&text);
    Err(1)
}

/// The script's name as `which` finds it; without FreeSurfer's folder (larmorx needs none) its bare name.
fn own_name(p: &Process) -> Vec<u8> {
    match p.env.get("FREESURFER_HOME") {
        Some(home) if p.mode().reproduce() => [home, b"/bin/", PROGRAM.as_bytes()].concat(),
        _ => PROGRAM.as_bytes().to_vec(),
    }
}

/// §2 item 5.
fn parse(s: &mut Script<'_>, args: &[Vec<u8>], zeros: Vec<u8>) -> Ended<Settings> {
    let mut set = Settings {
        zeros,
        ..Settings::default()
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let mut value = |s: &mut Script<'_>| match rest.next() {
            Some(v) => Ok(v.clone()),
            None => {
                s.line([b"ERROR: flag ", &flag[..], b" requires one argument"].concat());
                Err(1)
            }
        };
        if let Some(own) = set.passed.iter_mut().find(|o| o.0 == &flag[..]) {
            own.2 = Some(value(s)?);
            continue;
        }
        let mut named = |s: &mut Script<'_>| value(s).map(|v| s.name(v));
        match &flag[..] {
            b"--i" => set.input = Some(named(s)?),
            b"--o" => set.output = Some(named(s)?),
            b"--mask" => set.mask = Some(named(s)?),
            b"--mask-dilate" => set.dilate = Some(value(s)?),
            b"--ants-n4" => set.n4 = true,
            b"--no-ants-n4" => set.n4 = false,
            b"--ants-n3" => set.n3 = true,
            b"--no-ants-n3" => set.n3 = false,
            b"--ants-no-char" => set.bytes = false,
            b"--ants-n4-replace-zeros" => set.zeros = b"1".to_vec(),
            b"--no-ants-n4-replace-zeros" => set.zeros = b"0".to_vec(),
            b"--ants4-threads-nondetermistic" => set.threads = Some(value(s)?),
            b"--n" => set.repetitions = value(s)?,
            b"--uchar" => {
                let xfm = named(s)?;
                if !file_exists(&xfm) {
                    s.line([b"ERROR: cannot find ", &xfm[..]].concat());
                    return Err(1);
                }
                set.uchar = Some(xfm);
            }
            b"--no-uchar" | b"--nouchar" => set.uchar = None,
            b"--cm" => set.smallest = true,
            b"--float" => {
                set.float = true;
                set.rescale = true;
            }
            b"--no-float" => set.float = false,
            b"--rescale" => set.rescale = true,
            b"--no-rescale" => set.rescale = false,
            b"--tmp" | b"--tmpdir" => {
                set.folder = Some(named(s)?);
                set.cleanup = false;
            }
            b"--cleanup" => set.cleanup = true,
            b"--no-cleanup" => set.cleanup = false,
            b"--log" => set.log = Some(named(s)?),
            // (the shell's trace of each command: not reproduced)
            b"--debug" => {}
            b"-h" | b"-u" | b"-usage" | b"--usage" | b"-help" | b"--help" => {
                s.p.put_out(HELP);
                return Err(1);
            }
            _ => {
                // (a whole name without its flag)
                if as_path(flag).is_absolute() {
                    s.name(&flag[..]);
                }
                s.line([b"ERROR: flag ", &flag[..], b" not recognized"].concat());
                return Err(1);
            }
        }
    }
    Ok(set)
}

/// §2 item 6: the input's and the output's names.
fn checked<'a>(s: &mut Script<'_>, set: &'a Settings) -> Ended<(&'a [u8], &'a [u8])> {
    let mut refused = |text: Vec<u8>| -> Ended<()> {
        s.line(text);
        Err(1)
    };
    let Some(input) = &set.input else {
        refused(b"ERROR: must specify an input volume".to_vec())?;
        return Err(1);
    };
    if !file_exists(input) {
        refused([b"ERROR: input volume ", &input[..], b" does not exist"].concat())?;
    }
    let Some(output) = &set.output else {
        refused(b"ERROR: must specify an output volume".to_vec())?;
        return Err(1);
    };
    if set.n3 && set.n4 {
        refused(b"ERROR: cannot do both ANTS N3 and N4".to_vec())?;
    }
    if set.n3 && s.which(b"N3BiasFieldCorrection").is_none() {
        s.line("ERROR: cannot find N3BiasFieldCorrection in path");
        return Err(1);
    }
    match s.which(b"bc") {
        Some(bc) => {
            let bc = s.name(os_bytes(bc.as_os_str()));
            s.line(bc);
        }
        // (larmorx computes the ratio itself and goes on: nothing to tell of a program it never needs)
        None if s.p.mode().fix() => {}
        None => {
            s.p.note(&FS_1343, "FreeSurfer's end without bc");
            s.line("bc: Command not found.");
            s.line("ERROR: OS is missing bc (binary calculator) utility");
            return Err(1);
        }
    }
    Ok((input, output))
}

/// §3 item 2: a log that is there gets another name.
fn old_log_aside(s: &mut Script<'_>, log: &[u8]) {
    let bak = [log, b".bak"].concat();
    let failed = |s: &mut Script<'_>, why: &str| {
        let text = [
            b"mv: cannot move '",
            log,
            b"' to '",
            &bak[..],
            b"': ",
            why.as_bytes(),
            b"\n",
        ];
        s.p.flush();
        s.p.put_err(&text.concat());
    };
    if log == b"/dev/null" {
        failed(s, "Permission denied");
        return;
    }
    if !path_of(log).exists() {
        return;
    }
    let mut to = path_of(&bak);
    if to.is_dir() {
        let name = path_of(log);
        to = to.join(name.file_name().unwrap_or(name.as_os_str()));
    }
    if let Err(e) = std::fs::rename(path_of(log), to) {
        failed(s, crate::script::reason(&e));
    }
}

/// §4.1: the mask as 0 and 1.
fn binary_mask(
    s: &mut Script<'_>,
    set: &Settings,
    within: &dyn Fn(&str) -> Vec<u8>,
) -> Ended<Option<Vec<u8>>> {
    let Some(mask) = &set.mask else {
        return Ok(None);
    };
    s.say(folder_here());
    let to = within("mask.mgz");
    let mut command: Vec<&[u8]> = vec![b"mri_binarize", b"--i", mask, b"--min", b"1", b"--o", &to];
    if let Some(n) = &set.dilate {
        command.extend([&b"--dilate"[..], n]);
    }
    if s.run(&command, Through::Both) != 0 {
        s.say("ERROR: binarizing mask vol");
        return Err(1);
    }
    Ok(Some(to))
}

/// §4 items 1 to 3: the volume without its bias field, by N4 (or a program `N3BiasFieldCorrection` of the system's).
fn by_ants(
    s: &mut Script<'_>,
    set: &Settings,
    input: &[u8],
    within: &dyn Fn(&str) -> Vec<u8>,
) -> Ended<Vec<u8>> {
    let mask = binary_mask(s, set, within)?;
    let to = within("nu0.mgz");
    if set.n3 {
        s.say([b"cd ", &folder_here()[..]].concat());
        let command: [&[u8]; 4] = [b"N3BiasFieldCorrection", b"3", input, &to];
        return if s.run(&command, Through::Both) == 0 {
            Ok(to)
        } else {
            Err(1)
        };
    }
    let replace = zeros_replaced(s, &set.zeros)?;
    s.say([b"cd ", &folder_here()[..]].concat());
    let mut command: Vec<&[u8]> = vec![b"AntsN4BiasFieldCorrectionFs", b"-i", input, b"-o", &to];
    if let Some(mask) = &mask {
        s.p.note(&FS_2233, "N4 gets the mask");
        let flag: &[u8] = if s.p.mode().reproduce() {
            UNKNOWN
        } else {
            b"-m"
        };
        command.extend([flag, mask]);
    }
    if set.bytes {
        command.extend([&b"--dtype"[..], b"uchar"]);
    }
    if replace {
        command.extend([&b"--replace-zeros"[..], b"0", b"1", b"1"]);
    }
    if let Some(n) = &set.threads {
        command.extend([&b"--threads-nondetermistic"[..], n]);
    }
    if s.run(&command, Through::Both) != 0 {
        return Err(1);
    }
    Ok(to)
}

/// The replace-zeros flag from the environment, as the shell's `set` reads its words before anything else: the first
/// one is the value, every other one a variable's name.
fn zeros_flag(s: &mut Script<'_>) -> Ended<Vec<u8>> {
    let mut given = words(s.p.env.get(ZEROS).unwrap_or_default()).into_iter();
    let flag = given.next().unwrap_or_default();
    let name = |w: Vec<u8>| w[0].is_ascii_alphabetic() || w[0] == b'_';
    if given.all(name) {
        return Ok(flag);
    }
    s.p.put_err(b"set: Variable name must begin with a letter.\n");
    Err(1)
}

/// The replace-zeros flag's word as the shell compares it with 0 (none: 0).
fn zeros_replaced(s: &mut Script<'_>, flag: &[u8]) -> Ended<bool> {
    let asked = if flag.is_empty() { Ok(0) } else { number(flag) };
    asked.map(|v| v != 0).map_err(|why| {
        s.p.flush();
        s.p.put_err(format!("if: {why}\n").as_bytes());
        1
    })
}

/// §5: MNI's `nu_correct`, a program of the system's.
fn by_mni(
    s: &mut Script<'_>,
    set: &Settings,
    input: &[u8],
    within: &dyn Fn(&str) -> Vec<u8>,
) -> Ended<Vec<u8>> {
    let refused = |s: &mut Script<'_>, text: &str| {
        s.say(text);
        1
    };
    s.quietly(&[b"nu_correct", b"-version"], Through::Output);
    let mask = binary_mask(s, set, within)?;
    let converted = |from: &[u8], to: &[u8]| -> Vec<Vec<u8>> {
        let mut c: Vec<&[u8]> = vec![b"mri_convert"];
        if set.smallest {
            c.push(b"-cm");
        }
        c.extend([from, to]);
        if set.float {
            c.extend([&b"-odt"[..], b"float"]);
        }
        c.into_iter().map(<[u8]>::to_vec).collect()
    };
    let mut minc_mask = None;
    if let Some(mask) = &mask {
        let to = within("mask.mnc");
        let command = converted(mask, &to);
        if s.run(&slices(&command), Through::Both) != 0 {
            return Err(refused(s, "ERROR: converting mask vol to minc"));
        }
        minc_mask = Some(to);
    }
    s.say(folder_here());
    let first = within("nu0.mnc");
    let command = converted(input, &first);
    if s.run(&slices(&command), Through::Both) != 0 {
        return Err(refused(s, "ERROR: converting to minc"));
    }
    let times = number(&set.repetitions).map_err(|why| {
        s.p.flush();
        s.p.put_err(format!("while: {why}\n").as_bytes());
        1
    })?;
    let mut i = 1;
    while i <= times {
        let date = s.date();
        s.say(" ");
        s.say("-".repeat(56));
        s.say(format!("Iteration {i} {date}"));
        let name = |k: i64, end: &str| within(&format!("nu{k}.{end}"));
        let (from, to) = (name(i - 1, "mnc"), name(i, "mnc"));
        let own = within(&format!("{}/", i - 1));
        let mut command: Vec<&[u8]> =
            vec![b"nu_correct", b"-clobber", &from, &to, b"-tmpdir", &own];
        let mut passed = |from: usize, to: usize| {
            for (_, flag, value) in &set.passed[from..to] {
                if let Some(v) = value {
                    command.extend([*flag, &v[..]]);
                }
            }
        };
        passed(0, 5);
        if let Some(mask) = &minc_mask {
            command.extend([&b"-mask"[..], mask]);
        }
        let mut passed = |from: usize| {
            for (_, flag, value) in &set.passed[from..] {
                if let Some(v) = value {
                    command.extend([*flag, &v[..]]);
                }
            }
        };
        passed(5);
        if s.run(&command, Through::Both) != 0 {
            return Err(refused(s, "ERROR: nu_correct"));
        }
        for end in ["mnc", "imp"] {
            let _ = std::fs::remove_file(path_of(&name(i - 1, end)));
        }
        s.say(" ");
        i += 1;
    }
    if mask.is_some() && set.cleanup {
        for name in ["mask.mnc", "mask.imp", "mask.mgz"] {
            let _ = std::fs::remove_file(path_of(&within(name)));
        }
    }
    s.say(" ");
    s.say(" ");
    let last = [b"nu", &set.repetitions[..], b".mnc"].concat();
    Ok(within(&String::from_utf8_lossy(&last)))
}

fn slices(words: &[Vec<u8>]) -> Vec<&[u8]> {
    words.iter().map(Vec::as_slice).collect()
}

/// §4 items 4 to 7: the input's mean given back, and the output in its form.
fn finish(
    s: &mut Script<'_>,
    set: &Settings,
    [input, output]: [&[u8]; 2],
    corrected: &[u8],
    within: &dyn Fn(&str) -> Vec<u8>,
) -> Ended<()> {
    let step = |s: &mut Script<'_>, words: &[&[u8]], through| match s.run(words, through) {
        0 => Ok(()),
        _ => Err(1),
    };
    if set.rescale {
        let [ones, sum] = ["ones.mgz", "sum.junk"].map(within);
        let means = ["input.mean.dat", "output.mean.dat"].map(within);
        let out = Through::Output;
        step(
            s,
            &[
                b"mri_binarize",
                b"--i",
                corrected,
                b"--min",
                b"-1",
                b"--o",
                &ones,
            ],
            out,
        )?;
        for (volume, mean) in [input, corrected].into_iter().zip(&means) {
            step(
                s,
                &[
                    b"mri_segstats",
                    b"--id",
                    b"1",
                    b"--seg",
                    &ones,
                    b"--i",
                    volume,
                    b"--sum",
                    &sum,
                    b"--avgwf",
                    mean,
                ],
                out,
            )?;
        }
        let [a, b] = [0, 1].map(|k| s.words_of(&means[k]));
        let length = s.p.env.get("BC_LINE_LENGTH").map(atoi);
        let (ratio, complaint) = quotient(&a, &b, length);
        if !complaint.is_empty() {
            s.p.flush();
            s.p.put_err(&complaint);
        }
        let ratio = words(&ratio);
        let mut command: Vec<&[u8]> = vec![b"mris_calc", b"-o", corrected, corrected, b"mul"];
        command.extend(ratio.iter().map(Vec::as_slice));
        step(s, &command, out)?;
    }
    if !file_exists(corrected) {
        s.say([b"ERROR: file ", corrected, b" does not exist!"].concat());
        return Err(1);
    }
    let mut command: Vec<&[u8]> = vec![b"mri_convert", corrected, output, b"--like", input];
    if set.float && !set.smallest && set.uchar.is_none() {
        command.push(b"--conform");
    }
    step(s, &command, Through::Both)?;
    if let Some(xfm) = set.uchar.as_ref().filter(|_| set.float) {
        step(s, &[b"mri_make_uchar", output, xfm, output], Through::Both)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- the ratio

/// A decimal number: its digits without leading zeros, how many of them are decimals, its sign.
struct Decimal {
    digits: Vec<u8>,
    decimals: usize,
    minus: bool,
}

/// What `bc -l` prints on standard output and standard error of `<the words of a>/<the words of b>` (§4.4).
fn quotient(a: &[Vec<u8>], b: &[Vec<u8>], line_length: Option<i32>) -> (Vec<u8>, Vec<u8>) {
    if a.len() != 1 || b.len() != 1 {
        let mut lines = Vec::new();
        if a.is_empty() {
            lines.push(1);
        }
        if b.is_empty() {
            lines.push(if a.len() == 1 { 2 } else { 1 });
        }
        if lines.is_empty() {
            lines.extend([a, b].iter().filter(|side| side.len() > 1).map(|_| 1));
        }
        let text: String = lines
            .into_iter()
            .map(|l| format!("(standard_in) {l}: syntax error\n"))
            .collect();
        return (Vec::new(), text.into_bytes());
    }
    let (x, y) = (decimal(&a[0]), decimal(&b[0]));
    if y.digits.is_empty() {
        let at = size(&a[0]) + size(&b[0]) + 1;
        let text = format!("Runtime error (func=(main), adr={at}): Divide by zero\n");
        return (Vec::new(), text.into_bytes());
    }
    let mut text = divided(&x, &y);
    // lines longer than the length allows are broken
    let length = match line_length.unwrap_or(70) {
        0 => usize::MAX,
        n if n < 3 => 70,
        n => n as usize,
    };
    if text.len() > length.saturating_sub(1) {
        let pieces: Vec<&[u8]> = text.chunks(length - 2).collect();
        text = pieces.join(&b"\\\n"[..]);
    }
    text.push(b'\n');
    (text, Vec::new())
}

/// A word as `bc` reads it: a number, or a variable's name (0).
fn decimal(word: &[u8]) -> Decimal {
    let (minus, body) = match word.strip_prefix(b"-") {
        Some(rest) => (true, rest),
        None => (false, word),
    };
    let numeric = body.iter().all(|b| b.is_ascii_digit() || *b == b'.');
    let decimals = match body.iter().position(|b| *b == b'.') {
        Some(k) if numeric => body.len() - k - 1,
        _ => 0,
    };
    let digits: Vec<u8> = if numeric {
        let all = body.iter().filter(|b| **b != b'.').map(|b| b - b'0');
        all.skip_while(|d| *d == 0).collect()
    } else {
        Vec::new()
    };
    Decimal {
        digits,
        decimals,
        minus,
    }
}

/// The size of an operand in `bc`'s own program.
fn size(word: &[u8]) -> usize {
    let (minus, body) = match word.strip_prefix(b"-") {
        Some(rest) => (1, rest),
        None => (0, word),
    };
    if body.first().is_some_and(|b| b.is_ascii_lowercase()) {
        return minus + 2;
    }
    let cut = body.iter().position(|b| *b != b'0').unwrap_or(body.len());
    let mut number = body[cut..].to_vec();
    if number.is_empty() {
        number.push(b'0');
    }
    let one = number == b"0" || number == b"1";
    minus + if one { 1 } else { number.len() + 2 }
}

/// `x / y` with 20 decimals, cut toward zero, as `bc` prints it.
fn divided(x: &Decimal, y: &Decimal) -> Vec<u8> {
    const DECIMALS: usize = 20;
    // x's digits with 20 decimals more than y's scale takes away
    let zeros = DECIMALS + y.decimals;
    let mut numerator = x.digits.clone();
    numerator.extend(std::iter::repeat_n(0, zeros));
    let kept = numerator.len().saturating_sub(x.decimals);
    let mut out: Vec<u8> = Vec::with_capacity(kept);
    let mut rest: Vec<u8> = Vec::new();
    for &d in &numerator[..kept] {
        if !rest.is_empty() || d != 0 {
            rest.push(d);
        }
        let mut times = 0;
        while !smaller(&rest, &y.digits) {
            subtract(&mut rest, &y.digits);
            times += 1;
        }
        out.push(times);
    }
    let whole = out.len().saturating_sub(DECIMALS);
    let mut digits = vec![0; DECIMALS.saturating_sub(out.len())];
    let first = out[..whole].iter().position(|d| *d != 0).unwrap_or(whole);
    let units: Vec<u8> = out[first..whole].iter().map(|d| d + b'0').collect();
    digits.extend_from_slice(&out[whole..]);
    if units.is_empty() && digits.iter().all(|d| *d == 0) {
        return b"0".to_vec();
    }
    let mut text = Vec::new();
    if x.minus != y.minus {
        text.push(b'-');
    }
    text.extend(units);
    text.push(b'.');
    text.extend(digits.iter().map(|d| d + b'0'));
    text
}

/// Whether the number of these digits (no leading zeros) is below the other.
fn smaller(a: &[u8], b: &[u8]) -> bool {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b)).is_lt()
}

/// `a` less `b`, no larger than `a`, without leading zeros.
fn subtract(a: &mut Vec<u8>, b: &[u8]) {
    let mut borrow = 0;
    let n = a.len();
    for k in 0..n {
        let take = borrow + b.len().checked_sub(k + 1).map_or(0, |i| b[i]);
        let d = &mut a[n - 1 - k];
        borrow = u8::from(*d < take);
        *d = *d + 10 * borrow - take;
    }
    let zeros = a.iter().take_while(|d| **d == 0).count();
    a.drain(..zeros);
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    use super::*;

    fn ratio(a: &str, b: &str, length: Option<i32>) -> (String, String) {
        let split = |t: &str| words(t.as_bytes());
        let (out, err) = quotient(&split(a), &split(b), length);
        let text = |b| String::from_utf8(b).unwrap();
        (text(out), text(err))
    }

    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A volume of 8 x 9 x 10 floats of 1 mm.
    fn volume(path: &Path) {
        let mut b = Vec::new();
        for n in [1i32, 8, 9, 10, 1, 3, 0] {
            b.extend(n.to_be_bytes());
        }
        b.resize(284, 0);
        b.extend((0..720).flat_map(|v| ((50 + v * 7 % 60) as f32).to_be_bytes()));
        std::fs::write(path, b).unwrap();
    }

    /// Windows' separators are the letter of the shell's escapes: a whole name in the folders `tmp`, `new` and `a` is
    /// printed as it is, by default and with `reproduce`, and no defect is told of it; a word that is no name keeps the
    /// shell's rule (FS-1278) beside it.
    #[test]
    fn a_name_s_separators_are_no_escapes() {
        let root = tempfile::tempdir().unwrap();
        let place = root.path().join("tmp").join("new").join("a");
        std::fs::create_dir_all(place.join("bin")).unwrap();
        let name = |n: &str| place.join(n).to_str().unwrap().to_owned();
        volume(Path::new(&name("float.mgh")));
        std::fs::write(name("sources.csh"), "").unwrap();
        let bc = place.join("bin").join("bc");
        std::fs::write(&bc, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&bc, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let run = |words: &[&str], mode| {
            let mut env = Environment::new();
            env.set(b"PATH", name("bin").as_bytes());
            env.set(b"FREESURFER_HOME", name("").as_bytes());
            env.set(b"OMP_NUM_THREADS", b"1");
            let (out, err) = (Sink::default(), Sink::default());
            let args: Vec<Vec<u8>> = words.iter().map(|w| w.as_bytes().to_vec()).collect();
            let streams = (Box::new(out.clone()), Box::new(err.clone()));
            let status = crate::run(PROGRAM, &args, env, mode, streams.0, streams.1);
            let text = |s: Sink| String::from_utf8(s.0.lock().unwrap().clone()).unwrap();
            (status.unwrap(), text(out), text(err))
        };
        let (input, output) = (name("float.mgh"), name("nu.mgh"));
        let (tmp, log) = (name("t"), name("n.log"));
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for times in ["1", "1\\t2"] {
                let words = [
                    "--i",
                    &input,
                    "--o",
                    &output,
                    "--ants-n4",
                    "--cm",
                    "--tmp",
                    &tmp,
                    "--log",
                    &log,
                    "--n",
                    times,
                ];
                let (status, out, err) = run(&words, mode);
                assert_eq!(status, 0, "{out}{err}");
                let read = if mode.reproduce() {
                    times.replace("\\t", "\t")
                } else {
                    times.to_owned()
                };
                for line in [
                    bc.to_str().unwrap().to_owned(),
                    words.join(" ").replace(times, &read),
                    format!("nIters {read}"),
                    format!("tmpdir is {tmp}"),
                    format!("mri_convert {tmp}/nu0.mgz {output} --like {input}"),
                ] {
                    assert!(out.lines().any(|l| l == line), "{line}\n{out}");
                }
                assert_eq!(err.contains("FS-1278"), times != "1", "{err}");
            }
            // the messages before the log
            let none = name("none.mgh");
            for (words, line) in [
                (
                    &["--i", &none][..],
                    format!("ERROR: input volume {none} does not exist\n"),
                ),
                (&["--uchar", &none], format!("ERROR: cannot find {none}\n")),
                (&[&none], format!("ERROR: flag {none} not recognized\n")),
            ] {
                let (status, out, err) = run(words, mode);
                assert_eq!((status, out), (1, line));
                assert!(!err.contains("FS-1278"), "{err}");
            }
        }
    }

    #[test]
    fn the_ratio_as_bc_prints_it() {
        for (a, b, want) in [
            ("49.50000", "52.00000", ".95192307692307692307\n"),
            ("3.00000", "2.00000", "1.50000000000000000000\n"),
            ("-1.00000", "3.00000", "-.33333333333333333333\n"),
            ("0.00000", "3.00000", "0\n"),
            ("nan", "3.00000", "0\n"),
            ("250.00000", "0.00001", "25000000.00000000000000000000\n"),
        ] {
            assert_eq!(ratio(a, b, None), (want.into(), String::new()), "{a}/{b}");
        }
        assert_eq!(
            ratio("2.00000", "3.00000", Some(12)).0,
            ".666666666\\\n6666666666\\\n6\n"
        );
        let zero = |n: usize| format!("Runtime error (func=(main), adr={n}): Divide by zero\n");
        assert_eq!(ratio("0.00000", "0.00000", None).1, zero(17));
        assert_eq!(ratio("3", "nan", None).1, zero(6));
        let wrong = |l: usize| format!("(standard_in) {l}: syntax error\n");
        assert_eq!(ratio("", "2", None).1, wrong(1));
        assert_eq!(ratio("2", "", None).1, wrong(2));
        assert_eq!(ratio("1 2", "1 2", None).1, wrong(1).repeat(2));
    }
}
