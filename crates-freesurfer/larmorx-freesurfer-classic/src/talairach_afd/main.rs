// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The program `talairach_afd` (`talairach_afd/talairach_afd.cpp` 46-677): the nine rotation and
//! scaling terms of a Talairach transform (`-xfm <file>`, or `-subj <subject>`'s
//! `mri/transforms/talairach.xfm`) against those of a training set: their probability density under
//! the set's normal distribution (`TalairachingMean.adf`, `TalairachingCovariance.adf` of
//! `$FREESURFER_HOME/fsafd` or `-afd <folder>`), its place in the histogram of the set's own
//! densities (`TalairachingProbas.adf`, 21 bins over 0 to 1), and the area under that histogram up to
//! it. Under the threshold (`-T`, 0.01) the transform failed: status 1.
//!
//! The arithmetic is the official build's: `expf` and `sqrtf` of the `float` terms, `pow` and
//! `sqrt` of the constant, `MatrixMultiply`'s and `MatrixInverse`'s sums.
//!
//! The defects (`larmorx_core::defects`; `docs/findings/freesurfer-classic-small.md`):
//! - **FS-1672** (`SUBJECTS_DIR` never helps): the transform is read before the subjects' folder is
//!   tried, so a transform found there is always "could not parse". By default it is read there.
//! - **FS-1673** (crash): `-T` given last. By default an error, status 1.
//! - **FS-1674** (abort): a name that does not fit FreeSurfer's 1,000 bytes. By default it is used.
//! - **FS-1680** (memory): a training file with more numbers than its table: written past it. By
//!   default the message that they could not be loaded.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1672, FS_1673, FS_1674, FS_1680};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cscan::Scanf;
use larmorx_freesurfer_core::cstd::atof;
use larmorx_freesurfer_core::diag::diag_init;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::histo::{Histogram, histo_bins, histo_count, histo_val_to_bin};
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{
    matrix_determinant, matrix_inverse, matrix_subtract, matrix_transpose,
};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_core::version::{get_version, handle_version_option};
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::fio::fio_basename;
use larmorx_freesurfer_volume::ltaread::lta_read_ex;

use crate::small::{ABORT, Run, SEGFAULT, run_main};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "talairach_afd";

/// `talairach_afd.help.xml`, the text `usage` renders.
pub const HELP_XML: &[u8] = include_bytes!("talairach_afd.help.xml");

/// `DEFAULT_THRESHOLD`.
const DEFAULT_THRESHOLD: f32 = 0.01;
/// The size of FreeSurfer's name buffers.
const NAME_BYTES: usize = 1000;
/// The options (`subject_name`, `xfm_fname`, `afd_dir`, `threshold`, `verbose`).
struct Options {
    subject: Option<String>,
    xfm: Option<String>,
    afd: Option<String>,
    threshold: f32,
    verbose: bool,
}

/// `talairach_afd`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_main(args, settings, out, err, main)
}

/// `usage(exit_value)`: the help, then the end.
fn usage(g: &mut Globals, r: &mut Run, status: i32) -> Fatal {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
    Fatal::Exit(status)
}

/// A line on standard output, then status 1.
fn fail(r: &mut Run, line: &str) -> Fatal {
    let _ = writeln!(r.out, "{line}");
    Fatal::Exit(1)
}

/// `get_option(argc, argv)` on `rest` (the option and what follows): the arguments it takes
/// after its own.
fn get_option(
    g: &mut Globals,
    r: &mut Run,
    o: &mut Options,
    rest: &[String],
) -> Result<usize, Fatal> {
    let option = rest[0].get(1..).unwrap_or("");
    let mut is = |name: &str| stricmp(g, option, name) == 0;
    if is("-help") || is("-usage") {
        return Err(usage(g, r, 1));
    }
    if is("version") {
        let _ = writeln!(r.out, "{}", get_version());
        return Err(Fatal::Exit(1));
    }
    if is("subj") {
        o.subject = rest.get(1).cloned();
        return Ok(1);
    }
    if is("xfm") {
        o.xfm = rest.get(1).cloned();
        return Ok(1);
    }
    if is("afd") {
        o.afd = rest.get(1).cloned();
        return Ok(1);
    }
    if is("T") || is("threshold") {
        let Some(v) = rest.get(1) else {
            g.notices.add(
                &FS_1673,
                "talairach_afd: -T without its threshold: FreeSurfer reads past its arguments and crashes",
            );
            if g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
            let _ = writeln!(r.err, "{NAME}: option {} needs a value", rest[0]);
            return Err(Fatal::Exit(1));
        };
        o.threshold = atof(v.as_bytes()) as f32;
        return Ok(1);
    }
    match option.bytes().next().map(|b| b.to_ascii_uppercase()) {
        Some(b'T' | b'?' | b'H' | b'U') => Err(usage(g, r, 0)),
        Some(b'V') => {
            o.verbose = true;
            Ok(0)
        }
        _ => {
            let _ = writeln!(r.err, "unknown option {}", rest[0]);
            Err(Fatal::Exit(1))
        }
    }
}

/// FS-1674: a name FreeSurfer writes into 1,000 bytes with a checked copy.
fn fits(g: &mut Globals, r: &mut Run, name: &str) -> Result<(), Fatal> {
    if name.len() < NAME_BYTES {
        return Ok(());
    }
    g.notices.add(
        &FS_1674,
        "talairach_afd: a name of 1,000 bytes or more: FreeSurfer stops (buffer overflow detected)",
    );
    if g.notices.reproduce() {
        let _ = writeln!(r.err, "*** buffer overflow detected ***: terminated");
        return Err(Fatal::Exit(ABORT));
    }
    Ok(())
}

/// The name of a training file: `<dir>/<file>`; 1,000 bytes or more, `main: Truncation on line
/// <line>` and, with `reproduce`, the name cut to 999.
fn training_file(g: &mut Globals, r: &mut Run, dir: &str, file: &str, line: i32) -> String {
    let mut name = format!("{dir}/{file}");
    if name.len() >= NAME_BYTES {
        g.notices.add(
            &FS_1674,
            "talairach_afd: a training file's name of 1,000 bytes or more: FreeSurfer cuts it",
        );
        if g.notices.reproduce() {
            let _ = writeln!(r.err, "main: Truncation on line {line}");
            let mut end = NAME_BYTES - 1;
            while !name.is_char_boundary(end) {
                end -= 1;
            }
            name.truncate(end);
        }
    }
    name
}

/// What a training file's reader does with each header line (`#` alone, then the line's rest) and
/// each other word; it stops the reading by answering `false`.
enum Item<'a> {
    Header(&'a [u8]),
    Word(&'a [u8]),
}

/// The words of a training file (`fscanf(fp, "%s", tag)`; after a word `#` the rest of its line,
/// `fgets(tmpstr, 1000, fp)`).
fn words(g: &mut Globals, fp: &mut CFile, mut each: impl FnMut(Item) -> bool) {
    let mut line: Vec<u8> = Vec::new();
    loop {
        let mut sc = Scanf::new(fp);
        let word = sc.s(&mut g.errno, usize::MAX, true);
        let _ = sc.finish(&mut g.errno);
        let Some(word) = word else { return };
        let go = if word == b"#" {
            if let Some(l) = fp.fgets(NAME_BYTES) {
                line = l;
            }
            each(Item::Header(&line))
        } else {
            each(Item::Word(&word))
        };
        if !go {
            return;
        }
    }
}

/// FS-1680's notice.
fn too_many(g: &mut Globals) {
    g.notices.add(
        &FS_1680,
        "talairach_afd: a training file with too many numbers: FreeSurfer writes them past its \
         tables (a crash, an abort or its message)",
    );
}

/// `ReadMeanVect(fname)` (`rows` 1) and `ReadCovMat(fname)` (`rows` 9): `rows` rows of nine numbers;
/// any other count is an error.
fn read_table(
    g: &mut Globals,
    r: &mut Run,
    fname: &str,
    rows: i32,
    who: &str,
    what: &str,
) -> Result<Matrix, Fatal> {
    let mut m = matrix_alloc(g, r.out, r.err, rows, 9, MATRIX_REAL)?.expect("a small matrix");
    let Ok(mut fp) = CFile::open(r.dir, fname, "r") else {
        return Err(fail(
            r,
            &format!("ERROR: talairach_afd::{who}(): could not open {fname}"),
        ));
    };
    let mut n = 0i32;
    let past = rows == 9 && g.notices.reproduce();
    words(g, &mut fp, |item| {
        if let Item::Word(w) = item {
            if n < 9 * rows {
                m.set_relt(n / 9 + 1, n % 9 + 1, atof(w) as f32);
            }
            n = n.saturating_add(1);
        }
        !(past && n > 81)
    });
    if n > 9 * rows {
        too_many(g);
        if past {
            return Err(Fatal::Exit(SEGFAULT));
        }
    }
    if n != 9 * rows {
        return Err(fail(
            r,
            &format!("ERROR: talairach_afd::{who}(): {what} components could not be loaded"),
        ));
    }
    let _ = fp.close();
    Ok(m)
}

/// `LoadProbas(fname, &nb_samples)`: the training set's densities: their count from the first header
/// line that sorts after ` nrows` (its second word), then that many numbers.
fn load_probas(g: &mut Globals, r: &mut Run, fname: &str) -> Result<Vec<f64>, Fatal> {
    let who = "ERROR: talairach_afd::LoadProbas():";
    let Ok(mut fp) = CFile::open(r.dir, fname, "r") else {
        return Err(fail(r, &format!("{who} could not open {fname}")));
    };
    let mut len = 0i32;
    words(g, &mut fp, |item| match item {
        Item::Header(l) if l > b" nrows".as_slice() => {
            let mut w = l
                .split(|b| larmorx_freesurfer_core::cstd::is_space(*b))
                .filter(|w| !w.is_empty());
            let _ = w.next();
            if let Some(v) = w.next().and_then(larmorx_core::cscan::sscanf_i32) {
                len = v;
            }
            false
        }
        _ => true,
    });
    let _ = fp.close();
    if len < 0 {
        return Err(fail(
            r,
            &format!("{who} could not allocate memory for probas vector"),
        ));
    }
    let Ok(mut fp) = CFile::open(r.dir, fname, "r") else {
        return Err(fail(r, &format!("{who} could not re-open {fname}")));
    };
    let mut p = Vec::new();
    words(g, &mut fp, |item| {
        if let Item::Word(w) = item {
            p.push(atof(w));
        }
        true
    });
    if p.len() > len as usize {
        too_many(g);
        if g.notices.reproduce() {
            let _ = writeln!(r.err, "malloc(): corrupted top size");
            return Err(Fatal::Exit(ABORT));
        }
    }
    if p.len() != len as usize {
        return Err(fail(
            r,
            &format!("{who} {len} components could not be loaded"),
        ));
    }
    let _ = fp.close();
    Ok(p)
}

/// `Load_xfm(fname)`: the first three rows and columns of the transform's matrix, as a row of
/// nine. FS-1672: a transform found through `SUBJECTS_DIR`.
fn load_xfm(g: &mut Globals, r: &mut Run, fname: &str, subject: bool) -> Result<Matrix, Fatal> {
    let who = "ERROR: talairach_afd::Load_xfm():";
    let mut io = GcaLtaIo { env: r.env };
    let mut lta = lta_read_ex(g, r.out, r.err, r.dir, fname, &mut io)?;
    let mut v = matrix_alloc(g, r.out, r.err, 1, 9, MATRIX_REAL)?.expect("a small matrix");
    let mut name = fname.to_owned();
    if CFile::open(r.dir, fname, "r").is_err() {
        let Some(sdir) = r.env.get("SUBJECTS_DIR") else {
            let _ = writeln!(r.out, "{who} could not open {fname}");
            if subject {
                let _ = writeln!(r.out, "SUBJECTS_DIR is not defined!");
            }
            return Err(Fatal::Exit(1));
        };
        name = format!("{}/{fname}", sdir.to_string_lossy());
        fits(g, r, &name)?;
        if CFile::open(r.dir, &name, "r").is_err() {
            return Err(fail(r, &format!("{who} could not open {fname}")));
        }
        if lta.is_none() {
            g.notices.add(
                &FS_1672,
                "talairach_afd: the transform is in SUBJECTS_DIR: FreeSurfer finds it there but \
                 has already failed to read it",
            );
            if !g.notices.reproduce() {
                lta = lta_read_ex(g, r.out, r.err, r.dir, &name, &mut io)?;
            }
        }
    }
    let m = lta.as_ref().and_then(|l| l.xforms.first()?.m_l.as_ref());
    let Some(m) = m else {
        return Err(fail(r, &format!("{who} could not parse {name}")));
    };
    for i in 0..3 {
        for j in 0..3 {
            v.set_relt(1, i * 3 + j + 1, m.relt(i + 1, j + 1));
        }
    }
    Ok(v)
}

/// `mvnpdf(t, v_mu, m_sigma)`: the density of `t` under the normal distribution of mean `v_mu` and
/// covariance `m_sigma`.
fn mvnpdf(
    g: &mut Globals,
    r: &mut Run,
    t: &Matrix,
    mu: &Matrix,
    sigma: &Matrix,
) -> Result<f32, Fatal> {
    let sub = matrix_subtract(g, r.out, r.err, t, mu, None)?.into_new();
    let sub = sub.expect("two rows of nine");
    let inv = matrix_inverse(g, r.out, r.err, Some(sigma), None)?.into_new();
    let col = matrix_transpose(g, r.out, r.err, &sub, None)?.into_new();
    let tmp = matrix_multiply(g, r.out, r.err, inv.as_ref(), col.as_ref(), None)?.into_new();
    let tmp = matrix_multiply(g, r.out, r.err, Some(&sub), tmp.as_ref(), None)?.into_new();
    let tmp = tmp.expect("a 1 x 1 product").relt(1, 1);
    let libm = Libm::quiet(g.mode());
    let num = libm.expf(-(tmp / 2.0));
    let den = 1.0 / matrix_determinant(g, r.err, sigma).sqrt();
    let d = f64::from(t.cols);
    let c = 1.0 / libm.pow(2.0 * std::f64::consts::PI, d).sqrt();
    Ok((c * f64::from(num) * f64::from(den)) as f32)
}

/// `ComputeArea(h, nbin)`: the trapezoids under the histogram up to bin `nbin`, in `float`.
fn compute_area(h: &Histogram, nbin: i32) -> f32 {
    let mut s = 0.0f32;
    for i in 1..=nbin.max(0) as usize {
        s += (h.counts[i] + h.counts[i - 1]) / 2.0;
    }
    s
}

/// The `-V` listing of nine numbers: `%.4f` and two spaces each, a space before those not negative.
fn nine(r: &mut Run, m: &Matrix, row: i32) {
    for j in 1..=9 {
        let x = m.relt(row, j);
        let sign = if x < 0.0 { "" } else { " " };
        let _ = write!(r.out, "{sign}{}  ", cfmt::f(f64::from(x), 4));
    }
}

/// `main(argc, argv)`: the exit status.
fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<u8, Fatal> {
    let argv: Vec<String> = std::iter::once(NAME.to_owned())
        .chain(args.iter().cloned())
        .collect();
    let (nargs, argv) = handle_version_option(g, r.env, r.out, &argv, NAME);
    if nargs != 0 && argv.len() == 1 {
        return Err(Fatal::Exit(0));
    }
    g.progname = NAME.to_owned();
    diag_init(g, r.env, r.out);
    let mut o = Options {
        subject: None,
        xfm: None,
        afd: None,
        threshold: DEFAULT_THRESHOLD,
        verbose: false,
    };
    let mut at = 1usize;
    while at < argv.len() && argv[at].starts_with('-') {
        at += get_option(g, r, &mut o, &argv[at..])? + 1;
    }
    if at > argv.len() {
        // the last option lacks its value: FreeSurfer's argument count falls to 0
        return Err(usage(g, r, 1));
    }
    let (sname, xfm) = match (&o.subject, &o.xfm) {
        (None, None) => {
            let _ = writeln!(
                r.out,
                "ERROR: a subject name or .xfm filename must be provided!"
            );
            return Err(usage(g, r, 1));
        }
        (Some(s), None) => (
            fio_basename(Some(s), None),
            format!("{s}/mri/transforms/talairach.xfm"),
        ),
        (Some(s), Some(x)) => (fio_basename(Some(s), None), x.clone()),
        (None, Some(x)) => (Some(x.clone()), x.clone()),
    };
    let sname = sname.unwrap_or_else(|| "(null)".to_owned());
    fits(g, r, &xfm)?;
    let mut home = None;
    let fsafd = match &o.afd {
        Some(d) => d.clone(),
        None => {
            let Some(h) = r.env.get("FREESURFER_HOME") else {
                let _ = writeln!(r.out, "ERROR: FREESURFER_HOME not defined!");
                return Err(fail(
                    r,
                    "INFO: optionally use the -afd <afd directory> flag",
                ));
            };
            let h = h.to_string_lossy().into_owned();
            home = Some(h.clone());
            format!("{h}/fsafd")
        }
    };
    fits(g, r, &fsafd)?;
    let tmf = training_file(g, r, &fsafd, "TalairachingMean.adf", 151);
    let cvf = training_file(g, r, &fsafd, "TalairachingCovariance.adf", 155);
    let probasf = training_file(g, r, &fsafd, "TalairachingProbas.adf", 159);
    let mu = read_table(g, r, &tmf, 1, "ReadMeanVect", "9")?;
    let sigma = read_table(g, r, &cvf, 9, "ReadCovMAt", "9x9")?;
    let probas = load_probas(g, r, &probasf)?;
    let mut h = histo_bins(g, r.err, 21, 0.0, 1.0)?;
    histo_count(g, &mut h, &probas);
    for c in h.counts.iter_mut().take(h.nbins.max(0) as usize) {
        *c /= probas.len() as f32;
    }
    let txfm = load_xfm(g, r, &xfm, o.subject.is_some())?;
    let p = mvnpdf(g, r, &txfm, &mu, &sigma)?;
    let bin = histo_val_to_bin(&h, f64::from(p));
    let pval = compute_area(&h, bin);
    let four = |x: f32| cfmt::f(f64::from(x), 4);
    let failed = pval < o.threshold;
    if failed {
        let _ = writeln!(
            r.out,
            "ERROR: talairach_afd: Talairach Transform: {sname} ***FAILED*** (p={}, pval={} < \
             threshold={})",
            four(p),
            four(pval),
            four(o.threshold)
        );
    } else {
        let _ = writeln!(
            r.out,
            "talairach_afd: Talairach Transform: {sname} OK (p={}, pval={} >= threshold={})",
            four(p),
            four(pval),
            four(o.threshold)
        );
    }
    if o.verbose {
        if let Some(h) = &home {
            let _ = write!(r.out, "\nFREESURFER_HOME = {h}\n");
        }
        let _ = write!(r.out, "\nfsafdDir = {fsafd}\n\nmu:\n");
        nine(r, &mu, 1);
        let _ = write!(r.out, "\n\nsigma:\n");
        for i in 1..=9 {
            nine(r, &sigma, i);
            let _ = writeln!(r.out);
        }
        let _ = write!(r.out, "\nxfm:\n");
        nine(r, &txfm, 1);
        let _ = write!(r.out, "\n\nproba = {}\n\n", four(p));
    }
    Ok(u8::from(failed))
}
