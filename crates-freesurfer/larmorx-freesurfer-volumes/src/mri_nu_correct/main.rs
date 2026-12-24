// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_nu_correct.mni`'s script (`scripts/mri_nu_correct.mni`, 546 lines of tcsh): the program's
//! entry point [`run`] (registered as `mri_nu_correct.mni` in the crate's `PROGRAMS`) and
//! [`main`].
//!
//! `mri_nu_correct.mni --i <in> --o <out> [options]` corrects a volume's intensity
//! non-uniformity: with `--ants-n4` (both of recon-all's calls) `AntsN4BiasFieldCorrectionFs -i
//! <in> -o <tmp>/nu0.mgz [-x <mask>] [--dtype uchar] [--replace-zeros 0 1 1]
//! [--threads-nondetermistic <n>]`, then (unless `--no-rescale`) the output scaled so that its
//! mean over the voxels at or above -1 is the input's (`mri_binarize`, `mri_segstats` twice, the
//! system's `bc` for the ratio, `mris_calc ... mul <ratio>`), then `mri_convert <tmp>/nu0.mgz <out>
//! --like <in>` (with `--conform` for a float run without `--uchar` or `--cm`) and with `--uchar
//! <xfm>` `mri_make_uchar <out> <xfm> <out>`. Its lines on standard output and in
//! `<outdir>/mri_nu_correct.mni.log` (`--log`; an existing log is moved to `<log>.bak`); the
//! steps' outputs, both streams for most, in both; a temporary folder
//! `<outdir>/tmp.mri_nu_correct.mni.<process>` (`--tmpdir`), removed at the end unless
//! `--no-cleanup` or `--tmpdir`.
//!
//! The ported programs run in this process ([`crate::script::Sh::run`]) on the run's thread count
//! (FreeSurfer runs `AntsN4BiasFieldCorrectionFs` on one thread unless
//! `--ants4-threads-nondetermistic`; the port's gives the one-thread answer on any count).
//! `bc`'s ratio is computed here ([`super::bc`], as GNU bc 1.07.1 prints it). Without
//! `--ants-n4` or `--ants-n3` the script runs MNI's N3 (`nu_correct`, a Perl program FreeSurfer
//! ships outside its own code), which larmorx does not hold yet: the script then goes on as
//! FreeSurfer's does where `nu_correct` is not installed (`nu_correct: Command not found.`, the
//! input converted to MINC, `ERROR: nu_correct`, status 1; with `--n 0` the conversion's result
//! goes on unchanged). `--ants-n3` needs ANTs' `N3BiasFieldCorrection`, which FreeSurfer does not
//! ship: `ERROR: cannot find N3BiasFieldCorrection in path`, as in FreeSurfer's installation.
//!
//! FreeSurfer's defects, corrected by default (`reproduce`: FreeSurfer's behaviour):
//! - **FS-1343**: no `bc` on the system's `PATH` stops the script (`ERROR: OS is missing bc`);
//!   larmorx computes the ratio itself and goes on.
//! - **FS-1344**: an argument holding `--version` anywhere prints the version (status 1).
//! - **FS-1277**: names read again as shell words (not reproduced: a notice).
//! - **FS-1278**: printed lines through tcsh's `echo` (`-n`, backslashes).
//!
//! Not reproduced (both modes alike): `--debug`'s trace of every tcsh command (a line says so),
//! `sources.csh`'s macOS branch (`SetUpFreeSurfer.csh`), the texts of `date` in locales other
//! than C.

use larmorx_core::defects::{FS_1343, FS_1344, FS_2233};
use larmorx_freesurfer_core::help_xml::output_help;
use larmorx_freesurfer_core::run::Settings;

use std::io::Write;

use super::bc;
use crate::script::{Flow, Log, Sh};
use crate::seg2cc::main::debug_line;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_nu_correct.mni";
const VERSION: &str = "mri_nu_correct.mni 8.2.0";
/// `mri_nu_correct.mni.help.xml`, the help `fsPrintHelp` prints from FreeSurfer's installation
/// (`$FREESURFER_HOME/docs/xml/`): the file the tests' stand-in installation holds.
pub const HELP_XML: &[u8] = include_bytes!("mri_nu_correct.mni.help.xml");

/// The options and the script's variables.
#[derive(Clone, Debug)]
struct Opts {
    invol: Option<String>,
    outvol: Option<String>,
    maskvol: Option<String>,
    mask_dilate: Option<String>,
    niters: String,
    hires: bool,
    proto_iters: Option<String>,
    stop: Option<String>,
    distance: Option<String>,
    fwhm: Option<String>,
    shrink: Option<String>,
    lf: Option<String>,
    use_float: bool,
    rescale: bool,
    cleanup: bool,
    tmpdir: Option<String>,
    uchar: bool,
    talxfm: Option<String>,
    ants_n3: bool,
    ants_n4: bool,
    char_convert: bool,
    lambda: Option<String>,
    threads: Option<String>,
    /// `$ReplaceZeros`: `FS_ANTS_N4_REPLACE_ZEROS`'s words, or 1 or 0 from the options.
    replace_zeros: Vec<String>,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts {
            invol: None,
            outvol: None,
            maskvol: None,
            mask_dilate: None,
            niters: "1".into(),
            hires: false,
            proto_iters: None,
            stop: None,
            distance: None,
            fwhm: None,
            shrink: None,
            lf: None,
            use_float: true,
            rescale: true,
            cleanup: true,
            tmpdir: None,
            uchar: false,
            talxfm: None,
            ants_n3: false,
            ants_n4: false,
            char_convert: true,
            lambda: None,
            threads: None,
            replace_zeros: Vec::new(),
        }
    }
}

/// `mri_nu_correct.mni`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

/// `usage_exit`: `fsPrintHelp "mri_nu_correct.mni"` (a file of that name in the current folder,
/// else `$FREESURFER_HOME/docs/xml/mri_nu_correct.mni.help.xml`), status 1.
fn usage_exit(sh: &mut Sh) -> Flow {
    let cwd = std::path::PathBuf::from(sh.pwd());
    let _ = output_help(&mut sh.g, sh.out, sh.err, &sh.env, Some(&cwd), Some(NAME));
    let _ = sh.out.flush();
    Err(1)
}

/// tcsh 6.21's reading of one word as a number in `if(...)` and `while(...)` (measured; as
/// [`crate::mergeseg::main::tcsh_positive`]): an empty word is 0, digits (a leading 0 is not
/// octal; wrapping as a 64-bit integer) with an optional `-`; a word starting with a digit and
/// holding anything else `<cmd>: Badly formed number.`, any other `<cmd>: Expression Syntax.`.
fn tcsh_number(v: &str) -> Result<i64, &'static str> {
    if v.is_empty() {
        return Ok(0);
    }
    let (neg, digits) = match v.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, v),
    };
    if !digits.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return Err("Expression Syntax.");
    }
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err("Badly formed number.");
    }
    let mut n: i64 = 0;
    for c in digits.bytes() {
        n = n.wrapping_mul(10).wrapping_add(i64::from(c - b'0'));
    }
    Ok(if neg { n.wrapping_neg() } else { n })
}

/// `if($words)` for a list of words (several words: tcsh's expression of them).
fn tcsh_true(sh: &mut Sh, words: &[String]) -> Flow<bool> {
    match words {
        [] => Ok(false),
        [w] => match tcsh_number(w) {
            Ok(n) => Ok(n != 0),
            Err(m) => sh.stop(&format!("if: {m}")),
        },
        _ => sh.stop("if: Expression Syntax."),
    }
}

/// `set n = `echo $argv | egrep -e --version | wc -l``: FreeSurfer asks whether the arguments'
/// echo holds `--version`; by default (FS-1344) whether one of them is `--version`.
fn asks_version(sh: &mut Sh, args: &[String]) -> bool {
    let echoed = if cfg!(unix) {
        String::from_utf8_lossy(&crate::csh::echo(args)).into_owned()
    } else {
        args.join(" ")
    };
    let tcsh = echoed.contains("--version");
    let plain = args.iter().any(|a| a == "--version");
    if tcsh != plain {
        sh.notice(
            &FS_1344,
            if sh.reproduce() {
                "mri_nu_correct.mni: an argument holds '--version': the version printed (status 1), as in FreeSurfer"
            } else {
                "mri_nu_correct.mni: an argument holding '--version' is not taken as --version (FreeSurfer prints the version, status 1)"
            },
        );
        return if sh.reproduce() { tcsh } else { plain };
    }
    plain
}

/// `$cmd |& tee -a $LF`: the pipeline's status (the last command that failed, else 0).
fn piped_both(sh: &mut Sh, lf: &Log, cmd: &[String]) -> u8 {
    let (st, t) = sh.tee_merged(lf, &[crate::PROGRAMS], &cmd[0], &cmd[1..], false);
    sh.signal_line(st);
    if t != 0 { t } else { st }
}

/// `$cmd | tee -a $LF` (the program's standard error on the script's).
fn piped_out(sh: &mut Sh, lf: &Log, cmd: &[String]) -> u8 {
    let (st, t) = sh.tee_program(lf, &cmd[0], &cmd[1..], false);
    sh.signal_line(st);
    if t != 0 { t } else { st }
}

/// `echo $cmd |& tee -a $LF; $cmd |& tee -a $LF; if($status) ...`: `Err(())` when it failed.
fn step_both(sh: &mut Sh, lf: &Log, cmd: &[String]) -> Result<(), ()> {
    sh.tee_echo(lf, cmd);
    if piped_both(sh, lf, cmd) != 0 {
        Err(())
    } else {
        Ok(())
    }
}

/// `prog | tee -a $LF` for a program that prints `line` (`pwd`, `uname -a`, `date`, `which`).
fn tee_line(sh: &mut Sh, lf: &Log, line: &str) {
    let mut b = line.as_bytes().to_vec();
    b.push(b'\n');
    sh.tee(lf, &b);
}

fn s(v: &str) -> String {
    v.to_owned()
}

/// The script on `args`.
pub fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    let mut o = Opts::default();
    // if($?FS_ANTS_N4_REPLACE_ZEROS == 0) setenv FS_ANTS_N4_REPLACE_ZEROS 0
    let rz = match sh.var("FS_ANTS_N4_REPLACE_ZEROS") {
        Some(v) => v,
        None => {
            sh.env.set("FS_ANTS_N4_REPLACE_ZEROS", "0");
            "0".into()
        }
    };
    sh.check_name("FS_ANTS_N4_REPLACE_ZEROS", &rz);
    o.replace_zeros = crate::csh::split_blanks(&rz);
    if args.is_empty() {
        return usage_exit(sh);
    }
    if asks_version(sh, args) {
        sh.echo(&[VERSION.to_owned()]);
        return Err(1);
    }
    // source $FREESURFER_HOME/sources.csh (its macOS branch only)
    let fsh = sh.var_or_stop("FREESURFER_HOME")?;
    sh.check_name("FREESURFER_HOME", &fsh);
    let sources = format!("{fsh}/sources.csh");
    if !sh.exists(&sources) {
        return sh.stop(&format!("{sources}: No such file or directory."));
    }
    parse_args(sh, args, &mut o)?;
    check_params(sh, &o)?;
    let invol = o.invol.clone().unwrap_or_default();
    let outvol = o.outvol.clone().unwrap_or_default();
    let outdir = crate::csh::dirname(&outvol);
    sh.check_name("the output's folder", &outdir);
    sh.mkdir_p(&outdir);
    let lf = Log {
        name: o
            .lf
            .clone()
            .unwrap_or_else(|| format!("{outdir}/mri_nu_correct.mni.log")),
        fixed: None,
    };
    if lf.name == "/dev/null" || sh.exists(&lf.name) {
        let n = lf.name.clone();
        sh.mv(&n, &format!("{n}.bak"));
    }
    let pwd = sh.pwd();
    tee_line(sh, &lf, &pwd);
    // `which mri_nu_correct.mni`: the script as FreeSurfer's installation holds it
    tee_line(sh, &lf, &format!("{fsh}/bin/{NAME}"));
    sh.tee_echo(&lf, args);
    sh.tee_say(&lf, &format!("nIters {}", o.niters));
    sh.tee_echo(&lf, &[VERSION.to_owned()]);
    let u = sh.uname_a();
    tee_line(sh, &lf, &u);
    let d = sh.date();
    tee_line(sh, &lf, &d);
    let tmpdir = match &o.tmpdir {
        Some(t) => t.clone(),
        None => format!("{outdir}/tmp.mri_nu_correct.mni.{}", std::process::id()),
    };
    sh.mkdir_p(&tmpdir);
    sh.tee_say(&lf, &format!("tmpdir is {tmpdir}"));
    let mut maskvol = o.maskvol.clone();
    if let Some(mask0) = &o.maskvol {
        let mask = format!("{tmpdir}/mask.mgz");
        let mut cmd = vec![
            s("mri_binarize"),
            s("--i"),
            mask0.clone(),
            s("--min"),
            s("1"),
            s("--o"),
            mask.clone(),
        ];
        if let Some(n) = &o.mask_dilate {
            cmd.push(s("--dilate"));
            cmd.push(n.clone());
        }
        let pwd = sh.pwd();
        tee_line(sh, &lf, &pwd);
        if step_both(sh, &lf, &cmd).is_err() {
            sh.tee_say(&lf, "ERROR: binarizing mask vol");
            return Err(1);
        }
        maskvol = Some(mask.clone());
        if !o.ants_n3 && !o.ants_n4 {
            let mut cmd = vec![s("mri_convert")];
            if o.hires {
                cmd.push(s("-cm"));
            }
            cmd.push(mask);
            cmd.push(format!("{tmpdir}/mask.mnc"));
            if o.use_float {
                cmd.push(s("-odt"));
                cmd.push(s("float"));
            }
            if step_both(sh, &lf, &cmd).is_err() {
                sh.tee_say(&lf, "ERROR: converting mask vol to minc");
                return Err(1);
            }
        }
    }
    let numnc;
    if o.ants_n3 || o.ants_n4 {
        // ANTS nu-correct
        numnc = format!("{tmpdir}/nu0.mgz");
        let mut cmd = Vec::new();
        if o.ants_n3 {
            cmd = vec![
                s("N3BiasFieldCorrection"),
                s("3"),
                invol.clone(),
                numnc.clone(),
            ];
        }
        if o.ants_n4 {
            cmd = vec![
                s("AntsN4BiasFieldCorrectionFs"),
                s("-i"),
                invol.clone(),
                s("-o"),
                numnc.clone(),
            ];
            if let Some(m) = &maskvol {
                // FS-2233: the program's option for a mask is `-m`; FreeSurfer's script gives `-x`, which it refuses
                sh.notice(
                    &FS_2233,
                    if sh.reproduce() {
                        "mri_nu_correct.mni --mask with N4: the mask is given as -x, which AntsN4BiasFieldCorrectionFs does not know: status 1, as in FreeSurfer"
                    } else {
                        "mri_nu_correct.mni --mask with N4: the mask is given to AntsN4BiasFieldCorrectionFs (FreeSurfer's script always ends here, with status 1)"
                    },
                );
                cmd.push(s(if sh.reproduce() { "-x" } else { "-m" }));
                cmd.push(m.clone());
            }
            if o.char_convert {
                cmd.push(s("--dtype"));
                cmd.push(s("uchar"));
            }
            let rz = o.replace_zeros.clone();
            if tcsh_true(sh, &rz)? {
                cmd.extend([s("--replace-zeros"), s("0"), s("1"), s("1")]);
            }
            if let Some(t) = &o.threads {
                cmd.push(s("--threads-nondetermistic"));
                cmd.push(t.clone());
            }
        }
        let pwd = sh.pwd();
        sh.tee_say(&lf, &format!("cd {pwd}"));
        sh.tee_echo(&lf, &cmd);
        if piped_both(sh, &lf, &cmd) != 0 {
            return Err(1);
        }
    } else {
        numnc = mni_n3(sh, &o, &lf, &invol, &tmpdir, maskvol.is_some())?;
    }
    if o.rescale {
        rescale(sh, &lf, &invol, &numnc, &tmpdir)?;
    }
    if !sh.exists(&numnc) {
        sh.tee_say(&lf, &format!("ERROR: file {numnc} does not exist!"));
        return Err(1);
    }
    let mut cmd = vec![
        s("mri_convert"),
        numnc.clone(),
        outvol.clone(),
        s("--like"),
        invol.clone(),
    ];
    if o.use_float && !o.hires && !o.uchar {
        cmd.push(s("--conform"));
    }
    if step_both(sh, &lf, &cmd).is_err() {
        return Err(1);
    }
    if o.use_float && o.uchar {
        let cmd = vec![
            s("mri_make_uchar"),
            outvol.clone(),
            o.talxfm.clone().unwrap_or_default(),
            outvol.clone(),
        ];
        if step_both(sh, &lf, &cmd).is_err() {
            return Err(1);
        }
    }
    if o.cleanup {
        sh.rm_r(&tmpdir);
    }
    sh.tee_say(&lf, " ");
    sh.tee_say(&lf, " ");
    let d = sh.date();
    tee_line(sh, &lf, &d);
    sh.tee_say(&lf, "mri_nu_correct.mni done");
    Ok(())
}

/// The MNI N3 branch: `nu_correct` is not in larmorx, so the script goes on as FreeSurfer's does
/// where it is not installed. The name of the corrected volume.
fn mni_n3(
    sh: &mut Sh,
    o: &Opts,
    lf: &Log,
    invol: &str,
    tmpdir: &str,
    masked: bool,
) -> Flow<String> {
    // nu_correct -version | tee -a $LF
    let _ = writeln!(
        sh.err,
        "larmorx: mri_nu_correct.mni: nu_correct (MNI's N3, run without --ants-n4) is not in larmorx: 'nu_correct: Command not found.', as FreeSurfer's script gives where nu_correct is not installed"
    );
    let (_, bytes) = sh.run("nu_correct", &[s("-version")]);
    sh.tee(lf, &bytes);
    let mut cmd = vec![s("mri_convert")];
    if o.hires {
        cmd.push(s("-cm"));
    }
    cmd.push(invol.to_owned());
    cmd.push(format!("{tmpdir}/nu0.mnc"));
    if o.use_float {
        cmd.push(s("-odt"));
        cmd.push(s("float"));
    }
    let pwd = sh.pwd();
    tee_line(sh, lf, &pwd);
    if step_both(sh, lf, &cmd).is_err() {
        sh.tee_say(lf, "ERROR: converting to minc");
        return Err(1);
    }
    let mut nth: i64 = 1;
    loop {
        let n = match tcsh_number(&o.niters) {
            Ok(n) => n,
            Err(m) => return sh.stop(&format!("while: {m}")),
        };
        if nth > n {
            break;
        }
        sh.tee_say(lf, " ");
        sh.tee_say(
            lf,
            "--------------------------------------------------------",
        );
        let d = sh.date();
        sh.tee_say(lf, &format!("Iteration {nth} {d}"));
        let m = nth.wrapping_sub(1);
        let mut cmd = vec![
            s("nu_correct"),
            s("-clobber"),
            format!("{tmpdir}/nu{m}.mnc"),
            format!("{tmpdir}/nu{nth}.mnc"),
            s("-tmpdir"),
            format!("{tmpdir}/{m}/"),
        ];
        for (flag, v) in [
            ("-iterations", &o.proto_iters),
            ("-stop", &o.stop),
            ("-distance", &o.distance),
            ("-fwhm", &o.fwhm),
            ("-shrink", &o.shrink),
        ] {
            if let Some(v) = v {
                cmd.push(s(flag));
                cmd.push(v.clone());
            }
        }
        if masked {
            cmd.push(s("-mask"));
            cmd.push(format!("{tmpdir}/mask.mnc"));
        }
        if let Some(l) = &o.lambda {
            cmd.push(s("-lambda"));
            cmd.push(l.clone());
        }
        if step_both(sh, lf, &cmd).is_err() {
            sh.tee_say(lf, "ERROR: nu_correct");
            return Err(1);
        }
        // (never reached: nu_correct is not found)
        nth = nth.wrapping_add(1);
        sh.tee_say(lf, " ");
    }
    if masked && o.cleanup {
        for f in ["mask.mnc", "mask.imp", "mask.mgz"] {
            sh.rm_f(&format!("{tmpdir}/{f}"));
        }
    }
    sh.tee_say(lf, " ");
    sh.tee_say(lf, " ");
    Ok(format!("{tmpdir}/nu{}.mnc", o.niters))
}

/// The rescale: the corrected volume scaled so that its mean over the voxels at or above -1 is
/// the input's.
fn rescale(sh: &mut Sh, lf: &Log, invol: &str, numnc: &str, tmpdir: &str) -> Flow {
    let ones = format!("{tmpdir}/ones.mgz");
    let cmd = vec![
        s("mri_binarize"),
        s("--i"),
        numnc.to_owned(),
        s("--min"),
        s("-1"),
        s("--o"),
        ones.clone(),
    ];
    sh.tee_echo(lf, &cmd);
    if piped_out(sh, lf, &cmd) != 0 {
        return Err(1);
    }
    let mut means = Vec::new();
    for (vol, name) in [(invol, "input"), (numnc, "output")] {
        let dat = format!("{tmpdir}/{name}.mean.dat");
        let cmd = vec![
            s("mri_segstats"),
            s("--id"),
            s("1"),
            s("--seg"),
            ones.clone(),
            s("--i"),
            vol.to_owned(),
            s("--sum"),
            format!("{tmpdir}/sum.junk"),
            s("--avgwf"),
            dat.clone(),
        ];
        sh.tee_echo(lf, &cmd);
        if piped_out(sh, lf, &cmd) != 0 {
            return Err(1);
        }
        let (_, text) = sh.cat(&dat);
        means.push(crate::csh::split_output(&String::from_utf8_lossy(&text)));
    }
    // set scale = `echo $inmean/$outmean | bc -l`
    let line = sh.var("BC_LINE_LENGTH");
    let scale = match bc::divide_words(&means[0], &means[1], line.as_deref()) {
        Some(p) => {
            let _ = sh.err.write_all(p.err.as_bytes());
            crate::csh::split_output(&p.out)
        }
        None => {
            let _ = writeln!(
                sh.err,
                "larmorx: mri_nu_correct.mni: bc's reading of the means '{}' and '{}' is not reproduced",
                means[0].join(" "),
                means[1].join(" ")
            );
            Vec::new()
        }
    };
    let mut cmd = vec![
        s("mris_calc"),
        s("-o"),
        numnc.to_owned(),
        numnc.to_owned(),
        s("mul"),
    ];
    cmd.extend(scale);
    sh.tee_echo(lf, &cmd);
    if piped_out(sh, lf, &cmd) != 0 {
        return Err(1);
    }
    Ok(())
}

fn check_params(sh: &mut Sh, o: &Opts) -> Flow {
    let Some(invol) = &o.invol else {
        sh.say("ERROR: must specify an input volume");
        return Err(1);
    };
    if !sh.exists(invol) {
        sh.say(&format!("ERROR: input volume {invol} does not exist"));
        return Err(1);
    }
    if o.outvol.is_none() {
        sh.say("ERROR: must specify an output volume");
        return Err(1);
    }
    if o.ants_n3 && o.ants_n4 {
        sh.say("ERROR: cannot do both ANTS N3 and N4");
        return Err(1);
    }
    if o.ants_n3 {
        // ANTs' N3BiasFieldCorrection: not in FreeSurfer's installation, nor in larmorx
        sh.say("ERROR: cannot find N3BiasFieldCorrection in path");
        return Err(1);
    }
    // `which AntsN4BiasFieldCorrectionFs >& /dev/null`: the port's
    // `set cmd = (which bc); $cmd`
    let (found, line) = sh.which_line("bc");
    let _ = writeln!(sh.out, "{line}");
    if !found {
        if sh.reproduce() {
            sh.notice(
                &FS_1343,
                "mri_nu_correct.mni: no bc on the PATH: stopped, as in FreeSurfer",
            );
            sh.say("ERROR: OS is missing bc (binary calculator) utility");
            return Err(1);
        }
        sh.notice(
            &FS_1343,
            "mri_nu_correct.mni: no bc on the PATH: larmorx computes the rescale's ratio itself (FreeSurfer stops: 'ERROR: OS is missing bc (binary calculator) utility')",
        );
    }
    Ok(())
}

fn parse_args(sh: &mut Sh, args: &[String], o: &mut Opts) -> Flow {
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        let mut value = |sh: &mut Sh| -> Flow<String> {
            match args.get(i) {
                Some(v) => {
                    i += 1;
                    Ok(v.clone())
                }
                None => {
                    sh.say(&format!("ERROR: flag {flag} requires one argument"));
                    Err(1)
                }
            }
        };
        match flag.as_str() {
            "-h" | "-u" | "-usage" | "--usage" | "-help" | "--help" => return usage_exit(sh),
            "--i" => o.invol = Some(value(sh)?),
            "--o" => o.outvol = Some(value(sh)?),
            "--mask" => o.maskvol = Some(value(sh)?),
            "--mask-dilate" => o.mask_dilate = Some(value(sh)?),
            "--ants4-threads-nondetermistic" => o.threads = Some(value(sh)?),
            "--ants-n3" => o.ants_n3 = true,
            "--no-ants-n3" => o.ants_n3 = false,
            "--ants-n4" => o.ants_n4 = true,
            "--no-ants-n4" => o.ants_n4 = false,
            "--ants-no-char" => o.char_convert = false,
            "--ants-n4-replace-zeros" => o.replace_zeros = vec![s("1")],
            "--no-ants-n4-replace-zeros" => o.replace_zeros = vec![s("0")],
            "--n" => o.niters = value(sh)?,
            "--proto-iters" => o.proto_iters = Some(value(sh)?),
            "--stop" => o.stop = Some(value(sh)?),
            "--distance" => o.distance = Some(value(sh)?),
            "--fwhm" => o.fwhm = Some(value(sh)?),
            "--shrink" => o.shrink = Some(value(sh)?),
            "--lambda" => o.lambda = Some(value(sh)?),
            "--uchar" => {
                let x = value(sh)?;
                if !sh.exists(&x) {
                    sh.say(&format!("ERROR: cannot find {x}"));
                    return Err(1);
                }
                o.talxfm = Some(x);
                o.uchar = true;
            }
            "--no-uchar" | "--nouchar" => o.uchar = false,
            "--cm" => o.hires = true,
            "--float" => {
                o.use_float = true;
                o.rescale = true;
            }
            "--no-float" => o.use_float = false,
            "--rescale" => o.rescale = true,
            "--no-rescale" => o.rescale = false,
            "--tmp" | "--tmpdir" => {
                o.tmpdir = Some(value(sh)?);
                o.cleanup = false;
            }
            "--cleanup" => o.cleanup = true,
            "--no-cleanup" => o.cleanup = false,
            "--log" => o.lf = Some(value(sh)?),
            "--debug" => debug_line(sh),
            _ => {
                sh.say(&format!("ERROR: flag {flag} not recognized"));
                return Err(1);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_tcsh_reads_them() {
        assert_eq!(tcsh_number("0"), Ok(0));
        assert_eq!(tcsh_number(""), Ok(0));
        assert_eq!(tcsh_number("08"), Ok(8));
        assert_eq!(tcsh_number("-1"), Ok(-1));
        assert_eq!(tcsh_number("abc"), Err("Expression Syntax."));
        assert_eq!(tcsh_number("+1"), Err("Expression Syntax."));
        assert_eq!(tcsh_number("1.5"), Err("Badly formed number."));
        assert_eq!(tcsh_number("0x1"), Err("Badly formed number."));
        assert!(tcsh_number("9999999999999999999").unwrap() < 0);
    }
}
